//! What git says of the worktree of a Session that ends, and its removal once the person knows
//! what goes with it (F12 R58; the rules in [`crate::domain::worktree::leaving`]).

use std::path::Path;
use std::time::Duration;

use super::{unlock, Git};
use crate::domain::worktree::leaving::{Head, Seen, Standing, Stays};
use crate::domain::worktree::Session;

/// What the worktree of `session` holds since the commit it started at.
pub fn see(session: &Session) -> Seen {
    if !session.path.is_dir() {
        return Seen::Gone;
    }
    let git = Git::at(&session.repository);
    let holds = git.and_then(|git| git.standing(session));
    holds.map_or(Seen::Unknown, Seen::Holds)
}

/// How long a removal waits for the processes the Session ended to leave the folder.
const ENDING: Duration = Duration::from_secs(5);

/// Removes the worktree of `session` with the branch the Session made. `told` is what the person
/// knows goes with it, None when it could not be counted: a worktree that holds more by now stays.
/// So does one that another owner holds, with its lock; this Session's lock is taken off either
/// way, since its process ends.
pub fn remove(session: &Session, told: Option<&Standing>) -> Result<(), Stays> {
    remove_within(session, told, ENDING)
}

fn remove_within(session: &Session, told: Option<&Standing>, wait: Duration) -> Result<(), Stays> {
    let removed = take(session, told, wait);
    if removed.is_err() {
        let _ = unlock(session);
    }
    removed
}

fn take(session: &Session, told: Option<&Standing>, wait: Duration) -> Result<(), Stays> {
    use Stays::{NewWork, Refused};
    let git = Git::at(&session.repository).ok_or(Refused)?;
    let entry = git.held(session).ok().flatten().ok_or(Refused)?;
    // The branch goes only at the commit whose work is counted next.
    let own = session.branch.as_deref().ok_or(Refused)?;
    let tip = git.tip(&reference(own));
    let discard = match told {
        None => true,
        Some(told) => {
            let now = git.standing(session).ok_or(Refused)?;
            if !now.within(told) {
                return Err(NewWork);
            }
            now.uncommitted()
        }
    };
    if !left_alone(&session.path, wait) {
        return Err(Refused);
    }
    git.take_away(session, &entry, discard)
        .map_err(|_| Refused)?;
    if let Some(tip) = tip.filter(|_| !git.checked_out(own)) {
        // A branch git will not delete stays, and the worktree counts as removed, as with
        // ExitWorktree.
        let _ = git.delete_branch(own, &tip);
    }
    Ok(())
}

