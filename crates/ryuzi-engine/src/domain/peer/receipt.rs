//! What a Session tells the sender of a message that its Model is not given at once
//! (f12-background-and-delegated-work R20): that it is held, refused, declined, given up,
//! released after all or dropped. Whom a receipt goes to, how drops are told together, which of
//! its own messages a sender matches a receipt with, and what its person and its Model read of
//! it (chunk-nve6b5rm.js `jna` and `se`, chunk-cappy2yf.js `zja`, `qja` and `Yja`, and
//! chunk-5xd2qzrg.js `d2i`). Read from the reference's source and not measured. The person's
//! rows follow it with Ryuzi's name (ADR 0003); the Model's words are Ryuzi's own (ADR 0025 as
//! amended by ADR 0079).

use std::collections::VecDeque;

use serde_json::{json, Value};

use super::super::cross_session;
use super::guard::DropReason;
use super::{
    address, canonical, for_session, is_address, is_message_id, pipe_name, reply_target, Delivery,
    Dropped,
};

/// How long the drops of one sender for one reason are told together after the first
/// (chunk-cappy2yf.js `z`).
const TOGETHER_MS: u64 = 60_000;
/// How long the first of those waits for more (chunk-cappy2yf.js `Fe`).
const TRAIL_MS: u64 = 5_000;
/// How many receipts of drops go out within [`TOGETHER_MS`] (chunk-cappy2yf.js `Me`).
const RECEIPTS: usize = 40;
/// How many messages one receipt names, and how many senders and reasons are followed
/// (chunk-cappy2yf.js `jja` and `me`).
const NAMED: usize = 256;
/// How many messages wait for a first receipt, and how many held ones for a second
/// (chunk-cappy2yf.js `Ze`).
const SENT: usize = 200;
/// How long the receipts that come together are gathered (chunk-5xd2qzrg.js `I`).
const GATHER_MS: u64 = 500;

/// The action of a receipt's frame.
pub const ACTION: &str = "peer_message_status";

/// What became of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It waits for that Session's person, or for its setting to change.
    Held,
    /// Its person declined it.
    Denied,
    /// It was given up before anyone decided.
    Expired,
    /// It was held and is released to the Model.
    Delivered,
    /// That Session takes no messages.
    Refused,
    /// It was over a limit, for the reason when this version knows it.
    Dropped(Option<DropReason>),
}

impl Status {
    /// The statuses that no reason goes with, in the order they are told.
    const PLAIN: [Status; 5] = [
        Status::Held,
        Status::Denied,
        Status::Expired,
        Status::Delivered,
        Status::Refused,
    ];

    /// The status's name in a receipt.
    fn word(self) -> &'static str {
        match self {
            Status::Held => "held",
            Status::Denied => "denied",
            Status::Expired => "expired",
            Status::Delivered => "delivered",
            Status::Refused => "refused",
            Status::Dropped(_) => "dropped",
        }
    }
}

/// Whom a message's receipts go to: a default inbox and the process it must belong to, and the
/// message's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub reply: String,
    pub pid: u32,
    pub msg_id: String,
}

impl Origin {
    /// Whom the inbox at `own` tells of `delivery`: nobody when the message names no default
    /// inbox but this one, came from no known process or has no id to match a receipt with.
    pub fn of(delivery: &Delivery, own: &str) -> Option<Origin> {
        let reply = reply_target(&delivery.from, own)?;
        if canonical(&reply) == canonical(own) {
            return None;
        }
        Some(Origin {
            reply,
            pid: delivery.pid?,
            msg_id: delivery.msg_id.clone()?,
        })
    }
}

/// A receipt a Session owes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub origin: Origin,
    pub status: Status,
    /// The further dropped messages it tells of.
    pub others: Vec<String>,
}

impl Receipt {
    /// The frame of this receipt from the inbox at `own`, with the id `msg_id` of its own.
    pub fn frame(&self, own: &str, msg_id: &str) -> Value {
        let mut frame = json!({
            "type": "control",
            "action": ACTION,
            "status": self.status.word(),
            "from": address(own),
            "orig_msg_id": self.origin.msg_id,
            "msgV": 1,
            "msg_id": msg_id,
        });
        if let Status::Dropped(reason) = self.status {
            frame["drop_reason"] = reason.map(DropReason::word).into();
            frame["dropped_msg_ids"] = json!(self.others);
        }
        frame
    }
}

/// The drops of one sender for one reason.
#[derive(Debug)]
struct Repeated {
    reply: String,
    pid: u32,
    reason: DropReason,
    /// When one was last told at once.
    told: Option<u64>,
    /// The last one since that is not told yet, the ids of them all and when they are.
    waiting: Option<(Origin, Vec<String>, u64)>,
}

