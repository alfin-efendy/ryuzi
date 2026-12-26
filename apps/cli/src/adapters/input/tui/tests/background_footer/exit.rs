use super::*;

fn replay_exit(last: usize) {
    let case: Value = serde_json::from_str(CONTROL).unwrap();
    let steps = &case["steps"];
    let scratch = Scratch::new(&format!("background-exit-{last}"));
    let mut boot = Boot::default();
    let mut calls = background_calls(1);
    if let Content::ToolUse(call) = &mut calls[0] {
        call.input["description"] = "Wait in the background".into();
    }
    let (mut shell, _) = journal_shell(
        &mut boot,
        vec![calls, text("Started.")],
        allow_bash(),
        None,
        &scratch.0.join("session.jsonl"),
    );
    shell.resume_flags = "--permission-mode default --allowedTools Bash".into();
    // Stand in for the 22 transcript rows of the earlier Turns.
    shell
        .transcript
        .extend((0..11).map(|_| Entry::Row("Earlier".into())));
    shell.prompt(steps[7]["input"]["text"].as_str().unwrap());
    let mut at = Instant::now();
    for index in 8..=last {
        let step = &steps[index];
        let mut focused = Vec::new();
        for name in step["input"]["keys"].as_array().unwrap() {
            let key = match name.as_str().unwrap() {
                "Ctrl+C" => Key::CtrlC,
                "Esc" => Key::Esc,
                "Down" => Key::Down,
                "Up" => Key::Up,
                "Enter" => Key::Enter,
                _ => panic!("unexpected key {name}"),
            };
            let effects = shell.input(Input::Key(key), at, WIDTH, HEIGHT);
            if index == 12 {
                assert_eq!(effects, [Effect::Exit]);
                let ending = shell.exit(WIDTH);
                assert_eq!(step["exitCode"], ending.code);
                assert_eq!(
                    ending.message,
                    [
                        "Resume this session with:",
                        "ryuzi --permission-mode default --allowedTools Bash --resume session"
                    ]
                );
                return;
            }
            assert!(effects.is_empty(), "step {index}, {key:?}: {effects:?}");
            if matches!(key, Key::Down | Key::Up) {
                let screen = shell.screen();
                focused.extend((35..=37).find(|row| screen[*row].contains('❯')));
            }
        }
        if index == 11 {
            // The step's note: focus 2, 3, 2, 1.
            assert_eq!(focused, [36, 37, 36, 35]);
        }
        let mut rows = step["rows"].clone();
        if index == 9 {
            for blank in ["28", "32", "34", "38"] {
                rows[blank] = "".into();
            }
        } else if index == 10 {
            rows["37"] = rows["37"].as_str().unwrap().replace(' ', "\u{a0}").into();
        }
        check(&shell.screen(), &rows);
        if index == 8 {
            at += Duration::from_secs(1);
            shell.composer.expire(at);
            assert_eq!(shell.screen()[39], footer(CONTROL, 7));
        }
    }
}

#[test]
fn exit_hint_expires() {
    replay_exit(8);
}

#[test]
fn exit_dialog() {
    replay_exit(9);
}

#[test]
fn escape_stays() {
    replay_exit(10);
}

#[test]
fn exit_focus() {
    replay_exit(11);
}

#[test]
fn exit_and_stop_tasks() {
    replay_exit(12);
}

/// A Session that nothing keeps cannot be moved, so the question has two choices.
#[test]
fn stay_keeps_shells_and_draft() {
    for close in [Key::Esc, Key::Enter] {
        let mut boot = Boot::default();
        let (mut shell, record, steps) = replay(&mut boot, TWO);
        for key in [Key::CtrlC, Key::Char('a'), Key::CtrlC, Key::Down] {
            assert!(shell.key(key).is_empty());
        }
        let screen = shell.screen();
        assert_eq!(screen[33], steps[8]["rows"]["32"]);
        assert_eq!(screen[34], steps[8]["rows"]["33"]);
        assert_eq!(screen[36], "    1. Exit and stop tasks");
        assert_eq!(screen[37], "  ❯ 2. Stay");
        // 0 and a number above the last option do nothing; 1 and 2 choose with the focus
        // anywhere (dialog_digits.rs).
        for key in [Key::Char('0'), Key::Char('3'), Key::Char('x'), Key::CtrlD] {
            assert!(shell.key(key).is_empty());
        }
        shell.input(
            Input::Paste("ignored".into()),
            Instant::now(),
            WIDTH,
            HEIGHT,
        );
        assert_eq!(shell.screen(), screen);
        let at = Instant::now();
        assert!(shell
            .input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT)
            .is_empty());
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
        assert!(shell.conversation.background_exit_open());
        let later = at + Duration::from_millis(800);
        shell.tick(later);
        shell.composer.expire(later);
        assert_eq!(shell.screen(), screen);
        assert!(shell
            .input(Input::Key(close), later, WIDTH, HEIGHT)
            .is_empty());
        assert!(!shell.conversation.modal());
        assert_eq!(shell.composer.draft().text(), "a");
        assert!(record.ended.lock().unwrap().is_empty());
        assert!(shell
            .input(Input::Key(Key::CtrlC), later, WIDTH, HEIGHT)
            .is_empty());
        assert_eq!(shell.screen()[39], footer(CONTROL, 8));
    }
}

