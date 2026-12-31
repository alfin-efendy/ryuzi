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
    sent(shell, "\x11", at);
}

/// Takes `text` as the console sends it, each key by itself.
fn sent(shell: &mut Shell, text: &str, at: Instant) {
    for key in text.chars() {
        let mut parser = keys::Parser::default();
        let mut inputs = parser.push(&key.to_string());
        inputs.extend(parser.flush());
        assert_eq!(inputs.len(), 1, "{inputs:?}");
        let input = inputs.remove(0);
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

    // It is no second press of Ctrl+C: a Turn that began since the first one stops.
    let mut boot = Boot::default();
    let (mut shell, _record, _release, _agent) = held_turn(&mut boot, true);
    bind_ctrl_q(&mut shell, &scratch);
    let at = Instant::now();
    assert!(!shell.composer.interrupt(at, true));
    ctrl_q(&mut shell, at + SOON);
    assert!(!shell.conversation.turn_running());
}

/// Opens the view of the agent on row `at` under `main`.
fn view_agent(shell: &mut Shell, at: usize) {
    for _ in 0..=at {
        shell.key(Key::Down);
    }
    shell.key(Key::Enter);
    assert!(shell.conversation.viewed_agent().is_some());
}

/// The rows under the draft, an agent's without its clock.
fn footer(rows: &[String]) -> Vec<String> {
    let agent = |row: &String| row.contains('◯');
    (rows[36..].iter())
        .map(|row| match row.rsplit_once("  ").filter(|_| agent(row)) {
            Some((row, state)) if state.contains("stopped") => {
                format!("{} stopped", row.trim_end())
            }
            Some((row, _)) => row.trim_end().to_owned(),
            None => row.trim_end().to_owned(),
        })
        .collect()
}

/// [`footer`] of the case `name` after the step `after`, its agent as the replayed one is called.
fn recorded_footer(name: &str, after: &str) -> Vec<String> {
    let rows: Vec<String> = (0..40).map(|at| recorded(name, after, at)).collect();
    let mut rows = footer(&rows);
    for row in &mut rows {
        *row = row.replace("Alpha task", "BG task");
    }
    rows
}

/// viewed-none-late, viewed-one-late, viewed-none-pair, viewed-none-rebound, viewed-one-rebound
/// and classic-viewed-none-late: in a sub-agent's view the press, also by another key bound to
/// `app:interrupt`, stops that sub-agent, closes the view and keeps the draft. It arms no exit,
/// and a Turn tells the Model of the stop; the next Ctrl+C is the composer's.
#[test]
fn an_interrupt_in_an_agents_view_stops_that_agent_and_closes_the_view() {
    let scratch = Scratch::new("draft-interrupt-view");
    for (classic, rebound, text) in [
        (false, false, "none"),
        (false, false, "one"),
        (false, true, "none"),
        (false, true, "one"),
        (true, false, "none"),
    ] {
        let case = format!("rebound {rebound}, classic {classic}, {text}");
        let mut boot = Boot::default();
        let (mut shell, record, _release) = held_kill_agent(&mut boot);
        shell.composer.classic = classic;
        bind_ctrl_q(&mut shell, &scratch);
        view_agent(&mut shell, 1);
        if text == "one" {
            draft(&mut shell, text);
        }
        let at = Instant::now();
        match rebound {
            true => ctrl_q(&mut shell, at),
            false => assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{case}"),
        }
        assert_eq!(shell.conversation.agent_count(), 0, "{case}");
        assert!(shell.conversation.viewed_agent().is_none(), "{case}");
        assert!(!stopped(&shell), "{case}: {:#?}", rows(&shell));
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        let told = format!("{:?}", shell.transcript).contains("was stopped by user");
        assert!(told, "{case}: {:#?}", shell.transcript);
        let kept = if text == "one" { "draft one" } else { "" };
        assert_eq!(shell.composer.draft().text(), kept, "{case}");
        if !classic {
            let name = match rebound {
                true => format!("viewed-{text}-rebound"),
                false => format!("viewed-{text}-late"),
            };
            let expected = recorded_footer(&name, "press-1");
            assert_eq!(footer(&shell.screen()), expected, "{case}");
        }
        // Also soon after the press that stopped the agent (viewed-none-pair).
        let next = at + SOON;
        shell.composer.idle_until(next);
        assert_eq!(press(&mut shell, Key::CtrlC, next), [], "{case}");
        assert!(shell.composer.draft().is_empty(), "{case}");
        let hinted = rows(&shell).iter().any(|row| row.starts_with(&hint()));
        assert!(hinted, "{case}: {:#?}", rows(&shell));
        let exits = press(&mut shell, Key::CtrlC, next + SOON);
        assert_eq!(exits, [Effect::Exit], "{case}");
    }
}

/// A shell whose Turn launched two held sub-agents and ended.
fn held_pair(boot: &mut Boot) -> (Shell<'_>, ToolRecord, [Sender<Vec<Content>>; 2]) {
    let agent = |name: &str| {
        let input = serde_json::json!({"description": format!("{name} task"),
            "prompt": format!("Say {name}."), "subagent_type": "general-purpose",
            "run_in_background": true});
        tool_call(&format!("toolu_{name}"), "Agent", input)
    };
    let mut provider = anthropic().turns(vec![
        vec![agent("Alpha"), agent("Beta")],
        text("WORK-LAUNCHED"),
        text("MORE-0"),
    ]);
    let releases = ["Say Alpha.", "Say Beta."].map(|prompt| provider.hold_prompt(prompt));
    let (mut shell, record) = background_shell(boot, provider);
    shell.enter("Run it.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    (shell, record, releases)
}

/// viewedtwo-none-late and viewedtwo-stopped-late: the press in one's view leaves the other at
/// work. In the view of one stopped before, its row goes. The next press stops the other.
#[test]
fn an_interrupt_in_an_agents_view_leaves_the_others_at_work() {
    for (name, before, rows) in [
        ("viewedtwo-none-late", false, 2),
        ("viewedtwo-stopped-late", true, 1),
    ] {
        let mut boot = Boot::default();
        let (mut shell, record, _releases) = held_pair(&mut boot);
        view_agent(&mut shell, 1);
        if before {
            shell.key(Key::Esc);
            shell.key(Key::Esc);
            assert_eq!(shell.conversation.agent_count(), 1);
            assert!(shell.conversation.viewed_agent().is_some());
        }
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{name}");
        assert_eq!(shell.conversation.agent_count(), 1, "{name}");
        assert!(shell.conversation.viewed_agent().is_none(), "{name}");
        assert!(!stopped(&shell), "{name}");
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        let screen = shell.screen();
        let agents: Vec<&String> = screen.iter().filter(|row| row.contains('◯')).collect();
        let shown = (steps(name).iter())
            .find(|(after, _)| after == "press-1")
            .map(|(_, rows)| {
                let rows = rows.as_object().unwrap().values();
                rows.filter(|row| row.as_str().unwrap().contains('◯'))
                    .count()
            });
        assert_eq!((agents.len(), shown), (rows, Some(rows)), "{agents:#?}");
        assert!(agents[rows - 1].contains("◯ general-purpose  Beta task"));
        assert!(!agents[rows - 1].contains("stopped"), "{agents:#?}");
        assert!(!screen.contains(&hint()), "{screen:#?}");
        let at = at + LATER;
        shell.composer.idle_until(at);
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{name}");
        assert_eq!(shell.conversation.agent_count(), 0, "{name}");
        assert!(stopped(&shell), "{name}");
        assert!(shell.screen().contains(&hint()), "{:#?}", shell.screen());
    }
}

/// In the view of a sub-agent that ended by itself the press takes its row away with the view, and
/// the other works on (chunk-7efwbsvy.js, `stop-viewed-agent`; not recorded).
#[test]
fn an_interrupt_in_an_ended_agents_view_closes_it() {
    for pointed in [true, false] {
        let mut boot = Boot::default();
        let (mut shell, record, releases) = held_pair(&mut boot);
        view_agent(&mut shell, 1);
        releases[0].send(text("ALPHA")).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        assert!(shell.conversation.viewed_agent().is_some());
        if !pointed {
            shell.key(Key::Esc);
        }
        assert_eq!(press(&mut shell, Key::CtrlC, Instant::now()), []);
        assert!(shell.conversation.viewed_agent().is_none());
        assert_eq!(shell.conversation.agent_count(), 1);
        assert!(!stopped(&shell), "{:#?}", shell.screen());
        let screen = shell.screen();
        let rows = screen[37..].iter().filter(|row| !row.is_empty());
        let rows: Vec<_> = rows.map(|row| row.trim_end()).collect();
        let main = if pointed {
            "❯ ● main"
        } else {
            "  ● main"
        };
        assert_eq!(rows[0], main, "{screen:#?}");
        assert!(rows[1].starts_with("  ◯ general-purpose  Beta task"));
        assert_eq!(rows.len(), 2, "{screen:#?}");
    }
}

/// With a screen reader the presses do the same.
#[test]
fn an_interrupt_with_a_screen_reader() {
    for viewed in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        let settings = reader::Settings::read(true, |_| None).unwrap();
        shell.reader = Some(shell::Reader::new(settings));
        if viewed {
            view_agent(&mut shell, 1);
        }
        draft(&mut shell, "one");
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert_eq!(shell.conversation.agent_count(), usize::from(!viewed));
        assert_eq!(shell.composer.draft().is_empty(), !viewed);
        assert!(shell.conversation.viewed_agent().is_none());
        shell.composer.idle_until(at + LATER);
        assert_eq!(press(&mut shell, Key::CtrlC, at + LATER), []);
        assert_eq!(shell.conversation.agent_count(), 0);
        assert!(shell.composer.draft().is_empty());
    }
}

/// A Turn that launched a held sub-agent and waits for its next reply.
fn held_launch(boot: &mut Boot) -> (Shell<'_>, ToolRecord, [Sender<Vec<Content>>; 2]) {
    let agent = serde_json::json!({"description": "BG task", "prompt": "Say BG.",
        "subagent_type": "general-purpose", "run_in_background": true});
    let mut replies = vec![vec![tool_call("toolu_a", "Agent", agent)]];
    replies.extend([vec![], vec![], text("MORE-0")]);
    let mut provider = anthropic().turns(replies);
    let releases = ["toolu_a", "Say BG."].map(|request| provider.hold_prompt(request));
    let (mut shell, record) = background_shell(boot, provider);
    shell.enter("Run it.");
    shell.wait(|s| s.conversation.agents_running() && record.provider.requests().len() == 3);
    (shell, record, releases)
}

/// viewedturn-none-late and viewedturn-one-late: beside a running Turn the press in the view
/// stops the Turn too, wherever the pointer is.
#[test]
fn an_interrupt_in_an_agents_view_stops_the_turn_too() {
    for drafted in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, record, _releases) = held_launch(&mut boot);
        view_agent(&mut shell, 1);
        if drafted {
            draft(&mut shell, "one");
        }
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert!(!shell.conversation.turn_running());
        assert!(!shell.conversation.agents_running());
        assert!(shell.conversation.viewed_agent().is_none());
        assert!(!stopped(&shell), "{:#?}", shell.screen());
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        assert_eq!(shell.conversation.agent_count(), 0);
        let screen = shell.screen();
        let case = if drafted {
            "viewedturn-one-late"
        } else {
            "viewedturn-none-late"
        };
        for (at, said) in [
            (11, "∷ Interrupted · What should "),
            (13, ""),
            (15, "● MORE-0"),
        ] {
            let recorded = recorded(case, "press-1", at).replace("Alpha task", "BG task");
            assert!(recorded.starts_with(said), "{recorded}");
            let said = if said.is_empty() { &recorded } else { said };
            assert!(
                screen.iter().any(|row| row.starts_with(said)),
                "{screen:#?}"
            );
        }
        let kept = if drafted { "draft one" } else { "" };
        assert_eq!(shell.composer.draft().text(), kept);
        assert!(!screen.contains(&hint()), "{screen:#?}");
    }
}

