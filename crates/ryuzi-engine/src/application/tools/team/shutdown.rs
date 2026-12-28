//! Shutting a teammate down by agreement (F12 R62;
//! fixtures/background/team-shutdown-120x40.json; the comparator's chunk-nkgzbsyw.js `pn`, `hn`
//! and `yn`, chunk-tpy2495e.js `wFa`, `bFa` and `kFa`, chunk-azkw7jhh.js): a request waits in the
//! teammate's inbox, where it is read before other mail; the teammate answers it, an approval ends
//! it, and the lead is told either answer.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{timestamp, Mail, Part, Sender, Team, Told, LEAD};

/// Who tells the lead that a teammate has shut down.
const SYSTEM: &str = "system";

/// The ID of a request to shut down sent to `to` now.
pub(in super::super) fn request_id(to: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    format!("shutdown-{}@{to}", now.map_or(0, |now| now.as_millis()))
}

/// A protocol frame of the members `members`, in their order.
fn frame<const N: usize>(members: [(&str, Value); N]) -> String {
    let members = members.into_iter().filter(|(_, value)| !value.is_null());
    let frame: Map<String, Value> = members
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    Value::Object(frame).to_string()
}

/// What follows the frame of the lead's request `request`: Ryuzi's own words (ADR 0025).
fn how_to_answer(request: &str) -> String {
    let approval = json!({"to": LEAD, "message":
        {"type": "shutdown_response", "request_id": request, "approve": true}});
    format!(
        "Your team lead asks you to shut down. To agree, call SendMessage with this input, \
         `message` being an object and not a string: {approval} That ends you. A plain-text reply \
         shuts nothing down. To refuse, answer with \"approve\": false instead and say why in \
         \"reason\"."
    )
}

/// The frame a rejection by `from` for `reason` draws (t-reject).
pub(super) fn rejected(from: &str, reason: &str) -> Told {
    Told::Framed {
        title: format!("Shutdown rejected by {from}"),
        parts: vec![
            Part::Ruled(format!("Reason: {reason}")),
            Part::Gap,
            Part::Text(
                "Teammate is still working. You can ask it to shut down again later.".into(),
            ),
        ],
    }
}

/// The frame the notice `message` of a teammate's end, from `from`, draws (t-peer).
pub(super) fn terminated(from: &str, message: &str) -> Told {
    Told::Framed {
        title: format!("Teammate stopped (from {from})"),
        parts: vec![Part::Text(message.to_owned())],
    }
}

impl Team {
    /// Asks the teammate `to` names, for `from`, to shut down: the name it goes by and the
    /// request's ID, or None when nobody here has that name. Only the lead's request says how to
    /// answer it. The lead takes no request: one to it is answered and goes nowhere (t-forms).
    pub(in super::super) fn ask_to_shut_down(
        &self,
        from: Sender<'_>,
        to: &str,
        reason: Option<&str>,
    ) -> Option<(String, String)> {
        let mut roster = self.lock();
        let (sender, teammate) = from.parties();
        let mate = teammate.and_then(|name| roster.colour_of(name)).is_some();
        let target = roster.reached(mate, to)?;
        let request = request_id(&target);
        if target == LEAD {
            return Some((target, request));
        }
        let mut text = frame([
            ("type", "shutdown_request".into()),
            ("requestId", request.clone().into()),
            ("from", sender.into()),
            ("reason", reason.map_or(Value::Null, Value::from)),
            ("timestamp", timestamp().into()),
        ]);
        if sender == LEAD {
            text.push_str("\n\n");
            text.push_str(&how_to_answer(&request));
        }
        let member = roster.members.iter_mut().find(|m| m.shown.name == target)?;
        member.inbox.push_back(Mail {
            from: sender.to_owned(),
            colour: None,
            summary: None,
            text,
            shutdown: true,
        });
        // As a message does (team-interrupt-120x40.json, t-retry-shutdown).
        member.cancel.interrupt.wake();
        roster.asked.push((request.clone(), target.clone()));
        Some((target, request))
    }

    /// The teammate `name` approves the request `request`: false when it was sent none by that
    /// ID. It leaves the team without another request, and the lead is told so. A later Turn of
    /// the lead tells that it has shut down, once somebody is on the team: another teammate
    /// (t-approve, t-peer, t-wrong-id), or this one started again (team-lifecycle-120x40.json,
    /// t-approved; chunk-7efwbsvy.js `uBn`).
    pub(in super::super) fn approve_shutdown(&self, name: &str, request: &str) -> bool {
        let mut roster = self.lock();
        let sent = |(id, to): &(String, String)| id == request && to == name;
        let Some(at) = roster.members.iter().position(|m| m.shown.name == name) else {
            return false;
        };
        if !roster.asked.iter().any(sent) {
            return false;
        }
        let mate = roster.leave(at);
        let approved = frame([
            ("type", "shutdown_approved".into()),
            ("requestId", request.into()),
            ("from", name.into()),
            ("timestamp", timestamp().into()),
            // The comparator's words for a teammate that has no pane.
            ("paneId", "[invalid id]".into()),
            ("backendType", "in-process".into()),
        ]);
        roster.lead.push(Mail {
            from: name.to_owned(),
            colour: Some(mate.colour),
            summary: None,
            text: approved,
            shutdown: false,
        });
        let gone = frame([
            ("type", "teammate_terminated".into()),
            ("message", format!("{name} has shut down.").into()),
        ]);
        roster.later.push(Mail {
            from: SYSTEM.to_owned(),
            colour: None,
            summary: None,
            text: gone,
            shutdown: false,
        });
        true
    }

    /// The teammate `name` rejects the request `request` for `reason`: the lead is told, and the
    /// teammate goes on (t-reject).
    pub(in super::super) fn reject_shutdown(&self, name: &str, request: &str, reason: &str) {
        let mut roster = self.lock();
        let colour = roster.colour_of(name);
        let rejected = frame([
            ("type", "shutdown_rejected".into()),
            ("requestId", request.into()),
            ("from", name.into()),
            ("reason", reason.into()),
            ("timestamp", timestamp().into()),
        ]);
        roster.lead.push(Mail {
            from: name.to_owned(),
            colour,
            summary: None,
            text: rejected,
            shutdown: false,
        });
    }
}
