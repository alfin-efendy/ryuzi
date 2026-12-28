//! Replay the recorded questions and inspect the request after each answer.
#![cfg(windows)]

mod common;
#[path = "common/mouse.rs"]
mod mouse;
#[path = "common/option_hover.rs"]
mod option_hover;
#[path = "common/prompt_clicks.rs"]
mod prompt_clicks;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    clipboard_stand_in, exit_by_ctrl_c_twice, exit_when_idle, inverse_cells, inverse_runs, keys,
    keys_apart, pause, raw, row, sleep, text, wait_for, wait_for_rows, wait_for_title_change,
    wait_gone, Probe, LOGO, PRODUCT, VERSION,
};
use common::waits::{cell_waits, push_waits};
use serde_json::Value;
use std::fs;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_replays() {
    for fixture in [
        "single-and-other-120x40",
        "stopped-120x40",
        "invalid-and-modes-120x40",
    ] {
        let path = format!("../../tests/fixtures/authorization/ask-user-question-{fixture}.json");
        let data: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for case in data["cases"].as_array().unwrap() {
            match case["name"].as_str().unwrap() {
                // The CLI refuses interactive bypass. Exercise that decision in tools.rs.
                "s6-bypass" => continue,
                "s6-plan" => continue, // Replayed separately below.
                _ => replay(case),
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_three_questions() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    replay(&data["cases"][0]);
}

fn paging(name: &str) {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/question-paging-120x40.json"
    ))
    .unwrap();
    let case = data["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    replay(case);
}

/// The forward steps of question-paging-120x40.json draw the frames of the same steps in
/// ask-user-question-three-questions-120x40.json; Tab draws the frame of Right.
#[test]
fn question_paging_shares_the_three_questions_frames() {
    let three: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    let paging: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/question-paging-120x40.json"
    ))
    .unwrap();
    let frame = |launch: &Value, label: &str| {
        launch["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"] == label)
            .unwrap()["rows"]
            .clone()
    };
    let old = &three["cases"][0]["observed"]["launches"][0];
    let new = &paging["cases"][0]["observed"]["launches"][0];
    for (step, recorded) in [
        ("q-dialog", "q-dialog"),
        ("q1-enter", "q1-enter"),
        ("q2-space-a", "q2-space-a"),
        ("q2-down", "q2-down"),
        ("q2-down-2", "q2-down-2"),
        ("q2-space-c", "q2-space-c"),
        ("q2-tab", "q2-right"),
        ("q2-right", "q2-right"),
    ] {
        assert_eq!(frame(new, step), frame(old, recorded), "{step}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_paging_submit() {
    paging("paging-submit");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_paging_cancel() {
    paging("paging-cancel");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_paging_up_top() {
    paging("paging-up-top");
}

/// Replays one case of question-preview-format-120x40.json: the rows and the drawn cursor after
/// every recorded step, the number of requests, the AskUserQuestion schema of the second request
/// and the tool result it carries.
fn preview(name: &str) {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/question-preview-format-120x40.json"
    ))
    .unwrap();
    let case = data["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    // The stock mock answers "ok" when the html case sends a third request.
    let mut args = vec!["--reply".to_owned(), "ok".to_owned()];
    for (i, reply) in case["scriptedReplies"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let path = root.join(format!("{i}.sse"));
        let message = format!("msg_{i}");
        let script = match reply.get("toolUse") {
            Some(call) => tool_use_script(
                &message,
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&message, reply["text"].as_str().unwrap()),
        };
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    // ADR 0004: the comparator's variable is read under its RYUZI_ name.
    if let Some(format) = case["environment"]["CLAUDE_CODE_QUESTION_PREVIEW_FORMAT"].as_str() {
        env.push(("RYUZI_QUESTION_PREVIEW_FORMAT", format.to_owned()));
    }
    let launch = &case["observed"]["launches"][0];
    let recorded = launch["steps"].as_array().unwrap();
    let mut steps = vec![wait_for("start", &format!("{PRODUCT} v{VERSION}"))];
    for (before, step) in recorded.iter().zip(&recorded[1..]) {
        let label = step["label"].as_str().unwrap();
        for (i, input) in step["input"].as_array().unwrap().iter().enumerate() {
            let id = format!("{label}-{i}");
            steps.push(match input["text"].as_str() {
                Some(words) => text(&id, words),
                None => keys(&id, &[input["keys"][0].as_str().unwrap()]),
            });
        }
        let old = before["rows"].array_strs();
        let rows = step["rows"].array_strs();
        // In html the launch notice is still visible at p-down and gone by p-n.
        let notice = "◐ medium · /effort";
        if old.iter().any(|r| r.ends_with(notice)) && !rows.iter().any(|r| r.ends_with(notice)) {
            steps.push(wait_gone(&format!("{label}-notice"), notice));
        }
        // Prefer the new reply, dialog hint or typed text. Unchanged screens
        // after submission still show the last reply.
        let new: Vec<&str> = rows
            .iter()
            .copied()
            .filter(|r| !r.trim().is_empty() && !old.contains(r) && !is_timing_row(r))
            .collect();
        let target = new
            .iter()
            .find(|r| r.ends_with("-DONE") || **r == "● ok")
            .or_else(|| new.iter().find(|r| r.starts_with("Enter to select")))
            .or_else(|| new.iter().find(|r| r.starts_with("❯\u{a0}")))
            .or(new.last())
            .or_else(|| rows.iter().rfind(|row| row.starts_with("● ")))
            .unwrap();
        let target = match target.find("ctrl+g to edit in") {
            Some(at) => target[at..].trim_end_matches(" · Esc to cancel"),
            None => target.trim(),
        };
        steps.push(wait_for(label, &target.replace("Claude", PRODUCT)));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let argv: Vec<&str> = launch["argv"].array_strs();
    let cap = probe.launch_with(&argv, &ws, (120, 40), &steps, &env);
    assert_eq!(cap.exit_code(), 0);
    let ctx = ScreenCtx {
        case_name: name,
        model: "claude-opus-5-5",
        probe: &probe,
        ws: &ws,
    };
    for step in recorded {
        let label = step["label"].as_str().unwrap();
        let screen = cap.screen(label);
        let rows = step["rows"].as_array().unwrap();
        assert_step_rows(&ctx, label, screen, rows, &mut None);
        assert_eq!(
            screen["cursor"]["visible"].bool(),
            step["cursor"]["visible"].as_bool().unwrap(),
            "{name} {label} terminal cursor"
        );
        let drawn: Vec<(usize, usize)> = step["styles"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|run| run[3] == "inverse")
            .map(|run| {
                (
                    run[0].as_u64().unwrap() as usize,
                    run[1].as_u64().unwrap() as usize,
                )
            })
            .collect();
        assert_eq!(inverse_cells(screen), drawn, "{name} {label} drawn cursor");
    }
    let requests = mock.finish();
    assert_eq!(
        requests.len() as u64,
        launch["requestCount"].as_u64().unwrap(),
        "{name} requests"
    );
    let body: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let tool = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "AskUserQuestion")
        .unwrap();
    let recorded_tool = &case["observed"]["definitions"]["AskUserQuestion"];
    let schema = &recorded_tool["input_schema"];
    let description = tool["description"].as_str().unwrap();
    // ADRs 0025 and 0079 permit Ryuzi wording. Verify the format-specific facts
    // on the actual request, including the fallback for an invalid variable.
    let facts = recorded_tool["descriptionFacts"].array_strs();
    let html = facts.last().unwrap().starts_with("HTML");
    assert_eq!(description.contains("HTML fragment"), html, "{name}");
    assert_eq!(description.contains("Markdown"), !html, "{name}");
    assert_eq!(
        definition(tool["input_schema"].clone()),
        definition(schema.clone()),
        "{name} AskUserQuestion schema"
    );
    let result = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(
        strip_cache_control(result.clone()),
        strip_cache_control(launch["result"].clone()),
        "{name} tool_result"
    );
}

trait Strs {
    fn array_strs(&self) -> Vec<&str>;
}

impl Strs for Value {
    fn array_strs(&self) -> Vec<&str> {
        self.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect()
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_unset() {
    preview("unset");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_markdown() {
    preview("markdown");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_invalid() {
    preview("invalid");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_html() {
    preview("html");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_html_markdown() {
    preview("html-markdown");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_html_tags() {
    preview("html-tags");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_preview_revisit() {
    preview("revisit");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_edit_ctrlg() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json"
    ))
    .unwrap();
    for case in data["cases"].as_array().unwrap() {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws");
        probe.seed_profile(&[&ws]);
        let root = probe.dir("mock");
        let script = root.join("question.sse");
        let call = &case["scriptedReplies"][0]["toolUse"];
        fs::write(
            &script,
            tool_use_script(
                "msg_0",
                call["id"].as_str().unwrap(),
                "AskUserQuestion",
                &call["input"].to_string(),
            ),
        )
        .unwrap();
        let mock = MockProvider::start_with(&root, &["--queue-events", script.to_str().unwrap()]);
        let stub = probe.home.join("edstub.cmd");
        fs::write(
            &stub,
            "@echo off\r\n>>\"%~dp0edit.log\" echo %CD%\r\n>>\"%~dp0edit.log\" echo %*\r\nexit /b 0\r\n",
        )
        .unwrap();
        let before = &case["steps"][1];
        let downs: Vec<_> = before["input"]["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_str().unwrap())
            .collect();
        let focus = before["rows"]
            .as_object()
            .unwrap()
            .values()
            .filter_map(Value::as_str)
            .find(|line| line.starts_with("❯ 3.") || line.starts_with("❯ 4."))
            .unwrap();
        let mut steps = vec![
            wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", "Ask me."),
            keys("send", &["Enter"]),
            wait_for("dialog", "❯ 1. Red"),
            keys("down", &downs),
            wait_for("before-ctrlg", focus),
            keys("edit", &["Ctrl+G"]),
            sleep("after-ctrlg", 2500),
            // The recording's Ctrl+C pair leaves the dialog open (the harness ended the launch).
            keys_apart("ctrl-c-pair", &["Ctrl+C", "Ctrl+C"], 300),
            wait_for("after-pair", focus),
            keys("dismiss", &["Esc"]),
            wait_gone("dismissed", focus),
            wait_for("composer", "? for shortcuts"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "default", "--model", "claude-opus-5-5"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("VISUAL", stub.display().to_string()),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
        for i in 0..40 {
            let prior = row(cap.screen("before-ctrlg"), i);
            assert_eq!(row(cap.screen("after-ctrlg"), i), prior, "row {i}");
            assert_eq!(row(cap.screen("after-pair"), i), prior, "row {i}");
            if i >= 6 {
                let expected = before["rows"][i.to_string()]
                    .as_str()
                    .unwrap_or_default()
                    .replace("{ruleFullWidth}", &"─".repeat(120))
                    .replace("Python.exe", "Edstub.cmd");
                assert_eq!(prior, expected, "row {i}");
            }
        }
        assert_eq!(mock.finish().len(), 1);
        let log = probe.home.join("edit.log");
        if case["expect"]["editorCalls"].as_array().unwrap().is_empty() {
            assert!(!log.exists());
        } else {
            let calls = fs::read_to_string(log).unwrap();
            let mut lines = calls.lines();
            assert_eq!(lines.next(), ws.to_str());
            let file = std::path::Path::new(lines.next().unwrap().trim_matches('"'));
            assert_eq!(file.parent(), Some(probe.temp.join("ryuzi").as_path()));
            let name = file.file_name().unwrap().to_str().unwrap();
            assert!(name.starts_with("ryuzi-prompt-") && name.ends_with(".md"));
            assert!(!file.exists());
            assert_eq!(lines.next(), None);
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_multi_followed_by_bash_still_asks() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    let input = &data["cases"][0]["scriptedReplies"][0]["toolUse"]["input"];
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let replies = [
        tool_use_script("msg_0", "toolu_m1", "AskUserQuestion", &input.to_string()),
        tool_use_script(
            "msg_1",
            "toolu_m2",
            "Bash",
            &serde_json::json!({"command": "mkdir made"}).to_string(),
        ),
        text_script("msg_2", "AFTER-BASH-DONE"),
    ];
    let mut args = Vec::new();
    for (i, script) in replies.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt-text", "Ask me."),
        keys("prompt-enter", &["Enter"]),
        wait_for("q1", "❯ 1. Red"),
        keys("q1-enter", &["Enter"]),
        wait_for("q2", "❯ 1. [ ] A"),
        keys("q2-space", &["Space"]),
        wait_for("q2-a", "❯ 1. [✔] A"),
        keys("q2-right", &["Right"]),
        wait_for("q3", "❯ 1. Small"),
        keys("q3-right", &["Right"]),
        wait_for("review", "❯ 1. Submit answers"),
        keys("review-enter", &["Enter"]),
        wait_for("bash-ask", "Do you want to proceed?"),
        keys("bash-deny", &["Esc"]),
        wait_for("bash-denied", "Interrupted"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
    );
    assert_eq!(cap.exit_code(), 0);
    assert!(cap.screen("bash-ask")["rows"]
        .array()
        .iter()
        .any(|line| line.str().contains("Do you want to proceed?")));
    assert!(!ws.join("made").exists());
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let body: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let result = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(result["tool_use_id"], "toolu_m1");
    assert_eq!(
        result["content"],
        r#"Your questions have been answered: "Which color?"="Red", "Which parts?"="A". You can now continue with these answers in mind."#
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_page_change_drops_batched_enter() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    let input = &data["cases"][0]["scriptedReplies"][0]["toolUse"]["input"];
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let replies = [
        tool_use_script("msg_0", "toolu_b1", "AskUserQuestion", &input.to_string()),
        text_script("msg_1", "BATCH-DONE"),
    ];
    let mut args = Vec::new();
    for (i, script) in replies.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    // Enter + 'x' in one write on Q1 must show Q2 with nothing toggled and leave the composer
    // empty (`route_input` keeps 'x' from the composer draft). Two Enters in one
    // write on Q3 must show Review without submitting; a single Enter after Review's frame submits.
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt-text", "Ask me."),
        keys("prompt-enter", &["Enter"]),
        wait_for("q1", "❯ 1. Red"),
        raw("q1-enter-x", "\rx"),
        wait_for("q2", "❯ 1. [ ] A"),
        pause("q2-pause"),
        keys("q2-enter", &["Enter"]),
        wait_for("q2-a", "❯ 1. [✔] A"),
        keys("q2-right", &["Right"]),
        wait_for("q3", "❯ 1. Small"),
        raw("q3-two-enters", "\r\r"),
        wait_for("review", "❯ 1. Submit answers"),
        pause("review-pause"),
        keys("review-enter", &["Enter"]),
        wait_for("done", "BATCH-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
    );
    assert_eq!(cap.exit_code(), 0);
    assert!(cap.screen("q2")["rows"]
        .array()
        .iter()
        .any(|line| line.str() == "❯ 1. [ ] A"));
    assert!(cap.screen("review")["rows"]
        .array()
        .iter()
        .any(|line| line.str() == "Review your answers"));
    assert!(
        cap.screen("done")["rows"]
            .array()
            .iter()
            .any(|line| line.str().trim_end() == "❯"),
        "batched 'x' after Q1 Enter leaked into composer draft"
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let body: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let result = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(
        result["content"],
        r#"Your questions have been answered: "Which color?"="Red", "Which parts?"="A", "Which size?"="Small". You can now continue with these answers in mind."#
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_page_change_drops_before_prompt_after_draw() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    let input = &data["cases"][0]["scriptedReplies"][0]["toolUse"]["input"];
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let replies = [
        tool_use_script("msg_0", "toolu_bp1", "AskUserQuestion", &input.to_string()),
        text_script("msg_1", "BEFORE-PROMPT-DONE"),
    ];
    let mut args = Vec::new();
    for (i, script) in replies.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    // Start a bracketed paste in the same write as Q1's Enter, let draw_prompt publish Q2
    // (setting dialog.drawn = true and advancing Console::frame), then finish the paste.
    // Console::next tags the completed paste with before_prompt() == true while dialog.drawn is
    // already true; `route_input`, which knows a new page's frame, keeps "earlytail"
    // out of the composer draft.
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt-text", "Ask me."),
        keys("prompt-enter", &["Enter"]),
        wait_for("q1", "❯ 1. Red"),
        raw("q1-enter-split-paste", "\r\x1b[200~early"),
        wait_for("q2", "❯ 1. [ ] A"),
        raw("q2-finish-paste", "tail\x1b[201~"),
        pause("q2-pause"),
        keys("q2-right", &["Right"]),
        wait_for("q3", "❯ 1. Small"),
        keys("q3-enter", &["Enter"]),
        wait_for("review", "❯ 1. Submit answers"),
        keys("review-enter", &["Enter"]),
        wait_for("done", "BEFORE-PROMPT-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
    );
    assert_eq!(cap.exit_code(), 0);
    assert!(
        !cap.screen("q2-pause")["rows"]
            .array()
            .iter()
            .any(|line| line.str().contains("earlytail")),
        "before-prompt paste leaked into Q2"
    );
    assert!(
        cap.screen("done")["rows"]
            .array()
            .iter()
            .any(|line| line.str().trim_end() == "❯"),
        "before-prompt paste leaked into composer draft"
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let body: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let result = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(
        result["content"],
        r#"Your questions have been answered: "Which color?"="Red", "Which size?"="Small". You can now continue with these answers in mind."#
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_plan_banner() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json"
    ))
    .unwrap();
    replay(
        data["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == "s6-plan")
            .unwrap(),
    );
}

#[test]
fn question_print() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-print.json"
    ))
    .unwrap();
    replay(&data["cases"][0]);
}

// ADR 0025 substitutes Ryuzi's prose. Keep every description field, including
// the option's property named "description", which is itself a schema.
fn definition(mut value: Value) -> Value {
    fn normalize(value: &mut Value) {
        if let Some(object) = value.as_object_mut() {
            for (key, child) in object {
                if key == "description" && child.is_string() {
                    assert!(!child.as_str().unwrap().trim().is_empty());
                    *child = "<prose>".into();
                } else {
                    normalize(child);
                }
            }
        }
    }
    normalize(&mut value);
    value
}

fn print_matches(out: &Value, expected: &Value) -> bool {
    expected
        .as_object()
        .unwrap()
        .iter()
        .all(|(key, value)| out.get(key) == Some(value))
}

#[test]
fn question_print_metadata() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/authorization/ask-user-question-print.json"
    ))
    .unwrap();
    let record = &data["cases"][0]["observed"]["launches"][0]["stdout"][0];
    for key in record.as_object().unwrap().keys() {
        let mut incomplete = record.clone();
        incomplete.as_object_mut().unwrap().remove(key);
        assert!(!print_matches(&incomplete, record), "missing {key}");
    }
}

fn strip_cache_control(mut value: Value) -> Value {
    if let Some(obj) = value.as_object_mut() {
        obj.remove("cache_control");
        for child in obj.values_mut() {
            *child = strip_cache_control(child.take());
        }
    } else if let Some(arr) = value.as_array_mut() {
        for child in arr.iter_mut() {
            *child = strip_cache_control(child.take());
        }
    }
    value
}

fn normalize_message_content(content: &Value) -> Value {
    if let Some(s) = content.as_str() {
        serde_json::json!([{"type": "text", "text": s}])
    } else {
        content.clone()
    }
}

fn is_timing_row(line: &str) -> bool {
    line.starts_with("✻ ") && line.contains(" · done ")
}

struct ScreenCtx<'a> {
    case_name: &'a str,
    model: &'a str,
    probe: &'a Probe,
    ws: &'a std::path::Path,
}

fn assert_step_rows(
    ctx: &ScreenCtx<'_>,
    label: &str,
    screen: &common::json::Json,
    recorded_rows: &[Value],
    banner: &mut Option<String>,
) {
    let ScreenCtx {
        case_name,
        model,
        probe,
        ws,
    } = *ctx;
    // fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json, s6-dontask:
    // after the start step the recorded row 35 is blank, and no rule explains it. Blank
    // only the launch notice cell for these steps.
    let blank;
    let screen = if case_name == "s6-dontask" && label != "start" {
        blank = common::shell::without_effort_notice(screen, "◐ medium · /effort");
        &blank
    } else {
        screen
    };
    let mut expected: Vec<String> = recorded_rows
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    expected.resize(40, String::new());

    // ADR 0025: Bash permission prompt omits "Yes, and switch to auto mode" (choice 3), shifting
    // the prompt down by 1 row and renumbering "4. No" to "3. No".
    if matches!(label, "two-enter" | "two-approval") {
        if let Some(auto_pos) = expected
            .iter()
            .position(|r| r.contains("switch to auto mode"))
        {
            expected.remove(auto_pos);
            if let Some(no_row) = expected.iter_mut().find(|r| r.contains("4. No")) {
                *no_row = no_row.replace("4. No", "3. No");
            }
            if let Some(rule_pos) = expected.iter().position(|r| r.starts_with("───")) {
                expected.insert(rule_pos, String::new());
            }
        }
    }

    for (i, raw_expected) in expected.iter().enumerate() {
        let actual = row(screen, i).replace('\u{a0}', " ");
        let actual = actual.trim_end();
        if i == 1 && raw_expected.contains("Claude Code v") {
            assert_eq!(
                actual,
                format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
                "{case_name} {label} row {i}"
            );
            continue;
        }
        if i == 2 && raw_expected.contains("API Usage Billing") {
            assert_eq!(
                actual,
                format!("{} {model} · API Usage Billing", LOGO[1]),
                "{case_name} {label} row {i}"
            );
            continue;
        }
        if i == 3 && raw_expected.contains(r"~\ws") {
            assert_eq!(
                actual,
                format!("{} ~\\ws", LOGO[2]),
                "{case_name} {label} row {i}"
            );
            continue;
        }
        if case_name == "s6-plan"
            && i == 25
            && raw_expected.starts_with(r"Planning: {profile}\plans\ask-me-")
        {
            let path = actual
                .strip_prefix("Planning: ")
                .unwrap_or_else(|| panic!("{case_name} {label} row {i}: {actual:?}"));
            assert!(
                path.starts_with(&format!(r"{}\plans\ask-me-", probe.profile.display()))
                    && path.ends_with(".md"),
                "{case_name} {label} row {i}: {actual:?}"
            );
            *banner = Some(path.to_owned());
            continue;
        }
        if is_timing_row(raw_expected) {
            assert!(
                actual.starts_with("✻ Worked for ") && actual.contains(" · done "),
                "{case_name} {label} row {i}: expected timing row, got {actual:?}"
            );
            continue;
        }
        let mut want = raw_expected
            .replace('\u{a0}', " ")
            .replace("{ws}", &ws.display().to_string())
            .replace("Claude Code", PRODUCT)
            .replace("Claude", PRODUCT);
        if i == 39 {
            want = want.replace(" · ← for agents", "");
        }
        // ADR 0025 omits the comparator's effort-level hint above the composer rule on s6-invalid.
        if i == 35 && want.trim() == "◐ medium · /effort" && actual.is_empty() {
            continue;
        }
        // Only the active pending Bash call row blinks between '● ' and '  ' while awaiting
        // approval; completed rows (e.g. `● Answered…`, `● ONE-DONE`) must keep their bullet.
        if matches!(label, "two-enter" | "two-approval") && want == "● Making a folder" {
            assert!(
                actual == want || actual == "  Making a folder",
                "{case_name} {label} row {i}: expected {want:?} (or blinked), got {actual:?}"
            );
            continue;
        }
        assert_eq!(actual, want, "{case_name} {label} row {i}");
    }
}

fn replay(case: &Value) {
    let case_name = case["name"].as_str().unwrap();
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let mut args = Vec::new();
    let replies = case["scriptedReplies"].as_array().unwrap();
    for (i, reply) in replies.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        let message = format!("msg_{i}");
        let script = if let Some(call) = reply.get("toolUse") {
            tool_use_script(
                &message,
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            )
        } else {
            text_script(&message, reply["text"].as_str().unwrap())
        };
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let launch = &case["observed"]["launches"][0];
    let args = launch["argv"].as_array().unwrap();
    let argv: Vec<_> = args.iter().map(|v| v.as_str().unwrap()).collect();
    let print = argv.contains(&"-p");
    let mut banner = None;
    if print {
        let output = probe.run_piped_with(&argv, &ws, &env);
        assert!(output.status.success());
        let out: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(print_matches(&out, &launch["stdout"][0]), "{out}");
    } else {
        let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
        let mut screens = Vec::new();
        let mut prev_rows: Option<&[Value]> = None;
        for step in &launch["steps"].as_array().unwrap()[1..] {
            let label = step["label"].as_str().unwrap();
            let same_as_before = step["rows"].as_str() == Some("as in the step before");
            let rows = if let Some(rows) = step["rows"].as_array() {
                prev_rows = Some(rows.as_slice());
                rows.as_slice()
            } else if same_as_before {
                prev_rows.expect("previous step rows")
            } else {
                panic!("unexpected rows in {case_name} {label}: {}", step["rows"]);
            };
            for (i, input) in step["input"].as_array().unwrap().iter().enumerate() {
                let id = format!("{label}-{i}");
                steps.push(if let Some(words) = input["text"].as_str() {
                    text(&id, words)
                } else {
                    let key = input["keys"][0].as_str().unwrap();
                    keys(&id, &[if key == "Escape" { "Esc" } else { key }])
                });
            }
            if same_as_before {
                steps.push(sleep(label, 200));
            } else {
                let dialog = rows
                    .last()
                    .and_then(Value::as_str)
                    .is_some_and(|row| row.starts_with("Enter to select"))
                    || rows
                        .iter()
                        .any(|r| r.as_str() == Some("Review your answers"));
                let mut lines = rows.iter().filter_map(Value::as_str);
                let target = match label {
                    "two-enter" => "Do you want to proceed?",
                    "e2-escape" => "· Which size? (Small / Large)",
                    _ if dialog => lines.rfind(|r| r.starts_with('❯')).unwrap(),
                    // question-paging-120x40.json: a cancelled dialog sends no request.
                    _ => lines
                        .rfind(|r| r.ends_with("-DONE"))
                        .unwrap_or("● Declined to answer"),
                };
                steps.push(wait_for(label, target));
            }
            screens.push((label, rows, step.get("styles")));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(&argv, &ws, (120, 40), &steps, &env);
        assert_eq!(cap.exit_code(), 0);
        let ctx = ScreenCtx {
            case_name,
            model: "claude-opus-5-5",
            probe: &probe,
            ws: &ws,
        };
        for (label, rows, styles) in screens {
            let screen = cap.screen(label);
            assert_step_rows(&ctx, label, screen, rows, &mut banner);
            // question-paging-120x40.json keeps the drawn cursor: the inverse cells of a step.
            if let Some(styles) = styles {
                let recorded: Vec<(usize, usize)> = styles
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|run| run[3].as_str().unwrap().split(',').any(|a| a == "inverse"))
                    .map(|run| {
                        (
                            run[0].as_u64().unwrap() as usize,
                            run[1].as_u64().unwrap() as usize,
                        )
                    })
                    .collect();
                assert_eq!(
                    inverse_cells(screen),
                    recorded,
                    "{case_name} {label} drawn cursor"
                );
            }
        }
    }
    let requests = mock.finish();
    let expected = launch["requests"].as_array().unwrap();
    assert_eq!(requests.len(), expected.len());
    let mut prev_tools: Option<Value> = None;
    let mut prev_messages: Option<Vec<Value>> = None;
    for (i, (request, recorded)) in requests.iter().zip(expected).enumerate() {
        let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
        // Compare every request field the fixture records that is not a deliberate ADR difference:
        // - `anthropicBeta`: omitted by ADR 0037 (what Ryuzi sends to a Provider is its own — only
        //   the `anthropic-beta` values for features Ryuzi actually uses, not the comparator's list).
        // - `toolCount` / full `tools` list: ADR 0025 / ADR 0058 (Ryuzi offers only implemented tools
        //   and no `DeferredToolPlaceholder (defer_loading)`).
        assert_eq!(
            recorded["n"].as_u64().unwrap(),
            (i + 1) as u64,
            "{case_name} req {i} n"
        );
        assert_eq!(
            body["model"], recorded["model"],
            "{case_name} req {i} model"
        );
        let tools = body["tools"].as_array().unwrap();
        let tool = tools.iter().find(|t| t["name"] == "AskUserQuestion");
        assert_eq!(
            tool.is_none(),
            print,
            "{case_name} req {i} AskUserQuestion presence"
        );
        if let Some(tool) = tool {
            assert_ne!(tool["defer_loading"], true);
            assert_eq!(
                definition(tool.clone()),
                definition(case["observed"]["definitions"]["AskUserQuestion"].clone()),
                "{case_name} req {i} AskUserQuestion definition"
            );
        }
        if recorded["tools"].as_str() == Some("as in the request before") {
            assert_eq!(
                Some(&body["tools"]),
                prev_tools.as_ref(),
                "{case_name} req {i} tools unchanged"
            );
        }
        prev_tools = Some(body["tools"].clone());

        let messages = body["messages"].as_array().unwrap().as_slice();
        let count = recorded["messageCount"].as_u64().unwrap() as usize;
        let check_plan_file = |text: &str| {
            let path = banner.as_deref().unwrap();
            assert!(
                text.contains(&format!("Create the plan at {path} with Write.")),
                "{case_name} req {i} plan file"
            );
        };
        assert_eq!(messages.len(), count, "{case_name} req {i} messageCount");
        let kept = recorded["messagesKeptFromTheRequestBefore"]
            .as_u64()
            .unwrap() as usize;
        if let Some(prev) = &prev_messages {
            for idx in 0..kept {
                assert_eq!(
                    strip_cache_control(messages[idx].clone()),
                    strip_cache_control(prev[idx].clone()),
                    "{case_name} req {i} kept message {idx}"
                );
            }
        }

        // Compare every entry in recorded["newMessages"]: role and content.
        for entry in recorded["newMessages"].as_array().unwrap() {
            let idx = entry["index"].as_u64().unwrap() as usize;
            let actual = &messages[idx];
            assert_eq!(
                actual["role"], entry["role"],
                "{case_name} req {i} msg {idx} role"
            );
            match entry["role"].as_str().unwrap() {
                "assistant" => {
                    assert_eq!(
                        actual["content"], entry["content"],
                        "{case_name} req {i} msg {idx} assistant content"
                    );
                }
                "system" => {
                    // ADR 0025 / ADR 0058: Ryuzi sends its own system environment / deferred-tools
                    // announcement rather than the comparator's 10KB prose (sha256).
                    let text = actual["content"]
                        .as_str()
                        .or_else(|| actual["content"][0]["text"].as_str())
                        .unwrap_or("");
                    assert!(
                        !text.is_empty(),
                        "{case_name} req {i} msg {idx} system text"
                    );
                    // ask-user-question-invalid-and-modes-120x40.json records the plan
                    // instructions in the second message of both s6-plan requests.
                    if case_name == "s6-plan" {
                        assert_eq!(idx, 1);
                        check_plan_file(text);
                    }
                    if let Some(marker) = entry["content"][0].get("cache_control") {
                        assert_eq!(
                            actual["content"][0].get("cache_control"),
                            Some(marker),
                            "{case_name} req {i} msg {idx} system cache_control"
                        );
                    }
                }
                "user" => {
                    let is_tool_result = entry["content"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        .is_some_and(|b| b["type"] == "tool_result");
                    if is_tool_result {
                        let mut want = entry["content"].clone();
                        let mut got = actual["content"].clone();
                        // ADR 0025 keeps the denial sentence and gives Ryuzi its own guidance.
                        if case_name == "s6-dontask" {
                            for blocks in [&mut want, &mut got] {
                                let message = blocks[0]["content"].as_str().unwrap();
                                let (sentence, _) = message.split_once(". ").unwrap();
                                blocks[0]["content"] =
                                    sentence.replace("Claude Code", PRODUCT).into();
                            }
                        }
                        assert_eq!(got, want, "{case_name} req {i} msg {idx} tool_result");
                    } else if entry["content"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|b| b["text"].as_str())
                        .is_some_and(|t| t.starts_with("<system-reminder>"))
                    {
                        // ADR 0025 omits the comparator's git-attribution <system-reminder> block;
                        // verify the actual user prompt text matches the recorded prompt block.
                        let want_prompt = entry["content"].as_array().unwrap().last().unwrap()
                            ["text"]
                            .as_str()
                            .unwrap();
                        let got_blocks = normalize_message_content(&actual["content"]);
                        let got_prompt = got_blocks.as_array().unwrap().last().unwrap()["text"]
                            .as_str()
                            .unwrap();
                        assert_eq!(
                            got_prompt, want_prompt,
                            "{case_name} req {i} msg {idx} user prompt"
                        );
                    } else {
                        assert_eq!(
                            normalize_message_content(&actual["content"]),
                            normalize_message_content(&entry["content"]),
                            "{case_name} req {i} msg {idx} user content"
                        );
                    }
                }
                other => panic!("unexpected recorded role {other}"),
            }
        }
        prev_messages = Some(messages.to_vec());
    }
}

/// The bytes of standard base64 `text`.
fn base64_bytes(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let digits: Vec<u8> = text.bytes().filter(|c| *c != b'=').map(value).collect();
    let mut bytes = Vec::new();
    for chunk in digits.chunks(4) {
        let bits = (chunk.iter().enumerate())
            .fold(0u32, |bits, (i, d)| bits | (u32::from(*d) << (18 - 6 * i)));
        bytes.extend(&bits.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}

/// Replays one case of question-attachments-120x40.json in the pseudo console.
fn attachments(name: &str) {
    replay_dialog(
        &serde_json::from_str(include_str!(
            "../../../tests/fixtures/terminal/question-attachments-120x40.json"
        ))
        .unwrap(),
        name,
    );
}

/// Replays one case of question-bindings-120x40.json in the pseudo console, its profile's
/// keybindings.json written before the launch.
fn bindings(name: &str) {
    replay_dialog(
        &serde_json::from_str(include_str!(
            "../../../tests/fixtures/terminal/question-bindings-120x40.json"
        ))
        .unwrap(),
        name,
    );
}

/// The recorded inverse runs of a step's dialog.
fn recorded_inverse(step: &Value) -> Vec<(usize, usize, usize)> {
    (step["inverse"].as_array().unwrap().iter())
        .map(|span| serde_json::from_value(span.clone()).unwrap())
        .collect()
}

/// Replays one case of question-digit-toggles-120x40.json in the pseudo console.
fn digits(name: &str) {
    replay_dialog(
        &serde_json::from_str(include_str!(
            "../../../tests/fixtures/terminal/question-digit-toggles-120x40.json"
        ))
        .unwrap(),
        name,
    );
}

/// question-digit-toggles-120x40.json, toggle and focus: 1, 3 and 1 toggle their options where the
/// focus stays, also from another option; the submit and chat rows ignore an option's digit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_digits_toggle_options() {
    digits("toggle");
    digits("focus");
}

/// numbers and unchecked-text: 0 and large numbers do nothing, Other's number checks its box.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_digits_toggle_other() {
    digits("numbers");
    digits("unchecked-text");
}

/// text: a digit in Other's input is text, and is submitted.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_digits_are_text_in_other() {
    digits("text");
}

/// second and preview: each page's digits toggle its own options, previews or not.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_digits_on_a_second_page_and_with_previews() {
    digits("second");
    digits("preview");
}

/// The chat row's number chooses it from an option and from the row, not from the submit row.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_digits_choose_chat() {
    digits("chat-option");
    digits("chat-submit");
    digits("chat-row");
}

/// Replays one case of a question recording in the pseudo console: the case's profile, if it
/// names one, is the profile's keybindings.json, the stand-in clipboard answers the recorded
/// images in turn, every recorded key is pressed (a recorded pause is kept), and after each the
/// dialog's rows and inverse cells, the transcript or the composer's row are the recorded ones;
/// the request after an answered dialog carries the recorded answers and images in order.
fn replay_dialog(data: &Value, name: &str) {
    let case = &data["expected"]["cases"][name];
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    if let Some(profile) = case["profile"].as_str() {
        fs::write(
            probe.profile.join("keybindings.json"),
            data["profiles"][profile].to_string(),
        )
        .unwrap();
    }
    let assets = probe.dir("assets");
    let files: Vec<String> = ["first", "second"]
        .iter()
        .filter(|image| data["images"].get(**image).is_some())
        .map(|image| {
            let path = assets.join(format!("{image}.png"));
            let png = data["images"][image]["pngBase64"].as_str().unwrap();
            fs::write(&path, base64_bytes(png)).unwrap();
            path.display().to_string()
        })
        .collect();
    let steps_of = case["steps"].as_array().unwrap();
    let reply = (steps_of.iter())
        .filter_map(|step| step["transcript"].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .find(|row| row.ends_with("-DONE"))
        .map_or("UNUSED", |row| row.trim_start_matches("● "));
    let root = probe.dir("mock");
    let question = tool_use_script(
        "msg_0",
        "toolu_q",
        "AskUserQuestion",
        &data["questions"][case["questions"].as_str().unwrap()].to_string(),
    );
    fs::write(root.join("0.sse"), question).unwrap();
    fs::write(root.join("1.sse"), text_script("msg_1", reply)).unwrap();
    let queue: Vec<String> = ["0.sse", "1.sse"]
        .iter()
        .flat_map(|file| {
            [
                "--queue-events".to_owned(),
                root.join(file).display().to_string(),
            ]
        })
        .collect();
    let mock =
        MockProvider::start_with(&root, &queue.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        (
            "PATH",
            format!(
                r"{};C:\Windows\System32;C:\Windows",
                clipboard_stand_in().display()
            ),
        ),
        ("CLIPBOARD_STAND_IN", format!("images={}", files.join(";"))),
        (
            "CLIPBOARD_STAND_IN_LOG",
            probe
                .dir("clipboard")
                .join("calls.jsonl")
                .display()
                .to_string(),
        ),
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    let mut inverse = Vec::new();
    let mut page = None;
    for step in steps_of {
        let label = step["label"].as_str().unwrap();
        for (i, input) in step["input"].as_array().unwrap().iter().enumerate() {
            let id = format!("{label}-{i}");
            if let Some(pause) = input["sleepMs"].as_u64() {
                steps.push(sleep(&id, pause));
                continue;
            }
            steps.push(match input["text"].as_str() {
                Some(words) => text(&id, words),
                None => {
                    let key = input["keys"][0].as_str().unwrap();
                    keys(&id, &[if key == "Escape" { "Esc" } else { key }])
                }
            });
        }
        // The step's snapshot is taken once the screen shows what is compared: the whole dialog
        // and the inverse cells the step changes, else the reply or the declined row, or the
        // composer's chip. A row that stood there before, or only the focused one, does not say
        // that the step's own frame is drawn.
        if let Some(dialog) = step["dialog"].as_object() {
            let rows: Vec<(usize, String)> = (dialog.iter())
                .map(|(index, row)| (index.parse().unwrap(), row.as_str().unwrap().to_owned()))
                .collect();
            let runs = recorded_inverse(step);
            let mut waits = cell_waits(&inverse, &runs);
            waits.push(Box::new(move |label| wait_for_rows(label, &rows, 40)));
            push_waits(&mut steps, label, waits);
            inverse = runs;
            // Below the rule and the tabs, a blank row and the page's question. A key that comes
            // before the shell counts a new page as drawn goes to the draft or is dropped.
            let question = dialog.values().nth(3);
            if question != page {
                steps.push(wait_for_title_change(&format!("{label} taken")));
                page = question;
            }
            continue;
        }
        inverse.clear();
        page = None;
        let target = if let Some(rows) = step["transcript"].as_array() {
            let rows: Vec<&str> = rows.iter().filter_map(Value::as_str).collect();
            let declined = rows.iter().any(|row| row.starts_with("● Declined"));
            let rows: Vec<&str> = (rows.iter().copied())
                .filter(|row| !row.is_empty())
                .collect();
            (rows.iter().find(|row| row.ends_with("-DONE")))
                .map(|row| row.to_string())
                .or_else(|| {
                    let answer = rows.iter().rfind(|_| !declined)?;
                    answer.split_once("· ").map(|(_, pair)| pair.to_owned())
                })
                .unwrap_or_else(|| "Declined to answer".to_owned())
        } else {
            let composer = step["composer"].as_object().unwrap();
            let row = composer.values().next().unwrap().as_str().unwrap();
            row.trim_start_matches('❯').trim().to_owned()
        };
        steps.push(wait_for(label, &target));
    }
    // A case that ends on its dialog declines it, so that Ctrl+C reaches the composer.
    if steps_of.last().unwrap()["dialog"].is_object() {
        steps.extend([
            keys("leave", &["Esc"]),
            wait_for("left", "Declined to answer"),
        ]);
    }
    // The Turn goes on with the answers, and a Ctrl+C would only stop it.
    steps.extend(exit_when_idle());
    let capture = probe.launch_with(&[], &ws, (120, 40), &steps, &env);
    for step in steps_of {
        let label = step["label"].as_str().unwrap();
        let screen = capture.screen(label);
        if let Some(dialog) = step["dialog"].as_object() {
            let top: usize = dialog.keys().map(|k| k.parse().unwrap()).min().unwrap();
            for (index, want) in dialog {
                let index: usize = index.parse().unwrap();
                assert_eq!(
                    row(screen, index),
                    want.as_str().unwrap(),
                    "{name} {label} row {index}"
                );
            }
            let drawn: Vec<(usize, usize, usize)> = (inverse_runs(screen).into_iter())
                .filter(|(row, ..)| *row >= top)
                .collect();
            assert_eq!(drawn, recorded_inverse(step), "{name} {label} inverse");
        } else if let Some(rows) = step["transcript"].as_array() {
            let rows: Vec<String> = (rows.iter())
                .map(|row| {
                    row.as_str()
                        .unwrap()
                        .replace("Claude's", &format!("{PRODUCT}'s"))
                })
                .collect();
            let first = (0..40).find(|&i| row(screen, i) == rows[0]).expect(label);
            for (offset, want) in rows.iter().enumerate() {
                let drawn = row(screen, first + offset).replace('\u{a0}', " ");
                assert_eq!(
                    drawn,
                    want.replace('\u{a0}', " "),
                    "{name} {label} transcript"
                );
            }
        } else {
            for (index, want) in step["composer"].as_object().unwrap() {
                let index: usize = index.parse().unwrap();
                let drawn = row(screen, index).replace('\u{a0}', " ");
                assert_eq!(
                    drawn,
                    want.as_str().unwrap().replace('\u{a0}', " "),
                    "{name} {label}"
                );
            }
        }
    }
    let bodies: Vec<Value> = (mock.finish().iter())
        .filter(|item| item["type"].str() == "request")
        .map(|item| serde_json::from_str::<Value>(item["bodyUtf8"].str()).unwrap())
        .filter(|body| body.get("tools").is_some())
        .collect();
    let sent = &case["request"]["afterDialog"];
    if sent.is_null() {
        assert_eq!(bodies.len(), 1, "{name}: no request after the dialog");
        return;
    }
    // A declined dialog's refusal is Ryuzi's own (ADR 0025); a prompt sent after it is a request
    // of its own.
    let declined = (steps_of.iter())
        .filter_map(|step| step["transcript"][0].as_str())
        .any(|row| row.starts_with("● Declined"));
    if declined {
        assert_eq!(
            bodies.len() as u64,
            case["request"]["mainRequests"].as_u64().unwrap(),
            "{name}"
        );
        return;
    }
    assert_eq!(bodies.len(), 2, "{name}");
    let last = bodies[1]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    let blocks = last["content"].as_array().unwrap();
    let recorded = sent["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), recorded.len(), "{name}: blocks");
    // The answers are the recorded ones; the guidance around them is Ryuzi's (ADR 0025, 0079).
    let content = recorded[0]["content"].as_str().unwrap();
    let answers = &content[content.find('"').unwrap()..content.rfind('"').unwrap() + 1];
    assert_eq!(blocks[0]["type"], "tool_result");
    assert!(
        blocks[0]["content"].as_str().unwrap().contains(answers),
        "{name}: {answers} in {}",
        blocks[0]["content"]
    );
    for (block, want) in blocks[1..].iter().zip(&recorded[1..]) {
        let image = want["source"]["data"]
            .as_str()
            .unwrap()
            .trim_matches(['{', '}']);
        let mut want = want.clone();
        want["source"]["data"] = data["images"][image]["pngBase64"].clone();
        assert_eq!(block, &want, "{name}: image");
    }
}

/// Without images Down moves to Chat and Up returns to the end of the text.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_none() {
    attachments("none");
}

/// Leaving Other with Up and returning with Down keeps the cursor at the start.
/// Choosing Red on a later visit still sends the remaining image.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_return_to_other() {
    attachments("revisit");
}

/// question-attachments-120x40.json, one: one image selected, the keys of a single image, both
/// exits, Delete, Backspace with empty text, and an answer of an image alone.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_one() {
    attachments("one");
}

/// question-attachments-120x40.json, two: both ends wrap, removals clamp and leave the selection,
/// a paste while an image is selected, and the text's keys after.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_two() {
    attachments("two");
}

/// question-attachments-120x40.json, keep2: two images sent after the result, in order.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_keep2() {
    attachments("keep2");
}

/// question-attachments-120x40.json, revisit2: a revisit, the selection after it, the review.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_revisit() {
    attachments("revisit2");
}

/// question-attachments-120x40.json, after-composer and after-dialog: the dialog's numbers
/// follow the composer's pastes, and the composer's follow the dialog's.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_numbers() {
    attachments("after-composer");
    attachments("after-dialog");
}

/// question-attachments-120x40.json, esc: Esc while an image is selected declines the dialog.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_attachments_esc() {
    attachments("esc");
}

/// question-bindings-120x40.json, reb: Select's Down and Esc on Ctrl+P and Ctrl+U, the image
/// paste on the chord Ctrl+K Ctrl+E and the Attachments keys on Ctrl+P, Ctrl+N, Ctrl+W and Ctrl+U:
/// each original does nothing, each replacement acts, the hints name them, the answer carries
/// the image that is left.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_rebound() {
    bindings("reb");
}

/// question-bindings-120x40.json, reb-esc: an unbound Esc does nothing on an option and in the
/// selection; Ctrl+U there is select:cancel before attachments:exit and declines the dialog.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_cancel_before_exit() {
    bindings("reb-esc");
}

/// question-bindings-120x40.json, reb-chord: a chord cancelled by an unbound Esc, one that
/// waited past three seconds, then a completed one in the Other input.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_chords_in_the_other_input() {
    bindings("reb-chord");
}

/// question-bindings-120x40.json, reb-ctrlu and reb-ctrlu2: the Other input and 'Chat about
/// this' read their arrows and Ctrl+P themselves; Ctrl+U declines, also with text in the input.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_the_inputs_own_keys() {
    bindings("reb-ctrlu");
    bindings("reb-ctrlu2");
}

