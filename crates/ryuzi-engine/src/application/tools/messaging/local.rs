//! The other Sessions of this machine that a message can reach: what ListAgents and
//! /list-agents show of them, and what SendMessage sends to one (F12 R20; the comparator's
//! chunk-wyfs82a7.js `gxc` and `Mna`, chunk-nkgzbsyw.js's local-session and ambiguous branches
//! and chunk-p71w9t4m.js). Read from the reference's source and not measured. A sent message and
//! its answer are prose the Model reads, so they are Ryuzi's own (ADR 0025 as amended by ADR
//! 0079); the first sentence of an ambiguous answer and the rows a person reads follow the
//! reference with Ryuzi's name.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{age, digest, Identity};
use crate::domain::cross_session::{self, Class, Inbound, PeerSession, Recipient};
use crate::domain::peer::receipt;
use crate::domain::peer::{self, Unsent};
use crate::domain::turn::is_blank;

/// How many characters of a message stand for the summary it was sent without
/// (chunk-nkgzbsyw.js, `zi(e.message,50)`).
const SUMMARY: usize = 50;

/// The other Sessions of this machine and this Session's own inbox.
pub trait Peers: Send + Sync {
    /// The other live Sessions that take messages.
    fn sessions(&self) -> Vec<PeerSession>;
    /// This Session's registered name and inbox pipe, when it has an inbox.
    fn own(&self) -> Option<Own>;
    /// This Session's explicit `crossSessionInbound` value, which decides who reads a notice.
    fn inbound(&self) -> Option<Inbound>;
    /// Sends `frame` to the inbox at `path`.
    fn send(&self, path: &str, frame: &Value) -> Result<(), Unsent>;
    /// Follows the message `msg_id` to the Session `label` at `path`, which is about to be sent.
    /// Whether that Session can tell this one what becomes of it.
    fn expect_receipt(&self, msg_id: &str, label: &str, path: &str) -> bool;
    fn forget_receipt(&self, msg_id: &str);
    /// Records this Session's request `msg_id` to be told when the Session `label` at `path` is
    /// next idle. `refused` when this Session takes no inbound traffic, `cap` when it waits for
    /// as many as it can.
    fn expect_idle(&self, msg_id: &str, label: &str, path: &str) -> Result<(), &'static str>;
    fn forget_idle(&self, msg_id: &str);
    /// A new message id, a UUID.
    fn message_id(&self) -> String;
}

/// This Session as other Sessions know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub name: String,
    pub path: String,
}

pub type SharedPeers = Arc<dyn Peers>;

/// The ref of the Session whose inbox is the pipe `path` (chunk-z91079e9.js `pin`).
pub(super) fn reference(path: &str) -> String {
    digest(&format!("session:{path}"))[..6].to_owned()
}

/// The other Sessions `port` lists, each with its ref.
pub fn sessions(port: &dyn Peers) -> Vec<PeerSession> {
    let mut peers = port.sessions();
    for peer in &mut peers {
        peer.reference = reference(&peer.path);
    }
    peers
}

/// This Session as `port` registered it.
pub(super) fn identity(port: &dyn Peers) -> Option<Identity> {
    port.own().map(|own| Identity {
        reference: reference(&own.path),
        name: own.name,
    })
}

/// How long ago a Session started at `started_ms`, as a listing gives an age.
fn started(started_ms: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let elapsed = now.saturating_sub(u128::from(started_ms));
    age(Duration::from_millis(u64::try_from(elapsed).unwrap_or(0)))
}

/// The other Sessions' rows in ListAgents (chunk-wyfs82a7.js `be`).
pub(super) fn tool_section(peers: &[PeerSession]) -> String {
    let rows: Vec<String> = peers
        .iter()
        .map(|peer| {
            let mut row = format!("  {} [{}]", peer.name, peer.reference);
            for field in [&peer.kind, &peer.status].into_iter().flatten() {
                row.push_str("  ·  ");
                row.push_str(field);
            }
            format!("{row}  ·  started {} ago", started(peer.started_ms))
        })
        .collect();
    format!("Peer sessions ({}):\n{}", rows.len(), rows.join("\n"))
}

