//! Fullscreen transcript paging on conhost (AS2).
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, quick, row, text, wait_for, wait_gone, wide_cells,
    Capture, Probe, PRODUCT, VERSION,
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
