use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::tests::Work;
use super::*;
use crate::domain::working_diff::unified;

/// The changes of `work`, which git leaves as they were.
fn changes(work: &Work) -> WorkingDiff {
    changes_since(work, None)
}

fn changes_since(work: &Work, since: Option<SystemTime>) -> WorkingDiff {
    let temporary = work.scratch.0.join("tmp");
    let index = work.root.join(".git").join("index");
    let state = || (fs::read(&index).ok(), Layout::stamp(&index));
    let before = state();
    let diff =
        read(&work.root, &temporary, since, &|_| false, &|| false).expect("an answer in time");
    assert!(before == state(), "the index was written");
    if let Ok(mut left) = fs::read_dir(&temporary) {
        assert!(left.next().is_none(), "left files");
    }
    diff
}

fn told(work: &Work) -> Changes {
    match changes(work) {
        WorkingDiff::Read(changes) => changes,
        other => panic!("{other:?}"),
    }
}

/// `name +added -removed` and what the file's own view shows.
fn rows(changes: &Changes) -> Vec<String> {
    let row = |file: &ChangedFile| {
        let body = match &file.body {
            Body::Lines { hunks, cut } => {
                let lines: usize = hunks.iter().map(|placed| placed.hunk.lines.len()).sum();
                format!("{lines} lines{}", if *cut { ", cut" } else { "" })
            }
            other => format!("{other:?}"),
        };
        let from = file.before.as_deref().map(|from| format!("{from} => "));
        let from = from.unwrap_or_default();
        format!(
            "{from}{} +{} -{}: {body}",
            file.path, file.added, file.removed
        )
    };
    changes.listed.iter().map(row).collect()
}

fn lines(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}\n")).collect()
}

