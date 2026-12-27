//! A limit that moves the Session to another saved account, in the shell, and the pause while all
//! are used up (ADR 0101), on a clock that only the test moves.
use super::*;

use crate::adapters::output::recording::Wallet;
use crate::application::retry::Interrupt;
use crate::domain::account_limit::{Reached, MARGIN};

const HOUR: u64 = 3600;

/// A 429 at the account's own limit, which resets `hours` after the clock's start.
pub(super) fn limited(hours: u64) -> TurnError {
    let reset = Wallet::START + hours * HOUR;
    let clock = Wallet::new("openai", &[]);
    TurnError::Answered(Box::new(Answer {
        status: 429,
        message: "limited".into(),
        should_retry: Some("false".into()),
        reached: Some(Reached {
            window: Some("weekly"),
            reset: Some(reset),
            at: Some(crate::application::chat::accounts::SavedAccounts::when(
                &*clock, reset,
            )),
        }),
        ..Answer::default()
    }))
}

/// A shell on the accounts `work` and `spare` of OpenAI, the switch on.
fn over(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>, Arc<Wallet>) {
    let openai = Recording::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let wallet = Wallet::new("openai", &["work", "spare"]);
    let store = Memory::default()
        .with("openai", Wallet::account("work"))
        .beside(Some(wallet.clone()));
    let mut chat = chat_over(std::slice::from_ref(&openai), Box::new(store));
    chat.login("openai").unwrap();
    let shell = shell(boot, talk(chat).0);
    (shell, openai, wallet)
}

fn notices(shell: &Shell) -> Vec<String> {
    let entries = shell.transcript.iter();
    let notices = entries.filter_map(|entry| match entry {
        Entry::Notice(text) => Some(text.clone()),
        _ => None,
    });
    notices.collect()
}

/// The rows of the state of a pause, on a screen `width` columns wide.
fn state(shell: &Shell, width: usize) -> Vec<String> {
    let rows = shell.screen_at(width, HEIGHT);
    let from = rows.iter().position(|row| row.contains("used up."));
    let from = from.unwrap_or_else(|| panic!("no pause: {rows:#?}"));
    let rows = rows[from..].iter().take_while(|row| !row.is_empty());
    rows.cloned().collect()
}

/// The Turn goes on with the next account. Its one line stands in the transcript, and the Session's
/// account is the new one, for the Turns after it too.
#[test]
fn a_move_adds_one_line_to_the_transcript() {
    let mut boot = Boot::default();
    let (mut shell, openai, _wallet) = over(&mut boot);
    openai.refuse("work", Some(limited(70)));
    for prompt in ["First.", "Second."] {
        shell.enter(prompt);
        shell.wait(|shell| !shell.conversation.turn_running());
    }
    assert_eq!(
        notices(&shell),
        ["work reached its weekly limit, which resets 30 Dec 09:20. Going on with spare."]
    );
    assert_eq!(
        openai.keys(),
        ["secret-work", "secret-spare", "secret-spare"]
    );
    assert_eq!(shell.conversation.selected_account("openai"), Some("spare"));
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Going on with spare.")));
}

/// While all accounts are used up the running Turn's state says so and until when, in one row where
/// it fits and in two on a narrow screen. At the reset the Turn goes on by itself.
#[test]
fn a_pause_is_the_running_turns_state_until_the_reset() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(limited(2)));
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
    let used = "All OpenAI accounts are used up.";
    let goes_on = "Going on at 13:20 (in 2 h 0 min) · Esc to stop";
    assert_eq!(state(&shell, 120), [format!("{used} {goes_on}")]);
    for width in [80, 60] {
        let rows = state(&shell, width);
        let whole = rows.iter().map(|row| row.trim()).collect::<Vec<_>>();
        assert_eq!(whole.join(" "), format!("{used} {goes_on}"), "{width}");
        assert_eq!(rows.len(), if width == 80 { 1 } else { 2 }, "{rows:?}");
    }
    let (_, frame) = shell.frame(None, 60, 40);
    let classic = view::classic_frame(60, 40, &frame);
    assert!(classic.contains(&used.to_owned()), "{classic:#?}");
    // The clock goes on, and the row with it.
    wallet.pass(HOUR + 50 * 60);
    assert!(state(&shell, 120)[0].contains("(in 10 min)"));
    openai.refuse("spare", None);
    wallet.pass(10 * 60 + MARGIN);
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(
        openai.keys(),
        ["secret-work", "secret-spare", "secret-spare"]
    );
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
    assert_eq!(notices(&shell).len(), 1);
}

/// A Provider that is not reached after a limit is told as that, for an account is free: what is
/// down is the person's to repair, and no account is used up.
#[test]
fn a_pause_for_an_outage_says_that_the_provider_is_not_reached() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    openai.refuse("work", Some(limited(70)));
    let offline = TurnError::Unreachable(crate::domain::turn::Connection::Refused);
    openai.refuse("spare", Some(offline));
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
    let row = "OpenAI could not be reached. Trying again at 11:21 (in 1 min) · Esc to stop";
    assert_eq!(shell.conversation.pause_rows(80), Some((row.into(), None)));
    let screen = shell.screen_at(80, HEIGHT);
    assert!(screen.iter().any(|one| one.trim() == row), "{screen:#?}");
    openai.refuse("spare", None);
    wallet.pass(60 + MARGIN);
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(notices(&shell).len(), 1);
}

