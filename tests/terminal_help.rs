//! Root help with all three standard streams on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the C01 terminal fixtures (seam S2), with ADR
//! 0003's wording in the identity rows.
//!
//! These tests are the pseudo-console lane. They build the harness with Cargo and need the inbox
//! Windows console host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use common::help::with_ryuzi_identity;
use common::json::{quote, Json};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_an_80x24_pseudo_console() {
    let fixture = common::fixture("terminal/help-80x24.json");

    help_at_80x24(&fixture, &fixture["argv"].strings());
}

/// `-h` takes the path of `--help` (`fixtures/cli/short-help.json`), so on an 80x24 pseudo
/// console it shows the `--help` transcript.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn short_help_on_an_80x24_pseudo_console() {
    let fixture = common::fixture("terminal/help-80x24.json");
    let short_help = common::fixture("cli/short-help.json");

    help_at_80x24(&fixture, &short_help["argv"].strings());
}

/// The piped help lines, each split where the terminal wraps it: the comparator's rows, then
/// Ryuzi's.
fn help_at_80x24(fixture: &Json, argv: &[String]) {
    let expect = &fixture["steps"][0]["expect"];
    let columns = fixture["size"]["columns"].integer() as usize;
    let help = common::fixture("cli/root-help.json")["expected"]["stdoutUtf8Lines"].strings();
    assert_eq!(
        rows(&help, columns).len() as i64,
        expect["transcript"]["rowCount"].integer()
    );
    let transcript = rows(&with_ryuzi_identity(&help, columns), columns);

    run(fixture, argv).assert_matches(expect, &transcript);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_70x24_pseudo_console() {
    narrow_help("terminal/help-70x24.json");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_69x24_pseudo_console() {
    narrow_help("terminal/help-69x24.json");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_60x20_pseudo_console() {
    narrow_help("terminal/help-60x20.json");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_40x20_pseudo_console() {
    narrow_help("terminal/help-40x20.json");
}

/// Help on a console narrower than 80 columns. The fixture's lines are root help laid out by the
/// terminal-width rule with the comparator's wording in the identity rows; Ryuzi's are the same
/// with ADR 0003's rows re-wrapped by that rule, and the terminal wraps every line wider than
/// the console.
fn narrow_help(name: &str) {
    let fixture = common::fixture(name);
    let expect = &fixture["steps"][0]["expect"];
    let columns = fixture["size"]["columns"].integer() as usize;
    let lines = expect["transcript"]["lines"].strings();
    assert_eq!(
        lines.len() as i64,
        expect["transcript"]["lineCount"].integer()
    );
    assert_eq!(
        rows(&lines, columns).len() as i64,
        expect["transcript"]["rowCount"].integer()
    );
    let transcript = rows(&with_ryuzi_identity(&lines, columns), columns);

    run(&fixture, &fixture["argv"].strings()).assert_matches(expect, &transcript);
}

/// The console modes after help (`fixtures/terminal/help-console-mode-80x24.json`, the direct
/// wrapper): this test binary, started on the pseudo console as `console_mode_wrapper`, reads the
/// input and output modes, runs help on its own console handles, waits for it and reads them
/// again. The modes after help must equal those before; their values belong to the pseudo
/// console, so they are not compared with the fixture's. The fixture's mode-setting control runs
/// under the same wrapper and must leave a changed mode behind, which shows that the wrapper
/// sees one.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_leaves_the_console_modes_unchanged_on_an_80x24_pseudo_console() {
    let fixture = common::fixture("terminal/help-console-mode-80x24.json");
    let expected = &fixture["expected"];
    let (capture, modes) = wrap(
        &fixture,
        env!("CARGO_BIN_EXE_ryuzi"),
        &fixture["argv"].strings(),
        &[],
    );
    assert_eq!(
        modes.help_exit_code,
        expected["exitCode"].integer(),
        "help's exit code"
    );
    assert_eq!(modes.input_after, modes.input_before, "console input mode");
    assert_eq!(
        modes.output_after, modes.output_before,
        "console output mode"
    );

    let mut control_args = vec![CONTROL_TEST.to_owned()];
    control_args.extend(WRAPPER_FLAGS.iter().map(|flag| flag.to_string()));
    let test_binary = env::current_exe().unwrap();
    let (_, control) = wrap(
        &fixture,
        &test_binary.to_string_lossy(),
        &control_args,
        &[(CONTROL, "1".to_owned())],
    );
    assert_eq!(control.help_exit_code, 0, "the control's exit code");
    assert_ne!(control.input_before, 0, "input mode before the control");
    assert_eq!(control.input_after, 0, "input mode after the control");

    // Help's rows stand between the wrapper's own lines, as at 80x24 without it.
    let columns = fixture["size"]["columns"].integer() as usize;
    let help = common::fixture("cli/root-help.json")["expected"]["stdoutUtf8Lines"].strings();
    let help_rows = rows(&with_ryuzi_identity(&help, columns), columns);
    let help_rows = without_trailing_blanks(&help_rows);
    let transcript = capture.result["mainTranscript"].strings();
    assert!(
        transcript
            .windows(help_rows.len())
            .any(|window| window == help_rows),
        "help's rows are not in the transcript"
    );
}

/// Runs `target` with `args` under the console-mode wrapper on the fixture's pseudo console, in
/// fresh directories with `extra` in the environment, and returns the capture and the modes the
/// wrapper read.
fn wrap(
    fixture: &Json,
    target: &str,
    args: &[String],
    extra: &[(&str, String)],
) -> (Capture, ConsoleModes) {
    let dirs = common::FreshDirs::new();
    let report = dirs.harness().join("modes.txt");
    let mut wrapper_args = vec![WRAPPER_TEST.to_owned()];
    wrapper_args.extend(WRAPPER_FLAGS.iter().map(|flag| flag.to_string()));
    let mut env = vec![
        (REPORT, report.to_string_lossy().into_owned()),
        (TARGET, target.to_owned()),
        (TARGET_ARGS, args.join("\n")),
    ];
    env.extend(extra.iter().cloned());
    let wrapper = env::current_exe().unwrap();
    let capture = run_program(&dirs, fixture, &wrapper, &wrapper_args, &env);
    assert!(!capture.result["exit"]["terminatedByHarness"].bool());
    assert_eq!(capture.result["exit"]["code"].integer(), 0, "the wrapper");
    (capture, ConsoleModes::read(&report))
}

/// The wrapper side of the console-mode test. It does nothing unless that test starts it on the
/// pseudo console with the report path, the program and its arguments in the environment.
#[test]
#[ignore = "started on the pseudo console by the console-mode test"]
fn console_mode_wrapper() {
    let Some(report) = env::var_os(REPORT) else {
        return;
    };
    let target = env::var_os(TARGET).expect("the program to wrap");
    let args = env::var(TARGET_ARGS).expect("its arguments");
    let read = || (console_mode("CONIN$"), console_mode("CONOUT$"));
    let (input_before, output_before) = read();
    let status = Command::new(target)
        .args(args.split('\n'))
        .env_remove(REPORT)
        .env_remove(TARGET)
        .env_remove(TARGET_ARGS)
        .status()
        .expect("run the wrapped program on the console");
    let (input_after, output_after) = read();
    fs::write(
        report,
        format!(
            "{input_before} {input_after}\n{output_before} {output_after}\n{}\n",
            status.code().expect("an exit code")
        ),
    )
    .unwrap();
}

/// The fixture's mode-setting control, run by the wrapper: it sets the console input mode to 0
/// and exits without restoring it. It does nothing unless the console-mode test starts it with
/// `CONTROL` in the environment.
#[test]
#[ignore = "started on the pseudo console by the console-mode test"]
fn console_mode_control() {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleMode(console: *mut c_void, mode: u32) -> i32;
    }

    if env::var_os(CONTROL).is_none() {
        return;
    }
    let console = open_console("CONIN$");
    // SAFETY: the handle is open for the duration of the call.
    let ok = unsafe { SetConsoleMode(console.as_raw_handle(), 0) };
    assert_ne!(
        ok,
        0,
        "SetConsoleMode(CONIN$): {}",
        std::io::Error::last_os_error()
    );
}

/// The console-mode test's wrapper and control: these tests, alone and quiet.
const WRAPPER_TEST: &str = "console_mode_wrapper";
const CONTROL_TEST: &str = "console_mode_control";
const WRAPPER_FLAGS: [&str; 5] = [
    "--exact",
    "--ignored",
    "--quiet",
    "--test-threads=1",
    "--color=never",
];
/// Environment names the wrapper reads: where it writes the modes, and the program it runs.
const REPORT: &str = "CONSOLE_MODE_REPORT";
const TARGET: &str = "CONSOLE_MODE_TARGET";
const TARGET_ARGS: &str = "CONSOLE_MODE_TARGET_ARGS";
/// The environment name the control acts on, which the wrapper passes to its program.
const CONTROL: &str = "CONSOLE_MODE_CONTROL";

/// The modes the wrapper read before and after the program, and the program's exit code.
struct ConsoleModes {
    input_before: u32,
    input_after: u32,
    output_before: u32,
    output_after: u32,
    help_exit_code: i64,
}

impl ConsoleModes {
    fn read(report: &Path) -> ConsoleModes {
        let text = fs::read_to_string(report).expect("the wrapper's report");
        let values: Vec<i64> = text
            .split_whitespace()
            .map(|value| value.parse().unwrap())
            .collect();
        let [input_before, input_after, output_before, output_after, help_exit_code] = values[..]
        else {
            panic!("report: {text:?}")
        };
        let mode = |value: i64| u32::try_from(value).unwrap();
        ConsoleModes {
            input_before: mode(input_before),
            input_after: mode(input_after),
            output_before: mode(output_before),
            output_after: mode(output_after),
            help_exit_code,
        }
    }
}

/// The mode of the console input or screen buffer `name` (`CONIN$`, `CONOUT$`) opens.
fn console_mode(name: &str) -> u32 {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(console: *mut c_void, mode: *mut u32) -> i32;
    }

    let console = open_console(name);
    let mut mode = 0;
    // SAFETY: the handle is open for the duration of the call, and `mode` is valid for writes.
    let ok = unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) };
    assert_ne!(
        ok,
        0,
        "GetConsoleMode({name}): {}",
        std::io::Error::last_os_error()
    );
    mode
}