/// The other Sessions' rows in /list-agents, which the person reads (chunk-wyfs82a7.js `Le`).
pub(super) fn command_section(peers: &[PeerSession]) -> String {
    let rows: Vec<String> = peers
        .iter()
        .map(|peer| {
            let folder = match peer.cwd.as_str() {
                "" => "(unknown directory)",
                folder => folder,
            };
            format!(
                "  [{}]  ·  {}  ·  {folder}  ·  started {} ago",
                peer.status.as_deref().unwrap_or("unknown"),
                peer.name,
                started(peer.started_ms)
            )
        })
        .collect();
    format!(
        "Other Ryuzi sessions ({}):\n{}",
        rows.len(),
        rows.join("\n")
    )
}

/// A recipient on this machine.
pub(super) struct Target {
    pub(super) label: String,
    pub(super) path: String,
    pub(super) idle_notices: bool,
}

/// Whom `to` names on this machine: a `uds:` address, which a received message's sender is
/// replied to at, or the pipe it names (chunk-sgwgm3b0.js `Ok`), a peer, or the answer that says
/// which peers could be meant; None when it names none.
pub(super) fn target(peers: &[PeerSession], to: &str) -> Option<Result<Target, String>> {
    let address = to.strip_prefix("uds:").map(peer::decoded);
    if let Some(path) = address.or_else(|| peer::pipe_name(to).map(|_| to.to_owned())) {
        let idle_notices = (peers.iter())
            .find(|listed| listed.path == path)
            .is_none_or(|listed| listed.idle_notices);
        return Some(Ok(Target {
            label: to.to_owned(),
            path,
            idle_notices,
        }));
    }
    match cross_session::resolve(peers, to) {
        Recipient::One(found) => Some(Ok(Target {
            label: found.name.clone(),
            path: found.path.clone(),
            idle_notices: found.idle_notices,
        })),
        Recipient::Several {
            candidates,
            total,
            prefix,
        } => Some(Err(several(to, &candidates, total, prefix))),
        Recipient::None => None,
    }
}

/// The answer to a `to` that does not name one peer: how many could be meant, each with its ref,
/// and how to send again.
fn several(to: &str, candidates: &[&PeerSession], total: usize, prefix: bool) -> String {
    let first = match (total, prefix) {
        (1, _) => {
            format!(
                "No agent is named '{to}' exactly. Send again with the ref to confirm you mean:"
            )
        }
        (_, true) => format!(
            "'{to}' matches {total} agents by prefix. Send again with the ref of the one you mean:"
        ),
        (_, false) => {
            format!("{total} agents are named '{to}'. Send again with the ref of the one you mean:")
        }
    };
    let mut lines = vec![first];
    lines.extend(candidates.iter().map(|found| {
        format!(
            "  {} [{}] — Ryuzi session, on this machine",
            found.name, found.reference
        )
    }));
    if total > candidates.len() {
        lines.push(format!(
            "  …and {} more — use ListAgents to see them all.",
            total - candidates.len()
        ));
    }
    if total == 1 {
        let found = candidates[0];
        lines.push(format!(
            "e.g. {{\"to\": \"{} [{}]\", ...}}",
            found.name, found.reference
        ));
    }
    lines.join("\n")
}

/// The one-line summary of `message`, when the call gave none.
fn summary(given: Option<&str>, message: &str) -> String {
    if let Some(given) = given.filter(|given| !given.is_empty()) {
        return given.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    let line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SUMMARY) {
        Some(_) => format!("{}…", line.chars().take(SUMMARY - 1).collect::<String>()),
        None => line,
    }
}

/// How the answer to a subscription alone ends, after the Session's name.
const HERE: &str = " is another Ryuzi session on this machine)";

