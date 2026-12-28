//! The chat use cases against two recording Providers and an in-memory credential store (seam
//! S3).

use std::sync::Arc;

use super::*;
use crate::adapters::output::credentials::tests::{Refusing, Scrambling};
use crate::adapters::output::credentials::{self, Memory, Protected};
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::recording::Recording;

const ANTHROPIC_KEY: &str = "test-anthropic-key-p06";
const OPENAI_KEY: &str = "test-openai-key-p06";

impl Chat {
    /// The request of a helper (a suggestion, a fallback, a delegated task) to
    /// `recipient`, carrying the history. Every helper passes the same check.
    fn helper(&self, recipient: &str) -> Result<Outgoing, Denied> {
        self.history_request(self.session.dispatch(recipient)?)
    }
}

#[test]
fn short_keys_are_masked_only_where_the_text_names_a_credential() {
    let mask = CredentialMask::default();
    mask.include("openai", &Credential::api_key("ollama"));
    mask.include("openai", &Credential::api_key("setup"));
    assert_eq!(
        mask.redact("Follow basic setup for this project."),
        "Follow basic setup for this project."
    );
    assert_eq!(
        mask.redact("Authorization: Basic setup"),
        "Authorization: Basic <token>"
    );
    assert_eq!(
        mask.redact(r#"{"apiKey": "setup"}"#),
        r#"{"apiKey": "<token>"}"#
    );
    assert_eq!(
        mask.redact("?api_key=setup&lang=en"),
        "?api_key=<token>&lang=en"
    );
    mask.include("anthropic", &Credential::api_key("x"));
    assert_eq!(
        mask.redact("Which ollama model is next?"),
        "Which ollama model is next?"
    );
    assert_eq!(
        mask.redact("OPENAI_API_KEY=ollama; Authorization: Bearer x; \"api_key\": \"ollama\""),
        "OPENAI_API_KEY=<token>; Authorization: Bearer <token>; \"api_key\": \"<token>\""
    );
    assert_eq!(
        mask.redact("OPENAI_API_KEY=ollama-test"),
        "OPENAI_API_KEY=ollama-test"
    );
}

#[test]
fn short_keys_are_masked_in_flags_fields_and_authorization_examples() {
    let mask = CredentialMask::default();
    mask.include("openai", &Credential::api_key("x"));
    mask.include("openai", &Credential::api_key("instruments"));
    let cases = [
        ("tool --api-key x", "tool --api-key <token>"),
        ("tool --api-key=x", "tool --api-key=<token>"),
        ("tool --token 'x'", "tool --token '<token>'"),
        ("token=x", "token=<token>"),
        (r#"{"token": "x"}"#, r#"{"token": "<token>"}"#),
        ("auth_token=x", "auth_token=<token>"),
        ("password=x", "password=<token>"),
        ("curl -u :x", "curl -u :<token>"),
        ("curl --user 'fixture:x'", "curl --user 'fixture:<token>'"),
        (
            "https://example.test/?key=x&sort=x",
            "https://example.test/?key=<token>&sort=x",
        ),
        (
            "https://example.test/?a=x&key=x",
            "https://example.test/?a=x&key=<token>",
        ),
        (
            r#"{"Authorization": "Bearer x"}"#,
            r#"{"Authorization": "Bearer <token>"}"#,
        ),
        (
            r#"{"Authorization": "Basic x"}"#,
            r#"{"Authorization": "Basic <token>"}"#,
        ),
        (
            r#"curl -H 'Authorization: bearer x'"#,
            r#"curl -H 'Authorization: bearer <token>'"#,
        ),
        ("Authorization: Token x", "Authorization: Token <token>"),
        ("X-Auth: Bearer x", "X-Auth: Bearer <token>"),
        (
            r#"export AUTH="Bearer x""#,
            r#"export AUTH="Bearer <token>""#,
        ),
        (
            "Use Bearer x for the gateway.",
            "Use Bearer x for the gateway.",
        ),
        ("Bearer x.", "Bearer <token>."),
        ("Bearer x/", "Bearer <token>/"),
        ("Bearer x.more", "Bearer x.more"),
        ("Bearer x/path", "Bearer x/path"),
        (
            "Authorization: Bearer x.more",
            "Authorization: Bearer x.more",
        ),
        (
            "Bonds are bearer instruments.",
            "Bonds are bearer instruments.",
        ),
        (
            "Bearer instruments belong here.",
            "Bearer instruments belong here.",
        ),
        (
            r#"Our article is titled "Bearer instruments"."#,
            r#"Our article is titled "Bearer instruments"."#,
        ),
        ("tool --api-key 'x extra'", "tool --api-key 'x extra'"),
        (r#"password="x extra""#, r#"password="x extra""#),
        ("tool --api-key xyz", "tool --api-key xyz"),
        ("ordinary -u :x", "ordinary -u :x"),
        (
            "Go to key=x in the settings.",
            "Go to key=x in the settings.",
        ),
    ];
    let mismatches: Vec<_> = cases
        .into_iter()
        .filter_map(|(text, expected)| {
            let actual = mask.redact(text);
            (actual != expected).then_some((text, expected, actual))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    assert_eq!(
        mask.redact_field("Authorization", "Token x"),
        "Token <token>"
    );
    assert_eq!(mask.redact_field("password", "x"), "<token>");
    assert_eq!(mask.redact_field("token", "x"), "<token>");
    assert_eq!(mask.redact_field("token", "x extra"), "x extra");
    assert_eq!(
        mask.redact_field("Authorization", "Basic x"),
        "Basic <token>"
    );
    assert_eq!(
        mask.redact_field("Authorization", "Bearer x"),
        "Bearer <token>"
    );
}

/// A TaskStop's journal record holds the stopped command masked in both places: in the object
/// its toolUseResult keeps, and in its result content, that object's JSON text, where the
/// secret's quotes are escaped.
#[test]
fn a_task_stop_record_is_masked_in_its_object_and_in_its_text() {
    use crate::application::session::{Journal, Recorder, ToolRecord};
    use crate::application::tools::bash;
    use crate::domain::action::{Content, ToolResult};
    use crate::domain::journal::Record;
    use std::sync::Mutex;

    type Kept = Arc<Mutex<Vec<(Record, Option<serde_json::Value>)>>>;
    struct Keeping(Kept);
    impl Journal for Keeping {
        fn append(&mut self, record: &Record) -> Result<(), String> {
            self.0.lock().unwrap().push((record.clone(), None));
            Ok(())
        }

        fn append_tool(&mut self, record: &Record, detail: ToolRecord<'_>) -> Result<(), String> {
            let used = match detail {
                ToolRecord::Stop(value) => Some(value),
                _ => None,
            };
            self.0.lock().unwrap().push((record.clone(), used));
            Ok(())
        }
    }

    let mask = CredentialMask::default();
    mask.include("openai", &Credential::api_key("short12345"));
    let kept = Kept::default();
    let mut recorder = Recorder::new(Box::new(Keeping(kept.clone())));
    recorder.protect(&mask);
    let content = bash::stopped("b1", r#"API_KEY="short12345" ./serve.sh"#);
    let result = ToolResult::ran("stop", content.clone(), None);
    let used = bash::stop_record(&content, true).unwrap();
    recorder
        .tool(
            &Message::UserBlocks(vec![Content::ToolResult(result)]),
            ToolRecord::Stop(used),
        )
        .unwrap();

    let kept = kept.lock().unwrap();
    let [(Record::Message(Message::UserBlocks(blocks)), Some(used))] = kept.as_slice() else {
        panic!("one stop record: {kept:?}");
    };
    let masked = r#"API_KEY="<token>" ./serve.sh"#;
    assert_eq!(used["command"], masked);
    assert_eq!(
        used["message"],
        format!("Successfully stopped task: b1 ({masked})")
    );
    let [Content::ToolResult(result)] = blocks.as_slice() else {
        panic!("one result: {blocks:?}");
    };
    assert_eq!(result.content, used.to_string());
    assert!(!result.content.contains("short12345"));
}

#[test]
fn a_configured_key_is_known_even_before_the_provider_connects() {
    let mut f = fixture();
    f.chat
        .use_environment("openai", "OPENAI_API_KEY", Credential::api_key(OPENAI_KEY));
    assert_eq!(f.chat.credential_mask().redact(OPENAI_KEY), "<token>");
}

#[test]
fn a_saved_key_is_known_when_its_provider_login_fails() {
    struct RefusesLogin;
    impl Provider for RefusesLogin {
        fn id(&self) -> &str {
            "openai"
        }

        fn name(&self) -> &str {
            "OpenAI"
        }

        fn connect(&self, credential: &Credential) -> Result<Catalog, String> {
            assert_eq!(credential.secret(), OPENAI_KEY);
            Err("The recording Provider refused the key.".into())
        }

        fn stream(
            &self,
            _: &Request,
            _: &Credential,
            _: &mut dyn FnMut(Delta),
            _: &mut dyn FnMut(crate::domain::turn::Event),
            _: &Interrupt,
        ) -> Result<Reply, TurnError> {
            unreachable!("login is the only operation in this test")
        }
    }

    let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
    let mut chat = Chat::new(vec![Arc::new(RefusesLogin)], Box::new(store));
    assert!(matches!(
        chat.login("openai"),
        Err(LoginError::Failed { .. })
    ));
    assert_eq!(chat.credential_mask().redact(OPENAI_KEY), "<token>");
}

#[test]
fn masks_cover_long_multibyte_keys_and_do_not_need_a_reconnect() {
    let mask = CredentialMask::default();
    let key = format!("🔑{}", "a".repeat(1536));
    let other = format!("α{key}");
    let text = format!("{}\n{other}\n{key}\n", "あ".repeat(1_024));
    let observer = mask.clone();
    mask.include("anthropic", &Credential::api_key(&key));
    mask.include("openai", &Credential::api_key(&other));
    assert_eq!(
        observer.redact(&text),
        format!("{}\n<token>\n<token>\n", "あ".repeat(1_024))
    );
}

#[test]
fn the_connected_mask_observes_a_rotated_subscription_grant_before_recording() {
    let provider = fixture().anthropic;
    let plan = |access, refresh| {
        Credential::oauth(
            serde_json::json!({
                "plan_provider": "anthropic",
                "access_token": access,
                "refresh_token": refresh,
            }),
            Some("plan".into()),
        )
        .unwrap()
    };
    let previous = plan(
        "old-access-token-for-mask-test",
        "old-refresh-token-for-mask-test",
    );
    let fresh = plan(
        "new-access-token-for-mask-test",
        "new-refresh-token-for-mask-test",
    );
    let store = Memory::default().with("anthropic", previous);
    let mut chat = Chat::new(vec![provider], Box::new(store));
    chat.login("anthropic").unwrap();
    let mask = chat.credential_mask().clone();
    let outgoing = chat.submit("One request.").unwrap();
    outgoing.credential.note_rotation("anthropic", &fresh);
    assert_eq!(
        mask.redact("old-access-token-for-mask-test new-access-token-for-mask-test new-refresh-token-for-mask-test"),
        "<token> <token> <token>"
    );
}

#[test]
fn changing_the_saved_default_cannot_move_an_open_conversation() {
    use credentials::Change;
    let scratch = Scratch::new("account-default");
    let file = scratch.0.join("accounts.json");
    let mut store = Protected::at(Some(file.clone()), Scrambling);
    for label in ["first", "second"] {
        store
            .change(
                "openai",
                Change::Add(label, &Credential::api_key(label), false),
            )
            .unwrap();
    }
    let mock = fixture().openai;
    let mut chat = Chat::new(vec![mock.clone()], Box::new(store));
    chat.login("openai").unwrap();
    exchange(&mut chat, "first prompt").unwrap();
    let mut other = Protected::at(Some(file), Scrambling);
    other.change("openai", Change::Use("second")).unwrap();
    exchange(&mut chat, "next prompt").unwrap();
    assert_eq!(mock.keys(), ["first", "first"]);
    assert!(chat.logout("openai").is_err());
    assert_eq!(other.accounts("openai").unwrap().len(), 2);
}

#[test]
fn rotating_an_account_requires_consent_and_only_dispatch_advances_the_cursor() {
    use crate::application::combo::parse_combos;
    let mut f = fixture();
    let settings = serde_json::json!({"combos":{"team":{"strategy":"round-robin","targets":[
        {"provider":"openai","model":"org/model","account":"work"},
        {"provider":"openai","model":"org/model","account":"other"}
    ]}}});
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    f.chat
        .select_combo(
            combo,
            vec![Credential::api_key("work"), Credential::api_key("other")],
        )
        .unwrap();
    let _ = f.chat.submit("cancelled before dispatch").unwrap();
    f.chat.fail();
    let sent = f.chat.submit("first").unwrap();
    let reply = sent.run(&mut |_| {}, &Interrupt::default()).unwrap();
    f.chat.finish(&reply.text);
    assert_eq!(f.openai.keys(), ["work"]);
    assert!(matches!(
        f.chat.submit("second"),
        Err(Denied::OtherProvider { .. })
    ));
    f.chat.answer_combo(false);
    assert!(matches!(
        f.chat.submit("second"),
        Err(Denied::OtherProvider { .. })
    ));
    assert_eq!(f.openai.keys(), ["work"]);
    f.chat.answer_combo(true);
    let sent = f.chat.submit("second").unwrap();
    sent.run(&mut |_| {}, &Interrupt::default()).unwrap();
    assert_eq!(f.openai.keys(), ["work", "other"]);
    assert_eq!(f.openai.requests()[1].messages.len(), 3);
}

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
        .run(
            &mut |delta| {
                if let Delta::Text(piece) = delta {
                    text.push_str(&piece);
                }
            },
            &Interrupt::default(),
        )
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
            reports: false,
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
                tools: vec![],
                context: Default::default(),
                messages: vec![user("First prompt.")],
            },
            Request {
                model: "anthropic-default".into(),
                tools: vec![],
                context: Default::default(),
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
            tools: vec![],
            context: Default::default(),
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
            reports: false,
        }))
    );
    assert_eq!(f.chat.confirm(), Some(target));
    exchange(&mut f.chat, "Second prompt.").unwrap();
    assert_eq!(
        f.anthropic.requests(),
        [Request {
            model: "anthropic-default".into(),
            tools: vec![],
            context: Default::default(),
            messages: vec![user("First prompt.")],
        }]
    );
    assert_eq!(
        f.openai.requests(),
        [Request {
            model: "openai-default".into(),
            tools: vec![],
            context: Default::default(),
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
    f.chat.logout("anthropic").unwrap();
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

/// A bare `--model org/model` at launch, where no Provider is active yet, is ambiguous (ADR 0036);
/// `/model org/model` goes to the active Provider, which serves it.
#[test]
fn a_bare_id_in_both_catalogs_fails_and_a_qualified_one_sends_only_the_id() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    let before = f.chat.active().cloned();
    let ambiguous = Unresolved::Ambiguous {
        id: "org/model".into(),
        providers: vec!["anthropic".into(), "openai".into()],
    };
    assert_eq!(
        f.chat.choose_headless("org/model"),
        Err(Refused::Unresolved(ambiguous))
    );
    assert_eq!(f.chat.active(), before.as_ref());
    assert_eq!(f.chat.pending(), None);
    assert_eq!(
        f.chat.choose("org/model"),
        Ok(Choice::Selected(model("anthropic", "org/model")))
    );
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
        Ok("openai-other".to_owned())
    );
    assert_eq!(fresh.chat.active(), Some(&model("openai", "openai-other")));
}

#[test]
fn helpers_send_nothing_until_a_submitted_prompt_and_never_to_another_provider() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat.login("openai").unwrap();
    // Compaction, a suggestion, a fallback or a delegated task: every helper is checked alike.
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
        Denied::AwaitingPrompt
    );
    exchange(&mut f.chat, "First prompt.").unwrap();
    f.chat.choose("openai::openai-default").unwrap();
    f.chat.confirm();
    // A same-Provider change does not release the wait.
    f.chat.choose("openai::openai-other").unwrap();
    assert_eq!(f.chat.helper("openai").unwrap_err(), Denied::AwaitingPrompt);
    assert_eq!(f.openai.requests(), []);
    exchange(&mut f.chat, "Second prompt.").unwrap();
    let helper = f.chat.helper("openai").unwrap();
    assert_eq!(helper.recipient(), "openai");
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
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
    f.chat.logout("anthropic").unwrap();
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
/// keeps it in the empty Session; nothing is sent until a login gives access. That login keeps it
/// when the Provider serves it and otherwise takes the Provider's Default Model (ADR 0036).
#[test]
fn a_configured_model_without_access_is_selected_and_sends_nothing_until_a_login() {
    let both = |id: &str| {
        Denied::NotLoggedIn(Unconnected {
            id: id.into(),
            providers: vec!["anthropic".into(), "openai".into()],
        })
    };
    let mut f = fixture();
    // An explicit selection needs access.
    assert_eq!(
        f.chat.resolve("anthropic::claude-haiku-4-5"),
        Err(Unresolved::NotConnected(Unconnected {
            id: "claude-haiku-4-5".into(),
            providers: vec!["anthropic".into()],
        }))
    );
    // Neither Provider has access, and both list every ID while their catalogs are unread.
    assert_eq!(
        f.chat.choose_headless("claude-haiku-4-5"),
        Ok("claude-haiku-4-5".to_owned())
    );
    assert_eq!(f.chat.active(), None);
    assert_eq!(f.chat.model_id(), Some("claude-haiku-4-5"));
    assert_eq!(f.chat.billing(), Some(Billing::ApiUsage));
    assert_eq!(
        f.chat.submit("Hello.").unwrap_err(),
        both("claude-haiku-4-5")
    );
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
        both("claude-haiku-4-5")
    );
    assert_eq!(f.chat.history(), []);
    // OpenAI's catalog does not list it: its Default Model replaces it, naming both.
    assert_eq!(
        f.chat.login("openai").unwrap().login,
        Login::Replaced {
            configured: "claude-haiku-4-5".into(),
            model: model("openai", "openai-default"),
        }
    );
    assert_eq!(f.chat.active(), Some(&model("openai", "openai-default")));
    // A Model the Provider's catalog lists stays, and the next prompt goes to it.
    let mut f = fixture();
    f.chat.choose_headless("anthropic-other").unwrap();
    assert_eq!(f.chat.login("anthropic").unwrap().login, Login::Kept);
    assert_eq!(
        f.chat.active(),
        Some(&model("anthropic", "anthropic-other"))
    );
    assert_eq!(f.chat.login("openai").unwrap().login, Login::Kept);
    exchange(&mut f.chat, "Hello.").unwrap();
    assert_eq!(
        f.anthropic.requests(),
        [Request {
            model: "anthropic-other".into(),
            messages: vec![user("Hello.")],
            tools: vec![],
            context: Default::default(),
        }]
    );
    assert_eq!(f.openai.requests(), []);
    // A qualified configured ID names one Provider; a login there that does not list it takes its
    // Default Model.
    let mut f = fixture();
    f.chat
        .choose_headless("anthropic::claude-haiku-4-5")
        .unwrap();
    assert_eq!(
        f.chat.login("anthropic").unwrap().login,
        Login::Replaced {
            configured: "claude-haiku-4-5".into(),
            model: model("anthropic", "anthropic-default"),
        }
    );
    // With access to a Provider that does not list it, the configured ID still waits for the
    // one that does, and replaces the Default Model the launch's login adopted.
    let mut lone = fixture();
    lone.chat.login("openai").unwrap();
    assert_eq!(
        lone.chat.choose_headless("openai-other"),
        Ok("openai-other".to_owned())
    );
    assert_eq!(lone.chat.active(), Some(&model("openai", "openai-other")));
    let mut lone = fixture();
    lone.chat.login("openai").unwrap();
    assert_eq!(
        lone.chat.choose_headless("claude-haiku-4-5"),
        Ok("claude-haiku-4-5".to_owned())
    );
    assert_eq!(lone.chat.active(), None);
    assert_eq!(
        lone.chat.submit("Hello.").unwrap_err(),
        Denied::NotLoggedIn(Unconnected {
            id: "claude-haiku-4-5".into(),
            providers: vec!["anthropic".into()],
        })
    );
    assert_eq!(
        lone.chat.choose_headless("nowhere::m"),
        Err(Refused::Unresolved(Unresolved::NoProvider(
            "nowhere".into()
        )))
    );
}

/// ADR 0036's one resolver: a bare ID goes to the active Provider when it serves it, else to the
/// one connected Provider that serves it; one only Providers without access list names them.
#[test]
fn the_one_resolver_prefers_the_active_provider_and_names_providers_without_access() {
    let mut f = fixture();
    let without = |id: &str, providers: &[&str]| {
        Err(Unresolved::NotConnected(Unconnected {
            id: id.into(),
            providers: providers
                .iter()
                .map(|provider| provider.to_string())
                .collect(),
        }))
    };
    assert_eq!(
        f.chat.choose("org/model"),
        without("org/model", &["anthropic", "openai"])
    );
    f.chat.login("openai").unwrap();
    assert_eq!(
        f.chat.choose("anthropic-other"),
        without("anthropic-other", &["anthropic"])
    );
    assert_eq!(
        f.chat.resolve("org/model"),
        Ok(model("openai", "org/model"))
    );
    assert_eq!(
        f.chat.resolve("nowhere::m"),
        Err(Unresolved::NoProvider("nowhere".into()))
    );
    f.chat.login("anthropic").unwrap();
    // The active Provider is OpenAI's, whose Default Model the first login adopted.
    assert_eq!(f.chat.active(), Some(&model("openai", "openai-default")));
    assert_eq!(
        f.chat.choose("org/model"),
        Ok(Choice::Selected(model("openai", "org/model")))
    );
    assert_eq!(
        f.chat.choose("anthropic-other"),
        Ok(Choice::Selected(model("anthropic", "anthropic-other")))
    );
    assert_eq!(
        f.chat.choose("org/model"),
        Ok(Choice::Selected(model("anthropic", "org/model")))
    );
    assert_eq!(f.anthropic.requests(), []);
    assert_eq!(f.openai.requests(), []);
}

/// Spec f12 R12: a sub-agent's Model family names a Model of the Provider of the Turn's Model.
/// On a Provider that lists none, the family resolves as an ID and is refused as before, even
/// where another connected Provider lists a member; any other selection resolves as an ID.
#[test]
fn a_sub_agents_family_resolves_on_the_provider_of_the_turns_model() {
    let listing = Recording::new("listing", "Listing", &["main", "claude-haiku-4-5"], None);
    let other = Recording::new("other", "Other", &["claude-sonnet-4-6"], None);
    let store = Memory::default()
        .with("listing", Credential::api_key(ANTHROPIC_KEY))
        .with("other", Credential::api_key(OPENAI_KEY));
    let providers = vec![listing.shared() as Arc<dyn Provider>, other.shared()];
    let mut chat = Chat::new(providers, Box::new(store));
    chat.login("listing").unwrap();
    chat.login("other").unwrap();
    let on_listing = chat.subagent_resolver(&model("listing", "main"));
    assert_eq!(
        on_listing("haiku"),
        Ok(model("listing", "claude-haiku-4-5"))
    );
    // A family the Provider lists no Model of keeps the Turn's Model (ADR 0001, amendment of
    // 2026-12-24), though as an ID it would resolve elsewhere or not at all.
    assert_eq!(
        chat.resolve("sonnet"),
        Err(Unresolved::Unknown("sonnet".into()))
    );
    assert_eq!(on_listing("sonnet"), Ok(model("listing", "main")));
    assert_eq!(on_listing(" Opus "), Ok(model("listing", "main")));
    // A Model ID, bare or qualified, still resolves to the Provider that lists it.
    assert_eq!(
        on_listing("claude-sonnet-4-6"),
        Ok(model("other", "claude-sonnet-4-6"))
    );
    assert_eq!(
        on_listing("other::claude-sonnet-4-6"),
        Ok(model("other", "claude-sonnet-4-6"))
    );
    let on_other = chat.subagent_resolver(&model("other", "claude-sonnet-4-6"));
    assert_eq!(on_other("sonnet"), Ok(model("other", "claude-sonnet-4-6")));
}

#[test]
fn an_unavailable_model_is_unset_and_no_longer_resolves() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    exchange(&mut f.chat, "First prompt.").unwrap();
    f.chat
        .forget_model(&model("anthropic", "anthropic-default"));
    assert_eq!(f.chat.active(), None);
    // Only OpenAI, whose catalog is unread without access, may still list it.
    assert_eq!(
        f.chat.resolve("anthropic-default"),
        Err(Unresolved::NotConnected(Unconnected {
            id: "anthropic-default".into(),
            providers: vec!["openai".into()],
        }))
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

/// A chat with both recording Providers over `store`, and the Providers.
fn chat_over(store: Box<dyn CredentialStore>) -> (Chat, Arc<Recording>, Arc<Recording>) {
    let f = fixture();
    let chat = Chat::new(
        vec![f.anthropic.clone() as Arc<dyn Provider>, f.openai.clone()],
        store,
    );
    (chat, f.anthropic, f.openai)
}

/// A credentials file under a fresh scratch folder, protected by the reversible stand-in.
fn saved(name: &str) -> (Scratch, std::path::PathBuf) {
    let scratch = Scratch::new(name);
    let file = scratch.0.join(credentials::FILE);
    (scratch, file)
}

fn scrambled(file: &std::path::Path) -> Box<dyn CredentialStore> {
    Box::new(Protected::at(Some(file.to_path_buf()), Scrambling))
}

#[test]
fn a_key_entered_at_login_is_saved_and_a_restart_logs_in_with_it() {
    let (_scratch, file) = saved("chat-reload");
    let (mut chat, anthropic, _) = chat_over(scrambled(&file));
    let logged = chat
        .save_login("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    assert_eq!(
        logged.login,
        Login::Adopted(model("anthropic", "anthropic-default"))
    );
    assert_eq!(anthropic.logins(), [ANTHROPIC_KEY]);
    assert_eq!(anthropic.requests(), []);
    assert!(!std::fs::read_to_string(&file)
        .unwrap()
        .contains(ANTHROPIC_KEY));

    // A restart: a new chat over the same file logs in with the saved key at launch.
    let (mut chat, anthropic, openai) = chat_over(scrambled(&file));
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    assert_eq!(exchange(&mut chat, "Hello.").unwrap(), "Anthropic reply 1.");
    assert_eq!(anthropic.keys(), [ANTHROPIC_KEY]);
    assert_eq!(openai.logins(), Vec::<String>::new());
    assert_eq!(
        chat.access(),
        [
            Access {
                id: "anthropic".into(),
                name: "Anthropic".into(),
                source: Ok(Some(Source::Saved)),
            },
            Access {
                id: "openai".into(),
                name: "OpenAI".into(),
                source: Ok(None),
            },
        ]
    );
}

#[test]
fn a_key_that_cannot_be_saved_changes_nothing() {
    let (_scratch, file) = saved("chat-refused");
    let (mut chat, anthropic, _) = chat_over(Box::new(Protected::at(Some(file.clone()), Refusing)));
    let error = chat
        .save_login("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap_err();
    let LoginError::NotSaved { name, reason } = error else {
        panic!("{error:?}")
    };
    assert_eq!(name, "Anthropic");
    assert!(reason.contains("the protector refused"), "{reason}");
    assert!(!file.exists());
    assert_eq!(anthropic.logins(), Vec::<String>::new());
    assert_eq!(chat.active(), None);
    assert_eq!(chat.submit("Hello.").unwrap_err(), Denied::NoModel);
    assert_eq!(chat.access()[0].source, Ok(None));
    assert_eq!(
        chat.save_login("nowhere", &Credential::api_key(ANTHROPIC_KEY)),
        Err(LoginError::UnknownProvider("nowhere".into()))
    );
}

#[test]
fn an_environment_key_comes_before_a_saved_one_and_is_never_saved() {
    const ENVIRONMENT_KEY: &str = "test-anthropic-environment-key-p07";
    let (_scratch, file) = saved("chat-environment");
    let mut store = Protected::at(Some(file.clone()), Scrambling);
    store
        .save("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    let before = std::fs::read(&file).unwrap();
    let (mut chat, anthropic, _) = chat_over(Box::new(store));
    chat.use_environment(
        "anthropic",
        "ANTHROPIC_API_KEY",
        Credential::api_key(ENVIRONMENT_KEY),
    );
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.access()[0].source,
        Ok(Some(Source::Environment("ANTHROPIC_API_KEY".into())))
    );
    exchange(&mut chat, "Hello.").unwrap();
    assert_eq!(anthropic.logins(), [ENVIRONMENT_KEY]);
    assert_eq!(anthropic.keys(), [ENVIRONMENT_KEY]);
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // Without the environment key, the saved one is in effect again.
    let (mut chat, anthropic, _) = chat_over(scrambled(&file));
    chat.login_all();
    exchange(&mut chat, "Hello.").unwrap();
    assert_eq!(anthropic.keys(), [ANTHROPIC_KEY]);
}

#[test]
fn logging_out_of_one_provider_keeps_the_other_and_the_history() {
    let (_scratch, file) = saved("chat-logout");
    let (mut chat, anthropic, openai) = chat_over(scrambled(&file));
    chat.save_login("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    chat.save_login("openai", &Credential::api_key(OPENAI_KEY))
        .unwrap();
    exchange(&mut chat, "First prompt.").unwrap();

    chat.logout("anthropic").unwrap();
    assert_eq!(chat.active(), None);
    assert_eq!(chat.history().len(), 2);
    assert_eq!(chat.submit("Again.").unwrap_err(), Denied::NoModel);
    assert_eq!(chat.access()[0].source, Ok(None));
    assert_eq!(chat.access()[1].source, Ok(Some(Source::Saved)));

    // OpenAI keeps its access, and a restart finds only its key.
    assert!(matches!(
        chat.choose("openai::openai-default"),
        Ok(Choice::Confirm(_))
    ));
    let store = Protected::at(Some(file.clone()), Scrambling);
    assert_eq!(store.load("anthropic"), Ok(None));
    let credential = store.load("openai").unwrap().unwrap();
    assert_eq!(credential.secret(), OPENAI_KEY);
    assert!(credential.revision.is_some());
    assert_eq!(anthropic.requests().len(), 1);
    assert_eq!(openai.requests(), []);

    // A logout with nothing saved succeeds; an unknown Provider is refused.
    assert_eq!(chat.logout("anthropic"), Ok(()));
    assert_eq!(
        chat.logout("nowhere"),
        Err(LogoutError::UnknownProvider("nowhere".into()))
    );
}

/// ADR 0035, as `auth logout` finds the active Provider (log in, select the configured Model as a
/// launch does, then log out of the active Provider): the Provider of the launch's configured
/// Model, with or without access to it; with none, the only connected Provider, and with none
/// connected the first Provider, as a build with one Provider counts it active. With several
/// connected and none active it names none and lists them. Nothing is sent.
#[test]
fn a_logout_naming_no_provider_takes_the_active_one() {
    let bare = |mut chat: Chat, configured: Option<&str>| {
        let _ = chat.login_all();
        if let Some(selected) = configured {
            let _ = chat.choose_headless(selected);
        }
        chat.logout_active()
    };
    let logged_out = |name: &str| Ok(BareLogout::LoggedOut(name.into()));
    let keyed = || two(&["anthropic", "openai"], &["org/model"], false);
    assert_eq!(
        bare(keyed().0, Some("openai::openai-other")),
        logged_out("OpenAI")
    );
    assert_eq!(
        bare(keyed().0, Some("anthropic::anthropic-other")),
        logged_out("Anthropic")
    );
    // No Model configured, or a configured ID that names none: both Providers list `org/model`,
    // and the chat has no Provider `nowhere`.
    for configured in [None, Some("org/model"), Some("nowhere::m"), Some("")] {
        let (chat, anthropic, openai) = keyed();
        assert_eq!(
            bare(chat, configured),
            Ok(connected(&[
                ("anthropic", "Anthropic"),
                ("openai", "OpenAI")
            ])),
            "{configured:?}"
        );
        assert_eq!(anthropic.requests(), []);
        assert_eq!(openai.requests(), []);
    }

    let chat = |store: Memory| {
        let anthropic = Recording::new("anthropic", "Anthropic", &[], None).shared();
        let openai = Recording::new("openai", "OpenAI", &[], None).shared();
        Chat::new(
            vec![anthropic as Arc<dyn Provider>, openai],
            Box::new(store),
        )
    };
    let saved = || chat(Memory::default().with("openai", Credential::api_key(OPENAI_KEY)));
    assert_eq!(bare(saved(), None), logged_out("OpenAI"));
    // A configured Model's Provider is active even without access.
    assert_eq!(
        bare(saved(), Some("anthropic::anthropic-default")),
        logged_out("Anthropic")
    );
    assert_eq!(bare(chat(Memory::default()), None), logged_out("Anthropic"));
    let mut environment = chat(Memory::default());
    environment.use_environment("openai", "OPENAI_API_KEY", Credential::api_key(OPENAI_KEY));
    assert_eq!(bare(environment, None), logged_out("OpenAI"));
}

#[test]
fn a_saved_key_that_cannot_be_read_is_an_error_not_a_login() {
    let (_scratch, file) = saved("chat-unreadable");
    let mut store = Protected::at(Some(file.clone()), Scrambling);
    store
        .save("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    // The blob was protected by another protector, which this one refuses to unprotect.
    let (mut chat, anthropic, _) = chat_over(Box::new(Protected::at(Some(file), Refusing)));
    let errors = chat.login_all();
    assert!(
        matches!(&errors[..], [LoginError::Unreadable { name, .. }] if name == "Anthropic"),
        "{errors:?}"
    );
    assert!(chat.access()[0].source.is_err());
    assert_eq!(anthropic.logins(), Vec::<String>::new());
    assert_eq!(chat.active(), None);
}

/// Anthropic and OpenAI over an in-memory store with a key for each Provider in `keyed`. Each
/// lists its two Models and `shared`; with `defaults`, each has a Default Model.
fn two(keyed: &[&str], shared: &[&str], defaults: bool) -> (Chat, Arc<Recording>, Arc<Recording>) {
    let provider = |id: &'static str, name: &'static str| {
        let mut models = vec![format!("{id}-default"), format!("{id}-other")];
        models.extend(shared.iter().map(|model| model.to_string()));
        let models: Vec<&str> = models.iter().map(String::as_str).collect();
        let default = format!("{id}-default");
        Recording::new(id, name, &models, defaults.then_some(default.as_str())).shared()
    };
    let anthropic = provider("anthropic", "Anthropic");
    let openai = provider("openai", "OpenAI");
    let mut store = Memory::default();
    for (id, key) in [("anthropic", ANTHROPIC_KEY), ("openai", OPENAI_KEY)] {
        if keyed.contains(&id) {
            store = store.with(id, Credential::api_key(key));
        }
    }
    let providers = vec![anthropic.clone() as Arc<dyn Provider>, openai.clone()];
    (Chat::new(providers, Box::new(store)), anthropic, openai)
}

fn connected(providers: &[(&str, &str)]) -> BareLogout {
    BareLogout::Unnamed(
        providers
            .iter()
            .map(|(id, name)| (id.to_string(), name.to_string()))
            .collect(),
    )
}

/// ADR 0035: a logout that names no Provider disconnects the Provider of the Active Model, as
/// naming it would; the other keeps its key and access, and the history stays.
#[test]
fn a_bare_logout_disconnects_only_the_active_provider() {
    let (mut chat, anthropic, openai) = two(&["anthropic", "openai"], &[], true);
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.active(),
        Some(&model("anthropic", "anthropic-default"))
    );
    exchange(&mut chat, "First prompt.").unwrap();

    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("Anthropic".into()))
    );
    assert_eq!(chat.active(), None);
    assert_eq!(chat.history().len(), 2);
    assert_eq!(chat.access()[0].source, Ok(None));
    assert_eq!(chat.access()[1].source, Ok(Some(Source::Saved)));
    assert_eq!(chat.submit("Again.").unwrap_err(), Denied::NoModel);

    // OpenAI kept its access: once its Model is active, a bare logout disconnects it.
    assert!(matches!(
        chat.choose("openai::openai-other"),
        Ok(Choice::Confirm(_))
    ));
    assert_eq!(chat.confirm(), Some(model("openai", "openai-other")));
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("OpenAI".into()))
    );
    assert_eq!(chat.access()[1].source, Ok(None));
    assert_eq!(anthropic.requests().len(), 1);
    assert_eq!(openai.requests(), []);
}

