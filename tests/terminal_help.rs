//! Root help with all three standard streams on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the C01 terminal fixtures (seam S2).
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

use common::json::{quote, Json};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_an_80x24_pseudo_console() {
    let fixture = common::fixture("terminal/help-80x24.json");
    let expect = &fixture["steps"][0]["expect"];
    let columns = fixture["size"]["columns"].integer() as usize;
    // The piped help lines, each split where the terminal wraps it.
    let help = common::fixture("cli/root-help.json")["expected"]["stdoutUtf8Lines"].strings();
    let transcript: Vec<String> = help
        .iter()
        .flat_map(|line| soft_wrapped(line, columns))
        .collect();
    assert_eq!(
        transcript.len() as i64,
        expect["transcript"]["rowCount"].integer()
    );

    run(&fixture).assert_matches(expect, &transcript);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn help_on_a_120x40_pseudo_console() {
    let fixture = common::fixture("terminal/help-120x40.json");
    let expect = &fixture["steps"][0]["expect"];

    run(&fixture).assert_matches(expect, &expect["transcriptLines"].strings());
}

/// What the harness recorded for one run.
struct Capture {
    result: Json,
    after_exit: Json,
    after_close: Json,
    events: Vec<Json>,
}

/// Runs the fixture's argv under the fixture's console size in fresh directories, with no input
/// and no terminal query answered, and fails if any observed directory gained an entry.
fn run(fixture: &Json) -> Capture {
    let dirs = common::FreshDirs::new();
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
    let args: Vec<String> = fixture["argv"]
        .strings()
        .iter()
        .map(|arg| quote(arg))
        .collect();
    let size = &fixture["size"];
    let scenario = format!(
        r#"{{"executable": {executable}, "args": [{args}], "cwd": {cwd}, "inheritEnv": [], "env": {{{env}}},
"size": {{"columns": {columns}, "rows": {rows}}}, "scrollback": {scrollback}, "replies": "none",
"steps": [{{"label": "start", "waitExit": true, "timeoutMs": 20000, "required": true}}]}}"#,
        executable = quote(env!("CARGO_BIN_EXE_ryuzi")),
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
        let Json::Object(rows) = &expect["rows"] else {
            panic!("rows is not an object")
        };
        for (row, text) in rows {
            let index: usize = row.parse().unwrap();
            assert_eq!(
                screen["rows"][index].str(),
                text.str(),
                "screen row {index}"
            );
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

/// A line as the rows a terminal `columns` cells wide shows it in, for text whose characters
/// are one cell each.
fn soft_wrapped(line: &str, columns: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars
        .chunks(columns)
        .map(|row| row.iter().collect())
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
