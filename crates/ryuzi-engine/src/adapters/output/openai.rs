//! The OpenAI Chat Completions API (ADR 0014) streams replies to prompts with their history.
//! The adapter reads the Provider's own environment variables,
//! `OPENAI_API_KEY` and `OPENAI_BASE_URL` (ADR 0004). Ryuzi identifies itself with its own
//! User-Agent and sends only the headers the API defines (ADR 0017, ADR 0037).
//! Registered Codex subscription requests use the Responses protocol in [`responses`].

pub(super) mod identity;
pub(super) mod responses;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::time::Instant;

use serde_json::{json, Value};

use super::http::{self, Endpoint};
use super::sse::read_events;
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::retry::{self, Interrupt, Streaming};
use crate::application::tools::{kept, ToolSpec};
use crate::domain::action::{Content, ToolUse};
use crate::domain::session::Message;
use crate::domain::turn::{
    reminder, Answer, Block, Event, Part, Reply, Timeline, TurnError, Usage,
};
#[cfg(test)]
use crate::identity::USER_AGENT;
#[cfg(any(test, feature = "testing"))]
pub(super) use identity::codex_user_agent;
use identity::DEFAULT_BASE_URL;
#[cfg(test)]
use identity::{codex_arch_name, codex_os_name, codex_version, os_version, valid_codex_version};

/// The variable the base URL comes from, which a dropped connection's message names.
const BASE_URL: &str = "OPENAI_BASE_URL";

/// The code OpenAI gives an unknown Model, and the kind of the answer that tells it.
const MODEL_NOT_FOUND: &str = "model_not_found";

/// The Chat Completions endpoint of one OpenAI-compatible server, or why this build cannot reach
/// its base URL, with the environment's key, if any.
pub struct OpenAi {
    pub effort: super::catalog::Effort,
    endpoint: Result<Endpoint, String>,
    api_key: Option<String>,
    /// The OpenCode Free session when this adapter serves the free lane: its
    /// identity headers replace Ryuzi's own, and its endpoint uses the subscription TLS shape.
    free_session: Option<String>,
}

impl OpenAi {
    /// The Provider's ID in the registry (ADR 0020), as `<provider-id>::<model-id>` names it
    /// (ADR 0001).
    pub const PROVIDER: &str = "openai";

    /// The adapter as `OPENAI_API_KEY` and `OPENAI_BASE_URL` configure it, looked up by `var`;
    /// an empty value counts as unset. The shell's Provider even without a key, which gives no
    /// access. An invalid base URL fails before anything is sent.
    pub fn new(var: impl Fn(&str) -> Option<String>) -> OpenAi {
        let var = |name| var(name).filter(|value: &String| !value.is_empty());
        let base_url = var(BASE_URL).unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        OpenAi {
            effort: Default::default(),
            endpoint: Endpoint::parse(&base_url)
                .ok_or_else(|| format!("{BASE_URL} is not a valid HTTP or HTTPS base URL")),
            api_key: var("OPENAI_API_KEY"),
            free_session: None,
        }
    }

    /// Marks this adapter as the OpenCode Free lane for `session`: the upstream
    /// accepts only the CLI's identity (v2 User-Agent, session headers) over an
    /// subscription TLS handshake.
    pub fn opencode_free(mut self, session: String) -> Self {
        if let Ok(endpoint) = &mut self.endpoint {
            endpoint.use_subscription_tls();
        }
        self.free_session = Some(session);
        self
    }

    /// Whether the configured base URL is valid.
    pub fn reachable(&self) -> bool {
        self.endpoint.is_ok()
    }

    /// The environment's key, which is kept for this process only (ADR 0010).
    pub fn credential(&self) -> Option<Credential> {
        self.api_key.clone().map(Credential::api_key)
    }

    /// Runs the request and, after a completed empty reply, sends one follow-up (ADR 0039).
    fn send(
        &self,
        mut exchange: Exchange<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let reply = self.attempts(exchange, delta, event, interrupt)?;
        if !reply.cut_call
            && (reply.content.iter()).any(|block| matches!(block, Content::ToolUse(_)))
        {
            return Ok(reply);
        }
        let Some(follow_up) = interrupt.follow_up_of(&reply) else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        exchange.follow_up = Some(follow_up);
        let next = self.attempts(exchange, delta, event, interrupt)?;
        Ok(reply.followed_up(follow_up, next))
    }

    /// Retries the same request with ADR 0009's shared policy.
    fn attempts(
        &self,
        exchange: Exchange<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sinks = RefCell::new((delta, event));
        let mut first = true;
        let mut attempted_unstreamed = false;
        let result = retry::send(
            interrupt,
            &mut |streaming| {
                attempted_unstreamed = streaming == Streaming::Off;
                let mut sinks = sinks.borrow_mut();
                let (delta, event) = &mut *sinks;
                if !std::mem::take(&mut first) {
                    delta(Delta::Resent);
                }
                self.exchange(exchange, streaming, *delta, *event, interrupt)
            },
            &mut |retrying| {
                let mut sinks = sinks.borrow_mut();
                (sinks.0)(Delta::Retry(retrying.clone()));
                (sinks.1)(Event::Retry(retrying.clone()));
            },
        );
        match result {
            Err(TurnError::Answered(answer))
                if !attempted_unstreamed
                    && !interrupt.spent()
                    && answer.status == 404
                    && answer.kind.as_deref() == Some(MODEL_NOT_FOUND) =>
            {
                interrupt.goes()?;
                let (delta, event) = sinks.into_inner();
                delta(Delta::Resent);
                self.exchange(exchange, Streaming::Off, delta, event, interrupt)
            }
            result => result,
        }
    }