#[test]
fn no_shell_exits_directly() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
}

/// exit-dialog-kinds-120x40.json, shell-slash and agent-slash: every way out asks.
#[test]
fn other_exits_ask_as_well() {
    for command in ["/exit", "/quit"] {
        let mut boot = Boot::default();
        let (mut shell, _, _) = started(&mut boot, 1);
        assert_eq!(
            shell.enter(command),
            [Effect::History(command.into()), Effect::Exit]
        );
        assert!(shell.leave(Some(command.into()), WIDTH).is_none());
        assert!(shell.conversation.background_exit_open());
    }
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    assert!(shell.key(Key::CtrlD).is_empty());
    assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_none());
    // At the question Ctrl+D does nothing, and Ctrl+C twice ends the shell.
    assert!(shell.key(Key::CtrlD).is_empty());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_some());
}

#[test]
fn closed_terminal_still_reports_the_read_error() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    let mut drawing = Drawing {
        screen: Screen::Fullscreen(Box::new(Terminal::new(TestBackend::new(120, 40)).unwrap())),
        message: None,
        shown: None,
        printed: 0,
    };
    let error = shell
        .read_effects(&mut terminal::scripted(""), &mut drawing, &mut false)
        .unwrap_err();
    assert_eq!(error.to_string(), "the console input closed");
}

#[test]
fn running_turn_stops_at_the_first_ctrl_c() {
    let mut boot = Boot::default();
    let (mut shell, _, _release) = started(&mut boot, 1);
    shell.enter("Wait for second turn.");
    assert!(shell.conversation.turn_running());
    // The first Ctrl+C stops the Turn and does not arm the exit, so the second is a first press
    // (fixtures/terminal/ctrlc-during-turn-120x40.json, ctrlc-turn-quick).
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(!shell.conversation.modal());
}

