//! The rows of TaskStop, EnterWorktree and ExitWorktree, replayed from their recordings
//! (fixtures/terminal/own-tool-rows-120x40.json and grouped-other-tools-120x40.json, own): each
//! recorded call and result reaches the shell as the Turn's events do.
use serde_json::{json, Value};

use super::super::reader;
use super::*;
use crate::application::driver::{Called, Event};
use crate::application::hooks::Meta;
use crate::application::tools::Report;
use crate::domain::permission::Grant;
use crate::domain::worktree;

const OWN: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/own-tool-rows-120x40.json");
pub(super) const OTHER: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/grouped-other-tools-120x40.json");
/// The length of the run folder of grouped-other-tools, which names none; no row of `own` that
/// shows it is broken.
const RUN: usize = 60;

/// How the events of `call` report the recorded `result`, for the workspace `ws`.
fn reported(call: &ToolUse, result: &Value, ws: &str) -> Report {
    let failed = result["is_error"] == true;
    let content = result["content"].as_str().unwrap();
    let grant = Grant::Workspace;
    if failed && content.starts_with("<tool_use_error>") {
        return Report::Refused;
    }
    let record = match call.name.as_str() {
        "EnterWorktree" | "ExitWorktree" if failed => json!(format!("Error: {content}")),
        "EnterWorktree" => json!({
            "worktreePath": format!("{ws}\\.claude\\worktrees\\probe"),
            "worktreeBranch": "worktree-probe", "message": content,
        }),
        "ExitWorktree" => json!({
            "action": call.input["action"], "originalCwd": ws, "restoredCwd": ws,
            "worktreePath": format!("{ws}\\.claude\\worktrees\\probe"),
            "worktreeBranch": "worktree-probe", "message": content,
        }),
        _ => {
            return Report::Ran {
                grant,
                shell: None,
                change: None,
            }
        }
    };
    Report::Worktree { grant, record }
}

pub(super) fn answered(call: &ToolUse, result: &Value, ws: &str, run: &str) -> Event {
    let content = result["content"].as_str().unwrap().replace("<run>", run);
    let report = reported(call, result, ws);
    let result = match report {
        Report::Refused => ToolResult::not_run(&call.id, &content),
        _ => ToolResult::ran(
            &call.id,
            &content,
            (result["is_error"] == true).then_some(true),
        ),
    };
    Event::Answered {
        id: call.id.clone(),
        content: match report {
            Report::Refused => content,
            _ => String::new(),
        },
        failed: result.outcome == crate::domain::action::Outcome::Ran(Some(true)),
        hook: false,
        report,
        called: Box::new(Called {
            call: call.clone(),
            result,
            meta: Meta::Ordinary,
        }),
    }
}

