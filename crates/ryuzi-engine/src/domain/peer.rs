//! The decisions of a Session's inbox for local peers that need no I/O (f12-background-and-
//! delegated-work R20): the inbox's pipe names and its address, the frames a connection carries,
//! which of the Session's two identities a connection authenticated as, the messages it admits,
//! and the one-shot idle notices between a requester and the Session it asked.

use serde_json::{json, Value};

pub mod guard;
pub mod receipt;

/// The peer protocol a registration advertises (chunk-48dbct1s.js `AB`).
pub const PROTOCOL: u64 = 1;
/// The peer features a registration advertises (chunk-48dbct1s.js `TB`): the idle notice. The
/// reference also names `artifact_yield`, the replies of its hosted artifacts, which Ryuzi does
/// not have.
pub const FEATURES: [&str; 1] = ["notify_idle"];
/// The type of a connection's first frame (chunk-48dbct1s.js `Vk`).
pub const AUTH: &str = "auth";
/// The name a default inbox's pipe starts with (chunk-sgwgm3b0.js `DOi`, with Ryuzi's name).
pub const PREFIX: &str = "ryuzi-msg-";
/// The longest line an inbox reads (chunk-cappy2yf.js `ner`).
pub const LONGEST: usize = 1 << 20;
/// How long a connection may take to send its first whole line (chunk-48dbct1s.js `jPi`).
pub const FIRST_LINE_MS: u64 = 30_000;
/// How many admitted messages wait for the Session (chunk-cappy2yf.js `He`).
pub const QUEUED: usize = 50;
/// How many idle subscriptions, and how many outstanding idle requests, are kept
/// (chunk-ee1znnv6.js `eeo`).
pub const TABLE: usize = 32;
/// How many subscriptions an authenticated requester without a known process may hold for one
/// reply address (chunk-ee1znnv6.js `Z`).
const PER_TARGET: usize = 4;
/// How many earlier requests to one Session a requester keeps besides the newest
/// (chunk-ee1znnv6.js `X`).
const PRIORS: usize = 3;
/// How long an idle Session waits before it sends its notices (chunk-ee1znnv6.js `K`).
pub const SETTLE_MS: u64 = 750;
/// How long a subscription or an outstanding request lives (chunk-ee1znnv6.js `R`).
pub const EXPIRY_MS: u64 = 12 * 3600 * 1000;
/// The longest label of an idle notice (chunk-ee1znnv6.js `M`).
const LABEL: usize = 100;

/// The refusal of an explicit inbox path given as an empty value (chunk-nve6b5rm.js `_hc`).
pub const EMPTY_PATH: &str = "--messaging-socket-path was given an empty value (an unset shell \
     variable?). Pass an absolute socket path.";

fn separator(c: char) -> bool {
    c == '\\' || c == '/'
}

/// The name of the Windows pipe `path` names, with a `LOCAL\` segment kept in that spelling, or
/// `None` when `path` names no pipe of this machine: a remote pipe, extra segments, `.` or `..`,
/// or a name ending in a dot or a space (chunk-sgwgm3b0.js `l2e`).
pub fn pipe_name(path: &str) -> Option<String> {
    // Windows would look up only the prefix before a NUL in a registration.
    if path.contains('\0') {
        return None;
    }
    let mut chars = path.chars();
    let head: String = chars.by_ref().take(3).collect();
    let mut head_chars = head.chars();
    if !(head_chars.next().is_some_and(separator)
        && head_chars.next().is_some_and(separator)
        && head_chars.next().is_some_and(|c| c == '.' || c == '?'))
    {
        return None;
    }
    let rest = chars.as_str();
    let rest = rest.strip_prefix(separator)?;
    let rest = match rest.get(..4) {
        Some(word) if word.eq_ignore_ascii_case("pipe") => &rest[4..],
        _ => return None,
    };
    let rest = rest.strip_prefix(separator)?;
    let local = rest
        .get(..5)
        .is_some_and(|word| word.eq_ignore_ascii_case("local"))
        && rest[5..].starts_with(separator);
    let name = if local { &rest[6..] } else { rest };
    if name.is_empty() || name.contains(separator) || name == "." || name == ".." {
        return None;
    }
    if name.ends_with(['.', ' ']) || (path.starts_with(r"\\?\") && path.contains('/')) {
        return None;
    }
    Some(match local {
        true => format!(r"LOCAL\{name}"),
        false => name.to_owned(),
    })
}

/// Whether `path` is spelled as an inter-process or device path: two leading separators, or the
/// `\??\` prefix (chunk-71qygjwr.js `lr`).
fn device_like(path: &str) -> bool {
    let mut chars = path.chars();
    match (chars.next(), chars.next(), chars.next(), chars.next()) {
        (Some(a), Some(b), _, _) if separator(a) && separator(b) => true,
        (Some(a), Some('?'), Some('?'), Some(d)) => separator(a) && separator(d),
        _ => false,
    }
}

/// Whether `path` may be an inbox of this machine: a path that is no device path, or a local
/// pipe (chunk-sgwgm3b0.js `OZ`).
pub fn local(path: &str) -> bool {
    !device_like(path) || pipe_name(path).is_some()
}

/// The one spelling of the pipe `path`: `\\.\pipe\` and its name in lowercase ASCII, which the
/// key file's name is derived from (chunk-48dbct1s.js `ej`); `None` for anything but a pipe.
pub fn canonical(path: &str) -> Option<String> {
    pipe_name(path).map(|name| format!(r"\\.\pipe\{}", name.to_ascii_lowercase()))
}

/// A default inbox's pipe with the 32 hexadecimal digits `hex` (chunk-nve6b5rm.js `ghc`).
pub fn default_path(hex: &str) -> String {
    format!(r"\\.\pipe\LOCAL\{PREFIX}{hex}")
}

/// Whether the pipe `path` is a default inbox's, the only reply addresses an inbox answers
/// (chunk-sgwgm3b0.js `ap`).
fn in_namespace(path: &str) -> bool {
    let Some(name) = pipe_name(path) else {
        return false;
    };
    let name = match name.get(..6) {
        Some(local) if local.eq_ignore_ascii_case(r"LOCAL\") => &name[6..],
        _ => name.as_str(),
    };
    match name.get(..PREFIX.len()) {
        Some(prefix) if prefix.eq_ignore_ascii_case(PREFIX) => {
            let hex = &name[PREFIX.len()..];
            hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())
        }
        _ => false,
    }
}

fn address_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '/' | '.' | '\\' | '-')
}

