//! A reopened Session's file results, over a journal written by the live run
//! (fixtures/terminal/replayed-results-120x40.json).
use super::*;
use crate::domain::permission::Launch;

const ID: &str = "99999999-9999-4999-8999-999999999999";

fn allow_changes() -> Policy {
    Policy::new(
        &Launch {
            allow: ["Edit", "Write"]
                .map(|tool| Rule::parse(tool).unwrap())
                .to_vec(),
            ..Default::default()
        },
        &[],
        true,
    )
}

fn in_folder<'a>(
    boot: &'a mut Boot,
    ws: &Path,
    turns: Vec<Vec<Content>>,
    files: Vec<(PathBuf, Vec<u8>)>,
) -> (Shell<'a>, ToolRecord) {
    let places = Places {
        working: vec![ws.to_path_buf()],
        home: None,
    };
    tool_shell_in(boot, turns, allow_changes(), None, places, files)
}

fn journal_path(ws: &Path) -> PathBuf {
    crate::adapters::output::journal::path(ws, ws, ID)
}

/// The entries of file calls: what a call's row heads, or what could not change a file.
fn file_entries(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| match entry {
            Entry::FileChange { .. } | Entry::FileError { .. } | Entry::Answered { .. } => true,
            Entry::Rows(rows) | Entry::SuccessfulCall(rows) => {
                rows.iter().any(|row| row.contains("note.txt"))
            }
            _ => false,
        })
        .cloned()
        .collect()
}

/// The entries `call` leaves as it runs over note.txt holding `before`, those its Session's
/// journal reopens to with the file gone, and the rows of `/cost` after the reopening.
fn live_and_reopened(
    name: &str,
    before: Option<&str>,
    call: impl Fn(&str) -> Content,
) -> (Vec<Entry>, Vec<Entry>, Vec<String>) {
    let scratch = Scratch::new(name);
    let ws = &scratch.0;
    let path = ws.join("note.txt");
    let files = before
        .map(|text| (path.clone(), text.as_bytes().to_vec()))
        .into_iter()
        .collect();
    let mut boot = Boot::default();
    let turns = vec![vec![call(path.to_str().unwrap())], text("Done.")];
    let (mut shell, _) = in_folder(&mut boot, ws, turns, files);
    let writer = Writer::create(journal_path(ws), ws, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.prompt("Run it.");
    let live = file_entries(&shell.transcript);
    drop(shell);

    let mut boot = Boot::default();
    let (mut shell, _) = in_folder(&mut boot, ws, vec![], vec![]);
    let (writer, kept) = Writer::open(journal_path(ws), ws, Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    shell.transcript = shell
        .conversation
        .open_journal(Recorder::reopened(Box::new(writer), &reopened), &reopened);
    let entries = file_entries(&shell.transcript);
    shell.enter("/cost");
    (live, entries, shell.screen())
}

fn lines(count: usize) -> String {
    (0..count).map(|i| format!("line {i:02}\n")).collect()
}

fn fresh(count: usize) -> String {
    (0..count)
        .map(|i| format!("fresh {i:04}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_reopened_write_is_the_entry_it_was_live() {
    for count in [3, 60] {
        let (live, reopened, _) = live_and_reopened("replayed-write", None, |path| {
            write_call("write", path, &lines(count))
        });
        assert!(
            matches!(&live[..], [Entry::FileChange { full, added, edited, .. }]
                if full.is_some() == (count > 10) && *added == count + 1 && edited.file.is_some()),
            "{live:?}"
        );
        assert_eq!(reopened, live, "{count} lines");
    }
}

#[test]
fn a_reopened_overwrite_is_the_entry_it_was_live() {
    let (live, reopened, _) = live_and_reopened("replayed-over", Some("old\n"), |path| {
        write_call("over", path, &lines(12))
    });
    // The focus view's counts are of the Write's content, its final empty line included.
    assert!(
        matches!(
            &live[..],
            [Entry::FileChange {
                full: None,
                added: 13,
                removed: 0,
                ..
            }]
        ),
        "{live:?}"
    );
    assert_eq!(reopened, live);
}

#[test]
fn a_reopened_edit_is_the_entry_it_was_live() {
    for count in [1, 4001] {
        let (live, reopened, _) = live_and_reopened("replayed-edit", Some("old\n"), |path| {
            edit_call("edit", path, "old", &fresh(count), None)
        });
        assert!(
            matches!(&live[..], [Entry::FileChange { full, added, removed: 1, .. }]
                if full.is_some() == (count > 1) && *added == count),
            "{count} lines"
        );
        assert_eq!(reopened, live, "{count} lines");
    }
}

#[test]
fn a_reopened_failed_edit_is_the_error_it_was_live() {
    let absent = (0..15)
        .map(|i| format!("absent {i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (live, reopened, _) = live_and_reopened("replayed-error", Some("old\n"), |path| {
        edit_call("error", path, &absent, "new", None)
    });
    assert!(
        matches!(&live[..], [Entry::FileError { error, .. }] if error.ends_with("absent 14")),
        "{live:?}"
    );
    assert_eq!(reopened, live);
}

#[test]
fn reopening_adds_nothing_to_the_changed_lines() {
    let (_, _, cost) = live_and_reopened("replayed-cost", Some("old\n"), |path| {
        edit_call("edit", path, "old", "new", None)
    });
    let row = "  Total code changes:     0 lines added, 0 lines removed";
    assert!(cost.iter().any(|line| line == row), "{cost:#?}");
}

/// The rows a journal without a recorded change reopens to: one call of `tool` with `input`,
/// answered by `result`.
fn unrecorded(tool: &str, input: serde_json::Value, result: ToolResult) -> Vec<Entry> {
    let Content::ToolUse(call) = tool_call("call", tool, input) else {
        unreachable!()
    };
    crate::adapters::input::tui::conversation::preview(&[
        Record::Message(Message::User("Run it.".into())),
        Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(call)])),
        Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)])),
    ])[1..]
        .to_vec()
}

