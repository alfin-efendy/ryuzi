//! Print mode's stdin as the reference reads it (f01-cli-and-print R15, R16): input that is not
//! valid UTF-8 and lone surrogates in the prompt argument, stdin handles that cannot be read, and
//! a stdin pipe held open with no data, with the packaged binary against the mock Provider.

use super::{feed, FreshDirs, MockProvider, Run, DUMMY_KEY};
use crate::common::{self, json::Json};
use std::ffi::{c_void, OsStr, OsString};
use std::io::{Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::os::windows::process::ExitStatusExt;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// The Model every fixture of this file was recorded with.
const MODEL: &str = "claude-opus-5-5";
/// The held-pipe warning (fixtures/cli/prompt-argument-with-held-stdin.json `warning`).
const NO_DATA: &str = "Warning: no stdin data received in 3s, proceeding without it. If piping \
                       from a slow command, redirect stdin explicitly: < /dev/null to skip, or \
                       wait longer.\n";
/// The wait the warning ends: no data for this long.
const WAIT: Duration = Duration::from_millis(3000);
/// The hosted-launch error of the reference, and the line ADR 0022 puts in its place.
const CLOUD_LOGIN: &str =
    "Error: Cloud sessions require a claude.ai login. Run /login to authenticate.\n";
const ENVIRONMENT_UNAVAILABLE: &str = "Error: --environment is not available in Ryuzi.\n";
/// How long a run may take before the test gives up on it: a run that waits for a held pipe's end
/// never exits by itself.
const GIVE_UP: Duration = Duration::from_secs(20);

/// fixtures/print/non-utf8-input.json: cut sequences, Latin-1, a byte order mark and UTF-16LE on
/// stdin, and lone surrogates in the prompt argument (given as the fixture's UTF-16 units), each
/// reach the Provider as the recorded prompt block, with the reply on stdout, nothing on stderr,
/// exit 0 and one request. The request's Content-Length equals the bytes of the body the mock
/// logged, which its lossy decoding would change for a body that is not valid UTF-8.
#[test]
fn print_sends_input_that_is_not_utf8_as_recorded() {
    let fixture = common::fixture("print/non-utf8-input.json");
    let shape = common::fixture("print/stdin-text.json");
    let every = &fixture["expected"]["everyCase"];
    assert!(every["requestBodyIsValidUtf8"].bool());
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 9, "the fixture's cases");
    for case in cases {
        let argv: Vec<OsString> = match case.get("argvTemplate") {
            Some(template) => vec![
                OsString::from(&template.strings()[0]),
                OsString::from_wide(&utf16le(case["promptArgumentUtf16leHex"].str())),
            ],
            None => case["argv"].strings().iter().map(OsString::from).collect(),
        };
        let context = format!("{argv:?} with stdin {}", case["stdinHex"].str());
        let run = run_bytes(&argv, &hex(case["stdinHex"].str()));

        assert_eq!(run.stderr(), every["stderrUtf8"].str(), "{context}: stderr");
        run.assert_streams(every);
        assert_eq!(run.stdout(), every["stdoutUtf8"].str(), "{context}");
        assert_eq!(
            run.requests.len() as i64,
            every["providerRequests"].integer(),
            "{context}"
        );
        run.assert_request_with(&shape, MODEL, case["expectPromptBlock"].str());
        run.assert_entries(&shape["expected"]);
    }
}

/// Replacing unpaired surrogates in a prompt must not silently rewrite other arguments.
#[test]
fn lone_surrogates_outside_the_print_prompt_stay_unsupported() {
    let invalid = OsString::from_wide(&[0xd800]);
    for argv in [
        vec!["--version".into(), invalid.clone()],
        vec!["-p".into(), "--model".into(), invalid, "Hello".into()],
    ] {
        let run = run_bytes(&argv, b"");
        assert_eq!(run.stderr(), "ryuzi: unsupported invocation\n", "{argv:?}");
        assert!(!run.output.status.success());
        run.assert_no_request();
    }
}