/// The address a peer replies to for the inbox at `path`: `uds:` and the path, each other
/// character percent-encoded as UTF-8 (chunk-sgwgm3b0.js `Gve` and `Hu`).
pub fn address(path: &str) -> String {
    let mut encoded = String::from("uds:");
    for c in path.chars() {
        if address_character(c) {
            encoded.push(c);
        } else {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    encoded
}

/// The text of `encoded` with each `%XX` decoded, or `encoded` itself when that is not UTF-8
/// (`decodeURIComponent` with its fallback, chunk-sgwgm3b0.js `_r`).
pub fn decoded(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = encoded
                .get(i + 1..i + 3)
                .filter(|hex| hex.chars().all(|c| c.is_ascii_hexdigit()));
            match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                Some(byte) => {
                    out.push(byte);
                    i += 3;
                    continue;
                }
                None => return encoded.to_owned(),
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| encoded.to_owned())
}

/// Whether `from` is spelled as the address of an inbox (chunk-sgwgm3b0.js `SHe`).
pub fn is_address(from: &str) -> bool {
    from.strip_prefix("uds:").is_some_and(|rest| {
        !rest.is_empty()
            && rest.chars().count() <= 200
            && rest.chars().all(|c| c == '%' || address_character(c))
    })
}

/// The pipe a notice for the requester at the address `from` goes to, as the inbox at `own`
/// vets it: a `uds:` address of a default inbox's pipe (chunk-nve6b5rm.js `dzs` and
/// chunk-sgwgm3b0.js `_sl`).
pub fn reply_target(from: &str, own: &str) -> Option<String> {
    let target = decoded(from.strip_prefix("uds:").filter(|_| is_address(from))?);
    (pipe_name(own).is_some() && in_namespace(&target)).then_some(target)
}

/// Whether `path` is absolute as Windows paths are (`path.win32.isAbsolute`).
fn absolute(path: &str) -> bool {
    let mut chars = path.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some(first), _, _) if separator(first) => true,
        (Some(drive), Some(':'), Some(third)) => drive.is_ascii_alphabetic() && separator(third),
        _ => false,
    }
}

/// The refusal of the explicit inbox path `path` before anything is bound, in the reference's
/// words (chunk-nve6b5rm.js `Ie` and `_hc`): an address of another machine or with extra
/// segments, an empty or relative path, or a path that names no pipe.
pub fn explicit(path: &str) -> Result<(), String> {
    if !local(path) {
        return Err(format!(
            "--messaging-socket-path {path} is not a usable local socket address (a remote/UNC \
             path, or a pipe name with extra segments or a trailing dot/space)."
        ));
    }
    if !absolute(path) {
        return Err(match path.is_empty() {
            true => EMPTY_PATH.to_owned(),
            false => format!("--messaging-socket-path must be an absolute path, got: {path}"),
        });
    }
    if pipe_name(path).is_none() {
        return Err(format!(
            r"--messaging-socket-path on Windows must be a named-pipe path like \\.\pipe\<name>, got: {path}"
        ));
    }
    Ok(())
}

/// The refusal of an explicit inbox path where another process serves the pipe.
pub fn live(path: &str) -> String {
    format!(
        "--messaging-socket-path points to a live socket: {path}. Another process is listening \
         there. Remove it or choose a different path."
    )
}

/// The refusal of an explicit inbox path that could not be bound, for `cause`: the error code,
/// or the error's text when it has none. An address in use, refused access or a refused
/// operation means another process owns the name.
pub fn unbound(path: &str, cause: &str) -> String {
    let reason = match cause {
        "EACCES" | "EADDRINUSE" | "EPERM" => {
            r"another process owns this pipe name; choose a different \\.\pipe\<name>"
        }
        _ => "the named pipe could not be created",
    };
    format!("--messaging-socket-path: cannot bind at {path} ({cause}): {reason}.")
}

/// The refusal of an explicit inbox path whose key could not be published, for `cause`.
pub fn unpublished(path: &str, cause: &str) -> String {
    format!(
        "--messaging-socket-path: bound {path} but could not publish its auth key ({cause}); \
         peers could not authenticate, so the inbox was closed. Check that the session registry \
         directory is writable by you."
    )
}

/// Why a frame was not sent to another Session's inbox (chunk-cappy2yf.js `dht`), with the
/// error's own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsent {
    /// No live Session serves the inbox.
    Gone(String),
    /// The Session may live, but its inbox could not be reached in time.
    Busy(String),
    Other(String),
}

