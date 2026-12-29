//! Ctrl+C, Escape and a key bound to `app:interrupt` with text in the draft while background work
//! runs (fixtures/background/draft-interrupt-120x40.json).

use super::super::background_footer::started;
use super::*;
use crate::adapters::input::tui::view;

/// The steps of the case `name`, each with the rows its screen has.
fn steps(name: &str) -> Vec<(String, Value)> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/background/draft-interrupt-120x40.json"
    ))
    .unwrap();
    let mut cases = fixture["cases"].as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    let mut rows = Value::Null;
    (case["steps"].as_array().unwrap().iter())
        .map(|step| {
            if step["sameRows"] != true {
                rows = step["rows"].clone();
            }
            (step["after"].as_str().unwrap().to_owned(), rows.clone())
        })
        .collect()
}

/// The row `at` of the case `name` after the step `after`.
fn recorded(name: &str, after: &str, at: usize) -> String {
    let steps = steps(name);
    let (_, rows) = steps.iter().find(|(label, _)| label == after).unwrap();
    rows[at.to_string()].as_str().unwrap_or_default().to_owned()
}

/// What the first Ctrl+C on a draft leaves under it: the hint of the exit it armed.
fn hint() -> String {
    recorded("agent-one-late", "press-1", 36)
}

/// Past the exit window, as far apart as the recorded presses.
const LATER: Duration = Duration::from_secs(2);
/// Inside it.
const SOON: Duration = Duration::from_millis(300);

/// Types the draft the fixture's cases name `draft`.
fn draft(shell: &mut Shell, draft: &str) {
    let text = match draft {
        "one" => "draft one",
        "lines" => "line one\nline two",
        "blank" => "   ",
        "bang" => "!echo hi",
        _ => unreachable!("{draft}"),
    };
    for c in text.chars() {
        shell.key(match c {
            '\n' => Key::Newline,
            c => Key::Char(c),
        });
    }
}

fn press(shell: &mut Shell, key: Key, at: Instant) -> Vec<Effect> {
    shell.input(Input::Key(key), at, WIDTH, HEIGHT)
}

/// The rows that are drawn, in either renderer.
fn rows(shell: &Shell) -> Vec<String> {
    if !shell.composer.classic {
        return shell.screen();
    }
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    view::classic_frame(WIDTH, HEIGHT, &frame)
}

/// Whether the transcript says that the agents were stopped.
fn stopped(shell: &Shell) -> bool {
    let said = Entry::Row("∷ Background agents stopped".into());
    shell.transcript.contains(&said)
}

/// Ctrl+Q as the console sends it, bound to `app:interrupt` as in the fixture's rebound cases.
fn bind_ctrl_q(shell: &mut Shell, scratch: &Scratch) {
    let path = scratch.0.join("keybindings.json");
    let bindings = r#"{"bindings":[{"context":"Global","bindings":{"ctrl+q":"app:interrupt"}}]}"#;
    std::fs::write(&path, bindings).unwrap();
    shell.composer.keybindings = Some(keybindings::file::Profile::open(path));
}

