//! A Turn has a bounded list of destinations. Pin the responder for tools; only a Combo with
//! `continueTurn` moves a tool follow-up on to its next target, and sends a Turn's first request
//! to any of its targets.
use super::*;
use crate::application::combo::{Combo, SelectionState, Strategy, TargetStatus};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// The target that returned a Turn's first reply, once one has: its Provider, account and Model.
pub(super) type FirstReply = Arc<OnceLock<(Arc<dyn Provider>, Credential, String)>>;

#[derive(Default)]
struct Runtime {
    state: SelectionState,
    slots: HashMap<String, usize>,
}

fn account(provider: &str, id: Option<&str>) -> String {
    format!("{provider}:{}", id.unwrap_or("public"))
}

#[derive(Clone)]
struct Destination {
    account: String,
    provider: Arc<dyn Provider>,
    model: String,
    key: Credential,
}

impl Destination {
    fn label(&self) -> &str {
        self.key
            .account_label
            .as_deref()
            .or(self.key.account_id.as_deref())
            .unwrap_or("public")
    }

    fn refusal_notice(&self, message: &str, mask: &CredentialMask) -> Delta {
        Delta::AccountRefused(format!(
            "{} account {} refused: {}",
            self.provider.name(),
            self.label(),
            reason(message, mask)
        ))
    }

    /// The line a change-over inside a Turn shows: this destination takes the Turn over after
    /// the previous one failed with `message`.
    fn continuing_notice(&self, message: &str, mask: &CredentialMask) -> Delta {
        Delta::AccountRefused(format!(
            "Continuing on {} account {}: {}",
            self.provider.name(),
            self.label(),
            reason(message, mask)
        ))
    }
}

/// The reason of the change-over's line when a Turn's first request goes to another account than
/// the Session's recipient because the Combo's order for the Turn starts there.
const FIRST_IN_ORDER: &str = "First in the Combo's order for this Turn.";

/// The reason of the change-over's line when a second call of a Turn's first request, after a
/// failed one, sends the request again to the account it ended on, another than the recipient's.
const TRIED_AGAIN: &str = "The Turn's request is tried again.";

/// `message` masked with `mask`, its control characters replaced by spaces, cut at 512
/// characters.
fn reason(message: &str, mask: &CredentialMask) -> String {
    let reason: String = mask
        .redact(message)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(512)
        .collect();
    reason.trim().to_owned()
}

pub(super) struct ComboRun {
    combo: Combo,
    destinations: Vec<Destination>,
    runtime: Arc<Mutex<Runtime>>,
    pending: Option<Attempts>,
    approved: Option<Attempts>,
    last: Arc<AtomicUsize>,
    /// [`ComboRun::attempts`] saw the Session empty: the Session began under this run. A new
    /// run, as `reset_combo` makes for another Session, has not.
    began_empty: bool,
    /// A clone of the Chat's `credential_mask`, in which `select_combo` registered the keys of
    /// all the targets; it also holds the Session's.
    mask: CredentialMask,
}

pub(super) struct Attempts {
    limits: Option<Box<dyn ComboLimits>>,
    runtime: Arc<Mutex<Runtime>>,
    next: Mutex<Option<SelectionState>>,
    /// The Turn's attempt order. The slots before `current` were attempted in this Turn.
    routes: Vec<(usize, Destination)>,
    /// How many routes the Turn's first request may use: all in an empty Session or with
    /// `consented`, otherwise those of the first route's account.
    first_routes: usize,
    /// [`ComboRun::change_over_consented`] for this Turn.
    change_over: bool,
    /// The Turn's first request goes under the standing consent: a Session with history that
    /// began under this run or whose recipient this run recorded, and
    /// [`ComboRun::change_over_consented`].
    consented: bool,
    /// With `consented`, the account of the Session's recipient when this run recorded one: a
    /// first request of this Turn that goes to another account is a change-over. `None`
    /// otherwise.
    recipient: Option<String>,
    /// The mask both notice lines take their reason through: [`ComboRun::mask`].
    mask: CredentialMask,
    /// The slot plus one of the target the last request went to while no request of this Turn
    /// returned a reply, then of the last target that returned one.
    current: AtomicUsize,
    /// A request of this Turn returned a reply. Only then may a request change over.
    answered: AtomicBool,
    /// Where the requests that wait for the Turn's first reply go, such as the Session's title
    /// request. It stays through later change-overs.
    first_reply: FirstReply,
    /// The target that last returned a reply: the Session's recipient.
    last: Arc<AtomicUsize>,
}

