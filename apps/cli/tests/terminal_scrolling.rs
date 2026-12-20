//! Fullscreen transcript paging on conhost (AS2).
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, post, quick, row, text, wait_for, wait_gone,
    wide_cells, Capture, Probe, Step, PRODUCT, VERSION,
};
use std::fs;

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
