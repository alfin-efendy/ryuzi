//! A limit of all accounts while the shell's Turn waits for a sub-agent on a thread of its own, or
//! an observer or an agent in the background waits (ADR 0101), on a clock that only the test moves.

use super::super::super::conversation::Held;
use super::super::account_switch::limited;
use super::super::leaving::{asked_for, asks_again, refused};
use super::*;
use crate::adapters::output::recording::Queued;
use crate::application::tools::agent::observers::SPEC;
use crate::domain::account_limit::MARGIN;
use crate::domain::agent::agent;
use crate::domain::background::{Carried, Launch};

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

/// A key that the person chooses then takes up the Turn and the sub-agent it waits for, and an agent
/// that the Turn starts after that runs on it. The pause leaves the Turn, and the agent that was at
/// work beside it waits on for a subscription.
#[test]
fn a_chosen_key_takes_up_the_turn_and_the_sub_agent_it_waits_for() {
    let mut boot = Boot::default();
    let later = vec![agent_call("later", "Look later.", true)];
    let mut turns = vec![vec![], text("Hello."), later];
    turns.extend(vec![text("Done."); 4]);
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
    let before = record.provider.keys().len();
    (shell.conversation).use_saved_account(Wallet::key("key"));
    // The agent, the Turn, the later agent, the Turn again and the one that the agent's end starts.
    shell.wait(|shell| {
        record.provider.keys().len() == before + 5
            && !shell.conversation.busy()
            && shell.conversation.agent_count() == 1
    });
    assert_eq!(record.provider.keys()[before..], ["secret-key"; 5]);
    let requests = record.provider.requests();
    opened(&requests, "Look later.");
    let last = format!("{:?}", requests.last().unwrap().messages);
    assert!(last.contains("Hello."), "{last}");
    assert_eq!(row(&shell), background());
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

/// A Provider that is not reached after a limit is waited for as a reset is: whether the Turn or
/// its sub-agent waits, the row is the Turn's, and the Session can be left at once, on the account
/// that it had moved to.
#[test]
fn a_turn_that_waits_for_an_outage_is_left_at_once() {
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![]]);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let (mut shell, record, _wallet) = over(&mut boot, provider);
    shell.enter("AGENT_PROMPT");
    shell.wait(|_| record.provider.requests().len() == 1);
    record.provider.refuse("work", Some(limited(70)));
    let offline = TurnError::Unreachable(crate::domain::turn::Connection::Refused);
    record.provider.refuse("spare", Some(offline));
    calls
        .send(vec![agent_call("one", "Say hello.", false)])
        .unwrap();
    shell.wait(|shell| shell.conversation.paused());
    let told = "Anthropic could not be reached. Trying again at 11:21 (in 1 min) · Esc to stop";
    assert!(
        shell.screen().iter().any(|row| row == told),
        "{:#?}",
        shell.screen()
    );
    let pressed = Instant::now();
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(pressed.elapsed() < Duration::from_secs(5), "{pressed:?}");
    assert!(asks_again(&launch));
    let accounts = &launch.carried.as_ref().unwrap().accounts;
    assert_eq!(*accounts, [("anthropic".into(), "id-spare".into())]);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
}

/// Once the service holds the Session, its agents that wait end as running ones do, without a wait:
/// the background Session is told of the one in the background, and the call of the other is none it
/// knows of.
#[test]
fn a_paused_session_that_is_left_ends_its_waiting_agents() {
    static LEFT: Mutex<Option<Carried>> = Mutex::new(None);
    fn takes(_: &Path, _: &Launch) -> Result<Held, String> {
        Ok(Box::new(|carried: &Carried| {
            *LEFT.lock().unwrap() = Some(carried.clone());
        }))
    }
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![]]);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let (mut shell, record, _wallet) = over(&mut boot, provider);
    shell.conversation.service = takes;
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
    let pressed = Instant::now();
    shell.key(Key::Left);
    while shell.departed(Instant::now()).is_none() {
        assert!(pressed.elapsed() < Duration::from_secs(5), "not left");
        thread::sleep(Duration::from_millis(2));
    }
    let left = LEFT.lock().unwrap().take().unwrap();
    let told: Vec<_> = left.ended.iter().flat_map(|ended| &ended.texts).collect();
    let [told] = &told[..] else {
        panic!("{told:?}");
    };
    let ended = "Background agent \"side\" didn't finish before the previous session ended";
    assert!(told.contains(ended), "{told}");
    assert_eq!(left.accounts, [("anthropic".into(), "id-spare".into())]);
    drop(shell);
    assert!(pressed.elapsed() < Duration::from_secs(5), "{pressed:?}");
    let sent = record.provider.keys().len();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(record.provider.keys().len(), sent);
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