/// The call rows of `screen` under its last prompt: up to a running group, the reply, the
/// spinner or the composer.
fn calls(screen: &[String], run: &str) -> Vec<String> {
    let prompt = |row: &String| row.starts_with("❯ Step ") || row.starts_with("you: Step ");
    let start = screen.iter().rposition(prompt).expect("a prompt") + 1;
    let ends = |row: &str| {
        let bare = row.trim_start();
        row.contains("-DONE")
            || bare.starts_with("{")
            || bare.starts_with("Reading ")
            || bare.starts_with("● Reading ")
            || row.starts_with(['─', '·', '✢', '✳', '✶', '✻', '✽', '*', '$'])
            || row.contains("manual mode on")
            || row.contains("Showing detailed")
            || bare.starts_with("tool: Read ")
            || bare.contains(" claude-opus-5-5")
            || bare.starts_with("0") && bare.contains("M ")
            || row.ends_with('…') && !row.contains(' ') && !matches!(row, "Running…" | "Waiting…")
            || row.contains("… (")
    };
    let mut rows: Vec<String> = screen[start..]
        .iter()
        .take_while(|row| !ends(row))
        .map(|row| row.replace(run, "<run>"))
        .collect();
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

fn recorded(snapshot: &Value) -> Vec<String> {
    let mut screen = vec![String::new(); HEIGHT];
    for (at, row) in snapshot["rows"].as_object().unwrap() {
        screen[at.parse::<usize>().unwrap()] = row.as_str().unwrap().to_owned();
    }
    calls(&screen, "<run>")
}

/// What `renderer` shows of `shell`.
fn shown(shell: &Shell, renderer: &str) -> Vec<String> {
    let now = Instant::now();
    let conversation = &shell.conversation;
    match renderer {
        "fullscreen" => shell.screen(),
        "classic" => {
            let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
            let mut rows = Vec::new();
            for entry in frame.transcript {
                rows.extend(entry.transcript_rows(WIDTH, frame.verbose || frame.detailed, true));
                rows.push(String::new());
            }
            let group = conversation.classic_group(now, WIDTH, shell.transcript.last());
            rows.extend(group.into_iter().flat_map(|laid| laid.rows));
            rows
        }
        "reader" => {
            let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
            let extra = reader::Extra {
                call: conversation.reader_call(),
                digits: "",
                permission: false,
                draft: (String::new(), String::new()),
                question: None,
                group: conversation.reader_group(now, WIDTH, shell.transcript.last()),
                ran: conversation.reader_ran(),
            };
            reader::lines(&frame, &extra, WIDTH).0
        }
        other => panic!("no renderer {other}"),
    }
}

/// Replays the prompts of `fixture`'s variant `name` that have an active frame, and compares
/// their calls while the last one runs, once it ended, under the reply and in the detailed
/// transcript.
fn replay(fixture: &str, name: &str) {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let variant = (fixture["variants"].as_array().unwrap().iter())
        .find(|variant| variant["variant"] == name)
        .unwrap_or_else(|| panic!("no variant {name}"));
    let renderer = variant["renderer"].as_str().unwrap_or("fullscreen");
    let length = variant["runLength"].as_u64().unwrap_or(RUN as u64) as usize;
    let run = format!("R:\\{}", "x".repeat(length - 3));
    let ws = format!("{run}\\ws");
    let snapshots = variant["snapshots"].as_array().unwrap();
    let frame = |label: &str| {
        (snapshots.iter())
            .find(|snapshot| snapshot["labels"][0] == label)
            .map(recorded)
    };
    let tags: Vec<&str> = (snapshots.iter())
        .filter_map(|snapshot| snapshot["labels"][0].as_str()?.strip_suffix("-done"))
        .collect();

    let mut compared = 0;
    let script = fixture["scripts"][name].as_array().unwrap();
    let turns = script.split_inclusive(|reply| reply.get("text").is_some());
    for (tag, turn) in tags.into_iter().zip(turns) {
        let Some(active) = frame(&format!("{tag}-active")) else {
            continue;
        };
        let mut boot = Boot::default();
        let places = Places {
            working: vec![PathBuf::from(&ws)],
            home: None,
        };
        let (mut shell, _) = tool_shell_in(
            &mut boot,
            vec![text("Unused.")],
            Policy::default(),
            None,
            places,
            Vec::new(),
        );
        shell.composer.classic = renderer == "classic";
        if renderer == "reader" {
            shell.conversation.read_flat();
        }
        shell.enter(&format!("Step {tag}."));
        let events = shell.conversation.feed();
        let (last, calls) = turn.split_last().unwrap();
        for reply in calls {
            let used = &reply["toolUse"];
            let mut input = used["input"].to_string();
            input = input.replace("{workspace}", &ws.replace('\\', "\\\\"));
            let call = ToolUse {
                id: used["id"].as_str().unwrap().into(),
                name: used["name"].as_str().unwrap().into(),
                input: serde_json::from_str(&input).unwrap(),
            };
            let result = (variant["toolResults"].as_array().unwrap().iter())
                .find(|result| result["tool_use_id"] == call.id.as_str())
                .unwrap();
            // The recorded frame holds the call while its hook runs. An input check's error
            // comes at once, and a Read after the call too.
            let refused = matches!(reported(&call, result, &ws), Report::Refused);
            let running =
                frame(&format!("{tag}-running")).filter(|_| call.name != "Read" && !refused);
            events
                .send(Event::Delta(Delta::ToolStart(call.name.clone())))
                .unwrap();
            for event in [
                Event::Delta(Delta::ToolUse(call.clone())),
                Event::Running(call.id.clone()),
            ] {
                events.send(event).unwrap();
                shell.tick(Instant::now());
                if let Some(running) = &running {
                    let got = self::calls(&shown(&shell, renderer), &run);
                    assert_eq!(got, *running, "{name} {tag}-running");
                    compared += 1;
                }
            }
            events.send(answered(&call, result, &ws, &run)).unwrap();
            shell.tick(Instant::now());
        }
        let got = self::calls(&shown(&shell, renderer), &run);
        assert_eq!(got, active, "{name} {tag}-active");
        let reply = last["text"]["text"].as_str().unwrap();
        for event in [
            Event::Delta(Delta::BlockStart { thinking: false }),
            Event::Delta(Delta::Text(reply.into())),
            Event::Delta(Delta::BlockEnd),
        ] {
            events.send(event).unwrap();
        }
        shell.tick(Instant::now());
        let got = self::calls(&shown(&shell, renderer), &run);
        assert_eq!(
            got,
            frame(&format!("{tag}-done")).unwrap(),
            "{name} {tag}-done"
        );
        shell.key(Key::CtrlO);
        let mut detail = frame(&format!("{tag}-detail")).unwrap();
        let mut got = self::calls(&shown(&shell, renderer), &run);
        // The recording's Read of the file shows '~\' or the whole path; only the row's kind is
        // this replay's concern, and 'Read 3 lines' needs the result Ryuzi's Read gives.
        for rows in [&mut detail, &mut got] {
            rows.retain(|row| !row.starts_with("● Read(") && !row.contains("Read 3 lines"));
            rows.dedup_by(|a, b| a.is_empty() && b.is_empty());
        }
        assert_eq!(got, detail, "{name} {tag}-detail");
        compared += 3;
    }
    assert!(compared >= 3, "{name}: nothing compared");
}

/// AC2: a failed TaskStop and a failed ExitWorktree show their name and the whole error between
/// the groups before and after them.
#[test]
fn a_failed_stop_and_a_failed_exit_have_rows_of_their_own() {
    replay(OTHER, "own");
    replay(OWN, "unknown");
    replay(OWN, "between");
}

/// A stopped command shows what it ran, cut to two lines and 160 characters and whole in the
/// detailed transcript.
#[test]
fn a_stopped_command_is_named_under_its_stop() {
    replay(OWN, "stop");
    replay(OWN, "commands");
    replay(OWN, "column");
}

/// A move into a worktree names its branch and folder, a move out what became of it and where the
/// Session is back.
#[test]
fn a_worktree_call_says_where_the_session_went() {
    replay(OWN, "worktree");
    replay(OWN, "removed");
    replay(OWN, "again");
    replay(OWN, "between-worktree");
}

#[test]
fn a_worktree_that_cannot_be_made_shows_the_whole_error() {
    replay(OWN, "outside");
}

#[test]
fn the_classic_renderer_draws_the_same_own_rows() {
    replay(OWN, "classic-stop");
    replay(OWN, "classic-worktree");
    replay(OWN, "classic-unknown");
}

#[test]
fn the_screen_reader_reads_the_own_rows_as_calls() {
    replay(OWN, "reader-stop");
    replay(OWN, "reader-worktree");
    replay(OWN, "reader-unknown");
}

/// A Session reopened from its journal shows a stopped command and a failed call as they showed
/// live, and so does a move into a worktree or out of one that is kept
/// (fixtures/background/worktree-resume-120x40.json, left). The text of a removal names no
/// branch, so it keeps the row of any call.
#[test]
fn a_reopened_stop_and_a_reopened_error_keep_their_rows() {
    let calls = [
        ("a", "TaskStop", json!({"task_id": "b1"})),
        ("b", "TaskStop", json!({"task_id": "nothing9"})),
        ("c", "ExitWorktree", json!({"action": "remove"})),
        ("d", "EnterWorktree", json!({"name": "probe"})),
        ("e", "EnterWorktree", json!({"name": "probe"})),
        ("f", "ExitWorktree", json!({"action": "keep"})),
        ("g", "EnterWorktree", json!({"path": "r/w"})),
        ("h", "ExitWorktree", json!({"action": "remove"})),
    ];
    let [made, back] = ["r/w", "r"].map(Path::new);
    let removed = worktree::removed(made, Default::default(), back);
    let stopped = r#"{"message":"m","task_id":"b1","task_type":"local_bash","command":"sleep 9"}"#;
    let results = [
        ToolResult::ran("a", stopped, None),
        ToolResult::not_run(
            "b",
            "<tool_use_error>No task found with ID: nothing9</tool_use_error>",
        ),
        ToolResult::not_run(
            "c",
            "<tool_use_error>No-op: nothing to exit.</tool_use_error>",
        ),
        ToolResult::ran("d", "Cannot create a worktree: no repository", Some(true)),
        ToolResult::ran("e", worktree::created(made, "b"), None),
        ToolResult::ran("f", worktree::kept(made, Some("b"), back), None),
        ToolResult::ran("g", worktree::entered(made, None), None),
        ToolResult::ran("h", removed, None),
    ];
    let calls = calls.map(|(id, name, input)| {
        Content::ToolUse(ToolUse {
            id: id.into(),
            name: name.into(),
            input: input.as_object().unwrap().clone(),
        })
    });
    let entries = crate::adapters::input::tui::conversation::preview(&[
        Record::Message(Message::User("Run it.".into())),
        Record::Message(Message::AssistantBlocks(calls.to_vec())),
        Record::Message(Message::UserBlocks(
            results.map(Content::ToolResult).to_vec(),
        )),
    ]);
    let rows: Vec<String> = (entries[1..].iter())
        .flat_map(|entry| entry.rows(WIDTH))
        .collect();
    assert_eq!(
        rows,
        [
            "● Stop Task",
            "  ⎿ \u{a0}sleep 9 · stopped",
            "● Stop Task",
            "  ⎿ \u{a0}Error: No task found with ID: nothing9",
            "● Cleaning up worktree",
            "  ⎿ \u{a0}Error: No-op: nothing to exit.",
            "● Creating worktree(probe)",
            "  ⎿ \u{a0}Error: Cannot create a worktree: no repository",
            "● Creating worktree(probe)",
            "  ⎿ \u{a0}Switched to worktree on branch b",
            "     r/w",
            "● Exiting worktree",
            "  ⎿ \u{a0}Kept worktree (branch b)",
            "     Returned to r",
            "● Entering worktree(r/w)",
            "  ⎿ \u{a0}Switched to worktree",
            "     r/w",
            "  Ran 1 call",
        ]
    );
}

/// A call whose input the schema refuses, or whose tool the Session does not offer, keeps the
/// rows it had: no recording shows either under one of these names.
#[test]
fn a_refusal_before_the_calls_own_check_keeps_its_rows() {
    for content in [
        "<tool_use_error>InputValidationError: TaskStop failed</tool_use_error>",
        "<tool_use_error>Error: No such tool available: TaskStop</tool_use_error>",
    ] {
        let call = Content::ToolUse(ToolUse {
            id: "a".into(),
            name: "TaskStop".into(),
            input: serde_json::Map::new(),
        });
        let result = Content::ToolResult(ToolResult::not_run("a", content));
        let entries = crate::adapters::input::tui::conversation::preview(&[
            Record::Message(Message::User("Run it.".into())),
            Record::Message(Message::AssistantBlocks(vec![call])),
            Record::Message(Message::UserBlocks(vec![result])),
        ]);
        assert_eq!(
            entries[1].rows(WIDTH),
            ["  Did not run 1 call"],
            "{content}"
        );
    }
}

/// The entry of one ended call of a reopened Session.
fn reopened(name: &str, input: Value, result: ToolResult) -> Entry {
    let call = Content::ToolUse(ToolUse {
        id: "a".into(),
        name: name.into(),
        input: input.as_object().unwrap().clone(),
    });
    let mut entries = crate::adapters::input::tui::conversation::preview(&[
        Record::Message(Message::User("Run it.".into())),
        Record::Message(Message::AssistantBlocks(vec![call])),
        Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)])),
    ]);
    assert_eq!(entries.len(), 2, "{entries:?}");
    entries.remove(1)
}

