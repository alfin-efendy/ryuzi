//! Going on with another saved account of the same Provider when the one in use reaches its limit,
//! and waiting when all of them are used up (ADR 0101). Every request of a Session that no Combo
//! routes goes out through here, on whatever thread it runs. What is known of the accounts lives in
//! one place, under one lock, so that requests refused at the same moment make one move and one
//! line. What a Combo remembers of a limit is read and written through [`SavedAccounts`].

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::PoisonError;
use std::time::Instant;

use super::*;
use crate::domain::account_limit::{self, Reached, Refusals, MARGIN};

/// How often the requests that wait look whether an account is usable again: one of them reads what
/// is saved, and the others take what it found.
const LOOK: Duration = match cfg!(test) {
    true => Duration::from_millis(5),
    false => Duration::from_secs(1),
};

/// The saved accounts as a limit needs them, on any thread: read anew each time, for another
/// Ryuzi process changes them too.
pub trait SavedAccounts: Send + Sync {
    /// Whether the user lets a limit move requests between the accounts of `provider`.
    fn switches(&self, provider: &str) -> bool;
    /// The accounts of `provider` in the list's order, those whose credential can be read.
    fn accounts(&self, provider: &str) -> Vec<Credential>;
    /// The limits that keep `model` off the account of `key` as far as anything was kept of them:
    /// the levels last read for it, and what it is remembered to have refused for.
    fn limits(&self, provider: &str, key: &Credential, model: &str) -> Vec<Known>;
    /// The limit of its plan that the account of `key` is at while it goes on answering, as far as
    /// its replies tell it, and whether that is known to be on extra usage, which is billed.
    fn extra_usage(&self, provider: &str, key: &Credential) -> Option<(Reached, bool)>;
    /// Reads the levels of the account anew where its replies carry none, for a refusal that proves
    /// nothing by itself: at most once a minute for one account.
    fn read_levels(&self, provider: &str, key: &Credential, stop: &Interrupt);
    /// Remembers that a request to `model` reached a limit, where a Combo does.
    fn remember(&self, provider: &str, key: &Credential, model: &str, reached: &Reached);
    /// Seconds since the Unix epoch.
    fn now(&self) -> u64;
    /// The moment `at` as a person reads it ([`crate::domain::account_limit::when`]).
    fn when(&self, at: u64) -> String;
}

/// A limit of an account that was kept somewhere. Both moments are in seconds since the Unix epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub until: u64,
    /// When it was seen: a reply that the account gives later takes it back.
    pub seen: u64,
    /// Whether the account's own levels say so, which proves a limit. A remembered refusal does
    /// not: the limit may be lifted early.
    pub levels: bool,
    /// Whether it may be about the Model alone, so that a reply of another one says nothing.
    pub of_model: bool,
}

/// All accounts of a Provider are used up, and something waits for the first to be usable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pause {
    /// The Provider's name.
    pub provider: String,
    /// When it goes on, as a person reads it, and how many seconds that is from now.
    pub at: String,
    pub left: u64,
    /// Whether it is the Provider's only account.
    pub alone: bool,
    /// Whether the account that is due first is no more than not reached, and tried again then.
    pub unreached: bool,
}

/// What a Session knows of its Providers' accounts beside their credentials. Clones share it.
#[derive(Clone, Default)]
pub struct Accounts(Arc<Shared>);

#[derive(Default)]
struct Shared {
    saved: Option<Arc<dyn SavedAccounts>>,
    mask: CredentialMask,
    /// Whether a person sits at the client, so that a request may wait.
    waits: AtomicBool,
    waited: AtomicU64,
    tell: OnceLock<Tell>,
    /// Whoever has it may take the state, never the other way round: nothing is read from a file
    /// while the state is held, which the shell takes for each frame.
    looks: Mutex<Vec<Arc<Look>>>,
    state: Mutex<State>,
}

/// What stood in the saved accounts of a Provider at `at`.
struct Look {
    at: Instant,
    provider: String,
    /// Whether the user lets a limit move requests between them.
    on: bool,
    /// The Models it looked for.
    models: Vec<String>,
    accounts: Vec<Candidate>,
}

/// An account that may take over, with the limits kept of it for each Model of the look.
struct Candidate {
    key: Credential,
    limits: Vec<Vec<Known>>,
    /// Whether it goes on answering with its plan used up, and that is known to be on extra usage.
    extra: Option<bool>,
}

/// A Provider's ID and the identifier of one of its accounts.
type Place = (String, String);

/// Takes a move's line.
type Tell = Box<dyn Fn(&str) + Send + Sync>;

/// Sends a request on an account: told whether another attempt can follow, it marks the content it
/// got.
type Attempt<'a> = dyn FnMut(&Credential, bool, &Cell<bool>) -> Result<Reply, TurnError> + 'a;

/// The accounts moved to, each with its Provider, and the Provider and the line of each move.
type Moves = (Vec<(String, Credential)>, Vec<(String, String)>);

