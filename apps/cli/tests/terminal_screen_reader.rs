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

use common::json::{quote, Json};
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, exit_when_idle, inverse_cells, keys, keys_apart, paste, post, quick, raw, resize,
    sleep, text, wait_for, wait_for_title, wait_for_title_change, wait_for_within, wait_gone,
    Capture, Probe, Step, COMMAND, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The recorded model line, and Ryuzi's: the Active Model's ID unchanged (ADR 0001).
const RECORDED_MODEL: &str = "Opus 5.5 · API Usage Billing";
const MODEL_LINE: &str = "claude-opus-5-5 · API Usage Billing";
const BANNER_FLAG: &str = "[Screen Reader Mode: on via flag]";
const BANNER_ENV: &str = "[Screen Reader Mode: on via env]";

/// The most milliseconds the first frame may take: a loaded computer starts the program slowly,
/// so the limit only ends a launch that hangs.
const START_MS: u64 = 60_000;

/// The first step of a launch: its first frame.
fn start() -> Step {
    wait_for_within("start", &format!("{PRODUCT} v{VERSION}"), START_MS)
}

/// After the text of a permission prompt: until the prompt takes keys. The shell gives a key it
/// reads before that to the draft, and a loaded computer can hold the shell between the frame and
/// the mark that it is drawn.
fn permission_taken(label: &str) -> Step {
    wait_for_title(&format!("{label} taken"), "▜")
}

/// [`permission_taken`] after the text of a question, of a new page of one or of a plan's dialog,
/// over which the title keeps its animation.
fn taken(label: &str) -> Step {
    wait_for_title_change(&format!("{label} taken"))
}

/// After [`taken`] for the review page, which asks y or n: past the 150 ms from its first frame on
/// in which it refuses keys.
fn review_rests(label: &str) -> Step {
    quick(sleep(&format!("{label} rested"), 300))
}

/// A launch's last steps: [`exit_when_idle`], with more presses before its last wait. A loaded
/// computer can write the two presses of both its pairs further apart than the exit window; each
/// press opens the window again, so two of these within it are enough. The first pair, when it is
/// written within the window, must still end the program alone.
fn leave() -> Vec<Step> {
    let mut steps = exit_when_idle().to_vec();
    let more = quick(keys_apart("ctrl-c-more", &["Ctrl+C"; 10], 200));
    steps.insert(steps.len() - 1, more);
    steps
}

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
        .replace("Claude's", &format!("{PRODUCT}'s"))
        .replace("should Claude", &format!("should {PRODUCT}"))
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
        "{clock}" | "{stamp}" => c.is_ascii_digit() || ":APM ".contains(c),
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

