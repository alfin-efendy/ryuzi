//! Print mode's console interrupts (ADR 0040): Ctrl+C before the reply's first event, during a
//! wait before a retry and during a tool server's call, and Ctrl+Break, raised as console control
//! events on the packaged binary's own hidden console while the loopback mock holds the stream or
//! the server its answer (seams S1 and S3).
#![cfg(windows)]

mod common;
#[path = "common/mcp_peer.rs"]
mod mcp_peer;

use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use common::json::Json;
use common::mock::MockProvider;
use common::FreshDirs;
use serde_json::json;

const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
const MODEL: &str = "claude-opus-5-5";
/// A console application started with this flag gets a console of its own, without a window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The variables that make `console_event_helper` raise an event: the process whose console it
/// raises it on, and the event's number.
const TARGET: &str = "RYUZI_TEST_CONSOLE_EVENT_PID";
const EVENT: &str = "RYUZI_TEST_CONSOLE_EVENT";
/// The variable that makes `console_event_helper` act as the Ctrl+C delivery probe: the file it
/// creates when its handler receives the event.
const PROBE: &str = "RYUZI_TEST_CTRL_C_PROBE_FILE";
const CTRL_C_EVENT: u32 = 0;
const CTRL_BREAK_EVENT: u32 = 1;

#[link(name = "kernel32")]
extern "system" {
    fn FreeConsole() -> i32;
    fn AttachConsole(pid: u32) -> i32;
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
    fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
}

static PROBE_HIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Marks the probe child's handler as called. Plain store, safe in a handler.
unsafe extern "system" fn probe_on_event(_event: u32) -> i32 {
    PROBE_HIT.store(true, std::sync::atomic::Ordering::SeqCst);
    1
}

