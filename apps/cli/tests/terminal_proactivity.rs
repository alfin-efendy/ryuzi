//! `--proactivity` in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/proactivity-120x40.json (F12 R75). The footer's mode, the notice
//! of a level that is turned off and the resume command follow the recording word for word; the level's text is Ryuzi's own (ADR 0025, ADR 0079), compared
//! by its heading and the tools it names.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, Probe, COMMAND, PRODUCT, VERSION,
};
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

/// Launches the shell as the case `name` was recorded, the reference's switch set under its
/// `RYUZI_` name (ADR 0004), submits one prompt and compares the footer's mode, the notice, the
/// resume command and the text of the request with the recording.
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
    let mut environment = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    if case["environment"]
        .get("CLAUDE_CODE_DISABLE_PROACTIVITY")
        .is_some()
    {
        environment.push(("RYUZI_DISABLE_PROACTIVITY", "1".to_owned()));
    }
    let capture = probe.launch_with(&args, &ws, SIZE, &steps, &environment);
    let shown = row(capture.screen("start-idle"), 35);
    match case["observed"].get("noticeRow35") {
        Some(notice) => assert_eq!(shown.trim_end(), notice.str(), "{name}"),
        None => assert!(!shown.contains("proactivity"), "{name}: {shown}"),
    }
    // The run names its Model before the recorded options.
    let command = case["observed"]["resumeCommand"]
        .str()
        .replace("claude", &format!("{COMMAND} --model {MODEL}"))
        .replace("{sid}", "");
    let transcript = capture.transcript();
    assert!(
        transcript.iter().any(|line| line.starts_with(&command)),
        "{name}: {transcript:?}"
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
    let recorded = case["observed"]["requests"].array()[0]["attachment"].array();
    let Some(recorded) = recorded.first() else {
        assert!(!content.contains("## Proactivity"), "{name}");
        return;
    };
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
fn ask_starts_in_manual_mode_and_names_the_shells_own_tools() {
    replay("tty-ask");
}

#[test]
#[ignore = "needs the pseudo console"]
fn ask_that_is_turned_off_says_it_started_in_manual_mode() {
    replay("tty-disable");
}