/// `lines` as compared: without the effort notice's line, and with a choice or a missing file's
/// error that the screen's width wrapped (its working folder's length differs from run to run)
/// on one line; and, for each line, the index of the compared line it went into.
fn compared(lines: &[String]) -> (Vec<String>, Vec<usize>) {
    let mut out: Vec<String> = Vec::new();
    let mut map = Vec::with_capacity(lines.len());
    let mut in_choice = false;
    for line in lines {
        if is_effort(line) {
            map.push(out.len());
            continue;
        }
        let folder = out.last().is_some_and(|last: &String| {
            last.starts_with("Error: File does not exist.") && !last.ends_with('.')
        });
        let continues =
            folder || in_choice && !is_choice(line) && !line.starts_with("Select with numbers");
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
/// mode cycled with Shift+Tab, a key typed and erased, and a resize to 80x24. `parks` says that a
/// frame that rewrites lines comes 2 s after the cursor parks.
fn base_steps(held: &str, start: &str, parks: bool) -> Vec<Step> {
    // The typed key in the draft: flat in the screen-reader mode, whose announcement is in
    // brackets, after the pointer otherwise.
    let reader = held.starts_with('[');
    let drawn = match reader {
        true => "$\u{a0} x",
        false => "❯\u{a0}x",
    };
    // The digit stays on the reader's answer line until Enter; the decorated prompt answers at
    // once, and no comparison reads its screen then.
    let answer = match reader {
        true => vec![
            acting(keys("answer-1", &["1"])),
            wait_for("answer-1", "Escape to cancel: 1"),
        ],
        false => vec![keys("answer-1", &["1"])],
    };
    // The recorded screen after Backspace still shows the key where the frame without it comes 2 s
    // later, so there the quiet after the key is all there is to wait for.
    let erased = match parks {
        true => vec![keys("erased", &["Backspace"])],
        false => vec![
            acting(keys("erased", &["Backspace"])),
            wait_gone("erased", drawn),
        ],
    };
    let mut steps = vec![
        wait_for_within("start", start, START_MS),
        text("type-p1", "Say hello."),
        wait_for("typed-p1", "Say hello."),
        keys("submit-p1", &["Enter"]),
        wait_for("p1", " · done "),
        text("type-p2", "Make a folder."),
        keys("submit-p2", &["Enter"]),
        wait_for("ask", "Esc to cancel"),
        permission_taken("ask"),
    ];
    // The parked frame of the prompt comes 2 s after the title, and nothing follows it.
    if parks {
        steps.push(sleep("ask-parked", 1_500));
    }
    steps.extend(answer);
    steps.extend([
        keys("answer", &["Enter"]),
        wait_for("p2-reply", "FOLDER_REPLY_TWO"),
        // The reply is drawn before its Turn ends: the snapshot is of the ended Turn.
        wait_gone("p2", "esc to interrupt"),
        keys("mode", &["Shift+Tab"]),
        wait_for("held", held),
        text("mode-type", "x"),
        wait_for("mode-on", drawn),
    ]);
    steps.extend(erased);
    steps.extend([
        resize("resize", 80, 24),
        wait_for("resized", "accept edits on (shift+tab to cycle)"),
    ]);
    steps.extend(leave());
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
    let parks = extra.contains(&("RYUZI_AX_PREPARK_MS", "2000"));
    let steps = base_steps(held, start, parks);
    let capture = probe.launch_with(&launch, &ws, SIZE, &steps, &variables);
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
    for (quiet, least) in [(None, 3_000), (Some("1000"), 1_000)] {
        let probe = Probe::new();
        let ws = workspace(&probe);
        let mut variables = vec![("ANTHROPIC_MODEL", MODEL.to_owned())];
        if let Some(quiet) = quiet {
            variables.push(("RYUZI_AX_STARTUP_QUIET_MS", quiet.to_owned()));
        }
        let mut steps = vec![start()];
        steps.extend(leave());
        let capture = probe.launch_with(&["--ax-screen-reader"], &ws, SIZE, &steps, &variables);
        let banner = capture.output_time_of(BANNER_FLAG, 0).expect("the banner");
        let header = capture
            .output_time_of(&format!("{PRODUCT} v{VERSION}"), banner)
            .expect("the first frame");
        assert!(
            header - banner >= least - 50,
            "the first frame came {} ms after the banner, before the quiet of {least} ms",
            header - banner
        );
    }
    // A key ends the quiet: the frame comes after it, long before the end of the quiet, which the
    // wait for the frame does not reach.
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = vec![
        sleep("idle", 1_500),
        quick(text("key", "x")),
        start(),
        keys("erase", &["Backspace"]),
    ];
    steps.extend(leave());
    let capture = probe.launch_with(
        &["--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
            ("RYUZI_AX_STARTUP_QUIET_MS", "300000".to_owned()),
        ],
    );
    let key = capture.input_times("key")[0];
    let header = capture
        .output_time_of(&format!("{PRODUCT} v{VERSION}"), 0)
        .expect("the first frame");
    assert!(
        header >= key,
        "the first frame came {} ms before the key",
        key - header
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
    assert!(echo - typed < 1_950, "typed text is not held");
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
    // The last value is how long the key would be held.
    for (name, variable, value, hold) in [
        ("quiet", "RYUZI_AX_STARTUP_QUIET_MS", "8000", 8_000),
        ("hold", "RYUZI_AX_ANNOUNCEMENT_HOLD_MS", "4000", 4_000),
        ("rewrite", "RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT", "1", 1_000),
    ] {
        let (capture, ws) = base(&["--ax-screen-reader"], &[(variable, value)]);
        assert_base(&capture, name, &ws);
        let typed = capture.input_times("mode-type")[0];
        let echo = capture.output_time_of("x", typed).expect("the typed key");
        assert!(echo - typed < hold, "{name}: the key was held");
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
            start(),
            text("prompt", "Plan it."),
            keys("submit", &["Enter"]),
            wait_for("plan-ask", "Exit plan mode?"),
            taken("plan-ask"),
            keys("plan-digit", &["1"]),
            wait_for("plan-1", "to cancel: 1"),
            keys("plan-answer", &["Enter"]),
            wait_for_within("plan-done", "PLAN_REPLY_DONE", 20_000),
            sleep("plan-done-idle", 6_000),
        ];
        steps.extend(leave());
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

// Questions, prompts and grouped calls in the screen-reader mode (ticket 83), compared with
// fixtures/terminal/screen-reader-questions-and-groups-120x40.json.

const QUESTIONS: &str = "terminal/screen-reader-questions-and-groups-120x40.json";
const COLOR: &str = r#"{"questions":[{"question":"Which color?","header":"Color","options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option"}],"multiSelect":false}]}"#;
const TWO: &str = r#"{"questions":[{"question":"Which color?","header":"Color","options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option"}],"multiSelect":false},{"question":"Which size?","header":"Size","options":[{"label":"Small","description":"Small option"},{"label":"Large","description":"Large option"}],"multiSelect":false}]}"#;
/// The start of a numbered prompt's answer line.
const ANSWER: &str = "Select with numbers";

/// A mock reply of the recording: a tool call (its name and input JSON, `{workspace}` standing
/// for the working folder) or a text reply.
enum Reply {
    Call(&'static str, &'static str),
    /// A call whose input is built for the launch.
    Built(&'static str, String),
    Text(&'static str),
}

/// How a launch of the questions or the details recording runs: its permission mode, whether the
/// workspace's local settings allow Bash, Read, Grep, Glob, Edit and Write, whether each reply
/// waits for its ticks, and what its note.txt holds before the launch.
struct Launch {
    name: &'static str,
    mode: &'static str,
    allow: bool,
    held: bool,
    note: Option<&'static str>,
}

impl Launch {
    fn new(name: &'static str) -> Launch {
        Launch {
            name,
            mode: "default",
            allow: false,
            held: false,
            note: None,
        }
    }
}

/// One launch in the screen-reader mode against the mock with `replies`; `steps` gets the mock.
/// The workspace holds the recording's sample.txt and other.txt. Returns the capture, the
/// workspace and the mock's requests.
fn reader_run(
    launch: Launch,
    replies: &[Reply],
    steps: impl FnOnce(&MockProvider) -> Vec<Step>,
) -> (Capture, PathBuf, Vec<Json>) {
    let probe = Probe::new();
    let ws = workspace(&probe);
    fs::write(ws.join("sample.txt"), "alpha\nneedle one\nbeta\n").unwrap();
    // The details recording's `missing` launch searched a folder with sample.txt alone.
    if launch.name != "missing" {
        fs::write(ws.join("other.txt"), "omega\nneedle two\n").unwrap();
    }
    if let Some(note) = launch.note {
        fs::write(ws.join("note.txt"), note).unwrap();
    }
    if launch.allow {
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(
            ws.join(".ryuzi/settings.local.json"),
            r#"{"permissions":{"allow":["Bash","Read","Grep","Glob","Edit","Write"]}}"#,
        )
        .unwrap();
    }
    let escaped = ws.display().to_string().replace('\\', "\\\\");
    let mut args: Vec<String> = vec!["--reply".into(), "ok".into(), "--target-model".into()];
    args.push(MODEL.into());
    if launch.held {
        args.push("--manual-ticks".into());
    }
    for (index, reply) in replies.iter().enumerate() {
        let id = format!("{}_{index}", launch.name.replace('-', "_"));
        let call = |tool: &str, input: &str| {
            tool_use_script(
                &format!("msg_{id}"),
                &format!("toolu_{id}"),
                tool,
                &input.replace("{workspace}", &escaped),
            )
        };
        let script = match reply {
            Reply::Call(tool, input) => call(tool, input),
            Reply::Built(tool, input) => call(tool, input),
            Reply::Text(text) => text_script(&format!("msg_{id}"), text),
        };
        args.extend(["--queue-events".into(), queue(&probe, &id, script)]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let steps = steps(&mock);
    let capture = probe.launch_with(
        &["--permission-mode", launch.mode, "--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{}", launch.name);
    (capture, ws, mock.finish())
}

/// The recorded launch `name` of the questions recording.
fn question_launch(fixture: &Json, name: &str) -> Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
        .clone()
}

/// The screen after each of `labels` is the recorded snapshot of the same label, row by row with
/// its cursor.
fn assert_snapshots(capture: &Capture, launch: &Json, labels: &[&str], ws: &Path) {
    for label in labels {
        assert_rows(capture, label, snapshot(launch, label), ws);
    }
}

/// The first steps of a launch: the first frame, then `prompt` sent.
fn send(tag: &str, prompt: &str) -> Vec<Step> {
    vec![
        start(),
        text(&format!("type-{tag}"), prompt),
        keys(&format!("submit-{tag}"), &["Enter"]),
    ]
}

/// `steps`, with the snapshot of each step of `labels` taken once its recorded lines are drawn:
/// one taken as soon as a key's output pauses can still show the line before the key. The lines
/// waited for are the last ones, after any that this run words or wraps in its own way.
fn settled(launch: &Json, labels: &[&str], steps: Vec<Step>) -> Vec<Step> {
    let drawn = |step: Step| {
        let label = step.label();
        if !labels.contains(&label.as_str()) {
            return vec![step];
        }
        let lines = expected_rows(snapshot(launch, &label), Path::new("{workspacePath}"));
        let mut lines: Vec<String> = lines.into_iter().map(|(_, line)| line).collect();
        if let Some(at) = lines.iter().rposition(|line| line.contains('{')) {
            let wrapped = is_choice(&lines[at]);
            let after = lines[at + 1..].iter();
            let rest =
                after.take_while(|line| wrapped && !is_choice(line) && !line.starts_with(ANSWER));
            lines.drain(..=at + rest.count());
        }
        // The draft's line comes back with the end of a Turn, which its step waits for.
        if lines.last().is_none_or(|line| line.starts_with('$')) {
            return vec![step];
        }
        let lines = lines.join("\n") + "\n";
        vec![acting(step), wait_for(&label, &lines)]
    };
    steps.into_iter().flat_map(drawn).collect()
}

/// The steps of a prompt answered once it takes keys: key 1, Backspace, key 1, then Enter.
fn digit_steps(tag: &str) -> Vec<Step> {
    vec![
        keys(&format!("{tag}-1"), &["1"]),
        keys(&format!("{tag}-bs"), &["Backspace"]),
        keys(&format!("{tag}-1b"), &["1"]),
        keys(&format!("{tag}-enter"), &["Enter"]),
    ]
}

/// Waits for the reply `text` of a Turn and the end of its Turn: the footer without its
/// interrupt hint.
fn done(label: &str, text: &str) -> [Step; 2] {
    [
        wait_for(&format!("{label}-reply"), &format!("{COMMAND}: {text}")),
        wait_gone(label, "esc to interrupt"),
    ]
}

/// The tool results Ryuzi sent, each once in the order first sent, are the recorded ones: in the
/// same order, failed or not, with the same lines. The lines are compared in any order: the order
/// of a Glob's files is the tool's, which this ticket does not change (the recording lists
/// sample.txt before other.txt, Ryuzi after it).
fn assert_tool_results(requests: &[Json], launch: &Json, ws: &Path) {
    let mut sent: Vec<(bool, String)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for request in requests {
        let body = Json::parse(request["bodyUtf8"].str());
        let Some(messages) = body.get("messages") else {
            continue;
        };
        for message in messages.array() {
            let Json::Array(content) = &message["content"] else {
                continue;
            };
            for block in content {
                if block["type"].str() != "tool_result" {
                    continue;
                }
                let id = block["tool_use_id"].str().to_owned();
                if seen.contains(&id) {
                    continue;
                }
                let text = match &block["content"] {
                    Json::Array(parts) => parts
                        .iter()
                        .map(|part| part["text"].str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    other => other.str().to_owned(),
                };
                let failed = matches!(block.get("is_error"), Some(Json::Bool(true)));
                seen.push(id);
                sent.push((failed, text));
            }
        }
    }
    let recorded: Vec<(bool, String)> = launch["requests"]
        .array()
        .iter()
        .flat_map(|request| request["toolResults"].array())
        .map(|result| {
            (
                matches!(result["isError"], Json::Bool(true)),
                result["content"]
                    .str()
                    .replace("{workspacePath}", &ws.display().to_string()),
            )
        })
        .collect();
    let lines = |results: Vec<(bool, String)>| -> Vec<(bool, Vec<String>)> {
        results
            .into_iter()
            .map(|(failed, text)| {
                let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
                lines.sort();
                (failed, lines)
            })
            .collect()
    };
    assert_eq!(
        lines(sent),
        lines(recorded),
        "the tool results reach the Provider"
    );
}

/// The lines of the running Turn of `prompt` while its reply is held, from `you: <prompt>` to the
/// line before the spinner: the recorded ones against ours.
fn assert_active(capture: &Capture, launch: &Json, label: &str, prompt: &str, ws: &Path) {
    let expected: Vec<String> = expected_rows(snapshot(launch, label), ws)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    let you = format!("you: {prompt}");
    let from = expected
        .iter()
        .position(|line| *line == you)
        .expect("the prompt");
    let to = expected
        .iter()
        .position(|line| line == "{verb}…")
        .expect("the spinner");
    let rows: Vec<String> = capture.screen(label)["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let at = rows
        .iter()
        .position(|line| *line == you)
        .unwrap_or_else(|| panic!("{label}: our prompt in {rows:?}"));
    let ours = &rows[at..(at + to - from).min(rows.len())];
    let want = &expected[from..to];
    assert!(
        ours.len() == want.len()
            && ours
                .iter()
                .zip(want)
                .all(|(actual, want)| same(want, actual)),
        "{label}: {ours:?}, recorded {want:?}"
    );
}

/// A single-select question answered digit by digit: the flat question without a permission
/// prefix, the digits on the answer line until Enter, nothing answered by the first digit, and
/// the answer that reaches the Provider.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_question_takes_its_digits_until_enter() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "question");
    let labels = ["q-ask", "q-1", "q-bs", "q-1b", "q-done"];
    let (capture, ws, requests) = reader_run(
        Launch::new("question"),
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("QUESTION-DONE"),
        ],
        |_| {
            let mut steps = send("q", "Ask me.");
            steps.extend([wait_for("q-ask", ANSWER), taken("q-ask")]);
            steps.extend(digit_steps("q"));
            steps.extend(done("q-done", "QUESTION-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);
}

/// Two questions: each page takes its own digits, the heading marks the answered ones, and the
/// review page reads the answers, asks y or n, refuses a digit and submits on y.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_review_page_reads_its_answers_and_asks_y_or_n() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "review");
    let mut labels = vec!["v-ask".to_owned()];
    for tag in ["v", "v2", "v3"] {
        for step in ["1", "bs", "1b", "enter"] {
            labels.push(format!("{tag}-{step}"));
        }
    }
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let (capture, ws, _) = reader_run(
        Launch::new("review"),
        &[
            Reply::Call("AskUserQuestion", TWO),
            Reply::Text("REVIEW-DONE"),
        ],
        |_| {
            let mut steps = send("v", "Ask me twice.");
            steps.extend([wait_for("v-ask", ANSWER), taken("v-ask")]);
            steps.extend(digit_steps("v"));
            steps.push(taken("v-enter"));
            steps.extend(digit_steps("v2"));
            steps.extend([taken("v2-enter"), review_rests("v2-enter")]);
            steps.extend(digit_steps("v3"));
            steps.push(keys("v-cancel", &["Escape"]));
            steps.push(wait_for("v-declined", "Declined"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);

    let launch = question_launch(&fixture, "review-y");
    let labels = ["w-2", "w-2-enter", "w2-1", "w2-1-enter", "w3-y", "w-done"];
    let (capture, ws, requests) = reader_run(
        Launch::new("review-y"),
        &[
            Reply::Call("AskUserQuestion", TWO),
            Reply::Text("REVIEWY-DONE"),
        ],
        |_| {
            let mut steps = send("w", "Ask me twice.");
            steps.extend([
                wait_for("w-ask", ANSWER),
                taken("w-ask"),
                keys("w-2", &["2"]),
                keys("w-2-enter", &["Enter"]),
                taken("w-2-enter"),
                keys("w2-1", &["1"]),
                keys("w2-1-enter", &["Enter"]),
                taken("w2-1-enter"),
                review_rests("w2-1-enter"),
                text("w3-y", "y"),
                keys("w3-y-enter", &["Enter"]),
            ]);
            steps.extend(done("w-done", "REVIEWY-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);
}

/// Refused numbers are named above the answer line until the next digit; an empty Enter and a
/// stray letter do nothing; Escape with a digit typed declines and sends nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn refused_numbers_and_escape() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "refusals");
    let labels = [
        "n-ask",
        "n-enter-empty",
        "n-9",
        "n-9-enter",
        "n-a",
        "n-a-enter",
        "n-enter-again",
        "n-0",
        "n-0-enter",
        "n-2",
        "n-done",
    ];
    let (capture, ws, requests) = reader_run(
        Launch::new("refusals"),
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("REFUSALS-DONE"),
        ],
        |_| {
            let mut steps = send("n", "Ask me.");
            steps.extend([
                wait_for("n-ask", ANSWER),
                taken("n-ask"),
                keys("n-enter-empty", &["Enter"]),
                keys("n-9", &["9"]),
                keys("n-9-enter", &["Enter"]),
                text("n-a", "a"),
                keys("n-a-enter", &["Enter"]),
                keys("n-enter-again", &["Enter"]),
                keys("n-0", &["0"]),
                keys("n-0-enter", &["Enter"]),
                keys("n-2", &["2"]),
                keys("n-2-enter", &["Enter"]),
            ]);
            steps.extend(done("n-done", "REFUSALS-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);

    let launch = question_launch(&fixture, "escape");
    let labels = ["e-1", "e-esc"];
    let (capture, ws, requests) = reader_run(
        Launch::new("escape"),
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("ESCAPE-DONE"),
        ],
        |_| {
            let mut steps = send("e", "Ask me.");
            steps.extend([
                wait_for("e-ask", ANSWER),
                taken("e-ask"),
                keys("e-1", &["1"]),
                keys("e-escape", &["Escape"]),
                wait_for("e-declined", "Declined"),
                wait_gone("e-esc", "esc to interrupt"),
            ]);
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);
}

/// Other is chosen by its number and takes digits and letters as text; an empty Enter asks for
/// text, Escape returns to the list, and the message stays until a digit is typed there.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn other_takes_text_and_escape_returns_to_the_list() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "other");
    let labels = ["o-3", "o-enter", "o-5", "o-x", "o-done"];
    let (capture, ws, requests) = reader_run(
        Launch::new("other"),
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("OTHER-DONE"),
        ],
        |_| {
            let mut steps = send("o", "Ask me.");
            steps.extend([
                wait_for("o-ask", ANSWER),
                taken("o-ask"),
                keys("o-3", &["3"]),
                keys("o-enter", &["Enter"]),
                keys("o-5", &["5"]),
                text("o-x", "x"),
                keys("o-enter2", &["Enter"]),
            ]);
            steps.extend(done("o-done", "OTHER-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);

    let launch = question_launch(&fixture, "other-esc");
    let labels = [
        "z-3",
        "z-3-enter",
        "z-empty-enter",
        "z-ab",
        "z-bs",
        "z-esc",
        "z-1",
        "z-done",
    ];
    let (capture, ws, requests) = reader_run(
        Launch::new("other-esc"),
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("OTHERESC-DONE"),
        ],
        |_| {
            let mut steps = send("z", "Ask me.");
            steps.extend([
                wait_for("z-ask", ANSWER),
                taken("z-ask"),
                keys("z-3", &["3"]),
                keys("z-3-enter", &["Enter"]),
                keys("z-empty-enter", &["Enter"]),
                text("z-ab", "ab"),
                keys("z-bs", &["Backspace"]),
                keys("z-esc", &["Escape"]),
                keys("z-1", &["1"]),
                keys("z-1-enter", &["Enter"]),
            ]);
            steps.extend(done("z-done", "OTHERESC-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);
}

/// A digit typed before the question is drawn stays in the draft, out of the answer line, and
/// the draft comes back after the answer.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_digit_before_the_question_stays_in_the_draft() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "early");
    let labels = ["y-ask", "y-1", "y-bs", "y-1b", "y-done"];
    let (capture, ws, requests) = reader_run(
        Launch {
            held: true,
            ..Launch::new("early")
        },
        &[
            Reply::Call("AskUserQuestion", COLOR),
            Reply::Text("EARLY-DONE"),
        ],
        |mock| {
            let tick = format!("{}/__mock/tick?n=6", mock.base_url());
            let mut steps = send("y", "Ask me.");
            steps.extend([
                wait_for("y-sent", "you: Ask me."),
                text("y-early-key", "1"),
                wait_for("y-early", "$\u{a0} 1"),
                post("y-release", &tick),
                wait_for("y-ask", ANSWER),
                taken("y-ask"),
            ]);
            steps.extend(digit_steps("y"));
            steps.push(post("y-reply", &tick));
            steps.extend(done("y-done", "EARLY-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);
}

/// The permission and plan prompts keep their `Permission Required:` title and take the same
/// digits as before.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_and_plan_prompts_keep_their_prefix() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "permission");
    let labels = ["p-ask", "p-1", "p-bs", "p-1b", "p-done"];
    let (capture, ws, requests) = reader_run(
        Launch::new("permission"),
        &[
            Reply::Call(
                "Bash",
                r#"{"command":"mkdir made","description":"Make a folder"}"#,
            ),
            Reply::Text("PERMISSION-DONE"),
        ],
        |_| {
            let mut steps = send("p", "Make a folder.");
            steps.extend([
                wait_for("p-ask", "Esc to cancel"),
                permission_taken("p-ask"),
            ]);
            steps.extend(digit_steps("p"));
            steps.extend(done("p-done", "PERMISSION-DONE"));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
    assert_tool_results(&requests, &launch, &ws);

    let launch = question_launch(&fixture, "plan");
    let labels = ["x-ask", "x-1", "x-bs", "x-1b"];
    let (capture, ws, _) = reader_run(
        Launch {
            mode: "plan",
            ..Launch::new("plan")
        },
        &[
            Reply::Call(
                "ExitPlanMode",
                r##"{"plan":"# Plan\n\n1. Make the folder made.\n"}"##,
            ),
            Reply::Text("PLAN-DONE"),
        ],
        |_| {
            let mut steps = send("x", "Plan it.");
            steps.extend([wait_for("x-ask", "Exit plan mode?"), taken("x-ask")]);
            steps.extend(digit_steps("x"));
            steps.push(wait_for("x-done", &format!("{COMMAND}: PLAN-DONE")));
            steps.extend(leave());
            settled(&launch, &labels, steps)
        },
    );
    assert_snapshots(&capture, &launch, &labels, &ws);
}

/// The steps of one Turn whose `calls` calls run before its held reply: the calls released, the
/// prompt sent, the running Turn taken once `active` shows, then the reply released and the
/// Turn's end taken.
fn held_turn(
    mock: &MockProvider,
    tag: &str,
    prompt: &str,
    calls: usize,
    active: &str,
    reply: &str,
) -> Vec<Step> {
    let tick = |n: usize| format!("{}/__mock/tick?n={n}", mock.base_url());
    let mut steps = vec![
        post(&format!("{tag}-calls"), &tick(6 * calls)),
        text(&format!("type-{tag}"), prompt),
        keys(&format!("submit-{tag}"), &["Enter"]),
        wait_for(&format!("{tag}-active"), active),
        post(&format!("{tag}-release"), &tick(6)),
    ];
    steps.extend(done(&format!("{tag}-done"), reply));
    steps
}

/// Consecutive reads and searches stay collapsed with their counts, the hint `(ctrl+o to
/// expand)` and a failure count once the group ends; the running group is read as a call with
/// its latest target; each result reaches the Provider.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reads_and_searches_stay_collapsed_with_their_counts() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "reads");
    let sample = r#"{"file_path":"{workspace}\\sample.txt"}"#;
    let turns = [
        (
            "r1",
            "Read both.",
            2,
            "tool: Reading 2 files…",
            "READS-DONE",
        ),
        (
            "r2",
            "Search both.",
            2,
            "tool: Searching for 2 patterns…",
            "SEARCHES-DONE",
        ),
        (
            "r3",
            "Read a missing one.",
            2,
            "tool error: Reading 2 files…",
            "FAILREAD-DONE",
        ),
        (
            "r4",
            "Cat and grep.",
            2,
            "tool: Searching for 1 pattern, reading 1 file…",
            "BASHREAD-DONE",
        ),
    ];
    let (capture, ws, requests) = reader_run(
        Launch {
            allow: true,
            held: true,
            ..Launch::new("reads")
        },
        &[
            Reply::Call("Read", sample),
            Reply::Call("Read", r#"{"file_path":"{workspace}\\other.txt"}"#),
            Reply::Text("READS-DONE"),
            Reply::Call(
                "Grep",
                r#"{"pattern":"needle","path":"{workspace}\\sample.txt"}"#,
            ),
            Reply::Call("Glob", r#"{"pattern":"*.txt"}"#),
            Reply::Text("SEARCHES-DONE"),
            Reply::Call("Read", sample),
            Reply::Call("Read", r#"{"file_path":"{workspace}\\missing.txt"}"#),
            Reply::Text("FAILREAD-DONE"),
            Reply::Call(
                "Bash",
                r#"{"command":"cat sample.txt","description":"Show the sample"}"#,
            ),
            Reply::Call(
                "Bash",
                r#"{"command":"grep needle sample.txt","description":"Find the needle"}"#,
            ),
            Reply::Text("BASHREAD-DONE"),
        ],
        |mock| {
            let mut steps = vec![start()];
            for (tag, prompt, calls, active, reply) in turns {
                steps.extend(held_turn(mock, tag, prompt, calls, active, reply));
            }
            steps.extend(leave());
            steps
        },
    );
    for (tag, prompt, ..) in turns {
        assert_active(&capture, &launch, &format!("{tag}-active"), prompt, &ws);
        assert_snapshots(&capture, &launch, &[format!("{tag}-done").as_str()], &ws);
    }
    assert_tool_results(&requests, &launch, &ws);
}

/// Ordinary Bash calls are read one by one, as `tool:` calls with `Done` or their output; a
/// failed one as `tool error:` with its error; between them reads and searches stay collapsed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ordinary_bash_calls_are_read_one_by_one() {
    let fixture = common::fixture(QUESTIONS);
    let launch = question_launch(&fixture, "bash");
    let turns = [
        (
            "b1",
            "Make two.",
            2,
            "tool: Bash (mkdir also)\nDone",
            "TWOBASH-DONE",
        ),
        ("b2", "Make again.", 1, "File exists", "FAILBASH-DONE"),
        (
            "b3",
            "Mix them.",
            4,
            "tool: Searching for 1 pattern, reading 1 file…",
            "MIXBASH-DONE",
        ),
    ];
    let (capture, ws, requests) = reader_run(
        Launch {
            allow: true,
            held: true,
            ..Launch::new("bash")
        },
        &[
            Reply::Call(
                "Bash",
                r#"{"command":"mkdir made","description":"Make a folder"}"#,
            ),
            Reply::Call(
                "Bash",
                r#"{"command":"mkdir also","description":"Make another folder"}"#,
            ),
            Reply::Text("TWOBASH-DONE"),
            Reply::Call(
                "Bash",
                r#"{"command":"mkdir made","description":"Make the folder again"}"#,
            ),
            Reply::Text("FAILBASH-DONE"),
            Reply::Call(
                "Bash",
                r#"{"command":"cat sample.txt","description":"Show the sample"}"#,
            ),
            Reply::Call(
                "Bash",
                r#"{"command":"mkdir third","description":"Make a third folder"}"#,
            ),
            Reply::Call("Read", r#"{"file_path":"{workspace}\\sample.txt"}"#),
            Reply::Call(
                "Bash",
                r#"{"command":"grep needle sample.txt","description":"Find the needle"}"#,
            ),
            Reply::Text("MIXBASH-DONE"),
        ],
        |mock| {
            let mut steps = vec![start()];
            for (tag, prompt, calls, active, reply) in turns {
                steps.extend(held_turn(mock, tag, prompt, calls, active, reply));
            }
            steps.extend(leave());
            steps
        },
    );
    for (tag, prompt, ..) in turns {
        assert_active(&capture, &launch, &format!("{tag}-active"), prompt, &ws);
        assert_snapshots(&capture, &launch, &[format!("{tag}-done").as_str()], &ws);
    }
    assert_tool_results(&requests, &launch, &ws);

    let launch = question_launch(&fixture, "output");
    let (capture, ws, _) = reader_run(
        Launch {
            allow: true,
            held: true,
            ..Launch::new("output")
        },
        &[
            Reply::Call(
                "Bash",
                r#"{"command":"printf hello","description":"Print a word"}"#,
            ),
            Reply::Text("OUTPUT-DONE"),
        ],
        |mock| {
            let mut steps = vec![start()];
            steps.extend(held_turn(
                mock,
                "o1",
                "Print it.",
                1,
                "tool: Bash (printf hello)\nhello",
                "OUTPUT-DONE",
            ));
            steps.extend(leave());
            steps
        },
    );
    assert_active(&capture, &launch, "o1-active", "Print it.", &ws);
    assert_snapshots(&capture, &launch, &["o1-done"], &ws);
}

const DETAILS: &str = "terminal/screen-reader-details-120x40.json";
/// The end of the detailed transcript's last line.
const DETAILED: &str = "ctrl+e to show all";
const RUN: [(&str, &str); 1] = [("Run it.", "CASE-DONE")];

/// One launch of the details recording: `turns` as each prompt and the text its Turn ends on,
/// then Ctrl+O and Ctrl+O again. The snapshots are `before`, `detail` and `back`.
fn details(launch: Launch, replies: &[Reply], turns: &[(&str, &str)]) -> (Capture, PathBuf) {
    let launch = Launch {
        allow: true,
        ..launch
    };
    let (capture, ws, _) = reader_run(launch, replies, |_| {
        let mut steps = vec![start()];
        for (index, (prompt, end)) in turns.iter().enumerate() {
            steps.push(text(&format!("type-{index}"), prompt));
            steps.push(keys(&format!("submit-{index}"), &["Enter"]));
            steps.push(wait_for(&format!("end-{index}"), end));
            steps.push(wait_gone(&format!("done-{index}"), "esc to interrupt"));
        }
        steps.extend([
            wait_gone("before", "esc to interrupt"),
            keys("open", &["Ctrl+O"]),
            wait_for("detail", DETAILED),
            keys("close", &["Ctrl+O"]),
            wait_gone("back", DETAILED),
        ]);
        steps.extend(leave());
        steps
    });
    (capture, ws)
}

/// The screens before Ctrl+O, after it and after the second one are the recorded ones of the
/// launch `name`, and the lines the recording saw leave the screen were written in that order.
fn assert_details(capture: &Capture, name: &str, ws: &Path) {
    let fixture = common::fixture(DETAILS);
    let recorded = question_launch(&fixture, name);
    for label in ["before", "detail", "back"] {
        assert_rows(capture, label, snapshot(&recorded, label), ws);
    }
    let Some(scrolled) = snapshot(&recorded, "detail").get("scrolledOff") else {
        return;
    };
    let written = capture.transcript();
    let mut from = 0;
    for line in scrolled.array() {
        let want = ours(line.str(), ws);
        if want.starts_with("{omitted ") {
            continue;
        }
        from += written[from..]
            .iter()
            .position(|row| same(&want, row.trim_end()))
            .unwrap_or_else(|| panic!("{name}: {want:?} was not written after line {from}"))
            + 1;
    }
}

/// [`assert_details`] for a detailed screen whose words are partly the tool's own: `ours` turns
/// the recorded lines and the shown ones into what both must say.
fn assert_adapted(
    capture: &Capture,
    name: &str,
    ws: &Path,
    adapt: impl Fn(&mut Vec<String>, &mut Vec<String>),
) {
    let fixture = common::fixture(DETAILS);
    let recorded = question_launch(&fixture, name);
    for label in ["before", "back"] {
        assert_rows(capture, label, snapshot(&recorded, label), ws);
    }
    let detail = snapshot(&recorded, "detail");
    let want: Vec<String> = expected_rows(detail, ws)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    let screen = capture.screen("detail");
    let shown: Vec<String> = screen["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect();
    assert_eq!(
        cursor(screen),
        (shown.len() - 1, recorded_cursor(detail).1, true),
        "{name}: the cursor ends the last line"
    );
    let (mut want, _) = compared(&want);
    let (mut rows, _) = compared(&shown);
    adapt(&mut want, &mut rows);
    assert_eq!(rows.len(), want.len(), "{name}: {rows:?} against {want:?}");
    for (actual, want) in rows.iter().zip(&want) {
        assert!(same(want, actual), "{name}: {actual:?}, recorded {want:?}");
    }
}

/// A search's files are Ryuzi's to order (as `assert_tool_results` compares a Glob's): their
/// names under its count are compared in any order.
fn any_order(want: &mut Vec<String>, rows: &mut Vec<String>) {
    for lines in [want, rows] {
        let found = lines
            .iter()
            .position(|line| line.starts_with("Found "))
            .expect("the search's count");
        let files = lines[found + 1..]
            .iter()
            .take_while(|line| line.ends_with(".txt"))
            .count();
        lines[found + 1..found + 1 + files].sort();
    }
}

/// The words of a Read's failed input check are the tool's: Ryuzi says it in one line, the
/// recording in two.
fn own_words(want: &mut Vec<String>, _: &mut Vec<String>) {
    let at = want
        .iter()
        .position(|line| line.starts_with("Error: InputValidationError: "))
        .expect("the recorded error");
    want.splice(
        at..at + 2,
        ["Error: InputValidationError: Read failed due to missing or invalid input".to_owned()],
    );
}

/// Ctrl+O reads each call of a group with its result, a failed one after `tool error:`, and a
/// second Ctrl+O returns to the counts.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_each_call_of_a_group() {
    let sample = r#"{"file_path":"{workspace}\\sample.txt"}"#;
    for (name, mut replies) in [
        (
            "group",
            vec![
                Reply::Call("Read", sample),
                Reply::Call("Read", r#"{"file_path":"{workspace}\\other.txt"}"#),
                Reply::Call("Grep", r#"{"pattern":"needle"}"#),
            ],
        ),
        (
            "missing",
            vec![
                Reply::Call("Read", sample),
                Reply::Call("Read", r#"{"file_path":"{workspace}\\missing.txt"}"#),
                Reply::Call("Glob", r#"{"pattern":"*.txt"}"#),
            ],
        ),
        ("invalid-read", vec![Reply::Call("Read", "{}")]),
    ] {
        replies.push(Reply::Text("CASE-DONE"));
        let (capture, ws) = details(Launch::new(name), &replies, &RUN);
        match name {
            "invalid-read" => assert_adapted(&capture, name, &ws, own_words),
            _ => assert_adapted(&capture, name, &ws, any_order),
        }
    }
}

/// A Write, an Edit, one over the limit, one with two hunks and a failed one are read as tool
/// calls with their numbered rows; Ctrl+O reads the whole path, every line and the whole error.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_file_results_with_their_labels() {
    let written = |count: usize| {
        let content: String = (0..count).map(|n| format!("line {n:02}\\n")).collect();
        let path = r"{workspace}\\note.txt";
        Reply::Built(
            "Write",
            format!(r#"{{"file_path":"{path}","content":"{content}"}}"#),
        )
    };
    let edited = |old: &str, new: &str, all: bool| {
        let path = r"{workspace}\\note.txt";
        let edit = format!(r#""old_string":"{old}","new_string":"{new}","replace_all":{all}"#);
        Reply::Built("Edit", format!(r#"{{"file_path":"{path}",{edit}}}"#))
    };
    let fresh: String = (0..4001).map(|n| format!("fresh {n:04}\\n")).collect();
    let absent: Vec<String> = (0..15).map(|n| format!("absent {n:02}")).collect();
    let marked = "row 00\nrow 01\nmark\nrow 03\nrow 04\nrow 05\nrow 06\nrow 07\nrow 08\nrow 09\n\
                  row 10\nmark\nrow 12\nrow 13\n";
    for (name, note, call) in [
        ("short", None, written(3)),
        ("sixty", None, written(60)),
        (
            "edit",
            Some("old\n"),
            edited(r"old\n", r"fresh 0000\n", false),
        ),
        ("huge", Some("old\n"), edited(r"old\n", &fresh, false)),
        ("hunks", Some(marked), edited("mark", "done", true)),
        (
            "error",
            Some("old\n"),
            edited(&absent.join(r"\n"), r"x\n", false),
        ),
    ] {
        let launch = Launch {
            note,
            ..Launch::new(name)
        };
        let (capture, ws) = details(launch, &[call, Reply::Text("CASE-DONE")], &RUN);
        assert_details(&capture, name, &ws);
    }
}

/// The output of every `!` command but the last folds, and Ctrl+O reads it whole.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_older_shell_output_whole() {
    let (capture, ws) = details(
        Launch::new("shell"),
        &[Reply::Text("SHELL-DONE"), Reply::Text("TAIL-DONE")],
        &[("!seq 1 20", "SHELL-DONE"), ("!echo tail", "TAIL-DONE")],
    );
    assert_details(&capture, "shell", &ws);
}

/// A validation error and a compaction summary are read only where the recording reads them:
/// before Ctrl+O the error's row says that the parameters were invalid and no summary is read.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_summary_and_a_validation_error_are_read_only_where_recorded() {
    let (capture, ws) = details(
        Launch::new("invalid-search"),
        &[
            Reply::Call("ToolSearch", r#"{"max_results":3}"#),
            Reply::Text("CASE-DONE"),
        ],
        &RUN,
    );
    assert_details(&capture, "invalid-search", &ws);

    let summary = "<summary>\nSUMMARY-FIRST: the user said hello.\n\
                   SUMMARY-SECOND: the reply greeted them.\n</summary>";
    let (capture, ws) = details(
        Launch::new("compact"),
        &[Reply::Text("HELLO-DONE"), Reply::Text(summary)],
        &[
            ("Say hello.", "HELLO-DONE"),
            ("/compact", "Compacted (ctrl+o to see full summary)"),
        ],
    );
    // The words around the summary are Ryuzi's own: of the detailed transcript, the lines both
    // screens have are compared, in the recorded order.
    let fixture = common::fixture(DETAILS);
    let recorded = question_launch(&fixture, "compact");
    for label in ["before", "back"] {
        let saved = saved_rows(&capture, label, &ws);
        let snapshot = with_saved(snapshot(&recorded, label), &saved);
        assert_rows(&capture, label, &snapshot, &ws);
    }
    // The summary's words name the journal too: the saved-file rows are compared above it.
    let shared = [
        "Conversation compacted (ctrl+o for the summary)",
        "Compact summary",
        "SUMMARY-FIRST: the user said hello.",
        "SUMMARY-SECOND: the reply greeted them.",
        "you: /compact",
        "Compacted (ctrl+o to see full summary)",
    ];
    let saved = saved_rows(&capture, "detail", &ws);
    let detail = with_saved(snapshot(&recorded, "detail"), &saved);
    let above = |rows: Vec<String>| -> Vec<String> {
        let summary = rows
            .iter()
            .position(|row| row == "Compact summary")
            .expect("the summary");
        rows.into_iter()
            .enumerate()
            .filter(|(at, row)| {
                shared.contains(&row.as_str()) || *at < summary && saved.contains(row)
            })
            .map(|(_, row)| row)
            .collect()
    };
    let want = expected_rows(&detail, &ws);
    let want = above(want.into_iter().map(|(_, text)| text).collect());
    let rows: Vec<String> = capture.screen("detail")["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect();
    assert_eq!(above(rows.clone()), want, "detail: {rows:?}");
    let last = rows.last().expect("a line");
    assert!(
        last.ends_with(&format!("{DETAILED} verbose")),
        "detail: {rows:?}"
    );
}

/// The rows of the saved-file line on the screen after `label`: Ryuzi's words and the path of its
/// own journal in the run's profile, broken at the screen's edge.
fn saved_rows(capture: &Capture, label: &str, ws: &Path) -> Vec<String> {
    let rows: Vec<String> = capture.screen(label)["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let words = "Earlier messages are saved in ";
    let from = rows
        .iter()
        .position(|row| row.starts_with(words))
        .unwrap_or_else(|| panic!("{label}: no saved-file line: {rows:?}"));
    let to = rows[from..]
        .iter()
        .position(|row| row.ends_with(".jsonl"))
        .unwrap_or_else(|| panic!("{label}: no journal's name: {rows:?}"));
    let saved = rows[from..=from + to].to_vec();
    // The probe's root holds the workspace at home\ws and the profile beside home.
    let root = ws
        .parent()
        .and_then(Path::parent)
        .expect("the probe's root");
    let projects = root.join("profile").join("projects");
    assert!(
        saved
            .concat()
            .starts_with(&format!("{words}{}\\", projects.display())),
        "{label}: {saved:?}"
    );
    assert!(
        saved[..to].iter().all(|row| row.chars().count() == SIZE.0),
        "{label}: {saved:?}"
    );
    saved
}

/// `snapshot` with `saved` in place of the two rows of the recorded saved-file line, the rows and
/// the cursor after them moved to match.
fn with_saved(snapshot: &Json, saved: &[String]) -> Json {
    let Json::Object(rows) = &snapshot["rows"] else {
        panic!("rows is an object")
    };
    let mut lines: Vec<String> = rows.iter().map(|(_, text)| text.str().to_owned()).collect();
    let at = lines
        .iter()
        .position(|line| line == "Earlier messages are saved in {transcriptPath}")
        .expect("the recorded saved-file line");
    lines.splice(at..at + 2, saved.iter().cloned());
    let (mut row, column, visible) = recorded_cursor(snapshot);
    if row > at {
        row = row + saved.len() - 2;
    }
    let rows = lines
        .into_iter()
        .enumerate()
        .map(|(at, line)| (at.to_string(), Json::String(line)))
        .collect();
    let cursor = [
        ("row", Json::Number(row as f64)),
        ("col", Json::Number(column as f64)),
        ("visible", Json::Bool(visible)),
    ];
    let cursor = cursor.map(|(name, value)| (name.to_owned(), value));
    Json::Object(vec![
        ("rows".to_owned(), Json::Object(rows)),
        ("cursor".to_owned(), Json::Object(cursor.into())),
    ])
}

/// The screen-reader launches of compact-classic-120x40.json: after `/compact`, after what
/// follows it, at `/rewind`'s list and after a restore of the `/compact` command the flat screen
/// reads the recorded lines, with the path of Ryuzi's own journal.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compaction_is_read_as_the_classic_recording_reads_it() {
    let long: &'static str = (1..=30)
        .map(|n| format!("Line {n:02}.\n\n"))
        .chain(["Reply one.".to_owned()])
        .collect::<String>()
        .leak();
    let one = [
        ("one", "First prompt.", "Reply one."),
        ("two", "Second prompt.", "Reply two."),
    ];
    let compact = |line| ("compact", line, "Compacted (ctrl+o to see full summary)");
    let third = ("third", "Third prompt.", "Reply three.");
    let export = ("export", "/export first.txt", "Conversation exported to");
    let summary = "<summary>SUMMARY-ONE</summary>";
    let fixture = common::fixture("context/compact-classic-120x40.json");
    for (name, replies, typed) in [
        (
            "reader-instructions",
            vec![
                "Reply one.",
                "Reply two.",
                summary,
                "Reply three.",
                "Reply four.",
            ],
            vec![
                one[0],
                one[1],
                compact("/compact Keep the outcome."),
                ("export", "/export after.txt", "Conversation exported to"),
                third,
                ("rewind", "{restore}", ""),
                ("fourth", "Fourth prompt.", "Reply four."),
            ],
        ),
        (
            "reader-plain",
            vec![
                "Reply one.",
                "Reply two.",
                summary,
                "Reply three.",
                "<summary>SUMMARY-TWO</summary>",
                "Reply four.",
            ],
            vec![
                one[0],
                one[1],
                compact("/compact"),
                third,
                export,
                // "-": the step ends when the text has left the screen.
                ("compact2", "/compact", "-Reply two."),
                ("fourth", "Fourth prompt.", "Reply four."),
            ],
        ),
        (
            "reader-long",
            vec![long, "Reply two.", summary, "Reply three."],
            vec![one[0], one[1], compact("/compact"), third],
        ),
        (
            "reader-one",
            vec!["Reply one.", summary, "Reply two."],
            vec![
                one[0],
                compact("/compact"),
                export,
                ("third", "Third prompt.", "Reply two."),
            ],
        ),
    ] {
        let replies: Vec<Reply> = replies.into_iter().map(Reply::Text).collect();
        // The snapshots from `/compact` on are compared.
        let mut compared = Vec::new();
        let (capture, ws, _) = reader_run(Launch::new(name), &replies, |_| {
            let mut steps = vec![start()];
            for (label, line, until) in &typed {
                if *line == "{restore}" {
                    steps.extend([
                        text("type-rewind", "/rewind"),
                        keys("send-rewind", &["Enter"]),
                        wait_for("rewind", "(current)"),
                        // The list is not numbered here, as the recording's is.
                        keys("oldest", &["Up"; 3]),
                        keys("choose", &["Enter"]),
                        wait_for("choices", "Restore conversation"),
                        // The digit chooses at once here; the recording's Enter followed it.
                        text("restore", "1"),
                        wait_gone("restored", "Select with numbers"),
                        sleep("confirm", 500),
                        keys("clear", &["Ctrl+A", "Ctrl+K"]),
                    ]);
                    compared.extend(["rewind", "confirm"]);
                    continue;
                }
                if *label == "compact" || !compared.is_empty() {
                    compared.push(*label);
                }
                steps.push(text(&format!("type-{label}"), line));
                steps.push(keys(&format!("send-{label}"), &["Enter"]));
                steps.push(match until.strip_prefix('-') {
                    Some(gone) => wait_gone(&format!("end-{label}"), gone),
                    None => wait_for(&format!("end-{label}"), until),
                });
                steps.push(wait_gone(&format!("idle-{label}"), "esc to interrupt"));
                steps.push(sleep(label, 500));
            }
            steps.extend(leave());
            steps
        });
        let recorded = question_launch(&fixture, name);
        for label in compared {
            if label == "rewind" {
                // The entries the list reads: the recording numbers them, Ryuzi's list does not.
                let listed = |lines: Vec<String>| -> Vec<String> {
                    let from = lines.iter().position(|line| line == "Rewind").unwrap();
                    lines[from..]
                        .iter()
                        .map(|line| match line.split_once(". ") {
                            Some((n, rest)) if n.parse::<u8>().is_ok() => rest.to_owned(),
                            _ => line.clone(),
                        })
                        .take_while(|line| line != "(current)")
                        .collect()
                };
                let want = expected_rows(snapshot(&recorded, label), &ws);
                let mut want = listed(want.into_iter().map(|(_, text)| text).collect());
                // Ryuzi's list holds no local command but `/compact` and `/clear`.
                let export = want
                    .iter()
                    .position(|line| line == "/export after.txt")
                    .expect("the recorded export");
                want.drain(export..export + 2);
                let shown = capture.screen(label)["rows"]
                    .array()
                    .iter()
                    .map(|row| row.str().trim_end().to_owned())
                    .collect();
                assert_eq!(listed(shown), want, "{name} {label}");
                continue;
            }
            let saved = saved_rows(&capture, label, &ws);
            let snapshot = with_saved(snapshot(&recorded, label), &saved);
            assert_rows(&capture, label, &snapshot, &ws);
        }
    }
}

/// A file a Write makes holds an OSC 52: neither the prompt's preview nor the result's lines send
/// the screen reader mode's terminal a sequence of the file's
/// (fixtures/terminal/control-characters-120x40.json, files-reader).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_written_files_clipboard_sequence_never_reaches_the_screen_reader() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let file = ws.join("new.txt");
    let input = format!(
        r#"{{"file_path":"{}","content":"before\u001b]52;c;cnl1emktb3NjNTItcHJvYmU=\u0007after\n"}}"#,
        file.display().to_string().replace('\\', "\\\\"),
    );
    let call = tool_use_script("msg_f02113_1", "toolu_f02113_1", "Write", &input);
    let call = queue(&probe, "write", call);
    let done = text_script("msg_f02113_2", "WRITE-DONE");
    let done = queue(&probe, "done", done);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--target-model",
            MODEL,
            "--queue-events",
            &call,
            "--queue-events",
            &done,
        ],
    );
    let mut steps = vec![
        wait_for_within("start", BANNER_FLAG, START_MS),
        text("type", "Write it."),
        wait_for("typed", "Write it."),
        keys("submit", &["Enter"]),
        wait_for("ask", "Select with numbers"),
        permission_taken("ask"),
        keys("answer-1", &["1"]),
        keys("answer", &["Enter"]),
        wait_for("done", "WRITE-DONE"),
        wait_gone("ended", "esc to interrupt"),
    ];
    steps.extend(leave());
    let capture = probe.launch_with(
        &["--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    let written = fs::read(&file).unwrap();
    assert!(written.windows(4).any(|bytes| bytes == b"\x1b]52"));
    assert_eq!(capture.raw_count(b"\x1b]52"), 0);
    assert!(capture.raw_count(b"beforeafter") > 0, "the line is read");
}

const BACKGROUND: &str = "terminal/screen-reader-background-entries-120x40.json";
/// What only a teammate's requests hold: its instructions.
const MATE: &str = "You are a teammate in a team of agents";
/// What only a Workflow agent's request holds: the first sentence of its instructions.
const AGENT: &str = "You are an agent that a workflow script started.";
/// The prompt's line, which a transcript starts with.
const PROMPT: &str = "you: Run it.";

/// One launch in the screen-reader mode that sends `Run it.` and runs `steps`: the mock answers
/// `replies`, each script under the directive lines it opens with, the Workspace's local settings
/// allow the tool `allow` and `variables` are set.
fn background_run(
    replies: &[String],
    allow: &str,
    variables: &[(&'static str, &str)],
    steps: Vec<Step>,
) -> (Capture, PathBuf) {
    let probe = Probe::new();
    let ws = workspace(&probe);
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    let settings = format!(r#"{{"permissions":{{"allow":["{allow}"]}}}}"#);
    fs::write(ws.join(".ryuzi/settings.local.json"), settings).unwrap();
    let mut args: Vec<String> = vec!["--reply".into(), "ok".into(), "--target-tools".into()];
    for (index, script) in replies.iter().enumerate() {
        let file = queue(&probe, &format!("reply-{index}"), script.clone());
        args.extend(["--queue-events".into(), file]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let mut all = vec![
        wait_for_within("start", BANNER_FLAG, START_MS),
        text("type", "Run it."),
        wait_for("typed", "Run it."),
        keys("submit", &["Enter"]),
    ];
    all.extend(steps);
    all.extend(leave());
    let mut env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    env.extend(
        variables
            .iter()
            .map(|(name, value)| (*name, (*value).into())),
    );
    let capture = probe.launch_with(&["--ax-screen-reader"], &ws, SIZE, &all, &env);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    (capture, ws)
}

/// The line of the draft, the last one a frame writes: a snapshot that waits for it has the whole
/// frame, also on a loaded computer.
const DRAFT: &str = "\n$";

/// The end of a Turn that replies `reply`, as the step `label`.
fn ended(label: &str, reply: &str) -> [Step; 3] {
    [
        wait_for_within(&format!("{label}-reply"), reply, 30_000),
        wait_gone(&format!("{label}-turn"), "esc to interrupt"),
        wait_for(label, DRAFT),
    ]
}

/// Ctrl+O and Ctrl+O again, as the steps `<tag>detail` and `<tag>back`.
fn toggle(tag: &str) -> [Step; 5] {
    [
        keys(&format!("{tag}open"), &["Ctrl+O"]),
        wait_for(&format!("{tag}detail"), DETAILED),
        keys(&format!("{tag}close"), &["Ctrl+O"]),
        wait_gone(&format!("{tag}closed"), DETAILED),
        wait_for(&format!("{tag}back"), DRAFT),
    ]
}

/// The lines of the snapshot `label` of the launch `name` in `recording`, its blank rows among
/// them.
fn recorded_lines(recording: &str, name: &str, label: &str) -> Vec<String> {
    let fixture = common::fixture(recording);
    let Json::Object(rows) = &snapshot(recorded(&fixture, name), label)["rows"] else {
        panic!("rows is an object")
    };
    let at = |row: &str| row.parse::<usize>().unwrap();
    let last = rows.iter().map(|(row, _)| at(row)).max().unwrap();
    let mut lines = vec![String::new(); last + 1];
    for (row, text) in rows {
        lines[at(row)] = text.str().to_owned();
    }
    lines
}

/// A run's tokens are the Provider's, and a plan's file has a name and a folder of its own: they
/// are not compared.
fn untold(line: &str) -> String {
    let own = regex::Regex::new(r"[\d,.k]+ tokens|(?:~|[A-Z]:).*\.md").unwrap();
    own.replace_all(line, "N").into_owned()
}

/// From the only line that starts with `from`, the screen after `step` shows `count` lines of the
/// recorded snapshot `label` of the launch `name`: the lines under them, with no row of an earlier
/// frame left on the screen.
fn assert_span(
    capture: &Capture,
    step: &str,
    recorded: (&str, &str),
    from: &str,
    count: usize,
    ws: &Path,
) -> Vec<String> {
    assert_read(BACKGROUND, capture, step, recorded, from, count, ws)
}

/// As [`assert_span`], of a launch in `recording`.
fn assert_read(
    recording: &str,
    capture: &Capture,
    step: &str,
    (name, label): (&str, &str),
    from: &str,
    count: usize,
    ws: &Path,
) -> Vec<String> {
    let span = |mut lines: Vec<String>, from: &str| {
        let starts = |line: &String| line.starts_with(from);
        let at = (lines.iter().position(starts))
            .unwrap_or_else(|| panic!("{name}, {step}: no line {from:?} in {lines:#?}"));
        let last = lines.iter().rposition(starts);
        assert_eq!(last, Some(at), "{name}, {step}: {from:?} twice: {lines:#?}");
        let mut lines = lines.split_off(at);
        let under = lines.split_off(count.min(lines.len()));
        (lines, under)
    };
    let (want, _) = span(recorded_lines(recording, name, label), from);
    let shown: Vec<String> = capture.screen(step)["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .filter(|line| !is_effort(line))
        .collect();
    let (shown, under) = span(shown, &ours(from, ws));
    assert_eq!(shown.len(), want.len(), "{name}, {step}: {shown:#?}");
    for (actual, want) in shown.iter().zip(&want) {
        let want = untold(&ours(want, ws));
        // A script's own braces are no placeholders.
        assert!(
            want == untold(actual) || same(&want, &untold(actual)),
            "{name}, {step}: {shown:#?}, recorded {want:?}"
        );
    }
    under
}

/// A tool call as a reply of the lead or of a teammate.
fn tool_call(tool: &str, input: &str) -> String {
    let id = format!("toolu_f02115_{}", tool.to_lowercase());
    tool_use_script("msg_f02115_c", &id, tool, input)
}

/// A call of Workflow with `script` as a reply of the lead.
fn workflow_call(script: &str) -> String {
    let input = format!(r#"{{"script":{}}}"#, quote(script));
    format!("@unless {AGENT}\n\n{}", tool_call("Workflow", &input))
}

/// A text reply of the lead, after `directives`.
fn lead_says(directives: &str, reply: &str) -> String {
    let said = text_script("msg_f02115_l", reply);
    format!("@unless {AGENT}\n@unless {MATE}\n{directives}\n{said}")
}

/// A teammate's message is its row, and Ctrl+O reads who sent it under which summary and its body
/// as Markdown (fixtures/terminal/screen-reader-background-entries-120x40.json, teammate).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_a_teammates_message() {
    let words: Vec<String> = (1..=30).map(|n| format!("mate{n:02}")).collect();
    let body = format!(
        "MATE-FIRST line of the report.\n\nIt has **bold** words and `code`.\n\n- item one\n\
         - item two\n{}",
        words.join(" ")
    );
    let spawn = tool_call(
        "Agent",
        r#"{"description":"Worker Alpha","prompt":"MATE_ALPHA: report back to the team lead.","subagent_type":"general-purpose","name":"alpha"}"#,
    );
    let message = quote(&body);
    let send = tool_call(
        "SendMessage",
        &format!(r#"{{"to":"team-lead","summary":"alpha reports","message":{message}}}"#),
    );
    let done = text_script("msg_f02115_m", "ALPHA-ONE");
    let replies = [
        format!("@unless {MATE}\n\n{spawn}"),
        format!("@match {MATE}\n@delay 500\n\n{send}"),
        format!("@match {MATE}\n\n{done}"),
        // The lead is busy until the teammate's message and notice both wait for it.
        lead_says("@delay 4000\n", "SPAWNED"),
        lead_says("", "NOTED-ONE"),
    ];
    let mut steps = ended("before", "NOTED-ONE").to_vec();
    steps.extend(toggle(""));
    let teams = [("RYUZI_EXPERIMENTAL_AGENT_TEAMS", "1")];
    let (capture, ws) = background_run(&replies, "Agent", &teams, steps);
    for step in ["before", "back"] {
        // Its rows to the last under the footer, then the draft's. The notice of a teammate that
        // started stands above that for a time, which the recording's snapshots come after.
        let under = assert_span(&capture, step, ("teammate", "before"), PROMPT, 10, &ws);
        let under: Vec<&str> = under.iter().map(String::as_str).collect();
        let under = under
            .strip_prefix(&["1 teammate started"])
            .unwrap_or(&under);
        assert_eq!(under[0], "$", "{step}: {under:#?}");
    }
    let detail = ("teammate", "detail");
    assert_span(&capture, "detail", detail, PROMPT, 4, &ws);
    // The message to its last line, the one the list's last item keeps, and the notice under it.
    assert_span(&capture, "detail", detail, "@ alpha", 11, &ws);
}

/// A Workflow's call is read after `tool:`, or `tool error:` when it launched none, its row after
/// `done:` or `failed:`, and Ctrl+O reads the whole script and, after a wait that ended, the
/// completion row in the waiting row's place
/// (fixtures/terminal/screen-reader-background-entries-120x40.json, workflow-ok, workflow-fail and
/// workflow-invalid).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_a_workflows_script_under_its_label() {
    let script = |name: &str, description: &str, body: &str| {
        let meta = format!("name: '{name}', description: '{description}', phases: []");
        format!("export const meta = {{ {meta} }};\n{body}\n")
    };
    // The rows compared of each transcript: the failed run's to its completion row, whose words
    // hold a stack of the reference's own.
    let ran = [
        (
            "workflow-ok",
            (11, 13),
            script("ok-one", "Succeeding flow", "return { a: 1 };"),
        ),
        (
            "workflow-fail",
            (5, 8),
            script("fail-one", "Failing flow", "throw new Error('BOOM-FAIL');"),
        ),
    ];
    for (name, (collapsed, detailed), script) in ran {
        let replies = [
            workflow_call(&script),
            lead_says("", "LAUNCHED-ONE"),
            lead_says("", "NOTIFIED-ONE"),
        ];
        let mut steps = ended("before", "NOTIFIED-ONE").to_vec();
        steps.extend(toggle(""));
        let (capture, ws) = background_run(&replies, "Workflow", &[], steps);
        for step in ["before", "back"] {
            assert_span(&capture, step, (name, "before"), PROMPT, collapsed, &ws);
        }
        assert_span(&capture, "detail", (name, "detail"), PROMPT, detailed, &ws);
    }
    let invalid =
        "export const meta = { name: 'bad-one', description: 'Broken flow' };\nreturn {;\n";
    let replies = [workflow_call(invalid), lead_says("", "CASE-DONE")];
    let mut steps = ended("before", "CASE-DONE").to_vec();
    steps.extend(toggle(""));
    let (capture, ws) = background_run(&replies, "Workflow", &[], steps);
    let call = "tool error: Workflow";
    // The words after the error's name are the compiler's own.
    for (step, count) in [("before", 1), ("detail", 3)] {
        let under = assert_span(&capture, step, ("workflow-invalid", step), call, count, &ws);
        let error = "Error: Invalid workflow script: ";
        assert!(under[0].starts_with(error), "{step}: {under:#?}");
    }
}

/// While the lead waits for a run Ctrl+O reads the script, the run's row and the waiting row; once
/// the run ended it reads the completion row in the waiting row's place
/// (fixtures/terminal/screen-reader-background-entries-120x40.json, waiting).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_a_wait_while_it_waits_and_after_it_ended() {
    let script =
        "export const meta = { name: 'wait-one', description: 'Waiting flow', phases: [] };\n\
                  const r = await agent('WFAGENT: answer with one word');\nreturn r;\n";
    let done = text_script("msg_f02115_a", "AGENT-DONE");
    let replies = [
        workflow_call(script),
        lead_says("", "LAUNCHED-ONE"),
        lead_says("", "NOTIFIED-ONE"),
        // Long enough for Ctrl+O twice on a loaded computer, which took 16 s.
        format!("@match {AGENT}\n@delay 25000\n\n{done}"),
    ];
    // The lead's Turn is over once the waiting row is read.
    let mut steps = vec![wait_for_within(
        "held-before",
        "Waiting for 1 dynamic workflow",
        30_000,
    )];
    steps.extend(toggle("held-"));
    steps.extend(ended("before", "NOTIFIED-ONE"));
    steps.extend(toggle(""));
    let (capture, ws) = background_run(&replies, "Workflow", &[], steps);
    for step in ["held-before", "held-back"] {
        let recorded = ("waiting", "held-before");
        assert_span(&capture, step, recorded, PROMPT, 8, &ws);
    }
    let held = ("waiting", "held-detail");
    assert_span(&capture, "held-detail", held, PROMPT, 10, &ws);
    for step in ["before", "back"] {
        assert_span(&capture, step, ("waiting", "before"), PROMPT, 11, &ws);
    }
    let detail = ("waiting", "detail");
    assert_span(&capture, "detail", detail, PROMPT, 14, &ws);
}

const TABLES: &str = "terminal/screen-reader-tables-120x40.json";
/// What only a sub-agent's requests hold: the start of its instructions.
const CHILD: &str = "You are a sub-agent:";
/// The table of the recorded replies, plans and messages.
const TABLE: &str = "| Name | State | Note |\n|:-----|:-----:|-----:|\n| Alpha | ready | |\n\
    | Beta | It works. | **bold** and `code` |\n| Gamma | short |\n| Delta | long | kept | |\n\
    | Really? | Yes! | more… |\n| | | |\n| (see this.) | \"end.\" | [link](https://example.com/a) |";

/// A table in a reply is read as one line for each row
/// (fixtures/terminal/screen-reader-tables-120x40.json, cells).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_replys_table_is_read_as_a_sentence_for_each_row() {
    let reply = format!("Before the table.\n\n{TABLE}\n\nAfter the table. CELLS-DONE");
    let mut steps = ended("go", "CELLS-DONE").to_vec();
    steps.extend(toggle(""));
    let (capture, ws) = background_run(&[lead_says("", &reply)], "Agent", &[], steps);
    for (step, label, count) in [
        ("go", "go", 10),
        ("detail", "detail", 11),
        ("back", "go", 10),
    ] {
        let recorded = ("cells", label);
        assert_table(&capture, step, recorded, PROMPT, count, &ws);
    }
}

/// A table in a teammate's message is read as one in a reply (the same recording, teammate).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_o_reads_the_table_in_a_teammates_message() {
    let spawn = tool_call(
        "Agent",
        r#"{"description":"Worker Alpha","prompt":"MATE_ALPHA: report back to the team lead.","subagent_type":"general-purpose","name":"alpha"}"#,
    );
    let message = quote(&format!("MATE-FIRST line.\n\n{TABLE}\n\nMATE-LAST line."));
    let send = tool_call(
        "SendMessage",
        &format!(r#"{{"to":"team-lead","summary":"alpha reports","message":{message}}}"#),
    );
    let done = text_script("msg_f02134_m", "ALPHA-ONE");
    let replies = [
        format!("@unless {MATE}\n\n{spawn}"),
        format!("@match {MATE}\n@delay 500\n\n{send}"),
        format!("@match {MATE}\n\n{done}"),
        lead_says("@delay 4000\n", "SPAWNED"),
        lead_says("", "NOTED-ONE"),
    ];
    let mut steps = ended("before", "NOTED-ONE").to_vec();
    steps.extend(toggle(""));
    let teams = [("RYUZI_EXPERIMENTAL_AGENT_TEAMS", "1")];
    let (capture, ws) = background_run(&replies, "Agent", &teams, steps);
    for (step, label, count) in [("before", "before", 7), ("detail", "detail", 16)] {
        let recorded = ("teammate", label);
        assert_table(&capture, step, recorded, PROMPT, count, &ws);
    }
}

/// The plan of `text` asked for in plan mode, then the steps `answer` and Ctrl+O twice.
fn plan_run(text: &str, answer: Vec<Step>) -> (Capture, PathBuf) {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let write = format!(
        r#"{{"file_path":"{{{{plan_file}}}}","content":{}}}"#,
        quote(text)
    );
    let replies = [
        tool_use_script("msg_f02134_w", "toolu_f02134_w", "Write", &write),
        tool_use_script("msg_f02134_x", "toolu_f02134_x", "ExitPlanMode", "{}"),
        text_script("msg_f02134_d", "PLAN-DONE"),
    ];
    let mut args: Vec<String> = vec!["--reply".into(), "ok".into(), "--target-tools".into()];
    for (index, script) in replies.into_iter().enumerate() {
        let file = queue(&probe, &format!("reply-{index}"), script);
        args.extend(["--queue-events".into(), file]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let mut steps = send("plan", "Plan it.");
    steps.push(wait_for_within("ask", "ctrl+g to edit", 30_000));
    steps.push(taken("ask"));
    steps.extend(answer);
    steps.extend(leave());
    let capture = probe.launch_with(
        &["--permission-mode", "plan", "--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    (capture, ws)
}

/// A plan is read whole at its dialog, its tables as those of a reply, and so is the plan that was
/// approved or rejected (the same recording, plan-yes, plan-no, plan-long and plan-wide).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_plans_table_is_read_in_its_dialog_and_its_transcript() {
    let plan = format!("# Plan\n\nFirst this.\n\n{TABLE}\n\nThen that.\n");
    let mut approve = vec![keys("one", &["1"]), keys("yes", &["Enter"])];
    approve.extend(ended("done", "PLAN-DONE"));
    approve.extend(toggle(""));
    let (capture, ws) = plan_run(&plan, approve);
    // From the dialog's title to its second choice.
    let asked = "Permission Required";
    assert_table(&capture, "ask", ("plan-yes", "ask"), asked, 16, &ws);
    for (step, count) in [("done", 14), ("detail", 15), ("back", 14)] {
        let approved = "Approved Claude's plan";
        let recorded = ("plan-yes", step);
        assert_table(&capture, step, recorded, approved, count, &ws);
    }
    let reject = || {
        let mut steps = vec![
            keys("no", &["Escape"]),
            wait_gone("unasked", "Select with numbers"),
            // While the Turn still runs, its footer goes on after these words.
            wait_for("done", &format!("(shift+tab to cycle){DRAFT}")),
        ];
        steps.extend(toggle(""));
        steps
    };
    let rejected = "Rejected Claude's plan:";
    let (capture, ws) = plan_run(&plan, reject());
    for step in ["done", "detail", "back"] {
        assert_table(&capture, step, ("plan-no", "done"), rejected, 12, &ws);
    }
    let words = |word: &str, count: usize| {
        let words: Vec<String> = (1..=count).map(|n| format!("{word}{n:02}")).collect();
        words.join(" ")
    };
    let wide = format!(
        "# Wide plan\n\n{}\n\n- {}\n- short\n\n> quoted\n\n| Key | Value |\n|---|---|\n| wide | {} |\n\n\
         WIDE-END.\n",
        words("prose", 25),
        words("item", 30),
        words("cell", 30)
    );
    let (capture, ws) = plan_run(&wide, reject());
    assert_table(&capture, "ask", ("plan-wide", "ask"), asked, 17, &ws);
    assert_table(&capture, "done", ("plan-wide", "done"), rejected, 13, &ws);
    // Its first rows leave the screen.
    let paragraphs: String = (1..=30)
        .map(|n| format!("Paragraph {n} of the plan.\n\n"))
        .collect();
    let long = format!(
        "# Long plan\n\n1. first\n   - inner one\n   - inner two\n2. second\n\n* starred\n\n{paragraphs}\
         | Step | File |\n|---|---|\n| one | a.rs |\n\nPLAN-END.\n"
    );
    let (capture, ws) = plan_run(&long, reject());
    let from = "Paragraph 20 of the plan.";
    assert_table(&capture, "ask", ("plan-long", "ask"), from, 26, &ws);
    assert_table(&capture, "done", ("plan-long", "done"), from, 24, &ws);
}

/// [`assert_read`] of [`TABLES`].
fn assert_table(
    capture: &Capture,
    step: &str,
    recorded: (&str, &str),
    from: &str,
    count: usize,
    ws: &Path,
) -> Vec<String> {
    assert_read(TABLES, capture, step, recorded, from, count, ws)
}

/// A reply of the lead that calls Agent with `more` besides its description.
fn agent_call(more: &str) -> String {
    let input = format!(r#"{{"description":"Worker Alpha",{more}}}"#);
    format!("@unless {CHILD}\n\n{}", tool_call("Agent", &input))
}

const SAY: &str = r#""prompt":"SUB_ONE: say one word.","subagent_type":"general-purpose""#;

/// The call of a sub-agent is read by its name after `tool:` with what it does under it, and
/// Ctrl+O reads its prompt, its own calls and its answer (the same recording, agent-ok and
/// agent-background).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_call_is_read_while_it_runs_and_once_it_ended() {
    let answer = "SUB-ANSWER first.\n\n| Part | Count |\n|---|---|\n| one | 1 |\n";
    let bash = r#"{"command":"mkdir made","description":"Make a folder"}"#;
    let replies = [
        agent_call(
            r#""prompt":"SUB_ONE: say **one** word.\n\nThen stop.","subagent_type":"general-purpose""#,
        ),
        format!("@match {CHILD}\n@delay 5000\n\n{}", tool_call("Bash", bash)),
        format!(
            "@match {CHILD}\n@delay 5000\n\n{}",
            text_script("msg_f02134_a", answer)
        ),
        lead_says("", "LEAD-DONE"),
    ];
    let mut steps = vec![
        wait_for("early", "Initializing…"),
        wait_for_within("working", "Bash (mkdir made)\nRunning…", 30_000),
    ];
    steps.extend(ended("ended", "LEAD-DONE"));
    steps.extend(toggle(""));
    let alone = [("RYUZI_DISABLE_BACKGROUND_TASKS", "1")];
    let allow = r#"Agent","Bash(mkdir made)"#;
    let (capture, ws) = background_run(&replies, allow, &alone, steps);
    for (step, count) in [
        ("early", 3),
        ("working", 4),
        ("ended", 5),
        ("detail", 14),
        ("back", 5),
    ] {
        let recorded = ("agent-ok", step);
        assert_table(&capture, step, recorded, PROMPT, count, &ws);
    }

    let done = text_script("msg_f02134_b", "SUB-ANSWER");
    let replies = [
        agent_call(&format!(r#"{SAY},"run_in_background":true"#)),
        format!("@match {CHILD}\n@delay 5000\n\n{done}"),
        lead_says("", "LAUNCHED-ONE"),
        lead_says("", "NOTIFIED-ONE"),
    ];
    let mut steps = vec![wait_for_within("launched", "LAUNCHED-ONE", 30_000)];
    steps.extend(ended("ended", "NOTIFIED-ONE"));
    steps.extend(toggle(""));
    let (capture, ws) = background_run(&replies, "Agent", &[], steps);
    for (step, count) in [("launched", 4), ("ended", 4), ("detail", 7), ("back", 4)] {
        let recorded = ("agent-background", step);
        assert_table(&capture, step, recorded, PROMPT, count, &ws);
    }
}

/// A sub-agent's call that failed is a `tool error:` with why under it, and Ctrl+O reads its
/// prompt before that (the same recording, agent-refused, agent-stopped and agent-unknown).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_call_that_failed_is_read_as_a_tool_error() {
    let alone = [("RYUZI_DISABLE_BACKGROUND_TASKS", "1")];
    let refused = "@status 400";
    let nobody = SAY.replace("general-purpose", "nobody");
    // The words after these are Ryuzi's own.
    for (name, call, child, error, detailed) in [
        (
            "agent-refused",
            agent_call(SAY),
            Some(format!("@match {CHILD}\n{refused}\n\n")),
            "Error: Agent terminated early due to an API error: API Error: 400 ",
            4,
        ),
        (
            "agent-unknown",
            agent_call(&nobody),
            None,
            "Error: Agent type 'nobody' not found. Available agents: ",
            2,
        ),
    ] {
        let mut replies = vec![call];
        replies.extend(child);
        replies.push(lead_says("", "LEAD-DONE"));
        let mut steps = ended("ended", "LEAD-DONE").to_vec();
        steps.extend(toggle(""));
        let (capture, ws) = background_run(&replies, "Agent", &alone, steps);
        for (step, count) in [("ended", 2), ("detail", detailed), ("back", 2)] {
            let under = assert_table(&capture, step, (name, step), PROMPT, count, &ws);
            assert!(under[0].starts_with(error), "{name}, {step}: {under:#?}");
        }
    }

    let done = text_script("msg_f02134_s", "SUB-ANSWER");
    let replies = [
        agent_call(SAY),
        format!("@match {CHILD}\n@delay 20000\n\n{done}"),
        lead_says("", "LEAD-DONE"),
    ];
    let mut steps = vec![
        wait_for("early", "Initializing…"),
        keys("stop", &["Escape"]),
        wait_for("stopped", "Interrupted · "),
        wait_for("ended", &format!("manual mode on{DRAFT}")),
    ];
    steps.extend(toggle(""));
    let (capture, ws) = background_run(&replies, "Agent", &alone, steps);
    for (step, count) in [("early", 3), ("ended", 4), ("detail", 5), ("back", 4)] {
        let recorded = ("agent-stopped", step);
        assert_table(&capture, step, recorded, PROMPT, count, &ws);
    }
}

// Questions of two answers in the screen-reader mode (ticket 135), compared with
// fixtures/terminal/screen-reader-yes-no-120x40.json.

const YES_NO: &str = "terminal/screen-reader-yes-no-120x40.json";
/// The answer line of such a question.
const YES_OR_NO: &str = "Enter y/n:";

/// The lines from `title` down that are not blank, the words of the trust question that break
/// where the product's name lets them on one line, and how far above the last one the cursor
/// stands and its column.
fn question(rows: &[String], title: &str, (row, column): (usize, usize)) -> Asked {
    let start = rows.iter().position(|line| line == title);
    let start = start.unwrap_or_else(|| panic!("no {title:?} on {rows:#?}"));
    let shown = rows[start..].iter().take_while(|line| !line.is_empty());
    let count = shown.clone().count();
    let mut lines: Vec<String> = Vec::new();
    for line in shown {
        let rest = (lines.last()).is_some_and(|last| last.contains("'ll be able to read, edit"));
        match lines.last_mut() {
            Some(last) if rest && line != "Security guide" => {
                last.push(' ');
                last.push_str(line);
            }
            _ => lines.push(line.clone()),
        }
    }
    (lines, start + count - row, column)
}

type Asked = (Vec<String>, usize, usize);

/// A wait for the question whose answer line shows `typed`, its hint below it drawn too.
fn asks(label: &str, typed: &str) -> Step {
    let answer = format!("{YES_OR_NO} {typed}");
    let hint = "Enter to confirm \u{b7} Esc to cancel";
    wait_for(label, &format!("{}\n{hint}", answer.trim_end()))
}

/// [`asks`] for a question that opens, then a rest until it takes keys: it refuses those of its
/// first 250 ms at most, and the harness can write the next one sooner.
fn opens(label: &str) -> [Step; 2] {
    [
        asks(label, ""),
        quick(sleep(&format!("{label} rested"), 400)),
    ]
}

/// `step`, whose snapshot is taken once the answer line shows `typed`.
fn answering(step: Step, typed: &str) -> [Step; 2] {
    let label = step.label();
    [acting(step), asks(&label, typed)]
}

/// The screen after each step of `labels` shows the question that starts with `title` as the
/// snapshot of the same label in the recorded launch `name` does, `words` standing for the
/// recording's own, with the cursor on the same line and column.
fn assert_asked(
    capture: &Capture,
    name: &str,
    title: &str,
    labels: &[(&str, &str)],
    words: &[(&str, &str)],
) {
    let recording = common::fixture(YES_NO);
    let launch = question_launch(&recording, name);
    for (step, label) in labels {
        let recorded = snapshot(&launch, label);
        let mut rows = vec![String::new(); SIZE.1];
        for (row, line) in expected_rows(recorded, Path::new("")) {
            let line = line.replace("Claude Code", PRODUCT);
            rows[row] = (words.iter()).fold(line, |line, (from, to)| line.replace(from, to));
        }
        let (row, column, visible) = recorded_cursor(recorded);
        let want = question(&rows, title, (row, column));
        let screen = capture.screen(step);
        let shown: Vec<String> = (screen["rows"].array().iter())
            .map(|row| row.str().trim_end().to_owned())
            .collect();
        let (row, column, our_visible) = cursor(screen);
        assert_eq!(
            question(&shown, title, (row, column)),
            want,
            "{name} {step}"
        );
        assert_eq!(our_visible, visible, "{name} {step}");
    }
}

/// Runs `steps` in the screen-reader mode in a workspace with `local` settings, with `extra` in
/// the environment.
fn asking(probe: &Probe, local: &str, steps: &[Step], extra: &[(&'static str, String)]) -> Capture {
    let ws = workspace(probe);
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(ws.join(".ryuzi/settings.local.json"), local).unwrap();
    let capture = probe.launch_with(&["--ax-screen-reader"], &ws, SIZE, steps, extra);
    assert_eq!(capture.exit_code(), 0);
    capture
}

/// The trust question of /add-dir: keys written with the command, before the question is drawn,
/// answer nothing; n and Enter decline, y and Enter go on to the numbered choices, and Escape
/// declines.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_trust_question_asks_y_or_n() {
    let probe = Probe::new();
    let folder = probe.dir("extraA").display().to_string();
    let command = format!("/add-dir {folder}\r");
    let kept = format!("Did not add {folder} as a working directory.");
    let mut steps = vec![start(), raw("early", &format!("{command}y\r"))];
    steps.extend(opens("ask"));
    steps.extend(answering(keys("n", &["n"]), "n"));
    steps.extend([
        keys("n-enter", &["Enter"]),
        wait_for("declined", &kept),
        raw("again", &command),
    ]);
    steps.extend(opens("asked-again"));
    steps.extend(answering(keys("y", &["y"]), "y"));
    steps.extend([
        keys("y-enter", &["Enter"]),
        wait_for("choices", "Select with numbers [1-3]"),
        keys("esc", &["Escape"]),
        wait_gone("left", ANSWER),
        raw("last", &command),
    ]);
    steps.extend(opens("last-ask"));
    steps.extend([
        keys("last-esc", &["Escape"]),
        wait_gone("last-left", YES_OR_NO),
    ]);
    steps.extend(leave());
    let capture = asking(&probe, "{}", &steps, &[]);
    let title = "Permission Required: Adding a new directory:";
    let words = [("{home}\\extraA", folder.as_str())];
    let labels = [
        ("ask", "ask"),
        ("n", "n"),
        ("asked-again", "ask"),
        ("last-ask", "ask"),
    ];
    assert_asked(&capture, "trust-n", title, &labels, &words);
    assert_asked(&capture, "trust-y", title, &[("y", "y")], &words);
    let rows = capture.screen("last-left")["rows"].strings();
    let declined = rows.iter().filter(|row| row.trim_end() == kept).count();
    assert_eq!(declined, 3, "{rows:#?}");
}

/// The questions of /permissions that delete a rule and remove a directory.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_permissions_questions_ask_y_or_n() {
    let probe = Probe::new();
    let folders = ["extraA", "extraB"].map(|name| probe.dir(name).display().to_string());
    let local = format!(
        r#"{{"permissions":{{"allow":["Bash(echo local-allow)","Bash(echo second)"],"additionalDirectories":[{},{}]}}}}"#,
        quote(&folders[0]),
        quote(&folders[1])
    );
    let mut steps = vec![
        start(),
        raw("open", "/permissions\r"),
        wait_for("panel", "Bash(echo second)"),
        keys_apart("to-rule", &["Down", "Down", "Enter"], 100),
    ];
    steps.extend(opens("ask"));
    steps.extend(answering(keys("n", &["n"]), "n"));
    steps.extend([
        keys("enter", &["Enter"]),
        wait_gone("kept", YES_OR_NO),
        // The list kept the focus, on its first item.
        keys_apart("to-folder", &["Right", "Right", "Right"], 100),
        wait_for("folders", &folders[1]),
        keys_apart("choose", &["Down", "Enter"], 100),
    ]);
    steps.extend(opens("remove"));
    steps.extend([
        keys("esc", &["Escape"]),
        wait_gone("stays", YES_OR_NO),
        keys("close", &["Escape"]),
    ]);
    steps.extend(leave());
    let capture = asking(&probe, &local, &steps, &[]);
    let labels = [("ask", "ask"), ("n", "n")];
    assert_asked(&capture, "delete-n", "Delete allow rule?", &labels, &[]);
    let title = "Remove directory from workspace?";
    let words = [("{home}\\extraA", folders[0].as_str())];
    assert_asked(&capture, "remove", title, &[("remove", "ask")], &words);
    for (label, kept) in [
        ("kept", "Bash(echo local-allow)"),
        ("stays", folders[0].as_str()),
    ] {
        let rows = capture.screen(label)["rows"].strings();
        assert!(
            rows.iter().any(|row| row.contains(kept)),
            "{label}: {rows:#?}"
        );
    }
}

/// The offer of the fullscreen renderer takes keys as soon as its words are written.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_fullscreen_offer_asks_y_or_n() {
    let forced = [("RYUZI_FORCE_FULLSCREEN_UPSELL", "1".to_owned())];
    let title = "Try the new fullscreen renderer?";
    let probe = Probe::new();
    probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    let mut steps = vec![asks("ask", "")];
    steps.extend(answering(keys("n", &["n"]), "n"));
    steps.extend([keys("enter", &["Enter"]), wait_gone("closed", YES_OR_NO)]);
    steps.extend(leave());
    let capture = asking(&probe, "{}", &steps, &forced);
    let labels = [("ask", "ask"), ("n", "n")];
    assert_asked(&capture, "offer-n", title, &labels, &[]);

    let probe = Probe::new();
    probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    let mut steps = vec![
        quick(wait_for("ask", YES_OR_NO)),
        quick(keys("early-n", &["n"])),
        keys("early-enter", &["Enter"]),
        wait_gone("closed", YES_OR_NO),
    ];
    steps.extend(leave());
    asking(&probe, "{}", &steps, &forced);
}

/// The confirmation of a model switch: a paste clears the typed answer and spoils its line, which
/// Enter ends without an answer; y and Enter then switch.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_model_switch_asks_y_or_n() {
    let probe = Probe::new();
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    probe.write_settings(r#"{"theme":"auto","model":"anthropic::other"}"#);
    let mock = MockProvider::start_with(&probe.dir("mock"), &["--respond", "reply:First reply."]);
    let ws = workspace(&probe);
    let mut steps = vec![
        wait_for("start", "original"),
        raw("first", "First prompt.\r"),
        wait_for("answered", "First reply."),
        raw("open", "/model\r"),
        wait_for("picker", "Select model"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("choose", &["Down", "Enter"]),
    ];
    steps.extend(opens("ask"));
    steps.extend(answering(keys("y", &["y"]), "y"));
    steps.extend(answering(paste("paste", "es"), ""));
    steps.extend(answering(keys("then-n", &["n"]), ""));
    steps.extend([
        acting(keys("enter", &["Enter"])),
        wait_for("enter", &format!("Answer y or n.\n{YES_OR_NO}")),
        // The Enter that ends a spoiled line refuses the keys right after it.
        sleep("rested", 400),
    ]);
    steps.extend(answering(keys("y2", &["y"]), "y"));
    steps.extend([
        keys("enter2", &["Enter"]),
        wait_for("set", "Set model to other"),
    ]);
    steps.extend(leave());
    let capture = probe.launch_with(
        &["--model", "anthropic::original", "--ax-screen-reader"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("HTTPS_PROXY", proxy.base_url()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let labels = ["ask", "y", "paste", "then-n", "enter", "y2"].map(|label| (label, label));
    let words = [("Sonnet 4.6", "other")];
    assert_asked(&capture, "switch-paste", "Switch model?", &labels, &words);
}
