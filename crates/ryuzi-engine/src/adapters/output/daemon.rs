//! The background service of a profile (ADR 0089): its files in the profile, its lock, the
//! Client's side of a launch, the service's loop and the worker it starts for each Session.
//! The service is built for Windows; elsewhere a launch is refused.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod client;
#[cfg(windows)]
mod console;
#[cfg(windows)]
mod detached;
mod grid;
#[cfg(windows)]
mod inbox;
mod modes;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod private;
mod removal;
#[cfg(windows)]
mod terminal;
#[cfg(windows)]
mod windows;

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{files, history, journal, process};
use crate::application::tools::messaging::{Own, Peers};
use crate::domain::background::Carried;
use crate::domain::cross_session::{self, Inbound, PeerSession};
use crate::domain::peer::Unsent;
use crate::domain::permission::Mode;
use crate::domain::wakeup::Pending;
use crate::domain::{background, peer};

pub(in crate::adapters::output) use removal::{occupied, shared};
pub use removal::{remove, Rm};

#[cfg(windows)]
pub use client::{attach, wake};
#[cfg(windows)]
pub use inbox::{pid_domain, send, Handle as InboxHandle, Inbox};
#[cfg(windows)]
pub use windows::{
    dispatch, host, leave, respawn, running, screen, start, stop_from_session, supervise,
};
#[cfg(windows)]
use {
    inbox::give,
    windows::{held, kill},
};

/// Whether this platform has the background service.
pub const SUPPORTED: bool = cfg!(windows);

/// How long a Client waits for a service it started to answer.
pub const COLD_WAIT: Duration = Duration::from_secs(30);
/// How long a Client waits for the service to acknowledge a launch.
pub const ACKNOWLEDGEMENT_WAIT: Duration = Duration::from_secs(6);
/// How long the service waits for a new worker to register.
const REGISTRATION_WAIT: Duration = Duration::from_secs(5);
/// Maximum Session registration size (chunk-xpddsh3c.js Hqn).
const REGISTRATION_LIMIT: u64 = 256 * 1024;
/// The variable through which a worker tells the Session's process the short id of its job.
pub const JOB_VARIABLE: &str = "RYUZI_BACKGROUND_JOB";
/// What a waiting Session waits for while its permission prompt is open
/// (fixtures/background/bg-worktree-permission.json, `waitingOnPermission.agentsJson`).
const PERMISSION_PROMPT: &str = "permission prompt";

/// The background files of one profile.
#[derive(Clone)]
pub struct Profile {
    root: PathBuf,
}

/// Read a bounded profile record. Check the open file, including a file that grows
/// after the metadata check, and accept only JSON objects.
fn read_record(path: &Path, limit: u64) -> Option<Value> {
    use std::io::Read;
    let file = fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > limit {
        return None;
    }
    let record: Value = serde_json::from_slice(&bytes).ok()?;
    record.is_object().then_some(record)
}

/// A process id and its start time are meaningful only on the machine that wrote them.
fn local_record(record: &Value, domain: &str) -> bool {
    record.get("pidDomain").is_none_or(|value| value == domain)
}

/// Older records may omit the start. An invalid start must not be treated as absent.
fn recorded_start(record: &Value) -> Result<Option<u64>, ()> {
    match record
        .get("procStartFt")
        .or_else(|| record.get("procStart"))
    {
        None => Ok(None),
        Some(Value::String(text)) => text.parse().map(Some).map_err(|_| ()),
        Some(value) => value.as_u64().map(Some).ok_or(()),
    }
}

impl Profile {
    /// The current profile: `RYUZI_CONFIG_DIR`, or `.ryuzi` in the home folder.
    pub fn current() -> Option<Profile> {
        Some(Profile {
            root: super::profile::data_dir()?,
        })
    }

    /// The profile in the folder `root`.
    pub fn at(root: impl Into<PathBuf>) -> Profile {
        Profile { root: root.into() }
    }

    fn lock(&self) -> PathBuf {
        self.root.join("daemon.lock")
    }

    fn log(&self) -> PathBuf {
        self.root.join("daemon.log")
    }

    fn status(&self) -> PathBuf {
        self.root.join("daemon.status.json")
    }

    fn folder(&self) -> PathBuf {
        self.root.join("daemon")
    }

    fn roster(&self) -> PathBuf {
        self.folder().join("roster.json")
    }

    fn pid_file(&self, short: &str) -> PathBuf {
        self.folder().join("pty-pids").join(format!("{short}.pid"))
    }

    fn job(&self, short: &str) -> PathBuf {
        self.root.join("jobs").join(short)
    }

    fn sessions(&self) -> PathBuf {
        self.root.join("sessions")
    }

    /// Only regular job records up to 8 MiB (chunk-fhsb242g.js). A launch can have a
    /// directory before it has a record. Don't turn missing or invalid data into job state.
    fn job_record(&self, short: &str) -> Option<Value> {
        let job = read_record(&self.job(short).join("state.json"), 8 * 1024 * 1024)?;
        (job["short"] == short
            && ["sessionId", "cwd", "state", "detail", "template", "intent"]
                .iter()
                .all(|key| job[*key].is_string())
            && job["createdAt"].is_u64()
            && job["updatedAt"].is_u64())
        .then_some(job)
    }

    /// The names of the profile's job folders, in order.
    fn job_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.root.join("jobs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|short| background::is_short(short))
            .collect();
        names.sort();
        names
    }

    /// The registrations in `sessions/` whose process still runs. A registration whose process
    /// is gone is removed (chunk-cappy2yf.js `rne`); one whose id another process has taken is
    /// passed over.
    fn live_registrations(&self) -> Vec<Value> {
        let entries = fs::read_dir(self.sessions())
            .into_iter()
            .flatten()
            .flatten();
        let mut live = Vec::new();
        let domain = pid_domain();
        for entry in entries {
            let path = entry.path();
            // The decimal file name identifies the process (chunk-cappy2yf.js v and q).
            let Some(pid) = path
                .file_stem()
                .and_then(|name| name.to_str())
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            if entry.file_name() != format!("{pid}.json").as_str() {
                continue;
            }
            let Some(mut record) = read_record(&path, REGISTRATION_LIMIT) else {
                continue;
            };
            if !local_record(&record, &domain) {
                continue;
            }
            if process::gone(pid) {
                let _ = fs::remove_file(&path);
                continue;
            }
            let same = match recorded_start(&record) {
                Ok(Some(started)) => process::started(pid) == Some(started),
                Ok(None) => true,
                Err(()) => false,
            };
            if same {
                record["pid"] = pid.into();
                // Defaults and optional fields of a live registration (chunk-xpddsh3c.js
                // Sec and chunk-cappy2yf.js q). The file on disk stays untouched.
                if !record["cwd"].is_string() {
                    record["cwd"] = "?".into();
                }
                if !record["startedAt"]
                    .as_f64()
                    .is_some_and(|at| (0.0..=4e15).contains(&at))
                {
                    record["startedAt"] = 0.into();
                }
                if let Some(fields) = record.as_object_mut() {
                    fields.retain(|key, value| match key.as_str() {
                        "sessionId" | "jobId" | "parkedJobId" | "waitingFor" => value.is_string(),
                        "status" => {
                            matches!(value.as_str(), Some("busy" | "shell" | "idle" | "waiting"))
                        }
                        _ => true,
                    });
                }
                live.push(record);
            }
        }
        live
    }