    fn exchange(
        &self,
        exchange: Exchange<'_>,
        streaming: Streaming,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        // The free lane refuses `stream: false`; even the unstreamed last resort
        // goes out streamed and is reassembled from the stream.
        let streaming = if self.free_session.is_some() {
            Streaming::On
        } else {
            streaming
        };
        let Exchange {
            effort,
            request,
            follow_up,
            credential,
        } = exchange;
        let api_key = credential.secret();
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let mut body = request_body(request, follow_up, streaming, effort);
        if let Some(bounds) = interrupt.bounds() {
            let mut json: Value = serde_json::from_str(&body).map_err(|e| failed(e.to_string()))?;
            json["max_completion_tokens"] = json!(bounds.max_output);
            body = json.to_string();
        }
        let authorization = identity::authorization(api_key);
        let headers = if let Some(session) = self.free_session.as_deref() {
            let [agent, rest @ ..] = super::opencode::identity::free_headers(session);
            let mut headers = vec![
                ("Accept", "application/json"),
                ("Content-Type", "application/json"),
                agent,
                ("Authorization", authorization.as_str()),
            ];
            headers.extend(rest);
            headers
        } else {
            identity::chat_headers(&authorization)
        };
        let target = endpoint.target(identity::CHAT_PATH);
        let sent = Instant::now();
        let outcome = http::post(endpoint, &target, &headers, body.as_bytes(), interrupt)
            .map_err(http::unreached)
            .and_then(|response| {
                let model_limit =
                    super::quota::observe(Self::PROVIDER, credential, &request.model, &response);
                let request_id = ["x-request-id", "request-id"]
                    .into_iter()
                    .find_map(|name| response.header(name).filter(|id| !id.is_empty()))
                    .map(str::to_owned);
                if self.free_session.is_some() && matches!(response.status, 403 | 429) {
                    return Err(super::opencode::free_answer(response, request_id));
                }
                if response.status != 200 {
                    let mut error = answered(
                        response,
                        request_id,
                        endpoint.host_header(),
                        credential,
                        model_limit,
                    );
                    if self.free_session.is_some() {
                        if let TurnError::Answered(answer) = &mut error {
                            answer.account_refused = false;
                        }
                    }
                    return Err(error);
                }
                let mut stream = Stream::new(sent, &request.model, &request.tools, request_id);
                stream.child = interrupt.of_child();
                match streaming {
                    Streaming::On => {
                        read_events(response.body(), |data| stream.apply(data, delta, event))?;
                    }
                    Streaming::Off => {
                        let message = serde_json::from_reader(response.body())
                            .map_err(|error| failed(format!("unreadable reply: {error}")))?;
                        stream.apply_chunk(&message, "message", delta, event)?;
                        stream.complete(delta, event)?;
                    }
                }
                stream.finish(&request.model)
            });
        match outcome {
            _ if interrupt.is_set() => Err(TurnError::Interrupted),
            Err(TurnError::Failed(reason)) => Err(failed(redact(reason, api_key))),
            result => result,
        }
    }
}

#[derive(Clone, Copy)]
struct Exchange<'a> {
    effort: Option<&'a str>,
    request: &'a Request,
    credential: &'a Credential,
    follow_up: Option<&'static str>,
}

pub(super) fn answered(
    response: http::Response,
    request_id: Option<String>,
    gateway: String,
    credential: &Credential,
    limit: Option<crate::domain::turn::Limit>,
) -> TurnError {
    let mut answer = Answer {
        limit: limit.filter(|_| credential.combo),
        status: response.status,
        request_id,
        retry_after: response.header("retry-after").map(str::to_owned),
        should_retry: response.header("x-should-retry").map(str::to_owned),
        gateway: (gateway != "api.openai.com").then_some(gateway),
        ..Answer::default()
    };
    let mut body = String::new();
    let _ = response.body().read_to_string(&mut body);
    let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let error = &parsed["error"];
    // OpenAI identifies an unknown Model by code even when the type is invalid_request_error.
    let code = error["code"].as_str();
    let kind = error["type"].as_str();
    answer.kind = if code == Some(MODEL_NOT_FOUND) {
        Some(MODEL_NOT_FOUND.to_owned())
    } else {
        kind.map(str::to_owned)
    };
    answer.account_refused = super::credentials::refused(answer.status, kind, code);
    answer.message = redact(
        error["message"].as_str().unwrap_or(&body).to_owned(),
        credential.secret(),
    );
    if credential.combo && answer.account_refused {
        answer.should_retry = Some("false".into());
    }
    TurnError::Answered(Box::new(answer))
}

fn redact(message: String, api_key: &str) -> String {
    if !api_key.is_empty() && message.contains(api_key) {
        message.replace(api_key, "[redacted]")
    } else {
        message
    }
}

/// The OpenAI adapter as the shell's Provider. Logging in sends no request (ADR 0021), so its
/// catalog is not read: it lists no Model and names no Default Model, and its Models are named
/// `openai::<id>` (ADR 0001, ADR 0036).
impl Provider for OpenAi {
    fn id(&self) -> &str {
        OpenAi::PROVIDER
    }

    fn name(&self) -> &str {
        "OpenAI"
    }

    fn connect(&self, _credential: &Credential) -> Result<Catalog, String> {
        Ok(Catalog {
            models: Some(Vec::new()),
            default: None,
        })
    }

    fn unread(&self) -> Option<&[String]> {
        Some(&[])
    }

    fn model_limits(&self, model: &str, key: &Credential) -> crate::domain::turn::ModelLimits {
        self.effort.codex_limits(model, key)
    }

