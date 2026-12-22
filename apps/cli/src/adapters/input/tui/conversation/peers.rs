//! Messages of the machine's other Sessions in the shell (f12-background-and-delegated-work
//! R20): the messages this Session's inbox admits go to the Model, wait for review or are
//! dropped as `crossSessionInbound` and the permission classes say (`domain::cross_session`),
//! and the idle notices it asked for draw a row and reach the Model. The comparator's
//! chunk-cktbc012.js, chunk-7efwbsvy.js (the rows, the review and the notices),
//! chunk-9pcrr9y5.js and chunk-507xrg0c.js (a received message's row). Read from the source and
//! not measured; the sentences a person reads follow it with Ryuzi's name (ADR 0001, 0003).
//!
//! A message joins a running Turn after its tool results, or starts one of its own.

use std::collections::VecDeque;

use super::super::peer_review::Review;
use super::*;
use crate::adapters::output::daemon::{InboxHandle, LocalPeers};
use crate::adapters::output::settings;
use crate::application::tools::WaitingPrompt;
use crate::domain::cross_session::{self, Cause, Class, Verdict};
use crate::domain::peer::{Identity, IdleNotice};

/// How many messages wait for review; a further one drops the oldest (chunk-cktbc012.js `E`).
const HELD: usize = 100;
/// How often the shell looks again at what still waits.
const RECHECK: Duration = Duration::from_millis(500);

/// A message held for review.
struct Held {
    id: u64,
    content: String,
    from: String,
    class: Option<Class>,
    own_child: bool,
    cause: Cause,
}

/// What this Session's inbox brought that its Model does not have yet.
pub(super) struct Desk {
    inbox: InboxHandle,
    /// Accepted messages' contents, oldest first.
    messages: VecDeque<String>,
    /// What the Model is told of the idle notices that arrived.
    notices: Vec<String>,
    held: VecDeque<Held>,
    next: u64,
}

/// A received message's sender as a row names it: its claimed name, else the last part of the
/// address it came from (chunk-9pcrr9y5.js `Bxr`).
fn sender(name: Option<&str>, from: Option<&str>) -> String {
    let address = from
        .filter(|from| *from != "unknown")
        .and_then(|from| from.rsplit(['\\', '/']).next());
    name.or(address)
        .filter(|name| !name.is_empty())
        .unwrap_or("peer")
        .to_owned()
}

/// The row and the body of the received message `content`, from the wrapper it carries.
pub(super) fn message_entry(content: &str) -> Entry {
    let envelope = cross_session::unwrap(content);
    let (name, body) = match &envelope {
        Some(envelope) => (
            sender(envelope.name.as_deref(), envelope.from.as_deref()),
            envelope.body.as_str(),
        ),
        None => (sender(None, None), content),
    };
    Entry::PeerMessage {
        name: web_permission_text(&name, false).into_owned(),
        body: web_permission_text(body, false).into_owned(),
    }
}

