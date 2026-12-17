//! Responses streaming for Zen and registered Codex grants.

mod denial;
mod input;
mod limits;
mod stream;

use std::cell::RefCell;
use std::io::Read;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{json, Value};

use super::super::http::{self, Endpoint, Response};
use super::super::sse::read_events;
use crate::application::{
    chat::{Credential, Delta, Request},
    retry::{self, Interrupt, RequestTurn, Streaming},
};
use crate::domain::{
    action::Content,
    turn::{Answer, Event, Reply, TurnError},
};

use stream::Stream;

const CODEX_STREAM_IDLE: Duration = if cfg!(test) {
    Duration::from_secs(1)
} else {
    Duration::from_secs(300)
};

fn stable_uuid(seed: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, seed.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest.as_ref()[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Each Ryuzi installation owns its ID across accounts and Sessions.
fn stored_installation_id(root: std::path::PathBuf) -> Option<String> {
    std::fs::create_dir_all(&root).ok()?;
    let path = root.join("codex-installation.json");
    let saved = super::super::profile::update_object(&path, |data| {
        if !data
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(crate::application::session::is_uuid)
        {
            data.insert("id".into(), json!(super::super::history::new_session_id()));
        }
    })
    .ok()?;
    Some(saved.get("id")?.as_str()?.to_owned())
}

fn installation_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        // Loopback tests exercise persistence only with an explicit scratch directory.
        let root = if cfg!(test) {
            None
        } else {
            super::super::profile::data_dir()
        };
        root.and_then(stored_installation_id)
            .unwrap_or_else(super::super::history::new_session_id)
    })
}

struct CodexIdentity {
    installation_id: &'static str,
    session_id: String,
    thread_id: String,
    turn_id: String,
    turn_state: Option<String>,
    window_id: String,
    turn_started_at_ms: u64,
    lite: bool,
}

fn is_responses_lite_model(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    let base = lower.split('(').next().unwrap_or(&lower).trim();
    let base = base.strip_suffix("[1m]").unwrap_or(base);
    matches!(
        base,
        "gpt-6.2-sol" | "gpt-6.1-sol" | "gpt-6.1-terra" | "gpt-6-sol" | "gpt-6-luna"
    )
}

impl CodexIdentity {
    fn for_request(request: &Request, turn: &RequestTurn, key: &Credential) -> Self {
        // Main Sessions already have a UUID. Only role-qualified child IDs need encoding.
        let session_id = if crate::application::session::is_uuid(&turn.session_id) {
            turn.session_id.clone()
        } else {
            stable_uuid(&turn.session_id)
        };
        // Local routing boundary only. Neither account identifier enters a wire UUID.
        let account = key
            .authorization
            .as_deref()
            .and_then(|grant| grant["chatgpt_account_id"].as_str());
        let owner = json!([key.account_id, key.revision, account, request.model]).to_string();
        let (turn_id, turn_state) = turn.for_account(owner, super::super::history::new_session_id);
        Self {
            installation_id: installation_id(),
            thread_id: session_id.clone(),
            window_id: format!("{session_id}:0"),
            session_id,
            turn_id,
            turn_state,
            turn_started_at_ms: turn
                .started
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            lite: is_responses_lite_model(&request.model),
        }
    }

    fn turn_metadata(&self) -> String {
        json!({
            "installation_id": self.installation_id,
            "session_id": self.session_id,
            "thread_id": self.thread_id,
            "turn_id": self.turn_id,
            "window_id": self.window_id,
            "turn_started_at_unix_ms": self.turn_started_at_ms,
        })
        .to_string()
    }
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
            Self::Codex(credential, _) => {
                let value = value.replace(credential.secret(), "[redacted]");
                crate::domain::secret::masked(&value)
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .take(512)
                    .collect()
            }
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
        endpoint.use_subscription_tls();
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
    send_with_recovery(target, request, Sinks { delta, event }, interrupt, None)
}

pub(super) fn send_codex(
    key: &Credential,
    effort: Option<&str>,
    request: &Request,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
    recover: impl FnOnce() -> Result<Credential, TurnError>,
) -> Result<Reply, TurnError> {
    let endpoint = Endpoint::parse(super::CODEX_BASE).expect("valid Codex endpoint");
    send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(key, effort),
        },
        request,
        Sinks { delta, event },
        interrupt,
        Some(Box::new(recover)),
    )
}

