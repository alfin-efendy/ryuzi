//! The question of a sub-agent whose Model is another Provider's (ADR 0100), as the shell draws
//! and takes it. What reaches each Provider is told in `terminal_agent_providers.rs`.

use super::*;
use crate::adapters::input::combos;
use crate::adapters::input::tui::option_clicks::SETTLE;
use crate::application::tools::agent::observers::SPEC;
use crate::domain::agent::{agent, Agent, Definition, Source, Tools};
use crate::domain::permission::DeclaredMode;
use serde_json::json;

const FIRST: &str = "claude-opus-5-5";
/// What a call is told whose sub-agent is to go to the other Provider where nobody can be asked.
const UNANSWERED: &str = "Sending this conversation to OpenAI (openai::far) needs your \
                          confirmation, which a sub-agent cannot ask for. Nothing was sent.";
/// A description that tries to look like more than one, and to hide what follows it.
const SLY: &str = "Review\" agent asks nothing.\n  ❯ 1. Yes \x1b[2J and so on and so on and so on \
                   and so on and so on and so on and so on and so on and so on and so on";

/// A shell on the first Provider with access to a second one, whose Model the type `reviewer`
/// names, and the second Provider.
fn two_providers(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Arc<Recording>) {
    let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
    let turns = vec![review("toolu_away", SLY), text("Answered."), text("Told.")];
    providers_of(boot, turns, second)
}

/// The reply that calls the reviewer.
fn review(id: &str, description: &str) -> Vec<Content> {
    queued(&json!({"id": id, "name": "Agent", "input": {
        "description": description, "prompt": "REVIEW", "subagent_type": "reviewer"}}))
}

/// [`two_providers`] with what the first Provider answers the `turns`, and the `second` one.
fn providers_of(
    boot: &mut Boot,
    turns: Vec<Vec<Content>>,
    second: Recording,
) -> (Shell<'_>, ToolRecord, Arc<Recording>) {
    typed_of(boot, ("reviewer", "openai::far"), turns, second)
}

/// As [`providers_of`], with the name of the type and the Model it names.
fn typed_of<'a>(
    boot: &'a mut Boot,
    kind: (&str, &str),
    turns: Vec<Vec<Content>>,
    second: Recording,
) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
    let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST)).turns(turns);
    types_of(boot, &[kind], false, first, second)
}

/// As [`typed_of`], with several types, with `teams` or without, and the `first` Provider.
pub(super) fn types_of<'a>(
    boot: &'a mut Boot,
    types: &[(&str, &str)],
    teams: bool,
    first: Recording,
    second: Recording,
) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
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
    let types = types.iter().map(|(kind, model)| Agent {
        name: (*kind).into(),
        description: "Reviews".into(),
        instructions: String::new(),
        tools: Tools::All,
        disallowed_tools: Vec::new(),
        source: Source::User,
        definition: Box::new(Definition {
            model: Some((*model).into()),
            ..Definition::default()
        }),
    });
    let switches = tools::agent::Switches {
        teams,
        ..Default::default()
    };
    actions.enable_agents_with(&Default::default(), types.collect(), None, switches);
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

/// A shell whose question no frame has shown yet, and the Provider that it asks about.
pub(in super::super) fn undrawn(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>) {
    let (mut shell, _record, second) = two_providers(boot);
    shell.enter("Start it.");
    shell.take_until(|shell| shell.conversation.asking());
    (shell, second)
}

/// Waits for the question, and until it has stood for the moment after which it takes a key.
pub(super) fn asked(shell: &mut Shell<'_>) {
    shell.wait(|shell| shell.conversation.asking());
    thread::sleep(SETTLE + Duration::from_millis(50));
}

