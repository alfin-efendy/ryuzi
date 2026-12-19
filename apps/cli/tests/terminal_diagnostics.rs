//! The screen diagnostic variables (R66) under their Ryuzi names (ADR 0004) on a 120x40 pseudo
//! console, compared with fixtures/terminal/screen-diagnostics-120x40.json (seams AS2 and AS4).
//!
//! The recording runs each variable over a launch and two Turns. The frame timing log is read
//! after the exit and compared by its member names and the types of their values, never by the
//! values. The other variables showed no effect in the recording: each launch is compared with a
//! control launch of the same steps, as the recording compared the comparator's.
//!
//! The pseudo-console tests run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, sleep, text, tree, wait_for, Capture, Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The snapshots compared with the control launch: the composer, each Turn's end, the exit.
const SNAPSHOTS: [&str; 4] = ["start", "t1", "t2", "exit"];

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn frame_timing_log_writes_a_json_line_per_frame_with_the_sampled_members_on_each() {
    let recorded = recorded("timing-unset");
    let (lines, workspace) = frame_timing_log(None);
    assert_log(&lines, &recorded["log"], 1);
    // The log lies where the variable names it: nothing appears in the working folder.
    assert_eq!(
        workspace,
        recorded["files"]["workingFolder"].strings(),
        "working folder"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn frame_timing_sample_every_one_samples_each_appended_line() {
    let recorded = recorded("timing-every-1");
    let (lines, _) = frame_timing_log(Some("1"));
    assert_log(&lines, &recorded["log"], 1);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_unopenable_frame_timing_log_leaves_the_shell_unchanged() {
    let probe = Probe::new();
    let directory = probe.dir("run");
    let control = launch(&[], 0);
    let launched = launch(
        &[("RYUZI_FRAME_TIMING_LOG", directory.display().to_string())],
        0,
    );
    assert_same_as_control(&recorded("timing-unset"), &control, &launched);
    assert!(tree(&directory).is_empty());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn frame_timing_sample_every_three_adds_the_sampled_members_to_every_third_line() {
    let recorded = recorded("timing-every-3");
    let (lines, _) = frame_timing_log(Some("3"));
    assert_log(&lines, &recorded["log"], 3);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn exit_after_first_render_keeps_running_as_the_recording_shows() {
    let recorded = recorded("exit-after-first-render");
    // The reference kept running for the 10 s the recording waited, then ran both Turns.
    assert!(!recorded["earlyExit"]["exitedWithin"].bool());
    let wait = recorded["earlyExit"]["waitedMs"].integer() as u64;
    let control = launch(&[], wait);
    let launched = launch(&[("RYUZI_EXIT_AFTER_FIRST_RENDER", "1".into())], wait);
    assert_eq!(launched.1, recorded["exitCode"].integer(), "exit code");
    assert_same_as_control(&recorded, &control, &launched);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn debug_repaints_and_terminal_recording_change_nothing_as_the_recording_shows() {
    let probe = Probe::new();
    let cast = probe.dir("run").join("terminal-recording.cast");
    let control = launch(&[], 0);
    let launched = launch(
        &[
            ("RYUZI_DEBUG_REPAINTS", "1".into()),
            ("RYUZI_TERMINAL_RECORDING", cast.display().to_string()),
        ],
        0,
    );
    for case in ["repaints", "terminal-recording"] {
        let recorded = recorded(case);
        assert_eq!(
            launched.1,
            recorded["exitCode"].integer(),
            "{case}: exit code"
        );
        assert_same_as_control(&recorded, &control, &launched);
        assert!(recorded["files"]["runFolder"].array().is_empty());
    }
    assert!(!cast.exists(), "no recording file is written");
}

/// The fixture's launch `case`.
fn recorded(case: &str) -> Json {
    let fixture = common::fixture("terminal/screen-diagnostics-120x40.json");
    assert_eq!(fixture["size"]["columns"].integer(), 120);
    assert_eq!(fixture["size"]["rows"].integer(), 40);
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["case"].str() == case)
        .unwrap_or_else(|| panic!("no recorded launch {case}"))
        .clone()
}

/// Runs the recording's launch and two Turns with `RYUZI_FRAME_TIMING_LOG` naming a file in the
/// probe's run folder and `RYUZI_FRAME_TIMING_SAMPLE_EVERY` set to `every`. Returns the log's
/// lines and the working folder's files after the exit.
fn frame_timing_log(every: Option<&str>) -> (Vec<Json>, Vec<String>) {
    let probe = Probe::new();
    let log = probe.dir("run").join("frame-timing.log");
    let existing = if every == Some("1") { "{}\n" } else { "" };
    if !existing.is_empty() {
        fs::write(&log, existing).unwrap();
    }
    let mut env = vec![("RYUZI_FRAME_TIMING_LOG", log.display().to_string())];
    if let Some(every) = every {
        env.push(("RYUZI_FRAME_TIMING_SAMPLE_EVERY", every.to_owned()));
    }
    let (capture, workspace) = run(&probe, &env, 0);
    assert_eq!(capture.exit_code(), 0);
    let text = fs::read_to_string(&log).expect("the frame timing log after the exit");
    let text = text.strip_prefix(existing).expect("preserved prior lines");
    assert!(text.ends_with('\n'), "each line ends with a newline");
    (text.lines().map(Json::parse).collect(), tree(&workspace))
}

/// Requires `lines` to have the recorded members in their order with values of the recorded
/// types, and the sampled members on lines 1, 1 + `every`, 1 + 2 × `every`, ... only. The line
/// count is a frame count, which depends on the renderer and the run (the recording's coverage):
/// every launch draws at least its composer and each Turn's reply.
fn assert_log(lines: &[Json], recorded: &Json, every: usize) {
    assert!(recorded["lines"].integer() > 0);
    assert!(lines.len() >= 3, "{} lines", lines.len());
    let always = recorded["membersOnEveryLine"].strings();
    let sampled = recorded["sampledMembers"].strings();
    match &recorded["sampledLines"] {
        Json::String(every_line) => assert_eq!((every_line.as_str(), every), ("every line", 1)),
        lines => {
            let numbers: Vec<i64> = lines.array().iter().map(Json::integer).collect();
            assert_eq!(numbers[..3], [1, 1 + every as i64, 1 + 2 * every as i64]);
        }
    }
    for (index, line) in lines.iter().enumerate() {
        let mut expected = always.clone();
        if index % every == 0 {
            expected.extend(sampled.iter().cloned());
        }
        let Json::Object(members) = line else {
            panic!("line {}: not an object", index + 1)
        };
        let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, expected, "line {}: members", index + 1);
        for (name, value) in members {
            assert_eq!(
                kind(value),
                recorded["types"][name.as_str()],
                "line {}: the type of {name}",
                index + 1
            );
        }
    }
}

/// A value's JSON type as the fixture writes it: "number", or an object of its members' types.
fn kind(value: &Json) -> Json {
    match value {
        Json::Number(_) => Json::String("number".into()),
        Json::Object(members) => Json::Object(
            members
                .iter()
                .map(|(name, value)| (name.clone(), kind(value)))
                .collect(),
        ),
        Json::String(_) => Json::String("str".into()),
        other => panic!("unexpected value {other:?}"),
    }
}

/// Requires `launched` to show the rows and styles of `control` in every compared snapshot and to
/// send the same requests, as the recording found the comparator's launch `recorded` did.
fn assert_same_as_control(
    recorded: &Json,
    control: &(Capture, i64, Vec<String>),
    launched: &(Capture, i64, Vec<String>),
) {
    let case = recorded["case"].str();
    assert_eq!(launched.1, control.1, "{case}: exit code");
    assert!(recorded["sameAsControl"]["requestsSame"].bool());
    assert_eq!(launched.2, control.2, "{case}: requests");
    for label in SNAPSHOTS {
        let recorded_label = if label == "exit" { "after-exit" } else { label };
        assert!(
            recorded["sameAsControl"]["snapshots"][recorded_label].bool(),
            "{case}: the recording's {recorded_label}"
        );
        let (screen, control_screen) = (launched.0.screen(label), control.0.screen(label));
        assert_eq!(
            screen["buffer"], control_screen["buffer"],
            "{case}: {label} buffer"
        );
        assert_eq!(
            steady(screen),
            steady(control_screen),
            "{case}: {label} rows and styles"
        );
    }
}

/// A screen's rows and style runs without the run-dependent parts the recording leaves out of its
/// comparison: a completion row's verb and time, the length of its style runs, and the Session id
/// of the resume hint.
fn steady(screen: &Json) -> (Vec<String>, Vec<String>) {
    let rows: Vec<String> = screen["rows"].strings();
    let completion = |row: &str| row.contains(" for ") && row.contains(" · done ");
    let shown = rows
        .iter()
        .map(|row| match (completion(row), row.split_once("--resume ")) {
            (true, _) => "{completion}".to_owned(),
            (false, Some((command, _))) => format!("{command}--resume {{sessionId}}"),
            (false, None) => row.trim_end().to_owned(),
        })
        .collect();
    let styles = screen["styles"]
        .array()
        .iter()
        .map(|run| {
            let row = run[0].integer() as usize;
            match completion(&rows[row]) {
                true => format!("{row} {}", run[3].str()),
                false => run.to_text(),
            }
        })
        .collect();
    (shown, styles)
}

/// A launch and two Turns with `env`, waiting `wait_ms` after the composer's first frame. Returns
/// the capture, the exit code and the Models of the requests the mock received.
fn launch(env: &[(&'static str, String)], wait_ms: u64) -> (Capture, i64, Vec<String>) {
    let probe = Probe::new();
    let (capture, _) = run(&probe, env, wait_ms);
    let code = capture.exit_code();
    let models = capture_models(&probe);
    (capture, code, models)
}

fn capture_models(probe: &Probe) -> Vec<String> {
    let log = probe.dir("mock").join("mock.jsonl");
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(Json::parse)
        .filter(|record| record["type"].str() == "request")
        .map(|record| {
            Json::parse(record["bodyUtf8"].str())["model"]
                .str()
                .to_owned()
        })
        .collect()
}

/// Runs the recording's steps in a fresh workspace of `probe`: the composer, two Turns answered
/// 'DIAG-ONE-DONE' and 'DIAG-TWO-DONE', Ctrl+C twice. Returns the capture and the workspace.
fn run(probe: &Probe, env: &[(&'static str, String)], wait_ms: u64) -> (Capture, PathBuf) {
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"theme": "auto"}"#);
    let mock = mock(&probe.dir("mock"));
    let mut steps: Vec<Step> = vec![wait_for("start", &format!("{PRODUCT} v{VERSION}"))];
    if wait_ms > 0 {
        steps.push(sleep("first-frame-wait", wait_ms));
    }
    steps.extend([
        text("t1-prompt", "First prompt."),
        keys("t1-send", &["Enter"]),
        wait_for("t1", "DIAG-ONE-DONE"),
        text("t2-prompt", "Second prompt."),
        keys("t2-send", &["Enter"]),
        wait_for("t2", "DIAG-TWO-DONE"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    extra.extend(env.iter().cloned());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &extra);
    drop(mock);
    (capture, ws)
}

fn mock(root: &Path) -> MockProvider {
    let mut args = vec![
        "--target-model".to_owned(),
        MODEL.into(),
        "--reply".into(),
        "ok".into(),
    ];
    for (name, script) in [
        ("one", text_script("msg_one", "DIAG-ONE-DONE")),
        ("two", text_script("msg_two", "DIAG-TWO-DONE")),
    ] {
        let path = root.join(format!("{name}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    MockProvider::start_with(root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}
