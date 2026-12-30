//! Attaching a Client to a background Session (ticket f12-background-and-delegated-work/18), at
//! seams AS2 (the Client on the inbox Windows pseudo console, driven through
//! `tools/conpty-capture`), AS4 and AS5 (the profile, the service, its workers and two Clients at
//! once), against tests/fixtures/background/attach-120x40.json,
//! attach-failed-and-draft-120x40.json, attach-two-observers-120x40.json and the name lookup of
//! logs-piped.json, with Ryuzi's name (ADR 0001, ADR 0003) and the permission mode Ryuzi starts in
//! (ADR 0025: manual mode; no `← for agents`, which Ryuzi's footer does not show yet).
//!
//! The Session's own screen is Ryuzi's shell, compared elsewhere; here the rows show that the
//! attached Client draws that screen at its own size, passes keys through and leaves the Session
//! running. Without a helper Model no label is asked for (report.rs), so a name is seeded into the
//! job, and the rule above the composer carries no name.
//!
//! Every launch shares one temporary profile and Workspace with the background launch, as the
//! recordings' runs do; each test ends the service and workers its profile records.

use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use common::json::Json;
use common::shell::{
    self, close_console, keys, post, quick, row, sleep, terminate, text, wait_exit, Capture, Step,
    PRODUCT, VERSION,
};

const ATTACH: &str = include_str!("../../../../tests/fixtures/background/attach-120x40.json");
pub(super) const ACTIONS: &str =
    include_str!("../../../../tests/fixtures/background/agent-view-actions-120x40.json");
const DRAFT: &str =
    include_str!("../../../../tests/fixtures/background/attach-failed-and-draft-120x40.json");
const OBSERVERS: &str =
    include_str!("../../../../tests/fixtures/background/attach-two-observers-120x40.json");
const LOGS: &str = include_str!("../../../../tests/fixtures/background/logs-piped.json");
pub(super) const WAKE: &str =
    include_str!("../../../../tests/fixtures/background/background-wake-120x40.json");

const SIZE: (usize, usize) = (120, 40);
/// The footer of a manual-mode Session (ADR 0025) in place of the recording's auto-mode row: idle
/// with an empty composer, with a draft, and while a Turn runs.
const IDLE_FOOTER: &str = "  ⏸ manual mode on · ? for shortcuts";
const DRAFT_FOOTER: &str = "  ⏸ manual mode on";
const BUSY_FOOTER: &str = "  ⏸ manual mode on · esc to interrupt";
/// The Session's terminal modes the Client writes again before an input that comes more than
/// 5000 ms after its previous one (attach-120x40.json `modeResend.rule`).
const RESEND: &str = "\x1b[<u\x1b[>5u\x1b[>4;2m\x1b[?1004h\x1b[?2004h\x1b[?2031h\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";

/// A temporary profile and Workspace seeded as the recordings seed theirs, a mock Provider, and
/// the processes the profile records, ended when the test leaves.
pub(super) struct Bench {
    pub(super) owned: Owned,
    pub(super) mock: MockProvider,
    pub(super) workspace: PathBuf,
    pub(super) term: shell::Probe,
    /// Variables its processes take besides those of [`Bench::extra`] itself.
    pub(super) more: Vec<(&'static str, String)>,
}

impl Bench {
    pub(super) fn new(mock: &[&str]) -> Bench {
        let mock: Vec<String> = mock.iter().map(|arg| (*arg).to_owned()).collect();
        Bench::with(|_, _| mock)
    }

    /// A bench whose mock takes the options `mock` gives for the Workspace and the mock's own
    /// folder, where it may write its scripts.
    pub(super) fn with(mock: impl FnOnce(&Path, &Path) -> Vec<String>) -> Bench {
        let term = shell::Probe::new();
        let workspace = term.dir("ws");
        term.seed_profile(&[&workspace]);
        let folder = term.dir("mock");
        let args = mock(&workspace, &folder);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&folder, &args);
        Bench {
            owned: Owned {
                profile: term.profile.clone(),
                recorded: Vec::new(),
                readers: Vec::new(),
            },
            mock,
            workspace,
            term,
            more: Vec::new(),
        }
    }

    /// The Provider at the mock, and the Model the recordings' Turns name.
    pub(super) fn extra(&self) -> Vec<(&'static str, String)> {
        let mut variables = vec![
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MAIN_MODEL.to_owned()),
        ];
        variables.extend(self.more.iter().cloned());
        variables
    }

    /// Runs Ryuzi in the Workspace with stdin a closed pipe and both streams piped.
    pub(super) fn piped(&self, args: &[&str]) -> std::process::Output {
        self.term
            .run_piped_with(args, &self.workspace, &self.extra())
    }

    /// Runs Ryuzi in the Workspace on a pseudo console of 120x40.
    pub(super) fn launch(&self, args: &[&str], steps: &[Step]) -> Capture {
        self.term
            .launch_with(args, &self.workspace, SIZE, steps, &self.extra())
    }

    /// `--bg <prompt>`: the short id of the acknowledged Session.
    pub(super) fn bg(&mut self, prompt: &str) -> String {
        let run = self.piped(&["--bg", prompt]);
        self.owned.record();
        let stdout = String::from_utf8(run.stdout).unwrap();
        assert_eq!(
            run.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        short_of(&stdout)
    }

    pub(super) fn idle() -> (Bench, String) {
        let mut bench = Bench::new(&["--target-model", MAIN_MODEL, "--reply", "READY_FOR_ATTACH"]);
        let short = bench.bg("ATTACH_TEST");
        bench.status(&short, "idle");
        wait_for(Duration::from_secs(20), "idle reply", || {
            text_of(&bench.console(&short))
                .contains("READY_FOR_ATTACH")
                .then_some(())
        });
        (bench, short)
    }

    /// A bench whose mock answers the main Model's requests with `replies`, in order.
    pub(super) fn replying(replies: &[&str]) -> Bench {
        Bench::with(|_, folder| {
            let mut args = ["--target-model", MAIN_MODEL, "--reply", "ok"]
                .map(str::to_owned)
                .to_vec();
            for (n, reply) in replies.iter().enumerate() {
                let script = folder.join(format!("reply-{n}.sse"));
                fs::write(
                    &script,
                    common::mock::text_script(&format!("msg_{n}"), reply),
                )
                .unwrap();
                args.extend([
                    "--queue-events".to_owned(),
                    utf8(script.to_string_lossy().as_bytes()),
                ]);
            }
            args
        })
    }

    /// A Session with one Turn, FIRST_PROMPT, that an attached Client sent /clear and then
    /// SECOND_PROMPT (background-wake-120x40.json `scenarios.clear`): the bench, its short id and
    /// the id of the conversation it is in. Its job names that one from /clear on, before any
    /// prompt.
    pub(super) fn cleared() -> (Bench, String, String) {
        let mut bench = Bench::replying(&["FIRST_DONE", "SECOND_DONE"]);
        let short = bench.bg("FIRST_PROMPT");
        bench.status(&short, "idle");
        let session = bench.job(&short)["sessionId"].clone();
        let mut second = None;
        bench.term.launch_observed(
            &["attach", &short],
            &bench.workspace,
            SIZE,
            &[
                shell::wait_for("first", "FIRST_DONE"),
                text("clear-type", "/clear"),
                keys("clear-enter", &["Enter"]),
                shell::wait_gone("cleared", "FIRST_DONE"),
                text("second-type", "SECOND_PROMPT"),
                keys("second-enter", &["Enter"]),
                shell::wait_for("second", "SECOND_DONE"),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &bench.extra(),
            |record| {
                if second.is_none() && record["label"].str() == "cleared" {
                    let named = wait_for(Duration::from_secs(10), "the new conversation", || {
                        let named = bench.job(&short)["resumeSessionId"].clone();
                        (named != session).then_some(named)
                    });
                    assert_eq!(bench.session(&short).unwrap()["sessionId"], named);
                    assert_eq!(main_requests(&bench.mock).len(), 1);
                    second = Some(s(&named).to_owned());
                }
            },
        );
        assert_eq!(bench.job(&short)["sessionId"], session);
        (bench, short, second.expect("/clear was typed"))
    }

    /// Attaches a Client until the Session shows `shown`, and returns that screen, taken once it
    /// is quiet.
    fn attached(&self, short: &str, shown: &str) -> Json {
        let capture = self.launch(
            &["attach", short],
            &[
                shell::wait_for("shown", shown),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
        );
        assert_eq!(capture.exit_code(), 0);
        capture.screen("shown").clone()
    }

    /// Writes `job` over the record of the job `short`, as another program does.
    pub(super) fn overwrite(&self, short: &str, job: &Value) {
        let path = self.term.profile.join(format!("jobs/{short}/state.json"));
        fs::write(path, job.to_string()).unwrap();
    }

    fn read(&self, path: &str) -> Value {
        let text = fs::read_to_string(self.term.profile.join(path)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    pub(super) fn job(&self, short: &str) -> Value {
        self.read(&format!("jobs/{short}/state.json"))
    }

    /// The registrations of the Session of the job `short`: a crash leaves its process's behind.
    fn sessions(&self, short: &str) -> Vec<Value> {
        let entries = fs::read_dir(self.term.profile.join("sessions"));
        (entries.into_iter().flatten().flatten())
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(|record| record["jobId"] == short)
            .collect()
    }

    /// The registration of the Session of the job `short`, once its process wrote it.
    pub(super) fn session(&self, short: &str) -> Option<Value> {
        self.sessions(short).into_iter().next()
    }

    /// Waits until the Session of `short` is idle in another process than the one `old`
    /// registered, and returns its registration.
    pub(super) fn restarted(&mut self, short: &str, old: &Value) -> Value {
        let record = wait_for(Duration::from_secs(60), "the restarted Session", || {
            (self.sessions(short).into_iter())
                .find(|record| record["pid"] != old["pid"] && record["status"] == "idle")
        });
        self.owned.record();
        record
    }

    /// Waits for the Session of `short` to register with `status`.
    pub(super) fn status(&mut self, short: &str, status: &str) -> Value {
        let record = wait_for(Duration::from_secs(60), status, || {
            self.session(short)
                .filter(|record| record["status"] == status)
        });
        self.owned.record();
        record
    }

    /// The journal of the Session `session` and its path, once written.
    pub(super) fn journal(&self, session: &str) -> Option<(PathBuf, String)> {
        let projects = fs::read_dir(self.term.profile.join("projects")).ok()?;
        projects
            .flatten()
            .map(|project| project.path().join(format!("{session}.jsonl")))
            .find_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text)))
    }

    /// The owner the journal's lock names: its process id.
    fn journal_owner(&self, session: &str) -> Option<u64> {
        let (path, _) = self.journal(session)?;
        let lock = path.with_file_name(format!("{session}.lock"));
        let owner: Value = serde_json::from_str(&fs::read_to_string(lock).ok()?).ok()?;
        owner["pid"].as_u64()
    }

    /// `agents --json`, parsed.
    fn agents(&self) -> Vec<Value> {
        let run = self.piped(&["agents", "--json"]);
        assert_eq!(run.status.code(), Some(0));
        serde_json::from_slice(&run.stdout).unwrap()
    }

    /// Sends `request` with the control key on the profile's control pipe and returns the answer.
    pub(super) fn control(&self, request: Value) -> Value {
        asked(&self.term.profile, request)
    }

    /// The text of the Session `short`'s console as its service kept it.
    pub(super) fn console(&self, short: &str) -> String {
        let answer = self.control(json!({"op": "terminal", "short": short}));
        assert_eq!(answer["ok"], true, "{answer}");
        answer["output"].as_str().unwrap().to_owned()
    }

    /// Writes `name` into the job of `short`, as a label request does.
    pub(super) fn seed_name(&self, short: &str, name: &str) {
        let path = self.term.profile.join(format!("jobs/{short}/state.json"));
        let mut job = self.job(short);
        job["name"] = name.into();
        fs::write(path, serde_json::to_string_pretty(&job).unwrap()).unwrap();
    }

    pub(super) fn tick(&self, label: &str, n: usize) -> Step {
        quick(post(
            label,
            &format!("{}/__mock/tick?n={n}", self.mock.base_url()),
        ))
    }
}

/// The answer of the service of `profile` to `request`, sent with the control key on its control
/// pipe.
fn asked(profile: &Path, mut request: Value) -> Value {
    let key = |name: &str| fs::read_to_string(profile.join("daemon").join(name)).unwrap();
    let name = format!(r"\\.\pipe\ryuzi-daemon-{}-control", key("pipe.key").trim());
    request["proto"] = 1.into();
    request["auth"] = key("control.key").trim().into();
    // The pipe is busy while another Client's request is taken.
    let mut pipe = wait_for(Duration::from_secs(10), "the control pipe", || {
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).open(&name).ok()
    });
    writeln!(pipe, "{request}").unwrap();
    let mut line = String::new();
    BufReader::new(&pipe).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

/// A recorded text.
pub(super) fn s(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not text: {value}"))
}

/// A recorded whole number.
fn n(value: &Value) -> i64 {
    value
        .as_i64()
        .unwrap_or_else(|| panic!("not a number: {value}"))
}

pub(super) fn utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn rule() -> String {
    "─".repeat(SIZE.0)
}

/// Whether `text` is a spinner row: a glyph of the spinner, a word and an ellipsis.
pub(super) fn spinner(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some('·' | '✢' | '*' | '✶' | '✻' | '✽'))
        && chars.next() == Some(' ')
        && text.contains('…')
}

