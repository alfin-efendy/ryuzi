//! The Workflow tool in the shell (F12 R66; ticket f12-background-and-delegated-work/53) on a
//! Windows pseudo console driven through `tools/conpty-capture` (seam AS2), replaying
//! fixtures/background/workflow-shell-120x40.json against the mock Provider: the screens, what
//! the requests carried (AS3) and what the Workspace holds afterwards (AS4). /workflows (R71;
//! ticket 32) replays fixtures/background/workflow-browser-120x40.json, and its stop, pause and
//! save of a run (ticket 88) fixtures/background/workflow-panel-actions-120x40.json.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, checkpoint, drawn_rows, exit_by_ctrl_c_twice, inverse_runs, keys, keys_apart, raw,
    resize, row, sleep, text, tree, wait_for, wait_for_rows, wait_for_within, wait_gone, Capture,
    Probe, Step,
};
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

const MODEL: &str = "claude-opus-5-5";
const FIXTURE: &str = include_str!("../../../tests/fixtures/background/workflow-shell-120x40.json");
const COMMANDS: &str =
    include_str!("../../../tests/fixtures/background/workflow-commands-120x40.json");
const BROWSER: &str =
    include_str!("../../../tests/fixtures/background/workflow-browser-120x40.json");
const ACTIONS: &str =
    include_str!("../../../tests/fixtures/background/workflow-panel-actions-120x40.json");
const AGENTS: &str =
    include_str!("../../../tests/fixtures/background/workflow-panel-agents-120x40.json");
const RESEARCH: &str = include_str!("../../../tests/fixtures/background/deep-research-120x40.json");
/// What only a workflow agent's request holds: the first sentence of its instructions.
const AGENT: &str = "You are an agent that a workflow script started.";

/// The recorded case `name`.
fn recorded(name: &str) -> Value {
    let fixtures = [FIXTURE, BROWSER, ACTIONS, AGENTS].into_iter();
    let mut cases = fixtures.flat_map(|fixture| {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        fixture["cases"].as_array().unwrap().clone()
    });
    let case = cases.find(|case| case["case"] == name);
    case.unwrap_or_else(|| panic!("no case {name}"))
}

/// A recorded case set up for Ryuzi: a trusted Workspace `~\ws` with the case's local settings
/// and files, and the mock Provider with the case's replies.
struct Case {
    recorded: Value,
    probe: Probe,
    ws: PathBuf,
    gates: PathBuf,
    mock: MockProvider,
}

impl Case {
    fn new(name: &str) -> Case {
        Case::held(name, &[])
    }

    /// As [`Case::new`], the workflow agents' reply `n`, counted from 1, waiting until the test
    /// opens gate `n`, for the request that holds the text `held` gives for it.
    fn held(name: &str, held: &[(usize, &str)]) -> Case {
        Case::gated(name, held, None)
    }

    /// As [`Case::held`], the main reply `turn`, counted from 0, waiting for gate 0.
    fn gated(name: &str, held: &[(usize, &str)], turn: Option<usize>) -> Case {
        Case::of(recorded(name), held, turn)
    }

    /// The case `name` of the recording of the workflow commands (ticket 58), its set of files
    /// in place of the set's name.
    fn command(name: &str) -> Case {
        Case::with_files(name, &[])
    }

    /// As [`Case::command`], for screens of the menu: with a command whose 25-cell name holds
    /// the descriptions in the recorded column. Ryuzi's longest built-in name is shorter than
    /// the comparator's, so its column would differ, and with it where a description wraps.
    fn menu(name: &str) -> Case {
        let anchor = serde_json::json!(
            {"path": "{ws}/.claude/commands/zzzzzzzzzzzzzzzzzzzzzzzz.md", "text": "Z
        "}
        );
        Case::with_files(name, &[anchor])
    }

    fn with_files(name: &str, more: &[Value]) -> Case {
        let fixture: Value = serde_json::from_str(COMMANDS).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        let case = cases.iter().find(|case| case["case"] == name);
        let mut case = case.unwrap_or_else(|| panic!("no case {name}")).clone();
        case["files"] = fixture["files"][case["files"].as_str().unwrap()].clone();
        case["files"].as_array_mut().unwrap().extend(more.to_vec());
        Case::of(case, &[], None)
    }

    fn of(recorded: Value, held: &[(usize, &str)], turn: Option<usize>) -> Case {
        let probe = Probe::new();
        let ws = probe.home.join("ws");
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\"}\n");
        if let Some(settings) = recorded.get("localSettings") {
            fs::write(ws.join(".ryuzi/settings.local.json"), settings.to_string()).unwrap();
        }
        for file in recorded["files"].as_array().into_iter().flatten() {
            let path = file["path"].as_str().unwrap().replace(".claude", ".ryuzi");
            let path = match path.strip_prefix("{profile}/") {
                Some(rest) => probe.profile.join(rest),
                None => ws.join(
                    path.trim_start_matches("{ws}\\")
                        .trim_start_matches("{ws}/"),
                ),
            };
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file["text"].as_str().unwrap()).unwrap();
        }
        Case::answered(recorded, probe, ws, held, turn, 0)
    }

    /// The next launch in the same workspace, as `recorded` says, with its replies and its requests
    /// in place of those before. They come from the same address, so that the Session goes on
    /// without the question whether its history may go to another one.
    fn again(self, recorded: Value) -> Case {
        let port = self.mock.port();
        self.mock.finish();
        fs::remove_dir_all(&self.gates).unwrap();
        Case::answered(recorded, self.probe, self.ws, &[], None, port)
    }

    /// The case `recorded` in the workspace `ws` of `probe`, with the mock that answers it on
    /// `port`, 0 for a free one.
    fn answered(
        recorded: Value,
        probe: Probe,
        ws: PathBuf,
        held: &[(usize, &str)],
        turn: Option<usize>,
        port: u16,
    ) -> Case {
        let gates = probe.dir("mock");
        let escaped = ws.to_string_lossy().replace('\\', "\\\\");
        let mut args: Vec<String> = ["--target-model", MODEL, "--reply", "ok"]
            .map(str::to_owned)
            .to_vec();
        args.extend(["--addr".to_owned(), format!("127.0.0.1:{port}")]);
        let mut queue = |file: String, head: String, reply: &Value| {
            let status = reply["status"].as_u64();
            let head = match status {
                Some(status) => format!("{head}@status {status}\n"),
                None => head,
            };
            let script = match reply.get("tool") {
                Some(tool) => tool_use_script(
                    &format!("msg_{file}"),
                    reply["id"].as_str().unwrap(),
                    tool.as_str().unwrap(),
                    &(reply["input"].to_string().replace("{ws}", &escaped))
                        .replace("{scriptPath}", "{{workflow_script}}")
                        .replace("{runId}", "{{workflow_run}}"),
                ),
                None => text_script(&format!("msg_{file}"), reply["text"].as_str().unwrap_or("")),
            };
            let path = gates.join(file);
            fs::write(&path, format!("{head}\n{script}")).unwrap();
            args.push("--queue-events".into());
            args.push(path.display().to_string());
        };
        for (n, reply) in recorded["queue"].as_array().unwrap().iter().enumerate() {
            let mut head = format!("@unless {AGENT}\n");
            if turn == Some(n) {
                head.push_str(&format!("@hold {}\n", gates.join("gate-0").display()));
            }
            queue(format!("main-{n}.sse"), head, reply);
        }
        let agents = recorded["agentQueue"].as_array();
        for (n, reply) in agents.into_iter().flatten().enumerate() {
            let n = n + 1;
            let mut head = format!("@match {AGENT}\n");
            if let Some((_, text)) = held.iter().find(|(gate, _)| *gate == n) {
                head.push_str(&format!("@match {text}\n"));
                let gate = gates.join(format!("gate-{n}"));
                head.push_str(&format!("@hold {}\n", gate.display()));
            }
            queue(format!("agent-{n}.sse"), head, reply);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&gates, &args);
        Case {
            recorded,
            probe,
            ws,
            gates,
            mock,
        }
    }

    fn open_gate(&self, n: usize) {
        fs::write(self.gates.join(format!("gate-{n}")), "").unwrap();
    }

    /// Launches the shell with the case's arguments and runs `steps`; `observe` hears each
    /// step's label once the step ran, and the shell waits for it after a [`checkpoint`].
    fn launch(&self, steps: Vec<Step>, mut observe: impl FnMut(&str)) -> Capture {
        self.launch_with(steps, &[], &mut observe)
    }

    fn launch_with(
        &self,
        steps: Vec<Step>,
        variables: &[(&'static str, String)],
        observe: &mut dyn FnMut(&str),
    ) -> Capture {
        let argv: Vec<&str> = self.recorded["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| arg.as_str().unwrap())
            .collect();
        let mut extra = vec![
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ];
        extra.extend_from_slice(variables);
        let mode = match argv.last() {
            Some(&"acceptEdits") => "accept edits on",
            _ => "? for shortcuts",
        };
        let mut all = vec![wait_for("composer", mode)];
        all.extend(steps);
        all.extend(exit_by_ctrl_c_twice());
        let observed = |record: &Json| observe(record["label"].str());
        self.probe
            .launch_observed(&argv, &self.ws, (120, 40), &all, &extra, observed)
    }

    /// The requests for the Model so far, in the order they arrived: whether a workflow agent
    /// sent each, and its body.
    fn requests(&self) -> Vec<(bool, Value)> {
        self.mock
            .log()
            .iter()
            .filter(|record| {
                record["type"].str() == "request" && !record["path"].str().contains("count_tokens")
            })
            .map(|record| record["bodyUtf8"].str().to_owned())
            .filter_map(|body| {
                let value: Value = serde_json::from_str(&body).ok()?;
                (value["model"] == MODEL).then(|| (body.contains(AGENT), value))
            })
            .collect()
    }

    fn agent_requests(&self) -> Vec<Value> {
        let requests = self.requests().into_iter();
        requests
            .filter(|(agent, _)| *agent)
            .map(|(_, b)| b)
            .collect()
    }

    fn main_requests(&self) -> Vec<Value> {
        let requests = self.requests().into_iter();
        requests
            .filter(|(agent, _)| !*agent)
            .map(|(_, b)| b)
            .collect()
    }

    fn recorded_screen(&self, label: &str) -> &Value {
        let screens = self.recorded["screens"].as_array().unwrap();
        let screen = screens.iter().find(|screen| screen["label"] == label);
        screen.unwrap_or_else(|| panic!("no recorded screen {label}"))
    }

    /// The recorded screen after step `label`, as Ryuzi draws it: 40 rows.
    fn screen(&self, label: &str) -> Vec<String> {
        let screen = self.recorded_screen(label);
        let ws = self.ws.to_string_lossy();
        (0..40)
            .map(|n| {
                let row = screen["rows"][n.to_string()].as_str().unwrap_or_default();
                // Ryuzi's name in the amend placeholders (ADR 0001).
                row.replace("Claude", "Ryuzi")
                    .replace("{ws}", &ws)
                    .replace(".claude", ".ryuzi")
            })
            .collect()
    }

    /// Those of the recorded rows `rows` after step `label` that hold nothing a run decides
    /// ([`settled`]): what a wait for that screen can match.
    fn fixed(&self, label: &str, rows: std::ops::Range<usize>) -> Vec<(usize, String)> {
        let screen = self.screen(label).into_iter().enumerate();
        screen
            .filter(|(at, row)| {
                rows.contains(at) && !row.contains("{clock}") && settled(row) == *row
            })
            .collect()
    }

    /// Compares rows `rows` of the screen after step `label` with the recorded ones.
    fn assert_rows(&self, capture: &Capture, label: &str, rows: std::ops::Range<usize>) {
        self.assert_after(capture, label, label, rows);
    }

    /// Compares rows `rows` of the screen after step `step` with the recorded screen `label`,
    /// and the cells those rows draw in inverse video: the drawn cursor of an input.
    fn assert_after(
        &self,
        capture: &Capture,
        step: &str,
        label: &str,
        rows: std::ops::Range<usize>,
    ) {
        self.assert_text(capture, step, label, rows.clone());
        let screen = capture.screen(step);
        let drawn: Vec<(usize, usize, usize)> = inverse_runs(screen)
            .into_iter()
            .filter(|(at, ..)| rows.contains(at))
            .collect();
        let recorded = self.recorded_screen(label)["inverse"].as_array();
        let want: Vec<(usize, usize, usize)> = recorded
            .into_iter()
            .flatten()
            .map(|run| {
                let at = |i: usize| run[i].as_u64().unwrap() as usize;
                (at(0), at(1), at(2))
            })
            .filter(|(at, ..)| rows.contains(at))
            .collect();
        assert_eq!(drawn, want, "{} {label}: inverse", self.recorded["case"]);
    }

    /// Compares the text of rows `rows` after step `label`, of a recording of the workflow
    /// commands, which holds no inverse cells and trims every row, an empty composer's too.
    fn assert_trimmed(&self, capture: &Capture, label: &str, rows: std::ops::Range<usize>) {
        let want = self.screen(label);
        let screen = capture.screen(label);
        let text = |row: String| settled(&row).trim_end().to_owned();
        let got: Vec<String> = rows.clone().map(|n| text(row(screen, n))).collect();
        let want: Vec<String> = rows.map(|n| text(want[n].clone())).collect();
        assert_eq!(got, want, "{} {label}", self.recorded["case"]);
    }

    /// Compares the `height` rows of the menu's entry that begins `head`, wherever the list,
    /// which holds built-in commands of Ryuzi's own too, puts them.
    fn assert_entry(&self, capture: &Capture, label: &str, head: &str, height: usize) {
        let want = self.screen(label);
        let screen = capture.screen(label);
        let got: Vec<String> = (0..40).map(|n| row(screen, n)).collect();
        let entry = |rows: &[String]| {
            let at = rows.iter().position(|row| row.starts_with(head));
            at.map(|at| rows[at..at + height].to_vec())
        };
        assert_eq!(entry(&got), entry(&want), "{label}: {got:?}");
    }

    /// As [`Case::assert_after`], the text alone: the recordings of /workflows hold no inverse
    /// cells.
    fn assert_text(
        &self,
        capture: &Capture,
        step: &str,
        label: &str,
        rows: std::ops::Range<usize>,
    ) {
        let want = self.screen(label);
        let screen = capture.screen(step);
        let got: Vec<String> = rows.clone().map(|n| settled(&row(screen, n))).collect();
        let want: Vec<String> = rows.map(|n| settled(&want[n])).collect();
        assert_eq!(got, want, "{} {label}", self.recorded["case"]);
    }

    /// Compares every row below the header.
    fn assert_screen(&self, capture: &Capture, label: &str) {
        self.assert_rows(capture, label, 4..40);
    }

    /// Compares the rows of the dialog open after step `label`, from its rule down, where the
    /// terminal's cursor is hidden.
    fn assert_dialog(&self, capture: &Capture, label: &str) {
        let want = self.screen(label);
        let from = want.iter().position(|row| row.starts_with('─')).unwrap();
        self.assert_rows(capture, label, from..40);
        assert!(
            !capture.screen(label)["cursor"]["visible"].bool(),
            "{label}"
        );
    }
}

/// A row without what a run decides: elapsed seconds, the completion row's verb and time, the
/// time of a reply's label, the effort hint that shows for a while, and the comparator's hint
/// for the agent view, which Ryuzi has not built (ADR 0025).
fn settled(row: &str) -> String {
    let row = row.replace(" · ← for agents", "");
    if row.trim_start() == "◐ medium · /effort" {
        return String::new();
    }
    let done = Regex::new(r"^✻ \p{L}+ for (?:\d+m )?\d+s · done .*$").unwrap();
    if done.is_match(&row) {
        return "✻ Worked for {t} · done {clock}".into();
    }
    let label = Regex::new(r"^ +(?:\d{1,2}:\d{2} [AP]M|\{clock\}) (claude-opus-5-5)$").unwrap();
    let row = label.replace(&row, "{clock} $1");
    let elapsed =
        Regex::new(r"(Completed in |Failed in |Stopped in |completed · |\d+/\d+ · |▱  )\d+s")
            .unwrap();
    elapsed.replace_all(&row, "${1}{t}").into_owned()
}

/// The content of the tool result of call `id` in the request `body`, and whether it is an
/// error.
fn result_of(body: &Value, id: &str) -> (String, bool) {
    let messages = body["messages"].as_array().unwrap();
    let block = messages
        .iter()
        .flat_map(|message| message["content"].as_array().into_iter().flatten())
        .find(|block| block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result of {id}"));
    let text = match &block["content"] {
        Value::String(text) => text.clone(),
        content => content[0]["text"].as_str().unwrap().to_owned(),
    };
    (text, block["is_error"] == true)
}

/// The text of the last message of the request `body`, its blocks joined.
fn last_texts(body: &Value) -> String {
    let message = body["messages"].as_array().unwrap().last().unwrap();
    match &message["content"] {
        Value::String(text) => text.clone(),
        content => content
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// Types `prompt` and sends it.
fn submit(label: &str, prompt: &str) -> [Step; 2] {
    [
        text(&format!("type-{label}"), prompt),
        keys(&format!("submit-{label}"), &["Enter"]),
    ]
}

/// One press of `key` under the step `label`.
fn press(label: &str, key: &str) -> Step {
    keys(label, &[key])
}

/// One press of `key`, and the wait for the screen that `shows` what it changed under the step
/// `label`.
fn pressed(label: &str, key: &str, shows: &str) -> [Step; 2] {
    [acting(press(label, key)), wait_for(label, shows)]
}

/// The steps that wait for the review dialog of a prompt.
fn review() -> Vec<Step> {
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("dialog", "ctrl+g to edit script in $EDITOR"));
    steps
}

/// The launch's result and the notification of a completed run, as the Model gets them: the
/// facts of the recording, in the request after the launch and in the one the end starts. The
/// result ends by naming /workflows, which shows the run (ticket 99).
fn assert_told(case: &Case, description: &str, result: &str) {
    let requests = case.main_requests();
    let (launched, error) = result_of(&requests[1], "toolu_wf53_1");
    assert!(!error, "{launched}");
    assert!(launched.starts_with("The workflow runs in the background as task w"));
    assert!(
        launched.contains(&format!("Summary: {description}")),
        "{launched}"
    );
    let (_, last) = launched.rsplit_once("\n\n").unwrap();
    for fact in ["notification", "/workflows"] {
        assert!(last.contains(fact), "{fact}: {last}");
    }
    let told = last_texts(&requests[2]);
    for fact in [
        "<status>completed</status>".to_owned(),
        format!("<summary>Dynamic workflow \"{description}\" completed</summary>"),
        format!("<result>{result}</result>"),
    ] {
        assert!(told.contains(&fact), "{fact}: {told}");
    }
}

/// workflow-shell-120x40.json, t-inline: under an allow rule an inline script launches, its call
/// and the rows under the composer show it running while its agent is held, and its end
/// completes both rows and starts a Turn of its own.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_workflow_call_shows_its_launch_progress_and_completion() {
    let case = Case::held("t-inline", &[(1, "WF53-CHILD hold.")]);
    // The effort hint can still stand in row 33, above the composer.
    let launched = case.fixed("launched", 4..33);
    let verbose = |label: &str| {
        let rows = case.fixed(label, 4..39);
        drawn_rows(press(label, "Ctrl+O"), &rows, 40)
    };
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("running", "0/1"));
    steps.push(wait_for_rows("launched", &launched, 40));
    steps.extend(verbose("verbose"));
    steps.extend(drawn_rows(press("verbose-off", "Ctrl+O"), &launched, 40));
    steps.push(wait_for("done", "✻ Worked for"));
    steps.extend(verbose("done-verbose"));
    steps.push(press("done-verbose-off", "Ctrl+O"));
    steps.push(wait_gone("composer-back", "Showing detailed transcript"));
    let capture = case.launch(steps, |label| {
        if label == "verbose-off" {
            case.open_gate(1);
        }
    });
    case.assert_screen(&capture, "launched");
    case.assert_rows(&capture, "verbose", 4..39);
    case.assert_screen(&capture, "verbose-off");
    case.assert_screen(&capture, "done");
    case.assert_rows(&capture, "done-verbose", 4..39);
    assert_told(&case, "One held agent", r#"{"answer":"HELD-ANSWER"}"#);
}

/// t-named and t-path: a call by name and one by script path show their own call rows, which the
/// detailed transcript gives the whole path.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_named_call_and_a_script_path_show_their_rows() {
    for (name, description, result) in [
        ("t-named", "Marker fifty-three", "\"named-marker\""),
        ("t-path", "Read from a file", "\"CHILD-ANSWER\""),
    ] {
        let case = Case::new(name);
        let mut steps = submit("run", "Run it.").to_vec();
        steps.extend([
            wait_for("notified", "NOTIFIED-FIFTY-THREE"),
            wait_for("done", "? for shortcuts"),
        ]);
        steps.extend(pressed("verbose", "Ctrl+O", "Showing detailed transcript"));
        steps.push(press("verbose-off", "Ctrl+O"));
        let capture = case.launch(steps, |_| {});
        case.assert_screen(&capture, "done");
        case.assert_rows(&capture, "verbose", 4..39);
        assert_told(&case, description, result);
    }
}

/// t-throw: a script that throws fails its run; the call row, the row under the composer and the
/// notification row say so. The stack in the notification is the engine's own.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_thrown_error_shows_the_failure_rows() {
    let case = Case::new("t-throw");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("notified", "NOTIFIED-FIFTY-THREE"));
    steps.push(wait_for("done", "? for shortcuts"));
    let capture = case.launch(steps, |_| {});
    case.assert_rows(&capture, "done", 4..15);
    case.assert_rows(&capture, "done", 33..40);
    let screen = capture.screen("done");
    let rows: Vec<String> = (15..33).map(|n| row(screen, n)).collect();
    let failed = "● Dynamic workflow \"Throws on purpose\" failed: Error: boom-53";
    assert!(rows[0].starts_with(failed), "{rows:?}");
    let note = rows.iter().position(|row| row == "● NOTIFIED-FIFTY-THREE");
    let note = note.expect("the reply to the notification");
    // The notification's row wraps, its later rows two cells in, and ends with its time.
    assert!(
        rows[1..note - 1].iter().all(|row| row.starts_with("  ")),
        "{rows:?}"
    );
    assert!(rows[note - 2].ends_with("s"), "{rows:?}");
    let told = last_texts(&case.main_requests()[2]);
    assert!(told.contains("<status>failed</status>"), "{told}");
    let summary = "<summary>Dynamic workflow \"Throws on purpose\" failed: Error: boom-53";
    assert!(told.contains(summary), "{told}");
}

