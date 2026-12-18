use super::*;
use crate::adapters::output::plan::render_account_usage;

/// The local /cost snapshot stays open while the Turn continues (q-slash).
/// Only count completed replies. The shell has no price for an unpriced Model.
pub(super) struct SessionUsage {
    opened: Instant,
    pub(super) cached: Option<(ModelRef, Instant)>,
    pub(super) dismissed_until: Option<Instant>,
    api: Duration,
    pub(super) models: std::collections::BTreeMap<String, turn::Usage>,
    pub(super) added: usize,
    pub(super) removed: usize,
}

pub(super) struct ReplyUsage {
    model: String,
    tokens: turn::Usage,
    elapsed: Duration,
}

impl From<&turn::Reply> for ReplyUsage {
    fn from(reply: &turn::Reply) -> Self {
        Self {
            model: reply.model.clone(),
            tokens: reply.usage.clone(),
            elapsed: reply
                .timeline
                .finished
                .saturating_duration_since(reply.timeline.sent),
        }
    }
}

impl SessionUsage {
    pub(super) fn new() -> Self {
        Self {
            opened: Instant::now(),
            cached: None,
            dismissed_until: None,
            api: Duration::ZERO,
            models: Default::default(),
            added: 0,
            removed: 0,
        }
    }

    pub(super) fn add(&mut self, reply: ReplyUsage) {
        self.api += reply.elapsed;
        let total = self.models.entry(reply.model).or_default();
        *total = std::mem::take(total) + reply.tokens;
    }

    pub(super) fn rows(&self, now: Instant) -> Vec<String> {
        let wall = duration(now.saturating_duration_since(self.opened));
        let cost = if self.models.is_empty() {
            "$0.0000"
        } else {
            "unavailable"
        };
        let mut rows = vec![
            "  Session".into(),
            format!("  Estimated cost:         {cost}"),
            format!("  Total duration (API):   {}", duration(self.api)),
            format!("  Total duration (wall):  {wall}"),
            format!(
                "  Total code changes:     {} lines added, {} lines removed",
                self.added, self.removed
            ),
            "  Usage by model:".into(),
        ];
        if self.models.is_empty() {
            // q-slash includes an auxiliary request which we do not send.
            rows.push("  claude-haiku-5-5:       usage and cost unavailable".into());
        }
        for (model, counts) in &self.models {
            rows.push(format!(
                "  {:<24}{} input, {} output, {} cache read, {} cache write (cost unavailable)",
                format!("{model}:"),
                counts.input_tokens,
                counts.output_tokens,
                counts.cache_read_input_tokens,
                counts.cache_creation_input_tokens
            ));
        }
        rows
    }
}

pub(super) fn read_plan(
    store: &Protected,
    account: AccountUsage,
    saved: &Credential,
    stop: &Interrupt,
    fetch: impl FnOnce(AccountUsage, &Credential, &Interrupt) -> Result<AccountUsage, String>,
) -> Result<PlanReply, String> {
    let key = store.plan_key(&account.provider, saved, stop)?;
    fetch(account, &key, stop).map(PlanReply::Reading)
}

pub(super) enum PlanReply {
    Reading(AccountUsage),
    Redeemed(String),
}

type PlanRequest = dyn Fn(Option<&str>, &Interrupt) -> Result<PlanReply, String> + Send + Sync;
pub(super) struct PlanUsage {
    pub(super) account: AccountUsage,
    request: Arc<PlanRequest>,
    interrupt: Interrupt,
    pub(super) pending: Option<Receiver<Result<PlanReply, String>>>,
    pub(super) redeeming: bool,
    pub(super) result: Option<String>,
}

impl PlanUsage {
    pub(super) fn start(
        account: AccountUsage,
        request: impl Fn(Option<&str>, &Interrupt) -> Result<PlanReply, String> + Send + Sync + 'static,
    ) -> Self {
        let mut plan = Self {
            account,
            request: Arc::new(request),
            interrupt: Interrupt::default(),
            pending: None,
            redeeming: false,
            result: None,
        };
        plan.send(None);
        plan
    }

