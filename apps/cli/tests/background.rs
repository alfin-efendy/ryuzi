//! Background Sessions at seam AS4: a piped `--bg` launch in a temporary profile and Workspace,
//! the background service it starts or reuses, and the files and processes it leaves, against
//! tests/fixtures/background/bg-launch-piped.json and ADR 0091.
//!
//! Each test has its own profile, so its own service, and reaches no other. It ends the service
//! and the workers its profile records (daemon.lock and the roster, each process by its id and
//! start time) and checks that none of them is left; a guard does the same when a test fails.
#![cfg(windows)]

mod common;

use std::ffi::c_void;
use std::fs;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::mock::MockProvider;
use common::FreshDirs;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../tests/fixtures/background/bg-launch-piped.json");
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
const STARTING: &str = "Starting background service…\n";
const IDLE: &str = "(idle — send a prompt to start)";

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

/// The text of a recorded stream with the reference's name written as Ryuzi's (ADR 0003).
fn ryuzi(text: &Value) -> String {
    text.as_str().unwrap().replace("claude", "ryuzi")
}

/// The block `--bg` prints for `short` under `program`: the launch line, with `note` after the
/// id, and four hints, each command padded to 26 columns (chunk-06334fgv.js `pJt`, `padEnd(26)`).
fn block(program: &str, short: &str, note: Option<&str>) -> String {
    let hint = |command: String, what: &str| format!("  {command:<26}{what}\n");
    let note = note.map(|note| format!(" {note}")).unwrap_or_default();
    format!("backgrounded · {short}{note}\n")
        + &hint(format!("{program} agents"), "list sessions")
        + &hint(format!("{program} attach {short}"), "open in this terminal")
        + &hint(format!("{program} logs {short}"), "show recent output")
        + &hint(format!("{program} stop {short}"), "stop this session")
}

/// The recorded blocks follow the padding rule with an 8-character id in place of `{short}`.
#[test]
fn the_recorded_blocks_pad_each_hint_to_26_columns() {
    let fixture = fixture();
    let recorded = |text: &Value| text.as_str().unwrap().to_owned();
    let with_id = |note| block("claude", "0c12c12c", note).replace("0c12c12c", "{short}");
    assert_eq!(
        recorded(&fixture["expected"]["launches"][0]["stdoutUtf8"]),
        with_id(None)
    );
    assert_eq!(
        recorded(&fixture["negativePaths"][4]["stdoutUtf8"]),
        with_id(Some(IDLE))
    );
}

/// One run of a Client: its pid, status and both streams, read to their end.
struct Run {
    pid: u32,
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

/// A temporary profile and Workspace: the Workspace trusted, as the recording seeds it, and the
/// Provider variables pointing at a mock that must see no request.
struct Probe {
    dirs: FreshDirs,
    profile: PathBuf,
    workspace: PathBuf,
}

impl Probe {
    fn new() -> Probe {
        Probe::in_folders(None, None)
    }

    /// A probe whose profile and Workspace are the folders `profile` and `workspace` below the
    /// observed config folder and Workspace, when given.
    fn in_folders(profile: Option<&str>, workspace: Option<&str>) -> Probe {
        let dirs = FreshDirs::new();
        let profile = match profile {
            Some(name) => dirs.dir("config").join(name),
            None => dirs.dir("config").to_path_buf(),
        };
        let workspace = match workspace {
            Some(name) => dirs.workspace.join(name),
            None => dirs.workspace.clone(),
        };
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(&workspace).unwrap();
        let key = workspace.to_string_lossy().replace('\\', "/");
        let state = serde_json::json!({"projects": {key: {"hasTrustDialogAccepted": true}}});
        fs::write(profile.join(".ryuzi.json"), state.to_string()).unwrap();
        Probe {
            dirs,
            profile,
            workspace,
        }
    }

    fn command(&self, cwd: &Path, args: &[&str], mock: &MockProvider) -> Command {
        let mut command = self.dirs.command(args);
        command
            .current_dir(cwd)
            .env("RYUZI_CONFIG_DIR", &self.profile)
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_BASE_URL", mock.base_url());
        command
    }