/// turnagent-none-pointed: with the pointer on the sub-agent's row the first press stops the Turn
/// and the pointer stays, and the second stops the sub-agent.
#[test]
fn a_ctrl_c_stops_the_turn_with_the_pointer_on_an_agent() {
    let mut boot = Boot::default();
    let (mut shell, _record, _releases) = held_launch(&mut boot);
    shell.key(Key::Down);
    shell.key(Key::Down);
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert!(!shell.conversation.turn_running());
    assert!(shell.conversation.agents_running());
    let expected = recorded_footer("turnagent-none-pointed", "press-1");
    assert_eq!(footer(&shell.screen()), expected);
    shell.composer.idle_until(at + LATER);
    assert_eq!(press(&mut shell, Key::CtrlC, at + LATER), []);
    assert!(!shell.conversation.agents_running());
    assert!(stopped(&shell), "{:#?}", shell.screen());
}

/// team-one-late and teamview-one-late: a teammate works on after the press that clears the
/// draft; in its view the press stops it and keeps the draft, and no Turn tells the Model.
#[test]
fn a_ctrl_c_with_a_draft_and_a_teammate() {
    for viewed in [false, true] {
        let mut boot = Boot::default();
        let mate = "<teammate-message teammate_id=\"team-lead\" summary=\"Worker alpha\">\n\
                    alpha: report ready.\n</teammate-message>";
        let (mut shell, record, replies) = teammates::team_shell(&mut boot, &["Go.", mate]);
        replies[0].send(vec![teammates::spawn("alpha")]).unwrap();
        shell.enter("Go.");
        // The teammate too: the poll that sees the Turn's end can have read the roster before
        // the teammate joined it.
        shell.wait(|s| {
            !s.conversation.busy()
                && s.conversation.agents_running()
                && record.provider.requests().len() == 3
        });
        if viewed {
            view_agent(&mut shell, 1);
        }
        draft(&mut shell, "one");
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert_eq!(shell.conversation.agents_running(), !viewed);
        assert!(shell.conversation.viewed_agent().is_none());
        assert!(!stopped(&shell), "{:#?}", shell.screen());
        let kept = if viewed { "draft one" } else { "" };
        assert_eq!(shell.composer.draft().text(), kept);
        assert_eq!(shell.screen().contains(&hint()), !viewed);
        let at = at + LATER;
        shell.composer.idle_until(at);
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
        assert!(!shell.conversation.agents_running());
        assert_eq!(stopped(&shell), !viewed, "{:#?}", shell.screen());
        assert!(shell.composer.draft().is_empty());
        assert!(shell.screen().iter().any(|row| *row == hint()));
        assert_eq!(record.provider.requests().len(), 3);
    }
}

