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

/// `git update-index --split-index`: the index names a second file that holds most of it.
#[test]
fn a_split_index_is_read_with_the_file_it_names() {
    let mut work = Work::new("changes-split", &[("a.txt", "1\n"), ("b.txt", "1\n")]);
    work.git(&["update-index", "--split-index"]);
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
    let diff = work.diff(|work| {
        work.write("b.txt", "2\n");
        work.git(&["add", "b.txt"]);
    });
    assert_eq!(work.told(&diff), ["Updated b.txt +1 -1"]);
}

/// A clone that borrows its objects, and references that lie in no files of their own.
#[test]
fn borrowed_objects_and_a_reference_table_are_read() {
    let mut work = Work::new("changes-borrowed", &[("a.txt", "1\n")]);
    work.git(&["clone", "-q", "--shared", ".", "clone"]);
    work.root = work.root.join("clone");
    work.git(&["config", "core.autocrlf", "false"]);
    work.git(&["refs", "migrate", "--ref-format=reftable"]);
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
}

/// `git sparse-checkout --sparse-index`: a file that the checkout leaves out changes when a command
/// writes it, as git says too.
#[test]
fn a_file_outside_a_sparse_checkout_is_told_of() {
    let files = [("in/a.txt", "1\n"), ("out/deep/b.txt", "1\n")];
    let mut work = Work::new("changes-sparse", &files);
    work.git(&["sparse-checkout", "init", "--cone", "--sparse-index"]);
    work.git(&["sparse-checkout", "set", "in"]);
    let outside = work.root.join("out");
    assert!(!outside.exists());
    let diff = work.diff(|work| {
        work.write("in/a.txt", "2\n");
        work.write("out/deep/b.txt", "2\n");
    });
    let told = ["Updated in/a.txt +1 -1", "Updated out/deep/b.txt +1 -1"];
    assert_eq!(work.told(&diff), told);
    let diff = work.diff(|_| fs::remove_dir_all(&outside).unwrap());
    assert_eq!(work.told(&diff), ["Deleted out/deep/b.txt +0 -1"]);
}

/// Esc in the first read says nothing of the repository, and none of a person's stops counts as a
/// read that was late.
#[test]
fn a_repository_is_read_again_after_a_person_stopped_a_read() {
    let mut work = Work::new("changes-stopped", &[("a.txt", "1\n")]);
    let temporary = work.scratch.0.join("tmp");
    let root = work.root.clone();
    for _ in 0..=MOST_LATE {
        let stopped = work.known.before(&root, &temporary, &|| true);
        assert!(stopped.expect("a repository").is_none());
    }
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
}

/// [`LIMIT`] is for all that is read before a command, not for each git and each file, and a
/// repository that needs longer is left alone after [`MOST_LATE`] commands.
#[test]
fn the_time_before_a_command_is_limited_as_a_whole() {
    let mut work = Work::new("changes-limit", &[("a.txt", "1\n")]);
    for at in 0..40 {
        work.write(&format!("loose{at}.txt"), "1\n");
    }
    let temporary = work.scratch.0.join("tmp");
    let root = work.root.clone();
    // Each look at Esc takes as long as a slow disk does.
    let slow = || {
        std::thread::sleep(Duration::from_millis(100));
        false
    };
    for _ in 0..MOST_LATE {
        let start = Instant::now();
        let before = work.known.before(&root, &temporary, &slow);
        assert!(before.expect("a repository").is_none());
        let took = start.elapsed();
        assert!(took < LIMIT + Duration::from_secs(1), "{took:?}");
    }
    assert!(work.known.before(&root, &temporary, &|| false).is_none());
}

