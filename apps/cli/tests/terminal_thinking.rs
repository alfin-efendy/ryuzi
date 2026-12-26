//! Thinking and calls that share the transcript's rows, at 120x40 on a Windows pseudo console,
//! driven through `tools/conpty-capture` (seam AS2) against `tools/mock-provider`:
//! fixtures/terminal/thinking-with-calls-120x40.json, the main conversation's rows once a Turn
//! ended, in the detailed transcript and after the Session was opened again, and while a call
//! asks. The rows while a Turn runs are compared in `tui/tests/thinking_with_calls.rs`, whose
//! clock keeps the recorded times; here the engine measures the thinking and the journal keeps
//! it.
//!
//! It builds and runs `tools/conpty-capture`, so it runs only when asked for:
//! `cargo test --test terminal_thinking -- --ignored --test-threads=1`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_for_within, wait_gone, Capture,
    Probe, Step, PRODUCT, VERSION,
};
use regex::Regex;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The mock's wait before each event.
const TICK: &str = "120";

fn variant(name: &str) -> Json {
    let fixture = common::fixture("terminal/thinking-with-calls-120x40.json");
    let variants = fixture["variants"].array().iter();
    let mut named = variants.filter(|variant| variant["variant"].str() == name);
    named.next().unwrap().clone()
}

/// `events`, a recorded reply, as a queued script of the mock, for a run in `run`.
fn script(message: &str, events: &[Json], run: &str) -> String {
    let mut index = -1;
    let mut script = String::new();
    for event in events {
        let kind = event["event"].str();
        let text = event.get("text").map_or("", Json::str);
        let delta = |delta: Value| json!({"type": "content_block_delta", "delta": delta});
        let mut data = match kind {
            "message_start" => json!({"type": kind, "message": {
                "id": message, "type": "message", "role": "assistant", "model": "{{model}}",
                "content": [], "stop_reason": null, "stop_sequence": null,
                "usage": {"input_tokens": 12, "output_tokens": 1},
            }}),
            "content_block_start" => {
                index += 1;
                let block = match event["block"].str() {
                    "thinking" => json!({"type": "thinking", "thinking": "", "signature": ""}),
                    "text" => json!({"type": "text", "text": ""}),
                    tool => json!({
                        "type": tool, "id": event["id"].str(), "name": event["name"].str(),
                        "input": {},
                    }),
                };
                json!({"type": kind, "content_block": block})
            }
            "thinking_delta" => delta(json!({"type": kind, "thinking": text})),
            "text_delta" => delta(json!({"type": kind, "text": text})),
            "signature_delta" => delta(json!({"type": kind, "signature": "c2lnbmVk"})),
            "input_json_delta" => {
                let Json::Object(members) = &event["input"] else {
                    panic!("no input: {event:?}")
                };
                let member = |(name, value): &(String, Json)| {
                    (name.clone(), json!(value.str().replace("{run}", run)))
                };
                let input: serde_json::Map<String, Value> = members.iter().map(member).collect();
                delta(json!({"type": kind, "partial_json": Value::Object(input).to_string()}))
            }
            "message_delta" => json!({
                "type": kind,
                "delta": {"stop_reason": event["stopReason"].str(), "stop_sequence": null},
                "usage": {"output_tokens": 9},
            }),
            _ => json!({"type": kind}),
        };
        let kind = data["type"].as_str().unwrap().to_owned();
        if kind.starts_with("content_block") {
            data["index"] = index.into();
        }
        script += &format!("event: {kind}\ndata: {data}\n\n");
    }
    script
}

