//! A Session's inbox for local peers (f12-background-and-delegated-work R20): the named pipe it
//! serves, the key it publishes beside its registration so that the profile's other Sessions can
//! authenticate, the messages and idle requests it admits, the idle notices and receipts it
//! owes, and the sending end that reaches another Session's inbox. The decisions are the
//! domain's (`domain::peer`); this module does the pipes, files and threads.

use std::collections::VecDeque;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::{history, process};
use super::pipe::{self, Connection, Listener};
use super::{Keys, Profile};
use crate::domain::cross_session::{Class, Inbound, Setting};
use crate::domain::peer::guard::DropReason;
use crate::domain::peer::receipt::{self, Drops, Message, Origin, Receipt, Sent, Status, Told};
use crate::domain::peer::{
    self, Delivery, Identity, IdleNotice, Outstanding, Owed, Subscribed, Unsent, Watch,
};

/// How long a peer's inbox may take to accept a connection (chunk-cappy2yf.js `Ae`).
const SEND_WAIT: Duration = Duration::from_secs(5);
/// How long a Session has to take its person's reply.
const TAKEN_WAIT: Duration = Duration::from_secs(10);
/// How long an exiting Session spends on the notices it owes (chunk-nve6b5rm.js `Ce`).
const EXIT_WAIT: Duration = Duration::from_secs(3);
/// The most connections an inbox serves at once.
const CONNECTIONS: usize = 64;
/// Bound the work of one writer, including blank and malformed lines after authentication.
const LINES_PER_CONNECTION: usize = 64;
/// The most receipts that wait to be sent; what is due beyond them is not told.
const RECEIPTS: usize = 256;
/// The largest key file read (chunk-48dbct1s.js `Td`).
const KEY_LIMIT: u64 = 4096;

/// The fault a test asks the inbox for, in builds made for tests only.
fn fault(name: &str) -> bool {
    super::fault(name)
}

/// The machine's process domain: the platform as Node names it and the DNS host name
/// (chunk-6nn9fxhd.js `lz`; bg-launch-piped.json `expected.profile.session`).
pub fn pid_domain() -> String {
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    };
    format!("{platform}:{}", process::host_name())
}

/// A Session's inbox: its pipe, served on threads of its own until it is dropped, and the key
/// file that advertises it to the profile.
pub struct Inbox {
    handle: Handle,
    key: PathBuf,
    accepting: Option<JoinHandle<()>>,
    notifying: Option<JoinHandle<()>>,
}

struct Shared {
    path: String,
    sessions: PathBuf,
    peer: String,
    child: String,
    state: Mutex<State>,
    changed: Condvar,
    /// One deadline for the whole exit, including sends already in progress.
    shutdown: OnceLock<Instant>,
}

#[derive(Default)]
struct State {
    session: String,
    busy: Option<bool>,
    watch: Watch,
    outstanding: Outstanding,
    deliveries: VecDeque<Delivery>,
    /// What the Session's person replied from the agent view, each with the number its connection
    /// waits with until the Session took it.
    replies: VecDeque<(u64, String)>,
    /// The number of the last reply.
    replied: u64,
    notices: Vec<IdleNotice>,
    owed: Vec<Owed>,
    /// The messages this Session sent that their recipients may tell of, and what they told.
    sent: Sent,
    told: Vec<Told>,
    /// The receipts this Session owes, and the drops it tells of together.
    receipts: Vec<Receipt>,
    drops: Drops,
    /// The Session's permission-mode class, which its notices state.
    mode: Option<Class>,
    /// Messages the Session took and has not yet given its Model, or holds for review: it is
    /// not idle for a subscriber until they are settled.
    waiting: bool,
    /// Messages were taken and the Session has not reported since whether it is busy.
    taken: bool,
    /// Wakes the Session when something arrived for it.
    waker: Option<Waker>,
    /// Reads the `crossSessionInbound` setting in force now.
    setting: Option<ReadSetting>,
}

type Waker = Box<dyn Fn() + Send>;
type ReadSetting = Box<dyn Fn() -> Setting + Send>;

impl State {
    fn wake(&self) {
        if let Some(waker) = &self.waker {
            waker();
        }
    }

    fn refusing(&self) -> bool {
        self.setting.as_ref().is_some_and(|read| read().refuses())
    }

    /// Owes the sender of `delivery` the receipt that it is `status`, from the inbox at `own`.
    fn tell(&mut self, own: &str, delivery: &Delivery, status: Status) {
        self.owe(Origin::of(delivery, own).map(|origin| Receipt {
            origin,
            status,
            others: Vec::new(),
        }));
    }

    /// Owes the sender of `delivery` that it was dropped for `reason` as it came, which is told
    /// together with others like it.
    fn dropped(&mut self, own: &str, delivery: &Delivery, reason: DropReason) {
        if let Some(origin) = Origin::of(delivery, own) {
            let receipts = self.drops.note(origin, reason, process::now_ms());
            self.owe(receipts);
        }
    }

    fn owe(&mut self, receipts: impl IntoIterator<Item = Receipt>) {
        self.receipts.extend(receipts);
        self.receipts.truncate(RECEIPTS);
    }

    /// Whether a message still has to reach the Model or a person.
    fn holding(&self) -> bool {
        self.waiting || self.taken || !self.deliveries.is_empty() || !self.replies.is_empty()
    }
}

impl Shared {
    /// Whether `seal` is the profile's own for the reply `text` to this inbox.
    fn sealed(&self, text: &str, seal: &str) -> bool {
        let profile = self.sessions.parent().map(Profile::at);
        let keys = profile.and_then(|profile| Keys::load(&profile).ok());
        keys.is_some_and(|keys| keys.seal(&self.path, text) == seal)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inbox {
    /// Binds this Session's inbox in the current profile: the pipe `explicit` names, or a fresh
    /// default pipe. An explicit pipe that cannot be served is refused in the reference's words;
    /// a default one that cannot be bound or keyed leaves the Session without an inbox.
    pub fn bind(explicit: Option<&str>) -> Result<Option<Inbox>, String> {
        let sessions = super::super::profile::data_dir().map(|root| root.join("sessions"));
        match sessions {
            Some(sessions) => Inbox::bind_in(&sessions, explicit),
            None => Ok(None),
        }
    }

    /// [`Inbox::bind`] with its key published in the folder `sessions`.
    pub fn bind_in(sessions: &Path, explicit: Option<&str>) -> Result<Option<Inbox>, String> {
        let path = match explicit {
            Some(path) => {
                peer::explicit(path)?;
                // A pipe someone serves is live (chunk-nve6b5rm.js `Oe`); one whose every
                // instance is busy is not, and binding it fails below.
                if Connection::connect(path, Instant::now()).is_ok() {
                    return Err(peer::live(path));
                }
                path.to_owned()
            }
            None => match random_hex(16) {
                Ok(hex) => peer::default_path(&hex),
                Err(_) => return Ok(None),
            },
        };
        let listener = match Listener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if explicit.is_some() => {
                return Err(peer::unbound(&path, &bind_cause(&error)))
            }
            Err(_) => return Ok(None),
        };
        let tokens = random_hex(16).and_then(|peer| Ok((peer, random_hex(16)?)));
        let Ok((peer_token, child_token)) = tokens else {
            return Ok(None);
        };
        // An inbox no other Session can authenticate to is closed, not advertised
        // (chunk-nve6b5rm.js `unadvertised`).
        let key = match publish(sessions, &path, &peer_token) {
            Ok(key) => key,
            Err(error) => {
                drop(listener);
                return match explicit {
                    Some(path) => Err(peer::unpublished(path, &code_of(&error))),
                    None => Ok(None),
                };
            }
        };
        let shared = Arc::new(Shared {
            path,
            sessions: sessions.to_path_buf(),
            peer: peer_token,
            child: child_token,
            state: Mutex::default(),
            changed: Condvar::new(),
            shutdown: OnceLock::new(),
        });
        let accepting = thread::spawn({
            let shared = Arc::clone(&shared);
            move || accept(listener, &shared)
        });
        let notifying = thread::spawn({
            let shared = Arc::clone(&shared);
            move || notify(&shared)
        });
        Ok(Some(Inbox {
            handle: Handle(shared),
            key,
            accepting: Some(accepting),
            notifying: Some(notifying),
        }))
    }
}

/// What a Session does with its inbox while the inbox serves it: what arrived, what it waits
/// for, and how busy it is.
#[derive(Clone)]
pub struct Handle(Arc<Shared>);

impl std::ops::Deref for Inbox {
    type Target = Handle;

    fn deref(&self) -> &Handle {
        &self.handle
    }
}

impl Handle {
    /// The pipe this inbox serves, which the Session's registration advertises.
    pub fn path(&self) -> &str {
        &self.0.path
    }

