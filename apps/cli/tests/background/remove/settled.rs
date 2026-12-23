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
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let made = Command::new(format!(r"{system}\System32\cmd.exe"))
        .args(["/d", "/c", "mklink", "/J"])
        .args([wt.join("ignored").join("link"), outside.clone()])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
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
            "1 unpushed commit on worktree-shared: {} add work. It exists on no remote, and \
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