impl Chat {
    /// Describe resolved accounts without connecting a Provider or selecting a Model.
    pub fn combo_billing(combo: &Combo, keys: &[Credential]) -> Billing {
        combined_billing(
            combo
                .targets
                .iter()
                .zip(keys)
                .map(|(target, key)| target_billing(&target.provider, key)),
        )
    }

    pub fn pending_combo(&self) -> Option<String> {
        let run = self.combo.as_ref()?;
        let t = run
            .combo
            .targets
            .get(run.pending.as_ref()?.routes.first()?.0)?;
        Some(format!(
            "{}::{} ({})",
            t.provider,
            t.model,
            t.account.as_deref().unwrap_or("public")
        ))
    }

    pub fn answer_combo(&mut self, accept: bool) {
        if let Some(run) = &mut self.combo {
            run.approved = run.pending.take().filter(|_| accept);
        }
    }
    pub(super) fn sync_combo(&mut self) {
        if let Some(model) = self.combo_model() {
            self.session.record_responder(model);
        }
    }
    /// The names of the Providers of `combo` that an empty Session is not on, when what its
    /// earlier work still reports could go there ([`Chat::expect_reports`]): [`Chat::select_combo`]
    /// needs the person's consent for them first.
    pub fn combo_reports_to(&self, combo: &Combo) -> Vec<String> {
        if !self.has_reports() || !self.session.is_empty() {
            return Vec::new();
        }
        let active = self.active().map(|model| model.provider.clone());
        let own = active.map(|provider| self.own_providers(&provider));
        let mut names: Vec<String> = Vec::new();
        for target in &combo.targets {
            let is_own = (own.iter()).any(|own| own.contains(&target.provider));
            let name = self.name(&target.provider).unwrap_or(&target.provider);
            if !is_own && !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        names
    }

    pub fn select_combo(
        &mut self,
        combo: Combo,
        keys: Vec<Credential>,
    ) -> Result<ModelRef, String> {
        if !self.session.is_empty() {
            return Err(
                "Start a new Session before selecting a Combo with different recipients.".into(),
            );
        }
        if combo.targets.len() != keys.len() || keys.is_empty() {
            return Err("Missing Combo accounts.".into());
        }
        let destinations = combo
            .targets
            .iter()
            .zip(keys)
            .map(|(t, mut key)| {
                key.combo = true;
                let provider = self
                    .provider(&t.provider)
                    .cloned()
                    .ok_or_else(|| format!("Unknown provider: {}", t.provider))?;
                Ok(Destination {
                    account: account(&t.provider, t.account.as_deref()),
                    provider,
                    model: t.model.clone(),
                    key: key.track_rotation(&self.credential_mask),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let first = &destinations[0];
        let model = ModelRef {
            provider: first.provider.id().to_owned(),
            id: first.model.clone(),
        };
        let catalog = first.provider.connect(&first.key)?;
        for destination in &destinations {
            self.credential_mask
                .include(destination.provider.id(), &destination.key);
        }
        self.gain_access(&model.provider, catalog);
        self.session.choose(model.clone());
        self.combo = Some(ComboRun::new(
            combo,
            destinations,
            self.credential_mask.clone(),
        ));
        Ok(model)
    }

    pub fn combo_name(&self) -> Option<&str> {
        Some(&self.combo.as_ref()?.combo.name)
    }

    pub fn initial_combo_provider(&self) -> Option<&str> {
        Some(self.combo.as_ref()?.destinations.first()?.provider.id())
    }

    /// The Providers the conversation itself goes to: those of a Combo's targets, or `recipient`.
    pub(super) fn own_providers(&self, recipient: &str) -> Arc<[String]> {
        match &self.combo {
            Some(run) => (run.destinations.iter())
                .map(|to| to.provider.id().to_owned())
                .collect(),
            None => Arc::from([recipient.to_owned()]),
        }
    }

    /// A different Session starts with the configured targets and no prior
    /// responder, dispatch plan or approval. Keep the existing connections.
    pub fn reset_combo(&mut self) {
        if let Some(run) = self.combo.take() {
            let first = &run.destinations[0];
            self.session.choose(ModelRef {
                provider: first.provider.id().to_owned(),
                id: first.model.clone(),
            });
            self.combo = Some(ComboRun::new(run.combo, run.destinations, run.mask));
        }
    }

    /// The active Combo's name and strategy as the shell displays them.
    pub fn active_combo(&self) -> Option<(String, &'static str)> {
        let run = self.combo.as_ref()?;
        let strategy = match run.combo.strategy {
            Strategy::Priority => "In order (priority)",
            Strategy::Weighted => "Weighted",
            Strategy::RoundRobin => "Round robin",
            Strategy::ResetAware => "Reset aware",
            Strategy::QuotaShare => "Quota share",
            Strategy::QuotaWeighted => "Quota weighted",
        };
        Some((run.combo.name.clone(), strategy))
    }

    pub fn combo_model(&self) -> Option<ModelRef> {
        let run = self.combo.as_ref()?;
        let d = run.destinations.get(run.last.load(Ordering::Acquire))?;
        Some(ModelRef {
            provider: d.provider.id().into(),
            id: d.model.clone(),
        })
    }
}

fn target_billing(provider: &str, key: &Credential) -> Billing {
    if provider == "opencode-free" {
        Billing::Public
    } else if key.authorization.is_some() {
        key.plan_billing(provider)
    } else {
        Billing::ApiUsage
    }
}

fn combined_billing(mut kinds: impl Iterator<Item = Billing>) -> Billing {
    let first = kinds.next().unwrap_or(Billing::ApiUsage);
    if kinds.all(|kind| kind == first) {
        first
    } else {
        Billing::Mixed
    }
}

impl ComboRun {
    fn new(combo: Combo, destinations: Vec<Destination>, mask: CredentialMask) -> Self {
        Self {
            combo,
            destinations,
            runtime: Arc::default(),
            pending: None,
            approved: None,
            last: Arc::new(AtomicUsize::new(usize::MAX)),
            began_empty: false,
            mask,
        }
    }

    /// Helpers may only use the account that received the last Turn.
    pub(super) fn responder(&self, provider: &str) -> Option<(Arc<dyn Provider>, Credential)> {
        let d = self.destinations.get(self.last.load(Ordering::Acquire))?;
        (d.provider.id() == provider).then(|| (d.provider.clone(), d.key.clone()))
    }

    pub(super) fn includes(&self, provider: &str, id: &str) -> bool {
        self.combo
            .targets
            .iter()
            .any(|t| t.provider == provider && t.account.as_deref() == Some(id))
    }
    fn destination_billing(d: &Destination) -> Billing {
        target_billing(d.provider.id(), &d.key)
    }
    pub(super) fn billing(&self) -> Billing {
        combined_billing(self.destinations.iter().map(Self::destination_billing))
    }
    pub(super) fn billing_kinds(&self) -> Vec<Billing> {
        let mut kinds: Vec<Billing> = Vec::new();
        for destination in &self.destinations {
            let billing = Self::destination_billing(destination);
            if !kinds.contains(&billing) {
                kinds.push(billing);
            }
        }
        kinds
    }

    pub(super) fn attempts(
        &mut self,
        empty: bool,
        store: &dyn CredentialStore,
    ) -> Result<Attempts, Denied> {
        if let Some(plan) = self.approved.take() {
            return Ok(plan);
        }
        if empty {
            self.began_empty = true;
        }
        let limits = store.combo_limits();
        let runtime = self.runtime.lock().unwrap();
        let now = SystemTime::now();
        let selection = runtime.state.select(
            &self.combo,
            now,
            |t| {
                let key = account(&t.provider, t.account.as_deref());
                let destination = self
                    .destinations
                    .iter()
                    .find(|d| d.account == key && d.model == t.model)?;
                if limits
                    .as_ref()
                    .is_some_and(|cache| cache.blocked(&t.provider, &destination.key, &t.model))
                {
                    return None;
                }
                Some(TargetStatus {
                    quota: match self.combo.strategy {
                        Strategy::QuotaShare | Strategy::ResetAware | Strategy::QuotaWeighted => {
                            store.quota(&t.provider, &destination.key, &t.model)
                        }
                        _ => None,
                    },
                    in_flight: runtime.slots.get(&key).copied().unwrap_or_default(),
                })
            },
            || {
                let mut h = RandomState::new().build_hasher();
                h.write_u8(1);
                (h.finish() >> 11) as f64 / ((1u64 << 53) as f64)
            },
        );
        let first = *selection.order.first().ok_or(Denied::NoModel)?;
        let previous = self.last.load(Ordering::Acquire);
        // The standing consent covers the first request of a Turn in a Session with history only
        // when the Session began under this run or its recipient is a target this run recorded.
        let recipient = self.destinations.get(previous).map(|d| d.account.clone());
        let consented =
            !empty && self.change_over_consented() && (self.began_empty || recipient.is_some());
        let mut next = runtime.state.clone();
        next.record_dispatch(&selection, first);
        let plan = Attempts {
            limits,
            routes: selection
                .order
                .iter()
                .map(|&i| (i, self.destinations[i].clone()))
                .collect(),
            first_routes: selection
                .order
                .iter()
                .take_while(|&&i| empty || consented || self.same_account(first, i))
                .count(),
            change_over: self.change_over_consented(),
            consented,
            recipient: recipient.filter(|_| consented),
            mask: self.mask.clone(),
            current: AtomicUsize::new(0),
            answered: AtomicBool::new(false),
            first_reply: FirstReply::default(),
            last: self.last.clone(),
            runtime: self.runtime.clone(),
            next: Mutex::new(Some(next)),
        };
        // The first request of a Turn sends the history to a new account only with consent.
        if !empty && !consented && !self.same_account(previous, first) {
            self.pending = Some(plan);
            return Err(Denied::OtherProvider {
                recipient: self.combo.targets[first].provider.clone(),
                active: self
                    .combo
                    .targets
                    .get(previous)
                    .map(|t| t.provider.clone())
                    .unwrap_or_default(),
            });
        }
        Ok(plan)
    }

    /// The consent a change-over needs. After a tool round, a request that fails before any
    /// content may move the Turn to the next target of this Combo, and the first request of a
    /// Turn in a Session with history that began under this run, or whose recipient this run
    /// recorded, may go to any of its targets and move on through the Turn's attempt order; each
    /// such target then receives the conversation so far without a question, in the shell and in
    /// print mode, only when the Combo the Session runs on carries its own `continueTurn`
    /// setting: the user's standing consent for its own targets. Nothing else gives it; without
    /// it, and in another Session until this run recorded its recipient, the first request of a
    /// Turn keeps the check above.
    fn change_over_consented(&self) -> bool {
        self.combo.continue_turn
    }

    fn same_account(&self, i: usize, j: usize) -> bool {
        self.combo.targets.get(i).is_some_and(|a| {
            let b = &self.combo.targets[j];
            a.provider == b.provider && a.account == b.account
        })
    }
}

fn deadline(answer: &crate::domain::turn::Answer, now: u64) -> Option<u64> {
    if answer.status != 429 || answer.is_service_restriction() {
        return None;
    }
    let reset = answer.limit.as_ref().and_then(|limit| limit.reset);
    let retry = answer.retry_after.as_deref().and_then(|value| {
        let value = value.trim();
        if value.bytes().all(|b| b.is_ascii_digit()) {
            return Some(now.saturating_add(value.parse().ok()?));
        }
        time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc2822)
            .ok()?
            .unix_timestamp()
            .try_into()
            .ok()
    });
    reset.max(retry).filter(|until| *until > now)
}

impl Attempts {
    pub(super) fn responder(&self) -> Option<(&dyn Provider, &Credential, &str)> {
        let slot = self.current.load(Ordering::Acquire).checked_sub(1)?;
        let (_, destination) = self.routes.get(slot)?;
        Some((&*destination.provider, &destination.key, &destination.model))
    }

    /// The [`Attempts::responder`] the Turn's background sub-agents send on.
    pub(super) fn responding(&self) -> Option<(Arc<dyn Provider>, Credential, String)> {
        let slot = self.current.load(Ordering::Acquire).checked_sub(1)?;
        let (_, destination) = self.routes.get(slot)?;
        let provider = destination.provider.clone();
        Some((provider, destination.key.clone(), destination.model.clone()))
    }

    /// A first request to `d` is a change-over under the standing consent: it sends the history
    /// to another account than the Session's recipient.
    fn changes_over(&self, d: &Destination) -> bool {
        self.recipient
            .as_ref()
            .is_some_and(|recipient| *recipient != d.account)
    }

    pub(super) fn first_reply(&self) -> FirstReply {
        self.first_reply.clone()
    }

    pub(super) fn first(&self) -> (Arc<dyn Provider>, Credential, String) {
        let d = &self.routes[0].1;
        (d.provider.clone(), d.key.clone(), d.model.clone())
    }
    pub(super) fn send(
        &self,
        request: Request,
        inventory: Option<&Inventory>,
        removed: &Mutex<crate::domain::image::Removed>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        // Until a request of this Turn returned a reply, every request is a first request, a
        // second call after a failed one too, and stays inside `first_routes`.
        let answered = self.answered.load(Ordering::Acquire);
        let current = self.current.load(Ordering::Acquire);
        let mut slot = current.saturating_sub(1);
        // A first request that starts on another account than the Session's recipient is a
        // change-over too, and shows its line; so does a second call after a failed one that
        // ended on such an account, before it sends there again.
        let mut starting = self
            .routes
            .get(slot)
            .filter(|(_, d)| !answered && self.changes_over(d))
            .map(|(_, d)| {
                let why = if current == 0 {
                    FIRST_IN_ORDER
                } else {
                    TRIED_AGAIN
                };
                d.continuing_notice(why, &self.mask)
            });
        while let Some((index, d)) = self.routes.get(slot) {
            if interrupt.is_set() {
                return Err(TurnError::Interrupted);
            }
            if let Some(line) = starting.take() {
                delta(line);
            }
            let mut request = request.clone();
            request.model.clone_from(&d.model);
            if let Some(inventory) = inventory {
                request.tools = inventory.offered(&d.model);
            }
            {
                let mut runtime = self.runtime.lock().unwrap();
                if let Some(next) = self.next.lock().unwrap().take() {
                    runtime.state = next;
                }
                *runtime.slots.entry(d.account.clone()).or_default() += 1;
            }
            let content = std::cell::Cell::new(false);
            let result = dispatch(
                &*d.provider,
                &d.key,
                &mut request,
                removed,
                &mut |part| {
                    if !matches!(part, Delta::Retry(_) | Delta::Resent) {
                        content.set(true);
                    }
                    delta(part)
                },
                &mut |e| {
                    if !matches!(e, Event::Retry(_)) {
                        content.set(true);
                    }
                    event(e)
                },
                interrupt,
            );
            *self
                .runtime
                .lock()
                .unwrap()
                .slots
                .get_mut(&d.account)
                .unwrap() -= 1;
            if let Err(TurnError::Answered(a) | TurnError::Overloaded(a)) = &result {
                let now = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                if let (Some(cache), Some(reset)) = (&self.limits, deadline(a, now)) {
                    let model = a
                        .limit
                        .as_ref()
                        .filter(|limit| limit.claim == "model")
                        .map(|_| d.model.as_str());
                    // The Combo passes the account over whatever the family is.
                    let family = a.reached.as_ref().and_then(|reached| reached.family());
                    cache.remember_of(d.provider.id(), &d.key, model, family, reset);
                }
                let moves_on = !a.is_service_restriction()
                    && (a.account_refused || matches!(a.status, 429 | 500..=599))
                    && !content.get()
                    && !interrupt.is_set();
                let first_request = !answered && slot + 1 < self.first_routes;
                if moves_on && (first_request || (answered && self.change_over)) {
                    // The change-over follows the Turn's attempt order from the last target
                    // that answered, or for a first request from the target that failed.
                    if let Some((_, next)) = self.routes.get(slot + 1) {
                        // A Go limit can change billing even on the first prompt in an empty
                        // Session. Announce the move without quoting the Provider's response.
                        if a.status == 429 && d.provider.id() == "opencode-go" {
                            delta(next.continuing_notice("HTTP 429", &self.mask));
                        } else if answered || self.changes_over(next) {
                            delta(next.continuing_notice(&a.message, &self.mask));
                        } else if a.account_refused {
                            delta(d.refusal_notice(&a.message, &self.mask));
                        }
                        slot += 1;
                        continue;
                    }
                }
            }
            if result.is_ok() {
                self.first_reply
                    .get_or_init(|| (d.provider.clone(), d.key.clone(), d.model.clone()));
                self.answered.store(true, Ordering::Release);
                self.current.store(slot + 1, Ordering::Release);
                self.last.store(*index, Ordering::Release);
            } else if !answered {
                // A failed first request records the target it ended on, as before, without the
                // standing consent, so in an empty Session with the setting or without: that
                // target is one the first request may use. With it, as a failed tool follow-up,
                // it records nothing, so that a change-over's target that did not answer is no
                // recipient.
                self.current.store(slot + 1, Ordering::Release);
                if !self.consented {
                    self.last.store(*index, Ordering::Release);
                }
            }
            return result;
        }
        Err(TurnError::Invalid("No eligible Combo destination.".into()))
    }
}

#[test]
fn combo_deadline_uses_the_later_future_time() {
    use crate::domain::turn::{Answer, Limit};
    let mut answer = Answer {
        status: 429,
        limit: Some(Limit {
            claim: "model".into(),
            reset: Some(90),
        }),
        retry_after: Some("300".into()),
        ..Default::default()
    };
    assert_eq!(deadline(&answer, 100), Some(400));
    answer.limit.as_mut().unwrap().reset = Some(500);
    assert_eq!(deadline(&answer, 100), Some(500));
    answer.retry_after = Some("Thu, 01 Jan 1970 00:10:00 GMT".into());
    assert_eq!(deadline(&answer, 100), Some(600));
    assert_eq!(deadline(&answer, 601), None);
}
