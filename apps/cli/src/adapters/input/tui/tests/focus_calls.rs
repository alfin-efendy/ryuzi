//! The focus view's summary of the calls of other tools, replayed from
//! fixtures/terminal/grouped-other-tools-120x40.json, focus: each recorded call and result
//! reaches the shell as the Turn's events do.
use serde_json::{json, Value};

use super::own_rows::{answered, OTHER};
use super::*;
use crate::application::driver::Event;

/// The run folder, short enough that no compared row that shows it is broken.
const RUN: &str = if cfg!(windows) {
    r"R:\xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
} else {
    "/r/xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
};

fn focus_shell(boot: &mut Boot) -> Shell<'_> {
    let places = Places {
        working: vec![Path::new(RUN).join("ws")],
        home: None,
    };
    let turns = vec![text("Unused.")];
    let (mut shell, _) = tool_shell_in(boot, turns, Policy::default(), None, places, vec![]);
    shell.enter("/focus");
    shell
}

/// The rows of `screen` from its last prompt to the completion row or the spinner: a running
/// row's mark as '{blink}', the completion row as what it says is hidden, and the model label's
/// row without its time and Model.
fn turn(screen: &[String]) -> Vec<String> {
    let prompt = |row: &String| row.starts_with("❯ Step ");
    let start = screen.iter().rposition(prompt).expect("a prompt");
    let mut rows = Vec::new();
    for row in &screen[start..] {
        let spinner = row.starts_with(['·', '✢', '✳', '✶', '✻', '✽', '*']) && row.contains('…');
        if row.starts_with('─') || row == "{spinner}" || spinner {
            break;
        }
        let row = row
            .replace('\u{a0}', " ")
            .replace(RUN, "<run>")
            .replace("<run>/ws/", r"<run>\ws\");
        if row.starts_with("✻ ") {
            let hidden = row.split(" · ").find(|part| part.contains(" hidden "));
            rows.push(format!("✻ {}", hidden.unwrap_or_default()));
            break;
        }
        let bare = row.strip_prefix("{blink}").unwrap_or(&row);
        let bare = bare.trim_start_matches(['●', ' ']);
        rows.push(
            if bare.starts_with("Calling ") || bare.starts_with("Reading ") {
                format!("{{blink}}{bare}")
            } else if row.starts_with(&" ".repeat(WIDTH / 2)) {
                "{label}".to_owned()
            } else {
                row
            },
        );
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

fn variant(fixture: &Value) -> &Value {
    (fixture["variants"].as_array().unwrap().iter())
        .find(|variant| variant["variant"] == "focus")
        .unwrap()
}

/// The recorded rows of prompt `tag` in the frame `kind`.
fn recorded(fixture: &Value, tag: &str, kind: &str) -> Vec<String> {
    let snapshot = (variant(fixture)["snapshots"].as_array().unwrap().iter())
        .find(|snapshot| snapshot["labels"][0] == format!("{tag}-{kind}"))
        .unwrap();
    let mut screen = vec![String::new(); HEIGHT];
    for (at, row) in snapshot["rows"].as_object().unwrap() {
        screen[at.parse::<usize>().unwrap()] = row.as_str().unwrap().to_owned();
    }
    turn(&screen)
}

fn say(events: &Sender<Event>, reply: &str) {
    for event in [
        Event::Delta(Delta::BlockStart { thinking: false }),
        Event::Delta(Delta::Text(reply.into())),
        Event::Delta(Delta::BlockEnd),
    ] {
        events.send(event).unwrap();
    }
}

/// The recorded calls of prompt `tag`, with their results, and its reply.
fn script(fixture: &Value, tag: &str) -> (Vec<(ToolUse, Value)>, String) {
    let at = ["i1", "i2", "i3", "i4"].iter().position(|t| *t == tag);
    let script = fixture["scripts"]["focus"].as_array().unwrap();
    let turn = (script.split_inclusive(|reply| reply.get("text").is_some()))
        .nth(at.unwrap())
        .unwrap();
    let (last, calls) = turn.split_last().unwrap();
    let results = variant(fixture)["toolResults"].as_array().unwrap();
    let ws = Path::new(RUN).join("ws");
    let calls = calls.iter().map(|reply| {
        let used = &reply["toolUse"];
        let input = recorded_input(&used["input"], "{workspace}", ws.to_str().unwrap()).to_string();
        let call = ToolUse {
            id: used["id"].as_str().unwrap().into(),
            name: used["name"].as_str().unwrap().into(),
            input: serde_json::from_str(&input).unwrap(),
        };
        let result = results
            .iter()
            .find(|r| r["tool_use_id"] == call.id.as_str());
        (call, result.unwrap().clone())
    });
    (
        calls.collect(),
        last["text"]["text"].as_str().unwrap().into(),
    )
}

fn begin(shell: &mut Shell, events: &Sender<Event>, call: &ToolUse) {
    for event in [
        Event::Delta(Delta::ToolStart(call.name.clone())),
        Event::Delta(Delta::ToolUse(call.clone())),
        Event::Running(call.id.clone()),
    ] {
        events.send(event).unwrap();
    }
    shell.tick(Instant::now());
}

fn end(shell: &mut Shell, events: &Sender<Event>, call: &ToolUse, result: &Value) {
    let ws = format!(r"{RUN}\ws");
    events.send(answered(call, result, &ws, RUN)).unwrap();
    shell.tick(Instant::now());
}

/// The Turn's reply and its end.
fn finish(shell: &mut Shell, events: &Sender<Event>, reply: &str, ended: Event) {
    say(events, reply);
    events.send(ended).unwrap();
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
}

/// Replays prompt `tag` and compares its frame while the Turn runs, once it ended and in the
/// detailed transcript.
fn replay(tag: &str) {
    let fixture: Value = serde_json::from_str(OTHER).unwrap();
    let mut boot = Boot::default();
    let mut shell = focus_shell(&mut boot);
    shell.enter(&format!("Step {tag}."));
    let (events, ended) = shell.conversation.feed_to_end();
    let (calls, reply) = script(&fixture, tag);
    for (call, result) in &calls {
        begin(&mut shell, &events, call);
        end(&mut shell, &events, call, result);
    }
    assert_eq!(turn(&shell.screen()), recorded(&fixture, tag, "active"));
    finish(&mut shell, &events, &reply, ended);
    assert_eq!(turn(&shell.screen()), recorded(&fixture, tag, "done"));
    shell.key(Key::CtrlO);
    let detail = recorded(&fixture, tag, "detail");
    let mut got = turn(&shell.screen());
    // The recorded rows end at row 33.
    assert!(detail.len() > 2 && got.len() >= detail.len(), "{got:#?}");
    got.truncate(detail.len());
    assert_eq!(got, detail);
}

#[test]
fn a_failed_stop_is_one_called_tool() {
    replay("i1");
}

#[test]
fn a_failed_stop_and_a_failed_exit_are_two_called_tools() {
    replay("i2");
}

#[test]
fn an_unknown_skill_between_two_reads_joins_their_summary() {
    replay("i3");
}

#[test]
fn a_task_call_alone_leaves_no_summary_and_no_count() {
    replay("i4");
}

/// What the focus view shows of `calls`, each a tool, its input, its result and whether that is
/// an error, once a reply ended the Turn.
fn summed(calls: &[(&str, Value, &str, bool)]) -> Vec<String> {
    let mut boot = Boot::default();
    let mut shell = focus_shell(&mut boot);
    shell.enter("Step x.");
    let (events, ended) = shell.conversation.feed_to_end();
    for (at, (name, input, content, failed)) in calls.iter().enumerate() {
        let Content::ToolUse(call) = tool_call(&format!("t{at}"), name, input.clone()) else {
            unreachable!()
        };
        begin(&mut shell, &events, &call);
        let result = json!({"content": content, "is_error": failed});
        end(&mut shell, &events, &call, &result);
    }
    finish(&mut shell, &events, "X-DONE", ended);
    turn(&shell.screen())
}

fn stop(failed: bool) -> (&'static str, Value, &'static str, bool) {
    let content = match failed {
        true => "<tool_use_error>No task found with ID: b1</tool_use_error>",
        false => r#"{"message":"m","task_id":"b1","task_type":"local_bash","command":"sleep 9"}"#,
    };
    ("TaskStop", json!({"task_id": "b1"}), content, failed)
}

#[test]
fn a_call_that_succeeds_adds_nothing_to_the_failed_count() {
    let rows = summed(&[stop(false)]);
    assert_eq!(rows[2], "  Called 1 tool");
    let rows = summed(&[stop(false), stop(true)]);
    assert_eq!(rows[2], "  Called 2 tools · 1 failed");
    assert_eq!(rows[6], "✻ 3 messages hidden (/focus to show)");
}

/// The order of chunk-d6s07s7y.js `dR`: file changes, reads, other tools, shell commands. No
/// recording shows a file change beside another tool's call.
#[test]
fn a_file_change_beside_another_tools_call_shares_its_summary() {
    let edit = (
        "Edit",
        json!({
            "file_path": format!(r"{RUN}\ws\note.txt"), "old_string": "x\ny", "new_string": "z",
        }),
        "<tool_use_error>String to replace not found in file.</tool_use_error>",
        true,
    );
    let bash = ("Bash", json!({"command": "echo hi > a.txt"}), "", false);
    let rows = summed(&[bash, stop(true), edit]);
    assert_eq!(
        rows[2..],
        [
            "  Edited 1 file +1 -2, called 1 tool, ran 1 shell command · 2 failed",
            "",
            "● X-DONE",
            "",
            // The group's one message and two of each other call, less the summary.
            "✻ 4 messages hidden (/focus to show)",
        ]
    );
}

/// The error of a tool Ryuzi lacks joins the rows of the call before it, which the summary
/// replaces, so that it counts as the failed call it is (chunk-xghz0rbr.js, `Ae`). No recording
/// shows one in the focus view.
#[test]
fn a_missing_tool_after_a_summed_call_is_counted_with_it() {
    let missing = || {
        let error = "<tool_use_error>Error: No such tool available: MultiEdit</tool_use_error>";
        ("MultiEdit", json!({}), error, true)
    };
    let skill = (
        "Skill",
        json!({"skill": "probe"}),
        "Launching skill: probe",
        false,
    );
    let rows = summed(&[skill, missing()]);
    assert_eq!(rows[2], "  Called 2 tools · 1 failed");
    assert_eq!(rows[6], "✻ 3 messages hidden (/focus to show)");

    let edit = (
        "Edit",
        json!({
            "file_path": format!(r"{RUN}\ws\note.txt"), "old_string": "x\ny", "new_string": "z",
        }),
        "<tool_use_error>String to replace not found in file.</tool_use_error>",
        true,
    );
    let rows = summed(&[edit, missing()]);
    assert_eq!(rows[2], "  Edited 1 file +1 -2, called 1 tool · 2 failed");
    assert_eq!(rows[6], "✻ 3 messages hidden (/focus to show)");
}

/// While a call runs it is counted with those before it, and a running Read stands for them all.
#[test]
fn running_calls_are_counted_with_those_that_ended() {
    let fixture: Value = serde_json::from_str(OTHER).unwrap();
    let mut boot = Boot::default();
    let mut shell = focus_shell(&mut boot);
    shell.enter("Step x.");
    let events = shell.conversation.feed();
    let (calls, _) = script(&fixture, "i2");
    let shown = |shell: &Shell| turn(&shell.screen())[1..].to_vec();
    begin(&mut shell, &events, &calls[0].0);
    assert_eq!(shown(&shell), ["", "{blink}Calling 1 tool…"]);
    end(&mut shell, &events, &calls[0].0, &calls[0].1);
    assert_eq!(shown(&shell), ["", "{blink}Calling 1 tool…"]);
    begin(&mut shell, &events, &calls[1].0);
    assert_eq!(shown(&shell), ["", "{blink}Calling 2 tools…"]);
    end(&mut shell, &events, &calls[1].0, &calls[1].1);
    let (reads, _) = script(&fixture, "i3");
    begin(&mut shell, &events, &reads[0].0);
    assert_eq!(
        shown(&shell),
        ["", "{blink}Reading sample.txt", "  ⎿  sample.txt"]
    );
    end(&mut shell, &events, &reads[0].0, &reads[0].1);
    begin(&mut shell, &events, &reads[1].0);
    assert_eq!(
        shown(&shell),
        ["", "{blink}Reading 1 file, calling 3 tools…"]
    );
}

/// A click on a summary shows each of its calls with its row and result, and a second closes them.
/// No recording shows such a summary opened.
#[test]
fn a_click_opens_the_calls_a_summary_counts() {
    let fixture: Value = serde_json::from_str(OTHER).unwrap();
    let mut boot = Boot::default();
    let mut shell = focus_shell(&mut boot);
    shell.enter("Step i3.");
    let (events, ended) = shell.conversation.feed_to_end();
    let (calls, reply) = script(&fixture, "i3");
    for (call, result) in &calls {
        begin(&mut shell, &events, call);
        end(&mut shell, &events, call, result);
    }
    finish(&mut shell, &events, &reply, ended);
    let folded = turn(&shell.screen());
    let at = Instant::now();
    let click = |shell: &mut Shell, shown: &str, at: Instant| {
        let screen = shell.screen();
        let row = screen.iter().position(|row| row.contains(shown)).unwrap();
        let report = format!("\x1b[<0;8;{0}M\x1b[<0;8;{0}m", row + 1);
        for input in keys::Parser::default().push(&report) {
            shell.input(input, at, WIDTH, HEIGHT);
        }
    };
    click(&mut shell, "called 1 tool", at);
    let opened = turn(&shell.screen());
    let read = r"● Read(<run>\ws\sample.txt)";
    assert_eq!(
        opened[1..11],
        [
            "",
            read,
            "  ⎿  Read 3 lines",
            "",
            "● Skill(no-such-skill)",
            "  ⎿  Error: Unknown skill: no-such-skill",
            "",
            read,
            "  ⎿  Read 3 lines",
            "",
        ]
    );
    click(&mut shell, "Skill(", at + Duration::from_secs(1));
    shell.expire_results(at + Duration::from_secs(2));
    assert_eq!(turn(&shell.screen()), folded);
}

/// The calls the reference counts as other tools (chunk-xghz0rbr.js, `otherToolCount`) by the rows
/// Ryuzi gives them outside the focus view. A Skill call a rule refuses and a notebook's change
/// keep their rows: no recording shows either in the focus view.
#[test]
fn each_call_of_another_tool_is_counted_and_the_others_keep_their_rows() {
    let shown = |entry: Entry| {
        let transcript = [entry];
        let frame = view::Frame {
            transcript: &transcript,
            focus: true,
            ..Default::default()
        };
        let mut screen = Terminal::new(TestBackend::new(WIDTH as u16, HEIGHT as u16)).unwrap();
        (screen.draw(|area| area.render_widget(&frame, area.area()))).unwrap();
        let buffer = screen.backend().buffer();
        let mut rows = (5..HEIGHT as u16).map(|y| {
            let cells = (0..WIDTH as u16).map(|x| buffer[(x, y)].symbol());
            cells.collect::<String>().trim_end().to_owned()
        });
        rows.find(|row| !row.is_empty()).unwrap()
    };
    let ran = |row: &str| Entry::SuccessfulCall(vec![row.into(), "  ⎿ \u{a0}Done".into()]);
    for row in [
        "● Skill(probe)",
        "● Fetch(https://example.test/)",
        "● Web Search(\"birds\")",
        "● Monitor(m)",
        "● CronList",
    ] {
        assert_eq!(shown(ran(row)), "  Called 1 tool", "{row}");
    }
    let stopped = Entry::Rows(vec![
        "● Stop Task".into(),
        "  ⎿ \u{a0}mate · stopped".into(),
    ]);
    assert_eq!(shown(stopped), "  Called 1 tool");
    assert_eq!(shown(Entry::Row("  Ran 1 call".into())), "  Called 1 tool");
    let failed = Entry::Row("  Ran 1 call · 1 failed".into());
    assert_eq!(shown(failed), "  Called 1 tool · 1 failed");

    let notebook = "● Edit Notebook(nb.ipynb)";
    assert_eq!(shown(ran(notebook)), notebook);
    let refused = Entry::Answered {
        row: "● Skill(probe)".into(),
        result: vec!["Error: Skill execution blocked by permission rules".into()],
    };
    assert_eq!(shown(refused), "● Skill(probe)");
}