/// Compares `rows` with the screen: `{spinner}` stands for a spinner row and `{done}` for the
/// completion row ('✻ <word> for <n>s · done <clock>'), whose word and times are the run's own.
fn assert_rows(screen: &Json, rows: &[(usize, String)], context: &str) {
    for (index, expected) in rows {
        let shown = row(screen, *index);
        match expected.as_str() {
            "{spinner}" => assert!(spinner(&shown), "{context}: row {index} {shown:?}"),
            "{done}" => assert!(
                shown.starts_with("✻ ") && shown.contains(" for ") && shown.contains(" · done "),
                "{context}: row {index} {shown:?}"
            ),
            text => assert_eq!(shown, text, "{context}: row {index}"),
        }
    }
}

/// The rows of a screen, for a failure message.
pub(super) fn rows_of(screen: &Json) -> String {
    (0..SIZE.1)
        .map(|index| format!("{index:2} {}", row(screen, index)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn composer(draft: &str) -> String {
    format!("❯\u{a0}{draft}")
}

/// The header's first row: Ryuzi's logo with its name and version.
fn header() -> (usize, String) {
    (1, format!("{} {PRODUCT} v{VERSION}", shell::LOGO[0]))
}

/// The modes after the Client gave the terminal back (attach-120x40.json `launches[0].steps[5]`):
/// the main buffer, and everything the Session had set reset but focus reporting, with the cursor
/// shown.
fn assert_given_back(screen: &Json, context: &str) {
    let modes = &screen["modes"];
    assert_eq!(screen["buffer"].str(), "main", "{context}");
    assert!(!modes["alternateScreen"].bool(), "{context}");
    assert!(!modes["bracketedPaste"].bool(), "{context}: paste");
    assert!(modes["focusReporting"].bool(), "{context}: focus");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4]"), "{context}");
    assert_eq!(modes["mouse"], Json::parse("[]"), "{context}: mouse");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(false),
        "{context}"
    );
    assert!(modes["cursorVisible"].bool(), "{context}: cursor");
}

/// Both kinds of disconnect must release the terminal even when there is no more input.
fn end_while_attached(service: bool) {
    let (bench, short) = Bench::idle();
    let mut ended = false;
    let capture = bench.term.launch_observed(
        &["attach", &short],
        &bench.workspace,
        SIZE,
        &[
            shell::wait_for("attached", "READY_FOR_ATTACH"),
            wait_exit("gone"),
        ],
        &bench.extra(),
        |record| {
            if !ended && record["label"].str() == "attached" {
                ended = true;
                if service {
                    let lock = bench.read("daemon.lock");
                    let pid = (number(&lock["pid"]) as u32, number(&lock["procStartFt"]));
                    assert!(bench.owned.recorded.contains(&pid));
                    assert!(processes::end(pid.0, pid.1));
                } else {
                    assert!(bench.piped(&["stop", &short]).status.success());
                }
            }
        },
    );
    assert!(ended);
    shell::assert_shell_modes(capture.screen("attached"), true, "before disconnect");
    let gone = capture.screen("gone");
    assert_given_back(gone, "disconnected");
    // chunk-06334fgv.js: disconnected, no worker left, with no recorded crash detail.
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(row(gone, 0), format!("Session {short} has exited."));
    bench.owned.end();
}

#[test]
fn the_session_ending_gives_the_terminal_back() {
    end_while_attached(false);
}

#[test]
fn losing_the_service_gives_the_terminal_back() {
    end_while_attached(true);
}

/// Once attached, Ctrl+C goes to the shell. Two presses there exit the Session.
#[test]
fn ctrl_c_exiting_the_shell_gives_the_terminal_back() {
    check_console("ctrl-c");
}

/// The parent stays on the same private pseudo console so it can read the actual Windows
/// modes after the Client exits. A console Ctrl+C event differs from the raw key above.
fn check_console(case: &str) {
    if let Ok(short) = std::env::var("ATTACH_TEST_CHILD") {
        check_child_console(&short);
        return;
    }
    let (bench, short) = Bench::idle();
    let program = std::env::current_exe().unwrap();
    let test = thread::current();
    let mut extra = bench.extra();
    extra.push(("ATTACH_TEST_CHILD", short.clone()));
    extra.push(("RYUZI_TEST_DAEMON_FAULT", case.into()));
    let mut steps = Vec::new();
    if matches!(case, "detach" | "ctrl-c") {
        steps.push(shell::wait_for("attached", "READY_FOR_ATTACH"));
    }
    if case == "detach" {
        steps.push(shell::raw("leave", "BEFORE\x1aAFTER\r"));
    }
    if case == "ctrl-c" {
        steps.extend(shell::exit_by_ctrl_c_twice());
    } else {
        steps.push(wait_exit("exit"));
    }
    let capture = bench.term.launch_program(
        program.to_str().unwrap(),
        &["--exact", test.name().unwrap(), "--nocapture"],
        &bench.workspace,
        SIZE,
        &steps,
        &extra,
    );
    let returned = capture.screen("exit");
    assert_eq!(capture.exit_code(), 0, "{case}\n{}", rows_of(returned));
    assert!(
        rows_of(returned).contains("console modes restored"),
        "{case}\n{}",
        rows_of(returned)
    );
    assert_given_back(returned, case);
    assert_eq!(capture.raw_count(b"\x1b[?1049l"), 1, "{case}");
    if case == "ctrl-c" {
        shell::assert_shell_modes(capture.screen("attached"), true, "before Ctrl+C");
        assert!(rows_of(returned).contains(&format!("Session {short} has exited.")));
    }
    if case == "detach" {
        let again = bench.launch(
            &["attach", &short],
            &[
                shell::wait_for("draft", "BEFORE"),
                keys("leave", &["Ctrl+Z"]),
                wait_exit("exit"),
            ],
        );
        assert_eq!(row(again.screen("draft"), 37), composer("BEFORE"));
    }
    bench.owned.end();
}

#[test]
fn console_modes_after_detach() {
    check_console("detach");
}

#[test]
fn console_modes_after_interrupt() {
    check_console("interrupt");
}

#[test]
fn console_modes_after_panic() {
    check_console("attach-panic");
}

fn check_child_console(short: &str) {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(stream: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn GetConsoleProcessList(ids: *mut u32, count: u32) -> u32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    extern "system" fn interrupt(event: u32) -> i32 {
        i32::from(event == 0)
    }
    let modes = || {
        [(-10i32) as u32, (-11i32) as u32].map(|stream| {
            let mut mode = 0;
            // SAFETY: the process owns its standard handles and the mode is writable.
            assert_ne!(
                unsafe { GetConsoleMode(GetStdHandle(stream), &mut mode) },
                0
            );
            mode
        })
    };
    let before = modes();
    let case = std::env::var("RYUZI_TEST_DAEMON_FAULT").unwrap();
    if case == "interrupt" {
        // SAFETY: clear an inherited ignore-Ctrl+C flag in the isolated parent before spawning.
        assert_ne!(unsafe { SetConsoleCtrlHandler(None, 0) }, 0);
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_ryuzi"))
        .args(["attach", short])
        .spawn()
        .unwrap();
    if case == "interrupt" {
        wait_for(Duration::from_secs(10), "raw console", || {
            (modes()[0] != before[0]).then_some(())
        });
        let mut ids = [0; 2];
        // SAFETY: signal only this disposable console with exactly this parent and its child.
        unsafe {
            assert_eq!(GetConsoleProcessList(ids.as_mut_ptr(), 2), 2);
            assert!(ids.contains(&std::process::id()) && ids.contains(&child.id()));
            assert_ne!(SetConsoleCtrlHandler(Some(interrupt), 1), 0);
            assert_ne!(GenerateConsoleCtrlEvent(0, 0), 0);
        }
    }
    let code = child.wait().unwrap().code();
    assert_eq!(modes(), before, "Windows modes after {case}");
    assert_eq!(code, Some(if case == "attach-panic" { 101 } else { 0 }));
    if case == "detach" {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), "AFTER");
    }
    println!("console modes restored");
}

#[test]
fn wake_refuses_a_job_for_another_session() {
    invalid_wake(|_, short, job| {
        let other = if short == "11111111" {
            "22222222"
        } else {
            "11111111"
        };
        job["sessionId"] = format!("{other}-1111-4111-8111-111111111111").into();
        job["resumeSessionId"] = job["sessionId"].clone();
    });
}

#[test]
fn wake_refuses_a_different_session_with_the_same_short_id() {
    invalid_wake(|_, short, job| {
        job["sessionId"] = format!("{short}-1111-4222-8333-c12c12c00001").into();
        assert_ne!(job["sessionId"], job["resumeSessionId"]);
    });
}

#[test]
fn wake_refuses_an_untrusted_workspace() {
    invalid_wake(|bench, _, job| job["cwd"] = json!(bench.term.dir("untrusted")));
}

fn invalid_wake(change: impl FnOnce(&Bench, &str, &mut Value)) {
    let (bench, short) = Bench::idle();
    assert!(bench.piped(&["stop", &short]).status.success());
    let mut job = bench.job(&short);
    change(&bench, &short, &mut job);
    fs::write(
        bench.term.profile.join(format!("jobs/{short}/state.json")),
        job.to_string(),
    )
    .unwrap();
    let answer = bench.control(json!({"op":"wake","short":short,"cols":120,"rows":40}));
    assert_eq!(answer["ok"], false, "{answer}");
    assert_eq!(answer["code"], "EPROTO");
    assert_eq!(bench.job(&short), job);
    bench.owned.end();
}

/// One writer per Session (ADR 0010): a stopped Session whose conversation another process has
/// open is not woken, and `attach` says why under its first line, as `respawn` does
/// (background-wake-120x40.json `scenarios.openElsewhere`). The line for a holder that is no
/// interactive Session is the reference's too, not measured (chunk-jf5bp8cv.js `Aqi`).
#[test]
fn attach_wakes_no_session_whose_conversation_another_process_has_open() {
    let recording = recorded(WAKE);
    let rows = recorded_screen(&recording, "openElsewhere", "refused", "after");
    let (mut bench, short) = Bench::idle();
    assert!(bench.piped(&["stop", &short]).status.success());
    let job = bench.job(&short);
    let session = s(&job["sessionId"]).to_owned();
    let as_it_was = || {
        assert_eq!(bench.job(&short), job);
        assert!(bench.read("daemon/roster.json")["workers"][&short].is_null());
        assert!(bench.session(&short).is_none());
    };

    // An interactive Session's registration, for which the mock's live process stands.
    let held = (bench.term.profile).join(format!("sessions/{}.json", bench.mock.pid()));
    let holder = json!({
        "sessionId": session, "kind": "interactive", "cwd": bench.workspace, "startedAt": 1
    });
    fs::write(&held, holder.to_string()).unwrap();
    let capture = bench.launch(&["attach", &short], &[wait_exit("refused")]);
    let screen = capture.screen("refused");
    assert_eq!(capture.exit_code(), 1, "{}", rows_of(screen));
    for index in ["0", "1"] {
        assert_eq!(
            row(screen, index.parse().unwrap()),
            s(&rows[index]).replace("{short}", &short)
        );
    }
    as_it_was();
    fs::remove_file(held).unwrap();

    // A writer's lock alone, as a print run holds it, for which this test's process stands.
    let own = std::process::id();
    let owner = json!({"pid": own, "started": processes::started(own), "nonce": "another"});
    let lock = (bench.journal(&session).unwrap().0).with_extension("lock");
    fs::write(&lock, owner.to_string()).unwrap();
    let wake = json!({"op": "wake", "short": short, "cols": 120, "rows": 40});
    let answer = bench.control(wake);
    assert_eq!(answer["code"], "ETAKEN", "{answer}");
    assert_eq!(
        answer["error"],
        "This conversation is already open in another running Ryuzi session — use that one, or close it and try again"
    );
    as_it_was();
    fs::remove_file(lock).unwrap();

    // Once nobody holds it, it is woken.
    bench.attached(&short, "READY_FOR_ATTACH");
    bench.owned.record();
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}

/// The recorded screen `label` of the terminal `capture` in the scenario `name` of
/// background-wake-120x40.json.
pub(super) fn recorded_screen<'a>(
    recording: &'a Value,
    name: &str,
    capture: &str,
    label: &str,
) -> &'a Value {
    let steps = recording["scenarios"][name]["steps"].as_array().unwrap();
    let step = (steps.iter()).find(|step| step["capture"] == capture && step["label"] == label);
    &step.unwrap_or_else(|| panic!("{name}: no {label} in {capture}"))["rows"]
}

