//! A limit of all accounts while the shell's Turn waits for a sub-agent on a thread of its own, or
//! an observer or an agent in the background waits (ADR 0101), on a clock that only the test moves.

use super::super::account_switch::limited;
use super::super::leaving::{asked_for, asks_again, refused};
use super::*;
use crate::domain::background::Launch;

const HOUR: u64 = 3600;

/// The Agent call `id` with `prompt`, whose sub-agent the Turn waits for, or not.
fn agent_call(id: &str, prompt: &str, background: bool) -> Content {
    let input = serde_json::json!({"description": id, "prompt": prompt,
        "run_in_background": background});
    tool_call(id, "Agent", input)
}

/// A shell on the accounts `work` and `spare` of Anthropic, the switch on.
fn over(boot: &mut Boot, provider: Recording) -> (Shell<'_>, ToolRecord, Arc<Wallet>) {
    over_in(boot, provider, None)
}

/// [`over`], in the folder `places` name if any.
fn over_in(
    boot: &mut Boot,
    provider: Recording,
    places: Option<Places>,
) -> (Shell<'_>, ToolRecord, Arc<Wallet>) {
    let wallet = Wallet::new("anthropic", &["work", "spare"]);
    let setup = Setup {
        switches: Switches {
            fork: Fork::Off,
            ..Switches::default()
        },
        accounts: Some(wallet.clone()),
        places,
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.conversation.service = refused;
    (shell, record, wallet)
}

/// Refuses both accounts, `spare` for two hours, which is less.
fn use_up(record: &ToolRecord) {
    record.provider.refuse("work", Some(limited(70)));
    record.provider.refuse("spare", Some(limited(2)));
}

/// The row of a pause.
fn row(shell: &Shell) -> String {
    let screen = shell.screen();
    let row = screen.iter().find(|row| row.contains("used up."));
    row.unwrap_or_else(|| panic!("no pause: {screen:#?}"))
        .clone()
}

const USED: &str = "All Anthropic accounts are used up.";

fn own() -> String {
    format!("{USED} Going on at 13:20 (in 2 h 0 min) · Esc to stop")
}

fn background() -> String {
    format!("{USED} Background agents go on at 13:20 (in 2 h 0 min)")
}

/// While the sub-agent that the Turn waits for waits itself, that is the Turn's state, and /connect
/// opens at once: another account ends the wait, and the Turn goes on with what its sub-agent gave.
#[test]
fn a_pause_of_a_sub_agent_that_the_turn_waits_for_is_the_turns() {
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![], text("Hello."), text("Done.")]);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let (mut shell, record, wallet) = over(&mut boot, provider);
    shell.enter("AGENT_PROMPT");
    shell.wait(|_| record.provider.requests().len() == 1);
    use_up(&record);
    calls
        .send(vec![agent_call("one", "Say hello.", false)])
        .unwrap();
    shell.wait(|shell| shell.conversation.paused());
    assert_eq!(shell.conversation.running_agents(), 1);
    assert_eq!(row(&shell), own());
    shell.enter("/connect");
    let screen = shell.screen().join("\n");
    assert!(screen.contains("Select a provider:"), "{screen}");
    shell.key(Key::Esc);
    assert_eq!(row(&shell), own());
    (wallet.accounts.lock().unwrap()).push(Wallet::account("new"));
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert!(result(follow_up(&requests, "one"), "one").contains("Hello."));
    assert_eq!(record.provider.keys()[3..], ["secret-new"; 2]);
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
}

