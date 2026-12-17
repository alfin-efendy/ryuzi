use super::*;
use crate::adapters::output::profile::tests::Scratch;

// Static reading of jA, including the branches disabled in the reference build.
#[test]
fn tracked_local_grants_decision_table() {
    use Answer::*;
    use Entry::{Error, Link, Plain};
    use Process::*;
    let found = |process| Probe {
        executable: Some("first".into()),
        process,
        ..Probe::default()
    };
    let exit = |code, text: &str| Exit(code, text.to_owned());
    let other = || Some(PathBuf::from("second"));
    let untracked = || found(exit(1, "error: pathspec 'x'"));
    let plain = || Facts::default();
    let hit = || Some(found(exit(0, "")));
    let conflict = |process| {
        Some(Probe {
            alternate: other(),
            ..found(process)
        })
    };
    let doubtful = |alternate| {
        Some(Probe {
            doubtful: true,
            alternate,
            ..found(NotStarted)
        })
    };
    let no_repo = "fatal: not a git repository (or any of the parent directories): .git";
    let pathspec = "note\r\nerror: pathspec 'x'";
    #[rustfmt::skip]
    let cases = [
        ("jA real home before link", Facts { home: true, folder: Link, ..plain() }, hit(), Untracked),
        ("jA resolved profile before link", Facts { profile: true, file: Link, ..plain() }, hit(), Untracked),
        ("jA folder symlink", Facts { folder: Link, ..plain() }, None, Tracked),
        ("jA folder lstat non-ENOENT", Facts { folder: Error, ..plain() }, None, Tracked),
        ("jA file symlink", Facts { file: Link, ..plain() }, None, Tracked),
        ("jA file lstat non-ENOENT", Facts { file: Error, ..plain() }, None, Tracked),
        ("jA .git exists", Facts { nested_git: Plain, ..plain() }, None, Tracked),
        ("jA .git symlink", Facts { nested_git: Link, ..plain() }, None, Tracked),
        ("jA .git lstat non-ENOENT", Facts { nested_git: Error, ..plain() }, None, Tracked),
        ("jA QF non-null", Facts { protected_root: true, ..plain() }, None, Tracked),
        ("jA AR diskless", Facts { diskless: true, ..plain() }, None, Tracked),
        ("jA aOe possible bare", Facts { possible_bare: true, ..plain() }, None, Tracked),
        ("jA lstat ENOENT proceeds", plain(), Some(untracked()), Untracked),
        ("jA DLc uncertain miss before A", plain(), Some(Probe { may_have_missed: true, ..Probe::default() }), Tracked),
        ("jA null lookup A absent", plain(), Some(Probe::default()), Untracked),
        ("jA null lookup A different", plain(), Some(Probe { alternate: other(), ..Probe::default() }), Tracked),
        ("jA mOe A same", plain(), doubtful(Some("first".into())), Untracked),
        ("jA mOe A different", plain(), doubtful(other()), Tracked),
        ("jA spawn ENOENT original A absent", plain(), Some(found(Missing)), Untracked),
        ("jA spawn ENOENT original A different", plain(), conflict(Missing), Tracked),
        ("jA spawn ENOENT zfl substitute", plain(), Some(Probe { substituted: true, ..found(Missing) }), Tracked),
        ("jA signal", plain(), Some(found(Signal)), Tracked),
        ("jA timeout", plain(), Some(found(Timeout)), Tracked),
        ("jA spawn error", plain(), Some(found(Process::Error)), Tracked),
        ("jA 128 exact prefix", plain(), Some(found(exit(128, no_repo))), Indeterminate),
        ("jA 128 other", plain(), Some(found(exit(128, "fatal: index file corrupt"))), Tracked),
        ("jA 128 prefix must start stderr", plain(), Some(found(Exit(128, format!("note\n{no_repo}")))), Tracked),
        ("jA 0 index hit", plain(), hit(), TrackedInIndex),
        ("jA 1 pathspec at line start before A", plain(), conflict(exit(1, pathspec)), Untracked),
        ("jA 1 other A different", plain(), conflict(exit(1, "not error: pathspec 'x'")), Tracked),
        ("jA 1 other A absent", plain(), Some(found(exit(1, ""))), Untracked),
        ("jA other exit", plain(), Some(found(exit(2, "error: pathspec 'x'"))), Tracked),
        ("jA outer catch", plain(), None, Untracked),
    ];
    for (branch, facts, git, expected) in cases {
        assert_eq!(decide(&facts, git.as_ref()), expected, "{branch}");
    }
    for (answer, withheld) in [
        (Tracked, true),
        (TrackedInIndex, true),
        (Untracked, false),
        (Indeterminate, false),
    ] {
        assert_eq!(answer.withholds_grants(), withheld, "FF/Bot {answer:?}");
    }
}

#[test]
fn tracked_local_grants_nested_git_entry() {
    let workspace = Scratch::new("nested-git");
    let folder = workspace.0.join(".ryuzi");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("settings.local.json"), "{}").unwrap();
    fs::write(folder.join(".git"), "unreadable repository").unwrap();
    assert!(local_settings_tracked(&workspace.0));
}

#[test]
fn tracked_local_grants_bare_ancestor_and_worktree_boundary() {
    let root = Scratch::new("bare-ancestor");
    let working = root.0.join("subdir");
    fs::create_dir(&working).unwrap();
    fs::write(root.0.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    assert!(!inspect(&working).possible_bare);
    fs::create_dir(root.0.join("objects")).unwrap();
    fs::create_dir(root.0.join("refs")).unwrap();
    assert!(inspect(&working).possible_bare);
    fs::write(working.join(".git"), "gitdir: elsewhere").unwrap();
    assert!(!inspect(&working).possible_bare);
}