/// A probe whose workspace holds the recorded files, with `tools` allowed, and a mock that
/// answers with the replies of `variant`.
fn start(variant: &Json, tools: &str) -> (Probe, MockProvider) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    for name in ["one", "two", "three"] {
        std::fs::write(workspace.join(format!("{name}.txt")), "alpha\nbeta\n").unwrap();
    }
    probe.write_settings(&format!(r#"{{"permissions": {{"allow": [{tools}]}}}}"#));
    probe.seed_profile(&[&workspace]);
    let run = workspace.parent().unwrap().display().to_string();
    let folder = probe.dir("scripts");
    let mut args = vec![
        "--tick-ms".to_owned(),
        TICK.to_owned(),
        "--target-model".to_owned(),
        MODEL.to_owned(),
        "--target-tools".to_owned(),
    ];
    for (at, reply) in variant["replies"].array().iter().enumerate() {
        let path = folder.join(format!("{at}.sse"));
        std::fs::write(&path, script(&format!("msg_{at}"), reply.array(), &run)).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    (probe, mock)
}

fn launch(probe: &Probe, mock: &MockProvider, args: &[&str], mut steps: Vec<Step>) -> Capture {
    steps.extend(exit_by_ctrl_c_twice());
    let environment = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(args, &probe.dir("ws"), SIZE, &steps, &environment);
    assert_eq!(capture.exit_code(), 0);
    capture
}

/// The composer, then `prompt` and Enter.
fn send(at: usize, prompt: &str) -> [Step; 3] {
    [
        text(&format!("type-{at}"), prompt),
        sleep(&format!("typed-{at}"), 300),
        keys(&format!("enter-{at}"), &["Enter"]),
    ]
}

/// The compact rows at the step `<label>`, then those of the detailed transcript, closed again.
fn look(label: &str) -> [Step; 5] {
    let detail = format!("{label}-detail");
    [
        sleep(label, 1_000),
        keys(&format!("{label}-open"), &["Ctrl+O"]),
        wait_for(&detail, "Showing detailed transcript"),
        keys(&format!("{label}-close"), &["Ctrl+O"]),
        wait_gone(&format!("{label}-closed"), "Showing detailed transcript"),
    ]
}

/// A row as the fixture writes it, and the thinking times taken out of it.
fn clean(text: &str, workspace: &str) -> (String, Option<String>) {
    let sub = |text: String, pattern: &str, with: &str| {
        let pattern = Regex::new(pattern).unwrap();
        pattern.replace_all(&text, with).into_owned()
    };
    let took = Regex::new(r"Thought for ((?:\d+m )?\d+s)").unwrap();
    let time = took.captures(text).map(|parts| parts[1].to_owned());
    let mut text = text.replace(workspace, "{ws}");
    text = sub(
        text,
        r"(Thinking|Thought) for (?:\d+m )?\d+s",
        "$1 for {g}s",
    );
    text = sub(
        text,
        r"^(✻ )\S+ for (?:\d+m )?\d+s",
        "$1{pastVerb} for {t}s",
    );
    text = sub(text, r"\d{1,2}:\d\d [AP]M", "{clock}");
    text = sub(text, r"^ {60,}(\{clock\})", "{right}$1");
    text = sub(
        text,
        r"^(?:● |  )(Thinking for|Printing|Reading)",
        "{blink}$1",
    );
    (text, time)
}

/// Compares the rows of `recorded` that the transcript takes at the step `label`, and returns
/// their thinking times.
fn assert_rows(capture: &Capture, label: &str, recorded: &Json, workspace: &str) -> Vec<String> {
    let detailed = label.ends_with("-detail");
    let screen = capture.screen(label);
    let mut times = Vec::new();
    let (mut got, mut want) = (Vec::new(), Vec::new());
    // The header, whose words are Ryuzi's, takes the first rows unless it scrolled away.
    let header = |index: usize| {
        let recorded = |index: usize| recorded.get(&index.to_string());
        (0..5).any(|at| recorded(at).is_some_and(|row| row.str().contains("▝▝"))) && index < 5
    };
    for index in (0..if detailed { 38 } else { 34 }).filter(|index| !header(*index)) {
        let text = recorded.get(&index.to_string()).map_or("", Json::str);
        want.push(text.replace("Claude", PRODUCT));
        let (text, time) = clean(&row(screen, index), workspace);
        got.push(text);
        times.extend(time);
    }
    assert_eq!(got, want, "{label}");
    times
}

/// Compares the rows of `variant` in both transcripts once a Turn ended and returns their thinking
/// times.
fn assert_ended(probe: &Probe, variant: &Json, ended: &Capture) -> Vec<String> {
    let workspace = probe.dir("ws").display().to_string();
    let times = assert_rows(ended, "ended", &variant["ended"], &workspace);
    assert_rows(ended, "ended-detail", &variant["detail"], &workspace);
    times
}

/// Opens the Session, whose rows end with `last`, again and compares both transcripts, whose
/// thinking times are `times`.
fn assert_reopened(
    probe: &Probe,
    mock: &MockProvider,
    variant: &Json,
    last: &str,
    times: Vec<String>,
) {
    let mut steps = vec![wait_for("restored", last)];
    steps.extend(look("ended"));
    let reopened = launch(probe, mock, &["--continue"], steps);
    let workspace = probe.dir("ws").display().to_string();
    let rows = &variant["reopened"];
    assert_eq!(assert_rows(&reopened, "ended", rows, &workspace), times);
    let rows = &variant["reopenedDetail"];
    assert_rows(&reopened, "ended-detail", rows, &workspace);
}

fn turn(name: &str) {
    let variant = variant(name);
    let (probe, mock) = start(&variant, r#""Bash", "Read""#);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.push(sleep("idle", 500));
    steps.extend(send(0, "Do the work."));
    steps.push(wait_for_within("done", "SAYS_DONE all of it.", 60_000));
    steps.push(wait_for("completed", " · done "));
    steps.extend(look("ended"));
    let ended = launch(&probe, &mock, &[], steps);
    let times = assert_ended(&probe, &variant, &ended);
    assert_reopened(&probe, &mock, &variant, "SAYS_DONE all of it.", times);
    mock.finish();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn thinking_with_text_counts_in_the_row_of_its_calls() {
    turn("main-worded");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn thinking_without_text_leaves_the_row_of_its_calls() {
    turn("main-silent");
}

/// Thinking before a command that asks and is allowed, before one that is rejected, before a file
/// change and before two calls.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn thinking_joins_a_call_that_asks_and_one_that_did_not_run() {
    let variant = variant("main-asks");
    let (probe, mock) = start(&variant, r#""Read", "Edit", "Write""#);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.push(sleep("idle", 500));
    steps.extend(send(0, "Do the work."));
    steps.push(wait_for("asks", "Do you want to proceed?"));
    // The thinking's text gives way to the command.
    steps.push(wait_for("asked", "⎿  $ mkdir asked"));
    steps.push(keys("allow", &["Enter"]));
    steps.push(wait_for("one", "ASKS_ONE."));
    steps.push(wait_for("one-done", " · done "));
    steps.extend(send(1, "Ask again."));
    steps.push(wait_for("asks-again", "Do you want to proceed?"));
    steps.push(keys("reject", &["Esc"]));
    steps.push(wait_for("rejected", "Interrupted · What should"));
    steps.push(sleep("rejected-idle", 500));
    steps.extend(send(2, "Write it."));
    steps.push(wait_for("two", "ASKS_TWO."));
    steps.push(sleep("two-done", 1_000));
    steps.extend(send(3, "Read both."));
    steps.push(wait_for("three", "ASKS_THREE."));
    steps.push(sleep("three-done", 1_000));
    steps.extend(look("ended"));
    let ended = launch(&probe, &mock, &[], steps);
    let running = [8, 9].map(|at| clean(&row(ended.screen("asked"), at), "{ws}").0);
    assert_eq!(
        running,
        ["{blink}Printing the folder asked", "  ⎿  $ mkdir asked"]
    );
    let times = assert_ended(&probe, &variant, &ended);
    assert_reopened(&probe, &mock, &variant, "ASKS_THREE.", times);
    mock.finish();
}