    /// Follows the Session `session` and whether it is `busy`: an idle transition answers the
    /// requesters waiting for it, after a short settling time.
    pub fn update(&self, busy: bool, session: &str) {
        let mut state = self.0.state();
        if state.session != session {
            // The next conversation did not ask for the last one's notices. What became of the
            // messages it sent is still told.
            if !state.session.is_empty() {
                state.outstanding = Outstanding::default();
                state.notices.clear();
            }
            state.session = session.to_owned();
        }
        let taken = std::mem::take(&mut state.taken);
        if state.busy != Some(busy) {
            state.busy = Some(busy);
            state.watch.update(busy, process::now_ms());
        } else if !taken {
            return;
        }
        drop(state);
        self.0.changed.notify_all();
    }

    /// The messages peers sent that this inbox admitted, oldest first.
    pub fn take_deliveries(&self) -> Vec<Delivery> {
        let mut state = self.0.state();
        state.taken |= !state.deliveries.is_empty();
        state.deliveries.drain(..).collect()
    }

    /// The oldest reply the Session's person sent from the agent view ([`super::reply`]), who
    /// is told that the Session took it.
    pub fn take_reply(&self) -> Option<String> {
        let mut state = self.0.state();
        let (_, reply) = state.replies.pop_front()?;
        state.taken = true;
        drop(state);
        self.0.changed.notify_all();
        Some(reply)
    }

    /// The idle notices that answered this Session's own requests, in the order they came.
    pub fn take_notices(&self) -> Vec<IdleNotice> {
        std::mem::take(&mut self.0.state().notices)
    }

    /// Records this Session's request `msg_id` to be told when the Session `label` at the pipe
    /// `target` is next idle; that Session's one notice for it is then admitted. A Session that
    /// takes no inbound traffic asks for none (chunk-p71w9t4m.js `g`).
    pub fn expect_idle(&self, msg_id: &str, label: &str, target: &str) -> Result<(), &'static str> {
        let mut state = self.0.state();
        if state.refusing() {
            return Err("refused");
        }
        if state.notices.len() + state.outstanding.pending() >= peer::QUEUED {
            return Err("cap");
        }
        let result = state
            .outstanding
            .expect(msg_id, label, target, process::now_ms());
        drop(state);
        self.0.changed.notify_all();
        result
    }

    /// Withdraws the request `msg_id`, which could not be sent.
    pub fn forget_idle(&self, msg_id: &str) {
        self.0.state().outstanding.forget(msg_id);
    }

    /// Follows the message `msg_id` to the Session `label` at the pipe `path`, which is about to
    /// be sent. Whether that Session can tell what becomes of it: only a default inbox is told.
    pub fn expect_receipt(&self, msg_id: &str, label: &str, path: &str) -> bool {
        let own = self.path();
        if peer::reply_target(&peer::address(own), own).is_none() {
            return false;
        }
        self.0.state().sent.expect(Message {
            msg_id: msg_id.to_owned(),
            label: label.to_owned(),
            path: path.to_owned(),
        });
        true
    }

    /// Withdraws the message `msg_id`, which could not be sent.
    pub fn forget_receipt(&self, msg_id: &str) {
        self.0.state().sent.forget(msg_id);
    }

    /// What the recipients of this Session's own messages told of them.
    pub fn take_receipts(&self) -> Vec<Told> {
        std::mem::take(&mut self.0.state().told)
    }

    /// Tells the sender of `delivery` that it is `status`, when it left an address to tell.
    pub fn tell(&self, delivery: &Delivery, status: Status) {
        self.0.state().tell(self.path(), delivery, status);
        self.0.changed.notify_all();
    }

    /// Tells the sender of `delivery` that it was dropped for `reason` as it came. A held one
    /// that is dropped after all is told with [`Handle::tell`]: its sender waits for that word
    /// (chunk-cktbc012.js `B`).
    pub fn dropped(&self, delivery: &Delivery, reason: DropReason) {
        self.0.state().dropped(self.path(), delivery, reason);
        self.0.changed.notify_all();
    }

    /// How this Session is named in the chain of Sessions a message passed through.
    pub fn hop(&self) -> String {
        hex_digest(&peer::address(self.path()))[..24].to_owned()
    }

    /// Says whether messages this Session took still wait, for its Model or for review.
    pub fn set_waiting(&self, waiting: bool) {
        let mut state = self.0.state();
        if state.waiting != waiting {
            state.waiting = waiting;
            drop(state);
            self.0.changed.notify_all();
        }
    }

    /// Sets the permission-mode class the Session's notices state.
    pub fn set_class(&self, class: Class) {
        self.0.state().mode = Some(class);
    }

    /// Calls `waker` whenever a message or a notice arrives from now on, and at once for one
    /// that already waits.
    pub fn on_arrival(&self, waker: impl Fn() + Send + 'static) {
        let mut state = self.0.state();
        state.waker = Some(Box::new(waker));
        let waits = !state.deliveries.is_empty() || !state.replies.is_empty();
        if waits || !state.notices.is_empty() || !state.told.is_empty() {
            state.wake();
        }
    }

    /// Asks `read` for the `crossSessionInbound` setting whenever it matters: a Session that
    /// refuses inbound traffic takes no idle subscription and answers none (chunk-ee1znnv6.js
    /// `AQi` and `ee`).
    pub fn follow_setting(&self, read: impl Fn() -> Setting + Send + 'static) {
        self.0.state().setting = Some(Box::new(read));
    }

    /// The explicit `crossSessionInbound` value in force now.
    pub fn inbound(&self) -> Option<Inbound> {
        self.0.state().setting.as_ref()?().explicit()
    }

    /// The token this Session keeps for its own children, which only they may present.
    #[cfg(test)]
    fn child_token(&self) -> &str {
        &self.0.child
    }
}

impl Drop for Inbox {
    /// Answers the requests still waiting, then closes the pipe and removes the key
    /// (chunk-nve6b5rm.js `U`).
    fn drop(&mut self) {
        // Change the predicate under the notifier's lock so it cannot miss this wakeup.
        let shared = &self.handle.0;
        let state = shared.state();
        let _ = shared.shutdown.set(Instant::now() + EXIT_WAIT);
        drop(state);
        shared.changed.notify_all();
        // The waiting instance takes this connection, so the listener sees the stop. It stays
        // open until the listener has ended, so the listener finds it connected.
        let waking = Connection::connect(&shared.path, Instant::now() + Duration::from_secs(1));
        for worker in [self.accepting.take(), self.notifying.take()]
            .into_iter()
            .flatten()
        {
            let _ = worker.join();
        }
        drop(waking);
        let _ = fs::remove_file(&self.key);
    }
}

/// The reference's code for a failure to bind an explicit pipe: libuv reports a name another
/// process holds as `EADDRINUSE`, which the reference's listener turns into an error without a
/// code, and an invalid name as `EACCES` (chunk-nve6b5rm.js `xe` and `Ie`).
fn bind_cause(error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(5) => "Error: listen EADDRINUSE on the requested socket path".into(),
        Some(3 | 123) => "EACCES".into(),
        _ => format!("Error: {error}"),
    }
}

/// The code of a failed file operation as Node names it.
fn code_of(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "EACCES".into(),
        ErrorKind::NotFound => "ENOENT".into(),
        ErrorKind::AlreadyExists => "EEXIST".into(),
        _ => format!("Error: {error}"),
    }
}

fn random_hex(bytes: usize) -> io::Result<String> {
    super::random_hex(bytes)
}

/// The key file's name for the process `pid` and the pipe `path`: the id and the SHA-256 of the
/// pipe's one spelling (chunk-48dbct1s.js `GPi` and `qk`).
fn key_name(pid: u32, path: &str) -> Option<String> {
    let canonical = peer::canonical(path)?;
    Some(format!("{pid}.{}.key", hex_digest(&canonical)))
}

