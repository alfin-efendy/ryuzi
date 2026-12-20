//! The 120x40 AskUserQuestion recordings, through the shell, recording Provider and journal.
use super::*;
use serde_json::Value;

fn three() -> Value {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    data["cases"][0]["observed"]["launches"][0].clone()
}

fn stopped() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-stopped-120x40.json"
    ))
    .unwrap()
}

fn call(case: &Value) -> Content {
    let tool = &case["scriptedReplies"][0]["toolUse"];
    tool_call(
        tool["id"].as_str().unwrap(),
        tool["name"].as_str().unwrap(),
        tool["input"].clone(),
    )
}

fn start<'a>(boot: &'a mut Boot, case: &Value) -> (Shell<'a>, Arc<Recording>, WaitingJournal) {
    let mut turns = vec![vec![call(case)]];
    for reply in &case["scriptedReplies"].as_array().unwrap()[1..] {
        turns.push(text(reply["text"].as_str().unwrap()));
    }
    let provider = anthropic().turns(turns).shared();
    let (mut shell, _) = tool_shell_with(
        boot,
        provider.clone(),
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    let steps = &case["observed"]["launches"][0]["steps"];
    let prompt = if steps[0]["label"] == "start" {
        let mut expected = rows(&steps[0]);
        // The recording Provider has no effort levels and hence no launch notice.
        expected[35].clear();
        check(&shell, &expected, "start");
        steps[1]["input"][0]["text"].as_str().unwrap()
    } else {
        "Ask me."
    };
    shell.enter(prompt);
    shell.wait(|s| s.conversation.modal() || !s.conversation.busy());
    assert_eq!(provider.requests()[0].messages, [user("Ask me.")]);
    (shell, provider, journal)
}

fn pending(case: &Value, provider: &Recording, saved: &WaitingJournal) {
    assert_eq!(provider.requests().len(), 1);
    assert_eq!(
        journal::history(&saved.records.lock().unwrap()),
        [user("Ask me."), Message::AssistantBlocks(vec![call(case)])]
    );
}

fn rows(step: &Value) -> Vec<String> {
    let mut rows: Vec<_> = step["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_owned())
        .collect();
    rows.resize(HEIGHT, String::new());
    rows
}

fn overlay(rows: &mut [String], step: &Value) {
    for (index, value) in step["rows"].as_object().unwrap() {
        rows[index.parse::<usize>().unwrap()] = value
            .as_str()
            .unwrap()
            .replace("{ruleFullWidth}", &"─".repeat(WIDTH));
    }
}

// The header depends on the test Provider and workspace. Check every row below it.
fn check(shell: &Shell, expected: &[String], label: &str) {
    let actual = shell.screen();
    let editor = composer::editor_name();
    for i in 5..HEIGHT {
        let want = expected[i]
            .replace("Claude", "Ryuzi")
            .replace(" · ← for agents", "")
            .replace("Python.exe", &editor)
            .replace("Notepad", &editor);
        if want.starts_with("✻ ") && want.contains(" · done ") {
            assert!(actual[i].starts_with("✻ Worked for ") && actual[i].contains(" · done "));
        } else if i == 37 && want == "❯" {
            assert_eq!(actual[i], "❯\u{a0}", "{label} row {i}");
        } else {
            assert_eq!(actual[i], want, "{label} row {i}");
        }
    }
}

fn press(shell: &mut Shell, keys: &Value) {
    for key in keys.as_array().unwrap() {
        shell.key(match key.as_str().unwrap() {
            "Enter" => Key::Enter,
            "Space" => Key::Char(' '),
            "Down" => Key::Down,
            "Right" => Key::Right,
            "Left" => Key::Left,
            "Tab" => Key::Tab,
            "Shift+Tab" => Key::BackTab,
            "Escape" => Key::Esc,
            digit if digit.len() == 1 => Key::Char(digit.chars().next().unwrap()),
            other => panic!("unexpected key {other}"),
        });
        if shell.conversation.undrawn_prompt() {
            shell.screen();
            shell.conversation.drawn();
        }
    }
}

#[test]
fn question_other_navigation() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-other-navigation-120x40.json"
    ))
    .unwrap();
    let base = three();
    let cases = data["cases"].as_array().unwrap();
    let common = &cases[0]["observed"]["launches"][0]["steps"];
    for case in cases {
        let mut boot = Boot::default();
        let (mut shell, provider, saved) = start(&mut boot, case);
        let steps = &case["observed"]["launches"][0]["steps"];
        let mut expected = rows(&base["steps"][1]);
        for i in 0..5 {
            if i > 0 {
                press(&mut shell, &steps[i]["input"]["keys"]);
            }
            match i {
                1 => expected = rows(&base["steps"][2]),
                2 | 3 => overlay(&mut expected, &common[i]),
                4 if steps[i]["rows"].is_object() => overlay(&mut expected, &steps[i]),
                _ => {}
            }
            check(&shell, &expected, case["name"].as_str().unwrap());
            if let Some(spans) = steps[i]["inverse"].as_array() {
                let mut cells = Vec::new();
                for span in spans {
                    let [row, first, end]: [usize; 3] =
                        serde_json::from_value(span.clone()).unwrap();
                    cells.extend((first..end).map(|col| (row, col)));
                }
                assert_eq!(shell.inverse(), cells);
            }
        }
        pending(case, &provider, &saved);
    }
}

