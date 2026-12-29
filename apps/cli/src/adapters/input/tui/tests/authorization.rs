//! Permission prompts in fixtures/authorization, with an in-memory workspace.
use super::*;
use serde_json::Value;

#[track_caller]
pub(super) fn rows(shell: &Shell, expected: &Value) {
    let screen = shell.screen();
    for (index, row) in expected.as_object().unwrap() {
        let i = index.parse::<usize>().unwrap();
        let want = row
            .as_str()
            .unwrap()
            .replace(" · ← for agents", "")
            .replace("Claude", "Ryuzi");
        if want.ends_with("ctrl+g to edit in Notepad") {
            let hint = format!("ctrl+g to edit in {}", composer::editor_name());
            assert_eq!(screen[i], format!("{hint:>118}"));
        } else if shell.conversation.busy() && want.starts_with("● ") {
            assert_blinking(&screen[i], want.strip_prefix("● ").unwrap());
        } else {
            assert_eq!(screen[i], want, "row {i}");
        }
    }
}

#[test]
fn keys_before_question() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/keys-before-question-120x40.json"
    ))
    .unwrap();
    let screens = &fixture["screens"];
    let path = r"D:\p\ws\race.txt";
    let question = file_prompt(
        "Create file",
        "race.txt",
        &["  1 RACE_FILE"],
        "Do you want to create race.txt?",
        &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
        0,
    );
    for case in fixture["cases"].as_array().unwrap() {
        let scripts = &case["provider"]["scripts"];
        let id = scripts[0]["id"].as_str().unwrap();
        let call = write_call(id, path, "RACE_FILE\n");
        for run in case["runs"].as_array().unwrap() {
            let mut boot = Boot::default();
            let turns = vec![vec![call.clone()], text("RACE_DONE"), text("RACE_EXTRA")];
            let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
            let outcome = run["outcome"].as_str().unwrap();
            let steps = &screens[outcome];
            shell.enter("PROMPT_RACE");
            if run["beforeKey"] == "busy" {
                rows(&shell, &screens["busy"]["rows"]);
            }
            // Only digit1-pre is known to have arrived during the hold. The capture
            // clock doesn't establish when the other keys were handled.
            // Far enough ahead that no hold ends on the test's own clock.
            let later = Instant::now() + HANGS;
            if outcome == "draft" {
                shell.input(Input::Key(Key::Char('1')), later, WIDTH, HEIGHT);
                shell.take_until(|s| s.conversation.question_waits(Instant::now()));
                rows(&shell, &steps["KEY_SENT"]);
                shell.tick(later + Duration::from_millis(1500));
                shell.conversation.drawn();
            }
            shell.wait(|s| s.conversation.panel(WIDTH).is_some());
            let check_question = |s: &Shell| {
                rows(s, &screens["question"]["rows"]);
                assert_eq!(s.screen()[26..], question);
            };
            check_question(&shell);
            let input = &run["input"];
            if let Some(paste) = input["paste"].as_str() {
                shell.input(Input::Paste(paste.into()), Instant::now(), WIDTH, HEIGHT);
            } else if let Some(text) = input["text"].as_str() {
                for c in text.chars() {
                    shell.key(if c == '\n' {
                        Key::Newline
                    } else {
                        Key::Char(c)
                    });
                }
            } else if outcome != "draft" {
                shell.key(match input["keys"][0].as_str().unwrap() {
                    "1" => Key::Char('1'),
                    "Enter" => Key::Enter,
                    "Escape" => Key::Esc,
                    other => panic!("{other}"),
                });
            }
            if matches!(outcome, "draft" | "bracketed") {
                check_question(&shell);
                assert_eq!(record.provider.requests().len(), 1);
            } else {
                shell.wait(|s| !s.conversation.busy());
                rows(&shell, &steps["KEY_SENT"]);
                for label in ["RACE_DECISION", "AFTER_DRAW"] {
                    if steps[label].is_object() {
                        rows(&shell, &steps[label]);
                    }
                }
            }
            let escape = match outcome {
                "draft" => later + HANGS,
                _ => Instant::now(),
            };
            shell.input(Input::Key(Key::Esc), escape, WIDTH, HEIGHT);
            shell.wait(|s| !s.conversation.busy());
            // The settled cleanup snapshot follows both waits and the editor hint.
            shell
                .composer
                .expire(Instant::now() + Duration::from_secs(5));
            if steps["AFTER_CLEANUP_ESC"].is_object() {
                rows(&shell, &steps["AFTER_CLEANUP_ESC"]);
            } else {
                rows(&shell, &steps["KEY_SENT"]);
            }
            let expect = run.get("expect").unwrap_or(&case["expect"]);
            let accepted = expect["raceTxtBytesUtf8"].is_string();
            assert_eq!(
                record.provider.requests().len(),
                if accepted { 2 } else { 1 }
            );
            shell.prompt("RACE_NEXT");
            rows(&shell, &steps["race-next"]);
            assert_eq!(
                record.file(path).as_deref(),
                expect["raceTxtBytesUtf8"].as_str()
            );
            assert!(record.rules().is_empty());
            let requests = record.provider.requests();
            assert_eq!(requests.len() as u64, expect["requests"].as_u64().unwrap());
            let mut history = vec![
                user("PROMPT_RACE"),
                Message::AssistantBlocks(vec![call.clone()]),
            ];
            if accepted {
                let result = format!("File created successfully at: {path} (file state is current in your context — no need to Read it back)");
                history.push(Message::UserBlocks(vec![Content::ToolResult(
                    ToolResult::ran(id, result, None),
                )]));
                assert_eq!(requests[1].messages, history);
                history.push(Message::AssistantBlocks(text("RACE_DONE")));
                history.push(user(expect["next"].as_str().unwrap()));
            } else {
                history.push(Message::UserBlocks(vec![
                    Content::ToolResult(ToolResult::not_run(id, REJECTION)),
                    Content::Text("[Request interrupted by user for tool use]\n".into()),
                ]));
                history.push(user(if outcome == "draft" {
                    "1RACE_NEXT"
                } else {
                    "RACE_NEXT"
                }));
            }
            assert_eq!(requests.last().unwrap().messages, history);
        }
    }
}