    /// Runs `--bg` with `args` in the Workspace.
    fn bg(&self, args: &[&str], mock: &MockProvider) -> Run {
        run(self.command(&self.workspace, args, mock))
    }

    fn read(&self, path: &str) -> Value {
        let path = self.profile.join(path);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        serde_json::from_str(&text).unwrap()
    }

    fn exists(&self, path: &str) -> bool {
        self.profile.join(path).exists()
    }

    fn entries(&self) -> Vec<String> {
        common::entries_of(&self.profile)
    }

    fn mock(&self) -> MockProvider {
        MockProvider::start(self.dirs.harness(), "unused")
    }
}

/// Starts the Client `command` with stdin a pipe closed at once, and waits for it. Both streams
/// must reach end of file once it has exited: a process it left behind holds neither.
fn run(mut command: Command) -> Run {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdin.take());
    let (sender, streams) = mpsc::channel();
    let mut readers: Vec<(usize, Box<dyn Read + Send>)> = vec![
        (0, Box::new(child.stdout.take().unwrap())),
        (1, Box::new(child.stderr.take().unwrap())),
    ];
    for (index, mut stream) in readers.drain(..) {
        let sender = sender.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            let _ = sender.send((index, bytes));
        });
    }
    let deadline = Instant::now() + Duration::from_secs(90);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("the Client did not end within 90 s");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let mut texts = [String::new(), String::new()];
    for _ in 0..2 {
        let (index, bytes) = streams
            .recv_timeout(Duration::from_secs(10))
            .expect("a standard stream stayed open after the Client exited");
        texts[index] = String::from_utf8(bytes).unwrap();
    }
    let [stdout, stderr] = texts;
    Run {
        pid: child.id(),
        status,
        stdout,
        stderr,
    }
}

/// The short id of a printed block.
fn short_of(stdout: &str) -> String {
    let line = stdout.lines().next().unwrap_or_default();
    let short = line.strip_prefix("backgrounded · ").unwrap_or_default();
    let short = short.split(' ').next().unwrap();
    assert!(
        short.len() == 8 && short.chars().all(|c| c.is_ascii_hexdigit()),
        "no short id in {stdout:?}"
    );
    short.to_owned()
}

fn is_uuid(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && value.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .unwrap_or_else(|| panic!("not a number: {value}"))
}

