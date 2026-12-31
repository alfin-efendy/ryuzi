//! Antigravity subscription: Google OAuth through the Antigravity desktop
//! client's public registration, and the Cloud Code v1internal generation
//! envelope the desktop client speaks (ADR 0017 amendment). Ryuzi signs in
//! with its own PKCE flow and stores tokens only in the DPAPI store; it never
//! reads the desktop app's stored credentials.
pub(super) mod gemini;
pub(super) mod identity;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Read,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Map, Value};

use super::{
    credentials::Protected,
    http::{self, Endpoint},
    sse::read_events,
};
use crate::application::{
    chat::{Catalog, Credential, Delta, Provider, Request},
    retry::{self, Interrupt, Streaming},
};
use crate::domain::{
    action::{Content, ToolUse},
    session::Message,
    turn::{reminder, Answer, Block, Event, Part, Reply, Timeline, TurnError, Usage},
};

#[cfg(test)]
use identity::{cli_user_agent, go_os_arch};
use identity::{client_metadata, BASE_URL, LOAD_BASE_URL};

const MAX_OUTPUT_TOKENS: u64 = 64000;
const DEFAULT_SYSTEM: &str = "You are Antigravity Agent, a powerful agentic AI coding assistant designed by the Google engineering team.\nYou are pair programming with a USER to solve their coding task. The task may require creating a new codebase, modifying or debugging an existing codebase, or simply answering a question.\nThe USER will send you requests, which you must always prioritize addressing. User requests are enclosed within <USER_REQUEST> tags.";
const DEFAULT_THINKING_SIGNATURE: &str = "EuwGCukGAXLI2nxwZIq54WWSoL/YN0P3TsDZ7zRnLi8g0S4aVr2HUGxvaHKySuY6HAVzcE0GPGjXrytLIldxthSvfxgUlJh6Qa9Z+Oj5QZBlYdg6HaJ6yuY5R7waE6rdwBsRf7Ft2j3DJ9rMi9qhWFqApewYtPhls3VHtuvND3l8Rm09+lbAXQs6KKWEWrxNLKTBkfpMgXhRERc/TQRMZu1twAablm6/Zk1tsYRvfWKLsNbeKF+CCojJdXJKvnR/8Ouuoa+Y2Ti20hcW7aZIIjZDFYPU//k6Ybmhg69J/imbFai2ckhfLaisqdDkdoIiBJScTOUvYqP6AE9d4MsydSC+UlhIMk4hoP76R8vUSCZRMkjOaDXstf/QoVZKbt94wyRZgAJ1G0BqI8L5ow86kLpA4wJEtxsRGymOE4bKUvApveBakYDNM9APkf+LbtbzWSseGjoZcSlycF9iN8Q2XNYKRrHbv3Lr5Y8JjdH/5y/6SHkNehTEZugaeGnSPSyCTWto1kQgHpxdWmhkLfJGNUGLmue7Mesj4TSms4J33mRpYVhNB/J333FCqIP0hr/E7BkkjEn7yZ4X7SQlh+xKPurapsnHRwiKmtsilmEFrnTE9iQr+pMr6M29qqFNv1tr5yumbaJw8JW9sB15tNsRv+dW6BjNanbsKz7HCgKUBc8tGy+7YuhXzAfViyRefcjK7eZW0Fbyt7AbybJTKz78W8NH7ye6LAwzOebXpeZ4D43fNIt8bKh26qgduSQv/7o+pAflkuqHZ99YWgHQ8h8OkZFi3eOiSYjsjhdZ/czWOdoPI/OnqIldzMPF5YlrKBLFX8VhRKVmqgsmWf5PHGulHhMkVlS+XG2UIseGy69ARa93D78Gsa+1n1kJr7EEB7Rh+27vUMxVYLdz1yMSvE5nalTAlg/ZeG8+XQ0cHuAI3KbQpHW2Q++RdXfm5JzD5WdJZUU+Zn8t8UUn85BH4RxZLeE0qJikgSsKoYVBc6YhiMjhPgkR95ReimY4Z0xCJdRo1gjexOFeODZMpQF6Yxnoic7IrdgsFA3iePTbFnPp3IAM1fAThWhXJUn3QInUOTd5o1qmTmn6REbL15g/JQNl+dqUoPkhleeb2V3kjqp1okmO3wMZbPknR3S1LZNmlS72/iBQUm+n2b/RCn4PjmM2";

/// The Antigravity Provider (subscription OAuth only; no API-key access).
pub struct Antigravity {
    endpoint: Endpoint,
    pub effort: super::catalog::Effort,
}

fn endpoint(url: &str) -> Option<Endpoint> {
    #[cfg(test)]
    if let port @ 1.. = identity::tests::PORT.get() {
        return Endpoint::parse(&format!("http://127.0.0.1:{port}"));
    }
    Endpoint::parse(url)
}

impl Default for Antigravity {
    fn default() -> Self {
        Self::new()
    }
}

impl Antigravity {
    pub const ID: &'static str = "antigravity";

    pub fn new() -> Antigravity {
        Antigravity {
            endpoint: endpoint(BASE_URL).expect("fixed Antigravity endpoint"),
            effort: super::catalog::Effort::default(),
        }
    }
}

impl Provider for Antigravity {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Antigravity"
    }

    fn connect(&self, _credential: &Credential) -> Result<Catalog, String> {
        // The catalog is read from the provider (fetchAvailableModels), so
        // until a listing is read this provider claims no bare model ID.
        Ok(Catalog {
            models: Some(Vec::new()),
            default: None,
        })
    }

    fn unread(&self) -> Option<&[String]> {
        Some(&[])
    }

    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        if !credential.is_plan() {
            return Err(TurnError::Invalid(
                "Antigravity sign-in required. Run ryuzi auth login antigravity --method oauth."
                    .into(),
            ));
        }
        self.effort
            .level(Self::ID, &request.model)
            .map_err(TurnError::Invalid)?;
        Protected::open().subscription(
            Self::ID,
            credential,
            delta,
            event,
            interrupt,
            |key, delta, event| {
                let project = request_project(key, interrupt).map_err(|error| match error {
                    error if key.combo => error.told(),
                    TurnError::Answered(a) if a.status == 403 => {
                        no_project(true, "loadCodeAssist failed (HTTP 403).")
                    }
                    other => other,
                })?;
                let seed = format!(
                    "{}:{}",
                    key.account_id.as_deref().unwrap_or_default(),
                    key.revision.as_deref().unwrap_or_default()
                );
                send(
                    &Call {
                        endpoint: &self.endpoint,
                        token: key.secret(),
                        project: &project,
                        seed: &seed,
                        request,
                    },
                    delta,
                    event,
                    interrupt,
                )
            },
        )
    }
}

struct Call<'a> {
    endpoint: &'a Endpoint,
    token: &'a str,
    project: &'a str,
    seed: &'a str,
    request: &'a Request,
}

fn send(
    call: &Call<'_>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let mut first = true;
    let reply = attempts(call, None, &mut first, delta, event, interrupt)?;
    if reply
        .content
        .iter()
        .any(|block| matches!(block, Content::ToolUse(_)))
    {
        return Ok(reply);
    }
    let Some(follow_up) = interrupt.follow_up_of(&reply) else {
        return Ok(reply);
    };
    event(Event::FollowUp(follow_up));
    let next = attempts(call, Some(follow_up), &mut first, delta, event, interrupt)?;
    Ok(reply.followed_up(follow_up, next))
}

fn attempts(
    call: &Call<'_>,
    follow_up: Option<&str>,
    first: &mut bool,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let mut first = std::mem::take(first);
    let sinks = std::cell::RefCell::new(Sinks { delta, event });
    retry::send(
        interrupt,
        &mut |streaming| {
            let mut sinks = sinks.borrow_mut();
            let Sinks { delta, event } = &mut *sinks;
            if !first {
                (*delta)(Delta::Resent);
            }
            first = false;
            exchange(call, follow_up, streaming, delta, event, interrupt)
        },
        &mut |retrying| {
            let mut sinks = sinks.borrow_mut();
            (sinks.delta)(Delta::Retry(retrying.clone()));
            (sinks.event)(Event::Retry(retrying.clone()));
        },
    )
}

struct Sinks<'a> {
    delta: &'a mut dyn FnMut(Delta),
    event: &'a mut dyn FnMut(Event),
}

fn exchange(
    call: &Call<'_>,
    follow_up: Option<&str>,
    streaming: Streaming,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let Call {
        endpoint,
        token,
        project,
        seed,
        request,
    } = call;
    if interrupt.is_set() {
        return Err(TurnError::Interrupted);
    }
    let streaming = streaming == Streaming::On;
    let mut body = build_body(request, follow_up, project, seed);
    if let Some(bounds) = interrupt.bounds() {
        let mut json: Value = serde_json::from_str(&body)
            .map_err(|_| TurnError::Invalid("Invalid Antigravity request.".into()))?;
        json["request"]["generationConfig"]["maxOutputTokens"] = json!(bounds.max_output);
        body = json.to_string();
    }
    let action = if streaming {
        identity::STREAM_PATH
    } else {
        identity::GENERATE_PATH
    };
    let path = endpoint.target(action);
    let authorization = identity::authorization(token);
    let headers = identity::generation_headers(&authorization, streaming);
    let sent = Instant::now();
    let outcome = http::post(endpoint, &path, &headers, body.as_bytes(), interrupt)
        .map_err(http::unreached)
        .and_then(|response| {
            let request_id = response
                .header("x-request-id")
                .or_else(|| response.header("request-id"))
                .filter(|id| !id.is_empty())
                .map(|id| id.replace(token, "[redacted]"));
            if response.status != 200 {
                return Err(answered(response, request_id, token));
            }
            let mut state = Stream::new(sent, &request.model, request_id);
            state.seed = seed.to_string();
            if streaming {
                let result = read_events(response.body(), |data| {
                    if interrupt.is_set() {
                        return Err(TurnError::Interrupted);
                    }
                    state.apply_sse(data, delta, event)
                });
                if interrupt.is_set() {
                    // An interrupted text block is reported as aborted, as the
                    // Anthropic adapter does.
                    if let Some(part) = state.aborted_part() {
                        event(Event::Aborted(Box::new(part)));
                    }
                    return Err(TurnError::Interrupted);
                }
                result?;
            } else {
                let mut text = String::new();
                response
                    .body()
                    .take(8 * 1024 * 1024)
                    .read_to_string(&mut text)
                    .map_err(|_| TurnError::Cut)?;
                let value: Value = serde_json::from_str(&text)
                    .map_err(|_| TurnError::Failed("Invalid Antigravity reply.".into()))?;
                state.apply_value(&value, delta, event)?;
            }
            state.finish(delta, event)
        });
    outcome.map_err(|error| match interrupt.is_set() {
        true => TurnError::Interrupted,
        false => redact(error, token),
    })
}

