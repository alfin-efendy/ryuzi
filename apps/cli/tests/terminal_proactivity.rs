//! `--proactivity` in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/proactivity-120x40.json (F12 R75). The footer's mode follows
//! the recording word for word; the level's text is Ryuzi's own (ADR 0025, ADR 0079), compared
//! by its heading and the tools it names.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, sleep, text, wait_for, Probe, PRODUCT, VERSION};
use serde_json::Value;

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";

/// The recorded case `name`.
fn recorded(name: &str) -> Json {
    let fixture = common::fixture("background/proactivity-120x40.json");
    let cases = fixture["cases"].array();
    cases
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap()
        .clone()
}

/// Launches the shell as the case `name` was recorded, submits one prompt and compares the
/// footer's mode and the text of the request with the recording.
fn replay(name: &str) {
    let case = recorded(name);
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
    let root = probe.dir("mock");
    let script = root.join("queue-1.sse");
    fs::write(&script, text_script("msg_p_done", "Done.")).unwrap();
    let script = script.display().to_string();
    let mock =
        MockProvider::start_with(&root, &["--target-model", MODEL, "--queue-events", &script]);
    let mut args = vec!["--model", MODEL];
    args.extend(case["argv"].array().iter().map(Json::str));
    let footer = case["observed"]["footers"]["start"].str();
    let mode = footer.split(" (").next().unwrap();
    let mode = mode.split(" · ").next().unwrap();
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        wait_for("mode", mode),
        sleep("start-idle", 1000),
        text("type", "Say hello."),
        keys("submit", &["Enter"]),
        wait_for("reply", "Done."),
    ];
    let steps: Vec<_> = steps.into_iter().chain(exit_by_ctrl_c_twice()).collect();
    probe.launch_with(
        &args,
        &ws,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let requests = mock.finish();
    let body = requests
        .iter()
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .find(|body| body["model"] == MODEL && body.get("tools").is_some())
        .unwrap();
    let message = &body["messages"][1];
    assert_eq!(message["role"], "system", "{name}");
    let content = message["content"]
        .as_str()
        .unwrap_or_else(|| message["content"][0]["text"].as_str().unwrap());
    let recorded = &case["observed"]["requests"].array()[0]["attachment"].array()[0];
    let start = content.find("## Proactivity: ").unwrap();
    let paragraph: Vec<&str> = content[start..].split("\n\n").take(3).collect();
    let paragraph = paragraph.join("\n\n");
    assert_eq!(
        paragraph.lines().next().unwrap(),
        recorded["heading"].str(),
        "{name}"
    );
    let names: Vec<&str> = [
        "AskUserQuestion",
        "EnterPlanMode",
        "ScheduleWakeup",
        "CronCreate",
    ]
    .into_iter()
    .filter(|tool| paragraph.contains(tool))
    .collect();
    let expected: Vec<&str> = recorded["names"].array().iter().map(Json::str).collect();
    assert_eq!(names, expected, "{name}");
}

#[test]
#[ignore = "needs the pseudo console"]
fn proactive_starts_the_shell_in_accept_edits_unless_the_launch_names_a_mode() {
    replay("tty-proactive");
    replay("tty-proactive-mode");
}

#[test]
#[ignore = "needs the pseudo console"]
fn ask_keeps_the_mode_and_names_the_shells_own_tools() {
    replay("tty-ask");
}