/// fixtures/print/unreadable-or-terminal-stdin.json, handle cases: a NULL, invalid, stale,
/// write-only file or directory stdin reads as empty stdin, with no wait and no warning; the
/// write end of a pipe adds the unreadable-stdin warning with Ryuzi's name (ADR 0001). `-p`
/// alone gets the no-input error and sends nothing; `-p "Reply with one line."` sends the
/// argument alone.
#[test]
fn print_reads_unreadable_stdin_as_recorded() {
    let fixture = common::fixture("print/unreadable-or-terminal-stdin.json");
    let shape = common::fixture("print/stdin-text.json");
    let expected = &fixture["expected"];
    let handles: Vec<String> = fixture["stdinHandleCases"]
        .array()
        .iter()
        .map(|case| case["stdin"].str().to_owned())
        .collect();
    assert_eq!(
        handles,
        [
            "NULL",
            "INVALID_HANDLE_VALUE",
            "stale",
            "write-only file",
            "directory",
            "pipe write end"
        ]
    );
    for (name, prompted) in [
        ("withoutPromptArgument", false),
        ("withPromptArgument", true),
    ] {
        let expect = &expected[name];
        let argv = expect["argv"].strings();
        for handle in &handles {
            let context = format!("{argv:?} with stdin {handle}");
            let stderr = stderr_by_stdin(&expect["stderrUtf8ByStdin"], handle)
                .replace("Claude Code", "Ryuzi");
            let run = run_with_stdin_handle(&argv, handle);

            // The exact stderr is what shows the read did not wait: a wait of 3000 ms writes the
            // held-pipe warning. A wall-clock bound measured the whole run and failed under the
            // parallel suite's load (7.3 s on 2026-12-20); the runner's give-up still catches a hang.
            assert_eq!(run.stderr(), stderr, "{context}: stderr");
            assert!(
                !run.stderr().contains(NO_DATA),
                "{context}: the read waited"
            );
            assert_eq!(
                run.stdout(),
                expect["stdoutUtf8"].str(),
                "{context}: stdout"
            );
            assert_eq!(
                run.output.status.code().map(i64::from),
                Some(expect["exitCode"].integer()),
                "{context}: exit status"
            );
            assert_eq!(
                run.requests.len() as i64,
                expect["providerRequests"].integer(),
                "{context}: requests"
            );
            match prompted {
                true => {
                    run.assert_request_with(&shape, MODEL, expect["promptBlockUtf8"].str());
                    run.assert_entries(&shape["expected"]);
                }
                false => run.assert_entries(expect),
            }
        }
    }
}

/// fixtures/cli/prompt-argument-with-held-stdin.json: with a prompt argument and a stdin pipe
/// that sends nothing, `-p` and `--pool` write the warning once 3000 ms have passed and go on
/// with the argument alone; `--pool` then ends with ADR 0022's line in place of the reference's
/// login error. Data written at 1000 ms ends the wait with no warning and is joined to the
/// argument; data due at 5000 ms comes after the exit and changes nothing.
#[test]
fn print_goes_on_without_a_held_stdin_after_the_prompt_argument() {
    let fixture = common::fixture("cli/prompt-argument-with-held-stdin.json");
    let shape = common::fixture("print/stdin-text.json");
    let pool_entries =
        &common::fixture("cli/pool-without-prompt.json")["expected"]["entriesAfterExit"];
    assert_eq!(fixture["warning"].str(), NO_DATA);
    let cases: Vec<&Json> = fixture["cases"]
        .array()
        .iter()
        .chain(fixture["negativePath"].array())
        .collect();
    assert_eq!(cases.len(), 6, "the fixture's cases");
    let mut held = None;
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let feed = Feed::of(case["stdin"].str());
        let expect = match &case["expect"] {
            Json::Object(_) => &case["expect"],
            _ => held.expect("the held case before its data-after-5-s case"),
        };
        let held_run = run_held(&argv, feed);
        let run = &held_run.run;

        assert_eq!(
            run.stderr(),
            expect["stderrUtf8"]
                .str()
                .replace(CLOUD_LOGIN, ENVIRONMENT_UNAVAILABLE),
            "{name}: stderr"
        );
        assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{name}: stdout");
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{name}: exit status"
        );
        held_run.assert_warning_timing(name);
        match argv[0].as_str() {
            "-p" => {
                assert_eq!(expect["providerRequests"].integer(), 1, "{name}");
                run.assert_request_with(&shape, MODEL, expect["lastUserTextBlock"].str());
                run.assert_entries(&shape["expected"]);
            }
            _ => {
                run.assert_no_request();
                let temp: Vec<String> = pool_entries["temporaryDirectory"]
                    .strings()
                    .iter()
                    .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
                    .collect();
                assert_eq!(
                    run.dirs.entries("temp"),
                    temp,
                    "{name}: temporary directory"
                );
                for dir in ["workspace", "home", "config", "local", "roaming"] {
                    assert!(
                        run.dirs.entries_but_journal(dir).is_empty(),
                        "{name}: {dir}: {:?}",
                        run.dirs.entries(dir)
                    );
                }
            }
        }
        if case["stdin"].str() == "held" {
            held = Some(&case["expect"]);
        }
    }
}