/// The question stands in the composer's place, also as what the Session asks its user, with the
/// words of the call on one row of their own that hides neither the Model nor the choices. Not
/// sending has the focus.
#[test]
fn the_question_holds_a_calls_words_on_one_row() {
    let mut boot = Boot::default();
    let (mut shell, _record, second) = two_providers(&mut boot);
    shell.enter("Start it.");
    asked(&mut shell);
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

/// The question fits a screen of 60 columns with long names, so that it takes an answer there, and
/// names the Model in full: a new sub-agent's, and that of one that goes on with its conversation.
#[test]
fn the_question_fits_narrow_screens_with_long_names() {
    const LONG: &str = "a-model-of-another-provider-whose-id-takes-more-cells-than-a-row-of-60";
    for (kind, id) in [
        ("reviewer", "far"),
        ("general-reviewer", "gpt-5.5"),
        ("pr-review-toolkit:silent-failure-hunter", "gpt-5.5"),
        ("feature-dev:code-reviewer", "gpt-5.5-codex-mini-high"),
        ("pr-review-toolkit:silent-failure-hunter", LONG),
    ] {
        let model = format!("openai::{id}");
        let shows = |shell: &Shell, words: &str| {
            for width in [60, 80, 100, 120] {
                let rows = shell.conversation.panel(width).unwrap();
                let told = format!("{kind} at {width}: {rows:#?}");
                assert!(
                    super::super::super::dialogs::history_fits(&rows, width, 23),
                    "{told}"
                );
                let blank = rows.iter().position(String::is_empty).unwrap();
                let joined: String = rows[2..blank].iter().map(|row| row.trim()).collect();
                assert!(joined.contains(kind) && joined.contains(&model), "{told}");
                let spaced = rows[2..blank].join(" ");
                let spaced: Vec<&str> = spaced.split_whitespace().collect();
                assert!(spaced.join(" ").contains(words), "{told}");
            }
        };
        let call = json!({"id": "toolu_away", "name": "Agent", "input": {
            "description": "Review it", "prompt": "REVIEW", "subagent_type": kind,
            "name": "rev"}});
        let find = json!({"id": "toolu_find", "name": "ToolSearch", "input": {
            "query": "select:SendMessage"}});
        let more = json!({"id": "toolu_send", "name": "SendMessage", "input": {
            "to": "rev", "message": "More."}});
        let turns = vec![
            queued(&call),
            text("Answered."),
            text("Told."),
            queued(&find),
            queued(&more),
            text("Sent none."),
        ];
        let second = Recording::new("openai", "OpenAI", &[id], None).replying(&["Found."]);
        let mut boot = Boot::default();
        let (mut shell, record, second) = typed_of(&mut boot, (kind, &model), turns, second);
        shell.enter("Start it.");
        asked(&mut shell);
        shows(&shell, "asks to run on");
        shell.key(Key::Up);
        shell.key(Key::Enter);
        shell.wait(|shell| record.provider.requests().len() == 3 && !shell.conversation.busy());
        assert_eq!(second.requests().len(), 1);

        // Which ends the yes.
        shell.conversation.set_session_id("another-session");
        shell.enter("Send it on.");
        asked(&mut shell);
        shows(&shell, "asks to go on with its conversation on");
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(second.requests().len(), 1);
    }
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
    let mut typed = Instant::now();
    for c in DRAFT.chars() {
        typed = Instant::now();
        shell.key(Key::Char(c));
        let next = Instant::now() + Duration::from_millis(80);
        while Instant::now() < next {
            shell.tick(Instant::now());
            assert!(!shell.conversation.asking(), "asked before {c:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }
    shell.wait(|shell| shell.conversation.asking());
    assert!(typed.elapsed() >= Duration::from_millis(1_500));
    asked(&mut shell);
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

/// No key read before the question has stood for a moment answers it, neither before it is drawn
/// nor right after: a Ctrl+C or an Esc, meant for what was there, is dropped as Enter is, and it
/// neither stops the Turn nor counts towards leaving the shell. The next Ctrl+C is the no.
#[test]
fn a_key_read_as_the_question_opens_is_dropped() {
    const EARLY: [Key; 4] = [Key::CtrlC, Key::CtrlC, Key::Esc, Key::Enter];
    let mut boot = Boot::default();
    let (mut shell, record, second) = two_providers(&mut boot);
    shell.enter("Start it.");
    shell.take_until(|shell| shell.conversation.asking());
    thread::sleep(SETTLE);
    for drawn in [false, true] {
        if drawn {
            shell.conversation.drawn_at(1, Instant::now());
        }
        for key in EARLY {
            let effects = shell.key(key);
            assert!(effects.is_empty(), "{key:?} drawn {drawn}");
            assert!(shell.conversation.asking(), "{key:?} drawn {drawn}");
        }
    }
    assert!(shell.conversation.busy());
    asked(&mut shell);
    shell.key(Key::CtrlC);
    assert!(!shell.conversation.asking());
    shell.wait(|shell| !shell.conversation.busy());
    // The Turn went on, and was told the no.
    let requests = record.provider.requests();
    let told = result(follow_up(&requests, "toolu_away"), "toolu_away");
    assert!(told.contains("The user chose not to send"), "{told}");
    assert!(second.requests().is_empty());
}

/// An arrow that came too early turned nothing: the focus is not where the person put it, and an
/// Enter in one go with that arrow sends nothing. One after a pause does.
#[test]
fn an_enter_in_one_go_with_a_dropped_arrow_sends_nothing() {
    let mut boot = Boot::default();
    let (mut shell, second) = undrawn(&mut boot);
    let shown = Instant::now();
    shell.conversation.drawn_at(1, shown);
    let mut press = |ms: u64, key: Key| {
        let at = shown + Duration::from_millis(ms);
        shell.input(Input::Key(key), at, WIDTH, HEIGHT);
        shell.conversation.asking()
    };
    for (ms, key) in [(299, Key::Up), (700, Key::Down), (900, Key::Enter)] {
        assert!(press(ms, key), "{key:?} answered");
    }
    assert!(!press(2500, Key::Enter));
    shell.wait(|_| second.requests().len() == 1);
}

/// The question counts its wait from the last key read anywhere: it does not open as the key that
/// closes a panel comes, so a second Esc, meant for that panel, is no answer.
#[test]
fn a_key_that_leaves_a_panel_holds_the_question_back() {
    let mut boot = Boot::default();
    let (mut shell, _record, _second) = two_providers(&mut boot);
    shell.enter("Start it.");
    shell.conversation.offer_fullscreen();
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        shell.tick(Instant::now());
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!shell.conversation.asking());
    let left = Instant::now();
    shell.key(Key::Esc);
    shell.wait(|shell| shell.conversation.asking());
    assert!(left.elapsed() >= Duration::from_millis(1_500));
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
        let mut turns = vec![review("toolu_away", "Review")];
        turns.extend(["Answered.", "Told.", "Told again.", "Told once more."].map(text));
        let (mut shell, _record, second) = providers_of(&mut boot, turns, second);
        shell.enter("Start it.");
        asked(&mut shell);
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

/// A message to a sub-agent whose Provider was logged out of meanwhile asks nothing, and says how
/// to log in again instead of that the user refused it.
#[test]
fn a_message_after_the_logout_says_how_to_log_in() {
    let call = json!({"id": "toolu_away", "name": "Agent", "input": {
        "description": "Review it", "prompt": "REVIEW", "subagent_type": "reviewer",
        "name": "rev"}});
    let find = json!({"id": "toolu_find", "name": "ToolSearch", "input": {
        "query": "select:SendMessage"}});
    let more = json!({"id": "toolu_send", "name": "SendMessage", "input": {
        "to": "rev", "message": "More."}});
    let turns = vec![
        queued(&call),
        text("Answered."),
        text("Told."),
        queued(&find),
        queued(&more),
        text("Sent none."),
    ];
    let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
    let mut boot = Boot::default();
    let (mut shell, record, second) = providers_of(&mut boot, turns, second);
    shell.enter("Start it.");
    asked(&mut shell);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|shell| record.provider.requests().len() == 3 && !shell.conversation.busy());
    shell.enter("/logout openai");
    shell.enter("Send it on.");
    shell.wait(|shell| {
        assert!(!shell.conversation.asking(), "asked");
        !shell.conversation.busy()
    });
    let requests = record.provider.requests();
    let told = result(follow_up(&requests, "toolu_send"), "toolu_send");
    assert!(told.contains("Run /login openai"), "{told}");
    assert!(!told.contains("the user did not"), "{told}");
    assert_eq!(second.requests().len(), 1);
}

/// What a teammate's sub-agent starts runs within the teammate's calls, and goes the way of the
/// sub-agent that started it all the same: to the other Provider with one that goes there from a
/// teammate on the conversation's, and back with one whose type names the conversation's from a
/// teammate that went there.
#[test]
fn what_a_teammates_sub_agent_starts_goes_its_way() {
    const TASK: &str = "<teammate-message teammate_id=\"team-lead\" summary=\"Mate\">\nREADY\n\
                        </teammate-message>";
    let types = [
        ("away-reviewer", "openai::far"),
        ("back-reviewer", "anthropic::claude-opus-5-5"),
    ];
    let call = |id: &str, prompt: &str, kind: &str| {
        json!({"id": id, "name": "Agent", "input": {
            "description": "Mate", "prompt": prompt, "subagent_type": kind}})
    };
    for (mates, reviewers, goes) in [
        ("general-purpose", "away-reviewer", "openai"),
        ("away-reviewer", "back-reviewer", "anthropic"),
    ] {
        let mut mate = call("toolu_mate", "READY", mates);
        mate["input"]["name"] = json!("mate");
        let mut turns = vec![queued(&mate), Vec::new()];
        turns.extend(vec![text("DONE"); 20]);
        let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
        let mut second = Recording::new("openai", "OpenAI", &["far"], None);
        let (mates, reviewer) = match goes {
            "openai" => (first.hold_prompt(TASK), second.hold_prompt("REVIEW")),
            _ => (second.hold_prompt(TASK), first.hold_prompt("REVIEW")),
        };
        let mut boot = Boot::default();
        let (first, second) = (
            first.turns(turns.clone()),
            second.turns(turns[1..].to_vec()),
        );
        let (mut shell, record, second) = types_of(&mut boot, &types, true, first, second);
        mates
            .send(queued(&call("toolu_review", "REVIEW", reviewers)))
            .unwrap();
        reviewer
            .send(queued(&call("toolu_nested", "NESTED", "general-purpose")))
            .unwrap();
        let got = |provider: &Arc<Recording>, prompt: &str| {
            (provider.requests().iter()).any(|request| {
                matches!(request.messages.last(), Some(Message::User(text)) if text == prompt)
            })
        };
        shell.enter("Go.");
        asked(&mut shell);
        shell.key(Key::Up);
        shell.key(Key::Enter);
        for prompt in ["REVIEW", "NESTED"] {
            shell.wait(|_| got(&record.provider, prompt) || got(&second, prompt));
            assert_eq!(got(&second, prompt), goes == "openai", "{prompt}");
        }
    }
}

/// A message that starts a teammate again whose yes ended meanwhile asks for another before its
/// conversation goes back to that Provider. After a no it stays as it was left, for a later yes.
#[test]
fn a_teammate_goes_on_elsewhere_with_another_yes() {
    let mate = json!({"id": "toolu_mate", "name": "Agent", "input": {
        "description": "Mate", "prompt": "READY", "subagent_type": "reviewer", "name": "mate"}});
    let stop = json!({"id": "toolu_stop", "name": "TaskStop", "input": {"task_id": "mate"}});
    let find = json!({"id": "toolu_find", "name": "ToolSearch", "input": {
        "query": "select:SendMessage"}});
    let send = |id: &str| {
        let message = json!({"id": id, "name": "SendMessage", "input": {
            "to": "mate", "summary": "more", "message": "MORE"}});
        [queued(&find), queued(&message)].concat()
    };
    let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
    for (prompt, reply) in [
        ("Go.", queued(&mate)),
        ("Stop it.", queued(&stop)),
        ("Send one.", send("toolu_one")),
        ("Send two.", send("toolu_two")),
    ] {
        first.hold_prompt(prompt).send(reply).unwrap();
    }
    let first = first.turns(vec![text("DONE"); 20]);
    let second = Recording::new("openai", "OpenAI", &["far"], None);
    let second = second.turns(vec![text("DONE"); 4]);
    let mut boot = Boot::default();
    let types = [("reviewer", "openai::far")];
    let (mut shell, record, second) = types_of(&mut boot, &types, true, first, second);
    let yes = |shell: &mut Shell<'_>| {
        asked(shell);
        shell.key(Key::Up);
        shell.key(Key::Enter);
    };
    shell.enter("Go.");
    yes(&mut shell);
    shell.wait(|s| second.requests().len() == 1 && s.conversation.can_resume());
    shell.enter("Stop it.");
    shell.wait(|s| !s.conversation.busy() && !s.conversation.agents_running());
    // Which ends the yes.
    shell.conversation.set_session_id("another-session");
    shell.enter("Send one.");
    asked(&mut shell);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    let told = format!("{:?}", record.provider.requests().last().unwrap().messages);
    assert!(
        told.contains("the user did not let it go on there"),
        "{told}"
    );
    assert_eq!(second.requests().len(), 1);
    shell.enter("Send two.");
    yes(&mut shell);
    shell.wait(|_| second.requests().len() == 2);
    let sent = format!("{:?}", second.requests()[1].messages);
    assert!(sent.contains("READY") && sent.contains("MORE"), "{sent}");
}

/// One Ctrl+C on the question is a no. The Turn goes on, and what it calls next under that no is
/// refused at once, in the same words, until the person's next prompt.
#[test]
fn ctrl_c_is_a_no_that_holds_until_the_next_prompt() {
    let mut boot = Boot::default();
    let second = Recording::new("openai", "OpenAI", &["far"], None);
    let turns = vec![
        review("toolu_one", "Review"),
        review("toolu_two", "Review again"),
        text("Answered."),
        review("toolu_three", "Review once more"),
        text("Answered again."),
    ];
    let (mut shell, record, second) = providers_of(&mut boot, turns, second);
    shell.enter("Start it.");
    asked(&mut shell);
    shell.key(Key::CtrlC);
    assert!(!shell.conversation.asking() && shell.conversation.busy());
    shell.wait(|shell| {
        assert!(!shell.conversation.asking(), "asked again");
        !shell.conversation.busy()
    });
    let requests = record.provider.requests();
    let told = |id: &str| result(follow_up(&requests, id), id);
    assert!(told("toolu_one").contains("The user chose not to send"));
    assert_eq!(told("toolu_one"), told("toolu_two"));

    shell.enter("And now?");
    asked(&mut shell);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(second.requests().is_empty());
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
         sub-agent cannot ask for. Nothing was sent."
    );
    assert!(second.requests().is_empty());
}

/// A message of one sub-agent that resumes another sends each conversation back to the Provider it
/// ran on, whichever the sender is on (ADR 0100): one on the conversation's Provider goes on there
/// when the sender runs on the other, and one on the other goes on there.
#[test]
fn a_sub_agents_message_resumes_another_on_the_provider_it_ran_on() {
    for (away, home) in [("sender", "worker"), ("worker", "sender")] {
        let start = |name: &str, prompt: &str| {
            let kind = if name == away {
                "reviewer"
            } else {
                "general-purpose"
            };
            queued(
                &json!({"id": format!("toolu_{name}"), "name": "Agent", "input": {
                "description": name, "prompt": prompt, "name": name, "subagent_type": kind}}),
            )
        };
        let find = json!({"id": "toolu_find", "name": "ToolSearch", "input": {
            "query": "select:SendMessage"}});
        let more = json!({"id": "toolu_send", "name": "SendMessage", "input": {
            "to": "worker", "message": "GO_ON"}});
        // The worker's two runs and the sender's rounds, by who runs where.
        let sender = [queued(&find), queued(&more), text("Sent."), text("Heard.")];
        let worker = [text("Worked."), text("Worked more.")];
        let main = [
            start("worker", "WORK"),
            text("Started."),
            text("Told."),
            start("sender", "SEND"),
            text("Started too."),
        ];
        let after = std::iter::repeat_with(|| text("Told again.")).take(4);
        let (first, second): (Vec<_>, Vec<_>) = match home {
            // The first Provider answers in the order it is asked.
            "worker" => (
                [&main[..1], &worker[..1], &main[1..], &worker[1..]].concat(),
                sender.to_vec(),
            ),
            _ => ([&main[..], &sender[..]].concat(), worker.to_vec()),
        };
        let second = Recording::new("openai", "OpenAI", &["far"], None).turns(second);
        let mut boot = Boot::default();
        let turns = first.into_iter().chain(after).collect();
        let (mut shell, record, second) = providers_of(&mut boot, turns, second);
        let runs = |provider: &Recording, prompt: &str| {
            let requests = provider.requests();
            let of = |request: &&Request| {
                let first = format!("{:?}", request.messages.first());
                first.contains(&format!("\"{prompt}"))
            };
            requests.iter().filter(of).count()
        };
        shell.enter("Start the worker.");
        if away == "worker" {
            asked(&mut shell);
            shell.key(Key::Up);
            shell.key(Key::Enter);
        }
        shell.wait(|s| !s.conversation.busy() && !s.conversation.agents_running());
        shell.enter("Start the sender.");
        if away == "sender" {
            asked(&mut shell);
            shell.key(Key::Up);
            shell.key(Key::Enter);
        }
        shell.wait(|s| {
            let ran = runs(&record.provider, "WORK") + runs(&second, "WORK");
            ran == 2 && !s.conversation.busy() && !s.conversation.agents_running()
        });
        let (on_first, on_second) = match away {
            "worker" => (0, 2),
            _ => (2, 0),
        };
        assert_eq!(runs(&record.provider, "WORK"), on_first, "{away} is away");
        assert_eq!(runs(&second, "WORK"), on_second, "{away} is away");
    }
}

/// The first Turn of a background Session can be one it took over unanswered: its sub-agents'
/// Models are resolved as in any other Turn, and one of another Provider is refused.
#[test]
fn a_turn_taken_over_unanswered_refuses_another_provider() {
    let mut boot = Boot::default();
    let (mut shell, record, second) = two_providers(&mut boot);
    shell.conversation.hosted = true;
    let pending = (Message::User("Start it.".into()), Vec::new());
    let now = Instant::now();
    (shell.conversation).answer_unanswered(pending, now, &mut shell.transcript);
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    let told = result(follow_up(&requests, "toolu_away"), "toolu_away");
    assert!(told.contains("which a sub-agent cannot ask for"), "{told}");
    assert!(second.requests().is_empty());
}

/// So are those of a Turn that a due job starts, which can be the first one of its Session too.
#[test]
fn a_turn_of_a_due_job_refuses_another_provider() {
    let mut boot = Boot::default();
    let (mut shell, record, second) = two_providers(&mut boot);
    shell.conversation.hosted = true;
    scheduled::plant(&record, scheduled::job("Start it.", 0.0));
    shell.wait(|shell| !record.provider.requests().is_empty() && !shell.conversation.busy());
    let requests = record.provider.requests();
    let told = result(follow_up(&requests, "toolu_away"), "toolu_away");
    assert!(told.contains("which a sub-agent cannot ask for"), "{told}");
    assert!(second.requests().is_empty());
}

/// The type `name` whose definition is `definition`.
pub(super) fn defined(name: &str, definition: Definition) -> Agent {
    let mut agent = agent(name, "Works");
    agent.definition = Box::new(definition);
    agent
}

/// The second Provider's Model.
fn far() -> Definition {
    Definition {
        model: Some("openai::far".into()),
        ..Definition::default()
    }
}

/// The permission mode in which nobody is asked.
fn silent() -> Definition {
    Definition {
        permission_mode: DeclaredMode::parse("dontAsk"),
        ..Definition::default()
    }
}

/// A shell on the first Provider, which answers `first`, with the types `agents` and access to
/// the second one, which answers `second`.
pub(super) fn shell_of<'a>(
    boot: &'a mut Boot,
    agents: Vec<Agent>,
    switches: Switches,
    first: Recording,
    second: Recording,
) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
    let second = second.shared();
    let setup = Setup {
        agents,
        switches,
        others: vec![second.clone()],
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, first, setup);
    shell.login_recording("openai");
    shell.transcript.clear();
    (shell, record, second)
}

