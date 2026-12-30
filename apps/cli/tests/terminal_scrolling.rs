//! Fullscreen transcript paging on conhost (AS2).
#![cfg(windows)]

mod common;
#[path = "common/mouse.rs"]
mod mouse;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    assert_shell_modes, exit_by_ctrl_c_twice, fixture_rows, inverse_runs, keys, post, quick, raw,
    row, sleep, text, wait_for, wait_for_rows, wait_gone, wide_cells, Capture, Probe, Step,
    PRODUCT, VERSION,
};
use std::fs;
use std::path::Path;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_hint_cells_120x40() {
    replay("terminal/scroll-hint-cells-120x40.json");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_hint_cells_80x24() {
    replay("terminal/scroll-hint-cells-80x24.json");
}

fn replay(path: &str) {
    let fixture = common::fixture(path);
    let width = fixture["size"]["columns"].integer() as usize;
    let height = fixture["size"]["rows"].integer() as usize;
    let hint = &fixture["expected"]["hintCells"];
    for variant in fixture["variants"].array() {
        let probe = Probe::new();
        let workspace = probe.dir("home/workspace");
        probe.seed_profile(&[&workspace]);
        let root = probe.dir("mock");
        let script = root.join("tall.sse");
        fs::write(&script, fixture["scripts"]["tall"].str()).unwrap();
        let mut args = variant["providerArgs"].strings();
        for arg in &mut args {
            *arg = arg.replace("{script:tall}", script.to_str().unwrap());
        }
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut steps = vec![
            wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
            text("submit-typed", "Show the tall reply."),
            quick(keys("submit-enter", &["Enter"])),
            wait_for("done-wait", " · done "),
        ];
        // Wait for text entering the viewport. At 120 columns the last five presses
        // share one recorded state at the top.
        let (up, down) = if width == 120 {
            (
                [
                    "Paragraph 3.",
                    "Paragraph 1.",
                    "Tall reply start.",
                    PRODUCT,
                    PRODUCT,
                    PRODUCT,
                    PRODUCT,
                    PRODUCT,
                ],
                ["Paragraph 1.", "Paragraph 9.", "Paragraph 19."],
            )
        } else {
            (
                [
                    "Paragraph 13.",
                    "Paragraph 10.",
                    "Paragraph 7.",
                    "Paragraph 4.",
                    "Paragraph 1.",
                    "x漢字",
                    "456789",
                    "  890123",
                ],
                ["x漢字", "Paragraph 1.", "Paragraph 4."],
            )
        };
        for (key, prefix, landmarks) in [
            ("PageUp", "pgup", up.as_slice()),
            ("PageDown", "pgdn", down.as_slice()),
        ] {
            for (i, landmark) in landmarks.iter().enumerate() {
                let label = format!("{prefix}-{i}");
                steps.push(quick(keys(&format!("{label}-key"), &[key])));
                steps.push(wait_for(&label, landmark));
            }
        }
        steps.push(quick(keys("jump", &["Ctrl+End"])));
        steps.push(wait_gone("ctrl-end", hint["text"].str()));
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(
            &[],
            &workspace,
            (width, height),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(capture.exit_code(), 0);
        assert_viewports(&capture, variant, hint, width);
        mock.finish();
    }
}

fn assert_viewports(capture: &Capture, variant: &Json, hint: &Json, width: usize) {
    let last = hint["row"].integer() as usize;
    let mut rows = vec![String::new(); last + 1];
    let mut cells = Vec::new();
    for step in variant["steps"].array() {
        let label = step["labels"][0].str();
        // Both rows and hintRows are deltas. Keep the unchanged cells between keys.
        for (at, value) in fixture_rows(&step["rows"], width, "") {
            if at <= last {
                rows[at] = value;
            }
        }
        let paging = label.starts_with("pg");
        if !paging && !matches!(label, "done-wait" | "ctrl-end") {
            continue;
        }
        if let Some(record) = variant["expected"]["hintRows"]
            .array()
            .iter()
            .find(|record| record["label"].str() == label)
        {
            cells = record["cells"].strings();
        }
        let labels = if label == "pgup-3" && step["labels"].array().len() == 2 {
            (3..=7).map(|i| format!("pgup-{i}")).collect()
        } else {
            vec![label.to_owned()]
        };
        for label in labels {
            let screen = capture.screen(&label);
            for (at, expected) in rows.iter().enumerate() {
                let shown = row(screen, at);
                if expected.contains("{pastVerb}") {
                    assert!(
                        shown.starts_with("✻ ")
                            && shown.contains(" for ")
                            && shown.contains("s · done "),
                        "{label}: {shown}"
                    );
                } else if (1..=3).contains(&at) && rows[1].contains("Claude Code v") {
                    assert_eq!(shown, row(capture.screen("ready"), at), "{label} header");
                } else {
                    assert_eq!(&shown, expected, "{label} row {at}");
                }
            }
            if paging {
                assert_hint(screen, &label, hint, &cells);
            }
        }
    }
}

fn assert_hint(screen: &Json, label: &str, hint: &Json, expected: &[String]) {
    let last = hint["row"].integer() as usize;
    let mut cells: Vec<_> = row(screen, last).chars().map(|c| c.to_string()).collect();
    // The capture stores each wide glyph once. The recording has a cell for each half.
    for (y, x, glyph) in wide_cells(screen) {
        if y == last {
            assert_eq!(cells[x], glyph, "{label} column {x}");
            cells.insert(x + 1, String::new());
        }
    }
    assert!(cells.len() <= expected.len(), "{label}: row overflow");
    cells.resize(expected.len(), " ".into());
    assert_eq!(cells, expected, "{label}");
    let first = hint["firstCharacter"].integer() as usize;
    let end = hint["lastCharacter"].integer() as usize;
    assert_eq!(cells[first..=end].concat(), hint["text"].str(), "{label}");
    assert_eq!(
        cells[hint["blankBefore"].integer() as usize],
        " ",
        "{label}"
    );
    assert_eq!(cells[hint["blankAfter"].integer() as usize], " ", "{label}");
}

const TRANSCRIPT: &str = "terminal/transcript-keys-120x40.json";

fn numbered(message: &str, range: &Json) -> String {
    let lines = (range[0].integer()..=range[1].integer())
        .map(|n| format!("Line{n:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    text_script(message, &lines)
}

fn recorded_launch(
    probe: &Probe,
    workspace: &std::path::Path,
    scripts: &[String],
    manual: bool,
    scenario: impl FnOnce(&mut Vec<Step>, &str),
) -> Capture {
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".into()];
    if manual {
        args.push("--manual-ticks".into());
    }
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    scenario(&mut steps, &mock.base_url());
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        workspace,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    capture
}

fn submit(steps: &mut Vec<Step>, label: &str, prompt: &Json) {
    steps.push(text(&format!("{label}-text"), prompt.str()));
    steps.push(quick(keys(&format!("{label}-enter"), &["Enter"])));
}

fn boundaries(capture: &Capture, label: &str, expected: &Json) {
    let screen = capture.screen(label);
    for (at, value) in fixture_rows(&expected["rows"], 120, "") {
        // ADR 0025 omits the auto-mode choice below the question. The transcript
        // above the panel still has the same visible boundaries.
        let at = if value == " Do you want to proceed?" {
            at + 1
        } else {
            at
        };
        let shown = row(screen, at);
        match value.as_str() {
            "{completion}" => assert!(
                shown.starts_with("✻ ") && shown.contains(" · done "),
                "{label} row {at}: {shown}"
            ),
            "{spinner}" => assert!(shown.contains('…'), "{label} row {at}: {shown}"),
            _ => assert_eq!(shown, value, "{label} row {at}"),
        }
    }
    let hint = expected["hint"].str();
    let hints: Vec<_> = (0..40)
        .map(|i| row(screen, i))
        .filter(|s| s.contains("(ctrl+End)"))
        .collect();
    assert_eq!(hints.len(), usize::from(!hint.is_empty()), "{label}");
    if !hint.is_empty() {
        assert!(hints[0].ends_with(hint), "{label}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn transcript_keys_in_scroll_and_detailed_view() {
    let f = &common::fixture(TRANSCRIPT)["keys"];
    let probe = Probe::new();
    let ws = probe.dir("home/workspace");
    probe.seed_profile(&[&ws]);
    let capture = recorded_launch(
        &probe,
        &ws,
        &[numbered("msg_tall", &f["lines"])],
        false,
        |steps, _| {
            submit(steps, "baseline", &f["prompt"]);
            steps.push(wait_for("baseline", " · done "));
            for step in f["steps"].array() {
                let label = step["label"].str();
                steps.push(quick(keys(&format!("{label}-key"), &[step["key"].str()])));
                steps.push(match label {
                    "a02" => wait_for(label, "Showing detailed transcript"),
                    "a06" => wait_for(label, "Line120"),
                    "a07" => wait_gone(label, "Line084"),
                    "a25" => wait_gone(label, "Showing detailed transcript"),
                    _ if step["rows"]["0"].str().is_empty() => wait_for(label, PRODUCT),
                    _ if step["rows"]["0"].str() == "  Line086" => wait_for(label, " · done "),
                    "a11" => wait_for(label, "Line086"),
                    _ => wait_for(label, step["rows"]["0"].str().trim()),
                });
            }
        },
    );
    boundaries(&capture, "baseline", &f["baseline"]);
    for step in f["steps"].array() {
        boundaries(&capture, step["label"].str(), step);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn transcript_keys_single_row_above_permission() {
    let f = &common::fixture(TRANSCRIPT)["single"];
    let probe = Probe::new();
    let ws = probe.dir_of_length(f["workspaceLength"].integer() as usize);
    probe.seed_profile(&[&ws]);
    let scripts = [
        text_script("msg_single", f["reply"].str()),
        numbered("msg_first", &f["lines"]),
        tool_use_script(
            "msg_toolu_ask",
            "toolu_ask",
            f["tool"].str(),
            &f["input"].to_text(),
        ),
    ];
    let capture = recorded_launch(&probe, &ws, &scripts, false, |steps, _| {
        submit(steps, "one", &f["prompts"][0]);
        steps.push(wait_for("first", " · done "));
        submit(steps, "two", &f["prompts"][1]);
        steps.push(wait_for("before", "Line010"));
        submit(steps, "three", &f["prompts"][2]);
        steps.push(wait_for("prompt", "Do you want to proceed?"));
        steps.push(keys("reject", &[f["dismiss"].str()]));
        steps.push(wait_gone("closed", "Do you want to proceed?"));
    });
    boundaries(&capture, "before", &f["before"]);
    boundaries(&capture, "prompt", &f["prompt"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn transcript_keys_stream_at_bottom_and_while_scrolled() {
    let f = &common::fixture(TRANSCRIPT)["stream"];
    let scripts = [
        numbered("msg_seed", &f["lines"][0]),
        numbered("msg_bottom", &f["lines"][1]),
        numbered("msg_away", &f["lines"][2]),
    ];
    for case in f["cases"].array() {
        let probe = Probe::new();
        let ws = probe.dir("home/workspace");
        probe.seed_profile(&[&ws]);
        probe.write_settings(&case["settings"].to_text());
        let capture = recorded_launch(&probe, &ws, &scripts, true, |steps, url| {
            // Each text script has six events. Release a whole held reply per stock tick.
            let tick = |label| quick(post(label, &format!("{url}/__mock/tick?n=6")));
            submit(steps, "seed", &f["prompts"][0]);
            steps.push(tick("release-seed"));
            steps.push(wait_for("seed", " · done "));
            submit(steps, "bottom", &f["prompts"][1]);
            steps.push(wait_for("bottom", "esc to interrupt"));
            steps.push(tick("release-bottom"));
            steps.push(wait_for("tick1", "Line072"));
            submit(steps, "away", &f["prompts"][2]);
            steps.push(wait_for("away", "esc to interrupt"));
            steps.push(quick(keys("page", &["PageUp"])));
            steps.push(wait_for("up", "Jump to bottom"));
            steps.push(tick("release-away"));
            steps.push(wait_gone("tick2", "esc to interrupt"));
            steps.push(quick(keys("jump", &["Ctrl+End"])));
            steps.push(wait_for("end", "Line084"));
        });
        for label in ["seed", "bottom", "tick1", "away", "up", "tick2", "end"] {
            boundaries(&capture, label, &f["expected"][label]);
        }
    }
}

const WHEEL: &str = "terminal/wheel-scroll-120x40.json";

/// The user settings file the recordings start from.
const SEEDED: &str = "{\n  \"theme\": \"auto\"\n}";

/// The transcript line at the viewport's first row: the first `LineNNN` row's number less its
/// row (wheel-scroll-120x40.json, conditions).
fn top(screen: &Json) -> i64 {
    (0..40)
        .find_map(|at| {
            let shown = row(screen, at);
            let rest = shown.trim_start().trim_start_matches("● ");
            let number = rest.strip_prefix("Line")?.get(..3)?.parse::<i64>().ok()?;
            Some(number - at as i64)
        })
        .expect("a numbered row")
}

/// The fixture's text with the reference's names for the variable and the settings file replaced
/// by the Session's: the file in the profile folder, under the home folder the launch names `~`
/// as the recordings' harness does ([`wheel_launch`]).
fn ours(text: &str, settings: &Path) -> String {
    let profile = settings.parent().unwrap();
    let home = profile.parent().unwrap();
    let shown = format!(
        "~{}{}",
        std::path::MAIN_SEPARATOR,
        settings.strip_prefix(home).unwrap().display()
    );
    text.replace("{prefix}", "RYUZI_")
        .replace("{userSettings}", &shown)
}

/// Compares the rows `expected` lists: `{completion}` stands for a completion row, and a header
/// row for the launch's own header row.
fn wheel_rows(capture: &Capture, label: &str, expected: &Json, settings: &Path) {
    let screen = capture.screen(label);
    let Json::Object(members) = expected else {
        panic!("{label}: rows are an object")
    };
    for (at, value) in members {
        let at: usize = at.parse().unwrap();
        let shown = row(screen, at);
        if value.str() == "{completion}" {
            assert!(
                shown.starts_with("✻ ") && shown.contains(" · done "),
                "{label} row {at}: {shown}"
            );
        } else if value.str().contains("Claude Code v") {
            assert_eq!(
                shown,
                row(capture.screen("ready"), at),
                "{label} header {at}"
            );
        } else {
            assert_eq!(shown, ours(value.str(), settings), "{label} row {at}");
        }
    }
}

fn numbered_lines(message: &str, last: i64) -> String {
    let lines = (1..=last)
        .map(|n| format!("Line{n:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    text_script(message, &lines)
}

/// One launch at 120x40 with `scripts` queued, `variables` set and the user settings file holding
/// `settings`. As the recordings' harness, the home folder holds the profile folder, so that the
/// dialog names the settings file under `~` in the recorded number of cells.
fn wheel_launch(
    scripts: &[String],
    variables: &[(&'static str, String)],
    settings: &str,
    scenario: impl FnOnce(&mut Vec<Step>),
) -> (Capture, Probe) {
    let probe = Probe::new();
    let workspace = probe.dir("home/workspace");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(settings);
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".into()];
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    scenario(&mut steps);
    steps.extend(exit_by_ctrl_c_twice());
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
    ];
    let home = probe.profile.parent().unwrap().display().to_string();
    extra.extend([("USERPROFILE", home.clone()), ("HOME", home)]);
    let reads = wheel_read_log(&probe).display().to_string();
    extra.push(("WHEEL_READ_LOG", reads));
    extra.extend(variables.iter().cloned());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &workspace,
        (120, 40),
        &steps,
        &extra,
    );
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    (capture, probe)
}

/// The recorded SGR report of one notch up or down.
fn notch(f: &Json, up: bool) -> String {
    f["notch"]["sent"][usize::from(!up)].str().to_owned()
}

/// The file the test build writes the time of each wheel report it scrolls by to.
fn wheel_read_log(probe: &Probe) -> std::path::PathBuf {
    probe.profile.join("wheel-reads.log")
}

/// The times, in milliseconds, at which the launch's shell read the wheel reports it scrolled
/// the transcript by, in order.
fn wheel_reads(probe: &Probe) -> Vec<f64> {
    fs::read_to_string(wheel_read_log(probe))
        .unwrap_or_default()
        .lines()
        .map(|nanos| nanos.parse::<i64>().unwrap() as f64 / 1e6)
        .collect()
}

fn settings_file(probe: &Probe) -> std::path::PathBuf {
    probe.profile.join("settings.json")
}

/// Submits the recordings' prompt and waits for its numbered reply to complete.
fn baseline(steps: &mut Vec<Step>, prompt: &str) {
    steps.push(text("baseline-text", prompt));
    steps.push(quick(keys("baseline-enter", &["Enter"])));
    steps.push(wait_for("baseline", " · done "));
}

/// Types /scroll-speed and opens its dialog.
fn open_dialog(steps: &mut Vec<Step>, label: &str) {
    steps.push(text(&format!("{label}-type"), "/scroll-speed"));
    steps.push(quick(keys(&format!("{label}-enter"), &["Enter"])));
    steps.push(wait_for(label, "Scroll to feel it"));
}

/// AC1: one SGR wheel report over a scrollable reply moves the transcript three rows, with the
/// reference's mouse modes set, and one down brings it back to the bottom.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn one_wheel_notch_moves_the_transcript_three_rows() {
    let f = common::fixture(WHEEL);
    let n = &f["notch"];
    let (capture, probe) = wheel_launch(
        &[numbered_lines("msg_tall", n["lines"][1].integer())],
        &[],
        SEEDED,
        |steps| {
            baseline(steps, n["prompt"].str());
            steps.push(quick(raw("up-notch", &notch(&f, true))));
            steps.push(wait_for("up", "Jump to bottom"));
            steps.push(quick(raw("down-notch", &notch(&f, false))));
            steps.push(wait_gone("down", "Jump to bottom"));
        },
    );
    let settings = settings_file(&probe);
    let mouse: Vec<i64> = capture.screen("baseline")["modes"]["mouse"]
        .array()
        .iter()
        .map(Json::integer)
        .collect();
    let recorded: Vec<i64> = n["mouseModes"].array().iter().map(Json::integer).collect();
    assert_eq!(mouse, recorded);
    for label in ["baseline", "up", "down"] {
        assert_eq!(
            top(capture.screen(label)),
            n[label]["top"].integer(),
            "{label}"
        );
        wheel_rows(&capture, label, &n[label]["rows"], &settings);
    }
}

/// Source only (chunk-h49vmghb.js, fSe and UUs, chunk-7efwbsvy.js, eio).
/// VS Code 1.92 through 1.104 sends extra reports. Only the first after a pause
/// moves three times the base. The dialog offers quarter-line stops.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn terminal_wheel_vscode_flood() {
    let f = common::fixture(WHEEL);
    let (capture, _) = wheel_launch(
        &[numbered_lines("msg_tall", 200)],
        &[
            ("TERM_PROGRAM", "vscode".into()),
            ("TERM_PROGRAM_VERSION", "1.104.2".into()),
            ("RYUZI_SCROLL_SPEED", "2".into()),
        ],
        SEEDED,
        |steps| {
            baseline(steps, f["notch"]["prompt"].str());
            steps.push(quick(raw("burst", &notch(&f, true).repeat(3))));
            steps.push(wait_for("up", "Jump to bottom"));
            open_dialog(steps, "open");
            steps.push(quick(keys("reset-key", &["r"])));
            steps.push(wait_for("reset", "1 line per notch (auto)"));
            steps.push(quick(keys("left-key", &["Left"])));
            steps.push(wait_for("left", "0.75 lines per notch"));
            steps.push(quick(keys("cancel", &["Esc"])));
            steps.push(wait_for("closed", "Scroll speed unchanged"));
        },
    );
    assert_eq!(
        top(capture.screen("baseline")) - top(capture.screen("up")),
        6 + 2 + 2
    );
    assert!(row(capture.screen("open"), 31).contains("auto is 1"));
    assert!(row(capture.screen("reset"), 31).contains("1 line per notch (auto)"));
    assert!(row(capture.screen("left"), 31).contains("0.75 lines per notch"));
}

/// Source only (chunk-h49vmghb.js fSe and chunk-apeq4vjx.js scroll-speed).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn terminal_wheel_jetbrains_uses_two_and_omits_scroll_speed() {
    let f = common::fixture(WHEEL);
    let (capture, _) = wheel_launch(
        &[numbered_lines("msg_tall", 200)],
        &[
            ("TERMINAL_EMULATOR", "JetBrains-JediTerm".into()),
            ("RYUZI_SCROLL_SPEED", "5".into()),
        ],
        SEEDED,
        |steps| {
            baseline(steps, f["notch"]["prompt"].str());
            steps.push(quick(raw("notch", &notch(&f, true))));
            steps.push(wait_for("up", "Jump to bottom"));
            // New notices stay below a held viewport. Return before running the command.
            steps.push(quick(raw("back", &notch(&f, false))));
            steps.push(wait_gone("bottom", "Jump to bottom"));
            steps.push(quick(text("type", "/scroll-speed")));
            steps.push(wait_for("menu", "/scroll-speed"));
            steps.push(quick(keys("run", &["Enter"])));
            steps.push(wait_for("unknown", "Unknown command: /scroll-speed"));
        },
    );
    assert_eq!(
        top(capture.screen("baseline")) - top(capture.screen("up")),
        2
    );
    assert!(!row(capture.screen("menu"), 35).contains("Adjust mouse wheel"));
}

/// The speed a recorded variable gives, as this test reads the recordings: a positive number
/// capped at 20, else 3.
fn recorded_base(variable: &Json) -> f64 {
    match variable {
        Json::String(value) => value
            .parse::<f64>()
            .ok()
            .filter(|speed| *speed > 0.0)
            .map_or(3.0, |speed| speed.min(20.0)),
        _ => 3.0,
    }
}

/// The rows the reference's decay curve moves for notches read at `times` (ms) in the
/// directions `dirs` (-1 up), the first after a pause, at the speed `base` (chunk-7efwbsvy.js
/// `eio`).
fn decay_curve(base: f64, times: &[f64], dirs: &[i64]) -> i64 {
    let (mut mult, mut frac, mut moved) = (base, 0.0f64, 0);
    for (i, (&at, &dir)) in times.iter().zip(dirs).enumerate() {
        let gap = if i == 0 {
            f64::INFINITY
        } else {
            at - times[i - 1]
        };
        let same = i > 0 && dirs[i - 1] == dir;
        let rows = if same && gap < 5.0 {
            1.0
        } else {
            if !same || gap > 500.0 {
                mult = base.max(2.0);
                frac = 0.0;
            } else {
                let decay = 0.5f64.powf(gap / 150.0);
                let cap: f64 = if gap >= 80.0 { 3.0 } else { 36.0 };
                mult = cap.min(1.0 + (mult - 1.0) * decay + 7.0 * decay);
            }
            let rows = (mult + frac).floor();
            frac = mult + frac - rows;
            rows
        };
        moved += dir * rows as i64;
    }
    moved
}

/// AC2 and AC3 at AS2: each recorded variable and acceleration setting moves the transcript by
/// the recorded rows for single notches, slow bursts and bursts in one write; a fast burst and a
/// fast direction change move as the decay curve gives for the times the shell read them, within
/// the one row by which the reference's read times also differed (wheel-scroll-120x40.json,
/// series). The dialog opens at the variable's speed and closes as recorded.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wheel_speed_follows_the_variable_and_the_acceleration_setting() {
    let f = common::fixture(WHEEL);
    let series = &f["series"];
    for variant in series["variants"].array() {
        let name = variant["name"].str();
        let accel =
            variant["settings"].get("wheelScrollAccelerationEnabled") != Some(&Json::Bool(false));
        let seeded = if accel {
            SEEDED
        } else {
            "{\n  \"theme\": \"auto\",\n  \"wheelScrollAccelerationEnabled\": false\n}"
        };
        let variables: Vec<(&'static str, String)> = match &variant["env"] {
            Json::String(value) => vec![("RYUZI_SCROLL_SPEED", value.clone())],
            _ => Vec::new(),
        };
        let (capture, probe) = wheel_launch(
            &[numbered_lines("msg_tall", series["lines"][1].integer())],
            &variables,
            seeded,
            |steps| {
                baseline(steps, series["prompt"].str());
                for step in series["steps"].array() {
                    let label = step["label"].str();
                    let gaps = step["gapMs"].array();
                    for (i, notches) in step["notches"].strings().iter().enumerate() {
                        let data: String = notches
                            .split(' ')
                            .map(|dir| notch(&f, dir == "up"))
                            .collect();
                        steps.push(quick(raw(&format!("{label}-n{}", i + 1), &data)));
                        if let Some(gap) = gaps.get(i) {
                            steps.push(sleep(&format!("{label}-g{}", i + 1), gap.integer() as u64));
                        }
                    }
                    // The recordings take a step's snapshot 1500 ms after its last notch.
                    steps.push(sleep(label, 1500));
                }
                open_dialog(steps, "open");
                steps.push(quick(keys("close-key", &[variant["close"].str()])));
                steps.push(wait_gone("close", "Scroll to feel it"));
            },
        );
        let settings = settings_file(&probe);
        let mut previous = top(capture.screen("baseline"));
        assert_eq!(previous, variant["baseline"].integer(), "{name} baseline");
        let reads = wheel_reads(&probe);
        let notches = |step: &Json| -> usize {
            let writes = step["notches"].strings();
            writes.iter().map(|write| write.split(' ').count()).sum()
        };
        let sent: usize = series["steps"].array().iter().map(notches).sum();
        assert_eq!(
            reads.len(),
            sent,
            "{name}: the wheel reports the shell read"
        );
        let mut read = 0;
        for step in series["steps"].array() {
            let label = step["label"].str();
            let recorded = &variant["steps"][label];
            let now = top(capture.screen(label));
            let delta = now - previous;
            previous = now;
            let times = &reads[read..read + notches(step)];
            read += times.len();
            if accel && matches!(label, "s2" | "s4" | "s7") {
                let dirs: Vec<i64> = recorded["dirs"].array().iter().map(Json::integer).collect();
                // The transcript ends at the rows it showed before any notch: after slower
                // reads moved fewer rows up, the way down is that much shorter than the curve's.
                let room = variant["baseline"].integer() - (now - delta);
                let expected = decay_curve(recorded_base(&variant["env"]), times, &dirs).min(room);
                assert!(
                    (delta - expected).abs() <= 1,
                    "{name} {label}: moved {delta}, the curve gives {expected} for reads at {times:?}"
                );
            } else {
                assert_eq!(delta, recorded["delta"].integer(), "{name} {label}");
            }
        }
        assert_eq!(
            row(capture.screen("open"), 31),
            variant["dialogSpeed"].str(),
            "{name}"
        );
        assert_eq!(
            row(capture.screen("close"), 34),
            ours(variant["result"].str(), &settings),
            "{name}"
        );
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            ours(variant["settingsFile"].str(), &settings),
            "{name}"
        );
    }
}

/// AC2 and AC3: the menu lists /scroll-speed; the dialog and its scroll test match the recording;
/// Right changes the speed at once, so a notch in the dialog moves the new rows; Enter saves the
/// speed in the user settings file and the next notch uses it; reopened, the dialog shows it, and
/// Esc leaves it unchanged (wheel-scroll-120x40.json, dialog and save).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_speed_saves_the_speed_the_arrows_set() {
    let f = common::fixture(WHEEL);
    let (dialog, save) = (&f["dialog"], &f["save"]);
    let (capture, probe) = wheel_launch(
        &[numbered_lines("msg_tall", f["notch"]["lines"][1].integer())],
        &[],
        SEEDED,
        |steps| {
            baseline(steps, f["notch"]["prompt"].str());
            steps.push(text("menu-type", dialog["typed"].str()));
            steps.push(wait_for("menu", "Adjust mouse wheel scroll speed"));
            steps.push(text("menu-full", "eed"));
            steps.push(quick(keys("open-enter", &["Enter"])));
            steps.push(wait_for("open", "Scroll to feel it"));
            steps.push(quick(keys("right1-key", &["Right"])));
            steps.push(wait_for("right1", "Speed: 4 lines"));
            steps.push(quick(keys("right2-key", &["Right"])));
            steps.push(wait_for("right2", "Speed: 5 lines"));
            steps.push(quick(raw("feel-notch", &notch(&f, true))));
            steps.push(wait_for("feel", "❯ Number the lines."));
            steps.push(quick(raw("feel2-notch", &notch(&f, false))));
            steps.push(wait_gone("feel2", "❯ Number the lines."));
            steps.push(quick(keys("save-key", &["Enter"])));
            steps.push(wait_for("save", "Scroll speed set to"));
            steps.push(quick(raw("after-up-notch", &notch(&f, true))));
            steps.push(wait_for("after-up", "Jump to bottom"));
            steps.push(quick(raw("after-down-notch", &notch(&f, false))));
            steps.push(wait_gone("after-down", "Jump to bottom"));
            open_dialog(steps, "reopen");
            steps.push(quick(keys("escape-key", &["Esc"])));
            steps.push(wait_for("escape", "Scroll speed unchanged"));
        },
    );
    let settings = settings_file(&probe);
    // The menu's columns are F03's: the row names the command and its description.
    for (label, rows) in [
        ("menu", &dialog["menu"]),
        ("menu-full", &dialog["menuFull"]),
    ] {
        let recorded = rows["35"].str();
        let shown = row(capture.screen(label), 35);
        let (name, description) = recorded.split_once("   ").unwrap();
        assert!(
            shown.starts_with(name) && shown.ends_with(description.trim_start()),
            "{label}: {shown}"
        );
        assert_eq!(row(capture.screen(label), 37), rows["37"].str(), "{label}");
    }
    wheel_rows(&capture, "open", &dialog["open"], &settings);
    assert_eq!(
        capture.screen("open")["cursor"]["visible"],
        dialog["cursor"]["visible"]
    );
    for label in ["right1", "right2", "feel", "feel2", "reopen", "escape"] {
        wheel_rows(&capture, label, &save[label], &settings);
    }
    for (label, key) in [
        ("save", "save"),
        ("after-up", "afterUp"),
        ("after-down", "afterDown"),
    ] {
        assert_eq!(
            top(capture.screen(label)),
            save[key]["top"].integer(),
            "{label}"
        );
        if let Some(rows) = save[key].get("rows") {
            wheel_rows(&capture, label, rows, &settings);
        }
    }
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        ours(save["settingsFile"].str(), &settings)
    );
}

/// AC2 and AC3: Left lowers the speed, Esc puts back the speed the dialog found and the next
/// notch moves three rows; r resets to auto and Enter removes the saved speed
/// (wheel-scroll-120x40.json, cancel and reset).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_speed_escape_keeps_and_r_resets_the_speed() {
    let f = common::fixture(WHEEL);
    let lines = f["notch"]["lines"][1].integer();
    let prompt = f["notch"]["prompt"].str();
    let cancel = &f["cancel"];
    let (capture, probe) =
        wheel_launch(&[numbered_lines("msg_tall", lines)], &[], SEEDED, |steps| {
            baseline(steps, prompt);
            open_dialog(steps, "open");
            steps.push(quick(keys("left1-key", &["Left"])));
            steps.push(wait_for("left1", "Speed: 2 lines"));
            steps.push(quick(keys("left2-key", &["Left"])));
            steps.push(wait_for("left2", "Speed: 1 line "));
            steps.push(quick(keys("cancel-key", &["Esc"])));
            steps.push(wait_for("cancel", "Scroll speed unchanged"));
            steps.push(quick(raw("after-up-notch", &notch(&f, true))));
            steps.push(wait_for("after-up", "Jump to bottom"));
        });
    let settings = settings_file(&probe);
    wheel_rows(&capture, "left1", &cancel["left1"], &settings);
    wheel_rows(&capture, "left2", &cancel["left2"], &settings);
    assert_eq!(
        top(capture.screen("cancel")),
        cancel["cancel"]["top"].integer()
    );
    wheel_rows(&capture, "cancel", &cancel["cancel"]["rows"], &settings);
    assert_eq!(
        top(capture.screen("after-up")),
        cancel["afterUp"]["top"].integer()
    );
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        cancel["settingsFile"].str()
    );

    let reset = &f["reset"];
    let (capture, probe) =
        wheel_launch(&[numbered_lines("msg_tall", lines)], &[], SEEDED, |steps| {
            baseline(steps, prompt);
            open_dialog(steps, "open");
            steps.push(quick(keys("right1-key", &["Right"])));
            steps.push(wait_for("right1", "Speed: 4 lines"));
            steps.push(quick(keys("save1-key", &["Enter"])));
            steps.push(wait_for("save1", "Scroll speed set to"));
            open_dialog(steps, "reopen");
            steps.push(quick(keys("reset-key", &["r"])));
            steps.push(wait_for("reset", "(auto)"));
            steps.push(quick(keys("save2-key", &["Enter"])));
            steps.push(wait_for("save2", "Scroll speed reset to auto"));
            steps.push(quick(raw("after-up-notch", &notch(&f, true))));
            steps.push(wait_for("after-up", "Jump to bottom"));
        });
    let settings = settings_file(&probe);
    for label in ["save1", "reopen", "reset"] {
        wheel_rows(&capture, label, &reset[label], &settings);
    }
    assert_eq!(
        top(capture.screen("save2")),
        reset["save2"]["top"].integer()
    );
    wheel_rows(&capture, "save2", &reset["save2"]["rows"], &settings);
    assert_eq!(
        top(capture.screen("after-up")),
        reset["afterUp"]["top"].integer()
    );
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        ours(reset["settingsFile"].str(), &settings)
    );
}

/// AC2: the scroll test stands under the transcript while the dialog is open, in a Session with
/// three Turns but not with four; notches scroll the transcript and the test together, the last
/// prompt pinned on row zero; Esc closes the dialog at the bottom, and the variable the dialog
/// found applies again (wheel-scroll-120x40.json, ruler and turns).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_scroll_test_stands_above_the_dialog_in_a_short_session() {
    let f = common::fixture(WHEEL);
    let ruler = &f["ruler"];
    let variables = [(
        "RYUZI_SCROLL_SPEED",
        ruler["env"]["{prefix}SCROLL_SPEED"].str().to_owned(),
    )];
    let (capture, probe) = wheel_launch(
        &[numbered_lines("msg_tall", ruler["lines"][1].integer())],
        &variables,
        SEEDED,
        |steps| {
            baseline(steps, f["notch"]["prompt"].str());
            open_dialog(steps, "open");
            // The recording's notches, 600 ms apart: each a first notch of 20 rows.
            for i in 1..=11 {
                steps.push(quick(raw(&format!("up-n{i}"), &notch(&f, true))));
                steps.push(sleep(&format!("up-g{i}"), 600));
                if i >= 10 {
                    steps.push(sleep(&format!("up{i}"), 400));
                }
            }
            steps.push(quick(keys("close-key", &["Esc"])));
            steps.push(wait_for("close", "Scroll speed unchanged"));
            steps.push(quick(raw("after-notch", &notch(&f, true))));
            steps.push(wait_for("after", "Jump to bottom"));
        },
    );
    let settings = settings_file(&probe);
    for label in ["open", "up10", "up11"] {
        wheel_rows(&capture, label, &ruler[label], &settings);
    }
    for label in ["close", "after"] {
        assert_eq!(
            top(capture.screen(label)),
            ruler[label]["top"].integer(),
            "{label}"
        );
        wheel_rows(&capture, label, &ruler[label]["rows"], &settings);
    }

    for count in ["3", "4", "5", "6", "7"] {
        let launch = &f["turns"]["launches"][count];
        let turns: i64 = count.parse().unwrap();
        let scripts: Vec<String> = (1..=turns)
            .map(|k| text_script(&format!("msg_t{k}"), &format!("Reply {k}.")))
            .collect();
        let (capture, probe) = wheel_launch(&scripts, &[], SEEDED, |steps| {
            for k in 1..=turns {
                steps.push(text(&format!("t{k}-text"), &format!("Prompt {k}.")));
                steps.push(quick(keys(&format!("t{k}-enter"), &["Enter"])));
                steps.push(wait_for(&format!("t{k}"), &format!("Reply {k}.")));
                steps.push(wait_for(&format!("t{k}-done"), " · done "));
            }
            open_dialog(steps, "open");
            steps.push(quick(keys("close-key", &["Esc"])));
            steps.push(wait_for("close", "Scroll speed unchanged"));
        });
        wheel_rows(&capture, "open", &launch["rows"], &settings_file(&probe));
    }
}

/// AC3: a speed saved in the user settings file applies at launch, also over the variable
/// (wheel-scroll-120x40.json, persisted).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_saved_speed_applies_at_launch_over_the_variable() {
    let f = common::fixture(WHEEL);
    let saved =
        "{\n  \"theme\": \"auto\",\n  \"env\": {\n    \"RYUZI_SCROLL_SPEED\": \"5\"\n  }\n}";
    for name in ["persist", "override"] {
        let case = &f["persisted"][name];
        let variables: Vec<(&'static str, String)> = match case["env"].get("{prefix}SCROLL_SPEED") {
            Some(value) => vec![("RYUZI_SCROLL_SPEED", value.str().to_owned())],
            None => Vec::new(),
        };
        let (capture, _probe) = wheel_launch(
            &[numbered_lines("msg_tall", f["notch"]["lines"][1].integer())],
            &variables,
            saved,
            |steps| {
                baseline(steps, f["notch"]["prompt"].str());
                steps.push(quick(raw("up-notch", &notch(&f, true))));
                steps.push(wait_for("up", "Jump to bottom"));
                open_dialog(steps, "open");
                steps.push(quick(keys("close-key", &["Esc"])));
                steps.push(wait_for("close", "Scroll speed unchanged"));
            },
        );
        assert_eq!(
            top(capture.screen("baseline")),
            case["baseline"].integer(),
            "{name}"
        );
        assert_eq!(top(capture.screen("up")), case["up"].integer(), "{name}");
        assert_eq!(
            row(capture.screen("open"), 31),
            case["dialogSpeed"].str(),
            "{name}"
        );
    }
}

const BINDINGS: &str = "terminal/scroll-bindings-120x40.json";

/// fixtures/terminal/scroll-bindings-120x40.json, switch: PageUp, PageDown and Ctrl+End in both
/// renderers, /tui naming each renderer from a scrolled view, and new output after paging in
/// classic.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_switch_from_a_scrolled_view() {
    scroll_bindings("switch");
}

