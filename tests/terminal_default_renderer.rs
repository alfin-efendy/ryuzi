//! The default renderer's M1 scope of ADR 0030 on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the C02 wave 7 fixtures after Ryuzi's identity
//! substitutions (seams S2 and S4): paths wider than the screen, wide and clustered characters in
//! the header, narrow widths, the Esc pairs and the keys after Esc, the keys measured from P03's
//! queue, the editor name, the paste threshold on short screens and the /tui no-ops.
//!
//! Rows that depend on an Active Model (header row 2's labels, the effort notice, the mode footer
//! and its agents suffix, the auto-mode notice) wait for M2 and M4 (ADR 0018) and are blank here;
//! submitting a draft waits for M2 (ADR 0007). The pseudo-console tests run only when asked for:
//! `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::shell::{
    assert_drawn_cursor, assert_restored, assert_rows, assert_screen, ending_at, forward,
    inverse_cells, keys, keys_apart, paste, quick, raw, row, sleep, text, wait_exit, wait_for,
    Capture, Probe, Step, LOGO, PRODUCT, VERSION,
};

const PROMPT: &str = "❯\u{a0}";
const EDITOR_HINT: &str = "ctrl+g to edit in Notepad";
const ESC_HINT: &str = "esc again to clear";
const CTRL_C_HINT: &str = "  Press Ctrl-C again to exit";
const PASTE_HINT: &str = "  paste again to expand";
const SIZE: (usize, usize) = (120, 40);

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

fn exit_steps() -> [Step; 2] {
    [
        keys_apart("ctrl-c-twice", &["Ctrl+C", "Ctrl+C"], 300),
        wait_exit("exit"),
    ]
}

/// `text` broken at spaces into rows of at most `width` characters, filled greedily.
fn words(text: &str, width: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match rows.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= width => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_owned()),
        }
    }
    rows
}

/// `text` broken into rows of `width` characters.
fn chunks(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(width)
        .map(|row| row.iter().collect())
        .collect()
}

/// The composer header from row 1 by the rule of header-path-overflow.json, composer-narrow-widths
/// .json and widths-below-40.json for a path of narrow characters: the logo (11 cells with its
/// gap) beside a text column of `columns - 11` cells holding the name and version wrapped at
/// spaces, the label row (blank until M2, ADR 0018) and the path cut to max(columns - 15, 20)
/// cells, broken by cells to the column; the logo's three rows beside the middle text rows.
fn header(columns: usize, path: &str) -> Vec<(usize, String)> {
    let column = columns - 11;
    let room = columns.saturating_sub(15).max(20);
    let cut = match path.chars().count() <= room {
        true => path.to_owned(),
        false => format!("{}…", path.chars().take(room - 1).collect::<String>()),
    };
    let mut rows = words(&format!("{PRODUCT} v{VERSION}"), column);
    rows.push(String::new());
    rows.extend(chunks(&cut, column));
    let first_logo = (rows.len() - 2) / 2;
    rows.iter()
        .enumerate()
        .map(|(index, text)| {
            let prefix = match index.checked_sub(first_logo) {
                Some(logo) if logo < 3 => format!("{} ", LOGO[logo]),
                _ => " ".repeat(11),
            };
            (1 + index, format!("{prefix}{text}").trim_end().to_owned())
        })
        .collect()
}

/// A fixture row with `{workspace[a:b]}` slices, `{ruleFullWidth}` and the product filled in.
fn fill(text: &str, columns: usize, workspace: &str) -> String {
    let mut text = text
        .replace("{ruleFullWidth}", &rule(columns))
        .replace("{productName}", PRODUCT);
    while let Some(start) = text.find("{workspace[") {
        let end = start + text[start..].find("]}").unwrap();
        let (a, b) = text[start + 11..end].split_once(':').unwrap();
        let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
        let slice: String = workspace.chars().skip(a).take(b - a).collect();
        text.replace_range(start..end + 2, &slice);
    }
    text
}

/// The fullscreen frame's bottom five rows on a screen `rows` high: the indicator row, a rule,
/// the one-row draft, a rule and the footer row.
fn frame_rows(columns: usize, rows: usize, draft: &str, footer: &str) -> Vec<(usize, String)> {
    vec![
        (rows - 4, rule(columns)),
        (rows - 3, draft.to_owned()),
        (rows - 2, rule(columns)),
        (rows - 1, footer.to_owned()),
    ]
}