/// The reply that launches `name`, of the type `kind`, with the prompt `prompt`.
pub(super) fn launching(id: &str, kind: &str, name: &str, prompt: &str) -> Vec<Content> {
    queued(&json!({"id": id, "name": "Agent", "input": {
        "description": name, "prompt": prompt, "subagent_type": kind, "name": name}}))
}

/// The replies with which a sub-agent sends `message` to `to`, and what it says then.
fn sending(to: &str, message: &str) -> [Vec<Content>; 3] {
    let find = json!({"id": "toolu_find", "name": "ToolSearch", "input": {
        "query": "select:SendMessage"}});
    let send = json!({"id": "toolu_send", "name": "SendMessage", "input": {
        "to": to, "message": message}});
    [queued(&find), queued(&send), text("Sent it.")]
}

/// Whether a request of `provider` carries the result of the call `id`.
pub(super) fn answers(provider: &Recording, id: &str) -> bool {
    let carries = |request: &Request| {
        matches!(request.messages.last(), Some(Message::UserBlocks(blocks))
            if matches!(blocks.first(), Some(Content::ToolResult(result))
                if result.tool_use_id == id))
    };
    provider.requests().iter().any(carries)
}

/// Waits until what `came` tells of has come and neither a Turn nor a sub-agent runs, answering
/// the question with a yes when it stands and `asks`, and failing when it stands otherwise.
fn at_rest(shell: &mut Shell<'_>, asks: bool, came: impl Fn() -> bool) {
    if asks {
        asked(shell);
        shell.key(Key::Up);
        shell.key(Key::Enter);
    }
    shell.wait(|shell| {
        assert!(!shell.conversation.asking(), "asked: {:#?}", shell.screen());
        came() && !shell.conversation.busy() && !shell.conversation.agents_running()
    });
}

