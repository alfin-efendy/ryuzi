//! OpenCode Zen's public Responses endpoint and its event stream.

mod input;
mod stream;

use std::cell::RefCell;
use std::io::{self, Read};
use std::net::{Shutdown, TcpStream};
use std::time::Instant;

use serde_json::Value;

use super::super::http::{self, Endpoint, Failure, Response};
use super::super::sse::read_events;
use crate::application::{
    chat::{Credential, Delta, Request},
    retry::{self, Interrupt, Streaming},
};
use crate::domain::{
    action::Content,
    turn::{Answer, Connection, Event, Reply, TurnError},
};

use stream::Stream;

const USER_AGENT: &str = concat!("ryuzi/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy)]
pub(super) enum Access<'a> {
    Zen,
    ChatGpt(&'a Credential, Option<&'a str>),
}

impl Access<'_> {
    fn base_url(self) -> &'static str {
        match self {
            Self::Zen => "https://opencode.ai/zen/v1",
            Self::ChatGpt(..) => "https://api.openai.com/v1",
        }
    }

    fn gateway(self) -> &'static str {
        match self {
            Self::Zen => "OpenCode Zen",
            Self::ChatGpt(..) => "api.openai.com",
        }
    }

    fn redact(self, value: &str) -> String {
        match self {
            Self::ChatGpt(credential, _) => value.replace(credential.secret(), "[redacted]"),
            Self::Zen => value.to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
struct Target<'a> {
    endpoint: &'a Endpoint,
    access: Access<'a>,
}

pub(super) fn send(
    access: Access<'_>,
    request: &Request,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let endpoint = Endpoint::parse(access.base_url()).expect("valid fixed Responses endpoint");
    send_to(
        Target {
            endpoint: &endpoint,
            access,
        },
        request,
        delta,
        event,
        interrupt,
    )
}

fn send_to(
    target: Target<'_>,
    request: &Request,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    if let Access::ChatGpt(credential, _) = target.access {
        let token = credential.secret();
        if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(TurnError::Invalid("Invalid ChatGPT access token.".into()));
        }
    }
    let mut sinks = Sinks { delta, event };
    let reply = attempts(target, request, None, &mut sinks, interrupt)?;
    if reply
        .content
        .iter()
        .any(|block| matches!(block, Content::ToolUse(_)))
    {
        return Ok(reply);
    }
    let Some(follow_up) = reply.follow_up() else {
        return Ok(reply);
    };
    (sinks.event)(Event::FollowUp(follow_up));
    let next = attempts(target, request, Some(follow_up), &mut sinks, interrupt)?;
    Ok(reply.followed_by(next))
}

struct Sinks<'a> {
    delta: &'a mut dyn FnMut(Delta),
    event: &'a mut dyn FnMut(Event),
}

fn attempts(
    target: Target<'_>,
    request: &Request,
    follow_up: Option<&str>,
    sinks: &mut Sinks<'_>,
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let sinks = RefCell::new(sinks);
    let mut first = true;
    retry::send(
        interrupt,
        &mut |streaming| {
            if streaming == Streaming::Off && matches!(target.access, Access::ChatGpt(..)) {
                return Err(TurnError::Cut);
            }
            let mut sinks = sinks.borrow_mut();
            if !std::mem::take(&mut first) {
                (sinks.delta)(Delta::Resent);
            }
            exchange(target, request, follow_up, streaming, &mut sinks, interrupt)
        },
        &mut |retrying| {
            let mut sinks = sinks.borrow_mut();
            (sinks.delta)(Delta::Retry(retrying.clone()));
            (sinks.event)(Event::Retry(retrying.clone()));
        },
    )
}