/// The console input or screen buffer `name` (`CONIN$`, `CONOUT$`), opened for reading and
/// writing.
fn open_console(name: &str) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(name)
        .unwrap_or_else(|error| panic!("open {name}: {error}"))
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_120x40_pseudo_console() {
    let fixture = common::fixture("terminal/help-120x40.json");

    help_at_120x40(&fixture, &fixture["argv"].strings());
}

/// `-h` takes the path of `--help` (`fixtures/cli/short-help.json`), so on a 120x40 pseudo
/// console it shows the `--help` transcript.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn short_help_on_a_120x40_pseudo_console() {
    let fixture = common::fixture("terminal/help-120x40.json");
    let short_help = common::fixture("cli/short-help.json");

    help_at_120x40(&fixture, &short_help["argv"].strings());
}

fn help_at_120x40(fixture: &Json, argv: &[String]) {
    let expect = &fixture["steps"][0]["expect"];
    let columns = fixture["size"]["columns"].integer() as usize;
    let transcript = with_ryuzi_identity(&expect["transcriptLines"].strings(), columns);

    run(fixture, argv).assert_matches(expect, &transcript);
}

/// What the harness recorded for one run.
struct Capture {
    result: Json,
    after_exit: Json,
    after_close: Json,
    events: Vec<Json>,
}

