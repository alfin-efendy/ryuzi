//! The Anthropic Messages API: one streamed request per prompt, carrying the history before it,
//! configured from the Provider's own environment variables (ADR 0008). Ryuzi identifies itself
//! with its own User-Agent and sends no other client's headers (ADR 0017); the user's own
//! `ANTHROPIC_CUSTOM_HEADERS` are sent after them. Claude subscription requests are the
//! ADR 0017 amendment's exception: they carry the first-party client identity the
//! subscription backend requires (`PLAN_USER_AGENT` below).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::net::Shutdown;
use std::time::Instant;

use serde_json::{json, Map, Value};

use super::http::{self, Endpoint};
use super::sse::read_events;
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::retry::{self, Interrupt, Streaming};
use crate::application::tools::{
    kept,
    web_search::{Domains, Search},
    ToolSpec,
};
use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::context::Context;
use crate::domain::model::{Offer, SelectedModel};
use crate::domain::session::Message;
use crate::domain::turn::{
    reminder, Answer, Block, Connection, Event, Limit, Part, Reply, Timeline, TurnError, Usage,
};

/// The Messages API version the request and stream follow.
const API_VERSION: &str = "2023-06-01";
/// The most output tokens a request allows until a Provider catalog supplies a Model's own limit
/// (M2). It is the value the comparator sends for a Model outside its catalog.
const MAX_OUTPUT_TOKENS: u64 = 32000;
/// Ryuzi's own User-Agent.
const USER_AGENT: &str = concat!("ryuzi/", env!("CARGO_PKG_VERSION"));

/// The headers the adapter or the HTTP client sets itself, which a custom header cannot repeat.
const OWN_HEADERS: [&str; 9] = [
    "Accept",
    "Content-Type",
    "User-Agent",
    "anthropic-version",
    "x-api-key",
    "Host",
    "Content-Length",
    "Transfer-Encoding",
    "Connection",
];

/// How the comparator's message for an `ANTHROPIC_CUSTOM_HEADERS` value it cannot send begins.
const INVALID_CUSTOM_HEADERS: &str =
    "Invalid ANTHROPIC_CUSTOM_HEADERS · Fix the environment variable";

/// The client identity a Claude subscription request presents (ADR 0017 amendment).
pub(super) const PLAN_USER_AGENT: &str = "claude-cli/2.1.337 (external, cli)";
const PLAN_VERSION: &str = "2.1.337";
/// Claude Code's build-fingerprint salt for the `cc_version` suffix.
const PLAN_FINGERPRINT_SALT: &str = "59cf53e54c78";

fn canonical_claude_model(model: &str) -> String {
    let lower = model.to_ascii_lowercase();
    let without_bracket = match lower.rfind('[') {
        Some(at) if lower.ends_with(']') => &lower[..at],
        _ => lower.as_str(),
    };
    without_bracket
        .rsplit('/')
        .next()
        .unwrap_or(without_bracket)
        .to_owned()
}

fn body_has_mid_conversation_system(body: &Value) -> bool {
    let Some(messages) = body.get("messages").and_then(Value::as_array) else {
        return false;
    };
    let mut saw_user = false;
    for message in messages {
        match message["role"].as_str() {
            Some("user") => saw_user = true,
            Some("system") if saw_user => return true,
            _ => {}
        }
    }
    false
}

/// Whether a system block, a tool or a message's content block asks for the one-hour cache time,
/// the only case the comparator sends `extended-cache-ttl` for.
fn body_has_one_hour_cache(body: &Value) -> bool {
    fn blocks(list: &Value) -> impl Iterator<Item = &Value> {
        list.as_array().into_iter().flatten()
    }
    blocks(&body["system"])
        .chain(blocks(&body["tools"]))
        .chain(blocks(&body["messages"]).flat_map(|message| blocks(&message["content"])))
        .any(|block| block["cache_control"]["ttl"].as_str() == Some("1h"))
}

/// The shape-matched `anthropic-beta` set Claude Code 2.1.337 sends, in its builder's order
/// (AUDIT.md M4; the recorded order in fixtures/print/json-result.json): the base list, then
/// `claude-code` for an agentic Haiku request, then the per-request flags. The full static
/// superset includes flags this build does not carry and omits newer ones; the set is selected
/// from the request shape instead. `mid-conversation-system` is generally available and never
/// sent.
pub(super) fn select_plan_beta(model: &str, body: &Value) -> String {
    let canonical = canonical_claude_model(model);
    let haiku = canonical.contains("haiku");
    let heavy = canonical.starts_with("claude-opus") || canonical.starts_with("claude-sonnet");
    let sonnet5 = canonical == "claude-sonnet-5" || canonical.starts_with("claude-sonnet-5-");
    let has_tools = body
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|tools| !tools.is_empty());
    let has_system = match body.get("system") {
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(blocks)) => !blocks.is_empty(),
        _ => false,
    };
    let full_agent = has_tools && has_system;
    let mid_conversation = body_has_mid_conversation_system(body);
    let structured = body["output_config"]["format"]["type"].as_str() == Some("json_schema")
        || body.get("response_format").is_some_and(Value::is_object);
    let fast = body["speed"].as_str() == Some("fast");
    let visible_thinking = !matches!(
        body["thinking"]["display"].as_str(),
        Some("summarized" | "updates")
    );

    let mut flags: Vec<&'static str> = Vec::new();
    let mut add = |flag: &'static str| {
        if !flags.contains(&flag) {
            flags.push(flag);
        }
    };
    if !haiku {
        add("claude-code-20250219");
    }
    add("oauth-2025-04-20");
    if model.to_ascii_lowercase().contains("[1m]") {
        add("context-1m-2025-08-07");
    }
    add("interleaved-thinking-2025-05-14");
    if visible_thinking {
        add("redact-thinking-2026-02-12");
    }
    add("context-management-2025-06-27");
    if structured {
        add("structured-outputs-2025-12-15");
    }
    add("prompt-caching-scope-2026-01-05");
    // Open point, not built: whether the comparator leaves it off its own Haiku helper requests.
    if haiku {
        add("claude-code-20250219");
    }
    if canonical == "claude-opus-5-5" || canonical.contains("fable-5-1") {
        add("per-turn-control-2026-07-01");
    }
    if !sonnet5 && (heavy || mid_conversation) {
        add("mid-conversation-tool-changes-2026-07-01");
    }
    if heavy {
        add("inline-tools-2026-09-15");
    }
    if heavy || full_agent {
        add("advisor-tool-2026-03-01");
    }
    add("thinking-token-count-2026-05-13");
    if heavy {
        add("advanced-tool-use-2025-11-20");
        add("effort-2025-11-24");
    }
    if fast {
        add("fast-mode-2026-02-01");
    }
    if body_has_one_hour_cache(body) {
        add("extended-cache-ttl-2025-04-11");
    }
    if full_agent {
        add("cache-diagnosis-2026-04-07");
    }
    flags.join(",")
}

/// The minimal beta set for subscription catalog requests (no model/tools/
/// system shape). Matches `select_plan_beta("", &json!({}))`.
pub(super) fn plan_catalog_beta() -> &'static str {
    "claude-code-20250219,oauth-2025-04-20,interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,context-management-2025-06-27,prompt-caching-scope-2026-01-05,thinking-token-count-2026-05-13"
}
pub(super) const PLAN_MESSAGES: &str = "/v1/messages?beta=true";
/// The base URL of the Anthropic API, which requests go to when `ANTHROPIC_BASE_URL` is unset.
pub(super) const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";

/// The Messages endpoint of one Anthropic-compatible server, or why this build cannot reach its
/// base URL, with the environment's key, if any, and the user's custom headers, or the message
/// that refuses them.
pub struct Anthropic {
    pub effort: super::catalog::Effort,
    pub betas: Option<String>,
    subscription: bool,
    endpoint: Result<Endpoint, String>,
    /// The `host:port` of the base URL when it is not the Anthropic API's own, which the
    /// comparator names in its messages for server errors.
    gateway: Option<String>,
    api_key: Option<String>,
    custom_headers: Result<Vec<(String, String)>, String>,
    /// A preset account UUID for tests, skipping the bootstrap fetch.
    bootstrap_account_uuid: Option<String>,
    /// A loopback bootstrap endpoint for tests in place of the Anthropic API's.
    bootstrap_endpoint: Option<Endpoint>,
    /// The OpenCode Free session when this adapter serves the free lane: its
    /// identity headers replace Ryuzi's own, and its endpoint uses the subscription TLS shape.
    free_session: Option<String>,
}

impl Anthropic {
    /// The Provider's ID (ADR 0020), as `<provider-id>::<model-id>` names it (ADR 0001).
    pub const PROVIDER: &str = "anthropic";

    /// Resolves a configured WebFetch helper on this Provider alone (ADR 0042).
    pub fn fetch_model(var: impl Fn(&str) -> Option<String>) -> Option<String> {
        let selector = [
            "ANTHROPIC_SMALL_FAST_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        ]
        .into_iter()
        .filter_map(var)
        .find(|id| !id.trim().is_empty())?;
        SelectedModel::parse(selector.trim())
            .resolve(
                Some(Self::PROVIDER),
                &[Offer {
                    provider: Self::PROVIDER,
                    models: None,
                    connected: true,
                }],
            )
            .ok()
            .map(|model| model.id)
    }

    /// The adapter as `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL` and `ANTHROPIC_CUSTOM_HEADERS`
    /// configure it, looked up by `var`; an empty value counts as unset. The shell's Provider
    /// even without a key. Invalid endpoint URLs fail before anything is sent.
    pub fn new(var: impl Fn(&str) -> Option<String>) -> Anthropic {
        let var = |name| var(name).filter(|value: &String| !value.is_empty());
        let base_url = var("ANTHROPIC_BASE_URL").unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let endpoint = Endpoint::parse(&base_url)
            .ok_or_else(|| "Invalid Anthropic base URL. Use HTTP or HTTPS.".to_owned());
        Anthropic {
            effort: Default::default(),
            betas: None,
            subscription: false,
            gateway: endpoint.as_ref().ok().map(Endpoint::host_header),
            endpoint,
            api_key: var("ANTHROPIC_API_KEY"),
            custom_headers: custom_headers(&var("ANTHROPIC_CUSTOM_HEADERS").unwrap_or_default()),
            bootstrap_account_uuid: None,
            bootstrap_endpoint: None,
            free_session: None,
        }
    }

    /// Marks this adapter as the OpenCode Free lane for `session`: the upstream
    /// accepts only the CLI's identity (v2 User-Agent, Bearer public, session
    /// headers) over the subscription TLS handshake.
    pub fn opencode_free(mut self, session: String) -> Self {
        if let Ok(endpoint) = &mut self.endpoint {
            endpoint.use_subscription_tls();
        }
        self.free_session = Some(session);
        self
    }

    fn subscription(&self) -> Self {
        Self {
            subscription: true,
            effort: self.effort.clone(),
            ..Self::new(|_| None)
        }
    }

    /// Whether the configured HTTP or HTTPS endpoint parsed successfully.
    pub fn reachable(&self) -> bool {
        self.endpoint.is_ok()
    }

    /// The environment's key, which is kept for this process only (ADR 0010).
    pub fn credential(&self) -> Option<Credential> {
        self.api_key.clone().map(Credential::api_key)
    }

    /// Sends `request` with `api_key`, reports each part of the reply to `delta` and the stream's
    /// events to `event` as they arrive, and reads the reply to its end. A reply with no visible
    /// output is followed up once, with the same messages and the follow-up's text, and the Turn's
    /// reply is the follow-up's (ADR 0039). Each request is retried before response content as
    /// ADR 0009 rules (ADR 0040).
    fn send(
        &self,
        request: &Outbound<'_>,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let effort = self
            .effort
            .level(Self::PROVIDER, request.model)
            .map_err(TurnError::Invalid)?;
        let mut exchange = Exchange {
            effort: effort.as_deref(),
            request,
            follow_up: None,
            credential,
            streaming: Streaming::On,
            thinking: if self.subscription {
                plan_thinking_for(request.model)
            } else {
                thinking_for(request.model)
            },
        };
        let reply = match self.attempts(&exchange, delta, event, interrupt) {
            Ok(reply) => reply,
            Err(error) => {
                // A model that rejects `thinking: disabled` names its replacement (see
                // `Thinking`): send the request again with that type, once.
                let required = match &error {
                    TurnError::Answered(answer)
                        if request.search.is_none()
                            && !(credential.combo && answer.account_refused) =>
                    {
                        Thinking::required(&answer.message)
                    }
                    _ => None,
                };
                match required {
                    Some(required) if required != exchange.thinking => {
                        remember_thinking(request.model, required);
                        exchange.thinking = required;
                        self.attempts(&exchange, delta, event, interrupt)?
                    }
                    _ => return Err(error),
                }
            }
        };
        if request.search.is_some() {
            return Ok(reply);
        }
        let Some(follow_up) = reply.follow_up() else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        exchange.follow_up = Some(follow_up);
        let next = self.attempts(&exchange, delta, event, interrupt)?;
        Ok(reply.followed_by(next))
    }

    /// Sends `request` with the retries ADR 0009 allows before response content, reporting each
    /// wait to `delta` and `event`, and to `delta` each time the request goes out again.
    fn attempts(
        &self,
        request: &Exchange<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sinks = RefCell::new((delta, event));
        let mut first = true;
        retry::send(
            interrupt,
            &mut |streaming| {
                let mut sinks = sinks.borrow_mut();
                let (delta, event) = &mut *sinks;
                if !std::mem::take(&mut first) {
                    delta(Delta::Resent);
                }
                let attempt = Exchange {
                    streaming,
                    ..*request
                };
                self.exchange(&attempt, *delta, *event, interrupt)
            },
            &mut |retrying| {
                let mut sinks = sinks.borrow_mut();
                (sinks.0)(Delta::Retry(retrying.clone()));
                (sinks.1)(Event::Retry(retrying.clone()));
            },
        )
    }

    /// One attempt at one request of a Turn: its messages and tools, with `follow_up`'s text after
    /// the prompt when there is one, streamed or not. A custom header value that cannot be sent,
    /// or a base URL this build cannot reach, refuses the turn before any request. A failure
    /// before any response content says how the request failed, for the retry rules. Once the
    /// message has started, a connection that ends before the message is complete, by a reset or
    /// an orderly close, drops the Turn, which is not re-sent (ADR 0009). `interrupt` closes the
    /// connection.
    fn exchange(
        &self,
        exchange: &Exchange<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let Exchange {
            effort,
            request,
            follow_up,
            credential,
            streaming,
            thinking,
        } = *exchange;
        // The free lane refuses `stream: false`; even the unstreamed last resort
        // goes out streamed and is reassembled from the stream.
        let streaming = if self.free_session.is_some() {
            Streaming::On
        } else {
            streaming
        };
        let model = request.model;
        let custom_headers = self
            .custom_headers
            .as_ref()
            .map_err(|message| TurnError::Invalid(message.clone()))?;
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let mut body = request_body(request, follow_up, streaming);
        let settings = self.effort.levels(Self::PROVIDER, model);
        if effort.is_some()
            || settings.max_output_tokens.is_some()
            || thinking != Thinking::Disabled
            || self.subscription
        {
            let mut json: Value = serde_json::from_str(&body).map_err(|e| failed(e.to_string()))?;
            // `Effort::level` decides, the Model's default included, on a subscription as with
            // a key; a Model without effort gets no member.
            if let Some(effort) = effort {
                json["output_config"] = json!({"effort":effort});
            } else if self.subscription
                && thinking == Thinking::Adaptive
                && json.get("output_config").is_none()
            {
                // No default is known for this Model: the comparator's last resort.
                json["output_config"] = json!({"effort": "high"});
            }
            if let Some(max) = settings.max_output_tokens {
                json["max_tokens"] = json!(max);
            }
            // The search body has no thinking member to rewrite.
            if thinking != Thinking::Disabled && request.search.is_none() {
                json["thinking"] = json!({"type": thinking.name()});
                if self.subscription && thinking == Thinking::Adaptive {
                    json["context_management"] = json!({
                        "edits": [{"type": "clear_thinking_20251015", "keep": "all"}]
                    });
                }
            }
            order_body(&mut json);
            body = json.to_string();
        }
        let mut tool_names: HashMap<String, String> = HashMap::new();
        let mut session_id = String::new();
        // One decision, shared by the subscription body and the beta header: a
        // system turn is kept only on a model that accepts mid-conversation
        // system messages, with tools offered and a top-level system prompt.
        let keeps_system_turns = (model.starts_with("claude-opus")
            || model.starts_with("claude-fable")
            || model.starts_with("claude-sonnet-5-5")
            || model.starts_with("claude-haiku-5-5"))
            && !request.context.system.is_empty()
            && !request.tools.is_empty()
            && request.has_system_turn();
        if self.subscription {
            let device_id = plan_device_id(credential);
            session_id = plan_session_id(&device_id);
            let account_uuid = plan_account_uuid(
                &device_id,
                credential.secret(),
                Some(interrupt),
                self.bootstrap_account_uuid.as_deref(),
                self.bootstrap_endpoint.as_ref(),
            );
            if interrupt.is_set() {
                return Err(TurnError::Interrupted);
            }
            body = subscription_body(
                &body,
                &device_id,
                &account_uuid,
                &session_id,
                keeps_system_turns,
                &mut tool_names,
            )
            .map_err(failed)?;
        }
        let beta = if self.subscription {
            serde_json::from_str::<Value>(&body)
                .map(|value| select_plan_beta(model, &value))
                .unwrap_or_else(|_| plan_catalog_beta().to_owned())
        } else {
            String::new()
        };
        let client_request_id = super::history::new_session_id();
        let mut headers = vec![
            ("Accept", "application/json"),
            ("Content-Type", "application/json"),
            ("anthropic-version", API_VERSION),
        ];
        let authorization;
        if self.subscription {
            let token = credential.secret();
            if token.is_empty() || !token.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(TurnError::Invalid("Invalid Claude access token.".into()));
            }
            authorization = format!("Bearer {token}");
            headers.push(("Authorization", authorization.as_str()));
            headers.push(("anthropic-beta", beta.as_str()));
            headers.push(("User-Agent", PLAN_USER_AGENT));
            headers.push(("anthropic-dangerous-direct-browser-access", "true"));
            headers.push(("x-app", "cli"));
            headers.push(("x-stainless-runtime-version", "v26.12.1"));
            headers.push(("x-stainless-package-version", "0.128.0"));
            headers.push(("x-stainless-runtime", "node"));
            headers.push(("x-stainless-lang", "js"));
            headers.push(("x-stainless-arch", stainless_arch()));
            headers.push(("x-stainless-os", stainless_os()));
            headers.push(("x-stainless-timeout", "600"));
            headers.push(("x-stainless-retry-count", "0"));
            headers.push(("x-claude-code-session-id", session_id.as_str()));
            headers.push(("x-client-request-id", client_request_id.as_str()));
            headers.push(("accept-encoding", "gzip, deflate, br"));
            headers.push(("connection", "keep-alive"));
        } else if let Some(session) = self.free_session.as_deref() {
            authorization = format!("Bearer {}", credential.secret());
            headers.push(("Authorization", authorization.as_str()));
            headers.push(("User-Agent", super::opencode::FREE_USER_AGENT));
            headers.push(("x-opencode-client", "cli"));
            headers.push(("x-opencode-session", session));
            headers.push(("x-opencode-session-id", session));
            headers.push(("x-session-affinity", session));
            headers.push(("x-session-id", session));
            headers.push(("x-opencode-project", "global"));
            if let Some(betas) = self.betas.as_deref().or(settings.betas.as_deref()) {
                headers.push(("anthropic-beta", betas));
            }
        } else {
            headers.push(("User-Agent", USER_AGENT));
            headers.push(("x-api-key", credential.secret()));
            if let Some(betas) = self.betas.as_deref().or(settings.betas.as_deref()) {
                headers.push(("anthropic-beta", betas));
            }
        }
        headers.extend(
            custom_headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        let target = endpoint.target(if self.subscription {
            PLAN_MESSAGES
        } else {
            "/v1/messages"
        });
        let sent = Instant::now();
        let mut connected = |stream: &std::net::TcpStream| {
            if let Ok(stream) = stream.try_clone() {
                interrupt.on_set(Box::new(move || {
                    let _ = stream.shutdown(Shutdown::Both);
                }));
            }
        };
        let outcome = http::post(endpoint, &target, &headers, body.as_bytes(), &mut connected)
            .map_err(http::unreached)
            .and_then(|response| {
                let model_limit = if self.subscription {
                    None
                } else {
                    super::quota::observe(Self::PROVIDER, credential, model, &response)
                };
                let mut request_id = request_id(|name| response.header(name));
                // The account's own limit, with when it resets, when a subscription's 429 is it.
                let mut account_limit = None;
                if self.subscription {
                    request_id = request_id.map(|id| id.replace(credential.secret(), "[redacted]"));
                    let now = unix_now();
                    // An answer without levels still clears a claimed exhaustion, as on ChatGPT.
                    let levels = plan_levels(|name| response.header(name), now)
                        .or((response.status == 200).then_some((None, None)));
                    if let Some((session, weekly)) = levels {
                        super::plan::observe(
                            Self::PROVIDER,
                            credential,
                            response.status == 200,
                            session,
                            weekly,
                        );
                    }
                    if response.status == 429
                        && PLAN_LIMIT_HEADERS
                            .iter()
                            .any(|name| response.header(name).is_some())
                    {
                        account_limit = Some(
                            plan_seconds(response.header("anthropic-ratelimit-unified-reset"))
                                .and_then(|reset| plan_reset(reset, now)),
                        );
                    }
                }
                if response.status != 200 {
                    let mut error = self.answer(response, request_id);
                    if let (TurnError::Answered(answer), Some(reset)) = (&mut error, account_limit)
                    {
                        // Waiting does not lift the account's own limit: the request is final, as
                        // the first-party client leaves it. Its enterprise exception needs the
                        // plan, which is not known here, so every plan stops.
                        answer.should_retry = Some("false".into());
                        let claim = answer.limit.take().map(|limit| limit.claim);
                        let claim = claim.unwrap_or_default();
                        answer.limit = (!claim.is_empty() || reset.is_some())
                            .then_some(Limit { claim, reset });
                    }
                    if let TurnError::Answered(answer) = &mut error {
                        answer.account_refused &= self.free_session.is_none();
                        if credential.combo && answer.account_refused {
                            answer.should_retry = Some("false".into());
                        }
                        if credential.combo {
                            answer.limit = answer.limit.take().or(model_limit);
                        } else if answer
                            .limit
                            .as_ref()
                            .is_some_and(|limit| limit.claim.is_empty())
                        {
                            // A reset without a named claim is only a Combo scheduling hint.
                            answer.limit = None;
                        }
                    }
                    return Err(error);
                }
                match streaming {
                    Streaming::On => {
                        let mut stream = Stream::new(sent, model, request_id);
                        stream.search = request.search.map(|_| SearchResults::default());
                        stream.tools = request.tools.to_vec();
                        stream.tool_names = tool_names.clone();
                        let result = read_events(response.body(), |data| {
                            if interrupt.is_set() {
                                return Err(TurnError::Interrupted);
                            }
                            stream.apply(data, delta, event)
                        });
                        if interrupt.is_set() {
                            if let Some(part) = stream.interrupted_text() {
                                event(Event::Aborted(Box::new(part)));
                            }
                            return Err(TurnError::Interrupted);
                        }
                        result?;
                        stream.finish(model)
                    }
                    Streaming::Off => unstreamed(
                        response.body(),
                        sent,
                        model,
                        request_id,
                        request.search.is_some(),
                        delta,
                        event,
                    ),
                }
            });
        interrupt.clear_close();
        outcome.map_err(|error| match interrupt.is_set() {
            true => TurnError::Interrupted,
            false if self.subscription => redact_subscription(error, credential.secret()),
            false => error,
        })
    }

    /// The error status `response` answered with, read to its end.
    fn answer(&self, response: http::Response, request_id: Option<String>) -> TurnError {
        if self.free_session.is_some() && matches!(response.status, 403 | 429) {
            return super::opencode::free_answer(response, request_id);
        }
        let headers: Vec<(&str, Option<String>)> = ANSWER_HEADERS
            .iter()
            .map(|name| (*name, response.header(name).map(str::to_owned)))
            .collect();
        let status = response.status;
        let mut text = String::new();
        let _ = response.body().read_to_string(&mut text);
        let header = |name: &str| {
            headers
                .iter()
                .find(|(other, _)| *other == name)
                .and_then(|(_, value)| value.as_deref())
        };
        answered(status, header, &text, request_id, self.gateway.clone())
    }
}

fn redact_subscription(mut error: TurnError, token: &str) -> TurnError {
    let redact = |value: &mut String| *value = value.replace(token, "[redacted]");
    match &mut error {
        TurnError::Failed(message) => redact(message),
        TurnError::Answered(answer) => {
            redact(&mut answer.message);
            for field in [
                &mut answer.kind,
                &mut answer.retry_after,
                &mut answer.should_retry,
            ]
            .into_iter()
            .flatten()
            {
                redact(field);
            }
            if let Some(limit) = &mut answer.limit {
                redact(&mut limit.claim);
            }
            if matches!(answer.status, 401 | 403) {
                answer.should_retry = Some("false".into());
            }
        }
        _ => {}
    }
    error
}

/// The headers of an error response that bear on a retry or on how the error is shown.
const ANSWER_HEADERS: [&str; 4] = [
    "retry-after",
    "x-should-retry",
    "anthropic-ratelimit-unified-representative-claim",
    "anthropic-ratelimit-unified-reset",
];

/// The headers that mark a subscription's 429 as the account's own limit, with any value.
const PLAN_LIMIT_HEADERS: [&str; 2] = [
    "anthropic-ratelimit-unified-representative-claim",
    "anthropic-ratelimit-unified-overage-status",
];

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// A header's finite number.
fn plan_seconds(value: Option<&str>) -> Option<f64> {
    value?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// A reset time in seconds since 1970 that lies after `now`, and no further away than a
/// remembered limit is kept.
fn plan_reset(seconds: f64, now: u64) -> Option<u64> {
    let seconds = seconds.ceil();
    (seconds > now as f64 && seconds <= now.saturating_add(super::quota::MAX_WAIT) as f64)
        .then_some(seconds as u64)
}

/// The account's limit levels a Claude subscription reply carries, as the first-party client
/// reads them from its headers (`header`): none when `anthropic-ratelimit-unified-status` is
/// absent, for the limiter did not run; otherwise the five-hour and the seven-day window, each
/// only with a used fraction from 0 to 1 and a reset in `plan_reset`'s bounds, kept as the
/// percentage and the reset `ryuzi usage` saves.
fn plan_levels<'a>(
    header: impl Fn(&str) -> Option<&'a str>,
    now: u64,
) -> Option<(Option<Value>, Option<Value>)> {
    header("anthropic-ratelimit-unified-status")?;
    let window = |abbreviation: &str| {
        let field = |name: &str| {
            plan_seconds(header(&format!(
                "anthropic-ratelimit-unified-{abbreviation}-{name}"
            )))
        };
        let used = field("utilization").filter(|fraction| (0.0..=1.0).contains(fraction))?;
        let reset = plan_reset(field("reset")?, now)?;
        // Hundredths of a percent, so that 0.07 is saved as 7, not 7.000000000000001; -0 as 0,
        // and a fraction below 1 below 100, for only a full window is at the limit.
        let percent = (used.abs() * 10_000.0).round() / 100.0;
        let percent = if used < 1.0 {
            percent.min(99.99)
        } else {
            percent
        };
        Some(json!({"used": percent, "reset": reset}))
    };
    Some((window("5h"), window("7d")))
}

/// The answer of an error `status` with `body`, its headers as `header` gives them: the error's
/// message and type from the body (the whole body when it names no message), the request's ID,
/// the `retry-after` and `x-should-retry` headers, the rate limit the Provider names as the one
/// the request reached, and the server's `gateway`.
pub(super) fn answered<'a>(
    status: u16,
    header: impl Fn(&str) -> Option<&'a str>,
    body: &str,
    request_id: Option<String>,
    gateway: Option<String>,
) -> TurnError {
    let owned = |name: &str| header(name).map(str::to_owned);
    let reset =
        header("anthropic-ratelimit-unified-reset").and_then(|reset| reset.trim().parse().ok());
    let limit = owned("anthropic-ratelimit-unified-representative-claim")
        .or_else(|| reset.map(|_| String::new()))
        .map(|claim| Limit { claim, reset });
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let field = |name: &str| {
        parsed
            .as_ref()
            .and_then(|parsed| parsed["error"][name].as_str())
            .map(str::to_owned)
    };
    let kind = field("type");
    TurnError::Answered(Box::new(Answer {
        status,
        account_refused: super::credentials::refused(status, kind.as_deref(), None),
        message: field("message").unwrap_or_else(|| body.to_owned()),
        kind,
        request_id,
        retry_after: owned("retry-after"),
        should_retry: owned("x-should-retry"),
        limit,
        gateway,
    }))
}