/// The SHA-256 of `text` in hexadecimal digits.
fn hex_digest(text: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The process id a key file's name gives, for `<pid>.<64 hex>.key` and, with `staged`, for
/// its staged copies `<pid>.<64 hex>.key.tmp.<hex>` (chunk-48dbct1s.js `wi` and `eB`).
fn key_owner(name: &str, staged: bool) -> Option<u32> {
    let (pid, rest) = name.split_once('.')?;
    let pid = pid
        .chars()
        .all(|c| c.is_ascii_digit())
        .then(|| pid.parse().ok())??;
    let (hash, rest) = rest.split_at_checked(64)?;
    if !hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
        return None;
    }
    match rest {
        ".key" => Some(pid),
        _ if staged => {
            let hex = rest.strip_prefix(".key.tmp.")?;
            (!hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(pid)
        }
        _ => None,
    }
}

/// Publishes the key of this process's inbox at `path` in `sessions`: the peer token, this
/// process's start and its process domain, readable by this user only (chunk-48dbct1s.js
/// `NJd`). The files an ended process of this machine left there are removed first
/// (chunk-48dbct1s.js `rB`).
fn publish(sessions: &Path, path: &str, token: &str) -> io::Result<PathBuf> {
    if fault("inbox-key") {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let pid = std::process::id();
    let name = key_name(pid, path).ok_or(ErrorKind::InvalidInput)?;
    fs::create_dir_all(sessions)?;
    let domain = pid_domain();
    reap(sessions, &domain);
    let target = sessions.join(&name);
    let _ = fs::remove_file(&target);
    let mut record = json!({"peerToken": token, "pidDomain": domain});
    if let Some(started) = process::started(pid) {
        record["procStart"] = started.to_string().into();
    }
    let stage = sessions.join(format!("{name}.tmp.{}", random_hex(4)?));
    let written = (|| {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
        const WRITE_DAC: u32 = 0x0004_0000;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC)
            .create_new(true)
            .open(&stage)?;
        super::private::protect_lock(&file)?;
        file.write_all(record.to_string().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&stage, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&stage);
    }
    written.map(|()| target)
}

/// Removes the key files of ended processes of this machine from `sessions`.
fn reap(sessions: &Path, domain: &str) {
    for entry in fs::read_dir(sessions).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| key_owner(name, true)) else {
            continue;
        };
        if !process::gone(pid) {
            continue;
        }
        let record = super::read_record(&entry.path(), KEY_LIMIT);
        let other = (record.as_ref())
            .and_then(|record| record["pidDomain"].as_str())
            .is_some_and(|other| other != domain);
        if !other {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Why no message can be sent to an inbox (chunk-48dbct1s.js `FJd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unvouched {
    NoKey,
    DeadOwner,
    Unusable,
}

impl Unvouched {
    fn kind(self) -> &'static str {
        match self {
            Unvouched::NoKey => "no-key",
            Unvouched::DeadOwner => "dead-owner",
            Unvouched::Unusable => "unusable",
        }
    }
}

/// The peer token and the process of the inbox at `path`, from the one key in `sessions` whose
/// process still runs with the start the key records (chunk-48dbct1s.js `FJd` with a live owner
/// required, as on Windows).
fn vouched(sessions: &Path, path: &str) -> Result<(String, u32), Unvouched> {
    let suffix = key_name(0, path)
        .and_then(|name| name.strip_prefix('0').map(str::to_owned))
        .ok_or(Unvouched::NoKey)?;
    let keys: Vec<(PathBuf, u32)> = fs::read_dir(sessions)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let pid = key_owner(&name, false).filter(|_| name.ends_with(&suffix))?;
            Some((entry.path(), pid))
        })
        .collect();
    if keys.is_empty() {
        return Err(Unvouched::NoKey);
    }
    let domain = pid_domain();
    let read = |file: &Path| {
        let record = super::read_record(file, KEY_LIMIT)?;
        if !super::local_record(&record, &domain) {
            return None;
        }
        let token = record["peerToken"]
            .as_str()
            .filter(|token| peer::is_token(token))?;
        let started = super::recorded_start(&record).ok()?;
        Some((token.to_owned(), started))
    };
    // Rank each key: 2 for a live owner whose start matches, 1 for one whose start is unknown,
    // 0 for an ended or replaced one.
    let mut best: Option<(u8, String, u32)> = None;
    for (file, pid) in keys {
        let Some((token, started)) = read(&file) else {
            continue;
        };
        let rank = match (process::gone(pid), started, process::started(pid)) {
            (true, _, _) => 0,
            (false, Some(recorded), Some(now)) if recorded == now => 2,
            (false, Some(_), Some(_)) => 0,
            (false, _, _) => 1,
        };
        if best.as_ref().is_none_or(|(kept, _, _)| rank > *kept) {
            best = Some((rank, token, pid));
        }
    }
    match best {
        None => Err(Unvouched::Unusable),
        Some((0, _, _)) => Err(Unvouched::DeadOwner),
        Some((_, token, pid)) => Ok((token, pid)),
    }
}

/// Sends `frame` to the inbox at `path`, authenticated with the key its Session published in
/// `sessions`, before `deadline` (chunk-cappy2yf.js `Ae`). An inbox no live key vouches for,
/// or one served by another process than the key's, is refused.
pub fn send(sessions: &Path, path: &str, frame: &Value) -> Result<(), Unsent> {
    send_before(
        sessions,
        path,
        frame,
        Instant::now() + SEND_WAIT,
        &OnceLock::new(),
    )
}

fn send_before(
    sessions: &Path,
    path: &str,
    frame: &Value,
    deadline: Instant,
    shutdown: &OnceLock<Instant>,
) -> Result<(), Unsent> {
    written(sessions, path, None, frame, deadline, shutdown).map(drop)
}

/// Gives the Session whose inbox is at `path` its person's reply, the sealed `frame`, and waits
/// for its word, whether it took it. One it did not take is its person's again.
pub fn give(sessions: &Path, path: &str, frame: &Value) -> Result<bool, Unsent> {
    let deadline = Instant::now() + SEND_WAIT;
    let mut connection = written(sessions, path, None, frame, deadline, &OnceLock::new())?;
    let answer = connection.receive(Instant::now() + TAKEN_WAIT + SEND_WAIT);
    let answer = answer.map_err(|error| match error.kind() {
        ErrorKind::TimedOut => Unsent::Busy(error.to_string()),
        // The Session ended first.
        _ => Unsent::Gone(error.to_string()),
    })?;
    Ok(serde_json::from_str::<Value>(&answer).is_ok_and(|answer| answer["taken"] == true))
}

/// Writes `frame` to the inbox at `path` as [`send`] does, on the connection it returns. With
/// `sender`, only when the inbox is that process's.
fn written(
    sessions: &Path,
    path: &str,
    sender: Option<u32>,
    frame: &Value,
    deadline: Instant,
    shutdown: &OnceLock<Instant>,
) -> Result<Connection, Unsent> {
    let waiting = || {
        let now = Instant::now();
        now < deadline && shutdown.get().is_none_or(|end| now < *end)
    };
    if !peer::local(path) {
        return Err(Unsent::Other(format!(
            "Refusing to connect: not a usable local IPC path (remote/UNC host, or a pipe name \
             with extra segments or a trailing dot/space): {path}"
        )));
    }
    let (token, owner) = vouched(sessions, path).map_err(|unvouched| {
        let why = format!(
            "No running session has registered an inbox at {path} (ENOINBOX: {}) — refusing to \
             send to an unvouched pipe",
            unvouched.kind()
        );
        match unvouched {
            Unvouched::NoKey | Unvouched::DeadOwner => Unsent::Gone(why),
            Unvouched::Unusable => Unsent::Busy(why),
        }
    })?;
    if sender.is_some_and(|sender| sender != owner) {
        return Err(Unsent::Other(
            "Refusing to send: the inbox is not the sender's".into(),
        ));
    }
    let text = format!("{}{frame}\n", peer::auth_line(&token));
    if text.len() > peer::LONGEST {
        return Err(Unsent::Other(
            "cross-session message exceeds the line cap".into(),
        ));
    }
    let unsent = |error: io::Error| match error.kind() {
        ErrorKind::NotFound => Unsent::Gone(error.to_string()),
        ErrorKind::TimedOut => Unsent::Busy(error.to_string()),
        _ if error.raw_os_error() == Some(pipe::ERROR_PIPE_BUSY) => Unsent::Busy(error.to_string()),
        _ => Unsent::Other(error.to_string()),
    };
    let mut connection = Connection::connect_while(path, waiting).map_err(unsent)?;
    if connection.server().ok() != Some(owner) {
        return Err(Unsent::Other(
            "Refusing to send: connected endpoint is not the expected process".into(),
        ));
    }
    connection
        .write_while(text.as_bytes(), waiting)
        .map_err(unsent)?;
    Ok(connection)
}

/// Sends the notice `owed` from the inbox of `shared` before `deadline`.
fn deliver(shared: &Shared, owed: &Owed, deadline: Instant) -> Result<(), Unsent> {
    let mut frame = owed.frame(&shared.path, &history::new_session_id());
    if let Some(class) = shared.state().mode {
        frame["from_mode"] = class.word().into();
    }
    send_before(
        &shared.sessions,
        &owed.reply,
        &frame,
        deadline,
        &shared.shutdown,
    )
}

/// Sends `receipt` from the inbox of `shared` before `deadline`, to the process that sent the
/// message and to no other (chunk-nve6b5rm.js `jna`). Nothing tells of one that does not arrive.
fn acknowledge(shared: &Shared, receipt: &Receipt, deadline: Instant) -> Result<(), Unsent> {
    let frame = receipt.frame(&shared.path, &history::new_session_id());
    let origin = &receipt.origin;
    written(
        &shared.sessions,
        &origin.reply,
        Some(origin.pid),
        &frame,
        deadline,
        &shared.shutdown,
    )
    .map(drop)
}

/// Hands each connection to a thread of its own until the inbox stops.
fn accept(mut listener: Listener, shared: &Arc<Shared>) {
    let mut readers: Vec<JoinHandle<()>> = Vec::new();
    // A sender writes and closes at once (chunk-cappy2yf.js `Ae`): its lines are read also
    // when it is gone before its connection is reached.
    while let Ok(connection) = listener.accept_written() {
        if shared.shutdown.get().is_some() {
            break;
        }
        readers.retain(|reader| !reader.is_finished());
        if readers.len() >= CONNECTIONS {
            continue;
        }
        let shared = Arc::clone(shared);
        if let Ok(reader) = thread::Builder::new().spawn(move || serve(connection, &shared)) {
            readers.push(reader);
        }
    }
    drop(listener);
    for reader in readers {
        let _ = reader.join();
    }
}

/// The lines of one connection, read as they come.
struct Lines {
    file: fs::File,
    buffer: Vec<u8>,
    ended: bool,
}

impl Lines {
    /// The next line, by `deadline`; `None` once the connection ended, the
    /// line grew too long or the inbox stopped. A last line without its line feed counts.
    fn next(&mut self, deadline: Instant, shutdown: &OnceLock<Instant>) -> Option<String> {
        let mut chunk = [0; 4096];
        let mut scanned = 0;
        while shutdown.get().is_none() && Instant::now() < deadline {
            if let Some(offset) = self.buffer[scanned..]
                .iter()
                .position(|&byte| byte == b'\n')
            {
                let end = scanned + offset;
                if end > peer::LONGEST {
                    return None;
                }
                let line: Vec<u8> = self.buffer.drain(..=end).collect();
                return Some(String::from_utf8_lossy(&line[..end]).into_owned());
            }
            if self.buffer.len() > peer::LONGEST {
                return None;
            }
            if self.ended {
                return (!self.buffer.is_empty()).then(|| {
                    String::from_utf8_lossy(&std::mem::take(&mut self.buffer)).into_owned()
                });
            }
            scanned = self.buffer.len();
            let until = deadline.min(Instant::now() + Duration::from_millis(100));
            match pipe::read_before(&mut self.file, &mut chunk, until) {
                Ok(read) => self.buffer.extend_from_slice(&chunk[..read]),
                Err(error) if error.kind() == ErrorKind::TimedOut => continue,
                Err(_) => self.ended = true,
            }
        }
        None
    }
}

/// One connection: its first line must authenticate it with one of the Session's tokens
/// (chunk-nve6b5rm.js `Pe`, the platform requiring it on Windows); its later lines are frames.
fn serve(connection: Connection, shared: &Shared) {
    let pid = connection.client_id().ok();
    let mut lines = Lines {
        file: connection.into_file(),
        buffer: Vec::new(),
        ended: false,
    };
    // Keep the first-line deadline as an absolute bound on this connection as well.
    let deadline = Instant::now() + Duration::from_millis(peer::FIRST_LINE_MS);
    let Some(line) = lines.next(deadline, &shared.shutdown) else {
        return;
    };
    let identity = serde_json::from_str::<Value>(&line)
        .ok()
        .filter(peer::is_auth)
        .and_then(|frame| {
            let token = frame["token"].as_str()?;
            peer::identify(token, &shared.peer, &shared.child)
        });
    let Some(identity) = identity else {
        return;
    };
    for _ in 0..LINES_PER_CONNECTION {
        let Some(line) = lines.next(deadline, &shared.shutdown) else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        // A line that is no JSON is passed over; a request line of another protocol ends the
        // connection (chunk-nve6b5rm.js `Pe`).
        let Ok(frame) = serde_json::from_str::<Value>(&line) else {
            if line.trim_end().ends_with(" HTTP/1.1") || line.trim_end().ends_with(" HTTP/1.0") {
                return;
            }
            continue;
        };
        if let Some((text, seal)) = peer::reply(&frame) {
            let taken = shared.sealed(text, seal) && offer(shared, text);
            let _ = writeln!(lines.file, "{}", json!({"taken": taken}));
        } else if !peer::is_auth(&frame) {
            handle(shared, &frame, identity, pid);
        }
    }
}

/// Offers the Session its person's reply `text` until it takes it; whether it did. One it does
/// not take in time is withdrawn, so that none is both given back and done.
fn offer(shared: &Shared, text: &str) -> bool {
    let deadline = Instant::now() + TAKEN_WAIT;
    let mut state = shared.state();
    if shared.shutdown.get().is_some() || state.replies.len() >= peer::QUEUED {
        return false;
    }
    state.replied += 1;
    let number = state.replied;
    state.replies.push_back((number, text.to_owned()));
    state.wake();
    while let Some(at) = state.replies.iter().position(|(own, _)| *own == number) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || shared.shutdown.get().is_some() {
            state.replies.remove(at);
            return false;
        }
        state = (shared.changed.wait_timeout(state, left))
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
    true
}

/// Admits the frame `frame` of a connection of the process `pid` that proved `identity`
/// (chunk-nve6b5rm.js `se`).
fn handle(shared: &Shared, frame: &Value, identity: Identity, pid: Option<u32>) {
    let now = process::now_ms();
    let mut state = shared.state();
    if shared.shutdown.get().is_some() {
        return;
    }
    let session = state.session.clone();
    match (frame["type"].as_str(), frame["action"].as_str()) {
        (Some("user"), _) => {
            if let Ok(delivery) = peer::delivery(frame, &session, identity, pid, now) {
                if state.deliveries.len() < peer::QUEUED {
                    state.deliveries.push_back(delivery);
                    state.wake();
                } else {
                    state.dropped(&shared.path, &delivery, DropReason::QueueFull);
                }
            }
        }
        (Some("control"), Some(receipt::ACTION)) => {
            if let Ok(answer) = receipt::read(frame, &session) {
                state.sent.admit(&answer, now);
            }
        }
        (Some("control"), Some("notify_when_idle")) if !state.refusing() => {
            if let Ok(request) = peer::idle_request(frame, &session, &shared.path) {
                if state.watch.subscribe(&request, now) == Subscribed::Full
                    && state.owed.len() < peer::TABLE
                {
                    state.owed.push(Watch::unavailable(&request));
                }
            }
        }
        (Some("control"), Some("peer_idle_notice")) => {
            if let Ok(reply) = peer::idle_reply(frame, &session) {
                if let Some(notice) = state.outstanding.admit(&reply, now) {
                    state.notices.push(notice);
                    state.wake();
                }
            }
        }
        _ => {}
    }
    drop(state);
    shared.changed.notify_all();
}

/// Sends the notices and receipts this Session owes as they fall due, expires its own requests
/// and passes on what its recipients told, until the inbox stops.
fn notify(shared: &Shared) {
    loop {
        let (owed, receipts, exiting) = {
            let mut state = shared.state();
            loop {
                let now = process::now_ms();
                if shared.shutdown.get().is_some() {
                    // A Session still holding a message was not idle for its subscribers.
                    if state.holding() {
                        state.watch.update(true, now);
                    }
                    let mut owed = state.watch.exit(now);
                    owed.append(&mut state.owed);
                    if state.refusing() {
                        owed.clear();
                    }
                    let mut receipts = std::mem::take(&mut state.receipts);
                    receipts.extend(state.drops.flush(now));
                    break (owed, receipts, true);
                }
                let mut owed = std::mem::take(&mut state.owed);
                let holding = state.holding();
                if !holding {
                    owed.extend(state.watch.fire(now));
                }
                let expired = state.outstanding.expired(now);
                if !expired.is_empty() {
                    state.notices.extend(expired);
                    state.wake();
                }
                let told = state.sent.take(now);
                if !told.is_empty() {
                    state.told.extend(told);
                    state.wake();
                }
                // A Session that takes no inbound traffic by now tells nobody that it is idle.
                if !owed.is_empty() && state.refusing() {
                    owed.clear();
                }
                let mut receipts = std::mem::take(&mut state.receipts);
                receipts.extend(state.drops.take(now));
                if !(owed.is_empty() && receipts.is_empty()) {
                    break (owed, receipts, false);
                }
                // A due notice waits while messages do; settling them wakes this thread.
                let due = state.watch.due().filter(|_| !holding);
                let next = [
                    due,
                    state.outstanding.due(),
                    state.sent.due(),
                    state.drops.due(),
                ];
                let next = next.into_iter().flatten().min();
                let wait = next.map_or(Duration::from_secs(3600), |due| {
                    Duration::from_millis(due.saturating_sub(now).max(1))
                });
                state = (shared.changed.wait_timeout(state, wait))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        };
        let over = || (shared.shutdown.get()).is_some_and(|end| Instant::now() >= *end);
        for owed in &owed {
            if over() {
                return;
            }
            let _ = deliver(shared, owed, Instant::now() + SEND_WAIT);
        }
        for receipt in &receipts {
            if over() {
                return;
            }
            let _ = acknowledge(shared, receipt, Instant::now() + SEND_WAIT);
        }
        if exiting {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    const ID: &str = "0b7e1c6a-3f2d-4e8a-9c1b-2d3e4f5a6b7c";

    fn wait_until<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(found) = check() {
                return found;
            }
            assert!(Instant::now() < deadline, "no {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn token_of(sessions: &Path, inbox: &Inbox) -> String {
        let name = key_name(std::process::id(), inbox.path()).unwrap();
        let record = super::super::read_record(&sessions.join(name), KEY_LIMIT).unwrap();
        record["peerToken"].as_str().unwrap().to_owned()
    }

    fn write_line(path: &str, text: &str) {
        let connection = Connection::connect(path, Instant::now() + SEND_WAIT).unwrap();
        let mut file = connection.into_file();
        file.write_all(text.as_bytes()).unwrap();
    }

    fn reader_closed(file: &mut fs::File, limit: Duration) {
        let result = pipe::read_before(file, &mut [0], Instant::now() + limit);
        assert_eq!(result.unwrap_err().kind(), ErrorKind::UnexpectedEof);
    }

    #[test]
    fn a_full_inbox_refuses_an_extra_reader_without_blocking_a_turn() {
        let scratch = Scratch::new("inbox-full");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let open = || {
            Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
                .unwrap()
                .into_file()
        };
        let mut clients = Vec::new();
        for _ in 0..64 {
            let mut file = open();
            file.write_all(peer::auth_line(inbox.child_token()).as_bytes())
                .unwrap();
            file.sync_all().unwrap();
            clients.push(file);
        }
        let mut extra = open();
        inbox.update(true, "turn");
        inbox.update(false, "turn");
        reader_closed(&mut extra, SEND_WAIT);
        drop(inbox);
        for client in &mut clients {
            reader_closed(client, SEND_WAIT);
        }
    }

    #[test]
    fn an_inbox_line_is_bounded_even_when_the_last_chunk_contains_its_newline() {
        let scratch = Scratch::new("inbox-length");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let auth = peer::auth_line(inbox.child_token());
        let prefix = r#"{"type":"user","message":{"content":"x"}}"#;
        for extra in [0, 1] {
            let mut client = Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
                .unwrap()
                .into_file();
            let size = peer::LONGEST + extra;
            let line = format!("{auth}{prefix}{}\n", " ".repeat(size - prefix.len()));
            client.write_all(line.as_bytes()).unwrap();
            if extra == 0 {
                assert_eq!(
                    wait_until("exact limit", || inbox.take_deliveries().pop()).content,
                    "x"
                );
            } else {
                reader_closed(&mut client, SEND_WAIT);
                assert!(inbox.take_deliveries().is_empty());
            }
        }
    }

    #[test]
    fn malformed_frames_do_not_deliver_or_prevent_the_next_complete_message() {
        let scratch = Scratch::new("inbox-frames");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let auth = peer::auth_line(inbox.child_token());
        let good = json!({"type":"user","message":{"content":"kept"}});
        let bad = [
            json!(null),
            json!(7),
            json!([]),
            json!({}),
            json!({"type": false}),
            json!({"type":"user"}),
            json!({"type":"user","message":"no"}),
            json!({"type":"user","message":{"content":123}}),
            json!({"type":"control","action":"notify_when_idle","from":null}),
            json!({"type":"control","action":"peer_idle_notice","orig_msg_id":ID,"state":1}),
        ];
        for frame in &bad {
            let mut client = Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
                .unwrap()
                .into_file();
            // In one write: the inbox may close the connection after the first line.
            let lines = format!("{frame}\n{auth}{good}\n");
            client.write_all(lines.as_bytes()).unwrap();
            reader_closed(&mut client, SEND_WAIT);
            assert!(inbox.take_deliveries().is_empty());
        }
        let mut text = auth.clone();
        for frame in bad {
            text.push_str(&format!("{frame}\n"));
        }
        write_line(
            inbox.path(),
            &format!("{auth}{{\"type\":\"user\",\"message\":"),
        );
        write_line(inbox.path(), &format!("{text}{{\n{good}"));
        let received = wait_until("the last complete line", || {
            let deliveries = inbox.take_deliveries();
            (!deliveries.is_empty()).then_some(deliveries)
        });
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].content, "kept");
        assert_eq!(received[0].identity, Identity::Child);
    }

    #[test]
    fn a_connection_has_a_line_budget_and_keeps_the_first_fifty_deliveries() {
        let scratch = Scratch::new("inbox-count");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let mut client = Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
            .unwrap()
            .into_file();
        let mut text = peer::auth_line(inbox.child_token());
        for i in 0..51 {
            let frame = json!({"type":"user","message":{"content":i.to_string()}});
            text.push_str(&format!("{frame}\n"));
        }
        text.push_str(&"\n".repeat(13));
        client.write_all(text.as_bytes()).unwrap();
        reader_closed(&mut client, SEND_WAIT);
        let received = inbox.take_deliveries();
        assert_eq!(received.len(), 50);
        for (i, message) in received.iter().enumerate() {
            assert_eq!(message.content, i.to_string());
        }
        assert!(inbox.take_deliveries().is_empty());
    }

    #[test]
    fn silent_and_authenticated_partial_writers_both_time_out() {
        let scratch = Scratch::new("inbox-silent");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let open = || {
            Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
                .unwrap()
                .into_file()
        };
        let mut silent = open();
        let mut partial = open();
        write!(partial, "{}{{", peer::auth_line(inbox.child_token())).unwrap();
        reader_closed(
            &mut silent,
            Duration::from_millis(peer::FIRST_LINE_MS) + SEND_WAIT,
        );
        reader_closed(&mut partial, SEND_WAIT);
        assert!(inbox.take_deliveries().is_empty());
    }

    #[test]
    fn shutdown_joins_every_reader_even_with_an_open_writer() {
        let scratch = Scratch::new("inbox-readers");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let shared = Arc::downgrade(&inbox.handle.0);
        let mut client = Connection::connect(inbox.path(), Instant::now() + SEND_WAIT)
            .unwrap()
            .into_file();
        let frame = json!({"type":"user","message":{"content":"ready"}});
        writeln!(client, "{}{frame}", peer::auth_line(inbox.child_token())).unwrap();
        wait_until("a live reader", || inbox.take_deliveries().pop());
        drop(inbox);
        assert!(shared.upgrade().is_none(), "reader still owns the inbox");
        reader_closed(&mut client, SEND_WAIT);
    }

    #[test]
    fn a_peer_that_does_not_read_cannot_block_a_send_past_its_deadline() {
        use std::sync::mpsc;
        let scratch = Scratch::new("inbox-slow");
        let path = peer::default_path(&random_hex(16).unwrap());
        let listener = Listener::bind(&path).unwrap();
        publish(&scratch.0, &path, &random_hex(16).unwrap()).unwrap();
        let (tx, rx) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                let frame = json!({"type":"user","message":{"content":"x".repeat(128*1024)}});
                let result = send_before(
                    &scratch.0,
                    &path,
                    &frame,
                    Instant::now() + Duration::from_secs(1),
                    &OnceLock::new(),
                );
                let _ = tx.send(result);
            });
            let result = rx.recv_timeout(SEND_WAIT);
            drop(listener);
            assert_eq!(
                result.expect("send never timed out"),
                Err(Unsent::Busy(
                    io::Error::from(ErrorKind::TimedOut).to_string()
                ))
            );
        });
    }

    #[test]
    fn a_message_larger_than_the_pipe_buffer_arrives_whole() {
        let scratch = Scratch::new("inbox-large");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let text = "a".repeat(128 * 1024);
        let frame = json!({"type":"user","message":{"content": text}});
        send(&scratch.0, inbox.path(), &frame).unwrap();
        let delivery = wait_until("the full message", || inbox.take_deliveries().pop());
        assert!(delivery.content == text);
    }

    #[test]
    fn pending_notices_reserve_space_before_accepting_another_request() {
        let scratch = Scratch::new("inbox-notices");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let target = peer::default_path(&random_hex(16).unwrap());
        let notice =
            json!({"type":"control","action":"peer_idle_notice","orig_msg_id":ID,"state":"idle"});
        for i in 0..peer::QUEUED {
            inbox.expect_idle(ID, &i.to_string(), &target).unwrap();
            handle(&inbox.handle.0, &notice, Identity::Peer, None);
        }
        assert_eq!(inbox.expect_idle(ID, "extra", &target), Err("cap"));
        let notices = inbox.take_notices();
        assert_eq!(notices.len(), peer::QUEUED);
        assert_eq!(notices[0].label, "0");
        assert_eq!(inbox.expect_idle(ID, "next", &target), Ok(()));
    }

    #[test]
    fn a_busy_reply_pipe_cannot_accumulate_unbounded_refusals_or_hold_shutdown() {
        let scratch = Scratch::new("inbox-owed");
        let target = peer::default_path(&random_hex(16).unwrap());
        let _listener = Listener::bind(&target).unwrap();
        let _busy = Connection::connect(&target, Instant::now() + SEND_WAIT).unwrap();
        publish(&scratch.0, &target, &random_hex(16).unwrap()).unwrap();
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        inbox.update(true, "busy");
        let request = json!({"type":"control","action":"notify_when_idle","from":peer::address(&target),"msg_id":ID});
        for _ in 0..5 {
            handle(&inbox.handle.0, &request, Identity::Peer, None);
        }
        wait_until("the notifier to take a refusal", || {
            inbox.handle.0.state().owed.is_empty().then_some(())
        });
        for _ in 0..peer::TABLE + 1 {
            handle(&inbox.handle.0, &request, Identity::Peer, None);
        }
        let count = inbox.handle.0.state().owed.len();
        let start = Instant::now();
        drop(inbox);
        assert!(
            start.elapsed() < EXIT_WAIT + Duration::from_secs(1) && count <= peer::TABLE,
            "queued {count} refusals, shutdown took {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn a_key_with_a_malformed_or_recycled_process_start_is_unusable() {
        let scratch = Scratch::new("inbox-stale");
        let target = peer::default_path(&random_hex(16).unwrap());
        let path = publish(&scratch.0, &target, &random_hex(16).unwrap()).unwrap();
        let mut record = super::super::read_record(&path, KEY_LIMIT).unwrap();
        for (key, value) in [
            ("procStartFt", json!("1")),
            ("procStart", json!("oops")),
            ("procStart", json!([])),
        ] {
            let mut other = record.clone();
            other[key] = value;
            fs::write(&path, other.to_string()).unwrap();
            assert!(
                vouched(&scratch.0, &target).is_err(),
                "invalid {key} counted as live"
            );
        }
        record["pidDomain"] = json!("win32:another-host");
        fs::write(&path, record.to_string()).unwrap();
        assert!(vouched(&scratch.0, &target).is_err());
    }

    /// AC4 at the inbox's seam: two inboxes of one profile, each vouched for by its key, route
    /// a message with its sender's address and identity, and the receiver's one idle notice
    /// for the requester's own request, which is admitted once.
    #[test]
    fn a_message_and_its_one_idle_reply_pass_between_two_inboxes() {
        let scratch = Scratch::new("inbox-routing");
        let sessions = scratch.0.join("sessions");
        let asker = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        let asked = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        asker.update(false, "asker");
        asked.update(true, "asked");
        let message = json!({"type": "user", "message": {"role": "user", "content": "hello"},
            "from": peer::address(asker.path()), "msg_id": ID});
        send(&sessions, asked.path(), &message).unwrap();
        let delivered = wait_until("the delivery", || asked.take_deliveries().pop());
        assert_eq!(delivered.content, "hello");
        assert_eq!(delivered.from, peer::address(asker.path()));
        assert_eq!(delivered.identity, Identity::Peer);
        let request = json!({"type": "control", "action": "notify_when_idle",
            "from": peer::address(asker.path()), "msg_id": ID});
        asker.expect_idle(ID, "worker", asked.path()).unwrap();
        send(&sessions, asked.path(), &request).unwrap();
        wait_until("the subscription", || {
            asked.handle.0.state().watch.has_subscribers().then_some(())
        });
        assert_eq!(asked.handle.0.state().watch.due(), None);
        assert!(asker.take_notices().is_empty(), "told while busy");
        asked.update(false, "asked");
        let notice = wait_until("the idle notice", || asker.take_notices().pop());
        assert_eq!((notice.kind, notice.label.as_str()), ("idle", "worker"));
        assert!(notice.finished_at.is_some());
        asked.update(true, "asked");
        asked.update(false, "asked");
        assert!(!asked.handle.0.state().watch.has_subscribers());
        assert_eq!(asked.handle.0.state().watch.due(), None);
        assert!(asker.take_notices().is_empty(), "told twice");
    }

    /// Two inboxes of one profile, the sender's and the recipient's.
    fn pair(scratch: &Scratch) -> (Inbox, Inbox) {
        let bind = || Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        (bind(), bind())
    }

    fn message_id(n: usize) -> String {
        format!("0b7e1c6a-3f2d-4e8a-9c1b-{n:012x}")
    }

    /// Sends message `n` from the inbox `from` to the inbox `to`, which waits for its receipts.
    fn message(scratch: &Scratch, from: &Inbox, to: &Inbox, n: usize) {
        let id = message_id(n);
        assert!(from.expect_receipt(&id, "worker", to.path()));
        let frame = json!({"type": "user", "message": {"content": format!("m{n}")},
            "from": peer::address(from.path()), "msg_id": id});
        send(&scratch.0, to.path(), &frame).unwrap();
    }

    fn delivered(to: &Inbox) -> Delivery {
        wait_until("the message", || to.take_deliveries().pop())
    }

    /// The next receipts of `inbox`, each as its status and the message's id.
    fn receipts(inbox: &Inbox) -> Vec<(Status, String)> {
        let told = wait_until("a receipt", || {
            let told = inbox.take_receipts();
            (!told.is_empty()).then_some(told)
        });
        (told.into_iter())
            .map(|told| (told.status, told.message.msg_id))
            .collect()
    }

    /// chunk-nve6b5rm.js `jna`: what becomes of a message is told to the inbox it came from, with
    /// a held one's end after its hold.
    #[test]
    fn what_becomes_of_a_message_is_told_to_the_inbox_it_came_from() {
        let scratch = Scratch::new("inbox-receipts");
        let (sender, recipient) = pair(&scratch);
        message(&scratch, &sender, &recipient, 1);
        let held = delivered(&recipient);
        assert_eq!(held.pid, Some(std::process::id()));
        assert!(process::now_ms().saturating_sub(held.at) < 60_000);
        recipient.tell(&held, Status::Held);
        assert_eq!(receipts(&sender), [(Status::Held, message_id(1))]);
        recipient.tell(&held, Status::Denied);
        assert_eq!(receipts(&sender), [(Status::Denied, message_id(1))]);
    }

    /// A receipt goes to the process that sent the message and to no other, though the address
    /// names a live inbox of this user, and a receipt that comes in is answered by none.
    #[test]
    fn a_receipt_goes_to_no_other_process_and_causes_none() {
        let scratch = Scratch::new("inbox-receipt-owner");
        let (sender, recipient) = pair(&scratch);
        message(&scratch, &sender, &recipient, 1);
        let another = Delivery {
            pid: Some(std::process::id() + 1),
            ..delivered(&recipient)
        };
        recipient.tell(&another, Status::Refused);
        // The sender holds this message's id too, so a receipt back would be told.
        assert!(sender.expect_receipt(&message_id(2), "worker", recipient.path()));
        let receipt = json!({"type": "control", "action": "peer_message_status",
            "status": "refused", "orig_msg_id": message_id(9), "msg_id": message_id(2),
            "from": peer::address(sender.path())});
        send(&scratch.0, recipient.path(), &receipt).unwrap();
        message(&scratch, &sender, &recipient, 3);
        let known = delivered(&recipient);
        assert_eq!(known.content, "m3");
        recipient.tell(&known, Status::Refused);
        assert_eq!(receipts(&sender), [(Status::Refused, message_id(3))]);
        assert!(recipient.handle.0.state().receipts.is_empty());
    }

    /// A message that finds the inbox full is dropped, and its sender told, before the Session
    /// looks at it.
    #[test]
    fn a_full_inbox_tells_the_sender_of_what_it_drops() {
        let scratch = Scratch::new("inbox-receipt-full");
        let (sender, recipient) = pair(&scratch);
        for n in 0..=peer::QUEUED {
            message(&scratch, &sender, &recipient, n);
        }
        let full = Status::Dropped(Some(DropReason::QueueFull));
        let told = receipts(&sender);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].0, full);
        let kept = recipient.take_deliveries();
        assert_eq!(kept.len(), peer::QUEUED);
        assert!(!kept
            .iter()
            .any(|kept| kept.msg_id.as_ref() == Some(&told[0].1)));
    }

    /// A Session that ends still tells what it owes, also when it takes no messages by then.
    #[test]
    fn a_session_that_exits_still_owes_its_receipts() {
        let scratch = Scratch::new("inbox-receipt-exit");
        let (sender, recipient) = pair(&scratch);
        message(&scratch, &sender, &recipient, 1);
        let held = delivered(&recipient);
        recipient.follow_setting(|| Setting::read(&[Some(json!("refuse"))], &[]));
        recipient.tell(&held, Status::Expired);
        drop(recipient);
        assert_eq!(receipts(&sender), [(Status::Expired, message_id(1))]);
    }

    /// What became of a message is told also once another conversation follows: the reference
    /// ties an idle notice to its conversation and a sent message to none (chunk-cappy2yf.js
    /// `Ze` and `qja`, chunk-5xd2qzrg.js `d2i`).
    #[test]
    fn a_receipt_outlives_the_conversation_that_sent_the_message() {
        let scratch = Scratch::new("inbox-receipt-clear");
        let (sender, recipient) = pair(&scratch);
        sender.update(false, "first");
        message(&scratch, &sender, &recipient, 1);
        let earlier = delivered(&recipient);
        sender.update(false, "second");
        recipient.tell(&earlier, Status::Refused);
        assert_eq!(receipts(&sender), [(Status::Refused, message_id(1))]);
    }

    /// Only a default inbox is answered, so a Session at a pipe of another name is promised
    /// nothing.
    #[test]
    fn a_session_at_an_explicit_pipe_waits_for_no_receipt() {
        let scratch = Scratch::new("inbox-receipt-explicit");
        let path = format!(r"\\.\pipe\ryuzi-receipt-{}", random_hex(8).unwrap());
        let inbox = Inbox::bind_in(&scratch.0, Some(&path)).unwrap().unwrap();
        assert!(!inbox.expect_receipt(ID, "worker", r"\\.\pipe\x"));
    }

    /// What the person of a Session replies from the agent view reaches it as their own words, and
    /// no peer's: a frame without the profile's seal for that text and that inbox is dropped.
    #[test]
    fn only_a_sealed_frame_is_its_persons_reply() {
        let scratch = Scratch::new("inbox-reply");
        let profile = Profile::at(&scratch.0);
        let sessions = scratch.0.join("sessions");
        let bind = || Inbox::bind_in(&sessions, None).unwrap().unwrap();
        let (inbox, other) = (bind(), bind());
        let keys = Keys::load(&profile).unwrap();
        let arrived = Arc::new(Mutex::new(0));
        let count = Arc::clone(&arrived);
        inbox.on_arrival(move || *count.lock().unwrap() += 1);
        for seal in [
            String::new(),
            keys.seal(inbox.path(), "Another text."),
            keys.seal(other.path(), "Go on."),
        ] {
            let frame = peer::reply_frame("Go on.", &seal);
            assert_eq!(give(&sessions, inbox.path(), &frame), Ok(false));
        }
        assert_eq!(*arrived.lock().unwrap(), 0);
        let frame = peer::reply_frame("Go on.", &keys.seal(inbox.path(), "Go on."));
        thread::scope(|scope| {
            let given = scope.spawn(|| give(&sessions, inbox.path(), &frame));
            let reply = wait_until("the reply", || inbox.take_reply());
            assert_eq!(reply, "Go on.");
            assert_eq!(given.join().unwrap(), Ok(true));
        });
        assert_eq!(*arrived.lock().unwrap(), 1);
        assert!(inbox.take_reply().is_none() && inbox.take_deliveries().is_empty());
    }

    /// A reply is its Session's once the Session took it, and never before: one that nothing
    /// takes in time, that finds the inbox full or that waits as the Session ends is its
    /// person's again, who is told so.
    #[test]
    fn a_reply_that_is_not_taken_is_given_back() {
        let scratch = Scratch::new("inbox-untaken");
        let sessions = scratch.0.join("sessions");
        let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        let keys = Keys::load(&Profile::at(&scratch.0)).unwrap();
        let path = inbox.path().to_owned();
        let give = |text: &str| {
            give(
                &sessions,
                &path,
                &peer::reply_frame(text, &keys.seal(&path, text)),
            )
        };
        assert_eq!(give("Too early."), Ok(false));
        assert_eq!(inbox.take_reply(), None, "given back and kept");

        thread::scope(|scope| {
            let waiting = scope.spawn(|| give("Waiting."));
            let arrived = || (!inbox.handle.0.state().replies.is_empty()).then_some(());
            wait_until("the reply", arrived);
            let more = (0..peer::QUEUED as u64).map(|number| (100 + number, String::new()));
            inbox.handle.0.state().replies.extend(more);
            assert_eq!(give("One too many."), Ok(false));
            let ends = Instant::now();
            drop(inbox);
            assert!(matches!(
                waiting.join().unwrap(),
                Ok(false) | Err(Unsent::Gone(_))
            ));
            assert!(
                ends.elapsed() < TAKEN_WAIT / 2,
                "the end waited for the reply"
            );
        });
    }

    /// Writers that close their side as soon as they have written, as the reference's sender
    /// does (chunk-cappy2yf.js `Ae`), many at once: none of their messages is lost, also when a
    /// writer is gone before the inbox reaches its connection.
    #[test]
    fn writers_that_close_at_once_lose_no_message() {
        let scratch = Scratch::new("inbox-burst");
        let sessions = scratch.0.join("sessions");
        let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        inbox.update(false, "s");
        let message = json!({"type": "user", "message": {"content": "x"}});
        let line = format!("{}{message}\n", peer::auth_line(inbox.child_token()));
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| (0..6).for_each(|_| write_line(inbox.path(), &line)));
            }
        });
        let mut delivered = 0;
        let deadline = Instant::now() + Duration::from_secs(10);
        while delivered < 48 && Instant::now() < deadline {
            delivered += inbox.take_deliveries().len();
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(delivered, 48);
    }

    /// AC3: the child's token proves the child, the peer's the peer; only the peer's is
    /// published, and the key file is the user's alone.
    #[test]
    fn the_child_token_is_kept_and_the_key_is_private() {
        let scratch = Scratch::new("inbox-child");
        let sessions = scratch.0.join("sessions");
        let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        inbox.update(false, "s");
        let name = key_name(std::process::id(), inbox.path()).unwrap();
        let key = fs::File::open(sessions.join(&name)).unwrap();
        super::super::private::check_private(&key);
        drop(key);
        let text = fs::read_to_string(sessions.join(&name)).unwrap();
        assert!(!text.contains(inbox.child_token()));
        assert!(text.contains(&token_of(&sessions, &inbox)));
        let message = json!({"type": "user", "message": {"content": "from a child"}});
        write_line(
            inbox.path(),
            &format!("{}{message}\n", peer::auth_line(inbox.child_token())),
        );
        let delivered = wait_until("the child's message", || inbox.take_deliveries().pop());
        assert_eq!(delivered.identity, Identity::Child);
        assert_eq!(delivered.from, "unknown");
        drop(inbox);
        assert!(!sessions.join(&name).exists(), "the key is left");
    }

    /// AC3: no message goes to an inbox without a key in this profile, nor to one whose key
    /// names an ended process or the same id started at another time.
    #[test]
    fn only_a_live_key_vouches_for_an_inbox() {
        let scratch = Scratch::new("inbox-vouch");
        let sessions = scratch.0.join("sessions");
        let other = scratch.0.join("other");
        let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        let frame = json!({"type": "user", "message": {"content": "x"}});
        let refused = send(&other, inbox.path(), &frame).unwrap_err();
        assert!(matches!(refused, Unsent::Gone(_)), "{refused:?}");
        let refused = refused.why();
        assert_eq!(
            refused,
            format!(
                "No running session has registered an inbox at {} (ENOINBOX: no-key) — refusing to send to an unvouched pipe",
                inbox.path()
            )
        );
        let name = key_name(std::process::id(), inbox.path()).unwrap();
        let token = token_of(&sessions, &inbox);
        let mut ended = std::process::Command::new(r"C:\Windows\System32\cmd.exe")
            .args(["/d", "/c", "exit"])
            .spawn()
            .unwrap();
        let gone = ended.id();
        ended.wait().unwrap();
        fs::create_dir_all(&other).unwrap();
        let stale =
            other.join(name.replacen(&std::process::id().to_string(), &gone.to_string(), 1));
        fs::write(&stale, json!({"peerToken": token}).to_string()).unwrap();
        assert!(send(&other, inbox.path(), &frame)
            .unwrap_err()
            .why()
            .contains("(ENOINBOX: dead-owner)"));
        fs::remove_file(&stale).unwrap();
        let replaced = other.join(&name);
        fs::write(
            &replaced,
            json!({"peerToken": token, "procStart": "1"}).to_string(),
        )
        .unwrap();
        assert!(send(&other, inbox.path(), &frame)
            .unwrap_err()
            .why()
            .contains("(ENOINBOX: dead-owner)"));
        fs::write(&replaced, json!({"peerToken": "x"}).to_string()).unwrap();
        let refused = send(&other, inbox.path(), &frame).unwrap_err();
        assert!(matches!(refused, Unsent::Busy(_)), "{refused:?}");
        assert!(refused.why().contains("(ENOINBOX: unusable)"));
        assert!(inbox.take_deliveries().is_empty());
        assert!(send(&sessions, r"\\server\pipe\x", &frame)
            .unwrap_err()
            .why()
            .starts_with("Refusing to connect"));
    }

    /// chunk-48dbct1s.js `rB`: publishing removes the keys and staged keys of ended processes of
    /// this machine, and keeps those of running processes and of another machine.
    #[test]
    fn publishing_removes_only_ended_processes_keys() {
        let scratch = Scratch::new("inbox-reap");
        let sessions = scratch.0.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        let mut ended = std::process::Command::new(r"C:\Windows\System32\cmd.exe")
            .args(["/d", "/c", "exit"])
            .spawn()
            .unwrap();
        let gone = ended.id();
        ended.wait().unwrap();
        let hash = "a".repeat(64);
        let domain = pid_domain();
        let files = [
            (
                format!("{gone}.{hash}.key"),
                json!({"pidDomain": domain}),
                false,
            ),
            (format!("{gone}.{hash}.key.tmp.ab12"), json!({}), false),
            (
                format!("{gone}.{}.key", "b".repeat(64)),
                json!({"pidDomain": "linux:x"}),
                true,
            ),
            (
                format!("{}.{hash}.key", std::process::id()),
                json!({}),
                true,
            ),
            (format!("{gone}.json"), json!({}), true),
        ];
        for (name, record, _) in &files {
            fs::write(sessions.join(name), record.to_string()).unwrap();
        }
        let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
        for (name, _, kept) in &files {
            assert_eq!(sessions.join(name).exists(), *kept, "{name}");
        }
        drop(inbox);
    }

    /// chunk-nve6b5rm.js `Ie`: an explicit pipe another process serves is refused and kept; a
    /// key that cannot be published closes an explicit pipe with the reference's words.
    #[test]
    fn a_served_explicit_pipe_is_refused_and_kept() {
        let scratch = Scratch::new("inbox-explicit");
        let sessions = scratch.0.join("sessions");
        let name = format!(r"\\.\pipe\ryuzi-test-{}", history::new_session_id());
        let first = Inbox::bind_in(&sessions, Some(&name)).unwrap().unwrap();
        assert_eq!(first.path(), name);
        assert_eq!(
            Inbox::bind_in(&sessions, Some(&name)).err(),
            Some(peer::live(&name))
        );
        first.update(false, "s");
        let message = json!({"type": "user", "message": {"content": "still here"}});
        send(&sessions, &name, &message).unwrap();
        let kept = wait_until("the first inbox's delivery", || {
            first.take_deliveries().pop()
        });
        assert_eq!(kept.content, "still here");
        assert_eq!(
            Inbox::bind_in(&sessions, Some(r"C:\x")).err(),
            peer::explicit(r"C:\x").err()
        );
    }

    /// A notice waits while messages the Session took are not settled and states the Session's
    /// class; an arrival wakes the Session; a Session that takes no inbound traffic takes no
    /// subscription (chunk-ee1znnv6.js `J` and `AQi`).
    #[test]
    fn a_notice_waits_for_what_the_session_still_holds() {
        let scratch = Scratch::new("inbox-waiting");
        let asker = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let asked = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let (woken, wakes) = std::sync::mpsc::channel();
        asker.on_arrival(move || {
            let _ = woken.send(());
        });
        asked.set_class(Class::Bypass);
        asked.set_waiting(true);
        let request = |id: &str| {
            json!({"type": "control", "action": "notify_when_idle", "msg_id": id,
                "from": peer::address(asker.path())})
        };
        asker.expect_idle(ID, "asked", asked.path()).unwrap();
        send(&scratch.0, asked.path(), &request(ID)).unwrap();
        wait_until("a subscriber", || {
            asked.handle.0.state().watch.has_subscribers().then_some(())
        });
        asked.update(true, "s");
        asked.update(false, "s");
        thread::sleep(Duration::from_millis(peer::SETTLE_MS + 500));
        assert!(asker.take_notices().is_empty(), "told while holding");
        asked.set_waiting(false);
        wakes
            .recv_timeout(Duration::from_secs(20))
            .expect("the arrival wakes the Session");
        let notice = wait_until("the notice", || asker.take_notices().pop());
        assert_eq!(notice.from_mode.as_deref(), Some("bypass"));

        asked.follow_setting(|| Setting::read(&[Some(json!("refuse"))], &[]));
        let token = token_of(&scratch.0, &asked);
        let message = json!({"type": "user", "message": {"content": "after"}});
        write_line(
            asked.path(),
            &format!("{}{}\n{message}\n", peer::auth_line(&token), request(ID)),
        );
        wait_until("the message after it", || asked.take_deliveries().pop());
        assert!(!asked.handle.0.state().watch.has_subscribers());
        assert_eq!(asked.expect_idle(ID, "x", asker.path()), Err("refused"));
    }

    /// A notice asked for in one conversation is not told to the next (chunk-ee1znnv6.js `PQi`
    /// and `ie`, `conversation_cleared`).
    #[test]
    fn a_request_ends_with_the_conversation_that_made_it() {
        let scratch = Scratch::new("inbox-conversation");
        let inbox = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let target = peer::default_path(&random_hex(16).unwrap());
        let notice =
            json!({"type":"control","action":"peer_idle_notice","orig_msg_id":ID,"state":"idle"});
        inbox.update(false, "first");
        inbox.expect_idle(ID, "worker", &target).unwrap();
        inbox.update(true, "first");
        inbox.update(false, "second");
        handle(&inbox.handle.0, &notice, Identity::Peer, None);
        assert!(inbox.take_notices().is_empty());

        inbox.expect_idle(ID, "worker", &target).unwrap();
        handle(&inbox.handle.0, &notice, Identity::Peer, None);
        inbox.update(false, "third");
        assert!(inbox.take_notices().is_empty());
    }

    /// A Session that refuses inbound traffic by the time it exits tells nobody
    /// (chunk-ee1znnv6.js `ee`).
    #[test]
    fn a_session_that_refuses_by_its_exit_owes_no_notice() {
        let scratch = Scratch::new("inbox-exit-refusing");
        let asker = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let asked = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        asked.update(true, "s");
        asker.expect_idle(ID, "asked", asked.path()).unwrap();
        let request = json!({"type": "control", "action": "notify_when_idle", "msg_id": ID,
            "from": peer::address(asker.path())});
        send(&scratch.0, asked.path(), &request).unwrap();
        wait_until("a subscriber", || {
            asked.handle.0.state().watch.has_subscribers().then_some(())
        });
        asked.follow_setting(|| Setting::read(&[Some(json!("refuse"))], &[]));
        drop(asked);
        thread::sleep(Duration::from_millis(500));
        assert!(asker.take_notices().is_empty());
    }

    /// An idle Session that exits while it still holds a message never was idle for its
    /// subscriber: it has exited (chunk-ee1znnv6.js `uzs`).
    #[test]
    fn a_session_that_exits_holding_a_message_has_exited() {
        let scratch = Scratch::new("inbox-exit-holding");
        let asker = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        let asked = Inbox::bind_in(&scratch.0, None).unwrap().unwrap();
        asked.update(false, "s");
        asked.set_waiting(true);
        asker.expect_idle(ID, "asked", asked.path()).unwrap();
        let request = json!({"type": "control", "action": "notify_when_idle", "msg_id": ID,
            "from": peer::address(asker.path())});
        send(&scratch.0, asked.path(), &request).unwrap();
        wait_until("a subscriber", || {
            asked.handle.0.state().watch.has_subscribers().then_some(())
        });
        drop(asked);
        let notice = wait_until("the notice at exit", || asker.take_notices().pop());
        assert_eq!(notice.kind, "exited");
    }
}
