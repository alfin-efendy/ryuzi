//! The Anthropic adapter and its exchange: the Provider as the environment configures it, each
//! request of a Turn with its retries and its one follow-up, and the user's custom headers.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::http::{self, Endpoint};
use super::super::sse::read_events;
use super::identity::{
    self, plan_catalog_beta, select_plan_beta, Lane, DEFAULT_BASE_URL, OWN_HEADERS,
};
use super::plan_headers::{
    answered, beyond_plan, plan_levels, plan_reset, plan_seconds, pointed, unix_now,
    ANSWER_HEADERS, PLAN_LIMIT_HEADERS,
};
use super::request::{request_body, tool_definitions, wire_messages, Outbound};
use super::stream::{failed, request_id, unstreamed, SearchResults, Stream};
use super::subscription::{
    order_body, plan_account_uuid, plan_device_id, plan_session_id, subscription_body,
};
use super::thinking::{plan_thinking_for, remember_thinking, thinking_for, Thinking};
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request, NO_EFFORT};
use crate::application::retry::{self, Interrupt, Streaming};
use crate::application::tools::{web_search::Search, ToolSpec};
use crate::domain::context::Context;
use crate::domain::model::{Offer, SelectedModel};
use crate::domain::session::Message;
use crate::domain::turn::{Connection, Event, Limit, Reply, TurnError};

/// How the comparator's message for an `ANTHROPIC_CUSTOM_HEADERS` value it cannot send begins.
const INVALID_CUSTOM_HEADERS: &str =
    "Invalid ANTHROPIC_CUSTOM_HEADERS · Fix the environment variable";

/// The comparator's waits on default settings (chunk-vxc4zt44.js, `BS` and `WS`; `oa`, `dm`,
/// `pgi`): a stream that sends nothing for its idle limit is closed, 180 s on the Provider's own
/// server and 300 s elsewhere; a request's response head is awaited for the SDK's 600 s; and a
/// streamed request to the Provider's own server waits for its head 180 s plus a second for each
/// started 32 KiB of the body, at most 599 s, and its one retry 599 s.
const OWN_IDLE: Duration = Duration::from_secs(180);
const STREAM_IDLE: Duration = Duration::from_secs(300);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
const FIRST_BYTE_CAP: Duration = Duration::from_secs(599);
const FIRST_BYTE_ALLOWANCE: usize = 32_768;
/// The Provider's own server, whose requests the comparator's first-byte window covers.
const OWN_HOST: &str = "api.anthropic.com";
/// The SDK's message for a request whose response head did not come in time
/// (chunk-apeq4vjx.js, `ion`).
const TIMED_OUT: &str = "Request timed out";
/// A token count that is given no limit waits as long as the SDK lets any request wait.
const COUNT_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(1)
} else {
    REQUEST_TIMEOUT
};

/// How long one request waits for its response head, then for each chunk of its stream, and how
/// it fails when the head does not come in time.
#[derive(Debug, PartialEq, Eq)]
struct Waits {
    head: Duration,
    idle: Duration,
    late: Connection,
}

impl Waits {
    /// The waits of a request of `body` bytes to `endpoint`, streamed or not; `escalated` when a
    /// request before it in the same retries got no response head within its first-byte window.
    fn of(endpoint: &Endpoint, body: usize, streaming: Streaming, escalated: bool) -> Self {
        let own = endpoint.host_header().eq_ignore_ascii_case(OWN_HOST);
        let idle = if own { OWN_IDLE } else { STREAM_IDLE };
        let waits = if own && streaming == Streaming::On {
            let allowance = Duration::from_secs(body.div_ceil(FIRST_BYTE_ALLOWANCE) as u64);
            let window = (OWN_IDLE + allowance).min(FIRST_BYTE_CAP);
            Waits {
                head: if escalated { FIRST_BYTE_CAP } else { window },
                idle,
                late: Connection::NoResponse {
                    waited: window,
                    retry: escalated.then_some(FIRST_BYTE_CAP),
                },
            }
        } else {
            Waits {
                head: REQUEST_TIMEOUT,
                idle,
                late: Connection::Other(TIMED_OUT.into()),
            }
        };
        waits.for_tests()
    }

    /// Short waits the executable tests set, in milliseconds.
    #[cfg(feature = "testing")]
    fn for_tests(self) -> Self {
        let ms = |name| {
            std::env::var(name)
                .ok()
                .and_then(|ms| ms.parse().ok())
                .map(Duration::from_millis)
        };
        Waits {
            head: ms("RYUZI_TEST_RESPONSE_HEAD_MS").unwrap_or(self.head),
            idle: ms("RYUZI_TEST_STREAM_IDLE_MS").unwrap_or(self.idle),
            ..self
        }
    }

    #[cfg(not(feature = "testing"))]
    fn for_tests(self) -> Self {
        self
    }
}

#[derive(Clone, Copy, Default)]
struct PromptCache {
    force_short: bool,
    enable_hour: bool,
    short_messages: bool,
    main: Option<bool>,
    other: Option<bool>,
}

impl PromptCache {
    fn hour(self, main: bool, subscription: Option<&Credential>) -> bool {
        if self.force_short {
            return false;
        }
        let setting = if main { self.main } else { self.other };
        setting.unwrap_or_else(|| {
            self.enable_hour
                || (main
                    && subscription.is_some_and(|key| !super::super::plan::claude_overage(key)))
        })
    }
}

/// The Messages endpoint of one Anthropic-compatible server, or why this build cannot reach its
/// base URL, with the environment's key, if any, and the user's custom headers, or the message
/// that refuses them.
pub struct Anthropic {
    pub effort: super::super::catalog::Effort,
    pub betas: Option<String>,
    subscription: bool,
    cache: PromptCache,
    pub(super) endpoint: Result<Endpoint, String>,
    /// The `host:port` of the base URL when it is not the Anthropic API's own, which the
    /// comparator names in its messages for server errors.
    gateway: Option<String>,
    api_key: Option<String>,
    pub(super) custom_headers: Result<Vec<(String, String)>, String>,
    /// A preset account UUID for tests, skipping the bootstrap fetch.
    pub(super) bootstrap_account_uuid: Option<String>,
    /// A loopback bootstrap endpoint for tests in place of the Anthropic API's.
    bootstrap_endpoint: Option<Endpoint>,
    /// The OpenCode Free session when this adapter serves the free lane: its
    /// identity headers replace Ryuzi's own, and its endpoint uses the subscription TLS shape.
    free_session: Option<String>,
}

impl Anthropic {
    /// The Provider's ID (ADR 0020), as `<provider-id>::<model-id>` names it (ADR 0001).
    pub const PROVIDER: &str = "anthropic";