/// fixtures/print/argv-refusals-with-held-stdin.json: the option parser's refusals and the
/// stream-json input check come at once with stdin held or at EOF; `-p`, `-p ""` and
/// `-p --output-format stream-json` with stdin held write the warning after 3000 ms, then the
/// no-input error. None sends a request.
#[test]
fn print_refuses_argv_before_reading_a_held_stdin() {
    let fixture = common::fixture("print/argv-refusals-with-held-stdin.json");
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 10, "the fixture's cases");
    for case in cases {
        let argv = case["argv"].strings();
        let stdin = case["stdin"].str();
        let name = format!("{argv:?} with stdin {stdin}");
        let expect = match case["expect"].get("sameAsHeldCase") {
            Some(_) => &cases
                .iter()
                .find(|held| held["argv"].strings() == argv && held["stdin"].str() == "held")
                .expect("the held case")["expect"],
            None => &case["expect"],
        };
        let feed = match stdin {
            "held" => Feed::Held,
            "eof" => Feed::Eof,
            other => panic!("stdin {other}"),
        };
        let held_run = run_held(&argv, feed);
        let run = &held_run.run;

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}: stderr");
        assert_eq!(run.stdout(), expect["stdoutUtf8"].str(), "{name}: stdout");
        assert_eq!(
            run.output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{name}: exit status"
        );
        assert_eq!(expect["providerRequests"].integer(), 0, "{name}");
        run.assert_no_request();
        held_run.assert_warning_timing(&name);
        if !run.stderr().starts_with(NO_DATA) {
            assert!(
                held_run.exited < WAIT,
                "{name}: refused after {:?}, waiting for stdin",
                held_run.exited
            );
        }
        match &expect["entriesAfterExit"] {
            Json::String(none) if none == "none" => run.dirs.assert_untouched(),
            entries => run.assert_effects(entries),
        }
    }
}

/// `-p` with a stdin pipe held open with no data: the warning alone on stderr, written once the
/// pipe has sent nothing for 3000 ms, then the no-input error; and a pipe that sends its data
/// before then gets no warning.
#[test]
fn print_warns_once_a_held_stdin_sent_nothing_for_three_seconds() {
    let held = run_held(&["-p".to_owned()], Feed::Held);
    let first = held.first_stderr.expect("a warning on stderr");
    assert!(first >= WAIT, "the warning came after {first:?}");
    assert!(
        held.run.stderr().starts_with(NO_DATA),
        "{}",
        held.run.stderr()
    );

    let early = run_held(
        &["-p".to_owned()],
        Feed::At(
            Duration::from_millis(1000),
            b"Reply with one line.\n".to_vec(),
        ),
    );
    assert_eq!(early.run.stderr(), "");
    assert_eq!(early.run.stdout(), "Mock reply.\n");
    assert_eq!(early.run.requests.len(), 1);
}

/// What a held-stdin case writes to stdin.
enum Feed {
    /// Nothing; the pipe is closed after the exit.
    Held,
    /// Nothing; the pipe is closed at once.
    Eof,
    /// These bytes at this time after the start, then the pipe is closed, unless the process
    /// has exited. Bytes for after the wait never come before its warning.
    At(Duration, Vec<u8>),
}

impl Feed {
    /// A fixture's stdin: `held`, or `'<text>' and LF, written <n> ms after the start[, then
    /// closed]`.
    fn of(description: &str) -> Feed {
        if description == "held" {
            return Feed::Held;
        }
        let mut parts = description.split('\'');
        let text = parts.nth(1).expect("the quoted text");
        let rest = parts.next().expect("the time");
        assert!(rest.starts_with(" and LF, written "), "{description}");
        let ms: u64 = rest
            .trim_start_matches(" and LF, written ")
            .split(' ')
            .next()
            .and_then(|ms| ms.parse().ok())
            .unwrap_or_else(|| panic!("no time in {description}"));
        Feed::At(Duration::from_millis(ms), format!("{text}\n").into_bytes())
    }
}