    fn effort_sent(&self, model: &str, key: &Credential, asked: Option<&str>) -> Option<String> {
        let level = self.effort.openai_level(model, key, asked).ok()?;
        match key.is_plan() {
            true => {
                let lite = identity::is_responses_lite_model(model);
                Some(responses::codex_effort(model, lite, level.as_deref()).to_owned())
            }
            false => level,
        }
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let effort = self
            .effort
            .openai_level(&request.model, credential, interrupt.effort())
            .map_err(TurnError::Invalid)?;
        let store = super::credentials::Protected::open();
        if credential.is_plan() {
            let key = store
                .subscription_key(Self::PROVIDER, credential, interrupt)
                .inspect_err(|error| discard_interrupted_state(interrupt, error))?;
            let recover = || {
                let fresh = recover_codex(&store, &key, interrupt, |grant| {
                    super::enrollment::recover_codex(grant, interrupt)
                })?;
                credential.note_rotation(Self::PROVIDER, &fresh);
                Ok(fresh)
            };
            return responses::send_codex(
                &key,
                effort.as_deref(),
                request,
                delta,
                event,
                interrupt,
                recover,
            );
        }
        if credential.authorization.is_some() {
            return Err(TurnError::Invalid(
                "This account was signed in with the removed ChatGPT sign-in. Sign in again with the Codex subscription method."
                    .into(),
            ));
        }
        store
            .validate(Self::PROVIDER, credential)
            .map_err(|error| TurnError::Invalid(error.0))?;
        self.send(
            Exchange {
                effort: effort.as_deref(),
                request,
                credential,
                follow_up: None,
            },
            delta,
            event,
            interrupt,
        )
    }
}

fn discard_interrupted_state(interrupt: &Interrupt, error: &TurnError) {
    if matches!(error, TurnError::Interrupted) {
        if let Some(turn) = interrupt.turn() {
            turn.discard_state();
        }
    }
}

/// A 401 can precede the saved expiry. Compare the failed access token under the
/// store's refresh lock so a concurrent rotation wins without a second exchange.
fn recover_codex(
    store: &super::credentials::Protected,
    key: &Credential,
    interrupt: &Interrupt,
    refresh: impl FnOnce(&Value) -> Result<Value, super::enrollment::GrantError>,
) -> Result<Credential, TurnError> {
    if interrupt.is_set() {
        return Err(TurnError::Interrupted);
    }
    let result = store.oauth_key_with(OpenAi::PROVIDER, key, Some(key), interrupt, refresh);
    if interrupt.is_set() {
        return Err(TurnError::Interrupted);
    }
    let mut fresh =
        result.map_err(|error| super::credentials::sign_in_failure(key.combo, error))?;
    super::enrollment::validate(
        OpenAi::PROVIDER,
        fresh.authorization.as_deref().ok_or_else(|| {
            TurnError::Invalid("The Codex account changed. Select it again.".into())
        })?,
    )
    .map_err(TurnError::Invalid)?;
    fresh.combo = key.combo;
    Ok(fresh)
}

fn failed(reason: String) -> TurnError {
    TurnError::Failed(reason)
}

/// Translates context and Conversation History into Chat Completions messages and functions.
fn request_body(
    request: &Request,
    follow_up: Option<&str>,
    streaming: Streaming,
    effort: Option<&str>,
) -> String {
    chat_body(
        request,
        follow_up,
        streaming,
        Some(effort.unwrap_or("none")),
        None,
    )
    .to_string()
}

/// The compatibility field that holds a list of typed entries instead of text.
const REASONING_DETAILS: &str = "reasoning_details";

pub(super) fn go_chat_body(
    request: &Request,
    model: &super::catalog::go::Model,
    effort: Option<&str>,
    follow_up: Option<&str>,
) -> Result<Value, TurnError> {
    let field = model.reasoning_field.as_deref();
    if matches!(field, Some("role" | "content" | "refusal" | "tool_calls")) {
        return Err(TurnError::Invalid(
            "Invalid OpenCode Go reasoning field.".into(),
        ));
    }
    let mut body = chat_body(request, follow_up, Streaming::On, effort, Some(model));
    if let Some(max) = model.limits.max_output_tokens {
        body[model
            .max_tokens_field
            .as_deref()
            .unwrap_or("max_completion_tokens")] = json!(max);
    }
    Ok(body)
}