    fn roster_record(&self) -> Option<Value> {
        (fs::read(self.roster()).ok()).and_then(|bytes| serde_json::from_slice(&bytes).ok())
    }

    /// The jobs whose worker the roster names as a running process, read when no service
    /// answers (chunk-yw9syv6a.js `GLo`).
    fn roster_workers(&self) -> BTreeSet<String> {
        let roster = self.roster_record();
        let workers = roster
            .as_ref()
            .and_then(|roster| roster["workers"].as_object());
        (workers.into_iter().flatten())
            .filter(|(_, worker)| worker_runs(worker))
            .map(|(short, _)| short.clone())
            .collect()
    }
}

/// Whether the worker a roster entry names still runs: its process with its start time.
fn worker_runs(worker: &Value) -> bool {
    let pid = worker["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());
    match (pid, worker["procStart"].as_u64()) {
        (Some(pid), Some(started)) => process::started(pid) == Some(started) && !process::gone(pid),
        _ => false,
    }
}

/// `agents --json`: the profile's Sessions under `filter`, the ended ones too with `all`
/// (chunk-2jcy6e18.js `N`). The filter is made absolute and real, as far as it exists; the
/// jobs a worker holds are the service's when it answers, and the roster's live workers when it
/// does not.
pub fn agents(profile: &Profile, filter: Option<&Path>, all: bool) -> Vec<Value> {
    let filter = filter.map(|path| {
        let real = super::tools::canonical_path(path).unwrap_or_else(|| path.to_path_buf());
        real.to_string_lossy().into_owned()
    });
    let registrations = profile.live_registrations();
    let jobs: Vec<(String, Value)> = (profile.job_names().into_iter())
        .filter_map(|short| profile.job_record(&short).map(|job| (short, job)))
        .collect();
    let live = held(profile).unwrap_or_else(|| profile.roster_workers());
    background::listed(
        &jobs,
        &registrations,
        &live,
        filter.as_deref(),
        all,
        process::now_ms(),
    )
}

/// The background Sessions the agent view lists under `filter`: what `agents --json --all`
/// lists with an id, each with its job's record (chunk-sk23fbq3.js: `--all` changes only the
/// JSON list, so the view keeps the ended ones too).
pub fn sessions(profile: &Profile, filter: Option<&Path>) -> Vec<(Value, Value)> {
    (agents(profile, filter, true).into_iter())
        .filter_map(|entry| {
            let job = profile.job_record(entry["id"].as_str()?)?;
            Some((entry, job))
        })
        .collect()
}

/// What `--bg --resume value` does with the conversation `value` names
/// (domain::background::resumption), from the profile's live registrations, the job of its short
/// id, the workers the service or else the roster holds and the journal's lock.
pub fn resumption(profile: &Profile, value: &str) -> background::Resumption {
    // Only a whole id names files of the profile.
    let holding = if background::is_session_id(value) {
        let short = background::short_id(value);
        let recorded = profile.job(short).join("state.json").exists();
        background::Holding {
            registrations: profile.live_registrations(),
            job: recorded.then(|| profile.job_record(short)),
            worker: held(profile)
                .unwrap_or_else(|| profile.roster_workers())
                .contains(short),
            writer: journal::find(&profile.root, value).is_some_and(|path| journal::held(&path)),
        }
    } else {
        background::Holding::default()
    };
    background::resumption(value, holding)
}

/// The profile's other Sessions that take messages from local peers: each live registration of
/// another process that names an inbox's pipe, without the spare and parked ones
/// (chunk-cappy2yf.js `v`, `Qja` and `pe`). A registration whose process ended, or whose id a
/// later process took, is passed over, so no message is routed by a stale id.
pub fn peers(profile: &Profile) -> Vec<Value> {
    let own = std::process::id();
    (profile.live_registrations().into_iter())
        .filter(|record| record["pid"] != own)
        .filter(|record| record["spare"] != true && record.get("parkedJobId").is_none())
        .filter(|record| {
            record["messagingSocketPath"]
                .as_str()
                .is_some_and(inbox_present)
        })
        .collect()
}

#[cfg(windows)]
fn inbox_present(path: &str) -> bool {
    peer::pipe_name(path).is_some() && pipe::present(path)
}

#[cfg(not(windows))]
fn inbox_present(_: &str) -> bool {
    false
}

/// The other Session a live registration with an inbox names (chunk-cappy2yf.js `q`); its ref
/// is the reader's to fill in.
fn peer_session(record: &Value) -> Option<PeerSession> {
    let text = |key: &str| record[key].as_str().map(str::to_owned);
    let cwd = text("cwd").unwrap_or_default();
    Some(PeerSession {
        name: cross_session::listed_name(record["name"].as_str(), &cwd),
        reference: String::new(),
        path: text("messagingSocketPath")?,
        // The known kinds (chunk-xpddsh3c.js `Sec`).
        kind: text("kind").filter(|kind| {
            matches!(
                kind.as_str(),
                "interactive" | "bg" | "daemon" | "daemon-worker"
            )
        }),
        status: text("status"),
        started_ms: record["startedAt"].as_u64().unwrap_or_default(),
        idle_notices: record["peerFeatures"]
            .as_array()
            .is_some_and(|features| features.iter().any(|feature| feature == "notify_idle")),
        cwd: cross_session::plain(&cwd),
    })
}

/// The other Sessions of the current profile as this process reaches them, with this Session's
/// own registered name, which follows a rename, and inbox when it has one.
#[derive(Default)]
pub struct LocalPeers {
    own: Option<(Arc<Mutex<String>>, InboxHandle)>,
}

impl Peers for LocalPeers {
    fn sessions(&self) -> Vec<PeerSession> {
        Profile::current()
            .map(|profile| peers(&profile))
            .unwrap_or_default()
            .iter()
            .filter_map(peer_session)
            .collect()
    }

    fn own(&self) -> Option<Own> {
        self.own.as_ref().map(|(name, inbox)| Own {
            name: (name.lock())
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            path: inbox.path().to_owned(),
        })
    }

    fn inbound(&self) -> Option<Inbound> {
        self.own.as_ref()?.1.inbound()
    }

    fn expect_receipt(&self, msg_id: &str, label: &str, path: &str) -> bool {
        (self.own.as_ref()).is_some_and(|(_, inbox)| inbox.expect_receipt(msg_id, label, path))
    }

    fn forget_receipt(&self, msg_id: &str) {
        if let Some((_, inbox)) = &self.own {
            inbox.forget_receipt(msg_id);
        }
    }

    fn send(&self, path: &str, frame: &Value) -> Result<(), Unsent> {
        let profile =
            Profile::current().ok_or_else(|| Unsent::Other("no profile directory".into()))?;
        send(&profile.sessions(), path, frame)
    }

    fn expect_idle(&self, msg_id: &str, label: &str, path: &str) -> Result<(), &'static str> {
        let (_, inbox) = self.own.as_ref().ok_or("inbox")?;
        inbox.expect_idle(msg_id, label, path)
    }

    fn forget_idle(&self, msg_id: &str) {
        if let Some((_, inbox)) = &self.own {
            inbox.forget_idle(msg_id);
        }
    }

    fn message_id(&self) -> String {
        history::new_session_id()
    }
}