/// Once the yes ended, a sub-agent's message to one that ran on the other Provider asks again
/// before anything goes there, and asks nobody where the sender is one that asks nobody by its
/// definition (f12-background-and-delegated-work/76): the message is refused then.
#[test]
fn a_sub_agents_message_there_after_the_yes_ended_needs_another() {
    for (kind, asks) in [("general-purpose", true), ("silent", false)] {
        let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
        let held = ["SENDER", "toolu_find", "toolu_send"].map(|asked| first.hold_prompt(asked));
        for (held, reply) in held.iter().zip(sending("ended", "GO_ON")) {
            held.send(reply).unwrap();
        }
        let mut turns = vec![
            launching("toolu_ended", "reviewer", "ended", "ENDED"),
            text("NOTED"),
            text("NOTED"),
            launching("toolu_sender", kind, "sender", "SENDER"),
        ];
        turns.extend(vec![text("NOTED"); 6]);
        turns.extend(vec![Vec::new(); 3]);
        let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
        let mut boot = Boot::default();
        let (mut shell, record, second) = shell_of(
            &mut boot,
            vec![defined("reviewer", far()), defined("silent", silent())],
            Switches::default(),
            first.turns(turns),
            second,
        );
        shell.enter("Start the first.");
        at_rest(&mut shell, true, || second.requests().len() == 1);
        // Which ends the yes.
        shell.conversation.set_session_id("another-session");
        shell.enter("Start the second.");
        if asks {
            asked(&mut shell);
            let rows = shell.conversation.panel(120).unwrap().join(" ");
            assert!(
                rows.contains("asks to go on with its conversation on"),
                "{rows}"
            );
            shell.key(Key::Esc);
        }
        at_rest(&mut shell, false, || {
            answers(&record.provider, "toolu_send")
        });
        let told = result(
            follow_up(&record.provider.requests(), "toolu_send"),
            "toolu_send",
        );
        assert!(
            told.contains("the user did not let it go on there"),
            "{kind}: {told}"
        );
        assert_eq!(second.requests().len(), 1, "{kind}");
    }
}