/// ADR 0035's owner edit: several connected Providers and no Active Model name no Provider, so
/// nothing is disconnected and the connected Providers are listed in the chat's order.
#[test]
fn a_bare_logout_with_several_connected_providers_and_none_active_disconnects_nothing() {
    let (mut chat, _, _) = two(&["anthropic", "openai"], &[], false);
    assert_eq!(chat.login_all(), []);
    assert_eq!(chat.active(), None);
    assert_eq!(
        chat.logout_active(),
        Ok(connected(&[
            ("anthropic", "Anthropic"),
            ("openai", "OpenAI")
        ]))
    );
    assert_eq!(chat.access()[0].source, Ok(Some(Source::Saved)));
    assert_eq!(chat.access()[1].source, Ok(Some(Source::Saved)));
    // Both kept their access: a Model of either can still be selected.
    assert_eq!(
        chat.choose("anthropic::anthropic-other"),
        Ok(Choice::Selected(model("anthropic", "anthropic-other")))
    );
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("Anthropic".into()))
    );
}

/// Proposed for Decide (ADR 0035 leaves it open): with one connected Provider and none active,
/// that Provider counts as active, as the single Provider of a one-Provider build does.
#[test]
fn a_bare_logout_with_one_connected_provider_and_none_active_disconnects_it() {
    let (mut chat, _, _) = two(&["openai"], &[], false);
    assert_eq!(chat.login_all(), []);
    assert_eq!(chat.active(), None);
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("OpenAI".into()))
    );
    assert_eq!(chat.access()[1].source, Ok(None));
}

/// Proposed for Decide (ADR 0035 leaves it open): with no Provider connected, the first Provider
/// counts as active, as the single Provider of a one-Provider build does, so the measured logout
/// keeps its line (fixtures/access/auth-logout-no-credential.json). A saved key that cannot be
/// read gives no access, so it is not connected; logging out of its Provider removes it.
#[test]
fn a_bare_logout_with_no_connected_provider_disconnects_the_first_provider() {
    let (mut chat, _, _) = two(&[], &[], true);
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("Anthropic".into()))
    );

    let (_scratch, file) = saved("chat-bare-unreadable");
    let mut store = Protected::at(Some(file.clone()), Scrambling);
    store
        .save("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    let (mut chat, _, _) = chat_over(Box::new(Protected::at(Some(file.clone()), Refusing)));
    assert_eq!(chat.login_all().len(), 1);
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("anthropic"));
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("Anthropic".into()))
    );
    assert!(!std::fs::read_to_string(&file)
        .unwrap()
        .contains("anthropic"));
}

