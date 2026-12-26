//! `rm <id>` at seam AS4 on the job of a stopped Session, written as the service leaves it, whose
//! worktree git made: what a removal deletes outside the worktree, when it fails partway, and
//! which branch and records count. Read from the reference's source and not measured
//! (chunk-yw9syv6a.js `uMe`; chunk-nxp9v23a.js `jSe`, `Mt`, `yn` and `Zn`; chunk-52vajhy0.js
//! `l3t`; chunk-06334fgv.js `DFs`).

use super::*;

/// The job's short id.
const SHORT: &str = "0c12c12c";

/// A repository with a remote that holds its commits, and `ignored*` left out of git's view.
struct Settled {
    repo: Repo,
    ws: PathBuf,
    mock: MockProvider,
}

impl Settled {
    fn new() -> Settled {
        let repo = Repo::new();
        let ws = repo.probe.workspace.clone();
        let origin = ws.with_file_name("origin.git");
        let origin = origin.to_string_lossy();
        repo.git(&ws, &["init", "-q", "--bare", "-b", "main", &origin]);
        repo.git(&ws, &["remote", "add", "origin", &origin]);
        repo.commit(&ws, ".gitignore", "ignored*\n", "ignore");
        repo.git(&ws, &["push", "-q", "origin", "main"]);
        let mock = repo.probe.mock();
        Settled { repo, ws, mock }
    }

    /// Makes the worktree `name` and the job that records it, and returns its folder.
    fn job(&self, name: &str) -> PathBuf {
        let wt = self.repo.worktree(name);
        let branch = format!("worktree-{name}");
        let path = wt.to_string_lossy();
        let add = ["worktree", "add", "-q", "--no-track", "-b", &branch, &path];
        self.repo.git(&self.ws, &add);
        let folder = self.repo.probe.profile.join("jobs").join(SHORT);
        fs::create_dir_all(&folder).unwrap();
        let job = json!({
            "short": SHORT, "sessionId": "0c12c12c-0000-4000-8000-000000000023",
            "cwd": self.ws, "originCwd": self.ws, "state": "stopped", "tempo": "idle",
            "detail": "stopped", "template": "bg", "intent": "Say hello.",
            "createdAt": 1, "updatedAt": 1, "worktreePath": wt, "worktreeBranch": branch,
        });
        fs::write(folder.join("state.json"), job.to_string()).unwrap();
        wt
    }

    fn rm(&self, args: &[&str]) -> Run {
        let args: Vec<&str> = ["rm", SHORT].iter().chain(args).copied().collect();
        self.repo.client(&args, &self.mock)
    }

    fn job_exists(&self) -> bool {
        self.repo.probe.exists(&format!("jobs/{SHORT}"))
    }

    /// The id of the worktree at `wt`, from the refusal an unpushed commit draws, which is
    /// pushed then.
    fn id(&self, wt: &Path, branch: &str) -> String {
        self.repo.commit(wt, "work.txt", "one\n", "add work");
        let (_, id) = offered(&self.rm(&[]).stdout);
        self.repo.git(wt, &["push", "-q", "origin", branch]);
        id
    }
}

fn removed(wt: &Path) -> String {
    format!("removed {SHORT}\n  worktree: “{}”\n", wt.display())
}

/// The forced removal git carries out is a removal like any other (`jSe`: only `Mt`, after git
/// failed, keeps the branch): the branch goes too, and the untracked file with the folder.
#[test]
fn a_forced_removal_that_git_carries_out_deletes_the_branch() {
    let settled = Settled::new();
    let wt = settled.job("forced");
    let id = settled.id(&wt, "worktree-forced");
    fs::write(wt.join("notes.txt"), "notes\n").unwrap();
    let kept = settled.rm(&[]);
    assert!(
        kept.stdout.contains("uncommitted changes"),
        "{}",
        kept.stdout
    );
    assert!(wt.join("notes.txt").is_file() && settled.job_exists());
    printed_(
        &settled.rm(&["--force-remove-worktree", &id]),
        0,
        &removed(&wt),
    );
    assert!(!wt.exists() && !settled.job_exists());
    assert_eq!(settled.repo.branches(), ["* main"]);
}