fn exchange(
    target: Target<'_>,
    request: &Request,
    follow_up: Option<&str>,
    streaming: Streaming,
    sinks: &mut Sinks<'_>,
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    if interrupt.is_set() {
        return Err(TurnError::Interrupted);
    }
    let streaming = streaming == Streaming::On;
    let body = input::body(request, follow_up, streaming, target.access)?;
    let authorization = match target.access {
        Access::Zen => "Bearer public".to_owned(),
        Access::ChatGpt(credential, _) => format!("Bearer {}", credential.secret()),
    };
    let accept = if streaming {
        "text/event-stream"
    } else {
        "application/json"
    };
    let headers = [
        ("Accept", accept),
        ("Content-Type", "application/json"),
        ("User-Agent", USER_AGENT),
        ("Authorization", authorization.as_str()),
    ];
    let path = target.endpoint.target("/responses");
    let sent = Instant::now();
    let mut connected = |stream: &TcpStream| {
        if let Ok(stream) = stream.try_clone() {
            interrupt.on_set(Box::new(move || {
                let _ = stream.shutdown(Shutdown::Both);
            }));
        }
    };
    let outcome = http::post(
        target.endpoint,
        &path,
        &headers,
        body.as_bytes(),
        &mut connected,
    )
    .map_err(unreached)
    .and_then(|response| {
        if let Access::ChatGpt(key, _) = target.access {
            super::super::quota::observe("openai", key, &request.model, &response);
        }
        let request_id = ["x-request-id", "request-id"]
            .into_iter()
            .find_map(|name| response.header(name).filter(|id| !id.is_empty()))
            .map(|id| target.access.redact(id));
        if response.status != 200 {
            return Err(answered(response, request_id, target.access));
        }
        let json = response.header("content-type").is_some_and(|content_type| {
            content_type
                .split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
        });
        let mut state = Stream::new(sent, request, request_id, target.access);
        if streaming && !json {
            read_events(response.body(), |data| {
                if interrupt.is_set() {
                    return Err(TurnError::Interrupted);
                }
                state.apply(data, sinks)
            })?;
        } else {
            let response = serde_json::from_reader(response.body())
                .map_err(|_| failed("Invalid Responses reply."))?;
            state.json_reply(&response, sinks)?;
        }
        state.finish(sinks)
    });
    interrupt.clear_close();
    match outcome {
        _ if interrupt.is_set() => Err(TurnError::Interrupted),
        Err(TurnError::Failed(reason)) => Err(failed(target.access.redact(&reason))),
        result => result,
    }
}

fn unreached(failure: Failure) -> TurnError {
    match failure {
        Failure::Connect(error) if error.raw_os_error() == Some(10106) => {
            failed("Cannot initialize Winsock. Check that SystemRoot is set.")
        }
        Failure::Connect(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            TurnError::Unreachable(Connection::Refused)
        }
        Failure::Connect(error) => TurnError::Unreachable(Connection::Other(error.to_string())),
        Failure::Exchange(error) if error.kind() == io::ErrorKind::InvalidData => {
            failed(format!("Cannot reach the Responses endpoint: {error}"))
        }
        Failure::Exchange(_) => TurnError::Unreachable(Connection::Dropped),
    }
}

fn answered(response: Response, request_id: Option<String>, access: Access<'_>) -> TurnError {
    let mut answer = Answer {
        status: response.status,
        request_id,
        retry_after: response
            .header("retry-after")
            .map(|value| access.redact(value)),
        should_retry: response
            .header("x-should-retry")
            .filter(|value| matches!(*value, "true" | "false"))
            .map(str::to_owned),
        ..Answer::default()
    };
    let mut body = Vec::new();
    let _ = response.body().take(64 * 1024).read_to_end(&mut body);
    let json = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let (kind, message) = error_details(&json);
    if kind.as_deref() == Some("FreeTierError") {
        // Explicit service restrictions must also stop Combo routing.
        return failed(message);
    }
    if matches!(answer.status, 401 | 403) || kind.as_deref() == Some("FreeUsageLimitError") {
        answer.should_retry = Some("false".into());
    }
    answer.kind = kind.map(|value| access.redact(&value));
    answer.message = access.redact(&message);
    TurnError::Answered(Box::new(answer))
}

fn error_details(json: &Value) -> (Option<String>, String) {
    let error = json
        .get("error")
        .filter(|error| !error.is_null())
        .unwrap_or(json);
    let tags = [
        error.as_str(),
        error["code"].as_str(),
        error["name"].as_str(),
        error["type"].as_str(),
    ];
    let kind = tags
        .into_iter()
        .flatten()
        .find(|tag| matches!(*tag, "FreeUsageLimitError" | "FreeTierError"))
        .or_else(|| {
            tags.into_iter().flatten().find(|tag| {
                !tag.is_empty()
                    && tag
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
        });
    let description: Option<String> = error["message"]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(|text| {
            text.chars()
                .map(|ch| if ch.is_control() { ' ' } else { ch })
                .collect()
        });
    let message = match (kind, description) {
        (Some(kind), Some(text)) => format!("{kind}: {text}"),
        (Some(kind), None) => kind.to_owned(),
        (None, Some(text)) => text,
        _ => "The Responses request failed.".to_owned(),
    };
    (kind.map(str::to_owned), message)
}

fn failed(reason: impl Into<String>) -> TurnError {
    TurnError::Failed(reason.into())
}

#[cfg(test)]
mod tests;