#[test]
fn exit_dialog_digits() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/exit-dialog-digits-120x40.json"
    ))
    .unwrap();
    let queue = data["provider"]["queue"].as_array().unwrap();
    let turns = queue
        .iter()
        .enumerate()
        .map(|(index, reply)| {
            if let Some(words) = reply["text"].as_str() {
                return text(words);
            }
            let id = reply["id"].as_str().unwrap().replace("{suffix}", "d1");
            let mut input = reply["input"].clone();
            // MemoryEffects starts a background task directly instead of moving
            // a live process. The first completion drives the notification turn.
            if index == 0 {
                input["run_in_background"] = true.into();
            }
            vec![tool_call(&id, "Bash", input)]
        })
        .collect();
    let scratch = Scratch::new("exit-dialog-digits");
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        turns,
        allow_bash(),
        None,
        &scratch.0.join("session.jsonl"),
    );
    shell.resume_flags =
        "--model claude-opus-5-5 --permission-mode default --allowedTools Bash".into();
    shell.prompt("Run the long command.");
    assert_eq!(shell.screen()[10], "● Moved.");
    put_file(&record.files, Path::new(TASK_FILE), b"c08-start\n");
    shell.key(Key::Down);
    assert_eq!(
        shell.screen()[39],
        "  ⏸ manual mode on · 1 shell · enter to view tasks"
    );
    shell.key(Key::Enter);
    assert_eq!(shell.screen()[17], "  Wait forty seconds");
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    record.end_task(TASK, 0);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    assert_eq!(
        shell.screen()[14],
        "● Background command \"Wait forty seconds\" completed (exit code 0)"
    );
    assert_eq!(shell.screen()[16], "● Notified.");
    shell.prompt("Run the checks.");
    assert!(shell.screen().contains(&"● Checks done.".to_string()));
    shell.prompt("Start the background wait.");
    for key in [Key::Esc, Key::Down, Key::Esc] {
        shell.key(key);
    }
    assert_eq!(
        shell.screen()[39],
        "  ⏸ manual mode on · 1 shell · ↓ to manage"
    );
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
    shell.key(Key::CtrlC);
    let screen = shell.screen();
    let recorded = &data["steps"][1]["rows"];
    for i in [21, 23, 25, 30, 31, 33, 35, 36, 37, 39] {
        assert_eq!(screen[i], recorded[i.to_string()]);
    }
    assert!(screen[27].ends_with(" · 1 shell still running"));
    assert_eq!(screen[29], "─".repeat(WIDTH));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 10);
    let Some(Message::UserBlocks(blocks)) = requests[9].messages.last() else {
        panic!("missing background result");
    };
    let Content::ToolResult(result) = &blocks[0] else {
        panic!("missing tool result");
    };
    assert_eq!(result.tool_use_id, "toolu_c08_090556_d1");
    assert!(result
        .content
        .starts_with("Command running in background with ID: "));
    assert_eq!(shell.key(Key::Char('1')), [Effect::Exit]);
    let ending = shell.exit(WIDTH);
    assert_eq!(ending.code, data["cases"][0]["exitCode"]);
    assert_eq!(
        ending.message,
        [
            "Resume this session with:",
            "ryuzi --model claude-opus-5-5 --permission-mode default --allowedTools Bash --resume session"
        ]
    );
    assert_eq!(record.provider.requests().len(), 10);
    assert!(record.rules().is_empty());
}

