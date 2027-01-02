//! A worktree that is there already: what the disk and git say of the folder a resumed Session's
//! journal names, and the one a launch with `-w` names (F12 R56;
//! fixtures/background/worktree-resume-print.json; the rules in
//! [`crate::domain::worktree::resuming`]).

use std::fs;
use std::path::{Path, PathBuf};

use super::{cleanup, owner_ended, Git, Refusal, Registration};
use crate::adapters::output::files;
use crate::domain::removal::lock_pid;
use crate::domain::worktree::resuming::{self, Place, Start, Stay};
use crate::domain::worktree::{self, Session};

/// Where the Session whose journal keeps `stay` starts, resumed from `launch` by this process. Its
/// own worktree is locked for this process unless another holds it: the lock of the ended one would
/// hold nobody off, and `-w` of that name or `rm` could take the worktree away under the Session.
/// The comparator leaves that lock (print-kept-twice). An agent's worktree has no such lock, and is
/// young from now on for the cleanup of old ones.
pub fn start(mut stay: Stay, launch: &Path) -> Start {
    let _entering = cleanup::entering(&stay.path);
    let place = place(&stay, launch);
    // A journal does not say where the Session may write once it leaves the worktree: that is
    // its own repository, or the folder of the launch.
    let back = match &place {
        Place::Checkout { repository, .. } => repository.clone(),
        _ => launch.to_path_buf(),
    };
    let within = fs::canonicalize(&stay.original)
        .is_ok_and(|original| fs::canonicalize(&back).is_ok_and(|back| original.starts_with(back)));
    if !within && !same(&stay.original, launch) {
        stay.original = back;
    }
    let mut start = resuming::start(stay, place);
    if let Start::In(session) = &mut start {
        if let Some(git) = Git::at(&session.repository).filter(|_| session.owned()) {
            // One that cannot be locked is entered all the same.
            let _ = git.lock_for(session, std::process::id());
        }
    }
    start
}

fn place(stay: &Stay, launch: &Path) -> Place {
    let path = &stay.path;
    if linked(path, &stay.original) {
        return Place::Unverified;
    }
    if !path.is_dir() {
        return Place::Gone;
    }
    if files::repository_root(path).is_none() {
        return Place::Plain;
    }
    let found = Git::here(path).and_then(|git| {
        let top = git.run(path, &["rev-parse", "--show-toplevel"]).ok()?;
        let entry = git.registered(path).ok()?;
        Some((PathBuf::from(top.trim()), git.root, entry))
    });
    match found {
        None => Place::Unverified,
        Some((top, ..)) if !same(&top, path) => Place::Elsewhere(top),
        Some((_, repository, Some(entry))) => Place::Checkout {
            left: entry.lock.clone().filter(|_| !entry.held()),
            repository,
        },
        Some(_) if files::repository_root(launch).is_some_and(|root| same(&root, path)) => {
            Place::LaunchCheckout
        }
        // The copy of a worktree: git lists the folder it was copied from (not recorded).
        Some(_) if path.join(".git").is_file() => Place::Unverified,
        Some((_, repository, None)) => Place::Checkout {
            repository,
            left: None,
        },
    }
}

fn same(one: &Path, other: &Path) -> bool {
    let other = fs::canonicalize(other);
    fs::canonicalize(one).is_ok_and(|one| other.is_ok_and(|other| one == other))
}

/// Whether a link leads to `path`: the folder itself, the two above it, which a repository could
/// carry as links, or any folder below the ones it shares with `original`.
fn linked(path: &Path, original: &Path) -> bool {
    let shared = path.ancestors().find(|above| original.starts_with(above));
    let shared = shared.map_or(0, |above| above.ancestors().count());
    let ancestors = path.ancestors().enumerate();
    let own = ancestors.take_while(|(n, at)| *n < 3 || at.ancestors().count() > shared);
    own.map(|(_, at)| at).any(is_link)
}

/// A junction counts as a link.
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

impl Registration {
    /// Whether an owner other than an ended process of a Session in this worktree locks it.
    fn held(&self) -> bool {
        let Some(reason) = &self.lock else {
            return false;
        };
        let folder = self.path.file_name().unwrap_or_default().to_string_lossy();
        let owner = lock_pid(reason).filter(|_| resuming::locks(&folder, reason));
        !owner.is_some_and(|pid| pid == std::process::id() || owner_ended(&self.path, pid))
    }
}