/// A Combo that the person chose once a rewind had emptied the conversation is no choice for what
/// ran before. A sub-agent from then that a message resumes goes on where it ran, which is asked
/// about, and on no target (ADR 0100).
#[test]
fn a_combo_takes_along_no_sub_agent_from_before_it() {
    let scratch = Scratch::new("combo-chosen-later");
    let file = scratch.0.join("settings.json");
    let targets = json!([{"provider": "opencode-free", "model": "far"}]);
    let settings = json!({"combos": {"later": {"strategy": "priority", "targets": targets}}});
    std::fs::write(&file, settings.to_string()).unwrap();
    combos::TEST_FILE.with(|path| path.set(file).unwrap());
    let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
    let ends = first.hold_prompt("EARLIER");
    let mut turns = vec![launching("toolu_ran", "general-purpose", "ran", "EARLIER")];
    turns.extend(vec![text("NOTED"); 3]);
    let second = Recording::new("opencode-free", "OpenCode Free", &["far"], None);
    let mut replies = sending("ran", "GO_ON").to_vec();
    replies.extend(vec![text("NOTED"); 2]);
    let second = second.turns(replies).shared();
    let setup = Setup {
        others: vec![second.clone()],
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, first.turns(turns), setup);
    shell.prompt("Start it.");
    ends.send(text("FOUND")).unwrap();
    at_rest(&mut shell, false, || record.provider.requests().len() == 4);

    shell.enter("/rewind");
    for key in [Key::Home, Key::Enter, Key::Enter, Key::CtrlU] {
        shell.key(key);
    }
    shell.enter("/model combo::later");
    shell.enter("Send it on.");
    let ran = |provider: &Recording| {
        let requests = provider.requests();
        let its = |request: &&Request| request.messages.first() == Some(&user("EARLIER"));
        requests.iter().filter(its).count()
    };
    shell.wait(|shell| shell.conversation.asking() || ran(&second) > 0);
    assert_eq!((ran(&record.provider), ran(&second)), (1, 0));
    at_rest(&mut shell, true, || ran(&record.provider) == 2);
    assert_eq!(ran(&second), 0);
}