/// The fullscreen exit of widths-below-40.json and exit-paths.json: exit code 0, the terminal
/// restored and the main screen empty with the cursor at its top left.
fn assert_clean_exit(capture: &Capture, context: &str) {
    assert_eq!(capture.exit_code(), 0, "{context}");
    let after = capture.screen("exit");
    assert_restored(after, context);
    assert_screen(after, &[], &format!("{context}: main screen"));
    assert_eq!(after["cursor"]["row"].integer(), 0, "{context}");
    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_path_wider_than_the_screen_in_the_dialog_and_the_header() {
    let fixture = common::fixture("terminal/header-path-overflow.json");
    let expected = &fixture["expected"];
    for (columns, rows) in [(120, 40), (80, 24)] {
        let size = format!("{columns}x{rows}");
        let probe = Probe::new();
        let workspace = probe.dir_of_length(170);
        probe.seed_profile(&[]);
        let shown = workspace.to_string_lossy().into_owned();
        let mut steps = vec![
            wait_for("dialog", "Accessing workspace:"),
            keys("down", &["Down"]),
            keys("enter", &["Enter"]),
            composer(),
            sleep("idle", 2000),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (columns, rows), &steps);
        let context = format!("a path of 170 characters at {size}");

        // The dialog wraps the whole path by characters, columns - 2 to a row.
        let Json::Object(dialog) = &expected["trustDialog"][size.as_str()]["rows"] else {
            panic!("rows")
        };
        let dialog: Vec<(usize, String)> = dialog
            .iter()
            .map(|(index, text)| (index.parse().unwrap(), fill(text.str(), columns, &shown)))
            .collect();
        assert_rows(
            capture.screen("dialog"),
            &dialog,
            &format!("{context}: dialog"),
        );

        // The header cuts it to columns - 15 cells, and row 4 stays blank.
        let Json::Object(cut) = &expected["composerHeader"][size.as_str()]["rows"] else {
            panic!("rows")
        };
        let third = fill(cut[2].1.str(), columns, &shown).replace("{logo}", LOGO[2]);
        let mut rows_expected = header(columns, &shown);
        assert_eq!(
            rows_expected[2],
            (3, third),
            "{context}: the fixture's rule"
        );
        rows_expected.push((4, String::new()));
        for label in ["composer", "idle"] {
            let screen = capture.screen(label);
            assert_eq!(screen["buffer"].str(), "alternate", "{context}");
            assert_rows(screen, &rows_expected, &format!("{context}: {label}"));
        }
        assert_eq!(
            probe.trusted_projects(),
            [forward(&workspace)],
            "{context}: trust"
        );
        assert_eq!(capture.exit_code(), 0, "{context}");
        assert_restored(capture.screen("exit"), &context);
    }
}

/// A grapheme of a workspace name: its text, the cells the header counts for it, and what the
/// pseudo console showed for it in the comparator's header (header-emoji-and-combining-paths
/// -120x40.json).
#[derive(Clone)]
struct Cluster {
    text: String,
    cells: usize,
    shown: String,
}

fn narrow(text: &str) -> Vec<Cluster> {
    text.chars()
        .map(|c| {
            let wide = ('\u{2e80}'..='\u{9fff}').contains(&c);
            Cluster {
                text: c.to_string(),
                cells: if wide { 2 } else { 1 },
                shown: c.to_string(),
            }
        })
        .collect()
}

fn cluster(text: &str, cells: usize, shown: &str) -> Vec<Cluster> {
    vec![Cluster {
        text: text.into(),
        cells,
        shown: shown.into(),
    }]
}

/// The woman technologist (a ZWJ sequence), e with a combining acute, the flag of Japan and a
/// thumbs up with a skin tone, as the fixture names them.
fn woman() -> Vec<Cluster> {
    cluster("\u{1f469}\u{200d}\u{1f4bb}", 2, "\u{1f469}")
}
fn acute() -> Vec<Cluster> {
    cluster("e\u{301}", 1, "e\u{301}")
}
fn flag() -> Vec<Cluster> {
    cluster("\u{1f1ef}\u{1f1f5}", 2, "\u{1f1ef}")
}
fn thumbs() -> Vec<Cluster> {
    cluster("\u{1f44d}\u{1f3fd}", 2, "\u{1f44d}\u{1f3fd}")
}

/// `row` without spaces and without the parts of a grapheme the console may draw on their own or
/// drop: the zero-width joiner, the laptop after it and the second regional indicator.
fn without_split_tails(row: &str) -> String {
    row.chars()
        .filter(|c| !matches!(c, ' ' | '\u{200d}' | '\u{1f4bb}' | '\u{1f1f5}'))
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn header_paths_are_cut_by_grapheme_and_cell() {
    let emoji = common::fixture("terminal/header-emoji-and-combining-paths-120x40.json");
    // The row after 'ws-' by its code points: the fixture's text spells e with its combining
    // mark as one precomposed character.
    let short_shown: String = emoji["expected"]["emo-short"]["codePointsAfterWs"]
        .strings()
        .iter()
        .map(|point| {
            let value = u32::from_str_radix(point.trim_start_matches("U+"), 16).unwrap();
            char::from_u32(value).unwrap()
        })
        .collect();
    let short_shown = format!("ws-{short_shown}");
    let repeat = |clusters: Vec<Cluster>, count: usize| -> Vec<Cluster> {
        (0..count).flat_map(|_| clusters.clone()).collect()
    };
    let cases: Vec<(&str, Vec<Cluster>)> = vec![
        ("cjk-short", narrow("ws-工作区 テスト")),
        (
            "cjk-long",
            [narrow("ws-a"), repeat(narrow("漢"), 60)].concat(),
        ),
        ("space-short", narrow("ws with spaces")),
        (
            "space-long",
            narrow(&format!("ws  with  spaces {}z", "word ".repeat(30))),
        ),
        (
            "emo-short",
            [
                narrow("ws-"),
                woman(),
                narrow(" "),
                acute(),
                narrow(" "),
                flag(),
                narrow(" "),
                thumbs(),
            ]
            .concat(),
        ),
        ("emo-long", [narrow("ws-"), repeat(woman(), 35)].concat()),
        ("comb-long", [narrow("ws-a"), repeat(acute(), 70)].concat()),
    ];
    let room = SIZE.0 - 15;
    for (case, name) in cases {
        let probe = Probe::new();
        let root = probe.dir("hdr").to_string_lossy().into_owned();
        let name_text: String = name.iter().map(|c| c.text.as_str()).collect();
        // The parent is padded so that the cut falls as the fixtures arranged it: on an odd
        // narrow prefix before a wide run, and on a kept space in space-long.
        let parent = (1..=6)
            .map(|length| format!("{root}\\{}", "h".repeat(length)))
            .find(|parent| {
                let prefix = parent.chars().count() + 1;
                match case {
                    "cjk-long" => (prefix + 4) % 2 == 1,
                    "space-long" => {
                        let path = format!("{parent}\\{name_text}");
                        path.chars().nth(room - 2) == Some(' ')
                    }
                    _ => true,
                }
            })
            .unwrap();
        fs::create_dir_all(&parent).unwrap();
        let workspace = std::path::PathBuf::from(format!("{parent}\\{name_text}"));
        fs::create_dir(&workspace).unwrap();
        probe.seed_profile(&[&workspace]);
        let mut clusters = narrow(&format!("{parent}\\"));
        clusters.extend(name);
        let total: usize = clusters.iter().map(|c| c.cells).sum();
        let shown_path = match total <= room {
            true if case == "emo-short" => format!("{parent}\\{short_shown}"),
            true => clusters.iter().map(|c| c.shown.as_str()).collect(),
            false => {
                let mut used = 0;
                let mut kept = String::new();
                for c in &clusters {
                    if used + c.cells > room - 1 {
                        break;
                    }
                    used += c.cells;
                    kept.push_str(&c.shown);
                }
                format!("{kept}…")
            }
        };
        let mut steps = vec![composer(), sleep("idle", 2500)];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let context = format!("{case}: {}", shown_path.replace(&root, "<root>"));
        let screen = capture.screen("idle");
        let expected = format!("{} {shown_path}", LOGO[2]);
        match case.starts_with("emo") {
            // How the console draws a ZWJ sequence, a flag or a skin tone depends on how the
            // program writes it, which the fixture did not trace (its 'reading'): the tails the
            // console drops for the comparator, and the spaces it shifts, are not compared
            // (P03-header-wide-and-emoji-paths.json). The cut is.
            true => assert_eq!(
                without_split_tails(&row(screen, 3)),
                without_split_tails(&expected),
                "{context}: the path row"
            ),
            false => assert_eq!(
                row(screen, 3),
                expected.trim_end(),
                "{context}: the path row"
            ),
        }
        assert_rows(
            screen,
            &[
                (1, format!("{} {PRODUCT} v{VERSION}", LOGO[0])),
                (2, LOGO[1].trim_end().to_owned()),
                (4, String::new()),
            ],
            &context,
        );
        assert_clean_exit(&capture, &context);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths() {
    let sizes = [
        (70, 24, false),
        (60, 20, false),
        (40, 20, false),
        (30, 20, true),
        (20, 12, true),
        (30, 50, true),
        (20, 60, true),
    ];
    for (columns, rows, long) in sizes {
        let probe = Probe::new();
        let workspace = match long {
            true => probe.dir_of_length(170),
            false => probe.dir("ws"),
        };
        probe.seed_profile(&[&workspace]);
        let shown = workspace.to_string_lossy().into_owned();
        // Below 30 columns the name and version take a row each.
        let mut steps = vec![
            wait_for("composer", &format!("v{VERSION}")),
            sleep("idle", 2500),
            sleep("late", 8500),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (columns, rows), &steps);
        let context = format!("{columns}x{rows}");

        // Above the frame: a blank row, the header and a blank row, the start scrolled away
        // when they do not fit above the indicator row.
        let header = header(columns, &shown);
        let room = rows - 5;
        let skipped = (header.len() + 2).saturating_sub(room);
        let mut expected: Vec<(usize, String)> = header
            .into_iter()
            .filter_map(|(index, text)| Some((index.checked_sub(skipped)?, text)))
            .collect();
        expected.extend(frame_rows(columns, rows, PROMPT, ""));
        for label in ["composer", "idle", "late"] {
            let screen = capture.screen(label);
            assert_eq!(screen["buffer"].str(), "alternate", "{context}");
            assert_screen(screen, &expected, &format!("{context}: {label}"));
            assert_drawn_cursor(screen, rows - 3, 2, &format!("{context}: {label}"));
        }
        assert_clean_exit(&capture, &context);
    }
}

/// The rows of the one-row draft `text` at 120x40, with `indicator` ending at cell 118.
fn draft_at_120(text: &str, indicator: Option<&str>, footer: &str) -> Vec<(usize, String)> {
    let mut rows = frame_rows(SIZE.0, SIZE.1, &format!("{PROMPT}{text}"), footer);
    rows.push((35, indicator.map_or(String::new(), |i| ending_at(i, 118))));
    rows
}

/// The measured gap between the two writes of step `label`.
fn gap_of(capture: &Capture, label: &str) -> i64 {
    let times = capture.input_times(label);
    times[times.len() - 1] - times[0]
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_pairs_and_the_keys_after_esc() {
    let fixture = common::fixture("terminal/esc-key-pairs-120x40.json");
    let outcomes = &fixture["expected"]["outcomes"];
    assert_eq!(
        outcomes["b"]["oneKey"]["drawnCursor"]["column"].integer(),
        8
    );
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let joinable = ["b", "f", "d", "p", "Backspace", "Enter"];
    let mut trials: Vec<(String, &str, u64)> = Vec::new();
    for key in joinable {
        for gap in [0, 100] {
            trials.push((format!("{key}-{gap}"), key, gap));
        }
    }
    for key in [".", "Esc", "Left"] {
        trials.push((format!("{key}-0"), key, 0));
    }
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (name, key, gap) in &trials {
        steps.extend([
            text(&format!("hello-{name}"), "hello world"),
            keys_apart(&format!("pair-{name}"), &["Esc", key], *gap),
            keys(&format!("esc-{name}"), &["Esc"]),
            keys(&format!("clear-{name}"), &["Ctrl+C"]),
            sleep(&format!("window-{name}"), 1200),
        ]);
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    for (name, key, _) in &trials {
        let label = format!("pair-{name}");
        let gap = gap_of(&capture, &label);
        let joined = match gap {
            g if g <= 44 => true,
            g if g >= 57 => false,
            _ => continue,
        };
        let context = format!("Esc and {key} {gap} ms apart");
        let screen = capture.screen(&label);
        let hint = Some(ESC_HINT);
        let (rows, cursor) = match (*key, joined) {
            ("b", true) => (draft_at_120("hello world", None, ""), 8),
            ("f" | "d" | "p", true) => (draft_at_120("hello world", None, ""), 13),
            ("Backspace", true) => (draft_at_120("hello", None, ""), 8),
            ("Enter", true) => {
                let rows = vec![
                    (34, ending_at(EDITOR_HINT, 118)),
                    (35, rule(SIZE.0)),
                    (36, format!("{PROMPT}hello world")),
                    (37, String::new()),
                    (38, rule(SIZE.0)),
                ];
                assert_rows(screen, &rows, &context);
                assert_drawn_cursor(screen, 37, 2, &context);
                continue;
            }
            ("Enter", false) => {
                // Escape, then Enter on a draft that is not a command: submitting waits for M2.
                assert_rows(screen, &[(35, ending_at(ESC_HINT, 118))], &context);
                continue;
            }
            ("Backspace", false) => (draft_at_120("hello worl", hint, ""), 12),
            ("Esc", _) => (draft_at_120("", None, ""), 2),
            ("Left", _) => (draft_at_120("hello world", hint, ""), 12),
            (".", _) => (draft_at_120("hello world.", hint, ""), 14),
            (other, false) => (draft_at_120(&format!("hello world{other}"), hint, ""), 14),
            (other, true) => panic!("{other} joined"),
        };
        assert_rows(screen, &rows, &context);
        assert_drawn_cursor(screen, 37, cursor, &context);
    }
    assert_eq!(capture.exit_code(), 0);
    assert_restored(capture.screen("exit"), "after the pairs");
}

/// The draft row and drawn cursor of a one-row draft at 120x40.
fn assert_draft(capture: &Capture, label: &str, draft: Option<&str>, column: usize) {
    let screen = capture.screen(label);
    if let Some(draft) = draft {
        assert_eq!(
            row(screen, 37),
            format!("{PROMPT}{draft}").trim_end_matches(' '),
            "{label}"
        );
    }
    assert_drawn_cursor(screen, 37, column, label);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queued_composer_keys() {
    keys_edit();
    keys_on_the_first_row();
    placeholder_edges();
    paste_hint_endings();
    esc_window_after_ctrl_c();
}

/// keys-edit of composer-keys-queued-120x40.json.
fn keys_edit() {
    let fixture = common::fixture("terminal/composer-keys-queued-120x40.json");
    assert_eq!(
        fixture["expected"]["keysEdit"]["steps"].array()[3]["draft"].str(),
        "❯ helo world foo"
    );
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let plan: Vec<(&str, Step, Option<&str>, usize)> = vec![
        (
            "typed",
            text("typed", "hello world foo"),
            Some("hello world foo"),
            17,
        ),
        ("home", keys("home", &["Home"]), None, 2),
        ("right-1", keys("right-1", &["Right"]), None, 3),
        ("right-2", keys("right-2", &["Right"]), None, 4),
        ("right-3", keys("right-3", &["Right"]), None, 5),
        (
            "delete",
            keys("delete", &["Delete"]),
            Some("helo world foo"),
            5,
        ),
        (
            "backspace",
            keys("backspace", &["Backspace"]),
            Some("heo world foo"),
            4,
        ),
        (
            "alt-f-1",
            keys("alt-f-1", &["Alt+f"]),
            Some("heo world foo"),
            5,
        ),
        (
            "alt-f-2",
            keys("alt-f-2", &["Alt+f"]),
            Some("heo world foo"),
            11,
        ),
        ("right-4", keys("right-4", &["Right"]), None, 12),
        ("alt-f-3", keys("alt-f-3", &["Alt+f"]), None, 15),
        (
            "alt-f-4",
            keys("alt-f-4", &["Alt+f"]),
            Some("heo world foo"),
            15,
        ),
        (
            "right-5",
            keys("right-5", &["Right"]),
            Some("heo world foo"),
            15,
        ),
        (
            "delete-2",
            keys("delete-2", &["Delete"]),
            Some("heo world foo"),
            15,
        ),
        ("end", keys("end", &["End"]), Some("heo world foo"), 15),
        (
            "right-6",
            keys("right-6", &["Right"]),
            Some("heo world foo"),
            15,
        ),
        (
            "delete-3",
            keys("delete-3", &["Delete"]),
            Some("heo world foo"),
            15,
        ),
        ("home-2", keys("home-2", &["Home"]), None, 2),
        ("csi-1", raw("csi-1", "\x1b[3~"), Some("eo world foo"), 2),
        ("csi-2", raw("csi-2", "\x1b[3~"), Some("o world foo"), 2),
        ("ctrl-c", keys("ctrl-c", &["Ctrl+C"]), Some(""), 2),
    ];
    let mut steps = vec![composer(), sleep("idle", 2500)];
    steps.extend(plan.iter().map(|(_, step, _, _)| step.clone()));
    steps.extend([
        sleep("window", 1200),
        keys("empty-backspace", &["Backspace"]),
        keys("empty-delete", &["Delete"]),
    ]);
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    for (label, _, draft, column) in &plan {
        assert_draft(&capture, label, *draft, *column);
    }
    for label in ["empty-backspace", "empty-delete"] {
        assert_draft(&capture, label, Some(""), 2);
        assert_eq!(row(capture.screen(label), 39), "", "{label}: footer");
    }
    assert_eq!(capture.exit_code(), 0);
}

/// keys-first-row of composer-keys-queued-120x40.json.
fn keys_on_the_first_row() {
    let fixture = common::fixture("terminal/composer-keys-queued-120x40.json");
    let expected = &fixture["expected"]["keysFirstRow"];
    let history_rule = expected["steps"].array()[2]["rows"]["36"]
        .str()
        .replace(" {ruleRest}", "");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![
        composer(),
        sleep("idle", 2500),
        text("earlier", "earlier entry"),
        keys_apart("esc-esc", &["Esc", "Esc"], 300),
        text("line-1", "line one"),
        keys("ctrl-j-1", &["Ctrl+J"]),
        text("line-2", "line two"),
        keys("ctrl-j-2", &["Ctrl+J"]),
        text("line-3", "line three"),
    ];
    let plan: [(&str, &str, (usize, usize)); 14] = [
        ("up-1", "Up", (36, 10)),
        ("up-2", "Up", (35, 10)),
        ("up-3", "Up", (37, 15)),
        ("up-4", "Up", (37, 15)),
        ("down-1", "Down", (35, 2)),
        ("down-2", "Down", (36, 2)),
        ("down-3", "Down", (37, 2)),
        ("down-4", "Down", (37, 2)),
        ("ctrl-home", "Ctrl+Home", (37, 2)),
        ("ctrl-end", "Ctrl+End", (37, 2)),
        ("home", "Home", (36, 2)),
        ("ctrl-home-2", "Ctrl+Home", (36, 2)),
        ("ctrl-c", "Ctrl+C", (37, 2)),
        ("rest", "Right", (37, 2)),
    ];
    steps.extend(plan.iter().map(|(label, key, _)| keys(label, &[key])));
    steps.push(sleep("window", 1200));
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    let draft = vec![
        (33, ending_at(EDITOR_HINT, 118)),
        (34, rule(SIZE.0)),
        (35, format!("{PROMPT}line one")),
        (36, "  line two".to_owned()),
        (37, "  line three".to_owned()),
        (38, rule(SIZE.0)),
    ];
    assert_rows(capture.screen("line-3"), &draft, "the draft");
    assert_drawn_cursor(capture.screen("line-3"), 37, 12, "the draft");
    for (label, _, (r, c)) in &plan {
        let screen = capture.screen(label);
        assert_drawn_cursor(screen, *r, *c, label);
        match *label {
            "up-3" | "up-4" => {
                let rows = [
                    (33, String::new()),
                    (34, String::new()),
                    (35, String::new()),
                    (36, format!("{history_rule} {}", rule(SIZE.0 - 16))),
                    (37, format!("{PROMPT}earlier entry")),
                    (38, rule(SIZE.0)),
                ];
                assert_rows(screen, &rows, label);
            }
            "ctrl-c" | "rest" => {}
            _ => assert_rows(screen, &draft[1..], label),
        }
    }
    let kept: Vec<String> = probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect();
    assert_eq!(kept, ["earlier entry"]);
    assert_eq!(capture.exit_code(), 0);
}

/// The five-line paste of paste-placeholder-keys-120x40.json.
fn five_lines() -> String {
    ["one", "two", "three", "four", "five"]
        .map(|n| format!("pasted {n}"))
        .join("\n")
}

/// The edges of paste-placeholder-keys-120x40.json, one after another in one launch, so that
/// the placeholders are numbered #1 to #4.
fn placeholder_edges() {
    let fixture = common::fixture("terminal/paste-placeholder-keys-120x40.json");
    let edges = &fixture["expected"]["edges"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let cases = [
        ("pl-bs-end", &["Left", "Left"][..], "Backspace"),
        ("pl-del-end", &["Left", "Left"][..], "Delete"),
        ("pl-bs-start", &["Home", "Right", "Right"][..], "Backspace"),
        ("pl-del-start", &["Home", "Right", "Right"][..], "Delete"),
    ];
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (case, moves, key) in cases {
        steps.extend([
            text(&format!("{case}-ab"), "ab"),
            paste(&format!("{case}-paste"), &five_lines()),
            text(&format!("{case}-cd"), "cd"),
            keys(&format!("{case}-move"), moves),
            keys(&format!("{case}-key"), &[key]),
            sleep(&format!("{case}-later"), 1000),
            keys(&format!("{case}-again"), &[key]),
            keys(&format!("{case}-clear"), &["Ctrl+C"]),
            sleep(&format!("{case}-window"), 1200),
        ]);
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    let footer = |text: &str| match text.starts_with("  ⏵⏵") {
        true => String::new(),
        false => text.to_owned(),
    };
    for (number, (case, _, _)) in cases.iter().enumerate() {
        let placeholder = format!("[Pasted text #{} +4 lines]", number + 1);
        let fill = |text: &str| {
            text.replace("❯ ", PROMPT)
                .replace("[Pasted text #1 +4 lines]", &placeholder)
        };
        let draft = &edges["draft"];
        let rows = [
            (37, fill(draft["row37"].str())),
            (39, footer(draft["footer"].str())),
        ];
        assert_rows(capture.screen(&format!("{case}-cd")), &rows, case);
        let edge = &edges[*case];
        let before = edge["cursorBefore"].integer() as usize;
        assert_drawn_cursor(capture.screen(&format!("{case}-move")), 37, before, case);
        for (label, expected) in [
            ("key", &edge["afterKey"]),
            ("later", &edge["afterKey"]),
            ("again", &edge["afterSecondKey"]),
        ] {
            let context = format!("{case}: {label}");
            let screen = capture.screen(&format!("{case}-{label}"));
            let mut rows = vec![(37, fill(expected["row37"].str()))];
            if let Some(text) = expected.get("footer") {
                rows.push((39, footer(text.str())));
            }
            // The stash tip the comparator shows after the second key is left out: Ryuzi has
            // no Ctrl+S stash for it to name.
            rows.push((35, String::new()));
            assert_rows(screen, &rows, &context);
            let column = expected["drawnCursor"].integer() as usize;
            assert_drawn_cursor(screen, 37, column, &context);
        }
    }
    assert_eq!(capture.exit_code(), 0);
}

/// The hint endings of paste-placeholder-keys-120x40.json other than by Ctrl+C.
fn paste_hint_endings() {
    let fixture = common::fixture("terminal/paste-placeholder-keys-120x40.json");
    let endings = &fixture["expected"]["hintEndings"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let cases: [(&str, Vec<Step>); 3] = [
        ("ph-bs", vec![keys("ph-bs-key", &["Backspace"])]),
        (
            "ph-del",
            vec![
                keys("ph-del-move", &["Home", "Right", "Right", "Right"]),
                keys("ph-del-key", &["Delete"]),
            ],
        ),
        (
            "ph-esc2",
            vec![
                keys("ph-esc2-first", &["Esc"]),
                keys("ph-esc2-key", &["Esc"]),
            ],
        ),
    ];
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (case, keys_of) in &cases {
        steps.extend([
            text(&format!("{case}-ab"), "ab "),
            paste(&format!("{case}-paste"), &five_lines()),
        ]);
        steps.extend(keys_of.iter().cloned());
        steps.extend([
            sleep(&format!("{case}-1s"), 1000),
            sleep(&format!("{case}-3s"), 2000),
            keys(&format!("{case}-clear"), &["Ctrl+C"]),
            sleep(&format!("{case}-window"), 1200),
        ]);
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    for (number, (case, _)) in cases.iter().enumerate() {
        let placeholder = format!("[Pasted text #{} +4 lines]", number + 1);
        let draft = format!("ab {placeholder}");
        assert_rows(
            capture.screen(&format!("{case}-paste")),
            &[(37, format!("{PROMPT}{draft}")), (39, PASTE_HINT.into())],
            case,
        );
        assert_drawn_cursor(capture.screen(&format!("{case}-paste")), 37, 30, case);
        if *case == "ph-esc2" {
            let first = capture.screen("ph-esc2-first");
            let rows = [
                (35, ending_at(ESC_HINT, 118)),
                (37, format!("{PROMPT}{draft}")),
                (39, PASTE_HINT.into()),
            ];
            assert_rows(first, &rows, "ph-esc2: first Esc");
        }
        let after = &endings[*case]["afterKey"];
        let kept = after["row37"].str().replace("❯ ", PROMPT);
        for label in ["key", "1s", "3s"] {
            let context = format!("{case}: {label}");
            let screen = capture.screen(&format!("{case}-{label}"));
            assert_rows(
                screen,
                &[(35, String::new()), (37, kept.clone()), (39, String::new())],
                &context,
            );
            if let Some(column) = after.get("drawnCursor") {
                assert_drawn_cursor(screen, 37, column.integer() as usize, &context);
            }
        }
    }
    assert_eq!(capture.exit_code(), 0);
}

/// The rows 35, 37 and 39 of each recorded screen in order, without repeats.
fn states(capture: &Capture, labels: &[String]) -> Vec<[String; 3]> {
    let mut seen: Vec<[String; 3]> = Vec::new();
    for label in labels {
        let screen = capture.screen(label);
        let state = [row(screen, 35), row(screen, 37), row(screen, 39)];
        if seen.last() != Some(&state) {
            seen.push(state);
        }
    }
    seen
}

/// esc-window-ctrlc-120x40.json: Ctrl+C in the Esc window, then a new draft and a second Esc in
/// it, and a third Esc on the empty draft.
fn esc_window_after_ctrl_c() {
    let hint = ending_at(ESC_HINT, 118);
    let draft = |text: &str| format!("{PROMPT}{text}").trim_end_matches(' ').to_owned();
    for new_draft in [false, true] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            sleep("idle", 2500),
            text("one", "draft one"),
            sleep("pause", 500),
            quick(keys("esc-1", &["Esc"])),
            sleep("hint", 200),
            quick(keys("ctrl-c", &["Ctrl+C"])),
        ];
        let mut labels = vec!["hint".to_owned(), "ctrl-c".to_owned()];
        if new_draft {
            labels.push("gap".into());
        }
        if new_draft {
            steps.extend([
                sleep("gap", 120),
                quick(text("two", "two")),
                sleep("typed", 100),
                quick(keys("esc-2", &["Esc"])),
            ]);
            labels.push("typed".into());
        }
        for at in 0..12 {
            let label = format!("t{at}");
            steps.push(sleep(&label, 100));
            labels.push(label);
        }
        if new_draft {
            steps.push(quick(keys("esc-3", &["Esc"])));
            steps.push(sleep("quiet", 700));
        }
        steps.push(sleep("rest", 1500));
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let context = format!("Esc window after Ctrl+C, new draft {new_draft}");
        let mut expected = vec![[hint.clone(), draft("draft one"), String::new()]];
        expected.push([hint.clone(), draft(""), CTRL_C_HINT.into()]);
        if new_draft {
            expected.push([hint.clone(), draft("two"), CTRL_C_HINT.into()]);
            expected.push([String::new(), draft(""), CTRL_C_HINT.into()]);
        } else {
            expected.push([String::new(), draft(""), CTRL_C_HINT.into()]);
        }
        expected.push([String::new(), draft(""), String::new()]);
        assert_eq!(states(&capture, &labels), expected, "{context}");
        if new_draft {
            let third = *capture.input_times("esc-3").last().unwrap();
            let late: Vec<i64> = capture
                .output_times()
                .into_iter()
                .filter(|at| (third..third + 700).contains(at))
                .collect();
            assert!(late.is_empty(), "{context}: output after the third Esc");
            let kept: Vec<String> = probe
                .history()
                .iter()
                .map(|record| record["display"].str().to_owned())
                .collect();
            assert_eq!(kept, ["two"], "{context}: history");
        }
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn editor_name_paste_threshold_and_tui_noops() {
    editor_names();
    paste_threshold_on_short_screens();
    tui_naming_the_running_renderer();
}

/// editor-name-hint-120x40.json.
fn editor_names() {
    let quoted = r#""C:\Program Files\Microsoft VS Code\bin\code.cmd" --wait"#;
    let cases: [(&[(&'static str, &str)], &str); 6] = [
        (&[("VISUAL", "code")], "VS Code"),
        (&[("EDITOR", "vim")], "Vim"),
        (&[("VISUAL", "nano"), ("EDITOR", "vim")], "nano"),
        (&[("VISUAL", quoted)], "Program"),
        (&[("EDITOR", r"C:\Tools\Helix\hx.exe")], "Hx.exe"),
        (&[("VISUAL", ""), ("EDITOR", "emacs")], "Emacs"),
    ];
    for (variables, name) in cases {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            sleep("idle", 500),
            text("a", "a"),
            keys("hint", &["Ctrl+J"]),
        ];
        steps.extend(exit_steps());
        let extra: Vec<(&'static str, String)> = variables
            .iter()
            .map(|(variable, value)| (*variable, value.to_string()))
            .collect();
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let context = format!("{variables:?}");
        let screen = capture.screen("hint");
        let rows = [
            (34, ending_at(&format!("ctrl+g to edit in {name}"), 118)),
            (36, format!("{PROMPT}a")),
            (37, String::new()),
        ];
        assert_rows(screen, &rows, &context);
        assert_drawn_cursor(screen, 37, 2, &context);
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

/// paste-threshold-short-screens.json at 12 to 8 rows: the threshold and the numbering. Where
/// the comparator leaves out the footer row on these screens is not compared (a gap of
/// P03-editor-paste-and-tui.json): the rows are those of Ryuzi's own frame.
fn paste_threshold_on_short_screens() {
    let pastes = [
        "one line paste",
        "line one\nline two",
        "line one\nline two\nline three",
        "line one\nline two\nline three\nline four",
    ];
    for rows in [12, 11, 10, 9, 8] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        // Below 9 rows the header's first row is scrolled away.
        let mut steps = vec![wait_for("composer", "❯"), sleep("idle", 2500)];
        for (index, text) in pastes.iter().enumerate() {
            steps.extend([
                paste(&format!("paste-{index}"), text),
                keys(&format!("clear-{index}"), &["Ctrl+C"]),
                sleep(&format!("window-{index}"), 1200),
            ]);
        }
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (120, rows), &steps);
        let inline = 2.min(rows.saturating_sub(10));
        let mut placeholders = 0;
        for (index, text) in pastes.iter().enumerate() {
            let context = format!("{rows} rows, {index} breaks");
            let screen = capture.screen(&format!("paste-{index}"));
            let lines: Vec<&str> = text.split('\n').collect();
            let (draft, footer) = match index <= inline {
                true => {
                    let draft: Vec<String> = lines
                        .iter()
                        .enumerate()
                        .map(|(i, line)| match i {
                            0 => format!("{PROMPT}{line}"),
                            _ => format!("  {line}"),
                        })
                        .collect();
                    (draft, String::new())
                }
                false => {
                    placeholders += 1;
                    let placeholder = match index {
                        0 => format!("[Pasted text #{placeholders}]"),
                        _ => format!("[Pasted text #{placeholders} +{index} lines]"),
                    };
                    (
                        vec![format!("{PROMPT}{placeholder}")],
                        PASTE_HINT.to_owned(),
                    )
                }
            };
            let top = rows - 2 - draft.len();
            let mut expected: Vec<(usize, String)> = (top..).zip(draft.iter().cloned()).collect();
            expected.push((top - 1, rule(120)));
            expected.push((rows - 2, rule(120)));
            let hint = match draft.len() > 1 {
                true => ending_at(EDITOR_HINT, 118),
                false => String::new(),
            };
            expected.push((top - 2, hint));
            if rows >= 10 {
                expected.push((rows - 1, footer));
            }
            assert_rows(screen, &expected, &context);
        }
        assert_eq!(capture.exit_code(), 0, "{rows} rows");
    }
}

/// tui-noops-120x40.json, the fullscreen cases.
fn tui_naming_the_running_renderer() {
    let fixture = common::fixture("terminal/tui-noops-120x40.json");
    let cases = &fixture["expected"]["cases"];
    for (case, seeded) in [
        ("tui-noop-fs", "{\"theme\":\"auto\"}"),
        (
            "tui-noop-fs-set",
            "{\"theme\":\"auto\",\"tui\":\"fullscreen\"}",
        ),
    ] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(seeded);
        let mut steps = vec![
            composer(),
            sleep("idle", 2500),
            text("typed", "/tui fullscreen"),
            sleep("pause", 800),
            keys("enter", &["Enter"]),
            sleep("later", 2000),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let rows = &cases[case]["rows"];
        // Below the header's blank row and the entry's own blank row; the comparator's
        // auto-mode notice above them is not drawn (ADR 0018). The fixture spells the space
        // after '⎿' and the U+00A0 after it as two spaces.
        let expected = [
            (5, String::new()),
            (6, rows["10"].str().to_owned()),
            (7, rows["11"].str().replacen("⎿  ", "⎿ \u{a0}", 1)),
            (37, PROMPT.to_owned()),
        ];
        for label in ["enter", "later"] {
            let screen = capture.screen(label);
            assert_eq!(screen["buffer"].str(), "alternate", "{case}: {label}");
            assert_rows(screen, &expected, &format!("{case}: {label}"));
            assert_eq!(inverse_cells(screen), [(37, 2)], "{case}: {label}");
        }
        let settings = fs::read_to_string(probe.profile.join("settings.json")).unwrap();
        let after = match case {
            "tui-noop-fs" => "{\n  \"theme\": \"auto\",\n  \"tui\": \"fullscreen\"\n}\n",
            _ => seeded,
        };
        assert_eq!(settings, after, "{case}: settings.json");
        assert_clean_exit(&capture, case);
    }
}
