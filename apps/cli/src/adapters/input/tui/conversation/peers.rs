//! Messages of the machine's other Sessions in the shell (f12-background-and-delegated-work
//! R20): the messages this Session's inbox admits go to the Model, wait for review or are
//! dropped as `crossSessionInbound` and the permission classes say (`domain::cross_session`),
//! and the idle notices it asked for draw a row and reach the Model. The comparator's
//! chunk-cktbc012.js, chunk-7efwbsvy.js (the rows, the review and the notices),
//! chunk-9pcrr9y5.js and chunk-507xrg0c.js (a received message's row). Read from the source and
//! not measured; the sentences a person reads follow it with Ryuzi's name (ADR 0001, 0003).
//!
//! A message joins a running Turn after its tool results, or starts one of its own. The sender of
//! one that waits for review, or that the Model is not given, is told so by a receipt; what this
//! Session's own messages came to draws a row and reaches the Model as an idle notice does.

use std::collections::VecDeque;
use std::sync::LazyLock;

use regex::Regex;

use super::super::peer_review::{Body, Review};
use super::super::wrap;
use super::*;
use crate::adapters::output::daemon::{InboxHandle, LocalPeers};
use crate::adapters::output::{process, settings};
use crate::application::tools::WaitingPrompt;
use crate::domain::agent_message;
use crate::domain::cross_session::{self, Cause, Class, Verdict};
use crate::domain::peer::guard::{DropReason, Guard, Incoming};
use crate::domain::peer::receipt::{self, Status};
use crate::domain::peer::{self, Delivery, Identity, IdleNotice};

/// How many messages wait for review; a further one drops the oldest (chunk-cktbc012.js `E`).
const HELD: usize = 100;
/// The widest preview of a held message in its row (chunk-sgwgm3b0.js `psl`).
const PREVIEW: usize = 120;
/// The most lines of a held message its review shows, and the most cells of each.
const BODY: usize = 8;
const BODY_CELLS: usize = 72;
/// How often the shell looks again at what still waits.
const RECHECK: Duration = Duration::from_millis(500);

/// A message held for review.
struct Held {
    id: u64,
    message: Delivery,
    class: Option<Class>,
    cause: Cause,
    /// The setting and the mode deliver it by now, and only the guard keeps it back.
    queued: bool,
}

/// What this Session's inbox brought that its Model does not have yet.
pub(super) struct Desk {
    inbox: InboxHandle,
    /// Accepted messages' contents, oldest first.
    messages: VecDeque<String>,
    guard: Guard,
    /// What the Model is told of the idle notices and the receipts that arrived.
    notices: Vec<String>,
    held: VecDeque<Held>,
    next: u64,
    /// The Session's class when the held messages were last judged.
    class: Class,
}

/// The row and the body of the received message `content`, from the wrapper it carries. Its
/// sender is the claimed name, else the last part of the address (chunk-9pcrr9y5.js `Bxr`).
pub(super) fn message_entry(content: &str) -> Entry {
    let envelope = cross_session::unwrap(content);
    let from = envelope.as_ref().and_then(|envelope| {
        let address = envelope.from.as_deref();
        let address = address.and_then(|from| from.rsplit(['\\', '/']).next());
        [envelope.name.as_deref(), address]
            .into_iter()
            .flatten()
            .map(cross_session::called)
            .find(|name| !name.is_empty())
    });
    let body = envelope.map(|envelope| envelope.body);
    Entry::PeerMessage {
        name: from.unwrap_or_else(|| "peer".into()),
        summary: None,
        body: legible(body.as_deref().unwrap_or(content)),
    }
}

/// The rows of the message `text`, as the Model is sent it, when it comes and in a reopened
/// Session: one of another Session's message, one of each of a sub-agent's messages and none of an
/// idle notice or of a receipt. None for any other text.
pub(super) fn replayed(text: &str) -> Option<Vec<Entry>> {
    if text.starts_with(cross_session::NOTICE) || text.starts_with(receipt::NOTICE) {
        return Some(Vec::new());
    }
    let messages = agent_message::unframed(text).map(|(from, bodies)| {
        let bodies = bodies.into_iter();
        bodies.map(|body| agent_entry(from, body)).collect()
    });
    messages.or_else(|| Some(vec![message_entry(cross_session::unframed(text)?)]))
}

/// The row of the message `body` of this conversation's sub-agent `from`.
fn agent_entry(from: &str, body: &str) -> Entry {
    Entry::AgentMessage {
        name: web_permission_text(from, false).into_owned(),
        body: legible(body),
    }
}