/// transcript-one-late, transcript-none-late, transcript-none-pair, transcript-none-three,
/// transcriptidle-none-pair and classic-transcript-none-late: over the detailed transcript the
/// press only leaves it and arms no exit. The next ones, also inside the window, are as if it had
/// not been.
#[test]
fn a_ctrl_c_in_the_detailed_transcript_only_leaves_it() {
    for (classic, agent, text) in [
        (false, true, "one"),
        (false, true, "none"),
        (false, false, "one"),
        (false, false, "none"),
        (true, true, "none"),
    ] {
        let case = format!("classic {classic}, agent {agent}, {text}");
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        shell.composer.classic = classic;
        if !agent {
            press(&mut shell, Key::CtrlC, Instant::now() - LATER);
            shell.composer.idle_until(Instant::now());
        }
        let agents = usize::from(agent);
        if text == "one" {
            draft(&mut shell, text);
        }
        shell.key(Key::CtrlO);
        assert!(shell.conversation.detailed(), "{case}");
        let at = Instant::now();
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{case}");
        assert!(!shell.conversation.detailed(), "{case}");
        let kept = if text == "one" { "draft one" } else { "" };
        assert_eq!(shell.composer.draft().text(), kept, "{case}");
        assert_eq!(shell.conversation.agent_count(), agents, "{case}");
        let hinted = |shell: &Shell| rows(shell).iter().any(|row| row.starts_with(&hint()));
        assert!(!hinted(&shell), "{case}: {:#?}", rows(&shell));
        assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), [], "{case}");
        assert!(shell.composer.draft().is_empty(), "{case}");
        let left = if text == "one" { agents } else { 0 };
        assert_eq!(shell.conversation.agent_count(), left, "{case}");
        assert!(hinted(&shell), "{case}: {:#?}", rows(&shell));
        let exits = press(&mut shell, Key::CtrlC, at + SOON * 2);
        assert_eq!(exits, [Effect::Exit], "{case}");
        assert_eq!(shell.conversation.agent_count(), 0, "{case}");
    }
}