/// chunk-d6s07s7y.js `AB` and `lS`: the 160 are cells, not characters, and '…' also stands for
/// the spaces cut at an end.
#[test]
fn a_stopped_command_is_cut_by_its_cells() {
    let shown = |command: &str| {
        let content = json!({"task_type": "local_bash", "command": command}).to_string();
        let result = ToolResult::ran("a", content, None);
        match reopened("TaskStop", json!({"task_id": "b1"}), result) {
            Entry::OwnCall { result, detail, .. } => (result, detail),
            other => panic!("{other:?}"),
        }
    };
    let cut = format!("{}… · stopped", "漢".repeat(80));
    let whole = format!("{} · stopped", "漢".repeat(100));
    assert_eq!(shown(&"漢".repeat(100)), (vec![cut], Some(vec![whole])));
    let full = format!("{} · stopped", "漢".repeat(80));
    assert_eq!(shown(&"漢".repeat(80)), (vec![full], None));
    // A line feed takes no cell.
    let (cut, _) = shown(&format!("{}\nb\nc", "a".repeat(159)));
    assert_eq!(cut, ["a".repeat(159), "b… · stopped".to_owned()]);
    let spaced = ("sleep 9… · stopped", "sleep 9  · stopped");
    assert_eq!(
        shown("sleep 9 "),
        (vec![spaced.0.to_owned()], Some(vec![spaced.1.to_owned()]))
    );
}