/// ADR 0035 with ADR 0036: a launch's configured Model that only a Provider without access lists
/// makes that Provider the active one, with or without access, as the first design proposed.
#[test]
fn a_bare_logout_disconnects_the_provider_of_a_configured_model_without_access() {
    let (mut chat, _, _) = two(&["anthropic"], &[], false);
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.choose_headless("openai::openai-other"),
        Ok("openai-other".into())
    );
    assert_eq!(chat.active(), None);
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("OpenAI".into()))
    );
    assert_eq!(chat.access()[0].source, Ok(Some(Source::Saved)));
}

/// ADR 0035: a build with one Provider treats it as active even with no Model, so the measured
/// logout keeps its line, with or without anything to remove.
#[test]
fn in_a_build_with_one_provider_a_bare_logout_disconnects_it_even_without_a_model() {
    let lonely = Recording::new("anthropic", "Anthropic", &[], None).shared();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let mut chat = Chat::new(vec![lonely as Arc<dyn Provider>], Box::new(store));
    assert_eq!(chat.login_all(), []);
    assert_eq!(chat.active(), None);
    for _ in 0..2 {
        assert_eq!(
            chat.logout_active(),
            Ok(BareLogout::LoggedOut("Anthropic".into()))
        );
        assert_eq!(chat.access()[0].source, Ok(None));
    }
}

/// ADR 0035 with ADR 0036: `auth logout` has no Session, so it logs in to every Provider with a
/// credential and selects the configured Model as a launch does, then disconnects that Model's
/// Provider only. A configured Model that names none leaves no Provider active.
#[test]
fn auth_logout_finds_the_active_provider_as_a_launch_would() {
    let (mut chat, anthropic, openai) = two(&["anthropic", "openai"], &["org/model"], false);
    assert_eq!(chat.login_all(), []);
    assert_eq!(
        chat.choose_headless("openai-other"),
        Ok("openai-other".into())
    );
    assert_eq!(
        chat.logout_active(),
        Ok(BareLogout::LoggedOut("OpenAI".into()))
    );
    assert_eq!(chat.access()[0].source, Ok(Some(Source::Saved)));
    assert_eq!(chat.access()[1].source, Ok(None));

    let (mut chat, _, _) = two(&["anthropic", "openai"], &["org/model"], false);
    assert_eq!(chat.login_all(), []);
    assert!(chat.choose_headless("org/model").is_err());
    assert_eq!(
        chat.logout_active(),
        Ok(connected(&[
            ("anthropic", "Anthropic"),
            ("openai", "OpenAI")
        ]))
    );
    assert_eq!(anthropic.requests(), []);
    assert_eq!(openai.requests(), []);
}

#[test]
fn combo_only_moves_on_a_confirmed_account_refusal_before_content() {
    use crate::application::combo::parse_combos;
    use crate::domain::turn::Answer;
    for (status, confirmed, partial, words) in [
        (403, true, false, "Verify your account to continue."),
        (403, true, false, "Sign-in has been revoked."),
        (401, true, false, "Still unauthorized"),
        (400, true, false, "invalid_grant"),
        (401, false, false, "Unauthenticated"),
        (403, false, false, "Permission denied"),
        (403, true, true, "Sign-in has been revoked."),
        (400, false, false, "Invalid request"),
        (0, false, false, "Missing configuration"),
        (0, false, false, "Temporary refresh failure"),
    ] {
        let failure = if status == 0 {
            TurnError::Invalid(words.into())
        } else {
            TurnError::Answered(Box::new(Answer {
                status,
                account_refused: confirmed,
                message: words.into(),
                ..Default::default()
            }))
        };
        let (first, gate) = Recording::new("openai", "OpenAI", &["one"], Some("one")).scripted(
            if partial {
                vec![Delta::Text("partial".into())]
            } else {
                vec![]
            },
            Some(failure),
        );
        drop(gate);
        let first = first.shared();
        let second = fixture().anthropic;
        let mut chat = Chat::new(
            vec![first.clone(), second.clone()],
            Box::new(Memory::default()),
        );
        let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"anthropic-default"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        let mut key = Credential::api_key("a");
        key.account_label = Some("office".into());
        chat.select_combo(combo, vec![key, Credential::api_key("b")])
            .unwrap();
        let attachment = context::Attachment {
            path: "example.txt".into(),
            reading: context::Reading::Whole,
            numbered: "1  synthetic".into(),
        };
        let mentioned = Mentioned {
            attached: vec![attachment],
            ..Default::default()
        };
        let outgoing = chat.submit_with("prompt", &mentioned).unwrap();
        let mut notices = Vec::new();
        let result = outgoing.run(
            &mut |part| {
                if let Delta::AccountRefused(line) = part {
                    notices.push(line);
                }
            },
            &Interrupt::default(),
        );
        assert_eq!(first.keys(), ["a"]);
        if confirmed && !partial {
            assert_eq!(result.unwrap().model, "anthropic-default");
            assert_eq!(second.keys(), ["b"]);
            assert_eq!(second.requests()[0].messages, first.requests()[0].messages);
            assert_eq!(notices, [format!("OpenAI account office refused: {words}")]);
        } else {
            assert!(result.is_err());
            assert!(second.keys().is_empty());
            assert!(notices.is_empty());
        }
    }
}

#[test]
fn combo_history_only_uses_the_approved_prefix_and_strips_foreign_thinking() {
    use crate::application::combo::parse_combos;
    use crate::domain::action::ToolResult;
    use crate::domain::turn::Answer;
    for adjacent in [false, true] {
        let error = TurnError::Answered(Box::new(Answer {
            status: 403,
            account_refused: true,
            message: "Verify your account to continue.".into(),
            ..Default::default()
        }));
        let (mock, gate) = Recording::new("openai", "OpenAI", &["one", "two"], Some("one"))
            .turns(vec![vec![Content::Text("ok".into())]])
            .scripted(vec![], Some(error));
        drop(gate);
        let mock = mock.shared();
        let other = fixture().anthropic;
        let mut chat = Chat::new(
            vec![mock.clone(), other.clone()],
            Box::new(Memory::default()),
        );
        let mut settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"work","model":"one"},
            {"provider":"openai","account":"work","model":"two"},
            {"provider":"anthropic","account":"other","model":"third"}
        ]}}});
        let mut keys = ["work", "work", "other"].map(Credential::api_key);
        if !adjacent {
            settings["combos"]["team"]["targets"]
                .as_array_mut()
                .unwrap()
                .swap(1, 2);
            keys.swap(1, 2);
        }
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        chat.select_combo(combo, keys.to_vec()).unwrap();
        run(&chat.submit("first").unwrap());
        let thinking = Content::Thinking {
            thinking: "private".into(),
            origin: Some(["anthropic".into(), "other".into()]),
            signature: "opaque".into(),
            took: None,
        };
        let call = Content::ToolUse(ToolUse {
            id: "call".into(),
            name: "Read".into(),
            input: Default::default(),
        });
        let result = Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
            "call", "data", None,
        ))]);
        chat.finish_with(vec![
            Message::AssistantBlocks(vec![thinking, call.clone()]),
            result.clone(),
            assistant("ok"),
        ]);
        let next = chat.submit("next").unwrap();
        let reply = next.run(&mut |_| {}, &Interrupt::default());
        assert!(other.keys().is_empty());
        let requests = mock.requests();
        assert_eq!(requests.len(), if adjacent { 3 } else { 2 });
        assert_eq!(
            requests[1].messages[1],
            Message::AssistantBlocks(vec![call.clone()])
        );
        if adjacent {
            assert_eq!(reply.unwrap().model, "two");
            assert_eq!(
                requests[2].messages,
                [
                    user("first"),
                    Message::AssistantBlocks(vec![call]),
                    result,
                    assistant("ok"),
                    user("next")
                ]
            );
        } else {
            assert!(reply.is_err());
        }
    }
}

#[test]
fn combo_resume_checks_each_reasoning_origin_after_consent() {
    use crate::application::combo::parse_combos;
    use crate::domain::journal::{reopen, Record};
    let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
        {"provider":"openai","account":"work","model":"one"}
    ]}}});
    let mock = Recording::new("openai", "OpenAI", &["one"], Some("one"))
        .turns(vec![vec![
            Content::Thinking {
                thinking: "new".into(),
                signature: "signed".into(),
                origin: None,
                took: None,
            },
            Content::Text("reply".into()),
        ]])
        .shared();
    let mut chat = Chat::new(vec![mock.clone()], Box::new(Memory::default()));
    let mut key = Credential::api_key("synthetic");
    key.account_id = Some("work".into());
    key.revision = Some("r1".into());
    chat.select_combo(
        parse_combos(&settings).unwrap().remove("team").unwrap(),
        vec![key],
    )
    .unwrap();
    let thinking = |provider: &str, account: &str| Content::Thinking {
        thinking: "private".into(),
        signature: "opaque".into(),
        origin: Some([provider.into(), account.into()]),
        took: None,
    };
    let own = thinking("openai", "work");
    let text = Content::Text("visible".into());
    let reopened = reopen(vec![
        Record::Prompt {
            message: user("earlier"),
            model: "openai::one".into(),
        },
        Record::Message(Message::AssistantBlocks(vec![own.clone(), text.clone()])),
        Record::Prompt {
            message: user("last"),
            model: "anthropic::two".into(),
        },
        Record::Message(Message::AssistantBlocks(vec![
            thinking("anthropic", "work"),
            thinking("openai", "home"),
            legacy_thinking(),
            text.clone(),
        ])),
    ]);
    chat.restore_journal(&reopened);
    chat.reset_combo();
    assert!(matches!(
        chat.submit("next"),
        Err(Denied::OtherProvider { .. })
    ));
    assert!(mock.requests().is_empty());
    chat.answer_combo(true);
    let reply = chat
        .submit("next")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    assert_eq!(
        mock.requests()[0].messages,
        [
            user("earlier"),
            Message::AssistantBlocks(vec![own, text.clone()]),
            user("last"),
            Message::AssistantBlocks(vec![text]),
            user("next"),
        ]
    );
    assert!(
        matches!(&reply.content[0], Content::Thinking { origin: Some([provider,id]), took: Some(_), .. } if provider == "openai" && id == "work")
    );
}

/// fixtures/terminal/thinking-with-calls-120x40.json, `rules.time`: a thinking block that says
/// something is given with the time since what came before it ended, ten minutes at most, and one
/// that says nothing without, also a reasoning item with no summary, which is in the reply alone.
#[test]
fn a_thinking_with_text_is_given_with_the_time_the_model_came_to_it() {
    let mut thoughts = Thoughts::new();
    let mut passed = Vec::new();
    let think = |text: &str| {
        [
            Delta::BlockStart { thinking: true },
            Delta::Thinking(text.into()),
            Delta::BlockEnd,
        ]
    };
    let blocks = [
        (30, think("I read it first.")),
        (5, think("  ")),
        (
            8,
            [
                Delta::BlockStart { thinking: false },
                Delta::Text("Read.".into()),
                Delta::BlockEnd,
            ],
        ),
        (700, think("One more.")),
    ];
    for (seconds, block) in blocks {
        thoughts.since -= Duration::from_secs(seconds);
        for part in block {
            thoughts.pass(part, &mut |delta| passed.push(delta));
        }
    }
    let mut content = ["", "I read it first.", "  ", "One more."].map(|text| Content::Thinking {
        thinking: text.into(),
        signature: "signed".into(),
        origin: None,
        took: None,
    });
    thoughts.give(&mut content);
    let took = content.map(|block| match block {
        Content::Thinking { took, .. } => took.map(|took| took.as_secs()),
        _ => unreachable!(),
    });
    assert_eq!(took, [None, Some(30), None, Some(600)]);
    // Each time comes right before its block's end.
    let at = |delta: &Delta| matches!(delta, Delta::Thought(_));
    let times: Vec<_> = (0..passed.len()).filter(|i| at(&passed[*i])).collect();
    assert_eq!((times, passed.len()), (vec![2, 12], 14));
    assert_eq!(passed[3], Delta::BlockEnd);
}

fn legacy_thinking() -> Content {
    Content::Thinking {
        thinking: "private".into(),
        signature: "signed".into(),
        origin: None,
        took: None,
    }
}

#[test]
fn subscription_reasoning_survives_revision_changes_but_not_account_changes() {
    let text = Content::Text("visible".into());
    let mock = Recording::new("anthropic", "Anthropic", &["one"], Some("one"))
        .turns(vec![vec![legacy_thinking(), text.clone()]])
        .shared();
    let mut chat = Chat::new(vec![mock.clone()], Box::new(Memory::default()));
    let plan = |id: &str, revision: &str| {
        let mut key = Credential::oauth(
            serde_json::json!({"plan_provider":"anthropic", "access_token":revision}),
            Some(id.into()),
        )
        .unwrap();
        key.revision = Some(revision.into());
        key
    };
    chat.select_account("anthropic", "work", plan("work", "r1"))
        .unwrap();
    let reply = chat
        .submit("first")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    let original = Message::AssistantBlocks(reply.content);
    chat.finish_with(vec![original.clone()]);
    chat.select_account("anthropic", "work", plan("work", "r2"))
        .unwrap();
    exchange(&mut chat, "second").unwrap();
    assert_eq!(mock.requests()[1].messages[1], original);
    chat.select_account("anthropic", "home", plan("home", "r2"))
        .unwrap();
    exchange(&mut chat, "third").unwrap();
    assert_eq!(
        mock.requests()[2].messages[1],
        Message::AssistantBlocks(vec![text])
    );
    assert_eq!(chat.history()[1], original);
    let count = |chat: &Chat| {
        chat.inspection()
            .unwrap()
            .count(Vec::new(), &Interrupt::default())
            .unwrap()
            .messages
    };
    let filtered = count(&chat);
    let mut visible = chat.history().to_vec();
    visible[1] = mock.requests()[2].messages[1].clone();
    chat.restore(visible);
    assert_eq!(filtered, count(&chat));
}

fn thinks(messages: &[Message]) -> bool {
    messages.iter().any(|message| {
        matches!(message, Message::AssistantBlocks(blocks)
            if blocks.iter().any(|block| matches!(block, Content::Thinking { .. })))
    })
}

fn failing_once(id: &'static str, name: &'static str, model: &str) -> Arc<Recording> {
    let (provider, gate) = Recording::new(id, name, &[model], Some(model))
        .scripted(vec![], Some(TurnError::Failed("synthetic failure".into())));
    drop(gate);
    provider.shared()
}

fn with_account(id: &str) -> Credential {
    let mut key = Credential::api_key(id);
    key.account_id = Some(id.into());
    key
}

/// Reasoning without an origin, which only journals of earlier development builds hold, stays in
/// the history and goes to no destination: not to the account it came from, another account or
/// another Provider, in a failed first Turn, its retry, a later Turn or /compact, and /context
/// does not count it.
#[test]
fn reasoning_of_an_earlier_build_is_sent_to_no_destination() {
    use crate::domain::journal::{reopen, Record};
    let legacy = Content::Thinking {
        thinking: "private ".repeat(64),
        signature: "signed".into(),
        origin: None,
        took: None,
    };
    let text = Content::Text("visible".into());
    let original = Message::AssistantBlocks(vec![legacy, text.clone()]);
    let visible = Message::AssistantBlocks(vec![text]);
    let reopened = reopen(vec![
        Record::Prompt {
            message: user("earlier"),
            model: "anthropic::anthropic-default".into(),
        },
        Record::Message(original.clone()),
    ]);
    for destination in ["work", "home", "openai"] {
        let anthropic = failing_once("anthropic", "Anthropic", "anthropic-default");
        let openai = failing_once("openai", "OpenAI", "openai-default");
        let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
        let mut chat = Chat::new(vec![anthropic.clone(), openai.clone()], Box::new(store));
        chat.select_account("anthropic", "work", with_account("work"))
            .unwrap();
        chat.login("openai").unwrap();
        chat.restore_journal(&reopened);
        if destination == "openai" {
            assert!(matches!(
                chat.choose("openai::openai-default"),
                Ok(Choice::Confirm(_))
            ));
            chat.confirm().unwrap();
        } else if destination == "home" {
            chat.select_account("anthropic", "home", with_account("home"))
                .unwrap();
        }
        let first = chat.submit("first").unwrap();
        assert!(first.run(&mut |_| {}, &Interrupt::default()).is_err());
        chat.retain_failed_turn(Vec::new());
        let reply = run(&chat.submit("again").unwrap());
        chat.finish(&reply);
        exchange(&mut chat, "second").unwrap();
        run(&chat.compaction("").unwrap().unwrap());
        let receiver = if destination == "openai" {
            &openai
        } else {
            &anthropic
        };
        let requests = receiver.requests();
        assert_eq!(requests.len(), 4, "{destination}");
        for request in &requests {
            assert!(!thinks(&request.messages), "{destination}");
            assert_eq!(request.messages[1], visible, "{destination}");
        }
        // The history keeps the block, as the journal does.
        assert_eq!(chat.history()[1], original, "{destination}");
        let count = |chat: &Chat| {
            chat.inspection()
                .unwrap()
                .count(Vec::new(), &Interrupt::default())
                .unwrap()
                .messages
        };
        let counted = count(&chat);
        let mut shown = chat.history().to_vec();
        shown[1] = visible.clone();
        chat.restore_history(shown, false);
        assert_eq!(counted, count(&chat), "{destination}");
    }
}

/// Reasoning this build stamped goes back, byte for byte, to its own Provider and account only:
/// across a transfer to another Provider and back, and never to another account.
#[test]
fn stamped_reasoning_goes_back_only_to_its_origin_across_a_transfer_there_and_back() {
    let seen = Content::Text("seen".into());
    let anthropic = Recording::new(
        "anthropic",
        "Anthropic",
        &["anthropic-default"],
        Some("anthropic-default"),
    )
    .turns(vec![vec![legacy_thinking(), seen.clone()]])
    .shared();
    let openai = Recording::new(
        "openai",
        "OpenAI",
        &["openai-default"],
        Some("openai-default"),
    )
    .shared();
    let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
    let mut chat = Chat::new(vec![anthropic.clone(), openai.clone()], Box::new(store));
    chat.select_account("anthropic", "work", with_account("work"))
        .unwrap();
    chat.login("openai").unwrap();
    let reply = chat
        .submit("first")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    assert!(
        matches!(&reply.content[0], Content::Thinking { origin: Some([provider, account]), .. }
            if provider == "anthropic" && account == "work")
    );
    let stamped = Message::AssistantBlocks(reply.content);
    chat.finish_with(vec![stamped.clone()]);
    for selected in ["openai::openai-default", "anthropic::anthropic-default"] {
        assert!(matches!(chat.choose(selected), Ok(Choice::Confirm(_))));
        chat.confirm().unwrap();
        exchange(&mut chat, selected).unwrap();
    }
    assert!(!thinks(&openai.requests()[0].messages));
    assert_eq!(anthropic.requests()[1].messages[1], stamped);
    chat.select_account("anthropic", "home", with_account("home"))
        .unwrap();
    exchange(&mut chat, "another account").unwrap();
    let other = anthropic.requests().pop().unwrap();
    assert!(!thinks(&other.messages));
    assert_eq!(other.messages[1], Message::AssistantBlocks(vec![seen]));
}