/// A name that is not UTF-8 cannot be shown, and keeps nothing else from being told.
#[test]
fn a_name_that_is_not_text_is_left_out() {
    let mut work = Work::new("changes-name", &[("a.txt", "1\n")]);
    let list = work.scratch.0.join("names");
    let object = "0cfbf08886fca9a91cb753ec8734c84fcbe52c9f";
    fs::write(
        &list,
        [b"100644 ", object.as_bytes(), b"\tn\xff.txt\n"].concat(),
    )
    .unwrap();
    let output = Command::new("git")
        .args(["update-index", "--index-info"])
        .current_dir(&work.root)
        .stdin(fs::File::open(&list).unwrap())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let diff = work.diff(|work| work.write("a.txt", "2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +1 -1"]);
    assert_eq!(diff.more, 0);
}

/// Other line ends are a change of every line where git does not change them itself, and another
/// mode counts as a change whose lines are not shown.
#[test]
fn other_line_ends_and_another_mode_are_changes() {
    let mut work = Work::new("changes-bytes", &[("a.txt", "1\n2\n"), ("b.txt", "1\n")]);
    let diff = work.diff(|work| work.write("a.txt", "1\r\n2\r\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +2 -2"]);
    let diff = work.diff(|work| work.write("a.txt", "1\n2\n"));
    assert_eq!(work.told(&diff), ["Updated a.txt +2 -2"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let diff = work.diff(|work| {
            let mode = fs::Permissions::from_mode(0o755);
            fs::set_permissions(work.root.join("b.txt"), mode).unwrap();
        });
        assert_eq!((diff.files.len(), diff.more), (0, 1));
    }
}

/// What stands in the index for a file kept elsewhere is no text of that file.
#[test]
fn the_pointer_to_a_file_kept_elsewhere_is_not_shown() {
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 2\n";
    let mut work = Work::new("changes-pointer", &[("a.txt", pointer)]);
    let diff = work.diff(|work| work.write("a.txt", "1\n"));
    assert_eq!((diff.files.len(), diff.more), (0, 1));
}

/// A killed process leaves its folders, and a later one can have its number.
#[test]
fn a_folder_another_process_left_is_neither_used_nor_removed() {
    let mut work = Work::new("changes-folder", &[("a.txt", "1\n")]);
    let temporary = work.scratch.0.join("tmp");
    let left = |at: usize| temporary.join(format!("{OWN}{}-{at}", std::process::id()));
    for at in 0..300 {
        fs::create_dir_all(left(at)).unwrap();
        fs::write(left(at).join("kept"), "").unwrap();
    }
    let root = work.root.clone();
    let before = work.known.before(&root, &temporary, &|| false).unwrap();
    drop(before.expect("a folder of its own"));
    assert!((0..300).all(|at| left(at).join("kept").exists()));
}

#[test]
fn folders_left_long_ago_are_removed_and_nothing_else() {
    let scratch = Scratch::new("changes-sweep");
    let long_ago = SystemTime::now() - LEFT_BEHIND - Duration::from_secs(60);
    let folder = |name: &str, old: bool| {
        let folder = scratch.0.join(name);
        fs::create_dir_all(&folder).unwrap();
        if old {
            let mut options = fs::File::options();
            options.write(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                // FILE_FLAG_BACKUP_SEMANTICS opens a folder.
                options.custom_flags(0x0200_0000);
            }
            #[cfg(unix)]
            options.write(false).read(true);
            options
                .open(&folder)
                .unwrap()
                .set_modified(long_ago)
                .unwrap();
        }
        folder
    };
    let gone = folder("bash-diff-12-3", true);
    let kept = [
        folder("bash-diff-12-4", false),
        folder("bash-diff-12-x", true),
        folder("bash-diff-12", true),
        folder("other-12-3", true),
    ];
    sweep(&scratch.0);
    assert!(!gone.exists());
    assert!(kept.iter().all(|folder| folder.exists()));
}

/// The temporary folder may lie in the repository, also when it is named in another way.
#[test]
fn ryuzis_own_files_are_no_change() {
    let work = Work::new("changes-own", &[("a.txt", "1\n")]);
    for temporary in [work.root.join("sub").join("tmp"), work.root.clone()] {
        #[cfg(windows)]
        let temporary = PathBuf::from(temporary.to_string_lossy().to_uppercase());
        let mut known = Repositories::default();
        let before = known.before(&work.root, &temporary, &|| false);
        let before = before.unwrap().expect("its state in time");
        assert!(before.held.is_empty(), "{:?}", before.held.keys());
        // As another Session has one at the same time.
        let beside = Own::create(&before.layout, &temporary, "").unwrap();
        let diff = known.since(&before, &|| false);
        assert!(diff.is_empty(), "{diff:?}");
        drop(beside);
    }
}

/// The variables for git that Ryuzi was started with, which name another repository, a file to
/// write to and programs. The test runs itself again with them.
#[test]
fn a_persons_variables_for_git_change_nothing() {
    const ROOT: &str = "RYUZI_TEST_CHANGES_ROOT";
    if let Some(root) = env::var_os(ROOT).map(PathBuf::from) {
        let temporary = root.parent().unwrap().join("tmp");
        let mut known = Repositories::default();
        let before = known.before(&root, &temporary, &|| false).unwrap();
        fs::write(root.join("a.txt"), "2\n").unwrap();
        let diff = known.since(&before.expect("its state"), &|| false);
        assert_eq!(diff.files.len(), 1, "{diff:?}");
        assert!(diff.files[0].path.ends_with("a.txt"));
        return;
    }
    let work = Work::new("changes-variables", &[("a.txt", "1\n")]);
    let other = Work::new("changes-variables-other", &[("b.txt", "1\n")]);
    let mark = work.scratch.0.join("started");
    let program = format!("touch '{}'", mark.display().to_string().replace('\\', "/"));
    let trace = work.scratch.0.join("trace");
    let other_index = fs::read(other.root.join(".git/index")).unwrap();
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "--nocapture"])
        .arg("adapters::output::git::changes::tests::a_persons_variables_for_git_change_nothing")
        .env(ROOT, &work.root)
        .env("GIT_DIR", other.root.join(".git"))
        .env("GIT_WORK_TREE", &other.root)
        .env("GIT_INDEX_FILE", other.root.join(".git/index"))
        .env("GIT_TRACE", &trace)
        .env("GIT_TRACE2_EVENT", &trace)
        .env("GIT_EXTERNAL_DIFF", &program)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.fsmonitor")
        .env("GIT_CONFIG_VALUE_0", &program)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{output:?}");
    assert!(said.contains("1 passed"), "{said}");
    assert!(!mark.exists() && !trace.exists());
    assert!(other_index == fs::read(other.root.join(".git/index")).unwrap());
}