fn edit_of_note() -> serde_json::Value {
    serde_json::json!({"file_path": "note.txt", "old_string": "a", "new_string": "b"})
}

/// A change that no longer applies fails with its text as it is (fixtures/authorization/
/// write-over-and-edit-failures-120x40.json, stale-write), live and reopened.
#[test]
fn a_reopened_stale_change_shows_its_error() {
    for stale in [
        "File content has changed since it was last read. This commonly happens when a linter \
         or formatter run via Bash rewrites the file. Call Read on this file to refresh, then \
         retry the edit.",
        "String not found in file. Failed to apply edit.",
        "Found 2 matches of the string to replace, but replace_all is false. To replace all \
         occurrences, set replace_all to true. To replace only one occurrence, please provide \
         more context to uniquely identify the instance.\nString: a",
    ] {
        let result = ToolResult::not_run("call", stale);
        assert_eq!(
            unrecorded("Edit", edit_of_note(), result),
            [Entry::Answered {
                row: "● Update(note.txt)".into(),
                result: vec![format!("Error: {stale}")],
            }]
        );
    }
}

#[test]
fn a_reopened_refused_write_names_its_failure() {
    let result = ToolResult::not_run(
        "call",
        "<tool_use_error>File has not been read yet. Read it first before writing to it.\
         </tool_use_error>",
    );
    let input = serde_json::json!({"file_path": "note.txt", "content": "x\n"});
    assert_eq!(
        unrecorded("Write", input, result),
        [Entry::FileError {
            rows: vec![
                "● Write(note.txt)".into(),
                "  ⎿ \u{a0}Couldn't write file".into(),
            ],
            path: "note.txt".into(),
            error: "Error: File has not been read yet. Read it first before writing to it.".into(),
            lines: None,
        }]
    );
}

/// A denial, also one a deny rule marks as a check's error, a rejection, words and an
/// interruption keep the rows of a call that did not run.
#[test]
fn a_reopened_denied_declined_or_interrupted_edit_keeps_its_rows() {
    use crate::application::tools::{CANCELLED, REJECTED};
    let not_run = Entry::Rows(vec!["  Did not run 1 call".into()]);
    for content in [
        "<tool_use_error>File is in a directory that is denied by your permission settings.\
         </tool_use_error>",
        "<tool_use_error>File is covered by a Read deny rule in your permission settings and \
         cannot be edited.</tool_use_error>",
        "Permission to use Edit has been denied.",
        "The user doesn't want to proceed with this tool use. The tool use was rejected. The \
         user said: not that one",
        REJECTED,
        CANCELLED,
    ] {
        assert_eq!(
            unrecorded("Edit", edit_of_note(), ToolResult::not_run("call", content)),
            std::slice::from_ref(&not_run),
            "{content}"
        );
    }
}

/// A call whose change the journal does not give keeps its row alone.
#[test]
fn a_reopened_call_without_a_recorded_change_keeps_its_row() {
    let result = ToolResult::ran("call", "The file has been updated.", None);
    assert_eq!(
        unrecorded("Edit", edit_of_note(), result),
        [Entry::Rows(vec!["● Update(note.txt)".into()])]
    );
}