/// A Session reopened from a journal, at `scratch`, whose one Turn left reasoning without an
/// origin: the journal's path, the Session read back as a launch reads it, and the recorder of
/// the writer that reopened it. The writer that wrote the Turn is gone, as at a launch.
fn legacy_journal(
    scratch: &Scratch,
) -> (
    std::path::PathBuf,
    crate::domain::journal::Reopened,
    crate::application::session::Recorder,
) {
    use crate::adapters::output::journal::{path, Entrypoint, Writer};
    let path = path(&scratch.0, &scratch.0, "s1");
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    let mut journal = crate::application::session::Recorder::new(Box::new(writer));
    journal
        .prompt("earlier", &model("anthropic", "anthropic-default"))
        .unwrap();
    journal.message(&legacy_reply()).unwrap();
    drop(journal);
    let (writer, records) = Writer::open(path.clone(), &scratch.0, Entrypoint::Shell).unwrap();
    let reopened = crate::domain::journal::reopen(records);
    let journal = crate::application::session::Recorder::new(Box::new(writer));
    (path, reopened, journal)
}

fn legacy_reply() -> Message {
    Message::AssistantBlocks(vec![legacy_thinking(), Content::Text("seen".into())])
}

/// The Session the journal at `path` keeps, read back as a launch reads it.
fn read_back(path: &std::path::Path, scratch: &Scratch) -> crate::domain::journal::Reopened {
    use crate::adapters::output::journal::{Entrypoint, Writer};
    let (_, records) = Writer::open(path.to_owned(), &scratch.0, Entrypoint::Shell).unwrap();
    crate::domain::journal::reopen(records)
}

/// A Turn as the shell runs it against its journal: the prompt, then the reply. The request its
/// Provider received, after the dispatch left out the reasoning that is not this destination's.
fn journaled(
    f: &mut Fixture,
    journal: &mut crate::application::session::Recorder,
    prompt: &str,
) -> Request {
    let outgoing = f.chat.submit(prompt).unwrap();
    journal
        .prompt_message(&[], &user(prompt), &outgoing.model(), None)
        .unwrap();
    let reply = Message::AssistantBlocks(vec![Content::Text(run(&outgoing))]);
    journal.message(&reply).unwrap();
    let recipient = match outgoing.recipient() {
        "anthropic" => &f.anthropic,
        _ => &f.openai,
    };
    let sent = recipient.requests().pop().unwrap();
    f.chat.finish_with(vec![reply]);
    sent
}

/// A rewind, cut live or rebuilt from the journal's branch, with or without a transfer before
/// it, sends no reasoning of an earlier build to the account it came from nor to another
/// Provider. The journal keeps the block and writes nothing for it: it reads back the history.
#[test]
fn a_rewind_sends_no_reasoning_of_an_earlier_build_and_records_nothing_for_it() {
    for (cut, transfer) in [(false, false), (true, false), (false, true), (true, true)] {
        let scratch = Scratch::new(&format!("legacy-rewind-{cut}-{transfer}"));
        let (path, legacy, mut journal) = legacy_journal(&scratch);
        let mut f = fixture();
        f.chat
            .select_account("anthropic", "work", with_account("work"))
            .unwrap();
        f.chat.login("openai").unwrap();
        f.chat.restore_journal(&legacy);
        assert!(!thinks(&journaled(&mut f, &mut journal, "before").messages));
        if transfer {
            assert!(matches!(
                f.chat.choose("openai::openai-default"),
                Ok(Choice::Confirm(_))
            ));
            f.chat.confirm().unwrap();
        }
        assert!(!thinks(&journaled(&mut f, &mut journal, "next").messages));
        let branch = journal.rewind(1).unwrap();
        if cut {
            let kept = crate::domain::rewind::cut(f.chat.history(), 2);
            f.chat.restore_history(kept, branch.summarized_prefix);
        } else {
            f.chat.restore_journal(&branch);
        }
        let after = journaled(&mut f, &mut journal, "after");
        assert_eq!(
            after.messages[..3],
            [
                user("earlier"),
                Message::AssistantBlocks(vec![Content::Text("seen".into())]),
                user("after")
            ]
        );
        assert_eq!(f.chat.history()[1], legacy_reply());
        drop(journal);
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("reasoning-origin"));
        let reopened = read_back(&path, &scratch);
        assert_eq!(reopened.history, f.chat.history());
    }
}

/// A message that held only reasoning another destination gave is left out of the request,
/// and the tool use and result messages keep their order.
#[test]
fn a_message_left_without_blocks_by_removed_reasoning_is_left_out() {
    use crate::domain::action::ToolResult;
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    let foreign = Content::Thinking {
        thinking: "private".into(),
        signature: "opaque".into(),
        origin: Some(["openai".into(), "work".into()]),
        took: None,
    };
    let call = Content::ToolUse(ToolUse {
        id: "call".into(),
        name: "Read".into(),
        input: Default::default(),
    });
    let result = Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
        "call", "data", None,
    ))]);
    f.chat.restore(vec![
        user("earlier"),
        Message::AssistantBlocks(vec![foreign.clone()]),
        Message::AssistantBlocks(vec![foreign, call.clone()]),
        result.clone(),
        assistant("done"),
    ]);
    exchange(&mut f.chat, "next").unwrap();
    assert_eq!(
        f.anthropic.requests()[0].messages,
        [
            user("earlier"),
            Message::AssistantBlocks(vec![call]),
            result,
            assistant("done"),
            user("next"),
        ]
    );
}

#[test]
fn combo_saved_limits_keep_the_history_gate_for_every_strategy() {
    use crate::application::combo::parse_combos;
    use std::time::{SystemTime, UNIX_EPOCH};
    let until = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 300;
    for strategy in [
        "priority",
        "weighted",
        "round-robin",
        "quota-share",
        "quota-weighted",
        "reset-aware",
    ] {
        let (scratch, file) = saved("combo-consent");
        let store = Protected::at(Some(file), Scrambling);
        let cache = store.combo_limits().unwrap();
        let pin = |id: &str| {
            let mut key = Credential::api_key(id);
            key.account_id = Some(id.into());
            key.revision = Some("1".into());
            key
        };
        let first = pin("work");
        let other = pin("other");
        // Start with only the first account available, including for random strategies.
        cache.remember("openai", &other, None, until);
        let mock = fixture().openai;
        let mut chat = Chat::new(vec![mock.clone()], Box::new(store));
        let settings = serde_json::json!({"combos":{"team":{"strategy":strategy,"targets":[
            {"provider":"openai","account":"work","model":"one"},
            {"provider":"openai","account":"other","model":"two"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        chat.select_combo(combo, vec![first.clone(), other])
            .unwrap();
        exchange(&mut chat, "one").unwrap();
        std::fs::remove_file(scratch.0.join("combo-limits.json")).unwrap();
        cache.remember("openai", &first, None, until);
        assert!(matches!(
            chat.submit("two"),
            Err(Denied::OtherProvider { .. })
        ));
        assert_eq!(mock.keys(), ["work"]);
        chat.answer_combo(true);
        exchange(&mut chat, "two").unwrap();
        assert_eq!(mock.keys(), ["work", "other"]);
    }
}

#[test]
fn combo_fallback_is_bounded_by_the_first_delta_and_pins_tool_followups() {
    use crate::application::combo::parse_combos;
    use crate::domain::turn::Answer;
    for (partial, refusal) in [
        (false, None),
        (true, None),
        (false, Some("FreeUsageLimitError")),
        (false, Some("FreeTierError")),
    ] {
        let failure = TurnError::Answered(Box::new(Answer {
            status: 429,
            kind: refusal.map(str::to_owned),
            retry_after: Some("120".into()),
            ..Default::default()
        }));
        let (first, gate) = Recording::new("openai", "OpenAI", &["one"], Some("one")).scripted(
            if partial {
                vec![Delta::Text("partial".into())]
            } else {
                vec![]
            },
            Some(failure),
        );
        drop(gate);
        let first = first.shared();
        let second = fixture().anthropic;
        let mut chat = Chat::new(
            vec![first.clone(), second.clone()],
            Box::new(Memory::default()),
        );
        let settings = serde_json::json!({"combos":{"test":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"anthropic-default"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("test").unwrap();
        chat.select_combo(
            combo,
            vec![Credential::api_key("a"), Credential::api_key("b")],
        )
        .unwrap();
        let outgoing = chat.submit("prompt").unwrap();
        let reply = outgoing.run(&mut |_| {}, &Interrupt::default());
        assert_eq!(first.keys(), ["a"]);
        if partial || refusal.is_some() {
            assert!(reply.is_err());
            assert!(second.keys().is_empty());
            continue;
        }
        assert_eq!(reply.unwrap().model, "anthropic-default");
        // Owner decision 2026-12-14 leaves only WebFetch on the responder.
        let helper = outgoing.helper("Summarize the page.").unwrap();
        assert_eq!(helper.recipient(), "anthropic");
        assert_eq!(helper.model, "anthropic-default");
        assert_eq!(helper.credential.secret(), "b");
        outgoing
            .continue_with(
                outgoing.messages(),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert_eq!(second.keys(), ["b", "b"]);
        chat.finish("done");
        assert_eq!(chat.active().unwrap().provider, "anthropic");
        assert_eq!(
            chat.submit("next").unwrap_err(),
            Denied::OtherProvider {
                recipient: "openai".into(),
                active: "anthropic".into(),
            }
        );
        assert_eq!(first.keys(), ["a"]);
    }
}

/// A Combo named team over `targets` (Provider, account, Model) in priority order, with
/// `continueTurn` when `carry`. Each key names its account and a revision, so that its reasoning
/// has an origin and its limits can be saved.
fn carrying(
    providers: &[Arc<Recording>],
    store: Box<dyn CredentialStore>,
    targets: &[(&str, &str, &str)],
    carry: bool,
) -> Chat {
    let providers = providers
        .iter()
        .map(|p| p.clone() as Arc<dyn Provider>)
        .collect();
    let mut chat = Chat::new(providers, store);
    let secrets: Vec<&str> = targets.iter().map(|(_, account, _)| *account).collect();
    chat.select_combo(
        team("priority", targets, carry),
        team_keys(targets, &secrets),
    )
    .unwrap();
    chat
}

/// The Combo named team over `targets` (Provider, account, Model) with `strategy`, and with
/// `continueTurn` when `carry`.
fn team(
    strategy: &str,
    targets: &[(&str, &str, &str)],
    carry: bool,
) -> crate::application::combo::Combo {
    use crate::application::combo::parse_combos;
    let rows: Vec<_> = targets
        .iter()
        .map(|(p, a, m)| serde_json::json!({"provider":p,"account":a,"model":m}))
        .collect();
    let mut team = serde_json::json!({"strategy":strategy,"targets":rows});
    if carry {
        team["continueTurn"] = serde_json::json!(true);
    }
    let settings = serde_json::json!({"combos":{"team":team}});
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    assert_eq!(combo.continue_turn, carry);
    combo
}

/// The API keys `secrets` of `targets`, each naming its account and a revision.
fn team_keys(targets: &[(&str, &str, &str)], secrets: &[&str]) -> Vec<Credential> {
    targets
        .iter()
        .zip(secrets)
        .map(|((_, account, _), secret)| {
            let mut key = Credential::api_key(*secret);
            key.account_id = Some((*account).into());
            key.revision = Some("1".into());
            key
        })
        .collect()
}

/// A Provider that records each request on `inner` and fails the requests numbered in
/// `failing`, from 1, with their error before any content; `inner` answers the others.
struct Failing {
    inner: Arc<Recording>,
    failing: Vec<(usize, TurnError)>,
}

impl Provider for Failing {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(&self, credential: &Credential) -> Result<Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(crate::domain::turn::Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let number = self.inner.requests().len() + 1;
        match self.failing.iter().find(|(n, _)| *n == number) {
            Some((_, error)) => {
                let _ = self
                    .inner
                    .stream(request, credential, &mut |_| {}, &mut |_| {}, interrupt);
                Err(error.clone())
            }
            None => self
                .inner
                .stream(request, credential, delta, event, interrupt),
        }
    }
}

/// An error status `status` before any content, saying `message`.
fn answer_of(status: u16, refused: bool, message: &str) -> TurnError {
    TurnError::Answered(Box::new(crate::domain::turn::Answer {
        status,
        account_refused: refused,
        message: message.into(),
        ..Default::default()
    }))
}

fn call(id: &str) -> Content {
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: "Read".into(),
        input: Default::default(),
    })
}

fn tool_result(id: &str) -> Message {
    use crate::domain::action::ToolResult;
    Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(id, "data", None))])
}

fn limited(message: &str) -> TurnError {
    TurnError::Answered(Box::new(crate::domain::turn::Answer {
        status: 429,
        retry_after: Some("120".into()),
        message: message.into(),
        ..Default::default()
    }))
}

fn refused() -> TurnError {
    TurnError::Answered(Box::new(crate::domain::turn::Answer {
        status: 401,
        account_refused: true,
        message: "Sign-in revoked.\nAsk the owner.".into(),
        ..Default::default()
    }))
}

/// A Provider that answers its first requests with `turns`, then streams `before` and fails
/// once with `failure`, then answers with text.
fn answering(
    id: &'static str,
    name: &'static str,
    model: &str,
    turns: Vec<Vec<Content>>,
    before: Vec<Delta>,
    failure: TurnError,
) -> Arc<Recording> {
    let (provider, gate) = Recording::new(id, name, &[model], Some(model))
        .turns(turns)
        .scripted(before, Some(failure));
    drop(gate);
    provider.shared()
}

/// One tool round of a Turn as the tool loop runs it: the first request, then a follow-up with
/// each requested tool's result. Returns the follow-up's messages and result and the notices.
fn tool_round(
    outgoing: &Outgoing,
    messages: &[Message],
    stop: &Interrupt,
) -> (Result<Reply, TurnError>, Vec<String>) {
    let mut notices = Vec::new();
    let result = outgoing.continue_with(
        messages,
        &mut |part| match part {
            Delta::AccountRefused(line) => notices.push(line),
            Delta::Resent => stop.set(),
            _ => {}
        },
        &mut |_| {},
        stop,
    );
    (result, notices)
}

fn first_round(outgoing: &Outgoing) -> Vec<Message> {
    let reply = outgoing.run(&mut |_| {}, &Interrupt::default()).unwrap();
    let mut messages = outgoing.messages().to_vec();
    for block in &reply.content {
        if let Content::ToolUse(call) = block {
            messages.push(Message::AssistantBlocks(reply.content.clone()));
            messages.push(tool_result(&call.id));
        }
    }
    messages
}

#[test]
fn without_continue_turn_a_tool_follow_up_failure_ends_the_turn() {
    for carry in [false, true] {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![vec![call("c")]],
            vec![],
            limited("No quota."),
        );
        let second = fixture().anthropic;
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &[
                ("openai", "a", "one"),
                ("anthropic", "b", "anthropic-default"),
            ],
            carry,
        );
        let outgoing = chat.submit("prompt").unwrap();
        let messages = first_round(&outgoing);
        let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
        assert_eq!(first.keys(), ["a", "a"]);
        if carry {
            assert_eq!(result.unwrap().model, "anthropic-default");
            assert_eq!(second.keys(), ["b"]);
            assert_eq!(notices, ["Continuing on Anthropic account b: No quota."]);
        } else {
            assert!(matches!(result, Err(TurnError::Answered(a)) if a.status == 429));
            assert!(second.keys().is_empty());
            assert!(notices.is_empty());
        }
    }
}

#[test]
fn continue_turn_carries_a_limited_follow_up_saves_the_limit_and_keeps_the_new_responder() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let (scratch, file) = saved("combo-continue-limit");
    let thinking = Content::Thinking {
        thinking: "private".into(),
        signature: "signed".into(),
        origin: None,
        took: None,
    };
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![vec![thinking, call("c")]],
        vec![],
        limited("No quota."),
    );
    let second = fixture().anthropic;
    let mut chat = carrying(
        &[first.clone(), second.clone()],
        Box::new(Protected::at(Some(file), Scrambling)),
        &[
            ("openai", "a", "one"),
            ("anthropic", "b", "anthropic-default"),
        ],
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let mut messages = first_round(&outgoing);
    let stamped = messages[1].clone();
    let Message::AssistantBlocks(blocks) = &stamped else {
        panic!("expected the tool round");
    };
    assert!(
        matches!(&blocks[0], Content::Thinking { origin: Some([p, a]), .. } if p == "openai" && a == "a")
    );
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    let reply = result.unwrap();
    assert_eq!(notices, ["Continuing on Anthropic account b: No quota."]);
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(first.requests()[1].messages, messages);
    assert_eq!(second.keys(), ["b"]);
    // The history and the tool round, without the first target's reasoning.
    assert_eq!(
        second.requests()[0].messages,
        [
            user("prompt"),
            Message::AssistantBlocks(vec![call("c")]),
            tool_result("c")
        ]
    );
    assert_eq!(second.requests()[0].model, "anthropic-default");
    let limits = std::fs::read_to_string(scratch.0.join("combo-limits.json")).unwrap();
    let limits: serde_json::Value = serde_json::from_str(&limits).unwrap();
    let (name, row) = limits.as_object().unwrap().iter().next().unwrap();
    assert!(name.contains("openai") && name.contains("\"a\""), "{name}");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(row["reset"].as_u64().unwrap() > now);
    // A later follow-up of the Turn stays with the new responder.
    messages.push(Message::AssistantBlocks(reply.content.clone()));
    messages.push(user("more"));
    let (again, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    again.unwrap();
    assert!(notices.is_empty());
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(second.keys(), ["b", "b"]);
    chat.finish_with(messages[1..].to_vec());
    assert_eq!(chat.active().unwrap().provider, "anthropic");
    // The next Turn starts at the responder, as the limited target is skipped: no question.
    run(&chat.submit("next").unwrap());
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(second.keys(), ["b", "b", "b"]);
    assert!(!thinks(&second.requests()[2].messages));
}

#[test]
fn a_refused_account_continues_and_its_reasoning_returns_only_to_it_with_consent() {
    let thinking = Content::Thinking {
        thinking: "private".into(),
        signature: "signed".into(),
        origin: None,
        took: None,
    };
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![vec![thinking, call("c")]],
        vec![],
        refused(),
    );
    let second = fixture().anthropic;
    let mut chat = carrying(
        &[first.clone(), second.clone()],
        Box::new(Memory::default()),
        &[
            ("openai", "a", "one"),
            ("anthropic", "b", "anthropic-default"),
        ],
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let mut messages = first_round(&outgoing);
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    // One line, control characters replaced by spaces.
    assert_eq!(
        notices,
        ["Continuing on Anthropic account b: Sign-in revoked. Ask the owner."]
    );
    let reply = result.unwrap();
    assert!(!thinks(&second.requests()[0].messages));
    messages.push(Message::AssistantBlocks(reply.content));
    chat.finish_with(messages[1..].to_vec());
    // Owner decision 2026-12-17: the first request of the next Turn takes the history back to
    // the first target, a recipient the setting consents to, without a question, and shows the
    // change-over's line.
    let outgoing = chat.submit("next").unwrap();
    let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    result.unwrap();
    assert_eq!(
        notices,
        ["Continuing on OpenAI account a: First in the Combo's order for this Turn."]
    );
    assert_eq!(first.keys(), ["a", "a", "a"]);
    assert_eq!(first.requests()[2].messages[1], messages[1]);
    assert!(thinks(&first.requests()[2].messages));
}

#[test]
fn continue_turn_moves_again_and_ends_with_the_last_error_when_no_target_is_left() {
    // A second change-over in a later follow-up of the same Turn.
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![vec![call("c1")]],
        vec![],
        limited("First quota."),
    );
    let second = answering(
        "anthropic",
        "Anthropic",
        "two",
        vec![vec![call("c2")]],
        vec![],
        limited("Second quota."),
    );
    let third = Recording::new("antigravity", "Antigravity", &["three"], Some("three")).shared();
    let mut chat = carrying(
        &[first.clone(), second.clone(), third.clone()],
        Box::new(Memory::default()),
        &[
            ("openai", "a", "one"),
            ("anthropic", "b", "two"),
            ("antigravity", "c", "three"),
        ],
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let mut messages = first_round(&outgoing);
    let (reply, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    assert_eq!(notices, ["Continuing on Anthropic account b: First quota."]);
    messages.push(Message::AssistantBlocks(reply.unwrap().content));
    messages.push(tool_result("c2"));
    let (reply, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    assert_eq!(reply.unwrap().model, "three");
    assert_eq!(
        notices,
        ["Continuing on Antigravity account c: Second quota."]
    );
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(second.keys(), ["b", "b"]);
    assert_eq!(third.keys(), ["c"]);
    assert_eq!(third.requests()[0].messages, messages);

    // Both left targets fail: the Turn ends with the last error.
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![vec![call("c")]],
        vec![],
        limited("First quota."),
    );
    let second = answering(
        "anthropic",
        "Anthropic",
        "two",
        vec![],
        vec![],
        limited("Second quota."),
    );
    let mut chat = carrying(
        &[first.clone(), second.clone()],
        Box::new(Memory::default()),
        &[("openai", "a", "one"), ("anthropic", "b", "two")],
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let messages = first_round(&outgoing);
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    assert!(matches!(result, Err(TurnError::Answered(a)) if a.message == "Second quota."));
    assert_eq!(notices, ["Continuing on Anthropic account b: First quota."]);
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(second.keys(), ["b"]);
}

#[test]
fn continue_turn_takes_another_account_of_the_same_provider() {
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![vec![call("c")]],
        vec![],
        limited("No quota."),
    );
    let other = fixture().anthropic;
    let mut chat = carrying(
        &[first.clone(), other.clone()],
        Box::new(Memory::default()),
        &[
            ("openai", "a", "one"),
            ("openai", "b", "one"),
            ("anthropic", "c", "anthropic-default"),
        ],
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let messages = first_round(&outgoing);
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    result.unwrap();
    assert_eq!(notices, ["Continuing on OpenAI account b: No quota."]);
    assert_eq!(first.keys(), ["a", "a", "b"]);
    assert_eq!(first.requests()[2].messages, messages);
    assert!(other.keys().is_empty());
}

#[test]
fn continue_turn_does_not_move_after_content_an_interrupt_or_other_failures() {
    use crate::domain::turn::Answer;
    let answer = |status, kind: Option<&str>| {
        TurnError::Answered(Box::new(Answer {
            status,
            kind: kind.map(str::to_owned),
            message: "Stopped.".into(),
            ..Default::default()
        }))
    };
    for (before, failure, interrupted) in [
        (
            vec![Delta::Text("partial".into())],
            limited("No quota."),
            false,
        ),
        (vec![Delta::Resent], limited("No quota."), true),
        (vec![], answer(429, Some("FreeUsageLimitError")), false),
        (vec![], answer(403, None), false),
        (vec![], answer(400, None), false),
        (vec![], TurnError::Failed("Connection reset.".into()), false),
        (
            vec![],
            TurnError::Invalid("Missing configuration.".into()),
            false,
        ),
    ] {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![vec![call("c")]],
            before,
            failure,
        );
        let second = fixture().anthropic;
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &[
                ("openai", "a", "one"),
                ("anthropic", "b", "anthropic-default"),
            ],
            true,
        );
        let outgoing = chat.submit("prompt").unwrap();
        let messages = first_round(&outgoing);
        let stop = Interrupt::default();
        let (result, notices) = tool_round(&outgoing, &messages, &stop);
        assert!(result.is_err());
        assert_eq!(stop.is_set(), interrupted);
        assert!(notices.is_empty());
        assert_eq!(first.keys(), ["a", "a"]);
        assert!(second.keys().is_empty());
    }
}

#[test]
fn both_notice_lines_mask_every_key_the_session_knows() {
    // API keys, which carry no mask of their own, and the key of the Session's login.
    const FIRST: &str = "sk-proj-first-secret-0123456789";
    const SECOND: &str = "sk-ant-api03-secret-1234567890";
    let message = format!(
        "Key {FIRST}\r\nof {SECOND},\tsession {OPENAI_KEY}. {}",
        "x".repeat(600)
    );
    // Masked, control characters replaced by spaces, cut at 512 characters.
    let shown: String = "Key <token>  of <token>, session <token>. "
        .chars()
        .chain(std::iter::repeat('x'))
        .take(512)
        .collect();
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    for continuing in [false, true] {
        let first = if continuing {
            answering(
                "openai",
                "OpenAI",
                "one",
                vec![vec![call("c")]],
                vec![],
                limited(&message),
            )
        } else {
            answering(
                "openai",
                "OpenAI",
                "one",
                vec![],
                vec![],
                answer_of(401, true, &message),
            )
        };
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
        let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
        let mut chat = Chat::new(
            vec![first.clone() as Arc<dyn Provider>, second.clone()],
            Box::new(store),
        );
        chat.login("openai").unwrap();
        chat.select_combo(
            team("priority", &targets, true),
            team_keys(&targets, &[FIRST, SECOND]),
        )
        .unwrap();
        let outgoing = chat.submit("prompt").unwrap();
        let messages = if continuing {
            first_round(&outgoing)
        } else {
            outgoing.messages().to_vec()
        };
        let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
        result.unwrap();
        let line = if continuing {
            format!("Continuing on Anthropic account b: {shown}")
        } else {
            format!("OpenAI account a refused: {shown}")
        };
        assert_eq!(notices, [line]);
        assert_eq!(second.keys(), [SECOND]);
    }
}

#[test]
fn a_failed_change_over_leaves_the_recipient_with_the_target_that_answered() {
    use crate::domain::turn::Connection;
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    let failures = || {
        vec![
            TurnError::Unreachable(Connection::Refused),
            TurnError::Invalid("Missing configuration.".into()),
            TurnError::Interrupted,
            answer_of(401, true, "Second refused."),
            answer_of(429, false, "Second quota."),
            answer_of(500, false, "Second failed."),
        ]
    };
    // The first target is limited: the next Turn starts at the second, which receives the
    // history with the setting's consent and the change-over's line. /compact goes to the target
    // that answered, until the second answers.
    for failure in failures() {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![vec![call("c")]],
            vec![],
            limited("No quota."),
        );
        let second = answering("anthropic", "Anthropic", "two", vec![], vec![], failure);
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &targets,
            true,
        );
        let outgoing = chat.submit("prompt").unwrap();
        let messages = first_round(&outgoing);
        let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
        assert!(result.is_err());
        assert_eq!(notices, ["Continuing on Anthropic account b: No quota."]);
        chat.retain_failed_turn(messages[1..].to_vec());
        assert_eq!(chat.active().unwrap().provider, "openai");
        let compaction = chat.compaction("").unwrap().unwrap();
        assert_eq!(compaction.recipient(), "openai");
        run(&compaction);
        assert_eq!(first.keys(), ["a", "a", "a"]);
        assert_eq!(second.keys(), ["b"]);
        let outgoing = chat.submit("next").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        let text = result.unwrap().text;
        assert_eq!(
            notices,
            ["Continuing on Anthropic account b: First in the Combo's order for this Turn."]
        );
        assert_eq!(first.keys(), ["a", "a", "a"]);
        assert_eq!(second.keys(), ["b", "b"]);
        chat.finish(&text);
        assert_eq!(chat.active().unwrap().provider, "anthropic");
        assert_eq!(
            chat.compaction("").unwrap().unwrap().recipient(),
            "anthropic"
        );
    }
    // A 500 saves no limit: the next Turn goes back to the first target without a question.
    for failure in failures() {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![vec![call("c")]],
            vec![],
            answer_of(500, false, "Server error."),
        );
        let second = answering("anthropic", "Anthropic", "two", vec![], vec![], failure);
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &targets,
            true,
        );
        let outgoing = chat.submit("prompt").unwrap();
        let messages = first_round(&outgoing);
        let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
        assert!(result.is_err());
        assert_eq!(
            notices,
            ["Continuing on Anthropic account b: Server error."]
        );
        chat.retain_failed_turn(messages[1..].to_vec());
        run(&chat.submit("next").unwrap());
        assert_eq!(first.keys(), ["a", "a", "a"]);
        assert_eq!(first.requests()[2].messages[1..3], messages[1..]);
        assert_eq!(second.keys(), ["b"]);
    }
}