/// t-syntax, t-invalid, t-unknown and r-named-deny: a script or name the call cannot run, and a deny rule
/// for the name, leave the error under the call's row.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_call_that_cannot_run_shows_its_error_under_its_row() {
    // Ryuzi words a script's failure its own way after the recorded first words (ticket 41).
    for (name, label, error) in [
        ("t-syntax", "done", "  ⎿  Error: Invalid workflow script: "),
        ("t-invalid", "done", "  ⎿  Error: Invalid workflow script: "),
        (
            "t-unknown",
            "done",
            "  ⎿  Error: Workflow \"nope\" not found. Available:",
        ),
        (
            "r-named-deny",
            "dialog",
            "  ⎿  Error: Workflow marker53 blocked by permission rules",
        ),
    ] {
        let case = Case::new(name);
        let mut steps = submit("run", "Run it.").to_vec();
        steps.push(wait_for("done", "✻ Worked for"));
        let capture = case.launch(steps, |_| {});
        let want = case.screen(label);
        let screen = capture.screen("done");
        assert_eq!(row(screen, 8), want[8], "{name}");
        let got = row(screen, 9).replace('\u{a0}', " ");
        assert!(got.starts_with(error), "{name}: {got}");
    }
}

/// t-phases: a run of two agents counts both on its call row and on its row under the composer.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_run_of_two_phases_counts_its_agents() {
    let case = Case::new("t-phases");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("notified", "NOTIFIED-FIFTY-THREE"));
    steps.push(wait_for("done", "? for shortcuts"));
    let capture = case.launch(steps, |_| {});
    case.assert_screen(&capture, "done");
    assert_eq!(case.agent_requests().len(), 2);
}

/// t-two: two runs have a row each under the composer, aligned by their names; each end is told
/// in a Turn of its own; and a row leaves 30 seconds after its run ended, its call then pointing
/// at /workflows.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn two_runs_have_a_row_each_until_30_seconds_after_their_end() {
    let case = Case::held(
        "t-two",
        &[(1, "WF53-CHILD hold a."), (2, "WF53-CHILD hold b.")],
    );
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("launched", "✻ Waiting for 2 dynamic workflows"),
        sleep("release-a", 100),
        wait_for("escape", "✻ Waiting for 1 dynamic workflow"),
        sleep("release-b", 100),
        wait_for("done", "NOTIFIED-AGAIN"),
        sleep("evicting", 31_000),
        wait_gone("evicted", "◯ b"),
    ]);
    let capture = case.launch(steps, |label| match label {
        "release-a" => case.open_gate(1),
        "release-b" => case.open_gate(2),
        _ => {}
    });
    for label in ["launched", "escape", "done", "evicted"] {
        case.assert_screen(&capture, label);
    }
}

/// t-two: Down selects the first run's row under the composer and then the next, and the mode
/// row says Enter views it; the composer draws no cursor cell meanwhile.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn down_moves_between_the_runs_rows_under_the_composer() {
    let case = Case::held(
        "t-two",
        &[(1, "WF53-CHILD hold a."), (2, "WF53-CHILD hold b.")],
    );
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("launched", "✻ Waiting for 2 dynamic workflows"));
    steps.extend(pressed("down", "Down", "❯ ◯ first-run"));
    steps.extend(pressed("down-2", "Down", "❯ ◯ b"));
    steps.extend([
        press("up", "Up"),
        press("key-escape", "Escape"),
        sleep("release-a", 100),
        wait_for("escape", "✻ Waiting for 1 dynamic workflow"),
        sleep("release-b", 100),
        wait_for("done", "NOTIFIED-AGAIN"),
    ]);
    let capture = case.launch(steps, |label| match label {
        "release-a" => case.open_gate(1),
        "release-b" => case.open_gate(2),
        _ => {}
    });
    for label in ["down", "down-2", "escape"] {
        case.assert_screen(&capture, label);
    }
}

/// t-stop: x on a running run's selected row stops the run and its agents and leaves the row
/// selected, to be cleared. The next prompt tells the Model that the user stopped it, under a row
/// that says so, and 30 s after the stop the run's row leaves.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn x_stops_a_run_from_its_row_and_the_next_prompt_says_so() {
    let case = Case::held("t-stop", &[(1, "WF53-CHILD hold.")]);
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("launched", "✻ Waiting for 1 dynamic workflow"),
        acting(press("down", "Down")),
        wait_for("down", "enter to view"),
        press("key-stop", "x"),
        wait_for("stop", "✘ Stopped"),
    ]);
    steps.extend(submit("again", "Again."));
    steps.extend([
        wait_for("answered", "AGAIN-ANSWER"),
        sleep("again", 1_000),
        sleep("evicting", 31_000),
        sleep("later", 500),
    ]);
    // An agent the stop left running would answer now, and its run's end would start a Turn.
    let capture = case.launch(steps, |label| {
        if label == "stop" {
            case.open_gate(1);
        }
    });
    for label in ["down", "stop", "again", "later"] {
        case.assert_screen(&capture, label);
    }
    // The recorded requests 1, 2 and 4; the third is the agent's one.
    let requests = case.main_requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(case.agent_requests().len(), 1);
    let (launched, error) = result_of(&requests[1], "toolu_wf53_1");
    assert!(!error, "{launched}");
    let task = launched
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("The workflow runs in the background as task "))
        .and_then(|rest| rest.strip_suffix('.'))
        .unwrap_or_else(|| panic!("no task in {launched}"));
    // Request 4 follows the prompt with the notification as its last message, as recorded: the
    // recorded status and summary, and the run it is of. Its other words are Ryuzi's own: that
    // the user stopped a workflow, that the notice is no user input, and that the run gives no
    // result.
    let messages = requests[2]["messages"].as_array().unwrap();
    let prompt = messages[messages.len() - 2].to_string();
    assert!(prompt.contains("Again."), "{prompt}");
    let told = last_texts(&requests[2]);
    for fact in [
        format!("<task-id>{task}</task-id>"),
        "<tool-use-id>toolu_wf53_1</tool-use-id>".to_owned(),
        "<status>killed</status>".to_owned(),
        "<summary>Task \"One held agent\" was stopped by the user</summary>".to_owned(),
        "The user stopped".to_owned(),
        "not user input".to_owned(),
        "no result".to_owned(),
    ] {
        assert!(told.contains(&fact), "{fact}: {told}");
    }
}

/// The row takes x while a Turn runs too, here with the reply after the call still to come; the
/// stop is told with the next prompt. Not recorded.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn x_stops_a_run_from_its_row_while_a_turn_runs() {
    let case = Case::gated("t-stop", &[(1, "WF53-CHILD hold.")], Some(1));
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("launched", "◯ held-one"),
        press("down", "Down"),
        press("key-stop", "x"),
        wait_for("stop", "✘ Stopped"),
        wait_for("replied", "LAUNCHED-FIFTY-THREE"),
        sleep("idle", 1_000),
    ]);
    steps.extend(submit("again", "Again."));
    steps.push(wait_for("answered", "AGAIN-ANSWER"));
    let capture = case.launch(steps, |label| {
        if label == "stop" {
            case.open_gate(0);
            case.open_gate(1);
        }
    });
    let screen = capture.screen("stop");
    let stopped: Vec<String> = (0..40).map(|n| row(screen, n)).collect();
    let stopped = stopped.join("\n");
    assert!(!stopped.contains("LAUNCHED-FIFTY-THREE"), "{stopped}");
    assert!(stopped.contains("x to clear"), "{stopped}");
    let requests = case.main_requests();
    assert_eq!(requests.len(), 3);
    let told = last_texts(&requests[2]);
    assert!(told.contains("<status>killed</status>"), "{told}");
    assert!(!requests[1].to_string().contains("<status>killed</status>"));
}

/// r-inline-yes and r-named-yes: without an allow rule the script is reviewed; nothing runs
/// before Yes, and a plain Yes saves no rule.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_review_runs_the_script_only_after_yes() {
    for (name, description, result) in [
        (
            "r-inline-yes",
            "Review me first",
            r#"{"answer":"CHILD-ANSWER"}"#,
        ),
        ("r-named-yes", "Marker fifty-three", "\"CHILD-ANSWER\""),
    ] {
        let case = Case::new(name);
        let mut steps = review();
        steps.extend([
            checkpoint(sleep("waiting", 1500)),
            press("accept", "Enter"),
            wait_for("notified", "NOTIFIED-FIFTY-THREE"),
            wait_for("done", "? for shortcuts"),
        ]);
        let mut before = None;
        let capture = case.launch(steps, |label| {
            if label == "waiting" {
                before = Some(case.requests().len());
            }
        });
        assert_eq!(
            before,
            Some(1),
            "{name}: no request while the review is open"
        );
        // The named review's saved choice wraps with this run's folder, which
        // `a_named_review_saves_the_rule_for_its_name` compares.
        if name == "r-inline-yes" {
            case.assert_dialog(&capture, "dialog");
        }
        case.assert_screen(&capture, "done");
        assert_told(&case, description, result);
        let settings = fs::read_to_string(case.ws.join(".ryuzi/settings.local.json"));
        assert!(settings.is_err(), "{name}: a plain Yes saves no rule");
    }
}

/// r-inline, r-named and r-path: No and Esc refuse the call; no agent starts, and the next
/// request carries the refusal.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_refused_or_dismissed_review_starts_nothing() {
    for (name, answer) in [
        (
            "r-inline-no",
            vec![
                press("down-1", "Down"),
                press("down-2", "Down"),
                press("enter", "Enter"),
            ],
        ),
        ("r-inline-escape", vec![press("escape", "Escape")]),
        ("r-named-escape", vec![press("escape", "Escape")]),
        (
            "r-named-no",
            vec![
                press("down-1", "Down"),
                press("down-2", "Down"),
                press("down-3", "Down"),
                press("enter", "Enter"),
            ],
        ),
        (
            "r-path-no",
            vec![
                press("down-1", "Down"),
                press("down-2", "Down"),
                press("enter", "Enter"),
            ],
        ),
        ("r-path-escape", vec![press("escape", "Escape")]),
    ] {
        let case = Case::new(name);
        let mut steps = review();
        steps.extend(answer);
        steps.push(wait_for("answered", "Dynamic workflow cancelled"));
        steps.extend(submit("more", "Again."));
        steps.push(wait_for("again", "AGAIN-ANSWER"));
        let capture = case.launch(steps, |_| {});
        if name == "r-inline-no" {
            case.assert_dialog(&capture, "down-2");
        }
        // The named review's saved choice wraps with this run's folder, which
        // `a_named_review_saves_the_rule_for_its_name` compares.
        if name == "r-path-no" {
            case.assert_dialog(&capture, "dialog");
        }
        case.assert_screen(&capture, "answered");
        case.assert_screen(&capture, "again");
        assert!(case.agent_requests().is_empty(), "{name}");
        let requests = case.main_requests();
        assert_eq!(requests.len(), 2, "{name}");
        let (result, error) = result_of(&requests[1], "toolu_wf53_1");
        assert!(
            error && result.starts_with("The user doesn't want to proceed"),
            "{result}"
        );
        assert!(last_texts(&requests[1]).ends_with("Again."), "{name}");
        let settings = fs::read_to_string(case.ws.join(".ryuzi/settings.local.json"));
        assert!(settings.is_err(), "{name}: a refusal saves no rule");
    }
}

/// r-named-saved: a call by name offers to save the rule for its name, saves it as a local one,
/// and the next call of that name runs without a review.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_named_review_saves_the_rule_for_its_name() {
    let case = Case::new("r-named-saved");
    let mut steps = review();
    steps.extend([
        press("down-1", "Down"),
        press("saved", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "? for shortcuts"),
    ]);
    steps.extend(submit("second", "Run it again."));
    steps.push(wait_for("second", "NOTIFIED-AGAIN"));
    let capture = case.launch(steps, |_| {});

    // The recorded choice wraps its folder under it; this run's folder wraps where its own
    // length makes it.
    let mut want = case.screen("dialog");
    let at = want
        .iter()
        .position(|row| row.contains("2. Yes, and don't ask"))
        .unwrap();
    let label = format!(
        "Yes, and don't ask again for marker53 in {}",
        case.ws.display()
    );
    let mut lines: Vec<String> = Vec::new();
    for word in label.split(' ') {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= 113 => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    let choice = lines.iter().enumerate().map(|(n, line)| match n {
        0 => format!("    2. {line}"),
        _ => format!("       {line}"),
    });
    want.splice(at..at + 2, choice.collect::<Vec<_>>());
    let from = want.iter().position(|row| row.starts_with('─')).unwrap();
    let want = &want[from..];
    let screen = capture.screen("dialog");
    let got: Vec<String> = (40 - want.len()..40).map(|n| row(screen, n)).collect();
    assert_eq!(got, want, "the named review");

    case.assert_after(&capture, "done", "saved", 4..40);
    let settings = fs::read_to_string(case.ws.join(".ryuzi/settings.local.json")).unwrap();
    let settings: Value = serde_json::from_str(&settings).unwrap();
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["Workflow(marker53)"])
    );
    let second = capture.screen("second");
    let text: Vec<String> = (0..40).map(|n| row(second, n)).collect();
    assert!(
        !text
            .iter()
            .any(|row| row.contains("Run a dynamic workflow?")),
        "{text:?}"
    );
    assert_eq!(case.agent_requests().len(), 2);
}

