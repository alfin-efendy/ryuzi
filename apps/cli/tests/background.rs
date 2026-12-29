//! Background Sessions at seam AS4: a piped `--bg` launch in a temporary profile and Workspace,
//! the background service it starts or reuses, and the files and processes it leaves, against
//! tests/fixtures/background/bg-launch-piped.json and ADR 0089.
//!
//! Each test has its own profile, so its own service, and reaches no other. It ends the service
//! and the workers its profile records (daemon.lock and the roster, each process by its id and
//! start time), with the pseudo-console and the Session's process beneath each worker, and checks
//! that none of them is left; a guard does the same when a test fails.
#![cfg(windows)]

#[path = "background/attach.rs"]
mod attach;
mod common;
#[allow(dead_code, reason = "shared with the safe mode tests")]
#[path = "common/customized.rs"]
mod customized;
#[path = "background/disabled.rs"]
mod disabled;
#[path = "background/fence.rs"]
mod fence;
#[path = "background/isolation.rs"]
mod isolation;
#[path = "background/limit.rs"]
mod limit;
#[path = "background/logs.rs"]
mod logs;
#[path = "background/messaging.rs"]
mod messaging;
#[path = "background/options.rs"]
mod options;
#[path = "background/remove.rs"]
mod remove;
#[path = "background/reply.rs"]
mod reply;
#[path = "background/report.rs"]
mod report;
#[path = "background/respawn.rs"]
mod respawn;
#[path = "background/restart.rs"]
mod restart;
#[path = "background/resume.rs"]
mod resume;
#[path = "background/safe_mode.rs"]
mod safe_mode;
#[path = "background/slash.rs"]
mod slash;
#[path = "background/worktree.rs"]
mod worktree;

use std::ffi::c_void;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::mock::MockProvider;
use common::FreshDirs;
use serde_json::{json, Value};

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

/// One run of a Client: its pid, status, the time it exited as Windows recorded it (milliseconds
/// since the epoch) and both streams, read to their end.
struct Run {
    pid: u32,
    status: ExitStatus,
    exited: u64,
    stdout: String,
    stderr: String,
}

/// A temporary profile and Workspace: the Workspace trusted, as the recording seeds it, and the
/// Provider variables pointing at a mock.
struct Probe {
    dirs: FreshDirs,
    profile: PathBuf,
    workspace: PathBuf,
    /// The Provider key of each launch.
    key: &'static str,
}

impl Probe {
    fn new() -> Probe {
        Probe::in_folders(None, None)
    }

    /// A probe whose profile is seeded as the recording seeds it, so a background Session's
    /// shell opens without a dialog: onboarding completed, the dummy key approved and the
    /// Workspace trusted (bg-launch-piped.json, conditions).
    fn seeded() -> Probe {
        let mut probe = Probe::new();
        let key = probe.workspace.to_string_lossy().replace('\\', "/");
        let state = json!({
            "hasCompletedOnboarding": true,
            "customApiKeyResponses": {"approved": [common::shell::KEY_FINGERPRINT], "rejected": []},
            "projects": {key: {"hasTrustDialogAccepted": true}},
        });
        fs::write(probe.profile.join(".ryuzi.json"), state.to_string()).unwrap();
        probe.key = common::shell::DUMMY_KEY;
        probe
    }