/// A Session that went on with /clear is woken and restarted in the conversation it was in, with
/// no request (background-wake-120x40.json `scenarios.clear`). Its job keeps its own Session id.
#[test]
fn a_session_wakes_and_restarts_in_the_conversation_clear_began() {
    let recording = recorded(WAKE);
    let rows = recorded_screen(&recording, "clear", "wake", "attached");
    let (mut bench, short, second) = Bench::cleared();
    assert!(bench.piped(&["stop", &short]).status.success());
    let stopped = bench.job(&short);
    assert_eq!(stopped["resumeSessionId"], second.as_str());

    let screen = bench.attached(&short, "SECOND_DONE");
    let shown: Vec<_> = [6, 8, 10]
        .map(|index| (index, s(&rows[index.to_string()]).to_owned()))
        .to_vec();
    assert_rows(&screen, &shown, &rows_of(&screen));
    assert!(!rows_of(&screen).contains("FIRST_"), "{}", rows_of(&screen));
    let resumes = |bench: &Bench, record: &Value| {
        assert_eq!(record["sessionId"], second.as_str());
        let worker = &bench.read("daemon/roster.json")["workers"][&short];
        assert_eq!(worker["dispatch"]["launch"]["sessionId"], second.as_str());
        let job = bench.job(&short);
        for member in ["sessionId", "resumeSessionId"] {
            assert_eq!(job[member], stopped[member]);
        }
    };
    let woken = bench.status(&short, "idle");
    resumes(&bench, &woken);

    assert!(bench.piped(&["respawn", &short]).status.success());
    let restarted = bench.restarted(&short, &woken);
    resumes(&bench, &restarted);
    assert_eq!(main_requests(&bench.mock).len(), 2);
    bench.owned.end();
}

/// `/resume` alone leaves the job with the conversation it named, which a wake opens; once a Turn
/// ended in the other conversation, the job names that one and a wake, a respawn and a crash
/// restart open it (background-wake-120x40.json `scenarios.resumeAlone` and `resumeAndATurn`).
#[test]
fn a_session_wakes_in_a_resumed_conversation_once_a_turn_ended_there() {
    const OTHER: &str = "75000000-1111-4222-8333-000000000075";
    let mut bench = Bench::replying(&["OTHER_DONE", "FIRST_DONE", "SECOND_DONE"]);
    let seed = bench.piped(&["-p", "--session-id", OTHER, "OTHER_PROMPT"]);
    assert!(seed.status.success());
    let short = bench.bg("FIRST_PROMPT");
    bench.status(&short, "idle");
    let session = bench.job(&short)["sessionId"].clone();
    let resume = format!("/resume {OTHER}");
    let steps = |rest: Vec<Step>| {
        let mut steps = vec![
            shell::wait_for("first", "FIRST_DONE"),
            text("resume-type", &resume),
            keys("resume-enter", &["Enter"]),
            shell::wait_for("resumed", "OTHER_DONE"),
        ];
        steps.extend(rest);
        steps.extend([keys("detach", &["Ctrl+Z"]), wait_exit("detached")]);
        steps
    };

    bench.launch(&["attach", &short], &steps(vec![]));
    assert_eq!(bench.session(&short).unwrap()["sessionId"], OTHER);
    assert_eq!(bench.job(&short)["resumeSessionId"], session);
    assert!(bench.piped(&["stop", &short]).status.success());

    // The wake is back in the first conversation, or the first wait fails.
    let turn = vec![
        text("second-type", "SECOND_PROMPT"),
        keys("second-enter", &["Enter"]),
        shell::wait_for("second", "SECOND_DONE"),
    ];
    bench.launch(&["attach", &short], &steps(turn));
    bench.owned.record();
    wait_for(Duration::from_secs(10), "the job to name it", || {
        (bench.job(&short)["resumeSessionId"] == OTHER).then_some(())
    });
    assert!(bench.piped(&["stop", &short]).status.success());

    let shown = rows_of(&bench.attached(&short, "SECOND_DONE"));
    assert!(shown.contains("❯ OTHER_PROMPT"), "{shown}");
    let woken = bench.status(&short, "idle");
    assert_eq!(woken["sessionId"], OTHER);
    assert!(bench.piped(&["respawn", &short]).status.success());
    let respawned = bench.restarted(&short, &woken);
    assert_eq!(respawned["sessionId"], OTHER);
    crash(&bench, &short);
    assert_eq!(bench.restarted(&short, &respawned)["sessionId"], OTHER);
    assert_eq!(bench.job(&short)["sessionId"], session);
    assert_eq!(main_requests(&bench.mock).len(), 3);
    bench.owned.end();
}