/// transcriptturn-none-late and transcriptview-none-late: a Turn runs on, and an agent's view is
/// still open, after the press that leaves the detailed transcript.
#[test]
fn a_ctrl_c_in_the_detailed_transcript_leaves_the_turn_and_the_view() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release, _agent) = held_turn(&mut boot, true);
    shell.key(Key::CtrlO);
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert!(!shell.conversation.detailed());
    assert!(shell.conversation.turn_running());
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert!(!shell.conversation.turn_running());
    assert_eq!(shell.conversation.agent_count(), 1);

    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    view_agent(&mut shell, 1);
    shell.key(Key::CtrlO);
    assert!(shell.conversation.detailed());
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert!(!shell.conversation.detailed());
    assert!(shell.conversation.viewed_agent().is_some());
    assert_eq!(shell.conversation.agent_count(), 1);
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert!(shell.conversation.viewed_agent().is_none());
    assert_eq!(shell.conversation.agent_count(), 0);
}

/// transcript-none-rebound and agent-search-rebound: another key bound to `app:interrupt` does
/// nothing over the detailed transcript and in the history search. agent-search-late: Ctrl+C
/// leaves the search and arms no exit.
#[test]
fn an_interrupt_over_the_transcript_and_the_search() {
    let scratch = Scratch::new("draft-interrupt-search");
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    bind_ctrl_q(&mut shell, &scratch);
    let at = Instant::now();
    shell.key(Key::CtrlO);
    ctrl_q(&mut shell, at);
    assert!(shell.conversation.detailed());
    // Neither does Ctrl+C itself, bound to it there in place of its own action.
    let path = scratch.0.join("transcript.json");
    let bindings =
        r#"{"bindings":[{"context":"Transcript","bindings":{"ctrl+c":"app:interrupt"}}]}"#;
    std::fs::write(&path, bindings).unwrap();
    let bound = shell.composer.keybindings.take();
    shell.composer.keybindings = Some(keybindings::file::Profile::open(path));
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert_eq!(shell.conversation.agent_count(), 1);
    assert!(shell.conversation.detailed());
    shell.composer.keybindings = bound;
    shell.key(Key::CtrlO);
    shell.key(Key::CtrlR);
    assert!(shell.composer.searching());
    ctrl_q(&mut shell, at);
    assert!(shell.composer.searching());
    assert_eq!(shell.conversation.agent_count(), 1);
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert!(!shell.composer.searching());
    assert_eq!(shell.conversation.agent_count(), 1);
    assert!(!shell.screen().contains(&hint()), "{:#?}", shell.screen());
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(shell.screen().contains(&hint()), "{:#?}", shell.screen());
}

