//! A Combo that continues Turns, in the shell: both notice lines are masked with every key the
//! Session knows, and a change-over that failed leaves the recipient with the target that
//! answered, so that another account receives the history only after a question.
use super::*;

use crate::application::combo::parse_combos;

/// The targets' API keys, which an error body echoes.
const FIRST_KEY: &str = "sk-proj-first-secret-0123456789";
const SECOND_KEY: &str = "sk-ant-api03-secret-1234567890";
const NOTES: &str = r"D:\p\ws\notes.txt";

/// A shell over combo::team, `openai:a:one` then `anthropic:b:two` in priority order with
/// `continueTurn`, each target with its API key; a Read in the workspace runs without a question.
fn combo_shell(boot: &mut Boot, first: Arc<Recording>, second: Arc<Recording>) -> Shell<'_> {
    let mut chat = chat(&[first, second]);
    let settings = serde_json::json!({"combos":{"team":{
    "strategy":"priority","continueTurn":true,"targets":[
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
    let actions = Actions::new(allow_bash(), read_places(), effects).interactive();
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
fn after_a_failed_change_over_the_other_target_gets_the_history_only_after_a_question() {
    let failures = || {
        [
            TurnError::Unreachable(Connection::Refused),
            TurnError::Invalid("Missing configuration.".into()),
            status(500, false, "Second failed.", None),
        ]
    };
    // The limited first target is skipped: the next Turn starts at the second, which the shell
    // asks about; /compact goes to the first, which answered.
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
        shell.enter("next");
        shell.wait(asks_for_anthropic);
        shell.key(Key::Esc);
        assert_eq!(second.requests().len(), 1);
        shell.prompt("/compact");
        assert_eq!(first.requests().len(), 3);
        assert_eq!(second.requests().len(), 1);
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
