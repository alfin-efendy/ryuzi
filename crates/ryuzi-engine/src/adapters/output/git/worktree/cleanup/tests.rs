//! Every repository here is made below the test root, and nothing outside it is linked to.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::mpsc;
use std::sync::Mutex;

use super::super::tests::ended_process;
use super::super::{make_for_agent, Settings};
use super::*;
use crate::adapters::output::profile::tests::Scratch;
use crate::domain::worktree::resuming::{Start, Stay};

const PERIOD: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn days(count: u64) -> SystemTime {
    SystemTime::now() - DAY * count as u32
}

/// Has the worktree at `path` count as unused since `at`: all that is in it, and what git keeps
/// about it.
fn age(path: &Path, at: SystemTime) {
    let mut folders = vec![path.to_owned()];
    if let Ok(file) = fs::read_to_string(path.join(".git")) {
        folders.extend(file.strip_prefix("gitdir: ").map(|own| own.trim().into()));
    }
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            // Elsewhere a link has no time that could be set.
            let _ = changed(&entry.path(), at);
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            }
        }
        changed(&folder, at).unwrap();
    }
}

/// A repository whose one commit is also on `origin`, a bare one beside it. It ignores the folder
/// `ignored`.
struct Bench {
    scratch: Scratch,
    root: PathBuf,
    made: Cell<u32>,
    /// When every old worktree was last used.
    seeded: SystemTime,
}

/// What a worktree is to somebody who looks for it: its files, what git lists of it and the commit
/// of its branch.
#[derive(Debug, PartialEq)]
struct There {
    files: BTreeMap<PathBuf, Vec<u8>>,
    listed: Option<(Option<String>, Option<String>, bool)>,
    branch: String,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let scratch = Scratch::new(name);
        let root = scratch.0.join("repo");
        fs::create_dir_all(&root).unwrap();
        let bench = Bench {
            scratch,
            root,
            made: Cell::new(0),
            seeded: days(40),
        };
        fs::write(bench.root.join("a.txt"), "a\n").unwrap();
        fs::create_dir(bench.root.join("sub")).unwrap();
        fs::write(bench.root.join("sub").join("b.txt"), "b\n").unwrap();
        fs::write(bench.root.join(".gitignore"), "ignored/\nlinked\n.ryuzi/\n").unwrap();
        let origin = bench.scratch.0.join("origin.git").display().to_string();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "core.autocrlf", "false"],
            // `named` sets the files' times after git last looked at them, which changes their
            // change times. In another second than before, git would take the files for changed.
            &["config", "core.trustctime", "false"],
            &["config", "user.name", "Probe"],
            &["config", "user.email", "probe@example.invalid"],
            &["add", "-A"],
            &["commit", "-q", "-m", "first"],
            &["init", "-q", "--bare", &origin],
            &["remote", "add", "origin", &origin],
            &["push", "-q", "origin", "main"],
        ] {
            bench.git(args);
        }
        bench
    }

    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let git = Git::at(&self.root).expect("git on PATH");
        git.run(dir, args)
            .unwrap_or_else(|error| panic!("git {args:?}: {error}"))
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.root, args)
    }

    /// The worktree `name` as Ryuzi made it for an agent whose process ended 40 days ago without
    /// removing it, with nothing done in it.
    fn named(&self, name: &str) -> PathBuf {
        let settings = Settings {
            base_ref_head: true,
            ..Settings::default()
        };
        let pid = std::process::id();
        let made = make_for_agent(&self.root, name, &settings, pid, &|| false)
            .unwrap_or_else(|why| panic!("{why:?}"));
        self.git(&["worktree", "unlock", &made.path.to_string_lossy()]);
        age(&made.path, self.seeded);
        // Git looks at the files again, and does so no more while they keep that time.
        self.git_in(&made.path, &["update-index", "-q", "--refresh"]);
        age(&made.path, self.seeded);
        made.path
    }

    /// One more sub-agent's worktree.
    fn agent(&self) -> PathBuf {
        self.made.set(self.made.get() + 1);
        self.named(&format!("agent-a{:016x}", self.made.get()))
    }

    /// A sub-agent's worktree after `change`, 40 days old all the same.
    fn changed(&self, change: impl FnOnce(&Path)) -> PathBuf {
        let path = self.agent();
        change(&path);
        age(&path, self.seeded);
        path
    }

    /// Has `git status` in the worktree at `path`, and in no other, put a file through `filter`.
    fn filtered(&self, path: &Path, filter: &str) {
        self.git(&["config", "extensions.worktreeConfig", "true"]);
        self.git_in(path, &["config", "--worktree", "filter.own.clean", filter]);
        let attributes = self.root.join(".git").join("info").join("attributes");
        fs::write(attributes, "a.txt filter=own\n").unwrap();
        // Git reads the file again, through the filter, since it has another time.
        age(path, days(40));
    }

    fn commit(&self, dir: &Path) -> String {
        fs::write(dir.join("work.txt"), dir.display().to_string()).unwrap();
        self.git_in(dir, &["add", "-A"]);
        self.git_in(dir, &["commit", "-q", "-m", "work"]);
        self.git_in(dir, &["rev-parse", "HEAD"]).trim().to_owned()
    }

    /// Cleans up what is older than 30 days: what the debug log was told.
    fn clean(&self) -> Vec<String> {
        self.clean_within(ANSWER_LIMIT)
    }

    fn clean_within(&self, limit: Duration) -> Vec<String> {
        let log = Mutex::new(Vec::new());
        let tell = |line: &str| log.lock().unwrap().push(line.to_owned());
        let cleanup = Cleanup::of(&self.root, SystemTime::now() - PERIOD, &tell).unwrap();
        let mut cleanup = cleanup.expect("a folder of worktrees");
        cleanup.limit = limit;
        cleanup.run().unwrap();
        log.into_inner().unwrap()
    }

    fn there(&self, path: &Path) -> There {
        let mut files = BTreeMap::new();
        let mut folders = vec![path.to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let kind = entry.file_type().unwrap();
                let held = if kind.is_file() {
                    fs::read(entry.path()).unwrap()
                } else {
                    Vec::new()
                };
                files.insert(entry.path(), held);
                if kind.is_dir() {
                    folders.push(entry.path());
                }
            }
        }
        let listed = listed(&self.git(&LIST)).into_iter();
        let mut listed = listed.filter(|entry| entry.path == path);
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        There {
            files,
            listed: (listed.next()).map(|entry| (entry.branch, entry.lock, entry.locked)),
            branch: self.git(&["branch", "--list", &worktree::branch(&name), "-v"]),
        }
    }

    /// Nothing is left of the worktree at `path`: no folder under any name, no registration and no
    /// branch.
    fn assert_gone(&self, path: &Path) {
        let there = self.there(path);
        assert!(!path.exists() && there.files.is_empty(), "{there:?}");
        assert_eq!(
            (there.listed, there.branch.as_str()),
            (None, ""),
            "{path:?}"
        );
        let name = path.file_name().unwrap();
        for folder in [path.parent().unwrap(), &self.root.join(".git/worktrees")] {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let left = entry.file_name().to_string_lossy().into_owned();
                assert!(!left.ends_with(&*name.to_string_lossy()), "{left}");
            }
        }
    }

    /// A cleanup leaves the worktree at `path` as it is, because of `why`, while it takes another
    /// one of the same repository.
    fn assert_kept(&self, path: &Path, why: &str) {
        let (other, before) = (self.agent(), self.there(path));
        let log = self.clean();
        assert_eq!(self.there(path), before, "{log:?}");
        self.assert_gone(&other);
        self.assert_told(&log, path, why);
    }

    fn assert_told(&self, log: &[String], path: &Path, why: &str) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let told = |line: &&String| line.starts_with("Kept") && line.contains(&name);
        let told = log.iter().find(told).map(String::as_str);
        assert!(told.is_some_and(|line| line.contains(why)), "{log:?}");
    }
}

#[test]
fn an_old_worktree_without_work_goes_with_its_branch() {
    let bench = Bench::new("cleanup-old");
    let path = bench.agent();
    let before = bench.there(&bench.root).files;
    let log = bench.clean();
    bench.assert_gone(&path);
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[1].starts_with("Removed") && log[1].contains("agent-a0000000000000001"));
    // The main checkout has every file it had but the worktree's and git's own.
    let ours = |files: BTreeMap<PathBuf, Vec<u8>>| -> Vec<PathBuf> {
        let [git, worktrees] = [".git", ".ryuzi/worktrees"].map(|dir| bench.root.join(dir));
        (files.into_keys())
            .filter(|file| !file.starts_with(&git) && !file.starts_with(&worktrees))
            .collect()
    };
    assert_eq!(ours(bench.there(&bench.root).files), ours(before));
    assert_eq!(
        bench.git(&["branch", "--format=%(refname:short)"]),
        "main\n"
    );
}