/// Ticket 53 AC3, with r-path-yes: what runs is the script the review showed, though the file
/// changed while it was open (source only: chunk-8d7sd4x9.js `checkPermissions`, `updatedInput`).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_reviewed_script_runs_though_its_file_changed() {
    let case = Case::new("r-path-yes");
    let file = case.ws.join(r"flows\path53.js");
    let shown = fs::read_to_string(&file).unwrap();
    let changed = shown.replace("from the file.", "from the changed file.");
    let mut steps = review();
    steps.extend([
        checkpoint(sleep("changing", 500)),
        press("accept", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "? for shortcuts"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "changing" {
            fs::write(&file, &changed).unwrap();
        }
    });
    case.assert_dialog(&capture, "dialog");
    case.assert_screen(&capture, "done");
    assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    let agents = case.agent_requests();
    assert_eq!(agents.len(), 1);
    let task = agents[0].to_string();
    assert!(task.contains("WF53-CHILD from the file."), "{task}");
    assert!(!task.contains("from the changed file."), "{task}");
}

/// r-inline-amend-yes and r-inline-amend-no: Tab turns Yes and No into inputs; the words go
/// with the answer.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn tab_adds_words_to_a_reviews_answer() {
    let case = Case::new("r-inline-amend-yes");
    let mut steps = review();
    steps.extend([
        acting(press("tab", "Tab")),
        wait_for("tab", "what to do"),
        acting(text("words", "mind the gap")),
        wait_for("words", "mind the gap"),
        press("accept", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "? for shortcuts"),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_dialog(&capture, "tab");
    case.assert_dialog(&capture, "words");
    case.assert_screen(&capture, "done");
    let requests = case.main_requests();
    assert!(last_texts(&requests[1]).contains("mind the gap"));

    let case = Case::new("r-inline-amend-no");
    let mut steps = review();
    steps.extend([
        press("down-1", "Down"),
        press("down-2", "Down"),
        acting(press("tab", "Tab")),
        wait_for("tab", "what to do"),
        acting(text("words", "not this one")),
        wait_for("words", "not this one"),
        acting(press("enter", "Enter")),
        wait_for("enter", "AGAIN-ANSWER"),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_dialog(&capture, "tab");
    case.assert_dialog(&capture, "words");
    case.assert_rows(&capture, "enter", 4..13);
    assert!(case.agent_requests().is_empty());
    let (result, error) = result_of(&case.main_requests()[1], "toolu_wf53_1");
    assert!(error && result.ends_with("not this one"), "{result}");
}

/// r-edit: ctrl+g opens the script in the editor; the review shows what it saved, and that runs.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn ctrl_g_edits_the_reviewed_script() {
    let case = Case::new("r-edit");
    let dir = case.probe.dir("editor");
    let script = case.recorded["queue"][0]["input"]["script"]
        .as_str()
        .unwrap();
    let edited = script
        .replace("Review me first", "Edited in the editor")
        .replace("answer.", "answer edited.");
    fs::write(dir.join("edited.js"), edited).unwrap();
    let editor = dir.join("editor.cmd");
    fs::write(&editor, "@copy /y \"%~dp0edited.js\" %1 >nul\r\n").unwrap();
    let mut steps = review();
    steps.extend([
        press("edit", "Ctrl+G"),
        wait_for("edited", "Edited in the editor"),
        press("accept", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "? for shortcuts"),
    ]);
    let variables = [("VISUAL", editor.display().to_string())];
    let capture = case.launch_with(steps, &variables, &mut |_| {});
    case.assert_dialog(&capture, "edited");
    case.assert_screen(&capture, "done");
    let task = case.agent_requests()[0].to_string();
    assert!(task.contains("WF53-CHILD answer edited."), "{task}");
}

/// r-inline-raw: the third choice swaps the phases for the script and back; No still refuses.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_review_shows_the_raw_script() {
    let case = Case::new("r-inline-raw");
    let mut steps = review();
    steps.extend(pressed("down-1", "Down", "❯ 2. View raw script"));
    steps.extend(pressed("raw", "Enter", "❯ 2. View workflow summary"));
    steps.extend(pressed("raw-down", "Down", "❯ 3. No"));
    steps.extend(pressed("raw-enter", "Enter", "? for shortcuts"));
    let capture = case.launch(steps, |_| {});
    case.assert_dialog(&capture, "down-1");
    case.assert_dialog(&capture, "raw");
    case.assert_dialog(&capture, "raw-down");
    case.assert_screen(&capture, "raw-enter");
    assert!(case.agent_requests().is_empty());
}

/// w-yes: a workflow agent's call that needs approval asks in the shell, naming its workflow,
/// while the run goes on.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_workflow_agents_question_names_its_workflow() {
    let case = Case::new("w-yes");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("waits", "✻ Waiting for 1 dynamic workflow"),
        checkpoint(wait_for("ask", "Do you want to create out53.txt?")),
        press("accept", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "? for shortcuts"),
    ]);
    let mut before = None;
    let capture = case.launch(steps, |label| {
        if label == "ask" {
            before = Some(case.ws.join("out53.txt").exists());
        }
    });
    assert_eq!(before, Some(false), "nothing is written before the answer");
    case.assert_screen(&capture, "ask");
    case.assert_screen(&capture, "done");
    let written = fs::read_to_string(case.ws.join("out53.txt")).unwrap();
    assert_eq!(written, "WRITTEN-53\n");
    let (result, error) = result_of(&case.agent_requests()[1], "toolu_child53_w");
    assert!(!error && result.contains("out53.txt"), "{result}");
}

/// w-no, w-escape and w-unanswered: a refused question writes nothing and the agent goes on with
/// the refusal; an unanswered one grants nothing.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_refused_or_unanswered_agent_question_writes_nothing() {
    for (name, answer) in [
        (
            "w-no",
            vec![
                press("down-1", "Down"),
                press("down-2", "Down"),
                press("enter", "Enter"),
            ],
        ),
        ("w-escape", vec![press("escape", "Escape")]),
    ] {
        let case = Case::new(name);
        let mut steps = submit("run", "Run it.").to_vec();
        steps.push(wait_for("ask", "Do you want to create out53.txt?"));
        steps.extend(answer);
        steps.push(wait_for("notified", "NOTIFIED-FIFTY-THREE"));
        steps.push(wait_for("done", "? for shortcuts"));
        let capture = case.launch(steps, |_| {});
        case.assert_screen(&capture, "ask");
        case.assert_screen(&capture, "done");
        assert!(!case.ws.join("out53.txt").exists(), "{name}");
        let agents = case.agent_requests();
        assert_eq!(agents.len(), 2, "{name}");
        let (result, error) = result_of(&agents[1], "toolu_child53_w");
        assert!(error, "{result}");
        assert!(
            result.starts_with("Permission for this tool use was denied."),
            "{result}"
        );
    }

    let case = Case::new("w-unanswered");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("ask", "Do you want to create out53.txt?"),
        checkpoint(sleep("still", 5000)),
        // Ctrl+C at an open question only answers it, so it is refused before the exit keys.
        press("escape", "Escape"),
        wait_for("done", "✻ Worked for"),
    ]);
    let mut unanswered = None;
    let capture = case.launch(steps, |label| {
        if label == "still" {
            let written = case.ws.join("out53.txt").exists();
            unanswered = Some((written, case.agent_requests().len()));
        }
    });
    case.assert_screen(&capture, "still");
    assert_eq!(
        unanswered,
        Some((false, 1)),
        "nothing runs while it is open"
    );
}

/// w-accept-edits and w-default-mode: the agent asks under the Session's mode, so acceptEdits
/// asks nothing and default mode asks without an ask rule.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_workflow_agent_asks_under_the_sessions_mode() {
    let case = Case::new("w-accept-edits");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for_within("notified", "NOTIFIED-FIFTY-THREE", 30_000));
    steps.push(wait_for("done", "✻ Worked for"));
    let capture = case.launch(steps, |_| {});
    case.assert_screen(&capture, "done");
    let written = fs::read_to_string(case.ws.join("out53.txt")).unwrap();
    assert_eq!(written, "WRITTEN-53\n");

    let case = Case::new("w-default-mode");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.extend([
        wait_for("waits", "✻ Waiting for 1 dynamic workflow"),
        wait_for("ask", "Do you want to create out53.txt?"),
        press("accept", "Enter"),
        wait_for("notified", "NOTIFIED-FIFTY-THREE"),
        wait_for("done", "✻ Worked for"),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_screen(&capture, "ask");
    case.assert_screen(&capture, "done");
}

/// A run goes on through /clear, as a background command does: its row stays and its agent's
/// question still reaches the shell. Not recorded; Ryuzi's own.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_run_keeps_its_row_and_its_question_through_clear() {
    let case = Case::held("w-yes", &[(1, "WF53-CHILD write the file.")]);
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("launched", "0/1"));
    steps.extend(submit("clear", "/clear"));
    steps.extend([
        checkpoint(sleep("cleared", 1500)),
        wait_for("ask", "from the \"writer\" workflow"),
        press("escape", "Escape"),
        wait_for("done", "NOTIFIED-FIFTY-THREE"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "cleared" {
            case.open_gate(1);
        }
    });
    let cleared = capture.screen("cleared");
    let rows: Vec<String> = (0..40).map(|n| row(cleared, n)).collect();
    assert!(!rows.iter().any(|row| row.contains("LAUNCHED")), "{rows:?}");
    assert!(
        rows.iter().any(|row| row.starts_with("  ◯ writer  ")),
        "{rows:?}"
    );
    assert!(!case.ws.join("out53.txt").exists());
}

/// A reopened Session shows its Workflow call with where to see the run, and the row of its end
/// (chunk-cjkrppb5.js; workflow-browser-120x40.json, wb-r-continue).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_reopened_session_keeps_its_workflow_rows() {
    let mut case = Case::new("t-named");
    let mut steps = submit("run", "Run it.").to_vec();
    steps.push(wait_for("done", "NOTIFIED-FIFTY-THREE"));
    case.launch(steps, |_| {});

    case.recorded["argv"]
        .as_array_mut()
        .unwrap()
        .push("--continue".into());
    let steps = vec![wait_for("reopened", "NOTIFIED-FIFTY-THREE")];
    let capture = case.launch(steps, |_| {});
    let screen = capture.screen("reopened");
    let rows: Vec<String> = (0..40).map(|n| settled(&row(screen, n))).collect();
    let at = rows
        .iter()
        .position(|row| row == "● Workflow(dynamic workflow: marker53)");
    let at = at.unwrap_or_else(|| panic!("no Workflow call: {rows:?}"));
    assert_eq!(
        rows[at + 1],
        "  ⎿ \u{a0}/workflows to view dynamic workflow runs"
    );
    let ended = "● Dynamic workflow \"Marker fifty-three\" completed · {t}";
    assert!(rows.iter().any(|row| row == ended), "{rows:?}");
}

/// Types `typed` into the empty composer, waits for all of it and for `shown`, and erases it
/// again, the screen that shows both being the recorded screen `label`. The list of a part of
/// `typed` can hold `shown` too.
fn query(label: &str, typed: &str, shown: &str) -> [Step; 4] {
    let erase = vec!["Backspace"; typed.chars().count()];
    [
        text(&format!("type-{label}"), typed),
        wait_for(&format!("typed-{label}"), &format!("\u{276f}\u{a0}{typed}")),
        wait_for(label, shown),
        keys(&format!("erase-{label}"), &erase),
    ]
}

/// workflow-commands-120x40.json, t-menu: each saved workflow is a command tagged
/// `[dynamic workflow]` with the description of the definition its name runs, a command or a
/// skill of the same name stands for it, and the menu asks the Model nothing. The rows of the
/// built-in commands are not compared: Ryuzi has its own.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_menu_lists_each_workflow_and_asks_the_model_nothing() {
    let case = Case::menu("t-menu");
    // The query of each recorded screen, what says the menu is drawn, and its first row.
    let queries = [
        ("q58", "/58", "holds it, one line each", 29),
        ("flow", "/flow58", "holds it, one line each", 32),
        ("plain", "/plain58", "Plain marker fifty-eight", 33),
        ("twin", "/twin58", "Project twin fifty-eight", 33),
        ("dup", "/dup58", "Second duplicate fifty-eight", 33),
        ("user", "/user58", "User marker fifty-eight", 33),
        ("noname", "/noname58", "No commands match \"/noname58\"", 33),
        ("late", "/late58", "No commands match \"/late58\"", 33),
        ("words", "/two", "No commands match \"/two\"", 33),
        ("clash", "/clash58", "Command side of a clash", 33),
        ("skillc", "/skill58", "❯ /skill58", 0),
    ];
    let mut steps = Vec::new();
    for (label, typed, shown, _) in queries {
        steps.extend(query(label, typed, shown));
    }
    let listed = "holds it, one line each";
    steps.extend([
        text("type-flow", "/flow58"),
        wait_for("flow-listed", listed),
        text("type-args", " "),
        wait_gone("args", listed),
    ]);
    let capture = case.launch(steps, |_| {});
    for (label, _, _, from) in queries {
        // The skill's row is followed by built-in commands, of which Ryuzi has its own.
        if label == "skillc" {
            case.assert_entry(&capture, label, "  \u{276f} /skill58 ", 1);
            case.assert_trimmed(&capture, label, 34..40);
        } else {
            case.assert_trimmed(&capture, label, from..40);
        }
    }
    case.assert_trimmed(&capture, "args", 34..40);
    assert!(case.requests().is_empty(), "the menu asked the Model");
}

/// t-names: a project workflow of a built-in command's name has no command and is named under
/// the composer, one of a bundled skill's name takes its place, and a user workflow of a
/// built-in's name stands before it.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_built_in_name_decides_whether_a_workflow_has_a_command() {
    let case = Case::menu("t-names");
    let queries = [
        ("q", "/q58", "User workflow named status q58"),
        ("status", "/status", "User workflow named status q58"),
        ("debug", "/debug", "Project workflow named debug q58"),
        ("loop", "/loop", "Project workflow named loop q58"),
        ("quit", "/quit", "(quit)"),
        ("init", "/init", "\u{276f} /init"),
        ("help", "/help", "Show help and available commands"),
    ];
    let mut steps = Vec::new();
    for (label, typed, shown) in queries {
        steps.extend(query(label, typed, shown));
    }
    let capture = case.launch(steps, |_| {});
    case.assert_trimmed(&capture, "q", 30..40);
    for label in ["status", "debug", "loop"] {
        case.assert_entry(&capture, label, &format!("  \u{276f} /{label} "), 1);
        case.assert_trimmed(&capture, label, 34..40);
    }
    for label in ["quit", "init", "help"] {
        case.assert_trimmed(&capture, label, 34..40);
        let screen = capture.screen(label);
        let menu: Vec<String> = (0..34).map(|n| row(screen, n)).collect();
        assert!(
            !menu.iter().any(|row| row.contains("[dynamic workflow]")),
            "{label}: {menu:?}"
        );
    }
}

/// The names a workflow cannot have are told of in three launches at most, counted in the global
/// state file, as the comparator's launch notice is (chunk-7efwbsvy.js `l9t`,
/// "bundled-skill-namesakes"; its rows are t-menu's).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_kept_workflow_name_is_told_of_in_three_launches() {
    let case = Case::menu("t-menu");
    case.probe.edit_global_state(|members| {
        let seen = Json::parse(r#"{"bundled-skill-namesakes": 2}"#);
        members.push(("seenNotifications".to_owned(), seen));
    });
    for (launch, told) in [(3, true), (4, false)] {
        let capture = case.launch(vec![sleep("start", 500)], |_| {});
        let screen = capture.screen("start");
        let rows: Vec<String> = (0..40).map(|n| row(screen, n)).collect();
        let shown = rows.iter().any(|row| row.contains("No slash command for"));
        assert_eq!(shown, told, "launch {launch}: {rows:?}");
        let seen = &case.probe.global_state()["seenNotifications"]["bundled-skill-namesakes"];
        assert_eq!(seen.to_text(), "3", "launch {launch}");
    }
}

/// The latest command the request `body` tells of is `name`, and what follows asks for a run of
/// the workflow by that name with `args`.
fn assert_asks_to_run(body: &Value, name: &str, args: Option<&str>) {
    let messages = body["messages"].as_array().unwrap();
    let texts: Vec<&str> = messages
        .iter()
        .flat_map(|message| match &message["content"] {
            Value::String(text) => vec![text.as_str()],
            content => (content.as_array().into_iter().flatten())
                .filter_map(|block| block["text"].as_str())
                .collect(),
        })
        .collect();
    let told = texts.join(
        "
",
    );
    let told = &told[told.rfind("<command-message>").expect("a command")..];
    let call = match args {
        Some(args) => format!(
            "Workflow({{\"name\": {}, \"args\": {}}})",
            Value::from(name),
            Value::from(args)
        ),
        None => format!("Workflow({{\"name\": {}}})", Value::from(name)),
    };
    for fact in [format!("<command-name>/{name}</command-name>"), call] {
        assert!(told.contains(&fact), "{fact}: {told}");
    }
}