/// A run with stdin fed as its `Feed` says, and when the first stderr bytes came and the process
/// exited, counted from just before its creation.
struct HeldRun {
    run: Run,
    first_stderr: Option<Duration>,
    exited: Duration,
}

impl HeldRun {
    /// A run whose stderr begins with the warning wrote it no sooner than 3000 ms after the
    /// start; one without it exited before the warning would be due.
    fn assert_warning_timing(&self, context: &str) {
        match self.run.stderr().starts_with(NO_DATA) {
            true => {
                let first = self.first_stderr.expect("stderr");
                assert!(first >= WAIT, "{context}: the warning came after {first:?}");
            }
            false => assert!(
                !self.run.stderr().contains("Warning:"),
                "{context}: {}",
                self.run.stderr()
            ),
        }
    }
}

/// Runs `argv` against a mock replying `Mock reply.`, with the dummy key and the recorded Model,
/// stdin a pipe fed as `feed` says, and stdout and stderr read to their end. Fails if the process
/// has not exited after `GIVE_UP`, killing it.
fn run_held(argv: &[String], feed: Feed) -> HeldRun {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let port = mock.port();
    let mut command = provider_command(&dirs, argv, &mock);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = command.spawn().expect("launch the packaged binary");
    let pipe = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = thread::spawn(move || {
        let mut all = Vec::new();
        stdout.read_to_end(&mut all).map(|_| all)
    });
    let (wrote, warned) = std::sync::mpsc::channel();
    let err = thread::spawn(move || {
        let mut all = Vec::new();
        let mut first = None;
        let mut chunk = [0; 4096];
        loop {
            match stderr.read(&mut chunk)? {
                0 => return Ok::<_, std::io::Error>((all, first)),
                read => {
                    first.get_or_insert_with(|| started.elapsed());
                    let _ = wrote.send(());
                    all.extend_from_slice(&chunk[..read]);
                }
            }
        }
    });
    let (held, writer) = match feed {
        Feed::Held => (Some(pipe), None),
        Feed::Eof => {
            drop(pipe);
            (None, None)
        }
        Feed::At(at, bytes) => {
            let mut pipe = pipe;
            let writer = thread::spawn(move || {
                thread::sleep(at.saturating_sub(started.elapsed()));
                if at > WAIT {
                    // Data that comes after the wait: a loaded computer starts the wait late, so
                    // also after the warning that ends it, or after the exit.
                    let _ = warned.recv();
                }
                match pipe.write_all(&bytes) {
                    Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
                        panic!("write stdin: {error}")
                    }
                    _ => drop(pipe),
                }
            });
            (None, Some(writer))
        }
    };
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for the packaged binary") {
            break status;
        }
        if started.elapsed() > GIVE_UP {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{argv:?} did not exit within {GIVE_UP:?}");
        }
        thread::sleep(Duration::from_millis(10));
    };
    let exited = started.elapsed();
    drop(held);
    if let Some(writer) = writer {
        writer.join().unwrap();
    }
    let stdout = out.join().unwrap().expect("read stdout");
    let (stderr, first_stderr) = err.join().unwrap().expect("read stderr");
    HeldRun {
        run: Run {
            output: Output {
                status,
                stdout,
                stderr,
            },
            requests: mock.finish(),
            port,
            dirs,
        },
        first_stderr,
        exited,
    }
}

/// The packaged binary for `argv` in fresh directories, pointed at `mock` with the dummy key and
/// the recorded Model.
fn provider_command<S: AsRef<OsStr>>(dirs: &FreshDirs, argv: &[S], mock: &MockProvider) -> Command {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    command
}

/// Runs `argv` against a mock replying `Mock reply.` with `stdin` written and closed.
fn run_bytes(argv: &[OsString], stdin: &[u8]) -> Run {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let port = mock.port();
    let output = feed(&mut provider_command(&dirs, argv, &mock), stdin);
    Run {
        output,
        requests: mock.finish(),
        port,
        dirs,
    }
}

/// The recorded stderr for the stdin handle `handle`, from an object whose keys list handles.
fn stderr_by_stdin<'a>(by_stdin: &'a Json, handle: &str) -> &'a str {
    let Json::Object(members) = by_stdin else {
        panic!("stderrUtf8ByStdin: {by_stdin:?}")
    };
    members
        .iter()
        .find(|(handles, _)| handles.split(", ").any(|named| named == handle))
        .unwrap_or_else(|| panic!("no stderr for {handle}"))
        .1
        .str()
}

