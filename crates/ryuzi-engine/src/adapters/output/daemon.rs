//! The background service of a profile (ADR 0089): its files in the profile, its lock, the
//! Client's side of a launch, the service's loop and the worker it starts for each Session.
//! The service is built for Windows; elsewhere a launch is refused.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod console;
#[cfg(windows)]
mod detached;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod private;
#[cfg(windows)]
mod terminal;
#[cfg(windows)]
mod windows;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use super::{files, history, process};

#[cfg(windows)]
pub use windows::{dispatch, host, running, start, supervise};

/// Ticket 17 removes this hold when the service can be stopped and exit when idle.
pub const ENABLED: bool = cfg!(feature = "testing");

/// Whether this platform has the background service.
pub const SUPPORTED: bool = cfg!(windows);

/// How long a Client waits for a service it started to answer.
pub const COLD_WAIT: Duration = Duration::from_secs(30);
/// How long a Client waits for the service to acknowledge a launch.
pub const ACKNOWLEDGEMENT_WAIT: Duration = Duration::from_secs(6);
/// How long the service waits for a new worker to register.
const REGISTRATION_WAIT: Duration = Duration::from_secs(5);
/// The variable through which a worker tells the Session's process the short id of its job.
pub const JOB_VARIABLE: &str = "RYUZI_BACKGROUND_JOB";

/// The background files of one profile.
pub struct Profile {
    root: PathBuf,
}

impl Profile {
    /// The current profile: `RYUZI_CONFIG_DIR`, or `.ryuzi` in the home folder.
    pub fn current() -> Option<Profile> {
        Some(Profile {
            root: super::profile::data_dir()?,
        })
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

/// A launch the service acknowledged: the process id of the Session's worker.
pub struct Accepted {
    pub worker: u32,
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

/// A background Session's own registration, `sessions/<pid>.json` in the profile: written by the
/// Session's process when its shell opens, rewritten when the Session turns busy or idle, and
/// removed when the process ends on its own (ADR 0089). A process that is ended from outside
/// leaves it behind.
pub struct Registration {
    path: PathBuf,
    record: Value,
}

impl Registration {
    /// Registers this process as the Session `session_id` of the job `job`, working in
    /// `workspace` under `name`, `busy` or idle.
    pub fn start(
        job: &str,
        session_id: &str,
        workspace: &Path,
        name: &str,
        busy: bool,
    ) -> Option<Registration> {
        let pid = std::process::id();
        let path = super::profile::data_dir()?
            .join("sessions")
            .join(format!("{pid}.json"));
        let record = serde_json::json!({
            "pid": pid,
            "sessionId": session_id,
            "cwd": workspace.to_string_lossy(),
            "startedAt": process::now_ms(),
            "kind": "bg",
            "jobId": job,
            "name": name,
            "status": status(busy),
        });
        write_json(&path, &record).ok()?;
        Some(Registration { path, record })
    }

    /// Records whether the Session is `busy`, when that changed.
    pub fn update(&mut self, busy: bool) {
        if self.record["status"] != status(busy) {
            self.record["status"] = status(busy).into();
            let _ = write_json(&self.path, &self.record);
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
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
    use std::path::Path;

    pub fn running(_: &Profile) -> bool {
        false
    }

    pub fn start(_: &Profile, _: &Path, _: &str) -> Result<(), Failure> {
        Err(Failure::Unsupported)
    }

    pub fn dispatch(_: &Profile, _: &Launch) -> Result<Accepted, Failure> {
        Err(Failure::Unsupported)
    }

    pub fn supervise(_: &str, _: &str) -> u8 {
        1
    }

    pub fn host(_: &str, _: u16, _: u16, _: &[String]) -> u8 {
        1
    }
}

#[cfg(not(windows))]
pub use elsewhere::{dispatch, host, running, start, supervise};