/// t-submit: a submitted workflow command is echoed with its trimmed arguments and sends the
/// Model the request to run the workflow; a reply in text starts no run.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_submitted_command_asks_the_model_to_run_the_workflow() {
    let case = Case::menu("t-submit");
    let mut steps = submit("args", "/flow58 alpha \"beta gamma\"").to_vec();
    steps.push(wait_for("first", "FIRST-DONE"));
    steps.extend(submit("blank", "/plain58    "));
    steps.push(wait_for("second", "SECOND-DONE"));
    steps.extend(submit("user", "/user58   spaced   out   "));
    steps.push(wait_for("third", "THIRD-DONE"));
    steps.extend([
        text("type-menu", "/flo"),
        wait_for("menu-typed", "holds it, one line each"),
        press("submit-menu", "Enter"),
        wait_for("fourth", "FOURTH-DONE"),
        sleep("menu", 500),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_entry(&capture, "menu-typed", "  \u{276f} /flow58", 2);
    case.assert_trimmed(&capture, "menu-typed", 34..40);
    case.assert_trimmed(&capture, "menu", 6..40);
    let requests = case.main_requests();
    assert_eq!(requests.len(), 4);
    assert_asks_to_run(&requests[0], "flow58", Some("alpha \"beta gamma\""));
    assert_asks_to_run(&requests[1], "plain58", None);
    assert_asks_to_run(&requests[2], "user58", Some("spaced   out"));
    assert_asks_to_run(&requests[3], "flow58", None);
    assert!(case.agent_requests().is_empty());
}

/// t-call: the Model's Workflow call for a submitted command is reviewed and runs as any call
/// of a saved workflow.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_commands_workflow_call_is_reviewed_and_completes() {
    let case = Case::command("t-call");
    let mut steps = submit("call", "/flow58 alpha").to_vec();
    steps.extend([
        wait_for("dialog", "ctrl+g to edit script in $EDITOR"),
        press("accept", "Enter"),
        wait_for("done", "NOTIFIED-58"),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_dialog(&capture, "dialog");
    case.assert_trimmed(&capture, "done", 6..10);
    let requests = case.main_requests();
    let (launched, error) = result_of(&requests[1], "toolu_c58");
    assert!(!error, "{launched}");
    assert!(last_texts(&requests[2]).contains("<status>completed</status>"));
}

/// A plugin's workflow in the shell (ADR 0097; not recorded): its command stands in the menu
/// under the plugin's name, asks for the call of that name, and the call is reviewed and runs as
/// that of a custom one (t-call, with a plugin's file in the place of the project's).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_plugins_workflow_is_listed_reviewed_and_run_by_its_name() {
    let fixture: Value = serde_json::from_str(COMMANDS).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let call = cases.iter().find(|case| case["case"] == "t-call");
    let mut call = call.unwrap().clone();
    let script = "export const meta = { name: 'build', description: 'Build marker' };
                  return 'R-build58';
";
    call["files"] = serde_json::json!([
        {"path": "{ws}/plug58/.ryuzi-plugin/plugin.json", "text": "{\"name\": \"plug58\"}"},
        {"path": "{ws}/plug58/workflows/build.js", "text": script},
    ]);
    let argv = call["argv"].as_array_mut().unwrap();
    argv.splice(0..0, ["--plugin-dir", "./plug58"].map(Value::from));
    call["queue"][0]["input"] = serde_json::json!({"name": "plug58:build", "args": "alpha"});
    let case = Case::of(call, &[], None);
    let capture = case.launch(
        vec![
            text("type", "/plug58:build alpha"),
            wait_for("menu", "/plug58:build alpha"),
            press("submit", "Enter"),
            wait_for("dialog", "ctrl+g to edit script in $EDITOR"),
            press("accept", "Enter"),
            wait_for("done", "NOTIFIED-58"),
        ],
        |_| {},
    );
    let dialog = shown(&capture, "dialog").join(
        "
",
    );
    assert!(dialog.contains("Build marker"), "{dialog}");
    assert!(
        dialog.contains("don't ask again for plug58:build"),
        "{dialog}"
    );
    let requests = case.main_requests();
    assert_asks_to_run(&requests[0], "plug58:build", Some("alpha"));
    let (launched, error) = result_of(&requests[1], "toolu_c58");
    assert!(!error, "{launched}");
    let told = last_texts(&requests[2]);
    assert!(told.contains("R-build58"), "{told}");
}

/// t-skill: the Model's Skill call for a workflow's command asks a person first, and then loads
/// what a submission sends.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_skill_call_for_a_workflow_asks_and_loads_its_prompt() {
    let case = Case::command("t-skill");
    let mut steps = submit("run", "Load it.").to_vec();
    steps.extend([
        wait_for("dialog", "Do you want to proceed?"),
        press("accept", "Enter"),
        wait_for("done", "SKILL-DONE"),
        sleep("settled", 500),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_dialog(&capture, "dialog");
    case.assert_after(&capture, "settled", "done", 6..13);
    let requests = case.main_requests();
    let (loaded, error) = result_of(&requests[1], "toolu_tsk58");
    assert!(!error, "{loaded}");
    assert_eq!(loaded, "Launching skill: flow58");
    let told = requests[1].to_string();
    let call = r#"Workflow({\"name\": \"flow58\", \"args\": \"alpha\"})"#;
    assert!(told.contains(call), "{told}");
}

/// t-panels: the custom commands of /help list each workflow as a dynamic workflow.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn help_lists_workflows_among_the_custom_commands() {
    let case = Case::command("t-panels");
    let mut steps = submit("help", "/help").to_vec();
    steps.extend([
        wait_for("help", "Custom commands"),
        press("help-right", "Right"),
        press("help-right2", "Right"),
        wait_for("help3", "User marker fifty-eight"),
        press("help-esc", "Escape"),
        sleep("closed", 500),
    ]);
    let capture = case.launch(steps, |_| {});
    // Row 30 is the one long description, which Ryuzi's /help cuts two cells sooner.
    case.assert_trimmed(&capture, "help3", 27..30);
    case.assert_trimmed(&capture, "help3", 31..36);
    assert!(case.requests().is_empty());
}

/// t-off-env and t-off-setting (F12 R67; ticket f12-background-and-delegated-work/55): with
/// workflows off, no saved workflow is a command, a submitted name is unknown, and no warning of a
/// kept name shows.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_off_take_the_named_commands_away() {
    for name in ["t-off-env", "t-off-setting"] {
        let case = Case::menu(name);
        let settings = &case.recorded["userSettings"];
        case.probe.write_settings(&format!("{settings}\n"));
        let variables: Vec<(&'static str, String)> = (case.recorded["environment"].as_object())
            .into_iter()
            .flatten()
            .map(|(name, value)| {
                let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
                let name: &'static str = name.leak();
                (name, value.as_str().unwrap().to_owned())
            })
            .collect();
        let mut steps = query("q58", "/58", "Command side of a clash").to_vec();
        steps.extend(query("flow", "/flow58", "No commands match"));
        let typed = case.recorded["screens"].as_array().unwrap().len() > 2;
        if typed {
            steps.extend([
                text("type-flow-off", "/flow58 x"),
                press("submit-flow-off", "Enter"),
                wait_for("flow-off", "Unknown command: /flow58"),
            ]);
        }
        let capture = case.launch_with(steps, &variables, &mut |_| {});
        case.assert_trimmed(&capture, "q58", 32..40);
        case.assert_trimmed(&capture, "flow", 35..40);
        if typed {
            case.assert_trimmed(&capture, "flow-off", 4..12);
        }
        for label in ["q58", "flow"] {
            let rows = shown(&capture, label);
            let kept = rows.iter().any(|row| row.contains("No slash command for"));
            assert!(!kept, "{name} {label}: {rows:?}");
        }
        assert!(case.requests().is_empty(), "{name}: the Model was asked");
    }
}

/// A folder above the Workspace whose workflows were not read, being untrusted, is named under the
/// composer, but not while workflows are off, and no launch is counted then (F12 R67; source-only,
/// chunk-7efwbsvy.js `F9t`; ticket f12-background-and-delegated-work/55).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_off_name_no_untrusted_folder() {
    let probe = Probe::new();
    let ws = probe.dir("outer/ws");
    let far = probe.dir("outer/.ryuzi/workflows").join("far.js");
    fs::write(
        far,
        "export const meta = { name: 'far', description: 'Far' }\nreturn 1\n",
    )
    .unwrap();
    probe.seed_profile(&[&ws]);
    let warned = |variables: &[(&'static str, String)]| {
        let mut steps = vec![wait_for("start", "? for shortcuts")];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[], &ws, (120, 40), &steps, variables);
        let rows = shown(&capture, "start");
        rows.iter()
            .any(|row| row.contains("  \u{26a0} Workflows in "))
    };
    assert!(!warned(&[("RYUZI_DISABLE_WORKFLOWS", "1".into())]));
    assert!(warned(&[]));
    let seen = &probe.global_state()["seenNotifications"]["workflow-folders-never-trusted"];
    assert_eq!(seen.to_text(), "1");
}

/// deep-research-120x40.json, t-deep (F12 R79, R80; ticket f12-background-and-delegated-work/55):
/// the bundled workflow's menu row; a submission without a question and one with it; the review of
/// the launch, whose outline shows the start of Ryuzi's own prompts; the run, its end and the
/// /workflows panel of it.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_bundled_deep_research_runs_from_its_command() {
    let fixture: Value = serde_json::from_str(RESEARCH).unwrap();
    let mut recorded = fixture["cases"][0].clone();
    let queue = recorded["queue"].as_array().unwrap().clone();
    let (main, agents): (Vec<Value>, Vec<Value>) =
        queue.into_iter().partition(|reply| reply["to"] == "main");
    recorded["queue"] = main.into();
    recorded["agentQueue"] = agents.into();
    // As `Case::menu`: a long name keeps the descriptions in the recorded column.
    recorded["files"] = serde_json::json!([
        {"path": "{ws}/.claude/commands/zzzzzzzzzzzzzzzzzzzzzzzz.md", "text": "Z\n"}
    ]);
    // The three searches answer once the screen of the running workflow is read.
    let searches = [2, 3, 4];
    let case = Case::of(recorded, &searches.map(|search| (search, AGENT)), None);
    let mut steps = query("menu", "/deep", "adversarially verify claims").to_vec();
    steps.extend(query(
        "name",
        "/deep-research",
        "adversarially verify claims",
    ));
    steps.extend(submit("empty", "/deep-research"));
    steps.extend([
        wait_for("empty-reply", "DEEP-EMPTY"),
        wait_for("empty-running", " · done "),
    ]);
    steps.extend(submit("asked", "/deep-research  why is the sky blue "));
    steps.extend([
        wait_for("asked-running", "ctrl+g to edit script in $EDITOR"),
        press("accept", "Enter"),
        wait_for("launched", "DEEP-LAUNCHED"),
        wait_for("waiting", "Waiting for 1 dynamic workflow"),
        wait_for("yes", "1/4 · "),
        wait_for("notified", "DEEP-NOTIFIED"),
        wait_gone("done", "Working…"),
    ]);
    steps.extend(submit("panel-command", "/workflows"));
    steps.extend([
        wait_for("panel", "Scope · 1 agent"),
        press("escape", "Escape"),
        wait_gone("panel-esc", "▔▔▔"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "yes" {
            searches.iter().for_each(|search| case.open_gate(*search));
        }
    });

    for label in ["menu", "name"] {
        case.assert_entry(&capture, label, "  \u{276f} /deep-research ", 2);
        case.assert_trimmed(&capture, label, 36..40);
    }
    case.assert_trimmed(&capture, "empty-running", 4..11);
    // The review: every row but the outline's call prompts, which are each script's own words.
    let want = case.screen("asked-running");
    let from = want.iter().position(|row| row.starts_with('─')).unwrap();
    let screen = capture.screen("asked-running");
    let got: Vec<String> = (from..40)
        .map(|n| {
            let row = row(screen, n).trim_end().to_owned();
            match row.starts_with("       · ") {
                true => "       · {the outline's call prompts}".into(),
                false => row,
            }
        })
        .collect();
    let want: Vec<String> = (from..40).map(|n| want[n].trim_end().to_owned()).collect();
    assert_eq!(got, want, "asked-running");
    case.assert_trimmed(&capture, "yes", 6..40);
    case.assert_trimmed(&capture, "done", 6..40);
    case.assert_panel(&capture, "panel");
    case.assert_trimmed(&capture, "panel-esc", 6..40);

    let requests = case.main_requests();
    assert_eq!(requests.len(), 4);
    assert_asks_to_run(&requests[0], "deep-research", None);
    assert_asks_to_run(&requests[1], "deep-research", Some("why is the sky blue"));
    assert!(last_texts(&requests[3]).contains("<status>completed</status>"));
    assert_eq!(case.agent_requests().len(), 4);
}

// The workflow switches, the size warning and the ultracode texts in the shell (F12 R67, R68,
// R70; ticket f12-background-and-delegated-work/31), replaying
// fixtures/background/workflow-switches-120x40.json, workflow-size-warning-120x40.json and
// ultracode-120x40.json. CLAUDE_CODE_ variables are set under their RYUZI_ names (ADR 0004).
//
// The texts the Model is sent are Ryuzi's own (ADR 0025 as amended by ADR 0079) and compared by
// these facts alone, each in a system-role message: the keyword's opts the turn into the Workflow
// tool, and the standing instruction of the setting says that ultracode is on and names the tool.
// The notice the comparator shows while the word is typed, its ultracode labels and the skill it
// loads beside these texts are not built (the ledger row of R70).

fn switches_fixture(name: &str) -> Value {
    let text = match name {
        "off" => include_str!("../../../tests/fixtures/background/workflow-switches-120x40.json"),
        "size" => {
            include_str!("../../../tests/fixtures/background/workflow-size-warning-120x40.json")
        }
        _ => include_str!("../../../tests/fixtures/background/ultracode-120x40.json"),
    };
    serde_json::from_str(text).unwrap()
}

/// A shell launch in a trusted Workspace with the recorded settings of a case, against a mock
/// with the replies of a queue, each a head of matching rules and a script.
struct Switched {
    probe: Probe,
    ws: PathBuf,
    gates: PathBuf,
    mock: MockProvider,
    variables: Vec<(&'static str, String)>,
}

impl Switched {
    fn new(case: &Value, queue: &[(String, String)]) -> Switched {
        let probe = Probe::new();
        let ws = probe.home.join("ws");
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        probe.seed_profile(&[&ws]);
        let mut user = serde_json::json!({"theme": "auto"});
        for (key, value) in case["userSettings"].as_object().into_iter().flatten() {
            user[key] = value.clone();
        }
        probe.write_settings(&format!("{user}\n"));
        let allow = serde_json::json!({"permissions": {"allow": ["Workflow"]}});
        fs::write(ws.join(".ryuzi/settings.local.json"), allow.to_string()).unwrap();
        let variables = (case["env"].as_object().into_iter().flatten())
            .map(|(name, value)| {
                let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
                let name: &'static str = name.leak();
                (name, value.as_str().unwrap().to_owned())
            })
            .collect();
        let gates = probe.dir("mock");
        let mut args: Vec<String> = ["--target-model", MODEL, "--reply", "ok"]
            .map(str::to_owned)
            .to_vec();
        for (n, (head, script)) in queue.iter().enumerate() {
            let path = gates.join(format!("queue-{n}.sse"));
            let head = head.replace("{gates}", &gates.display().to_string());
            fs::write(&path, format!("{head}\n{script}")).unwrap();
            args.push("--queue-events".into());
            args.push(path.display().to_string());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&gates, &args);
        Switched {
            probe,
            ws,
            gates,
            mock,
            variables,
        }
    }

    /// Runs `steps` once the composer shows, then exits; `observe` hears each step's label.
    fn launch(&self, steps: Vec<Step>, mut observe: impl FnMut(&str)) -> Capture {
        let mut extra = vec![
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ];
        extra.extend(self.variables.iter().cloned());
        let mut all = vec![wait_for("composer", "? for shortcuts")];
        all.extend(steps);
        all.extend(exit_by_ctrl_c_twice());
        let observed = |record: &Json| observe(record["label"].str());
        self.probe
            .launch_observed(&[], &self.ws, (120, 40), &all, &extra, observed)
    }

