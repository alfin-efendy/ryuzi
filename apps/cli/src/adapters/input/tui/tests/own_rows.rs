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

const OWN: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/own-tool-rows-120x40.json");
const OTHER: &str =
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

fn answered(call: &ToolUse, result: &Value, ws: &str, run: &str) -> Event {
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
/// live. The journal keeps no record of a move, so one that succeeded keeps the row of any call.
#[test]
fn a_reopened_stop_and_a_reopened_error_keep_their_rows() {
    let calls = [
        ("a", "TaskStop", json!({"task_id": "b1"})),
        ("b", "TaskStop", json!({"task_id": "nothing9"})),
        ("c", "ExitWorktree", json!({"action": "remove"})),
        ("d", "EnterWorktree", json!({"name": "probe"})),
        ("e", "EnterWorktree", json!({"name": "probe"})),
    ];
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
        ToolResult::ran("e", "Created worktree at “x”.", None),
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
