//! A conversation that /clear or a rewind to before its first prompt emptied holds nothing that
//! another Provider could get, but agents that started before go on, and what they report comes to
//! it. So it goes to another Provider only by the person's yes while one of them is at work or
//! its result waits to be told (ADR 0100). A workflow is in `terminal_agent_providers.rs`.

use super::elsewhere::{defined, launching, shell_of, types_of};
use super::*;
use crate::adapters::input::combos;
use crate::application::tools::agent::observers::SPEC;
use crate::domain::agent::Definition;
use crate::domain::session::Login;
use serde_json::json;
use std::sync::mpsc::Sender;

const FIRST: &str = "claude-opus-5-5";
/// What the agent from before is asked, and what it reports.
const TASK: &str = "EARLIER_TASK";
pub(super) const FOUND: &str = "EARLIER_RESULT";

/// How a conversation is emptied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    Clear,
    Rewind,
}
pub(super) use By::{Clear, Rewind};

impl By {
    /// Empties the conversation, whose journals are kept in `scratch`.
    pub(super) fn empties(self, shell: &mut Shell<'_>, scratch: &Scratch) {
        match self {
            Clear => {
                shell.session_data = Some(scratch.0.join("data"));
                assert!(shell.clear("/clear".into()));
            }
            Rewind => {
                shell.enter("/rewind");
                for key in [Key::Home, Key::Enter, Key::Enter, Key::CtrlU] {
                    shell.key(key);
                }
            }
        }
    }
}

/// The first Provider, which answers the call `call` and then all else, and the second one.
pub(super) fn providers(call: Vec<Content>) -> (Recording, Recording) {
    let mut turns = vec![call];
    turns.extend(vec![text("NOTED"); 12]);
    let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
    let second = Recording::new("openai", "OpenAI", &["far"], Some("far"));
    (
        first.turns(turns),
        second.turns(vec![text("NOTED THERE"); 12]),
    )
}

/// A shell whose first Turn started a sub-agent that is still at work, with what ends it.
pub(super) fn at_work<'a>(
    boot: &'a mut Boot,
    agents: Vec<Agent>,
) -> (Shell<'a>, ToolRecord, Arc<Recording>, Sender<Vec<Content>>) {
    let (mut first, second) = providers(launching("toolu_ran", "general-purpose", "ran", TASK));
    let ends = first.hold_prompt(TASK);
    let switches = Switches::default();
    let (mut shell, record, second) = shell_of(boot, agents, switches, first, second);
    shell.prompt("Start it.");
    (shell, record, second, ends)
}

/// The rows of the question that stands, if one does.
pub(super) fn question(shell: &Shell<'_>) -> Option<String> {
    let rows = shell.conversation.panel(WIDTH)?;
    let asks = rows.iter().any(|row| row == "  Switch model?");
    asks.then(|| {
        let words: Vec<&str> = rows.iter().flat_map(|row| row.split_whitespace()).collect();
        words.join(" ")
    })
}

/// Whether a request of `provider` holds `words`.
pub(super) fn got(provider: &Recording, words: &str) -> bool {
    let holds = |request: &Request| format!("{:?}", request.messages).contains(words);
    provider.requests().iter().any(holds)
}

/// Answers the question, if one stands, and says whether it did.
pub(super) fn answered(shell: &mut Shell<'_>, yes: bool) -> bool {
    let asked = question(shell).is_some();
    if asked {
        shell.key(if yes { Key::Enter } else { Key::Esc });
        assert_eq!(question(shell), None);
    }
    asked
}

/// Points at the row of the open picker that names `name`.
pub(super) fn point_at(shell: &mut Shell<'_>, name: &str) {
    let pointed = |shell: &Shell<'_>| {
        let screen = shell.screen();
        let mut rows = screen.iter();
        rows.any(|row| row.contains('❯') && row.contains(name))
    };
    for _ in 0..12 {
        if !pointed(shell) {
            shell.key(Key::Down);
        }
    }
    assert!(pointed(shell), "{:#?}", shell.screen());
}

/// Whether the conversation is on the second Provider's Model.
pub(super) fn moved(shell: &Shell<'_>) -> bool {
    let model = shell.conversation.model_label();
    model.is_some_and(|model| model.contains("far"))
}