    /// The last request that offers tools: the main conversation's.
    fn last_main_request(&self) -> Value {
        let bodies = self.mock.log().into_iter().filter_map(|record| {
            if record["type"].str() != "request" || record["path"].str() != "/v1/messages" {
                return None;
            }
            serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok()
        });
        let mut main = bodies.filter(|body| body["model"] == MODEL && body["tools"].is_array());
        main.next_back()
            .expect("a request of the main conversation")
    }
}

/// The rows of the screen after step `label`.
fn shown(capture: &Capture, label: &str) -> Vec<String> {
    let screen = capture.screen(label);
    (0..40)
        .map(|n| row(screen, n).trim_end().to_owned())
        .collect()
}

/// The one recorded row of `rows`, a member holding a row by its number.
fn recorded_row(rows: &Value) -> &str {
    let mut rows = rows.as_object().unwrap().values();
    rows.next().unwrap().as_str().unwrap()
}

#[test]
#[ignore = "builds and drives the Windows pseudo console harness"]
fn workflows_off_by_any_switch_take_the_command_away() {
    let fixture = switches_fixture("off");
    for case in fixture["cases"].as_array().unwrap() {
        let shell = Switched::new(case, &[]);
        let steps = vec![
            text("type", "/workflows"),
            wait_for("menu", "No commands match"),
            keys("submit", &["Enter"]),
            wait_for("answer", "Unknown command: /workflows"),
        ];
        let capture = shell.launch(steps, |_| {});
        for label in ["menu", "answer"] {
            let want = recorded_row(&case["expect"][label]);
            let rows = shown(&capture, label);
            let found = rows.iter().any(|row| row == want);
            assert!(found, "{} {label}: {rows:#?}", case["case"]);
        }
    }
    let shell = Switched::new(&Value::Null, &[]);
    let listed = recorded_row(&fixture["on"]["menu"]);
    let steps = vec![
        text("type", "/workflows"),
        wait_for("menu", "Browse running and completed workflows"),
        press("clear", "Escape"),
    ];
    let capture = shell.launch(steps, |_| {});
    let rows = shown(&capture, "menu");
    // The comparator's longer command names set its description column further right.
    let words = |row: &str| row.split_whitespace().collect::<Vec<_>>().join(" ");
    let found = rows.iter().any(|row| words(row) == words(listed));
    assert!(found, "{rows:#?}");
}

/// A run's row without what a run decides: its time and its tokens.
fn timeless(row: &str) -> String {
    let time = Regex::new(r"· \d+s").unwrap();
    let tokens = Regex::new(r"↓ \d+ tokens").unwrap();
    let row = time.replace(row, "· {t}");
    tokens.replace(&row, "↓ {n} tokens").into_owned()
}

#[test]
#[ignore = "builds and drives the Windows pseudo console harness"]
fn a_large_run_is_warned_about_in_its_row() {
    for case in switches_fixture("size")["cases"].as_array().unwrap() {
        let agents = case["agents"].as_u64().unwrap();
        // The recorded run that answered two requests at once answered the main conversation's
        // and one agent's.
        let at_once = case["firstRepliesAtOnce"].as_u64().unwrap().min(1);
        let calls: Vec<String> = (1..=agents)
            .map(|n| format!("() => agent('PROBE-{n}')"))
            .collect();
        let script = format!(
            "export const meta = {{ name: 'size-probe', description: 'Size probe' }};\n\
             await parallel([{}]);\nreturn 'done';",
            calls.join(", ")
        );
        let input = serde_json::json!({ "script": script }).to_string();
        let main = format!("@unless {AGENT}\n@match \"name\":\"Workflow\"\n");
        let launch = tool_use_script("msg_31", "toolu_31", "Workflow", &input);
        let mut queue = vec![
            (main.clone(), launch),
            (main.clone(), text_script("msg_31_after", "started")),
        ];
        for n in 1..=agents {
            let hold = match n <= at_once {
                true => "",
                false => "@hold {gates}\\gate\n",
            };
            queue.push((
                format!("@match {AGENT}\n@match PROBE-{n}\n{hold}"),
                text_script(&format!("msg_31_{n}"), "ok"),
            ));
        }
        let shell = Switched::new(case, &queue);
        let counted = format!("{at_once}/{agents}");
        let mut steps = submit("run", "Run the workflow.").to_vec();
        steps.extend([
            wait_for("counted", &counted),
            checkpoint(sleep("running", 1_500)),
            wait_for("completed", "Dynamic workflow \"Size probe\" completed"),
        ]);
        let gate = shell.gates.join("gate");
        let capture = shell.launch(steps, |label| {
            if label == "running" {
                fs::write(&gate, "").unwrap();
            }
        });
        let rows = shown(&capture, "running");
        let find = |start: &str| {
            let found = rows.iter().find(|row| row.starts_with(start));
            found.unwrap_or_else(|| panic!("{}: {rows:#?}", case["case"]))
        };
        let want = recorded_row(&case["expect"]["row"]);
        assert_eq!(
            timeless(find("  ◯ size-probe")),
            timeless(want),
            "{}",
            case["case"]
        );
        assert_eq!(
            find("  ⎿ \u{a0}Running in background"),
            recorded_row(&case["expect"]["launch"]),
            "{}",
            case["case"]
        );
    }
}

/// The orchestration texts of each turn of the request `body`, whose prompts are `turns`'.
fn added(body: &Value, turns: &[Value]) -> Vec<Value> {
    let mut found: Vec<(String, Vec<&str>)> = Vec::new();
    for message in body["messages"].as_array().unwrap() {
        let texts: Vec<&str> = match message["content"].as_str() {
            Some(text) => vec![text],
            None => (message["content"].as_array().unwrap().iter())
                .filter_map(|block| block["text"].as_str())
                .collect(),
        };
        for text in texts {
            let next = turns.get(found.len()).map(|turn| &turn["prompt"]);
            if message["role"] == "user" && next.is_some_and(|prompt| *prompt == text.trim()) {
                found.push((text.trim().to_owned(), Vec::new()));
                continue;
            }
            if message["role"] != "system" {
                continue;
            }
            for line in text.lines() {
                let tool = line.contains("Workflow tool");
                let kind = if line.starts_with("Ultracode is on") && tool {
                    "full"
                } else if line.contains("\"ultracode\"") && tool {
                    "keyword"
                } else {
                    continue;
                };
                found.last_mut().expect("a prompt before").1.push(kind);
            }
        }
    }
    found
        .into_iter()
        .map(|(prompt, added)| serde_json::json!({"prompt": prompt, "added": added}))
        .collect()
}

#[test]
#[ignore = "builds and drives the Windows pseudo console harness"]
fn the_keyword_and_the_setting_add_their_texts_to_typed_turns() {
    for case in switches_fixture("ultracode")["cases"].as_array().unwrap() {
        let turns = case["turns"].as_array().unwrap();
        let queue: Vec<(String, String)> = (1..=turns.len())
            .map(|n| {
                let main = "@match \"name\":\"Read\"\n".to_owned();
                let reply = text_script(&format!("msg_31_{n}"), &format!("reply {n}"));
                (main, reply)
            })
            .collect();
        let shell = Switched::new(case, &queue);
        let steps: Vec<Step> = turns
            .iter()
            .enumerate()
            .flat_map(|(n, turn)| {
                let n = n + 1;
                let [typed, sent] = submit(&n.to_string(), turn["prompt"].as_str().unwrap());
                let reply = wait_for(&format!("reply-{n}"), &format!("reply {n}"));
                [typed, sent, reply]
            })
            .collect();
        let capture = shell.launch(steps, |_| {});
        let last = format!("reply-{}", turns.len());
        assert!(capture.waited(&last), "{}", case["case"]);
        let body = shell.last_main_request();
        assert_eq!(added(&body, turns), *turns, "{}", case["case"]);
    }
}

/// What every agent of the replays runs at: the default level of their Model.
const EFFORT: &str = " · medium effort";

/// A recorded row as Ryuzi draws it (ADR 0098): the footer without `Enter to view` where the chosen
/// phase has no agent; an agent's row with its effort after its Model, unless it waits, cut before
/// its time where the pane is too narrow for that.
fn built(row: &str, no_agent: bool) -> String {
    let agent = Regex::new(r"^(  │.*│ [ ❯][●✔✘] .*? Opus 5\.5)( · .*?)?( {2,}\d+s │)$").unwrap();
    if let Some(cells) = agent.captures(row) {
        let told = cells.get(2).map_or("", |told| told.as_str());
        let told = format!("{}{EFFORT}{told}", &cells[1]);
        let time = cells[3].trim_start();
        let room = row.chars().count() - time.chars().count() - 1;
        let told = match told.chars().count() > room {
            true => told.chars().take(room - 1).chain(['…']).collect(),
            false => told,
        };
        return format!("{told}  {time}");
    }
    // One that was stopped tells no time.
    let blank = " ".repeat(EFFORT.chars().count());
    if let Some((agent, room)) = row.split_once(" · stopped  ") {
        if agent.contains("│  ◌ ") && room.starts_with(&blank) {
            return format!("{agent}{EFFORT} · stopped  {}", &room[blank.len()..]);
        }
    }
    let Some(hints) = row.strip_prefix("  ") else {
        return row.to_owned();
    };
    if !hints.ends_with("to close") && !hints.ends_with("to go back") {
        return row.to_owned();
    }
    let hints: Vec<&str> = hints
        .split(" · ")
        .filter(|hint| !(no_agent && *hint == "Enter to view"))
        .collect();
    format!("  {}", hints.join(" · "))
}

/// A panel's row without how long its run and its agents took.
fn untimed(row: &str) -> String {
    let status = Regex::new(r" +(\d+/\d+ agents? · )\d+s").unwrap();
    let listed = Regex::new(r"^(  [❯ ] [●✔✘◯] .*?   )\d+s( ·|$)").unwrap();
    let agent = Regex::new(r" *\b\d+s │$").unwrap();
    let row = status.replace(row, " ${1}{t}");
    let row = listed.replace(&row, "${1}{t}${2}");
    agent.replace(&row, " {t} │").into_owned()
}

impl Case {
    /// Compares the panel open after step `step`, from its upper rule down, or from the row above
    /// that tells of a waiting update, with the recorded screen `label`.
    fn assert_panel_after(&self, capture: &Capture, step: &str, label: &str) {
        let want = self.screen(label);
        let from = want.iter().position(|row| row.starts_with('▔'));
        let from = from.unwrap_or_else(|| panic!("no panel on the recorded screen {label}"));
        let waiting = |row: &str| row.ends_with("waiting while this panel is open");
        let from = from - usize::from(waiting(&want[from - 1]));
        let no_agent = want.iter().any(|row| row.contains("│ Not started yet "));
        let screen = capture.screen(step);
        let got: Vec<String> = (from..40).map(|n| untimed(&row(screen, n))).collect();
        let want: Vec<String> = want[from..]
            .iter()
            .map(|row| untimed(&built(row, no_agent)))
            .collect();
        assert_eq!(got, want, "{} {label}", self.recorded["case"]);
        assert!(!(0..from).any(|n| waiting(&row(screen, n))), "{label}");
        assert!(!screen["cursor"]["visible"].bool(), "{label}");
    }

    fn assert_panel(&self, capture: &Capture, label: &str) {
        self.assert_panel_after(capture, label, label);
    }
}

/// Presses `key` and takes the screen, under the step `label`, once `shows` is on it.
fn press_until(label: &str, key: &str, shows: &str) -> [Step; 2] {
    [acting(press(label, key)), wait_for(label, shows)]
}

/// Presses `key` and takes the screen, under the step `label`, once no panel stands on it.
fn press_closed(label: &str, key: &str) -> [Step; 2] {
    [acting(press(label, key)), wait_gone(label, "▔▔▔")]
}

impl Case {
    /// Presses `key` and takes the screen, under the step `label`, once the panel points where it
    /// does on the recorded screen `label`: a screen taken before the key was drawn is not the one
    /// to compare.
    fn press_to(&self, label: &str, key: &str) -> [Step; 2] {
        let rows = self.screen(label);
        let panel = rows.iter().skip_while(|row| !row.starts_with('▔'));
        let mut cells = panel.flat_map(|row| row.split('│'));
        let pointed = cells.find(|cell| cell.contains('❯'));
        let pointed = pointed.unwrap_or_else(|| panic!("no pointer on the screen {label}"));
        let pointed = pointed.split("  ").next().unwrap();
        press_until(label, key, &format!("│{pointed}"))
    }
}

/// That no panel stands on the screen after step `step`: the empty composer is back between its
/// rules, over its footer.
fn assert_closed(capture: &Capture, step: &str) {
    let screen = capture.screen(step);
    let rows: Vec<String> = (0..40).map(|n| settled(&row(screen, n))).collect();
    assert!(
        !rows.iter().any(|row| row.starts_with('▔')),
        "{step}: {rows:?}"
    );
    let rule = "─".repeat(120);
    let composer = [
        &rule,
        "❯\u{a0}",
        &rule,
        "  ⏸ manual mode on · ? for shortcuts",
    ];
    assert!(
        rows.windows(4).any(|rows| rows == composer),
        "{step}: {rows:?}"
    );
}

/// Types /workflows, sends it and waits for `shows`, the panel under the step `label`.
fn browse(label: &str, shows: &str) -> Vec<Step> {
    let mut steps = submit(&format!("open-{label}"), "/workflows").to_vec();
    // The panel's last row: with it the whole panel is drawn.
    steps.push(wait_for(&format!("footer-{label}"), "Esc to close"));
    steps.push(wait_for(label, shows));
    steps
}

/// ticket 32 AC1, wb-w-empty: without a run the panel says so, and only Esc closes it.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_without_a_run_opens_an_empty_panel_that_esc_closes() {
    let case = Case::new("wb-w-empty");
    let mut steps = browse("empty", "Esc to close");
    steps.extend([
        press("empty-down", "Down"),
        press("empty-enter", "Enter"),
        text("again-q", "q"),
        press("third-left", "Left"),
    ]);
    steps.extend(pressed("closed", "Escape", "? for shortcuts"));
    let capture = case.launch(steps, |_| {});
    for label in [
        "empty",
        "empty-down",
        "empty-enter",
        "again-q",
        "third-left",
    ] {
        case.assert_panel(&capture, label);
    }
    case.assert_text(&capture, "closed", "third-escape", 4..40);
    assert!(case.requests().is_empty());
}

/// ticket 32 AC2 and AC3, wb-w-three: a failed, a completed and a running run are listed newest
/// first; after the last one ended all three are completed, and Enter views one.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_lists_running_completed_and_failed_runs() {
    let case = Case::held("wb-w-three", &[(2, "WF32-CHILD hold.")]);
    let mut steps = Vec::new();
    for (n, prompt, shows) in [
        (1, "Run one.", "NOTIFIED-1-THIRTY-TWO"),
        (2, "Run two.", "NOTIFIED-2-THIRTY-TWO"),
        (3, "Run three.", "LAUNCHED-3-THIRTY-TWO"),
    ] {
        steps.extend(submit(&format!("run-{n}"), prompt));
        steps.push(wait_for(&format!("ran-{n}"), shows));
    }
    steps.extend(browse("running", "1 running"));
    steps.extend(pressed("running-down", "Down", "❯ ✔ second-run"));
    steps.extend(pressed("running-down-2", "Down", "❯ ✘ thrower"));
    steps.push(press("running-down-3", "Down"));
    steps.extend(pressed("running-up", "Up", "❯ ✔ second-run"));
    steps.extend(pressed("running-escape", "Escape", "◯ held-one"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-3-THIRTY-TWO"),
    ]);
    steps.extend(browse("done", "3 completed"));
    steps.extend(pressed("done-down", "Down", "❯ ✔ second-run"));
    steps.extend(pressed("done-enter", "Enter", "Esc to go back"));
    steps.extend(pressed("done-enter-escape", "Escape", "Esc to close"));
    steps.extend(pressed("done-escape", "Escape", "? for shortcuts"));
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(2);
        }
    });
    for label in [
        "running",
        "running-down",
        "running-down-2",
        "running-down-3",
        "running-up",
        "done",
        "done-down",
        "done-enter",
        "done-enter-escape",
    ] {
        case.assert_panel(&capture, label);
    }
    case.assert_text(&capture, "running-escape", "running-escape", 4..40);
    // The rows of the runs that ended still stand under the composer, unlike in the recording,
    // where the last run took longer than they stay.
    assert_closed(&capture, "done-escape");
}