#[test]
fn a_failed_first_request_records_its_target_with_the_setting_and_without() {
    use crate::domain::turn::Connection;
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    for carry in [false, true] {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![],
            vec![],
            answer_of(500, false, "Server error."),
        );
        let second = answering(
            "anthropic",
            "Anthropic",
            "two",
            vec![],
            vec![],
            TurnError::Unreachable(Connection::Refused),
        );
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &targets,
            carry,
        );
        let outgoing = chat.submit("prompt").unwrap();
        assert!(outgoing.run(&mut |_| {}, &Interrupt::default()).is_err());
        chat.retain_failed_turn(Vec::new());
        // The Combo's recorded recipient, which the next Turn's check reads, is the target the
        // failed first request of the empty Session ended on, Provider and Model, as before,
        // with the setting and without it (unchanged by ruling).
        assert_eq!(chat.combo_model(), Some(model("anthropic", "two")));
        if !carry {
            assert_eq!(
                chat.submit("again").unwrap_err(),
                Denied::OtherProvider {
                    recipient: "openai".into(),
                    active: "anthropic".into(),
                }
            );
            continue;
        }
        // With the setting the next Turn goes back to the first target without a question. Its
        // line shows that the recipient is the second target: with none recorded, the Session,
        // which began under this run, would take the consent with no line.
        let outgoing = chat.submit("again").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        assert_eq!(result.unwrap().model, "one");
        assert_eq!(
            notices,
            ["Continuing on OpenAI account a: First in the Combo's order for this Turn."]
        );
        assert_eq!(first.keys(), ["a", "a"]);
        assert_eq!(second.keys(), ["b"]);
    }
}

#[test]
fn a_second_call_after_a_failed_first_request_stays_with_the_first_routes() {
    let overloaded = TurnError::Overloaded(Box::new(crate::domain::turn::Answer {
        status: 529,
        message: "Overloaded.".into(),
        ..Default::default()
    }));
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    for carry in [false, true] {
        let first = Arc::new(Failing {
            inner: Recording::new("openai", "OpenAI", &["one"], Some("one")).shared(),
            failing: vec![(2, overloaded.clone()), (3, overloaded.clone())],
        });
        let second = answering(
            "anthropic",
            "Anthropic",
            "two",
            vec![],
            vec![],
            overloaded.clone(),
        );
        let mut chat = Chat::new(
            vec![first.clone() as Arc<dyn Provider>, second.clone()],
            Box::new(Memory::default()),
        );
        chat.select_combo(
            team("priority", &targets, carry),
            team_keys(&targets, &["a", "b"]),
        )
        .unwrap();
        exchange(&mut chat, "first").unwrap();
        // As print mode's fallback sends again after an overload.
        let outgoing = chat.submit("second").unwrap();
        if carry {
            // With the setting the first request's routes are the whole attempt order: the
            // overload moves the Turn on to the second target, with the change-over's line, which
            // is overloaded too. The second call stays with it and shows its line again, with its
            // own reason, before it sends there; each line is paired with the number of requests
            // the second target had received when it was shown.
            let mut lines = Vec::new();
            for _ in 0..2 {
                let result = outgoing.continue_with(
                    outgoing.messages(),
                    &mut |part| {
                        if let Delta::AccountRefused(line) = part {
                            lines.push((line, second.keys().len()));
                        }
                    },
                    &mut |_| {},
                    &Interrupt::default(),
                );
                if lines.len() == 1 {
                    assert!(matches!(result, Err(TurnError::Overloaded(_))));
                } else {
                    assert_eq!(result.unwrap().model, "two");
                }
            }
            assert_eq!(
                lines,
                [
                    (
                        "Continuing on Anthropic account b: Overloaded.".to_owned(),
                        0
                    ),
                    (
                        "Continuing on Anthropic account b: The Turn's request is tried again."
                            .to_owned(),
                        1
                    ),
                ]
            );
            assert_eq!(first.inner.keys(), ["a", "a"]);
            assert_eq!(second.keys(), ["b", "b"]);
            continue;
        }
        for _ in 0..2 {
            let (result, notices) =
                tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
            assert!(matches!(result, Err(TurnError::Overloaded(_))));
            assert!(notices.is_empty());
        }
        assert_eq!(first.inner.keys(), ["a", "a", "a"]);
        assert!(second.keys().is_empty());
    }
}

#[test]
fn continue_turn_carries_a_follow_up_that_failed_with_a_5xx_or_an_overload() {
    let overloaded = TurnError::Overloaded(Box::new(crate::domain::turn::Answer {
        status: 529,
        message: "Busy.".into(),
        ..Default::default()
    }));
    for failure in [
        answer_of(500, false, "Busy."),
        answer_of(503, false, "Busy."),
        overloaded,
    ] {
        let first = answering(
            "openai",
            "OpenAI",
            "one",
            vec![vec![call("c")]],
            vec![],
            failure,
        );
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
        let mut chat = carrying(
            &[first.clone(), second.clone()],
            Box::new(Memory::default()),
            &[("openai", "a", "one"), ("anthropic", "b", "two")],
            true,
        );
        let outgoing = chat.submit("prompt").unwrap();
        let messages = first_round(&outgoing);
        let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
        assert_eq!(result.unwrap().model, "two");
        assert_eq!(notices, ["Continuing on Anthropic account b: Busy."]);
        assert_eq!(first.keys(), ["a", "a"]);
        assert_eq!(second.keys(), ["b"]);
        assert_eq!(second.requests()[0].messages, messages);
    }
}

#[test]
fn a_change_over_follows_the_turns_attempt_order_of_round_robin() {
    // Turn 1 takes the first target, so round robin orders Turn 2 two, three, one.
    let targets = [
        ("openai", "a", "one"),
        ("openai", "a", "two"),
        ("openai", "a", "three"),
    ];
    let provider = Arc::new(Failing {
        inner: Recording::new("openai", "OpenAI", &["one", "two", "three"], Some("one"))
            .turns(vec![vec![Content::Text("First.".into())], vec![call("c")]])
            .shared(),
        failing: vec![
            (3, answer_of(429, false, "Two quota.")),
            (4, answer_of(500, false, "Three failed.")),
        ],
    });
    let mut chat = Chat::new(
        vec![provider.clone() as Arc<dyn Provider>],
        Box::new(Memory::default()),
    );
    chat.select_combo(
        team("round-robin", &targets, true),
        team_keys(&targets, &["a", "a", "a"]),
    )
    .unwrap();
    exchange(&mut chat, "first").unwrap();
    let outgoing = chat.submit("second").unwrap();
    let messages = first_round(&outgoing);
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    assert_eq!(result.unwrap().model, "one");
    assert_eq!(
        notices,
        [
            "Continuing on OpenAI account a: Two quota.",
            "Continuing on OpenAI account a: Three failed."
        ]
    );
    let models: Vec<_> = provider
        .inner
        .requests()
        .iter()
        .map(|request| request.model.clone())
        .collect();
    assert_eq!(models, ["one", "two", "two", "three", "one"]);
}

