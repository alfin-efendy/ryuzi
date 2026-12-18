//! The conversation in the shell (ADR 0001, the original product design "Routing, access and
//! consent"): `/connect` (also `/login`) and `/model` (ADR 0061), the consent panel a
//! transfer of history waits on, and submitted prompts, each sent on its own thread while the
//! spinner runs, with the reply drawn once its text block ends
//! (fixtures/terminal/stream-two-chunks-120x40.json). Wording without a comparator equivalent is
//! Ryuzi's own.

mod background;
mod picker;
mod summarize;

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use super::connect::{self, accounts as account_panel};
use super::draft::Draft;
use super::effort_panel;
use super::hooks_panel;
use super::keys::Key;
use super::mcp_panel;
use super::permissions::{AddDir, Host, Permissions, View};
use super::plan::{entry_rows, Dialog as PlanDialog, Entering};
use super::plugin_panel;
use super::question::Dialog;
use super::rewind::{Decision, Picker, Point};
use super::skills::Invocation;
use super::status::{self, Tab};
use super::tool_hooks::{self, ToolHooks};
use super::view::{self, Entry};
use super::wrap;
use crate::adapters::input::{accounts, combos, debug, failure, selection};
use crate::adapters::output::catalog::{codex_account, Effort, Levels};
use crate::adapters::output::credentials::{Change, Protected};
use crate::adapters::output::plan::{render_account_usage, AccountUsage};
use crate::adapters::output::settings::ModelEdit;
use crate::adapters::output::{enrollment, mcp, plan, process};
use crate::application::chat::{
    replacement, BareLogout, Chat, Credential, Delta, LoginError, LogoutError, Outgoing, Source,
    USER_INTERRUPT,
};
use crate::application::hooks::{self, Hook, Meta};
use crate::application::policy::{Editor, Files, NotSaved};
use crate::application::retry::{Interrupt, Retrying};
use crate::application::session::Recorder;
use crate::application::tools::{
    self, bash, Actions, Answer, Cancel, Effects, Offer, Question, Report, Step, TurnRequest,
    INTERRUPTED, REJECTED,
};
use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::context::{Attachment, Mentioned};
use crate::domain::journal::{self, ModeOrigin, Record, Reopened, RewindSummary};
use crate::domain::model::ModelRef;
use crate::domain::notebook;
use crate::domain::patch::{self, Hunk, Kind};
use crate::domain::permission::{self, Ask, Mode, Places, Rule};
use crate::domain::session::{Choice, Denied, Message};
pub use crate::domain::turn::duration;
use crate::domain::turn::{self, is_blank, Connection, TurnError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PromptFrame {
    Pending,
    Clipped,
    Visible,
}

/// The Actions a Session's Turns run, shared with the thread that runs a Turn.
pub type SharedActions = Arc<Mutex<Actions<Box<dyn Effects + Send>>>>;
/// The Session's journal, shared with the thread that runs a Turn.
type SharedRecorder = Arc<Mutex<Recorder>>;

fn transcript_path(journal: &SharedRecorder) -> Option<std::path::PathBuf> {
    journal
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .transcript_path()
}

type Handoff = Sender<Result<Vec<tools::WaitingPrompt>, String>>;
/// Saves a rule a prompt's second choice allows from now on, in the workspace's local settings.
pub type SaveRule = Box<dyn FnMut(&Rule)>;

/// The spinner's frames, played forward then back as the comparator plays its own on terminals
/// other than Ghostty (static reading of its bundle; the frame is normalized in
/// fixtures/terminal/stream-two-chunks-120x40.json), one every [`SPIN`], a period of Ryuzi's own.
const SPINNER: [char; 12] = ['·', '✢', '*', '✶', '✻', '✽', '✽', '✻', '✶', '*', '✢', '·'];
const SPIN: Duration = Duration::from_millis(120);
/// How long a Turn runs before the spinner shows its elapsed seconds with no reply text yet, as
/// the comparator's did (evidence 4732bd02-3b6b-4d20-b5b0-cdd6bd633eed, claude-b-stream-one-line
/// run 2; its bundle's spinner, static reading).
const TIMER: Duration = Duration::from_millis(16_000);
/// How often the shell looks for a running Turn's events.
const POLL: Duration = Duration::from_millis(40);
/// How long the spinner says how long the thinking took once the next block starts, and how
/// often a running group's first cells blink: Ryuzi's own periods, as the fixture does not
/// compare them (fixtures/terminal/thinking-and-tool-blocks-120x40.json; evidence
/// 133a55e3-7f2b-4e4f-b50d-34051c932a2f).
const THOUGHT_NOTE: Duration = Duration::from_millis(2_000);
const BLINK: Duration = Duration::from_millis(500);
/// The composer's placeholder after a key the Provider refused, and after a server error or a
/// connection that failed (fixtures/terminal/error-401-120x40.json, connection-error-120x40.json).
const FIX_KEY: &str = "Once fixed, resend your message";
const RESEND: &str = "Resend your message to try again";

/// The settings file whose `model` setting decides the default for new sessions, when it is the
/// local or the project file, and that setting: /model names it when it pins another Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub file: String,
    pub model: String,
}

/// Saves a selection as the `model` user setting, the default for new sessions, or says why it
/// was not saved.
pub type Save =
    Box<dyn FnMut(crate::adapters::output::settings::ModelEdit<'_>) -> Result<(), String>>;
/// Reads what a prompt's mentions attach.
pub type Attach = Box<dyn Fn(&str) -> Mentioned>;

pub struct Conversation {
    pub(super) session_name: Option<String>,
    pub(super) session_title: Option<String>,
    chat: Chat,
    pub(super) memory: super::memory::Memory,
    effort: Effort,
    picker: picker::State,
    operation: Option<Operation>,
    #[cfg(test)]
    sign_in_file: Option<std::path::PathBuf>,
    #[cfg(test)]
    pub(super) sign_in_browser: Option<(Sender<String>, Option<u16>)>,
    redemption: Option<thread::JoinHandle<()>>,
    warned_billing: Vec<&'static str>,
    usage: SessionUsage,
    /// A refused batch stays editable until Up takes it back.
    pub(super) queue_paused: bool,
    running: Option<Running>,
    /// Escape returns the draft immediately, but the worker may still own the recorder.
    interrupted: Vec<thread::JoinHandle<()>>,
    panel: Option<Panel>,
    /// The prompts a restore can go back to, oldest first.
    points: Vec<Point>,
    /// Checkpoints written for Turns that never entered this Session's history.
    omitted: Vec<usize>,
    /// How many prompts were started on this journal, the next [`Point::index`].
    prompts: usize,
    pub(super) restored_prompt: Option<String>,
    pub(super) blocked_draft: Option<Draft>,
    pub(super) summary_notice: Option<&'static str>,
    pub(super) previous: Option<String>,
    pub(super) resume: Option<String>,
    approved_command: Option<Invocation>,
    pub(super) debug_log: Option<debug::command::SessionLog>,
    /// The notice under the header naming the file the Session's Model came from, while that
    /// Model is the Session's: its ID and the notice.
    origin: Option<(String, String)>,
    /// Why the launch's configured Model named no Model, which a prompt is refused with until a
    /// Model is selected (ADR 0036).
    launch_error: Option<String>,
    pin: Option<Pin>,
    save: Save,
    detailed: bool,
    /// The composer's placeholder after the last Turn failed, until the next prompt.
    placeholder: Option<&'static str>,
    /// The Actions Turns run, with what saves a prompt's lasting rule; none when the shell
    /// offers no tools.
    actions: Option<(SharedActions, SaveRule)>,
    /// Command hooks of the current Session and its Turns.
    pub(super) hooks: Option<ToolHooks>,
    mcp: McpTools,
    /// The /mcp panel uses the same profile file as the saved server declarations.
    pub(super) mcp_state: Option<std::path::PathBuf>,
    started_servers: Vec<mcp::StartedServer>,
    // Retain the current journal chain until ToolSearch can see the server inventory.
    pub(super) mcp_startup: Option<(mcp::Startup, Vec<Record>)>,
    agents: background::Agents,
    /// Last snapshot before a Turn takes the Actions lock.
    footer_shells: Vec<tools::RunningShell>,
    shell_focus: bool,
    /// The places the Actions judge calls against when the shell opened, which a call's rows
    /// name its file from.
    places: Option<Places>,
    /// The Session's journal, which records each Turn as it runs (ADR 0010, part 4); none when
    /// the Session is not kept.
    journal: Option<SharedRecorder>,
    /// Reads what a submitted prompt's mentions attach; none attaches nothing.
    attach: Option<Attach>,
    /// The footer's mode and the policy shared with the running Turn. The Turn
    /// holds the Actions lock while waiting for replies, but not this one.
    judgement: tools::SharedJudgement,
    /// The Session's policy and working directories as the /permissions panel and /add-dir show
    /// and change them, with the settings files they save changes in; none without Actions.
    policy: Option<Editor>,
}

/// The local /cost snapshot stays open while the Turn continues (q-slash).
/// Only count completed replies. The shell has no price for an unpriced Model.
struct SessionUsage {
    opened: Instant,
    cached: Option<(ModelRef, Instant)>,
    dismissed_until: Option<Instant>,
    api: Duration,
    models: std::collections::BTreeMap<String, turn::Usage>,
    added: usize,
    removed: usize,
}

struct ReplyUsage {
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
    fn new() -> Self {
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

    fn add(&mut self, reply: ReplyUsage) {
        self.api += reply.elapsed;
        let total = self.models.entry(reply.model).or_default();
        *total = std::mem::take(total) + reply.tokens;
    }

    fn rows(&self, now: Instant) -> Vec<String> {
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

fn read_plan(
    store: &Protected,
    account: AccountUsage,
    saved: &Credential,
    stop: &Interrupt,
    fetch: impl FnOnce(AccountUsage, &Credential, &Interrupt) -> Result<AccountUsage, String>,
) -> Result<PlanReply, String> {
    let key = store.plan_key(&account.provider, saved, stop)?;
    fetch(account, &key, stop).map(PlanReply::Reading)
}

enum PlanReply {
    Reading(AccountUsage),
    Redeemed(String),
}

type PlanRequest = dyn Fn(Option<&str>, &Interrupt) -> Result<PlanReply, String> + Send + Sync;
struct PlanUsage {
    account: AccountUsage,
    request: Arc<PlanRequest>,
    interrupt: Interrupt,
    pending: Option<Receiver<Result<PlanReply, String>>>,
    redeeming: bool,
    result: Option<String>,
}

impl PlanUsage {
    fn start(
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

    fn send(&mut self, choice: Option<String>) -> Option<thread::JoinHandle<()>> {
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

    fn poll(&mut self) -> bool {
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

fn plan_rows(plans: &[PlanUsage], width: usize) -> Vec<String> {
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
struct CreditPicker {
    choices: Vec<(usize, usize)>,
    focus: usize,
    confirm: bool,
}

impl CreditPicker {
    fn open(plans: &[PlanUsage]) -> Option<Self> {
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

    fn key(&mut self, key: Key) -> Option<(usize, usize)> {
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

    fn rows(&self, plans: &[PlanUsage], width: usize) -> Vec<String> {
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

/// Background provider work that can be dismissed without saving a late result.
struct Operation {
    worker: thread::JoinHandle<()>,
    line: String,
    status: String,
    interrupt: Interrupt,
    result: Receiver<Result<OperationResult, String>>,
}

enum OperationResult {
    Compacted(String),
    Summarized(RewindSummary),
    Context {
        counts: crate::application::chat::Counts,
        skills: usize,
        all: bool,
    },
    Login(String, String, Credential),
}

#[derive(Clone, Copy)]
enum Stop {
    Withdraw,
    Replace { interrupted: bool },
}

/// A Turn whose thread is sending its request and reading the reply.
struct Running {
    stopping: Option<Stop>,
    worker: Option<thread::JoinHandle<()>>,
    /// Replacement waits for the original prompt, even if its worker hasn't started yet.
    first: Option<Receiver<Result<(), PromptFailure>>>,
    /// A prompt taken from the queue is already shown as submitted.
    delivered: bool,
    /// Only prompts preceding the first immediate command may join this Turn.
    before_command: Option<usize>,
    log: Arc<Mutex<TurnLog>>,
    events: Receiver<Event>,
    /// Ends the Turn's thread: its wait before a retry, or the connection it reads.
    interrupt: Interrupt,
    /// The submitted prompt, which a withdrawn Turn gives back to the composer; none for a Turn a
    /// background command's end started, which is not withdrawn.
    prompt: Option<Draft>,
    invocation: Option<Invocation>,
    /// The wait before the request is sent again, while it lasts (ADR 0040).
    wait: Option<Wait>,
    /// Ends a running tool call (Esc).
    cancel: Cancel,
    /// The tool call being shown.
    call: Option<Call>,
    /// Release the worker only after the entire console read has been handled.
    handoff: Option<Handoff>,
    /// Complete tool-use blocks waiting for their question, execution or refusal.
    pending: Vec<Call>,
    started: Instant,
    #[cfg(test)]
    fixed_now: Option<Instant>,
    /// Characters of reply text received.
    received: usize,
    /// The text of the block being received, and of the reply's visible blocks.
    block: String,
    reply: String,
    /// The prompt of a call that asked while a panel the user opened during the Turn
    /// was open; it opens once that panel closes.
    waiting: Option<Panel>,
    /// The reply's thinking, until the text block after it stops.
    thinking: Option<Thinking>,
    /// When the block after a thinking block started, and how long the thinking took to then.
    thought: Option<(Instant, Duration)>,
    /// The words the user added to a Yes, drawn as a prompt row once the call's row collapses.
    said: Option<String>,
}

/// A wait before the running Turn's request is sent again, as its retry row shows it: the retry's
/// number and the most retries, when the request goes out, the label for what failed, and the
/// local time a rate limit resets, when the label names one.
struct Wait {
    attempt: u32,
    max: u32,
    due: Instant,
    label: String,
    reset: Option<String>,
}

impl Wait {
    /// The wait `retrying` announced at `now`. The label is 'API error' for the first two retries
    /// and the Provider's error from the third, except that a rate limit the Provider names, or a
    /// refused connection, is named from the first (fixtures/terminal/error-401-120x40.json,
    /// rate-limit-unified-429-120x40.json and connection-error-120x40.json).
    fn new(retrying: &Retrying, now: Instant) -> Wait {
        let (label, reset) = match &retrying.error {
            TurnError::Answered(answer) if answer.limit.is_some() => {
                let limit = answer.limit.as_ref().expect("a limit");
                (
                    format!("{} reached", limit_name(&limit.claim)),
                    limit.reset.map(reset_time),
                )
            }
            error @ TurnError::Unreachable(Connection::Refused) => (error_label(error), None),
            _ if retrying.attempt < 3 => ("API error".to_owned(), None),
            error => (error_label(error), None),
        };
        Wait {
            attempt: retrying.attempt,
            max: retrying.max_retries,
            due: now + retrying.delay,
            label,
            reset,
        }
    }

    /// The retry row at `now`: the label, the time left rounded up to whole seconds, as minutes
    /// and seconds from a minute on, with the reset time after it, or 'retrying…' once it is up,
    /// and the attempt (fixtures/terminal/retry-before-stream-120x40.json,
    /// retry-after-http-date-and-sixty-120x40.json).
    fn row(&self, now: Instant) -> String {
        let left = self.due.saturating_duration_since(now);
        let countdown = match left.as_millis().div_ceil(1000) {
            0 => "retrying…".to_owned(),
            seconds => {
                let time = match seconds {
                    0..60 => format!("{seconds}s"),
                    _ => format!("{}m {}s", seconds / 60, seconds % 60),
                };
                let reset = self
                    .reset
                    .as_ref()
                    .map(|reset| format!(" ({reset})"))
                    .unwrap_or_default();
                format!("retrying in {time}{reset}")
            }
        };
        format!(
            "✻ {} · {countdown} · attempt {}/{}",
            self.label, self.attempt, self.max
        )
    }
}

/// The retry row's name for what failed: an error status and the Provider's message, or the
/// comparator's short name for a connection that failed.
fn error_label(error: &TurnError) -> String {
    match error {
        TurnError::Answered(answer) => format!("{} {}", answer.status, answer.message),
        TurnError::Unreachable(Connection::Dropped)
        | TurnError::Cut
        | TurnError::StreamStopped { partial: None, .. } => {
            "Connection dropped (ECONNRESET)".to_owned()
        }
        error => {
            let reason = failure::reason(error);
            reason
                .strip_prefix("API Error: ")
                .unwrap_or(&reason)
                .to_owned()
        }
    }
}

/// Suggest resending after server errors and retryable rate limits. Suppress that
/// suggestion when OpenCode gives a wait time or the Provider vetoes a 429 retry
/// (fixtures/terminal/x-should-retry-120x40.json and rate-limit-unified-429-120x40.json).
fn resend_may_cure(answer: &turn::Answer) -> bool {
    match answer.status {
        429 => {
            answer.should_retry.as_deref() != Some("false")
                && failure::opencode_wait(answer).is_none()
        }
        status => status >= 500,
    }
}

/// A rate limit as the retry row names it, from the Provider's claim, its first letter capitalized
/// (fixtures/terminal/rate-limit-unified-429-120x40.json: five_hour; the others by static reading
/// of the comparator's names).
fn limit_name(claim: &str) -> String {
    let name = match claim {
        "five_hour" => "5-hour limit",
        "seven_day" => "weekly limit",
        "seven_day_opus" => "Opus limit",
        "seven_day_sonnet" => "Sonnet limit",
        "overage" => "usage credit limit",
        _ => "usage limit",
    };
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The local time `reset` (seconds since the Unix epoch) falls at, as the hour and am or pm, with
/// the minutes only when they are not zero: '7am', '3:45pm'.
fn reset_time(reset: u64) -> String {
    let (hour, minute) = process::local_time();
    let utc = process::now_ms() / 60_000 % 1440;
    let offset = (i64::from(hour) * 60 + i64::from(minute) - utc as i64).rem_euclid(1440);
    let local = ((reset / 60) as i64 + offset).rem_euclid(1440);
    let (hour, minute) = (local / 60, local % 60);
    let half = if hour < 12 { "am" } else { "pm" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    match minute {
        0 => format!("{hour}{half}"),
        _ => format!("{hour}:{minute:02}{half}"),
    }
}

/// A thinking block of the running Turn: its text, when it started, and the Turn's elapsed time
/// when it stopped.
struct Thinking {
    text: String,
    started: Instant,
    stopped: Option<Duration>,
}

/// The worker holds this lock from the fence check through the append and
/// the update of the Turn's durable prefix. Never hold it over Provider I/O.
#[derive(Default)]
struct TurnLog {
    closed: bool,
    /// A replacement won't receive End with the worker's accumulated usage.
    completed: Vec<ReplyUsage>,
    deferred_call: Option<String>,
    /// A prompt can replace the Turn before the worker records the grant.
    directories: Vec<std::path::PathBuf>,
    records: Vec<Record>,
    remaining: usize,
    reminders: Vec<Content>,
}

impl TurnLog {
    fn append(
        &mut self,
        journal: Option<&SharedRecorder>,
        message: &Message,
        detail: Option<tools::RecordDetail<'_>>,
    ) -> Result<(), String> {
        if self.closed {
            return Err("Turn replaced".into());
        }
        // A Read can discover instructions before the next call runs.
        // Keep them behind the fence until the last real or synthetic result.
        let mut message = message.clone();
        match &mut message {
            Message::AssistantBlocks(blocks) => {
                self.remaining = blocks
                    .iter()
                    .filter(|b| matches!(b, Content::ToolUse(_)))
                    .count();
            }
            Message::UserBlocks(blocks) if self.remaining > 0 => {
                let count = blocks
                    .iter()
                    .filter(|b| matches!(b, Content::ToolResult(_)))
                    .count();
                if count == 0 {
                    self.reminders.append(blocks);
                    return Ok(());
                }
                self.remaining = self.remaining.saturating_sub(count);
                if self.remaining == 0 {
                    blocks.append(&mut self.reminders);
                }
            }
            _ => {}
        }
        let mut recorder = journal.map(|j| j.lock().unwrap_or_else(|p| p.into_inner()));
        let record = match detail {
            Some(tools::RecordDetail::Tool(detail)) => {
                if let Some(journal) = &mut recorder {
                    journal.tool(&message, detail)?;
                }
                Record::Message(message)
            }
            Some(tools::RecordDetail::Review(review)) => {
                if let Some(journal) = &mut recorder {
                    journal.reviewed(&message, review.clone())?;
                }
                Record::PlanResult { message, review }
            }
            Some(tools::RecordDetail::Exit(path, _)) => {
                // The shell recorded the transition when the user made it.
                // A reminder can arrive after a newer key or prompt.
                let record = Record::PlanExit { message, path };
                if let Some(journal) = &mut recorder {
                    journal.append(record.clone())?;
                }
                record
            }
            Some(tools::RecordDetail::PlanWrite(change, owner)) => {
                let record = Record::PlanWrite(message, owner);
                if let Some(journal) = &mut recorder {
                    journal.track(change)?;
                    journal.append(record.clone())?;
                }
                record
            }
            _ => {
                if let Some(journal) = &mut recorder {
                    if let Some(tools::RecordDetail::Report(Report::Ran {
                        change: Some(change),
                        ..
                    })) = detail
                    {
                        journal.track(change)?;
                    }
                    journal.message(&message)?;
                }
                Record::Message(message)
            }
        };
        self.records.push(record);
        Ok(())
    }
}

// The Turn holds the Actions lock while waiting for permission and for a server reply.
// Keep the display data by full name, which cannot be split unambiguously on "__".
type McpTools = std::collections::BTreeMap<String, Arc<McpTool>>;

struct McpTool {
    server: String,
    name: String,
    title: Option<String>,
    description: String,
    workspace: String,
}

impl McpTool {
    fn inventory(servers: &[tools::mcp::Server], places: &Places) -> McpTools {
        let mut inventory = McpTools::new();
        let workspace = places
            .root()
            .map(|root| view::shown_workspace(root, places.home.as_deref()))
            .unwrap_or_default();
        let workspace = web_permission_text(&workspace, false);
        for server in servers {
            let name = web_permission_text(&server.name, false);
            for tool in &server.tools {
                // The recorded echo definition has no title and appears as "Echo Tool".
                let mut label = tool.name.clone();
                if let (None, Some(first)) = (&tool.title, label.chars().next()) {
                    label.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
                }
                let description = tool.description.as_deref().unwrap_or_default();
                let display = Self {
                    server: name.to_string(),
                    name: web_permission_text(&label, false).into_owned(),
                    title: tool
                        .title
                        .as_deref()
                        .map(|s| web_permission_text(s, false).into_owned()),
                    description: web_permission_text(description, false).into_owned(),
                    workspace: workspace.to_string(),
                };
                inventory.insert(server.full_name(tool), Arc::new(display));
            }
        }
        inventory
    }

    // Split the available cells evenly, giving unused space back to the longer name.
    fn pair(&self, tool: &str, room: usize) -> String {
        let cells = room.saturating_sub(3); // " — "
        let server =
            wrap::cells(&self.server).min((cells / 2).max(cells.saturating_sub(wrap::cells(tool))));
        let middle = |text: &str, n: usize| view::cut_path(text, n, n.saturating_sub(1) / 2);
        format!(
            "{} — {}",
            middle(&self.server, server),
            middle(tool, cells - server)
        )
    }

    fn heading(&self, room: usize) -> String {
        let mut heading = self.pair(&self.name, room);
        if self.title.is_none() && wrap::cells(&heading) + 5 <= room {
            heading.push_str(" Tool");
        }
        heading
    }

    fn remember(&self, first: &str, label: &str, room: usize) -> Vec<String> {
        // Keep the names together on a continuation row on narrow screens.
        let mut rows = Vec::new();
        let prefix = format!("{first}{label}");
        let inline = room.saturating_sub(wrap::cells(label) + 1);
        let (prefix, available) = if inline < 8 + 3 + 8 {
            rows.push(prefix);
            (" ".repeat(CHOICE_INDENT), room)
        } else {
            (format!("{prefix} "), inline)
        };
        let names = self.pair(&self.name, available);
        let remaining = available.saturating_sub(wrap::cells(&names));
        let mut row = format!("{prefix}{names}");
        if remaining > 0 {
            row.push_str(&view::cut(
                &format!(" commands in {}", self.workspace),
                remaining,
            ));
        }
        rows.push(row);
        rows
    }
}

struct CallContext<'a> {
    model: Option<&'a str>,
    places: Option<&'a Places>,
    mode: Mode,
    mcp: &'a McpTools,
}

impl Running {
    /// The shell has completed this call but has yet to receive its result.
    fn entered_plan(&self) -> Option<&str> {
        self.call
            .as_ref()
            .filter(|call| call.phase == Phase::PlanEntered)
            .map(|call| call.id.as_str())
    }

    /// The same tool rows are due whether poll or replacement takes the event.
    fn tool_event(
        &mut self,
        event: Event,
        now: Instant,
        context: CallContext<'_>,
        transcript: &mut Vec<Entry>,
        usage: &mut SessionUsage,
    ) {
        match event {
            Event::Delta(Delta::ToolStart(tool)) => {
                self.show(Call::streaming(tool, now, context.mcp), transcript);
            }
            Event::Delta(Delta::ToolInput(text)) => {
                self.received += text.chars().count();
            }
            Event::Delta(Delta::ToolUse(call)) => {
                let mut shown = self
                    .call
                    .take_if(|call| call.phase == Phase::Streaming)
                    .unwrap_or_else(|| Call::streaming(call.name.clone(), now, context.mcp));
                shown.describe(&call, context.places, context.mode);
                if call.name == "Agent" {
                    let prompt = web_permission_text(call.text("prompt").unwrap_or(""), true);
                    let model = context.model.unwrap_or_default();
                    shown.agent = Some((
                        prompt.into_owned(),
                        format!("{:0>8} {model}", process::clock()),
                    ));
                }
                // A pending Write can be rejected before it gets a prompt of its own.
                if call.name == "Write" {
                    if let Some(path) = call.file_path() {
                        shown.change = tools::Change::recorded(&call, path.into(), None);
                    }
                }
                shown.phase = Phase::Stopped;
                self.pending.push(shown);
            }
            Event::AgentReply(text, calls) => {
                if let Some(call) = self.call.as_mut().filter(|call| call.tool == "Agent") {
                    call.result = Some(web_permission_text(&text, false).into_owned());
                    call.agent_calls = calls;
                }
            }
            Event::Running(id) => {
                if let Some(call) = self.select(&id, transcript) {
                    call.begin_execution(now);
                }
            }
            Event::Answered {
                id,
                report,
                content,
                failed,
                hook,
            } => self.answered(&id, &report, (&content, hook), failed, transcript, usage),
            Event::Notice(text) => transcript.push(Entry::Notice(text)),
            Event::Loaded(id, files) => {
                if let Some(call) = self.select(&id, transcript) {
                    call.loaded.extend(files);
                }
            }
            _ => {}
        }
    }

    fn recorded(&mut self) -> Result<(), PromptFailure> {
        match self.first.take() {
            Some(first) => first
                .recv()
                .map_err(|_| PromptFailure::Journal("Turn ended before recording".into()))?,
            None => Ok(()),
        }
    }

    fn close_log(&self) -> Vec<Message> {
        let mut log = self.log.lock().unwrap_or_else(|p| p.into_inner());
        log.closed = true;
        journal::history(&log.records)
    }

    /// The block being received ended: it joins the reply and is drawn, unless it holds only
    /// whitespace.
    fn end_block(&mut self, transcript: &mut Vec<Entry>) {
        self.collapse(transcript);
        let block = std::mem::take(&mut self.block);
        if !is_blank(&block) {
            self.reply.push_str(&block);
            transcript.push(Entry::Reply(block));
        }
    }

    /// Calls run in sequence, even when their blocks arrived in one reply. A completed
    /// call collapses before the next one, while amended refusals stay in the group.
    fn show(&mut self, mut next: Call, transcript: &mut Vec<Entry>) {
        if let Some(previous) = self.call.take_if(|call| call.phase == Phase::Declined) {
            next.declined = previous.declined;
        }
        self.collapse_call(transcript);
        self.call = Some(next);
    }

    fn select(&mut self, id: &str, transcript: &mut Vec<Entry>) -> Option<&mut Call> {
        if let Some(at) = self.pending.iter().position(|call| call.id == id) {
            let next = self.pending.remove(at);
            self.show(next, transcript);
        }
        self.call.as_mut().filter(|call| call.id == id)
    }

    /// The call ended as `report`, with the result text its [`Event::Answered`] kept: one that ran
    /// stays until the reply after it ends; one the user refused leaves 'Did not run 1 call', one interrupted while
    /// running 'No result recorded for 1 call', each with its target and the interruption
    /// (fixtures/authorization/bash-prompt-deny-120x40.json,
    /// fixtures/terminal/esc-during-tool-call-120x40.json). A file change leaves its own rows at
    /// once (fixtures/authorization/edit-write-remaining-120x40.json,
    /// write-over-and-edit-failures-120x40.json): its call, and what it changed, what the user
    /// rejected or that it could not change the file. A tool Ryuzi does not have leaves its error
    /// under the rows before it, with no blank row between. A call a PreToolUse hook blocked,
    /// which `hook` tells, leaves the rows of a denied call and the hook's reason
    /// (fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, rows 8 to 11).
    fn answered(
        &mut self,
        id: &str,
        report: &Report,
        (content, hook): (&str, bool),
        failed: bool,
        transcript: &mut Vec<Entry>,
        usage: &mut SessionUsage,
    ) {
        let Some(call) = self.select(id, transcript) else {
            return;
        };
        call.failed = failed;
        // A hook's block leaves the same rows under every tool, also one whose other refusals
        // are drawn by its own rows or by none.
        if hook && *report == Report::Denied {
            let mut rows = call.not_run();
            rows.extend(denied_rows(None, content));
            transcript.push(Entry::Rows(rows));
            self.call = None;
            return;
        }
        if let (Some((prompt, label)), Report::Ran { .. }) = (call.agent.take(), report) {
            let result = if failed {
                Some(web_permission_text(content, false).into_owned())
            } else {
                call.result.take()
            };
            transcript.push(Entry::Agent {
                managed: false,
                row: format!("● {}", call.agent_title()),
                result,
                prompt,
                label,
            });
            self.call = None;
            return;
        }
        if call.tool == "AskUserQuestion" {
            super::question::error(report, content, transcript);
            self.call = None;
            return;
        }
        if call.tool == "ExitPlanMode" {
            super::plan::error(report, content, transcript);
            self.call = None;
            return;
        }
        if call.tool == tools::plan::ENTER.name {
            match report {
                Report::Ran { .. } => transcript.push(entry_rows(Entering::Entered)),
                // The stopped batch determines whether the marker shares the result.
                Report::Rejected => return,
                _ => super::plan::error(report, content, transcript),
            }
            self.call = None;
            return;
        }
        if call.tool == "ToolSearch" {
            search_error(content, transcript);
            self.call = None;
            return;
        }
        let header = call.header();
        match (report, header) {
            (Report::Ran { change, grant, .. }, Some(header)) => {
                let mut rows = vec![format!("● {header}")];
                if let Some(change) = change {
                    if *grant == permission::Grant::PlanFile {
                        rows = vec!["● Updated plan".into(), "  ⎿ \u{a0}/plan to preview".into()];
                    } else {
                        rows.extend(call.done(change, Some(usage)));
                    }
                }
                transcript.push(Entry::Rows(rows));
                self.call = None;
                return;
            }
            (Report::Rejected, Some(header))
                if call.phase == Phase::Asking
                    || call.phase == Phase::Stopped && call.tool == "Write" =>
            {
                if let Some(rejected) = call.rejected() {
                    let mut rows = vec![format!("● {header}")];
                    rows.extend(rejected);
                    transcript.push(Entry::Rows(rows));
                    self.call = None;
                    return;
                }
            }
            // An input check's error is not shown, but for an Edit of a file that does not exist
            // or that the Session never read (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
            // refusal-rows; the rows by static reading of the comparator's bundle,
            // chunk-2b7sfn90.js for Edit, chunk-bf09em2v.js for Write); a change that no longer
            // applies shows its error (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case
            // stale-write).
            (Report::Refused, Some(header)) => {
                let row = format!("● {header}");
                let failed = match call.tool.as_str() {
                    "Write" => "Couldn't write file",
                    "NotebookEdit" => "Couldn't edit notebook",
                    _ if content.contains(tools::MISSING_FILE) => "File not found",
                    _ if content.contains(tools::NOT_READ) => "File must be read first",
                    _ => "Couldn't edit file",
                };
                transcript.push(match content.starts_with("<tool_use_error>") {
                    true => Entry::Rows(vec![row, format!("  ⎿ \u{a0}{failed}")]),
                    false => Entry::Answered {
                        row,
                        result: vec![format!("Error: {content}")],
                    },
                });
                self.call = None;
                return;
            }
            // A notebook an Edit deny rule denies shows the denial under its call
            // (fixtures/authorization/notebook-edit-more-120x40.json, case rules-and-positions).
            (Report::Denied, Some(header))
                if call.tool == "NotebookEdit" && content.starts_with("Permission to edit ") =>
            {
                transcript.push(Entry::Answered {
                    row: format!("● {header}"),
                    result: vec![format!("Error: {content}")],
                });
                self.call = None;
                return;
            }
            (Report::Refused, None) if !tools::TOOLS.iter().any(|tool| tool.name == call.tool) => {
                let error = content
                    .strip_prefix("<tool_use_error>")
                    .and_then(|text| text.strip_suffix("</tool_use_error>"))
                    .unwrap_or(content);
                let row = format!("  ⎿ \u{a0}{}", web_permission_text(error, false));
                match transcript.last_mut() {
                    Some(Entry::Rows(rows)) => rows.push(row),
                    _ => transcript.push(Entry::Rows(vec![row])),
                }
                self.call = None;
                return;
            }
            _ => {}
        }
        match report {
            Report::Ran { .. } => call.phase = Phase::Ran,
            Report::Mcp { .. } => {
                call.phase = Phase::Ran;
                call.result = Some(web_permission_text(content, false).into_owned());
            }
            Report::Searched { requests, .. } => {
                let status = match requests {
                    0 => "Did no searches".to_owned(),
                    1 => "Did 1 search".to_owned(),
                    n => format!("Did {n} searches"),
                };
                transcript.push(Entry::Rows(vec![
                    format!("● {}", call.web_title()),
                    format!("  ⎿ \u{a0}{status}"),
                ]));
                self.call = None;
                // The words added to its Yes follow its rows as a prompt row, as under a call
                // that collapses ([`Self::collapse_call`]; not measured for a search).
                if let Some(line) = self.said.take() {
                    transcript.push(Entry::Submitted {
                        line,
                        result: Vec::new(),
                    });
                }
            }
            Report::Fetched { receipt, .. } => {
                transcript.push(Entry::Rows(vec![
                    format!("● {}", call.web_title()),
                    format!(
                        "  ⎿ \u{a0}Received {} bytes ({})",
                        receipt.bytes, receipt.status,
                    ),
                ]));
                self.call = None;
            }
            // After calls refused with the user's words, count the group before considering
            // the single-search summary (bash-prompt-amend-120x40.json, Esc).
            Report::Rejected
                if call.tool != "Read"
                    && call.phase != Phase::Running
                    && call.declined.is_some() =>
            {
                transcript.push(Entry::Rows(call.refused_after_declined()));
                self.call = None;
            }
            Report::Rejected
                if call.tool == "Read"
                    || (call.pattern.is_some() && call.phase == Phase::Asking) =>
            {
                transcript.push(call.rejected_read());
                self.call = None;
            }
            Report::Rejected if tools::is_web_tool(&call.tool) => {
                transcript.push(Entry::Rows(vec![
                    format!("● {}", call.web_title()),
                    format!("  ⎿ \u{a0}{INTERRUPTION}"),
                ]));
                self.call = None;
            }
            Report::Rejected => {
                let head = match call.phase {
                    Phase::Running | Phase::Stopped => "No result recorded for 1 call",
                    _ => "Did not run 1 call",
                };
                transcript.push(Entry::Rows(call.stopped(head)));
                self.call = None;
            }
            // A call refused with the user's words stays in its group, which the next call's
            // rows count; the Turn goes on (bash-prompt-amend-120x40.json, the steps).
            Report::Declined => {
                let target = call.target();
                call.declined.get_or_insert((target, 0)).1 += 1;
                call.phase = Phase::Declined;
            }
            // bash-shapes-follow-ups-120x40.json, d-deny-edit-tty and d-deny-read-tty.
            Report::RedirectionDenied(source) => {
                let mut rows = match call.command.as_deref() {
                    Some(command) if command.starts_with("cat < ") => {
                        vec!["  Read 1 file".to_owned()]
                    }
                    _ => call.not_run(),
                };
                rows.extend(denied_rows(Some(*source), content));
                transcript.push(Entry::Rows(rows));
                self.call = None;
            }
            Report::Denied | Report::Refused => {
                transcript.push(Entry::Rows(call.not_run()));
                self.call = None;
            }
        }
    }

    /// A call that ran collapses to one row naming what ran, once the reply after it ends
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json: 'Ran 1 shell command'), with a
    /// row under it for each file a read attached (fixtures/context/
    /// interactive-instruction-layouts-120x40.json: '⎿  Loaded child\CLAUDE.md', ADR 0026), and
    /// the words the user added to its Yes as a prompt row
    /// (fixtures/authorization/bash-prompt-amend-120x40.json, the Yes case). A call refused with
    /// the user's words and followed by no other call leaves its not-run rows then (not
    /// measured).
    fn collapse_call(&mut self, transcript: &mut Vec<Entry>) {
        if let Some(call) = self.call.take_if(|call| call.phase == Phase::Declined) {
            transcript.push(Entry::Rows(call.not_run()));
            return;
        }
        if let Some(call) = self.call.take_if(|call| call.phase == Phase::Ran) {
            call.record_run(transcript);
            if let Some(line) = self.said.take() {
                transcript.push(Entry::Submitted {
                    line,
                    result: Vec::new(),
                });
            }
        }
    }

    /// A thinking group that stopped collapses to one row without its text.
    fn collapse(&mut self, transcript: &mut Vec<Entry>) {
        if let Some(Thinking {
            stopped: Some(at), ..
        }) = self.thinking.take_if(|thinking| thinking.stopped.is_some())
        {
            transcript.push(Entry::Row(format!("  Thought for {}", duration(at))));
        }
    }
}

/// The running Turn's tool call: its tool, command and description, or file as shown, once its
/// block stopped, how far it got, and when it started, which its row's blinking counts from.
struct Call {
    server: Option<String>,
    result: Option<String>,
    /// Prompt and time/model label for the detailed transcript.
    agent: Option<(String, String)>,
    agent_calls: Vec<String>,
    move_drawn: bool,
    move_pending: bool,
    id: String,
    tool: String,
    skill: Option<String>,
    command: Option<String>,
    description: Option<String>,
    file: Option<String>,
    cell_id: Option<String>,
    web_target: Option<String>,
    pattern: Option<String>,
    phase: Phase,
    started: Instant,
    /// The worker starts after streaming and any permission wait. Blinking starts earlier.
    execution_started: Option<Instant>,
    /// The files the call's read attached, named relative to the working directory.
    loaded: Vec<String>,
    /// The calls of the group refused with the user's words: the first one's target, and how
    /// many.
    declined: Option<(Option<String>, usize)>,
    /// The change a Write or an Edit that asked proposed, and its line diff as its prompt worked
    /// it out ([`preview_hunks`]).
    change: Option<tools::Change>,
    hunks: Vec<Hunk>,
    /// Whether it ran with an error result.
    failed: bool,
}

/// The interruption a call that did not end in a result leaves.
const INTERRUPTION: &str = "Interrupted · What should Ryuzi do instead?";

/// How many calls of a group the user refused with words: '1 action not run · rejected'
/// (fixtures/authorization/bash-prompt-amend-120x40.json); the plural is not measured.
fn not_run_count(count: usize) -> String {
    match count {
        1 => "1 action not run · rejected".to_owned(),
        _ => format!("{count} actions not run · rejected"),
    }
}

/// A file a call names, as its rows show it: relative to the working directory when it lies in
/// it, under '~' when it lies in the home directory, and in full otherwise
/// (fixtures/authorization/read-outside-prompt-120x40.json: '~\outside\notes.txt';
/// settings/webfetch-read-ask-prompt-120x40.json: 'src\a.txt').
fn shown_file(path: &str, places: Option<&Places>) -> String {
    let Some(places) = places else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let under = |dir: &std::path::Path| {
        resolved
            .strip_prefix(dir)
            .ok()
            .filter(|rest| !rest.as_os_str().is_empty())
            .map(|rest| rest.display().to_string())
    };
    if let Some(rest) = places.root().and_then(under) {
        return rest;
    }
    if let Some(rest) = places.home.as_deref().and_then(under) {
        return format!("~{}{rest}", std::path::MAIN_SEPARATOR);
    }
    resolved.display().to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Its block is streaming.
    Streaming,
    /// Its block stopped; the message has not.
    Stopped,
    /// The prompt asks about it.
    Asking,
    /// The shell entered plan mode and the worker still owes the result.
    PlanEntered,
    Running,
    /// It ran; it collapses once the reply after it ends.
    Ran,
    /// The user refused it with words; the next call's group counts it.
    Declined,
}

impl Call {
    fn streaming(tool: String, started: Instant, mcp: &McpTools) -> Self {
        Self {
            server: mcp.get(&tool).map(|tool| tool.server.clone()),
            result: None,
            agent: None,
            agent_calls: Vec::new(),
            move_drawn: false,
            move_pending: false,
            id: String::new(),
            tool,
            skill: None,
            command: None,
            description: None,
            file: None,
            cell_id: None,
            web_target: None,
            pattern: None,
            phase: Phase::Streaming,
            started,
            execution_started: None,
            loaded: Vec::new(),
            declined: None,
            change: None,
            hunks: Vec::new(),
            failed: false,
        }
    }

    fn begin_execution(&mut self, now: Instant) {
        self.phase = Phase::Running;
        self.execution_started = Some(now);
    }

    fn describe(&mut self, call: &ToolUse, places: Option<&Places>, mode: Mode) {
        self.id.clone_from(&call.id);
        self.tool.clone_from(&call.name);
        if self.tool.starts_with("mcp__") {
            // Even "command" and "description" are arbitrary arguments here.
            return;
        }
        self.skill = call.text("skill").map(str::to_owned);
        self.command = call.text("command").map(str::to_owned);
        self.description = call.text("description").map(str::to_owned);
        self.file = call.file_path().map(|path| shown_file(path, places));
        self.cell_id = call.text("cell_id").map(str::to_owned);
        self.web_target = Self::web_target(call);
        self.pattern = match (mode, call.name.as_str()) {
            (Mode::Default, "Grep" | "Glob") | (Mode::AcceptEdits | Mode::Plan, "Grep") => call
                .text("pattern")
                .map(|text| web_permission_text(text, false).into_owned()),
            _ => None,
        };
    }

    fn agent_title(&self) -> String {
        let description = web_permission_text(self.description.as_deref().unwrap_or(""), false);
        format!("Agent({description})")
    }

    fn agent_progress(block: &Content) -> Option<String> {
        let Content::ToolUse(call) = block else {
            return None;
        };
        let target = call
            .text("command")
            .or_else(|| call.file_path())
            .unwrap_or("");
        Some(format!(
            "{}({})",
            web_permission_text(&call.name, false),
            web_permission_text(target, false)
        ))
    }

    fn web_target(call: &ToolUse) -> Option<String> {
        match call.name.as_str() {
            "WebFetch" => call.text("url"),
            "WebSearch" => call.text("query"),
            _ => None,
        }
        .map(str::to_owned)
    }

    fn web_title(&self) -> String {
        let target = self.web_target.as_deref().unwrap_or_default();
        if self.tool == "WebSearch" {
            format!("Web Search(\"{target}\")")
        } else {
            format!("Fetch({target})")
        }
    }

    /// The rows of the call's group while the Turn runs, its first two cells blinking at `now`
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json, bash-prompt-deny-120x40.json).
    fn rows(&self, now: Instant, cancel: &Cancel, width: usize, batch: bool) -> Vec<String> {
        let shown = now.saturating_duration_since(self.started);
        if self.tool == "Agent" && self.phase == Phase::Running {
            let mut rows = vec![format!("● {}", self.agent_title())];
            rows.extend(self.agent_calls.iter().map(|line| format!("  ⎿  {line}")));
            return rows;
        }
        let blink = match (shown.as_millis() / BLINK.as_millis()) % 2 {
            0 => "● ",
            _ => "  ",
        };
        if let Some(server) = &self.server {
            if let Some(result) = &self.result {
                return Entry::Answered {
                    row: self.ran(),
                    result: vec![result.clone()],
                }
                .rows(width);
            }
            let elapsed = self
                .execution_started
                .map(|start| now.saturating_duration_since(start))
                .filter(|time| time.as_secs() > 0)
                .map(|time| format!(" · {}", duration(time)))
                .unwrap_or_default();
            return wrap::hard(&format!("{blink}Calling {server}{elapsed}…"), width);
        }
        // A Read names its file once its block stopped
        // (fixtures/authorization/read-outside-prompt-120x40.json: 'Reading ~\outside\notes.txt').
        let reading = self
            .file
            .as_ref()
            .filter(|_| self.tool == "Read" && self.phase != Phase::Streaming);
        // A file change names its file once its block stopped
        // (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Write(existing.txt)',
        // 'Update(multi.txt)').
        let changing = self.header().filter(|_| self.phase != Phase::Streaming);
        let title = match (
            self.phase,
            &self.description,
            reading,
            changing,
            &self.pattern,
        ) {
            // chunk-apeq4vjx.js, lee and getActivityDescription. Only the title is cut.
            (.., Some(pattern)) => match (self.tool.as_str(), pattern.is_empty()) {
                ("Grep", true) => "Searching".to_owned(),
                (_, true) => "Finding files".to_owned(),
                ("Grep", false) => format!("Searching for {}", view::cut(pattern, 50)),
                (_, false) => format!("Finding {}", view::cut(pattern, 50)),
            },
            (Phase::Asking, ..) if self.tool == "Skill" => {
                let name = web_permission_text(self.skill.as_deref().unwrap_or_default(), false);
                format!("Skill({name})")
            }
            (phase, ..) if tools::is_web_tool(&self.tool) && phase != Phase::Streaming => {
                self.web_title()
            }
            (_, _, Some(file), ..) => format!("Reading {file}"),
            (_, _, _, Some(header), _) => header,
            (
                Phase::Asking | Phase::Running | Phase::Ran | Phase::Declined,
                Some(description),
                ..,
            ) => gerund(description),
            _ => format!("Running 1 {}…", noun(&self.tool)),
        };
        let mut rows = vec![format!("{blink}{title}")];
        if self.phase == Phase::Running && self.tool == "Bash" {
            let progress = cancel
                .foreground()
                .as_ref()
                .filter(|shell| shell.call == self.id)
                .and_then(|shell| shell.progress(now));
            if let Some((elapsed, lines)) = progress {
                let time = duration(elapsed);
                if batch {
                    rows[0] = format!("{blink}Running 1 shell command · {time}…");
                } else {
                    rows[0].push_str(&format!(" · {time}"));
                }
                let count = match lines {
                    0 => String::new(),
                    1 => " · 1 line".to_owned(),
                    n => format!(" · {n} lines"),
                };
                rows.extend(
                    self.target()
                        .map(|target| format!("  ⎿  {target} ({time}{count})")),
                );
                rows.push(MOVE_HINT.to_owned());
                return rows;
            }
        }
        // The calls refused with the user's words come before the target
        // (fixtures/authorization/bash-prompt-amend-120x40.json, the second prompt).
        if let Some((_, count)) = self
            .declined
            .as_ref()
            .filter(|_| self.phase != Phase::Declined)
        {
            rows.push(format!("  ⎿ \u{a0}{}", not_run_count(*count)));
        }
        if self.phase != Phase::Streaming {
            rows.extend(self.target().map(|target| format!("  ⎿  {target}")));
        }
        rows
    }

    /// The rows a call refused without words leaves after calls of its group were refused with
    /// them: all the group's calls, the first one's target, the interruption and how many were
    /// refused with words (bash-prompt-amend-120x40.json, the Esc on the second prompt).
    fn refused_after_declined(&self) -> Vec<String> {
        let Some((first, count)) = &self.declined else {
            return self.stopped("Did not run 1 call");
        };
        let mut rows = vec![format!("  Did not run {} calls", count + 1)];
        rows.extend(first.as_ref().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows.push(format!("  ⎿ \u{a0}{INTERRUPTION}"));
        rows.push(format!("  ⎿ \u{a0}{}", not_run_count(*count)));
        rows
    }

    /// What the call acts on, as its rows show it: a command after `$`, or a Read's file.
    fn target(&self) -> Option<String> {
        if let Some(server) = &self.server {
            let tool = self.tool.strip_prefix(&format!("mcp__{server}__"))?;
            return Some(format!("{server} - {tool} (MCP)"));
        }
        match (&self.command, &self.pattern) {
            (Some(command), _) => Some(format!("$ {command}")),
            (_, Some(pattern)) => Some(quoted(pattern)),
            _ => self.file.clone().filter(|_| self.tool == "Read"),
        }
    }

    /// The rows a call that did not end in a result leaves: `head`, its target and the
    /// interruption, the space after each ⎿ a no-break space as committed rows have it.
    fn stopped(&self, head: &str) -> Vec<String> {
        let mut rows = vec![format!("  {head}")];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows.push(format!("  ⎿ \u{a0}{INTERRUPTION}"));
        rows
    }

    /// A rejected Read or search leaves its summary and the interruption without its target
    /// (read-outside-prompt-120x40.json and grep-glob-default-mode-120x40.json, escape).
    fn rejected_read(&self) -> Entry {
        let summary = if self.pattern.is_some() {
            "  Searched for 1 pattern"
        } else {
            "  Read 1 file"
        };
        Entry::Rows(vec![
            summary.to_owned(),
            format!("  ⎿ \u{a0}{INTERRUPTION}"),
        ])
    }

    /// The rows a denied or refused call leaves: 'Did not run 1 call' and its target.
    fn not_run(&self) -> Vec<String> {
        let mut rows = vec!["  Did not run 1 call".to_owned()];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows
    }

    /// A file change's row: 'Write({file})', or 'Update({file})' for an Edit.
    fn header(&self) -> Option<String> {
        let verb = match self.tool.as_str() {
            "Write" => "Write",
            "Edit" => "Update",
            // A call that names no cell shows its file alone (evidence
            // 552e0f90-847a-4c06-a515-5fa6ca2e245d, case tty-insert: 'Edit Notebook(nb.ipynb)').
            "NotebookEdit" => {
                let file = self.file.as_deref()?;
                return Some(match self.cell_id.as_deref() {
                    Some(id) if !id.is_empty() => format!("Edit Notebook({file}@{id})"),
                    _ => format!("Edit Notebook({file})"),
                });
            }
            _ => return None,
        };
        Some(format!(
            "{verb}({})",
            self.file.as_deref().unwrap_or_default()
        ))
    }

    /// The rows under a file change's row once it was made: how many lines it added and removed
    /// and every row of its hunks, or for a new file how many lines it wrote and its first lines
    /// ([`written_rows`]) (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Added
    /// 1 line, removed 1 line'; settings/add-dir-120x40-and-print.json: 'Wrote 1 line to …';
    /// evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-yes: the 86 rows of a 40-line
    /// Edit and the 120 of a 60-line Overwrite). The hunks are the proposal's, unless the change
    /// made differs from it, as for a file that changed while its prompt was open.
    fn done(&self, change: &tools::Change, usage: Option<&mut SessionUsage>) -> Vec<String> {
        // The inserted cell is shown under its new ID, which is empty in a notebook without IDs,
        // and every line of the call's new_source follows, for a deletion too
        // (fixtures/authorization/notebook-edit-120x40.json, step 4;
        // notebook-edit-more-120x40.json, cases rules-and-positions and long-replace).
        if let Some(cell) = &change.cell {
            let mut rows = vec![format!("  ⎿ \u{a0}Updated cell {}:", cell.id)];
            rows.extend(content_rows(&cell.new_source, DIFF_INDENT + 2));
            return rows;
        }
        let after = String::from_utf8_lossy(&change.after);
        let file = self.file.as_deref().unwrap_or_default();
        match &change.before {
            Some(before) => {
                let worked_out;
                let hunks = match self.change.as_ref() == Some(change) {
                    true => &self.hunks,
                    false => {
                        worked_out = patch::hunks(&String::from_utf8_lossy(before), &after);
                        &worked_out
                    }
                };
                let (added, removed) = patch::counts(hunks);
                if let Some(usage) = usage {
                    usage.added += added;
                    usage.removed += removed;
                }
                let mut rows = vec![format!("  ⎿ \u{a0}{}", changed_lines(added, removed))];
                rows.extend(diff_rows(hunks, DIFF_INDENT, None));
                rows
            }
            None => {
                let count = after.split_inclusive('\n').count();
                if let Some(usage) = usage {
                    usage.added += count;
                }
                let lines = if count == 1 { "line" } else { "lines" };
                let mut rows = vec![format!("  ⎿ \u{a0}Wrote {count} {lines} to {file}")];
                rows.extend(written_rows(&after));
                rows
            }
        }
    }

    /// The rows under a file change's row once the user rejected its proposal: 'Rejected write to
    /// {file}' and the first lines of the content it would have written ([`written_rows`]), or
    /// 'Rejected update to {file}' and every row of its hunks
    /// (fixtures/authorization/edit-write-remaining-120x40.json; evidence
    /// a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-no: a 60-line Write and a 40-line Edit).
    /// None for a call that proposed no change. A notebook's cell is named as the call named
    /// it: 'Rejected delete {file} at cell {id}' alone, or 'Rejected replace cell in {file} at
    /// cell {id}' ('insert cell in' for an insert), a blank row and every line of the new source
    /// (fixtures/authorization/notebook-edit-more-120x40.json, cases delete, insert and
    /// long-replace: the 12 lines of a replace, not cut as a Write's are).
    fn rejected(&self) -> Option<Vec<String>> {
        let change = self.change.as_ref()?;
        let file = self.file.as_deref().unwrap_or_default();
        if let Some(cell) = &change.cell {
            let id = self.cell_id.as_deref().unwrap_or_default();
            let what = match cell.operation {
                notebook::Operation::Delete => {
                    return Some(vec![format!(
                        "  ⎿ \u{a0}Rejected delete {file} at cell {id}"
                    )])
                }
                notebook::Operation::Insert => "insert",
                notebook::Operation::Replace => "replace",
            };
            let mut rows = vec![
                format!("  ⎿ \u{a0}Rejected {what} cell in {file} at cell {id}"),
                String::new(),
            ];
            rows.extend(content_rows(&cell.new_source, DIFF_INDENT));
            return Some(rows);
        }
        Some(match self.tool.as_str() {
            "Write" => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected write to {file}")];
                rows.extend(written_rows(&String::from_utf8_lossy(&change.after)));
                rows
            }
            _ => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected update to {file}")];
                rows.extend(diff_rows(&self.hunks, DIFF_INDENT, None));
                rows
            }
        })
    }

    /// Consecutive successful searches share a row both live and on reopening
    /// (fixtures/authorization/grep-glob-default-mode-120x40.json, inside).
    fn record_run(&self, transcript: &mut Vec<Entry>) {
        if let ("Skill", Some(name), false) = (self.tool.as_str(), &self.skill, self.failed) {
            transcript.push(Entry::Rows(vec![
                format!("● Skill({name})"),
                "  ⎿ \u{a0}Loaded skill".into(),
            ]));
        } else if self.pattern.is_some() && !self.failed {
            match transcript.last_mut() {
                Some(Entry::Searches(n)) => *n += 1,
                _ => transcript.push(Entry::Searches(1)),
            }
        } else if self.loaded.is_empty() {
            transcript.push(Entry::Row(self.ran()));
        } else {
            let mut rows = vec![self.ran()];
            rows.extend(
                self.loaded
                    .iter()
                    .map(|file| format!("  ⎿ \u{a0}Loaded {file}")),
            );
            transcript.push(Entry::Rows(rows));
        }
    }

    /// The one row a call that ran collapses to, which counts it as failed when its result is an
    /// error (fixtures/authorization/bash-failures-120x40.json: 'Ran 1 shell command · 1
    /// failed').
    fn ran(&self) -> String {
        if let Some(server) = &self.server {
            return format!("  Called {server}");
        }
        let row = match self.tool.as_str() {
            "Bash" => "  Ran 1 shell command".to_owned(),
            "Read" => "  Read 1 file".to_owned(),
            _ => format!("  Ran 1 {}", noun(&self.tool)),
        };
        match self.failed {
            true => format!("{row} · 1 failed"),
            false => row,
        }
    }
}

pub(super) const MOVE_HINT: &str = "     (ctrl+b to run in background)";
const STILL_RUNNING: &str = " · 1 shell still running";

/// A finished Turn's completion row: how long it ran and the local time it finished.
fn worked_row(elapsed: Duration, clock: &str) -> String {
    format!("✻ Worked for {} · done {clock}", duration(elapsed))
}

// fixtures/context/tool-search-120x40.json: discovery itself draws no row.
fn search_error(content: &str, transcript: &mut Vec<Entry>) {
    if let Some(issue) = content
        .strip_prefix("<tool_use_error>")
        .and_then(|s| s.strip_suffix("</tool_use_error>"))
        .filter(|s| s.starts_with("InputValidationError:"))
    {
        transcript.push(Entry::ToolError(
            format!("Error: {issue}")
                .lines()
                .map(str::to_owned)
                .collect(),
        ));
    }
}

fn single_bash(reply: &Message) -> bool {
    let Message::AssistantBlocks(blocks) = reply else {
        return false;
    };
    let mut calls = blocks.iter().filter_map(|block| match block {
        Content::ToolUse(call) => Some(call),
        _ => None,
    });
    calls.next().is_some_and(|call| call.name == "Bash") && calls.next().is_none()
}

/// A refusal's marker follows the whole result batch, including cancellations.
/// Stop at the next prompt or reply, even when the batch has no marker.
fn tool_marker(records: &[Record], at: usize) -> Option<Phase> {
    let (before, results) = records.split_at(at);
    for (i, record) in results.iter().enumerate() {
        let followed_by_prompt = matches!(results.get(i + 1), Some(Record::Prompt { .. }));
        let blocks = match record {
            Record::QueuedRefusal if followed_by_prompt => return Some(Phase::Asking),
            Record::QueuedRefusal => return Some(Phase::Running),
            Record::Message(Message::UserBlocks(blocks)) => blocks,
            _ => break,
        };
        for block in blocks {
            let Content::Text(text) = block else { continue };
            if text.trim_end_matches('\n') != INTERRUPTED {
                continue;
            }
            // A prompt can arrive after Bash has stopped. Its presence alone
            // cannot turn the separate, LF-free marker into a permission refusal.
            if i == 0 || (text == INTERRUPTED && !followed_by_prompt) {
                return Some(Phase::Running);
            }
            if i == 1
                && blocks.len() == 1
                && text == INTERRUPTED
                && matches!(before.last(), Some(Record::Message(reply)) if single_bash(reply))
            {
                return Some(Phase::Running);
            }
            return Some(Phase::Asking);
        }
    }
    None
}

fn resolve_points(points: &mut [Point], reopened: &Reopened, recorder: &Recorder) {
    for point in points {
        let record = recorder.checkpoints()[point.index];
        point.history = reopened.starts.get(&record).copied();
    }
}

/// The transcript of a reopened Session, drawn from the `records` its journal kept as it was
/// shown live: each prompt; each reply's visible text; a call that ran, collapsed to its row; a
/// denied or refused call; a call the user interrupted, or whose result the journal never got,
/// with 'No result recorded for 1 call', its command and the interruption; and each finished
/// Turn's completion row (fixtures/sessions/killed-action-continue-120x40.json,
/// esc-interrupt-resume-120x40.json, resume-picker-and-continue-120x40.json). What the Session
/// owed and wrote later, such as 'No response requested.', is not shown. A call's file is shown as
/// `places` show it.
fn transcript(
    records: &[Record],
    places: Option<&Places>,
    mode: Mode,
    mcp: &McpTools,
    recorder: &Recorder,
    points: &mut Vec<Point>,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut calls = Vec::new();
    let unrecorded = |calls: &mut Vec<Call>, entries: &mut Vec<Entry>| {
        for call in calls.drain(..) {
            entries.push(if call.tool == tools::plan::ENTER.name {
                entry_rows(Entering::Interrupted)
            } else {
                Entry::Rows(call.stopped("No result recorded for 1 call"))
            });
        }
    };
    let mut checkpoints = recorder
        .checkpoints()
        .iter()
        .copied()
        .enumerate()
        .peekable();
    for (at, record) in records.iter().enumerate() {
        if let Some((index, _)) = checkpoints.next_if(|&(_, position)| position == at) {
            // /compact checkpoints its summary immediately before the command.
            let source = if matches!(record, Record::Message(Message::Summary(_))) {
                records.get(at + 1).unwrap_or(record)
            } else {
                record
            };
            let line = match source {
                Record::Prompt {
                    message: Message::User(line) | Message::ExpandedPrompt { line, .. },
                    ..
                }
                | Record::Command { line, .. } => Some(line.clone()),
                Record::Prompt {
                    message: Message::UserBlocks(blocks),
                    ..
                } => {
                    let line: String = blocks
                        .iter()
                        .filter_map(|block| match block {
                            Content::Text(text) if text != USER_INTERRUPT => Some(text.as_str()),
                            _ => None,
                        })
                        .collect();
                    (!line.is_empty()).then_some(line)
                }
                _ => None,
            };
            if let Some(line) = line {
                points.push(Point {
                    line,
                    sent: Instant::now(),
                    history: None,
                    transcript: entries.len(),
                    index,
                });
            }
        }
        match record {
            Record::RewindSummary(boundary) => super::rewind::show_summary(
                &mut entries,
                points,
                boundary,
                recorder.checkpoints(),
                recorder.transcript_path().as_deref(),
                places.and_then(|p| p.home.as_deref()),
            ),
            Record::Message(Message::Summary(summary)) => {
                entries.push(Entry::Summary(summary.clone()))
            }
            Record::Message(
                Message::User(prompt) | Message::ExpandedPrompt { line: prompt, .. },
            )
            | Record::Prompt {
                message: Message::User(prompt) | Message::ExpandedPrompt { line: prompt, .. },
                ..
            } => {
                unrecorded(&mut calls, &mut entries);
                entries.push(match bash::summary_of(prompt) {
                    Some(summary) => Entry::Row(format!("● {summary}")),
                    None => Entry::Submitted {
                        line: prompt.clone(),
                        result: Vec::new(),
                    },
                });
            }
            Record::Prompt {
                message: Message::UserBlocks(blocks),
                ..
            } => {
                unrecorded(&mut calls, &mut entries);
                for (i, block) in blocks.iter().enumerate() {
                    if let Content::Text(text) = block {
                        if i == 0 && text == USER_INTERRUPT && blocks.len() > 1 {
                            entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
                        } else {
                            let line = if i + 1 < blocks.len() {
                                text.strip_suffix('\n').unwrap_or(text)
                            } else {
                                text
                            };
                            entries.push(Entry::Submitted {
                                line: line.into(),
                                result: Vec::new(),
                            });
                        }
                    }
                }
            }
            Record::Message(Message::Assistant(text)) if !is_blank(text) => {
                entries.push(Entry::Reply(text.clone()));
            }
            Record::Message(Message::AssistantBlocks(blocks)) => {
                for block in blocks {
                    match block {
                        Content::Text(text) if !is_blank(text) => {
                            entries.push(Entry::Reply(text.clone()));
                        }
                        Content::ToolUse(call) => {
                            let mut shown = Call::streaming(call.name.clone(), Instant::now(), mcp);
                            shown.describe(call, places, mode);
                            shown.phase = Phase::Running;
                            shown.change = points
                                .last()
                                .and_then(|point| recorder.recorded_change(point.index, call));
                            calls.push(shown);
                        }
                        _ => {}
                    }
                }
            }
            Record::PlanResult {
                message: Message::UserBlocks(blocks),
                review,
            } => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    calls.retain(|call| call.id != result.tool_use_id);
                    super::plan::replay(review, places, &mut entries);
                }
            }
            Record::PlanWrite(Message::UserBlocks(blocks), _) => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    calls.retain(|call| call.id != result.tool_use_id);
                    entries.push(Entry::Rows(vec![
                        "● Updated plan".into(),
                        "  ⎿ \u{a0}/plan to preview".into(),
                    ]));
                }
            }
            Record::PlanWrite(..)
            | Record::PlanInterruption(_)
            | Record::PlanExit { .. }
            | Record::PermissionMode { .. }
            | Record::PlanResult { .. } => {}
            Record::Message(Message::UserBlocks(blocks))
            | Record::InvalidResultFlags {
                message: Message::UserBlocks(blocks),
                ..
            } => {
                for block in blocks {
                    if let Content::Text(text) = block {
                        if text == USER_INTERRUPT {
                            entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
                        }
                        if let Some(prompt) = tools::delivered_prompt(text) {
                            entries.push(Entry::Submitted {
                                line: prompt.to_owned(),
                                result: Vec::new(),
                            });
                        }
                    }
                    let Content::ToolResult(result) = block else {
                        continue;
                    };
                    let Some(index) = calls.iter().position(|call| call.id == result.tool_use_id)
                    else {
                        continue;
                    };
                    let mut call = calls.remove(index);
                    if call.tool == "ToolSearch" && result.content != tools::CANCELLED {
                        search_error(&result.content, &mut entries);
                        continue;
                    }
                    if call.tool == tools::plan::ENTER.name {
                        // A separate tool marker follows both No and an ordinary Escape
                        // before the question. Replacement can leave no tool marker at all.
                        let entering = match (result.outcome, result.content.as_str()) {
                            (Outcome::Ran(None | Some(false)), _) => Entering::Entered,
                            (Outcome::NotRun, REJECTED)
                                if tool_marker(records, at + 1).is_some() =>
                            {
                                Entering::Declined
                            }
                            (Outcome::NotRun, REJECTED | tools::CANCELLED) => Entering::Interrupted,
                            (Outcome::NotRun, _) => {
                                let report = Report::Refused;
                                super::plan::error(&report, &result.content, &mut entries);
                                continue;
                            }
                            _ => Entering::Interrupted,
                        };
                        entries.push(entry_rows(entering));
                        continue;
                    }
                    if matches!(result.outcome, Outcome::Ran(None | Some(false))) {
                        if let (Some(header), Some(change)) = (call.header(), call.change.take()) {
                            let mut rows = vec![format!("● {header}")];
                            rows.extend(call.done(&change, None));
                            entries.push(Entry::Rows(rows));
                            continue;
                        }
                    }
                    match result.outcome {
                        Outcome::Ran(failed) => {
                            call.failed = failed == Some(true);
                            call.record_run(&mut entries);
                        }
                        Outcome::NotRun if result.content != REJECTED => {
                            entries.push(Entry::Rows(call.not_run()));
                        }
                        Outcome::NotRun => entries.push(match tool_marker(records, at) {
                            None => Entry::Rows(call.not_run()),
                            Some(_) if call.tool == "Read" || call.pattern.is_some() => {
                                call.rejected_read()
                            }
                            Some(Phase::Running) => {
                                Entry::Rows(call.stopped("No result recorded for 1 call"))
                            }
                            Some(_) => Entry::Rows(call.stopped("Did not run 1 call")),
                        }),
                        Outcome::Unknown => {
                            entries
                                .push(Entry::Rows(call.stopped("No result recorded for 1 call")));
                        }
                    }
                }
            }
            Record::Command { line, result } => entries.push(Entry::Submitted {
                line: line.clone(),
                result: result.clone(),
            }),
            Record::TurnEnded { elapsed_ms, clock } => {
                unrecorded(&mut calls, &mut entries);
                let elapsed = Duration::from_millis(*elapsed_ms);
                entries.push(Entry::Row(worked_row(elapsed, clock)));
            }
            Record::Message(Message::Assistant(_) | Message::System(_) | Message::Attached(_))
            | Record::QueuedRefusal
            | Record::NoResponse
            | Record::InvalidResultFlags { .. }
            | Record::Prompt { .. }
            | Record::Title(_) => {}
            Record::TurnError { text, status, .. } => {
                show_error(&mut entries, *status, text.clone())
            }
        }
    }
    unrecorded(&mut calls, &mut entries);
    entries
}

/// A refused key belongs under the prompt (fixtures/terminal/error-401-120x40.json).
/// Stream errors keep their detail row. Other failures are API notices.
fn show_error(entries: &mut Vec<Entry>, status: Option<u16>, text: String) {
    if status == Some(401) {
        if let Some(Entry::Submitted { result, .. }) = entries
            .iter_mut()
            .rev()
            .find(|entry| matches!(entry, Entry::Submitted { .. }))
        {
            result.push(text);
        }
    } else if text.starts_with("  ⎿ ") {
        entries.push(Entry::Row(text));
    } else {
        entries.push(Entry::Notice(text));
    }
}

/// Render saved records without installing a journal or restoring history into a live chat.
pub(super) fn preview(records: &[Record]) -> Vec<Entry> {
    let recorder = Recorder::new(Box::new(crate::application::session::Unsaved));
    transcript(
        records,
        None,
        Mode::Default,
        &McpTools::new(),
        &recorder,
        &mut Vec::new(),
    )
}

/// What a tool's group row counts: shell commands for Bash, calls otherwise.
fn noun(tool: &str) -> &'static str {
    match tool {
        "Bash" => "shell command",
        _ => "call",
    }
}

/// A description's first word in its -ing form, as the comparator's group row shows a running
/// call ('Create a marker directory' as 'Creating a marker directory', 'Print a marker' as
/// 'Printing a marker', 'Ping the loopback address …' as 'Pinging …'): a final silent e is
/// dropped and a final consonant after a single vowel of a short word is doubled. Verbs beyond
/// these measured ones follow the same English rules.
pub(super) fn gerund(description: &str) -> String {
    let (word, rest) = description
        .split_once(' ')
        .map_or((description, ""), |(word, rest)| (word, rest));
    let original: Vec<char> = word.chars().collect();
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    let vowel = |c: char| "aeiou".contains(c);
    let vowels = lower.iter().filter(|c| vowel(**c)).count();
    let keep = |count: usize| original[..count].iter().collect::<String>();
    let stem = match lower.as_slice() {
        [.., 'i', 'e'] if original.len() == lower.len() => format!("{}y", keep(lower.len() - 2)),
        [.., a, 'e'] if !matches!(a, 'e' | 'o' | 'y') && lower.len() > 2 => {
            keep(original.len() - 1)
        }
        [.., a, b, c]
            if vowels == 1 && !vowel(*a) && vowel(*b) && !vowel(*c) && !"wxy".contains(*c) =>
        {
            format!("{word}{}", original[original.len() - 1])
        }
        _ => word.to_owned(),
    };
    match rest {
        "" => format!("{stem}ing"),
        rest => format!("{stem}ing {rest}"),
    }
}

#[derive(Clone)]
enum PromptFailure {
    Blocked(String),
    Journal(String),
}

enum Event {
    Delta(Delta),
    AgentReply(String, Vec<String>),
    /// A call needs approval; the answer goes back on the sender.
    Ask(ToolUse, Question, Sender<Answer>),
    Collect(Dialog),
    Plan(tools::plan::Approval, Sender<Answer>),
    /// The call with this ID is about to run.
    Running(String),
    /// The result and report belong to the same tool-use block, even for a refusal; `hook`
    /// says that a PreToolUse hook blocked the call.
    Answered {
        id: String,
        report: Report,
        content: String,
        failed: bool,
        hook: bool,
    },
    /// What keeps a configured tool hook from running, told once.
    Notice(String),
    /// The read that ran attached these files, named relative to the working directory.
    Loaded(String, Vec<String>),
    /// A TaskStop call ended a background command; the background commands still running.
    Stopped(Vec<tools::RunningShell>),
    TakePrompts(Handoff),
    /// The prompt was blocked or could not be recorded.
    Unrecorded(PromptFailure),
    /// The Turn ended: with the shell's Actions, the Turn and the messages it added.
    End {
        launch: Option<Arc<Outgoing>>,
        result: Result<Option<tools::Turn>, TurnError>,
        request_failed: bool,
    },
}

/// A file change prompt's choice that switches the Session to acceptEdits.
const ACCEPT_EDITS: &str = "Yes, and switch to accept edits (auto-approve file edits and common \
                            file commands) for this session";

/// The permission prompt: the call, what it is asked with, its file as the header names it, the
/// line diff its preview draws, worked out once as it opens rather than at each frame, the
/// focused choice, how many Downs past the last choice have not been undone by an Up yet, whether
/// a frame has shown it, the inputs Tab made of Yes and of No (Tab to amend), each with its own
/// words, and where the answer goes.
struct Prompt {
    mcp: Option<Arc<McpTool>>,
    call: ToolUse,
    search: Option<String>,
    question: Question,
    file: String,
    hunks: Vec<Hunk>,
    focus: usize,
    past: usize,
    drawn: bool,
    description_expanded: bool,
    amend: [Option<Amend>; 2],
    reply: Sender<Answer>,
}

/// The input Tab makes of Yes or No: the words typed and the cursor's place in them, in
/// characters.
#[derive(Default)]
struct Amend {
    words: String,
    at: usize,
}

impl Amend {
    /// The byte the cursor is at.
    fn byte(&self) -> usize {
        self.words
            .char_indices()
            .nth(self.at)
            .map_or(self.words.len(), |(byte, _)| byte)
    }

    /// Adds `c` at the cursor, which moves past it.
    fn insert(&mut self, c: char) {
        self.words.insert(self.byte(), c);
        self.at += 1;
    }

    /// Removes the character before the cursor, if there is one.
    fn backspace(&mut self) {
        if self.at > 0 {
            self.at -= 1;
            self.words.remove(self.byte());
        }
    }
}

impl Prompt {
    /// The choices: Yes, the second choice its offer gives, and No. Ryuzi has no auto-mode choice
    /// (ADR 0025). The second choice names the rule it saves, the directory it adds (the
    /// command's path, or the folder that holds a path not made yet), or the switch to
    /// acceptEdits (fixtures/authorization/bash-repeat-approval-120x40.json,
    /// prompt-digits-and-mode-cycle-120x40.json).
    fn choices(&self) -> Vec<String> {
        if self.call.name == tools::plan::ENTER.name {
            return super::plan::ENTER_CHOICES.map(str::to_owned).to_vec();
        }
        let second = match &self.question.offer {
            Offer::Directory(dir) => Some(format!(
                "Yes, and always allow access to {} from this project",
                dir.display()
            )),
            Offer::Rule(_) if self.mcp.is_some() => Some("Yes, and don't ask again for".into()),
            Offer::Rule(rule) => Some(match &self.question.ask {
                Ask::Skill { workspace, .. } => format!(
                    "Yes, and don't ask again for {} in {}",
                    web_permission_text(rule.content.as_deref().unwrap_or_default(), false),
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::ToolSearch { workspace, .. } => format!(
                    "Yes, and don't ask again for ToolSearch commands in {}",
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::WebSearch(workspace) => format!(
                    "Yes, and don't ask again for Web Search commands in {}",
                    web_permission_text(&workspace.to_string_lossy(), false)
                ),
                Ask::WebFetch { host, .. } => format!("Yes, and don't ask again for {host}"),
                _ => format!(
                    "Yes, and don\u{2019}t ask again for: {}",
                    rule.content.as_deref().unwrap_or_default()
                ),
            }),
            Offer::AcceptEditsFromPlan | Offer::AcceptEdits => Some(ACCEPT_EDITS.to_owned()),
            // fixtures/authorization/edit-write-remaining-120x40.json, the outside Write.
            Offer::AcceptEditsIn(dir) => Some(format!(
                "{ACCEPT_EDITS}; Yes, and always allow access to {} for this session",
                dir.display()
            )),
            // fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir.
            Offer::SessionFolder(dir) => Some(format!(
                "Yes, and always allow access to {} for this session",
                dir.display()
            )),
            Offer::ReadFolder(dir) => Some(format!(
                "Yes, allow reading from {} during this session",
                permission::posix_path(dir)
            )),
            Offer::Nothing => None,
        };
        let mut choices = vec!["Yes".to_owned()];
        if let Some(mut label) = second {
            if self.file_shortcut() {
                label.push_str(" (shift+tab)");
            }
            choices.push(label);
        }
        let no = if self.call.name == "WebFetch" {
            "No, and tell Ryuzi what to do differently (esc)"
        } else {
            "No"
        };
        choices.push(no.to_owned());
        choices
    }

    fn file_shortcut(&self) -> bool {
        if self.call.name == "NotebookEdit" {
            return self.question.offer == Offer::AcceptEdits;
        }
        matches!(self.call.name.as_str(), "Write" | "Edit")
            && matches!(
                self.question.offer,
                Offer::AcceptEdits
                    | Offer::AcceptEditsFromPlan
                    | Offer::AcceptEditsIn(_)
                    | Offer::SessionFolder(_)
            )
    }

    /// The Bash rule is edited at its end (edit-saved-bash-rule-120x40.json).
    fn is_rule(&self, index: usize) -> bool {
        index == 1 && self.call.name == "Bash" && matches!(self.question.offer, Offer::Rule(_))
    }

    /// Whether Tab turns choice `index` into an input for the user's words: Yes and No do
    /// (fixtures/authorization/bash-prompt-amend-120x40.json), on the WebSearch prompt too
    /// (web-tools-120x40.json: its hint offers Tab on choices 1 and 3). The WebFetch prompt has
    /// plain choices and no hint row (the same fixture; the comparator's Fetch dialog passes
    /// its choices no feedback input, chunk-7efwbsvy.js). EnterPlanMode's question has plain
    /// choices too.
    fn amendable(&self, index: usize) -> bool {
        !matches!(self.call.name.as_str(), "WebFetch" | "EnterPlanMode")
            && (index == 0 || index + 1 == self.choices().len())
    }

    /// Where the input of choice `index` is kept: Yes and No each have their own.
    fn slot(&self, index: usize) -> Option<usize> {
        self.amendable(index).then_some(usize::from(index != 0))
    }

    /// The input of choice `index`, if Tab opened one there.
    fn input(&self, index: usize) -> Option<&Amend> {
        self.amend[self.slot(index)?].as_ref()
    }

    /// Moves the focus to choice `to`. The input left behind stays open with its words, and
    /// closes if it holds none (the comparator measured on the Bash prompt, 2026-12-14, ticket
    /// 34; its bundle, chunk-kjvk014p.js, handleFocus, tests the trimmed words).
    fn focus_on(&mut self, to: usize) {
        if let Some(slot) = self.slot(self.focus).filter(|_| to != self.focus) {
            if self.amend[slot]
                .as_ref()
                .is_some_and(|input| input.words.trim().is_empty())
            {
                self.amend[slot] = None;
            }
        }
        self.focus = to;
    }

    /// The label of choice `index` while it is an input: its word, a comma, and the words typed
    /// or the placeholder; and how many cells come before the words. The placeholders of the
    /// generic tool prompt, which asks about a WebSearch, have no 'and' (the comparator's bundle,
    /// chunk-kjvk014p.js: 'tell Claude what to do next', 'tell Claude what to do differently';
    /// not measured on a screen).
    fn amend_label(&self, index: usize, words: &str) -> (String, usize) {
        let (word, placeholder) = match index {
            0 => ("Yes", "tell Ryuzi what to do next"),
            _ => ("No", "tell Ryuzi what to do differently"),
        };
        let and = match self.call.name.as_str() {
            "WebSearch" => "",
            _ => "and ",
        };
        let shown = match words.is_empty() {
            true => format!("{and}{placeholder}"),
            false => words.to_owned(),
        };
        (format!("{word}, {shown}"), word.len() + 2)
    }

    /// The key hint: Tab to amend is offered while Yes or No has focus and is not an input yet,
    /// whether or not the other one is.
    fn hint(&self) -> &'static str {
        match self.input(self.focus).is_none() && self.amendable(self.focus) {
            true => " Esc to cancel · Tab to amend",
            false => " Esc to cancel",
        }
    }
}

#[cfg(test)]
mod sign_in {
    use super::*;
    use crate::adapters::output::credentials::{tests::Scrambling, FILE};
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::chat::{Catalog, CredentialStore, Provider, Request};
    use crate::domain::turn::{Event, Reply};

    #[derive(Default)]
    struct Script {
        connections: Mutex<Vec<String>>,
        requests: Mutex<Vec<String>>,
    }

    impl Provider for Script {
        fn id(&self) -> &str {
            "openai"
        }

        fn name(&self) -> &str {
            "OpenAI"
        }

        fn connect(&self, key: &Credential) -> Result<Catalog, String> {
            self.connections.lock().unwrap().push(
                key.account_id
                    .clone()
                    .unwrap_or_else(|| "environment".into()),
            );
            if key.secret().starts_with("refused") {
                return Err(format!("Access denied for {}", key.secret()));
            }
            Ok(Catalog {
                models: None,
                default: Some("sample".into()),
            })
        }

        fn stream(
            &self,
            _: &Request,
            key: &Credential,
            _: &mut dyn FnMut(Delta),
            _: &mut dyn FnMut(Event),
            _: &Interrupt,
        ) -> Result<Reply, TurnError> {
            self.requests
                .lock()
                .unwrap()
                .push(key.account_id.clone().unwrap());
            Err(TurnError::Cut)
        }
    }

    fn session(name: &str) -> (Scratch, Arc<Script>, Conversation) {
        let scratch = Scratch::new(name);
        let file = scratch.0.join(FILE);
        let provider = Arc::new(Script::default());
        let store = Protected::at(Some(file.clone()), Scrambling);
        let chat = Chat::new(vec![provider.clone()], Box::new(store));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        view.sign_in_file = Some(file);
        (scratch, provider, view)
    }

    fn press(view: &mut Conversation, key: Key, log: &mut Vec<Entry>) {
        view.drawn();
        view.key(
            key,
            (120, 40),
            log,
            &mut Default::default(),
            &mut Default::default(),
        );
    }

    fn key_login(view: &mut Conversation, input: &str) -> Vec<Entry> {
        let mut log = Vec::new();
        view.login("openai work", "/login openai work".into(), &mut log);
        view.paste(input);
        let rows = view.panel(120).unwrap();
        assert_eq!(rows[5], format!("  ❯ {}", "•".repeat(input.len())));
        assert!(!rows.join(" ").contains(input));
        press(view, Key::Enter, &mut log);
        log
    }

    fn browser(view: &mut Conversation) {
        view.start_operation("/connect".into(), "Waiting".into(), |_| {
            let grant = serde_json::json!({"plan_provider":"openai","access_token":"synthetic"});
            Ok(OperationResult::Login(
                "openai".into(),
                "work".into(),
                Credential::oauth(grant, None).unwrap(),
            ))
        });
        view.queue_completed_operation();
    }

    fn receipt(log: &[Entry]) -> &str {
        let [Entry::Submitted { result, .. }] = log else {
            panic!("expected one result")
        };
        assert_eq!(result.len(), 1);
        &result[0]
    }

    const SAVED: &str = "Saved openai account work. Using it for this Session.";

    fn send(view: &mut Conversation) {
        let outgoing = view.chat.submit("Next").unwrap();
        assert!(matches!(
            outgoing.run(&mut |_| {}, &Interrupt::default()),
            Err(TurnError::Cut)
        ));
    }

    fn check_activation(plan: bool) {
        let (_scratch, provider, mut view) =
            session(if plan { "browser-login" } else { "key-login" });
        let log = if plan {
            browser(&mut view);
            let mut log = Vec::new();
            view.poll_operation(&mut log);
            view.poll_operation(&mut log);
            log
        } else {
            key_login(&mut view, "synthetic")
        };
        assert_eq!(receipt(&log), SAVED);
        let store = view.sign_in_store();
        let accounts = store.accounts("openai").unwrap();
        assert_eq!(accounts.len(), 1);
        assert!(accounts[0].default);
        assert_eq!(store.named("openai", "work").unwrap().is_plan(), plan);
        let id = &accounts[0].id;
        assert_eq!(
            *provider.connections.lock().unwrap(),
            std::slice::from_ref(id)
        );
        send(&mut view);
        assert_eq!(*provider.requests.lock().unwrap(), std::slice::from_ref(id));
    }

    #[test]
    fn masked_key_activates_once() {
        check_activation(false);
    }

    #[test]
    fn browser_activates_once() {
        check_activation(true);
    }

    #[test]
    fn escape_before_address_or_during_exchange_closes_the_listener_without_saving() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::{TcpListener, TcpStream};

        for exchange in [false, true] {
            let (_scratch, provider, mut view) = session(&format!("escape-exchange-{exchange}"));
            let tokens = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let (opened, browser) = mpsc::channel();
            let port = exchange.then(|| tokens.local_addr().unwrap().port());
            view.sign_in_browser = Some((opened, port));
            let mut log = vec![];
            view.login("openai", "/connect".into(), &mut log);
            press(&mut view, Key::Enter, &mut log);
            view.paste("work");
            press(&mut view, Key::Enter, &mut log);
            let stop = view.operation.as_ref().unwrap().interrupt.clone();
            let timeout = Duration::from_secs(5);
            let address = browser.recv_timeout(timeout).unwrap();
            let fields: std::collections::HashMap<_, _> =
                form_urlencoded::parse(address.split_once('?').unwrap().1.as_bytes()).collect();
            let redirect = &fields["redirect_uri"];
            let callback = url::Url::parse(redirect).unwrap().port().unwrap();
            let socket = ([127, 0, 0, 1], callback).into();
            // The address is queued but has not reached the waiting screen yet.
            assert!(!view.panel(120).unwrap().join("").contains("https://"));
            if exchange {
                view.poll(Instant::now(), &mut log, &mut Default::default(), false);
                view.paste(&format!("{redirect}?code=winner&state={}", fields["state"]));
                press(&mut view, Key::Enter, &mut log);
                let (send, pending) = mpsc::channel();
                thread::spawn(move || send.send(tokens.accept()).unwrap());
                let (stream, _) = pending.recv_timeout(timeout).unwrap().unwrap();
                stream.set_read_timeout(Some(timeout)).unwrap();
                let mut reader = BufReader::new(stream);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "))
                    .unwrap();
                let mut body = vec![0; length.parse().unwrap()];
                reader.read_exact(&mut body).unwrap();
                assert!(String::from_utf8(body).unwrap().contains("code=winner"));
                press(&mut view, Key::Esc, &mut log);
                // A successful reply can race the cancellation closing the connection.
                let reply = r#"{"access_token":"late","refresh_token":"refresh","token_type":"Bearer","expires_in":3600}"#;
                let _ = write!(
                    reader.get_mut(),
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                );
            } else {
                press(&mut view, Key::Esc, &mut log);
            }
            assert!(stop.is_set());
            view.interrupted.pop().unwrap().join().unwrap();
            assert!(TcpStream::connect_timeout(&socket, Duration::from_millis(200)).is_err());
            view.poll_operation(&mut log);
            assert!(log.is_empty());
            assert!(view
                .panel(120)
                .unwrap()
                .join("")
                .contains("Name this account"));
            assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
            assert!(provider.connections.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn pending_escape_cancels_a_queued_panel_login_before_it_can_save() {
        let (_scratch, provider, mut view) = session("cancel-connect-browser");
        let mut panel = connect::Panel::open(view.connect_providers(), "/login");
        panel.key(Key::Enter);
        panel.key(Key::Enter);
        panel.paste("work");
        assert!(matches!(
            panel.key(Key::Enter),
            connect::Action::StartBrowser { .. }
        ));
        let worker = panel.start_browser().unwrap();
        worker
            .updates
            .send(enrollment::SignInUpdate::Address(
                "https://example.invalid/".into(),
            ))
            .unwrap();
        panel.poll();
        panel.key(Key::Enter);
        assert!(worker.answers.try_recv().is_err());
        view.panel = Some(Panel::Connect(panel));
        view.paste("pending-secret");
        assert!(view.panel(120).unwrap().join("").contains('•'));
        browser(&mut view);
        let mut log = vec![];
        view.poll(Instant::now(), &mut log, &mut Default::default(), true);
        press(&mut view, Key::Esc, &mut log);
        view.poll_operation(&mut log);
        assert!(log.is_empty());
        assert!(view
            .panel(120)
            .unwrap()
            .iter()
            .any(|r| r == "  ❯ Account label  work▏"));
        assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
        assert!(provider.connections.lock().unwrap().is_empty());
        assert!(provider.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn cancelled_browser_discards_even_a_queued_success() {
        let (_scratch, provider, mut view) = session("cancel-browser");
        browser(&mut view);
        let mut log = Vec::new();
        view.withdraw(&mut log);
        view.poll_operation(&mut log);
        assert_eq!(receipt(&log), "Operation cancelled.");
        assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
        assert!(provider.connections.lock().unwrap().is_empty());
        log.clear();
        browser(&mut view);
        view.poll_operation(&mut log);
        assert_eq!(receipt(&log), SAVED);
        assert_eq!(provider.connections.lock().unwrap().len(), 1);
    }

    #[test]
    fn sign_in_keeps_a_usable_model_on_another_provider() {
        use crate::adapters::output::recording::Recording;

        let (_scratch, provider, mut view) = session("sign-in-other-model");
        let other = Recording::new("opencode-free", "Public", &["other"], Some("other")).shared();
        view.chat.register_public(other.clone());
        let mut log = Vec::new();
        view.login("openai work", "/connect".into(), &mut log);
        view.paste("synthetic");
        press(&mut view, Key::Enter, &mut log);
        assert_eq!(receipt(&log), SAVED);
        assert_eq!(provider.connections.lock().unwrap().len(), 1);
        let outgoing = view.chat.submit("Next").unwrap();
        assert_eq!(outgoing.recipient(), "opencode-free");
        outgoing.run(&mut |_| {}, &Interrupt::default()).unwrap();
        assert!(provider.requests.lock().unwrap().is_empty());
        assert_eq!(other.requests().len(), 1);
    }

    fn previous(view: &mut Conversation) -> String {
        let mut store = view.sign_in_store();
        store
            .change(
                "openai",
                Change::Add("home", &Credential::api_key("previous"), false),
            )
            .unwrap();
        view.chat.login("openai").unwrap();
        store.named("openai", "home").unwrap().account_id.unwrap()
    }

    #[test]
    fn default_is_assigned_only_if_missing_on_reopen() {
        for remove in [false, true] {
            let (_scratch, provider, mut view) = session("sign-in-default");
            let home = previous(&mut view);
            if remove {
                let mut store = view.sign_in_store();
                store
                    .change(
                        "openai",
                        Change::Add("other", &Credential::api_key("another"), false),
                    )
                    .unwrap();
                store.change("openai", Change::Delete("home")).unwrap();
            }
            assert_eq!(receipt(&key_login(&mut view, "synthetic")), SAVED);
            let store = view.sign_in_store();
            let work = store.named("openai", "work").unwrap().account_id.unwrap();
            send(&mut view);
            assert_eq!(
                *provider.requests.lock().unwrap(),
                std::slice::from_ref(&work)
            );
            let default = store.load("openai").unwrap().unwrap();
            assert_eq!(default.account_id, Some(if remove { work } else { home }));
        }
    }

    #[test]
    fn failed_activation_keeps_the_route_and_redacts_the_reason() {
        let (_scratch, provider, mut view) = session("sign-in-failure");
        let home = previous(&mut view);
        let log = key_login(&mut view, "refused");
        assert_eq!(receipt(&log), "Saved openai account work. Activation failed: Access denied for <token>. Account not in use.");
        assert!(view.sign_in_store().named("openai", "work").is_ok());
        send(&mut view);
        assert_eq!(*provider.requests.lock().unwrap(), [home]);
    }

    mod account_actions {
        use super::*;

        fn pair(name: &str) -> (Scratch, Arc<Script>, Conversation) {
            let (scratch, provider, mut view) = session(name);
            previous(&mut view);
            let grant = serde_json::json!({"plan_provider":"openai","access_token":"synthetic"});
            let plan = Credential::oauth(grant, None).unwrap();
            view.sign_in_store()
                .change("openai", Change::Add("work", &plan, false))
                .unwrap();
            (scratch, provider, view)
        }

        fn open(view: &mut Conversation) {
            let mut log = vec![];
            view.login("openai", "/login openai".into(), &mut log);
            assert!(log.is_empty() && view.panel(120).is_some());
        }

        fn keys(view: &mut Conversation, keys: &[Key]) {
            for &key in keys {
                press(view, key, &mut vec![]);
            }
        }

        fn rows(view: &Conversation) -> String {
            view.panel(120).unwrap().join("\n")
        }

        #[test]
        fn logout_after_panel_sign_in_removes_only_the_selected_account() {
            for (provider, line) in [("", "/logout"), ("openai", "/logout openai")] {
                let (_scratch, script, mut view) = session("panel-logout");
                let home = previous(&mut view);
                open(&mut view);
                keys(&mut view, &[Key::Up, Key::Enter, Key::Down, Key::Enter]);
                view.paste("work");
                keys(&mut view, &[Key::Enter]);
                view.paste("synthetic");
                let mut log = vec![];
                press(&mut view, Key::Enter, &mut log);
                assert_eq!(receipt(&log), SAVED);
                keys(&mut view, &[Key::Esc]);
                view.chat.restore(vec![Message::User("Earlier".into())]);
                log.clear();
                view.logout(provider, line.into(), &mut log);
                assert_eq!(
                    receipt(&log),
                    "Successfully logged out from your OpenAI account."
                );
                let store = view.sign_in_store();
                assert_eq!(store.accounts("openai").unwrap().len(), 1);
                assert_eq!(
                    store.load("openai").unwrap().unwrap().account_id,
                    Some(home)
                );
                assert!(view.chat.selected_label("openai").is_none());
                assert!(view.chat.active().is_none());
                assert!(view.chat.catalogs().is_empty());
                assert!(!view.chat.history().is_empty());
                assert!(view.chat.submit("Next").is_err());
                assert_eq!(script.connections.lock().unwrap().len(), 2);
                open(&mut view);
                assert!(!rows(&view).contains("✔"));
            }
        }

        #[test]
        fn logout_preserves_access_when_the_selected_revision_was_replaced() {
            let (_scratch, _, mut view) = session("panel-logout-replaced");
            assert_eq!(receipt(&key_login(&mut view, "synthetic")), SAVED);
            let mut store = view.sign_in_store();
            store
                .change(
                    "openai",
                    Change::Add("work", &Credential::api_key("other"), true),
                )
                .unwrap();
            let mut log = vec![];
            view.logout("", "/logout".into(), &mut log);
            assert!(receipt(&log).contains("Couldn't log out"));
            assert_eq!(view.chat.selected_label("openai"), Some("work"));
            assert!(view.chat.active().is_some());
            assert_eq!(store.accounts("openai").unwrap().len(), 1);
        }

        #[test]
        fn environment_only_row_connects_after_consent_without_inference() {
            for choice in [Key::Enter, Key::Char('s')] {
                let (_scratch, provider, mut view) = session("environment-only");
                view.chat.use_environment(
                    "openai",
                    "TEST_SOURCE",
                    Credential::api_key("synthetic"),
                );
                view.open_connect("/connect".into());
                keys(&mut view, &[Key::Enter]);
                let list = rows(&view);
                assert!(list.contains("❯ 1. Environment key · TEST_SOURCE"));
                assert!(list.contains("2. Add account"));
                assert!(list.contains("Enter to use this Session"));
                assert!(
                    !list.contains("synthetic")
                        && !list.contains("rename")
                        && !list.contains("remove")
                );
                keys(&mut view, &[Key::Char('n'), Key::Char('d')]);
                assert_eq!(rows(&view), list);
                if choice == Key::Char('s') {
                    view.chat.restore(vec![Message::User("Earlier".into())]);
                    keys(&mut view, &[choice]);
                    assert!(rows(&view).contains("❯ No"));
                    keys(&mut view, &[Key::Enter]);
                    assert_eq!(rows(&view), list);
                    assert!(provider.connections.lock().unwrap().is_empty());
                    keys(&mut view, &[choice, Key::Down]);
                }
                keys(&mut view, &[Key::Enter]);
                assert_eq!(*provider.connections.lock().unwrap(), ["environment"]);
                assert!(provider.requests.lock().unwrap().is_empty());
                assert!(view.sign_in_store().accounts("openai").unwrap().is_empty());
                open(&mut view);
                assert!(rows(&view).contains("TEST_SOURCE · ✔ In use here"));
            }
        }

        #[test]
        fn saved_and_environment_rows_wrap_over_actions_only() {
            let (_scratch, _, mut view) = pair("account-list");
            view.chat.use_environment(
                "openai",
                "OPENAI_API_KEY",
                Credential::api_key("synthetic-environment"),
            );
            let work = view.sign_in_store().named("openai", "work").unwrap();
            view.chat.select_account("openai", "work", work).unwrap();
            open(&mut view);
            let list = rows(&view);
            assert!(list.contains("❯ 1. home · API key · User default"));
            assert!(list.contains("2. work · Codex subscription · ✔ In use here"));
            assert!(list.contains("Environment key · OPENAI_API_KEY"));
            assert!(!list.contains("synthetic"));
            keys(&mut view, &[Key::Up]);
            assert!(rows(&view).contains("❯ 4. Add account"));
            keys(&mut view, &[Key::Down]);
            assert!(rows(&view).contains("❯ 1. home"));
            keys(&mut view, &[Key::Up, Key::Up]);
            let Some(Panel::Accounts(panel)) = &mut view.panel else {
                unreachable!()
            };
            let script = Arc::new(Script::default());
            panel.script = Some(script.clone());
            keys(&mut view, &[Key::Char('c')]);
            let until = Instant::now() + Duration::from_secs(5);
            while rows(&view).contains("Checking") {
                assert!(Instant::now() < until);
                view.poll(Instant::now(), &mut vec![], &mut Default::default(), false);
                thread::yield_now();
            }
            assert!(rows(&view).contains("Environment key · connection OK"));
            assert_eq!(*script.connections.lock().unwrap(), ["environment"]);
            assert_eq!(view.chat.selected_label("openai"), Some("work"));
            keys(&mut view, &[Key::Char('s')]);
            assert!(view.chat.selected_label("openai").is_none());
            assert!(view.sign_in_store().accounts("openai").unwrap()[0].default);
            open(&mut view);
            assert!(rows(&view).contains("OPENAI_API_KEY · ✔ In use here"));
        }

        #[test]
        fn only_enter_changes_the_reopened_default() {
            let (_scratch, _, mut view) = pair("account-default");
            open(&mut view);
            keys(&mut view, &[Key::Down, Key::Enter]);
            assert_eq!(view.chat.selected_label("openai"), Some("work"));
            open(&mut view);
            keys(&mut view, &[Key::Char('s')]);
            assert_eq!(view.chat.selected_label("openai"), Some("home"));
            open(&mut view);
            assert!(rows(&view).contains("home · API key · ✔ In use here"));
            assert!(rows(&view).contains("work · Codex subscription · User default"));
            let store = view.sign_in_store();
            assert_eq!(
                store.load("openai").unwrap().unwrap().account_id,
                store.named("openai", "work").unwrap().account_id
            );
        }

        #[test]
        fn no_connection_or_default_change_until_yes() {
            for choice in [Key::Enter, Key::Char('s')] {
                let (_scratch, provider, mut view) = pair("account-consent");
                let store = view.sign_in_store();
                let work = store.named("openai", "work").unwrap().account_id.unwrap();
                view.chat.restore(vec![Message::User("Earlier".into())]);
                open(&mut view);
                keys(&mut view, &[Key::Down, choice]);
                assert_eq!(view.panel(120).unwrap()[3], " ❯ No");
                assert_eq!(provider.connections.lock().unwrap().len(), 1);
                keys(&mut view, &[Key::Enter]);
                assert!(rows(&view).contains("❯ 2. work"));
                assert!(store.accounts("openai").unwrap()[0].default);
                assert_eq!(provider.connections.lock().unwrap().len(), 1);
                keys(&mut view, &[choice, Key::Up]);
                assert_eq!(provider.connections.lock().unwrap().len(), 1);
                keys(&mut view, &[Key::Enter]);
                assert_eq!(provider.connections.lock().unwrap()[1], work);
                assert!(provider.requests.lock().unwrap().is_empty());
                assert_eq!(
                    store.accounts("openai").unwrap()[1].default,
                    choice == Key::Enter
                );
                send(&mut view);
                assert_eq!(*provider.requests.lock().unwrap(), [work]);
            }
        }

        #[test]
        fn rename_preserves_the_selected_id_and_default() {
            let (_scratch, _, mut view) = pair("account-rename");
            let store = view.sign_in_store();
            let id = store.accounts("openai").unwrap()[0].id.clone();
            open(&mut view);
            keys(&mut view, &[Key::Char('s')]);
            open(&mut view);
            keys(&mut view, &[Key::Char('n'), Key::Char('x'), Key::Esc]);
            assert!(rows(&view).contains("home ·"));
            keys(&mut view, &[Key::Char('n')]);
            view.paste("work");
            keys(&mut view, &[Key::Enter]);
            assert!(rows(&view).contains("already exists"));
            keys(&mut view, &[Key::Backspace, Key::Char('d'), Key::Enter]);
            let renamed = &store.accounts("openai").unwrap()[0];
            assert_eq!(renamed.id, id);
            assert_eq!(view.chat.selected_label("openai"), Some("word"));
            assert!(rows(&view).contains("word · API key · ✔ In use here · User default"));
        }

        #[test]
        fn active_removal_shows_any_revoke_warning_before_the_route_notice() {
            let route = "No account in use for OpenAI in this Session.";
            let warning = "The sign-in service did not revoke the sign-in (HTTP 500). \
                           The account is removed from this computer.";
            for (status, expected) in [
                ("200 OK", route.to_owned()),
                ("500 Internal Server Error", format!("{warning} {route}")),
            ] {
                enrollment::with_panel_revoke(status, |plan| {
                    let (_scratch, _, mut view) = session("active-removal");
                    view.sign_in_store()
                        .change("openai", Change::Add("work", &plan, false))
                        .unwrap();
                    view.chat.login("openai").unwrap();
                    view.open_connect("/connect".into());
                    keys(&mut view, &[Key::Enter]);
                    assert!(rows(&view).contains("work · Codex subscription · ✔ In use here"));
                    keys(&mut view, &[Key::Char('d'), Key::Down, Key::Enter]);
                    let panel = view.panel(120).unwrap();
                    let footer = panel
                        .iter()
                        .position(|row| row.contains("Esc to go back"))
                        .unwrap();
                    assert_eq!(panel[footer + 1..].concat(), format!("  {expected}"));
                });
            }
        }

        #[test]
        fn removal_requires_explicit_confirmation_and_drops_only_that_route() {
            let (_scratch, provider, mut view) = pair("account-delete");
            let store = view.sign_in_store();
            let work = store.named("openai", "work").unwrap().account_id.unwrap();
            open(&mut view);
            keys(&mut view, &[Key::Char('d')]);
            assert!(rows(&view).contains("Remove saved sign-in for home?"));
            assert!(rows(&view).contains("❯ Keep"));
            keys(
                &mut view,
                &[Key::Down, Key::Esc, Key::Char('d'), Key::Enter],
            );
            assert_eq!(store.accounts("openai").unwrap().len(), 2);
            keys(&mut view, &[Key::Char('d'), Key::Down, Key::Enter]);
            assert_eq!(store.accounts("openai").unwrap().len(), 1);
            assert!(rows(&view).contains("No account in use"));
            assert!(!rows(&view).contains("✔"));
            assert!(view.chat.active().is_none());
            assert!(view.chat.submit("Next").is_err());
            assert_eq!(provider.connections.lock().unwrap().len(), 1);
            keys(&mut view, &[Key::Char('s')]);
            send(&mut view);
            assert_eq!(*provider.requests.lock().unwrap(), [work]);
        }

        #[test]
        fn removing_a_session_choice_does_not_fall_back_to_the_default() {
            let (_scratch, provider, mut view) = pair("account-no-fallback");
            open(&mut view);
            keys(&mut view, &[Key::Down, Key::Char('s')]);
            open(&mut view);
            keys(&mut view, &[Key::Down, Key::Char('d'), Key::Up, Key::Enter]);
            assert!(rows(&view).contains("home · API key · User default"));
            assert!(!rows(&view).contains("✔"));
            assert!(view.chat.submit("Next").is_err());
            assert_eq!(provider.connections.lock().unwrap().len(), 2);
            assert!(provider.requests.lock().unwrap().is_empty());
            keys(&mut view, &[Key::Esc]);
            assert!(rows(&view).contains("❯ 1. OpenAI · Not in use here · 1 saved"));
        }

        #[test]
        fn removal_cannot_follow_a_label_to_a_different_id() {
            let (_scratch, _, mut view) = pair("account-reused-label");
            open(&mut view);
            keys(&mut view, &[Key::Char('d'), Key::Down]);
            let mut store = view.sign_in_store();
            store
                .change("openai", Change::Rename("home", "personal"))
                .unwrap();
            store
                .change("openai", Change::Rename("work", "home"))
                .unwrap();
            keys(&mut view, &[Key::Enter]);
            assert_eq!(store.accounts("openai").unwrap().len(), 2);
            assert!(view.chat.active().is_some());
        }

        #[test]
        fn add_opens_methods_and_back_restores_accounts_then_providers() {
            let (_scratch, provider, mut view) = pair("account-add");
            open(&mut view);
            keys(&mut view, &[Key::Up]);
            let mut log = vec![];
            press(&mut view, Key::Enter, &mut log);
            assert!(log.is_empty());
            assert!(rows(&view).contains("Sign in to OpenAI"));
            keys(&mut view, &[Key::Esc]);
            assert!(rows(&view).contains("❯ 3. Add account"));
            keys(&mut view, &[Key::Esc]);
            assert!(rows(&view).contains("❯ 1. OpenAI"));
            assert_eq!(provider.connections.lock().unwrap().len(), 1);
        }

        #[test]
        fn check_uses_the_focused_account_without_a_turn() {
            let (_scratch, provider, mut view) = pair("account-check");
            let work = view
                .sign_in_store()
                .named("openai", "work")
                .unwrap()
                .account_id
                .unwrap();
            open(&mut view);
            let Some(Panel::Accounts(panel)) = &mut view.panel else {
                unreachable!()
            };
            panel.script = Some(provider.clone());
            keys(&mut view, &[Key::Down, Key::Char('c')]);
            let until = Instant::now() + Duration::from_secs(5);
            while rows(&view).contains("Checking") {
                assert!(Instant::now() < until);
                view.poll(Instant::now(), &mut vec![], &mut Default::default(), false);
                thread::yield_now();
            }
            assert!(rows(&view).contains("connection OK"));
            assert_eq!(provider.connections.lock().unwrap()[1], work);
            assert!(provider.requests.lock().unwrap().is_empty());
            assert!(rows(&view).contains("home · API key · ✔ In use here"));
            keys(&mut view, &[Key::Char('c'), Key::Esc]);
            view.poll(Instant::now(), &mut vec![], &mut Default::default(), false);
            assert!(!rows(&view).contains("Checking"));
            assert!(!rows(&view).contains("connection OK"));
            assert!(rows(&view).contains("❯ 2. work"));
        }
    }

    #[test]
    fn only_yes_changes_the_recipient_with_history() {
        for (keys, yes) in [
            (&[Key::Enter][..], false),
            (&[Key::Up, Key::Esc], false),
            (&[Key::Down, Key::Enter], true),
        ] {
            let (_scratch, provider, mut view) = session("sign-in-history");
            let home = previous(&mut view);
            view.chat.restore(vec![Message::User("Earlier".into())]);
            let mut log = key_login(&mut view, "synthetic");
            assert!(log.is_empty());
            let work = view
                .sign_in_store()
                .named("openai", "work")
                .unwrap()
                .account_id
                .unwrap();
            assert_eq!(view.panel(120).unwrap()[3], " ❯ No");
            for &key in keys {
                assert_eq!(
                    *provider.connections.lock().unwrap(),
                    std::slice::from_ref(&home)
                );
                assert!(provider.requests.lock().unwrap().is_empty());
                press(&mut view, key, &mut log);
            }
            assert_eq!(
                receipt(&log),
                if yes {
                    SAVED
                } else {
                    "Saved openai account work. Account unchanged."
                }
            );
            send(&mut view);
            assert_eq!(
                *provider.requests.lock().unwrap(),
                [if yes { work } else { home }]
            );
            assert!(view.sign_in_store().named("openai", "work").is_ok());
        }
    }
}

#[test]
fn account_selection_asks_before_sharing_history() {
    use crate::adapters::output::credentials::Memory;
    let mut chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    chat.restore(vec![Message::User("previous".into())]);
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let key = Credential::api_key("synthetic");
    assert!(conversation
        .choose_saved("/connect", "openai", "personal", key, None)
        .is_none());
    assert!(matches!(
        conversation.panel,
        Some(Panel::Account { confirm: false, .. })
    ));
    let mut transcript = Vec::new();
    conversation.key(
        Key::Enter,
        (120, 40),
        &mut transcript,
        &mut Default::default(),
        &mut Default::default(),
    );
    assert!(!conversation.modal());
    assert!(
        matches!(&transcript[0], Entry::Submitted { result, .. } if result == &["Account unchanged."])
    );
}

#[test]
fn resume_waits_for_cancelled_operation() {
    use crate::adapters::output::credentials::Memory;
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let (release, held) = mpsc::channel();
    conversation.start_operation("/compact".into(), String::new(), move |_| {
        let _ = held.recv();
        Ok(OperationResult::Compacted("Late result".into()))
    });
    let mut transcript = Vec::new();
    conversation.withdraw(&mut transcript);
    assert!(!conversation.busy());
    assert!(!conversation.can_resume());
    release.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while !conversation.can_resume() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    conversation.poll_operation(&mut transcript);
    assert_eq!(transcript.len(), 1);
}

#[test]
fn a_disconnected_count_worker_leaves_a_local_notice_and_no_turn() {
    use crate::adapters::output::credentials::Memory;
    use crate::adapters::output::journal::{Entrypoint, Writer};
    use crate::adapters::output::profile::tests::Scratch;
    let scratch = Scratch::new("stopped-count");
    let path = scratch.0.join("session.jsonl");
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    conversation.install_recorder(Recorder::new(Box::new(writer)));
    let (tx, result) = mpsc::channel();
    drop(tx);
    conversation.operation = Some(Operation {
        worker: thread::spawn(|| {}),
        line: "/context".into(),
        status: String::new(),
        interrupt: Interrupt::default(),
        result,
    });
    conversation.poll_operation(&mut Vec::new());
    drop(conversation);
    let (_, saved) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    assert_eq!(
        saved,
        [Record::Command {
            line: "/context".into(),
            result: vec!["Operation stopped.".into()]
        }]
    );
}

#[test]
fn antigravity_listing_updates_bare_model_resolution() {
    use crate::adapters::output::{antigravity::Antigravity, credentials::Memory};
    let store = Memory::default().with("antigravity", Credential::api_key("synthetic"));
    let mut chat = Chat::new(vec![Arc::new(Antigravity::new())], Box::new(store));
    chat.login("antigravity").unwrap();
    assert!(chat.resolve("listed").is_err());
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    conversation.script_catalogs(|_, _| Some(vec!["antigravity::listed".into()]));
    conversation.open_model_picker();
    conversation.pick_model(super::model_picker::Decision::Reload, &mut vec![]);
    let until = Instant::now() + Duration::from_secs(5);
    while !conversation.poll_catalogs() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    assert_eq!(
        conversation.chat.resolve("listed").unwrap().provider,
        "antigravity"
    );
    assert!(conversation.chat.resolve("unlisted").is_err());
}

/// Keep the draft for withdrawal and the journal's original spelling separate from the
/// request. The same expansion survives a transfer confirmation.
struct Submission {
    draft: Draft,
    request: Message,
    recorded: Message,
}

/// What stands in the composer's place.
enum Panel {
    Background(super::background_panel::Panel),
    BackgroundExit(super::background_exit::Dialog),
    Status {
        panel: Box<status::Panel>,
        plans: Vec<PlanUsage>,
        picker: Option<CreditPicker>,
        first_frame: Option<u64>,
        notify_on_close: bool,
    },
    Rewind(Picker),
    Memory(super::memory::Browser),
    Help(super::help::Panel),
    Plugins(plugin_panel::Panel),
    Skills(super::skill_panel::Panel),
    ModelPicker(super::model_picker::Picker),
    Effort(effort_panel::Panel),
    Hooks(hooks_panel::Panel),
    Mcp(mcp_panel::Panel),
    Transfer {
        drawn: PromptFrame,
        submission: Box<Submission>,
        invocation: Option<Invocation>,
        destination: String,
        confirm: bool,
        waiting: Option<(usize, bool)>,
    },
    Accounts(Box<account_panel::Panel>),
    Account {
        drawn: PromptFrame,
        choice: Option<account_panel::Choice>,
        just_saved: bool,
        line: String,
        provider: String,
        label: String,
        key: Credential,
        confirm: bool,
    },
    /// The permission prompt of a call that needs approval.
    Permission(Box<Prompt>),
    Collect(Dialog),
    Plan(PlanDialog),
    Switch(Switch),
    /// The one Provider panel: the Provider list and its sign-in screens.
    Connect(connect::Panel),
    /// Masked key entry for the typed `/login PROVIDER LABEL` form.
    Key {
        label: String,
        line: String,
        provider: String,
        name: String,
        secret: String,
    },
    /// The /permissions panel, opened by the command `line`.
    Permissions {
        panel: Box<Permissions>,
        line: String,
    },
    /// The /add-dir dialogs, opened by the command `line`.
    AddDir {
        dialog: AddDir,
        line: String,
    },
}

enum SwitchReason {
    Cache,
    Transfer { name: String, messages: usize },
}

struct Switch {
    drawn: PromptFrame,
    reason: SwitchReason,
    cancel: Option<(Key, Instant)>,
    target: ModelRef,
    line: String,
    selector: String,
    focus: usize,
}

impl Conversation {
    pub fn operation_pending(&self) -> bool {
        self.operation.is_some()
    }

    pub fn command_at(&mut self, position: usize) {
        if let Some(running) = &mut self.running {
            running.before_command.get_or_insert(position);
        }
    }

    pub fn recalled_prompts(&mut self) {
        if let Some(running) = &mut self.running {
            if let Some(limit) = &mut running.before_command {
                *limit = 0;
            }
        }
    }

    pub fn usage_open(&self) -> bool {
        matches!(&self.panel, Some(Panel::Status { panel, .. }) if panel.tab == Tab::Usage)
    }

    fn context_notice(&self, line: String, notice: String, transcript: &mut Vec<Entry>) {
        let result = vec![notice];
        self.command(&line, &result);
        transcript.push(Entry::Submitted { line, result });
    }

    pub fn context(&mut self, line: String, all: bool, skills: usize, transcript: &mut Vec<Entry>) {
        let inspection = match self.chat.inspection() {
            Ok(inspection) => inspection,
            Err(denied) => {
                self.context_notice(line, selection::denied(&denied), transcript);
                return;
            }
        };
        let files = self
            .memory
            .files
            .iter()
            .map(|file| file.text.clone())
            .collect::<Vec<_>>();
        self.start_operation(line, "Counting tokens…".into(), move |stop| {
            inspection
                .count(files, &stop)
                .map(|counts| OperationResult::Context {
                    counts,
                    all,
                    skills,
                })
                .map_err(|error| failure::reason(&error).into_owned())
        });
    }

    pub fn show_rewind(&mut self) {
        let mut all = self
            .journal
            .as_ref()
            .map(|j| j.lock().unwrap_or_else(|e| e.into_inner()).changes())
            .unwrap_or_default();
        let changes = self
            .points
            .iter()
            .map(|point| {
                all.get_mut(point.index)
                    .map(std::mem::take)
                    .unwrap_or_default()
            })
            .collect();
        self.panel = Some(Panel::Rewind(Picker::new(self.previous.clone(), changes)));
    }

    /// Local command checkpoints remain outside Conversation History (ADR 0013,
    /// ADR 0027, rewind-edges-120x40.json).
    pub fn command_point(&mut self, line: String, transcript: usize) {
        self.points.push(Point {
            line,
            sent: Instant::now(),
            history: Some(0),
            transcript,
            index: self.prompts,
        });
        self.prompts += 1;
    }

    pub fn show_memory(&mut self) {
        self.panel = Some(Panel::Memory(Default::default()));
    }

    /// Only Enter on a complete command initiates the summary. The helper sees
    /// the active route and tools, but its response cannot execute a tool.
    pub fn compact(&mut self, line: String, args: &str, transcript: &mut Vec<Entry>) {
        let outgoing = match self.chat.compaction(args) {
            Ok(Some(request)) => request,
            Ok(None) => {
                self.context_notice(line, "Error: No messages to compact".into(), transcript);
                return;
            }
            Err(denied) => {
                let reason = if denied == Denied::AwaitingPrompt {
                    "Submit a prompt before compacting this Session.".into()
                } else {
                    selection::denied(&denied)
                };
                self.context_notice(line, reason, transcript);
                return;
            }
        };
        let path = self.journal.as_ref().and_then(|journal| {
            journal
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .transcript_path()
        });
        self.start_operation(line, "Compacting conversation…".into(), move |stop| {
            let reply = outgoing
                .run(&mut |_| {}, &stop)
                .map_err(|error| failure::reason(&error).into_owned())?;
            crate::domain::context::summary_message(
                &reply.text,
                path.as_deref(),
                &outgoing.request.messages,
            )
            .map(OperationResult::Compacted)
            .ok_or_else(|| "No usable summary returned. The conversation is unchanged.".into())
        });
    }

    fn start_operation(
        &mut self,
        line: String,
        status: String,
        work: impl FnOnce(Interrupt) -> Result<OperationResult, String> + Send + 'static,
    ) {
        let (tx, result) = mpsc::channel();
        let interrupt = Interrupt::default();
        let cancel = interrupt.clone();
        let worker = thread::spawn(move || {
            let _ = tx.send(work(cancel));
        });
        self.operation = Some(Operation {
            worker,
            line,
            status,
            interrupt,
            result,
        });
    }

    fn operation_failure(&self, line: &str, reason: &str) -> String {
        let message = reason.to_owned();
        if matches!(
            line.split_whitespace().next(),
            Some("/compact" | "/context")
        ) {
            self.command(line, std::slice::from_ref(&message));
        }
        message
    }

    #[cfg(test)]
    pub(super) fn queue_completed_operation(&mut self) {
        let operation = self.operation.as_mut().unwrap();
        let reply = operation
            .result
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        let (tx, rx) = mpsc::channel();
        assert!(tx.send(reply).is_ok());
        operation.result = rx;
    }

    fn poll_operation(&mut self, transcript: &mut Vec<Entry>) {
        let Some(op) = self.operation.as_ref() else {
            return;
        };
        let response = match op.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Operation stopped.".into()),
            Ok(response) => response,
        };
        let result = match response {
            Ok(OperationResult::Summarized(boundary)) => {
                self.operation = None;
                if let Err(reason) = self.finish_summary(boundary, transcript) {
                    if let Some(Panel::Rewind(picker)) = &mut self.panel {
                        picker.summary_failure(reason);
                    }
                }
                return;
            }
            Err(error) => {
                if let Some(Panel::Rewind(picker)) = &mut self.panel {
                    if picker.pending {
                        self.operation = None;
                        picker.summary_failure(error);
                        return;
                    }
                }
                if let Some(Panel::Connect(panel)) = &mut self.panel {
                    panel.browser_failed();
                    self.operation = None;
                    return;
                }
                self.operation_failure(&op.line, &error)
            }
            Ok(OperationResult::Context {
                counts,
                all,
                skills,
            }) => {
                let result = self.memory.usage(counts, all, self.chat.active(), skills);
                self.record(|recorder| recorder.command(&op.line, &result));
                result.join("\n")
            }
            Ok(OperationResult::Compacted(summary)) => {
                let mut journal = self
                    .journal
                    .as_ref()
                    .map(|j| j.lock().unwrap_or_else(|p| p.into_inner()));
                if let Some(recorder) = &mut journal {
                    recorder.protect(self.credential_mask());
                    if let Err(why) = recorder.message(&Message::Summary(summary.clone())) {
                        let line = self.operation.take().unwrap().line;
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![format!("Could not save the summary: {why}")],
                        });
                        return;
                    }
                }
                let mut result = vec!["Compacted (ctrl+o to see full summary)".to_owned()];
                let names = self.chat.compact(summary.clone());
                if !names.is_empty() {
                    result.push(format!("Skills restored ({})", names.join(", ")));
                }
                if let Some(recorder) = &mut journal {
                    if let Err(why) = recorder.command(&op.line, &result) {
                        transcript
                            .push(Entry::Notice(format!("Could not save the command: {why}")));
                    }
                }
                drop(journal);
                self.compact_reads();
                if self.journal.is_some() {
                    self.command_point(op.line.clone(), transcript.len());
                }
                for point in &mut self.points {
                    point.history = None;
                }
                self.omitted.clear();
                transcript.push(Entry::Summary(summary));
                result.join("\n")
            }
            Ok(OperationResult::Login(provider, label, key)) => {
                let line = self.operation.take().unwrap().line;
                if matches!(self.panel, Some(Panel::Connect(_))) {
                    self.panel = None;
                }
                self.complete_sign_in(&provider, &label, key, line, transcript);
                return;
            }
        };
        let line = self.operation.take().unwrap().line;
        transcript.push(Entry::Submitted {
            line,
            result: result.lines().map(str::to_owned).collect(),
        });
    }

    pub(super) fn open_accounts(&mut self, provider: &str) {
        let line = match &self.panel {
            Some(Panel::Connect(panel)) => panel.line.clone(),
            _ => "/login".into(),
        };
        let mut panel =
            account_panel::Panel::new(&self.chat, provider, &self.sign_in_store(), line);
        if matches!(&self.panel, Some(Panel::Connect(p)) if p.adding) {
            panel.focus_add();
        }
        self.panel = Some(Panel::Accounts(Box::new(panel)));
    }

    fn account_key(&mut self, key: Key, transcript: &mut Vec<Entry>) {
        use account_panel::Action;
        let mut store = self.sign_in_store();
        let Some(Panel::Accounts(panel)) = &mut self.panel else {
            return;
        };
        let action = panel.key(key, &mut self.chat, &mut store);
        let provider = panel.provider.clone();
        match action {
            Action::Stay => {}
            Action::Back | Action::Add => {
                let line = panel.line.clone();
                let mut connect = connect::Panel::open(self.connect_providers(), line);
                connect.return_from_accounts(&provider, matches!(action, Action::Add));
                self.panel = Some(Panel::Connect(connect));
            }
            Action::Removed { id, route_removed } => {
                if provider == "openai" {
                    self.effort.forget_codex(&id);
                }
                if route_removed {
                    self.switch_catalog(&provider, None);
                    self.settle();
                }
            }
            Action::Use(label, credential, choice) => {
                let line = panel.line.clone();
                self.panel = None;
                if let Some(result) =
                    self.choose_saved(&line, &provider, &label, credential, Some(choice))
                {
                    transcript.push(Entry::Submitted {
                        line,
                        result: vec![result],
                    });
                }
            }
        }
    }

    fn activate_account(
        &mut self,
        p: &str,
        label: &str,
        key: Credential,
        choice: Option<account_panel::Choice>,
    ) -> String {
        let scope = choice.map(|choice| choice.scope);
        let environment = scope == Some(account_panel::Scope::Environment);
        if choice.is_some()
            && !environment
            && !self.sign_in_store().named(p, label).is_ok_and(|current| {
                current.account_id == key.account_id && current.revision == key.revision
            })
        {
            return "Saved accounts changed. Choose an account again.".into();
        }
        let id = key.account_id.clone();
        let account = codex_account(&key).map(str::to_owned);
        let login = if environment {
            self.chat.select_environment(p)
        } else {
            self.chat.select_account(p, label, key)
        };
        match login {
            Ok(_) => {
                self.switch_catalog(p, account.as_deref());
                if choice.is_none() || self.chat.active().is_some_and(|model| model.provider == p) {
                    self.effort.clear();
                }
                self.settle();
                if environment {
                    return format!("Using the {p} environment key for this Session.");
                }
                if scope == Some(account_panel::Scope::Default) {
                    let mut store = self.sign_in_store();
                    if store.named(p, label).is_ok_and(|key| key.account_id == id)
                        && store.change(p, Change::Use(label)).is_ok()
                    {
                        return format!("Using {p} account {label}. Saved as the default.");
                    }
                    return format!(
                        "Using {p} account {label} for this Session. Could not save the default."
                    );
                }
                format!("Using {p} account {label} for this Session.")
            }
            Err(_) if environment => format!("Could not use the {p} environment key."),
            Err(_) if choice.is_some() => format!("Could not use {p} account {label}."),
            Err(e) => login_failed(e),
        }
    }

    #[cfg(all(test, windows))]
    pub(super) fn selected_account(&self, provider: &str) -> Option<&str> {
        self.chat.selected_account(provider)
    }

    #[cfg(test)]
    pub(super) fn use_saved_account(&mut self, key: Credential) {
        let result = self.choose_saved("/connect", "anthropic", "work", key, None);
        assert_eq!(
            result.as_deref(),
            Some("Using anthropic account work for this Session.")
        );
    }

    #[cfg(test)]
    pub(super) fn ask_about_saved_account(&mut self) {
        assert!(self
            .choose_saved(
                "/connect",
                "openai",
                "work",
                Credential::api_key("synthetic"),
                None,
            )
            .is_none());
    }

    fn choose_saved(
        &mut self,
        line: &str,
        provider: &str,
        label: &str,
        key: Credential,
        choice: Option<account_panel::Choice>,
    ) -> Option<String> {
        let same = choice.is_some_and(|c| c.scope != account_panel::Scope::Environment)
            && !self.chat.is_combo()
            && self.chat.active().is_some_and(|m| m.provider == provider)
            && self
                .chat
                .credential(provider)
                .is_ok_and(|current| current.is_some_and(|(old, _)| old == key));
        if self.chat.history().is_empty() || same {
            return Some(self.activate_account(provider, label, key, choice));
        }
        self.panel = Some(Panel::Account {
            drawn: PromptFrame::Pending,
            choice,
            just_saved: false,
            line: line.into(),
            provider: provider.into(),
            label: label.into(),
            key,
            confirm: false,
        });
        None
    }

    pub fn new(chat: Chat, pin: Option<Pin>, save: Save) -> Conversation {
        Conversation {
            chat,
            memory: Default::default(),
            effort: Effort::default(),
            picker: Default::default(),
            operation: None,
            #[cfg(test)]
            sign_in_file: None,
            #[cfg(test)]
            sign_in_browser: None,
            redemption: None,
            warned_billing: Vec::new(),
            usage: SessionUsage::new(),
            queue_paused: false,
            running: None,
            interrupted: Vec::new(),
            panel: None,
            points: Vec::new(),
            omitted: Vec::new(),
            prompts: 0,
            restored_prompt: None,
            blocked_draft: None,
            summary_notice: None,
            previous: None,
            resume: None,
            approved_command: None,
            debug_log: None,
            origin: None,
            launch_error: None,
            pin,
            save,
            detailed: false,
            placeholder: None,
            actions: None,
            hooks: None,
            mcp: McpTools::new(),
            started_servers: Vec::new(),
            mcp_state: None,
            mcp_startup: None,
            agents: background::Agents::default(),
            footer_shells: Vec::new(),
            shell_focus: false,
            places: None,
            journal: None,
            session_name: None,
            session_title: None,
            attach: None,
            judgement: Default::default(),
            policy: None,
        }
    }

    /// The permission mode the footer shows.
    pub fn mode(&self) -> Mode {
        tools::judged(&self.judgement).shell_mode()
    }

    pub(super) fn refresh_skills(&self, catalog: super::Catalog) -> super::Catalog {
        tools::judged(&self.judgement).set_skills(catalog).clone()
    }

    /// Shift+Tab in the composer: the default mode, acceptEdits and plan mode in turn, with no
    /// auto step and nothing drawn for it (fixtures/authorization/mode-cycle-no-auto-120x40.json,
    /// ADR 0041's owner edit); dontAsk goes to the default mode and is not offered again
    /// (fixtures/settings/permission-default-mode-and-bypass-120x40.json). Even
    /// during a Turn the next call sees the change (turn-keys-120x40.json).
    pub fn cycle_mode(&mut self) {
        let mut judged = tools::judged(&self.judgement);
        let mode = match judged.shell_mode() {
            Mode::Default => Mode::AcceptEdits,
            Mode::AcceptEdits => Mode::Plan,
            Mode::Plan if judged.policy.bypass_available => Mode::BypassPermissions,
            Mode::Plan | Mode::DontAsk | Mode::BypassPermissions => Mode::Default,
        };
        judged.cycle_by_key(mode);
        drop(judged);
        // The prompt is written asynchronously. A key just after Enter must
        // follow it in the journal even if the worker has not started yet.
        if let Some(running) = &mut self.running {
            let _ = running.recorded();
        }
        self.record_mode(mode, ModeOrigin::Key);
    }

    fn record_mode(&self, mode: Mode, origin: ModeOrigin) {
        self.record(|journal| {
            if journal.kept() {
                journal.append(Record::PermissionMode { mode, origin })?;
            }
            Ok(())
        });
    }

    pub fn with_effort(mut self, effort: Effort) -> Self {
        self.effort = effort;
        self
    }

    /// Attaches what a submitted prompt's mentions name, as `attach` reads it.
    pub fn with_attach(mut self, attach: Attach) -> Conversation {
        self.attach = Some(attach);
        self
    }

    pub(super) fn recipient(&self, persist: bool) -> Option<String> {
        let active = self.chat.active()?;
        super::sessions::recipient(
            &self.chat,
            &active.provider,
            |name| std::env::var(name).ok(),
            persist,
        )
    }

    pub(super) fn set_session_id(&mut self, id: &str) {
        self.debug_log = None;
        self.chat.set_session_id(id);
        if let Some(hooks) = &mut self.hooks {
            hooks.set_session(id);
        }
    }

    pub(super) fn credential_mask(&self) -> &crate::application::chat::CredentialMask {
        self.chat.credential_mask()
    }

    pub(super) fn preview_model(&self, saved: &Reopened) -> Option<String> {
        super::resume::preview_model(&self.chat, None, saved)
    }

    /// A launch can select a different account, endpoint or Provider than the journal.
    pub(super) fn transfer_target(&self, reopened: &Reopened) -> Option<&str> {
        if reopened.history.is_empty() {
            return None;
        }
        // Ask about the Combo as it will start, before discarding the current
        // responder. The concrete account still needs consent on dispatch.
        if let Some(provider) = self.chat.initial_combo_provider() {
            return Some(provider);
        }
        let active = self.chat.active()?;
        let changed_provider = reopened
            .route
            .as_deref()
            .and_then(|route| route.split_once("::"))
            .is_some_and(|(provider, _)| provider != active.provider);
        // Mixed or legacy history has no common binding. A matching Provider name
        // alone is insufficient to identify an account and endpoint.
        let changed_account = !crate::adapters::output::journal::matches_recipient(
            reopened,
            self.recipient(false).as_deref(),
            true,
        );
        (changed_provider || changed_account).then_some(active.provider.as_str())
    }

    /// Like print mode a launch only runs startup for a new Session. An interactive
    /// /resume has its own source after the selection is approved.
    pub(super) fn open_launch(&mut self, recorder: Recorder, reopened: &Reopened) -> Vec<Entry> {
        let mut rows = self.open_journal(recorder, reopened);
        if reopened.id.is_none() {
            self.session_start(Hook::SessionStart, &mut rows);
        }
        rows
    }

    /// Records Turns in `recorder`, the Session's journal. A reopened Session's history, which
    /// `reopened` read back, is restored for the next prompt, after the launch selected its Model,
    /// and its transcript is returned, drawn as it was shown live with the places
    /// [`Conversation::with_actions`] gave.
    pub fn open_journal(&mut self, recorder: Recorder, reopened: &Reopened) -> Vec<Entry> {
        self.session_name = reopened
            .records
            .iter()
            .rev()
            .find_map(journal::renamed)
            .map(str::to_owned);
        self.session_title = journal::title(&reopened.records).map(str::to_owned);
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            // A switch still holds the old writer here. /clear installs directly
            // because it can leave a background command running.
            if self.journal.is_some() {
                actions.leave_session();
            }
            actions.reopen_tools(reopened);
        }
        if !reopened.history.is_empty() {
            if self.transfer_target(reopened).is_some() {
                self.chat.protect_transfer();
            }
            self.chat.restore_journal(reopened);
        }
        let mut points = Vec::new();
        let rows = transcript(
            &reopened.records,
            self.places.as_ref(),
            self.mode(),
            &self.mcp,
            &recorder,
            &mut points,
        );
        resolve_points(&mut points, reopened, &recorder);
        let prompts = recorder.checkpoints().len();
        self.install_recorder(recorder);
        self.prompts = prompts;
        self.points = points;
        rows
    }

    pub(super) fn session_start(&self, hook: Hook<'_>, rows: &mut Vec<Entry>) {
        if let Some(hooks) = self.turn_hooks() {
            hooks.session_start(hook, &mut |text| rows.push(Entry::Notice(text)));
        }
    }

    fn install_recorder(&mut self, mut recorder: Recorder) {
        recorder.protect(self.credential_mask());
        recorder.bind_recipient(self.recipient(false).as_deref());
        // A fork reads its parent's records but writes its own journal.
        let session = recorder
            .transcript_path()
            .map(|path| crate::adapters::output::journal::session_of(&path));
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
            let results = recorder.tool_results();
            if let (Some(id), Some(folder)) = (session, &results) {
                actions.set_session(&id, folder.clone());
            }
            actions.keep_tool_results_in(results);
        }
        self.journal = Some(Arc::new(Mutex::new(recorder)));
        // A journal counts its prompts from when it is installed.
        self.points.clear();
        self.omitted.clear();
        self.prompts = 0;
    }

    /// Switches to a fresh journal after /clear has been recorded there.
    pub fn clear(&mut self, recorder: Recorder) {
        self.reset_session();
        self.install_recorder(recorder);
    }

    /// A picker selection starts with the same grants as a launch of that Session.
    pub fn resume_session(
        &mut self,
        policy: permission::Policy,
        places: Places,
        service: tools::web_search::Service,
    ) {
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
            let mode = policy.mode;
            actions.restore_permissions(policy, places, service);
            actions.set_shell_mode(mode);
        }
        self.reset_session();
        self.chat.reset_combo();
        self.chat.refresh_tool_reminders();
    }

    pub fn reset_session(&mut self) {
        self.session_name = None;
        self.session_title = None;
        self.agents.finished.clear();
        self.agents.managed = false;
        if let Some((_, records)) = &mut self.mcp_startup {
            records.clear();
        }
        self.usage = SessionUsage::new();
        self.previous = None;
        self.chat.restore(Vec::new());
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
            actions.clear_session();
            // The folders granted or added since the last environment message stay working
            // directories, and the history that announced them is gone: the new Session's
            // message names them.
            let places = actions.places();
            if let Some(root) = places.root() {
                self.chat
                    .set_environment(&crate::adapters::output::instructions::environment(
                        root,
                        &actions.advertised(),
                    ));
            }
            self.places = Some(places);
        }
        self.placeholder = None;
    }

    pub(super) fn rename(&mut self, line: &str, name: String) -> Vec<String> {
        if name.is_empty() {
            let reason = if self.chat.history().is_empty() {
                "Couldn't generate a name: no conversation yet. Usage: /rename <name>"
            } else {
                "Usage: /rename <name>"
            };
            return vec![reason.into()];
        }
        let result = vec![format!("Session renamed to: {name}")];
        if let Err(error) = self.try_record(|journal| {
            journal.append(Record::Title(name.clone()))?;
            journal.command(line, &result)
        }) {
            return vec![format!("Couldn't rename session: {error}")];
        }
        self.session_name = Some(name.clone());
        self.session_title = Some(name);
        result
    }

    pub fn command(&self, line: &str, result: &[String]) {
        self.record(|journal| journal.command(line, result));
    }

    /// Whether the Session's journal keeps a record of it, which a later launch can resume.
    pub fn session_kept(&self) -> bool {
        self.journal
            .as_ref()
            .is_some_and(|journal| journal.try_lock().is_ok_and(|journal| journal.kept()))
    }

    /// Writes to the journal what `record` writes once the Turn's thread has ended; a failure
    /// leaves the journal as the thread left it, which a reopened Session reads as such.
    fn record(&self, record: impl FnOnce(&mut Recorder) -> Result<(), String>) {
        let _ = self.try_record(record);
    }

    fn try_record(
        &self,
        record: impl FnOnce(&mut Recorder) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(journal) = &self.journal {
            let mut journal = journal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            journal.protect(self.credential_mask());
            if !journal.kept() {
                journal.bind_recipient(self.recipient(true).as_deref());
            }
            record(&mut journal)?;
        }
        Ok(())
    }

    /// Runs Turns with `actions`, whose tools each prompt's request offers, and saves a
    /// prompt's lasting rule with `save_rule`.
    pub fn with_actions(mut self, actions: SharedActions, save_rule: SaveRule) -> Conversation {
        if let Ok(mut shared) = actions.lock() {
            self.chat.offer(&shared);
            shared.set_task_tools(self.chat.model_id(), |key| std::env::var(key).ok());
            shared.set_plan_profile(crate::adapters::output::profile::data_dir());
            self.places = Some(shared.places());
            let launch = shared.mode();
            shared.set_shell_mode(launch);
            self.judgement = shared.judgement();
        }
        self.actions = Some((actions, save_rule));
        self
    }

    /// The tool hooks of the Turn about to start, with the Session's transcript and the effort
    /// level in force for its Model.
    fn turn_hooks(&self) -> Option<tool_hooks::Turn> {
        let hooks = self.hooks.as_ref()?;
        let transcript = self.journal.as_ref().and_then(transcript_path);
        let effort = self
            .chat
            .active()
            .and_then(|model| self.effort.level(&model.provider, &model.id).ok().flatten());
        Some(hooks.turn(transcript, effort))
    }

    /// Shows and changes the Actions' policy and working directories in the /permissions panel
    /// and /add-dir, saving the changes in `files`, which also tell what a typed folder is. It
    /// takes the Actions [`Conversation::with_actions`] gave.
    pub fn with_files(mut self, files: Box<dyn Files>) -> Conversation {
        if self.actions.is_some() {
            self.policy = Some(Editor::new(self.judgement.clone(), files));
        }
        self
    }

    /// The places the Actions judge calls against now.
    #[cfg(test)]
    pub fn places(&self) -> Option<Places> {
        let working = self.policy.as_ref()?.working();
        Some(Places {
            working,
            home: self.places.as_ref()?.home.clone(),
        })
    }

    /// Adds the notice under the header that the Session's Model came from `file`.
    pub fn with_origin(mut self, file: &str) -> Conversation {
        self.origin = self.chat.model_id().map(|id| {
            let text = format!("Using {id} (from {file}) · /model");
            (id.to_owned(), text)
        });
        self
    }

    /// Keeps `error`, why the launch's configured Model named no Model, for the prompts submitted
    /// before a Model is selected.
    pub fn with_launch_error(mut self, error: Option<String>) -> Conversation {
        self.launch_error = error;
        self
    }

    /// After a selection or an access change: the origin notice stays only while its Model is the
    /// Session's, and the launch error only while there is no Model.
    fn settle(&mut self) {
        self.effort.switch(self.chat.active());
        let model = self.chat.model_id();
        if self
            .origin
            .as_ref()
            .is_some_and(|(id, _)| Some(id.as_str()) != model)
        {
            self.origin = None;
        }
        if model.is_some() {
            self.launch_error = None;
        }
    }

    /// Whether a Turn is running.
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.operation.is_some()
    }

    /// A finished task stays in Actions until its notification starts a Turn, also when its
    /// notification waits in their queue.
    pub fn can_resume(&self) -> bool {
        !self.busy()
            && !self.modal()
            && self.interrupted.iter().all(thread::JoinHandle::is_finished)
            && self.notification_pending() == Some(false)
    }

    fn track_interrupted(&mut self, worker: thread::JoinHandle<()>) {
        self.interrupted.retain(|worker| !worker.is_finished());
        self.interrupted.push(worker);
    }

    pub fn turn_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the consent panel or the detailed transcript stands in the composer's place, so
    /// that nothing reaches the hidden draft.
    pub fn modal(&self) -> bool {
        self.panel.is_some() || self.detailed
    }

    pub fn plan_dialog(&mut self) -> Option<&mut PlanDialog> {
        match &mut self.panel {
            Some(Panel::Plan(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub(super) fn background_exit_open(&self) -> bool {
        matches!(self.panel, Some(Panel::BackgroundExit(_)))
    }

    pub(super) fn switch_interrupt(&mut self, at: Instant) -> bool {
        if let Some(Panel::Switch(switch)) = &mut self.panel {
            switch.cancel = Some((Key::CtrlC, at + super::EXIT_WINDOW));
            return true;
        }
        false
    }

    pub(super) fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    /// A key can precede the latest frame even if the console delivers it afterwards.
    pub fn route_input(&mut self, input: &super::Input, before_prompt: Option<u64>) -> bool {
        if let Some(Panel::Status {
            panel, first_frame, ..
        }) = &self.panel
        {
            if panel.tab == Tab::Usage {
                return first_frame
                    .is_some_and(|first| before_prompt.is_none_or(|read| read >= first));
            }
        }
        let early = before_prompt.is_some() || self.undrawn_prompt();
        if let Some(Panel::Plan(dialog)) = &self.panel {
            let after_first = dialog
                .first_frame
                .is_some_and(|first| before_prompt.is_none_or(|read| read >= first));
            if dialog.edits_feedback(input) {
                return after_first;
            }
            if after_first {
                return !early && (dialog.visible.get() || *input == super::Input::Key(Key::CtrlG));
            }
        }
        if early {
            self.defer_prompt();
        }
        true
    }

    pub fn rewind_open(&self) -> bool {
        matches!(self.panel, Some(Panel::Rewind(_)))
    }

    pub fn undrawn_prompt(&self) -> bool {
        match &self.panel {
            Some(Panel::Rewind(picker)) => !picker.drawn,
            Some(Panel::Permission(prompt)) => !prompt.drawn,
            Some(Panel::Collect(dialog)) => !dialog.drawn,
            Some(Panel::Status { first_frame, .. }) => first_frame.is_none(),
            Some(Panel::Plan(dialog)) => !dialog.drawn,
            _ => matches!(
                self.history_frame(),
                Some(PromptFrame::Pending | PromptFrame::Clipped)
            ),
        }
    }

    /// A transfer decision suspends the submission or selection. Unlike a
    /// running Turn's question, it has no composer to defer input to.
    pub fn history_frame(&self) -> Option<PromptFrame> {
        match &self.panel {
            Some(Panel::Transfer { drawn, .. } | Panel::Account { drawn, .. }) => Some(*drawn),
            Some(Panel::Switch(switch)) => Some(switch.drawn),
            _ => None,
        }
    }

    /// Keys read before a question dialog's new page has been drawn and published are dropped
    /// instead of deferred to the composer. Ryuzi's own rule until the comparator is measured
    /// for cross-page keys.
    pub fn dropping_page_input(&self, before_prompt: bool) -> bool {
        matches!(
            &self.panel,
            Some(Panel::Collect(dialog)) if dialog.page_changed && (!dialog.drawn || before_prompt)
        )
    }

    /// Input already read belongs to the composer. Put the question back in
    /// the waiting slot in case that input opens a panel or withdraws the Turn.
    pub(super) fn defer_prompt(&mut self) {
        if matches!(
            self.panel,
            Some(Panel::Permission(_) | Panel::Collect(_) | Panel::Plan(_))
        ) {
            if self.agents.asking.is_some() || self.running.is_none() {
                self.agents.deferred = self.panel.take();
            } else if let (Some(running), Some(prompt)) = (&mut self.running, self.panel.take()) {
                running.waiting = Some(prompt);
            }
        }
    }

    /// A /tui command read before the old frame may have deferred its question.
    pub fn renderer_changed(&mut self) {
        Self::set_drawn(self.panel.as_mut(), PromptFrame::Pending);
        Self::set_drawn(
            self.running.as_mut().and_then(|r| r.waiting.as_mut()),
            PromptFrame::Pending,
        );
    }

    fn set_drawn(panel: Option<&mut Panel>, value: PromptFrame) {
        match panel {
            Some(Panel::Permission(prompt)) => prompt.drawn = value == PromptFrame::Visible,
            Some(Panel::Collect(dialog)) => dialog.drawn = value == PromptFrame::Visible,
            Some(Panel::Transfer { drawn, .. } | Panel::Account { drawn, .. }) => *drawn = value,
            Some(Panel::Switch(switch)) => switch.drawn = value,
            Some(Panel::Plan(dialog)) => dialog.invalidate(),
            Some(Panel::Status { first_frame, .. }) => *first_frame = None,
            _ => {}
        }
    }

    pub fn show_waiting_prompt(&mut self) {
        if self.panel.is_some() {
            // Earlier input can open a panel over an already drawn question.
            // Once it closes, the question needs a new frame to take keys.
            Self::set_drawn(
                self.running.as_mut().and_then(|r| r.waiting.as_mut()),
                PromptFrame::Pending,
            );
        } else {
            self.panel = self
                .agents
                .deferred
                .take()
                .or_else(|| self.running.as_mut().and_then(|r| r.waiting.take()))
                .and_then(|panel| match panel {
                    Panel::Permission(prompt)
                        if prompt.question.mode_revision
                            != tools::judged(&self.judgement).mode_revision =>
                    {
                        self.agents.asking = None;
                        let _ = prompt.reply.send(Answer::Recheck);
                        None
                    }
                    Panel::Plan(dialog)
                        if dialog.mode_revision()
                            != tools::judged(&self.judgement).mode_revision =>
                    {
                        dialog.recheck();
                        None
                    }
                    panel => Some(panel),
                });
        }
    }

    #[cfg(test)]
    pub fn drawn(&mut self) {
        self.drawn_at(1);
    }

    /// Record the publication that transferred input to this prompt.
    pub fn drawn_at(&mut self, frame: u64) {
        match &mut self.panel {
            Some(Panel::Rewind(picker)) => picker.drawn = true,
            Some(Panel::Permission(prompt)) => prompt.drawn = true,
            Some(Panel::Collect(dialog)) => dialog.drawn = true,
            Some(Panel::Plan(dialog)) => {
                dialog.first_frame.get_or_insert(frame);
                dialog.drawn = true;
            }
            Some(Panel::Status { first_frame, .. }) => {
                first_frame.get_or_insert(frame);
            }
            _ => {}
        }
    }

    pub fn prompt_frame(&mut self, frame: PromptFrame) {
        Self::set_drawn(self.panel.as_mut(), frame);
    }

    /// The first frame offering Ctrl+B for this call has reached the terminal.
    pub fn move_drawn(&mut self) -> bool {
        self.running
            .as_mut()
            .and_then(|r| r.call.as_mut())
            .is_some_and(|call| {
                call.tool == "Bash"
                    && call.phase == Phase::Running
                    && !std::mem::replace(&mut call.move_drawn, true)
            })
    }

    /// Publish the ordered decision once, including a trailing Escape held by the parser.
    pub fn finish_move(&mut self, after: bash::AfterMove) -> bool {
        let Some(running) = &mut self.running else {
            return false;
        };
        let Some(call) = &mut running.call else {
            return false;
        };
        if !std::mem::take(&mut call.move_pending) {
            return false;
        }
        if after == bash::AfterMove::Interrupt {
            return running.cancel.try_background(&call.id, after);
        }
        running.cancel.background(&call.id, after);
        true
    }

    /// Whether the conversation takes a key before the composer: every key while a panel is open
    /// or the detailed transcript is shown, and Ctrl+O, which toggles that transcript.
    pub fn key(
        &mut self,
        key: Key,
        size: (usize, usize),
        transcript: &mut Vec<Entry>,
        queue: &mut super::Queue,
        composer: &mut super::Composer,
    ) -> bool {
        // The worker can still be publishing a permission request. Stop it
        // the same way as an escape just before its notification arrived.
        if key == Key::Esc && matches!(&self.panel, Some(Panel::Permission(p)) if !p.drawn) {
            self.defer_prompt();
        }
        if key == Key::CtrlB && self.panel.is_some() {
            return true;
        }
        match &mut self.panel {
            Some(Panel::Background(_)) => self.background_key(key, transcript),
            Some(Panel::BackgroundExit(dialog)) => {
                if dialog.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Status {
                panel,
                first_frame,
                notify_on_close,
                plans,
                picker,
            }) => {
                let was_usage = panel.tab == Tab::Usage;
                if was_usage && first_frame.is_none() && key != Key::Esc {
                    return true;
                }
                if picker.is_some() && plans.iter().any(|plan| plan.redeeming) {
                    // Esc cannot cancel a request already sent. Keep receiving its result
                    // in the main usage view while the panel remains open.
                    if key == Key::Esc {
                        *picker = None;
                    }
                } else if let Some(step) = picker {
                    if key == Key::Esc && !step.confirm {
                        *picker = None;
                    } else if let Some((account, credit)) = step.key(key) {
                        let plan = &mut plans[account];
                        plan.result = None;
                        // The worker outlives a dismissed panel. Guard a reopened panel too.
                        self.redemption =
                            plan.send(Some(plan.account.choices[credit].choice.clone()));
                    } else if key == Key::Enter {
                        // Publish the irreversible-action prompt before accepting confirmation.
                        *first_frame = None;
                    }
                } else if was_usage
                    && key == Key::Char('r')
                    && !plans.iter().any(|p| p.redeeming)
                    && self.redemption.is_none()
                {
                    *picker = CreditPicker::open(plans);
                    if picker.is_none() {
                        for plan in plans.iter_mut().filter(|plan| plan.pending.is_none()) {
                            plan.send(None);
                        }
                    }
                } else if panel.key(key) {
                    if *notify_on_close {
                        self.usage.dismissed_until = Some(Instant::now() + Duration::from_secs(3));
                    }
                    self.panel = None;
                } else if !was_usage && panel.tab == Tab::Usage && plans.is_empty() {
                    *plans = Self::plan_usage(&self.chat);
                }
            }
            Some(Panel::Rewind(picker)) if picker.pending && key == Key::Esc => {
                if let Some(op) = self.operation.take() {
                    op.interrupt.set();
                }
                self.panel = None;
            }
            Some(Panel::Rewind(picker)) => match picker.key(key) {
                Decision::Summarize {
                    at,
                    context,
                    before,
                } => self.summarize(at, context, before),
                Decision::Stay => {}
                Decision::Close => {
                    if picker.summary_error {
                        self.summary_notice = Some("Error compacting conversation");
                    }
                    self.panel = None;
                }
                Decision::Previous(id) => {
                    self.panel = None;
                    self.resume = Some(id);
                }
                Decision::Restore {
                    at,
                    files,
                    conversation,
                } => {
                    let point = &self.points[at];
                    let mut failure = None;
                    let mut restored = None;
                    let mut branch = None;
                    if let Some(journal) = &self.journal {
                        let mut journal = journal.lock().unwrap_or_else(|p| p.into_inner());
                        if files {
                            match journal.restore_files(point.index) {
                                Ok(changes) => restored = Some(changes),
                                Err(count) => failure = Some(count),
                            }
                        }
                        if conversation {
                            branch = journal.rewind(point.index);
                        }
                    }
                    // If the journal cannot supply an earlier turn, the successful
                    // file restore still needs the same notes as Restore code.
                    let missing_history = branch.is_none()
                        && (point.history.is_none()
                            || self.journal.as_ref().is_some_and(|j| {
                                j.lock().unwrap_or_else(|p| p.into_inner()).kept()
                            }));
                    if let Some(changes) = restored.filter(|_| !conversation || missing_history) {
                        for change in changes {
                            self.chat.changed_on_disk(&change);
                        }
                        if conversation {
                            picker.conversation_failure();
                            return true;
                        }
                    }
                    if conversation {
                        // Preserve the live messages before masking (ADR 0054). Earlier
                        // launches and compacted turns need the journal's original chain.
                        if missing_history {
                            return true;
                        }
                        let prefix = branch.as_ref().is_some_and(|b| b.summarized_prefix);
                        if let Some(count) = point.history {
                            self.chat.restore_history(
                                crate::domain::rewind::cut(self.chat.history(), count),
                                prefix,
                            );
                        } else if let Some(branch) = &branch {
                            self.chat.restore_journal(branch);
                        }
                        if let Some((actions, _)) = &self.actions {
                            let actions = actions.lock().unwrap_or_else(|p| p.into_inner());
                            // Surviving records include discoveries before a summary.
                            if let Some(branch) = &branch {
                                actions.restore_tools(&branch.records);
                                if let Some((_, records)) = &mut self.mcp_startup {
                                    records.clone_from(&branch.records);
                                }
                            } else {
                                actions.restore_messages(self.chat.history().iter());
                            }
                        }
                        self.restored_prompt = Some(point.line.clone());
                        let point_history = point.history;
                        let point_transcript = point.transcript;
                        self.prompts = point.index;
                        self.omitted.retain(|&index| index < self.prompts);
                        if let Some(branch) = branch.as_ref().filter(|_| {
                            point_history.is_none()
                                && transcript.iter().any(|e| matches!(e, Entry::Summary(_)))
                        }) {
                            let journal = self
                                .journal
                                .as_ref()
                                .unwrap()
                                .lock()
                                .unwrap_or_else(|p| p.into_inner());
                            self.points.clear();
                            *transcript = self::transcript(
                                &branch.records,
                                self.places.as_ref(),
                                tools::judged(&self.judgement).shell_mode(),
                                &self.mcp,
                                &journal,
                                &mut self.points,
                            );
                            resolve_points(&mut self.points, branch, &journal);
                        } else {
                            transcript.truncate(point_transcript);
                            self.points.truncate(at);
                            let kept_banners = branch.as_ref().map_or(0, |b| {
                                b.records
                                    .iter()
                                    .filter(|r| matches!(r, Record::RewindSummary(s) if !s.before))
                                    .count()
                            });
                            let current_banners = transcript
                                .iter()
                                .take_while(|e| super::rewind::is_compacted_banner(e))
                                .count();
                            let extra = current_banners.saturating_sub(kept_banners);
                            if extra > 0 {
                                transcript.drain(..extra);
                                for point in &mut self.points {
                                    point.transcript = point.transcript.saturating_sub(extra);
                                }
                            }
                        }
                        self.placeholder = None;
                    }
                    if let Some(count) = failure {
                        picker.failure(count);
                    } else {
                        self.panel = None;
                    }
                }
            },
            Some(Panel::Help(panel)) => {
                if panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Hooks(panel)) => {
                if panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Mcp(panel)) => match panel.handle(key, &mut self.started_servers) {
                Ok(true) => self.panel = None,
                Ok(false) => (),
                Err(message) => {
                    self.panel = None;
                    self.context_notice("/mcp".into(), message, transcript);
                }
            },
            Some(Panel::Skills(panel)) => {
                if panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Plugins(panel)) => {
                if key == Key::Esc {
                    let line = std::mem::take(&mut panel.line);
                    self.panel = None;
                    self.command(&line, &[]);
                    transcript.push(Entry::Submitted {
                        line,
                        result: Vec::new(),
                    });
                } else {
                    panel.key(key);
                }
            }
            Some(Panel::Memory(browser)) => {
                if browser.key(key, &self.memory.files, size) {
                    self.panel = None;
                    self.context_notice("/memory".into(), "Closed memory".into(), transcript);
                }
            }
            Some(Panel::ModelPicker(picker)) => {
                if let Some(decision) = picker.key(key) {
                    self.pick_model(decision, transcript);
                }
            }
            // Ctrl+C closes the panel as Escape does, as it did before the panel had a view of its own.
            Some(Panel::Effort(panel)) => {
                match panel.key(if key == Key::CtrlC { Key::Esc } else { key }) {
                    Some(effort_panel::Decision::Cancel) => {
                        self.panel = None;
                        composer.post_effort(None);
                        transcript.push(Entry::Submitted {
                            line: "/effort".into(),
                            result: vec!["Cancelled".into()],
                        });
                    }
                    Some(effort_panel::Decision::Apply(level, notice, save)) => {
                        self.panel = None;
                        self.apply_effort(&level, "/effort".into(), transcript, save);
                        composer.post_effort(notice);
                    }
                    None => {}
                }
            }
            Some(Panel::Collect(dialog)) => {
                if dialog.key(key, size, transcript) {
                    self.panel = None;
                }
            }
            Some(Panel::Plan(dialog)) => {
                let before = tools::judged(&self.judgement).shell_mode();
                if dialog.key(key, size, &self.judgement, transcript) {
                    self.panel = None;
                    let mode = self.mode();
                    if mode != before {
                        self.record_mode(mode, ModeOrigin::Unmarked);
                    }
                }
            }
            // Up from the first choice wraps to the last; Down on the last stays there, and each
            // Down past it must be undone by an Up before Up moves again. Enter or a choice's
            // digit picks it at once; Esc is No
            // (fixtures/authorization/bash-prompt-deny-120x40.json,
            // prompt-digits-and-mode-cycle-120x40.json). Tab turns a focused Yes or No into an
            // input for the user's words, which takes typed keys, and a second Tab closes it
            // (bash-prompt-amend-120x40.json). In an input Up also puts the cursor before the
            // words and Down after them, whether the focus moves or not, and a character or a
            // Backspace acts at the cursor. Esc is a plain No inside an input too (the comparator
            // measured on the Bash prompt, 2026-12-14, ticket 34).
            Some(Panel::Permission(prompt)) => {
                if key == Key::BackTab && prompt.call.name == tools::plan::ENTER.name {
                    self.cycle_mode();
                    return true;
                }
                // IGt in chunk-7efwbsvy.js closes Yes, then No, before
                // considering the session choice, even if focus moved.
                if key == Key::BackTab && matches!(prompt.call.name.as_str(), "Write" | "Edit") {
                    if let Some(open) = prompt.amend.iter_mut().find(|field| field.is_some()) {
                        *open = None;
                        return true;
                    }
                }
                // On a Bash question Shift+Tab toggles the same field as Tab.
                let key = match key {
                    Key::BackTab if prompt.call.name == "Bash" => Key::Tab,
                    key => key,
                };
                let count = prompt.choices().len();
                if prompt.is_rule(prompt.focus) {
                    if let Offer::Rule(Rule {
                        content: Some(words),
                        ..
                    }) = &mut prompt.question.offer
                    {
                        match key {
                            Key::Char(c) => {
                                words.push(c);
                                return true;
                            }
                            Key::Backspace => {
                                words.pop();
                                return true;
                            }
                            _ => {}
                        }
                    }
                }
                let slot = prompt.slot(prompt.focus);
                if let Some(open) = slot.map(|slot| &mut prompt.amend[slot]) {
                    if key == Key::Tab && open.is_some() {
                        *open = None;
                        return true;
                    }
                    if let Some(input) = open {
                        match key {
                            Key::Char(c) => {
                                input.insert(c);
                                return true;
                            }
                            Key::Backspace => {
                                input.backspace();
                                return true;
                            }
                            Key::Up => input.at = 0,
                            Key::Down => input.at = input.words.chars().count(),
                            _ => {}
                        }
                    }
                }
                match key {
                    Key::CtrlO if prompt.call.name == "ToolSearch" => {
                        prompt.description_expanded = !prompt.description_expanded;
                    }
                    Key::Up if prompt.past > 0 => prompt.past -= 1,
                    Key::Up => prompt.focus_on((prompt.focus + count - 1) % count),
                    Key::Down if prompt.focus + 1 == count => prompt.past += 1,
                    Key::Down => prompt.focus_on(prompt.focus + 1),
                    Key::BackTab
                        if prompt.file_shortcut() && prompt.amend.iter().all(Option::is_none) =>
                    {
                        self.answer(1)
                    }
                    Key::Tab => {
                        if let Some(slot) = slot {
                            prompt.amend[slot] = Some(Amend::default());
                        }
                    }
                    Key::Enter => {
                        let focus = prompt.focus;
                        self.answer(focus);
                    }
                    // EnterPlanMode's choices have no numbers to type.
                    Key::Char(digit @ '1'..='9') if prompt.call.name != tools::plan::ENTER.name => {
                        let chosen = digit as usize - '1' as usize;
                        if chosen < count {
                            self.answer(chosen);
                        }
                    }
                    // Esc is a plain No, words or not.
                    Key::Esc => {
                        prompt.amend = [None, None];
                        self.answer(count - 1);
                    }
                    _ => {}
                }
            }
            Some(Panel::Transfer { confirm, .. }) => match key {
                Key::Up | Key::Down => *confirm = !*confirm,
                Key::Enter | Key::Esc => {
                    let accept = *confirm && key == Key::Enter;
                    if let Some(Panel::Transfer {
                        waiting,
                        submission,
                        invocation,
                        ..
                    }) = self.panel.take()
                    {
                        if accept {
                            // A file must be checked again. A bundled prompt can be sent as approved.
                            if invocation
                                .as_ref()
                                .is_some_and(|i| i.command.file.is_some())
                            {
                                self.approved_command = invocation;
                            } else {
                                self.chat.answer_combo(true);
                                self.submit_message(
                                    *submission,
                                    invocation,
                                    Instant::now(),
                                    transcript,
                                );
                                if let Some((count, interrupted)) = waiting {
                                    self.accept_waiting(queue, count, interrupted, transcript);
                                }
                            }
                        } else if waiting.is_some() {
                            self.chat.answer_combo(false);
                            self.queue_paused = true;
                            transcript
                                .push(Entry::Notice("Transfer cancelled. No request sent.".into()));
                        } else {
                            self.chat.answer_combo(false);
                            transcript.push(Entry::Submitted {
                                line: submission.draft.echo(),
                                result: vec!["Transfer cancelled. No request sent.".into()],
                            });
                        }
                    }
                }
                _ => {}
            },
            Some(Panel::Accounts(_)) => self.account_key(key, transcript),
            Some(Panel::Account { confirm, .. }) => match key {
                Key::Up | Key::Down => *confirm = !*confirm,
                Key::Enter | Key::Esc => {
                    let accepted = *confirm && key == Key::Enter;
                    if let Some(Panel::Account {
                        just_saved,
                        choice,
                        line,
                        provider,
                        label,
                        key,
                        ..
                    }) = self.panel.take()
                    {
                        let result = if just_saved {
                            self.finish_sign_in(&provider, &label, key, accepted)
                        } else if accepted {
                            self.activate_account(&provider, &label, key, choice)
                        } else if let Some(choice) = choice {
                            self.open_accounts(&provider);
                            if let Some(Panel::Accounts(panel)) = &mut self.panel {
                                panel.restore_focus(choice.focus);
                            }
                            return true;
                        } else {
                            "Account unchanged.".into()
                        };
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![result],
                        });
                    }
                }
                _ => {}
            },
            Some(Panel::Switch(switch)) => match switch.key(key) {
                Key::Up | Key::Down | Key::CtrlN | Key::CtrlP => switch.focus = 1 - switch.focus,
                Key::Char('1') => self.accept(transcript),
                Key::Enter if switch.focus == 0 => self.accept(transcript),
                Key::Char('2') | Key::Enter | Key::Esc => self.refuse(transcript),
                _ => {}
            },
            Some(Panel::Connect(panel)) => {
                let action = panel.key(key);
                self.connect_action(action, transcript);
            }
            Some(Panel::Permissions { panel, line }) => {
                let mut host = PanelHost {
                    policy: self.policy.as_mut(),
                    chat: &mut self.chat,
                };
                if let Some(result) = panel.key(key, &mut host) {
                    let line = std::mem::take(line);
                    self.panel = None;
                    if !result.is_empty() {
                        transcript.push(Entry::Submitted { line, result });
                    }
                }
            }
            Some(Panel::AddDir { dialog, line }) => {
                let mut host = PanelHost {
                    policy: self.policy.as_mut(),
                    chat: &mut self.chat,
                };
                if let Some(result) = dialog.key(key, &mut host) {
                    let line = std::mem::take(line);
                    self.panel = None;
                    transcript.push(Entry::Submitted {
                        line,
                        result: vec![result],
                    });
                }
            }
            Some(Panel::Key { secret, .. }) => match key {
                Key::Char(c) => secret.push(c),
                Key::Backspace => {
                    secret.pop();
                }
                Key::Enter => self.save_key(transcript),
                Key::Esc => {
                    if let Some(Panel::Key { line, .. }) = self.panel.take() {
                        interrupted(line, transcript);
                    }
                }
                _ => {}
            },
            None => {
                if key == Key::CtrlB {
                    if let Some(running) = &mut self.running {
                        if let Some(call) = &mut running.call {
                            call.move_pending = call.move_drawn
                                && call.phase == Phase::Running
                                && !running.cancel.is_cancelled()
                                && running.cancel.can_move(&call.id);
                        }
                    }
                    return true;
                }
                if key == Key::Esc && self.finish_move(bash::AfterMove::Interrupt) {
                    return true;
                }
                return match key {
                    Key::Esc => {
                        let Some(running) = &mut self.running else {
                            return self.detailed;
                        };
                        let replace = matches!(queue.front(), Some(super::Effect::Submit(_)));
                        // An undrawn question deferred by route_input must not
                        // block the worker waiting for another key.
                        // A background command's notification cannot be withdrawn
                        // before any of its reply arrives.
                        let notified = running.prompt.is_none()
                            && running.received == 0
                            && running.block.is_empty()
                            && running.reply.is_empty();
                        let handled = running.cancel.escape(self.detailed || notified, replace);
                        if running.waiting.take().is_some() {
                            if let Some(call) = &mut running.call {
                                call.phase = Phase::Stopped;
                            }
                        }
                        handled
                    }
                    Key::CtrlO => {
                        self.detailed = !self.detailed;
                        self.agents.managed |= !self.agents.active.is_empty();
                        true
                    }
                    // Ctrl+C leaves the detailed transcript and keeps the draft
                    // (fixtures/settings/settings-key-order-and-detailed-view-120x40.json,
                    // detailed-ctrlc-draft).
                    Key::CtrlC if self.detailed => {
                        self.detailed = false;
                        true
                    }
                    _ => self.detailed,
                };
            }
        }
        true
    }

    /// Answers the open permission prompt with its choice at `index`; a choice that saves a rule
    /// saves it first. Words typed into the chosen Yes or No go with the answer, wherever the
    /// focus is, and the other choice's words do not; an empty input is a plain answer
    /// (fixtures/authorization/bash-prompt-amend-120x40.json; ticket 34, 2026-12-14).
    fn answer(&mut self, index: usize) {
        let Some(Panel::Permission(prompt)) = self.panel.take() else {
            return;
        };
        let choices = prompt.choices();
        if index >= choices.len() {
            self.panel = Some(Panel::Permission(prompt));
            return;
        }
        let words = prompt
            .input(index)
            .map(|input| input.words.clone())
            .filter(|words| !words.is_empty());
        let answer = if index == 0 && prompt.call.name == tools::plan::ENTER.name {
            // Yes enters plan mode as Shift+Tab does, so that the running Turn's next call
            // and a resumed Session see it as a manual entry.
            let mut judged = tools::judged(&self.judgement);
            if judged.shell_mode() != Mode::Plan {
                judged.cycle_by_key(Mode::Plan);
                drop(judged);
                self.record_mode(Mode::Plan, ModeOrigin::Key);
            }
            Answer::PlanEntered
        } else if prompt.is_rule(index)
            && matches!(&prompt.question.offer, Offer::Rule(rule)
                if rule.content.as_ref().is_some_and(|s| s.trim().is_empty()))
        {
            // Empty parentheses would grant the entire tool on reload.
            Answer::Yes
        } else if index == 0 {
            words.map_or(Answer::Yes, Answer::YesWith)
        } else if index + 1 == choices.len() {
            words.map_or(Answer::No, Answer::NoWith)
        } else {
            if let (Offer::Rule(rule), Some((_, save))) =
                (&prompt.question.offer, &mut self.actions)
            {
                save(rule);
            }
            let mut judged = tools::judged(&self.judgement);
            // Edit has Write's second choice in fixtures/authorization/edit-prompt-120x40.json,
            // steps[0].rows["36"]. Other offers can also grant the mode.
            let switch = prompt.question.mode_revision == judged.mode_revision
                && judged.shell_mode() == Mode::Default
                && prompt.question.offer == Offer::AcceptEdits
                && matches!(prompt.call.name.as_str(), "Write" | "Edit")
                && matches!(&prompt.question.ask,
                    Ask::Edit(path) if judged.places.holding(path).is_some());
            let (grant, added) = judged.accept(&prompt.question.offer);
            let mode = judged.shell_mode();
            drop(judged);
            if grant == permission::Grant::Mode {
                let origin = if switch && added.is_none() {
                    ModeOrigin::QuestionSwitch
                } else {
                    ModeOrigin::Unmarked
                };
                self.record_mode(mode, origin);
            }
            Answer::Granted(grant, added)
        };
        if self.agents.asking.take().is_some() {
            let _ = prompt.reply.send(answer);
            return;
        }
        if let Some(running) = self.running.as_mut() {
            if let Answer::Granted(_, Some(dir)) = &answer {
                let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
                log.directories.push(dir.clone());
            }
            // Escape can arrive before the worker's Running notification.
            if let Some(call) = &mut running.call {
                match answer {
                    Answer::PlanEntered => call.phase = Phase::PlanEntered,
                    Answer::Yes | Answer::YesWith(_) | Answer::Granted(..) => {
                        call.phase = Phase::Running;
                    }
                    _ => {}
                }
            }
            if let Answer::YesWith(words) = &answer {
                running.said = Some(words.clone());
            }
        }
        let _ = prompt.reply.send(answer);
    }

    /// Whether the question dialog's Other input has the focus, where Ctrl+G opens the editor
    /// on its text (fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json).
    pub(super) fn on_other(&self) -> bool {
        matches!(&self.panel, Some(Panel::Collect(dialog)) if dialog.on_other())
    }

    /// Edits the question dialog's Other input in the editor; false when no question is open.
    pub(super) fn edit_other(&mut self, console: &mut super::Console) -> bool {
        let Some(Panel::Collect(dialog)) = &mut self.panel else {
            return false;
        };
        dialog.edit_other(console);
        true
    }

    /// A paste while a panel is open: the key panel, question Other input, and a prompt's open
    /// input take it without line breaks; the others ignore it.
    pub fn paste(&mut self, text: &str) {
        match &mut self.panel {
            Some(Panel::ModelPicker(picker)) => picker.paste(text),
            Some(Panel::Accounts(panel)) => panel.paste(text),
            Some(Panel::Rewind(picker)) => picker.paste(text),
            Some(Panel::Connect(panel)) => panel.paste(text),
            Some(Panel::Collect(dialog)) => dialog.paste(text),
            Some(Panel::Key { secret, .. }) => {
                secret.extend(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
            }
            Some(Panel::Plan(dialog)) => {
                dialog.paste(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
            }
            Some(Panel::Permission(prompt)) => {
                let slot = prompt.slot(prompt.focus);
                if let Some(input) = slot.and_then(|slot| prompt.amend[slot].as_mut()) {
                    text.chars()
                        .filter(|c| !matches!(c, '\r' | '\n'))
                        .for_each(|c| input.insert(c));
                }
            }
            _ => {}
        }
    }

    /// The Provider list for the panel: each Provider's state, saved count and account labels,
    /// never a secret (DECISIONS.md section 1).
    fn connect_providers(&self) -> Vec<connect::Provider> {
        let store = self.sign_in_store();
        // Public access is available before its catalog has been registered.
        let mut providers = self.chat.providers();
        if self.chat.name("opencode-free").is_none() {
            providers.push(("opencode-free".into(), "OpenCode Free".into()));
        }
        providers
            .into_iter()
            .map(|(id, name)| {
                let accounts = store.accounts(&id).unwrap_or_default();
                let state = if id == "opencode-free" {
                    connect::State::Public
                } else {
                    match self.chat.credential(&id) {
                        Ok(Some((credential, source))) if self.chat.has_access(&id) => {
                            let label = match source {
                                Source::Environment(_) => "Environment key".into(),
                                Source::Saved | Source::OAuth(..) => self
                                    .chat
                                    .selected_label(&id)
                                    .or_else(|| {
                                        let current = credential.account_id.as_ref()?;
                                        accounts
                                            .iter()
                                            .find(|a| &a.id == current)
                                            .map(|a| a.label.as_str())
                                    })
                                    .unwrap_or("default")
                                    .to_owned(),
                            };
                            let kind = status_account_kind(&id, &credential);
                            connect::State::Account { label, kind }
                        }
                        Ok(Some(_)) => connect::State::NotInUse,
                        _ if !accounts.is_empty() => connect::State::NotInUse,
                        _ => connect::State::NotSignedIn,
                    }
                };
                connect::Provider {
                    available: crate::adapters::output::enrollment::available(&id),
                    id,
                    name,
                    state,
                    saved_labels: accounts.into_iter().map(|a| a.label).collect(),
                }
            })
            .collect()
    }

    /// Opens the Provider panel with `line` as the command the result rows name.
    pub fn open_connect(&mut self, line: String) {
        self.panel = Some(Panel::Connect(connect::Panel::open(
            self.connect_providers(),
            line,
        )));
    }

    fn connect_action(&mut self, action: connect::Action, transcript: &mut Vec<Entry>) {
        match action {
            connect::Action::None => {}
            connect::Action::Interrupted { line } => {
                self.panel = None;
                interrupted(line, transcript);
            }
            connect::Action::OpenAccounts { provider } => self.open_accounts(&provider),
            connect::Action::Public => {
                self.chat
                    .register_public(Arc::new(crate::adapters::output::opencode::OpenCode));
                transcript.push(Entry::Notice("Public requests may be refused".into()));
                self.open_models(Some("opencode-free"));
            }
            connect::Action::StartBrowser {
                provider,
                label,
                auth,
                line,
            } => {
                let route = format!("{provider} {label} {auth}");
                self.login(&route, line, transcript);
            }
            connect::Action::CompleteKey {
                provider,
                label,
                secret,
                line,
            } => {
                self.panel = None;
                self.complete_sign_in(
                    &provider,
                    &label,
                    Credential::api_key(secret),
                    line,
                    transcript,
                );
            }
            connect::Action::CancelBrowser => {
                if let Some(op) = self.operation.take() {
                    op.interrupt.set();
                    self.track_interrupted(op.worker);
                }
            }
        }
    }

    #[cfg(test)]
    pub(super) fn use_sign_in_file(&mut self, file: std::path::PathBuf) {
        self.sign_in_file = Some(file);
    }

    #[cfg(test)]
    fn sign_in_store(&self) -> Protected<crate::adapters::output::credentials::tests::Scrambling> {
        Protected::at(
            self.sign_in_file.clone(),
            crate::adapters::output::credentials::tests::Scrambling,
        )
    }

    #[cfg(not(test))]
    fn sign_in_store(&self) -> Protected {
        Protected::open()
    }

    fn save_sign_in(
        &self,
        provider: &str,
        label: &str,
        key: &Credential,
    ) -> Result<Credential, String> {
        let mut store = self.sign_in_store();
        store
            .change(provider, Change::Add(label, key, false))
            .map_err(|e| e.0)?;
        let failed = |why: &str| {
            format!(
                "Saved {provider} account {label}. Activation failed: {why}. Account not in use."
            )
        };
        // Add assigns the first default. Removing a default can also leave
        // a nonempty account list without one.
        let accounts = store
            .accounts(provider)
            .map_err(|_| failed("Could not read saved accounts"))?;
        if !accounts.iter().any(|a| a.default) {
            store
                .change(provider, Change::Use(label))
                .map_err(|_| failed("Could not set the default account"))?;
        }
        // Use the stored ID and revision for dispatch and grant renewal.
        store
            .named(provider, label)
            .map_err(|_| failed("Could not load the saved account"))
    }

    /// Only the UI commits a sign-in. Withdrawing a browser operation drops its result.
    pub(super) fn complete_sign_in(
        &mut self,
        provider: &str,
        label: &str,
        key: Credential,
        line: String,
        transcript: &mut Vec<Entry>,
    ) {
        let result = match self.save_sign_in(provider, label, &key) {
            Err(reason) => reason,
            Ok(key) if self.chat.history().is_empty() => {
                self.finish_sign_in(provider, label, key, true)
            }
            Ok(key) => {
                self.panel = Some(Panel::Account {
                    drawn: PromptFrame::Pending,
                    choice: None,
                    just_saved: true,
                    line,
                    provider: provider.into(),
                    label: label.into(),
                    key,
                    confirm: false,
                });
                return;
            }
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    fn finish_sign_in(
        &mut self,
        provider: &str,
        label: &str,
        key: Credential,
        accepted: bool,
    ) -> String {
        let saved = format!("Saved {provider} account {label}.");
        if !accepted {
            return format!("{saved} Account unchanged.");
        }
        if let Err(error) = self.chat.select_account(provider, label, key.clone()) {
            let mut reason = match error {
                LoginError::Failed { reason, .. } => self.credential_mask().redact(&reason),
                other => login_failed(other),
            };
            // The journal mask intentionally permits short words in ordinary prose.
            // A connection failure can quote even a short input verbatim.
            let grant = key.authorization.as_deref();
            for secret in [
                Some(key.secret()),
                grant.and_then(|g| g["access_token"].as_str()),
                grant.and_then(|g| g["refresh_token"].as_str()),
            ]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            {
                reason = reason.replace(secret, "<token>");
            }
            if reason.contains('@') || reason.contains(char::is_control) {
                reason = "The provider refused the connection".into();
            }
            let reason = reason.trim_end_matches('.');
            return format!("{saved} Activation failed: {reason}. Account not in use.");
        }
        self.switch_catalog(provider, codex_account(&key));
        if self
            .chat
            .active()
            .is_some_and(|model| model.provider == provider)
        {
            self.effort.clear();
        }
        self.settle();
        self.open_models(Some(provider));
        format!("{saved} Using it for this Session.")
    }

    /// Enter in the key panel: a key, trimmed, is saved and then logged in with. A key that
    /// cannot be saved changes nothing, and its row says so with no word of saving it (ADR 0002).
    fn save_key(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Key {
            label,
            line,
            provider,
            name,
            secret,
        }) = self.panel.take()
        else {
            return;
        };
        let key = secret.trim();
        if key.is_empty() {
            self.panel = Some(Panel::Key {
                label,
                line,
                provider,
                name,
                secret,
            });
            return;
        }
        self.complete_sign_in(
            &provider,
            &label,
            Credential::api_key(key),
            line,
            transcript,
        );
    }

    /// Consent given: the target becomes the Active Model and is saved as the default. A consent
    /// the Session no longer accepts, because its content changed, leaves the selection as it
    /// was.
    fn accept(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        if matches!(panel.reason, SwitchReason::Cache) {
            self.usage.cached = None;
            self.model(&panel.selector, panel.line, transcript);
            return;
        }
        let result = match self.chat.confirm() {
            Some(model) => self.set(&model, &panel.selector),
            None => vec![self.kept()],
        };
        transcript.push(Entry::Submitted {
            line: panel.line,
            result,
        });
    }

    /// Consent refused: the selection stays.
    fn refuse(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        if matches!(panel.reason, SwitchReason::Cache) {
            self.open_model_picker();
            return;
        }
        self.chat.cancel();
        if self.picker.pending.is_some() {
            self.open_model_picker();
            return;
        }
        transcript.push(Entry::Submitted {
            line: panel.line,
            result: vec![self.kept()],
        });
    }

    /// The result row of a selection that left the Active Model as it was, as the comparator's
    /// Esc result names it (fixtures/selection/env-model-120x40.json).
    fn kept(&self) -> String {
        match self.chat.active() {
            Some(model) => format!("Kept model as {}", model.id),
            None => "Kept no model selected".to_owned(),
        }
    }

    /// Both names share the Provider list. A Provider operand opens its focused row.
    pub fn login(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        if provider.is_empty() {
            self.open_connect(line);
            return;
        }
        if !provider.contains(char::is_whitespace) {
            if provider != "opencode-free" && self.chat.name(provider).is_none() {
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![format!("Unknown provider: {provider}")],
                });
                return;
            }
            let mut panel = connect::Panel::open(self.connect_providers(), line);
            panel.return_from_accounts(provider, false);
            let action = panel.key(Key::Enter);
            self.panel = Some(Panel::Connect(panel));
            self.connect_action(action, transcript);
            return;
        }
        if let [p @ ("anthropic" | "openai" | "antigravity"), label, method @ ("oauth" | "codex")] =
            provider.split_whitespace().collect::<Vec<_>>().as_slice()
        {
            let p = p.to_string();
            let label = label.to_string();
            if !crate::adapters::output::enrollment::available(&p)
                || ((p == "anthropic" || p == "antigravity") && *method != "oauth")
            {
                let message = if p == "anthropic" {
                    accounts::CLAUDE_ACCESS
                } else if p == "antigravity" {
                    accounts::ANTIGRAVITY_ACCESS
                } else {
                    "Codex OAuth is unavailable. This build needs a Ryuzi registration."
                };
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![message.into()],
                });
                return;
            }
            if p == "anthropic" {
                transcript.push(Entry::Notice(
                    crate::adapters::output::enrollment::WARNING.into(),
                ));
            }
            if p == "antigravity" {
                transcript.push(Entry::Notice(
                    crate::adapters::output::enrollment::ANTIGRAVITY_WARNING.into(),
                ));
            }
            let status = "Continue in your browser · Esc cancels";
            let store = self.sign_in_store();
            #[cfg(test)]
            let opened = self.sign_in_browser.take();
            let panel = match &mut self.panel {
                Some(Panel::Connect(panel)) => panel.start_browser(),
                _ => None,
            };
            self.start_operation(line, status.into(), move |stop| {
                crate::adapters::output::credentials::label_ok(&label).map_err(|e| e.0)?;
                if store
                    .accounts(&p)
                    .map_err(|e| e.0)?
                    .iter()
                    .any(|a| a.label == label)
                {
                    return Err(connect::LABEL_TAKEN.into());
                }
                let data = match panel {
                    #[cfg(test)]
                    Some(panel) if opened.is_some() => {
                        let (opened, port) = opened.unwrap();
                        enrollment::panel_wait(&p, &stop, panel, opened, port)
                    }
                    Some(panel) => enrollment::interactive_login(&p, &stop, panel),
                    None => enrollment::login(&p, false, &stop, &mut |_| {
                        Err("The shell signs in through the browser.".into())
                    }),
                }?;
                Ok(OperationResult::Login(
                    p,
                    label,
                    Credential::oauth(data, None).map_err(|e| e.0)?,
                ))
            });
            return;
        }
        let notice = match provider.split_whitespace().next() {
            Some("antigravity") => {
                Some("Antigravity does not accept API keys. Sign in through /connect.")
            }
            Some("opencode-free") => {
                Some("Public requests may be refused. Open /model to choose a Model.")
            }
            _ => None,
        };
        if let Some(result) = notice {
            transcript.push(Entry::Submitted {
                line,
                result: vec![result.into()],
            });
            return;
        }
        if let Some((id, label)) = provider.split_once(' ') {
            if let Some(name) = self.chat.name(id) {
                self.panel = Some(Panel::Key {
                    label: label.trim().into(),
                    line,
                    provider: id.into(),
                    name: format!("{name} ({label})"),
                    secret: String::new(),
                });
                return;
            }
        }
        transcript.push(Entry::Submitted {
            line,
            result: vec!["Choose a Provider in /connect.".into()],
        });
    }

    #[cfg(test)]
    pub(super) fn login_recording(&mut self, provider: &str) -> crate::domain::session::Login {
        let logged = self.chat.login(provider).unwrap();
        self.settle();
        logged.login
    }

    /// `/logout <provider>`, typed as `line`: the Provider's saved credential and access go, and
    /// so does an Active Model there; the history and the other Providers stay. Bare `/logout`,
    /// with `provider` empty, does so for the active Provider (ADR 0035), or names the connected
    /// Providers when none is active.
    pub fn logout(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        if let Some((p, label)) = provider.split_once(' ') {
            let label = label.trim();
            let mut store = Protected::open();
            let result = store
                .accounts(p)
                .map_err(|e| e.0)
                .and_then(|rows| {
                    let id = rows.iter().find(|a| a.label == label).map(|a| a.id.clone());
                    let warning = enrollment::logout(&mut store, p, label)?;
                    if let Some(id) = id {
                        if p == "openai" {
                            self.effort.forget_codex(&id);
                        }
                        if self.chat.account_removed(p, &id) || p != "openai" {
                            self.switch_catalog(p, None);
                        }
                    }
                    self.settle();
                    let done = format!("Disconnected {p} account {label} locally.");
                    Ok(warning.into_iter().chain([done]).collect())
                })
                .unwrap_or_else(|e| vec![e]);
            transcript.push(Entry::Submitted { line, result });
            return;
        }
        let removed = if provider.is_empty() {
            self.chat.active().map(|model| model.provider.clone())
        } else {
            Some(provider.to_owned())
        };
        let outcome = match provider {
            "" => self.chat.logout_active(),
            _ => self.chat.logout(provider).map(|()| {
                BareLogout::LoggedOut(self.chat.name(provider).unwrap_or_default().to_owned())
            }),
        };
        let result = match outcome {
            Ok(BareLogout::LoggedOut(name)) => {
                if let Some(provider) = removed {
                    if provider == "openai" {
                        if let Some(id) = self.effort.active_codex() {
                            self.effort.forget_codex(&id);
                        }
                    }
                    self.switch_catalog(&provider, None);
                }
                self.settle();
                vec![selection::logged_out(&name)]
            }
            Ok(BareLogout::Unnamed(providers)) => selection::no_active_provider(&providers),
            Err(LogoutError::UnknownProvider(id)) => vec![format!("Unknown provider: {id}")],
            Err(LogoutError::NotRemoved { name, reason }) => {
                vec![format!("Couldn't log out of {name}: {reason}")]
            }
        };
        // A subscription revoke that failed is named before the outcome.
        let mut lines = enrollment::revoke_notices();
        lines.extend(result);
        transcript.push(Entry::Submitted {
            line,
            result: lines,
        });
    }

    /// The effort levels the Active Model accepts now; none without a Model, for a Combo, for a
    /// Provider that cannot set effort, or for a Model without levels.
    pub fn effort_levels(&self) -> Vec<String> {
        if self.chat.is_combo() {
            return Vec::new();
        }
        let Some(model) = self.chat.active() else {
            return Vec::new();
        };
        if !matches!(model.provider.as_str(), "anthropic" | "openai") {
            return Vec::new();
        }
        self.effort.levels(&model.provider, &model.id).choices
    }

    pub fn effort(&mut self, level: &str, line: String, transcript: &mut Vec<Entry>) {
        let previous = self.effort_notice();
        self.apply_effort(level, line, transcript, true);
        let notice = self.effort_notice();
        if previous != notice {
            self.picker.post = notice;
        }
    }

    pub(super) fn take_effort_notice(&mut self) -> Option<String> {
        self.picker.post.take()
    }

    fn apply_effort(&mut self, level: &str, line: String, transcript: &mut Vec<Entry>, save: bool) {
        let message = match self.chat.active() {
            _ if self.chat.is_combo() => "Effort not supported for a Combo".into(),
            None => "Choose a model with /model before setting effort.".into(),
            Some(model) => {
                let (provider, id) = (&model.provider, &model.id);
                let choices = self.effort.levels(provider, id).choices;
                if !matches!(provider.as_str(), "anthropic" | "openai") || choices.is_empty() {
                    format!("Effort not supported for {id}")
                } else if level.is_empty() {
                    let current = self.effort.selected(provider, id);
                    let effective = self.effort.level(provider, id).ok().flatten();
                    self.panel = Some(Panel::Effort(effort_panel::Panel::new(
                        choices,
                        current.as_deref(),
                        effective.as_deref(),
                    )));
                    return;
                } else if matches!(level, "ultracode" | "ultracode on" | "ultracode off") {
                    effort_panel::UNAVAILABLE.into()
                } else {
                    let applied = if level == "auto" {
                        self.effort.clear();
                        self.effort.remember(model, None);
                        Ok("auto".to_owned())
                    } else {
                        self.effort.select(provider, id, level)
                    };
                    match applied {
                        Err(_) => format!(
                            "Unknown option: {level}. Options: {}, auto, ultracode [on|off]",
                            choices.join(", ")
                        ),
                        Ok(level) if level == "max" || !save => {
                            effort_panel::receipt(&level, false)
                        }
                        Ok(level) => {
                            let key = self.effort_key(model);
                            let saved = (self.save)(ModelEdit {
                                model: None,
                                effort: Some((&key, &level)),
                            });
                            let mut result = if level == "auto" {
                                "Effort level set to auto".to_owned()
                            } else {
                                if saved.is_ok() {
                                    self.effort.remember(model, Some(level.clone()));
                                }
                                effort_panel::receipt(&level, saved.is_ok())
                            };
                            if let Err(why) = saved {
                                result.push_str(&format!(
                                    " · couldn't save it as your default: {why}"
                                ));
                            }
                            result
                        }
                    }
                }
            }
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![message],
        });
    }

    /// `/model <selector>`, typed as `line`: sets the Model, or opens the consent panel when the
    /// history would go to a new destination.
    pub fn model(&mut self, selector: &str, line: String, transcript: &mut Vec<Entry>) {
        if selector.is_empty() {
            self.open_model_picker();
            return;
        }
        if selector.starts_with("opencode-free::") || selector.starts_with("combo::") {
            self.chat
                .register_public(Arc::new(crate::adapters::output::opencode::OpenCode));
        }
        if let Some(name) = selector.strip_prefix("combo::") {
            let route = match &self.panel {
                Some(Panel::ModelPicker(panel)) => panel
                    .combo(name)
                    .ok_or_else(|| "Combo no longer exists.".to_owned())
                    .and_then(|combo| combos::credentials(combo).map(|keys| (combo.clone(), keys))),
                _ => combos::resolve(name),
            };
            let result = match route.and_then(|(combo, keys)| self.chat.select_combo(combo, keys)) {
                Ok(_) => {
                    self.effort.clear();
                    self.settle();
                    let billing = self.chat.billing().map(view::billing).unwrap_or_default();
                    let scope = if self.picker.pending.is_some() && self.picker.save() {
                        match (self.save)(ModelEdit {
                            model: Some(selector),
                            effort: None,
                        }) {
                            Ok(()) => "and saved as your default for new sessions".into(),
                            Err(why) => format!(
                                "for this session only · couldn't save it as your default: {why}"
                            ),
                        }
                    } else {
                        "for this Session".into()
                    };
                    self.panel = None;
                    format!("Using {selector} {scope} · {billing}. Quota strategies use recent rate-limit headers when available.")
                }
                Err(e) => {
                    if let Some(Panel::ModelPicker(panel)) = &mut self.panel {
                        panel.message = Some(self.chat.credential_mask().redact(&e));
                        self.picker.pending = None;
                        return;
                    }
                    e
                }
            };
            transcript.push(Entry::Submitted {
                line,
                result: vec![result],
            });
            return;
        }
        let result = match self.chat.choose(selector) {
            Ok(Choice::Selected(model)) => self.set(&model, selector),
            Ok(Choice::Confirm(consent)) => {
                let name = self.chat.name(&consent.target.provider).unwrap_or_default();
                self.panel = Some(Panel::Switch(Switch {
                    drawn: PromptFrame::Pending,
                    cancel: None,
                    reason: SwitchReason::Transfer {
                        name: name.to_owned(),
                        messages: consent.messages,
                    },
                    target: consent.target,
                    line,
                    selector: selector.to_owned(),
                    focus: 0,
                }));
                return;
            }
            Ok(Choice::Wait(_)) => vec![format!(
                "{} · Run /model again once the reply ends",
                self.kept()
            )],
            Err(unresolved) => vec![selection::unresolved(&unresolved)],
        };
        transcript.push(Entry::Submitted { line, result });
    }

    /// Saves `selector` as the default for new sessions, and returns the result rows of /model
    /// setting `model`, worded as the comparator's (evidence
    /// 9073b279-a8ab-44a8-8a15-b92411b8c6d4; a failed save as its bundle words it, static
    /// reading): the setting the local or project file pins is named when it differs, whether or
    /// not the save succeeded. The notice under the header goes with the Model it named.
    fn set(&mut self, model: &ModelRef, selector: &str) -> Vec<String> {
        self.settle();
        let effort = self
            .picker
            .adjustment()
            .and_then(|level| self.effort.select(&model.provider, &model.id, level).ok());
        self.picker.post = effort.as_deref().map(super::model_picker::notice);
        let key = self.effort_key(model);
        let choice = self.model_setting(selector);
        self.picker.picked_default = Some(choice.is_empty());
        let saved = self.picker.save().then(|| {
            (self.save)(ModelEdit {
                model: Some(&choice),
                effort: effort
                    .as_deref()
                    .filter(|level| *level != "max")
                    .map(|level| (key.as_str(), level)),
            })
        });
        let scope = match saved {
            Some(Ok(())) => {
                if let Some(level) = effort.as_ref().filter(|s| *s != "max") {
                    self.effort.remember(model, Some(level.clone()));
                }
                "and saved as your default for new sessions".to_owned()
            }
            Some(Err(why)) => {
                format!("for this session only · couldn't save it as your default: {why}")
            }
            None => "for this session only".to_owned(),
        };
        let mut row = format!("Set model to {} {scope}", model.id);
        if let Some(level) = effort {
            row.push_str(&format!(" with {level} effort"));
            if level == "max" && self.picker.save() {
                row.push_str(" (this session only)");
            }
        }
        let mut rows = vec![row];
        if let Some(pin) = self.pin.as_ref().filter(|pin| pin.model != selector) {
            rows.push(format!(
                "     {} pins {} — that applies on restart",
                pin.file, pin.model
            ));
        }
        rows
    }

    /// A submitted prompt: echoed, and sent on its own thread when the Session may send it, or
    /// refused: with no Model after a launch whose configured Model named none, in that error's
    /// words (ADR 0036). The thread sends it once the journal has recorded it (and, in a reopened
    /// Session, what the Session owed it first), so that the prompt and its spinner are drawn
    /// before the journal's first record takes its lock and syncs it, as the comparator draws them
    /// at once (wave 9 report, finding 1c). A prompt the journal cannot record is not sent. What
    /// its mentions attach goes just before it, and each attachment's row under its echo
    /// (fixtures/discovery/mention-submit-120x40.json).
    pub fn submit(&mut self, draft: Draft, now: Instant, transcript: &mut Vec<Entry>) {
        self.submit_message(
            Submission {
                request: Message::User(draft.request()),
                recorded: Message::User(draft.text()),
                draft,
            },
            None,
            now,
            transcript,
        );
    }

    pub fn take_approved_command(&mut self) -> Option<Invocation> {
        self.approved_command.take()
    }

    pub fn answer_command_transfer(&mut self, accept: bool) {
        self.chat.answer_combo(accept);
    }

    pub fn submit_command(
        &mut self,
        invocation: Invocation,
        metadata: String,
        body: String,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let line = invocation.line.clone();
        let message = Message::ExpandedPrompt {
            line: line.clone(),
            metadata,
            body,
        };
        self.submit_message(
            Submission {
                draft: line.as_str().into(),
                request: message.clone(),
                recorded: message,
            },
            Some(invocation),
            now,
            transcript,
        );
    }

    fn submit_message(
        &mut self,
        submission: Submission,
        invocation: Option<Invocation>,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        for text in accounts::billing_warnings(&self.chat.billing_kinds(), self.chat.is_combo()) {
            if !self.warned_billing.contains(&text) {
                self.warned_billing.push(text);
                transcript.push(Entry::Notice(text.into()));
            }
        }
        self.placeholder = None;
        let line = submission.draft.echo();
        // Only a typed prompt's mentions attach files.
        let mentioned = match (&submission.recorded, &self.attach) {
            (Message::User(text), Some(attach)) => attach(text),
            _ => Mentioned::default(),
        };
        let actions = self
            .actions
            .as_ref()
            .map(|(actions, _)| (actions.clone(), self.turn_hooks()));
        let debug_command = invocation
            .as_ref()
            .is_some_and(|i| i.command.file.is_none());
        let submitted = self
            .chat
            .submit_message(submission.request.clone(), &mentioned);
        let result = match (submitted, &self.launch_error) {
            (Ok(outgoing), _) => {
                if let Some(journal) = &self.journal {
                    let mut journal = journal
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    journal.protect(self.credential_mask());
                    journal.bind_recipient(self.recipient(true).as_deref());
                }
                let journal = self.journal.clone();
                self.points.push(Point {
                    line: line.clone(),
                    sent: now,
                    history: Some(self.chat.history().len()),
                    transcript: transcript.len(),
                    index: self.prompts,
                });
                self.prompts += 1;
                let attached = mentioned.attached.clone();
                self.snapshot_shells();
                let mut running = start(
                    outgoing,
                    Some(submission.draft),
                    (submission.recorded, self.mode()),
                    attached,
                    actions,
                    journal,
                    now,
                );
                running.invocation = invocation;
                self.running = Some(running);
                mentioned.rows
            }
            (Err(Denied::NoModel), Some(error)) => vec![error.clone()],
            (Err(Denied::OtherProvider { .. }), _) if self.chat.pending_combo().is_some() => {
                self.panel = Some(Panel::Transfer {
                    drawn: PromptFrame::Pending,
                    submission: Box::new(submission),
                    invocation,
                    destination: self.chat.pending_combo().unwrap(),
                    waiting: None,
                    confirm: false,
                });
                return;
            }
            (Err(denied), _) => vec![selection::denied(&denied)],
        };
        transcript.push(Entry::Submitted { line, result });
        if debug_command {
            if let Some(log) = &self.debug_log {
                transcript.push(Entry::Notice(log.notice()));
            }
        }
    }

    /// The running Turn's prompt could not be recorded, so it was not sent: the Session drops
    /// it, and the row under it says why; a background command's notification leaves only its
    /// row ([`Conversation::notify`]).
    fn unrecorded(&mut self, failure: &PromptFailure, transcript: &mut [Entry]) {
        let draft = self.running.take().and_then(|running| running.prompt);
        self.chat.fail();
        // The journal did not take the prompt, so it has no number there.
        self.prompts = self.prompts.saturating_sub(1);
        self.points.retain(|point| point.index < self.prompts);
        if draft.is_none() {
            return;
        }
        let prompt = transcript
            .iter_mut()
            .rev()
            .find(|entry| matches!(entry, Entry::Submitted { .. }));
        if let Some(entry) = prompt {
            match failure {
                PromptFailure::Blocked(reason) => {
                    self.blocked_draft = draft;
                    *entry = Entry::Notice(reason.clone());
                }
                PromptFailure::Journal(why) => {
                    if let Entry::Submitted { result, .. } = entry {
                        result.push(format!("The Session could not be recorded: {why}"));
                    }
                }
            }
        }
    }

    /// With no Turn running and no panel open, the end of a background command the Actions
    /// started draws its summary as a row of its own and sends its notification as the next
    /// prompt, on its own (fixtures/authorization/bash-failures-120x40.json and
    /// bash-process-control-120x40.json, the wait for the command's end): '● Background command
    /// "{description}" completed (exit code 0)', then the reply and the completion row. The
    /// journal records the notification as the prompt, which a reopened transcript shows as that
    /// row. Without a Model, or with a journal that cannot record it, only the row is drawn.
    /// Reports whether it drew a row.
    fn notify(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if self.panel.is_some() && !matches!(self.panel, Some(Panel::Background(_))) {
            return false;
        }
        let Some((actions, _)) = &self.actions else {
            return false;
        };
        let batch = match actions.try_lock() {
            Ok(mut actions) => actions.notification_batch(),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().notification_batch(),
            Err(TryLockError::WouldBlock) => return false,
        };
        let Some(first) = batch.first() else {
            return false;
        };
        let actions = Some((actions.clone(), self.turn_hooks()));
        self.panel = None;
        self.shells_changed(transcript);
        let at = transcript.len();
        for ended in &batch {
            let mut summary = format!("● {}", web_permission_text(&ended.summary, false));
            if ended.ended.launched.is_some() && self.agents.enabled() {
                summary.push_str(&format!(
                    " · {}",
                    duration(ended.ended.shell.started.elapsed())
                ));
                self.agents.finished.push(ended.ended.clone());
            }
            transcript.push(Entry::Row(summary));
        }
        self.placeholder = None;
        let recorded = if batch.len() == 1 {
            Message::User(first.prompt.clone())
        } else {
            Message::UserBlocks(
                batch
                    .iter()
                    .map(|n| Content::Text(n.prompt.clone()))
                    .collect(),
            )
        };
        let outgoing = match &recorded {
            Message::User(prompt) => self.chat.submit(prompt),
            _ => self
                .chat
                .submit_message(recorded.clone(), &Mentioned::default()),
        };
        let Ok(outgoing) = outgoing else {
            return true;
        };
        let journal = self.journal.clone();
        self.points.push(Point {
            line: first.prompt.clone(),
            sent: now,
            history: Some(self.chat.history().len()),
            transcript: at,
            index: self.prompts,
        });
        self.prompts += 1;
        self.running = Some(start(
            outgoing,
            None,
            (recorded, self.mode()),
            Vec::new(),
            actions,
            journal,
            now,
        ));
        true
    }

    fn drop_failed_point(&mut self) {
        if let Some(point) = self.points.pop_if(|point| point.index + 1 == self.prompts) {
            self.omitted.push(point.index);
        }
    }

    /// How many background commands the Actions are running: while a Turn's thread
    /// holds the Actions it is not known, and the shell looks again.
    fn background_count(&self) -> Option<usize> {
        let Some((actions, _)) = &self.actions else {
            return Some(0);
        };
        match actions.try_lock() {
            Ok(actions) => Some(actions.shell_count()),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner().shell_count()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// Whether a background command's notification is still to come: a command the Actions
    /// run, or one that ended with its notification queued ([`tools::Actions::running`]). While a
    /// Turn's thread holds the Actions it is not known, and the shell looks again.
    fn notification_pending(&self) -> Option<bool> {
        let Some((actions, _)) = &self.actions else {
            return Some(false);
        };
        match actions.try_lock() {
            Ok(actions) => Some(actions.running()),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner().running()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// background/shell-turn-footer-120x40.json leaves a draft during a Turn
    /// unmeasured. Keep the mode alone there.
    pub fn shell_footer(&self, empty: bool, width: usize) -> String {
        let mut row = view::MANUAL_MODE.to_owned();
        if self.busy() && !empty {
            return row;
        }
        if let Some(footer) = self.agents.footer(&row, empty, self.busy(), width) {
            return footer;
        }
        let count = self.background_count().unwrap_or(self.footer_shells.len());
        if count > 0 {
            let noun = if count == 1 { "shell" } else { "shells" };
            row.push_str(&format!(" · {count} {noun}"));
        }
        if self.busy() {
            row.push_str(" · esc to interrupt");
        } else if empty && count == 0 {
            row.push_str(" · ? for shortcuts");
        }
        if empty && count > 0 {
            row.push_str(if self.shell_focus {
                super::background_panel::FOCUSED
            } else {
                " · ↓ to manage"
            });
        }
        row
    }

    /// Stop worker appends before signalling cancellation. The initial
    /// prompt has a separate acknowledgement and precedes any new records.
    fn stop_turn(
        &mut self,
        stop: Stop,
        transcript: &mut [Entry],
    ) -> Option<(Running, Vec<Message>)> {
        let running = self.running.as_mut()?;
        running.cancel.close_results();
        let saved = running.close_log();
        if running.stopping.is_none() {
            running.interrupt.set();
            running.cancel.cancel();
        }
        let result = match running.first.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => {
                running.stopping.get_or_insert(stop);
                return None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                Err(PromptFailure::Journal("Turn ended before recording".into()))
            }
            Some(Ok(result)) => result,
            None => Ok(()),
        };
        if let Err(why) = result {
            self.unrecorded(&why, transcript);
            self.queue_paused = true;
            return None;
        }
        let mut running = self.running.take().unwrap();
        self.track_interrupted(running.worker.take().unwrap());
        Some((running, saved))
    }

    fn record_interruption(
        &mut self,
        saved: &mut Vec<Message>,
        message: Message,
        queued_refusal: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        let recorded = if queued_refusal {
            self.try_record(Recorder::queued_refusal)
        } else {
            self.try_record(|journal| journal.message(&message))
        };
        if let Err(why) = recorded {
            journal::discard_unanswered(saved);
            self.queue_paused = true;
            transcript.push(Entry::Notice(format!(
                "The Session could not be recorded: {why}"
            )));
            return false;
        }
        journal::push_message(saved, message);
        true
    }

    fn record_tool_interruption(
        &mut self,
        saved: &mut Vec<Message>,
        mut tail: Vec<Content>,
        waiting: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        // Without a waiting prompt each result has its own record, followed
        // by any amendment and a separate marker.
        if !waiting {
            for blocks in tail.split_inclusive(|b| matches!(b, Content::ToolResult(_))) {
                let result = Message::UserBlocks(blocks.to_vec());
                if !self.record_interruption(saved, result, false, transcript) {
                    return false;
                }
            }
            tail.clear();
        }
        // A reopened Session sends the saved marker as is (evidence
        // 3cc1f419-b4cc-491a-b920-69a12d728110, fixtures/sessions/esc-interrupt-resume-120x40.json).
        // A running rejection with a waiting prompt shares the marker's
        // record. At a permission question the result was already recorded.
        let queued_refusal = waiting
            && tail.is_empty()
            && matches!(saved.as_slice(), [.., reply, Message::UserBlocks(results)]
                if single_bash(reply) && matches!(results.first(), Some(Content::ToolResult(r))
                    if r.outcome == Outcome::NotRun && r.content == REJECTED));
        tail.push(Content::Text(INTERRUPTED.into()));
        if !self.record_interruption(saved, Message::UserBlocks(tail), queued_refusal, transcript) {
            return false;
        }
        // Only the live marker gets the LF (fixtures/terminal/esc-during-tool-call-120x40.json).
        if let Some(Message::UserBlocks(blocks)) = saved.last_mut() {
            if let Some(Content::Text(marker)) = blocks.last_mut() {
                marker.push('\n');
            }
        }
        true
    }

    fn finish_interruption(
        &mut self,
        mut running: Running,
        mut saved: Vec<Message>,
        marker: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        // close_results guarantees that every committed result has already
        // queued its Answered event. Never wait for another worker event.
        while let Ok(event) = running.events.try_recv() {
            if let Event::Stopped(left) = event {
                background::stopped(
                    &mut self.panel,
                    &mut self.footer_shells,
                    &mut self.shell_focus,
                    left,
                    transcript,
                );
                continue;
            }
            running.tool_event(
                event,
                Instant::now(),
                CallContext {
                    model: self.chat.model_id(),
                    places: self.places.as_ref(),
                    mode: self.mode(),
                    mcp: &self.mcp,
                },
                transcript,
                &mut self.usage,
            );
        }
        running.collapse_call(transcript);
        running.end_block(transcript);
        // A streamed prefix can follow earlier, already recorded replies.
        let mut partial = running.reply.as_str();
        for message in &saved {
            if let Message::AssistantBlocks(blocks) = message {
                for block in blocks {
                    if let Content::Text(text) = block {
                        if !is_blank(text) {
                            partial = partial.strip_prefix(text).unwrap_or_default();
                        }
                    }
                }
            }
        }
        let partial = partial.to_owned();
        let mut additions = Vec::new();
        // Replacement can beat End after the worker recorded a rejection and
        // its cancelled siblings. They get no separate tool marker here.
        if let Some(Message::UserBlocks(blocks)) = saved.last() {
            for call in running.call.iter().chain(&running.pending) {
                if call.tool == tools::plan::ENTER.name
                    && blocks.iter().any(|block| {
                        matches!(block, Content::ToolResult(r) if r.tool_use_id == call.id
                            && matches!(r.content.as_str(), REJECTED | tools::CANCELLED))
                    })
                {
                    transcript.push(entry_rows(Entering::Interrupted));
                }
            }
        }
        let unanswered = journal::unanswered(&saved);
        let tool = marker
            && running.call.as_ref().is_some_and(|call| {
                call.phase == Phase::Running && unanswered.first().is_some_and(|c| c.id == call.id)
            });
        let mut results: Vec<_> = unanswered
            .into_iter()
            .enumerate()
            .map(|(i, call)| {
                // A queued prompt can close the log before the worker receives Yes.
                // If the worker recorded it, it is no longer among the unanswered calls.
                if running.entered_plan() == Some(call.id.as_str()) {
                    transcript.push(entry_rows(Entering::Entered));
                    let entered = ToolResult::ran(&call.id, tools::plan::ENTERED, None);
                    return Content::ToolResult(entered);
                }
                let reason = if i == 0 { REJECTED } else { tools::CANCELLED };
                if call.name == tools::plan::ENTER.name {
                    let entering = if tool && i == 0 {
                        Entering::Declined
                    } else {
                        Entering::Interrupted
                    };
                    transcript.push(entry_rows(entering));
                } else if tool && i == 0 {
                    running.answered(
                        &call.id,
                        &Report::Rejected,
                        (REJECTED, false),
                        true,
                        transcript,
                        &mut self.usage,
                    );
                } else if i != 0 || call.name != "ToolSearch" {
                    let mut shown = Call::streaming(call.name.clone(), Instant::now(), &self.mcp);
                    shown.describe(call, self.places.as_ref(), self.mode());
                    transcript.push(Entry::Rows(shown.not_run()));
                }
                Content::ToolResult(ToolResult::not_run(&call.id, reason))
            })
            .collect();
        if !results.is_empty() {
            results.append(
                &mut running
                    .log
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .reminders,
            );
            if tool {
                if !self.record_tool_interruption(&mut saved, results, false, transcript) {
                    self.chat.finish_with(saved);
                    return false;
                }
            } else {
                additions.push(Message::UserBlocks(results));
            }
        }
        let log = running.log.lock().unwrap_or_else(|p| p.into_inner());
        if !log.directories.is_empty() {
            additions.push(Message::System(tools::directories_added(&log.directories)));
        }
        drop(log);
        if !partial.is_empty() {
            additions.push(Message::AssistantBlocks(vec![Content::Text(partial)]));
        }
        if marker && !tool {
            additions.push(Message::UserBlocks(vec![Content::Text(
                USER_INTERRUPT.into(),
            )]));
        }
        for message in additions {
            if !self.record_interruption(&mut saved, message, false, transcript) {
                self.chat.finish_with(saved);
                return false;
            }
        }
        self.chat.finish_with(saved);
        if marker && !tool {
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        true
    }

    pub fn send_now(
        &mut self,
        queue: &mut super::Queue,
        interrupted: bool,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let Some((running, saved)) = self.stop_turn(Stop::Replace { interrupted }, transcript)
        else {
            return;
        };
        if interrupted {
            let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
            for reply in log.completed.drain(..) {
                self.usage.add(reply);
            }
        }
        if !self.finish_interruption(running, saved, false, transcript) {
            return;
        }
        let prompts = super::waiting_prompts(queue);
        self.submit_message(
            Submission {
                draft: Draft::join(&prompts),
                request: replacement(
                    &prompts.iter().map(Draft::request).collect::<Vec<_>>(),
                    interrupted,
                ),
                recorded: replacement(
                    &prompts.iter().map(Draft::text).collect::<Vec<_>>(),
                    interrupted,
                ),
            },
            None,
            now,
            transcript,
        );
        self.accept_waiting(queue, prompts.len(), interrupted, transcript);
    }

    /// Wait for the prompt write only for a queued handoff. A fresh
    /// submission still draws immediately, even on a slow disk.
    pub fn accept_waiting(
        &mut self,
        queue: &mut super::Queue,
        count: usize,
        interrupted: bool,
        transcript: &mut Vec<Entry>,
    ) {
        if let Some(Panel::Transfer { waiting, .. }) = &mut self.panel {
            *waiting = Some((count, interrupted));
            return;
        }
        let Some(running) = self.running.as_mut() else {
            self.queue_paused = true;
            return;
        };
        if let Err(why) = running.recorded() {
            self.unrecorded(&why, transcript);
            match why {
                PromptFailure::Blocked(_) => {
                    queue.drain(..count);
                    return;
                }
                PromptFailure::Journal(why) => {
                    transcript.pop();
                    transcript.push(Entry::Notice(format!(
                        "The Session could not be recorded: {why}"
                    )));
                }
            }
            self.queue_paused = true;
            return;
        }
        running.delivered = true;
        let prompts = queue.drain(..count);
        if !interrupted && count == 1 {
            return;
        }
        transcript.pop();
        if interrupted {
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        transcript.extend(prompts.map(|effect| {
            let super::Effect::Submit(line) = effect else {
                unreachable!("only leading prompts")
            };
            Entry::Submitted {
                line: line.echo(),
                result: Vec::new(),
            }
        }));
    }

    /// Esc while a Turn runs and nothing of its reply has arrived, before its first event or
    /// during a wait before a retry: the Turn is withdrawn. Its thread stops, sending nothing
    /// more; its prompt leaves the transcript and the Session, and is returned to go back to the
    /// composer; no interruption row is drawn (fixtures/terminal/esc-before-first-event-120x40.json,
    /// esc-during-retry-wait-120x40.json, esc-during-401-retry-120x40.json and
    /// esc-during-first-and-second-401-wait-120x40.json; ADR 0009). `None` once reply content has
    /// arrived, for a Turn a background command's end started, or with no Turn running.
    pub fn withdraw(&mut self, transcript: &mut Vec<Entry>) -> Option<(Draft, Option<Invocation>)> {
        if let Some(op) = self.operation.take() {
            op.interrupt.set();
            self.track_interrupted(op.worker);
            let message = self.operation_failure(&op.line, "Operation cancelled.");
            transcript.push(Entry::Submitted {
                line: op.line,
                result: vec![message],
            });
            return None;
        }
        let (running, saved) = self.stop_turn(Stop::Withdraw, transcript)?;
        // Plan instructions and exits travel with the prompt, before any reply.
        if running.delivered
            || saved
                .iter()
                .any(|m| !tools::plan::is_reminder(m) && !tools::plan::is_exit(m))
            || running.received > 0
            || !running.block.is_empty()
            || !running.reply.is_empty()
        {
            self.finish_interruption(running, saved, true, transcript);
            return None;
        }
        self.chat.fail();
        // stop_turn acknowledged the prompt and fenced further worker writes.
        // Leave its row on disk, but reuse its parent and checkpoint index.
        let index = self.prompts - 1;
        if self.journal.as_ref().is_none_or(|journal| {
            journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .withdraw(index)
        }) {
            self.prompts = index;
            self.points.pop();
        } else {
            self.drop_failed_point();
        }
        if let Some(at) = transcript
            .iter()
            .rposition(|entry| matches!(entry, Entry::Submitted { .. }))
        {
            transcript.remove(at);
        }
        let invocation = running.invocation;
        running.prompt.map(|prompt| (prompt, invocation))
    }

    /// While the first write is pending, keep the Turn busy and ignore its
    /// event channel. A cancelled worker can disconnect before the next poll.
    pub(super) fn poll_stop(
        &mut self,
        now: Instant,
        transcript: &mut Vec<Entry>,
        queue: &mut super::Queue,
        composer: &mut super::Composer,
    ) -> Option<bool> {
        match self.running.as_ref()?.stopping? {
            Stop::Withdraw => {
                if let Some((draft, invocation)) = self.withdraw(transcript) {
                    composer.restore(draft, invocation.map(|invocation| invocation.command));
                }
            }
            Stop::Replace { interrupted } => self.send_now(queue, interrupted, now, transcript),
        }
        Some(!self.stopping())
    }

    pub(super) fn stopping(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.stopping.is_some())
    }

    /// The composer's placeholder after a Turn that failed: what to do before sending again.
    pub fn placeholder(&self) -> Option<&'static str> {
        self.placeholder
    }

    /// Takes the events the running Turn's thread sent: a text block's end adds the reply, unless
    /// it holds only whitespace, and the Turn's end adds the completion row. A reply with no
    /// visible output draws nothing while its follow-up runs (ADR 0039,
    /// fixtures/terminal/no-content-block-120x40.json). A permission prompt that waited for a
    /// panel opens once no panel is open. With no Turn running, a background command that ended
    /// starts one ([`Conversation::notify`]).
    pub fn poll(
        &mut self,
        now: Instant,
        transcript: &mut Vec<Entry>,
        queue: &mut super::Queue,
        input_pending: bool,
    ) -> bool {
        if let Some((client, notices)) = self
            .mcp_startup
            .as_mut()
            .and_then(|(startup, _)| startup.poll())
        {
            let (_, records) = self.mcp_startup.take().unwrap();
            self.started_servers = client.started_servers();
            let (actions, _) = self.actions.as_ref().expect("shell actions");
            let mut shared = actions.lock().unwrap();
            shared.set_mcp(client);
            if !records.is_empty() {
                shared.restore_tools(&records);
            }
            self.mcp = McpTool::inventory(shared.servers(), &shared.places());
            transcript.extend(
                notices
                    .into_iter()
                    .map(|notice| Entry::Notice(web_permission_text(&notice, false).into_owned())),
            );
        }
        if let Some(Panel::Mcp(panel)) = &mut self.panel {
            if let Some(message) = panel.poll(&mut self.started_servers) {
                self.panel = None;
                self.context_notice("/mcp".into(), message, transcript);
            }
        }
        // A key already read belongs to the browser wait. Let Esc drop even
        // a queued success before the next idle poll can commit it.
        if !input_pending || !matches!(self.panel, Some(Panel::Connect(_))) {
            self.poll_operation(transcript);
        }
        self.show_waiting_prompt();
        self.refresh_background(now);
        let mut took = self.poll_catalogs();
        took |= self.poll_agents(transcript);
        if let Some(Panel::Connect(panel)) = &mut self.panel {
            took |= panel.poll();
        }
        if let Some(Panel::Switch(switch)) = &mut self.panel {
            if switch.cancel.is_some_and(|(_, until)| until <= now) {
                switch.cancel = None;
                took = true;
            }
        }
        if let Some(Panel::Accounts(panel)) = &mut self.panel {
            took |= panel.poll();
        }
        if let Some(Panel::Status {
            first_frame: Some(_),
            plans,
            picker,
            ..
        }) = &mut self.panel
        {
            if self
                .redemption
                .as_ref()
                .is_some_and(|worker| worker.is_finished())
            {
                self.redemption = None;
                took = true;
            }
            for plan in plans {
                let redeeming = plan.redeeming;
                took |= plan.poll();
                if redeeming && !plan.redeeming {
                    *picker = None;
                }
            }
        }
        let Some(running) = &mut self.running else {
            return self.notify(now, transcript) || took;
        };
        #[cfg(test)]
        let now = running.fixed_now.unwrap_or(now);
        let mut launched = None;
        let (ended, request_failed) = loop {
            let next = match running.handoff.take() {
                Some(reply) => Ok(Event::TakePrompts(reply)),
                None => running.events.try_recv(),
            };
            let event = match next {
                Ok(event) => {
                    took = true;
                    event
                }
                Err(TryRecvError::Empty) => return took,
                Err(TryRecvError::Disconnected) => {
                    break (
                        Err(TurnError::Failed("the request ended unexpectedly".into())),
                        false,
                    )
                }
            };
            match event {
                Event::Delta(Delta::BlockStart { thinking: true }) => {
                    running.thinking = Some(Thinking {
                        text: String::new(),
                        started: now,
                        stopped: None,
                    });
                }
                Event::Delta(Delta::BlockStart { thinking: false }) => {
                    if let Some(thinking) = &running.thinking {
                        let took = now.saturating_duration_since(thinking.started);
                        running.thought.get_or_insert((now, took));
                    }
                }
                Event::Delta(Delta::Thinking(text)) => {
                    running.received += text.chars().count();
                    if let Some(thinking) = &mut running.thinking {
                        thinking.text.push_str(&text);
                    }
                }
                Event::Delta(Delta::Text(text)) => {
                    running.received += text.chars().count();
                    running.block.push_str(&text);
                }
                Event::Delta(Delta::BlockEnd) => match &mut running.thinking {
                    Some(thinking) if thinking.stopped.is_none() => {
                        thinking.stopped = Some(now.saturating_duration_since(running.started));
                    }
                    _ => {
                        running.collapse_call(transcript);
                        running.end_block(transcript);
                    }
                },
                Event::Delta(Delta::Retry(retrying)) => {
                    running.wait = Some(Wait::new(&retrying, now));
                }
                Event::Delta(Delta::AccountRefused(line)) => transcript.push(Entry::Notice(line)),
                Event::Delta(Delta::Resent) => running.wait = None,
                Event::Collect(_) | Event::Plan(..) | Event::Ask(..)
                    if running.cancel.stopped() =>
                {
                    // Dropping the reply sender answers No.
                    continue;
                }
                Event::Collect(dialog) => match self.panel.is_some() {
                    true => running.waiting = Some(Panel::Collect(dialog)),
                    false => self.panel = Some(Panel::Collect(dialog)),
                },
                Event::Plan(approval, reply) => {
                    if approval.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    let mut dialog = PlanDialog::new(approval, self.places.as_ref(), reply);
                    dialog.bypass = tools::judged(&self.judgement).policy.bypass_available;
                    match self.panel.is_some() {
                        true => running.waiting = Some(Panel::Plan(dialog)),
                        false => self.panel = Some(Panel::Plan(dialog)),
                    }
                }
                Event::Ask(call, question, reply) => {
                    if question.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    let child = tools::judged(&self.judgement).active_agent.is_some();
                    if !child && running.select(&call.id, transcript).is_none() {
                        running.show(
                            Call::streaming(call.name.clone(), now, &self.mcp),
                            transcript,
                        );
                    }
                    let file =
                        from_root(call.file_path().unwrap_or_default(), self.places.as_ref());
                    let hunks = preview_hunks(&call, question.change.as_ref());
                    // The call's rows after the answer reuse the diff rather than work it out
                    // again.
                    let mut search = None;
                    if let Some(shown) = running.call.as_mut().filter(|_| !child) {
                        shown.describe(
                            &call,
                            self.places.as_ref(),
                            tools::judged(&self.judgement).shell_mode(),
                        );
                        shown.phase = Phase::Asking;
                        shown.change.clone_from(&question.change);
                        shown.hunks.clone_from(&hunks);
                        if matches!(question.ask, Ask::Read(_)) {
                            search = shown
                                .pattern
                                .as_deref()
                                .map(|pattern| search_summary(&call, pattern));
                        } else {
                            shown.pattern = None;
                        }
                    }
                    let prompt = Box::new(Prompt {
                        mcp: self.mcp.get(&call.name).cloned(),
                        call,
                        search,
                        question,
                        file,
                        hunks,
                        focus: 0,
                        past: 0,
                        drawn: false,
                        description_expanded: false,
                        amend: [None, None],
                        reply,
                    });
                    // A panel the user opened during the Turn, such as /login's, keeps what was
                    // typed into it and the keys meant for it; the prompt waits for it to close.
                    match self.panel.is_some() {
                        true => running.waiting = Some(Panel::Permission(prompt)),
                        false => self.panel = Some(Panel::Permission(prompt)),
                    }
                }
                Event::TakePrompts(reply) if input_pending => {
                    running.handoff = Some(reply);
                    return true;
                }
                Event::TakePrompts(reply) => {
                    if running.cancel.stopped() {
                        let _ = reply.send(Ok(Vec::new()));
                        continue;
                    }
                    let mut prompts = super::waiting_prompts(queue);
                    if let Some(limit) = &mut running.before_command {
                        prompts.truncate(std::mem::take(limit));
                    }
                    let mut notes = Vec::new();
                    if let Some(hooks) = &self.hooks {
                        // The worker waits for this batch. Check only the human prompts,
                        // before wrapping them with the tool results or journaling them.
                        let mut blocked = Vec::new();
                        prompts.retain(|draft| {
                            let path = self.journal.as_ref().and_then(transcript_path);
                            let turn = hooks.turn(path, None);
                            let mode = tools::judged(&self.judgement).shell_mode();
                            match turn.submit(
                                &draft.request(),
                                mode,
                                &running.interrupt,
                                &mut |s| {
                                    transcript.push(Entry::Notice(s));
                                },
                            ) {
                                Ok(context) => {
                                    notes.push(context);
                                    true
                                }
                                Err(reason) => {
                                    transcript.push(Entry::Notice(reason));
                                    queue.remove(notes.len());
                                    blocked.push(draft.clone());
                                    false
                                }
                            }
                        });
                        if !blocked.is_empty() {
                            self.blocked_draft = Some(Draft::join(&blocked));
                        }
                    }
                    if prompts.is_empty() {
                        let _ = reply.send(Ok(Vec::new()));
                        continue;
                    }
                    let blocks = tools::waiting_blocks(
                        &prompts.iter().map(Draft::request).collect::<Vec<_>>(),
                    );
                    let recorded =
                        tools::waiting_blocks(&prompts.iter().map(Draft::text).collect::<Vec<_>>());
                    let written = running
                        .log
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .append(self.journal.as_ref(), &Message::UserBlocks(recorded), None);
                    if let Err(why) = written {
                        self.queue_paused = true;
                        let _ =
                            reply.send(Err(format!("the Session could not be recorded: {why}")));
                        continue;
                    }
                    // The worker waits in recv until this handoff. No key can
                    // recall or replace this batch between append and send.
                    let mut notes = notes.into_iter();
                    let batch = blocks.into_iter().map(|block| tools::WaitingPrompt {
                        block,
                        notes: notes.next().unwrap_or_default(),
                    });
                    if reply.send(Ok(batch.collect())).is_ok() {
                        queue.drain(..prompts.len());
                        running.collapse_call(transcript);
                        transcript.extend(prompts.into_iter().map(|line| Entry::Submitted {
                            line: line.echo(),
                            result: Vec::new(),
                        }));
                    }
                }
                Event::Unrecorded(why) => {
                    self.unrecorded(&why, transcript);
                    return true;
                }
                Event::Stopped(left) => background::stopped(
                    &mut self.panel,
                    &mut self.footer_shells,
                    &mut self.shell_focus,
                    left,
                    transcript,
                ),
                Event::End {
                    launch,
                    result,
                    request_failed,
                } => {
                    launched = launch;
                    break (result, request_failed);
                }
                event => running.tool_event(
                    event,
                    now,
                    CallContext {
                        model: self.chat.model_id(),
                        places: self.places.as_ref(),
                        mode: tools::judged(&self.judgement).shell_mode(),
                        mcp: &self.mcp,
                    },
                    transcript,
                    &mut self.usage,
                ),
            }
        };
        // A Turn stopped at a call the user refused or interrupted shows the call's rows only.
        let stopped = matches!(&ended, Ok(Some(turn)) if turn.stopped);
        if let Ok(Some(turn)) = &ended {
            self.usage.add(ReplyUsage::from(&turn.reply));
            self.usage.cached = self
                .chat
                .active()
                .filter(|model| {
                    model.provider == "anthropic" && turn.reply.usage.output_tokens > 0 && !stopped
                })
                .map(|model| (model.clone(), turn.reply.timeline.finished));
        }
        if ended.is_ok() && !stopped {
            running.collapse_call(transcript);
            running.end_block(transcript);
        }
        let mut omitted = false;
        if ended.is_err() {
            let mut saved = running.close_log();
            if !saved.is_empty() {
                running.collapse_call(transcript);
                journal::discard_unanswered(&mut saved);
            }
            if request_failed {
                self.chat.retain_failed_turn(saved);
            } else if !saved.is_empty() {
                self.chat.finish_with(saved);
            } else {
                self.chat.fail();
                omitted = true;
            }
        }
        let (deferred_call, deferred_directories) = if stopped {
            let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
            (log.deferred_call.take(), !log.directories.is_empty())
        } else {
            (None, false)
        };
        let waiting = queue
            .iter()
            .any(|effect| matches!(effect, super::Effect::Submit(_)));
        if stopped {
            if let Some(call) = running
                .call
                .as_ref()
                .filter(|c| c.tool == tools::plan::ENTER.name)
            {
                let entering = if waiting && deferred_call.as_ref() == Some(&call.id) {
                    Entering::Interrupted
                } else {
                    Entering::Declined
                };
                transcript.push(entry_rows(entering));
            }
            // Later cancellations have no Answered event.
            for call in &running.pending {
                transcript.push(if call.tool == tools::plan::ENTER.name {
                    entry_rows(Entering::Interrupted)
                } else {
                    Entry::Rows(call.not_run())
                });
            }
        }
        if stopped && running.cancel.stopped() && deferred_call.is_none() {
            running.collapse_call(transcript);
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        let reply = std::mem::take(&mut running.reply);
        let elapsed = now.saturating_duration_since(running.started);
        self.running = None;
        if let Some(outgoing) = launched {
            self.launch_agents(outgoing, transcript);
        }
        if omitted {
            self.drop_failed_point();
        }
        // A finished Turn's completion row, which the journal keeps for a reopened transcript.
        let worked = |conversation: &Conversation| {
            let clock = process::clock();
            let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
            conversation.record(|journal| journal.ended(elapsed_ms, &clock));
            if let Some(waiting) = conversation.agents.waiting() {
                return Entry::Row(waiting);
            }
            let mut row = worked_row(elapsed, &clock);
            if conversation.background_count() == Some(1) {
                row.push_str(STILL_RUNNING);
            }
            Entry::Row(row)
        };
        match ended {
            // The interruption follows the rejection in the history, and the next prompt joins
            // them (fixtures/terminal/esc-during-tool-call-120x40.json). No completion is
            // recorded for an interrupted Turn (fixtures/sessions/esc-interrupt-resume-120x40.json).
            Ok(Some(turn)) if turn.stopped => {
                let mut messages = turn.messages;
                if let Some(at) = messages
                    .iter()
                    .rposition(|m| matches!(m, Message::UserBlocks(_)))
                {
                    let mut updates = messages.split_off(at + 1);
                    let mut tail = Vec::new();
                    if let (Some(id), Message::UserBlocks(blocks)) =
                        (deferred_call, &mut messages[at])
                    {
                        if let Some(i) = blocks.iter().position(
                            |b| matches!(b, Content::ToolResult(r) if r.tool_use_id == id),
                        ) {
                            tail = blocks.split_off(i);
                            if blocks.is_empty() {
                                messages.pop();
                            }
                        }
                    }
                    if turn.plan_rejected {
                        let marker =
                            Message::UserBlocks(vec![Content::Text(INTERRUPTED.to_owned())]);
                        self.record(|journal| journal.append(Record::PlanInterruption(marker)));
                        journal::push_message(
                            &mut messages,
                            Message::UserBlocks(vec![Content::Text(format!("{INTERRUPTED}\n"))]),
                        );
                    } else if !self.record_tool_interruption(
                        &mut messages,
                        tail,
                        waiting,
                        transcript,
                    ) {
                        self.queue_paused = waiting;
                    }
                    let directories = deferred_directories.then(|| updates.pop()).flatten();
                    messages.extend(updates);
                    if let Some(update) = directories {
                        self.record_interruption(&mut messages, update, false, transcript);
                    }
                }
                self.chat.finish_with(messages);
            }
            // Text-only turns can also carry a plan reminder or an exit.
            Ok(Some(turn))
                if turn
                    .messages
                    .iter()
                    .any(|m| matches!(m, Message::UserBlocks(_) | Message::System(_))) =>
            {
                self.chat.finish_with(turn.messages);
                transcript.push(worked(self));
            }
            Ok(_) => {
                self.chat.finish(&reply);
                transcript.push(worked(self));
            }
            Err(error) => {
                let (status, kind) = match &error {
                    TurnError::Answered(a) | TurnError::Overloaded(a) => {
                        (Some(a.status), a.kind.clone())
                    }
                    _ => (None, None),
                };
                let reason = failure::reason(&error);
                let text = match error {
                    TurnError::Answered(_)
                    | TurnError::Overloaded(_)
                    | TurnError::Unreachable(_)
                    | TurnError::StreamStopped { partial: None, .. }
                    | TurnError::Cut => reason.into_owned(),
                    _ => format!("  ⎿ \u{a0}{reason}"),
                };
                if request_failed {
                    self.record(|journal| {
                        journal.append(Record::TurnError {
                            text: text.clone(),
                            status,
                            kind,
                        })
                    });
                }
                show_error(transcript, status, text);
                self.placeholder = match &error {
                    TurnError::Answered(answer) if answer.status == 401 => Some(FIX_KEY),
                    TurnError::Answered(answer) if !resend_may_cure(answer) => None,
                    TurnError::Answered(_)
                    | TurnError::Overloaded(_)
                    | TurnError::Unreachable(_)
                    | TurnError::StreamStopped { partial: None, .. }
                    | TurnError::Cut => Some(RESEND),
                    _ => None,
                };
            }
        }
        took
    }

    /// When the shell next looks for a running Turn's events, or for the end of a background
    /// command that runs, or for a queued notification to start its Turn.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        if let Some(Panel::Plan(dialog)) = &self.panel {
            if let Some(until) = dialog.editor_deadline().filter(|until| *until > now) {
                return Some(until.min(now + POLL));
            }
        }
        if matches!(&self.panel, Some(Panel::Switch(s)) if s.cancel.is_some())
            || self.picker.reloading()
            || self.mcp_startup.is_some()
            || self.notification_pending() != Some(false)
        {
            return Some(now + POLL);
        }
        if self.busy()
            || matches!(&self.panel, Some(Panel::Accounts(panel)) if panel.checking())
            || matches!(&self.panel, Some(Panel::Status { plans, .. })
                if self.redemption.is_some() || plans.iter().any(|plan| plan.pending.is_some()))
        {
            return Some(now + POLL);
        }
        self.usage.dismissed_until.filter(|until| *until > now)
    }

    /// Whether each Provider has a credential, saved or from the environment.
    #[cfg(test)]
    pub fn access_sources(&self) -> Vec<bool> {
        self.chat
            .access()
            .iter()
            .map(|access| matches!(access.source, Ok(Some(_))))
            .collect()
    }

    /// The effort notice for the Active Model: none when it has no effort levels or no level
    /// chosen (the session choice, the saved level or the listing default), else its current
    /// level.
    pub(super) fn effort_notice(&self) -> Option<String> {
        if self.chat.is_combo() {
            return None;
        }
        let model = self.chat.active()?;
        if self
            .effort
            .levels(&model.provider, &model.id)
            .choices
            .is_empty()
        {
            return None;
        }
        let level = self.effort.level(&model.provider, &model.id).ok()??;
        Some(super::model_picker::notice(&level))
    }

    /// Header row 2's label for the Session's Model.
    pub fn model_label(&self) -> Option<String> {
        let id = self.chat.model_id()?;
        let billing = self.chat.billing().map(view::billing).unwrap_or_default();
        if let Some(level) = self
            .chat
            .active()
            .filter(|_| !self.chat.is_combo())
            .and_then(|model| {
                self.effort
                    .selected(&model.provider, id)
                    .or_else(|| self.effort.saved(&model.provider, id))
            })
        {
            return Some(view::model_label(
                &format!("{id} with {level} effort"),
                billing,
            ));
        }
        Some(view::model_label(id, billing))
    }

    /// The notice under the header.
    pub fn startup(&self) -> Option<String> {
        self.origin.as_ref().map(|(_, text)| text.clone())
    }

    pub fn detailed(&self) -> bool {
        self.detailed
    }

    /// The spinner row of a running Turn at `now`: the frame and verb, and from the first reply
    /// text on the elapsed time and the received text's length divided by four and rounded.
    /// Before any reply text, the elapsed time alone once [`TIMER`] has passed.
    pub fn spinner(&self, now: Instant) -> Option<String> {
        if let Some(op) = &self.operation {
            return Some(op.status.clone());
        }
        let running = self.running.as_ref()?;
        #[cfg(test)]
        let now = running.fixed_now.unwrap_or(now);
        // During a wait before a retry, the retry row takes the spinner's place.
        if let Some(wait) = &running.wait {
            return Some(wait.row(now));
        }
        let elapsed = now.saturating_duration_since(running.started);
        let frame = (elapsed.as_millis() / SPIN.as_millis()) as usize % SPINNER.len();
        let mut row = format!("{} Working…", SPINNER[frame]);
        // From a thinking block's start until the next block starts, the spinner says it is
        // thinking; then, for a moment, how long the thinking took, in whole seconds rounded.
        let note = match (&running.thinking, running.thought) {
            (Some(_), None) => " · thinking".to_owned(),
            (_, Some((next, took))) if now < next + THOUGHT_NOTE => {
                let rounded = Duration::from_secs((took.as_millis() as u64 + 500) / 1000);
                format!(" · thought for {}", duration(rounded))
            }
            _ => String::new(),
        };
        if running.received > 0 {
            let tokens = (running.received + 2) / 4;
            row.push_str(&format!(
                " ({} · ↓ {tokens} tokens{note})",
                duration(elapsed)
            ));
        } else if !note.is_empty() || elapsed > TIMER {
            row.push_str(&format!(" ({}{note})", duration(elapsed)));
        }
        Some(row)
    }

    /// The running Turn's thinking group on a screen `width` columns wide at `now`, once its
    /// block has stopped and until the text block after it stops: its first two cells blinking,
    /// the Turn's elapsed time when the block stopped, and the thinking text under it
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json; evidence
    /// 84d6d299-1239-40a5-8921-59d29076ec92, think120).
    pub fn group(&self, now: Instant, width: usize) -> Option<Vec<String>> {
        if self.usage_open() {
            return self.spinner(now).map(|row| vec![row]);
        }
        let running = self.running.as_ref()?;
        let Some(thinking) = running.thinking.as_ref() else {
            return running
                .call
                .as_ref()
                .or_else(|| running.pending.last())
                .filter(|call| {
                    !matches!(
                        call.tool.as_str(),
                        "ToolSearch" | "AskUserQuestion" | "ExitPlanMode" | "EnterPlanMode"
                    )
                })
                .map(|call| {
                    let mut writes = running
                        .pending
                        .iter()
                        .filter(|c| c.tool == "Write")
                        .peekable();
                    let batch = matches!(
                        (call.phase, call.tool.as_str()),
                        (Phase::Asking, "Write") | (Phase::Running, "Bash")
                    ) && writes.peek().is_some();
                    let mut rows = call.rows(now, &running.cancel, width, batch);
                    if batch {
                        // The move shortcut belongs below the whole group.
                        let hint = rows.pop_if(|row| row == MOVE_HINT);
                        for next in writes {
                            rows.push(String::new());
                            rows.extend(next.rows(now, &running.cancel, width, false));
                        }
                        rows.extend(hint);
                    }
                    rows
                });
        };
        let stopped = thinking.stopped?;
        let shown = now.saturating_duration_since(running.started + stopped);
        let blink = match (shown.as_millis() / BLINK.as_millis()) % 2 {
            0 => "● ",
            _ => "  ",
        };
        let mut rows = vec![format!("{blink}Thinking for {}…", duration(stopped))];
        let text = wrap::words(&thinking.text, width.saturating_sub(5).max(1));
        rows.extend(
            text.into_iter()
                .enumerate()
                .map(|(index, row)| match index {
                    0 => format!("  ⎿  {row}"),
                    _ => format!("     {row}"),
                }),
        );
        Some(rows)
    }

    /// The open panel's rows on a screen `width` columns wide and 40 rows high, the tests' screen.
    #[cfg(test)]
    pub fn panel(&self, width: usize) -> Option<Vec<String>> {
        self.panel_at(width, 40)
    }

    /// The open panel's rows on a screen `width` columns wide and `height` rows high, from the
    /// overline down.
    #[cfg(test)]
    pub fn panel_at(&self, width: usize, height: usize) -> Option<Vec<String>> {
        self.panel_rows(width, height, &mut None)
    }

    /// These lists normally clip around the selection. Paging moves the
    /// viewport independently, without changing the selected action.
    pub(super) fn list_rows(&self, width: usize) -> Option<Vec<String>> {
        let height = usize::MAX;
        Some(match self.panel.as_ref()? {
            Panel::Connect(panel) => panel.rows(width, height),
            Panel::Accounts(panel) => panel.rows(width, height),
            Panel::ModelPicker(panel) => panel.rows(width, height),
            Panel::Skills(panel) => panel.rows(width, height),
            Panel::Hooks(panel) => panel.rows(width, height),
            Panel::Plugins(panel) => panel.rows(width, height),
            Panel::Help(panel) => panel.rows(width, height),
            _ => return None,
        })
    }

    pub fn panel_rows<'a>(
        &'a self,
        width: usize,
        height: usize,
        plan: &mut Option<super::plan::Layout<'a>>,
    ) -> Option<Vec<String>> {
        match self.panel.as_ref()? {
            Panel::Background(panel) => Some(panel.rows(width)),
            Panel::BackgroundExit(dialog) => Some(dialog.rows(width, &self.footer_shells)),
            Panel::Status {
                picker: Some(picker),
                plans,
                ..
            } => {
                let mut rows = picker.rows(plans, width);
                rows.resize(rows.len().max(height.saturating_sub(2)), String::new());
                Some(rows)
            }
            Panel::Status { panel, plans, .. } => {
                let mut rows = Vec::new();
                let mut action = None;
                if panel.tab == Tab::Usage && !plans.is_empty() {
                    rows = plan_rows(plans, width);
                    if !plans.iter().any(|p| p.redeeming) && self.redemption.is_none() {
                        if plans.iter().any(|p| !p.account.choices.is_empty()) {
                            action = Some("r to redeem a reset credit");
                        } else if plans.iter().all(|p| p.pending.is_none()) {
                            action = Some("r to refresh");
                        }
                    }
                }
                Some(panel.rows(width, height, rows, action))
            }
            Panel::Rewind(picker) => Some(picker.rows(&self.points, width)),
            Panel::Memory(browser) => Some(browser.rows(&self.memory.files, width, height)),
            Panel::Help(panel) => Some(panel.rows(width, height)),
            Panel::Plugins(panel) => Some(panel.rows(width, height)),
            Panel::Hooks(panel) => Some(panel.rows(width, height)),
            Panel::Mcp(panel) => Some(panel.rows(width, height)),
            Panel::Accounts(panel) => Some(panel.rows(width, height)),
            Panel::Skills(panel) => Some(panel.rows(width, height)),
            Panel::ModelPicker(picker) => Some(picker.rows(width, height)),
            Panel::Effort(panel) => Some(panel.rows(width)),
            Panel::Transfer {
                destination,
                confirm,
                ..
            } => Some(vec![
                "─".repeat(width),
                format!(" Send conversation history to {destination}?"),
                format!(" {} Yes", if *confirm { "❯" } else { " " }),
                format!(" {} No", if *confirm { " " } else { "❯" }),
                " Enter to select · Esc to cancel".into(),
            ]),
            Panel::Account {
                provider,
                label,
                confirm,
                ..
            } => Some(vec![
                "─".repeat(width),
                format!(" Send conversation history to {provider} account {label}?"),
                format!(" {} Yes", if *confirm { "❯" } else { " " }),
                format!(" {} No", if *confirm { " " } else { "❯" }),
                " Enter to select · Esc to cancel".into(),
            ]),
            Panel::Permission(prompt) => {
                let agent = self
                    .agents
                    .asking_name()
                    .map(str::to_owned)
                    .or_else(|| tools::judged(&self.judgement).active_agent.clone());
                Some(permission_rows_from(
                    prompt,
                    width,
                    height,
                    agent.as_deref(),
                ))
            }
            Panel::Collect(dialog) => {
                Some(dialog.rows(width, tools::judged(&self.judgement).plan_path()))
            }
            Panel::Plan(dialog) => {
                let (rows, layout) = dialog.layout(width, height);
                *plan = Some(layout);
                Some(rows)
            }
            Panel::Switch(switch) => Some(switch_rows(switch, width)),
            Panel::Connect(panel) => Some(panel.rows(width, height)),
            Panel::Key { name, secret, .. } => Some(key_rows(name, secret, width)),
            Panel::Permissions { panel, .. } => Some(panel.rows(width, self.host())),
            Panel::AddDir { dialog, .. } => Some(dialog.rows(width)),
        }
    }

    /// The cells the open panel draws in inverse video, as its row from the panel's first, its
    /// first column and their number, for example the active tab of /help.
    pub fn panel_inverse(&self, width: usize) -> Option<(usize, usize, usize)> {
        match self.panel.as_ref()? {
            Panel::Status {
                panel,
                picker: None,
                ..
            } => Some(panel.inverse()),
            Panel::Permissions { panel, .. } => panel.inverse(),
            Panel::Plugins(panel) => Some(panel.inverse(width)),
            Panel::Help(panel) => Some(panel.inverse()),
            _ => None,
        }
    }

    pub fn show_help(&mut self, panel: super::help::Panel) {
        self.panel = Some(Panel::Help(panel));
    }

    pub fn show_hooks(&mut self, panel: hooks_panel::Panel) {
        self.panel = Some(Panel::Hooks(panel));
    }

    pub fn show_mcp(&mut self, workspace: &std::path::Path) {
        self.panel = Some(Panel::Mcp(mcp_panel::Panel::open(
            &self.started_servers,
            workspace,
            self.mcp_state.clone(),
        )));
    }

    pub fn show_status(&mut self, snapshot: status::Snapshot) {
        self.open_status(snapshot, Tab::Status, Vec::new(), false);
    }

    pub fn show_usage(&mut self, snapshot: status::Snapshot, effort_notice: bool) {
        self.open_status(
            snapshot,
            Tab::Usage,
            Self::plan_usage(&self.chat),
            self.turn_running() || !effort_notice,
        );
    }

    fn open_status(
        &mut self,
        snapshot: status::Snapshot,
        tab: Tab,
        plans: Vec<PlanUsage>,
        notify_on_close: bool,
    ) {
        self.panel = Some(Panel::Status {
            panel: Box::new(status::Panel::new(snapshot, tab)),
            plans,
            picker: None,
            first_frame: (tab != Tab::Usage).then_some(0),
            notify_on_close,
        });
    }

    /// The `/status` snapshot for the Session, its active route and its saved configuration.
    pub fn status_snapshot(
        &self,
        workspace: &std::path::Path,
        session: &str,
        data_dir: Option<&std::path::Path>,
        now: Instant,
    ) -> super::status::Snapshot {
        let active = self.chat.active();
        let credential =
            active.and_then(|model| self.chat.credential(&model.provider).ok().flatten());
        let api_key = match credential.as_ref() {
            Some((_, Source::Environment(variable))) if variable != "public" => {
                Some(variable.clone())
            }
            _ => self.chat.providers().iter().find_map(|(provider, _)| {
                match self.chat.credential(provider) {
                    Ok(Some((_, Source::Environment(variable)))) if variable != "public" => {
                        Some(variable)
                    }
                    _ => None,
                }
            }),
        };
        let provider_account = active.map(|model| {
            let name = self
                .chat
                .name(&model.provider)
                .unwrap_or(&model.provider)
                .to_owned();
            match &credential {
                Some((credential, source)) => {
                    let label = self.status_account_label(&model.provider, credential, source);
                    format!(
                        "{name} / {label} · {}",
                        status_account_kind(&model.provider, credential)
                    )
                }
                None => format!("{name} / Not signed in"),
            }
        });
        let combo = self
            .chat
            .active_combo()
            .map(|(name, strategy)| format!("{name} · {strategy}"));
        let model = if combo.is_some() {
            None
        } else {
            self.chat.model_id().map(|id| {
                let effort = active
                    .and_then(|model| self.effort.level(&model.provider, &model.id).ok().flatten());
                match effort {
                    Some(level) => format!("{id} · {} effort", status_effort_label(&level)),
                    None => id.to_owned(),
                }
            })
        };
        let mut warnings = Vec::new();
        if let Some(error) = &self.launch_error {
            warnings.push(error.clone());
        }
        if active.is_none() && self.chat.model_id().is_none() {
            warnings.push("No model selected · Run /model to choose one".into());
        }
        let mut snapshot = super::status::Snapshot::empty();
        snapshot.session_id = session.to_owned();
        snapshot.cwd = workspace.to_string_lossy().into_owned();
        snapshot.api_key = api_key;
        snapshot.provider_account = provider_account;
        snapshot.model = model;
        snapshot.combo = combo;
        snapshot.setting_sources = super::status::settings_sources(workspace, data_dir);
        snapshot.mcp_servers = self
            .started_servers
            .iter()
            .map(|server| server.name.clone())
            .collect();
        snapshot.warnings = warnings;
        snapshot.usage = self.usage.rows(now);
        snapshot
    }

    /// The account label the Status tab shows: the Session choice, or the stored label of the
    /// Provider's saved account. Never a secret or an id when a label is known.
    fn status_account_label(
        &self,
        provider: &str,
        credential: &Credential,
        source: &Source,
    ) -> String {
        if let Some(label) = self.chat.selected_label(provider) {
            return label.to_owned();
        }
        match source {
            Source::Environment(variable) if variable == "public" => "Public access".into(),
            Source::Environment(_) => "Environment key".into(),
            Source::Saved | Source::OAuth(..) => credential
                .account_id
                .as_deref()
                .map(|id| {
                    self.chat
                        .saved_account_label(provider, id)
                        .unwrap_or_else(|| "Saved account".into())
                })
                .unwrap_or_else(|| "default".into()),
        }
    }

    pub fn show_plugins(&mut self, panel: plugin_panel::Panel) {
        self.panel = Some(Panel::Plugins(panel));
    }

    pub fn show_skills(&mut self, panel: super::skill_panel::Panel) {
        self.panel = Some(Panel::Skills(panel));
    }

    fn plan_usage(chat: &Chat) -> Vec<PlanUsage> {
        let store = Protected::open();
        let mut plans = Vec::new();
        for (provider, _) in chat.providers() {
            let accounts = accounts::subscriptions(store.accounts(&provider).unwrap_or_default());
            if accounts.is_empty() {
                continue;
            }
            // A Combo can dispatch through a different account than this Provider's default.
            let selected = chat
                .active()
                .filter(|model| !chat.is_combo() && model.provider == provider)
                .and_then(|_| chat.credential(&provider).ok()?)
                .and_then(|(key, _)| key.account_id);
            for account in accounts {
                let saved = store
                    .by_id(&provider, &account.id)
                    .ok()
                    .filter(Credential::is_plan);
                let usage = AccountUsage::new(
                    &provider,
                    &account.label,
                    selected.as_ref() == Some(&account.id),
                );
                let initial = saved
                    .as_ref()
                    .and_then(|key| plan::cached(usage.clone(), key))
                    .unwrap_or_else(|| usage.clone());
                plans.push(PlanUsage::start(
                    initial,
                    move |choice, stop| match choice {
                        None => read_plan(
                            &Protected::open(),
                            usage.clone(),
                            saved.as_ref().ok_or("unavailable")?,
                            stop,
                            plan::fetch,
                        ),
                        Some(choice) if usage.provider == "openai" => {
                            let key = accounts::codex_key(&Protected::open(), &usage.label, stop)?;
                            plan::redeem(&key, choice, false).map(PlanReply::Redeemed)
                        }
                        Some(_) => Err("Reset credits require a Codex subscription.".into()),
                    },
                ));
            }
        }
        plans
    }

    pub fn dismissal(&self) -> Option<String> {
        self.usage
            .dismissed_until
            .filter(|until| Instant::now() < *until)
            .map(|_| "Settings dialog dismissed".into())
    }

    /// The Session as the panel reads it, changing nothing.
    fn host(&self) -> &dyn View {
        match &self.policy {
            Some(policy) => policy,
            None => &NoPolicy,
        }
    }

    /// /permissions, typed as `line`: opens the panel on Allow.
    pub fn permissions(&mut self, line: String) {
        self.panel = Some(Panel::Permissions {
            panel: Box::new(Permissions::new()),
            line,
        });
    }

    /// /add-dir with `path`, typed as `line`: the path form or the trust question, or the row
    /// that says why the folder cannot be added.
    pub fn add_directory(&mut self, path: &str, line: String, transcript: &mut Vec<Entry>) {
        match AddDir::start(path, self.host()) {
            Ok(dialog) => self.panel = Some(Panel::AddDir { dialog, line }),
            Err(refusal) => transcript.push(Entry::Submitted {
                line,
                result: vec![refusal],
            }),
        }
    }

    /// The cursor cell the open panel draws on a screen `width` columns wide and `height` rows
    /// high, as its row from the panel's first and its column: in the permission prompt's
    /// focused input, and after the typed text of the /permissions panel's and /add-dir's text
    /// fields.
    pub fn panel_cursor(&self, width: usize, height: usize) -> Option<(usize, usize)> {
        let prompt = match self.panel.as_ref()? {
            Panel::Help(panel) => return panel.cursor(),
            Panel::Rewind(picker) => return picker.cursor(),
            Panel::Collect(dialog) => {
                return dialog.cursor(tools::judged(&self.judgement).plan_path().is_some())
            }
            Panel::Plan(dialog) => return dialog.cursor(width, height),
            Panel::Permission(prompt) => prompt,
            Panel::Permissions { panel, .. } => return panel.cursor(width, self.host()),
            Panel::AddDir { dialog, .. } => return dialog.cursor(width),
            _ => return None,
        };
        prompt_cursor(prompt, width, height)
    }
}

/// The credential kind the Status Provider/account row shows, never a secret or id.
fn status_account_kind(provider: &str, credential: &Credential) -> &'static str {
    if provider == "opencode-free" {
        return "Public catalog";
    }
    if credential.is_plan() || credential.authorization.is_some() {
        return match provider {
            "anthropic" => "Claude subscription",
            "openai" => "Codex subscription",
            "antigravity" => "Antigravity subscription",
            _ => "Subscription",
        };
    }
    "API key"
}

/// An effort level as the Status Model row shows it.
fn status_effort_label(level: &str) -> String {
    let (_, label) = super::model_picker::display(level);
    if label == level {
        let mut chars = level.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    } else {
        label.to_owned()
    }
}

/// No policy to show or change: a shell without Actions.
struct NoPolicy;

impl View for NoPolicy {
    fn rules(&self, _: permission::Kind) -> Vec<(Rule, permission::Source)> {
        Vec::new()
    }

    fn working(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    fn folder(&self, entry: &str) -> tools::Folder {
        tools::Folder::Missing(entry.into())
    }

    fn home(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// The Session as the /permissions panel and /add-dir change it: its policy and working
/// directories, which a running Turn judges its calls against, and the chat that offers the
/// tools a deny rule leaves and tells the Model of a folder added or removed.
struct PanelHost<'a> {
    policy: Option<&'a mut Editor>,
    chat: &'a mut Chat,
}

impl PanelHost<'_> {
    /// Runs `change` on the policy, then offers the tools offered now, as a deny rule without
    /// content removes its tool. Without a policy nothing changes.
    fn change(
        &mut self,
        change: impl FnOnce(&mut Editor) -> Result<(), NotSaved>,
    ) -> Result<(), NotSaved> {
        let Some(policy) = self.policy.as_deref_mut() else {
            return Ok(());
        };
        change(policy)
    }

    fn view(&self) -> &dyn View {
        match self.policy.as_deref() {
            Some(policy) => policy,
            None => &NoPolicy,
        }
    }
}

impl View for PanelHost<'_> {
    fn mcp_server(&self, name: &str) -> Option<permission::McpServer<'static>> {
        self.view().mcp_server(name)
    }

    fn rules(&self, kind: permission::Kind) -> Vec<(Rule, permission::Source)> {
        self.view().rules(kind)
    }

    fn working(&self) -> Vec<std::path::PathBuf> {
        self.view().working()
    }

    fn folder(&self, entry: &str) -> tools::Folder {
        self.view().folder(entry)
    }

    fn home(&self) -> Option<std::path::PathBuf> {
        self.view().home()
    }
}

impl Host for PanelHost<'_> {
    fn directory_completions(&self, entry: &str) -> Vec<std::path::PathBuf> {
        self.policy
            .as_ref()
            .map(|policy| policy.directory_completions(entry))
            .unwrap_or_default()
    }

    fn add_rule(
        &mut self,
        kind: permission::Kind,
        rule: &Rule,
        source: permission::Source,
    ) -> Result<(), NotSaved> {
        self.change(|policy| policy.add_rule(kind, rule, source))
    }

    fn delete_rule(
        &mut self,
        kind: permission::Kind,
        rule: &Rule,
        source: permission::Source,
    ) -> Result<(), NotSaved> {
        self.change(|policy| policy.delete_rule(kind, rule, source))
    }

    fn add_directory(&mut self, folder: &std::path::Path) {
        if let Some(policy) = self.policy.as_deref_mut() {
            if policy.add_directory(folder) {
                self.chat.add_directory(folder);
            }
        }
    }

    fn remember_directory(&mut self, folder: &std::path::Path) -> Result<(), NotSaved> {
        match self.policy.as_deref_mut() {
            Some(policy) => policy.remember_directory(folder),
            None => Ok(()),
        }
    }

    fn remove_directory(&mut self, folder: &std::path::Path) {
        if let Some(policy) = self.policy.as_deref_mut() {
            if policy.remove_directory(folder) {
                self.chat.remove_directory(folder);
            }
        }
    }
}

/// The cells before a permission prompt's choice label, ' ❯ 2. ', which its further rows are
/// indented by.
const CHOICE_INDENT: usize = 6;

/// The fewest rows a screen has for the Read prompt to keep its blank rows around the call
/// (authorization/read-prompt-root-lengths-120x40-80x24.json, blankRows, and its static reading).
const ROOMY_ROWS: usize = 28;

/// The input keys a permission prompt's summary of a call names first, in this order; the others
/// follow in the input's order (static reading of the comparator's permission dialog).
const SUMMARY_KEYS: [&str; 19] = [
    "file_path",
    "notebook_path",
    "path",
    "pattern",
    "glob",
    "type",
    "pages",
    "offset",
    "limit",
    "output_mode",
    "head_limit",
    "multiline",
    "context",
    "-A",
    "-B",
    "-C",
    "-i",
    "-n",
    "-o",
];

/// A call's input in one line, as the comparator sums it up in a permission prompt: each key as
/// '{key}: {value}', joined by ', ', [`SUMMARY_KEYS`] first. A string is in double quotes, a quote
/// in it and the backslashes before a quote escaped; a list or an object is '(value not shown)';
/// any other value is as JSON writes it. A key that is not a name (an optional '-', a letter, then
/// up to 39 letters, digits or underscores) is counted in a last '+{n} field(s) not shown'.
fn input_summary(input: &serde_json::Map<String, serde_json::Value>) -> String {
    use serde_json::Value;
    let named = |key: &str| {
        let key = key.strip_prefix('-').unwrap_or(key);
        key.starts_with(|first: char| first.is_ascii_alphabetic())
            && key.len() <= 40
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let first = SUMMARY_KEYS
        .iter()
        .filter_map(|key| input.get_key_value(*key));
    let (rest, hidden): (Vec<_>, Vec<_>) = input
        .iter()
        .filter(|(key, _)| !SUMMARY_KEYS.contains(&key.as_str()))
        .partition(|(key, _)| named(key));
    let mut fields: Vec<String> = first
        .chain(rest)
        .map(|(key, value)| match value {
            Value::String(text) => format!("{key}: {}", quoted(text)),
            Value::Array(_) | Value::Object(_) => format!("{key}: (value not shown)"),
            value => format!("{key}: {value}"),
        })
        .collect();
    match hidden.len() {
        0 => {}
        1 => fields.push("+1 field not shown".to_owned()),
        count => fields.push(format!("+{count} fields not shown")),
    }
    fields.join(", ")
}

/// `text` in double quotes, as the comparator quotes a value in a summary: a quote in it is
/// escaped, and a run of backslashes before a quote, the closing one included, is doubled.
fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in text.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2));
                out.push_str("\\\"");
                slashes = 0;
            }
            c => {
                out.push_str(&"\\".repeat(slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// The Read prompt's rows for the call: ' Read({line})', its text after the leading space broken
/// every width less 2 cells, each further row one space in (authorization/read-prompt-root-
/// lengths-120x40-80x24.json, readRow). The line is the Read renderer's when it draws the input,
/// one with file_path, offset and limit as numbers, and pages, beside one other key at most:
/// the path, then ' · pages {pages}', or with an offset or a limit ' · lines {a}-{b}' or
/// ' · from line {a}', a being the offset and at least 1. Any other input shows its `summary`
/// (static reading of the comparator's Read renderer and permission dialog).
fn read_rows(
    input: &serde_json::Map<String, serde_json::Value>,
    summary: &str,
    width: usize,
) -> Vec<String> {
    let drawn = input.iter().all(|(key, value)| match key.as_str() {
        "file_path" | "pages" => value
            .as_str()
            .is_some_and(|text| !text.contains(char::is_control)),
        "offset" | "limit" => value.is_number(),
        _ => false,
    }) && (!input.contains_key("pages") || input.len() <= 2);
    let path = input.get("file_path").and_then(|path| path.as_str());
    let line = match path {
        Some(path) if drawn && !path.is_empty() => {
            let number = |key| {
                input
                    .get(key)
                    .and_then(serde_json::Value::as_f64)
                    .filter(|n| *n != 0.0)
            };
            let pages = input.get("pages").and_then(|pages| pages.as_str());
            match (pages, number("offset"), number("limit")) {
                (Some(pages), ..) if !pages.is_empty() => format!("{path} · pages {pages}"),
                (_, None, None) => path.to_owned(),
                (_, offset, limit) => {
                    let first = offset.unwrap_or(1.0).max(1.0);
                    match limit {
                        Some(limit) => format!("{path} · lines {first}-{}", first + limit - 1.0),
                        None => format!("{path} · from line {first}"),
                    }
                }
            }
        }
        _ => summary.to_owned(),
    };
    wrap::hard(&format!("Read({line})"), width.saturating_sub(2))
        .into_iter()
        .map(|row| format!(" {row}"))
        .collect()
}

/// The cells a file change's lines are drawn in under its row in the transcript
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json: '      1 -old line').
const DIFF_INDENT: usize = 5;

/// How many lines a change added and removed, as its row under the call says it: 'Added 1 line,
/// removed 1 line' (fixtures/authorization/write-over-and-edit-failures-120x40.json), or one of
/// them alone when the other is none.
fn changed_lines(added: usize, removed: usize) -> String {
    let lines = |count: usize| if count == 1 { "line" } else { "lines" };
    match (added, removed) {
        (0, removed) if removed > 0 => format!("Removed {removed} {}", lines(removed)),
        (added, 0) => format!("Added {added} {}", lines(added)),
        (added, removed) => format!(
            "Added {added} {}, removed {removed} {}",
            lines(added),
            lines(removed)
        ),
    }
}

/// A diff's gutter for `number` in a hunk whose widest number has `digits` digits: the number
/// right-aligned in one more cell than that, and a space.
fn gutter(number: Option<usize>, digits: usize) -> String {
    match number {
        Some(number) => format!("{number:>width$} ", width = digits + 1),
        None => " ".repeat(digits + 2),
    }
}

/// The rows of `hunks`, `indent` cells in, as the comparator's diff draws them
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json): each line's gutter, '-' for
/// a removed line, '+' for an added one or a space, then the line. Within a run of changes the
/// removed lines are numbered from the run's first old line and the added lines from the same
/// line on. A line longer than `width` less the gutter and two cells wraps, its further rows with
/// an empty gutter and the sign again; hunks are parted by a '...' row (static reading of the
/// comparator's bundle).
fn diff_rows(hunks: &[Hunk], indent: usize, width: Option<usize>) -> Vec<String> {
    let mut rows = Vec::new();
    for (index, hunk) in hunks.iter().enumerate() {
        if index > 0 {
            rows.push(format!("{}...", " ".repeat(indent)));
        }
        let mut numbered = Vec::new();
        let mut number = hunk.old_start;
        let mut at = 0;
        while at < hunk.lines.len() {
            let first = number;
            while at < hunk.lines.len() && hunk.lines[at].kind == Kind::Removed {
                numbered.push((number, &hunk.lines[at]));
                number += 1;
                at += 1;
            }
            if number != first {
                number = first;
                continue;
            }
            numbered.push((number, &hunk.lines[at]));
            number += 1;
            at += 1;
        }
        let digits = numbered
            .iter()
            .map(|(number, _)| number.to_string().len())
            .max()
            .unwrap_or(1);
        for (number, line) in numbered {
            let sign = match line.kind {
                Kind::Removed => '-',
                Kind::Added => '+',
                Kind::Context => ' ',
            };
            let pieces = match width {
                Some(width) => wrap::hard(&line.text, width.saturating_sub(digits + 4).max(1)),
                None => vec![line.text.clone()],
            };
            for (at, piece) in pieces.iter().enumerate() {
                let number = (at == 0).then_some(number);
                rows.push(format!(
                    "{}{}{sign}{piece}",
                    " ".repeat(indent),
                    gutter(number, digits)
                ));
            }
        }
    }
    rows
}

/// How many lines of a Write's content its rows in the transcript show.
const WRITTEN_LINES: usize = 10;

/// The rows of the content a Write made or would have made, under its call's row: its first
/// [`WRITTEN_LINES`] lines numbered as [`content_rows`] numbers them, then '… +{n} lines' five
/// cells in for the rest (evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, cases long-yes and
/// long-no: 'Wrote 60 lines to long.txt' and 'Rejected write to long.txt', each followed by lines
/// 1-10 and '     … +50 lines').
fn written_rows(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let shown: String = lines.iter().take(WRITTEN_LINES).copied().collect();
    let mut rows = content_rows(&shown, DIFF_INDENT);
    let rest = lines.len().saturating_sub(WRITTEN_LINES);
    if rest > 0 {
        let noun = if rest == 1 { "line" } else { "lines" };
        rows.push(format!("{}… +{rest} {noun}", " ".repeat(DIFF_INDENT)));
    }
    rows
}

/// The rows of a file's `text`, `indent` cells in, each line numbered with the diff's gutter and
/// no sign (fixtures/authorization/edit-write-remaining-120x40.json: '  1 outside note'). A
/// Create prompt's preview shows every line.
fn content_rows(text: &str, indent: usize) -> Vec<String> {
    let lines: Vec<&str> = text
        .split_inclusive('\n')
        .map(|line| line.trim_end_matches('\n').trim_end_matches('\r'))
        .collect();
    let digits = lines.len().max(1).to_string().len();
    lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            format!(
                "{}{}{line}",
                " ".repeat(indent),
                gutter(Some(at + 1), digits)
            )
        })
        .collect()
}

/// A file as a file prompt's header names it: from the project root, with '..' for each folder
/// it climbs out of (fixtures/authorization/edit-write-remaining-120x40.json:
/// '..\outside\new.txt'), and in full on another drive.
fn from_root(path: &str, places: Option<&Places>) -> String {
    let Some((places, root)) = places.and_then(|places| Some((places, places.root()?))) else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let key = |part: std::path::Component| part.as_os_str().to_string_lossy().to_lowercase();
    let base: Vec<String> = root.components().map(key).collect();
    let parts: Vec<std::path::Component> = resolved.components().collect();
    let shared = base
        .iter()
        .zip(&parts)
        .take_while(|(base, part)| **base == key(**part))
        .count();
    if shared == 0 {
        return resolved.display().to_string();
    }
    let mut named: Vec<String> = vec!["..".to_owned(); base.len() - shared];
    named.extend(
        parts[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    named.join(std::path::MAIN_SEPARATOR_STR)
}

/// The line diff the prompt of the Write or Edit `call` previews for its `change`: the file's text
/// before against after, or none for a new file a Write makes, whose lines are drawn instead.
fn preview_hunks(call: &ToolUse, change: Option<&tools::Change>) -> Vec<Hunk> {
    if let Some(cell) = change.and_then(|change| change.cell.as_ref()) {
        return match cell.operation {
            notebook::Operation::Replace => patch::hunks(&cell.old_source, &cell.new_source),
            _ => Vec::new(),
        };
    }
    match (call.name.as_str(), change) {
        ("Write", Some(tools::Change { before: None, .. })) | (_, None) => Vec::new(),
        (_, Some(change)) => {
            let before = change.before.as_deref().unwrap_or_default();
            patch::hunks(
                &String::from_utf8_lossy(before),
                &String::from_utf8_lossy(&change.after),
            )
        }
    }
}

/// A file prompt's title, preview and question for the change `change` of the Write or Edit
/// `call`, whose line diff is `hunks` ([`preview_hunks`])
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json,
/// edit-write-remaining-120x40.json): ' Overwrite file' and the line diff against the file on disk
/// for a Write over an existing file, ' Create file' and its numbered lines for a new one, each
/// one cell in; ' Edit file' and the Edit's diff at the left edge.
fn change_rows(
    call: &ToolUse,
    change: &tools::Change,
    hunks: &[Hunk],
    width: usize,
) -> (String, Vec<String>, String) {
    let name = std::path::Path::new(call.text("file_path").unwrap_or_default())
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match (call.name.as_str(), &change.before) {
        ("Write", Some(_)) => (
            " Overwrite file".to_owned(),
            diff_rows(hunks, 1, Some(width.saturating_sub(2))),
            format!("Do you want to overwrite {name}?"),
        ),
        ("Write", None) => (
            " Create file".to_owned(),
            content_rows(&String::from_utf8_lossy(&change.after), 1),
            format!("Do you want to create {name}?"),
        ),
        _ => (
            " Edit file".to_owned(),
            diff_rows(hunks, 0, Some(width)),
            format!("Do you want to make this edit to {name}?"),
        ),
    }
}

/// Grep and Glob share the verbose Search renderer (chunk-apeq4vjx.js, JUe and P4r).
fn search_summary(call: &ToolUse, pattern: &str) -> String {
    let mut summary = format!("pattern: {}", quoted(pattern));
    if let Some(path) = call.text("path").filter(|path| !path.is_empty()) {
        summary.push_str(", path: ");
        summary.push_str(&quoted(&web_permission_text(path, false)));
    }
    summary
}

/// Keep controls and Unicode format characters visible in consent panels.
pub(super) fn web_permission_text(text: &str, multiline: bool) -> std::borrow::Cow<'_, str> {
    static CONTROLS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\r\n|[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").expect("valid Unicode categories")
    });
    CONTROLS.replace_all(text, |capture: &regex::Captures<'_>| {
        let control = &capture[0];
        if multiline && matches!(control, "\r\n" | "\n") {
            "\n".to_owned()
        } else {
            control.chars().flat_map(char::escape_default).collect()
        }
    })
}

/// The permission prompt's rows, in the comparator's layout
/// (fixtures/authorization/bash-prompt-deny-120x40.json, bash-repeat-approval-120x40.json): a
/// rule, the tool's title and the call's description, the command between dashed rules, the
/// question, the numbered choices with the focused one marked ([`choice_layout`]), and the key
/// hint, which offers Tab to amend while Yes or No has focus. Ryuzi has no auto-mode choice, so No
/// is choice 3 (ADR 0025). A file change shows its file from the project root, then its preview
/// between dashed rules ([`change_rows`]). A Read shows the call between dashed rules with no
/// description row
/// (fixtures/authorization/read-outside-prompt-120x40.json). Two blank rows come first: the
/// comparator's transcript keeps one blank row above its prompt's rule and scrolls up when it
/// would reach it (differential, evidence 61488211-c61f-4abc-af5f-506be06e21b6,
/// bash-repeat-approval-120x40's third prompt), and the row of the auto-mode choice Ryuzi leaves
/// out stays blank above the prompt, so the transcript keeps the comparator's rows (ADR 0025).
/// The Read prompt and a file change's have no auto-mode choice to leave out, so one blank row
/// comes first (fixtures/authorization/write-over-and-edit-failures-120x40.json: the Edit
/// prompt's rule two rows under its call's row). A choice wider than its column breaks at words
/// (fixtures/background/bg-worktree-permission.json, choice2Wrap;
/// settings/webfetch-read-ask-prompt-120x40.json, readOutsidePrompt.rootLength;
/// authorization/prompt-choice-wrap-120x40-80x24.json).
fn permission_rows(prompt: &Prompt, width: usize, height: usize) -> Vec<String> {
    permission_rows_from(prompt, width, height, None)
}

fn permission_rows_from(
    prompt: &Prompt,
    width: usize,
    height: usize,
    agent: Option<&str>,
) -> Vec<String> {
    let call = &prompt.call;
    if call.name == tools::plan::ENTER.name {
        return super::plan::enter_rows(prompt.focus, width);
    }
    let text = |key: &str| call.text(key).unwrap_or_default();
    let name = |path: &str| {
        std::path::Path::new(path)
            .file_name()
            .map_or(path.to_owned(), |name| name.to_string_lossy().into_owned())
    };
    let tool = match prompt.search {
        Some(_) => "Read",
        None => call.name.as_str(),
    };
    let mut rows = match tool {
        "Read" | "Write" | "Edit" | "NotebookEdit" => vec![String::new(), "─".repeat(width)],
        _ => vec![String::new(), String::new(), "─".repeat(width)],
    };
    let heading = rows.len();
    let mut margin = true;
    let question = match tool {
        _ if let Some(mcp) = &prompt.mcp => {
            use std::io::Write;
            // Bound formatting before wrapping, including JSON strings and nested values.
            // The usual panel fitter below keeps the question and its controls together.
            let mut buffer = vec![0; width.saturating_mul(height)];
            let mut preview = |text: std::fmt::Arguments<'_>| {
                let mut out = buffer.as_mut_slice();
                let clipped = out.write_fmt(text).is_err();
                let left = out.len();
                let text = String::from_utf8_lossy(&buffer[..buffer.len() - left]);
                let mut text = web_permission_text(&text, false).into_owned();
                if clipped {
                    text.push('…');
                }
                wrap::hard(&text, width)
            };
            rows.push(" Tool use".into());
            let title = mcp.heading(width.saturating_sub(8));
            rows.push(format!(" {title}: (MCP)"));
            rows.push("╌".repeat(width));
            // Reserve the separator, two description rows, gap, question,
            // up to three choices, gap and hint below the input preview.
            let limit = height.saturating_sub(10).max(rows.len() + 1);
            for (key, value) in &call.input {
                rows.extend(preview(format_args!(" {key}: {value}")));
                if rows.len() > limit {
                    rows.truncate(limit - 1);
                    rows.push(" …".into());
                    break;
                }
            }
            rows.push("╌".repeat(width));
            let room = width.saturating_sub(12);
            let title = match &mcp.title {
                Some(title) => mcp.pair(title, room),
                None => mcp.heading(room),
            };
            rows.push(format!(" About the {title}:"));
            rows.push(format!(
                " │ {}",
                view::cut(&mcp.description, width.saturating_sub(3))
            ));
            "Do you want to proceed?".to_owned()
        }
        "Skill" => {
            let Ask::Skill { description, .. } = &prompt.question.ask else {
                unreachable!("a Skill approval needs its description");
            };
            let skill = web_permission_text(text("skill"), false);
            rows.extend(wrap::hard(&format!(" Use skill \"{skill}\"?"), width));
            rows.extend(wrap::hard(
                " Ryuzi may use instructions, code, or files from this Skill.",
                width,
            ));
            rows.extend([String::new(), "╌".repeat(width)]);
            let description = web_permission_text(description, false);
            rows.extend(wrap::hard(&format!(" {description}"), width));
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "ToolSearch" => {
            let Ask::ToolSearch { rule, source, .. } = &prompt.question.ask else {
                unreachable!("ToolSearch asks only under a rule");
            };
            rows.push(" Tool use".into());
            rows.extend(wrap::hard(
                " │ Fetches full schema definitions for deferred tools so they can be called.",
                width,
            ));
            let description = " │ Deferred tools appear by name in <system-reminder> messages. Until fetched, only the name is known — there is no";
            if prompt.description_expanded {
                rows.extend(wrap::hard(
                    &format!("{description} schema in the conversation."),
                    width,
                ));
                rows.extend(wrap::hard(
                    " │ Use select:<name> to request a definition or keywords to search.",
                    width,
                ));
                rows.push(" (ctrl+o to collapse description)".into());
            } else {
                rows.extend(wrap::hard(&format!("{description}…"), width));
                rows.push(" (ctrl+o to expand description)".into());
            }
            rows.extend(["╌".repeat(width), " ToolSearch".into(), "╌".repeat(width)]);
            // A question that offers no rule is a hook's ask: the rule that formed it is the
            // hook's for this one call, and no rule the user could find and update.
            if prompt.question.offer != Offer::Nothing {
                rows.extend(ask_rule_rows(rule, *source));
            }
            "Do you want to proceed?".to_owned()
        }
        "WebSearch" => {
            margin = false;
            let query = web_permission_text(text("query"), false);
            rows.push(" Tool use".to_owned());
            rows.extend(wrap::hard(
                &format!(" │ Ryuzi wants to search the web for: {query}"),
                width,
            ));
            rows.push("╌".repeat(width));
            rows.extend(wrap::hard(&format!(" Web Search(\"{query}\")"), width));
            if let Some(filter) = tools::web_search::Search::parse(call).and_then(|s| s.domains) {
                use tools::web_search::Domains;
                let (label, domains) = match filter {
                    Domains::Blocked(names) => ("Blocked", names),
                    Domains::Allowed(names) => ("Allowed", names),
                };
                let domains = domains.join(", ");
                let domains = web_permission_text(&domains, false);
                rows.extend(wrap::hard(&format!(" {label} domains: {domains}"), width));
            }
            rows.extend(wrap::hard(
                &format!(" Send query to {}", tools::web_search::DESTINATION),
                width,
            ));
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "WebFetch" => {
            let Ask::WebFetch { host, .. } = &prompt.question.ask else {
                unreachable!("a WebFetch approval needs a host");
            };
            rows.push(" Fetch".to_owned());
            rows.extend(wrap::hard(
                &format!(" Ryuzi wants to fetch content from {host}"),
                width,
            ));
            rows.extend([String::new(), "╌".repeat(width)]);
            let url = web_permission_text(text("url"), false);
            rows.extend(wrap::hard(&format!(" url: {url}"), width));
            let shown = web_permission_text(text("prompt"), true);
            rows.extend(wrap::hard(&format!(" prompt: {shown}"), width));
            rows.push("╌".repeat(width));
            if let Ask::WebFetch {
                rule: Some((rule, source)),
                ..
            } = &prompt.question.ask
            {
                rows.push(String::new());
                rows.extend(ask_rule_rows(rule, *source));
            }
            "Do you want to allow Ryuzi to fetch this content?".to_owned()
        }
        "Read" => {
            // The blank rows around the call are left out once the input's summary is as long as
            // the width less 20, counted as the comparator counts a string's length, and on a
            // screen of fewer than 28 rows (settings/webfetch-read-ask-prompt-120x40.json,
            // readOutsidePrompt.rootLength rule (2); authorization/read-prompt-root-lengths-
            // 120x40-80x24.json, blankRows, and their static reading).
            let summary = input_summary(&call.input);
            margin =
                summary.encode_utf16().count() < width.saturating_sub(20) && height >= ROOMY_ROWS;
            rows.push(" Read file".to_owned());
            rows.extend(margin.then(String::new));
            rows.push("╌".repeat(width));
            match &prompt.search {
                Some(search) => rows.extend(wrap::hard(&format!(" │ Search({search})"), width)),
                None => rows.extend(read_rows(&call.input, &summary, width)),
            }
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "Bash" => {
            rows.push(" Bash command".to_owned());
            rows.extend(
                call.text("description")
                    .map(|description| format!(" {description}")),
            );
            rows.push(String::new());
            rows.push("╌".repeat(width));
            rows.extend(command_rows(text("command"), width));
            rows.push("╌".repeat(width));
            let reason = match &prompt.question.ask {
                Ask::UnclearArithmetic => Some(format!(
                    "{} Read the command, and don't go ahead if you can't tell what it does.",
                    tools::UNCLEAR_ARITHMETIC
                )),
                ask @ Ask::SuspiciousPath(_) => Some(tools::unanswered_text("Bash", ask)),
                _ => None,
            };
            if let Some(reason) = reason {
                rows.push(String::new());
                rows.extend(
                    wrap::words(&reason, width.saturating_sub(4).max(1))
                        .into_iter()
                        .map(|line| format!(" │ {line}")),
                );
            }
            "Do you want to proceed?".to_owned()
        }
        // fixtures/authorization/notebook-edit-120x40.json, steps 0 and 3. Only the
        // selected cell's source belongs between the rules: the lines a replace changes, the
        // new cell of an insert, the cell a delete removes. The cell type follows the cell when
        // the call names one, and a call that names no cell leaves its place empty
        // (notebook-edit-more-120x40.json, cases delete, insert and typed-replace).
        "NotebookEdit" => {
            let path = text("notebook_path");
            let file = name(path);
            let cell = prompt.question.change.as_ref();
            let cell = cell.and_then(|change| change.cell.as_deref());
            let (operation, preview, question) = match text("edit_mode") {
                "insert" => (
                    "Insert new cell",
                    content_rows(text("new_source"), 1),
                    format!("Do you want to insert this cell into {file}?"),
                ),
                "delete" => (
                    "Delete cell",
                    content_rows(cell.map_or("", |cell| &cell.old_source), 1),
                    format!("Do you want to delete this cell from {file}?"),
                ),
                _ => (
                    "Replace cell contents",
                    diff_rows(&prompt.hunks, 1, Some(width.saturating_sub(2))),
                    format!("Do you want to make this edit to {file}?"),
                ),
            };
            let kind = call
                .text("cell_type")
                .map_or_else(String::new, |kind| format!(" ({kind})"));
            rows.extend([
                " Edit notebook".to_owned(),
                format!(" {path}"),
                format!(" {operation} for cell {}{kind}", text("cell_id")),
                String::new(),
                "╌".repeat(width),
            ]);
            rows.extend(preview);
            rows.push("╌".repeat(width));
            question
        }
        "Write" | "Edit" => match &prompt.question.change {
            Some(change) => {
                let (title, preview, question) = change_rows(call, change, &prompt.hunks, width);
                rows.extend([title, format!(" {}", prompt.file), String::new()]);
                rows.push("╌".repeat(width));
                rows.extend(preview);
                rows.push("╌".repeat(width));
                question
            }
            None => {
                let file = name(text("file_path"));
                let title = match call.name.as_str() {
                    "Write" => " Create file",
                    _ => " Edit file",
                };
                rows.extend([title.to_owned(), format!(" {file}")]);
                format!("Do you want to make this edit to {file}?")
            }
        },
        tool => {
            rows.push(format!(" {tool}"));
            rows.extend(call.file_path().map(|path| format!(" {path}")));
            "Do you want to proceed?".to_owned()
        }
    };
    if let (Some(agent), Some(title)) = (agent, rows.get_mut(heading)) {
        let agent = web_permission_text(agent, false);
        title.push_str(&format!(" · from the {agent} agent"));
    }
    rows.extend(margin.then(String::new));
    rows.push(format!(" {question}"));
    for (index, label) in prompt.choices().iter().enumerate() {
        rows.extend(choice_layout(prompt, index, label, width).0);
    }
    if call.name != "WebFetch" {
        rows.extend([String::new(), prompt.hint().to_owned()]);
    }
    if prompt.mcp.is_some() {
        return view::fitted(rows, height).0;
    }
    rows
}

/// The Bash prompt's command rows on a screen `width` columns wide. A one-line command of at
/// most 80 cells is drawn after one space; a longer or multiline command is drawn after the
/// gutter ' │ ' on every row, each of its lines wrapped at words in `width - 4` cells
/// (fixtures/authorization/command-gutter-120x40.json: 12 and 50 cells have no gutter, 89, 94 and
/// 96 cells have one, and a 131-cell command and two lines have it on every row; 80x24 records
/// 50 cells without and a 106-cell wrapped command with it). The exact single-line threshold
/// between 50 and 89 cells and other widths are not measured; 80 cells fits every recorded case.
fn command_rows(command: &str, width: usize) -> Vec<String> {
    let lines: Vec<&str> = command.split('\n').collect();
    let wide = lines.len() > 1
        || lines
            .iter()
            .map(|line| wrap::cells(line))
            .max()
            .unwrap_or(0)
            > 80;
    if !wide {
        return vec![format!(" {command}")];
    }
    let room = width.saturating_sub(4).max(1);
    lines
        .into_iter()
        .flat_map(|line| wrap::hard(line, room))
        .map(|row| format!(" │ {row}"))
        .collect()
}

fn rule_source(source: permission::Source) -> &'static str {
    match source {
        permission::Source::CliArg => "the command line",
        permission::Source::User => "user settings",
        permission::Source::Project => "project settings",
        permission::Source::Local => "project local settings",
        permission::Source::Session => "the Session",
    }
}

/// The rows under a call that a rule or a hook denied: 'Not run · permission denied', with the
/// source of the rule when a rule denied it, and the reason its result `content` gives
/// ([`tool_hooks::reason`]).
fn denied_rows(source: Option<permission::Source>, content: &str) -> Vec<String> {
    let mut row = "  ⎿ \u{a0}Not run · permission denied".to_owned();
    if let Some(source) = source {
        row.push_str(&format!(" · rule from {}", rule_source(source)));
    }
    let mut rows = vec![row];
    rows.extend(tool_hooks::reason(content).map(|reason| format!("     │ Reason: {reason}")));
    rows
}

fn ask_rule_rows(rule: &Rule, source: permission::Source) -> [String; 2] {
    let source = rule_source(source);
    let text = rule.text();
    let rule = web_permission_text(&text, false);
    [
        format!(" Rule {rule} from {source} says to ask."),
        " /permissions to update rules".into(),
    ]
}

/// The rule input's words: what follows 'Yes, and don’t ask again for: '.
const RULE_LABEL: &str = "Yes, and don\u{2019}t ask again for: ";

/// The rows of choice `index`, whose label is `label`, on a screen `width` columns wide, and the
/// cursor cell it draws, as a row counted from its first and a column. A label wraps at words in
/// the label column, from [`CHOICE_INDENT`] cells in to one before the edge, its further rows
/// [`CHOICE_INDENT`] cells in, a word longer than the column broken at its edge; a focused Yes or
/// No that Tab made an input shows the words typed or its placeholder, with the cursor cell after
/// the words or on the placeholder's first cell. The focused rule choice is an input laid out
/// from the column after [`RULE_LABEL`] to the edge, wrapped there, its further rows starting in
/// that column, with the cursor cell after the text; a text that exactly fills its last row ends
/// in '…' there, with no cursor cell
/// (fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, bash-prompt-amend-120x40.json).
fn choice_layout(
    prompt: &Prompt,
    index: usize,
    label: &str,
    width: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let focused = index == prompt.focus;
    let marker = if focused { '❯' } else { ' ' };
    let first = format!(" {marker} {}. ", index + 1);
    let rule = match &prompt.question.offer {
        Offer::Rule(rule) if focused && prompt.is_rule(index) => rule.content.as_deref(),
        _ => None,
    };
    if let Some(rule) = rule {
        let column = CHOICE_INDENT + wrap::cells(RULE_LABEL);
        if rule.is_empty() {
            return (
                vec![format!(
                    "{first}{RULE_LABEL}command prefix (e.g., npm run *)"
                )],
                Some((0, column)),
            );
        }
        let room = width.saturating_sub(column).max(1);
        let mut lines: Vec<String> = wrap::hard(rule, room)
            .into_iter()
            .map(|line| line.trim_end_matches(' ').to_owned())
            .collect();
        let last = lines.len() - 1;
        let full = wrap::cells(&lines[last]) >= room;
        if full {
            let kept: String = {
                let mut graphemes: Vec<&str> =
                    unicode_segmentation::UnicodeSegmentation::graphemes(
                        lines[last].as_str(),
                        true,
                    )
                    .collect();
                graphemes.pop();
                graphemes.concat()
            };
            lines[last] = format!("{kept}…");
        }
        let cursor = (!full).then(|| (last, column + wrap::cells(&lines[last])));
        let rows = lines
            .iter()
            .enumerate()
            .map(|(at, line)| match at {
                0 => format!("{first}{RULE_LABEL}{line}"),
                _ => format!("{}{line}", " ".repeat(column)),
            })
            .collect();
        return (rows, cursor);
    }
    // An input keeps its words on its row while another choice has the focus; only the focused
    // one draws a cursor cell (the comparator measured on the Bash prompt, 2026-12-14, ticket 34).
    let room = width.saturating_sub(CHOICE_INDENT + 1);
    let (label, before) = match prompt.input(index) {
        Some(input) => {
            let (label, before) = prompt.amend_label(index, &input.words);
            // What the label holds up to the cursor: its word, the comma and the words before it.
            let to_cursor = label[..before + input.byte()].to_owned();
            (label, focused.then_some(to_cursor))
        }
        None => (label.to_owned(), None),
    };
    if let Some(mcp) = &prompt.mcp {
        if index == 1 && matches!(prompt.question.offer, Offer::Rule(_)) {
            return (mcp.remember(&first, &label, room), None);
        }
        let label = view::cut(&label, room);
        let cursor = before.map(|text| (0, CHOICE_INDENT + wrap::cells(&text).min(room)));
        return (vec![format!("{first}{label}")], cursor);
    }
    let lines = wrap::hard(&label, room);
    let rows: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let line = line.trim_end_matches(' ');
            match at {
                0 => format!("{first}{line}"),
                _ => format!("{}{line}", " ".repeat(CHOICE_INDENT)),
            }
        })
        .collect();
    // The cursor cell follows the typed text, a space at its end included, which the drawn row
    // leaves out (parity check, evidence c4a9bb08-d078-443d-b1be-6eef96efc524, amend-yes).
    // It is on the placeholder's first cell while nothing is typed, and on the words' first
    // character after an Up.
    let cursor = before.map(|to_cursor| {
        let lines = wrap::hard(&to_cursor, room);
        (
            lines.len() - 1,
            CHOICE_INDENT + wrap::cells(&lines[lines.len() - 1]),
        )
    });
    (rows, cursor)
}

/// The cursor cell the permission prompt draws on a screen `width` columns wide and `height` rows
/// high, as its row from the prompt's first and its column: in its focused input, if it has one.
fn prompt_cursor(prompt: &Prompt, width: usize, height: usize) -> Option<(usize, usize)> {
    let choices = prompt.choices();
    let label = choices.get(prompt.focus)?;
    let (_, cursor) = choice_layout(prompt, prompt.focus, label, width);
    let (row, column) = cursor?;
    let first = format!(" ❯ {}. ", prompt.focus + 1);
    let rows = permission_rows(prompt, width, height);
    let at = rows.iter().position(|shown| shown.starts_with(&first))?;
    Some((at + row, column))
}

#[test]
fn webfetch_permission_rows_wrap_and_show_prompt_controls_as_text() {
    let url = format!("https://example.invalid/{}", "x".repeat(120));
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_fetch".into(),
            name: "WebFetch".into(),
            input: serde_json::json!({"url": url, "prompt": "First line\r\nSecond\tline\u{1b}."})
                .as_object()
                .unwrap()
                .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebFetch {
                host: "example.invalid".into(),
                rule: None,
            },
            offer: Offer::Nothing,
            change: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 56, 40);
    assert!(rows.iter().all(|row| wrap::cells(row) <= 56), "{rows:?}");
    assert!(
        rows.iter().all(|row| !row.chars().any(char::is_control)),
        "{rows:?}"
    );
    assert!(rows.iter().any(|row| row == " prompt: First line"));
    assert!(rows.iter().any(|row| row == r"Second\tline\u{1b}."));
}

#[test]
fn webfetch_permission_rows_show_format_characters_in_the_url_and_prompt() {
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_fetch".into(),
            name: "WebFetch".into(),
            input: serde_json::json!({
                "url": "https://example.invalid/files/\u{202e}txt.exe\u{202c}",
                "prompt": "Read \u{2066}the\u{2069} café menu\u{200b}."
            })
            .as_object()
            .unwrap()
            .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebFetch {
                host: "example.invalid".into(),
                rule: Some((
                    Rule::parse("WebFetch(domain:ex\u{ad}ample.invalid)").unwrap(),
                    permission::Source::User,
                )),
            },
            offer: Offer::Nothing,
            change: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 120, 40);
    for expected in [
        r" url: https://example.invalid/files/\u{202e}txt.exe\u{202c}",
        r" prompt: Read \u{2066}the\u{2069} café menu\u{200b}.",
        r" Rule WebFetch(domain:ex\u{ad}ample.invalid) from user settings says to ask.",
    ] {
        assert!(rows.iter().any(|row| row == expected), "{rows:?}");
    }
}

#[test]
fn websearch_permission_rows_show_format_characters_in_the_query_and_filter() {
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_search".into(),
            name: "WebSearch".into(),
            input: serde_json::json!({
                "query": "café \u{202e}menu\u{202c}",
                "allowed_domains": ["exam\u{2066}ple.invalid\u{2069}"]
            })
            .as_object()
            .unwrap()
            .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebSearch(std::path::PathBuf::from("Work\u{202e}space")),
            offer: Offer::Rule(Rule::parse("WebSearch").unwrap()),
            change: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 120, 40);
    for expected in [
        r" │ Ryuzi wants to search the web for: café \u{202e}menu\u{202c}",
        r#" Web Search("café \u{202e}menu\u{202c}")"#,
        r" Allowed domains: exam\u{2066}ple.invalid\u{2069}",
        r"   2. Yes, and don't ask again for Web Search commands in Work\u{202e}space",
    ] {
        assert!(rows.iter().any(|row| row == expected), "{rows:?}");
    }
}

/// The key panel: Ryuzi's own, in the pattern of the login menu, with one bullet for each
/// character entered and never the key itself.
fn key_rows(name: &str, secret: &str, width: usize) -> Vec<String> {
    let mut rows = vec![
        "▔".repeat(width),
        format!("  Log in to {name}"),
        String::new(),
    ];
    let about = format!(
        "Paste your {name} API key and press Enter. It is saved for this Windows account only."
    );
    rows.extend(
        wrap::words(&about, width.saturating_sub(4).max(1))
            .into_iter()
            .map(|row| format!("  {row}")),
    );
    let shown = secret.chars().count().min(width.saturating_sub(4));
    rows.extend([
        String::new(),
        format!("  ❯ {}", "•".repeat(shown)),
        String::new(),
        "  Enter to save · Esc to cancel".into(),
    ]);
    rows
}

/// The consent panel's rows, in the pattern of the comparator's model switch confirmation
/// (fixtures/selection/model-picker-populated-120x40.json).
fn switch_rows(panel: &Switch, width: usize) -> Vec<String> {
    let target = &panel.target;
    let (subtitle, explanation) = match &panel.reason {
        SwitchReason::Cache => (
            "  Your next response will be slower and use more tokens".to_owned(),
            format!("This conversation is cached for the current model. Switching to {} means the full history gets re-read.", target.id),
        ),
        SwitchReason::Transfer { name, messages } => (
            format!("  {name} receives this conversation with your next prompt"),
            format!("Switching to {} on {name} sends it the {messages} messages of this conversation with your next \
                prompt. Nothing is sent until then.", target.id),
        ),
    };
    let marker = |index| if panel.focus == index { '❯' } else { ' ' };
    let mut rows = vec![
        "▔".repeat(width),
        "  Switch model?".to_owned(),
        subtitle,
        String::new(),
    ];
    rows.extend(
        wrap::words(&explanation, width.saturating_sub(4).max(1))
            .into_iter()
            .map(|row| format!("  {row}")),
    );
    rows.push(String::new());
    rows.push(format!("  {} 1. Yes, switch to {}", marker(0), target.id));
    rows.push(format!("  {} 2. No, go back", marker(1)));
    rows.push(String::new());
    rows.push(
        match panel.cancel {
            Some((Key::CtrlC, _)) => "  Press Ctrl-C again to cancel",
            Some(_) => "  Press Ctrl-D again to cancel",
            None => "  Enter to confirm · Esc to cancel",
        }
        .to_owned(),
    );
    rows
}

/// Sends a submitted `prompt`'s request on its own thread, whose events the shell polls. The
/// thread first records the prompt in `journal`, after the files its mentions `attached`, and
/// sends nothing when it cannot, or when the Turn was withdrawn meanwhile. With the shell's `actions`, the thread runs the Turn's tool loop:
/// it asks the shell about each call that needs approval and waits for the answer, and reports
/// each call as it runs and ends, with the Turn's tool hooks around each call when it has any.
/// The Turn's messages go to `journal` as they come (ADR 0010, part 4).
fn start(
    mut outgoing: Outgoing,
    prompt: Option<Draft>,
    (recorded, mode): (Message, Mode),
    attached: Vec<Attachment>,
    actions: Option<(SharedActions, Option<tool_hooks::Turn>)>,
    journal: Option<SharedRecorder>,
    now: Instant,
) -> Running {
    let (send, events) = mpsc::channel();
    let interrupt = Interrupt::default();
    let ended = interrupt.clone();
    let cancel = Cancel::with_interrupt(interrupt.clone());
    let stop = cancel.clone();
    // A background notification has tool hooks, but no submission or Stop hooks.
    let submitted = actions
        .as_ref()
        .and_then(|(_, hooks)| hooks.as_ref())
        .and_then(|_| prompt.as_ref().map(Draft::request));
    let recording = journal.is_some() || submitted.is_some();
    let (ready, first) = mpsc::channel();
    let log = Arc::new(Mutex::new(TurnLog::default()));
    let worker_log = log.clone();
    let worker = thread::spawn(move || {
        let mut notice = |text| {
            let _ = send.send(Event::Notice(text));
        };
        let mut prepare = || -> Result<_, PromptFailure> {
            let mut notes = Vec::new();
            if let (Some((_, Some(hooks))), Some(prompt)) = (&actions, &submitted) {
                notes = hooks
                    .submit(prompt, mode, &ended, &mut notice)
                    .map_err(PromptFailure::Blocked)?;
            }
            if let Some(journal) = &journal {
                let mut journal = journal.lock().unwrap_or_else(|p| p.into_inner());
                journal
                    .prompt_message(&attached, &recorded, &outgoing.model(), Some(mode))
                    .map_err(PromptFailure::Journal)?;
                for note in &notes {
                    journal.message(note).map_err(PromptFailure::Journal)?;
                }
            }
            Ok(notes)
        };
        let mut notes = match prepare() {
            Ok(notes) => notes,
            Err(why) => {
                drop(journal);
                let _ = ready.send(Err(why.clone()));
                let _ = send.send(Event::Unrecorded(why));
                return;
            }
        };
        if !notes.is_empty() {
            let request = &mut outgoing.request;
            request.messages.extend(notes.iter().cloned());
            if let Some(environment) = &mut Arc::make_mut(&mut request.context).environment {
                hooks::in_environment(&mut request.messages, environment);
            }
            let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
            log.records
                .extend(notes.iter().cloned().map(Record::Message));
        }
        let _ = ready.send(Ok(()));
        if ended.is_set() {
            return;
        }
        let parts = send.clone();
        let mut delta = |delta| {
            let _ = parts.send(Event::Delta(delta));
        };
        let mut record = |message: &Message, detail: Option<tools::RecordDetail<'_>>| {
            let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
            // Keep the marker adjacent to its results in both histories.
            if !log.closed && matches!(detail, Some(tools::RecordDetail::Directories)) {
                if stop.stopped() {
                    return Ok(());
                }
                log.directories.clear();
            }
            // Let poll group the stopped batch's tail with its marker if a prompt waits.
            if !log.closed && stop.is_cancelled() {
                if let Message::UserBlocks(blocks) = message {
                    if let (
                        Some(tools::RecordDetail::Report(Report::Rejected)),
                        Some(Content::ToolResult(result)),
                    ) = (&detail, blocks.first())
                    {
                        log.deferred_call = Some(result.tool_use_id.clone());
                    }
                    if log.deferred_call.is_some() {
                        return Ok(());
                    }
                }
            }
            log.append(journal.as_ref(), message, detail)
        };
        // Local journal and queue failures can also return TurnError::Failed.
        // Classify only errors from the conversation request itself.
        let mut request_failed = false;
        let mut sent_error = |error: &TurnError| {
            request_failed = !matches!(error, TurnError::Invalid(_) | TurnError::Interrupted);
        };
        let mut launch = None;
        // The Turn's start and end go to the debug log once /debug turned it on.
        let turn = debug::turn_start();
        let outcome = match actions {
            None => outgoing
                .run(&mut delta, &ended)
                .inspect_err(&mut sent_error)
                .and_then(|reply| {
                    if !reply.content.is_empty() {
                        record(&Message::AssistantBlocks(reply.content.clone()), None).map_err(
                            |why| {
                                TurnError::Failed(format!(
                                    "the Session could not be recorded: {why}"
                                ))
                            },
                        )?;
                    }
                    Ok(None)
                }),
            Some((actions, hooks)) => {
                let mut actions = actions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                #[cfg(test)]
                let stop = {
                    let mut control = stop.clone();
                    control.steps.clone_from(&actions.steps);
                    control
                };
                let mut messages = outgoing.messages().to_vec();
                let (asks, steps) = (send.clone(), send.clone());
                let turn = tool_hooks::run_turn(
                    &mut actions,
                    &mut messages,
                    &mut |request| match request {
                        TurnRequest::Conversation(wire, ..) => outgoing
                            .continue_with(wire, &mut delta, &mut |_| {}, &ended)
                            .inspect_err(&mut sent_error)
                            .inspect(|reply| {
                                let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
                                if !log.closed && reply.stop_reason.as_deref() == Some("tool_use") {
                                    log.completed.push(ReplyUsage::from(reply));
                                }
                            }),
                        TurnRequest::Isolated(request, agent, apart) => outgoing
                            .isolated(request, agent, &mut |_| {}, &ended)
                            .inspect(|reply| {
                                if agent.is_some() && !apart {
                                    let calls = reply
                                        .content
                                        .iter()
                                        .filter_map(Call::agent_progress)
                                        .collect();
                                    let _ = send.send(Event::AgentReply(reply.text.clone(), calls));
                                }
                            }),
                        TurnRequest::WebFetch(prompt) => outgoing
                            .helper(prompt)
                            .ok_or_else(|| {
                                TurnError::Invalid("No active Model for the web tool.".into())
                            })?
                            .send(&ended),
                    },
                    &mut |call, question| {
                        let (reply, answer) = mpsc::channel();
                        let event = match question {
                            tools::Inquiry::Permission(q) => {
                                Event::Ask(call.clone(), q.clone(), reply)
                            }
                            tools::Inquiry::Collect(item) => {
                                Event::Collect(Dialog::new(item, reply))
                            }
                            tools::Inquiry::Plan(approval) => Event::Plan(approval.clone(), reply),
                        };
                        match asks.send(event) {
                            Ok(()) => {
                                #[cfg(test)]
                                stop.pause_step(tools::ToolStep::Question);
                                answer.recv().unwrap_or(Answer::No)
                            }
                            Err(_) => Answer::No,
                        }
                    },
                    &mut |step, meta| {
                        let _ = steps.send(match step {
                            Step::Running(id) => Event::Running(id.to_owned()),
                            Step::Answered(call, result, report) => {
                                Event::Answered {
                                    id: result.tool_use_id.clone(),
                                    hook: matches!(meta, Meta::Blocked),
                                    report: report.clone(),
                                    // MCP results are visible until the next reply.
                                    content: match report {
                                        _ if call.name == "Agent"
                                            && result.outcome == Outcome::Ran(Some(true)) =>
                                        {
                                            result.content.clone()
                                        }
                                        Report::Mcp { .. }
                                        | Report::Refused
                                        | Report::Denied
                                        | Report::RedirectionDenied(_) => result.content.clone(),
                                        _ => String::new(),
                                    },
                                    failed: result.outcome == Outcome::Ran(Some(true)),
                                }
                            }
                            Step::Loaded(id, files) => Event::Loaded(id.to_owned(), files.to_vec()),
                            Step::Stopped(stopped) => Event::Stopped(stopped.running.clone()),
                            // The shell takes up no end within a Turn and tells no start.
                            Step::Began(_) | Step::Ended(_) => return,
                            Step::TakePrompts(prompts) => {
                                let (reply, waiting) = mpsc::channel();
                                if steps.send(Event::TakePrompts(reply)).is_ok() {
                                    #[cfg(test)]
                                    stop.pause_step(tools::ToolStep::Handoff);
                                    *prompts = waiting
                                        .recv()
                                        .unwrap_or_else(|_| Err("Turn replaced".into()));
                                } else {
                                    *prompts = Err("Turn replaced".into());
                                }
                                return;
                            }
                        });
                    },
                    &stop,
                    &mut record,
                    hooks.as_ref(),
                    submitted.is_some(),
                    &mut notice,
                )
                .map(|mut turn| {
                    if !notes.is_empty() {
                        notes.append(&mut turn.messages);
                        turn.messages = notes;
                    }
                    Some(turn)
                });
                if turn
                    .as_ref()
                    .is_ok_and(|t| t.as_ref().is_some_and(|t| !t.stopped))
                    && actions.agents.has_launches()
                {
                    launch = Some(Arc::new(outgoing));
                }
                #[cfg(test)]
                stop.pause_step(tools::ToolStep::End);
                turn
            }
        };
        debug::turn_end(turn);
        stop.finished();
        drop(journal);
        let _ = send.send(Event::End {
            launch,
            result: outcome,
            request_failed,
        });
    });
    Running {
        worker: Some(worker),
        stopping: None,
        first: recording.then_some(first),
        delivered: false,
        before_command: None,
        log,
        events,
        interrupt,
        prompt,
        invocation: None,
        wait: None,
        cancel,
        call: None,
        handoff: None,
        pending: Vec::new(),
        started: now,
        #[cfg(test)]
        fixed_now: None,
        received: 0,
        block: String::new(),
        reply: String::new(),
        waiting: None,
        thinking: None,
        thought: None,
        said: None,
    }
}

/// The result row of a login that failed.
pub fn login_failed(error: LoginError) -> String {
    match error {
        LoginError::UnknownProvider(id) => format!("Unknown provider: {id}"),
        LoginError::NoCredential(name) => format!("No credential for {name}"),
        LoginError::Failed { name, reason } => format!("Login to {name} failed: {reason}"),
        LoginError::Unreadable { name, reason } => {
            format!("Couldn't read your saved {name} key: {reason}")
        }
    }
}

/// A login closed before it was done: the command and 'Login interrupted', as the comparator's
/// Esc on its login menu (fixtures/access/login-menu-cancel-120x40.json).
fn interrupted(line: String, transcript: &mut Vec<Entry>) {
    transcript.push(Entry::Submitted {
        line,
        result: vec!["Login interrupted".into()],
    });
}

#[cfg(test)]
impl Conversation {
    pub(super) fn hold_steps(&self) -> Receiver<(tools::ToolStep, Sender<()>)> {
        let (send, steps) = mpsc::channel();
        self.actions.as_ref().unwrap().0.lock().unwrap().steps = Some(send);
        steps
    }

    pub(super) fn turn_control(&self) -> (Cancel, Interrupt) {
        let running = self.running.as_ref().unwrap();
        (running.cancel.clone(), running.interrupt.clone())
    }

    /// Let the worker reach a gated reply with Answered still waiting for poll.
    /// Normally the prompt handoff sits behind Answered on the same channel.
    pub(super) fn handoff_before_answered(&mut self) {
        let running = self.running.as_mut().unwrap();
        let next = || {
            running
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
        };
        let answered = next();
        assert!(matches!(answered, Event::Answered { .. }));
        let Event::TakePrompts(reply) = next() else {
            panic!("expected prompt handoff");
        };
        let (send, events) = mpsc::channel();
        send.send(answered).unwrap();
        running.events = events;
        reply.send(Ok(Vec::new())).unwrap();
    }

    pub(super) fn history(&self) -> &[Message] {
        self.chat.history()
    }

    pub(super) fn freeze_turn_clock(&mut self) {
        let running = self.running.as_mut().unwrap();
        running.fixed_now = Some(running.started);
    }

    pub(super) fn pause_file(&mut self, release: Sender<()>, pause: tools::FilePause) {
        let cancel = &mut self.running.as_mut().unwrap().cancel;
        cancel.release_on_contention = Some(release);
        *cancel.file_pause.lock().unwrap() = Some(pause);
    }

    pub(super) fn worker_append(&self) -> impl FnOnce(&Message) -> Result<(), String> {
        let log = self.running.as_ref().unwrap().log.clone();
        let journal = self.journal.clone();
        move |message| log.lock().unwrap().append(journal.as_ref(), message, None)
    }

    pub(super) fn attach_reads(&self, attachments: Box<dyn tools::Attachments + Send>) {
        self.actions
            .as_ref()
            .unwrap()
            .0
            .lock()
            .unwrap()
            .attach_with(attachments);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::input::accounts::subscriptions;
    use crate::adapters::output::credentials::{Account, Memory};
    use crate::domain::permission::Ask;
    use std::path::PathBuf;

    #[test]
    fn combo_shell_keeps_one_refusal_notice_after_an_answer() {
        use crate::adapters::output::recording::Recording;
        use crate::application::combo::parse_combos;
        let (first, gate) = Recording::new("openai", "OpenAI", &["one"], Some("one")).scripted(
            vec![],
            Some(TurnError::Answered(Box::new(turn::Answer {
                status: 403,
                account_refused: true,
                message: "Verify your account\nto continue.".into(),
                ..Default::default()
            }))),
        );
        drop(gate);
        let first = first.shared();
        let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
            .replying(&["done"])
            .shared();
        let mut chat = Chat::new(
            vec![first.clone(), second.clone()],
            Box::new(Memory::default()),
        );
        let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"two"}
        ]}}});
        let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
        let mut key = Credential::api_key("a");
        key.account_label = Some("office".into());
        chat.select_combo(combo, vec![key, Credential::api_key("b")])
            .unwrap();
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        let now = Instant::now();
        let mut transcript = Vec::new();
        view.submit("hello".into(), now, &mut transcript);
        while view.turn_running() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut transcript, &mut Default::default(), false);
            thread::yield_now();
        }
        assert_eq!(first.keys(), ["a"]);
        assert_eq!(second.keys(), ["b"]);
        assert_eq!(
            transcript
                .iter()
                .filter(|entry| matches!(entry, Entry::Notice(line)
            if line == "OpenAI account office refused: Verify your account to continue."))
                .count(),
            1
        );
    }

    fn open_usage(view: &mut Conversation, now: Instant, plans: Vec<PlanUsage>) {
        let snapshot = view.status_snapshot(std::path::Path::new("."), "", None, now);
        view.open_status(snapshot, Tab::Usage, plans, false);
    }

    fn usage_panel() -> Conversation {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        Conversation::new(chat, None, Box::new(|_| Ok(())))
    }

    fn account(label: &str, method: &'static str) -> Account {
        Account {
            label: label.into(),
            id: format!("private-{label}"),
            method,
            default: false,
        }
    }

    #[test]
    fn plan_usage_skips_api_keys_and_orders_accounts_by_label() {
        let api = account("key", "api_key");
        assert!(subscriptions(vec![api.clone()]).is_empty());
        let accounts = subscriptions(vec![account("work", "plan"), api, account("Home", "plan")]);
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].label, "Home");
        assert_eq!(accounts[1].label, "work");

        let mut view = usage_panel();
        let now = Instant::now();
        view.show_usage(
            view.status_snapshot(std::path::Path::new("."), "", None, now),
            true,
        );
        let rows = panel_content(&view);
        let mut expected = view.usage.rows(now);
        expected.extend([String::new(), "  ←/→ to switch · Esc to close".into()]);
        assert_eq!(rows[3..], expected);
        assert!(view.deadline(now).is_none());
    }

    fn reading(label: &str, used: u64, offer: Option<String>) -> AccountUsage {
        let mut account = AccountUsage::new("openai", label, false).with_row(&serde_json::json!({
            "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(), "session":{"used":used}
        }));
        if let Some(choice) = offer {
            account.choices.push(plan::ResetCredit {
                choice,
                granted: None,
                expires: None,
            });
        }
        account
    }

    fn usage_key(view: &mut Conversation, key: Key) {
        view.key(
            key,
            (120, 40),
            &mut Vec::new(),
            &mut Default::default(),
            &mut Default::default(),
        );
        view.drawn();
    }

    fn panel_content(view: &Conversation) -> Vec<String> {
        let mut rows = view.panel(120).unwrap();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows
    }

    fn wait_for_usage(view: &mut Conversation) -> Vec<String> {
        let now = Instant::now();
        view.drawn();
        while view.deadline(now).is_some() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut Vec::new(), &mut Default::default(), false);
            thread::yield_now();
        }
        panel_content(view)
    }

    #[cfg(windows)]
    #[test]
    fn plan_usage_reads_fresh_rows_after_an_expired_grant_is_renewed() {
        use crate::adapters::output::{credentials::Dpapi, profile::tests::Scratch};
        use serde_json::json;

        let scratch = Scratch::new("usage-renewal");
        let mut store = Protected::at(Some(scratch.0.join("credentials.json")), Dpapi);
        let expired = Credential::oauth(
            json!({
                "plan_provider": "anthropic",
                "client_id": "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
                "scope": "user:inference",
                "access_token": "synthetic-expired",
                "refresh_token": "synthetic-refresh",
                "expires_at": 1,
            }),
            None,
        )
        .unwrap();
        store
            .change("anthropic", Change::Add("Home", &expired, false))
            .unwrap();
        let saved = store.named("anthropic", "Home").unwrap();
        let plan = PlanUsage::start(
            AccountUsage::new("anthropic", "Home", true),
            move |_, stop| {
                // Script a completed rotation while the panel still holds the expired grant.
                store
                    .update_authorization("anthropic", &saved, |grant| {
                        grant.insert("access_token".into(), json!("synthetic-renewed"));
                        grant.insert("expires_at".into(), json!(u64::MAX));
                    })
                    .unwrap();
                read_plan(
                    &store,
                    AccountUsage::new("anthropic", "Home", true),
                    &saved,
                    stop,
                    |account, key, _| {
                        assert!(key.secret() == "synthetic-renewed");
                        Ok(account.with_row(&json!({"session":{"used":30}})))
                    },
                )
            },
        );
        let mut view = usage_panel();
        open_usage(&mut view, Instant::now(), vec![plan]);
        assert!(wait_for_usage(&mut view)
            .iter()
            .any(|row| row.contains("30% used")));
    }

    #[test]
    fn plan_usage_redeems_only_on_second_enter_then_reads_again() {
        const WINDOW: &str = "Primary · 25% used";
        const CREDIT: &str =
            "Codex rate limits (5 hour + weekly) · available · granted unknown · expires unknown";
        let (tx, calls) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let applied = std::sync::atomic::AtomicBool::new(false);
        let main = thread::current().id();
        let plan = PlanUsage::start(
            AccountUsage::new("openai", "Work.A", true),
            move |choice, stop| {
                assert_ne!(thread::current().id(), main);
                assert!(!stop.is_set());
                tx.send(choice.map(str::to_owned)).unwrap();
                if choice.is_some() {
                    wait.lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                    applied.store(true, std::sync::atomic::Ordering::Relaxed);
                    Ok(PlanReply::Redeemed("Reset credit applied.".into()))
                } else if applied.load(std::sync::atomic::Ordering::Relaxed) {
                    Ok(PlanReply::Reading(reading("Work.A", 0, None)))
                } else {
                    Ok(PlanReply::Reading(reading(
                        "Work.A",
                        25,
                        Some("offer".into()),
                    )))
                }
            },
        );
        let mut view = usage_panel();
        open_usage(&mut view, Instant::now(), vec![plan]);
        let rest = wait_for_usage(&mut view);
        assert_eq!(calls.try_recv().unwrap(), None);
        assert_eq!(
            &rest[11..],
            [
                "  openai subscription · Work.A",
                &format!("  {WINDOW}"),
                &format!("    1. {CREDIT}"),
                "",
                "  ←/→ to switch · r to redeem a reset credit · Esc to close"
            ]
        );
        usage_key(&mut view, Key::Char('r'));
        let pick = panel_content(&view);
        assert_eq!(
            &pick[1..],
            [
                "  Plan usage",
                "  openai subscription · Work.A",
                &format!("  ❯ 1. {CREDIT}"),
                "",
                "  Enter to redeem · Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Enter);
        assert_eq!(
            &panel_content(&view)[4..],
            [
                "  Redeem this reset credit for Work.A? It cannot be undone.",
                "",
                "  Enter to confirm · Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Esc);
        assert_eq!(panel_content(&view), pick);
        usage_key(&mut view, Key::Esc);
        assert_eq!(panel_content(&view), rest);
        assert!(calls.try_recv().is_err());
        for key in [Key::Char('r'), Key::Char('1'), Key::Enter, Key::Enter] {
            usage_key(&mut view, key);
        }
        assert_eq!(
            calls
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .as_deref(),
            Some("offer")
        );
        for key in [Key::Char('r'), Key::Enter, Key::Enter] {
            usage_key(&mut view, key);
        }
        assert_eq!(
            &panel_content(&view)[1..],
            [
                "  Plan usage",
                "  openai subscription · Work.A",
                "    redeeming…",
                "",
                "  Esc to go back"
            ]
        );
        usage_key(&mut view, Key::Esc);
        assert!(view.usage_open());
        release.send(()).unwrap();
        let done = wait_for_usage(&mut view);
        assert_eq!(calls.try_recv().unwrap(), None);
        assert!(calls.try_recv().is_err());
        assert_eq!(
            &done[12..],
            [
                "  Primary · 0% used",
                "    Reset credit applied.",
                "",
                "  ←/→ to switch · r to refresh · Esc to close"
            ]
        );
        usage_key(&mut view, Key::Char('r'));
        assert_eq!(wait_for_usage(&mut view), done);
        assert_eq!(calls.try_recv().unwrap(), None);
    }

    #[test]
    fn plan_usage_selects_across_accounts_and_preserves_a_redeem_error() {
        let mut view = usage_panel();
        let plans = ["Home", "Work.B"].map(|label| {
            PlanUsage::start(
                AccountUsage::new("openai", label, false),
                move |choice, _| {
                    if let Some(choice) = choice {
                        assert_eq!(choice, "Work.B-offer");
                        return Err("Cannot verify reset credit.".into());
                    }
                    Ok(PlanReply::Reading(reading(
                        label,
                        50,
                        Some(format!("{label}-offer")),
                    )))
                },
            )
        });
        open_usage(&mut view, Instant::now(), plans.into());
        wait_for_usage(&mut view);
        usage_key(&mut view, Key::Char('r'));
        for (key, number) in [(Key::Down, 2), (Key::Up, 1), (Key::Char('2'), 2)] {
            usage_key(&mut view, key);
            assert!(view
                .panel(120)
                .unwrap()
                .iter()
                .any(|line| line.starts_with(&format!("  ❯ {number}."))));
        }
        usage_key(&mut view, Key::Enter);
        assert!(view
            .panel(120)
            .unwrap()
            .iter()
            .any(|line| line.contains("for Work.B?")));
        usage_key(&mut view, Key::Enter);
        assert!(wait_for_usage(&mut view).contains(&"    Cannot verify reset credit.".into()));
    }

    #[test]
    fn plan_usage_keeps_saved_windows_on_failure() {
        for stale in [false, true] {
            let saved = AccountUsage::new("openai", "Work.A", true).with_row(&serde_json::json!({
                "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(),
                "session":{"used":25}, "stale":stale, "credits":{"has_credits":true,"unlimited":true},
                "additional":[{"name":"Fast requests","session":{"used":10}}]
            }));
            let mut plan = PlanUsage::start(saved, |_, _| Err("private error".into()));
            let now = Instant::now();
            while !plan.poll() {
                assert!(now.elapsed() < Duration::from_secs(5));
                thread::yield_now();
            }
            assert_eq!(
                render_account_usage(&plan.account, false),
                [
                    "openai subscription · Work.A",
                    "Last usage (stale)",
                    "Primary · 25% used",
                    "Fast requests primary · 10% used",
                    "Credits: unlimited"
                ]
            );
        }
    }

    #[test]
    fn plan_usage_draws_saved_windows_before_fresh_answers_and_hides_errors() {
        let mut view = usage_panel();
        let now = Instant::now();
        let first = PlanUsage::start(reading("Work.A", 10, None), |_, _| {
            Ok(PlanReply::Reading(
                AccountUsage::new("openai", "Work.A", true).with_row(&serde_json::json!({
                    "at": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs(),
                    "plan":"plus", "session":{"used":25}, "weekly":{"used":40},
                    "additional":[{"name":"Fast requests","session":{"used":10}}],
                    "credits":{"has_credits":true,"balance":"12.50"}
                })),
            ))
        });
        let second = PlanUsage::start(AccountUsage::new("antigravity", "home", false), |_, _| {
            Err("private error".into())
        });
        open_usage(&mut view, now, vec![first, second]);
        let mut transcript = Vec::new();
        let mut queue = Default::default();
        view.poll(now, &mut transcript, &mut queue, false);
        let initial = view.panel(120).unwrap();
        assert!(initial.iter().any(|row| row.contains("10% used")));
        assert!(initial.iter().any(|row| row.contains("loading…")));
        assert!(view.deadline(now).is_some());
        view.drawn();
        while view.deadline(now).is_some() {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut transcript, &mut queue, false);
            thread::yield_now();
        }
        let rows = panel_content(&view);
        assert_eq!(
            &rows[10..],
            [
                "",
                "  openai subscription · Work.A · plus",
                "  Primary · 25% used",
                "  Secondary · 40% used",
                "  Fast requests primary · 10% used",
                "  Credits: 12.50",
                "",
                "  antigravity subscription · home",
                "  unavailable",
                "",
                "  ←/→ to switch · r to refresh · Esc to close",
            ]
        );
        assert!(view.panel(32).unwrap()[10..]
            .iter()
            .all(|row| wrap::cells(row) <= 32));
        assert!(transcript.is_empty());
    }

    #[test]
    fn usage_tabs_redraw_independently_and_scroll_while_an_account_is_pending() {
        let mut view = usage_panel();
        let now = Instant::now();
        let snapshot = view.status_snapshot(std::path::Path::new("."), "", None, now);
        let first = || {
            PlanUsage::start(AccountUsage::new("openai", "Home", false), |_, _| {
                Ok(PlanReply::Reading(reading("Home", 15, None)))
            })
        };
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let second = PlanUsage::start(AccountUsage::new("openai", "Work", true), move |_, _| {
            wait.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
            Ok(PlanReply::Reading(reading("Work", 32, None)))
        });
        view.open_status(snapshot.clone(), Tab::Status, vec![first(), second], false);
        usage_key(&mut view, Key::Right);
        usage_key(&mut view, Key::Tab);
        while !panel_content(&view)
            .iter()
            .any(|row| row.contains("15% used"))
        {
            assert!(now.elapsed() < Duration::from_secs(5));
            view.poll(now, &mut Vec::new(), &mut Default::default(), false);
            thread::yield_now();
        }
        assert!(panel_content(&view).contains(&"  loading…".into()));
        let top = view.panel_at(120, 12).unwrap();
        for _ in 0..20 {
            usage_key(&mut view, Key::Down);
        }
        let bottom = view.panel_at(120, 12).unwrap();
        assert_eq!(top[1], bottom[1]);
        assert!(bottom.contains(&"  loading…".into()));
        usage_key(&mut view, Key::Left);
        assert!(!view.usage_open());
        release.send(()).unwrap();
        usage_key(&mut view, Key::Right);
        let from_status = wait_for_usage(&mut view);
        assert!(from_status.contains(&"  Primary · 32% used".into()));
        usage_key(&mut view, Key::Esc);
        assert!(!view.modal());

        let second = PlanUsage::start(AccountUsage::new("openai", "Work", true), |_, _| {
            Ok(PlanReply::Reading(reading("Work", 32, None)))
        });
        view.open_status(snapshot, Tab::Usage, vec![first(), second], false);
        assert_eq!(wait_for_usage(&mut view), from_status);
    }

    #[test]
    fn plan_usage_escape_interrupts_and_a_late_result_cannot_reach_a_reopened_panel() {
        let mut view = usage_panel();
        let (started, stop) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let wait = Mutex::new(wait);
        let plan = PlanUsage::start(
            AccountUsage::new("anthropic", "home", true),
            move |_, interrupt| {
                started.send(interrupt.clone()).unwrap();
                wait.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                finished.send(()).unwrap();
                Ok(PlanReply::Reading(AccountUsage::new(
                    "anthropic",
                    "home",
                    true,
                )))
            },
        );
        let now = Instant::now();
        open_usage(&mut view, now, vec![plan]);
        view.drawn();
        let interrupt = stop.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut transcript = Vec::new();
        let mut queue = Default::default();
        view.key(
            Key::Esc,
            (120, 40),
            &mut transcript,
            &mut queue,
            &mut Default::default(),
        );
        assert!(!view.modal());
        assert!(interrupt.is_set());
        view.show_usage(
            view.status_snapshot(std::path::Path::new("."), "", None, now),
            true,
        );
        view.drawn();
        let before = view.panel(120);
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(5)).unwrap();
        view.poll(now, &mut transcript, &mut queue, false);
        assert_eq!(view.panel(120), before);
        assert!(transcript.is_empty());
    }

    #[test]
    fn waiting_q_slash_counted_model_row() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/sessions/waiting-prompts-120x40.json"
        ))
        .unwrap();
        let case = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["id"] == "q-slash")
            .unwrap();
        let mut usage = SessionUsage::new();
        usage.models.insert(
            "claude-haiku-5-5".into(),
            turn::Usage {
                input_tokens: 12,
                output_tokens: 5,
                ..Default::default()
            },
        );
        for rows in [&case["held"], &case["steps"][0]["rows"]] {
            let measured = rows["11"].as_str().unwrap();
            assert_eq!(
                usage.rows(Instant::now())[6],
                measured.replace("($0.0000)", "(cost unavailable)")
            );
        }
    }

    /// A Bash prompt for `command` offering `offer`, with `focus` on a choice from 0.
    fn prompt(command: &str, offer: Offer, focus: usize) -> Prompt {
        let input = serde_json::json!({
            "command": command,
            "description": "Run the long probe command"
        });
        let serde_json::Value::Object(input) = input else {
            unreachable!()
        };
        let (reply, _) = mpsc::channel();
        Prompt {
            mcp: None,
            search: None,
            call: ToolUse {
                id: "t1".into(),
                name: "Bash".into(),
                input,
            },
            question: Question {
                mode_revision: 0,
                ask: Ask::Rule,
                offer,
                change: None,
            },
            file: String::new(),
            hunks: Vec::new(),
            focus,
            past: 0,
            drawn: true,
            description_expanded: false,
            amend: [None, None],
            reply,
        }
    }

    fn check_mcp_frame(width: u16, height: u16) {
        let stem = format!("Run{}", "x".repeat(291));
        let server = tools::mcp::Server {
            name: format!("Srv{}END", "s".repeat(294)),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: ["ABC123", "DEF456", "GHI789"]
                .map(|end| tools::mcp::Tool {
                    name: format!("{stem}{end}"),
                    title: (end == "GHI789").then(|| "Friendly".into()),
                    description: Some("d".repeat(400)),
                    input_schema: Default::default(),
                })
                .into(),
        };
        let mut inventory = McpTool::inventory(std::slice::from_ref(&server), &Places::default());
        for tool in &server.tools {
            let name = server.full_name(tool);
            let raw = &tool.name;
            let mut prompt = prompt(raw, Offer::Rule(Rule::parse(&name).unwrap()), 0);
            prompt.question.ask = Ask::Mcp;
            prompt.call.name = name.clone();
            prompt.mcp = inventory.remove(&name);
            for focus in [0, 1, 2] {
                prompt.focus = focus;
                let frame = view::Frame {
                    panel: Some(permission_rows(&prompt, width.into(), height.into())),
                    panel_cursor: prompt_cursor(&prompt, width.into(), height.into()),
                    ..Default::default()
                };
                let (rows, inverse) = view::tests::drawn(&frame, width, height);
                let text = rows.join("\n");
                let identifies = |row: &str| {
                    row.contains("Srv")
                        && row.contains("END — Run")
                        && row.contains(&raw[294..])
                        && row.matches('…').count() >= 2
                };
                assert!(
                    rows.iter()
                        .any(|row| identifies(row) && row.ends_with(": (MCP)")),
                    "{text}"
                );
                let save = text
                    .split_once("2. Yes, and don't ask again")
                    .unwrap()
                    .1
                    .split_once("3. No")
                    .unwrap()
                    .0;
                assert!(identifies(save) && !save.contains("Friendly"), "{text}");
                if tool.title.is_some() {
                    assert!(text.contains("Friendly"), "{text}");
                }
                if focus == 2 {
                    assert_eq!(inverse.len(), 1, "{text}");
                }
                for part in [
                    "Do you want to proceed?",
                    "1. Yes",
                    "2. Yes, and don't ask again",
                    "3. No",
                    prompt.hint(),
                ] {
                    assert!(text.contains(part), "missing {part} in {text}");
                }
                prompt.amend = [0, 1].map(|_| {
                    Some(Amend {
                        words: raw.clone(),
                        at: raw.len(),
                    })
                });
            }
        }
    }

    #[test]
    fn mcp_titled_tool_keeps_its_name() {
        let server = tools::mcp::Server {
            name: "Srv-long-END".into(),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: vec![tools::mcp::Tool {
                name: "get.file-123".into(),
                title: Some("Friendly".into()),
                description: None,
                input_schema: Default::default(),
            }],
        };
        let name = server.full_name(&server.tools[0]);
        let mut prompt = prompt("", Offer::Rule(Rule::parse(&name).unwrap()), 1);
        prompt.question.ask = Ask::Mcp;
        prompt.mcp = McpTool::inventory(&[server], &Places::default()).remove(&name);
        prompt.call.name = name;
        let rows = permission_rows(&prompt, 120, 40);
        assert!(rows.iter().any(|row| row
            .contains("2. Yes, and don't ask again for Srv-long-END — get.file-123 commands")));
        prompt.question.offer = Offer::Nothing;
        let rows = permission_rows(&prompt, 27, 20);
        let heading = rows
            .iter()
            .find_map(|row| row.strip_suffix(": (MCP)"))
            .unwrap();
        let (server, tool) = heading.trim_start().split_once(" — ").unwrap();
        for (label, head, tail) in [(server, "Srv", "END"), (tool, "get", "123")] {
            assert_eq!(wrap::cells(label), 8);
            assert!(
                label.starts_with(head) && label.ends_with(tail),
                "{heading}"
            );
        }
    }

    #[test]
    fn mcp_frame_120x40() {
        check_mcp_frame(120, 40);
    }

    #[test]
    fn mcp_frame_80x24() {
        check_mcp_frame(80, 24);
    }

    #[test]
    fn mcp_frame_40x20() {
        check_mcp_frame(40, 20);
    }

    #[test]
    fn mcp_call_time_excludes_permission_wait() {
        let start = Instant::now();
        let mut call = Call::streaming("mcp__probe__echo".into(), start, &McpTools::new());
        call.server = Some("probe".into());
        call.phase = Phase::Asking;
        let row = |call: &Call, seconds| {
            let now = start + Duration::from_secs(seconds);
            call.rows(now, &Cancel::default(), 120, false)[0].replacen('●', " ", 1)
        };
        assert_eq!(row(&call, 1), "  Calling probe…");
        assert_eq!(row(&call, 12), "  Calling probe…");
        call.begin_execution(start + Duration::from_secs(12));
        assert_eq!(row(&call, 12), "  Calling probe…");
        assert_eq!(row(&call, 24), "  Calling probe · 12s…");
    }

    fn check_mcp_rows(keys: usize, value_size: usize, description_size: usize) {
        let name = "mcp__probe__echo";
        let mut prompt = prompt("", Offer::Rule(Rule::parse(name).unwrap()), 0);
        prompt.question.ask = Ask::Mcp;
        prompt.call.name = name.into();
        prompt.call.input = (0..keys)
            .map(|i| {
                (
                    format!("key{i}"),
                    serde_json::Value::String("x".repeat(value_size)),
                )
            })
            .collect();
        prompt.mcp = Some(Arc::new(McpTool {
            server: "probe".into(),
            name: "Echo".into(),
            title: None,
            description: "d".repeat(description_size),
            workspace: "workspace".into(),
        }));
        let start = Instant::now();
        let rows = permission_rows(&prompt, 56, 16);
        assert!(rows.len() <= 16, "{} rows", rows.len());
        let text = rows.join("\n");
        for part in [
            "Do you want to proceed?",
            "1. Yes",
            "2. Yes, and don't ask again",
            "3. No",
            prompt.hint(),
        ] {
            assert!(text.contains(part), "{text}");
        }
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn mcp_many_keys() {
        check_mcp_rows(10_000, 1, 10);
    }

    #[test]
    fn mcp_large_value() {
        check_mcp_rows(1, 1 << 20, 10);
    }

    #[test]
    fn mcp_large_description() {
        check_mcp_rows(1, 1, 1 << 20);
    }

    /// The rule '{w1} {w2} *' of prompt-choice-wrap-120x40-80x24.json, its words `w1` and `w2`
    /// characters long.
    fn rule(w1: usize, w2: usize) -> (String, String, Offer) {
        let w1 = format!("c08wrap-{}", "a".repeat(w1 - 8));
        let w2 = format!("sub-{}", "b".repeat(w2 - 4));
        let rule = Rule::parse(&format!("Bash({w1} {w2} *)")).unwrap();
        (w1, w2, Offer::Rule(rule))
    }

    /// The rows of choice 2, from its first row to the row before choice 3, and the cursor cell
    /// as a row counted from choice 2's first and a column, on a screen 40 rows high.
    fn second_choice(prompt: &Prompt, width: usize) -> (Vec<String>, Option<(usize, usize)>) {
        let rows = permission_rows(prompt, width, 40);
        let first = rows
            .iter()
            .position(|row| row.starts_with("   2. ") || row.starts_with(" ❯ 2. "))
            .unwrap();
        let last = rows.iter().position(|row| row.contains("3. ")).unwrap();
        let cursor = prompt_cursor(prompt, width, 40).map(|(row, column)| (row - first, column));
        (rows[first..last].to_vec(), cursor)
    }

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, the rule cases: unfocused,
    /// the label wraps at words in the label column six cells in; focused, the rule is an input
    /// laid out from column 36 to the edge, wrapped there with its cursor cell after the text, a
    /// word longer than the column broken at its edge, and a text that exactly fills the column
    /// kept to one row ending in '…' with no cursor cell.
    #[test]
    fn the_rule_choice_wraps_as_a_label_and_as_an_input() {
        let label = "2. Yes, and don\u{2019}t ask again for:";
        let pad = " ".repeat(36);
        // rule83 at 120x40: one row either way; the cursor cell is the last column.
        let (w1, w2, offer) = rule(40, 40);
        let (rows, cursor) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(rows, [format!("   {label} {w1} {w2} *")]);
        assert_eq!(cursor, None);
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} *")]);
        assert_eq!(cursor, Some((0, 119)));
        // rule84: two rows unfocused; focused it exactly fills the input's column.
        let (w1, w2, offer) = rule(40, 41);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(
            rows,
            [format!("   {label} {w1} {w2}"), "      *".to_owned()]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} …")]);
        assert_eq!(cursor, None);
        // rule85: the input wraps '*' to column 36 of a second row.
        let (w1, w2, offer) = rule(41, 41);
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2}"), format!("{pad}*")]);
        assert_eq!(cursor, Some((1, 37)));
        // rule100 at 120 columns.
        let (w1, w2, offer) = rule(48, 49);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 120);
        assert_eq!(rows, [format!("   {label} {w1}"), format!("      {w2} *")]);
        let (rows, cursor) = second_choice(&prompt("x", offer.clone(), 1), 120);
        assert_eq!(rows, [format!(" ❯ {label} {w1}"), format!("{pad}{w2} *")]);
        assert_eq!(cursor, Some((1, 87)));
        // rule100 at 80 columns: words alone on their rows unfocused; focused, the 44-cell column
        // breaks each word too long for it at its edge.
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 80);
        assert_eq!(
            rows,
            [
                format!("   {label}"),
                format!("      {w1}"),
                format!("      {w2} *")
            ]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 80);
        assert_eq!(
            rows,
            [
                format!(" ❯ {label} c08wrap-{}", "a".repeat(36)),
                format!("{pad}{} sub-{}", "a".repeat(4), "b".repeat(35)),
                format!("{pad}{} *", "b".repeat(10)),
            ]
        );
        assert_eq!(cursor, Some((2, 48)));
        // rule44 at 80 columns.
        let (w1, w2, offer) = rule(20, 21);
        let (rows, _) = second_choice(&prompt("x", offer.clone(), 0), 80);
        assert_eq!(
            rows,
            [format!("   {label} {w1} {w2}"), "      *".to_owned()]
        );
        let (rows, cursor) = second_choice(&prompt("x", offer, 1), 80);
        assert_eq!(rows, [format!(" ❯ {label} {w1} {w2} …")]);
        assert_eq!(cursor, None);
    }

    /// The same fixture's folder cases: a folder longer than the label column starts on the
    /// label's first row and breaks at its edge; at 80 columns the label wraps at words around
    /// the folder (bash80-L30, -L36 and -L44). The folder choice is not an input: no cursor.
    #[test]
    fn the_folder_choice_wraps_at_words_and_breaks_a_long_folder() {
        let label = "2. Yes, and always allow access to";
        let folder = PathBuf::from(format!(r"D:\{}\ws\{}", "p".repeat(27), "d".repeat(80)));
        let text = folder.display().to_string();
        assert_eq!(text.chars().count(), 114);
        let offer = Offer::Directory(folder);
        let (rows, cursor) = second_choice(&prompt("mkdir -p x", offer, 1), 120);
        assert_eq!(
            rows,
            [
                format!(" ❯ {label} {}", &text[..81]),
                format!("      {} from this project", &text[81..]),
            ]
        );
        assert_eq!(cursor, None);
        for (root, rows) in [
            (30, vec![" from", "      this project"]),
            (36, vec!["", "      from this project"]),
        ] {
            let ws = format!(r"D:\{}\ws", "p".repeat(root - 3));
            let offer = Offer::Directory(PathBuf::from(&ws));
            let (shown, _) = second_choice(&prompt("mkdir marker", offer, 0), 80);
            assert_eq!(
                shown,
                [format!("   {label} {ws}{}", rows[0]), rows[1].to_owned()]
            );
        }
        let ws = format!(r"D:\{}\ws", "p".repeat(41));
        let offer = Offer::Directory(PathBuf::from(&ws));
        let (shown, _) = second_choice(&prompt("mkdir marker", offer, 0), 80);
        assert_eq!(
            shown,
            [
                format!("   {label}"),
                format!("      {ws} from this project")
            ]
        );
    }

    #[test]
    fn bash_command_rows_follow_the_recorded_gutter() {
        assert_eq!(command_rows("mkdir marker", 120), [" mkdir marker"]);
        let ascii50 = format!("mkdir {}", "x".repeat(44));
        assert_eq!(command_rows(&ascii50, 120), [format!(" {ascii50}")]);
        let ascii89 = format!("mkdir {}", "x".repeat(83));
        assert_eq!(command_rows(&ascii89, 120), [format!(" │ {ascii89}")]);
        let wide50 = format!("mkdir {}", "界".repeat(44));
        assert_eq!(command_rows(&wide50, 120), [format!(" │ {wide50}")]);
        let ascii131 = format!("mkdir {}", "x".repeat(125));
        assert_eq!(
            command_rows(&ascii131, 120),
            [
                format!(" │ mkdir {}", "x".repeat(110)),
                format!(" │ {}", "x".repeat(15))
            ]
        );
        assert_eq!(
            command_rows("mkdir marker\nmkdir other", 120),
            [" │ mkdir marker", " │ mkdir other"]
        );
    }
}