/// fixtures/terminal/scroll-bindings-120x40.json, switch-plain: to classic and back without a
/// key in classic.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_switch_without_paging_in_classic() {
    scroll_bindings("switch-plain");
}

/// fixtures/terminal/scroll-bindings-120x40.json, bound-fs: Ctrl+P and Ctrl+N bound to the page
/// actions beside the page keys, and Ctrl+U bound to `selection:clear` with a draft before and
/// after a selection.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_rebound_in_fullscreen() {
    scroll_bindings("bound-fs");
}

/// fixtures/terminal/scroll-bindings-120x40.json, bound-cl: the same file in classic.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_rebound_in_classic() {
    scroll_bindings("bound-cl");
}

/// fixtures/terminal/scroll-bindings-120x40.json, unbound-fs: PageUp and PageDown unbound.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_unbound_page_keys_in_fullscreen() {
    scroll_bindings("unbound-fs");
}

/// fixtures/terminal/scroll-bindings-120x40.json, unbound-cl.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn scroll_bindings_unbound_page_keys_in_classic() {
    scroll_bindings("unbound-cl");
}

/// A recorded SGR mouse report.
fn sgr(mouse: &Json) -> String {
    let end = if mouse["release"].bool() { 'm' } else { 'M' };
    mouse::report(
        mouse["button"].integer(),
        mouse["row"].integer(),
        mouse["column"].integer(),
        end,
    )
}