#[test]
fn plan_header_restore() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/plan-header-restore-120x40.json"
    ))
    .unwrap();
    let baseline: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/plan-dialog-no-auto-120x40.json"
    ))
    .unwrap();
    let steps = &data["steps"];
    let plan = data["provider"]["scripts"][0]["input"]["plan"]
        .as_str()
        .unwrap();
    let path = r"D:\p\profile\plans\plan-header-quiet-river.md";
    let files = Files::default();
    put_file(&files, Path::new(path), plan.as_bytes());
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: files.clone(),
        ended: Default::default(),
    });
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let mut actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    // Seed only the session's ownership of the file. A foreign file placed
    // at the same path must not be read or granted by the approval dialog.
    actions.set_plan_profile(Some(r"D:\p\profile".into()));
    actions.restore_tools(&[
        Record::Message(Message::AssistantBlocks(vec![write_call(
            "seed", path, plan,
        )])),
        Record::PlanWrite(
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "seed", "ok", None,
            ))]),
            Some((0, [1; 16])),
        ),
    ]);
    let id = "toolu_phr_1";
    let call = tool_call(id, "ExitPlanMode", serde_json::json!({"plan":plan}));
    let provider = anthropic()
        .turns(vec![vec![call], text("PLAN_DONE")])
        .shared();
    let conversation = talk(chat(std::slice::from_ref(&provider))).0.with_actions(
        Arc::new(Mutex::new(actions)),
        Box::new(|_| panic!("unexpected rule")),
    );
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.shown = r"~\ws".into();
    shell.login_recording("anthropic");
    let journal = WaitingJournal::default();
    shell.transcript = shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    let before = shell.screen();
    assert!(before[1].contains("Ryuzi"));
    assert!(before[3].ends_with(r"~\ws"));
    assert_eq!(before[39], PLAN_FOOTER);
    shell.enter("PLAN_HEADER");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    let dialog = publish_plan(&mut shell, HEIGHT);
    let mut expected = vec![String::new(); HEIGHT];
    for source in [&baseline["steps"][0]["rows"], &steps[1]["rows"]] {
        for (index, value) in source.as_object().unwrap() {
            expected[index.parse::<usize>().unwrap()] = value
                .as_str()
                .unwrap()
                .replace("Claude", "Ryuzi")
                .replace("Notepad", &composer::editor_name())
                .replace("{adj}-{noun}", "quiet-river")
                .replace("{upperRuleFullWidth}", &"▔".repeat(WIDTH))
                .replace("{rule116}", &"─".repeat(116))
                .replace("{dashedRule116}", &"╌".repeat(116));
        }
    }
    assert_eq!(dialog, expected);
    shell.key(Key::Down);
    rows(&shell, &steps[2]["rows"]);
    shell.key(Key::Up);
    assert_eq!(shell.screen(), dialog);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    let done = shell.screen();
    assert_eq!(done[..6], before[..6]);
    let mut approved = steps[4]["rows"].clone();
    approved.as_object_mut().unwrap().remove("17");
    approved["9"] = approved["9"]
        .as_str()
        .unwrap()
        .replace("{adj}-{noun}", "quiet-river")
        .into();
    rows(&shell, &approved);
    assert!(done[17].starts_with("✻ Worked for ") && done[17].contains(" · done "));
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let result = baseline["expected"]["toolResults"]["approved"]["content"]
        .as_str()
        .unwrap();
    let (prefix, _) = result.split_once("## Approved Plan:\n").unwrap();
    let prefix = prefix.replace(r"{profile}\plans\plan-the-marker-{adj}-{noun}.md", path);
    let echoed = tool_call(
        id,
        "ExitPlanMode",
        serde_json::json!({"plan":plan, "planFilePath":path}),
    );
    assert_eq!(
        requests[1].messages[2],
        Message::AssistantBlocks(vec![echoed])
    );
    assert_eq!(
        requests[1].messages[3],
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
            id,
            format!("{prefix}## Approved Plan:\n{plan}"),
            None
        ))])
    );
    let exit = &requests[1].messages[4];
    assert!(
        matches!(exit, Message::System(s) if s.starts_with("## Exited Plan Mode") && s.contains(path))
    );
    assert!(journal.records.lock().unwrap().iter().any(|r| matches!(
        r, Record::PlanExit {message, path: Some(p)} if p == path && message == exit
    )));
    assert_eq!(
        *files.lock().unwrap(),
        [(PathBuf::from(path), plan.as_bytes().to_vec())]
    );
}