/// agent-slash-late, agent-at-late, agent-shellmode-late, agent-stash-late and
/// agent-vimnormal-late: which press stops the sub-agent with a list open, in shell mode without a
/// command, with the draft stashed and in Vim's normal mode.
#[test]
fn the_press_that_stops_the_agents_in_other_states_of_the_draft() {
    for (name, keys, first) in [
        ("agent-slash-late", "/h", false),
        ("agent-at-late", "@", false),
        ("agent-shellmode-late", "!", true),
        ("agent-stash-late", "d\x13", true),
        ("agent-vimnormal-late", "d\x1b", false),
    ] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        if name.contains("vim") {
            shell.composer.set_vim(&serde_json::Map::new());
        }
        let at = Instant::now();
        sent(&mut shell, keys, at);
        assert_eq!(press(&mut shell, Key::CtrlC, at), [], "{name}");
        let after = |after: &str| {
            steps(name).iter().any(|(label, rows)| {
                label == after && rows.to_string().contains("Background agents stopped")
            })
        };
        assert_eq!(
            (stopped(&shell), after("press-1")),
            (first, first),
            "{name}"
        );
        assert_eq!(shell.conversation.agent_count(), usize::from(!first));
        assert!(shell.composer.draft().is_empty(), "{name}");
        assert!(shell.screen().contains(&hint()), "{:#?}", shell.screen());
        shell.composer.idle_until(at + LATER);
        assert_eq!(press(&mut shell, Key::CtrlC, at + LATER), [], "{name}");
        assert_eq!((stopped(&shell), after("press-2")), (true, true), "{name}");
        assert_eq!(shell.conversation.agent_count(), 0, "{name}");
    }
}

/// agent-one-retype, agent-one-retypestay and idle-one-retype: over text typed since the press
/// that cleared the draft, the second press inside the window asks about the sub-agent, which
/// works on when the person stays, and exits without one.
#[test]
fn a_second_ctrl_c_over_new_text_asks_about_the_agents() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    draft(&mut shell, "one");
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    shell.key(Key::Char('x'));
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert!(shell.conversation.background_exit_open());
    assert_eq!(shell.conversation.agent_count(), 1);
    let listed = recorded("agent-one-retype", "retype", 33).replace("Alpha task", "BG task");
    assert!(shell.screen().contains(&listed), "{:#?}", shell.screen());
    shell.key(Key::Esc);
    assert!(!shell.conversation.background_exit_open());
    assert_eq!(shell.conversation.agent_count(), 1);
    assert_eq!(shell.composer.draft().text(), "x");
    shell.composer.idle_until(at + LATER);
    assert_eq!(press(&mut shell, Key::CtrlC, at + LATER), []);
    assert!(shell.composer.draft().is_empty());
    assert_eq!(shell.conversation.agent_count(), 1);
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "x");
    // Then nothing works.
    press(&mut shell, Key::CtrlC, at + LATER * 2);
    press(&mut shell, Key::CtrlC, at + LATER * 3);
    assert_eq!(shell.conversation.agent_count(), 0);
    draft(&mut shell, "one");
    assert_eq!(press(&mut shell, Key::CtrlC, at + LATER * 4), []);
    shell.key(Key::Char('x'));
    let exits = press(&mut shell, Key::CtrlC, at + LATER * 4 + SOON);
    assert_eq!(exits, [Effect::Exit]);
}

