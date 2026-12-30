//! Chatting with Models of several Providers (ADR 0001): logging in to a Provider, selecting a
//! Model, the consent a transfer of history needs, and the check before every request. The shell,
//! print mode and tests drive the same use cases; only the Provider adapters and the credential
//! store differ.

pub mod accounts;
use accounts::{Accounts, Ask, Known, SavedAccounts};
pub mod elsewhere;
use elsewhere::{Elsewhere, Offers, Route};
mod inspection;
pub use inspection::Counts;
mod mask;
pub use mask::CredentialMask;
mod routing;
use routing::{Attempts, ComboRun};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::retry::{Bounds, Interrupt, RequestTurn, Retrying};
use super::session::{MessageDetail, Recorder};
use super::tools::{self, agent::Writer, web_search::Search, ToolSpec};
use crate::domain::action::{Content, ResultBlock, ToolUse};
use crate::domain::context::{self, Context, Mentioned, SystemBlock};
use crate::domain::image;
use crate::domain::model::{self, ModelRef, Offer, SelectedModel, Unconnected, Unresolved};
use crate::domain::release::Destination;
use crate::domain::session::{Choice, ContextAnchor, Denied, Login, Message, Session};
use crate::domain::turn::{Event, ModelLimits, Reply, TurnError};
use crate::domain::worktree::resuming;

pub const USER_INTERRUPT: &str = "[Request interrupted by user]\n";

/// The automatic compaction switches loaded by the settings adapter.
#[derive(Default)]
pub struct AutoCompact {
    /// The person turned automatic compaction off, by a setting or a variable.
    pub disabled: bool,
    /// A variable turned every compaction off.
    pub never: bool,
    pub window: Option<u64>,
    pub setting_window: Option<u64>,
    pub max_context: Option<u64>,
    pub percent: Option<f64>,
}

impl AutoCompact {
    fn reached(&self, limits: ModelLimits, tokens: u64) -> bool {
        !self.disabled && self.past(limits, tokens)
    }

    /// Whether `tokens` are at the size a conversation is summarized at, whatever is turned off.
    fn past(&self, limits: ModelLimits, tokens: u64) -> bool {
        let preferred = self.setting_window.filter(|window| *window >= 100_000);
        let configured = self.window.or(preferred);
        let Some(window) = configured.or(limits.context_window) else {
            return false;
        };
        let window = limits
            .context_window
            .map_or(window, |limit| window.min(limit));
        // Chosen windows are thresholds. The automatic window reserves the
        // Model's output within the measured 400k reference scale.
        let default_threshold = if configured.is_some() {
            window
        } else {
            let scale = window.min(400_000);
            scale
                .saturating_sub(limits.max_output_tokens.unwrap_or(0))
                .max(scale / 2)
        };
        let threshold = self.percent.map_or(default_threshold, |percent| {
            default_threshold.min((window as f64 * percent / 100.0) as u64)
        });
        tokens >= threshold
    }
}

/// A Provider count includes the system prompt and tools. Only later messages
/// and the pending submission still need a local estimate.
fn context_size(messages: &[Message], anchor: ContextAnchor, pending_bytes: usize) -> u64 {
    let (tokens, tail) = anchor.split(messages);
    let bytes = tail.iter().fold(pending_bytes, |bytes, message| {
        bytes.saturating_add(inspection::text(message).len())
    });
    tokens.saturating_add(bytes.div_ceil(4) as u64)
}

/// The bytes a submission adds that are not yet in the history: the prompt and its files.
fn pending_bytes(prompt: &Message, attached: &[context::Attachment]) -> usize {
    inspection::text(prompt).len()
        + attached
            .iter()
            .map(|file| file.numbered.len())
            .sum::<usize>()
}

/// A summary request prepared before a prompt. The shell can run it on a worker without
/// handing over the Chat. Print can charge the reply before applying the summary.
pub struct PromptCompaction {
    outgoing: Outgoing,
    pending_bytes: usize,
}

impl PromptCompaction {
    pub fn recipient(&self) -> &str {
        self.outgoing.recipient()
    }

    /// Only a client showing progress needs a heartbeat. A successful request still costs
    /// its usage when the reply contains no usable summary.
    pub fn run(
        &self,
        transcript: Option<&Path>,
        interrupt: &Interrupt,
        beat: Option<&(dyn Fn() + Sync)>,
    ) -> Result<(Option<AutomaticSummary>, Reply), TurnError> {
        let send = || self.outgoing.run(&mut |_| {}, interrupt);
        let reply = match beat {
            Some(beat) => heartbeat(COMPACTING_STATUS_EVERY, beat, send),
            None => send(),
        }?;
        let summary =
            context::summary_message(&reply.text, transcript, &self.outgoing.request.messages).map(
                |text| AutomaticSummary {
                    text,
                    pending_bytes: self.pending_bytes,
                },
            );
        Ok((summary, reply))
    }
}

/// The pending prompt and its files count on both sides of the boundary.
pub struct AutomaticSummary {
    text: String,
    pending_bytes: usize,
}

impl AutomaticSummary {
    /// Install the summary on the client's thread only after the journal accepts it.
    pub fn apply(
        self,
        chat: &mut Chat,
        recorder: Option<&mut Recorder>,
        duration: std::time::Duration,
    ) -> Result<(String, CompactionMetadata), String> {
        let metadata = chat.compaction_metadata(&self.text, true, duration, self.pending_bytes);
        if let Some(recorder) = recorder {
            recorder.message_with(
                &Message::Summary(self.text.clone()),
                MessageDetail::Compaction(metadata),
            )?;
        }
        chat.compact(self.text.clone());
        Ok((self.text, metadata))
    }
}

/// Context sizes on the two sides of a persisted compaction boundary.
#[derive(Clone, Copy, Debug)]
pub struct CompactionMetadata {
    pub automatic: bool,
    pub pre_tokens: u64,
    pub post_tokens: u64,
    pub duration_ms: u64,
}

impl CompactionMetadata {
    /// `pending_bytes` is a submission that waits for the compaction before a prompt: the
    /// comparator records that prompt first and keeps it, so both counts include it
    /// (f07-24-auto/print-pct, preTokens 15017).
    pub fn new(
        messages: &[Message],
        anchor: ContextAnchor,
        summary: &str,
        automatic: bool,
        duration: std::time::Duration,
        pending_bytes: usize,
    ) -> Self {
        let mut compacted = messages.to_vec();
        crate::domain::journal::compact(&mut compacted, summary.to_owned());
        Self {
            automatic,
            pre_tokens: context_size(messages, anchor, pending_bytes),
            post_tokens: context_size(&compacted, ContextAnchor::default(), pending_bytes),
            duration_ms: duration.as_millis().try_into().unwrap_or(u64::MAX),
        }
    }

    pub fn trigger(self) -> &'static str {
        if self.automatic {
            "auto"
        } else {
            "manual"
        }
    }
}

/// How often the compacting status is reported again while a summary request is out
/// (exhaustion/print-500; chunk-apeq4vjx.js, hGs=30000).
pub const COMPACTING_STATUS_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// Runs `work`, calling `beat` every `every` until it returns.
pub fn heartbeat<T>(
    every: std::time::Duration,
    beat: impl Fn() + Sync,
    work: impl FnOnce() -> T,
) -> T {
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    let beat = &beat;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(every)
            {
                beat();
            }
        });
        let result = work();
        drop(stop);
        result
    })
}

fn enough_history(messages: &[Message]) -> bool {
    messages
        .iter()
        .filter(|message| match message {
            Message::Assistant(_) => true,
            Message::AssistantBlocks(blocks) => !blocks
                .iter()
                .any(|block| matches!(block, Content::ToolUse(_))),
            _ => false,
        })
        .take(2)
        .count()
        >= 2
}

fn summary_prompt(scope: &str, instructions: &str) -> String {
    let mut prompt = format!(
        "{scope} Preserve decisions, constraints, completed work and open requests. Do not call tools."
    );
    if !instructions.is_empty() {
        prompt.push_str("\nAdditional instructions:\n");
        prompt.push_str(instructions);
    }
    prompt.push_str("\nReturn a concise <summary>...</summary> section.");
    prompt
}

/// `request` as the one that asks for the summary of its messages.
pub(super) fn condensing(mut request: Request) -> Request {
    request.messages.push(Message::User(summary_prompt(
        "Condense the conversation for the next turn.",
        "",
    )));
    let context = Arc::make_mut(&mut request.context);
    context.compacting = true;
    context.compaction_attempts = 8;
    request
}

/// One atomic prompt for the replacement. Escape includes a marker, the
/// chord omits it (waiting-prompts-120x40.json, s-esc-two and s-send-now).
pub fn replacement(prompts: &[String], interrupted: bool) -> Message {
    let mut blocks = Vec::new();
    if interrupted {
        blocks.push(Content::Text(USER_INTERRUPT.into()));
    }
    for (i, line) in prompts.iter().enumerate() {
        let end = if i + 1 == prompts.len() { "" } else { "\n" };
        blocks.push(Content::Text(format!("{line}{end}")));
    }
    Message::UserBlocks(blocks)
}

/// A Provider's API. Connecting reads its catalog and carries no Session content.
pub trait Provider: Send + Sync {
    // WebSearch through a search service (2026-12-14): the owner removes this
    // unused method together with the hosted adapter implementation.
    #[allow(dead_code)]
    fn web_search(
        &self,
        _model: &str,
        _search: &Search<'_>,
        _credential: &Credential,
        _stop: &Interrupt,
    ) -> Result<Reply, TurnError> {
        Err(TurnError::Invalid(
            "WebSearch is available only through Anthropic.".into(),
        ))
    }

    fn model_limits(&self, _model: &str, _key: &Credential) -> ModelLimits {
        ModelLimits::default()
    }

    /// Limits used to plan automatic compaction. Adapters can supply planning
    /// defaults when their catalog has no negotiated limits.
    fn compaction_limits(
        &self,
        model: &str,
        key: &Credential,
        max_context: Option<u64>,
    ) -> ModelLimits {
        let mut limits = self.model_limits(model, key);
        limits.context_window = limits.context_window.or(max_context);
        limits
    }

    /// Whether [`Provider::count_tokens`] asks a server when `key` is used.
    fn counts_tokens(&self, _key: &Credential) -> bool {
        false
    }

    /// An explicit count request, given up after `limit` in all, or after the adapter's own limit
    /// without one. Providers without an endpoint use the local estimate.
    fn count_tokens(
        &self,
        _model: &str,
        _messages: &[Message],
        _tools: &[ToolSpec],
        _key: &Credential,
        _stop: &Interrupt,
        _limit: Option<Duration>,
    ) -> Result<Option<u64>, TurnError> {
        Ok(None)
    }
    /// The ID that `<provider-id>::<model-id>` names.
    fn id(&self) -> &str;
    /// The first part of a reasoning origin. Providers can restrict replay to a Model.
    fn reasoning_scope(&self, _model: &str) -> String {
        self.id().into()
    }
    /// The name the shell shows.
    fn name(&self) -> &str;
    /// Whether a request with `key` reaches a server known to serve the Provider's own Models: not
    /// a gateway that may serve only the Models the user names.
    fn serves_own_models(&self, _key: &Credential) -> bool {
        true
    }
    /// Logs in with `credential` and reads the Provider's catalog.
    fn connect(&self, credential: &Credential) -> Result<Catalog, String>;
    /// The effort [`Provider::stream`] sends with `key` for a request to `model` that asks for
    /// `asked`: that level where the Model takes it, else the one in force. None where the request
    /// names no level, as on a Provider without effort.
    fn effort_sent(&self, _model: &str, _key: &Credential, _asked: Option<&str>) -> Option<String> {
        None
    }
    /// The Model IDs the Provider lists before a login reads its catalog, `None` when it does not
    /// list them: by default any Model ID, as a Provider that takes any ID it is given does.
    fn unread(&self) -> Option<&[String]> {
        None
    }
    /// Readies the Provider for requests on `key`, a saved account that takes over from another
    /// one: a Provider that lists its Models for each account reads that list. A list that cannot
    /// be read is a [`TurnError::SignIn`].
    fn takes_over(&self, _key: &Credential, _stop: &Interrupt) -> Result<(), TurnError> {
        Ok(())
    }
    /// Sends `request`, with the retries ADR 0009 allows before response content, reports each
    /// part of the streamed reply, and each wait before a retry, to `delta` and the stream's
    /// events to `event` as they arrive, and returns the complete reply; `interrupt` ends it.
    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError>;
}

/// What a Provider offers: its Model IDs, `None` when it does not list them, and its Default
/// Model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub models: Option<Vec<String>>,
    pub default: Option<String>,
}

/// One request: the Model ID, unchanged, the messages it carries, the tools it offers and the
/// Session's context around the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub model: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub context: Arc<Context>,
}

/// A part of a streamed reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delta {
    /// A text or thinking block started.
    BlockStart { thinking: bool },
    /// Text of the reply's text block.
    Text(String),
    /// Text of a thinking block.
    Thinking(String),
    /// How long the Model came to the thinking block that ends next, which has text
    /// ([`Content::Thinking`]).
    Thought(Duration),
    /// The text or thinking block is complete.
    BlockEnd,
    /// The request failed before any response content and is sent again after this wait.
    Retry(Retrying),
    /// An account refusal, visible even when another Combo target answers, or a Combo's
    /// change-over inside a Turn. Neither is response content.
    AccountRefused(String),
    /// The wait is over and the request is being sent again.
    Resent,
    /// A tool use block of the named tool started.
    ToolStart(String),
    /// A part of the tool use's input JSON.
    ToolInput(String),
    /// The tool use block is complete.
    ToolUse(ToolUse),
}

/// A key or a Ryuzi-owned authorization. Neither appears in Debug output.
#[derive(Clone)]
pub struct Credential {
    secret: String,
    pub authorization: Option<Arc<serde_json::Value>>,
    pub account_id: Option<String>,
    pub account_label: Option<String>,
    pub(crate) combo: bool,
    pub revision: Option<String>,
    mask: Option<CredentialMask>,
}

impl PartialEq for Credential {
    fn eq(&self, other: &Self) -> bool {
        self.secret == other.secret
            && self.authorization == other.authorization
            && self.account_id == other.account_id
            && self.revision == other.revision
    }
}

impl Eq for Credential {}

/// How the use of a credential is billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Billing {
    /// By API usage, as an API key is.
    ApiUsage,
    Claude,
    Codex,
    Antigravity,
    OpenCodeGo,
    Public,
    Mixed,
}

impl Credential {
    pub fn api_key(secret: impl Into<String>) -> Credential {
        Credential {
            secret: secret.into(),
            authorization: None,
            account_id: None,
            revision: None,
            account_label: None,
            combo: false,
            mask: None,
        }
    }