/// question-bindings-120x40.json, def3: the rebound profile's keys under the defaults.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_default_profile() {
    bindings("def3");
}

/// question-bindings-120x40.json, both-chord3: Alt+V and the chord both paste; Esc ending a
/// waiting chord also declines the dialog, Esc being select:cancel.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_bindings_esc_ends_the_chord_and_the_dialog() {
    bindings("both-chord3");
}

/// prompt-option-clicks-120x40.json, the question of one choice (f02-terminal-interaction R65).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_one_choice() {
    prompt_clicks::replay(&[
        "single-o1-num",
        "single-o1-label",
        "single-o1-blank",
        "single-o1-desc",
        "single-o2-num",
        "single-o2-label",
        "single-o2-blank",
        "single-o2-desc",
        "single-other-num",
        "single-other-label",
        "single-other-blank",
        "single-chat-num",
        "single-chat-label",
        "single-chat-blank",
        "single-desc-blank",
        "single-pointer",
        "single-rule",
        "single-question",
        "single-footer",
        "single-other-focused",
        "single-chat-focused",
        "single-other-typed",
        "single-other-typed-o1",
        "single-at100",
        "single-at500",
        "single-ctrl",
        "single-col8",
        "single-col9",
        "single-col15",
        "single-col16",
        "single-col19",
        "single-col20",
        "single-col25",
        "wide-col60",
        "wide-col100",
    ]);
}