/// both-one-pairstay: beside a background command the second press inside the window stops the
/// sub-agent before it asks, and it stays stopped when the person stays.
#[test]
fn a_second_ctrl_c_stops_the_agents_before_it_asks_about_a_command() {
    let mut boot = Boot::default();
    let agent = serde_json::json!({"description": "Alpha task", "prompt": "Say ALPHA.",
        "subagent_type": "general-purpose", "run_in_background": true});
    let command = serde_json::json!({"command": "sleep 300", "run_in_background": true,
        "description": "Ping the loopback address"});
    let mut provider = anthropic().turns(vec![
        vec![
            tool_call("toolu_a", "Agent", agent),
            tool_call("toolu_b", "Bash", command),
        ],
        text("WORK-LAUNCHED"),
    ]);
    let _release = provider.hold_prompt("Say ALPHA.");
    let setup = Setup {
        policy: allow_bash(),
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    shell.enter("Run it.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    draft(&mut shell, "one");
    let at = Instant::now();
    assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    assert_eq!(shell.conversation.agent_count(), 1);
    assert_eq!(press(&mut shell, Key::CtrlC, at + SOON), []);
    assert!(shell.conversation.background_exit_open());
    let screen = shell.screen();
    let listed = |kind: &str| screen.iter().any(|row| row.trim().starts_with(kind));
    assert!(listed("shell · ") && !listed("subagent · "), "{screen:#?}");
    shell.key(Key::Esc);
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(stopped(&shell), "{:#?}", shell.screen());
}

/// idle-one-upclear: Up recalls a cleared draft in the conversation it was typed in alone.
#[test]
fn up_recalls_no_cleared_draft_of_another_conversation() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let mut at = Instant::now();
    for text in ["one", "lines"] {
        draft(&mut shell, text);
        at += LATER;
        assert_eq!(press(&mut shell, Key::CtrlC, at), []);
    }
    assert!(shell.clear("/clear".into()));
    shell.key(Key::Up);
    let recalled = shell.composer.draft().text();
    assert!(
        !recalled.is_empty() && !recalled.contains("one"),
        "{recalled}"
    );
    assert_eq!(
        shell.composer.history_label().as_deref(),
        Some("History 1/1")
    );
}

/// viewedwake-none-late: the press in the view also cancels a pending wake-up.
#[test]
fn a_ctrl_c_in_an_agents_view_cancels_the_wake_up() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_beside_a_wake_up(&mut boot);
    view_agent(&mut shell, 1);
    assert_eq!(press(&mut shell, Key::CtrlC, Instant::now()), []);
    let screen = shell.screen();
    let cancelled = |row: &String| row.trim() == "Pending wakeup cancelled";
    assert!(screen.iter().any(cancelled), "{screen:#?}");
    assert!(!screen.contains(&hint()), "{screen:#?}");
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(!stopped(&shell), "{screen:#?}");
}

/// A held sub-agent beside a pending wake-up, with the Turn that started both ended.
fn held_beside_a_wake_up(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Sender<Vec<Content>>) {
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
    let release = provider.hold_prompt("Say ALPHA.");
    let (mut shell, record) = background_shell(boot, provider);
    shell.enter("Watch the build.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    assert_eq!(shell.conversation.agent_count(), 1);
    (shell, record, release)
}

/// wakeagent-one-late and wakeagent-none-late: the press that cancels a pending wake-up arms no
/// exit. With a draft it does nothing else; without one it stops the sub-agent too.
#[test]
fn a_ctrl_c_cancels_the_wake_up_before_it_clears_the_draft() {
    for drafted in [true, false] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_beside_a_wake_up(&mut boot);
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