    pub fn oauth(data: serde_json::Value, id: Option<String>) -> Result<Self, StoreError> {
        if !data["access_token"]
            .as_str()
            .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err(StoreError("Invalid OAuth authorization.".into()));
        }
        Ok(Self {
            secret: String::new(),
            authorization: Some(Arc::new(data)),
            account_id: id,
            revision: None,
            account_label: None,
            combo: false,
            mask: None,
        })
    }

    fn track_rotation(mut self, mask: &CredentialMask) -> Self {
        if self.is_plan() {
            self.mask = Some(mask.clone());
        }
        self
    }

    /// Make a rotated subscription credential visible to the in-process mask before dispatch.
    pub(crate) fn note_rotation(&self, provider: &str, fresh: &Self) {
        if let Some(mask) = &self.mask {
            mask.include(provider, fresh);
        }
    }

    pub fn is_plan(&self) -> bool {
        self.authorization
            .as_ref()
            .is_some_and(|a| a.get("plan_provider").is_some())
    }

    pub fn method(&self) -> &'static str {
        if self.is_plan() {
            "plan"
        } else if self.authorization.is_some() {
            "oauth"
        } else {
            "api_key"
        }
    }

    fn plan_billing(&self, provider: &str) -> Billing {
        if provider == "anthropic" {
            Billing::Claude
        } else if provider == "antigravity" {
            Billing::Antigravity
        } else if provider == "opencode-go" {
            Billing::OpenCodeGo
        } else if self.is_plan() {
            Billing::Codex
        } else {
            Billing::ApiUsage
        }
    }

    /// Whether each request on it costs money of its own, as one on an API key does. A personal
    /// key of OpenCode Go belongs to a subscription.
    pub(crate) fn billed_by_use(&self, provider: &str) -> bool {
        match self.plan_billing(provider) {
            Billing::ApiUsage => true,
            Billing::OpenCodeGo => false,
            _ => !self.is_plan(),
        }
    }

    fn saved_source(&self) -> Source {
        match &self.authorization {
            Some(data) => Source::OAuth(self.method(), data["expires_at"].as_u64()),
            None => Source::Saved,
        }
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// This credential carrying its current access token as its secret, with
    /// the grant it came from still attached.
    pub fn with_access_token(mut self, token: String) -> Self {
        self.secret = token;
        self
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credential(..)")
    }
}

/// A snapshot for planning and a locked writer for subsequent observations.
pub trait ComboLimits: Send + Sync {
    fn blocked(&self, provider: &str, key: &Credential, model: &str) -> bool;
    /// The remembered limits that keep `model` off this account, as every run knows them now.
    /// Unlike [`ComboLimits::blocked`], one of a Model family keeps off that family alone.
    fn known(&self, provider: &str, key: &Credential, model: &str) -> Vec<Known>;
    fn remember(&self, provider: &str, key: &Credential, model: Option<&str>, reset: u64) {
        self.remember_of(provider, key, model, None, reset);
    }
    /// [`ComboLimits::remember`] of a limit that is `family`'s alone, when given.
    fn remember_of(
        &self,
        provider: &str,
        key: &Credential,
        model: Option<&str>,
        family: Option<&str>,
        reset: u64,
    );
}

/// Where saved credentials are kept, one per Provider (ADR 0002). A credential that cannot be
/// protected, read or removed is an error, never a fallback.
pub trait CredentialStore: Send {
    fn combo_limits(&self) -> Option<Box<dyn ComboLimits>> {
        None
    }

    /// The saved accounts, for a limit that moves requests between them (ADR 0101).
    fn saved_accounts(&self) -> Option<Arc<dyn SavedAccounts>> {
        None
    }

    /// A fresh rate-limit reading for this saved revision and Model, when known.
    fn quota(
        &self,
        _provider: &str,
        _key: &Credential,
        _model: &str,
    ) -> Option<crate::application::combo::QuotaSnapshot> {
        None
    }
    /// The label of the saved account `id` of `provider`, when the store keeps labels.
    fn account_label(&self, _provider: &str, _id: &str) -> Option<String> {
        None
    }
    /// The credential saved for `provider`, if there is one.
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError>;
    /// Saves `credential` for `provider` in place of any it had; the others stay.
    #[cfg(any(test, feature = "testing"))]
    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError>;
    /// Removes the credential saved for `provider`, and says whether there was one; the others
    /// stay.
    fn remove(&mut self, provider: &str) -> Result<bool, StoreError>;
    /// Remove only the saved revision selected in this Session.
    fn remove_selected(&mut self, provider: &str, key: &Credential) -> Result<(), StoreError> {
        if self.load(provider)?.as_ref() == Some(key) && self.remove(provider)? {
            Ok(())
        } else {
            Err(StoreError("Saved account changed or was removed.".into()))
        }
    }
}

/// Why a credential store failed, in words the user can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a Provider's credential comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// This environment variable, for this process only (ADR 0002, ADR 0010).
    Environment(String),
    /// The credential store.
    Saved,
    OAuth(&'static str, Option<u64>),
}

/// A Provider's access as `auth status` reports it: its credential's source, if it has one, or
/// why its saved credential cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub id: String,
    pub name: String,
    pub source: Result<Option<Source>, StoreError>,
}

/// Why a login failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginError {
    UnknownProvider(String),
    /// No credential for the Provider of this name.
    NoCredential(String),
    /// The Provider of this name refused the login for this reason.
    Failed {
        name: String,
        reason: String,
    },
    /// The credential saved for the Provider of this name cannot be read.
    Unreadable {
        name: String,
        reason: String,
    },
    /// The credential entered for the Provider of this name was not saved, so nothing changed.
    #[cfg(test)]
    NotSaved {
        name: String,
        reason: String,
    },
}

/// Why a logout failed: the credential saved for the Provider of this name stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogoutError {
    UnknownProvider(String),
    NotRemoved { name: String, reason: String },
}

/// What a logout that names no Provider did (ADR 0035).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BareLogout {
    /// It logged out of the active Provider, which has this name.
    LoggedOut(String),
    /// Several Providers are connected and none is active, so it logged out of none; holds each
    /// connected Provider's ID and name, in the chat's order.
    Unnamed(Vec<(String, String)>),
}

/// A login: the Provider's name and what it did to the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedIn {
    pub name: String,
    pub login: Login,
}

/// Why a headless run cannot select a Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Unresolved(Unresolved),
    /// The selection would send the history to this Model of the Provider with this name, which
    /// needs consent that a headless run cannot give (ADR 0010).
    Consent {
        model: ModelRef,
        name: String,
    },
}

/// Keep the same Session policy across requests, including discoveries made mid-Turn.
#[derive(Clone)]
struct Inventory {
    judgement: tools::SharedJudgement,
    shell: bool,
    mcp_needs_auth: Vec<String>,
}

impl Inventory {
    fn offered(&self, model: &str) -> Vec<ToolSpec> {
        tools::judged(&self.judgement).offered_for(self.shell, model)
    }
}

/// The agent owns its turn across tool rounds. Its parent supplies the Session on first send.
/// A fork's requests carry its parent's context (fixtures/background/subagent-types-print.json,
/// fork-unset, request 2).
/// A sub-agent's Model and effort, when its call, its type or the environment choose them, are
/// its requests' instead of the Turn's (fixtures/background/subagent-model-print.json).
/// What it started on ([`Outgoing::start_agent`]) stays its own while the Provider is the same,
/// whatever the Session changes to meanwhile, a run a message resumes included; on another one it
/// starts anew, and takes up what it had there once it comes back.
/// A progress summary shares the turn even when it starts before the first response.
/// One whose Model is another Provider's goes there alone, on the route a person's yes opened, and
/// sends nothing without it (ADR 0100). What it has said so far goes back to the Provider it ran
/// on, also in a run a message resumes.
#[derive(Clone)]
pub struct AgentTurn {
    pub id: String,
    turn: Arc<OnceLock<Arc<RequestTurn>>>,
    fork: bool,
    model: Option<String>,
    effort: Option<String>,
    /// What it started on, on each Provider, the one it runs on last.
    ran: Arc<Mutex<Vec<Ran>>>,
    /// The other Provider's Model chosen for it.
    to: Option<Arc<Destination>>,
    /// The route opened for it to a Provider besides the conversation's.
    route: Arc<OnceLock<Route>>,
    /// The sub-agent within whose call it runs, on whose way it goes ([`AgentTurn::within`]).
    within: Option<Box<AgentTurn>>,
    /// It stands for its short requests that are no part of its conversation
    /// ([`AgentTurn::helper`]).
    helper: bool,
}

/// What a sub-agent started on, whether its requests can ask for just that ([`settles`]), the
/// Provider and account that served it last, and the Providers its conversation had as it started
/// there ([`Chat::own_providers`]).
struct Ran {
    route: AgentRoute,
    settled: bool,
    via: Route,
    own: Arc<[String]>,
}

impl Ran {
    fn on(&self, provider: &str) -> bool {
        self.route.model.provider == provider
    }

    /// Whether it goes along to `now`, which answers the conversation: to a target of a Combo,
    /// where the user had chosen that Provider for the conversation it is part of (ADR 0062), and
    /// not where the Combo was chosen once that conversation was emptied.
    fn goes_along(&self, now: &Route) -> bool {
        now.credential.combo && self.own.iter().any(|own| own == now.provider.id())
    }
}

/// What a sub-agent's requests go out on: their Model, and the effort level they carry, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRoute {
    pub model: ModelRef,
    pub effort: Option<String>,
}

impl fmt::Debug for AgentTurn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgentTurn")
            .field("id", &self.id)
            .field("fork", &self.fork)
            .field("model", &self.model)
            .field("effort", &self.effort)
            .finish_non_exhaustive()
    }
}

/// The same sub-agent asking for the same.
impl PartialEq for AgentTurn {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.fork == other.fork
            && self.model == other.model
            && self.effort == other.effort
    }
}

impl Eq for AgentTurn {}

impl AgentTurn {
    pub fn new(id: String) -> Self {
        Self {
            id,
            turn: Arc::default(),
            fork: false,
            model: None,
            effort: None,
            ran: Arc::default(),
            to: None,
            route: Arc::default(),
            within: None,
            helper: false,
        }
    }

    /// A sub-agent whose requests go to the Model ID `model` and ask for the effort `effort`,
    /// each when given, on the Provider of the Turn that started it.
    pub fn chosen(id: String, model: Option<String>, effort: Option<String>) -> Self {
        Self {
            model,
            effort,
            ..Self::new(id)
        }
    }

    pub fn fork(id: String) -> Self {
        Self {
            fork: true,
            ..Self::new(id)
        }
    }

    /// The Model chosen for its requests, if any ([`AgentTurn::chosen`]): its ID, with its
    /// Provider when that is another one than the conversation's.
    pub fn model(&self) -> Option<String> {
        match &self.to {
            Some(to) => Some(to.model.qualified()),
            None => self.model.clone(),
        }
    }

    /// What its requests go out on, once it started ([`Outgoing::start_agent`]).
    pub fn ran(&self) -> Option<AgentRoute> {
        self.routes().last().map(|ran| ran.route.clone())
    }

    /// Whether its conversation had all of `providers` as it started.
    pub(super) fn had(&self, providers: &[String]) -> bool {
        let routes = self.routes();
        let ran = routes.last();
        ran.is_some_and(|ran| providers.iter().all(|provider| ran.own.contains(provider)))
    }

    /// `turn`, its requests carrying the level told of it as it started: they ask for that by its
    /// name, or else for what was chosen for it, which gave the level.
    fn carrying(&self, turn: RequestTurn) -> RequestTurn {
        match self.routes().last().filter(|ran| ran.settled) {
            Some(ran) => turn.settled(ran.route.effort.as_deref().unwrap_or(NO_EFFORT).to_owned()),
            None => turn.asking(self.effort.clone()),
        }
    }

    fn routes(&self) -> MutexGuard<'_, Vec<Ran>> {
        self.ran.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sub-agent on its chosen Model of another Provider, `to`: it sends nothing until its
    /// route is opened ([`AgentTurn::go`]).
    pub(super) fn toward(self, to: Option<Arc<Destination>>) -> Self {
        Self { to, ..self }
    }

    /// The sub-agent as one that `starter` starts while it runs within a call itself: it goes the
    /// way of that one, not of the conversation the call belongs to.
    pub(super) fn within(self, starter: Option<AgentTurn>) -> Self {
        Self {
            within: starter.map(Box::new),
            ..self
        }
    }

    /// The Model of another Provider it is to go to.
    pub(super) fn to(&self) -> Option<&Arc<Destination>> {
        self.to.as_ref()
    }

    /// Lets it go on `route`, which a person's yes opened.
    pub(super) fn go(&self, route: Route) {
        let _ = self.route.set(route);
    }

    /// The same sub-agent on `route`, in the place of the one it had.
    pub(super) fn again_on(&self, route: Route) -> Self {
        Self {
            route: Arc::new(OnceLock::from(route)),
            ..self.clone()
        }
    }

    /// The Model whose Provider its own sub-agents' Models are judged on: what it ran on, or the
    /// Model of another Provider it goes to, or that of the sub-agent it runs within.
    pub(super) fn home(&self) -> Option<ModelRef> {
        let to = || self.to.as_ref().map(|to| to.model.clone());
        let ran = self.ran().map(|ran| ran.model);
        ran.or_else(to).or_else(|| self.within.as_ref()?.home())
    }

    /// What a request that is no part of its conversation, a WebFetch's, goes out as when its own
    /// go to another Provider than the Turn's: it stays with them.
    pub(super) fn helper(&self) -> Option<Self> {
        let elsewhere = self.route.get().is_some() || self.within.is_some();
        elsewhere.then(|| Self {
            helper: true,
            ..self.clone()
        })
    }

    /// Whether these are its conversation's requests.
    pub(super) fn converses(&self) -> bool {
        !self.helper
    }

    /// The same sub-agent for a run a message resumes: its next request is its first again, on
    /// the Provider it ran on.
    pub(super) fn fresh(&self) -> Self {
        Self {
            turn: Arc::default(),
            ..self.clone()
        }
    }
}

/// The effort of a sub-agent whose requests ask for none, not even the level in force: what a
/// workflow agent's numeric `effort` gives. No effort a person or the Model names can be this.
pub const NO_EFFORT: &str = "\0none";

/// A request that passed the check, ready to be sent on any thread: a submitted prompt's, or a
/// helper's.
pub struct Outgoing {
    pub context_anchor: ContextAnchor,
    turn: Option<Arc<RequestTurn>>,
    inventory: Option<Inventory>,
    attempts: Option<Attempts>,
    provider: Arc<dyn Provider>,
    credential: Credential,
    /// The Providers of the conversation this belongs to ([`Chat::own_providers`]).
    own: Arc<[String]>,
    /// The conversation begins with this Turn, or begins again: nothing of it goes with the prompt.
    begins: bool,
    anthropic_fetch_model: Option<String>,
    /// The Session's [`RemovedImages`], shared by every request about it.
    removed_images: RemovedImages,
    /// What decides which saved account each request goes out on.
    accounts: Accounts,
    /// The route a person's yes opened, for what a sub-agent on another Provider and all it starts
    /// go out on ([`Outgoing::for_agent`]).
    route: Option<Route>,
    /// What the request tells after its prompt of the workflow runs the person stopped: the
    /// journal keeps it there, so that a reopened Session is not told of them again.
    pub(super) stopped_runs: Vec<Message>,
    pub request: Request,
}