/// Whether the last row that ended a Turn says what the waiting row `row` says, and nobody typed
/// a prompt since: the Turns that a sub-agent's message or end starts meanwhile, or that resume a
/// paused workflow run, do not tell the same wait again
/// (fixtures/background/sub-agent-messages-120x40.json, t-main-idle; sub-agent-senders-120x40.json,
/// t-sender-panel; workflow-panel-actions-120x40.json, wa-row-wait, and wa-pause-resume, where
/// /workflows and its result stand in between).
pub(super) fn still_waits(transcript: &[Entry], row: &str) -> bool {
    let typed = |entry: &Entry| match entry {
        Entry::Submitted { line, result } => !line.starts_with('/') || result.is_empty(),
        Entry::SlashPrompt { .. } => true,
        _ => false,
    };
    let since = transcript.iter().rev().take_while(|entry| !typed(entry));
    let mut ended = since.filter_map(|entry| match entry {
        Entry::Row(row) if row.starts_with("✻ ") => Some(row),
        Entry::Waiting { row, .. } => Some(row),
        _ => None,
    });
    ended.next().is_some_and(|before| before == row)
}

/// Why a message is held, as the row of a held message ends (chunk-7efwbsvy.js `Mko`).
fn held_reason(cause: Cause) -> &'static str {
    match cause {
        Cause::ExplicitSetting => {
            "Your \"crossSessionInbound\" setting is \"hold\"; set it to \"accept\" to deliver held \
             messages."
        }
        Cause::RepoSetting => {
            "This repository's settings set \"crossSessionInbound\" to \"hold\" (a repo may only \
             tighten, so your own \"accept\" cannot override it); remove the repo setting or \
             exclude it with --setting-sources."
        }
        Cause::InvalidSetting => {
            "A settings file has an unrecognized \"crossSessionInbound\" value (the settings \
             warning names the file); messages are held while it is present — set it to \
             \"accept\", \"hold\", or \"refuse\"."
        }
        Cause::ModeMismatch => {
            "The sending session's permission mode class doesn't match this session's. Review it \
             below, or set \"crossSessionInbound\" to \"accept\"."
        }
        Cause::NoModeAsserted => {
            "The sender did not attest its permission mode and this session bypasses prompts. \
             Review it below, or set \"crossSessionInbound\" to \"accept\"."
        }
    }
}

/// The row that says the message `held`, one of `count`, was held (chunk-7efwbsvy.js `Ent`).
fn held_row(held: &Held, count: usize) -> Entry {
    Entry::Notice(format!(
        "Held peer message — from {}{} — not delivered to Ryuzi ({count} held). {}",
        shown_sender(held),
        preview(&held.message.content).0,
        held_reason(held.cause)
    ))
}

/// Why a review asks, under its first line (chunk-7efwbsvy.js `yVt`); None for a message a
/// setting holds, which is not reviewed.
fn review_reason(cause: Cause) -> Option<&'static str> {
    match cause {
        Cause::ModeMismatch => Some(
            "The sending session's permission mode class doesn't match this session's, so it \
             wasn't delivered automatically.",
        ),
        Cause::NoModeAsserted => Some(
            "The sender did not attest its permission mode, and this session bypasses permission \
             prompts.",
        ),
        Cause::ExplicitSetting | Cause::RepoSetting | Cause::InvalidSetting => None,
    }
}

/// The address and claimed name a held message is shown with: only an inbox's address is.
fn shown_sender(held: &Held) -> String {
    let address = match peer::is_address(&held.message.from) {
        true => held.message.from.as_str(),
        false => "an unidentified session",
    };
    let claimed = cross_session::unwrap(&held.message.content)
        .and_then(|envelope| envelope.name)
        .map(|name| unmarked(&cross_session::called(&name)))
        .filter(|name| !name.is_empty())
        .map(|name| format!(" (peer claims name: {name})"));
    format!("{address}{}", claimed.unwrap_or_default())
}

/// `text` without what could pass for the shell's own words around it: brackets, quotes and
/// dashes other than a hyphen, with characters that draw nothing as spaces (chunk-7efwbsvy.js
/// `aCe`).
fn unmarked(text: &str) -> String {
    static HIDDEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]+").expect("a valid pattern"));
    static MARKS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"[\p{Ps}\p{Pe}\p{Pi}\p{Pf}"'\u{2212}\u{2F9}-\u{2FC}\u{230C}-\u{230F}"#,
            r"\u{231C}-\u{231F}\u{239B}-\u{23CC}\u{23DC}-\u{23E1}\u{2E00}-\u{2E0D}\u{2E1C}",
            r"\u{2E1D}\u{2500}-\u{257F}[\p{Pd}--\-]]"
        ))
        .expect("a valid pattern")
    });
    MARKS
        .replace_all(&HIDDEN.replace_all(text, " "), "")
        .into_owned()
}