/// The processes a profile records, as Windows names them: by id and start time.
mod processes {
    use super::*;

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const WAIT_OBJECT_0: u32 = 0;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut u64,
            exit: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from OpenProcess and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// The process `pid` names with its start time, when it still exists.
    fn open(pid: u32) -> Option<(Handle, u64)> {
        let access = SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: OpenProcess takes plain values and returns a handle or null.
        let handle = unsafe { OpenProcess(access, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let handle = Handle(handle);
        let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: the handle is open and the four pointers are valid for writes.
        let ok =
            unsafe { GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user) };
        (ok != 0).then_some((handle, creation))
    }

    /// The start time of the running process `pid`.
    pub fn started(pid: u32) -> Option<u64> {
        let (handle, started) = open(pid)?;
        // SAFETY: the handle is open; a zero wait only polls.
        (unsafe { WaitForSingleObject(handle.0, 0) } != WAIT_OBJECT_0).then_some(started)
    }

    /// Whether the process that `pid` named when it started at `started` still runs.
    pub fn running(pid: u32, started: u64) -> bool {
        self::started(pid) == Some(started)
    }

    /// Ends the process that `pid` named when it started at `started`, if it still runs, and
    /// waits up to 10 s for it to be gone. True once it is gone.
    pub fn end(pid: u32, started: u64) -> bool {
        let Some((handle, start)) = open(pid) else {
            return true;
        };
        if start != started {
            return true;
        }
        // SAFETY: the handle is open with terminate and synchronize access.
        unsafe {
            if WaitForSingleObject(handle.0, 0) != WAIT_OBJECT_0 {
                TerminateProcess(handle.0, 1);
            }
            WaitForSingleObject(handle.0, 10_000) == WAIT_OBJECT_0
        }
    }

    /// Waits up to `limit` for the process `pid` names, when it started at `started`, to end.
    pub fn ends_within(pid: u32, started: u64, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        while running(pid, started) {
            if Instant::now() > deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }
}

/// The service and the workers a profile records, ended when the test leaves its scope: only
/// processes this test's profile names, each checked by its start time before it is ended.
struct Owned {
    profile: PathBuf,
    recorded: Vec<(u32, u64)>,
}

impl Owned {
    fn new(probe: &Probe) -> Owned {
        Owned {
            profile: probe.profile.clone(),
            recorded: Vec::new(),
        }
    }

    /// Adds the processes the profile names now: the lock's holder and each roster worker.
    fn record(&mut self) {
        let read = |path: &str| -> Option<Value> {
            serde_json::from_str(&fs::read_to_string(self.profile.join(path)).ok()?).ok()
        };
        let mut found = Vec::new();
        if let Some(lock) = read("daemon.lock") {
            found.extend(lock["pid"].as_u64().zip(lock["procStartFt"].as_u64()));
        }
        if let Some(roster) = read("daemon/roster.json") {
            for worker in roster["workers"]
                .as_object()
                .into_iter()
                .flat_map(|w| w.values())
            {
                found.extend(worker["pid"].as_u64().zip(worker["procStart"].as_u64()));
            }
        }
        for (pid, started) in found {
            let process = (pid as u32, started);
            if !self.recorded.contains(&process) {
                self.recorded.push(process);
            }
        }
    }

    /// Ends every recorded process and fails unless each is gone afterwards.
    fn end(mut self) {
        self.record();
        let left: Vec<_> = (self.recorded.iter())
            .filter(|(pid, started)| !processes::end(*pid, *started))
            .collect();
        assert!(left.is_empty(), "processes left running: {left:?}");
        assert!(
            (self.recorded.iter()).all(|(pid, started)| !processes::running(*pid, *started)),
            "a recorded process still runs"
        );
        self.recorded.clear();
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        self.record();
        for (pid, started) in &self.recorded {
            processes::end(*pid, *started);
        }
    }
}

/// Build with `cargo build --locked --bin ryuzi` and save that binary as ryuzi-published.exe
/// beside it before running this test. Cargo enables the engine's testing feature for AS4.
#[test]
#[ignore = "requires the separate binary built without dev-dependencies"]
fn published_cli_keeps_background_launches_unsupported() {
    let binary = Path::new(env!("CARGO_BIN_EXE_ryuzi")).with_file_name("ryuzi-published.exe");
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let before = probe.entries();
    for args in [
        &["--bg", "Say hello."][..],
        &["--background"],
        &["--bg", "-p", "Say hello."],
        &[
            "daemon",
            "run",
            "--origin",
            "transient",
            "--spawned-by",
            "{}",
        ],
        &["--bg-pty-host", "pipe", "200", "50", "--", "ryuzi"],
    ] {
        let mut command = probe.dirs.command_of(&binary, args);
        command.env("RYUZI_CONFIG_DIR", &probe.profile);
        let result = run(command);
        assert_eq!(result.status.code(), Some(1), "{args:?}");
        assert_eq!(result.stderr, "ryuzi: unsupported invocation\n", "{args:?}");
        assert_eq!(result.stdout, "");
        assert_eq!(probe.entries(), before);
    }
    owned.end();
}

#[test]
fn a_second_service_exits_when_the_lock_is_held() {
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let first = probe.bg(&["--bg", "Say hello."], &mock);
    assert!(first.status.success(), "{}", first.stderr);
    let lock = probe.read("daemon.lock");
    let other = probe.bg(
        &[
            "daemon",
            "run",
            "--origin",
            "transient",
            "--spawned-by",
            "{}",
        ],
        &mock,
    );
    assert!(other.status.success());
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    assert!(log.contains(&format!(
        "service {} found daemon.lock held by another service; exiting",
        other.pid
    )));
    assert_eq!(probe.read("daemon.lock"), lock);
    let warm = probe.bg(&["--bg", "Still there?"], &mock);
    assert!(warm.status.success() && warm.stderr.is_empty());
    assert_eq!(probe.read("daemon.lock"), lock);
    assert!(mock.finish().is_empty());
    owned.end();
}

#[test]
fn a_registration_write_failure_does_not_transfer_the_session() {
    for file in ["daemon/roster.json", "daemon.status.json"] {
        let probe = Probe::new();
        let owned = Owned::new(&probe);
        let mock = probe.mock();
        let first = probe.bg(&["--bg", "Say hello."], &mock);
        assert!(first.status.success(), "{}", first.stderr);
        let before = probe.entries();
        let roster = probe.read("daemon/roster.json");
        let status = probe.read("daemon.status.json");
        // Prevent replacement while the next launch tries to register its worker.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(probe.profile.join(file))
            .unwrap();
        let second = probe.bg(&["--bg", "Another session."], &mock);
        drop(held);
        assert_eq!(second.status.code(), Some(1), "{file}: {}", second.stdout);
        assert_eq!(second.stdout, "");
        assert!(second.stderr.contains("register"), "{}", second.stderr);
        assert_eq!(probe.entries(), before);
        assert_eq!(probe.read("daemon/roster.json"), roster);
        assert_eq!(
            probe.read("daemon.status.json")["workers"],
            status["workers"]
        );
        assert!(mock.finish().is_empty());
        owned.end();
    }
}

/// The recorded roster has dispatch.launch.args and no extra copy of the command.
#[test]
fn the_roster_keeps_the_workers_arguments_only_in_the_dispatch() {
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let prompt = r#"Say "hi" to C:\Program Files\a & b, then 'stop'."#;
    let run = probe.bg(&["--bg", prompt], &mock);
    let short = short_of(&run.stdout);
    let roster = probe.read("daemon/roster.json");
    let worker = &roster["workers"][&short];
    assert_eq!(worker["dispatch"]["launch"]["args"][2], prompt);
    assert!(worker.get("command").is_none());
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4 against `negativePaths[0]`: `--bg` with `-p`, in both orders, refuses with the recorded
/// conflict and exit 1 before anything starts.
#[test]
fn bg_and_print_conflict_in_either_order() {
    let fixture = fixture();
    let case = &fixture["negativePaths"][0];
    for argv in [&case["argv"], &case["alsoArgv"]] {
        let probe = Probe::new();
        let owned = Owned::new(&probe);
        let mock = probe.mock();
        let before = probe.entries();
        let argv: Vec<&str> = argv
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let run = probe.bg(&argv, &mock);
        assert_eq!(run.stderr, ryuzi(&case["stderrUtf8"]), "{argv:?}");
        assert_eq!(run.stdout, case["stdoutUtf8"].as_str().unwrap());
        assert_eq!(run.status.code(), Some(1));
        assert_eq!(probe.entries(), before, "a refused launch left an effect");
        assert!(mock.finish().is_empty());
        owned.end();
    }
}

/// AS4 against `negativePaths[2]`: a Workspace without a trust record is refused, and no
/// service is started and no job is written.
#[test]
fn an_untrusted_workspace_is_refused_without_starting_anything() {
    let fixture = fixture();
    let case = &fixture["negativePaths"][2];
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let untrusted = probe.dirs.harness().join("ws2");
    fs::create_dir(&untrusted).unwrap();
    let before = probe.entries();
    let run = run(probe.command(&untrusted, &["--bg", "Say hello."], &mock));
    let expected = ryuzi(&case["stderrUtf8"]).replace("{ws2}", &untrusted.to_string_lossy());
    assert_eq!(run.stderr, expected);
    assert_eq!(run.stdout, "");
    assert_eq!(run.status.code(), Some(1));
    assert_eq!(probe.entries(), before, "the refused launch left an effect");
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4 against `negativePaths[3]`: `--session-id` is ignored with the recorded warning, and the
/// Session gets a fresh id.
#[test]
fn a_session_id_is_ignored_with_a_warning_and_a_fresh_id() {
    let fixture = fixture();
    let case = &fixture["negativePaths"][3];
    let given = "0c12c12c-1111-4222-8333-c12c12c00001";
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = probe.bg(&["--bg", "--session-id", given, "Say hello."], &mock);
    owned.record();
    assert_eq!(run.stderr, ryuzi(&case["stderrUtf8"]));
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    assert_eq!(run.stdout, block("ryuzi", &short, None));
    assert_ne!(short, &given[..8]);
    let job = probe.read(&format!("jobs/{short}/state.json"));
    let session = job["sessionId"].as_str().unwrap();
    assert!(is_uuid(session) && session.starts_with(&short) && session != given);
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4 against `expected.launches`, `expected.profile.afterClient` and `expected.processes[0]`:
/// the first launch starts the transient service, which outlives the Client and keeps its lock,
/// log and status; the Session is acknowledged with one job and one worker before the block is
/// printed; a second launch reuses the same service without a word on stderr. No request reaches
/// the Provider, and no journal is written: the Client is no writer of the Session.
#[test]
fn a_first_launch_starts_the_service_and_a_warm_launch_reuses_it() {
    let fixture = fixture();
    let launches = &fixture["expected"]["launches"];
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();

    let first = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert_eq!(first.stderr, ryuzi(&launches[0]["stderrUtf8"]));
    assert_eq!(first.status.code(), Some(0));
    let short = short_of(&first.stdout);
    assert_eq!(first.stdout, block("ryuzi", &short, None));

    // The lock names a live service, started for this Client in this Workspace.
    let lock = probe.read("daemon.lock");
    let service = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
    assert!(
        processes::running(service.0, service.1),
        "the service did not outlive the Client"
    );
    assert_eq!(lock["origin"], "transient");
    let spawned_by = &lock["spawnedBy"];
    assert_eq!(spawned_by["label"], "ryuzi --bg");
    assert_eq!(
        spawned_by["cwd"],
        probe.workspace.to_string_lossy().as_ref()
    );
    assert_eq!(number(&spawned_by["pid"]), u64::from(first.pid));
    assert_eq!(lock["version"], env!("CARGO_PKG_VERSION"));
    let log = PathBuf::from(lock["logPath"].as_str().unwrap());
    assert_eq!(log, probe.profile.join("daemon.log"));
    let status_file = PathBuf::from(lock["jsonPath"].as_str().unwrap());
    assert_eq!(status_file, probe.profile.join("daemon.status.json"));
    let status = probe.read("daemon.status.json");
    assert_eq!(number(&status["supervisorPid"]), u64::from(service.0));
    assert_eq!(number(&status["supervisorProcStart"]), service.1);
    let nonce = fs::read_to_string(probe.profile.join("daemon/pipe.key")).unwrap();
    assert!(nonce.len() == 16 && nonce.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    assert!(probe.exists("daemon/control.key"));

    // One job and one worker for the Session.
    let job = probe.read(&format!("jobs/{short}/state.json"));
    let session = job["sessionId"].as_str().unwrap().to_owned();
    assert!(is_uuid(&session) && session.starts_with(&short), "{job}");
    assert_eq!(job["short"], short.as_str());
    assert_eq!(job["resumeSessionId"], session.as_str());
    assert_eq!(job["cwd"], probe.workspace.to_string_lossy().as_ref());
    assert_eq!(job["intent"], "Say hello.");
    assert_eq!(job["state"], "working");
    assert_eq!(job["detail"], "starting…");
    assert_eq!(job["tempo"], "active");
    assert_eq!(job["template"], "bg");
    assert_eq!(job["backend"], "daemon");
    let roster = probe.read("daemon/roster.json");
    let worker = &roster["workers"][&short];
    let worker_process = (number(&worker["pid"]) as u32, number(&worker["procStart"]));
    assert!(processes::running(worker_process.0, worker_process.1));
    assert_eq!(worker["sessionId"], session.as_str());
    assert_eq!(worker["attempt"], 1);
    let command = worker["dispatch"]["launch"]["args"].as_array().unwrap();
    assert_eq!(
        command[..],
        [
            Value::from("--session-id"),
            Value::from(session.as_str()),
            Value::from("Say hello.")
        ]
    );
    let pid_file = fs::read_to_string(probe.profile.join(format!("daemon/pty-pids/{short}.pid")));
    assert_eq!(pid_file.unwrap().trim(), worker_process.0.to_string());
    let log_text = fs::read_to_string(&log).unwrap();
    assert!(
        log_text.contains(&format!("bg dispatched {short}")),
        "{log_text}"
    );
    assert!(!probe.exists("projects"), "a journal was written");

    let second = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert_eq!(second.stderr, launches[1]["stderrUtf8"].as_str().unwrap());
    assert_eq!(second.status.code(), Some(0));
    let other = short_of(&second.stdout);
    assert_ne!(other, short);
    assert_eq!(second.stdout, block("ryuzi", &other, None));
    let lock = probe.read("daemon.lock");
    assert_eq!(
        number(&lock["pid"]) as u32,
        service.0,
        "a second service was started"
    );
    let roster = probe.read("daemon/roster.json");
    assert_eq!(roster["workers"].as_object().unwrap().len(), 2);
    assert!(probe.exists(&format!("jobs/{other}/state.json")));
    assert!(mock.finish().is_empty(), "a request reached the Provider");
    owned.end();
}

/// AS4 against `negativePaths[4]` after a warm start: `--bg` without a prompt starts an idle
/// Session, printed with the idle note, whose job waits for a prompt.
#[test]
fn a_launch_without_a_prompt_starts_an_idle_session() {
    let fixture = fixture();
    let case = &fixture["negativePaths"][4];
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let first = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert_eq!(first.status.code(), Some(0), "{}", first.stderr);
    let idle = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(idle.stderr, case["stderrUtf8"].as_str().unwrap());
    assert_eq!(idle.status.code(), Some(0));
    let short = short_of(&idle.stdout);
    assert_eq!(idle.stdout, block("ryuzi", &short, Some(IDLE)));
    let job = probe.read(&format!("jobs/{short}/state.json"));
    assert_eq!(job["detail"], IDLE);
    assert_eq!(job["intent"], "");
    assert_eq!(job["tempo"], "blocked");
    let roster = probe.read("daemon/roster.json");
    let command = roster["workers"][&short]["dispatch"]["launch"]["args"]
        .as_array()
        .unwrap();
    assert_eq!(command.len(), 2, "a prompt was passed: {command:?}");
    assert!(mock.finish().is_empty());
    owned.end();
}

/// A prompt with quotes, backslashes and spaces, a Workspace and a profile whose paths hold
/// spaces: each reaches the service and the Session's worker unchanged.
#[test]
fn quoted_prompt_text_and_paths_with_spaces_reach_the_session_unchanged() {
    let prompt = r#"Say "hi" to C:\Program Files\a & b, then 'stop'."#;
    let probe = Probe::in_folders(Some("my profile"), Some("my work space"));
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = probe.bg(&["--bg", prompt], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    let workspace = probe.workspace.to_string_lossy().into_owned();
    assert_eq!(
        probe.read("daemon.lock")["spawnedBy"]["cwd"],
        workspace.as_str()
    );
    let job = probe.read(&format!("jobs/{short}/state.json"));
    assert_eq!(job["intent"], prompt);
    assert_eq!(job["cwd"], workspace.as_str());
    let roster = probe.read("daemon/roster.json");
    let worker = &roster["workers"][&short];
    assert_eq!(worker["cwd"], workspace.as_str());
    let command = worker["dispatch"]["launch"]["args"].as_array().unwrap();
    assert_eq!(command.last().unwrap(), prompt);
    assert!(mock.finish().is_empty());
    owned.end();
}

/// Prompts that a Windows command line could split or expand: each reaches the worker as the one
/// last argument it confirms, never as a further argument or an option.
#[test]
fn awkward_prompts_reach_the_worker_as_one_argument() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    for args in [
        &["--bg", r#"two words "quoted" and a trailing backslash\"#][..],
        &["--bg", r"C:\folder\"],
        &["--bg", "%PATH% and %USERPROFILE%"],
        &["--bg", "first line\nsecond line --model x"],
        &["--bg", "--", "--model sonnet"],
    ] {
        let prompt = *args.last().unwrap();
        let run = probe.bg(args, &mock);
        owned.record();
        assert_eq!(run.status.code(), Some(0), "{prompt:?}: {}", run.stderr);
        let short = short_of(&run.stdout);
        assert_eq!(
            probe.read(&format!("jobs/{short}/state.json"))["intent"],
            prompt
        );
        let roster = probe.read("daemon/roster.json");
        let launched = &roster["workers"][&short]["dispatch"]["launch"]["args"];
        assert_eq!(launched.as_array().unwrap().len(), 3, "{launched}");
        assert_eq!(launched[2], prompt);
    }
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4 for the race of two cold Clients: both are acknowledged by one service, whichever
/// service they started loses the lock and ends, and a warm launch reuses the winner.
#[test]
fn two_cold_clients_share_one_service() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let clients: Vec<_> = (0..2)
        .map(|_| {
            let command = probe.command(&probe.workspace, &["--bg", "Say hello."], &mock);
            thread::spawn(move || run(command))
        })
        .collect();
    let runs: Vec<Run> = clients.into_iter().map(|c| c.join().unwrap()).collect();
    owned.record();
    let mut shorts = Vec::new();
    for run in &runs {
        assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
        assert!(
            run.stderr == STARTING || run.stderr.is_empty(),
            "{:?}",
            run.stderr
        );
        shorts.push(short_of(&run.stdout));
    }
    assert!(runs.iter().any(|run| run.stderr == STARTING));
    assert_ne!(shorts[0], shorts[1]);
    let lock = probe.read("daemon.lock");
    let service = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
    assert!(processes::running(service.0, service.1));
    // Every other service that started for this profile ended on its own.
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    for line in log
        .lines()
        .filter(|line| line.contains("found daemon.lock held by another service"))
    {
        let pid: u32 = line
            .split("service ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .and_then(|pid| pid.parse().ok())
            .unwrap_or_else(|| panic!("no pid in {line:?}"));
        if let Some(started) = processes::started(pid) {
            // A pid alone cannot establish ownership after reuse. Only observe this exit.
            assert!(
                processes::ends_within(pid, started, Duration::from_secs(10)),
                "the losing service {pid} still runs"
            );
        }
    }
    let roster = probe.read("daemon/roster.json");
    for short in &shorts {
        assert!(
            roster["workers"].get(short).is_some(),
            "{short} has no worker"
        );
    }
    let warm = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert_eq!(warm.stderr, "");
    assert_eq!(warm.status.code(), Some(0));
    assert_eq!(number(&probe.read("daemon.lock")["pid"]) as u32, service.0);
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AC3: `RYUZI_DAEMON_COLD_START=ask` starts a transient service, as the reference does while
/// its installer is off (chunk-1wrt1neb.js `$t`).
#[test]
fn ask_starts_a_transient_service() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let mut command = probe.command(&probe.workspace, &["--bg", "Say hello."], &mock);
    command.env("RYUZI_DAEMON_COLD_START", "ask");
    let run = run(command);
    owned.record();
    assert_eq!(run.stderr, STARTING);
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(probe.read("daemon.lock")["origin"], "transient");
    assert!(mock.finish().is_empty());
    owned.end();
}

/// A lock whose holder is gone is taken over by a new service.
#[test]
fn a_stale_lock_is_taken_over() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let mut gone = Command::new("cmd.exe")
        .args(["/d", "/c", "exit 0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stale = gone.id();
    gone.wait().unwrap();
    let record = serde_json::json!({"pid": stale, "procStartFt": 1, "origin": "transient"});
    fs::write(probe.profile.join("daemon.lock"), record.to_string()).unwrap();
    let run = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert_eq!(run.stderr, STARTING);
    assert_eq!(run.status.code(), Some(0));
    let lock = probe.read("daemon.lock");
    assert_ne!(number(&lock["pid"]) as u32, stale);
    assert!(processes::running(
        number(&lock["pid"]) as u32,
        number(&lock["procStartFt"])
    ));
    assert!(mock.finish().is_empty());
    owned.end();
}

/// The profile after a launch the service did not take: no job, no worker and no roster entry.
fn nothing_transferred(probe: &Probe) {
    let jobs = probe.profile.join("jobs");
    let jobs = fs::read_dir(&jobs)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(jobs, 0, "a job was kept");
    if probe.exists("daemon/roster.json") {
        let roster = probe.read("daemon/roster.json");
        assert!(
            roster["workers"].as_object().is_none_or(|w| w.is_empty()),
            "{roster}"
        );
    }
    let pids = fs::read_dir(probe.profile.join("daemon/pty-pids"));
    assert_eq!(pids.map(|entries| entries.count()).unwrap_or(0), 0);
}

/// Runs `--bg "Say hello."` with the service's fault `fault` (RYUZI_TEST_DAEMON_FAULT).
fn faulty(probe: &Probe, fault: &str, mock: &MockProvider) -> Run {
    let mut command = probe.command(&probe.workspace, &["--bg", "Say hello."], mock);
    command.env("RYUZI_TEST_DAEMON_FAULT", fault);
    run(command)
}

#[test]
fn the_service_inherits_no_client_file_handle() {
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = faulty(&probe, "handle", &mock);
    assert!(run.status.success(), "{}", run.stderr);
    // The Client marked this exclusive file inheritable. It must close with the Client.
    fs::remove_file(probe.profile.join("client-only")).unwrap();
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4, an injected fault (unmeasured): the worker cannot start, so the service refuses the
/// launch; the Client says why, fails, and keeps the Session.
#[test]
fn a_worker_that_cannot_start_leaves_the_session_with_the_client() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = faulty(&probe, "worker", &mock);
    owned.record();
    assert!(
        run.stderr
            .starts_with(&format!("{STARTING}Couldn't start the session — ")),
        "{:?}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    assert_eq!(run.status.code(), Some(1));
    nothing_transferred(&probe);
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4, an injected fault (unmeasured): the service exits before it answers; the Client says
/// so and fails, and nothing is left.
#[test]
fn a_service_that_fails_to_start_is_reported() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = faulty(&probe, "service", &mock);
    owned.record();
    assert_eq!(
        run.stderr,
        format!("{STARTING}Couldn't start the background service: it exited with status 1 before it answered.\n")
    );
    assert_eq!(run.stdout, "");
    assert_eq!(run.status.code(), Some(1));
    nothing_transferred(&probe);
    assert!(mock.finish().is_empty());
    owned.end();
}

/// AS4, an injected fault (unmeasured): the service takes the request and never answers; the
/// Client gives up, says so and fails, and the service keeps no job and no worker for it.
#[test]
fn a_silent_service_is_not_reported_as_backgrounded() {
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let started = Instant::now();
    let run = faulty(&probe, "silent", &mock);
    owned.record();
    assert!(started.elapsed() >= Duration::from_secs(6));
    assert_eq!(
        run.stderr,
        format!("{STARTING}The background service didn't acknowledge the session within 6 seconds, so it was not started in the background.\n")
    );
    assert_eq!(run.stdout, "");
    assert_eq!(run.status.code(), Some(1));
    nothing_transferred(&probe);
    assert!(mock.finish().is_empty());
    owned.end();
}