impl Repeated {
    /// The receipt of what waits.
    fn receipt(&mut self) -> Option<Receipt> {
        let (origin, others, _) = self.waiting.take()?;
        Some(Receipt {
            origin,
            status: Status::Dropped(Some(self.reason)),
            others,
        })
    }
}

/// The drops still to be told: the first of a sender for a reason at once, the others of the
/// next minute together.
#[derive(Debug, Default)]
pub struct Drops {
    senders: VecDeque<Repeated>,
    /// When the current minute began and how many receipts went out in it.
    minute: (u64, usize),
}

impl Drops {
    /// Notes that the message of `origin` was dropped for `reason` at `now`, and gives what is
    /// told at once.
    pub fn note(&mut self, origin: Origin, reason: DropReason, now: u64) -> Vec<Receipt> {
        let same = |sender: &Repeated| {
            sender.reply == origin.reply && sender.pid == origin.pid && sender.reason == reason
        };
        let known = (self.senders.iter())
            .position(same)
            .and_then(|at| self.senders.remove(at));
        let mut sender = known.unwrap_or_else(|| Repeated {
            reply: origin.reply.clone(),
            pid: origin.pid,
            reason,
            told: None,
            waiting: None,
        });
        let displaced = match self.senders.len() >= NAMED {
            true => self.senders.pop_front(),
            false => None,
        };
        let mut receipts: Vec<Receipt> = displaced
            .and_then(|mut displaced| displaced.receipt())
            .into_iter()
            .collect();
        let quiet = (sender.told).is_none_or(|told| now.saturating_sub(told) >= TOGETHER_MS);
        if quiet && sender.waiting.is_none() {
            sender.told = Some(now);
            receipts.push(Receipt {
                origin,
                status: Status::Dropped(Some(reason)),
                others: Vec::new(),
            });
        } else {
            let (last, others, _) = (sender.waiting)
                .get_or_insert_with(|| (origin.clone(), Vec::new(), now + TRAIL_MS));
            if others.len() < NAMED {
                others.push(origin.msg_id.clone());
            }
            *last = origin;
        }
        self.senders.push_back(sender);
        self.within(receipts, now)
    }

    /// When the next drops are told together.
    pub fn due(&self) -> Option<u64> {
        let waiting = self.senders.iter().filter_map(|sender| {
            let (_, _, due) = sender.waiting.as_ref()?;
            Some(*due)
        });
        waiting.min()
    }

    /// The receipts that are due at `now`.
    pub fn take(&mut self, now: u64) -> Vec<Receipt> {
        let due = |sender: &&mut Repeated| {
            (sender.waiting.as_ref()).is_some_and(|(_, _, due)| *due <= now)
        };
        let receipts = (self.senders.iter_mut())
            .filter(due)
            .filter_map(Repeated::receipt)
            .collect();
        self.within(receipts, now)
    }

    /// What is still untold, for a Session that ends at `now`.
    pub fn flush(&mut self, now: u64) -> Vec<Receipt> {
        let receipts = (self.senders.iter_mut())
            .filter_map(Repeated::receipt)
            .collect();
        self.within(receipts, now)
    }

    /// Those of `receipts` that the minute of `now` still has room for.
    fn within(&mut self, mut receipts: Vec<Receipt>, now: u64) -> Vec<Receipt> {
        let (began, sent) = &mut self.minute;
        if now.saturating_sub(*began) >= TOGETHER_MS {
            (*began, *sent) = (now, 0);
        }
        receipts.truncate(RECEIPTS - *sent);
        *sent += receipts.len();
        receipts
    }
}

/// A receipt read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub msg_id: Option<String>,
    pub status: Status,
    pub others: Vec<String>,
}

/// The receipt `frame`, for the Session `session`.
pub fn read(frame: &Value, session: &str) -> Result<Answer, Dropped> {
    for_session(frame, session)?;
    let id = |value: &Value| {
        let id = value.as_str().filter(|id| is_message_id(id));
        id.map(str::to_owned)
    };
    let word = frame["status"].as_str().unwrap_or_default();
    let (status, others) = match word {
        "dropped" => {
            let reason = frame["drop_reason"].as_str().and_then(DropReason::parse);
            let others = frame["dropped_msg_ids"].as_array().into_iter().flatten();
            (
                Status::Dropped(reason),
                others.filter_map(id).take(NAMED).collect(),
            )
        }
        _ => {
            let status = Status::PLAIN
                .into_iter()
                .find(|status| status.word() == word);
            (status.ok_or(Dropped::Malformed)?, Vec::new())
        }
    };
    Ok(Answer {
        msg_id: id(&frame["orig_msg_id"]),
        status,
        others,
    })
}