#[test]
fn question_edit_ctrlg() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json"
    ))
    .unwrap();
    let dialog = rows(&stopped()["cases"][1]["observed"]["launches"][0]["steps"][1]);
    for case in data["cases"].as_array().unwrap() {
        let mut boot = Boot::default();
        let (mut shell, provider, saved) = start(&mut boot, case);
        check(&shell, &dialog, "dialog");
        press(&mut shell, &case["steps"][1]["input"]["keys"]);
        let mut expected = dialog.clone();
        overlay(&mut expected, &case["steps"][1]);
        check(&shell, &expected, "before-ctrlg");
        let effects = shell.key(Key::CtrlG);
        if case["expect"]["editorCalls"].as_array().unwrap().is_empty() {
            assert!(effects.is_empty());
        } else {
            assert_eq!(effects, [Effect::EditDraft]);
        }
        check(&shell, &expected, "after-ctrlg");
        pending(case, &provider, &saved);
    }
}

#[test]
fn question_preview_notes() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-preview-notes-120x40.json"
    ))
    .unwrap();
    let case = &data["cases"][0];
    let mut boot = Boot::default();
    // Check the initial exchange and preservation of the complete call, including both
    // Markdown inputs. The dialog's keys are replayed in terminal_questions.rs (question_preview_*).
    let (_, provider, saved) = start(&mut boot, case);
    assert!(provider.requests()[0]
        .tools
        .iter()
        .any(|t| t.name == "AskUserQuestion"));
    let launch = &case["observed"]["launches"][0];
    let recorded = &launch["requests"][1]["newMessages"][1]["content"][0];
    let expected = tool_call(
        recorded["id"].as_str().unwrap(),
        recorded["name"].as_str().unwrap(),
        recorded["input"].clone(),
    );
    assert_eq!(
        journal::history(&saved.records.lock().unwrap())[..2],
        [user("Ask me."), Message::AssistantBlocks(vec![expected])]
    );
}

fn result_block(launch: &Value) -> &Value {
    &launch["requests"][1]["newMessages"][2]["content"][0]
}

