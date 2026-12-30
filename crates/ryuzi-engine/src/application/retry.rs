//! Sending one request of a Turn with ADR 0009's retries (ADR 0040): the request is sent again,
//! to the same destination, while the retry rules allow, each wait announced first and cut short
//! by an interrupt or by the end of what the request goes out on.

use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::domain::retry::{self, Decision, Retries};
pub use crate::domain::retry::{Policy, Retrying};
use crate::domain::turn::{Reply, TurnError};

/// Whether a request is streamed, as every attempt is until the last resort without streaming.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streaming {
    On,
    Off,
}

/// Sends a request with `exchange` and, while it fails before any response content and the retry
/// rules allow, sends it again after the rules' wait. Each wait is announced to `retrying` first,
/// a wait over a minute again every 30 s with the time left. A wait that [`Interrupt::wake`] ends
/// is followed by the next attempt at once. An interrupt during a wait ends it, and the Turn, before
/// any further request, and so does the end of what the request goes out on
/// ([`Interrupt::while_open`]), which is asked before each one.
pub fn send<T>(
    interrupt: &Interrupt,
    exchange: &mut dyn FnMut(Streaming) -> Result<T, TurnError>,
    retrying: &mut dyn FnMut(&Retrying),
) -> Result<T, TurnError> {
    send_with(
        interrupt,
        &mut |streaming, _| exchange(streaming),
        retrying,
        |due, woken| interrupt.sleep_between_tries(due, woken),
    )
}

/// The exchange selects the retry policy for the phase that failed. `wait` is given the time to
/// wait for and how often the run had been woken before the wait.
pub fn send_with<T>(
    interrupt: &Interrupt,
    exchange: &mut dyn FnMut(Streaming, &mut Policy) -> Result<T, TurnError>,
    retrying: &mut dyn FnMut(&Retrying),
    mut wait: impl FnMut(Instant, u64) -> bool,
) -> Result<T, TurnError> {
    let mut retries = Retries::default();
    let mut random = random;
    let mut exchange = |streaming, policy: &mut Policy| {
        interrupt.goes()?;
        if let Some(turn) = interrupt.turn() {
            turn.sent.fetch_add(1, Ordering::Relaxed);
        }
        exchange(streaming, policy)
    };
    loop {
        let error = match exchange(Streaming::On, &mut retries.policy) {
            Ok(reply) => return Ok(reply),
            Err(_) if interrupt.is_set() => return Err(TurnError::Interrupted),
            Err(error) => error,
        };
        if interrupt.spent() {
            return Err(error);
        }
        match retries.after(error.clone(), &mut random) {
            Decision::Stop(error) => return Err(error),
            Decision::Resend => {}
            Decision::Unstreamed => {
                return exchange(Streaming::Off, &mut retries.policy).map_err(
                    |error| match interrupt.is_set() {
                        true => TurnError::Interrupted,
                        false => error,
                    },
                )
            }
            Decision::Retry {
                attempt,
                max_retries,
                delay,
            } => {
                let due = Instant::now() + delay;
                let announced = retry::announcements(delay);
                let woken = interrupt.woken();
                for (at, left) in announced.iter().enumerate() {
                    retrying(&Retrying {
                        attempt,
                        max_retries,
                        delay: *left,
                        error: error.clone(),
                    });
                    // Until the next announcement's time left, or the end of the wait.
                    let next = announced.get(at + 1).copied().unwrap_or_default();
                    if wait(due - next, woken) {
                        return Err(interrupt.goes().err().unwrap_or(TurnError::Interrupted));
                    }
                    if interrupt.woken() != woken {
                        break;
                    }
                }
            }
        }
    }
}