#[test]
fn a_workflows_agents_worktree_goes_too() {
    let bench = Bench::new("cleanup-workflow");
    let path = bench.named("wf_1a2b3c4d-5e6-1");
    bench.clean();
    bench.assert_gone(&path);
}

/// The times git kept of its files are other ones, as after a copy of the folder: git reads the
/// files again and must not write that down, which would make the worktree young.
#[test]
fn a_worktree_whose_index_is_out_of_date_goes() {
    let bench = Bench::new("cleanup-stale-index");
    let path = bench.agent();
    age(&path, days(50));
    bench.clean();
    bench.assert_gone(&path);
}

/// What the repository ignores is nobody's work (every, ignored).
#[test]
fn ignored_files_keep_no_worktree() {
    let bench = Bench::new("cleanup-ignored");
    let path = bench.changed(|path| {
        let folder = path.join("ignored").join("deep");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("note.txt"), "note").unwrap();
        // One that cannot be written to goes as well, wherever it is.
        let top = path.join("linked");
        for file in [folder.join("fixed.txt"), top] {
            fs::write(&file, "fixed").unwrap();
            fixed(&file);
        }
        #[cfg(windows)]
        fixed(&folder);
    });
    let log = bench.clean();
    bench.assert_gone(&path);
    // The debug log is all that tells of them.
    assert!(
        log[0].ends_with("Git ignores in it: ignored, linked."),
        "{log:?}"
    );
}

fn fixed(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

/// Elsewhere than on Windows a file goes by the right to its folder: a removal would stop there.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_emptied_keeps_a_worktree() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let bench = Bench::new("cleanup-not-ours");
    let deep = Path::new("ignored").join("deep");
    let path = bench.changed(|path| {
        fs::create_dir_all(path.join(&deep)).unwrap();
        fs::write(path.join(&deep).join("note.txt"), "note").unwrap();
        fixed(&path.join(&deep));
    });
    bench.assert_kept(&path, "cannot be emptied");
    fs::set_permissions(path.join(&deep), fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_commit_a_remote_has_keeps_no_worktree() {
    let bench = Bench::new("cleanup-pushed");
    let path = bench.changed(|path| {
        bench.commit(path);
        bench.git_in(path, &["push", "-q", "-u", "origin", "HEAD"]);
    });
    let config = || bench.git(&["config", "--local", "--list"]);
    assert!(config().contains("branch.worktree-agent-a"));
    let head = bench.git_in(&path, &["rev-parse", "HEAD"]);
    let log = bench.clean();
    bench.assert_gone(&path);
    assert!(!config().contains("branch.worktree-agent-a"));
    // From this a person can have the branch again.
    let was = format!(
        "worktree-agent-a0000000000000001, which was at {}.",
        head.trim()
    );
    assert!(log[0].contains(&was), "{log:?}");
}

/// Without any remote, a worktree on the commit it was made from has no work (local-only, old).
#[test]
fn the_commit_a_worktree_was_made_from_needs_no_remote() {
    let bench = Bench::new("cleanup-local");
    bench.git(&["remote", "remove", "origin"]);
    let path = bench.agent();
    bench.clean();
    bench.assert_gone(&path);
}

#[test]
fn the_lock_of_an_ended_process_keeps_no_worktree() {
    let bench = Bench::new("cleanup-lock-ended");
    let path = bench.changed(|path| bench.lock(path, &agent_lock(path, ended_process())));
    bench.clean();
    bench.assert_gone(&path);
}

fn agent_lock(path: &Path, pid: u32) -> String {
    worktree::agent_lock_reason(&path.file_name().unwrap().to_string_lossy(), pid)
}

impl Bench {
    fn lock(&self, path: &Path, reason: &str) {
        let path = path.to_string_lossy();
        self.git(&["worktree", "lock", "--reason", reason, &path]);
    }
}

#[test]
fn the_lock_of_a_running_process_keeps_a_worktree() {
    let bench = Bench::new("cleanup-lock-live");
    let path = bench.changed(|path| bench.lock(path, &agent_lock(path, std::process::id())));
    bench.assert_kept(&path, "it is locked");
}

/// A person's lock, a Session's, and that of an ended agent of another name are not the agent's.
#[test]
fn a_lock_of_other_words_keeps_a_worktree() {
    let bench = Bench::new("cleanup-lock-words");
    let ended = ended_process();
    for reason in [
        "kept by hand".to_owned(),
        worktree::lock_reason("agent-a0000000000000002", ended),
        worktree::agent_lock_reason("agent-a00000000000000ff", ended),
    ] {
        let path = bench.changed(|path| bench.lock(path, &reason));
        bench.assert_kept(&path, "it is locked");
    }
}

#[test]
fn a_lock_without_a_reason_keeps_a_worktree() {
    let bench = Bench::new("cleanup-lock-silent");
    let path = bench.changed(|path| {
        bench.git(&["worktree", "lock", &path.to_string_lossy()]);
    });
    bench.assert_kept(&path, "it is locked");
}

#[test]
fn a_young_worktree_stays() {
    let bench = Bench::new("cleanup-young");
    let path = bench.agent();
    changed(&path, days(29)).unwrap();
    bench.assert_kept(&path, "it is not old");
}

/// Work below its top does not change the folder of a worktree, by which alone the comparator
/// judges its age: every seed of the recording has new files in an old folder.
#[test]
fn a_worktree_in_which_something_changed_lately_stays() {
    let bench = Bench::new("cleanup-inside");
    for lately in ["sub/b.txt", "sub", "ignored/deep/note.txt", "ignored/deep"] {
        let path = bench.changed(|path| {
            let folder = path.join("ignored").join("deep");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("note.txt"), "note").unwrap();
        });
        changed(&path.join(lately), days(29)).unwrap();
        bench.assert_kept(&path, "it is not old");
    }
}

/// A person who commits and pushes in a kept worktree leaves nothing in it that is only there; git
/// tells that they were there. Its upkeep of the repository tells nothing.
#[test]
fn a_worktree_git_worked_in_lately_stays() {
    let bench = Bench::new("cleanup-worked-in");
    let path = bench.agent();
    bench.git_in(&path, &["commit", "-q", "--allow-empty", "-m", "work"]);
    bench.git_in(&path, &["push", "-q", "origin", "HEAD"]);
    bench.assert_kept(&path, "it is not old");
    let path = bench.agent();
    bench.git(&["gc", "-q"]);
    bench.git(&["reflog", "expire", "--all"]);
    bench.git(&["worktree", "list"]);
    bench.clean();
    bench.assert_gone(&path);
}

/// The process that holds a lock may run on another machine that shares the folder, where this one
/// cannot look for it.
#[test]
fn a_lock_that_was_taken_lately_keeps_a_worktree() {
    let bench = Bench::new("cleanup-lock-lately");
    let path = bench.agent();
    bench.lock(&path, &agent_lock(&path, ended_process()));
    bench.assert_kept(&path, "it is not old");
}

#[test]
fn a_changed_file_keeps_a_worktree() {
    let bench = Bench::new("cleanup-modified");
    let path = bench.changed(|path| fs::write(path.join("a.txt"), "other\n").unwrap());
    // It is looked at where it is: Windows would not move a folder with an open file in it.
    #[cfg(windows)]
    let _open = File::open(path.join("a.txt")).unwrap();
    bench.assert_kept(&path, "a.txt");
}

#[cfg(target_os = "linux")]
#[test]
fn an_open_file_keeps_an_otherwise_clean_worktree() {
    let bench = Bench::new("cleanup-open-file");
    let path = bench.agent();
    let _open = File::open(path.join("a.txt")).unwrap();
    bench.assert_kept(&path, "has a file of it open");
}

#[test]
fn a_deleted_file_keeps_a_worktree() {
    let bench = Bench::new("cleanup-deleted");
    let path = bench.changed(|path| fs::remove_file(path.join("a.txt")).unwrap());
    bench.assert_kept(&path, "a.txt");
}

#[test]
fn a_staged_file_keeps_a_worktree() {
    let bench = Bench::new("cleanup-staged");
    let path = bench.changed(|path| {
        fs::write(path.join("new.txt"), "new\n").unwrap();
        bench.git_in(path, &["add", "new.txt"]);
    });
    bench.assert_kept(&path, "new.txt");
}

#[test]
fn an_untracked_file_keeps_a_worktree() {
    let bench = Bench::new("cleanup-untracked");
    // A person's display preference hides none.
    bench.git(&["config", "status.showUntrackedFiles", "no"]);
    let path = bench.changed(|path| fs::write(path.join("note.txt"), "note\n").unwrap());
    bench.assert_kept(&path, "note.txt");
}

/// Git only warns of a folder whose path is too long for it, and tells of nothing in it.
#[cfg(windows)]
#[test]
fn a_file_git_cannot_reach_keeps_a_worktree() {
    let bench = Bench::new("cleanup-long");
    let status = ["-c", "core.longpaths=false", "status", "--porcelain"];
    let path = bench.changed(|path| {
        let mut folder = path.join("notes");
        while folder.as_os_str().len() < 300 {
            folder.push("a".repeat(40));
        }
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("note.txt"), "note").unwrap();
        assert_eq!(bench.git_in(path, &status), "");
    });
    bench.assert_kept(&path, "notes");
}