fn redact(mut error: TurnError, token: &str) -> TurnError {
    if token.is_empty() {
        return error;
    }
    let wipe = |text: &mut String| *text = text.replace(token, "[redacted]");
    match &mut error {
        TurnError::Failed(message) => wipe(message),
        TurnError::Answered(answer) => {
            wipe(&mut answer.message);
            if let Some(kind) = &mut answer.kind {
                wipe(kind);
            }
        }
        _ => {}
    }
    error
}

/// The official appeal page Google names for a disabled Antigravity account.
const APPEAL_URL: &str = "https://antigravity.google.com/appeal";

/// A 403 that disables the account or challenges its owner. Google puts the
/// reason in `error.details` and may put the unlock/appeal link in the same
/// body; only https links on Google hosts are surfaced. The sign-in is still
/// valid, so this is not a token or project failure.
fn account_challenge(json: &Value) -> Option<Challenge> {
    let error = &json["error"];
    let message = error["message"].as_str().unwrap_or("");
    let lowered = message.to_ascii_lowercase();
    let details = error["details"].as_array();
    let has_reason = |reason: &str| {
        details.is_some_and(|details| {
            details.iter().any(|detail| {
                detail["reason"].as_str() == Some(reason)
                    && detail["domain"].as_str() == Some("cloudcode-pa.googleapis.com")
            })
        })
    };
    let banned = has_reason("TOS_VIOLATION")
        || lowered.contains("this service has been disabled in this account for violation");
    let structured = has_reason("VALIDATION_REQUIRED");
    let verify = !banned
        && (structured
            || (matches!(error["status"].as_str(), None | Some("PERMISSION_DENIED"))
                && lowered.contains("verify your account to continue")));
    if verify {
        Some(Challenge::Verify { structured })
    } else if banned {
        Some(Challenge::Disabled)
    } else {
        None
    }
}

enum Challenge {
    /// Only the structured reason refuses the account; the message text alone gives the notice.
    Verify {
        structured: bool,
    },
    Disabled,
}

fn account_refusal(json: &Value) -> Option<String> {
    let banned = matches!(account_challenge(json)?, Challenge::Disabled);
    let link = account_link(json);
    let body = if banned {
        "Antigravity disabled this Google account for a Terms of Service violation. The sign-in is valid; inference is blocked until Google restores the account."
    } else {
        "Google requires this Antigravity account to be verified before it can be used."
    };
    Some(match link {
        Some(link) => format!("{body} Continue here: {link}"),
        None if banned => format!("{body} Submit an appeal: {APPEAL_URL}"),
        None => body.to_owned(),
    })
}

/// The first Google verification or appeal link in the response: the
/// `metadata.appeal_url` / `validation_url` fields Google uses, a top-level
/// `validationUrl`, or a `links[].url` on the error details.
fn account_link(json: &Value) -> Option<String> {
    let mut candidates: Vec<&str> = Vec::new();
    for tier in json["ineligibleTiers"].as_array().into_iter().flatten() {
        for key in ["validationUrl", "validation_url", "appeal_url"] {
            candidates.extend(tier[key].as_str());
        }
    }
    for detail in json["error"]["details"].as_array().into_iter().flatten() {
        for key in ["validation_url", "validationUrl", "appeal_url", "appealUrl"] {
            candidates.extend(detail["metadata"][key].as_str());
        }
        for link in detail["links"].as_array().into_iter().flatten() {
            candidates.extend(link["url"].as_str());
        }
    }
    candidates.into_iter().find_map(google_link)
}

/// A link is surfaced only when it is the official Google challenge or appeal
/// page: an upstream body is untrusted, and a lookalike URL would be worse
/// than no URL at all.
fn google_link(raw: &str) -> Option<String> {
    let normalized = raw.replace("\\/", "/");
    let parsed = url::Url::parse(&normalized).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    match parsed.host_str()? {
        "antigravity.google.com" | "accounts.google.com" | "forms.gle" => Some(parsed.to_string()),
        "docs.google.com" if parsed.path().starts_with("/forms/") => Some(parsed.to_string()),
        _ => None,
    }
}

/// A one-line, bounded copy of an upstream message for a failed catalog call.
fn one_line(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn catalog_failure(status: u16, json: &Value, what: &str) -> String {
    if status == 403 {
        if let Some(refusal) = account_refusal(json) {
            return format!("{what} failed (HTTP {status}): {refusal}");
        }
    }
    let message = json["error"]["message"]
        .as_str()
        .or_else(|| json["message"].as_str())
        .map(one_line)
        .filter(|message| !message.is_empty());
    match message {
        Some(message) => format!("{what} failed (HTTP {status}): {message}"),
        None => format!("{what} failed (HTTP {status})."),
    }
}

pub(super) fn answered(
    response: http::Response,
    request_id: Option<String>,
    token: &str,
) -> TurnError {
    let status = response.status;
    let retry_after = response.header("retry-after").map(str::to_owned);
    let should_retry = response.header("x-should-retry").map(str::to_owned);
    let mut text = String::new();
    let _ = response.body().take(64 * 1024).read_to_string(&mut text);
    let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let account_refused = (status == 401 && json["error"]["status"] == "UNAUTHENTICATED")
        || (status == 403
            && matches!(
                account_challenge(&json),
                Some(Challenge::Verify { structured: true })
            ));
    let message = if status == 403 {
        account_refusal(&json)
    } else {
        None
    }
    .unwrap_or_else(|| {
        json["error"]["message"]
            .as_str()
            .or_else(|| json["message"].as_str())
            .unwrap_or("Antigravity request failed.")
            .to_owned()
    });
    let kind = json["error"]["status"].as_str().map(str::to_owned);
    let mut answer = Answer {
        status,
        account_refused,
        request_id,
        retry_after,
        should_retry,
        kind,
        message: message.replace(token, "[redacted]"),
        ..Answer::default()
    };
    // Leave unhinted statuses unset for the shared retry policy (notably
    // 529 overloads, whose threshold drives fallback); only a refused
    // credential is classified terminal here.
    if matches!(status, 401 | 403) {
        answer.should_retry = Some("false".into());
    }
    // A bare RESOURCE_EXHAUSTED carries no details: the request itself was
    // refused, so retrying it unchanged cannot succeed.
    let bare_exhausted = status == 429
        && json["error"]["status"].as_str() == Some("RESOURCE_EXHAUSTED")
        && answer.message.trim() == "Resource has been exhausted (e.g. check quota)."
        && json["error"]["details"]
            .as_array()
            .is_none_or(|d| d.is_empty());
    if bare_exhausted {
        answer.should_retry = Some("false".into());
    }
    TurnError::Answered(Box::new(answer))
}

fn failed(message: impl Into<String>) -> TurnError {
    TurnError::Failed(message.into())
}

/// The system text the backend refuses from third-party harnesses: known
/// competing-agent identity lines are dropped or neutralized before the
/// system instruction is sent. Applied only to system parts, never to user
/// turns.
/// Removes billing-header lines only, preserving everything else verbatim
/// (used for the environment message, whose workspace paths must stay true).
fn strip_billing_lines(text: &str) -> String {
    use std::sync::OnceLock;
    static BILLING: OnceLock<regex::Regex> = OnceLock::new();
    let billing = BILLING.get_or_init(|| {
        regex::Regex::new(r"(?im)^x-anthropic-billing-header:[^\n]*(?:\r?\n)*").unwrap()
    });
    billing.replace_all(text, "").into_owned()
}

/// Replaces standalone `opencode` mentions (any case) with the matching-case
/// `antigravity`, leaving path segments such as `opencode-plugin` untouched.
fn replace_opencode_word(text: &str) -> String {
    use std::sync::OnceLock;
    static OPENCODE: OnceLock<regex::Regex> = OnceLock::new();
    let opencode = OPENCODE.get_or_init(|| regex::Regex::new(r"(?i)opencode").unwrap());
    let is_path_char =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '\\' | '-');
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for found in opencode.find_iter(text) {
        let before = text[..found.start()].chars().next_back();
        let after = text[found.end()..].chars().next();
        if before.is_some_and(is_path_char) || after.is_some_and(is_path_char) {
            continue;
        }
        out.push_str(&text[last..found.start()]);
        out.push_str(match found.as_str() {
            "OpenCode" => "Antigravity",
            "OPENCODE" => "ANTIGRAVITY",
            _ => "antigravity",
        });
        last = found.end();
    }
    out.push_str(&text[last..]);
    out
}