/// A sub-agent that is at work as the conversation is emptied tells its result to the Provider it
/// was started on, and to another one only once the person said yes to it.
#[test]
fn a_running_sub_agents_result_goes_to_another_provider_by_a_yes_alone() {
    for by in [Clear, Rewind] {
        for yes in [false, true] {
            let scratch = Scratch::new("emptied-running");
            let mut boot = Boot::default();
            let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
            by.empties(&mut shell, &scratch);
            shell.enter("/model openai::far");
            let asked = answered(&mut shell, yes);
            ends.send(text(FOUND)).unwrap();
            shell.wait(|s| {
                (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
            });
            assert_eq!(got(&second, FOUND), yes, "{by:?} asked {asked}");
            assert!(asked, "{by:?}");
            assert_eq!(moved(&shell), yes, "{by:?}");
        }
    }
}

/// A result that waits to be told, here while the picker is open, is asked about as well.
#[test]
fn a_waiting_result_goes_to_another_provider_by_a_yes_alone() {
    for by in [Clear, Rewind] {
        for yes in [false, true] {
            let scratch = Scratch::new("emptied-waiting");
            let mut boot = Boot::default();
            let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
            by.empties(&mut shell, &scratch);
            shell.enter("/model");
            ends.send(text(FOUND)).unwrap();
            let actions = shell.conversation.shared_actions();
            shell.wait(|_| actions.lock().unwrap().waiting_notifications() == 1);
            point_at(&mut shell, "far");
            shell.key(Key::Enter);
            let asked = answered(&mut shell, yes);
            if asked && !yes {
                // A no goes back to the picker.
                shell.key(Key::Esc);
            }
            shell.wait(|s| {
                (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
            });
            assert_eq!(got(&second, FOUND), yes, "{by:?} asked {asked}");
            assert!(asked, "{by:?}");
        }
    }
}

/// A teammate at work goes on through a rewind, and what it tells the lead is asked about. /clear
/// ends the team, so nothing is asked then and nothing of it comes.
#[test]
fn a_teammates_message_goes_to_another_provider_by_a_yes_alone() {
    const MATE: &str = "<teammate-message teammate_id=\"team-lead\" summary=\"mate\">\n\
                        EARLIER_TASK\n</teammate-message>";
    for (by, yes) in [(Rewind, false), (Rewind, true), (Clear, false)] {
        let scratch = Scratch::new("emptied-teammate");
        let call = launching("toolu_mate", "general-purpose", "mate", TASK);
        let (mut first, second) = providers(call);
        let ends = first.hold_prompt(MATE);
        let mut boot = Boot::default();
        let (mut shell, record, second) = types_of(&mut boot, &[], true, first, second);
        shell.prompt("Start it.");
        shell.wait(|_| got(&record.provider, "teammate_id=\\\"team-lead\\\""));
        by.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        let asked = answered(&mut shell, yes);
        let _ = ends.send(text(FOUND));
        if by == Clear {
            shell.prompt("Say hello.");
            assert!(!asked && got(&second, "Say hello."));
            assert!(!got(&second, FOUND) && !shell.conversation.agents_running());
            continue;
        }
        shell.wait(|s| {
            (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
        });
        assert_eq!(got(&second, FOUND), yes, "asked {asked}");
        assert!(asked);
    }
}

/// The conversation's own observer that is at work as a rewind empties the conversation can still
/// report to it, which starts a Turn. /clear leaves its reports out, so nothing is asked then.
#[test]
fn an_observers_report_goes_to_another_provider_by_a_yes_alone() {
    for (by, yes) in [(Rewind, false), (Rewind, true), (Clear, false)] {
        let scratch = Scratch::new("emptied-observer");
        let (mut first, second) = providers(text("HELLO_DONE"));
        let observer = first.hold_tool(SPEC.name);
        let second = second.shared();
        let observed = Definition {
            observer: Some("watcher".into()),
            ..Definition::default()
        };
        let setup = Setup {
            switches: Switches {
                observers: true,
                ..Switches::default()
            },
            agents: vec![
                defined("lead", observed),
                defined("watcher", Definition::default()),
            ],
            main: Some("lead"),
            others: vec![second.clone()],
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, first, setup);
        shell.login_recording("openai");
        shell.prompt("Say hello.");
        shell.prompt("Say one.");
        let watches = |request: &Request| request.tools.iter().any(|tool| tool.name == SPEC.name);
        shell.wait(|_| record.provider.requests().iter().any(watches));
        by.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        let asked = answered(&mut shell, yes);
        let report = tool_call("toolu_report", SPEC.name, json!({"report": FOUND}));
        observer.send(Ok(vec![report])).unwrap();
        observer.send(Ok(text("OBSERVED"))).unwrap();
        if by == Clear {
            shell.wait(|s| !s.conversation.observers_working());
            shell.prompt("Say two.");
            assert!(!asked && got(&second, "Say two.") && !got(&second, FOUND));
            continue;
        }
        let told = |provider: &Recording| {
            let requests = provider.requests();
            let mut own = requests.iter().filter(|request| !watches(request));
            own.any(|request| format!("{:?}", request.messages).contains(FOUND))
        };
        shell.wait(|s| (told(&record.provider) || told(&second)) && !s.conversation.busy());
        assert_eq!(told(&second), yes, "asked {asked}");
        assert!(asked);
    }
}

/// With nothing from before at work and nothing to be told, an emptied conversation goes to another
/// Provider with no question, as a new one does.
#[test]
fn an_emptied_conversation_with_nothing_at_work_asks_nothing() {
    for by in [Clear, Rewind] {
        let scratch = Scratch::new("emptied-idle");
        let mut boot = Boot::default();
        let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
        ends.send(text(FOUND)).unwrap();
        shell.wait(|s| got(&record.provider, FOUND) && s.conversation.can_resume());
        by.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert_eq!(question(&shell), None, "{by:?}");
        assert!(moved(&shell), "{by:?}");
        shell.prompt("Say hello.");
        assert!(got(&second, "Say hello.") && !got(&second, FOUND));
    }
}

/// A Combo is asked about when it has a target on another Provider, and not when all of them are
/// on the conversation's own.
#[test]
fn a_combo_with_another_provider_takes_the_result_by_a_yes_alone() {
    let scratch = Scratch::new("emptied-combo");
    let file = scratch.0.join("settings.json");
    let public = json!([{"provider": "opencode-free", "model": "far"}]);
    let settings = json!({"combos": {"later": {"strategy": "priority", "targets": public}}});
    std::fs::write(&file, settings.to_string()).unwrap();
    combos::TEST_FILE.with(|path| path.set(file).unwrap());
    for yes in [false, true] {
        let (mut first, _) = providers(launching("toolu_ran", "general-purpose", "ran", TASK));
        let ends = first.hold_prompt(TASK);
        let second = Recording::new("opencode-free", "OpenCode Free", &["far"], None);
        let second = second.turns(vec![text("NOTED THERE"); 6]).shared();
        let setup = Setup {
            others: vec![second.clone()],
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, first, setup);
        shell.prompt("Start it.");
        Rewind.empties(&mut shell, &scratch);
        shell.enter("/model combo::later");
        let asked = answered(&mut shell, yes);
        ends.send(text(FOUND)).unwrap();
        shell.wait(|s| {
            (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
        });
        assert_eq!(got(&second, FOUND), yes, "asked {asked}");
        assert!(asked);
    }
}

/// After a logout the emptied conversation has no Model. A login to another Provider then gives it
/// none by itself, as it gives none to a conversation with history, and /model asks.
#[test]
fn a_login_elsewhere_takes_no_result_along() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-login");
        let mut boot = Boot::default();
        let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
        Rewind.empties(&mut shell, &scratch);
        shell.enter("/logout anthropic");
        let login = shell.login_recording("openai");
        if login == Login::AccessOnly {
            shell.enter("/model openai::far");
        }
        let asked = answered(&mut shell, yes);
        ends.send(text(FOUND)).unwrap();
        shell.wait(|s| {
            let ended = !s.conversation.agents_running() && s.conversation.can_resume();
            ended && (!yes || got(&second, FOUND))
        });
        assert!(!got(&record.provider, FOUND));
        assert_eq!(got(&second, FOUND), yes, "asked {asked}");
        assert!(asked);
    }
}

/// The end of a sub-agent that the person stopped with x is told as well, so it is asked about
/// until the conversation was told.
#[test]
fn the_stop_of_a_sub_agent_goes_to_another_provider_by_a_yes_alone() {
    const STOPPED: &str = "was stopped by user";
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-stopped");
        let mut boot = Boot::default();
        let (mut shell, record, second, _ends) = at_work(&mut boot, Vec::new());
        Rewind.empties(&mut shell, &scratch);
        for key in [Key::Down, Key::Down, Key::Char('x')] {
            shell.key(key);
        }
        assert!(!shell.conversation.agents_running());
        shell.enter("/model openai::far");
        let asked = answered(&mut shell, yes);
        shell.wait(|s| {
            (got(&record.provider, STOPPED) || got(&second, STOPPED)) && !s.conversation.busy()
        });
        assert_eq!(got(&second, STOPPED), yes, "asked {asked}");
        assert!(asked);
    }
}

/// What the person reads, each with the Provider's name: what goes there, when, and that a
/// workflow goes on there. Without anything to report the question is the one of before.
#[test]
fn the_question_says_that_earlier_work_still_reports() {
    let scratch = Scratch::new("emptied-question");
    let mut boot = Boot::default();
    let (mut shell, record, _second, ends) = at_work(&mut boot, Vec::new());
    shell.enter("/model openai::far");
    let rows = question(&shell).unwrap();
    let with_history = "OpenAI receives this conversation, and what earlier work still reports \
                        Switching to far on OpenAI sends it the 4 messages of this conversation \
                        with your next prompt, or before that with what work that still runs or \
                        is scheduled reports. A workflow that goes on starts its next agents \
                        there, with what the ones before them found. ❯ 1. Yes, switch to far 2. \
                        No, go back";
    assert!(rows.contains(with_history), "{rows}");
    shell.key(Key::Esc);
    Rewind.empties(&mut shell, &scratch);
    shell.enter("/model openai::far");
    let rows = question(&shell).unwrap();
    let emptied = "Switch model? OpenAI gets what earlier work still reports Work from before \
                   still runs or is scheduled, or something of it waits to be told. On far that \
                   goes to OpenAI, perhaps before your next prompt, and a workflow that goes on \
                   starts its next agents there, with what the ones before them found. ❯ 1. Yes, \
                   switch to far 2. No, go back";
    assert!(rows.contains(emptied), "{rows}");
    shell.key(Key::Esc);
    ends.send(text(FOUND)).unwrap();
    shell.wait(|s| got(&record.provider, FOUND) && s.conversation.can_resume());
    shell.enter("/model openai::far");
    let rows = question(&shell).unwrap();
    assert!(rows.contains("with your next prompt. Nothing is sent until then."));
}

/// A sub-agent that its call waited for left nothing to be told, whether it ended or the person
/// interrupted it: the emptied conversation goes to another Provider with no question.
#[test]
fn a_sub_agent_that_its_call_waited_for_is_not_asked_about() {
    for interrupted in [false, true] {
        let scratch = Scratch::new("emptied-awaited");
        let call = json!({"description": "ran", "prompt": TASK, "run_in_background": false,
            "subagent_type": "general-purpose"});
        let (mut first, second) = providers(vec![tool_call("toolu_ran", "Agent", call)]);
        let ends = first.hold_prompt(TASK);
        let switches = Switches {
            fork: Fork::Off,
            ..Switches::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record, _second) = shell_of(&mut boot, Vec::new(), switches, first, second);
        shell.enter("Start it.");
        shell.wait(|_| record.provider.requests().len() == 2);
        match interrupted {
            true => drop(shell.key(Key::Esc)),
            false => ends.send(text(FOUND)).unwrap(),
        }
        shell.wait(|s| !s.conversation.busy() && s.conversation.can_resume());
        assert_ne!(got(&record.provider, FOUND), interrupted);
        Rewind.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert_eq!(question(&shell), None, "interrupted {interrupted}");
        assert!(moved(&shell), "interrupted {interrupted}");
    }
}