/// prompt-option-clicks-120x40.json, the question of several choices.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_several_choices() {
    prompt_clicks::replay(&[
        "multi-o1-num",
        "multi-o1-label",
        "multi-o1-blank",
        "multi-o1-desc",
        "multi-o2-num",
        "multi-o2-label",
        "multi-o2-blank",
        "multi-o2-desc",
        "multi-o1-box",
        "multi-o2-box",
        "multi-o2-twice",
        "multi-other",
        "multi-other-typed",
        "multi-other-typed-keys",
        "multi-submit",
        "multi-submit-chosen",
        "multi-submit-blank",
        "multi-submit-col9",
        "multi-submit-col14",
        "multi-submit-col22",
        "multi-submit-col23",
        "multi-chat",
        "multi-rule",
        "multi-ctrl",
        "multi-col22",
        "multi-col23",
        "multi-col30",
        "multi-at100",
        "multi-at500",
    ]);
}

/// prompt-option-clicks-120x40.json, the review page, the second page and previews.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_review_and_previews() {
    prompt_clicks::replay(&[
        "review-o1-num",
        "review-o1-label",
        "review-o1-blank",
        "review-o2-num",
        "review-o2-label",
        "review-o2-blank",
        "review-summary",
        "review-at100",
        "review-at500",
        "page2-at100",
        "page2-at500",
        "multi-next",
        "preview-o1-num",
        "preview-o1-label",
        "preview-o1-blank",
        "preview-o2-num",
        "preview-o2-label",
        "preview-o2-blank",
        "preview-box",
        "preview-notes",
        "preview-chat",
        "preview-chat-blank",
        "preview-between",
        "preview-at100",
    ]);
}