/// The composer's row and its draft: the last row that is the prompt glyph alone or the glyph and
/// its no-break space.
fn composer_row(screen: &Json) -> Option<(usize, String)> {
    (0..40).rev().find_map(|at| {
        let text = row(screen, at);
        if text == "❯" {
            return Some((at, String::new()));
        }
        text.strip_prefix("❯\u{a0}")
            .map(|draft| (at, draft.to_owned()))
    })
}

/// Whether `text` holds a reply line's number, `LineNNN`.
fn has_line_number(text: &str) -> bool {
    text.match_indices("Line").any(|(at, _)| {
        let digits = &text.as_bytes()[at + 4..];
        digits.len() >= 3 && digits[..3].iter().all(u8::is_ascii_digit)
    })
}

/// The first and last rows holding a reply line, with their texts.
fn numbered_rows(screen: &Json) -> Vec<(usize, String)> {
    let lines: Vec<(usize, String)> = (0..40)
        .map(|at| (at, row(screen, at)))
        .filter(|(_, text)| has_line_number(text))
        .collect();
    match (lines.first(), lines.last()) {
        (Some(first), Some(last)) => vec![first.clone(), last.clone()],
        _ => Vec::new(),
    }
}

fn recorded_row(value: &Json) -> Option<(usize, String)> {
    match value {
        Json::Array(row) => Some((row[0].integer() as usize, row[1].str().to_owned())),
        _ => None,
    }
}