/// What `stop <id>` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// The Session of this job is stopped.
    Stopped(String),
    /// No job's id starts with the text.
    NoMatch,
    /// These jobs' ids all start with the text.
    Ambiguous(Vec<String>),
    /// The stop of this job could not be confirmed, for the service's reason when it gave one.
    Unconfirmed(String, Option<String>),
}

/// `stop <id>` (chunk-06334fgv.js, the stop handler, and chunk-yw9syv6a.js `Olt`): the job whose
/// id starts with `id`, its Session ended by the service that holds it. Only the service
/// writes the job. Without a worker to confirm, only a repeat stop of an already settled job
/// can succeed. A stale pid or roster entry cannot confirm a stop.
pub fn stop(profile: &Profile, id: &str) -> Stop {
    let names = profile.job_names();
    let found = background::matching(names.iter().map(String::as_str), id);
    let short = match found.as_slice() {
        [short] => short.clone(),
        [] => return Stop::NoMatch,
        _ => return Stop::Ambiguous(found),
    };
    let unconfirmed =
        |reason: Option<&str>| Stop::Unconfirmed(short.clone(), reason.map(str::to_owned));
    match kill(profile, &short) {
        Some(answer) if answer["ok"] == true && answer["op"] == "kill" => Stop::Stopped(short),
        Some(answer) if answer["code"] != "ENOJOB" => unconfirmed(answer["error"].as_str()),
        _ => {
            if profile
                .job_record(&short)
                .is_some_and(|job| background::settled(&job))
                && !profile.roster_workers().contains(&short)
                && !profile
                    .live_registrations()
                    .iter()
                    .any(|record| record["jobId"] == short)
            {
                Stop::Stopped(short)
            } else {
                unconfirmed(None)
            }
        }
    }
}

/// How long a Session may take to be there for its person's reply.
const REPLY_WAIT: Duration = Duration::from_secs(20);
/// How long the job of a Session that took a reply may take to say so.
const SAID_WAIT: Duration = Duration::from_secs(1);

/// Gives the running Session of the job `short` the reply `text`, which its person typed in the
/// agent view (ADR 0089); whether the Session took it. A Session that was just woken is waited
/// for. A listing says a prompt it took by the time this returns.
pub fn reply(profile: &Profile, short: &str, text: &str) -> Result<bool, Unsent> {
    let deadline = Instant::now() + REPLY_WAIT;
    let path = loop {
        let found = (profile.live_registrations().into_iter())
            .filter(|record| record["jobId"] == short)
            .find_map(|record| record["messagingSocketPath"].as_str().map(str::to_owned));
        if let Some(path) = found {
            break path;
        }
        if Instant::now() >= deadline {
            return Err(Unsent::Gone("no process of the session takes one".into()));
        }
        thread::sleep(Duration::from_millis(50));
    };
    let keys = Keys::load(profile).map_err(|error| Unsent::Other(error.to_string()))?;
    let frame = peer::reply_frame(text, &keys.seal(&path, text));
    let said = || {
        profile
            .job_record(short)
            .map(|job| job["updatedAt"].clone())
    };
    let before = said();
    let taken = give(&profile.sessions(), &path, &frame)?;
    let deadline = Instant::now() + SAID_WAIT;
    while taken && said() == before && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    Ok(taken)
}

/// The ids of the jobs that start with `id`, as `respawn <id>` looks them up.
pub fn matching(profile: &Profile, id: &str) -> Vec<String> {
    let names = profile.job_names();
    background::matching(names.iter().map(String::as_str), id)
}

/// The jobs `respawn --all` restarts, in the order of their ids: each that a listing does not
/// read as ended.
pub fn unended(profile: &Profile) -> Vec<String> {
    let live = held(profile).unwrap_or_else(|| profile.roster_workers());
    let now = process::now_ms();
    (profile.job_names().into_iter())
        .filter(|short| {
            (profile.job_record(short))
                .is_some_and(|job| !background::read_as_ended(&job, live.contains(short), now))
        })
        .collect()
}

/// Why a Session was not restarted.
#[derive(Debug)]
pub enum Unrestarted {
    /// No service takes requests now: none runs, or it is shutting down.
    Unavailable,
    /// The end of the process that runs for it could not be confirmed.
    Unconfirmed,
    /// For this reason.
    Refused(String),
}

/// How an attached Client ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Attached {
    /// Ctrl+Z: the Client left, and the Session runs on.
    Detached,
    /// The Session sent the Client to the agent view with `/background`, and runs on.
    Left,
    /// Another Client took the Session; the notice to show.
    Replaced(String),
    /// The Session's console ended while the Client was attached.
    Ended,
    /// The service holds no running Session of that id.
    NoSession,
    /// Why the Client could not attach.
    Failed(String),
}

/// Why a stopped Session was not woken.
#[derive(Debug)]
pub enum Wake {
    /// No service takes requests now: none runs, or it is shutting down.
    Unavailable,
    /// The service refused, for this reason.
    Refused(String),
}

/// The record of the job `short`, when the profile has one.
pub fn job(profile: &Profile, short: &str) -> Option<Value> {
    profile.job_record(short)
}

/// The job `text` names among the profile's jobs, as `attach` looks it up
/// (domain::background::lookup).
pub fn lookup(profile: &Profile, text: &str, extra: bool, program: &str) -> background::Lookup {
    let jobs: Vec<(String, Value)> = (profile.job_names().into_iter())
        .map(|short| {
            let job = profile.job_record(&short).unwrap_or(Value::Null);
            (short, job)
        })
        .collect();
    background::lookup(&jobs, text, true, extra, program)
}

/// Why a launch was not handed to the service.
#[derive(Debug)]
pub enum Failure {
    /// This platform has no background service.
    Unsupported,
    /// The service could not be started.
    Start(io::Error),
    /// The service this Client started exited with this status before it answered.
    Exited(Option<i32>),
    /// No service answered within [`COLD_WAIT`].
    NoAnswer,
    /// The service's control pipe could not be reached.
    Unreachable(io::Error),
    /// The service did not acknowledge the launch within [`ACKNOWLEDGEMENT_WAIT`].
    NoAcknowledgement,
    /// The service refused the launch, for this reason.
    Refused(String),
}

/// A launch the service acknowledged: the process id of the Session's worker, and the connection
/// it was acknowledged on. The Session that a shell hands over starts once the shell has left it
/// ([`Accepted::leave`]) or this is dropped.
pub struct Accepted {
    pub worker: u32,
    #[cfg(windows)]
    held: pipe::Connection,
}

/// The two keys of a profile's service: the nonce of its pipe names and the key every control
/// request carries.
struct Keys {
    nonce: String,
    control: String,
}

impl Keys {
    /// The profile's keys, each written once by the first process that needs it.
    fn load(profile: &Profile) -> io::Result<Keys> {
        let folder = profile.folder();
        fs::create_dir_all(&folder)?;
        Ok(Keys {
            nonce: key(&folder.join("pipe.key"), 8)?,
            control: key(&folder.join("control.key"), 16)?,
        })
    }

