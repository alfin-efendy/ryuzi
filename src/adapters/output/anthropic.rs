//! The Anthropic Messages API: one streamed request per prompt, carrying the history before it,
//! configured from the Provider's own environment variables (ADR 0008). Ryuzi identifies itself
//! with its own User-Agent and sends no other client's headers (ADR 0017); the user's own
//! `ANTHROPIC_CUSTOM_HEADERS` are sent after them.

use std::cell::RefCell;
use std::io::{self, BufRead, Read};
use std::net::Shutdown;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::http::{self, Endpoint};
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::retry::{self, Interrupt, Retrying, Streaming};
use crate::domain::session::Message;
use crate::domain::turn::{reminder, Answer, Connection, Limit, Reply, Timeline, TurnError, Usage};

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
    /// A request failed before any response content and is sent again after this wait (ADR
    /// 0040).
    Retry(Retrying),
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
}

/// The Messages endpoint of one Anthropic-compatible server, or why this build cannot reach its
/// base URL, with the environment's key, if any, and the user's custom headers, or the message
/// that refuses them.
pub struct Anthropic {
    endpoint: Result<Endpoint, String>,
    /// The `host:port` of the base URL when it is not the Anthropic API's own, which the
    /// comparator names in its messages for server errors.
    gateway: Option<String>,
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
        let endpoint = Endpoint::parse(&base_url).ok_or_else(|| {
            format!("{base_url} is not a plain http:// URL, which this build cannot reach yet")
        });
        Anthropic {
            gateway: endpoint.as_ref().ok().map(Endpoint::host_header),
            endpoint,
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

    /// Sends `messages`, the history and the prompt, to `model` with the environment's key, reports
    /// the stream's events to `event` as they arrive, and reads the streamed reply to its end;
    /// `interrupt` ends the Turn.
    pub fn converse(
        &self,
        model: &str,
        messages: &[Message],
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let api_key = self.api_key.as_deref().unwrap_or_default();
        self.send(model, messages, api_key, &mut |_| {}, event, interrupt)
    }

    /// Sends `messages` to `model` with `api_key`, reports each part of the reply to `delta` and
    /// the stream's events to `event` as they arrive, and reads the reply to its end. A reply
    /// with no visible output is followed up once, with the same messages and the follow-up's
    /// text, and the Turn's reply is the follow-up's (ADR 0039). Each request is retried before
    /// response content as ADR 0009 rules (ADR 0040).
    fn send(
        &self,
        model: &str,
        messages: &[Message],
        api_key: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let mut request = Exchange {
            model,
            messages,
            follow_up: None,
            api_key,
            streaming: Streaming::On,
        };
        let reply = self.attempts(&request, delta, event, interrupt)?;
        let Some(follow_up) = reply.follow_up() else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        request.follow_up = Some(follow_up);
        let next = self.attempts(&request, delta, event, interrupt)?;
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

    /// One attempt at one request of a Turn: `messages`, with `follow_up`'s text after the prompt
    /// when there is one, streamed or not. A custom header value that cannot be sent, or a base
    /// URL this build cannot reach, refuses the turn before any request. A failure before any
    /// response content says how the request failed, for the retry rules. Once the message has
    /// started, a connection that ends before the message is complete, by a reset or an orderly
    /// close, drops the Turn, which is not re-sent (ADR 0009). `interrupt` closes the connection.
    fn exchange(
        &self,
        request: &Exchange<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let Exchange {
            model,
            messages,
            follow_up,
            api_key,
            streaming,
        } = *request;
        let custom_headers = self
            .custom_headers
            .as_ref()
            .map_err(|message| TurnError::Invalid(message.clone()))?;
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let body = request_body(model, messages, follow_up, streaming);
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
        let mut connected = |stream: &std::net::TcpStream| {
            if let Ok(stream) = stream.try_clone() {
                interrupt.on_set(Box::new(move || {
                    let _ = stream.shutdown(Shutdown::Both);
                }));
            }
        };
        let outcome = http::post(endpoint, &target, &headers, body.as_bytes(), &mut connected)
            .map_err(unreached)
            .and_then(|response| {
                let request_id = request_id(|name| response.header(name));
                if response.status != 200 {
                    return Err(self.answer(response, request_id));
                }
                match streaming {
                    Streaming::On => {
                        let mut stream = Stream::new(sent, model, request_id);
                        read_events(response.body(), |data| stream.apply(data, delta, event))?;
                        stream.finish(model)
                    }
                    Streaming::Off => {
                        unstreamed(response.body(), sent, model, request_id, delta, event)
                    }
                }
            });
        interrupt.clear_close();
        outcome.map_err(|error| match interrupt.is_set() {
            true => TurnError::Interrupted,
            false => error,
        })
    }

    /// The error status `response` answered with, read to its end.
    fn answer(&self, response: http::Response, request_id: Option<String>) -> TurnError {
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

/// The headers of an error response that bear on a retry or on how the error is shown.
const ANSWER_HEADERS: [&str; 4] = [
    "retry-after",
    "x-should-retry",
    "anthropic-ratelimit-unified-representative-claim",
    "anthropic-ratelimit-unified-reset",
];

/// The answer of an error `status` with `body`, its headers as `header` gives them: the error's
/// message and type from the body (the whole body when it names no message), the request's ID,
/// the `retry-after` and `x-should-retry` headers, the rate limit the Provider names as the one
/// the request reached, and the server's `gateway`.
fn answered<'a>(
    status: u16,
    header: impl Fn(&str) -> Option<&'a str>,
    body: &str,
    request_id: Option<String>,
    gateway: Option<String>,
) -> TurnError {
    let owned = |name: &str| header(name).map(str::to_owned);
    let limit = owned("anthropic-ratelimit-unified-representative-claim").map(|claim| Limit {
        claim,
        reset: header("anthropic-ratelimit-unified-reset")
            .and_then(|reset| reset.trim().parse().ok()),
    });
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let field = |name: &str| {
        parsed
            .as_ref()
            .and_then(|parsed| parsed["error"][name].as_str())
            .map(str::to_owned)
    };
    TurnError::Answered(Box::new(Answer {
        status,
        message: field("message").unwrap_or_else(|| body.to_owned()),
        kind: field("type"),
        request_id,
        retry_after: owned("retry-after"),
        should_retry: owned("x-should-retry"),
        limit,
        gateway,
    }))
}

/// One request of a Turn: its Model, messages and the follow-up's text, if any, the key it is sent
/// with, and whether it is streamed.
#[derive(Clone, Copy)]
struct Exchange<'a> {
    model: &'a str,
    messages: &'a [Message],
    follow_up: Option<&'static str>,
    api_key: &'a str,
    streaming: Streaming,
}

/// How a request that got no response head failed: a refused connection, or one closed or reset
/// before the status line. A response that is not HTTP is not one the retry rules know.
fn unreached(failure: http::Failure) -> TurnError {
    match failure {
        http::Failure::Connect(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            TurnError::Unreachable(Connection::Refused)
        }
        http::Failure::Connect(error) => {
            TurnError::Unreachable(Connection::Other(error.to_string()))
        }
        http::Failure::Exchange(error) if error.kind() == io::ErrorKind::InvalidData => {
            failed(format!("cannot reach the Provider: {error}"))
        }
        http::Failure::Exchange(_) => TurnError::Unreachable(Connection::Dropped),
    }
}

/// The reply of a request sent without streaming: one JSON message, whose text blocks are reported
/// to `delta` and `event` as completed blocks. A body cut before its end is a cut connection.
fn unstreamed(
    mut body: Box<dyn BufRead>,
    sent: Instant,
    model: &str,
    request_id: Option<String>,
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
    for block in blocks.iter().filter(|block| block["type"] == "text") {
        let text = block["text"].as_str().unwrap_or_default();
        delta(Delta::BlockStart { thinking: false });
        stream.push_text(Some(text), first_event, delta);
        delta(Delta::BlockEnd);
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

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        interrupt: &Interrupt,
    ) -> Result<(), TurnError> {
        self.send(
            &request.model,
            &request.messages,
            credential.secret(),
            delta,
            &mut |_| {},
            interrupt,
        )
        .map(|_| ())
    }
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

/// The request: the Model ID unchanged, each message's text as its one text block, thinking off
/// and a streamed reply, or with `Streaming::Off` the same request with `stream` false. A
/// follow-up's prompt gains a LF and its text follows as a system reminder in the same message
/// (fixtures/print/no-content-block-follow-up.json).
fn request_body(
    model: &str,
    messages: &[Message],
    follow_up: Option<&str>,
    streaming: Streaming,
) -> String {
    let last = messages.len().saturating_sub(1);
    let messages: Vec<Value> = messages
        .iter()
        .enumerate()
        .map(|(at, message)| {
            let (role, text) = match message {
                Message::User(text) => ("user", text),
                Message::Assistant(text) => ("assistant", text),
            };
            let block = |text: &str| serde_json::json!({"type": "text", "text": text});
            let content = match follow_up.filter(|_| at == last) {
                Some(follow_up) => vec![block(&format!("{text}\n")), block(&reminder(follow_up))],
                None => vec![block(text)],
            };
            serde_json::json!({"role": role, "content": content})
        })
        .collect();
    format!(
        r#"{{"model":{},"messages":{},"max_tokens":{MAX_OUTPUT_TOKENS},"thinking":{{"type":"disabled"}},"stream":{}}}"#,
        Value::from(model),
        Value::from(messages),
        streaming == Streaming::On
    )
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
    /// Whether message_start arrived: from then on the Provider has served the request.
    started: bool,
    /// The text or thinking block being streamed.
    block: Option<OpenBlock>,
    /// Whether a content block of any type has started and not stopped.
    in_block: bool,
    stop_reason: Option<String>,
    /// Whether message_delta gave a stop reason after the last content event.
    stop_reason_last: bool,
    usage: Usage,
    /// Whether message_stop arrived.
    complete: bool,
}

/// A text or thinking block being streamed: its index, its text so far and, for thinking, its
/// signature, and when it started.
struct OpenBlock {
    index: u64,
    thinking: bool,
    text: String,
    signature: String,
    started: Instant,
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
            started: false,
            block: None,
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
            }
            Some("content_block_start") => {
                self.in_block = true;
                report(Event::BlockStart);
                let block = &event["content_block"];
                let thinking = match block["type"].as_str() {
                    Some("text") => false,
                    Some("thinking") => true,
                    // Tool use and other blocks are not reported yet.
                    _ => return Ok(false),
                };
                delta(Delta::BlockStart { thinking });
                self.block = Some(OpenBlock {
                    index: event["index"].as_u64().unwrap_or_default(),
                    thinking,
                    text: String::new(),
                    signature: block["signature"].as_str().unwrap_or_default().to_owned(),
                    started: now,
                });
                match thinking {
                    true => self.push_thinking(block["thinking"].as_str()),
                    false => self.push_text(block["text"].as_str(), now, delta),
                }
            }
            Some("content_block_delta") => {
                let change = &event["delta"];
                match change["type"].as_str() {
                    Some("text_delta") => self.push_text(change["text"].as_str(), now, delta),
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
                        if let Some(block) = self.block.as_mut().filter(|block| block.thinking) {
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
                    delta(Delta::BlockEnd);
                    let block = match block.thinking {
                        true => Block::Thinking {
                            thinking: block.text,
                            signature: block.signature,
                            duration: now.saturating_duration_since(block.started),
                        },
                        false => Block::Text(block.text),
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
            if let Some(block) = self.block.as_mut().filter(|block| !block.thinking) {
                block.text.push_str(text);
            }
            delta(Delta::Text(text.to_owned()));
        }
    }

    fn push_thinking(&mut self, thinking: Option<&str>) {
        if let Some(block) = self.block.as_mut().filter(|block| block.thinking) {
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
    /// open and no content event after it. A stream that ended before message_start was cut
    /// before any response content (P08-dropped-stream.json's boundary); one that ended after it
    /// and before the message was complete dropped the Turn, with the usage reported until then.
    fn finish(self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.complete || (self.stop_reason_last && !self.in_block);
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(match self.started {
                false => TurnError::Cut,
                true => TurnError::Dropped(Box::new(self.usage)),
            });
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "claude-opus-5-5",
            &messages,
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
            serde_json::from_str(&request_body("m", &messages, Some("Nudge."), Streaming::On))
                .unwrap();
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
                text("<system-reminder>\nNudge.\n</system-reminder>")
            ])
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
            serde_json::from_str(&request_body("m", &messages, None, Streaming::On)).unwrap();
        // Without streaming, the same request with stream false.
        let unstreamed: Value =
            serde_json::from_str(&request_body("m", &messages, None, Streaming::Off)).unwrap();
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
        assert_eq!(
            parts,
            [
                Delta::BlockStart { thinking: true },
                Delta::Thinking("Hm.".into()),
                Delta::Thinking(String::new()),
                Delta::BlockEnd
            ]
        );
        assert!(matches!(
            &events[5],
            Event::Block(part) if matches!(
                &part.block,
                Block::Thinking { thinking, signature, .. } if thinking == "Hm." && signature == "c2ln"
            )
        ));
        // A tool use block starts, but is not reported when it stops.
        assert_eq!(events[6..], [Event::BlockStart]);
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
            gateway: None,
            api_key: Some("k".to_owned()),
            custom_headers: custom_headers("X-C09-Ctl: a\rb"),
        };
        let messages = [Message::User("hi".into())];
        assert!(matches!(
            refused.converse("m", &messages, &mut |_| {}, &Interrupt::default()),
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
            };
            let key = Credential::api_key("k");
            assert_eq!(
                anthropic.stream(&request, &key, &mut |_| {}, &Interrupt::default()),
                Err(TurnError::Failed(format!(
                    "cannot reach the Provider: {url} is not a plain http:// URL, which this \
                     build cannot reach yet"
                )))
            );
        }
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