/// The start of `text` that fits in `cells` cells.
fn within(text: &str, cells: usize) -> String {
    wrap::graphemes(text, cells).swap_remove(0)
}

/// What a held message's row shows of the text of `content`, its first line with something in
/// it, and what its review shows, the first eight lines (chunk-7efwbsvy.js `xko`).
fn preview(content: &str) -> (String, Body) {
    let body = cross_session::unwrap(content).map(|envelope| envelope.body);
    let body = body.as_deref().unwrap_or(content);
    let lines: Vec<String> = body.split('\n').map(unmarked).collect();
    let altered = body.split('\n').ne(lines.iter().map(String::as_str));
    let noun = if lines.len() == 1 { "line" } else { "lines" };
    let characters = body.encode_utf16().count();
    let size = format!("…[{} {noun}, {characters} chars total", lines.len());
    let first = lines
        .iter()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let shown = within(&first, PREVIEW);
    let more = match lines.len() > 1 || altered || shown != first {
        true => format!(" {size} — expand to review before approving]"),
        false => String::new(),
    };
    let rows: Vec<String> = (lines.iter().take(BODY))
        .map(|line| within(line, BODY_CELLS))
        .collect();
    let review = Body {
        cut: altered || rows != lines,
        lines: rows,
        totals: format!("{size} — full body will be delivered on approve]"),
    };
    let row = match shown.is_empty() && more.is_empty() {
        true => String::new(),
        false => format!("; preview: «{shown}»{more}"),
    };
    (row, review)
}

/// `text` with its lines and tabs kept and every other control character spelled out.
fn legible(text: &str) -> String {
    web_permission_text(&text.replace('\t', "    "), true).into_owned()
}

/// The row of an idle notice (chunk-ee1znnv6.js `IQi`).
fn notice_row(notice: &IdleNotice, at: Option<&str>) -> String {
    let label = web_permission_text(&notice.label, false);
    match notice.kind {
        "idle" => match at {
            Some(at) => format!("{label} is idle — finished a turn at {at}"),
            None => format!("{label} is idle"),
        },
        "exited" => match at {
            Some(at) => format!("{label} exited at {at} before going idle."),
            None => format!("{label} exited before going idle."),
        },
        "expired" => {
            format!("No idle signal from {label} within 12 h — idle subscription expired.")
        }
        _ => format!(
            "{label} is not holding the idle subscription (it is shutting down, its subscription \
             table is full, a newer subscription displaced this one, or it answered in a form this \
             version does not recognize) — no idle notice will come from it."
        ),
    }
}

fn plural(count: usize) -> &'static str {
    match count {
        1 => "message",
        _ => "messages",
    }
}

