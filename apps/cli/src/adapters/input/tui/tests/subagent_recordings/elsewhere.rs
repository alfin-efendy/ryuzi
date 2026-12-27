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
    let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
    providers_of(boot, SLY, second)
}

/// [`two_providers`] with the `description` of the call and what the `second` Provider replies.
fn providers_of<'a>(
    boot: &'a mut Boot,
    description: &str,
    second: Recording,
) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
    let call = json!({"id": "toolu_away", "name": "Agent", "input": {
        "description": description, "prompt": "REVIEW", "subagent_type": "reviewer"}});
    let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST)).turns(vec![
        queued(&call),
        text("Answered."),
        text("Told."),
        text("Told again."),
        text("Told once more."),
    ]);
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
    assert_eq!(marked, ["  ❯ No, do not send"]);
    assert!(second.requests().is_empty());

    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(!shell.conversation.asking() && second.requests().is_empty());
}

/// The question does not open over a prompt the person writes, but once the composer had no key
/// for a while. No digit answers it, so none that was meant for the draft is a yes, and the draft
/// is there again after the answer.
#[test]
fn the_question_waits_for_a_draft_and_takes_no_digit() {
    const DRAFT: &str = "also do step 2 of the other plan";
    let mut boot = Boot::default();
    let (mut shell, _record, second) = two_providers(&mut boot);
    shell.enter("Start it.");
    for c in DRAFT.chars() {
        shell.key(Key::Char(c));
        let next = Instant::now() + Duration::from_millis(80);
        while Instant::now() < next {
            shell.tick(Instant::now());
            assert!(!shell.conversation.asking(), "asked before {c:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }
    let typed = Instant::now();
    shell.wait(|shell| shell.conversation.asking());
    assert!(typed.elapsed() > Duration::from_millis(1_300));
    for digit in ['1', '2', '\u{ff11}'] {
        shell.key(Key::Char(digit));
        assert!(shell.conversation.asking(), "{digit} answered");
    }
    assert!(second.requests().is_empty());

    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|_| second.requests().len() == 1);
    assert!(!shell.conversation.asking());
    assert_eq!(shell.composer.draft().text(), DRAFT);
}

/// A sub-agent that the one on the other Provider started sends nothing there once the yes ended,
/// by a logout or with the Session: its own next request comes after that.
#[test]
fn a_nested_sub_agent_sends_nothing_after_the_yes_ended() {
    type End = fn(&mut Shell<'_>);
    let ends: [(&str, End); 2] = [
        ("logout", |shell| {
            shell.enter("/logout openai");
        }),
        ("session", |shell| {
            shell.conversation.set_session_id("another-session");
        }),
    ];
    for (what, end) in ends {
        let nested = json!({"id": "toolu_nested", "name": "Agent", "input": {
            "description": "Look", "prompt": "NESTED", "subagent_type": "general-purpose",
            "run_in_background": false}});
        let more = json!({"id": "toolu_more", "name": "Nope", "input": {}});
        let mut second = Recording::new("openai", "OpenAI", &["far"], None).turns(vec![
            queued(&nested),
            text("The first waits."),
            Vec::new(),
            text("Sent after the end."),
            text("Sent after the end."),
        ]);
        let held = second.hold_prompt("NESTED");
        let mut boot = Boot::default();
        let (mut shell, _record, second) = providers_of(&mut boot, "Review", second);
        shell.enter("Start it.");
        shell.wait(|shell| shell.conversation.asking());
        shell.key(Key::Up);
        shell.key(Key::Enter);
        // The sub-agent's two requests and the nested one's, whose reply is held.
        shell.wait(|_| second.requests().len() == 3);
        shell.wait(|shell| !shell.conversation.busy());
        end(&mut shell);
        held.send(queued(&more)).unwrap();
        // Its next request comes at once, so that one that is not refused is seen here.
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until {
            shell.tick(Instant::now());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(second.requests().len(), 3, "{what}");
    }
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