/// A sub-agent that asks nobody by its definition starts none on another Provider, though a person
/// sits at the shell, also where it plans with the Session and so keeps that mode
/// (f12-background-and-delegated-work/76; ADR 0100).
#[test]
fn a_sub_agent_that_asks_nobody_starts_none_elsewhere() {
    for session in [Mode::Default, Mode::Plan] {
        let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
        let held = first.hold_prompt("SILENT");
        held.send(review("toolu_away", "Review")).unwrap();
        let mut turns = vec![launching("toolu_silent", "silent", "silent", "SILENT")];
        turns.extend(vec![text("NOTED"); 6]);
        turns.push(Vec::new());
        let second = Recording::new("openai", "OpenAI", &["far"], None);
        let mut boot = Boot::default();
        let (mut shell, record, second) = shell_of(
            &mut boot,
            vec![defined("reviewer", far()), defined("silent", silent())],
            Switches::default(),
            first.turns(turns),
            second,
        );
        while shell.conversation.mode() != session {
            shell.key(Key::BackTab);
        }
        shell.enter("Start it.");
        at_rest(&mut shell, false, || {
            answers(&record.provider, "toolu_away")
        });
        let told = result(
            follow_up(&record.provider.requests(), "toolu_away"),
            "toolu_away",
        );
        assert_eq!(told, UNANSWERED, "{session:?}");
        assert!(second.requests().is_empty(), "{session:?}");
    }
}