/// The pictures a Session's requests carry replaced after a Provider refused one for its size:
/// the main conversation's, a sub-agent's and a workflow agent's alike.
type RemovedImages = Arc<Mutex<image::Removed>>;

fn reasoning_origin(provider: &dyn Provider, key: &Credential, model: &str) -> [String; 2] {
    [
        provider.reasoning_scope(model),
        key.account_id.clone().unwrap_or_default(),
    ]
}

/// Keeps a reasoning block only when it has an origin that `keep` accepts: reasoning without an
/// origin, which only journals of earlier development builds hold, is never sent or counted. A
/// message that held only removed reasoning is left out rather than sent without blocks.
fn retain_reasoning(messages: &mut Vec<Message>, keep: impl Fn(&[String; 2]) -> bool) {
    messages.retain_mut(|message| {
        let (Message::AssistantBlocks(blocks) | Message::UserBlocks(blocks)) = message else {
            return true;
        };
        let before = blocks.len();
        blocks.retain(|block| match block {
            Content::Thinking { origin, .. } => origin.as_ref().is_some_and(&keep),
            _ => true,
        });
        blocks.len() == before || !blocks.is_empty()
    });
}

/// The longest time one thinking block counts for (chunk-xghz0rbr.js `Uqs`).
const LONGEST_THOUGHT: Duration = Duration::from_secs(600);

/// How long the Model came to each thinking block of a reply
/// (fixtures/terminal/thinking-with-calls-120x40.json, `rules.time`).
struct Thoughts {
    /// When what came before the open block ended.
    since: Instant,
    /// The open thinking block: whether it has text so far.
    open: Option<bool>,
    /// The time of each ended thinking block that has text.
    took: Vec<Duration>,
}

impl Thoughts {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            open: None,
            took: Vec::new(),
        }
    }

    /// Passes `part` on to `delta`, the end of a thinking block with its time before it.
    fn pass(&mut self, part: Delta, delta: &mut dyn FnMut(Delta)) {
        match &part {
            Delta::BlockStart { thinking: true } => self.open = Some(false),
            Delta::Thinking(text) => {
                self.open = self.open.map(|says| says || !text.trim().is_empty());
            }
            Delta::BlockEnd | Delta::ToolUse(_) => {
                let took = std::mem::replace(&mut self.since, Instant::now()).elapsed();
                if self.open.take() == Some(true) {
                    let took = took.min(LONGEST_THOUGHT);
                    self.took.push(took);
                    delta(Delta::Thought(took));
                }
            }
            _ => {}
        }
        delta(part);
    }

    /// Gives each thinking block of a reply's `content` that has text its time. One without can be
    /// in the reply and not in its stream, as a reasoning item with no summary.
    fn give(self, content: &mut [Content]) {
        let mut times = self.took.into_iter();
        for block in content {
            if let Content::Thinking { thinking, took, .. } = block {
                if !thinking.trim().is_empty() {
                    *took = times.next();
                }
            }
        }
    }
}

/// The prompt's route may differ from the responder after fallback. Each block keeps its origin
/// through tool rounds, rewinds and journal replay, and goes only back to it. The pictures are
/// sent as [`fitting`] sends them.
fn dispatch(
    provider: &dyn Provider,
    key: &Credential,
    request: &mut Request,
    removed: &Mutex<image::Removed>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let origin = reasoning_origin(provider, key, &request.model);
    retain_reasoning(&mut request.messages, |source| source == &origin);
    let limits = provider.model_limits(&request.model, key);
    let mut thoughts = Thoughts::new();
    let mut timed = |part: Delta| thoughts.pass(part, delta);
    let sent = fitting(
        provider, key, request, removed, &mut timed, event, interrupt,
    );
    let mut reply = match sent {
        Ok(reply) => reply,
        Err(mut error) => {
            if let TurnError::Dropped { usage, .. } | TurnError::Stalled { usage, .. } = &mut error
            {
                usage.limits = limits;
            }
            return Err(error);
        }
    };
    reply.usage.limits = limits;
    for block in &mut reply.content {
        if let Content::Thinking { origin: source, .. } = block {
            *source = Some(origin.clone());
        }
    }
    thoughts.give(&mut reply.content);
    Ok(reply)
}

/// Sends `request` with the pictures `removed` holds replaced. A request refused for a picture's
/// size goes again with the first of these that replaces one: the pictures the error's `paths`
/// list, at most [`image::LISTED_REPLACEMENTS`] times; then, for a refusal that names the
/// many-image limit, each picture over it; then, unless the error lists paths, the picture at the
/// path the error's message names; then the pictures of the latest message that carries any, at
/// most [`image::LATEST_REPLACEMENTS`] times. `removed` keeps them replaced for the Session's
/// later requests (chunk-apeq4vjx.js, `xar`). A refusal with nothing left to replace ends the
/// request.
fn fitting(
    provider: &dyn Provider,
    key: &Credential,
    request: &mut Request,
    removed: &Mutex<image::Removed>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let removed = || removed.lock().unwrap_or_else(|p| p.into_inner());
    removed().apply(&mut request.messages);
    let (mut listed, mut latest) = (0, 0);
    // What was replaced by the listed paths, and what by the other rules, which the reference
    // tells apart in a notice of its own.
    let mut told: [Option<image::Removal>; 2] = [None, None];
    loop {
        let answer = match provider.stream(request, key, delta, event, interrupt) {
            Err(TurnError::Answered(answer)) if !interrupt.is_set() => answer,
            result => {
                if result.is_ok() {
                    for removal in told.into_iter().flatten() {
                        event(Event::PicturesRemoved(removal));
                    }
                }
                return result;
            }
        };
        let replaced = answer.status == 400 && {
            let mut removed = removed();
            let messages = &mut request.messages;
            let pointed = &answer.pictures;
            let paths = (pointed.listed.as_ref()).filter(|_| listed < image::LISTED_REPLACEMENTS);
            let by_paths = paths.and_then(|paths| {
                let reason = image::over_side(paths.max_side);
                let one = removed.these(messages, &paths.pictures, &reason);
                one.then_some((0, reason))
            });
            let replaced = by_paths.or_else(|| {
                let (limit, reason) = image::dimension_limit(&answer.message)?;
                let one = removed.over(messages, limit, reason)
                    || pointed.listed.is_none()
                        && (pointed.named.as_ref().is_some_and(|named| {
                            removed.these(messages, std::slice::from_ref(named), reason)
                        }) || latest < image::LATEST_REPLACEMENTS && {
                            latest += 1;
                            removed.latest(messages, reason)
                        });
                one.then(|| (1, reason.to_owned()))
            });
            if let Some((rules, reason)) = &replaced {
                listed += usize::from(*rules == 0);
                let removal = told[*rules].get_or_insert_with(|| image::Removal {
                    pictures: Vec::new(),
                    reason: reason.clone(),
                });
                removal.pictures.extend(removed.taken());
            }
            replaced.is_some()
        };
        if !replaced {
            return Err(TurnError::Answered(answer));
        }
    }
}

/// How long the count of a tool server's result may take in all (chunk-apeq4vjx.js `sRn`).
const RESULT_COUNT_LIMIT: Duration = Duration::from_secs(45);

/// Counts a tool server's result on the account and the Model that answer the Turn. The Model is
/// the one the request named: a gateway may answer under a name it does not take.
#[derive(Clone)]
pub struct ResultCounter {
    provider: Arc<dyn Provider>,
    credential: Credential,
    model: String,
    accounts: Accounts,
}

impl ResultCounter {
    /// The tokens `blocks` take, or none when the Provider does not say within
    /// [`RESULT_COUNT_LIMIT`].
    pub fn count(&self, blocks: &[ResultBlock], stop: &Interrupt) -> Option<u64> {
        let blocks = blocks.iter().cloned().map(|block| match block {
            ResultBlock::Text(text) => Content::Text(text),
            ResultBlock::Image(image) => Content::Image(image),
        });
        let messages = [Message::UserBlocks(blocks.collect())];
        // A limit may have moved the Session since the Turn began.
        let key = (self.accounts).current(self.provider.id(), &self.credential);
        let counted = self.provider.count_tokens(
            &self.model,
            &messages,
            &[],
            &key,
            stop,
            Some(RESULT_COUNT_LIMIT),
        );
        counted.ok().flatten()
    }
}

/// The level a request to `model` that asks for `asked` carries ([`Provider::effort_sent`]), none
/// where its body says that it asks for none.
fn level_sent(
    provider: &dyn Provider,
    key: &Credential,
    model: &str,
    asked: Option<&str>,
) -> Option<String> {
    let level = provider.effort_sent(model, key, asked)?;
    // OpenAI's own word for no level.
    (level != "none").then_some(level)
}

/// Whether requests that ask for the level of `route` by its name, or for none, carry it, so that no
/// change of the Session's reaches them. The Provider can send another one for that name, as a
/// ChatGPT account does for a level its Model does not list.
fn settles(provider: &dyn Provider, key: &Credential, route: &AgentRoute) -> bool {
    let asked = route.effort.as_deref().unwrap_or(NO_EFFORT);
    level_sent(provider, key, &route.model.id, Some(asked)) == route.effort
}

impl Outgoing {
    /// The environment update of a resumed Session, which its next prompt carries.
    pub(super) fn moved(&self) -> Option<Message> {
        let judgement = &self.inventory.as_ref()?.judgement;
        tools::judged(judgement).moved.clone().map(Message::System)
    }

    /// The journal has that update: no other prompt carries it.
    pub(super) fn told_of_the_move(&self) {
        if let Some(inventory) = &self.inventory {
            tools::judged(&inventory.judgement).moved = None;
        }
    }

    /// What counts a tool server's result now: none before a Combo's first answer, and none
    /// where the Provider has no count request.
    pub fn result_counter(&self) -> Option<ResultCounter> {
        let (provider, credential, model) = self.responding()?;
        provider
            .counts_tokens(&credential)
            .then_some(ResultCounter {
                provider,
                credential,
                model,
                accounts: self.accounts.clone(),
            })
    }

    fn helper_turn(&self, role: &'static str) -> Option<Arc<RequestTurn>> {
        self.turn
            .as_ref()
            .map(|parent| Arc::new(RequestTurn::child(&parent.session_id, role)))
    }

    fn responder(&self) -> Option<(&dyn Provider, &Credential, &str)> {
        match &self.attempts {
            Some(attempts) => attempts.responder(),
            None => Some((
                &*self.provider,
                &self.credential,
                self.request.model.as_str(),
            )),
        }
    }

    /// What a background sub-agent launched now sends on, beside the Turn and after it: the
    /// Provider, account and Model that answer the Turn now, under the Turn's ID, with no Combo
    /// route of its own (print mode, [`crate::application::driver::Handle::start_agents_at_launch`]).
    /// None before a Combo's first answer.
    pub fn launching(&self) -> Option<Outgoing> {
        Some(self.beside(self.responding()?))
    }

    /// Whether no Combo routes it.
    fn is_plain(&self) -> bool {
        self.attempts.is_none() && self.route.is_none()
    }

    /// This for an agent that a workflow at work starts now, which `began` on that: on the same
    /// subscription, and not on a key or an account that the person chose for the conversation since
    /// (ADR 0101).
    pub(super) fn keeping_to(self: &Arc<Self>, began: Option<&Outgoing>) -> Arc<Outgoing> {
        let (provider, _, model) = self.destination();
        let kept = began.filter(|began| {
            let same = began.provider.id() == provider.id();
            same && began.is_plain() && self.is_plain()
        });
        let kept = kept.map(|began| &began.credential);
        match kept.filter(|key| self.accounts.moves(provider.id(), key)) {
            Some(key) => Arc::new(self.beside((provider, key.clone(), model))),
            None => self.starting(),
        }
    }

    /// This for an agent that the conversation starts now: on what the Session uses since a person
    /// chose that, or a limit moved it there (ADR 0101).
    pub(super) fn starting(self: &Arc<Self>) -> Arc<Outgoing> {
        let put = self.is_plain().then(|| {
            self.accounts
                .starts_on(self.provider.id(), &self.credential)
        });
        put.flatten().map_or_else(
            || self.clone(),
            |key| {
                let (provider, _, model) = self.destination();
                Arc::new(self.beside((provider, key, model)))
            },
        )
    }

    /// The Provider, account and Model that answer the Turn now, none before a Combo's first
    /// answer.
    fn responding(&self) -> Option<(Arc<dyn Provider>, Credential, String)> {
        match &self.attempts {
            Some(attempts) => attempts.responding(),
            None => {
                let (provider, credential, model) = self.destination();
                let credential = self.accounts.current(provider.id(), &credential);
                Some((provider, credential, model))
            }
        }
    }

    /// Sends `request` to `provider` on the account of `key`, or on the one that a limit moved the
    /// Session to, and again on the next one when that reaches its limit ([`Accounts::send`]).
    fn sends(
        &self,
        (provider, key): (&dyn Provider, &Credential),
        request: &mut Request,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let model = request.model.clone();
        let removed = &self.removed_images;
        let ask = Ask {
            provider,
            model: &model,
            interrupt,
            waits: interrupt.is_needed(),
        };
        self.accounts.send(&ask, key, &mut |key, again, content| {
            if !again {
                return dispatch(provider, key, request, removed, delta, event, interrupt);
            }
            // Each account gets the conversation as it is, with its own reasoning alone.
            let mut request = request.clone();
            dispatch(
                provider,
                key,
                &mut request,
                removed,
                &mut |part| {
                    if !matches!(part, Delta::Retry(_) | Delta::Resent) {
                        content.set(true);
                    }
                    delta(part);
                },
                &mut |part| {
                    if !matches!(part, Event::Retry(_)) {
                        content.set(true);
                    }
                    event(part);
                },
                interrupt,
            )
        })
    }

    /// Where the title request of this Turn's prompt goes ([`TitleRequests::ask_on`]).
    pub fn title_route(&self) -> TitleRoute {
        TitleRoute {
            route: self.beside(self.destination()),
            first_reply: self.attempts.as_ref().map(Attempts::first_reply),
        }
    }

    /// The Provider, account and Model the request was built for. A Combo sends it to the
    /// target its order picks.
    fn destination(&self) -> (Arc<dyn Provider>, Credential, String) {
        (
            self.provider.clone(),
            self.credential.clone(),
            self.request.model.clone(),
        )
    }