fn ctrl_q(shell: &mut Shell, at: Instant) {
    let mut parser = keys::Parser::default();
    let mut inputs = parser.push("\x11");
    inputs.extend(parser.flush());
    assert_eq!(inputs.len(), 1, "{inputs:?}");
    for input in inputs {
        let effects = shell.take_console_input(None, false, input, at, WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{effects:?}");
    }
}

/// agent-one-late, agent-lines-late, agent-blank-late, agent-bang-late and their classic ones:
/// the first Ctrl+C clears the draft, arms the exit and leaves the sub-agent at work; the next
/// one, past the window, stops it as on an empty draft.
#[test]
fn a_ctrl_c_on_a_draft_leaves_the_agents_at_work() {
    for (classic, text) in [false, true]
        .into_iter()
        .flat_map(|classic| ["one", "lines", "blank", "bang"].map(|text| (classic, text)))
    {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        shell.composer.classic = classic;
        draft(&mut shell, text);
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{text}");
        assert!(shell.composer.draft().is_empty(), "{text}");
        assert_eq!(shell.conversation.agent_count(), 1, "{text}");
        assert!(!stopped(&shell), "{text}: {:#?}", rows(&shell));
        assert!(rows(&shell).iter().any(|row| row.starts_with(&hint())));
        if !classic {
            let case = format!("agent-{text}-late");
            let drawn = shell.screen()[34].replace('\u{a0}', " ");
            assert_eq!(drawn.trim_end(), recorded(&case, "press-1", 34), "{text}");
        }
        shell.composer.idle_until(at + LATER);
        assert_eq!(press(&mut shell, Key::CtrlC, at + LATER), [], "{text}");
        assert_eq!(shell.conversation.agent_count(), 0, "{text}");
        assert!(stopped(&shell), "{text}: {:#?}", rows(&shell));
        assert!(rows(&shell).iter().any(|row| row.starts_with(&hint())));
        let exits = press(&mut shell, Key::CtrlC, at + LATER + SOON);
        assert_eq!(exits, [Effect::Exit], "{text}");
    }
}

/// agent-one-pair, agent-lines-pair, agent-blank-pair and classic-agent-one-pair: a second Ctrl+C
/// inside the window stops the sub-agent and exits, and nothing is asked.
#[test]
fn a_second_ctrl_c_inside_the_window_stops_the_agents_and_exits() {
    for (classic, text) in [
        (false, "one"),
        (false, "lines"),
        (false, "blank"),
        (true, "one"),
    ] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        shell.composer.classic = classic;
        draft(&mut shell, text);
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{text}");
        assert_eq!(shell.conversation.agent_count(), 1, "{text}");
        let exits = press(&mut shell, Key::CtrlC, at + SOON);
        assert_eq!(exits, [Effect::Exit], "{text}");
        assert_eq!(shell.conversation.agent_count(), 0, "{text}");
    }
}

/// turnagent-one-late, turnagent-one-pair and turnagent-one-escape: with a Turn running beside
/// the sub-agent the first press stops the Turn alone and keeps the draft, the second clears the
/// draft, also soon after the first, and the third stops the sub-agent.
#[test]
fn a_ctrl_c_stops_the_turn_then_clears_the_draft_then_stops_the_agents() {
    for (first, second) in [(Key::CtrlC, LATER), (Key::CtrlC, SOON), (Key::Esc, LATER)] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release, _agent) = held_turn(&mut boot, true);
        let at = Instant::now();
        assert_eq!(press(&mut shell, first, at), []);
        assert!(!shell.conversation.turn_running());
        assert_eq!(shell.composer.draft().text(), DRAFT);
        assert!(shell.conversation.agents_running());
        let at = at + second;
        shell.composer.idle_until(at);
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert!(shell.composer.draft().is_empty(), "{first:?}");
        assert!(shell.conversation.agents_running(), "{first:?}");
        assert!(rows(&shell).contains(&hint()), "{:#?}", rows(&shell));
        let at = at + LATER;
        shell.composer.idle_until(at);
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert!(!shell.conversation.agents_running(), "{first:?}");
        assert!(stopped(&shell), "{:#?}", rows(&shell));
    }
}

/// agent-one-escape and agent-one-escpair: Escape never stops the sub-agent; two in a row clear
/// the draft.
#[test]
fn escape_on_a_draft_leaves_the_agents_at_work() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    draft(&mut shell, "one");
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::Esc, at), []);
    assert_eq!(shell.composer.draft().text(), "draft one");
    press(&mut shell, Key::Esc, at + SOON);
    assert!(shell.composer.draft().is_empty());
    assert_eq!(shell.conversation.agent_count(), 1);
}

/// shell-one-late and shell-one-pair: Ctrl+C stops no background command; the second press inside
/// the window asks about it.
#[test]
fn a_ctrl_c_on_a_draft_leaves_a_background_command_running() {
    for (gap, asks) in [(LATER, false), (SOON, true)] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = started(&mut boot, 1);
        draft(&mut shell, "one");
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert!(shell.composer.draft().is_empty());
        assert_eq!(
            shell.screen()[39],
            recorded("shell-one-late", "press-1", 39)
        );
        shell.composer.idle_until(at + gap);
        assert_eq!(press(&mut shell, Key::CtrlC, at + gap), []);
        assert_eq!(shell.conversation.background_exit_open(), asks);
        if !asks {
            assert_eq!(
                shell.screen()[39],
                recorded("shell-one-late", "press-2", 39)
            );
        }
    }
}

