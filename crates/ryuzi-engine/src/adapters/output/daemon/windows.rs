//! The background service on Windows: the Client's start and launch, the service's loop over its
//! control pipe, and the worker it starts for each Session and again after a crash (ADR 0089).

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, File};
use std::io::{self, Seek, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::pipe::{self, Connection, Listener};
use super::terminal::{Frames, Terminal, INPUT, RESIZE};
use super::{
    fault, keep_carried, read_record, write_json, Accepted, Failure, Holder, Keys, Log, Profile,
    Unrestarted, ACKNOWLEDGEMENT_WAIT, COLD_WAIT, JOB_VARIABLE, REGISTRATION_LIMIT,
    REGISTRATION_WAIT,
};
use crate::adapters::output::{journal, process};
use crate::application::session::is_uuid;
use crate::domain::background::{self, After, Carried, Ended, Ending, Launch, Respawn, Restarting};
use crate::identity::VERSION;

/// A worker has no console of its own and so no window: the pseudo-console it makes is the only
/// one beneath it.
const DETACHED_PROCESS: u32 = 0x0000_0008;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const ERROR_SHARING_VIOLATION: i32 = 32;
/// How long either end waits for the other's line on a control connection.
const LINE_WAIT: Duration = Duration::from_secs(5);
/// How long the service waits until a shell has left the Session it hands over: the shell gives its
/// Turn five seconds to stop, its commands five more, and the runs of its sub-agents three to end.
const LEAVING_WAIT: Duration = Duration::from_secs(15);
/// A request for a Session the service no longer holds (chunk-1wrt1neb.js, `ENOJOB`).
const ENDED: &str = "session not found — it may have already ended";
/// A launch that is longer than the service reads.
const TOO_LARGE: &str = "what goes along with it is larger than the background service takes";
/// A job whose record names another Session than its conversation or its worker (ADR 0089).
const OTHER_SESSION: &str = "the job and its conversation name different Sessions";
/// How long the service stays without a Session once it has had one (chunk-ff125bag.js `Gt`).
const IDLE_GRACE: Duration = Duration::from_secs(5);
/// How long it stays without a Session when it never had one (chunk-ff125bag.js `Hr`).
const STARTUP_IDLE_GRACE: Duration = Duration::from_secs(50);
/// How long a stopped worker may take to end before the service ends it.
const KILL_WAIT: Duration = Duration::from_secs(2);
/// What a crashed Session's screen says of its restart (logs-piped.json
/// `expected.afterSessionProcessDied`, row 48); the delay is [`background::RESTART_DELAY`].
const RESTARTING: &str =
    "restarting this session in 10 seconds — anything typed before then is lost";
/// Why a crashed Session whose program is no longer there is given up (chunk-dmyq58fg.js
/// `doSpawn`, the `ENOENT` branch).
const UPDATING: &str = "Ryuzi is updating — run your command again to use the new version";

/// Whether the profile's service runs: the lock names a live process, and that process answers a
/// ping on the profile's control pipe.
pub fn running(profile: &Profile) -> bool {
    let Some(holder) = Holder::read(profile).filter(Holder::alive) else {
        return false;
    };
    let Ok(keys) = Keys::load(profile) else {
        return false;
    };
    let answer = request(&keys, &holder, json!({"proto": 1, "op": "ping"}), LINE_WAIT);
    answer.is_ok_and(|answer| {
        answer["ok"] == true && answer["op"] == "ping" && answer["pid"] == holder.pid
    })
}

/// Sends `message` with the control key on the profile's control pipe and returns the answer,
/// read within `wait`.
fn request(keys: &Keys, holder: &Holder, message: Value, wait: Duration) -> io::Result<Value> {
    ask(keys, holder, message, wait).map(|(answer, _)| answer)
}

/// [`request`], with the connection it was answered on, still open.
fn ask(
    keys: &Keys,
    holder: &Holder,
    mut message: Value,
    wait: Duration,
) -> io::Result<(Value, Connection)> {
    let mut connection = Connection::connect(&keys.pipe("control"), Instant::now() + LINE_WAIT)?;
    connection.verify(holder)?;
    message["auth"] = keys.control.clone().into();
    connection.send(&message)?;
    let line = connection.receive(Instant::now() + wait)?;
    let answer = serde_json::from_str(&line).map_err(io::Error::other)?;
    Ok((answer, connection))
}

/// Starts the profile's service of `origin` for a Client in `workspace` and waits until a service
/// of the profile answers. A service that loses the lock to another exits with status 0, and the
/// Client then waits for the winner.
pub fn start(profile: &Profile, workspace: &Path, origin: &str) -> Result<(), Failure> {
    #[cfg(feature = "testing")]
    let _sentinel = if fault("handle") {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(profile.root.join("client-only"))
            .map_err(Failure::Start)?;
        // SAFETY: the test owns this open file and keeps it until the Client returns.
        if unsafe {
            SetHandleInformation(
                file.as_raw_handle(),
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            )
        } == 0
        {
            return Err(Failure::Start(io::Error::last_os_error()));
        }
        Some(file)
    } else {
        None
    };
    Keys::load(profile).map_err(Failure::Start)?;
    let spawned_by = json!({
        "label": "ryuzi --bg",
        "cwd": workspace.to_string_lossy(),
        "pid": std::process::id(),
    });
    let program = env::current_exe().map_err(Failure::Start)?;
    let home = crate::adapters::output::profile::home_dir();
    let service = super::detached::Supervisor::start(
        &program,
        home.as_deref().unwrap_or(workspace),
        origin,
        &spawned_by.to_string(),
    )
    .map_err(Failure::Start)?;
    let deadline = Instant::now() + COLD_WAIT;
    let mut lost = false;
    loop {
        if running(profile) {
            return Ok(());
        }
        if !lost {
            if let Some(code) = service.exit_code().map_err(Failure::Start)? {
                match code {
                    0 => lost = true,
                    code => return Err(Failure::Exited(Some(code))),
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(Failure::NoAnswer);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Hands `launch` to the profile's service and waits for its acknowledgement.
pub fn dispatch(profile: &Profile, launch: &Launch) -> Result<Accepted, Failure> {
    let holder = Holder::read(profile)
        .ok_or_else(|| Failure::Unreachable(io::Error::other("no service lock")))?;
    let keys = Keys::load(profile).map_err(Failure::Unreachable)?;
    let message = json!({"proto": 1, "op": "dispatch", "d": launch.to_json()});
    let (answer, connection) = match ask(&keys, &holder, message, ACKNOWLEDGEMENT_WAIT) {
        Ok(answered) => answered,
        Err(error) if error.kind() == io::ErrorKind::TimedOut => {
            return Err(Failure::NoAcknowledgement)
        }
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            return Err(Failure::Refused(TOO_LARGE.into()))
        }
        Err(error) => return Err(Failure::Unreachable(error)),
    };
    // Model a Client descheduled after closing the pipe but before printing its block.
    #[cfg(feature = "testing")]
    if fault("slow-client") {
        thread::sleep(Duration::from_secs(2));
    }
    let worker = accepted(launch, &answer)?;
    Ok(Accepted {
        worker,
        held: connection,
    })
}

impl Accepted {
    /// Lets the Session start that this shell handed over and has left, with `carried`, what goes
    /// along with it now. Where that does not reach the service, what the launch said goes along.
    pub fn leave(mut self, carried: &Carried) {
        let left = format!("{}\n", json!({"carried": carried.to_json()}));
        let deadline = Instant::now() + LINE_WAIT;
        let _ = (self.held).write_while(left.as_bytes(), || Instant::now() < deadline);
    }
}

/// The process id of the worker of `launch`, when `answer` acknowledges it.
fn accepted(launch: &Launch, answer: &Value) -> Result<u32, Failure> {
    let worker = answer["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());
    match worker {
        Some(worker)
            if worker != 0
                && answer["ok"] == true
                && answer["op"] == "dispatch"
                && answer["short"] == launch.short()
                && answer["sessionId"] == launch.session_id =>
        {
            Ok(worker)
        }
        _ => Err(Failure::Refused(
            answer["error"]
                .as_str()
                .unwrap_or("the background service refused it")
                .to_owned(),
        )),
    }
}

/// The jobs the profile's service holds a worker for, or `None` when no service answers.
pub fn held(profile: &Profile) -> Option<BTreeSet<String>> {
    let holder = Holder::read(profile).filter(Holder::alive)?;
    let keys = Keys::load(profile).ok()?;
    let answer = request(&keys, &holder, json!({"proto": 1, "op": "list"}), LINE_WAIT).ok()?;
    if answer["ok"] != true || answer["op"] != "list" {
        return None;
    }
    let jobs = answer["jobs"].as_array()?;
    Some(
        (jobs.iter())
            .filter_map(|job| job["short"].as_str().map(str::to_owned))
            .collect(),
    )
}

/// The answer of the profile's service to stopping the Session of `short`, or `None` when no
/// service answers.
pub fn kill(profile: &Profile, short: &str) -> Option<Value> {
    let holder = Holder::read(profile).filter(Holder::alive)?;
    let keys = Keys::load(profile).ok()?;
    let message = json!({"proto": 1, "op": "kill", "short": short});
    request(&keys, &holder, message, LINE_WAIT).ok()
}

/// Has the profile's service start the Session `short` again, or says why it did not.
pub fn respawn(profile: &Profile, short: &str) -> Result<(), Unrestarted> {
    let holder = Holder::read(profile)
        .filter(Holder::alive)
        .ok_or(Unrestarted::Unavailable)?;
    let keys = Keys::load(profile).map_err(|error| Unrestarted::Refused(error.to_string()))?;
    let message = json!({"proto": 1, "op": "respawn", "short": short});
    // The service waits for the old process to end and the new worker to register.
    let answer =
        request(&keys, &holder, message, COLD_WAIT).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Unrestarted::Unavailable,
            _ => Unrestarted::Refused(error.to_string()),
        })?;
    if answer["ok"] == true && answer["op"] == "respawn" {
        return Ok(());
    }
    Err(match answer["code"].as_str() {
        Some("EKILL") => Unrestarted::Unconfirmed,
        Some("EEXITING") => Unrestarted::Unavailable,
        _ => Unrestarted::Refused(
            answer["error"]
                .as_str()
                .unwrap_or("the background service refused it")
                .to_owned(),
        ),
    })
}

/// `message` to the profile's service about one of its Sessions: `Ok` once it is done, or why it
/// is not.
fn tell(profile: &Profile, message: Value) -> Result<(), String> {
    let holder = Holder::read(profile)
        .filter(Holder::alive)
        .ok_or("the background service is unavailable")?;
    let keys = Keys::load(profile).map_err(|error| error.to_string())?;
    let op = message["op"].clone();
    let answer = request(&keys, &holder, message, LINE_WAIT).map_err(|error| error.to_string())?;
    if answer["ok"] == true && answer["op"] == op {
        return Ok(());
    }
    let reason = answer["error"].as_str();
    Err(reason
        .unwrap_or("the background service refused it")
        .to_owned())
}

/// Sends the Client attached to the Session `short` to the agent view, as that Session asks with
/// `/background`.
pub fn leave(profile: &Profile, short: &str) -> Result<(), String> {
    tell(profile, json!({"proto": 1, "op": "leave", "short": short}))
}

/// Stops the Session `short` as that Session asks with `/stop`. The service ends the asking
/// process, so its `Ok` may never be read.
pub fn stop_from_session(profile: &Profile, short: &str) -> Result<(), String> {
    let message = json!({"proto": 1, "op": "kill", "short": short, "from": "session"});
    tell(profile, message)
}

/// The replay of the screen of the Session `short`, from the profile's service, or why there is
/// none. For a service that does not run these are the reference's words, its pipe's nonce
/// printed as `*` (logs-piped.json, `expected.afterStop.serviceExited`).
pub fn screen(profile: &Profile, short: &str) -> Result<String, String> {
    const NO_SERVICE: &str = r"connect ENOENT \\.\pipe\ryuzi-daemon-*-control";
    let holder = Holder::read(profile)
        .filter(Holder::alive)
        .ok_or(NO_SERVICE)?;
    let keys = Keys::load(profile).map_err(|error| error.to_string())?;
    let message = json!({"proto": 1, "op": "screen", "short": short});
    let answer =
        request(&keys, &holder, message, LINE_WAIT).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => NO_SERVICE.to_owned(),
            _ => error.to_string(),
        })?;
    match answer["replay"].as_str().filter(|_| answer["ok"] == true) {
        Some(replay) => Ok(replay.to_owned()),
        None => Err(answer["error"]
            .as_str()
            .unwrap_or("the background service refused it")
            .to_owned()),
    }
}

/// `daemon run`: the profile's service. It takes the lock, or exits with status 0 when another
/// service holds it, then serves its control pipe until it has been without a Session for a
/// while: five seconds once it had one, and fifty when it never had one (chunk-ff125bag.js).
/// Status 1 means it could not start.
pub fn supervise(origin: &str, spawned_by: &str) -> u8 {
    let Some(profile) = Profile::current() else {
        return 1;
    };
    let pid = std::process::id();
    let log = Log(profile.log());
    if fault("service") {
        return 1;
    }
    let lock = match hold(&profile.lock()) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            log.line(&format!(
                "service {pid} found daemon.lock held by another service; exiting"
            ));
            return 0;
        }
        Err(error) => {
            log.line(&format!(
                "service {pid} could not open daemon.lock: {error}"
            ));
            return 1;
        }
    };
    let keys = match Keys::load(&profile) {
        Ok(keys) => keys,
        Err(error) => {
            log.line(&format!("service {pid} could not read its keys: {error}"));
            return 1;
        }
    };
    let mut listener = match Listener::bind(&keys.pipe("control")) {
        Ok(listener) => listener,
        Err(error) => {
            log.line(&format!(
                "service {pid} could not open its control pipe: {error}"
            ));
            return 1;
        }
    };
    let started = process::started(pid).unwrap_or_default();
    let record = json!({
        "pid": pid,
        "version": VERSION,
        "jsonPath": profile.status().to_string_lossy(),
        "logPath": profile.log().to_string_lossy(),
        "startedAt": process::now_ms(),
        "origin": origin,
        "spawnedBy": serde_json::from_str::<Value>(spawned_by).unwrap_or(Value::Null),
        "procStartFt": started,
    });
    if let Err(error) = write_lock(&lock, &record) {
        log.line(&format!(
            "service {pid} could not write daemon.lock: {error}"
        ));
        return 1;
    }
    let service = Arc::new(Service::new(profile, keys, pid, started, log, Some(lock)));
    if let Err(error) = service.write_registrations(&service.workers()) {
        service
            .log
            .line(&format!("could not initialize registrations: {error}"));
        return 1;
    }
    service
        .log
        .line(&format!("service {pid} started (origin={origin})"));
    thread::spawn({
        let service = Arc::clone(&service);
        move || service.idle()
    });
    loop {
        match listener.accept() {
            Ok(connection) => {
                let service = Arc::clone(&service);
                thread::spawn(move || service.serve(connection));
            }
            Err(error) => {
                service.log.line(&format!("control pipe: {error}"));
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    // The lock is held as long as the loop runs, which is the life of the process.
}

/// Opens `path` as the service's lock: for writing, with other processes allowed only to read it.
/// `None` when another process holds it so.
fn hold(path: &Path) -> io::Result<Option<File>> {
    match super::private::open(path, FILE_SHARE_READ) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => Ok(None),
        Err(error) => Err(error),
    }
}

fn write_lock(mut lock: &File, record: &Value) -> io::Result<()> {
    lock.set_len(0)?;
    lock.rewind()?;
    lock.write_all(format!("{record}\n").as_bytes())?;
    lock.sync_all()
}

/// Closes the held lock at `path` and removes it. A service that has taken it meanwhile holds it
/// open for itself alone, so the removal fails and its lock stays.
fn remove_lock(lock: File, path: &Path) -> io::Result<()> {
    drop(lock);
    fs::remove_file(path)
}

/// A Session's worker, registered with the service.
struct Worker {
    session_pid: u32,
    /// What the Session was started with, from which a replacement starts it again.
    launch: Launch,
    /// When a client asked the service to stop the Session, or a restart to end its process.
    killed: Option<Instant>,
    /// Whether that end is a restart's, which leaves the job as it is.
    restarting: bool,
    /// Whether the Session asked for that stop itself, with `/stop`.
    stopped_itself: bool,
    /// Its input, which the worker reads until the service closes it: `start` lets the
    /// Session's process run once the Client has the acknowledgement.
    input: Option<ChildStdin>,
    /// The Session's terminal: its output, input and size, and the Client attached to it.
    terminal: Arc<Terminal>,
    /// Its roster entry.
    entry: Value,
    /// When its process was started.
    spawned: Instant,
    /// Whether it crashed and its replacement is due, so that no process runs for the Session.
    pending: bool,
}

/// A worker just started, which holds its Session's process suspended.
struct Hosted {
    child: Child,
    /// Its terminal pipe.
    pipe: String,
    session_pid: u32,
    spawned: Instant,
}

/// Why a crashed Session got no replacement worker.
enum Unstarted {
    /// This one did not start, for the text's reason: another may.
    Now(String),
    /// None can, for the text's reason.
    Ever(String),
}

/// The entry of the Session of `short` while it is still the one whose screen is `terminal`: a
/// stop removes it, and a later wake makes another.
fn own<'a>(
    workers: &'a mut BTreeMap<String, Worker>,
    short: &str,
    terminal: &Arc<Terminal>,
) -> Option<&'a mut Worker> {
    (workers.get_mut(short)).filter(|worker| Arc::ptr_eq(&worker.terminal, terminal))
}