/// A number in [0, 1), from the standard library's randomly keyed hasher.
fn random() -> f64 {
    let bits = RandomState::new().hash_one(Instant::now());
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

/// The user's interrupt of a running Turn, shared by whoever waits or reads for it: once set, it
/// stays set, wakes every wait and closes the connection being read.
#[derive(Clone, Default)]
pub struct Interrupt(
    Arc<Shared>,
    Option<Arc<RequestTurn>>,
    Option<Open>,
    Option<Alive>,
    /// Nothing needs the reply ([`Interrupt::unneeded`]).
    bool,
    Option<WaitedFor>,
    /// The interrupt of the run that the request was set apart from ([`Interrupt::apart`]).
    Option<Arc<Interrupt>>,
    /// How often [`Interrupt::wake`] was called, of a run that can be woken.
    Option<Arc<AtomicU64>>,
);

/// Whether what a request goes out on is still open, and if not why.
type Open = Arc<dyn Fn() -> Result<(), TurnError> + Send + Sync>;

/// Tells who watches over a request's silence that it waits on purpose.
type Alive = Arc<dyn Fn() + Send + Sync>;

/// The interrupt of the Turn or the sub-agent that waits for what this one stops, while it does.
type WaitedFor = Arc<dyn Fn() -> Option<Interrupt> + Send + Sync>;

/// How often a request that waits to be sent again asks [`Interrupt::while_open`]'s question and
/// looks whether it was woken.
const STEP: Duration = Duration::from_millis(50);

/// Shared by retries and tool continuations of one submission. The interrupt
/// itself can outlive the submission (for example, in record input mode).
pub struct RequestTurn {
    pub session_id: String,
    pub(crate) parent_session_id: Option<String>,
    pub(crate) helper: bool,
    /// Its requests ask for their replies whole, not streamed, where the Provider can.
    pub(crate) whole: bool,
    pub started: std::time::SystemTime,
    account: Mutex<Option<AccountTurn>>,
    /// The effort a sub-agent's requests ask for in place of the Model's level in force.
    pub(crate) effort: Option<String>,
    /// Whether they carry just that level, which was told of them, whatever is in force.
    settled: bool,
    /// The bounds of a short helper request ([`RequestTurn::bounded`]).
    bounds: Option<Bounds>,
    /// How many requests went out in it.
    sent: AtomicU32,
}

/// What a short helper request may cost, in place of what its Model's settings allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The effort it asks for, where the Model has that level.
    pub effort: &'static str,
    /// The most tokens its reply may have.
    pub max_output: u64,
    /// The most times it is sent. Nothing follows its reply up.
    pub attempts: u32,
}

struct AccountTurn {
    owner: String,
    id: String,
    state: Option<String>,
}

impl RequestTurn {
    pub fn new(session_id: String) -> Self {
        Self {
            session_id,
            parent_session_id: None,
            helper: false,
            whole: false,
            started: std::time::SystemTime::now(),
            account: Mutex::default(),
            effort: None,
            settled: false,
            bounds: None,
            sent: AtomicU32::new(0),
        }
    }

    /// This turn as a short helper's, whose requests keep to `bounds`.
    pub(crate) fn bounded(self, bounds: Bounds) -> Self {
        Self {
            effort: Some(bounds.effort.to_owned()),
            bounds: Some(bounds),
            ..self
        }
    }

    /// This turn, its requests asking for `effort` when given.
    pub(crate) fn asking(self, effort: Option<String>) -> Self {
        Self { effort, ..self }
    }

    /// This turn, its requests carrying the level `effort`, or none for [`NO_EFFORT`], which was
    /// told of them and which the Provider sends for it.
    ///
    /// [`NO_EFFORT`]: super::chat::NO_EFFORT
    pub(crate) fn settled(self, effort: String) -> Self {
        Self {
            effort: Some(effort),
            settled: true,
            ..self
        }
    }

    pub(crate) fn child(parent: &str, role: &str) -> Self {
        Self {
            parent_session_id: (!parent.is_empty()).then(|| parent.to_owned()),
            helper: true,
            ..Self::new(format!("{parent}:{role}"))
        }
    }

    /// A change of account or Model starts a fresh turn at the new destination.
    pub fn for_account(
        &self,
        owner: String,
        new_id: impl FnOnce() -> String,
    ) -> (String, Option<String>) {
        let mut account = self.account.lock().unwrap();
        if account.as_ref().is_some_and(|a| a.owner != owner) {
            *account = None;
        }
        let turn = account.get_or_insert_with(|| AccountTurn {
            owner,
            id: new_id(),
            state: None,
        });
        (turn.id.clone(), turn.state.clone())
    }

    pub fn remember_state(&self, id: &str, state: &str) {
        let mut account = self.account.lock().unwrap();
        if let Some(turn) = account.as_mut().filter(|a| a.id == id) {
            // The first routing value stays fixed through retries and tool steps.
            turn.state.get_or_insert_with(|| state.to_owned());
        }
    }

    pub fn discard_state(&self) {
        *self.account.lock().unwrap() = None;
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    woken: Condvar,
}

#[derive(Default)]
struct State {
    set: bool,
    /// Closes the connection of the request in flight, if one is registered.
    close: Option<Box<dyn FnOnce() + Send>>,
}

impl Interrupt {
    pub fn for_turn(&self, turn: Option<Arc<RequestTurn>>) -> Self {
        Self {
            1: turn,
            ..self.clone()
        }
    }