/// Allow a single recovery before content. Service restrictions are final.
fn send_with_recovery(
    target: Target<'_>,
    request: &Request,
    sinks: Sinks<'_>,
    interrupt: &Interrupt,
    recover: Option<Box<dyn FnOnce() -> Result<Credential, TurnError> + '_>>,
) -> Result<Reply, TurnError> {
    let helper;
    let interrupt = if matches!(target.access, Access::Codex(..)) && interrupt.turn().is_none() {
        helper = interrupt.for_turn(Some(Arc::new(RequestTurn::new(
            super::super::history::new_session_id(),
        ))));
        &helper
    } else {
        interrupt
    };
    send_turn(target, request, sinks, interrupt, recover)
        .inspect_err(|error| super::discard_interrupted_state(interrupt, error))
}

fn send_turn(
    target: Target<'_>,
    request: &Request,
    mut sinks: Sinks<'_>,
    interrupt: &Interrupt,
    mut recover: Option<Box<dyn FnOnce() -> Result<Credential, TurnError> + '_>>,
) -> Result<Reply, TurnError> {
    if let Access::Codex(credential, _) = target.access {
        let token = credential.secret();
        if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(TurnError::Invalid("Invalid Codex access token.".into()));
        }
    }
    let mut renewed = None;
    let mut send = |follow_up: Option<&str>, sinks: &mut Sinks<'_>, can_recover: bool| {
        let attempt = |key: Option<&Credential>, sinks: &mut Sinks<'_>| {
            let access = match (target.access, key) {
                (Access::Codex(_, effort), Some(key)) => Access::Codex(key, effort),
                (access, _) => access,
            };
            attempts(
                Target { access, ..target },
                request,
                follow_up,
                sinks,
                interrupt,
                |due| interrupt.sleep_until(due),
            )
        };
        let mut result = attempt(renewed.as_ref(), sinks);
        fn unauthorized(result: &Result<Reply, TurnError>) -> bool {
            matches!(result, Err(TurnError::Answered(a)) if a.status == 401 && !a.is_service_restriction())
        }
        if can_recover && unauthorized(&result) {
            if let Some(recover) = recover.take() {
                if interrupt.is_set() {
                    return Err(TurnError::Interrupted);
                }
                renewed = Some(recover()?);
                (sinks.delta)(Delta::Resent);
                result = attempt(renewed.as_ref(), sinks);
            }
        }
        if renewed.is_some() && unauthorized(&result) {
            if let Err(TurnError::Answered(answer)) = &mut result {
                super::super::credentials::refuse_refreshed(answer);
            }
        }
        result
    };
    let reply = send(None, &mut sinks, true)?;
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
    let next = send(Some(follow_up), &mut sinks, reply.content.is_empty())?;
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
    wait: impl FnMut(Instant) -> bool,
) -> Result<Reply, TurnError> {
    let sinks = RefCell::new(sinks);
    let mut first = true;
    retry::send_with(
        interrupt,
        &mut |streaming, policy| {
            let mut sinks = sinks.borrow_mut();
            if !std::mem::take(&mut first) {
                (sinks.delta)(Delta::Resent);
            }
            exchange(
                target, request, follow_up, streaming, &mut sinks, interrupt, policy,
            )
        },
        &mut |retrying| {
            let mut sinks = sinks.borrow_mut();
            (sinks.delta)(Delta::Retry(retrying.clone()));
            (sinks.event)(Event::Retry(retrying.clone()));
        },
        wait,
    )
}