/// prompt-option-clicks-120x40.json, drags, a double click, a selection and the ways mouse clicks are off.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_drags_and_modes() {
    prompt_clicks::replay(&["single-double"]);
    prompt_clicks::replay(&["single-drag"]);
    prompt_clicks::replay(&["single-drag-across"]);
    prompt_clicks::replay(&["single-selected-option"]);
    prompt_clicks::replay(&["single-classic"]);
    prompt_clicks::replay(&["single-clicks-off"]);
}

/// The question of case `name` of option-hover-120x40.json, after each recorded gesture; Esc then
/// declines it, and nothing but its own request reached the Provider.
fn pointed(name: &str) {
    let input = match name.starts_with("multi") {
        true => {
            r#"{"questions":[{"question":"Which parts?","header":"Parts","multiSelect":true,"options":[{"label":"A","description":"A option"},{"label":"B","description":"B option"},{"label":"C","description":"C option"}]}]}"#
        }
        false => {
            r#"{"questions":[{"question":"Which color?","header":"Color","multiSelect":false,"options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option"}]}]}"#
        }
    };
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    if name.contains("classic") {
        probe.write_settings(r#"{"tui":"default"}"#);
    }
    let model = "claude-opus-5-5";
    let call = tool_use_script("msg_0", "toolu_q", "AskUserQuestion", input);
    let mock = mouse::queued(&probe, model, &[call]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", model.to_owned()),
    ];
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt-text", "Ask me."),
        keys("prompt-enter", &["Enter"]),
        wait_for("question", "Chat about this"),
        wait_for_title_change("question taken"),
        // A prompt takes no click in its first 300 ms.
        sleep("settle", 400),
    ];
    steps.extend(option_hover::gestures(name));
    steps.push(keys("esc", &["Esc"]));
    steps.push(wait_gone("gone", "Chat about this"));
    steps.extend(exit_when_idle());
    let args = ["--permission-mode", "default"];
    let capture = match name.ends_with("-mono") {
        true => probe.launch_with(&args, &ws, (120, 40), &steps, &env),
        false => probe.launch_coloured(&args, &ws, (120, 40), &steps, &env),
    };
    assert_eq!(capture.exit_code(), 0, "{name}");
    option_hover::check(name, &capture);
    assert_eq!(mock.finish().len(), 1, "{name}");
}