    /// A probe that reads the profile and the Workspace of a shell on a pseudo console.
    fn beside(profile: &Path, workspace: &Path) -> Probe {
        Probe {
            dirs: FreshDirs::new(),
            profile: profile.to_path_buf(),
            workspace: workspace.to_path_buf(),
            key: DUMMY_KEY,
        }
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
            key: DUMMY_KEY,
        }
    }

    /// The environment of bg-launch-piped.json's runs: the Provider at the mock, which also
    /// refuses every other connection as the proxy, no nonessential traffic and a minimal PATH.
    fn command(&self, cwd: &Path, args: &[&str], mock: &MockProvider) -> Command {
        self.command_of(Path::new(env!("CARGO_BIN_EXE_ryuzi")), cwd, args, mock)
    }

    /// [`Probe::command`] with the executable `program`.
    fn command_of(
        &self,
        program: &Path,
        cwd: &Path,
        args: &[&str],
        mock: &MockProvider,
    ) -> Command {
        let mut command = self.dirs.command_of(program, args);
        command
            .current_dir(cwd)
            .env("RYUZI_CONFIG_DIR", &self.profile)
            .env("ANTHROPIC_API_KEY", self.key)
            .env("ANTHROPIC_MODEL", MAIN_MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("HTTPS_PROXY", mock.base_url())
            .env("HTTP_PROXY", mock.base_url())
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("DISABLE_TELEMETRY", "1")
            .env("DISABLE_AUTOUPDATER", "1")
            .env("PATH", r"C:\Windows\System32;C:\Windows");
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

    /// The recording's mock: each request for the main Model is held and released one event
    /// per tick, and every other request gets the label reply at once.
    fn held_mock(&self) -> MockProvider {
        MockProvider::start_with(
            self.dirs.harness(),
            &[
                "--manual-ticks",
                "--target-model",
                MAIN_MODEL,
                "--reply",
                "Probe greeting",
                "--respond",
                "reply:Hello from the mock.",
            ],
        )
    }

    /// The registration `sessions/<pid>.json` of the Session of the job `short`, once written.
    fn session(&self, short: &str) -> Option<Value> {
        let entries = fs::read_dir(self.profile.join("sessions")).ok()?;
        entries
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .find(|record| record["jobId"] == short)
    }

    /// The Session journal of `session` in the profile, once written.
    fn journal(&self, session: &str) -> Option<String> {
        let projects = fs::read_dir(self.profile.join("projects")).ok()?;
        projects
            .flatten()
            .map(|project| project.path().join(format!("{session}.jsonl")))
            .find_map(|path| fs::read_to_string(path).ok())
    }

    /// Sends `request` with the profile's control key on its service's control pipe and returns
    /// the answer.
    fn control(&self, request: Value) -> Value {
        self.control_open(request).0
    }

    fn control_open(&self, mut request: Value) -> (Value, fs::File) {
        let key = |name: &str| fs::read_to_string(self.profile.join("daemon").join(name)).unwrap();
        let name = format!(r"\\.\pipe\ryuzi-daemon-{}-control", key("pipe.key").trim());
        request["proto"] = 1.into();
        request["auth"] = key("control.key").trim().into();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut pipe = loop {
            match fs::OpenOptions::new().read(true).write(true).open(&name) {
                Ok(pipe) => break pipe,
                Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
                Err(error) => panic!("the control pipe: {error}"),
            }
        };
        writeln!(pipe, "{request}").unwrap();
        let mut line = String::new();
        BufReader::new(&pipe).read_line(&mut line).unwrap();
        (serde_json::from_str(&line).unwrap(), pipe)
    }

    /// The output of the Session `short`'s pseudo-console that its service has kept.
    fn screen_output(&self, short: &str) -> String {
        let answer = self.control(json!({"op": "terminal", "short": short}));
        assert_eq!(answer["ok"], true, "{answer}");
        answer["output"].as_str().unwrap().to_owned()
    }
}

/// The text of a console's output: each cursor step forward (`ESC [ n C`) as that many spaces,
/// each line break kept, and every other control sequence left out.
fn text_of(output: &str) -> String {
    let mut text = String::new();
    let mut chars = output.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    let mut parameters = String::new();
                    while let Some(&next) = chars.peek() {
                        chars.next();
                        if ('@'..='~').contains(&next) {
                            if next == 'C' {
                                let steps = parameters.parse().unwrap_or(1);
                                text.extend(std::iter::repeat_n(' ', steps));
                            }
                            break;
                        }
                        parameters.push(next);
                    }
                }
                Some(']') => {
                    while let Some(next) = chars.next() {
                        if next == '\u{7}'
                            || (next == '\u{1b}' && chars.next_if_eq(&'\\').is_some())
                        {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {}
            c => text.push(c),
        }
    }
    text
}

/// The rows a Session's console output draws at its 200x50, one to a line. A console writes no
/// cell that already holds its character, so a sentence drawn over other text is whole on the
/// screen only, not in the output's text. `folder` takes the capture tool's file.
fn screen_of(output: &str, folder: &Path) -> String {
    let screen = common::shell::rendered(output.as_bytes(), (200, 50), folder);
    (0..50)
        .map(|index| common::shell::row(&screen, index))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The longest run of the rule character `─` in `text`: a rule spans the console's width.
fn longest_rule(text: &str) -> usize {
    (text.split(|c| c != '─'))
        .map(|run| run.chars().count())
        .max()
        .unwrap_or(0)
}

/// The Model the Turn's requests name (bg-launch-piped.json, conditions).
const MAIN_MODEL: &str = "claude-opus-5-5";

/// The requests the mock has logged for the main Model: the Turns' requests, by their bodies.
fn main_requests(mock: &MockProvider) -> Vec<Value> {
    (mock.log().iter())
        .filter(|record| record["type"].str() == "request")
        .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
        .filter(|body| body["model"] == MAIN_MODEL)
        .collect()
}

/// Waits up to `limit` for `check` to give a value.
fn wait_for<T>(limit: Duration, what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(Instant::now() < deadline, "{what} within {limit:?}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// The text of the last user message of a Messages request.
fn last_user_text(request: &Value) -> String {
    let message = (request["messages"].as_array().unwrap().iter())
        .rfind(|message| message["role"] == "user")
        .unwrap();
    match &message["content"] {
        Value::String(text) => text.clone(),
        content => (content.as_array().unwrap().iter())
            .rev()
            .find_map(|block| block["text"].as_str())
            .unwrap_or_default()
            .to_owned(),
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
        exited: processes::exit_time(&child),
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

    const SNAPSHOT_PROCESSES: u32 = 0x0000_0002;

    /// PROCESSENTRY32W.
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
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
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
    }

    /// A process held open from before it ran, so that its exit code can be read once it ends.
    pub struct Held(Handle);

    /// Holds the process `pid` names, when it started at `started`.
    pub fn hold(pid: u32, started: u64) -> Held {
        let (handle, start) = open(pid).expect("the process to hold");
        assert_eq!(start, started, "the process to hold was replaced");
        Held(handle)
    }

    impl Held {
        /// The exit code of the held process once it ended within `limit`.
        pub fn code(&self, limit: Duration) -> Option<u32> {
            let mut code = 0;
            // SAFETY: the handle is open with synchronize and query access, and `code` is
            // valid for writes.
            unsafe {
                (WaitForSingleObject(self.0 .0, limit.as_millis() as u32) == WAIT_OBJECT_0
                    && GetExitCodeProcess(self.0 .0, &mut code) != 0)
                    .then_some(code)
            }
        }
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

    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(
            process: *mut c_void,
            class: u32,
            information: *mut c_void,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }

    /// The command line of the running process `pid` that started at `started`.
    pub fn command_line(pid: u32, started: u64) -> Option<String> {
        const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
        let (handle, _) = open(pid).filter(|(_, start)| *start == started)?;
        // A UNICODE_STRING (length, capacity, pointer) followed by its characters.
        let mut buffer = vec![0u64; 8192];
        let mut returned = 0;
        // SAFETY: the handle is open and the buffer holds the length given.
        let status = unsafe {
            NtQueryInformationProcess(
                handle.0,
                PROCESS_COMMAND_LINE_INFORMATION,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut returned,
            )
        };
        if status < 0 {
            return None;
        }
        // SAFETY: on success the buffer starts with the string's header, whose pointer names
        // characters inside the buffer.
        unsafe {
            let length = usize::from(*buffer.as_ptr().cast::<u16>()) / 2;
            let text = *buffer.as_ptr().cast::<u8>().add(8).cast::<*const u16>();
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(
                text, length,
            )))
        }
    }

    /// When the ended process `child` exited, in milliseconds since the epoch.
    pub fn exit_time(child: &std::process::Child) -> u64 {
        use std::os::windows::io::AsRawHandle;
        let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: the child's handle is open and the four pointers are valid for writes.
        let ok = unsafe {
            GetProcessTimes(
                child.as_raw_handle(),
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        };
        assert_ne!(ok, 0, "the Client's times");
        // A FILETIME counts 100 ns steps from 1601.
        (exit - 116_444_736_000_000_000) / 10_000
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
        end_with(pid, started, 1)
    }

    /// [`end`], with the exit status `code` for the process it ends.
    pub fn end_with(pid: u32, started: u64, code: u32) -> bool {
        let Some((handle, start)) = open(pid) else {
            return true;
        };
        if start != started {
            return true;
        }
        // SAFETY: the handle is open with terminate and synchronize access.
        unsafe {
            if WaitForSingleObject(handle.0, 0) != WAIT_OBJECT_0 {
                TerminateProcess(handle.0, code);
            }
            WaitForSingleObject(handle.0, 10_000) == WAIT_OBJECT_0
        }
    }

    /// A process another one started: its id, start time and executable's name.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Child {
        pub pid: u32,
        pub started: u64,
        pub exe: String,
    }

    /// The processes that run now with the process `pid` that started at `started` as their
    /// parent, and started after it, so that a reused id is not taken for the parent.
    pub fn children(pid: u32, started: u64) -> Vec<Child> {
        let mut found = Vec::new();
        // SAFETY: the snapshot is a new handle closed below; each entry is written with its size.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(SNAPSHOT_PROCESSES, 0);
            if snapshot as isize == -1 {
                return found;
            }
            let snapshot = Handle(snapshot);
            let mut entry: Entry = std::mem::zeroed();
            entry.size = std::mem::size_of::<Entry>() as u32;
            let mut more = Process32FirstW(snapshot.0, &mut entry) != 0;
            while more {
                if entry.parent == pid {
                    let end = entry.exe.iter().position(|&c| c == 0).unwrap_or(260);
                    let exe = String::from_utf16_lossy(&entry.exe[..end]);
                    if let Some(child) = self::started(entry.pid).filter(|child| *child >= started)
                    {
                        found.push(Child {
                            pid: entry.pid,
                            started: child,
                            exe,
                        });
                    }
                }
                more = Process32NextW(snapshot.0, &mut entry) != 0;
            }
        }
        found
    }

    /// Every process beneath the process `pid` that started at `started`.
    pub fn descendants(pid: u32, started: u64) -> Vec<Child> {
        let mut found = children(pid, started);
        let mut next = 0;
        while next < found.len() {
            let child = found[next].clone();
            found.extend(children(child.pid, child.started));
            next += 1;
        }
        found
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(callback: extern "system" fn(*mut c_void, isize) -> i32, data: isize)
            -> i32;
        fn GetWindowThreadProcessId(window: *mut c_void, pid: *mut u32) -> u32;
        fn IsWindowVisible(window: *mut c_void) -> i32;
    }

    extern "system" fn visible(window: *mut c_void, data: isize) -> i32 {
        // SAFETY: `data` is the address of the vector `visible_windows` passes, alive while
        // EnumWindows runs; the window handle comes from Windows.
        unsafe {
            let found = &mut *(data as *mut Vec<u32>);
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            if IsWindowVisible(window) != 0 {
                found.push(pid);
            }
        }
        1
    }

    /// How many visible top-level windows the process `pid` has.
    pub fn visible_windows(pid: u32) -> usize {
        let mut found: Vec<u32> = Vec::new();
        // SAFETY: the callback only writes to `found`, which outlives the call.
        unsafe { EnumWindows(visible, (&raw mut found) as isize) };
        found.iter().filter(|owner| **owner == pid).count()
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
    readers: Vec<thread::JoinHandle<()>>,
}

impl Owned {
    fn new(probe: &Probe) -> Owned {
        Owned {
            profile: probe.profile.clone(),
            recorded: Vec::new(),
            readers: Vec::new(),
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
        let mut found: Vec<(u32, u64)> = (found.into_iter())
            .map(|(pid, started)| (pid as u32, started))
            .collect();
        // The pseudo-console and the Session's process beneath each worker, and theirs.
        for (pid, started) in found.clone().into_iter().chain(self.recorded.clone()) {
            if !processes::running(pid, started) {
                continue;
            }
            let beneath = processes::descendants(pid, started);
            found.extend(beneath.into_iter().map(|child| (child.pid, child.started)));
        }
        for process in found {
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
        for reader in self.readers.drain(..) {
            let _ = reader.join();
        }
    }
}

/// Build with `cargo build --locked -p ryuzi`, which leaves out the CLI's dev-dependency and so
/// the engine's testing feature, and save that binary as ryuzi-published.exe beside the tests'
/// ryuzi.exe before running this test.
///
/// The published build runs what the recordings show (bg-launch-piped.json `launches[0]` and
/// `negativePaths[0]`, agents-list-piped.json `running`, stop-and-kill.json `stop`): a launch is
/// acknowledged, `agents --json` lists it, `stop` stops it and the service exits on its own five
/// seconds later. The faults a test can ask of a test build are not there.
#[test]
#[ignore = "requires the separate binary built without dev-dependencies"]
fn the_published_cli_runs_lists_and_stops_a_background_session() {
    let binary = Path::new(env!("CARGO_BIN_EXE_ryuzi")).with_file_name("ryuzi-published.exe");
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let published = |args: &[&str], fault: Option<&str>| {
        let mut command = probe.command_of(&binary, &probe.workspace, args, &mock);
        if let Some(fault) = fault {
            command.env("RYUZI_TEST_DAEMON_FAULT", fault);
        }
        run(command)
    };
    let refused = published(&["--bg", "-p", "Say hello."], None);
    assert_eq!(
        refused.stderr,
        ryuzi(&fixture()["negativePaths"][0]["stderrUtf8"])
    );
    assert_eq!(
        (refused.status.code(), refused.stdout.as_str()),
        (Some(1), "")
    );

    let launch = published(&["--bg", "Say hello."], Some("service"));
    owned.record();
    assert_eq!(launch.stderr, STARTING);
    assert_eq!(launch.status.code(), Some(0));
    let short = short_of(&launch.stdout);
    assert_eq!(launch.stdout, block("ryuzi", &short, None));
    let service = service_of(&probe);
    let registration = registered(&probe, &short);
    owned.record();
    let listed = published(&["agents", "--json"], None);
    let entries: Value = serde_json::from_str(&listed.stdout).unwrap();
    assert_eq!(entries[0]["id"], short.as_str(), "{}", listed.stdout);
    assert_eq!(entries[0]["pid"], registration["pid"]);
    assert_eq!(entries[0]["state"], "working");

    let stopping = Instant::now();
    let stop = published(&["stop", &short], None);
    assert_eq!(stop.stdout, format!("stopped {short}\n"));
    assert_eq!((stop.status.code(), stop.stderr.as_str()), (Some(0), ""));
    let gone = service_gone(&probe, service);
    assert!(gone.duration_since(stopping) >= Duration::from_secs(5));
    let after = published(&["agents", "--json", "--all"], None);
    assert_eq!(
        serde_json::from_str::<Value>(&after.stdout).unwrap()[0]["state"],
        "stopped"
    );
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
        // The first Session publishes its inbox's key as it starts (bg-launch-piped.json
        // `afterWorkerStarts`, ticket 71); the second launch is compared with the profile after.
        wait_for(
            Duration::from_secs(60),
            "the first Session's inbox key",
            || {
                let entries = probe.entries();
                let key =
                    |entry: &String| entry.starts_with("sessions/") && entry.ends_with(".key");
                (entries.iter().any(key)
                    && !entries.iter().any(|entry| entry.contains(".key.tmp.")))
                .then_some(())
            },
        );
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
/// last argument it confirms, never as a further argument or an option; a prompt that starts like
/// an option follows `--`, so the Session's own process does not take it as one.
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
        let launched = roster["workers"][&short]["dispatch"]["launch"]["args"].clone();
        let session = launched[1].as_str().unwrap();
        let expected = match prompt.starts_with('-') {
            true => json!(["--session-id", session, "--", prompt]),
            false => json!(["--session-id", session, prompt]),
        };
        assert_eq!(launched, expected);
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

/// The worker of `short` in the profile's roster: its process id and start time.
fn worker_of(probe: &Probe, short: &str) -> (u32, u64) {
    let roster = probe.read("daemon/roster.json");
    let worker = &roster["workers"][short];
    (number(&worker["pid"]) as u32, number(&worker["procStart"]))
}

/// Waits until the Session of `short` has registered, and returns its registration.
fn registered(probe: &Probe, short: &str) -> Value {
    wait_for(
        Duration::from_secs(60),
        "the Session's registration",
        || probe.session(short),
    )
}

/// The worker and both children, identified before any of them is asked to end.
struct Tree {
    worker: (u32, u64),
    console: (u32, u64),
    shell: (u32, u64),
    pipe: String,
}

impl Tree {
    fn record(probe: &Probe, short: &str, owned: &mut Owned) -> Self {
        let worker = worker_of(probe, short);
        let roster = probe.read("daemon/roster.json");
        let pipe = roster["workers"][short]["ptySock"].as_str().unwrap().into();
        Self::beneath(worker, pipe, owned)
    }

    fn beneath(worker: (u32, u64), pipe: String, owned: &mut Owned) -> Self {
        let children = processes::children(worker.0, worker.1);
        let child = |exe: &str| {
            let child = children.iter().find(|child| child.exe == exe).unwrap();
            (child.pid, child.started)
        };
        let console = child("conhost.exe");
        let shell = child("ryuzi.exe");
        owned.recorded.extend([worker, console, shell]);
        Self {
            worker,
            console,
            shell,
            pipe,
        }
    }

    fn gone(&self) {
        for (pid, started) in [self.worker, self.console, self.shell] {
            assert!(
                processes::ends_within(pid, started, Duration::from_secs(15)),
                "{pid} still runs"
            );
        }
        wait_for(
            Duration::from_secs(15),
            "the terminal pipe to close",
            || {
                let result = fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&self.pipe);
                result
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    .then_some(())
            },
        );
    }
}

fn check_end(first: &str) {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = || {
        let run = probe.bg(&["--bg"], &mock);
        assert!(run.status.success(), "{}", run.stderr);
        let short = short_of(&run.stdout);
        registered(&probe, &short);
        short
    };
    let short = launch();
    let other = launch();
    let tree = Tree::record(&probe, &short, &mut owned);
    let survivor = Tree::record(&probe, &other, &mut owned);
    match first {
        "shell" => {
            wait_for(Duration::from_secs(30), "composer", || {
                (longest_rule(&text_of(&probe.screen_output(&short))) == 200).then_some(())
            });
            let type_keys = |input: &str| {
                let answer = probe.control(json!({"op":"terminal","short":short,"input":input}));
                assert_eq!(answer["ok"], true);
            };
            type_keys("/exit");
            wait_for(Duration::from_secs(30), "exit command", || {
                text_of(&probe.screen_output(&short))
                    .contains("/exit")
                    .then_some(())
            });
            type_keys("\r");
        }
        "worker" => assert!(processes::end(tree.worker.0, tree.worker.1)),
        "console" => assert!(processes::end(tree.console.0, tree.console.1)),
        _ => unreachable!(),
    }
    tree.gone();
    // A shell that exits on its own releases its registrations. A worker or console host that
    // is ended is a crash: the service starts another worker for the same Session (ticket 64).
    let replaced = if first == "shell" {
        wait_for(
            Duration::from_secs(10),
            "the worker to leave the roster",
            || {
                probe.read("daemon/roster.json")["workers"][&short]
                    .is_null()
                    .then_some(())
            },
        );
        assert!(!probe.exists(&format!("daemon/pty-pids/{short}.pid")));
        // The service writes its status after the roster.
        wait_for(
            Duration::from_secs(10),
            "the worker to leave the status",
            || {
                probe.read("daemon.status.json")["workers"][&short]
                    .is_null()
                    .then_some(())
            },
        );
        assert!(probe.session(&short).is_none());
        assert_eq!(
            probe.control(json!({"op":"terminal","short":short}))["code"],
            "ENOJOB"
        );
        None
    } else {
        wait_for(Duration::from_secs(40), "a replacement worker", || {
            (worker_of(&probe, &short) != tree.worker).then_some(())
        });
        registered(&probe, &short);
        owned.record();
        let replaced = Tree::record(&probe, &short, &mut owned);
        assert_eq!(
            probe.read("daemon/roster.json")["workers"][&short]["attempt"],
            2
        );
        Some(replaced)
    };
    assert!(probe.exists(&format!("jobs/{short}/state.json")));
    for (pid, started) in [survivor.worker, survivor.shell, survivor.console] {
        assert!(processes::running(pid, started));
    }
    assert_eq!(
        probe.control(json!({"op":"resize","short":other,"cols":120,"rows":40}))["ok"],
        true
    );
    let lock = probe.read("daemon.lock");
    assert!(processes::end(
        number(&lock["pid"]) as u32,
        number(&lock["procStartFt"])
    ));
    survivor.gone();
    if let Some(replaced) = replaced {
        replaced.gone();
    }
    owned.end();
}

#[test]
fn ending_the_shell_releases_only_its_terminal() {
    check_end("shell");
}

#[test]
fn ending_the_worker_releases_only_its_terminal() {
    check_end("worker");
}

#[test]
fn ending_the_console_host_releases_only_its_terminal() {
    check_end("console");
}

fn interrupted_launch(end_service: bool) {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let mut client = probe
        .command(&probe.workspace, &["--bg", "Say hello."], &mock)
        .env("RYUZI_TEST_DAEMON_FAULT", "before-ack")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = client.id();
    owned.recorded.push((pid, processes::started(pid).unwrap()));
    let short = wait_for(Duration::from_secs(40), "a suspended Session", || {
        if let Some(status) = client.try_wait().unwrap() {
            panic!("Client exited early: {status}");
        }
        let text = fs::read_to_string(probe.profile.join("daemon/roster.json")).ok()?;
        let roster: Value = serde_json::from_str(&text).ok()?;
        roster["workers"].as_object()?.keys().next().cloned()
    });
    let tree = Tree::record(&probe, &short, &mut owned);
    let lock = probe.read("daemon.lock");
    let service = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
    assert!(probe.session(&short).is_none());
    if end_service {
        assert!(processes::end(service.0, service.1));
    } else {
        client.kill().unwrap();
        client.wait().unwrap();
        fs::write(probe.profile.join("release"), "").unwrap();
    }
    let result = client.wait_with_output().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    tree.gone();
    assert!(main_requests(&mock).is_empty());
    assert!(probe.session(&short).is_none());
    if !end_service {
        wait_for(Duration::from_secs(10), "withdrawal", || {
            (!probe.exists(&format!("jobs/{short}"))).then_some(())
        });
        nothing_transferred(&probe);
        assert_eq!(probe.control(json!({"op":"ping"}))["ok"], true);
    }
    owned.end();
}

#[test]
fn ending_the_service_during_dispatch_leaves_no_suspended_session() {
    interrupted_launch(true);
}

#[test]
fn ending_the_client_before_acknowledgement_withdraws_the_session() {
    interrupted_launch(false);
}

/// Keep a real control connection open after delivery. Ownership already passed, but the
/// Session is still suspended: the service holds it while `hold-<short>` exists, so the test
/// does not race the service's five-second wait for the dispatcher. A second dispatch cannot
/// claim its journal.
#[test]
fn ending_the_service_after_acknowledgement_releases_the_suspended_session() {
    let probe = Probe::seeded();
    let mock = probe.held_mock();
    let mut owned = Owned::new(&probe);
    let first = probe.bg(&["--bg"], &mock);
    assert!(first.status.success(), "{}", first.stderr);
    let first = short_of(&first.stdout);
    registered(&probe, &first);
    let running = Tree::record(&probe, &first, &mut owned);
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let request = json!({"op":"dispatch","d":{"proto":1,"short":short,"sessionId":id,
        "cwd":probe.workspace,"prompt":"Say hello.","options":[],"createdAt":1,"source":"shell"}});
    fs::write(probe.profile.join(format!("hold-{short}")), "").unwrap();
    let (answer, connection) = probe.control_open(request.clone());
    assert_eq!(answer["ok"], true, "{answer}");
    let suspended = Tree::record(&probe, short, &mut owned);
    assert_eq!(answer["pid"], suspended.worker.0);
    assert_eq!(probe.control(request)["code"], "ETAKEN");
    assert!(probe.session(short).is_none());
    let lock = probe.read("daemon.lock");
    assert!(processes::end(
        number(&lock["pid"]) as u32,
        number(&lock["procStartFt"])
    ));
    drop(connection);
    suspended.gone();
    running.gone();
    assert!(main_requests(&mock).is_empty());
    assert!(probe.journal(id).is_none());
    owned.end();
}

/// Run only the worker, controlling its two connections and lifetime as the service does.
fn suspended_worker(
    probe: &Probe,
    mock: &MockProvider,
    owned: &mut Owned,
    fault: &str,
) -> (std::process::Child, Tree) {
    use std::os::windows::process::CommandExt;
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let pipe = format!(r"\\.\pipe\ryuzi-test-{}-{fault}", std::process::id());
    let mut child = probe
        .command(
            &probe.workspace,
            &[
                "--bg-pty-host",
                &pipe,
                "200",
                "50",
                "--",
                env!("CARGO_BIN_EXE_ryuzi"),
                "--session-id",
                id,
            ],
            mock,
        )
        .env("RYUZI_BACKGROUND_JOB", &id[..8])
        .env("RYUZI_TEST_DAEMON_FAULT", fault)
        .creation_flags(8) // DETACHED_PROCESS
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let worker = (child.id(), processes::started(child.id()).unwrap());
    owned.recorded.push(worker);
    if fault == "just-created" {
        wait_for(Duration::from_secs(20), "the suspended child", || {
            assert!(child.try_wait().unwrap().is_none());
            probe.workspace.join("created").exists().then_some(())
        });
    } else {
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ready"], true);
    }
    let tree = Tree::beneath(worker, pipe, owned);
    (child, tree)
}

#[test]
fn losing_the_worker_at_process_creation_cannot_strand_a_suspended_shell() {
    let probe = Probe::seeded();
    let mock = probe.mock();
    let mut owned = Owned::new(&probe);
    let (mut child, tree) = suspended_worker(&probe, &mock, &mut owned, "just-created");
    child.kill().unwrap();
    child.wait().unwrap();
    tree.gone();
    owned.end();
}

#[test]
fn losing_the_console_before_resume_cannot_strand_a_suspended_shell() {
    let probe = Probe::seeded();
    let mock = probe.mock();
    let mut owned = Owned::new(&probe);
    let (mut child, tree) = suspended_worker(&probe, &mock, &mut owned, "suspended");
    assert!(processes::end(tree.console.0, tree.console.1));
    tree.gone();
    child.wait().unwrap();
    owned.end();
}

#[test]
fn the_worker_accepts_only_one_connection_per_role_and_bounds_partial_frames() {
    let probe = Probe::seeded();
    let mock = probe.mock();
    let mut owned = Owned::new(&probe);
    let (mut child, tree) = suspended_worker(&probe, &mock, &mut owned, "hello");
    let key = fs::read_to_string(probe.profile.join("daemon/control.key")).unwrap();
    let connect = |frame: &[u8]| {
        let mut pipe = wait_for(Duration::from_secs(10), "terminal connection", || {
            fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&tree.pipe)
                .ok()
        });
        pipe.write_all(frame).unwrap();
        pipe
    };
    let hello = |role, key: &str| {
        let mut bytes = vec![b'h', 33, 0, 0, 0, role];
        bytes.extend(key.as_bytes());
        bytes
    };
    let read = |mut pipe: fs::File| {
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut reply = [0; 6];
            let ok = pipe.read_exact(&mut reply).is_ok();
            let _ = send.send((pipe, ok.then_some(reply)));
        });
        // The read ends when the worker answers or closes; the worker closes an incomplete
        // frame after five seconds, and the figure here is only the upper bound of that wait.
        receive
            .recv_timeout(Duration::from_secs(30))
            .expect("worker stuck on a partial frame")
    };
    for bad in [
        // A peer that connects and sends nothing, and one that sends a single byte.
        vec![],
        vec![b'h'],
        hello(b'?', &key),
        hello(b'o', &"z".repeat(32)),
        vec![b'?', 0, 0, 0, 0],
        vec![b'h', 0xff, 0xff, 0xff, 0xff],
        vec![b'h', 33, 0, 0, 0, b'o'],
    ] {
        assert!(read(connect(&bad)).1.is_none());
    }
    let (output, reply) = read(connect(&hello(b'o', &key)));
    assert_eq!(reply, Some([b'h', 1, 0, 0, 0, b'o']));
    assert!(read(connect(&hello(b'o', &key))).1.is_none());
    let (mut input, reply) = read(connect(&hello(b'i', &key)));
    assert_eq!(reply, Some([b'h', 1, 0, 0, 0, b'i']));
    // Both roles are taken. No instance remains for a second driver.
    assert!(fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&tree.pipe)
        .is_err());
    input
        .write_all(&[b'?', 0, 0, 0, 0, b'i', 5, 0, 0, 0, 1])
        .unwrap();
    assert!(read(input).1.is_none());
    drop(output);
    drop(child.stdin.take());
    tree.gone();
    child.wait().unwrap();
    owned.end();
}

/// A worker whose program wrote more than the pipe to the service holds and has ended, with this
/// test in the service's place, which has read nothing yet. The program left a process behind that
/// keeps its console.
struct Unread {
    worker: std::process::Child,
    host: (u32, u64),
    left_behind: (u32, u64),
    /// The service's reading and driving connections.
    service: Option<(fs::File, fs::File)>,
}

impl Unread {
    fn new(probe: &Probe, owned: &mut Owned, name: &str) -> Unread {
        use std::os::windows::process::CommandExt;
        let mock = probe.mock();
        // Little enough for the program to end while nobody reads.
        let mut text: String = (0..1000).map(|n| format!("{n:063}\n")).collect();
        text.push_str("LAST-WORDS");
        fs::write(probe.workspace.join("words.txt"), text).unwrap();
        let pipe = format!(r"\\.\pipe\ryuzi-test-{}-{name}", std::process::id());
        let system = std::env::var("SystemRoot").unwrap();
        let program = format!(r"{system}\System32\cmd.exe");
        let mut arguments = vec!["--bg-pty-host", &pipe, "200", "50", "--", &program];
        let left = "/d /c start /b ping -n 300 127.0.0.1 >nul & type words.txt";
        arguments.extend(left.split(' '));
        let mut worker = probe
            .command(&probe.workspace, &arguments, &mock)
            .creation_flags(8) // DETACHED_PROCESS
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let host = (worker.id(), processes::started(worker.id()).unwrap());
        owned.recorded.push(host);
        let mut line = String::new();
        BufReader::new(worker.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ready"], true);
        let child = |of: (u32, u64), exe: &str| {
            let children = processes::children(of.0, of.1);
            let child = children.iter().find(|child| child.exe == exe)?;
            Some((child.pid, child.started))
        };
        let program = child(host, "cmd.exe").unwrap();
        let key = fs::read_to_string(probe.profile.join("daemon/control.key")).unwrap();
        let connect = |role: u8| {
            let mut file = wait_for(Duration::from_secs(10), "the terminal pipe", || {
                let mut options = fs::OpenOptions::new();
                options.read(true).write(true).open(&pipe).ok()
            });
            let mut hello = vec![b'h', 33, 0, 0, 0, role];
            hello.extend(key.as_bytes());
            file.write_all(&hello).unwrap();
            let mut reply = [0; 6];
            file.read_exact(&mut reply).unwrap();
            assert_eq!(reply, [b'h', 1, 0, 0, 0, role]);
            file
        };
        let service = Some((connect(b'o'), connect(b'i')));
        let control = worker.stdin.as_mut().unwrap();
        control.write_all(b"start\n").unwrap();
        let left_behind = wait_for(Duration::from_secs(20), "the process left behind", || {
            child(program, "PING.EXE").or_else(|| child(program, "ping.exe"))
        });
        owned.recorded.push(left_behind);
        assert!(
            processes::ends_within(program.0, program.1, Duration::from_secs(20)),
            "the program waits for the service"
        );
        // A worker that does not wait for its output ends within its next look at the program.
        let ended = processes::ends_within(host.0, host.1, Duration::from_secs(1));
        assert!(!ended, "the worker left with its output");
        Unread {
            worker,
            host,
            left_behind,
            service,
        }
    }

    /// Nothing holds the worker any longer, and it takes what its program left behind along.
    fn ends(&self) -> bool {
        let limit = Duration::from_secs(20);
        processes::ends_within(self.host.0, self.host.1, limit)
            && processes::ends_within(self.left_behind.0, self.left_behind.1, limit)
    }
}

/// The program ends while the service has not read all it wrote: the service had no time, and the
/// pipe to it is full. The worker hands over the rest before it ends too.
#[test]
fn a_programs_last_output_reaches_a_service_that_reads_late() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mut unread = Unread::new(&probe, &mut owned, "last-words");
    let (output, _) = unread.service.as_mut().unwrap();
    let mut shown = Vec::new();
    let _ = output.read_to_end(&mut shown);
    let end = String::from_utf8_lossy(&shown[shown.len().saturating_sub(300)..]);
    assert!(end.contains("LAST-WORDS"), "{} bytes: {end:?}", shown.len());
    assert!(unread.ends());
    assert!(unread.worker.wait().unwrap().success());
    owned.end();
}

/// A service that is gone reads no more: the worker does not wait for it.
#[test]
fn a_worker_with_unread_output_ends_with_its_service() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mut unread = Unread::new(&probe, &mut owned, "unread");
    drop((unread.worker.stdin.take(), unread.service.take()));
    assert!(unread.ends());
    unread.worker.wait().unwrap();
    owned.end();
}

