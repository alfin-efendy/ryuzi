//! The Anthropic Messages API: one streamed request per prompt, carrying the history before it,
//! configured from the Provider's own environment variables (ADR 0008). Ryuzi identifies itself
//! with its own User-Agent and sends no other client's headers (ADR 0017); the user's own
//! `ANTHROPIC_CUSTOM_HEADERS` are sent after them.

use std::io::{self, BufRead, Read};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::http::{self, Endpoint};
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::tools::{conform, ToolSpec};
use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::context::Context;
use crate::domain::session::Message;
use crate::domain::turn::{reminder, Reply, Timeline, TurnError, Usage};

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

/// The base URL of the Anthropic API, which requests go to when `ANTHROPIC_BASE_URL` is unset.
const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";

/// What a streamed reply reports as its events arrive, for print mode's stream-json records.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A content block of any type started.
    BlockStart,
    /// A thinking delta: its text, and the token estimate the event itself carries, if it is a
    /// JSON number.
    Thinking {
        text: String,
        estimated_tokens: Option<f64>,
    },
    /// A signature delta of a thinking block.
    Signature(String),
    /// A text or thinking block completed.
    Block(Box<Part>),
    /// A reply with no visible output is followed up with this text (ADR 0039).
    FollowUp(&'static str),
}

/// A complete text or thinking block, with the message it belongs to: the message's ID and Model
/// as `message_start` named them, the request ID the response's `request-id` header gave, if
/// any, the usage reported so far, and `message_start`'s usage object as the Provider sent it,
/// which the comparator copies into its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub message_id: String,
    pub model: String,
    pub request_id: Option<String>,
    pub usage: Usage,
    pub started_usage: Option<String>,
    pub block: Block,
}

/// A complete content block of a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Text(String),
    /// The Model's thinking, its signature, and how long the block took to stream.
    Thinking {
        thinking: String,
        signature: String,
        duration: Duration,
    },
    /// A tool use, its input as streamed.
    ToolUse(ToolUse),
}

/// The Messages endpoint of one Anthropic-compatible server, or why this build cannot reach its
/// base URL, with the environment's key, if any, and the user's custom headers, or the message
/// that refuses them.
pub struct Anthropic {
    endpoint: Result<Endpoint, String>,
    api_key: Option<String>,
    custom_headers: Result<Vec<(String, String)>, String>,
}

impl Anthropic {
    /// The Provider's ID (ADR 0020), as `<provider-id>::<model-id>` names it (ADR 0001).
    pub const PROVIDER: &str = "anthropic";

    /// The adapter as `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL` and `ANTHROPIC_CUSTOM_HEADERS`
    /// configure it, looked up by `var`; an empty value counts as unset. The shell's Provider
    /// even without a key, which gives no access, or with a base URL this build cannot reach yet,
    /// one that is not a plain `http://` URL: a request to it then fails before anything is sent.
    pub fn new(var: impl Fn(&str) -> Option<String>) -> Anthropic {
        let var = |name| var(name).filter(|value: &String| !value.is_empty());
        let base_url = var("ANTHROPIC_BASE_URL").unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        Anthropic {
            endpoint: Endpoint::parse(&base_url).ok_or_else(|| {
                format!("{base_url} is not a plain http:// URL, which this build cannot reach yet")
            }),
            api_key: var("ANTHROPIC_API_KEY"),
            custom_headers: custom_headers(&var("ANTHROPIC_CUSTOM_HEADERS").unwrap_or_default()),
        }
    }