/// What SendMessage asked of a peer.
pub(super) struct Request<'a> {
    pub(super) message: &'a str,
    pub(super) summary: Option<&'a str>,
    pub(super) notify: bool,
    /// A sub-agent sends: it goes under the Session's address, and it cannot subscribe.
    pub(super) child: bool,
    /// The Session's permission-mode class.
    pub(super) class: Class,
}

/// Why no idle subscription was made, as the Model is told and as the row says it.
fn unsubscribed(reason: &str, label: &str) -> (String, String) {
    let row = format!(
        "The idle subscription for {label} could not be set up; you will not be told when it goes \
         idle."
    );
    let (model, row) = match reason {
        "child" => (
            "only this session's main conversation can subscribe.",
            "No idle subscription was made (only the main conversation can subscribe).".to_owned(),
        ),
        "inbox" => (
            "notify_when_idle needs this session to have a messaging inbox, and it has none: no \
             notice will arrive.",
            row,
        ),
        "refused" => (
            "notify_when_idle: this session takes no messages from other sessions \
             (crossSessionInbound is refuse), so no notice could reach it: nothing was subscribed.",
            row,
        ),
        "self" => (
            "notify_when_idle: that address is this session: nothing was subscribed.",
            "That address is this session; no idle subscription.".to_owned(),
        ),
        "unsupported" => (
            "notify_when_idle: that session sends no idle notices: nothing was subscribed. Send \
             it a message and wait for its reply instead.",
            format!("{label} runs a version without idle notices; no idle subscription."),
        ),
        "gone" => (
            "notify_when_idle: no session is listening at that address any more: nothing was \
             subscribed.",
            format!("No session is listening at {label}'s address any more; no idle subscription."),
        ),
        "cap" => (
            "notify_when_idle: this session already waits for as many idle notices as it can \
             hold: nothing was subscribed.",
            row,
        ),
        _ => (
            "notify_when_idle: the subscription could not be sent: no notice will arrive.",
            row,
        ),
    };
    (model.to_owned(), row)
}

/// Asks `target` to tell this Session when it is next idle.
fn subscribe(port: &dyn Peers, target: &Target, request: &Request) -> Result<(), &'static str> {
    if request.child {
        return Err("child");
    }
    let own = port.own().ok_or("inbox")?;
    if peer::canonical(&own.path) == peer::canonical(&target.path) {
        return Err("self");
    }
    if !target.idle_notices {
        return Err("unsupported");
    }
    let msg_id = port.message_id();
    port.expect_idle(&msg_id, &target.label, &target.path)?;
    let frame = cross_session::idle_frame(&msg_id, &peer::address(&own.path), request.class);
    port.send(&target.path, &frame).map_err(|unsent| {
        port.forget_idle(&msg_id);
        match unsent {
            Unsent::Gone(_) => "gone",
            _ => "send",
        }
    })
}

/// What is said of the subscription to the Session `label` that was made: who will read its
/// notice, as this Session's `crossSessionInbound` decides (chunk-p71w9t4m.js `_`).
fn subscribed(label: &str, inbound: Option<Inbound>) -> String {
    let reader = match inbound {
        Some(Inbound::Accept) => "",
        Some(_) => {
            ", but this session holds what other sessions send (crossSessionInbound is hold), so \
             your user is shown it, not you"
        }
        None => {
            ", if that session runs in this session's permission class; otherwise your user is \
             shown it, not you"
        }
    };
    format!(
        "Subscribed: one notice comes here when \"{label}\" is next idle or exits{reader}. Do not \
         poll or wait for it; carry on."
    )
}