    /// What marks `said` as the word of the profile's own processes: with `of`, signed with the
    /// profile's control key (ADR 0089). In the job of the Session `of` it is the conversation or
    /// the permission mode its own process put there; to the inbox `of` it is its person's reply.
    fn seal(&self, of: &str, said: &str) -> String {
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, self.control.as_bytes());
        let signed = ring::hmac::sign(&key, format!("{of} {said}").as_bytes());
        (signed.as_ref().iter())
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The conversation the Session of `job` goes on in, when it is its own or one its own
    /// process put there.
    fn conversation<'a>(&self, job: &'a Value) -> Option<&'a str> {
        let (own, named) = (job["sessionId"].as_str()?, background::conversation(job)?);
        (named == own || job["resumeSeal"] == self.seal(own, named)).then_some(named)
    }

    /// Whether the permission mode `job` keeps is one its Session's own process put there.
    fn changed_mode(&self, job: &Value) -> bool {
        let kept = job["sessionId"].as_str().zip(background::kept_mode(job));
        kept.is_some_and(|(own, mode)| job["modeSeal"] == self.seal(own, &mode))
    }

    /// The name of the pipe `role` of this profile's service.
    fn pipe(&self, role: &str) -> String {
        format!(r"\\.\pipe\ryuzi-daemon-{}-{role}", self.nonce)
    }
}

/// The key in `path`: `bytes` random bytes as lowercase hexadecimal digits. A missing or malformed
/// key is replaced through a staged file published only where none exists, so that two processes
/// that start at once read the same key.
fn key(path: &Path, bytes: usize) -> io::Result<String> {
    let valid = |text: &str| {
        text.len() == bytes * 2 && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    };
    for _ in 0..8 {
        match fs::read_to_string(path) {
            Ok(text) if valid(text.trim()) => return Ok(text.trim().to_owned()),
            Ok(_) => fs::remove_file(path).or_else(not_found)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let value = random_hex(bytes)?;
        let stage = path.with_file_name(format!(".{}.key", history::new_session_id()));
        fs::write(&stage, &value)?;
        let published = files::publish_new(&stage, path);
        let _ = fs::remove_file(&stage);
        match published {
            Ok(()) => return Ok(value),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(format!(
        "{} keeps changing",
        path.display()
    )))
}

fn not_found(error: io::Error) -> io::Result<()> {
    match error.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    }
}

fn random_hex(bytes: usize) -> io::Result<String> {
    use ring::rand::{SecureRandom, SystemRandom};

    let mut random = vec![0; bytes];
    SystemRandom::new()
        .fill(&mut random)
        .map_err(|_| io::Error::other("no random bytes"))?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The process `daemon.lock` names: its id and its start time.
struct Holder {
    pid: u32,
    started: u64,
}

impl Holder {
    fn read(profile: &Profile) -> Option<Holder> {
        let file = fs::File::open(profile.lock()).ok()?;
        #[cfg(windows)]
        private::check_owner(&file).ok()?;
        let record: Value = serde_json::from_reader(file).ok()?;
        Some(Holder {
            pid: u32::try_from(record["pid"].as_u64()?).ok()?,
            started: record["procStartFt"].as_u64()?,
        })
    }

    /// Whether the process the lock names still runs: the same id with the same start time.
    fn alive(&self) -> bool {
        process::started(self.pid) == Some(self.started) && !process::gone(self.pid)
    }
}

/// Writes `value` to `path` through a file beside it, so that a reader sees the old or the new
/// content whole.
fn write_json(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    fs::write(&stage, text + "\n")?;
    fs::rename(&stage, path).inspect_err(|_| {
        let _ = fs::remove_file(&stage);
    })
}

/// The service's log: one line per event, appended.
struct Log(PathBuf);

impl Log {
    fn line(&self, message: &str) {
        use std::io::Write;

        let time = process::iso_time(process::now_ms());
        let opened = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0);
        if let Ok(mut file) = opened {
            let _ = file.write_all(format!("[{time}] {message}\n").as_bytes());
        }
    }
}

/// The name the Session of the job `job` registers under: the job's name, else the prompt of the
/// launch that started it, which the roster keeps for a restart (chunk-dmyq58fg.js,
/// `CLAUDE_CODE_SESSION_NAME`), else the job's first task.
pub fn job_name(job: &str) -> Option<String> {
    let profile = Profile::current()?;
    let record = profile.job_record(job)?;
    let roster = profile.roster_record().unwrap_or_default();
    let launched = &roster["workers"][job]["dispatch"]["seed"]["intent"];
    let name = ([&record["name"], launched, &record["intent"]].into_iter())
        .filter_map(Value::as_str)
        .find(|text| !text.is_empty());
    name.map(str::to_owned)
}

/// Why the service gave up the Session of `short`, when its job says it did.
pub fn failure(profile: &Profile, short: &str) -> Option<String> {
    background::failure(&profile.job_record(short)?)
}

/// Records on the job `job` of the Session `session_id` the `worktree` that Session's process
/// made and works in, its folder and its branch, or none once it left it: the job's `cwd` stays
/// the Workspace it was started in (fixtures/background/bg-worktree-permission.json,
/// `expected.launch.job`, and bg-isolation-piped.json, `jobIdle`). The process writes this
/// for `-w` at its start, before it registers, and when EnterWorktree or ExitWorktree moves it
/// (ADR 0089, "One writer"). A missing, invalid or unrelated job is left untouched.
pub fn record_worktree(
    job: &str,
    session_id: &str,
    worktree: Option<(&Path, &str)>,
) -> io::Result<()> {
    update_job(job, session_id, |record, _| {
        record["worktreePath"] =
            serde_json::json!(worktree.map(|(path, _)| path.to_string_lossy()));
        record["worktreeBranch"] = serde_json::json!(worktree.map(|(_, branch)| branch));
    })
}

/// Records on the job `job` of the Session `session_id` that the Session went on to
/// `conversation`, which a wake and a restart then open. The Session's own process writes this.
pub fn record_conversation(job: &str, session_id: &str, conversation: &str) -> io::Result<()> {
    let seal = sealed(session_id, conversation)?;
    update_job(job, session_id, |record, _| {
        background::went_on_to(record, conversation, seal);
    })
}

/// Records on the job `job` of the Session `session_id` that the person changed the Session to the
/// permission mode `mode`, in which it then starts again. The Session's own process writes this.
pub fn record_mode(job: &str, session_id: &str, mode: Mode) -> io::Result<()> {
    let seal = sealed(session_id, mode.name())?;
    update_job(job, session_id, |record, _| {
        background::keep_mode(record, mode);
        record["modeSeal"] = seal.into();
    })
}

/// The mark for `said` in the job of this process's Session `session_id` ([`Keys::seal`]).
fn sealed(session_id: &str, said: &str) -> io::Result<String> {
    let profile = Profile::current().ok_or_else(|| io::Error::other("no profile directory"))?;
    Ok(Keys::load(&profile)?.seal(session_id, said))
}

/// The file of a job's folder that keeps the pending wake-up of its Session's loop.
const PENDING_WAKE_UP: &str = ".pending-wakeup";

/// Keeps `pending`, the wake-up a loop of the Session `session_id` waits for, in the folder of its
/// job `job`, or takes away the one kept there. The Session's own process writes this; a missing
/// or unrelated job is left untouched.
pub fn keep_wake_up(job: &str, session_id: &str, pending: Option<&Pending>) -> io::Result<()> {
    let profile = Profile::current().ok_or_else(|| io::Error::other("no profile directory"))?;
    let owned = (profile.job_record(job)).is_some_and(|record| record["sessionId"] == session_id);
    if !owned {
        return Err(io::Error::other("missing job, or another Session's"));
    }
    let path = profile.job(job).join(PENDING_WAKE_UP);
    match pending {
        Some(pending) => write_json(
            &path,
            &serde_json::json!({
                "toolUseId": pending.call,
                "scheduledFor": pending.at,
                "chainStartedAt": pending.began,
            }),
        ),
        None => fs::remove_file(path).or_else(|error| match error.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(error),
        }),
    }
}

