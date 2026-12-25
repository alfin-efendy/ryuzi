//! The shell's ordinary background Agent launch when the child's request fails,
//! replaying tests/fixtures/background/failed-subagent-request.json.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{exit_when_idle, keys, text, wait_for, wait_for_within, Probe};
use serde_json::json;
use std::fs;

/// What the sub-agent of [`failing_agent_mock`] says when its request does not fail.
const CHILD_REPLY: &str = "CHILD-FIFTY-FOUR";

/// A mock Provider for the recording's failing agent
/// (fixtures/background/failed-subagent-request.json), `ticks` holding every event until a tick:
/// the Agent call, the Turn's reply after it, the sub-agent's reply (the API error `failure`, or
/// text), the notification's reply and the reply of one more prompt. The Turn's request after the
/// call and the sub-agent's first one leave together and reach the mock in either order, so each
/// reply names the request it answers: the Turn's holds the launch result and the prompt, the
/// sub-agent's only its task.
fn failing_agent_mock(probe: &Probe, ticks: bool, failure: Option<i64>) -> MockProvider {
    use common::mock::text_script;

    let fixture = common::fixture("background/failed-subagent-request.json");
    let agent = &fixture["agent"];
    let (prompt, id) = (fixture["prompt"].str(), agent["id"].str());
    let launched = fixture["comparatorShell"]["agentResult"]["prefix"].str();
    let lifetime = &fixture["comparatorShellLifetime"];
    let child = match failure {
        Some(status) => (format!("@unless {prompt}\n@status {status}"), String::new()),
        None => (
            format!("@unless {prompt}"),
            text_script("msg_child54", CHILD_REPLY),
        ),
    };
    let scripts = [
        (
            format!("@match {prompt}\n@unless {id}"),
            tool_use_script(
                "msg_agent54",
                id,
                agent["name"].str(),
                &agent["input"].to_text(),
            ),
        ),
        (
            format!("@match {launched}\n@unless task-notification"),
            text_script("msg_main54", fixture["mainReply"].str()),
        ),
        child,
        (
            "@match task-notification".to_owned(),
            text_script("msg_notified54", fixture["notificationReply"].str()),
        ),
        (
            format!("@match {}", lifetime["nextPrompt"].str()),
            text_script("msg_next54", lifetime["nextReply"].str()),
        ),
    ];
    let flags: &[&str] = if ticks { &["--manual-ticks"] } else { &[] };
    queued_mock_with(probe, flags, &scripts)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failed_sub_agent_request_notifies_the_shell_and_the_turn_continues() {
    let fixture = common::fixture("background/failed-subagent-request.json");
    let expected = &fixture["comparatorShell"];
    let agent = &fixture["agent"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let failure = Some(fixture["provider"]["failure"]["status"].integer());
    let mock = failing_agent_mock(&probe, false, failure);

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
    steps.extend(exit_when_idle());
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
    // The Turn's request after the call, which holds the prompt, and the sub-agent's first one,
    // which does not, leave together and reach the mock in either order.
    let bodies: Vec<&str> = requests.iter().map(|r| r["bodyUtf8"].str()).collect();
    let (turn, child): (Vec<&str>, Vec<&str>) = bodies[1..3]
        .iter()
        .copied()
        .partition(|body| body.contains(fixture["prompt"].str()));
    assert_eq!(
        (turn.len(), child.len()),
        (1, 1),
        "the Turn's and the sub-agent's"
    );
    assert!(turn[0].contains(expected["agentResult"]["prefix"].str()));
    assert!(child[0].contains(agent["input"]["prompt"].str()));
    let follow_up = bodies[3];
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
    let lifetime = &fixture["comparatorShellLifetime"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = failing_agent_mock(&probe, true, failed.then_some(400));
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
        tick("initial replies", initial_ticks(failed)),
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
    steps.extend(exit_when_idle());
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

/// The events [`lifetime`] releases at its start: the Agent call and the Turn's reply after it,
/// and the sub-agent's reply when it does not fail, each of six events.
fn initial_ticks(failed: bool) -> usize {
    if failed {
        12
    } else {
        18
    }
}

/// The Turn's request after the Agent call and the sub-agent's first one leave together and reach
/// the mock in either order. In each launch of this file the Turn takes the main reply and the
/// sub-agent its error or its text, also when the sub-agent's request arrives first. The mock
/// handed its replies out by arrival: the Turn then took the sub-agent's 400 and no main reply
/// came (gate flake: mock replies by arrival while sub-agents run).
#[test]
fn failing_agent_mock_answers_each_request_whichever_arrives_first() {
    let fixture = common::fixture("background/failed-subagent-request.json");
    let agent = &fixture["agent"];
    let (prompt, task) = (fixture["prompt"].str(), agent["input"]["prompt"].str());
    let call = json!({"type":"tool_use","id":agent["id"].str(),"name":agent["name"].str(),
        "input":{"prompt":task}});
    let launched = fixture["comparatorShell"]["agentResult"]["prefix"].str();
    let result = json!({"type":"tool_result","tool_use_id":agent["id"].str(),
        "content":format!("{launched}\nagentId: a0123456789abcdef")});
    let launch = json!([
        {"role":"user","content":prompt},
        {"role":"assistant","content":[call]},
        {"role":"user","content":[result]},
    ]);
    // The launches: the failing one, and the lifetime's two.
    let answers = [(false, Some(400)), (true, Some(400)), (true, None)].map(|(ticks, failure)| {
        let probe = Probe::new();
        let mock = failing_agent_mock(&probe, ticks, failure);
        if ticks {
            mock.tick(initial_ticks(failure.is_some()));
        }
        let called = mock.ask(json!([{"role":"user","content":prompt}]));
        // The sub-agent's first request reaches the mock before the Turn's.
        let child = mock.ask(json!([{"role":"user","content":task}]));
        let turn = mock.ask(launch.clone());
        (called, child, turn)
    });
    let called = (200, String::new());
    let main = (200, fixture["mainReply"].str().to_owned());
    let failed = (400, String::new());
    let said = (200, CHILD_REPLY.to_owned());
    let expected = [
        (called.clone(), failed.clone(), main.clone()),
        (called.clone(), failed, main.clone()),
        (called, said, main),
    ];
    assert_eq!(answers, expected);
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
    use common::mock::text_script;
    use common::shell::terminate;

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
    let input = r#"{"description":"Say SUB_DOWN","prompt":"Say SUB_DOWN.","subagent_type":"general-purpose","run_in_background":true}"#;
    // The sub-agent's first request and the main conversation's next one arrive in either order,
    // so each reply names the request it answers. The sub-agent's is held until its view is open.
    let gate = probe.dir("gate").join("open");
    let hold = format!("@hold {}", gate.display());
    let mock = queued_mock(
        &probe,
        &[
            (
                "@match Run the sub-agent.\n@unless toolu_ag_down_1".to_owned(),
                tool_use_script("msg_ag_down", "toolu_ag_down_1", "Agent", input),
            ),
            (
                "@match toolu_ag_down_1\n@unless task-notification".to_owned(),
                text_script("msg_ag_launched", "DOWN_LAUNCHED"),
            ),
            (
                format!("@unless Run the sub-agent.\n{hold}"),
                text_script("msg_ag_sub", "SUB_DOWN done"),
            ),
            (
                "@match task-notification".to_owned(),
                text_script("msg_ag_done", "DOWN_DONE"),
            ),
        ],
    );
    let mut steps = vec![
        wait_for("composer", "claude-opus-5-5"),
        text("prompt", "Run the sub-agent."),
        keys("submit", &["Enter"]),
        wait_for("launched", "DOWN_LAUNCHED"),
        keys("after-down", &["Down"]),
        keys("after-down-2", &["Down"]),
        keys("after-enter", &["Enter"]),
        wait_for("sub-done", "SUB_DOWN done"),
        // The first Escape drops the list's pointer, the second leaves the ended one's view.
        keys("key-esc", &["Escape"]),
        keys("key-esc-2", &["Escape"]),
        wait_for("main-done", "DOWN_DONE"),
    ];
    steps.push(terminate("end"));
    let capture = probe.launch_observed(
        &["--model", "claude-opus-5-5"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("RYUZI_SUBAGENT_HISTORY", "0".into()),
        ],
        |record| {
            if record["label"].str() == "after-enter" {
                fs::write(&gate, "").unwrap();
            }
        },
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

/// F12 R8: the stop of a lone sub-agent with `x` is told of once: at once, where no Turn, no other
/// task and no key after it keeps the shell looking (stopped-run-2), and not again in the reopened
/// Session, which draws that Turn and lists no sub-agent
/// (fixtures/background/subagent-row-ends-120x40.json).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_stop_of_a_lone_sub_agent_is_told_of_once() {
    use common::mock::text_script;

    const TOLD: &str = "● Agent \"Worker Alpha\" was stopped by user";

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let input = r#"{"description":"Worker Alpha","prompt":"Say ALPHA.","run_in_background":true}"#;
    let never = probe.dir("gate").join("never");
    let scripts = [
        (
            "@match Start it.\n@unless toolu_ag".to_owned(),
            tool_use_script("msg_call", "toolu_ag", "Agent", input),
        ),
        (
            "@match toolu_ag\n@unless task-notification".to_owned(),
            text_script("msg_launched", "LAUNCHED"),
        ),
        (
            format!("@unless Start it.\n@hold {}", never.display()),
            text_script("msg_sub", "ALPHA"),
        ),
        (
            "@match task-notification".to_owned(),
            text_script("msg_told", "STOP_TOLD"),
        ),
        (
            "@match And now?".to_owned(),
            text_script("msg_next", "NOT_AGAIN"),
        ),
    ];
    let mock = queued_mock(&probe, &scripts);
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let launch = |more: &[&str], mut steps: Vec<_>, last: &str| {
        steps.extend(exit_when_idle());
        let argv = [&["--model", "claude-opus-5-5"], more].concat();
        let capture = probe.launch_with(&argv, &ws, (120, 40), &steps, &env);
        let rows = capture.screen(last)["rows"].strings();
        let told = rows.iter().filter(|row| row.trim_end() == TOLD);
        assert_eq!(told.count(), 1, "{rows:#?}");
        rows
    };
    let stop = vec![
        wait_for("composer", "claude-opus-5-5"),
        text("prompt", "Start it."),
        keys("submit", &["Enter"]),
        wait_for("ended", "Waiting for 1 background agent"),
        keys("down", &["Down", "Down"]),
        wait_for("selected", "x to stop"),
        text("stop", "x"),
        wait_for_within("told", "STOP_TOLD", 10_000),
    ];
    launch(&[], stop, "told");
    let reopen = vec![
        wait_for("reopened", "STOP_TOLD"),
        text("prompt", "And now?"),
        keys("submit", &["Enter"]),
        wait_for("answered", "NOT_AGAIN"),
    ];
    let rows = launch(&["--continue"], reopen, "answered");
    assert!(!rows.iter().any(|row| row.contains("● main")), "{rows:#?}");

    let requests = mock.finish();
    let last = requests.last().expect("a request")["bodyUtf8"].str();
    assert!(last.contains("And now?"), "{last}");
    assert_eq!(last.matches("was stopped by user").count(), 1, "{last}");
}

/// F12 R8: the view of a running background sub-agent draws its reply and its Bash call between
/// its prompt and its end, the spinner and its tip above the composer, and Ctrl+O there shows the
/// detailed transcript of that conversation
/// (fixtures/background/subagent-view-activity-120x40.json, the first launch; the command here is
/// shorter than the recorded one, and the reply after it is held until the screens of the returned
/// call are taken). The verb and the tip are set here, in place of the recording's own.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_view_draws_its_replies_and_calls() {
    use common::mock::text_script;
    use common::shell::{sleep, terminate};

    const COMMAND: &str = "ping -n 12 127.0.0.1 >/dev/null; echo sub-one";

    let fixture = common::fixture("background/subagent-view-activity-120x40.json");
    let launch = &fixture["launches"][0];
    let queue = &launch["queue"];
    let model = fixture["argv"][1].str();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(
        r#"{"permissions":{"allow":["Bash(*)"]},
            "spinnerVerbs":{"mode":"replace","verbs":["Zonking"]},
            "spinnerTipsOverride":{"tips":["Ask for a plan first"],"excludeDefault":true}}"#,
    );
    let gate = probe.dir("gate").join("open");

    let said = |index: usize| queue[index]["content"][0]["text"].str();
    let agent = &queue[0]["content"][0];
    let call = &queue[2]["content"][1];
    let recorded_command = call["input"]["command"].str();
    let input = call["input"].to_text().replace(recorded_command, COMMAND);
    let hold = format!("@hold {}", gate.display());
    let scripts = [
        (
            "@match Run the sub-agent.\n@unless toolu_va_1".to_owned(),
            tool_use_script(
                "msg_va_1",
                agent["id"].str(),
                agent["name"].str(),
                &agent["input"].to_text(),
            ),
        ),
        (
            "@match toolu_va_1\n@unless task-notification".to_owned(),
            text_script("msg_va_2", said(1)),
        ),
        (
            "@unless Run the sub-agent.\n@unless toolu_va_bash".to_owned(),
            said_and_called(said(2), call["id"].str(), call["name"].str(), &input),
        ),
        (
            format!("@match toolu_va_bash\n@unless task-notification\n{hold}"),
            text_script("msg_va_4", said(3)),
        ),
        (
            "@match task-notification".to_owned(),
            text_script("msg_va_5", said(4)),
        ),
    ];
    let mock = queued_mock(&probe, &scripts);

    let detailed = "Showing detailed transcript";
    let steps = [
        wait_for("composer", model),
        text("prompt", "Run the sub-agent."),
        keys("submit", &["Enter"]),
        wait_for("launched", said(1)),
        keys("down", &["Down"]),
        keys("down-agent", &["Down"]),
        keys("enter-agent", &["Enter"]),
        // A call's seconds show from its third.
        wait_for("enter", "sub-one (2s)"),
        sleep("running-later", 3000),
        keys("open-running", &["Ctrl+O"]),
        wait_for("running-detail-open", "Running\u{2026} ("),
        keys("close-running", &["Ctrl+O"]),
        wait_for("running-detail-close", "shell command \u{b7}"),
        wait_for_within("returned", "Ran 1 shell command", 40_000),
        keys("open-returned", &["Ctrl+O"]),
        wait_for("returned-detail-open", detailed),
        keys("returned-detail-close", &["Ctrl+O"]),
        wait_for("reply", said(3)),
        sleep("ended", 1500),
        keys("open-ended", &["Ctrl+O"]),
        wait_for("ended-detail-open", detailed),
        terminate("end"),
    ];
    let capture = probe.launch_observed(
        &["--model", model],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
        |record| {
            if record["label"].str() == "returned-detail-close" {
                fs::write(&gate, "").unwrap();
            }
        },
    );
    assert_eq!(mock.finish().len(), 5);

    // What the recording's normalizations call observations is left out: the time of day, the
    // seconds a call has run and the blinking bullet of a running row.
    let clock = regex::Regex::new(r"(\{clock\}|\d\d:\d\d [AP]M)").unwrap();
    let seconds = regex::Regex::new(r"\d+s([)\u{2026}])").unwrap();
    let pad = regex::Regex::new(r"\{pad(\d+)\}").unwrap();
    let observed = |row: &str| {
        let row = clock.replace_all(row.trim_end_matches(' '), "{clock}");
        let row = seconds.replace_all(&row, "Ns$1");
        match row.strip_prefix("\u{25cf} Running ") {
            Some(rest) => format!("  Running {rest}"),
            None => row.into_owned(),
        }
    };
    // The spinner's glyph, verb and seconds and its tip's words are observations or Ryuzi's own.
    let spinning = regex::Regex::new(r"^\S \S+\u{2026} \(\d+s \u{b7} ").unwrap();
    let tip = regex::Regex::new("^(  \u{23bf} \u{a0}Tip: ).+").unwrap();
    let steps = launch["steps"].array();
    let mut failures = Vec::new();
    for (label, rows) in [
        ("enter", &[6, 7, 8, 9, 10, 11, 12, 30, 31, 34, 36, 38][..]),
        ("running-later", &[6, 7, 9, 11, 12, 30, 31, 36, 38]),
        ("running-detail-open", &[6, 7, 9, 10, 11, 12, 13]),
        ("running-detail-close", &[6, 7, 9, 11, 12, 30, 31, 36, 38]),
        ("returned", &[6, 7, 9, 11, 30, 31, 36, 38]),
        ("returned-detail-open", &[6, 7, 9, 10, 12, 13]),
        ("ended", &[6, 7, 9, 11, 13, 30, 31, 34, 36, 38]),
        ("ended-detail-open", &[6, 7, 9, 10, 12, 13, 15, 16]),
    ] {
        let step = steps.iter().find(|step| step["label"].str() == label);
        let wanted = &step.unwrap()["rows"];
        let actual = capture.screen(label)["rows"].strings();
        // The bullet of the running call blinks in the detailed transcript too.
        let shown = |row: &str| {
            let row = observed(row);
            let row = spinning.replace(&row, "~ Verb\u{2026} (Ns \u{b7} ");
            let row = tip.replace(&row, "$1\u{2026}").into_owned();
            match row.strip_prefix("\u{25cf} Bash(") {
                Some(rest) if label == "running-detail-open" => format!("  Bash({rest}"),
                _ => row,
            }
        };
        for &row in rows {
            let want = wanted.get(&row.to_string()).map_or("", |row| row.str());
            let want = pad.replace_all(want, |found: &regex::Captures<'_>| {
                " ".repeat(found[1].parse().unwrap())
            });
            let drawn = actual[row].replace(COMMAND, recorded_command);
            if shown(&drawn) != shown(&want) {
                failures.push(format!("{label} {row}: {drawn:?}, recorded {want:?}"));
            }
        }
    }
    for label in ["enter", "running-later", "running-detail-close", "returned"] {
        let rows = capture.screen(label)["rows"].strings();
        if !rows[30].contains(" Zonking\u{2026} (") || !rows[31].contains("Ask for a plan first") {
            failures.push(format!(
                "{label}: not the set verb and tip: {:?}",
                &rows[30..32]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// F12 R22: the running shell looks at a background sub-agent 30 s after its start and asks the
/// haiku family for a label with the short request of notes, and the sub-agent's footer row then
/// shows it in place of the description (ADR 0001, amendment of 2026-12-24). The sub-agent's
/// second reply is held until the row shows it, so the look finds it running; this waits the
/// 30 s on the machine's clock, which the unit tests of the shell replace.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_running_sub_agents_row_shows_its_progress_summary() {
    use common::mock::text_script;
    use common::shell::terminate;

    let fixture = common::fixture("background/subagent-view-activity-120x40.json");
    let launch = &fixture["launches"][0];
    let agent = &launch["queue"][0]["content"][0];
    let model = fixture["argv"][1].str();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"permissions":{"allow":["Bash(*)"]}}"#);
    let gate = probe.dir("gate").join("open");
    let hold = format!("@hold {}", gate.display());
    let input = r#"{"command":"echo sub-one","description":"Echo sub-one"}"#;
    let mock = queued_mock(
        &probe,
        &[
            (
                "@match Run the sub-agent.\n@unless toolu_va_1".to_owned(),
                tool_use_script(
                    "msg_va_1",
                    agent["id"].str(),
                    agent["name"].str(),
                    &agent["input"].to_text(),
                ),
            ),
            (
                "@match toolu_va_1\n@unless task-notification".to_owned(),
                text_script("msg_va_2", "SUB_LAUNCHED"),
            ),
            (
                "@unless Run the sub-agent.\n@unless toolu_va_bash\n@unless recent_steps"
                    .to_owned(),
                said_and_called("SUB_SAYS I run it.", "toolu_va_bash", "Bash", input),
            ),
            (
                format!("@match toolu_va_bash\n@unless task-notification\n{hold}"),
                text_script("msg_va_4", "SUB_VIEW done"),
            ),
            (
                "@match recent_steps".to_owned(),
                text_script("msg_va_label", "Echoing the word"),
            ),
            (
                "@match task-notification".to_owned(),
                text_script("msg_va_5", "SUB_REPORTED"),
            ),
        ],
    );
    let steps = [
        wait_for("composer", model),
        text("prompt", "Run the sub-agent."),
        keys("submit", &["Enter"]),
        wait_for("launched", "SUB_LAUNCHED"),
        wait_for_within("summary", "general-purpose  Echoing the word", 50_000),
        wait_for("reported", "SUB_REPORTED"),
        terminate("end"),
    ];
    let capture = probe.launch_observed(
        &["--model", model],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
        |record| {
            if record["label"].str() == "summary" {
                fs::write(&gate, "").unwrap();
            }
        },
    );
    assert!(capture.waited("summary"));
    let requests = mock.finish();
    assert_eq!(requests.len(), 6);
    let asked: Vec<&str> = (requests.iter())
        .map(|request| request["bodyUtf8"].str())
        .filter(|body| body.contains("recent_steps"))
        .collect();
    let [asked] = asked[..] else {
        panic!("{asked:?}");
    };
    for part in [
        r#""model":"claude-haiku-5-5""#,
        r#""max_tokens":2108"#,
        r#""effort":"low""#,
        "did: Bash - echo sub-one (described as: Echo sub-one)",
    ] {
        assert!(asked.contains(part), "{part}: {asked}");
    }
    assert!(!asked.contains(r#""tools":"#), "{asked}");
}

/// A mock Provider with `scripts` queued, each its directives and its events.
fn queued_mock(probe: &Probe, scripts: &[(String, String)]) -> MockProvider {
    queued_mock_with(probe, &[], scripts)
}

/// [`queued_mock`] started with the mock's options `flags` first.
fn queued_mock_with(probe: &Probe, flags: &[&str], scripts: &[(String, String)]) -> MockProvider {
    let folder = probe.dir("queue");
    let mut args: Vec<String> = flags.iter().map(|flag| (*flag).to_owned()).collect();
    for (index, (directives, events)) in scripts.iter().enumerate() {
        let path = folder.join(format!("{index}.sse"));
        fs::write(&path, format!("{directives}\n\n{events}")).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&probe.dir("mock"), &args)
}

/// A queued mock script of one reply: the text `said`, then one call of `name` with `input`.
fn said_and_called(said: &str, id: &str, name: &str, input: &str) -> String {
    let quote = |text: &str| Json::String(text.to_owned()).to_text();
    [
        r#"{"type":"message_start","message":{"id":"msg_va_3","type":"message","role":"assistant","model":"claude-opus-5-5","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}"#.to_owned(),
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#.to_owned(),
        format!(
            r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":{}}}}}"#,
            quote(said)
        ),
        r#"{"type":"content_block_stop","index":0}"#.to_owned(),
        format!(
            r#"{{"type":"content_block_start","index":1,"content_block":{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}}}"#
        ),
        format!(
            r#"{{"type":"content_block_delta","index":1,"delta":{{"type":"input_json_delta","partial_json":{}}}}}"#,
            quote(input)
        ),
        r#"{"type":"content_block_stop","index":1}"#.to_owned(),
        r#"{"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":5}}"#.to_owned(),
        r#"{"type":"message_stop"}"#.to_owned(),
    ]
    .iter()
    .map(|data| {
        let kind = Json::parse(data)["type"].str().to_owned();
        format!("event: {kind}\ndata: {data}\n\n")
    })
    .collect()
}