/// The worktree of the name `name` that is there already, entered as it is and locked for the
/// process `pid`; None when there is none. One that another process holds keeps its lock and is
/// not the Session's own (print-w-exists, print-w-exists-held, print-w-exists-dead).
pub(super) fn existing(working: &Path, name: &str, pid: u32) -> Result<Option<Session>, Refusal> {
    let git = files::repository_root(working).and_then(|root| Git::at(&root));
    let Some(git) = git.filter(|_| worktree::refusal(name).is_none()) else {
        return Ok(None);
    };
    let folder = worktree::folder(name);
    let (mut path, mut shown) = (git.root.clone(), PathBuf::new());
    for part in [".ryuzi", "worktrees", &folder] {
        path.push(part);
        shown.push(part);
        if is_link(&path) {
            return Err(Refusal::Creating(resuming::link_in_place(&shown)));
        }
    }
    let Ok(Some(entry)) = git.registered(&path) else {
        return Ok(None);
    };
    let mut session = Session {
        original: working.to_path_buf(),
        branch: entry.branch.clone(),
        repository: git.root.clone(),
        lock: None,
        made_from: None,
        path,
    };
    if entry.held() {
        return Ok(Some(session));
    }
    session.lock.clone_from(&entry.lock);
    git.lock_for(&mut session, pid).map_err(Refusal::Creating)?;
    session.made_from = (entry.branch == resuming::made_on(&session.path))
        .then(|| git.started_at(&session.path, &entry.head))
        .flatten();
    Ok(Some(session))
}

impl Git {
    /// Locks the worktree of `session` for the process `pid`, in place of the lock `session` has.
    fn lock_for(&self, session: &mut Session, pid: u32) -> Result<(), String> {
        if session.lock.is_some() {
            self.unlock(&session.path)?;
            session.lock = None;
        }
        let name = worktree::name(&session.path).unwrap_or_default();
        let lock = worktree::lock_reason(&name, pid);
        let target = session.path.to_string_lossy();
        self.run(
            &self.root,
            &["worktree", "lock", "--reason", &lock, &target],
        )?;
        session.lock = Some(lock);
        Ok(())
    }

    /// The commit the worktree at `path` with the HEAD `head` was made from: the one recorded
    /// with it, or else the last one it shares with the main checkout, so that all its own
    /// commits count as work.
    fn started_at(&self, path: &Path, head: &str) -> Option<String> {
        let recorded = self
            .run(path, &["rev-parse", "--git-path", worktree::BASE_FILE])
            .ok()
            .and_then(|file| fs::read_to_string(path.join(file.trim())).ok());
        let commit = match recorded {
            Some(commit) => commit,
            None => self.run(&self.root, &["merge-base", "HEAD", head]).ok()?,
        };
        let commit = commit.trim();
        crate::domain::removal::is_commit(commit).then(|| commit.to_owned())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::tests::{ended_process, junction};
    use super::super::{create, Settings};
    use super::*;
    use crate::adapters::output::journal::{Entrypoint, Projects, Writer};
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::{Recorder, Store};
    use crate::domain::journal::Record;
    use crate::domain::session::Message;

    /// A repository with the worktree c12wt a Session made in it.
    struct Bench {
        scratch: Scratch,
        root: PathBuf,
        made: Session,
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let scratch = Scratch::new(name);
            let root = repository(&scratch.0.join("repo"));
            let settings = Settings::default();
            let made = create(&root, Some("c12wt"), &settings, std::process::id());
            Bench {
                made: made.unwrap_or_else(|_| panic!("no worktree")),
                scratch,
                root,
            }
        }

        fn git(&self, args: &[&str]) {
            Git::at(&self.root).unwrap().run(&self.root, args).unwrap();
        }

        /// The reason git lists for the lock on the worktree at `path`.
        fn lock(&self, path: &Path) -> Option<String> {
            let git = Git::at(&self.root).unwrap();
            git.registered(path).unwrap().unwrap().lock
        }

        /// git removes the worktree, and the branch stays.
        fn remove(&self) {
            let path = self.made.path.to_string_lossy();
            self.git(&["worktree", "remove", "-f", "-f", &path]);
        }

        fn folder(&self, name: &str) -> PathBuf {
            let folder = self.scratch.0.join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("note.txt"), "note").unwrap();
            folder
        }