/// Only the Session's own process may say which conversation it went on to: another id beside its
/// mark, or that conversation without the mark, wakes and restarts nothing. Nor does the right one
/// once its journal is gone, where the reference starts an empty conversation under its id
/// (chunk-jf5bp8cv.js `Aqi`, not measured).
#[test]
fn a_conversation_the_session_did_not_write_itself_is_refused() {
    let (bench, short, second) = Bench::cleared();
    assert!(bench.piped(&["stop", &short]).status.success());
    let written = bench.job(&short);
    assert_eq!(written["resumeSessionId"], second.as_str());
    let mut another = written.clone();
    another["resumeSessionId"] = "75000000-1111-4222-8333-000000000075".into();
    let mut unmarked = written.clone();
    (unmarked.as_object_mut().unwrap()).retain(|key, _| key != "resumeSeal");
    for job in [another, unmarked] {
        bench.overwrite(&short, &job);
        let answer = bench.control(json!({"op":"wake","short":short,"cols":120,"rows":40}));
        assert_eq!(answer["code"], "EPROTO", "{answer}");
        let run = bench.piped(&["respawn", &short]);
        assert_eq!(run.status.code(), Some(1));
        assert_eq!(
            utf8(&run.stderr),
            "the job and its conversation name different Sessions\n"
        );
        assert_eq!(bench.job(&short), job);
    }
    bench.overwrite(&short, &written);
    fs::remove_file(bench.journal(&second).unwrap().0).unwrap();
    let capture = bench.launch(&["attach", &short], &[wait_exit("refused")]);
    let gone = format!("Couldn't wake {short} — No conversation found with session ID: {second}");
    assert_eq!(row(capture.screen("refused"), 1), gone);
    assert_eq!(bench.job(&short), written);
    bench.owned.end();
}

