//! The further ways from an emptied conversation to another Provider while a sub-agent from before
//! is at work (`emptied.rs`): a Combo picked from the list, an account removed, another Session
//! resumed and the fallback Model; and a result that comes while the question stands.

use super::super::super::{quit, Answer as Said};
use super::elsewhere::launching;
use super::emptied::{answered, at_work, got, moved, point_at, providers, question};
use super::emptied::{Clear, Rewind, FOUND};
use super::*;
use crate::adapters::input::combos;
use crate::adapters::output::credentials::Change;
use crate::domain::model::ModelRef;
use serde_json::json;

const FIRST: &str = "claude-opus-5-5";

/// The sub-agent ends while the question stands: its result goes nowhere and the question stays as
/// it was.
fn ends_meanwhile(
    (shell, record): (&mut Shell<'_>, &ToolRecord),
    second: &Recording,
    ends: std::sync::mpsc::Sender<Vec<Content>>,
) {
    let asked = question(shell);
    assert!(asked.is_some(), "{:#?}", shell.screen());
    ends.send(text(FOUND)).unwrap();
    let actions = shell.conversation.shared_actions();
    shell.wait(|_| actions.lock().unwrap().waiting_notifications() == 1);
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert!(!got(&record.provider, FOUND) && !got(second, FOUND));
    assert_eq!(question(shell), asked);
}

/// A result that comes while the question stands waits for the answer, and goes where it says.
#[test]
fn a_result_waits_while_the_question_stands() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-meanwhile");
        let mut boot = Boot::default();
        let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
        Rewind.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        ends_meanwhile((&mut shell, &record), &second, ends);
        assert!(answered(&mut shell, yes));
        shell.wait(|s| {
            (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
        });
        assert_eq!(
            (got(&record.provider, FOUND), got(&second, FOUND)),
            (!yes, yes)
        );
        assert_eq!(moved(&shell), yes);
    }
}

/// A Combo picked from the list is asked about as one typed is, once. A no goes back to the list
/// and leaves the Model as it was.
#[test]
fn a_combo_from_the_list_takes_the_result_by_a_yes_alone() {
    let scratch = Scratch::new("emptied-picked-combo");
    let file = scratch.0.join("settings.json");
    let targets = json!([{"provider": "opencode-free", "model": "far"}]);
    let settings = json!({"combos": {"later": {"strategy": "priority", "targets": targets}}});
    std::fs::write(&file, settings.to_string()).unwrap();
    combos::TEST_FILE.with(|path| path.set(file).unwrap());
    for yes in [false, true] {
        let launch = launching("toolu_ran", "general-purpose", "ran", "EARLIER");
        let mut first = providers(launch).0;
        let ends = first.hold_prompt("EARLIER");
        let second = Recording::new("opencode-free", "OpenCode Free", &["far"], None);
        let second = second.turns(vec![text("NOTED THERE"); 6]).shared();
        let setup = Setup {
            others: vec![second.clone()],
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, first, setup);
        shell.conversation.add_provider(second.clone());
        shell.prompt("Start it.");
        Rewind.empties(&mut shell, &scratch);
        let before = shell.conversation.model_label();
        shell.enter("/model");
        point_at(&mut shell, "later");
        shell.key(Key::Enter);
        ends_meanwhile((&mut shell, &record), &second, ends);
        assert!(answered(&mut shell, yes));
        if !yes {
            assert!(shell.conversation.modal());
            shell.key(Key::Esc);
            assert_eq!(shell.conversation.model_label(), before);
        }
        assert!(!shell.conversation.modal());
        shell.wait(|s| {
            (got(&record.provider, FOUND) || got(&second, FOUND)) && !s.conversation.busy()
        });
        assert_eq!(
            (got(&record.provider, FOUND), got(&second, FOUND)),
            (!yes, yes)
        );
    }
}