/// Runs `argv` under the fixture's console size in fresh directories, with no input and no
/// terminal query answered, and fails if any observed directory gained an entry.
fn run(fixture: &Json, argv: &[String]) -> Capture {
    let dirs = common::FreshDirs::new();
    let executable = Path::new(env!("CARGO_BIN_EXE_ryuzi"));
    run_program(&dirs, fixture, executable, argv, &[])
}

/// Runs `executable` with `argv` in `dirs`, with their environment and `extra`, under the
/// fixture's console size, and fails if any observed directory gained an entry.
fn run_program(
    dirs: &common::FreshDirs,
    fixture: &Json,
    executable: &Path,
    argv: &[String],
    extra: &[(&str, String)],
) -> Capture {
    let mut env: Vec<String> = dirs
        .environment()
        .into_iter()
        .map(|(name, value)| format!("{}: {}", quote(name), quote(&value.to_string_lossy())))
        .collect();
    env.push(format!(
        "{}: {}",
        quote("WT_SESSION"),
        quote("6a1d3c52-0d3e-4c3b-9b8e-2f9d7f0c1a11")
    ));
    env.extend(
        extra
            .iter()
            .map(|(name, value)| format!("{}: {}", quote(name), quote(value))),
    );
    let args: Vec<String> = argv.iter().map(|arg| quote(arg)).collect();
    let size = &fixture["size"];
    let scenario = format!(
        r#"{{"executable": {executable}, "args": [{args}], "cwd": {cwd}, "inheritEnv": [], "env": {{{env}}},
"size": {{"columns": {columns}, "rows": {rows}}}, "scrollback": {scrollback}, "replies": "none",
"steps": [{{"label": "start", "waitExit": true, "timeoutMs": 20000, "required": true}}]}}"#,
        executable = quote(&executable.to_string_lossy()),
        args = args.join(", "),
        cwd = quote(&dirs.workspace.to_string_lossy()),
        env = env.join(", "),
        columns = size["columns"].integer(),
        rows = size["rows"].integer(),
        scrollback = fixture["scrollback"].integer(),
    );
    let scenario_path = dirs.harness().join("scenario.json");
    fs::write(&scenario_path, scenario).unwrap();
    let out = dirs.harness().join("capture");
    let status = Command::new(conpty_capture())
        .arg(&scenario_path)
        .arg(&out)
        .status()
        .expect("run conpty-capture");
    assert!(status.success(), "conpty-capture failed: {status}");

    let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
    let records = |name: &str| -> Vec<Json> { read(name).lines().map(Json::parse).collect() };
    let mut steps = records("steps.jsonl").into_iter();
    let after_close = steps.next_back().expect("the after-console-close record");
    let after_exit = steps.next_back().expect("the after-exit record");
    assert_eq!(after_exit["label"].str(), "after-exit");
    assert_eq!(after_close["label"].str(), "after-console-close");
    let capture = Capture {
        result: Json::parse(&read("result.json")),
        after_exit,
        after_close,
        events: records("events.jsonl"),
    };
    dirs.assert_untouched();
    capture
}