/// A program that git asks about a file may know better than git's answer.
#[test]
fn a_warning_of_git_status_keeps_a_worktree() {
    let bench = Bench::new("cleanup-warned");
    let path = bench.agent();
    bench.filtered(&path, "echo unsure >&2; cat");
    bench.assert_kept(&path, "git status says \"unsure\"");
}

/// The folder that a worktree is moved to has a longer name: git still finds every file there.
#[cfg(windows)]
#[test]
fn a_worktree_whose_paths_just_fit_goes() {
    let bench = Bench::new("cleanup-fits");
    let place = bench.root.join(".ryuzi/worktrees/agent-a0000000000000001");
    // A path of Windows has 259 characters at most.
    let mut room = 259 - place.as_os_str().len() - 1;
    let mut file = PathBuf::new();
    while room > 70 {
        file.push("a".repeat(40));
        room -= 41;
    }
    file.push("b".repeat(room));
    fs::create_dir_all(bench.root.join(&file).parent().unwrap()).unwrap();
    fs::write(bench.root.join(&file), "deep\n").unwrap();
    bench.git(&["add", "-A"]);
    bench.git(&["commit", "-q", "-m", "deep"]);
    let path = bench.agent();
    assert_eq!(path.join(&file).as_os_str().len(), 259);
    assert!(path.join(&file).is_file());
    bench.clean();
    bench.assert_gone(&path);
}

/// git status says nothing of a change in a file it was told to assume unchanged or to skip.
#[test]
fn a_file_git_was_told_not_to_look_at_keeps_a_worktree() {
    let bench = Bench::new("cleanup-hidden");
    for hide in ["--assume-unchanged", "--skip-worktree"] {
        let path = bench.changed(|path| {
            bench.git_in(path, &["update-index", hide, "a.txt"]);
            fs::write(path.join("a.txt"), "other\n").unwrap();
            assert_eq!(bench.git_in(path, &["status", "--porcelain"]), "");
        });
        bench.assert_kept(&path, "a.txt");
    }
}

/// The `sparsePaths` setting leaves files out of a worktree, which is no change.
#[test]
fn a_file_left_out_of_a_sparse_checkout_keeps_no_worktree() {
    let bench = Bench::new("cleanup-sparse");
    let path = bench.changed(|path| {
        bench.git_in(path, &["sparse-checkout", "set", "--cone", "nothing"]);
        assert!(!path.join("sub").exists());
    });
    bench.clean();
    bench.assert_gone(&path);
}

#[test]
fn a_commit_no_remote_has_keeps_a_worktree() {
    let bench = Bench::new("cleanup-commit");
    let path = bench.changed(|path| {
        bench.commit(path);
    });
    bench.assert_kept(&path, "a commit that is on no remote");
}

/// The branch would take the last name of the commit it was made from with it: the comparator
/// lets it go (dropped), Ryuzi does not.
#[test]
fn a_commit_that_nothing_else_has_keeps_a_worktree() {
    let bench = Bench::new("cleanup-dropped");
    bench.commit(&bench.root);
    let path = bench.agent();
    bench.git(&["reset", "-q", "--hard", "HEAD~1"]);
    bench.assert_kept(&path, "nothing else has its commit");
}

#[test]
fn a_worktree_that_does_not_say_where_it_started_stays() {
    let bench = Bench::new("cleanup-no-base");
    for base in [None, Some("main")] {
        let path = bench.agent();
        let file = bench.own(&path).join(worktree::BASE_FILE);
        match base {
            None => fs::remove_file(file).unwrap(),
            Some(text) => fs::write(file, text).unwrap(),
        }
        bench.assert_kept(&path, "the commit it was made from is not known");
    }
}

impl Bench {
    /// The git directory of the worktree at `path`.
    fn own(&self, path: &Path) -> PathBuf {
        PathBuf::from(
            self.git_in(path, &["rev-parse", "--absolute-git-dir"])
                .trim(),
        )
    }
}

/// An entry of the stash outlives the worktree, but only this one's branch says where it belongs.
#[test]
fn a_stash_made_in_it_keeps_a_worktree() {
    let bench = Bench::new("cleanup-stash");
    for args in [
        &["stash", "push", "-q"][..],
        &["stash", "push", "-q", "-m", "later"],
    ] {
        let path = bench.changed(|path| {
            fs::write(path.join("a.txt"), "other\n").unwrap();
            bench.git_in(path, args);
        });
        bench.assert_kept(&path, "a stash was made in it");
    }
}

#[test]
fn a_worktree_with_a_detached_head_stays() {
    let bench = Bench::new("cleanup-detached");
    let path = bench.changed(|path| {
        bench.git_in(path, &["checkout", "-q", "--detach"]);
    });
    bench.assert_kept(&path, "it is on no branch");
}

#[test]
fn a_worktree_on_another_branch_stays() {
    let bench = Bench::new("cleanup-other-branch");
    let path = bench.changed(|path| {
        bench.git_in(path, &["checkout", "-q", "-b", "mine"]);
    });
    bench.assert_kept(&path, "it is on the branch mine");
    assert!(bench.git(&["branch", "--list", "mine"]).contains("mine"));
}

/// Its branch would go from under the other checkout.
#[test]
fn a_worktree_whose_branch_is_checked_out_twice_stays() {
    let bench = Bench::new("cleanup-twice");
    let path = bench.agent();
    let other = bench.scratch.0.join("other").display().to_string();
    let branch = "worktree-agent-a0000000000000001";
    bench.git(&["worktree", "add", "-q", "--force", &other, branch]);
    bench.assert_kept(&path, "another checkout is on its branch");
}

/// A merge that waits for its commit, with nothing in git status.
#[test]
fn an_operation_that_is_not_finished_keeps_a_worktree() {
    let bench = Bench::new("cleanup-merging");
    let path = bench.changed(|path| {
        bench.git_in(path, &["commit", "-q", "--allow-empty", "-m", "side"]);
        let side = bench.git_in(path, &["rev-parse", "HEAD"]);
        bench.git_in(path, &["reset", "-q", "--hard", "HEAD~1"]);
        bench.git_in(
            path,
            &["merge", "-q", "--no-ff", "--no-commit", side.trim()],
        );
        assert_eq!(bench.git_in(path, &["status", "--porcelain"]), "");
    });
    bench.assert_kept(&path, "MERGE_HEAD");
    // What git leaves of the others, and while another git writes the index or HEAD.
    let left = [
        "MERGE_AUTOSTASH",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "BISECT_LOG",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "index.lock",
        "HEAD.lock",
    ];
    let others: Vec<_> = (left.iter())
        .map(|left| {
            let path = bench.changed(|path| fs::write(bench.own(path).join(left), "").unwrap());
            (left, bench.there(&path), path)
        })
        .collect();
    let log = bench.clean();
    for (left, before, path) in others {
        assert_eq!(bench.there(&path), before, "{log:?}");
        bench.assert_told(&log, &path, left);
    }
}

#[test]
fn a_ref_of_its_own_keeps_a_worktree() {
    let bench = Bench::new("cleanup-own-ref");
    let path = bench.changed(|path| {
        bench.git_in(path, &["update-ref", "refs/worktree/kept", "HEAD"]);
    });
    bench.assert_kept(&path, "refs of its own");
}

impl Bench {
    /// A repository with a commit of its own in `folder`.
    fn nested(&self, folder: &Path) {
        fs::create_dir_all(folder).unwrap();
        self.git_in(folder, &["init", "-q"]);
        self.git_in(folder, &["config", "user.name", "Probe"]);
        self.git_in(folder, &["config", "user.email", "probe@example.invalid"]);
        self.commit(folder);
    }
}