/// fixtures/terminal/background-controls-120x40.json, exit-*: in every repeated launch, in both
/// renderers, the exit dialog's hint is drawn at the single Ctrl+C and the guide again 803 to 804
/// ms after it with no other input. Expiry and drawing are apart: the hint's window ends 800 ms
/// after the read (chunk-9s2a9ah9.js `Yle`, `gFo`), until then the hint is what is owed, and that
/// end is the composer's deadline, where the loop wakes to draw. A Ctrl+C after it is a first
/// press again and Down moves the selection under the guide.
#[test]
fn exit_hint_expiry_is_drawn_at_its_deadline() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/terminal/background-controls-120x40.json"
    ))
    .unwrap();
    let launches: Vec<_> = fixture["cases"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(name, _)| name.starts_with("exit-"))
        .collect();
    assert_eq!(launches.len(), 10);
    let window = Duration::from_millis(800);
    for (name, case) in launches {
        // The recording: what was written, and when, after the single Ctrl+C.
        let drawn: Vec<_> = case["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|chunk| matches!(chunk[3].as_str(), Some("hint" | "guide" | "selection")))
            .map(|chunk| (chunk[0].as_u64().unwrap(), chunk[3].as_str().unwrap()))
            .collect();
        let next = &case["next"];
        let gap = next["elapsedMs"].as_u64().unwrap();
        let expired = drawn.iter().find(|(_, what)| *what == "guide").unwrap().0;
        assert!((800..810).contains(&expired), "{name}: {drawn:?}");
        assert_eq!(drawn[0].1, "hint", "{name}");
        assert!(drawn[0].0 < 10, "{name}");
        assert!(
            drawn.iter().all(|(at, _)| *at <= expired || *at >= gap),
            "{name}: {drawn:?}"
        );

        let mut boot = Boot::default();
        let (mut shell, _, _) = started(&mut boot, 1);
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.conversation.background_exit_open(), "{name}");
        let guide_row = |shell: &mut Shell| shell.screen()[39].clone();
        let at = Instant::now();
        let ctrl_c = Input::Key(Key::CtrlC);
        assert!(shell.input(ctrl_c.clone(), at, WIDTH, HEIGHT).is_empty());
        assert_eq!(shell.composer.deadline(), Some(at + window), "{name}");
        for (label, frame) in case["frames"].as_object().unwrap() {
            let elapsed = frame["elapsedMs"].as_u64().unwrap();
            if elapsed >= gap {
                continue;
            }
            shell.tick(at + Duration::from_millis(elapsed));
            shell.composer.expire(at + Duration::from_millis(elapsed));
            let recorded = frame["rows"].as_object().unwrap().values().next().unwrap();
            assert_eq!(&guide_row(&mut shell), recorded, "{name} {label}");
            assert_eq!(
                frame["exitHint"].as_bool().unwrap(),
                elapsed < 800,
                "{name} {label}"
            );
        }
        // The pending state: a millisecond before the deadline the hint is still owed.
        let mut boot = Boot::default();
        let (mut shell, _, _) = started(&mut boot, 1);
        shell.key(Key::CtrlC);
        shell.key(Key::CtrlC);
        shell.input(ctrl_c.clone(), at, WIDTH, HEIGHT);
        let hint = guide_row(&mut shell);
        shell
            .composer
            .expire(at + window - Duration::from_millis(1));
        assert_eq!(guide_row(&mut shell), hint, "{name}");
        shell.composer.expire(at + window);
        assert_ne!(guide_row(&mut shell), hint, "{name}");
        let later = at + Duration::from_millis(gap);
        let after = &case["frames"]["next-key"];
        let effects = match next["key"].as_str().unwrap() {
            "Ctrl+C" => shell.input(ctrl_c.clone(), later, WIDTH, HEIGHT),
            "Down" => shell.input(Input::Key(Key::Down), later, WIDTH, HEIGHT),
            key => panic!("{key}"),
        };
        assert!(effects.is_empty(), "{name}: {effects:?}");
        assert!(shell.conversation.background_exit_open(), "{name}");
        let screen = shell.screen();
        assert_eq!(
            &screen[39],
            after["rows"].as_object().unwrap().values().next().unwrap(),
            "{name}"
        );
        if next["key"] == "Down" {
            assert_eq!(screen[37], "  ❯ 2. Stay", "{name}");
        } else {
            assert_eq!(shell.composer.deadline(), Some(later + window), "{name}");
        }
    }
    // dialog-cancellation-120x40.json's exit-fullscreen sample at 1332 ms still showed the
    // hint. None of the repeated launches does at that time.
    let earlier: Value = serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/terminal/dialog-cancellation-120x40.json"
    ))
    .unwrap();
    let frames = &earlier["expected"]["exit-fullscreen"]["frames"];
    let sample = frames["single-expired"]["atMs"].as_u64().unwrap()
        - earlier["expected"]["exit-fullscreen"]["inputs"][4][1]
            .as_u64()
            .unwrap();
    assert_eq!(sample, 1332);
    assert!(frames["single-expired"]["exitHint"].as_bool().unwrap());
    for (_, case) in fixture["cases"].as_object().unwrap() {
        if let Some(frame) = case["frames"].get("at-1332") {
            assert!(!frame["exitHint"].as_bool().unwrap());
        }
    }
}

#[test]
fn dialog_cancellation_keeps_background_tasks_separate_from_exit() {
    let mut boot = Boot::default();
    for delay in [799, 801] {
        let (mut shell, _, _) = started(&mut boot, 1);
        shell.key(Key::Down);
        shell.key(Key::Enter);
        let first = Instant::now();
        let key = Input::Key(Key::CtrlC);
        assert!(shell.input(key.clone(), first, WIDTH, HEIGHT).is_empty());
        assert!(shell.conversation.modal());
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to close");
        let second = first + Duration::from_millis(delay);
        assert!(shell.input(key, second, WIDTH, HEIGHT).is_empty());
        assert_eq!(shell.conversation.modal(), delay > 800);
        if delay > 800 {
            assert_eq!(shell.screen()[39], "  Press Ctrl-C again to close");
            shell.key(Key::Esc);
        }
        assert!(!shell.composer.exit_armed(second));
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.conversation.background_exit_open());
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
    }
}