#[test]
fn bash_in_a_hosted_session_has_no_background_job_variable() {
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let script = probe.dirs.harness().join("environment.sse");
    let input = json!({"command":r#"printf "checked:%s" "${RYUZI_BACKGROUND_JOB+present}" > job-environment"#,"description":"Check the tool environment"});
    fs::write(
        &script,
        common::mock::tool_use_script("msg_env", "toolu_env", "Bash", &input.to_string()),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "Probe greeting",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let run = probe.bg(&["--bg", "Check the tool environment."], &mock);
    assert!(run.status.success(), "{}", run.stderr);
    let short = short_of(&run.stdout);
    wait_for(
        Duration::from_secs(60),
        "the Bash permission prompt",
        || {
            screen_of(&probe.screen_output(&short), probe.dirs.harness())
                .contains("Do you want to proceed?")
                .then_some(())
        },
    );
    // A question takes no Yes right after its first frame, as from a person who still types.
    thread::sleep(Duration::from_millis(500));
    let answer = probe.control(json!({"op":"terminal","short":short,"input":"\r"}));
    assert_eq!(answer["ok"], true);
    wait_for(Duration::from_secs(60), "Bash to write the result", || {
        fs::read_to_string(probe.workspace.join("job-environment"))
            .ok()
            .filter(|text| !text.is_empty())
    });
    assert_eq!(
        fs::read_to_string(probe.workspace.join("job-environment")).unwrap(),
        "checked:"
    );
    owned.end();
}

#[test]
fn resize_rejects_malformed_sizes_without_changing_the_console() {
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = probe.bg(&["--bg"], &mock);
    assert!(run.status.success(), "{}", run.stderr);
    let short = short_of(&run.stdout);
    registered(&probe, &short);
    wait_for(Duration::from_secs(30), "composer", || {
        (longest_rule(&text_of(&probe.screen_output(&short))) == 200).then_some(())
    });
    let before = settled_output(&probe, &short);
    for field in ["cols", "rows"] {
        for value in [
            json!(0),
            json!(-1),
            json!(10001),
            json!(65536),
            json!("80"),
            json!(1.5),
        ] {
            let mut request = json!({"op":"resize","short":short,"cols":80,"rows":24});
            request[field] = value;
            let answer = probe.control(request);
            assert_eq!(answer["ok"], false, "{answer}");
            assert_eq!(answer["code"], "EUNKNOWN", "{answer}");
            assert!(answer["error"]
                .as_str()
                .unwrap()
                .starts_with("malformed request: "));
        }
    }
    let unknown = if short == "00000000" {
        "11111111"
    } else {
        "00000000"
    };
    assert_eq!(
        probe.control(json!({"op":"resize","short":unknown,"cols":80,"rows":24})),
        json!({"ok":false,"code":"ENOJOB","error":"session not found — it may have already ended"})
    );
    assert_eq!(settled_output(&probe, &short), before);
    owned.end();
}

/// Waits until the output of `short`'s console has stopped growing for a second, and returns it.
fn settled_output(probe: &Probe, short: &str) -> String {
    let mut last = probe.screen_output(short);
    let mut since = Instant::now();
    wait_for(Duration::from_secs(30), "a quiet console", || {
        thread::sleep(Duration::from_millis(200));
        let now = probe.screen_output(short);
        if now.len() != last.len() {
            last = now;
            since = Instant::now();
            return None;
        }
        (since.elapsed() >= Duration::from_secs(1)).then(|| last.clone())
    })
}

/// AC1 at AS4 against `expected.processes[1]` and `expected.profile`: two Sessions at once, each
/// with its own id, worker, terminal pipe and job. Each worker owns one pseudo-console host and
/// the Session's process, and none of the three shows a window. Resizing one Session's console
/// repaints only that Session.
#[test]
fn each_session_runs_in_a_pseudo_console_of_its_own() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let mut shorts = Vec::new();
    for _ in 0..2 {
        let run = probe.bg(&["--bg"], &mock);
        owned.record();
        assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
        shorts.push(short_of(&run.stdout));
    }
    assert_ne!(shorts[0], shorts[1]);
    let nonce = fs::read_to_string(probe.profile.join("daemon/pipe.key")).unwrap();
    for file in [
        "daemon.lock",
        "daemon.log",
        "daemon.status.json",
        "daemon/control.key",
        "daemon/pipe.key",
        "daemon/roster.json",
    ] {
        assert!(probe.exists(file), "{file}");
    }
    let roster = probe.read("daemon/roster.json");
    for short in &shorts {
        assert!(probe.exists(&format!("daemon/pty-pids/{short}.pid")));
        let job = probe.read(&format!("jobs/{short}/state.json"));
        let session = job["sessionId"].as_str().unwrap();
        let worker = &roster["workers"][short];
        assert_eq!(
            worker["ptySock"],
            format!(r"\\.\pipe\ryuzi-daemon-{}-pty-{short}", nonce.trim())
        );
        assert_eq!(
            worker["dispatch"]["launch"]["args"],
            json!(["--session-id", session])
        );
        let record = registered(&probe, short);
        owned.record();
        let (pid, started) = worker_of(&probe, short);
        let mut beneath = processes::children(pid, started);
        beneath.sort_by(|a, b| a.exe.cmp(&b.exe));
        let names: Vec<&str> = beneath.iter().map(|child| child.exe.as_str()).collect();
        assert_eq!(names, ["conhost.exe", "ryuzi.exe"], "{beneath:?}");
        assert_eq!(number(&record["pid"]) as u32, beneath[1].pid);
        assert_eq!(record["sessionId"], session);
        assert_eq!(record["kind"], "bg");
        assert_eq!(record["name"], short.as_str());
        // The worker made the console 200 columns by 50 rows, as the recording's headless
        // console host shows (expected.processes[1]).
        let console = processes::command_line(beneath[0].pid, beneath[0].started).unwrap();
        assert!(console.contains(" --headless "), "{console}");
        assert!(console.contains(" --width 200 --height 50 "), "{console}");
        for process in [pid, beneath[0].pid, beneath[1].pid] {
            assert_eq!(
                processes::visible_windows(process),
                0,
                "{process} shows a window"
            );
        }
    }
    // Each Session's shell draws for 200 columns: its composer's rules span them. (Whether the
    // console host paints a blank frame of all 50 rows before the first one depends on its
    // timing, so the rows are read from its command line above.)
    for short in &shorts {
        wait_for(
            Duration::from_secs(30),
            "the composer's first frame",
            || (longest_rule(&text_of(&probe.screen_output(short))) > 0).then_some(()),
        );
    }
    let first = settled_output(&probe, &shorts[0]);
    let second = settled_output(&probe, &shorts[1]);
    for output in [&first, &second] {
        assert_eq!(longest_rule(&text_of(output)), 200);
    }
    let resized =
        probe.control(json!({"op": "resize", "short": shorts[0], "cols": 120, "rows": 40}));
    assert_eq!(resized, json!({"ok": true, "op": "resize"}));
    let repainted = wait_for(
        Duration::from_secs(20),
        "the resized Session's repaint",
        || {
            let now = probe.screen_output(&shorts[0]);
            (now.len() > first.len()).then_some(now)
        },
    );
    assert!(repainted.starts_with(&first));
    let repaint = settled_output(&probe, &shorts[0])[first.len()..].to_owned();
    assert_eq!(longest_rule(&text_of(&repaint)), 120, "{repaint:?}");
    assert!(!repaint.contains("\u{1b}[41;"), "{repaint:?}");
    thread::sleep(Duration::from_secs(1));
    // A repaint draws the composer's rules again. The other Session may only take down the effort
    // notice of its first ten seconds meanwhile.
    let other = probe.screen_output(&shorts[1]);
    let since = other.strip_prefix(&second).expect("the kept output");
    assert_eq!(
        longest_rule(&text_of(since)),
        0,
        "the other Session changed: {since:?}"
    );
    let unknown =
        probe.control(json!({"op": "resize", "short": "00000000", "cols": 80, "rows": 24}));
    assert_eq!(unknown["code"], "ENOJOB");
    // What the service types into a console reaches that Session's draft.
    let typed =
        probe.control(json!({"op": "terminal", "short": shorts[1], "input": "typed words"}));
    assert_eq!(typed["ok"], true, "{typed}");
    wait_for(Duration::from_secs(20), "the typed draft", || {
        text_of(&probe.screen_output(&shorts[1]))
            .contains("typed words")
            .then_some(())
    });
    assert!(
        main_requests(&mock).is_empty(),
        "a Session without a prompt asked the Model"
    );
    // Once the service ends, each worker ends, and with it its pseudo-console and its Session.
    owned.record();
    let lock = probe.read("daemon.lock");
    let service = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
    let mut beneath = Vec::new();
    for short in &shorts {
        let worker = worker_of(&probe, short);
        beneath.push(worker);
        let tree = processes::descendants(worker.0, worker.1);
        assert!(tree.len() >= 2, "{tree:?}");
        beneath.extend(tree.iter().map(|child| (child.pid, child.started)));
    }
    assert!(processes::end(service.0, service.1));
    for (pid, started) in beneath {
        assert!(
            processes::ends_within(pid, started, Duration::from_secs(15)),
            "{pid} outlived the service"
        );
    }
    owned.end();
}

/// AC2 at AS4 against `expected.streams`, `expected.launches[0]` and agents-list-piped.json
/// `expected.running`: the Client has exited before the Turn's first request; the Session runs
/// its prompt with the held mock, busy under the prompt's name, and once the Turn is released the
/// same worker and Session wait idle at an empty prompt with the Turn in their journal. Only the
/// main Turn's request is compared.
#[test]
fn a_session_runs_its_prompt_after_the_client_exits_and_waits_idle() {
    let launch = &fixture()["expected"]["launches"][0];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let run = faulty(&probe, "slow-client", &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert_eq!(run.stderr, ryuzi(&launch["stderrUtf8"]));
    let short = short_of(&run.stdout);
    assert_eq!(run.stdout, block("ryuzi", &short, None));
    let session = probe.read(&format!("jobs/{short}/state.json"))["sessionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let worker = worker_of(&probe, &short);

    let request = wait_for(Duration::from_secs(60), "the Turn's request", || {
        main_requests(&mock).into_iter().next()
    });
    assert_eq!(last_user_text(&request), "Say hello.");
    let busy = registered(&probe, &short);
    owned.record();
    // The Session opened its shell, and so asked the Model, only after the Client had exited.
    assert!(
        run.exited <= number(&busy["startedAt"]),
        "the Session started at {} before the Client exited at {}",
        busy["startedAt"],
        run.exited
    );
    assert_eq!(busy["status"], "busy", "{busy}");
    assert_eq!(busy["name"], "Say hello.");
    assert_eq!(busy["sessionId"], session.as_str());
    assert_eq!(busy["cwd"], probe.workspace.to_string_lossy().as_ref());
    assert_eq!(busy["kind"], "bg");
    assert!(number(&busy["startedAt"]) > 0);
    let pid = number(&busy["pid"]) as u32;
    // `expected.profile.session` and `afterWorkerStarts` (ticket 71): the Session's process
    // domain, peer support and messaging pipe, and the key beside its registration.
    assert_eq!(busy["entrypoint"], "cli");
    assert_eq!(busy["pidDomain"], pid_domain().as_str());
    assert_eq!(busy["peerProtocol"], 1);
    assert_eq!(busy["peerFeatures"], json!(["notify_idle"]));
    assert_eq!(busy["unwatched"], true);
    let inbox = busy["messagingSocketPath"].as_str().unwrap_or_default();
    assert!(is_default_inbox(inbox), "{busy}");
    let key = probe.profile.join("sessions").join(key_name(pid, inbox));
    assert!(key.exists(), "no key {key:?}");
    let children = processes::children(worker.0, worker.1);
    assert!(
        children.iter().any(|child| child.pid == pid),
        "{children:?}"
    );
    assert_eq!(
        probe.read(&format!("jobs/{short}/state.json"))["state"],
        "working"
    );

    mock.tick(100);
    let idle = wait_for(Duration::from_secs(60), "an idle Session", || {
        probe
            .session(&short)
            .filter(|record| record["status"] == "idle")
    });
    assert_eq!(idle["pid"], busy["pid"]);
    assert_eq!(idle["startedAt"], busy["startedAt"]);
    for field in [
        "entrypoint",
        "pidDomain",
        "peerProtocol",
        "peerFeatures",
        "messagingSocketPath",
        "unwatched",
    ] {
        assert_eq!(idle[field], busy[field], "{field}");
    }
    // Without a helper Model no label renames the Session after its Turn.
    assert_eq!(idle["name"], "Say hello.");
    assert_eq!(
        probe.read(&format!("jobs/{short}/state.json"))["state"],
        "working"
    );
    assert_eq!(worker_of(&probe, &short), worker, "the worker changed");
    assert!(processes::running(worker.0, worker.1));
    let journal = wait_for(Duration::from_secs(10), "the reply in the journal", || {
        probe
            .journal(&session)
            .filter(|text| text.contains("Hello from the mock."))
    });
    assert!(journal.contains("Say hello."));
    let output = text_of(&settled_output(&probe, &short));
    assert!(output.contains("Hello from the mock."), "{output:?}");
    // The composer last drawn is empty: its prompt sign, then only the caret's blank cell.
    let composer = output.rfind(">\u{a0}").expect("the composer");
    let draft = output[composer + 3..].lines().next().unwrap_or_default();
    assert_eq!(draft.trim(), "", "{output:?}");
    assert_eq!(main_requests(&mock).len(), 1, "the Turn asked again");
    owned.end();
}

/// AC2 at AS4 against `negativePaths[4]` and agents-list-piped.json `expected.idleWithoutPrompt`:
/// a Session launched without a prompt registers idle under its short id and runs no Turn.
#[test]
fn a_session_without_a_prompt_runs_no_turn() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let run = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    assert_eq!(run.stdout, block("ryuzi", &short, Some(IDLE)));
    let record = registered(&probe, &short);
    owned.record();
    assert_eq!(record["status"], "idle");
    assert_eq!(record["name"], short.as_str());
    let job = probe.read(&format!("jobs/{short}/state.json"));
    assert_eq!(
        (&job["state"], &job["tempo"]),
        (&json!("working"), &json!("blocked"))
    );
    settled_output(&probe, &short);
    assert_eq!(probe.session(&short).unwrap()["status"], "idle");
    assert!(
        main_requests(&mock).is_empty(),
        "a Turn ran without a prompt"
    );
    assert!(probe.journal(job["sessionId"].as_str().unwrap()).is_none());
    owned.end();
}

/// AC3 at AS4 (ADR 0025, spec D6): a Session launched without `--permission-mode` runs in the
/// default mode, so the Model's Bash call waits for a permission no one gives. No `marker` folder
/// appears, the call's result is never sent, and the Session stays alive.
#[test]
fn a_background_session_asks_before_bash_runs() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let script = probe.dirs.harness().join("bash-marker.sse");
    let input = r#"{"command":"mkdir marker","description":"Create a marker folder"}"#;
    fs::write(
        &script,
        common::mock::tool_use_script("msg_marker", "toolu_marker", "Bash", input),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "Probe greeting",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let run = probe.bg(&["--bg", "Make a marker folder."], &mock);
    owned.record();
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    let short = short_of(&run.stdout);
    let args = &probe.read("daemon/roster.json")["workers"][&short]["dispatch"]["launch"]["args"];
    assert_eq!(
        args.as_array().unwrap().len(),
        3,
        "an option was passed: {args}"
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    let output = loop {
        let output = probe.screen_output(&short);
        if screen_of(&output, probe.dirs.harness()).contains("Do you want to proceed?") {
            break output;
        }
        if Instant::now() > deadline {
            let log: Vec<String> = (mock.log().iter())
                .map(|record| record.to_text().chars().take(400).collect())
                .collect();
            panic!(
                "no permission question: {:?}
{log:#?}",
                &output[output.len().saturating_sub(6000)..]
            );
        }
        thread::sleep(Duration::from_millis(200));
    };
    owned.record();
    thread::sleep(Duration::from_secs(2));
    assert!(
        !probe.workspace.join("marker").exists(),
        "the Bash call ran"
    );
    assert_eq!(
        main_requests(&mock).len(),
        1,
        "the call's result was sent: {output:?}"
    );
    let record = probe.session(&short).expect("the Session's registration");
    let worker = worker_of(&probe, &short);
    let session = processes::children(worker.0, worker.1)
        .into_iter()
        .find(|child| child.pid == number(&record["pid"]) as u32)
        .expect("the Session's process beneath its worker");
    assert!(
        processes::running(session.pid, session.started),
        "the Session ended"
    );
    owned.end();
}

// Listing and stopping background Sessions (ticket f12-background-and-delegated-work/17).

const AGENTS: &str = include_str!("../../../tests/fixtures/background/agents-list-piped.json");
const STOPS: &str = include_str!("../../../tests/fixtures/background/stop-and-kill.json");
const CWD: &str = include_str!("../../../tests/fixtures/background/agents-cwd-piped.json");

fn recorded(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The arguments a recording lists.
fn words(argv: &Value) -> Vec<&str> {
    (argv.as_array().unwrap().iter())
        .map(|word| word.as_str().unwrap())
        .collect()
}

impl Probe {
    /// Runs the Client with `args` in the Workspace.
    fn client(&self, args: &[&str], mock: &MockProvider) -> Run {
        run(self.command(&self.workspace, args, mock))
    }

    /// Runs `args` and requires `stdout`, an empty stderr and exit status 0.
    fn answers(&self, args: &[&str], mock: &MockProvider, stdout: &str) {
        let run = self.client(args, mock);
        assert_eq!(run.stdout, stdout, "{args:?}: {}", run.stderr);
        assert_eq!(
            (run.status.code(), run.stderr.as_str()),
            (Some(0), ""),
            "{args:?}"
        );
    }

    /// The record of the job `short`.
    fn job(&self, short: &str) -> Value {
        self.read(&format!("jobs/{short}/state.json"))
    }
}

/// The entry `template` records, with each placeholder `values` names replaced by its value.
fn entry(template: &Value, values: &[(&str, Value)]) -> Value {
    let members = (template.as_object().unwrap().iter()).map(|(key, value)| {
        let placed = (value.as_str())
            .and_then(|text| values.iter().find(|(name, _)| *name == text))
            .map(|(_, value)| value.clone());
        (key.clone(), placed.unwrap_or_else(|| value.clone()))
    });
    Value::Object(members.collect())
}

/// What `agents --json` prints for `entries`: a JSON array indented by two spaces and a line
/// break (agents-list-piped.json `expected.format`).
fn printed(entries: &[Value]) -> String {
    format!("{}\n", serde_json::to_string_pretty(entries).unwrap())
}

/// The profile's service, as its lock names it: its pid and start time.
fn service_of(probe: &Probe) -> (u32, u64) {
    let lock = probe.read("daemon.lock");
    (number(&lock["pid"]) as u32, number(&lock["procStartFt"]))
}

/// Waits until `service` has exited and returns when its process was seen gone; its control
/// pipe must be gone too.
fn service_gone(probe: &Probe, service: (u32, u64)) -> Instant {
    assert!(
        processes::ends_within(service.0, service.1, Duration::from_secs(60)),
        "the service still runs"
    );
    let gone = Instant::now();
    let nonce = fs::read_to_string(probe.profile.join("daemon/pipe.key")).unwrap();
    let pipe = format!(r"\\.\pipe\ryuzi-daemon-{}-control", nonce.trim());
    wait_for(Duration::from_secs(10), "the control pipe to close", || {
        let opened = fs::OpenOptions::new().read(true).write(true).open(&pipe);
        opened
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            .then_some(())
    });
    gone
}

/// The job's Session id.
fn session_of(probe: &Probe, short: &str) -> String {
    probe.job(short)["sessionId"].as_str().unwrap().to_owned()
}

/// AC1 and AC2 at AS4 against agents-list-piped.json `expected.agentsPiped`, `noSession`,
/// `format`, `order`, `running`, `idleWithoutPrompt` and `stopped`, and `negativePaths[1]`.
/// `agents` on a pipe refuses with or without a Session; `agents --json` prints `[]` before any
/// launch and starts nothing; a Session is listed during its held Turn and after it, then an
/// idle one without a prompt after it by its later start; a stopped Session leaves the list and
/// stays under --all with the job's creation as its start, also once the service has exited.
/// Without a helper Model no label renames a Session after its Turn, so its name stays the prompt.
#[test]
fn agents_json_lists_each_session_from_its_turn_to_its_stop() {
    let fixture = recorded(AGENTS);
    let expected = &fixture["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let ws = json!(probe.workspace.to_string_lossy());
    let refuses = || {
        let run = probe.client(&["agents"], &mock);
        assert_eq!(run.stderr, ryuzi(&expected["agentsPiped"]["stderrUtf8"]));
        assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    };
    refuses();
    let empty = &expected["noSession"];
    for argv in [&empty["argv"], &empty["alsoArgv"]] {
        probe.answers(&words(argv), &mock, empty["stdoutUtf8"].as_str().unwrap());
    }
    let unknown = &fixture["negativePaths"][1];
    let run = probe.client(&words(&unknown["argv"]), &mock);
    assert_eq!(run.stderr, unknown["stderrUtf8"].as_str().unwrap());
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    assert!(
        !probe.exists("daemon.lock"),
        "a listing started the service"
    );

    let launch = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    let session = session_of(&probe, &short);
    let busy = registered(&probe, &short);
    owned.record();
    wait_for(Duration::from_secs(60), "the Turn's request", || {
        main_requests(&mock).into_iter().next()
    });
    let values = |registration: &Value| {
        vec![
            ("{sessionPid}", registration["pid"].clone()),
            ("{short}", json!(short)),
            ("{ws}", ws.clone()),
            ("{sessionStartMs}", registration["startedAt"].clone()),
            ("{S}", json!(session)),
        ]
    };
    let during = entry(&expected["running"]["duringTurn"], &values(&busy));
    for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
        probe.answers(args, &mock, &printed(std::slice::from_ref(&during)));
    }
    refuses();

    mock.tick(100);
    let idle = wait_for(Duration::from_secs(60), "an idle Session", || {
        (probe.session(&short)).filter(|record| record["status"] == "idle")
    });
    let mut after = entry(&expected["running"]["afterTurn"], &values(&idle));
    after["name"] = "Say hello.".into();
    for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
        probe.answers(args, &mock, &printed(&[after.clone()]));
    }

    let second = probe.bg(&["--bg"], &mock);
    owned.record();
    let other = short_of(&second.stdout);
    let registration = registered(&probe, &other);
    owned.record();
    let blocked = json!({
        "pid": registration["pid"], "id": other, "cwd": ws, "kind": "background",
        "startedAt": registration["startedAt"], "sessionId": session_of(&probe, &other),
        "name": other, "status": "idle", "state": "blocked",
    });
    let recorded_idle = entry(&expected["idleWithoutPrompt"], &[("{short}", json!(other))]);
    for key in ["id", "name", "status", "state"] {
        assert_eq!(blocked[key], recorded_idle[key], "{key}");
    }
    probe.answers(
        &["agents", "--json"],
        &mock,
        &printed(&[after, blocked.clone()]),
    );

    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    let mut stopped = entry(
        &expected["stopped"]["withAll"],
        &[
            ("{short}", json!(short)),
            ("{ws}", ws.clone()),
            ("{jobCreatedMs}", probe.job(&short)["createdAt"].clone()),
            ("{S}", json!(session)),
        ],
    );
    stopped["name"] = "Say hello.".into();
    probe.answers(
        &["agents", "--json"],
        &mock,
        &printed(std::slice::from_ref(&blocked)),
    );
    let both = printed(&[stopped.clone(), blocked]);
    probe.answers(&["agents", "--json", "--all"], &mock, &both);
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    let stopped_idle = json!({
        "id": other, "cwd": ws, "kind": "background",
        "startedAt": probe.job(&other)["createdAt"], "sessionId": session_of(&probe, &other),
        "state": "stopped",
    });
    let without_all = expected["stopped"]["withoutAll"].as_str().unwrap();
    probe.answers(&["agents", "--json"], &mock, without_all);
    let both = printed(&[stopped, stopped_idle]);
    probe.answers(&["agents", "--json", "--all"], &mock, &both);
    service_gone(&probe, service);
    probe.answers(&["agents", "--json", "--all"], &mock, &both);
    owned.end();
}

/// AC2 at AS4 against agents-list-piped.json `expected.exitedOnItsOwn` and
/// `expected.afterRestart`, from the recorded registrations and job states and without a
/// restart of ticket 64. No service runs; the roster still names the Session's worker, for which
/// a process of this test stands, alive. The registration the ended Session left is not listed
/// and `agents --json` removes it; the job is listed without pid and status, as working, until
/// a new Session process registers for it, the same stand-in, whose pid, start and status it
/// then lists. Nothing is started.
#[test]
fn agents_json_passes_over_a_stale_registration_and_takes_a_restarted_one() {
    use std::os::windows::process::CommandExt;
    let fixture = recorded(AGENTS);
    let expected = &fixture["expected"];
    let probe = Probe::new();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = json!(probe.workspace.to_string_lossy());
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    // A process that waits for the input this test holds, with no window.
    let mut stand_in = Command::new("cmd.exe")
        .args(["/d", "/k"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let me = stand_in.id();
    let started = processes::started(me).unwrap();
    owned.recorded.push((me, started));
    let job = |state: &str, detail: &str, tempo: &str| {
        let job = json!({
            "short": short, "sessionId": id, "resumeSessionId": id, "daemonShort": short,
            "cwd": ws, "template": "bg", "backend": "daemon", "intent": "Say hello.",
            "name": null, "state": state, "detail": detail, "tempo": tempo,
            "createdAt": 1_000, "updatedAt": 2_000,
        });
        fs::create_dir_all(probe.profile.join("jobs").join(short)).unwrap();
        let path = probe.profile.join(format!("jobs/{short}/state.json"));
        fs::write(path, job.to_string()).unwrap();
    };
    let roster = json!({"workers": {short: {"pid": me, "procStart": started, "sessionId": id,
        "attempt": 1, "cwd": ws}}});
    fs::create_dir_all(probe.profile.join("daemon")).unwrap();
    fs::write(probe.profile.join("daemon/roster.json"), roster.to_string()).unwrap();
    let mut gone = Command::new("cmd.exe")
        .args(["/d", "/c", "exit 0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let dead = gone.id();
    gone.wait().unwrap();
    let registration = |pid: u32, start: u64, at: u64| {
        json!({"pid": pid, "procStart": start, "sessionId": id, "cwd": ws, "startedAt": at,
            "kind": "bg", "jobId": short, "name": "Say hello.", "status": "idle"})
    };
    let sessions = probe.profile.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let stale = sessions.join(format!("{dead}.json"));
    fs::write(&stale, registration(dead, 1, 1_500).to_string()).unwrap();
    let values = [
        ("{short}", json!(short)),
        ("{ws}", ws.clone()),
        ("{jobCreatedMs}", json!(1_000)),
        ("{S}", json!(id)),
        ("{newSessionPid}", json!(me)),
        ("{newSessionStartMs}", json!(3_000)),
    ];
    let named = |template: &Value| {
        let mut entry = entry(template, &values);
        entry["name"] = "Say hello.".into();
        printed(&[entry])
    };
    let restart = &expected["afterRestart"];
    let states = &restart["jobStates"];
    for job_state in [&states[0]["job"], &states[1]["job"]] {
        job(
            job_state["state"].as_str().unwrap(),
            job_state["detail"].as_str().unwrap(),
            job_state["tempo"].as_str().unwrap(),
        );
        let until = named(&restart["untilRestarted"]["entry"]);
        assert_eq!(until, named(&expected["exitedOnItsOwn"]["withoutAll"]));
        for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
            probe.answers(args, &mock, &until);
        }
        assert!(!stale.exists(), "the stale registration is still there");
        fs::write(&stale, registration(dead, 1, 1_500).to_string()).unwrap();
    }
    let ready = &states[2]["job"];
    job(
        ready["state"].as_str().unwrap(),
        ready["detail"].as_str().unwrap(),
        ready["tempo"].as_str().unwrap(),
    );
    let new = sessions.join(format!("{me}.json"));
    fs::write(&new, registration(me, started, 3_000).to_string()).unwrap();
    let restarted = named(&restart["restarted"]["entry"]);
    for args in [&["agents", "--json"][..], &["agents", "--json", "--all"]] {
        probe.answers(args, &mock, &restarted);
    }
    assert!(new.exists(), "a live registration was removed");
    assert!(
        !probe.exists("daemon.lock"),
        "a listing started the service"
    );
    drop(stand_in.stdin.take());
    stand_in.wait().unwrap();
    owned.end();
}

/// AC3 at AS4 against agents-cwd-piped.json and chunk-2jcy6e18.js `u`:
/// the Workspace, its parent, `.`, `..`,
/// another letter case and forward slashes list the Session; a sibling, a folder inside the
/// Workspace, a missing folder and another drive do not; --all adds the stopped Session under
/// the same filter, also once the service has exited. The extra operand of a second stop draws
/// the recorded warning, and `agents` refuses an operand and a --cwd without a value.
#[test]
fn agents_json_cwd_lists_the_sessions_of_a_folder_and_below_it() {
    let fixture = recorded(CWD);
    let expected = &fixture["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let ws = probe.workspace.to_string_lossy().into_owned();
    let parent = probe.workspace.parent().unwrap();
    let name = probe.workspace.file_name().unwrap().to_string_lossy();
    let sibling = parent.join(format!("{name}-sib"));
    let nested = probe.workspace.join("sub");
    fs::create_dir(&sibling).unwrap();
    fs::create_dir(&nested).unwrap();
    let other_drive = match ws.to_ascii_uppercase().starts_with("C:") {
        true => r"Z:\",
        false => r"C:\",
    };
    let place = |word: &str| -> String {
        match word {
            r"C:\" => other_drive.to_owned(),
            text => text
                .replace("{parent}", &parent.to_string_lossy())
                .replace("{sibling}", &sibling.to_string_lossy())
                .replace("{nested}", &nested.to_string_lossy())
                .replace("{WS}", &ws.to_uppercase())
                .replace("{wsForward}", &ws.replace('\\', "/"))
                .replace("{ws}", &ws),
        }
    };

    let launch = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    let session = session_of(&probe, &short);
    let idle = wait_for(Duration::from_secs(60), "an idle Session", || {
        (probe.session(&short)).filter(|record| record["status"] == "idle")
    });
    owned.record();
    let running = entry(
        &expected["running"]["entry"],
        &[
            ("{sessionPid}", idle["pid"].clone()),
            ("{short}", json!(short)),
            ("{ws}", json!(ws)),
            ("{sessionStartMs}", idle["startedAt"].clone()),
            ("{S}", json!(session)),
            ("{label}", json!("Say hello.")),
        ],
    );
    let listings = expected["listings"].as_array().unwrap();
    let check = |when: &str, listed: &Value| {
        for listing in listings.iter().filter(|listing| listing["when"] == when) {
            let args: Vec<String> = words(&listing["argv"]).into_iter().map(&place).collect();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let stdout = match listing["lists"].as_bool().unwrap() {
                true => printed(std::slice::from_ref(listed)),
                false => "[]\n".to_owned(),
            };
            probe.answers(&args, &mock, &stdout);
        }
    };
    check("running", &running);

    let stop = &expected["stop"];
    let run = probe.client(&["stop", &short], &mock);
    let stdout = stop["stdoutUtf8"]
        .as_str()
        .unwrap()
        .replace("{short}", &short);
    assert_eq!(run.stdout, stdout);
    assert_eq!((run.status.code(), run.stderr.as_str()), (Some(0), ""));
    let extra = &expected["stopWithExtraOperand"];
    let run = probe.client(&["stop", &short, "extra"], &mock);
    let stdout = extra["stdoutUtf8"]
        .as_str()
        .unwrap()
        .replace("{short}", &short);
    assert_eq!(run.stdout, stdout);
    assert_eq!(run.stderr, extra["stderrUtf8"].as_str().unwrap());
    assert_eq!(run.status.code(), Some(0));
    let stopped = entry(
        &expected["stopped"]["entry"],
        &[
            ("{short}", json!(short)),
            ("{ws}", json!(ws)),
            ("{jobCreatedMs}", probe.job(&short)["createdAt"].clone()),
            ("{S}", json!(session)),
            ("{label}", json!("Say hello.")),
        ],
    );
    check("stopped", &stopped);
    let prefix = &expected["stopByPrefix"];
    let args = words(&prefix["argv"]);
    assert_eq!(args[1], "{short4}");
    let line = prefix["stdoutUtf8"]
        .as_str()
        .unwrap()
        .replace("{short}", &short);
    probe.answers(&[args[0], &short[..4]], &mock, &line);
    service_gone(&probe, service);
    check("stopped, the service gone", &stopped);
    for refusal in &fixture["negativePaths"].as_array().unwrap()[..2] {
        let run = probe.client(&words(&refusal["argv"]), &mock);
        assert_eq!(run.stderr, ryuzi(&refusal["stderrUtf8"]));
        assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    }
    owned.end();
}

/// AC3, the piped listings in agents-filters-120x40.json. The second Turn stays held
/// while the first Session stops. Without a label its name is its original prompt.
#[test]
fn agents_json_all_keeps_the_order_across_two_workspaces() {
    let fixture = recorded(include_str!(
        "../../../tests/fixtures/background/agents-filters-120x40.json"
    ));
    let case = &fixture["expected"]["agentsJsonAll"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let ws2 = probe.workspace.with_file_name("ws2");
    fs::create_dir(&ws2).unwrap();
    let mut state = probe.read(".ryuzi.json");
    state["projects"][ws2.to_string_lossy().replace('\\', "/")] =
        json!({"hasTrustDialogAccepted":true});
    fs::write(probe.profile.join(".ryuzi.json"), state.to_string()).unwrap();
    let script = probe.dirs.harness().join("hold-second.sse");
    let gate = probe.dirs.harness().join("release-second");
    fs::write(
        &script,
        format!(
            "@match BG_FILTER_ACTIVE\n@hold {}\n\n{}",
            gate.display(),
            common::mock::text_script("msg_second", "Done")
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "BG_FILTER_DONE",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let first = probe.bg(&["--bg", "BG_FILTER_DONE_PROMPT"], &mock);
    let short = short_of(&first.stdout);
    let service = service_of(&probe);
    let idle = wait_for(Duration::from_secs(60), "first Session idle", || {
        probe
            .session(&short)
            .filter(|record| record["status"] == "idle")
    });
    owned.record();
    let second = run(probe.command(&ws2, &["--bg", "BG_FILTER_ACTIVE"], &mock));
    let other = short_of(&second.stdout);
    let busy = registered(&probe, &other);
    owned.record();
    wait_for(Duration::from_secs(60), "second Turn held", || {
        mock.log()
            .iter()
            .any(|record| record["type"].str() == "held")
            .then_some(())
    });
    let check = |when: &str| {
        let run = probe.client(&words(&case["argv"]), &mock);
        assert_eq!((run.status.code(), run.stderr.as_str()), (Some(0), ""));
        let listed: Vec<Value> = serde_json::from_str(&run.stdout).unwrap();
        let rows = case[when].as_array().unwrap();
        assert_eq!(listed.len(), rows.len());
        for (actual, row) in listed.iter().zip(rows) {
            let expected = entry(
                row,
                &[
                    ("{short}", json!(short)),
                    ("{short2}", json!(other)),
                    ("{ws}", json!(probe.workspace)),
                    ("{ws2}", json!(ws2)),
                    ("{sessionPid}", idle["pid"].clone()),
                    ("{sessionPid2}", busy["pid"].clone()),
                    ("ok", json!("BG_FILTER_DONE_PROMPT")),
                ],
            );
            for key in ["pid", "id", "cwd", "name", "status", "state"] {
                assert_eq!(actual.get(key), expected.get(key), "{when} {key}");
            }
        }
    };
    check("before");
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    check("afterStop");
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    service_gone(&probe, service);
    owned.end();
}

/// AC4 at AS4 with a second Client, against chunk-2jcy6e18.js (`kind`, `parkedJobId` and
/// `waitingFor`) and the registration of chunk-48dbct1s.js; read from source, not measured. An
/// interactive shell, hosted by a worker for its terminal but with no job, registers its process
/// in `sessions/<pid>.json` as kind interactive, with its Session, its Workspace, its start, its
/// derived name and its status, and `agents --json` lists it without an id. Once its process has
/// been ended from outside, the registration it left is removed and nothing is listed.
#[test]
fn an_interactive_session_registers_and_a_second_client_lists_it() {
    use std::os::windows::process::CommandExt;
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let pipe = format!(r"\\.\pipe\ryuzi-test-{}-interactive", std::process::id());
    let program = env!("CARGO_BIN_EXE_ryuzi");
    let mut worker = probe
        .command(
            &probe.workspace,
            &["--bg-pty-host", &pipe, "200", "50", "--", program],
            &mock,
        )
        .env_remove("RYUZI_BACKGROUND_JOB")
        .creation_flags(8) // DETACHED_PROCESS
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let worker_process = (worker.id(), processes::started(worker.id()).unwrap());
    owned.recorded.push(worker_process);
    let mut line = String::new();
    BufReader::new(worker.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ready"], true);
    let tree = Tree::beneath(worker_process, pipe, &mut owned);
    let mut input = worker.stdin.take().unwrap();
    input.write_all(b"start\n").unwrap();
    let path = probe
        .profile
        .join(format!("sessions/{}.json", tree.shell.0));
    let record = wait_for(Duration::from_secs(60), "the shell's registration", || {
        let text = fs::read_to_string(&path).ok()?;
        serde_json::from_str::<Value>(&text).ok()
    });
    let ws = probe.workspace.to_string_lossy().into_owned();
    assert_eq!(record["pid"], tree.shell.0);
    assert_eq!(record["kind"], "interactive");
    assert_eq!(record["cwd"], ws.as_str());
    assert!(is_uuid(record["sessionId"].as_str().unwrap()), "{record}");
    assert_eq!(record["status"], "idle");
    assert!(record.get("jobId").is_none(), "{record}");
    // chunk-48dbct1s.js `kd`: the Workspace's folder name as a slug, then one random byte.
    let name = record["name"].as_str().unwrap();
    let (slug, byte) = name.rsplit_once('-').unwrap();
    assert_eq!(slug, "workspace");
    assert!(byte.len() == 2 && byte.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    let listed = json!({
        "pid": tree.shell.0, "cwd": ws, "kind": "interactive", "startedAt": record["startedAt"],
        "sessionId": record["sessionId"], "name": name, "status": "idle",
    });
    probe.answers(
        &["agents", "--json"],
        &mock,
        &printed(std::slice::from_ref(&listed)),
    );
    let all = ["agents", "--json", "--all", "--cwd", &ws];
    probe.answers(&all, &mock, &printed(&[listed]));
    let elsewhere = probe.workspace.parent().unwrap().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let elsewhere = elsewhere.to_string_lossy();
    probe.answers(&["agents", "--json", "--cwd", &elsewhere], &mock, "[]\n");
    drop(input);
    tree.gone();
    worker.wait().unwrap();
    assert!(
        path.exists(),
        "a process ended from outside removed its registration"
    );
    probe.answers(&["agents", "--json"], &mock, "[]\n");
    assert!(!path.exists(), "the stale registration is still there");
    owned.end();
}

/// AC5 at AS4 against stop-and-kill.json `expected.stop`, `expected.kill` and
/// `expected.stopAgain`: `stop` and `kill` print the recorded line and exit 0; the Session's
/// process, its console host and its worker are gone within a second of the command's exit;
/// the job is kept as stopped with its terminal times, the journal is kept, and the
/// registration and pid file are removed. So is the pending wake-up of a /loop, which a stopped
/// Session does not take up again (chunk-06334fgv.js, the stop handler). A second stop, with the
/// service running and after it has exited, prints the same and starts nothing.
#[test]
fn stop_and_kill_end_the_session_tree_and_keep_its_job_and_journal() {
    let fixture = recorded(STOPS);
    let expected = &fixture["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let mut shorts = Vec::new();
    for prompt in ["Say hello.", "Say hello again."] {
        let launch = probe.bg(&["--bg", prompt], &mock);
        owned.record();
        let short = short_of(&launch.stdout);
        wait_for(Duration::from_secs(60), "the Turn's journal", || {
            let idle = probe.session(&short)?["status"] == "idle";
            (idle && probe.journal(&session_of(&probe, &short)).is_some()).then_some(())
        });
        owned.record();
        shorts.push(short);
    }
    let service = service_of(&probe);
    let cases = [
        (&shorts[0], &expected["stop"]),
        (&shorts[1], &expected["kill"]),
    ];
    for (short, case) in cases {
        let tree = Tree::record(&probe, short, &mut owned);
        let args: Vec<String> = match case.get("argv") {
            Some(argv) => (words(argv).iter())
                .map(|word| word.replace("{short}", short))
                .collect(),
            None => vec!["stop".into(), short.clone()],
        };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let kept = format!("jobs/{short}/.pending-wakeup");
        fs::write(probe.profile.join(&kept), "{}").unwrap();
        let run = probe.client(&args, &mock);
        let deadline = Instant::now() + Duration::from_secs(1);
        let stdout = case["stdoutUtf8"]
            .as_str()
            .unwrap()
            .replace("{short}", short);
        assert_eq!(run.stdout, stdout, "{args:?}: {}", run.stderr);
        assert_eq!(
            (run.status.code(), run.stderr.as_str()),
            (Some(0), ""),
            "{args:?}"
        );
        for (pid, started) in [tree.shell, tree.console, tree.worker] {
            assert!(
                processes::ends_within(
                    pid,
                    started,
                    deadline.saturating_duration_since(Instant::now())
                ),
                "{args:?}: {pid} still runs a second after the command"
            );
        }
        let job = probe.job(short);
        assert_eq!(
            (&job["state"], &job["detail"], &job["tempo"]),
            (&json!("stopped"), &json!("stopped"), &json!("idle")),
            "{job}"
        );
        assert!(number(&job["firstTerminalAt"]) <= number(&job["lastTerminalAt"]));
        let journal = probe.journal(&session_of(&probe, short));
        assert!(journal.is_some(), "the journal is gone");
        wait_for(
            Duration::from_secs(10),
            "the registration's removal",
            || {
                let pid_file = probe.exists(&format!("daemon/pty-pids/{short}.pid"));
                (probe.session(short).is_none() && !pid_file).then_some(())
            },
        );
        assert!(!probe.exists(&kept), "{args:?}: the wake-up is still kept");
        let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
        assert!(
            log.contains(&format!("bg settled {short} (killed)")),
            "{log}"
        );
    }
    let again = &expected["stopAgain"];
    let stdout = (again["stdoutUtf8"].as_str().unwrap()).replace("{short}", &shorts[0]);
    let before = probe.read("daemon/roster.json");
    probe.answers(&["stop", &shorts[0]], &mock, &stdout);
    assert_eq!(
        probe.read("daemon/roster.json"),
        before,
        "a worker was started"
    );
    service_gone(&probe, service);
    probe.answers(&["stop", &shorts[0]], &mock, &stdout);
    assert!(!probe.exists("daemon.lock"), "the stop started a service");
    assert_eq!(probe.job(&shorts[0])["state"], "stopped");
    owned.end();
}

/// AC6 at AS4 against stop-and-kill.json `negativePaths[0]` and `[1]` and agents-cwd-piped.json
/// `negativePaths[2]`: an unknown id, a missing one and an unknown option are refused in the
/// recorded words, by `stop` and `kill` alike, and nothing is started.
#[test]
fn stop_refuses_an_unknown_id_a_missing_one_and_an_unknown_option() {
    let stops = recorded(STOPS);
    let cwd = recorded(CWD);
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let before = probe.entries();
    let cases = [
        &stops["negativePaths"][0],
        &stops["negativePaths"][1],
        &cwd["negativePaths"][2],
    ];
    for case in cases {
        for argv in [&case["argv"], &case["alsoArgv"]] {
            if argv.is_null() {
                continue;
            }
            let run = probe.client(&words(argv), &mock);
            assert_eq!(run.stderr, ryuzi(&case["stderrUtf8"]), "{argv}");
            assert_eq!(
                (run.status.code(), run.stdout.as_str()),
                (Some(1), ""),
                "{argv}"
            );
        }
    }
    assert_eq!(probe.entries(), before, "a refused stop left an effect");
    owned.end();
}

/// AC6, an injected fault, checked locally and not measured (spec: a stop that cannot be
/// confirmed is not reported as done): the service does not confirm the stop, so `stop` says
/// it couldn't confirm it, prints nothing on stdout and fails; the Session keeps running and its
/// job is not stopped.
#[test]
fn an_unconfirmed_stop_is_not_reported_as_done() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = faulty(&probe, "kill", &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    registered(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    let run = probe.client(&["stop", &short], &mock);
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    let unconfirmed = format!("couldn't confirm {short} was stopped — ");
    assert!(run.stderr.starts_with(&unconfirmed), "{:?}", run.stderr);
    assert!(run.stderr.ends_with('\n') && run.stderr.lines().count() == 1);
    assert_eq!(probe.job(&short)["state"], "working");
    for (pid, started) in [tree.shell, tree.console, tree.worker] {
        assert!(processes::running(pid, started));
    }
    owned.end();
}

/// A directory may exist before acceptance or contain stale records after a service exit.
/// Neither is confirmation that a worker received the stop.
#[test]
fn stop_without_a_worker_does_not_claim_an_unsettled_job() {
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = "0c12c12c";
    let folder = probe.profile.join("jobs").join(short);
    fs::create_dir_all(&folder).unwrap();
    let check = || {
        let run = probe.client(&["stop", short], &mock);
        assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
        assert!(run
            .stderr
            .starts_with("couldn't confirm 0c12c12c was stopped — "));
    };
    let launch = probe.bg(&["--bg"], &mock);
    let other = short_of(&launch.stdout);
    registered(&probe, &other);
    check();
    assert!(!folder.join("state.json").exists());
    let mut job = probe.job(&other);
    job["short"] = short.into();
    job["daemonShort"] = short.into();
    job["sessionId"] = "0c12c12c-1111-4222-8333-c12c12c00001".into();
    job["resumeSessionId"] = job["sessionId"].clone();
    fs::write(folder.join("state.json"), job.to_string()).unwrap();
    fs::write(probe.profile.join("daemon/pty-pids/0c12c12c.pid"), "0").unwrap();
    check();
    let service = service_of(&probe);
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    service_gone(&probe, service);
    check();
    let stale = json!({"workers": {short: {"pid": service.0, "procStart": service.1}}});
    fs::write(probe.profile.join("daemon/roster.json"), stale.to_string()).unwrap();
    check();
    assert_eq!(probe.job(short), job);
    owned.end();
}

/// A reader that denies deletion prevents the atomic replacement of the job.
#[test]
fn stop_without_a_durable_record_is_unconfirmed() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&["--bg"], &mock);
    let short = short_of(&launch.stdout);
    registered(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(probe.profile.join(format!("jobs/{short}/state.json")))
        .unwrap();
    let run = probe.client(&["stop", &short], &mock);
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    assert!(run
        .stderr
        .starts_with(&format!("couldn't confirm {short} was stopped — ")));
    assert!(run.stderr.contains("record"), "{}", run.stderr);
    assert_eq!(probe.job(&short)["state"], "working");
    drop(reader);
    tree.gone();
    owned.end();
}

/// The Client has the acknowledgement but is still connected. A stop must release the
/// suspended worker and its registration without awaiting the Client or starting the Turn.
#[test]
fn stop_releases_an_acknowledged_session_before_resume() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let first = probe.bg(&["--bg"], &mock);
    let other = short_of(&first.stdout);
    registered(&probe, &other);
    let id = "0c12c12c-1111-4222-8333-c12c12c00001";
    let short = &id[..8];
    let request = json!({"op":"dispatch","d":{"proto":1,"short":short,"sessionId":id,
        "cwd":probe.workspace,"prompt":"Say hello.","options":[],"createdAt":1,"source":"shell"}});
    let hold = probe.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let (answer, connection) = probe.control_open(request);
    assert_eq!(answer["ok"], true);
    let tree = Tree::record(&probe, short, &mut owned);
    assert!(probe.session(short).is_none());
    let listed: Value =
        serde_json::from_str(&probe.client(&["agents", "--json"], &mock).stdout).unwrap();
    assert_eq!(listed[0]["id"], short);
    assert_eq!(listed[0]["state"], "working");
    assert!(listed[0].get("pid").is_none());
    probe.answers(&["stop", short], &mock, &format!("stopped {short}\n"));
    tree.gone();
    assert!(!probe.exists("daemon/pty-pids/0c12c12c.pid"));
    assert!(probe.read("daemon/roster.json")["workers"]
        .get(short)
        .is_none());
    assert_eq!(probe.job(short)["state"], "stopped");
    assert!(main_requests(&mock).is_empty());
    assert!(probe.journal(id).is_none());
    drop(connection);
    fs::remove_file(hold).unwrap();
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    service_gone(&probe, service_of(&probe));
    owned.end();
}

/// The idle thread can be descheduled for a Session's entire lifetime. Its original
/// startup deadline no longer applies when it next observes zero Sessions.
#[test]
fn idle_exit_uses_the_last_settlement_even_after_two_wakes_together() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = faulty(&probe, "slow-idle", &mock);
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    registered(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    let start = Instant::now();
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    tree.gone();
    wait_for(Duration::from_secs(10), "the last settlement", || {
        let log = fs::read_to_string(probe.profile.join("daemon.log")).ok()?;
        log.contains(&format!("bg settled {short} (killed)"))
            .then_some(())
    });
    fs::write(probe.profile.join("release"), "").unwrap();
    assert!(
        processes::ends_within(service.0, service.1, Duration::from_secs(20)),
        "the service kept its startup deadline"
    );
    assert!(service_gone(&probe, service).duration_since(start) >= Duration::from_secs(5));
    owned.end();
}

/// Hold the service between its idle decision and releasing its lock. A reader with
/// read/write sharing but no delete sharing keeps the stale lock for the next service.
#[test]
fn an_exiting_service_refuses_dispatch_and_the_next_launch_takes_the_lock() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = faulty(&probe, "exiting", &mock);
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    registered(&probe, &short);
    owned.record();
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(probe.profile.join("daemon.lock"))
        .unwrap();
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    wait_for(
        Duration::from_secs(30),
        "the service to begin exiting",
        || {
            let log = fs::read_to_string(probe.profile.join("daemon.log")).ok()?;
            log.contains("idle 5s with no clients").then_some(())
        },
    );
    let before = probe.entries();
    let refused = probe.bg(&["--bg"], &mock);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(refused.stdout, "");
    assert_eq!(
        refused.stderr,
        "Couldn't start the session — the background service is shutting down\n"
    );
    assert_eq!(probe.entries(), before);
    assert_eq!(probe.control(json!({"op":"list"}))["jobs"], json!([]));
    fs::write(probe.profile.join("release"), "").unwrap();
    service_gone(&probe, service);
    assert!(probe.exists("daemon.lock"));
    let cold = probe.bg(&["--bg"], &mock);
    assert_eq!(cold.stderr, STARTING);
    let next = service_of(&probe);
    assert_ne!(next, service);
    let short = short_of(&cold.stdout);
    registered(&probe, &short);
    owned.record();
    drop(reader);
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    service_gone(&probe, next);
    assert!(!probe.exists("daemon.lock"));
    owned.end();
}

/// chunk-fhsb242g.js rejects invalid state and files over 8 MiB before listing them.
#[test]
fn agents_json_skips_invalid_job_files() {
    let probe = Probe::new();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let folder = probe.profile.join("jobs/0c12c12c");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("state.json");
    for text in ["[]", "true", "1", "null", "{}", "not json"] {
        fs::write(&path, text).unwrap();
        probe.answers(&["agents", "--json", "--all"], &mock, "[]\n");
    }
    let job = json!({"short":"0c12c12c","cwd":"D:/work","sessionId":"0c12c12c-1111-4222-8333-c12c12c00001",
        "createdAt":1,"updatedAt":2,"state":"working","detail":"","template":"bg","intent":""});
    let mut file = fs::File::create(&path).unwrap();
    write!(file, "{job}").unwrap();
    file.write_all(&vec![b' '; 8 * 1024 * 1024]).unwrap();
    drop(file);
    probe.answers(&["agents", "--json", "--all"], &mock, "[]\n");
    fs::write(&path, job.to_string()).unwrap();
    let run = probe.client(&["agents", "--json", "--all"], &mock);
    assert_eq!(
        serde_json::from_str::<Value>(&run.stdout).unwrap()[0]["id"],
        "0c12c12c"
    );
    for key in [
        "detail",
        "template",
        "intent",
        "updatedAt",
        "cwd",
        "state",
        "sessionId",
        "createdAt",
    ] {
        let mut invalid = job.clone();
        invalid.as_object_mut().unwrap().remove(key);
        fs::write(&path, invalid.to_string()).unwrap();
        probe.answers(&["agents", "--json", "--all"], &mock, "[]\n");
        invalid[key] = json!([]);
        fs::write(&path, invalid.to_string()).unwrap();
        probe.answers(&["agents", "--json", "--all"], &mock, "[]\n");
    }
    owned.end();
}

#[test]
fn agents_json_skips_noncanonical_job_names() {
    let probe = Probe::new();
    let mock = probe.mock();
    let copy = probe.profile.join("jobs/0C12C12C");
    fs::create_dir_all(&copy).unwrap();
    let job = json!({"short":"0C12C12C","cwd":"D:/work","sessionId":"0c12c12c-1111-4222-8333-c12c12c00001",
        "createdAt":1,"updatedAt":2,"state":"working","detail":"","template":"bg","intent":""});
    fs::write(copy.join("state.json"), job.to_string()).unwrap();
    probe.answers(&["agents", "--json", "--all"], &mock, "[]\n");
}

#[test]
fn stop_does_not_settle_a_different_session_with_the_same_short_id() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&["--bg"], &mock);
    let short = short_of(&launch.stdout);
    registered(&probe, &short);
    let tree = Tree::record(&probe, &short, &mut owned);
    let service = service_of(&probe);
    let mut job = probe.job(&short);
    job["sessionId"] = format!("{short}-1111-4222-8333-c12c12c00001").into();
    let path = probe.profile.join(format!("jobs/{short}/state.json"));
    fs::write(&path, job.to_string()).unwrap();
    let run = probe.client(&["stop", &short], &mock);
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    assert!(run.stderr.contains("couldn't confirm"));
    assert_eq!(probe.job(&short), job);
    tree.gone();
    service_gone(&probe, service);
    owned.end();
}

/// Registration identity comes from the decimal pid filename. A copy is not another
/// process, and unrelated JSON never belongs to stale-registration cleanup
/// (chunk-cappy2yf.js v, q and chunk-xpddsh3c.js Hqn, _ec).
#[test]
fn agents_json_reads_only_bounded_pid_registrations() {
    let probe = Probe::new();
    let mock = probe.mock();
    let pid = std::process::id();
    let sessions = probe.profile.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let path = sessions.join(format!("{pid}.json"));
    let copy = sessions.join("copy.json");
    let waiting = json!({"pid":pid,"cwd":probe.workspace,"kind":"interactive","startedAt":1,
        "status":"waiting","waitingFor":"permission"});
    fs::write(&path, waiting.to_string()).unwrap();
    fs::copy(&path, &copy).unwrap();
    let args = ["agents", "--json"];
    probe.answers(&args, &mock, &printed(std::slice::from_ref(&waiting)));
    fs::write(&copy, r#"{"pid":1}"#).unwrap();
    let mut oversized = waiting.to_string();
    oversized.extend(std::iter::repeat_n(' ', 262_145 - oversized.len()));
    fs::write(&path, oversized).unwrap();
    probe.answers(&args, &mock, "[]\n");
    assert!(path.exists() && copy.exists());
    let mut record = waiting.clone();
    record["pid"] = json!(1);
    fs::write(&path, record.to_string()).unwrap();
    probe.answers(&args, &mock, &printed(&[waiting]));
}

/// chunk-xpddsh3c.js Sec and chunk-cappy2yf.js q supply defaults for missing or
/// invalid fields and omit invalid optional fields before listing a live process.
#[test]
fn agents_json_normalizes_incomplete_pid_registrations() {
    let probe = Probe::new();
    let mock = probe.mock();
    let pid = std::process::id();
    let sessions = probe.profile.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let path = sessions.join(format!("{pid}.json"));
    let args = ["agents", "--json"];
    let expected = json!({"pid":pid,"cwd":"?","kind":"interactive","startedAt":0});
    for record in [
        json!({"kind":"interactive"}),
        json!({"kind":"interactive","cwd":[],"startedAt":"bad","sessionId":true,"status":"bad"}),
        json!({"kind":"interactive","startedAt":-1,"parkedJobId":false}),
    ] {
        fs::write(&path, record.to_string()).unwrap();
        probe.answers(&args, &mock, &printed(std::slice::from_ref(&expected)));
    }
    fs::write(
        &path,
        r#"{"kind":"interactive","status":"waiting","waitingFor":{}}"#,
    )
    .unwrap();
    fs::copy(&path, sessions.join(format!("0{pid}.json"))).unwrap();
    let mut waiting = expected;
    waiting["status"] = "waiting".into();
    probe.answers(&args, &mock, &printed(&[waiting]));
}

/// AC7 at AS4 against stop-and-kill.json `expected.stop.service`, on a monotonic clock. A
/// Session waits at a Bash permission prompt and is stopped there: its Action never runs and no
/// further request is sent. The service exits at least five seconds after the stop although
/// listings run one after another until it is gone, so they do not keep it; it removed its lock,
/// status and pid files and logged the recorded lines; the job is kept. The next launch starts a
/// new service, which exits the same way after its stop.
#[test]
fn the_service_exits_after_the_last_session_settles_and_a_launch_starts_it_again() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let script = probe.dirs.harness().join("bash-marker.sse");
    let input = r#"{"command":"mkdir marker","description":"Create a marker folder"}"#;
    fs::write(
        &script,
        common::mock::tool_use_script("msg_marker", "toolu_marker", "Bash", input),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        probe.dirs.harness(),
        &[
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "Probe greeting",
            "--queue-events",
            script.to_str().unwrap(),
        ],
    );
    let launch = probe.bg(&["--bg", "Make a marker folder."], &mock);
    owned.record();
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    wait_for(
        Duration::from_secs(60),
        "the Bash permission prompt",
        || {
            (screen_of(&probe.screen_output(&short), probe.dirs.harness()))
                .contains("Do you want to proceed?")
                .then_some(())
        },
    );
    owned.record();
    let tree = Tree::record(&probe, &short, &mut owned);
    let stopping = Instant::now();
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    tree.gone();
    // Listings run one after another until the service is gone: were they to keep it, it would
    // not exit while they run, and the bound below would be reached.
    let mut listings = 0;
    while processes::running(service.0, service.1) {
        assert!(
            stopping.elapsed() < Duration::from_secs(30),
            "the service did not exit while {listings} listings ran"
        );
        probe.answers(&["agents", "--json"], &mock, "[]\n");
        listings += 1;
    }
    let gone = service_gone(&probe, service);
    assert!(listings > 0, "no listing ran while the service ran");
    assert!(
        gone.duration_since(stopping) >= Duration::from_secs(5),
        "the service exited {:?} after the stop",
        gone.duration_since(stopping)
    );
    for file in ["daemon.lock", "daemon.status.json"] {
        assert!(!probe.exists(file), "{file} is left");
    }
    assert!(!probe.exists(&format!("daemon/pty-pids/{short}.pid")));
    assert_eq!(probe.job(&short)["state"], "stopped");
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    let at = |line: &str| {
        log.find(line)
            .unwrap_or_else(|| panic!("{line:?} in {log}"))
    };
    let settled = at(&format!("bg settled {short} (killed)"));
    let idle = at("idle 5s with no clients — exiting");
    let shutdown = at("shutting down (cause=idle_exit, ");
    assert!(settled < idle && idle < shutdown, "{log}");
    assert!(
        !probe.workspace.join("marker").exists(),
        "the Bash call ran"
    );
    assert_eq!(main_requests(&mock).len(), 1, "a request followed the stop");

    let cold = probe.bg(&["--bg"], &mock);
    owned.record();
    assert_eq!(cold.stderr, STARTING);
    assert_eq!(cold.status.code(), Some(0));
    let next = service_of(&probe);
    assert_ne!(next, service);
    let other = short_of(&cold.stdout);
    registered(&probe, &other);
    owned.record();
    probe.answers(&["stop", &other], &mock, &format!("stopped {other}\n"));
    service_gone(&probe, next);
    assert!(!probe.exists("daemon.lock"));
    owned.end();
}

// A Session's inbox for local peers (ticket f12-background-and-delegated-work/71).

/// `count` random bytes as lowercase hexadecimal digits.
fn random_hex(count: usize) -> String {
    use ring::rand::SecureRandom;
    let mut bytes = vec![0; count];
    ring::rand::SystemRandom::new().fill(&mut bytes).unwrap();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The machine's process domain as a registration names it: `win32:` and the DNS host name
/// (bg-launch-piped.json `expected.profile.session`).
fn pid_domain() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetComputerNameExW(format: i32, buffer: *mut u16, size: *mut u32) -> i32;
    }
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: the buffer and its size in characters are valid for the call.
    let ok = unsafe { GetComputerNameExW(1, buffer.as_mut_ptr(), &mut size) };
    assert_ne!(ok, 0, "GetComputerNameExW");
    format!(
        "win32:{}",
        String::from_utf16_lossy(&buffer[..size as usize])
    )
}

/// The key file a process `pid` publishes for its inbox at the pipe `path`: its id and the
/// SHA-256 of the pipe's one spelling, `\\.\pipe\` and the name in lowercase ASCII
/// (chunk-48dbct1s.js `GPi`, `qk` and `ej`).
fn key_name(pid: u32, path: &str) -> String {
    let name = path.strip_prefix(r"\\.\pipe\").expect("a pipe");
    let canonical = format!(r"\\.\pipe\{}", name.to_ascii_lowercase());
    let digest = ring::digest::digest(&ring::digest::SHA256, canonical.as_bytes());
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    format!("{pid}.{hex}.key")
}

/// Whether `path` is a default inbox's pipe: `\\.\pipe\LOCAL\ryuzi-msg-` and 32 lowercase
/// hexadecimal digits (chunk-nve6b5rm.js `ghc`, with Ryuzi's name).
fn is_default_inbox(path: &str) -> bool {
    path.strip_prefix(r"\\.\pipe\LOCAL\ryuzi-msg-")
        .is_some_and(|hex| {
            hex.len() == 32 && hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
        })
}

/// A pipe server of this test: every connection's lines, read to its end, as one batch each.
mod served {
    use super::*;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            instances: u32,
            out_size: u32,
            in_size: u32,
            timeout: u32,
            attributes: *const c_void,
        ) -> *mut c_void;
        fn ConnectNamedPipe(pipe: *mut c_void, overlapped: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    fn instance(name: &[u16], first: bool) -> fs::File {
        // PIPE_ACCESS_DUPLEX, FILE_FLAG_FIRST_PIPE_INSTANCE and PIPE_REJECT_REMOTE_CLIENTS.
        let flags = 3 | if first { 0x0008_0000 } else { 0 };
        // SAFETY: the name ends with NUL; default security is the caller's.
        let handle = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                flags,
                8,
                255,
                65536,
                65536,
                0,
                std::ptr::null(),
            )
        };
        assert_ne!(handle as isize, -1, "the test's pipe");
        // SAFETY: this new server handle belongs to the file alone.
        unsafe { fs::File::from_raw_handle(handle) }
    }

    /// An empty connection from the guard ends the server.
    pub fn serve(path: &str, batches: mpsc::Sender<Vec<Value>>) -> thread::JoinHandle<()> {
        let name: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let mut waiting = instance(&name, true);
        thread::spawn(move || loop {
            // SAFETY: the instance is open; without an OVERLAPPED the call waits for a client,
            // and the last error is this thread's.
            let connected = unsafe {
                ConnectNamedPipe(waiting.as_raw_handle(), std::ptr::null_mut()) != 0
                    // ERROR_PIPE_CONNECTED, or ERROR_NO_DATA when the writer already closed.
                    || matches!(GetLastError(), 535 | 232)
            };
            let next = instance(&name, false);
            let mut file = std::mem::replace(&mut waiting, next);
            if !connected {
                continue;
            }
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            if text.is_empty() {
                return;
            }
            let batch = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            if batches.send(batch).is_err() {
                return;
            }
        })
    }
}

/// A controlled local peer: an inbox pipe of the default form that this test serves, with its
/// key published under a process in the profile `profile`, and every connection that reaches
/// it.
struct Peer {
    path: String,
    token: String,
    key: PathBuf,
    batches: mpsc::Receiver<Vec<Value>>,
    server: Option<thread::JoinHandle<()>>,
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            while !server.is_finished() {
                match fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&self.path)
                {
                    Err(error) if error.raw_os_error() == Some(231) => thread::yield_now(),
                    _ => break,
                }
            }
            let _ = server.join();
        }
        let _ = fs::remove_file(&self.key);
    }
}

impl Peer {
    fn new(profile: &Path) -> Peer {
        Peer::keyed(profile, std::process::id(), None)
    }

    /// A peer whose key names the process `pid`, started at `started` or at this test's start.
    fn keyed(profile: &Path, pid: u32, started: Option<String>) -> Peer {
        let path = format!(r"\\.\pipe\LOCAL\ryuzi-msg-{}", random_hex(16));
        let token = random_hex(16);
        let sessions = profile.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        let key = sessions.join(key_name(pid, &path));
        let started =
            started.unwrap_or_else(|| processes::started(std::process::id()).unwrap().to_string());
        let record = json!({"peerToken": token, "procStart": started, "pidDomain": pid_domain()});
        fs::write(&key, record.to_string()).unwrap();
        let (send, batches) = mpsc::channel();
        let server = served::serve(&path, send);
        Peer {
            path,
            token,
            key,
            batches,
            server: Some(server),
        }
    }

    /// The address a Session replies to this peer at (chunk-sgwgm3b0.js `Gve`).
    fn address(&self) -> String {
        format!("uds:{}", self.path)
    }

    /// The next connection that reaches this peer within `limit`, as its lines.
    fn next(&self, limit: Duration) -> Option<Vec<Value>> {
        self.batches.recv_timeout(limit).ok()
    }

    /// Every earlier connection is read before this marker, even under load.
    fn assert_empty(&self, what: &str) {
        let marker = [json!("end of batch")];
        post(&self.path, &marker);
        let batch = self
            .next(Duration::from_secs(10))
            .expect("the peer's marker");
        assert!(batch == marker, "{what}");
    }

    /// Checks that `batch` is one idle notice to this peer from the inbox at `from` for the
    /// request `msg_id`, in the state `state`, and returns the notice.
    fn notice<'a>(&self, batch: &'a [Value], from: &str, msg_id: &str, state: &str) -> &'a Value {
        assert_eq!(batch.len(), 2);
        assert!(batch[0] == json!({"type": "auth", "token": self.token}));
        let notice = &batch[1];
        assert_eq!(notice["type"], "control", "{notice}");
        assert_eq!(notice["action"], "peer_idle_notice", "{notice}");
        assert_eq!(notice["orig_msg_id"], msg_id, "{notice}");
        assert_eq!(notice["state"], state, "{notice}");
        assert_eq!(notice["from"], format!("uds:{from}"), "{notice}");
        assert_eq!(notice["msgV"], 1, "{notice}");
        assert!(is_uuid(notice["msg_id"].as_str().unwrap()), "{notice}");
        notice
    }
}

/// The authentication line of `token` (chunk-48dbct1s.js `Dol`).
fn auth(token: &str) -> Value {
    json!({"type": "auth", "token": token})
}

#[test]
fn a_controlled_peer_releases_its_pipe_on_scope_exit() {
    let probe = Probe::seeded();
    let path = {
        let peer = Peer::new(&probe.profile);
        peer.path.clone()
    };
    let opened = fs::OpenOptions::new().read(true).write(true).open(path);
    assert_eq!(opened.unwrap_err().kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_controlled_peer_reads_every_notice_even_when_the_sender_closes_first() {
    let probe = Probe::seeded();
    let peer = Peer::new(&probe.profile);
    for i in 0..48 {
        post(&peer.path, &[json!(i)]);
    }
    for i in 0..48 {
        assert_eq!(peer.next(Duration::from_secs(5)), Some(vec![json!(i)]));
    }
}

/// A request to be told at `reply` when the Session is next idle (chunk-nkgzbsyw.js
/// `notify_when_idle`, chunk-ee1znnv6.js `CQi`).
fn notify(reply: &str, msg_id: &str) -> Value {
    json!({"type": "control", "action": "notify_when_idle", "from": reply, "msg_id": msg_id})
}

/// Writes a batch. Dropping the returned file closes the sending end.
fn post_text(path: &str, text: &str) -> fs::File {
    let mut pipe = wait_for(Duration::from_secs(10), "the inbox", || {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .ok()
    });
    pipe.write_all(text.as_bytes()).unwrap();
    pipe
}

/// Writes `lines` as JSON lines on a connection to the inbox at `path`, then closes it.
fn post(path: &str, lines: &[Value]) -> fs::File {
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    post_text(path, &text)
}

/// A new message id: a UUID (chunk-8kpxvynn.js `mBn`).
fn message_id() -> String {
    let hex = random_hex(16);
    format!(
        "{}-{}-4{}-8{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

/// Milliseconds since the epoch.
fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// A shell this test hosts in a pseudo-console of its own, as a background Session's worker
/// does, without a service: the worker, its console and the shell, the shell held open for its
/// exit code, keys typed into the console, and what the console shows.
struct Console {
    tree: Tree,
    shell: processes::Held,
    // The worker ends its tree when this closes.
    _control: std::process::ChildStdin,
    worker: std::process::Child,
    input: fs::File,
    output: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}

impl Console {
    /// Hosts `ryuzi` with `args`, with the profile's environment and the variables `env`.
    fn host(
        probe: &Probe,
        mock: &MockProvider,
        owned: &mut Owned,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Console {
        Console::host_in(probe, &probe.workspace, mock, owned, args, env)
    }

    /// [`Console::host`] in the Workspace `cwd`.
    fn host_in(
        probe: &Probe,
        cwd: &Path,
        mock: &MockProvider,
        owned: &mut Owned,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Console {
        use std::os::windows::process::CommandExt;
        let pipe = format!(
            r"\\.\pipe\ryuzi-test-{}-{}",
            std::process::id(),
            random_hex(4)
        );
        let program = env!("CARGO_BIN_EXE_ryuzi");
        let mut words = vec!["--bg-pty-host", pipe.as_str(), "200", "50", "--", program];
        words.extend(args);
        let mut command = probe.command(cwd, &words, mock);
        command.env_remove("RYUZI_BACKGROUND_JOB");
        for (name, value) in env {
            command.env(name, value);
        }
        let mut worker = command
            .creation_flags(8) // DETACHED_PROCESS
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let worker_process = (worker.id(), processes::started(worker.id()).unwrap());
        owned.recorded.push(worker_process);
        let mut line = String::new();
        BufReader::new(worker.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ready"], true);
        let tree = Tree::beneath(worker_process, pipe.clone(), owned);
        let shell = processes::hold(tree.shell.0, tree.shell.1);
        let mut control = worker.stdin.take().unwrap();
        control.write_all(b"start\n").unwrap();
        let key = fs::read_to_string(probe.profile.join("daemon/control.key")).unwrap();
        let connect = |role: u8| {
            let mut file = wait_for(Duration::from_secs(10), "the terminal pipe", || {
                fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&pipe)
                    .ok()
            });
            let mut hello = vec![b'h', 33, 0, 0, 0, role];
            hello.extend(key.as_bytes());
            file.write_all(&hello).unwrap();
            let mut reply = [0; 6];
            file.read_exact(&mut reply).unwrap();
            assert_eq!(reply, [b'h', 1, 0, 0, 0, role]);
            file
        };
        let mut reading = connect(b'o');
        let input = connect(b'i');
        let output = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let shown = std::sync::Arc::clone(&output);
        owned.readers.push(thread::spawn(move || loop {
            let mut head = [0; 5];
            if reading.read_exact(&mut head).is_err() {
                return;
            }
            let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
            let mut payload = vec![0; length];
            if reading.read_exact(&mut payload).is_err() {
                return;
            }
            if head[0] == b'o' {
                shown.lock().unwrap().extend(payload);
            }
        }));
        Console {
            tree,
            shell,
            _control: control,
            worker,
            input,
            output,
        }
    }

    /// The text the console shows so far.
    fn text(&self) -> String {
        text_of(&String::from_utf8_lossy(&self.output.lock().unwrap()))
    }

    /// Types `bytes` into the console.
    fn type_keys(&mut self, bytes: &str) {
        let mut frame = vec![b'i'];
        frame.extend((bytes.len() as u32).to_le_bytes());
        frame.extend(bytes.as_bytes());
        self.input.write_all(&frame).unwrap();
    }

    /// Waits until the console shows `text`.
    fn wait_text(&self, text: &str) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !self.text().contains(text) {
            assert!(
                Instant::now() < deadline,
                "no {text:?} in {:?}",
                self.text()
            );
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits for the composer, drawn across the console's width.
    fn composer(&self) {
        wait_for(Duration::from_secs(60), "the composer", || {
            (longest_rule(&self.text()) == 200).then_some(())
        });
    }

    /// The shell's registration in the profile, once written.
    fn registration(&self, probe: &Probe) -> Value {
        let path = (probe.profile).join(format!("sessions/{}.json", self.tree.shell.0));
        wait_for(Duration::from_secs(60), "the shell's registration", || {
            serde_json::from_str::<Value>(&fs::read_to_string(&path).ok()?).ok()
        })
    }

    /// Types `/exit` and Enter, and waits until the shell, its console and its worker end.
    fn exit(mut self) -> u32 {
        self.type_keys("/exit");
        self.wait_text("/exit");
        self.type_keys("\r");
        self.ended()
    }

    /// Waits until the shell, its console and its worker end, and gives the shell's exit code.
    fn ended(mut self) -> u32 {
        let code = (self.shell.code(Duration::from_secs(30))).expect("the shell to end");
        self.tree.gone();
        self.worker.wait().unwrap();
        code
    }
}

/// The text of every file below `folder`, with its path.
fn texts_below(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if let Ok(bytes) = fs::read(&path) {
                found.push((path, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    found
}

/// The peer token of the key the shell `shell` published for its inbox at `path`.
fn token_of(probe: &Probe, shell: u32, path: &str) -> (PathBuf, String) {
    let key_path = (probe.profile.join("sessions")).join(key_name(shell, path));
    let key: Value = serde_json::from_str(&fs::read_to_string(&key_path).unwrap()).unwrap();
    let token = key["peerToken"].as_str().unwrap().to_owned();
    (key_path, token)
}

/// AC1 at AS5 against chunk-48dbct1s.js `OPe`, `Rd` and `peerProtocol`, and bg-launch-piped.json
/// `expected.profile.session` and `afterWorkerStarts`: an ordinary interactive Session, with no
/// background service, registers its inbox in `sessions/<pid>.json` of the profile with its
/// process domain, peer support and messaging pipe, a fresh default pipe it serves, and publishes
/// its key as `sessions/<pid>.<hash>.key`. At exit it retires its registration, its key and its
/// pipe, and another Session's files stay.
#[test]
fn a_session_registers_its_inbox_and_retires_it_at_exit() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    // Another Session of the profile, this test's process: its registration and its key.
    let peer = Peer::new(&probe.profile);
    let other = (probe.profile).join(format!("sessions/{}.json", std::process::id()));
    let ws = probe.workspace.to_string_lossy().into_owned();
    let record = json!({"pid": std::process::id(), "cwd": ws, "startedAt": 1,
        "sessionId": "0c12c12c-1111-4222-8333-c12c12c00002", "kind": "interactive",
        "messagingSocketPath": peer.path});
    fs::write(&other, record.to_string()).unwrap();
    let console = Console::host(&probe, &mock, &mut owned, &[], &[]);
    let record = console.registration(&probe);
    let shell = console.tree.shell.0;
    assert_eq!(record["pid"], shell);
    assert_eq!(record["kind"], "interactive");
    assert_eq!(record["entrypoint"], "cli");
    assert_eq!(record["pidDomain"], pid_domain().as_str());
    assert_eq!(record["peerProtocol"], 1);
    // The reference's `artifact_yield` names the replies of its hosted artifacts.
    assert_eq!(record["peerFeatures"], json!(["notify_idle"]));
    assert_eq!(record["status"], "idle");
    let path = record["messagingSocketPath"].as_str().unwrap().to_owned();
    assert!(is_default_inbox(&path), "{path}");
    let (key_path, token) = token_of(&probe, shell, &path);
    let key: Value = serde_json::from_str(&fs::read_to_string(&key_path).unwrap()).unwrap();
    let mut members: Vec<&String> = key.as_object().unwrap().keys().collect();
    members.sort();
    assert_eq!(members, ["peerToken", "pidDomain", "procStart"]);
    assert!(token.len() == 32 && token.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    assert_eq!(key["pidDomain"], pid_domain().as_str());
    assert_eq!(key["procStart"], console.tree.shell.1.to_string().as_str());
    // The pipe is served, and only this Session's key names it.
    post(&path, &[auth(&token)]);
    let keys: Vec<String> = fs::read_dir(probe.profile.join("sessions"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".key"))
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    console.composer();
    assert_eq!(console.exit(), 0);
    let registration = probe.profile.join(format!("sessions/{shell}.json"));
    assert!(!registration.exists(), "the registration is left");
    assert!(!key_path.exists(), "the key is left");
    let opened = fs::OpenOptions::new().read(true).write(true).open(&path);
    assert_eq!(opened.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    assert!(
        other.exists() && peer.key.exists(),
        "another Session's files went"
    );
    owned.end();
}

/// AC2 at AS5 against chunk-ht86dyvc.js `--messaging-socket-path` and chunk-nve6b5rm.js `ghc`,
/// `Shc`, `Ie` and `_hc`, in an isolated profile: a valid explicit pipe is bound, registered
/// and keyed under its own spelling. A second Session asking for the same live pipe is refused
/// in the reference's words, exit 1, and the first keeps the pipe and answers on it. A path of
/// another machine, one with extra segments, an empty or relative path and a file path are
/// refused the same way, before anything is written to the profile.
#[test]
fn an_explicit_inbox_path_is_bound_and_a_busy_or_invalid_one_refused() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let peer = Peer::new(&probe.profile);
    let path = format!(
        r"\\.\pipe\Ryuzi-Test-{}-{}",
        std::process::id(),
        random_hex(4)
    );
    let explicit = ["--messaging-socket-path", path.as_str()];
    let first = Console::host(&probe, &mock, &mut owned, &explicit, &[]);
    let record = first.registration(&probe);
    assert_eq!(record["messagingSocketPath"], path.as_str());
    let (key_path, token) = token_of(&probe, first.tree.shell.0, &path);
    // Registration precedes the fullscreen boot record. Wait for the first shell to
    // draw and retire that record before comparing every entry around each refusal.
    first.composer();
    let pid = first.tree.shell.0.to_string();
    wait_for(
        Duration::from_secs(60),
        "the first shell's boot write to finish",
        || {
            let state = probe.read(".ryuzi.json");
            (state["fullscreenBootPending"].get(&pid).is_none()
                && !probe.exists(".ryuzi.json.lock"))
            .then_some(())
        },
    );
    let before = probe.entries();
    let not_local = |value: &str| {
        format!(
            "--messaging-socket-path {value} is not a usable local socket address (a remote/UNC path, or a pipe name with extra segments or a trailing dot/space)."
        )
    };
    let refusals = [
        (
            path.clone(),
            format!(
                "--messaging-socket-path points to a live socket: {path}. Another process is listening there. Remove it or choose a different path."
            ),
        ),
        (r"\\server\pipe\inbox".into(), not_local(r"\\server\pipe\inbox")),
        (r"\\.\pipe\a\b".into(), not_local(r"\\.\pipe\a\b")),
        (
            String::new(),
            "--messaging-socket-path was given an empty value (an unset shell variable?). Pass an absolute socket path.".into(),
        ),
        (
            "inbox".into(),
            "--messaging-socket-path must be an absolute path, got: inbox".into(),
        ),
        (
            r"C:\inbox.sock".into(),
            r"--messaging-socket-path on Windows must be a named-pipe path like \\.\pipe\<name>, got: C:\inbox.sock".into(),
        ),
    ];
    for (value, message) in refusals {
        let args = ["--messaging-socket-path", value.as_str()];
        let refused = Console::host(&probe, &mock, &mut owned, &args, &[]);
        let pid = refused.tree.shell.0;
        refused.wait_text(&message);
        let text = refused.text();
        assert_eq!(refused.ended(), 1, "{value:?}: {text}");
        let registration = format!("sessions/{pid}.json");
        assert!(!probe.exists(&registration), "{value:?} registered");
        assert_eq!(probe.entries(), before, "{value:?} left an effect");
    }
    // The first Session keeps its pipe and its key, and answers on it.
    assert!(key_path.exists());
    let id = message_id();
    post(&path, &[auth(&token), notify(&peer.address(), &id)]);
    let batch = peer.next(Duration::from_secs(20)).expect("an idle notice");
    peer.notice(&batch, &path, &id, "idle");
    assert_eq!(first.exit(), 0);
    assert!(!key_path.exists());
    owned.end();
}

/// AC3 at AS5 against chunk-48dbct1s.js `jbs`, `LJd` and `$Jd`, and chunk-nve6b5rm.js `Pe`: on
/// Windows only a connection whose first line authenticates with the key the Session published
/// in its profile is heard. A connection without that line, with another profile's token, with
/// another first line, a blank one or one that is no JSON ends unheard. The Session replies
/// only to a requester whose key names its live process: never to a pipe whose key names an
/// ended process or the same id started at another time. No token reaches the journal, the
/// profile's other files or the screen.
#[test]
fn only_a_connection_that_authenticates_first_is_heard() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let peer = Peer::new(&probe.profile);
    let elsewhere = probe.dirs.harness().join("elsewhere");
    let stranger = Peer::new(&elsewhere);
    let mut ended = Command::new(r"C:\Windows\System32\cmd.exe")
        .args(["/d", "/c", "exit"])
        .spawn()
        .unwrap();
    let gone = ended.id();
    ended.wait().unwrap();
    let orphan = Peer::keyed(&probe.profile, gone, None);
    let recycled = Peer::keyed(&probe.profile, std::process::id(), Some("1".into()));
    let console = Console::host(&probe, &mock, &mut owned, &[], &[]);
    let record = console.registration(&probe);
    let path = record["messagingSocketPath"].as_str().unwrap().to_owned();
    let (_, token) = token_of(&probe, console.tree.shell.0, &path);
    let request = |peer: &Peer| notify(&peer.address(), &message_id()).to_string();
    let unheard = [
        format!("{}\n", request(&peer)),
        format!("{}\n{}\n", auth(&stranger.token), request(&peer)),
        format!("{}\n{}\n{}\n", request(&peer), auth(&token), request(&peer)),
        format!("hello\n{}\n{}\n", auth(&token), request(&peer)),
        format!("\n{}\n{}\n", auth(&token), request(&peer)),
        format!("{}\n{}\n", auth(&token), request(&orphan)),
        format!("{}\n{}\n", auth(&token), request(&recycled)),
    ];
    for text in &unheard {
        post_text(&path, text);
    }
    let id = message_id();
    post(&path, &[auth(&token), notify(&peer.address(), &id)]);
    let batch = (peer.next(Duration::from_secs(20))).expect("the heard request's notice");
    peer.notice(&batch, &path, &id, "idle");
    console.composer();
    let screen = console.text();
    assert_eq!(console.exit(), 0);
    for (name, unanswered) in [
        ("peer", &peer),
        ("stranger", &stranger),
        ("orphan", &orphan),
        ("recycled", &recycled),
    ] {
        unanswered.assert_empty(name);
    }
    assert!(!screen.contains(&token), "the token reached the screen");
    for (file, text) in texts_below(&probe.profile) {
        assert!(!text.contains(&token), "the token reached {file:?}");
    }
    owned.end();
}

/// AC3 at AS5: an inbox whose key cannot be published is not advertised. The registration
/// names no pipe and no key is left; with an explicit path the launch is refused in the
/// reference's words and the pipe is closed (chunk-nve6b5rm.js `Ie`, `unadvertised`).
#[test]
fn an_inbox_whose_key_cannot_be_published_is_not_advertised() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let fault = [("RYUZI_TEST_DAEMON_FAULT", "inbox-key")];
    let console = Console::host(&probe, &mock, &mut owned, &[], &fault);
    let record = console.registration(&probe);
    assert!(record.get("messagingSocketPath").is_none(), "{record}");
    assert_eq!(record["peerProtocol"], 1);
    let keys = (fs::read_dir(probe.profile.join("sessions"))
        .unwrap()
        .flatten())
    .filter(|entry| entry.file_name().to_string_lossy().ends_with(".key"))
    .count();
    assert_eq!(keys, 0);
    console.composer();
    assert_eq!(console.exit(), 0);
    let path = format!(
        r"\\.\pipe\ryuzi-test-{}-{}",
        std::process::id(),
        random_hex(4)
    );
    let args = ["--messaging-socket-path", path.as_str()];
    let refused = Console::host(&probe, &mock, &mut owned, &args, &fault);
    let message = format!(
        "--messaging-socket-path: bound {path} but could not publish its auth key (EACCES); peers could not authenticate, so the inbox was closed. Check that the session registry directory is writable by you."
    );
    refused.wait_text(&message);
    assert_eq!(refused.ended(), 1);
    let opened = fs::OpenOptions::new().read(true).write(true).open(&path);
    assert_eq!(opened.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    owned.end();
}

/// AC4 at AS5 against chunk-nve6b5rm.js `notify_when_idle` and `peer_idle_notice`, and
/// chunk-ee1znnv6.js `AQi`, `czs` and `uzs`: a peer that asks an idle Session is told once it
/// settles; one that asks during a Turn is told once when the Turn ends, with the Turn's end; a
/// second idle transition tells nobody again; and a request still pending when the Session exits
/// is answered before its inbox, key and registration are gone. Each notice comes on a
/// connection authenticated with the requester's own key.
#[test]
fn a_peer_is_told_once_when_the_session_is_next_idle_and_at_exit() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();
    let peer = Peer::new(&probe.profile);
    let mut console = Console::host(&probe, &mock, &mut owned, &[], &[]);
    let record = console.registration(&probe);
    let shell = console.tree.shell.0;
    let path = record["messagingSocketPath"].as_str().unwrap().to_owned();
    let (key_path, token) = token_of(&probe, shell, &path);
    let registration = probe.profile.join(format!("sessions/{shell}.json"));
    let status = || {
        serde_json::from_str::<Value>(&fs::read_to_string(&registration).ok()?)
            .ok()
            .map(|record| record["status"].clone())
    };
    let turn = |console: &mut Console, prompt: &str| {
        console.type_keys(prompt);
        console.wait_text(prompt);
        console.type_keys("\r");
        wait_for(Duration::from_secs(60), "a busy Session", || {
            (status()? == "busy").then_some(())
        });
    };
    // Releases the held reply one event at a time until the Session is idle, so that no
    // release is left over for the next Turn.
    let release = || {
        let deadline = Instant::now() + Duration::from_secs(60);
        while status() != Some(json!("idle")) {
            assert!(Instant::now() < deadline, "the Turn did not end");
            mock.tick(1);
            thread::sleep(Duration::from_millis(100));
        }
    };
    console.composer();

    // Idle already: told once it settles, with no Turn's end to report.
    let idle = message_id();
    post(&path, &[auth(&token), notify(&peer.address(), &idle)]);
    let batch = peer.next(Duration::from_secs(20)).expect("the idle notice");
    let notice = peer.notice(&batch, &path, &idle, "idle");
    assert!(notice.get("finished_at").is_none(), "{notice}");

    // A message the Session takes starts a Turn, so a request beside it waits for that
    // Turn's end.
    let beside = message_id();
    let message = json!({"type": "user", "message": {"role": "user", "content": "hello"},
        "from": peer.address(), "msg_id": message_id()});
    post(
        &path,
        &[auth(&token), message, notify(&peer.address(), &beside)],
    );
    wait_for(Duration::from_secs(60), "the message's Turn", || {
        (status()? == "busy").then_some(())
    });
    peer.assert_empty("told before the message's Turn ended");
    release();
    let batch = peer
        .next(Duration::from_secs(60))
        .expect("the notice after the message's Turn");
    let notice = peer.notice(&batch, &path, &beside, "idle");
    assert!(notice["finished_at"].is_u64(), "{notice}");

    // Busy: told when the Turn ends.
    turn(&mut console, "Say hello.");
    let busy = message_id();
    // FlushFileBuffers on a pipe waits for the other end to read this request.
    post(&path, &[auth(&token), notify(&peer.address(), &busy)])
        .sync_all()
        .unwrap();
    peer.assert_empty("told while busy");
    let released = epoch_ms();
    release();
    let batch = peer
        .next(Duration::from_secs(60))
        .expect("the Turn's notice");
    let notice = peer.notice(&batch, &path, &busy, "idle");
    let finished = notice["finished_at"].as_u64().expect("the Turn's end");
    assert!(finished >= released && finished <= epoch_ms(), "{notice}");

    // A second Turn tells nobody again.
    turn(&mut console, "Again.");
    release();
    wait_for(Duration::from_secs(60), "an idle Session", || {
        (status()? == "idle").then_some(())
    });
    // An independent request made after this transition must be the very next answer.
    let next = message_id();
    post(&path, &[auth(&token), notify(&peer.address(), &next)]);
    let batch = peer
        .next(Duration::from_secs(20))
        .expect("a fresh idle notice");
    peer.notice(&batch, &path, &next, "idle");
    peer.assert_empty("told twice");

    // Pending at exit: asked during a Turn that the exit ends.
    turn(&mut console, "Third.");
    let pending = message_id();
    post(&path, &[auth(&token), notify(&peer.address(), &pending)])
        .sync_all()
        .unwrap();
    peer.assert_empty("told while busy");
    console.type_keys("/exit");
    console.wait_text("/exit");
    console.type_keys("\r");
    let batch = peer
        .next(Duration::from_secs(30))
        .expect("the notice at exit");
    let state = batch[1]["state"].as_str().unwrap_or_default().to_owned();
    // Exited while busy (chunk-ee1znnv6.js `uzs`), or idle when the exit ended the Turn first.
    assert!(matches!(state.as_str(), "exited" | "idle"));
    peer.notice(&batch, &path, &pending, &state);
    assert_eq!(console.ended(), 0);
    assert!(!registration.exists() && !key_path.exists());
    let opened = fs::OpenOptions::new().read(true).write(true).open(&path);
    assert_eq!(opened.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    peer.assert_empty("extra notice at exit");
    owned.end();
}
