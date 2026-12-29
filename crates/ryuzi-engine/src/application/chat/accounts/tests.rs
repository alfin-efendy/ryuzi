//! A limit that moves a Session between the saved accounts of one Provider, against a recording
//! Provider whose answers depend on the account, and a clock that only the test moves (ADR 0101).

use std::cell::RefCell;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::recording::{Recording, Wallet};
use crate::domain::turn::Answer;

mod goes_along;
mod turns;

const HOUR: u64 = 3600;

/// A 429 at the account's own limit, which resets `hours` after the clock's start.
fn weekly(hours: u64) -> TurnError {
    limited(
        Some("weekly"),
        Some(Wallet::START + hours * HOUR),
        "limited",
    )
}

fn limited(window: Option<&'static str>, reset: Option<u64>, message: &str) -> TurnError {
    let clock = Wallet::new("home", &[]);
    TurnError::Answered(Box::new(Answer {
        status: 429,
        message: message.into(),
        should_retry: Some("false".into()),
        reached: Some(Reached {
            window,
            reset,
            at: reset.map(|at| clock.when(at)),
        }),
        ..Answer::default()
    }))
}

fn answered(status: u16) -> TurnError {
    TurnError::Answered(Box::new(Answer {
        status,
        message: format!("status {status}"),
        ..Answer::default()
    }))
}

/// A Session on the Provider `home`, whose accounts are `labels` and whose default is the first.
struct Fixture {
    chat: Chat,
    home: Arc<Recording>,
    away: Arc<Recording>,
    wallet: Arc<Wallet>,
}

fn session(labels: &[&str]) -> Fixture {
    let home = Recording::new("home", "Home", &["main", "small"], Some("main")).shared();
    let away = Recording::new("away", "Away", &["far"], None).shared();
    let wallet = Wallet::new("home", labels);
    let store = Memory::default()
        .with("home", Wallet::account(labels[0]))
        .with("away", Credential::api_key("away-secret"))
        .beside(Some(wallet.clone()));
    let mut chat = Chat::new(vec![home.clone(), away.clone()], Box::new(store));
    chat.set_session_id("first");
    chat.login("home").unwrap();
    chat.login("away").unwrap();
    Fixture {
        chat,
        home,
        away,
        wallet,
    }
}

impl Fixture {
    /// The accounts the requests went to, in order, by their labels.
    fn went(&self) -> Vec<String> {
        let keys = self.home.keys();
        let label = |key: &String| key.trim_start_matches("secret-").to_owned();
        keys.iter().map(label).collect()
    }

    /// The lines of the moves since the last look.
    fn lines(&mut self) -> Vec<String> {
        let moves = self.chat.follow_moves().into_iter();
        moves.map(|(_, line)| line).collect()
    }

    fn turn(&mut self, prompt: &str) -> Result<Reply, TurnError> {
        let outgoing = self.chat.submit(prompt).unwrap();
        let reply = outgoing.run(&mut |_| {}, &Interrupt::default());
        match &reply {
            Ok(reply) => self.chat.finish(&reply.text),
            Err(_) => self.chat.fail(),
        }
        reply
    }

    /// Sends a request on a thread of its own, once a Turn holds `outgoing`.
    fn sends(
        &self,
        outgoing: &Arc<Outgoing>,
        agent: Option<&AgentTurn>,
        interrupt: &Interrupt,
    ) -> Receiver<Result<Reply, TurnError>> {
        let (outgoing, agent, interrupt) = (outgoing.clone(), agent.cloned(), interrupt.clone());
        let (send, reply) = mpsc::channel();
        thread::spawn(move || {
            let _ = send.send(match &agent {
                Some(agent) => outgoing.isolated(task(), Some(agent), &mut |_| {}, &interrupt),
                None => outgoing.run(&mut |_| {}, &interrupt),
            });
        });
        reply
    }

    /// Once `count` requests wait for an account.
    fn waiting(&self, count: usize) {
        let waiting = || self.chat.accounts().state().waiting.len();
        assert!(comes(|| waiting() == count), "{} wait", waiting());
    }

    /// Once `count` requests went out.
    fn sent(&self, count: usize) {
        assert!(comes(|| self.went().len() >= count), "{:?}", self.went());
    }

    /// The first pause of any request that is as `wanted` says. It is the one that was looked at:
    /// a moment later there may be none, while a request that waited goes out.
    fn lasts(&self, wanted: impl Fn(&Pause) -> bool) -> Pause {
        let last = RefCell::new(None);
        let comes = comes(|| {
            last.replace(self.chat.accounts().pause(None));
            last.borrow().as_ref().is_some_and(&wanted)
        });
        let last = last.into_inner();
        assert!(comes, "{last:?}");
        last.unwrap()
    }

    fn paused(&self) -> Pause {
        self.lasts(|_| true)
    }
}