/// git deletes the worktree's `.git` file before it meets the file somebody holds. The file is
/// put back (`yn`), so the folder still counts as the job's: the job stays until the folder is
/// gone, and the offered command deletes it once nothing holds it.
#[test]
fn a_removal_that_lost_the_git_file_can_still_be_forced() {
    let settled = Settled::new();
    let wt = settled.job("held");
    let held = wt.join("ignored-held.txt");
    fs::write(&held, "held\n").unwrap();
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&held)
        .unwrap();

    let first = settled.rm(&[]);
    let id = first.stdout.split("--force-remove-worktree ").nth(1);
    let id = id.expect(&first.stdout).trim().to_owned();
    let retry = format!(
        "  close anything using the directory or fix its permissions, then retry: ryuzi rm {SHORT} \
         --force-remove-worktree {id}"
    );
    for run in [first, settled.rm(&["--force-remove-worktree", &id])] {
        assert_eq!(run.status.code(), Some(1), "{}{}", run.stdout, run.stderr);
        assert_eq!(run.stdout.lines().nth(2), Some(&*retry), "{}", run.stdout);
        assert!(held.is_file() && settled.job_exists());
    }
    drop(file);
    let forced = format!(
        "removed {SHORT}\n  worktree directory deleted by force: “{}”\n  branch “worktree-held” was \
         left in the repository\n",
        wt.display()
    );
    printed_(&settled.rm(&["--force-remove-worktree", &id]), 0, &forced);
    assert!(!wt.exists() && !settled.job_exists());
}

/// Links `link` to the folder `target` as a junction.
fn junction(link: &Path, target: &Path) {
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let made = Command::new(format!(r"{system}\System32\cmd.exe"))
        .args(["/d", "/c", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// A junction in the worktree leads to files that are not the Session's: it is unlinked before
/// git deletes the folder (`l3t`), since git follows it.
#[test]
fn a_junction_in_the_worktree_loses_nothing_behind_it() {
    let settled = Settled::new();
    let wt = settled.job("linked");
    let outside = settled.ws.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("theirs.txt"), "theirs\n").unwrap();
    fs::create_dir(wt.join("ignored")).unwrap();
    junction(&wt.join("ignored").join("link"), &outside);
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists() && !settled.job_exists());
    let theirs = fs::read_to_string(outside.join("theirs.txt"));
    assert_eq!(theirs.expect("a file behind the junction"), "theirs\n");
}

/// Another job's record that cannot be read withholds only a removal that discards something
/// (`uMe`: `tr` is asked for a matching consent): a clean, pushed worktree goes.
#[test]
fn an_unreadable_job_withholds_only_a_discarding_removal() {
    let settled = Settled::new();
    let wt = settled.job("beside");
    let id = settled.id(&wt, "worktree-beside");
    let other = settled.repo.probe.profile.join("jobs").join("deadbeef");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("state.json"), "{").unwrap();
    let withheld = settled.rm(&["--force-remove-worktree", &id]);
    assert_eq!(withheld.status.code(), Some(1));
    assert!(
        withheld
            .stdout
            .contains("Couldn't verify that no other session's record names this directory"),
        "{}",
        withheld.stdout
    );
    assert!(wt.is_dir() && settled.job_exists());
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists() && other.is_dir());
}

/// Another finished job that records the worktree too withholds what would be lost with it
/// (`uMe`: `unpushed_shared`), and no clean, pushed worktree.
#[test]
fn another_finished_job_withholds_unpushed_work_alone() {
    let settled = Settled::new();
    let wt = settled.job("shared");
    let jobs = settled.repo.probe.profile.join("jobs");
    let job = fs::read_to_string(jobs.join(SHORT).join("state.json")).unwrap();
    fs::create_dir(jobs.join("deadbeef")).unwrap();
    let other = jobs.join("deadbeef").join("state.json");
    fs::write(&other, job.replace(SHORT, "deadbeef")).unwrap();
    settled.repo.commit(
        &wt, "work.txt", "one
", "add work",
    );
    let head = settled.repo.head(&wt);
    let lines = [
        &format!(
            "1 unpushed commit on “worktree-shared”: {} “add work”. It exists on no remote, and \
             another finished session also records this worktree, so it may be that session's work.",
            &head[..7]
        ),
        &format!("push it first, then run 'ryuzi rm {SHORT}' again"),
    ];
    printed_(
        &settled.rm(&[]),
        1,
        &kept(SHORT, &wt, [lines[0].as_str(), lines[1].as_str()]),
    );
    let branch = "worktree-shared";
    settled.repo.git(&wt, &["push", "-q", "origin", branch]);
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists() && other.is_file());
}