    /// The adapter print mode sends with: `None` when the key is missing or empty, or when the base
    /// URL is unset or is not a plain `http://` URL.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Option<Anthropic> {
        Some(Anthropic::new(var))
            .filter(|anthropic| anthropic.endpoint.is_ok() && anthropic.api_key.is_some())
    }

    /// The environment's key, which is kept for this process only (ADR 0010).
    pub fn credential(&self) -> Option<Credential> {
        self.api_key.clone().map(Credential::api_key)
    }

    /// Sends `messages`, the history and the prompt, to `model` with the environment's key,
    /// offering `tools`, with `context` around them, reports the stream's events to `event` as
    /// they arrive, and reads the streamed reply to its end.
    pub fn converse(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[ToolSpec],
        context: &Context,
        event: &mut dyn FnMut(Event),
    ) -> Result<Reply, TurnError> {
        let api_key = self.api_key.as_deref().unwrap_or_default();
        let request = Outbound {
            model,
            messages,
            tools,
            context,
        };
        self.send(&request, api_key, &mut |_| {}, event)
    }

    /// Sends `request` with `api_key`, reports each part of the reply to `delta` and the
    /// stream's events to `event` as they arrive, and reads the reply to its end. A reply with no
    /// visible output is followed up once, with the same messages and the follow-up's text, and
    /// the Turn's reply is the follow-up's (ADR 0039).
    fn send(
        &self,
        request: &Outbound<'_>,
        api_key: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<Reply, TurnError> {
        let reply = self.exchange(request, None, api_key, delta, event)?;
        let Some(follow_up) = reply.follow_up() else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        let next = self.exchange(request, Some(follow_up), api_key, delta, event)?;
        Ok(reply.followed_by(next))
    }

    /// One request of a Turn: `messages`, with `follow_up`'s text after the prompt when there is
    /// one. A custom header value that cannot be sent, or a base URL this build cannot reach,
    /// refuses the turn before any request. Once the response has started, a connection that ends
    /// before the message is complete, by a reset or an orderly close, drops the Turn, which is
    /// not re-sent (ADR 0009).
    fn exchange(
        &self,
        request: &Outbound<'_>,
        follow_up: Option<&str>,
        api_key: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<Reply, TurnError> {
        let model = request.model;
        let custom_headers = self
            .custom_headers
            .as_ref()
            .map_err(|message| TurnError::Invalid(message.clone()))?;
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let body = request_body(request, follow_up);
        let mut headers = vec![
            ("Accept", "application/json"),
            ("Content-Type", "application/json"),
            ("User-Agent", USER_AGENT),
            ("anthropic-version", API_VERSION),
            ("x-api-key", api_key),
        ];
        headers.extend(
            custom_headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        let target = endpoint.target("/v1/messages");
        let sent = Instant::now();
        let response = http::post(endpoint, &target, &headers, body.as_bytes())
            .map_err(|error| failed(format!("cannot reach the Provider: {error}")))?;
        let status = response.status;
        let request_id = request_id(|name| response.header(name));
        let mut body = response.body();
        if status != 200 {
            let mut text = String::new();
            let _ = body.read_to_string(&mut text);
            return Err(TurnError::Answered {
                status,
                message: error_message(&text).unwrap_or(text),
            });
        }
        let mut stream = Stream::new(sent, model, request_id);
        stream.tools = request.tools.to_vec();
        read_events(body, |data| stream.apply(data, delta, event))?;
        stream.finish(model)
    }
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

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
    ) -> Result<Reply, TurnError> {
        let outbound = Outbound {
            model: &request.model,
            messages: &request.messages,
            tools: &request.tools,
            context: &request.context,
        };
        self.send(&outbound, credential.secret(), delta, &mut |_| {})
    }
}

/// One request's content: the Model ID, unchanged, the messages, the tools offered and the
/// context around the messages.
struct Outbound<'a> {
    model: &'a str,
    messages: &'a [Message],
    tools: &'a [ToolSpec],
    context: &'a Context,
}