/// The thinking mode the request body names. Most models take the comparator's `disabled`;
/// newer ones reject it and name the replacement in their error instead (sonnet-5-5:
/// `between_tools`; opus and fable 5: `adaptive`, controlled with `output_config.effort`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thinking {
    Disabled,
    BetweenTools,
    Adaptive,
}

impl Thinking {
    fn name(self) -> &'static str {
        match self {
            Thinking::Disabled => "disabled",
            Thinking::BetweenTools => "between_tools",
            Thinking::Adaptive => "adaptive",
        }
    }

    /// The thinking type an error message names as the replacement for `disabled`, if any.
    fn required(message: &str) -> Option<Thinking> {
        if message.contains("between_tools") {
            Some(Thinking::BetweenTools)
        } else if message.contains("adaptive") {
            Some(Thinking::Adaptive)
        } else {
            None
        }
    }
}

/// The thinking types models have required in this process, learned from their errors, so a
/// Session does not spend a rejected request per Turn on a model that needs one.
static THINKING_REQUIRED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, Thinking>>> =
    std::sync::OnceLock::new();

/// The thinking mode `model` requires, or `disabled` while none is known for it.
fn thinking_for(model: &str) -> Thinking {
    THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(model)
        .copied()
        .unwrap_or(Thinking::Disabled)
}

/// The default thinking mode for a Claude subscription request: the modern
/// models require adaptive thinking (sonnet-5-5 names `between_tools`), so the
/// first request does not spend a 400 learning it.
fn plan_thinking_for(model: &str) -> Thinking {
    if let Some(remembered) = THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(model)
        .copied()
    {
        return remembered;
    }
    if model.starts_with("claude-sonnet-5-5") {
        Thinking::BetweenTools
    } else if model.starts_with("claude-opus-5")
        || model.starts_with("claude-fable")
        || model.starts_with("claude-sonnet-5")
        || model.starts_with("claude-haiku-5")
    {
        Thinking::Adaptive
    } else {
        Thinking::Disabled
    }
}

/// Records that `model` requires `thinking`, for the rest of this process.
fn remember_thinking(model: &str, thinking: Thinking) {
    THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(model.to_owned(), thinking);
}

/// One request of a Turn: its content, the follow-up's text, if any, the key it is sent with, and
/// whether it is streamed.
#[derive(Clone, Copy)]
struct Exchange<'a> {
    effort: Option<&'a str>,
    request: &'a Outbound<'a>,
    follow_up: Option<&'static str>,
    credential: &'a Credential,
    streaming: Streaming,
    thinking: Thinking,
}

/// The reply of a request sent without streaming: one JSON message, whose text blocks are reported
/// to `delta` and `event` as completed blocks. A body cut before its end is a cut connection.
fn unstreamed(
    mut body: Box<dyn BufRead>,
    sent: Instant,
    model: &str,
    request_id: Option<String>,
    search: bool,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
) -> Result<Reply, TurnError> {
    let mut text = String::new();
    if body.read_to_string(&mut text).is_err() {
        return Err(TurnError::Unreachable(Connection::Dropped));
    }
    let message: Value = serde_json::from_str(&text)
        .map_err(|error| failed(format!("unreadable reply: {error}")))?;
    let first_event = Instant::now();
    let mut stream = Stream::new(sent, model, request_id);
    stream.first_event = Some(first_event);
    stream.started = true;
    if let Some(id) = message["id"].as_str() {
        stream.message_id = id.to_owned();
    }
    if let Some(served) = message["model"].as_str() {
        stream.model = served.to_owned();
    }
    if message["usage"].is_object() {
        stream.started_usage = Some(message["usage"].to_string());
    }
    stream.count(&message["usage"]);
    let blocks = message["content"].as_array().cloned().unwrap_or_default();
    stream.search = search.then(SearchResults::default);
    for block in &blocks {
        if let Some(results) = &mut stream.search {
            results.observe(block, &mut stream.text);
        }
        if block["type"] != "text" {
            continue;
        }
        let text = block["text"].as_str().unwrap_or_default();
        delta(Delta::BlockStart { thinking: false });
        stream.push_text(Some(text), first_event, delta);
        delta(Delta::BlockEnd);
        stream.content.push(Content::Text(text.to_owned()));
        event(Event::Block(Box::new(Part {
            message_id: stream.message_id.clone(),
            model: stream.model.clone(),
            request_id: stream.request_id.clone(),
            started_usage: stream.started_usage.clone(),
            usage: stream.usage.clone(),
            block: Block::Text(text.to_owned()),
        })));
    }
    stream.stop_reason = message["stop_reason"].as_str().map(str::to_owned);
    stream.complete = true;
    stream.finish(model)
}

/// The Anthropic adapter as the shell's Provider. Its catalog is not read: login sends no request
/// (ADR 0021) and there is no built-in default Model (ADR 0020).
impl Provider for Anthropic {
    fn id(&self) -> &str {
        Anthropic::PROVIDER
    }

    fn name(&self) -> &str {
        "Anthropic"
    }

    fn connect(&self, _credential: &Credential) -> Result<Catalog, String> {
        Ok(Catalog::default())
    }

    fn count_tokens(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[ToolSpec],
        key: &Credential,
        stop: &Interrupt,
    ) -> Result<Option<u64>, TurnError> {
        // Subscription access is not an API key for the configured Messages endpoint.
        if key.is_plan() {
            return Ok(None);
        }
        super::credentials::Protected::open()
            .validate(Self::PROVIDER, key)
            .map_err(|error| TurnError::Invalid(error.0))?;
        let endpoint = self.endpoint.as_ref().map_err(|why| failed(why.clone()))?;
        let custom = self
            .custom_headers
            .as_ref()
            .map_err(|why| TurnError::Invalid(why.clone()))?;
        let mut headers = vec![
            ("Content-Type", "application/json"),
            ("anthropic-version", API_VERSION),
            ("User-Agent", USER_AGENT),
            ("x-api-key", key.secret()),
        ];
        headers.extend(
            custom
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        let messages = match messages {
            [Message::User(text)] => vec![json!({"role":"user","content":text})],
            messages => wire_messages(messages, &Context::default(), None),
        };
        let body = json!({"model":model,"messages":messages,"tools":tool_definitions(tools)});
        let target = endpoint.target("/v1/messages/count_tokens");
        let result = http::post(
            endpoint,
            &target,
            &headers,
            body.to_string().as_bytes(),
            &mut |stream| {
                if let Ok(stream) = stream.try_clone() {
                    stop.on_set(Box::new(move || {
                        let _ = stream.shutdown(Shutdown::Both);
                    }));
                }
            },
        )
        .map_err(http::unreached)
        .and_then(|response| {
            if response.status != 200 {
                return Err(self.answer(response, None));
            }
            let value: Value = serde_json::from_reader(response.body().take(65536))
                .map_err(|_| failed("Invalid token count response.".into()))?;
            value["input_tokens"]
                .as_u64()
                .map(Some)
                .ok_or_else(|| failed("Missing token count.".into()))
        });
        stop.clear_close();
        result
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let outbound = Outbound {
            search: None,
            model: &request.model,
            messages: &request.messages,
            tools: &request.tools,
            context: &request.context,
        };
        self.authorized(&outbound, credential, delta, event, interrupt)
    }

    fn web_search(
        &self,
        model: &str,
        search: &Search<'_>,
        credential: &Credential,
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let outbound = Outbound {
            model,
            messages: &[],
            tools: &[],
            context: &Context::default(),
            search: Some(search),
        };
        self.authorized(&outbound, credential, &mut |_| {}, &mut |_| {}, interrupt)
    }
}

impl Anthropic {
    fn authorized(
        &self,
        outbound: &Outbound<'_>,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let store = super::credentials::Protected::open();
        if credential.is_plan() {
            if interrupt.is_set() {
                return Err(TurnError::Interrupted);
            }
            return store.subscription(
                Self::PROVIDER,
                credential,
                delta,
                event,
                interrupt,
                |key, delta, event| {
                    self.subscription()
                        .send(outbound, key, delta, event, interrupt)
                },
            );
        }
        store
            .validate(Self::PROVIDER, credential)
            .map_err(|error| TurnError::Invalid(error.0))?;
        self.send(outbound, credential, delta, event, interrupt)
    }
}

/// One request's content: the Model ID, unchanged, the messages, the tools offered and the
/// context around the messages.
#[derive(Clone, Copy)]
struct Outbound<'a> {
    search: Option<&'a Search<'a>>,
    model: &'a str,
    messages: &'a [Message],
    tools: &'a [ToolSpec],
    context: &'a Context,
}

impl Outbound<'_> {
    fn has_system_turn(&self) -> bool {
        // request_body inserts the environment after the first user prompt.
        self.messages.iter().any(|message| match message {
            Message::System(_) => true,
            Message::User(_) | Message::ExpandedPrompt { .. } => self.context.environment.is_some(),
            _ => false,
        })
    }
}

fn failed(reason: String) -> TurnError {
    TurnError::Failed(reason)
}

/// A Turn whose stream ended before its message was complete, with the usage reported until
/// then; its message names the variable the base URL comes from.
fn dropped(usage: Usage) -> TurnError {
    TurnError::Dropped {
        usage: Box::new(usage),
        gateway: "ANTHROPIC_BASE_URL",
    }
}

/// `ANTHROPIC_CUSTOM_HEADERS`: one `Name: value` pair per line, at LF or CRLF. A line without a
/// colon, with a name that is not an HTTP token, or naming a header the adapter sets itself is
/// skipped. A value that keeps a line break (a lone CR) refuses the variable with the
/// comparator's message, which numbers the header among the distinct names in the variable.
fn custom_headers(text: &str) -> Result<Vec<(String, String)>, String> {
    let token = |name: &str| {
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
    };
    let mut names: Vec<&str> = Vec::new();
    let mut headers = Vec::new();
    for line in text.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() {
            continue;
        }
        if !names.contains(&name) {
            names.push(name);
        }
        let own = OWN_HEADERS.iter().any(|own| own.eq_ignore_ascii_case(name));
        if token(name) && !own {
            headers.push((name, value));
        }
    }
    for (name, value) in &headers {
        if let Some(problem) = line_break(value) {
            let place = names.iter().position(|other| other == name).unwrap_or(0) + 1;
            return Err(format!(
                "{INVALID_CUSTOM_HEADERS} · Invalid value for distinct header {place} of {} parsed \
                 from ANTHROPIC_CUSTOM_HEADERS: {problem}.",
                names.len()
            ));
        }
    }
    Ok(headers
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect())
}

/// Where the first line break in `value` is, as the comparator describes it: the place in
/// characters, counted from 1, then the value's length in characters and its number of lines.
/// An LF has already ended the value, so its line breaks are lone CRs. `None` without one.
fn line_break(value: &str) -> Option<String> {
    let place = value.chars().position(|c| c == '\r')? + 1;
    let length = value.chars().count();
    let lines = 1 + value.matches('\r').count();
    Some(format!(
        "it contains a line break at character {place} ({length} characters on {lines} lines)"
    ))
}

/// A message's content on the wire: a string, as the environment message and a mention's Read
/// call are, a typed prompt alone in its message, or content blocks.
enum Wire {
    Text(String),
    /// A prompt, sent as a string as the comparator sends an earlier typed prompt (lane TIP-tools,
    /// evidence a75c6c38-89e8-4545-ad7d-9918c8819caf); a user message next to it joins it as one
    /// text block.
    Prompt(String),
    Blocks(Vec<Value>),
}

impl Wire {
    /// Whether a user message next to this one joins it: blocks and a prompt do.
    fn joins(&self) -> bool {
        matches!(self, Wire::Prompt(_) | Wire::Blocks(_))
    }

    /// This content as blocks, a prompt or a string as its one text block.
    fn into_blocks(self) -> Vec<Value> {
        match self {
            Wire::Text(text) | Wire::Prompt(text) => vec![json!({"type": "text", "text": text})],
            Wire::Blocks(blocks) => blocks,
        }
    }
}

fn tool_definitions(tools: &[ToolSpec]) -> Vec<Value> {
    tools
        .iter()
        .map(|tool| {
            let schema: Value = serde_json::from_str(tool.schema).unwrap_or(Value::Null);
            json!({"name": tool.name, "description": tool.description, "input_schema": schema})
        })
        .collect()
}

