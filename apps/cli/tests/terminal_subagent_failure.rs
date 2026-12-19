//! The shell's ordinary background Agent launch when the child's request fails,
//! replaying tests/fixtures/background/failed-subagent-request.json.

#![cfg(windows)]

mod common;

use common::mock::{tool_use_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, text, wait_for, wait_for_within, Probe};
use std::fs;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failed_sub_agent_request_notifies_the_shell_and_the_turn_continues() {
    let fixture = common::fixture("background/failed-subagent-request.json");
    let expected = &fixture["comparatorShell"];
    let agent = &fixture["agent"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);

    let script = probe.dir("queue").join("agent.sse");
    fs::write(
        &script,
        tool_use_script(
            "msg_agent54",
            agent["id"].str(),
            agent["name"].str(),
            &agent["input"].to_text(),
        ),
    )
    .unwrap();
    let main = format!("reply:{}", fixture["mainReply"].str());
    let failure = format!(
        "status:{}",
        fixture["provider"]["failure"]["status"].integer()
    );
    let notification = format!("reply:{}", fixture["notificationReply"].str());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--queue-events",
            script.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            &main,
            "--respond",
            &failure,
            "--respond",
            &notification,
        ],
    );

    let mut steps = vec![
        wait_for("composer", fixture["provider"]["model"].str()),
        text("prompt", fixture["prompt"].str()),
        keys("submit", &["Enter"]),
        wait_for("main reply", fixture["mainReply"].str()),
        wait_for_within(
            "failure notification",
            fixture["notificationReply"].str(),
            20_000,
        ),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", fixture["provider"]["model"].str()],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), expected["exitCode"].integer());
    assert!(capture.waited("failure notification"));
    let requests = mock.finish();
    assert_eq!(requests.len(), 4);
    let launch = requests[1]["bodyUtf8"].str();
    assert!(launch.contains(expected["agentResult"]["prefix"].str()));
    assert!(requests[2]["bodyUtf8"]
        .str()
        .contains(agent["input"]["prompt"].str()));
    let follow_up = requests[3]["bodyUtf8"].str();
    assert!(follow_up.contains("<status>failed</status>"));
    assert!(follow_up.contains(agent["id"].str()));
    // The comparator's row of the failed agent, up to the Provider's error, which Ryuzi words
    // as for any request: also the notification's summary.
    let row = expected["screen"][2].str();
    let (failed, _) = row.split_once("API Error: ").unwrap();
    let failed = format!("{failed}API Error: 400 ");
    let summary = format!("<summary>{failed}").replace('"', "\\\"");
    let told = follow_up.split("<summary>").nth(1).unwrap_or_default();
    assert!(follow_up.contains(&summary), "{told:.300}");
    let screen = capture.screen("failure notification")["rows"]
        .strings()
        .join("\n");
    assert!(screen.contains(fixture["mainReply"].str()));
    assert!(screen.contains(&failed), "{screen}");
    assert!(screen.contains(fixture["notificationReply"].str()));
}