#[test]
fn question_with_dialog() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/question-with-dialog-120x40.json"
    ))
    .unwrap();
    let steps = &data["steps"];
    let mut boot = Boot::default();
    let id = "toolu_qwd_1";
    let call = write_call(id, r"D:\p\ws\dialog.txt", "DIALOG_FILE\n");
    let turns = vec![
        vec![call.clone()],
        text("DIALOG_DONE"),
        text("DIALOG_EXTRA"),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("DIALOG_RACE");
    type_text(&mut shell, "/login");
    rows(&shell, &steps[1]["rows"]);
    assert!(shell
        .screen()
        .iter()
        .any(|s| s.starts_with("  ❯ /login ") && s.ends_with("Switch Provider accounts")));
    shell.key(Key::Enter);
    assert!(matches!(shell.queue.front(), Some(Effect::Login {line, ..}) if line == "/login"));
    rows(&shell, &steps[2]["rows"]);
    assert_eq!(shell.screen()[9], "  ⎿  Queued · ctrl+x ctrl+s to send now");
    assert_eq!(
        shell.screen()[37],
        "❯\u{a0}Press up to edit queued messages"
    );
    shell.key(Key::Down);
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    rows(&shell, &steps[3]["rows"]);
    let question = file_prompt(
        "Create file",
        "dialog.txt",
        &["  1 DIALOG_FILE"],
        "Do you want to create dialog.txt?",
        &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
        0,
    );
    shell.tick(Instant::now());
    assert_eq!(shell.screen()[26..], question);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    rows(&shell, &steps[5]["rows"]);
    assert!(shell.queue.is_empty());
    // As in login_menu_cancel_fixture_replays_against_the_new_first_screen,
    // Ryuzi lists providers. This shell has one scripted provider plus public access.
    let menu = shell.screen();
    assert_eq!(menu[29], "▔".repeat(WIDTH));
    assert_eq!(menu[30], "  Login");
    assert_eq!(menu[34], "  Select a provider:");
    assert!(menu[36].starts_with("  ❯ 1. Anthropic · "));
    assert_eq!(menu[37], "    2. OpenCode Free · Public catalog · 0 saved");
    assert_eq!(menu[39], "  Esc to cancel");
    shell.tick(Instant::now());
    assert_eq!(shell.screen(), menu);
    shell.key(Key::Esc);
    rows(&shell, &steps[7]["rows"]);
    assert_eq!(record.provider.requests().len(), 1);
    shell.prompt("DIALOG_NEXT");
    rows(&shell, &steps[8]["rows"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].messages,
        [
            user("DIALOG_RACE"),
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run(id, REJECTION)),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            user("DIALOG_NEXT"),
        ]
    );
    assert!(record.files.lock().unwrap().is_empty());
    assert!(record.rules().is_empty());
}

