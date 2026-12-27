//! Which Turn a pause belongs to, and what goes on with an API key that the person chooses during
//! one: a sub-agent that a call waits for runs on an interrupt of its own (ADR 0101).

use super::*;

/// The interrupt of an agent's run on a thread of its own: `waits` waits for it, if given.
fn run(waits: Option<&Interrupt>) -> Interrupt {
    let by = waits.cloned();
    (Interrupt::default().waited_for(move || by.clone())).of_agent()
}

/// Waits until `count` requests wait.
fn until_waiting(it: &Fixture, count: usize) {
    let until = Instant::now() + PROMPT;
    while it.chat.accounts().state().waiting.len() != count {
        assert!(Instant::now() < until, "not {count} that wait");
        thread::sleep(Duration::from_millis(1));
    }
}

/// The pause of a sub-agent that a Turn waits for, by itself or through another one, is the
/// Turn's. One in the background is not, nor is one that the Turn waits for no longer.
#[test]
fn a_pause_is_of_the_turn_that_waits_for_it() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(2)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let turn = Interrupt::default();
    let moved = Arc::new(AtomicBool::new(false));
    let front = {
        let (moved, turn) = (moved.clone(), turn.clone());
        let waits = move || (!moved.load(Ordering::SeqCst)).then(|| turn.clone());
        Interrupt::default().waited_for(waits).of_agent()
    };
    let (nested, beside) = (run(Some(&front)), run(None));
    let agent = AgentTurn::new("a".into());
    let of_turn = |it: &Fixture| it.chat.accounts().pause(Some(&turn)).is_some();
    // One that its sub-agent's watchdog sets apart stays what it is.
    let one = it.sends(&outgoing, Some(&agent), &nested.apart());
    until_waiting(&it, 1);
    assert!(of_turn(&it) && it.chat.accounts().pause(Some(&front)).is_some());
    let other = it.sends(&outgoing, Some(&agent), &beside);
    until_waiting(&it, 2);
    // The call goes on without its sub-agent.
    moved.store(true, Ordering::SeqCst);
    assert!(!of_turn(&it));
    assert!(it.chat.accounts().pause(None).is_some());
    // A stop of the one in the background ends its wait alone, and its pause at once.
    beside.set();
    assert_eq!(it.chat.accounts().pause(Some(&beside)), None);
    let stopped = other.recv_timeout(PROMPT).unwrap();
    assert_eq!(stopped.unwrap_err(), TurnError::Interrupted);
    until_waiting(&it, 1);
    it.home.refuse("work", None);
    it.wallet.pass(2 * HOUR + MARGIN);
    assert!(one.recv_timeout(PROMPT).unwrap().is_ok());
}

/// Once the Turn is stopped, the pause of all that it waits for is over, before the stop reached that:
/// nothing in the background waits.
#[test]
fn a_stopped_turn_ends_the_pause_of_what_it_waits_for() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(2)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let turn = Interrupt::default();
    let front = run(Some(&turn));
    let nested = run(Some(&front));
    let agent = AgentTurn::new("a".into());
    let waiting = [&front, &nested].map(|stop| it.sends(&outgoing, Some(&agent), stop));
    until_waiting(&it, 2);
    assert!(it.chat.accounts().pause(None).is_some());
    turn.set();
    assert_eq!(it.chat.accounts().pause(None), None);
    until_waiting(&it, 2);
    for (stop, reply) in [front, nested].iter().zip(waiting) {
        stop.set();
        let ended = reply.recv_timeout(PROMPT).unwrap();
        assert_eq!(ended.unwrap_err(), TurnError::Interrupted);
    }
}

/// An API key chosen during a pause takes up the Turn, although only its sub-agent waits, with that
/// sub-agent, a nested one it waits for and what they ask besides, until the Turn ends. What works
/// in the background waits on for a subscription, a request beside its conversation too.
#[test]
fn a_chosen_key_takes_up_all_that_the_turn_waits_for() {
    let mut it = session(&["work", "key"]);
    it.wallet.accounts.lock().unwrap()[1] = Wallet::key("key");
    it.chat.accounts().wait_at_limits();
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    it.home.refuse("work", Some(weekly(2)));
    let turn = Interrupt::default();
    let front = run(Some(&turn));
    let nested = run(Some(&front));
    let beside = run(None);
    let agent = AgentTurn::new("a".into());
    let ours = [&front, &nested].map(|stop| it.sends(&outgoing, Some(&agent), stop));
    let page = {
        let (outgoing, stop) = (outgoing.clone(), beside.clone());
        let (send, reply) = mpsc::channel();
        thread::spawn(move || {
            let helper = outgoing.helper("PAGE").unwrap();
            let _ = send.send(helper.send(&stop).map(|_| ()));
        });
        reply
    };
    until_waiting(&it, 3);
    let went = it.went().len();
    (it.chat)
        .select_account("home", "key", Wallet::key("key"))
        .unwrap();
    for reply in ours {
        assert!(reply.recv_timeout(PROMPT).unwrap().is_ok());
    }
    until_waiting(&it, 1);
    assert_eq!(it.chat.accounts().pause(Some(&turn)), None);
    // The Turn's own next request, and one of a sub-agent it starts then.
    for stop in [&turn, &run(Some(&turn))] {
        let next = it.sends(&outgoing, None, stop);
        assert!(next.recv_timeout(PROMPT).unwrap().is_ok());
    }
    assert_eq!(it.went()[went..], ["key"; 4]);
    assert!(page.recv_timeout(Duration::from_millis(50)).is_err());
    it.home.refuse("work", None);
    it.wallet.pass(2 * HOUR + MARGIN);
    assert!(page.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went().last().unwrap(), "work");
    it.lines();
}

