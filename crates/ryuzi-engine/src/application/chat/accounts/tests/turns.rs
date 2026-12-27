//! Which Turn a pause belongs to: a sub-agent that a call waits for runs on an interrupt of its own
//! (ADR 0101).

use super::*;

/// The interrupt of an agent's run on a thread of its own: `waits` waits for it, if given.
fn run(waits: Option<&Interrupt>) -> Interrupt {
    let by = waits.cloned();
    Interrupt::default().waited_for(move || by.clone())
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
        Interrupt::default().waited_for(waits)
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
    // A stop of the one in the background ends its wait alone.
    beside.set();
    let stopped = other.recv_timeout(PROMPT).unwrap();
    assert_eq!(stopped.unwrap_err(), TurnError::Interrupted);
    until_waiting(&it, 1);
    it.home.refuse("work", None);
    it.wallet.pass(2 * HOUR + MARGIN);
    assert!(one.recv_timeout(PROMPT).unwrap().is_ok());
}