/// The request: the Model ID unchanged, the messages, the system field, the tools offered with
/// their input schemas when there are any, thinking off and a streamed reply, or with
/// `Streaming::Off` the same request with `stream` false. A text message is its one text block,
/// and block messages of the same role in a row join into one, as a user's prompt after an
/// interrupted tool call joins the rejection (fixtures/terminal/esc-during-tool-call-120x40.json).
/// A follow-up's prompt gains a LF and its text follows as a system reminder in the same message
/// (fixtures/print/no-content-block-follow-up.json).
///
/// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044): its
/// reminders open the first prompt's message, before the prompt and after any mention's Read
/// result; its environment message follows that message; and its system blocks form the system
/// field after the messages. The last block of the last message carries the comparator's one
/// message cache marker, `cache_control` ephemeral, as its last member: a tool_result or a prompt
/// that ends the request carries it (fixtures/context/read-tool-results-print.json,
/// fixtures/print/stream-json-input-batching.json), and a block it ended in an earlier request no
/// longer does (ancestor-local-user-print.json); a string message, and a typed prompt alone in its
/// message, is sent as a string unless it is last, when it becomes one text block carrying it
/// (prompt-sources-print.json; lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf).
/// Without an environment message, which takes the marker after the first prompt, a request of
/// one message carries none on its blocks.
fn request_body(request: &Outbound<'_>, follow_up: Option<&str>, streaming: Streaming) -> String {
    if let Some(search) = request.search {
        let mut tool = json!({"type":"web_search_20250305","name":"web_search","max_uses":8});
        match &search.domains {
            Some(Domains::Allowed(names)) => tool["allowed_domains"] = json!(names),
            Some(Domains::Blocked(names)) => tool["blocked_domains"] = json!(names),
            None => {}
        }
        return json!({
            "model":request.model,
            "system":"Use web search to answer the query. Cite the pages you rely on.",
            "messages":[{"role":"user","content":[{"type":"text","text":format!("Perform a web search for the query: {}",search.query)}]}],
            "tools":[tool],"tool_choice":{"type":"auto"},"max_tokens":MAX_OUTPUT_TOKENS,"stream":streaming==Streaming::On
        }).to_string();
    }
    let context = request.context;
    let breakpoint = || json!({"type": "ephemeral"});
    let messages = wire_messages(request.messages, context, follow_up);
    let system = match context.system.as_slice() {
        [] => String::new(),
        blocks => {
            let blocks: Vec<Value> = blocks
                .iter()
                .map(|block| match block.cached {
                    true => {
                        json!({"type": "text", "text": block.text, "cache_control": breakpoint()})
                    }
                    false => json!({"type": "text", "text": block.text}),
                })
                .collect();
            format!(r#","system":{}"#, Value::from(blocks))
        }
    };
    let tools = match request.tools {
        [] => String::new(),
        tools => {
            let tools = tool_definitions(tools);
            format!(r#","tools":{}"#, Value::from(tools))
        }
    };
    format!(
        r#"{{"model":{},"messages":{}{system}{tools},"max_tokens":{MAX_OUTPUT_TOKENS},"thinking":{{"type":"disabled"}},"stream":{}}}"#,
        Value::from(request.model),
        Value::from(messages),
        streaming == Streaming::On
    )
}

/// Share message and content-block serialization with explicit token counts.
/// Counting supplies an empty context because those sections are counted separately.
fn wire_messages(messages: &[Message], context: &Context, follow_up: Option<&str>) -> Vec<Value> {
    let last = messages.len().saturating_sub(1);
    let first_prompt = messages
        .iter()
        .position(|message| matches!(message, Message::User(_) | Message::ExpandedPrompt { .. }));
    let text = |text: &str| json!({"type": "text", "text": text});
    let mut wire: Vec<(&str, Wire)> = Vec::new();
    let mut environment_after = None;
    for (at, message) in messages.iter().enumerate() {
        let reminders = || {
            if Some(at) == first_prompt {
                context
                    .reminders
                    .iter()
                    .map(|reminder| text(reminder))
                    .collect()
            } else {
                Vec::new()
            }
        };
        let parts: Vec<(&str, Wire)> = match message {
            Message::Summary(text) => vec![
                ("user", Wire::Text(text.clone())),
                ("system", Wire::Blocks(Vec::new())),
            ],
            Message::User(prompt) => {
                let mut blocks = reminders();
                let content = match follow_up.filter(|_| at == last) {
                    Some(follow_up) => {
                        blocks.push(text(&format!("{prompt}\n")));
                        blocks.push(text(&reminder(follow_up)));
                        Wire::Blocks(blocks)
                    }
                    None if blocks.is_empty() => Wire::Prompt(prompt.clone()),
                    None => {
                        blocks.push(text(prompt));
                        Wire::Blocks(blocks)
                    }
                };
                vec![("user", content)]
            }
            Message::ExpandedPrompt { metadata, body, .. } => {
                let mut blocks = reminders();
                blocks.push(text(metadata));
                if !body.is_empty() {
                    blocks.push(text(body));
                }
                if let Some(follow_up) = follow_up.filter(|_| at == last) {
                    blocks.push(text(&reminder(follow_up)));
                }
                vec![("user", Wire::Blocks(blocks))]
            }
            Message::Assistant(reply) => vec![("assistant", Wire::Blocks(vec![text(reply)]))],
            Message::AssistantBlocks(content) => {
                vec![(
                    "assistant",
                    Wire::Blocks(content.iter().map(block).collect()),
                )]
            }
            Message::UserBlocks(content) => {
                vec![("user", Wire::Blocks(content.iter().map(block).collect()))]
            }
            // A system message keeps its place in the history, as the comparator sends the
            // working directories an answer added (fixtures/authorization/
            // bash-repeat-approval-120x40.json, the path case).
            Message::System(update) => vec![("system", Wire::Text(update.clone()))],
            // A mention's files, as if the Model had called Read: each call in a message of its
            // own, then the results, which join the prompt's message
            // (fixtures/context/file-mentions-print.json).
            Message::Attached(files) => {
                let mut parts: Vec<(&str, Wire)> = files
                    .iter()
                    .map(|file| ("user", Wire::Text(file.call())))
                    .collect();
                let results = files.iter().map(|file| text(&file.result())).collect();
                parts.push(("user", Wire::Blocks(results)));
                parts
            }
        };
        for (role, content) in parts {
            match wire.last_mut() {
                Some((previous, joined))
                    if *previous == role && joined.joins() && content.joins() =>
                {
                    let mut blocks =
                        std::mem::replace(joined, Wire::Blocks(Vec::new())).into_blocks();
                    blocks.extend(content.into_blocks());
                    *joined = Wire::Blocks(blocks);
                }
                _ => wire.push((role, content)),
            }
        }
        if Some(at) == first_prompt {
            environment_after = Some(wire.len());
        }
    }
    if let (Some(at), Some(environment)) = (environment_after, &context.environment) {
        wire.insert(at, ("system", Wire::Text(environment.clone())));
    }
    let breakpoint = || json!({"type": "ephemeral"});
    let count = wire.len();
    let marked = count > 1;
    let cache_end = count.saturating_sub(usize::from(context.compacting));
    wire.into_iter()
        .enumerate()
        .map(|(at, (role, content))| {
            let content = match (content, marked && at + 1 == cache_end) {
                // A prompt alone in the request stays one text block, with no marker.
                (Wire::Prompt(text), false) if !marked => json!([{"type": "text", "text": text}]),
                (Wire::Text(text) | Wire::Prompt(text), false) => Value::from(text),
                (Wire::Text(text) | Wire::Prompt(text), true) => {
                    json!([{"type": "text", "text": text, "cache_control": breakpoint()}])
                }
                (Wire::Blocks(blocks), false) => Value::from(blocks),
                (Wire::Blocks(mut blocks), true) => {
                    if let Some(Value::Object(last)) = blocks.last_mut() {
                        last.insert("cache_control".to_owned(), breakpoint());
                    }
                    Value::from(blocks)
                }
            };
            json!({"role": role, "content": content})
        })
        .collect()
}

/// Tool names the first-party client itself offers; a Session tool already
/// carrying one keeps its name on a subscription request.
const PLAN_BUILTIN_TOOLS: [&str; 20] = [
    "Task",
    "TaskOutput",
    "TaskStop",
    "TaskCreate",
    "TaskGet",
    "TaskUpdate",
    "TaskList",
    "Bash",
    "Glob",
    "Grep",
    "Read",
    "Edit",
    "Write",
    "NotebookEdit",
    "WebFetch",
    "WebSearch",
    "AskUserQuestion",
    "Skill",
    "EnterPlanMode",
    "ExitPlanMode",
];

/// xxHash64 (the algorithm Claude Code signs its billing header with; see
/// `sign_plan_body`). Reference vectors are asserted in the tests below.
fn xxh64(data: &[u8], seed: u64) -> u64 {
    const P1: u64 = 0x9E3779B185EBCA87;
    const P2: u64 = 0xC2B2AE3D27D4EB4F;
    const P3: u64 = 0x165667B19E3779F9;
    const P4: u64 = 0x85EBCA77C2B2AE63;
    const P5: u64 = 0x27D4EB2F165667C5;
    fn round(mut acc: u64, lane: u64) -> u64 {
        acc = acc.wrapping_add(lane.wrapping_mul(P2));
        acc = acc.rotate_left(31);
        acc.wrapping_mul(P1)
    }
    fn merge(mut acc: u64, lane: u64) -> u64 {
        acc ^= lane.wrapping_mul(P2).rotate_left(31).wrapping_mul(P1);
        acc.wrapping_mul(P1).wrapping_add(P4)
    }
    fn lane(bytes: &[u8]) -> u64 {
        u64::from_le_bytes(bytes.try_into().unwrap())
    }
    let len = data.len() as u64;
    let mut pos = 0;
    let mut hash = if data.len() >= 32 {
        let mut v1 = seed.wrapping_add(P1).wrapping_add(P2);
        let mut v2 = seed.wrapping_add(P2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(P1);
        while pos + 32 <= data.len() {
            v1 = round(v1, lane(&data[pos..pos + 8]));
            v2 = round(v2, lane(&data[pos + 8..pos + 16]));
            v3 = round(v3, lane(&data[pos + 16..pos + 24]));
            v4 = round(v4, lane(&data[pos + 24..pos + 32]));
            pos += 32;
        }
        let mut acc = v1.rotate_left(1).wrapping_add(v2.rotate_left(7));
        acc = acc
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        acc = merge(acc, v1);
        acc = merge(acc, v2);
        acc = merge(acc, v3);
        merge(acc, v4)
    } else {
        seed.wrapping_add(P5)
    };
    hash = hash.wrapping_add(len);
    while pos + 8 <= data.len() {
        let mut k = lane(&data[pos..pos + 8]).wrapping_mul(P2);
        k = k.rotate_left(31).wrapping_mul(P1);
        hash ^= k;
        hash = hash.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        pos += 8;
    }
    if pos + 4 <= data.len() {
        hash ^=
            (u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as u64).wrapping_mul(P1);
        hash = hash.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        pos += 4;
    }
    while pos < data.len() {
        hash ^= (data[pos] as u64).wrapping_mul(P5);
        hash = hash.rotate_left(11).wrapping_mul(P1);
        pos += 1;
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(P2);
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(P3);
    hash ^= hash >> 32;
    hash
}

/// The seed Claude Code uses for its billing-header signature.
const CCH_SEED: u64 = 0x4D659218_E32A3268;

/// The view of a serialized body the billing signature covers: every `model`
/// string value emptied, every numeric `max_tokens` member removed. Plain
/// text matching, as the client does it (it also reaches inside schemas).
fn plan_hash_view(body: &str) -> String {
    use std::sync::OnceLock;
    static MODEL: OnceLock<regex::Regex> = OnceLock::new();
    static MAX_TOKENS: OnceLock<regex::Regex> = OnceLock::new();
    let model = MODEL.get_or_init(|| regex::Regex::new(r#""model":"[^"]*""#).unwrap());
    let max_tokens = MAX_TOKENS.get_or_init(|| {
        regex::Regex::new(r#""max_tokens":[0-9]+,|,?"max_tokens":[0-9]+"#).unwrap()
    });
    max_tokens
        .replace_all(&model.replace_all(body, "\"model\":\"\""), "")
        .into_owned()
}

/// Signs the billing header in the structured body: the xxHash64 signature
/// of the serialized view replaces the `cch=00000;` placeholder inside the
/// actual top-level system billing block, so lookalikes in historical tool
/// inputs or user text are never rewritten.
fn sign_plan_body(value: &mut Value) -> String {
    let serialized = value.to_string();
    let token = format!(
        "{:05x}",
        xxh64(plan_hash_view(&serialized).as_bytes(), CCH_SEED) & 0xFFFFF
    );
    if let Some(blocks) = value.get_mut("system").and_then(Value::as_array_mut) {
        for block in blocks {
            let Some(text) = block["text"].as_str().map(str::to_owned) else {
                continue;
            };
            if text.starts_with("x-anthropic-billing-header:") {
                block["text"] = json!(text.replace("cch=00000;", &format!("cch={token};")));
                break;
            }
        }
    }
    value.to_string()
}

fn hex_sha256(input: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, input.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn stainless_arch() -> &'static str {
    stainless_arch_name(std::env::consts::ARCH)
}

fn stainless_arch_name(arch: &str) -> &'static str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "other",
    }
}

fn stainless_os() -> &'static str {
    stainless_os_name(std::env::consts::OS)
}

fn stainless_os_name(os: &str) -> &'static str {
    match os {
        "macos" => "MacOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "freebsd" => "FreeBSD",
        _ => "Other",
    }
}

/// Shapes a subscription request body the way the first-party client sends it: the
/// leading identity and billing system blocks, the Session's tools suffixed (the
/// mapping is returned for the reply), decoy tools, flattened top-level schema
/// combinators, and a metadata user identity derived from the grant.
fn subscription_body(
    body: &str,
    device_id: &str,
    account_uuid: &str,
    session_id: &str,
    keeps_system_turns: bool,
    names: &mut HashMap<String, String>,
) -> Result<String, String> {
    let mut value: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if !keeps_system_turns {
        fold_plan_system_messages(&mut value);
    }
    inject_plan_prompt(&mut value);
    normalize_plan_schemas(&mut value);
    subscription_plan_tools(&mut value, names);
    inject_plan_billing(&mut value);
    inject_plan_user(&mut value, device_id, account_uuid, session_id);
    order_body(&mut value);
    Ok(sign_plan_body(&mut value))
}

/// The members of a Messages body the comparator names, in the order of its object literal
/// (AUDIT.md M13) and of the recorded `bodyKeysInOrder` (fixtures/print/json-result.json).
const BODY_ORDER: [&str; 12] = [
    "model",
    "messages",
    "system",
    "tools",
    "tool_choice",
    "metadata",
    "max_tokens",
    "thinking",
    "temperature",
    "context_management",
    "output_config",
    "speed",
];

/// Puts a body's members in the comparator's order: the named members as `BODY_ORDER` lists
/// them, any other member after them as it came, and `stream` last.
fn order_body(body: &mut Value) {
    let Some(members) = body.as_object_mut() else {
        return;
    };
    let rank = |name: &str| match BODY_ORDER.iter().position(|known| *known == name) {
        Some(at) => at,
        None if name == "stream" => BODY_ORDER.len() + 1,
        None => BODY_ORDER.len(),
    };
    let mut entries: Vec<(String, Value)> = std::mem::take(members).into_iter().collect();
    entries.sort_by_key(|(name, _)| rank(name));
    members.extend(entries);
}

/// The stable device identity for a subscription account: the one persisted
/// in its grant at sign-in, or a derivation from the stable saved-account ID
/// for grants saved before it existed. Never from the access token, which
/// rotates on refresh while the real client's device ID does not.
fn plan_device_id(credential: &Credential) -> String {
    if let Some(id) = credential
        .authorization
        .as_deref()
        .and_then(|grant| grant["device_id"].as_str())
        .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return id.to_owned();
    }
    let seed = credential
        .account_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| credential.secret());
    hex_sha256(&format!("device:{seed}"))
}

/// The account UUID the server knows for this grant, fetched from the
/// bootstrap endpoint the real client uses and cached per device identity:
/// 12 hours after a real UUID, 5 minutes after a failure, keeping a previous
/// real UUID when a refresh fails. While no real UUID is known it is the empty
/// string, as the comparator sends it (`accountUuid||""`, AUDIT.md M15).
fn plan_account_uuid(
    device_id: &str,
    token: &str,
    interrupt: Option<&Interrupt>,
    forced: Option<&str>,
    bootstrap: Option<&Endpoint>,
) -> String {
    cached_plan_account_uuid(device_id, forced, || {
        fetch_plan_account_uuid(token, interrupt, bootstrap)
    })
}

/// `plan_account_uuid` with the bootstrap fetch given.
fn cached_plan_account_uuid(
    device_id: &str,
    forced: Option<&str>,
    fetch: impl FnOnce() -> Option<String>,
) -> String {
    if let Some(uuid) = forced {
        return uuid.to_owned();
    }
    use std::sync::{Mutex, OnceLock};
    const REAL_TTL: std::time::Duration = std::time::Duration::from_secs(12 * 60 * 60);
    static CACHE: OnceLock<Mutex<HashMap<String, CachedAccount>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    account_uuid_in(cache, device_id, REAL_TTL, fetch)
}

/// One cached bootstrap look-up: the account UUID, if the server named one, and when.
struct CachedAccount {
    uuid: Option<String>,
    fetched_at: Instant,
}

/// `cached_plan_account_uuid` on the given cache, a real UUID kept for `real_ttl`.
fn account_uuid_in(
    cache: &std::sync::Mutex<HashMap<String, CachedAccount>>,
    device_id: &str,
    real_ttl: std::time::Duration,
    fetch: impl FnOnce() -> Option<String>,
) -> String {
    const RETRY_TTL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
    let previous = if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(device_id) {
            if cached.uuid.is_some() && cached.fetched_at.elapsed() < real_ttl {
                return cached.uuid.clone().unwrap();
            }
            if cached.uuid.is_none() && cached.fetched_at.elapsed() < RETRY_TTL {
                return String::new();
            }
        }
        guard.get(device_id).and_then(|cached| cached.uuid.clone())
    } else {
        None
    };
    let uuid = fetch().or(previous);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(
            device_id.to_owned(),
            CachedAccount {
                uuid: uuid.clone(),
                fetched_at: Instant::now(),
            },
        );
    }
    uuid.unwrap_or_default()
}

fn fetch_plan_account_uuid(
    token: &str,
    interrupt: Option<&Interrupt>,
    bootstrap: Option<&Endpoint>,
) -> Option<String> {
    let api;
    let endpoint = match bootstrap {
        Some(endpoint) => endpoint,
        None => {
            api = Endpoint::parse("https://api.anthropic.com")?;
            &api
        }
    };
    let authorization = format!("Bearer {token}");
    let response = http::discovery(
        endpoint,
        "/api/claude_cli/bootstrap",
        &[
            ("Authorization", authorization.as_str()),
            ("Accept", "application/json"),
            ("User-Agent", PLAN_USER_AGENT),
            ("anthropic-beta", "oauth-2025-04-20"),
        ],
        None,
        interrupt,
    )
    .ok()?;
    if response.status != 200 {
        return None;
    }
    let mut text = String::new();
    response.body().take(65536).read_to_string(&mut text).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    data["oauth_account"]["account_uuid"]
        .as_str()
        .filter(|uuid| uuid.len() >= 32)
        .map(str::to_owned)
}

/// One session identity per device identity for the process: a long-lived
/// client reuses its session across requests instead of minting one per
/// request (and separate accounts must not share one).
fn plan_session_id(device_id: &str) -> String {
    use std::sync::{Mutex, OnceLock};
    static SESSIONS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let sessions = SESSIONS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = sessions.lock() {
        return guard
            .entry(device_id.to_owned())
            .or_insert_with(super::history::new_session_id)
            .clone();
    }
    super::history::new_session_id()
}

/// Most Claude models reject a system-role turn inside the messages (live 400
/// on haiku-4-5 and sonnet-4-6: "role 'system' is not supported on this
/// model"), so a subscription request folds each system turn into the
/// neighbouring user turn, as 9router's passthrough cleanup does. The API-key
/// path keeps the comparator's shape.
fn fold_plan_system_messages(body: &mut Value) {
    let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) else {
        return;
    };
    let mut folded: Vec<Value> = Vec::with_capacity(messages.len());
    for message in std::mem::take(messages) {
        if message["role"].as_str() != Some("system") {
            folded.push(message);
            continue;
        }
        let text = match message.get("content") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(blocks)) => blocks
                .iter()
                .filter_map(|block| block.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if text.trim().is_empty() {
            continue;
        }
        let block = json!({"type": "text", "text": text});
        let previous_is_user = folded
            .last()
            .is_some_and(|previous| previous["role"].as_str() == Some("user"));
        if previous_is_user {
            let previous = folded.last_mut().unwrap();
            let content = match previous["content"].clone() {
                Value::String(old) => json!([{"type": "text", "text": old}, block]),
                Value::Array(mut blocks) => {
                    blocks.push(block);
                    Value::Array(blocks)
                }
                _ => json!([block]),
            };
            previous["content"] = content;
        } else {
            folded.push(json!({"role": "user", "content": [block]}));
        }
    }
    *messages = folded;
}

fn system_has_claude_identity(system: &Value) -> bool {
    let has_identity = |text: &str| {
        !text.starts_with("x-anthropic-billing-header:")
            && (text.contains("You are Claude Code") || text.contains("Claude Agent SDK"))
    };
    match system {
        Value::String(text) => has_identity(text),
        Value::Array(blocks) => blocks
            .iter()
            .any(|block| block["text"].as_str().is_some_and(has_identity)),
        _ => false,
    }
}

fn inject_plan_prompt(body: &mut Value) {
    if body.get("system").is_some_and(system_has_claude_identity) {
        return;
    }
    let prefix = json!({"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude."});
    body["system"] = match body.get("system").cloned().unwrap_or(Value::Null) {
        Value::String(text) => json!([prefix, {"type": "text", "text": text}]),
        Value::Array(mut blocks) => {
            if blocks.first() != Some(&prefix) {
                blocks.insert(0, prefix);
            }
            Value::Array(blocks)
        }
        _ => json!([prefix]),
    };
}

fn normalize_plan_schemas(body: &mut Value) {
    fn names(value: Option<Value>) -> Vec<String> {
        let Some(Value::Array(items)) = value else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .fold(Vec::new(), |mut seen, name| {
                if !seen.contains(&name) {
                    seen.push(name);
                }
                seen
            })
    }
    fn flatten(schema: &mut Value) {
        let Some(root) = schema.as_object_mut() else {
            return;
        };
        if !["oneOf", "anyOf", "allOf"]
            .iter()
            .any(|key| root.contains_key(*key))
        {
            return;
        }
        let mut properties = match root.remove("properties") {
            Some(Value::Object(map)) => map,
            _ => Map::new(),
        };
        let mut required = names(root.remove("required"));
        for keyword in ["oneOf", "anyOf", "allOf"] {
            let Some(Value::Array(branches)) = root.remove(keyword) else {
                continue;
            };
            let branch_required: Vec<Vec<String>> = branches
                .iter()
                .map(|b| names(b.get("required").cloned()))
                .collect();
            for branch in &branches {
                if let Some(object) = branch.get("properties").and_then(Value::as_object) {
                    for (name, definition) in object {
                        properties
                            .entry(name.clone())
                            .or_insert_with(|| definition.clone());
                    }
                }
            }
            let inferred: Vec<String> = if keyword == "allOf" {
                branch_required.into_iter().flatten().collect()
            } else {
                let mut groups = branch_required.into_iter();
                let mut common = groups.next().unwrap_or_default();
                for group in groups {
                    common.retain(|name| group.contains(name));
                }
                common
            };
            for name in inferred {
                if !required.contains(&name) {
                    required.push(name);
                }
            }
        }
        root.insert("type".into(), json!("object"));
        if !properties.is_empty() {
            root.insert("properties".into(), Value::Object(properties));
        }
        if !required.is_empty() {
            root.insert("required".into(), json!(required));
        }
    }
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) {
        for tool in tools {
            if let Some(schema) = tool.get_mut("input_schema") {
                flatten(schema);
            }
        }
    }
}