    /// A route to that Provider, account and Model beside this Turn, under its ID, with no
    /// Combo route of its own.
    fn beside(
        &self,
        (provider, credential, model): (Arc<dyn Provider>, Credential, String),
    ) -> Outgoing {
        Outgoing {
            context_anchor: ContextAnchor::default(),
            turn: self.turn.clone(),
            inventory: None,
            attempts: None,
            provider,
            credential,
            own: self.own.clone(),
            begins: false,
            anthropic_fetch_model: self.anthropic_fetch_model.clone(),
            removed_images: self.removed_images.clone(),
            accounts: self.accounts.clone(),
            route: self.route.clone(),
            stopped_runs: Vec::new(),
            request: Request {
                model,
                messages: Vec::new(),
                tools: Vec::new(),
                // A fork inherits the answering Turn's context. Other sub-agents
                // supply their own context to isolated.
                context: self.request.context.clone(),
            },
        }
    }

    /// What answers the Turn now, as a route: the one a yes opened for this, or else one that
    /// nothing ends.
    fn own_route(&self) -> Option<(Route, String)> {
        let (provider, credential, model) = self.responding()?;
        let opened = self.route.clone();
        let route = opened.unwrap_or_else(|| Route::new(provider, credential));
        Some((route, model))
    }

    /// The route and the Model that serve `agent` from here: the route a person opened for it;
    /// else what it ran on before, when that is another Provider than the one that answers the
    /// Turn, for its conversation goes to no other, unless it goes along with its Combo
    /// ([`Ran::goes_along`]); else what serves the sub-agent within whose call it runs; else
    /// what answers the Turn. None before a Combo's first answer, and while its route to another
    /// Provider is not open.
    fn serving(&self, agent: &AgentTurn) -> Option<(Route, String)> {
        if let Some(route) = agent.route.get() {
            return Some((route.clone(), agent.home()?.id));
        }
        if agent.to.is_some() {
            return None;
        }
        let (turn, model) = match &agent.within {
            Some(starter) => self.serving(starter)?,
            None => self.own_route()?,
        };
        match agent.routes().last() {
            Some(ran) if !ran.on(turn.provider.id()) && !ran.goes_along(&turn) => {
                Some((ran.via.clone(), ran.route.model.id.clone()))
            }
            _ => Some((turn, model)),
        }
    }

    /// What the requests of `agent` go out on here: what its first one on this Provider did,
    /// else the Model chosen for it or the one that answers the Turn, at the level such a request
    /// carries ([`Provider::effort_sent`]).
    pub fn agent_route(&self, agent: &AgentTurn) -> AgentRoute {
        let Some((via, serving)) = self.serving(agent) else {
            // A Combo that did not answer yet, on which no sub-agent starts, or a Provider it may
            // not go to.
            return AgentRoute {
                model: agent.home().unwrap_or_else(|| self.model()),
                effort: None,
            };
        };
        let provider = &*via.provider;
        let ran = agent.routes();
        if let Some(ran) = ran.iter().find(|ran| ran.on(provider.id())) {
            return ran.route.clone();
        }
        // A Model chosen on the Provider it ran on is no ID of another one's.
        let chosen = agent.model.as_deref().filter(|_| ran.is_empty());
        let model = chosen.unwrap_or(&serving);
        AgentRoute {
            effort: level_sent(provider, &via.credential, model, agent.effort.as_deref()),
            model: ModelRef {
                provider: provider.id().to_owned(),
                id: model.to_owned(),
            },
        }
    }

    /// What the requests of `agent` go out on from now on ([`Outgoing::agent_route`]): what is told
    /// of it is then what its first request carries, whatever the Session changes to before that.
    pub fn start_agent(&self, agent: &AgentTurn) -> AgentRoute {
        let route = self.agent_route(agent);
        let Some((via, _)) = self.serving(agent) else {
            return route;
        };
        let settled = settles(&*via.provider, &via.credential, &route);
        let mut ran = agent.routes();
        let known = ran.iter().position(|ran| ran.on(&route.model.provider));
        let known = known.map(|at| ran.remove(at));
        let (settled, own) = match known {
            Some(known) => (known.settled, known.own),
            None => (settled, self.own.clone()),
        };
        ran.push(Ran {
            route: route.clone(),
            settled,
            via,
            own,
        });
        route
    }

    /// The name of the Model of `route`, a sub-agent's: its ID, with its Provider when that is
    /// none of the conversation's.
    pub fn told(&self, route: &AgentRoute) -> String {
        match self.own.contains(&route.model.provider) {
            true => route.model.id.clone(),
            false => route.model.qualified(),
        }
    }

    /// What `agent` and all it starts go out on: this, or beside it what serves the agent when
    /// that is another Provider. Nothing of the conversation goes with it, and nothing goes out on
    /// it once the yes that opened its route has ended.
    pub fn for_agent(self: &Arc<Self>, agent: &AgentTurn) -> Arc<Outgoing> {
        match self.serving(agent) {
            Some((route, model)) if route.provider.id() != self.answering() => {
                let lines = self.request.context.system.iter().take(2).cloned();
                let context = Context {
                    system: lines.collect(),
                    ..Context::default()
                };
                let to = (route.provider.clone(), route.credential.clone(), model);
                let mut own = self.beside(to);
                own.route = Some(route);
                own.request.context = Arc::new(context);
                Arc::new(own)
            }
            _ => self.clone(),
        }
    }

    /// The Provider that answers the requests of `agent`, or the Turn's without one.
    pub fn answering_for(&self, agent: Option<&AgentTurn>) -> String {
        let serving = agent.and_then(|agent| self.serving(agent));
        serving.map_or_else(
            || self.answering().to_owned(),
            |(route, _)| route.provider.id().to_owned(),
        )
    }

    /// What serves a request of `agent` now, or one that is no sub-agent's own: asked before each
    /// one goes, which it does not once the yes that opened its route has ended (ADR 0075).
    /// [`Route::guards`] asks again before each further attempt at it.
    fn dispatched(&self, agent: Option<&AgentTurn>) -> Result<(Route, String), TurnError> {
        let serving = match agent {
            Some(agent) => self.serving(agent),
            None => self.own_route(),
        };
        let to = agent.and_then(|agent| agent.to.as_ref());
        let (route, model) = serving.ok_or_else(|| match to {
            Some(to) => TurnError::Failed(to.unanswered.clone()),
            None => TurnError::Cut,
        })?;
        route.open()?;
        Ok((route, model))
    }

    /// The context window of the Model ID `model` on the Provider and account that answer the
    /// Turn, as [`Chat::context_window`] gives the Active Model's.
    pub fn context_window(&self, model: &str) -> Option<u64> {
        let (provider, credential, _) = self.responder()?;
        provider
            .compaction_limits(model, credential, None)
            .context_window
    }

    /// A tool may continue only on the exact account and Model that requested it.
    /// Never retry across Combo destinations or apply a helper Model override here.
    pub fn isolated(
        &self,
        request: Request,
        agent: Option<&AgentTurn>,
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        self.isolated_streaming(request, agent, &mut |_| {}, event, interrupt)
    }

    /// As [`Outgoing::isolated`], with each part of the reply told to `delta` as it streams.
    pub fn isolated_streaming(
        &self,
        mut request: Request,
        agent: Option<&AgentTurn>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let (via, model) = self.dispatched(agent)?;
        let own = agent.filter(|agent| agent.converses());
        let route = own.map(|agent| self.start_agent(agent));
        request.model = route.as_ref().map_or(model, |route| route.model.id.clone());
        if agent.is_some_and(|agent| agent.fork) {
            let summary = request.context.compacting;
            request.context = self.request.context.clone();
            if summary {
                Arc::make_mut(&mut request.context).compacting = true;
            }
        }
        let parent = self
            .turn
            .as_ref()
            .map_or("", |turn| turn.session_id.as_str());
        let turn = match own {
            Some(agent) => {
                let turn = agent.turn.get_or_init(|| {
                    let turn = RequestTurn::child(parent, &format!("agent:{}", agent.id));
                    Arc::new(agent.carrying(turn))
                });
                turn.clone()
            }
            // The conversation's own page goes out by [`Outgoing::helper`].
            None => Arc::new(RequestTurn::child(parent, "agent-web-fetch")),
        };
        let mut reply = self.sends(
            (&*via.provider, &via.credential),
            &mut request,
            delta,
            event,
            &via.guards(interrupt).for_turn(Some(turn)),
        );
        if let Err(TurnError::Answered(answer)) = &mut reply {
            let own = self.own.iter().any(|own| own == via.provider.id());
            answer.provider = (!own).then(|| via.provider.name().to_owned());
        }
        reply
    }

    /// Sends a sub-agent's short helper `request` within `bounds`, after this Turn's client line
    /// and identity line, to the Model ID `model` or, without one, the sub-agent's own, on the
    /// Provider and account that answer the Turn. It reuses no prompt cache.
    pub(crate) fn brief(
        &self,
        mut request: Request,
        model: Option<&str>,
        agent: &AgentTurn,
        bounds: Bounds,
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let (via, _) = self.dispatched(Some(agent))?;
        let own = self.agent_route(agent).model.id;
        model.unwrap_or(&own).clone_into(&mut request.model);
        let lines = self.request.context.system.iter().take(2);
        let lines: Vec<SystemBlock> = lines
            .map(|line| SystemBlock {
                cached: false,
                ..line.clone()
            })
            .collect();
        Arc::make_mut(&mut request.context)
            .system
            .splice(0..0, lines);
        let parent = self
            .turn
            .as_ref()
            .map_or("", |turn| turn.session_id.as_str());
        let turn = RequestTurn::child(parent, "agent-summary").bounded(bounds);
        self.sends(
            (&*via.provider, &via.credential),
            &mut request,
            &mut |_| {},
            event,
            &via.guards(interrupt).for_turn(Some(Arc::new(turn))),
        )
    }

    /// An approved helper request stays with the Provider already handling the Turn.
    pub fn helper<'a>(&'a self, prompt: &'a str) -> Option<Helper<'a>> {
        let helper = self.helper_for("web-fetch", prompt)?;
        Some(Helper {
            waits: true,
            ..helper
        })
    }

    pub fn helper_for<'a>(&'a self, role: &'static str, prompt: &'a str) -> Option<Helper<'a>> {
        let (provider, credential, model) = self.responder()?;
        let model = if provider.id() == "anthropic" {
            self.anthropic_fetch_model.as_deref().unwrap_or(model)
        } else {
            model
        };
        Some(Helper {
            turn: self.helper_turn(role),
            prompt,
            system: None,
            provider,
            credential,
            accounts: &self.accounts,
            waits: false,
            model: model.to_owned(),
        })
    }

    pub fn recipient(&self) -> &str {
        self.provider.id()
    }

    /// Whether the request goes through a Combo.
    pub fn is_combo(&self) -> bool {
        self.attempts.is_some()
    }

    /// The Provider that answers the request: a Combo's target that answered last in this Turn,
    /// otherwise the recipient.
    pub fn answering(&self) -> &str {
        match self.responder() {
            Some((provider, _, _)) => provider.id(),
            None => self.recipient(),
        }
    }

    /// The Model the request names, on the Provider it goes to.
    pub fn model(&self) -> ModelRef {
        ModelRef {
            provider: self.recipient().to_owned(),
            id: self.request.model.clone(),
        }
    }

    /// The Model that answered the Turn's last request: a Combo's target that answered last, or
    /// else the Model the request names, which a fallback changes.
    pub(super) fn answered_by(&self) -> ModelRef {
        match self.responder() {
            Some((provider, _, model)) => ModelRef {
                provider: provider.id().to_owned(),
                id: model.to_owned(),
            },
            None => self.model(),
        }
    }

    /// The messages the request carries: the history and the prompt.
    pub fn messages(&self) -> &[Message] {
        &self.request.messages
    }

    /// A main request after a complete tool exchange may cross the window
    /// during a Turn. Summarize on the route that actually answered that Turn.
    pub fn round_compaction(
        &self,
        settings: &AutoCompact,
        messages: &[Message],
        reported: ContextAnchor,
        transcript: Option<&Path>,
        interrupt: &Interrupt,
        compacting: impl Fn() + Sync,
    ) -> Option<Result<(Option<String>, Reply), TurnError>> {
        // The summary keeps the last tool exchange, so it needs a reply before that one: the
        // first Turn of a print run compacts after its second round, never after its first
        // (stock fix-compact-window sonnet55-two-rounds; n112 ac2-midturn-print, too_few_groups).
        let tail = crate::domain::journal::paired_tool_tail(messages)?;
        if settings.disabled
            || !messages[..tail].iter().any(|message| {
                matches!(message, Message::Assistant(_) | Message::AssistantBlocks(_))
            })
        {
            return None;
        }
        let (provider, credential, model) = self.responder()?;
        let limits = provider.compaction_limits(model, credential, settings.max_context);
        if !settings.reached(limits, context_size(messages, reported, 0)) {
            return None;
        }
        let mut request = self.request.clone();
        request.model = model.to_owned();
        request.messages = messages.to_vec();
        if let Some(inventory) = &self.inventory {
            request.tools = inventory.offered(model);
        }
        let mut request = condensing(request);
        compacting();
        Some(
            heartbeat(COMPACTING_STATUS_EVERY, &compacting, || {
                self.sends(
                    (provider, credential),
                    &mut request,
                    &mut |_| {},
                    &mut |_| {},
                    &interrupt.for_turn(self.helper_turn("compaction")),
                )
            })
            .map(|reply| {
                let summary = context::summary_message(&reply.text, transcript, messages);
                (summary, reply)
            }),
        )
    }

    /// Whether the history `messages` of the teammate `agent`, whose last reply `reported` its
    /// size, is summarized before its next Turn, on the route that serves it. The rule is the main
    /// conversation's, but for what turns only the automatic compaction off, which does not reach a
    /// teammate, and for how few replies are enough (fixtures/background/
    /// team-interrupt-120x40.json, t-compact, t-compact-off, t-compact-setting and
    /// t-compact-disabled).
    pub(super) fn condenses(
        &self,
        settings: &AutoCompact,
        agent: &AgentTurn,
        messages: &[Message],
        reported: ContextAnchor,
    ) -> bool {
        let Some((via, _)) = self.serving(agent).filter(|_| !settings.never) else {
            return false;
        };
        let model = self.agent_route(agent).model.id;
        let limits =
            (via.provider).compaction_limits(&model, &via.credential, settings.max_context);
        settings.past(limits, context_size(messages, reported, 0))
    }

    /// A persisted boundary makes deferred tool discovery start afresh.
    pub fn reset_after_compaction(&self) {
        if let Some(inventory) = &self.inventory {
            tools::judged(&inventory.judgement).discovery.compact();
        }
    }

    /// Sends the request, reports the reply's parts as they arrive, as the shell draws them, and
    /// returns the reply; `interrupt` ends it.
    pub fn run(
        &self,
        delta: &mut dyn FnMut(Delta),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        self.continue_with(&self.request.messages, delta, &mut |_| {}, interrupt)
    }

    /// Sends `messages` in place of the request's, to the same recipient and Model with the current
    /// tools: a request of the same Turn, such as one carrying tool results, which the Turn's
    /// dispatch check already covers. Reports the reply's parts to `delta` and the stream's events
    /// to `event` as they arrive, and returns the reply; `interrupt` ends it.
    pub fn continue_with(
        &self,
        messages: &[Message],
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let mut request = Request {
            messages: messages.to_vec(),
            ..self.request.clone()
        };
        // The environment occupies the second message. Keep the initial
        // plan instructions there on every request, even after approval
        // (plan-dialog-no-auto-outcomes-120x40.json, expected.requests).
        if messages.get(1).is_some_and(tools::plan::is_reminder) {
            if let (Some(Message::System(plan)), Some(environment)) = (
                request.messages.get_mut(1),
                Arc::make_mut(&mut request.context).environment.take(),
            ) {
                plan.push_str("\n\n");
                plan.push_str(&environment);
            }
        }
        let interrupt = &interrupt.for_turn(self.turn.clone());
        if let Some(attempts) = &self.attempts {
            let inventory = self.inventory.as_ref();
            let removed = &self.removed_images;
            return attempts.send(request, inventory, removed, delta, event, interrupt);
        }
        if let Some(inventory) = &self.inventory {
            request.tools = inventory.offered(&request.model);
        }
        self.sends(
            (&*self.provider, &self.credential),
            &mut request,
            delta,
            event,
            interrupt,
        )
    }
}