/// The page keys, which the classic renderer leaves to the terminal.
const PAGE_KEYS: [&str; 3] = ["PageUp", "PageDown", "Ctrl+End"];

fn is_page_key(input: &Json) -> bool {
    matches!(input.get("keys"), Some(keys) if PAGE_KEYS.contains(&keys[0].str()))
}

/// One launch of a recorded case: each snapshot's inputs are sent again, and a fullscreen
/// snapshot is taken once its last reply row is drawn. Each snapshot compares the draft; a
/// fullscreen one also the reply rows at both ends, row 0, the scroll hint and the selection; a
/// classic one the reply rows at both ends after the reply and after the switch into classic,
/// and after a page key the reply rows as they were. The user settings after the exit
/// name the renderer the reference saved, and nothing is copied.
fn scroll_bindings(name: &str) {
    let fixture = common::fixture(BINDINGS);
    let case = &fixture["cases"][name];
    let reply = &fixture["reply"];
    let probe = Probe::new();
    let ws = probe.dir("home/workspace");
    probe.seed_profile(&[&ws]);
    probe.edit_global_state(|members| members.push(("copyOnSelect".into(), Json::Bool(false))));
    let classic = case["renderer"].str() == "classic";
    probe.write_settings(if classic {
        "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n"
    } else {
        SEEDED
    });
    if let Json::String(bindings) = &case["bindings"] {
        let block = fixture["keybindings"][bindings.as_str()].to_text();
        let file = format!(r#"{{"bindings":[{{"context":"Scroll","bindings":{block}}}]}}"#);
        fs::write(probe.profile.join("keybindings.json"), file).unwrap();
    }
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let root = probe.dir("mock");
    let scripts = [
        numbered("msg_tall", &reply["lines"]),
        numbered("msg_more", &reply["more"]["lines"]),
    ];
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".into()];
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    let recorded = case["steps"].array();
    let mut draft = String::new();
    for step in recorded {
        let label = step["label"].str();
        for (i, input) in step["input"].array().iter().enumerate() {
            let at = format!("{label} {i}");
            let Json::Object(members) = input else {
                panic!("{name} {label}: {input:?}")
            };
            steps.push(match members[0].0.as_str() {
                "keys" => keys(&at, &[input["keys"][0].str()]),
                "text" => text(&at, input["text"].str()),
                "mouse" => raw(&at, &sgr(&input["mouse"])),
                "waitFor" => wait_for(&at, input["waitFor"].str()),
                other => panic!("{name} {label}: no input {other}"),
            });
        }
        // A draft that changes is waited for, or its going.
        let typed = step["draft"].str();
        if typed != draft {
            let at = format!("{label} draft");
            steps.push(if typed.is_empty() {
                wait_gone(&at, &format!("❯\u{a0}{draft}"))
            } else {
                wait_for(&at, &format!("❯\u{a0}{typed}"))
            });
            draft = typed.to_owned();
        }
        steps.push(match label {
            "same-cl" => wait_for(label, "Already using the classic renderer."),
            _ if step["buffer"].str() == "main" => {
                wait_for(label, &recorded_row(&step["last"]).unwrap().1)
            }
            // The first row can already appear halfway down the previous page. The last
            // row includes the hint while scrolled and reaches Line120 at the bottom.
            _ => wait_for_rows(label, &[recorded_row(&step["last"]).unwrap()], 40),
        });
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{name}");
    mock.finish();
    let mut previous: Option<Vec<(usize, String)>> = None;
    let mut buffer = if classic { "main" } else { "alternate" };
    for step in recorded {
        let label = step["label"].str();
        let screen = capture.screen(label);
        let context = format!("{name} {label}");
        assert_eq!(screen["buffer"].str(), step["buffer"].str(), "{context}");
        assert_shell_modes(screen, step["buffer"].str() == "alternate", &context);
        assert_eq!(screen["modes"]["mouse"], step["mouse"], "{context}");
        let (at, draft) = composer_row(screen).unwrap_or_else(|| panic!("{context}: no composer"));
        assert_eq!(draft, step["draft"].str(), "{context}");
        let cursor = &step["cursor"];
        let column = cursor[1].integer() as usize;
        let (cursor_cells, selection): (Vec<_>, Vec<_>) = inverse_runs(screen)
            .into_iter()
            .partition(|run| run.0 == at);
        assert_eq!(cursor_cells, [(at, column, column + 1)], "{context}");
        let numbered = numbered_rows(screen);
        let recorded: Vec<_> = [&step["first"], &step["last"]]
            .into_iter()
            .filter_map(recorded_row)
            .collect();
        // The classic rows after a command typed there are left out: the reference's frame then
        // ends a row higher than before it (switch, same-cl), which is not this comparison's.
        let switched = step["buffer"].str() != buffer;
        buffer = step["buffer"].str();
        if buffer == "alternate" || switched || label == "baseline" {
            assert_eq!(numbered, recorded, "{context}");
            assert_eq!(at, cursor[0].integer() as usize, "{context}");
        }
        if step["buffer"].str() == "alternate" {
            assert_eq!(row(screen, 0), step["row0"].str(), "{context}");
            let hint = (0..40).map(|at| row(screen, at)).find_map(|text| {
                text.find("Jump to bottom (ctrl+End) ↓")
                    .map(|at| text[at..].to_owned())
            });
            assert_eq!(hint.unwrap_or_default(), step["hint"].str(), "{context}");
            let recorded: Vec<_> = step["selection"]
                .array()
                .iter()
                .map(|run| {
                    let at = |i: usize| run[i].integer() as usize;
                    (at(0), at(1), at(2))
                })
                .collect();
            assert_eq!(selection, recorded, "{context}");
        } else if step["input"].array().iter().any(is_page_key) {
            assert_eq!(Some(&numbered), previous.as_ref(), "{context}");
        }
        previous = Some(numbered);
    }
    assert_eq!(
        probe.settings().get("tui"),
        case["settingsAfterExit"].get("tui"),
        "{name}"
    );
    let writes = fs::read_to_string(&log).unwrap();
    assert!(writes.is_empty(), "{name}: {writes}");
}