/// Runs `argv` against a mock replying `Mock reply.`, as the handle cases were run: created with
/// `CreateProcessW` and `STARTF_USESTDHANDLES`, stdin the handle the case names, and stdout and
/// stderr the write ends of anonymous pipes read to their end.
fn run_with_stdin_handle(argv: &[String], handle: &str) -> Run {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let port = mock.port();
    let prompt = dirs.harness().join("stdin.txt");
    std::fs::write(&prompt, "Reply with one line.\n").unwrap();
    let mut kept: Vec<OwnedHandle> = Vec::new();
    let stdin: RawHandle = match handle {
        "NULL" => std::ptr::null_mut(),
        "INVALID_HANDLE_VALUE" => -1isize as RawHandle,
        "stale" => 0x00FF_FFFC as RawHandle,
        "write-only file" => {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&prompt)
                .unwrap();
            kept.push(file.into());
            kept[0].as_raw_handle()
        }
        "directory" => {
            const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
            let dir = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(dirs.harness())
                .unwrap();
            kept.push(dir.into());
            kept[0].as_raw_handle()
        }
        "pipe write end" => {
            let (read_end, write_end) = std::io::pipe().unwrap();
            kept.push(write_end.into());
            // The read end stays open in the harness until the process has exited.
            kept.push(read_end.into());
            kept[0].as_raw_handle()
        }
        other => panic!("stdin {other}"),
    };
    let command = provider_command(&dirs, argv, &mock);
    let output = spawn_with_stdin(&command, stdin, handle_is_real(handle));
    drop(kept);
    Run {
        output,
        requests: mock.finish(),
        port,
        dirs,
    }
}

fn handle_is_real(handle: &str) -> bool {
    !matches!(handle, "NULL" | "INVALID_HANDLE_VALUE" | "stale")
}

#[repr(C)]
struct StartupInfo {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    position_and_size: [u32; 7],
    flags: u32,
    show_window: u16,
    reserved2_size: u16,
    reserved2: *mut u8,
    std_input: RawHandle,
    std_output: RawHandle,
    std_error: RawHandle,
}

#[repr(C)]
struct StartupInfoEx {
    info: StartupInfo,
    attributes: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
    process: RawHandle,
    thread: RawHandle,
    process_id: u32,
    thread_id: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateProcessW(
        application: *const u16,
        command_line: *mut u16,
        process_attributes: *const c_void,
        thread_attributes: *const c_void,
        inherit_handles: i32,
        flags: u32,
        environment: *const c_void,
        directory: *const u16,
        startup: *const StartupInfo,
        information: *mut ProcessInformation,
    ) -> i32;
    fn InitializeProcThreadAttributeList(
        list: *mut c_void,
        count: u32,
        flags: u32,
        size: *mut usize,
    ) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        return_size: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn SetHandleInformation(handle: RawHandle, mask: u32, flags: u32) -> i32;
    fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(process: RawHandle, code: *mut u32) -> i32;
    fn TerminateProcess(process: RawHandle, code: u32) -> i32;
}

