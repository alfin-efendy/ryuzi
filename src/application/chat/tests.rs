//! The chat use cases against two recording Providers and an in-memory credential store (seam
//! S3).

use std::sync::Arc;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::recording::Recording;

const ANTHROPIC_KEY: &str = "test-anthropic-key-p06";
const OPENAI_KEY: &str = "test-openai-key-p06";

struct Fixture {
    chat: Chat,
    anthropic: Arc<Recording>,
    openai: Arc<Recording>,
}

/// Both Providers list the synthetic `org/model`; OpenAI also lists an ID holding `::`.
fn fixture() -> Fixture {
    let anthropic = Recording::new(
        "anthropic",
        "Anthropic",
        &["anthropic-default", "anthropic-other", "org/model"],
        Some("anthropic-default"),
    )
    .shared();
    let openai = Recording::new(
        "openai",
        "OpenAI",
        &["openai-default", "openai-other", "org/model", "org::model"],
        Some("openai-default"),
    )
    .shared();
    let store = Memory::default()
        .with("anthropic", Credential::api_key(ANTHROPIC_KEY))
        .with("openai", Credential::api_key(OPENAI_KEY));
    let chat = Chat::new(
        vec![anthropic.clone() as Arc<dyn Provider>, openai.clone()],
        Box::new(store),
    );
    Fixture {
        chat,
        anthropic,
        openai,
    }
}

fn model(provider: &str, id: &str) -> ModelRef {
    ModelRef {
        provider: provider.into(),
        id: id.into(),
    }
}

/// Sends `outgoing` and returns the reply's text.
fn run(outgoing: &Outgoing) -> String {
    let mut text = String::new();
    outgoing
        .run(&mut |delta| {
            if let Delta::Text(piece) = delta {
                text.push_str(&piece);
            }
        })
        .unwrap();
    text
}

/// Runs `prompt` to the end and records the exchange, as the shell does.
fn exchange(chat: &mut Chat, prompt: &str) -> Result<String, Denied> {
    let text = run(&chat.submit(prompt)?);
    chat.finish(&text);
    Ok(text)
}

fn user(text: &str) -> Message {
    Message::User(text.into())
}

fn assistant(text: &str) -> Message {
    Message::Assistant(text.into())
}

#[test]
fn login_reads_the_catalog_with_the_stored_key_and_sends_no_conversation() {
    let mut f = fixture();
    let logged = f.chat.login("anthropic").unwrap();
    assert_eq!(
        logged,
        LoggedIn {
            name: "Anthropic".into(),
            login: Login::Adopted(model("anthropic", "anthropic-default")),
        }
    );
    assert_eq!(f.anthropic.logins(), [ANTHROPIC_KEY]);
    assert_eq!(f.anthropic.requests(), []);
    assert_eq!(f.chat.billing(), Some(Billing::ApiUsage));
    assert_eq!(
        f.chat.login("nowhere"),
        Err(LoginError::UnknownProvider("nowhere".into()))
    );
    let lonely = Recording::new("openai", "OpenAI", &[], None).shared();
    let mut chat = Chat::new(
        vec![lonely as Arc<dyn Provider>],
        Box::new(Memory::default()),
    );
    assert_eq!(
        chat.login("openai"),
        Err(LoginError::NoCredential("OpenAI".into()))
    );
}

#[test]
fn an_empty_session_without_a_default_model_stays_unset() {
    let quiet = Recording::new("openai", "OpenAI", &["openai-default"], None).shared();
    let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
    let mut chat = Chat::new(vec![quiet.clone() as Arc<dyn Provider>], Box::new(store));
    assert_eq!(chat.login("openai").unwrap().login, Login::AccessOnly);
    assert_eq!(chat.active(), None);
    assert_eq!(chat.submit("Hello.").unwrap_err(), Denied::NoModel);
    assert_eq!(quiet.requests(), []);
}

