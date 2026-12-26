//! The protocol messages of a team that SendMessage takes (F12 R62;
//! fixtures/background/team-shutdown-120x40.json and team-shutdown-print.json; the comparator's
//! chunk-nkgzbsyw.js `validateInput`, `pn`, `hn` and `yn`, chunk-tpy2495e.js `rV`): its two
//! shutdown forms with agent teams on, what refuses them and what passes for one, and their
//! sending. The plan approval's form is not built: only a teammate in plan mode asks for one.

use super::super::team::{self, shutdown, Sender as From};
use super::{is_blank, local, lookup, unreachable, FROM_OBSERVER, SEND};
use crate::application::tools::{Actions, Effects, ToolSpec, ToolUse};
use crate::domain::peer;
use serde_json::{json, Value};

/// What SendMessage's description goes on with while agent teams are on. The words are Ryuzi's
/// (ADR 0025).
macro_rules! teamed_description {
    ($($by_agent:ident)?) => {
        concat!(
            send_description!($($by_agent)?),
            "\n\nShutting a teammate down\nA teammate is shut down by agreement. To ask one, send \
             it {\"type\":\"shutdown_request\"} as the message, an object and not a string, with a \
             reason if it helps; ask only when the user wants the teammate gone. A teammate that \
             receives a shutdown request answers team-lead with {\"type\":\"shutdown_response\",\
             \"request_id\":\"...\",\"approve\":true}, copying the requestId of the request. \
             Approving ends it; to refuse, send approve false with a reason. Report status in \
             plain text, never as JSON."
        )
    };
}

/// SendMessage as a sub-agent is offered it with agent teams on.
pub(super) const SEND_TEAMED_BY_AGENT: ToolSpec = ToolSpec {
    description: teamed_description!(by_agent),
    ..SEND_TEAMED
};

/// SendMessage as a conversation with agent teams on is offered it: `message` may also be one of
/// the two shutdown forms (team-shutdown-print.json, p-forms).
pub(super) const SEND_TEAMED: ToolSpec = ToolSpec {
    description: teamed_description!(),
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"to":{"description":"The recipient: an agent ID, a name as ListAgents shows it, or the from address of a received message","type":"string","allOf":[{"pattern":"^[^\\n\\r]*$"},{"pattern":"^[\\s\\S]{0,300}$"}]},"summary":{"description":"A short preview of the message, in a few words","type":"string","maxLength":200},"message":{"default":"","anyOf":[{"description":"What to send","type":"string"},{"anyOf":[{"type":"object","properties":{"type":{"type":"string","const":"shutdown_request"},"reason":{"type":"string"}},"required":["type"],"additionalProperties":false},{"type":"object","properties":{"type":{"type":"string","const":"shutdown_response"},"request_id":{"type":"string","minLength":1,"allOf":[{"pattern":"^[^\\n\\r]*$"},{"pattern":"^[\\s\\S]{0,300}$"}]},"approve":{"type":"boolean"},"reason":{"type":"string"}},"required":["type","request_id","approve"],"additionalProperties":false}]}]},"notify_when_idle":{"description":"Ask to be told when the recipient, a session on this machine, next goes idle. Sub-agents do not take it","type":"boolean"}},"required":["to","message"],"additionalProperties":false}"#,
    ..SEND
};

/// The first sentences of the lead's refused approval, which a program parses.
pub(super) const ONLY_A_TEAMMATE: &str = "Only a teammate can approve a shutdown request, and \
    this session is not running as one. Nothing was sent.";

/// A protocol message as SendMessage's schema takes it.
pub(in super::super) enum Protocol<'a> {
    Request {
        reason: Option<&'a str>,
    },
    Response {
        request: &'a str,
        approve: bool,
        reason: Option<&'a str>,
    },
}