#[derive(Default)]
struct State {
    /// The account the Session uses on a Provider, once one was chosen or moved to.
    in_use: Vec<(String, Credential)>,
    /// The accounts the Session went on from. What still holds one takes up the one in use.
    left: Vec<Place>,
    /// The Models that go on without the Session, for an account refused them alone.
    lent: Vec<Lent>,
    /// The accounts that refused a request at their limit, or refused to take over.
    spent: Vec<Spent>,
    /// The accounts moved to, each with the Models it answered since: its refusal of another one
    /// may still pass it over.
    trials: Vec<(Place, Vec<String>)>,
    /// When the last request that each account answered went out, for each Model, in seconds since
    /// the Unix epoch.
    good: Vec<(Place, String, u64)>,
    /// The accounts the person chose, tried whatever is known about them.
    chosen: Vec<Place>,
    /// What the person chose while something waited, each with the interrupt and the Provider of
    /// what goes on with it, as what that waits for does: a key ([`is_apart`]) or an account.
    put: Vec<(Interrupt, String, Credential)>,
    /// The key ([`is_apart`]) the person put the Session on for a Provider: what the conversation
    /// starts from then on runs on it.
    keys: Vec<(String, Credential)>,
    /// The moves the chat did not take up yet.
    moves: Vec<(String, Credential)>,
    /// Each move's Provider and line.
    lines: Vec<(String, String)>,
    waiting: Vec<Waiting>,
}

/// The account that serves one Model of a Provider in the place of those that refused it alone.
struct Lent {
    provider: String,
    model: String,
    left: Vec<Place>,
    to: Credential,
}

/// What an account's own refusals say: until when it serves nothing.
struct Spent {
    place: Place,
    revision: Option<String>,
    /// The one Model it is about.
    model: Option<String>,
    why: Why,
    refusals: Refusals,
    /// When the last one was noted.
    noted: Instant,
    /// When it is tried again, in seconds since the Unix epoch, or never in this run.
    due: Option<u64>,
}

/// A request that waits.
struct Waiting {
    id: u64,
    provider: String,
    name: String,
    model: String,
    until: u64,
    alone: bool,
    unreached: bool,
    interrupt: Interrupt,
    error: TurnError,
}

/// A request on its way through the accounts.
pub(super) struct Ask<'a> {
    pub(super) provider: &'a dyn Provider,
    pub(super) model: &'a str,
    pub(super) interrupt: &'a Interrupt,
    /// Whether something needs its reply, so that it waits while all accounts are used up. One for
    /// a title or a progress line does not: it moves on, or it ends.
    pub(super) waits: bool,
}

/// Which account takes a request over.
enum Next {
    Goes(Credential),
    /// Its plan is used up while it goes on answering, known to be on extra usage or not, and no
    /// account is free.
    Extra(Credential, bool),
    /// None before this moment, and whether the first is out for no more than that it was not
    /// reached.
    Waits(u64, bool),
    Nobody,
}

/// Why a request goes on from its account.
#[derive(Clone)]
enum Why {
    Limit(Reached),
    /// The account just moved to has a sign-in that is no longer taken.
    SignedOut,
    /// The account just moved to does not serve the Model.
    Lacks,
    /// The account could not be readied for now: its sign-in may be good.
    Unready,
}

impl Why {
    /// Whether it is about the Model alone, so that the account still serves the others.
    fn of_model(&self) -> bool {
        match self {
            Why::Limit(reached) => reached.family().is_some(),
            Why::Lacks => true,
            Why::SignedOut | Why::Unready => false,
        }
    }
}

fn place(provider: &str, key: &Credential) -> Option<Place> {
    Some((provider.to_owned(), key.account_id.clone()?))
}

/// Whether only the person puts a request on `key` and takes it off again: an API key, which costs
/// money for each request, and the environment's key, which is no saved account.
fn is_apart(provider: &str, key: &Credential) -> bool {
    key.billed_by_use(provider) || key.account_id.is_none()
}

fn name_of(key: &Credential) -> &str {
    // Never the identifier: a line of a move holds labels only.
    key.account_label.as_deref().unwrap_or("The account")
}

impl State {
    fn in_use(&self, provider: &str) -> Option<&Credential> {
        let used = self.in_use.iter().find(|(id, _)| id == provider);
        used.map(|(_, key)| key)
    }

    fn uses(&mut self, provider: &str, key: Option<&Credential>) {
        self.in_use.retain(|(id, _)| id != provider);
        let used = key.map(|key| (provider.to_owned(), key.clone()));
        self.in_use.extend(used);
    }

    /// The account that serves `model` where others refused it alone.
    fn lent(&self, provider: &str, model: &str) -> Option<&Lent> {
        let mut lent = self.lent.iter();
        lent.find(|lent| lent.provider == provider && lent.model == model)
    }