#[test]
fn question_stopped() {
    for case in stopped()["cases"].as_array().unwrap() {
        let mut boot = Boot::default();
        let (mut shell, provider, saved) = start(&mut boot, case);
        let launch = &case["observed"]["launches"][0];
        let block = result_block(launch);
        let result = ToolResult::not_run(
            block["tool_use_id"].as_str().unwrap(),
            block["content"].as_str().unwrap(),
        );
        let mut expected = vec![user("Ask me."), Message::AssistantBlocks(vec![call(case)])];
        let mut screen = Vec::new();
        for step in &launch["steps"].as_array().unwrap()[1..] {
            let label = step["label"].as_str().unwrap();
            match label {
                "e-dialog" | "c-dialog" | "c-end" => {}
                "e-fresh" | "c-fresh" => {
                    let prompt = step["input"][0]["text"].as_str().unwrap();
                    shell.prompt(prompt);
                    expected.push(user(prompt));
                    let requests = provider.requests();
                    assert_eq!(requests.len(), launch["requests"].as_array().unwrap().len());
                    assert_eq!(requests.last().unwrap().messages, expected);
                    let reply = case["scriptedReplies"][requests.len() - 1]["text"]
                        .as_str()
                        .unwrap();
                    expected.push(Message::AssistantBlocks(text(reply)));
                }
                _ => press(&mut shell, &step["input"][0]["keys"]),
            }
            if matches!(label, "e2-escape" | "c-enter") {
                assert!(!shell.conversation.modal());
                shell.wait(|s| !s.conversation.busy());
                let mut blocks = vec![Content::ToolResult(result.clone())];
                if label == "e2-escape" {
                    assert_eq!(provider.requests().len(), 1);
                    let marker = &launch["requests"][1]["newMessages"][2]["content"][1]["text"];
                    blocks.push(Content::Text(marker.as_str().unwrap().into()));
                    expected.push(Message::UserBlocks(blocks));
                } else {
                    expected.push(Message::UserBlocks(blocks));
                    assert_eq!(provider.requests().len(), 2);
                    assert_eq!(provider.requests()[1].messages, expected);
                    expected.push(Message::AssistantBlocks(text("CHAT-DONE")));
                }
            }
            if step["rows"].is_array() {
                screen = rows(step);
            }
            check(&shell, &screen, label);
            let mut history = expected.clone();
            if let Some(Message::UserBlocks(blocks)) = history.get_mut(2) {
                if let Some(Content::Text(marker)) = blocks.get_mut(1) {
                    *marker = marker.trim_end().into();
                }
            }
            assert_eq!(
                journal::history(&saved.records.lock().unwrap()),
                history,
                "{label}"
            );
        }
    }
}

#[test]
fn question_digits() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/ask-user-question-digits-120x40.json"
    ))
    .unwrap();
    let base = three();
    for case in data["cases"].as_array().unwrap() {
        let mut boot = Boot::default();
        let (mut shell, provider, saved) = start(&mut boot, case);
        let label = case["name"].as_str().unwrap();
        let steps = &case["steps"];
        let review = label.starts_with("review");
        let mut screen = rows(&base["steps"][1]);
        check(&shell, &screen, label);
        if review {
            for (i, key) in steps[0]["input"]["keys"].as_array().unwrap()[1..]
                .iter()
                .enumerate()
            {
                press(&mut shell, &serde_json::json!([key]));
                screen = rows(&base["steps"][i + 2]);
                check(&shell, &screen, label);
            }
        }
        press(&mut shell, &steps[1]["input"]["keys"]);
        match label {
            "q-digit-1" | "q-digit-2" => {
                check(&shell, &rows(&base["steps"][2]), label);
                pending(case, &provider, &saved);
                // The two destinations look identical. Revisit to check the chosen label.
                shell.key(Key::Left);
                let (row, choice) = match label {
                    "q-digit-1" => (28, "❯ 1. Red ✔"),
                    _ => (30, "❯ 2. Blue ✔"),
                };
                assert_eq!(shell.screen()[row], choice);
                continue;
            }
            "q-digit-3" => {
                overlay(&mut screen, &steps[1]);
                check(&shell, &screen, label);
                pending(case, &provider, &saved);
                continue;
            }
            "review-digit-1" => screen = rows(&base["steps"][9]),
            "review-digit-2" | "q-digit-4" => {
                screen[7..].fill(String::new());
                overlay(&mut screen, &steps[1]);
            }
            _ => panic!("{label}"),
        }
        assert!(!shell.conversation.modal(), "{label}");
        shell.wait(|s| !s.conversation.busy());
        check(&shell, &screen, label);
        let id = case["scriptedReplies"][0]["toolUse"]["id"]
            .as_str()
            .unwrap();
        let mut expected = vec![user("Ask me."), Message::AssistantBlocks(vec![call(case)])];
        if label == "review-digit-2" {
            assert_eq!(provider.requests().len(), 1);
            expected.push(Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run(id, REJECTION)),
                Content::Text("[Request interrupted by user for tool use]".into()),
            ]));
        } else {
            let result = if review {
                ToolResult::ran(id, result_block(&base)["content"].as_str().unwrap(), None)
            } else {
                // Digits abbreviates the guidance. Stopped records the same Chat text in full.
                let chat = &stopped()["cases"][1]["observed"]["launches"][0];
                let one = result_block(chat)["content"].as_str().unwrap();
                let all = format!("{one}\n- \"Which parts?\"\n  (No answer provided)\n- \"Which size?\"\n  (No answer provided)");
                assert_eq!(all.chars().count(), 607);
                ToolResult::not_run(id, all)
            };
            expected.push(Message::UserBlocks(vec![Content::ToolResult(result)]));
            assert_eq!(provider.requests().len(), 2);
            assert_eq!(provider.requests()[1].messages, expected);
            expected.push(Message::AssistantBlocks(text("MULTI-DONE")));
        }
        assert_eq!(journal::history(&saved.records.lock().unwrap()), expected);
    }
}

