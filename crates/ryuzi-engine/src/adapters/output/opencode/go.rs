//! A paid request on the catalog route, and ADR 0039's follow-up. Only the codecs are shared with
//! other Providers.
use super::super::{
    anthropic,
    antigravity::gemini::GoGemini,
    catalog::go::{Api, Model},
    http, openai, plan, sse,
};
use super::{device, identity, OpenCodeGo};
use crate::application::{
    chat::{Credential, Delta, Request},
    retry::{self, Interrupt},
};
use crate::domain::{
    action::Content,
    turn::{Answer, Event, Limit, Reply, TurnError},
};
use flate2::{write::GzEncoder, Compression};
use serde_json::Value;
use std::{cell::RefCell, io::Read, time::Instant};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

impl OpenCodeGo {
    pub(super) fn send(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        if !matches!(key.method(), "api_key" | "plan")
            || key.secret().is_empty()
            || !key.secret().bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(TurnError::Invalid(
                "OpenCode Go requires a personal key. Use /connect.".into(),
            ));
        }
        let mut model = self.effort.go_model_for(key, &request.model);
        if let Some(grant) = key.authorization.as_deref() {
            let tag = device::grant_tag(grant);
            if model.as_ref().and_then(|m| m.grant_tag.as_ref()) != Some(&tag) {
                // Rotation, failed renewal and disk-cached listings all require fresh access.
                let rows =
                    device::reload(&self.store, &self.effort, key, interrupt).map_err(|why| {
                        if interrupt.is_set() {
                            TurnError::Interrupted
                        } else {
                            device::unusable(key, &why, TurnError::Invalid(why.clone()))
                        }
                    })?;
                self.effort.refresh_go_for(key, rows);
                model = self.effort.go_model_for(key, &request.model);
            }
        }
        let mut model = model.ok_or_else(|| {
            TurnError::Invalid("OpenCode Go model unavailable. Reload /model.".into())
        })?;
        // A bounded helper request has an output limit of its own.
        if let Some(bounds) = interrupt.bounds() {
            model.limits.max_output_tokens = Some(bounds.max_output);
        }
        let effort = self
            .effort
            .level_asked(Self::ID, &model.id, interrupt.effort())
            .map_err(TurnError::Invalid)?;
        let effort = effort.as_deref();
        let limited;
        let request = if model.tools == Some(false) && !request.tools.is_empty() {
            limited = Request {
                tools: vec![],
                ..request.clone()
            };
            &limited
        } else {
            request
        };
        let call = Call {
            request,
            key,
            model: &model,
            effort,
        };
        let reply = self.attempts(&call, None, delta, event, interrupt)?;
        // ADR 0039: a reply with no visible output is followed up once, as on every other route.
        let cut = reply.cut_call && interrupt.of_child();
        if !cut && (reply.content.iter()).any(|block| matches!(block, Content::ToolUse(_))) {
            return Ok(reply);
        }
        let Some(follow_up) = interrupt.follow_up_of(&reply) else {
            return Ok(reply);
        };
        event(Event::FollowUp(follow_up));
        let next = self.attempts(&call, Some(follow_up), delta, event, interrupt)?;
        Ok(reply.followed_up(follow_up, next))
    }

    fn attempts(
        &self,
        call: &Call<'_>,
        follow_up: Option<&str>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sinks = RefCell::new((delta, event));
        let mut first = true;
        retry::send(
            interrupt,
            &mut |_| {
                let mut sinks = sinks.borrow_mut();
                let (delta, event) = &mut *sinks;
                if !std::mem::take(&mut first) {
                    delta(Delta::Resent);
                }
                self.exchange(call, follow_up, *delta, *event, interrupt)
            },
            &mut |retrying| {
                let mut sinks = sinks.borrow_mut();
                (sinks.0)(Delta::Retry(retrying.clone()));
                (sinks.1)(Event::Retry(retrying.clone()));
            },
        )
    }

    fn exchange(
        &self,
        call: &Call<'_>,
        follow_up: Option<&str>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let Call {
            request,
            key,
            model,
            effort,
        } = *call;
        let max = model.limits.max_output_tokens;
        let google = GoGemini {
            session: self.identity.session(interrupt.turn()),
            key,
        };
        let body = match model.api {
            Api::ChatCompletions => openai::go_chat_body(request, model, effort, follow_up)?,
            Api::Responses => openai::responses::go_body(request, max, effort, follow_up)?,
            Api::Messages => anthropic::go_body(request, max, effort, follow_up),
            Api::GenerateContent => google.body(request, max, effort, follow_up)?,
        };
        let route = identity::go_route(model, key, &body);
        let headers = self
            .identity
            .headers(interrupt.turn(), &route, model, key)
            .map_err(|why| TurnError::Invalid(why.into()))?;
        if headers
            .iter()
            .any(|(_, value)| value.is_empty() || value.chars().any(char::is_control))
        {
            return Err(TurnError::Invalid(
                "Invalid OpenCode Go request header.".into(),
            ));
        }
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        serde_json::to_writer(&mut gzip, &body)
            .map_err(|_| TurnError::Invalid("Invalid OpenCode Go request.".into()))?;
        let bytes = gzip
            .finish()
            .map_err(|_| TurnError::Invalid("Cannot encode OpenCode Go request.".into()))?;
        let endpoint = self.effort.go_endpoint();
        let sent = Instant::now();
        let result = http::post(
            &endpoint,
            &endpoint.target(&route.path),
            &headers,
            &bytes,
            interrupt,
        )
        .map_err(http::unreached)
        .and_then(|response| {
            if response.status != 200 {
                let mut answer = refusal(response, key.combo, key.is_plan());
                if key.is_plan() && matches!(answer.status, 401 | 403) {
                    if let Some(reason) = device::recheck(&self.store, &self.effort, key, interrupt)
                    {
                        answer.message = format!("OpenCode Go HTTP {}. {reason}", answer.status);
                    }
                    answer.should_retry = Some("false".into());
                }
                return Err(TurnError::Answered(Box::new(answer)));
            }
            let stream = GoStream {
                sent,
                request,
                response,
                interrupt,
            };
            match model.api {
                Api::ChatCompletions => {
                    openai::go_chat_reply(stream, model.reasoning_field.as_deref(), delta, event)
                }
                Api::Responses => openai::responses::go_reply(stream, delta, event),
                Api::Messages => anthropic::go_reply(stream, delta, event),
                Api::GenerateContent => google.reply(stream, delta, event),
            }
            .map_err(|error| match error {
                // Stream error events can contain arbitrary server text.
                TurnError::Failed(_) => TurnError::Failed("OpenCode Go stream failed.".into()),
                TurnError::Dropped { usage, .. } => TurnError::Dropped {
                    usage,
                    gateway: "OpenCode Go",
                },
                other => other,
            })
        });
        if interrupt.is_set() {
            Err(TurnError::Interrupted)
        } else {
            result
        }
    }
}