/// fixtures/terminal/diff-panel-120x40.json, diff-odd.
#[test]
fn every_kind_of_change_is_told_by_name() {
    let work = Work::new(
        "working-odd",
        &[
            ("a.txt", &lines(12)),
            ("gone.txt", "bye\n"),
            ("large.txt", "small\n"),
            ("long.txt", "short\n"),
            ("old-name.txt", "a name that moves\n"),
            ("same.txt", "same\n"),
        ],
    );
    work.write("pic.bin", b"\0\x01\x02");
    work.git(&["add", "-A"]);
    work.git(&["commit", "-qm", "binary"]);
    work.write("a.txt", lines(60));
    fs::remove_file(work.root.join("gone.txt")).unwrap();
    work.write(
        "large.txt",
        format!("{}\n", "0123456789".repeat(10)).repeat(12_000),
    );
    work.write("long.txt", lines(600));
    work.write("pic.bin", b"\0\x01\x03");
    work.git(&["mv", "old-name.txt", "new-name.txt"]);
    work.write("deep/er/x.txt", "x\n");
    work.write("untracked one.txt", "one\n");
    let changes = told(&work);
    assert_eq!((changes.committed, changes.files), (true, 8));
    assert_eq!((changes.added, changes.removed), (12_648, 3));
    assert_eq!(
        rows(&changes),
        [
            "a.txt +48 -0: 51 lines",
            "deep/er/x.txt +0 -0: Untracked",
            "gone.txt +0 -1: 1 lines",
            "large.txt +12000 -1: Large",
            "long.txt +600 -1: 400 lines, cut",
            "old-name.txt => new-name.txt +0 -0: Empty",
            "pic.bin +0 -0: Binary",
            "untracked one.txt +0 -0: Untracked",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
    );
    let Body::Lines { hunks, .. } = &changes.listed[2].body else {
        panic!("no lines");
    };
    assert_eq!(unified(hunks, 100).unwrap(), "@@ -1 +0 @@\n-bye\n");
}

/// diff-clean, diff-no-commit and diff-merge.
#[test]
fn a_clean_a_new_and_a_merging_repository() {
    let work = Work::new("working-clean", &[("a.txt", "a\n")]);
    let clean = told(&work);
    assert_eq!(
        (clean.files, clean.listed.len(), clean.committed),
        (0, 0, true)
    );
    work.write(".git/MERGE_HEAD", "0\n");
    assert!(matches!(changes(&work), WorkingDiff::Merging(root) if root == clean.root));

    let work = Work::empty("working-new");
    work.write("a.txt", lines(12));
    work.git(&["add", "a.txt"]);
    work.write("a.txt", lines(13));
    work.write("loose.txt", "loose\n");
    let new = told(&work);
    assert!(!new.committed);
    assert_eq!((new.files, new.added), (1, 13));
    assert_eq!(rows(&new), ["a.txt +13 -0: Empty"]);
}

/// diff-crowd and diff-crowd-600.
#[test]
fn at_most_fifty_files_are_listed_and_none_of_many() {
    let work = Work::new("working-crowd", &[("a.txt", "a\n")]);
    let names: Vec<_> = (0..501).map(|n| format!("f/{n:04}.txt")).collect();
    for name in &names {
        work.write(name, "a\n");
    }
    work.git(&["add", "-A"]);
    work.git(&["commit", "-qm", "crowd"]);
    for name in &names[..70] {
        work.write(name, "b\nc\n");
    }
    let some = told(&work);
    assert_eq!((some.files, some.added, some.removed), (70, 140, 70));
    assert_eq!(some.listed.len(), 50);
    assert_eq!(some.listed[49].path, "f/0049.txt");
    for name in &names {
        work.write(name, "b\nc\n");
    }
    let many = told(&work);
    assert_eq!((many.files, many.added, many.removed), (501, 1002, 501));
    assert_eq!((many.listed.len(), many.unlisted.len()), (0, 501));
}

/// Writes the file `name` as if a minute before `since`.
fn write_before(work: &Work, name: &str, text: &str, since: SystemTime) {
    work.write(name, text);
    let old = fs::File::options().write(true).open(work.root.join(name));
    let before = since - Duration::from_secs(60);
    old.unwrap().set_modified(before).unwrap();
}

/// The sidebar lists what the Session wrote, also among many files that were there before.
#[test]
fn new_files_written_since_then_come_first() {
    let work = Work::new("working-since", &[("a.txt", "a\n")]);
    let since = SystemTime::now();
    for at in 0..MOST_LISTED {
        write_before(&work, &format!("old-{at:02}.txt"), "old\n", since);
    }
    work.write("z.txt", "new\n");
    let listed = |diff| match diff {
        WorkingDiff::Read(Changes { files, listed, .. }) => {
            assert_eq!((files, listed.len()), (MOST_LISTED + 1, MOST_LISTED));
            listed.iter().any(|file| file.path == "z.txt")
        }
        other => panic!("{other:?}"),
    };
    // A file system may keep the time of a write less exactly than the clock.
    let since = since - Duration::from_secs(5);
    assert!(listed(changes_since(&work, Some(since))));
    assert!(!listed(changes_since(&work, None)));
}

/// What the Session changed is listed too when the files before it by name were changed earlier, and
/// the others say when.
#[test]
fn files_changed_since_then_come_first() {
    let names: Vec<_> = (0..=MOST_LISTED).map(|n| format!("f/{n:02}.txt")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (name.as_str(), "a\n")).collect();
    files.push(("z.txt", "a\n"));
    let work = Work::new("working-since-tracked", &files);
    // A file system may keep the time of a write less exactly than the clock.
    let since = SystemTime::now() - Duration::from_secs(5);
    for name in &names {
        write_before(&work, name, "b\n", since);
    }
    work.write("z.txt", "b\n");
    let WorkingDiff::Read(changes) = changes_since(&work, Some(since)) else {
        panic!("not read");
    };
    assert_eq!(changes.files, MOST_LISTED + 2);
    let last = changes.listed.last().unwrap();
    assert_eq!(
        (changes.listed.len(), last.path.as_str()),
        (MOST_LISTED, "z.txt")
    );
    assert!(matches!(last.body, Body::Lines { .. }));
    let old = |file: &ChangedFile| file.modified.is_some_and(|at| at < since);
    assert_eq!(changes.unlisted.len(), 2);
    assert!(changes.unlisted.iter().all(old));
}

#[test]
fn odd_names_and_later_hunks_are_read() {
    let work = Work::new(
        "working-names",
        &[
            ("with space.txt", &lines(40)),
            ("naïve.txt", "a\n"),
            ("[a].txt", "a\n"),
        ],
    );
    let new = lines(40)
        .replace("line 2\n", "line 2\nmore\n")
        .replace("line 30\n", "-- thirty\n");
    work.write("with space.txt", new);
    work.write("naïve.txt", "b");
    work.write("[a].txt", "b\n");
    let changes = told(&work);
    assert_eq!(
        rows(&changes),
        [
            "[a].txt +1 -1: 2 lines",
            "naïve.txt +1 -1: 2 lines",
            "with space.txt +2 -1: 14 lines"
        ]
    );
    let Body::Lines { hunks, .. } = &changes.listed[2].body else {
        panic!("no lines");
    };
    let starts: Vec<_> = hunks
        .iter()
        .map(|p| (p.hunk.old_start, p.new_start))
        .collect();
    assert_eq!(starts, [(1, 1), (27, 28)]);
}

/// Neither a program nor a hook that the repository's configuration or attributes name runs.
#[test]
fn nothing_the_repository_names_is_started() {
    let work = Work::new(
        "working-programs",
        &[
            ("a.txt", "a\n"),
            (".gitattributes", "*.txt diff=odd filter=odd\n"),
        ],
    );
    let ran = work.scratch.0.join("ran");
    let run = format!(
        "echo ran >> '{}'; cat",
        ran.display().to_string().replace('\\', "/")
    );
    for name in [
        "core.fsmonitor",
        "core.pager",
        "diff.external",
        "diff.odd.command",
        "diff.odd.textconv",
        "filter.odd.clean",
        "filter.odd.process",
    ] {
        work.git(&["config", name, &run]);
    }
    work.write("a.txt", "b\n");
    assert_eq!(rows(&told(&work)), ["a.txt +1 -1: 2 lines"]);
    assert!(!ran.exists(), "{}", fs::read_to_string(&ran).unwrap());
}

#[test]
fn a_read_that_takes_too_long_gives_no_answer() {
    let work = Work::new("working-late", &[("a.txt", "a\n")]);
    let temporary = work.scratch.0.join("tmp");
    assert_eq!(
        read(&work.root, &temporary, None, &|_| false, &|| true),
        None
    );
}

/// Files that were not asked for in time are no answer, which would take the place of a whole one.
#[test]
fn a_reading_stopped_between_its_files_gives_no_answer() {
    let file = |path: &str| ChangedFile {
        path: path.into(),
        before: None,
        added: 1,
        removed: 0,
        body: Body::Empty,
        modified: None,
    };
    let asked = std::cell::Cell::new(0);
    let mut files = [file("a.txt"), file("b.txt"), file("c.txt")];
    let read = read_lines(&mut files, "HEAD", |_, _| {
        asked.set(asked.get() + 1);
        Err(match asked.get() {
            1 | 2 => Unfinished::Overflowed,
            _ => Unfinished::Stopped,
        })
    });
    assert_eq!((read, asked.get()), (None, 3));
}

/// A name that is not UTF-8 can read like another file's: no lines are asked for under it.
#[test]
fn a_name_that_is_not_text_has_no_lines() {
    let told = b"1\t2\tbad\xff.txt\x001\t0\tbad\xef\xbf\xbd.txt\0";
    let mut files = counted(told).unwrap();
    assert_eq!(files[0].path, files[1].path);
    let asked = std::cell::RefCell::new(Vec::new());
    read_lines(&mut files, "HEAD", |args, _| {
        asked.borrow_mut().push(args.last().unwrap().to_string());
        let name = args.last().unwrap();
        Ok(format!("diff --git a/x b/x\n--- a/{name}\n+++ b/{name}\n@@ -0,0 +1 @@\n+a\n").into())
    });
    assert_eq!(asked.into_inner(), [files[1].path.clone()]);
    assert_eq!(files[0].body, Body::Unavailable);
    assert!(matches!(files[1].body, Body::Lines { .. }));
}

/// A repository can hold a pipe where git's files stand, which nobody ever writes to.
#[cfg(unix)]
#[test]
fn a_pipe_in_the_repository_is_not_waited_for() {
    let work = Work::new("working-pipe", &[("a.txt", "a\n")]);
    work.write("a.txt", "b\n");
    let pipe = |name: &str| {
        let path = work.root.join(".git").join(name);
        fs::remove_file(&path).ok();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
    };
    let read = || {
        let (sender, receiver) = std::sync::mpsc::channel();
        let (root, temporary) = (work.root.clone(), work.scratch.0.join("tmp"));
        std::thread::spawn(move || {
            let answer = read(&root, &temporary, None, &|_| false, &|| false);
            sender.send(answer).ok();
        });
        let limit = Duration::from_secs(60);
        receiver.recv_timeout(limit).expect("an answer")
    };
    pipe("info/exclude");
    assert!(matches!(read(), Some(WorkingDiff::Read(changes)) if changes.files == 1));
    pipe("index");
    assert_eq!(read(), None);
}

/// A file that a Read rule hides is counted, and nothing more is told of it: neither its lines nor
/// how many they are, also where it is one of too many to list.
#[test]
fn the_lines_of_a_hidden_file_are_neither_read_nor_counted() {
    let names: Vec<_> = (0..=MOST_LISTED).map(|n| format!("f/{n:02}.txt")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (name.as_str(), "a\n")).collect();
    files.extend([
        ("secret/moves.txt", "a name that moves\n"),
        ("z.key", "a\n"),
    ]);
    let work = Work::new("working-hidden", &files);
    for name in &names {
        work.write(name, "b\n");
    }
    work.git(&["mv", "secret/moves.txt", "moved.txt"]);
    work.write("z.key", lines(100));
    work.write("new.key", "new\n");
    let hides = |path: &Path| {
        path.extension().is_some_and(|end| end == "key")
            || path.starts_with(work.root.join("secret"))
    };
    let temporary = work.scratch.0.join("tmp");
    let Some(WorkingDiff::Read(changes)) = read(&work.root, &temporary, None, &hides, &|| false)
    else {
        panic!("not read");
    };
    let count = MOST_LISTED + 1;
    assert_eq!(
        (changes.files, changes.added, changes.removed),
        (count + 3, count, count)
    );
    assert_eq!(
        (changes.listed.len(), changes.unlisted.len()),
        (MOST_LISTED, 1)
    );
    let mut hidden: Vec<_> = changes
        .denied
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    hidden.sort_unstable();
    assert_eq!(hidden, ["moved.txt", "new.key", "z.key"]);
    assert!(changes.denied.iter().all(|file| file.body == Body::Empty));
    let mut listed = changes.listed.iter().chain(&changes.unlisted);
    // With no time to compare it with, nobody looks when a file was written.
    assert!(listed.all(|file| !hides(&work.root.join(&file.path)) && file.modified.is_none()));
}

/// A link can be led to a hidden file while git reads, also one of too many to list. Once the time
/// is up nothing is judged any more, and what was read is no answer.
#[test]
fn a_file_that_is_hidden_meanwhile_is_not_told() {
    let names: Vec<_> = (0..=MOST_LISTED).map(|n| format!("{n:02}.txt")).collect();
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), "a\n")).collect();
    let work = Work::new("working-meanwhile", &files);
    for name in &names {
        work.write(name, "a\nmore\n");
    }
    let hidden = [names[0].as_str(), names[MOST_LISTED].as_str()];
    let temporary = work.scratch.0.join("tmp");
    let told = |late: usize| {
        let asked = AtomicUsize::new(0);
        let hides = |path: &Path| {
            let again = asked.fetch_add(1, Ordering::Relaxed) >= names.len();
            again && hidden.iter().any(|name| path.ends_with(name))
        };
        let stopped = || asked.load(Ordering::Relaxed) > late;
        read(&work.root, &temporary, None, &hides, &stopped)
    };
    let Some(WorkingDiff::Read(changes)) = told(usize::MAX) else {
        panic!("not read");
    };
    let count = names.len();
    assert_eq!((changes.files, changes.added), (count, count - 2));
    let denied = changes.denied.iter();
    let denied: Vec<_> = denied
        .map(|file| (file.path.as_str(), &file.body))
        .collect();
    assert_eq!(denied, hidden.map(|name| (name, &Body::Empty)));
    let mut others = changes.listed.iter().chain(&changes.unlisted);
    assert!(others.all(|file| !hidden.contains(&file.path.as_str())));
    assert_eq!(told(count + 1), None);
}