        /// Where the Session starts by a journal changed to name the folder `path`.
        fn resumed(&self, path: &Path) -> Start {
            let changed = Stay {
                path: path.to_path_buf(),
                ..Stay::from(&self.made)
            };
            let store = Projects {
                data: self.scratch.0.join("profile"),
                workspace: self.root.clone(),
                entrypoint: Entrypoint::Shell,
                recipient: None,
            };
            let id = "8f14e45f-ceea-467f-a0e6-54c4a0c6b6d5";
            let journal = store.data.join("projects").join("p");
            let journal = journal.join(format!("{id}.jsonl"));
            let _ = fs::remove_file(&journal);
            let writer = Writer::create(journal, &self.root, Entrypoint::Shell);
            let mut recorder = Recorder::new(Box::new(writer));
            recorder.worktree(Some(&changed)).unwrap();
            let prompt = Record::Message(Message::User("Hello.".into()));
            recorder.append(prompt).unwrap();
            drop(recorder);
            let saved = store.find(id).expect("the journal");
            let kept = store.read(&saved).worktree;
            assert_eq!(kept.as_ref(), Some(&changed));
            start(changed, &self.root)
        }

        /// Why the Session does not start at `path`, and whether its journal forgets it.
        fn refused(&self, path: &Path) -> (String, bool) {
            match self.resumed(path) {
                Start::Out(out) => (out.in_print(), out.clears()),
                Start::In(session) => panic!("entered {session:?}"),
            }
        }
    }

    fn repository(root: &Path) -> PathBuf {
        fs::create_dir_all(root).unwrap();
        let git = Git::at(root).expect("git on PATH");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "Probe"],
            &["config", "user.email", "probe@example.invalid"],
            &["commit", "-q", "--allow-empty", "-m", "first"],
        ] {
            git.run(root, args).unwrap();
        }
        root.to_path_buf()
    }

    /// The worktree itself is entered as the Session's own.
    #[test]
    fn a_registered_worktree_is_entered_again() {
        let bench = Bench::new("resumed-kept");
        let Start::In(entered) = bench.resumed(&bench.made.path) else {
            panic!("not entered");
        };
        assert_eq!(entered, bench.made);
        assert!(entered.owned() && entered.lock.is_some());
    }

    /// Its own worktree is locked for the process that resumes the Session, where the one before
    /// left its lock or none is there. Another running process keeps its own, unless it only has
    /// the id of the one before.
    #[test]
    fn the_sessions_own_worktree_is_locked_for_the_process_that_resumes_it() {
        let bench = Bench::new("resumed-locked");
        let path = bench.made.path.clone();
        let shown = path.to_string_lossy().into_owned();
        let lock = || bench.lock(&path);
        let relock = |reason: &str| {
            if lock().is_some() {
                bench.git(&["worktree", "unlock", &shown]);
            }
            bench.git(&["worktree", "lock", "--reason", reason, &shown]);
        };
        let resumed = || match bench.resumed(&path) {
            Start::In(session) => session,
            Start::Out(out) => panic!("{out:?}"),
        };
        let ours = worktree::lock_reason("c12wt", std::process::id());

        relock(&worktree::lock_reason("c12wt", ended_process()));
        assert_eq!(resumed().lock.as_ref(), Some(&ours));
        assert_eq!(lock().as_ref(), Some(&ours));

        bench.git(&["worktree", "unlock", &shown]);
        assert_eq!(resumed().lock.as_ref(), Some(&ours));
        assert_eq!(lock().as_ref(), Some(&ours));

        let mut other = std::process::Command::new("cmd")
            .args(["/D", "/Q", "/K"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        for theirs in [
            worktree::lock_reason("c12wt", other.id()),
            "kept by hand".to_owned(),
        ] {
            relock(&theirs);
            let session = resumed();
            assert_eq!(session.lock, None);
            assert_eq!(lock(), Some(theirs));
            assert!(super::super::remove(&session, true).is_err());
            assert!(path.join(".git").is_file());
        }
        // A process that started after the lock was written only has the id of the ended one.
        relock(&worktree::lock_reason("c12wt", other.id()));
        let file = bench.root.join(".git").join("worktrees").join("c12wt");
        let file = fs::File::options().write(true).open(file.join("locked"));
        let before = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        file.unwrap().set_modified(before).unwrap();
        assert_eq!(resumed().lock.as_ref(), Some(&ours));
        other.kill().unwrap();
        other.wait().unwrap();
    }

    /// The lock of a worktree the Session only entered is not its to take or to release.
    #[test]
    fn the_lock_of_a_worktree_that_is_not_the_sessions_own_stays() {
        let bench = Bench::new("resumed-lock-of-another");
        let git = Git::at(&bench.root).unwrap();
        let far = bench.scratch.0.join("far");
        let path = far.to_string_lossy();
        bench.git(&["worktree", "add", "-q", "-b", "far", &path, "HEAD"]);
        let left = worktree::lock_reason("far", ended_process());
        git.run(&bench.root, &["worktree", "lock", "--reason", &left, &path])
            .unwrap();
        let Start::In(entered) = bench.resumed(&far) else {
            panic!("not entered");
        };
        assert_eq!(entered.lock, None);
        super::super::unlock(&entered).unwrap();
        assert_eq!(bench.lock(&far), Some(left));
    }

    /// A changed journal does not lead the Session into a folder of the repository that is no
    /// worktree of it: one in the worktree's place, any other, the copy of a worktree, which git
    /// does not list, or the main checkout.
    #[test]
    fn a_folder_that_is_no_registered_worktree_is_not_entered() {
        let bench = Bench::new("resumed-plain");
        let copy = bench.folder("copy");
        fs::copy(bench.made.path.join(".git"), copy.join(".git")).unwrap();
        let (why, forgotten) = bench.refused(&copy);
        assert!(why.starts_with("Error: could not verify worktree"), "{why}");
        assert!(!forgotten);

        let (why, forgotten) = bench.refused(&bench.root);
        assert!(why.contains("the checkout this session launched from"));
        assert!(forgotten, "{why}");

        bench.remove();
        let (why, forgotten) = bench.refused(&bench.made.path);
        assert!(why.starts_with("Notice: the worktree"), "{why}");
        assert!(forgotten);

        fs::create_dir_all(&bench.made.path).unwrap();
        let sub = bench.root.join("sub");
        fs::create_dir(&sub).unwrap();
        for folder in [&bench.made.path, &sub] {
            let (why, forgotten) = bench.refused(folder);
            assert!(why.contains("git resolves its working tree to"), "{why}");
            assert!(forgotten);
        }
    }

    /// A link on the way to a folder, or in the worktree's place, is not followed, also when it
    /// leads to a registered worktree. The journal keeps the worktree for another try.
    #[test]
    fn a_folder_behind_a_link_is_not_entered() {
        let bench = Bench::new("resumed-link");
        let worktrees = bench.made.path.parent().unwrap().to_path_buf();
        let aside = worktrees.join("aside");
        junction(&aside, &bench.made.path);
        let alias = bench.scratch.0.join("alias");
        junction(&alias, &bench.root);
        let through = alias.join(r".ryuzi\worktrees\c12wt");
        let away = bench.folder("away");
        let outside = bench.scratch.0.join("outside");
        junction(&outside, &away);
        for folder in [&aside, &through, &outside] {
            let (why, forgotten) = bench.refused(folder);
            assert!(why.starts_with("Error: could not verify worktree"), "{why}");
            assert!(!forgotten);
        }

        // The folder that holds the worktrees moved out of the repository.
        let moved = bench.scratch.0.join("moved");
        fs::rename(&worktrees, &moved).unwrap();
        junction(&worktrees, &moved);
        let (why, _) = bench.refused(&bench.made.path);
        assert!(why.starts_with("Error: could not verify worktree"), "{why}");
        assert!(moved.join(r"c12wt\.git").is_file());
    }

    /// As recorded (print-changed-plain, print-changed-far, print-changed-other), a changed
    /// journal does lead into a folder outside every checkout, a registered worktree elsewhere
    /// and the main checkout of another repository. None of them is the Session's own, so it
    /// removes none, and neither is a worktree under another branch than its name's.
    #[test]
    fn what_a_changed_journal_leads_to_is_not_the_sessions_own() {
        let bench = Bench::new("resumed-changed");
        let far = bench.scratch.0.join("far");
        let path = far.to_string_lossy();
        bench.git(&["worktree", "add", "-q", "-b", "far", &path, "HEAD"]);
        let other = repository(&bench.scratch.0.join("other"));
        let plain = bench.folder("plain");
        for folder in [&far, &other, &plain] {
            let Start::In(entered) = bench.resumed(folder) else {
                panic!("{folder:?} is not entered");
            };
            assert_eq!(&entered.path, folder);
            assert!(!entered.owned(), "{entered:?}");
        }
    }
}