/// Also where git status says nothing of it; the comparator deletes it there (nested-ignored).
#[test]
fn another_repository_in_it_keeps_a_worktree() {
    let bench = Bench::new("cleanup-nested");
    let path = bench.changed(|path| bench.nested(&path.join("ignored").join("deep")));
    bench.assert_kept(&path, "another repository");
    let path = bench.changed(|path| {
        let bare = path.join("ignored").join("bare.git").display().to_string();
        bench.git(&["clone", "-q", "--bare", ".", &bare]);
    });
    bench.assert_kept(&path, "another repository");
    let path = bench.changed(|path| bench.nested(&path.join("inner")));
    bench.assert_kept(&path, "inner");
    for kind in [".hg", ".jj", ".svn"] {
        let path = bench.changed(|path| {
            fs::create_dir_all(path.join("ignored").join("other").join(kind)).unwrap();
        });
        bench.assert_kept(&path, "another repository");
    }
}

#[test]
fn a_submodule_keeps_a_worktree() {
    let bench = Bench::new("cleanup-submodule");
    bench.nested(&bench.scratch.0.join("part"));
    let part = bench.scratch.0.join("part").display().to_string();
    let allowed = ["-c", "protocol.file.allow=always"];
    let add = ["submodule", "--quiet", "add", &part, "part"];
    bench.git(&[&allowed[..], &add].concat());
    bench.git(&["commit", "-q", "-m", "part"]);
    // Not checked out here, and then checked out.
    let path = bench.agent();
    bench.assert_kept_alone(&path, "part is a submodule");
    let update = ["submodule", "--quiet", "update", "--init"];
    bench.git_in(&path, &[&allowed[..], &update].concat());
    changed(&path, days(40)).unwrap();
    bench.assert_kept_alone(&path, "modules");
}

impl Bench {
    /// As [`assert_kept`](Bench::assert_kept) where no worktree of the repository can go.
    fn assert_kept_alone(&self, path: &Path, why: &str) {
        let before = self.there(path);
        let log = self.clean();
        assert_eq!(self.there(path), before, "{log:?}");
        self.assert_told(&log, path, why);
    }
}

/// Worktrees of `-w` and EnterWorktree, those a person or the comparator made, and folders git
/// knows nothing of. None is even spoken of.
#[test]
fn only_a_worktree_with_an_agents_name_goes() {
    let bench = Bench::new("cleanup-names");
    let named = [
        "mywork",
        "agent-mywork",
        "wf_1-1",
        "agent-ahelper-0000000000000001",
    ];
    let mut stay: Vec<PathBuf> = named.map(|name| bench.named(name)).to_vec();
    let elsewhere = bench.scratch.0.join("agent-a00000000000000aa");
    let comparators = bench.root.join(".claude/worktrees/agent-a00000000000000bb");
    for path in [elsewhere, comparators] {
        let branch = worktree::branch(&path.file_name().unwrap().to_string_lossy());
        let target = path.to_string_lossy();
        bench.git(&["worktree", "add", "-q", "-b", &branch, &target]);
        let from = bench.git(&["rev-parse", "HEAD"]);
        fs::write(bench.own(&path).join(worktree::BASE_FILE), from).unwrap();
        age(&path, days(40));
        stay.push(path);
    }
    let managed = bench.root.join(".ryuzi").join("worktrees");
    for (name, file) in [
        ("agent-a00000000000000cc", true),
        ("agent-a00000000000000dd", false),
    ] {
        let path = managed.join(name);
        fs::create_dir(&path).unwrap();
        if file {
            fs::write(path.join("mine.txt"), "mine").unwrap();
        }
        age(&path, days(40));
        stay.push(path);
    }
    let before: Vec<There> = stay.iter().map(|path| bench.there(path)).collect();
    let agent = bench.agent();
    let log = bench.clean();
    bench.assert_gone(&agent);
    let after: Vec<There> = stay.iter().map(|path| bench.there(path)).collect();
    assert_eq!(after, before);
    assert!(stay.iter().all(|path| path.is_dir()));
    assert_eq!(log.len(), 2, "{log:?}");
}

/// A folder that git lists there but that somebody deleted is git's to forget.
#[test]
fn a_worktree_whose_folder_is_gone_is_left_to_git() {
    let bench = Bench::new("cleanup-gone");
    let path = bench.agent();
    fs::remove_dir_all(&path).unwrap();
    bench.assert_kept(&path, "agent-a0000000000000001");
}

/// Junctions, which need no privilege and which git follows when it deletes.
#[cfg(windows)]
mod links {
    use super::super::super::tests::junction;
    use super::*;

    /// A folder outside the repository with a file in it.
    fn outside(bench: &Bench) -> PathBuf {
        let outside = bench.scratch.0.join("outside");
        fs::create_dir_all(outside.join("deep")).unwrap();
        fs::write(outside.join("deep").join("kept.txt"), "kept").unwrap();
        outside
    }

    /// Links in the ignored part of a worktree go, and what they lead to stays (link-inside).
    #[test]
    fn a_link_deep_in_a_worktree_goes_without_what_it_leads_to() {
        let bench = Bench::new("cleanup-link-inside");
        let outside = outside(&bench);
        let path = bench.changed(|path| {
            let deep = path.join("ignored").join("one").join("two");
            fs::create_dir_all(&deep).unwrap();
            junction(&deep.join("away"), &outside);
            junction(&path.join("linked"), &outside);
            // To the worktree itself and to the repository around it.
            junction(&deep.join("up"), path);
            junction(&deep.join("root"), &bench.root);
        });
        let before = bench.there(&outside).files;
        bench.clean();
        bench.assert_gone(&path);
        assert_eq!(bench.there(&outside).files, before);
        assert_eq!(before.len(), 2);
        assert!(bench.root.join("a.txt").is_file());
    }

    /// Git goes through a junction and tells of what it finds there, so of an empty folder nothing.
    #[test]
    fn a_link_that_git_says_nothing_of_keeps_a_worktree() {
        let bench = Bench::new("cleanup-link-unsaid");
        let empty = bench.scratch.0.join("empty");
        fs::create_dir(&empty).unwrap();
        let path = bench.changed(|path| {
            junction(&path.join("away"), &empty);
            assert_eq!(bench.git_in(path, &["status", "--porcelain"]), "");
        });
        bench.assert_kept(&path, "git says nothing of");
        assert!(path.join("away").is_dir());
    }

    /// The files of a volume are not the worktree's, also where git ignores them.
    #[test]
    fn a_volume_mounted_in_it_keeps_a_worktree() {
        let bench = Bench::new("cleanup-volume");
        let path = bench.changed(|path| {
            fs::create_dir(path.join("ignored")).unwrap();
            mounted(&path.join("ignored").join("volume"));
        });
        bench.assert_kept(&path, "a volume is mounted");
    }