/// The characters a prompt needs, after trimming, to name its Session, counted as the reference
/// counts them, in UTF-16 units (chunk-7sw1rd8g.js `mjr`).
const TITLED_PROMPT: usize = 10;
/// The replies that are no title one prompt's text is asked with before it waits no more.
const UNUSABLE_REPLIES: u8 = 2;

/// A Session's requests for its title (f06/R16): it asks until one reply is a title, with at most
/// one request open, and the end of a Turn neither stops that request nor discards its reply
/// (title-cadence-120x40.json). Another conversation starts from the default value: dropping this
/// one stops its open request.
#[derive(Default)]
pub struct TitleRequests {
    open: Option<OpenTitle>,
    /// The route of a request that waits for its Combo's first reply.
    awaited: Option<TitleRoute>,
    /// The prompt's text that waits for its title: the open or awaited request's, or that of one
    /// that gave none.
    waiting: Option<Waiting>,
    titled: bool,
}

/// Where a Session's title request goes: the Turn's recipient, or with a Combo the target that
/// returns the Turn's first reply, which is not known when the prompt is submitted.
pub struct TitleRoute {
    /// Beside the Turn, to the destination its request was built for.
    route: Outgoing,
    /// A Combo's: its target takes that destination's place, once one has replied.
    first_reply: Option<routing::FirstReply>,
}

#[derive(Clone)]
struct Waiting {
    text: String,
    /// Whether the prompt that asked last brought this text, not an earlier one.
    own: bool,
    unusable_left: u8,
}

impl TitleRoute {
    /// Where a request about the Turn goes once it has ended: the destination its request was
    /// built for, or with a Combo the target that returned its first reply. None before that
    /// reply, or when the Provider may not be asked for a helper request.
    pub fn helper(self) -> Option<Outgoing> {
        let route = match self.first_reply {
            Some(first) => self.route.beside(first.get()?.clone()),
            None => self.route,
        };
        may_help(&route).then_some(route)
    }

    /// Whether [`TitleRoute::helper`] may give a route: a Combo's target is not known before
    /// its first reply.
    pub fn may_help(&self) -> bool {
        self.first_reply.is_some() || may_help(&self.route)
    }
}

/// ADR 0007: Anthropic needs a configured helper. Other Providers use their Active Model,
/// never Anthropic's helper variables.
fn may_help(route: &Outgoing) -> bool {
    route.recipient() != "anthropic" || route.anthropic_fetch_model.is_some()
}

struct OpenTitle {
    replies: std::sync::mpsc::Receiver<TitleReply>,
    stop: Interrupt,
}

impl Drop for OpenTitle {
    fn drop(&mut self) {
        self.stop.set();
    }
}

enum TitleReply {
    Titled(String),
    Unusable,
    Failed,
}

impl TitleRequests {
    /// Asks the Provider that `outgoing` goes to for the Session's title, for the submitted
    /// `prompt`, and reports whether a request was sent or, with a Combo, waits for the Turn's
    /// first reply ([`TitleRequests::send_awaited`]). A prompt of fewer than ten characters asks
    /// with the earlier text that still waits.
    pub fn ask(&mut self, outgoing: &Outgoing, prompt: &Message) -> bool {
        self.ask_on(outgoing.title_route(), prompt)
    }

    /// As [`TitleRequests::ask`], on a route taken before its Turn started.
    pub fn ask_on(&mut self, route: TitleRoute, prompt: &Message) -> bool {
        if self.titled || self.open.is_some() {
            return false;
        }
        let text = match prompt {
            Message::User(text) => Some(text),
            // A batch of waiting prompts carries one text block each; the first one names.
            Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
                Content::Text(text) if text != USER_INTERRUPT => Some(text),
                _ => None,
            }),
            _ => None,
        };
        let Some(text) = text.map(|text| text.trim()) else {
            return false;
        };
        let asked = if text.encode_utf16().count() >= TITLED_PROMPT {
            Waiting {
                text: text.to_owned(),
                own: true,
                unusable_left: UNUSABLE_REPLIES,
            }
        } else {
            match &self.waiting {
                Some(waiting) => Waiting {
                    own: false,
                    ..waiting.clone()
                },
                None => return false,
            }
        };
        // A route still awaited is an earlier Turn's, which ended without a reply.
        self.awaited = None;
        if route.first_reply.is_some() {
            self.awaited = Some(route);
        } else if !self.send(route.route, &asked.text) {
            return false;
        }
        self.waiting = Some(asked);
        true
    }

    /// Sends the awaited request, once its Combo has returned the Turn's first reply, to the
    /// target that returned it.
    pub fn send_awaited(&mut self) {
        let awaited = self.awaited.as_ref();
        let target = awaited.and_then(|awaited| awaited.first_reply.as_ref()?.get());
        let Some(target) = target.cloned() else {
            return;
        };
        let text = self.waiting.as_ref().map(|waiting| waiting.text.clone());
        if let (Some(awaited), Some(text)) = (self.awaited.take(), text) {
            self.send(awaited.route.beside(target), &text);
        }
    }

    /// Opens the title request for `text` on `route`, if its Provider may be asked.
    fn send(&mut self, route: Outgoing, text: &str) -> bool {
        if !may_help(&route) {
            return false;
        }
        let (send, replies) = std::sync::mpsc::channel();
        let stop = Interrupt::default();
        let cancel = stop.clone();
        let text = text.to_owned();
        // A thread that cannot start drops the sender, which reads as a failed request.
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = send.send(request_title(&route, &text, &cancel));
        });
        self.open = Some(OpenTitle { replies, stop });
        true
    }

    /// Whether a request waits for its reply to be taken.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Takes the open request's reply, if it has arrived, and returns the title it gave.
    pub fn take_title(&mut self) -> Option<String> {
        let reply = match self.open.as_ref()?.replies.try_recv() {
            Ok(reply) => reply,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => TitleReply::Failed,
        };
        self.open = None;
        match reply {
            TitleReply::Titled(title) => {
                self.titled = true;
                self.waiting = None;
                return Some(title);
            }
            TitleReply::Unusable => {
                self.waiting = self.waiting.take().and_then(|mut waiting| {
                    waiting.unusable_left -= 1;
                    (waiting.unusable_left > 0).then_some(waiting)
                });
            }
            TitleReply::Failed => {}
        }
        None
    }

    /// The conversation went back before a prompt: the open or awaited request and the waiting
    /// text are dropped, and the next prompt asks again (chunk-7efwbsvy.js
    /// `resetForConversation`).
    pub fn withdraw(&mut self) {
        self.open = None;
        self.awaited = None;
        self.waiting = None;
    }

    /// The prompt that asked last left the Session: what it asked with its own text is dropped,
    /// as [`TitleRequests::withdraw`] drops it. The text of an earlier prompt, which a prompt of
    /// fewer than ten characters asks with, is still in the Session and keeps its request.
    pub fn withdraw_own(&mut self) {
        if self.waiting.as_ref().is_some_and(|waiting| waiting.own) {
            self.withdraw();
        }
    }
}

/// The title request for `text` and what its reply was.
fn request_title(route: &Outgoing, text: &str, stop: &Interrupt) -> TitleReply {
    let prompt = format!(
        "Name this conversation in a few words in the user's language. \
         Return only a JSON object with a single string field called \"title\".\n\n\
         User prompt:\n{text}"
    );
    let Some(reply) = route
        .helper_for("title", &prompt)
        .and_then(|helper| helper.send(stop).ok())
    else {
        return TitleReply::Failed;
    };
    let title = serde_json::from_str::<serde_json::Value>(&reply.text)
        .ok()
        .and_then(|value| Some(value.get("title")?.as_str()?.trim().to_owned()));
    match title {
        Some(title) if !title.is_empty() && !title.contains(char::is_control) => {
            TitleReply::Titled(title)
        }
        _ => TitleReply::Unusable,
    }
}

pub struct Helper<'a> {
    turn: Option<Arc<RequestTurn>>,
    prompt: &'a str,
    system: Option<&'a str>,
    provider: &'a dyn Provider,
    credential: &'a Credential,
    accounts: &'a Accounts,
    /// Whether it waits while all accounts are used up, as one whose reply the Turn needs does.
    waits: bool,
    pub model: String,
}

impl<'a> Helper<'a> {
    pub fn recipient(&self) -> &str {
        self.provider.id()
    }

    /// The request with `system` as its system prompt, its reply asked for whole rather than
    /// streamed where the Provider can give it so.
    pub fn whole(mut self, system: &'a str) -> Self {
        self.system = Some(system);
        if let Some(turn) = self.turn.as_mut().and_then(Arc::get_mut) {
            turn.whole = true;
        }
        self
    }

    pub fn send(&self, interrupt: &Interrupt) -> Result<Reply, TurnError> {
        let request = Request {
            model: self.model.clone(),
            messages: vec![Message::User(self.prompt.to_owned())],
            tools: Vec::new(),
            context: Arc::new(Context {
                system: (self.system.iter())
                    .map(|text| SystemBlock {
                        text: (*text).to_owned(),
                        cached: false,
                    })
                    .collect(),
                ..Context::default()
            }),
        };
        let interrupt = &interrupt.for_turn(self.turn.clone());
        let ask = Ask {
            provider: self.provider,
            model: &self.model,
            interrupt,
            waits: self.waits,
        };
        (self.accounts).send(&ask, self.credential, &mut |key, _, content| {
            let mut event = |part: Event| {
                if !matches!(part, Event::Retry(_)) {
                    content.set(true);
                }
            };
            (self.provider).stream(&request, key, &mut |_| {}, &mut event, interrupt)
        })
    }
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outgoing")
            .field("recipient", &self.recipient())
            .field("request", &self.request)
            .finish()
    }
}

/// The chat's Providers, its credentials, the Providers the user has access to with their
/// catalogs, and the Session.
pub struct Chat {
    anthropic_fetch_model: Option<String>,
    credential_mask: CredentialMask,
    inspection_cache: inspection::Cache,
    subscriptions: Vec<(String, Billing)>,
    selected_accounts: Vec<(String, String, Credential)>,
    /// A change to the default in another terminal applies to a future Session.
    defaults: Vec<(String, Credential)>,
    combo: Option<ComboRun>,
    providers: Vec<Arc<dyn Provider>>,
    store: Box<dyn CredentialStore>,
    /// Credentials from the environment, for this process only, each with its variable: they
    /// take precedence over saved ones and are never saved (ADR 0002, ADR 0010).
    environment: Vec<(String, String, Credential)>,
    access: Vec<(String, Catalog)>,
    session: Session,
    session_id: Option<String>,
    inventory: Option<Inventory>,
    /// The context a submitted prompt's request carries.
    context: Arc<Context>,
    /// The Session's; another Session starts with none.
    removed_images: RemovedImages,
    /// The Session's sub-agents on other Providers; another Session starts with none.
    elsewhere: Elsewhere,
    accounts: Accounts,
    /// [`Chat::expect_reports`].
    reports: bool,
}

impl Chat {
    pub fn new(providers: Vec<Arc<dyn Provider>>, store: Box<dyn CredentialStore>) -> Chat {
        let credential_mask = CredentialMask::default();
        Chat {
            accounts: Accounts::new(store.saved_accounts(), credential_mask.clone()),
            anthropic_fetch_model: None,
            credential_mask,
            inspection_cache: Default::default(),
            subscriptions: Vec::new(),
            selected_accounts: Vec::new(),
            defaults: Vec::new(),
            combo: None,
            providers,
            store,
            environment: Vec::new(),
            access: Vec::new(),
            session: Session::default(),
            session_id: None,
            inventory: None,
            context: Arc::default(),
            removed_images: RemovedImages::default(),
            elsewhere: Elsewhere::default(),
            reports: false,
        }
    }

    /// Whether what works for the Session has something to report yet
    /// ([`tools::Actions::awaits_reports`]). It goes where the conversation goes, so with
    /// `reports` an empty Session changes its Provider by consent alone, as one with history does
    /// (ADR 0100). A Client that can ask says so before each [`Chat::choose`],
    /// [`Chat::select_combo`] and login.
    pub fn expect_reports(&mut self, reports: bool) {
        self.reports = reports;
    }

    /// [`Chat::expect_reports`], or a note of the conversation waits for the next prompt: what the
    /// person stopped, or the lines of a file that a rewind wrote back. A folder that the person
    /// added is none.
    fn has_reports(&self) -> bool {
        let mut notes = self.session.notes().iter();
        self.reports || notes.any(|note| !tools::tells_of_directories(note))
    }

    /// A Provider-owned helper override already resolved by the launch adapter (ADR 0042).
    pub fn with_anthropic_fetch_model(mut self, model: Option<String>) -> Self {
        self.anthropic_fetch_model = model;
        self
    }

    pub fn credential_mask(&self) -> &CredentialMask {
        &self.credential_mask
    }

    pub fn set_session_id(&mut self, id: &str) {
        if self.session_id.as_deref() != Some(id) {
            self.elsewhere.end(None);
        }
        self.session_id = Some(id.to_owned());
    }

    /// Follow the Session's available tools as policy and loaded definitions change.
    pub fn offer<E: tools::Effects>(&mut self, actions: &tools::Actions<E>) {
        let judgement = actions.judgement();
        let print =
            tools::judged(&judgement).entrypoint() == crate::domain::session::Entrypoint::Print;
        self.inventory = Some(Inventory {
            judgement,
            shell: actions.has_shell(),
            mcp_needs_auth: if print {
                actions.mcp_needs_auth()
            } else {
                Vec::new()
            },
        });
    }