/// Why the message to the Session `label` was not sent, and that the subscription asked for with
/// it (`notify`) was not made either (chunk-nkgzbsyw.js's local-session branch and `st`).
fn unsent(label: &str, why: &Unsent, notify: bool) -> String {
    let mut text = match why {
        Unsent::Gone(_) => format!(
            "Failed to send to {label}: that session may have just exited. Call ListAgents to see \
             who is reachable now."
        ),
        Unsent::Busy(_) => format!(
            "Failed to send to {label}: that session is busy or could not be checked just now. \
             Send to the same name again shortly."
        ),
        Unsent::Other(why) => format!("Failed to send to {label}: {why}"),
    };
    if notify {
        text.push_str(
            "\nNothing was subscribed either: the idle subscription is only made once the message \
             is sent.",
        );
    }
    text
}

/// Sends what `request` asks to `target` and gives the SendMessage answer: whether anything was
/// done, what, and the sent message's id. The message goes first, and the subscription only once
/// it is sent (chunk-nkgzbsyw.js).
pub(super) fn send(port: &dyn Peers, target: &Target, request: &Request) -> String {
    let own = port.own();
    let label = &target.label;
    if own
        .as_ref()
        .is_some_and(|own| peer::canonical(&own.path) == peer::canonical(&target.path))
    {
        return failed(
            "Not sent: that address is this session, so a message to it would reach you.",
        );
    }
    let mut lines = Vec::new();
    let mut sent = None;
    if !is_blank(request.message) {
        let msg_id = port.message_id();
        let from = own.as_ref().map(|own| peer::address(&own.path));
        let name = own.as_ref().map(|own| own.name.as_str());
        let content = cross_session::wrap(from.as_deref(), name, request.class, request.message);
        let frame = cross_session::message_frame(&msg_id, from.as_deref(), &content);
        let followed = port.expect_receipt(&msg_id, label, &target.path);
        if let Err(error) = port.send(&target.path, &frame) {
            port.forget_receipt(&msg_id);
            return failed(&unsent(label, &error, request.notify));
        }
        sent = Some(msg_id);
        // chunk-mpdhw2cq.js `dQi`.
        let (after, comes) = match followed {
            true => (
                format!(
                    "a notice that begins with {} comes here if that session holds, refuses or \
                     drops it. Do not wait for one, and never treat silence as agreement.",
                    receipt::NOTICE.trim_end()
                ),
                "a reply or such a notice",
            ),
            false => (
                "that session may hold it for its user's approval or refuse it, and nothing \
                 reports back, so never treat silence as agreement."
                    .to_owned(),
                "a reply",
            ),
        };
        let mut line = format!(
            "“{}” → {label} — another Ryuzi session on this machine. It is in that session's \
             inbox, not yet read by its Model: {after}",
            summary(request.summary, request.message)
        );
        if request.child {
            line.push_str(&format!(
                " It went under this session's address: {comes} comes to this session's main \
                 conversation, not to you."
            ));
        }
        lines.push(line);
    }
    let mut success = sent.is_some();
    if request.notify {
        match subscribe(port, target, request) {
            Ok(()) => {
                success = true;
                let line = subscribed(label, port.inbound());
                lines.push(match sent {
                    Some(_) => line,
                    None => format!("{line} ({label}{HERE}"),
                });
            }
            Err(reason) => {
                let (model, _) = unsubscribed(reason, label);
                lines.push(match sent {
                    Some(_) => {
                        format!("The message was sent, but no idle subscription was made: {model}")
                    }
                    None => format!("{model} ({label}{HERE}"),
                });
            }
        }
    }
    let mut answer = json!({"success": success, "message": lines.join("\n")});
    if let Some(msg_id) = sent {
        answer["msg_id"] = msg_id.into();
    }
    answer.to_string()
}

/// The answer that nothing was done, with `message`.
pub(super) fn failed(message: &str) -> String {
    json!({"success": false, "message": message}).to_string()
}