impl Unsent {
    pub fn why(&self) -> &str {
        let (Unsent::Gone(why) | Unsent::Busy(why) | Unsent::Other(why)) = self;
        why
    }
}

/// Which of the Session's two tokens a connection presented (chunk-48dbct1s.js `$Jd`): the one
/// published for the profile's other Sessions, or the one kept for the Session's own children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    Peer,
    Child,
}

/// The identity `token` proves, compared in constant time (chunk-6nn9fxhd.js `K6`).
pub fn identify(token: &str, peer: &str, child: &str) -> Option<Identity> {
    let same = |known: &str| {
        !token.is_empty()
            && token.len() == known.len()
            && token
                .bytes()
                .zip(known.bytes())
                .fold(0u8, |difference, (a, b)| difference | (a ^ b))
                == 0
    };
    if same(peer) {
        Some(Identity::Peer)
    } else if same(child) {
        Some(Identity::Child)
    } else {
        None
    }
}

/// Whether `value` is a token: 32 lowercase hexadecimal digits (chunk-48dbct1s.js `tB`).
pub fn is_token(value: &str) -> bool {
    value.len() == 32 && value.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// The line that authenticates a connection with `token` (chunk-48dbct1s.js `Dol`).
pub fn auth_line(token: &str) -> String {
    format!("{}\n", json!({"type": AUTH, "token": token}))
}

/// Whether `frame` is an authentication frame (chunk-48dbct1s.js `UJd`).
pub fn is_auth(frame: &Value) -> bool {
    frame["type"] == AUTH
}

/// Whether `value` is a message id: a UUID (chunk-8kpxvynn.js `mBn`).
pub fn is_message_id(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && value.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// The address of a sender that names none.
const UNKNOWN: &str = "unknown";

/// A message a peer sent to this Session, admitted by its inbox: its text, the address it says it
/// is from, its id when well-formed, the identity its connection proved, its priority, the
/// process that sent it and when it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub content: String,
    pub from: String,
    pub msg_id: Option<String>,
    pub identity: Identity,
    pub priority: String,
    pub pid: Option<u32>,
    pub at: u64,
}

impl Delivery {
    /// Whom the message is counted for: the address it says it is from, or else the process that
    /// sent it (chunk-apeq4vjx.js `od`).
    pub fn sender(&self) -> Option<String> {
        match self.from.as_str() {
            UNKNOWN => self.pid.map(|pid| format!("pid:{pid}")),
            from => Some(format!("from:{from}")),
        }
    }
}

/// Why a frame is passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// The frame names another Session (chunk-nve6b5rm.js `ae`).
    OtherSession,
    /// A user message without text (chunk-nve6b5rm.js `Re`).
    NoContent,
    /// A control frame without the members its action needs.
    Malformed,
    /// The address to reply to is not a default inbox's pipe.
    Unvettable,
    /// The address to reply to is this Session's own.
    SelfTarget,
}

/// Whether a frame that names a Session names `session`.
fn for_session(frame: &Value, session: &str) -> Result<(), Dropped> {
    match frame.get("session_id") {
        Some(id) if id.as_str() != Some(session) => Err(Dropped::OtherSession),
        _ => Ok(()),
    }
}

/// The user message `frame`, for the Session `session`, which came at `now` from a connection of
/// the process `pid` that proved `identity` (chunk-nve6b5rm.js `Re`).
pub fn delivery(
    frame: &Value,
    session: &str,
    identity: Identity,
    pid: Option<u32>,
    now: u64,
) -> Result<Delivery, Dropped> {
    let content = frame["message"]["content"]
        .as_str()
        .filter(|text| !text.is_empty())
        .ok_or(Dropped::NoContent)?;
    for_session(frame, session)?;
    let priority = frame["priority"]
        .as_str()
        .filter(|priority| matches!(*priority, "now" | "next" | "later"))
        .unwrap_or("next");
    Ok(Delivery {
        content: content.to_owned(),
        from: frame["from"].as_str().unwrap_or(UNKNOWN).to_owned(),
        msg_id: frame["msg_id"]
            .as_str()
            .filter(|id| is_message_id(id))
            .map(str::to_owned),
        identity,
        priority: priority.to_owned(),
        pid,
        at: now,
    })
}

/// The frame that gives a Session the reply `text`, which its person sent from the agent view, with
/// the `seal` that shows it is no peer's (ADR 0089).
pub fn reply_frame(text: &str, seal: &str) -> Value {
    json!({"type": "control", "action": "reply", "text": text, "seal": seal})
}

/// The text and the seal of `frame` when it is a [`reply_frame`].
pub fn reply(frame: &Value) -> Option<(&str, &str)> {
    let reply = frame["type"] == "control" && frame["action"] == "reply";
    let text = frame["text"]
        .as_str()
        .filter(|text| reply && !text.is_empty())?;
    Some((text, frame["seal"].as_str()?))
}

/// A requester's ask to be told when this Session is next idle: the pipe to tell and the id of
/// the message that asked (chunk-ee1znnv6.js `CQi` and chunk-nve6b5rm.js).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleRequest {
    pub reply: String,
    pub msg_id: String,
}

/// The `notify_when_idle` frame `frame`, vetted by the inbox at `own` for the Session `session`.
pub fn idle_request(frame: &Value, session: &str, own: &str) -> Result<IdleRequest, Dropped> {
    for_session(frame, session)?;
    let (Some(from), Some(msg_id)) = (frame["from"].as_str(), frame["msg_id"].as_str()) else {
        return Err(Dropped::Malformed);
    };
    let reply = reply_target(from, own).ok_or(Dropped::Unvettable)?;
    if canonical(&reply) == canonical(own) {
        return Err(Dropped::SelfTarget);
    }
    Ok(IdleRequest {
        reply,
        msg_id: msg_id.to_owned(),
    })
}