impl Conversation {
    /// Reaches the other Sessions of this machine through `peers`, and takes what `inbox`
    /// brings, waking the shell with `waker`.
    pub fn join_peers(
        &mut self,
        peers: LocalPeers,
        inbox: Option<InboxHandle>,
        waker: impl Fn() + Send + 'static,
        workspace: &std::path::Path,
    ) {
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            actions.set_peers(Arc::new(peers));
        }
        let Some(inbox) = inbox else {
            return;
        };
        inbox.on_arrival(waker);
        let workspace = workspace.to_path_buf();
        inbox.follow_setting(move || settings::cross_session_inbound(&workspace));
        inbox.set_class(self.class());
        self.peers = Some(Desk {
            inbox,
            messages: VecDeque::new(),
            guard: Guard::default(),
            notices: Vec::new(),
            held: VecDeque::new(),
            next: 0,
            class: self.class(),
        });
    }

    /// The Session's permission-mode class now.
    fn class(&self) -> Class {
        let judged = tools::judged(&self.judgement);
        Class::of(judged.shell_mode(), judged.policy.bypass_available)
    }

    fn inbound(&self) -> cross_session::Setting {
        let root = self.places.as_ref().and_then(Places::root);
        settings::cross_session_inbound(root.unwrap_or(std::path::Path::new(".")))
    }

    /// Takes what the inbox brought: each message goes to the Model, waits or is dropped; held
    /// messages a change of setting or mode now decides are settled; and a review opens when
    /// one waits for it. Reports whether the screen changed.
    pub(super) fn receive_peers(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if self.peers.is_none() {
            return false;
        }
        let class = self.class();
        // What a setting releases goes before what comes with it (chunk-cktbc012.js `C`).
        let mut changed = self.judge_held(class, transcript);
        changed |= self.admit_messages(class, transcript);
        changed |= self.admit_notices(class, transcript);
        changed |= self.admit_receipts(transcript);
        changed |= self.open_review(now);
        if let Some(desk) = &mut self.peers {
            desk.class = class;
            desk.inbox.set_class(class);
            desk.inbox.set_waiting(desk.waiting());
        }
        changed
    }

    fn admit_messages(&mut self, class: Class, transcript: &mut Vec<Entry>) -> bool {
        let Some(desk) = &self.peers else {
            return false;
        };
        let deliveries = desk.inbox.take_deliveries();
        if deliveries.is_empty() {
            return false;
        }
        let setting = self.inbound();
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let mut changed = false;
        for delivery in deliveries {
            let message = Delivery {
                content: cross_session::received(&delivery.content),
                ..delivery
            };
            let sender = cross_session::unwrap(&message.content).and_then(|sent| sent.mode);
            let own_child = message.identity == Identity::Child;
            match setting.admit(class, sender, own_child) {
                Verdict::Accept => match desk.passes(&message, message.at) {
                    Ok(()) => desk.messages.push_back(message.content),
                    Err(reason) => desk.inbox.dropped(&message, reason),
                },
                Verdict::Hold(cause) => {
                    if desk.held.len() >= HELD {
                        if let Some(oldest) = desk.held.pop_front() {
                            desk.inbox.tell(&oldest.message, Status::Expired);
                        }
                    }
                    desk.inbox.tell(&message, Status::Held);
                    desk.next += 1;
                    let held = Held {
                        id: desk.next,
                        message,
                        class: sender,
                        cause,
                        queued: false,
                    };
                    transcript.push(held_row(&held, desk.held.len() + 1));
                    desk.held.push_back(held);
                    changed = true;
                }
                Verdict::Refuse => desk.inbox.tell(&message, Status::Refused),
            }
        }
        changed
    }

    /// Shows what became of the messages this Session sent and keeps it for the Model
    /// (chunk-5xd2qzrg.js `d2i`).
    fn admit_receipts(&mut self, transcript: &mut Vec<Entry>) -> bool {
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let said = receipt::said(&desk.inbox.take_receipts());
        let changed = !said.is_empty();
        for (row, prompt) in said {
            let row = web_permission_text(&row, false).into_owned();
            transcript.push(Entry::Notice(row));
            desk.notices.push(prompt);
        }
        changed
    }

    fn admit_notices(&mut self, class: Class, transcript: &mut Vec<Entry>) -> bool {
        let Some(desk) = &self.peers else {
            return false;
        };
        let notices = desk.inbox.take_notices();
        if notices.is_empty() {
            return false;
        }
        let setting = self.inbound();
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let mut changed = false;
        for notice in notices {
            // An expired request is this Session's own word: no sender's class judges it
            // (chunk-ee1znnv6.js `re`).
            let verdict = match notice.kind {
                "expired" if setting.refuses() => Verdict::Refuse,
                "expired" => Verdict::Accept,
                _ => {
                    let sender = notice.from_mode.as_deref().and_then(Class::parse);
                    setting.admit(class, sender, false)
                }
            };
            if verdict == Verdict::Refuse {
                continue;
            }
            let at = notice.finished_at.map(settings::transcript::hour_minute);
            transcript.push(Entry::Notice(notice_row(&notice, at.as_deref())));
            changed = true;
            // A held notice is the person's to read, not the Model's.
            if verdict == Verdict::Accept {
                let prompt = cross_session::idle_prompt(notice.kind, &notice.label, at.as_deref());
                desk.notices.push(prompt);
            }
        }
        changed
    }

    /// Releases the held messages the setting or the mode now delivers, drops those now refused
    /// and announces again those now held for another reason. Those over the guard's rate, or
    /// beyond what its queue takes, follow once there is room (chunk-cktbc012.js `x` and `B`).
    fn judge_held(&mut self, class: Class, transcript: &mut Vec<Entry>) -> bool {
        if self.peers.as_ref().is_none_or(|desk| desk.held.is_empty()) {
            return false;
        }
        let setting = self.inbound();
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let now = process::now_ms();
        let before = desk.held.len();
        let (mut released, mut queued, mut again) = (0, 0, Vec::new());
        // Whether one waits for room that did not before, and whether one that did not goes on.
        let (mut newly, mut at_once) = (false, false);
        let mut kept = VecDeque::new();
        for mut held in std::mem::take(&mut desk.held) {
            let own_child = held.message.identity == Identity::Child;
            match setting.admit(class, held.class, own_child) {
                Verdict::Accept => {
                    // The guard counts what it lets through, so it is not asked for a message
                    // there is no room for.
                    let passes = match desk.messages.len() >= peer::QUEUED {
                        true => Err(DropReason::QueueFull),
                        false => desk.passes(&held.message, now),
                    };
                    match passes {
                        Ok(()) => {
                            released += 1;
                            at_once |= !held.queued;
                            desk.release(held.message);
                        }
                        Err(DropReason::RateLimited | DropReason::QueueFull) => {
                            queued += 1;
                            newly |= !held.queued;
                            held.queued = true;
                            kept.push_back(held);
                        }
                        Err(reason) => {
                            (desk.inbox).tell(&held.message, Status::Dropped(Some(reason)));
                        }
                    }
                }
                Verdict::Hold(cause) => {
                    if held.cause != cause || held.queued {
                        held.cause = cause;
                        held.queued = false;
                        again.push(held.id);
                    }
                    kept.push_back(held);
                }
                Verdict::Refuse => desk.inbox.tell(&held.message, Status::Refused),
            }
        }
        desk.held = kept;
        let changed = desk.held.len() != before || !again.is_empty() || newly;
        let count = desk.held.len();
        let announced = desk.held.iter().filter(|held| again.contains(&held.id));
        transcript.extend(announced.map(|held| held_row(held, count)));
        if released > 0 {
            let why = match (at_once, desk.class == class) {
                (false, _) => "it has room now",
                (true, true) => "crossSessionInbound now accepts",
                (true, false) => "permissions are prompting again",
            };
            let more = match queued {
                0 => String::new(),
                more => format!(" {more} more will follow as the queue has room."),
            };
            transcript.push(Entry::Notice(format!(
                "Released {released} held cross-session {} to Ryuzi's queue ({why}).{more}",
                plural(released)
            )));
        } else if newly {
            transcript.push(Entry::Notice(format!(
                "{queued} held cross-session {} will be released when Ryuzi's queue has room.",
                plural(queued)
            )));
        }
        // A review of a message no longer held, or held for another reason, is over.
        if let Some(Panel::PeerReview(review)) = &self.panel {
            let asks = |held: &Held| held.id == review.id && !held.queued;
            let held = desk.held.iter().any(asks);
            if !held || again.contains(&review.id) {
                self.panel = None;
            }
        }
        changed
    }

    /// The oldest held message that asks for a review, and why.
    fn next_review(&self) -> Option<(&Held, &'static str)> {
        let held = self.peers.iter().flat_map(|desk| &desk.held);
        let mut asking = held.filter(|held| !held.queued);
        asking.find_map(|held| Some((held, review_reason(held.cause)?)))
    }

    /// Whether a held message asks for a review.
    pub(super) fn review_waits(&self) -> bool {
        self.next_review().is_some()
    }

    /// Opens the review of the oldest held message that asks for one, once no panel is open and
    /// the draft is not being edited at `now`.
    fn open_review(&mut self, now: Instant) -> bool {
        if self.panel.is_some() || self.typing.holds(now) {
            return false;
        }
        let review = self.next_review().map(|(held, reason)| {
            let body = preview(&held.message.content).1;
            Review::new(held.id, shown_sender(held), reason, body)
        });
        match review {
            Some(review) => {
                self.panel = Some(Panel::PeerReview(Box::new(review)));
                self.typing.release(now);
                true
            }
            None => false,
        }
    }

    /// Takes the answer to the open review: `deliver` gives the Model the message, else it is
    /// dropped. A setting that decides by now comes before an approval (chunk-cktbc012.js `JZt`).
    pub(super) fn reviewed(&mut self, id: u64, deliver: bool, transcript: &mut Vec<Entry>) {
        if deliver {
            self.judge_held(self.class(), transcript);
        }
        self.panel = None;
        let Some(desk) = &mut self.peers else {
            return;
        };
        let asked =
            |held: &Held| held.id == id && !held.queued && review_reason(held.cause).is_some();
        let Some(at) = desk.held.iter().position(asked) else {
            return;
        };
        let message = desk.held.remove(at).expect("a held message").message;
        if !deliver {
            desk.inbox.tell(&message, Status::Denied);
            return;
        }
        let row = match desk.passes(&message, process::now_ms()) {
            Ok(()) => {
                desk.release(message);
                "Released 1 held cross-session message to Ryuzi's queue (you approved it)."
            }
            Err(reason) => {
                desk.inbox.tell(&message, Status::Dropped(Some(reason)));
                "That held message was NOT delivered: this session's inbox guard (per-sender rate \
                 limit or queue capacity) had no room for it when you approved, so it was dropped. \
                 A sending Ryuzi session on this machine is normally told it was dropped; if the \
                 message mattered, ask the sender to send it again later."
            }
        };
        transcript.push(Entry::Notice(row.into()));
    }

    /// With nothing running, starts a Turn with the messages that wait, or else with the
    /// notices (chunk-ee1znnv6.js `DQi`: a notice comes after the messages).
    pub(super) fn submit_peers(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if self.busy()
            || !matches!(
                self.panel,
                None | Some(
                    Panel::Background(_) | Panel::BackgroundExit(_) | Panel::WorktreeExit(_)
                )
            )
        {
            return false;
        }
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let (texts, at): (Vec<String>, usize) = if !desk.messages.is_empty() {
            let at = transcript.len();
            let contents: Vec<String> = desk.messages.drain(..).collect();
            transcript.extend(contents.iter().map(|content| message_entry(content)));
            let texts = contents
                .iter()
                .map(|content| cross_session::framed(content, false))
                .collect();
            (texts, at)
        } else if !desk.notices.is_empty() {
            let notices = std::mem::take(&mut desk.notices).join("\n");
            (vec![notices], transcript.len())
        } else {
            return false;
        };
        let hooks = self.turn_hooks();
        self.settle_waiting(transcript);
        self.send_unprompted(texts, at, hooks, now);
        self.show_stop_rows(transcript);
        true
    }

    /// When the shell looks again at what still waits: a held message's setting and mode, or
    /// a message or notice that a panel or the person's own input keeps from the Model.
    pub(super) fn peers_deadline(&self, now: Instant) -> Option<Instant> {
        let waiting = self.peers.as_ref().is_some_and(Desk::waiting);
        waiting.then(|| now + RECHECK)
    }
}

