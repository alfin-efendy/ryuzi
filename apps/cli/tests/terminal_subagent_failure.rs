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

/// Replay the lifetime recording with the notification reply held. The widened
/// snapshot observes the full failure row without changing the shell's wrapping.
fn lifetime(failed: bool) -> common::shell::Capture {
    use common::shell::{post, quick, resize, sleep};

    let fixture = common::fixture("background/failed-subagent-request.json");
    let agent = &fixture["agent"];
    let lifetime = &fixture["comparatorShellLifetime"];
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
    let child = if failed {
        "status:400"
    } else {
        "reply:CHILD-FIFTY-FOUR"
    };
    let notification = format!("reply:{}", fixture["notificationReply"].str());
    let next = format!("reply:{}", lifetime["nextReply"].str());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--manual-ticks",
            "--queue-events",
            script.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            &main,
            "--respond",
            child,
            "--respond",
            &notification,
            "--respond",
            &next,
        ],
    );
    let tick = |label, count| post(label, &format!("{}/__mock/tick?n={count}", mock.base_url()));
    let row = if failed {
        "Agent \"Run failing agent\" failed:"
    } else {
        "Agent \"Run failing agent\" finished"
    };
    let mut steps = vec![
        wait_for("composer", fixture["provider"]["model"].str()),
        text("prompt", fixture["prompt"].str()),
        keys("submit", &["Enter"]),
        tick("initial replies", if failed { 12 } else { 18 }),
        wait_for("notification", row),
        quick(sleep("few-seconds", 2500)),
        resize("wide notification", 180, 40),
        resize("restore width", 120, 40),
        tick("notification reply", 6),
        wait_for("reply-ended", fixture["notificationReply"].str()),
        text("next prompt", lifetime["nextPrompt"].str()),
        keys("submit next", &["Enter"]),
        tick("next reply", 6),
        wait_for("next-ended", lifetime["nextReply"].str()),
    ];
    if failed {
        steps.extend([
            keys("idle-escape", &["Escape"]),
            keys("down", &["Down"]),
            keys("down-agent", &["Down"]),
            keys("enter-agent", &["Enter"]),
            keys("detail-escape", &["Escape"]),
            keys("down-main", &["Down"]),
            keys("return-main", &["Enter"]),
            keys("down-for-clear", &["Down"]),
            keys("clear", &["x"]),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", fixture["provider"]["model"].str()],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    mock.finish();
    capture
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failed_background_agent_stays_listed_until_cleared() {
    let fixture = common::fixture("background/failed-subagent-request.json");
    let recorded =
        &fixture["comparatorShellLifetime"]["cases"]["failed-lifetime-return-clear"]["screens"];
    let capture = lifetime(true);
    let escape = &fixture["comparatorShellLifetime"]["cases"]["failed-lifetime-escape"]["screens"];
    let detail_escape =
        &fixture["comparatorShellLifetime"]["cases"]["failed-lifetime-down"]["screens"];
    let mut failures = Vec::new();
    let mut frozen_status = None;
    for label in [
        "notification",
        "few-seconds",
        "reply-ended",
        "next-ended",
        "idle-escape",
        "down",
        "down-agent",
        "enter-agent",
        "detail-escape",
        "down-main",
        "return-main",
        "clear",
    ] {
        let actual = capture.screen(label)["rows"].strings();
        let wanted = match label {
            "idle-escape" => escape[label].strings(),
            "detail-escape" => detail_escape["back"].strings(),
            // The comparator reached this screen with Up from the agent view; its Escape left
            // no focus, so Down selects main here.
            "down-main" => recorded["up-main"].strings(),
            _ => recorded[label].strings(),
        };
        for row in wanted.iter().filter(|row| {
            row.contains("manual mode on")
                || row.contains("to select")
                || row.contains("enter to view")
                || row.ends_with("main")
        }) {
            // The comparator's one-time Left hint expires independently.
            let matches = actual.iter().any(|line| {
                if matches!(label, "notification" | "few-seconds") {
                    line.trim() == row
                } else {
                    line.trim().replace(" · ← for agents", "") == row.replace(" · ← for agents", "")
                }
            });
            if !matches {
                failures.push(format!("{label}: missing {row:?}"));
            }
        }
        let expected_agent = wanted
            .iter()
            .find(|r| r.contains("general-purpose  Run failing agent"));
        let actual_agent = actual
            .iter()
            .find(|r| r.contains("general-purpose  Run failing agent"));
        match (expected_agent, actual_agent) {
            (Some(expected), Some(actual)) => {
                let (prefix, _) = expected.split_once("failed · ").unwrap();
                let status = actual
                    .split_once("failed · ")
                    .map(|(_, elapsed)| elapsed.trim());
                if !actual.trim().starts_with(prefix.trim_end()) || status.is_none() {
                    failures.push(format!("{label}: wrong agent row {actual:?}"));
                }
                if let Some(status) = status {
                    let frozen = frozen_status.get_or_insert(status.to_owned());
                    if frozen != status {
                        failures.push(format!(
                            "{label}: failure duration changed from {frozen} to {status}"
                        ));
                    }
                }
            }
            (None, None) => {}
            _ => failures.push(format!(
                "{label}: wanted {expected_agent:?}, got {actual_agent:?}"
            )),
        }
    }
    let wide = capture.screen("wide notification")["rows"].strings();
    let notification = wide
        .iter()
        .find(|r| r.contains("Agent \"Run failing agent\" failed:"));
    if !notification.is_some_and(|r| {
        r.trim_end()
            .ends_with("API Error: 400 mock-provider: invalid request")
    }) {
        failures.push(format!(
            "failure notification has a suffix or is absent: {notification:?}"
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_completed_background_agent_leaves_the_list_and_keeps_the_elapsed_suffix() {
    let fixture = common::fixture("background/failed-subagent-request.json");
    let recorded =
        &fixture["comparatorShellLifetime"]["cases"]["completed-lifetime-no-nav"]["screens"];
    let capture = lifetime(false);
    assert_eq!(capture.exit_code(), 0);
    for label in ["notification", "few-seconds", "reply-ended", "next-ended"] {
        let wanted = recorded[label].strings();
        let actual = capture.screen(label)["rows"].strings();
        assert!(!wanted
            .iter()
            .any(|r| r.contains("general-purpose  Run failing agent")));
        assert!(
            !actual
                .iter()
                .any(|r| r.contains("general-purpose  Run failing agent")),
            "{label}"
        );
        let row = wanted
            .iter()
            .find(|r| r.contains("Agent \"Run failing agent\" finished"))
            .unwrap();
        let (prefix, _) = row.split_once(" · ").unwrap();
        assert!(
            actual
                .iter()
                .any(|r| r.trim().starts_with(&format!("{prefix} · "))),
            "{label}"
        );
        if matches!(label, "reply-ended" | "next-ended") {
            assert!(
                actual.iter().any(|r| r.contains("/tasks to see subagents")),
                "{label}"
            );
        }
    }
}

/// R24, AC4: with RYUZI_SUBAGENT_HISTORY=0 (the comparator's CLAUDE_CODE_SUBAGENT_HISTORY, ADR
/// 0004) Down, Down and Enter open a running background sub-agent's view without the row
/// `› From main`: its prompt takes row 6 and its answer row 8
/// (fixtures/background/subagent-history-120x40.json, launch 1; launch 2, without the variable,
/// keeps the row as subagent-navigation-120x40.json does).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_history_variable_takes_the_origin_row_out_of_a_sub_agents_view() {
    use common::shell::{post, terminate};

    let fixture = common::fixture("background/subagent-history-120x40.json");
    let launch = &fixture["launches"][0];
    assert_eq!(launch["env"]["CLAUDE_CODE_SUBAGENT_HISTORY"].str(), "0");
    let step = |label: &str| {
        let steps = launch["steps"].array();
        let found = steps.iter().find(|step| step["label"].str() == label);
        found.unwrap()["rows"].clone()
    };
    let (opened, done) = (step("after-enter"), step("sub-done"));
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let script = probe.dir("queue").join("agent.sse");
    let input = r#"{"description":"Say SUB_DOWN","prompt":"Say SUB_DOWN.","subagent_type":"general-purpose","run_in_background":true}"#;
    fs::write(
        &script,
        tool_use_script("msg_ag_down", "toolu_ag_down_1", "Agent", input),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--manual-ticks",
            "--queue-events",
            script.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            "reply:DOWN_LAUNCHED",
            "--respond",
            "reply:SUB_DOWN done",
            "--respond",
            "reply:DOWN_DONE",
        ],
    );
    let tick = |label, count| post(label, &format!("{}/__mock/tick?n={count}", mock.base_url()));
    let mut steps = vec![
        wait_for("composer", "claude-opus-5-5"),
        text("prompt", "Run the sub-agent."),
        keys("submit", &["Enter"]),
        // The Agent call and the main reply; the sub-agent's reply stays held.
        tick("main replies", 12),
        wait_for("launched", "DOWN_LAUNCHED"),
        keys("after-down", &["Down"]),
        keys("after-down-2", &["Down"]),
        keys("after-enter", &["Enter"]),
        // The sub-agent's reply, and the main conversation's reply to its notification.
        tick("sub-agent reply", 24),
        wait_for("sub-done", "SUB_DOWN done"),
        keys("key-esc", &["Escape"]),
        wait_for("main-done", "DOWN_DONE"),
    ];
    steps.push(terminate("end"));
    let capture = probe.launch_with(
        &["--model", "claude-opus-5-5"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("RYUZI_SUBAGENT_HISTORY", "0".into()),
        ],
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 4);
    for (label, recorded) in [("after-enter", &opened), ("sub-done", &done)] {
        let rows = capture.screen(label)["rows"].strings();
        assert!(
            !rows.iter().any(|row| row.contains("From main")),
            "{label}: {rows:#?}"
        );
        for row in [6, 7, 8, 9, 33, 34] {
            let wanted = recorded.get(&row.to_string()).map_or("", |row| row.str());
            let actual = rows[row].trim_end();
            match wanted.starts_with('─') {
                // The border's rule fills the row before the description.
                true => assert!(
                    actual.ends_with(" Say SUB_DOWN ─"),
                    "{label} {row}: {actual}"
                ),
                false => assert_eq!(actual, wanted, "{label} {row}"),
            }
        }
    }
}