    /// Whether `model` goes on alone from the account `at`, which refused for `why`, to `to`: it
    /// refused the Model alone, or it was only lent to it, or the Session is on neither of the two,
    /// whose account that says nothing about.
    fn lends(&self, at: &Place, to: &Place, model: &str, why: Option<&Why>) -> bool {
        let used = self.in_use(&at.0).and_then(|used| place(&at.0, used));
        let was_lent = self.lent(&at.0, model).is_some_and(|lent| {
            lent.left.contains(at) || place(&at.0, &lent.to).as_ref() == Some(at)
        });
        let elsewhere = used.is_some_and(|used| used != *at && (was_lent || used != *to));
        why.is_some_and(Why::of_model) || elsewhere
    }

    /// What the last refusal of the account said, of `model` alone when given.
    fn record(&self, at: &Place, key: &Credential, model: Option<&str>) -> Option<&Spent> {
        self.spent.iter().find(|spent| {
            spent.place == *at && spent.revision == key.revision && spent.model.as_deref() == model
        })
    }

    /// The key or the account that the person put on what `interrupt` stops, or on what waits for
    /// that.
    fn put_on(&self, provider: &str, interrupt: &Interrupt) -> Option<Credential> {
        let mut put = self.put.iter();
        let put = put.find(|(turn, id, _)| id == provider && interrupt.is_of(turn));
        put.map(|(_, _, key)| key.clone())
    }

    /// Whether nothing the account answered since takes `known` back.
    fn holds(&self, place: &Place, model: &str, known: &Known) -> bool {
        let mut good = self.good.iter().filter(|(at, _, _)| at == place);
        !good.any(|(_, one, sent)| (one == model || !known.of_model) && *sent > known.seen)
    }

    /// What the account of `key` last refused a request to `model` for.
    fn why(&self, provider: &str, key: &Credential, model: &str) -> Option<Why> {
        let at = place(provider, key)?;
        let of_it = |spent: &&Spent| spent.model.as_deref().is_none_or(|one| one == model);
        let mut spent = self.spent.iter().rev().filter(of_it);
        spent
            .find(|spent| spent.place == at)
            .map(|spent| spent.why.clone())
    }

    /// The Session goes on with `next`: whether for the first time from there.
    fn moves_on(&mut self, from: &Place, to: &Place, next: &Credential) -> bool {
        let provider = &to.0;
        self.left.retain(|left| left != to);
        let used = self
            .in_use(provider)
            .and_then(|used| used.account_id.as_ref());
        let moved = used.map_or(from != to, |used| *used != to.1);
        if moved {
            self.moves.push((provider.to_owned(), next.clone()));
            self.trials.retain(|(trial, _)| trial != to);
            self.trials.push((to.clone(), Vec::new()));
        }
        self.uses(provider, Some(next));
        let first = from != to && !self.left.contains(from);
        self.left.extend(first.then(|| from.clone()));
        first
    }

    /// `model` alone goes on with `next`, and the Session stays: whether for the first time from
    /// there.
    fn lend(
        &mut self,
        from: &Place,
        to: &Place,
        model: &str,
        key: &Credential,
        next: &Credential,
    ) -> bool {
        // What the Session uses then is where the Model went on from first.
        if self.in_use(&from.0).is_none() {
            self.uses(&from.0, Some(key));
        }
        if !self.trials.iter().any(|(trial, _)| trial == to) {
            self.trials.push((to.clone(), Vec::new()));
        }
        let at = (self.lent.iter()).position(|lent| lent.provider == from.0 && lent.model == model);
        let mut left = at.map_or_else(Vec::new, |at| self.lent.swap_remove(at).left);
        left.retain(|left| left != to);
        let first = from != to && !left.contains(from);
        left.extend(first.then(|| from.clone()));
        self.lent.push(Lent {
            provider: from.0.clone(),
            model: model.to_owned(),
            left,
            to: next.clone(),
        });
        first
    }

    /// Until when the account serves no request to `model`, as far as its own refusals say:
    /// `u64::MAX` for never. And whether for more than that it was not reached.
    fn refuses(
        &self,
        place: &Place,
        key: &Credential,
        model: &str,
        now: u64,
    ) -> Option<(u64, bool)> {
        (self.spent.iter())
            .filter(|spent| spent.place == *place && spent.revision == key.revision)
            .filter(|spent| spent.model.as_deref().is_none_or(|one| one == model))
            .map(|spent| {
                let refused = !matches!(spent.why, Why::Unready);
                (spent.due.unwrap_or(u64::MAX), refused)
            })
            .filter(|(due, _)| *due > now)
            .max()
    }
}

/// Takes a request off the list of those that wait, however its wait ends.
struct Seat<'a>(&'a Accounts, u64);

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        self.0
            .state()
            .waiting
            .retain(|waiting| waiting.id != self.1);
    }
}

impl Accounts {
    pub(super) fn new(saved: Option<Arc<dyn SavedAccounts>>, mask: CredentialMask) -> Accounts {
        Accounts(Arc::new(Shared {
            saved,
            mask,
            ..Shared::default()
        }))
    }

    /// A person sits at the client: when all accounts are used up a request waits.
    pub fn wait_at_limits(&self) {
        self.0.waits.store(true, Ordering::Relaxed);
    }