/// A permission mode the person changes in the Session is on its job at once, in place of the
/// launch's, and the next wake and a crash restart start in it (background-wake-120x40.json
/// `scenarios.mode` and `launchedMode`, whose cycle starts from the auto mode Ryuzi does not have,
/// ADR 0025).
#[test]
fn a_mode_changed_in_the_session_is_the_one_it_wakes_in() {
    let recording = recorded(WAKE);
    let steps = (recording["scenarios"]["mode"]["steps"].as_array()).unwrap();
    let cycled = steps.iter().find(|step| step["at"] == "cycled").unwrap();
    let recorded_flags = words(&cycled["job"]["respawnFlags"]);
    let mut bench = Bench::replying(&["FIRST_DONE"]);
    let run = bench.piped(&["--bg", "--permission-mode", "default", "FIRST_PROMPT"]);
    let short = short_of(&utf8(&run.stdout));
    bench.status(&short, "idle");
    // Attaches, checks the mode the Session starts in and changes it with Shift+Tab.
    let changes = |bench: &Bench, before: &str, after: &str, flags: &[&str]| {
        let mut checked = false;
        bench.term.launch_observed(
            &["attach", &short],
            &bench.workspace,
            SIZE,
            &[
                shell::wait_for("reply", "FIRST_DONE"),
                shell::wait_for("before", before),
                keys("cycle", &["Shift+Tab"]),
                shell::wait_for("after", after),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &bench.extra(),
            |record| {
                if !checked && record["label"].str() == "after" {
                    checked = true;
                    wait_for(Duration::from_secs(10), "the job's mode", || {
                        let job = bench.job(&short);
                        let kept = job["respawnFlags"].as_array()?;
                        (kept.iter().map(s).collect::<Vec<_>>() == flags).then_some(())
                    });
                }
            },
        );
        assert!(checked);
        assert!(bench.piped(&["stop", &short]).status.success());
    };
    let accept = ["--permission-mode", "acceptEdits"];
    assert_eq!(recorded_flags[recorded_flags.len() - 2..], accept);
    changes(&bench, "manual mode on", "accept edits on", &accept);
    let plan = ["--permission-mode", "plan"];
    changes(&bench, "accept edits on", "plan mode on", &plan);

    let screen = bench.attached(&short, "plan mode on");
    assert!(rows_of(&screen).contains("❯ FIRST_PROMPT"));
    let woken = bench.status(&short, "idle");
    crash(&bench, &short);
    bench.restarted(&short, &woken);
    let screen = bench.attached(&short, "plan mode on");
    assert!(rows_of(&screen).contains("❯ FIRST_PROMPT"));
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}

/// A mode changed before the first prompt is kept too: a wake and a respawn of a Session without
/// a conversation start in it.
#[test]
fn a_mode_changed_before_the_first_prompt_is_kept() {
    let mut bench = Bench::replying(&[]);
    let run = bench.piped(&["--bg", "--permission-mode", "plan"]);
    let short = short_of(&utf8(&run.stdout));
    let first = bench.status(&short, "idle");
    bench.launch(
        &["attach", &short],
        &[
            shell::wait_for("before", "plan mode on"),
            keys("cycle", &["Shift+Tab"]),
            shell::wait_for("after", "manual mode on"),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
    );
    assert!(bench.piped(&["respawn", &short]).status.success());
    let respawned = bench.restarted(&short, &first);
    bench.attached(&short, "manual mode on");
    assert!(bench.piped(&["stop", &short]).status.success());
    bench.attached(&short, "manual mode on");
    bench.restarted(&short, &respawned);
    bench.owned.end();
}

/// While the service runs a Session without a conversation, only the Session's own process may
/// change the mode it starts again in: one that something else wrote on the job is not taken.
#[test]
fn a_mode_the_session_did_not_write_itself_is_not_taken() {
    let mut bench = Bench::replying(&[]);
    let run = bench.piped(&["--bg", "--permission-mode", "plan"]);
    let short = short_of(&utf8(&run.stdout));
    let first = bench.status(&short, "idle");
    let mut job = bench.job(&short);
    job["respawnFlags"] = json!(["--permission-mode", "bypassPermissions"]);
    bench.overwrite(&short, &job);
    assert!(bench.piped(&["respawn", &short]).status.success());
    bench.owned.record();
    let worker = &bench.read("daemon/roster.json")["workers"][&short];
    assert_eq!(
        worker["dispatch"]["launch"]["args"],
        json!([
            "--session-id",
            first["sessionId"],
            "--permission-mode",
            "plan"
        ])
    );
    bench.owned.end();
}

/// A Session that never had a prompt has no conversation to open: it is woken as it was launched.
/// One that a stop ended before it sent its prompt sends it then, as after `respawn`
/// (chunk-jf5bp8cv.js `Aqi`, `intent`; not measured).
#[test]
fn a_session_without_a_conversation_is_woken_as_it_was_launched() {
    let mut bench = Bench::replying(&["KEPT_DONE"]);
    let run = bench.piped(&["--bg"]);
    bench.owned.record();
    let short = short_of(&utf8(&run.stdout));
    let first = bench.status(&short, "idle");
    assert!(bench.journal(s(&first["sessionId"])).is_none());
    assert!(bench.piped(&["stop", &short]).status.success());
    let answer = bench.control(json!({"op":"wake","short":short,"cols":120,"rows":40}));
    assert_eq!(answer["ok"], true, "{answer}");
    let woken = bench.restarted(&short, &first);
    assert_eq!(woken["sessionId"], first["sessionId"]);
    let worker = &bench.read("daemon/roster.json")["workers"][&short];
    assert_eq!(worker["attempt"], 1, "{worker}");
    assert_eq!(bench.job(&short)["state"], "working");

    let id = "75000001-1111-4222-8333-000000000075";
    let (short, unsent) = (&id[..8], "KEPT_PROMPT");
    let hold = bench.term.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    let answer = bench.control(json!({"op": "dispatch", "d": {
        "proto": 1, "short": short, "sessionId": id, "cwd": bench.workspace, "prompt": unsent,
        "options": [], "createdAt": 1, "source": "shell",
    }}));
    assert_eq!(answer["ok"], true, "{answer}");
    assert!(bench.piped(&["stop", short]).status.success());
    fs::remove_file(hold).unwrap();
    assert!(bench.journal(id).is_none());
    assert!(main_requests(&bench.mock).is_empty());
    bench.attached(short, "KEPT_DONE");
    bench.owned.record();
    let turns = main_requests(&bench.mock);
    assert_eq!(turns.len(), 1, "{turns:?}");
    assert!(last_user_text(&turns[0]).contains(unsent), "{turns:?}");
    bench.owned.end();
}

/// A wake and a respawn of one stopped Session at the same moment leave it one process, which
/// alone has its journal (one writer per Session, ADR 0010), and send nothing.
#[test]
fn a_wake_and_a_respawn_at_once_leave_one_process() {
    let (mut bench, short) = Bench::idle();
    let session = s(&bench.job(&short)["sessionId"]).to_owned();
    for _ in 0..3 {
        assert!(bench.piped(&["stop", &short]).status.success());
        let ask = |op: &str| {
            let (profile, short) = (bench.term.profile.clone(), short.clone());
            let request = json!({"op": op, "short": short, "cols": 120, "rows": 40});
            thread::spawn(move || asked(&profile, request))
        };
        for answer in [ask("wake"), ask("respawn")] {
            let answer = answer.join().unwrap();
            assert_eq!(answer["ok"], true, "{answer}");
        }
        let record = bench.status(&short, "idle");
        let pid = record["pid"].as_u64();
        assert_eq!(bench.sessions(&short), [record]);
        assert_eq!(bench.journal_owner(&session), pid);
    }
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}

#[test]
fn a_failed_wake_leaves_the_stopped_job_intact() {
    let (bench, short) = Bench::idle();
    assert!(bench.piped(&["stop", &short]).status.success());
    let job = bench.job(&short);
    let pid = bench
        .term
        .profile
        .join(format!("daemon/pty-pids/{short}.pid"));
    fs::create_dir(pid).unwrap();
    let answer = bench.control(json!({"op":"wake","short":short,"cols":120,"rows":40}));
    assert_eq!(answer["code"], "EREGISTER", "{answer}");
    assert_eq!(bench.job(&short), job);
    assert!(bench.session(&short).is_none());
    bench.owned.end();
}

/// Ends the worker of `short` from outside, as a crash, and waits until the job says so.
pub(super) fn crash(bench: &Bench, short: &str) {
    let worker = &bench.read("daemon/roster.json")["workers"][short];
    let (pid, started) = (number(&worker["pid"]) as u32, number(&worker["procStart"]));
    assert!(processes::end_with(pid, started, 0xC0DE));
    wait_for(Duration::from_secs(10), "the crash", || {
        (bench.job(short)["state"] == "crashed").then_some(())
    });
}

/// A Client that attaches while a crashed Session waits for its next worker is told that the
/// Session is starting, and stays: the resumed Session draws its screen over that. From the
/// reference's source, not measured (chunk-1wrt1neb.js, the attach notice; ticket
/// f12-background-and-delegated-work/64).
#[test]
fn attaching_during_a_restart_says_that_the_session_is_starting() {
    let (mut bench, short) = Bench::idle();
    // The replacement is held before it runs until the notice was seen.
    let hold = bench.term.profile.join(format!("hold-{short}"));
    fs::write(&hold, "").unwrap();
    crash(&bench, &short);
    let capture = bench.term.launch_observed(
        &["attach", &short],
        &bench.workspace,
        SIZE,
        &[
            shell::wait_for("starting", "Session is starting"),
            shell::wait_for_within("resumed", "READY_FOR_ATTACH", 60_000),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
        &bench.extra(),
        |record| {
            if record["label"].str() == "starting" {
                let _ = fs::remove_file(&hold);
            }
        },
    );
    bench.owned.record();
    assert_eq!(capture.exit_code(), 0);
    let starting = capture.screen("starting");
    let notice = "  Session is starting · Ctrl+Z to detach";
    assert_rows(
        starting,
        &[(0, String::new()), (1, notice.into()), (2, String::new())],
        &format!("starting\n{}", rows_of(starting)),
    );
    let resumed = capture.screen("resumed");
    assert_rows(
        resumed,
        &[
            header(),
            (6, "❯ ATTACH_TEST".into()),
            (36, rule()),
            (37, composer("")),
            (38, rule()),
        ],
        &format!("resumed\n{}", rows_of(resumed)),
    );
    assert_given_back(capture.screen("detached"), "detached");
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}

/// A crashed Session whose Workspace is gone is given up. Its attached Client leaves with the
/// reason, and `attach` then tells the reason and wakes nothing. From the reference's source, not
/// measured (chunk-dmyq58fg.js `settleCwdGone`; chunk-06334fgv.js, the failed job of `attach`;
/// ticket f12-background-and-delegated-work/64).
#[test]
fn a_session_that_cannot_be_restarted_tells_attach_why() {
    let (bench, short) = Bench::idle();
    let elsewhere = bench.term.dir("elsewhere");
    let why = format!(
        "working directory no longer exists or is not accessible: {}",
        bench.workspace.display()
    );
    // A message longer than a row goes on in the next one.
    let message =
        |screen: &Json| -> String { (0..SIZE.1).map(|index| row(screen, index)).collect() };
    let mut crashed = false;
    let capture = bench.term.launch_observed(
        &["attach", &short],
        &elsewhere,
        SIZE,
        &[
            shell::wait_for("attached", "READY_FOR_ATTACH"),
            shell::wait_exit_within("gone", 60_000),
        ],
        &bench.extra(),
        |record| {
            if !crashed && record["label"].str() == "attached" {
                crashed = true;
                crash(&bench, &short);
                wait_for(Duration::from_secs(5), "the Workspace to move", || {
                    fs::rename(&bench.workspace, bench.workspace.with_file_name("moved")).ok()
                });
            }
        },
    );
    let gone = capture.screen("gone");
    assert_given_back(gone, "given up");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(
        message(gone),
        format!("Session {short} has exited ({why}).")
    );
    let job = bench.job(&short);
    assert_eq!((s(&job["state"]), s(&job["detail"])), ("failed", &why[..]));

    // It was the only Session, so the service now leaves, and a command that arrives while it
    // does is told that it is unavailable. `attach` after it starts another.
    wait_for(Duration::from_secs(20), "the service's idle exit", || {
        (!bench.term.profile.join("daemon.lock").exists()).then_some(())
    });
    let again = bench.term.launch_with(
        &["attach", &short],
        &elsewhere,
        SIZE,
        &[wait_exit("refused")],
        &bench.extra(),
    );
    assert_eq!(again.exit_code(), 1);
    assert_eq!(
        message(again.screen("refused")),
        format!("Session {short} can't start — {why}")
    );
    assert_eq!(bench.job(&short), job);
    bench.owned.end();
}

/// A Session given up because its Workspace was no longer trusted is woken by `attach` once the
/// Workspace is trusted again. From the reference's source, not measured (chunk-06334fgv.js,
/// where the failed job of a folder that needs its own trust is no reason to refuse).
#[test]
fn a_session_given_up_without_trust_is_woken_once_its_workspace_is_trusted() {
    let (mut bench, short) = Bench::idle();
    let file = bench.term.profile.join(".ryuzi.json");
    let trust = |trusted: bool| {
        let mut state: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for project in state["projects"].as_object_mut().unwrap().values_mut() {
            project["hasTrustDialogAccepted"] = trusted.into();
        }
        fs::write(&file, state.to_string()).unwrap();
    };
    crash(&bench, &short);
    trust(false);
    wait_for(Duration::from_secs(40), "the Session given up", || {
        (bench.job(&short)["state"] == "failed").then_some(())
    });
    assert_eq!(bench.job(&short)["detail"], "the Workspace is not trusted");
    trust(true);
    let capture = bench.launch(
        &["attach", &short],
        &[
            shell::wait_for_within("woken", "READY_FOR_ATTACH", 60_000),
            keys("detach", &["Ctrl+Z"]),
            wait_exit("detached"),
        ],
    );
    bench.owned.record();
    assert_eq!(capture.exit_code(), 0);
    assert_given_back(capture.screen("detached"), "detached");
    assert_eq!(bench.job(&short)["state"], "working");
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}

/// Pause A before its first resize. After B takes over, neither A's size nor its queued
/// keys may reach the Session. B's keys must arrive once.
#[test]
fn a_replaced_client_cannot_overwrite_its_successors_size_or_draft() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let short = short_of(&probe.bg(&["--bg"], &mock).stdout);
    registered(&probe, &short);
    owned.record();
    let original = settled_output(&probe, &short);
    let hold = probe.profile.join("hold-attach-1");
    fs::write(&hold, "").unwrap();
    let attach = |cols| {
        let (answer, pipe) =
            probe.control_open(json!({"op":"attach","short":short,"cols":cols,"rows":40}));
        assert_eq!(answer["ok"], true, "{answer}");
        pipe
    };
    let mut a = attach(150);
    let mut b = attach(120);
    wait_for(Duration::from_secs(20), "B's screen", || {
        let now = probe.screen_output(&short);
        (longest_rule(&text_of(&now[original.len()..])) == 120).then_some(())
    });
    a.write_all(b"i\x03\0\0\0OLD").unwrap();
    fs::remove_file(hold).unwrap();
    wait_for(Duration::from_secs(20), "A past the resize", || {
        let log = fs::read_to_string(probe.profile.join("daemon.log")).ok()?;
        log.contains("attached (client 1)").then_some(())
    });
    b.write_all(b"i\x03\0\0\0NEW").unwrap();
    wait_for(Duration::from_secs(20), "B's draft", || {
        text_of(&probe.screen_output(&short))
            .contains("NEW")
            .then_some(())
    });
    let output = text_of(&settled_output(&probe, &short)[original.len()..]);
    assert!(!output.contains("OLD"));
    assert_eq!(longest_rule(&output), 120);
    assert_eq!(output.matches("NEW").count(), 1);
    drop((a, b));
    owned.end();
}

/// The Session's screen has true colours (logs-piped.json), and an attached Client draws them only
/// in a terminal that takes colours: the reference's Client sends its colour level and the Session
/// keeps to it (chunk-yw9syv6a.js `colorLevel`, chunk-gsedmfsp.js `clampForAttacher`).
#[test]
fn an_attached_client_draws_colours_only_in_a_terminal_that_takes_them() {
    let (bench, short) = Bench::idle();
    let steps = [
        shell::wait_for("attached", "READY_FOR_ATTACH"),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ];
    let args = ["attach", short.as_str()];
    let coloured = |capture: &Capture| -> Vec<String> {
        assert_eq!(capture.exit_code(), 0);
        let styles = capture.screen("attached")["styles"].array();
        let styles = styles.iter().map(|run| run[3].str().to_owned());
        styles
            .filter(|style| style.contains("fg=") || style.contains("bg="))
            .collect()
    };
    let plain = bench.launch(&args, &steps);
    assert_eq!(coloured(&plain), Vec::<String>::new(), "under NO_COLOR");
    // The attributes stay: the draft's caret is an inverse cell.
    let screen = plain.screen("attached");
    assert!((screen["styles"].array().iter())
        .any(|run| run[0].integer() == 37 && run[3].str().contains("inverse")));
    let coloured = coloured(&bench.term.launch_coloured(
        &args,
        &bench.workspace,
        SIZE,
        &steps,
        &bench.extra(),
    ));
    assert!(
        coloured.iter().any(|style| style.contains("fg=#")),
        "{coloured:?}"
    );
    bench.owned.end();
}

/// The bytes the Client writes when it detaches, then the console host's repaint of the empty
/// main screen (attach-120x40.json `launches[0].steps[5].output`), after the modes block when
/// `resent` says so (either when it is `None`). A repaint of the Session's screen that began just
/// before the key may come inside them, before the cursor is shown, and is not compared; nor is
/// the console host's move of the cursor there.
fn assert_detach_bytes(output: &[u8], resent: Option<bool>, context: &str) {
    let output = utf8(output);
    let rest = match (resent, output.strip_prefix(RESEND)) {
        (Some(true) | None, Some(rest)) => rest,
        (Some(false) | None, None) => output.as_str(),
        (Some(true), None) => panic!("{context}: no modes block first: {output:?}"),
        (Some(false), Some(_)) => panic!("{context}: a modes block: {output:?}"),
    };
    let off =
        "\x1b[?2026l\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?2031l\x1b[?2004l\x1b[<u";
    let rest = rest
        .strip_prefix(off)
        .unwrap_or_else(|| panic!("{context}: the modes are not turned off first: {rest:?}"));
    let shown = "\x1b[?25h\x1b[?1049l\x1b[>4m";
    let at = rest
        .find(shown)
        .unwrap_or_else(|| panic!("{context}: the alternate buffer is not left: {rest:?}"));
    let clear = format!(
        "\x1b[?25l\x1b[H{}\x1b[K\x1b[H\x1b[?25h",
        "\x1b[K\r\n".repeat(39)
    );
    let after = &rest[at + shown.len()..];
    assert!(
        after.starts_with(&clear),
        "{context}: the main screen is not cleared: {after:?}"
    );
    // Only the console host's own resets may follow, once the console closes.
    let left = &after[clear.len()..];
    assert!(
        left.is_empty() || left == "\x1b[?9001l\x1b[?1004l",
        "{context}: more output after the detach: {left:?}"
    );
}

/// Whether the Client must have written the modes block before the input of step `label`, by the
/// gap since its previous input `before` (or its first output): `None` within half a second of
/// the 5000 ms bound, which the recordings do not settle.
fn resend_expected(capture: &Capture, label: &str, before: i64) -> Option<bool> {
    let at = *capture.input_times(label).first().unwrap();
    let gap = at - before;
    match gap {
        gap if gap > 5_500 => Some(true),
        gap if gap < 4_500 => Some(false),
        _ => None,
    }
}

/// Checks that the output right after the input of step `label` starts with the modes block, or
/// does not, as `expected` says.
fn assert_resend(capture: &Capture, label: &str, expected: Option<bool>) {
    let output = utf8(capture.output_after(label));
    match expected {
        Some(true) => assert!(
            output.starts_with(RESEND),
            "{label}: no modes block before the input: {:?}",
            &output[..output.len().min(200)]
        ),
        Some(false) => assert!(!output.starts_with(RESEND), "{label}: a modes block"),
        None => {}
    }
}

/// attach-120x40.json `launches[0..2]`: attached during a held Turn, the Session's own screen in
/// the alternate buffer at the Client's 120x40 with its modes, the next prompt a Turn of the same
/// Session, Ctrl+Z giving the terminal back with exit 0 and the Session running; a later Turn
/// finishing after its Client's console closed; and a stopped Session woken by attach with its
/// conversation, a new process and no request (`modeResend`, `footer` with ADR 0025's mode).
#[test]
fn attach_follows_a_held_turn_detaches_and_wakes_a_stopped_session() {
    let fixture = recorded(ATTACH);
    let mut bench = Bench::new(&[
        "--manual-ticks",
        "--target-model",
        MAIN_MODEL,
        "--reply",
        "ok",
        "--respond",
        "reply:Hello from the mock.",
        "--respond",
        "reply:Second reply from the mock.",
        "--respond",
        "reply:Third reply from the mock.",
    ]);
    let short = bench.bg("Say hello.");
    let busy = bench.status(&short, "busy");
    let session = busy["sessionId"].as_str().unwrap().to_owned();

    // Launch 1: attach while the first Turn is held, then a second Turn typed into it. The keys
    // travel through the service and back, so the draft's screen is taken once it shows.
    let draft = [
        (36, rule()),
        (37, composer("Second prompt.")),
        (38, rule()),
        (39, DRAFT_FOOTER.into()),
    ];
    let [typed, drafted] = shell::drawn_rows(text("second", "Second prompt."), &draft, SIZE.1);
    let steps = [
        shell::wait_for("attached", "Say hello."),
        sleep("held", 1500),
        bench.tick("release-1", 9),
        shell::wait_for("replied", "Hello from the mock."),
        sleep("idle", 1500),
        typed,
        drafted,
        quick(keys("enter", &["Enter"])),
        sleep("sent", 2500),
        bench.tick("release-2", 10),
        shell::wait_for("replied-2", "Second reply from the mock."),
        sleep("idle-2", 1500),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ];
    let capture = bench.launch(&["attach", &short], &steps);
    let launch = &fixture["launches"][0]["steps"];
    assert_eq!(capture.exit_code(), n(&launch[5]["exitCode"]));
    let held = capture.screen("held");
    assert_eq!(held["buffer"].str(), "alternate", "{}", rows_of(held));
    shell::assert_shell_modes(held, true, "held");
    assert!(
        held["title"].str().ends_with(PRODUCT),
        "{:?}",
        held["title"].str()
    );
    assert!(
        (33..=34).any(|index| spinner(&row(held, index))),
        "held\n{}",
        rows_of(held)
    );
    assert_rows(
        held,
        &[
            header(),
            (6, "❯ Say hello.".into()),
            (36, rule()),
            (37, composer("")),
            (38, rule()),
            (39, BUSY_FOOTER.into()),
        ],
        &format!("held\n{}", rows_of(held)),
    );
    let idle = capture.screen("idle");
    assert_rows(
        idle,
        &[
            (8, "● Hello from the mock.".into()),
            (10, "{done}".into()),
            (36, rule()),
            (37, composer("")),
            (39, IDLE_FOOTER.into()),
        ],
        &format!("idle\n{}", rows_of(idle)),
    );
    let typed = capture.screen("second");
    assert_rows(typed, &draft, &format!("second\n{}", rows_of(typed)));
    let sent = capture.screen("sent");
    assert_rows(
        sent,
        &[
            (12, "❯ Second prompt.".into()),
            (37, composer("")),
            (39, BUSY_FOOTER.into()),
        ],
        &format!("sent\n{}", rows_of(sent)),
    );
    assert!(
        (33..=34).any(|index| spinner(&row(sent, index))),
        "sent\n{}",
        rows_of(sent)
    );
    let idle = capture.screen("idle-2");
    assert_rows(
        idle,
        &[
            (14, "● Second reply from the mock.".into()),
            (16, "{done}".into()),
            (39, IDLE_FOOTER.into()),
        ],
        &format!("idle-2\n{}", rows_of(idle)),
    );
    let detached = capture.screen("detached");
    assert_given_back(detached, "detached");
    for index in 0..SIZE.1 {
        assert_eq!(row(detached, index), "", "detached: row {index}");
    }
    // modeResend: the block before an input more than 5 s after the previous one, or after the
    // Client's start for its first input; none before the Enter that follows the text at once.
    let first_output = capture.output_times()[0];
    let text_at = *capture.input_times("second input").first().unwrap();
    let enter_at = *capture.input_times("enter").first().unwrap();
    assert_resend(
        &capture,
        "second input",
        resend_expected(&capture, "second input", first_output),
    );
    assert_resend(
        &capture,
        "enter",
        resend_expected(&capture, "enter", text_at),
    );
    let resent = resend_expected(&capture, "detach", enter_at);
    assert_detach_bytes(capture.output_after("detach"), resent, "detach");

    // The typed prompt was a Turn of the background Session, and it still runs.
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert_eq!(last_user_text(&requests[1]), "Second prompt.");
    let idle = bench.status(&short, "idle");
    assert_eq!(idle["pid"], busy["pid"], "the Session's process changed");
    let listed = bench.agents();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["id"], short.as_str());
    assert_eq!(listed[0]["pid"], busy["pid"]);
    assert_eq!(listed[0]["status"], "idle");
    assert_eq!(listed[0]["state"], "working");
    assert_eq!(bench.journal_owner(&session), busy["pid"].as_u64());

    // Launch 2: attach again, start a third Turn, and close the console while it is held. The
    // pause makes the first input come more than 5 s after the Client set up, so the modes block
    // must come first (modeResend.rule).
    let steps = [
        shell::wait_for("attached", "Second reply from the mock."),
        sleep("pause", 6000),
        text("third", "Third prompt."),
        quick(keys("enter", &["Enter"])),
        sleep("sent", 3000),
        close_console("closed"),
        wait_exit("gone"),
    ];
    let capture = bench.launch(&["attach", &short], &steps);
    let launch = &fixture["launches"][1]["steps"];
    assert_eq!(
        capture.exit_code(),
        3_221_225_786,
        "{}",
        launch[2]["exitCode"]
    );
    let attached = capture.screen("attached");
    shell::assert_shell_modes(attached, true, "attached again");
    assert_rows(
        attached,
        &[
            (6, "❯ Say hello.".into()),
            (8, "● Hello from the mock.".into()),
            (10, "{done}".into()),
            (12, "❯ Second prompt.".into()),
            (14, "● Second reply from the mock.".into()),
            (16, "{done}".into()),
            (36, rule()),
            (37, composer("")),
            (39, IDLE_FOOTER.into()),
        ],
        &format!("attached again\n{}", rows_of(attached)),
    );
    let sent = capture.screen("sent");
    assert_rows(
        sent,
        &[(18, "❯ Third prompt.".into()), (39, BUSY_FOOTER.into())],
        &format!("third\n{}", rows_of(sent)),
    );
    assert_resend(&capture, "third", Some(true));
    // The Turn runs on with no Client attached, and finishes once its reply is released.
    wait_for(Duration::from_secs(20), "the third request", || {
        (main_requests(&bench.mock).len() == 3).then_some(())
    });
    let still = bench.status(&short, "busy");
    assert_eq!(still["pid"], busy["pid"]);
    let listed = bench.agents();
    assert_eq!(
        (listed[0]["status"].as_str(), listed[0]["state"].as_str()),
        (Some("busy"), Some("working"))
    );
    bench.mock.tick(10);
    bench.status(&short, "idle");
    let screen = wait_for(Duration::from_secs(20), "the third reply drawn", || {
        let text = text_of(&bench.console(&short));
        text.contains("Third reply from the mock.").then_some(text)
    });
    // The Session's terminal kept the attached size: every rule drawn since the second attach's
    // repaint spans 120 columns.
    let tail = &screen[screen.rfind("Second reply from the mock.").unwrap()..];
    assert_eq!(longest_rule(tail), SIZE.0, "{tail:?}");

    // Launch 3: once stopped, attach wakes the Session with its conversation and no request.
    let run = bench.piped(&["stop", &short]);
    assert_eq!(utf8(&run.stdout), format!("stopped {short}\n"));
    let (before, _) = bench.journal(&session).unwrap();
    let history = fs::read_to_string(&before).unwrap();
    let requests = main_requests(&bench.mock).len();
    let steps = [
        shell::wait_for("woken", "Third reply from the mock."),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ];
    let capture = bench.launch(&["attach", &short], &steps);
    bench.owned.record();
    let launch = &fixture["launches"][2]["steps"];
    assert_eq!(capture.exit_code(), n(&launch[1]["exitCode"]));
    let woken = capture.screen("woken");
    assert_eq!(woken["buffer"].str(), "alternate");
    let shown = rows_of(woken);
    for line in [
        "❯ Say hello.",
        "● Hello from the mock.",
        "❯ Second prompt.",
        "● Second reply from the mock.",
        "❯ Third prompt.",
        "● Third reply from the mock.",
    ] {
        assert!(shown.contains(line), "{line} in\n{shown}");
    }
    assert_rows(
        woken,
        &[(36, rule()), (37, composer(""))],
        &format!("woken\n{shown}"),
    );
    let detached = capture.screen("detached");
    assert_given_back(detached, "woken, detached");
    let waking = s(&launch[1]["rows"]["0"]).replace("{short}", &short);
    assert_eq!(row(detached, 0), waking);
    let woke = bench.status(&short, "idle");
    assert_ne!(
        woke["pid"], busy["pid"],
        "the Session was not started again"
    );
    assert_eq!(woke["sessionId"], session.as_str());
    let listed = bench.agents();
    assert_eq!(listed[0]["pid"], woke["pid"]);
    assert_eq!(
        (listed[0]["status"].as_str(), listed[0]["state"].as_str()),
        (Some("idle"), Some("working"))
    );
    let (_, after) = bench.journal(&session).unwrap();
    assert!(after.starts_with(&history), "the journal's history changed");
    assert_eq!(bench.journal_owner(&session), woke["pid"].as_u64());
    assert_eq!(main_requests(&bench.mock).len(), requests, "the wake asked");
    bench.owned.record();
    let Bench { owned, .. } = bench;
    owned.end();
}

/// AC1's name lookup (chunk-06334fgv.js `Fe` and `WLo`, logs-piped.json `expected.byName`,
/// `wordOfThePrompt` and `twoWords`): a name the Session does not have yet matches nothing, a word
/// of its task text lists it, and a word of its name, seeded as a label request
/// writes it, opens it with the Session's id and name on stderr before the alternate buffer.
#[test]
fn attach_finds_a_session_by_a_word_of_its_name() {
    let logs = recorded(LOGS);
    let by_name = &logs["expected"]["byName"];
    let mut bench = Bench::new(&[
        "--target-model",
        MAIN_MODEL,
        "--reply",
        "ok",
        "--respond",
        "reply:Hello from the mock.",
    ]);
    let short = bench.bg("Say hello.");
    bench.status(&short, "idle");
    let ryuzi_text = |value: &Value| ryuzi(value).replace("{short}", &short);
    let refused = |args: &[&str], stderr: String| {
        let run = bench.piped(args);
        assert_eq!(utf8(&run.stderr), stderr, "{args:?}");
        assert_eq!(
            (run.status.code(), utf8(&run.stdout)),
            (Some(1), String::new())
        );
    };
    let mut greeting = by_name["argv"].clone();
    greeting[0] = "attach".into();
    let greeting: Vec<&str> = words(&greeting);
    refused(&greeting, ryuzi_text(&by_name["duringTurn"]["stderrUtf8"]));
    let word = &logs["expected"]["wordOfThePrompt"];
    refused(
        &["attach", "hello"],
        ryuzi_text(&word["beforeLabel"]["stderrUtf8"]),
    );
    refused(
        &["attach", "probe", "greeting"],
        ryuzi_text(&logs["expected"]["twoWords"]["stderrUtf8"]),
    );

    bench.seed_name(&short, "c12 probe greeting");
    refused(
        &["attach", "hello"],
        ryuzi_text(&word["afterLabel"]["stderrUtf8"]),
    );
    let steps = [
        shell::wait_for("attached", "Hello from the mock."),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ];
    let capture = bench.launch(&greeting, &steps);
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(capture.screen("attached")["buffer"].str(), "alternate");
    let detached = capture.screen("detached");
    let line = ryuzi_text(&by_name["afterTurn"]["stderrUtf8"]);
    assert_eq!(row(detached, 0), line.trim_end());
    assert_eq!(row(detached, 1), "");
    let Bench { owned, .. } = bench;
    owned.end();
}

/// AC2 at AS4 against attach-120x40.json `negativePaths[0]` and `[1]`: an id no job has, and no
/// id at all, refuse with the recorded words and exit 1 before anything starts.
#[test]
fn attach_refuses_an_unknown_id_and_a_missing_one() {
    let fixture = recorded(ATTACH);
    let probe = Probe::new();
    let mock = probe.mock();
    for case in &fixture["negativePaths"].as_array().unwrap()[..2] {
        let run = probe.bg(&words(&case["argv"]), &mock);
        assert_eq!(run.stderr, ryuzi(&case["stderrUtf8"]), "{}", case["argv"]);
        assert_eq!(run.stdout, case["stdoutUtf8"].as_str().unwrap());
        assert_eq!(
            run.status.code(),
            case["exitCode"].as_i64().map(|c| c as i32)
        );
    }
    assert!(!probe.exists("daemon.lock"), "a service was started");
    assert!(mock.finish().is_empty());
}

/// The request count and the journal's size, line count and time at a checkpoint
/// (attach-failed-and-draft-120x40.json `expected.checkpoints`).
fn checkpoint(bench: &Bench, session: &str) -> (usize, u64, usize, std::time::SystemTime) {
    let (path, text) = bench.journal(session).unwrap();
    let meta = fs::metadata(path).unwrap();
    let requests = bench.mock.log();
    let requests = requests
        .iter()
        .filter(|record| record["type"].str() == "request")
        .count();
    (
        requests,
        meta.len(),
        text.lines().count(),
        meta.modified().unwrap(),
    )
}

/// AC3 against attach-failed-and-draft-120x40.json `launches[0].steps` and
/// `expected.checkpoints`: a missing id fails on a console and piped; a draft typed into the
/// attached Session survives Ctrl+Z and a second Client, and no request, journal record or file
/// write follows at any of the five checkpoints.
#[test]
fn a_draft_survives_a_detach_and_a_reattach_without_a_request() {
    let fixture = recorded(DRAFT);
    let attach = recorded(ATTACH);
    let steps = &fixture["launches"][0]["steps"];
    let mut bench = Bench::new(&[
        "--target-model",
        MAIN_MODEL,
        "--reply",
        "ok",
        "--respond",
        "reply:ATTACH_IDLE",
    ]);
    let short = bench.bg("ATTACH_CONTROL");
    let idle = bench.status(&short, "idle");
    let session = idle["sessionId"].as_str().unwrap().to_owned();
    wait_for(Duration::from_secs(20), "the reply in the journal", || {
        let (_, text) = bench.journal(&session)?;
        text.contains("ATTACH_IDLE").then_some(())
    });
    thread::sleep(Duration::from_secs(1));
    let mut checkpoints = vec![checkpoint(&bench, &session)];

    let missing = words(&steps[0]["argv"]);
    let message = ryuzi(&attach["negativePaths"][0]["stderrUtf8"]).replace("abc12345", missing[1]);
    let capture = bench.launch(&missing, &[wait_exit("missing")]);
    assert_eq!(capture.exit_code(), n(&steps[0]["exit"]["code"]));
    assert_eq!(row(capture.screen("missing"), 0), message.trim_end());
    checkpoints.push(checkpoint(&bench, &session));
    let run = bench.piped(&missing);
    assert_eq!(utf8(&run.stderr), message);
    // The recorded length, less one for the shorter command name (ADR 0003).
    assert_eq!(run.stderr.len() as i64, n(&steps[1]["stderrLen"]) - 1);
    assert_eq!((run.status.code(), run.stdout.len()), (Some(1), 0));
    checkpoints.push(checkpoint(&bench, &session));

    let first = [
        shell::wait_for("real-attached", "ATTACH_IDLE"),
        sleep("settled", 1000),
        text("draft", "ATTACH_DRAFT"),
        sleep("before-detach", 1000),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("after-detach"),
    ];
    let capture = bench.launch(&["attach", &short], &first);
    assert_eq!(capture.exit_code(), 0);
    let attached = capture.screen("settled");
    let expected: Vec<(usize, String)> = (steps[2]["rows"].as_object().unwrap().iter())
        .map(|(index, text)| (index.parse().unwrap(), s(text).to_owned()))
        .map(|(index, text)| match text.starts_with("✻ ") {
            true => (index, "{done}".to_owned()),
            false => (index, text),
        })
        .collect();
    assert_rows(
        attached,
        &expected,
        &format!("attached\n{}", rows_of(attached)),
    );
    let drafted = capture.screen("before-detach");
    assert_rows(
        drafted,
        &[(37, composer("ATTACH_DRAFT")), (39, DRAFT_FOOTER.into())],
        &format!("draft\n{}", rows_of(drafted)),
    );
    assert_eq!(capture.screen("after-detach")["buffer"].str(), "main");
    checkpoints.push(checkpoint(&bench, &session));
    thread::sleep(Duration::from_secs(1));

    let second = [
        shell::wait_for("reattached", "ATTACH_DRAFT"),
        sleep("reattached-draft", 1500),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("after-exit"),
    ];
    let capture = bench.launch(&["attach", &short], &second);
    assert_eq!(capture.exit_code(), 0);
    let again = capture.screen("reattached-draft");
    // Row 35, the effort notice of the Session's first ten seconds, is timed and not compared.
    for index in (0..SIZE.1).filter(|index| *index != 35) {
        assert_eq!(
            row(again, index),
            row(drafted, index),
            "reattached: row {index}\n{}",
            rows_of(again)
        );
    }
    assert_eq!(capture.screen("after-exit")["buffer"].str(), "main");
    checkpoints.push(checkpoint(&bench, &session));

    assert!(
        checkpoints.iter().all(|point| *point == checkpoints[0]),
        "{checkpoints:?}"
    );
    let logged = bench.mock.log();
    assert!(logged
        .iter()
        .filter(|record| record["type"].str() == "request")
        .all(|record| !record["bodyUtf8"].str().contains("ATTACH_DRAFT")));
    assert_eq!(fs::read_dir(&bench.workspace).unwrap().count(), 0);
    let Bench { owned, .. } = bench;
    owned.end();
}

/// AC4 at AS5 against attach-two-observers-120x40.json (both launches), `expected.requests`
/// and `expected.files`: while Client A shows the Session's pending Write question, Client B
/// attaches and A gives the terminal back with the recorded notice and exit 0; B ends and B2 finds
/// the same question, Escape rejects the write once, and the next Turn carries the rejection. The
/// file is never written, and the journal's lock names only the Session's process throughout.
#[test]
fn a_second_client_takes_over_and_the_pending_question_survives() {
    let fixture = recorded(OBSERVERS);
    let run = &fixture["launches"][1];
    let write = run["provider"]["scripts"][0]["toolUse"].clone();
    let mut bench = Bench::with(|workspace, folder| {
        let input = json!({
            "file_path": format!("{}/owned.txt", workspace.to_string_lossy().replace('\\', "/")),
            "content": write["input"]["content"],
        });
        let script = common::mock::tool_use_script(
            "msg_ow-write",
            s(&write["id"]),
            s(&write["name"]),
            &input.to_string(),
        );
        let writes = folder.join("write.sse");
        fs::write(&writes, script).unwrap();
        let done = folder.join("done.sse");
        fs::write(
            &done,
            common::mock::text_script("msg_attach_done", "ATTACH_DONE"),
        )
        .unwrap();
        [
            "--target-model",
            MAIN_MODEL,
            "--reply",
            "ok",
            "--queue-events",
            writes.to_str().unwrap(),
            "--queue-events",
            done.to_str().unwrap(),
        ]
        .map(str::to_owned)
        .to_vec()
    });
    let file = bench.workspace.join("owned.txt");
    let short = bench.bg("ATTACH_SEED");
    let question = "Do you want to create owned.txt?";
    wait_for(Duration::from_secs(60), "the Write question", || {
        screen_of(&bench.console(&short), &bench.term.dir("renders"))
            .contains(question)
            .then_some(())
    });
    let session = bench.session(&short).expect("the Session's registration");
    bench.owned.record();
    let session_pid = session["pid"].as_u64().unwrap();
    let session_id = s(&session["sessionId"]).to_owned();
    let exists = &fixture["expected"]["files"]["ownedTxt"]["exists"];
    assert_eq!(exists["afterBg"], file.exists());

    let steps = &run["steps"];
    let first = &fixture["launches"][0]["steps"];
    // The recording's dialog sits one row higher than in an interactive shell because the
    // Session's name is drawn under it; Ryuzi names a Session after its first Turn (report.rs), so
    // this dialog keeps the interactive rows (plan-mode-questions-120x40.json "start-write").
    // The pending call's bullet blinks.
    let template = recorded(include_str!(
        "../../../../tests/fixtures/authorization/plan-mode-questions-120x40.json"
    ));
    let question_rows = |screen: &Json, step: &Value| {
        let context = s(&step["label"]);
        let context = format!("{context}\n{}", rows_of(screen));
        assert_eq!(screen["buffer"].str(), s(&step["buffer"]), "{context}");
        let call = row(screen, 8);
        assert!(
            ["● Write(owned.txt)", "  Write(owned.txt)"].contains(&call.as_str()),
            "{context}"
        );
        for index in 26..40 {
            let key = (index - 1).to_string();
            let expected = step["rows"][&key]
                .as_str()
                .or_else(|| template["questions"]["start-write"][index.to_string()].as_str())
                .unwrap_or_default()
                .replace("{ruleFullWidth}", &rule())
                .replace("{dashedRuleFullWidth}", &"╌".repeat(SIZE.0));
            assert_eq!(row(screen, index), expected, "row {index}\n{context}");
        }
        assert_eq!(row(screen, 6), s(&step["rows"]["6"]), "{context}");
    };
    // The journal's owner is sampled while the Clients come and go, until the scope ends, also
    // when a launch fails.
    struct Sampling<'a>(&'a AtomicBool);
    impl Drop for Sampling<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Relaxed);
        }
    }
    let sampling = AtomicBool::new(true);
    let (a, b1, b2, owners) = thread::scope(|scope| {
        let (bench, short) = (&bench, short.as_str());
        let stop = Sampling(&sampling);
        let sampler = scope.spawn(|| {
            let mut owners = Vec::new();
            while sampling.load(Ordering::Relaxed) {
                if let Some(owner) = bench.journal_owner(&session_id) {
                    if !owners.contains(&owner) {
                        owners.push(owner);
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
            owners
        });
        let (waiting, joined) = mpsc::channel();
        let a = scope.spawn(move || {
            let steps = [
                shell::wait_for("a-waiting", question),
                sleep("a-settled", 1000),
                shell::wait_for_within("a-after-join", s(&steps[1]["rows"]["0"]), 20_000),
                wait_exit("a-wait-exit"),
            ];
            let mut sent = false;
            bench.term.launch_observed(
                &["attach", short],
                &bench.workspace,
                SIZE,
                &steps,
                &bench.extra(),
                |record| {
                    if record["label"].str() == "a-settled" && !sent {
                        sent = true;
                        let _ = waiting.send(());
                    }
                },
            )
        });
        joined
            .recv_timeout(Duration::from_secs(90))
            .expect("A showed the question");
        let b1 = bench.launch(
            &["attach", short],
            &[
                shell::wait_for("b-joining", question),
                sleep("b-joined", 1000),
                sleep("b-joining-2", 2000),
                terminate("b-ended"),
                wait_exit("b-gone"),
            ],
        );
        let a = a.join().unwrap();
        assert_eq!(exists["afterB1Close"], file.exists());
        thread::sleep(Duration::from_secs(1));
        let b2 = bench.launch(
            &["attach", short],
            &[
                shell::wait_for("b-replay", question),
                sleep("b-replayed", 1000),
                quick(keys("b-deny-esc", &["Escape"])),
                shell::wait_for("b-denied", "Rejected write to owned.txt"),
                text("b-after", "ATTACH_AFTER"),
                keys("b-enter", &["Enter"]),
                shell::wait_for("b-after-turn", "ATTACH_DONE"),
                sleep("b-done", 1500),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("after-exit"),
            ],
        );
        drop(stop);
        (a, b1, b2, sampler.join().unwrap())
    });

    // A: the question, then the handoff notice on the main screen and exit 0.
    let waiting = a.screen("a-settled");
    let joined = a.screen("a-after-join");
    for recorded in [first, steps] {
        question_rows(waiting, &recorded[0]);
        assert_eq!(joined["buffer"].str(), s(&recorded[1]["buffer"]));
        assert_eq!(row(joined, 0), s(&recorded[1]["rows"]["0"]));
        assert_eq!(a.exit_code(), n(&recorded[2]["exit"]["code"]));
        question_rows(b1.screen("b-joined"), &recorded[3]);
    }
    assert_given_back(joined, "a-after-join");
    // B1 found the same question; B2 after it, and Escape rejected the write.
    question_rows(b1.screen("b-joining-2"), &first[4]);
    question_rows(b2.screen("b-replayed"), &steps[4]);
    let denied = b2.screen("b-denied");
    assert_rows(
        denied,
        &[
            (9, s(&steps[5]["rows"]["9"]).to_owned()),
            (10, s(&steps[5]["rows"]["10"]).to_owned()),
            (39, IDLE_FOOTER.into()),
        ],
        &format!("b-deny-esc\n{}", rows_of(denied)),
    );
    let after = b2.screen("b-done");
    assert_rows(
        after,
        &[
            (12, "❯ ATTACH_AFTER".into()),
            (14, "● ATTACH_DONE".into()),
            (16, "{done}".into()),
        ],
        &format!("b-after-turn\n{}", rows_of(after)),
    );
    assert_eq!(b2.exit_code(), 0);
    assert_eq!(b2.screen("after-exit")["buffer"].str(), "main");
    assert_eq!(owners, [session_pid], "the journal's writers");

    // The second main request carries the rejection, then the next prompt.
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2, "{requests:?}");
    let expected = &fixture["expected"]["requests"][3]["messages"][3]["blocks"][0];
    let messages = requests[1]["messages"].as_array().unwrap();
    let results: Vec<&Value> = (messages.iter())
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .collect();
    assert_eq!(results.len(), 1, "the write was answered more than once");
    let rejection = results[0];
    assert_eq!(rejection["tool_use_id"], s(&expected["tool_use_id"]));
    assert_eq!(rejection["is_error"], expected["is_error"]);
    let content = match &rejection["content"] {
        Value::String(text) => text.clone(),
        content => s(&content[0]["text"]).to_owned(),
    };
    assert!(content.starts_with(s(&expected["content"])), "{content}");
    assert_eq!(last_user_text(&requests[1]), "ATTACH_AFTER");
    assert_eq!(exists["afterDenyAndTurn"], file.exists());
    assert_eq!(fs::read_dir(&bench.workspace).unwrap().count(), 0);
    let Bench { owned, .. } = bench;
    owned.end();
}

/// agent-view-actions-120x40.json, `attached` and `attached-busy`: within a draft Left moves the
/// cursor; with an empty composer it gives the terminal to the agent view while the Session's Turn
/// runs on, whose reply comes to its conversation. Escape in that view ends the Client.
#[test]
fn left_gives_the_terminal_to_the_view_while_the_session_runs_on() {
    let fixture = recorded(ACTIONS);
    let launches = fixture["launches"].as_array().unwrap();
    let busy = launches.iter().find(|of| of["label"] == "attached-busy");
    let steps = busy.unwrap()["steps"].as_array().unwrap();
    let left = steps.iter().find(|step| step["label"] == "left").unwrap();
    let mut bench = Bench::new(&[
        "--manual-ticks",
        "--target-model",
        MAIN_MODEL,
        "--reply",
        "BUSY_REPLY",
    ]);
    let short = bench.bg("BUSY_PROMPT");
    let before = bench.status(&short, "busy");
    let session = before["sessionId"].as_str().unwrap().to_owned();
    let steps = [
        shell::wait_for("attached", "esc to interrupt"),
        text("draft", "abc"),
        keys("draft-left", &["Left"]),
        text("draft-typed", "X"),
        shell::wait_for("drafted", "abXc"),
        keys(
            "clear",
            &["Backspace", "Backspace", "Backspace", "Right", "Backspace"],
        ),
        shell::wait_gone("cleared", "❯ c"),
        keys("left-key", &["Left"]),
        shell::checkpoint(shell::wait_for("left", "enter to return")),
        keys("escape", &["Esc"]),
        wait_exit("escaped"),
    ];
    let mut during = None;
    let capture = bench.term.launch_observed(
        &["attach", &short],
        &bench.workspace,
        SIZE,
        &steps,
        &bench.extra(),
        |record| {
            if record["label"].str() == "left" {
                during = Some(bench.session(&short).unwrap());
                wait_for(Duration::from_secs(60), "the reply", || {
                    bench.mock.tick(3);
                    let (_, text) = bench.journal(&session)?;
                    text.contains("BUSY_REPLY").then_some(())
                });
            }
        },
    );
    assert_eq!(capture.exit_code(), 0);
    let screen = capture.screen("left");
    for index in ["5", "6", "8", "9", "12", "13", "39"] {
        let want = s(&left["rows"][index]);
        assert_eq!(row(screen, index.parse().unwrap()), want);
    }
    let listed = row(screen, 10);
    let listed: String = listed.chars().skip(4).collect();
    assert!(listed.starts_with("BUSY_PROMPT   starting…"), "{listed}");
    assert_eq!(screen["title"].str(), "ryuzi agents");
    let during = during.expect("the check ran");
    assert_eq!(
        (&during["pid"], &during["status"]),
        (&before["pid"], &json!("busy"))
    );
    let after = bench.status(&short, "idle");
    assert_eq!(after["pid"], before["pid"]);
    assert_eq!(main_requests(&bench.mock).len(), 1);
    bench.owned.end();
}