/// The Sessions, by their short ids, for which one thing is in progress, once for each time it is.
#[derive(Default)]
struct Marks(Mutex<Vec<String>>);

/// One Session's mark, taken off when it leaves its scope.
struct Mark<'a>(&'a Marks, String);

impl Marks {
    fn shorts(&self) -> MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn mark(&self, short: &str) -> Mark<'_> {
        self.shorts().push(short.to_owned());
        Mark(self, short.to_owned())
    }

    fn has(&self, short: &str) -> bool {
        self.shorts().iter().any(|marked| marked == short)
    }
}

impl Drop for Mark<'_> {
    fn drop(&mut self) {
        let mut shorts = self.0.shorts();
        if let Some(at) = shorts.iter().position(|marked| *marked == self.1) {
            shorts.swap_remove(at);
        }
    }
}

struct Service {
    profile: Profile,
    keys: Keys,
    pid: u32,
    started: u64,
    log: Log,
    workers: Mutex<BTreeMap<String, Worker>>,
    /// Wakes every Client waiting for a worker to leave the roster.
    unregistered: Condvar,
    /// The lock, removed when the service exits on its own.
    lock: Mutex<Option<File>>,
    /// What keeps the service: its launches and Sessions.
    activity: Mutex<Activity>,
    /// Signalled when the activity changes.
    changed: Condvar,
    /// When the service started, for its uptime.
    began: Instant,
    /// The number of the next Client that attaches.
    clients: AtomicU64,
    /// Held while a stopped Session is woken or a Session is restarted, so that each has one
    /// process.
    waking: Mutex<()>,
    /// The Sessions being woken or restarted, whose stop waits for their new worker.
    restarting: Marks,
    /// The crashed Sessions whose replacement worker is being started.
    replacing: Marks,
}

/// The service's launches and Sessions, which keep it running.
#[derive(Default)]
struct Activity {
    /// The launches in progress and the Sessions they started, until each Session settles.
    live: usize,
    /// Whether a Session has ever started.
    had_client: bool,
    /// When the last launch or Session left, even if the idle thread missed both wakes.
    idle_since: Option<Instant>,
    /// Whether the service is exiting, so it takes no further launch.
    exiting: bool,
}

/// One launch or Session counted in the service's activity while it lasts.
struct Live<'a>(&'a Service);

impl Drop for Live<'_> {
    fn drop(&mut self) {
        let mut activity = self.0.activity();
        activity.live -= 1;
        if activity.live == 0 {
            activity.idle_since = Some(Instant::now());
        }
        self.0.changed.notify_all();
    }
}

impl Service {
    fn new(
        profile: Profile,
        keys: Keys,
        pid: u32,
        started: u64,
        log: Log,
        lock: Option<File>,
    ) -> Service {
        Service {
            profile,
            keys,
            pid,
            started,
            log,
            workers: Mutex::new(BTreeMap::new()),
            unregistered: Condvar::new(),
            lock: Mutex::new(lock),
            activity: Mutex::new(Activity::default()),
            changed: Condvar::new(),
            began: Instant::now(),
            clients: AtomicU64::new(1),
            waking: Mutex::new(()),
            restarting: Marks::default(),
            replacing: Marks::default(),
        }
    }

