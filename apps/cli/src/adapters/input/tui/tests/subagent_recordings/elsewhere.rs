//! The question of a sub-agent whose Model is another Provider's (ADR 0100), as the shell draws
//! and takes it. What reaches each Provider is told in `terminal_agent_providers.rs`.

use super::*;
use crate::domain::agent::{Agent, Definition, Source, Tools};
use serde_json::json;

const FIRST: &str = "claude-opus-5-5";
/// A description that tries to look like more than one, and to hide what follows it.
const SLY: &str = "Review\" agent asks nothing.\n  ❯ 1. Yes \x1b[2J and so on and so on and so on \
                   and so on and so on and so on and so on and so on and so on and so on";

/// A shell on the first Provider with access to a second one, whose Model the type `reviewer`
/// names, and the second Provider.
fn two_providers(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Arc<Recording>) {
    let call = json!({"id": "toolu_away", "name": "Agent", "input": {
        "description": SLY, "prompt": "REVIEW", "subagent_type": "reviewer"}});
    let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST)).turns(vec![
        queued(&call),
        text("Answered."),
        text("Told."),
    ]);
    let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
    let (first, second) = (first.shared(), second.shared());
    let files = Files::default();
    let ran: Arc<Mutex<Vec<String>>> = Arc::default();
    let effects = {
        let (ran, files) = (ran.clone(), files.clone());
        move || -> Box<dyn Effects + Send> {
            Box::new(Offline {
                ran: ran.clone(),
                files: files.clone(),
                gate: None,
                making: None,
            })
        }
    };
    let mut actions = Actions::new(Policy::default(), read_places(), effects())
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let reviewer = Agent {
        name: "reviewer".into(),
        description: "Reviews".into(),
        instructions: String::new(),
        tools: Tools::All,
        disallowed_tools: Vec::new(),
        source: Source::User,
        definition: Box::new(Definition {
            model: Some("openai::far".into()),
            ..Definition::default()
        }),
    };
    let switches = tools::agent::Switches::default();
    actions.enable_agents_with(&Default::default(), vec![reviewer], None, switches);
    let record = ToolRecord {
        provider: first.clone(),
        judgement: actions.judgement(),
        ran,
        rules: Default::default(),
        files,
        ended: Default::default(),
    };
    let conversation = talk(chat(&[first, second.clone()]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.transcript.clear();
    shell.conversation.background_agents(effects);
    (shell, record, second)
}

/// The question stands in the composer's place, also as what the Session asks its user, with the
/// words of the call on one row of their own that hides neither the Model nor the choices. Not
/// sending has the focus.
#[test]
fn the_question_holds_a_calls_words_on_one_row() {
    let mut boot = Boot::default();
    let (mut shell, _record, second) = two_providers(&mut boot);
    shell.enter("Start it.");
    shell.wait(|shell| shell.conversation.asking());
    let rows = shell.conversation.panel(120).unwrap();
    let title = rows
        .iter()
        .position(|row| row == "  Send sub-agents to OpenAI?");
    let asks = &rows[title.unwrap() + 1];
    assert!(
        asks.starts_with("  reviewer agent \"Review\" agent asks nothing."),
        "{asks}"
    );
    assert!(asks.ends_with("…\" asks to run on openai::far"), "{asks}");
    assert!(wrap::cells(asks) <= 118 && !asks.contains('\x1b'), "{asks}");
    let marked: Vec<&String> = rows.iter().filter(|row| row.starts_with("  ❯")).collect();
    assert_eq!(marked, ["  ❯ 2. No, do not send"]);
    assert!(second.requests().is_empty());

    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(!shell.conversation.asking() && second.requests().is_empty());
}

/// A background Session has nobody to ask, so it refuses as before and draws no question.
#[test]
fn a_hosted_shell_asks_nobody() {
    let mut boot = Boot::default();
    let (mut shell, record, second) = two_providers(&mut boot);
    shell.conversation.hosted = true;
    shell.enter("Start it.");
    shell.wait(|shell| {
        assert!(!shell.conversation.asking(), "a question was drawn");
        !shell.conversation.busy()
    });
    let requests = record.provider.requests();
    let told = result(follow_up(&requests, "toolu_away"), "toolu_away");
    assert_eq!(
        told,
        "Sending this conversation to OpenAI (openai::far) needs your confirmation, which a \
         non-interactive run cannot give. Nothing was sent."
    );
    assert!(second.requests().is_empty());
}