/// ticket 32 AC2 and AC3, wb-w-live: the Session's only run opens at once, running, and the open
/// panel follows it to its end, which waits for the panel to close before the Model is told.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_opens_the_only_run_and_follows_it_to_its_end() {
    let case = Case::held("wb-w-live", &[(1, "WF32-CHILD hold.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("running", "0/1 agent"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        checkpoint(wait_for("live", "· done")),
        press("escape", "Escape"),
        wait_for("live-escape", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    let mut told = 0;
    let capture = case.launch(steps, |label| match label {
        "release" => case.open_gate(1),
        "live" => told = case.main_requests().len(),
        _ => {}
    });
    case.assert_panel(&capture, "running");
    case.assert_panel(&capture, "live");
    assert_eq!(told, 2, "no Turn starts under the panel");
    case.assert_text(&capture, "live-escape", "live-escape", 4..40);
    assert_eq!(case.main_requests().len(), 3);
}

/// wb-d-phases: the view of a run with phases; Up and Down choose a phase and Left closes it.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_runs_view_shows_each_phases_agents() {
    let case = Case::held("wb-d-phases", &[(2, "WF32-CHILD b.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("running", "1/2 agents"));
    steps.extend(pressed("down", "Down", "❯ 2 Check"));
    steps.extend(pressed("down-2", "Down", "❯ 3 Later"));
    steps.push(press("down-3", "Down"));
    steps.extend(pressed("up", "Up", "❯ 2 Check"));
    steps.extend(pressed("left", "Left", "? for shortcuts"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    steps.extend(browse("done", "Esc to close"));
    steps.extend(pressed("done-down", "Down", "❯ ✔ Check"));
    steps.extend(pressed("done-down-2", "Down", "❯ 3 Later"));
    steps.push(press("done-escape", "Escape"));
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(2);
        }
    });
    for label in [
        "running",
        "down",
        "down-2",
        "down-3",
        "up",
        "done",
        "done-down",
        "done-down-2",
    ] {
        case.assert_panel(&capture, label);
    }
    case.assert_text(&capture, "left", "left", 4..40);
}

/// ticket 32 AC3: a run that failed, one without agents, a failed agent, agents outside a phase,
/// long names and more agents than the view holds.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_runs_view_shows_failures_and_long_contents() {
    for (name, second) in [
        ("wb-g-late-throw", None),
        ("wb-d-throw", None),
        ("wb-g-agentfail", None),
        ("wb-d-loose", None),
        ("wb-g-mixed", Some("❯ ✔ Phase 0")),
        ("wb-g-labels", Some("❯ ✔ Extra")),
        ("wb-d-many", None),
    ] {
        let case = Case::new(name);
        let mut steps = submit("run", "Run one.").to_vec();
        steps.push(wait_for("ran", "NOTIFIED-1-THIRTY-TWO"));
        steps.extend(browse("done", "Esc to close"));
        if let Some(second) = second {
            steps.extend(pressed("down", "Down", second));
        }
        steps.push(press("close", "Escape"));
        let capture = case.launch(steps, |_| {});
        case.assert_panel(&capture, "done");
        if second.is_some() {
            case.assert_panel(&capture, "down");
        }
    }
}

/// wb-l-order and wb-g-longlist: the list is newest first, a run viewed from it goes back to it
/// with Esc or Left, /clear keeps only the run that goes on, and a long name is cut.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_list_views_a_run_and_goes_back() {
    let case = Case::held("wb-l-order", &[(1, "WF32-CHILD hold.")]);
    // The marked run of the list, and the name over the view of a run.
    let (second, first) = ("❯ ✔ second-run", "❯ ● slow-one");
    let (second_view, first_view) = ("\n  second-run\n", "\n  slow-one\n");
    let composer = "manual mode on";
    let mut steps = submit("run-1", "Run one.").to_vec();
    steps.push(wait_for("ran-1", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(submit("run-2", "Run two."));
    steps.push(wait_for("ran-2", "NOTIFIED-2-THIRTY-TWO"));
    steps.extend(browse("list", "1 running"));
    // Up on the first run and Left in the list change nothing.
    steps.push(press("up", "Up"));
    steps.extend(pressed("enter", "Enter", second_view));
    steps.extend(pressed("left", "Left", second));
    steps.extend(pressed("down", "Down", first));
    steps.extend(pressed("enter-2", "Enter", first_view));
    steps.extend(pressed("back", "Escape", first));
    steps.push(press("left-list", "Left"));
    steps.extend(pressed("escape", "Escape", composer));
    steps.extend(browse("reopened", "1 running"));
    steps.extend(pressed("escape-2", "Escape", composer));
    steps.extend(submit("clear", "/clear"));
    steps.extend([
        checkpoint(wait_gone("release", "NOTIFIED-2-THIRTY-TWO")),
        wait_for("ended", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    steps.extend(browse("after-clear", "Esc to close"));
    steps.extend(pressed("escape-3", "Escape", composer));
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(1);
        }
    });
    for label in [
        "list",
        "up",
        "enter",
        "left",
        "down",
        "enter-2",
        "back",
        "left-list",
        "reopened",
    ] {
        case.assert_panel(&capture, label);
    }
    case.assert_text(&capture, "escape", "escape", 4..40);
    case.assert_panel(&capture, "after-clear");

    let case = Case::new("wb-g-longlist");
    let mut steps = submit("run-1", "Run one.").to_vec();
    steps.push(wait_for("ran-1", "NOTIFIED-1-THIRTY-TWO"));
    steps.extend(submit("run-2", "Run two."));
    steps.push(wait_for("ran-2", "NOTIFIED-2-THIRTY-TWO"));
    steps.extend(browse("list", "2 completed"));
    steps.extend(pressed("escape", "Escape", composer));
    let capture = case.launch(steps, |_| {});
    case.assert_panel(&capture, "list");
}

/// ticket 32 AC4, wb-w-turn and wb-w-turn-empty: while a Turn runs the panel opens at once, and
/// closing it leaves a notice, whether that Turn goes on or ended under the panel. Leaving the
/// shell asks about the run, which still waits (exit-dialog-kinds-120x40.json, workflow).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn workflows_opens_at_once_while_a_turn_runs() {
    let case = Case::gated("wb-w-turn", &[(1, "WF32-CHILD hold.")], Some(1));
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "0/1"));
    steps.extend(browse("opened", "0/1 agent"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("answered", "✻ Waiting for 1 dynamic workflow to finish"),
        acting(press("opened-escape", "Escape")),
        wait_for("opened-escape", "Dynamic workflows dialog dismissed"),
        keys_apart("leave", &["Ctrl+C", "Ctrl+C"], 100),
        wait_for(
            "question",
            "
  workflow · ",
        ),
    ]);
    let mut asked = 0;
    let capture = case.launch(steps, |label| {
        if label == "release" {
            asked = case.main_requests().len();
            case.open_gate(0);
        }
    });
    assert_eq!(asked, 2, "the Turn waits for its reply");
    case.assert_panel(&capture, "opened");
    case.assert_panel_after(&capture, "answered", "opened");
    case.assert_text(&capture, "opened-escape", "opened-escape", 4..40);

    let case = Case::gated("wb-w-turn-empty", &[], Some(0));
    let mut steps = submit("run", "Say it.").to_vec();
    steps.push(wait_for("working", "esc to interrupt"));
    steps.extend(browse("opened", "No dynamic workflows yet"));
    steps.extend([
        acting(press("opened-escape", "Escape")),
        wait_for("opened-escape", "Dynamic workflows dialog dismissed"),
        checkpoint(sleep("release", 100)),
        wait_for("answered", "✻ Worked for"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(0);
        }
    });
    case.assert_panel(&capture, "opened");
    let screen = capture.screen("opened-escape");
    let rows: Vec<String> = (0..40).map(|n| row(screen, n)).collect();
    assert!(rows.contains(&case.screen("opened-escape")[35]), "{rows:?}");
    assert!(!rows.iter().any(|row| row.contains("SLOW-THIRTY-TWO")));
    case.assert_text(&capture, "answered", "opened-escape", 4..40);
}

/// While a Turn runs, the end of a run waits for it and not for the panel, which says nothing of it
/// (chunk-7efwbsvy.js, `jF` shown while the queue is held and no Turn runs); once the Turn ended
/// the panel holds it, as in wb-w-live, and Esc lets it start its Turn.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn an_end_waits_for_the_turn_and_then_for_the_open_panel() {
    let case = Case::gated("wb-w-live", &[(1, "WF32-CHILD hold.")], Some(1));
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "0/1"));
    steps.extend(browse("opened", "0/1 agent"));
    steps.extend([
        checkpoint(sleep("end", 100)),
        checkpoint(wait_for("ended", "· done")),
        wait_for("waiting", "waiting while this panel is open"),
        press("escape", "Escape"),
        wait_for("told", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    let mut asked = 0;
    let capture = case.launch(steps, |label| match label {
        "end" => case.open_gate(1),
        "ended" => {
            asked = case.main_requests().len();
            case.open_gate(0);
        }
        _ => {}
    });
    assert_eq!(asked, 2, "the Turn waits for its reply");
    let screen = capture.screen("ended");
    let rows: Vec<String> = (0..40).map(|n| row(screen, n)).collect();
    assert!(
        !rows.iter().any(|row| row.contains("waiting while")),
        "{rows:?}"
    );
    case.assert_panel_after(&capture, "waiting", "live");
    assert_eq!(case.main_requests().len(), 3);
}

/// wb-g-tools: the view of a run whose agent used a tool. While the agent waits for its second
/// reply, its row tells the tokens of the first (chunk-s7w16ns0.js `ua`).
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_running_agents_row_tells_its_tokens_so_far() {
    let case = Case::held("wb-g-tools", &[(2, "WF32-CHILD read.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("running", "13 tokens"));
    steps.extend([
        press("close", "Escape"),
        checkpoint(sleep("end", 100)),
        wait_for("told", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    steps.extend(browse("done", "Esc to close"));
    steps.push(press("done-close", "Escape"));
    let capture = case.launch(steps, |label| {
        if label == "end" {
            case.open_gate(2);
        }
    });
    let screen = capture.screen("running");
    let rows: Vec<String> = (0..40).map(|n| untimed(&row(screen, n))).collect();
    let agent =
        |row: &String| row.contains("● reader       Opus 5.5 · medium effort · 13 tokens {t} │");
    assert!(rows.iter().any(agent), "{rows:?}");
    case.assert_panel(&capture, "done");
}

/// wb-d-phases, again to right-left, wb-w-detail and wb-d-many: Right or Enter moves to the agents
/// of the chosen phase, and Esc or Left back to the phases; a run's view closes only from there.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_runs_agents_are_chosen_with_the_recorded_keys() {
    let case = Case::held("wb-d-phases", &[(2, "WF32-CHILD b.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("again", "1/2 agents"));
    steps.extend(case.press_to("right", "Right"));
    steps.extend(case.press_to("right-left", "Left"));
    steps.extend(press_closed("escape", "Escape"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(2);
        }
    });
    for label in ["again", "right", "right-left"] {
        case.assert_panel(&capture, label);
    }
    assert_closed(&capture, "escape");

    let case = Case::held("wb-w-detail", &[(1, "WF32-CHILD hold.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("running", "0/1 agent"));
    steps.extend(case.press_to("enter", "Enter"));
    steps.extend(case.press_to("enter-escape", "Escape"));
    steps.extend(press_closed("escape", "Escape"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(1);
        }
    });
    for label in ["running", "enter", "enter-escape"] {
        case.assert_panel(&capture, label);
    }
    case.assert_text(&capture, "escape", "escape", 4..40);

    let case = Case::new("wb-d-many");
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("ran", "NOTIFIED-1-THIRTY-TWO"));
    steps.extend(browse("done", "Esc to close"));
    steps.extend(case.press_to("enter", "Enter"));
    steps.extend(case.press_to("back", "Escape"));
    steps.extend(press_closed("close", "Escape"));
    let capture = case.launch(steps, |_| {});
    for label in ["done", "enter", "back"] {
        case.assert_panel(&capture, label);
    }
}

/// The panel's rows after step `step`, from its upper rule down, without trailing blanks and with
/// how long an agent ran as `{t}`.
fn panel_rows(capture: &Capture, step: &str) -> Vec<String> {
    let time = Regex::new(r" · \d+s( · |$)").unwrap();
    let rows = shown(capture, step).into_iter();
    rows.skip_while(|row| !row.starts_with('▔'))
        .map(|row| time.replace(&row, " · {t}${1}").into_owned())
        .collect()
}

/// The effort level the last request of a workflow agent carried.
fn carried(case: &Case) -> String {
    let requests = case.agent_requests();
    let effort = &requests.last().expect("an agent's request")["output_config"]["effort"];
    effort.as_str().expect("an effort").to_owned()
}

/// ADR 0098: Enter on an agent of a running run opens its view, which says what it is and runs on,
/// shows its task and its conversation so far, and follows it to its end; Esc goes back one level
/// at a time.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn an_agent_of_a_running_workflow_opens_and_is_followed_to_its_end() {
    let case = Case::held("wb-g-tools", &[(2, "WF32-CHILD read.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(browse("running", "13 tokens"));
    steps.extend([
        press("agents", "Enter"),
        press("opened", "Enter"),
        checkpoint(sleep("release", 100)),
        wait_for("followed", "READ-DONE"),
        press("expanded", "Ctrl+O"),
        press("back-to-agents", "Escape"),
        press("back-to-phases", "Escape"),
        press("closed", "Escape"),
        wait_for("told", "NOTIFIED-1-THIRTY-TWO"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(2);
        }
    });
    assert_eq!(carried(&case), "medium");
    let opened = panel_rows(&capture, "opened");
    assert_eq!(
        opened[..7],
        [
            "▔".repeat(120).as_str(),
            "  reader",
            "  running · workflow-subagent · Opus 5.5 · medium effort · {t} · 13 tokens",
            "",
            "❯ WF32-CHILD read.",
            "",
            "  Searched for 1 pattern",
        ],
        "{opened:#?}"
    );
    assert!(!opened.iter().any(|row| row.contains("READ-DONE")));
    assert_eq!(
        opened.last().unwrap(),
        "  ctrl+o to expand · Esc to go back"
    );
    let followed = panel_rows(&capture, "followed");
    let state = "  done · workflow-subagent · Opus 5.5 · medium effort · {t} · 13 tokens";
    assert_eq!(followed[2], state, "{followed:#?}");
    assert_eq!(followed[8], "● READ-DONE", "{followed:#?}");
    assert_eq!(followed.len(), opened.len(), "the view keeps its height");
    let expanded = panel_rows(&capture, "expanded");
    let hint = "  ctrl+o to collapse · Esc to go back";
    assert_eq!(expanded.last().unwrap(), hint);

    let agents = panel_rows(&capture, "back-to-agents");
    assert!(agents.iter().any(|row| row.contains("│ ❯✔ reader ")));
    let phases = panel_rows(&capture, "back-to-phases");
    assert!(phases.iter().any(|row| row.contains("│ ❯ ✔ Agents ")));
    assert!(phases.iter().any(|row| row.contains("│  ✔ reader ")));
    assert_closed(&capture, "closed");
}

/// ADR 0098: an agent of a run that a snapshot tells of opens in a Session taken up again, with
/// what it ran on, its task and its conversation, and so does one that failed, with why.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn an_agent_of_a_finished_run_opens_in_a_session_taken_up_again() {
    for (name, label, state, conversation) in [
        (
            "wb-r-continue",
            "asker",
            "  done · workflow-subagent · Opus 5.5 · medium effort · {t} · 13 tokens",
            ["❯ WF32-CHILD answer.", "", "● SECOND-ANSWER"],
        ),
        (
            "wb-g-agentfail",
            "bad-agent",
            "  failed · workflow-subagent · Opus 5.5 · medium effort · {t} · 0 tokens",
            [
                "❯ WF32-CHILD bad.",
                "",
                "● API Error: 400 mock-provider: invalid request",
            ],
        ),
    ] {
        let mut case = Case::new(name);
        let mut steps = submit("run", "Run one.").to_vec();
        steps.push(wait_for("done", "NOTIFIED-1-THIRTY-TWO"));
        case.launch(steps, |_| {});

        let argv = case.recorded["argv"].as_array_mut().unwrap();
        argv.push("--continue".into());
        let mut steps = browse("resumed", "Esc to close");
        steps.extend([
            press("agents", "Enter"),
            press("opened", "Enter"),
            press("back-to-agents", "Left"),
            press("back-to-phases", "Left"),
            press("closed", "Left"),
        ]);
        let capture = case.launch(steps, |_| {});
        let opened = panel_rows(&capture, "opened");
        assert_eq!(opened[1], format!("  {label}"), "{opened:#?}");
        assert_eq!(opened[2], state, "{opened:#?}");
        assert_eq!(opened[4..7], conversation, "{opened:#?}");
        let phases = panel_rows(&capture, "back-to-phases");
        assert!(phases.iter().any(|row| row.contains("│ ❯ ")), "{phases:#?}");
        assert_closed(&capture, "closed");
    }
}

/// ADR 0098: an agent of a resumed run whose call was given the result the run saved opens the
/// conversation that result came from, at the effort the metadata of its agent tells (ADR 0097):
/// the run's own row tells none, as no request went out for it.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_cached_agent_of_a_resumed_run_tells_the_effort_it_ran_at() {
    let mut first = recorded("wb-r-continue");
    let script = first["queue"][0]["input"]["script"].as_str().unwrap();
    let script = script.replace("label: 'asker'", "label: 'asker', effort: 'low'");
    first["queue"][0]["input"]["script"] = script.into();
    let mut next = first.clone();
    let case = Case::of(first, &[], None);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("done", "NOTIFIED-1-THIRTY-TWO"));
    case.launch(steps, |_| {});
    assert_eq!(carried(&case), "low");

    let files = tree(&case.probe.profile.join("projects"));
    let snapshot = files.iter().find_map(|file| {
        let (_, name) = file.rsplit_once("/workflows/")?;
        name.strip_suffix(".json").filter(|run| !run.contains('/'))
    });
    let run = snapshot.unwrap_or_else(|| panic!("no snapshot: {files:#?}"));
    next["argv"]
        .as_array_mut()
        .unwrap()
        .push("--continue".into());
    next["queue"][0]["id"] = "toolu_wf32_2".into();
    next["queue"][0]["input"]["resumeFromRunId"] = run.into();
    next["queue"][1]["text"] = "LAUNCHED-2-THIRTY-TWO".into();
    next["queue"][2]["text"] = "NOTIFIED-2-THIRTY-TWO".into();
    next["agentQueue"] = Value::Array(Vec::new());
    let case = case.again(next);
    let mut steps = submit("again", "Run it again.").to_vec();
    steps.push(wait_for("done", "NOTIFIED-2-THIRTY-TWO"));
    steps.extend(browse("resumed", "Esc to close"));
    steps.extend([press("agents", "Enter"), press("opened", "Enter")]);
    steps.extend(["agent", "agents", "run"].map(|from| press(&format!("leave-{from}"), "Escape")));
    let capture = case.launch(steps, |_| {});
    assert!(case.agent_requests().is_empty(), "no agent runs again");
    let rows = panel_rows(&capture, "resumed");
    let row = rows.iter().find(|row| row.contains(" asker "));
    assert!(
        !row.expect("the agent's row").contains("effort"),
        "{rows:#?}"
    );
    let opened = panel_rows(&capture, "opened");
    assert_eq!(
        opened[2], "  done · cached · workflow-subagent · Opus 5.5 · low effort",
        "{opened:#?}"
    );
    let conversation = ["❯ WF32-CHILD answer.", "", "● SECOND-ANSWER"];
    assert_eq!(opened[4..7], conversation, "{opened:#?}");
    assert_closed(&capture, "leave-run");
}

/// The files of the Session's project folder whose names end in `end`, parsed.
fn records(case: &Case, end: &str) -> Vec<Value> {
    let projects = case.probe.profile.join("projects");
    let files = tree(&projects).into_iter();
    files
        .filter(|file| file.contains("/workflows/") && file.ends_with(end))
        .map(|file| serde_json::from_slice(&fs::read(projects.join(file)).unwrap()).unwrap())
        .collect()
}

/// ADR 0096 and 0098: an agent keeps the level it started at when /effort changes the Session's
/// while it runs. Its next request carries it, and its row, its view, the run's snapshot and its
/// metadata tell it, while the Session's own next request has the new one.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn an_agent_keeps_the_effort_it_started_at() {
    let case = Case::held("wb-g-tools", &[(1, "WF32-CHILD read.")]);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("launched", "LAUNCHED-1-THIRTY-TWO"));
    steps.extend(submit("effort", "/effort high"));
    steps.push(wait_for("changed", "Set effort level to high"));
    steps.extend(browse("running", "0/1 agent"));
    steps.extend([
        checkpoint(sleep("release", 100)),
        wait_for("done", "1/1 agent"),
    ]);
    steps.extend(press_until("agents", "Enter", "❯✔ reader"));
    steps.extend(press_until("opened", "Enter", "ctrl+o to expand"));
    steps.extend(press_until("back-to-agents", "Escape", "❯✔ reader"));
    steps.extend(press_until("back-to-phases", "Escape", "❯ ✔ Agents"));
    steps.extend(press_closed("closed", "Escape"));
    steps.push(wait_for("told", "NOTIFIED-1-THIRTY-TWO"));
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(1);
        }
    });
    let effort = |body: &Value| body["output_config"]["effort"].as_str().unwrap().to_owned();
    let agent: Vec<String> = case.agent_requests().iter().map(effort).collect();
    assert_eq!(agent, ["medium", "medium"]);
    let main = case.main_requests();
    assert_eq!(effort(&main[0]), "medium");
    assert_eq!(effort(main.last().unwrap()), "high");
    for step in ["running", "done"] {
        let rows = panel_rows(&capture, step);
        let told = |row: &String| row.contains(" reader       Opus 5.5 · medium effort ");
        assert!(rows.iter().any(told), "{step}: {rows:#?}");
    }
    let opened = panel_rows(&capture, "opened");
    let state = "  done · workflow-subagent · Opus 5.5 · medium effort · ";
    assert!(opened[2].starts_with(state), "{opened:#?}");
    let snapshot = records(&case, ".json");
    let snapshot = snapshot.iter().find(|file| file.get("runId").is_some());
    let entry = &snapshot.expect("the snapshot")["workflowProgress"][0];
    assert_eq!(entry["effort"], "medium", "{entry}");
    let metadata = records(&case, ".meta.json");
    assert_eq!(metadata.len(), 1);
    assert_eq!(metadata[0]["effort"], "medium", "{}", metadata[0]);
}

/// ADR 0098: an agent that wrote and edited a file and answered by a schema shows all three in its
/// view, and the view keeps to the terminal's size as that changes, in both renderers.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn an_agent_that_wrote_and_answered_by_a_schema_shows_both() {
    let mut writer = recorded("wb-g-tools");
    writer["localSettings"]["permissions"]["allow"] =
        serde_json::json!(["Workflow", "Write", "Edit"]);
    writer["queue"][0]["input"]["script"] =
        "export const meta = { name: 'written', description: 'Its agent writes a file' };\n\
         const schema = { type: 'object', properties: { verdict: { type: 'string' } }, \
         required: ['verdict'] };\n\
         return await agent('WF32-CHILD write.', { label: 'writer', schema });\n"
            .into();
    writer["agentQueue"] = serde_json::json!([
        {"tool": "Write", "id": "toolu_w", "input":
            {"file_path": "{ws}\\note.txt", "content": "ONE\nTWO\n"}},
        {"tool": "Edit", "id": "toolu_e", "input":
            {"file_path": "{ws}\\note.txt", "old_string": "TWO", "new_string": "2\nTHREE"}},
        {"tool": "StructuredOutput", "id": "toolu_s", "input": {"verdict": "FINE-VERDICT"}},
    ]);
    for renderer in ["fullscreen", "default"] {
        let case = Case::of(writer.clone(), &[], None);
        let settings = serde_json::json!({"theme": "auto", "tui": renderer});
        case.probe.write_settings(&settings.to_string());
        let mut steps = submit("run", "Run one.").to_vec();
        steps.push(wait_for("done", "NOTIFIED-1-THIRTY-TWO"));
        steps.extend(browse("browsed", "Esc to close"));
        steps.extend(press_until("agents", "Enter", "❯✔ writer"));
        steps.extend(press_until("opened", "Enter", "ctrl+o to expand"));
        steps.extend(press_until("expanded", "Ctrl+O", "ctrl+o to collapse"));
        steps.extend(press_until("folded", "Ctrl+O", "ctrl+o to expand"));
        steps.extend([resize("middle", 60, 16), resize("small", 48, 14)]);
        steps.extend(press_until("small-top", "Home", "❯ WF32-CHILD write."));
        steps.extend(press_until("small-agents", "Escape", "❯✔ writer"));
        steps.push(resize("large", 120, 40));
        steps.extend(press_until("back-to-phases", "Escape", "❯ ✔ Agents"));
        steps.extend(press_closed("closed", "Escape"));
        let capture = case.launch(steps, |_| {});
        assert_eq!(
            fs::read_to_string(case.ws.join("note.txt")).unwrap(),
            "ONE\n2\nTHREE\n"
        );
        let opened = panel_rows(&capture, "opened");
        let conversation = [
            "❯ WF32-CHILD write.",
            "",
            "● Write(note.txt)",
            "  ⎿ \u{a0}Wrote 2 lines to note.txt",
            "      1 ONE",
            "      2 TWO",
            "",
            "● Update(note.txt)",
            "  ⎿ \u{a0}Added 2 lines, removed 1 line",
            "     -TWO",
            "     +2",
            "     +THREE",
            "",
            "● {",
            "    \"verdict\": \"FINE-VERDICT\"",
            "  }",
        ];
        assert_eq!(opened[4..20], conversation, "{renderer}: {opened:#?}");
        let expanded = panel_rows(&capture, "expanded");
        assert!(expanded[6].starts_with("● Write("), "{expanded:#?}");
        assert!(expanded[6].ends_with("note.txt)"), "{expanded:#?}");
        assert_eq!(panel_rows(&capture, "folded")[4..], opened[4..]);
        for (step, columns, height, hint) in [
            ("middle", 60, 16, "Esc to go back"),
            ("small", 48, 14, "Esc to go back"),
            ("small-top", 48, 14, "Esc to go back"),
            (
                "small-agents",
                48,
                14,
                "  f to filter · s to save · Esc to go back",
            ),
        ] {
            let screen = capture.screen(step);
            let rows: Vec<String> = (0..height).map(|n| row(screen, n)).collect();
            assert!(
                rows.iter().all(|row| row.chars().count() <= columns),
                "{renderer}, {step}: {rows:#?}"
            );
            // Nothing is left under the panel, whose hint is its last row.
            let last = rows.iter().rfind(|row| !row.is_empty()).unwrap();
            assert!(last.ends_with(hint), "{renderer}, {step}: {rows:#?}");
        }
        assert_closed(&capture, "closed");
    }
}

/// ADR 0098: a conversation longer than the view opens at its end and scrolls, by the keys the
/// hint names and by the wheel, and the view keeps to the terminal's size when that changes.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_long_conversation_scrolls_and_a_resize_lays_it_out_again() {
    let mut long = recorded("wb-r-continue");
    let lines: Vec<String> = (1..=80).map(|n| format!("- LINE-{n}")).collect();
    long["agentQueue"][0]["text"] = lines.join("\n").into();
    let case = Case::of(long, &[], None);
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("done", "NOTIFIED-1-THIRTY-TWO"));
    steps.extend(browse("browsed", "Esc to close"));
    steps.extend([
        press("agents", "Enter"),
        press("opened", "Enter"),
        press("up", "Up"),
        raw("wheel", "\x1b[<64;12;8M"),
        press("page", "PageUp"),
        press("top", "Home"),
        resize("small", 48, 14),
        press("small-end", "End"),
        resize("large", 120, 40),
        press("back-to-agents", "Escape"),
        press("back-to-phases", "Escape"),
        press("closed", "Escape"),
    ]);
    let capture = case.launch(steps, |_| {});
    let hint = "  ↑/↓ to scroll · PgUp/PgDn · Home/End · ctrl+o to expand · Esc to go back";
    // The lines of the reply a screen shows: the first and the last.
    let lines = |step: &str| {
        let number = Regex::new(r"LINE-(\d+)$").unwrap();
        let rows = panel_rows(&capture, step);
        let shown: Vec<u32> = (rows.iter())
            .filter_map(|row| number.captures(row)?[1].parse().ok())
            .collect();
        (rows, shown.first().copied(), shown.last().copied())
    };
    let (rows, first, last) = lines("opened");
    assert_eq!(last, Some(80), "it opens at its end: {rows:#?}");
    assert_eq!(rows.last().unwrap(), hint);
    let height = 80 - first.unwrap() + 1;
    let (rows, first, last) = lines("up");
    assert_eq!((first, last), (Some(80 - height), Some(79)), "{rows:#?}");
    let (rows, _, last) = lines("wheel");
    assert_eq!(last, Some(76), "{rows:#?}");
    let (rows, first, _) = lines("page");
    assert_eq!(first, Some(77 - 2 * height), "{rows:#?}");
    let (rows, first, _) = lines("top");
    assert_eq!(rows[4], "❯ WF32-CHILD answer.", "{rows:#?}");
    assert_eq!(first, Some(1));

    let small = |step: &str| {
        let screen = capture.screen(step);
        let rows: Vec<String> = (0..14)
            .map(|n| row(screen, n).trim_end().to_owned())
            .collect();
        assert!(
            rows.iter().all(|row| row.chars().count() <= 48),
            "{rows:#?}"
        );
        rows
    };
    let rows = small("small");
    let details = rows.iter().position(|row| row == "  asker").unwrap();
    assert_eq!(rows[details + 1], "  done · workflow-subagent · Opus 5.5");
    assert!(
        rows[details + 2].starts_with("  medium effort · "),
        "{rows:#?}"
    );
    assert!(
        rows.contains(&"❯ WF32-CHILD answer.".to_owned()),
        "{rows:#?}"
    );
    assert!(rows[13].ends_with("Esc to go back"), "{rows:#?}");
    let rows = small("small-end");
    assert!(rows.iter().any(|row| row.ends_with("LINE-80")), "{rows:#?}");
    let (rows, _, last) = lines("large");
    assert_eq!(last, Some(80), "it still follows the end: {rows:#?}");
    assert_eq!(rows.last().unwrap(), hint);
    assert_closed(&capture, "closed");
}

/// wb-r-continue: a Session taken up again lists the runs an earlier process kept.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_reopened_session_lists_its_earlier_runs() {
    let mut case = Case::new("wb-r-continue");
    let mut steps = submit("run", "Run one.").to_vec();
    steps.push(wait_for("done", "NOTIFIED-1-THIRTY-TWO"));
    case.launch(steps, |_| {});

    case.recorded["argv"]
        .as_array_mut()
        .unwrap()
        .push("--continue".into());
    let mut steps = browse("resumed", "Esc to close");
    steps.extend(pressed("resumed-escape", "Escape", "? for shortcuts"));
    let capture = case.launch(steps, |_| {});
    case.assert_panel(&capture, "resumed");
    case.assert_text(&capture, "resumed-escape", "resumed-escape", 4..40);
}