#[test]
fn max_tokens_tool() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/max-tokens-tool-120x40.json"
    ))
    .unwrap();
    let first = &data["provider"]["scripts"][0];
    let id = first["id"].as_str().unwrap();
    let path = r"D:\p\ws\limit.txt";
    let bytes = first["input"]["content"].as_str().unwrap();
    let call = write_call(id, path, bytes);
    // The live provider checks for a blank reply before returning to the tool loop.
    let now = Instant::now();
    let reply = crate::domain::turn::Reply {
        model: "claude-opus-5-5".into(),
        text: String::new(),
        stop_reason: Some(first["stop_reason"].as_str().unwrap().into()),
        refused: false,
        content: vec![call.clone()],
        usage: Default::default(),
        requests: 1,
        after: None,
        cut_call: false,
        timeline: crate::domain::turn::Timeline {
            sent: now,
            first_event: now,
            first_text: None,
            finished: now,
        },
    };
    assert_eq!(reply.follow_up(false), None);
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::AcceptEdits;
    let mut provider = anthropic().turns(vec![
        vec![call.clone()],
        text("TOKEN_END"),
        text("TOKEN_END"),
    ]);
    provider.first_stop_reason = reply.stop_reason;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        policy,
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
    shell.enter("TOKEN_LIMIT");
    shell.wait(|s| s.conversation.modal() || !s.conversation.busy());
    assert!(!shell.conversation.modal());
    assert_eq!(
        record.file(path).as_deref(),
        data["expected"]["limitTxtBytesUtf8"].as_str()
    );
    assert_eq!(record.provider.requests().len(), 2);
    let mut end = data["steps"][0]["rows"].clone();
    end.as_object_mut().unwrap().remove("14");
    rows(&shell, &end);
    let elapsed = &shell.screen()[14];
    assert!(elapsed.starts_with("✻ Worked for ") && elapsed.contains(" · done "));
    let result = format!("File created successfully at: {path} (file state is current in your context — no need to Read it back)");
    let mut history = vec![
        user("TOKEN_LIMIT"),
        Message::AssistantBlocks(vec![call]),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(id, result, None))]),
    ];
    assert_eq!(record.provider.requests()[1].messages, history);
    shell.prompt("TOKEN_NEXT");
    rows(&shell, &data["steps"][1]["rows"]);
    history.push(Message::AssistantBlocks(text("TOKEN_END")));
    history.push(user("TOKEN_NEXT"));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2].messages, history);
    history.push(Message::AssistantBlocks(text("TOKEN_END")));
    assert_eq!(journal::history(&journal.records.lock().unwrap()), history);
    assert!(record.rules().is_empty());
}

/// Bound the exception to the complete interactive Write in the recording.
#[test]
fn max_tokens_tool_other_cutoffs() {
    use crate::application::tools::MISSING;
    let path = r"D:\p\ws\limit.txt";
    let write = write_call("w", path, "TOKEN_FILE\n");
    let missing_content = tool_call("w", "Write", serde_json::json!({"file_path":path}));
    for (mode, interactive, calls) in [
        (Mode::Default, true, vec![write.clone()]),
        (Mode::AcceptEdits, false, vec![write.clone()]),
        (Mode::AcceptEdits, true, vec![missing_content]),
        (
            Mode::AcceptEdits,
            true,
            vec![write, write_call("w2", path, "more")],
        ),
    ] {
        let mut boot = Boot::default();
        let mut policy = Policy::default();
        policy.mode = mode;
        let mut provider = anthropic().turns(vec![calls.clone()]);
        provider.first_stop_reason = Some("max_tokens".into());
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            policy,
            None,
            read_places(),
            Vec::new(),
            interactive,
        );
        shell.prompt("TOKEN_LIMIT");
        assert!(record.files.lock().unwrap().is_empty());
        assert_eq!(record.provider.requests().len(), 1);
        shell.prompt("TOKEN_NEXT");
        let requests = record.provider.requests();
        let Message::UserBlocks(results) = &requests[1].messages[2] else {
            panic!("missing results");
        };
        assert_eq!(results.len(), calls.len());
        for (call, result) in calls.iter().zip(results) {
            let Content::ToolUse(call) = call else {
                unreachable!()
            };
            assert_eq!(
                result,
                &Content::ToolResult(ToolResult::not_run(&call.id, MISSING))
            );
        }
    }
}