/// A `peer_idle_notice` frame: the request it answers, the state it reports and when the
/// Session's Turn finished (chunk-ee1znnv6.js `RQi`).
#[derive(Debug, Clone, PartialEq)]
pub struct IdleReply {
    pub orig_msg_id: String,
    pub state: String,
    pub finished_at: Option<u64>,
    /// The permission-mode class the other Session says it is of.
    pub from_mode: Option<String>,
}

/// The `peer_idle_notice` frame `frame`.
pub fn idle_reply(frame: &Value, session: &str) -> Result<IdleReply, Dropped> {
    for_session(frame, session)?;
    let (Some(orig), Some(state)) = (frame["orig_msg_id"].as_str(), frame["state"].as_str()) else {
        return Err(Dropped::Malformed);
    };
    Ok(IdleReply {
        orig_msg_id: orig.to_owned(),
        state: state.to_owned(),
        finished_at: frame["finished_at"].as_u64(),
        from_mode: frame["from_mode"].as_str().map(str::to_owned),
    })
}

/// A notice this Session owes a requester: the pipe to send it to, the request it answers, the
/// state it reports and when the Session's Turn finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owed {
    pub reply: String,
    pub msg_id: String,
    pub state: &'static str,
    pub finished_at: Option<u64>,
}

impl Owed {
    /// The frame of this notice from the inbox at `own`, with the id `msg_id` of its own
    /// (chunk-nve6b5rm.js, the `peer_idle_notice` sender, and chunk-8kpxvynn.js `DLe`).
    pub fn frame(&self, own: &str, msg_id: &str) -> Value {
        let mut frame = json!({
            "type": "control",
            "action": "peer_idle_notice",
            "orig_msg_id": self.msg_id,
            "state": self.state,
        });
        if let Some(at) = self.finished_at {
            frame["finished_at"] = at.into();
        }
        frame["from"] = address(own).into();
        frame["msgV"] = 1.into();
        frame["msg_id"] = msg_id.into();
        frame
    }
}

struct Subscriber {
    target: String,
    reply: String,
    msg_id: String,
    at: u64,
}

/// What became of a request to be told when the Session is next idle (chunk-ee1znnv6.js `AQi`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subscribed {
    Recorded,
    /// The table holds no more: the requester is told at once that no notice will come.
    Full,
    Invalid,
}

/// This Session's idle subscriptions and the state that decides when they are answered
/// (chunk-ee1znnv6.js `F`, `AQi`, `czs`, `J` and `uzs`). A connection proves its peer only by
/// its token, so each subscription is an authenticated one without a known process.
#[derive(Default)]
pub struct Watch {
    subscribers: Vec<Subscriber>,
    idle: bool,
    busy_seen: bool,
    turn_ended: bool,
    idle_since: u64,
    exited: bool,
    due: Option<u64>,
}

impl Watch {
    #[cfg(all(test, windows))]
    pub(crate) fn has_subscribers(&self) -> bool {
        !self.subscribers.is_empty()
    }

    /// Records `request` at `now`, to be answered at the Session's next idle transition, or
    /// after a short settling time when the Session is idle already.
    pub fn subscribe(&mut self, request: &IdleRequest, now: u64) -> Subscribed {
        let Some(target) = canonical(&request.reply) else {
            return Subscribed::Invalid;
        };
        if !is_message_id(&request.msg_id) {
            return Subscribed::Invalid;
        }
        if self.exited {
            return Subscribed::Full;
        }
        self.expire(now);
        let same = self
            .subscribers
            .iter()
            .filter(|subscriber| subscriber.target == target)
            .count();
        if same >= PER_TARGET || self.subscribers.len() >= TABLE {
            return Subscribed::Full;
        }
        self.subscribers.push(Subscriber {
            target,
            reply: request.reply.clone(),
            msg_id: request.msg_id.clone(),
            at: now,
        });
        if self.idle {
            self.settle(now);
        }
        Subscribed::Recorded
    }

    /// The notice that tells the requester of `request` that no idle notice will come.
    pub fn unavailable(request: &IdleRequest) -> Owed {
        Owed {
            reply: request.reply.clone(),
            msg_id: request.msg_id.clone(),
            state: "unavailable",
            finished_at: None,
        }
    }

    fn settle(&mut self, now: u64) {
        self.due.get_or_insert(now + SETTLE_MS);
    }

    fn expire(&mut self, now: u64) {
        self.subscribers
            .retain(|subscriber| now.saturating_sub(subscriber.at) <= EXPIRY_MS);
    }

    /// Follows whether the Session is `busy` at `now`. An idle transition after a busy stretch
    /// ends a Turn; one with subscribers sets the time their notices are due.
    pub fn update(&mut self, busy: bool, now: u64) {
        if busy {
            self.busy_seen = true;
        }
        let idle = !busy;
        if idle == self.idle {
            return;
        }
        self.idle = idle;
        if idle {
            if self.busy_seen {
                self.turn_ended = true;
                self.idle_since = now;
                self.busy_seen = false;
            } else if !self.turn_ended {
                self.idle_since = now;
            }
            if !self.subscribers.is_empty() {
                self.settle(now);
            }
        } else {
            self.due = None;
        }
    }