// The panel's stop, pause and save of a run (F12 R71; ticket 88), replaying
// workflow-panel-actions-120x40.json.

/// The text of the screen after step `step` from the last `/workflows` command down to the row
/// `until` begins, without its spaces: a path in it breaks the rows where its length has it.
fn said(rows: &[String], until: &str) -> String {
    let from = rows.iter().rposition(|row| row.starts_with("❯ /workflows"));
    let from = from.unwrap_or_else(|| panic!("no command: {rows:#?}"));
    let rows = rows[from..]
        .iter()
        .take_while(|row| !row.starts_with(until));
    rows.flat_map(|row| row.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The script and the run that the last request's `Workflow({…})` call resumes.
fn resumes(body: &Value) -> (String, String) {
    let call = Regex::new(r"scriptPath: '([^']+)', resumeFromRunId: '([^']+)'\}\)").unwrap();
    let told = last_texts(body);
    let found = call.captures(&told).unwrap_or_else(|| panic!("{told}"));
    (found[1].to_owned(), found[2].to_owned())
}

/// wa-view-stop: x in a run's view stops the run and its agent as x on its row does, once, and p
/// does nothing on the stopped run.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn x_in_a_runs_view_stops_it_and_the_next_prompt_says_so() {
    let case = Case::held("wa-view-stop", &[(1, "WF88-CHILD hold.")]);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ran-1", "✻ Waiting for 1 dynamic workflow"));
    steps.extend(browse("view", "0/1 agent"));
    steps.extend(pressed("view-x", "x", "to navigate · s to save").map(checkpoint));
    steps.extend([press("view-x-again", "x"), press("view-p", "p")]);
    steps.extend(pressed("view-escape", "Escape", "◯ held-one"));
    steps.extend(submit("go", "Go on."));
    steps.extend([
        wait_for("answered", "REPLIED-2-EIGHTY-EIGHT"),
        sleep("went", 1_000),
    ]);
    // An agent the stop left running would answer now, and its run's end would start a Turn.
    let capture = case.launch(steps, |label| {
        if label == "view-x" {
            case.open_gate(1);
        }
    });
    for label in ["view", "view-x", "view-x-again", "view-p"] {
        case.assert_panel(&capture, label);
    }
    for label in ["view-escape", "went"] {
        case.assert_screen(&capture, label);
    }
    let requests = case.main_requests();
    assert_eq!((requests.len(), case.agent_requests().len()), (3, 1));
    let told = last_texts(&requests[2]);
    for fact in [
        "<status>killed</status>",
        "<summary>Task \"One held agent\" was stopped by the user</summary>",
        "The user stopped",
    ] {
        assert!(told.contains(fact), "{fact}: {told}");
    }
}

/// wa-list-stop: in the list x stops the chosen run where it runs, and x and p do nothing on one
/// that ended, nor p on one that runs.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn x_in_the_list_stops_the_chosen_run() {
    let case = Case::held("wa-list-stop", &[(2, "WF88-CHILD hold.")]);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ran-1", "NOTIFIED-1-EIGHTY-EIGHT"));
    steps.extend(submit("run-2", "Run 2."));
    steps.push(wait_for("ran-2", "LAUNCHED-2-EIGHTY-EIGHT"));
    steps.extend(browse("list", "1 running"));
    let presses = [
        ("list-p", "p", None),
        ("list-down", "Down", Some("❯ ✔ quick-one")),
        ("list-ended-x", "x", None),
        ("list-ended-p", "p", None),
        ("list-up", "Up", Some("❯ ● held-one")),
        ("list-x", "x", Some("❯ ✘ held-one")),
        ("list-x-again", "x", None),
    ];
    for (label, key, shows) in presses {
        match shows {
            Some(shows) => steps.extend(pressed(label, key, shows)),
            None => steps.push(press(label, key)),
        }
    }
    steps.push(press("list-escape", "Escape"));
    steps.extend(submit("go", "Go on."));
    steps.extend([
        wait_for("answered", "REPLIED-3-EIGHTY-EIGHT"),
        sleep("went", 1_000),
    ]);
    let capture = case.launch(steps, |_| {});
    case.assert_panel(&capture, "list");
    for (label, ..) in presses {
        case.assert_panel(&capture, label);
    }
    // The recording took longer than the 30 s after which the first run's row leaves.
    let second = |rows: &[String]| -> Vec<String> {
        let rows = rows.iter().skip_while(|row| *row != "❯ Run 2.");
        let rows = rows.take_while(|row| !row.starts_with('─'));
        rows.map(|row| settled(row).trim_end().to_owned()).collect()
    };
    let went = shown(&capture, "went");
    assert_eq!(second(&went), second(&case.screen("went")));
    assert!(went[39].starts_with("  ◯ held-one "), "{went:#?}");
    assert_eq!(case.agent_requests().len(), 2);
}