fn failed(reason: String) -> TurnError {
    TurnError::Failed(reason)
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
/// call are, or content blocks.
enum Wire {
    Text(String),
    Blocks(Vec<Value>),
}

/// The request: the Model ID unchanged, the messages, the system field, the tools offered with
/// their input schemas when there are any, thinking off and a streamed reply. A text message is
/// its one text block, and block messages of the same role in a row join into one, as a user's
/// prompt after an interrupted tool call joins the rejection
/// (fixtures/terminal/esc-during-tool-call-120x40.json). A follow-up's prompt gains a LF and its
/// text follows as a system reminder in the same message
/// (fixtures/print/no-content-block-follow-up.json).
///
/// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044): its
/// reminders open the first prompt's message, before the prompt and after any mention's Read
/// result; its environment message follows that message; and its system blocks form the system
/// field after the messages. The last block of the last message carries the cache breakpoint; a
/// string message is sent as a string unless it is last, when it becomes one text block carrying
/// it (prompt-sources-print.json).
fn request_body(request: &Outbound<'_>, follow_up: Option<&str>) -> String {
    let messages = request.messages;
    let context = request.context;
    let last = messages.len().saturating_sub(1);
    let first_prompt = messages
        .iter()
        .position(|message| matches!(message, Message::User(_)));
    let text = |text: &str| json!({"type": "text", "text": text});
    let mut wire: Vec<(&str, Wire)> = Vec::new();
    let mut environment_after = None;
    for (at, message) in messages.iter().enumerate() {
        let parts: Vec<(&str, Wire)> = match message {
            Message::User(prompt) => {
                let mut blocks: Vec<Value> = match Some(at) == first_prompt {
                    true => context
                        .reminders
                        .iter()
                        .map(|text| json!({"type": "text", "text": text}))
                        .collect(),
                    false => Vec::new(),
                };
                match follow_up.filter(|_| at == last) {
                    Some(follow_up) => {
                        blocks.push(text(&format!("{prompt}\n")));
                        blocks.push(text(&reminder(follow_up)));
                    }
                    None => blocks.push(text(prompt)),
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
            match (wire.last_mut(), content) {
                (Some((previous, Wire::Blocks(joined))), Wire::Blocks(blocks))
                    if *previous == role =>
                {
                    joined.extend(blocks)
                }
                (_, content) => wire.push((role, content)),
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
    let messages: Vec<Value> = wire
        .into_iter()
        .enumerate()
        .map(|(at, (role, content))| {
            let content = match (content, at + 1 == count) {
                (Wire::Text(text), false) => Value::from(text),
                (Wire::Text(text), true) => {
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
        .collect();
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
            let tools: Vec<Value> = tools
                .iter()
                .map(|tool| {
                    let schema: Value = serde_json::from_str(tool.schema).unwrap_or(Value::Null);
                    json!({"name": tool.name, "description": tool.description, "input_schema": schema})
                })
                .collect();
            format!(r#","tools":{}"#, Value::from(tools))
        }
    };
    format!(
        r#"{{"model":{},"messages":{}{system}{tools},"max_tokens":{MAX_OUTPUT_TOKENS},"thinking":{{"type":"disabled"}},"stream":true}}"#,
        Value::from(request.model),
        Value::from(messages)
    )
}
/// A content block as the Messages API takes it. A tool_result's members follow the
/// comparator's order: type, content, is_error, tool_use_id for a call that did not run;
/// tool_use_id, type, content, then is_error when the tool's result says it, for one that ran
/// (fixtures/authorization/bash-default-deny-print.json, bash-allowed-tools-print.json and
/// write-default-and-accept-edits-print.json).
fn block(content: &Content) -> Value {
    match content {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
        } => json!({"type": "thinking", "thinking": thinking, "signature": signature}),
        Content::ToolUse(call) => {
            json!({"type": "tool_use", "id": call.id, "name": call.name, "input": echoed(call)})
        }
        Content::ToolResult(result) => tool_result(result),
    }
}

/// A tool use's input as the comparator sends it back in the history: as conformed, except that
/// an Edit's `replace_all` comes first (P20 differential: `{replace_all, file_path, old_string,
/// new_string}` where the denial lists `{file_path, old_string, new_string, replace_all}`).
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

fn tool_result(result: &ToolResult) -> Value {
    let ToolResult {
        tool_use_id,
        content,
        outcome,
    } = result;
    match outcome {
        Outcome::NotRun => json!({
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

/// The `error.message` of an API error body.
fn error_message(body: &str) -> Option<String> {
    let body: Value = serde_json::from_str(body).ok()?;
    body["error"]["message"].as_str().map(str::to_owned)
}

/// Calls `apply` with the data of each server-sent event, in order, until the body ends or
/// `apply` reports that the reply is complete or failed. Lines are read as UTF-8, any invalid
/// sequence replaced. A connection cut by a reset or in the middle of a chunk ends the body like
/// an orderly close: the stream then says whether its message was complete. Any other read error
/// fails the Turn with its reason.
fn read_events(
    mut body: Box<dyn BufRead>,
    mut apply: impl FnMut(&str) -> Result<bool, TurnError>,
) -> Result<(), TurnError> {
    let mut data = String::new();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let read = match body.read_until(b'\n', &mut bytes) {
            Ok(read) => read,
            Err(error) if is_cut(&error) => 0,
            Err(error) => return Err(failed(format!("the reply stream broke off: {error}"))),
        };
        let line = String::from_utf8_lossy(&bytes);
        let text = line.trim_end_matches(['\r', '\n']);
        if read == 0 || text.is_empty() {
            if !data.is_empty() && apply(&data)? {
                return Ok(());
            }
            data.clear();
            if read == 0 {
                return Ok(());
            }
        } else if let Some(value) = text.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(value.strip_prefix(' ').unwrap_or(value));
        }
        // `event:` names repeat the data's `type`; comments and other fields are ignored.
    }
}

/// Whether a read error means the connection was cut: reset or aborted by the peer, or closed in
/// the middle of a chunk.
fn is_cut(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    matches!(
        error.kind(),
        ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof
    )
}

/// A reply being assembled from its stream events.
struct Stream {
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
    /// The text, thinking or tool use block being streamed.
    block: Option<Streaming>,
    /// The completed blocks, in order.
    content: Vec<Content>,
    /// The tools the request offered, whose schemas a tool use's input is conformed to.
    tools: Vec<ToolSpec>,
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
struct Streaming {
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
    fn new(sent: Instant, model: &str, request_id: Option<String>) -> Stream {
        Stream {
            sent,
            first_event: None,
            first_text: None,
            text: String::new(),
            message_id: String::new(),
            model: model.to_owned(),
            request_id,
            started_usage: None,
            block: None,
            content: Vec::new(),
            tools: Vec::new(),
            in_block: false,
            stop_reason: None,
            stop_reason_last: false,
            usage: Usage::default(),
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
            }
            Some("content_block_start") => {
                self.in_block = true;
                report(Event::BlockStart);
                let block = &event["content_block"];
                let kind = match block["type"].as_str() {
                    Some("text") => Kind::Text,
                    Some("thinking") => Kind::Thinking,
                    Some("tool_use") => Kind::Tool {
                        id: block["id"].as_str().unwrap_or_default().to_owned(),
                        name: block["name"].as_str().unwrap_or_default().to_owned(),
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
                self.block = Some(Streaming {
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
                            let call = conform(&ToolUse { id, name, input }, &self.tools);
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
    /// open and no content event after it. A stream that ended before then dropped the Turn,
    /// with the usage reported until then.
    fn finish(self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.complete || (self.stop_reason_last && !self.in_block);
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(TurnError::Dropped(Box::new(self.usage)));
        };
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
    use super::*;

    /// No context, as a request without a workspace has.
    static NONE: Context = Context {
        system: Vec::new(),
        reminders: Vec::new(),
        environment: None,
    };

    fn outbound<'a>(model: &'a str, messages: &'a [Message]) -> Outbound<'a> {
        Outbound {
            model,
            messages,
            tools: &[],
            context: &NONE,
        }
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
            model: "m",
            messages: &messages,
            tools,
            context: &NONE,
        };
        let body = request_body(&request, None);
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
        let ran = |is_error| ToolResult {
            tool_use_id: "t2".into(),
            content: "ok".into(),
            outcome: Outcome::Ran(is_error),
        };
        assert_eq!(
            tool_result_json(&ran(Some(false))),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok","is_error":false}"#
        );
        assert_eq!(
            tool_result_json(&ran(None)),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok"}"#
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
        let body: Value =
            serde_json::from_str(&request_body(&outbound("claude-opus-5-5", &messages), None))
                .unwrap();
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][0]["text"], "Say \"hi\".\n");
        assert_eq!(body["max_tokens"], MAX_OUTPUT_TOKENS);
        assert_eq!(body["thinking"]["type"], "disabled");
        assert_eq!(body["stream"], true);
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
                ..Usage::default()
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
        let body: Value =
            serde_json::from_str(&request_body(&outbound("m", &messages), Some("Nudge."))).unwrap();
        let text = |text: &str| serde_json::json!({"type": "text", "text": text});
        assert_eq!(
            body["messages"][0]["content"],
            serde_json::json!([text("One.")])
        );
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([text("Two.")])
        );
        assert_eq!(
            body["messages"][2]["content"],
            serde_json::json!([
                text("Say hello.\n\n"),
                serde_json::json!({
                    "type": "text",
                    "text": "<system-reminder>\nNudge.\n</system-reminder>",
                    "cache_control": {"type": "ephemeral"}
                })
            ])
        );
    }

    /// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044):
    /// the system field after the messages, the reminders before the first prompt and after a
    /// mention's Read result, the environment message after the first prompt's message as a
    /// string, and the cache breakpoint on the last block of the last message.
    #[test]
    fn the_context_goes_where_the_comparator_puts_it() {
        use crate::domain::context::{Attachment, SystemBlock};
        let context = Context {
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
            numbered: "1\ta".into(),
        };
        let messages = [
            Message::Attached(vec![attached.clone()]),
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let request = Outbound {
            model: "m",
            messages: &messages,
            tools: &[],
            context: &context,
        };
        let body = request_body(&request, None);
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
        let body: Value = serde_json::from_str(&request_body(&request, None)).unwrap();
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([{"type": "text", "text": "env", "cache_control": {"type": "ephemeral"}}])
        );
    }

    #[test]
    fn the_history_goes_before_the_prompt_and_text_parts_are_reported_as_they_arrive() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let body: Value =
            serde_json::from_str(&request_body(&outbound("m", &messages), None)).unwrap();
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
            ..Usage::default()
        };
        assert_eq!(result.unwrap_err(), TurnError::Dropped(Box::new(usage)));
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
            TurnError::Dropped(Box::default())
        );
        assert_eq!(events("").unwrap_err(), TurnError::Dropped(Box::default()));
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
                    Err(TurnError::Dropped(Box::new(usage.clone()))),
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
                Err(TurnError::Dropped(Box::default())),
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
            endpoint: Ok(Endpoint::parse("http://127.0.0.1:9").unwrap()),
            api_key: Some("k".to_owned()),
            custom_headers: custom_headers("X-C09-Ctl: a\rb"),
        };
        assert!(matches!(
            refused.converse("m", &[Message::User("hi".into())], &[], &NONE, &mut |_| {}),
            Err(TurnError::Invalid(_))
        ));
    }

    /// The shell's Provider exists without a key or a reachable base URL; print mode needs both.
    #[test]
    fn the_shell_has_the_provider_without_a_key_and_print_mode_needs_one_and_an_http_url() {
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
        assert!(Anthropic::from_vars(http).is_some());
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
        for pairs in unconfigured {
            assert!(Anthropic::from_vars(vars(pairs)).is_none(), "{pairs:?}");
        }
        assert!(
            Anthropic::new(vars(&[("ANTHROPIC_BASE_URL", "http://127.0.0.1:9")]))
                .credential()
                .is_none()
        );
        // A request to a base URL this build cannot reach fails before anything is sent.
        for (pairs, url) in [
            (unconfigured[2], "https://api.anthropic.com"),
            (unconfigured[3], "https://127.0.0.1:9/"),
        ] {
            let anthropic = Anthropic::new(vars(pairs));
            assert_eq!(anthropic.credential(), Some(Credential::api_key("k")));
            let request = Request {
                model: "m".into(),
                messages: vec![Message::User("hi".into())],
                tools: vec![],
                context: Default::default(),
            };
            assert_eq!(
                anthropic
                    .stream(&request, &Credential::api_key("k"), &mut |_| {})
                    .map(|reply| reply.text),
                Err(TurnError::Failed(format!(
                    "cannot reach the Provider: {url} is not a plain http:// URL, which this \
                     build cannot reach yet"
                )))
            );
        }
    }

    #[test]
    fn api_error_bodies_name_their_message() {
        let body = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(error_message(body).as_deref(), Some("invalid x-api-key"));
        assert_eq!(error_message("not json"), None);
    }
}
