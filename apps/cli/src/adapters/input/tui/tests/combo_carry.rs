//! A Combo that continues Turns, in the shell: both notice lines are masked with every key the
//! Session knows, a change-over that failed leaves the recipient with the target that answered,
//! and a Turn's first request goes to any of the Combo's targets without a question, with the
//! change-over's line, in a resumed Session only once the Combo recorded its recipient.
use super::*;

use crate::application::combo::parse_combos;

/// The targets' API keys, which an error body echoes.
const FIRST_KEY: &str = "sk-proj-first-secret-0123456789";
const SECOND_KEY: &str = "sk-ant-api03-secret-1234567890";
const NOTES: &str = r"D:\p\ws\notes.txt";

/// A shell over combo::team, `openai:a:one` then `anthropic:b:two` in priority order with
/// `continueTurn`, each target with its API key; a Read in the workspace runs without a question.
fn combo_shell(boot: &mut Boot, first: Arc<Recording>, second: Arc<Recording>) -> Shell<'_> {
    team_shell(boot, first, second, true)
}

/// [`combo_shell`], with `continueTurn` only when `carry`.
fn team_shell(
    boot: &mut Boot,
    first: Arc<Recording>,
    second: Arc<Recording>,
    carry: bool,
) -> Shell<'_> {
    shell_over(boot, chat(&[first, second]), carry)
}

/// [`team_shell`] over `chat`, whose Providers are the two targets.
fn shell_over(boot: &mut Boot, mut chat: Chat, carry: bool) -> Shell<'_> {
    let settings = serde_json::json!({"combos":{"team":{
    "strategy":"priority","continueTurn":carry,"targets":[
        {"provider":"openai","account":"a","model":"one"},
        {"provider":"anthropic","account":"b","model":"two"}
    ]}}});
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    let keys = [(FIRST_KEY, "a"), (SECOND_KEY, "b")]
        .into_iter()
        .map(|(secret, account)| {
            let mut key = Credential::api_key(secret);
            key.account_id = Some(account.into());
            // A saved key's revision, under which a limit is remembered.
            key.revision = Some("1".into());
            key
        })
        .collect();
    chat.select_combo(combo, keys).unwrap();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Arc::default(),
        held: None,
        files: Arc::new(Mutex::new(vec![(NOTES.into(), b"notes".to_vec())])),
        ended: Arc::default(),
    });
    let actions = Actions::new(allow_bash(), read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let conversation = talk(chat)
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    shell(boot, conversation)
}

fn openai_one() -> Recording {
    Recording::new("openai", "OpenAI", &["one"], Some("one"))
}

fn anthropic_two() -> Recording {
    Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
}

/// `provider` answering its first requests with `turns`, then failing once with `failure`, then
/// answering.
fn failing(provider: Recording, turns: Vec<Vec<Content>>, failure: TurnError) -> Arc<Recording> {
    let (provider, gate) = provider.turns(turns).scripted(vec![], Some(failure));
    drop(gate);
    provider.shared()
}

/// An error status before any content: an account refusal when `refused`.
fn status(status: u16, refused: bool, message: &str, retry_after: Option<&str>) -> TurnError {
    TurnError::Answered(Box::new(Answer {
        status,
        account_refused: refused,
        message: message.into(),
        retry_after: retry_after.map(str::to_owned),
        ..Answer::default()
    }))
}

fn asks_for_anthropic(shell: &Shell) -> bool {
    shell
        .screen()
        .iter()
        .any(|row| row.contains("Send conversation history to anthropic"))
}

/// The prompt text of each title request `provider` took.
fn title_prompts(provider: &Recording) -> Vec<String> {
    let requests = provider.requests();
    requests
        .iter()
        .filter_map(|request| match &request.messages[..] {
            [Message::User(prompt)] => prompt.split_once("User prompt:\n"),
            _ => None,
        })
        .map(|(_, text)| text.to_owned())
        .collect()
}

/// Opens a new Session, the only kind that asks for a title.
fn open_new(shell: &mut Shell, scratch: &Scratch) {
    shell.transcript = shell
        .conversation
        .open_launch(cleared_journal(scratch), &Reopened::default());
}

#[test]
fn a_combo_session_asks_for_its_title_while_the_turn_still_runs() {
    let scratch = Scratch::new("combo-title-running");
    let mut boot = Boot::default();
    // The first reply calls Write, whose permission question keeps the Turn running.
    let write = write_call("w", r"D:\p\ws\new.txt", "new");
    let first = openai_one().turns(vec![vec![write]]).shared();
    let second = anthropic_two().shared();
    let mut shell = combo_shell(&mut boot, first.clone(), second.clone());
    open_new(&mut shell, &scratch);
    shell.enter("Alpha topic.");
    shell.wait(|_| first.requests().len() >= 2);
    assert!(shell.conversation.turn_running());
    assert_eq!(title_prompts(&first), ["Alpha topic."]);
    assert!(second.requests().is_empty());
}