/// wa-view-pause: p in a run's view cuts the agent that runs and starts no other while the run is
/// paused, and x does nothing on it. The next prompt says so. p again closes the panel and has
/// the Model resume the run, whose first agent's result is the saved one.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn p_pauses_a_run_and_p_again_has_the_model_resume_it() {
    let two = "WF88-CHILD two.";
    let case = Case::held("wa-view-pause", &[(2, two), (3, two)]);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ran-1", "✻ Waiting for 1 dynamic workflow"));
    steps.push(wait_for("second", "1/2"));
    steps.extend(browse("view", "1/2 agents"));
    steps.push(press("view-down", "Down"));
    steps.extend(pressed("view-p", "p", "p to resume"));
    steps.extend([
        checkpoint(sleep("view-later", 1_500)),
        press("view-paused-x", "x"),
    ]);
    steps.extend(pressed("view-escape", "Escape", "? for shortcuts"));
    steps.extend([press("row-down", "Down"), press("row-x", "x")]);
    steps.extend(submit("go", "Go on."));
    steps.extend([
        wait_for("answered", "REPLIED-2-EIGHTY-EIGHT"),
        sleep("went", 1_000),
    ]);
    steps.extend(browse("paused", "· paused"));
    steps.extend([
        press("resume", "p"),
        wait_for("launched", "LAUNCHED-3-EIGHTY-EIGHT"),
        wait_for("resumed", "✻ Waiting for 1 dynamic workflow to finish\n\n─"),
        checkpoint(sleep("agents", 500)),
    ]);
    steps.extend(browse("again", "1/2 agents"));
    steps.extend([
        press("again-escape", "Escape"),
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-4-EIGHTY-EIGHT"),
    ]);
    steps.extend(browse("done", "s to save"));
    steps.push(press("done-escape", "Escape"));
    let mut asked = Vec::new();
    let capture = case.launch(steps, |label| match label {
        "view-later" | "agents" => asked.push(case.agent_requests().len()),
        "release" => case.open_gate(3),
        _ => {}
    });
    assert_eq!(asked, [2, 3], "asked for while paused, and once resumed");
    for label in [
        "view-p",
        "view-later",
        "view-paused-x",
        "paused",
        "again",
        "done",
    ] {
        case.assert_panel(&capture, label);
    }
    for label in ["view-escape", "went"] {
        case.assert_screen(&capture, label);
    }

    let requests = case.main_requests();
    assert_eq!(requests.len(), 6);
    let told = last_texts(&requests[2]);
    let summary = "<summary>Task \"Two agents in a row\" was paused by the user</summary>";
    assert!(
        told.contains(summary) && !told.contains("<status>"),
        "{told}"
    );
    let (script, run) = resumes(&requests[3]);
    assert_eq!((script.clone(), run.clone()), resumes(&requests[2]));
    let file = script.rsplit('\\').next().unwrap();
    assert_eq!(file, format!("two-steps-{run}.js"));
    let recorded = said(&case.screen("resumed"), "✻")
        .replace(
            r"{profile}\projects\{projectKey}\{sessionId}\workflows\scripts\two-steps-{runId}.js",
            &script.replace(' ', ""),
        )
        .replace("{runId}", &run);
    assert_eq!(said(&shown(&capture, "resumed"), "✻"), recorded);
    let (launched, error) = result_of(&requests[4], "toolu_wf88_3");
    assert!(!error, "{launched}");
    let result = r#"<result>{"a":"FIRST-ANSWER","b":"SECOND-AGAIN"}</result>"#;
    let told = last_texts(&requests[5]);
    assert!(told.contains(result), "{told}");
}

/// The rows below the header without the notice of a resume, which stands for a while, and the
/// title of the call that resumes a run, which names it, by its beginning.
fn resumed(rows: &[String]) -> Vec<String> {
    let title = "● Workflow(two-steps-";
    let row = |row: &String| match row.trim_start() {
        "Workflow resume queued" => String::new(),
        _ if row.starts_with(title) => title.to_owned(),
        _ => settled(row).trim_end().to_owned(),
    };
    rows[4..].iter().map(row).collect()
}

/// wa-resume-turn: p on a run paused while a Turn runs closes the panel under a notice, and the
/// Model is asked once that Turn ended, together with the notice of the pause.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_resume_waits_for_the_running_turn() {
    let two = "WF88-CHILD two.";
    let case = Case::gated("wa-resume-turn", &[(2, two), (3, two)], Some(1));
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("second", "1/2"));
    steps.extend(browse("view", "1/2 agents"));
    steps.extend(pressed("view-p", "p", "p to resume"));
    steps.extend(pressed("resume", "p", "Workflow resume queued"));
    steps.extend([
        checkpoint(sleep("queued", 500)),
        wait_for("launched", "LAUNCHED-2-EIGHTY-EIGHT"),
        checkpoint(sleep("release", 500)),
        wait_for("ended", "NOTIFIED-3-EIGHTY-EIGHT"),
        wait_gone("later", "Workflow resume queued"),
    ]);
    let mut asked = 0;
    let capture = case.launch(steps, |label| match label {
        "queued" => {
            asked = case.main_requests().len();
            case.open_gate(0);
        }
        "release" => case.open_gate(3),
        _ => {}
    });
    assert_eq!(asked, 2, "the Turn waits for its reply");
    case.assert_panel(&capture, "view-p");
    let rows = shown(&capture, "queued");
    assert!(rows.contains(&case.screen("resume")[33]), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.starts_with('▔')), "{rows:#?}");
    let recorded = resumed(&case.screen("ended"));
    assert_eq!(resumed(&shown(&capture, "later")), recorded);
    let requests = case.main_requests();
    assert_eq!(requests.len(), 5);
    let texts = requests[2]["messages"].to_string();
    assert!(
        texts.contains("was paused by the user</summary>"),
        "{texts}"
    );
    assert!(!resumes(&requests[2]).1.is_empty());
}

/// wa-save-view: s opens the form over the view or the list it was pressed in; the saved script
/// is the run's, its command is listed and its name runs in the same Session, and a file that is
/// there is replaced by a second Enter alone.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn s_saves_a_run_as_a_workflow_that_runs_by_its_name() {
    let case = Case::new("wa-save-view");
    let saved = case
        .ws
        .join(".ryuzi")
        .join("workflows")
        .join("quick-one.js");
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ended-1", "NOTIFIED-1-EIGHTY-EIGHT"));
    steps.extend(browse("view", "s to save"));
    let (saves, overwrites) = ("Enter to save", "Enter to overwrite");
    for (label, key, shows) in [
        ("form", "s", saves),
        ("form-tab", "Tab", "User scope"),
        ("form-tab-again", "Tab", "Project scope"),
        ("form-escape", "Escape", "to navigate · s to save"),
        ("form-second", "s", saves),
    ] {
        steps.extend(pressed(label, key, shows));
    }
    steps.extend(pressed("saved", "Enter", "Saved workflow to").map(checkpoint));
    steps.extend(submit("two", "Run 2."));
    steps.push(wait_for("ended-2", "NOTIFIED-2-EIGHTY-EIGHT"));
    steps.extend(browse("list", "2 completed"));
    steps.extend(pressed("list-form", "s", saves).map(checkpoint));
    steps.extend(pressed("list-exists", "Enter", overwrites));
    steps.extend(pressed("list-exists-tab", "Tab", "User scope"));
    steps.extend(pressed("list-exists-tab-again", "Tab", "Project scope"));
    steps.extend(pressed("list-exists-again", "Enter", overwrites).map(checkpoint));
    steps.extend(pressed("list-overwritten", "Enter", "? for shortcuts").map(checkpoint));
    steps.extend([
        text("type-menu", "/quick"),
        wait_for("menu", "[dynamic workflow]"),
        press("clear-menu", "Escape"),
        keys("erase", &["Backspace"; 6]),
    ]);
    steps.extend(submit("three", "Run 3."));
    steps.push(wait_for("ended-3", "NOTIFIED-3-EIGHTY-EIGHT"));
    let mut files = Vec::new();
    let capture = case.launch(steps, |label| match label {
        "list-form" => fs::write(&saved, "// the person's own").unwrap(),
        "saved" | "list-exists-again" | "list-overwritten" => {
            files.push(fs::read_to_string(&saved).unwrap_or_default())
        }
        _ => {}
    });
    let script = case.recorded["saved"][0]["text"].as_str().unwrap();
    assert_eq!(files, [script, "// the person's own", script]);

    for label in ["view", "form-escape", "list"] {
        case.assert_panel(&capture, label);
    }
    for label in [
        "form",
        "form-tab-again",
        "form-second",
        "list-form",
        "list-exists-tab-again",
    ] {
        case.assert_rows(&capture, label, 32..40);
        assert!(!capture.screen(label)["cursor"]["visible"].bool());
    }
    let unbroken = |rows: Vec<String>| -> String {
        let form = rows.iter().rposition(|row| row.starts_with('▔')).unwrap();
        rows[form..].concat().split_whitespace().collect()
    };
    // The test's profile is not in its home folder.
    let profile = case.probe.profile.display().to_string();
    for label in [
        "form-tab",
        "list-exists-tab",
        "list-exists",
        "list-exists-again",
    ] {
        let recorded = unbroken(case.screen(label)).replace(r"~\profile", &profile);
        assert_eq!(unbroken(shown(&capture, label)), recorded, "{label}");
    }
    for label in ["saved", "list-overwritten"] {
        let recorded = said(&case.screen("saved"), "─");
        assert_eq!(said(&shown(&capture, label), "─"), recorded, "{label}");
    }
    let words = |row: &str| row.split_whitespace().collect::<Vec<_>>().join(" ");
    let listed = "❯ /quick-one [dynamic workflow] Answers at once";
    let rows = shown(&capture, "menu");
    assert!(rows.iter().any(|row| words(row) == listed), "{rows:#?}");
    let requests = case.main_requests();
    for (n, id) in [(4, "toolu_wf88_2"), (7, "toolu_wf88_3")] {
        let (launched, error) = result_of(&requests[n], id);
        assert!(!error && launched.contains("Answers at once"), "{launched}");
    }
    assert_eq!(case.agent_requests().len(), 3);
}

/// The steps that open the view of the run whose row is the only one under the composer.
fn from_row(drawn: &str) -> [Step; 4] {
    [
        press("row-down", "Down"),
        wait_for("selected", "enter to view"),
        press("open", "Enter"),
        wait_for("row-view", drawn),
    ]
}

/// wa-save-turn and wa-row-turn-save: a save while a Turn runs, from the panel or from the view
/// Enter on the run's row opens, is told by a notice alone, cut to one row.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn a_save_during_a_turn_is_told_by_a_notice() {
    for name in ["wa-save-turn", "wa-row-turn-save"] {
        let case = Case::gated(name, &[], Some(3));
        let saved = case
            .ws
            .join(".ryuzi")
            .join("workflows")
            .join("quick-one.js");
        let mut steps = submit("run-1", "Run 1.").to_vec();
        steps.push(wait_for("ended-1", "NOTIFIED-1-EIGHTY-EIGHT"));
        steps.extend(submit("two", "Run 2."));
        steps.push(wait_for("working", "esc to interrupt"));
        match name {
            "wa-save-turn" => steps.extend(browse("view", "s to save")),
            _ => steps.extend(from_row("s to save")),
        }
        steps.extend(pressed("form", "s", "Enter to save"));
        steps.extend(pressed("saved", "Enter", "Saved workflow to"));
        steps.extend([
            checkpoint(sleep("release", 100)),
            wait_for("replied", "REPLIED-2-EIGHTY-EIGHT"),
            wait_gone("gone", "Saved workflow to"),
        ]);
        let capture = case.launch(steps, |label| {
            if label == "release" {
                case.open_gate(0);
            }
        });
        // Below the rule, which the comparator draws in two ways.
        case.assert_rows(&capture, "form", 33..40);
        let said = format!(
            "Saved workflow to {}. Run it as /quick-one or Workflow({{name: \"quick-one\"}}) in \
             future sessions.",
            saved.display()
        );
        let cut: String = said.chars().take(115).collect();
        let rows = shown(&capture, "saved");
        assert!(rows.contains(&format!("  {cut}…")), "{name}: {rows:#?}");
        let gone = shown(&capture, "gone");
        assert!(!gone.iter().any(|row| row.contains("Saved")), "{gone:#?}");
        assert!(saved.is_file());
    }
}

/// wa-row-save and wa-row-wait: in the view that Enter on the run's row opens, a save leaves a row
/// of its own, which the Model is not told of, and a resume a notice alone. The Turn that resumes
/// the run does not say again that it waits for one, which only a prompt's Turn does.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn the_view_a_row_opens_tells_a_save_by_a_row_and_a_resume_by_a_notice() {
    let case = Case::new("wa-row-save");
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ended-1", "NOTIFIED-1-EIGHTY-EIGHT"));
    steps.extend(from_row("s to save"));
    steps.extend(pressed("form", "s", "Enter to save"));
    steps.extend(pressed("saved", "Enter", "Saved workflow to"));
    steps.extend(submit("go", "Go on."));
    steps.push(wait_for("went", "REPLIED-2-EIGHTY-EIGHT"));
    let capture = case.launch(steps, |_| {});
    let noted = |rows: &[String]| -> String {
        let rows = rows.iter().skip_while(|row| !row.starts_with('∷'));
        let rows = rows.take_while(|row| !row.trim().is_empty());
        rows.flat_map(|row| row.split_whitespace()).collect()
    };
    for label in ["saved", "went"] {
        let rows = shown(&capture, label);
        assert_eq!(noted(&rows), noted(&case.screen(label)), "{rows:#?}");
    }
    let asked = &case.main_requests()[3];
    assert!(last_texts(asked).contains("Go on."), "{asked}");
    assert!(!asked.to_string().contains("Saved workflow to"), "{asked}");

    let two = "WF88-CHILD two.";
    let case = Case::held("wa-row-wait", &[(2, two), (3, two)]);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.extend([
        wait_for("launched-1", "LAUNCHED-1-EIGHTY-EIGHT"),
        wait_for("second", "1/2"),
    ]);
    steps.extend(submit("go", "Go on."));
    steps.push(wait_for("went", "REPLIED-2-EIGHTY-EIGHT"));
    steps.extend(from_row("p to pause"));
    steps.extend(pressed("view-p", "p", "p to resume"));
    steps.extend(pressed("resume", "p", "Workflow resume queued"));
    steps.extend([
        wait_for("launched-3", "LAUNCHED-3-EIGHTY-EIGHT"),
        checkpoint(sleep("release", 100)),
        wait_for("ended", "NOTIFIED-4-EIGHTY-EIGHT"),
        wait_gone("later", "Workflow resume queued"),
    ]);
    let capture = case.launch(steps, |label| {
        if label == "release" {
            case.open_gate(3);
        }
    });
    let recorded = resumed(&case.screen("ended"));
    assert_eq!(resumed(&shown(&capture, "later")), recorded);
}

// The keys among the agents of a run's view (F12 R71; ticket 89), replaying
// workflow-panel-agents-120x40.json.

/// wp-restart: r on the running agent of a run's view cuts its request and sends it again. The
/// run's one result is the second answer; r does nothing in the phases or on the agent once it is
/// done.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn r_among_the_agents_sends_the_running_agents_request_again() {
    let hold = "WF89-CHILD-HOLD go.";
    let case = Case::held("wp-restart", &[(1, hold), (2, hold)]);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ran-1", "✻ Waiting for 1 dynamic workflow"));
    steps.extend(browse("view", "● held-agent"));
    steps.push(press("phases-r", "r"));
    steps.extend(pressed("right", "Right", "❯● held-agent"));
    steps.extend(pressed("agents-r", "r", "❯● held-agent (retry 1)").map(checkpoint));
    steps.extend([wait_for("done", "❯✔ held-agent"), press("done-r", "r")]);
    steps.extend(pressed("done-left", "Left", "❯ ✔ Wait"));
    steps.push(press("escape", "Escape"));
    steps.push(wait_for("ended", "NOTIFIED-1-EIGHTY-NINE"));
    let capture = case.launch(steps, |label| {
        if label == "agents-r" {
            case.open_gate(2);
        }
    });
    for label in [
        "view",
        "phases-r",
        "right",
        "agents-r",
        "done",
        "done-r",
        "done-left",
    ] {
        case.assert_panel(&capture, label);
    }
    let agents = case.agent_requests();
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0]["messages"], agents[1]["messages"]);
    let requests = case.main_requests();
    assert_eq!(requests.len(), 3);
    let told = last_texts(&requests[2]);
    assert!(
        told.contains(r#"<result>{"answer":"SECOND-ANSWER"}</result>"#),
        "{told}"
    );
}

/// wp-stop-agent: x among the agents stops the chosen one and not the run, whose next agent
/// starts; f then shows the agents of one state after the other.
#[test]
#[ignore = "needs a Windows pseudo console; run with --ignored"]
fn x_among_the_agents_stops_one_and_f_shows_those_of_a_state() {
    let held = [(1, "WF89-CHILD-HOLD go."), (2, "WF89-CHILD-LAST go.")];
    let case = Case::held("wp-stop-agent", &held);
    let mut steps = submit("run-1", "Run 1.").to_vec();
    steps.push(wait_for("ran-1", "✻ Waiting for 1 dynamic workflow"));
    steps.extend(browse("view", "● first-agent"));
    steps.extend(pressed("right", "Right", "❯● first-agent"));
    steps.extend(pressed("agents-x", "x", "● second-agent"));
    steps.push(checkpoint(press("skipped-x", "x")));
    steps.extend([
        wait_for("second", "✔ second-agent"),
        press("skipped-r", "r"),
    ]);
    steps.extend(pressed("f-1", "f", "showing 1 completed"));
    steps.extend(pressed("f-2", "f", "showing 1 skipped"));
    steps.extend(pressed("f-3", "f", "Pair · 2 agents"));
    steps.extend(pressed("escape", "Escape", "Esc to close"));
    steps.push(press("escape-2", "Escape"));
    steps.push(wait_for("ended", "NOTIFIED-1-EIGHTY-NINE"));
    let capture = case.launch(steps, |label| {
        if label == "skipped-x" {
            case.open_gate(2);
        }
    });
    for label in [
        "right",
        "agents-x",
        "skipped-x",
        "skipped-r",
        "f-1",
        "f-2",
        "f-3",
        "escape",
    ] {
        case.assert_panel(&capture, label);
    }
    assert_eq!(case.agent_requests().len(), 2);
    let told = last_texts(case.main_requests().last().unwrap());
    for fact in [
        r#"<result>{"a":null,"b":"LAST-ANSWER"}</result>"#,
        "<agents_error>0</agents_error><agents_skipped>1</agents_skipped>",
    ] {
        assert!(told.contains(fact), "{fact}: {told}");
    }
}
