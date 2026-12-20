//! The screen-reader mode on a Windows pseudo console, driven through `tools/conpty-capture` and
//! compared with fixtures/terminal/screen-reader-120x40.json (seam S2): `--ax-screen-reader` and
//! `RYUZI_AX_SCREEN_READER` draw the launch, a Turn and a permission prompt as flat lines on the
//! main screen with the terminal's own cursor, at 120x40 and at 80x24 after a resize; the
//! accessibility and native-cursor variables show the terminal's cursor in the decorated
//! renderer; and the timing variables hold the first frame, park the cursor before a frame and
//! hold an announcement as the timed rules of research/register.md say (ADR 0004 names them).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, inverse_cells, keys, quick, resize, sleep, text, wait_for,
    wait_for_within, Capture, Probe, Step, COMMAND, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The recorded model line, and Ryuzi's: the Active Model's ID unchanged (ADR 0001).
const RECORDED_MODEL: &str = "Opus 5.5 · API Usage Billing";
const MODEL_LINE: &str = "claude-opus-5-5 · API Usage Billing";
const BANNER_FLAG: &str = "[Screen Reader Mode: on via flag]";
const BANNER_ENV: &str = "[Screen Reader Mode: on via env]";

fn fixture() -> Json {
    common::fixture("terminal/screen-reader-120x40.json")
}

fn recorded<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

fn snapshot<'a>(launch: &'a Json, label: &str) -> &'a Json {
    launch["snapshots"]
        .array()
        .iter()
        .find(|snapshot| snapshot["label"].str() == label)
        .unwrap_or_else(|| panic!("no snapshot {label}"))
}

/// A recorded line in Ryuzi's words: the name and version, the model line, the reply label and
/// the assistant's name of ADR 0001 and ADR 0003, and this run's working folder.
fn ours(line: &str, workspace: &Path) -> String {
    line.replace("{productName} v{version}", &format!("{PRODUCT} v{VERSION}"))
        .replace(RECORDED_MODEL, MODEL_LINE)
        .replace("claude: ", &format!("{COMMAND}: "))
        .replace("Claude wants", &format!("{PRODUCT} wants"))
        .replace("{workspacePath}", &workspace.display().to_string())
}

/// Whether `actual` is `template` with each placeholder standing for what it masks: a spinner
/// verb, a past-tense verb, whole seconds or a clock time.
fn same(template: &str, actual: &str) -> bool {
    let Some(start) = template.find('{') else {
        return template == actual;
    };
    let Some(end) = template[start..].find('}').map(|end| start + end + 1) else {
        return template == actual;
    };
    let Some(rest) = actual.strip_prefix(&template[..start]) else {
        return false;
    };
    let class = |c: char| match &template[start..end] {
        "{verb}" | "{pastVerb}" => c.is_alphabetic(),
        "{seconds}" => c.is_ascii_digit(),
        "{clock}" => c.is_ascii_digit() || ":APM ".contains(c),
        _ => false,
    };
    let taken: usize = rest
        .chars()
        .take_while(|c| class(*c))
        .map(char::len_utf8)
        .sum();
    // A clock ends with AM or PM; the text after a placeholder decides where it ends.
    (1..=taken)
        .rev()
        .any(|n| same(&template[end..], &rest[n..]))
}

/// The rows of a recorded snapshot in Ryuzi's words, by row.
fn expected_rows(snapshot: &Json, workspace: &Path) -> Vec<(usize, String)> {
    let Json::Object(rows) = &snapshot["rows"] else {
        panic!("rows is an object")
    };
    rows.iter()
        .map(|(row, text)| (row.parse().unwrap(), ours(text.str(), workspace)))
        .collect()
}

/// The effort notice's line, which the reference shows for a time after the launch: a row timed
/// from the launch, not compared (research/register.md, timed rows).
fn is_effort(line: &str) -> bool {
    line.starts_with("effort: ") && line.ends_with(" · /effort")
}