/// Esc ends the wait of the sub-agent with the Turn, also of one that it started itself and waits
/// for: nothing waits after that, and nothing goes out.
#[test]
fn escape_ends_the_wait_of_all_that_the_turn_waits_for() {
    for nested in [false, true] {
        let mut boot = Boot::default();
        let mut provider = anthropic().turns(vec![vec![], vec![], text("Launched."), vec![]]);
        let calls = provider.hold_prompt("AGENT_PROMPT");
        let first = provider.hold_prompt("Say hello.");
        let (mut shell, record, wallet) = over(&mut boot, provider);
        shell.enter("AGENT_PROMPT");
        calls
            .send(vec![agent_call("one", "Say hello.", false)])
            .unwrap();
        shell.wait(|_| record.provider.requests().len() == 2);
        use_up(&record);
        // Its first request came through, and what it does with the reply is refused.
        let reply = match nested {
            true => agent_call("two", "Look on.", true),
            false => tool_call(
                "read",
                "Read",
                serde_json::json!({"file_path": r"D:\p\ws\a"}),
            ),
        };
        first.send(vec![reply]).unwrap();
        shell.wait(|shell| shell.conversation.paused());
        assert_eq!(row(&shell), own(), "nested: {nested}");
        let asked = Instant::now();
        shell.key(Key::Esc);
        shell.wait(|shell| {
            !shell.conversation.busy() && shell.conversation.pause_rows(WIDTH).is_none()
        });
        assert!(asked.elapsed() < Duration::from_secs(5), "{asked:?}");
        let went = record.provider.keys().len();
        for label in ["work", "spare"] {
            record.provider.refuse(label, None);
        }
        wallet.pass(70 * HOUR);
        for _ in 0..20 {
            shell.tick(Instant::now());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(record.provider.keys().len(), went, "nested: {nested}");
    }
}

/// `x` on the row of the sub-agent that the Turn waits for ends the wait of that one alone: its call
/// is answered, and the Turn's next request waits. One in the background waits on, also after the
/// Turn was stopped, and goes on at the reset.
#[test]
fn a_stop_ends_the_wait_of_one_sub_agent_alone() {
    let mut boot = Boot::default();
    let turns = vec![vec![], text("Beside."), text("Told."), text("More.")];
    let mut provider = anthropic().turns(turns);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let (mut shell, record, wallet) = over(&mut boot, provider);
    shell.enter("AGENT_PROMPT");
    shell.wait(|_| record.provider.requests().len() == 1);
    use_up(&record);
    calls
        .send(vec![
            agent_call("side", "Look beside.", true),
            agent_call("one", "Say hello.", false),
        ])
        .unwrap();
    shell.wait(|shell| shell.conversation.paused() && shell.conversation.running_agents() == 1);
    let rows = |shell: &Shell| {
        let screen = shell.screen();
        let agents = screen.iter().filter(|row| row.contains("general-purpose"));
        agents.count()
    };
    shell.wait(|shell| rows(shell) == 2);
    // The rows under the composer: main, the one beside the Turn and the one it waits for.
    for key in [Key::Down, Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    shell.wait(|shell| shell.conversation.running_agents() == 0 && shell.conversation.paused());
    assert_eq!(rows(&shell), 1, "{:#?}", shell.screen());
    assert_eq!(row(&shell), own());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(row(&shell), background());
    assert!(!shell.conversation.paused());
    for label in ["work", "spare"] {
        record.provider.refuse(label, None);
    }
    wallet.pass(70 * HOUR);
    shell.wait(|shell| shell.conversation.agent_count() == 0 && !shell.conversation.busy());
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
    let requests = record.provider.requests();
    assert!(!requests
        .iter()
        .skip(4)
        .any(|r| r.messages == [user("Say hello.")]));
}

/// A key that the person chooses then takes up the Turn and the sub-agent it waits for. The pause
/// leaves the Turn, and the agent beside it waits on for a subscription.
#[test]
fn a_chosen_key_takes_up_the_turn_and_the_sub_agent_it_waits_for() {
    let mut boot = Boot::default();
    let turns = vec![vec![], text("Hello."), text("Done.")];
    let mut provider = anthropic().turns(turns);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let (mut shell, record, _wallet) = over(&mut boot, provider);
    shell.enter("AGENT_PROMPT");
    shell.wait(|_| record.provider.requests().len() == 1);
    use_up(&record);
    calls
        .send(vec![
            agent_call("side", "Look beside.", true),
            agent_call("one", "Say hello.", false),
        ])
        .unwrap();
    shell.wait(|shell| shell.conversation.paused() && shell.conversation.running_agents() == 1);
    (shell.conversation).use_saved_account(Wallet::key("key"));
    shell.wait(|shell| !shell.conversation.busy());
    let last = format!("{:?}", record.provider.requests().last().unwrap().messages);
    assert!(last.contains("Hello."), "{last}");
    let keys = record.provider.keys();
    assert_eq!(keys.iter().filter(|key| *key == "secret-key").count(), 2);
    assert_eq!(row(&shell), background());
    assert_eq!(shell.conversation.agent_count(), 1);
}

/// The Session that the service is asked for after `/background`, which it refuses.
fn moved_by(shell: &mut Shell, line: &str) -> Launch {
    shell.enter(line);
    let until = Instant::now() + Duration::from_secs(5);
    let mut why = None;
    while why.is_none() {
        assert!(Instant::now() < until, "not left: {:#?}", shell.screen());
        shell.tick(Instant::now());
        assert_eq!(shell.departed(Instant::now()), None);
        why = shell.transcript.iter().find_map(|entry| match entry {
            Entry::Submitted { line: of, result } if of == line => result.first().cloned(),
            _ => None,
        });
        thread::sleep(Duration::from_millis(2));
    }
    Launch::from_json(&serde_json::from_str(&why.unwrap()).unwrap()).unwrap()
}

/// Left leaves a Turn that waits for an account at once, whether it waits itself or for a
/// sub-agent: the Session goes over as one whose Turn is answered again. So does `/background`,
/// also with a prompt, which follows that Turn there.
#[test]
fn a_paused_turn_is_left_at_once() {
    for agents in [false, true] {
        let mut boot = Boot::default();
        let mut provider = anthropic().turns(vec![vec![]]);
        let calls = provider.hold_prompt("AGENT_PROMPT");
        let (mut shell, record, _wallet) = over(&mut boot, provider);
        if !agents {
            use_up(&record);
        }
        shell.enter("AGENT_PROMPT");
        if agents {
            shell.wait(|_| record.provider.requests().len() == 1);
            use_up(&record);
            let call = agent_call("one", "Say hello.", false);
            calls.send(vec![call]).unwrap();
        }
        shell.wait(|shell| shell.conversation.paused());
        let pressed = Instant::now();
        shell.key(Key::Left);
        let launch = asked_for(&mut shell);
        assert!(
            pressed.elapsed() < Duration::from_secs(5),
            "agents: {agents}"
        );
        // It starts there on the account that it moved to here, which is named by its identifier.
        let accounts = &launch.carried.as_ref().unwrap().accounts;
        assert_eq!(*accounts, [("anthropic".into(), "id-spare".into())]);
        assert!(!launch.to_json().to_string().contains("secret-"));
        assert!(asks_again(&launch) && launch.prompt.is_none(), "{launch:?}");
        for (line, prompt) in [
            ("/background", None),
            ("/background Go on.", Some("Go on.")),
        ] {
            let launch = moved_by(&mut shell, line);
            assert!(asks_again(&launch), "{line}");
            assert_eq!(launch.prompt.as_deref(), prompt);
        }
        // The service refused each: the Turn waits on here.
        assert!(shell.conversation.paused() && shell.conversation.turn_running());
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// So are a paused `/compact` and the summary before a prompt, which goes along.
#[test]
fn a_paused_summary_is_left_at_once() {
    let crossing = "This prompt crosses the window.";
    for automatic in [false, true] {
        let scratch = Scratch::new("limit-compacting");
        let project = scratch.0.join(".ryuzi");
        std::fs::create_dir_all(&project).unwrap();
        let settings = r#"{"autoCompactWindow":100000}"#;
        std::fs::write(project.join("settings.json"), settings).unwrap();
        let places = Places {
            working: vec![scratch.0.clone()],
            home: None,
        };
        let mut boot = Boot::default();
        let mut provider = anthropic().replying(&["1", "2", "THIRD_REPLY"]);
        (provider.input_tokens, provider.output_tokens) = (99_990, 5);
        let (mut shell, record, _wallet) = over_in(&mut boot, provider, Some(places));
        for prompt in ["First.", "Second.", "THIRD_PROMPT"] {
            shell.prompt(prompt);
        }
        use_up(&record);
        shell.enter(if automatic { crossing } else { "/compact" });
        shell.wait(|shell| shell.conversation.paused());
        assert!(shell.conversation.operation_pending());
        let pressed = Instant::now();
        shell.key(Key::Left);
        let left = asked_for(&mut shell);
        assert!(pressed.elapsed() < Duration::from_secs(5));
        let moved = moved_by(&mut shell, "/background");
        for launch in [left, moved] {
            assert!(!asks_again(&launch), "{launch:?}");
            assert_eq!(launch.prompt.as_deref(), automatic.then_some(crossing));
        }
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}