    fn offered(&self) -> Vec<ToolSpec> {
        self.offered_for(self.model_id().unwrap_or_default())
    }

    fn offered_for(&self, model: &str) -> Vec<ToolSpec> {
        self.inventory
            .as_ref()
            .map(|inventory| inventory.offered(model))
            .unwrap_or_default()
    }

    /// The context of a request to `model` with the conversation's `messages`, whose environment
    /// message takes the texts of the first prompt.
    fn conversation_context(&self, model: &str, messages: &mut Vec<Message>) -> Arc<Context> {
        let mut context = self.request_context(model);
        if let Some(environment) = &mut Arc::make_mut(&mut context).environment {
            super::hooks::in_environment(messages, environment);
        }
        context
    }

    fn request_context(&self, model: &str) -> Arc<Context> {
        let mut context = self.context.clone();
        let judgement = self.inventory.as_ref().map(|i| tools::judged(&i.judgement));
        let announcement = judgement
            .as_ref()
            .and_then(|judgement| judgement.announcement_for(model));
        // sum-upto-middle: DELTA gets the announcement in request 9.
        // Request 10 replays it there, even after reopening. The adapter
        // inserts it once at the first fresh prompt while that prefix survives.
        if self.session.summarized_prefix {
            Arc::make_mut(&mut context).environment = announcement;
        } else {
            if let Some(environment) = &mut Arc::make_mut(&mut context).environment {
                self.session.restored_skills.prepend_to(environment);
                if let Some(judgement) = &judgement {
                    judgement.append_listings(environment, announcement.as_deref());
                    if !judgement.mcp_connecting.is_empty() {
                        environment.push_str(&format!(
                            "\n\nThese MCP servers are still connecting; their tools will be available after startup:\n{}",
                            judgement.mcp_connecting.join("\n")
                        ));
                    }
                }
            }
        }
        if let Some(judgement) = judgement
            .as_ref()
            .filter(|j| !j.mcp_instructions.is_empty())
        {
            let environment = Arc::make_mut(&mut context)
                .environment
                .get_or_insert_default();
            if !environment.is_empty() {
                environment.push_str("\n\n");
            }
            environment.push_str(&judgement.mcp_instructions);
        }
        if let Some(inventory) = self
            .inventory
            .as_ref()
            .filter(|i| !i.mcp_needs_auth.is_empty())
        {
            let environment = Arc::make_mut(&mut context)
                .environment
                .get_or_insert_default();
            if !environment.is_empty() {
                environment.push_str("\n\n");
            }
            environment.push_str(&format!(
                "These MCP servers need a sign-in before their tools can be used:\n{}\n\n\
                 This Session is not interactive, so the sign-in cannot run here. If the user's \
                 request depends on one of these servers, or they ask about it, tell them that \
                 the server needs a sign-in and that its tools are unavailable until then. \
                 Otherwise carry on with the request and do not mention these servers. Never \
                 ask the user for authorization codes, tokens or callback addresses.",
                inventory.mcp_needs_auth.join("\n")
            ));
        }
        context
    }

    pub fn register_public(&mut self, provider: Arc<dyn Provider>) {
        let id = provider.id().to_owned();
        if self.provider(&id).is_none() {
            self.providers.push(provider);
        }
        self.use_environment(&id, "public", Credential::api_key("public"));
        let _ = self.login(&id);
    }

    /// rewind-files-120x40.json. A files-only restore keeps the earlier tool results.
    /// Multiple hunks, hunks covering only part of a file and the context width
    /// were not measured. Use the same hunks as the edit preview.
    pub fn changed_on_disk(&mut self, change: &tools::Change) {
        use crate::domain::patch::{hunks, Kind};
        use std::fmt::Write;

        let mut note = format!(
            "Note: {} changed on disk since you last read it. That's usually deliberate, \
             so take it as the current state rather than reverting it; if the change looks \
             wrong, say so rather than undoing it yourself — otherwise no need to call it \
             out. Here are the relevant changes (shown with line numbers):",
            change.path.display()
        );
        let before = String::from_utf8_lossy(change.before.as_deref().unwrap_or_default());
        let after = String::from_utf8_lossy(&change.after);
        let mut offset = 0isize;
        for (i, hunk) in hunks(&before, &after).into_iter().enumerate() {
            if i > 0 {
                note.push_str("\n...");
            }
            let mut number = hunk.old_start as isize + offset;
            for line in hunk.lines {
                match line.kind {
                    Kind::Removed => {
                        offset -= 1;
                        continue;
                    }
                    Kind::Added => offset += 1,
                    Kind::Context => {}
                }
                write!(note, "\n{number}\t{}", line.text).unwrap();
                number += 1;
            }
        }
        self.session.note(Message::System(note));
    }

    /// Sends `context` with every submitted prompt from now on.
    pub fn set_context(&mut self, context: Context) {
        self.context = Arc::new(context);
    }

    pub fn note_prompt_context(&mut self, message: Message) {
        self.session.note(message);
    }

    /// Send a note after this prompt only. A refused prompt must not leave
    /// its note for the next submission.
    pub fn submit_with_note(&mut self, prompt: Message, note: Message) -> Result<Outgoing, Denied> {
        self.session.note(note.clone());
        let result = self.submit_message(prompt, &Mentioned::default());
        if result.is_err() {
            self.session.withdraw(&note);
        }
        result
    }

    /// Keeps `message` in the Session's history without a request: it goes with the next one.
    pub fn append_local(&mut self, message: Message) {
        self.session.append(message);
    }

    /// Takes back `message`, noted for the next prompt, which was not sent; whether it was noted.
    pub fn withdraw_prompt_context(&mut self, message: &Message) -> bool {
        self.session.withdraw(message)
    }

    /// Preserve the instruction and git reminders while restoring the tool list.
    pub fn refresh_tool_reminders(&mut self) {
        let offers_bash = self.offered().iter().any(|tool| tool.name == "Bash");
        let attribution = context::attribution_reminder();
        let reminders = &mut Arc::make_mut(&mut self.context).reminders;
        reminders.retain(|text| text != &attribution);
        if offers_bash {
            reminders.push(attribution);
        }
    }

    /// `dir` became a working directory of the Session (/add-dir). Before the Session's first
    /// request the environment message lists it; after one, that message stays as it was sent
    /// and the next prompt's request carries the comparator's environment update after the
    /// prompt, which the history keeps there (ADR 0048; evidence
    /// 1584c57c-c06a-4cd3-a62a-4ed1bdb9b278).
    pub fn add_directory(&mut self, dir: &Path) {
        if !self.session.is_empty() {
            let update = tools::directories_added(&[dir.to_path_buf()]);
            self.session.note(Message::System(update));
            return;
        }
        let mut context = (*self.context).clone();
        if let Some(environment) = &mut context.environment {
            *environment = context::with_directory(environment, dir);
        }
        self.context = Arc::new(context);
    }

    /// `dir` is no longer a working directory of the Session (the /permissions panel's Workspace
    /// tab): what [`Chat::add_directory`] would have told the Model and has not sent yet is taken
    /// back. What the comparator tells the Model of a folder removed is not measured.
    pub fn remove_directory(&mut self, dir: &Path) {
        let update = tools::directories_added(&[dir.to_path_buf()]);
        if self.session.withdraw(&Message::System(update)) || !self.session.is_empty() {
            return;
        }
        let mut context = (*self.context).clone();
        if let Some(environment) = &mut context.environment {
            *environment = context::without_directory(environment, dir);
        }
        self.context = Arc::new(context);
    }

    /// Sends `environment` as the environment message from now on: after /clear, the new
    /// Session's message names the working directories the previous one ended with. An update
    /// [`Chat::add_directory`] has not sent yet is dropped, as that message names its folder.
    pub fn set_environment(&mut self, environment: &crate::domain::context::Environment) {
        self.session.forget_notes();
        Arc::make_mut(&mut self.context).environment =
            Some(crate::domain::context::environment_text(environment));
    }

    /// Uses `credential`, from the environment variable `variable`, for `provider` in this
    /// process: before a saved one, and never saved.
    pub fn use_environment(&mut self, provider: &str, variable: &str, credential: Credential) {
        self.credential_mask.include(provider, &credential);
        self.environment.retain(|(id, _, _)| id != provider);
        self.environment
            .push((provider.to_owned(), variable.to_owned(), credential));
    }

    fn provider(&self, id: &str) -> Option<&Arc<dyn Provider>> {
        self.providers.iter().find(|provider| provider.id() == id)
    }

    /// The name of the Provider with this ID.
    pub fn name(&self, id: &str) -> Option<&str> {
        self.provider(id).map(|provider| provider.name())
    }

    /// The chat's Providers: each one's ID and name, in the order they were given.
    pub fn providers(&self) -> Vec<(String, String)> {
        self.providers
            .iter()
            .map(|provider| (provider.id().to_owned(), provider.name().to_owned()))
            .collect()
    }

    /// The label of the account selected for this Session for `provider`, if any.
    pub fn selected_label(&self, provider: &str) -> Option<&str> {
        self.selected_accounts
            .iter()
            .find(|(p, _, _)| p == provider)
            .map(|(_, label, _)| label.as_str())
    }

    /// The label a saved account of `provider` was stored under, never its secret.
    pub fn saved_account_label(&self, provider: &str, id: &str) -> Option<String> {
        self.store.account_label(provider, id)
    }

    /// The credential `provider` uses and where it comes from: the environment's before a saved
    /// one (ADR 0010).
    pub fn credential(&self, provider: &str) -> Result<Option<(Credential, Source)>, StoreError> {
        if let Some((_, _, key)) = self
            .selected_accounts
            .iter()
            .find(|(p, _, _)| p == provider)
        {
            return Ok(Some((key.clone(), key.saved_source())));
        }
        let environment = self.environment.iter().find(|(id, _, _)| id == provider);
        if let Some((_, variable, credential)) = environment {
            return Ok(Some((
                credential.clone(),
                Source::Environment(variable.clone()),
            )));
        }
        if let Some((_, key)) = self.defaults.iter().find(|(p, _)| p == provider) {
            return Ok(Some((key.clone(), key.saved_source())));
        }
        Ok(self.store.load(provider)?.map(|credential| {
            let source = credential.saved_source();
            (credential, source)
        }))
    }

    /// Each Provider's access as `auth status` reports it.
    pub fn access(&self) -> Vec<Access> {
        self.providers
            .iter()
            .map(|provider| Access {
                id: provider.id().to_owned(),
                name: provider.name().to_owned(),
                source: self
                    .credential(provider.id())
                    .map(|found| found.map(|(_, source)| source)),
            })
            .collect()
    }

    /// A catalog operation must observe the same account and environment approval as a Turn.
    pub fn catalog_credential(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        Ok(self
            .credential(provider)?
            .map(|(key, _)| key.track_rotation(&self.credential_mask)))
    }

    /// Logs in to `provider` with its credential and reads its catalog; no Session content is
    /// sent.
    pub fn login(&mut self, provider: &str) -> Result<LoggedIn, LoginError> {
        let found = self
            .provider(provider)
            .cloned()
            .ok_or_else(|| LoginError::UnknownProvider(provider.to_owned()))?;
        let name = found.name().to_owned();
        let (credential, _) = self
            .credential(provider)
            .map_err(|error| LoginError::Unreadable {
                name: name.clone(),
                reason: error.0,
            })?
            .ok_or_else(|| LoginError::NoCredential(name.clone()))?;
        self.credential_mask.include(provider, &credential);
        let credential = credential.track_rotation(&self.credential_mask);
        let catalog = found
            .connect(&credential)
            .map_err(|reason| LoginError::Failed {
                name: name.clone(),
                reason,
            })?;
        // What earlier work still reports needs consent before a Provider gets it: no Default Model.
        let default = catalog.default.as_deref().filter(|_| !self.has_reports());
        let login = self
            .session
            .login(provider, catalog.models.as_deref(), default);
        self.subscriptions.retain(|(id, _)| id != provider);
        if credential.authorization.is_some() {
            self.subscriptions
                .push((provider.into(), credential.plan_billing(provider)));
        }
        if credential.account_id.is_some()
            && !self.selected_accounts.iter().any(|(p, _, _)| p == provider)
        {
            self.defaults.retain(|(p, _)| p != provider);
            self.defaults.push((provider.to_owned(), credential));
        }
        self.gain_access(provider, catalog);
        Ok(LoggedIn { name, login })
    }

    fn gain_access(&mut self, provider: &str, catalog: Catalog) {
        self.access.retain(|(id, _)| id != provider);
        self.access.push((provider.to_owned(), catalog));
        self.elsewhere.connected(provider);
    }

    /// Logs in to every Provider that has a credential, as a launch does, and returns the logins
    /// that failed for another reason than a missing credential.
    pub fn login_all(&mut self) -> Vec<LoginError> {
        let ids: Vec<String> = self
            .providers
            .iter()
            .map(|provider| provider.id().to_owned())
            .collect();
        ids.iter()
            .filter_map(|id| match self.login(id) {
                Ok(_) | Err(LoginError::NoCredential(_)) => None,
                Err(error) => Some(error),
            })
            .collect()
    }

    /// Exercise legacy single-key profiles in the store and migration tests.
    #[cfg(test)]
    pub fn save_login(
        &mut self,
        provider: &str,
        credential: &Credential,
    ) -> Result<LoggedIn, LoginError> {
        let name = self
            .name(provider)
            .ok_or_else(|| LoginError::UnknownProvider(provider.to_owned()))?
            .to_owned();
        self.store
            .save(provider, credential)
            .map_err(|error| LoginError::NotSaved {
                name,
                reason: error.0,
            })?;
        self.defaults.retain(|(p, _)| p != provider);
        self.login(provider)
    }

    /// Logs out of `provider`: its saved credential is removed, its environment credential is
    /// no longer used in this process, and its access goes, with an Active Model there; the
    /// history stays. A saved credential that cannot be removed changes nothing.
    pub fn logout(&mut self, provider: &str) -> Result<(), LogoutError> {
        let selected = self
            .selected_accounts
            .iter()
            .find(|(p, _, _)| p == provider);
        let changed = selected.is_none() && self.defaults.iter().any(|(p, old)| {
            p == provider && !matches!(
                self.store.load(provider),
                Ok(Some(current)) if current.account_id == old.account_id && current.revision == old.revision
            )
        });
        if changed || self.combo.is_some() {
            return Err(LogoutError::NotRemoved {
                name: provider.to_owned(),
                reason: "Specify the saved account with /logout PROVIDER LABEL.".into(),
            });
        }
        let name = self
            .name(provider)
            .ok_or_else(|| LogoutError::UnknownProvider(provider.to_owned()))?
            .to_owned();
        match selected {
            Some((_, _, key)) => self.store.remove_selected(provider, key),
            None => self.store.remove(provider).map(|_| ()),
        }
        .map_err(|error| LogoutError::NotRemoved {
            name,
            reason: error.0,
        })?;
        self.selected_accounts.retain(|(p, _, _)| p != provider);
        self.environment.retain(|(id, _, _)| id != provider);
        self.defaults.retain(|(p, _)| p != provider);
        self.lose_access(provider);
        Ok(())
    }