#[test]
fn a_change_over_after_the_first_requests_consent_needs_no_other_question() {
    // Round robin starts Turn 2 at the second target, which takes the history with consent: the
    // setting's own since the owner's decision of 2026-12-17, so no question is asked.
    let targets = [
        ("openai", "a", "one"),
        ("anthropic", "b", "two"),
        ("antigravity", "c", "three"),
    ];
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = answering(
        "anthropic",
        "Anthropic",
        "two",
        vec![vec![call("c")]],
        vec![],
        limited("No quota."),
    );
    let third = Recording::new("antigravity", "Antigravity", &["three"], Some("three")).shared();
    let mut chat = Chat::new(
        vec![
            first.clone() as Arc<dyn Provider>,
            second.clone(),
            third.clone(),
        ],
        Box::new(Memory::default()),
    );
    chat.select_combo(
        team("round-robin", &targets, true),
        team_keys(&targets, &["a", "b", "c"]),
    )
    .unwrap();
    exchange(&mut chat, "first").unwrap();
    let outgoing = chat.submit("second").unwrap();
    let (reply, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    assert_eq!(
        notices,
        ["Continuing on Anthropic account b: First in the Combo's order for this Turn."]
    );
    let reply = reply.unwrap();
    let mut messages = outgoing.messages().to_vec();
    messages.push(Message::AssistantBlocks(reply.content.clone()));
    messages.push(tool_result("c"));
    let (result, notices) = tool_round(&outgoing, &messages, &Interrupt::default());
    let reply = result.unwrap();
    assert_eq!(notices, ["Continuing on Antigravity account c: No quota."]);
    assert_eq!(first.keys(), ["a"]);
    assert_eq!(second.keys(), ["b", "b"]);
    assert_eq!(third.keys(), ["c"]);
    assert_eq!(third.requests()[0].messages, messages);
    assert_eq!(messages[1], assistant("OpenAI reply 1."));
    messages.push(Message::AssistantBlocks(reply.content));
    chat.finish_with(messages[3..].to_vec());
    assert_eq!(chat.active().unwrap().provider, "antigravity");
}

/// The change-over's line of a Turn's first request that starts on another account than the
/// Session's recipient.
const FIRST_ON_B: &str =
    "Continuing on Anthropic account b: First in the Combo's order for this Turn.";

/// A Chat over the Combo team of `targets` in round robin, with `continueTurn` when `carry`, each
/// target's key its account.
fn round_robin(providers: &[Arc<Recording>], targets: &[(&str, &str, &str)], carry: bool) -> Chat {
    let providers = providers
        .iter()
        .map(|p| p.clone() as Arc<dyn Provider>)
        .collect();
    let mut chat = Chat::new(providers, Box::new(Memory::default()));
    let secrets: Vec<&str> = targets.iter().map(|(_, account, _)| *account).collect();
    chat.select_combo(
        team("round-robin", targets, carry),
        team_keys(targets, &secrets),
    )
    .unwrap();
    chat
}

#[test]
fn continue_turn_sends_a_first_request_to_another_account_without_a_question() {
    let thinking = Content::Thinking {
        thinking: "private".into(),
        signature: "signed".into(),
        origin: None,
        took: None,
    };
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    for carry in [false, true] {
        let first = Recording::new("openai", "OpenAI", &["one"], Some("one"))
            .turns(vec![vec![thinking.clone(), Content::Text("First.".into())]])
            .shared();
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
        let mut chat = round_robin(&[first.clone(), second.clone()], &targets, carry);
        let outgoing = chat.submit("first").unwrap();
        let reply = outgoing.run(&mut |_| {}, &Interrupt::default()).unwrap();
        chat.finish_with(vec![Message::AssistantBlocks(reply.content)]);
        // Round robin starts Turn 2 on the second target, another account.
        if !carry {
            // Without the setting, the question as before.
            assert_eq!(
                chat.submit("second").unwrap_err(),
                Denied::OtherProvider {
                    recipient: "anthropic".into(),
                    active: "openai".into(),
                }
            );
            assert_eq!(chat.pending_combo().unwrap(), "anthropic::two (b)");
            assert!(second.keys().is_empty());
            continue;
        }
        let outgoing = chat.submit("second").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        let reply = result.unwrap();
        assert_eq!(notices, [FIRST_ON_B]);
        assert_eq!(first.keys(), ["a"]);
        assert_eq!(second.keys(), ["b"]);
        // What a first request to it carries: the history without the other account's reasoning.
        let sent = &second.requests()[0].messages;
        assert!(!thinks(sent));
        assert_eq!(sent[0], user("first"));
        assert_eq!(
            sent[1],
            Message::AssistantBlocks(vec![Content::Text("First.".into())])
        );
        assert_eq!(chat.active().unwrap().provider, "openai");
        chat.finish(&reply.text);
        // Its answer makes it the Session's recipient.
        assert_eq!(chat.active().unwrap().provider, "anthropic");
        assert_eq!(
            chat.compaction("").unwrap().unwrap().recipient(),
            "anthropic"
        );
    }
}

#[test]
fn continue_turn_moves_a_failed_first_request_on_with_a_masked_bounded_line() {
    use crate::domain::turn::Connection;
    const FIRST: &str = "sk-proj-first-secret-0123456789";
    const SECOND: &str = "sk-ant-api03-secret-1234567890";
    const THIRD: &str = "sk-third-secret-abcdefghij";
    let message = format!(
        "Key {SECOND}\r\nof {FIRST},\tsession {OPENAI_KEY}. {}",
        "x".repeat(600)
    );
    let shown: String = "Key <token>  of <token>, session <token>. "
        .chars()
        .chain(std::iter::repeat('x'))
        .take(512)
        .collect();
    let targets = [
        ("openai", "a", "one"),
        ("anthropic", "b", "two"),
        ("antigravity", "c", "three"),
    ];
    for third_answers in [true, false] {
        let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
        let second = answering(
            "anthropic",
            "Anthropic",
            "two",
            vec![],
            vec![],
            limited(&message),
        );
        let third = if third_answers {
            Recording::new("antigravity", "Antigravity", &["three"], Some("three")).shared()
        } else {
            answering(
                "antigravity",
                "Antigravity",
                "three",
                vec![],
                vec![],
                TurnError::Unreachable(Connection::Refused),
            )
        };
        let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
        let mut chat = Chat::new(
            vec![
                first.clone() as Arc<dyn Provider>,
                second.clone(),
                third.clone(),
            ],
            Box::new(store),
        );
        chat.login("openai").unwrap();
        chat.select_combo(
            team("round-robin", &targets, true),
            team_keys(&targets, &[FIRST, SECOND, THIRD]),
        )
        .unwrap();
        exchange(&mut chat, "first").unwrap();
        // Turn 2 starts on the second target, which is limited before any content: the Turn
        // moves on to the third, as a first request does within one account.
        let outgoing = chat.submit("second").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        assert_eq!(
            notices,
            [
                FIRST_ON_B.to_owned(),
                format!("Continuing on Antigravity account c: {shown}")
            ]
        );
        assert_eq!(first.keys(), [FIRST]);
        assert_eq!(second.keys(), [SECOND]);
        assert_eq!(third.keys(), [THIRD]);
        assert_eq!(third.requests()[0].messages, outgoing.messages());
        if third_answers {
            chat.finish(&result.unwrap().text);
            assert_eq!(chat.active().unwrap().provider, "antigravity");
        } else {
            // No target answered: the recipient stays the one that last answered.
            assert!(matches!(result, Err(TurnError::Unreachable(_))));
            chat.retain_failed_turn(Vec::new());
            assert_eq!(chat.combo_model().unwrap().provider, "openai");
            assert_eq!(chat.compaction("").unwrap().unwrap().recipient(), "openai");
        }
    }
}

#[test]
fn continue_turn_ends_a_first_request_after_content_an_interrupt_or_other_failures() {
    use crate::domain::turn::Answer;
    let answer = |status, kind: Option<&str>| {
        TurnError::Answered(Box::new(Answer {
            status,
            kind: kind.map(str::to_owned),
            message: "Stopped.".into(),
            ..Default::default()
        }))
    };
    let targets = [
        ("openai", "a", "one"),
        ("anthropic", "b", "two"),
        ("antigravity", "c", "three"),
    ];
    for (before, failure, interrupted) in [
        (
            vec![Delta::Text("partial".into())],
            limited("No quota."),
            false,
        ),
        (vec![Delta::Resent], limited("No quota."), true),
        (vec![], answer(429, Some("FreeUsageLimitError")), false),
        (vec![], answer(403, None), false),
        (vec![], answer(400, None), false),
        (vec![], TurnError::Failed("Connection reset.".into()), false),
        (
            vec![],
            TurnError::Invalid("Missing configuration.".into()),
            false,
        ),
    ] {
        let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
        let second = answering("anthropic", "Anthropic", "two", vec![], before, failure);
        let third =
            Recording::new("antigravity", "Antigravity", &["three"], Some("three")).shared();
        let mut chat = round_robin(
            &[first.clone(), second.clone(), third.clone()],
            &targets,
            true,
        );
        exchange(&mut chat, "first").unwrap();
        let outgoing = chat.submit("second").unwrap();
        let stop = Interrupt::default();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &stop);
        assert!(result.is_err());
        assert_eq!(stop.is_set(), interrupted);
        assert_eq!(notices, [FIRST_ON_B]);
        assert_eq!(first.keys(), ["a"]);
        assert_eq!(second.keys(), ["b"]);
        assert!(third.keys().is_empty());
        chat.retain_failed_turn(Vec::new());
        assert_eq!(chat.combo_model().unwrap().provider, "openai");
    }
}

#[test]
fn continue_turn_moves_a_first_request_on_after_a_refused_account_with_the_next_targets_line() {
    let targets = [
        ("openai", "a", "one"),
        ("anthropic", "b", "two"),
        ("antigravity", "c", "three"),
    ];
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = answering("anthropic", "Anthropic", "two", vec![], vec![], refused());
    let third = Recording::new("antigravity", "Antigravity", &["three"], Some("three")).shared();
    let mut chat = round_robin(
        &[first.clone(), second.clone(), third.clone()],
        &targets,
        true,
    );
    exchange(&mut chat, "first").unwrap();
    // Turn 2 starts on the second target, whose account is refused: the next target's line.
    let outgoing = chat.submit("second").unwrap();
    let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    assert_eq!(result.unwrap().model, "three");
    assert_eq!(
        notices,
        [
            FIRST_ON_B,
            "Continuing on Antigravity account c: Sign-in revoked. Ask the owner."
        ]
    );
    assert_eq!(first.keys(), ["a"]);
    assert_eq!(second.keys(), ["b"]);
    assert_eq!(third.keys(), ["c"]);
}

#[test]
fn a_first_request_that_returns_to_the_recipient_shows_no_line_for_it() {
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = answering(
        "anthropic",
        "Anthropic",
        "two",
        vec![],
        vec![],
        answer_of(500, false, "Server error."),
    );
    let mut chat = round_robin(&[first.clone(), second.clone()], &targets, true);
    exchange(&mut chat, "first").unwrap();
    // Turn 2 starts on the second target, which fails; the Turn moves on to the first, the
    // Session's recipient, which receives the history without a line.
    let outgoing = chat.submit("second").unwrap();
    let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    assert_eq!(result.unwrap().model, "one");
    assert_eq!(notices, [FIRST_ON_B]);
    assert_eq!(first.keys(), ["a", "a"]);
    assert_eq!(second.keys(), ["b"]);
}

#[test]
fn after_reset_combo_a_restored_session_asks_until_this_run_recorded_its_recipient() {
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    for carry in [false, true] {
        let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
        let mut chat = round_robin(&[first.clone(), second.clone()], &targets, carry);
        // A Session that began under the Combo, then another one opened while the Combo stays
        // selected: a new run, which records no recipient for the restored history.
        exchange(&mut chat, "first").unwrap();
        chat.restore_history(vec![user("earlier"), assistant("Earlier.")], false);
        chat.reset_combo();
        assert_eq!(chat.combo_model(), None);
        // The first request asks, with the setting as without it, and the accepted plan keeps
        // the routes of the first account.
        assert_eq!(
            chat.submit("next").unwrap_err(),
            Denied::OtherProvider {
                recipient: "openai".into(),
                active: String::new(),
            }
        );
        assert_eq!(chat.pending_combo().unwrap(), "openai::one (a)");
        assert_eq!(first.keys(), ["a"]);
        chat.answer_combo(true);
        let outgoing = chat.submit("next").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        chat.finish(&result.unwrap().text);
        assert!(notices.is_empty());
        assert_eq!(first.keys(), ["a", "a"]);
        assert_eq!(chat.combo_model(), Some(model("openai", "one")));
        // Round robin starts the next Turn on the second target. This run recorded the
        // Session's recipient: with the setting, no question and the change-over's line.
        if !carry {
            assert_eq!(
                chat.submit("last").unwrap_err(),
                Denied::OtherProvider {
                    recipient: "anthropic".into(),
                    active: "openai".into(),
                }
            );
            assert!(second.keys().is_empty());
            continue;
        }
        let outgoing = chat.submit("last").unwrap();
        let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
        assert_eq!(result.unwrap().model, "two");
        assert_eq!(notices, [FIRST_ON_B]);
        assert_eq!(first.keys(), ["a", "a"]);
        assert_eq!(second.keys(), ["b"]);
    }
}

#[test]
fn a_session_that_began_under_the_combo_keeps_the_consent_after_a_failed_first_turn() {
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    // Every target fails the empty Session's first Turn: it records the target it ended on
    // (unchanged by ruling), the second, and the next Turn goes to the first with its line.
    let first = answering(
        "openai",
        "OpenAI",
        "one",
        vec![],
        vec![],
        answer_of(500, false, "First failed."),
    );
    let second = answering(
        "anthropic",
        "Anthropic",
        "two",
        vec![],
        vec![],
        answer_of(500, false, "Second failed."),
    );
    let mut chat = carrying(
        &[first.clone(), second.clone()],
        Box::new(Memory::default()),
        &targets,
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    assert!(outgoing.run(&mut |_| {}, &Interrupt::default()).is_err());
    chat.retain_failed_turn(Vec::new());
    assert_eq!(first.keys(), ["a"]);
    assert_eq!(second.keys(), ["b"]);
    let outgoing = chat.submit("again").unwrap();
    let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    assert_eq!(result.unwrap().model, "one");
    assert_eq!(
        notices,
        ["Continuing on OpenAI account a: First in the Combo's order for this Turn."]
    );
    // A first Turn interrupted before any target records no recipient: only the Session having
    // begun under this run gives the consent, so the next Turn's first request asks nothing,
    // and shows no line, as no recipient is recorded.
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
    let mut chat = carrying(
        &[first.clone(), second.clone()],
        Box::new(Memory::default()),
        &targets,
        true,
    );
    let outgoing = chat.submit("prompt").unwrap();
    let stop = Interrupt::default();
    stop.set();
    assert!(matches!(
        outgoing.run(&mut |_| {}, &stop),
        Err(TurnError::Interrupted)
    ));
    chat.retain_failed_turn(Vec::new());
    assert_eq!(chat.combo_model(), None);
    let outgoing = chat.submit("again").unwrap();
    let (result, notices) = tool_round(&outgoing, outgoing.messages(), &Interrupt::default());
    assert_eq!(result.unwrap().model, "one");
    assert!(notices.is_empty());
    assert_eq!(first.keys(), ["a"]);
    assert!(second.keys().is_empty());
}

#[test]
fn leaving_a_combo_with_continue_turn_brings_the_question_back() {
    let targets = [("openai", "a", "one"), ("anthropic", "b", "two")];
    // A Model picked outside the Combo asks before the history goes there.
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
    let mut chat = round_robin(&[first.clone(), second.clone()], &targets, true);
    exchange(&mut chat, "first").unwrap();
    assert!(matches!(chat.choose("openai::one"), Ok(Choice::Confirm(_))));
    // Another Combo is not selected in a Session with history, as before.
    assert_eq!(
        chat.select_combo(
            team("round-robin", &targets, false),
            team_keys(&targets, &["a", "b"]),
        )
        .unwrap_err(),
        "Start a new Session before selecting a Combo with different recipients."
    );
    // A Session that changed to a Combo without the setting before its history began gets the
    // question at its next Turn's first request to another account.
    let first = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
    let mut chat = round_robin(&[first.clone(), second.clone()], &targets, true);
    chat.select_combo(
        team("round-robin", &targets, false),
        team_keys(&targets, &["a", "b"]),
    )
    .unwrap();
    exchange(&mut chat, "first").unwrap();
    assert_eq!(
        chat.submit("second").unwrap_err(),
        Denied::OtherProvider {
            recipient: "anthropic".into(),
            active: "openai".into(),
        }
    );
    assert_eq!(first.keys(), ["a"]);
    assert!(second.keys().is_empty());
}

#[test]
fn a_cancelled_switch_or_unrelated_logout_keeps_the_combo_recipient() {
    use crate::application::combo::parse_combos;
    for cancel in [true, false] {
        let mut f = fixture();
        f.chat.login_all();
        let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","model":"org/model","account":"work"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        f.chat
            .select_combo(combo, vec![Credential::api_key("work")])
            .unwrap();
        exchange(&mut f.chat, "first").unwrap();
        if cancel {
            assert!(matches!(
                f.chat.choose("anthropic::org/model"),
                Ok(Choice::Confirm(_))
            ));
            f.chat.cancel();
        } else {
            f.chat.account_removed("openai", "unrelated");
        }
        exchange(&mut f.chat, "second").unwrap();
        assert_eq!(f.openai.keys(), ["work", "work"]);
        assert!(matches!(
            f.chat.choose("openai::openai-other"),
            Ok(Choice::Confirm(_))
        ));
        f.chat.cancel();
        exchange(&mut f.chat, "third").unwrap();
        assert_eq!(f.openai.keys(), ["work", "work", "work"]);
    }
}

#[test]
fn explicit_context_commands_can_start_before_a_prompt_without_unlocking_helpers() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    assert!(f.chat.compaction("Keep facts").unwrap().is_none());
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
        Denied::AwaitingPrompt
    );
    f.chat
        .restore(vec![user("Earlier."), assistant("Previous reply.")]);
    let resumed = f.chat.compaction("").unwrap().unwrap();
    assert_eq!(resumed.messages()[0], user("Earlier."));
    assert!(f.chat.inspection().is_ok());
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
        Denied::AwaitingPrompt
    );
    assert!(f.anthropic.requests().is_empty());
}

#[test]
fn rewind_instructions_end_like_compaction_with_or_without_context() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    f.chat
        .restore(vec![user("Earlier."), assistant("Previous reply.")]);
    let ending = |request: &Outgoing| {
        let Some(Message::User(prompt)) = request.messages().last() else {
            panic!("missing instructions");
        };
        prompt.split_once('\n').unwrap().1.to_owned()
    };
    for context in ["", "Keep facts"] {
        let expected = ending(&f.chat.compaction(context).unwrap().unwrap());
        for before in [None, Some(2)] {
            let request = f.chat.summarize(context, before).unwrap();
            assert_eq!(ending(&request), expected);
        }
    }
}

/// /subtask's fork and a summary send the conversation as its own requests do, so that they share
/// its cached start: the first prompt's texts are in the environment message there too.
#[test]
fn a_fork_and_a_summary_keep_the_first_prompts_texts_in_the_environment_message() {
    use crate::domain::orchestration::{Settings, Switches};
    let mut chat = fixture().chat;
    chat.login("anthropic").unwrap();
    chat.set_environment(&context::Environment {
        working: "D:/work".into(),
        repository: false,
        additional: Vec::new(),
        platform: "win32".into(),
    });
    let settings = Settings {
        ultracode: Some(true),
        ..Settings::default()
    };
    let mut history = vec![user("Earlier.")];
    let switches = Switches::new(settings, |_| None);
    history.extend(switches.notes(&history, None, None, "claude-opus-5-5"));
    assert_eq!(history.len(), 2);
    history.push(assistant("Previous reply."));
    chat.restore(history);
    let fork = chat.fork_request().unwrap();
    let compaction = chat.compaction("").unwrap().unwrap();
    let summary = chat.summarize("", Some(3)).unwrap();
    let main = chat.submit("Next.").unwrap();
    assert_eq!(main.messages().len(), 3);
    for request in [&fork, &compaction, &summary] {
        assert_eq!(request.messages()[..2], main.messages()[..2]);
        assert_eq!(
            request.request.context.environment,
            main.request.context.environment
        );
    }
}

#[test]
fn automatic_compaction_counts_the_pending_file_at_the_window() {
    let mut chat = fixture().chat;
    chat.login("anthropic").unwrap();
    chat.restore_history(
        vec![user("a"), assistant("b"), user("c"), assistant("d")],
        false,
    );
    let settings = AutoCompact {
        window: Some(3),
        ..Default::default()
    };
    // Four bytes of history and four of prompt fill two tokens. One more byte reaches three.
    let prompt = user("next");
    let file = context::Attachment {
        path: "file".into(),
        reading: context::Reading::Whole,
        numbered: "x".into(),
    };
    assert!(chat.automatic_compaction(&settings, &prompt, &[]).is_none());
    assert!(chat
        .automatic_compaction(&settings, &prompt, &[file])
        .is_some());
}

#[test]
fn compaction_stays_with_the_responder_and_never_releases_a_transfer() {
    use crate::application::combo::parse_combos;
    let mut f = fixture();
    f.chat.login_all();
    let settings = serde_json::json!({"combos":{"private":{"strategy":"priority","targets":[
        {"provider":"openai","model":"org/model","account":"work"}
    ]}}});
    let combo = parse_combos(&settings).unwrap().remove("private").unwrap();
    f.chat
        .select_combo(combo, vec![Credential::api_key("work")])
        .unwrap();
    exchange(&mut f.chat, "Private prompt.").unwrap();
    run(&f.chat.compaction("").unwrap().unwrap());
    assert_eq!(f.openai.keys(), ["work", "work"]);
    assert!(matches!(
        f.chat.choose("anthropic::org/model"),
        Ok(Choice::Confirm(_))
    ));
    f.chat.confirm().unwrap();
    assert_eq!(f.chat.compaction("").unwrap_err(), Denied::AwaitingPrompt);
    assert!(matches!(f.chat.inspection(), Err(Denied::AwaitingPrompt)));
    assert_eq!(
        f.chat.helper("anthropic").unwrap_err(),
        Denied::AwaitingPrompt
    );
    assert!(f.anthropic.requests().is_empty());
}

