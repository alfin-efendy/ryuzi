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
                assert_eq!(screen[36].contains('❯'), key == Key::Up);
                assert_eq!(screen[37].contains('❯'), key == Key::Down);
            }
        }
        let mut rows = step["rows"].clone();
        if index == 9 || index == 11 {
            // Omitting the unmeasured handoff makes the dialog one row shorter.
            // Everything above it, including the transcript, moves down one row.
            let recorded = &step["rows"];
            rows = serde_json::json!({});
            for row in [27, 29, 30, 31, 33, 35] {
                if let Some(text) = recorded.get(row.to_string()) {
                    rows[(row + 1).to_string()] = text.clone();
                }
            }
            rows["37"] = recorded["37"].as_str().unwrap().replace("3.", "2.").into();
            if index == 9 {
                rows["39"] = recorded["39"].clone();
                for blank in ["29", "33", "35", "38"] {
                    rows[blank] = "".into();
                }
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
        for key in [Key::Char('1'), Key::Char('2'), Key::Char('x'), Key::CtrlD] {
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

#[test]
fn other_exits_skip_the_dialog() {
    for command in ["/exit", "/quit"] {
        let mut boot = Boot::default();
        let (mut shell, _, _) = started(&mut boot, 1);
        assert_eq!(
            shell.enter(command),
            [Effect::History(command.into()), Effect::Exit]
        );
    }
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    assert!(shell.key(Key::CtrlD).is_empty());
    assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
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
