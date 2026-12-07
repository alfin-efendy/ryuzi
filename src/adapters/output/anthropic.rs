//! The Anthropic Messages API: one streamed request per prompt, carrying the history before it,
//! configured from the Provider's own environment variables (ADR 0008). Ryuzi identifies itself
//! with its own User-Agent and sends no other client's headers (ADR 0017); the user's own
//! `ANTHROPIC_CUSTOM_HEADERS` are sent after them.

use std::io::{BufRead, Read};
use std::time::Instant;

use serde_json::Value;

use super::http::{self, Endpoint};
use crate::application::chat::{Catalog, Credential, Delta, Provider, Request};
use crate::domain::session::Message;
use crate::domain::turn::{Reply, Timeline, TurnError, Usage};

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

    /// Sends `prompt` to `model` as the only user message and reads the streamed reply to its end.
    pub fn reply(&self, model: &str, prompt: &str) -> Result<Reply, TurnError> {
        let messages = [Message::User(prompt.to_owned())];
        let api_key = self.api_key.as_deref().unwrap_or_default();
        self.send(model, &messages, api_key, &mut |_| {})
    }

    /// Sends `messages` to `model` with `api_key`, reports each part of the reply to `delta` as
    /// it arrives, and reads the reply to its end. A custom header value that cannot be sent, or a
    /// base URL this build cannot reach, refuses the turn before any request.
    fn send(
        &self,
        model: &str,
        messages: &[Message],
        api_key: &str,
        delta: &mut dyn FnMut(Delta),
    ) -> Result<Reply, TurnError> {
        let custom_headers = self
            .custom_headers
            .as_ref()
            .map_err(|message| TurnError::Invalid(message.clone()))?;
        let endpoint = self
            .endpoint
            .as_ref()
            .map_err(|why| failed(format!("cannot reach the Provider: {why}")))?;
        let body = request_body(model, messages);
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
        let mut body = response.body();
        if status != 200 {
            let mut text = String::new();
            let _ = body.read_to_string(&mut text);
            return Err(failed(format!(
                "the Provider answered {status}: {}",
                error_message(&text).unwrap_or(text)
            )));
        }
        let mut stream = Stream::new(sent);
        read_events(body, |event| stream.apply(event, delta))?;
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
    ) -> Result<(), TurnError> {
        self.send(
            &request.model,
            &request.messages,
            credential.secret(),
            delta,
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
/// and a streamed reply.
fn request_body(model: &str, messages: &[Message]) -> String {
    let messages: Vec<Value> = messages
        .iter()
        .map(|message| {
            let (role, text) = match message {
                Message::User(text) => ("user", text),
                Message::Assistant(text) => ("assistant", text),
            };
            serde_json::json!({"role": role, "content": [{"type": "text", "text": text}]})
        })
        .collect();
    format!(
        r#"{{"model":{},"messages":{},"max_tokens":{MAX_OUTPUT_TOKENS},"thinking":{{"type":"disabled"}},"stream":true}}"#,
        Value::from(model),
        Value::from(messages)
    )
}

/// The `error.message` of an API error body.
fn error_message(body: &str) -> Option<String> {
    let body: Value = serde_json::from_str(body).ok()?;
    body["error"]["message"].as_str().map(str::to_owned)
}

/// Calls `apply` with the data of each server-sent event, in order, until the body ends or
/// `apply` reports that the reply is complete or failed.
fn read_events(
    mut body: Box<dyn BufRead>,
    mut apply: impl FnMut(&str) -> Result<bool, TurnError>,
) -> Result<(), TurnError> {
    let mut data = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        let read = body
            .read_line(&mut line)
            .map_err(|error| failed(format!("the reply stream broke off: {error}")))?;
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

/// A reply being assembled from its stream events.
struct Stream {
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    text: String,
    /// The index of the text block being streamed.
    text_block: Option<u64>,
    stop_reason: Option<String>,
    usage: Usage,
    complete: bool,
}

impl Stream {
    fn new(sent: Instant) -> Stream {
        Stream {
            sent,
            first_event: None,
            first_text: None,
            text: String::new(),
            text_block: None,
            stop_reason: None,
            usage: Usage::default(),
            complete: false,
        }
    }

    /// Applies one event's data and reports a text part or a text block's end to `delta`;
    /// `Ok(true)` once the message has stopped.
    fn apply(&mut self, data: &str, delta: &mut dyn FnMut(Delta)) -> Result<bool, TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        let event: Value = serde_json::from_str(data)
            .map_err(|error| failed(format!("unreadable reply event: {error}")))?;
        match event["type"].as_str() {
            Some("message_start") => self.count(&event["message"]["usage"]),
            Some("content_block_start") if event["content_block"]["type"] == "text" => {
                self.text_block = Some(event["index"].as_u64().unwrap_or_default());
                self.push_text(event["content_block"]["text"].as_str(), now, delta);
            }
            Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
                self.push_text(event["delta"]["text"].as_str(), now, delta);
            }
            Some("content_block_stop")
                if self.text_block == Some(event["index"].as_u64().unwrap_or_default()) =>
            {
                self.text_block = None;
                delta(Delta::BlockEnd);
            }
            Some("message_delta") => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_owned());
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
            delta(Delta::Text(text.to_owned()));
        }
    }

    /// Takes the counts a usage object reports, keeping earlier ones it leaves out.
    fn count(&mut self, usage: &Value) {
        let fields = [
            ("input_tokens", &mut self.usage.input_tokens),
            ("output_tokens", &mut self.usage.output_tokens),
            (
                "cache_creation_input_tokens",
                &mut self.usage.cache_creation_input_tokens,
            ),
            (
                "cache_read_input_tokens",
                &mut self.usage.cache_read_input_tokens,
            ),
        ];
        for (name, count) in fields {
            if let Some(value) = usage[name].as_u64() {
                *count = value;
            }
        }
    }

    fn finish(self, model: &str) -> Result<Reply, TurnError> {
        let (true, Some(first_event)) = (self.complete, self.first_event) else {
            return Err(failed(
                "the reply stream ended before the message was complete".to_owned(),
            ));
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(wire: &'static str) -> Result<Reply, TurnError> {
        let mut stream = Stream::new(Instant::now());
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |_| {})
        })?;
        stream.finish("m")
    }

    #[test]
    fn the_request_carries_the_prompt_unchanged_as_the_last_user_text_block() {
        let messages = [Message::User("Say \"hi\".\n".into())];
        let body: Value =
            serde_json::from_str(&request_body("claude-opus-5-5", &messages)).unwrap();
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
                cache_creation_input_tokens: 0,
                cache_read_input_tokens: 3,
            }
        );
        assert!(reply.timeline.first_text.is_some());
    }

    #[test]
    fn the_history_goes_before_the_prompt_and_text_parts_are_reported_as_they_arrive() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let body: Value = serde_json::from_str(&request_body("m", &messages)).unwrap();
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
        let mut stream = Stream::new(Instant::now());
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |delta| parts.push(delta))
        })
        .unwrap();
        assert_eq!(
            parts,
            [
                Delta::Text("Hello ".into()),
                Delta::Text("world.".into()),
                Delta::BlockEnd
            ]
        );
    }

    #[test]
    fn a_stream_without_its_stop_event_is_a_failure() {
        let result = events(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n\
             data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Mock\"}}\n\n",
        );
        assert!(matches!(result, Err(TurnError::Failed(_))), "{result:?}");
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
            refused.reply("m", "hi"),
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
            assert_eq!(
                anthropic.stream(&request, &Credential::api_key("k"), &mut |_| {}),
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
