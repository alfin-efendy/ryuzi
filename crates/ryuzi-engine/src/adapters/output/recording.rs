//! Deterministic Provider adapters for tests: each records the requests it receives and the logins
//! it answers, and replies with fixed text, released one part at a time when gated.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::application::chat::accounts::{Known, SavedAccounts};
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::retry::Interrupt;
use crate::domain::account_limit::{self, Reached};
use crate::domain::action::Content;
use crate::domain::turn::{Event, Reply, Timeline, TurnError, Usage};

/// Saved accounts of one Provider for a test, with the user's switch, the limits a Combo remembers
/// and a clock that only the test moves.
pub struct Wallet {
    pub provider: &'static str,
    pub accounts: Mutex<Vec<Credential>>,
    pub on: AtomicBool,
    pub clock: AtomicU64,
    /// What was kept of limits: the account's identifier, the one Model it is about, and the limit.
    pub limits: Mutex<Vec<(String, Option<String>, Known)>>,
    /// The levels that a reading finds: the account's label, and until when it is used up.
    pub levels: Mutex<Vec<(String, u64)>>,
    /// The accounts whose plan is used up and that go on answering, by their labels, and whether that
    /// is known to be extra usage.
    pub extra: Mutex<Vec<(String, Reached, bool)>>,
    /// How often the accounts were read.
    pub read: AtomicU64,
}

impl Wallet {
    /// 2026-12-27 04:20 UTC, where the clock starts.
    pub const START: u64 = 1_798_345_200;

    /// The subscription saved as `label`: its identifier is `id-<label>` and its secret
    /// `secret-<label>`.
    pub fn account(label: &str) -> Credential {
        let secret = format!("secret-{label}");
        let grant = serde_json::json!({"plan_provider": "home", "access_token": secret});
        let key = Credential::oauth(grant, None).unwrap();
        Self::saved(label, key.with_access_token(secret))
    }

    /// The API key saved as `label`, with the same identifier and secret.
    pub fn key(label: &str) -> Credential {
        Self::saved(label, Credential::api_key(format!("secret-{label}")))
    }

    fn saved(label: &str, mut key: Credential) -> Credential {
        key.account_id = Some(format!("id-{label}"));
        key.account_label = Some(label.to_owned());
        key.revision = Some("rev".to_owned());
        key
    }

    pub fn new(provider: &'static str, labels: &[&str]) -> Arc<Wallet> {
        Arc::new(Wallet {
            provider,
            accounts: Mutex::new(labels.iter().map(|label| Self::account(label)).collect()),
            on: AtomicBool::new(true),
            clock: AtomicU64::new(Self::START),
            limits: Mutex::default(),
            levels: Mutex::default(),
            extra: Mutex::default(),
            read: AtomicU64::new(0),
        })
    }

    /// The account saved as `label` is known to be at a limit until `until`, of `model` alone when
    /// given: seen now, by its levels or as a refusal that was remembered.
    pub fn knows(&self, label: &str, model: Option<&str>, until: u64, levels: bool) {
        let known = Known {
            until,
            seen: self.now(),
            levels,
            of_model: levels || model.is_some(),
        };
        let one = (format!("id-{label}"), model.map(str::to_owned), known);
        self.limits.lock().unwrap().push(one);
    }