    /// Revocation keeps the account pinned for local logout. Do not pick a different default.
    pub fn lose_access(&mut self, provider: &str) {
        self.elsewhere.lose(provider);
        self.accounts.lost(provider);
        self.subscriptions.retain(|(p, _)| p != provider);
        self.access.retain(|(id, _)| id != provider);
        self.session.lose(provider);
    }

    /// The approved environment source remains visible even with a saved Session choice.
    pub fn environment_variable(&self, provider: &str) -> Option<&str> {
        self.environment
            .iter()
            .find(|(p, _, _)| p == provider)
            .map(|(_, variable, _)| variable.as_str())
    }

    pub fn environment_credential(&self, provider: &str) -> Option<&Credential> {
        self.environment
            .iter()
            .find(|(p, _, _)| p == provider)
            .map(|(_, _, key)| key)
    }

    pub fn account_renamed(&mut self, provider: &str, id: &str, label: &str) {
        if let Some((_, selected, _)) = self
            .selected_accounts
            .iter_mut()
            .find(|(p, _, key)| p == provider && key.account_id.as_deref() == Some(id))
        {
            label.clone_into(selected);
        }
    }

    /// Returns whether the Session lost a route.
    pub fn account_removed(&mut self, provider: &str, id: &str) -> bool {
        let selected = self
            .selected_accounts
            .iter()
            .find(|(p, _, _)| p == provider);
        let current = selected.map(|(_, _, key)| key).or_else(|| {
            self.defaults
                .iter()
                .find(|(p, _)| p == provider)
                .map(|(_, key)| key)
        });
        let active = (selected.is_some() || self.environment_variable(provider).is_none())
            && current.and_then(|key| key.account_id.as_deref()) == Some(id);
        self.defaults
            .retain(|(p, key)| p != provider || key.account_id.as_deref() != Some(id));
        let participating = self
            .combo
            .as_ref()
            .is_some_and(|run| run.includes(provider, id));
        if participating {
            self.combo = None;
            // A removed fallback invalidates the whole plan. Never send the next
            // prompt using a default credential for the previous responder.
            if let Some(model) = self.session.active().cloned() {
                self.session.lose(&model.provider);
            }
        }
        if active || participating {
            self.elsewhere.lose(provider);
            self.accounts.lost(provider);
            self.selected_accounts.retain(|(p, _, _)| p != provider);
            self.access.retain(|(p, _)| p != provider);
            self.session.lose(provider);
        }
        active || participating
    }

    #[cfg(all(feature = "testing", windows))]
    pub fn selected_account(&self, provider: &str) -> Option<&str> {
        self.selected_accounts
            .iter()
            .find(|(p, _, _)| p == provider)
            .map(|(_, label, _)| label.as_str())
    }

    pub fn select_account(
        &mut self,
        provider: &str,
        label: &str,
        key: Credential,
    ) -> Result<LoggedIn, LoginError> {
        self.switch_account(provider, Some((label, key)))
    }

    pub fn select_environment(&mut self, provider: &str) -> Result<LoggedIn, LoginError> {
        if self.environment_credential(provider).is_none() {
            return Err(LoginError::NoCredential(provider.into()));
        }
        self.switch_account(provider, None)
    }

    fn switch_account(
        &mut self,
        provider: &str,
        saved: Option<(&str, Credential)>,
    ) -> Result<LoggedIn, LoginError> {
        let changes_recipient = !self.history().is_empty()
            && self
                .active()
                .is_some_and(|model| model.provider == provider)
            && (self.combo.is_some()
                || self
                    .credential(provider)
                    .ok()
                    .flatten()
                    .is_none_or(|(old, _)| {
                        old.account_id.as_ref()
                            != saved.as_ref().and_then(|(_, key)| key.account_id.as_ref())
                    }));
        let prior = self.selected_accounts.clone();
        let chosen = match &saved {
            Some((_, key)) => Some(key.clone()),
            None => self.environment_credential(provider).cloned(),
        };
        self.selected_accounts.retain(|(p, _, _)| p != provider);
        if let Some((label, key)) = saved {
            self.selected_accounts
                .push((provider.into(), label.into(), key));
        }
        let result = self.login(provider);
        if result.is_err() {
            self.selected_accounts = prior;
        } else {
            // A yes for the sub-agents was for the account in use then.
            self.elsewhere.end(Some(provider));
            self.accounts.chose(provider, chosen.as_ref());
            if changes_recipient {
                self.session.protect_transfer();
            }
            self.combo = None;
        }
        result
    }

    /// A logout that names no Provider (ADR 0035): of the active Provider, the Active Model's, as
    /// naming it would, or with no Active Model the Provider of the launch's configured Model
    /// when it alone lists that Model, with or without access. With neither, several connected
    /// Providers are listed and nothing is logged out (ADR 0035's owner edit); one connected
    /// Provider counts as active, and with none connected the first Provider does, as the single
    /// Provider of a one-Provider build does, so that the measured logout keeps its line (both
    /// proposed for Decide).
    pub fn logout_active(&mut self) -> Result<BareLogout, LogoutError> {
        let provider = match self.session.recipient() {
            Ok(provider) => provider,
            Err(Denied::NotLoggedIn(model)) if model.providers.len() == 1 => {
                model.providers[0].clone()
            }
            Err(_) => {
                let named = |provider: &Arc<dyn Provider>| {
                    (provider.id().to_owned(), provider.name().to_owned())
                };
                // Public access needs no sign-in and cannot identify an account to log out.
                let mut connected: Vec<(String, String)> = self
                    .providers
                    .iter()
                    .filter(|provider| {
                        provider.id() != "opencode-free" && self.has_access(provider.id())
                    })
                    .map(named)
                    .collect();
                if connected.is_empty() {
                    connected.extend(self.providers.first().map(named));
                }
                match connected.len() {
                    1 => connected.remove(0).0,
                    _ => return Ok(BareLogout::Unnamed(connected)),
                }
            }
        };
        self.logout(&provider)?;
        let name = self.name(&provider).unwrap_or_default().to_owned();
        Ok(BareLogout::LoggedOut(name))
    }

    /// The connected Providers' in-memory catalogs, without consulting the credential store.
    pub fn catalogs(&self) -> &[(String, Catalog)] {
        &self.access
    }

    /// A completed listing changes which bare IDs the connected account offers.
    pub fn update_listing(&mut self, provider: &str, models: Vec<String>) {
        if let Some((_, catalog)) = self.access.iter_mut().find(|(id, _)| id == provider) {
            catalog.models = Some(models);
        }
    }

    /// `model` is no longer offered.
    pub fn forget_model(&mut self, model: &ModelRef) {
        for (provider, catalog) in &mut self.access {
            if *provider == model.provider {
                if let Some(models) = &mut catalog.models {
                    models.retain(|id| *id != model.id);
                }
                if catalog.default.as_ref() == Some(&model.id) {
                    catalog.default = None;
                }
            }
        }
        self.session.remove_model(model);
    }