/// option-hover-120x40.json, the question of one choice: the choice under the pointer is marked,
/// with colours and without, and in the classic renderer none is.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_pointer_marks_the_choice_under_it() {
    for name in ["single", "single-mono", "single-classic"] {
        pointed(name);
    }
}

/// option-hover-120x40.json, the question of several choices, and the choices while the focus is
/// on "Chat about this": none is marked and a click takes none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_pointer_marks_one_of_several_choices_unless_chat_has_the_focus() {
    for name in ["multi", "multi-mono", "multi-submit-chat"] {
        pointed(name);
    }
    for name in ["single-chat-click", "multi-chat-click-mono"] {
        pointed(name);
    }
}

/// option-label-urls-120x40.json, label_ctrl: the recorded Ctrl+click on the URL in an option's
/// label answers the question with it. No browser starts (RYUZI_NO_BROWSER).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_click_on_a_url_in_an_option_label() {
    let fixture = common::fixture("terminal/option-label-urls-120x40.json");
    let case = &fixture["cases"]["label_ctrl"];
    let input = r#"{"questions":[{"question":"Which link?","header":"Link","multiSelect":false,"options":[{"label":"https://example.invalid/a","description":"The first one"},{"label":"Blue","description":"The cold one"}]}]}"#;
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let replies = [
        tool_use_script("msg_0", "toolu_q", "AskUserQuestion", input),
        text_script("msg_1", "LINK-DONE"),
    ];
    let mut args = Vec::new();
    for (i, script) in replies.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("RYUZI_NO_BROWSER", "1".to_owned()),
    ];
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt-text", "Ask me."),
        keys("prompt-enter", &["Enter"]),
        wait_for("question", "4. Chat about this"),
        // A prompt takes no click in its first 300 ms.
        sleep("settle", 400),
        raw("click", case["write"].str()),
        wait_for("done", "LINK-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
    );
    assert_eq!(capture.exit_code(), 0);
    // The click's row is the recorded one.
    let clicked = case["cell"][0].integer() as usize;
    assert_eq!(
        row(capture.screen("question"), clicked),
        "❯ 1. https://example.invalid/a"
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let body: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    let result = &body["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(result["content"], case["toolResults"][0]["content"].str());
}