/// chunk-kg3gryd5.js `yE`: ten lines of an error and the count of the others, whole in the
/// detailed transcript.
#[test]
fn a_long_error_is_cut_outside_the_detailed_transcript() {
    let lines: Vec<String> = (1..=12).map(|line| format!("line {line}")).collect();
    let failed = |count: usize| {
        let result = ToolResult::ran("a", lines[..count].join("\n"), Some(true));
        reopened("EnterWorktree", json!({"name": "probe"}), result)
    };
    let entry = failed(12);
    let cut = entry.transcript_rows(WIDTH, false, false);
    assert_eq!(cut.len(), 12, "{cut:#?}");
    assert_eq!(cut[1], "  ⎿ \u{a0}Error: line 1");
    assert_eq!(cut[10..], ["     line 10", "     … +2 lines"]);
    let classic = entry.transcript_rows(WIDTH, false, true);
    assert_eq!(classic[11], "     … +2 lines (ctrl+o to expand)");
    let whole = entry.transcript_rows(WIDTH, true, false);
    assert_eq!(whole.len(), 13, "{whole:#?}");
    assert_eq!(whole[12], "     line 12");
    let one = failed(11).transcript_rows(WIDTH, false, false);
    assert_eq!(one[11], "     … +1 line");
    let ten = failed(10).transcript_rows(WIDTH, false, false);
    assert_eq!((ten.len(), ten[10].as_str()), (11, "     line 10"));

    let read = |detailed: bool| {
        let frame = view::Frame {
            transcript: std::slice::from_ref(&entry),
            detailed,
            ..view::Frame::default()
        };
        reader::lines(&frame, &reader::Extra::default(), WIDTH).0
    };
    let short = read(false);
    assert!(
        short.contains(&"… +2 lines (ctrl+o to expand)".to_owned()),
        "{short:#?}"
    );
    assert!(!short.contains(&"line 11".to_owned()), "{short:#?}");
    let long = read(true);
    assert!(long.contains(&"line 12".to_owned()), "{long:#?}");
    assert!(!long.iter().any(|line| line.contains("… +")), "{long:#?}");
}

