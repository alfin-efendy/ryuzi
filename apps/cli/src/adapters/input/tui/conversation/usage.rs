use super::*;
use crate::adapters::output::plan::render_account_usage;
use serde_json::{json, Value};

/// The local /cost snapshot stays open while the Turn continues (q-slash).
/// Only count completed replies. The shell has no price for an unpriced Model.
pub(super) struct SessionUsage {
    opened: Instant,
    pub(super) cached: Option<(ModelRef, Instant)>,
    pub(super) dismissed_until: Option<Instant>,
    api: Duration,
    pub(super) prompt_id: Option<String>,
    replies: usize,
    last: Option<turn::ContextUsage>,
    pub(super) models: std::collections::BTreeMap<String, turn::Usage>,
    pub(super) added: usize,
    pub(super) removed: usize,
}

impl SessionUsage {
    pub(super) fn new() -> Self {
        Self {
            opened: Instant::now(),
            cached: None,
            dismissed_until: None,
            api: Duration::ZERO,
            prompt_id: None,
            replies: 0,
            last: None,
            models: Default::default(),
            added: 0,
            removed: 0,
        }
    }

    pub(super) fn add(&mut self, reply: ReplyUsage) {
        self.api += reply.elapsed;
        self.replies += 1;
        self.last = Some(reply.tokens.context());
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

impl Conversation {
    pub(in crate::adapters::input::tui) fn status_changes(
        &self,
    ) -> (usize, Option<&str>, Option<String>) {
        let effort = self
            .chat
            .active()
            .and_then(|model| self.effort.level(&model.provider, &model.id).ok().flatten());
        (self.usage.replies, self.chat.model_id(), effort)
    }

    /// Read the same cached windows as /usage, only for the account serving this Model.
    pub(in crate::adapters::input::tui) fn status_account(&self) -> Option<AccountUsage> {
        let model = self.chat.active().filter(|_| !self.chat.is_combo())?;
        let (key, _) = self.chat.credential(&model.provider).ok()??;
        if !key.is_plan() {
            return None;
        }
        plan::cached(AccountUsage::new(&model.provider, "", true), &key)
    }

    /// The local part of gBo. A permission change schedules another run, but unlike
    /// a tool hook the status command does not receive permission_mode.
    pub(in crate::adapters::input::tui) fn status_input(&self) -> Value {
        let u = &self.usage;
        let (_, model, effort) = self.status_changes();
        let total = u
            .models
            .values()
            .cloned()
            .fold(turn::Usage::default(), |a, b| a + b);
        let window = self.chat.context_window();
        let tokens = u.last.and_then(|last| last.tokens());
        let mut input = json!({
            "cost":{
                "total_cost_usd": self.turns.total().to_string().parse::<serde_json::Number>().ok(),
                "total_duration_ms": u.opened.elapsed().as_millis(),
                "total_api_duration_ms": u.api.as_millis(),
                "total_lines_added": u.added, "total_lines_removed": u.removed
            },
            "context_window":context_window(u.last, window),
            "exceeds_200k_tokens":tokens.is_some_and(|n|n>200_000),
            "thinking":{"enabled":!matches!(effort.as_deref(),Some("none"))},
            "fast_mode":false,
            "output_style":{"name":"default"}
        });
        if let Some(id) = model {
            input["model"] = json!({"id":id,"display_name":id});
        }
        if let Some(level) = effort {
            input["effort"] = json!({"level":level});
        }
        if let Some(id) = &u.prompt_id {
            input["prompt_id"] = json!(id);
        }
        if let Some(name) = &self.session_name {
            input["session_name"] = json!(name);
        }
        if let Some(last) = u.last {
            let read = total.cache_read_input_tokens;
            let written = total.cache_creation_input_tokens;
            let observed = read > 0 || written > 0;
            let mut cache = json!({
                "requests":u.replies, "caching_observed":observed,
                "cache_write_tokens":written,
                "recache_tokens_if_cold":last.input_tokens + last.cache_creation_input_tokens + last.cache_read_input_tokens
            });
            // wBo with no cache activity. The Provider gives token counts, not
            // expiry or miss attribution for an active cache.
            if !observed {
                cache = json!({
                    "warm":false, "caching_observed":false, "ttl":"5m", "expires_at":null,
                    "requests":u.replies, "misses":0, "expected_rebuilds":0, "hit_ratio":0,
                    "cache_write_tokens":0, "miss_recache_tokens":0, "last_miss_at":null,
                    "last_miss_cause":null, "miss_causes":{}, "recache_tokens_if_cold":last.input_tokens
                });
            }
            input["prompt_cache"] = cache;
        }
        input
    }
}

/// eti: the last reply's context, its input counted with both cache counts, and Mws's share
/// of the window.
pub(super) fn context_window(last: Option<turn::ContextUsage>, size: Option<u64>) -> Value {
    let input = last.map(|last| {
        last.input_tokens + last.cache_creation_input_tokens + last.cache_read_input_tokens
    });
    let used = input
        .zip(size.filter(|n| *n != 0))
        .map(|(tokens, size)| ((tokens as f64 * 100. / size as f64).round() as u64).min(100));
    let mut window = json!({
        "total_input_tokens": input.unwrap_or_default(),
        "total_output_tokens": last.map_or(0, |last| last.output_tokens),
        "current_usage": last.map(|last| json!({
            "input_tokens": last.input_tokens, "output_tokens": last.output_tokens,
            "cache_creation_input_tokens": last.cache_creation_input_tokens,
            "cache_read_input_tokens": last.cache_read_input_tokens
        })),
        "used_percentage": used,
        "remaining_percentage": used.map(|p| 100 - p)
    });
    if let Some(size) = size {
        window["context_window_size"] = json!(size);
    }
    window
}

pub(super) fn read_plan(
    store: &Protected,
    account: AccountUsage,
    saved: &Credential,
    stop: &Interrupt,
    fetch: impl FnOnce(AccountUsage, &Credential, &Interrupt) -> Result<AccountUsage, String>,
) -> Result<PlanReply, String> {
    let key = accounts::usage_key(store, &account.provider, saved, stop)?;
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