/// Starts `command`'s program, arguments, environment and directory with `stdin` as its
/// standard input handle and stdout and stderr on pipes, waits for it, and returns its output.
/// Only the pipes' write ends and a `real` stdin are inherited.
fn spawn_with_stdin(command: &Command, stdin: RawHandle, real: bool) -> Output {
    const STARTF_USESTDHANDLES: u32 = 0x100;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x400;
    const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x8_0000;
    const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x2_0002;
    const HANDLE_FLAG_INHERIT: u32 = 1;
    /// Handles are inheritable only while one process is created.
    static SPAWN: Mutex<()> = Mutex::new(());

    let (mut stdout, stdout_end) = std::io::pipe().unwrap();
    let (mut stderr, stderr_end) = std::io::pipe().unwrap();
    let mut line: Vec<u16> = Vec::new();
    for word in std::iter::once(command.get_program()).chain(command.get_args()) {
        let word = word.to_str().expect("a plain argument");
        assert!(!word.contains('"') && !word.ends_with('\\'), "{word}");
        if !line.is_empty() {
            line.push(u16::from(b' '));
        }
        line.extend(format!("\"{word}\"").encode_utf16());
    }
    line.push(0);
    let mut environment: Vec<(OsString, OsString)> = command
        .get_envs()
        .filter_map(|(name, value)| Some((name.to_owned(), value?.to_owned())))
        .collect();
    environment.sort_by_key(|(name, _)| name.to_string_lossy().to_uppercase());
    let mut block: Vec<u16> = Vec::new();
    for (name, value) in &environment {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    let directory: Vec<u16> = command
        .get_current_dir()
        .expect("a directory")
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let mut inherited = vec![stdout_end.as_raw_handle(), stderr_end.as_raw_handle()];
    if real {
        inherited.push(stdin);
    }

    let process = {
        let _one = SPAWN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut size = 0;
        // SAFETY: a null list asks only for the size of a list of one attribute.
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut size) };
        let mut list = vec![0u8; size];
        let list = list.as_mut_ptr().cast::<c_void>();
        // SAFETY: `list` holds `size` bytes, the size asked for above.
        let ok = unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut size) };
        assert_ne!(ok, 0, "{}", std::io::Error::last_os_error());
        // SAFETY: `inherited` outlives the list's use in CreateProcessW below.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                inherited.as_ptr().cast(),
                std::mem::size_of_val(inherited.as_slice()),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_ne!(ok, 0, "{}", std::io::Error::last_os_error());
        for &handle in &inherited {
            // SAFETY: each handle is open and owned by this function or its caller.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
        }
        let startup = StartupInfoEx {
            info: StartupInfo {
                cb: std::mem::size_of::<StartupInfoEx>() as u32,
                reserved: std::ptr::null_mut(),
                desktop: std::ptr::null_mut(),
                title: std::ptr::null_mut(),
                position_and_size: [0; 7],
                flags: STARTF_USESTDHANDLES,
                show_window: 0,
                reserved2_size: 0,
                reserved2: std::ptr::null_mut(),
                std_input: stdin,
                std_output: stdout_end.as_raw_handle(),
                std_error: stderr_end.as_raw_handle(),
            },
            attributes: list,
        };
        let mut information = ProcessInformation {
            process: std::ptr::null_mut(),
            thread: std::ptr::null_mut(),
            process_id: 0,
            thread_id: 0,
        };
        // SAFETY: every pointer is valid for the call; the command line is writable and
        // NUL-terminated, the environment block double-NUL-terminated UTF-16.
        let created = unsafe {
            CreateProcessW(
                std::ptr::null(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT,
                block.as_ptr().cast(),
                directory.as_ptr(),
                &startup.info,
                &mut information,
            )
        };
        let error = std::io::Error::last_os_error();
        for &handle in &inherited {
            // SAFETY: as above.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
        }
        // SAFETY: the list was initialized above and is no longer used.
        unsafe { DeleteProcThreadAttributeList(list) };
        assert_ne!(created, 0, "CreateProcessW: {error}");
        // SAFETY: CreateProcessW succeeded, so both handles are open and this function owns them.
        unsafe {
            drop(OwnedHandle::from_raw_handle(information.thread));
            OwnedHandle::from_raw_handle(information.process)
        }
    };
    drop((stdout_end, stderr_end));
    let out = thread::spawn(move || {
        let mut all = Vec::new();
        stdout.read_to_end(&mut all).map(|_| all)
    });
    let err = thread::spawn(move || {
        let mut all = Vec::new();
        stderr.read_to_end(&mut all).map(|_| all)
    });
    // SAFETY: the process handle is open.
    let waited =
        unsafe { WaitForSingleObject(process.as_raw_handle(), GIVE_UP.as_millis() as u32) };
    if waited != 0 {
        // SAFETY: as above.
        unsafe { TerminateProcess(process.as_raw_handle(), 1) };
        panic!("the process did not exit within {GIVE_UP:?}");
    }
    let mut code = 0;
    // SAFETY: as above; `code` is valid for one write.
    unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) };
    Output {
        status: ExitStatus::from_raw(code),
        stdout: out.join().unwrap().expect("read stdout"),
        stderr: err.join().unwrap().expect("read stderr"),
    }
}

/// The bytes a fixture's hex string spells.
fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

/// The UTF-16 units a fixture's UTF-16LE hex string spells.
fn utf16le(text: &str) -> Vec<u16> {
    hex(text)
        .chunks(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}
