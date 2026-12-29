use super::*;
use crate::adapters::output::profile::tests::Scratch;
use crate::domain::patch::counts;

pub(super) struct Work {
    pub(super) scratch: Scratch,
    pub(super) root: PathBuf,
    known: Repositories,
}

impl Work {
    /// A repository `ws` without a commit.
    pub(super) fn empty(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let root = scratch.0.join("ws");
        fs::create_dir_all(&root).unwrap();
        let work = Self {
            scratch,
            root,
            known: Repositories::default(),
        };
        work.git(&["init", "-q", "-b", "main"]);
        work.git(&["config", "user.email", "t@example.com"]);
        work.git(&["config", "user.name", "t"]);
        work.git(&["config", "core.autocrlf", "false"]);
        work
    }

    /// A repository with the commit of `files`.
    pub(super) fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let work = Self::empty(name);
        for (name, text) in files {
            work.write(name, text);
        }
        work.git(&["add", "-A"]);
        work.git(&["commit", "-q", "-m", "one"]);
        work
    }

    pub(super) fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.scratch.0.join("none"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    }

    pub(super) fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The diff of what `command` does, and that the repository's index stayed as it was unless
    /// the command changed it.
    fn diff(&mut self, command: impl FnOnce(&Self)) -> ShellDiff {
        let temporary = self.scratch.0.join("tmp");
        let index = self.root.join(".git").join("index");
        let state = || (fs::read(&index).ok(), Layout::stamp(&index));
        let start = state();
        let before = self.known.before(&self.root, &temporary, &|| false);
        let before = before.expect("a repository").expect("its state in time");
        assert!(start == state());
        command(self);
        let ran = state();
        let diff = self.known.since(&before, &|| false);
        assert!(ran == state());
        drop(before);
        assert_eq!(fs::read_dir(&temporary).unwrap().count(), 0, "left files");
        diff
    }

    /// The files of `diff` with lines, as `name +added -removed` with the change.
    fn told(&self, diff: &ShellDiff) -> Vec<String> {
        let told = diff.files.iter().map(|file| {
            let (added, removed) = counts(&file.hunks);
            let name = Path::new(&file.path).strip_prefix(&self.root).unwrap();
            let name = name.to_string_lossy().replace('\\', "/");
            format!("{:?} {name} +{added} -{removed}", file.change)
        });
        told.collect()
    }
}

/// fixtures/extensions/bash-file-diff-print.json, setting.
#[test]
fn a_command_is_told_by_the_files_it_changed_alone() {
    let mut work = Work::new(
        "changes-told",
        &[
            ("a.txt", "1\n2\n3\n"),
            ("dirty.txt", "x\n"),
            ("gone.txt", "bye\n"),
        ],
    );
    work.write("dirty.txt", "x\ny\n");
    work.write("loose.txt", "loose\n");
    let diff = work.diff(|work| {
        work.write("a.txt", "1\n2\nthree\n");
        work.write("sub/new.txt", "hello\n");
        fs::remove_file(work.root.join("gone.txt")).unwrap();
    });
    assert_eq!(
        work.told(&diff),
        [
            "Updated a.txt +1 -1",
            "Deleted gone.txt +0 -1",
            "Created sub/new.txt +1 -0"
        ]
    );
    assert_eq!((diff.more, diff.changed.len()), (0, 3));
    assert_eq!((diff.created.len(), diff.deleted.len()), (1, 1));
    // The files that differed before are compared with what they held then.
    let diff = work.diff(|work| {
        work.write("dirty.txt", "x\ny\nz\n");
        work.write("loose.txt", "tight\n");
        // Back to what the index holds.
        work.write("a.txt", "1\n2\n3\n");
    });
    assert_eq!(
        work.told(&diff),
        [
            "Updated a.txt +1 -1",
            "Updated dirty.txt +1 -0",
            "Updated loose.txt +1 -1"
        ]
    );
    assert!(work.diff(|_| ()).is_empty());
}

#[test]
fn a_file_written_again_with_the_same_text_did_not_change() {
    let mut work = Work::new("changes-same", &[("a.txt", "1\n")]);
    work.write("b.txt", "2\n");
    let diff = work.diff(|work| {
        work.write("a.txt", "1\n");
        work.write("b.txt", "2\n");
    });
    assert!(diff.is_empty(), "{diff:?}");
}

/// fixtures/extensions/bash-file-diff-print.json: many files, a binary one and one too long.
#[test]
fn at_most_five_files_hold_lines() {
    let mut work = Work::new("changes-many", &[("a.txt", "1\n")]);
    let diff = work.diff(|work| {
        for at in 1..=8 {
            work.write(&format!("many{at}.txt"), "n\n");
        }
    });
    assert_eq!((diff.files.len(), diff.more), (5, 3));
    assert_eq!(diff.changed.len(), 8);
    let diff = work.diff(|work| work.write("data.bin", b"\0\x01\x02"));
    assert_eq!((diff.files.len(), diff.more), (0, 1));
    assert_eq!(diff.changed, diff.created);
    let diff = work.diff(|work| {
        work.write("long.txt", "x\n".repeat(MOST_LINES + 1));
        work.write("short.txt", "x\n");
    });
    assert_eq!(work.told(&diff), ["Created short.txt +1 -0"]);
    assert_eq!(diff.more, 1);
}

