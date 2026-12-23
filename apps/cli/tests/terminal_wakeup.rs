//! /loop and ScheduleWakeup in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/loop-120x40.json (F12 R74). A wake-up that comes while the shell
//! is idle shows '∷ Ryuzi resuming /loop wakeup (…)' and runs its prompt as a Turn; a tick the
//! Model marked as unchanged is folded away under the next tick's row, which counts such ticks;
//! the detailed transcript still shows them all; Esc cancels a pending wake-up.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`. A wake-up waits 60 s at the
//! least and runs at a whole minute, so each tick of these cases takes up to two minutes.

#![cfg(windows)]

mod common;

use std::collections::BTreeMap;
use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_for_within, Probe, Step, PRODUCT,
    VERSION,
};
use serde_json::Value;

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
const ROW: &str = "∷ Ryuzi resuming /loop wakeup (";
/// The longest wait for one tick: the 60 s minimum, up to the next whole minute, and a margin.
const TICK: u64 = 180_000;

/// The recorded case `name`.
fn recorded(name: &str) -> Json {
    let fixture = common::fixture("background/loop-120x40.json");
    let cases = fixture["cases"].array();
    cases
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap()
        .clone()
}

/// The case's scripted replies as the mock's queue.
fn queue(case: &Json) -> Vec<String> {
    let replies = case["scriptedReplies"].array();
    let scripts = replies.iter().enumerate();
    scripts
        .map(|(n, reply)| {
            let message = format!("msg_loop_{n}");
            match reply.get("toolUse") {
                Some(call) => tool_use_script(
                    &message,
                    call["id"].str(),
                    call["name"].str(),
                    &call["input"].to_text(),
                ),
                None => text_script(&message, reply["text"].str()),
            }
        })
        .collect()
}

/// A shell launch of a recorded case: its probe, workspace and mock.
struct Shell {
    probe: Probe,
    ws: std::path::PathBuf,
    mock: MockProvider,
}

impl Shell {
    /// The workspace trusted, manual mode as recorded (`disableAutoMode`), and the mock
    /// answering the Model from `queue`.
    fn new(queue: &[String]) -> Shell {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (index, script) in queue.iter().enumerate() {
            let path = root.join(format!("queue-{}.sse", index + 1));
            fs::write(&path, script).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        Shell { probe, ws, mock }
    }

    fn run(&self, steps: &[Step]) -> common::shell::Capture {
        let extra = [("ANTHROPIC_BASE_URL", self.mock.base_url())];
        self.probe
            .launch_with(&["--model", MODEL], &self.ws, SIZE, steps, &extra)
    }
}

/// The steps that start `/loop check the build` and wait for the scheduling reply.
fn start_loop() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start-idle", 1000),
        text("type-loop", "/loop check the build"),
        keys("submit-loop", &["Enter"]),
        wait_for("schedule", "SCHEDULED-LOOP"),
    ]
}

/// The rows of the recorded step `label`, by their place.
fn recorded_rows(case: &Json, label: &str) -> BTreeMap<usize, String> {
    let steps = case["observed"]["steps"].array();
    let step = steps
        .iter()
        .find(|step| step["label"].str() == label)
        .unwrap();
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows in {label}")
    };
    rows.iter()
        .map(|(at, text)| (at.parse().unwrap(), text.str().to_owned()))
        .collect()
}

/// The rows of `screen` between the header and the composer as the recording has them in step
/// `label`, the comparator's name read as Ryuzi's and `{fireTime}` filled from `fires` in order.
/// Completion rows, whose verbs and times are observations, are left out.
fn assert_rows(screen: &Json, case: &Json, label: &str, fires: &[&str]) {
    let mut fires = fires.iter();
    let expected: BTreeMap<usize, String> = recorded_rows(case, label)
        .into_iter()
        .filter(|(at, text)| (6..36).contains(at) && !text.starts_with("✻ "))
        .map(|(at, text)| {
            let mut text = text.replace("Claude resuming", "Ryuzi resuming");
            while text.contains("{fireTime}") {
                text = text.replacen("{fireTime}", fires.next().unwrap(), 1);
            }
            (at, text)
        })
        .collect();
    for at in 6..36 {
        let shown = row(screen, at);
        match expected.get(&at) {
            Some(text) => assert_eq!(&shown, text, "{label} row {at}"),
            None => assert!(
                shown.is_empty() || shown.starts_with("✻ "),
                "{label} row {at}: {shown}"
            ),
        }
    }
}

/// The time the newest wake-up row of `screen` names.
fn newest_fire(screen: &Json) -> String {
    let rows = screen["rows"].strings();
    let line = rows
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(ROW))
        .unwrap_or_else(|| panic!("no wake-up row: {rows:#?}"));
    line.split_once(')').unwrap().0.to_owned()
}

/// The bodies of the requests the Model got.
fn model_requests(mock: MockProvider) -> Vec<Value> {
    mock.finish()
        .iter()
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
        .collect()
}