    fn workers(&self) -> MutexGuard<'_, BTreeMap<String, Worker>> {
        self.workers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn activity(&self) -> MutexGuard<'_, Activity> {
        self.activity.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts a launch in the service's activity until the guard drops, unless it is exiting.
    fn live(&self) -> Option<Live<'_>> {
        let mut activity = self.activity();
        if activity.exiting {
            return None;
        }
        activity.live += 1;
        self.changed.notify_all();
        Some(Live(self))
    }

    /// Waits until the service has had no launch and no Session for its grace, then exits
    /// (chunk-ff125bag.js): the lock, the status and the pid files go, the roster and the jobs
    /// stay. Listings and other requests do not count.
    fn idle(&self) {
        let mut activity = self.activity();
        let grace = loop {
            if activity.live > 0 {
                activity = (self.changed.wait(activity)).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let grace = match activity.had_client {
                true => IDLE_GRACE,
                false => STARTUP_IDLE_GRACE,
            };
            let deadline = activity.idle_since.unwrap_or(self.began) + grace;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                activity.exiting = true;
                break grace;
            }
            activity = (self.changed.wait_timeout(activity, left))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            // Model an idle thread that doesn't run between the two notifications.
            #[cfg(feature = "testing")]
            if fault("slow-idle") {
                drop(activity);
                held_while(|| !self.profile.root.join("release").exists());
                activity = self.activity();
            }
        };
        drop(activity);
        self.log.line(&format!(
            "idle {}s with no clients — exiting",
            grace.as_secs()
        ));
        #[cfg(feature = "testing")]
        if fault("exiting") {
            held_while(|| !self.profile.root.join("release").exists());
        }
        let _ = fs::remove_file(self.profile.status());
        self.log.line(&format!(
            "shutting down (cause=idle_exit, uptime={}s, leases=0, live_workers=0)",
            self.began.elapsed().as_secs_f64().round()
        ));
        let lock = (self.lock.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(lock) = lock {
            if let Err(error) = remove_lock(lock, &self.profile.lock()) {
                self.log
                    .line(&format!("could not remove daemon.lock: {error}"));
            }
        }
        std::process::exit(0);
    }

    /// Answers one control connection.
    fn serve(&self, mut connection: Connection) {
        let Ok(line) = connection.receive(Instant::now() + LINE_WAIT) else {
            return;
        };
        let request: Value = serde_json::from_str(&line).unwrap_or_default();
        if request["proto"] != 1 {
            return refuse(&mut connection, "EPROTO", "unknown protocol");
        }
        if request["auth"].as_str() != Some(self.keys.control.as_str()) {
            return refuse(&mut connection, "EAUTH", "the control key does not match");
        }
        match request["op"].as_str() {
            Some("ping") => {
                let answer = json!({"ok": true, "op": "ping", "pid": self.pid, "version": VERSION});
                let _ = reply(&mut connection, &answer);
            }
            Some("dispatch") => self.dispatch(connection, &request["d"]),
            Some("resize") => self.resize(&mut connection, &request),
            Some("screen") => self.screen(&mut connection, &request),
            Some("attach") => self.attach(connection, &request),
            Some("wake") => self.wake(connection, &request),
            Some("respawn") => self.respawn(connection, &request),
            Some("list") => self.list(&mut connection),
            Some("kill") => self.kill(&mut connection, &request),
            Some("leave") => self.leave(&mut connection, &request),
            #[cfg(feature = "testing")]
            Some("terminal") => self.terminal(&mut connection, &request),
            _ => refuse(&mut connection, "EUNKNOWN", "unknown op"),
        }
    }

    /// Takes the launch `request`: its job, its worker and its registration, acknowledged once
    /// the Client has read the answer, and withdrawn when it has not.
    fn dispatch(&self, mut connection: Connection, request: &Value) {
        let Some(_live) = self.live() else {
            return refuse(
                &mut connection,
                "EEXITING",
                "the background service is shutting down",
            );
        };
        if fault("silent") {
            // Hold the request unanswered until the Client leaves.
            while connection
                .receive(Instant::now() + LINE_WAIT)
                .is_err_and(|error| error.kind() == io::ErrorKind::TimedOut)
            {}
            return;
        }
        let mut launch = match requested_launch(request) {
            Ok(launch) => launch,
            Err(error) => return refuse(&mut connection, "EPROTO", &error),
        };
        let short = launch.short().to_owned();
        let job = self.profile.job(&short);
        // A conversation that goes on takes its earlier job again (chunk-06334fgv.js `Pn`),
        // while no attaching Client wakes it and no other launch takes it.
        let goes_on = (launch.resumed.as_ref()).is_some_and(|resumed| !resumed.copy);
        let waking = goes_on.then(|| (self.waking.lock()).unwrap_or_else(PoisonError::into_inner));
        if goes_on && self.workers().contains_key(&short) {
            return refuse(&mut connection, "ETAKEN", "its session is already running");
        }
        let earlier = goes_on
            .then(|| self.profile.job_record(&short))
            .flatten()
            .filter(|record| record["sessionId"] == launch.session_id);
        if let Some(record) = &earlier {
            // It goes on where its job ran, which must still be trusted (ADR 0089). The options
            // it may start anew with are those its job keeps, not the request's.
            launch.created_at = record["createdAt"].as_u64().unwrap_or_default();
            launch.workspace = record["cwd"].as_str().unwrap_or_default().to_owned();
            if journal::find(&self.profile.root, &launch.session_id).is_none() {
                launch.start_anew(record);
            }
            if let Err(error) = trusted(&launch) {
                return refuse(&mut connection, "EPROTO", &error);
            }
        } else {
            let made = fs::create_dir_all(job.parent().unwrap_or(&job))
                .and_then(|()| fs::create_dir(&job));
            // A folder without a record is no job (chunk-06334fgv.js `Dn`): the conversation
            // that goes on takes it.
            let empty = goes_on && job.is_dir() && !job.join("state.json").exists();
            if let Err(error) = made.or_else(|error| if empty { Ok(()) } else { Err(error) }) {
                let error = match error.kind() {
                    io::ErrorKind::AlreadyExists => {
                        format!("the id {short} belongs to an earlier job")
                    }
                    _ => format!("its job could not be written: {error}"),
                };
                return refuse(&mut connection, "ETAKEN", &error);
            }
        }
        // What the person set in the shell is kept nowhere else: not in the job's record, the
        // roster, the log or the arguments of a process.
        let kept =
            (launch.carried.as_ref()).map(|carried| keep_carried(&self.profile, &short, carried));
        if let Some(Err(error)) = kept {
            self.give_up_job(&short, earlier.as_ref());
            let error = format!("its job could not be written: {error}");
            return refuse(&mut connection, "EJOB", &error);
        }
        let arguments = launch.arguments();
        let arguments = match &earlier {
            Some(record) => background::with_kept_options(arguments, record),
            None => arguments,
        };
        let mode = match &launch.resumed {
            Some(resumed) => resume_mode(&resumed.from, resumed.copy),
            None => json!({"mode": "prompt", "args": arguments}),
        };
        // A test holds the start of the Session while `hold-start-<short>` exists.
        #[cfg(feature = "testing")]
        held_while(|| {
            let hold = self.profile.root.join(format!("hold-start-{short}"));
            hold.exists()
        });
        let folder = &launch.workspace;
        let started = self.start_worker(&launch, folder, &arguments, (200, 50), mode);
        let (worker, mut child) = match started {
            Ok(worker) => worker,
            Err(error) => {
                self.give_up_job(&short, earlier.as_ref());
                self.log
                    .line(&format!("bg dispatch {short} failed: {error}"));
                return refuse(
                    &mut connection,
                    "ESPAWN",
                    &format!("its worker didn't start: {error}"),
                );
            }
        };
        let worker_pid = child.id();
        let now = process::now_ms();
        let record = match &earlier {
            Some(record) => background::continued(record, launch.prompt.as_deref(), now),
            None => launch.job(now),
        };
        let written = write_json(&job.join("state.json"), &record)
            .and_then(|()| write_text(&self.profile.pid_file(&short), &worker_pid.to_string()));
        if let Err(error) = written {
            drop(worker);
            end(&mut child);
            let _ = fs::remove_file(self.profile.pid_file(&short));
            self.give_up_job(&short, earlier.as_ref());
            return refuse(
                &mut connection,
                "EJOB",
                &format!("its job could not be written: {error}"),
            );
        }
        {
            let mut workers = self.workers();
            workers.insert(short.clone(), worker);
            if let Err(error) = self.write_registrations(&workers) {
                drop(workers);
                self.withdraw(&short, &mut child, earlier.as_ref());
                return refuse(
                    &mut connection,
                    "EREGISTER",
                    &format!("its worker could not register: {error}"),
                );
            }
        }
        drop(waking);
        self.log
            .line(&format!("bg dispatched {short} (worker {worker_pid})"));
        let answer = json!({
            "ok": true,
            "op": "dispatch",
            "short": short,
            "sessionId": launch.session_id,
            "pid": worker_pid,
        });
        // A test holds the answer until it writes `release` or ends the service, however slowly
        // it runs; the bound only frees this thread after a test that failed.
        #[cfg(feature = "testing")]
        if fault("before-ack") {
            held_while(|| !self.profile.root.join("release").exists());
        }
        let client = connection.client();
        if client.is_err() || reply(&mut connection, &answer).is_err() {
            self.withdraw(&short, &mut child, earlier.as_ref());
            self.log.line(&format!(
                "bg dispatch {short} was not acknowledged; withdrawn"
            ));
            return;
        }
        self.activity().had_client = true;
        if launch.source.hands_over() {
            if let Err(error) = self.left(&mut connection, &short) {
                self.log.line(&format!(
                    "bg {short} starts with what its launch said: {error}"
                ));
            }
        }
        // A `--bg` Client closes the pipe before it prints the block. Wait for its actual exit
        // unless a stop has already ended the suspended worker; the agent view stays open.
        if let (Ok(client), true) = (client, launch.waits_for_client()) {
            let handles = [client.as_raw_handle(), child.as_raw_handle()];
            // SAFETY: both process handles remain open through the wait.
            unsafe {
                windows_sys::Win32::System::Threading::WaitForMultipleObjects(
                    2,
                    handles.as_ptr(),
                    0,
                    LINE_WAIT.as_millis() as u32,
                )
            };
        }
        drop(connection);
        #[cfg(feature = "testing")]
        self.hold_back(&short, &mut child);
        self.run(&launch, child);
    }

    /// Waits until the shell that hands the Session of the job `short` over has left it, and so
    /// writes no more to the conversation the Session takes. What the shell then says goes along,
    /// in place of what its launch said: its Turn went on until then.
    fn left(&self, connection: &mut Connection, short: &str) -> io::Result<()> {
        let left = connection.receive(Instant::now() + LEAVING_WAIT)?;
        let left: Value = serde_json::from_str(&left)?;
        let carried = Carried::from_json(&left["carried"]).ok_or(io::ErrorKind::InvalidData)?;
        keep_carried(&self.profile, short, &carried)
    }

    /// A test keeps the Session's process suspended while `hold-<short>` exists, its worker runs
    /// and no stop asked for it.
    #[cfg(feature = "testing")]
    fn hold_back(&self, short: &str, child: &mut Child) {
        held_while(|| {
            self.profile.root.join(format!("hold-{short}")).exists()
                && matches!(child.try_wait(), Ok(None))
                && (self.workers().get(short)).is_some_and(|worker| worker.killed.is_none())
        });
    }

    /// Lets the Session of `launch` run and waits for its worker to end. The thread that started
    /// the worker owns its handle; it waits outside the workers lock so that other Sessions and
    /// requests keep running. The job survives the worker (ADR 0089). A worker that crashes is
    /// started again for the same Session, unless the Session is given up
    /// ([`background::Attempts`]).
    fn run(&self, launch: &Launch, mut child: Child) {
        let short = launch.short();
        let terminal = (self.workers().get(short)).map(|worker| Arc::clone(&worker.terminal));
        let Some(terminal) = terminal else {
            return end(&mut child);
        };
        let mut attempts = background::Attempts::default();
        loop {
            self.start(short);
            let (status, registered) = match self.wait(short, &mut child) {
                Ok(ended) => ended,
                Err(error) => {
                    self.log.line(&format!("bg {short} wait failed: {error}"));
                    end(&mut child);
                    self.unregister(short, false);
                    return;
                }
            };
            // The console's last output comes before anything said about its end.
            terminal.drain();
            let mut workers = self.workers();
            let Some(worker) = own(&mut workers, short, &terminal) else {
                return;
            };
            let mut after = match worker.killed {
                Some(_) => After::Over,
                None => attempts.ended(Ending {
                    code: status.code().map_or(1, |code| code as u32),
                    registered,
                    printed: terminal.printed(),
                    ran: worker.spawned.elapsed(),
                }),
            };
            child = loop {
                match after {
                    After::Over => {
                        if self.remove(&mut workers, short, true) {
                            self.log.line(&format!("bg settled {short} (killed)"));
                        }
                        return;
                    }
                    After::GiveUp(why) => return self.give_up(&mut workers, short, &why),
                    After::Restart(why) => self.crashed(workers, short, &terminal, &why),
                }
                after = match self.restart(launch, &terminal, attempts.attempt()) {
                    Ok(Some(child)) => break child,
                    Ok(None) => return,
                    Err(Unstarted::Now(why)) => attempts.again(why),
                    Err(Unstarted::Ever(why)) => After::GiveUp(why),
                };
                workers = self.workers();
                match own(&mut workers, short, &terminal) {
                    None => return,
                    Some(worker) if worker.killed.is_some() => after = After::Over,
                    Some(_) => {}
                }
            };
        }
    }

    /// Records that the Session of `short` crashed for `why` and that another worker is due, and
    /// says so on its screen.
    fn crashed(
        &self,
        mut workers: MutexGuard<'_, BTreeMap<String, Worker>>,
        short: &str,
        terminal: &Arc<Terminal>,
        why: &str,
    ) {
        if let Some(worker) = own(&mut workers, short, terminal) {
            worker.pending = true;
            worker.input = None;
            terminal.disconnect();
            self.update_job(short, &worker.entry, |job| {
                background::restarting(job, Restarting::Crashed(why), process::now_ms())
            });
        }
        drop(workers);
        self.log
            .line(&format!("bg {short} crashed ({why}); respawning"));
        terminal.note(&format!("session crashed ({why})"));
        terminal.note(RESTARTING);
    }

    /// Starts the crashed worker of `launch`'s Session again once [`background::RESTART_DELAY`]
    /// has passed, as its `attempt`th, and returns its process; `None` when the Session was
    /// stopped meanwhile.
    fn restart(
        &self,
        launch: &Launch,
        terminal: &Arc<Terminal>,
        attempt: u32,
    ) -> Result<Option<Child>, Unstarted> {
        let short = launch.short();
        let workers = self.workers();
        let (mut workers, _) = self
            .unregistered
            .wait_timeout_while(workers, background::RESTART_DELAY, |workers| {
                own(workers, short, terminal).is_some()
            })
            .unwrap_or_else(PoisonError::into_inner);
        if own(&mut workers, short, terminal).is_none() {
            return Ok(None);
        }
        let replacing = self.replacing.mark(short);
        drop(workers);
        let replacement = self.replacement(launch, terminal);
        let mut workers = self.workers();
        let Some(worker) = own(&mut workers, short, terminal) else {
            // Stopped while the replacement started.
            if let Ok(mut hosted) = replacement {
                end(&mut hosted.child);
            }
            return Ok(None);
        };
        let mut hosted = replacement?;
        drop(replacing);
        let pid = hosted.child.id();
        worker.session_pid = hosted.session_pid;
        worker.input = hosted.child.stdin.take();
        worker.spawned = hosted.spawned;
        worker.pending = false;
        worker.entry["pid"] = pid.into();
        worker.entry["procStart"] = process::started(pid).unwrap_or_default().into();
        worker.entry["startedAt"] = process::now_ms().into();
        worker.entry["attempt"] = attempt.into();
        let entry = worker.entry.clone();
        let registered = write_text(&self.profile.pid_file(short), &pid.to_string())
            .and_then(|()| self.write_registrations(&workers));
        if let Err(error) = registered {
            drop(workers);
            end(&mut hosted.child);
            terminal.drain();
            return Err(Unstarted::Now(format!(
                "its worker could not register: {error}"
            )));
        }
        self.update_job(short, &entry, |job| {
            background::restarting(job, Restarting::Resuming, process::now_ms())
        });
        drop(workers);
        self.log.line(&format!(
            "bg respawned {short} (worker {pid}, attempt {attempt})"
        ));
        #[cfg(feature = "testing")]
        self.hold_back(short, &mut hosted.child);
        Ok(Some(hosted.child))
    }

    /// Starts a worker for the crashed Session of `launch` and connects its console to
    /// `terminal`, or tells why it cannot. It resumes the Session in the worktree it made, if
    /// any.
    fn replacement(&self, launch: &Launch, terminal: &Terminal) -> Result<Hosted, Unstarted> {
        let short = launch.short();
        if !Path::new(&launch.workspace).is_dir() {
            // chunk-dmyq58fg.js `zji` and `settleCwdGone`.
            let why = format!(
                "working directory no longer exists or is not accessible: {}",
                launch.workspace
            );
            terminal.note(&format!("{why} — this session can't be restarted"));
            return Err(Unstarted::Ever(why));
        }
        // The Workspace must still be trusted (ADR 0089).
        trusted(launch).map_err(Unstarted::Ever)?;
        let job = (self.profile.job_record(short))
            .filter(|job| job["sessionId"] == launch.session_id.as_str())
            .ok_or_else(|| Unstarted::Ever("its job record is gone".into()))?;
        let again = self.started_again(launch, &job).map_err(Unstarted::Ever)?;
        let size = terminal.size();
        let failed = |error: io::Error| Unstarted::Now(format!("its worker didn't start: {error}"));
        let mut hosted = self
            .host_worker(short, &again.folder, &again.arguments, size)
            .map_err(|error| {
                let program = env::current_exe();
                if error.kind() == io::ErrorKind::NotFound && program.is_ok_and(|it| !it.exists()) {
                    terminal.note(UPDATING);
                    return Unstarted::Ever(UPDATING.into());
                }
                failed(error)
            })?;
        // A test holds the replacement, its worker running, while `hold-again-<short>` exists.
        #[cfg(feature = "testing")]
        {
            let hold = self.profile.root.join(format!("hold-again-{short}"));
            if hold.exists() {
                let held = self.profile.root.join(format!("held-again-{short}"));
                let _ = fs::write(held, "");
                held_while(|| hold.exists());
            }
        }
        let pid = hosted.child.id();
        if let Err(error) = terminal.reconnect(&hosted.pipe, pid, &self.keys.control, size) {
            end(&mut hosted.child);
            return Err(failed(error));
        }
        Ok(hosted)
    }

    /// How the Session of `launch` starts again, from its `job`: in its worktree, if it made one,
    /// and with the conversation it was in, without a prompt, once that has a journal; else as it
    /// was launched. Refused when the job names a conversation the Session did not go on to, or
    /// one that is gone, and for a copy that wrote nothing and lost the conversation it copies.
    fn started_again(&self, launch: &Launch, job: &Value) -> Result<Again, String> {
        let conversation = self.keys.conversation(job).ok_or(OTHER_SESSION)?.to_owned();
        let worktree = background::worktree(job, &launch.workspace)
            .filter(|folder| Path::new(folder).is_dir());
        let journal_of = |id: &str| is_uuid(id) && journal::find(&self.profile.root, id).is_some();
        let journaled = journal_of(&conversation);
        if !journaled && conversation != launch.session_id {
            return Err(format!(
                "No conversation found with session ID: {conversation}"
            ));
        }
        // A copy that wrote nothing starts from its conversation again. A partial id or a title
        // names no journal, so no second picker opens (chunk-dmyq58fg.js `doSpawn`).
        let source = (launch.resumed.as_ref()).filter(|_| !journaled);
        if let Some(resumed) = source.filter(|resumed| !journal_of(&resumed.from)) {
            let from = background::shown(&resumed.from);
            return Err(format!("source session {from} not found"));
        }
        let mut launch = launch.clone();
        // A job that something else edited gives a launch the service still has no other mode.
        if self.keys.changed_mode(job) {
            launch.take_kept_mode(job);
        }
        let mut arguments = launch.restart_arguments(journaled, worktree.is_some());
        if journaled {
            arguments[1].clone_from(&conversation);
        }
        // A handed-over Session goes on under the options its job keeps, the mode among them, as
        // when it is woken (chunk-dmyq58fg.js `gt`, `respawnFlags`).
        if journaled && job["respawnFlags"].is_array() {
            arguments.truncate(2);
            arguments = background::with_kept_options(arguments, job);
        }
        Ok(Again {
            folder: worktree.map_or(launch.workspace, str::to_owned),
            conversation,
            journaled,
            arguments,
        })
    }

    /// What the Session of the job `job` starts from once no worker holds it: with no
    /// conversation yet, its launch anew.
    fn saved_launch(&self, short: &str, job: &Value) -> Result<Launch, String> {
        let mut launch = Launch::from_json(&json!({
            "proto": 1, "short": short, "sessionId": job["sessionId"],
            "cwd": job["cwd"], "createdAt": job["createdAt"], "options": [],
        }))?;
        let own = self.keys.conversation(job) == Some(&launch.session_id);
        if own && journal::find(&self.profile.root, &launch.session_id).is_none() {
            launch.start_anew(job);
            launch.take_kept_mode(job);
        }
        Ok(launch)
    }

    /// Rewrites the job of the Session that `entry` registers with `change`. Called with the
    /// workers locked, so that a stop's record is never written over.
    fn update_job(&self, short: &str, entry: &Value, change: impl FnOnce(&Value) -> Value) {
        let job =
            (self.profile.job_record(short)).filter(|job| job["sessionId"] == entry["sessionId"]);
        let Some(job) = job else {
            return;
        };
        let path = self.profile.job(short).join("state.json");
        if let Err(error) = write_json(&path, &change(&job)) {
            self.log
                .line(&format!("bg {short} job not updated: {error}"));
        }
    }

    /// Gives the Session of `short` up for `why`: its job has failed and its worker leaves.
    fn give_up(&self, workers: &mut BTreeMap<String, Worker>, short: &str, why: &str) {
        if let Some(worker) = workers.get(short) {
            self.update_job(short, &worker.entry, |job| {
                background::failed(job, why, process::now_ms())
            });
        }
        self.log
            .line(&format!("bg settled {short} (crashed): {why}"));
        self.remove(workers, short, false);
    }

    /// `screen`: what draws the screen of the Session `short` names, as its console has it, or
    /// had it with the service's notices while a crashed worker's replacement is due
    /// (chunk-1wrt1neb.js, `subscribe`).
    fn screen(&self, connection: &mut Connection, request: &Value) {
        let Some(short) = requested_short(request) else {
            return refuse(
                connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let terminal = (self.workers().get(short)).map(|worker| Arc::clone(&worker.terminal));
        match terminal.map(|terminal| terminal.replay()) {
            Some(replay) => {
                let answer = json!({"ok": true, "op": "screen", "replay": replay});
                let _ = reply(connection, &answer);
            }
            None => refuse(connection, "ENOJOB", ENDED),
        }
    }

    /// `attach`: makes the requesting Client the one attached to the Session `short` names, in
    /// place of any other, which is told and leaves. The answer carries what the Client writes
    /// to take on the Session's modes; then the connection carries the console's output to the
    /// Client and its keys and size to the console, which is given the Client's size and so
    /// draws its whole screen again. The journal stays with the Session's process (D23).
    fn attach(&self, mut connection: Connection, request: &Value) {
        let Some(short) = requested_short(request) else {
            return refuse(
                &mut connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let Some((columns, rows)) = dimensions(request) else {
            return refuse(
                &mut connection,
                "EUNKNOWN",
                "malformed request: dimensions must be integers from 1 to 10000",
            );
        };
        let terminal = match self.workers().get(short) {
            Some(worker) => Arc::clone(&worker.terminal),
            None => return refuse(&mut connection, "ENOJOB", ENDED),
        };
        let client = self.clients.fetch_add(1, Ordering::Relaxed);
        // A Client joining an already open permission prompt keeps its console title until
        // the Session next sets one (bg-worktree-permission.json, attach steps 0 and 1).
        let asking = self.profile.live_registrations().iter().any(|session| {
            session["jobId"] == short && session["waitingFor"] == super::PERMISSION_PROMPT
        });
        let (enter, output) = terminal.attach(client, !asking);
        let answer = json!({"ok": true, "op": "attach", "short": short, "enter": enter});
        if connection.send(&answer).is_err() {
            return terminal.detach(client);
        }
        let mut file = connection.into_file();
        let Ok(sending) = file.try_clone() else {
            return terminal.detach(client);
        };
        thread::spawn({
            let terminal = Arc::clone(&terminal);
            move || terminal.forward(sending, output, client)
        });
        #[cfg(feature = "testing")]
        held_while(|| {
            self.profile
                .root
                .join(format!("hold-attach-{client}"))
                .exists()
        });
        if terminal.resize_for(client, columns, rows).is_err() {
            return terminal.detach(client);
        }
        self.log
            .line(&format!("bg {short} attached (client {client})"));
        let mut frames = Frames::default();
        loop {
            let frame = match frames.next(&mut file, LINE_WAIT) {
                Ok(Some(frame)) => frame,
                Ok(None) => continue,
                Err(_) => break,
            };
            // A console that has just ended takes nothing. The Client stays until it leaves or
            // the Session ends: a crashed worker is replaced on the same screen.
            let _ = match frame {
                (INPUT, bytes) => terminal.drive(client, INPUT, &bytes),
                (RESIZE, size) => match size[..] {
                    [c0, c1, r0, r1] => {
                        let columns = u16::from_le_bytes([c0, c1]);
                        let rows = u16::from_le_bytes([r0, r1]);
                        match (1..=10_000).contains(&columns) && (1..=10_000).contains(&rows) {
                            true => terminal.resize_for(client, columns, rows),
                            false => Ok(()),
                        }
                    }
                    _ => Ok(()),
                },
                _ => Ok(()),
            };
        }
        terminal.detach(client);
        self.log
            .line(&format!("bg {short} detached (client {client})"));
    }

    /// `leave`: sends the Client attached to the Session `short` names to the agent view.
    fn leave(&self, connection: &mut Connection, request: &Value) {
        let Some(short) = requested_short(request) else {
            return refuse(
                connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let terminal = match self.workers().get(short) {
            Some(worker) => Arc::clone(&worker.terminal),
            None => return refuse(connection, "ENOJOB", ENDED),
        };
        terminal.send_to_view();
        let _ = reply(connection, &json!({"ok": true, "op": "leave"}));
    }

    /// `wake`: starts a worker again for the stopped Session `short` names at the Client's size,
    /// where it stood ([`Service::started_again`]). A Session that runs is left as it is, and one
    /// whose conversation another process has open stays stopped.
    fn wake(&self, mut connection: Connection, request: &Value) {
        let Some(_live) = self.live() else {
            return refuse(
                &mut connection,
                "EEXITING",
                "the background service is shutting down",
            );
        };
        let Some(short) = requested_short(request).map(str::to_owned) else {
            return refuse(
                &mut connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let Some(size) = dimensions(request) else {
            return refuse(
                &mut connection,
                "EUNKNOWN",
                "malformed request: dimensions must be integers from 1 to 10000",
            );
        };
        let waking = self.waking.lock().unwrap_or_else(PoisonError::into_inner);
        let waking = (waking, self.restarting.mark(&short));
        let running = (self.workers().get(&short)).map(|worker| worker.entry["pid"].clone());
        if let Some(pid) = running {
            drop(waking);
            let answer = json!({"ok": true, "op": "wake", "short": short, "pid": pid});
            let _ = reply(&mut connection, &answer);
            return;
        }
        let Some(job) = self.profile.job_record(&short) else {
            return refuse(&mut connection, "ENOJOB", ENDED);
        };
        // The Workspace of the saved job must still be trusted (ADR 0089).
        let launch = self.saved_launch(&short, &job).and_then(|launch| {
            trusted(&launch)?;
            let again = self.started_again(&launch, &job)?;
            Ok((launch, again))
        });
        let (launch, again) = match launch {
            Ok(launch) => launch,
            Err(error) => return refuse(&mut connection, "EPROTO", &error),
        };
        if let Some(why) = self.open_elsewhere(&short, &again.conversation) {
            return refuse(&mut connection, "ETAKEN", why);
        }
        let started =
            self.start_worker(&launch, &again.folder, &again.arguments, size, again.mode());
        let (worker, mut child) = match started {
            Ok(worker) => worker,
            Err(error) => {
                self.log.line(&format!("bg wake {short} failed: {error}"));
                return refuse(
                    &mut connection,
                    "ESPAWN",
                    &format!("its worker didn't start: {error}"),
                );
            }
        };
        let worker_pid = child.id();
        let path = self.profile.job(&short).join("state.json");
        // Publish the working job last, while another wake still waits for this registration.
        let registered = write_text(&self.profile.pid_file(&short), &worker_pid.to_string())
            .and_then(|()| {
                let mut workers = self.workers();
                workers.insert(short.clone(), worker);
                self.write_registrations(&workers)?;
                let now = process::now_ms();
                let job = match again.journaled {
                    true => background::woken(&job, now),
                    false => background::continued(&job, launch.prompt.as_deref(), now),
                };
                write_json(&path, &job)
            });
        if let Err(error) = registered {
            self.unregister(&short, false);
            end(&mut child);
            drop(waking);
            return refuse(
                &mut connection,
                "EREGISTER",
                &format!("its worker could not register: {error}"),
            );
        }
        drop(waking);
        self.activity().had_client = true;
        self.log
            .line(&format!("bg woke {short} (worker {worker_pid})"));
        let answer = json!({"ok": true, "op": "wake", "short": short, "pid": worker_pid});
        let _ = reply(&mut connection, &answer);
        drop(connection);
        self.run(&launch, child);
    }

    /// `respawn`: starts the Session `short` names again under its id (chunk-jf5bp8cv.js
    /// `Aqi`): in its folder and with its options, its conversation resumed without a prompt, or,
    /// while it has none, as it was launched. Its folder is checked first, and only then is the
    /// process that runs for it, if any, ended.
    fn respawn(&self, mut connection: Connection, request: &Value) {
        let Some(_live) = self.live() else {
            return refuse(
                &mut connection,
                "EEXITING",
                "the background service is shutting down",
            );
        };
        let Some(short) = requested_short(request).map(str::to_owned) else {
            return refuse(
                &mut connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let unconfirmed = "its worker did not confirm the stop";
        // An end of the process that cannot be confirmed, in builds made for tests only.
        if fault("kill") {
            return refuse(&mut connection, "EKILL", unconfirmed);
        }
        let restarting = self.waking.lock().unwrap_or_else(PoisonError::into_inner);
        let restarting = (restarting, self.restarting.mark(&short));
        let Some(job) = self.profile.job_record(&short) else {
            let why = "Can't restart this session — its saved state is missing";
            return refuse(&mut connection, "ENOSTATE", why);
        };
        let running = (self.workers().get(&short)).map(|worker| {
            // A stop that waits for its end goes first.
            let stopping = worker.killed.is_some();
            (worker.launch.clone(), worker.terminal.size(), stopping)
        });
        let (launch, size) = match running {
            Some((_, _, true)) => return refuse(&mut connection, "EKILL", unconfirmed),
            // The job must still name the Session its worker runs (ADR 0089).
            Some((launch, ..)) if job["sessionId"] != launch.session_id.as_str() => {
                return refuse(&mut connection, "EPROTO", OTHER_SESSION);
            }
            Some((launch, size, false)) => (launch, size),
            None => match self.saved_launch(&short, &job) {
                Ok(launch) => (launch, (200, 50)),
                Err(error) => return refuse(&mut connection, "EPROTO", &error),
            },
        };
        let workspace = &launch.workspace;
        if !Path::new(workspace).is_dir() {
            let why = format!("Workspace not trusted. {workspace} could not be resolved on disk.");
            return refuse(&mut connection, "EUNTRUSTED", &why);
        }
        if trusted(&launch).is_err() {
            let why = format!(
                "Workspace not trusted. Run `ryuzi` in {workspace} once and accept the trust prompt, then retry."
            );
            return refuse(&mut connection, "EUNTRUSTED", &why);
        }
        let conversation = match self.started_again(&launch, &job) {
            Ok(again) => again.conversation,
            Err(why) => return refuse(&mut connection, "EPROTO", &why),
        };
        if let Some(why) = self.open_elsewhere(&short, &conversation) {
            return refuse(&mut connection, "ETAKEN", why);
        }
        let Ok(ended) = self.end_to_restart(&short) else {
            return refuse(&mut connection, "EKILL", unconfirmed);
        };
        // What it starts with is read once its process is gone, which writes both meanwhile.
        let job = self.profile.job_record(&short).unwrap_or(job);
        let again = match self.started_again(&launch, &job) {
            Ok(again) => again,
            Err(why) => return refuse(&mut connection, "EPROTO", &why),
        };
        let started =
            self.start_worker(&launch, &again.folder, &again.arguments, size, again.mode());
        let (worker, mut child) = match started {
            Ok(worker) => worker,
            Err(error) => {
                self.log
                    .line(&format!("bg respawn {short} failed: {error}"));
                let why = format!("its worker didn't start: {error}");
                return refuse(&mut connection, "ESPAWN", &why);
            }
        };
        let worker_pid = child.id();
        let restart = match again.journaled {
            true => Respawn::Resumed(ended),
            false => Respawn::Anew(launch.prompt.as_deref()),
        };
        let record = background::respawned(&job, restart, process::now_ms());
        let path = self.profile.job(&short).join("state.json");
        // Its job is written before its process may run, which writes it too.
        let registered = write_text(&self.profile.pid_file(&short), &worker_pid.to_string())
            .and_then(|()| {
                let mut workers = self.workers();
                workers.insert(short.clone(), worker);
                self.write_registrations(&workers)?;
                write_json(&path, &record)
            });
        if let Err(error) = registered {
            self.unregister(&short, false);
            end(&mut child);
            let why = format!("its worker could not register: {error}");
            return refuse(&mut connection, "EREGISTER", &why);
        }
        drop(restarting);
        self.activity().had_client = true;
        self.log
            .line(&format!("bg restarted {short} (worker {worker_pid})"));
        let answer = json!({"ok": true, "op": "respawn", "short": short, "pid": worker_pid});
        let _ = reply(&mut connection, &answer);
        drop(connection);
        self.run(&launch, child);
    }

    /// Ends the process that runs for the Session `short`, if any, for a restart, so that its job
    /// is left as it is, and waits until it is gone, with the replacement a crashed one may be
    /// getting. Says what that ended, or fails when its end could not be confirmed.
    fn end_to_restart(&self, short: &str) -> Result<Ended, ()> {
        let mut workers = self.workers();
        let Some(worker) = workers.get_mut(short) else {
            drop(workers);
            return self.replaced(short).then_some(Ended::Nothing).ok_or(());
        };
        // A stop that came meanwhile goes first.
        if worker.killed.is_some() {
            return Err(());
        }
        let session_pid = worker.session_pid;
        let registration = self.profile.sessions().join(format!("{session_pid}.json"));
        // A Session in a Turn, or asking during one, is not idle.
        let interrupted = !worker.pending
            && read_record(&registration, REGISTRATION_LIMIT).is_some_and(|record| {
                let status = record["status"].as_str();
                record["jobId"] == short && matches!(status, Some("busy" | "shell" | "waiting"))
            });
        worker.restarting = true;
        worker.killed = Some(Instant::now());
        drop(worker.input.take());
        // Between a crash and its replacement no process is left to end.
        if worker.pending {
            self.remove(&mut workers, short, true);
        }
        let (mut workers, _) = self
            .unregistered
            .wait_timeout_while(workers, KILL_WAIT * 2, |workers| {
                workers.contains_key(short)
            })
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(worker) = workers.get_mut(short) {
            worker.restarting = false;
            return Err(());
        }
        drop(workers);
        // The console's processes end after the worker, and the next one needs their
        // conversation.
        let deadline = Instant::now() + KILL_WAIT * 2;
        while !process::gone(session_pid) {
            if Instant::now() >= deadline {
                return Err(());
            }
            thread::sleep(Duration::from_millis(20));
        }
        if !self.replaced(short) {
            return Err(());
        }
        Ok(match interrupted {
            true => Ended::Turn,
            false => Ended::Idle,
        })
    }

    /// Waits until no replacement worker of the Session `short` is being started: one whose
    /// Session has left the roster is ended by the thread that started it, and until then it
    /// holds the terminal pipe the next worker serves.
    fn replaced(&self, short: &str) -> bool {
        let deadline = Instant::now() + REGISTRATION_WAIT + KILL_WAIT * 2;
        while self.replacing.has(short) {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// Why the conversation `session_id` cannot go on in the job `short`: another process has it
    /// open (chunk-jf5bp8cv.js `Aqi`, `resume_session_live_elsewhere`). A shell that left it to a
    /// job does not hold it (chunk-brsxhrk4.js `m$t`).
    fn open_elsewhere(&self, short: &str, session_id: &str) -> Option<&'static str> {
        let journal = journal::find(&self.profile.root, session_id)?;
        let kinds: Vec<Value> = (self.profile.live_registrations().into_iter())
            .filter(|held| held["sessionId"] == session_id && held["jobId"] != short)
            .filter(|held| held["kind"] != "interactive" || held.get("parkedJobId").is_none())
            .map(|held| held["kind"].clone())
            .filter(Value::is_string)
            .collect();
        if kinds.iter().any(|kind| kind == "interactive") {
            return Some("Can't open — this session is running in another terminal");
        }
        // The Session's own process holds the journal while it runs, and for a moment after. One
        // that crashed has none until its replacement runs.
        let runs = || (self.workers().get(short)).is_some_and(|worker| !worker.pending);
        let deadline = Instant::now() + KILL_WAIT;
        let mut held = !kinds.is_empty();
        while !held && !runs() && journal::held(&journal) {
            held = Instant::now() >= deadline;
            thread::sleep(Duration::from_millis(20));
        }
        held.then_some(
            "This conversation is already open in another running Ryuzi session — use that one, or close it and try again",
        )
    }

    /// Waits for the worker of `short` to end, and ends it once it was asked to stop and has
    /// not within [`KILL_WAIT`]. Returns its status and whether its Session's process registered.
    /// Meanwhile only that process writes the job (ADR 0089, "One writer").
    fn wait(&self, short: &str, child: &mut Child) -> io::Result<(ExitStatus, bool)> {
        let registration = (self.workers().get(short)).map(|worker| {
            let name = format!("{}.json", worker.session_pid);
            self.profile.sessions().join(name)
        });
        let mut registered = false;
        loop {
            // The status is taken first, so that the registration is read once more after the
            // end before saying there was none.
            let ended = child.try_wait()?;
            if !registered {
                registered = (registration.as_deref())
                    .and_then(|path| read_record(path, REGISTRATION_LIMIT))
                    .is_some_and(|record| record["jobId"] == short);
            }
            if let Some(status) = ended {
                return Ok((status, registered));
            }
            let killed = self.workers().get(short).and_then(|worker| worker.killed);
            if killed.is_some_and(|at| at.elapsed() >= KILL_WAIT) {
                let _ = child.kill();
            }
            // SAFETY: this thread owns the child, whose handle stays open while it waits.
            unsafe {
                windows_sys::Win32::System::Threading::WaitForSingleObject(
                    child.as_raw_handle(),
                    100,
                )
            };
        }
    }

    /// `list`: the jobs the service holds a worker for (chunk-1wrt1neb.js).
    fn list(&self, connection: &mut Connection) {
        let jobs: Vec<Value> = (self.workers().keys())
            .map(|short| json!({"short": short}))
            .collect();
        let _ = reply(connection, &json!({"ok": true, "op": "list", "jobs": jobs}));
    }

    /// `kill`: stops the Session `short` names (chunk-1wrt1neb.js): its worker's input closes,
    /// so the worker ends and its pseudo-console and the Session's process with it. Wait for
    /// the dispatch thread to reap it and save the job before confirming, leaving the workers
    /// lock free for other requests. A Session the service does not hold is `ENOJOB`.
    fn kill(&self, connection: &mut Connection, request: &Value) {
        let Some(short) = requested_short(request) else {
            return refuse(
                connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        // A stop the service does not confirm, in builds made for tests only.
        if fault("kill") {
            return refuse(connection, "EKILL", "its worker did not confirm the stop");
        }
        // A restart of this Session in progress ends first, so that the stop reaches its new
        // worker.
        let mut workers = loop {
            let workers = self.workers();
            if !self.restarting.has(short) {
                break workers;
            }
            drop(workers);
            thread::sleep(Duration::from_millis(20));
        };
        let Some(worker) = workers.get_mut(short) else {
            drop(workers);
            return refuse(connection, "ENOJOB", ENDED);
        };
        let session_id = worker.entry["sessionId"].clone();
        worker.killed.get_or_insert_with(Instant::now);
        worker.stopped_itself |= request["from"] == "session";
        drop(worker.input.take());
        // Between a crash and its replacement no process is left to confirm the stop.
        if worker.pending && self.remove(&mut workers, short, true) {
            self.log.line(&format!("bg settled {short} (killed)"));
        }
        let (workers, _) = self
            .unregistered
            .wait_timeout_while(workers, KILL_WAIT * 2, |workers| {
                workers.contains_key(short)
            })
            .unwrap_or_else(PoisonError::into_inner);
        let pending = workers.contains_key(short);
        drop(workers);
        if pending {
            return refuse(connection, "EKILL", "its worker did not confirm the stop");
        }
        if !self
            .profile
            .job_record(short)
            .is_some_and(|job| job["sessionId"] == session_id && background::settled(&job))
        {
            return refuse(
                connection,
                "EJOB",
                "the stop could not be recorded on its job",
            );
        }
        let _ = reply(connection, &json!({"ok": true, "op": "kill"}));
    }

    /// Lets the Session of `short` run, now that the service owns it.
    fn start(&self, short: &str) {
        let mut workers = self.workers();
        if workers
            .get(short)
            .is_some_and(|worker| worker.killed.is_some())
        {
            return;
        }
        let started = (workers.get_mut(short))
            .and_then(|worker| worker.input.as_mut())
            .map(|input| input.write_all(b"start\n").and_then(|()| input.flush()));
        if !matches!(started, Some(Ok(()))) {
            self.log.line(&format!("bg {short} could not be started"));
        }
    }

    /// `resize`: gives the terminal of the Session `short` names `cols` by `rows`.
    fn resize(&self, connection: &mut Connection, request: &Value) {
        let Some(short) = requested_short(request) else {
            return refuse(
                connection,
                "EUNKNOWN",
                "malformed request: invalid short id",
            );
        };
        let Some((columns, rows)) = dimensions(request) else {
            return refuse(
                connection,
                "EUNKNOWN",
                "malformed request: dimensions must be integers from 1 to 10000",
            );
        };
        let workers = self.workers();
        let Some(worker) = workers.get(short) else {
            drop(workers);
            return refuse(connection, "ENOJOB", ENDED);
        };
        let resized = worker.terminal.resize(columns, rows);
        drop(workers);
        match resized {
            Ok(()) => {
                let _ = reply(connection, &json!({"ok": true, "op": "resize"}));
            }
            Err(_) => refuse(connection, "ENOJOB", ENDED),
        }
    }

    /// `terminal`, in builds made for tests only: types the request's `input`, if any, into the
    /// Session's terminal and answers with the output the service has kept.
    #[cfg(feature = "testing")]
    fn terminal(&self, connection: &mut Connection, request: &Value) {
        let workers = self.workers();
        let Some(worker) = request["short"]
            .as_str()
            .and_then(|short| workers.get(short))
        else {
            drop(workers);
            return refuse(connection, "ENOJOB", ENDED);
        };
        let typed = match request["input"].as_str() {
            Some(input) => worker.terminal.write(input.as_bytes()),
            None => Ok(()),
        };
        let output = String::from_utf8_lossy(&worker.terminal.output()).into_owned();
        drop(workers);
        match typed {
            Ok(()) => {
                let _ = reply(
                    connection,
                    &json!({"ok": true, "op": "terminal", "output": output}),
                );
            }
            Err(_) => refuse(connection, "ENOJOB", ENDED),
        }
    }

    /// Ends the worker of `short`, removes its registration and gives up its job.
    fn withdraw(&self, short: &str, child: &mut Child, earlier: Option<&Value>) {
        self.unregister(short, false);
        end(child);
        self.give_up_job(short, earlier);
    }

    /// Undoes the job of a dispatch that failed: removed, or put back as the `earlier` one a
    /// conversation was to go on in.
    fn give_up_job(&self, short: &str, earlier: Option<&Value>) {
        let job = self.profile.job(short);
        match earlier {
            Some(record) => {
                if let Err(error) = write_json(&job.join("state.json"), record) {
                    self.log
                        .line(&format!("bg {short} job not restored: {error}"));
                }
            }
            None => {
                let _ = fs::remove_dir_all(job);
            }
        }
    }

    /// Removes the worker of `short`; whether a client had asked to stop it.
    fn unregister(&self, short: &str, acknowledged: bool) -> bool {
        self.remove(&mut self.workers(), short, acknowledged)
    }

    /// [`Service::unregister`] with the workers locked already.
    fn remove(
        &self,
        workers: &mut BTreeMap<String, Worker>,
        short: &str,
        acknowledged: bool,
    ) -> bool {
        let Some(worker) = workers.remove(short) else {
            return false;
        };
        let killed = worker.killed.is_some();
        // The job is written once its worker has ended, with the workers locked.
        if acknowledged && killed && !worker.restarting {
            // A stopped Session's loop is over (chunk-06334fgv.js, the stop handler).
            let _ = fs::remove_file(self.profile.job(short).join(super::PENDING_WAKE_UP));
            if let Some(job) = self.profile.job_record(short).filter(|job| {
                job["sessionId"] == worker.entry["sessionId"] && !background::settled(job)
            }) {
                let path = self.profile.job(short).join("state.json");
                let mut stopped = background::stopped(&job, process::now_ms());
                if worker.stopped_itself {
                    stopped["detail"] = "stopped from session".into();
                }
                if let Err(error) = write_json(&path, &stopped) {
                    self.log
                        .line(&format!("bg {short} stop not recorded on its job: {error}"));
                }
            }
        }
        // A normal shell removes its own registration. A hard stop bypasses Drop. Check the job
        // before deleting a file whose process id could have been reused.
        let path = self
            .profile
            .root
            .join("sessions")
            .join(format!("{}.json", worker.session_pid));
        if super::read_record(&path, super::REGISTRATION_LIMIT)
            .is_some_and(|record| record["jobId"] == short)
        {
            let _ = fs::remove_file(path);
        }
        worker.terminal.end();
        drop(worker);
        let _ = fs::remove_file(self.profile.pid_file(short));
        if let Err(error) = self.write_registrations(workers) {
            self.log
                .line(&format!("could not restore registrations: {error}"));
        }
        self.unregistered.notify_all();
        killed
    }

    /// Starts the worker of `launch` in `folder`, whose Session's process takes `session` as its
    /// arguments in a console of `columns` by `rows`, and waits for its registration line. `mode`
    /// is how the roster records the Session's start.
    fn start_worker(
        &self,
        launch: &Launch,
        folder: &str,
        session: &[String],
        (columns, rows): (u16, u16),
        mode: Value,
    ) -> io::Result<(Worker, Child)> {
        let short = launch.short();
        let mut hosted = self.host_worker(short, folder, session, (columns, rows))?;
        let pid = hosted.child.id();
        let size = (columns, rows);
        let console = match Terminal::connect(&hosted.pipe, pid, &self.keys.control, size) {
            Ok(console) => Arc::new(console),
            Err(error) => {
                end(&mut hosted.child);
                return Err(error);
            }
        };
        let entry = json!({
            "pid": pid,
            "procStart": process::started(pid).unwrap_or_default(),
            "sessionId": launch.session_id,
            "ptySock": hosted.pipe,
            "cliVersion": VERSION,
            "startedAt": process::now_ms(),
            "attempt": 1,
            "cwd": launch.workspace,
            "dispatch": {
                "proto": 1,
                "short": short,
                "sessionId": launch.session_id,
                "createdAt": launch.created_at,
                "source": launch.source.name(),
                "cwd": launch.workspace,
                "launch": mode,
                "seed": {"intent": launch.prompt.as_deref().unwrap_or_default()},
            },
        });
        Ok((
            Worker {
                input: hosted.child.stdin.take(),
                launch: launch.clone(),
                killed: None,
                restarting: false,
                stopped_itself: false,
                session_pid: hosted.session_pid,
                terminal: console,
                entry,
                spawned: hosted.spawned,
                pending: false,
            },
            hosted.child,
        ))
    }

    /// Starts a worker of the Session of `short` in `folder`, whose Session's process takes
    /// `session` as its arguments in a console of `columns` by `rows`, and waits for its
    /// registration line.
    fn host_worker(
        &self,
        short: &str,
        folder: &str,
        session: &[String],
        (columns, rows): (u16, u16),
    ) -> io::Result<Hosted> {
        let program = env::current_exe()?;
        let worker = if fault("worker") {
            self.profile.root.join("no-such-worker.exe")
        } else {
            program.clone()
        };
        let terminal = self.keys.pipe(&format!("pty-{short}"));
        let spawned = Instant::now();
        let mut child = Command::new(worker)
            .arg("--bg-pty-host")
            .arg(&terminal)
            .args([columns.to_string(), rows.to_string(), "--".to_owned()])
            .arg(&program)
            .args(session)
            .current_dir(folder)
            .env(JOB_VARIABLE, short)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS)
            .spawn()?;
        let registration = match child.stdout.take() {
            Some(mut output) => pipe::read_line(&mut output, Instant::now() + REGISTRATION_WAIT)
                .ok()
                .and_then(|line| serde_json::from_str::<Value>(&line).ok()),
            None => None,
        };
        let arguments = registration
            .as_ref()
            .filter(|line| line["ready"] == true && line["pid"] == child.id())
            .and_then(|line| line["session"].as_array())
            .and_then(|session| session.get(1..));
        let session_pid = registration
            .as_ref()
            .and_then(|line| line["sessionPid"].as_u64())
            .and_then(|pid| u32::try_from(pid).ok())
            .filter(|pid| *pid != 0);
        let Some((_, session_pid)) = arguments.filter(|args| *args == session).zip(session_pid)
        else {
            end(&mut child);
            return Err(io::Error::other(
                "it did not register the requested Session",
            ));
        };
        Ok(Hosted {
            child,
            pipe: terminal,
            session_pid,
            spawned,
        })
    }

    /// Writes the roster and the status from `workers`.
    fn write_registrations(&self, workers: &BTreeMap<String, Worker>) -> io::Result<()> {
        let roster: serde_json::Map<String, Value> = (workers.iter())
            .map(|(short, worker)| (short.clone(), worker.entry.clone()))
            .collect();
        let status: serde_json::Map<String, Value> = (workers.iter())
            .map(|(short, worker)| {
                let entry = &worker.entry;
                let status = json!({
                    "pid": entry["pid"],
                    "sessionId": entry["sessionId"],
                    "startedAt": entry["startedAt"],
                });
                (short.clone(), status)
            })
            .collect();
        let status = json!({
            "supervisorPid": self.pid,
            "supervisorProcStart": self.started,
            "writtenAt": process::now_ms(),
            "workers": status,
        });
        write_json(&self.profile.roster(), &json!({"workers": roster}))?;
        write_json(&self.profile.status(), &status)
    }
}

/// How a Session starts again.
struct Again {
    folder: String,
    /// The conversation it was in, which has a journal when `journaled`.
    conversation: String,
    journaled: bool,
    arguments: Vec<String>,
}

impl Again {
    /// How the roster records it.
    fn mode(&self) -> Value {
        match self.journaled {
            true => resume_mode(&self.conversation, false),
            false => json!({"mode": "prompt", "args": self.arguments}),
        }
    }
}

/// How the roster records the start of a Session that takes the conversation `session_id`.
fn resume_mode(session_id: &str, fork: bool) -> Value {
    json!({
        "mode": "resume",
        "sessionId": session_id,
        "fork": fork,
        "flagArgs": [],
    })
}

/// The short id a request names: 8 lowercase hexadecimal digits (chunk-fhsb242g.js `sOa`).
fn requested_short(request: &Value) -> Option<&str> {
    request["short"]
        .as_str()
        .filter(|short| background::is_short(short))
}

/// The `cols` and `rows` a request names: whole numbers from 1 to 10,000, one written with a
/// fraction (`80.0`) included (chunk-fhsb242g.js `sOa`, chunk-t8487kje.js `Mxt`).
fn dimensions(request: &Value) -> Option<(u16, u16)> {
    let size = |key: &str| {
        let whole = |value: &f64| value.fract() == 0.0 && (1.0..=10_000.0).contains(value);
        (request[key].as_u64())
            .or_else(|| {
                request[key]
                    .as_f64()
                    .filter(whole)
                    .map(|value| value as u64)
            })
            .and_then(|value| u16::try_from(value).ok())
            .filter(|value| (1..=10_000).contains(value))
    };
    Some((size("cols")?, size("rows")?))
}

fn requested_launch(request: &Value) -> Result<Launch, String> {
    let launch = Launch::from_json(request)?;
    // A shell that hands its Session over sends its own launch options; the agent view and `--bg`
    // mark theirs.
    if !launch.source.hands_over() && !launch.marked() {
        background::session_options(&launch.options)?;
    }
    trusted(&launch)?;
    Ok(launch)
}

/// Refuses `launch` where its Workspace is not trusted (ADR 0089).
fn trusted(launch: &Launch) -> Result<(), String> {
    let workspace = Path::new(&launch.workspace);
    if !workspace.is_absolute() || !crate::adapters::output::profile::workspace_trusted(workspace) {
        return Err(background::UNTRUSTED.into());
    }
    Ok(())
}

/// Sends `answer` and waits until the Client has read it, which fails once the Client is gone.
fn reply(connection: &mut Connection, answer: &Value) -> io::Result<()> {
    connection.send(answer)?;
    connection.delivered()
}

/// Refuses a request with `code` and `error`.
fn refuse(connection: &mut Connection, code: &str, error: &str) {
    let _ = reply(
        connection,
        &json!({"ok": false, "code": code, "error": error}),
    );
}

/// Ends a worker whose dispatch failed, after its input closed.
fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Waits while `holding`, for a minute at most: a test's gate in the service.
#[cfg(feature = "testing")]
fn held_while(mut holding: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while holding() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
}

fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text)
}

/// `--bg-pty-host <pipe> <columns> <rows> -- <session command>`: the worker of one Session, which
/// hosts the Session's process in a pseudo-console of `columns` by `rows` and serves it on `pipe`.
pub fn host(pipe: &str, columns: u16, rows: u16, session: &[String]) -> u8 {
    super::terminal::host(pipe, columns, rows, session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    fn launch() -> Launch {
        Launch {
            session_id: "0c12c12c-1111-4222-8333-c12c12c00001".into(),
            workspace: env::temp_dir().to_string_lossy().into_owned(),
            prompt: Some("hello".into()),
            options: vec![],
            created_at: 7,
            source: crate::domain::background::Source::Shell,
            resumed: None,
            handed: None,
            carried: None,
        }
    }

    /// A restart gives up its turn before its mark, so the next one of the same Session may mark it
    /// first: a stop still waits for that one.
    #[test]
    fn a_session_stays_marked_until_its_last_mark_leaves() {
        let marks = Marks::default();
        let first = marks.mark("0c12c12c");
        let second = marks.mark("0c12c12c");
        drop(first);
        assert!(marks.has("0c12c12c"));
        assert!(!marks.has("0d12d12d"));
        drop(second);
        assert!(!marks.has("0c12c12c"));
    }

    #[test]
    fn a_held_lock_is_private_to_the_service_user() {
        let scratch = Scratch::new("private-lock");
        let lock = hold(&scratch.0.join("daemon.lock")).unwrap().unwrap();
        super::super::private::check_private(&lock);
    }

    /// Exercise the actual dispatcher in the engine build without the CLI's dev-dependency.
    #[cfg(not(feature = "testing"))]
    #[test]
    fn the_published_service_does_not_recognize_terminal() {
        let scratch = Scratch::new("no-terminal");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let keys = Keys::load(&profile).unwrap();
        let name = keys.pipe("control");
        let mut listener = Listener::bind(&name).unwrap();
        let mut client = Connection::connect(&name, Instant::now() + LINE_WAIT).unwrap();
        let connection = listener.accept().unwrap();
        let request = json!({"proto":1,"op":"terminal","auth":keys.control,"short":"12345678"});
        let log = Log(profile.log());
        let service = Service::new(profile, keys, std::process::id(), 0, log, None);
        let serving = thread::spawn(move || service.serve(connection));
        client.send(&request).unwrap();
        let line = client.receive(Instant::now() + LINE_WAIT).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!({"ok":false,"code":"EUNKNOWN","error":"unknown op"})
        );
        serving.join().unwrap();
    }

    /// `resize` as the reference validates it (chunk-fhsb242g.js sOa, chunk-t8487kje.js Mxt): an
    /// 8-digit lowercase hex short and whole numbers from 1 to 10,000, a whole number written
    /// with a fraction included. Anything else is malformed and reaches no worker; a well-formed
    /// short the service does not hold is ENOJOB. The fake worker's frames show what reached it.
    #[test]
    fn resize_passes_only_well_formed_sizes_to_the_worker() {
        use std::io::Read;
        let scratch = Scratch::new("resize");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let keys = Keys::load(&profile).unwrap();
        let name = keys.pipe("pty-0c12c12c");
        let mut worker_end = Listener::bind(&name).unwrap();
        let (frames, received) = std::sync::mpsc::channel();
        let read_frame = |file: &mut File| -> io::Result<(u8, Vec<u8>)> {
            let mut head = [0; 5];
            file.read_exact(&mut head)?;
            let mut payload =
                vec![0; u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize];
            file.read_exact(&mut payload)?;
            Ok((head[0], payload))
        };
        let worker = thread::spawn(move || {
            let mut connections = Vec::new();
            for role in *b"oi" {
                let mut file = worker_end.accept().unwrap().into_file();
                assert_eq!(read_frame(&mut file).unwrap().1[0], role);
                file.write_all(&[b'h', 1, 0, 0, 0, role]).unwrap();
                connections.push(file);
            }
            let mut input = connections.pop().unwrap();
            while let Ok(frame) = read_frame(&mut input) {
                frames.send(frame).unwrap();
            }
        });
        let terminal = Arc::new(
            Terminal::connect(&name, std::process::id(), &keys.control, (200, 50)).unwrap(),
        );
        let control = keys.pipe("control");
        let auth = keys.control.clone();
        let log = Log(profile.log());
        let service = Service::new(profile, keys, std::process::id(), 0, log, None);
        let worker_entry = Worker {
            launch: launch(),
            restarting: false,
            killed: None,
            stopped_itself: false,
            session_pid: 0,
            input: None,
            terminal,
            entry: json!({}),
            spawned: Instant::now(),
            pending: false,
        };
        service.workers().insert("0c12c12c".into(), worker_entry);
        let mut listener = Listener::bind(&control).unwrap();
        let mut ask = |short: Value, cols: Value, rows: Value| -> Value {
            let request =
                json!({"proto":1,"op":"resize","auth":auth,"short":short,"cols":cols,"rows":rows});
            let mut client = Connection::connect(&control, Instant::now() + LINE_WAIT).unwrap();
            let connection = listener.accept().unwrap();
            thread::scope(|scope| {
                scope.spawn(|| service.serve(connection));
                client.send(&request).unwrap();
                serde_json::from_str(&client.receive(Instant::now() + LINE_WAIT).unwrap()).unwrap()
            })
        };
        let held = json!("0c12c12c");
        for short in [
            json!("0C12C12C"),
            json!("0c12c12"),
            json!("0c12c12g"),
            json!(12345678),
            Value::Null,
        ] {
            let answer = ask(short, json!(80), json!(24));
            assert_eq!(answer["code"], "EUNKNOWN", "{answer}");
        }
        for bad in [
            json!(0),
            json!(-1),
            json!(10_001),
            json!(65_536),
            json!("80"),
            json!(1.5),
            Value::Null,
        ] {
            for answer in [
                ask(held.clone(), bad.clone(), json!(24)),
                ask(held.clone(), json!(80), bad.clone()),
            ] {
                assert_eq!(answer["ok"], false, "{answer}");
                assert_eq!(answer["code"], "EUNKNOWN", "{answer}");
                assert!(answer["error"]
                    .as_str()
                    .unwrap()
                    .starts_with("malformed request: "));
            }
        }
        assert_eq!(
            ask(json!("00000000"), json!(80), json!(24)),
            json!({"ok":false,"code":"ENOJOB","error":ENDED})
        );
        let resized = json!({"ok":true,"op":"resize"});
        assert_eq!(ask(held.clone(), json!(120.0), json!(40)), resized);
        assert_eq!(ask(held, json!(10_000), json!(1)), resized);
        drop(service);
        worker.join().unwrap();
        let frames: Vec<_> = received.try_iter().collect();
        assert_eq!(
            frames,
            [(b'r', vec![120, 0, 40, 0]), (b'r', vec![0x10, 0x27, 1, 0])]
        );
    }

    /// ADR 0089, "One writer": while a restarted Session's process runs, also when it is at its
    /// prompt again, the service leaves the job to it.
    #[test]
    fn the_service_leaves_the_job_to_a_running_session() {
        use std::io::Read;
        let scratch = Scratch::new("one-writer");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let keys = Keys::load(&profile).unwrap();
        let name = keys.pipe("pty-0c12c12c");
        let mut worker_end = Listener::bind(&name).unwrap();
        let worker = thread::spawn(move || {
            for role in *b"oi" {
                let mut file = worker_end.accept().unwrap().into_file();
                let mut head = [0; 5];
                file.read_exact(&mut head).unwrap();
                let size = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
                file.read_exact(&mut vec![0; size as usize]).unwrap();
                file.write_all(&[b'h', 1, 0, 0, 0, role]).unwrap();
            }
        });
        let terminal =
            Terminal::connect(&name, std::process::id(), &keys.control, (200, 50)).unwrap();
        worker.join().unwrap();
        let state = profile.job("0c12c12c").join("state.json");
        let launch = launch();
        let mut job = launch.job(9);
        job["state"] = "resuming".into();
        write_json(&state, &job).unwrap();
        let registration = json!({"jobId": "0c12c12c", "status": "idle"});
        write_json(&profile.sessions().join("7.json"), &registration).unwrap();
        let log = Log(profile.log());
        let service = Service::new(profile, keys, std::process::id(), 0, log, None);
        let entry = Worker {
            launch: launch.clone(),
            restarting: false,
            killed: None,
            stopped_itself: false,
            session_pid: 7,
            input: None,
            terminal: Arc::new(terminal),
            entry: json!({"sessionId": launch.session_id}),
            spawned: Instant::now(),
            pending: false,
        };
        service.workers().insert("0c12c12c".into(), entry);
        let mut child = Command::new("cmd")
            .args(["/c", "exit 0"])
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let (_, registered) = service.wait("0c12c12c", &mut child).unwrap();
        assert!(registered);
        assert_eq!(read_record(&state, REGISTRATION_LIMIT), Some(job));
    }

    #[test]
    fn a_reused_live_pid_is_not_the_holder() {
        let pid = std::process::id();
        let started = process::started(pid).unwrap();
        assert!(Holder { pid, started }.alive());
        assert!(!Holder {
            pid,
            started: started - 1
        }
        .alive());
    }

    #[test]
    fn the_service_checks_workspace_trust_again() {
        let scratch = Scratch::new("untrusted-launch");
        let mut launch = launch();
        launch.workspace = scratch.0.to_string_lossy().into_owned();
        assert!(requested_launch(&launch.to_json()).is_err());
    }

    #[test]
    fn the_service_refuses_options_the_client_does_not_offer() {
        let mut launch = launch();
        launch.options.push("--model".into());
        let result = requested_launch(&launch.to_json());
        assert!(result.is_err_and(|reason| reason.contains("options")));
    }

    /// The agent view's options pass the service when they are marked as the view's; its trust
    /// check comes after, so an untrusted Workspace is what refuses them here.
    #[test]
    fn the_service_takes_the_agent_views_marked_options() {
        let scratch = Scratch::new("view-options-launch");
        let mut launch = launch();
        launch.workspace = scratch.0.to_string_lossy().into_owned();
        launch.source = background::Source::View;
        launch.options = [background::DISPATCHED, "--model", "m"]
            .map(str::to_owned)
            .into();
        let result = requested_launch(&launch.to_json());
        assert!(result.is_err_and(|reason| reason == background::UNTRUSTED));
        // The mark opens nothing to a request that is not the view's.
        launch.source = background::Source::Shell;
        let result = requested_launch(&launch.to_json());
        assert!(result.is_err_and(|reason| reason.contains("options")));
        // `--bg` has its own, after the worktree it asks for.
        for worktree in [&["-w", "tree"][..], &["-w"], &[]] {
            launch.options = [worktree, &["--launched", "--model", "m"]]
                .concat()
                .into_iter()
                .map(str::to_owned)
                .collect();
            let result = requested_launch(&launch.to_json());
            assert!(result.is_err_and(|reason| reason == background::UNTRUSTED));
        }
        launch.options = [background::DISPATCHED, "--model", "m"]
            .map(str::to_owned)
            .into();
        launch.source = background::Source::View;
        launch.options.remove(0);
        let result = requested_launch(&launch.to_json());
        assert!(result.is_err_and(|reason| reason.contains("options")));
    }

    /// The service would close the connection on a launch it does not read to its end, and the
    /// shell could only say that the pipe broke.
    #[test]
    fn a_launch_longer_than_the_service_reads_says_so() {
        let scratch = Scratch::new("long-launch");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let keys = Keys::load(&profile).unwrap();
        let _service = Listener::bind(&keys.pipe("control")).unwrap();
        let pid = std::process::id();
        let holder = json!({"pid": pid, "procStartFt": process::started(pid)});
        super::super::private::write(&profile.lock(), &holder.to_string()).unwrap();
        let mut launch = launch();
        launch.prompt = Some("a".repeat(8 << 20));
        let refused = dispatch(&profile, &launch).err();
        assert!(
            matches!(&refused, Some(Failure::Refused(why)) if why == TOO_LARGE),
            "{refused:?}"
        );
    }

    #[test]
    fn a_dispatch_acknowledgement_names_the_whole_session() {
        let launch = launch();
        let mut answer = json!({"ok":true,"op":"dispatch","pid":123,"short":launch.short(),
            "sessionId":launch.session_id});
        assert!(accepted(&launch, &answer).is_ok());
        answer["sessionId"] = "0c12c12c-1111-4222-8333-c12c12c00002".into();
        assert!(accepted(&launch, &answer).is_err());
        answer["sessionId"] = launch.session_id.clone().into();
        answer["op"] = "ping".into();
        assert!(accepted(&launch, &answer).is_err());
    }

    /// `list` and `kill` of a service that holds no Session (chunk-1wrt1neb.js): the list is
    /// empty, a malformed short is refused, and a well-formed one is ENOJOB with the reference's
    /// text.
    #[test]
    fn a_service_without_sessions_lists_none_and_stops_none() {
        let scratch = Scratch::new("kill-none");
        let profile = Profile {
            root: scratch.0.clone(),
        };
        let keys = Keys::load(&profile).unwrap();
        let control = keys.pipe("control");
        let auth = keys.control.clone();
        let log = Log(profile.log());
        let service = Service::new(profile, keys, std::process::id(), 0, log, None);
        let mut listener = Listener::bind(&control).unwrap();
        let mut ask = |mut request: Value| -> Value {
            request["proto"] = 1.into();
            request["auth"] = auth.clone().into();
            let mut client = Connection::connect(&control, Instant::now() + LINE_WAIT).unwrap();
            let connection = listener.accept().unwrap();
            thread::scope(|scope| {
                scope.spawn(|| service.serve(connection));
                client.send(&request).unwrap();
                serde_json::from_str(&client.receive(Instant::now() + LINE_WAIT).unwrap()).unwrap()
            })
        };
        assert_eq!(
            ask(json!({"op": "list"})),
            json!({"ok": true, "op": "list", "jobs": []})
        );
        for short in [json!("0C12C12C"), json!("0c12c12"), Value::Null] {
            let answer = ask(json!({"op": "kill", "short": short}));
            assert_eq!(answer["code"], "EUNKNOWN", "{answer}");
        }
        assert_eq!(
            ask(json!({"op": "kill", "short": "0c12c12c"})),
            json!({"ok": false, "code": "ENOJOB", "error": ENDED})
        );
    }
}