    /// Has `tell` told each move's line as it happens, in a client that does not ask for them
    /// ([`Chat::follow_moves`]).
    pub fn tell_moves(&self, tell: impl Fn(&str) + Send + Sync + 'static) {
        let _ = self.0.tell.set(Box::new(tell));
    }

    /// The pause that a request on `turn`, a running Turn's interrupt, waits in, or one of what the
    /// Turn waits for, as a sub-agent of its. Without a Turn it is that of any request. Of several
    /// it is the one that ends first. One that was stopped, by itself or with what waits for it, is
    /// over, also before its thread knows.
    pub fn pause(&self, turn: Option<&Interrupt>) -> Option<Pause> {
        let saved = self.0.saved.as_ref()?;
        let (provider, until, alone, unreached) = (self.state().waiting.iter())
            .filter(|waiting| turn.is_none_or(|turn| waiting.interrupt.is_of(turn)))
            .filter(|waiting| !waiting.interrupt.is_over())
            .min_by_key(|waiting| waiting.until)
            .map(|one| (one.name.clone(), one.until, one.alone, one.unreached))?;
        // The margin past the reset is no news to a person.
        let until = until.saturating_sub(MARGIN);
        Some(Pause {
            provider,
            at: saved.when(until),
            left: until.saturating_sub(saved.now()),
            alone,
            unreached,
        })
    }

    /// The saved accounts of `provider` for a request to `model`: read now when `fresh`, else as
    /// some request found them within the last [`LOOK`].
    fn look(
        &self,
        saved: &dyn SavedAccounts,
        provider: &str,
        model: &str,
        fresh: bool,
    ) -> Arc<Look> {
        let mut looks = (self.0.looks.lock()).unwrap_or_else(PoisonError::into_inner);
        let last = looks.iter().find(|look| look.provider == provider);
        let last = last.filter(|look| look.models.iter().any(|one| one == model));
        if let Some(last) = last.filter(|look| !fresh && look.at.elapsed() < LOOK) {
            return last.clone();
        }
        let mut models: Vec<String> = (self.state().waiting.iter())
            .filter(|waiting| waiting.provider == provider)
            .map(|waiting| waiting.model.clone())
            .chain([model.to_owned()])
            .collect();
        models.sort_unstable();
        models.dedup();
        let at = Instant::now();
        let on = saved.switches(provider);
        // Never an account that costs money for each request: the switch is no consent to that.
        let accounts = (on.then(|| saved.accounts(provider)).into_iter().flatten())
            .filter(|key| !key.billed_by_use(provider))
            .map(|key| Candidate {
                limits: (models.iter())
                    .map(|model| saved.limits(provider, &key, model))
                    .collect(),
                extra: saved.extra_usage(provider, &key).map(|(_, known)| known),
                key,
            })
            .collect();
        let look = Arc::new(Look {
            at,
            provider: provider.to_owned(),
            on,
            models,
            accounts,
        });
        looks.retain(|look| look.provider != provider);
        looks.push(look.clone());
        look
    }

