//! Waiting prompts in a running Turn, on a 120x40 pseudo console.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, observe_text, post, quick, row, sleep, text, tree,
    wait_for, Probe, PRODUCT, VERSION,
};
use std::fs;

macro_rules! replays {
    ($($name:ident => $case:literal,)+) => {$(
        #[test]
        #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
        fn $name() {
            replay($case);
        }
    )+};
}

replays! {
    waiting_q_tool_one => "q-tool-one",
    waiting_q_tool_two => "q-tool-two",
    waiting_s_three_and_reopen => "s-three",
    waiting_s_question => "s-question",
    waiting_q_text_only => "q-text-only",
    waiting_q_after_result => "q-after-result",
    waiting_keys_q_escape => "q-escape",
    waiting_keys_s_esc_two => "s-esc-two",
    waiting_keys_s_question_esc => "s-question-esc",
    waiting_keys_q_up => "q-up",
    waiting_keys_s_up_two => "s-up-two",
    waiting_keys_s_send_now_idle => "s-send-now-idle",
    waiting_keys_q_slash => "q-slash",
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn waiting_keys_s_send_now() {
    // Keep the measured pre-reply rows. Repeat the chord with the tool itself
    // held so the replacement must answer a recorded call.
    replay("s-send-now");
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let path = root.join("held.sse");
    let script = tool_use_script(
        "msg_held",
        "held_wait",
        "Bash",
        r#"{"command":"sleep 15","description":"Wait for the chord"}"#,
    );
    fs::write(&path, script).unwrap();
    let mock = MockProvider::start_with(
        &root,
        &["--queue-events", path.to_str().unwrap(), "--reply", "DONE"],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Wait."),
        quick(keys("send", &["Enter"])),
        quick(wait_for("running", "$ sleep 15")),
        quick(text("waiting", "second prompt")),
        quick(keys("queue", &["Enter"])),
        quick(wait_for("held", "Queued")),
        quick(keys("chord", &["Ctrl+X", "Ctrl+S"])),
        wait_for("done", "● DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default", "--allowedTools", "Bash"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests: Vec<_> = mock
        .finish_log()
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .collect();
    assert_eq!(requests.len(), 2);
    let messages = &requests[1]["messages"];
    check_pairs(messages);
    let blocks = messages.array().last().unwrap()["content"].array();
    assert_eq!(blocks[0]["tool_use_id"].str(), "held_wait");
    assert!(blocks[0]["is_error"].bool());
    assert_eq!(blocks[1]["text"].str(), "second prompt");
}

fn replay(id: &str) {
    let fixture = common::fixture("sessions/waiting-prompts-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|c| c["id"].str() == id)
        .unwrap();
    let expected = case["requests"].array();
    let mut probe = Probe::new();
    probe.home = probe.dir_of_length(60);
    let ws = probe.home.join("ws");
    fs::create_dir(&ws).unwrap();
    const SENTINEL: &str = "held-read-must-not-run";
    let notes = if id == "s-send-now" {
        SENTINEL
    } else {
        "alpha\nbeta\n"
    };
    fs::write(ws.join("notes.txt"), notes).unwrap();
    probe.seed_profile(&[&ws]);
    let home = probe.home.display().to_string();
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec![
        "--target-model".to_owned(),
        model.into(),
        "--manual-ticks".into(),
        "--reply".into(),
        "DONE".into(),
    ];
    let mut scripts = Vec::new();
    for call in case["calls"].array() {
        let input = call["input"]
            .to_text()
            .replace("{home}", &home.replace('\\', "\\\\"));
        scripts.push(tool_use_script(
            "msg_read",
            call["id"].str(),
            call["tool"].str(),
            &input,
        ));
    }
    if id == "q-text-only" {
        scripts.push(text_script("msg_first", "FIRST"));
    }
    if id == "q-after-result" {
        scripts.push(text_script("msg_done", "DONE"));
    }
    if matches!(id, "q-escape" | "s-esc-two") {
        scripts.push(text_script("msg_held", "HELD"));
    }
    let later = matches!(id, "q-text-only" | "q-after-result" | "s-esc-two");
    if later {
        scripts.push(text_script("msg_later", "LATER"));
    }
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("reply{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", model.into()),
    ];
    let tick = |label, n| {
        quick(post(
            label,
            &format!("{}/__mock/tick?n={n}", mock.base_url()),
        ))
    };
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", expected[0][0]["text"].str()),
        quick(keys("send", &["Enter"])),
        quick(sleep("started", 400)),
    ];
    if id == "q-after-result" {
        steps.push(tick("read", 7));
        steps.push(wait_for("reading", "Reading notes.txt"));
    }
    for (i, prompt) in case["beforeReply"].array().iter().enumerate() {
        steps.push(quick(text(&format!("type{i}"), prompt.str())));
        if case.get("typed").is_some() {
            steps.push(quick(sleep("typed", 400)));
        }
        steps.push(quick(keys(&format!("submit{i}"), &["Enter"])));
    }
    steps.push(quick(sleep("held", 400)));
    let actions = case.get("actions").map(Json::array).unwrap_or_default();
    for (i, action) in actions.iter().enumerate() {
        if let Some(value) = action.get("text") {
            steps.push(quick(text(&format!("edit{i}"), value.str())));
        }
        let names: Vec<_> = action["keys"].array().iter().map(Json::str).collect();
        steps.push(quick(keys(&format!("keys{i}"), &names)));
        steps.push(quick(sleep(&format!("action{i}"), 500)));
    }
    steps.push(tick("release", 100));
    for step in case["steps"].array() {
        let label = step["label"].str();
        if let Some(key) = step.get("key") {
            steps.push(quick(keys(&format!("{label}-key"), &[key.str()])));
        }
        steps.push(match label {
            "question" => observe_text(label, "Do you want to proceed?", 4000),
            "modal" => observe_text(label, " · done ", 4000),
            _ if later => observe_text(label, "LATER", 4000),
            _ => observe_text(label, "DONE", 4000),
        });
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
    );
    let ran = ws.join("key-marker").is_dir();
    if id == "s-send-now" {
        let projects = probe.profile.join("projects");
        let journals: Vec<_> = tree(&projects)
            .into_iter()
            .filter(|path| path.ends_with(".jsonl"))
            .map(|path| fs::read_to_string(projects.join(path)).unwrap())
            .collect();
        assert!(journals.iter().any(|j| j.contains("second prompt")));
        assert!(!journals
            .iter()
            .any(|j| j.contains(SENTINEL) || j.contains("held_read")));
        assert!(!mock.log().iter().any(|r| r.to_text().contains(SENTINEL)));
    }
    let check = |screen: &Json, rows: &Json| {
        for (at, expected) in fixture_rows(rows, 120, "") {
            let mut expected = expected
                .replace("{home}", &home)
                .replace("{upperRuleFullWidth}", &"▔".repeat(120))
                .replace("{dashedRuleFullWidth}", &"╌".repeat(120))
                // Ryuzi has no switchable tabs in the q-slash Usage panel.
                .replace("←/→ to switch · ", "")
                .replace(" · ← for agents", "")
                .replace("  ⏸ manual mode on · ? for shortcuts", "")
                .replace(
                    "  ⏸ manual mode on · esc to interrupt",
                    "  esc to interrupt",
                )
                .replace("  ⏸ manual mode on", "");
            if ran {
                expected = expected.replace(" · 1 failed", "");
            }
            let actual = row(screen, at).replace('\u{a0}', " ");
            match expected.as_str() {
                "{spinner}" => assert!(actual.contains("Working…"), "{actual}"),
                "{completion}" => assert!(actual.contains(" · done "), "{actual}"),
                "  Making key-marker folder" | "  Reading notes.txt" => {
                    assert_eq!(actual.replacen('●', " ", 1).trim_end(), expected)
                }
                "  Total duration (wall):  {wall}" => {
                    let seconds = actual
                        .split_whitespace()
                        .last()
                        .unwrap()
                        .strip_suffix('s')
                        .unwrap()
                        .parse::<u64>()
                        .unwrap();
                    assert_eq!(
                        actual.trim_end(),
                        expected.replace("{wall}", &format!("{seconds}s"))
                    );
                }
                _ if id == "q-slash" && at == 11 => {
                    // q-slash row 11 measures an auxiliary Haiku request Ryuzi
                    // never makes. Its counts and price are unavailable here.
                    assert!(expected.contains("claude-haiku-5-5:"));
                    assert_eq!(
                        actual.trim_end(),
                        "  claude-haiku-5-5:       usage and cost unavailable"
                    );
                }
                _ => assert_eq!(actual.trim_end(), expected, "{id} row {at}"),
            }
        }
    };
    if let Some(rows) = case.get("typed") {
        check(capture.screen("typed"), rows);
    }
    if let Some(rows) = case.get("held") {
        check(capture.screen("held"), rows);
    }
    for (i, action) in actions.iter().enumerate() {
        if let Some(rows) = action.get("rows") {
            check(capture.screen(&format!("action{i}")), rows);
        }
    }
    if id == "s-question-esc" {
        assert!(!ran);
    }
    for step in case["steps"].array() {
        check(capture.screen(step["label"].str()), &step["rows"]);
    }
    if id == "q-slash" {
        assert_eq!(
            row(capture.screen("held"), 8),
            row(capture.screen("modal"), 8)
        );
    }
    assert_eq!(capture.exit_code(), 0);
    let reopen = matches!(id, "s-three" | "q-escape" | "s-question-esc" | "s-esc-two");
    if reopen {
        let mut steps = vec![
            wait_for("history", if later { "LATER" } else { "DONE" }),
            text("again", "Continue."),
            keys("send", &["Enter"]),
            wait_for("reply", "Continue."),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let resumed = probe.launch_with(&["--continue"], &ws, (120, 40), &steps, &env);
        check(
            resumed.screen("history"),
            &case["steps"].array().last().unwrap()["rows"],
        );
        assert_eq!(resumed.exit_code(), 0);
    }
    let log = mock.finish_log();
    // Escape and the chord must dispatch before the held stream is released.
    let before_release = log
        .iter()
        .take_while(|r| r["type"].str() != "tick" || r["n"].integer() != 100)
        .filter(|r| {
            r["type"].str() == "request" && Json::parse(r["bodyUtf8"].str())["model"].str() == model
        })
        .count();
    assert_eq!(
        before_release,
        if matches!(
            id,
            "q-after-result" | "q-escape" | "s-esc-two" | "s-send-now"
        ) {
            2
        } else {
            1
        }
    );
    let requests: Vec<_> = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .filter(|r| r["model"].str() == model)
        .collect();
    assert_eq!(requests.len(), expected.len() + usize::from(reopen));
    for (request, want) in requests.iter().zip(expected) {
        let user = request["messages"]
            .array()
            .iter()
            .rev()
            .find(|m| m["role"].str() == "user")
            .unwrap();
        check_blocks(&user["content"], want, ran);
    }
    if reopen {
        let history = requests.last().unwrap()["messages"].array();
        // The environment system message follows the first user message,
        // even when that message includes the whole replacement.
        let roles: Vec<_> = history.iter().map(|m| m["role"].str()).collect();
        let result = if matches!(id, "s-three" | "s-question-esc") {
            assert_eq!(
                roles,
                ["user", "system", "assistant", "user", "assistant", "user"]
            );
            check_blocks(&history[0]["content"], &expected[0], false);
            assert_eq!(history[2]["content"][0]["id"], case["calls"][0]["id"]);
            3
        } else {
            assert_eq!(roles, ["user", "system", "assistant", "user"]);
            0
        };
        let mut saved = expected[1].clone();
        if id == "s-question-esc" {
            // The live request above includes the LF. A reopened Session sends
            // the saved marker (fixtures/sessions/esc-interrupt-resume-120x40.json).
            let Json::Array(blocks) = &mut saved else {
                unreachable!()
            };
            blocks[1] = Json::parse(
                r#"{"type":"text","text":"[Request interrupted by user for tool use]"}"#,
            );
        }
        check_blocks(&history[result]["content"], &saved, false);
        let reply = &history[history.len() - 2]["content"][0];
        assert_eq!(reply["text"].str(), if later { "LATER" } else { "DONE" });
        assert!(history.last().unwrap()["content"]
            .to_text()
            .contains("Continue."));
    }
}

fn check_pairs(messages: &Json) {
    let mut calls = Vec::new();
    let mut results = Vec::new();
    for (i, message) in messages.array().iter().enumerate() {
        if let Json::Array(blocks) = &message["content"] {
            for block in blocks {
                match block["type"].str() {
                    "tool_use" => {
                        assert_eq!(message["role"].str(), "assistant");
                        calls.push((i + 1, block["id"].str()));
                    }
                    "tool_result" => {
                        assert_eq!(message["role"].str(), "user");
                        results.push((i, block["tool_use_id"].str()));
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(
        !calls.is_empty(),
        "the chord must interrupt a recorded call"
    );
    assert_eq!(results, calls);
}

fn check_blocks(content: &Json, expected: &Json, ran: bool) {
    if let Json::String(line) = content {
        assert_eq!(expected.array().len(), 1);
        assert_eq!(line, expected[0]["text"].str());
        return;
    }
    let blocks: Vec<_> = content
        .array()
        .iter()
        .filter(|b| {
            !b.get("text")
                .is_some_and(|s| s.str().starts_with("<system-reminder>"))
        })
        .collect();
    assert_eq!(blocks.len(), expected.array().len(), "{content:?}");
    for (block, want) in blocks.iter().zip(expected.array()) {
        assert_eq!(block["type"], want["type"]);
        if let Some(text) = want.get("text") {
            assert_eq!(
                block["text"].str(),
                text.str().replace("{productName}", PRODUCT)
            );
        } else {
            assert_eq!(block["tool_use_id"], want["tool_use_id"]);
            if ran {
                assert_eq!(block["content"].str(), "(Bash completed with no output)");
            } else {
                assert_eq!(block["content"], want["content"]);
                assert_eq!(
                    block.get("is_error").is_some_and(Json::bool),
                    want.get("is_error").is_some_and(Json::bool)
                );
            }
        }
    }
}
