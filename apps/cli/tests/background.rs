//! Background Sessions at seam AS4: a piped `--bg` launch in a temporary profile and Workspace,
//! the background service it starts or reuses, and the files and processes it leaves, against
//! tests/fixtures/background/bg-launch-piped.json and ADR 0089.
//!
//! Each test has its own profile, so its own service, and reaches no other. It ends the service
//! and the workers its profile records (daemon.lock and the roster, each process by its id and
//! start time), with the pseudo-console and the Session's process beneath each worker, and checks
//! that none of them is left; a guard does the same when a test fails.
#![cfg(windows)]

mod common;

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
        let mut command = self.dirs.command(args);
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
        &[
            "--session-id",
            "0c12c12c-1111-4222-8333-c12c12c00001",
            "Say hello.",
        ],
    ] {
        let mut command = probe.dirs.command_of(&binary, args);
        command
            .env("RYUZI_CONFIG_DIR", &probe.profile)
            .env("RYUZI_BACKGROUND_JOB", "0c12c12c");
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
    assert!(probe.read("daemon.status.json")["workers"][&short].is_null());
    assert!(probe.session(&short).is_none());
    assert_eq!(
        probe.control(json!({"op":"terminal","short":short}))["code"],
        "ENOJOB"
    );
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
            text_of(&probe.screen_output(&short))
                .contains("Do you want to proceed?")
                .then_some(())
        },
    );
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
    assert_eq!(
        probe.screen_output(&shorts[1]),
        second,
        "the other Session changed"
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
    // The label request that renames the Session after its Turn is ticket 21's.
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
        if text_of(&output).contains("Do you want to proceed?") {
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