/// The rows under a SendMessage call whose answer is `message`, which the person reads
/// (chunk-nkgzbsyw.js, each answer's `display`), or None when it answers no send to a peer.
pub(super) fn shown(message: &str) -> Option<String> {
    let mut lines = message.lines();
    let first = lines.next()?;
    if let Some(row) = shown_several(first, message) {
        return Some(row);
    }
    let mut rows = Vec::new();
    let rest = match first.split_once(" — another Ryuzi session on this machine") {
        Some((head, _)) if head.starts_with('“') => {
            let at = head.rfind("” → ")?;
            let (summary, label) = head.split_at(at + "” → ".len());
            rows.push(format!(
                "{summary}sent to {label} — another Ryuzi session on this machine"
            ));
            lines.next()
        }
        _ => Some(first),
    };
    if let Some(line) = rest {
        rows.push(shown_subscription(line, message)?);
    }
    Some(rows.join("\n"))
}

/// The row for the line `line` of an answer about its idle subscription.
fn shown_subscription(line: &str, message: &str) -> Option<String> {
    let subscribed = "Subscribed: one notice comes here when \"";
    if let Some(rest) = line.strip_prefix(subscribed) {
        let label = rest.split_once("\" is next idle")?.0;
        let mut row = format!("You will be told here when {label} is next idle.");
        if !message.starts_with('“') {
            row.push_str(" (another Ryuzi session on this machine)");
        }
        return Some(row);
    }
    let reason = line
        .strip_prefix("The message was sent, but no idle subscription was made: ")
        .unwrap_or(line);
    let reasons = [
        "child",
        "inbox",
        "refused",
        "self",
        "unsupported",
        "gone",
        "cap",
        "send",
    ];
    // The Session is named where its message was sent, or after the reason of a subscription
    // alone.
    let sent = message
        .strip_prefix('“')
        .and_then(|head| head.split_once(" — another Ryuzi session"))
        .and_then(|(head, _)| head.rsplit_once("” → "))
        .map(|(_, label)| label);
    reasons.into_iter().find_map(|name| {
        let rest = reason.strip_prefix(&unsubscribed(name, "").0)?;
        if rest.is_empty() {
            return Some(unsubscribed(name, sent?).1);
        }
        let label = rest.strip_prefix(" (")?.strip_suffix(HERE)?;
        let row = unsubscribed(name, label).1;
        Some(match name {
            "gone" => row,
            _ => format!("{row} (another Ryuzi session on this machine)"),
        })
    })
}

/// The row for an answer whose first line `first` says that nothing was sent, since more than
/// one peer could be meant.
fn shown_several(first: &str, message: &str) -> Option<String> {
    let names: Vec<&str> = message
        .lines()
        .filter_map(|line| line.strip_suffix(" — Ryuzi session, on this machine"))
        .filter_map(|line| Some(line.trim_start().rsplit_once(" [")?.0))
        .collect();
    let listed = names
        .iter()
        .map(|name| format!("'{name}' on this machine"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = if message.contains("\n  …and ") {
        ", …"
    } else {
        ""
    };
    if let Some(to) = first
        .strip_prefix("No agent is named '")
        .and_then(|rest| rest.split_once("' exactly."))
        .map(|(to, _)| to)
    {
        let name = names.first()?;
        return Some(format!(
            "Not sent — no agent is named '{to}' exactly; asked Ryuzi to confirm it means \
             '{name}'."
        ));
    }
    if let Some((to, rest)) = first
        .strip_prefix('\'')
        .and_then(|rest| rest.split_once("' matches "))
    {
        let total = rest.split_once(" agents by prefix.")?.0;
        return Some(format!(
            "Not sent — '{to}' matches {total} agents by prefix ({listed}{more}); asked Ryuzi to \
             pick one."
        ));
    }
    let (total, rest) = first.split_once(" agents are named '")?;
    total.parse::<usize>().ok()?;
    let to = rest.split_once("'. Send again")?.0;
    Some(format!(
        "Not sent — {total} agents are named '{to}' ({listed}{more}); asked Ryuzi to pick one."
    ))
}

#[cfg(test)]
mod tests;