/// The hidden characters of a branch, a folder and git's words are visible live as they are in a
/// reopened Session and in the call's own row.
#[test]
fn hidden_characters_are_visible_under_a_live_worktree_call() {
    let rows = |record: Value| {
        let mut boot = Boot::default();
        let turns = vec![text("Unused.")];
        let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
        shell.enter("Step a.");
        let events = shell.conversation.feed();
        let call = ToolUse {
            id: "a".into(),
            name: "EnterWorktree".into(),
            input: serde_json::Map::new(),
        };
        let failed = record.is_string();
        for event in [
            Event::Delta(Delta::ToolUse(call.clone())),
            Event::Running("a".into()),
            Event::Answered {
                id: "a".into(),
                content: String::new(),
                failed,
                hook: false,
                report: Report::Worktree {
                    grant: Grant::Workspace,
                    record,
                },
                called: Box::new(Called {
                    call,
                    result: ToolResult::ran("a", "Said.", failed.then_some(true)),
                    meta: Meta::Ordinary,
                }),
            },
        ] {
            events.send(event).unwrap();
        }
        shell.tick(Instant::now());
        shell.transcript.last().unwrap().rows(WIDTH)
    };
    assert_eq!(
        rows(json!("Error: no a\u{200b}b")),
        ["● Creating worktree", "  ⎿ \u{a0}Error: no a\\u{200b}b"]
    );
    assert_eq!(
        rows(json!({"worktreePath": "w\u{200b}t", "worktreeBranch": "b\u{200b}c"})),
        [
            "● Creating worktree",
            "  ⎿ \u{a0}Switched to worktree on branch b\\u{200b}c",
            "     w\\u{200b}t"
        ]
    );
}

