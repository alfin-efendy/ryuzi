//! The OpenAI Chat Completions API (ADR 0014): one streamed request per prompt, carrying the
//! history before it, configured from the Provider's own environment variables,
//! `OPENAI_API_KEY` and `OPENAI_BASE_URL` (ADR 0004). Ryuzi identifies itself with its own
//! User-Agent and sends only the headers the API defines (ADR 0017, ADR 0037).

use std::io::Read;
use std::net::{Shutdown, TcpStream};
use std::time::Instant;

use serde_json::Value;

use super::http::{self, Endpoint};
use super::sse::read_events;
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::application::retry::Interrupt;
use crate::domain::action::Content;
use crate::domain::session::Message;
use crate::domain::turn::{Answer, Event, Reply, Timeline, TurnError, Usage};

/// Ryuzi's own User-Agent.
const USER_AGENT: &str = concat!("ryuzi/", env!("CARGO_PKG_VERSION"));
/// The variable the base URL comes from, which a dropped connection's message names.
const BASE_URL: &str = "OPENAI_BASE_URL";
/// The base URL of the OpenAI API, which requests go to when `OPENAI_BASE_URL` is unset. As in
/// OpenAI's own clients, a base URL includes the API's `/v1`.
const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";

/// The Chat Completions endpoint of one OpenAI-compatible server, or why this build cannot reach
/// its base URL, with the environment's key, if any.
pub struct OpenAi {
    endpoint: Result<Endpoint, String>,
    api_key: Option<String>,
}

impl OpenAi {
    /// The Provider's ID in the registry (ADR 0020), as `<provider-id>::<model-id>` names it
    /// (ADR 0001).
    pub const PROVIDER: &str = "openai";

    /// The adapter as `OPENAI_API_KEY` and `OPENAI_BASE_URL` configure it, looked up by `var`;
    /// an empty value counts as unset. The shell's Provider even without a key, which gives no
    /// access, or with a base URL this build cannot reach yet, one that is not a plain `http://`
    /// URL: a request to it then fails before anything is sent.
    pub fn new(var: impl Fn(&str) -> Option<String>) -> OpenAi {
        let var = |name| var(name).filter(|value: &String| !value.is_empty());
        let base_url = var(BASE_URL).unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        OpenAi {
            endpoint: Endpoint::parse(&base_url).ok_or_else(|| {
                format!("{base_url} is not a plain http:// URL, which this build cannot reach yet")
            }),
            api_key: var("OPENAI_API_KEY"),
        }
    }

    /// Whether this build can reach the base URL: a plain `http://` URL. An unset base URL is
    /// `https://api.openai.com/v1`, which it cannot reach yet.
    pub fn reachable(&self) -> bool {
        self.endpoint.is_ok()
    }

    /// The environment's key, which is kept for this process only (ADR 0010).
    pub fn credential(&self) -> Option<Credential> {
        self.api_key.clone().map(Credential::api_key)
    }

    /// Sends `messages` to `model` with `api_key`, reports each part of the reply to `delta` as it
    /// arrives, and reads the reply to its end: one request, never re-sent (ADR 0009). A base URL
    /// this build cannot reach refuses the Turn before any request. `interrupt` closes the
    /// connection and ends the Turn.
    fn send(
        &self,
        model: &str,
        messages: &[Message],
        api_key: &str,
        delta: &mut dyn FnMut(Delta),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let body = request_body(model, messages);
        let authorization = format!("Bearer {api_key}");
        let headers = [
            ("Accept", "application/json"),
            ("Content-Type", "application/json"),
            ("User-Agent", USER_AGENT),
            ("Authorization", authorization.as_str()),
        ];
        let target = endpoint.target("/chat/completions");
        let sent = Instant::now();
        let mut connected = |stream: &TcpStream| {
            if let Ok(stream) = stream.try_clone() {
                interrupt.on_set(Box::new(move || {
                    let _ = stream.shutdown(Shutdown::Both);
                }));
            }
        };
        let outcome = http::post(endpoint, &target, &headers, body.as_bytes(), &mut connected)
            .map_err(|failure| {
                let (http::Failure::Connect(error) | http::Failure::Exchange(error)) = failure;
                failed(format!("cannot reach the Provider: {error}"))
            })
            .and_then(|response| {
                let status = response.status;
                let mut body = response.body();
                if status != 200 {
                    let mut text = String::new();
                    let _ = body.read_to_string(&mut text);
                    return Err(TurnError::Answered(Box::new(Answer {
                        status,
                        message: error_message(&text).unwrap_or(text),
                        ..Answer::default()
                    })));
                }
                let mut stream = Stream::new(sent);
                read_events(body, |data| stream.apply(data, delta))?;
                stream.finish(model)
            });
        interrupt.clear_close();
        outcome.map_err(|error| match interrupt.is_set() {
            true => TurnError::Interrupted,
            false => error,
        })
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

    /// The stream reports no events: print mode's stream-json formats are not supported with this
    /// Provider yet.
    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        _event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        self.send(
            &request.model,
            &request.messages,
            credential.secret(),
            delta,
            interrupt,
        )
    }
}