#[test]
fn the_scenario_routes_three_prompts_and_transfers_history_once_confirmed() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    assert_eq!(
        exchange(&mut f.chat, "First prompt.").unwrap(),
        "Anthropic reply 1."
    );
    assert_eq!(f.chat.login("openai").unwrap().login, Login::Kept);
    assert_eq!(
        exchange(&mut f.chat, "Second prompt.").unwrap(),
        "Anthropic reply 2."
    );
    let target = model("openai", "openai-default");
    let consent = |messages| {
        Choice::Confirm(crate::domain::session::Consent {
            target: target.clone(),
            messages,
        })
    };
    assert_eq!(f.chat.choose("openai::openai-default"), Ok(consent(4)));
    assert_eq!(f.chat.cancel(), Some(target.clone()));
    assert_eq!(
        f.chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    assert_eq!(f.chat.choose("openai::openai-default"), Ok(consent(4)));
    assert_eq!(f.chat.confirm(), Some(target.clone()));
    // Accepting sends nothing.
    assert_eq!(f.openai.requests(), []);
    assert_eq!(f.anthropic.requests().len(), 2);
    assert_eq!(
        exchange(&mut f.chat, "Third prompt.").unwrap(),
        "OpenAI reply 1."
    );
    assert_eq!(
        f.anthropic.requests(),
        [
            Request {
                model: "anthropic-default".into(),
                messages: vec![user("First prompt.")],
            },
            Request {
                model: "anthropic-default".into(),
                messages: vec![
                    user("First prompt."),
                    assistant("Anthropic reply 1."),
                    user("Second prompt."),
                ],
            },
        ]
    );
    assert_eq!(
        f.openai.requests(),
        [Request {
            model: "openai-default".into(),
            messages: vec![
                user("First prompt."),
                assistant("Anthropic reply 1."),
                user("Second prompt."),
                assistant("Anthropic reply 2."),
                user("Third prompt."),
            ],
        }]
    );
    for request in f.anthropic.requests().iter().chain(&f.openai.requests()) {
        let text = format!("{request:?}");
        assert!(!text.contains(ANTHROPIC_KEY) && !text.contains(OPENAI_KEY));
    }
}

#[test]
fn a_switch_during_the_first_turn_waits_for_its_end_and_then_asks_for_consent() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    // The first prompt is dispatched and its reply has not arrived.
    let first = f.chat.submit("First prompt.").unwrap();
    let target = model("openai", "openai-default");
    assert_eq!(
        f.chat.choose("openai::openai-default"),
        Ok(Choice::Wait(target.clone()))
    );
    assert_eq!(
        f.chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    assert_eq!(f.chat.pending(), None);
    assert_eq!(f.chat.confirm(), None);
    assert_eq!(
        f.chat.choose_headless("openai::openai-default"),
        Err(Refused::Consent {
            model: target.clone(),
            name: "OpenAI".into(),
        })
    );
    // The running Turn keeps its destination; its exchange joins the history.
    let reply = run(&first);
    f.chat.finish(&reply);
    assert_eq!(
        f.chat.choose("openai::openai-default"),
        Ok(Choice::Confirm(crate::domain::session::Consent {
            target: target.clone(),
            messages: 2,
        }))
    );
    assert_eq!(f.chat.confirm(), Some(target));
    exchange(&mut f.chat, "Second prompt.").unwrap();
    assert_eq!(
        f.anthropic.requests(),
        [Request {
            model: "anthropic-default".into(),
            messages: vec![user("First prompt.")],
        }]
    );
    assert_eq!(
        f.openai.requests(),
        [Request {
            model: "openai-default".into(),
            messages: vec![
                user("First prompt."),
                assistant("Anthropic reply 1."),
                user("Second prompt."),
            ],
        }]
    );
}

#[test]
fn a_login_during_the_first_turn_adopts_no_default_model() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    let first = f.chat.submit("First prompt.").unwrap();
    f.chat.logout("anthropic");
    assert_eq!(f.chat.login("openai").unwrap().login, Login::AccessOnly);
    assert_eq!(f.chat.active(), None);
    // The dispatched request still completes with the credential it was sent with.
    let reply = run(&first);
    f.chat.finish(&reply);
    assert_eq!(f.chat.history().len(), 2);
    assert_eq!(
        f.chat.submit("Second prompt.").unwrap_err(),
        Denied::NoModel
    );
    assert_eq!(f.openai.requests(), []);
    assert_eq!(f.anthropic.requests().len(), 1);
}

#[test]
fn a_consent_overtaken_by_a_prompt_selects_nothing() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    exchange(&mut f.chat, "First prompt.").unwrap();
    assert!(matches!(
        f.chat.choose("openai::openai-default"),
        Ok(Choice::Confirm(_))
    ));
    exchange(&mut f.chat, "Second prompt.").unwrap();
    assert_eq!(f.chat.confirm(), None);
    assert_eq!(
        f.chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    exchange(&mut f.chat, "Third prompt.").unwrap();
    assert_eq!(f.openai.requests(), []);
    assert_eq!(f.anthropic.requests().len(), 3);
}