/// A reopened Session shows the calls without a row of their own as they showed live
/// (fixtures/terminal/grouped-other-tools-120x40.json): Task calls leave none and no count,
/// their input's error and a removed tool's stand under what precedes them, and a refused Skill
/// call says why.
#[test]
fn a_reopened_call_of_another_tool_shows_as_it_did_live() {
    let removed = |tool: &str| {
        format!(
            "<tool_use_error>Error: No such tool available: {tool}. {tool} is disabled for this \
             session, in subagents as well as here.</tool_use_error>"
        )
    };
    let invalid = "<tool_use_error>InputValidationError: TaskUpdate failed due to the following \
                   issue:\nThe required parameter `taskId` is missing</tool_use_error>";
    let calls = [
        ("a", "TaskList", serde_json::json!({})),
        (
            "b",
            "TaskUpdate",
            serde_json::json!({"status": "completed"}),
        ),
        ("c", "TaskUpdate", serde_json::json!({"taskId": "99"})),
        ("d", "TaskStop", serde_json::json!({"task_id": "nothing9"})),
        ("e", "Skill", serde_json::json!({"skill": "no-such-skill"})),
        ("f", "Skill", serde_json::json!({"skill": "probe-skill"})),
    ];
    let results = [
        ToolResult::ran("a", "[]", None),
        ToolResult::not_run("b", invalid),
        ToolResult::not_run("c", "Task #99 not found"),
        ToolResult::not_run("d", removed("TaskStop")),
        ToolResult::not_run(
            "e",
            "<tool_use_error>Unknown skill: no-such-skill</tool_use_error>",
        ),
        ToolResult::not_run("f", "Skill execution blocked by permission rules"),
    ];
    let calls = calls.map(|(id, tool, input)| tool_call(id, tool, input));
    let entries = crate::adapters::input::tui::conversation::preview(&[
        Record::Message(Message::User("Run it.".into())),
        Record::Message(Message::AssistantBlocks(calls.to_vec())),
        Record::Message(Message::UserBlocks(
            results.map(Content::ToolResult).to_vec(),
        )),
    ]);
    let rows: Vec<String> = entries[1..]
        .iter()
        .flat_map(|entry| entry.rows(WIDTH))
        .collect();
    assert_eq!(
        rows,
        [
            "  ⎿ \u{a0}Invalid tool parameters",
            "  ⎿ \u{a0}Error: No such tool available: TaskStop. TaskStop is disabled for this \
             session, in subagents as well as here.",
            "● Skill(no-such-skill)",
            "  ⎿ \u{a0}Error: Unknown skill: no-such-skill",
            "● Skill(probe-skill)",
            "  ⎿ \u{a0}Error: Skill execution blocked by permission rules",
        ]
    );
}

/// A group of Task calls alone draws nothing, so an export has neither a row nor a second blank
/// row for it.
#[test]
fn an_export_has_no_row_for_a_task_call() {
    let entries = crate::adapters::input::tui::conversation::preview(&[
        Record::Message(Message::User("List them.".into())),
        Record::Message(Message::AssistantBlocks(vec![tool_call(
            "a",
            "TaskList",
            serde_json::json!({}),
        )])),
        Record::Message(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("a", "[]", None),
        )])),
        Record::Message(Message::Assistant("None.".into())),
    ]);
    assert_eq!(entries.len(), 3, "{entries:?}");
    let exported = view::export("workspace", None, &entries, &Default::default());
    assert!(
        exported.ends_with("\n\n❯ List them.\n\n● None."),
        "{exported:?}"
    );
}

/// The screen of the focus view after `call` ran over note.txt holding `before`, and the screens
/// after a click on its summary and a second click on what that opened.
fn focused(name: &str, before: &str, call: impl Fn(&str) -> Content) -> [Vec<String>; 3] {
    let scratch = Scratch::new(name);
    let ws = &scratch.0;
    let path = ws.join("note.txt");
    let files = vec![(path.clone(), before.as_bytes().to_vec())];
    let mut boot = Boot::default();
    let turns = vec![vec![call(path.to_str().unwrap())], text("Done.")];
    let (mut shell, _) = in_folder(&mut boot, ws, turns, files);
    shell.enter("/focus");
    shell.prompt("Run it.");
    let folded = shell.screen();
    let row = folded
        .iter()
        .position(|row| row.starts_with("  Edited "))
        .unwrap_or_else(|| panic!("no summary: {folded:#?}"));
    let at = Instant::now();
    let click = |shell: &mut Shell, at: Instant| {
        let report = format!("\x1b[<0;8;{0}M\x1b[<0;8;{0}m", row + 1);
        for input in keys::Parser::default().push(&report) {
            shell.input(input, at, WIDTH, HEIGHT);
        }
    };
    click(&mut shell, at);
    let opened = shell.screen();
    click(&mut shell, at + Duration::from_secs(1));
    shell.expire_results(at + Duration::from_secs(2));
    [folded, opened, shell.screen()]
}