/// What every request of a Turn's exchange shares, its follow-up included.
struct Call<'a> {
    request: &'a Request,
    key: &'a Credential,
    model: &'a Model,
    effort: Option<&'a str>,
}

pub(in crate::adapters::output) struct GoStream<'a> {
    pub sent: Instant,
    pub request: &'a Request,
    response: http::Response,
    pub interrupt: &'a Interrupt,
}

impl GoStream<'_> {
    pub fn read(
        self,
        mut apply: impl FnMut(&str) -> Result<bool, TurnError>,
    ) -> Result<(), TurnError> {
        sse::read_events(self.response.body(), |data| {
            if self.interrupt.is_set() {
                return Err(TurnError::Interrupted);
            }
            apply(data)
        })
    }
}

// Never copy the response body, arbitrary headers or provider prose into a Turn error.
pub(in crate::adapters::output) fn refusal(
    response: http::Response,
    combo: bool,
    signed_in: bool,
) -> Answer {
    let status = response.status;
    let hint = response
        .header("x-should-retry")
        .filter(|value| matches!(*value, "true" | "false"))
        .map(str::to_owned);
    let wait = plan::go_wait(&response);
    let retry_after = wait.map(|ms| {
        std::time::Duration::from_millis(ms)
            .as_secs_f64()
            .to_string()
    });
    let json: Value = serde_json::from_reader(response.body().take(64 * 1024)).unwrap_or_default();
    let error = &json["error"];
    let kind = error["type"].as_str().filter(|name| {
        matches!(
            *name,
            "AuthenticationError"
                | "EntitlementError"
                | "GoUsageLimitError"
                | "RateLimitError"
                | "AccessDeniedError"
        )
    });
    const REQUIRED: &str = "OpenCode Go subscription required.";
    let (mut limit, mut reached) = (None, None);
    let message = match status {
        401 if signed_in => {
            "OpenCode Go HTTP 401. Authentication refused. Use /connect.".to_owned()
        }
        401 => "OpenCode Go HTTP 401. Invalid key. Use /connect.".to_owned(),
        403 if kind == Some("EntitlementError") && error["message"] == REQUIRED => {
            format!("OpenCode Go HTTP 403. {REQUIRED}")
        }
        403 => "OpenCode Go HTTP 403. Access refused.".to_owned(),
        429 => {
            let usage = kind == Some("GoUsageLimitError");
            let (message, window, reset) = limit_message(&json, usage, wait);
            reached = usage.then(|| {
                let name = window.as_ref().map_or("", |limit| limit.claim.as_str());
                super::super::quota::reached(name, reset)
            });
            limit = window;
            message
        }
        _ => String::new(),
    };
    // Go usage windows reset in hours. A generic 429 without a wait or retry
    // hint can also pass straight to the Combo's next target.
    let should_retry = if status == 403
        || (status == 429
            && (kind == Some("GoUsageLimitError")
                || (combo && retry_after.is_none() && hint.is_none())))
    {
        Some("false".into())
    } else {
        hint
    };
    Answer {
        status,
        message,
        kind: kind.map(str::to_owned),
        limit,
        reached,
        gateway: Some("OpenCode Go".into()),
        should_retry,
        retry_after,
        ..Answer::default()
    }
}