/// The first target refuses a prompt before any request, so the prompt leaves the Session, and
/// the second target answers the next one.
#[test]
fn a_combo_session_sends_a_dropped_prompts_text_to_no_target_for_a_title() {
    let scratch = Scratch::new("combo-title-dropped");
    let mut boot = Boot::default();
    let mut first = openai_one();
    let missing = TurnError::Invalid("Missing configuration.".into());
    first.fail_prompt("Refused topic.", missing);
    first.fail_prompt("hi", status(500, false, "Busy.", None));
    let first = first.shared();
    let second = anthropic_two().shared();
    // The second target is Anthropic, which is asked for a title with a helper Model only.
    let chat = chat(&[first.clone(), second.clone()]);
    let chat = chat.with_anthropic_fetch_model(Some("haiku".into()));
    let mut shell = shell_over(&mut boot, chat, true);
    open_new(&mut shell, &scratch);
    shell.prompt("Refused topic.");
    shell.prompt("hi");
    shell.wait(|shell| shell.conversation.deadline(Instant::now()).is_none());
    assert_eq!(title_prompts(&first), Vec::<String>::new());
    assert_eq!(title_prompts(&second), Vec::<String>::new());
    assert_eq!((first.requests().len(), second.requests().len()), (2, 1));
}

/// The hooks see the prompt before it is sent, and the title request waits for them.
#[test]
fn a_combo_session_whose_hooks_judge_prompts_asks_for_its_title() {
    use crate::adapters::output::hooks::Commands;
    let scratch = Scratch::new("combo-title-hooks");
    let mut boot = Boot::default();
    let first = openai_one().shared();
    let mut shell = combo_shell(&mut boot, first.clone(), anthropic_two().shared());
    let settings = serde_json::json!({"hooks":{"UserPromptSubmit":[{"hooks":[
        {"type":"command","command":"cat >/dev/null"}
    ]}]}});
    shell.conversation.hooks = Some(ToolHooks::new(
        Commands::shell_from_settings(&settings),
        scratch.0.clone(),
        scratch.0.clone(),
        "combo-title",
    ));
    open_new(&mut shell, &scratch);
    shell.prompt("Alpha topic.");
    shell.wait(|_| first.requests().len() >= 2);
    assert_eq!(title_prompts(&first), ["Alpha topic."]);
}

#[test]
fn both_notice_lines_mask_the_keys_of_api_key_targets() {
    let echo = format!("Rejected {FIRST_KEY}\nand {SECOND_KEY}.");
    let shown = "Rejected <token> and <token>.";
    for continuing in [false, true] {
        let mut boot = Boot::default();
        // A refusal of the Turn's first request, or a limit on its tool follow-up.
        let first = if continuing {
            failing(
                openai_one(),
                vec![vec![read_call("r", NOTES)]],
                status(429, false, &echo, Some("300")),
            )
        } else {
            failing(openai_one(), vec![], status(401, true, &echo, None))
        };
        let second = anthropic_two().replying(&["Done."]).shared();
        let mut shell = combo_shell(&mut boot, first, second.clone());
        shell.prompt("hello");
        let line = if continuing {
            format!("Continuing on Anthropic account b: {shown}")
        } else {
            format!("OpenAI account a refused: {shown}")
        };
        assert!(has_notice(&shell, &line), "{:#?}", shell.transcript);
        assert_eq!(second.keys(), [SECOND_KEY]);
        let screen = shell.screen().join("\n");
        assert!(screen.contains(&line), "{screen}");
        assert!(!screen.contains(FIRST_KEY) && !screen.contains(SECOND_KEY));
    }
}