impl<'a> Protocol<'a> {
    /// `message` when it is an object the schema takes.
    pub(in super::super) fn parse(message: &'a Value) -> Option<Protocol<'a>> {
        let object = message.as_object()?;
        let takes = |members: &[&str]| object.keys().all(|key| members.contains(&key.as_str()));
        let reason = match object.get("reason") {
            None => None,
            Some(reason) => Some(reason.as_str()?),
        };
        match object.get("type")?.as_str()? {
            "shutdown_request" => {
                takes(&["type", "reason"]).then_some(Protocol::Request { reason })
            }
            "shutdown_response" => {
                let request = object.get("request_id")?.as_str()?;
                let shaped = !request.is_empty()
                    && !request.contains(['\n', '\r'])
                    && request.chars().count() <= 300;
                let approve = object.get("approve")?.as_bool()?;
                let members = ["type", "request_id", "approve", "reason"];
                (shaped && takes(&members)).then_some(Protocol::Response {
                    request,
                    approve,
                    reason,
                })
            }
            _ => None,
        }
    }
}

/// Why the protocol `message` to `to` is refused before anything is looked up, in the
/// comparator's words, which a program parses.
pub(super) fn refusal(to: &str, message: &Protocol<'_>) -> Option<&'static str> {
    if to.starts_with("uds:") || peer::pipe_name(to).is_some() {
        return Some("structured messages cannot be sent cross-session \u{2014} only plain text");
    }
    let Protocol::Response {
        approve, reason, ..
    } = message
    else {
        return None;
    };
    if to != team::LEAD {
        return Some("shutdown_response must be sent to \"team-lead\"");
    }
    match (approve, reason) {
        (true, Some(_)) => Some(
            "reason is only delivered on rejections (approve: false) \u{2014} approvals are sent \
             as a silent confirmation with no reason text; omit reason or reject instead",
        ),
        (false, reason) if reason.is_none_or(is_blank) => {
            Some("reason is required when rejecting a shutdown request")
        }
        _ => None,
    }
}

/// Why the plain message `text` is not sent, with teams or without: it reads as a frame of the
/// team's protocol, which a recipient would act on (p-forms, p-forms-off). The first words are
/// the comparator's, then Ryuzi's.
pub(super) fn frame_refusal(text: &str) -> Option<&'static str> {
    const PROTOCOL: [&str; 11] = [
        "permission_request",
        "permission_response",
        "sandbox_permission_request",
        "sandbox_permission_response",
        "shutdown_request",
        "shutdown_response",
        "shutdown_approved",
        "team_permission_update",
        "mode_set_request",
        "plan_approval_request",
        "plan_approval_response",
    ];
    const LIFECYCLE: [&str; 5] = [
        "idle_notification",
        "teammate_terminated",
        "task_assignment",
        "task_completed",
        "shutdown_rejected",
    ];
    let value: Value = serde_json::from_str(text).ok()?;
    let kind = value.as_object()?.get("type")?.as_str()?;
    if PROTOCOL.contains(&kind) {
        return Some(
            "message text must not be a teammate protocol frame (permission/mode/plan/shutdown \
             JSON). To answer a shutdown request, give `message` as an object, not a string; \
             otherwise send plain text.",
        );
    }
    LIFECYCLE.contains(&kind).then_some(
        "message text must not be a teammate lifecycle/task frame (idle/terminated/task/shutdown \
         JSON). Say it in plain text instead.",
    )
}

impl<E: Effects> Actions<E> {
    /// Sends the protocol `message` of `call`: the answer, and whether it is an error. Only the
    /// conversations of a team send one, none of their sub-agents (t-forms, t-peer).
    pub(super) fn send_protocol(
        &mut self,
        call: &ToolUse,
        message: &Protocol<'_>,
    ) -> (String, bool) {
        if self.agents.watching.is_some() {
            return (local::failed(FROM_OBSERVER), false);
        }
        let teammate = self.judged().teammate.clone();
        let from = match (&self.agent_owner, &teammate) {
            (None, _) => From::Lead,
            (Some(own), Some(name)) if self.agents.team.is(&own.id, name) => From::Teammate(name),
            _ => {
                return (
                    local::failed(
                        "Structured team-protocol messages (shutdown/plan responses and \
                         requests) are acts of the session itself and cannot be sent by a \
                         background subagent. Send what you have to say as plain text.",
                    ),
                    false,
                )
            }
        };
        let answer = match *message {
            Protocol::Request { reason } => {
                let to = call.text("to").unwrap_or_default();
                self.ask_to_shut_down(from, to, reason)
            }
            Protocol::Response {
                request,
                approve: true,
                ..
            } => match from {
                From::Teammate(name) => approval(
                    name,
                    request,
                    self.agents.team.approve_shutdown(name, request),
                ),
                _ => {
                    let refused = format!(
                        "{ONLY_A_TEAMMATE} To shut a teammate down, send that teammate a \
                         shutdown_request message: the teammate approves it."
                    );
                    return (refused, true);
                }
            },
            // The lead's own rejection is answered and goes nowhere (t-lead-reject).
            Protocol::Response {
                request, reason, ..
            } => {
                let reason = reason.unwrap_or_default();
                if let From::Teammate(name) = from {
                    self.agents.team.reject_shutdown(name, request, reason);
                }
                let told = format!(
                    "Shutdown rejected. Reason: \"{}\". Continuing to work.",
                    team::cut(reason, 50)
                );
                json!({"success": true, "message": told, "request_id": request}).to_string()
            }
        };
        (answer, false)
    }

    /// Asks `to` to shut down for `from`. A conversation with a team asks its members alone. Print
    /// mode has no team, and answers a request to any name as sent, though nothing reads it
    /// (p-forms); a sub-agent's ID reaches nobody (t-peer).
    fn ask_to_shut_down(&mut self, from: From<'_>, to: &str, reason: Option<&str>) -> String {
        let teamed = self.agents.teaming || matches!(from, From::Teammate(_));
        let sent = match teamed {
            true => self.agents.team.ask_to_shut_down(from, to, reason),
            false => (lookup(&self.agents.known.sub_agents(), to))
                .is_none_or(|agent| agent.id != to)
                .then(|| (to.to_owned(), shutdown::request_id(to))),
        };
        let Some((target, request)) = sent else {
            return local::failed(&format!(
                "{}\nA teammate is reached by its name: check it against your team's.",
                unreachable(to)
            ));
        };
        let told = format!("Shutdown request sent to {target}. Request ID: {request}");
        json!({"success": true, "message": told, "request_id": request, "target": target})
            .to_string()
    }
}

/// The answer to the approval of `request` by the teammate `name`, which was `sent` one by that
/// ID or not (t-approve, t-wrong-id).
fn approval(name: &str, request: &str, sent: bool) -> String {
    let message = match sent {
        true => format!(
            "Shutdown approved. Sent confirmation to team-lead. Agent {name} is now exiting."
        ),
        false => "No shutdown request with that ID from your team lead has reached this session, \
                  so nothing was done and you keep running. To shut down, copy the requestId of \
                  the request you were sent."
            .to_owned(),
    };
    json!({"success": sent, "message": message, "request_id": request}).to_string()
}