/// The wake-up the folder of the job `job` keeps.
pub fn kept_wake_up(job: &str) -> Option<Pending> {
    let path = Profile::current()?.job(job).join(PENDING_WAKE_UP);
    let record = read_record(&path, 1024)?;
    Some(Pending {
        call: record["toolUseId"].as_str()?.to_owned(),
        at: record["scheduledFor"].as_i64()?,
        began: record["chainStartedAt"].as_i64()?,
    })
}

/// The file of a job's folder that holds what the shell that handed its Session over sent along
/// with the conversation. Only the user has access to it, and it bears the profile's seal: what
/// another program wrote there grants the Session nothing (ADR 0089).
const CARRIED: &str = "carried.json";
/// The most of it that is read: a line of the control pipe, as which it came, and its seal.
const CARRIED_LIMIT: u64 = 9 << 20;

/// What is sealed of `carried` for the job `job`.
fn carried_seal(keys: &Keys, job: &str, carried: &Value) -> String {
    keys.seal(job, &format!("carried {carried}"))
}

/// Keeps `carried` in the folder of the job `job`: the service as it takes the Session, then the
/// Session's own process without what it has used.
pub fn keep_carried(profile: &Profile, job: &str, carried: &Carried) -> io::Result<()> {
    let value = carried.to_json();
    let seal = carried_seal(&Keys::load(profile)?, job, &value);
    let record = serde_json::json!({"carried": value, "seal": seal});
    write_private(&profile.job(job).join(CARRIED), &format!("{record}\n"))
}

/// What the folder of the job `job` keeps of what a shell sent along.
pub fn carried(profile: &Profile, job: &str) -> Option<Carried> {
    let record = read_record(&profile.job(job).join(CARRIED), CARRIED_LIMIT)?;
    let value = &record["carried"];
    let seal = carried_seal(&Keys::load(profile).ok()?, job, value);
    (record["seal"] == seal)
        .then(|| Carried::from_json(value))
        .flatten()
}

#[cfg(windows)]
use private::write as write_private;

/// There is no background service, and so no job, on this platform.
#[cfg(not(windows))]
fn write_private(_: &Path, _: &str) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Rewrites the record of the job `job` of the Session `session_id` as `change` leaves it at
/// the time it is given, which becomes the time of update. The Session's own process writes
/// while it runs (ADR 0089, "One writer"). A missing, invalid or unrelated job is left
/// untouched.
pub fn update_job(
    job: &str,
    session_id: &str,
    change: impl FnOnce(&mut Value, u64),
) -> io::Result<()> {
    // The shell and a running tool write the same job: neither may undo the other's change.
    static WRITING: Mutex<()> = Mutex::new(());
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let profile = Profile::current().ok_or_else(|| io::Error::other("no profile directory"))?;
    let mut record = profile
        .job_record(job)
        .ok_or_else(|| io::Error::other("missing or invalid job record"))?;
    if record["sessionId"] != session_id {
        return Err(io::Error::other("job belongs to another Session"));
    }
    let now = process::now_ms();
    change(&mut record, now);
    record["updatedAt"] = now.into();
    write_json(&profile.job(job).join("state.json"), &record)
}

/// The names of the profile's jobs that have not ended, the job `own` left out.
pub fn names_in_use(own: &str) -> Vec<String> {
    let Some(profile) = Profile::current() else {
        return Vec::new();
    };
    (profile.job_names().iter())
        .filter(|short| *short != own)
        .filter_map(|short| profile.job_record(short))
        .filter(|record| !background::settled(record))
        .filter_map(|record| record["name"].as_str().map(str::to_owned))
        .collect()
}

/// A Session's own registration, `sessions/<pid>.json` in the profile: written by the Session's
/// process when its shell opens, rewritten when the Session turns busy or idle or takes another
/// id, and removed when the process ends on its own (ADR 0089). A process that is ended from
/// outside leaves it behind, and a listing removes it. A background Session's process registers
/// with its job, an interactive shell as `interactive` (chunk-48dbct1s.js `PB`). It names the
/// machine's process domain and the peer protocol, and, when the Session has an inbox for local
/// peers, the inbox's pipe, which ends with the registration (chunk-48dbct1s.js `peerProtocol`).
pub struct Registration {
    path: PathBuf,
    record: Value,
    inbox: Option<Inbox>,
    /// The name its peers list the Session under, which its [`LocalPeers`] share.
    name: Arc<Mutex<String>>,
}

/// The name the peers of the registration `record` list its Session under.
fn listed_name(record: &Value) -> String {
    let text = |key: &str| record[key].as_str();
    cross_session::listed_name(text("name"), text("cwd").unwrap_or_default())
}

impl Registration {
    /// Registers this process as the Session of the job `job` before its shell opens: `waiting`
    /// when it asks a question, else with no status, and with no inbox yet.
    pub fn before_shell(
        job: &str,
        session_id: &str,
        workspace: &Path,
        name: &str,
        asking: bool,
    ) -> Option<Registration> {
        let session = (session_id, workspace);
        let status = asking.then_some("waiting");
        Registration::write("bg", Some(job), session, name, status, None)
    }

    /// Registers this process as the Session `session_id` of the job `job`, working in
    /// `workspace` under `name`, `busy` or idle, with its `inbox`.
    pub fn start(
        job: &str,
        session_id: &str,
        workspace: &Path,
        name: &str,
        busy: bool,
        inbox: Option<Inbox>,
    ) -> Option<Registration> {
        let session = (session_id, workspace);
        let status = Some(status(busy));
        Registration::write("bg", Some(job), session, name, status, inbox)
    }

    /// Registers this process as the interactive shell of the Session `session_id`, working in
    /// `workspace`, `busy` or idle, under the name its Workspace gives it, with its `inbox`.
    pub fn interactive(
        session_id: &str,
        workspace: &Path,
        busy: bool,
        inbox: Option<Inbox>,
    ) -> Option<Registration> {
        let name = derived_name(workspace, &random_hex(1).ok()?);
        let session = (session_id, workspace);
        let status = Some(status(busy));
        Registration::write("interactive", None, session, &name, status, inbox)
    }