#[test]
fn notebook_permission_shifttab() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/notebook-permission-shifttab-120x40.json"
    ))
    .unwrap();
    let prompt: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/notebook-edit-120x40.json"
    ))
    .unwrap();
    let printed: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/notebook-edit-print.json"
    ))
    .unwrap();
    let path = r"D:\p\ws\nb.ipynb";
    let read = read_call("toolu_k32_1", path);
    let edit = tool_call(
        "toolu_k32_2",
        "NotebookEdit",
        serde_json::json!({"notebook_path":path, "cell_id":"c1", "new_source":"print('replaced')"}),
    );
    let mut boot = Boot::default();
    let turns = vec![vec![read.clone()], vec![edit.clone()], text("NB-DONE")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.shown = r"~\ws".into();
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    let workspace = |files: &Value| {
        ["nb.ipynb", "bad.ipynb"].map(|name| {
            (
                Path::new(r"D:\p\ws").join(name),
                files[name].as_str().unwrap().as_bytes().to_vec(),
            )
        })
    };
    let seed = workspace(&data["seed"]);
    record.files.lock().unwrap().extend(seed.clone());
    let before = shell.screen();
    shell.enter("Edit the notebook.");
    shell.wait(|s| s.conversation.modal() || !s.conversation.busy());
    let mut question = prompt["steps"][0]["rows"].clone();
    for row in question.as_object_mut().unwrap().values_mut() {
        *row = row
            .as_str()
            .unwrap()
            .replace("{ws}", r"D:\p\ws")
            .replace("{ruleFullWidth}", &"─".repeat(WIDTH))
            .replace("{dashedRuleFullWidth}", &"╌".repeat(WIDTH))
            .into();
    }
    rows(&shell, &question);
    assert_eq!(*record.files.lock().unwrap(), seed);
    assert_eq!(record.provider.requests().len(), 2);
    assert!(shell.key(Key::BackTab).is_empty());
    assert!(!shell.conversation.modal());
    shell.wait(|s| !s.conversation.busy());
    let mut done = data["steps"][1]["rows"].clone();
    done.as_object_mut().unwrap().remove("16");
    for i in ["36", "38"] {
        done[i] = "─".repeat(WIDTH).into();
    }
    rows(&shell, &done);
    let screen = shell.screen();
    assert_eq!(screen[..6], before[..6]);
    assert!(screen[16].starts_with("✻ Worked for ") && screen[16].contains(" · done "));
    shell.tick(Instant::now());
    assert_eq!(shell.screen(), screen);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    assert!(record.rules().is_empty());
    let after = workspace(&data["expected"]["files"]["workspace"]);
    assert_eq!(*record.files.lock().unwrap(), after);
    let changes = journal.changes.lock().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].path, seed[0].0);
    assert_eq!(changes[0].before.as_ref(), Some(&seed[0].1));
    assert_eq!(changes[0].after, after[0].1);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    let mut history = vec![user("Edit the notebook.")];
    assert_eq!(requests[0].messages, history);
    let results = &data["expected"]["requests"];
    let read_text = &results[2]["toolResult"]["content"][0]["text"];
    let edit_text = &printed["cases"][1]["expect"]["toolResults"][1]["content"];
    for (index, call, content) in [(1, read, read_text), (2, edit, edit_text)] {
        let id = results[index + 1]["toolResult"]["tool_use_id"]
            .as_str()
            .unwrap();
        history.push(Message::AssistantBlocks(vec![call]));
        history.push(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran(id, content.as_str().unwrap(), None),
        )]));
        assert_eq!(requests[index].messages, history);
    }
}