    /// This interrupt for a request whose reply nothing needs, as a progress line's: it does not
    /// wait while all accounts are used up (ADR 0101).
    pub(crate) fn unneeded(&self) -> Self {
        Self {
            4: true,
            ..self.clone()
        }
    }

    /// Whether something needs the reply, so that the request may wait for an account.
    pub(crate) fn is_needed(&self) -> bool {
        !self.4 && self.bounds().is_none()
    }

    /// This interrupt for a request that somebody gives up once it is silent for long: `alive` is
    /// called while it waits for an account.
    pub(crate) fn watched_by(&self, alive: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            3: Some(Arc::new(alive)),
            ..self.clone()
        }
    }

    /// The request waits for an account, which is no silence of its reply.
    pub(crate) fn alive(&self) {
        if let Some(alive) = &self.3 {
            alive();
        }
    }

    /// Whether `other` interrupts the same Turn.
    pub(crate) fn is_same(&self, other: &Interrupt) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// This interrupt for the run of a sub-agent that something waits for: `waits` gives the
    /// interrupt of that Turn or sub-agent, as long as it does.
    pub(crate) fn waited_for(
        &self,
        waits: impl Fn() -> Option<Interrupt> + Send + Sync + 'static,
    ) -> Self {
        Self {
            5: Some(Arc::new(waits)),
            ..self.clone()
        }
    }

    /// Whether what this interrupts is `turn`, or something that `turn` waits for by itself or
    /// through others.
    pub(crate) fn is_of(&self, turn: &Interrupt) -> bool {
        let waits = || self.5.as_ref().and_then(|waits| waits());
        let run = self.6.as_ref();
        self.is_same(turn)
            || run.is_some_and(|run| run.is_same(turn))
            || waits().is_some_and(|by| by.is_of(turn))
    }

    /// The interrupt of the run that this request is of.
    pub(crate) fn of_run(&self) -> Interrupt {
        self.6.as_deref().unwrap_or(self).clone()
    }

    /// Whether what this interrupts was stopped, or something that waits for it was, by itself or
    /// through others: it ends with that, also before its own stop.
    pub(crate) fn is_over(&self) -> bool {
        let waits = || self.5.as_ref().and_then(|waits| waits());
        self.is_set() || waits().is_some_and(|by| by.is_over())
    }

    /// This interrupt for each request of an agent that runs on its own, a page's that it reads
    /// among them: nothing waits for it unless that is known ([`Interrupt::waited_for`]).
    pub(crate) fn of_agent(&self) -> Self {
        match self.5 {
            Some(_) => self.clone(),
            None => self.waited_for(|| None),
        }
    }

    /// The interrupt of the conversation's Turn, or of its summary, that this request is of or
    /// that waits for it, by itself or through others. None for an agent in the background.
    pub(crate) fn conversations(&self) -> Option<Interrupt> {
        match &self.5 {
            Some(waits) => waits()?.conversations(),
            None => Some(self.of_run()),
        }
    }

    /// Whether an agent in the background started the run that this interrupts, by a call or a
    /// message, and not the conversation: its Turn, or something that the Turn waits for.
    pub(crate) fn is_by_background(&self) -> bool {
        let by = self.5.as_ref().and_then(|waits| waits());
        by.is_some_and(|by| by.conversations().is_none())
    }

    /// An interrupt of its own for a request of the run that this one is for, set apart from it.
    pub(crate) fn apart(&self) -> Self {
        Self {
            0: Arc::default(),
            6: Some(Arc::new(self.of_run())),
            ..self.clone()
        }
    }

    /// This interrupt for a run whose requests, and those of what is set apart from it, need not
    /// wait out the time between two attempts ([`Interrupt::wake`]).
    pub(crate) fn wakeable(self) -> Self {
        Self {
            7: Some(Arc::default()),
            ..self
        }
    }

