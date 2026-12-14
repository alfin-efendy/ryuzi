//! P52. Replay the recorded questions and inspect the request after each answer.
#![cfg(windows)]

mod common;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, row, text, wait_for, Probe, PRODUCT, VERSION};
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
        let path = format!("fixtures/authorization/ask-user-question-{fixture}.json");
        let data: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for case in data["cases"].as_array().unwrap() {
            match case["name"].as_str().unwrap() {
                // The CLI refuses interactive bypass. Exercise that decision in tools.rs.
                "s6-bypass" => continue,
                // Escape on page two waits for the item that builds several questions.
                "s3-escape" => continue,
                "s6-plan" => continue, // Replayed separately below.
                _ => replay(case),
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn question_plan_banner() {
    let data: Value = serde_json::from_str(include_str!(
        "../fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json"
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
        "../fixtures/authorization/ask-user-question-print.json"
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
        "../fixtures/authorization/ask-user-question-print.json"
    ))
    .unwrap();
    let record = &data["cases"][0]["observed"]["launches"][0]["stdout"][0];
    for key in record.as_object().unwrap().keys() {
        let mut incomplete = record.clone();
        incomplete.as_object_mut().unwrap().remove(key);
        assert!(!print_matches(&incomplete, record), "missing {key}");
    }
}

fn replay(case: &Value) {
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
        for step in &launch["steps"].as_array().unwrap()[1..] {
            let label = step["label"].as_str().unwrap();
            let Some(rows) = step["rows"].as_array() else {
                continue;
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
            let dialog = rows[39].as_str().unwrap().starts_with("Enter to select");
            let mut lines = rows.iter().filter_map(Value::as_str);
            let target = match label {
                "two-enter" => "Do you want to proceed?",
                _ if dialog => lines.rfind(|r| r.starts_with('❯')).unwrap(),
                _ => lines.rfind(|r| r.ends_with("-DONE")).unwrap(),
            };
            steps.push(wait_for(label, target));
            screens.push((label, rows, dialog));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(&argv, &ws, (120, 40), &steps, &env);
        assert_eq!(cap.exit_code(), 0);
        for (label, rows, dialog) in screens {
            if dialog && case["name"] == "s6-plan" {
                assert_eq!(row(cap.screen(label), 24), rows[24].as_str().unwrap());
                assert!(rows[25]
                    .as_str()
                    .unwrap()
                    .starts_with(r"Planning: {profile}\plans\ask-me-"));
                let line = row(cap.screen(label), 25);
                let path = line.strip_prefix("Planning: ").unwrap();
                assert!(path.starts_with(&format!(r"{}\plans\ask-me-", probe.profile.display())));
                banner = Some(path.to_owned());
            }
            for (i, expected) in rows.iter().enumerate() {
                let expected = expected
                    .as_str()
                    .unwrap()
                    .replace("Claude Code", PRODUCT)
                    .replace("Claude", PRODUCT);
                if (dialog && i >= 26)
                    || expected.contains("questions:")
                    || expected.contains("· Which")
                    || expected.contains("Invalid tool parameters")
                    || expected.contains("Permission to use")
                {
                    assert_eq!(row(cap.screen(label), i), expected, "{label} row {i}");
                }
            }
        }
    }
    let requests = mock.finish();
    let expected = launch["requests"].as_array().unwrap();
    assert_eq!(requests.len(), expected.len());
    for (i, (request, recorded)) in requests.iter().zip(expected).enumerate() {
        let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
        let tools = body["tools"].as_array().unwrap();
        let tool = tools.iter().find(|t| t["name"] == "AskUserQuestion");
        assert_eq!(tool.is_none(), print);
        if let Some(tool) = tool {
            assert_ne!(tool["defer_loading"], true);
            if i == 0 {
                assert_eq!(
                    definition(tool.clone()),
                    definition(case["observed"]["definitions"]["AskUserQuestion"].clone())
                );
            }
        }
        let last = recorded["newMessages"].as_array().unwrap().last().unwrap();
        if last["content"][0]["type"] == "tool_result" {
            let messages = body["messages"].as_array().unwrap();
            let mut want = last["content"].clone();
            // Plan mode appends the Session's plan reminder after the result.
            let messages = if case["name"] == "s6-plan" {
                let (reminder, prior) = messages.split_last().unwrap();
                assert_eq!(reminder["role"], "system");
                let path = banner.as_deref().unwrap();
                assert!(reminder["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("Create the plan at {path} with Write.")));
                // turn-keys-120x40.json, s-write-plan: the reminder now comes last.
                let marker = want[0]
                    .as_object_mut()
                    .unwrap()
                    .remove("cache_control")
                    .unwrap();
                assert_eq!(reminder["content"][0]["cache_control"], marker);
                prior
            } else {
                messages
            };
            let mut actual = messages.last().unwrap()["content"].clone();
            // ADR 0025 keeps the denial sentence and gives Ryuzi its own guidance.
            if case["name"] == "s6-dontask" {
                for blocks in [&mut want, &mut actual] {
                    let message = blocks[0]["content"].as_str().unwrap();
                    let (sentence, _) = message.split_once(". ").unwrap();
                    blocks[0]["content"] = sentence.replace("Claude Code", PRODUCT).into();
                }
            }
            assert_eq!(actual, want);
        }
    }
}