#[test]
fn requests_follow_the_model_for_tool_search() {
    let anthropic = Recording::new(
        "anthropic",
        "Anthropic",
        &["claude-opus-5-5", "claude-3-5-sonnet-20241022"],
        Some("claude-opus-5-5"),
    )
    .shared();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let mut chat = Chat::new(
        vec![anthropic.clone() as Arc<dyn Provider>],
        Box::new(store),
    );
    let actions = crate::application::tools::Actions::new(
        crate::domain::permission::Policy::default(),
        crate::domain::permission::Places {
            working: vec![std::path::PathBuf::from(r"D:\p\ws")],
            home: None,
        },
        crate::adapters::output::tools::Local::new(|_| None, false),
    );
    chat.offer(&actions);
    chat.login("anthropic").unwrap();
    let first = chat.submit("First prompt.").unwrap();
    assert!(first
        .request
        .tools
        .iter()
        .any(|tool| tool.name == "ToolSearch"));
    assert!(!first
        .request
        .tools
        .iter()
        .any(|tool| tool.name == "NotebookEdit"));
    let reply = run(&first);
    chat.finish(&reply);
    assert_eq!(
        chat.choose("anthropic::claude-3-5-sonnet-20241022"),
        Ok(Choice::Selected(model(
            "anthropic",
            "claude-3-5-sonnet-20241022"
        )))
    );
    let second = chat.submit("Second prompt.").unwrap();
    assert!(!second
        .request
        .tools
        .iter()
        .any(|tool| tool.name == "ToolSearch"));
    assert!(second
        .request
        .tools
        .iter()
        .any(|tool| tool.name == "NotebookEdit"));
    assert!(!second
        .request
        .context
        .environment
        .as_deref()
        .unwrap_or_default()
        .contains("via ToolSearch"));
    let reply = run(&second);
    chat.finish(&reply);
}

/// A fork sends with its parent's context, and a progress summary on it keeps the summary's
/// cache boundary all the same (agent-progress-print.json, cacheMarkerOnNewContent false).
#[test]
fn a_fork_summary_keeps_its_cache_boundary_on_the_parents_context() {
    let mut f = fixture();
    f.chat.login("anthropic").unwrap();
    let outgoing = f.chat.submit("prompt").unwrap();
    let fork = AgentTurn::fork("child".into());
    for summary in [false, true] {
        let mut request = outgoing.request.clone();
        Arc::make_mut(&mut request.context).compacting = summary;
        outgoing
            .isolated(request, Some(&fork), &mut |_| {}, &Interrupt::default())
            .unwrap();
    }
    let sent: Vec<bool> = (f.anthropic.requests().iter())
        .map(|request| request.context.compacting)
        .collect();
    assert_eq!(sent, [false, true]);
}

/// The Models and efforts of the sub-agents' requests a [`Levelled`] Provider got.
type Routes = Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>;

/// A Provider whose Model `small` has the level low alone, and any other the levels low and high,
/// with the one in force `forced`.
struct Levelled {
    id: &'static str,
    forced: std::sync::Mutex<&'static str>,
    sent: Routes,
}

impl Provider for Levelled {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.id
    }

    fn connect(&self, _: &Credential) -> Result<Catalog, String> {
        Ok(Catalog::default())
    }

    fn effort_sent(&self, model: &str, _: &Credential, asked: Option<&str>) -> Option<String> {
        let forced = *self.forced.lock().unwrap();
        let level = asked.unwrap_or(forced);
        match model {
            "small" => Some("low".into()),
            _ if matches!(level, "low" | "high") => Some(level.into()),
            _ => Some(forced.into()),
        }
    }

    fn stream(
        &self,
        request: &Request,
        _: &Credential,
        _: &mut dyn FnMut(Delta),
        _: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let asked = interrupt.turn().and_then(|turn| turn.effort.clone());
        let route = (request.model.clone(), asked);
        self.sent.lock().unwrap().push(route);
        Err(TurnError::Interrupted)
    }
}

/// What a sub-agent's requests go out on is told as it is sent: the Model and the effort chosen
/// for it, weighed against what the Model has, or the Turn's Model at the level in force. It keeps
/// both when the Session's change, also in the run a message resumes, and goes back to the
/// Provider it ran on when the Session is on another one (ADR 0100), but for another target of the
/// Combo it started in, on which it takes the Turn's Model.
#[test]
fn a_sub_agent_keeps_the_model_and_effort_it_started_on() {
    let sent = Routes::default();
    let provider = |id| {
        Arc::new(Levelled {
            id,
            forced: std::sync::Mutex::new("high"),
            sent: sent.clone(),
        })
    };
    let (first, second) = (provider("first"), provider("second"));
    let store = Memory::default()
        .with("first", Credential::api_key("one"))
        .with("second", Credential::api_key("two"));
    let mut chat = Chat::new(vec![first.clone(), second], Box::new(store));
    chat.login("first").unwrap();
    chat.login("second").unwrap();
    let route = |outgoing: &Outgoing, agent: &AgentTurn| {
        let told = outgoing.agent_route(agent);
        let request = outgoing.request.clone();
        let interrupt = Interrupt::default();
        let _ = outgoing.isolated(request, Some(agent), &mut |_| {}, &interrupt);
        let last = sent.lock().unwrap().last().unwrap().clone();
        assert_eq!((told.model.id.clone(), told.effort.clone()), last);
        assert_eq!(outgoing.agent_route(agent), told);
        [told.model.provider, last.0, last.1.unwrap()]
    };
    let chosen = |model: Option<&str>, effort: Option<&str>| {
        let id = format!("{model:?}{effort:?}");
        AgentTurn::chosen(id, model.map(str::to_owned), effort.map(str::to_owned))
    };
    chat.choose_headless("first::large").unwrap();
    let mut outgoing = chat.submit("prompt").unwrap();
    // The Combo further on is the conversation's from its start.
    outgoing.own = ["first", "second"].map(str::to_owned).into();
    let (plain, asking) = (chosen(None, None), chosen(None, Some("low")));
    let (small, wrong) = (
        chosen(Some("small"), Some("high")),
        chosen(None, Some("max")),
    );
    assert_eq!(route(&outgoing, &plain), ["first", "large", "high"]);
    assert_eq!(route(&outgoing, &asking), ["first", "large", "low"]);
    assert_eq!(route(&outgoing, &small), ["first", "small", "low"]);
    assert_eq!(route(&outgoing, &wrong), ["first", "large", "high"]);

    // Another Model, at another level, answers the Session now.
    chat.fail();
    *first.forced.lock().unwrap() = "low";
    chat.choose_headless("first::other").unwrap();
    let outgoing = chat.submit("next").unwrap();
    let anew = chosen(None, None);
    assert_eq!(route(&outgoing, &anew), ["first", "other", "low"]);
    assert_eq!(route(&outgoing, &plain), ["first", "large", "high"]);
    assert_eq!(route(&outgoing, &plain.fresh()), ["first", "large", "high"]);
    assert_eq!(route(&outgoing, &small.fresh()), ["first", "small", "low"]);

    chat.fail();
    let mut back = chat.submit("back").unwrap();
    // Another Provider answers the Session now.
    let mut elsewhere = Outgoing {
        provider: provider("second"),
        ..outgoing
    };
    let small = small.fresh();
    assert_eq!(route(&elsewhere, &small), ["first", "small", "low"]);
    // In a Combo it goes to the target that answers.
    elsewhere.credential.combo = true;
    let small = small.fresh();
    assert_eq!(route(&elsewhere, &small), ["second", "other", "high"]);
    let ran = small.ran().unwrap();
    assert_eq!(ran.model.qualified(), "second::other");
    assert_eq!(ran.effort.as_deref(), Some("high"));
    // Back on the first Provider it goes on as it was there.
    back.credential.combo = true;
    let small = small.fresh();
    assert_eq!(route(&back, &small), ["first", "small", "low"]);
    assert_eq!(small.ran().unwrap().model.qualified(), "first::small");
}

/// A Provider whose Models take the levels none, medium and high, with the one in force `forced`,
/// if any, and whose requests name `own` where nothing gives a level, as a ChatGPT account's do.
struct Unasked {
    own: Option<&'static str>,
    forced: std::sync::Mutex<Option<&'static str>>,
    sent: std::sync::Mutex<Vec<Option<String>>>,
}

impl Provider for Unasked {
    fn id(&self) -> &str {
        "unasked"
    }

    fn name(&self) -> &str {
        "Unasked"
    }

    fn connect(&self, _: &Credential) -> Result<Catalog, String> {
        Ok(Catalog::default())
    }

    fn effort_sent(&self, _: &str, _: &Credential, asked: Option<&str>) -> Option<String> {
        let level = match asked {
            Some(NO_EFFORT) => None,
            Some(level @ ("none" | "medium" | "high")) => Some(level),
            _ => *self.forced.lock().unwrap(),
        };
        level.or(self.own).map(str::to_owned)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        _: &mut dyn FnMut(Delta),
        _: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sent = match interrupt.settled_effort() {
            Some(told) => Some(told.to_owned()).filter(|told| told != NO_EFFORT),
            None => self.effort_sent(&request.model, key, interrupt.effort()),
        };
        self.sent.lock().unwrap().push(sent);
        Err(TurnError::Interrupted)
    }
}

/// What is told of a sub-agent as it starts is what each of its requests carries, whatever the
/// Session changes to after that, also where no request can ask for it by name: a level the
/// Provider sends of its own, which its Model does not list, and no level at all.
#[test]
fn a_sub_agents_requests_carry_the_level_told_as_it_starts() {
    for (own, forced, chosen, level) in [
        (Some("low"), Some("medium"), Some(NO_EFFORT), Some("low")),
        (Some("low"), Some("medium"), Some("max"), Some("medium")),
        (Some("low"), None, None, Some("low")),
        (None, None, None, None),
        (None, None, Some("max"), None),
        (None, Some("none"), None, None),
        (None, Some("medium"), Some(NO_EFFORT), None),
    ] {
        let provider = Arc::new(Unasked {
            own,
            forced: std::sync::Mutex::new(forced),
            sent: Default::default(),
        });
        let store = Memory::default().with("unasked", Credential::api_key("one"));
        let mut chat = Chat::new(vec![provider.clone()], Box::new(store));
        chat.login("unasked").unwrap();
        chat.choose_headless("unasked::large").unwrap();
        let outgoing = chat.submit("prompt").unwrap();
        let agent = AgentTurn::chosen("a1".into(), None, chosen.map(str::to_owned));

        let told = outgoing.start_agent(&agent);

        *provider.forced.lock().unwrap() = Some("high");
        for agent in [&agent, &agent, &agent.fresh()] {
            let request = outgoing.request.clone();
            let interrupt = Interrupt::default();
            let _ = outgoing.isolated(request, Some(agent), &mut |_| {}, &interrupt);
        }
        let case = format!("{own:?}, {forced:?}, {chosen:?}");
        assert_eq!(told.effort.as_deref(), level, "{case}");
        // A body's word `none` says that it asks for no level.
        let sent = provider.sent.lock().unwrap().clone();
        let sent = sent
            .iter()
            .map(|sent| sent.as_deref().filter(|level| *level != "none"));
        assert_eq!(sent.collect::<Vec<_>>(), [level; 3], "{case}");
    }
}

#[test]
fn agent_rounds_keep_one_identity_and_their_reasoning_origin() {
    use crate::application::combo::parse_combos;
    use std::sync::Mutex;
    type Seen = Arc<Mutex<Vec<(Option<String>, Vec<Message>)>>>;
    struct Thinks(Seen);
    impl Provider for Thinks {
        fn id(&self) -> &str {
            "openai"
        }
        fn name(&self) -> &str {
            "OpenAI"
        }
        fn connect(&self, _: &Credential) -> Result<Catalog, String> {
            Ok(Catalog::default())
        }
        fn stream(
            &self,
            request: &Request,
            _: &Credential,
            _: &mut dyn FnMut(Delta),
            _: &mut dyn FnMut(Event),
            interrupt: &Interrupt,
        ) -> Result<Reply, TurnError> {
            let turn = interrupt.turn().map(|turn| turn.session_id.clone());
            self.0
                .lock()
                .unwrap()
                .push((turn, request.messages.clone()));
            let now = std::time::Instant::now();
            Ok(Reply {
                model: request.model.clone(),
                text: "ok".into(),
                stop_reason: Some("end_turn".into()),
                refused: false,
                usage: crate::domain::turn::Usage::default(),
                timeline: crate::domain::turn::Timeline {
                    sent: now,
                    first_event: now,
                    first_text: Some(now),
                    finished: now,
                },
                requests: 1,
                after: None,
                cut_call: false,
                content: vec![legacy_thinking(), Content::Text("ok".into())],
            })
        }
    }
    let seen = Seen::default();
    let mut chat = Chat::new(
        vec![Arc::new(Thinks(seen.clone()))],
        Box::new(Memory::default()),
    );
    chat.set_session_id("parent");
    let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
        {"provider":"openai","account":"work","model":"one"}
    ]}}});
    let mut key = Credential::api_key("synthetic");
    key.account_id = Some("work".into());
    chat.select_combo(
        parse_combos(&settings).unwrap().remove("team").unwrap(),
        vec![key],
    )
    .unwrap();
    let outgoing = chat.submit("prompt").unwrap();
    // The parent's request picks the responder the agent stays with.
    run(&outgoing);
    seen.lock().unwrap().clear();
    let agent = AgentTurn::new("child".into());
    let foreign = Content::Thinking {
        thinking: "private".into(),
        signature: "opaque".into(),
        origin: Some(["anthropic".into(), "work".into()]),
        took: None,
    };
    let mut messages = vec![user("task")];
    for _ in 0..2 {
        let mut round = messages.clone();
        round.push(Message::AssistantBlocks(vec![foreign.clone()]));
        let reply = outgoing
            .isolated(
                Request {
                    messages: round,
                    ..outgoing.request.clone()
                },
                Some(&agent),
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert!(matches!(
            &reply.content[0],
            Content::Thinking { origin: Some([provider, id]), .. }
                if provider == "openai" && id == "work"
        ));
        messages.push(Message::AssistantBlocks(reply.content));
        messages.push(user("next"));
    }
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].0.as_deref(), Some("parent:agent:child"));
    assert_eq!(seen[1].0, seen[0].0);
    // The foreign block, and the message it alone filled, is left out; the agent's own
    // reasoning goes back.
    assert_eq!(seen[0].1, [user("task")]);
    assert!(matches!(
        &seen[1].1[1],
        Message::AssistantBlocks(blocks) if matches!(
            &blocks[0],
            Content::Thinking { origin: Some([provider, _]), .. } if provider == "openai"
        )
    ));
    assert!(!seen[1].1.iter().any(|message| matches!(
        message,
        Message::AssistantBlocks(blocks) if blocks.contains(&foreign)
    )));
}

#[test]
fn rewind_summary_empty_slot_is_not_a_boundary() {
    let mut chat = Chat::new(vec![], Box::new(Memory::default()));
    chat.set_context(Context {
        environment: Some("workspace".into()),
        ..Default::default()
    });
    chat.restore(vec![
        Message::UserBlocks(vec![]),
        Message::System(String::new()),
    ]);
    assert_eq!(
        chat.request_context("").environment.as_deref(),
        Some("workspace")
    );
}