    /// Ends the wait between two attempts that a request of this run is in now, if any: the next
    /// one goes at once. It leaves a later wait as it is, and one for an account (ADR 0101).
    pub(crate) fn wake(&self) {
        if let Some(wakes) = &self.7 {
            wakes.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// How often [`wake`](Self::wake) was called.
    fn woken(&self) -> u64 {
        let wakes = self.7.as_ref();
        wakes.map_or(0, |wakes| wakes.load(Ordering::SeqCst))
    }

    /// This interrupt for a request on something that can end under it, as a person's consent
    /// does: `open` is asked before each attempt and while one waits, and its error ends the
    /// request. A reply that comes already is still read.
    pub(crate) fn while_open(
        &self,
        open: impl Fn() -> Result<(), TurnError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            2: Some(Arc::new(open)),
            ..self.clone()
        }
    }

    /// Whether another attempt may go, or why not.
    pub(crate) fn goes(&self) -> Result<(), TurnError> {
        match &self.2 {
            _ if self.is_set() => Err(TurnError::Interrupted),
            Some(open) => open(),
            None => Ok(()),
        }
    }

    pub fn turn(&self) -> Option<&RequestTurn> {
        self.1.as_deref()
    }

    /// The effort the request asks for in the place of its Model's level in force: a sub-agent's
    /// own, or a short helper's.
    pub(crate) fn effort(&self) -> Option<&str> {
        self.turn()?.effort.as_deref()
    }

    /// [`Interrupt::effort`] when it is the level told of a sub-agent as it started, which its
    /// requests carry although its Model does not list it.
    pub(crate) fn settled_effort(&self) -> Option<&str> {
        self.turn().filter(|turn| turn.settled)?.effort.as_deref()
    }

    /// The bounds of the request's turn, when it is a short helper's.
    pub(crate) fn bounds(&self) -> Option<Bounds> {
        self.turn().and_then(|turn| turn.bounds)
    }

    /// Whether a short helper's request went out as often as its bounds allow.
    pub(crate) fn spent(&self) -> bool {
        self.turn().is_some_and(|turn| {
            let sent = turn.sent.load(Ordering::Relaxed);
            turn.bounds.is_some_and(|bounds| sent >= bounds.attempts)
        })
    }

    /// The follow-up to send for `reply` ([`Reply::follow_up`]): none for a bounded request.
    pub(crate) fn follow_up_of(&self, reply: &Reply) -> Option<&'static str> {
        (reply.follow_up(self.of_child())).filter(|_| self.bounds().is_none())
    }

    /// Whether the request is a sub-agent's or a helper's, not the main conversation's.
    pub(crate) fn of_child(&self) -> bool {
        self.turn().is_some_and(|turn| turn.helper)
    }

    /// Interrupts the Turn: wakes its wait and closes its connection.
    pub fn set(&self) {
        let close = {
            let mut state = self.state();
            state.set = true;
            state.close.take()
        };
        if let Some(close) = close {
            close();
        }
        self.0.woken.notify_all();
    }

    pub fn is_set(&self) -> bool {
        self.state().set
    }

    /// Registers `close` to close the connection of the request in flight, in place of any
    /// earlier one; when the Turn is already interrupted it runs at once.
    pub fn on_set(&self, close: Box<dyn FnOnce() + Send>) {
        let mut state = self.state();
        if state.set {
            drop(state);
            close();
        } else {
            state.close = Some(close);
        }
    }

    /// Forgets the registered connection, which has ended.
    pub fn clear_close(&self) {
        self.state().close = None;
    }

    /// Waits until `until`, or until the Turn is interrupted or what the request goes out on has
    /// ended; true if either did.
    pub(crate) fn sleep_until(&self, until: Instant) -> bool {
        self.sleep(until, None)
    }

    /// [`Interrupt::sleep_until`] between two attempts at a request, which a call of
    /// [`Interrupt::wake`] after the first `woken` ends too.
    pub(crate) fn sleep_between_tries(&self, until: Instant, woken: u64) -> bool {
        self.sleep(until, self.7.as_ref().map(|_| woken))
    }