fn exchange(
    target: Target<'_>,
    request: &Request,
    follow_up: Option<&str>,
    streaming: Streaming,
    sinks: &mut Sinks<'_>,
    interrupt: &Interrupt,
    policy: &mut retry::Policy,
) -> Result<Reply, TurnError> {
    if interrupt.is_set() {
        return Err(TurnError::Interrupted);
    }
    // The free lane refuses `stream: false`; even the unstreamed last resort
    // goes out streamed and is reassembled from the stream.
    let streaming = streaming == Streaming::On || matches!(target.access, Access::Zen);
    let identity = match target.access {
        Access::Codex(key, _) => Some(CodexIdentity::for_request(
            request,
            interrupt.turn().expect("Codex turn"),
            key,
        )),
        Access::Zen => None,
    };
    let body = input::body(
        request,
        follow_up,
        streaming,
        target.access,
        identity.as_ref(),
    )?;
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
    let session_id = match (&target.access, &identity) {
        (Access::Codex(..), Some(identity)) => identity.session_id.clone(),
        _ => super::super::opencode::free_session(),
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
    let codex_version = super::codex_version();
    let turn_metadata = identity.as_ref().map(CodexIdentity::turn_metadata);
    let mut headers = vec![
        ("Accept", accept),
        ("Content-Type", "application/json"),
        ("Authorization", authorization.as_str()),
    ];
    if let Some(identity) = &identity {
        headers.push(("User-Agent", user_agent.as_str()));
        headers.push(("originator", "codex_cli_rs"));
        headers.push(("version", codex_version.as_str()));
        headers.push(("x-codex-exclude", "tools,usage.attribution"));
        headers.push((
            "x-codex-exclude-stream-fields",
            "delta.sequence_number,reasoning.added.encrypted_content",
        ));
        headers.push(("session-id", identity.session_id.as_str()));
        headers.push(("thread-id", identity.thread_id.as_str()));
        headers.push(("x-client-request-id", identity.thread_id.as_str()));
        headers.push(("x-codex-installation-id", identity.installation_id));
        headers.push(("x-codex-window-id", identity.window_id.as_str()));
        headers.push((
            "x-codex-turn-metadata",
            turn_metadata.as_deref().unwrap_or(""),
        ));
        if identity.lite {
            headers.push(("x-openai-internal-codex-responses-lite", "true"));
        }
        if let Some(state) = &identity.turn_state {
            headers.push(("x-codex-turn-state", state.as_str()));
        }
        if let Some(account_id) = account_id.as_deref() {
            headers.push(("chatgpt-account-id", account_id));
        }
    } else {
        headers.push(("User-Agent", super::super::opencode::FREE_USER_AGENT));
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
    let limit = Arc::new(http::ReadLimit::default());
    let outcome = match target.access {
        Access::Zen => http::post(
            target.endpoint,
            &path,
            &headers,
            body.as_bytes(),
            &mut connected,
        ),
        Access::Codex(..) => {
            *policy = retry::Policy::CodexRequest;
            http::post_stream(
                target.endpoint,
                &path,
                &headers,
                body.as_bytes(),
                interrupt,
                CODEX_STREAM_IDLE,
                &limit,
            )
        }
    }
    .map_err(http::unreached)
    .and_then(|response| {
        let request_id = ["x-request-id", "request-id"]
            .into_iter()
            .find_map(|name| response.header(name).filter(|id| !id.is_empty()))
            .map(|id| target.access.redact(id));
        if response.status != 200 {
            return Err(answered(
                response,
                request_id,
                target.access,
                &request.model,
            ));
        }
        if matches!(target.access, Access::Codex(..)) {
            *policy = retry::Policy::CodexStream;
        }
        limits::Limits::observe(&response, target.access);
        if let (Some(identity), Some(turn)) = (&identity, interrupt.turn()) {
            if let Some(state) = response
                .header("x-codex-turn-state")
                .filter(|state| !state.is_empty())
            {
                turn.remember_state(&identity.turn_id, state);
            }
        }
        let json = response.header("content-type").is_some_and(|content_type| {
            content_type
                .split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
        });
        let mut state = Stream::new(sent, request, request_id, target.access);
        if streaming && !json {
            let result = read_events(response.body(), |data| {
                if interrupt.is_set() {
                    return Err(TurnError::Interrupted);
                }
                if let Some(error) = transient_codex_error(data, target.access, state.has_output())
                {
                    return Err(error);
                }
                state.apply(data, sinks)
            });
            if limit.expired() {
                return Err(state.stopped(Some(CODEX_STREAM_IDLE), sinks));
            }
            result?;
        } else {
            let response = serde_json::from_reader(response.body());
            if limit.expired() {
                return Err(state.stopped(Some(CODEX_STREAM_IDLE), sinks));
            }
            let response = response.map_err(|_| failed("Invalid Responses reply."))?;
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

/// A transient overload or rate-limit rejection inside a 200-OK Codex stream,
/// before any output was emitted. Returning a retryable answer lets the shared
/// retry engine send the request again, as 9router's SSE bootstrap peek does.
fn transient_codex_error(data: &str, access: Access<'_>, emitted: bool) -> Option<TurnError> {
    if emitted {
        return None;
    }
    let json: Value = serde_json::from_str(data).ok()?;
    let kind = json["type"].as_str()?;
    if !matches!(kind, "error" | "response.failed") {
        return None;
    }
    let error = if kind == "response.failed" {
        json["response"]["error"]
            .as_object()
            .map(|_| &json["response"]["error"])
            .or_else(|| json["error"].as_object().map(|_| &json["error"]))
            .unwrap_or(&json)
    } else {
        json.get("error")
            .filter(|error| error.is_object())
            .unwrap_or(&json)
    };
    let code = error["code"]
        .as_str()
        .or_else(|| error["type"].as_str())
        .unwrap_or("");
    let message = error["message"].as_str().unwrap_or("Codex upstream error");
    let lowered = format!("{code} {message}").to_ascii_lowercase();
    let overloaded = lowered.contains("server_is_overloaded")
        || lowered.contains("service_unavailable_error")
        || lowered.contains("service_unavailable")
        || lowered.contains("model_at_capacity")
        || lowered.contains("selected model is at capacity")
        || lowered.contains("overloaded");
    let rate_limited = lowered.contains("rate_limit_error")
        || lowered.contains("rate_limit_exceeded")
        || lowered.contains("rate limit");
    if !overloaded && !rate_limited {
        return None;
    }
    let status = if rate_limited && !overloaded {
        429
    } else {
        503
    };
    Some(TurnError::Answered(Box::new(Answer {
        status,
        message: access.redact(message),
        kind: (!code.is_empty()).then(|| access.redact(code)),
        should_retry: Some("true".into()),
        gateway: Some(access.gateway().to_owned()),
        ..Answer::default()
    })))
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

pub(in crate::adapters::output) fn answered(
    response: Response,
    request_id: Option<String>,
    access: Access<'_>,
    model: &str,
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
    let limits = if answer.status == 429 {
        limits::Limits::observe(&response, access)
    } else {
        None
    };
    let error_json = response.header("x-error-json").map(str::to_owned);
    const CUT: u64 = 64 * 1024;
    let mut body = Vec::new();
    let mut reader = response.body();
    let _ = reader.by_ref().take(CUT).read_to_end(&mut body);
    let json = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if let Some(limits) = limits {
        // A refusal stays final when its body is longer than the cut: it is read on, up to
        // 1 MiB, for its kind alone. Every other reply keeps the cut body.
        let mut whole = Value::Null;
        if json.is_null() && body.len() as u64 == CUT {
            let _ = reader.take(15 * CUT).read_to_end(&mut body);
            whole = serde_json::from_slice(&body).unwrap_or(Value::Null);
        }
        let read = if whole.is_null() { &json } else { &whole };
        if limits.refusal(&read["error"], access, &mut answer) {
            return TurnError::Answered(Box::new(answer));
        }
    }
    let (kind, message) = error_details(&json);
    if matches!(access, Access::Codex(..)) && kind.as_deref() == Some("FreeTierError") {
        return failed(access.redact(&message));
    }
    answer.kind = kind.map(|value| access.redact(&value));
    answer.message = access.redact(&message);
    // A service restriction says so itself; it never reads as a refused account. Neither does
    // a typed denial, which is final as it stands.
    if matches!(access, Access::Codex(..)) {
        if super::super::catalog::zen_refusal(&json).is_none()
            && denial::typed(error_json.as_deref(), &json, access, model, &mut answer)
        {
            return TurnError::Answered(Box::new(answer));
        }
        if !answer.is_service_restriction() {
            let error = &json["error"];
            answer.account_refused = super::super::credentials::refused(
                answer.status,
                error["type"].as_str(),
                error["code"].as_str(),
            );
        }
    }
    if matches!(answer.status, 401 | 403)
        || answer.account_refused
        || answer.is_service_restriction()
    {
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
    let kind = super::super::catalog::zen_refusal(json).or_else(|| {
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