/// fixtures/extensions/bash-file-diff-print.json, no-commit.
#[test]
fn a_repository_without_a_commit_or_an_index_is_compared_too() {
    let mut work = Work::empty("changes-first");
    let diff = work.diff(|work| work.write("a.txt", "1\n"));
    assert_eq!(work.told(&diff), ["Created a.txt +1 -0"]);
    work.git(&["add", "-A"]);
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
}

#[test]
fn a_command_that_moves_the_index_is_compared_with_the_files_before_it() {
    let mut work = Work::new("changes-index", &[("a.txt", "1\n"), ("b.txt", "1\n")]);
    // Adding and committing changes no file.
    work.write("a.txt", "2\n");
    let diff = work.diff(|work| {
        work.git(&["add", "-A"]);
        work.git(&["commit", "-q", "-m", "two"]);
    });
    assert!(diff.is_empty(), "{diff:?}");
    // A commit of what the command itself wrote is told by the files.
    let diff = work.diff(|work| {
        work.write("b.txt", "2\n");
        work.write("c.txt", "new\n");
        work.git(&["add", "-A"]);
        work.git(&["commit", "-q", "-m", "three"]);
        work.git(&["rm", "-q", "a.txt"]);
    });
    assert_eq!(
        work.told(&diff),
        [
            "Deleted a.txt +0 -1",
            "Updated b.txt +1 -1",
            "Created c.txt +1 -0"
        ]
    );
}

#[test]
fn ignored_files_are_left_out_also_once_a_rule_brings_them_to_light() {
    let mut work = Work::new("changes-ignored", &[(".gitignore", "*.log\n")]);
    work.write("old.log", "old\n");
    let old = SystemTime::now() - Duration::from_secs(60);
    let file = fs::File::options()
        .write(true)
        .open(work.root.join("old.log"));
    file.unwrap().set_modified(old).unwrap();
    let diff = work.diff(|work| work.write("run.log", "run\n"));
    assert!(diff.is_empty(), "{diff:?}");
    let diff = work.diff(|work| work.write(".gitignore", "*.tmp\n"));
    assert_eq!(work.told(&diff)[0], "Updated .gitignore +1 -1");
    assert!(!diff.changed.iter().any(|name| name.ends_with("old.log")));
}

/// A checkout with other line ends than the index's is no change, and one of a line is one line.
#[test]
fn line_ends_that_git_changes_are_no_change() {
    let mut work = Work::new("changes-ends", &[("a.txt", "1\n2\n")]);
    work.git(&["config", "core.autocrlf", "true"]);
    fs::remove_file(work.root.join("a.txt")).unwrap();
    work.git(&["checkout", "-q", "--", "a.txt"]);
    assert_eq!(fs::read(work.root.join("a.txt")).unwrap(), b"1\r\n2\r\n");
    let diff = work.diff(|work| work.write("a.txt", "1\r\ntwo\r\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
}

/// No program that the repository names is started, by its configuration, its attributes or its
/// hooks.
#[test]
fn nothing_the_repository_names_is_started() {
    let mut work = Work::new("changes-programs", &[("a.txt", "1\n")]);
    let mark = work.scratch.0.join("started");
    let program = format!("touch '{}'", mark.display().to_string().replace('\\', "/"));
    work.write(".gitattributes", "* filter=evil diff=evil\n");
    for name in [
        "core.fsmonitor",
        "core.pager",
        "diff.external",
        "diff.evil.command",
        "diff.evil.textconv",
        "filter.evil.clean",
        "filter.evil.process",
        "core.hooksPath",
    ] {
        work.git(&["config", name, &program]);
    }
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
    assert!(!mark.exists());
}

#[test]
fn a_linked_worktree_is_compared_by_its_own_index() {
    let work = Work::new("changes-linked", &[("a.txt", "1\n")]);
    work.git(&["worktree", "add", "-q", "../side"]);
    let mut known = Repositories::default();
    let (side, temporary) = (work.scratch.0.join("side"), work.scratch.0.join("tmp"));
    let before = known.before(&side, &temporary, &|| false).unwrap().unwrap();
    fs::write(side.join("a.txt"), "2\n").unwrap();
    let diff = known.since(&before, &|| false);
    assert_eq!(diff.files.len(), 1);
}

#[test]
fn a_folder_outside_a_repository_has_no_diff_and_a_stopped_read_none() {
    let mut work = Work::new("changes-none", &[("a.txt", "1\n")]);
    let temporary = work.scratch.0.join("tmp");
    let outside = work.scratch.0.clone();
    assert!(work.known.before(&outside, &temporary, &|| false).is_none());
    let root = work.root.clone();
    let before = work.known.before(&root, &temporary, &|| false).unwrap();
    let diff = work.known.since(&before.unwrap(), &|| true);
    assert_eq!(diff, ShellDiff::unavailable());
}