/// The question dialog's Other input takes the Attachments keys through the key table
/// (chunk-z0vtgbmd.js, the Attachments bindings; tests/fixtures/terminal/question-attachments-120x40.json):
/// Down selects the last image, Right wraps, Tab does nothing, Delete removes the selected image,
/// Up leaves the selection, Backspace with empty text removes the last image, and Esc while an
/// image is selected declines the dialog without a request.
#[test]
fn question_attachments_keys_go_through_the_key_table() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/question-attachments-120x40.json"
    ))
    .unwrap();
    let case = serde_json::json!({
        "scriptedReplies": [
            {"toolUse": {"id": "toolu_q", "name": "AskUserQuestion", "input": fixture["questions"]["color"]}},
            {"text": "DONE"}
        ],
        "observed": {"launches": [{"steps": [{"label": "dialog"}]}]}
    });
    let image = |name: &str| crate::domain::action::Image {
        media_type: "image/png".into(),
        data: fixture["images"][name]["pngBase64"]
            .as_str()
            .unwrap()
            .into(),
    };
    let step = |case: &str, label: &str| {
        let steps = fixture["expected"]["cases"][case]["steps"]
            .as_array()
            .unwrap();
        steps.iter().find(|s| s["label"] == label).unwrap().clone()
    };
    let row = |case: &str, label: &str, row: usize| {
        step(case, label)["dialog"][row.to_string()]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let chip = |shell: &Shell| -> Vec<(usize, usize)> {
        shell
            .inverse()
            .into_iter()
            .filter(|(r, _)| *r == 35)
            .collect()
    };
    let cells = |first: usize| (first..first + 10).map(|c| (35, c)).collect::<Vec<_>>();
    let mut boot = Boot::default();
    let (mut shell, provider, _saved) = start(&mut boot, &case);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.conversation.paste_question_image(1, image("first"));
    shell.conversation.paste_question_image(2, image("second"));
    assert_eq!(shell.screen()[35], row("tab", "paste-2", 35));
    shell.key(Key::Down);
    assert_eq!(shell.screen()[35], row("tab", "select", 35));
    assert_eq!(chip(&shell), cells(16));
    shell.key(Key::Right);
    assert_eq!(chip(&shell), cells(5), "next wraps");
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[35], row("tab", "tab", 35));
    assert_eq!(chip(&shell), cells(5), "Tab does nothing");
    shell.key(Key::Delete);
    assert_eq!(shell.screen()[35], row("revisit", "bs-first", 35));
    assert_eq!(chip(&shell), cells(5));
    shell.key(Key::Up);
    assert_eq!(shell.screen()[35], row("revisit", "up-exit", 35));
    assert!(chip(&shell).is_empty());
    shell.key(Key::Backspace);
    assert_eq!(shell.screen()[34], row("one", "bs-direct", 34));
    assert_eq!(shell.screen()[35], row("one", "bs-direct", 35));
    shell.conversation.paste_question_image(3, image("second"));
    shell.key(Key::Down);
    shell.key(Key::Esc);
    let declined = step("esc", "esc")["transcript"][0]
        .as_str()
        .unwrap()
        .replace("Claude", "Ryuzi");
    assert!(shell.screen().contains(&declined));
    assert_eq!(provider.requests().len(), 1);
}