/// Esc ends the wait at once and nothing more is sent.
#[test]
fn escape_stops_a_paused_turn() {
    let mut boot = Boot::default();
    let (mut shell, openai, _wallet) = over(&mut boot);
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(limited(2)));
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
    let asked = Instant::now();
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.turn_running());
    assert!(asked.elapsed() < Duration::from_millis(900), "{asked:?}");
    assert_eq!(openai.keys().len(), 2);
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
}

/// /connect opens at once while the Turn waits, for another account ends the wait. While a Turn
/// works it takes its turn, as before.
#[test]
fn connect_opens_while_a_turn_is_paused() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(limited(2)));
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.paused());
    shell.enter("/connect");
    let screen = shell.screen().join("\n");
    assert!(screen.contains("Select a provider:"), "{screen}");
    assert!(shell.conversation.paused());
    // The panel's Esc closes the panel, and the Turn waits on.
    shell.key(Key::Esc);
    assert!(shell.conversation.paused());
    assert!(state(&shell, 120)[0].ends_with("Esc to stop"));
    (wallet.accounts.lock().unwrap()).push(Wallet::account("new"));
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(openai.keys().last().unwrap(), "secret-new");
}

/// A summary of the conversation that waits, the one that /compact asks for as the one before a
/// prompt, shows the same row, and /connect opens over it too: another account ends the wait.
#[test]
fn connect_opens_while_a_summary_is_paused() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    for prompt in ["First.", "Second."] {
        shell.enter(prompt);
        shell.wait(|shell| !shell.conversation.turn_running());
    }
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(limited(2)));
    shell.enter("/compact");
    shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
    assert!(shell.conversation.operation_pending() && shell.conversation.paused());
    assert!(state(&shell, 120)[0].ends_with("Esc to stop"));
    shell.enter("/connect");
    let screen = shell.screen().join("\n");
    assert!(screen.contains("Select a provider:"), "{screen}");
    // The panel's Esc closes the panel, and the summary waits on.
    shell.key(Key::Esc);
    let screen = shell.screen().join("\n");
    assert!(!screen.contains("Select a provider:"), "{screen}");
    assert!(shell.conversation.paused());
    (wallet.accounts.lock().unwrap()).push(Wallet::account("new"));
    shell.wait(|shell| !shell.conversation.operation_pending());
    assert_eq!(openai.keys().last().unwrap(), "secret-new");
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
}

/// Without a running Turn the same row tells what the agents in the background wait for. A Turn
/// that does not wait itself shows its own state.
#[test]
fn a_pause_of_background_agents_is_told_without_a_turn() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    shell.enter("First.");
    shell.wait(|shell| !shell.conversation.turn_running());
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(limited(2)));
    // What a background agent goes out on, on a thread of its own.
    let request = shell.conversation.beside_the_turn();
    let stop = Interrupt::default();
    let agent = {
        let stop = stop.clone();
        thread::spawn(move || request.run(&mut |_| {}, &stop).is_ok())
    };
    shell.wait(|shell| shell.conversation.pause_rows(WIDTH).is_some());
    assert_eq!(
        state(&shell, 120),
        ["All OpenAI accounts are used up. Background agents go on at 13:20 (in 2 h 0 min)"]
    );
    assert_eq!(state(&shell, 60).len(), 2);
    openai.refuse("spare", None);
    wallet.pass(2 * HOUR + MARGIN);
    assert!(agent.join().unwrap());
    assert_eq!(shell.conversation.pause_rows(WIDTH), None);
}

/// A background Session that starts on the account it was on asks nobody about its conversation,
/// unless that last went to another Provider, or the account is another one.
#[test]
fn a_kept_account_is_asked_about_only_after_another_provider() {
    let mut boot = Boot::default();
    let (mut shell, _openai, _wallet) = over(&mut boot);
    let kept = |label: &str| [("openai".to_owned(), format!("id-{label}"))];
    let mut reopened = journal::reopen(vec![routed("Earlier.")]);
    for (route, label, goes_on) in [
        ("openai::one", "work", true),
        ("openai::one", "spare", false),
        ("anthropic::m", "work", false),
    ] {
        reopened.route = Some(route.to_owned());
        let conversation = &mut shell.conversation;
        assert!(conversation.transfer_target(&reopened).is_some(), "{route}");
        let on = conversation.goes_on_with(&kept(label), &reopened);
        assert_eq!(on, goes_on, "{route} on {label}");
    }
}

/// An account that is lent to the conversation's own Model is not the Session's: /status goes on
/// naming the one that the Session is on.
#[test]
fn a_lent_account_leaves_the_sessions_own_on_show() {
    let mut boot = Boot::default();
    let (mut shell, openai, wallet) = over(&mut boot);
    (wallet.accounts.lock().unwrap()).push(Wallet::account("third"));
    let TurnError::Answered(mut opus) = limited(70) else {
        unreachable!()
    };
    opus.reached.as_mut().unwrap().window = Some("weekly Opus");
    openai.refuse("work", Some(limited(70)));
    openai.refuse("spare", Some(TurnError::Answered(opus)));
    shell.enter("First.");
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(
        openai.keys(),
        ["secret-work", "secret-spare", "secret-third"]
    );
    shell.wait(|shell| notices(shell).len() == 2);
    assert_eq!(shell.conversation.selected_account("openai"), Some("spare"));
    shell.enter("/status");
    let rows = shell.screen();
    let account = rows.iter().find(|row| row.contains("Provider / account:"));
    let account = account.unwrap_or_else(|| panic!("no account: {rows:#?}"));
    assert!(
        account.contains("spare") && !account.contains("third"),
        "{account}"
    );
}