/// What a 429 says, the usage window it names, and when that resets, in seconds since the epoch.
fn limit_message(
    json: &Value,
    usage: bool,
    wait: Option<u64>,
) -> (String, Option<Limit>, Option<u64>) {
    // Console puts the window in top-level metadata. A reset is useful even when
    // the window is missing or unrecognized.
    let error = &json["error"];
    let places = [&json["metadata"], error, &error["metadata"]];
    let field = |name: &str| places.iter().find_map(|place| place[name].as_str());
    let reset = field("resetsAt")
        .and_then(|at| OffsetDateTime::parse(at, &Rfc3339).ok())
        .map(|at| at.unix_timestamp())
        .or_else(|| error["reset"].as_i64())
        .filter(|&at| at >= 0)
        .and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok());
    let mut limit = None;
    let mut message = if usage {
        let mut text = "OpenCode Go HTTP 429. Usage limit reached. GoUsageLimitError".to_owned();
        if let Some(name @ ("5 hour" | "rolling" | "weekly" | "monthly")) = field("limitName") {
            text += &format!(" ({name})");
            limit = Some(Limit {
                claim: name.to_owned(),
                reset: reset.map(|at| at.unix_timestamp() as u64),
            });
        }
        text + "."
    } else {
        "OpenCode Go HTTP 429. Rate limit reached.".to_owned()
    };
    if let Some(at) = reset {
        message += &format!(
            " Resets at {}T{:02}:{:02}:{:02}Z.",
            at.date(),
            at.hour(),
            at.minute(),
            at.second()
        );
    }
    if let Some(ms) = wait {
        message += &format!(" Retry after {ms} ms.");
    }
    (message, limit, reset.map(|at| at.unix_timestamp() as u64))
}