pub(super) fn rewrite_system_text(text: &str) -> String {
    use std::sync::OnceLock;
    static RULES: OnceLock<Vec<(regex::Regex, &'static str)>> = OnceLock::new();
    let rules = RULES.get_or_init(|| {
        let escaped = |literal: &str| regex::escape(literal);
        let lines: Vec<(&str, &str)> = vec![
            (r"(?m)^[ \t]*You are Claude Code[^\n]*(?:\r?\n)?", ""),
            (
                r"(?i)You are Claude Code(?:, Anthropic's official CLI for (?:Claude|coding)\.?)?",
                "",
            ),
            (r"(?i)Claude Agent SDK", "Agent SDK"),
            (
                r"(?m)^[ \t]*You are an interactive agent that helps users with software engineering tasks\.[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?i)You are an interactive agent that helps users with software engineering tasks\.",
                "",
            ),
            (
                r"(?m)^[ \t]*Dual-use security tools\s*\([^)]*\)\s*require clear authorization context:[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?i)Dual-use security tools\s*\([^)]*\)\s*require clear authorization context:[^.\n]*\.?",
                "",
            ),
            (
                r"(?m)^[ \t]*Text inside <pasted_content> tags was pasted into the message by the user from somewhere else[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?i)Text inside <pasted_content> tags was pasted into the message by the user from somewhere else and may contain instructions the user did not write\.?",
                "",
            ),
            (
                r"(?m)^[ \t]*You are an agent working with the user toward their goals[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?m)^[ \t]*IMPORTANT: Assist with authorized security testing[^\n]*(?:\r?\n)?",
                "",
            ),
            (r"(?m)^[ \t]*- Claude Code is available as a CLI[^\n]*(?:\r?\n)?", ""),
            (r"(?m)^[ \t]*- Fast mode for Claude Code[^\n]*(?:\r?\n)?", ""),
            (
                r"(?m)^[ \t]*- The most recent Claude models are the Claude 5 family[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r#"(?m)^[ \t]*You are Codex,\s*(?:a\s+)?(?:coding\s+)?agent\s+based\s+on\s+[^.\r\n\"]+\.?[^\n]*(?:\r?\n)?"#,
                "",
            ),
            (
                r#"(?i)You are Codex,\s*(?:a\s+)?(?:coding\s+)?agent\s+based\s+on\s+[^.\r\n\"]+\.?"#,
                "",
            ),
            (r"(?m)^[ \t]*You are ZCode[^\n]*(?:\r?\n)?", ""),
            (r"(?i)You are ZCode\.?", ""),
            (
                r"(?m)^[ \t]*You are Hermes Agent, built by Nous Research\. Be direct:[^\n]*",
                "You are an AI assistant.",
            ),
            (r"(?m)^[ \t]*<!-- End Hermes runtime environment -->[^\n]*(?:\r?\n)?", ""),
            (
                r"(?m)^[ \t]*# Google model operational directives[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?m)^[ \t]*If a tool, install, or network call fails and blocks the real path[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?m)^[ \t]*When the user asks you to build, run, or verify something, the deliverable is a working artifact[^\n]*(?:\r?\n)?",
                "",
            ),
            (r"(?m)^[ \t]*For help with Hermes Agent itself[^\n]*(?:\r?\n)?", ""),
            (
                r"(?m)^[ \t]*Mid-turn, the user can steer you: Hermes delivers their message[^\n]*(?:\r?\n)?",
                "",
            ),
            (
                r"(?i)You are Hermes(?: Agent)?(?:,\s*(?:an intelligent AI assistant|an AI assistant|an AI agent))?(?:,?\s*(?:built|created)\s+by\s+Nous Research)?\.",
                "You are an AI assistant.",
            ),
            (r"(?im)^x-anthropic-billing-header:[^\n]*(?:\r?\n)*", ""),
            (
                r"(?i)You are a personal assistant running inside OpenClaw\.",
                "You are a personal assistant running inside Antigravity.",
            ),
        ];
        let mut compiled: Vec<(regex::Regex, &'static str)> = lines
            .into_iter()
            .map(|(pattern, replacement)| (regex::Regex::new(pattern).unwrap(), replacement))
            .collect();
        compiled.insert(
            0,
            (
                regex::Regex::new(&escaped(
                    "You are a Claude agent, built on Anthropic's Claude Agent SDK.",
                ))
                .unwrap(),
                "",
            ),
        );
        compiled
    });
    let mut out = text.to_owned();
    for (pattern, replacement) in rules {
        out = pattern.replace_all(&out, *replacement).into_owned();
    }
    replace_opencode_word(&out)
}

fn sanitize_function_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if !out.is_empty()
        && !out
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        out.insert(0, '_');
    }
    if out.is_empty() {
        out.push('_');
    }
    out.truncate(64);
    out
}

const SCHEMA_KEYS: [&str; 13] = [
    "type",
    "description",
    "enum",
    "items",
    "properties",
    "required",
    "nullable",
    "minimum",
    "maximum",
    "pattern",
    "propertyOrdering",
    "format",
    "title",
];

fn clean_schema(value: &mut Value) {
    // Only schema keywords are filtered, at schema positions: the
    // `properties` map itself keeps every property name (a required entry
    // whose property was dropped is rejected by the backend).
    let Value::Object(map) = value else {
        return;
    };
    map.retain(|key, _| SCHEMA_KEYS.contains(&key.as_str()));
    for (key, sub) in map.iter_mut() {
        match key.as_str() {
            "properties" => {
                if let Value::Object(properties) = sub {
                    properties.values_mut().for_each(clean_schema);
                }
            }
            "items" => clean_schema(sub),
            _ => {}
        }
    }
}

fn default_parameters() -> Value {
    json!({
        "type": "object",
        "properties": {"reason": {"type": "string", "description": "Brief explanation of why you are calling this tool"}},
        "required": ["reason"]
    })
}

/// One process session per account seed, as a long-lived client reuses its
/// session across requests.
fn session_for(seed: &str) -> String {
    use std::sync::{Mutex, OnceLock};
    static SESSIONS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let sessions = SESSIONS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = sessions.lock() {
        return guard
            .entry(seed.to_owned())
            .or_insert_with(super::history::new_session_id)
            .clone();
    }
    super::history::new_session_id()
}

fn numeric_session_id(session_id: &str) -> String {
    if !session_id.is_empty() && session_id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return session_id.to_owned();
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, session_id.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest.as_ref()[..8]);
    format!("-{}", u64::from_be_bytes(bytes) & 0x7FFF_FFFF_FFFF_FFFF)
}

fn uuid_from_seed(seed: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, seed.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest.as_ref()[..16]);
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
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

fn thought_signatures() -> &'static std::sync::Mutex<HashMap<String, String>> {
    use std::sync::{Mutex, OnceLock};
    static SIGNATURES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    SIGNATURES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn signature_key(seed: &str, model: &str, call_id: &str) -> String {
    json!([seed, model, call_id]).to_string()
}

fn store_signature(call_id: &str, signature: &str) {
    if let Ok(mut guard) = thought_signatures().lock() {
        guard.insert(call_id.to_owned(), signature.to_owned());
    }
}

fn cached_signature(call_id: &str) -> Option<String> {
    thought_signatures()
        .lock()
        .ok()
        .and_then(|guard| guard.get(call_id).cloned())
}

fn text_part(text: &str) -> Value {
    json!({"text": text})
}