    /// When the notices of an idle Session are due.
    pub fn due(&self) -> Option<u64> {
        self.due
    }

    /// The notices due at `now`, once each: every subscriber of an idle Session is told and
    /// forgotten.
    pub fn fire(&mut self, now: u64) -> Vec<Owed> {
        if self.due.is_none_or(|due| due > now) {
            return Vec::new();
        }
        self.due = None;
        self.expire(now);
        if !self.idle {
            return Vec::new();
        }
        let finished_at = self.turn_ended.then_some(self.idle_since);
        self.take("idle", finished_at)
    }

    /// The notices owed when the Session exits at `now`: idle when it was idle, else exited. No
    /// subscription is taken after this.
    pub fn exit(&mut self, now: u64) -> Vec<Owed> {
        self.exited = true;
        self.due = None;
        self.expire(now);
        match self.idle {
            true => {
                let finished_at = self.turn_ended.then_some(self.idle_since);
                self.take("idle", finished_at)
            }
            false => self.take("exited", Some(now)),
        }
    }

    fn take(&mut self, state: &'static str, finished_at: Option<u64>) -> Vec<Owed> {
        (self.subscribers.drain(..))
            .map(|subscriber| Owed {
                reply: subscriber.reply,
                msg_id: subscriber.msg_id,
                state,
                finished_at,
            })
            .collect()
    }
}

/// An idle notice for this Session's own request: what the other Session reported, the label
/// it was asked under and when its Turn finished (chunk-ee1znnv6.js `PQi` and `ie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleNotice {
    pub kind: &'static str,
    pub label: String,
    pub finished_at: Option<u64>,
    /// The class of the Session that sent it; None for this Session's own notice, that its
    /// request expired.
    pub from_mode: Option<String>,
}

struct Expected {
    msg_id: String,
    label: String,
    target: String,
    at: u64,
}

/// This Session's requests to be told when another Session is idle (chunk-ee1znnv6.js `xQi`,
/// `PQi` and `ie`): each admits one notice.
#[derive(Default)]
pub struct Outstanding {
    expected: Vec<Expected>,
}

impl Outstanding {
    /// Each unanswered request needs space for at most one notice.
    #[cfg(windows)]
    pub(crate) fn pending(&self) -> usize {
        self.expected.len()
    }

    /// Records the request `msg_id` to the Session `label` at the pipe `target`, made at `now`.
    /// Only the newest requests to one Session are kept.
    pub fn expect(
        &mut self,
        msg_id: &str,
        label: &str,
        target: &str,
        now: u64,
    ) -> Result<(), &'static str> {
        let target = canonical(target).ok_or("invalid-target")?;
        let mut same: Vec<usize> = (self.expected.iter().enumerate())
            .filter(|(_, expected)| expected.target == target)
            .map(|(index, _)| index)
            .collect();
        while same.len() > PRIORS {
            let index = same.remove(1);
            self.expected.remove(index);
            same.iter_mut()
                .filter(|later| **later > index)
                .for_each(|later| *later -= 1);
        }
        if self.expected.len() - same.len() >= TABLE {
            return Err("cap");
        }
        self.expected.push(Expected {
            msg_id: msg_id.to_owned(),
            label: label_of(label),
            target,
            at: now,
        });
        Ok(())
    }

    /// The notice `reply` brings, when it answers a request still outstanding at `now`; that
    /// request is then settled, and an idle or exited Session settles every request to it.
    pub fn admit(&mut self, reply: &IdleReply, now: u64) -> Option<IdleNotice> {
        let index =
            (self.expected.iter()).position(|expected| expected.msg_id == reply.orig_msg_id)?;
        let expected = self.expected.remove(index);
        if now.saturating_sub(expected.at) > EXPIRY_MS {
            return None;
        }
        let kind = match reply.state.as_str() {
            "idle" => "idle",
            "exited" => "exited",
            _ => "unavailable",
        };
        if kind != "unavailable" {
            self.expected
                .retain(|other| other.target != expected.target);
        }
        Some(IdleNotice {
            kind,
            label: expected.label,
            finished_at: reply.finished_at.filter(|_| kind != "unavailable"),
            from_mode: reply.from_mode.clone(),
        })
    }

    /// Withdraws the request `msg_id`, which could not be sent.
    pub fn forget(&mut self, msg_id: &str) {
        self.expected.retain(|expected| expected.msg_id != msg_id);
    }

    /// The requests no notice answered within their time at `now`, each Session's once.
    pub fn expired(&mut self, now: u64) -> Vec<IdleNotice> {
        let mut notices = Vec::new();
        while let Some(index) =
            (self.expected.iter()).position(|expected| now.saturating_sub(expected.at) > EXPIRY_MS)
        {
            let expected = self.expected.remove(index);
            let newer = (self.expected.iter())
                .any(|other| other.target == expected.target && other.at > expected.at);
            if newer {
                continue;
            }
            self.expected
                .retain(|other| other.target != expected.target);
            notices.push(IdleNotice {
                kind: "expired",
                label: expected.label,
                finished_at: None,
                from_mode: None,
            });
        }
        notices
    }

    /// When the oldest request expires.
    pub fn due(&self) -> Option<u64> {
        (self.expected.iter())
            .map(|expected| expected.at + EXPIRY_MS + 1)
            .min()
    }
}