fn summary(screen: &[String]) -> &str {
    screen
        .iter()
        .find(|row| row.starts_with("  Edited "))
        .map_or("", String::as_str)
}

/// The summary counts the lines the call names, whatever the diff of the file comes to
/// (fixtures/terminal/replayed-results-120x40.json, the focus cases).
#[test]
fn the_focus_summary_counts_the_lines_the_call_names() {
    let file = "a\nb\nc\n";
    let [over, ..] = focused("focus-over", file, |path| {
        write_call("over", path, "a\nNEW\nc\n")
    });
    assert_eq!(summary(&over), "  Edited 1 file +4");
    for (old, new, want) in [
        ("a\nb\nc", "a\nB\nc\nd", "  Edited 1 file +4 -3"),
        ("b\n", "", "  Edited 1 file -2"),
        ("x\ny\nz", "p\nq", "  Edited 1 file +2 -3 · 1 failed"),
    ] {
        let [folded, ..] = focused("focus-edit", file, |path| {
            edit_call("edit", path, old, new, None)
        });
        assert_eq!(summary(&folded), want);
    }
}

#[test]
fn a_click_opens_what_the_focus_summary_stands_for() {
    for (old, new, row) in [
        ("b", "B", "  ⎿ \u{a0}Added 1 line, removed 1 line"),
        (
            "x",
            "p",
            "  ⎿ \u{a0}Error: String to replace not found in file.",
        ),
    ] {
        let [folded, opened, closed] = focused("focus-click", "a\nb\nc\n", |path| {
            edit_call("edit", path, old, new, None)
        });
        assert_eq!(summary(&opened), "", "{opened:#?}");
        let title = opened
            .iter()
            .position(|row| row.starts_with("● Update("))
            .expect("the call's row");
        assert!(opened[title].contains("note.txt"));
        assert_eq!(opened[title + 1], row);
        assert_eq!(summary(&closed), summary(&folded));
    }
}

/// A summary of two results opens both, the second also when its diff was folded, and a click on a
/// row of the second closes them. No recording shows a summary of more than one result opened.
#[test]
fn an_opened_summary_of_two_results_closes_from_either() {
    for (second, count, last) in [("c", 2, "+c"), (&fresh(4001), 4002, "+fresh 4000")] {
        let scratch = Scratch::new("focus-two");
        let ws = &scratch.0;
        let (one, two) = (ws.join("one.txt"), ws.join("two.txt"));
        let files = [&one, &two]
            .map(|path| (path.clone(), b"a\n".to_vec()))
            .to_vec();
        let mut boot = Boot::default();
        let turns = vec![
            vec![
                edit_call("one", one.to_str().unwrap(), "a", "b", None),
                edit_call("two", two.to_str().unwrap(), "a", second, None),
            ],
            text("Done."),
        ];
        let (mut shell, _) = in_folder(&mut boot, ws, turns, files);
        shell.enter("/focus");
        shell.prompt("Run it.");
        let folded = shell.screen();
        let at = Instant::now();
        let click = |shell: &mut Shell, row: &str, at: Instant| {
            let row = shell
                .screen()
                .iter()
                .position(|shown| shown.contains(row))
                .unwrap_or_else(|| panic!("no {row}: {:#?}", shell.screen()));
            let report = format!("\x1b[<0;10;{0}M\x1b[<0;10;{0}m", row + 1);
            for input in keys::Parser::default().push(&report) {
                shell.input(input, at, WIDTH, HEIGHT);
            }
        };
        click(&mut shell, &format!("Edited 2 files +{count} -2"), at);
        let opened = shell.screen();
        assert_eq!(summary(&opened), "", "{opened:#?}");
        assert!(opened.iter().any(|row| row.ends_with(last)), "{opened:#?}");
        click(&mut shell, last, at + Duration::from_secs(1));
        shell.expire_results(at + Duration::from_secs(2));
        assert_eq!(summary(&shell.screen()), summary(&folded));
    }
}