/// Whether a tool name reads third-party to the subscription backend:
/// lowercase-led or snake/kebab case, outside the `mcp__` namespace and the
/// first-party client's own tool set. Such names are remapped to the
/// first-party casing (the backend fingerprints harnesses by tool names).
fn plan_tool_subscription_name(name: &str) -> Option<String> {
    if PLAN_BUILTIN_TOOLS.contains(&name) || name.starts_with("mcp__") {
        return None;
    }
    let first = name.chars().next()?;
    if !(first.is_ascii_lowercase() || name.contains('_') || name.contains('-')) {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let fixed = match lower.as_str() {
        "bash" | "run_command" | "terminal" => "Bash",
        "read" | "read_file" => "Read",
        "write" | "write_file" => "Write",
        "edit" | "patch" => "Edit",
        "glob" | "list_directory" => "Glob",
        "grep" | "search_files" | "grep_search" => "Grep",
        "webfetch" | "web_fetch" => "WebFetch",
        "websearch" | "web_search" => "WebSearch",
        "task" => "Task",
        "agent" => "Agent",
        "question" => "Question",
        "skill" => "Skill",
        "lsp" => "Lsp",
        "todo" | "todo_write" | "todowrite" => "TodoWrite",
        "todoread" | "todo_read" => "TodoRead",
        "multiedit" | "multi_edit" => "MultiEdit",
        "notebook" => "Notebook",
        "notebookread" | "notebook_read" => "NotebookRead",
        "notebookedit" | "notebook_edit" => "NotebookEdit",
        "bashoutput" | "bash_output" => "BashOutput",
        "killshell" | "kill_shell" => "KillShell",
        "killbash" | "kill_bash" => "KillBash",
        "askuserquestion" | "ask_user_question" => "AskUserQuestion",
        "slashcommand" | "slash_command" => "SlashCommand",
        "enterworktree" | "enter_worktree" => "EnterWorktree",
        "exitworktree" | "exit_worktree" => "ExitWorktree",
        "schedulewakeup" | "schedule_wakeup" => "ScheduleWakeup",
        "croncreate" | "cron_create" => "CronCreate",
        "crondelete" | "cron_delete" => "CronDelete",
        "cronlist" | "cron_list" => "CronList",
        "sendmessage" | "send_message" => "SendMessage",
        "listagents" | "list_agents" => "ListAgents",
        "apply_patch" | "applypatch" => "ApplyPatch",
        "artifact" => "Artifact",
        "designsync" => "DesignSync",
        "monitor" => "Monitor",
        "pushnotification" | "push_notification" => "PushNotification",
        "reportfindings" | "report_findings" => "ReportFindings",
        "taskoutput" | "task_output" => "TaskOutput",
        "taskstop" | "task_stop" => "TaskStop",
        "taskcreate" | "task_create" => "TaskCreate",
        "taskupdate" | "task_update" => "TaskUpdate",
        "tasklist" | "task_list" => "TaskList",
        "taskget" | "task_get" => "TaskGet",
        "workflow" => "Workflow",
        "subagents" => "SubDispatch",
        "session_status" => "CheckStatus",
        "enterplanmode" | "enter_plan_mode" => "EnterPlanMode",
        "exitplanmode" | "exit_plan_mode" => "ExitPlanMode",
        _ => "",
    };
    if !fixed.is_empty() {
        return Some(fixed.to_owned());
    }
    let mut mapped = String::new();
    for segment in name.split(['_', '-', ' ']) {
        let mut chars = segment.chars();
        if let Some(head) = chars.next() {
            mapped.extend(head.to_uppercase());
            mapped.push_str(chars.as_str());
        }
    }
    if mapped.is_empty() {
        None
    } else {
        Some(mapped)
    }
}

fn subscription_plan_tools(body: &mut Value, names: &mut HashMap<String, String>) {
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) {
        let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut rewritten = Vec::with_capacity(tools.len());
        for tool in std::mem::take(tools) {
            let name = tool
                .get("type")
                .is_none()
                .then(|| tool.get("name").and_then(Value::as_str).map(str::to_owned))
                .flatten();
            match name
                .and_then(|name| plan_tool_subscription_name(&name).map(|mapped| (name, mapped)))
            {
                Some((original, mapped)) => {
                    let mut candidate = mapped.clone();
                    let mut suffix = 2;
                    while used.contains(&candidate) {
                        candidate = format!("{mapped}{suffix}");
                        suffix += 1;
                    }
                    used.insert(candidate.clone());
                    names.insert(candidate.clone(), original);
                    let mut next = tool;
                    next["name"] = json!(candidate);
                    rewritten.push(next);
                }
                None => {
                    if let Some(name) = tool.get("name").and_then(Value::as_str) {
                        used.insert(name.to_owned());
                    }
                    rewritten.push(tool);
                }
            }
        }
        *tools = rewritten;
    }
    if let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) {
        for message in messages {
            if let Some(content) = message.get_mut("content").and_then(Value::as_array_mut) {
                for block in content {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                        if let Some(name) =
                            block.get("name").and_then(Value::as_str).map(str::to_owned)
                        {
                            if let Some(mapped) = plan_tool_subscription_name(&name) {
                                block["name"] = json!(mapped);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The text Claude Code samples for its `cc_version` build fingerprint: the
/// first user message's string content, or its first text block that is not a
/// system-reminder (falling back to the first text block).
fn extract_first_user_text(body: &Value) -> String {
    let Some(messages) = body.get("messages").and_then(Value::as_array) else {
        return String::new();
    };
    for message in messages {
        if message["role"].as_str() != Some("user") {
            continue;
        }
        match message.get("content") {
            Some(Value::String(text)) => return text.clone(),
            Some(Value::Array(blocks)) => {
                let mut fallback = String::new();
                for block in blocks {
                    if block["type"].as_str() != Some("text") {
                        continue;
                    }
                    let Some(text) = block["text"].as_str() else {
                        continue;
                    };
                    if fallback.is_empty() {
                        fallback = text.to_owned();
                    }
                    if !text
                        .trim_start()
                        .to_ascii_lowercase()
                        .starts_with("<system-reminder>")
                    {
                        return text.to_owned();
                    }
                }
                if !fallback.is_empty() {
                    return fallback;
                }
            }
            _ => {}
        }
    }
    String::new()
}

/// Claude Code's `cc_version` suffix:
/// `SHA256(salt + firstUserText[4] + [7] + [20] + version)[:3]`. The indices
/// are UTF-16 code units, as the JavaScript client reads them; an index past
/// the text is `0` (0x30).
fn plan_build_hash(first_user_text: &str) -> String {
    let units: Vec<u16> = first_user_text.encode_utf16().collect();
    let sampled: Vec<u16> = [4usize, 7, 20]
        .iter()
        .map(|&at| units.get(at).copied().unwrap_or(b'0' as u16))
        .collect();
    let sampled = String::from_utf16_lossy(&sampled);
    let input = format!("{PLAN_FINGERPRINT_SALT}{sampled}{PLAN_VERSION}");
    hex_sha256(&input).chars().take(3).collect()
}

fn inject_plan_billing(body: &mut Value) {
    let build = plan_build_hash(&extract_first_user_text(body));
    // `cch=00000` is a placeholder: `sign_plan_body` replaces it with the
    // xxHash64 signature of the finished body, as Claude Code signs it.
    let billing = json!({"type": "text", "text": format!(
        "x-anthropic-billing-header: cc_version={PLAN_VERSION}.{build}; cc_entrypoint=cli; cch=00000;"
    )});
    body["system"] = match body.get("system").cloned().unwrap_or(Value::Null) {
        Value::Array(mut blocks) => {
            let billed = blocks
                .first()
                .and_then(|block| block.get("text"))
                .and_then(Value::as_str)
                .is_some_and(|text| text.starts_with("x-anthropic-billing-header:"));
            if !billed {
                blocks.insert(0, billing);
            }
            Value::Array(blocks)
        }
        Value::String(text) => json!([billing, {"type": "text", "text": text}]),
        _ => json!([billing]),
    };
}

fn inject_plan_user(body: &mut Value, device_id: &str, account_uuid: &str, session_id: &str) {
    if body["metadata"]["user_id"].is_string() {
        return;
    }
    if !body["metadata"].is_object() {
        body["metadata"] = json!({});
    }
    body["metadata"]["user_id"] = json!(format!(
        "{{\"device_id\":\"{device_id}\",\"account_uuid\":\"{account_uuid}\",\"session_id\":\"{session_id}\"}}"
    ));
}

/// A content block as the Messages API takes it. A tool_result's members follow the
/// comparator's order: type, content, is_error, tool_use_id for a call that did not run or whose
/// outcome is unknown (fixtures/sessions/print-killed-action.json, evidence
/// ecb5d2b3-6730-4b17-8251-e077c08372ab);
/// tool_use_id, type, content, then is_error when the tool's result says it, for one that ran
/// (fixtures/authorization/bash-default-deny-print.json, bash-allowed-tools-print.json and
/// write-default-and-accept-edits-print.json).
fn block(content: &Content) -> Value {
    match content {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
            ..
        } => json!({"type": "thinking", "thinking": thinking, "signature": signature}),
        Content::ToolUse(call) => {
            json!({"type": "tool_use", "id": call.id, "name": call.name, "input": echoed(call)})
        }
        Content::ToolResult(result) => tool_result(result),
    }
}

/// A tool use's input as the comparator sends it back in the history: as the history keeps it
/// (`kept`), except that an Edit's `replace_all` comes first (P20 differential: `{replace_all,
/// file_path, old_string, new_string}` where the denial lists `{file_path, old_string,
/// new_string, replace_all}`).
fn echoed(call: &ToolUse) -> Map<String, Value> {
    match (call.name.as_str(), call.input.get("replace_all")) {
        ("Edit", Some(all)) => {
            let mut input = Map::new();
            input.insert("replace_all".to_owned(), all.clone());
            for (name, value) in &call.input {
                if name != "replace_all" {
                    input.insert(name.clone(), value.clone());
                }
            }
            input
        }
        _ => call.input.clone(),
    }
}

/// A tool_result's content: its text, or a list of one image block, `{type, source: {type, data,
/// media_type}}` (fixtures/context/read-tool-results-print.json, the PNG case).
fn tool_result(result: &ToolResult) -> Value {
    let ToolResult {
        tool_use_id,
        content,
        image,
        outcome,
    } = result;
    let content = match image {
        Some(image) => json!([{
            "type": "image",
            "source": {"type": "base64", "data": image.data, "media_type": image.media_type},
        }]),
        None => Value::from(content.as_str()),
    };
    // An error result that ran, such as a command's nonzero exit, has the members of one that
    // did not (fixtures/authorization/bash-failures-print.json).
    match outcome {
        Outcome::NotRun | Outcome::Unknown | Outcome::Ran(Some(true)) => json!({
            "type": "tool_result",
            "content": content,
            "is_error": true,
            "tool_use_id": tool_use_id,
        }),
        Outcome::Ran(Some(is_error)) => json!({
            "tool_use_id": tool_use_id,
            "type": "tool_result",
            "content": content,
            "is_error": is_error,
        }),
        Outcome::Ran(None) => json!({
            "tool_use_id": tool_use_id,
            "type": "tool_result",
            "content": content,
        }),
    }
}

/// A tool_result as records and requests write it.
pub fn tool_result_json(result: &ToolResult) -> String {
    tool_result(result).to_string()
}

/// The request's ID, from the response's headers as `header` gives them: its `request-id`, else
/// its `x-amzn-requestid`, as the comparator reads them (chunk-19h2agpx.js); an empty value names
/// none (fixtures/print/stream-json-usage-and-request-id.json).
fn request_id<'a>(header: impl Fn(&str) -> Option<&'a str>) -> Option<String> {
    ["request-id", "x-amzn-requestid"]
        .into_iter()
        .find_map(|name| header(name).filter(|id| !id.is_empty()))
        .map(str::to_owned)
}

/// The search response can contain encrypted page data. Only public link fields
/// belong in the client tool result sent back to the conversation.
#[derive(Default)]
struct SearchResults {
    sections: Vec<String>,
    failed: bool,
}

impl SearchResults {
    fn observe(&mut self, block: &Value, text: &mut String) {
        if block["type"] != "web_search_tool_result" {
            return;
        }
        let Some(results) = block["content"].as_array() else {
            self.failed = true;
            return;
        };
        // Each server result separates runs of text. Keep one group per search.
        if !text.is_empty() {
            self.sections.push(std::mem::take(text));
        }
        let mut links = Vec::new();
        for result in results {
            if result["type"] != "web_search_result" {
                continue;
            }
            if let (Some(title), Some(url)) = (result["title"].as_str(), result["url"].as_str()) {
                links.push(json!({"title":title,"url":url}));
            }
        }
        self.sections.push(if links.is_empty() {
            "No links found.".to_owned()
        } else {
            format!("Links: {}", Value::Array(links))
        });
    }

    fn finish(mut self, text: String) -> String {
        if self.failed {
            return String::new();
        }
        if self.sections.is_empty() {
            return text;
        }
        if !text.is_empty() {
            self.sections.push(text);
        }
        self.sections.join("\n\n")
    }
}

/// A reply being assembled from its stream events.
struct Stream {
    search: Option<SearchResults>,
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    text: String,
    /// The message's ID and Model as `message_start` names them, and the request's ID.
    message_id: String,
    model: String,
    request_id: Option<String>,
    /// The usage object of `message_start`, as the Provider sent it.
    started_usage: Option<String>,
    /// Whether message_start arrived: from then on the Provider has served the request.
    started: bool,
    /// The text, thinking or tool use block being streamed.
    block: Option<OpenBlock>,
    /// The completed blocks, in order.
    content: Vec<Content>,
    /// The tools the request offered, whose schemas a tool use's input is kept to (`kept`).
    tools: Vec<ToolSpec>,
    /// Subscription tool-name mapping: the suffixed name the Model was offered, to the tool's own.
    tool_names: HashMap<String, String>,
    /// Whether a content block of any type has started and not stopped.
    in_block: bool,
    stop_reason: Option<String>,
    /// Whether message_delta gave a stop reason after the last content event.
    stop_reason_last: bool,
    usage: Usage,
    /// Whether message_stop arrived.
    complete: bool,
}

/// A block being streamed: its index and kind, its text so far (a tool use's input JSON as it
/// arrives) and, for thinking, its signature, and when it started.
struct OpenBlock {
    index: u64,
    kind: Kind,
    text: String,
    signature: String,
    started: Instant,
}

/// What a streamed block is.
#[derive(Clone, PartialEq, Eq)]
enum Kind {
    Text,
    Thinking,
    /// A tool use: its ID, its tool's name and the input its start event gave.
    Tool {
        id: String,
        name: String,
        input: Map<String, Value>,
    },
}

impl Stream {
    fn interrupted_text(&self) -> Option<Part> {
        let open = self.block.as_ref()?;
        if open.kind != Kind::Text || open.text.is_empty() {
            return None;
        }
        Some(Part {
            message_id: self.message_id.clone(),
            model: self.model.clone(),
            request_id: self.request_id.clone(),
            started_usage: self.started_usage.clone(),
            usage: self.usage.clone(),
            block: Block::Text(open.text.clone()),
        })
    }

    fn new(sent: Instant, model: &str, request_id: Option<String>) -> Stream {
        Stream {
            search: None,
            sent,
            first_event: None,
            first_text: None,
            text: String::new(),
            message_id: String::new(),
            model: model.to_owned(),
            request_id,
            started_usage: None,
            started: false,
            block: None,
            content: Vec::new(),
            tools: Vec::new(),
            tool_names: HashMap::new(),
            in_block: false,
            stop_reason: None,
            stop_reason_last: false,
            usage: Usage::unreported(),
            complete: false,
        }
    }

    /// Applies one event's data, reports a text part or a text block's end to `delta` and a block's
    /// start, a thinking or signature delta or a completed text or thinking block to `report`;
    /// `Ok(true)` once the message has stopped.
    fn apply(
        &mut self,
        data: &str,
        delta: &mut dyn FnMut(Delta),
        report: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        let event: Value = serde_json::from_str(data)
            .map_err(|error| failed(format!("unreadable reply event: {error}")))?;
        let kind = event["type"].as_str();
        if let Some("content_block_start" | "content_block_delta" | "content_block_stop") = kind {
            self.stop_reason_last = false;
        }
        match kind {
            Some("message_start") => {
                self.started = true;
                let message = &event["message"];
                if let Some(id) = message["id"].as_str() {
                    self.message_id = id.to_owned();
                }
                if let Some(model) = message["model"].as_str() {
                    self.model = model.to_owned();
                }
                if message["usage"].is_object() {
                    self.started_usage = Some(message["usage"].to_string());
                }
                self.count(&message["usage"]);
                // message_start counts only the output generated so far.
                self.usage.missing_output = true;
            }
            Some("content_block_start") => {
                self.in_block = true;
                report(Event::BlockStart);
                let block = &event["content_block"];
                if let Some(results) = &mut self.search {
                    results.observe(block, &mut self.text);
                }
                let kind = match block["type"].as_str() {
                    Some("text") => Kind::Text,
                    Some("thinking") => Kind::Thinking,
                    Some("tool_use") => Kind::Tool {
                        id: block["id"].as_str().unwrap_or_default().to_owned(),
                        name: {
                            let name = block["name"].as_str().unwrap_or_default();
                            self.tool_names
                                .get(name)
                                .map_or_else(|| name.to_owned(), Clone::clone)
                        },
                        input: block["input"].as_object().cloned().unwrap_or_default(),
                    },
                    // Other blocks are not reported yet.
                    _ => return Ok(false),
                };
                match &kind {
                    Kind::Tool { name, .. } => delta(Delta::ToolStart(name.clone())),
                    kind => delta(Delta::BlockStart {
                        thinking: *kind == Kind::Thinking,
                    }),
                }
                self.block = Some(OpenBlock {
                    index: event["index"].as_u64().unwrap_or_default(),
                    kind: kind.clone(),
                    text: String::new(),
                    signature: block["signature"].as_str().unwrap_or_default().to_owned(),
                    started: now,
                });
                match kind {
                    Kind::Thinking => self.push_thinking(block["thinking"].as_str()),
                    Kind::Text => self.push_text(block["text"].as_str(), now, delta),
                    Kind::Tool { .. } => {}
                }
            }
            Some("content_block_delta") => {
                let change = &event["delta"];
                match change["type"].as_str() {
                    Some("text_delta") => self.push_text(change["text"].as_str(), now, delta),
                    Some("input_json_delta") => {
                        let json = change["partial_json"].as_str().unwrap_or_default();
                        if let Some(block) = self.block.as_mut() {
                            if let Kind::Tool { .. } = block.kind {
                                block.text.push_str(json);
                            }
                        }
                        delta(Delta::ToolInput(json.to_owned()));
                    }
                    Some("thinking_delta") => {
                        let text = change["thinking"].as_str();
                        self.push_thinking(text);
                        delta(Delta::Thinking(text.unwrap_or_default().to_owned()));
                        report(Event::Thinking {
                            text: text.unwrap_or_default().to_owned(),
                            estimated_tokens: change["estimated_tokens"].as_f64(),
                        });
                    }
                    // The block keeps its last signature delta, as on the comparator.
                    Some("signature_delta") => {
                        let signature = change["signature"].as_str().unwrap_or_default();
                        if let Some(block) = self
                            .block
                            .as_mut()
                            .filter(|block| block.kind == Kind::Thinking)
                        {
                            signature.clone_into(&mut block.signature);
                        }
                        report(Event::Signature(signature.to_owned()));
                    }
                    _ => {}
                }
            }
            Some("content_block_stop") => {
                self.in_block = false;
                let index = event["index"].as_u64().unwrap_or_default();
                if let Some(block) = self.block.take_if(|block| block.index == index) {
                    let block = match block.kind {
                        Kind::Thinking => {
                            delta(Delta::BlockEnd);
                            self.content.push(Content::Thinking {
                                thinking: block.text.clone(),
                                origin: None,
                                signature: block.signature.clone(),
                            });
                            Block::Thinking {
                                thinking: block.text,
                                signature: block.signature,
                                duration: now.saturating_duration_since(block.started),
                            }
                        }
                        Kind::Text => {
                            delta(Delta::BlockEnd);
                            if !block.text.is_empty() {
                                self.content.push(Content::Text(block.text.clone()));
                            }
                            Block::Text(block.text)
                        }
                        Kind::Tool { id, name, input } => {
                            // The streamed input, or the start event's when none streamed.
                            let input = match block.text.trim() {
                                "" => input,
                                text => serde_json::from_str::<Map<String, Value>>(text)
                                    .unwrap_or_default(),
                            };
                            let call = kept(&ToolUse { id, name, input }, &self.tools);
                            delta(Delta::ToolUse(call.clone()));
                            self.content.push(Content::ToolUse(call.clone()));
                            Block::ToolUse(call)
                        }
                    };
                    report(Event::Block(Box::new(Part {
                        message_id: self.message_id.clone(),
                        model: self.model.clone(),
                        request_id: self.request_id.clone(),
                        started_usage: self.started_usage.clone(),
                        usage: self.usage.clone(),
                        block,
                    })));
                }
            }
            Some("message_delta") => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_owned());
                    self.stop_reason_last = true;
                }
                self.count(&event["usage"]);
            }
            Some("message_stop") => {
                self.complete = true;
                return Ok(true);
            }
            Some("error") => {
                let message = event["error"]["message"]
                    .as_str()
                    .unwrap_or("unknown error");
                return Err(failed(format!("the Provider reported an error: {message}")));
            }
            // Pings, thinking and other blocks add nothing to the reply's text.
            _ => {}
        }
        Ok(false)
    }

    fn push_text(&mut self, text: Option<&str>, now: Instant, delta: &mut dyn FnMut(Delta)) {
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.first_text.get_or_insert(now);
            self.text.push_str(text);
            if let Some(block) = self.block.as_mut().filter(|block| block.kind == Kind::Text) {
                block.text.push_str(text);
            }
            delta(Delta::Text(text.to_owned()));
        }
    }

    fn push_thinking(&mut self, thinking: Option<&str>) {
        if let Some(block) = self
            .block
            .as_mut()
            .filter(|block| block.kind == Kind::Thinking)
        {
            block.text.push_str(thinking.unwrap_or_default());
        }
    }

    /// Takes what a usage object of message_start or message_delta reports, as the comparator
    /// updates a reply's usage (chunk-apeq4vjx.js, wwe): a member it leaves out or sets to null
    /// keeps the earlier value, and so does an input, cache-read or cache-creation count of 0. The
    /// cache writes by duration are taken whenever they add up to more than 0, and then, without a
    /// cache-creation count, their sum gives it. Model usage's count of those writes follows.
    fn count(&mut self, usage: &Value) {
        let count = |value: &Value| value.as_u64();
        let positive = |name: &str| count(&usage[name]).filter(|&tokens| tokens > 0);
        let text = |name: &str| usage[name].as_str().map(str::to_owned);
        let cache = &usage["cache_creation"];
        let one_hour = count(&cache["ephemeral_1h_input_tokens"]);
        let five_minutes = count(&cache["ephemeral_5m_input_tokens"]);
        let written = one_hour.unwrap_or(0) + five_minutes.unwrap_or(0);
        let tools = &usage["server_tool_use"];
        let reported = &mut self.usage;
        reported.missing_input &= count(&usage["input_tokens"]).is_none();
        reported.missing_output &= count(&usage["output_tokens"]).is_none();
        let updates = [
            (&mut reported.input_tokens, positive("input_tokens")),
            (
                &mut reported.cache_creation_input_tokens,
                positive("cache_creation_input_tokens").or((written > 0).then_some(written)),
            ),
            (
                &mut reported.cache_read_input_tokens,
                positive("cache_read_input_tokens"),
            ),
            (&mut reported.output_tokens, count(&usage["output_tokens"])),
            (
                &mut reported.thinking_tokens,
                count(&usage["output_tokens_details"]["thinking_tokens"]),
            ),
            (
                &mut reported.web_search_requests,
                count(&tools["web_search_requests"]),
            ),
            (
                &mut reported.web_fetch_requests,
                count(&tools["web_fetch_requests"]),
            ),
            (
                &mut reported.cache_creation_1h_tokens,
                one_hour.filter(|_| written > 0),
            ),
            (
                &mut reported.cache_creation_5m_tokens,
                five_minutes.filter(|_| written > 0),
            ),
        ];
        for (field, value) in updates {
            if let Some(value) = value {
                *field = value;
            }
        }
        for (field, value) in [
            (&mut reported.service_tier, text("service_tier")),
            (&mut reported.inference_geo, text("inference_geo")),
            (&mut reported.speed, text("speed")),
        ] {
            if value.is_some() {
                *field = value;
            }
        }
        reported.count_cache_writes();
    }

    /// The complete reply to a request for `model`. The message is complete once message_stop
    /// arrived, or, as on the comparator, once message_delta gave a stop reason with no block
    /// open and no content event after it. A stream that ended before message_start was cut
    /// before any response content (P08-dropped-stream.json's boundary); one that ended after it
    /// and before the message was complete dropped the Turn, with the usage reported until then.
    fn finish(mut self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.complete || (self.stop_reason_last && !self.in_block);
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(match self.started {
                false => TurnError::Cut,
                true => dropped(self.usage),
            });
        };
        if let Some(results) = self.search {
            self.text = results.finish(self.text);
        }
        Ok(Reply {
            model: model.to_owned(),
            text: self.text,
            stop_reason: self.stop_reason,
            usage: self.usage,
            timeline: Timeline {
                sent: self.sent,
                first_event,
                first_text: self.first_text,
                finished: Instant::now(),
            },
            requests: 1,
            content: self.content,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, BufRead};

    use super::*;

    /// No context, as a request without a workspace has.
    static NONE: Context = Context {
        compacting: false,
        system: Vec::new(),
        reminders: Vec::new(),
        environment: None,
    };

    fn outbound<'a>(model: &'a str, messages: &'a [Message]) -> Outbound<'a> {
        Outbound {
            search: None,
            model,
            messages,
            tools: &[],
            context: &NONE,
        }
    }

    #[test]
    fn registered_claude_stream_ignores_gateway_headers_and_api_key() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![("200 OK", "text/event-stream", concat!(
            "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n"
        ).into())]);
        let mut client = Anthropic::new(|name| match name {
            "ANTHROPIC_CUSTOM_HEADERS" => Some("X-Extra: forbidden".into()),
            "ANTHROPIC_BASE_URL" => Some("http://127.0.0.1:1".into()),
            _ => Some("unused-key".into()),
        })
        .subscription();
        client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
        assert_eq!(
            client.endpoint.as_ref().unwrap().host_header(),
            "api.anthropic.com"
        );
        client.endpoint = Ok(endpoint);
        let reply = client
            .send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &Credential::api_key("synthetic-plan"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert_eq!(reply.text, "OK");
        let req = worker.join().unwrap().pop().unwrap();
        assert_eq!(req.line, "POST /api/v1/messages?beta=true HTTP/1.1\r\n");
        assert!(req
            .head
            .contains("Authorization: Bearer synthetic-plan\r\n"));
        assert!(req
            .head
            .contains(&format!("anthropic-beta: {}\r\n", plan_catalog_beta())));
        assert!(req
            .head
            .contains(&format!("User-Agent: {PLAN_USER_AGENT}\r\n")));
        assert!(req.head.contains("x-app: cli\r\n"));
        assert!(req
            .head
            .contains("anthropic-dangerous-direct-browser-access: true\r\n"));
        assert!(req.head.contains("x-claude-code-session-id: "));
        assert!(req.head.contains("x-client-request-id: "));
        assert!(req.head.contains("accept-encoding: gzip, deflate, br\r\n"));
        assert!(req.head.contains("connection: keep-alive\r\n"));
        assert!(!req.head.contains("X-Extra") && !req.head.contains("x-api-key"));
        let system = req.body["system"].as_array().unwrap();
        assert!(system[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("x-anthropic-billing-header: cc_version=2.1.337."));
        assert_eq!(
            system[1]["text"],
            "You are Claude Code, Anthropic's official CLI for Claude."
        );
        assert!(req.body["metadata"]["user_id"]
            .as_str()
            .unwrap()
            .contains("\"device_id\""));
    }

    const FREE_SESSION: &str = "ses_0123456789ababcdefghijklmn";
    const FREE_SSE: &str = concat!(
        "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n"
    );

    fn free_client(endpoint: &Endpoint) -> Anthropic {
        let base = format!("http://{}", endpoint.host_header());
        Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()))
            .opencode_free(FREE_SESSION.to_owned())
    }

    #[test]
    fn opencode_free_stream_uses_opencode_identity_headers() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            FREE_SSE.into(),
        )]);
        let client = free_client(&endpoint);
        let reply = client
            .send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &Credential::api_key("public"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert_eq!(reply.text, "OK");
        let req = worker.join().unwrap().pop().unwrap();
        assert!(
            req.line.starts_with("POST /v1/messages HTTP/1.1"),
            "{}",
            req.line
        );
        // The subscription TLS transport writes header names lowercase.
        let head = req.head.to_ascii_lowercase();
        assert!(head.contains("authorization: bearer public\r\n"), "{head}");
        assert!(
            head.contains("user-agent: opencode/latest/2.0.26/cli\r\n"),
            "{head}"
        );
        assert!(head.contains("anthropic-version:"), "{head}");
        assert!(!head.contains("x-api-key"), "{head}");
        for name in [
            "x-opencode-client: cli",
            "x-opencode-project: global",
            "x-opencode-session:",
            "x-opencode-session-id:",
            "x-session-affinity:",
            "x-session-id:",
        ] {
            assert!(head.contains(name), "{name} missing in {head}");
        }
        assert!(head.contains(FREE_SESSION), "{head}");
    }

    #[test]
    fn opencode_free_429_identifies_a_refusal_by_name_before_retrying() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "429 Too Many Requests",
            "application/json",
            r#"{"error":{"name":"FreeUsageLimitError","message":"Service overloaded."}}"#.into(),
        )]);
        let result = free_client(&endpoint).send(
            &outbound("fixture", &[Message::User("hello".into())]),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |event| assert!(!matches!(event, Event::Retry(_)), "unexpected retry"),
            &Interrupt::default(),
        );
        let Err(TurnError::Answered(answer)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
        assert_eq!(answer.should_retry.as_deref(), Some("false"));
        assert!(answer.message.contains("Service overloaded."));
        assert_eq!(worker.join().unwrap().len(), 1);
    }

    #[test]
    fn opencode_free_usage_limit_429_is_not_retried() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "429 Too Many Requests",
            "application/json",
            "{\"error\":{\"type\":\"FreeUsageLimitError\",\"message\":\"Free usage limit reached.\"}}".into(),
        )]);
        let client = free_client(&endpoint);
        let error = client
            .send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &Credential::api_key("public"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap_err();
        let TurnError::Answered(answer) = &error else {
            panic!("{error:?}")
        };
        assert_eq!(answer.status, 429);
        assert_eq!(worker.join().unwrap().len(), 1);
    }

    /// The free lane refuses `stream: false`, so even the retry engine's
    /// unstreamed last resort goes out streamed and is parsed as a stream.
    #[test]
    fn opencode_free_unstreamed_exchange_still_streams() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            FREE_SSE.into(),
        )]);
        let client = free_client(&endpoint);
        let credential = Credential::api_key("public");
        let messages = [Message::User("hello".into())];
        let outbound = outbound("fixture", &messages);
        let exchange = Exchange {
            effort: None,
            request: &outbound,
            follow_up: None,
            credential: &credential,
            streaming: Streaming::Off,
            thinking: Thinking::Disabled,
        };
        let reply = client
            .exchange(&exchange, &mut |_| {}, &mut |_| {}, &Interrupt::default())
            .unwrap();
        assert_eq!(reply.text, "OK");
        let req = worker.join().unwrap().pop().unwrap();
        assert_eq!(req.body["stream"], true, "body={}", req.body);
    }

    #[test]
    fn a_model_rejecting_disabled_thinking_is_retried_with_the_type_it_names() {
        // Newer models reject `"thinking": {"type": "disabled"}` and name the replacement
        // (sonnet-5-5: `between_tools`): the request goes out again with that type, and the
        // model keeps it for the rest of the process.
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![
            (
                "400 Bad Request",
                "application/json",
                json!({"error": {"type": "invalid_request_error", "message": "To turn thinking off on this model, send \"thinking\": {\"type\": \"between_tools\"} instead of {\"type\": \"disabled\"}."}})
                    .to_string(),
            ),
            ("200 OK", "text/event-stream", FREE_SSE.into()),
        ]);
        let base = format!("http://{}", endpoint.host_header());
        let client = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
        let reply = client
            .send(
                &outbound("thinking-retry-fixture", &[Message::User("hello".into())]),
                &Credential::api_key("fixture"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert_eq!(reply.text, "OK");
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].body["thinking"]["type"], "disabled");
        assert_eq!(requests[1].body["thinking"]["type"], "between_tools");
        assert_eq!(
            thinking_for("thinking-retry-fixture"),
            Thinking::BetweenTools
        );
    }

    #[test]
    fn registered_claude_refusal_redacts_the_grant_and_stops() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "403 Forbidden",
            "application/json",
            json!({"error":{"type":"denied", "message":"refused synthetic-plan"}}).to_string(),
        )]);
        let mut client = Anthropic::new(|_| None).subscription();
        client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
        client.endpoint = Ok(endpoint);
        let error = client
            .send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &Credential::api_key("synthetic-plan"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap_err();
        let TurnError::Answered(answer) = error else {
            panic!("expected a refusal")
        };
        assert_eq!(answer.message, "refused [redacted]");
        assert_eq!(answer.should_retry.as_deref(), Some("false"));
        assert_eq!(worker.join().unwrap().len(), 1);
    }

    /// A subscription 401 is never retried by the retry loop, with or without a Combo: one
    /// refresh, one resend, and the second 401 refuses the account whatever its body says.
    #[test]
    fn a_subscription_401_is_sent_twice_and_then_refuses_the_account() {
        for combo in [false, true] {
            let unauthorized =
                |body: Value| ("401 Unauthorized", "application/json", body.to_string());
            let (endpoint, worker) = super::super::catalog::tests::serve(vec![
                unauthorized(json!({"error":{"type":"authentication_error","message":"Expired"}})),
                unauthorized(json!({"error":{"message":"Still unauthorized"}})),
            ]);
            let mut client = Anthropic::new(|_| None).subscription();
            client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
            client.endpoint = Ok(endpoint);
            let stop = Interrupt::default();
            let mut retries = 0;
            let result = super::super::credentials::send_authorized(
                combo,
                |rejected| {
                    let mut key = Credential::api_key(if rejected.is_some() {
                        "renewed"
                    } else {
                        "stale"
                    });
                    key.combo = combo;
                    Ok((key, rejected.is_some()))
                },
                |key, delta, event| {
                    client.send(
                        &outbound("fixture", &[Message::User("hello".into())]),
                        key,
                        delta,
                        event,
                        &stop,
                    )
                },
                &mut |part| {
                    if matches!(part, Delta::Retry(_)) {
                        retries += 1;
                        stop.set();
                    }
                },
                &mut |_| {},
                &stop,
            );
            assert_eq!(retries, 0);
            let TurnError::Answered(answer) = result.unwrap_err() else {
                panic!("expected the second 401")
            };
            assert_eq!(answer.status, 401);
            assert!(answer.account_refused);
            assert_eq!(answer.message, "Still unauthorized");
            let requests = worker.join().unwrap();
            assert_eq!(requests.len(), 2);
            assert!(requests[0].head.contains("Bearer stale\r\n"));
            assert!(requests[1].head.contains("Bearer renewed\r\n"));
        }
    }

    #[test]
    fn xxh64_matches_the_reference_vectors() {
        assert_eq!(xxh64(b"", 0), 0xEF46DB3751D8E999);
        assert_eq!(xxh64(b"abc", 0), 0x44BC2CF5AD770999);
        assert_eq!(
            xxh64(
                b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
                0
            ),
            0x9E75A8E1C64F3E4F
        );
        let body = br#"{"model":"","messages":[],"stream":true}"#;
        assert_eq!(xxh64(body, CCH_SEED) & 0xFFFFF, 0xA35E3);
    }

    #[test]
    fn plan_signing_replaces_only_the_billing_placeholder() {
        // A nested `system` property inside historical tool input carries a
        // lookalike billing header: signing must leave it byte-identical and
        // sign only the top-level system block.
        let mut value = json!({
            "model": "m",
            "messages": [{"role": "assistant", "content": [{"type": "tool_use", "name": "t", "input": {"system": "x-anthropic-billing-header: cc_version=9; cch=00000;"}}]}],
            "system": [{"type": "text", "text": "x-anthropic-billing-header: cc_version=2.1.337.abc; cc_entrypoint=cli; cch=00000;"}],
            "max_tokens": 32000,
            "stream": true,
        });
        let signed = sign_plan_body(&mut value);
        assert!(signed.contains("cch=fb0a7;"), "{signed}");
        assert!(
            signed.contains(r#""system":"x-anthropic-billing-header: cc_version=9; cch=00000;""#),
            "{signed}"
        );
        // No billing header: unchanged.
        let mut empty = json!({});
        assert_eq!(sign_plan_body(&mut empty), "{}");
    }

    #[test]
    fn stainless_arch_name_maps_each_architecture_and_falls_back_to_other() {
        assert_eq!(stainless_arch_name("x86_64"), "x64");
        assert_eq!(stainless_arch_name("aarch64"), "arm64");
        assert_eq!(stainless_arch_name("x86"), "x86");
        assert_eq!(stainless_arch_name("riscv64"), "other");
    }

    #[test]
    fn stainless_os_name_maps_each_system_and_falls_back_to_other() {
        assert_eq!(stainless_os_name("macos"), "MacOS");
        assert_eq!(stainless_os_name("windows"), "Windows");
        assert_eq!(stainless_os_name("linux"), "Linux");
        assert_eq!(stainless_os_name("freebsd"), "FreeBSD");
        assert_eq!(stainless_os_name("openbsd"), "Other");
    }

    #[test]
    fn subscription_body_remaps_tool_names_and_the_stream_restores_them() {
        let mut names = HashMap::new();
        let body = subscription_body(
            r#"{"model":"m","messages":[{"role":"assistant","content":[{"type":"tool_use","id":"t","name":"lookup","input":{}}]}],"tools":[{"name":"lookup","description":"d","input_schema":{"type":"object"}}],"stream":true}"#,
            "device-id", "account-uuid",
            "session-1",
            false,
            &mut names,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["tools"][0]["name"], "Lookup");
        assert_eq!(value["tools"].as_array().unwrap().len(), 1);
        assert_eq!(value["messages"][0]["content"][0]["name"], "Lookup");
        assert_eq!(names["Lookup"], "lookup");
        // Models outside opus/fable/sonnet-5-5/haiku-5-5 reject system turns,
        // so the subscription body folds the update into the previous user turn.
        for model in ["claude-haiku-4-5-20251001", "claude-sonnet-4-6"] {
            let folded = subscription_body(
                r#"{"model":"m","messages":[{"role":"user","content":"One."},{"role":"system","content":"env"},{"role":"assistant","content":"Two."}]}"#,
                "device-id",
                "account-uuid",
                "session-1",
                false,
                &mut HashMap::new(),
            )
            .unwrap();
            let folded: Value = serde_json::from_str(&folded).unwrap();
            assert!(
                folded["messages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|message| message["role"] != "system"),
                "{model}"
            );
            assert_eq!(
                folded["messages"][0]["content"],
                json!([{"type": "text", "text": "One."}, {"type": "text", "text": "env"}]),
                "{model}"
            );
        }
        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.tool_names = names;
        let mut started = Vec::new();
        stream
            .apply(
                r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Lookup","input":{}}}"#,
                &mut |delta| started.push(delta),
                &mut |_| {},
            )
            .unwrap();
        assert!(started
            .iter()
            .any(|delta| matches!(delta, Delta::ToolStart(name) if name == "lookup")));
    }

    #[test]
    fn prompts_around_a_removed_thinking_only_reply_join_on_resume() {
        use crate::domain::journal::{reopen, Record};

        // The durable copy omits a signed thinking block that would require redaction.
        let resumed = reopen(vec![
            Record::Message(Message::User("First.".into())),
            Record::Message(Message::AssistantBlocks(Vec::new())),
            Record::Message(Message::User("Second.".into())),
            Record::Message(Message::Assistant("Answer.".into())),
        ]);
        assert!(resumed.repairs.is_empty());
        let wire = wire_messages(&resumed.history, &NONE, None);
        assert_eq!(wire.len(), 2);
        assert_eq!(
            wire[0],
            json!({"role":"user","content":[
                {"type":"text","text":"First."},
                {"type":"text","text":"Second."}
            ]})
        );
        assert_eq!(wire[1]["role"], "assistant");
        assert_eq!(wire[1]["content"][0]["text"], "Answer.");
    }

    /// The request carries the tools after the messages, each with its name, description and
    /// input schema; content blocks keep their members' order, and messages of one role in a row
    /// join (ADR 0025; fixtures/authorization/bash-default-deny-print.json).
    #[test]
    fn tool_blocks_and_tools_are_sent_in_the_comparators_shapes() {
        let call = ToolUse {
            id: "t1".into(),
            name: "Bash".into(),
            input: serde_json::from_str(r#"{"command":"mkdir marker","description":"d"}"#).unwrap(),
        };
        let messages = [
            Message::User("Go.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("t1", "No.")),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            Message::User("Again.".into()),
        ];
        let tools = &crate::application::tools::TOOLS[..1];
        let request = Outbound {
            search: None,
            model: "m",
            messages: &messages,
            tools,
            context: &NONE,
        };
        let body = request_body(&request, None, Streaming::On);
        let names: Vec<String> = serde_json::from_str::<Map<String, Value>>(&body)
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "messages",
                "tools",
                "max_tokens",
                "thinking",
                "stream"
            ]
        );
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["tools"][0]["name"], "Bash");
        assert_eq!(body["tools"][0]["input_schema"]["required"][0], "command");
        assert_eq!(body["messages"].as_array().unwrap().len(), 3);
        assert_eq!(
            body["messages"][1]["content"][0].to_string(),
            r#"{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"mkdir marker","description":"d"}}"#
        );
        assert_eq!(
            body["messages"][2]["content"].to_string(),
            r#"[{"type":"tool_result","content":"No.","is_error":true,"tool_use_id":"t1"},{"type":"text","text":"[Request interrupted by user for tool use]\n"},{"type":"text","text":"Again.","cache_control":{"type":"ephemeral"}}]"#
        );
        let ran = |is_error| ToolResult::ran("t2", "ok", is_error);
        assert_eq!(
            tool_result_json(&ran(Some(false))),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok","is_error":false}"#
        );
        assert_eq!(
            tool_result_json(&ran(None)),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok"}"#
        );
    }

    /// The request's one message cache marker is the last member of its last block: the
    /// tool_result that ends a tool loop's request (members tool_use_id, type, content,
    /// cache_control, or type, content, is_error, tool_use_id, cache_control), a system message
    /// that ends one, or a later prompt's follow-up reminder; no other block carries it, and a
    /// request of the first prompt alone, whose marker the comparator puts on the environment
    /// message after it, carries none (fixtures/context/read-tool-results-print.json,
    /// ancestor-local-user-print.json, fixtures/print/no-content-block-follow-up.json and
    /// stream-json-input-batching.json).
    #[test]
    fn the_last_block_of_the_request_carries_the_cache_marker() {
        let marked = |messages: &[Message], follow_up: Option<&str>| {
            let body: Value = serde_json::from_str(&request_body(
                &outbound("m", messages),
                follow_up,
                Streaming::On,
            ))
            .unwrap();
            let mut marks = Vec::new();
            for (at, message) in body["messages"].as_array().unwrap().iter().enumerate() {
                // A string carries no marker.
                let Some(blocks) = message["content"].as_array() else {
                    continue;
                };
                for (place, block) in blocks.iter().enumerate() {
                    if let Some(mark) = block.get("cache_control") {
                        assert_eq!(mark.to_string(), r#"{"type":"ephemeral"}"#);
                        let names: Vec<&String> = block.as_object().unwrap().keys().collect();
                        assert_eq!(names.last().unwrap().as_str(), "cache_control");
                        marks.push((at, place, names.len()));
                    }
                }
            }
            marks
        };
        let call = ToolUse {
            id: "t1".into(),
            name: "Read".into(),
            input: serde_json::from_str(r#"{"file_path":"a.txt"}"#).unwrap(),
        };
        let mut messages = vec![
            Message::User("Go.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "t1", "1\ta", None,
            ))]),
        ];
        assert!(marked(&messages[..1], None).is_empty());
        assert!(marked(&messages[..1], Some("Answer.")).is_empty());
        assert_eq!(marked(&messages, None), [(2, 0, 4)]);
        messages[2] =
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run("t1", "No"))]);
        assert_eq!(marked(&messages, None), [(2, 0, 5)]);
        messages.push(Message::System("Added a folder.".into()));
        assert_eq!(marked(&messages, None), [(3, 0, 3)]);
        let prompts = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        assert_eq!(marked(&prompts, None), [(2, 0, 3)]);
        assert_eq!(marked(&prompts, Some("Answer.")), [(2, 1, 3)]);
    }

    /// The comparator sends a typed prompt that is not the request's last message as a string,
    /// and the last one as one text block with the marker; the first prompt's message keeps the
    /// reminders as blocks, and a prompt after an interrupted call joins the rejection's message
    /// (lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, repeat-ping: requests 5,
    /// 6 and 8; P16-system-field.json).
    #[test]
    fn an_earlier_typed_prompt_is_sent_as_a_string() {
        let context = Context {
            compacting: false,
            system: Vec::new(),
            reminders: vec!["<system-reminder>\nr\n</system-reminder>".into()],
            environment: Some("env".into()),
        };
        let call = ToolUse {
            id: "t1".into(),
            name: "Bash".into(),
            input: serde_json::from_str(r#"{"command":"mkdir m"}"#).unwrap(),
        };
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Again.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run("t1", "No."))]),
            Message::User("Once more.".into()),
        ];
        let contents = |messages: &[Message]| -> Vec<String> {
            let request = Outbound {
                search: None,
                model: "m",
                messages,
                tools: &[],
                context: &context,
            };
            let body: Value =
                serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
            body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|message| message["content"].to_string())
                .collect()
        };
        let text = |text: &str| format!(r#"{{"type":"text","text":"{text}"}}"#);
        let marked = |text: &str| {
            format!(r#"{{"type":"text","text":"{text}","cache_control":{{"type":"ephemeral"}}}}"#)
        };
        let reminder = text(r"<system-reminder>\nr\n</system-reminder>");
        assert_eq!(
            contents(&messages[..3]),
            [
                format!("[{reminder},{}]", text("One.")),
                r#""env""#.to_owned(),
                format!("[{}]", text("Two.")),
                format!("[{}]", marked("Again.")),
            ]
        );
        let all = contents(&messages);
        assert_eq!(all[3], r#""Again.""#);
        assert_eq!(
            all[5],
            format!(
                r#"[{{"type":"tool_result","content":"No.","is_error":true,"tool_use_id":"t1"}},{}]"#,
                marked("Once more.")
            )
        );
    }

    fn events(wire: &'static str) -> Result<Reply, TurnError> {
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })?;
        stream.finish("m")
    }

    #[test]
    fn the_request_carries_the_prompt_unchanged_as_the_last_user_text_block() {
        let messages = [Message::User("Say \"hi\".\n".into())];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("claude-opus-5-5", &messages),
            None,
            Streaming::On,
        ))
        .unwrap();
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][0]["text"], "Say \"hi\".\n");
        assert_eq!(body["max_tokens"], MAX_OUTPUT_TOKENS);
        assert_eq!(body["thinking"]["type"], "disabled");
        assert_eq!(body["stream"], true);
    }

    #[test]
    fn interruption_reports_the_open_text_once_without_tool_fragments() {
        let mut stream = Stream::new(Instant::now(), "example", Some("req-test".into()));
        for data in [
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello "}}"#,
        ] {
            stream.apply(data, &mut |_| {}, &mut |_| {}).unwrap();
        }
        let part = stream.interrupted_text().unwrap();
        assert_eq!(part.block, Block::Text("Hello ".into()));
        assert_eq!(part.request_id.as_deref(), Some("req-test"));
        stream
            .apply(
                r#"{"type":"content_block_stop","index":0}"#,
                &mut |_| {},
                &mut |_| {},
            )
            .unwrap();
        assert!(stream.interrupted_text().is_none());
    }

    #[test]
    fn a_streamed_reply_joins_its_text_deltas_and_usage() {
        let reply = events(concat!(
            "event: message_start\r\n",
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"cache_read_input_tokens\":3,\"output_tokens\":1}}}\r\n\r\n",
            ": a comment\n\n",
            "event: content_block_start\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "event: ping\ndata: {\"type\":\"ping\"}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"hm\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Mock \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"reply.\"}}\n\n",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":5}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        ))
        .unwrap();
        assert_eq!(reply.text, "Mock reply.");
        assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            reply.usage,
            Usage {
                input_tokens: 12,
                output_tokens: 5,
                cache_read_input_tokens: 3,
                ..Usage::default()
            }
        );
        assert!(reply.timeline.first_text.is_some());
    }

    /// fixtures/print/stream-json-usage-and-request-id.json, message-start-usage-with-extra-fields:
    /// message_start's usage and then message_delta's, as the comparator updates a reply's usage
    /// (chunk-apeq4vjx.js); and that update's rules for zero, null and missing members.
    #[test]
    fn a_replys_usage_takes_each_usage_object_as_the_comparator_does() {
        let usage = |start: &str, delta: &str| {
            let wire = format!(
                "data: {{\"type\":\"message_start\",\"message\":{{\"usage\":{start}}}}}\n\n\
                 data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"end_turn\"}},\"usage\":{delta}}}\n\n\
                 data: {{\"type\":\"message_stop\"}}\n\n"
            );
            let wire: &'static str = Box::leak(wire.into_boxed_str());
            events(wire).unwrap().usage
        };
        let rich = r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":4,"output_tokens":2,"service_tier":"priority","cache_creation":{"ephemeral_5m_input_tokens":1,"ephemeral_1h_input_tokens":2},"server_tool_use":{"web_search_requests":1},"inference_geo":"us","extra_field":"kept?"}"#;
        assert_eq!(
            usage(rich, r#"{"output_tokens":9,"cache_read_input_tokens":5}"#),
            Usage {
                input_tokens: 21,
                output_tokens: 9,
                cache_creation_input_tokens: 3,
                cache_read_input_tokens: 5,
                web_search_requests: 1,
                cache_creation_1h_tokens: 2,
                cache_creation_5m_tokens: 1,
                counted_1h_tokens: 2,
                counted_5m_tokens: 1,
                service_tier: Some("priority".into()),
                inference_geo: Some("us".into()),
                ..Usage::default()
            }
        );
        // An input, cache-read or cache-creation count of 0 or null keeps the earlier one; an
        // output count of 0 replaces it, and null keeps it.
        let start = r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":4,"output_tokens":2}"#;
        let kept = Usage {
            missing_output: true,
            input_tokens: 21,
            output_tokens: 2,
            cache_creation_input_tokens: 3,
            cache_read_input_tokens: 4,
            ..Usage::default()
        };
        assert_eq!(
            usage(
                start,
                r#"{"input_tokens":0,"cache_creation_input_tokens":null,"cache_read_input_tokens":0,"output_tokens":null}"#
            ),
            kept
        );
        assert_eq!(
            usage(start, r#"{"output_tokens":0}"#),
            Usage {
                missing_output: false,
                output_tokens: 0,
                ..kept.clone()
            }
        );
        // The writes by duration are taken whenever they add up to more than 0; without a
        // cache-creation count, their sum gives it.
        assert_eq!(
            usage(
                start,
                r#"{"cache_creation":{"ephemeral_1h_input_tokens":7,"ephemeral_5m_input_tokens":null}}"#
            ),
            Usage {
                cache_creation_input_tokens: 7,
                cache_creation_1h_tokens: 7,
                counted_1h_tokens: 7,
                ..kept.clone()
            }
        );
        // With a cache-creation count, the writes are taken as given, and model usage counts the
        // one-hour writes up to it and the five-minute writes up to the rest (evidence
        // 99829239-4ecb-4eff-95c9-c75187536876, j14).
        assert_eq!(
            usage(
                r#"{"input_tokens":21,"cache_creation_input_tokens":2,"cache_read_input_tokens":4,"output_tokens":2,"cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1}}"#,
                r#"{"output_tokens":9}"#
            ),
            Usage {
                input_tokens: 21,
                output_tokens: 9,
                cache_creation_input_tokens: 2,
                cache_read_input_tokens: 4,
                cache_creation_1h_tokens: 4,
                cache_creation_5m_tokens: 1,
                counted_1h_tokens: 2,
                ..Usage::default()
            }
        );
        assert_eq!(
            usage(
                start,
                r#"{"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}}"#
            ),
            kept
        );
        // The thinking, tool and service members, and a later value of each.
        assert_eq!(
            usage(
                r#"{"output_tokens_details":{"thinking_tokens":4},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"speed":"fast"}"#,
                r#"{"server_tool_use":{"web_fetch_requests":3},"speed":"standard","service_tier":null}"#
            ),
            Usage {
                thinking_tokens: 4,
                web_search_requests: 1,
                web_fetch_requests: 3,
                speed: Some("standard".into()),
                ..Usage::unreported()
            }
        );
    }

    /// The request ID is the response's request-id, else its x-amzn-requestid; an empty value
    /// names none (fixtures/print/stream-json-usage-and-request-id.json; chunk-19h2agpx.js).
    #[test]
    fn the_request_id_falls_back_to_x_amzn_requestid() {
        let id = |headers: &[(&'static str, &'static str)]| {
            let headers = headers.to_vec();
            request_id(move |name| {
                headers
                    .iter()
                    .find(|(header, _)| header.eq_ignore_ascii_case(name))
                    .map(|(_, value)| *value)
            })
        };
        assert_eq!(id(&[]), None);
        assert_eq!(id(&[("request-id", "")]), None);
        assert_eq!(id(&[("request-id", "req_1")]).as_deref(), Some("req_1"));
        assert_eq!(
            id(&[("X-Amzn-RequestId", "amzn_1")]).as_deref(),
            Some("amzn_1")
        );
        assert_eq!(
            id(&[("request-id", ""), ("x-amzn-requestid", "amzn_1")]).as_deref(),
            Some("amzn_1")
        );
        assert_eq!(
            id(&[("x-amzn-requestid", "amzn_1"), ("request-id", "req_1")]).as_deref(),
            Some("req_1")
        );
        assert_eq!(id(&[("x-amzn-requestid", "")]), None);
    }

    /// fixtures/print/no-content-block-follow-up.json: the follow-up's prompt block gains a LF
    /// and the follow-up's text follows it, as a system reminder, in the same message.
    #[test]
    fn a_follow_up_adds_a_lf_to_the_prompt_and_its_text_as_a_system_reminder() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Say hello.\n".into()),
        ];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            Some("Nudge."),
            Streaming::On,
        ))
        .unwrap();
        let text = |text: &str| serde_json::json!({"type": "text", "text": text});
        // An earlier prompt with no reminders is a string, as the comparator sends it.
        assert_eq!(body["messages"][0]["content"], serde_json::json!("One."));
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([text("Two.")])
        );
        assert_eq!(
            body["messages"][2]["content"],
            serde_json::json!([
                text("Say hello.\n\n"),
                {
                    "type": "text",
                    "text": "<system-reminder>\nNudge.\n</system-reminder>",
                    "cache_control": {"type": "ephemeral"}
                }
            ])
        );
    }

    /// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044):
    /// the system field after the messages, the reminders before the first prompt and after a
    /// mention's Read result, the environment message after the first prompt's message as a
    /// string, and the cache breakpoint on the last block of the last message.
    #[test]
    fn the_context_goes_where_the_comparator_puts_it() {
        use crate::domain::context::{Attachment, Reading, SystemBlock};
        let context = Context {
            compacting: false,
            system: vec![
                SystemBlock {
                    text: "client".into(),
                    cached: false,
                },
                SystemBlock {
                    text: "identity".into(),
                    cached: true,
                },
            ],
            reminders: vec!["r1".into(), "r2".into()],
            environment: Some("env".into()),
        };
        let attached = Attachment {
            path: std::path::PathBuf::from(r"D:\w\a.txt"),
            reading: Reading::Whole,
            numbered: "1\ta".into(),
        };
        let messages = [
            Message::Attached(vec![attached.clone()]),
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let request = Outbound {
            search: None,
            model: "m",
            messages: &messages,
            tools: &[],
            context: &context,
        };
        let body = request_body(&request, None, Streaming::On);
        let names: Vec<String> = serde_json::from_str::<Map<String, Value>>(&body)
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "messages",
                "system",
                "max_tokens",
                "thinking",
                "stream"
            ]
        );
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body["system"],
            serde_json::json!([
                {"type": "text", "text": "client"},
                {"type": "text", "text": "identity", "cache_control": {"type": "ephemeral"}}
            ])
        );
        let text = |text: &str| serde_json::json!({"type": "text", "text": text});
        assert_eq!(
            body["messages"],
            serde_json::json!([
                {"role": "user", "content": attached.call()},
                {"role": "user", "content": [text(&attached.result()), text("r1"), text("r2"), text("One.")]},
                {"role": "system", "content": "env"},
                {"role": "assistant", "content": [text("Two.")]},
                {"role": "user", "content": [{"type": "text", "text": "Three.", "cache_control": {"type": "ephemeral"}}]},
            ])
        );
        // A string message that is last becomes one text block carrying the breakpoint.
        let messages = [Message::User("One.".into())];
        let request = Outbound {
            messages: &messages,
            ..request
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([{"type": "text", "text": "env", "cache_control": {"type": "ephemeral"}}])
        );
    }

    #[test]
    fn nested_tool_data_is_not_a_system_turn() {
        let call = ToolUse {
            name: "Read".into(),
            id: "one".into(),
            input: serde_json::from_str(r#"{"role":"system"}"#).unwrap(),
        };
        let messages = [Message::AssistantBlocks(vec![Content::ToolUse(call)])];
        assert!(!outbound("fixture", &messages).has_system_turn());
        assert!(outbound("fixture", &[Message::System("update".into())]).has_system_turn());
        let context = Context {
            compacting: false,
            environment: Some("workspace".into()),
            system: Vec::new(),
            reminders: Vec::new(),
        };
        let user = [Message::User("hello".into())];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &user)
        };
        assert!(request.has_system_turn());
    }

    #[test]
    fn request_body_keeps_the_system_turn_for_every_model() {
        // The comparator's shape, recorded by the parity fixtures. Folding for
        // models that reject system turns happens only in the subscription
        // body (`subscription_body`), never on the API-key path.
        let messages = [
            Message::User("One.".into()),
            Message::System("env".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        for model in [
            "claude-haiku-4-5-20251001",
            "claude-sonnet-4-6",
            "claude-opus-4-8",
        ] {
            let body: Value = serde_json::from_str(&request_body(
                &outbound(model, &messages),
                None,
                Streaming::On,
            ))
            .unwrap();
            assert_eq!(body["messages"][1]["role"], "system", "{model}");
        }
    }

    #[test]
    fn a_compacted_history_sends_the_summary_and_an_empty_system_turn() {
        // fixtures/context/compact-120x40.json, the first request after compaction: the
        // summary message as a string, an empty system turn, the kept reply, then the prompt
        // with its reminders; the environment follows it carrying the cache marker.
        let context = Context {
            compacting: false,
            system: Vec::new(),
            reminders: vec!["A reminder.".into()],
            environment: Some("Environment.".into()),
        };
        let messages = [
            Message::Summary("Earlier turns were condensed.".into()),
            Message::Assistant("Reply two.".into()),
            Message::User("Next prompt.".into()),
        ];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &messages)
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(
            body["messages"],
            serde_json::json!([
                {"role": "user", "content": "Earlier turns were condensed."},
                {"role": "system", "content": []},
                {"role": "assistant", "content": [{"type": "text", "text": "Reply two."}]},
                {"role": "user", "content": [
                    {"type": "text", "text": "A reminder."},
                    {"type": "text", "text": "Next prompt."},
                ]},
                {"role": "system", "content": [
                    {"type": "text", "text": "Environment.", "cache_control": {"type": "ephemeral"}},
                ]},
            ])
        );

        // The compaction request itself: the marker sits on the last reply before the
        // compaction prompt, which stays a plain string (the same fixture).
        let context = Context {
            compacting: true,
            ..NONE.clone()
        };
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Condense.".into()),
        ];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &messages)
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(body["messages"][0]["content"], "One.");
        assert_eq!(
            body["messages"][1]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        assert_eq!(body["messages"][2]["content"], "Condense.");
    }

    #[test]
    fn the_history_goes_before_the_prompt_and_text_parts_are_reported_as_they_arrive() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            None,
            Streaming::On,
        ))
        .unwrap();
        // Without streaming, the same request with stream false.
        let unstreamed: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            None,
            Streaming::Off,
        ))
        .unwrap();
        let mut streamed = body.clone();
        streamed["stream"] = Value::Bool(false);
        assert_eq!(unstreamed, streamed);
        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(body["messages"][1]["content"][0]["text"], "Two.");
        assert_eq!(body["messages"][2]["role"], "user");
        assert_eq!(body["messages"][2]["content"][0]["text"], "Three.");
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"world.\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let mut parts = Vec::new();
        let mut blocks = Vec::new();
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |delta| parts.push(delta), &mut |event| {
                if let Event::Block(part) = event {
                    blocks.push(part.block)
                }
            })
        })
        .unwrap();
        assert_eq!(blocks, [Block::Text("Hello world.".into())]);
        assert_eq!(
            parts,
            [
                Delta::BlockStart { thinking: false },
                Delta::Text("Hello ".into()),
                Delta::Text("world.".into()),
                Delta::BlockEnd
            ]
        );
    }

    /// A reset and an orderly close alike: the body ends, or cannot be read further, before
    /// message_stop and before message_delta gave a stop reason.
    #[test]
    fn a_stream_that_ends_before_message_stop_is_a_dropped_connection() {
        let result = events(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n\
             data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Mock\"}}\n\n",
        );
        let usage = Usage {
            input_tokens: 12,
            output_tokens: 1,
            missing_output: true,
            ..Usage::default()
        };
        assert_eq!(result.unwrap_err(), dropped(usage));
        let broken = std::io::BufReader::new(Failing(
            Some(b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n"),
            io::ErrorKind::ConnectionReset,
        ));
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(broken), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        assert_eq!(
            stream.finish("m").unwrap_err(),
            dropped(Usage::unreported())
        );
        // A body that ends before message_start was cut before any response content.
        assert_eq!(events("").unwrap_err(), TurnError::Cut);
    }

    /// Once message_delta has given a stop reason, with no block open and no content event after
    /// it, the message is complete when the body ends there, by an orderly end or a cut, as on the
    /// comparator (evidence 2d901d77-efe7-4fc8-a19a-2acb8b65c325, n-nostop-then-reply,
    /// p-drop5-then-reply and p-reset5-then-reply). A ping after it changes nothing. A block still
    /// open, a content event after it, or a message_delta without a stop reason leaves the stream
    /// dropped: the comparator sends the request again there, which ADR 0009 does not (evidence
    /// 368d52d8-24fd-4111-8492-bf7eb6905ff7, the s- cases).
    #[test]
    fn a_stream_that_ends_after_its_stop_reason_is_complete() {
        let start = "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello world.\"}}\n\n";
        let block_stop = "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n";
        let stop_reason = |reason: &str| {
            format!(
                "data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":{reason},\"stop_sequence\":null}},\"usage\":{{\"output_tokens\":5}}}}\n\n"
            )
        };
        let end_turn = stop_reason("\"end_turn\"");
        let ping = "data: {\"type\":\"ping\"}\n\n";
        let later_block = "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_stop\",\"index\":1}\n\n";
        // The wire, ended by an orderly end of the body or by a reset after it.
        let read = |wire: String, cut: bool| {
            let wire: &'static [u8] = Box::leak(wire.into_bytes().into_boxed_slice());
            let body: Box<dyn BufRead> = match cut {
                true => Box::new(std::io::BufReader::new(Failing(
                    Some(wire),
                    io::ErrorKind::ConnectionReset,
                ))),
                false => Box::new(wire),
            };
            let mut stream = Stream::new(Instant::now(), "m", None);
            read_events(body, |event| stream.apply(event, &mut |_| {}, &mut |_| {}))?;
            stream.finish("m")
        };
        let usage = Usage {
            input_tokens: 12,
            output_tokens: 5,
            ..Usage::default()
        };
        for cut in [false, true] {
            for wire in [
                format!("{start}{block_stop}{end_turn}"),
                format!("{start}{block_stop}{end_turn}{ping}"),
            ] {
                let reply = read(wire.clone(), cut).unwrap_or_else(|error| {
                    panic!("cut {cut}: {error:?} for {wire}");
                });
                assert_eq!(reply.text, "Hello world.");
                assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
                assert_eq!(reply.usage, usage);
            }
            for wire in [
                format!("{start}{end_turn}"),
                format!("{start}{block_stop}{end_turn}{later_block}"),
                format!("{start}{block_stop}{}", stop_reason("null")),
            ] {
                assert_eq!(
                    read(wire.clone(), cut).map(|reply| reply.text),
                    Err(dropped(usage.clone())),
                    "cut {cut}: {wire}"
                );
            }
        }
    }

    /// A body that yields its bytes, if any, then fails with an error of this kind.
    struct Failing(Option<&'static [u8]>, io::ErrorKind);

    impl Read for Failing {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            match self.0.take() {
                Some(bytes) => {
                    buffer[..bytes.len()].copy_from_slice(bytes);
                    Ok(bytes.len())
                }
                None => Err(io::Error::new(self.1, "test")),
            }
        }
    }

    /// An abort, a broken pipe or a close in the middle of a chunk is a cut like a reset; any
    /// other read error fails the Turn with its reason, and an invalid UTF-8 sequence in a line is
    /// read as a replacement character.
    #[test]
    fn only_a_cut_connection_drops_the_turn() {
        let start = b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n";
        let read = |body: Failing| {
            let mut stream = Stream::new(Instant::now(), "m", None);
            read_events(Box::new(std::io::BufReader::new(body)), |event| {
                stream.apply(event, &mut |_| {}, &mut |_| {})
            })
            .and_then(|()| stream.finish("m").map(|reply| reply.text))
        };
        for kind in [
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::ConnectionAborted,
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::UnexpectedEof,
        ] {
            assert_eq!(
                read(Failing(Some(start), kind)),
                Err(dropped(Usage::unreported())),
                "{kind:?}"
            );
        }
        assert_eq!(
            read(Failing(Some(start), io::ErrorKind::InvalidData)),
            Err(TurnError::Failed(
                "the reply stream broke off: test".to_owned()
            ))
        );
        let mut stream = Stream::new(Instant::now(), "m", None);
        let wire: &'static [u8] = b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"a\xffb\"}}\n\n\
            data: {\"type\":\"message_stop\"}\n\n";
        read_events(Box::new(wire), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        assert_eq!(stream.finish("m").unwrap().text, "a\u{FFFD}b");
    }

    /// Each block's start, each thinking and signature delta, with the estimate a thinking delta
    /// carries as any JSON number, and each completed block are reported as their events arrive;
    /// the block keeps its last signature delta. The shell gets the thinking block's start, text
    /// and end.
    #[test]
    fn stream_events_are_reported_as_they_arrive() {
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Hm.\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"\",\"estimated_tokens\":7}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"bG9uZ2VyLXNpZw==\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"n\",\"input\":{}}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"a\\\": \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"1, \\\"b\\\": 2}\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let (mut events, mut parts) = (Vec::new(), Vec::new());
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |data| {
            stream.apply(data, &mut |part| parts.push(part), &mut |event| {
                events.push(event)
            })
        })
        .unwrap();
        let thinking = |text: &str, estimated_tokens| Event::Thinking {
            text: text.to_owned(),
            estimated_tokens,
        };
        assert_eq!(
            events[..5],
            [
                Event::BlockStart,
                thinking("Hm.", None),
                thinking("", Some(7.0)),
                Event::Signature("bG9uZ2VyLXNpZw==".to_owned()),
                Event::Signature("c2ln".to_owned()),
            ]
        );
        let call = ToolUse {
            id: "t".into(),
            name: "n".into(),
            input: serde_json::from_str(r#"{"a": 1, "b": 2}"#).unwrap(),
        };
        assert_eq!(
            parts,
            [
                Delta::BlockStart { thinking: true },
                Delta::Thinking("Hm.".into()),
                Delta::Thinking(String::new()),
                Delta::BlockEnd,
                Delta::ToolStart("n".into()),
                Delta::ToolInput("{\"a\": ".into()),
                Delta::ToolInput("1, \"b\": 2}".into()),
                Delta::ToolUse(call.clone()),
            ]
        );
        assert!(matches!(
            &events[5],
            Event::Block(part) if matches!(
                &part.block,
                Block::Thinking { thinking, signature, .. } if thinking == "Hm." && signature == "c2ln"
            )
        ));
        // A tool use block is reported when it stops, its input joined from its deltas.
        assert_eq!(events[6], Event::BlockStart);
        assert!(matches!(
            &events[7],
            Event::Block(part) if part.block == Block::ToolUse(call.clone())
        ));
        assert_eq!(events.len(), 8);
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |data| {
            stream.apply(data, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        let reply = stream.finish("m").unwrap();
        assert!(matches!(&reply.content[1], Content::ToolUse(used) if *used == call));
    }

    /// A thinking block, then a text block: each is reported as it stops, with the message's ID
    /// and Model, the request's ID and the usage so far; only the text reaches the reply.
    #[test]
    fn completed_blocks_are_reported_with_their_message() {
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"model\":\"served\",\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Hm.\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi.\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let mut parts = Vec::new();
        let mut stream = Stream::new(Instant::now(), "m", Some("req_1".into()));
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |_| {}, &mut |event| {
                if let Event::Block(part) = event {
                    parts.push(part)
                }
            })
        })
        .unwrap();
        assert_eq!(stream.finish("m").unwrap().text, "Hi.");
        assert_eq!(parts.len(), 2);
        let Block::Thinking {
            thinking,
            signature,
            ..
        } = &parts[0].block
        else {
            panic!("{parts:?}");
        };
        assert_eq!((thinking.as_str(), signature.as_str()), ("Hm.", "c2ln"));
        assert_eq!(parts[1].block, Block::Text("Hi.".into()));
        for part in &parts {
            assert_eq!(part.message_id, "msg_1");
            assert_eq!(part.model, "served");
            assert_eq!(part.request_id.as_deref(), Some("req_1"));
            assert_eq!(part.usage.input_tokens, 12);
        }
    }

    #[test]
    fn an_error_event_is_a_failure_with_its_message() {
        let result = events(
            "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n",
        );
        assert_eq!(
            result.unwrap_err(),
            TurnError::Failed("the Provider reported an error: Overloaded".to_owned())
        );
    }

    #[test]
    fn custom_headers_are_name_value_lines_that_do_not_repeat_the_adapters_own() {
        assert_eq!(
            custom_headers("X-C09-Project: from-project-env\nAuthorization: Bearer t: u\r\nbad"),
            Ok(vec![
                ("X-C09-Project".to_string(), "from-project-env".to_string()),
                ("Authorization".to_string(), "Bearer t: u".to_string()),
            ])
        );
        let own = "x-api-key: k\nhost: h\nContent-length: 1\ntransfer-encoding: t\nCONNECTION: c";
        assert_eq!(custom_headers(&format!("{own}\nBad Name: v")), Ok(vec![]));
        assert_eq!(custom_headers(""), Ok(vec![]));
        // An LF ends the value; TAB and DEL inside it are kept.
        assert_eq!(
            custom_headers("X-C09-Ctl: a\nb\nX-Tab: a\tb\nX-Del: a\u{7f}b"),
            Ok(vec![
                ("X-C09-Ctl".to_string(), "a".to_string()),
                ("X-Tab".to_string(), "a\tb".to_string()),
                ("X-Del".to_string(), "a\u{7f}b".to_string()),
            ])
        );
    }

    #[test]
    fn a_custom_header_value_with_a_line_break_refuses_the_variable() {
        let message = |place: &str, problem: &str| {
            Err(format!(
                "Invalid ANTHROPIC_CUSTOM_HEADERS · Fix the environment variable · Invalid value \
                 for distinct header {place} parsed from ANTHROPIC_CUSTOM_HEADERS: it contains a \
                 line break at character {problem}."
            ))
        };
        assert_eq!(
            custom_headers("X-C09-Ctl: a\rb"),
            message("1 of 1", "2 (3 characters on 2 lines)")
        );
        // Every distinct name counts, the adapter's own and repeated ones once; the value is
        // trimmed first, and its places count characters.
        assert_eq!(
            custom_headers("x-api-key: k\nX-A: 1\nX-A: 2\r\nX-B:  é\r\rz \r\nX-C: c"),
            message("3 of 4", "2 (4 characters on 3 lines)")
        );
        let refused = Anthropic {
            effort: Default::default(),
            betas: None,
            subscription: false,
            endpoint: Ok(Endpoint::parse("http://127.0.0.1:9").unwrap()),
            gateway: None,
            api_key: Some("k".to_owned()),
            custom_headers: custom_headers("X-C09-Ctl: a\rb"),
            bootstrap_account_uuid: None,
            bootstrap_endpoint: None,
            free_session: None,
        };
        let request = Request {
            model: "m".into(),
            messages: vec![Message::User("hi".into())],
            tools: vec![],
            context: Default::default(),
        };
        assert!(matches!(
            refused.stream(
                &request,
                &Credential::api_key("k"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default()
            ),
            Err(TurnError::Invalid(_))
        ));
    }

    /// The Provider exists without a key, which gives no access, and without a base URL this build
    /// can reach: an unset one is https://api.anthropic.com, and only a plain http:// URL is
    /// reached. Print mode with a key refuses a base URL it cannot reach (ADR 0036's restatement of
    /// P06-cli-resolution.json).
    #[test]
    fn the_provider_exists_without_a_key_and_accepts_http_and_https() {
        let vars = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(other, _)| *other == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        let http = vars(&[
            ("ANTHROPIC_API_KEY", "k"),
            ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9"),
        ]);
        let reached = Anthropic::new(http);
        assert!(reached.reachable());
        assert_eq!(reached.credential(), Some(Credential::api_key("k")));
        let unconfigured: [&'static [(&str, &str)]; 4] = [
            &[("ANTHROPIC_BASE_URL", "http://127.0.0.1:9")],
            &[
                ("ANTHROPIC_API_KEY", ""),
                ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9"),
            ],
            &[("ANTHROPIC_API_KEY", "k")],
            &[
                ("ANTHROPIC_API_KEY", "k"),
                ("ANTHROPIC_BASE_URL", "https://127.0.0.1:9/"),
            ],
        ];
        for pairs in &unconfigured[..2] {
            let anthropic = Anthropic::new(vars(pairs));
            assert!(anthropic.reachable(), "{pairs:?}");
            assert_eq!(anthropic.credential(), None, "{pairs:?}");
        }
        for pairs in &unconfigured[2..] {
            assert!(Anthropic::new(vars(pairs)).reachable(), "{pairs:?}");
        }
        // A request to a base URL this build cannot reach fails before anything is sent.
        for url in ["file:///example", "https://"] {
            let anthropic = Anthropic::new(|name| match name {
                "ANTHROPIC_API_KEY" => Some("k".into()),
                "ANTHROPIC_BASE_URL" => Some(url.into()),
                _ => None,
            });
            assert_eq!(anthropic.credential(), Some(Credential::api_key("k")));
            let request = Request {
                model: "m".into(),
                messages: vec![Message::User("hi".into())],
                tools: vec![],
                context: Default::default(),
            };
            let key = Credential::api_key("k");
            assert_eq!(
                anthropic
                    .stream(
                        &request,
                        &key,
                        &mut |_| {},
                        &mut |_| {},
                        &Interrupt::default()
                    )
                    .err(),
                Some(TurnError::Failed(
                    "cannot reach the Provider: Invalid Anthropic base URL. Use HTTP or HTTPS."
                        .into()
                ))
            );
        }
    }

    #[test]
    fn combo_reset_header_can_stand_alone() {
        let header =
            |name: &str| (name == "anthropic-ratelimit-unified-reset").then_some("2000000000");
        let TurnError::Answered(answer) = answered(429, header, "limited", None, None) else {
            panic!("missing answer");
        };
        assert_eq!(answer.limit.unwrap().reset, Some(2_000_000_000));
    }

    /// A status line with extra header lines, as `serve` writes it after `HTTP/1.1 `.
    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    /// The subscription adapter against a loopback server, with an account UUID given so no
    /// bootstrap look-up is made.
    fn plan_client(endpoint: Endpoint) -> Anthropic {
        let mut client = Anthropic::new(|_| None).subscription();
        client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
        client.endpoint = Ok(endpoint);
        client
    }

    fn limited() -> String {
        json!({"error": {"type": "rate_limit_error", "message": "limited"}}).to_string()
    }

    /// A subscription 429 carrying either header of the account's own limit is final: one
    /// request, no wait, and a reset ahead within the remembered limits' bound is its limit's
    /// reset time; a claimless reset reaches a Combo only, as before.
    #[test]
    fn a_subscription_429_at_the_accounts_limit_is_sent_once_with_its_reset() {
        let reset = unix_now() + 3600;
        let far = unix_now() + 30 * 86400;
        let limit = |claim: &str, reset| {
            Some(Limit {
                claim: claim.into(),
                reset,
            })
        };
        for (headers, combo, expected) in [
            (
                format!(
                    "anthropic-ratelimit-unified-representative-claim: five_hour\r\n\
                     anthropic-ratelimit-unified-reset: {reset}"
                ),
                false,
                limit("five_hour", Some(reset)),
            ),
            (
                format!(
                    "anthropic-ratelimit-unified-overage-status: rejected\r\n\
                     anthropic-ratelimit-unified-reset: {reset}"
                ),
                true,
                limit("", Some(reset)),
            ),
            (
                format!(
                    "anthropic-ratelimit-unified-representative-claim: seven_day\r\n\
                     anthropic-ratelimit-unified-reset: {far}"
                ),
                false,
                limit("seven_day", None),
            ),
            (
                "anthropic-ratelimit-unified-overage-status: allowed\r\nx-should-retry: true"
                    .to_owned(),
                true,
                None,
            ),
        ] {
            let status = leak(format!("429 Too Many Requests\r\n{headers}"));
            let (endpoint, worker) =
                super::super::catalog::tests::serve(vec![(status, "application/json", limited())]);
            let mut key = Credential::api_key("synthetic-plan");
            key.combo = combo;
            let result = plan_client(endpoint).send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &key,
                &mut |part| assert!(!matches!(part, Delta::Retry(_)), "{headers}"),
                &mut |_| {},
                &Interrupt::default(),
            );
            let Err(TurnError::Answered(answer)) = result else {
                panic!("{result:?}")
            };
            assert_eq!(answer.status, 429);
            assert_eq!(answer.limit, expected, "{headers}");
            assert_eq!(answer.should_retry.as_deref(), Some("false"));
            assert_eq!(worker.join().unwrap().len(), 1, "{headers}");
        }
    }

    /// A subscription 429 without either header, and an API-key 429 with both, wait for a retry
    /// as before; the interrupt during the wait ends the Turn.
    #[test]
    fn other_429s_are_retried_as_before() {
        let both = leak(format!(
            "429 Too Many Requests\r\n\
             anthropic-ratelimit-unified-representative-claim: five_hour\r\n\
             anthropic-ratelimit-unified-overage-status: rejected\r\n\
             anthropic-ratelimit-unified-reset: {}",
            unix_now() + 3600
        ));
        let neither = "429 Too Many Requests\r\nanthropic-ratelimit-unified-reset: 2000000000";
        for (subscription, status) in [(true, neither), (false, both)] {
            let (endpoint, worker) =
                super::super::catalog::tests::serve(vec![(status, "application/json", limited())]);
            let base = format!("http://{}/api", endpoint.host_header());
            let client = if subscription {
                plan_client(endpoint)
            } else {
                Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()))
            };
            let stop = Interrupt::default();
            let mut retries = 0;
            let result = client.send(
                &outbound("fixture", &[Message::User("hello".into())]),
                &Credential::api_key("synthetic-key"),
                &mut |part| {
                    if matches!(part, Delta::Retry(_)) {
                        retries += 1;
                        stop.set();
                    }
                },
                &mut |_| {},
                &stop,
            );
            assert_eq!(result.unwrap_err(), TurnError::Interrupted, "{status}");
            assert_eq!(retries, 1, "{status}");
            assert_eq!(worker.join().unwrap().len(), 1);
        }
    }

    /// The levels need the status header; a window needs a used fraction from 0 to 1 and a reset
    /// ahead within eight days, and is kept as a percentage.
    #[test]
    fn plan_levels_keep_only_a_fraction_with_a_reset_ahead() {
        fn levels(headers: &[(&str, &str)]) -> Option<(Option<Value>, Option<Value>)> {
            plan_levels(
                |name| {
                    headers
                        .iter()
                        .find(|(other, _)| *other == name)
                        .map(|(_, value)| *value)
                },
                1_800_000_000,
            )
        }
        let status = ("anthropic-ratelimit-unified-status", "allowed");
        let both = [
            ("anthropic-ratelimit-unified-5h-utilization", "0.07"),
            ("anthropic-ratelimit-unified-5h-reset", "1800003600"),
            ("anthropic-ratelimit-unified-5h-status", "allowed"),
            ("anthropic-ratelimit-unified-7d-utilization", "1"),
            ("anthropic-ratelimit-unified-7d-reset", "1800691200"),
            ("anthropic-ratelimit-unified-7d-status", "rejected"),
        ];
        assert_eq!(levels(&both), None);
        let mut carried = vec![status];
        carried.extend(both);
        assert_eq!(
            levels(&carried),
            Some((
                Some(json!({"used": 7.0, "reset": 1_800_003_600u64})),
                Some(json!({"used": 100.0, "reset": 1_800_691_200u64})),
            ))
        );
        for (utilization, reset) in [
            ("1.5", Some("1800003600")),
            ("-0.1", Some("1800003600")),
            ("NaN", Some("1800003600")),
            ("42%", Some("1800003600")),
            ("0.5", None),
            ("0.5", Some("1799999999")),
            ("0.5", Some("1800000000")),
            ("0.5", Some("1800691201")),
            ("0.5", Some("inf")),
        ] {
            let mut headers = vec![
                status,
                ("anthropic-ratelimit-unified-5h-utilization", utilization),
            ];
            headers.extend(reset.map(|reset| ("anthropic-ratelimit-unified-5h-reset", reset)));
            assert_eq!(
                levels(&headers),
                Some((None, None)),
                "{utilization} {reset:?}"
            );
        }
        // Only a fraction of 1 is at the limit, and -0 is 0.
        for (utilization, expected) in [
            ("0.999996", 99.99),
            ("0.99995", 99.99),
            ("0.99994", 99.99),
            ("1", 100.0),
            ("-0", 0.0),
            ("0", 0.0),
        ] {
            let headers = [
                status,
                ("anthropic-ratelimit-unified-5h-utilization", utilization),
                ("anthropic-ratelimit-unified-5h-reset", "1800003600"),
            ];
            let (session, _) = levels(&headers).unwrap();
            let used = session.unwrap()["used"].as_f64().unwrap();
            assert_eq!(used, expected, "{utilization}");
            assert!(used.is_sign_positive(), "{utilization}");
            assert_eq!(format!("{used}% used"), format!("{expected}% used"));
        }
    }

    /// Whether a child test process's output says that exactly one test ran and passed.
    fn one_test_passed(stdout: &str) -> bool {
        let lines: Vec<_> = stdout.lines().map(str::trim_end).collect();
        lines.contains(&"running 1 test")
            && lines
                .iter()
                .any(|line| line.starts_with("test result: ok. 1 passed; 0 failed;"))
    }

    /// A child that ran no test, as one given a name that matches none does, fails the check.
    #[test]
    fn a_child_that_ran_no_test_fails_the_check() {
        let ran = "\nrunning 1 test\ntest adapters::output::anthropic::tests::x ... ok\n\n\
                   test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; \
                   finished in 0.01s\n\n";
        assert!(one_test_passed(ran));
        assert!(one_test_passed(&ran.replace('\n', "\r\n")));
        let none = "\nrunning 0 tests\n\n\
                    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; \
                    finished in 0.00s\n\n";
        assert!(!one_test_passed(none));
        assert!(!one_test_passed(""));
        let failed = "\nrunning 1 test\ntest x ... FAILED\n\n\
                      test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 9 filtered \
                      out; finished in 0.01s\n\n";
        assert!(!one_test_passed(failed));
    }

    /// Claude subscription replies store the account's levels, by account and revision, where a
    /// Combo's quota-aware strategy reads them; an API-key reply stores none.
    #[test]
    fn claude_subscription_replies_feed_account_quota_and_combo() {
        use crate::adapters::output::{credentials::Memory, profile::tests::Scratch};
        use crate::application::{
            chat::CredentialStore,
            combo::{parse_combos, SelectionState, TargetStatus},
        };
        use std::time::{Duration, SystemTime, UNIX_EPOCH};

        // Isolate the profile without changing the environment of other tests.
        const CHILD: &str = "RYUZI_TEST_CLAUDE_QUOTA";
        // The test's own name: a thread's name is `main` when tests run on one thread.
        const NAME: &str =
            "adapters::output::anthropic::tests::claude_subscription_replies_feed_account_quota_and_combo";
        if std::env::var_os(CHILD).is_none() {
            let root = Scratch::new("claude-quota");
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME])
                .env("RYUZI_CONFIG_DIR", &root.0)
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{stdout}");
            assert!(one_test_passed(&stdout), "{stdout}");
            return;
        }

        let [one, two, three, four] = ["one", "two", "three", "four"].map(|id| {
            let mut key = Credential::api_key("synthetic-plan");
            key.account_id = Some(id.into());
            key.revision = Some("same-revision".into());
            key.authorization = Some(json!({"plan_provider": "anthropic"}).into());
            key
        });
        let store = Memory::default();
        let quota = |key: &Credential| store.quota("anthropic", key, "fixture");
        let reset = unix_now() + 3600;
        let week = unix_now() + 86400;
        let window = |abbreviation: &str, utilization: &str, reset: u64| {
            format!(
                "\r\nanthropic-ratelimit-unified-{abbreviation}-utilization: {utilization}\
                 \r\nanthropic-ratelimit-unified-{abbreviation}-reset: {reset}"
            )
        };
        let status = "\r\nanthropic-ratelimit-unified-status: ";
        let ok = |headers: String| {
            (
                leak(format!("200 OK{headers}")),
                "text/event-stream",
                FREE_SSE.to_owned(),
            )
        };
        let refusal = |claim: &str, reset: u64, windows: String| {
            (
                leak(format!(
                    "429 Too Many Requests{status}rejected\
                     \r\nanthropic-ratelimit-unified-representative-claim: {claim}\
                     \r\nanthropic-ratelimit-unified-reset: {reset}{windows}"
                )),
                "application/json",
                limited(),
            )
        };
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![
            // Without the status header the limiter did not run: no level is read, and an
            // account without a row gets none.
            ok(window("5h", "0.25", reset)),
            ok(format!(
                "{status}allowed{}{}",
                window("5h", "0.25", reset),
                window("7d", "0.5", week)
            )),
            ok(format!(
                "{status}allowed_warning{}",
                window("5h", "0.3", reset)
            )),
            refusal(
                "five_hour",
                reset,
                window("5h", "1", reset) + &window("7d", "0.4", week),
            ),
            ok(format!("{status}allowed{}", window("5h", "0.1", reset))),
            // An answer at the seven-day limit, served from extra usage, then a refusal at it.
            ok(format!(
                "{status}allowed{}{}",
                window("5h", "0.2", reset),
                window("7d", "1", week)
            )),
            refusal(
                "seven_day",
                week,
                window("5h", "0.2", reset) + &window("7d", "1", week),
            ),
            ok(String::new()),
            ok(String::new()),
            ok(format!(
                "{status}allowed{}{}",
                window("5h", "-0", reset),
                window("7d", "0.999996", week)
            )),
        ]);
        let base = format!("http://{}/api", endpoint.host_header());
        let plan = plan_client(endpoint);
        let api = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
        let messages = [Message::User("hello".into())];
        let send = |client: &Anthropic, key: &Credential| {
            client.send(
                &outbound("fixture", &messages),
                key,
                &mut |part| assert!(!matches!(part, Delta::Retry(_))),
                &mut |_| {},
                &Interrupt::default(),
            )
        };
        let root = std::path::PathBuf::from(std::env::var_os("RYUZI_CONFIG_DIR").unwrap());
        let rows = || {
            std::fs::read_dir(&root)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| {
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("plan-")
                })
                .collect::<Vec<_>>()
        };

        send(&plan, &one).unwrap();
        assert!(quota(&one).is_none() && rows().is_empty());
        send(&plan, &one).unwrap();
        let first = quota(&one).unwrap();
        assert!(!first.stale && !first.exhausted);
        assert_eq!(first.session.unwrap().remaining, Some(0.75));
        assert_eq!(first.weekly.unwrap().remaining, Some(0.5));
        assert_eq!(
            first.weekly.unwrap().reset_at,
            Some(UNIX_EPOCH + Duration::from_secs(week))
        );
        // The row `ryuzi usage` writes for Claude: its members, percentages and labels.
        let saved = rows();
        let [saved] = &saved[..] else {
            panic!("{saved:?}")
        };
        let text = std::fs::read_to_string(saved).unwrap();
        assert!(!text.contains("synthetic-plan"));
        let row: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(row["codex"], false);
        assert_eq!(row["session"], json!({"used": 25.0, "reset": reset}));
        assert_eq!(row["weekly"], json!({"used": 50.0, "reset": week}));
        // A window the reply did not carry stays as saved.
        send(&plan, &one).unwrap();
        let partial = quota(&one).unwrap();
        assert_eq!(partial.session.unwrap().remaining, Some(0.7));
        assert_eq!(partial.weekly.unwrap().remaining, Some(0.5));

        // A refusal at the limit is sent once, and stores its windows for its own account.
        let Err(TurnError::Answered(answer)) = send(&plan, &two) else {
            panic!("expected the limit")
        };
        assert_eq!(
            answer.limit,
            Some(Limit {
                claim: "five_hour".into(),
                reset: Some(reset)
            })
        );
        let refused = quota(&two).unwrap();
        assert!(refused.exhausted);
        assert_eq!(refused.session.unwrap().remaining, Some(0.0));
        assert_eq!(refused.weekly.unwrap().remaining, Some(0.6));
        assert_eq!(quota(&one).unwrap().session.unwrap().remaining, Some(0.7));

        // The API-key path stores no subscription level.
        send(&api, &three).unwrap();
        assert!(quota(&three).is_none());
        assert_eq!(rows().len(), 2);

        // The targets a reset-aware Combo of `accounts` tries at `at`, and whether it lacked
        // every reading.
        let keys = [&one, &two, &four];
        let pick = |accounts: &[&str], at: SystemTime| {
            let targets: Vec<_> = accounts
                .iter()
                .map(|account| {
                    json!({"provider": "anthropic", "model": "fixture", "account": account})
                })
                .collect();
            let combo = parse_combos(
                &json!({"combos": {"team": {"strategy": "reset-aware", "targets": targets}}}),
            )
            .unwrap()
            .remove("team")
            .unwrap();
            let selected = SelectionState::default().select(
                &combo,
                at,
                |target| {
                    let key = keys
                        .into_iter()
                        .find(|key| key.account_id == target.account)?;
                    Some(TargetStatus {
                        quota: quota(key),
                        in_flight: 0,
                    })
                },
                || unreachable!(),
            );
            (selected.order, selected.quota_unknown)
        };
        assert_eq!(pick(&["two", "one"], SystemTime::now()), (vec![1], false));

        // An answer with a full window is served from extra usage: the account is not exhausted,
        // and the window is not kept as current.
        send(&plan, &four).unwrap();
        let extra = quota(&four).unwrap();
        assert!(!extra.exhausted && !extra.stale && extra.weekly.is_none());
        assert_eq!(extra.session.unwrap().remaining, Some(0.8));
        assert_eq!(pick(&["four"], SystemTime::now()), (vec![0], false));
        // A refusal with the same window exhausts the account until that window's reset.
        let Err(TurnError::Answered(answer)) = send(&plan, &four) else {
            panic!("expected the limit")
        };
        assert_eq!(
            answer.limit,
            Some(Limit {
                claim: "seven_day".into(),
                reset: Some(week)
            })
        );
        let refused = quota(&four).unwrap();
        assert!(refused.exhausted);
        assert_eq!(refused.weekly.unwrap().remaining, Some(0.0));
        let until = UNIX_EPOCH + Duration::from_secs(week);
        assert_eq!(refused.overall.reset_at, Some(until));
        assert_eq!(pick(&["four"], SystemTime::now()), (vec![], false));
        assert_eq!(pick(&["four"], until + Duration::from_secs(1)).0, [0]);

        // An answer without the status header clears a claimed exhaustion.
        send(&plan, &two).unwrap();
        let answered = quota(&two).unwrap();
        assert!(!answered.exhausted && answered.session.is_none());
        assert_eq!(answered.weekly.unwrap().remaining, Some(0.6));
        send(&plan, &four).unwrap();
        let answered = quota(&four).unwrap();
        assert!(!answered.exhausted && answered.weekly.is_none());
        assert_eq!(answered.session.unwrap().remaining, Some(0.8));
        let mut order = pick(&["two", "one", "four"], SystemTime::now()).0;
        order.sort_unstable();
        assert_eq!(order, [0, 1, 2]);
        assert_eq!(rows().len(), 3);

        // A fraction just below 1 stays below the limit, and -0 is 0.
        send(&plan, &one).unwrap();
        let row: Value = serde_json::from_str(&std::fs::read_to_string(saved).unwrap()).unwrap();
        assert_eq!(row["weekly"], json!({"used": 99.99, "reset": week}));
        assert_eq!(row["session"], json!({"used": 0.0, "reset": reset}));
        assert!(row["session"]["used"].as_f64().unwrap().is_sign_positive());
        let edge = quota(&one).unwrap();
        assert!(!edge.exhausted);
        assert_eq!(edge.session.unwrap().remaining, Some(1.0));
        assert!(edge.weekly.unwrap().remaining > Some(0.0));
        assert_eq!(worker.join().unwrap().len(), 10);
    }

    /// An error answer names the body's message and type, or the whole body when it is not an
    /// API error; the headers that bear on a retry, as sent; and the rate limit of a rejected
    /// request (fixtures/print/rate-limit-unified-429.json).
    #[test]
    fn error_answers_name_their_message_type_and_retry_headers() {
        let body = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let none = |_: &str| None;
        let TurnError::Answered(answer) = answered(401, none, body, Some("req_1".into()), None)
        else {
            panic!("not an answer");
        };
        assert_eq!(
            *answer,
            Answer {
                status: 401,
                account_refused: true,
                message: "invalid x-api-key".into(),
                kind: Some("authentication_error".into()),
                request_id: Some("req_1".into()),
                ..Answer::default()
            }
        );
        let TurnError::Answered(answer) = answered(502, none, "Bad gateway", None, None) else {
            panic!("not an answer");
        };
        assert_eq!(
            (answer.message.as_str(), answer.kind),
            ("Bad gateway", None)
        );
        let headers = [
            ("retry-after", "2"),
            ("x-should-retry", "false"),
            (
                "anthropic-ratelimit-unified-representative-claim",
                "five_hour",
            ),
            ("anthropic-ratelimit-unified-reset", "1800000000"),
        ];
        let header = |name: &str| {
            headers
                .iter()
                .find(|(other, _)| *other == name)
                .map(|(_, value)| *value)
        };
        let gateway = Some("127.0.0.1:9".to_owned());
        let TurnError::Answered(answer) = answered(429, header, body, None, gateway.clone()) else {
            panic!("not an answer");
        };
        assert_eq!(answer.retry_after.as_deref(), Some("2"));
        assert_eq!(answer.should_retry.as_deref(), Some("false"));
        assert_eq!(
            answer.limit,
            Some(Limit {
                claim: "five_hour".into(),
                reset: Some(1_800_000_000)
            })
        );
        assert_eq!(answer.gateway, gateway);
    }

    #[test]
    fn web_search_keeps_each_group_of_public_links_in_reply_order() {
        let blocks = [
            json!({"type":"text","text":"Start."}),
            json!({"type":"web_search_tool_result","content":[
                {"type":"web_search_result","title":"Heron","url":"https://example.org/h","encrypted_content":"private"},
                {"type":"web_search_result","title":"Egret","url":"https://example.org/e"}
            ]}),
            json!({"type":"text","text":"First."}),
            json!({"type":"text","text":"Next."}),
            json!({"type":"web_search_tool_result","content":[]}),
            json!({"type":"text","text":"Last."}),
        ];
        let expected = concat!(
            "Start.\n\nLinks: [{\"title\":\"Heron\",\"url\":\"https://example.org/h\"},",
            "{\"title\":\"Egret\",\"url\":\"https://example.org/e\"}]\n\n",
            "First.Next.\n\nNo links found.\n\nLast."
        );

        let body = json!({"content":blocks,"stop_reason":"end_turn"}).to_string();
        let reply = unstreamed(
            Box::new(std::io::Cursor::new(body)),
            Instant::now(),
            "m",
            None,
            true,
            &mut |_| {},
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(reply.text, expected);

        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.search = Some(SearchResults::default());
        let mut emit = |event: Value| {
            stream
                .apply(&event.to_string(), &mut |_| {}, &mut |_| {})
                .unwrap();
        };
        emit(json!({"type":"message_start","message":{"id":"search"}}));
        for (index, block) in blocks.iter().enumerate() {
            emit(json!({"type":"content_block_start","index":index,"content_block":block}));
            emit(json!({"type":"content_block_stop","index":index}));
        }
        emit(json!({"type":"message_stop"}));
        assert_eq!(stream.finish("m").unwrap().text, expected);
    }

    #[test]
    fn plan_billing_hash_matches_cli_vectors() {
        assert_eq!(plan_build_hash("hello"), "946");
        assert_eq!(plan_build_hash("hello world"), "576");
        assert_eq!(plan_build_hash("abcdefghijklmnopqrstuv"), "53e");
        let body = json!({"messages": [{"role": "user", "content": [
            {"type": "text", "text": "<system-reminder>skip</system-reminder>"},
            {"type": "text", "text": "hello world"}
        ]}]});
        assert_eq!(extract_first_user_text(&body), "hello world");
        assert_eq!(
            extract_first_user_text(&json!({"messages": [{"role": "user", "content": "hello"}]})),
            "hello"
        );
    }

    #[test]
    fn plan_beta_is_shape_matched_and_uses_installed_flags() {
        let base = select_plan_beta("claude-opus-5-5", &json!({}));
        assert!(base.contains("claude-code-20250219"));
        assert!(base.contains("oauth-2025-04-20"));
        assert!(base.contains("effort-2025-11-24"));
        assert!(base.contains("inline-tools-2026-09-15"));
        assert!(base.contains("per-turn-control-2026-07-01"));
        assert!(!base.contains("token-efficient-tools-2026-03-28"));
        assert!(!base.contains("code-execution-2025-08-25"));
        assert!(!base.contains("fine-grained-tool-streaming-2025-05-14"));
        assert_eq!(select_plan_beta("", &json!({})), plan_catalog_beta());

        let simple = select_plan_beta(
            "claude-haiku-4-5",
            &json!({"system": "s", "tools": [{"name": "Read"}],
                "messages": [{"role": "user", "content": "hi"}]}),
        );
        assert!(simple.contains("advisor-tool-2026-03-01"));
        assert!(simple.contains("cache-diagnosis-2026-04-07"));
        assert!(!simple.contains("advanced-tool-use-2025-11-20"));
        assert!(!simple.contains("effort-2025-11-24"));

        let mid = select_plan_beta(
            "claude-haiku-4-5",
            &json!({"messages": [
                {"role": "user", "content": "hi"},
                {"role": "system", "content": "x"}
            ]}),
        );
        assert!(!mid.contains("mid-conversation-system-2026-04-07"));
        // Haiku carries `claude-code` with or without tools, after the base list.
        assert!(mid.contains("prompt-caching-scope-2026-01-05,claude-code-20250219,"));
        assert!(!mid.starts_with("claude-code-20250219"));

        // The builder's order (AUDIT.md M4) for an agentic body on each Model family.
        let agent = json!({"system": "s", "tools": [{"name": "Read"}], "messages": [
            {"role": "user", "content": "hi"},
            {"role": "system", "content": "x"}
        ]});
        let base = "oauth-2025-04-20,interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,\
                    context-management-2025-06-27,prompt-caching-scope-2026-01-05";
        assert_eq!(
            select_plan_beta("claude-haiku-4-5", &agent),
            format!(
                "{base},claude-code-20250219,mid-conversation-tool-changes-2026-07-01,\
                 advisor-tool-2026-03-01,thinking-token-count-2026-05-13,cache-diagnosis-2026-04-07"
            )
        );
        assert_eq!(
            select_plan_beta("claude-sonnet-5", &agent),
            format!(
                "claude-code-20250219,{base},inline-tools-2026-09-15,advisor-tool-2026-03-01,\
                 thinking-token-count-2026-05-13,advanced-tool-use-2025-11-20,effort-2025-11-24,\
                 cache-diagnosis-2026-04-07"
            )
        );
        assert_eq!(
            select_plan_beta("claude-opus-5-5", &agent),
            format!(
                "claude-code-20250219,{base},per-turn-control-2026-07-01,\
                 mid-conversation-tool-changes-2026-07-01,inline-tools-2026-09-15,\
                 advisor-tool-2026-03-01,thinking-token-count-2026-05-13,\
                 advanced-tool-use-2025-11-20,effort-2025-11-24,cache-diagnosis-2026-04-07"
            )
        );
        // `extended-cache-ttl` only with a one-hour cache time, after `fast-mode`.
        let mut hour = agent.clone();
        hour["speed"] = json!("fast");
        hour["system"] = json!([{"type": "text", "text": "s",
            "cache_control": {"type": "ephemeral", "ttl": "1h"}}]);
        assert!(select_plan_beta("claude-opus-5-5", &hour).ends_with(
            "effort-2025-11-24,fast-mode-2026-02-01,extended-cache-ttl-2025-04-11,\
             cache-diagnosis-2026-04-07"
        ));
    }

    #[test]
    fn the_account_uuid_cache_keeps_a_real_identifier_and_remembers_a_failure() {
        let cache = std::sync::Mutex::new(HashMap::new());
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let real = "00000000-0000-4000-8000-0000000000aa";
        // A failed look-up is the empty string, and is not retried at once.
        assert_eq!(account_uuid_in(&cache, "failed", day, || None), "");
        assert_eq!(
            account_uuid_in(&cache, "failed", day, || panic!("fetched again")),
            ""
        );
        // A fetched identifier is sent and kept.
        assert_eq!(
            account_uuid_in(&cache, "fetched", day, || Some(real.into())),
            real
        );
        assert_eq!(
            account_uuid_in(&cache, "fetched", day, || panic!("fetched again")),
            real
        );
        // Its time is over: a refresh that fails keeps the previous identifier.
        let over = std::time::Duration::ZERO;
        assert_eq!(account_uuid_in(&cache, "fetched", over, || None), real);
        assert_eq!(
            account_uuid_in(&cache, "fetched", over, || Some("newer".into())),
            "newer"
        );
    }

    #[test]
    fn order_body_keeps_unnamed_members_in_their_order_before_stream() {
        let mut body = json!({
            "stream": true,
            "speed": "fast",
            "zeta": 1,
            "temperature": 1,
            "alpha": 2,
            "tool_choice": {"type": "auto"},
            "tools": [],
            "model": "m",
        });
        order_body(&mut body);
        let names: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "tools",
                "tool_choice",
                "temperature",
                "speed",
                "zeta",
                "alpha",
                "stream"
            ]
        );
    }

    #[test]
    fn the_one_hour_cache_is_found_on_tools_and_message_content() {
        let hour = json!({"type": "ephemeral", "ttl": "1h"});
        let five = json!({"type": "ephemeral", "ttl": "5m"});
        assert!(body_has_one_hour_cache(
            &json!({"tools": [{"name": "Read", "cache_control": hour}]})
        ));
        assert!(body_has_one_hour_cache(&json!({"messages": [
            {"role": "user", "content": [{"type": "text", "text": "hi", "cache_control": hour}]}
        ]})));
        assert!(!body_has_one_hour_cache(&json!({
            "system": [{"type": "text", "text": "s", "cache_control": five}],
            "tools": [{"name": "Read", "cache_control": five}],
            "messages": [{"role": "user",
                "content": [{"type": "text", "text": "hi", "cache_control": five}]}]
        })));
    }

    /// One subscription turn on a Haiku Model against a loopback server, with an account UUID given
    /// so no bootstrap look-up is made; the request as it arrived.
    fn haiku_plan_request(tools: &[ToolSpec]) -> super::super::catalog::tests::WireRequest {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            "data: {\"type\":\"message_start\",\"message\":{}}\n\n\
             data: {\"type\":\"message_stop\"}\n\n"
                .into(),
        )]);
        let mut client = Anthropic::new(|_| None).subscription();
        client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
        client.endpoint = Ok(endpoint);
        let messages = [Message::User("hi".into())];
        let mut request = outbound("claude-haiku-4-5", &messages);
        request.tools = tools;
        client
            .send(
                &request,
                &Credential::api_key("synthetic-plan"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        worker.join().unwrap().pop().unwrap()
    }

    #[test]
    fn a_haiku_subscription_turn_carries_claude_code_after_the_base_list() {
        let base = "anthropic-beta: oauth-2025-04-20,interleaved-thinking-2025-05-14,\
                    redact-thinking-2026-02-12,context-management-2025-06-27,\
                    prompt-caching-scope-2026-01-05,claude-code-20250219,";
        let bare = haiku_plan_request(&[]);
        assert!(
            bare.head
                .contains(&format!("{base}thinking-token-count-2026-05-13\r\n")),
            "{}",
            bare.head
        );
        let read = ToolSpec {
            name: "Read",
            description: "Reads a file.",
            schema: r#"{"type":"object","properties":{}}"#,
        };
        let tooled = haiku_plan_request(&[read]);
        assert!(
            tooled.head.contains(&format!(
                "{base}advisor-tool-2026-03-01,thinking-token-count-2026-05-13,\
                 cache-diagnosis-2026-04-07\r\n"
            )),
            "{}",
            tooled.head
        );
    }

    #[test]
    fn plan_sentinel_is_not_duplicated_when_already_present() {
        let mut body = json!({"system": [
            {"type": "text", "text": "prefix"},
            {"type": "text", "text": "You are Claude Code, Anthropic's official CLI for Claude."}
        ]});
        inject_plan_prompt(&mut body);
        assert_eq!(body["system"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn plan_tool_names_use_first_party_casing() {
        assert_eq!(
            plan_tool_subscription_name("multiedit").as_deref(),
            Some("MultiEdit")
        );
        assert_eq!(
            plan_tool_subscription_name("cron_create").as_deref(),
            Some("CronCreate")
        );
        assert_eq!(
            plan_tool_subscription_name("task_output").as_deref(),
            Some("TaskOutput")
        );
        assert_eq!(plan_tool_subscription_name("Read"), None);
    }

    #[test]
    fn subscription_modern_model_defaults_to_adaptive_thinking() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            concat!(
                "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
                "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
                "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\n",
                "data: {\"type\":\"message_stop\"}\n\n"
            )
            .into(),
        )]);
        // The bootstrap look-up fails on its own loopback server.
        let (bootstrap, refused) = super::super::catalog::tests::serve(vec![(
            "404 Not Found",
            "application/json",
            "{}".into(),
        )]);
        let mut client = Anthropic::new(|_| None).subscription();
        client.bootstrap_endpoint = Some(bootstrap);
        client.endpoint = Ok(endpoint);
        client
            .send(
                &outbound("claude-opus-5-5", &[Message::User("hello".into())]),
                // A credential of its own, so no other test's look-up is cached for it.
                &Credential::api_key("synthetic-plan-unknown-account"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
        assert!(refused.join().unwrap()[0]
            .line
            .contains("/claude_cli/bootstrap"));
        let req = worker.join().unwrap().pop().unwrap();
        // The billing signature covers the bytes on the wire, after the members are ordered.
        let sent = req.body.to_string();
        let system = req.body["system"][0]["text"].as_str().unwrap();
        let token = system.split("cch=").nth(1).unwrap().trim_end_matches(';');
        let placeholder = sent.replacen(&format!("cch={token};"), "cch=00000;", 1);
        assert_eq!(
            token,
            format!(
                "{:05x}",
                xxh64(plan_hash_view(&placeholder).as_bytes(), CCH_SEED) & 0xFFFFF
            )
        );
        assert_eq!(req.body["thinking"]["type"], "adaptive");
        assert_eq!(
            req.body["context_management"]["edits"][0]["type"],
            "clear_thinking_20251015"
        );
        // The Model's built-in default, as with a key (fixtures/print/effort-levels.json).
        assert_eq!(req.body["output_config"]["effort"], "medium");
        // The comparator's member order, `stream` last (AUDIT.md M13, the recorded
        // `bodyKeysInOrder` of fixtures/print/json-result.json).
        let names: Vec<&str> = req
            .body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "messages",
                "system",
                "metadata",
                "max_tokens",
                "thinking",
                "context_management",
                "output_config",
                "stream"
            ]
        );
        assert!(req.body["metadata"]["user_id"]
            .as_str()
            .unwrap()
            .contains(r#""account_uuid":"""#));
        assert!(req.head.contains(
            "anthropic-beta: claude-code-20250219,oauth-2025-04-20,\
             interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,\
             context-management-2025-06-27,prompt-caching-scope-2026-01-05,\
             per-turn-control-2026-07-01,mid-conversation-tool-changes-2026-07-01,\
             inline-tools-2026-09-15,advisor-tool-2026-03-01,thinking-token-count-2026-05-13,\
             advanced-tool-use-2025-11-20,effort-2025-11-24\r\n"
        ));
    }

    /// A request sent without streaming gets one JSON message: its text blocks are reported as
    /// completed blocks and joined into the reply, with its usage and stop reason.
    #[test]
    fn an_unstreamed_reply_is_read_from_one_json_message() {
        let body = r#"{"id":"msg_1","type":"message","role":"assistant","model":"served","content":[{"type":"text","text":"Hello "},{"type":"text","text":"world."}],"stop_reason":"end_turn","usage":{"input_tokens":12,"output_tokens":5}}"#;
        let (mut parts, mut blocks) = (Vec::new(), Vec::new());
        let reply = unstreamed(
            Box::new(body.as_bytes()),
            Instant::now(),
            "m",
            Some("req_1".into()),
            false,
            &mut |delta| parts.push(delta),
            &mut |event| {
                if let Event::Block(part) = event {
                    blocks.push(*part)
                }
            },
        )
        .unwrap();
        assert_eq!(reply.text, "Hello world.");
        assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            (reply.usage.input_tokens, reply.usage.output_tokens),
            (12, 5)
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1].block, Block::Text("world.".into()));
        assert_eq!(
            (blocks[0].message_id.as_str(), blocks[0].model.as_str()),
            ("msg_1", "served")
        );
        assert_eq!(parts[0], Delta::BlockStart { thinking: false });
    }
}