fn chat_body(
    request: &Request,
    follow_up: Option<&str>,
    streaming: Streaming,
    effort: Option<&str>,
    go: Option<&super::catalog::go::Model>,
) -> Value {
    let reasoning_field = go.and_then(|model| model.reasoning_field.as_deref());
    // The entries are not kept in the history, and text must not take their place.
    let structured = reasoning_field == Some(REASONING_DETAILS);
    let reasoning_field = reasoning_field.filter(|_| !structured);
    let context = &request.context;
    let mut messages: Vec<Value> = context
        .system
        .iter()
        .map(|block| json!({"role": "system", "content": block.text}))
        .collect();
    let mut first_prompt = true;
    let mut user_parts = Vec::new();
    for message in &request.messages {
        if !matches!(message, Message::UserBlocks(_)) {
            push_user_parts(&mut messages, &mut user_parts);
        }
        match message {
            Message::Summary(text) => messages.push(json!({"role":"user","content":text})),
            Message::User(prompt)
            | Message::ExpandedPrompt {
                metadata: prompt, ..
            } => {
                let body = match message {
                    Message::ExpandedPrompt { body, .. } => Some(body.as_str()),
                    _ => None,
                };
                let (first, content) = crate::adapters::output::plain_prompt(
                    prompt,
                    body,
                    &mut first_prompt,
                    &context.reminders,
                );
                messages.push(json!({"role": "user", "content": content}));
                if let Some(environment) = context.environment.as_ref().filter(|_| first) {
                    messages.push(json!({"role": "system", "content": environment}));
                }
            }
            Message::Assistant(text) => {
                let mut message = json!({"role": "assistant", "content": text});
                if let Some(field) = reasoning_field {
                    message[field] = json!("");
                }
                messages.push(message);
            }
            Message::AssistantBlocks(blocks) => {
                let mut text = String::new();
                let mut reasoning = String::new();
                let mut calls = Vec::new();
                for block in blocks {
                    match block {
                        Content::Text(part) => text.push_str(part),
                        Content::Thinking { thinking, .. } if go.is_some() && !structured => {
                            reasoning.push_str(thinking)
                        }
                        Content::ToolUse(call) => calls.push(json!({
                            "id": call.id,
                            "type": "function",
                            "function": {
                                "name": call.name,
                                "arguments": json!(call.input).to_string()
                            }
                        })),
                        _ => {}
                    }
                }
                if !calls.is_empty() || !text.is_empty() || !reasoning.is_empty() {
                    let content = (!text.is_empty()).then_some(text);
                    let mut message = json!({"role": "assistant", "content": content});
                    if !calls.is_empty() {
                        message["tool_calls"] = Value::Array(calls);
                    }
                    if reasoning_field.is_some() || !reasoning.is_empty() {
                        message[reasoning_field.unwrap_or("reasoning_content")] =
                            Value::String(reasoning);
                    }
                    messages.push(message);
                }
            }
            Message::UserBlocks(blocks) => {
                for block in blocks {
                    match block {
                        Content::ToolResult(result) => {
                            messages.push(json!({
                                "role": "tool",
                                "tool_call_id": result.tool_use_id,
                                "content": result.content
                            }));
                            for image in result.pictures() {
                                user_parts.push(json!({
                                    "type": "text",
                                    "text": format!("Image from tool call {}", result.tool_use_id)
                                }));
                                user_parts.push(json!({
                                    "type": "image_url",
                                    "image_url": {
                                        "url": format!("data:{};base64,{}", image.media_type, image.data)
                                    }
                                }));
                            }
                        }
                        Content::Text(text) => {
                            user_parts.push(json!({"type": "text", "text": text}))
                        }
                        _ => {}
                    }
                }
            }
            Message::System(text) => messages.push(json!({"role": "system", "content": text})),
            Message::Attached(files) => messages.push(json!({
                "role": "user",
                "content": files.iter().map(|file| file.result()).collect::<Vec<_>>().join("\n")
            })),
        }
    }
    push_user_parts(&mut messages, &mut user_parts);
    if let Some(text) = follow_up {
        messages.push(json!({"role": "user", "content": reminder(text)}));
    }
    let mut body = json!({
        "model": request.model,
        "messages": messages,
    });
    if let Some(effort) = effort {
        body["reasoning_effort"] = json!(effort);
    }
    body["stream"] = json!(streaming == Streaming::On);
    if streaming == Streaming::On
        && go.is_none_or(|model| model.api_capabilities["stream_usage"] != false)
    {
        body["stream_options"] = json!({"include_usage": true});
    }
    if !request.tools.is_empty() {
        body["tools"] = json!(request.tools.iter().map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": serde_json::from_str::<Value>(tool.schema).unwrap_or(Value::Null)
                }
            })
        }).collect::<Vec<_>>());
    }
    body
}

pub(super) fn go_chat_reply(
    stream: super::opencode::GoStream<'_>,
    reasoning_field: Option<&str>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
) -> Result<Reply, TurnError> {
    let request = stream.request;
    let mut state = Stream::new(stream.sent, &request.model, &request.tools, None);
    state.reasoning_field = reasoning_field;
    state.child = stream.interrupt.of_child();
    stream.read(|data| state.apply(data, delta, event))?;
    state.finish(&request.model)
}

/// Images and reminders follow the entire batch of role: tool messages so each call can be paired.
fn push_user_parts(messages: &mut Vec<Value>, parts: &mut Vec<Value>) {
    if !parts.is_empty() {
        messages.push(json!({"role": "user", "content": std::mem::take(parts)}));
    }
}

/// The stop reason a finish reason means, in the words the comparator's results use, so that a
/// result reads alike from either Provider; a finish reason without one is kept as sent.
fn stop_reason(finish_reason: &str) -> &str {
    match finish_reason {
        "stop" => "end_turn",
        "length" => "max_tokens",
        "content_filter" => "refusal",
        "tool_calls" | "function_call" => "tool_use",
        other => other,
    }
}

/// A reply being assembled from its chunks.
struct Stream<'a> {
    reasoning_field: Option<&'a str>,
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    message_id: String,
    model: String,
    request_id: Option<String>,
    text: String,
    block: Option<TextBlock>,
    content: Vec<Content>,
    calls: BTreeMap<u64, PendingCall>,
    /// Whether a sub-agent asked for the reply: it goes on from a call the output limit cut.
    child: bool,
    cut_call: bool,
    tools: &'a [ToolSpec],
    stop_reason: Option<String>,
    usage: Usage,
    started: bool,
    done: bool,
}

struct TextBlock {
    thinking: bool,
    text: String,
    started: Instant,
}

#[derive(Default)]
struct PendingCall {
    id: String,
    name: String,
    arguments: String,
}

impl<'a> Stream<'a> {
    fn new(sent: Instant, model: &str, tools: &'a [ToolSpec], request_id: Option<String>) -> Self {
        Self {
            reasoning_field: None,
            sent,
            first_event: None,
            first_text: None,
            message_id: String::new(),
            model: model.to_owned(),
            request_id,
            text: String::new(),
            block: None,
            content: Vec::new(),
            calls: BTreeMap::new(),
            child: false,
            cut_call: false,
            tools,
            stop_reason: None,
            usage: Usage::unreported(),
            started: false,
            done: false,
        }
    }

    fn apply(
        &mut self,
        data: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        if data.trim() == "[DONE]" {
            self.complete(delta, event)?;
            return Ok(true);
        }
        let chunk = serde_json::from_str(data)
            .map_err(|error| failed(format!("unreadable reply event: {error}")))?;
        self.apply_chunk(&chunk, "delta", delta, event)?;
        Ok(false)
    }