#[test]
fn after_a_failed_change_over_the_other_target_gets_the_history_at_the_next_turn_with_its_line() {
    let failures = || {
        [
            TurnError::Unreachable(Connection::Refused),
            TurnError::Invalid("Missing configuration.".into()),
            status(500, false, "Second failed.", None),
        ]
    };
    // The limited first target is skipped: /compact goes to the first, which answered; the next
    // Turn starts at the second, which the setting consents to: no question, the change-over's
    // line (owner decision 2026-12-17).
    for failure in failures() {
        let mut boot = Boot::default();
        let first = failing(
            openai_one(),
            vec![vec![read_call("r", NOTES)]],
            status(429, false, "No quota.", Some("300")),
        );
        let second = failing(anthropic_two(), vec![], failure);
        let mut shell = combo_shell(&mut boot, first.clone(), second.clone());
        shell.prompt("hello");
        assert!(has_notice(
            &shell,
            "Continuing on Anthropic account b: No quota."
        ));
        assert_eq!(second.requests().len(), 1);
        shell.prompt("/compact");
        assert_eq!(first.requests().len(), 3);
        assert_eq!(second.requests().len(), 1);
        shell.prompt("next");
        assert!(!asks_for_anthropic(&shell));
        assert!(has_notice(
            &shell,
            "Continuing on Anthropic account b: First in the Combo's order for this Turn."
        ));
        let screen = shell.screen().join("\n");
        assert!(
            screen.contains("Continuing on Anthropic account b: First in the Combo's order"),
            "{screen}"
        );
        assert_eq!(first.requests().len(), 3);
        assert_eq!(second.requests().len(), 2);
    }
    // A 500 saves no limit: the next Turn goes back to the first target without a question.
    for failure in failures() {
        let mut boot = Boot::default();
        let first = failing(
            openai_one(),
            vec![vec![read_call("r", NOTES)]],
            status(500, false, "Server error.", None),
        );
        let second = failing(anthropic_two(), vec![], failure);
        let mut shell = combo_shell(&mut boot, first.clone(), second.clone());
        shell.prompt("hello");
        shell.prompt("next");
        assert!(!asks_for_anthropic(&shell));
        assert_eq!(first.requests().len(), 3);
        assert_eq!(second.requests().len(), 1);
    }
}

#[test]
fn a_resumed_session_asks_until_the_combo_recorded_its_recipient() {
    let scratch = Scratch::new("combo-carry-resume");
    let mut boot = Boot::default();
    // The first target answers the earlier Session and the accepted Turn, then is limited.
    let first = failing(
        openai_one(),
        vec![
            vec![Content::Text("One.".into())],
            vec![Content::Text("Two.".into())],
        ],
        status(429, false, "No quota.", Some("300")),
    );
    let second = anthropic_two().replying(&["Done."]).shared();
    let mut shell = combo_shell(&mut boot, first.clone(), second.clone());
    shell.prompt("Original.");
    assert_eq!(first.requests().len(), 1);
    shell
        .conversation
        .resume_session(Policy::default(), read_places(), Default::default());
    let saved = Reopened {
        history: vec![user("Chosen.")],
        ..Default::default()
    };
    shell
        .conversation
        .open_journal(cleared_journal(&scratch), &saved);
    // The resumed Session has no recipient the Combo recorded: the question, as without the
    // setting.
    shell.enter("Follow up.");
    shell.wait(|shell| {
        shell
            .screen()
            .iter()
            .any(|row| row.contains("Send conversation history to openai"))
    });
    assert_eq!(first.requests().len(), 1);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(first.requests().len(), 2);
    assert_eq!(first.requests()[1].messages[0], user("Chosen."));
    // The first target answered, so the next Turn moves on from its limit to the second
    // target without a question and with the change-over's line.
    shell.prompt("Next.");
    assert!(!asks_for_anthropic(&shell));
    assert!(
        has_notice(&shell, "Continuing on Anthropic account b: No quota."),
        "{:#?}",
        shell.transcript
    );
    assert_eq!(first.requests().len(), 3);
    assert_eq!(second.requests().len(), 1);
}

#[test]
fn a_turns_first_request_goes_to_another_target_without_a_question_only_with_the_setting() {
    let line = "Continuing on OpenAI account a: First in the Combo's order for this Turn.";
    for carry in [false, true] {
        let mut boot = Boot::default();
        // The empty Session's first request moves on from the failing first target, so the
        // history last went to the second; the next Turn starts at the first again.
        let first = failing(openai_one(), vec![], status(500, false, "Busy.", None));
        let second = anthropic_two().replying(&["Done."]).shared();
        let mut shell = team_shell(&mut boot, first.clone(), second.clone(), carry);
        shell.prompt("hello");
        assert_eq!(first.requests().len(), 1);
        assert_eq!(second.requests().len(), 1);
        if carry {
            shell.prompt("next");
            assert!(has_notice(&shell, line), "{:#?}", shell.transcript);
            assert_eq!(first.requests().len(), 2);
            assert_eq!(second.requests().len(), 1);
        } else {
            // Without the setting, the shell asks as before.
            shell.enter("next");
            shell.wait(|shell| {
                shell
                    .screen()
                    .iter()
                    .any(|row| row.contains("Send conversation history to openai"))
            });
            shell.key(Key::Esc);
            assert!(!has_notice(&shell, line));
            assert_eq!(first.requests().len(), 1);
        }
    }
}