/// The text blocks of the last message of `body`, system reminders left out.
fn last_texts(body: &Value) -> Vec<String> {
    let last = body["messages"].as_array().unwrap().last().unwrap();
    match last["content"].as_str() {
        Some(text) => vec![text.to_owned()],
        None => last["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|block| block["text"].as_str())
            .filter(|text| !text.starts_with("<system-reminder>"))
            .map(str::to_owned)
            .collect(),
    }
}

/// The content of the last tool result of `body`.
fn last_result(body: &Value) -> String {
    let last = body["messages"].as_array().unwrap().last().unwrap();
    last["content"][0]["content"].as_str().unwrap().to_owned()
}

/// loop-120x40.json, tty-noop: each wake-up of an idle shell shows its row with its time and runs
/// the prompt as a Turn; two ticks in a row marked unchanged are folded under the next row, which
/// counts them; the tick after a changed one stands on its own; the detailed transcript shows all.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wake_up_runs_its_prompt_and_unchanged_ticks_fold() {
    let case = recorded("tty-noop");
    let shell = Shell::new(&queue(&case));
    let mut steps = start_loop();
    for (label, reply) in [
        ("tick1", "TICK-ONE-QUIET"),
        ("tick2", "TICK-TWO-QUIET"),
        ("tick3", "TICK-THREE-WORK"),
        ("tick4", "LOOP-STOPPED"),
    ] {
        steps.push(wait_for_within(label, reply, TICK));
    }
    steps.push(keys("detailed", &["Ctrl+O"]));
    steps.push(keys("back", &["Ctrl+O"]));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);

    let [first, second, third, fourth] =
        ["tick1", "tick2", "tick3", "tick4"].map(|label| newest_fire(capture.screen(label)));
    assert!(first != second && second != third && third != fourth);
    assert_rows(capture.screen("schedule"), &case, "schedule", &[]);
    assert_rows(capture.screen("tick1"), &case, "tick1", &[&first]);
    assert_rows(capture.screen("tick2"), &case, "tick2", &[&second, &first]);
    assert_rows(capture.screen("tick3"), &case, "tick3", &[&third, &first]);
    assert_rows(
        capture.screen("tick4"),
        &case,
        "tick4",
        &[&third, &first, &fourth],
    );
    assert_rows(
        capture.screen("back"),
        &case,
        "back-idle",
        &[&third, &first, &fourth],
    );
    let detailed = capture.screen("detailed")["rows"].strings();
    let shown: Vec<&str> = detailed
        .iter()
        .filter_map(|line| line.strip_prefix(ROW))
        .collect();
    assert_eq!(shown.len(), 4, "{detailed:#?}");
    assert!(shown[0].starts_with(&first), "{shown:?}");
    assert!(shown[3].starts_with(&fourth), "{shown:?}");
    for reply in ["TICK-ONE-QUIET", "TICK-TWO-QUIET", "TICK-THREE-WORK"] {
        assert!(detailed.iter().any(|line| line.contains(reply)), "{reply}");
    }

    // The requests of the ticks: the prompt as the user's text, after unchanged ticks behind a
    // note that counts them; the last stop finds nothing pending.
    let requests = model_requests(shell.mock);
    let ticks: Vec<Vec<String>> = requests
        .iter()
        .map(last_texts)
        .filter(|texts| texts.last().is_some_and(|text| text == "check the build"))
        .collect();
    assert_eq!(ticks.len(), 4, "{ticks:#?}");
    assert_eq!(ticks[0].len(), 1);
    assert_eq!(ticks[1].len(), 2);
    assert!(
        ticks[1][0].starts_with("[1 earlier /loop wakeup "),
        "{ticks:?}"
    );
    assert_eq!(ticks[2].len(), 2);
    assert!(
        ticks[2][0].starts_with("[2 earlier /loop wakeups "),
        "{ticks:?}"
    );
    assert_eq!(ticks[3].len(), 1);
    let stopped = last_result(requests.last().unwrap());
    assert!(
        stopped.starts_with("Loop stopped \u{2014} any dynamic loop in this session is ended; there was no pending wakeup to cancel."),
        "{stopped}"
    );
}

/// loop-120x40.json, tty-esc: Esc on an empty composer cancels the pending wake-up and says so;
/// a later stop finds none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_cancels_the_pending_wake_up() {
    let case = recorded("tty-esc");
    let shell = Shell::new(&queue(&case));
    // The recording's waits: the notice stands for 8 s after the key, and the last screen is
    // taken after that.
    let mut steps = start_loop();
    steps.push(sleep("schedule-idle", 1000));
    steps.push(keys("key-escape", &["Escape"]));
    steps.push(sleep("escape", 1500));
    steps.push(keys("key-escape-again", &["Escape"]));
    steps.push(sleep("escape-again", 1500));
    steps.push(text("type-stop", "Stop it."));
    steps.push(keys("submit-stop", &["Enter"]));
    steps.push(wait_for("wait-stop", "LOOP-STOPPED"));
    steps.push(sleep("stop", 6000));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);
    for label in ["escape", "escape-again", "stop"] {
        assert_rows(capture.screen(label), &case, label, &[]);
    }
    let requests = model_requests(shell.mock);
    let stopped = last_result(requests.last().unwrap());
    assert!(
        stopped.contains("there was no pending wakeup to cancel."),
        "{stopped}"
    );
}
