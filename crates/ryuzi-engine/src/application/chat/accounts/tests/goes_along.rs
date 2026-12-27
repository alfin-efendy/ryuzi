//! The account of a Session that another process goes on with.

use super::*;

/// The next process of the Session of `it`: a Chat of its own on the same accounts, whose default
/// is the first, started on `accounts`.
fn next_process(it: &Fixture, accounts: &[(String, String)]) -> Chat {
    let store = Memory::default()
        .with("home", Wallet::account("work"))
        .beside(Some(it.wallet.clone()));
    let mut chat = Chat::new(vec![it.home.clone()], Box::new(store));
    chat.go_on_with(accounts);
    assert!(chat.login_all().is_empty());
    chat
}

fn id_of(label: &str) -> Vec<(String, String)> {
    vec![("home".into(), format!("id-{label}"))]
}

fn sends(chat: &mut Chat) -> Result<Reply, TurnError> {
    let outgoing = chat.submit("Go on.").unwrap();
    let reply = outgoing.run(&mut |_| {}, &Interrupt::default())?;
    chat.finish(&reply.text);
    Ok(reply)
}

/// The account a limit moved the Session to is told by its identifier, and the next process starts
/// on it, and moves on from there. It is no choice of the person's: when it is used up too, the
/// next one takes over that nothing is known of.
#[test]
fn the_next_process_starts_on_the_account_the_session_moved_to() {
    let mut it = session(&["work", "spare", "third"]);
    assert_eq!(it.chat.accounts_in_use(), []);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    // Before the move is taken up, and after it.
    let accounts = it.chat.accounts_in_use();
    it.lines();
    assert_eq!(it.chat.accounts_in_use(), accounts);
    assert_eq!(accounts, id_of("spare"));
    let told = format!("{accounts:?}");
    assert!(!told.contains("secret"), "{told}");

    let mut chat = next_process(&it, &accounts);
    assert!(chat.goes_on_with(&accounts) && !chat.goes_on_with(&id_of("work")));
    assert!(sends(&mut chat).is_ok());
    assert_eq!(it.went(), ["work", "spare", "spare"]);
    it.home.refuse("spare", Some(weekly(60)));
    assert!(sends(&mut chat).is_ok());
    assert_eq!(it.went()[3..], ["spare", "third"]);
    assert_eq!(chat.follow_moves().len(), 1);
    assert_eq!(chat.accounts_in_use(), id_of("third"));
}

/// So does one on an API key that the person chose, which is told in the same way.
#[test]
fn the_next_process_starts_on_the_key_the_person_chose() {
    let mut it = session(&["work", "key"]);
    it.wallet.accounts.lock().unwrap()[1] = Wallet::key("key");
    it.chat
        .select_account("home", "key", Wallet::key("key"))
        .unwrap();
    let accounts = it.chat.accounts_in_use();
    assert_eq!(accounts, id_of("key"));
    let mut chat = next_process(&it, &accounts);
    assert!(sends(&mut chat).is_ok());
    assert_eq!(it.went(), ["key"]);
}

/// Without the switch nothing goes along, and an account that is saved no longer, or none at all,
/// leaves the saved default.
#[test]
fn without_the_switch_the_next_process_starts_on_the_default() {
    let mut it = session(&["work", "spare"]);
    it.chat
        .select_account("home", "spare", Wallet::account("spare"))
        .unwrap();
    assert_eq!(it.chat.accounts_in_use(), id_of("spare"));
    it.wallet.on.store(false, Ordering::SeqCst);
    assert_eq!(it.chat.accounts_in_use(), []);
    for (on, accounts) in [
        (false, id_of("spare")),
        (true, vec![]),
        (true, id_of("gone")),
    ] {
        it.wallet.on.store(on, Ordering::SeqCst);
        let mut chat = next_process(&it, &accounts);
        assert!(!chat.goes_on_with(&accounts));
        assert!(sends(&mut chat).is_ok());
        assert_eq!(it.went().last().unwrap(), "work");
    }
}

/// An account lent to one Model is not the Session's: what goes along names the one the Session is
/// on, or none where it is still on the default. The next process lends it again by itself.
#[test]
fn a_lent_account_does_not_go_along() {
    let mut it = session(&["work", "spare"]);
    let opus = || {
        limited(
            Some("weekly Opus"),
            Some(Wallet::START + 70 * HOUR),
            "limited",
        )
    };
    it.home.refuse("work", Some(opus()));
    assert!(it.turn("One").is_ok());
    it.lines();
    assert_eq!(it.went(), ["work", "spare"]);
    assert_eq!(it.chat.accounts_in_use(), []);
    let mut chat = next_process(&it, &[]);
    assert!(sends(&mut chat).is_ok());
    assert_eq!(it.went().last().unwrap(), "spare");
    assert_eq!(chat.accounts_in_use(), []);
}

/// The environment's key has no identifier, and a move of what works beside a Session on it is none
/// of the Session's.
#[test]
fn the_environments_key_does_not_go_along() {
    let mut it = session(&["work", "spare"]);
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let key = Credential::api_key("secret-env");
    it.chat.use_environment("home", "HOME_KEY", key);
    it.chat.select_environment("home").unwrap();
    it.home.refuse("work", Some(weekly(70)));
    let agent = AgentTurn::new("a".into());
    let sent = it.sends(&outgoing, Some(&agent), &Interrupt::default());
    assert!(sent.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare"]);
    assert_eq!(it.chat.accounts_in_use(), []);
}