    /// Makes at `link` what Windows keeps for a volume that is mounted in a folder. This one is on no
    /// machine, so that the link leads nowhere; `mklink` makes none like it.
    fn mounted(link: &Path) {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        const SET_REPARSE_POINT: u32 = 0x0009_00A4;
        fs::create_dir(link).unwrap();
        let volume = r"\??\Volume{00000000-0000-0000-0000-000000000000}\";
        let name: Vec<u16> = volume.encode_utf16().collect();
        let length = 2 * name.len() as u16;
        // The tag of a mount point, the length of what follows it, and where the name stands.
        let mut data = vec![0x0003, 0xA000, length + 12, 0, 0, length, length + 2, 0];
        data.extend(name);
        data.extend([0, 0]);
        let folder = File::options()
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(link)
            .unwrap();
        let mut returned = 0;
        let set = unsafe {
            windows_sys::Win32::System::IO::DeviceIoControl(
                folder.as_raw_handle(),
                SET_REPARSE_POINT,
                data.as_ptr().cast(),
                2 * data.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(set, 0, "{}", io::Error::last_os_error());
    }

    /// A junction in the place of an agent's folder, to a worktree elsewhere that git lists there
    /// or to a folder of anybody's.
    #[test]
    fn a_link_in_the_place_of_a_worktree_is_not_followed() {
        let bench = Bench::new("cleanup-link-worktree");
        let path = bench.agent();
        let moved = bench.scratch.0.join("moved");
        fs::rename(&path, &moved).unwrap();
        changed(&moved, days(40)).unwrap();
        junction(&path, &moved);
        changed(&path, days(40)).unwrap();
        let before = bench.there(&moved).files;
        bench.assert_kept(&path, "leads elsewhere");
        assert_eq!(bench.there(&moved).files, before);

        let other = path.with_file_name("agent-a00000000000000ee");
        let outside = outside(&bench);
        junction(&other, &outside);
        bench.clean();
        assert!(other.join("deep").join("kept.txt").is_file());
    }

    /// The folder of the worktrees, the project folder above it or the git directory leads out of
    /// the repository. No agent's lock is put there either, which its end could not find.
    #[test]
    fn worktrees_behind_a_link_are_not_looked_at() {
        for part in [".ryuzi\\worktrees", ".ryuzi", ".git"] {
            let bench = Bench::new(&format!("cleanup-link-above-{}", part.len()));
            let path = bench.agent();
            let above = bench.root.join(part);
            let moved = bench.scratch.0.join("moved");
            fs::rename(&above, &moved).unwrap();
            junction(&above, &moved);
            let before = bench.there(&path);
            assert!(!before.files.is_empty() && before.listed.is_some());
            let refused = remove_old(&bench.root, days(30), &|line| panic!("{line}"));
            assert!(refused.is_err_and(|why| why.contains("leads elsewhere")));
            assert_eq!(bench.there(&path), before);
            if part != ".git" {
                assert!(hold(&path, std::process::id()).is_none());
                assert_eq!(bench.there(&path), before);
            }
        }
    }

    /// A link that comes in the way while the files go is not followed, and a file that is gone by
    /// then is no reason to stop.
    #[test]
    fn nothing_is_deleted_behind_a_link() {
        let bench = Bench::new("cleanup-link-late");
        let outside = outside(&bench);
        let before = bench.there(&outside).files;
        let place = fs::canonicalize(&bench.root).unwrap().join("ignored");
        fs::create_dir(&place).unwrap();
        junction(&place.join("linked"), &outside);
        for behind in ["linked/deep/kept.txt", "linked/deep"] {
            let refused = delete(&place, Path::new(behind)).unwrap_err();
            assert!(refused.to_string().contains("leads elsewhere"), "{refused}");
        }
        assert!(empty(&place.join("linked"), &BTreeSet::new()).is_err());
        delete(&place, Path::new("gone")).unwrap();
        assert_eq!(bench.there(&outside).files, before);
        delete(&place, Path::new("linked")).unwrap();
        assert!(outside.join("deep").is_dir() && !place.join("linked").exists());
    }

    /// The repository itself may be reached through a link or spelled in other letters: what is
    /// deleted is found by its real path all the same.
    #[test]
    fn a_repository_behind_a_link_is_cleaned_up_at_its_place() {
        let bench = Bench::new("cleanup-link-root");
        let path = bench.agent();
        let link = bench.scratch.0.join("link");
        junction(&link, &bench.root);
        remove_old(&link, days(30), &|_| {}).unwrap();
        bench.assert_gone(&path);
        let path = bench.agent();
        let upper = bench.root.to_string_lossy().to_uppercase();
        remove_old(Path::new(&upper), days(30), &|_| {}).unwrap();
        bench.assert_gone(&path);
        assert!(bench.root.join("a.txt").is_file());
    }

    /// Windows does not move a folder that a process works in, at any depth: the comparator deletes
    /// its files (occupied).
    #[test]
    fn a_worktree_a_process_works_in_stays_whole() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        let bench = Bench::new("cleanup-occupied");
        for deep in ["", "sub"] {
            let path = bench.agent();
            // It ends with its input.
            let mut worker = Command::new("cmd")
                .args(["/D", "/Q", "/K", "echo ready"])
                .current_dir(path.join(deep))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
                .spawn()
                .unwrap();
            let mut told = BufReader::new(worker.stdout.take().unwrap());
            let mut line = String::new();
            while !line.contains("ready") {
                line.clear();
                assert!(told.read_line(&mut line).unwrap() > 0);
            }
            bench.assert_kept(&path, "");
            let _ = worker.stdin.take().unwrap().write_all(b"exit\r\n");
            worker.wait().unwrap();
            bench.clean();
            bench.assert_gone(&path);
        }
    }
}

/// Two cleanups that start together: one does the work, and neither hurts it.
#[test]
fn two_cleanups_at_once_take_a_worktree_once() {
    let bench = Bench::new("cleanup-two");
    let gone = [bench.agent(), bench.agent(), bench.agent()];
    let kept = bench.changed(|path| fs::write(path.join("note.txt"), "note").unwrap());
    let before = bench.there(&kept);
    let root = &bench.root;
    let start = std::sync::Barrier::new(3);
    let results: Vec<_> = thread::scope(|scope| {
        let runs = [0; 3].map(|_| {
            scope.spawn(|| {
                start.wait();
                remove_old(root, days(30), &|_| {})
            })
        });
        runs.map(|run| run.join().unwrap()).to_vec()
    });
    assert!(results.iter().any(Result::is_ok), "{results:?}");
    for result in results {
        assert!(result.is_ok() || result.is_err_and(|why| why.contains("another process")));
    }
    for path in &gone {
        bench.assert_gone(path);
    }
    assert_eq!(bench.there(&kept), before);

    let old = bench.agent();
    let before = bench.there(&old);
    let running = lock(&bench.root.join(".git").join(RUNNING), Duration::ZERO).unwrap();
    let refused = remove_old(root, days(30), &|line| panic!("{line}"));
    assert_eq!(refused.unwrap_err(), "another process does it now");
    assert_eq!(bench.there(&old), before);
    drop(running);
}

/// A linked checkout and a submodule have their git directory elsewhere.
#[test]
fn only_a_main_checkout_is_cleaned_up() {
    let bench = Bench::new("cleanup-linked-root");
    let path = bench.agent();
    let linked = bench.scratch.0.join("linked");
    bench.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        &linked.to_string_lossy(),
    ]);
    fs::create_dir_all(linked.join(".ryuzi").join("worktrees")).unwrap();
    let before = bench.there(&path);
    let refused = remove_old(&linked, days(30), &|line| panic!("{line}"));
    assert!(refused.is_err_and(|why| why.contains("not the main checkout")));
    assert_eq!(bench.there(&path), before);
}

/// What git tells of the folder is not of this one: its configuration names another one, where all
/// is as it was committed, or its `.git` leads to another repository.
#[test]
fn a_worktree_where_git_works_elsewhere_stays() {
    let bench = Bench::new("cleanup-works-elsewhere");
    let copy = |folder: &Path| {
        fs::create_dir_all(folder.join("sub")).unwrap();
        for file in ["a.txt", ".gitignore", "sub/b.txt"] {
            fs::copy(bench.root.join(file), folder.join(file)).unwrap();
        }
    };
    let elsewhere = bench.scratch.0.join("elsewhere");
    copy(&elsewhere);
    bench.git(&["config", "extensions.worktreeConfig", "true"]);
    let path = bench.changed(|path| {
        let set = ["config", "--worktree", "core.worktree"];
        bench.git_in(path, &[&set[..], &[&elsewhere.to_string_lossy()]].concat());
        fs::write(path.join("a.txt"), "other\n").unwrap();
        assert_eq!(bench.git_in(path, &["status", "--porcelain"]), "");
    });
    bench.assert_kept(&path, "git works in another folder there");

    let other = bench.scratch.0.join("other");
    copy(&other);
    bench.nested(&other);
    let path = bench.agent();
    let leads = format!("gitdir: {}\n", other.join(".git").display());
    fs::write(path.join(".git"), leads.replace('\\', "/")).unwrap();
    bench.assert_kept(&path, "git works in another folder there");
}

/// An agent that enters its old worktree again while the cleanup is about to move it: the cleanup
/// waits for it, looks once more and leaves it, be it that the agent locked it or only marked it.
#[test]
fn an_agent_that_comes_while_the_cleanup_looks_keeps_its_worktree() {
    for (locks, why) in [(true, "it is locked"), (false, "it is not old")] {
        let bench = Bench::new(&format!("cleanup-entered-{locks}"));
        let path = bench.agent();
        let common = bench.root.join(".git");
        let entering = lock(&common.join(ENTERING), Duration::ZERO).unwrap();
        let (tell, told) = mpsc::channel();
        let root = bench.root.clone();
        let run = thread::spawn(move || {
            remove_old(&root, days(30), &|line| tell.send(line.to_owned()).unwrap()).unwrap()
        });
        // It has looked at the worktree by then and waits.
        assert!(told.recv_timeout(Duration::from_secs(3)).is_err());
        assert!(!run.is_finished() && path.is_dir());
        match locks {
            true => bench.lock(&path, &agent_lock(&path, std::process::id())),
            false => changed(&path, SystemTime::now()).unwrap(),
        }
        // It is not moved at all: Windows would refuse that, for another reason.
        let _open = File::open(path.join("a.txt")).unwrap();
        drop(entering);
        run.join().unwrap();
        bench.assert_told(&[told.recv().unwrap()], &path, why);
        assert!(path.join("sub").join("b.txt").is_file());
    }
}