/// The tokens of a tool server's result are counted on the account that the Turn moved to.
#[test]
fn a_results_tokens_are_counted_on_the_account_in_use() {
    let mut it = session(&["work", "spare"]);
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let counter = outgoing.result_counter().unwrap();
    let result = [ResultBlock::Text("Long.".into())];
    counter.count(&result, &Interrupt::default());
    it.home.refuse("work", Some(weekly(70)));
    let sent = it.sends(&outgoing, None, &Interrupt::default());
    assert!(sent.recv_timeout(PROMPT).unwrap().is_ok());
    counter.count(&result, &Interrupt::default());
    assert_eq!(it.home.count_keys(), ["secret-work", "secret-spare"]);
}

/// So is an agent that runs within the Turn, on its interrupt: the pause is the Turn's, and a chosen
/// key ends it.
#[test]
fn a_chosen_key_takes_up_an_agent_within_the_turn() {
    let mut it = used_up_beside_a_key();
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let turn = Interrupt::default();
    let agent = it.sends(&outgoing, Some(&AgentTurn::new("a".into())), &turn);
    until_waiting(&it, 1);
    assert!(it.chat.accounts().pause(Some(&turn)).is_some());
    (it.chat)
        .select_account("home", "key", Wallet::key("key"))
        .unwrap();
    assert!(agent.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.chat.accounts().pause(Some(&turn)), None);
    assert_eq!(it.went().last().unwrap(), "key");
}

/// Who started a run says whose key it takes: the conversation, for whose Turn an agent in the
/// foreground stands, or an agent in the background.
#[test]
fn a_run_is_the_conversations_or_the_backgrounds() {
    let turn = Interrupt::default();
    let (front, beside) = (run(Some(&turn)), run(None));
    let below = run(Some(&beside));
    for (one, by_background) in [
        (&beside, false),
        (&front, false),
        (&run(Some(&front)), false),
        (&below, true),
        (&run(Some(&below)), true),
    ] {
        assert_eq!(one.is_by_background(), by_background);
    }
}

/// An agent that a workflow at work starts later keeps to the subscription that the workflow began
/// on, although the conversation went on with a key meanwhile, and moves on from there at a limit.
/// Without the switch it goes where the last Turn went, as it always did.
#[test]
fn what_a_workflow_starts_later_keeps_to_its_subscription() {
    for on in [true, false] {
        let mut it = session(&["work", "spare", "key"]);
        it.wallet.accounts.lock().unwrap()[2] = Wallet::key("key");
        it.wallet.on.store(on, Ordering::SeqCst);
        let began = Arc::new(it.chat.submit("One").unwrap()).starting();
        it.chat.finish("Done.");
        (it.chat)
            .select_account("home", "key", Wallet::key("key"))
            .unwrap();
        let last = Arc::new(it.chat.submit("Two").unwrap());
        for (refused, goes) in [(None, "work"), (Some(weekly(70)), "spare")] {
            it.home.refuse("work", refused);
            let agent = AgentTurn::new("a".into());
            let sent = it.sends(&last.keeping_to(Some(&began)), Some(&agent), &run(None));
            assert!(sent.recv_timeout(PROMPT).unwrap().is_ok());
            assert_eq!(it.went().last().unwrap(), if on { goes } else { "key" });
        }
    }
}

/// What starts after the choice runs on what the Session uses then: on the key, and after a
/// subscription was chosen again on that. Without the switch it runs on what answered the Turn it
/// starts from, as it always did.
#[test]
fn what_starts_after_a_choice_runs_on_what_the_session_uses() {
    for on in [true, false] {
        let mut it = session(&["work", "spare", "key"]);
        it.wallet.accounts.lock().unwrap()[2] = Wallet::key("key");
        it.wallet.on.store(on, Ordering::SeqCst);
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let starts = |it: &Fixture| {
            let agent = AgentTurn::new("a".into());
            let sent = it.sends(&outgoing.starting(), Some(&agent), &run(None));
            assert!(sent.recv_timeout(PROMPT).unwrap().is_ok());
            it.went().last().unwrap().clone()
        };
        assert_eq!(starts(&it), "work");
        (it.chat)
            .select_account("home", "key", Wallet::key("key"))
            .unwrap();
        assert_eq!(starts(&it), if on { "key" } else { "work" });
        // One at work goes on where it is.
        let at_work = it.sends(&outgoing, Some(&AgentTurn::new("b".into())), &run(None));
        assert!(at_work.recv_timeout(PROMPT).unwrap().is_ok());
        assert_eq!(it.went().last().unwrap(), "work");
        (it.chat)
            .select_account("home", "spare", Wallet::account("spare"))
            .unwrap();
        assert_eq!(starts(&it), if on { "spare" } else { "work" });
    }
}