#[test]
fn a_prompt_is_refused_while_a_turn_runs() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    let first = f.chat.submit("First prompt.").unwrap();
    assert_eq!(
        f.chat.submit("Second prompt.").unwrap_err(),
        Denied::TurnRunning
    );
    let reply = run(&first);
    f.chat.finish(&reply);
    exchange(&mut f.chat, "Second prompt.").unwrap();
    assert_eq!(
        f.anthropic.requests()[1].messages,
        [
            user("First prompt."),
            assistant("Anthropic reply 1."),
            user("Second prompt."),
        ]
    );
}

#[test]
fn a_bare_id_in_both_catalogs_fails_and_a_qualified_one_sends_only_the_id() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    let before = f.chat.active().cloned();
    assert_eq!(
        f.chat.choose("org/model"),
        Err(Unresolved::Ambiguous {
            id: "org/model".into(),
            providers: vec!["anthropic".into(), "openai".into()],
        })
    );
    assert_eq!(f.chat.active(), before.as_ref());
    assert_eq!(f.chat.pending(), None);
    assert_eq!(
        f.chat.choose("openai::org/model"),
        Ok(Choice::Selected(model("openai", "org/model")))
    );
    exchange(&mut f.chat, "Hello.").unwrap();
    assert_eq!(f.anthropic.requests(), []);
    assert_eq!(f.openai.requests()[0].model, "org/model");
    // Only the first '::' names the Provider.
    assert_eq!(
        f.chat.resolve("openai::org::model"),
        Ok(model("openai", "org::model"))
    );
    assert_eq!(
        f.chat.resolve("org::model"),
        Err(Unresolved::NoProvider("org".into()))
    );
}

#[test]
fn a_headless_transfer_fails_before_dispatch_and_changes_nothing() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    exchange(&mut f.chat, "First prompt.").unwrap();
    let refused = f
        .chat
        .choose_headless("openai::openai-default")
        .unwrap_err();
    assert_eq!(
        refused,
        Refused::Consent {
            model: model("openai", "openai-default"),
            name: "OpenAI".into(),
        }
    );
    assert_eq!(
        f.chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    assert_eq!(f.chat.pending(), None);
    assert_eq!(f.openai.requests(), []);
    // Without history, a headless selection applies.
    let mut fresh = fixture();
    fresh.chat.login("openai").unwrap();
    assert_eq!(
        fresh.chat.choose_headless("openai::openai-other"),
        Ok(model("openai", "openai-other"))
    );
}

#[test]
fn helpers_send_nothing_until_a_submitted_prompt_and_never_to_another_provider() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    for intent in [
        Intent::Compaction,
        Intent::Suggestion,
        Intent::Fallback,
        Intent::Delegated,
    ] {
        assert_eq!(
            f.chat.helper(intent, "anthropic").unwrap_err(),
            Denied::AwaitingPrompt
        );
    }
    exchange(&mut f.chat, "First prompt.").unwrap();
    f.chat.choose("openai::openai-default").unwrap();
    f.chat.confirm();
    // A same-Provider change does not release the wait.
    f.chat.choose("openai::openai-other").unwrap();
    for intent in [Intent::Compaction, Intent::Suggestion, Intent::Fallback] {
        assert_eq!(
            f.chat.helper(intent, "openai").unwrap_err(),
            Denied::AwaitingPrompt
        );
    }
    assert_eq!(f.openai.requests(), []);
    exchange(&mut f.chat, "Second prompt.").unwrap();
    let helper = f.chat.helper(Intent::Compaction, "openai").unwrap();
    assert_eq!(helper.recipient(), "openai");
    assert_eq!(
        f.chat.helper(Intent::Delegated, "anthropic").unwrap_err(),
        Denied::OtherProvider {
            recipient: "anthropic".into(),
            active: "openai".into(),
        }
    );
    assert_eq!(f.anthropic.requests().len(), 1);
    assert_eq!(f.openai.requests().len(), 1);
}