    pub(super) fn send(&mut self, choice: Option<String>) -> Option<thread::JoinHandle<()>> {
        let stop = self.interrupt.clone();
        let request = self.request.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.redeeming = choice.is_some();
        self.account.loading();
        thread::Builder::new()
            .spawn(move || {
                if !stop.is_set() {
                    let _ = tx.send(request(choice.as_deref(), &stop));
                }
            })
            .ok()
    }

    pub(super) fn poll(&mut self) -> bool {
        let Some(pending) = &self.pending else {
            return false;
        };
        let reply = match pending.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("unavailable".into()),
            Ok(reply) => reply,
        };
        self.pending = None;
        match reply {
            Ok(PlanReply::Reading(account)) => self.account = account,
            Err(_) if !self.redeeming => self.account.failed(),
            Ok(PlanReply::Redeemed(message)) | Err(message) => {
                self.result = Some(message);
                self.send(None);
            }
        }
        true
    }
}

pub(super) fn plan_rows(plans: &[PlanUsage], width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut number = 0;
    for plan in plans {
        rows.push(String::new());
        for line in render_account_usage(&plan.account, false) {
            rows.extend(wrap::hard(&format!("  {line}"), width));
        }
        for credit in &plan.account.choices {
            number += 1;
            rows.extend(wrap::hard(
                &format!("    {number}. {}", credit.description()),
                width,
            ));
        }
        if plan.redeeming {
            rows.extend(wrap::hard("    redeeming…", width));
        }
        if let Some(result) = &plan.result {
            for line in result.lines() {
                rows.extend(wrap::hard(&format!("    {line}"), width));
            }
        }
    }
    rows
}

// Ryuzi's reset picker freezes the order so late reads cannot shift the selection.
pub(super) struct CreditPicker {
    choices: Vec<(usize, usize)>,
    focus: usize,
    pub(super) confirm: bool,
}

impl CreditPicker {
    pub(super) fn open(plans: &[PlanUsage]) -> Option<Self> {
        let choices: Vec<_> = plans
            .iter()
            .enumerate()
            .flat_map(|(account, plan)| {
                (0..plan.account.choices.len()).map(move |credit| (account, credit))
            })
            .collect();
        (!choices.is_empty()).then_some(Self {
            choices,
            focus: 0,
            confirm: false,
        })
    }

    pub(super) fn key(&mut self, key: Key) -> Option<(usize, usize)> {
        match key {
            Key::Enter if self.confirm => return Some(self.choices[self.focus]),
            Key::Enter => self.confirm = true,
            Key::Esc => self.confirm = false,
            _ if self.confirm => {}
            Key::Up => self.focus = self.focus.saturating_sub(1),
            Key::Down => self.focus = (self.focus + 1).min(self.choices.len() - 1),
            Key::Char(c @ '1'..='9') => {
                let index = (c as u8 - b'1') as usize;
                if index < self.choices.len() {
                    self.focus = index;
                }
            }
            _ => {}
        }
        None
    }

    pub(super) fn rows(&self, plans: &[PlanUsage], width: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width)];
        rows.extend(wrap::hard("  Plan usage", width));
        if let Some(plan) = plans.iter().find(|plan| plan.redeeming) {
            rows.extend(wrap::hard(&format!("  {}", plan.account.header()), width));
            rows.extend(wrap::hard("    redeeming…", width));
            rows.push(String::new());
            rows.extend(wrap::hard("  Esc to go back", width));
            return rows;
        }
        for (i, &(account, credit)) in self.choices.iter().enumerate() {
            let plan = &plans[account];
            if credit == 0 {
                rows.extend(wrap::hard(&format!("  {}", plan.account.header()), width));
            }
            let mark = if i == self.focus { '❯' } else { ' ' };
            rows.extend(wrap::hard(
                &format!(
                    "  {mark} {}. {}",
                    i + 1,
                    plan.account.choices[credit].description()
                ),
                width,
            ));
        }
        let action = if self.confirm {
            let label = &plans[self.choices[self.focus].0].account.label;
            rows.extend(wrap::hard(
                &format!("  Redeem this reset credit for {label}? It cannot be undone."),
                width,
            ));
            "confirm"
        } else {
            "redeem"
        };
        rows.push(String::new());
        rows.extend(wrap::hard(
            &format!("  Enter to {action} · Esc to go back"),
            width,
        ));
        rows
    }
}

impl Drop for PlanUsage {
    fn drop(&mut self) {
        self.interrupt.set();
    }
}