/// Not a test of its own: run by `raise` in a process of its own, it attaches to the console of
/// the process `TARGET` names and raises the event `EVENT` names for every process attached to
/// it, as a shell's Ctrl+C or Ctrl+Break does; without them it does nothing.
#[test]
fn console_event_helper() {
    if let Ok(file) = env::var(PROBE) {
        // The delivery probe: install a handler, wait for the event, record it in `file`.
        unsafe {
            SetConsoleCtrlHandler(Some(probe_on_event), 1);
        }
        for _ in 0..100 {
            if PROBE_HIT.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = std::fs::write(&file, "hit");
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        return;
    }
    let (Ok(pid), Ok(event)) = (env::var(TARGET), env::var(EVENT)) else {
        return;
    };
    let (pid, event): (u32, u32) = (pid.parse().unwrap(), event.parse().unwrap());
    // SAFETY: plain calls on this process's console state; the handler, a plain function, makes
    // this process ignore the event it raises.
    unsafe {
        FreeConsole();
        assert_ne!(AttachConsole(pid), 0, "attach to {pid}'s console");
        SetConsoleCtrlHandler(Some(ignore), 1);
        assert_ne!(GenerateConsoleCtrlEvent(event, 0), 0, "raise {event}");
        // Leave time for the event to reach this process's own handler before it detaches.
        std::thread::sleep(Duration::from_millis(100));
        FreeConsole();
    }
}

/// Takes every console control event, so that the helper is not ended by the one it raises.
unsafe extern "system" fn ignore(_event: u32) -> i32 {
    1
}

/// Raises console control `event` on the console of `child`, from a helper process.
fn raise(child: &Child, event: u32) {
    let status = Command::new(env::current_exe().unwrap())
        .args(["console_event_helper", "--exact", "--test-threads=1"])
        .env(TARGET, child.id().to_string())
        .env(EVENT, event.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "the helper failed: {status}");
}

/// Whether a synthetic Ctrl+C reaches a spawned child's handler in this session, probed once
/// with a child of this binary on its own hidden console (the same spawn the checks below use).
/// An automation session can start its processes with Ctrl+C ignored, which children inherit
/// (Ctrl+Break still arrives): this process first takes that back for the children it starts.
/// Where the probe is not delivered even so, the Ctrl+C checks cannot run.
fn ctrl_c_delivered() -> bool {
    static DELIVERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DELIVERED.get_or_init(|| {
        // SAFETY: a plain call that restores this process's normal processing of Ctrl+C.
        unsafe {
            SetConsoleCtrlHandler(None, 0);
        }
        let file = env::temp_dir().join(format!("ryuzi-ctrl-c-probe-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut probe = Command::new(env::current_exe().unwrap())
            .args(["console_event_helper", "--exact", "--test-threads=1"])
            .env(PROBE, &file)
            .env_remove(TARGET)
            .env_remove(EVENT)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Let the probe child finish starting, then raise without asserting: a helper
        // that cannot attach or generate here means delivery does not work in this
        // session, which is exactly what the probe measures.
        thread::sleep(Duration::from_millis(500));
        let _ = Command::new(env::current_exe().unwrap())
            .args(["console_event_helper", "--exact", "--test-threads=1"])
            .env(TARGET, probe.id().to_string())
            .env(EVENT, CTRL_C_EVENT.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let until = Instant::now() + Duration::from_secs(3);
        let delivered = loop {
            if file.exists() || Instant::now() >= until {
                break file.exists();
            }
            thread::sleep(Duration::from_millis(25));
        };
        let _ = probe.kill();
        let _ = probe.wait();
        let _ = std::fs::remove_file(&file);
        delivered
    })
}

/// A running packaged binary on a hidden console of its own, its stdout read line by line.
struct Running {
    child: Child,
    lines: Receiver<String>,
    stdout: String,
    mock: MockProvider,
    dirs: FreshDirs,
}

impl Running {
    /// Starts `argv`, with stdin at EOF, against the mock started with `mock`.
    fn start(argv: &[&str], mock: &[&str]) -> Running {
        Self::start_in(FreshDirs::new(), argv, mock, &[])
    }

    /// As [`Running::start`], in `dirs` and with the variables `env` besides.
    fn start_in(
        dirs: FreshDirs,
        argv: &[&str],
        mock: &[&str],
        env: &[(String, String)],
    ) -> Running {
        let mut args = vec!["--target-model", MODEL];
        args.extend(mock);
        let provider = MockProvider::start_with(dirs.harness(), &args);
        let mut child = dirs
            .command(argv)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", provider.base_url())
            .envs(env.iter().cloned())
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdin.take());
        let (send, lines) = mpsc::channel();
        let stdout = child.stdout.take().unwrap();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Running {
            child,
            lines,
            stdout: String::new(),
            mock: provider,
            dirs,
        }
    }

    /// Reads stdout until a line contains `text`.
    fn wait_for_line(&mut self, text: &str) {
        let until = Instant::now() + Duration::from_secs(20);
        while !self.stdout.lines().any(|line| line.contains(text)) {
            let left = until.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no {text:?} on stdout: {:?}", self.stdout));
            self.stdout.push_str(&line);
        }
    }

    /// Waits until the mock has logged `count` requests.
    fn wait_for_requests(&self, count: usize) {
        let until = Instant::now() + Duration::from_secs(20);
        while self.requests() < count {
            assert!(Instant::now() < until, "{count} requests never arrived");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits until the mock has written `count` stream events.
    fn wait_for_events(&self, count: usize) {
        let until = Instant::now() + Duration::from_secs(20);
        while self.logged("event") < count {
            assert!(Instant::now() < until, "{count} events were never written");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn requests(&self) -> usize {
        self.logged("request")
    }

    /// How many records of `kind` the mock has logged.
    fn logged(&self, kind: &str) -> usize {
        self.mock
            .log()
            .iter()
            .filter(|record| record["type"].str() == kind)
            .count()
    }

    fn wait_for_exit(&mut self) -> std::process::ExitStatus {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            if Instant::now() > until {
                let _ = self.child.kill();
                panic!("the process did not exit: {:?}", self.stdout);
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for the process to exit and returns all of stdout, stderr and the exit status.
    fn finish(mut self) -> (String, String, Option<i32>, Vec<Json>) {
        let status = self.wait_for_exit();
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(500)) {
            self.stdout.push_str(&line);
        }
        let mut stderr = String::new();
        let _ = self
            .child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr);
        let log = self.mock.finish_log();
        (self.stdout, stderr, status.code(), log)
    }
}

#[test]
fn agent_interrupted_before_first_child_event() {
    let scripts = FreshDirs::new();
    let queue = scripts.harness().join("agent.sse");
    std::fs::write(
        &queue,
        common::mock::tool_use_script(
            "msg_delegate",
            "delegate",
            "Agent",
            r#"{"description":"Check","prompt":"child only","run_in_background":false}"#,
        ),
    )
    .unwrap();
    let run = Running::start(
        &["-p", "Main", "--output-format", "stream-json", "--verbose"],
        &["--manual-ticks", "--queue-events", queue.to_str().unwrap()],
    );
    run.wait_for_requests(1);
    run.mock.tick(6);
    run.wait_for_requests(2);
    raise(&run.child, CTRL_BREAK_EVENT);
    let (stdout, stderr, code, log) = run.finish();
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
    assert!(!stdout.contains(r#""type":"result""#));
    let requests = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .collect::<Vec<_>>();
    assert_eq!(requests.len(), 2);
    let child = Json::parse(requests[1]["bodyUtf8"].str());
    assert_eq!(
        child["messages"][0]["content"][1]["text"].str(),
        "child only"
    );
}

#[test]
fn transient_long_output_lives_until_exit_or_ctrl_c() {
    let interrupt = ctrl_c_delivered();
    let scripts = FreshDirs::new();
    let file = scripts.harness().join("count.sse");
    std::fs::write(
        &file,
        common::mock::tool_use_script(
            "msg_count",
            "toolu_count",
            "Bash",
            r#"{"command":"seq 1 40000"}"#,
        ),
    )
    .unwrap();
    let argv = [
        "-p",
        "count",
        "--output-format",
        "stream-json",
        "--verbose",
        "--no-session-persistence",
        "--allowedTools",
        "Bash",
    ];
    let mut run = Running::start(
        &argv,
        &["--queue-events", file.to_str().unwrap(), "--manual-ticks"],
    );
    run.mock.tick(6);
    run.wait_for_requests(2);
    run.wait_for_line("<persisted-output>");
    let projects = run.dirs.dir("config").join("projects");
    assert!(projects.is_dir());
    let lines = records(&run.stdout);
    let content = lines.last().unwrap()["message"]["content"][0]["content"].str();
    let path = content
        .lines()
        .nth(1)
        .unwrap()
        .split_once("saved to: ")
        .unwrap()
        .1;
    assert_eq!(std::fs::metadata(path).unwrap().len(), 228894);
    if interrupt {
        raise(&run.child, CTRL_C_EVENT);
    } else {
        eprintln!("synthetic Ctrl+C unavailable, checking ordinary exit after the held request");
        run.mock.tick(10);
    }
    assert!(run.wait_for_exit().success());
    assert!(!projects.exists());
    let (stdout, stderr, _, _) = run.finish();
    assert!(stderr.is_empty());
    assert_eq!(stdout.contains("aborted_streaming"), interrupt);
}

/// The records of stream-json output.
fn records(stdout: &str) -> Vec<Json> {
    stdout.lines().map(Json::parse).collect()
}

/// `type` and `subtype` of each record, joined by `/`.
fn kinds(records: &[Json]) -> Vec<String> {
    records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect()
}

/// The member names of an object, in order.
fn names(object: &Json) -> Vec<&str> {
    match object {
        Json::Object(members) => members.iter().map(|(name, _)| name.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The user record and the error result an interrupt writes, as the fixture gives them: the
/// interruption's text, and the result's keys in order with its values for an interrupt before
/// any reply content (fixtures/print/interrupt-before-first-event.json).
fn assert_interrupted(user: &Json, result: &Json, fixture: &Json) {
    let expected = &fixture["expected"]["records"];
    let user_template = expected
        .array()
        .iter()
        .find(|record| record["record"].str() == "user")
        .unwrap();
    assert_eq!(names(user), user_template["keys"].strings());
    assert_eq!(user["message"], user_template["message"]);
    let result_template = expected
        .array()
        .iter()
        .find(|record| record["record"].str() == "result/error_during_execution")
        .unwrap();
    let order = result_template["note"].str();
    let keys = order
        .split("in order: ")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let keys: Vec<&str> = keys.split(", ").collect();
    assert_eq!(names(result), keys);
    let Json::Object(fields) = &result_template["fields"] else {
        panic!("fields");
    };
    for (name, value) in fields {
        assert_eq!(&result[name.as_str()], value, "{name}");
    }
    for zero in ["input_tokens", "output_tokens"] {
        assert_eq!(result["usage"][zero], Json::Number(0.0));
    }
}

/// `print/interrupt-before-first-event.json` (evidence 5e7877d0-51c4-4d69-8add-48cdcccbb50c):
/// Ctrl+C while the mock holds the stream before its first event closes the held connection and
/// ends the Turn with system/init, the user record '[Request interrupted by user]' and
/// result/error_during_execution, with no assistant record; exit 0 and an empty stderr. In text
/// output it writes 'Execution error' with no line feed
/// (`print/interrupt-text-output.json`, evidence ac26de5e-7991-4f30-9096-732a56cd13b8).
#[test]
fn ctrl_c_before_the_first_event_ends_the_turn_as_interrupted() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let fixture = common::fixture("print/interrupt-before-first-event.json");
    let mock = ["--manual-ticks", "--respond", "reply:Hello world."];
    let argv = [
        "-p",
        "Say hello.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let mut running = Running::start(&argv, &mock);
    running.wait_for_line("\"subtype\":\"init\"");
    running.wait_for_requests(1);
    thread::sleep(Duration::from_millis(300));
    raise(&running.child, CTRL_C_EVENT);
    let (stdout, stderr, code, log) = running.finish();
    assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
    let records = records(&stdout);
    assert_eq!(
        kinds(&records),
        ["system/init", "user", "result/error_during_execution"]
    );
    assert_interrupted(&records[1], &records[2], &fixture);
    assert_eq!(records[2]["modelUsage"], Json::Object(vec![]));
    // The client closed the held connection before any event.
    assert!(
        log.iter().any(|record| record["type"].str() == "closed"
            || (record["type"].str() == "response" && !record["completed"].bool())),
        "{log:?}"
    );

    let running = Running::start(&["-p", "Say hello."], &mock);
    running.wait_for_requests(1);
    thread::sleep(Duration::from_millis(300));
    raise(&running.child, CTRL_C_EVENT);
    let (stdout, stderr, code, _) = running.finish();
    assert_eq!(
        (stdout.as_str(), stderr.as_str(), code),
        ("Execution error", "", Some(0))
    );
}

/// `print/interrupt-during-retry-wait.json` (evidence 87f6fad0-50d9-421f-a2ba-3e730f466a17):
/// Ctrl+C in the wait after the second 529 cancels the pending retry: two system/api_retry
/// records, then the records of an interrupt before the first event; no third request, exit 0.
#[test]
fn ctrl_c_during_a_retry_wait_cancels_the_retry() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let fixture = common::fixture("print/interrupt-during-retry-wait.json");
    let mock = [
        "--manual-ticks",
        "--respond",
        "status:529",
        "--respond",
        "status:529",
        "--respond",
        "reply:Hello world.",
    ];
    let argv = [
        "-p",
        "Say hello.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let mut running = Running::start(&argv, &mock);
    running.wait_for_line("\"attempt\":2");
    thread::sleep(Duration::from_millis(300));
    raise(&running.child, CTRL_C_EVENT);
    let (stdout, stderr, code, log) = running.finish();
    assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
    let records = records(&stdout);
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "system/api_retry",
            "system/api_retry",
            "user",
            "result/error_during_execution"
        ]
    );
    assert_interrupted(&records[3], &records[4], &fixture);
    let requests = log
        .iter()
        .filter(|record| record["type"].str() == "request")
        .count();
    assert_eq!(requests, 2, "the pending retry was sent");
}

/// `print/interrupt-held-stream.json`, text-ctrlc (evidence 35525bb8-1915-4fe3-894d-459667d2d757):
/// Ctrl+C in text output once the mock has written 3 of the stream's 7 events (message_start,
/// content_block_start and the first text delta) writes 'Execution error' with no line feed and
/// exits 0 with an empty stderr; the client closes the stream, which never completes, and sends
/// nothing more.
#[test]
fn ctrl_c_after_reply_content_in_text_output_ends_the_turn_as_interrupted() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let mock = ["--manual-ticks", "--respond", "reply:Hello world."];
    let running = Running::start(&["-p", "Say hello."], &mock);
    running.wait_for_requests(1);
    running.mock.tick(3);
    running.wait_for_events(3);
    thread::sleep(Duration::from_millis(500));
    raise(&running.child, CTRL_C_EVENT);
    let (stdout, stderr, code, log) = running.finish();
    assert_eq!(
        (stdout.as_str(), stderr.as_str(), code),
        ("Execution error", "", Some(0))
    );
    let count = |kind: &str| {
        log.iter()
            .filter(|record| record["type"].str() == kind)
            .count()
    };
    assert_eq!((count("request"), count("event")), (1, 3), "{log:?}");
    assert!(
        !log.iter()
            .any(|record| record["type"].str() == "response" && record["completed"].bool()),
        "{log:?}"
    );
}

/// `print/interrupt-held-stream.json`, sj-break (evidence 35525bb8-1915-4fe3-894d-459667d2d757):
/// Ctrl+Break ends the process at once with exit status 0 and no final record, once the mock has
/// written 3 of the stream's 7 events (message_start, content_block_start and the first text
/// delta), as measured, and also before its first event; the response never completes.
#[test]
fn ctrl_break_ends_the_process_with_no_final_record() {
    let mock = ["--manual-ticks", "--respond", "reply:Hello world."];
    let argv = [
        "-p",
        "Say hello.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    for written in [3, 0] {
        let mut running = Running::start(&argv, &mock);
        running.wait_for_line("\"subtype\":\"init\"");
        running.wait_for_requests(1);
        if written > 0 {
            running.mock.tick(written);
            running.wait_for_events(written);
        }
        // As measured, the event comes a while after the last one written.
        thread::sleep(Duration::from_millis(500));
        raise(&running.child, CTRL_BREAK_EVENT);
        let (stdout, stderr, code, log) = running.finish();
        let context = format!("{written} events written");
        assert_eq!((stderr.as_str(), code), ("", Some(0)), "{context}");
        assert_eq!(kinds(&records(&stdout)), ["system/init"], "{context}");
        let events = log
            .iter()
            .filter(|record| record["type"].str() == "event")
            .count();
        assert_eq!(events, written, "{context}");
        assert!(
            !log.iter()
                .any(|record| record["type"].str() == "response" && record["completed"].bool()),
            "{context}: {log:?}"
        );
    }
    let _ = std::io::stdout().flush();
}

/// The open text block is reported once, before the interrupt marker (interrupt-held-stream.json).
#[test]
fn ctrl_c_marks_only_the_received_stream_json_text_aborted() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let mock = ["--manual-ticks", "--respond", "reply:Hello world."];
    let argv = [
        "-p",
        "Say hello.",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let running = Running::start(&argv, &mock);
    running.wait_for_requests(1);
    running.mock.tick(3);
    running.wait_for_events(3);
    thread::sleep(Duration::from_millis(500));
    raise(&running.child, CTRL_C_EVENT);
    let (stdout, stderr, code, log) = running.finish();
    assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
    let records = records(&stdout);
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "assistant",
            "user",
            "result/error_during_execution"
        ]
    );
    assert!(records[1]["aborted"].bool());
    assert_eq!(
        records[1]["message"]["content"].array()[0]["text"].str(),
        "Hello "
    );
    assert_eq!(
        log.iter().filter(|r| r["type"].str() == "request").count(),
        1
    );
}

/// A tool server that listens on loopback, stopped when dropped.
struct Listening(Child);

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs the recorded `case` of print/interrupt-during-mcp-call.json and raises `event` once its
/// server has got the call, which it never answers: stdout's records, the mock's log and the
/// server's. stderr is empty and the exit code 0.
fn interrupted_call(case: &Json, event: u32) -> (Vec<Json>, Vec<Json>, Vec<Json>) {
    let (dirs, scripts) = (FreshDirs::new(), FreshDirs::new());
    let log = scripts.harness().join("peer.jsonl");
    let mut args = vec!["--log", log.to_str().unwrap(), "--name", "peer-server"];
    args.extend(["--list-names", "hold,quick", "--fault", "1=hang"]);
    let mut _listening = None;
    let server = if case["server"].str() == "stdio" {
        json!({"command": mcp_peer::peer(), "args": args})
    } else {
        let mut child = Command::new(mcp_peer::peer())
            .args(["--listen", "127.0.0.1:0"])
            .args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut banner = String::new();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        stdout.read_line(&mut banner).unwrap();
        _listening = Some(Listening(child));
        let address = banner.trim().strip_prefix("listening ").unwrap();
        json!({"type": "http", "url": format!("{address}/mcp")})
    };
    let config = json!({"mcpServers": {"peer": server}}).to_string();
    std::fs::write(dirs.workspace.join("mcp.json"), config).unwrap();
    let calls = case["queue"][0]["queuedToolUses"].array();
    let inputs: Vec<String> = calls.iter().map(|call| call["input"].to_text()).collect();
    let calls = calls.iter().zip(&inputs);
    let calls = calls.map(|(call, input)| (call["id"].str(), call["name"].str(), input.as_str()));
    let script = common::mock::tool_uses_script("msg_hold", &calls.collect::<Vec<_>>());
    let queue = scripts.harness().join("calls.sse");
    std::fs::write(&queue, script).unwrap();
    let Json::Object(env) = &case["env"] else {
        panic!("env");
    };
    // Ryuzi reads the recording's variables under names of its own (ADR 0004).
    let env = env.iter().map(|(name, value)| {
        let name = name.strip_prefix("CLAUDE_").unwrap();
        (format!("RYUZI_{name}"), value.str().to_owned())
    });
    let argv = case["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mock = ["--queue-events", queue.to_str().unwrap()];
    let running = Running::start_in(dirs, &argv, &mock, &env.collect::<Vec<_>>());
    let peer_log = || std::fs::read_to_string(&log).unwrap_or_default();
    let until = Instant::now() + Duration::from_secs(20);
    while !peer_log().contains("tools/call") {
        assert!(Instant::now() < until, "the server got no call");
        thread::sleep(Duration::from_millis(10));
    }
    raise(&running.child, event);
    let (stdout, stderr, code, mock) = running.finish();
    assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
    // The server, a process of its own, logs in its own time what it was sent before the exit.
    let until = Instant::now() + Duration::from_secs(20);
    while event == CTRL_C_EVENT
        && !peer_log().contains("notifications/cancelled")
        && Instant::now() < until
    {
        thread::sleep(Duration::from_millis(10));
    }
    (records(&stdout), mock, records(&peer_log()))
}

/// The messages of `method` that a tool server logged.
fn received<'a>(peer: &'a [Json], method: &str) -> Vec<&'a Json> {
    let messages = peer.iter().filter_map(|entry| entry.get("msg"));
    let named = |message: &&Json| message.get("method").is_some_and(|m| m.str() == method);
    messages.filter(named).collect()
}

/// print/interrupt-during-mcp-call.json: Ctrl+C while a tool server's call waits ends the call
/// and the Turn as it does for a command (print/interrupt-during-tool-call.json): the rejection,
/// the interruption and the result, with nothing more sent to the Provider, whichever transport
/// the server has and whether its calls may move. The server is told that the call is cancelled;
/// the recorded one over HTTP sees only the end of its connection. A later call of the same reply
/// never reaches it. The recorded run also writes that call's rejection and counts it in
/// `num_turns`, where Ryuzi only journals the call as cancelled (F05 R16).
#[test]
fn ctrl_c_during_a_servers_call_rejects_it_and_stops_the_turn() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let command = common::fixture("print/interrupt-during-tool-call.json");
    let command = command["expected"]["records"].array();
    let recording = common::fixture("print/interrupt-during-mcp-call.json");
    for case in recording["cases"].array() {
        let name = case["name"].str();
        let (records, mock, peer) = interrupted_call(case, CTRL_C_EVENT);
        let expected = &case["expect"]["stdout"];
        let calls = case["queue"][0]["queuedToolUses"].array();
        let later = calls.len() - 1;
        let mut sequence = expected["sequence"].strings();
        assert!(sequence
            .drain(3 + later..3 + 2 * later)
            .all(|kind| kind == "user"));
        assert_eq!(kinds(&records), sequence, "{name}");
        let [rejected, interrupted, result] = &records[2 + later..] else {
            panic!("{name}: {records:?}");
        };
        // The recorded texts but for the call's ID.
        let id = calls[0]["id"].str();
        let of_call = |json: &Json| Json::parse(&json.to_text().replace("toolu_c05w3_000001", id));
        assert_eq!(rejected["message"], of_call(&command[2]["message"]));
        for field in ["tool_use_result", "tool_result_meta"] {
            let recorded = of_call(&command[2]["fields"][field]);
            assert_eq!(rejected[field], recorded, "{name}: {field}");
        }
        assert_eq!(interrupted["message"], command[3]["message"], "{name}");
        let Json::Object(fields) = &expected["result"] else {
            panic!("result");
        };
        for (field, value) in fields {
            let value = match field.as_str() {
                "num_turns" => &Json::Number((value.integer() - later as i64) as f64),
                _ => value,
            };
            assert_eq!(&result[field.as_str()], value, "{name}: {field}");
        }
        let requests = mock.iter().filter(|r| r["type"].str() == "request");
        assert_eq!(requests.count(), 1, "{name}: the tool result was sent");
        let sent = received(&peer, "tools/call");
        assert_eq!(sent.len(), 1, "{name}: a later call was sent: {sent:?}");
        let call = sent[0]["id"].integer();
        let told = received(&peer, "notifications/cancelled");
        assert_eq!(told.len(), 1, "{name}: {told:?}");
        let told = &told[0]["params"];
        assert_eq!(told["requestId"].integer(), call, "{name}");
        assert_eq!(told["reason"].str(), "AbortError: user-cancel", "{name}");
    }
}

/// The variable that makes `restarted_server_helper` a tool server: the folder it notes its
/// starts in. `RESTARTED_PEER` names tools/mcp-peer, which answers for it.
const RESTARTED: &str = "RYUZI_TEST_RESTARTED_SERVER";
const RESTARTED_PEER: &str = "RYUZI_TEST_RESTARTED_PEER";

/// Not a test of its own: with `RESTARTED` set it is a stdio tool server that ends at its first
/// call and, started again, answers nothing and has the file `again` to itself while it runs.
/// Without it it does nothing.
#[test]
fn restarted_server_helper() {
    let Some(folder) = env::var_os(RESTARTED).map(std::path::PathBuf::from) else {
        return;
    };
    if std::fs::create_dir(folder.join("once")).is_err() {
        let mut alone = std::fs::OpenOptions::new();
        alone.create(true).append(true).share_mode(0);
        let _again = alone.open(folder.join("again")).unwrap();
        thread::sleep(Duration::from_secs(60));
        return;
    }
    let status = Command::new(env::var_os(RESTARTED_PEER).unwrap())
        .args(["--name", "peer-server", "--list-names", "hold"])
        .args(["--fault", "1=exit"])
        .status();
    std::process::exit(status.unwrap().code().unwrap_or(1));
}

/// Runs print mode, with the variables `env`, on two calls to [`restarted_server_helper`]: it ends
/// at the first and is started again for the second. The folder tells of the server; the reply
/// after the two calls is `text`.
fn call_a_restarted_server(env: &[(String, String)], text: &str) -> (Running, FreshDirs) {
    let (dirs, scripts) = (FreshDirs::new(), FreshDirs::new());
    let folder = scripts.harness();
    let server = json!({
        "command": env::current_exe().unwrap(),
        "args": ["restarted_server_helper", "--exact", "--nocapture", "--quiet"],
        "env": {RESTARTED: folder, RESTARTED_PEER: mcp_peer::peer()},
    });
    let config = json!({"mcpServers": {"peer": server}}).to_string();
    std::fs::write(dirs.workspace.join("mcp.json"), config).unwrap();
    let call = |id: &str| {
        let input = r#"{"text":"one"}"#;
        common::mock::tool_use_script(id, id, "mcp__peer__hold", input)
    };
    let last = common::mock::text_script("msg_last", text);
    let mut mock = Vec::new();
    for (at, script) in [call("toolu_1"), call("toolu_2"), last].iter().enumerate() {
        let queue = folder.join(format!("{at}.sse"));
        std::fs::write(&queue, script).unwrap();
        mock.extend([
            "--queue-events".to_owned(),
            queue.to_str().unwrap().to_owned(),
        ]);
    }
    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
    let argv = "-p Run --mcp-config mcp.json --allowedTools mcp__peer__hold \
                --output-format stream-json --verbose";
    let argv: Vec<&str> = argv.split_whitespace().collect();
    let running = Running::start_in(dirs, &argv, &mock, env);
    let until = Instant::now() + Duration::from_secs(20);
    while !folder.join("again").exists() {
        if Instant::now() >= until {
            let lines: Vec<String> = running.lines.try_iter().collect();
            panic!("the server was not started again: {lines:?}");
        }
        thread::sleep(Duration::from_millis(10));
    }
    (running, scripts)
}

/// Whether the server that was started again runs: nobody else can open its file then.
fn runs_again(scripts: &FreshDirs) -> bool {
    std::fs::File::open(scripts.harness().join("again")).is_err()
}

/// Ctrl+C while a stdio server that ended is started again for a call, and does not answer,
/// ends the wait at once: the call is rejected and the Turn interrupted as when the call itself
/// waits, whether calls may move or not. Not recorded; a start has thirty seconds.
#[test]
fn ctrl_c_while_a_server_starts_again_rejects_the_call_and_stops_the_turn() {
    if !ctrl_c_delivered() {
        eprintln!(
            "skipping: synthetic Ctrl+C is not delivered to spawned children in this session"
        );
        return;
    }
    let auto = ("RYUZI_AUTO_BACKGROUND_TASKS".to_owned(), "1".to_owned());
    for env in [vec![], vec![auto]] {
        let (running, scripts) = call_a_restarted_server(&env, "Not asked for.");
        assert!(runs_again(&scripts));
        raise(&running.child, CTRL_C_EVENT);
        let raised = Instant::now();
        let (stdout, stderr, code, log) = running.finish();
        let waited = raised.elapsed();
        assert!(waited < Duration::from_secs(10), "{waited:?}");
        assert!(!runs_again(&scripts), "the server was left behind");
        assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
        let records = records(&stdout);
        let [.., failed, _, rejected, interrupted, result] = &records[..] else {
            panic!("{stdout}");
        };
        let text = |record: &Json| record["message"].to_text();
        assert!(text(failed).contains("Connection closed"), "{stdout}");
        assert!(text(rejected).contains("toolu_2"), "{stdout}");
        let command = common::fixture("print/interrupt-during-tool-call.json");
        let command = command["expected"]["records"].array();
        let recorded = text(&command[2]).replace("toolu_c05w3_000001", "toolu_2");
        assert_eq!(text(rejected), recorded);
        assert_eq!(interrupted["message"], command[3]["message"]);
        assert_eq!(result["type"].str(), "result");
        let requests = log.iter().filter(|r| r["type"].str() == "request");
        assert_eq!(requests.count(), 2, "the tool result was sent");
    }
}

/// A call whose server is started again moves to the background at its time, as any call does,
/// while the server does not answer (chunk-bh762e2f.js: the connection is part of the call that
/// moves; not recorded). The end of the run stops it five seconds later and leaves no server.
#[test]
fn a_call_moves_while_its_server_is_started_again() {
    let env = [
        ("RYUZI_AUTO_BACKGROUND_TASKS", "1"),
        ("RYUZI_MCP_AUTO_BACKGROUND_MS", "2000"),
    ];
    let env = env.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let (running, scripts) = call_a_restarted_server(&env, "Started.");
    let began = Instant::now();
    let (stdout, stderr, code, log) = running.finish();
    // The start itself has thirty seconds.
    let ran = began.elapsed();
    assert!(ran < Duration::from_secs(20), "{ran:?}");
    assert!(!runs_again(&scripts), "the server was left behind");
    assert_eq!((stderr.as_str(), code), ("", Some(0)), "{stdout}");
    let records = records(&stdout);
    let [.., call, moved, _, result] = &records[..] else {
        panic!("{stdout}");
    };
    assert!(call["message"].to_text().contains("toolu_2"), "{stdout}");
    let told = moved["message"].to_text();
    assert!(
        told.contains("running in the background as task k"),
        "{stdout}"
    );
    assert_eq!(result["result"].str(), "Started.", "{stdout}");
    let requests = log.iter().filter(|r| r["type"].str() == "request");
    assert_eq!(requests.count(), 3);
}

/// Ctrl+Break while a tool server's call waits ends Ryuzi at once with status 0 and no further
/// record, as it does during a command
/// (`tool_loop.rs::print_ctrl_break_during_a_tool_call_ends_the_run_without_a_record`); not
/// recorded for a server's call.
#[test]
fn ctrl_break_during_a_servers_call_ends_the_process_with_no_final_record() {
    let recording = common::fixture("print/interrupt-during-mcp-call.json");
    for case in recording["cases"].array() {
        let (records, _, _) = interrupted_call(case, CTRL_BREAK_EVENT);
        let calls = case["queue"][0]["queuedToolUses"].array().len();
        assert_eq!(kinds(&records)[0], "system/init");
        assert_eq!(kinds(&records)[1..], vec!["assistant"; calls]);
    }
}