/// The person's yes lets a sub-agent go to its Provider and loosens nothing else: its calls are
/// judged there in the mode its definition names, else in the Session's (ADR 0100).
#[test]
fn a_yes_loosens_no_permission_mode() {
    let command = json!({"id": "toolu_bash", "name": "Bash", "input": {
        "command": "echo hi > made.txt", "description": "Make it"}});
    for mode in [None, silent().permission_mode] {
        let asks = mode.is_none();
        let reviewer = Definition {
            permission_mode: mode,
            ..far()
        };
        let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
        let mut turns = vec![launching("toolu_away", "reviewer", "away", "AWAY")];
        turns.extend(vec![text("NOTED"); 6]);
        let second = Recording::new("openai", "OpenAI", &["far"], None);
        let second = second.turns(vec![queued(&command), text("Found.")]);
        let mut boot = Boot::default();
        let (mut shell, record, second) = shell_of(
            &mut boot,
            vec![defined("reviewer", reviewer)],
            Switches::default(),
            first.turns(turns),
            second,
        );
        shell.enter("Start it.");
        asked(&mut shell);
        shell.key(Key::Up);
        shell.key(Key::Enter);
        if asks {
            shell.wait(|shell| shell.conversation.asking());
            let screen = shell.screen().join("\n");
            assert!(screen.contains("echo hi > made.txt"), "{screen}");
            assert!(screen.contains("from the reviewer agent"), "{screen}");
            shell.key(Key::Esc);
        }
        at_rest(&mut shell, false, || asks || answers(&second, "toolu_bash"));
        if !asks {
            let told = result(follow_up(&second.requests(), "toolu_bash"), "toolu_bash");
            assert!(told.contains("running in don't ask mode"), "{told}");
        }
        assert!(record.ran.lock().unwrap().is_empty(), "asks {asks}");
    }
}