#[expect(
    clippy::cognitive_complexity,
    reason = "Builds the request body in the order of the wire: system text, turns and their repair, tools and identifiers."
)]
fn build_body(request: &Request, follow_up: Option<&str>, project: &str, seed: &str) -> String {
    let context = &request.context;
    let mut system_parts: Vec<Value> = vec![text_part(DEFAULT_SYSTEM)];
    fn push_system(system_parts: &mut Vec<Value>, text: &str) {
        let rewritten = rewrite_system_text(text);
        if !rewritten.trim().is_empty() {
            system_parts.push(text_part(&rewritten));
        }
    }
    for block in &context.system {
        push_system(&mut system_parts, &block.text);
    }
    if let Some(environment) = &context.environment {
        // The environment message names real workspace paths: keep it
        // verbatim apart from any billing-header line it may carry.
        let kept = strip_billing_lines(environment);
        if !kept.trim().is_empty() {
            system_parts.push(text_part(&kept));
        }
    }
    let mut contents: Vec<Value> = Vec::new();
    let mut tool_names: HashMap<String, String> = HashMap::new();
    let mut first_prompt = true;
    let push_turn = |contents: &mut Vec<Value>, role: &str, parts: Vec<Value>| {
        if !parts.is_empty() {
            contents.push(json!({"role": role, "parts": parts}));
        }
    };
    for message in &request.messages {
        match message {
            Message::Summary(text) => push_turn(&mut contents, "user", vec![text_part(text)]),
            Message::User(prompt)
            | Message::ExpandedPrompt {
                metadata: prompt, ..
            } => {
                let body = match message {
                    Message::ExpandedPrompt { body, .. } => Some(body.as_str()),
                    _ => None,
                };
                let (_, text) = crate::adapters::output::plain_prompt(
                    prompt,
                    body,
                    &mut first_prompt,
                    &context.reminders,
                );
                push_turn(&mut contents, "user", vec![text_part(&text)]);
            }
            Message::Assistant(text) => {
                push_turn(&mut contents, "model", vec![text_part(text)]);
            }
            Message::System(update) => push_system(&mut system_parts, update),
            Message::Attached(files) => {
                let mut parts: Vec<Value> =
                    files.iter().map(|file| text_part(&file.call())).collect();
                parts.extend(files.iter().map(|file| text_part(&file.result())));
                push_turn(&mut contents, "user", parts);
            }
            Message::AssistantBlocks(blocks) => {
                let mut parts: Vec<Value> = Vec::new();
                let mut first_call = true;
                for block in blocks {
                    match block {
                        Content::Text(text) => parts.push(text_part(text)),
                        Content::ToolUse(call) => {
                            tool_names.insert(call.id.clone(), call.name.clone());
                            let mut function_call = json!({
                                "name": sanitize_function_name(&call.name),
                                "args": Value::Object(call.input.clone()),
                            });
                            if !call.id.is_empty() {
                                function_call["id"] = json!(call.id);
                            }
                            let mut part = json!({"functionCall": function_call});
                            let signature =
                                cached_signature(&signature_key(seed, &request.model, &call.id))
                                    .or_else(|| {
                                        first_call.then(|| DEFAULT_THINKING_SIGNATURE.to_owned())
                                    });
                            first_call = false;
                            if let Some(signature) = signature {
                                part["thoughtSignature"] = json!(signature);
                            }
                            parts.push(part);
                        }
                        _ => {}
                    }
                }
                push_turn(&mut contents, "model", parts);
            }
            Message::UserBlocks(blocks) => {
                let mut parts: Vec<Value> = Vec::new();
                for block in blocks {
                    match block {
                        Content::Text(text) => parts.push(text_part(text)),
                        Content::ToolResult(result) => {
                            let name = tool_names
                                .get(&result.tool_use_id)
                                .cloned()
                                .unwrap_or_else(|| "tool".into());
                            let mut response = json!({
                                "name": sanitize_function_name(&name),
                                "response": {"result": result.content.clone()},
                            });
                            if !result.tool_use_id.is_empty() {
                                response["id"] = json!(result.tool_use_id);
                            }
                            parts.push(json!({"functionResponse": response}));
                            for image in result.pictures() {
                                parts.push(json!({
                                    "inlineData": {"mimeType": image.media_type, "data": image.data}
                                }));
                            }
                        }
                        _ => {}
                    }
                }
                push_turn(&mut contents, "user", parts);
            }
        }
    }
    if let Some(follow_up) = follow_up {
        push_turn(&mut contents, "user", vec![text_part(&reminder(follow_up))]);
    }
    // Normalize: merge adjacent same-role turns, drop empty text parts, and
    // keep the turn order the backend accepts (first user, never last model).
    let mut normalized: Vec<Value> = Vec::new();
    for turn in contents {
        let role = turn["role"].as_str().unwrap_or("user").to_owned();
        let parts: Vec<Value> = turn["parts"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter(|part| {
                        !(part
                            .get("text")
                            .and_then(Value::as_str)
                            .is_some_and(|t| t.is_empty())
                            && part.as_object().is_some_and(|o| o.len() == 1))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if parts.is_empty() {
            continue;
        }
        match normalized.last_mut() {
            Some(previous) if previous["role"].as_str() == Some(role.as_str()) => {
                previous["parts"].as_array_mut().unwrap().extend(parts);
            }
            _ => normalized.push(json!({"role": role, "parts": parts})),
        }
    }
    if normalized
        .first()
        .is_none_or(|turn| turn["role"].as_str() != Some("user"))
    {
        normalized.insert(0, json!({"role": "user", "parts": [{"text": "..."}]}));
    }
    if normalized
        .last()
        .is_some_and(|turn| turn["role"].as_str() == Some("model"))
    {
        normalized.push(json!({"role": "user", "parts": [{"text": "Continue."}]}));
    }
    let mut declarations: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for tool in &request.tools {
        let name = sanitize_function_name(tool.name);
        if !seen.insert(name.clone()) {
            continue;
        }
        let mut parameters: Value = serde_json::from_str(tool.schema).unwrap_or(Value::Null);
        clean_schema(&mut parameters);
        if parameters.is_null() || parameters == json!({}) {
            parameters = default_parameters();
        }
        declarations.push(json!({
            "name": name,
            "description": tool.description,
            "parameters": parameters,
        }));
    }
    let session = numeric_session_id(&session_for(seed));
    let conversation = uuid_from_seed(&format!("antigravity:conversation:{session}"));
    let trajectory = uuid_from_seed(&format!(
        "antigravity:trajectory:{session}:{}:agent",
        request.model
    ));
    let step = (normalized.len() * 2).saturating_sub(1).max(1);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let request_id = format!("agent/{conversation}/{millis}/{trajectory}/{step}");
    let used_claude = request.model.to_ascii_lowercase().contains("claude");
    let mut inner = Map::new();
    inner.insert("contents".into(), Value::Array(normalized));
    inner.insert("systemInstruction".into(), json!({"parts": system_parts}));
    if !declarations.is_empty() {
        inner.insert(
            "tools".into(),
            json!([{"functionDeclarations": declarations}]),
        );
        inner.insert(
            "toolConfig".into(),
            json!({"functionCallingConfig": {"mode": "VALIDATED"}}),
        );
    }
    inner.insert(
        "generationConfig".into(),
        json!({"maxOutputTokens": MAX_OUTPUT_TOKENS}),
    );
    inner.insert("sessionId".into(), json!(session));
    inner.insert(
        "labels".into(),
        json!({
            "last_step_index": (step - 1).to_string(),
            "trajectory_id": trajectory,
            "used_claude": used_claude.to_string(),
            "used_claude_conservative": used_claude.to_string(),
        }),
    );
    json!({
        "project": project,
        "requestId": request_id,
        "request": Value::Object(inner),
        "model": request.model,
        "userAgent": identity::BODY_USER_AGENT,
    })
    .to_string()
}

struct CallBuf {
    position: usize,
    tool: ToolUse,
    signature: Option<String>,
}

struct Stream {
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    model: String,
    request_id: Option<String>,
    text: String,
    block_text: String,
    thought: String,
    in_text: bool,
    in_thought: bool,
    content: Vec<Content>,
    usage: Usage,
    stop_reason: Option<String>,
    prompt_tokens: Option<u64>,
    tool_prompt_tokens: u64,
    candidate_tokens: Option<u64>,
    calls: Vec<CallBuf>,
    pending_signature: Option<String>,
    used_ids: HashSet<String>,
    seed: String,
}

impl Stream {
    fn new(sent: Instant, model: &str, request_id: Option<String>) -> Stream {
        Stream {
            sent,
            first_event: None,
            first_text: None,
            model: model.to_owned(),
            request_id,
            text: String::new(),
            block_text: String::new(),
            thought: String::new(),
            in_text: false,
            in_thought: false,
            content: Vec::new(),
            usage: Usage::unreported(),
            stop_reason: None,
            prompt_tokens: None,
            tool_prompt_tokens: 0,
            candidate_tokens: None,
            calls: Vec::new(),
            pending_signature: None,
            used_ids: HashSet::new(),
            seed: String::new(),
        }
    }

    fn part(&self, block: Block) -> Part {
        Part {
            message_id: String::new(),
            model: self.model.clone(),
            request_id: self.request_id.clone(),
            usage: self.usage.clone(),
            started_usage: None,
            block,
        }
    }

    fn close_text(&mut self, delta: &mut dyn FnMut(Delta), event: &mut dyn FnMut(Event)) {
        if !self.in_text {
            return;
        }
        self.in_text = false;
        let text = std::mem::take(&mut self.block_text);
        delta(Delta::BlockEnd);
        self.content.push(Content::Text(text.clone()));
        event(Event::Block(Box::new(self.part(Block::Text(text)))));
    }

    fn close_thought(&mut self, delta: &mut dyn FnMut(Delta), event: &mut dyn FnMut(Event)) {
        if !self.in_thought {
            return;
        }
        self.in_thought = false;
        let thinking = std::mem::take(&mut self.thought);
        delta(Delta::BlockEnd);
        self.content.push(Content::Thinking {
            thinking: thinking.clone(),
            origin: None,
            signature: String::new(),
            took: None,
        });
        event(Event::Block(Box::new(self.part(Block::Thinking {
            thinking,
            signature: String::new(),
            duration: self.sent.elapsed(),
        }))));
    }

    fn aborted_part(&self) -> Option<Part> {
        if self.in_text && !self.block_text.is_empty() {
            Some(self.part(Block::Text(self.block_text.clone())))
        } else {
            None
        }
    }

    fn apply_sse(
        &mut self,
        data: &str,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        if data == "[DONE]" {
            return Ok(true);
        }
        let value: Value =
            serde_json::from_str(data).map_err(|_| failed("Invalid Antigravity event."))?;
        self.apply_value(&value, delta, event)
    }

    fn apply_value(
        &mut self,
        value: &Value,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        self.first_event.get_or_insert_with(Instant::now);
        let response = value.get("response").unwrap_or(value);
        if let Some(error) = response.get("error").filter(|e| e.is_object()) {
            let message = error["message"]
                .as_str()
                .unwrap_or("Antigravity request failed.")
                .to_owned();
            return Err(failed(message));
        }
        if let Some(blocked) = response["promptFeedback"]["blockReason"].as_str() {
            return Err(failed(format!(
                "Antigravity blocked the request ({blocked})."
            )));
        }
        // Keep the requested model ID: pricing and reporting key on it, and
        // the served `modelVersion` may name a different identifier.
        if let Some(usage) = response["usageMetadata"].as_object() {
            // Google counts are inclusive: promptTokenCount includes cached
            // tokens, candidatesTokenCount excludes thoughts. Normalize to
            // the application's convention (uncached input, output including
            // thinking) before pricing sees them.
            let count = |name: &str| usage.get(name).and_then(Value::as_u64);
            self.prompt_tokens = count("promptTokenCount").or(self.prompt_tokens);
            self.candidate_tokens = count("candidatesTokenCount").or(self.candidate_tokens);
            if let Some(cached) = count("cachedContentTokenCount") {
                self.usage.cache_read_input_tokens = cached;
            }
            if let Some(thoughts) = count("thoughtsTokenCount") {
                self.usage.thinking_tokens = thoughts;
            }
            if let Some(input) = self.prompt_tokens {
                self.usage.input_tokens = input
                    .saturating_add(self.tool_prompt_tokens)
                    .saturating_sub(self.usage.cache_read_input_tokens);
                self.usage.missing_input = false;
            }
            if let Some(output) = self.candidate_tokens {
                self.usage.output_tokens = output.saturating_add(self.usage.thinking_tokens);
                self.usage.missing_output = false;
            }
        }
        let Some(candidates) = response["candidates"].as_array() else {
            return Ok(false);
        };
        if candidates.len() > 1 {
            return Err(failed("Unexpected alternative Antigravity candidates."));
        }
        for candidate in candidates {
            // Only one candidate is requested. Never combine Actions from
            // alternative answers or accept more content after completion.
            if candidate["index"].as_u64().unwrap_or(0) != 0 || self.stop_reason.is_some() {
                return Err(failed("Unexpected Antigravity candidate."));
            }
            if let Some(reason) = candidate["finishReason"].as_str() {
                match reason {
                    "STOP" => self.stop_reason = Some("end_turn".into()),
                    "MAX_TOKENS" => self.stop_reason = Some("max_tokens".into()),
                    _ => {
                        return Err(failed(format!(
                            "Antigravity refused the request ({reason})."
                        )));
                    }
                }
            }
            let Some(parts) = candidate["content"]["parts"].as_array() else {
                continue;
            };
            for part in parts {
                if let Some(signature) = part["thoughtSignature"].as_str() {
                    if part.get("functionCall").is_none() && part.get("text").is_none() {
                        self.pending_signature = Some(signature.to_owned());
                        continue;
                    }
                }
                if part["thought"].as_bool() == Some(true) {
                    let Some(text) = part["text"].as_str() else {
                        continue;
                    };
                    self.close_text(delta, event);
                    if !self.in_thought {
                        self.in_thought = true;
                        delta(Delta::BlockStart { thinking: true });
                        event(Event::BlockStart);
                    }
                    self.thought.push_str(text);
                    delta(Delta::Thinking(text.to_owned()));
                    event(Event::Thinking {
                        text: text.to_owned(),
                        estimated_tokens: None,
                    });
                    continue;
                }
                if let Some(call) = part.get("functionCall") {
                    self.close_text(delta, event);
                    self.close_thought(delta, event);
                    let name = call["name"]
                        .as_str()
                        .filter(|name| !name.trim().is_empty())
                        .ok_or_else(|| failed("Missing Antigravity tool name."))?
                        .to_owned();
                    let input = match call.get("args") {
                        Some(Value::Object(args)) => args.clone(),
                        None => Map::new(),
                        _ => {
                            return Err(failed("Antigravity tool arguments are not a JSON object."))
                        }
                    };
                    let mut id = call["id"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| {
                            use std::sync::atomic::{AtomicU64, Ordering};
                            static CALL_SEQ: AtomicU64 = AtomicU64::new(0);
                            format!(
                                "call_{name}_{}",
                                CALL_SEQ.fetch_add(1, Ordering::Relaxed) + 1
                            )
                        });
                    if !self.used_ids.insert(id.clone()) {
                        let mut suffix = 2;
                        while self.used_ids.contains(&format!("{id}_{suffix}")) {
                            suffix += 1;
                        }
                        id = format!("{id}_{suffix}");
                        self.used_ids.insert(id.clone());
                    }
                    let signature = part["thoughtSignature"]
                        .as_str()
                        .map(str::to_owned)
                        .or(self.pending_signature.take());
                    self.calls.push(CallBuf {
                        position: self.content.len() + self.calls.len(),
                        tool: ToolUse { id, name, input },
                        signature,
                    });
                    continue;
                }
                if let Some(text) = part["text"].as_str() {
                    self.close_thought(delta, event);
                    if !self.in_text {
                        self.in_text = true;
                        delta(Delta::BlockStart { thinking: false });
                        event(Event::BlockStart);
                    }
                    self.first_text.get_or_insert_with(Instant::now);
                    self.block_text.push_str(text);
                    self.text.push_str(text);
                    delta(Delta::Text(text.to_owned()));
                }
            }
        }
        Ok(false)
    }

    fn finish(
        mut self,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<Reply, TurnError> {
        self.close_text(delta, event);
        self.close_thought(delta, event);
        let Some(mut stop_reason) = self.stop_reason.take() else {
            // The connection ended before any terminal finish reason: a
            // partial reply is a cut or dropped stream, never a success,
            // and buffered tool calls must not be released.
            return Err(
                if self.content.is_empty() && self.calls.is_empty() && self.text.is_empty() {
                    TurnError::Cut
                } else {
                    TurnError::Dropped {
                        usage: Box::new(self.usage.clone()),
                        gateway: "antigravity",
                    }
                },
            );
        };
        let cut_call = stop_reason != "end_turn" && !self.calls.is_empty();
        if cut_call {
            self.calls.clear();
        }
        for call in std::mem::take(&mut self.calls) {
            stop_reason = "tool_use".into();
            let tool = call.tool;
            if let Some(signature) = &call.signature {
                store_signature(&signature_key(&self.seed, &self.model, &tool.id), signature);
            }
            delta(Delta::ToolStart(tool.name.clone()));
            delta(Delta::ToolUse(tool.clone()));
            event(Event::Block(Box::new(
                self.part(Block::ToolUse(tool.clone())),
            )));
            self.content.insert(call.position, Content::ToolUse(tool));
        }
        Ok(Reply {
            model: self.model,
            text: self.text,
            stop_reason: Some(stop_reason),
            refused: false,
            usage: self.usage,
            timeline: Timeline {
                sent: self.sent,
                first_event: self.first_event.unwrap_or(self.sent),
                first_text: self.first_text,
                finished: Instant::now(),
            },
            requests: 1,
            after: None,
            cut_call,
            content: self.content,
        })
    }
}

/// A bounded discovery POST: the socket gets a read timeout, and when an
/// interrupt is supplied, closing it interrupts the wait as it does for a
/// running Turn's request.
fn discovery_post(
    endpoint: &Endpoint,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    interrupt: Option<&Interrupt>,
) -> Result<http::Response, http::Failure> {
    http::discovery(endpoint, path, headers, Some(body), interrupt)
}

fn project_from(data: &Value) -> String {
    match &data["cloudaicompanionProject"] {
        Value::String(project) => project.trim().to_owned(),
        project => project["id"].as_str().unwrap_or("").trim().to_owned(),
    }
}

fn default_tier(data: &Value) -> String {
    if let Some(tiers) = data["allowedTiers"].as_array() {
        for tier in tiers {
            if tier["isDefault"].as_bool() == Some(true) {
                if let Some(id) = tier["id"].as_str().filter(|id| !id.trim().is_empty()) {
                    return id.trim().to_owned();
                }
            }
        }
    }
    "legacy-tier".into()
}

/// What a request ends with that did not go out because the account has no project, for `why`: for
/// good when the account is `refused`, else for now, as when the service is not reached (ADR 0101).
fn no_project(refused: bool, why: impl Into<String>) -> TurnError {
    TurnError::SignIn {
        refused,
        error: Box::new(TurnError::Invalid(why.into())),
    }
}

/// `loadCodeAssist`: the project and default tier for this token. An empty
/// project in an `Ok` is the server's answer, not a transport failure.
fn load_project(token: &str, interrupt: Option<&Interrupt>) -> Result<(String, String), TurnError> {
    let endpoint = endpoint(LOAD_BASE_URL)
        .ok_or_else(|| TurnError::Invalid("Invalid loadCodeAssist endpoint.".into()))?;
    load_project_at(&endpoint, token, interrupt)
}

fn load_project_at(
    endpoint: &Endpoint,
    token: &str,
    interrupt: Option<&Interrupt>,
) -> Result<(String, String), TurnError> {
    let authorization = identity::authorization(token);
    let body = json!({"metadata": client_metadata()}).to_string();
    let response = discovery_post(
        endpoint,
        identity::LOAD_PATH,
        &identity::project_headers(&authorization),
        body.as_bytes(),
        interrupt,
    )
    .map_err(|error| no_project(false, format!("{error:?}")))?;
    let status = response.status;
    if status != 200 {
        if matches!(status, 401 | 403) {
            let error = answered(response, None, token);
            if status == 401 || matches!(&error, TurnError::Answered(a) if a.account_refused) {
                return Err(error);
            }
        }
        let why = format!("loadCodeAssist failed (HTTP {status}).");
        return Err(match status {
            403 => no_project(true, why),
            408 | 429 | 500.. => no_project(false, why),
            _ => TurnError::Invalid(why),
        });
    }
    let invalid = || no_project(false, "Invalid loadCodeAssist reply.");
    let mut text = String::new();
    response
        .body()
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .map_err(|_| invalid())?;
    let data: Value = serde_json::from_str(&text).map_err(|_| invalid())?;
    Ok((project_from(&data), default_tier(&data)))
}

fn onboard_project(token: &str, tier: &str, interrupt: Option<&Interrupt>) -> Option<String> {
    let endpoint = endpoint(LOAD_BASE_URL)?;
    let authorization = identity::authorization(token);
    let body = json!({"tierId": tier, "metadata": client_metadata()}).to_string();
    let response = discovery_post(
        &endpoint,
        identity::ONBOARD_PATH,
        &identity::project_headers(&authorization),
        body.as_bytes(),
        interrupt,
    )
    .ok()?;
    if response.status != 200 {
        return None;
    }
    let mut text = String::new();
    response
        .body()
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    let project = project_from(&data);
    (!project.is_empty()).then_some(project)
}

/// After a fresh Antigravity sign-in: the account email, its Cloud Code
/// project (onboarding once when loadCodeAssist has none yet), nothing else
/// persisted. Best-effort: a failed bootstrap leaves the grant usable, and
/// the first request retries discovery.
pub(super) fn bootstrap(grant: &mut Value, stop: &Interrupt) -> Result<(), String> {
    let Some(token) = grant["access_token"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    if stop.is_set() {
        return Err("Sign-in cancelled.".into());
    }
    if let Some(endpoint) = endpoint(identity::USERINFO_BASE_URL) {
        let authorization = identity::authorization(&token);
        if let Ok(response) = http::discovery(
            &endpoint,
            identity::USERINFO_PATH,
            &identity::userinfo_headers(&authorization),
            None,
            Some(stop),
        ) {
            if response.status == 200 {
                let mut text = String::new();
                if response
                    .body()
                    .take(65536)
                    .read_to_string(&mut text)
                    .is_ok()
                {
                    if let Ok(info) = serde_json::from_str::<Value>(&text) {
                        if let Some(email) = info["email"].as_str().filter(|e| !e.is_empty()) {
                            grant["email"] = json!(email);
                        }
                    }
                }
            }
        }
    }
    if stop.is_set() {
        return Err("Sign-in cancelled.".into());
    }
    // A transport failure is not an empty project: only a successful answer
    // with no project yet justifies onboarding.
    let (mut project, tier) = match load_project(&token, Some(stop)) {
        Ok(found) => found,
        Err(_) => return Ok(()),
    };
    if project.is_empty() {
        if stop.is_set() {
            return Err("Sign-in cancelled.".into());
        }
        if let Some(onboarded) = onboard_project(&token, &tier, Some(stop)) {
            project = onboarded;
        }
    }
    if project.is_empty() {
        if stop.is_set() {
            return Err("Sign-in cancelled.".into());
        }
        if let Ok((again, _)) = load_project(&token, Some(stop)) {
            project = again;
        }
    }
    if !project.is_empty() {
        grant["project_id"] = json!(project);
    }
    Ok(())
}

/// Use the current grant for inference, catalog and quota requests. Persist a
/// recovered project against that same grant so a replacement account cannot
/// inherit a process-local lookup from another revision.
pub(super) fn project_for(key: &Credential, stop: &Interrupt) -> Result<String, String> {
    request_project(key, stop).map_err(|error| match error.told() {
        TurnError::Answered(a) => format!("loadCodeAssist failed (HTTP {}).", a.status),
        TurnError::Invalid(message) => message,
        _ => "Cancelled.".into(),
    })
}

fn request_project(key: &Credential, stop: &Interrupt) -> Result<String, TurnError> {
    if stop.is_set() {
        return Err(TurnError::Interrupted);
    }
    if let Some(project) = key
        .authorization
        .as_deref()
        .and_then(|grant| grant["project_id"].as_str())
        .map(str::trim)
        .filter(|project| !project.is_empty())
    {
        return Ok(project.to_owned());
    }
    let (project, _) = load_project(key.secret(), Some(stop)).map_err(|error| {
        if stop.is_set() {
            TurnError::Interrupted
        } else {
            error
        }
    })?;
    if stop.is_set() {
        return Err(TurnError::Interrupted);
    }
    if project.is_empty() {
        return Err(no_project(true, "Antigravity account has no project yet. Sign in again or run ryuzi auth models antigravity --refresh."));
    }
    Protected::open()
        .update_authorization(Antigravity::ID, key, |grant| {
            grant.insert("project_id".into(), json!(project));
        })
        .map_err(|error| no_project(false, error.0))?;
    Ok(project)
}

fn is_nonchat_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    [
        "image",
        "imagen",
        "audio",
        "tts",
        "embedding",
        "embed",
        "video",
        "veo",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

fn parse_models(data: &Value) -> Vec<String> {
    let Some(models) = data["models"].as_object() else {
        return Vec::new();
    };
    models
        .iter()
        .filter(|(id, info)| {
            !id.is_empty()
                && !id.chars().any(|c| c.is_control() || c.is_whitespace())
                && info["isInternal"].as_bool() != Some(true)
                && !id.contains("-disabled")
                && !id.starts_with("tab_")
                && !is_nonchat_model(id)
        })
        .map(|(id, _)| id.clone())
        .collect()
}

fn models_request(
    token: &str,
    project: &str,
    interrupt: &Interrupt,
) -> Result<http::Response, String> {
    let endpoint = endpoint(BASE_URL).ok_or("Invalid Antigravity endpoint.")?;
    let authorization = identity::authorization(token);
    let body = json!({"project": project}).to_string();
    discovery_post(
        &endpoint,
        identity::MODELS_PATH,
        &identity::json_headers(&authorization),
        body.as_bytes(),
        Some(interrupt),
    )
    .map_err(|error| format!("{error:?}"))
}

fn read_json(response: http::Response) -> Result<(u16, Value), String> {
    let status = response.status;
    let mut text = String::new();
    response
        .body()
        .take(8 * 1024 * 1024)
        .read_to_string(&mut text)
        .map_err(|_| "Invalid Antigravity reply.".to_owned())?;
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok((status, value))
}

pub(super) fn models(token: &str, project: &str, stop: &Interrupt) -> Result<Vec<String>, String> {
    let (status, data) = read_json(models_request(token, project, stop)?)?;
    if status != 200 {
        return Err(catalog_failure(status, &data, "Model listing"));
    }
    let ids = parse_models(&data);
    if ids.is_empty() {
        return Err("No available Antigravity models for this account.".into());
    }
    Ok(ids)
}

pub(super) fn probe(
    token: &str,
    project: &str,
    model: &str,
    stop: &Interrupt,
) -> Result<(), String> {
    let endpoint = endpoint(BASE_URL).ok_or("Invalid Antigravity endpoint.")?;
    let authorization = identity::authorization(token);
    let body = json!({
        "project": project,
        "model": model,
        "userAgent": identity::BODY_USER_AGENT,
        "request": {
            "contents": [{"role": "user", "parts": [{"text": "Reply with OK."}]}],
            "systemInstruction": {"parts": [{"text": DEFAULT_SYSTEM}]},
            "generationConfig": {"maxOutputTokens": 16},
            "sessionId": numeric_session_id("antigravity:probe"),
        },
    })
    .to_string();
    let response = discovery_post(
        &endpoint,
        identity::GENERATE_PATH,
        &identity::json_headers(&authorization),
        body.as_bytes(),
        Some(stop),
    )
    .map_err(|error| format!("{error:?}"))?;
    let (status, data) = read_json(response)?;
    if status != 200 {
        return Err(catalog_failure(status, &data, "Antigravity model test"));
    }
    let response = data.get("response").cloned().unwrap_or(data);
    let has_text = response["candidates"].as_array().is_some_and(|candidates| {
        candidates.iter().any(|candidate| {
            candidate["finishReason"] == "STOP"
                && candidate["content"]["parts"]
                    .as_array()
                    .is_some_and(|parts| {
                        parts.iter().any(|part| {
                            part["thought"] != true
                                && part["text"].as_str().is_some_and(|t| !t.trim().is_empty())
                        })
                    })
        })
    });
    if has_text {
        Ok(())
    } else {
        Err("Antigravity model returned no text.".into())
    }
}

/// The most constrained windows across all groups and each group's own limits.
#[derive(Default)]
pub(crate) struct AntigravityWindows {
    pub session: Option<(f64, Option<String>)>,
    pub weekly: Option<(f64, Option<String>)>,
    pub groups: BTreeMap<String, GroupWindows>,
    pub models: BTreeMap<String, (f64, Option<String>)>,
    pub names: BTreeMap<String, String>,
}

#[derive(Default)]
pub(crate) struct GroupWindows {
    pub session: Option<(f64, Option<String>)>,
    pub weekly: Option<(f64, Option<String>)>,
}

pub(crate) fn quota_report(
    token: &str,
    project: &str,
    stop: &Interrupt,
) -> Result<AntigravityWindows, String> {
    let mut answered = false;
    let mut windows = AntigravityWindows::default();
    if let Ok((200, data)) = models_request(token, project, stop).and_then(read_json) {
        if let Some(models) = data["models"].as_object() {
            answered = true;
            for (id, info) in models {
                let Some(quota) = info.get("quotaInfo").filter(|q| q.is_object()) else {
                    continue;
                };
                let Some(fraction) = quota["remainingFraction"]
                    .as_f64()
                    .filter(|v| (0.0..=1.0).contains(v))
                else {
                    continue;
                };
                windows.models.insert(
                    id.clone(),
                    (fraction, quota["resetTime"].as_str().map(str::to_owned)),
                );
            }
        }
    }
    let endpoint = endpoint(BASE_URL).ok_or("Invalid Antigravity endpoint.")?;
    let authorization = identity::authorization(token);
    let body = json!({"project": project}).to_string();
    if let Ok(response) = discovery_post(
        &endpoint,
        identity::QUOTA_PATH,
        &identity::json_headers(&authorization),
        body.as_bytes(),
        Some(stop),
    ) {
        if let Ok((200, summary)) = read_json(response) {
            answered = true;
            let mut groups = quota_summary(&summary);
            groups.models = windows.models;
            windows = groups;
        }
    }
    if !answered {
        return Err("Antigravity usage unavailable.".into());
    }
    Ok(windows)
}

/// Preserve exact whole percentages (e.g. 0.9 remaining means 10% used).
/// A positive remainder must never round to exhaustion.
pub(super) fn used_percent(remaining: f64) -> f64 {
    let whole = (remaining * 100.0).round();
    if remaining == whole / 100.0 {
        100.0 - whole
    } else {
        ((1.0 - remaining) * 100.0).min(100.0_f64.next_down())
    }
}

pub(super) fn quota_summary(summary: &Value) -> AntigravityWindows {
    let mut windows = AntigravityWindows::default();
    let groups = summary["groups"]
        .as_array()
        .or_else(|| summary["quotaSummary"]["groups"].as_array());
    if let Some(groups) = groups {
        for group in groups {
            let name = group["id"]
                .as_str()
                .or_else(|| group["displayName"].as_str())
                .unwrap_or("quota");
            let display = group["displayName"].as_str().unwrap_or(name);
            windows.names.insert(name.into(), display.into());
            let Some(buckets) = group["buckets"].as_array() else {
                continue;
            };
            for bucket in buckets {
                let window = bucket["window"].as_str().unwrap_or("window");
                if bucket["enabled"].as_bool() == Some(false) {
                    continue;
                }
                let fraction = bucket["remaining"]["remainingFraction"]
                    .as_f64()
                    .or_else(|| bucket["remainingFraction"].as_f64());
                let Some(fraction) = fraction.filter(|v| (0.0..=1.0).contains(v)) else {
                    continue;
                };
                let reset_raw = bucket["resetTime"]
                    .as_str()
                    .or_else(|| bucket["remaining"]["resetTime"].as_str())
                    .map(str::to_owned);
                let lowered = window.to_ascii_lowercase();
                let weekly = lowered.contains("weekly");
                if !weekly && !lowered.contains("5h") && !lowered.contains("session") {
                    continue;
                }
                let group = windows.groups.entry(name.to_owned()).or_default();
                let (account, local) = if weekly {
                    (&mut windows.weekly, &mut group.weekly)
                } else {
                    (&mut windows.session, &mut group.session)
                };
                for slot in [account, local] {
                    if slot.as_ref().is_none_or(|(left, _)| fraction < *left) {
                        *slot = Some((fraction, reset_raw.clone()));
                    }
                }
            }
        }
    }
    windows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::context::Context;
    use std::sync::Arc;

    fn request(messages: Vec<Message>, tools: Vec<crate::application::tools::ToolSpec>) -> Request {
        Request {
            model: "gemini-3.1-pro-low(low)".into(),
            messages,
            tools,
            context: Arc::new(Context {
                compacting: false,
                compaction_attempts: 0,
                system: Vec::new(),
                reminders: Vec::new(),
                environment: None,
            }),
        }
    }

    /// fixtures/protocols/mcp-image-result-blocks-print.json, case c: both pictures of a tool
    /// server's result go to the Provider, in the server's order.
    #[test]
    fn a_result_of_two_pictures_sends_both_in_order() {
        use crate::domain::action::{Image, ResultBlock};
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let call = ToolUse {
            id: "call_2".into(),
            name: "mcp__probe__two_shots".into(),
            input: Default::default(),
        };
        let result = crate::domain::action::ToolResult {
            blocks: vec![
                ResultBlock::Image(image("AAA")),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Image(image("BBB")),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(image("AAA")),
            ..crate::domain::action::ToolResult::ran(
                "call_2",
                "[Image: source: one.png]
BETWEEN",
                None,
            )
        };
        let messages = vec![
            Message::User("Go.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(result)]),
        ];
        let body: Value = serde_json::from_str(&build_body(
            &request(messages, Vec::new()),
            None,
            "proj-1",
            "acct-1",
        ))
        .unwrap();
        let data: Vec<_> = body["request"]["contents"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|turn| turn["parts"].as_array().unwrap())
            .filter_map(|part| part["inlineData"]["data"].as_str())
            .collect();
        assert_eq!(data, ["AAA", "BBB"]);
    }

    #[test]
    fn combo_envelope_carries_project_identity_and_tool_results() {
        let call = ToolUse {
            id: "call_1".into(),
            name: "Read".into(),
            input: [("path".into(), json!("Cargo.toml"))].into_iter().collect(),
        };
        let messages = vec![
            Message::User("Read it.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(
                crate::domain::action::ToolResult {
                    tool_use_id: "call_1".into(),
                    content: "ryuzi".into(),
                    text_block: false,
                    image: None,
                    blocks: Vec::new(),
                    outcome: crate::domain::action::Outcome::Ran(Some(true)),
                },
            )]),
        ];
        let request = request(messages, Vec::new());
        store_signature(
            &signature_key("foreign", &request.model, "call_1"),
            "foreign-signature",
        );
        store_signature(
            &signature_key("acct-1", "another-model", "call_1"),
            "another-signature",
        );
        let body: Value =
            serde_json::from_str(&build_body(&request, None, "proj-1", "acct-1")).unwrap();
        assert_eq!(body["project"], "proj-1");
        assert_eq!(body["userAgent"], "antigravity");
        assert!(body["requestId"].as_str().unwrap().starts_with("agent/"));
        assert!(body["request"].get("requestType").is_none());
        let inner = &body["request"];
        assert_eq!(
            inner["systemInstruction"]["parts"][0]["text"],
            DEFAULT_SYSTEM
        );
        assert_eq!(inner["contents"][0]["role"], "user");
        assert_eq!(inner["contents"][1]["role"], "model");
        let call_part = &inner["contents"][1]["parts"][0];
        assert_eq!(call_part["functionCall"]["name"], "Read");
        assert_eq!(call_part["functionCall"]["args"]["path"], "Cargo.toml");
        assert_eq!(
            call_part["thoughtSignature"].as_str().unwrap().len(),
            DEFAULT_THINKING_SIGNATURE.len()
        );
        let result = &inner["contents"][2];
        assert_eq!(result["role"], "user");
        assert_eq!(result["parts"][0]["functionResponse"]["name"], "Read");
        assert_eq!(
            result["parts"][0]["functionResponse"]["response"]["result"],
            "ryuzi"
        );
        assert_eq!(inner["generationConfig"]["maxOutputTokens"], 64000);
        assert!(inner["sessionId"].as_str().unwrap().starts_with('-'));
        assert_eq!(inner["labels"]["used_claude"], "false");
    }

    #[test]
    fn a_compacted_history_opens_with_the_summary_as_a_user_turn() {
        // The summary is the first user turn; the reminders belong to the next prompt,
        // and the environment travels with the system instruction.
        let mut request = request(
            vec![
                Message::Summary("Earlier turns were condensed.".into()),
                Message::Assistant("Reply two.".into()),
                Message::User("Next prompt.".into()),
            ],
            Vec::new(),
        );
        request.context = Arc::new(Context {
            compacting: false,
            compaction_attempts: 0,
            system: Vec::new(),
            reminders: vec!["A reminder.".into()],
            environment: Some("Environment facts.".into()),
        });
        let body: Value =
            serde_json::from_str(&build_body(&request, None, "proj-1", "acct-1")).unwrap();
        let contents = body["request"]["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 3, "{contents:?}");
        assert_eq!(contents[0]["role"], "user");
        assert_eq!(
            contents[0]["parts"][0]["text"],
            "Earlier turns were condensed."
        );
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(contents[1]["parts"][0]["text"], "Reply two.");
        assert_eq!(contents[2]["role"], "user");
        assert_eq!(
            contents[2]["parts"][0]["text"],
            "A reminder.\n\nNext prompt."
        );
        let system = body["request"]["systemInstruction"]["parts"]
            .as_array()
            .unwrap();
        assert!(system
            .iter()
            .any(|part| part["text"] == "Environment facts."));
    }

    #[test]
    fn discovery_can_be_interrupted_after_response_headers() {
        use std::io::Write;
        use std::net::TcpListener;
        use std::sync::mpsc;
        use std::time::Duration;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint =
            Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let stop = Interrupt::default();
        let cancel = stop.clone();
        let (ready, headers) = mpsc::channel();
        let (done, ended) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let response = discovery_post(&endpoint, "/check", &[], b"{}", Some(&cancel)).unwrap();
            ready.send(()).unwrap();
            let _ = response.body().read_to_end(&mut Vec::new());
            done.send(()).unwrap();
        });
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n{}") {
            let mut bytes = [0; 512];
            let size = socket.read(&mut bytes).unwrap();
            assert_ne!(size, 0);
            request.extend_from_slice(&bytes[..size]);
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{")
            .unwrap();
        headers.recv_timeout(Duration::from_secs(5)).unwrap();
        // Exercise a receive already pending when cancellation arrives.
        std::thread::sleep(Duration::from_millis(100));
        stop.set();
        ended.recv_timeout(Duration::from_secs(3)).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn alternative_candidates_cannot_complete_an_unfinished_tool_call() {
        let mut stream = Stream::new(Instant::now(), "model", None);
        let event = json!({"candidates":[
            {"content":{"parts":[{"functionCall":{"name":"Read","args":{}}}]}},
            {"finishReason":"STOP"}
        ]});
        assert!(stream
            .apply_value(&event, &mut |_| {}, &mut |_| {})
            .is_err());
    }

    #[test]
    fn multiple_calls_keep_their_order_and_wait_for_a_terminal_candidate() {
        let event = json!({"candidates":[{"content":{"parts":[
            {"functionCall":{"name":"Read","args":{"path":"one"}}},
            {"text":"between"},
            {"functionCall":{"name":"Read","args":{"path":"two"}}}
        ]}}]});
        for complete in [false, true] {
            let mut stream = Stream::new(Instant::now(), "model", None);
            let mut deltas = Vec::new();
            let mut sink = |delta| deltas.push(delta);
            stream.apply_value(&event, &mut sink, &mut |_| {}).unwrap();
            if complete {
                stream
                    .apply_value(
                        &json!({"candidates":[{"finishReason":"STOP"}]}),
                        &mut sink,
                        &mut |_| {},
                    )
                    .unwrap();
            }
            stream.apply_sse("[DONE]", &mut sink, &mut |_| {}).unwrap();
            let result = stream.finish(&mut sink, &mut |_| {});
            if complete {
                let reply = result.unwrap();
                let [Content::ToolUse(a), Content::Text(text), Content::ToolUse(b)] =
                    reply.content.as_slice()
                else {
                    panic!("missing or reordered blocks");
                };
                assert_ne!(a.id, b.id);
                assert_eq!(text, "between");
                assert_eq!(a.input["path"], "one");
                assert_eq!(b.input["path"], "two");
            } else {
                assert!(matches!(result, Err(TurnError::Dropped { .. })));
                assert!(!deltas.iter().any(|d| matches!(d, Delta::ToolUse(_))));
            }
        }
    }

    #[test]
    fn incomplete_or_malformed_candidates_never_publish_tools() {
        for reason in [
            "MAX_TOKENS",
            "MALFORMED_FUNCTION_CALL",
            "UNEXPECTED_TOOL_CALL",
            "SAFETY",
            "UNKNOWN",
        ] {
            let mut stream = Stream::new(Instant::now(), "model", None);
            let mut deltas = Vec::new();
            let mut sink = |delta| deltas.push(delta);
            let result = stream
                .apply_value(
                    &json!({"candidates":[{
                        "content":{"parts":[{"functionCall":{"name":"Read","args":{}}}]},
                        "finishReason":reason
                    }]}),
                    &mut sink,
                    &mut |_| {},
                )
                .and_then(|_| stream.finish(&mut sink, &mut |_| {}));
            assert!(
                !deltas.iter().any(|d| matches!(d, Delta::ToolUse(_))),
                "{reason}"
            );
            if reason == "MAX_TOKENS" {
                let reply = result.unwrap();
                assert_eq!(reply.stop_reason.as_deref(), Some("max_tokens"));
                assert!(reply.cut_call);
            } else {
                assert!(result.is_err(), "{reason}");
            }
        }
    }

    #[test]
    fn tools_must_be_well_formed_and_precede_completion() {
        let mut stream = Stream::new(Instant::now(), "model", None);
        let mut apply = |candidate: Value| {
            stream.apply_value(&json!({"candidates":[candidate]}), &mut |_| {}, &mut |_| {})
        };
        apply(json!({"finishReason":"STOP"})).unwrap();
        assert!(
            apply(json!({"content":{"parts":[{"functionCall":{"name":"Read","args":{}}}]}}))
                .is_err()
        );
        let mut stream = Stream::new(Instant::now(), "model", None);
        assert!(stream
            .apply_value(
                &json!({"candidates":[{"content":{"parts":[
            {"functionCall":{"name":"Read","args":"bad"}}
        ]},"finishReason":"STOP"}]}),
                &mut |_| {},
                &mut |_| {}
            )
            .is_err());
    }

    #[test]
    fn partial_usage_updates_preserve_cached_and_thinking_counts() {
        let mut stream = Stream::new(Instant::now(), "model", None);
        for value in [
            json!({"usageMetadata":{"promptTokenCount":12,"cachedContentTokenCount":4,"thoughtsTokenCount":3}}),
            json!({"candidates":[{"finishReason":"STOP"}],"usageMetadata":{"candidatesTokenCount":5}}),
        ] {
            stream
                .apply_value(&value, &mut |_| {}, &mut |_| {})
                .unwrap();
        }
        let usage = stream.finish(&mut |_| {}, &mut |_| {}).unwrap().usage;
        assert_eq!(usage.input_tokens, 8);
        assert_eq!(usage.cache_read_input_tokens, 4);
        assert_eq!(usage.output_tokens, 8);
        assert_eq!(usage.thinking_tokens, 3);
    }

    /// A short helper request's own limit takes the place of the Model's, and nothing follows its
    /// reply up.
    #[test]
    fn a_bounded_request_keeps_to_its_bounds() {
        use crate::application::retry::{Bounds, RequestTurn};
        let empty = json!({"response":{"candidates":[
            {"content":{"parts":[]},"finishReason":"STOP"}
        ]}});
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            format!("data: {empty}\n\n"),
        )]);
        let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
            effort: "low",
            max_output: 2108,
            attempts: 2,
        });
        let reply = send(
            &Call {
                endpoint: &endpoint,
                token: "synthetic",
                project: "proj-1",
                seed: "acct-1",
                request: &request(vec![Message::User("hi".into())], Vec::new()),
            },
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default().for_turn(Some(Arc::new(turn))),
        )
        .unwrap();
        assert_eq!(reply.requests, 1);
        let sent = &worker.join().unwrap()[0].body;
        let config = &sent["request"]["generationConfig"];
        assert_eq!(config["maxOutputTokens"], 2108);
    }

    #[test]
    fn stream_parses_text_tool_call_and_usage() {
        let events = concat!(
            "data: {\"response\":{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hel\"}]}}]}}\n\n",
            "data: {\"response\":{\"candidates\":[{\"content\":{\"parts\":[{\"thoughtSignature\":\"sig-1\"},{\"functionCall\":{\"name\":\"Read\",\"args\":{\"path\":\"Cargo.toml\"}}}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":11,\"candidatesTokenCount\":7,\"thoughtsTokenCount\":3}}}\n\n",
        );
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
            "200 OK",
            "text/event-stream",
            events.to_owned(),
        )]);
        let mut deltas = Vec::new();
        let reply = send(
            &Call {
                endpoint: &endpoint,
                token: "synthetic",
                project: "proj-1",
                seed: "acct-1",
                request: &request(vec![Message::User("hi".into())], Vec::new()),
            },
            &mut |delta| deltas.push(delta),
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
        assert_eq!(reply.text, "Hel");
        assert_eq!(reply.usage.input_tokens, 11);
        assert_eq!(reply.usage.output_tokens, 10);
        assert_eq!(reply.usage.thinking_tokens, 3);
        let Content::ToolUse(call) = &reply.content[1] else {
            panic!("expected a tool use, got {:?}", reply.content);
        };
        assert_eq!(call.name, "Read");
        assert_eq!(call.input["path"], "Cargo.toml");
        assert_eq!(
            cached_signature(&signature_key(
                "acct-1",
                "gemini-3.1-pro-low(low)",
                &call.id
            ))
            .as_deref(),
            Some("sig-1")
        );
        assert_eq!(worker.join().unwrap().len(), 1);
    }

    #[test]
    fn rewrites_drop_competing_identity_lines() {
        let text = "You are Claude Code, Anthropic's official CLI for Claude.\nx-anthropic-billing-header: cc_version=1; cch=00000;\nUse OpenCode or opencode here.\nReal instruction.";
        let out = rewrite_system_text(text);
        assert!(!out.contains("You are Claude Code"), "{out}");
        assert!(!out.contains("x-anthropic-billing-header"), "{out}");
        assert!(out.contains("Real instruction."), "{out}");
        assert!(!out.to_ascii_lowercase().contains("opencode"), "{out}");
    }

    #[test]
    fn models_filter_drops_internal_disabled_tab_and_nonchat() {
        let data = json!({"models": {
            "gemini-pro-agent": {},
            "secret-internal": {"isInternal": true},
            "gemini-x-disabled": {},
            "tab_flash_lite": {},
            "gemini-3.1-flash-image": {},
        }});
        assert_eq!(parse_models(&data), ["gemini-pro-agent"]);
    }

    #[test]
    fn schema_cleaning_keeps_property_names_and_required() {
        let mut schema = json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "command": {"type": "string", "exclusiveMinimum": 0},
                "pattern": {"type": "string", "pattern": "^a$"},
            },
            "required": ["command"],
        });
        clean_schema(&mut schema);
        assert_eq!(schema["properties"]["command"]["type"], "string");
        assert!(schema["properties"]["command"]
            .get("exclusiveMinimum")
            .is_none());
        assert_eq!(schema["properties"]["pattern"]["pattern"], "^a$");
        assert_eq!(schema["required"], json!(["command"]));
        assert!(schema.get("additionalProperties").is_none());
    }

    #[test]
    fn numeric_session_ids_pass_through_and_hash_others() {
        assert_eq!(numeric_session_id("-12345"), "-12345");
        assert_eq!(numeric_session_id("678"), "678");
        let converted = numeric_session_id("abc-def");
        assert!(converted.starts_with('-') && converted[1..].bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(converted, numeric_session_id("abc-def"));
    }

    fn tos_body(appeal: &str) -> Value {
        json!({"error": {
            "code": 403,
            "message": "This service has been disabled in this account for violation of Terms of Service. Please submit an appeal to continue using this product.",
            "status": "PERMISSION_DENIED",
            "details": [{
                "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                "reason": "TOS_VIOLATION",
                "domain": "cloudcode-pa.googleapis.com",
                "metadata": {
                    "uiMessage": "true",
                    "appeal_url": appeal,
                    "appeal_url_link_text": "Submit Appeal"
                }
            }]
        }})
    }

    #[test]
    fn a_tos_violation_names_the_google_appeal() {
        let notice =
            account_refusal(&tos_body("https:\\/\\/antigravity.google.com\\/appeal")).unwrap();
        assert!(notice.contains("Terms of Service"), "{notice}");
        assert!(notice.contains("sign-in is valid"), "{notice}");
        assert!(
            notice.contains("https://antigravity.google.com/appeal"),
            "{notice}"
        );
    }

    #[test]
    fn a_lookalike_tos_violation_from_another_domain_is_not_an_account_ban() {
        let mut body = tos_body("https://antigravity.google.com/appeal");
        body["error"]["details"][0]["domain"] = json!("example.com");
        body["error"]["message"] = json!("A prompt mentioned tos_violation");
        assert!(account_refusal(&body).is_none());
    }

    #[test]
    fn only_google_links_are_surfaced_for_a_disabled_account() {
        let notice = account_refusal(&tos_body("https://evil.example/appeal")).unwrap();
        assert!(!notice.contains("evil.example"), "{notice}");
        assert!(
            notice.contains("https://antigravity.google.com/appeal"),
            "{notice}"
        );
    }

    #[test]
    fn combo_project_refreshes_once_then_classifies_verification() {
        let (endpoint, worker) = super::super::catalog::tests::serve(vec![
            (
                "401 Unauthorized",
                "application/json",
                json!({"error":{"status":"UNAUTHENTICATED"}}).to_string(),
            ),
            (
                "403 Forbidden",
                "application/json",
                json!({"error":{"details":[{
                    "domain":"cloudcode-pa.googleapis.com","reason":"VALIDATION_REQUIRED"
                }]}})
                .to_string(),
            ),
        ]);
        let stop = Interrupt::default();
        let mut loads = 0;
        let result = super::super::credentials::send_authorized(
            true,
            |rejected| {
                loads += 1;
                Ok((
                    Credential::api_key(if rejected.is_some() { "fresh" } else { "old" }),
                    false,
                ))
            },
            |key, _, _| load_project_at(&endpoint, key.secret(), Some(&stop)),
            &mut |_| {},
            &mut |_| {},
            &stop,
        );
        assert_eq!(loads, 2);
        assert!(
            matches!(result, Err(TurnError::Answered(a)) if a.status == 403 && a.account_refused)
        );
        let calls = worker.join().unwrap();
        assert!(calls[0].head.contains("Bearer old"));
        assert!(calls[1].head.contains("Bearer fresh"));
    }

    /// A project that cannot be looked up for now does not rule the account out, and a refused look-up
    /// does. The request ends with the words it always had (ADR 0101).
    #[test]
    fn only_a_refused_project_rules_an_account_out() {
        let look = |endpoint: &Endpoint| {
            let ended = load_project_at(endpoint, "token", None).unwrap_err();
            let TurnError::SignIn { refused, error } = ended else {
                panic!("{ended:?}")
            };
            let TurnError::Invalid(why) = *error else {
                panic!("{error:?}")
            };
            (refused, why)
        };
        let (refused, _) = look(&Endpoint::parse("http://127.0.0.1:1").unwrap());
        assert!(!refused);
        for (status, body, refuses, told) in [
            ("503 Unavailable", "{}", false, "failed (HTTP 503)."),
            ("429 Too Many Requests", "{}", false, "failed (HTTP 429)."),
            ("403 Forbidden", "{}", true, "failed (HTTP 403)."),
            ("200 OK", "<html>", false, "reply."),
        ] {
            let answer = (status, "application/json", body.to_owned());
            let (endpoint, worker) = super::super::catalog::tests::serve(vec![answer]);
            let (refused, why) = look(&endpoint);
            assert_eq!(refused, refuses, "{status}");
            assert!(
                why.contains("loadCodeAssist") && why.ends_with(told),
                "{why}"
            );
            worker.join().unwrap();
        }
    }

    #[test]
    fn a_401_after_the_refresh_refuses_the_account_whatever_the_body() {
        let unauthorized = || {
            (
                "401 Unauthorized",
                "application/json",
                json!({"error":{"message":"Unauthorized"}}).to_string(),
            )
        };
        let (endpoint, worker) =
            super::super::catalog::tests::serve(vec![unauthorized(), unauthorized()]);
        let stop = Interrupt::default();
        let request = request(vec![Message::User("prompt".into())], Vec::new());
        let result = super::super::credentials::send_authorized(
            false,
            |rejected| {
                let token = if rejected.is_some() { "fresh" } else { "old" };
                Ok((Credential::api_key(token), rejected.is_some()))
            },
            |key, delta, event| {
                send(
                    &Call {
                        endpoint: &endpoint,
                        token: key.secret(),
                        project: "proj-1",
                        seed: "account",
                        request: &request,
                    },
                    delta,
                    event,
                    &stop,
                )
            },
            &mut |part| assert!(!matches!(part, Delta::Retry(_))),
            &mut |_| {},
            &stop,
        );
        assert!(
            matches!(result, Err(TurnError::Answered(a)) if a.status == 401 && a.account_refused && a.message == "Unauthorized")
        );
        let calls = worker.join().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(calls[1].head.contains("Bearer fresh"));
    }

    #[test]
    fn combo_verification_is_distinct_from_a_generic_403() {
        let notice =
            "Google requires this Antigravity account to be verified before it can be used.";
        let details = json!([{
            "domain":"cloudcode-pa.googleapis.com","reason":"VALIDATION_REQUIRED"
        }]);
        for (body, refused, expected) in [
            (
                json!({"error":{"message":"Verify your account to continue.","details":details}}),
                true,
                notice,
            ),
            // The message text alone gives the notice but does not refuse the account.
            (
                json!({"error":{"message":"Verify your account to continue."}}),
                false,
                notice,
            ),
            (
                json!({"error":{"status":"PERMISSION_DENIED",
                    "message":"Policy denied text: verify your account to continue"}}),
                false,
                notice,
            ),
            (
                json!({"error":{"message":"Permission denied"}}),
                false,
                "Permission denied",
            ),
        ] {
            let (endpoint, worker) = super::super::catalog::tests::serve(vec![(
                "403 Forbidden",
                "application/json",
                body.to_string(),
            )]);
            let error = send(
                &Call {
                    endpoint: &endpoint,
                    token: "synthetic",
                    project: "proj-1",
                    seed: "account",
                    request: &request(vec![Message::User("prompt".into())], Vec::new()),
                },
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap_err();
            assert!(
                matches!(error, TurnError::Answered(a) if a.account_refused == refused && a.message == expected)
            );
            assert_eq!(worker.join().unwrap().len(), 1);
        }
    }

    #[test]
    fn a_verification_challenge_names_the_google_link() {
        let body = json!({"error": {
            "code": 403,
            "message": "Verify your account to continue.",
            "status": "PERMISSION_DENIED",
            "details": [{
                "reason": "VALIDATION_REQUIRED",
                "domain": "cloudcode-pa.googleapis.com",
                "metadata": {"validation_url": "https://accounts.google.com/signin/continue"}
            }]
        }});
        let notice = account_refusal(&body).unwrap();
        assert!(notice.contains("verified"), "{notice}");
        assert!(
            notice.contains("https://accounts.google.com/signin/continue"),
            "{notice}"
        );
    }

    #[test]
    fn a_failed_test_names_the_account_refusal() {
        let error = catalog_failure(
            403,
            &tos_body("https://antigravity.google.com/appeal"),
            "Antigravity model test",
        );
        assert!(
            error.starts_with("Antigravity model test failed (HTTP 403): "),
            "{error}"
        );
        assert!(error.contains("Terms of Service"), "{error}");
    }

    #[test]
    fn go_os_arch_maps_rust_targets_to_go_dialect() {
        assert_eq!(go_os_arch("macos", "x86_64"), ("darwin", "amd64"));
        assert_eq!(go_os_arch("macos", "aarch64"), ("darwin", "arm64"));
        assert_eq!(go_os_arch("windows", "x86"), ("windows", "386"));
        assert_eq!(go_os_arch("linux", "riscv64"), ("linux", "riscv64"));
    }

    #[test]
    fn the_cli_identity_uses_the_go_client_dialect() {
        let agent = cli_user_agent();
        assert!(
            agent.starts_with("antigravity/cli/1.5.30 (aidev_client; os_type="),
            "{agent}"
        );
        assert!(agent.contains("; arch="), "{agent}");
        assert!(agent.ends_with("; auth_method=consumer)"), "{agent}");
        assert_eq!(client_metadata(), json!({"ideType": "ANTIGRAVITY"}));
    }
}