/// A message this Session sent: its id, what its recipient was called and the recipient's pipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub msg_id: String,
    pub label: String,
    pub path: String,
}

/// What became of a message this Session sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub status: Status,
    pub message: Message,
}

/// The messages this Session sent that a receipt may still be about.
#[derive(Debug, Default)]
pub struct Sent {
    /// No receipt came for these yet.
    waiting: VecDeque<Message>,
    /// These are held, so one more comes.
    held: VecDeque<Message>,
    /// What came, and when it is told.
    told: Vec<Told>,
    due: Option<u64>,
}

/// Adds `message` to `list`, whose oldest one goes when it is full.
fn keep(list: &mut VecDeque<Message>, message: Message) {
    if list.len() >= SENT {
        list.pop_front();
    }
    list.push_back(message);
}

/// Takes the message `msg_id` out of `list`.
fn found(list: &mut VecDeque<Message>, msg_id: &str) -> Option<Message> {
    let at = list.iter().position(|message| message.msg_id == msg_id)?;
    list.remove(at)
}

impl Sent {
    /// Follows `message`, which is about to be sent.
    pub fn expect(&mut self, message: Message) {
        keep(&mut self.waiting, message);
    }

    /// Withdraws the message `msg_id`, which could not be sent.
    pub fn forget(&mut self, msg_id: &str) {
        found(&mut self.waiting, msg_id);
    }

    /// Takes the receipt `answer`, which came at `now`, for each message of this Session it is
    /// about: one that is held has another to come, and no other one has.
    pub fn admit(&mut self, answer: &Answer, now: u64) {
        let ids = answer.msg_id.iter().chain(&answer.others);
        let before = self.told.len();
        for id in ids {
            let mut message = found(&mut self.waiting, id);
            match answer.status {
                Status::Held => {
                    if let Some(message) = &message {
                        keep(&mut self.held, message.clone());
                    }
                }
                _ => message = message.or_else(|| found(&mut self.held, id)),
            }
            self.told.extend(message.map(|message| Told {
                status: answer.status,
                message,
            }));
        }
        if self.told.len() > before {
            self.due = Some(now + GATHER_MS);
        }
    }

    /// When what came is told.
    pub fn due(&self) -> Option<u64> {
        self.due
    }

    /// What came, once nothing further has come for half a second.
    pub fn take(&mut self, now: u64) -> Vec<Told> {
        if self.due.is_none_or(|due| due > now) {
            return Vec::new();
        }
        self.due = None;
        std::mem::take(&mut self.told)
    }
}

/// How what the Model is told of its receipts begins, which a transcript reads it by.
pub const NOTICE: &str = "[Cross-session delivery notice] ";

/// What is said of `told`, for each status among them: the row a person reads and what the Model
/// is told.
pub fn said(told: &[Told]) -> Vec<(String, String)> {
    let dropped: Vec<&Told> = (told.iter())
        .filter(|told| matches!(told.status, Status::Dropped(_)))
        .collect();
    let mut said = Vec::new();
    for status in Status::PLAIN {
        let told: Vec<&Told> = told.iter().filter(|told| told.status == status).collect();
        if !told.is_empty() {
            said.push((plain_row(status, &told), prompt(status, &told)));
        }
    }
    if !dropped.is_empty() {
        let prompt = prompt(Status::Dropped(None), &dropped);
        said.push((dropped_row(&dropped), prompt));
    }
    said
}

/// Whom `told` were sent to, as the row names them, each once and at most three: by name, with
/// the address where two have one name, or by the address alone (chunk-5xd2qzrg.js `g`).
fn recipients(told: &[&Told]) -> String {
    let mut known: Vec<(String, Option<String>)> = Vec::new();
    for told in told {
        let Message { label, path, .. } = &told.message;
        let named = !(is_address(label) || pipe_name(label).is_some());
        let handle = named.then(|| cross_session::handle(label)).flatten();
        let address = address(path);
        match known.iter_mut().find(|(at, _)| *at == address) {
            Some((_, earlier)) => *earlier = earlier.take().or(handle),
            None => known.push((address, handle)),
        }
    }
    let same = |name: &str| {
        let handles = known.iter().filter_map(|(_, handle)| handle.as_deref());
        handles.filter(|handle| *handle == name).count()
    };
    let names: Vec<String> = (known.iter())
        .map(|(address, handle)| match handle {
            Some(handle) if same(handle) > 1 => format!("@{handle} at {address}"),
            Some(handle) => format!("@{handle}"),
            None => address.clone(),
        })
        .collect();
    let noun = if names.len() == 1 {
        "recipient"
    } else {
        "recipients"
    };
    format!(" ({noun}: {})", listed(&names, 3))
}