fn failed(reason: String) -> TurnError {
    TurnError::Failed(reason)
}

/// The request: the Model ID unchanged, each message's text as its content, thinking off, and a
/// streamed reply with its usage. This adapter offers no tools yet: of the content blocks of a
/// Turn answered by another Provider, only the text is sent.
fn request_body(model: &str, messages: &[Message]) -> String {
    let text_of = |content: &[Content]| -> String {
        content
            .iter()
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    };
    let messages: Vec<Value> = messages
        .iter()
        .map(|message| {
            let (role, text) = match message {
                Message::User(text) => ("user", text.clone()),
                Message::Command { metadata, body, .. } => ("user", format!("{metadata}\n{body}")),
                Message::Assistant(text) => ("assistant", text.clone()),
                Message::AssistantBlocks(content) => ("assistant", text_of(content)),
                Message::UserBlocks(content) => ("user", text_of(content)),
                Message::System(text) => ("system", text.clone()),
                // A mention's files, as the Read results the Anthropic adapter sends.
                Message::Attached(files) => (
                    "user",
                    files
                        .iter()
                        .map(|file| file.result())
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            };
            serde_json::json!({"role": role, "content": text})
        })
        .collect();
    format!(
        r#"{{"model":{},"messages":{},"reasoning_effort":"none","stream":true,"stream_options":{{"include_usage":true}}}}"#,
        Value::from(model),
        Value::from(messages)
    )
}

/// The `error.message` of an API error body.
fn error_message(body: &str) -> Option<String> {
    let body: Value = serde_json::from_str(body).ok()?;
    body["error"]["message"].as_str().map(str::to_owned)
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

/// A reply being assembled from its stream's chunks.
struct Stream {
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    text: String,
    /// Whether the reply's text block has started and not ended.
    in_block: bool,
    stop_reason: Option<String>,
    usage: Usage,
    /// Whether `data: [DONE]` arrived.
    done: bool,
}

impl Stream {
    fn new(sent: Instant) -> Stream {
        Stream {
            sent,
            first_event: None,
            first_text: None,
            text: String::new(),
            in_block: false,
            stop_reason: None,
            usage: Usage::default(),
            done: false,
        }
    }

    /// Applies one event's data and reports the text block's start, each text part and the
    /// block's end to `delta`: the block starts at the first delta that holds content and ends at
    /// the finish reason. `Ok(true)` once `[DONE]` arrived.
    fn apply(&mut self, data: &str, delta: &mut dyn FnMut(Delta)) -> Result<bool, TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        if data.trim() == "[DONE]" {
            self.end_block(delta);
            self.done = true;
            return Ok(true);
        }
        let chunk: Value = serde_json::from_str(data)
            .map_err(|error| failed(format!("unreadable reply event: {error}")))?;
        if chunk["error"].is_object() {
            let message = chunk["error"]["message"]
                .as_str()
                .unwrap_or("unknown error");
            return Err(failed(format!("the Provider reported an error: {message}")));
        }
        // One choice is asked for; another one's chunks are not the reply.
        let choices = chunk["choices"].as_array().into_iter().flatten();
        for choice in choices.filter(|choice| choice["index"].as_u64().unwrap_or(0) == 0) {
            if let Some(content) = choice["delta"]["content"].as_str() {
                if !self.in_block && self.stop_reason.is_none() {
                    self.in_block = true;
                    delta(Delta::BlockStart { thinking: false });
                }
                if !content.is_empty() {
                    self.first_text.get_or_insert(now);
                    self.text.push_str(content);
                    delta(Delta::Text(content.to_owned()));
                }
            }
            if let Some(reason) = choice["finish_reason"].as_str() {
                self.end_block(delta);
                self.stop_reason = Some(stop_reason(reason).to_owned());
            }
        }
        if chunk["usage"].is_object() {
            self.count(&chunk["usage"]);
        }
        Ok(false)
    }

    fn end_block(&mut self, delta: &mut dyn FnMut(Delta)) {
        if std::mem::take(&mut self.in_block) {
            delta(Delta::BlockEnd);
        }
    }

    /// Takes the usage chunk's counts: the prompt tokens less those read from the cache as the
    /// input, the cached ones as cache reads, the completion tokens as the output and their
    /// reasoning tokens as thinking.
    fn count(&mut self, usage: &Value) {
        let count = |value: &Value| value.as_u64().unwrap_or(0);
        let cached = count(&usage["prompt_tokens_details"]["cached_tokens"]);
        self.usage.input_tokens = count(&usage["prompt_tokens"]).saturating_sub(cached);
        self.usage.cache_read_input_tokens = cached;
        self.usage.output_tokens = count(&usage["completion_tokens"]);
        self.usage.thinking_tokens = count(&usage["completion_tokens_details"]["reasoning_tokens"]);
    }

    /// The complete reply to a request for `model`: complete once `[DONE]` arrived, or once a
    /// finish reason did, as the Anthropic adapter completes a stream that ends after its stop
    /// reason. A stream that ended before then dropped the Turn, with the usage reported until
    /// then.
    fn finish(self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.done || self.stop_reason.is_some();
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(TurnError::Dropped {
                usage: Box::new(self.usage),
                gateway: BASE_URL,
            });
        };
        Ok(Reply {
            model: model.to_owned(),
            content: vec![Content::Text(self.text.clone())],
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

    fn wire(events: &[String]) -> String {
        events.iter().map(|event| format!("{event}\n\n")).collect()
    }

    fn read(wire: String, delta: &mut dyn FnMut(Delta)) -> Result<Reply, TurnError> {
        let mut stream = Stream::new(Instant::now());
        read_events(Box::new(std::io::Cursor::new(wire)), |data| {
            stream.apply(data, delta)
        })?;
        stream.finish("m")
    }

    #[test]
    fn the_request_sends_the_model_unchanged_with_the_history_and_thinking_off() {
        let messages = [
            Message::User("First.".into()),
            Message::Assistant("Reply \"one\".".into()),
            Message::User("Second.\n".into()),
        ];
        assert_eq!(
            request_body("org/gpt-mock::v1", &messages),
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

    /// The block starts at the role chunk's empty content, each content chunk is a part as it
    /// arrives, and the block ends at the finish reason, before the usage chunk and the end.
    #[test]
    fn parts_are_reported_as_they_arrive_and_the_block_ends_at_the_finish_reason() {
        let mut stream = Stream::new(Instant::now());
        let mut seen = Vec::new();
        let mut steps = Vec::new();
        for event in hello() {
            let data = event.strip_prefix("data: ").unwrap();
            let done = stream.apply(data, &mut |delta| seen.push(delta)).unwrap();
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
                (1, false),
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
        for end in 0..=3 {
            let result = read(wire(&events[..end]), &mut |_| {});
            assert_eq!(result.unwrap_err(), dropped(Usage::default()), "{end}");
        }
        let early_usage = [events[0].clone(), USAGE.to_owned()];
        let usage = read(wire(&early_usage), &mut |_| {}).unwrap_err();
        assert!(matches!(&usage, TurnError::Dropped { usage, .. } if usage.input_tokens == 16));
        for end in 4..=6 {
            let reply = read(wire(&events[..end]), &mut |_| {}).unwrap();
            assert_eq!(reply.text, "Hello world.", "{end}");
            assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"), "{end}");
        }
    }

    #[test]
    fn an_error_chunk_or_status_fails_the_turn_with_its_message() {
        let events = [
            chunk(r#""content":"Hi""#, "null"),
            r#"data: {"error":{"message":"boom","type":"server_error"}}"#.to_owned(),
        ];
        assert_eq!(
            read(wire(&events), &mut |_| {}).unwrap_err(),
            TurnError::Failed("the Provider reported an error: boom".into())
        );
        let body = r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error","param":null,"code":"invalid_api_key"}}"#;
        assert_eq!(
            error_message(body).as_deref(),
            Some("Incorrect API key provided")
        );
        assert_eq!(error_message("not json"), None);
    }

    /// The shell's Provider exists without a key or a reachable base URL; print mode needs both.
    /// It lists no Model before or after a login, which sends nothing.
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
        let unconfigured: [&'static [(&str, &str)]; 4] = [
            &[("OPENAI_BASE_URL", "http://127.0.0.1:9/v1")],
            &[
                ("OPENAI_API_KEY", ""),
                ("OPENAI_BASE_URL", "http://127.0.0.1:9/v1"),
            ],
            &[("OPENAI_API_KEY", "k")],
            &[
                ("OPENAI_API_KEY", "k"),
                ("OPENAI_BASE_URL", "https://127.0.0.1:9/v1"),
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
        for (pairs, url) in [
            (unconfigured[2], "https://api.openai.com/v1"),
            (unconfigured[3], "https://127.0.0.1:9/v1"),
        ] {
            let openai = OpenAi::new(vars(pairs));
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
                    "cannot reach the Provider: {url} is not a plain http:// URL, which this \
                     build cannot reach yet"
                )))
            );
        }
    }
}
