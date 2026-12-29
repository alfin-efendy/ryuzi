//! Every repository here is made below the test root, and nothing outside it is linked to.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::mpsc;
use std::sync::Mutex;

use super::super::tests::ended_process;
use super::super::{make_for_agent, Settings};
use super::*;
use crate::adapters::output::profile::tests::Scratch;

const PERIOD: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn days(count: u64) -> SystemTime {
    SystemTime::now() - DAY * count as u32
}

/// A repository whose one commit is also on `origin`, a bare one beside it. It ignores the folder
/// `ignored`.
struct Bench {
    scratch: Scratch,
    root: PathBuf,
    made: Cell<u32>,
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
        };
        fs::write(bench.root.join("a.txt"), "a\n").unwrap();
        fs::create_dir(bench.root.join("sub")).unwrap();
        fs::write(bench.root.join("sub").join("b.txt"), "b\n").unwrap();
        fs::write(bench.root.join(".gitignore"), "ignored/\nlinked\n.ryuzi/\n").unwrap();
        let origin = bench.scratch.0.join("origin.git").display().to_string();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "core.autocrlf", "false"],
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
        changed(&made.path, days(40)).unwrap();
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
        changed(&path, days(40)).unwrap();
        path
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
        let cleanup = Cleanup::of(&self.root, limit, &tell).unwrap();
        let cleanup = cleanup.expect("a folder of worktrees");
        cleanup.run(SystemTime::now() - PERIOD).unwrap();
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
    assert_eq!(log.len(), 1);
    assert!(log[0].starts_with("Removed") && log[0].contains("agent-a0000000000000001"));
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

/// What the repository ignores is nobody's work (every, ignored).
#[test]
fn ignored_files_keep_no_worktree() {
    let bench = Bench::new("cleanup-ignored");
    let path = bench.changed(|path| {
        let folder = path.join("ignored").join("deep");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("note.txt"), "note").unwrap();
        // One that cannot be written to goes as well.
        let file = folder.join("fixed.txt");
        fs::write(&file, "fixed").unwrap();
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
    });
    bench.clean();
    bench.assert_gone(&path);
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
    bench.clean();
    bench.assert_gone(&path);
    assert!(!config().contains("branch.worktree-agent-a"));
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

#[test]
fn a_changed_file_keeps_a_worktree() {
    let bench = Bench::new("cleanup-modified");
    let path = bench.changed(|path| fs::write(path.join("a.txt"), "other\n").unwrap());
    bench.assert_kept(&path, "a.txt");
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
    // What git leaves of the others, and while another git writes the index.
    let others: Vec<_> = (UNFINISHED[1..].iter())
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
        changed(&path, days(40)).unwrap();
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
        changed(&path, days(40)).unwrap();
        stay.push(path);
    }
    let before: Vec<There> = stay.iter().map(|path| bench.there(path)).collect();
    let agent = bench.agent();
    let log = bench.clean();
    bench.assert_gone(&agent);
    let after: Vec<There> = stay.iter().map(|path| bench.there(path)).collect();
    assert_eq!(after, before);
    assert!(stay.iter().all(|path| path.is_dir()));
    assert_eq!(log.len(), 1, "{log:?}");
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

    /// The folder of the worktrees, or the project folder above it, leads out of the repository.
    #[test]
    fn worktrees_behind_a_link_are_not_looked_at() {
        for part in ["worktrees", ""] {
            let bench = Bench::new(&format!("cleanup-link-above-{}", part.len()));
            let path = bench.agent();
            let above = bench.root.join(".ryuzi").join(part);
            let above = above.components().collect::<PathBuf>();
            let moved = bench.scratch.0.join("moved");
            fs::rename(&above, &moved).unwrap();
            junction(&above, &moved);
            let before = bench.there(&path);
            assert!(!before.files.is_empty() && before.listed.is_some());
            let refused = remove_old(&bench.root, days(30), &|line| panic!("{line}"));
            assert!(refused.is_err_and(|why| why.contains("leads elsewhere")));
            assert_eq!(bench.there(&path), before);
        }
    }

    /// The repository itself may be reached through a link: what is deleted is found by its real
    /// path all the same.
    #[test]
    fn a_repository_behind_a_link_is_cleaned_up_at_its_place() {
        let bench = Bench::new("cleanup-link-root");
        let path = bench.agent();
        let link = bench.scratch.0.join("link");
        junction(&link, &bench.root);
        remove_old(&link, days(30), &|_| {}).unwrap();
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
}