fn reference(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

impl Git {
    fn standing(&self, session: &Session) -> Option<Standing> {
        let start = format!("^{}", session.started_at()?);
        let own_branch = session.branch.as_deref()?;
        let own = reference(own_branch);
        // A user's display preference must never hide work from a removal.
        let status = ["status", "--porcelain", "--untracked-files=normal"];
        let status = self.run(&session.path, &status).ok()?;
        // git names a new folder with a slash at its end, inside the quotes of a quoted name.
        let folder =
            |line: &&str| line.starts_with("?? ") && line.trim_end_matches('"').ends_with('/');
        let changes = status.lines().filter(|line| !line.is_empty());
        let (folders, files): (Vec<&str>, Vec<&str>) = changes.partition(folder);
        let count = |commits: &[&str]| -> Option<usize> {
            let args = [&["rev-list", "--count"], commits, &[&start, "--"]].concat();
            self.run(&self.root, &args).ok()?.trim().parse().ok()
        };
        let entry = self.registered(&session.path).ok()??;
        // The Session's branch may be renamed or deleted: then it holds nothing to lose.
        let has_own = self.tip(&own).is_some();
        let (head, commits) = match entry.branch {
            Some(branch) if branch == own_branch => (Head::Own, count(&[&own])?),
            Some(branch) => {
                let other = reference(&branch);
                let ahead = count(&[&other])? > 0;
                let commits = match has_own {
                    true => count(&[&own, &format!("^{other}")])?,
                    false => 0,
                };
                (Head::Other { branch, ahead }, commits)
            }
            None => {
                let head = entry.head.as_str();
                let commits = match has_own {
                    true => count(&[&own, head])?,
                    false => count(&[head])?,
                };
                (Head::Detached, commits)
            }
        };
        Some(Standing {
            files: files.len(),
            folders: folders.len(),
            commits,
            head,
        })
    }

    /// The commit `reference` is at.
    fn tip(&self, reference: &str) -> Option<String> {
        let verify = ["rev-parse", "--verify", "--quiet", reference];
        let tip = self.run(&self.root, &verify).ok()?;
        Some(tip.trim().to_owned())
    }

    /// Whether a checkout is on `branch`, or git cannot say.
    fn checked_out(&self, branch: &str) -> bool {
        let format = "--format=%(worktreepath)";
        let path = self.run(&self.root, &["for-each-ref", format, &reference(branch)]);
        path.map_or(true, |path| !path.trim().is_empty())
    }
}

/// Whether no process works in `folder`, or the last one leaves it within `wait`. Windows deletes
/// no folder a process works in, and git finds that out only after it deleted the files.
#[cfg(windows)]
fn left_alone(folder: &Path, wait: Duration) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Instant;
    use windows_sys::Win32::Storage::FileSystem::{DELETE, FILE_FLAG_BACKUP_SEMANTICS};
    let deadline = Instant::now() + wait;
    loop {
        let opened = std::fs::OpenOptions::new()
            .access_mode(DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(folder);
        if opened.is_ok() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(not(windows))]
fn left_alone(_folder: &Path, _wait: Duration) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::super::make;
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::worktree::Settings;
    use std::fs;
    use std::path::PathBuf;

    /// A repository with one commit and the worktree `c12wt` a Session made in it.
    struct Bench {
        _scratch: Scratch,
        git: Git,
        session: Session,
    }

    const OWN: &str = "refs/heads/worktree-c12wt";

    impl Bench {
        fn new(name: &str) -> Bench {
            let scratch = Scratch::new(name);
            let root = scratch.0.join("repo");
            fs::create_dir_all(&root).unwrap();
            let git = Git::at(&root).expect("git on PATH");
            for args in [
                &["init", "-q", "-b", "main"][..],
                &["config", "user.name", "Probe"],
                &["config", "user.email", "probe@example.invalid"],
                &["commit", "-q", "--allow-empty", "-m", "first"],
            ] {
                git.run(&root, args).unwrap();
            }
            let pid = std::process::id();
            let made = make(&root, Some("c12wt"), &Settings::default(), pid).unwrap();
            Bench {
                _scratch: scratch,
                git,
                session: made.entered(root),
            }
        }

        fn path(&self) -> &Path {
            &self.session.path
        }

        fn root(&self) -> PathBuf {
            self.session.repository.clone()
        }

        fn inside(&self, args: &[&str]) -> String {
            self.git.run(self.path(), args).unwrap()
        }

        fn commit(&self) {
            self.inside(&["commit", "-q", "--allow-empty", "-m", "wip"]);
        }

        fn has(&self, reference: &str) -> bool {
            let verify = ["rev-parse", "--verify", "--quiet", reference];
            self.git.run(&self.root(), &verify).is_ok()
        }

        fn lock(&self) -> Option<String> {
            self.git.registered(self.path()).unwrap().unwrap().lock
        }

        fn holds(&self) -> Standing {
            match see(&self.session) {
                Seen::Holds(standing) => standing,
                other => panic!("{other:?}"),
            }
        }
    }

    fn standing(files: usize, folders: usize, commits: usize, head: Head) -> Standing {
        Standing {
            files,
            folders,
            commits,
            head,
        }
    }

    fn elsewhere(ahead: bool) -> Head {
        let branch = "elsewhere".to_owned();
        Head::Other { branch, ahead }
    }

    #[test]
    fn files_folders_and_commits_are_counted_from_the_start() {
        let bench = Bench::new("leaving-counts");
        assert_eq!(bench.holds(), standing(0, 0, 0, Head::Own));
        fs::write(bench.path().join("dirty.txt"), "dirty\n").unwrap();
        // git quotes the name of the second folder.
        for folder in ["made", "gemacht-ü"] {
            fs::create_dir(bench.path().join(folder)).unwrap();
            for file in ["one.txt", "two.txt"] {
                fs::write(bench.path().join(folder).join(file), "new\n").unwrap();
            }
        }
        assert_eq!(bench.holds(), standing(1, 2, 0, Head::Own));
        bench.inside(&["add", "-A"]);
        bench.commit();
        bench.commit();
        assert_eq!(bench.holds(), standing(0, 0, 2, Head::Own));

        // The Session's two commits are lost with its branch unless the other branch has them.
        bench.inside(&["switch", "-q", "-c", "elsewhere"]);
        assert_eq!(bench.holds(), standing(0, 0, 0, elsewhere(true)));
        bench.inside(&["reset", "-q", "--hard", "main"]);
        assert_eq!(bench.holds(), standing(0, 0, 2, elsewhere(false)));

        bench.inside(&["switch", "-q", "--detach"]);
        bench.commit();
        assert_eq!(bench.holds(), standing(0, 0, 3, Head::Detached));

        // Without its own branch only the detached commit is left to lose.
        bench.inside(&["update-ref", "-d", OWN]);
        assert_eq!(bench.holds(), standing(0, 0, 1, Head::Detached));

        let git = bench.path().join(".git");
        let link = fs::read(&git).unwrap();
        fs::write(&git, "gitdir: nowhere\n").unwrap();
        assert_eq!(see(&bench.session), Seen::Unknown);
        fs::write(&git, link).unwrap();
        fs::remove_dir_all(bench.path()).unwrap();
        assert_eq!(see(&bench.session), Seen::Gone);
    }

    /// The person knows of the file and the commit: both go, with the branch.
    #[test]
    fn a_removal_takes_the_folder_and_the_branch() {
        let mut bench = Bench::new("leaving-removes");
        fs::write(bench.path().join("dirty.txt"), "dirty\n").unwrap();
        bench.commit();
        // As a launch with -w, whose worktree ExitWorktree does not remove.
        bench.session.launched_from = bench.session.made_from.take();
        let told = bench.holds();
        assert_eq!(remove(&bench.session, Some(&told)), Ok(()));
        assert!(!bench.path().exists());
        assert!(!bench.has(OWN));
        assert!(bench.has("refs/heads/main"));
    }

    /// The worktree is on another branch, or on none: only the Session's branch goes with it.
    #[test]
    fn a_removal_keeps_the_branch_the_worktree_was_moved_to() {
        for detached in [false, true] {
            let bench = Bench::new("leaving-elsewhere");
            let switch: &[&str] = match detached {
                true => &["switch", "-q", "--detach"],
                false => &["switch", "-q", "-c", "elsewhere"],
            };
            bench.inside(switch);
            bench.commit();
            let told = bench.holds();
            assert_eq!(remove(&bench.session, Some(&told)), Ok(()));
            assert!(!bench.path().exists());
            assert!(!bench.has(OWN));
            assert_eq!(bench.has("refs/heads/elsewhere"), !detached);
        }
    }

    /// The Session's branch stays while another checkout works on it.
    #[test]
    fn a_removal_keeps_a_branch_that_another_checkout_uses() {
        let bench = Bench::new("leaving-shared");
        bench.inside(&["switch", "-q", "-c", "elsewhere"]);
        let main = ["switch", "-q", "worktree-c12wt"];
        bench.git.run(&bench.root(), &main).unwrap();
        let told = bench.holds();
        assert_eq!(remove(&bench.session, Some(&told)), Ok(()));
        assert!(!bench.path().exists());
        assert!(bench.has(OWN));
    }

    /// Work that came after the question keeps the worktree, and its lock goes: the process ends.
    #[test]
    fn a_removal_leaves_work_the_person_was_not_told_of() {
        let bench = Bench::new("leaving-new-work");
        let told = bench.holds();
        fs::write(bench.path().join("late.txt"), "late\n").unwrap();
        assert_eq!(remove(&bench.session, Some(&told)), Err(Stays::NewWork));
        assert!(bench.path().join("late.txt").is_file());
        assert!(bench.has(OWN));
        assert_eq!(bench.lock(), None);
    }

    /// A worktree another owner locked stays as it was, with that lock, whatever the person knew.
    #[test]
    fn a_removal_leaves_a_worktree_another_owner_holds() {
        let bench = Bench::new("leaving-locked");
        fs::write(bench.path().join("dirty.txt"), "dirty\n").unwrap();
        bench.inside(&["worktree", "unlock", "."]);
        bench.inside(&["worktree", "lock", "--reason", "another-owner", "."]);
        let told = bench.holds();
        for told in [Some(&told), None] {
            assert_eq!(remove(&bench.session, told), Err(Stays::Refused));
            assert!(bench.path().join("dirty.txt").is_file());
            assert!(bench.has(OWN));
            assert_eq!(bench.lock().as_deref(), Some("another-owner"));
        }
    }

    /// Windows deletes no folder a process works in. A removal waits for the end of the process,
    /// and leaves the files where it does not end.
    #[cfg(windows)]
    #[test]
    fn a_removal_waits_for_a_process_that_works_in_the_folder() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        let bench = Bench::new("leaving-in-use");
        fs::write(bench.path().join("dirty.txt"), "dirty\n").unwrap();
        let told = bench.holds();
        let mut waiting = Command::new("cmd")
            .args(["/D", "/Q", "/K"])
            .current_dir(bench.path())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let at_once = remove_within(&bench.session, Some(&told), Duration::ZERO);
        assert_eq!(at_once, Err(Stays::Refused));
        assert!(bench.path().join("dirty.txt").is_file());
        assert!(bench.has(OWN));

        // The lock went with the first try: take it again, as the Session would have it.
        let lock = bench.session.lock.clone().unwrap();
        bench.inside(&["worktree", "lock", "--reason", &lock, "."]);
        std::thread::scope(|scope| {
            let removal = scope.spawn(|| remove(&bench.session, Some(&told)));
            waiting.kill().unwrap();
            waiting.wait().unwrap();
            assert_eq!(removal.join().unwrap(), Ok(()));
        });
        assert!(!bench.path().exists());
    }
}