/// The branch's upstream is gone and origin's default branch has the same changes in commits of
/// its own, as a rebased pull request leaves them (`Zn`): nothing would be lost. The same with a
/// change origin lacks is kept.
#[test]
fn a_branch_whose_changes_were_merged_and_deleted_on_the_remote_is_removed() {
    let settled = Settled::new();
    let wt = settled.job("merged");
    let (repo, ws) = (&settled.repo, &settled.ws);
    repo.commit(&wt, "work.txt", "one\n", "add work");
    repo.git(&wt, &["push", "-q", "-u", "origin", "worktree-merged"]);
    repo.commit(ws, "other.txt", "other\n", "other");
    repo.git(ws, &["cherry-pick", "worktree-merged"]);
    repo.git(ws, &["push", "-q", "origin", "main"]);
    repo.git(ws, &["push", "-q", "origin", "--delete", "worktree-merged"]);
    let merged = repo.head(&wt);
    repo.commit(&wt, "more.txt", "more\n", "more work");
    let kept = settled.rm(&[]);
    assert!(
        kept.stdout.contains("2 unpushed commits"),
        "{}",
        kept.stdout
    );
    repo.git(&wt, &["reset", "-q", "--hard", &merged]);
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists());
    assert_eq!(repo.branches(), ["* main"]);
}

/// Symbolic links to a file and to folders, one that leads nowhere and one that leads back to the
/// shared checkout: only the links go.
#[test]
fn symbolic_links_in_the_worktree_lose_nothing_behind_them() {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let settled = Settled::new();
    let wt = settled.job("symbolic");
    let outside = settled.ws.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    let theirs = [outside.join("theirs.txt"), settled.ws.join("base.txt")];
    fs::write(&theirs[0], "theirs\n").unwrap();
    let base = fs::read_to_string(&theirs[1]).unwrap();
    let deep = wt.join("ignored").join("deep");
    fs::create_dir_all(&deep).unwrap();
    symlink_file(&theirs[0], deep.join("file")).unwrap();
    symlink_dir(&outside, deep.join("folder")).unwrap();
    symlink_dir(outside.join("none"), deep.join("nowhere")).unwrap();
    symlink_dir(&settled.ws, deep.join("checkout")).unwrap();
    symlink_file(&theirs[1], wt.join("ignored-file")).unwrap();
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists() && !settled.job_exists());
    let read = |file: &PathBuf| fs::read_to_string(file).expect("a file behind a link");
    assert_eq!(theirs.each_ref().map(read), ["theirs\n".to_owned(), base]);
    assert_eq!(settled.repo.branches(), ["* main"]);
}

/// A link that cannot be taken away stops the removal before git deletes anything, forced or not
/// (`l3t`), and the next `rm` removes the worktree once the link is free.
#[test]
fn a_link_that_cannot_be_taken_away_stops_the_removal() {
    use std::os::windows::fs::OpenOptionsExt;
    let settled = Settled::new();
    let wt = settled.job("stuck");
    let id = settled.id(&wt, "worktree-stuck");
    let outside = settled.ws.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("theirs.txt"), "theirs\n").unwrap();
    let ignored = wt.join("ignored");
    fs::create_dir(&ignored).unwrap();
    fs::write(ignored.join("build.txt"), "build\n").unwrap();
    junction(&ignored.join("link"), &outside);
    // The junction itself (FILE_FLAG_OPEN_REPARSE_POINT), open without a share for its deletion.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .open(ignored.join("link"))
        .unwrap();
    let before = settled.repo.worktrees();
    let again = format!(
        "remove the directory yourself if you don't need it, then run 'ryuzi rm {SHORT}' again"
    );
    let stuck = kept(
        SHORT,
        &wt,
        [
            "Worktree not removed. Unremovable reparse point in the worktree. The session stays \
             until the directory is gone.",
            &again,
        ],
    );
    for consent in [&[][..], &["--force-remove-worktree", &id]] {
        printed_(&settled.rm(consent), 1, &stuck);
        for file in ["work.txt", ".git", "ignored/build.txt", "ignored/link"] {
            assert!(wt.join(file).exists(), "{file}");
        }
        assert!(outside.join("theirs.txt").is_file() && settled.job_exists());
        assert_eq!(settled.repo.worktrees(), before);
        assert_eq!(settled.repo.branches().len(), 2);
    }
    drop(held);
    printed_(&settled.rm(&[]), 0, &removed(&wt));
    assert!(!wt.exists() && !settled.job_exists());
    assert!(outside.join("theirs.txt").is_file());
}