/// The rows a prompt the journal kept shows when it brought another Session's message or idle
/// notice: the message's row, none for a notice; None for any other prompt.
pub(super) fn replayed(text: &str) -> Option<Option<Entry>> {
    if text.starts_with(cross_session::NOTICE) {
        return Some(None);
    }
    cross_session::unframed(text).map(|content| Some(message_entry(content)))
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

/// The address and claimed name a held message is shown with.
fn shown_sender(held: &Held) -> (String, String) {
    let address = match held.from.as_str() {
        "unknown" | "" => "an unidentified session".to_owned(),
        from => web_permission_text(from, false).into_owned(),
    };
    let claimed = cross_session::unwrap(&held.content)
        .and_then(|envelope| envelope.name)
        .map(|name| format!(" (peer claims name: {})", web_permission_text(&name, false)));
    (address, claimed.unwrap_or_default())
}

fn body_of(content: &str) -> String {
    let body = cross_session::unwrap(content).map(|envelope| envelope.body);
    web_permission_text(body.as_deref().unwrap_or(content), false).into_owned()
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
        inbox.refuse_when(move || settings::cross_session_inbound(&workspace).refuses());
        inbox.set_class(self.class());
        self.peers = Some(Desk {
            inbox,
            messages: VecDeque::new(),
            notices: Vec::new(),
            held: VecDeque::new(),
            next: 0,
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
    pub(super) fn receive_peers(&mut self, transcript: &mut Vec<Entry>) -> bool {
        if self.peers.is_none() {
            return false;
        }
        let class = self.class();
        let mut changed = self.admit_messages(class, transcript);
        changed |= self.admit_notices(class, transcript);
        changed |= self.judge_held(class, transcript);
        changed |= self.open_review();
        if let Some(desk) = &self.peers {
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
            let content = cross_session::received(&delivery.content);
            let sender = cross_session::unwrap(&content).and_then(|envelope| envelope.mode);
            let own_child = delivery.identity == Identity::Child;
            match setting.admit(class, sender, own_child) {
                Verdict::Accept => desk.messages.push_back(content),
                Verdict::Hold(cause) => {
                    if desk.held.len() >= HELD {
                        desk.held.pop_front();
                    }
                    desk.next += 1;
                    let held = Held {
                        id: desk.next,
                        content,
                        from: delivery.from,
                        class: sender,
                        own_child,
                        cause,
                    };
                    let (address, claimed) = shown_sender(&held);
                    let preview = body_of(&held.content);
                    let preview = preview.split_whitespace().collect::<Vec<_>>().join(" ");
                    let preview: String = preview.chars().take(120).collect();
                    desk.held.push_back(held);
                    transcript.push(Entry::Notice(format!(
                        "Held peer message — from {address}{claimed}; preview: «{preview}» — not \
                         delivered to Ryuzi ({} held). {}",
                        desk.held.len(),
                        held_reason(cause)
                    )));
                    changed = true;
                }
                Verdict::Refuse => {}
            }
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

    /// Releases the held messages the setting or the mode now delivers, and drops those now
    /// refused (chunk-cktbc012.js `x`).
    fn judge_held(&mut self, class: Class, transcript: &mut Vec<Entry>) -> bool {
        if self.peers.as_ref().is_none_or(|desk| desk.held.is_empty()) {
            return false;
        }
        let setting = self.inbound();
        let Some(desk) = &mut self.peers else {
            return false;
        };
        let (mut released, mut by_setting, before) = (0, false, desk.held.len());
        let mut kept = VecDeque::new();
        for held in desk.held.drain(..) {
            match setting.admit(class, held.class, held.own_child) {
                Verdict::Accept => {
                    released += 1;
                    by_setting |= setting.admit(class, None, false) == Verdict::Accept
                        && setting != cross_session::Setting::default();
                    desk.messages.push_back(held.content);
                }
                Verdict::Hold(_) => kept.push_back(held),
                Verdict::Refuse => {}
            }
        }
        desk.held = kept;
        let changed = desk.held.len() != before;
        if released > 0 {
            let why = if by_setting {
                "crossSessionInbound now accepts"
            } else {
                "permissions are prompting again"
            };
            transcript.push(Entry::Notice(format!(
                "Released {released} held cross-session {} to Ryuzi's queue ({why}).",
                plural(released)
            )));
        }
        // A review of a message that is no longer held has nothing left to decide.
        if let Some(Panel::PeerReview(review)) = &self.panel {
            if !desk.held.iter().any(|held| held.id == review.id) {
                self.panel = None;
            }
        }
        changed
    }

    /// Opens the review of the oldest held message that asks for one, once no panel is open.
    fn open_review(&mut self) -> bool {
        if self.panel.is_some() {
            return false;
        }
        let Some(desk) = &self.peers else {
            return false;
        };
        let review = desk.held.iter().find_map(|held| {
            let reason = review_reason(held.cause)?;
            let (address, claimed) = shown_sender(held);
            Some(Review::new(
                held.id,
                format!("Another Ryuzi session sent a message: from {address}{claimed}"),
                reason,
                body_of(&held.content),
            ))
        });
        match review {
            Some(review) => {
                self.panel = Some(Panel::PeerReview(Box::new(review)));
                true
            }
            None => false,
        }
    }

    /// Takes the answer to the open review: `deliver` gives the Model the message, else it is
    /// dropped.
    pub(super) fn reviewed(&mut self, id: u64, deliver: bool, transcript: &mut Vec<Entry>) {
        self.panel = None;
        let Some(desk) = &mut self.peers else {
            return;
        };
        let Some(at) = desk.held.iter().position(|held| held.id == id) else {
            return;
        };
        let held = desk.held.remove(at).expect("a held message");
        if deliver {
            desk.messages.push_back(held.content);
            transcript.push(Entry::Notice(
                "Released 1 held cross-session message to Ryuzi's queue (you approved it).".into(),
            ));
        }
    }

    /// With nothing running, starts a Turn with the messages that wait, or else with the idle
    /// notices (chunk-ee1znnv6.js `DQi`: a notice comes after the messages).
    pub(super) fn submit_peers(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if self.busy()
            || !matches!(
                self.panel,
                None | Some(Panel::Background(_) | Panel::BackgroundExit(_))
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
        self.send_unprompted(texts, at, hooks, now);
        true
    }

    /// When the shell looks again at what still waits: a held message's setting and mode, or
    /// a message or notice that a panel or the person's own input keeps from the Model.
    pub(super) fn peers_deadline(&self, now: Instant) -> Option<Instant> {
        let waiting = self.peers.as_ref().is_some_and(Desk::waiting);
        waiting.then(|| now + RECHECK)
    }
}

impl Desk {
    /// Whether something still has to reach the Model or a person.
    fn waiting(&self) -> bool {
        !(self.held.is_empty() && self.messages.is_empty() && self.notices.is_empty())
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