/// A command that removes the repository, or its folder, has a diff that could not be made.
#[test]
fn a_repository_that_is_gone_after_the_command_is_not_compared() {
    for whole in [false, true] {
        let mut work = Work::new(&format!("changes-gone-{whole}"), &[("a.txt", "1\n")]);
        let temporary = work.scratch.0.join("tmp");
        let root = work.root.clone();
        let before = work.known.before(&root, &temporary, &|| false).unwrap();
        let gone = if whole { root } else { root.join(".git") };
        fs::remove_dir_all(gone).unwrap();
        let diff = work.known.since(&before.unwrap(), &|| false);
        assert_eq!(diff, ShellDiff::unavailable());
    }
}

/// `npm install` where no rule leaves its files out: they are counted, and only the first are read.
#[test]
fn thousands_of_new_files_are_counted_without_being_read() {
    let mut work = Work::new("changes-crowd", &[("a.txt", "1\n")]);
    for at in 0..3000 {
        work.write(&format!("z/{}/{at}.js", at % 50), "x\n");
    }
    let diff = work.diff(|work| {
        for at in 0..3000 {
            work.write(&format!("m/{}/{at}.js", at % 50), "x\n");
        }
        work.write("z/0/0.js", "y\n");
    });
    assert_eq!((diff.files.len(), diff.more), (5, 2996));
    assert_eq!((diff.changed.len(), diff.created.len()), (200, 200));
}