impl Drop for Desk {
    /// A message still held when the Session ends was never approved (chunk-cktbc012.js `k1o`).
    fn drop(&mut self) {
        for held in &self.held {
            self.inbox.tell(&held.message, Status::Expired);
        }
    }
}

impl Desk {
    /// Whether the guard lets `message` on to the Model at `now`.
    fn passes(&mut self, message: &Delivery, now: u64) -> Result<(), DropReason> {
        let chain = cross_session::unwrap(&message.content).map(|envelope| envelope.chain);
        self.guard.admit(
            &Incoming {
                sender: message.sender().as_deref(),
                body: &message.content,
                chain: &chain.unwrap_or_default(),
                own: &self.inbox.hop(),
                waiting: self.messages.len(),
            },
            now,
        )
    }

    /// Gives the Model the held `message` after all, and tells its sender.
    fn release(&mut self, message: Delivery) {
        self.inbox.tell(&message, Status::Delivered);
        self.messages.push_back(message.content);
    }

    pub(super) fn take_reply(&self) -> Option<String> {
        self.inbox.take_reply()
    }

    /// Whether something still has to reach the Model or a person.
    fn waiting(&self) -> bool {
        !(self.held.is_empty() && self.messages.is_empty() && self.notices.is_empty())
    }

    /// Drops the idle notices the conversation that ends asked for (chunk-7efwbsvy.js `lKe`).
    pub(super) fn forget_notices(&mut self) {
        (self.notices).retain(|notice| notice.starts_with(receipt::NOTICE));
    }

    /// The messages that join the running Turn's next request, after its tool results.
    pub(super) fn messages(&self) -> Vec<String> {
        self.messages.iter().cloned().collect()
    }

    /// Forgets the first `count` messages, which the Turn took.
    pub(super) fn handed_over(&mut self, count: usize) {
        self.messages.drain(..count);
    }
}

/// The blocks of `messages` within a running Turn.
pub(super) fn waiting_message_blocks(messages: &[String]) -> Vec<WaitingPrompt> {
    messages
        .iter()
        .map(|content| WaitingPrompt {
            block: Content::Text(cross_session::framed(content, true)),
            notes: Vec::new(),
        })
        .collect()
}

#[cfg(all(test, windows))]
mod tests;