impl Capture {
    fn assert_matches(&self, expect: &Json, transcript: &[String]) {
        let result = &self.result;
        assert!(
            result["stepFailures"].array().is_empty(),
            "{:?}",
            result["stepFailures"]
        );
        assert!(!result["exit"]["terminatedByHarness"].bool());
        assert_eq!(
            result["exit"]["code"].integer(),
            expect["exitCode"].integer()
        );

        let actual = result["mainTranscript"].strings();
        let expected = without_trailing_blanks(transcript);
        for (row, (actual, expected)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(actual, expected, "transcript row {row}");
        }
        assert_eq!(actual.len(), expected.len(), "transcript rows");

        let screen = &self.after_exit["screen"];
        assert_eq!(screen["buffer"].str(), expect["buffer"].str());
        let rows = expect.get("rows").or_else(|| expect.get("rowsAtBottom"));
        let Some(Json::Object(rows)) = rows else {
            panic!("no screen rows recorded")
        };
        // ADR 0061 retains Ryuzi's usage command after the recorded last command.
        // Its wrapped lines push the recorded text up, leaving the final blank in place.
        let bottom = expect["cursor"]["row"].integer() as usize;
        let start = expected
            .iter()
            .rposition(|line| line.starts_with("  usage"))
            .unwrap();
        let usage = &expected[start..];
        for (row, text) in rows {
            let mut index: usize = row.parse().unwrap();
            if index < bottom {
                index -= usage.len();
            }
            assert_eq!(
                screen["rows"][index].str(),
                text.str(),
                "screen row {index}"
            );
        }
        for (i, line) in usage.iter().enumerate() {
            assert_eq!(screen["rows"][bottom - usage.len() + i].str(), line);
        }
        for field in ["row", "col"] {
            let actual = screen["cursor"][field].integer();
            assert_eq!(actual, expect["cursor"][field].integer(), "cursor {field}");
        }
        for field in ["visible", "pendingWrap"] {
            let actual = screen["cursor"][field].bool();
            assert_eq!(actual, expect["cursor"][field].bool(), "cursor {field}");
        }
        assert_eq!(expect["styles"].str(), "none");
        assert!(screen["styles"].array().is_empty(), "styled cells");
        assert_eq!(screen["bells"].integer(), expect["bells"].integer());

        // The pseudo console's own events only: win32-input-mode, focus reporting, its cursor
        // toggles while it repaints, and the executable path as the console's default title.
        let executable = env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\");
        for event in &self.events {
            let detail = &event["detail"];
            match event["kind"].str() {
                "dec-mode" => assert!(
                    [9001, 1004, 25].contains(&detail["mode"].integer()),
                    "the application set a mode: {event:?}"
                ),
                "title" => assert!(
                    detail.str().eq_ignore_ascii_case(&executable),
                    "the application set a title: {event:?}"
                ),
                _ => panic!("unexpected terminal event: {event:?}"),
            }
        }

        // Closing the console leaves the rows as they were.
        assert_eq!(self.after_close["screen"]["rows"], screen["rows"]);
    }
}

/// Lines as the rows a terminal `columns` cells wide shows them in.
fn rows(lines: &[String], columns: usize) -> Vec<String> {
    lines
        .iter()
        .flat_map(|line| soft_wrapped(line, columns))
        .collect()
}

/// A line as the rows a terminal `columns` cells wide shows it in, for text whose characters
/// are one cell each.
fn soft_wrapped(line: &str, columns: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    // The transcript drops a row's trailing blanks, such as a space the wrap left at its end.
    chars
        .chunks(columns)
        .map(|row| row.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

fn without_trailing_blanks(lines: &[String]) -> &[String] {
    let end = lines
        .iter()
        .rposition(|line| !line.is_empty())
        .map_or(0, |last| last + 1);
    &lines[..end]
}

/// Builds `tools/conpty-capture` into its own target directory once per test run.
fn conpty_capture() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/conpty-capture");
        let target = package.join("target");
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args(["build", "--release", "--locked", "--manifest-path"])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .expect("run cargo to build conpty-capture");
        assert!(status.success(), "building conpty-capture failed: {status}");
        target.join("release/conpty-capture.exe")
    })
}
