//! Responses streaming for Zen and registered Codex grants.

mod input;
mod stream;

use std::cell::RefCell;
use std::io::Read;
use std::net::{Shutdown, TcpStream};
use std::time::Instant;

use serde_json::Value;

use super::super::http::{self, Endpoint, Response};
use super::super::sse::read_events;
use crate::application::{
    chat::{Credential, Delta, Request},
    retry::{self, Interrupt, Streaming},
};
use crate::domain::{
    action::Content,
    turn::{Answer, Event, Reply, TurnError},
};

use stream::Stream;

/// One session identity per account seed for the process: Codex reuses its
/// conversation ID across requests (as the `session_id` header and
/// `prompt_cache_key`) instead of minting one per request, and separate
/// accounts must not share one.
pub(super) fn session_id_for(seed: &str) -> String {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static SESSIONS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let sessions = SESSIONS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = sessions.lock() {
        return guard
            .entry(seed.to_owned())
            .or_insert_with(super::super::history::new_session_id)
            .clone();
    }
    super::super::history::new_session_id()
}

#[derive(Clone, Copy)]
pub(in crate::adapters::output) enum Access<'a> {
    Zen,
    Codex(&'a Credential, Option<&'a str>),
}

impl Access<'_> {
    fn base_url(self) -> &'static str {
        match self {
            Self::Codex(..) => super::CODEX_BASE,
            Self::Zen => "https://opencode.ai/inference/v1",
        }
    }

    fn gateway(self) -> &'static str {
        match self {
            Self::Codex(..) => "chatgpt.com",
            Self::Zen => "OpenCode Zen",
        }
    }

    fn redact(self, value: &str) -> String {
        match self {
            Self::Codex(credential, _) => value.replace(credential.secret(), "[redacted]"),
            Self::Zen => value.to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
struct Target<'a> {
    endpoint: &'a Endpoint,
    access: Access<'a>,
}

pub(in crate::adapters::output) fn send(
    access: Access<'_>,
    request: &Request,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let mut endpoint = Endpoint::parse(access.base_url()).expect("valid fixed Responses endpoint");
    if matches!(access, Access::Zen) {
        endpoint.set_impersonated();
    }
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
    if let Access::Codex(credential, _) = target.access {
        let token = credential.secret();
        if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(TurnError::Invalid("Invalid Codex access token.".into()));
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
            if streaming == Streaming::Off && !matches!(target.access, Access::Zen) {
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
    // The free lane refuses `stream: false`; even the unstreamed last resort
    // goes out streamed and is reassembled from the stream.
    let streaming = streaming == Streaming::On || matches!(target.access, Access::Zen);
    let body = input::body(request, follow_up, streaming, target.access)?;
    let authorization = match target.access {
        Access::Zen => "Bearer public".to_owned(),
        Access::Codex(credential, _) => {
            format!("Bearer {}", credential.secret())
        }
    };
    let accept = if streaming {
        "text/event-stream"
    } else {
        "application/json"
    };
    let session_id = match target.access {
        Access::Codex(credential, _) => {
            session_id_for(credential.account_id.as_deref().unwrap_or("default"))
        }
        Access::Zen => super::free_session(),
    };
    let account_id = match target.access {
        Access::Codex(credential, _) => credential
            .authorization
            .as_deref()
            .and_then(|grant| grant["chatgpt_account_id"].as_str())
            .map(str::to_owned),
        _ => None,
    };
    let user_agent = super::codex_user_agent();
    let mut headers = vec![
        ("Accept", accept),
        ("Content-Type", "application/json"),
        ("Authorization", authorization.as_str()),
    ];
    if matches!(target.access, Access::Codex(..)) {
        headers.push(("User-Agent", user_agent.as_str()));
        headers.push(("originator", "codex_cli_rs"));
        headers.push(("version", super::CODEX_VERSION));
        headers.push(("session_id", session_id.as_str()));
        if let Some(account_id) = account_id.as_deref() {
            headers.push(("chatgpt-account-id", account_id));
        }
    } else {
        headers.push(("User-Agent", super::FREE_USER_AGENT));
        headers.push(("x-opencode-client", "cli"));
        headers.push(("x-opencode-session", session_id.as_str()));
        headers.push(("x-opencode-session-id", session_id.as_str()));
        headers.push(("x-session-affinity", session_id.as_str()));
        headers.push(("x-session-id", session_id.as_str()));
        headers.push(("x-opencode-project", "global"));
    }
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
    .map_err(http::unreached)
    .and_then(|response| {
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

/// The retry engine and Combo cooldowns both use seconds. Prefer the server's
/// clock for an absolute wait so a local clock skew cannot shorten it.
fn zen_retry_after(response: &Response) -> Option<String> {
    use time::{format_description::well_known::Rfc2822, OffsetDateTime};

    let value = response.header("retry-after")?.trim();
    if let Ok(until) = OffsetDateTime::parse(value, &Rfc2822) {
        let now = response
            .header("date")
            .and_then(|date| OffsetDateTime::parse(date, &Rfc2822).ok())
            .unwrap_or_else(OffsetDateTime::now_utc);
        return Some(
            (until.unix_timestamp() - now.unix_timestamp())
                .max(0)
                .to_string(),
        );
    }
    Some(value.to_owned())
}

pub(super) fn answered(
    response: Response,
    request_id: Option<String>,
    access: Access<'_>,
) -> TurnError {
    let zen_limit = matches!(access, Access::Zen) && response.status == 429;
    let mut answer = Answer {
        status: response.status,
        request_id,
        gateway: zen_limit.then(|| "opencode.ai".into()),
        retry_after: if zen_limit {
            zen_retry_after(&response)
        } else {
            response
                .header("retry-after")
                .map(|value| access.redact(value))
        },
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
    if matches!(access, Access::Codex(..)) && kind.as_deref() == Some("FreeTierError") {
        return failed(access.redact(&message));
    }
    answer.kind = kind.map(|value| access.redact(&value));
    answer.message = access.redact(&message);
    if matches!(answer.status, 401 | 403) || answer.is_service_restriction() {
        answer.should_retry = Some("false".into());
    }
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
    let kind = super::catalog::zen_refusal(json).or_else(|| {
        tags.into_iter().flatten().find(|tag| {
            !tag.is_empty()
                && tag
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
    });
    let description: Option<String> = error["message"]
        .as_str()
        .or_else(|| json["message"].as_str())
        .or_else(|| json["data"]["message"].as_str())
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
        _ => "The provider request failed.".to_owned(),
    };
    (kind.map(str::to_owned), message)
}

fn failed(reason: impl Into<String>) -> TurnError {
    TurnError::Failed(reason.into())
}

#[cfg(test)]
mod tests;