/// A junction made after a removal that failed partway is not followed by Ryuzi's own deletion.
#[test]
fn a_forced_deletion_follows_no_junction() {
    let settled = Settled::new();
    let wt = settled.job("later");
    let held = wt.join("ignored-held.txt");
    fs::write(&held, "held\n").unwrap();
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&held)
        .unwrap();
    let first = settled.rm(&[]);
    let id = first.stdout.split("--force-remove-worktree ").nth(1);
    let id = id.expect(&first.stdout).trim().to_owned();
    drop(file);
    let outside = settled.ws.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("theirs.txt"), "theirs\n").unwrap();
    junction(&wt.join("link"), &outside);
    let forced = settled.rm(&["--force-remove-worktree", &id]);
    assert_eq!(forced.status.code(), Some(0), "{}", forced.stdout);
    assert!(!wt.exists() && !settled.job_exists());
    let theirs = fs::read_to_string(outside.join("theirs.txt"));
    assert_eq!(theirs.expect("a file behind the junction"), "theirs\n");
}

/// Another worktree has the job's branch checked out too: git refuses to delete it (`q6s`:
/// `branch -D`), so its commits stay although the job's own discard was given.
#[test]
fn a_branch_another_worktree_has_checked_out_is_kept() {
    let settled = Settled::new();
    let wt = settled.job("both");
    let (repo, ws) = (&settled.repo, &settled.ws);
    let theirs = ws.with_file_name("theirs");
    let tree = theirs.to_string_lossy();
    repo.git(ws, &["worktree", "add", "-q", "-f", &tree, "worktree-both"]);
    repo.commit(&wt, "work.txt", "one\n", "add work");
    let head = repo.head(&wt);
    let (commit, id) = offered(&settled.rm(&[]).stdout);
    let pin = format!("{commit}@{id}");
    printed_(&settled.rm(&["--discard-unpushed", &pin]), 0, &removed(&wt));
    assert!(!wt.exists() && !settled.job_exists());
    assert_eq!(repo.branches(), ["* main", "+ worktree-both"]);
    assert_eq!(repo.head(&theirs), head);
}

/// Another job, or a live Session's folder, may spell the worktree through a junction to the
/// repository: it is the same folder (`qr`, `lt`), and counts as such.
#[test]
fn a_worktree_named_through_a_link_is_the_same_worktree() {
    let settled = Settled::new();
    let wt = settled.job("spelled");
    let alias = settled.ws.with_file_name("alias");
    junction(&alias, &settled.ws);
    let theirs = alias.join(".ryuzi").join("worktrees").join("spelled");
    let profile = &settled.repo.probe.profile;
    let jobs = profile.join("jobs");
    let job = fs::read_to_string(jobs.join(SHORT).join("state.json")).unwrap();
    let mut other: Value = serde_json::from_str(&job.replace(SHORT, "deadbeef")).unwrap();
    other["worktreePath"] = json!(theirs);
    let file = jobs.join("deadbeef").join("state.json");
    fs::create_dir(jobs.join("deadbeef")).unwrap();
    let state = |other: &mut Value, state: &str| {
        other["state"] = json!(state);
        fs::write(&file, other.to_string()).unwrap();
    };
    let stays = |said: &str| {
        let run = settled.rm(&[]);
        assert_eq!(run.status.code(), Some(1), "{}", run.stdout);
        assert!(run.stdout.contains(said), "{}", run.stdout);
        assert!(wt.is_dir() && settled.job_exists());
    };
    state(&mut other, "working");
    stays("Another running background session (deadbeef) claims this worktree");
    state(&mut other, "stopped");
    settled.repo.commit(&wt, "work.txt", "one\n", "add work");
    stays("another finished session also records this worktree");
    fs::remove_dir_all(jobs.join("deadbeef")).unwrap();

    let branch = "worktree-spelled";
    settled.repo.git(&wt, &["push", "-q", "origin", branch]);
    // The test's own process stands in for a shell that works in the worktree.
    let pid = std::process::id();
    let session = profile.join("sessions").join(format!("{pid}.json"));
    fs::create_dir_all(profile.join("sessions")).unwrap();
    let record = json!({
        "pid": pid, "sessionId": "0c12c12c-0000-4000-8000-000000000024", "cwd": theirs,
        "startedAt": 1, "kind": "interactive",
    });
    fs::write(&session, record.to_string()).unwrap();
    stays(&format!(
        "A live Ryuzi session (pid {pid}, interactive) is using the worktree"
    ));
    fs::remove_file(session).unwrap();
    printed_(&settled.rm(&[]), 0, &removed(&wt));
}