    fn write(
        kind: &str,
        job: Option<&str>,
        (session_id, workspace): (&str, &Path),
        name: &str,
        status: Option<&str>,
        inbox: Option<Inbox>,
    ) -> Option<Registration> {
        let pid = std::process::id();
        let path = super::profile::data_dir()?
            .join("sessions")
            .join(format!("{pid}.json"));
        let mut record = serde_json::json!({
            "pid": pid,
            "procStart": process::started(pid),
            "sessionId": session_id,
            "cwd": workspace.to_string_lossy(),
            "startedAt": process::now_ms(),
            "peerProtocol": peer::PROTOCOL,
            "peerFeatures": peer::FEATURES,
            "kind": kind,
            "entrypoint": "cli",
            "pidDomain": pid_domain(),
            "jobId": job,
            "name": name,
        });
        if let Some(status) = status {
            record["status"] = status.into();
        }
        if job.is_some() {
            // The worker starts the background Session without an attached Client.
            record["unwatched"] = true.into();
        } else {
            record.as_object_mut()?.remove("jobId");
        }
        if let Some(inbox) = &inbox {
            record["messagingSocketPath"] = inbox.path().into();
            inbox.update(status == Some("busy"), session_id);
        }
        publish(&path, &record).ok()?;
        Some(Registration {
            path,
            name: Arc::new(Mutex::new(listed_name(&record))),
            record,
            inbox,
        })
    }

    /// Publishes the name the Session has been given for itself.
    pub fn rename(&mut self, name: &str) {
        let mut next = self.record.clone();
        next["name"] = name.into();
        next["nameSource"] = "auto".into();
        if publish(&self.path, &next).is_ok() {
            *self.name.lock().unwrap_or_else(PoisonError::into_inner) = listed_name(&next);
            self.record = next;
        }
    }

    /// The Session's inbox for local peers, when it has one.
    pub fn inbox(&self) -> Option<&Inbox> {
        self.inbox.as_ref()
    }

    /// The profile's other Sessions as this Session reaches them, with the name they list it
    /// under.
    pub fn peers(&self) -> LocalPeers {
        LocalPeers {
            own: (self.inbox.as_deref()).map(|inbox| (Arc::clone(&self.name), inbox.clone())),
        }
    }

    /// Records the folder the Session works in, when it moved to another: a listing shows it, so a
    /// background Session in a worktree is listed there
    /// (fixtures/background/bg-isolation-piped.json, `agentsIdle`).
    pub fn moved_to(&mut self, folder: &Path) {
        let folder = folder.to_string_lossy();
        if self.record["cwd"] == folder.as_ref() {
            return;
        }
        let mut next = self.record.clone();
        next["cwd"] = folder.as_ref().into();
        if publish(&self.path, &next).is_ok() {
            self.record = next;
        }
    }

    /// Records whether the Session is `busy`, or `asking` at its permission prompt, and which
    /// Session it is, when that changed. A Session that asks is `waiting`, for its permission
    /// prompt (fixtures/background/bg-worktree-permission.json, `waitingOnPermission`).
    pub fn update(&mut self, busy: bool, asking: bool, session_id: &str) {
        if let Some(inbox) = &self.inbox {
            inbox.update(busy, session_id);
        }
        let status = if asking { "waiting" } else { status(busy) };
        if self.record["status"] != status || self.record["sessionId"] != session_id {
            let mut next = self.record.clone();
            next["status"] = status.into();
            next["sessionId"] = session_id.into();
            if let Some(record) = next.as_object_mut() {
                match asking {
                    true => record.insert("waitingFor".into(), PERMISSION_PROMPT.into()),
                    false => record.remove("waitingFor"),
                };
            }
            // Keep the last published state so a failed transition is still due next frame.
            if publish(&self.path, &next).is_ok() {
                self.record = next;
            }
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        // The inbox answers the requests still waiting, then closes and removes its key.
        let _ = self.inbox.take();
        // A profile keeps no empty `sessions` folder: one another process still uses is not
        // empty, and is left.
        if let Some(folder) = self.path.parent() {
            let _ = fs::remove_dir(folder);
        }
    }
}

/// Writes a registration, again when another process removed its emptied folder meanwhile.
fn publish(path: &Path, record: &Value) -> io::Result<()> {
    write_json(path, record).or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => write_json(path, record),
        _ => Err(error),
    })
}

/// The name an interactive Session registers under (chunk-48dbct1s.js `kd` and `WPi`): the first
/// four words of its Workspace's folder name, lowercase, each run of other characters than
/// letters and digits a dash, cut at 40 characters and trimmed of dashes, or `ryuzi` when
/// nothing is left; then a dash and `suffix`.
fn derived_name(workspace: &Path, suffix: &str) -> String {
    let folder = workspace.file_name().unwrap_or_default().to_string_lossy();
    let words = folder
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    let mut slug = String::new();
    for c in words.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => slug.push(c),
            _ if !slug.ends_with('-') => slug.push('-'),
            _ => {}
        }
    }
    let slug: String = slug.chars().take(40).collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "ryuzi" } else { slug };
    format!("{slug}-{suffix}")
}

fn status(busy: bool) -> &'static str {
    if busy {
        "busy"
    } else {
        "idle"
    }
}

/// The fault a test asks the service for, in builds made for tests only.
#[cfg(feature = "testing")]
fn fault(name: &str) -> bool {
    std::env::var("RYUZI_TEST_DAEMON_FAULT").as_deref() == Ok(name)
}

#[cfg(not(feature = "testing"))]
fn fault(_: &str) -> bool {
    false
}

#[cfg(not(windows))]
mod elsewhere {
    use super::{Accepted, Failure, Profile};
    use crate::domain::background::Launch;
    use serde_json::Value;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// No inbox for local peers is served on this platform yet.
    pub struct Inbox;

    impl std::ops::Deref for Inbox {
        type Target = InboxHandle;

        fn deref(&self) -> &InboxHandle {
            &InboxHandle
        }
    }

    /// No inbox is bound here, so nothing arrives and nothing waits.
    #[derive(Clone)]
    pub struct InboxHandle;

    impl InboxHandle {
        pub fn path(&self) -> &str {
            ""
        }
        pub fn update(&self, _: bool, _: &str) {}
        pub fn take_deliveries(&self) -> Vec<crate::domain::peer::Delivery> {
            Vec::new()
        }
        pub fn take_reply(&self) -> Option<String> {
            None
        }
        pub fn take_notices(&self) -> Vec<crate::domain::peer::IdleNotice> {
            Vec::new()
        }
        pub fn expect_idle(&self, _: &str, _: &str, _: &str) -> Result<(), &'static str> {
            Err("inbox")
        }
        pub fn forget_idle(&self, _: &str) {}
        pub fn expect_receipt(&self, _: &str, _: &str, _: &str) -> bool {
            false
        }
        pub fn forget_receipt(&self, _: &str) {}
        pub fn take_receipts(&self) -> Vec<crate::domain::peer::receipt::Told> {
            Vec::new()
        }
        pub fn tell(
            &self,
            _: &crate::domain::peer::Delivery,
            _: crate::domain::peer::receipt::Status,
        ) {
        }
        pub fn dropped(
            &self,
            _: &crate::domain::peer::Delivery,
            _: crate::domain::peer::guard::DropReason,
        ) {
        }
        pub fn hop(&self) -> String {
            String::new()
        }
        pub fn set_waiting(&self, _: bool) {}
        pub fn set_class(&self, _: crate::domain::cross_session::Class) {}
        pub fn on_arrival(&self, _: impl Fn() + Send + 'static) {}
        pub fn follow_setting(
            &self,
            _: impl Fn() -> crate::domain::cross_session::Setting + Send + 'static,
        ) {
        }
        pub fn inbound(&self) -> Option<crate::domain::cross_session::Inbound> {
            None
        }
    }