/// Whether `is` comes to hold: no test waits for it without an end.
fn comes(is: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    loop {
        if is() {
            return true;
        }
        if began.elapsed() > PROMPT {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn task() -> Request {
    Request {
        model: String::new(),
        messages: vec![Message::User("TASK".into())],
        tools: Vec::new(),
        context: Arc::default(),
    }
}

const PROMPT: Duration = Duration::from_secs(20);

/// The request goes out again with the same Model on the next account in the list's order, and the
/// Session stays there. The line names both by their labels.
#[test]
fn a_limit_moves_the_session_to_the_next_account_with_one_line() {
    let mut it = session(&["work", "spare", "third"]);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    assert_eq!(it.went(), ["work", "spare"]);
    let models: Vec<String> = (it.home.requests().into_iter()).map(|r| r.model).collect();
    assert_eq!(models, ["main", "main"]);
    assert_eq!(
        it.lines(),
        ["work reached its weekly limit, which resets 30 Dec 09:20. Going on with spare."]
    );
    assert_eq!(it.chat.selected_label("home"), Some("spare"));
    // The next Turn starts there, says nothing more, and leaves the saved default as it is.
    assert!(it.turn("Two").is_ok());
    assert_eq!(it.went(), ["work", "spare", "spare"]);
    assert!(it.lines().is_empty());
    assert_eq!(
        it.wallet.accounts.lock().unwrap()[0].secret(),
        "secret-work"
    );
    // From the one in use on: the next is the third, and only then the first again.
    it.home.refuse("work", None);
    it.home
        .refuse("spare", Some(limited(None, None, "limited")));
    assert!(it.turn("Three").is_ok());
    assert_eq!(it.went()[3..], ["spare", "third"]);
    assert_eq!(
        it.lines(),
        ["spare reached its limit. Going on with third."]
    );
}

/// An account whose limit is known, from the levels or from a remembered limit, is passed over
/// without a request, but not for a limit of another Model.
#[test]
fn an_account_with_a_known_limit_is_passed_over() {
    let mut it = session(&["work", "spare", "third"]);
    it.wallet.knows("spare", None, Wallet::START + HOUR, false);
    (it.wallet).knows("third", Some("small"), Wallet::START + HOUR, false);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    assert_eq!(it.went(), ["work", "third"]);
    // The refused one is remembered for every run and every Combo, as the store keeps it.
    let work = Wallet::account("work");
    let known = it.wallet.limits("home", &work, "small");
    assert_eq!(known[0].until, Wallet::START + 70 * HOUR);
}

/// The weekly limit of one Model family says nothing about the account's other Models.
#[test]
fn a_limit_of_one_model_is_remembered_for_it_alone() {
    let mut it = session(&["work", "spare"]);
    let opus = limited(Some("weekly Opus"), Some(Wallet::START + HOUR), "limited");
    it.home.refuse("work", Some(opus));
    assert!(it.turn("One").is_ok());
    let work = Wallet::account("work");
    assert!(!it.wallet.limits("home", &work, "main").is_empty());
    assert!(it.wallet.limits("home", &work, "small").is_empty());
}

/// With the switch off the request ends with its error after one try, and so does one of a key
/// that is no saved account's.
#[test]
fn without_the_switch_a_limit_ends_the_request() {
    let mut it = session(&["work", "spare"]);
    it.chat.accounts().wait_at_limits();
    it.wallet.on.store(false, SeqCst);
    it.home.refuse("work", Some(weekly(70)));
    assert_eq!(it.turn("One").unwrap_err(), weekly(70));
    assert_eq!(it.went(), ["work"]);
    assert!(it.lines().is_empty());
    assert!(it.wallet.limits.lock().unwrap().is_empty());
}

/// A burst, an overload and a refused key end the request as before, with the switch on.
#[test]
fn a_refusal_that_is_no_account_limit_moves_nothing() {
    for status in [429, 500, 529, 401, 403] {
        let mut it = session(&["work", "spare"]);
        it.home.refuse("work", Some(answered(status)));
        assert_eq!(it.turn("One").unwrap_err(), answered(status));
        assert_eq!(it.went(), ["work"], "{status}");
    }
}

/// A request that got content does not go out again, whatever ends it.
#[test]
fn a_limit_after_content_ends_the_request() {
    let text = vec![
        Delta::BlockStart { thinking: false },
        Delta::Text("Partly".into()),
    ];
    let home = Recording::new("home", "Home", &["main"], Some("main"));
    let (home, gate) = home.scripted(text, Some(weekly(70)));
    drop(gate);
    let home = home.shared();
    let wallet = Wallet::new("home", &["work", "spare"]);
    let store = Memory::default()
        .with("home", Wallet::account("work"))
        .beside(Some(wallet));
    let mut chat = Chat::new(vec![home.clone()], Box::new(store));
    chat.login("home").unwrap();
    let outgoing = chat.submit("One").unwrap();
    let ended = outgoing.run(&mut |_| {}, &Interrupt::default());
    assert_eq!(ended.unwrap_err(), weekly(70));
    assert_eq!(home.keys(), ["secret-work"]);
}

/// A subscription's 429 without a proof of its own is the account's limit when the levels last read
/// for that account say so: all that Antigravity gives.
#[test]
fn the_known_levels_prove_the_limit_of_a_subscriptions_429() {
    for full in [false, true] {
        let mut it = session(&["work", "spare"]);
        if full {
            it.wallet.knows("work", None, Wallet::START + HOUR, true);
        }
        it.home.refuse("work", Some(answered(429)));
        assert_eq!(it.turn("One").is_ok(), full);
        let lines = it.lines();
        let line = "work reached its limit, which resets at 12:20. Going on with spare.";
        assert_eq!(lines, if full { vec![line] } else { Vec::new() });
    }
}

/// Where the replies carry no levels, those read for a refusal that proves nothing decide: all that
/// Antigravity gives. Used up, the Session moves on; else the refusal ends the request.
#[test]
fn levels_read_for_a_refusal_decide_whether_it_is_the_limit() {
    for used_up in [true, false] {
        let mut it = session(&["work", "spare"]);
        if used_up {
            let level = ("work".to_owned(), Wallet::START + HOUR);
            it.wallet.levels.lock().unwrap().push(level);
        }
        it.home.refuse("work", Some(answered(429)));
        assert_eq!(it.turn("One").is_ok(), used_up);
        let line = "work reached its limit, which resets at 12:20. Going on with spare.";
        let lines = it.lines();
        assert_eq!(lines, if used_up { vec![line] } else { Vec::new() });
    }
}

/// A limit that was only remembered proves nothing: it may have been lifted early, as by a reset
/// credit. A burst on an account that the person took up again ends as any other, and so does one
/// after levels that the account's own reply took back.
#[test]
fn a_burst_on_an_account_that_answers_again_is_no_limit() {
    let mut it = session(&["work", "spare"]);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    it.lines();
    it.home.refuse("work", None);
    let work = Wallet::account("work");
    it.chat
        .select_account("home", "work", work.clone())
        .unwrap();
    for levels in [false, true] {
        if levels {
            it.wallet
                .knows("work", None, Wallet::START + 70 * HOUR, true);
            it.wallet.pass(1);
        }
        it.home.refuse("work", None);
        assert!(it.turn("Two").is_ok());
        it.home.refuse("work", Some(answered(429)));
        assert_eq!(it.turn("Three").unwrap_err(), answered(429));
        assert!(it.lines().is_empty());
    }
    // Levels read since then are a proof again.
    it.wallet.pass(1);
    it.wallet
        .knows("work", None, Wallet::START + 70 * HOUR, true);
    assert!(it.turn("Four").is_ok());
    assert_eq!(it.lines().len(), 1);
}

/// A reply takes back what was remembered as the account's limit: it is no longer passed over. That
/// of another Model says nothing about a limit of one Model alone.
#[test]
fn a_reply_takes_back_a_remembered_limit() {
    for (of_main, back) in [(false, true), (true, false)] {
        let mut it = session(&["work", "spare", "third"]);
        let until = Wallet::START + 70 * HOUR;
        (it.wallet).knows("work", of_main.then_some("main"), until, false);
        it.wallet.pass(1);
        let outgoing = it.chat.submit("One").unwrap();
        let small = AgentTurn::chosen("small".into(), Some("small".into()), None);
        let reply = outgoing.isolated(task(), Some(&small), &mut |_| {}, &Interrupt::default());
        assert!(reply.is_ok());
        it.chat.fail();
        let spare = Wallet::account("spare");
        it.chat.select_account("home", "spare", spare).unwrap();
        it.home.refuse("spare", Some(weekly(60)));
        it.home.refuse("third", Some(weekly(60)));
        assert_eq!(it.turn("Two").is_ok(), back);
        assert_eq!(
            it.went().last().unwrap(),
            if back { "work" } else { "third" }
        );
    }
}

/// An API key is billed by use: a limit never moves the Session to one, whatever else is left, and
/// one that the person put it on keeps its errors.
#[test]
fn an_api_key_is_never_moved_to_nor_from() {
    let with = |labels: &[&str]| {
        let it = session(labels);
        let mut accounts = it.wallet.accounts.lock().unwrap();
        let at = labels.iter().position(|label| *label == "key").unwrap();
        accounts[at] = Wallet::key("key");
        drop(accounts);
        it
    };
    let mut it = with(&["work", "key", "third"]);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    assert_eq!(it.went(), ["work", "third"]);
    let lines = it.lines();
    assert!(lines.len() == 1 && lines[0].ends_with("Going on with third."));
    // Without another subscription nothing is left.
    let mut it = with(&["work", "key"]);
    it.home.refuse("work", Some(weekly(70)));
    assert_eq!(it.turn("One").unwrap_err(), weekly(70));
    assert_eq!(it.went(), ["work"]);
    for refusal in [weekly(70), answered(429), answered(402)] {
        let mut it = with(&["key", "work"]);
        it.chat.accounts().wait_at_limits();
        it.chat
            .select_account("home", "key", Wallet::key("key"))
            .unwrap();
        it.home.refuse("key", Some(refusal.clone()));
        assert_eq!(it.turn("One").unwrap_err(), refusal);
        assert_eq!(it.went(), ["key"]);
        assert!(it.lines().is_empty());
    }
}

/// An API key that the person chooses in /connect is for the conversation: its paused Turn goes on
/// with it, its later requests too, and the Session stays there, while the agents wait on for a
/// subscription, which costs nothing more.
#[test]
fn a_key_chosen_during_a_pause_takes_up_the_conversation_alone() {
    let mut it = session(&["work", "spare", "key"]);
    it.wallet.accounts.lock().unwrap()[2] = Wallet::key("key");
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    it.home.refuse("spare", Some(weekly(2)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let stop = Interrupt::default();
    let main = it.sends(&outgoing, None, &stop);
    it.paused();
    let agent = AgentTurn::new("a".into());
    let beside = Interrupt::default().of_agent();
    let agent = it.sends(&outgoing, Some(&agent), &beside);
    it.waiting(2);
    let key = Wallet::key("key");
    it.chat.select_account("home", "key", key).unwrap();
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    // A tool's follow-up in the same Turn.
    let again = it.sends(&outgoing, None, &stop);
    assert!(again.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare", "key", "key"]);
    assert!(agent.recv_timeout(Duration::from_millis(50)).is_err());
    it.home.refuse("work", None);
    it.home.refuse("spare", None);
    it.wallet.pass(3 * HOUR);
    assert!(agent.recv_timeout(PROMPT).unwrap().is_ok());
    assert_ne!(it.went().last().unwrap(), "key");
    it.lines();
    assert_eq!(it.chat.selected_label("home"), Some("key"));
    // The key's own error ends the Turn that went on with it.
    it.home.refuse("key", Some(answered(401)));
    let ended = it.sends(&outgoing, None, &stop);
    let ended = ended.recv_timeout(PROMPT).unwrap();
    assert_eq!(ended.unwrap_err(), answered(401));
}

/// Two subscriptions at their limits, and a saved API key beside them.
fn used_up_beside_a_key() -> Fixture {
    let it = session(&["work", "spare", "key"]);
    it.wallet.accounts.lock().unwrap()[2] = Wallet::key("key");
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    it.home.refuse("spare", Some(weekly(2)));
    it
}

/// A page that an agent in the background reads goes out on the agent's own interrupt and is a
/// request of the agent's, as the interrupt says and no session ID: a key chosen while it waits takes up
/// neither the page nor the agent. One that the conversation reads goes on with the Turn's key.
#[test]
fn a_key_chosen_while_an_agent_reads_a_page_is_not_for_the_agent() {
    type Reads = Box<dyn FnOnce(&Outgoing) -> Result<Reply, TurnError> + Send>;
    for session_id in [Some("first"), None] {
        let mut it = used_up_beside_a_key();
        it.chat.session_id = session_id.map(str::to_owned);
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let read = |reads: Reads| {
            let (outgoing, (send, reply)) = (outgoing.clone(), mpsc::channel());
            thread::spawn(move || {
                let _ = send.send(reads(&outgoing));
            });
            reply
        };
        let turn = Interrupt::default();
        let stop = turn.clone();
        let own = read(Box::new(move |outgoing| {
            outgoing.helper("PAGE").unwrap().send(&stop)
        }));
        it.waiting(1);
        let agents = Interrupt::default().of_agent();
        let stop = agents.clone();
        let page = read(Box::new(move |outgoing| {
            outgoing.isolated(task(), None, &mut |_| {}, &stop)
        }));
        it.waiting(2);
        let key = Wallet::key("key");
        it.chat.select_account("home", "key", key).unwrap();
        assert!(own.recv_timeout(PROMPT).unwrap().is_ok());
        let main = it.sends(&outgoing, None, &turn);
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
        assert_eq!(it.went(), ["work", "spare", "key", "key"]);
        // The agent's conversation waits as its page does.
        let agent = AgentTurn::new("a".into());
        let agent = it.sends(&outgoing, Some(&agent), &agents);
        it.waiting(2);
        for waits in [page, agent] {
            assert!(waits.recv_timeout(Duration::from_millis(50)).is_err());
        }
        assert_eq!(it.went().len(), 4);
        agents.set();
    }
}

/// The key of the environment, chosen during a pause, counts as any chosen key, also one that
/// belongs to a subscription: the Turn goes on with it, its errors stay as they are, and the Session
/// stays there while an agent moves.
#[test]
fn the_environments_key_takes_up_the_conversation_as_any_key() {
    let mut plan = Wallet::account("env");
    (plan.account_id, plan.account_label, plan.revision) = (None, None, None);
    for key in [Credential::api_key("secret-env"), plan] {
        let mut it = session(&["work", "spare"]);
        it.chat.accounts().wait_at_limits();
        it.home.refuse("work", Some(weekly(3)));
        it.home.refuse("spare", Some(weekly(2)));
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let variable = ("home".to_owned(), "HOME_KEY".to_owned(), key);
        it.chat.environment.push(variable);
        let stop = Interrupt::default();
        let main = it.sends(&outgoing, None, &stop);
        it.waiting(1);
        let agent = AgentTurn::new("a".into());
        let beside = Interrupt::default().of_agent();
        let agent = it.sends(&outgoing, Some(&agent), &beside);
        it.waiting(2);
        it.chat.select_environment("home").unwrap();
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
        assert_eq!(it.went(), ["work", "spare", "env"]);
        it.home.refuse("spare", None);
        it.wallet.pass(2 * HOUR + MARGIN);
        assert!(agent.recv_timeout(PROMPT).unwrap().is_ok());
        assert_eq!(it.went()[3..], ["spare"]);
        it.lines();
        let (_, source) = it.chat.credential("home").unwrap().unwrap();
        assert_eq!(source, Source::Environment("HOME_KEY".into()));
        it.home.refuse("env", Some(weekly(70)));
        let ended = it.sends(&outgoing, None, &stop);
        let ended = ended.recv_timeout(PROMPT).unwrap();
        assert_eq!(ended.unwrap_err(), weekly(70));
    }
}

/// What the person chose during a pause is theirs and no move of the switch: with it off again, what
/// went on with that key or that account stays there, and does not go back to the used-up one.
#[test]
fn what_the_person_chose_stays_when_the_switch_is_turned_off() {
    for (chosen, watched) in [("key", false), ("spare", false), ("spare", true)] {
        let mut it = used_up_beside_a_key();
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let (turn, agents) = (Interrupt::default(), Interrupt::default().of_agent());
        // Under a watchdog each request of the agent has an interrupt of its own.
        let request = || match watched {
            true => agents.apart(),
            false => agents.clone(),
        };
        let main = it.sends(&outgoing, None, &turn);
        it.waiting(1);
        let own = AgentTurn::new("a".into());
        let agent = it.sends(&outgoing, Some(&own), &request());
        it.waiting(2);
        it.home.refuse("spare", None);
        it.wallet.pass(1);
        let key = match chosen {
            "key" => Wallet::key("key"),
            _ => Wallet::account("spare"),
        };
        it.chat.select_account("home", chosen, key).unwrap();
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
        // An account ends the agents' wait too, a key does not.
        if chosen == "spare" {
            assert!(agent.recv_timeout(PROMPT).unwrap().is_ok());
        }
        it.wallet.on.store(false, SeqCst);
        let again = it.sends(&outgoing, None, &turn);
        assert!(again.recv_timeout(PROMPT).unwrap().is_ok());
        assert_eq!(it.went().last().unwrap(), chosen);
        if chosen == "spare" {
            let again = it.sends(&outgoing, Some(&own), &request());
            assert!(again.recv_timeout(PROMPT).unwrap().is_ok());
            assert_eq!(it.went().last().unwrap(), chosen, "watched: {watched}");
        }
    }
}

/// An account that the person chose is left at its limit as any other, once the switch is on.
#[test]
fn a_chosen_account_is_left_at_its_limit() {
    let mut it = session(&["work", "spare", "third"]);
    it.chat.accounts().wait_at_limits();
    for (label, hours) in [("work", 3), ("spare", 2), ("third", 4)] {
        it.home.refuse(label, Some(weekly(hours)));
    }
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let turn = Interrupt::default();
    let main = it.sends(&outgoing, None, &turn);
    it.waiting(1);
    it.home.refuse("third", None);
    let third = Wallet::account("third");
    it.chat.select_account("home", "third", third).unwrap();
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    it.home.refuse("third", Some(weekly(80)));
    it.home.refuse("work", None);
    it.wallet.pass(4 * HOUR);
    for _ in 0..2 {
        let again = it.sends(&outgoing, None, &turn);
        assert!(again.recv_timeout(PROMPT).unwrap().is_ok());
    }
    let went = it.went();
    assert_eq!(went[went.len() - 4..], ["third", "third", "work", "work"]);
}

/// A personal key of OpenCode Go belongs to a subscription, so it takes part.
#[test]
fn only_what_is_billed_by_use_is_left_out() {
    let plan = Wallet::account("work");
    for provider in ["anthropic", "openai", "antigravity", "opencode-go"] {
        assert!(!plan.billed_by_use(provider), "{provider}");
        let key = Wallet::key("key").billed_by_use(provider);
        assert_eq!(key, provider != "opencode-go", "{provider}");
    }
}

/// An account whose plan is used up, and that answers on extra usage, costs money: while another is
/// free it takes nothing over, and the Session leaves it before its next request, with the line of
/// a limit. When none is free it goes on, and nothing waits.
#[test]
fn extra_usage_is_the_last_that_a_session_goes_on_with() {
    let extra = |it: &Fixture, label: &str| over_the_plan(it, label, true);
    let mut it = session(&["work", "spare", "third"]);
    it.chat.accounts().wait_at_limits();
    assert!(it.turn("One").is_ok());
    for label in ["work", "spare"] {
        extra(&it, label);
    }
    assert!(it.turn("Two").is_ok());
    assert_eq!(it.went(), ["work", "third"]);
    assert_eq!(
        it.lines(),
        ["work reached its weekly limit, which resets 30 Dec 09:20. Going on with third."]
    );
    // None is free: the first on extra usage goes on, says so, and stays there.
    it.home.refuse("third", Some(weekly(60)));
    assert!(it.turn("Three").is_ok());
    assert!(it.turn("Four").is_ok());
    assert_eq!(it.went()[2..], ["third", "work", "work"]);
    let lines = it.lines();
    let line = "Going on with work, on extra usage.";
    assert!(lines.len() == 1 && lines[0].ends_with(line), "{lines:?}");
    // One that is free again takes over from it.
    it.home.refuse("third", None);
    it.wallet.pass(61 * HOUR);
    assert!(it.turn("Five").is_ok());
    assert_eq!(it.went()[5..], ["third"]);
    assert_eq!(it.lines().len(), 1);
    // Off, nothing moves for it.
    it.wallet.on.store(false, SeqCst);
    extra(&it, "third");
    assert!(it.turn("Six").is_ok());
    assert_eq!(it.went()[6..], ["third"]);
    // Extra usage that is used up too is a limit as any other.
    let mut it = session(&["work"]);
    extra(&it, "work");
    it.home.refuse("work", Some(weekly(70)));
    assert_eq!(it.turn("One").unwrap_err(), weekly(70));
}

/// The account saved as `label` answers with its plan used up, which is `known` to be extra usage.
fn over_the_plan(it: &Fixture, label: &str, known: bool) {
    let TurnError::Answered(answer) = weekly(70) else {
        unreachable!()
    };
    let one = (label.to_owned(), answer.reached.unwrap(), known);
    it.wallet.extra.lock().unwrap().push(one);
}

/// An account that is at exactly its limit may have used the last of its plan and have no extra usage:
/// it is left as any used-up one, and going on with it for want of another says nothing of it.
#[test]
fn a_full_account_is_said_to_be_on_extra_usage_only_when_that_is_known() {
    for (known, line) in [
        (true, "Going on with work, on extra usage."),
        (false, "Going on with work."),
    ] {
        let mut it = session(&["work", "spare"]);
        it.chat.accounts().wait_at_limits();
        over_the_plan(&it, "work", known);
        assert!(it.turn("One").is_ok());
        assert_eq!(it.went(), ["spare"]);
        assert_eq!(it.lines().len(), 1);
        it.home.refuse("spare", Some(weekly(60)));
        assert!(it.turn("Two").is_ok());
        assert_eq!(it.went()[1..], ["spare", "work"]);
        let lines = it.lines();
        assert!(lines.len() == 1 && lines[0].ends_with(line), "{lines:?}");
    }
}

/// The account a person chose is tried whatever is known, extra usage too.
#[test]
fn a_chosen_account_on_extra_usage_is_used() {
    let mut it = session(&["work", "spare"]);
    let reached = Reached {
        reset: Some(Wallet::START + HOUR),
        ..Reached::default()
    };
    it.wallet
        .extra
        .lock()
        .unwrap()
        .push(("work".into(), reached, true));
    let work = Wallet::account("work");
    it.chat.select_account("home", "work", work).unwrap();
    assert!(it.turn("One").is_ok());
    assert_eq!(it.went(), ["work"]);
    assert!(it.turn("Two").is_ok());
    assert_eq!(it.went(), ["work", "spare"]);
}

/// Nothing goes to another Provider, whose account is connected too.
#[test]
fn no_request_reaches_another_provider() {
    let mut it = session(&["work"]);
    it.home.refuse("work", Some(weekly(70)));
    assert_eq!(it.turn("One").unwrap_err(), weekly(70));
    assert!(it.away.requests().is_empty());
}

/// A Provider whose account `work` refuses only once `all` requests are out on it.
struct Together {
    home: Arc<Recording>,
    all: std::sync::Barrier,
}

impl Provider for Together {
    fn id(&self) -> &str {
        self.home.id()
    }
    fn name(&self) -> &str {
        self.home.name()
    }
    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.home.connect(key)
    }
    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if key.account_label.as_deref() == Some("work") {
            self.all.wait();
        }
        self.home.stream(request, key, delta, event, interrupt)
    }
}

/// Background agents that hold the account they started on: refused at the same moment, they move
/// the Session once with one line, and one that held the account but sent nothing meanwhile goes to
/// the new one with its next request, with its own Model.
#[test]
fn agents_refused_at_the_same_moment_make_one_move() {
    let home = Recording::new("home", "Home", &["main", "small"], Some("main")).shared();
    let provider = Together {
        home: home.clone(),
        all: std::sync::Barrier::new(9),
    };
    let store = Memory::default()
        .with("home", Wallet::account("work"))
        .beside(Some(Wallet::new("home", &["work", "spare", "third"])));
    let mut chat = Chat::new(vec![Arc::new(provider)], Box::new(store));
    chat.login("home").unwrap();
    let outgoing = chat.submit("One").unwrap();
    let late = AgentTurn::chosen("late".into(), Some("small".into()), None);
    outgoing.start_agent(&late);
    home.refuse("work", Some(weekly(70)));
    let send = |agent: &AgentTurn| {
        let interrupt = Interrupt::default();
        outgoing.isolated(task(), Some(agent), &mut |_| {}, &interrupt)
    };
    thread::scope(|scope| {
        for n in 0..9 {
            let send = &send;
            scope.spawn(move || assert!(send(&AgentTurn::new(format!("a{n}"))).is_ok()));
        }
    });
    let lines = chat.follow_moves();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let went = |label: &str| {
        let secret = format!("secret-{label}");
        home.keys().iter().filter(|key| **key == secret).count()
    };
    assert_eq!((went("work"), went("spare"), went("third")), (9, 9, 0));
    assert!(send(&late).is_ok());
    assert_eq!((went("work"), went("spare")), (9, 10));
    assert_eq!(home.requests().last().unwrap().model, "small");
    // What is told of an agent names its Model, and no account.
    let told = format!("{:?}", late.ran().unwrap());
    assert!(!told.contains("spare") && !told.contains("work"), "{told}");
}

/// The short helpers and a summary of the conversation go on too.
#[test]
fn a_helper_and_a_summary_move_as_the_conversation_does() {
    let mut it = session(&["work", "spare"]);
    assert!(it.turn("One").is_ok());
    assert!(it.turn("Two").is_ok());
    let summary = it.chat.compaction("").unwrap().unwrap();
    let outgoing = it.chat.submit("Three").unwrap();
    it.home.refuse("work", Some(weekly(70)));
    let helper = outgoing.helper("PAGE").unwrap();
    assert!(helper.send(&Interrupt::default()).is_ok());
    assert!(summary.run(&mut |_| {}, &Interrupt::default()).is_ok());
    assert_eq!(it.went(), ["work", "work", "work", "spare", "spare"]);
    assert_eq!(it.lines().len(), 1);
}

/// Each account gets the conversation with its own reasoning alone, back and forth.
#[test]
fn reasoning_goes_only_to_the_account_it_came_from() {
    let mut it = session(&["work", "spare"]);
    let thought = |label: &str| Content::Thinking {
        thinking: format!("thought on {label}"),
        signature: "sig".into(),
        origin: Some(["home".into(), format!("id-{label}")]),
        took: None,
    };
    it.chat.restore(vec![
        Message::User("Earlier".into()),
        Message::AssistantBlocks(vec![thought("work"), Content::Text("From work.".into())]),
        Message::User("More".into()),
        Message::AssistantBlocks(vec![thought("spare"), Content::Text("From spare.".into())]),
    ]);
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    let sent = it.home.requests();
    let carries = |at: usize, label: &str| {
        let text = format!("{:?}", sent[at].messages);
        assert!(text.contains("From work.") && text.contains("From spare."));
        text.contains(&format!("thought on {label}"))
    };
    assert!(carries(0, "work") && !carries(0, "spare"));
    assert!(carries(1, "spare") && !carries(1, "work"));
}

/// Neither a line nor an error holds an account's identifier or its secret.
#[test]
fn a_move_tells_labels_only() {
    let mut it = session(&["work", "spare"]);
    let mut bare = Wallet::account("spare");
    bare.account_label = None;
    it.wallet.accounts.lock().unwrap()[1] = bare;
    it.home.refuse("work", Some(weekly(70)));
    it.home.refuse("spare", Some(weekly(80)));
    let error = it.turn("One").unwrap_err();
    let told = format!("{:?} {error:?}", it.lines());
    assert!(told.contains("Going on with The account."), "{told}");
    assert!(!told.contains("id-") && !told.contains("secret-"), "{told}");
}

/// An account that refuses its sign-in as it takes over is passed over for the rest of the run,
/// and the request ends with the limit when nobody waits.
#[test]
fn an_account_that_cannot_take_over_is_passed_over() {
    let unlisted = TurnError::Invalid(account_limit::GO_LACKS_MODEL.into());
    for refusal in [
        answered(401),
        answered(403),
        answered(404),
        unlisted,
        signed_out(true),
    ] {
        let mut it = session(&["work", "old", "spare"]);
        it.home.refuse("work", Some(weekly(70)));
        it.home.refuse("old", Some(refusal.clone()));
        assert!(it.turn("One").is_ok());
        assert_eq!(it.went(), ["work", "old", "spare"]);
        assert_eq!(
            it.lines()[1],
            "old could not take over, check it in /connect. Going on with spare."
        );
        it.home.refuse("spare", Some(weekly(80)));
        assert_eq!(it.turn("Two").unwrap_err(), weekly(80));
        assert_eq!(it.went()[3..], ["spare"]);

        let mut it = session(&["work", "old"]);
        it.home.refuse("work", Some(weekly(70)));
        it.home.refuse("old", Some(refusal));
        assert_eq!(it.turn("One").unwrap_err(), weekly(70));
    }
}

/// A request that is wrong itself, as with a tool's schema that the Provider cannot take, says so at
/// once, as without the switch, and says nothing about the account it was tried on: the
/// conversation goes on there.
#[test]
fn a_request_of_its_own_fault_rules_no_account_out() {
    let mut it = session(&["work", "spare", "third"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(70)));
    let wrong = TurnError::Invalid("Invalid schema for tool x.".into());
    it.home.refuse("spare", Some(wrong.clone()));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let agent = AgentTurn::new("a".into());
    let agent = it.sends(&outgoing, Some(&agent), &Interrupt::default());
    let ended = agent.recv_timeout(PROMPT).unwrap();
    assert_eq!(ended.unwrap_err(), wrong);
    assert_eq!(it.went(), ["work", "spare"]);
    it.home.refuse("spare", None);
    let main = it.sends(&outgoing, None, &Interrupt::default());
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went()[2..], ["spare"]);
    assert_eq!(it.lines().len(), 1);
}

/// The account's sign-in could not be renewed: for good when the service refused it, else because it
/// was not reached.
fn signed_out(refused: bool) -> TurnError {
    let error = Box::new(TurnError::Invalid("No sign-in.".into()));
    TurnError::SignIn { refused, error }
}

/// A sign-in that cannot be renewed for now passes its account over for a moment, not for the run:
/// it is tried again after the growing wait, while the other account waits for its reset.
#[test]
fn an_account_that_cannot_be_reached_for_now_is_tried_again() {
    let mut it = session(&["work", "spare"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(70)));
    it.home.refuse("spare", Some(signed_out(false)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let main = it.sends(&outgoing, None, &Interrupt::default());
    assert_eq!(it.paused().left, 60);
    it.wallet.pass(60 + MARGIN);
    it.sent(3);
    it.lasts(|pause| pause.left == 120);
    it.home.refuse("spare", None);
    it.wallet.pass(120 + MARGIN);
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare", "spare", "spare"]);
    assert_eq!(it.lines().len(), 1);
}

/// A pause says why the account that is due first is out: one that was not reached is not used up,
/// and the person has to know that something is down. When a limit ends sooner than the next try, the
/// limit is what counts.
#[test]
fn a_pause_tells_an_outage_and_not_used_up_accounts() {
    let offline = || TurnError::Unreachable(crate::domain::turn::Connection::Refused);
    for error in [offline(), signed_out(false)] {
        let mut it = session(&["work", "spare"]);
        it.chat.accounts().wait_at_limits();
        it.home.refuse("work", Some(weekly(70)));
        it.home.refuse("spare", Some(error));
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let main = it.sends(&outgoing, None, &Interrupt::default());
        let pause = it.paused();
        assert_eq!((pause.left, pause.unreached), (60, true));
        // It is there again, and at its limit.
        it.home.refuse("spare", Some(weekly(60)));
        it.wallet.pass(60 + MARGIN);
        it.lasts(|pause| pause.left > HOUR && !pause.unreached);
        it.home.refuse("spare", None);
        it.wallet.pass(60 * HOUR);
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    }
    let mut it = session(&["work", "spare"]);
    it.chat.accounts().wait_at_limits();
    let soon = limited(Some("five-hour"), Some(Wallet::START + 30), "limited");
    it.home.refuse("work", Some(soon));
    it.home.refuse("spare", Some(offline()));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let stop = Interrupt::default();
    let main = it.sends(&outgoing, None, &stop);
    let pause = it.paused();
    assert_eq!((pause.left, pause.unreached), (30, false));
    stop.set();
    assert!(main.recv_timeout(PROMPT).unwrap().is_err());
}

/// Without a person a request ends with what came last: that nothing was reached after the limit,
/// or the limit of the account that was tried after one that was not reached.
#[test]
fn without_a_person_an_outage_ends_the_request_in_its_own_words() {
    let offline = TurnError::Unreachable(crate::domain::turn::Connection::Refused);
    let no_sign_in = TurnError::Invalid("No sign-in.".into());
    for (error, told) in [(offline.clone(), offline), (signed_out(false), no_sign_in)] {
        let mut it = session(&["work", "spare"]);
        it.home.refuse("work", Some(weekly(70)));
        it.home.refuse("spare", Some(error.clone()));
        assert_eq!(it.turn("One").unwrap_err(), told);
        assert_eq!(it.went(), ["work", "spare"]);
        let mut it = session(&["work", "spare", "third"]);
        it.home.refuse("work", Some(weekly(70)));
        it.home.refuse("spare", Some(error));
        it.home.refuse("third", Some(weekly(80)));
        assert_eq!(it.turn("One").unwrap_err(), weekly(80));
    }
}

/// A free account takes over from one that cannot be reached for now, with a line that says so.
#[test]
fn an_account_that_cannot_be_reached_for_now_is_passed_over() {
    let mut it = session(&["work", "spare", "third"]);
    it.home.refuse("work", Some(weekly(70)));
    it.home.refuse("spare", Some(signed_out(false)));
    assert!(it.turn("One").is_ok());
    assert_eq!(it.went(), ["work", "spare", "third"]);
    let line = "spare could not be reached for now. Going on with third.";
    assert_eq!(it.lines()[1], line);
    it.home.refuse("third", Some(weekly(80)));
    assert_eq!(it.turn("Two").unwrap_err(), weekly(80));
}

/// A machine that slept through the resets has no network in the second after it woke, neither for
/// a sign-in service nor for the Provider. Nothing that waited ends for it, with several accounts
/// or with one alone.
#[test]
fn a_machine_that_wakes_without_a_network_loses_nothing_that_waits() {
    let offline = || TurnError::Unreachable(crate::domain::turn::Connection::Refused);
    for (labels, error) in [
        (&["work", "spare"][..], signed_out(false)),
        (&["work"], signed_out(false)),
        (&["work", "spare"], offline()),
        (&["work"], offline()),
    ] {
        let mut it = session(labels);
        it.chat.accounts().wait_at_limits();
        for label in labels {
            it.home.refuse(label, Some(weekly(3)));
        }
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let main = it.sends(&outgoing, None, &Interrupt::default());
        it.paused();
        let agent = AgentTurn::new("a".into());
        let agent = it.sends(&outgoing, Some(&agent), &Interrupt::default());
        it.waiting(2);
        for label in labels {
            it.home.refuse(label, Some(error.clone()));
        }
        let before = it.went().len();
        it.wallet.pass(8 * HOUR);
        it.sent(before + 1);
        // Both wait anew, and neither for the reset that passed.
        it.lasts(|pause| pause.left > 0);
        it.waiting(2);
        for label in labels {
            it.home.refuse(label, None);
        }
        it.wallet.pass(HOUR);
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok(), "{error:?}");
        assert!(agent.recv_timeout(PROMPT).unwrap().is_ok(), "{error:?}");
    }
}

/// An account that served the Session and is signed out while everything waits ends nothing that
/// another account can serve. Alone, it ends the request with the words about its sign-in.
#[test]
fn an_account_signed_out_during_a_pause_ends_nothing_that_another_serves() {
    let mut it = session(&["work", "spare"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    assert!(it.turn("One").is_ok());
    it.home.refuse("spare", Some(weekly(2)));
    let outgoing = Arc::new(it.chat.submit("Two").unwrap());
    let main = it.sends(&outgoing, None, &Interrupt::default());
    it.paused();
    it.home.refuse("spare", Some(signed_out(true)));
    it.home.refuse("work", None);
    let before = it.went().len();
    it.wallet.pass(2 * HOUR + MARGIN);
    it.sent(before + 1);
    it.wallet.pass(HOUR);
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    let line = "spare could not take over, check it in /connect. Going on with work.";
    assert_eq!(it.lines()[1], line);

    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let main = it.sends(&outgoing, None, &Interrupt::default());
    it.paused();
    it.home.refuse("work", Some(signed_out(true)));
    it.wallet.pass(8 * HOUR);
    let ended = main.recv_timeout(PROMPT).unwrap().unwrap_err();
    assert_eq!(ended, TurnError::Invalid("No sign-in.".into()));
}

/// Without a limit that it goes on from, and with the switch off, a sign-in that cannot be renewed
/// ends the request with the words it always had.
#[test]
fn a_failed_renewal_ends_a_request_that_met_no_limit() {
    for (on, refused) in [(true, false), (true, true), (false, false)] {
        let mut it = session(&["work", "spare"]);
        it.chat.accounts().wait_at_limits();
        it.wallet.on.store(on, SeqCst);
        it.home.refuse("work", Some(signed_out(refused)));
        let told = TurnError::Invalid("No sign-in.".into());
        assert_eq!(it.turn("One").unwrap_err(), told);
        assert_eq!(it.went(), ["work"]);
    }
}

/// A Provider whose account `spare` serves every Model but `main`.
struct Smaller(Arc<Recording>);

impl Provider for Smaller {
    fn id(&self) -> &str {
        self.0.id()
    }
    fn name(&self) -> &str {
        self.0.name()
    }
    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.0.connect(key)
    }
    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if key.account_label.as_deref() == Some("spare") && request.model == "main" {
            return Err(answered(403));
        }
        self.0.stream(request, key, delta, event, interrupt)
    }
}

/// A trial, and a Model that an account does not serve, belong to the account and the Model
/// together: an agent that was answered on a small Model first ends no trial of the conversation's,
/// and the account goes on serving the small one.
#[test]
fn an_account_without_the_model_is_passed_over_for_that_model_alone() {
    for labels in [&["work", "spare", "third"][..], &["work", "spare"]] {
        let home = Recording::new("home", "Home", &["main", "small"], Some("main")).shared();
        let wallet = Wallet::new("home", labels);
        let store = (Memory::default().with("home", Wallet::account("work"))).beside(Some(wallet));
        let mut chat = Chat::new(vec![Arc::new(Smaller(home.clone()))], Box::new(store));
        chat.login("home").unwrap();
        let outgoing = chat.submit("One").unwrap();
        home.refuse("work", Some(weekly(70)));
        let small = AgentTurn::chosen("small".into(), Some("small".into()), None);
        let interrupt = Interrupt::default();
        let agent = || outgoing.isolated(task(), Some(&small), &mut |_| {}, &interrupt);
        assert!(agent().is_ok());
        let ended = outgoing.run(&mut |_| {}, &interrupt);
        match labels.len() {
            3 => assert!(ended.is_ok(), "{ended:?}"),
            _ => assert_eq!(ended.unwrap_err(), answered(403)),
        }
        // Without a third account the one without the conversation's Model still serves the agent.
        assert!(agent().is_ok());
    }
}

/// A Provider that refuses by account and Model, and counts how often.
struct PerModel {
    home: Arc<Recording>,
    refuses: Mutex<Vec<(&'static str, &'static str, TurnError)>>,
    refused: std::sync::atomic::AtomicUsize,
}

impl Provider for PerModel {
    fn id(&self) -> &str {
        self.home.id()
    }
    fn name(&self) -> &str {
        self.home.name()
    }
    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.home.connect(key)
    }
    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let label = key.account_label.as_deref();
        let refuses = self.refuses.lock().unwrap().clone();
        let mut refuses = refuses.into_iter();
        if let Some((_, _, error)) =
            refuses.find(|(at, model, _)| label == Some(*at) && request.model == *model)
        {
            self.refused.fetch_add(1, SeqCst);
            return Err(error);
        }
        self.home.stream(request, key, delta, event, interrupt)
    }
}

/// A Session on `accounts` whose conversation runs on `main` and an agent on `small`.
struct TwoModels {
    chat: Chat,
    provider: Arc<PerModel>,
    wallet: Arc<Wallet>,
}

impl TwoModels {
    fn on(accounts: &[&str], refuses: Vec<(&'static str, &'static str, TurnError)>) -> Self {
        let home = Recording::new("home", "Home", &["main", "small"], Some("main")).shared();
        let provider = Arc::new(PerModel {
            home,
            refuses: Mutex::new(refuses),
            refused: Default::default(),
        });
        let wallet = Wallet::new("home", accounts);
        let store = Memory::default()
            .with("home", Wallet::account(accounts[0]))
            .beside(Some(wallet.clone()));
        let mut chat = Chat::new(vec![provider.clone()], Box::new(store));
        chat.login("home").unwrap();
        chat.accounts().wait_at_limits();
        Self {
            chat,
            provider,
            wallet,
        }
    }

    /// One request of the conversation and one of the agent, and the lines they gave.
    fn round(&mut self) -> Vec<String> {
        let outgoing = self.chat.submit("Go").unwrap();
        let stop = Interrupt::default();
        let reply = outgoing.run(&mut |_| {}, &stop).unwrap();
        let small = AgentTurn::chosen("small".into(), Some("small".into()), None);
        let agent = outgoing.isolated(task(), Some(&small), &mut |_| {}, &stop);
        assert!(agent.is_ok(), "{agent:?}");
        self.chat.finish(&reply.text);
        let lines = self.chat.follow_moves().into_iter();
        lines.map(|(_, line)| line).collect()
    }

    /// The accounts that answered `model` since the last look.
    fn answered(&self, model: &str) -> Vec<String> {
        let home = &self.provider.home;
        let sent = home.requests().into_iter().zip(home.keys());
        sent.filter(|(request, _)| request.model == model)
            .map(|(_, key)| key.trim_start_matches("secret-").to_owned())
            .collect()
    }
}

/// A refusal that is one Model's alone lends that Model another account: the Session stays where it
/// is, each Model goes on on its own account without asking the one that refuses it, and one line
/// tells of it.
#[test]
fn a_refusal_of_one_model_lends_it_an_account_and_moves_no_session() {
    let of = |window| limited(Some(window), Some(Wallet::START + 70 * HOUR), "limited");
    let sonnet = || ("work", "small", of("weekly Sonnet"));
    for (refuses, extra) in [
        (vec![sonnet()], true),
        (vec![sonnet(), ("spare", "main", of("weekly Opus"))], false),
        (vec![sonnet(), ("spare", "main", answered(403))], false),
        (vec![("work", "small", of("weekly Sonnet"))], false),
    ] {
        let mut it = TwoModels::on(&["work", "spare"], refuses);
        if extra {
            let reached = Reached {
                window: Some("five-hour"),
                reset: Some(Wallet::START + 5 * HOUR),
                at: Some("at 16:20".into()),
            };
            let one = ("spare".to_owned(), reached, true);
            it.wallet.extra.lock().unwrap().push(one);
        }
        let lines: Vec<String> = (0..10).flat_map(|_| it.round()).collect();
        let on = if extra { ", on extra usage" } else { "" };
        let line = "work reached its weekly Sonnet limit, which resets 30 Dec 09:20.";
        assert_eq!(lines, [format!("{line} Going on with spare{on}.")]);
        assert_eq!(it.provider.refused.load(SeqCst), 1);
        assert_eq!(it.answered("main"), ["work"; 10]);
        assert_eq!(it.answered("small"), ["spare"; 10]);
        assert_eq!(it.chat.selected_label("home"), None);
    }
}

/// The account lent to a Model is left at its own limit for the next one, by every request that was
/// refused there, and the Session still stays. Once the Session leaves its account, the Model goes
/// with it; an account that is gone is lent no more.
#[test]
fn a_lent_account_is_left_at_its_limit_without_the_session() {
    let sonnet = limited(
        Some("weekly Sonnet"),
        Some(Wallet::START + 70 * HOUR),
        "limited",
    );
    let mut it = TwoModels::on(
        &["work", "spare", "third", "fourth"],
        vec![("work", "small", sonnet)],
    );
    assert_eq!(it.round().len(), 1);
    let refuse = |it: &TwoModels, label, models: &[&'static str], hours| {
        let refuses = models.iter().map(|model| (label, *model, weekly(hours)));
        it.provider.refuses.lock().unwrap().extend(refuses);
    };
    refuse(&it, "spare", &["main", "small"], 60);
    let outgoing = it.chat.submit("Go").unwrap();
    thread::scope(|scope| {
        for n in 0..4 {
            let outgoing = &outgoing;
            scope.spawn(move || {
                let agent = AgentTurn::chosen(format!("a{n}"), Some("small".into()), None);
                let stop = Interrupt::default();
                let reply = outgoing.isolated(task(), Some(&agent), &mut |_| {}, &stop);
                assert!(reply.is_ok(), "{reply:?}");
            });
        }
    });
    it.chat.fail();
    let line = "spare reached its weekly limit, which resets 29 Dec 23:20. Going on with third.";
    assert_eq!(it.round(), [line]);
    assert_eq!(it.answered("main"), ["work", "work"]);
    assert_eq!(it.answered("small")[1..], ["third"; 5]);
    // The one lent is signed out: the Model is lent the next one, which the line told already.
    it.wallet.accounts.lock().unwrap().remove(2);
    assert!(it.round().is_empty());
    assert_eq!(it.answered("small")[6..], ["fourth"]);
    // The Session's own account is used up: all goes on together.
    refuse(&it, "work", &["main"], 50);
    assert_eq!(it.round().len(), 1);
    assert_eq!(it.chat.selected_label("home"), Some("fourth"));
    assert_eq!(it.answered("main")[3..], ["fourth"]);
    assert_eq!(it.answered("small")[7..], ["fourth"]);
}

/// An agent that is still at work on the account the person left by hand meets the limit of that one:
/// its Model alone goes on elsewhere, and the Session stays on the account the person chose, although
/// that one does not serve the agent's Model. Once that one is used up itself, the Session moves.
#[test]
fn the_limit_of_an_account_the_person_left_moves_no_session() {
    let sonnet = limited(
        Some("weekly Sonnet"),
        Some(Wallet::START + 70 * HOUR),
        "limited",
    );
    let mut it = TwoModels::on(
        &["work", "third", "spare"],
        vec![("third", "small", sonnet)],
    );
    let old = it.chat.submit("Go").unwrap();
    it.chat.finish("Gone.");
    (it.chat)
        .select_account("home", "third", Wallet::account("third"))
        .unwrap();
    assert_eq!(it.round().len(), 1);
    let refuse = |it: &TwoModels, label, hours| {
        let refuses = ["small", "main"].map(|model| (label, model, weekly(hours)));
        it.provider.refuses.lock().unwrap().extend(refuses);
    };
    refuse(&it, "work", 60);
    let agent = AgentTurn::chosen("old".into(), Some("small".into()), None);
    for _ in 0..2 {
        let sent = old.isolated(task(), Some(&agent), &mut |_| {}, &Interrupt::default());
        assert!(sent.is_ok(), "{sent:?}");
    }
    let line = "work reached its weekly limit, which resets 29 Dec 23:20. Going on with spare.";
    assert_eq!(it.round(), [line]);
    assert_eq!(it.chat.selected_label("home"), Some("third"));
    assert_eq!(it.answered("main"), ["third"; 2]);
    assert_eq!(it.answered("small"), ["spare"; 4]);
    refuse(&it, "third", 50);
    assert_eq!(it.round().len(), 1);
    assert_eq!(it.chat.selected_label("home"), Some("spare"));
}

/// Without a person nothing waits: the run ends with the error.
#[test]
fn without_a_person_the_request_ends_when_all_accounts_are_used_up() {
    let mut it = session(&["work", "spare"]);
    it.home.refuse("work", Some(weekly(70)));
    it.home.refuse("spare", Some(weekly(80)));
    assert_eq!(it.turn("One").unwrap_err(), weekly(80));
    assert_eq!(it.went(), ["work", "spare"]);
}

/// When all are used up the Turn and the agents wait for the earliest reset, by a clock that may
/// have gone on while the machine slept, and go on by themselves on the account that resets first.
#[test]
fn a_pause_ends_at_the_earliest_reset() {
    let mut it = session(&["work", "spare"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(70)));
    it.home.refuse("spare", Some(weekly(2)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let (turn, agents) = (Interrupt::default(), Interrupt::default());
    let main = it.sends(&outgoing, None, &turn);
    it.paused();
    let agent = AgentTurn::new("a".into());
    let agent = it.sends(&outgoing, Some(&agent), &agents);
    it.waiting(2);
    let expected = Pause {
        provider: "Home".into(),
        at: "at 13:20".into(),
        left: 2 * HOUR,
        alone: false,
        unreached: false,
    };
    assert_eq!(it.chat.accounts().pause(Some(&turn)), Some(expected));
    assert!(it.chat.accounts().pause(Some(&agents)).is_some());
    assert_eq!(it.chat.accounts().pause(Some(&Interrupt::default())), None);
    // The agent joined the pause without asking an account that is known to refuse.
    assert_eq!(it.went(), ["work", "spare"]);
    it.home.refuse("spare", None);
    it.wallet.pass(2 * HOUR);
    assert!(main.recv_timeout(Duration::from_millis(100)).is_err());
    it.wallet.pass(MARGIN);
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert!(agent.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare", "spare", "spare"]);
    assert_eq!(it.chat.accounts().pause(None), None);
    assert_eq!(it.lines().len(), 1);
}

/// However many requests wait, for whatever Models, one of them looks at what is saved at a time.
/// While it reads, the state of the pause is there for a frame of the shell.
#[test]
fn one_look_serves_all_that_wait() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let stop = Interrupt::default();
    let agents: Vec<_> = (0..10)
        .map(|n| {
            let model = if n % 2 == 0 { "main" } else { "small" };
            let agent = AgentTurn::chosen(format!("a{n}"), Some(model.into()), None);
            it.sends(&outgoing, Some(&agent), &stop)
        })
        .collect();
    it.waiting(10);
    let read = || u128::from(it.wallet.read.load(SeqCst));
    let (before, began) = (read(), Instant::now());
    thread::sleep(Duration::from_millis(400));
    let looks = read() - before;
    let most = began.elapsed().as_millis() / LOOK.as_millis() + 1;
    assert!((1..=most).contains(&looks), "{looks} looks, at most {most}");
    let reading = it.wallet.limits.lock().unwrap();
    thread::sleep(Duration::from_millis(100));
    let (accounts, (tell, told)) = (it.chat.accounts().clone(), mpsc::channel());
    thread::spawn(move || tell.send(accounts.pause(None).is_some()));
    assert_eq!(told.recv_timeout(PROMPT), Ok(true));
    drop(reading);
    stop.set();
    for agent in agents {
        assert!(agent.recv_timeout(PROMPT).unwrap().is_err());
    }
}

/// With one account alone the switch gives the pause.
#[test]
fn one_account_alone_waits_for_its_own_reset() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let main = it.sends(&outgoing, None, &Interrupt::default());
    let pause = it.paused();
    assert_eq!((pause.at.as_str(), pause.alone), ("at 14:20", true));
    it.home.refuse("work", None);
    it.wallet.pass(3 * HOUR + MARGIN);
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert!(it.lines().is_empty());
}

/// A short request whose reply nothing needs, such as a title's or a progress line's, ends instead
/// of waiting, and asks no account that is known to refuse while others wait. A page's does wait.
#[test]
fn a_request_nothing_needs_does_not_wait() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let title = |outgoing: &Outgoing| {
        let helper = outgoing.helper_for("title", "NAME IT").unwrap();
        helper.send(&Interrupt::default()).unwrap_err()
    };
    assert_eq!(title(&outgoing), weekly(3));
    assert_eq!(it.chat.accounts().pause(None), None);
    let stop = Interrupt::default();
    let main = it.sends(&outgoing, None, &stop);
    it.paused();
    assert_eq!(it.went().len(), 2);
    assert_eq!(title(&outgoing), weekly(3));
    let agent = AgentTurn::new("a".into());
    let bounds = Bounds {
        effort: "low",
        max_output: 32,
        attempts: 2,
    };
    let brief = outgoing.brief(task(), None, &agent, bounds, &mut |_| {}, &stop);
    assert_eq!(brief.unwrap_err(), weekly(3));
    assert_eq!(it.went().len(), 2);
    let page = {
        let (outgoing, stop) = (outgoing.clone(), stop.clone());
        thread::spawn(move || outgoing.helper("PAGE").unwrap().send(&stop).unwrap_err())
    };
    it.waiting(2);
    stop.set();
    assert_eq!(page.join().unwrap(), TurnError::Interrupted);
    assert!(main.recv_timeout(PROMPT).unwrap().is_err());
}

/// A Combo keeps its own rules with the switch on: it moves by its order alone, its sub-agents stay
/// on the target that answers the Turn, and nothing in it waits.
#[test]
fn a_combo_keeps_its_own_rules() {
    let mut it = session(&["work", "spare", "third"]);
    it.chat.accounts().wait_at_limits();
    let settings = serde_json::json!({"combos": {"team": {"strategy": "priority", "targets": [
        {"provider": "home", "account": "id-third", "model": "main"},
        {"provider": "home", "account": "id-work", "model": "main"},
    ]}}});
    let combo = crate::application::combo::parse_combos(&settings).unwrap();
    let keys = ["third", "work"].map(Wallet::account).to_vec();
    (it.chat.select_combo(combo["team"].clone(), keys)).unwrap();
    it.home.refuse("third", Some(weekly(70)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let interrupt = Interrupt::default();
    let main = it.sends(&outgoing, None, &interrupt);
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["third", "work"]);
    it.home.refuse("work", Some(weekly(80)));
    let agent = AgentTurn::new("a".into());
    let agent = it.sends(&outgoing, Some(&agent), &interrupt);
    assert_eq!(agent.recv_timeout(PROMPT).unwrap().unwrap_err(), weekly(80));
    let main = it.sends(&outgoing, None, &interrupt);
    assert_eq!(main.recv_timeout(PROMPT).unwrap().unwrap_err(), weekly(80));
    assert_eq!(it.went(), ["third", "work", "work", "work"]);
    assert!(it.lines().is_empty());
}

/// A Combo that meets the weekly limit of one Model family passes the account over for all Models,
/// as it always did, and leaves what the switch needs to tell which family it was.
#[test]
fn a_combo_tells_the_switch_which_family_a_limit_is_of() {
    let home = Recording::new("home", "Home", &["main"], Some("main")).shared();
    let store = Memory::default().with("home", Wallet::account("work"));
    let limits = store.combo_limits().unwrap();
    let mut chat = Chat::new(vec![home.clone()], Box::new(store));
    let settings = serde_json::json!({"combos": {"team": {"strategy": "priority", "targets": [
        {"provider": "home", "account": "id-third", "model": "main"},
        {"provider": "home", "account": "id-work", "model": "main"},
    ]}}});
    let combo = crate::application::combo::parse_combos(&settings).unwrap();
    let keys = ["third", "work"].map(Wallet::account).to_vec();
    chat.select_combo(combo["team"].clone(), keys).unwrap();
    let reset = crate::adapters::output::process::unix_now() + HOUR;
    let TurnError::Answered(mut answer) = limited(Some("weekly Opus"), Some(reset), "limited")
    else {
        unreachable!()
    };
    answer.limit = Some(crate::domain::turn::Limit {
        claim: "seven_day_opus".into(),
        reset: Some(reset),
    });
    home.refuse("third", Some(TurnError::Answered(answer)));
    let outgoing = chat.submit("One").unwrap();
    let reply = outgoing.run(&mut |_| {}, &Interrupt::default());
    assert!(reply.is_ok());
    assert_eq!(home.keys(), ["secret-third", "secret-work"]);
    let third = Wallet::account("third");
    assert!(limits.blocked("home", &third, "claude-sonnet-5"));
    assert!(limits.known("home", &third, "claude-sonnet-5").is_empty());
    assert_eq!(limits.known("home", &third, "claude-opus-4-8").len(), 1);
}

/// A sub-agent that a yes let go to another Provider (ADR 0100) moves among that Provider's
/// accounts by its switch, and sends nothing more once the yes has ended, a pause included. The
/// conversation's own Provider gets none of it.
#[test]
fn a_sub_agent_on_another_provider_moves_only_there_and_under_its_yes() {
    let home = Recording::new("home", "Home", &["main"], Some("main")).shared();
    let away = Recording::new("away", "Away", &["far"], None).shared();
    let wallet = Wallet::new("away", &["work", "spare"]);
    let store = Memory::default()
        .with("home", Credential::api_key("home-secret"))
        .with("away", Wallet::account("work"))
        .beside(Some(wallet.clone()));
    let mut chat = Chat::new(vec![home.clone(), away.clone()], Box::new(store));
    chat.set_session_id("first");
    chat.login("home").unwrap();
    chat.login("away").unwrap();
    chat.accounts().wait_at_limits();
    let outgoing = Arc::new(chat.submit("One").unwrap());
    let models = chat.agent_models(&outgoing, |_| "REFUSED".into(), true);
    let picked = models("away::far").unwrap();
    let agent = AgentTurn::chosen("a".into(), Some(picked.id), None).toward(picked.to);
    let to = agent.to().unwrap().clone();
    let route = {
        let (elsewhere, to) = (chat.elsewhere().clone(), to.clone());
        thread::spawn(move || {
            elsewhere.reach(&to, Default::default(), Default::default(), &|| false)
        })
    };
    assert!(comes(|| chat.elsewhere().question().is_some()));
    let release = chat.elsewhere().question().unwrap();
    chat.answer_elsewhere(&release, true);
    agent.go(route.join().unwrap().ok().unwrap());
    let send = |stop: &Interrupt| outgoing.isolated(task(), Some(&agent), &mut |_| {}, stop);
    let stop = Interrupt::default();
    away.refuse("work", Some(weekly(70)));
    assert!(send(&stop).is_ok());
    assert_eq!(away.keys(), ["secret-work", "secret-spare"]);
    away.refuse("spare", Some(weekly(80)));
    let ended = thread::scope(|scope| {
        let waits = scope.spawn(|| send(&stop));
        if !comes(|| chat.accounts().pause(None).is_some()) {
            stop.set();
        }
        chat.elsewhere().end(Some("away"));
        waits.join().unwrap().unwrap_err()
    });
    let TurnError::Failed(ended) = ended else {
        panic!("{ended:?}")
    };
    assert!(ended.contains("consent"), "{ended}");
    assert_eq!(away.keys().len(), 3);
    assert!(home.requests().is_empty());
}

/// An interrupt ends the wait of its own request alone, at once.
#[test]
fn an_interrupt_ends_its_own_wait() {
    let mut it = session(&["work"]);
    it.chat.accounts().wait_at_limits();
    it.home.refuse("work", Some(weekly(3)));
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let (turn, other) = (Interrupt::default(), Interrupt::default());
    let main = it.sends(&outgoing, None, &turn);
    it.paused();
    let agent = AgentTurn::new("a".into());
    let agent = it.sends(&outgoing, Some(&agent), &other);
    it.waiting(2);
    turn.set();
    let ended = main.recv_timeout(PROMPT).unwrap();
    assert_eq!(ended.unwrap_err(), TurnError::Interrupted);
    assert_eq!(it.chat.accounts().pause(Some(&turn)), None);
    assert!(it.chat.accounts().pause(Some(&other)).is_some());
    other.set();
    let ended = agent.recv_timeout(PROMPT).unwrap();
    assert_eq!(ended.unwrap_err(), TurnError::Interrupted);
}

/// An account that is signed in, or that the person chooses, ends the wait, also one whose limit is
/// remembered. Turning the switch off ends it with the error.
#[test]
fn another_account_or_the_switch_ends_a_pause() {
    let waits = || {
        let mut it = session(&["work", "spare"]);
        it.chat.accounts().wait_at_limits();
        it.home.refuse("work", Some(weekly(3)));
        it.home.refuse("spare", Some(weekly(4)));
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let main = it.sends(&outgoing, None, &Interrupt::default());
        it.paused();
        (it, main)
    };
    let (mut it, main) = waits();
    (it.wallet.accounts.lock().unwrap()).push(Wallet::account("new"));
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare", "new"]);
    assert_eq!(it.lines().len(), 2);

    let (mut it, main) = waits();
    it.home.refuse("work", None);
    let work = Wallet::account("work");
    it.chat.select_account("home", "work", work).unwrap();
    assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    assert_eq!(it.went(), ["work", "spare", "work"]);
    it.lines();
    assert_eq!(it.chat.selected_label("home"), Some("work"));

    let (it, main) = waits();
    it.wallet.on.store(false, SeqCst);
    assert_eq!(main.recv_timeout(PROMPT).unwrap().unwrap_err(), weekly(4));
}

/// A reset that is missing or proves wrong leads to one more try after each longer wait, however
/// many requests wait.
#[test]
fn a_wrong_or_missing_reset_is_tried_again_after_a_growing_wait() {
    for reset in [None, Some(Wallet::START - 1), Some(Wallet::START + 60)] {
        let mut it = session(&["work"]);
        it.chat.accounts().wait_at_limits();
        it.home
            .refuse("work", Some(limited(None, reset, "limited")));
        let outgoing = Arc::new(it.chat.submit("One").unwrap());
        let main = it.sends(&outgoing, None, &Interrupt::default());
        it.paused();
        for (tries, wait) in [(2, 60), (3, 120), (4, 240)] {
            let wait = match reset {
                // The first one is believed, so each later wait is one step behind.
                Some(at) if at > Wallet::START && tries > 2 => wait / 2,
                _ => wait,
            };
            it.wallet.pass(wait - 1);
            thread::sleep(Duration::from_millis(40));
            assert_eq!(it.went().len(), tries - 1, "{reset:?}, before {wait} s");
            it.wallet.pass(1 + MARGIN);
            it.sent(tries);
            it.paused();
        }
        it.home.refuse("work", None);
        it.wallet.pass(HOUR);
        assert!(main.recv_timeout(PROMPT).unwrap().is_ok());
    }
}

/// A long reply that began before the account reached its limit does not take back what a refusal
/// said meanwhile.
#[test]
fn a_reply_that_began_before_a_refusal_lifts_no_limit() {
    let it = session(&["work"]);
    let accounts = it.chat.accounts();
    let work = Wallet::account("work");
    let at = place("home", &work).unwrap();
    let refuses = || accounts.state().refuses(&at, &work, "main", Wallet::START);
    let began = Instant::now();
    let why = Why::Limit(Reached::default());
    thread::sleep(Duration::from_millis(5));
    accounts.note(&*it.wallet, "home", &work, "main", &why, Instant::now());
    accounts.answered("home", &work, "main", began, Wallet::START);
    assert!(refuses().is_some());
    thread::sleep(Duration::from_millis(5));
    accounts.answered("home", &work, "main", Instant::now(), Wallet::START);
    assert_eq!(refuses(), None);
}

/// A person's choice of another account leaves alone what works on the one before, and the next
/// limit takes up the chosen one.
#[test]
fn a_chosen_account_pulls_no_working_agent_along() {
    let mut it = session(&["work", "spare", "third"]);
    let outgoing = Arc::new(it.chat.submit("One").unwrap());
    let agent = AgentTurn::new("a".into());
    let sends = |it: &Fixture| {
        let reply = it.sends(&outgoing, Some(&agent), &Interrupt::default());
        assert!(reply.recv_timeout(PROMPT).unwrap().is_ok());
    };
    sends(&it);
    let third = Wallet::account("third");
    it.chat.select_account("home", "third", third).unwrap();
    sends(&it);
    assert_eq!(it.went(), ["work", "work"]);
    it.home.refuse("work", Some(weekly(70)));
    sends(&it);
    assert_eq!(it.went(), ["work", "work", "work", "third"]);
    assert_eq!(it.lines().len(), 1);
    assert_eq!(it.chat.selected_label("home"), Some("third"));
}

/// A client that asks for no lines is told each as it happens.
#[test]
fn a_moves_line_is_told_as_it_happens() {
    let mut it = session(&["work", "spare"]);
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    (it.chat.accounts()).tell_moves(move |line| kept.lock().unwrap().push(line.to_owned()));
    it.home.refuse("work", Some(weekly(70)));
    assert!(it.turn("One").is_ok());
    assert_eq!(told.lock().unwrap().len(), 1);
}