    fn state(&self) -> MutexGuard<'_, State> {
        (self.0.state.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    /// What lets a limit move a request that holds `key`: none for a Combo's target, for a key
    /// that is no saved account's or is billed by use, and where the user did not turn it on.
    fn lets(&self, provider: &str, key: &Credential) -> Option<&dyn SavedAccounts> {
        let saved = self.0.saved.as_deref()?;
        let one = !key.combo
            && key.account_id.is_some()
            && key.revision.is_some()
            && !key.billed_by_use(provider);
        (one && saved.switches(provider)).then_some(saved)
    }

    /// The account a request that holds `key` goes out on: the one the Session uses now when it
    /// went on from that of `key`.
    pub(super) fn current(&self, provider: &str, key: &Credential) -> Credential {
        let left = || {
            let state = self.state();
            let from = place(provider, key).filter(|from| state.left.contains(from))?;
            (state.in_use(&from.0).cloned()).filter(|used| used.account_id != key.account_id)
        };
        match left() {
            Some(used) if self.lets(provider, key).is_some() => used,
            _ => key.clone(),
        }
    }

    /// Whether a limit may move a request that holds `key`.
    pub(super) fn moves(&self, provider: &str, key: &Credential) -> bool {
        self.lets(provider, key).is_some()
    }

    /// What an agent goes out on that starts now from a Turn on the subscription of `key`, when the
    /// Session uses something else since: the key the person put it on, or another subscription.
    pub(super) fn starts_on(&self, provider: &str, key: &Credential) -> Option<Credential> {
        if key.combo || is_apart(provider, key) {
            return None;
        }
        let put = |state: &State| {
            let mut keys = state.keys.iter();
            Some(keys.find(|(id, _)| id == provider)?.1.clone())
        };
        let put = put(&self.state());
        put.or_else(|| {
            self.lets(provider, key)?;
            let used = self.state().in_use(provider).cloned();
            used.filter(|used| used.account_id != key.account_id)
        })
    }

    /// The account that serves `model` in the place of that of `key`, which refused it alone, while
    /// it is still saved.
    fn lent(
        &self,
        saved: &dyn SavedAccounts,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<Credential> {
        let from = place(provider, key)?;
        let to = {
            let state = self.state();
            let lent = state.lent(provider, model)?;
            lent.left.contains(&from).then(|| lent.to.clone())?
        };
        let look = self.look(saved, provider, model, true);
        let mut there = look.accounts.iter().map(|one| &one.key);
        there
            .any(|one| one.account_id == to.account_id && one.revision == to.revision)
            .then_some(to)
    }

    /// Sends the request `ask` that holds `key` with `attempt`, and again on the next account after
    /// a refusal at the account's own limit before any content, or once one is usable.
    pub(super) fn send(
        &self,
        ask: &Ask<'_>,
        key: &Credential,
        attempt: &mut Attempt<'_>,
    ) -> Result<Reply, TurnError> {
        self.sends(ask, key, attempt).map_err(TurnError::told)
    }

    fn sends(
        &self,
        ask: &Ask<'_>,
        key: &Credential,
        attempt: &mut Attempt<'_>,
    ) -> Result<Reply, TurnError> {
        let content = Cell::new(false);
        let Ask {
            provider,
            model,
            interrupt,
            ..
        } = *ask;
        let id = provider.id();
        // The person's own choice comes first: it needs no consent of the switch.
        let put = self.state().put_on(id, interrupt);
        let key = put.as_ref().unwrap_or(key);
        let Some(saved) = self.lets(id, key) else {
            return attempt(key, false, &content);
        };
        let mut key = self.current(id, key);
        if let Some(lent) = self.lent(saved, id, &key, model) {
            key = lent;
        }
        // What ends the request when no account is left: the last limit, or that an account was not
        // reached, and not that one which was to take over does not serve it.
        let mut limit = self.joins(id, model);
        if let Some(error) = &limit {
            key = self.settle(saved, ask, &key, error)?;
        } else if let Some(free) = self.leaves_extra(saved, ask, &key) {
            key = free;
        }
        loop {
            let (sent, sent_at) = (Instant::now(), saved.now());
            let trial = self.on_trial(id, &key, model);
            let ready = match trial {
                true => {
                    (provider.takes_over(&key, interrupt)).map_err(|why| match interrupt.is_set() {
                        true => TurnError::Interrupted,
                        false => why,
                    })
                }
                false => Ok(()),
            };
            let error = match ready.and_then(|()| attempt(&key, true, &content)) {
                Ok(reply) => {
                    self.answered(id, &key, model, sent, sent_at);
                    return Ok(reply);
                }
                Err(error) => error,
            };
            // A key's errors stay as they are.
            let ends = content.get() || interrupt.is_set() || is_apart(id, &key);
            let why = match ends {
                true => None,
                false => self.why(saved, ask, &key, &error, trial, limit.is_some()),
            };
            let Some(why) = why else {
                return Err(error);
            };
            self.note(saved, id, &key, model, &why, sent);
            let error = match (why, limit.take()) {
                (Why::Limit(_) | Why::Unready, _) | (_, None) => error,
                // The account was in use: that it is signed out is what the person has to know.
                (Why::SignedOut, _) if !trial => error,
                (_, Some(limit)) => limit,
            };
            limit = Some(error.clone());
            // A short helper's request goes out no more often than its bounds allow.
            if interrupt.spent() {
                return Err(error);
            }
            key = self.settle(saved, ask, &key, &error)?;
        }
    }

    /// The free account that takes over from that of `key` before a request goes out, for this one
    /// answers on extra usage, which costs money. With none it goes on: the person switched extra
    /// usage on at the Provider.
    fn leaves_extra(
        &self,
        saved: &dyn SavedAccounts,
        ask: &Ask<'_>,
        key: &Credential,
    ) -> Option<Credential> {
        let (id, model) = (ask.provider.id(), ask.model);
        let at = place(id, key)?;
        let (reached, _) = saved.extra_usage(id, key)?;
        let look = self.look(saved, id, model, true);
        let now = saved.now();
        let state = self.state();
        match Self::next(&state, &look, key, model, now) {
            Next::Goes(next)
                if next.account_id != key.account_id && !state.chosen.contains(&at) =>
            {
                Some(self.takes_over(state, ask, key, next, Some(Why::Limit(reached)), false))
            }
            _ => None,
        }
    }

    /// The Session goes on with `next`, and its line is told.
    fn takes_over(
        &self,
        mut state: MutexGuard<'_, State>,
        ask: &Ask<'_>,
        key: &Credential,
        next: Credential,
        why: Option<Why>,
        extra: bool,
    ) -> Credential {
        let next = next.track_rotation(&self.0.mask);
        let line = self.goes_on(&mut state, ask, key, &next, why, extra);
        drop(state);
        if let (Some(line), Some(tell)) = (line, self.0.tell.get()) {
            tell(&line);
        }
        next
    }

    /// The error of a request to `model` that waits already: another one waits with it and does
    /// not ask an account that is known to refuse.
    fn joins(&self, provider: &str, model: &str) -> Option<TurnError> {
        let state = self.state();
        let mut waiting = state.waiting.iter();
        let waiting = waiting.find(|one| one.provider == provider && one.model == model);
        waiting.map(|one| one.error.clone())
    }

    /// Whether the account of `key` was moved to and did not answer `model` yet.
    fn on_trial(&self, provider: &str, key: &Credential, model: &str) -> bool {
        place(provider, key).is_some_and(|place| {
            let state = self.state();
            let mut trials = state.trials.iter();
            trials.any(|(at, models)| *at == place && !models.iter().any(|one| one == model))
        })
    }

    /// Why a request refused with `error` may go on elsewhere: its account's limit, as the answer
    /// proves it or as the levels known for a subscription do, or that an account just moved to
    /// does not serve it. One that already `went_on` from a limit ends for no account that was signed
    /// out while it waited, and for no sign-in service or Provider that is not reached: a machine
    /// that wakes has no network yet. Any other [`TurnError::Invalid`] is about the request itself.
    fn why(
        &self,
        saved: &dyn SavedAccounts,
        ask: &Ask<'_>,
        key: &Credential,
        error: &TurnError,
        trial: bool,
        went_on: bool,
    ) -> Option<Why> {
        let (provider, model) = (ask.provider.id(), ask.model);
        let went_on = trial || went_on;
        match error {
            TurnError::Answered(answer) if answer.is_service_restriction() => None,
            TurnError::Answered(answer) if answer.reached.is_some() => {
                answer.reached.clone().map(Why::Limit)
            }
            TurnError::Answered(answer) if answer.status == 429 && key.is_plan() => {
                let reset = self.used_up(saved, provider, key, model).or_else(|| {
                    saved.read_levels(provider, key, ask.interrupt);
                    self.used_up(saved, provider, key, model)
                })?;
                Some(Why::Limit(Reached {
                    window: None,
                    reset: Some(reset),
                    at: Some(saved.when(reset)),
                }))
            }
            TurnError::Answered(answer) if went_on => match answer.status {
                _ if answer.account_refused => Some(Why::SignedOut),
                401 => Some(Why::SignedOut),
                403 | 404 if trial => Some(Why::Lacks),
                _ => None,
            },
            TurnError::SignIn { refused, .. } if went_on => Some(match refused {
                true => Why::SignedOut,
                false => Why::Unready,
            }),
            TurnError::Unreachable(_) if went_on => Some(Why::Unready),
            TurnError::Invalid(why) if trial && why == account_limit::GO_LACKS_MODEL => {
                Some(Why::Lacks)
            }
            _ => None,
        }
    }

    /// Until when the account's levels say that it is used up. Neither a remembered limit nor levels
    /// from before its last reply prove anything.
    fn used_up(
        &self,
        saved: &dyn SavedAccounts,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<u64> {
        let (at, now) = (place(provider, key)?, saved.now());
        let known = saved.limits(provider, key, model).into_iter();
        let state = self.state();
        known
            .filter(|known| known.levels && known.until > now)
            .filter(|known| state.holds(&at, model, known))
            .map(|known| known.until)
            .max()
    }

    /// Notes that the account of `key` refused a request that went out at `sent`. Several that
    /// were out at the same time count as one.
    fn note(
        &self,
        saved: &dyn SavedAccounts,
        provider: &str,
        key: &Credential,
        model: &str,
        why: &Why,
        sent: Instant,
    ) {
        let Some(at) = place(provider, key) else {
            return;
        };
        let one = why.of_model().then_some(model);
        let now = saved.now();
        let mut state = self.state();
        state.chosen.retain(|chosen| *chosen != at);
        let known = state.record(&at, key, one);
        if known.is_some_and(|spent| spent.noted >= sent) {
            return;
        }
        let mut refusals = known.map(|spent| spent.refusals).unwrap_or_default();
        let due = match why {
            Why::Limit(reached) => Some(refusals.due(reached.reset, now)),
            Why::Unready => Some(refusals.due(None, now)),
            Why::SignedOut | Why::Lacks => None,
        };
        let noted = Instant::now();
        state.spent.retain(|spent| {
            spent.place != at || spent.revision != key.revision || spent.model.as_deref() != one
        });
        state.spent.push(Spent {
            place: at,
            revision: key.revision.clone(),
            model: one.map(str::to_owned),
            why: why.clone(),
            refusals,
            noted,
            due,
        });
        drop(state);
        if let Why::Limit(reached) = why {
            saved.remember(provider, key, model, reached);
        }
    }

    /// The account of `key` replied to a request that went out at `sent`, by the clock `sent_at`:
    /// what its refusals before that said is over, and what was kept of a limit.
    fn answered(&self, provider: &str, key: &Credential, model: &str, sent: Instant, sent_at: u64) {
        let Some(at) = place(provider, key) else {
            return;
        };
        let mut state = self.state();
        for (_, models) in state.trials.iter_mut().filter(|(trial, _)| *trial == at) {
            if !models.iter().any(|one| one == model) {
                models.push(model.to_owned());
            }
        }
        state.chosen.retain(|chosen| *chosen != at);
        match (state.good.iter_mut()).find(|(place, one, _)| *place == at && one == model) {
            Some((_, _, last)) => *last = sent_at.max(*last),
            None => state.good.push((at.clone(), model.to_owned(), sent_at)),
        }
        state.spent.retain(|spent| {
            let other = spent.model.as_deref().is_some_and(|one| one != model);
            spent.place != at || other || spent.noted >= sent
        });
    }

    /// The account that takes over from that of `key`, which refused: at once, or when the first is
    /// usable again, as long as a person can wait and the switch stays on. Without one the request
    /// ends with `error`.
    fn settle(
        &self,
        saved: &dyn SavedAccounts,
        ask: &Ask<'_>,
        key: &Credential,
        error: &TurnError,
    ) -> Result<Credential, TurnError> {
        let Ask {
            provider,
            model,
            interrupt,
            ..
        } = *ask;
        let waits = ask.waits && self.0.waits.load(Ordering::Relaxed);
        let seat = Seat(self, self.0.waited.fetch_add(1, Ordering::Relaxed));
        let mut fresh = true;
        loop {
            interrupt.goes()?;
            let put = self.state().put_on(provider.id(), interrupt);
            if let Some(key) = put.filter(|key| is_apart(provider.id(), key)) {
                return Ok(key);
            }
            let look = self.look(saved, provider.id(), model, fresh);
            if !look.on {
                return Err(error.clone());
            }
            let now = saved.now();
            let mut state = self.state();
            match Self::next(&state, &look, key, model, now) {
                // What another request found may be over: the switch, before all.
                Next::Goes(_) | Next::Extra(..) if !fresh => {
                    fresh = true;
                    continue;
                }
                Next::Goes(next) => {
                    let why = state.why(provider.id(), key, model);
                    return Ok(self.takes_over(state, ask, key, next, why, false));
                }
                Next::Extra(next, known) => {
                    let why = state.why(provider.id(), key, model);
                    return Ok(self.takes_over(state, ask, key, next, why, known));
                }
                Next::Waits(until, unreached) if waits => {
                    state.waiting.retain(|waiting| waiting.id != seat.1);
                    state.waiting.push(Waiting {
                        id: seat.1,
                        provider: provider.id().to_owned(),
                        name: provider.name().to_owned(),
                        model: model.to_owned(),
                        until,
                        alone: look.accounts.len() == 1,
                        unreached,
                        interrupt: interrupt.clone(),
                        error: error.clone(),
                    });
                }
                Next::Waits(..) | Next::Nobody => return Err(error.clone()),
            }
            drop(state);
            fresh = false;
            interrupt.alive();
            if interrupt.sleep_until(Instant::now() + LOOK) {
                return Err(interrupt.goes().err().unwrap_or(TurnError::Interrupted));
            }
        }
    }

    /// Which account of `look` serves `model` next: the one lent to it, or the one the Session uses,
    /// when that is another than the refused account of `key`, then the list from the one after that
    /// on, itself last. One on extra usage does only when none is free.
    fn next(state: &State, look: &Look, key: &Credential, model: &str, now: u64) -> Next {
        let (provider, accounts) = (look.provider.as_str(), &look.accounts);
        let of_model = look.models.iter().position(|one| one == model);
        let refused = accounts
            .iter()
            .position(|one| one.key.account_id == key.account_id);
        let (before, from) = accounts.split_at(refused.map_or(0, |at| at + 1));
        let lent = state.lent(provider, model).map(|lent| &lent.to);
        let used = lent.into_iter().chain(state.in_use(provider));
        let used = used.filter_map(|used| {
            let mut others = accounts
                .iter()
                .filter(|_| used.account_id != key.account_id);
            others.find(|one| one.key.account_id == used.account_id)
        });
        let (mut first, mut on_extra) = (None, None);
        for candidate in used.chain(from).chain(before) {
            let (one, limits) = (&candidate.key, &candidate.limits);
            let Some(at) = place(provider, one) else {
                continue;
            };
            let chosen = state.chosen.contains(&at);
            let known = (of_model
                .and_then(|of_model| limits.get(of_model))
                .into_iter()
                .flatten())
            .filter(|known| known.until > now && state.holds(&at, model, known))
            .map(|known| known.until)
            .max();
            let until = (state.refuses(&at, one, model, now))
                .max(known.map(|until| (until.saturating_add(MARGIN), true)))
                .filter(|_| !chosen);
            match until {
                None if candidate.extra.is_some() && !chosen => {
                    on_extra = on_extra.or(candidate.extra.map(|known| (one, known)));
                }
                None => return Next::Goes(one.clone()),
                Some((u64::MAX, _)) => {}
                // Of two at the same moment the limit is told.
                Some((until, refused)) => {
                    let one = (until, !refused);
                    first = Some(first.map_or(one, |first: (u64, bool)| first.min(one)));
                }
            }
        }
        match (on_extra, first) {
            (Some((one, known)), _) => Next::Extra(one.clone(), known),
            (None, Some((until, unreached))) => Next::Waits(until, unreached),
            (None, None) => Next::Nobody,
        }
    }

    /// The Session goes on with `next` in the place of the account of `key`, or the Model of `ask`
    /// alone does ([`State::lends`]): the line of the move, the first time it goes on from there.
    fn goes_on(
        &self,
        state: &mut State,
        ask: &Ask<'_>,
        key: &Credential,
        next: &Credential,
        why: Option<Why>,
        extra: bool,
    ) -> Option<String> {
        let provider = ask.provider.id();
        let (from, to) = (place(provider, key)?, place(provider, next)?);
        self.0.mask.include(provider, next);
        let first = match state.lends(&from, &to, ask.model, why.as_ref()) {
            true => state.lend(&from, &to, ask.model, key, next),
            false => state.moves_on(&from, &to, next),
        };
        if !first {
            return None;
        }
        let (from, to) = (name_of(key), account_limit::goes_on(name_of(next), extra));
        let to = to.as_str();
        let line = match why {
            Some(Why::Limit(reached)) => account_limit::moved(from, &reached, to),
            Some(Why::SignedOut | Why::Lacks) => account_limit::passed_over(from, to),
            Some(Why::Unready) => account_limit::not_ready(from, to),
            None => account_limit::moved(from, &Reached::default(), to),
        };
        state.lines.push((provider.to_owned(), line.clone()));
        Some(line)
    }

    /// The person chose the account of `key` for `provider`: it is tried whatever is known about it.
    /// An API key and the environment's key are for the conversation: the Turn or the summary that
    /// waits, by itself or for a sub-agent, goes on with the key, and so does all it waits for and
    /// what the conversation starts from then on. The agents at work in the background and what they
    /// start stay with the subscriptions, for each request on a key costs money.
    pub(super) fn chose(&self, provider: &str, key: Option<&Credential>) {
        let saved = self.0.saved.as_ref();
        let on = saved.is_some_and(|saved| saved.switches(provider));
        let mut state = self.state();
        state.put.retain(|(_, id, _)| id != provider);
        state.keys.retain(|(id, _)| id != provider);
        let apart = key.is_some_and(|key| is_apart(provider, key));
        if let Some(key) = key {
            let waiting = state.waiting.iter();
            let put = waiting
                .filter(|waiting| waiting.provider == provider)
                .filter_map(|waiting| {
                    let stop = &waiting.interrupt;
                    // Of a run in the background all its requests go on there, and not the one that
                    // waits alone.
                    let background = (!apart).then(|| stop.of_run());
                    stop.conversations().or(background)
                })
                .map(|stop| (stop, provider.to_owned(), key.clone()))
                .collect();
            state.put = [std::mem::take(&mut state.put), put].concat();
        }
        state.moves.retain(|(id, _)| id != provider);
        if apart {
            let key = key.filter(|_| on);
            let key = key.map(|key| (provider.to_owned(), key.clone()));
            state.keys.extend(key);
            return;
        }
        state.uses(provider, key);
        if let Some(at) = key.and_then(|key| place(provider, key)) {
            state.left.retain(|left| *left != at);
            for lent in &mut state.lent {
                lent.left.retain(|left| *left != at);
            }
            state.spent.retain(|spent| spent.place != at);
            state.trials.retain(|(trial, _)| *trial != at);
            state.chosen.push(at);
        }
    }

    /// The Session lost its account of `provider`.
    pub(super) fn lost(&self, provider: &str) {
        let mut state = self.state();
        state.keys.retain(|(id, _)| id != provider);
        state.uses(provider, None);
        state.lent.retain(|lent| lent.provider != provider);
        state.moves.retain(|(id, _)| id != provider);
    }

    /// The moves since the last look, and their lines.
    fn taken(&self) -> Moves {
        let mut state = self.state();
        let moves = std::mem::take(&mut state.moves);
        (moves, std::mem::take(&mut state.lines))
    }
}

impl Chat {
    /// What the Session knows of its Providers' accounts.
    pub fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    /// Takes up the accounts that a limit moved the Session to, as if the person had chosen each
    /// for this Session, and returns the lines that tell of the moves, each with its Provider. A
    /// Session that the person put on a key stays there while its sub-agents move.
    pub fn follow_moves(&mut self) -> Vec<(String, String)> {
        let (moves, lines) = self.accounts.taken();
        for (provider, key) in moves {
            let used = self.credential(&provider).ok().flatten();
            if used.is_some_and(|(used, _)| is_apart(&provider, &used)) {
                continue;
            }
            self.subscriptions.retain(|(id, _)| *id != provider);
            if key.authorization.is_some() {
                let billing = key.plan_billing(&provider);
                self.subscriptions.push((provider.clone(), billing));
            }
            let label = key.account_label.clone().unwrap_or_default();
            self.selected_accounts.retain(|(id, _, _)| *id != provider);
            self.selected_accounts.push((provider, label, key));
        }
        lines
    }
}

mod goes_along;
#[cfg(test)]
mod tests;