/// A sub-agent that goes on in its old worktree holds it: its folder is young again, and it is
/// locked for as long as the run takes.
#[test]
fn a_worktree_that_is_entered_again_is_young_and_held() {
    let bench = Bench::new("cleanup-held");
    let path = bench.agent();
    let held = hold(&path, std::process::id()).expect("the worktree");
    assert_eq!(held.path, path);
    let lock = Some(agent_lock(&path, std::process::id()));
    assert_eq!(bench.there(&path).listed.unwrap().1, lock);
    // A second run in it does not take the lock from the first.
    assert!(hold(&path, std::process::id()).is_none());
    changed(&path, days(40)).unwrap();
    bench.assert_kept(&path, "it is locked");
    super::super::unlock(&held).unwrap();
    assert!(enter(&path));
    bench.assert_kept(&path, "it is not old");
    // The lock of an ended run holds nothing any more: this one takes its place.
    let path = bench.changed(|path| bench.lock(path, &agent_lock(path, ended_process())));
    let held = hold(&path, std::process::id()).expect("the worktree of an ended run");
    let lock = Some(agent_lock(&path, std::process::id()));
    assert_eq!(bench.there(&path).listed.unwrap().1, lock);
    super::super::unlock(&held).unwrap();
    // Another worktree is not Ryuzi's to mark, and one that is gone is told as gone.
    let comparators = bench.root.join(".claude/worktrees/agent-a00000000000000bb");
    bench.git(&["worktree", "add", "-q", &comparators.to_string_lossy()]);
    for other in [bench.named("mywork"), comparators] {
        changed(&other, days(40)).unwrap();
        let at = || fs::metadata(&other).unwrap().modified().unwrap();
        let before = at();
        assert!(enter(&other) && hold(&other, 1).is_none());
        assert_eq!(at(), before);
    }
    assert!(!enter(
        &bench.root.join(".ryuzi/worktrees/agent-a00000000000000ff")
    ));
}

/// A run of a workflow that is resumed enters the worktree of its agent again.
#[test]
fn a_workflows_agent_enters_its_old_worktree_young() {
    let bench = Bench::new("cleanup-reentered");
    let path = bench.named("wf_1a2b3c4d-5e6-1");
    let (settings, pid) = (Settings::default(), std::process::id());
    let again = make_for_agent(&bench.root, "wf_1a2b3c4d-5e6-1", &settings, pid, &|| false);
    assert_eq!(again.unwrap().path, path);
    bench.git(&["worktree", "unlock", &path.to_string_lossy()]);
    bench.assert_kept(&path, "it is not old");
}

/// The steps of a removal, each as a run that ended right after it leaves the worktree.
struct Interrupted<'a> {
    bench: &'a Bench,
    path: PathBuf,
    aside: PathBuf,
}

impl Interrupted<'_> {
    fn new(bench: &Bench) -> Interrupted<'_> {
        let path = bench.agent();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let aside = path.with_file_name(aside(&name));
        Interrupted { bench, path, aside }
    }

    fn moved(self) -> Self {
        let [from, to] = [&self.path, &self.aside].map(|path| path.to_string_lossy());
        self.bench.git(&["worktree", "move", &from, &to]);
        self
    }

    fn detached(self) -> Self {
        let head = self.bench.git(&["rev-parse", "HEAD"]);
        let detach = ["update-ref", "--no-deref", "HEAD", head.trim()];
        self.bench.git_in(&self.aside, &detach);
        self
    }

    fn without_branch(self) -> Self {
        let name = self
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        self.bench
            .git(&["branch", "-q", "-D", &worktree::branch(&name)]);
        self
    }

    fn half_empty(self) -> Self {
        fs::remove_file(self.aside.join("a.txt")).unwrap();
        self
    }

    /// Nothing is left but the file by which git knows the folder.
    fn empty(self) -> Self {
        fs::remove_dir_all(self.aside.join("sub")).unwrap();
        for file in ["a.txt", ".gitignore"] {
            fs::remove_file(self.aside.join(file)).unwrap();
        }
        assert_eq!(fs::read_dir(&self.aside).unwrap().count(), 1);
        self
    }
}

/// A run that ended in the middle, at any step: the next one goes on with it, and git lists
/// nothing that is not there.
#[test]
fn a_removal_that_was_interrupted_is_finished_by_the_next_run() {
    let bench = Bench::new("cleanup-interrupted");
    let renamed = Interrupted::new(&bench);
    fs::rename(&renamed.path, &renamed.aside).unwrap();
    let steps = [
        renamed,
        Interrupted::new(&bench).moved(),
        Interrupted::new(&bench).moved().detached(),
        Interrupted::new(&bench).moved().detached().without_branch(),
        (Interrupted::new(&bench).moved().detached().without_branch()).half_empty(),
        (Interrupted::new(&bench).moved().detached().without_branch()).empty(),
        {
            let bare = Interrupted::new(&bench).moved().detached().without_branch();
            let bare = bare.empty();
            fs::remove_file(bare.aside.join(".git")).unwrap();
            bare
        },
        {
            let gone = Interrupted::new(&bench).moved().detached().without_branch();
            fs::remove_dir_all(&gone.aside).unwrap();
            gone
        },
    ];
    let log = bench.clean();
    for step in &steps {
        bench.assert_gone(&step.path);
    }
    let ends = (log.iter()).filter(|line| !line.starts_with("Removing"));
    let ends: Vec<_> = ends.collect();
    assert!(
        ends.iter().all(|line| line.starts_with("Removed")),
        "{log:?}"
    );
    assert_eq!(ends.len(), steps.len());
    let managed = bench.root.join(".ryuzi").join("worktrees");
    assert_eq!(fs::read_dir(managed).unwrap().count(), 0);
}

/// One that was moved aside and then locked or written to goes back whole.
#[test]
fn a_worktree_that_was_moved_aside_and_changed_goes_back() {
    let bench = Bench::new("cleanup-back");
    let moved = Interrupted::new(&bench).moved();
    bench.lock(&moved.aside, "kept by hand");
    age(&moved.aside, days(40));
    let log = bench.clean();
    bench.assert_told(&log, &moved.path, "it is locked");
    assert!(moved.path.join("a.txt").is_file() && !moved.aside.exists());
    let there = bench.there(&moved.path).listed.unwrap();
    assert_eq!(there.1.as_deref(), Some("kept by hand"));
    bench.git(&["worktree", "unlock", &moved.path.to_string_lossy()]);
    bench.clean();
    bench.assert_gone(&moved.path);
    let moved = Interrupted::new(&bench).moved();
    fs::write(moved.aside.join("note.txt"), "note").unwrap();
    age(&moved.aside, days(40));
    let log = bench.clean();
    assert_eq!(fs::read(moved.path.join("note.txt")).unwrap(), b"note");
    assert!(moved.path.join("a.txt").is_file() && !moved.aside.exists());
    let there = bench.there(&moved.path);
    assert!(there.listed.is_some_and(|(branch, ..)| branch.is_some()));
    assert!(!there.branch.is_empty());
    assert!(
        log[0].starts_with("Kept") && log[0].contains("note.txt"),
        "{log:?}"
    );
    // One whose files had begun to go stays where it is with what was written to it.
    let begun = (Interrupted::new(&bench).moved().detached().without_branch()).half_empty();
    fs::write(begun.aside.join("note.txt"), "note").unwrap();
    bench.clean();
    assert_eq!(fs::read(begun.aside.join("note.txt")).unwrap(), b"note");
    assert!(begun.aside.join("sub").join("b.txt").is_file());
}

/// One that has to go back finds something of anybody's at its place: both stay where they are, and
/// it goes back once its place is free.
#[test]
fn a_worktree_that_was_moved_aside_goes_over_nothing() {
    let bench = Bench::new("cleanup-place-taken");
    let moved = Interrupted::new(&bench).moved();
    fs::write(moved.aside.join("note.txt"), "note").unwrap();
    age(&moved.aside, days(40));
    fs::create_dir(&moved.path).unwrap();
    fs::write(moved.path.join("mine.txt"), "mine").unwrap();
    let both = || [&moved.path, &moved.aside].map(|path| bench.there(path));
    let before = both();
    let log = bench.clean();
    assert_eq!(both(), before, "{log:?}");
    assert!(log[0].contains("is not removed yet"), "{log:?}");
    fs::remove_dir_all(&moved.path).unwrap();
    bench.clean();
    assert_eq!(fs::read(moved.path.join("note.txt")).unwrap(), b"note");
    assert!(moved.path.join("a.txt").is_file() && !moved.aside.exists());
}