/// The account in use is disconnected, which leaves the emptied conversation without a Model:
/// /model asks before another Provider gets what the sub-agent found.
#[test]
fn a_removed_account_sends_no_result_elsewhere() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-account");
        let file = scratch.0.join(credentials::FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        let key = Credential::api_key("synthetic-account-key-0123456789");
        store
            .change("anthropic", Change::Add("work", &key, false))
            .unwrap();
        let key = store.named("anthropic", "work").unwrap();
        let mut boot = Boot::default();
        let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
        Rewind.empties(&mut shell, &scratch);
        shell.conversation.use_sign_in_file(file);
        shell.conversation.use_saved_account(key);
        shell.enter("/logout anthropic work");
        assert_eq!(shell.conversation.model_label(), None);
        shell.enter("/model openai::far");
        assert!(answered(&mut shell, yes));
        assert_eq!(moved(&shell), yes);
        let _ = ends.send(text(FOUND));
        shell.wait(|s| {
            let ended = !s.conversation.agents_running() && s.conversation.can_resume();
            ended && (!yes || got(&second, FOUND))
        });
        assert_eq!(
            (got(&record.provider, FOUND), got(&second, FOUND)),
            (false, yes)
        );
    }
}

/// Another Session resumed stays on the conversation's Model and ends what was at work, so nothing
/// of that reaches the Session, whose history last went to the other Provider. Declined, the
/// sub-agent goes on as it did.
#[test]
fn a_resumed_session_takes_no_result_along() {
    for resumes in [false, true] {
        let scratch = Scratch::new("emptied-resumed");
        let mut boot = Boot::default();
        let (mut shell, record, second, ends) = at_work(&mut boot, Vec::new());
        Clear.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert!(answered(&mut shell, true));
        shell.prompt("Say hello.");
        let there = shell.session.clone();
        Clear.empties(&mut shell, &scratch);
        shell.enter(&format!("/model anthropic::{FIRST}"));
        assert!(answered(&mut shell, true));
        let ask = |_: &Shell<'_>, dialog: &Dialog| {
            assert!(matches!(dialog, Dialog::Transfer(_)));
            Ok(match resumes {
                true => Said::Proceed,
                false => Said::Erase(quit(0)),
            })
        };
        let resumed = shell.resume_selected(Resume::Previous(there), None, ask);
        assert_eq!(resumed.unwrap(), resumes);
        let _ = ends.send(text(FOUND));
        if resumes {
            shell.prompt("Go on.");
            assert!(got(&record.provider, "Say hello."));
        }
        let told = || resumes || got(&record.provider, FOUND);
        shell.wait(|s| told() && !s.conversation.agents_running() && !s.conversation.busy());
        assert_eq!(
            (got(&record.provider, FOUND), got(&second, FOUND)),
            (!resumes, false)
        );
        assert!(!moved(&shell));
    }
}

/// The fallback Model takes over when the Model is overloaded, but only on the conversation's own
/// Provider.
#[test]
fn a_fallback_model_on_another_provider_is_never_sent_to() {
    for (provider, id) in [("anthropic", "backup"), ("openai", "far")] {
        let overloaded = TurnError::Overloaded(Box::new(Answer {
            status: 529,
            message: "Overloaded".into(),
            ..Answer::default()
        }));
        let first = Recording::new("anthropic", "Anthropic", &[FIRST, "backup"], Some(FIRST));
        let (first, second) = (first.shared(), providers(Vec::new()).1.shared());
        first.refuse("work", Some(overloaded));
        let store = Memory::default()
            .with("anthropic", Wallet::key("work"))
            .with("openai", Credential::api_key(OPENAI_KEY));
        let chat = chat_over(&[first.clone(), second.clone()], Box::new(store));
        let fallback = ModelRef {
            provider: provider.into(),
            id: id.into(),
        };
        let conversation = talk(chat).0.with_fallback(Some(fallback));
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, conversation);
        shell.login_recording("anthropic");
        shell.login_recording("openai");
        shell.enter("Say hello.");
        shell.wait(|s| !s.conversation.busy());
        let named = |request: &Request| request.model == "backup";
        let fell_back = first.requests().iter().any(named);
        assert_eq!(fell_back, provider == "anthropic");
        assert!(second.requests().is_empty());
    }
}