/// What the Session wrote anew has its place among many files that were changed before it, and of
/// more than any are listed of it is still told when they were written.
#[test]
fn files_from_before_leave_a_new_one_its_place() {
    for count in [MOST_LISTED, MOST_CHANGED + 1] {
        let names: Vec<_> = (0..count).map(|n| format!("f/{n:03}.txt")).collect();
        let files: Vec<_> = names.iter().map(|name| (name.as_str(), "a\n")).collect();
        let work = Work::new(&format!("working-place-{count}"), &files);
        // A file system may keep the time of a write less exactly than the clock.
        let since = SystemTime::now() - Duration::from_secs(5);
        for name in &names {
            write_before(&work, name, "b\n", since);
        }
        work.write("new.txt", "new\n");
        let WorkingDiff::Read(changes) = changes_since(&work, Some(since)) else {
            panic!("not read");
        };
        assert_eq!(changes.files, count + 1);
        let old = |file: &&ChangedFile| file.modified.is_some_and(|at| at < since);
        let few = count <= MOST_CHANGED;
        assert_eq!(changes.listed.len(), if few { MOST_LISTED } else { 0 });
        let mut listed = changes.listed.iter();
        assert_eq!(listed.any(|file| file.path == "new.txt"), few);
        let all = changes.listed.iter().chain(&changes.unlisted);
        assert_eq!(all.filter(old).count(), count);
    }
}

/// Nobody waits for what was stopped before git started.
#[test]
fn a_stopped_git_is_not_started() {
    let run = |stopped: bool| {
        let command = std::process::Command::new("no-such-program");
        unattended::run_alone(command, LIMIT, MOST_NAMED, &|| stopped)
    };
    assert!(matches!(run(true), Err(Unfinished::Stopped)));
    assert!(matches!(run(false), Err(Unfinished::Failed(_))));
}