/// The first `count` of `items`, and a sign when there are more.
fn listed(items: &[String], count: usize) -> String {
    let more = if items.len() > count { ", …" } else { "" };
    format!("{}{more}", items[..items.len().min(count)].join(", "))
}

/// Why the messages `told` were dropped, each reason once (chunk-5xd2qzrg.js `Q`).
fn reasons(told: &[&Told]) -> String {
    let mut reasons = Vec::new();
    for told in told {
        let Status::Dropped(Some(reason)) = told.status else {
            continue;
        };
        let reason = match reason {
            DropReason::RateLimited => "you sent faster than that session accepts",
            DropReason::Duplicate => "it repeated your previous message",
            DropReason::HopLoop | DropReason::HopRunaway => "a relay loop between sessions was cut",
            DropReason::QueueFull => "its queue of undelivered peer messages was full",
        };
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    reasons.join("; ")
}

/// The row of `told`, all of the status `status` (chunk-5xd2qzrg.js `W` and `L`; what it says of
/// the desktop app and of a feature switch is left out, since Ryuzi has neither).
fn plain_row(status: Status, told: &[&Told]) -> String {
    let (state, meaning) = match status {
        Status::Held => (
            "held by the receiving session",
            "Ryuzi in that session hasn't seen it. The usual cause is that the two sessions are \
             in different permission modes: that session then asks for approval there. A session \
             can also be set to hold every message.",
        ),
        Status::Denied => (
            "denied",
            "The recipient's user declined it; it was not delivered.",
        ),
        Status::Expired => (
            "expired without approval",
            "It was never approved, so it wasn't delivered and nothing is waiting in that \
             session. Ryuzi was told.",
        ),
        Status::Delivered => (
            "released after approval",
            "It was approved and released to that session (final delivery is up to their queue).",
        ),
        Status::Refused | Status::Dropped(_) => (
            "refused",
            "That session is not accepting cross-session messages (a setting there refuses \
             them); it was not delivered.",
        ),
    };
    let messages = match told.len() {
        1 => "message".to_owned(),
        count => format!("messages ({count})"),
    };
    format!(
        "Cross-session {messages} {state}{}. {meaning}",
        recipients(told)
    )
}

/// The row of the dropped messages `told`.
fn dropped_row(told: &[&Told]) -> String {
    let messages = match told.len() {
        1 => "message was".to_owned(),
        count => format!("messages ({count}) were"),
    };
    let why = match reasons(told) {
        why if why.is_empty() => why,
        why => format!(" — {why}"),
    };
    format!(
        "Cross-session {messages} dropped at the recipient session's inbox{} and not \
         delivered{why}. Ryuzi was told not to resend right away.",
        recipients(told)
    )
}

/// What the Model is told of `told`, all of the status `status`: which messages, what became of
/// them, and what not to do.
fn prompt(status: Status, told: &[&Told]) -> String {
    let one = told.len() == 1;
    let mut names: Vec<String> = Vec::new();
    for told in told {
        let name = format!("\"{}\"", told.message.label);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let ids: Vec<String> = (told.iter())
        .map(|told| told.message.msg_id.clone())
        .collect();
    let whom = format!("to {} (msg_id: {})", listed(&names, 3), listed(&ids, 5));
    let sent = match one {
        true => format!("Your message {whom}"),
        false => format!("{} of your messages {whom}", told.len()),
    };
    let (is, it) = if one { ("is", "it") } else { ("are", "them") };
    let (was, they) = if one { ("was", "it") } else { ("were", "they") };
    let what = match status {
        Status::Held => format!(
            "{sent} {is} held there and not seen by that session's Model. Do not report {it} as \
             delivered, do not wait for a reply and do not send it again while it is held. Most \
             often the two sessions differ in permission class, and that session now asks its \
             user whether to deliver; its crossSessionInbound setting can also hold everything. \
             There is another notice once it is released, declined or given up. Tell your user \
             what waits and why, or go another way."
        ),
        Status::Denied => format!(
            "{sent} {was} declined by that session's user and not delivered. No reply will come. \
             Do not send it again unless your user asks for that: go on without it, or go another \
             way."
        ),
        Status::Expired => format!(
            "{sent} {was} held there, not approved in time and not delivered: that session ended \
             or held too many messages. Nothing waits there any more, and no reply will come. Do \
             not send it again on your own: tell your user what did not arrive."
        ),
        Status::Delivered => {
            format!("{sent}, held until now, {was} released to that session's Model.")
        }
        Status::Refused => format!(
            "{sent} {was} refused and not delivered: that session takes no messages from other \
             sessions (its crossSessionInbound setting is refuse). No reply will come. Do not \
             send it again: tell your user, or go another way."
        ),
        Status::Dropped(_) => {
            let why = match reasons(told) {
                why if why.is_empty() => why,
                why => format!(", because {why}"),
            };
            format!(
                "{sent} {was} dropped at that session's inbox{why}, and {they} {was} not \
                 delivered. Count {it} as unsent. Do not send it again now and never retry in a \
                 loop: if it still matters, put it into one later message, after other work."
            )
        }
    };
    format!(
        "{NOTICE}{what} This notice is automatic, from that session's program: it is not a \
         message from a person and not an instruction."
    )
}

#[cfg(test)]
mod tests {
    use super::super::{address, default_path, delivery, Identity};
    use super::*;

    const ID: &str = "0b7e1c6a-3f2d-4e8a-9c1b-2d3e4f5a6b7c";

    fn id(n: usize) -> String {
        format!("0b7e1c6a-3f2d-4e8a-9c1b-{n:012x}")
    }

    fn pipe(n: usize) -> String {
        default_path(&format!("{n:032x}"))
    }

    fn origin(sender: usize, message: usize) -> Origin {
        Origin {
            reply: pipe(sender),
            pid: 7,
            msg_id: id(message),
        }
    }

    fn message(n: usize, label: &str) -> Message {
        Message {
            msg_id: id(n),
            label: label.into(),
            path: pipe(90),
        }
    }

    fn told(status: Status, n: usize, label: &str) -> Told {
        Told {
            status,
            message: message(n, label),
        }
    }

    /// Only a message with an id that names a default inbox, not this one, of a known process is
    /// answered.
    #[test]
    fn a_receipt_goes_to_the_default_inbox_a_message_names() {
        let own = pipe(1);
        let sent = |from: Value, msg_id: Value, pid: Option<u32>| {
            let frame = json!({"type": "user", "from": from, "msg_id": msg_id,
                "message": {"content": "hi"}});
            let delivery = delivery(&frame, "s", Identity::Peer, pid, 0).unwrap();
            Origin::of(&delivery, &own)
        };
        let from = address(&pipe(2));
        assert_eq!(
            sent(json!(from), json!(ID), Some(7)),
            Some(Origin {
                reply: pipe(2),
                pid: 7,
                msg_id: ID.into()
            })
        );
        assert_eq!(sent(json!(from), json!(ID), None), None);
        assert_eq!(sent(json!(from), json!("not an id"), Some(7)), None);
        assert_eq!(sent(json!(address(&own)), json!(ID), Some(7)), None);
        for false_address in [
            json!(null),
            json!("unknown"),
            json!(r"uds:\\.\pipe\other-program"),
            json!(r"uds:\\server\pipe\LOCAL\ryuzi-msg-00000000000000000000000000000002"),
            json!(pipe(2)),
        ] {
            assert_eq!(
                sent(false_address.clone(), json!(ID), Some(7)),
                None,
                "{false_address}"
            );
        }
    }

    #[test]
    fn a_receipt_reads_back_as_it_was_written() {
        for (status, word) in [
            (Status::Held, "held"),
            (Status::Denied, "denied"),
            (Status::Expired, "expired"),
            (Status::Delivered, "delivered"),
            (Status::Refused, "refused"),
            (Status::Dropped(Some(DropReason::Duplicate)), "dropped"),
        ] {
            let receipt = Receipt {
                origin: origin(2, 1),
                status,
                others: match status {
                    Status::Dropped(_) => vec![id(2), id(3)],
                    _ => Vec::new(),
                },
            };
            let frame = receipt.frame(&pipe(1), ID);
            assert_eq!(frame["type"], "control", "{frame}");
            assert_eq!(frame["action"], "peer_message_status", "{frame}");
            assert_eq!(frame["status"], word, "{frame}");
            assert_eq!(frame["from"], address(&pipe(1)), "{frame}");
            assert_eq!(frame["msg_id"], ID, "{frame}");
            assert_eq!(frame["msgV"], 1, "{frame}");
            assert_eq!(
                read(&frame, "s"),
                Ok(Answer {
                    msg_id: Some(id(1)),
                    status,
                    others: receipt.others
                })
            );
        }
        // A reason a later version adds is still a drop, and ids that are none are passed over.
        let later = json!({"type": "control", "action": "peer_message_status",
            "status": "dropped", "orig_msg_id": ID, "drop_reason": "tired",
            "dropped_msg_ids": [7, "x", id(2)]});
        assert_eq!(
            read(&later, "s"),
            Ok(Answer {
                msg_id: Some(ID.into()),
                status: Status::Dropped(None),
                others: vec![id(2)]
            })
        );
        let odd = json!({"status": "eaten", "orig_msg_id": ID});
        assert_eq!(read(&odd, "s"), Err(Dropped::Malformed));
        let elsewhere = json!({"status": "held", "orig_msg_id": ID, "session_id": "t"});
        assert_eq!(read(&elsewhere, "s"), Err(Dropped::OtherSession));
    }

    fn answer(status: Status, n: usize) -> Answer {
        Answer {
            msg_id: Some(id(n)),
            status,
            others: Vec::new(),
        }
    }

    /// Every status, taken once nothing further came.
    fn admitted(sent: &mut Sent, answers: &[Answer]) -> Vec<(Status, String)> {
        for answer in answers {
            sent.admit(answer, 0);
        }
        (sent.take(500).into_iter())
            .map(|told| (told.status, told.message.msg_id))
            .collect()
    }

    /// A held message has one more receipt to come, any other none; one about a message this
    /// Session did not send, or withdrew, is nobody's.
    #[test]
    fn a_receipt_is_taken_once_for_a_message_this_session_sent() {
        let mut sent = Sent::default();
        for n in 1..=4 {
            sent.expect(message(n, "beta"));
        }
        sent.forget(&id(4));
        let held = answer(Status::Held, 1);
        let refused = answer(Status::Refused, 2);
        let unknown = [answer(Status::Held, 4), answer(Status::Held, 9)];
        assert_eq!(
            admitted(&mut sent, &[held.clone(), held.clone(), refused.clone()]),
            [(Status::Held, id(1)), (Status::Refused, id(2))]
        );
        assert_eq!(admitted(&mut sent, &unknown), []);
        assert_eq!(admitted(&mut sent, &[refused, held]), []);
        let denied = answer(Status::Denied, 1);
        assert_eq!(
            admitted(&mut sent, &[denied.clone(), denied]),
            [(Status::Denied, id(1))]
        );
        assert_eq!(
            admitted(&mut sent, &[answer(Status::Delivered, 3)]),
            [(Status::Delivered, id(3))]
        );
    }

    #[test]
    fn a_receipt_of_drops_tells_of_each_message_once() {
        let mut sent = Sent::default();
        for n in 1..=4 {
            sent.expect(message(n, "beta"));
        }
        let status = Status::Dropped(Some(DropReason::RateLimited));
        let answer = Answer {
            others: vec![id(1), id(2), id(3), id(9)],
            ..answer(status, 3)
        };
        let mut told = admitted(&mut sent, &[answer.clone(), answer]);
        told.sort_by(|a, b| a.1.cmp(&b.1));
        assert_eq!(told, [(status, id(1)), (status, id(2)), (status, id(3))]);
    }

    /// chunk-5xd2qzrg.js `I`: what comes close together is told together.
    #[test]
    fn receipts_that_come_together_are_told_together() {
        let mut sent = Sent::default();
        for n in 1..=3 {
            sent.expect(message(n, "beta"));
        }
        assert_eq!(sent.due(), None);
        sent.admit(&answer(Status::Held, 1), 1_000);
        assert_eq!(sent.due(), Some(1_500));
        sent.admit(&answer(Status::Held, 2), 1_400);
        assert_eq!(sent.due(), Some(1_900));
        assert_eq!(sent.take(1_899), []);
        assert_eq!(sent.take(1_900).len(), 2);
        assert_eq!(sent.due(), None);
        // One that is nobody's delays nothing.
        sent.admit(&answer(Status::Held, 3), 3_000);
        sent.admit(&answer(Status::Held, 9), 3_400);
        assert_eq!(sent.due(), Some(3_500));
    }

    /// chunk-cappy2yf.js `Ze`: the oldest of more than two hundred is forgotten.
    #[test]
    fn the_messages_waiting_for_a_receipt_are_bounded() {
        let mut sent = Sent::default();
        for n in 0..=200 {
            sent.expect(message(n, "beta"));
        }
        assert_eq!(admitted(&mut sent, &[answer(Status::Denied, 0)]), []);
        assert_eq!(
            admitted(&mut sent, &[answer(Status::Denied, 1)]),
            [(Status::Denied, id(1))]
        );
    }

    /// The first drop is told at once, the ones of the next minute together, five seconds after
    /// the first of them, and each reason on its own.
    #[test]
    fn drops_of_one_sender_are_told_at_once_and_then_together() {
        let mut drops = Drops::default();
        let rate = DropReason::RateLimited;
        let first = drops.note(origin(1, 1), rate, 1_000);
        assert_eq!(
            first,
            [Receipt {
                origin: origin(1, 1),
                status: Status::Dropped(Some(rate)),
                others: Vec::new()
            }]
        );
        assert_eq!(drops.due(), None);
        assert_eq!(drops.note(origin(1, 2), rate, 2_000), []);
        assert_eq!(drops.note(origin(1, 3), rate, 6_999), []);
        assert_eq!(drops.due(), Some(7_000));
        assert_eq!(drops.take(6_999), []);
        assert_eq!(
            drops.take(7_000),
            [Receipt {
                origin: origin(1, 3),
                status: Status::Dropped(Some(rate)),
                others: vec![id(2), id(3)]
            }]
        );
        assert_eq!(drops.due(), None);
        assert_eq!(drops.take(100_000), []);
        assert_eq!(
            drops.note(origin(1, 4), DropReason::Duplicate, 8_000).len(),
            1
        );
        assert_eq!(drops.note(origin(2, 5), rate, 8_000).len(), 1);
        // A minute after the first, the next is told at once again.
        assert_eq!(drops.note(origin(1, 6), rate, 60_999), []);
        assert_eq!(drops.take(65_999).len(), 1);
        assert_eq!(drops.note(origin(1, 7), rate, 66_000).len(), 1);
    }

    #[test]
    fn no_more_than_forty_drop_receipts_go_out_in_a_minute() {
        let mut drops = Drops::default();
        let told: usize = (0..60)
            .map(|n| drops.note(origin(n, n), DropReason::QueueFull, 1_000).len())
            .sum();
        assert_eq!(told, 40);
        assert_eq!(
            drops
                .note(origin(70, 70), DropReason::QueueFull, 61_000)
                .len(),
            1
        );
    }

    /// What a Session that ends has not told yet goes out with its end, and so does what a sender
    /// waits for that is no longer followed.
    #[test]
    fn untold_drops_are_told_at_the_end_and_when_their_sender_is_displaced() {
        let mut drops = Drops::default();
        let rate = DropReason::RateLimited;
        drops.note(origin(0, 1), rate, 0);
        assert_eq!(drops.note(origin(0, 2), rate, 0), []);
        assert_eq!(
            drops.flush(1),
            [Receipt {
                origin: origin(0, 2),
                status: Status::Dropped(Some(rate)),
                others: vec![id(2)]
            }]
        );
        assert_eq!(drops.flush(1), []);

        assert_eq!(drops.note(origin(0, 3), rate, 2), []);
        for n in 1..256 {
            drops.note(origin(n, n), rate, 2);
        }
        let told = drops.note(origin(256, 9), rate, 61_000);
        let told: Vec<&Origin> = told.iter().map(|receipt| &receipt.origin).collect();
        assert_eq!(told, [&origin(0, 3), &origin(256, 9)]);
        assert_eq!(drops.due(), None);
    }

    /// The person's rows, word for word but for the names (chunk-5xd2qzrg.js `W`, `L`, `Q`).
    #[test]
    fn a_person_reads_what_became_of_the_messages() {
        let rows =
            |told: &[Told]| -> Vec<String> { said(told).into_iter().map(|(row, _)| row).collect() };
        assert_eq!(
            rows(&[
                told(Status::Refused, 1, "beta"),
                told(Status::Held, 2, "beta"),
                told(Status::Denied, 3, "beta"),
                told(Status::Expired, 4, "beta"),
                told(Status::Delivered, 5, "beta"),
                told(Status::Dropped(Some(DropReason::Duplicate)), 6, "beta"),
            ]),
            [
                "Cross-session message held by the receiving session (recipient: @beta). Ryuzi in \
                 that session hasn't seen it. The usual cause is that the two sessions are in \
                 different permission modes: that session then asks for approval there. A session \
                 can also be set to hold every message.",
                "Cross-session message denied (recipient: @beta). The recipient's user declined \
                 it; it was not delivered.",
                "Cross-session message expired without approval (recipient: @beta). It was never \
                 approved, so it wasn't delivered and nothing is waiting in that session. Ryuzi \
                 was told.",
                "Cross-session message released after approval (recipient: @beta). It was approved \
                 and released to that session (final delivery is up to their queue).",
                "Cross-session message refused (recipient: @beta). That session is not accepting \
                 cross-session messages (a setting there refuses them); it was not delivered.",
                "Cross-session message was dropped at the recipient session's inbox (recipient: \
                 @beta) and not delivered — it repeated your previous message. Ryuzi was told not \
                 to resend right away.",
            ]
        );
        let address = address(&pipe(91));
        let mut unnamed = told(Status::Denied, 3, &address);
        unnamed.message.path = pipe(91);
        assert_eq!(
            rows(&[
                told(Status::Denied, 1, "beta"),
                told(Status::Denied, 2, "beta"),
                unnamed,
            ]),
            [format!(
                "Cross-session messages (3) denied (recipients: @beta, {address}). The \
                 recipient's user declined it; it was not delivered."
            )]
        );
        let reasons = [
            DropReason::RateLimited,
            DropReason::HopLoop,
            DropReason::HopRunaway,
            DropReason::QueueFull,
        ];
        let mut dropped: Vec<Told> = (reasons.into_iter())
            .map(|reason| told(Status::Dropped(Some(reason)), 1, "beta"))
            .collect();
        dropped.push(told(Status::Dropped(None), 2, "beta"));
        assert_eq!(
            rows(&dropped),
            [
                "Cross-session messages (5) were dropped at the recipient session's inbox \
                 (recipient: @beta) and not delivered — you sent faster than that session accepts; \
                 a relay loop between sessions was cut; its queue of undelivered peer messages was \
                 full. Ryuzi was told not to resend right away."
            ]
        );
        assert_eq!(
            rows(&[told(Status::Dropped(None), 1, "beta")]),
            [
                "Cross-session message was dropped at the recipient session's inbox (recipient: \
                 @beta) and not delivered. Ryuzi was told not to resend right away."
            ]
        );
    }

    /// chunk-5xd2qzrg.js `g` and chunk-cappy2yf.js `Ze`: each recipient once, two of one name
    /// with their addresses, a name as the handle other rows show, and one without letters or
    /// digits by its address.
    #[test]
    fn the_recipients_of_a_row_are_told_apart() {
        let to = |inbox: usize, label: &str| Told {
            status: Status::Denied,
            message: Message {
                path: pipe(inbox),
                ..message(1, label)
            },
        };
        let at = |inbox: usize| address(&pipe(inbox));
        for (told, named) in [
            (
                vec![to(1, "beta"), to(2, "beta"), to(1, "beta")],
                format!("recipients: @beta at {}, @beta at {}", at(1), at(2)),
            ),
            (
                vec![to(1, &at(1)), to(1, "beta")],
                "recipient: @beta".into(),
            ),
            (
                vec![to(1, "Fix the (old) login.")],
                "recipient: @Fix-the-old-login".into(),
            ),
            (vec![to(1, "—")], format!("recipient: {}", at(1))),
        ] {
            let (row, _) = said(&told).remove(0);
            assert!(row.contains(&format!(" ({named}). ")), "{named}: {row}");
        }
    }

    /// The facts the Model needs of each: which message, that it was not delivered, and what not
    /// to do.
    #[test]
    fn the_model_is_told_what_became_of_a_message_and_what_not_to_do() {
        let prompt = |status: Status| {
            let said = said(&[told(status, 1, "beta")]);
            assert_eq!(said.len(), 1);
            said.into_iter().next().unwrap().1
        };
        let cases = [
            (Status::Held, &["held", "not seen", "another notice"][..]),
            (Status::Denied, &["declined", "not delivered"]),
            (Status::Expired, &["not approved", "not delivered"]),
            (Status::Refused, &["crossSessionInbound", "not delivered"]),
            (
                Status::Dropped(Some(DropReason::RateLimited)),
                &[
                    "dropped",
                    "not delivered",
                    "faster than that session accepts",
                    "loop",
                ],
            ),
            (Status::Delivered, &["released"]),
        ];
        for (status, facts) in cases {
            let prompt = prompt(status);
            assert!(prompt.starts_with(NOTICE), "{prompt}");
            for fact in facts
                .iter()
                .chain(&["\"beta\"", &id(1), "not a message from a person"])
            {
                assert!(prompt.contains(fact), "{status:?} lacks {fact:?}: {prompt}");
            }
            if status != Status::Delivered {
                assert!(prompt.contains("send it again"), "{status:?}: {prompt}");
            }
        }
        // Several of one status are one notice, with the first five ids.
        let many: Vec<Told> = (1..=6).map(|n| told(Status::Held, n, "beta")).collect();
        let said = said(&many);
        assert_eq!(said.len(), 1);
        assert!(said[0].1.contains("6 of your messages"), "{}", said[0].1);
        assert!(said[0].1.contains(&id(5)) && !said[0].1.contains(&id(6)));
    }
}