/// Whether `line` starts a numbered choice: `1. Yes`.
fn is_choice(line: &str) -> bool {
    line.split_once(". ")
        .is_some_and(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// `lines` as compared: without the effort notice's line, and with a choice that the screen's
/// width wrapped (its working folder's length differs from run to run) on one line; and, for
/// each line, the index of the compared line it went into.
fn compared(lines: &[String]) -> (Vec<String>, Vec<usize>) {
    let mut out: Vec<String> = Vec::new();
    let mut map = Vec::with_capacity(lines.len());
    let mut in_choice = false;
    for line in lines {
        if is_effort(line) {
            map.push(out.len());
            continue;
        }
        let continues = in_choice && !is_choice(line) && !line.starts_with("Select with numbers");
        if continues {
            let last = out.last_mut().unwrap();
            last.push(' ');
            last.push_str(line);
        } else {
            in_choice = is_choice(line);
            out.push(line.clone());
        }
        map.push(out.len() - 1);
    }
    (out, map)
}

/// The screen after `label` shows the recorded snapshot's lines from its first row, one per row
/// and blank rows below them, compared as [`compared`] says, with the cursor on the same line
/// and column.
fn assert_rows(capture: &Capture, label: &str, snapshot: &Json, workspace: &Path) {
    let screen = capture.screen(label);
    let expected = expected_rows(snapshot, workspace);
    let rows: Vec<String> = screen["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let shown = rows.iter().take_while(|row| !row.is_empty()).count();
    assert!(
        rows[shown..].iter().all(String::is_empty),
        "{label}: lines below a blank row: {rows:?}"
    );
    assert_eq!(
        expected.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        (0..expected.len()).collect::<Vec<_>>(),
        "{label}: the recorded lines start at row 0 and leave no row blank"
    );
    let (ours, our_map) = compared(&rows[..shown]);
    let recorded: Vec<String> = expected.into_iter().map(|(_, text)| text).collect();
    let (recorded, recorded_map) = compared(&recorded);
    assert_eq!(
        ours.len(),
        recorded.len(),
        "{label}: {ours:?} against {recorded:?}"
    );
    for (index, (actual, want)) in ours.iter().zip(&recorded).enumerate() {
        assert!(
            same(want, actual),
            "{label}: line {index} is {actual:?}, recorded {want:?}"
        );
    }
    let (row, column, visible) = recorded_cursor(snapshot);
    let (our_row, our_column, our_visible) = cursor(screen);
    let line_of = |map: &[usize], row: usize| map.get(row).copied().unwrap_or(row + 1000);
    assert_eq!(
        (line_of(&our_map, our_row), our_column, our_visible),
        (line_of(&recorded_map, row), column, visible),
        "{label}: the cursor's line, column and visibility"
    );
}

fn cursor(screen: &Json) -> (usize, usize, bool) {
    let cursor = &screen["cursor"];
    (
        cursor["row"].integer() as usize,
        cursor["col"].integer() as usize,
        cursor["visible"].bool(),
    )
}

fn recorded_cursor(snapshot: &Json) -> (usize, usize, bool) {
    cursor(snapshot)
}

fn queue(probe: &Probe, name: &str, script: String) -> String {
    let path = probe.dir("mock").join(format!("{name}.sse"));
    fs::write(&path, script).unwrap();
    path.display().to_string()
}

fn workspace(probe: &Probe) -> PathBuf {
    let ws = probe.home.join("ws");
    fs::create_dir_all(&ws).unwrap();
    probe.seed_profile(&[&ws]);
    ws
}

/// The recorded base launch: a reply, a Bash call answered at its prompt with 1 and Enter, the
/// mode cycled with Shift+Tab, a key typed and erased, and a resize to 80x24.
fn base_steps(held: &str, start: &str) -> Vec<Step> {
    let mut steps = vec![
        wait_for("start", start),
        text("type-p1", "Say hello."),
        wait_for("typed-p1", "Say hello."),
        keys("submit-p1", &["Enter"]),
        wait_for("p1", " · done "),
        text("type-p2", "Make a folder."),
        keys("submit-p2", &["Enter"]),
        wait_for("ask", "Esc to cancel"),
        keys("answer-1", &["1"]),
        keys("answer", &["Enter"]),
        wait_for("p2", "FOLDER_REPLY_TWO"),
        keys("mode", &["Shift+Tab"]),
        wait_for("held", held),
        text("mode-on", "x"),
        keys("erased", &["Backspace"]),
        resize("resize", 80, 24),
        wait_for("resized", "accept edits on (shift+tab to cycle)"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// Runs the base launch with `args` and `extra` variables.
fn base(args: &[&str], extra: &[(&'static str, &str)]) -> (Capture, PathBuf) {
    let screen_reader = args.contains(&"--ax-screen-reader")
        || extra
            .iter()
            .any(|(name, value)| *name == "RYUZI_AX_SCREEN_READER" && *value == "1");
    let held = match screen_reader {
        true => "[accept edits on]",
        false => "accept edits on",
    };
    let probe = Probe::new();
    let ws = workspace(&probe);
    let call = r#"{"command":"mkdir made","description":"Make a folder"}"#;
    let scripts = [
        queue(
            &probe,
            "reply",
            text_script("msg_f0236_1", "HELLO_REPLY_ONE"),
        ),
        queue(
            &probe,
            "bash",
            tool_use_script("msg_f0236_2", "toolu_f0236_2", "Bash", call),
        ),
        queue(
            &probe,
            "done",
            text_script("msg_f0236_3", "FOLDER_REPLY_TWO"),
        ),
    ];
    let mut mock_args = vec!["--reply", "ok", "--target-model", MODEL];
    for script in &scripts {
        mock_args.extend(["--queue-events", script.as_str()]);
    }
    let mock = MockProvider::start_with(&probe.dir("mock"), &mock_args);
    let mut variables = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    variables.extend(
        extra
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned())),
    );
    let mut launch = vec!["--permission-mode", "default"];
    launch.extend(args);
    // The quiet launch types the first prompt while only the banner is on screen.
    let header = format!("{PRODUCT} v{VERSION}");
    let start = if extra.contains(&("RYUZI_AX_STARTUP_QUIET_MS", "8000")) {
        BANNER_FLAG
    } else {
        &header
    };
    let capture = probe.launch_with(&launch, &ws, SIZE, &base_steps(held, start), &variables);
    assert_eq!(capture.exit_code(), 0);
    (capture, ws)
}

/// Each snapshot of the recorded base launch `name`, row by row, with its cursor.
fn assert_base(capture: &Capture, name: &str, ws: &Path) {
    let fixture = fixture();
    let launch = recorded(&fixture, name);
    for label in [
        "start", "typed-p1", "p1", "ask", "answer-1", "p2", "held", "mode-on", "erased",
    ] {
        let snapshot = snapshot(launch, label);
        assert_rows(capture, label, snapshot, ws);
        let (_, _, visible) = recorded_cursor(snapshot);
        let screen = capture.screen(label);
        assert!(
            visible,
            "{label}: the recorded cursor is the terminal's own"
        );
        assert!(!screen["modes"]["alternateScreen"].bool(), "{label}");
        assert!(inverse_cells(screen).is_empty(), "{label}: no drawn cursor");
    }
}

/// The resize redraws every line below the console host's reflow, from where the cursor stood,
/// without the banner: the recorded 80x24 screen from its first line of ours on.
fn assert_resized(capture: &Capture, name: &str, ws: &Path) {
    let fixture = fixture();
    let launch = recorded(&fixture, name);
    let snapshot = snapshot(launch, "resized");
    let screen = capture.screen("resized");
    assert_eq!(screen["size"]["columns"].integer() as usize, 80);
    // The host reflows the old cells first. The program then writes the flat header and
    // the first exchange again, with line breaks and without a second banner.
    let redraw = launch["chunks"]
        .array()
        .iter()
        .find(|chunk| {
            chunk["step"].str() == "resize" && chunk["text"].str().starts_with("{productName}")
        })
        .expect("recorded redraw");
    let prefix = redraw["text"].str().split_once("{pastVerb}").unwrap().0;
    let raw = [capture.raw_of("resize"), capture.raw_of("resized")].concat();
    assert!(
        String::from_utf8_lossy(&raw).contains(&ours(prefix, ws)),
        "{name}: the recorded flat lines are written again after resize"
    );
    let expected = expected_rows(snapshot, ws);
    let rows = screen["rows"].array();
    // The lines redrawn after the reflow: the recorded bottom rows, from the header's first.
    let first = expected
        .iter()
        .rposition(|(_, text)| text.ends_with(&format!("{PRODUCT} v{VERSION}")))
        .expect("the redrawn header");
    let redrawn = &expected[first + 1..];
    let bottom = 24 - redrawn.len();
    for (offset, (_, want)) in redrawn.iter().enumerate() {
        let actual = rows[bottom + offset].str().trim_end();
        assert!(
            same(want, actual),
            "resized: row {} is {actual:?}, recorded {want:?}",
            bottom + offset
        );
    }
    assert!(
        rows[bottom - 1]
            .str()
            .trim_end()
            .ends_with(&format!("{PRODUCT} v{VERSION}")),
        "resized: the header line is written where the cursor stood: {:?}",
        rows[bottom - 1].str()
    );
    assert_eq!(
        cursor(screen),
        recorded_cursor(snapshot),
        "resized: the cursor"
    );
}

/// What the program wrote first: the banner and a line break, before any other text.
fn assert_banner_first(capture: &Capture, banner: &str) {
    // The first step's output starts with the launch.
    let text = String::from_utf8_lossy(capture.raw_of("start"));
    let at = text.find(banner).expect("the banner");
    let before = &text[..at];
    assert!(
        is_sequence_text(before),
        "nothing visible before the banner: {before:?}"
    );
    assert!(
        text[at + banner.len()..].starts_with("\r\n"),
        "a line break ends the banner"
    );
    let shown = capture.transcript().join("\n");
    assert!(
        !shown.contains(['│', '─', '▐', '╌', '❯', '●', '✻']),
        "no border, logo or glyph in the screen-reader output: {shown}"
    );
}

/// Whether `text` holds only control sequences and their parameters.
fn is_sequence_text(text: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find('\x1b') {
        let visible = &rest[..at];
        if visible.chars().any(char::is_alphanumeric) {
            return false;
        }
        let tail = &rest[at + 1..];
        let end = match tail.chars().next() {
            Some('[') => tail[1..]
                .find(|c: char| ('@'..='~').contains(&c))
                .map(|n| n + 2),
            Some(']') => tail.find('\x07').map(|n| n + 1),
            _ => Some(1),
        };
        rest = &tail[end.unwrap_or(tail.len())..];
    }
    !rest.chars().any(char::is_alphanumeric)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_flag_draws_flat_lines_with_the_terminal_cursor() {
    let (capture, ws) = base(&["--ax-screen-reader"], &[]);
    assert_banner_first(&capture, BANNER_FLAG);
    assert_base(&capture, "flag", &ws);
    assert_resized(&capture, "flag", &ws);
    // The exit's resume command repeats the option.
    assert!(capture
        .transcript()
        .iter()
        .any(|line| line.contains("--ax-screen-reader --resume")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_variable_draws_flat_lines_and_names_itself() {
    let (capture, ws) = base(&[], &[("RYUZI_AX_SCREEN_READER", "1")]);
    assert_banner_first(&capture, BANNER_ENV);
    assert_base(&capture, "env", &ws);
    assert_resized(&capture, "env", &ws);
}

/// The flag wins over the variable set to 0, and the accessibility, native-cursor and editor
/// variables change nothing once the mode is on.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mode_wins_over_the_other_variables() {
    for (name, variables) in [
        ("flag-env0", &[("RYUZI_AX_SCREEN_READER", "0")][..]),
        ("accessibility-sr", &[("RYUZI_ACCESSIBILITY", "1")][..]),
        ("native-cursor-sr", &[("RYUZI_NATIVE_CURSOR", "1")][..]),
    ] {
        let (capture, ws) = base(&["--ax-screen-reader"], variables);
        assert_banner_first(&capture, BANNER_FLAG);
        assert_base(&capture, name, &ws);
    }
    let (capture, ws) = base(
        &[],
        &[
            ("RYUZI_AX_SCREEN_READER", "1"),
            ("RYUZI_AX_SCREEN_READER_FROM_EDITOR", "1"),
        ],
    );
    assert_banner_first(&capture, BANNER_ENV);
    assert_base(&capture, "from-editor", &ws);
}

/// In the decorated renderer, the accessibility and native-cursor variables show the terminal's
/// cursor at the caret with no drawn cursor cell; in the permission prompt the accessibility
/// variable puts it on the chosen option's pointer and the native-cursor one hides it. The
/// editor variable alone changes nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_cursor_variables_show_the_terminal_cursor() {
    let fixture = fixture();
    for (name, variables) in [
        ("plain", &[][..]),
        ("accessibility", &[("RYUZI_ACCESSIBILITY", "1")]),
        ("native-cursor", &[("RYUZI_NATIVE_CURSOR", "1")]),
        (
            "from-editor-alone",
            &[("RYUZI_AX_SCREEN_READER_FROM_EDITOR", "1")],
        ),
    ] {
        let (capture, _) = base(&[], variables);
        let launch = recorded(&fixture, name);
        for label in ["start", "typed-p1", "p1", "ask", "p2", "erased"] {
            let snapshot = snapshot(launch, label);
            let screen = capture.screen(label);
            let (row, column, visible) = recorded_cursor(snapshot);
            let drawn: Vec<(usize, usize)> = snapshot["inverse"]
                .array()
                .iter()
                .map(|cell| {
                    (
                        cell.array()[0].integer() as usize,
                        cell.array()[1].integer() as usize,
                    )
                })
                .collect();
            assert_eq!(
                cursor(screen).2,
                visible,
                "{name} {label}: the terminal's cursor is shown"
            );
            if visible {
                let (_, ours_column, _) = cursor(screen);
                let caret = &screen["rows"].array()[cursor(screen).0];
                assert_eq!(
                    ours_column, column,
                    "{name} {label}: the cursor's column ({caret:?})"
                );
                if label != "ask" {
                    assert_eq!(cursor(screen).0, row, "{name} {label}: the cursor's row");
                }
            }
            assert_eq!(
                inverse_cells(screen).is_empty(),
                drawn.is_empty(),
                "{name} {label}: the drawn cursor cell"
            );
            if label == "ask" && visible {
                let line = screen["rows"].array()[cursor(screen).0].str();
                assert!(
                    line[..].trim_start().starts_with('❯'),
                    "{name}: the cursor is on the chosen option: {line:?}"
                );
            }
        }
    }
}

/// The first frame waits for the startup quiet after the banner, 3000 ms by default and
/// `RYUZI_AX_STARTUP_QUIET_MS` when set, and comes at once with the first key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_first_frame_waits_for_the_startup_quiet() {
    for (quiet, slack) in [(None, 3_000), (Some("1000"), 1_000)] {
        let probe = Probe::new();
        let ws = workspace(&probe);
        let mut variables = vec![("ANTHROPIC_MODEL", MODEL.to_owned())];
        if let Some(quiet) = quiet {
            variables.push(("RYUZI_AX_STARTUP_QUIET_MS", quiet.to_owned()));
        }
        let mut steps = vec![wait_for_within(
            "start",
            &format!("{PRODUCT} v{VERSION}"),
            20_000,
        )];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&["--ax-screen-reader"], &ws, SIZE, &steps, &variables);
        let banner = capture.output_time_of(BANNER_FLAG, 0).expect("the banner");
        let header = capture
            .output_time_of(&format!("{PRODUCT} v{VERSION}"), banner)
            .expect("the first frame");
        assert!(
            header - banner >= slack - 50,
            "the first frame came {} ms after the banner, before the quiet of {slack} ms",
            header - banner
        );
        assert!(
            header - banner <= slack + 1_500,
            "the first frame came {} ms after the banner",
            header - banner
        );
    }
    // A key ends the quiet: the frame comes with it, long before 8000 ms.
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = vec![
        sleep("idle", 1_500),
        quick(text("key", "x")),
        wait_for("start", &format!("{PRODUCT} v{VERSION}")),
        keys("erase", &["Backspace"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
            ("RYUZI_AX_STARTUP_QUIET_MS", "8000".to_owned()),
        ],
    );
    let key = capture.input_times("key")[0];
    let header = capture
        .output_time_of(&format!("{PRODUCT} v{VERSION}"), 0)
        .expect("the first frame");
    assert!(
        (key..key + 1_000).contains(&header),
        "the first frame came {} ms after the key",
        header - key
    );
}

/// `RYUZI_AX_PREPARK_MS`: a frame that rewrites lines starts with the cursor parked at the
/// line's start and comes that long after it; text typed at the end of the draft is not held.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_rewriting_frame_waits_after_the_park() {
    let (capture, ws) = base(&["--ax-screen-reader"], &[("RYUZI_AX_PREPARK_MS", "2000")]);
    assert_base(&capture, "prepark", &ws);
    let typed = capture.input_times("type-p1")[0];
    let echo = capture
        .output_time_of("Say hello.", typed)
        .expect("the typed text");
    assert!(echo - typed < 1_000, "typed text is not held");
    let sent = capture.input_times("submit-p1")[0];
    let park = capture
        .output_time_of("\r", sent)
        .expect("the park before the frame");
    let frame = capture
        .output_time_of("you: Say hello.", sent)
        .expect("the Turn's frame");
    assert!(
        frame - park >= 1_950,
        "the frame came {} ms after the park",
        frame - park
    );
}

/// A mode change by Shift+Tab, unlike plan approval, does not hold the next key's echo.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mode_cycle_does_not_hold_the_next_key() {
    for (name, variable, value) in [
        ("quiet", "RYUZI_AX_STARTUP_QUIET_MS", "8000"),
        ("hold", "RYUZI_AX_ANNOUNCEMENT_HOLD_MS", "4000"),
        ("rewrite", "RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT", "1"),
    ] {
        let (capture, ws) = base(&["--ax-screen-reader"], &[(variable, value)]);
        assert_base(&capture, name, &ws);
        let typed = capture.input_times("mode-on")[0];
        let echo = capture.output_time_of("x", typed).expect("the typed key");
        assert!(echo - typed < 1_000, "{name}: the key was held");
    }
}

/// The plan exit's announcement is held: nothing is drawn over it for
/// `RYUZI_AX_ANNOUNCEMENT_HOLD_MS` (1000 ms by default); the next frame drops it, or keeps it
/// below the new lines with `RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT`.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_plan_exit_announcement_is_held() {
    let fixture = fixture();
    for (name, extra) in [
        ("plan-flag", &[][..]),
        ("plan-hold", &[("RYUZI_AX_ANNOUNCEMENT_HOLD_MS", "4000")]),
        (
            "plan-rewrite",
            &[("RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT", "1")],
        ),
        ("plan-prepark", &[("RYUZI_AX_PREPARK_MS", "2000")]),
        ("plan-quiet", &[("RYUZI_AX_STARTUP_QUIET_MS", "1000")]),
    ] {
        let hold = if name == "plan-hold" { 4_000 } else { 1_000 };
        let rewrite = name == "plan-rewrite";
        let probe = Probe::new();
        let ws = workspace(&probe);
        let plan = queue(
            &probe,
            "plan",
            tool_use_script("msg_f0236_p1", "toolu_f0236_p1", "ExitPlanMode", "{}"),
        );
        let reply = queue(
            &probe,
            "reply",
            text_script("msg_f0236_p2", "PLAN_REPLY_DONE"),
        );
        let mock = MockProvider::start_with(
            &probe.dir("mock"),
            &[
                "--reply",
                "ok",
                "--target-model",
                MODEL,
                "--queue-events",
                &plan,
                "--queue-events",
                &reply,
            ],
        );
        let mut variables = vec![
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        variables.extend(extra.iter().map(|&(name, value)| (name, value.to_owned())));
        let mut steps = vec![
            wait_for("start", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", "Plan it."),
            keys("submit", &["Enter"]),
            wait_for("plan-ask", "Exit plan mode?"),
            keys("plan-1", &["1"]),
            keys("plan-answer", &["Enter"]),
            wait_for_within("plan-done", "PLAN_REPLY_DONE", 20_000),
            sleep("plan-done-idle", 6_000),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(
            &["--permission-mode", "plan", "--ax-screen-reader"],
            &ws,
            SIZE,
            &steps,
            &variables,
        );
        let answered = capture.input_times("plan-answer")[0];
        let announced = capture
            .output_time_of("[manual mode on]", answered)
            .expect("the announcement");
        let reply = capture
            .output_time_of("PLAN_REPLY_DONE", announced)
            .expect("the reply");
        assert!(
            reply - announced >= hold - 50,
            "the reply came {} ms after the announcement held for {hold} ms",
            reply - announced
        );
        // The prompt as the recording shows it, and the screen 6 s after the reply.
        let launch = recorded(&fixture, name);
        for label in ["plan-ask", "plan-1"] {
            assert_rows(&capture, label, snapshot(launch, label), &ws);
        }
        assert_rows(
            &capture,
            "plan-done-idle",
            snapshot(launch, "plan-done"),
            &ws,
        );
        let screen = capture.screen("plan-done-idle");
        let rows: Vec<String> = screen["rows"]
            .array()
            .iter()
            .map(|row| row.str().trim_end().to_owned())
            .filter(|row| !row.is_empty())
            .collect();
        assert_eq!(
            rows.last().map(String::as_str) == Some("[manual mode on]"),
            rewrite,
            "the announcement after the reply: {rows:?}"
        );
        assert!(rows
            .iter()
            .any(|row| row == &format!("{COMMAND}: PLAN_REPLY_DONE")));
    }
}