/// The label a notice names a Session by (chunk-ee1znnv6.js `KNr` and `E`): its name with
/// control characters, angle brackets, guillemets, quotes and brackets as spaces, runs of space
/// as one, at most 100 characters, or `(unnamed session)`.
fn label_of(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .take(LABEL * 8)
        .map(|c| match c {
            '<' | '>' | '«' | '»' | '"' | '[' | ']' => ' ',
            c if c.is_control() || c.is_whitespace() => ' ',
            c => c,
        })
        .collect();
    let words: Vec<&str> = cleaned.split(' ').filter(|word| !word.is_empty()).collect();
    let joined: String = words.join(" ").chars().take(LABEL).collect();
    match joined.is_empty() {
        true => "(unnamed session)".into(),
        false => joined,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0b7e1c6a-3f2d-4e8a-9c1b-2d3e4f5a6b7c";
    const OTHER: &str = "9a8b7c6d-5e4f-4a3b-8c2d-1e0f9a8b7c6d";

    fn hex(c: char) -> String {
        c.to_string().repeat(32)
    }

    /// chunk-sgwgm3b0.js `l2e` and `ej`: a pipe of this machine by any separator and case, with
    /// `LOCAL\` kept; nothing else.
    #[test]
    fn a_pipe_is_named_by_its_last_segment_and_spelled_one_way() {
        assert_eq!(pipe_name(r"\\.\pipe\inbox").as_deref(), Some("inbox"));
        assert_eq!(pipe_name("//?/PIPE/Inbox").as_deref(), Some("Inbox"));
        assert_eq!(pipe_name(r"\\.\pipe\local\x").as_deref(), Some(r"LOCAL\x"));
        assert_eq!(pipe_name(r"\\.\pipe\LOCAL").as_deref(), Some("LOCAL"));
        for refused in [
            r"\\server\pipe\inbox",
            r"\\.\pipe\a\b",
            r"\\.\pipe\LOCAL\a\b",
            r"\\.\pipe\",
            r"\\.\pipe\..",
            r"\\.\pipe\name.",
            r"\\.\pipe\name ",
            r"\\?\pipe/x",
            r"C:\x\inbox.sock",
            "inbox",
        ] {
            assert_eq!(pipe_name(refused), None, "{refused}");
        }
        assert_eq!(
            canonical(r"//./PIPE/LOCAL/Ryuzi-MSG-AB").as_deref(),
            Some(r"\\.\pipe\local\ryuzi-msg-ab")
        );
        assert_eq!(canonical(r"C:\x"), None);
        let default = default_path(&hex('a'));
        assert_eq!(default, format!(r"\\.\pipe\LOCAL\ryuzi-msg-{}", hex('a')));
        assert!(in_namespace(&default));
        assert!(in_namespace(&format!(r"\\.\pipe\RYUZI-msg-{}", hex('B'))));
        assert!(!in_namespace(r"\\.\pipe\my-inbox"));
        assert!(!in_namespace(&format!(
            r"\\.\pipe\ryuzi-msg-{}",
            "a".repeat(31)
        )));
    }

    /// chunk-nve6b5rm.js `Ie` and `_hc`: the reference's refusals of an explicit path, in its
    /// order: another machine first, then an empty or relative path, then one that is no pipe.
    #[test]
    fn an_explicit_path_is_refused_in_the_reference_words() {
        assert_eq!(explicit(r"\\.\pipe\my-inbox"), Ok(()));
        assert_eq!(
            explicit(r"\\server\pipe\inbox").unwrap_err(),
            r"--messaging-socket-path \\server\pipe\inbox is not a usable local socket address (a remote/UNC path, or a pipe name with extra segments or a trailing dot/space)."
        );
        assert_eq!(explicit("").unwrap_err(), EMPTY_PATH);
        assert_eq!(
            explicit("inbox.sock").unwrap_err(),
            "--messaging-socket-path must be an absolute path, got: inbox.sock"
        );
        assert_eq!(
            explicit(r"C:\x\inbox.sock").unwrap_err(),
            r"--messaging-socket-path on Windows must be a named-pipe path like \\.\pipe\<name>, got: C:\x\inbox.sock"
        );
        assert_eq!(
            live(r"\\.\pipe\x"),
            r"--messaging-socket-path points to a live socket: \\.\pipe\x. Another process is listening there. Remove it or choose a different path."
        );
        assert_eq!(
            unbound(r"\\.\pipe\x", "EACCES"),
            r"--messaging-socket-path: cannot bind at \\.\pipe\x (EACCES): another process owns this pipe name; choose a different \\.\pipe\<name>."
        );
        assert_eq!(
            unbound(
                r"\\.\pipe\x",
                "Error: listen EADDRINUSE on the requested socket path"
            ),
            r"--messaging-socket-path: cannot bind at \\.\pipe\x (Error: listen EADDRINUSE on the requested socket path): the named pipe could not be created."
        );
        assert_eq!(
            unpublished(r"\\.\pipe\x", "EACCES"),
            r"--messaging-socket-path: bound \\.\pipe\x but could not publish its auth key (EACCES); peers could not authenticate, so the inbox was closed. Check that the session registry directory is writable by you."
        );
    }

    /// chunk-sgwgm3b0.js `Gve` and `Ok`, chunk-nve6b5rm.js `dzs`: an address round-trips, and an
    /// inbox answers only a default inbox's pipe.
    #[test]
    fn a_reply_goes_only_to_a_default_inbox() {
        let own = default_path(&hex('a'));
        let other = default_path(&hex('b'));
        assert_eq!(address(&other), format!("uds:{other}"));
        assert_eq!(address(r"\\.\pipe\a b"), r"uds:\\.\pipe\a%20b");
        assert_eq!(reply_target(&address(&other), &own), Some(other.clone()));
        assert_eq!(
            reply_target(&format!("uds:{}", other.replace("LOCAL", "%4cOCAL")), &own),
            Some(other.clone())
        );
        assert_eq!(reply_target(&other, &own), None);
        assert_eq!(reply_target(&address(r"\\.\pipe\my-inbox"), &own), None);
        assert_eq!(reply_target("uds:", &own), None);
        let request = json!({"type": "control", "action": "notify_when_idle",
            "from": address(&own), "msg_id": ID});
        assert_eq!(idle_request(&request, "s", &own), Err(Dropped::SelfTarget));
        let request = json!({"from": address(&other), "msg_id": ID, "session_id": "t"});
        assert_eq!(
            idle_request(&request, "s", &own),
            Err(Dropped::OtherSession)
        );
        assert_eq!(
            idle_request(&json!({"from": address(&other)}), "s", &own),
            Err(Dropped::Malformed)
        );
    }

    /// chunk-48dbct1s.js `$Jd` and `LJd`: the peer's and the child's tokens prove different
    /// identities, and nothing else proves either.
    #[test]
    fn the_peer_and_the_child_are_told_apart() {
        let (peer, child) = (hex('1'), hex('2'));
        assert_eq!(identify(&peer, &peer, &child), Some(Identity::Peer));
        assert_eq!(identify(&child, &peer, &child), Some(Identity::Child));
        let others = [
            String::new(),
            hex('3'),
            peer[..31].to_owned(),
            format!("{peer}0"),
        ];
        for other in &others {
            assert_eq!(identify(other, &peer, &child), None, "{other}");
        }
        assert!(is_token(&peer) && !is_token(&hex('A')) && !is_token("12"));
        let line = auth_line(&peer);
        assert!(line.ends_with('\n') && line.matches('\n').count() == 1);
        let frame: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(frame, json!({"type": "auth", "token": peer}));
        assert!(is_auth(&frame) && !is_auth(&json!({"type": "user"})));
    }

    /// chunk-nve6b5rm.js `Re`: a message needs text, may name only this Session, keeps a
    /// well-formed id and defaults to the next priority.
    #[test]
    fn a_message_is_admitted_with_its_sender_and_identity() {
        let frame = json!({"type": "user", "message": {"role": "user", "content": "hi"},
            "from": "uds:x", "msg_id": ID, "session_id": "s", "priority": "later"});
        assert_eq!(
            delivery(&frame, "s", Identity::Peer, Some(7), 9),
            Ok(Delivery {
                content: "hi".into(),
                from: "uds:x".into(),
                msg_id: Some(ID.into()),
                identity: Identity::Peer,
                priority: "later".into(),
                pid: Some(7),
                at: 9,
            })
        );
        let bare = json!({"type": "user", "message": {"content": "hi"}, "msg_id": "x",
            "priority": "soon"});
        let admitted = delivery(&bare, "s", Identity::Child, None, 0).unwrap();
        assert_eq!(
            (
                admitted.from.as_str(),
                admitted.msg_id,
                admitted.priority.as_str()
            ),
            ("unknown", None, "next")
        );
        let of = |from: &str, pid| {
            let frame = json!({"message": {"content": "hi"}, "from": from});
            let admitted = delivery(&frame, "s", Identity::Peer, pid, 0);
            admitted.unwrap().sender()
        };
        assert_eq!(of("uds:x", Some(7)).as_deref(), Some("from:uds:x"));
        assert_eq!(of("unknown", Some(7)).as_deref(), Some("pid:7"));
        assert_eq!(of("unknown", None), None);
        assert_eq!(
            delivery(
                &json!({"message": {"content": ""}}),
                "s",
                Identity::Peer,
                None,
                0
            ),
            Err(Dropped::NoContent)
        );
        assert_eq!(
            delivery(
                &json!({"message": {"content": "x"}, "session_id": "t"}),
                "s",
                Identity::Peer,
                None,
                0
            ),
            Err(Dropped::OtherSession)
        );
    }

    fn request(c: char, msg_id: &str) -> IdleRequest {
        IdleRequest {
            reply: default_path(&hex(c)),
            msg_id: msg_id.into(),
        }
    }

    /// chunk-ee1znnv6.js `AQi`, `czs`, `J` and `uzs`: an idle Session answers after settling, a
    /// busy one when its Turn ends, each subscriber once, with the Turn's end.
    #[test]
    fn each_subscriber_is_told_once_at_the_next_idle_transition() {
        let mut watch = Watch::default();
        watch.update(false, 1_000);
        assert_eq!(
            watch.subscribe(&request('b', ID), 2_000),
            Subscribed::Recorded
        );
        assert_eq!(watch.due(), Some(2_750));
        assert!(watch.fire(2_749).is_empty());
        let owed = watch.fire(2_750);
        assert_eq!(
            owed,
            [Owed {
                reply: default_path(&hex('b')),
                msg_id: ID.into(),
                state: "idle",
                finished_at: None,
            }]
        );
        assert!(watch.fire(9_000).is_empty());
        watch.update(true, 10_000);
        assert_eq!(
            watch.subscribe(&request('b', OTHER), 11_000),
            Subscribed::Recorded
        );
        assert_eq!(watch.due(), None);
        watch.update(false, 12_000);
        let owed = watch.fire(12_750);
        assert_eq!(owed.len(), 1);
        assert_eq!(owed[0].finished_at, Some(12_000));
        watch.update(true, 13_000);
        watch.update(false, 14_000);
        assert!(
            watch.fire(20_000).is_empty(),
            "a second transition told again"
        );
        let frame = owed[0].frame(&default_path(&hex('a')), ID);
        assert_eq!(
            frame,
            json!({"type": "control", "action": "peer_idle_notice", "orig_msg_id": OTHER,
                "state": "idle", "finished_at": 12_000, "from": address(&default_path(&hex('a'))),
                "msgV": 1, "msg_id": ID})
        );
    }

    /// chunk-ee1znnv6.js `uzs("exited")`: a pending subscription is answered at exit, idle when
    /// the Session was idle and exited when it was busy; none is taken after.
    #[test]
    fn a_pending_subscription_is_answered_at_exit() {
        let mut watch = Watch::default();
        watch.update(true, 1_000);
        watch.subscribe(&request('b', ID), 2_000);
        let owed = watch.exit(3_000);
        assert_eq!(
            (owed[0].state, owed[0].finished_at),
            ("exited", Some(3_000))
        );
        assert_eq!(
            watch.subscribe(&request('b', OTHER), 3_500),
            Subscribed::Full
        );
        let mut watch = Watch::default();
        watch.update(true, 1_000);
        watch.update(false, 2_000);
        watch.subscribe(&request('b', ID), 2_100);
        let owed = watch.exit(2_200);
        assert_eq!((owed[0].state, owed[0].finished_at), ("idle", Some(2_000)));
    }

    /// chunk-ee1znnv6.js `AQi`: four subscriptions per reply address, 32 in all, an invalid id
    /// or address recorded nowhere, and a full table answered with `unavailable`.
    #[test]
    fn the_subscription_table_is_bounded() {
        let mut watch = Watch::default();
        watch.update(true, 0);
        assert_eq!(watch.subscribe(&request('b', "x"), 0), Subscribed::Invalid);
        let invalid = IdleRequest {
            reply: r"C:\x".into(),
            msg_id: ID.into(),
        };
        assert_eq!(watch.subscribe(&invalid, 0), Subscribed::Invalid);
        for _ in 0..PER_TARGET {
            assert_eq!(watch.subscribe(&request('b', ID), 0), Subscribed::Recorded);
        }
        assert_eq!(watch.subscribe(&request('b', ID), 0), Subscribed::Full);
        let unavailable = Watch::unavailable(&request('b', ID));
        assert_eq!(
            (unavailable.state, unavailable.finished_at),
            ("unavailable", None)
        );
        let mut watch = Watch::default();
        for n in 0..TABLE {
            let reply = default_path(&format!("{n:032x}"));
            let request = IdleRequest {
                reply,
                msg_id: ID.into(),
            };
            assert_eq!(watch.subscribe(&request, 0), Subscribed::Recorded);
        }
        assert_eq!(watch.subscribe(&request('f', ID), 0), Subscribed::Full);
        // An expired subscription frees its place.
        assert_eq!(
            watch.subscribe(&request('f', ID), EXPIRY_MS + 1),
            Subscribed::Recorded
        );
    }

    /// chunk-ee1znnv6.js `PQi`: a notice is admitted only for an outstanding request, once; an
    /// idle or exited Session settles every request to it, an unknown state reads unavailable.
    #[test]
    fn an_idle_notice_is_admitted_once_for_its_own_request() {
        let target = default_path(&hex('b'));
        let mut outstanding = Outstanding::default();
        outstanding
            .expect(ID, "worker\u{7}<one>", &target, 0)
            .unwrap();
        outstanding.expect(OTHER, "worker", &target, 1).unwrap();
        let reply = |id: &str, state: &str| IdleReply {
            orig_msg_id: id.into(),
            state: state.into(),
            finished_at: Some(5),
            from_mode: None,
        };
        assert_eq!(outstanding.admit(&reply("nope", "idle"), 2), None);
        assert_eq!(
            outstanding.admit(&reply(ID, "idle"), 2),
            Some(IdleNotice {
                kind: "idle",
                label: "worker one".into(),
                finished_at: Some(5),
                from_mode: None,
            })
        );
        assert_eq!(
            outstanding.admit(&reply(ID, "idle"), 3),
            None,
            "admitted twice"
        );
        assert_eq!(outstanding.admit(&reply(OTHER, "idle"), 3), None);
        outstanding.expect(ID, "", &target, 4).unwrap();
        let notice = outstanding.admit(&reply(ID, "gone"), 5).unwrap();
        assert_eq!(
            (notice.kind, notice.label.as_str(), notice.finished_at),
            ("unavailable", "(unnamed session)", None)
        );
        assert_eq!(
            outstanding.expect(ID, "x", r"C:\x", 6),
            Err("invalid-target")
        );
    }

    /// chunk-ee1znnv6.js `xQi` and `ie`: the newest requests to one Session are kept, and an
    /// unanswered one expires once per Session.
    #[test]
    fn outstanding_requests_are_trimmed_and_expire() {
        let target = default_path(&hex('b'));
        let mut outstanding = Outstanding::default();
        for at in 0..5 {
            outstanding
                .expect(&format!("{at}"), "w", &target, at)
                .unwrap();
        }
        let kept: Vec<&str> = (outstanding.expected.iter())
            .map(|expected| expected.msg_id.as_str())
            .collect();
        assert_eq!(kept, ["0", "2", "3", "4"]);
        assert_eq!(outstanding.due(), Some(EXPIRY_MS + 1));
        let expired = outstanding.expired(EXPIRY_MS + 10);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].kind, "expired");
        assert!(outstanding.expected.is_empty());
    }
}