    /// A streamed chunk and a non-streaming reply differ in where they put the assistant fields.
    fn apply_chunk(
        &mut self,
        chunk: &Value,
        assistant_field: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<(), TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        if chunk["error"].is_object() {
            let message = chunk["error"]["message"]
                .as_str()
                .unwrap_or("unknown error");
            return Err(failed(format!("the Provider reported an error: {message}")));
        }
        if let Some(id) = chunk["id"].as_str() {
            self.message_id = id.to_owned();
        }
        if let Some(model) = chunk["model"].as_str() {
            self.model = model.to_owned();
        }
        if chunk["usage"].is_object() {
            self.started = true;
            self.count(&chunk["usage"]);
        }
        if let Some(tier) = chunk["service_tier"].as_str() {
            self.usage.service_tier = Some(tier.to_owned());
        }
        let choices = chunk["choices"].as_array().into_iter().flatten();
        if let Some(choice) = choices
            .into_iter()
            .find(|choice| choice["index"].as_u64().unwrap_or(0) == 0)
        {
            if self.stop_reason.is_some() {
                return Ok(());
            }
            self.started = true;
            let assistant = &choice[assistant_field];
            if let Some(text) = self
                .reasoning_field
                .into_iter()
                .chain(["reasoning_content", "reasoning"])
                .find_map(|name| assistant[name].as_str().filter(|text| !text.is_empty()))
            {
                self.push_text(text, true, now, delta, event);
            } else if self.reasoning_field == Some(REASONING_DETAILS) {
                let entries = assistant[REASONING_DETAILS].as_array();
                let text: String = entries
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| match entry["type"].as_str()? {
                        "reasoning.text" => entry["text"].as_str(),
                        "reasoning.summary" => entry["summary"].as_str(),
                        _ => None,
                    })
                    .collect();
                if !text.is_empty() {
                    self.push_text(&text, true, now, delta, event);
                }
            }
            for name in ["content", "refusal"] {
                if let Some(text) = assistant[name].as_str().filter(|text| !text.is_empty()) {
                    self.push_text(text, false, now, delta, event);
                }
            }
            if let Some(calls) = assistant["tool_calls"]
                .as_array()
                .filter(|calls| !calls.is_empty())
            {
                self.end_block(now, delta, event);
                for (index, call) in calls.iter().enumerate() {
                    let index = call["index"].as_u64().unwrap_or(index as u64);
                    self.push_call(index, call["id"].as_str(), &call["function"], delta, event);
                }
            } else if assistant["function_call"].is_object() {
                self.end_block(now, delta, event);
                let id = format!("{}-function", self.message_id);
                let id = (!self.calls.contains_key(&0)).then_some(id.as_str());
                self.push_call(0, id, &assistant["function_call"], delta, event);
            }
            if let Some(reason) = choice["finish_reason"].as_str() {
                self.stop_reason = Some(stop_reason(reason).to_owned());
                self.end_block(now, delta, event);
                self.end_calls(delta, event)?;
            }
        }
        Ok(())
    }

    fn push_text(
        &mut self,
        text: &str,
        thinking: bool,
        now: Instant,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) {
        if self
            .block
            .as_ref()
            .is_some_and(|block| block.thinking != thinking)
        {
            self.end_block(now, delta, event);
        }
        let block = self.block.get_or_insert_with(|| {
            event(Event::BlockStart);
            delta(Delta::BlockStart { thinking });
            TextBlock {
                thinking,
                text: String::new(),
                started: now,
            }
        });
        block.text.push_str(text);
        if thinking {
            delta(Delta::Thinking(text.to_owned()));
            event(Event::Thinking {
                text: text.to_owned(),
                estimated_tokens: None,
            });
        } else {
            self.first_text.get_or_insert(now);
            self.text.push_str(text);
            delta(Delta::Text(text.to_owned()));
        }
    }

    fn end_block(
        &mut self,
        now: Instant,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) {
        let Some(block) = self.block.take() else {
            return;
        };
        delta(Delta::BlockEnd);
        let part = if block.thinking {
            self.content.push(Content::Thinking {
                thinking: block.text.clone(),
                origin: None,
                signature: String::new(),
                took: None,
            });
            Block::Thinking {
                thinking: block.text,
                signature: String::new(),
                duration: now.saturating_duration_since(block.started),
            }
        } else {
            self.content.push(Content::Text(block.text.clone()));
            Block::Text(block.text)
        };
        self.report(part, event);
    }

    /// Arguments can be interleaved across tool calls, so accumulate them by protocol index.
    fn push_call(
        &mut self,
        index: u64,
        id: Option<&str>,
        function: &Value,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) {
        let call = self.calls.entry(index).or_default();
        if let Some(id) = id {
            call.id.push_str(id);
        }
        if let Some(name) = function["name"].as_str().filter(|name| !name.is_empty()) {
            if call.name.is_empty() {
                event(Event::BlockStart);
                delta(Delta::ToolStart(name.to_owned()));
            }
            call.name.push_str(name);
        }
        if let Some(arguments) = function["arguments"]
            .as_str()
            .filter(|args| !args.is_empty())
        {
            call.arguments.push_str(arguments);
            delta(Delta::ToolInput(arguments.to_owned()));
        }
    }

    /// Takes up the calls of a complete reply. One that the Provider's filter cut in its input is
    /// left out, as a call without its end is on the other Providers. So is one of a sub-agent that
    /// the output limit cut, which is followed up (ADR 0039).
    fn end_calls(
        &mut self,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<(), TurnError> {
        let filtered = self.filtered();
        let limited = self.child && self.stop_reason.as_deref() == Some(stop_reason("length"));
        let mut ids = HashSet::new();
        let mut completed = Vec::new();
        for call in std::mem::take(&mut self.calls).into_values() {
            if call.id.is_empty() || call.name.is_empty() || !ids.insert(call.id.clone()) {
                return Err(failed(
                    "the Provider returned a tool call without a unique ID and name".to_owned(),
                ));
            }
            let input = match serde_json::from_str(&call.arguments) {
                Ok(input) => input,
                Err(_) if filtered => continue,
                Err(_) if limited => {
                    self.cut_call = true;
                    continue;
                }
                Err(_) if call.arguments.trim().is_empty() => Default::default(),
                Err(error) => return Err(failed(format!("unreadable tool arguments: {error}"))),
            };
            completed.push(kept(
                &ToolUse {
                    id: call.id,
                    name: call.name,
                    input,
                },
                self.tools,
            ));
        }
        for call in completed {
            delta(Delta::ToolUse(call.clone()));
            self.content.push(Content::ToolUse(call.clone()));
            self.report(Block::ToolUse(call), event);
        }
        Ok(())
    }

    /// Whether the Provider's content filter stopped the reply.
    fn filtered(&self) -> bool {
        self.stop_reason.as_deref() == Some(stop_reason("content_filter"))
    }

    fn report(&self, block: Block, event: &mut dyn FnMut(Event)) {
        event(Event::Block(Box::new(Part {
            message_id: self.message_id.clone(),
            model: self.model.clone(),
            request_id: self.request_id.clone(),
            usage: self.usage.clone(),
            started_usage: None,
            block,
        })));
    }

    fn complete(
        &mut self,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<(), TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        self.end_block(now, delta, event);
        self.end_calls(delta, event)?;
        self.done = true;
        Ok(())
    }

    fn count(&mut self, usage: &Value) {
        let reported = &mut self.usage;
        let old_prompt = reported
            .input_tokens
            .saturating_add(reported.cache_read_input_tokens);
        let prompt = usage["prompt_tokens"].as_u64();
        reported.missing_input &= prompt.is_none();
        let total_prompt = prompt.unwrap_or(old_prompt);
        if let Some(cached) = usage["prompt_tokens_details"]["cached_tokens"].as_u64() {
            reported.cache_read_input_tokens = cached;
        }
        reported.input_tokens = total_prompt.saturating_sub(reported.cache_read_input_tokens);
        if let Some(output) = usage["completion_tokens"].as_u64() {
            reported.missing_output = false;
            reported.output_tokens = output;
        }
        if let Some(thinking) = usage["completion_tokens_details"]["reasoning_tokens"].as_u64() {
            reported.thinking_tokens = thinking;
        }
    }

    fn finish(self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.done || self.stop_reason.is_some();
        let refused = self.filtered();
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(if self.started {
                TurnError::Dropped {
                    usage: Box::new(self.usage),
                    gateway: BASE_URL,
                }
            } else {
                TurnError::Cut
            });
        };
        Ok(Reply {
            model: model.to_owned(),
            content: self.content,
            text: self.text,
            refused,
            stop_reason: self.stop_reason,
            usage: self.usage,
            timeline: Timeline {
                sent: self.sent,
                first_event,
                first_text: self.first_text,
                finished: Instant::now(),
            },
            cut_call: self.cut_call,
            requests: 1,
            after: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk of the stream for the one choice with `delta` and `finish`, as JSON.
    fn chunk(delta: &str, finish: &str) -> String {
        format!(
            r#"data: {{"id":"chatcmpl-1","object":"chat.completion.chunk","created":0,"model":"m","choices":[{{"index":0,"delta":{{{delta}}},"finish_reason":{finish}}}]}}"#
        )
    }

    const USAGE: &str = r#"data: {"id":"chatcmpl-1","object":"chat.completion.chunk","created":0,"model":"m","choices":[],"usage":{"prompt_tokens":21,"prompt_tokens_details":{"cached_tokens":5},"completion_tokens":7,"completion_tokens_details":{"reasoning_tokens":2},"total_tokens":28}}"#;

    /// The stream of "Hello world." in two content chunks, with its finish reason, usage and end.
    fn hello() -> Vec<String> {
        vec![
            chunk(r#""role":"assistant","content":"""#, "null"),
            chunk(r#""content":"Hello ""#, "null"),
            chunk(r#""content":"world.""#, "null"),
            chunk("", r#""stop""#),
            USAGE.to_owned(),
            "data: [DONE]".to_owned(),
        ]
    }

    /// fixtures/protocols/mcp-image-result-blocks-print.json, case c: a tool server's result of
    /// two pictures reaches the Provider with both, each in the user message that follows the
    /// tool message, in the server's order.
    #[test]
    fn a_result_of_two_pictures_sends_both_in_order() {
        use crate::domain::action::{Image, ResultBlock, ToolResult};
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Image(image("AAA")),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Image(image("BBB")),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(image("AAA")),
            ..ToolResult::ran(
                "call_1",
                "[Image: source: one.png]
BETWEEN",
                None,
            )
        };
        let call = ToolUse {
            id: "call_1".into(),
            name: "Read".into(),
            input: Default::default(),
        };
        let request = Request {
            model: "m".into(),
            messages: vec![
                Message::User("Go.".into()),
                Message::AssistantBlocks(vec![Content::ToolUse(call)]),
                Message::UserBlocks(vec![Content::ToolResult(result)]),
            ],
            tools: Vec::new(),
            context: std::sync::Arc::new(crate::domain::context::Context {
                compacting: false,
                compaction_attempts: 0,
                system: Vec::new(),
                reminders: Vec::new(),
                environment: None,
            }),
        };
        let body = chat_body(&request, None, Streaming::Off, None, None);
        let urls: Vec<_> = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["content"].as_array())
            .flatten()
            .filter_map(|part| part["image_url"]["url"].as_str())
            .collect();
        assert_eq!(
            urls,
            ["data:image/png;base64,AAA", "data:image/png;base64,BBB"]
        );
    }

    fn wire(events: &[String]) -> String {
        events.iter().map(|event| format!("{event}\n\n")).collect()
    }

    fn read(wire: String, delta: &mut dyn FnMut(Delta)) -> Result<Reply, TurnError> {
        let mut stream = Stream::new(Instant::now(), "m", &[], None);
        read_events(Box::new(std::io::Cursor::new(wire)), |data| {
            stream.apply(data, delta, &mut |_| {})
        })?;
        stream.finish("m")
    }

    #[test]
    fn the_request_sends_the_model_unchanged_with_the_history_and_thinking_off() {
        use crate::adapters::output::{credentials::Memory, recording::Recording};
        use crate::application::chat::Chat;
        let model = "org/gpt-mock::v1";
        let mock = Recording::new("openai", "OpenAI", &[model], Some(model)).shared();
        let mut chat = Chat::new(vec![mock.clone()], Box::new(Memory::default()));
        chat.use_environment("openai", "OPENAI_API_KEY", Credential::api_key("test"));
        chat.login("openai").unwrap();
        chat.restore(vec![
            Message::User("First.".into()),
            Message::Assistant("Reply \"one\".".into()),
        ]);
        chat.submit("Second.\n")
            .unwrap()
            .run(&mut |_| {}, &Interrupt::default())
            .unwrap();
        assert_eq!(
            request_body(&mock.requests()[0], None, Streaming::On, None),
            r#"{"model":"org/gpt-mock::v1","messages":[{"role":"user","content":"First."},{"role":"assistant","content":"Reply \"one\"."},{"role":"user","content":"Second.\n"}],"reasoning_effort":"none","stream":true,"stream_options":{"include_usage":true}}"#
        );
    }

    #[test]
    fn a_streamed_reply_joins_its_content_and_takes_the_usage_chunk() {
        let reply = read(wire(&hello()), &mut |_| {}).unwrap();
        assert_eq!(reply.model, "m");
        assert_eq!(reply.text, "Hello world.");
        assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            reply.usage,
            Usage {
                input_tokens: 16,
                cache_read_input_tokens: 5,
                output_tokens: 7,
                thinking_tokens: 2,
                ..Usage::default()
            }
        );
        assert!(reply.timeline.first_text.is_some());
        assert_eq!(reply.requests, 1);
    }

    /// Nonempty content starts the block and the finish reason ends it before the usage chunk.
    #[test]
    fn parts_are_reported_as_they_arrive_and_the_block_ends_at_the_finish_reason() {
        let mut stream = Stream::new(Instant::now(), "m", &[], None);
        let mut seen = Vec::new();
        let mut steps = Vec::new();
        for event in hello() {
            let data = event.strip_prefix("data: ").unwrap();
            let done = stream
                .apply(data, &mut |delta| seen.push(delta), &mut |_| {})
                .unwrap();
            steps.push((seen.len(), done));
        }
        assert_eq!(
            seen,
            [
                Delta::BlockStart { thinking: false },
                Delta::Text("Hello ".into()),
                Delta::Text("world.".into()),
                Delta::BlockEnd,
            ]
        );
        assert_eq!(
            steps,
            [
                (0, false),
                (2, false),
                (3, false),
                (4, false),
                (4, false),
                (4, true)
            ]
        );
        // Content and its finish reason in one chunk, as some servers send them, and an end
        // with the block still open.
        let mut seen = Vec::new();
        let events = [
            chunk(r#""role":"assistant","content":"Hi""#, r#""length""#),
            "data: [DONE]".to_owned(),
        ];
        let reply = read(wire(&events), &mut |delta| seen.push(delta)).unwrap();
        assert_eq!(reply.stop_reason.as_deref(), Some("max_tokens"));
        assert_eq!(seen.last(), Some(&Delta::BlockEnd));
        let mut seen = Vec::new();
        let events = [
            chunk(r#""content":"Hi""#, "null"),
            "data: [DONE]".to_owned(),
        ];
        assert_eq!(
            read(wire(&events), &mut |d| seen.push(d)).unwrap().text,
            "Hi"
        );
        assert_eq!(seen.last(), Some(&Delta::BlockEnd));
    }

    #[test]
    fn finish_reasons_are_stop_reasons() {
        for (finish, stop) in [
            ("stop", "end_turn"),
            ("length", "max_tokens"),
            ("content_filter", "refusal"),
            ("tool_calls", "tool_use"),
            ("function_call", "tool_use"),
            ("other", "other"),
        ] {
            assert_eq!(stop_reason(finish), stop);
        }
    }

    /// The Provider's content filter is its safety check: the Turn goes on from the reply it cut.
    #[test]
    fn a_filtered_reply_is_refused() {
        for (finish, refused) in [("content_filter", true), ("stop", false)] {
            let events = [
                chunk(r#""content":"Half""#, "null"),
                chunk("", &format!("\"{finish}\"")),
            ];
            let reply = read(wire(&events), &mut |_| {}).unwrap();
            assert_eq!((reply.refused, reply.text.as_str()), (refused, "Half"));
        }
    }

    /// A call the filter cut has half of its input, or none, and is left out, as on the other
    /// Providers. A call before it and the text stay. For any other finish reason half an input is
    /// an error, and none is that of a call without arguments.
    #[test]
    fn a_call_that_the_filter_cut_is_left_out() {
        let call = |index: u8, id: &str, arguments: &str| {
            let function = json!({"name": "Read", "arguments": arguments});
            let call =
                json!([{"index": index, "id": id, "type": "function", "function": function}]);
            chunk(&format!(r#""tool_calls":{call}"#), "null")
        };
        let cut = |arguments: &str, finish: &str| {
            let events = [
                chunk(r#""content":"Half""#, "null"),
                call(0, "whole", r#"{"file_path":"a.txt"}"#),
                call(1, "cut", arguments),
                chunk("", &format!("\"{finish}\"")),
            ];
            read(wire(&events), &mut |_| {})
        };
        let half = r#"{"file_pa"#;
        for arguments in [half, ""] {
            let reply = cut(arguments, "content_filter").unwrap();
            assert!(reply.refused);
            let [Content::Text(text), Content::ToolUse(kept)] = reply.content.as_slice() else {
                panic!("{:?}", reply.content);
            };
            assert_eq!((text.as_str(), kept.id.as_str()), ("Half", "whole"));
        }
        let error = format!("{:?}", cut(half, "tool_calls").unwrap_err());
        assert!(error.contains("unreadable tool arguments"), "{error}");
        assert_eq!(cut("", "tool_calls").unwrap().content.len(), 3);
    }

    /// A sub-agent's call that the output limit cut is left out and marked, for its follow-up; the
    /// main conversation's stays an error.
    #[test]
    fn a_sub_agents_call_that_the_output_limit_cut_is_marked() {
        let function = json!({"name": "Read", "arguments": r#"{"file_pa"#});
        let call = json!([{"index": 0, "id": "cut", "type": "function", "function": function}]);
        let events = [
            chunk(r#""content":"Half""#, "null"),
            chunk(&format!(r#""tool_calls":{call}"#), "null"),
            chunk("", r#""length""#),
        ];
        let read = |child: bool| {
            let mut stream = Stream::new(Instant::now(), "m", &[], None);
            stream.child = child;
            read_events(Box::new(std::io::Cursor::new(wire(&events))), |data| {
                stream.apply(data, &mut |_| {}, &mut |_| {})
            })?;
            stream.finish("m")
        };
        let reply = read(true).unwrap();
        assert!(reply.cut_call);
        assert_eq!(reply.content, [Content::Text("Half".into())]);
        assert!(reply.follow_up(true).is_some());
        let error = format!("{:?}", read(false).unwrap_err());
        assert!(error.contains("unreadable tool arguments"), "{error}");
    }

    /// A stream that ends before its finish reason drops the Turn with the usage so far and the
    /// variable the base URL comes from; one that ends after it holds the complete reply, with or
    /// without its usage chunk and `[DONE]`.
    #[test]
    fn a_stream_cut_before_its_finish_reason_is_dropped_and_one_after_it_is_complete() {
        let events = hello();
        let dropped = |usage: Usage| TurnError::Dropped {
            usage: Box::new(usage),
            gateway: "OPENAI_BASE_URL",
        };
        assert_eq!(
            read(String::new(), &mut |_| {}).unwrap_err(),
            TurnError::Cut
        );
        for end in 1..=3 {
            let result = read(wire(&events[..end]), &mut |_| {});
            assert_eq!(result.unwrap_err(), dropped(Usage::unreported()), "{end}");
        }
        let early_usage = [events[0].clone(), USAGE.to_owned()];
        let usage = read(wire(&early_usage), &mut |_| {}).unwrap_err();
        assert!(matches!(&usage, TurnError::Dropped { usage, .. } if usage.input_tokens == 16));
        for end in 4..=6 {
            let reply = read(wire(&events[..end]), &mut |_| {}).unwrap();
            assert_eq!(reply.text, "Hello world.", "{end}");
            assert_eq!(reply.usage.missing_input, end == 4);
            assert_eq!(reply.usage.missing_output, end == 4);
            assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"), "{end}");
        }
    }

    #[test]
    fn an_error_chunk_fails_the_turn_with_its_message() {
        let events = [
            chunk(r#""content":"Hi""#, "null"),
            r#"data: {"error":{"message":"boom","type":"server_error"}}"#.to_owned(),
        ];
        assert_eq!(
            read(wire(&events), &mut |_| {}).unwrap_err(),
            TurnError::Failed("the Provider reported an error: boom".into())
        );
    }

    /// The shell's Provider exists without a key or a reachable base URL; print mode needs both.
    /// It lists no Model before or after a login, which sends nothing.
    #[test]
    fn the_shell_has_the_provider_without_a_key_and_invalid_urls_fail_before_sending() {
        let vars = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(other, _)| *other == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        let http = vars(&[
            ("OPENAI_API_KEY", "k"),
            ("OPENAI_BASE_URL", "http://127.0.0.1:9/v1"),
        ]);
        let openai = OpenAi::new(http);
        assert!(openai.reachable() && openai.credential().is_some());
        assert_eq!(
            openai
                .endpoint
                .as_ref()
                .unwrap()
                .target("/chat/completions"),
            "/v1/chat/completions"
        );
        let unconfigured: [&'static [(&str, &str)]; 3] = [
            &[("OPENAI_BASE_URL", "http://127.0.0.1:9/v1")],
            &[
                ("OPENAI_API_KEY", ""),
                ("OPENAI_BASE_URL", "http://127.0.0.1:9/v1"),
            ],
            &[
                ("OPENAI_API_KEY", "k"),
                ("OPENAI_BASE_URL", "file:///invalid-base"),
            ],
        ];
        for pairs in unconfigured {
            let openai = OpenAi::new(vars(pairs));
            assert!(
                openai.credential().is_none() || !openai.reachable(),
                "{pairs:?}"
            );
        }
        let keyless = OpenAi::new(vars(&[("OPENAI_BASE_URL", "http://127.0.0.1:9/v1")]));
        assert!(keyless.credential().is_none());
        let listing = Catalog {
            models: Some(Vec::new()),
            default: None,
        };
        assert_eq!(keyless.unread(), Some(&[][..]));
        assert_eq!(keyless.connect(&Credential::api_key("k")), Ok(listing));
        assert_eq!((keyless.id(), keyless.name()), ("openai", "OpenAI"));
        // A request to a base URL this build cannot reach fails before anything is sent.
        {
            let openai = OpenAi::new(vars(unconfigured[2]));
            assert_eq!(openai.credential(), Some(Credential::api_key("k")));
            let request = Request {
                model: "m".into(),
                messages: vec![Message::User("hi".into())],
                tools: vec![],
                context: Default::default(),
            };
            assert_eq!(
                openai
                    .stream(
                        &request,
                        &Credential::api_key("k"),
                        &mut |_| {},
                        &mut |_| {},
                        &Interrupt::default()
                    )
                    .err(),
                Some(TurnError::Failed(format!(
                    "cannot reach the Provider: {BASE_URL} is not a valid HTTP or HTTPS base URL"
                )))
            );
        }
    }
}

#[cfg(test)]
mod provider_tests;