/// A long folder breaks at the export's 80 cells, under its opening parenthesis, and a stopped
/// command keeps its margin there.
#[test]
fn an_exported_own_call_keeps_to_the_exports_width() {
    let path = format!("C:\\{}", "p".repeat(90));
    let command = format!("{} bbbb", "a".repeat(70));
    let content = json!({"task_type": "local_bash", "command": command}).to_string();
    let entries = [
        reopened(
            "EnterWorktree",
            json!({"path": path}),
            ToolResult::ran("a", "No worktree there", Some(true)),
        ),
        reopened(
            "TaskStop",
            json!({"task_id": "b1"}),
            ToolResult::ran("a", content, None),
        ),
    ];
    let exported = view::export("workspace", None, &entries, &Default::default());
    let rows: Vec<&str> = exported.lines().collect();
    let entering = |row: &&str| row.starts_with("● Entering worktree(");
    let at = rows.iter().position(entering).expect("the call's row");
    let wide: Vec<&&str> = (rows[at..].iter())
        .filter(|row| row.chars().count() > 80)
        .collect();
    assert!(wide.is_empty(), "{wide:#?}");
    assert_eq!(
        rows[rows.len() - 2..],
        [
            format!("  ⎿ \u{a0}{}", "a".repeat(70)),
            "     bbbb · stopped".to_owned()
        ]
    );
}

/// chunk-706v46py.js, `userFacingName`: an empty path names no worktree to enter.
#[test]
fn an_empty_path_reads_as_a_new_worktree() {
    let error = ToolResult::ran("a", "No worktree there", Some(true));
    let entry = reopened("EnterWorktree", json!({"path": ""}), error);
    assert_eq!(entry.rows(WIDTH)[0], "● Creating worktree");
}