    impl Inbox {
        pub fn bind(_: Option<&str>) -> Result<Option<Inbox>, String> {
            Ok(None)
        }
    }

    pub fn send(_: &Path, _: &str, _: &Value) -> Result<(), crate::domain::peer::Unsent> {
        Err(crate::domain::peer::Unsent::Other(
            "no inbox for local peers on this platform".into(),
        ))
    }

    pub fn give(
        sessions: &Path,
        path: &str,
        frame: &Value,
    ) -> Result<bool, crate::domain::peer::Unsent> {
        send(sessions, path, frame).map(|()| false)
    }

    pub fn pid_domain() -> String {
        format!("{}:{}", std::env::consts::OS, super::process::host_name())
    }

    pub fn running(_: &Profile) -> bool {
        false
    }

    pub fn held(_: &Profile) -> Option<BTreeSet<String>> {
        None
    }

    pub fn kill(_: &Profile, _: &str) -> Option<Value> {
        None
    }

    pub fn respawn(_: &Profile, _: &str) -> Result<(), super::Unrestarted> {
        Err(super::Unrestarted::Unavailable)
    }

    pub fn start(_: &Profile, _: &Path, _: &str) -> Result<(), Failure> {
        Err(Failure::Unsupported)
    }

    pub fn dispatch(_: &Profile, _: &Launch) -> Result<Accepted, Failure> {
        Err(Failure::Unsupported)
    }

    impl Accepted {
        pub fn leave(self, _: &super::Carried) {}
    }

    pub fn supervise(_: &str, _: &str) -> u8 {
        1
    }

    pub fn screen(_: &Profile, _: &str) -> Result<String, String> {
        Err("background sessions are not available on this platform".into())
    }

    pub fn host(_: &str, _: u16, _: u16, _: &[String]) -> u8 {
        1
    }

    pub fn attach(_: &Profile, _: &str, _: bool) -> super::Attached {
        super::Attached::Failed("background sessions are not available on this platform".into())
    }

    pub fn wake(_: &Profile, _: &str) -> Result<(), super::Wake> {
        Err(super::Wake::Unavailable)
    }

    pub fn leave(_: &Profile, _: &str) -> Result<(), String> {
        Err("background sessions are not available on this platform".into())
    }

    pub fn stop_from_session(_: &Profile, _: &str) -> Result<(), String> {
        Err("background sessions are not available on this platform".into())
    }
}

#[cfg(not(windows))]
pub use elsewhere::{
    attach, dispatch, host, leave, pid_domain, respawn, running, screen, send, start,
    stop_from_session, supervise, wake, Inbox, InboxHandle,
};
#[cfg(not(windows))]
use elsewhere::{give, held, kill};

#[cfg(test)]
mod tests {
    use super::*;

    /// A failed publication must not leave a waiting Session listed as busy for the rest
    /// of the prompt. The next frame still has the same permission question.
    #[test]
    fn a_waiting_registration_survives_a_failed_publication() {
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("waiting-registration");
        let path = scratch.0.join("session.json");
        let record = serde_json::json!({"sessionId": "same", "status": "busy"});
        publish(&path, &record).unwrap();
        let mut registration = Registration {
            path: path.clone(),
            record,
            inbox: None,
            name: Arc::default(),
        };
        let stage = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir(&stage).unwrap();
        registration.update(true, true, "same");
        let read = || read_record(&path, REGISTRATION_LIMIT).unwrap();
        assert_eq!(read()["status"], "busy");
        fs::remove_dir(stage).unwrap();
        registration.update(true, true, "same");
        assert_eq!(read()["status"], "waiting");
        assert_eq!(read()["waitingFor"], "permission prompt");
        registration.update(false, false, "same");
        assert_eq!(read()["status"], "idle");
        assert!(read().get("waitingFor").is_none());
    }

    fn keys(control: &str) -> Keys {
        Keys {
            nonce: String::new(),
            control: control.into(),
        }
    }

    /// Only the user may read what a shell handed over, and a record that another program changed,
    /// or that is another job's, grants nothing.
    #[cfg(windows)]
    #[test]
    fn what_a_shell_handed_over_is_private_and_sealed() {
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("carried");
        let profile = Profile::at(&scratch.0);
        let carried = Carried {
            folders: vec!["D:\\notes".into()],
            tasks: vec![serde_json::json!({"id": "1", "order": 1.5})],
            ..Default::default()
        };
        let [file, other] = ["0c12c12c", "1c12c12c"].map(|job| {
            fs::create_dir_all(profile.job(job)).unwrap();
            profile.job(job).join(CARRIED)
        });
        let read = |job: &str| super::carried(&profile, job);
        assert_eq!(read("0c12c12c"), None);
        for carried in [&carried, &Carried::default(), &carried] {
            keep_carried(&profile, "0c12c12c", carried).unwrap();
            private::check_private(&fs::File::open(&file).unwrap());
            assert_eq!(read("0c12c12c").as_ref(), Some(carried));
        }
        let files = fs::read_dir(profile.job("0c12c12c")).unwrap();
        assert_eq!(files.count(), 1, "no staged file is left");
        fs::copy(&file, &other).unwrap();
        assert_eq!(read("1c12c12c"), None);
        let written = fs::read_to_string(&file).unwrap();
        fs::write(&file, written.replace("notes", "all")).unwrap();
        assert_eq!(read("0c12c12c"), None);
    }

    /// A changed permission mode is the Session's own word only with the seal of this profile for
    /// this Session and this mode.
    #[test]
    fn a_changed_mode_carries_its_sessions_seal() {
        let ours = keys("a1");
        let flags = ["--model", "m", "--permission-mode", "plan"];
        let mut job = serde_json::json!({"sessionId": "own", "respawnFlags": flags});
        assert!(!ours.changed_mode(&job));
        for (seal, taken) in [
            (ours.seal("own", "plan"), true),
            (ours.seal("own", "acceptEdits"), false),
            (ours.seal("another", "plan"), false),
            (keys("b2").seal("own", "plan"), false),
        ] {
            job["modeSeal"] = seal.into();
            assert_eq!(ours.changed_mode(&job), taken, "{job}");
        }
    }

    /// A job goes on in its Session's own conversation, or in another that carries the seal of
    /// this profile for this Session.
    #[test]
    fn a_job_goes_on_in_its_own_or_a_sealed_conversation() {
        let ours = keys("a1");
        let mut job = serde_json::json!({"sessionId": "own", "resumeSessionId": "own"});
        assert_eq!(ours.conversation(&job), Some("own"));
        job["resumeSessionId"] = "next".into();
        assert_eq!(ours.conversation(&job), None);
        for (seal, taken) in [
            (ours.seal("own", "next"), Some("next")),
            (ours.seal("own", "another"), None),
            (ours.seal("another", "next"), None),
            (keys("b2").seal("own", "next"), None),
        ] {
            job["resumeSeal"] = seal.into();
            assert_eq!(ours.conversation(&job), taken, "{job}");
        }
    }