/// The branch of one that was moved aside goes only as far as it was looked at, and not from under
/// another checkout.
#[test]
fn a_branch_that_went_on_after_an_interrupted_cleanup_stays() {
    let bench = Bench::new("cleanup-branch-on");
    let begun = Interrupted::new(&bench).moved().detached();
    let branch = "refs/heads/worktree-agent-a0000000000000001";
    let on = bench.git(&["commit-tree", "-p", branch, "-m", "on", "main^{tree}"]);
    bench.git(&["update-ref", branch, on.trim()]);
    let log = bench.clean();
    assert!(!begun.aside.exists(), "{log:?}");
    assert_eq!(bench.git(&["rev-parse", branch]), on);

    let begun = Interrupted::new(&bench).moved().detached();
    let other = bench.scratch.0.join("other");
    let branch = "worktree-agent-a0000000000000002";
    bench.git(&["worktree", "add", "-q", &other.to_string_lossy(), branch]);
    let log = bench.clean();
    assert!(!begun.aside.exists(), "{log:?}");
    assert_eq!(
        bench.git_in(&other, &["status", "--short", "-b"]),
        format!("## {branch}\n")
    );
}

/// Git runs a program of the person's over a file while the cleanup looks for the last time, and
/// that one makes a commit: the worktree goes back with it.
#[test]
fn a_commit_made_during_the_last_look_keeps_a_worktree() {
    let bench = Bench::new("cleanup-commit-late");
    let path = bench.agent();
    let late = "case \"$PWD\" in *.removing-*) \
                git update-ref HEAD $(git commit-tree -p HEAD -m late HEAD^{tree});; esac; cat";
    bench.filtered(&path, late);
    let files = bench.there(&path).files;
    let log = bench.clean();
    assert_eq!(bench.there(&path).files, files, "{log:?}");
    let branch = "worktree-agent-a0000000000000001";
    let made = bench.git_in(&path, &["log", "-1", "--format=%s", branch]);
    let on = bench.git_in(&path, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!((made.trim(), on.trim()), ("late", branch));
}

/// Somebody who could not wait until a worktree was looked at again marked it all the same.
#[test]
fn a_worktree_that_was_moved_aside_and_entered_goes_back() {
    let bench = Bench::new("cleanup-marked");
    let moved = Interrupted::new(&bench).moved();
    changed(&moved.aside, SystemTime::now()).unwrap();
    let log = bench.clean();
    assert!(moved.path.join("a.txt").is_file() && !moved.aside.exists());
    bench.assert_told(&log, &moved.path, "it is not old");
}

/// One whose branch cannot be taken from it goes back, since nothing is gone yet.
#[cfg(windows)]
#[test]
fn a_worktree_git_cannot_let_go_of_goes_back() {
    use std::os::windows::fs::OpenOptionsExt;
    let bench = Bench::new("cleanup-head-held");
    let path = bench.agent();
    let before = bench.there(&path);
    // Others may read the file, and not replace it: 1 is FILE_SHARE_READ.
    let head = bench.own(&path).join("HEAD");
    let held = File::options().read(true).share_mode(1).open(head).unwrap();
    let log = bench.clean();
    assert_eq!(bench.there(&path), before, "{log:?}");
    bench.assert_told(&log, &path, "HEAD");
    drop(held);
    bench.clean();
    bench.assert_gone(&path);
}

/// A process that ends just when it asks git something leaves no git behind that waits for good.
#[cfg(windows)]
#[test]
fn a_process_that_ends_leaves_no_question_behind() {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    const TEST: &str = "adapters::output::git::worktree::cleanup::tests::\
                        a_process_that_ends_leaves_no_question_behind";
    const ASKS: &str = "RYUZI_TEST_ASKS_GIT";
    if let Some(root) = env::var_os(ASKS).map(PathBuf::from) {
        // The process that asks, until it is ended.
        let ask = || {
            let cleanup = Cleanup::of(&root, days(0), &|_| {}).unwrap().unwrap();
            while cleanup.ask(&["version"]).is_ok() {
                fs::write(root.join("asks"), "").unwrap();
            }
        };
        return thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(ask);
            }
        });
    }
    let bench = Bench::new("cleanup-asks");
    bench.agent();
    let asks = bench.root.join("asks");
    for round in 0..12 {
        let mut process = Command::new(env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env(ASKS, &bench.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        while !asks.exists() {
            assert!(process.try_wait().unwrap().is_none(), "it asks nothing");
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(3 * round));
        process.kill().unwrap();
        process.wait().unwrap();
        fs::remove_file(&asks).unwrap();
        // Each git it started holds the end of this pipe that writes, as long as it is there.
        let mut stderr = process.stderr.take().unwrap();
        let (tell, all_ended) = mpsc::channel();
        thread::spawn(move || tell.send(io::copy(&mut stderr, &mut io::sink()).is_ok()));
        let ended = all_ended.recv_timeout(Duration::from_secs(20));
        assert_eq!(ended, Ok(true), "round {round}");
    }
}

/// A deletion that stops in the middle, here at a file that somebody has open, leaves nothing that
/// git would take for a new file: the next run goes on with it. One of the ignored folders is so by
/// a rule of its own, and one of the files is tracked.
#[cfg(windows)]
#[test]
fn a_removal_that_stopped_at_a_file_in_use_is_finished_later() {
    use std::os::windows::fs::OpenOptionsExt;
    let bench = Bench::new("cleanup-in-use");
    let folders = [".own", "ignored"];
    let path = bench.changed(|path| {
        for folder in folders {
            fs::create_dir_all(path.join(folder).join("deep")).unwrap();
            fs::write(path.join(folder).join("deep").join("held.txt"), "held").unwrap();
        }
        fs::write(path.join(".own").join(".gitignore"), "*\n").unwrap();
    });
    // While a file in it is open, Windows does not move a folder: this one is opened later.
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let aside = path.with_file_name(aside(&name));
    let [from, to] = [&path, &aside].map(|path| path.to_string_lossy());
    bench.git(&["worktree", "move", &from, &to]);
    for file in [".own/deep/held.txt", "ignored/deep/held.txt", "sub/b.txt"] {
        let file = aside.join(file);
        let held = File::options().read(true).share_mode(1).open(&file);
        let held = held.unwrap();
        let log = bench.clean();
        assert!(file.is_file(), "{log:?}");
        assert!(log[1].contains("is not removed yet"), "{log:?}");
        drop(held);
    }
    let log = bench.clean();
    bench.assert_gone(&path);
    assert!(log.last().unwrap().starts_with("Removed"), "{log:?}");
}

/// Between a cleanup that was ended in the middle and the next one an agent may come to the
/// worktree: it goes on in it while all of it is there, and else makes a new one of the name.
#[test]
fn an_agent_that_comes_after_an_interrupted_cleanup_has_its_worktree() {
    let bench = Bench::new("cleanup-comes-after");
    let pid = std::process::id();
    for told in [false, true] {
        let mut whole = Interrupted::new(&bench);
        match told {
            true => whole = whole.moved(),
            false => fs::rename(&whole.path, &whole.aside).unwrap(),
        }
        let held = hold(&whole.path, pid).expect("the worktree");
        assert_eq!(held.path, whole.path);
        assert!(whole.path.join("a.txt").is_file() && !whole.aside.exists());
        super::super::unlock(&held).unwrap();
        bench.assert_kept(&whole.path, "it is not old");
    }
    for half_empty in [false, true] {
        let mut begun = Interrupted::new(&bench).moved().detached();
        if half_empty {
            begun = begun.half_empty();
        }
        assert!(hold(&begun.path, pid).is_none() && !enter(&begun.path));
        let path = bench.named(&begun.path.file_name().unwrap().to_string_lossy());
        fs::write(path.join("note.txt"), "note").unwrap();
        let before = bench.there(&path);
        assert!(!before.branch.is_empty());
        bench.clean();
        assert!(!begun.aside.exists());
        assert_eq!(bench.there(&path), before);
    }
}

/// A look at the worktree that takes long costs nobody who comes to it more than a moment: the
/// cleanup gives it back.
#[test]
fn an_agent_that_comes_during_a_long_look_has_its_worktree_at_once() {
    let bench = Bench::new("cleanup-comes-during");
    let moved = Interrupted::new(&bench).moved();
    // Before the long look, the cleanup asks the system whether a process has the folder open. This
    // one has while it marks the folder, so it comes only once git is at the file.
    let asked = bench.root.join(".git").join("asked");
    let begun = asked.display().to_string().replace('\\', "/");
    bench.filtered(&moved.aside, &format!(": > '{begun}'; sleep 600"));
    let (root, path) = (&bench.root, &moved.path);
    let log = thread::scope(|scope| {
        let run = scope.spawn(move || {
            let log = Mutex::new(Vec::new());
            let tell = |line: &str| log.lock().unwrap().push(line.to_owned());
            remove_old(root, days(30), &tell).unwrap();
            log.into_inner().unwrap()
        });
        while !asked.is_file() {
            assert!(!run.is_finished());
            thread::sleep(Duration::from_millis(5));
        }
        let started = Instant::now();
        let held = hold(path, std::process::id()).expect("the worktree");
        assert!(started.elapsed() < Duration::from_secs(20));
        assert!(held.path.join("a.txt").is_file());
        run.join().unwrap()
    });
    bench.assert_told(&log, &moved.path, "it is not old");
}

/// A look through many files ends for that as well.
#[test]
fn a_look_through_the_files_ends_when_somebody_comes() {
    let bench = Bench::new("cleanup-comes-files");
    let name = bench.agent().file_name().unwrap().to_owned();
    let cleanup = Cleanup::of(&bench.root, days(30), &|_| {});
    let cleanup = cleanup.unwrap().unwrap();
    let place = cleanup.managed.join(name);
    let files = Files {
        tracked: ["a.txt", ".gitignore", "sub/b.txt"]
            .map(PathBuf::from)
            .into(),
        ignored: BTreeSet::new(),
    };
    cleanup.watched.replace(Some(place.clone()));
    assert_eq!(
        cleanup.only_files(&place, &files, true),
        Ok(BTreeSet::new())
    );
    changed(&place, SystemTime::now()).unwrap();
    let ended = cleanup.only_files(&place, &files, true);
    assert_eq!(ended, Err(WANTED.to_owned()));
}

/// Whoever enters another worktree in the meantime waits for that look a little and goes on, and
/// whoever makes a new one does not wait.
#[test]
fn an_agent_that_enters_another_worktree_does_not_wait_for_a_long_look() {
    let bench = Bench::new("cleanup-comes-beside");
    let path = bench.agent();
    let looking = lock(&bench.root.join(".git").join(ENTERING), Duration::ZERO);
    let looking = looking.unwrap().unwrap();
    let started = Instant::now();
    assert!(enter(&path));
    bench.agent();
    assert!(started.elapsed() < Duration::from_secs(20));
    drop(looking);
    bench.assert_kept(&path, "it is not old");
}

/// A workflow that is resumed makes the worktree of its agent anew while the old one goes: the new
/// one keeps its branch.
#[test]
fn a_new_worktree_of_the_same_name_keeps_its_branch() {
    let bench = Bench::new("cleanup-again");
    let begun = (Interrupted::new(&bench).moved().detached().without_branch()).half_empty();
    let name = begun
        .path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let path = bench.named(&name);
    fs::write(path.join("note.txt"), "note").unwrap();
    let before = bench.there(&path);
    let log = bench.clean();
    assert!(!begun.aside.exists(), "{log:?}");
    assert_eq!(bench.there(&path), before);
}

/// Also while it is on none, as git has it during a rebase.
#[test]
fn a_new_worktree_of_the_same_name_that_is_on_no_branch_keeps_its_branch() {
    let bench = Bench::new("cleanup-again-detached");
    let begun = (Interrupted::new(&bench).moved().detached().without_branch()).half_empty();
    let name = begun.path.file_name().unwrap().to_string_lossy();
    let path = bench.named(&name);
    bench.git_in(&path, &["checkout", "-q", "--detach"]);
    let before = bench.there(&path);
    let log = bench.clean();
    assert!(!begun.aside.exists(), "{log:?}");
    assert_eq!(bench.there(&path), before);
}

/// A person's Session that goes into the old worktree of an agent, by its name or since it was in
/// it before, makes it young, and waits while a cleanup looks at it.
#[test]
fn a_session_that_comes_to_an_agents_worktree_makes_it_young() {
    let bench = Bench::new("cleanup-session");
    let pid = std::process::id();
    let named = |path: &Path| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let session = super::super::create(&bench.root, Some(&name), &Settings::default(), pid);
        let session = session.unwrap_or_else(|why| panic!("{why:?}"));
        super::super::unlock(&session).unwrap();
        session.path
    };
    let resumed = |path: &Path| {
        let stay = Stay {
            original: bench.root.clone(),
            path: path.to_owned(),
            branch: None,
            made_from: None,
        };
        match super::super::resuming::start(stay, &bench.root) {
            Start::In(session) => session.path,
            Start::Out(_) => panic!("not in {path:?}"),
        }
    };
    let common = bench.root.join(".git");
    for come in [&named as &dyn Fn(&Path) -> PathBuf, &resumed] {
        let path = bench.agent();
        assert_eq!(come(&path), path);
        bench.assert_kept(&path, "it is not old");

        // One that was moved aside goes back while it waits.
        let moved = Interrupted::new(&bench).moved();
        let looking = lock(&common.join(ENTERING), Duration::ZERO)
            .unwrap()
            .unwrap();
        let (git, root) = (Git::at(&bench.root).unwrap(), &bench.root);
        let [from, to] = [&moved.aside, &moved.path].map(|path| path.display().to_string());
        thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(300));
                git.run(root, &["worktree", "move", &from, &to]).unwrap();
                drop(looking);
            });
            assert_eq!(come(&moved.path), moved.path);
        });
        assert!(moved.path.join("a.txt").is_file());
    }
}