/// A shell whose conversation runs as `lead`, which `watcher` observes, on the accounts `work` and
/// `spare`: its first Turn is done, and `watcher` waits for each of its replies.
fn watched(
    boot: &mut Boot,
    mut provider: Recording,
) -> (Shell<'_>, ToolRecord, Arc<Wallet>, Sender<Queued>) {
    let observer = provider.hold_tool(SPEC.name);
    let wallet = Wallet::new("anthropic", &["work", "spare"]);
    let mut lead = agent("lead", "DESC_LEAD");
    lead.definition.observer = Some("watcher".to_owned());
    let setup = Setup {
        switches: Switches {
            observers: true,
            ..Switches::default()
        },
        agents: vec![lead, agent("watcher", "DESC_WATCHER")],
        main: Some("lead"),
        accounts: Some(wallet.clone()),
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.conversation.service = refused;
    shell.prompt("Say hello.");
    (shell, record, wallet, observer)
}

/// An observer whose delivery waits for an account holds up nothing: no Turn runs on for it, the
/// shell can be left at once, by Left and by its end, and at the reset the delivery goes out.
#[test]
fn a_waiting_observer_holds_up_nothing() {
    let replies = || vec![text("LEAD_ONE"), text("LEAD_TWO"), vec![], vec![]];
    for leaves in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, record, wallet, observer) =
            watched(&mut boot, anthropic().turns(replies()));
        shell.prompt("Say one.");
        shell.wait(|_| record.provider.requests().len() == 3);
        use_up(&record);
        observer.send(Err(limited(70))).unwrap();
        shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
        assert!(!shell.conversation.busy() && !shell.conversation.paused());
        assert_eq!(row(&shell), background());
        let left = Instant::now();
        shell.key(Key::Left);
        assert!(!asks_again(&asked_for(&mut shell)));
        if leaves {
            drop(shell);
            assert!(left.elapsed() < Duration::from_secs(5), "{left:?}");
            continue;
        }
        for label in ["work", "spare"] {
            record.provider.refuse(label, None);
        }
        observer.send(Ok(text("Quiet."))).unwrap();
        wallet.pass(2 * HOUR + MARGIN);
        shell.wait(|shell| {
            !shell.conversation.observers_working() && record.provider.requests().len() == 5
        });
        assert_eq!(shell.conversation.pause_rows(WIDTH), None);
    }
}

/// Ten agents, an observer and a Turn that an agent's message starts, all refused on one account at
/// the same time, make one move, which one line of the conversation tells.
#[test]
fn all_that_meet_a_limit_together_make_one_move_and_one_line() {
    let mut turns = vec![text("Hello.")];
    turns.extend(vec![text("Later."); 40]);
    let mut provider = anthropic().turns(turns);
    let calls = provider.hold_prompt("AGENT_PROMPT");
    let told = provider.hold_prompt("a0");
    let prompts: Vec<String> = (0..10).map(|n| format!("LOOK {n}")).collect();
    let agents: Vec<_> = (prompts.iter())
        .map(|prompt| provider.hold_prompt(prompt))
        .collect();
    let search = provider.hold_prompt("search");
    let mut boot = Boot::default();
    let (mut shell, record, _wallet, observer) = watched(&mut boot, provider);
    let went = |count: usize| {
        let record = &record;
        move |_: &Shell| record.provider.requests().len() == count
    };
    shell.enter("AGENT_PROMPT");
    let launches = prompts.iter().enumerate();
    let launches = launches.map(|(n, prompt)| agent_call(&format!("a{n}"), prompt, true));
    calls.send(launches.collect()).unwrap();
    // The first Turn's, this one's two, the agents' and the observer's.
    shell.wait(went(1 + 2 + 10 + 1));
    let load = serde_json::json!({"query": "select:SendMessage"});
    agents[0]
        .send(vec![tool_call("search", "ToolSearch", load)])
        .unwrap();
    shell.wait(went(15));
    told.send(text("Launched.")).unwrap();
    shell.wait(|shell| !shell.conversation.busy());

    record.provider.refuse("work", Some(limited(70)));
    let before = record.provider.keys().len();
    let mail = serde_json::json!({"to": "main", "message": "MAIL for you."});
    search
        .send(vec![tool_call("mail", "SendMessage", mail)])
        .unwrap();
    observer.send(Err(limited(70))).unwrap();
    let note = serde_json::json!({"file_path": r"D:\p\ws\note.txt"});
    for (n, agent) in agents.iter().enumerate().skip(1) {
        let read = tool_call(&format!("read{n}"), "Read", note.clone());
        agent.send(vec![read]).unwrap();
    }
    for _ in 0..40 {
        observer.send(Ok(text("Quiet."))).unwrap();
    }
    shell.wait(|shell| {
        shell.conversation.agent_count() == 0
            && !shell.conversation.busy()
            && !shell.conversation.observers_working()
    });
    let moves: Vec<_> = (shell.transcript.iter())
        .filter_map(|entry| match entry {
            Entry::Notice(line) if line.contains("Going on with") => Some(line.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        moves,
        ["work reached its weekly limit, which resets 30 Dec 09:20. Going on with spare."]
    );
    assert_eq!(
        shell.conversation.selected_account("anthropic"),
        Some("spare")
    );
    // Each came on the new account, the message among them.
    let keys = record.provider.keys();
    let went = keys[before..].iter().filter(|key| *key == "secret-spare");
    assert!(went.count() >= 12, "{keys:?}");
    assert_eq!(keys.last().unwrap(), "secret-spare");
    let sent = format!("{:?}", record.provider.requests().last().unwrap().messages);
    assert!(sent.contains("MAIL for you."), "{sent}");
}