/// An agent that enters its old worktree again while the cleanup is about to move it: the cleanup
/// waits for it, looks once more and leaves it.
#[test]
fn an_agent_that_comes_while_the_cleanup_looks_keeps_its_worktree() {
    let bench = Bench::new("cleanup-entered");
    let path = bench.agent();
    let entering = entering(&path).expect("the lock");
    let (tell, told) = mpsc::channel();
    let root = bench.root.clone();
    let run = thread::spawn(move || {
        remove_old(&root, days(30), &|line| tell.send(line.to_owned()).unwrap()).unwrap()
    });
    // It has looked at the worktree by then and waits.
    assert!(told.recv_timeout(Duration::from_secs(3)).is_err());
    assert!(!run.is_finished() && path.is_dir());
    bench.lock(&path, &agent_lock(&path, std::process::id()));
    drop(entering);
    run.join().unwrap();
    let line = told.recv().unwrap();
    assert!(
        line.starts_with("Kept") && line.contains("locked"),
        "{line}"
    );
    assert!(path.join("a.txt").is_file());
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
    // Another worktree is not Ryuzi's to mark, and one that is gone is told as gone.
    let other = bench.named("mywork");
    let at = || fs::metadata(&other).unwrap().modified().unwrap();
    let before = at();
    assert!(enter(&other) && hold(&other, 1).is_none());
    assert_eq!(at(), before);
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
        {
            let empty = Interrupted::new(&bench).moved().detached().without_branch();
            super::empty(&empty.aside).unwrap();
            empty
        },
        {
            let bare = Interrupted::new(&bench).moved().detached().without_branch();
            super::empty(&bare.aside).unwrap();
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
    assert!(
        log.iter().all(|line| line.starts_with("Removed")),
        "{log:?}"
    );
    assert_eq!(log.len(), steps.len());
    let managed = bench.root.join(".ryuzi").join("worktrees");
    assert_eq!(fs::read_dir(managed).unwrap().count(), 0);
}

/// One that was moved aside and then written to goes back whole.
#[test]
fn a_worktree_that_was_moved_aside_and_changed_goes_back() {
    let bench = Bench::new("cleanup-back");
    let moved = Interrupted::new(&bench).moved();
    fs::write(moved.aside.join("note.txt"), "note").unwrap();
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
    let path = bench.changed(|path| {
        // The filter is this worktree's alone.
        bench.git(&["config", "extensions.worktreeConfig", "true"]);
        bench.git_in(
            path,
            &["config", "--worktree", "filter.slow.clean", "sleep 600"],
        );
        fs::write(
            bench.root.join(".git/info/attributes"),
            "a.txt filter=slow\n",
        )
        .unwrap();
        // git reads the file again, through the filter.
        fs::write(path.join("a.txt"), "a\n").unwrap();
    });
    let (other, before) = (bench.agent(), bench.there(&path));
    let started = Instant::now();
    let log = bench.clean_within(Duration::from_secs(10));
    assert!(started.elapsed() < Duration::from_secs(300));
    bench.assert_told(&log, &path, "git status did not answer in time");
    assert_eq!(bench.there(&path), before);
    bench.assert_gone(&other);
}

/// Neither a hook of the repository nor its file monitor runs, and the environment leads git to no
/// other repository.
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
    bench.git(&["config", "core.fsmonitor", &format!("echo ran >> '{ran}'")]);
    bench.git(&["update-ref", "refs/heads/proof", "HEAD"]);
    bench.git(&["status", "--porcelain"]);
    let proof = fs::read_to_string(&ran).unwrap();
    bench.clean();
    // The test's own look at the worktree runs them again.
    assert_eq!(fs::read_to_string(&ran).unwrap(), proof);
    bench.assert_gone(&path);
    let cleanup = Cleanup::of(&bench.root, ANSWER_LIMIT, &|_| {});
    let command = cleanup.unwrap().unwrap().command(&bench.root, &[]);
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