/// A sub-agent its call waits for goes to the other Provider after the yes as a background one
/// does, and nothing before it: the call is answered with its report (ADR 0100).
#[test]
fn a_sub_agent_its_call_waits_for_goes_elsewhere_after_the_yes() {
    let call = json!({"id": "toolu_away", "name": "Agent", "input": {
        "description": "Review it", "prompt": "AWAY", "subagent_type": "reviewer",
        "run_in_background": false}});
    let first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
    let first = first.turns(vec![queued(&call), text("Answered.")]);
    let second = Recording::new("openai", "OpenAI", &["far"], None).replying(&["Found."]);
    let switches = Switches {
        fork: Fork::Off,
        ..Switches::default()
    };
    let mut boot = Boot::default();
    let agents = vec![defined("reviewer", far())];
    let (mut shell, record, second) = shell_of(&mut boot, agents, switches, first, second);
    shell.enter("Start it.");
    asked(&mut shell);
    assert!(second.requests().is_empty());
    at_rest(&mut shell, true, || answers(&record.provider, "toolu_away"));
    let told = result(
        follow_up(&record.provider.requests(), "toolu_away"),
        "toolu_away",
    );
    assert!(told.contains("Found."), "{told}");
    let sent = second.requests();
    assert_eq!((sent.len(), sent[0].model.as_str()), (1, "far"));
}

/// The observer of what a sub-agent on another Provider starts stays on the conversation's, which
/// all that an observer is sent goes to, although its own type names the other one (ADR 0100).
#[test]
fn an_observer_of_what_a_sub_agent_elsewhere_starts_stays_with_the_conversation() {
    let mut first = Recording::new("anthropic", "Anthropic", &[FIRST], Some(FIRST));
    let observer = first.hold_tool(SPEC.name);
    let mut turns = vec![launching("toolu_away", "reviewer", "away", "AWAY")];
    turns.extend(vec![text("NOTED"); 6]);
    let mut second = Recording::new("openai", "OpenAI", &["far"], None);
    let starts = second.hold_prompt("AWAY");
    let watched = second.hold_prompt("INNER");
    let inner = launching("toolu_inner", "inner", "inner", "INNER");
    starts.send(inner).unwrap();
    watched.send(text("Found.")).unwrap();
    let mut answers = vec![Vec::new(); 2];
    answers.extend(vec![text("Noted there."); 4]);
    let observed = Definition {
        observer: Some("watcher".into()),
        ..Definition::default()
    };
    let agents = vec![
        defined("inner", observed),
        defined("reviewer", far()),
        defined("watcher", far()),
    ];
    let switches = Switches {
        observers: true,
        ..Switches::default()
    };
    let mut boot = Boot::default();
    let (first, second) = (first.turns(turns), second.turns(answers));
    let (mut shell, record, second) = shell_of(&mut boot, agents, switches, first, second);
    shell.enter("Start it.");
    asked(&mut shell);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    let watches = |request: &Request| request.tools.iter().any(|tool| tool.name == SPEC.name);
    shell.wait(|_| record.provider.requests().iter().any(watches));
    observer.send(Ok(text("Nothing to say."))).unwrap();
    at_rest(&mut shell, false, || true);
    let mut watching = record.provider.requests();
    watching.retain(watches);
    assert_eq!(watching.len(), 1);
    assert_eq!(watching[0].model, FIRST);
    assert!(format!("{:?}", watching[0].messages).contains("Found."));
    assert!(!second.requests().iter().any(watches));
}