    /// Only the executable tests' synthetic grant can reach the loopback mock.
    #[cfg(feature = "testing")]
    pub fn mock_grant(port: u16) -> Value {
        json!({
            "plan_provider": Self::PROVIDER, "client_id": identity::CLAUDE_CLIENT,
            "scope": "user:inference user:profile", "expires_at": u64::MAX,
            "access_token": format!("mock-claude-{port}"), "refresh_token": "synthetic-refresh",
        })
    }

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

    /// Environment overrides take priority over the Session's settings for each source.
    pub fn for_session(var: impl Fn(&str) -> Option<String>, workspace: &std::path::Path) -> Self {
        let mut client = Self::new(var);
        let (main, other) = super::super::settings::prompt_cache_hours(workspace);
        client.cache.main = client.cache.main.or(main);
        client.cache.other = client.cache.other.or(other);
        client
    }

    /// The adapter as `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL` and `ANTHROPIC_CUSTOM_HEADERS`
    /// configure it, looked up by `var`; an empty value counts as unset. The shell's Provider
    /// even without a key. Invalid endpoint URLs fail before anything is sent.
    pub fn new(var: impl Fn(&str) -> Option<String>) -> Anthropic {
        let var = |name| var(name).filter(|value: &String| !value.is_empty());
        let base_url = var("ANTHROPIC_BASE_URL").unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let enabled = |name| {
            var(name).is_some_and(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
        };
        let cache_hour = |name| match var(name).as_deref() {
            Some("1h") => Some(true),
            Some("5m") => Some(false),
            _ => None,
        };
        let endpoint = Endpoint::parse(&base_url)
            .ok_or_else(|| "Invalid Anthropic base URL. Use HTTP or HTTPS.".to_owned());
        Anthropic {
            effort: Default::default(),
            betas: None,
            subscription: false,
            cache: PromptCache {
                force_short: enabled("FORCE_PROMPT_CACHING_5M"),
                enable_hour: enabled("ENABLE_PROMPT_CACHING_1H"),
                short_messages: var("RYUZI_MESSAGES_PROMPT_CACHE_TTL").as_deref() == Some("5m"),
                main: cache_hour("RYUZI_PROMPT_CACHE_TTL"),
                other: cache_hour("RYUZI_SUBAGENT_PROMPT_CACHE_TTL"),
            },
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

    pub(super) fn subscription(&self) -> Self {
        Self {
            subscription: true,
            cache: self.cache,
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
    pub(super) fn send(
        &self,
        request: &Outbound<'_>,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let effort = match interrupt.settled_effort() {
            // The last resort told of a sub-agent is no level its Model lists: another one the
            // Session takes meanwhile does not replace it.
            Some(told) => Some(told.to_owned()).filter(|told| told != NO_EFFORT),
            None => (self.effort)
                .level_asked(Self::PROVIDER, request.model, interrupt.effort())
                .map_err(TurnError::Invalid)?,
        };
        let bad_request_before_content = Cell::new(false);
        let mut exchange = Exchange {
            effort: effort.as_deref(),
            request,
            follow_up: None,
            credential,
            streaming: Streaming::On,
            bad_request_before_content: &bad_request_before_content,
            thinking: if self.subscription {
                plan_thinking_for(request.model)
            } else {
                thinking_for(request.model)
            },
            escalated: false,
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
                        if interrupt.spent() {
                            return Err(error);
                        }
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
        let Some(follow_up) = interrupt.follow_up_of(&reply) else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        exchange.follow_up = Some(follow_up);
        let next = self.attempts(&exchange, delta, event, interrupt)?;
        Ok(reply.followed_up(follow_up, next))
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
        // Once a head did not come within its first-byte window, the retries wait longer for it.
        let mut escalated = false;
        let result = retry::send(
            interrupt,
            &mut |streaming| {
                let mut sinks = sinks.borrow_mut();
                let (delta, event) = &mut *sinks;
                if !std::mem::take(&mut first) {
                    delta(Delta::Resent);
                }
                let attempt = Exchange {
                    streaming,
                    escalated,
                    ..*request
                };
                let result = self.exchange(&attempt, *delta, *event, interrupt);
                escalated |= matches!(
                    result,
                    Err(TurnError::Unreachable(Connection::NoResponse { .. }))
                );
                result
            },
            &mut |retrying| {
                let mut sinks = sinks.borrow_mut();
                (sinks.0)(Delta::Retry(retrying.clone()));
                (sinks.1)(Event::Retry(retrying.clone()));
            },
        );
        let limit = request.request.context.compaction_attempts;
        if limit == 0 || self.free_session.is_some() {
            return result;
        }
        let mut result = result;
        let unstreamed = request.bad_request_before_content.get();
        let (streaming, remaining) = if unstreamed {
            (Streaming::Off, limit / 2)
        } else {
            (Streaming::On, limit - 1)
        };
        for _ in 0..remaining {
            interrupt.goes()?;
            if !request.bad_request_before_content.get()
                && !matches!(&result, Err(TurnError::Answered(answer)) if answer.status == 400 && !answer.account_refused && !answer.is_service_restriction() && answer.should_retry.as_deref() != Some("false"))
            {
                break;
            }
            // The measured compaction-specific fallback is immediate. The
            // ordinary retry engine above retains its backoff and limits for
            // overload and server errors.
            let mut sinks = sinks.borrow_mut();
            (sinks.0)(Delta::Resent);
            let attempt = Exchange {
                streaming,
                ..*request
            };
            let (delta, event) = &mut *sinks;
            result = self.exchange(&attempt, *delta, *event, interrupt);
        }
        result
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
        exchange.bad_request_before_content.set(false);
        let Exchange {
            effort,
            request,
            follow_up,
            credential,
            streaming,
            thinking,
            ..
        } = *exchange;
        // The free lane refuses `stream: false`; even the unstreamed last resort
        // goes out streamed and is reassembled from the stream.
        let streaming = if self.free_session.is_some() {
            Streaming::On
        } else if interrupt.turn().is_some_and(|turn| turn.whole) {
            Streaming::Off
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
        // The shell and print conversation correspond to repl_main_thread* and sdk.
        let main = !request.context.compacting
            && request.search.is_none()
            && !interrupt.turn().is_some_and(|turn| turn.helper);
        let extend_cache = self.free_session.is_none()
            && self
                .cache
                .hour(main, self.subscription.then_some(credential));
        let bounded = interrupt.bounds().map(|bounds| bounds.max_output);
        let max_tokens = bounded.or(settings.max_output_tokens);
        if effort.is_some()
            || max_tokens.is_some()
            || thinking != Thinking::Disabled
            || self.subscription
            || extend_cache
        {
            let mut json: Value = serde_json::from_str(&body).map_err(|e| failed(e.to_string()))?;
            if extend_cache {
                super::request::extend_cache(&mut json, self.cache.short_messages);
            }
            // `Effort::level` decides, the Model's default included, on a subscription as with
            // a key; a Model without effort gets no member.
            let unset = self.subscription && json.get("output_config").is_none();
            let resort = || last_resort(thinking, interrupt.effort()).filter(|_| unset);
            if let Some(effort) = effort.or_else(resort) {
                json["output_config"] = json!({"effort":effort});
            }
            if let Some(max) = max_tokens {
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
        let refused_by_opus =
            model.starts_with("claude-opus-4") && !model.starts_with("claude-opus-4-8");
        let keeps_system_turns = (model.starts_with("claude-opus") && !refused_by_opus
            || model.starts_with("claude-fable")
            || model.starts_with("claude-sonnet-5-5")
            // Documented (ADR 0099).
            || model.starts_with("claude-sonnet-5-6")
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
        let client_request_id = super::super::history::new_session_id();
        let authorization;
        let configured = self.betas.as_deref().or(settings.betas.as_deref());
        let lane = if self.subscription {
            let token = credential.secret();
            if token.is_empty() || !token.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(TurnError::Invalid("Invalid Claude access token.".into()));
            }
            authorization = format!("Bearer {token}");
            Lane::Plan {
                authorization: &authorization,
                session: &session_id,
                request_id: &client_request_id,
                beta: &beta,
            }
        } else if let Some(session) = self.free_session.as_deref() {
            authorization = format!("Bearer {}", credential.secret());
            Lane::Free {
                authorization: &authorization,
                session,
                beta: configured,
            }
        } else {
            Lane::Key {
                key: credential.secret(),
                beta: configured,
            }
        };
        let headers = identity::messages_headers(lane, custom_headers);
        let target = endpoint.target(if self.subscription {
            identity::PLAN_MESSAGES
        } else {
            identity::MESSAGES
        });
        let waits = Waits::of(endpoint, body.len(), streaming, exchange.escalated);
        let limit = Arc::new(http::ReadLimit::head_within(waits.head));
        let sent = Instant::now();
        // The free lane's own transport keeps its own limits.
        let posted = if endpoint.uses_subscription_tls() {
            http::post(endpoint, &target, &headers, body.as_bytes(), interrupt)
        } else {
            let body = body.as_bytes();
            http::post_stream(
                endpoint, &target, &headers, body, interrupt, waits.idle, &limit,
            )
        };
        let outcome = posted
            .map_err(|failure| match limit.expired() {
                true => TurnError::Unreachable(waits.late.clone()),
                false => http::unreached(failure),
            })
            .and_then(|response| {
                let model_limit = if self.subscription {
                    None
                } else {
                    super::super::quota::observe(Self::PROVIDER, credential, model, &response)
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
                        super::super::plan::observe(
                            Self::PROVIDER,
                            credential,
                            response.status == 200,
                            session,
                            weekly,
                        );
                    }
                    let beyond = beyond_plan(|name| response.header(name), now);
                    if let Some(until) = beyond.filter(|_| response.status == 200) {
                        super::super::plan::observe_beyond(Self::PROVIDER, credential, until);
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
                        answer.reached = Some(super::super::quota::reached(&claim, reset));
                        answer.limit = (!claim.is_empty() || reset.is_some())
                            .then_some(Limit { claim, reset });
                    }
                    if let TurnError::Answered(answer) = &mut error {
                        answer.pictures = pointed(&body, answer);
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
                let mut stream = Stream::new(sent, model, request_id);
                stream.search = request.search.map(|_| SearchResults::default());
                stream.tools = request.tools.to_vec();
                stream.tool_names = tool_names.clone();
                match streaming {
                    Streaming::On => {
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
                        exchange
                            .bad_request_before_content
                            .set(stream.bad_request_before_content);
                        if limit.expired() {
                            return Err(stream.stalled(waits.idle));
                        }
                        result?;
                        stream.finish(model)
                    }
                    Streaming::Off => {
                        let reply = unstreamed(response.body(), model, stream, delta, event);
                        if limit.expired() {
                            return Err(TurnError::Unreachable(Connection::Other(
                                TIMED_OUT.into(),
                            )));
                        }
                        reply
                    }
                }
            });
        outcome.map_err(|error| match interrupt.is_set() {
            true => TurnError::Interrupted,
            false if self.subscription => redact_subscription(error, credential.secret()),
            false => error,
        })
    }

    /// The error status `response` answered with, read to its end.
    fn answer(&self, response: http::Response, request_id: Option<String>) -> TurnError {
        if self.free_session.is_some() && matches!(response.status, 403 | 429) {
            return super::super::opencode::free_answer(response, request_id);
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
            redact(&mut answer.body);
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

/// The comparator's last resort on a subscription, for a Model with adaptive `thinking` of which
/// no default is known (ADR 0034): not for a request that asks for no level.
fn last_resort(thinking: Thinking, asked: Option<&str>) -> Option<&'static str> {
    (thinking == Thinking::Adaptive && asked != Some(NO_EFFORT)).then_some("high")
}

/// One request of a Turn: its content, the follow-up's text, if any, the key it is sent with,
/// whether it is streamed, and whether an attempt before it got no response head within its
/// first-byte window.
#[derive(Clone, Copy)]
struct Exchange<'a> {
    effort: Option<&'a str>,
    request: &'a Outbound<'a>,
    follow_up: Option<&'static str>,
    credential: &'a Credential,
    streaming: Streaming,
    bad_request_before_content: &'a Cell<bool>,
    thinking: Thinking,
    escalated: bool,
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

    /// The API's own server does, a subscription's always, and so does a base URL of the user's
    /// own that takes an API key (chunk-48dbct1s.js, `ugn`).
    fn serves_own_models(&self, key: &Credential) -> bool {
        let api = Endpoint::parse(DEFAULT_BASE_URL).map(|own| own.host_header());
        key.is_plan() || self.gateway == api || key.secret().starts_with("sk-ant-api")
    }

    fn connect(&self, _credential: &Credential) -> Result<Catalog, String> {
        Ok(Catalog::default())
    }

    fn effort_sent(&self, model: &str, key: &Credential, asked: Option<&str>) -> Option<String> {
        let level = self.effort.level_asked(Self::PROVIDER, model, asked).ok()?;
        let thinking = key.is_plan().then(|| plan_thinking_for(model));
        level.or_else(|| last_resort(thinking?, asked).map(str::to_owned))
    }

    fn compaction_limits(
        &self,
        model: &str,
        _key: &Credential,
        max_context: Option<u64>,
    ) -> crate::domain::turn::ModelLimits {
        let id = model.to_ascii_lowercase().replace('.', "-");
        // The comparator's MAX_CONTEXT_TOKENS supplies the window for an
        // unrecognized Model. Its known Models keep their own context size.
        let window = if id.ends_with("[2m]") {
            2_000_000
        } else if id.ends_with("[1m]")
            || ["opus", "sonnet", "haiku", "fable", "mythos"]
                .iter()
                .any(|family| id.starts_with(&format!("claude-{family}-5")))
        {
            1_000_000
        } else if id.starts_with("claude-3-")
            || ["opus", "sonnet", "haiku"]
                .iter()
                .any(|family| id.starts_with(&format!("claude-{family}-4")))
        {
            200_000
        } else {
            max_context.unwrap_or(1_000_000)
        };
        crate::domain::turn::ModelLimits {
            context_window: Some(window),
            max_output_tokens: Some(super::request::default_output_tokens(model)),
        }
    }

    /// Subscription access is not an API key for the configured Messages endpoint.
    fn counts_tokens(&self, key: &Credential) -> bool {
        !key.is_plan()
    }

    fn count_tokens(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[ToolSpec],
        key: &Credential,
        stop: &Interrupt,
        limit: Option<Duration>,
    ) -> Result<Option<u64>, TurnError> {
        if !self.counts_tokens(key) {
            return Ok(None);
        }
        super::super::credentials::Protected::open()
            .validate(Self::PROVIDER, key)
            .map_err(|error| TurnError::Invalid(error.0))?;
        let endpoint = self.endpoint.as_ref().map_err(|why| failed(why.clone()))?;
        let custom = self
            .custom_headers
            .as_ref()
            .map_err(|why| TurnError::Invalid(why.clone()))?;
        let headers = identity::count_headers(key.secret(), custom);
        let messages = match messages {
            [Message::User(text)] => vec![json!({"role":"user","content":text})],
            messages => wire_messages(messages, &Context::default(), None),
        };
        let body = json!({"model":model,"messages":messages,"tools":tool_definitions(tools)});
        let body = body.to_string();
        // The free lane's own transport keeps its own limits.
        let posted = if endpoint.uses_subscription_tls() {
            let target = endpoint.target(identity::COUNT_TOKENS);
            http::post(endpoint, &target, &headers, body.as_bytes(), stop)
        } else {
            let path = identity::COUNT_TOKENS;
            http::post_with_timeout(
                endpoint,
                path,
                &headers,
                body.as_bytes(),
                limit.unwrap_or(COUNT_TIMEOUT),
                Some(stop),
            )
        };
        posted.map_err(http::unreached).and_then(|response| {
            if response.status != 200 {
                return Err(self.answer(response, None));
            }
            let value: Value = serde_json::from_reader(response.body().take(65536))
                .map_err(|_| failed("Invalid token count response.".into()))?;
            value["input_tokens"]
                .as_u64()
                .map(Some)
                .ok_or_else(|| failed("Missing token count.".into()))
        })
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
        let store = super::super::credentials::Protected::open();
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
                    #[cfg(feature = "testing")]
                    if let Some(port) = key
                        .secret()
                        .strip_prefix("mock-claude-")
                        .and_then(|port| port.parse::<u16>().ok())
                    {
                        let mut client = self.subscription();
                        client.endpoint =
                            Ok(Endpoint::parse(&format!("http://127.0.0.1:{port}")).unwrap());
                        client.bootstrap_account_uuid =
                            Some("00000000-0000-4000-8000-000000000001".into());
                        return client.send(outbound, key, delta, event, interrupt);
                    }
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

/// `ANTHROPIC_CUSTOM_HEADERS`: one `Name: value` pair per line, at LF or CRLF. A line without a
/// colon, with a name that is not an HTTP token, or naming a header the adapter sets itself is
/// skipped. A value that keeps a line break (a lone CR) refuses the variable with the
/// comparator's message, which numbers the header among the distinct names in the variable.
pub(super) fn custom_headers(text: &str) -> Result<Vec<(String, String)>, String> {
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

#[cfg(test)]
mod tests {
    use super::super::subscription::{plan_hash_view, xxh64, CCH_SEED};
    use super::super::{request::outbound, PLAN_USER_AGENT};
    use super::*;

    /// Only a base URL of the user's own with a key that is not the API's may lack the family
    /// table's Models (chunk-48dbct1s.js, `ugn`).
    #[test]
    fn a_gateway_serves_its_own_models_only_with_an_api_key() {
        let mut plan = Credential::api_key("synthetic-plan");
        plan.authorization = Some(json!({"plan_provider": "anthropic"}).into());
        assert!(plan.is_plan());
        for (url, key, own) in [
            (None, Credential::api_key("other"), true),
            (
                Some("https://api.anthropic.com/"),
                Credential::api_key("other"),
                true,
            ),
            (
                Some("https://gateway.example"),
                Credential::api_key("other"),
                false,
            ),
            (
                Some("https://gateway.example"),
                Credential::api_key("sk-ant-api03-x"),
                true,
            ),
            // A subscription does not go to the base URL.
            (Some("https://gateway.example"), plan, true),
        ] {
            let client = Anthropic::new(|name| {
                (name == "ANTHROPIC_BASE_URL")
                    .then_some(url)
                    .flatten()
                    .map(str::to_owned)
            });
            assert_eq!(client.serves_own_models(&key), own, "{url:?}");
        }
    }

    #[test]
    fn registered_claude_stream_ignores_gateway_headers_and_api_key() {
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![("200 OK", "text/event-stream", concat!(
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

    /// The comparator's waits on default settings (chunk-vxc4zt44.js, `BS` and `WS`): on the
    /// Provider's own server a stream idles 180 s and a streamed request's head comes within
    /// 180 s plus a second for each started 32 KiB of its body, at most 599 s, and 599 s on its
    /// retry; elsewhere, and without streaming, the head waits the SDK's 600 s.
    #[test]
    fn a_request_waits_as_long_as_the_comparators_watchdogs_allow() {
        let own = Endpoint::parse("https://api.anthropic.com").unwrap();
        let gateway = Endpoint::parse("http://127.0.0.1:9").unwrap();
        let secs = Duration::from_secs;
        let unanswered = |waited, retry: Option<u64>| Connection::NoResponse {
            waited: secs(waited),
            retry: retry.map(secs),
        };
        let timed_out = Connection::Other("Request timed out".into());
        // The head and idle waits in seconds, and how a late head fails.
        let waits = |endpoint, body, streaming, escalated| {
            let Waits { head, idle, late } = Waits::of(endpoint, body, streaming, escalated);
            (head.as_secs(), idle.as_secs(), late)
        };
        let (on, off) = (Streaming::On, Streaming::Off);
        assert_eq!(waits(&own, 0, on, false), (180, 180, unanswered(180, None)));
        assert_eq!(waits(&own, 1, on, false), (181, 180, unanswered(181, None)));
        assert_eq!(
            waits(&own, 65_537, on, false),
            (183, 180, unanswered(183, None))
        );
        assert_eq!(
            waits(&own, 50 << 20, on, false),
            (599, 180, unanswered(599, None))
        );
        assert_eq!(
            waits(&own, 1, on, true),
            (599, 180, unanswered(181, Some(599)))
        );
        assert_eq!(waits(&own, 1, off, false), (600, 180, timed_out.clone()));
        assert_eq!(waits(&gateway, 1, on, false), (600, 300, timed_out.clone()));
        assert_eq!(waits(&gateway, 1, on, true), (600, 300, timed_out));
    }

    /// A token count the server never answers gives up after its timeout instead of waiting
    /// for ever (dogfood finding 26).
    #[test]
    fn a_token_count_without_an_answer_gives_up() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut client = Anthropic::new(|_| None);
        client.endpoint = Ok(Endpoint::parse(&format!("http://{address}")).unwrap());
        let (done, counted) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let key = Credential::api_key("synthetic");
            let count = client.count_tokens("fixture", &[], &[], &key, &Interrupt::default(), None);
            let _ = done.send(count.is_err());
        });
        let _silent = listener.accept().unwrap();
        assert_eq!(
            counted.recv_timeout(Duration::from_secs(30)),
            Ok(true),
            "the token count was still waiting"
        );
    }

    /// A count that is given a limit gives up after it, and not after the adapter's own, which is
    /// one second in the tests.
    #[test]
    fn a_token_count_gives_up_after_the_limit_it_is_given() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut client = Anthropic::new(|_| None);
        client.endpoint = Ok(Endpoint::parse(&format!("http://{address}")).unwrap());
        let (key, stop) = (Credential::api_key("synthetic"), Interrupt::default());
        let limit = Duration::from_millis(2500);
        let began = std::time::Instant::now();
        let count = client.count_tokens("fixture", &[], &[], &key, &stop, Some(limit));
        assert!(count.is_err());
        assert!(began.elapsed() >= limit, "{:?}", began.elapsed());
        drop(listener);
    }

    /// The interrupt ends a count whose request is out and whose answer does not come.
    #[test]
    fn a_token_count_ends_with_its_interrupt() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut client = Anthropic::new(|_| None);
        client.endpoint = Ok(Endpoint::parse(&format!("http://{address}")).unwrap());
        let stop = Interrupt::default();
        let (done, counted) = std::sync::mpsc::channel();
        let interrupt = stop.clone();
        std::thread::spawn(move || {
            let key = Credential::api_key("synthetic");
            let limit = Some(Duration::from_secs(300));
            let count = client.count_tokens("fixture", &[], &[], &key, &stop, limit);
            let _ = done.send(count.is_err());
        });
        let _silent = listener.accept().unwrap();
        interrupt.set();
        assert_eq!(counted.recv_timeout(Duration::from_secs(30)), Ok(true));
    }

    /// A plan's access is no key for the count request: a route with one counts nothing.
    #[test]
    fn a_plan_counts_no_tokens() {
        let mut plan = Credential::api_key("synthetic-plan");
        plan.authorization = Some(json!({"plan_provider": "anthropic"}).into());
        let client = Anthropic::new(|_| None);
        assert!(!client.counts_tokens(&plan));
        assert!(client.counts_tokens(&Credential::api_key("synthetic")));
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
            bad_request_before_content: &Cell::new(false),
            thinking: Thinking::Disabled,
            escalated: false,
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![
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

    /// A 400 that refused a picture points at pictures of the request as sent: the one at the
    /// path its message names, in a captioned result as in a message of its own, and those at
    /// `error.details.paths` with the longest side it allows (chunk-apeq4vjx.js `AZt`,
    /// chunk-1b4j8rqh.js `rec`, chunk-xprtf9ga.js `qAa`). A path that leads to no picture, and
    /// details of another error, point at nothing.
    #[test]
    fn a_refusal_for_a_picture_says_which_pictures_it_points_at() {
        use crate::domain::action::{Content, Image, ToolResult};
        use crate::domain::image::{Key, Listed, Pointed};
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let messages = [
            Message::UserBlocks(vec![Content::Image(image("cGFzdGVk"))]),
            Message::AssistantBlocks(vec![Content::Text("Reading.".into())]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult {
                image: Some(image("cmVhZA==")),
                ..ToolResult::ran("t1", "A chart.\n[Saved to D:\\p\\chart.png]", None)
            })]),
        ];
        let refusal = |message: &str, code: &str, paths: &[&str]| {
            (
                "400 Bad Request",
                "application/json",
                json!({"type": "error", "error": {
                    "type": "invalid_request_error",
                    "message": format!("{message}.source.base64.data: too large"),
                    "details": {
                        "error_code": code,
                        "paths": paths,
                        "max_side_length_pixels": 2000,
                    },
                }})
                .to_string(),
            )
        };
        let (pasted, read) = (Key::of("cGFzdGVk"), Key::of("cmVhZA=="));
        let listed = |pictures: Vec<Key>| {
            Some(Listed {
                pictures,
                max_side: 2000,
            })
        };
        let cases = [
            (
                refusal(
                    "messages.2.content.0.tool_result.content.1.image",
                    "image_dimensions_too_large",
                    &["messages.0.content.0", "messages.2.content.0.content.1"],
                ),
                Pointed {
                    listed: listed(vec![pasted.clone(), read.clone()]),
                    named: Some(read.clone()),
                },
            ),
            (
                refusal(
                    "messages.2.content.0.image",
                    "image_dimensions_too_large",
                    &["messages.1.content.0", "messages.0.content.0.source"],
                ),
                Pointed {
                    listed: listed(Vec::new()),
                    named: Some(read),
                },
            ),
            (
                refusal(
                    "messages.0.content.0.image",
                    "another_error",
                    &["messages.0.content.0"],
                ),
                Pointed {
                    listed: None,
                    named: Some(pasted),
                },
            ),
            (
                refusal("messages.9.content.0.image", "another_error", &[]),
                Pointed::default(),
            ),
        ];
        for (response, pointed) in cases {
            let body = response.2.clone();
            let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![response]);
            let base = format!("http://{}", endpoint.host_header());
            let client =
                Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
            let result = client.send(
                &outbound("fixture", &messages),
                &Credential::api_key("fixture"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            );
            let Err(TurnError::Answered(answer)) = result else {
                panic!("{result:?}")
            };
            assert_eq!(answer.pictures, pointed, "{body}");
            assert_eq!(worker.join().unwrap().len(), 1);
        }
    }

    #[test]
    fn registered_claude_refusal_redacts_the_grant_and_stops() {
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
            let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![
                unauthorized(json!({"error":{"type":"authentication_error","message":"Expired"}})),
                unauthorized(json!({"error":{"message":"Still unauthorized"}})),
            ]);
            let mut client = Anthropic::new(|_| None).subscription();
            client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
            client.endpoint = Ok(endpoint);
            let stop = Interrupt::default();
            let mut retries = 0;
            let result = super::super::super::credentials::send_authorized(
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
            cache: Default::default(),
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
    /// cli-resolution.json).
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
            // Outside a Combo the reset of a limit without a name is told all the same.
            (
                format!(
                    "anthropic-ratelimit-unified-overage-status: rejected\r\n\
                     anthropic-ratelimit-unified-reset: {reset}"
                ),
                false,
                None,
            ),
            (
                "anthropic-ratelimit-unified-overage-status: allowed\r\nx-should-retry: true"
                    .to_owned(),
                true,
                None,
            ),
        ] {
            let status = leak(format!("429 Too Many Requests\r\n{headers}"));
            let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
                status,
                "application/json",
                limited(),
            )]);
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
            let reached = answer.reached.expect("the proof of the account's limit");
            let claim = expected.as_ref().map_or("", |limit| &limit.claim);
            let window = crate::domain::account_limit::window(claim);
            let told = headers.contains(&reset.to_string()).then_some(reset);
            assert_eq!((reached.window, reached.reset), (window, told), "{headers}");
            assert_eq!(reached.at.is_some(), told.is_some(), "{headers}");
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
            let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
                status,
                "application/json",
                limited(),
            )]);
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
            "adapters::output::anthropic::client::tests::claude_subscription_replies_feed_account_quota_and_combo";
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
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![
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
            // One at the seven-day limit that says it is on extra usage.
            ok(format!(
                "{status}rejected\r\nanthropic-ratelimit-unified-overage-status: allowed{}",
                window("7d", "1", week)
            )),
        ]);
        let base = format!("http://{}/api", endpoint.host_header());
        let plan = plan_client(endpoint);
        let api = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
        let messages = [
            Message::User("hello".into()),
            Message::Assistant("reply".into()),
        ];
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

        // A reply at the limit that says so is known to be on extra usage.
        send(&plan, &one).unwrap();
        let known = crate::adapters::output::plan::extra_usage("anthropic", &one);
        assert_eq!(known, Some(("seven_day", week, true)));
        assert!(!quota(&one).unwrap().exhausted);
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 11);
        // Only the next request to four follows a successful full window.
        // An API key (4) and that extra-usage request (6) stay at five minutes.
        let hours = requests
            .iter()
            .map(|request| {
                request.body["messages"][1]["content"][0]["cache_control"]["ttl"] == "1h"
            })
            .collect::<Vec<_>>();
        assert_eq!(
            hours,
            [true, true, true, true, false, true, false, true, true, true, true]
        );
    }

    /// Capture one loopback request. Supplying the account UUID avoids a subscription bootstrap.
    fn capture_request(
        client: Anthropic,
        model: &str,
        tools: &[ToolSpec],
    ) -> super::super::super::catalog::tests::WireRequest {
        let messages = [Message::User("hi".into())];
        let mut request = outbound(model, &messages);
        request.tools = tools;
        capture_outbound(client, &request)
    }

    fn capture_outbound(
        client: Anthropic,
        request: &Outbound<'_>,
    ) -> super::super::super::catalog::tests::WireRequest {
        capture_bounded(client, request, &Interrupt::default())
    }

    fn capture_bounded(
        mut client: Anthropic,
        request: &Outbound<'_>,
        interrupt: &Interrupt,
    ) -> super::super::super::catalog::tests::WireRequest {
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            "data: {\"type\":\"message_start\",\"message\":{}}\n\n\
             data: {\"type\":\"message_stop\"}\n\n"
                .into(),
        )]);
        client.bootstrap_account_uuid = Some("00000000-0000-4000-8000-000000000001".into());
        client.endpoint = Ok(endpoint);
        client
            .send(
                request,
                &Credential::api_key("synthetic-plan"),
                &mut |_| {},
                &mut |_| {},
                interrupt,
            )
            .unwrap();
        worker.join().unwrap().pop().unwrap()
    }

    #[test]
    fn api_key_cache_ttl_without_effort() {
        let messages = [
            Message::User("hello".into()),
            Message::Assistant("hi".into()),
        ];
        let request = outbound("fixture", &messages);
        let client = Anthropic::new(|name| (name == "RYUZI_PROMPT_CACHE_TTL").then(|| "1h".into()));
        let sent = capture_outbound(client, &request);
        assert_eq!(
            sent.body["messages"][1]["content"][0]["cache_control"],
            json!({"type":"ephemeral","ttl":"1h"})
        );
    }

    #[test]
    fn compaction_cache_ttl_uses_the_side_request_setting() {
        let messages = [
            Message::User("hello".into()),
            Message::Assistant("reply".into()),
            Message::User("summarize".into()),
        ];
        let context = Context {
            compacting: true,
            ..Default::default()
        };
        let request = Outbound {
            context: &context,
            ..outbound("claude-opus-5-5", &messages)
        };
        for enabled in [false, true] {
            let client = Anthropic::new(|name| {
                (enabled && name == "ENABLE_PROMPT_CACHING_1H").then(|| "1".into())
            });
            let sent = capture_outbound(client.subscription(), &request);
            let mark = &sent.body["messages"][1]["content"][0]["cache_control"];
            assert_eq!(mark["type"], "ephemeral");
            assert_eq!(mark["ttl"] == "1h", enabled);
            assert_eq!(sent.head.contains("extended-cache-ttl"), enabled);
        }
    }

    #[test]
    fn cache_ttl_survives_folding_the_environment_into_a_user_message() {
        let messages = [Message::User("hello".into())];
        let context = Context {
            environment: Some("environment".into()),
            ..Default::default()
        };
        let request = Outbound {
            context: &context,
            ..outbound("claude-haiku-4-5", &messages)
        };
        let sent = capture_outbound(Anthropic::new(|_| None).subscription(), &request);
        let folded = &sent.body["messages"][0]["content"][1];
        assert_eq!(folded["text"], "environment");
        assert_eq!(
            folded["cache_control"],
            json!({"type":"ephemeral","ttl":"1h"})
        );
    }

    #[test]
    fn a_compacted_history_keeps_only_the_monitor_notice_on_subscription() {
        let context = Context {
            system: vec![crate::domain::context::SystemBlock {
                text: "Instructions.".into(),
                cached: false,
            }],
            ..Context::default()
        };
        let tools = [ToolSpec {
            name: "Bash",
            description: "Runs a command.",
            schema: r#"{"type":"object","properties":{}}"#,
        }];
        let history = [
            Message::Summary("Summary.".into()),
            Message::Assistant("Kept reply.".into()),
            Message::System("Monitor ended.".into()),
        ];
        for end in [2, 3] {
            let request = Outbound {
                context: &context,
                tools: &tools,
                ..outbound("claude-opus-5-5", &history[..end])
            };
            let sent = capture_outbound(Anthropic::new(|_| None).subscription(), &request);
            let messages = sent.body["messages"].as_array().unwrap();
            assert_eq!(messages[1]["role"], "assistant");
            assert_eq!(messages.len(), end);
            if end == 3 {
                assert_eq!(messages[2]["role"], "system");
                assert_eq!(messages[2]["content"][0]["text"], "Monitor ended.");
            }
        }
    }

    mod output_limit {
        use super::*;
        use crate::adapters::output::catalog::Levels;

        fn check(client: Anthropic, model: &str, expected: u64) {
            let plan = client.subscription();
            let sent = [client, plan].map(|client| {
                let body = capture_request(client, model, &[]).body;
                assert_eq!(body["model"], model);
                body["max_tokens"].as_u64().unwrap()
            });
            assert_eq!(sent, [expected; 2], "{model} with a key and a subscription");
        }

        macro_rules! limit {
            ($name:ident, $model:literal, $expected:literal) => {
                #[test]
                fn $name() {
                    check(Anthropic::new(|_| None), $model, $expected);
                }
            };
        }

        limit!(opus_3, "claude-3-opus", 4096);
        limit!(haiku_3, "claude-3-haiku", 4096);
        limit!(sonnet_3, "claude-3-sonnet", 8192);
        limit!(haiku_3_5, "claude-3-5-haiku", 8192);
        limit!(sonnet_3_5, "claude-3-5-sonnet", 8192);
        limit!(sonnet_3_7, "claude-3-7-sonnet-20250219", 32000);
        limit!(haiku_4_5, "claude-haiku-4-5", 32000);
        limit!(sonnet_4_0, "claude-sonnet-4-0", 32000);
        limit!(sonnet_4_5, "claude-sonnet-4-5", 32000);
        limit!(sonnet_4_6, "claude-sonnet-4-6", 32000);
        limit!(opus_4_0, "claude-opus-4-0", 32000);
        limit!(opus_4_1, "claude-opus-4-1", 32000);
        limit!(opus_4_5, "claude-opus-4-5", 32000);
        limit!(opus_4_6, "claude-opus-4-6", 64000);
        limit!(opus_4_7, "claude-opus-4-7", 64000);
        limit!(opus_4_8, "claude-opus-4-8", 64000);
        limit!(opus_5, "claude-opus-5", 64000);
        limit!(sonnet_5, "claude-sonnet-5", 64000);
        limit!(fable_5, "claude-fable-5", 64000);
        limit!(fable_5_1, "claude-fable-5-1", 64000);
        limit!(mythos_5, "claude-mythos-5", 64000);
        limit!(mythos_5_1, "claude-mythos-5-1", 64000);
        limit!(opus_5_5, "claude-opus-5-5", 128000);
        limit!(sonnet_5_5, "claude-sonnet-5-5", 128000);
        limit!(haiku_5_5, "claude-haiku-5-5", 128000);
        limit!(fable_5_2, "claude-fable-5-2", 128000);
        limit!(mythos_5_2, "claude-mythos-5-2", 128000);
        limit!(dated, "claude-3-5-haiku-20241022", 8192);
        limit!(long_context, "claude-opus-5-5[1m]", 128000);
        limit!(unknown, "custom-model", 32000);
        limit!(opus_5_6, "claude-opus-5-6", 128000);
        limit!(sonnet_5_6, "claude-sonnet-5-6", 128000);
        limit!(unknown_version, "claude-opus-5-7", 32000);

        /// A Model ID newer than the table keeps its family's 1M window for automatic compaction,
        /// and the 32000 output the comparator sends for one it does not know (stock
        /// fix-compact-window, sonnet56-ladder: `max_tokens` 32000,
        /// `[claude-code:unrecognized_model]`).
        #[test]
        fn a_newer_model_of_a_family_keeps_its_window() {
            let client = Anthropic::new(|_| None);
            for (model, output) in [
                ("claude-sonnet-5-7", 32000),
                ("claude-opus-5-7", 32000),
                ("claude-sonnet-5-6", 128000),
                ("claude-opus-5-6", 128000),
            ] {
                let limits = client.compaction_limits(model, &Credential::api_key("public"), None);
                assert_eq!(limits.context_window, Some(1_000_000), "{model}");
                assert_eq!(limits.max_output_tokens, Some(output), "{model}");
            }
        }

        /// A short helper request's own bounds take the place of the Model's limit and level.
        #[test]
        fn a_bounded_request_keeps_to_its_bounds() {
            use crate::application::retry::{Bounds, RequestTurn};
            let bounds = Bounds {
                effort: "low",
                max_output: 2108,
                attempts: 2,
            };
            let turn = RequestTurn::child("s", "agent-summary").bounded(bounds);
            let interrupt = Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)));
            let messages = [Message::User("notes".into())];
            let request = outbound("claude-haiku-5-5", &messages);
            let client = Anthropic::new(|_| None);
            let sent = capture_bounded(client, &request, &interrupt).body;
            assert_eq!(sent["max_tokens"], 2108);
            assert_eq!(sent["output_config"]["effort"], "low");
        }

        /// What a sub-agent asks for goes out with a key and on a subscription alike, over the
        /// level in force and over the last resort of adaptive thinking, which is sent only where
        /// no level is known and none was asked for (F12 R12, R66; ADR 0034;
        /// workflow-model-print.json, base, probes 0, 2, 11 and 17).
        #[test]
        fn a_sub_agents_request_carries_the_level_it_asks_for() {
            use crate::adapters::output::catalog::Effort;
            use crate::application::{chat::NO_EFFORT, retry::RequestTurn};
            let messages = [Message::User("task".into())];
            let model = "claude-opus-5-5";
            let request = outbound(model, &messages);
            let sent = |client: Anthropic, asked: Option<&str>| {
                let turn = RequestTurn::child("s", "agent:a1").asking(asked.map(str::to_owned));
                let interrupt = Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)));
                let body = capture_bounded(client, &request, &interrupt).body;
                body["output_config"]["effort"].as_str().map(str::to_owned)
            };
            // The Model's own default is in force, or no level at all.
            let listed = json!({"modelSettings":{"anthropic::claude-opus-5-5":{
                "effortLevels":["low","medium"]}}});
            for (settings, key, plan) in [
                (json!({}), Some("medium"), Some("medium")),
                (listed, None, Some("high")),
            ] {
                for (asked, key, plan) in [
                    (None, key, plan),
                    (Some("low"), Some("low"), Some("low")),
                    (Some("bogus"), key, plan),
                    (Some(NO_EFFORT), None, None),
                ] {
                    let client = || {
                        let mut client = Anthropic::new(|_| None);
                        client.effort = Effort::from_settings(&settings);
                        client
                    };
                    let carried = (sent(client(), asked), sent(client().subscription(), asked));
                    let expected = (key.map(str::to_owned), plan.map(str::to_owned));
                    assert_eq!(carried, expected, "{settings}, {asked:?}");
                    let grant = json!({"plan_provider":"anthropic","access_token":"synthetic"});
                    let told = [
                        Credential::api_key("synthetic"),
                        Credential::oauth(grant, None).unwrap(),
                    ]
                    .map(|key| client().effort_sent(model, &key, asked));
                    assert_eq!(told, [expected.0, expected.1], "{settings}, {asked:?}");
                }
            }
        }

        /// The last resort told of a sub-agent as it starts is what each of its requests carries,
        /// although its Model lists no such level and the person picks another one meanwhile.
        #[test]
        fn a_sub_agent_keeps_the_last_resort_it_was_told() {
            use crate::adapters::output::catalog::Effort;
            use crate::application::{chat::NO_EFFORT, retry::RequestTurn};
            let messages = [Message::User("task".into())];
            let model = "claude-opus-5-5";
            let request = outbound(model, &messages);
            let client = |picked: bool| {
                let mut client = Anthropic::new(|_| None).subscription();
                client.effort = Effort::from_settings(&json!({"modelSettings":{
                    "anthropic::claude-opus-5-5":{"effortLevels":["low","medium"]}}}));
                if picked {
                    client.effort.select("anthropic", model, "low").unwrap();
                }
                client
            };
            let grant = json!({"plan_provider":"anthropic","access_token":"synthetic"});
            let key = Credential::oauth(grant, None).unwrap();
            let told = client(false).effort_sent(model, &key, None).unwrap();
            assert_eq!(told, "high");
            for picked in [false, true] {
                for (settled, level) in [(told.as_str(), Some("high")), (NO_EFFORT, None)] {
                    let turn = RequestTurn::child("s", "agent:a1").settled(settled.to_owned());
                    let interrupt = Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)));
                    let body = capture_bounded(client(picked), &request, &interrupt).body;
                    let sent = body["output_config"]["effort"].as_str();
                    assert_eq!(sent, level, "{picked}, {settled:?}");
                }
            }
        }

        /// The resend with the thinking type a Model requires counts among the sends a short
        /// helper request may have.
        #[test]
        fn a_bounded_request_is_resent_with_thinking_only_within_its_attempts() {
            use crate::application::retry::{Bounds, RequestTurn};
            let refused = || {
                let error = json!({"type":"error","error":{"type":"invalid_request_error",
                    "message":"thinking: use adaptive"}});
                ("400 Bad Request", "application/json", error.to_string())
            };
            let cut = || ("reset", "", String::new());
            let messages = [Message::User("notes".into())];
            for (model, replies) in [
                ("bounded-cut", vec![cut(), refused()]),
                ("bounded-refused", vec![refused(), refused()]),
            ] {
                let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
                    effort: "low",
                    max_output: 2108,
                    attempts: 2,
                });
                let interrupt = Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)));
                let (endpoint, worker) = super::super::super::super::catalog::tests::serve(replies);
                let mut client = Anthropic::new(|_| None);
                client.endpoint = Ok(endpoint);
                let result = client.send(
                    &outbound(model, &messages),
                    &Credential::api_key("synthetic"),
                    &mut |_| {},
                    &mut |_| {},
                    &interrupt,
                );
                let answered =
                    matches!(result, Err(TurnError::Answered(answer)) if answer.status == 400);
                assert!(answered, "{model}");
                assert_eq!(worker.join().unwrap().len(), 2, "{model}");
            }
        }

        #[test]
        fn catalog_takes_precedence() {
            let client = Anthropic::new(|_| None);
            let model = "claude-opus-5-5";
            let mut levels = Levels::default();
            levels.max_output_tokens = Some(8123);
            client
                .effort
                .refresh("anthropic", [(model.to_owned(), levels)].into());
            check(client, model, 8123);
        }
    }

    /// What Anthropic documents of Opus 5.6 and Sonnet 5.6 (ADR 0099): thinking is always adaptive,
    /// medium is their effort, and a system message may stand among the others.
    #[test]
    fn the_5_6_models_are_asked_as_they_are_documented() {
        let messages = [Message::User("One.".into()), Message::System("Now.".into())];
        let context = crate::domain::context::Context {
            system: vec![crate::domain::context::SystemBlock {
                text: "Rules.".into(),
                cached: false,
            }],
            ..Default::default()
        };
        let tools = [ToolSpec {
            name: "Read",
            description: "Reads a file.",
            schema: r#"{"type":"object","properties":{}}"#,
        }];
        for model in ["claude-opus-5-6", "claude-sonnet-5-6"] {
            let mut request = outbound(model, &messages);
            request.context = &context;
            request.tools = &tools;
            let plan = Anthropic::new(|_| None).subscription();
            let body = capture_outbound(plan, &request).body;
            assert_eq!(body["thinking"]["type"], "adaptive", "{model}");
            assert_eq!(body["output_config"]["effort"], "medium", "{model}");
            let roles: Vec<_> = (body["messages"].as_array().unwrap().iter())
                .map(|message| message["role"].as_str().unwrap())
                .collect();
            assert_eq!(roles, ["user", "system"], "{model}");
        }
        // With a key the Model's own refusal names the type, in the words of the migration guides.
        let refusal = "\"thinking.type.disabled\" is not supported for this model. Use \
                       \"thinking.type.adaptive\" and to minimize thinking, set \
                       \"output_config.effort\" to \"low\".";
        assert_eq!(Thinking::required(refusal), Some(Thinking::Adaptive));
    }

    /// Anthropic lists the Models that take a system message among the others: of the Opus 4 ones
    /// only 4.8. The others refuse the request (live 400 on opus-4-6).
    #[test]
    fn an_opus_before_4_8_gets_a_system_turn_inside_the_users() {
        let messages = [Message::User("One.".into()), Message::System("Now.".into())];
        let context = crate::domain::context::Context {
            system: vec![crate::domain::context::SystemBlock {
                text: "Rules.".into(),
                cached: false,
            }],
            ..Default::default()
        };
        let tools = [ToolSpec {
            name: "Read",
            description: "Reads a file.",
            schema: r#"{"type":"object","properties":{}}"#,
        }];
        let kept = ["user", "system"].as_slice();
        let folded = ["user"].as_slice();
        for (model, expected) in [
            ("claude-opus-4-20250514", folded),
            ("claude-opus-4-1-20250805", folded),
            ("claude-opus-4-5-20251101", folded),
            ("claude-opus-4-6", folded),
            ("claude-opus-4-7", folded),
            ("claude-opus-4-8", kept),
            ("claude-opus-5", kept),
            ("claude-opus-5-5", kept),
        ] {
            let mut request = outbound(model, &messages);
            request.context = &context;
            request.tools = &tools;
            let plan = Anthropic::new(|_| None).subscription();
            let body = capture_outbound(plan, &request).body;
            let sent = body["messages"].as_array().unwrap();
            let roles: Vec<_> = (sent.iter())
                .map(|message| message["role"].as_str().unwrap())
                .collect();
            assert_eq!(roles, expected, "{model}");
            assert!(body["messages"].to_string().contains("Now."), "{model}");
        }
    }

    fn haiku_plan_request(tools: &[ToolSpec]) -> super::super::super::catalog::tests::WireRequest {
        capture_request(
            Anthropic::new(|_| None).subscription(),
            "claude-haiku-4-5",
            tools,
        )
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
    fn subscription_modern_model_defaults_to_adaptive_thinking() {
        let (endpoint, worker) = super::super::super::catalog::tests::serve(vec![(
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
        let (bootstrap, refused) = super::super::super::catalog::tests::serve(vec![(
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
}