    /// The Session's process and the service replace a job's record while the other has it open: a
    /// reader keeps the record it opened, and the next one has the new record.
    #[test]
    fn a_record_is_replaced_while_a_reader_has_it_open() {
        use crate::adapters::output::profile::tests::Scratch;
        use std::io::Read;
        let scratch = Scratch::new("open-record");
        let path = scratch.0.join("state.json");
        let record = |state: &str| serde_json::json!({"state": state});
        write_json(&path, &record("working")).unwrap();
        let mut reader = fs::File::open(&path).unwrap();
        write_json(&path, &record("done")).unwrap();
        let mut opened = String::new();
        reader.read_to_string(&mut opened).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&opened).unwrap(),
            record("working")
        );
        assert_eq!(read_record(&path, 1024), Some(record("done")));
    }

    /// chunk-48dbct1s.js `kd` and `WPi`: the folder name's first four words as a slug of at most
    /// 40 characters, or the product's name, then the suffix.
    #[test]
    fn an_interactive_session_is_named_after_its_workspace_folder() {
        let name = |folder: &str| derived_name(&Path::new(r"D:\work").join(folder), "3f");
        assert_eq!(name("workspace"), "workspace-3f");
        assert_eq!(
            name("My  Project_v2 (copy) one two"),
            "my-project-v2-copy-one-3f"
        );
        assert_eq!(name("--Ünïcode--"), "n-code-3f");
        assert_eq!(name("___"), "ryuzi-3f");
        assert_eq!(name(&"a".repeat(50)), format!("{}-3f", "a".repeat(40)));
    }

    /// chunk-cappy2yf.js `v`, `Qja` and `pe`: the peers are the live registrations of other
    /// processes that name an inbox, neither spare nor parked; a registration whose process
    /// ended, or whose id names a process started at another time, routes nothing.
    #[cfg(windows)]
    #[test]
    fn the_peers_are_the_other_live_sessions_with_an_inbox() {
        use crate::adapters::output::profile::tests::Scratch;
        use std::process::{Command, Stdio};
        let scratch = Scratch::new("peers");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let sessions = profile.sessions();
        fs::create_dir_all(&sessions).unwrap();
        // Child::wait closes the piped stdin, ending set /p even on an assertion failure.
        struct Waiting(std::process::Child);
        impl Drop for Waiting {
            fn drop(&mut self) {
                let _ = self.0.wait();
            }
        }
        let other = Waiting(
            Command::new(r"C:\Windows\System32\cmd.exe")
                .args(["/d", "/c", "set /p x="])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut ended = Command::new(r"C:\Windows\System32\cmd.exe")
            .args(["/d", "/c", "exit"])
            .spawn()
            .unwrap();
        let gone = ended.id();
        ended.wait().unwrap();
        let pid = other.0.id();
        let started = process::started(pid).unwrap();
        let own = std::process::id();
        let write = |pid: u32, record: Value| {
            fs::write(sessions.join(format!("{pid}.json")), record.to_string()).unwrap();
        };
        let inbox = peer::default_path(&random_hex(16).unwrap());
        let _listener = pipe::Listener::bind(&inbox).unwrap();
        write(
            own,
            serde_json::json!({"messagingSocketPath": inbox, "kind": "interactive"}),
        );
        write(
            gone,
            serde_json::json!({"messagingSocketPath": inbox, "kind": "interactive"}),
        );
        let live = serde_json::json!({"procStart": started, "messagingSocketPath": inbox,
            "kind": "interactive", "name": "worker"});
        write(pid, live.clone());
        let found = peers(&profile);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0]["pid"].as_u64(), found[0]["name"].as_str()),
            (Some(pid.into()), Some("worker"))
        );
        assert!(!sessions.join(format!("{gone}.json")).exists());
        let mut variants = Vec::new();
        for (key, value) in [
            (
                "messagingSocketPath",
                Value::from(peer::default_path(&random_hex(16).unwrap())),
            ),
            ("procStart", Value::from(started + 1)),
            ("procStart", Value::from((started + 1).to_string())),
            ("procStartFt", Value::from((started + 1).to_string())),
            ("pidDomain", Value::from("win32:another-host")),
            ("messagingSocketPath", Value::from("")),
            // A live prefix before a NUL does not make the full name reachable.
            (
                "messagingSocketPath",
                Value::from(format!("{inbox}\0extra")),
            ),
            ("parkedJobId", Value::from("abcd1234")),
            ("spare", Value::from(true)),
        ] {
            let mut record = live.clone();
            record[key] = value;
            variants.push(record);
        }
        let mut without = live.clone();
        without
            .as_object_mut()
            .unwrap()
            .remove("messagingSocketPath");
        variants.push(without);
        for record in variants {
            write(pid, record.clone());
            assert!(peers(&profile).is_empty(), "{record}");
        }
        drop(other);
        assert!(process::gone(pid));
    }

    /// A Session knows itself by the name its peers list it under: a background Session's
    /// registration holds its whole prompt (chunk-z91079e9.js `J9o` and `R0e`).
    #[cfg(windows)]
    #[test]
    fn a_session_names_itself_as_its_peers_list_it() {
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("own-name");
        let sessions = scratch.0.join("sessions");
        let record = serde_json::json!({
            "name": "Read @src/x\nand  fix it", "cwd": r"C:\w", "messagingSocketPath": "p",
        });
        let mut registration = Registration {
            path: sessions.join("1.json"),
            name: Arc::new(Mutex::new(listed_name(&record))),
            record,
            inbox: Inbox::bind_in(&sessions, None).unwrap(),
        };
        let own = registration.peers().own().unwrap();
        assert_eq!(own.name, "Read (at)src/x and fix it");
        let listed = peer_session(&registration.record).unwrap();
        assert_eq!(listed.name, own.name);
        // So it does once it is renamed, also for who took its peers before.
        let peers = registration.peers();
        registration.rename("greeting reply probe");
        assert_eq!(peers.own().unwrap().name, "greeting reply probe");
    }

    /// A listed kind and folder are one of the known kinds and plain text (chunk-xpddsh3c.js
    /// `Sec`, chunk-wyfs82a7.js `P`).
    #[test]
    fn a_registrations_odd_fields_do_not_reach_a_listing() {
        let record = |kind: &str| {
            serde_json::json!({"name": "a", "kind": kind, "cwd": "C:\\w\u{1b}[2J\nx",
                "messagingSocketPath": "p"})
        };
        let listed = peer_session(&record("bg")).unwrap();
        assert_eq!(listed.kind.as_deref(), Some("bg"));
        assert_eq!(listed.cwd, "C:\\w[2J x");
        assert_eq!(peer_session(&record("other")).unwrap().kind, None);
    }

    #[cfg(windows)]
    #[test]
    fn a_peer_directory_lookup_leaves_another_hosts_registration_alone() {
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("peers-foreign");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        fs::create_dir_all(profile.sessions()).unwrap();
        let foreign = profile.sessions().join("0.json");
        fs::write(&foreign, r#"{"pidDomain":"win32:another-host"}"#).unwrap();
        assert!(peers(&profile).is_empty());
        assert!(foreign.exists(), "removed another host's registration");
    }
}