    fn sleep(&self, until: Instant, woken: Option<u64>) -> bool {
        let steps = woken.is_some() || self.2.is_some();
        let mut state = self.state();
        loop {
            if state.set || self.2.as_ref().is_some_and(|open| open().is_err()) {
                return true;
            }
            let now = Instant::now();
            if now >= until || woken.is_some_and(|woken| self.woken() != woken) {
                return false;
            }
            let left = until - now;
            let step = if steps { left.min(STEP) } else { left };
            state = self
                .0
                .woken
                .wait_timeout(state, step)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::turn::Connection;
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::Duration;

    /// A request answered with failures before content, then with a reply: each failure is
    /// followed by an announced wait and the request again, and the reply ends the loop.
    #[test]
    fn a_request_is_sent_again_after_each_announced_wait_until_it_succeeds() {
        let interrupt = Interrupt::default();
        let mut answers = vec![
            Err(TurnError::Unreachable(Connection::Dropped)),
            Err(TurnError::Cut),
            Ok("reply"),
        ]
        .into_iter();
        let mut sent = Vec::new();
        let mut announced = Vec::new();
        let started = Instant::now();
        let result = send(
            &interrupt,
            &mut |streaming| {
                sent.push(streaming);
                answers.next().unwrap()
            },
            &mut |retrying| announced.push((retrying.attempt, retrying.delay)),
        );
        assert_eq!(result, Ok("reply"));
        assert_eq!(sent, [Streaming::On; 3]);
        assert_eq!(
            announced
                .iter()
                .map(|(attempt, _)| *attempt)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        let (first, second) = (announced[0].1.as_millis(), announced[1].1.as_millis());
        assert!((500..=625).contains(&first), "{first}");
        assert!((1000..=1250).contains(&second), "{second}");
        assert!(started.elapsed().as_millis() >= first + second);
    }

    /// A failure that is not retried ends the loop at once with that failure.
    #[test]
    fn a_failure_that_is_not_retried_ends_the_request() {
        let interrupt = Interrupt::default();
        let result: Result<(), _> = send(
            &interrupt,
            &mut |_| Err(TurnError::Failed("x".into())),
            &mut |_| panic!("announced a retry"),
        );
        assert_eq!(result, Err(TurnError::Failed("x".into())));
    }

    /// A short helper request is sent at most as often as its bounds say, also where the rules
    /// would send it again.
    #[test]
    fn a_bounded_request_is_sent_at_most_its_attempts() {
        let bounds = Bounds {
            effort: "low",
            max_output: 2108,
            attempts: 2,
        };
        let turn = RequestTurn::child("s", "agent-summary").bounded(bounds);
        let interrupt = Interrupt::default().for_turn(Some(Arc::new(turn)));
        let mut sent = 0;
        let result: Result<(), _> = send(
            &interrupt,
            &mut |_| {
                sent += 1;
                Err(TurnError::Unreachable(Connection::Dropped))
            },
            &mut |_| {},
        );
        assert_eq!(result, Err(TurnError::Unreachable(Connection::Dropped)));
        assert_eq!(sent, 2);
    }

    /// An interrupt during a wait ends it at once, and no further request is sent; one set before
    /// a connection is registered closes it as soon as it is.
    #[test]
    fn an_interrupt_ends_a_wait_and_sends_nothing_more() {
        let interrupt = Interrupt::default();
        let waiting = interrupt.clone();
        let mut sent = 0;
        let started = Instant::now();
        let result: Result<(), _> = send(
            &interrupt,
            &mut |_| {
                sent += 1;
                Err(TurnError::Unreachable(Connection::Refused))
            },
            &mut |_| {
                let waiting = waiting.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(100));
                    waiting.set();
                });
            },
        );
        assert_eq!(result, Err(TurnError::Interrupted));
        assert_eq!(sent, 1);
        assert!(started.elapsed() < Duration::from_millis(450));
        let (closed, closing) = std::sync::mpsc::channel();
        interrupt.on_set(Box::new(move || closed.send(()).unwrap()));
        assert!(closing.try_recv().is_ok());
    }

    /// What a request goes out on is asked before each attempt, and its end cuts a wait short: in
    /// both cases nothing more is sent, and the request ends with the reason given.
    #[test]
    fn a_request_is_not_sent_again_on_what_has_ended() {
        let ended = Arc::new(AtomicBool::new(false));
        let asks = ended.clone();
        let interrupt =
            Interrupt::default().while_open(move || match asks.load(Ordering::SeqCst) {
                false => Ok(()),
                true => Err(TurnError::Failed("ENDED".into())),
            });
        // Its turn's requests, a follow-up's too, go out on the same.
        let interrupt = interrupt.for_turn(Some(Arc::new(RequestTurn::new("s".into()))));
        let mut sent = 0;
        let started = Instant::now();
        let mut attempt = |during: bool| {
            let ending = ended.clone();
            send::<()>(
                &interrupt,
                &mut |_| {
                    sent += 1;
                    Err(TurnError::Unreachable(Connection::Refused))
                },
                &mut |_| {
                    assert!(during, "announced a retry");
                    let ending = ending.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(100));
                        ending.store(true, Ordering::SeqCst);
                    });
                },
            )
        };
        assert_eq!(attempt(true), Err(TurnError::Failed("ENDED".into())));
        assert_eq!(attempt(false), Err(TurnError::Failed("ENDED".into())));
        assert_eq!(sent, 1);
        assert!(started.elapsed() < Duration::from_millis(450));
        assert!(!interrupt.is_set());
        interrupt.set();
        assert_eq!(interrupt.goes(), Err(TurnError::Interrupted));
    }

    #[test]
    fn random_numbers_lie_in_the_unit_interval() {
        for _ in 0..100 {
            let number = random();
            assert!((0.0..1.0).contains(&number), "{number}");
        }
    }
}