    /// Every Provider of the chat as a selection is resolved against it, in the chat's order: with
    /// access, the IDs its catalog lists; without, none read yet, so what it lists before its
    /// catalog is read: every ID, or for a Provider that lists only its catalog's, none.
    fn offers(&self) -> Vec<Offer<'_>> {
        self.providers
            .iter()
            .map(|provider| {
                let catalog = self.access.iter().find(|(id, _)| id == provider.id());
                Offer {
                    provider: provider.id(),
                    models: match catalog {
                        Some((_, catalog)) => catalog.models.as_deref(),
                        None => provider.unread(),
                    },
                    connected: catalog.is_some(),
                }
            })
            .collect()
    }

    pub fn has_access(&self, provider: &str) -> bool {
        self.access.iter().any(|(id, _)| id == provider)
    }

    /// The Model `selected` names, by the one resolver every caller uses (ADR 0036).
    pub fn resolve(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        let active = self.session.active().map(|model| model.provider.as_str());
        SelectedModel::parse(selected).resolve(active, &self.offers())
    }

    /// [`Chat::resolve`] as the chat stands now, for a caller that resolves later on another
    /// thread: a sub-agent's Model in print mode, whose run keeps its Providers.
    pub fn resolver(&self) -> impl Fn(&str) -> Result<ModelRef, Unresolved> + Send + Sync {
        let offers = Offers::of(self);
        move |selected| offers.resolve(selected)
    }

    /// [`Chat::resolver`] for the sub-agents of a conversation on `main`, the Model of the Turn
    /// (a Combo's target in use): a Model family the Agent tool offers names a Model of `main`'s
    /// Provider ([`ModelRef::family_member`]); a family that Provider lists no Model of keeps
    /// `main`, so a family never sends the conversation to another Provider (ADR 0001, amendment
    /// of 2026-12-24). Any other selection resolves as an ID, a Model of another Provider with
    /// the consent refusal it got before (spec f12-background-and-delegated-work R12).
    pub fn subagent_resolver(
        &self,
        main: &ModelRef,
    ) -> impl Fn(&str) -> Result<ModelRef, Unresolved> + Send + Sync {
        let (offers, main) = (Offers::of(self), main.clone());
        move |selected| offers.for_sub_agent(&main, selected)
    }

    /// The selection a launch makes whose main agent's definition names the Model `family`, where
    /// its other options name `otherwise`: a Model of that family on the Provider `otherwise` is
    /// on, as a sub-agent's family names one ([`Chat::subagent_resolver`]). `otherwise` stays
    /// where that Provider lists none, so a family sends no conversation to another Provider, and
    /// so does a Combo, which names its own Models.
    pub fn main_family(&self, family: &str, otherwise: &str) -> String {
        let offers = self.offers();
        let selection = SelectedModel::parse(otherwise);
        let (main, connected) = match selection.resolve(None, &offers) {
            Ok(main) => (main, true),
            Err(Unresolved::NotConnected(Unconnected { id, providers })) => {
                let provider = providers.into_iter().next().unwrap_or_default();
                (ModelRef { provider, id }, false)
            }
            Err(_) => return otherwise.to_owned(),
        };
        let offer = offers.iter().find(|offer| offer.provider == main.provider);
        match offer.and_then(|offer| main.family_member(family, offer.models)) {
            None => otherwise.to_owned(),
            Some(member) if member == main => otherwise.to_owned(),
            Some(member) if connected || selection.is_qualified() => member.qualified(),
            Some(member) => member.id,
        }
    }

    /// Who writes the progress summaries of the sub-agents launched on `outgoing` (ADR 0001,
    /// amendment of 2026-12-24): the haiku family of their Provider, as a sub-agent's family
    /// names a Model ([`Chat::subagent_resolver`]), or the sub-agent's own Model where that
    /// Provider lists none. Where the Anthropic helper variables name another Model (ADR 0042),
    /// or the requests go to a gateway that may not serve that family, the comparator takes no
    /// short request and forks the conversation (chunk-48dbct1s.js, `fgn`).
    pub fn label_writer(&self, outgoing: &Outgoing) -> Writer {
        let main = outgoing.answered_by();
        let gateway = (outgoing.responder())
            .is_some_and(|(provider, key, _)| !provider.serves_own_models(key));
        if gateway || main.provider == "anthropic" && self.anthropic_fetch_model.is_some() {
            return Writer::Fork;
        }
        let offers = self.offers();
        let offer = offers.iter().find(|offer| offer.provider == main.provider);
        let member = offer.and_then(|offer| main.family_member("haiku", offer.models));
        Writer::Short(member.map(|member| member.id))
    }

    /// Before restoring history, reuse a prompt's qualified Model only while its Provider
    /// is connected and still offers it. A stale route leaves the launch unchanged.
    pub fn recorded_available(&self, route: &str) -> bool {
        let selected = SelectedModel::parse(route);
        if !selected.is_qualified() {
            return false;
        }
        let offers = self.offers();
        let Ok(model) = selected.resolve(None, &offers) else {
            return false;
        };
        offers
            .iter()
            .any(|offer| offer.provider == model.provider && offer.lists(&model.id))
    }

    /// An explicit selection from the shell, which can ask for consent.
    pub fn choose(&mut self, selected: &str) -> Result<Choice, Unresolved> {
        let model = self.resolve(selected)?;
        // With history a note adds nothing to ask about: it goes with the same next prompt.
        let reports = match self.session.is_empty() {
            true => self.has_reports(),
            false => self.reports,
        };
        let choice = (self.session).choose_recipient(model, self.combo.is_some(), reports);
        if matches!(choice, Choice::Selected(_)) {
            self.combo = None;
        }
        Ok(choice)
    }

    /// A selection that cannot ask for consent: the launch's configured Model, in the shell or in
    /// print mode, resolved by the one resolver with no Provider active yet (ADR 0036). One that
    /// would need consent is refused and changes nothing. In an empty Session, a Model that only
    /// Providers without access list is kept as the launch's configured Model until a login gives
    /// access. Returns the ID of the Model selected.
    pub fn choose_headless(&mut self, selected: &str) -> Result<String, Refused> {
        let selection = SelectedModel::parse(selected);
        let model = match selection.resolve(None, &self.offers()) {
            Ok(model) => model,
            Err(Unresolved::NotConnected(model)) if self.session.is_empty() => {
                let id = model.id.clone();
                self.session.configure(model, selection.is_qualified());
                return Ok(id);
            }
            Err(unresolved) => return Err(Refused::Unresolved(unresolved)),
        };
        let target = match self.session.choose(model) {
            Choice::Selected(model) => return Ok(model.id),
            Choice::Confirm(consent) => {
                self.session.cancel();
                consent.target
            }
            Choice::Wait(target) => target,
        };
        let name = self.name(&target.provider).unwrap_or_default();
        Err(Refused::Consent {
            name: name.to_owned(),
            model: target,
        })
    }

    pub fn confirm(&mut self) -> Option<ModelRef> {
        let chosen = self.session.confirm()?;
        self.combo = None;
        Some(chosen)
    }

    pub fn cancel(&mut self) -> Option<ModelRef> {
        self.session.cancel()
    }

    /// [`Chat::submit_with`] with nothing attached.
    pub fn submit(&mut self, prompt: &str) -> Result<Outgoing, Denied> {
        self.submit_with(prompt, &Mentioned::default())
    }

    /// [`Chat::submit_message`] of a typed `prompt`.
    pub fn submit_with(&mut self, prompt: &str, mentioned: &Mentioned) -> Result<Outgoing, Denied> {
        self.submit_message(Message::User(prompt.to_owned()), mentioned)
    }

    /// The request for a submitted `prompt`, which starts its Turn: the history and the prompt,
    /// to the Active Model. The files its mentions attached, `mentioned`, go just before the
    /// prompt and join the history with it; the notices for files too large to attach open this
    /// request's environment message (fixtures/context/file-mentions-print.json).
    pub fn submit_message(
        &mut self,
        prompt: Message,
        mentioned: &Mentioned,
    ) -> Result<Outgoing, Denied> {
        let recipient = self.session.recipient()?;
        let attempts = self
            .combo
            .as_mut()
            .map(|c| c.attempts(self.session.is_empty(), self.store.as_ref()))
            .transpose()?;
        let (provider, credential, model_id) = if let Some(a) = &attempts {
            let (p, c, id) = a.first();
            (p, c, Some(id))
        } else {
            let (p, c) = self.route(&recipient)?;
            (p, c, None)
        };
        if let Some(inventory) = &self.inventory {
            let mut judgement = tools::judged(&inventory.judgement);
            if self.session.is_empty() {
                judgement.mcp_connecting = judgement.mcp_pending.clone();
            }
            let model = model_id
                .as_deref()
                .or_else(|| self.model_id())
                .unwrap_or_default();
            if let Some(announcement) = judgement.announce_sign_in(model) {
                self.session.note(Message::System(announcement));
            }
        }
        let mut messages = self.session.history().to_vec();
        let begins = messages.is_empty();
        let attached = mentioned.attached.clone();
        let model = self
            .session
            .submit_message(prompt.clone(), attached.clone(), &recipient)?;
        let model = model_id.unwrap_or(model.id);
        if !attached.is_empty() {
            messages.push(Message::Attached(attached));
        }
        crate::domain::session::push_prompt(&mut messages, prompt);
        messages.extend(self.session.carried().iter().cloned());
        let carried = self.session.carried().iter();
        let stopped_runs = carried.filter(|note| tools::workflow::tells_of_stop(note));
        let stopped_runs = stopped_runs.cloned().collect();
        let mut context = self.conversation_context(&model, &mut messages);
        if !mentioned.notices.is_empty() {
            context = Arc::new(context.as_ref().clone().with_notices(&mentioned.notices));
        }
        let tools = self.offered_for(&model);
        Ok(Outgoing {
            context_anchor: self.session.context_anchor,
            turn: self.session_id.clone().map(RequestTurn::new).map(Arc::new),
            inventory: self.inventory.clone(),
            attempts,
            own: self.own_providers(provider.id()),
            begins,
            provider,
            credential,
            anthropic_fetch_model: self.anthropic_fetch_model.clone(),
            removed_images: self.removed_images.clone(),
            accounts: self.accounts.clone(),
            route: None,
            stopped_runs,
            request: Request {
                model,
                messages,
                tools,
                context,
            },
        })
    }

    fn history_request(&self, model: ModelRef) -> Result<Outgoing, Denied> {
        let recipient = model.provider.as_str();
        let (provider, credential) = match &self.combo {
            Some(combo) => combo.responder(recipient).ok_or(Denied::AwaitingPrompt)?,
            None => self.route(recipient)?,
        };
        Ok(Outgoing {
            context_anchor: self.session.context_anchor,
            turn: self.session_id.clone().map(RequestTurn::new).map(Arc::new),
            inventory: None,
            attempts: None,
            own: self.own_providers(provider.id()),
            begins: false,
            provider,
            credential,
            anthropic_fetch_model: self.anthropic_fetch_model.clone(),
            removed_images: self.removed_images.clone(),
            accounts: self.accounts.clone(),
            route: None,
            stopped_runs: Vec::new(),
            request: Request {
                model: model.id,
                messages: self.session.history().to_vec(),
                tools: Vec::new(),
                context: Arc::default(),
            },
        })
    }

    /// The main conversation's request so far, as /subtask's fork carries it: the history with
    /// the context and the tools of the Session's Model, starting no Turn. An explicit command,
    /// so it may precede the first prompt (ADR 0026), as the comparator's /subtask does
    /// (fixtures/background/subtask-command-120x40.json, subtask-first).
    pub fn fork_request(&self) -> Result<Outgoing, Denied> {
        let mut outgoing = self.history_request(self.session.context_model()?)?;
        let model = outgoing.request.model.clone();
        outgoing.request.tools = self.offered_for(&model);
        outgoing.request.context =
            self.conversation_context(&model, &mut outgoing.request.messages);
        Ok(outgoing)
    }

    /// An explicit /compact runs on the current route without starting a Turn or
    /// releasing a pending first-transfer restriction (ADR 0026).
    pub fn compaction(&self, instructions: &str) -> Result<Option<Outgoing>, Denied> {
        if self.history().is_empty() {
            return Ok(None);
        }
        let mut outgoing = self.summary_request(
            "compaction",
            "Condense the conversation for the next turn.",
            instructions,
            None,
        )?;
        Arc::make_mut(&mut outgoing.request.context).compaction_attempts = 10;
        Ok(Some(outgoing))
    }

    /// Check the next main request's conversation size before recording its prompt.
    /// A summary is a helper on the existing route, subject to the same consent
    /// gate as the explicit command. Two completed exchanges supply the history
    /// to summarize while keeping the last answer verbatim.
    pub fn automatic_compaction(
        &self,
        settings: &AutoCompact,
        prompt: &Message,
        attached: &[context::Attachment],
    ) -> Option<PromptCompaction> {
        if settings.disabled || !enough_history(self.history()) {
            return None;
        }
        let model = self.session.context_model().ok()?;
        let (provider, credential) = self.route(&model.provider).ok()?;
        let limits = provider.compaction_limits(&model.id, &credential, settings.max_context);
        let pending_bytes = pending_bytes(prompt, attached);
        let tokens = context_size(self.history(), self.session.context_anchor, pending_bytes);
        if !settings.reached(limits, tokens) {
            return None;
        }
        let mut outgoing = self.compaction("").ok().flatten()?;
        Arc::make_mut(&mut outgoing.request.context).compaction_attempts = 8;
        Some(PromptCompaction {
            outgoing,
            pending_bytes,
        })
    }

    pub fn summarize(&self, context: &str, before: Option<usize>) -> Result<Outgoing, Denied> {
        let scope = if before.is_some() {
            "Condense this earlier part of the conversation for the next turn. The messages \
             after it are kept and will follow your summary."
        } else {
            "Condense the recent part of the conversation for the next turn: the messages after \
             the earlier context. The earlier context stays as it is and needs no summary."
        };
        self.summary_request("summary", scope, context, before)
    }

    fn summary_request(
        &self,
        role: &'static str,
        scope: &str,
        instructions: &str,
        before: Option<usize>,
    ) -> Result<Outgoing, Denied> {
        let prompt = summary_prompt(scope, instructions);

        let mut outgoing = self.history_request(self.session.context_model()?)?;
        outgoing.turn = outgoing.helper_turn(role);
        let model = outgoing.request.model.clone();
        let request = &mut outgoing.request;
        request.tools = self.offered_for(&model);
        if let Some(end) = before {
            request.messages.truncate(end);
        } else if role == "compaction"
            && crate::domain::journal::completed_tool_reply(&request.messages)
        {
            request.messages.pop();
        }
        request.context = self.conversation_context(&model, &mut request.messages);
        Arc::make_mut(&mut request.context).compacting = true;
        request.messages.push(Message::User(prompt));
        Ok(outgoing)
    }

    pub fn apply_summary(
        &mut self,
        boundary: &crate::domain::journal::RewindSummary,
        starts: &mut crate::domain::journal::Starts,
    ) {
        let mut history = self.history().to_vec();
        boundary.apply(&mut history, starts);
        self.restore_history(history, boundary.before || self.session.summarized_prefix);
    }

    pub fn restore_history(&mut self, history: Vec<Message>, summarized_prefix: bool) {
        self.restore(history);
        self.session.summarized_prefix = summarized_prefix;
    }

    pub fn restore_journal(&mut self, reopened: &crate::domain::journal::Reopened) {
        self.restore_history(reopened.history.clone(), reopened.summarized_prefix);
        self.restore_context(reopened);
    }

    fn restore_context(&mut self, reopened: &crate::domain::journal::Reopened) {
        self.session.context_anchor = reopened.context_anchor;
        let unanswered = crate::domain::journal::Record::NoResponse;
        if reopened.repairs.contains(&unanswered) {
            self.session.context_anchor.observe(Default::default());
        }
        self.session
            .restored_skills
            .clone_from(&reopened.restored_skills);
        // The pictures the journal's notices name stay replaced (chunk-apeq4vjx.js, `Q2`).
        let mut removed = self
            .removed_images
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        for record in &reopened.records {
            if let crate::domain::journal::Record::PicturesRemoved { removal, .. } = record {
                removed.again(removal);
            }
        }
    }

    /// The context sizes of a boundary that `summary` is about to make.
    pub fn compaction_metadata(
        &self,
        summary: &str,
        automatic: bool,
        duration: std::time::Duration,
        pending_bytes: usize,
    ) -> CompactionMetadata {
        CompactionMetadata::new(
            self.history(),
            self.session.context_anchor,
            summary,
            automatic,
            duration,
            pending_bytes,
        )
    }

    /// Apply the same boundary live as a restart reads from the journal.
    pub fn compact(&mut self, summary: String) -> Vec<&str> {
        self.session.compact(summary);
        if let Some(inventory) = &self.inventory {
            tools::judged(&inventory.judgement).discovery.compact();
        }
        self.session.restored_skills.names()
    }

    /// The adapter and the credential for a request to `recipient`, which needs access to it.
    fn route(&self, recipient: &str) -> Result<(Arc<dyn Provider>, Credential), Denied> {
        let provider = self.provider(recipient).cloned();
        let credential = self.credential(recipient).ok().flatten();
        match (provider, credential.map(|(credential, _)| credential)) {
            (Some(provider), Some(credential)) if self.has_access(recipient) => {
                Ok((provider, credential.track_rotation(&self.credential_mask)))
            }
            _ => Err(match self.session.active() {
                None => match self.session.recipient() {
                    Err(denied) => denied,
                    Ok(_) => Denied::NoModel,
                },
                Some(active) if active.provider != recipient => Denied::OtherProvider {
                    recipient: recipient.to_owned(),
                    active: active.provider.clone(),
                },
                Some(active) => Denied::NotLoggedIn(Unconnected {
                    id: active.id.clone(),
                    providers: vec![recipient.to_owned()],
                }),
            }),
        }
    }

    /// Remember only the last main reply, before helper and earlier round usage are added.
    pub fn remember_context(&mut self, anchor: ContextAnchor) {
        self.session.context_anchor = anchor;
    }

    /// The running Turn's reply completed as `reply`.
    pub fn finish(&mut self, reply: &str) {
        self.session.complete(reply);
        self.sync_combo();
    }

    /// The running Turn completed, adding `messages` after its prompt: its replies' blocks and
    /// the results that answered their tool uses.
    pub fn finish_with(&mut self, messages: Vec<Message>) {
        self.session.complete_with(messages);
        self.sync_combo();
    }

    pub fn retain_failed_turn(&mut self, saved: Vec<Message>) {
        let responded = !saved.is_empty();
        self.session.retain_failed_turn(saved);
        if responded {
            self.sync_combo();
        }
    }

    /// The running Turn ended without a reply.
    pub fn fail(&mut self) {
        self.session.fail();
    }

    /// The running Turn's prompt was taken back before its reply, with what `told` the Model
    /// beside it: the next prompt carries the environment update among that.
    pub fn take_back(&mut self, told: Vec<Message>) {
        self.fail();
        let update = told.into_iter().find(resuming::is_update);
        if let (Some(inventory), Some(Message::System(update))) = (&self.inventory, update) {
            tools::judged(&inventory.judgement).moved = Some(update);
        }
    }

    pub fn protect_transfer(&mut self) {
        self.session.protect_transfer();
    }

    /// The Session reopened from its journal holds `history`, which the next prompt's request
    /// carries before it, with no picture replaced: [`Chat::restore_journal`] then replaces again
    /// those the journal's records name.
    pub fn restore(&mut self, history: Vec<Message>) {
        self.session.restore(history);
        self.removed_images = RemovedImages::default();
    }

    /// The Session reopened from its journal holds `history`, as [`Chat::restore`] gives it, for
    /// a run that cannot ask for consent: a history the journal last sent to another Provider than
    /// the Active Model's, `route`, is refused, as a headless selection that needs consent is
    /// (ADR 0010, part 3), and nothing changes.
    pub fn reopen_headless(
        &mut self,
        reopened: &crate::domain::journal::Reopened,
    ) -> Result<(), Refused> {
        self.session
            .reopen(reopened.history.clone(), reopened.route.as_deref())
            .map_err(|consent| {
                let name = self.name(&consent.target.provider).unwrap_or_default();
                Refused::Consent {
                    name: name.to_owned(),
                    model: consent.target,
                }
            })?;
        self.removed_images = RemovedImages::default();
        self.session.summarized_prefix = reopened.summarized_prefix;
        self.restore_context(reopened);
        Ok(())
    }

    pub fn active(&self) -> Option<&ModelRef> {
        self.session.active()
    }

    /// The Active Model's local limit, without submitting a prompt.
    pub fn context_window(&self) -> Option<u64> {
        let model = self.active()?;
        let (provider, key) = self.route(&model.provider).ok()?;
        provider
            .compaction_limits(&model.id, &key, None)
            .context_window
    }

    /// The ID of the Session's Model: the Active Model's, or the launch's configured one's.
    pub fn model_id(&self) -> Option<&str> {
        self.session.model_id()
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<&ModelRef> {
        self.session.pending()
    }

    pub fn history(&self) -> &[Message] {
        self.session.history()
    }

    /// A Combo is selected even before its first destination responds.
    pub fn is_combo(&self) -> bool {
        self.combo.is_some()
    }

    /// Every distinct billing kind the Session's Model can dispatch to: one
    /// for a single Provider, the constituents for a Combo (so subscription
    /// warnings survive aggregation into `Mixed`).
    pub fn billing_kinds(&self) -> Vec<Billing> {
        if let Some(combo) = &self.combo {
            return combo.billing_kinds();
        }
        self.billing().into_iter().collect()
    }

    /// How requests to the Session's Model are billed: as its credential is, or by API usage while
    /// it has none, as the comparator labels its model without a key (evidence
    /// 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key).
    pub fn billing(&self) -> Option<Billing> {
        self.session.model_id()?;
        if let Some(combo) = &self.combo {
            return Some(combo.billing());
        }
        Some(self.active().map_or(Billing::ApiUsage, |model| {
            self.provider_billing(&model.provider)
        }))
    }

    /// The billing label for a route being previewed without changing the Active Model.
    pub fn provider_billing(&self, provider: &str) -> Billing {
        if provider == "opencode-free" {
            return Billing::Public;
        }
        self.subscriptions
            .iter()
            .find(|(id, _)| id == provider)
            .map_or(Billing::ApiUsage, |(_, billing)| *billing)
    }
}

#[cfg(test)]
mod tests;