/// A folder of anybody's in the way of the move is not moved into.
#[test]
fn a_folder_in_the_way_keeps_a_worktree() {
    let bench = Bench::new("cleanup-in-the-way");
    let path = bench.agent();
    let aside = path.with_file_name(aside("agent-a0000000000000001"));
    fs::create_dir(&aside).unwrap();
    bench.assert_kept(&path, "is there");
    assert_eq!(fs::read_dir(&aside).unwrap().count(), 0);
}

/// A git that does not answer is ended after its limit, and with it what it started; the worktree
/// it was asked about stays and the next one is looked at.
#[test]
fn a_git_that_does_not_answer_keeps_the_worktree() {
    let bench = Bench::new("cleanup-silent");
    let path = bench.agent();
    bench.filtered(&path, "sleep 600");
    let (other, before) = (bench.agent(), bench.there(&path));
    let started = Instant::now();
    let log = bench.clean_within(Duration::from_secs(10));
    assert!(started.elapsed() < Duration::from_secs(300));
    bench.assert_told(&log, &path, "git status did not answer in time");
    assert_eq!(bench.there(&path), before);
    bench.assert_gone(&other);
}

/// Neither a hook of the repository nor its file monitor runs, nor the program that checks a
/// signature, and the environment leads git to no other repository.
#[test]
fn a_cleanup_runs_nothing_the_repository_names() {
    let bench = Bench::new("cleanup-hooks");
    let path = bench.agent();
    let ran = bench.scratch.0.join("ran.txt").display().to_string();
    let ran = ran.replace('\\', "/");
    let script = format!("#!/bin/sh\necho ran >> '{ran}'\n");
    let hook = bench.root.join(".git/hooks/reference-transaction");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    // A stash with a signature, for which git runs the hook as its program too.
    fs::write(bench.root.join("a.txt"), "other\n").unwrap();
    bench.git(&["stash", "push", "-q"]);
    let stash = bench.git(&["cat-file", "commit", "refs/stash"]);
    let signed = bench.scratch.0.join("signed.txt");
    let signature = "\ngpgsig -----BEGIN PGP SIGNATURE-----\n\n";
    fs::write(&signed, stash.replacen("\n\n", signature, 1)).unwrap();
    let write = [
        "hash-object",
        "-t",
        "commit",
        "-w",
        &signed.to_string_lossy(),
    ];
    let stash = bench.git(&write);
    bench.git(&["update-ref", "refs/stash", stash.trim()]);
    bench.git(&["config", "gpg.program", &hook.to_string_lossy()]);
    bench.git(&["config", "log.showSignature", "true"]);
    bench.git(&["config", "core.fsmonitor", &format!("echo ran >> '{ran}'")]);
    let mut proof = String::new();
    for runs in [
        &["update-ref", "refs/heads/proof", "HEAD"][..],
        &["status", "--porcelain"],
        &["stash", "list"],
    ] {
        bench.git(runs);
        let ran = fs::read_to_string(&ran).unwrap();
        assert!(ran.len() > proof.len(), "{runs:?} ran nothing");
        proof = ran;
    }
    bench.clean();
    // The test's own look at the worktree runs them again.
    assert_eq!(fs::read_to_string(&ran).unwrap(), proof);
    bench.assert_gone(&path);
    let cleanup = Cleanup::of(&bench.root, days(30), &|_| {});
    let command = cleanup.unwrap().unwrap().command(&bench.root, &[]);
    let fetches = (command.get_envs()).find(|(name, _)| *name == "GIT_NO_LAZY_FETCH");
    assert_eq!(fetches.unwrap().1, Some(OsStr::new("1")));
    let removed: Vec<_> = (command.get_envs())
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    assert!(
        ELSEWHERE
            .iter()
            .all(|name| removed.contains(&name.to_string())),
        "{removed:?}"
    );
}