/// The compacting status repeats while the summary request is out, and stops with it.
#[test]
fn the_compaction_heartbeat_beats_until_its_work_returns() {
    let beats = std::sync::atomic::AtomicUsize::new(0);
    let every = std::time::Duration::from_millis(20);
    let started = std::time::Instant::now();
    let result = heartbeat(
        every,
        || {
            beats.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        },
        || {
            // The work lasts until the second beat: a busy machine starts the thread that beats
            // when it likes.
            while beats.load(std::sync::atomic::Ordering::SeqCst) < 2 {
                assert!(started.elapsed().as_secs() < 20, "fewer than two beats");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            7
        },
    );
    assert_eq!(result, 7);
    let counted = beats.load(std::sync::atomic::Ordering::SeqCst);
    let most = started.elapsed().as_millis() / every.as_millis();
    assert!(counted as u128 <= most, "{counted} beats of {most}");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(beats.load(std::sync::atomic::Ordering::SeqCst), counted);
    assert_eq!(COMPACTING_STATUS_EVERY, std::time::Duration::from_secs(30));
}

/// An OpenAI chat whose Provider gives its n-th request `replies[n - 1]`, and a request's route
/// for the title requests; OpenAI needs no helper Model (ADR 0007).
fn title_route(replies: &[&str], failing: &[usize]) -> (Outgoing, Arc<Recording>) {
    let recording =
        Arc::new(Recording::new("openai", "OpenAI", &["gpt"], Some("gpt")).replying(replies));
    let provider = Arc::new(Failing {
        inner: recording.clone(),
        failing: failing
            .iter()
            .map(|&n| (n, answer_of(400, false, "refused")))
            .collect(),
    });
    let store = Memory::default().with("openai", Credential::api_key(OPENAI_KEY));
    let mut chat = Chat::new(vec![provider as Arc<dyn Provider>], Box::new(store));
    assert_eq!(chat.login_all(), []);
    (chat.submit("Main prompt.").unwrap(), recording)
}

/// Waits for the open title request's reply and returns the title it gave.
fn settle(titles: &mut TitleRequests) -> Option<String> {
    let started = std::time::Instant::now();
    loop {
        if let Some(title) = titles.take_title() {
            return Some(title);
        }
        if !titles.is_open() {
            return None;
        }
        assert!(started.elapsed().as_secs() < 30, "no title reply");
        std::thread::yield_now();
    }
}

/// The prompt text each title request carried.
fn asked_texts(recording: &Recording) -> Vec<String> {
    recording
        .requests()
        .iter()
        .map(|request| match &request.messages[..] {
            [Message::User(prompt)] => prompt.split_once("User prompt:\n").unwrap().1.to_owned(),
            other => panic!("not a title request: {other:?}"),
        })
        .collect()
}

const TITLED: &str = r#"{"title": "A title"}"#;

#[test]
fn a_title_is_asked_for_ten_characters_after_trimming_and_not_for_nine() {
    let (route, recording) = title_route(&[TITLED], &[]);
    let mut titles = TitleRequests::default();
    for short in ["abcdefghi", "   abcdefghi \n", ""] {
        assert!(!titles.ask(&route, &user(short)), "{short:?}");
    }
    assert!(titles.ask(&route, &user("  abcdefghij  ")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(asked_texts(&recording), ["abcdefghij"]);
}

#[test]
fn a_titled_reply_ends_the_asking() {
    let (route, recording) = title_route(&[TITLED, TITLED], &[]);
    let mut titles = TitleRequests::default();
    assert!(titles.ask(&route, &user("Alpha topic.")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert!(!titles.ask(&route, &user("Bravo topic.")));
    assert_eq!(asked_texts(&recording), ["Alpha topic."]);
}

#[test]
fn one_title_request_is_open_at_a_time() {
    let (route, recording) = title_route(&["ok", TITLED], &[]);
    let mut titles = TitleRequests::default();
    assert!(titles.ask(&route, &user("Alpha topic.")));
    // Open until its reply is taken, however long ago it arrived.
    assert!(!titles.ask(&route, &user("Bravo topic.")));
    assert_eq!(settle(&mut titles), None);
    assert!(titles.ask(&route, &user("Charlie topic.")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(asked_texts(&recording), ["Alpha topic.", "Charlie topic."]);
}

#[test]
fn the_second_reply_that_is_no_title_drops_the_waiting_text() {
    let (route, recording) = title_route(&["ok", r#"{"title": " "}"#, TITLED], &[]);
    let mut titles = TitleRequests::default();
    assert!(titles.ask(&route, &user("Alpha topic.")));
    assert_eq!(settle(&mut titles), None);
    // A short prompt asks for the text that still waits.
    assert!(titles.ask(&route, &user("go on")));
    assert_eq!(settle(&mut titles), None);
    assert!(!titles.ask(&route, &user("more")));
    assert!(titles.ask(&route, &user("Delta topic.")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(
        asked_texts(&recording),
        ["Alpha topic.", "Alpha topic.", "Delta topic."]
    );
}

#[test]
fn a_new_long_prompt_takes_the_waiting_texts_place_with_both_replies_left() {
    let (route, recording) = title_route(&["ok", "ok", "ok"], &[]);
    let mut titles = TitleRequests::default();
    for prompt in ["Alpha topic.", "Bravo topic.", "go on"] {
        assert!(titles.ask(&route, &user(prompt)), "{prompt}");
        assert_eq!(settle(&mut titles), None);
    }
    assert!(!titles.ask(&route, &user("more")));
    assert_eq!(
        asked_texts(&recording),
        ["Alpha topic.", "Bravo topic.", "Bravo topic."]
    );
}

#[test]
fn a_failed_title_request_keeps_the_waiting_text() {
    let (route, recording) = title_route(&["", "", "", TITLED], &[1, 2, 3]);
    let mut titles = TitleRequests::default();
    for prompt in ["Alpha topic.", "go on", "more"] {
        assert!(titles.ask(&route, &user(prompt)), "{prompt}");
        assert_eq!(settle(&mut titles), None);
    }
    assert!(titles.ask(&route, &user("yes")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(asked_texts(&recording), ["Alpha topic."; 4]);
}

#[test]
fn a_batch_of_prompts_asks_with_the_first() {
    let (route, recording) = title_route(&[TITLED], &[]);
    let mut titles = TitleRequests::default();
    let batch = Message::UserBlocks(vec![
        Content::Text(USER_INTERRUPT.into()),
        Content::Text("Alpha topic.".into()),
        Content::Text("Bravo topic.".into()),
    ]);
    assert!(titles.ask(&route, &batch));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(asked_texts(&recording), ["Alpha topic."]);
}

/// The two targets of the title tests: an OpenAI and an Anthropic account, each with its Model.
const GPT: (&str, &str, &str) = ("openai", "work", "gpt-main");
const CLAUDE: (&str, &str, &str) = ("anthropic", "home", "claude-main");

fn gpt() -> Recording {
    Recording::new("openai", "OpenAI", &["gpt-main"], Some("gpt-main"))
}

fn claude() -> Recording {
    Recording::new(
        "anthropic",
        "Anthropic",
        &["claude-main"],
        Some("claude-main"),
    )
}

/// A chat on a Combo over `targets` in priority order, with `continueTurn`, each account's key
/// naming the account, and with `helper` as Anthropic's helper Model.
fn title_team(
    providers: Vec<Arc<dyn Provider>>,
    targets: &[(&str, &str, &str)],
    helper: Option<&str>,
) -> Chat {
    let mut chat = Chat::new(providers, Box::new(Memory::default()))
        .with_anthropic_fetch_model(helper.map(str::to_owned));
    let accounts: Vec<&str> = targets.iter().map(|(_, account, _)| *account).collect();
    chat.select_combo(
        team("priority", targets, true),
        team_keys(targets, &accounts),
    )
    .unwrap();
    chat
}

/// Waits for `recording`'s `count`-th request: a title request goes out on its own thread.
fn wait_requests(recording: &Recording, count: usize) {
    let started = std::time::Instant::now();
    while recording.requests().len() < count {
        assert!(started.elapsed().as_secs() < 10, "no request {count}");
        std::thread::yield_now();
    }
}

/// The Model and account of each title request `recording` took, and the prompt text it carried.
fn title_requests(recording: &Recording) -> Vec<(String, String, String)> {
    let requests = recording.requests().into_iter().zip(recording.keys());
    requests
        .filter_map(|(request, account)| match &request.messages[..] {
            [Message::User(prompt)] => {
                let (_, text) = prompt.split_once("User prompt:\n")?;
                Some((request.model.clone(), account, text.to_owned()))
            }
            _ => None,
        })
        .collect()
}

fn titled(model: &str, account: &str, text: &str) -> (String, String, String) {
    (model.into(), account.into(), text.into())
}

/// ADR 0001, amendment of 2026-12-24: a sub-agent's labels come from the haiku family of its
/// Provider, from its own Model where that Provider lists none, and from a fork where Anthropic's
/// helper variables name another Model or its requests go to a gateway.
#[test]
fn a_sub_agents_labels_are_written_by_the_haiku_family() {
    let through = |gateway, provider: &'static str, models: &[&str], helper: Option<&str>| {
        let mut recording = Recording::new(provider, "Listed", models, Some(models[0]));
        recording.gateway = gateway;
        let recording = recording.shared();
        let store = Memory::default().with(provider, Credential::api_key("key"));
        let mut chat = Chat::new(vec![recording], Box::new(store))
            .with_anthropic_fetch_model(helper.map(str::to_owned));
        chat.login(provider).unwrap();
        let outgoing = chat.submit("Go.").unwrap();
        chat.label_writer(&outgoing)
    };
    let asked = |provider, models: &[&str], helper| through(false, provider, models, helper);
    let haiku = Writer::Short(Some("claude-haiku-5-5".into()));
    let claude = ["claude-opus-5-5", "claude-haiku-5-5"];
    assert_eq!(through(true, "anthropic", &claude, None), Writer::Fork);
    assert_eq!(asked("anthropic", &claude, None), haiku);
    assert_eq!(asked("anthropic", &claude, Some("helper")), Writer::Fork);
    assert_eq!(asked("openai", &["gpt-main"], None), Writer::Short(None));
    // The helper variables are Anthropic's alone.
    assert_eq!(
        asked("openai", &["gpt-main"], Some("helper")),
        Writer::Short(None)
    );
}

#[test]
fn a_combo_asks_the_target_that_answered_for_the_title_and_no_target_before_it_has() {
    let (first, release) = gpt().gated(&["Done."]);
    let first = first.shared();
    let second = claude().shared();
    let mut chat = title_team(
        vec![first.clone(), second.clone()],
        &[GPT, CLAUDE],
        Some("claude-helper"),
    );
    let outgoing = chat.submit("Alpha topic.").unwrap();
    let mut titles = TitleRequests::default();
    titles.ask(&outgoing, &user("Alpha topic."));
    titles.send_awaited();
    assert!(!titles.is_open());
    std::thread::scope(|scope| {
        let reply = scope.spawn(|| run(&outgoing));
        wait_requests(&first, 1);
        // The request is out and its reply is not here: still no title request.
        titles.send_awaited();
        assert!(!titles.is_open());
        drop(release);
        reply.join().unwrap();
    });
    assert_eq!(title_requests(&first), []);
    titles.send_awaited();
    wait_requests(&first, 2);
    assert_eq!(settle(&mut titles), None);
    assert_eq!(
        title_requests(&first),
        [titled("gpt-main", "work", "Alpha topic.")]
    );
    assert_eq!(first.requests().len(), 2);
    assert!(second.requests().is_empty());
}

/// A tool server's result is counted on the account that answers, which a Combo has only once a
/// target answered, and not at all where that Provider has no count request.
#[test]
fn a_combo_counts_a_tool_servers_result_on_the_target_that_answered() {
    for uncounted in [false, true] {
        let mut first = gpt();
        first.fail_prompt("Alpha topic.", answer_of(429, false, "busy"));
        let first = first.shared();
        let mut second = claude().replying(&["Done."]);
        second.uncounted = uncounted;
        let second = second.shared();
        let mut chat = title_team(vec![first.clone(), second.clone()], &[GPT, CLAUDE], None);
        let outgoing = chat.submit("Alpha topic.").unwrap();
        assert!(outgoing.result_counter().is_none());
        run(&outgoing);
        let counter = outgoing.result_counter();
        assert_eq!(counter.is_none(), uncounted);
        if let Some(counter) = counter {
            let blocks = [ResultBlock::Text("A long result".into())];
            counter.count(&blocks, &Interrupt::default());
            assert_eq!(second.counted(), ["A long result"]);
        }
        assert!(first.counted().is_empty());
    }
}

/// A tool server's result waits 45 seconds in all for its count, as the comparator's does; the
/// counts of `/context` keep the adapter's own limit.
#[test]
fn only_a_tool_servers_result_is_counted_with_a_limit_of_its_own() {
    let recording = claude().shared();
    let mut chat = title_team(vec![recording.clone()], &[CLAUDE], None);
    let outgoing = chat.submit("Alpha topic.").unwrap();
    run(&outgoing);
    let blocks = [ResultBlock::Text("A long result".into())];
    let counter = outgoing.result_counter().unwrap();
    counter.count(&blocks, &Interrupt::default());
    let limit = Some(std::time::Duration::from_secs(45));
    assert_eq!(recording.counts(), [("claude-main".to_owned(), limit)]);
}

#[test]
fn a_title_is_not_asked_of_a_target_that_refused_the_first_request() {
    let mut first = gpt();
    first.fail_prompt("Alpha topic.", answer_of(429, false, "busy"));
    let first = first.shared();
    let second = claude().replying(&["Done.", TITLED]).shared();
    let mut chat = title_team(
        vec![first.clone(), second.clone()],
        &[GPT, CLAUDE],
        Some("claude-helper"),
    );
    let outgoing = chat.submit("Alpha topic.").unwrap();
    let mut titles = TitleRequests::default();
    titles.ask(&outgoing, &user("Alpha topic."));
    run(&outgoing);
    titles.send_awaited();
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(
        title_requests(&second),
        [titled("claude-helper", "home", "Alpha topic.")]
    );
    assert_eq!(title_requests(&first), []);
}

#[test]
fn a_later_request_that_moves_to_another_target_sends_no_second_title_request() {
    // When the shell sends the awaited request: while the Turn's first target still answers,
    // then left open or answered before the tool round, or only after the round moved on.
    for when in ["open", "titled", "late"] {
        // The tool round's request is the first target's second after a late title request.
        let (replies, round) = match when {
            "late" => (["Done.", "", TITLED], 2),
            _ => (["Done.", TITLED, ""], 3),
        };
        let first = gpt().replying(&replies).shared();
        let failing = Arc::new(Failing {
            inner: first.clone(),
            failing: vec![(round, answer_of(429, false, "busy"))],
        });
        let second = claude().shared();
        let mut chat = title_team(
            vec![failing, second.clone()],
            &[GPT, CLAUDE],
            Some("claude-helper"),
        );
        let outgoing = chat.submit("Alpha topic.").unwrap();
        let mut titles = TitleRequests::default();
        titles.ask(&outgoing, &user("Alpha topic."));
        run(&outgoing);
        if when != "late" {
            titles.send_awaited();
            wait_requests(&first, 2);
        }
        if when == "titled" {
            assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
        }
        let messages = [
            user("Alpha topic."),
            Message::AssistantBlocks(vec![call("t1")]),
            tool_result("t1"),
        ];
        outgoing
            .continue_with(&messages, &mut |_| {}, &mut |_| {}, &Interrupt::default())
            .unwrap();
        assert_eq!(second.requests().len(), 1, "{when}: the round moved on");
        titles.send_awaited();
        if when != "titled" {
            assert_eq!(
                settle(&mut titles).as_deref(),
                Some("A title"),
                "{when}: asked"
            );
        }
        titles.send_awaited();
        assert!(!titles.is_open(), "{when}");
        assert_eq!(
            title_requests(&first),
            [titled("gpt-main", "work", "Alpha topic.")],
            "{when}"
        );
        assert_eq!(second.requests().len(), 1, "{when}");
    }
}

#[test]
fn a_combo_turn_that_ends_without_a_reply_asks_for_no_title_and_the_next_prompt_may() {
    // The end, the next prompt, and the text its title request carries: a short one asks with
    // the earlier text that still waits.
    for (end, next, asked) in [
        ("interrupted", "go on", "Alpha topic."),
        ("every target failed", "Bravo topic.", "Bravo topic."),
    ] {
        let mut first = gpt();
        let mut second = claude();
        if end == "interrupted" {
            first.fail_prompt("Alpha topic.", TurnError::Interrupted);
        } else {
            first.fail_prompt("Alpha topic.", answer_of(429, false, "busy"));
            second.fail_prompt("Alpha topic.", answer_of(429, false, "busy"));
        }
        let (first, second) = (first.shared(), second.shared());
        let mut chat = title_team(
            vec![first.clone(), second.clone()],
            &[GPT, CLAUDE],
            Some("claude-helper"),
        );
        let outgoing = chat.submit("Alpha topic.").unwrap();
        let mut titles = TitleRequests::default();
        titles.ask(&outgoing, &user("Alpha topic."));
        assert!(
            outgoing.run(&mut |_| {}, &Interrupt::default()).is_err(),
            "{end}"
        );
        titles.send_awaited();
        assert!(!titles.is_open(), "{end}");
        chat.fail();

        let outgoing = chat.submit(next).unwrap();
        titles.ask(&outgoing, &user(next));
        run(&outgoing);
        titles.send_awaited();
        wait_requests(&first, 3);
        assert_eq!(settle(&mut titles), None, "{end}");
        assert_eq!(
            title_requests(&first),
            [titled("gpt-main", "work", asked)],
            "{end}"
        );
        assert_eq!(title_requests(&second), [], "{end}");
    }
}

#[test]
fn a_title_request_withdrawn_before_the_combos_first_reply_is_not_sent() {
    let first = gpt().shared();
    let mut chat = title_team(vec![first.clone(), claude().shared()], &[GPT, CLAUDE], None);
    let outgoing = chat.submit("Alpha topic.").unwrap();
    let mut titles = TitleRequests::default();
    titles.ask(&outgoing, &user("Alpha topic."));
    titles.withdraw();
    run(&outgoing);
    titles.send_awaited();
    assert!(!titles.is_open());
    assert_eq!(first.requests().len(), 1);
}

#[test]
fn the_answering_targets_title_model_follows_the_rule_without_a_combo() {
    for (targets, helper, asked) in [
        ([CLAUDE, GPT], Some("claude-helper"), Some("claude-helper")),
        ([CLAUDE, GPT], None, None),
        ([GPT, CLAUDE], Some("claude-helper"), Some("gpt-main")),
        ([GPT, CLAUDE], None, Some("gpt-main")),
    ] {
        let openai = gpt().shared();
        let anthropic = claude().shared();
        let mut chat = title_team(vec![openai.clone(), anthropic.clone()], &targets, helper);
        let outgoing = chat.submit("Alpha topic.").unwrap();
        let mut titles = TitleRequests::default();
        titles.ask(&outgoing, &user("Alpha topic."));
        run(&outgoing);
        titles.send_awaited();
        assert_eq!(titles.is_open(), asked.is_some(), "{targets:?} {helper:?}");
        settle(&mut titles);
        let (answered, other) = match targets[0].0 {
            "anthropic" => (&anthropic, &openai),
            _ => (&openai, &anthropic),
        };
        let expected: Vec<_> = asked
            .map(|model| titled(model, targets[0].1, "Alpha topic."))
            .into_iter()
            .collect();
        assert_eq!(title_requests(answered), expected, "{targets:?} {helper:?}");
        assert!(other.requests().is_empty(), "{targets:?} {helper:?}");
    }
}

/// ADR 0007: a background Session's questions about its Turn go to the Provider that answered
/// it, a Combo's target of the first reply among them: to Anthropic on its helper Model, and not
/// without one, and to any other Provider on its own Model.
#[test]
fn a_jobs_questions_go_to_the_provider_that_answered_the_turn() {
    use crate::application::job_report::{Ended, Report, Reports};

    const ANSWERS: [&str; 3] = ["Done.", r#"{"state": "done"}"#, "alpha topic"];
    // The first target refuses or answers; the Model and account asked, on Anthropic or not.
    for (refuses, helper, asked) in [
        (true, Some("claude-helper"), Some(("claude-helper", "home"))),
        (true, None, None),
        (false, Some("claude-helper"), Some(("gpt-main", "work"))),
        (false, None, Some(("gpt-main", "work"))),
    ] {
        let mut first = gpt().replying(&ANSWERS);
        if refuses {
            first.fail_prompt("Alpha topic.", answer_of(429, false, "busy"));
        }
        let first = first.shared();
        let second = claude().replying(&ANSWERS).shared();
        let mut chat = title_team(vec![first.clone(), second.clone()], &[GPT, CLAUDE], helper);
        let outgoing = chat.submit("Alpha topic.").unwrap();
        let route = outgoing.title_route();
        run(&outgoing);
        let mut reports = Reports::default();
        reports.turn_started("Alpha topic.");
        reports.turn_ended(
            route,
            Ended {
                intent: "Alpha topic.".into(),
                named: false,
                taken: Vec::new(),
                reply: "Done.".into(),
                messages: Vec::new(),
            },
        );
        let case = format!("refuses: {refuses}, helper: {helper:?}");
        let (mut state, mut name) = (None, None);
        let started = std::time::Instant::now();
        while reports.is_open() {
            assert!(started.elapsed().as_secs() < 30, "{case}: no report");
            match reports.take() {
                Some(Report::Assessed(assessment)) => state = Some(assessment.state),
                Some(Report::Named(given)) => name = Some(given),
                None => std::thread::yield_now(),
            }
        }
        assert_eq!(state.as_deref(), asked.map(|_| "done"), "{case}");
        assert_eq!(name.as_deref(), asked.map(|_| "alpha topic"), "{case}");
        // After the Turn's own request to the target that answered it, both questions.
        let (answered, other) = match refuses {
            true => (&second, &first),
            false => (&first, &second),
        };
        let sent = answered.requests().into_iter().zip(answered.keys());
        let questions: Vec<_> = (sent.skip(1))
            .map(|(request, account)| (request.model.clone(), account))
            .collect();
        let expected: Vec<_> = (asked.into_iter().cycle())
            .take(2)
            .map(|(model, account)| (model.to_owned(), account.to_owned()))
            .collect();
        assert_eq!(questions, expected, "{case}");
        assert_eq!(other.requests().len(), usize::from(refuses), "{case}");
    }
}

#[test]
fn a_withdrawn_title_request_is_forgotten_and_the_next_prompt_asks() {
    let (route, recording) = title_route(&[TITLED, TITLED], &[]);
    let mut titles = TitleRequests::default();
    assert!(titles.ask(&route, &user("Alpha topic.")));
    while recording.requests().is_empty() {
        std::thread::yield_now();
    }
    titles.withdraw();
    assert!(!titles.is_open());
    assert_eq!(titles.take_title(), None);
    // The withdrawn text waits no more.
    assert!(!titles.ask(&route, &user("go on")));
    assert!(titles.ask(&route, &user("Bravo topic.")));
    assert_eq!(settle(&mut titles).as_deref(), Some("A title"));
    assert_eq!(asked_texts(&recording), ["Alpha topic.", "Bravo topic."]);
}