/// agent-one-rebound, agent-none-rebound and turnagent-one-rebound: another key bound to
/// `app:interrupt` stops the running Turn, and with no Turn the sub-agent when the draft is
/// empty. It clears no draft and arms no exit.
#[test]
fn a_key_bound_to_the_interrupt_leaves_a_draft_and_the_agents() {
    let scratch = Scratch::new("draft-interrupt-bindings");
    for classic in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        shell.composer.classic = classic;
        bind_ctrl_q(&mut shell, &scratch);
        draft(&mut shell, "one");
        let at = Instant::now();
        for at in [at, at + SOON, at + LATER] {
            ctrl_q(&mut shell, at);
            assert_eq!(shell.composer.draft().text(), "draft one");
            assert_eq!(shell.conversation.agent_count(), 1);
        }
        for _ in 0..9 {
            shell.key(Key::Backspace);
        }
        for at in [at + LATER * 2, at + LATER * 2 + SOON] {
            ctrl_q(&mut shell, at);
            assert_eq!(shell.conversation.agent_count(), 0);
            let rows = rows(&shell);
            assert!(stopped(&shell), "{rows:#?}");
            assert!(!rows.iter().any(|row| row.starts_with(&hint())));
        }
    }

    let mut boot = Boot::default();
    let (mut shell, _record, _release, _agent) = held_turn(&mut boot, true);
    bind_ctrl_q(&mut shell, &scratch);
    let at = Instant::now();
    ctrl_q(&mut shell, at);
    assert!(!shell.conversation.turn_running());
    ctrl_q(&mut shell, at + SOON);
    assert_eq!(shell.composer.draft().text(), DRAFT);
    assert!(shell.conversation.agents_running());
}

/// viewed-one-late: in a sub-agent's view the press is that sub-agent's and the draft stays.
#[test]
fn a_ctrl_c_in_an_agents_view_stops_it_and_keeps_the_draft() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert!(shell.conversation.viewed_agent().is_some());
    draft(&mut shell, "one");
    assert_eq!(press(&mut shell, Key::CtrlC, Instant::now()), []);
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(shell.conversation.viewed_agent().is_none());
    assert_eq!(shell.composer.draft().text(), "draft one");
}

/// transcript-one-late: over the detailed transcript the press only leaves it; the next one
/// clears the draft and the third stops the sub-agent.
#[test]
fn a_ctrl_c_in_the_detailed_transcript_leaves_the_draft_and_the_agents() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    draft(&mut shell, "one");
    shell.key(Key::CtrlO);
    assert!(shell.conversation.detailed());
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert!(!shell.conversation.detailed());
    assert_eq!(shell.composer.draft().text(), "draft one");
    assert_eq!(shell.conversation.agent_count(), 1);
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert!(shell.composer.draft().is_empty());
    assert_eq!(shell.conversation.agent_count(), 1);
    shell.composer.idle_until(at + SOON + LATER);
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON + LATER), []);
    assert_eq!(shell.conversation.agent_count(), 0);
}

/// wakeagent-one-late and wakeagent-none-late: the press that cancels a pending wake-up arms no
/// exit. With a draft it does nothing else; without one it stops the sub-agent too.
#[test]
fn a_ctrl_c_cancels_the_wake_up_before_it_clears_the_draft() {
    for drafted in [true, false] {
        let mut boot = Boot::default();
        let agent = serde_json::json!({"description": "Alpha task", "prompt": "Say ALPHA.",
            "subagent_type": "general-purpose", "run_in_background": true});
        let wake = serde_json::json!({"delaySeconds": 600, "reason": "Watching.",
            "prompt": "/loop check the build"});
        let mut provider = anthropic().turns(vec![
            vec![
                tool_call("toolu_a", "Agent", agent),
                tool_call("toolu_w", "ScheduleWakeup", wake),
            ],
            text("WORK-LAUNCHED"),
            vec![],
        ]);
        let _release = provider.hold_prompt("Say ALPHA.");
        let (mut shell, record) = background_shell(&mut boot, provider);
        shell.enter("Watch the build.");
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
        assert_eq!(shell.conversation.agent_count(), 1);
        if drafted {
            draft(&mut shell, "one");
        }
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        let screen = shell.screen();
        let cancelled = |row: &String| row.trim() == "Pending wakeup cancelled";
        assert!(screen.iter().any(cancelled), "{screen:#?}");
        assert!(!screen.contains(&hint()), "{screen:#?}");
        assert_eq!(shell.conversation.agent_count(), usize::from(drafted));
        assert_eq!(stopped(&shell), !drafted);
        if drafted {
            assert_eq!(shell.composer.draft().text(), "draft one");
            assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
            assert!(shell.composer.draft().is_empty());
            assert_eq!(shell.conversation.agent_count(), 1);
        }
    }
}