#[test]
fn a_removed_credential_unsets_the_model_and_a_second_login_adopts_nothing() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    exchange(&mut f.chat, "First prompt.").unwrap();
    f.chat.logout("anthropic");
    assert_eq!(f.chat.active(), None);
    assert_eq!(f.chat.history().len(), 2);
    assert_eq!(f.chat.login("openai").unwrap().login, Login::AccessOnly);
    assert_eq!(f.chat.active(), None);
    assert_eq!(
        f.chat.submit("Second prompt.").unwrap_err(),
        Denied::NoModel
    );
    assert!(matches!(
        f.chat.choose("openai::openai-default"),
        Ok(Choice::Confirm(_))
    ));
    f.chat.cancel();
    assert_eq!(f.chat.active(), None);
    assert_eq!(f.openai.requests(), []);
    assert_eq!(f.anthropic.requests().len(), 1);
}

/// The comparator shows the model its configuration names before any login (evidence
/// 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key and x-origin-project-no-key). The launch
/// selects it in the empty Session; nothing is sent to it until a login gives access, and that
/// login keeps it, as does a login to another Provider with a Default Model.
#[test]
fn a_configured_model_without_access_is_selected_and_sends_nothing_until_a_login() {
    let mut f = fixture();
    // An explicit selection needs access.
    assert_eq!(
        f.chat.resolve("anthropic::claude-haiku-4-5"),
        Err(Unresolved::NoProvider("anthropic".into()))
    );
    // Both Providers are known and neither has access: a bare ID names no one destination.
    assert_eq!(
        f.chat.configure("claude-haiku-4-5"),
        Err(Unresolved::Ambiguous {
            id: "claude-haiku-4-5".into(),
            providers: vec!["anthropic".into(), "openai".into()],
        })
    );
    let configured = model("anthropic", "claude-haiku-4-5");
    assert_eq!(
        f.chat.configure("anthropic::claude-haiku-4-5"),
        Ok(Choice::Selected(configured.clone()))
    );
    assert_eq!(f.chat.active(), Some(&configured));
    assert_eq!(f.chat.billing(), Some(Billing::ApiUsage));
    assert_eq!(
        f.chat.submit("Hello.").unwrap_err(),
        Denied::NotLoggedIn("anthropic".into())
    );
    assert_eq!(
        f.chat.helper(Intent::Compaction, "anthropic").unwrap_err(),
        Denied::NotLoggedIn("anthropic".into())
    );
    assert_eq!(f.chat.history(), []);
    assert_eq!(f.chat.login("openai").unwrap().login, Login::Kept);
    assert_eq!(f.chat.active(), Some(&configured));
    assert_eq!(f.chat.login("anthropic").unwrap().login, Login::Kept);
    exchange(&mut f.chat, "Hello.").unwrap();
    assert_eq!(
        f.anthropic.requests(),
        [Request {
            model: "claude-haiku-4-5".into(),
            messages: vec![user("Hello.")],
        }]
    );
    assert_eq!(f.openai.requests(), []);
    // With access, the configured ID resolves as a selection does.
    let mut lone = fixture();
    lone.chat.login("openai").unwrap();
    assert_eq!(
        lone.chat.resolve_configured("openai-other"),
        Ok(model("openai", "openai-other"))
    );
    assert_eq!(
        lone.chat.resolve_configured("claude-haiku-4-5"),
        Ok(model("anthropic", "claude-haiku-4-5"))
    );
    assert_eq!(
        lone.chat.resolve_configured("nowhere::m"),
        Err(Unresolved::NoProvider("nowhere".into()))
    );
}

#[test]
fn an_unavailable_model_is_unset_and_no_longer_resolves() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    exchange(&mut f.chat, "First prompt.").unwrap();
    f.chat
        .forget_model(&model("anthropic", "anthropic-default"));
    assert_eq!(f.chat.active(), None);
    assert_eq!(
        f.chat.resolve("anthropic-default"),
        Err(Unresolved::Unknown("anthropic-default".into()))
    );
    assert_eq!(f.chat.submit("Again.").unwrap_err(), Denied::NoModel);
    // A second Provider with a Default Model logs in: it adds access only.
    assert_eq!(f.chat.login("openai").unwrap().login, Login::AccessOnly);
    assert_eq!(f.chat.active(), None);
    assert!(matches!(
        f.chat.choose("openai::openai-default"),
        Ok(Choice::Confirm(_))
    ));
    f.chat.cancel();
    assert_eq!(f.chat.active(), None);
    assert_eq!(f.openai.requests(), []);
    assert_eq!(f.anthropic.requests().len(), 1);
}