    /// The clock goes on by `seconds`, as it does while a machine sleeps.
    pub fn pass(&self, seconds: u64) {
        self.clock.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl SavedAccounts for Wallet {
    fn switches(&self, provider: &str) -> bool {
        provider == self.provider && self.on.load(Ordering::SeqCst)
    }

    fn accounts(&self, provider: &str) -> Vec<Credential> {
        self.read.fetch_add(1, Ordering::SeqCst);
        match provider == self.provider {
            true => self.accounts.lock().unwrap().clone(),
            false => Vec::new(),
        }
    }

    fn limits(&self, provider: &str, key: &Credential, model: &str) -> Vec<Known> {
        let limits = self.limits.lock().unwrap();
        (limits.iter())
            .filter(|(id, one, _)| {
                provider == self.provider
                    && key.account_id.as_ref() == Some(id)
                    && one.as_deref().is_none_or(|one| one == model)
            })
            .map(|(_, _, known)| known.clone())
            .filter(|known| known.until > self.now())
            .collect()
    }

    fn extra_usage(&self, _: &str, key: &Credential) -> Option<(Reached, bool)> {
        let extra = self.extra.lock().unwrap();
        let mut extra = extra
            .iter()
            .filter(|(_, reached, _)| reached.reset > Some(self.now()));
        let one = extra.find(|(label, _, _)| key.account_label.as_ref() == Some(label));
        one.map(|(_, reached, known)| (reached.clone(), *known))
    }

    fn read_levels(&self, _: &str, key: &Credential, _: &Interrupt) {
        for (label, until) in self.levels.lock().unwrap().iter() {
            if key.account_label.as_ref() == Some(label) {
                self.knows(label, None, *until, true);
            }
        }
    }

    fn remember(&self, _: &str, key: &Credential, model: &str, reached: &Reached) {
        let one = reached.family().map(|_| model);
        if let (Some(label), Some(reset)) = (&key.account_label, reached.reset) {
            self.knows(label, one, reset, false);
        }
    }

    fn now(&self) -> u64 {
        self.clock.load(Ordering::SeqCst)
    }

    fn when(&self, at: u64) -> String {
        account_limit::when(at, self.now(), |_| 7 * 3_600_000)
    }
}

/// One part of a scripted reply: what the Client is sent of it, or what the stream reports.
pub enum Piece {
    Delta(Delta),
    Event(Event),
}

/// The reply a request offered a held tool gets, or what it fails with.
pub type Queued = Result<Vec<Content>, TurnError>;

pub struct Recording {
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// The input tokens of the reply to the request with each prompt, in place of `input_tokens`.
    pub prompt_tokens: std::collections::HashMap<String, u64>,
    pub first_stop_reason: Option<String>,
    /// A reply of the `turns` with no content reports the follow-up an adapter sends for a reply
    /// with no visible output (ADR 0039).
    pub follow_up: bool,
    /// Its requests go to a gateway ([`Provider::serves_own_models`]).
    pub gateway: bool,
    /// It has no count request ([`Provider::counts_tokens`]).
    pub uncounted: bool,
    id: &'static str,
    name: &'static str,
    catalog: Catalog,
    /// The reply's text parts; `None` for '<name> reply <n>.' to the n-th request.
    pieces: Option<Vec<String>>,
    /// The text of each reply in turn, in one part, in place of the pieces.
    replies: Option<Vec<String>>,
    /// The parts of the reply in place of the pieces and the block's end, and the failure the
    /// message ends with, if any.
    script: Option<Vec<Piece>>,
    /// The content of each reply in turn, in place of the pieces: a reply with a tool use stops
    /// for tool use.
    turns: Option<Vec<Vec<Content>>>,
    /// The places in `turns` whose reply has gone to a request.
    taken: Mutex<Vec<usize>>,
    failure: Mutex<Option<TurnError>>,
    /// Each part, the block's end and the message's end wait for one release.
    gate: Mutex<Option<Receiver<()>>>,
    held: Mutex<std::collections::HashMap<String, Receiver<Vec<Content>>>>,
    /// The tool whose requests wait for these replies ([`Recording::hold_tool`]).
    offered: Option<(&'static str, Mutex<Receiver<Queued>>)>,
    /// The numbers of the requests that wait for them, in the order they came.
    waiting: Mutex<std::collections::VecDeque<usize>>,
    /// What the request with each prompt fails with ([`Recording::fail_prompt`]).
    failing: Mutex<std::collections::HashMap<String, TurnError>>,
    /// What each request on an account fails with ([`Recording::refuse`]).
    refusing: Mutex<std::collections::HashMap<String, TurnError>>,
    requests: Mutex<Vec<Request>>,
    /// The secret of each credential a login used.
    logins: Mutex<Vec<String>>,
    /// The secret of the credential each request was sent with, kept apart from the request.
    keys: Mutex<Vec<String>>,
    /// The text of each message a token count was asked for.
    counted: Mutex<Vec<String>>,
    /// The Model each token count named, and the limit it was given.
    counts: Mutex<Vec<(String, Option<Duration>)>>,
    /// The secret each token count was asked with.
    count_keys: Mutex<Vec<String>>,
}

impl Recording {
    /// A Provider whose catalog lists `models` and names `default`.
    pub fn new(
        id: &'static str,
        name: &'static str,
        models: &[&str],
        default: Option<&str>,
    ) -> Recording {
        Recording {
            input_tokens: 0,
            output_tokens: 0,
            prompt_tokens: Default::default(),
            first_stop_reason: None,
            follow_up: false,
            gateway: false,
            uncounted: false,
            id,
            name,
            catalog: Catalog {
                models: Some(models.iter().map(|id| id.to_string()).collect()),
                default: default.map(str::to_owned),
            },
            pieces: None,
            replies: None,
            script: None,
            turns: None,
            taken: Mutex::default(),
            failure: Mutex::new(None),
            gate: Mutex::new(None),
            held: Mutex::default(),
            offered: None,
            waiting: Mutex::default(),
            failing: Mutex::default(),
            refusing: Mutex::default(),
            requests: Mutex::new(Vec::new()),
            logins: Mutex::new(Vec::new()),
            keys: Mutex::new(Vec::new()),
            counted: Mutex::new(Vec::new()),
            counts: Mutex::default(),
            count_keys: Mutex::default(),
        }
    }

    /// The Provider replies with `pieces`, each sent only when released through the returned
    /// sender, then the block's end and the message's end, each released the same way.
    pub fn gated(mut self, pieces: &[&str]) -> (Recording, Sender<()>) {
        let (release, gate) = mpsc::channel();
        self.pieces = Some(pieces.iter().map(|piece| piece.to_string()).collect());
        self.gate = Mutex::new(Some(gate));
        (self, release)
    }

    /// The Provider answers the n-th request with `replies[n - 1]`, in one part.
    pub fn replying(mut self, replies: &[&str]) -> Recording {
        self.replies = Some(replies.iter().map(|reply| reply.to_string()).collect());
        self
    }

    /// The Provider streams `deltas`, each sent only when released through the returned sender,
    /// then ends the message, released the same way, failing with `failure` when there is one.
    pub fn scripted(
        self,
        deltas: Vec<Delta>,
        failure: Option<TurnError>,
    ) -> (Recording, Sender<()>) {
        self.streaming(deltas.into_iter().map(Piece::Delta).collect(), failure)
    }

    /// As [`Recording::scripted`], with the events a stream reports among its deltas.
    pub fn streaming(
        mut self,
        script: Vec<Piece>,
        failure: Option<TurnError>,
    ) -> (Recording, Sender<()>) {
        let (release, gate) = mpsc::channel();
        self.script = Some(script);
        self.failure = Mutex::new(failure);
        self.gate = Mutex::new(Some(gate));
        (self, release)
    }

    /// The Provider answers the n-th request with `turns[n - 1]`'s blocks, each streamed as the
    /// Anthropic adapter reports it: a tool use's start and its complete block, a text block's
    /// start, text and end. A reply with a tool use stops for tool use; later requests get
    /// '<name> reply <n>.'. A request held by its prompt ([`Recording::hold_prompt`]) takes the
    /// first reply with no content still free, the place its test keeps for it, and every other
    /// request the first reply still free: a held sub-agent's request and the requests of the
    /// conversation that launched it may arrive in either order.
    pub fn turns(mut self, turns: Vec<Vec<Content>>) -> Recording {
        self.turns = Some(turns);
        self
    }

    /// Hold the request with `prompt`, or the one that carries the result of the call of that ID,
    /// independently of concurrent requests.
    pub fn hold_prompt(&mut self, prompt: &str) -> Sender<Vec<Content>> {
        let (send, replies) = mpsc::channel();
        self.held.get_mut().unwrap().insert(prompt.into(), replies);
        send
    }

    /// Hold each request that is offered the tool `tool`, whatever its prompt, until the returned
    /// sender gives its reply, one for each in the order they came: it takes no turn.
    pub fn hold_tool(&mut self, tool: &'static str) -> Sender<Queued> {
        let (send, replies) = mpsc::channel();
        self.offered = Some((tool, Mutex::new(replies)));
        send
    }

    /// Fail the request with `prompt`, or the one that carries the result of the call of that ID,
    /// with `error`, whenever it arrives: it takes no turn.
    pub fn fail_prompt(&mut self, prompt: &str, error: TurnError) {
        let failing = self.failing.get_mut().unwrap();
        failing.insert(prompt.into(), error);
    }

    /// Every request on the account labelled `label` ([`Wallet::account`]) fails with `error`, or
    /// without one is answered again.
    pub fn refuse(&self, label: &str, error: Option<TurnError>) {
        let mut refusing = self.refusing.lock().unwrap();
        refusing.remove(&format!("secret-{label}"));
        refusing.extend(error.map(|error| (format!("secret-{label}"), error)));
    }

    pub fn shared(self) -> Arc<Recording> {
        Arc::new(self)
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    pub fn logins(&self) -> Vec<String> {
        self.logins.lock().unwrap().clone()
    }

    /// The secret each request was sent with, in order.
    pub fn keys(&self) -> Vec<String> {
        self.keys.lock().unwrap().clone()
    }

    /// The texts whose tokens were counted, in order.
    pub fn counted(&self) -> Vec<String> {
        self.counted.lock().unwrap().clone()
    }

    /// The Model each token count named, and the limit it was given, in order.
    pub fn counts(&self) -> Vec<(String, Option<Duration>)> {
        self.counts.lock().unwrap().clone()
    }

    /// The secret each token count was asked with, in order.
    pub fn count_keys(&self) -> Vec<String> {
        self.count_keys.lock().unwrap().clone()
    }

    fn wait(&self) {
        if let Some(gate) = self.gate.lock().unwrap().as_ref() {
            let _ = gate.recv();
        }
    }
}

impl Provider for Recording {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn serves_own_models(&self, _key: &Credential) -> bool {
        !self.gateway
    }

    fn counts_tokens(&self, _key: &Credential) -> bool {
        !self.uncounted
    }

    fn count_tokens(
        &self,
        model: &str,
        messages: &[crate::domain::session::Message],
        _tools: &[crate::application::tools::ToolSpec],
        key: &Credential,
        _stop: &Interrupt,
        limit: Option<Duration>,
    ) -> Result<Option<u64>, TurnError> {
        self.counts.lock().unwrap().push((model.to_owned(), limit));
        let key = key.secret().to_owned();
        self.count_keys.lock().unwrap().push(key);
        let mut counted = self.counted.lock().unwrap();
        for message in messages {
            if let crate::domain::session::Message::UserBlocks(blocks) = message {
                for block in blocks {
                    if let Content::Text(text) = block {
                        counted.push(text.clone());
                    }
                }
            }
        }
        Ok(None)
    }

    fn connect(&self, credential: &Credential) -> Result<Catalog, String> {
        self.logins
            .lock()
            .unwrap()
            .push(credential.secret().to_owned());
        Ok(self.catalog.clone())
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sent = Instant::now();
        self.keys
            .lock()
            .unwrap()
            .push(credential.secret().to_owned());
        let offered = (self.offered.as_ref())
            .filter(|(tool, _)| request.tools.iter().any(|offered| offered.name == *tool));
        let count = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request.clone());
            if offered.is_some() {
                self.waiting.lock().unwrap().push_back(requests.len());
            }
            requests.len()
        };
        let asked = match request.messages.last() {
            Some(
                crate::domain::session::Message::User(prompt)
                | crate::domain::session::Message::System(prompt),
            ) => Some(prompt),
            Some(crate::domain::session::Message::UserBlocks(blocks)) => match blocks.first() {
                Some(Content::ToolResult(result)) => Some(&result.tool_use_id),
                _ => None,
            },
            _ => None,
        };
        if let Some(error) = asked.and_then(|asked| self.failing.lock().unwrap().remove(asked)) {
            return Err(error);
        }
        if let Some(error) = self.refusing.lock().unwrap().get(credential.secret()) {
            self.waiting.lock().unwrap().retain(|other| *other != count);
            return Err(error.clone());
        }
        // A fork's directive ends the message that answers the call that started it.
        let directive = match request.messages.last() {
            Some(crate::domain::session::Message::UserBlocks(blocks)) => match blocks.last() {
                Some(Content::Text(text)) => text.rsplit_once("Directive: ").map(|(_, task)| task),
                _ => None,
            },
            _ => None,
        };
        let held = {
            let mut held = self.held.lock().unwrap();
            let asked = asked.and_then(|asked| held.remove(asked));
            asked.or_else(|| directive.and_then(|task| held.remove(task)))
        };
        let turns = self.turns.as_ref().filter(|_| offered.is_none());
        let slot = turns.map(|turns| {
            let mut taken = self.taken.lock().unwrap();
            let free = |slot: &usize| !taken.contains(slot);
            let placed = (held.is_some())
                .then(|| {
                    (0..turns.len())
                        .filter(free)
                        .find(|&slot| turns[slot].is_empty())
                })
                .flatten();
            let slot = placed.unwrap_or_else(|| (0..).find(free).unwrap());
            taken.push(slot);
            slot
        });
        let held = match (offered, held) {
            (Some((_, replies)), _) => {
                let first = || self.waiting.lock().unwrap().front() == Some(&count);
                while !first() && !interrupt.is_set() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let reply = match first() {
                    true => released(&replies.lock().unwrap(), interrupt),
                    false => Err(TurnError::Interrupted),
                };
                self.waiting.lock().unwrap().retain(|other| *other != count);
                reply?.transpose()?
            }
            (None, Some(receiver)) => released(&receiver, interrupt)?,
            (None, None) => None,
        };
        if let Some(content) = held
            .as_ref()
            .or_else(|| (self.turns.as_ref()).and_then(|turns| turns.get(slot?)))
        {
            let mut text = String::new();
            let mut tool_use = false;
            for block in content {
                match block {
                    Content::ToolUse(call) => {
                        tool_use = true;
                        delta(Delta::ToolStart(call.name.clone()));
                        delta(Delta::ToolUse(call.clone()));
                    }
                    Content::Text(piece) => {
                        text.push_str(piece);
                        delta(Delta::BlockStart { thinking: false });
                        delta(Delta::Text(piece.clone()));
                        delta(Delta::BlockEnd);
                    }
                    Content::Thinking { thinking, .. } => {
                        delta(Delta::BlockStart { thinking: true });
                        delta(Delta::Thinking(thinking.clone()));
                        delta(Delta::BlockEnd);
                    }
                    _ => {}
                }
            }
            if content.is_empty() && self.follow_up {
                // The follow-up request goes out only while the Turn is not interrupted.
                event(Event::FollowUp("Continue."));
                if interrupt.is_set() {
                    return Err(TurnError::Interrupted);
                }
            }
            let mut reply = answered(request, text, sent);
            reply.content = content.clone();
            let own = asked.and_then(|asked| self.prompt_tokens.get(asked));
            reply.usage.input_tokens = own.copied().unwrap_or(self.input_tokens);
            reply.usage.output_tokens = self.output_tokens;
            if tool_use {
                reply.stop_reason = Some("tool_use".to_owned());
            }
            if count == 1 && self.first_stop_reason.is_some() {
                reply.stop_reason.clone_from(&self.first_stop_reason);
            }
            return Ok(reply);
        }
        if let Some(script) = &self.script {
            let mut text = String::new();
            for part in script {
                self.wait();
                match part {
                    Piece::Event(part) => event(part.clone()),
                    Piece::Delta(part) => {
                        if let Delta::Text(piece) = part {
                            text.push_str(piece);
                        }
                        delta(part.clone());
                    }
                }
            }
            self.wait();
            return match self.failure.lock().unwrap().take() {
                Some(error) => Err(error),
                None => Ok(answered(request, text, sent)),
            };
        }
        let reply =
            |replies: &Vec<String>| replies.get(count - 1).cloned().map(|reply| vec![reply]);
        let pieces = self
            .pieces
            .clone()
            .or_else(|| self.replies.as_ref().and_then(reply))
            .unwrap_or_else(|| vec![format!("{} reply {count}.", self.name)]);
        let text = pieces.concat();
        for piece in pieces {
            self.wait();
            delta(Delta::Text(piece));
        }
        self.wait();
        delta(Delta::BlockEnd);
        self.wait();
        let mut reply = answered(request, text, sent);
        reply.usage.input_tokens = self.input_tokens;
        reply.usage.output_tokens = self.output_tokens;
        Ok(reply)
    }
}

/// What `held` gives, once it does, unless its sender is gone or `interrupt` is set first.
fn released<T>(held: &Receiver<T>, interrupt: &Interrupt) -> Result<Option<T>, TurnError> {
    loop {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        match held.recv_timeout(std::time::Duration::from_millis(10)) {
            Ok(content) => return Ok(Some(content)),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(None),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// The reply to a recorded request: its text, the request sent at `sent` and complete now.
fn answered(request: &Request, text: String, sent: Instant) -> Reply {
    let now = Instant::now();
    Reply {
        model: request.model.clone(),
        stop_reason: Some("end_turn".into()),
        refused: false,
        usage: Usage::default(),
        timeline: Timeline {
            sent,
            first_event: now,
            first_text: (!text.is_empty()).then_some(now),
            finished: now,
        },
        content: vec![Content::Text(text.clone())],
        text,
        requests: 1,
        after: None,
        cut_call: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::session::Message;

    fn send(provider: &Recording, prompt: &str) -> Reply {
        let request = Request {
            model: "one".into(),
            messages: vec![Message::User(prompt.into())],
            tools: Vec::new(),
            context: Arc::default(),
        };
        let key = Credential::api_key("probe-key");
        (provider.stream(
            &request,
            &key,
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        ))
        .unwrap()
    }

    /// A held sub-agent's request that arrives before its Client's next request leaves that
    /// request the reply meant for it: the shell starts a background sub-agent at its call, so
    /// either may arrive first.
    #[test]
    fn a_held_request_takes_its_own_place_whichever_arrives_first() {
        let text = |text: &str| vec![Content::Text(text.into())];
        let mut provider = Recording::new("anthropic", "Anthropic", &["one"], Some("one"))
            .turns(vec![text("MAIN_LAUNCHED"), vec![]]);
        let release = provider.hold_prompt("Say SUB_ALPHA.");
        let provider = provider.shared();
        let held = std::thread::spawn({
            let provider = provider.clone();
            move || send(&provider, "Say SUB_ALPHA.")
        });
        while provider.requests().is_empty() {
            std::thread::yield_now();
        }
        assert_eq!(send(&provider, "Go on.").content, text("MAIN_LAUNCHED"));
        release.send(text("SUB_ALPHA done")).unwrap();
        assert_eq!(held.join().unwrap().content, text("SUB_ALPHA done"));
    }
}
