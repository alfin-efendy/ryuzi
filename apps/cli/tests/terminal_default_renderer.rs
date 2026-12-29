//! The default renderer's M1 scope of ADR 0030 on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the wave 7 fixtures after Ryuzi's identity
//! substitutions (seams S2 and S4): paths wider than the screen, wide and clustered characters in
//! the header, narrow widths, the Esc pairs and the keys after Esc, the keys measured from the earlier
//! queue, the editor name, the paste threshold on short screens and the /tui no-ops; and the terminal fixtures
//! wave 8 fixtures: emoji sequences in the draft, the transcript and the header, a tall draft's
//! footer row, the Ctrl+C hint at narrow widths, a second paste, Esc after an armed exit, more
//! keys after Esc and the editor name from the IDE table; and the wave 9 fixtures: the tall
//! draft's middle row, VISUAL and EDITOR trimming with the other IDE keys, and the blank row a
//! reply frame writes whole. Every launch ends with Ctrl+C twice, written again when the harness
//! stalled between the two presses (`exit_by_ctrl_c_twice_apart`).
//!
//! Default-mode footers follow authorization/mode-cycle-no-auto-120x40.json and
//! authorization/turn-keys-120x40.json. The timed agents suffix is omitted (ADR 0025).
//! The pseudo-console tests run only when asked for:
//! `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::os::windows::ffi::OsStrExt;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, assert_drawn_cursor, assert_restored, assert_rows, assert_screen, cell_width,
    drawn_rows, ending_at, exit_by_ctrl_c_twice_apart, fixture_rows, forward, inverse_cells, keys,
    keys_apart, paste, quick, raw, row, sleep, text, wait_exit, wait_for, wait_for_inverse,
    wait_for_not_inverse, wait_for_rows, wait_gone, wide_cells, Capture, Probe, Step, LOGO,
    PRODUCT, VERSION,
};
use common::shell::{DEFAULT_FOOTER, DRAFT_FOOTER};

const PROMPT: &str = "❯\u{a0}";
const EDITOR_HINT: &str = "ctrl+g to edit in Notepad";
const ESC_HINT: &str = "esc again to clear";
const CTRL_C_HINT: &str = "  Press Ctrl-C again to exit";
const PASTE_HINT: &str = "  paste again to expand";
const SIZE: (usize, usize) = (120, 40);

// Unmeasured below 80 columns. The manual footer uses one cell per character.
fn clipped(footer: &str, columns: usize) -> String {
    footer
        .chars()
        .take(columns)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

/// Let the exit window close before the next trial. Observe the hint first so a slow
/// redraw cannot satisfy the disappearance check before Ctrl+C has been handled.
fn clear_draft(clear: &str, cleared: &str) -> [Step; 3] {
    [
        quick(keys(clear, &["Ctrl+C"])),
        quick(wait_for(&format!("{clear}-hint"), CTRL_C_HINT)),
        wait_gone(cleared, CTRL_C_HINT),
    ]
}

fn exit_steps() -> Vec<Step> {
    exit_steps_apart(300)
}

/// Ctrl+C twice, `gap_ms` apart, and the wait for the program to exit, whose snapshot is
/// labelled `exit`; written again when the harness stalled between the two presses for
/// longer than the exit window (`exit_by_ctrl_c_twice_apart`).
fn exit_steps_apart(gap_ms: u64) -> Vec<Step> {
    exit_by_ctrl_c_twice_apart(gap_ms).to_vec()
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
fn frame_rows(columns: usize, rows: usize, draft: &str) -> Vec<(usize, String)> {
    let footer = if draft == PROMPT {
        DEFAULT_FOOTER
    } else {
        DRAFT_FOOTER
    };
    vec![
        (rows - 4, rule(columns)),
        (rows - 3, draft.to_owned()),
        (rows - 2, rule(columns)),
        (rows - 1, clipped(footer, columns)),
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

        // The dialog wraps the whole path by cells, columns - 2 to a row: here one character
        // each.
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

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_dialog_path_with_wide_characters_breaks_by_cells() {
    // The comparator's trust dialog at 120x40 (evidence 694b6f36-cf78-48de-b5e2-598987e0358d, case
    // trust-cjk): the path breaks at 118 cells by whole characters, a wide one that does not fit
    // starting the next row, two rows below 'Accessing workspace:'. The rows follow this probe's
    // own path.
    let probe = Probe::new();
    let workspace = probe.dir(&format!("ws-a{}", "\u{6f22}".repeat(60)));
    probe.seed_profile(&[]);
    let mut steps = vec![
        wait_for("dialog", "Accessing workspace:"),
        sleep("shown", 500),
    ];
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    let mut expected: Vec<String> = vec![String::new()];
    let mut used = 0;
    for c in workspace.to_string_lossy().chars() {
        let cells = if c == '\u{6f22}' { 2 } else { 1 };
        if used + cells > 118 {
            expected.push(String::new());
            used = 0;
        }
        expected.last_mut().unwrap().push(c);
        used += cells;
    }
    assert!(expected.len() >= 2, "the path takes two rows");
    let screen = capture.screen("shown");
    let accessing = (0..SIZE.1)
        .find(|index| row(screen, *index) == " Accessing workspace:")
        .expect("the dialog");
    let rows: Vec<(usize, String)> = expected
        .iter()
        .enumerate()
        .map(|(offset, text)| (accessing + 2 + offset, format!(" {text}")))
        .chain([(accessing + 2 + expected.len(), String::new())])
        .collect();
    assert_rows(screen, &rows, "the path's rows");
    assert_eq!(capture.exit_code(), 1);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reply_breaks_a_long_word_from_the_row_it_follows() {
    // The comparator at 120x40 (evidence 694b6f36-cf78-48de-b5e2-598987e0358d, case zwj-wide-m):
    // a reply's word longer than the row starts on the row of the word before it unless that
    // takes more rows, as a notice's does. Ryuzi answers only with a configured Model (ADR 0020,
    // ADR 0036).
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let wide = "\u{6f22}";
    let reply = format!("ab {}\n\nws {}", "x".repeat(130), wide.repeat(70));
    let mock = MockProvider::start(&probe.dir("mock"), &reply);
    let mut steps = vec![
        composer(),
        sleep("idle", 2500),
        text("a", "a"),
        keys("submit", &["Enter"]),
        wait_for("reply", &wide.repeat(13)),
        sleep("reply-w", 1000),
    ];
    steps.extend(exit_steps());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let screen = capture.screen("reply-w");
    let rows: Vec<String> = (0..SIZE.1)
        .map(|index| row(screen, index).replace('\u{a0}', " "))
        .collect();
    let echo = rows
        .iter()
        .position(|text| text == "❯ a")
        .expect("the echo");
    let transcript = [
        String::new(),
        format!("● ab {}", "x".repeat(115)),
        format!("  {}", "x".repeat(15)),
        String::new(),
        format!("  ws {}", wide.repeat(57)),
        format!("  {}", wide.repeat(13)),
    ];
    for (offset, text) in transcript.iter().enumerate() {
        let index = echo + 1 + offset;
        assert_eq!(&rows[index], text, "transcript row {index}");
    }
    mock.finish();
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reply_row_after_a_full_row_holds_one_cell_less() {
    // The comparator at 120x40 and 80x24 (evidence 0a59ade9-9b6a-470f-883a-bb7feeb07bcf,
    // zwj-fullrow-m and zwj-fullrow-80-m): after a reply row that its words fill exactly, the
    // space at the break starts the next row, which is drawn without it and holds one cell less.
    // The same line with a first row one cell short, and a line whose next row has a cell to
    // spare, break as before.
    for (columns, rows_high) in [(120, 40), (80, 24)] {
        let column = columns - 2;
        let full = format!(
            "{} {}",
            "x".repeat(column / 2 - 1),
            "y".repeat(column - column / 2)
        );
        let short = format!(
            "{} {}",
            "x".repeat(column / 2 - 1),
            "y".repeat(column - column / 2 - 1)
        );
        let z = "z".repeat(column - 5);
        let m = "m".repeat(column);
        let n = "n".repeat(column - 6);
        let reply = format!("{full} {z} dddd\n\n{short} {z} dddd\n\n{m} {n} ooo");
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mock = MockProvider::start(&probe.dir("mock"), &reply);
        let mut steps = vec![
            composer(),
            sleep("idle", 2500),
            text("a", "a"),
            keys("submit", &["Enter"]),
            wait_for("reply", " ooo"),
            sleep("reply-w", 1000),
        ];
        steps.extend(exit_steps());
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let capture = probe.launch_with(&[], &workspace, (columns, rows_high), &steps, &extra);
        let screen = capture.screen("reply-w");
        let rows: Vec<String> = (0..rows_high)
            .map(|index| row(screen, index).replace('\u{a0}', " "))
            .collect();
        let echo = rows
            .iter()
            .position(|text| text == "❯ a")
            .expect("the echo");
        let transcript = [
            String::new(),
            format!("● {full}"),
            format!("  {z}"),
            "  dddd".to_owned(),
            String::new(),
            format!("  {short}"),
            format!("  {z} dddd"),
            String::new(),
            format!("  {m}"),
            format!("  {n} ooo"),
        ];
        for (offset, text) in transcript.iter().enumerate() {
            let index = echo + 1 + offset;
            assert_eq!(
                &rows[index], text,
                "{columns}x{rows_high}: transcript row {index}"
            );
        }
        mock.finish();
        assert_eq!(capture.exit_code(), 0, "{columns}x{rows_high}");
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

/// The thumbs up with a skin tone where text or another sequence follows it: the pseudo console
/// shows the thumb alone in two cells (emoji-sequences-draft-transcript-header-120x40.json).
fn thumbs_followed() -> Vec<Cluster> {
    cluster("\u{1f44d}\u{1f3fd}", 2, "\u{1f44d}")
}

/// The longest working directory Windows starts a process in, in UTF-16 units: MAX_PATH less
/// the trailing backslash it adds and the terminating null.
const WORKING_DIRECTORY_LIMIT: usize = 258;

fn cells_of(clusters: &[Cluster]) -> usize {
    clusters.iter().map(|c| c.cells).sum()
}

/// How many times a unit of `unit` cells must follow `prefix` cells for a path to pass the
/// header's cut of `room` cells by two units, or none when a whole unit would not come before
/// the cut, which then falls outside the repeated run.
fn repeats(prefix: usize, unit: usize, room: usize) -> Option<usize> {
    (prefix + unit < room).then(|| (room + 2 * unit - prefix).div_ceil(unit))
}

/// The Workspace name of a header case after a parent of `prefix` cells and its backslash: the
/// long names repeat their unit only as often as the cut needs, and there is none when the
/// parent leaves too little room before the cut.
fn header_case(case: &str, prefix: usize, room: usize) -> Option<Vec<Cluster>> {
    let long = |head: Vec<Cluster>, unit: Vec<Cluster>| -> Option<Vec<Cluster>> {
        let count = repeats(prefix + cells_of(&head), cells_of(&unit), room)?;
        let run = (0..count).flat_map(|_| unit.clone());
        Some(head.into_iter().chain(run).collect())
    };
    let name = match case {
        "cjk-short" => narrow("ws-工作区 テスト"),
        "cjk-long" => long(narrow("ws-a"), narrow("漢"))?,
        "space-short" => narrow("ws with spaces"),
        "space-long" => [
            long(narrow("ws  with  spaces "), narrow("word "))?,
            narrow("z"),
        ]
        .concat(),
        "emo-short" => [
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
        "emo-long" => long(narrow("ws-"), woman())?,
        "wt-long-oddcell" => long(narrow("ws-a"), woman())?,
        "comb-long" => long(narrow("ws-a"), acute())?,
        "mix-evencell" | "mix-oddcell" => [
            narrow("ws-a"),
            woman(),
            narrow("x"),
            woman(),
            woman(),
            narrow("y"),
            flag(),
            narrow("z"),
            thumbs_followed(),
            narrow("w end"),
        ]
        .concat(),
        "flag-long-evencell" => long(narrow("ws-a"), flag())?,
        "thumb-long-evencell" => long(narrow("ws-"), thumbs_followed())?,
        other => panic!("no header case {other}"),
    };
    Some(name)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn header_paths_are_cut_by_grapheme_and_cell() {
    let emoji = common::fixture("terminal/header-emoji-and-combining-paths-120x40.json");
    let sequences = common::fixture("terminal/emoji-sequences-draft-transcript-header-120x40.json");
    assert!(sequences["expected"]["header"]["rule"]
        .str()
        .contains("max(columns − 15, 20) = 105 cells"));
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
    let cases = [
        "cjk-short",
        "cjk-long",
        "space-short",
        "space-long",
        "emo-short",
        "emo-long",
        "comb-long",
        "mix-evencell",
        "mix-oddcell",
        "wt-long-oddcell",
        "flag-long-evencell",
        "thumb-long-evencell",
    ];
    let room = SIZE.0 - 15;
    for case in cases {
        let probe = Probe::new();
        let root = probe.dir("hdr").to_string_lossy().into_owned();
        // The parent is padded so that the cut falls as the fixtures arranged it: on an odd
        // narrow prefix before a wide run, on a kept space in space-long, and with the first
        // sequence on an even or odd cell (the header's path starts at cell 11).
        let (parent, name) = (1..=6)
            .map(|length| format!("{root}\\{}", "h".repeat(length)))
            .filter_map(|parent| {
                let prefix = parent.chars().count() + 1;
                let name = header_case(case, prefix, room)?;
                Some((parent, name))
            })
            .find(|(parent, name)| {
                let prefix = parent.chars().count() + 1;
                let head = name.iter().take_while(|c| c.text.chars().count() == 1);
                let first_sequence = 11 + prefix + head.count();
                match case {
                    "cjk-long" => (prefix + 4) % 2 == 1,
                    "space-long" => {
                        let text: String = name.iter().map(|c| c.text.as_str()).collect();
                        let path = format!("{parent}\\{text}");
                        path.chars().nth(room - 2) == Some(' ')
                    }
                    _ if case.ends_with("-evencell") => first_sequence % 2 == 0,
                    _ if case.ends_with("-oddcell") => first_sequence % 2 == 1,
                    _ => true,
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{case}: no parent under this RYUZI_TEST_ROOT ({} characters) puts the cut \
                     where the fixture puts it: set it to a shorter directory",
                    common::test_root().to_string_lossy().chars().count()
                )
            });
        let name_text: String = name.iter().map(|c| c.text.as_str()).collect();
        let workspace = std::path::PathBuf::from(format!("{parent}\\{name_text}"));
        let units = workspace.as_os_str().encode_wide().count();
        assert!(
            units <= WORKING_DIRECTORY_LIMIT,
            "{case}: the Workspace path takes {units} UTF-16 units, more than the \
             {WORKING_DIRECTORY_LIMIT} a working directory may have under this RYUZI_TEST_ROOT \
             ({} characters): set it to a shorter directory",
            common::test_root().to_string_lossy().chars().count()
        );
        fs::create_dir_all(&parent).unwrap();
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
        let mut steps = vec![wait_for("idle", shown_path.trim_end())];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let context = format!("{case}: {}", shown_path.replace(&root, "<root>"));
        let screen = capture.screen("idle");
        // The row as the pseudo console shows it, spaces, joiners and tails included: for the
        // emoji paths, what conhost made of the comparator's output.
        assert_eq!(
            row(screen, 3),
            format!("{} {shown_path}", LOGO[2]).trim_end(),
            "{context}: the path row"
        );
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

/// The Model of the header recordings' launches, which Ryuzi's header labels by its ID with the
/// billing label of an API key (model-origin-display.json).
const HEADER_MODEL: &str = "claude-opus-5-5";

/// The settings file of the classic renderer, as the header recordings seed it.
const CLASSIC_SETTINGS: &str = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";

/// A recorded row of the header recordings in Ryuzi's identity: `{logo}` is the logo of header
/// row `index - top`, the Model label is Ryuzi's, `{workspace[a:b]}` and `{workspace}` the path
/// as the header shows it, `{padToN}` pads the row to N cells, the prompt keeps its no-break
/// space, and the footer is Ryuzi's manual-mode footer: auto mode stays out of the terminal
/// program (spec D21, ADR 0025) and the timed agents suffix is omitted (ADR 0025).
fn recorded_row(text: &str, index: usize, top: usize, columns: usize, workspace: &str) -> String {
    let mut text = repeats_filled(text);
    text = fill(&text, columns, workspace)
        .replace("{version}", VERSION)
        .replace("{workspace}", workspace)
        .replace(
            "{activeModelLabel} · {billingLabel}",
            &format!("{HEADER_MODEL} · API Usage Billing"),
        );
    if let Some(rest) = text.strip_prefix("{logo}") {
        text = format!("{}{rest}", LOGO[index - top]);
    }
    for footer in [
        "  ⏸ manual mode on · ? for shortcuts · ← for agents",
        "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents",
        "  ⏵⏵ auto mode on",
    ] {
        if let Some(rest) = text.strip_prefix(footer) {
            text = format!("{DEFAULT_FOOTER}{rest}");
        }
    }
    if let Some((head, rest)) = text.split_once("{padTo") {
        let (width, tail) = rest.split_once('}').unwrap();
        let width: usize = width.parse().unwrap();
        let used: usize = head.chars().chain(tail.chars()).map(cell_width).sum();
        text = format!("{head}{}{tail}", " ".repeat(width - used));
    }
    if text.trim_end() == "❯" {
        text = PROMPT.to_owned();
    }
    text.trim_end_matches(' ').to_owned()
}

/// `text` with the recordings' `{N spaces}` and `{N × c}` written out.
fn repeats_filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}').map(|end| start + end) else {
            break;
        };
        let inner = &rest[start + 1..end];
        let repeated = match inner.split_once(' ') {
            Some((count, "spaces")) => count.parse().ok().map(|n: usize| " ".repeat(n)),
            Some((count, unit)) => match (count.parse::<usize>(), unit.strip_prefix("× ")) {
                (Ok(n), Some(unit)) => Some(unit.repeat(n)),
                _ => None,
            },
            None => None,
        };
        out.push_str(&rest[..start]);
        match repeated {
            Some(repeated) => out.push_str(&repeated),
            None => out.push_str(&rest[start..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A fixture's `{"row": "text"}` object as rows in Ryuzi's identity (`recorded_row`).
fn recorded_rows(rows: &Json, top: usize, columns: usize, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object: {rows:?}")
    };
    members
        .iter()
        .map(|(index, text)| {
            let index: usize = index.parse().unwrap();
            (
                index,
                recorded_row(text.str(), index, top, columns, workspace),
            )
        })
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_hides_its_path_as_the_recording_does() {
    // header-hidden-path-120x40.json: CLAUDE_CODE_HIDE_CWD, read as RYUZI_HIDE_CWD (ADR 0004),
    // hides the path for 1 and shows it for 0, false, the empty text and when unset, in both
    // renderers. The recording ran in manual mode, as Ryuzi does (spec D21).
    let fixture = common::fixture("terminal/header-hidden-path-120x40.json");
    let launches = fixture["launches"].array();
    assert_eq!(launches.len(), 10);
    for launch in launches {
        let renderer = launch["renderer"].str();
        let value = match &launch["CLAUDE_CODE_HIDE_CWD"] {
            Json::Null => None,
            value => Some(value.str().to_owned()),
        };
        let path = launch["path"].str();
        let context = format!("{renderer}, RYUZI_HIDE_CWD {value:?}");
        let probe = Probe::new();
        // In the home directory, as the recording's workspace was: the header shows '~\ws'.
        let workspace = probe.dir(r"home\ws");
        probe.seed_profile(&[&workspace]);
        let classic = renderer == "classic";
        if classic {
            probe.write_settings(CLASSIC_SETTINGS);
        }
        let mut extra = vec![("ANTHROPIC_MODEL", HEADER_MODEL.to_owned())];
        if let Some(value) = &value {
            extra.push(("RYUZI_HIDE_CWD", value.clone()));
        }
        let mut steps = vec![composer(), sleep("idle", 2500)];
        steps.extend(exit_steps());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let expected = &fixture["expected"][renderer][path];
        let top = if classic { 0 } else { 1 };
        let rows = recorded_rows(&expected["rows"], top, SIZE.0, r"~\ws");
        let cursor = &expected["drawnCursor"];
        for label in ["composer", "idle"] {
            let screen = capture.screen(label);
            let context = format!("{context}: {label}");
            assert_eq!(
                screen["buffer"].str(),
                expected["buffer"].str(),
                "{context}"
            );
            assert_screen(screen, &rows, &context);
            assert_drawn_cursor(
                screen,
                cursor["row"].integer() as usize,
                cursor["column"].integer() as usize,
                &context,
            );
        }
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_trims_the_hide_setting_as_javascript_does() {
    // The reference's boolean reader trims U+FEFF but keeps U+0085.
    let shown = ["\u{feff}YeS\t", "on\u{85}"].map(|value| {
        let probe = Probe::new();
        let workspace = probe.dir(r"home\ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![composer()];
        steps.extend(exit_steps());
        let extra = [("RYUZI_HIDE_CWD", value.to_owned())];
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        assert_clean_exit(&capture, value);
        row(capture.screen("composer"), 3).contains(r"~\ws")
    });
    assert_eq!(shown, [false, true]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_header_cuts_a_long_path() {
    // classic-header-path.json at both sizes: the path of 170 characters cut to columns - 15
    // cells, the header three rows, the same 2.5 s later; a path that fits is shown whole
    // (negativePath). The recording ran in auto mode: its auto-mode paragraph has no row in
    // Ryuzi (spec D21), whose frame follows the header as the comparator's does in manual mode
    // (header-hidden-path-120x40.json, classic): two blank rows, then the frame from row 5.
    let fixture = common::fixture("terminal/classic-header-path.json");
    let expected = &fixture["expected"];
    assert!(expected["rule"]
        .str()
        .contains("its first columns − 16 characters followed by '…'"));
    for (columns, rows_high) in [(120, 40), (80, 24)] {
        let size = format!("{columns}x{rows_high}");
        for long in [true, false] {
            let probe = Probe::new();
            let parent = probe.dir("hdr");
            let prefix = parent.to_string_lossy().chars().count() + 1;
            let name = match long {
                true => format!("ws-{}", "p".repeat(170 - prefix - 3)),
                false => "ws".to_owned(),
            };
            let workspace = probe.dir(&format!(r"hdr\{name}"));
            let shown = workspace.to_string_lossy().into_owned();
            assert_eq!(shown.chars().count() == 170, long, "{shown}");
            probe.seed_profile(&[&workspace]);
            probe.write_settings(CLASSIC_SETTINGS);
            let mut steps = vec![composer(), sleep("idle", 2500)];
            steps.extend(exit_steps());
            let extra = [("ANTHROPIC_MODEL", HEADER_MODEL.to_owned())];
            let capture = probe.launch_with(&[], &workspace, (columns, rows_high), &steps, &extra);
            let context = format!("{size}, a path of {} characters", shown.chars().count());

            let recorded = recorded_rows(&expected[size.as_str()]["rows"], 0, columns, &shown);
            let footer = recorded.last().unwrap().1.clone();
            let mut rows: Vec<(usize, String)> = recorded.into_iter().take(3).collect();
            if !long {
                rows[2] = (2, format!("{} {shown}", LOGO[2]));
            }
            assert_eq!(
                rows[2].1.chars().count(),
                match long {
                    true => 11 + columns - 15,
                    false => 11 + shown.chars().count(),
                },
                "{context}: the path cell"
            );
            rows.extend([
                (5, rule(columns)),
                (6, PROMPT.to_owned()),
                (7, rule(columns)),
                (8, footer),
            ]);
            for label in ["composer", "idle"] {
                let screen = capture.screen(label);
                assert_eq!(screen["buffer"].str(), "main", "{context}");
                assert_screen(screen, &rows, &format!("{context}: {label}"));
            }
            assert_eq!(capture.exit_code(), 0, "{context}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rows_below_a_header_of_combining_marks_stay_in_place() {
    // header-combining-footer-row-120x40.json, comb-long-nf: the path of 'ws-a' and 70 × U+00E9
    // cut to 105 cells in a 116-cell row, rows 35-39 the effort notice, a rule, the prompt, a
    // rule and the footer, at the first frame and 2.5 s later. Auto mode stays out (spec D21), so
    // the auto-mode paragraph below the header has no rows and the footer is the manual-mode
    // footer.
    //
    // With 70 × (e U+0301), comb-long-fs, Ryuzi writes the same rows at the same absolute rows and
    // leaves out the displaced rows of expected.screen.comb-long-fs (the footer written over the
    // lower rule, its second half alone on row 39): ADR 0051 decides this for conhost. Conhost
    // gives each mark a cell of its own, so the header row wraps in its buffer. When conhost
    // sends that buffer as it is (the fixture's conhostSends), the harness, which joins each mark
    // with its letter again, shows the rows below the header one row higher: rows 34-38, row 39
    // blank, as ADR 0051 records for the parity run. Otherwise the harness shows Ryuzi's rows
    // where it wrote them. Which of the two a launch shows varies from run to run with conhost;
    // the test takes the one the prompt row shows and requires every row of it, in both
    // snapshots.
    let fixture = common::fixture("terminal/header-combining-footer-row-120x40.json");
    let screens = &fixture["expected"]["screen"];
    assert!(screens["rowsAbove"].str().contains("in 116 cells"));
    let recorded = &screens["comb-long-nf"];
    for (case, letter) in [("comb-long-nf", "\u{e9}"), ("comb-long-fs", "e\u{301}")] {
        let probe = Probe::new();
        let parent = probe.dir("hdr");
        let name = format!("ws-a{}", letter.repeat(70));
        let workspace = probe.dir(&format!(r"hdr\{name}"));
        let shown = workspace.to_string_lossy().into_owned();
        let prefix = parent.to_string_lossy().chars().count() + 1 + 4;
        assert!(prefix + 70 > 105, "{case}: the path must be cut");
        let kept = 104 - prefix;
        let cut = format!(
            "{}{}…",
            &shown[..shown.len() - name.len() + 4],
            letter.repeat(kept)
        );
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![composer(), sleep("idle", 2500)];
        steps.extend(exit_steps());
        let extra = [("ANTHROPIC_MODEL", HEADER_MODEL.to_owned())];
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        for (label, recorded_label) in [("composer", "first-frame-again"), ("idle", "idle-2.5s")] {
            let context = format!("{case}: {label}");
            let screen = capture.screen(label);
            let higher = match case {
                "comb-long-fs" if row(screen, 36) == PROMPT => 1,
                _ => 0,
            };
            let mut rows = vec![
                (1, format!("{} {PRODUCT} v{VERSION}", LOGO[0])),
                (2, format!("{} {HEADER_MODEL} · API Usage Billing", LOGO[1])),
                (3, format!("{} {cut}", LOGO[2])),
            ];
            let below = recorded_rows(&recorded[recorded_label], 0, SIZE.0, &shown);
            assert_eq!(below.len(), 5, "{context}");
            rows.extend(
                below
                    .into_iter()
                    .map(|(index, text)| (index - higher, text)),
            );
            assert_screen(screen, &rows, &context);
            assert_drawn_cursor(screen, 37 - higher, 2, &context);
        }
        assert_clean_exit(&capture, case);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_70x24() {
    assert_narrow_frame(70, 24, false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_60x20() {
    assert_narrow_frame(60, 20, false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_40x20() {
    assert_narrow_frame(40, 20, false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_30x20() {
    assert_narrow_frame(30, 20, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_20x12() {
    assert_narrow_frame(20, 12, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_30x50() {
    assert_narrow_frame(30, 50, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_header_and_frame_at_narrow_widths_20x60() {
    assert_narrow_frame(20, 60, true);
}

fn assert_narrow_frame(columns: usize, rows: usize, long: bool) {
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
        // widths-below-40 and composer-narrow-widths compare the same frame
        // at 2.5 s and about 11 s, across the timed footer and notice changes.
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
    expected.extend(frame_rows(columns, rows, PROMPT));
    for label in ["composer", "idle", "late"] {
        let screen = capture.screen(label);
        assert_eq!(screen["buffer"].str(), "alternate", "{context}");
        assert_screen(screen, &expected, &format!("{context}: {label}"));
        assert_drawn_cursor(screen, rows - 3, 2, &format!("{context}: {label}"));
    }
    assert_clean_exit(&capture, &context);
}

/// The rows of the one-row draft `text` at 120x40, with `indicator` ending at cell 118.
fn draft_at_120(text: &str, indicator: Option<&str>) -> Vec<(usize, String)> {
    let mut rows = frame_rows(SIZE.0, SIZE.1, &format!("{PROMPT}{text}"));
    rows.push((35, indicator.map_or(String::new(), |i| ending_at(i, 118))));
    rows
}

/// The measured gap between the two writes of step `label`.
fn gap_of(capture: &Capture, label: &str) -> i64 {
    let times = capture.input_times(label);
    times[times.len() - 1] - times[0]
}

/// The draft rows and the cursor's column after Esc and `key` typed over "hello world", read as
/// one key (`joined`) or as two; `None` for the picker of Meta+P and for Esc then Enter, whose
/// frames are compared in their own way. A joined f or d at the text's end changes nothing, so
/// the wait for this frame is then a wait for quiet output.
fn pair_frame(key: &str, joined: bool) -> Option<(Vec<(usize, String)>, usize)> {
    let hint = Some(ESC_HINT);
    let frame = match (key, joined) {
        ("b", true) => (draft_at_120("hello world", None), 8),
        ("f" | "d", true) => (draft_at_120("hello world", None), 13),
        ("p", true) | ("Enter", false) => return None,
        ("Backspace", true) => (draft_at_120("hello", None), 8),
        ("Enter", true) => {
            let rows = vec![
                (34, ending_at(EDITOR_HINT, 118)),
                (35, rule(SIZE.0)),
                (36, format!("{PROMPT}hello world")),
                (37, String::new()),
                (38, rule(SIZE.0)),
            ];
            (rows, 2)
        }
        ("Backspace", false) => (draft_at_120("hello worl", hint), 12),
        ("Esc", _) => (draft_at_120("", None), 2),
        ("Left", _) => (draft_at_120("hello world", hint), 12),
        (".", _) => (draft_at_120("hello world.", hint), 14),
        (other, false) => (draft_at_120(&format!("hello world{other}"), hint), 14),
        (other, true) => panic!("{other} joined"),
    };
    Some(frame)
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
        // A pair written without a gap is read as one key, one written 100 ms apart as two. The
        // waits take the gap as planned: a harness that stalls between the two writes of a pair
        // without one fails the wait.
        let joined = *gap == 0;
        let hello = format!("hello-{name}");
        steps.extend(drawn_rows(
            text(&hello, "hello world"),
            &[(37, format!("{PROMPT}hello world"))],
            SIZE.1,
        ));
        let label = format!("pair-{name}");
        let pair = keys_apart(&label, &["Esc", key], *gap);
        match pair_frame(key, joined) {
            // The Esc hint lasts 800 ms from the Esc, so no quiet wait may spend that time: the
            // snapshot is taken as soon as the rows and the new cursor cell are drawn and the
            // cell that held the cursor before the pair is not.
            Some((rows, cursor)) if rows.contains(&(35, ending_at(ESC_HINT, 118))) => {
                steps.extend([
                    acting(pair),
                    quick(wait_for_rows(&format!("{label} rows"), &rows, SIZE.1)),
                    quick(wait_for_inverse(&format!("{label} cursor"), 37, cursor)),
                    quick(wait_for_not_inverse(&label, 37, 13)),
                ]);
            }
            Some((rows, cursor)) => {
                let shown = format!("{label} rows");
                steps.extend([
                    acting(pair),
                    wait_for_rows(&shown, &rows, SIZE.1),
                    wait_for_inverse(&label, 37, cursor),
                ]);
            }
            None if *key == "p" && joined => {
                steps.extend([acting(pair), wait_for(&label, "Select model")]);
            }
            // Submitting waits for M2: only the Esc hint of this frame is compared. Enter is
            // drawn when the cursor is back at the empty draft's start.
            None => steps.extend([
                acting(pair),
                quick(wait_for_inverse(&format!("{label} cursor"), 37, 2)),
                quick(wait_for(&label, ESC_HINT)),
            ]),
        }
        let esc = keys(&format!("esc-{name}"), &["Esc"]);
        match (*key, joined) {
            // Esc closes the picker.
            ("p", true) => steps.extend([
                acting(esc),
                wait_gone(&format!("esc-{name}"), "Select model"),
            ]),
            // A first Esc on the draft draws the hint.
            ("b" | "f" | "d" | "Backspace" | "Enter", true) => {
                steps.extend([acting(esc), wait_for(&format!("esc-{name}"), ESC_HINT)])
            }
            // Stays on quiet output, and nothing compares it: after an Esc pair the draft is
            // empty and Esc draws nothing; after a hint, what Esc draws depends on whether the
            // hint's window is still open.
            _ => steps.push(esc),
        }
        let clear = format!("clear-{name}");
        steps.extend([
            quick(keys(&format!("{clear} input"), &["Ctrl+C"])),
            wait_for(&clear, CTRL_C_HINT),
            // The exit window of that Ctrl+C runs out before the next trial.
            sleep(&format!("window-{name}"), 1200),
        ]);
    }
    steps.extend(exit_steps());
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    mock.finish();
    for (name, key, _) in &trials {
        let label = format!("pair-{name}");
        let gap = gap_of(&capture, &format!("{label} input"));
        let joined = match gap {
            g if g <= 44 => true,
            g if g >= 57 => false,
            _ => continue,
        };
        let context = format!("Esc and {key} {gap} ms apart");
        let screen = capture.screen(&label);
        match (*key, joined) {
            ("p", true) => {
                let reset = capture.screen(&format!("clear-{name}"));
                assert_rows(reset, &[(37, PROMPT.to_owned())], &context);
                assert_drawn_cursor(reset, 37, 2, &context);
                common::shell::assert_meta_p_picker(screen, &rule(SIZE.0), &context);
                continue;
            }
            ("Enter", false) => {
                // Escape, then Enter on a draft that is not a command: submitting waits for M2.
                assert_rows(screen, &[(35, ending_at(ESC_HINT, 118))], &context);
                continue;
            }
            _ => {}
        }
        let (rows, cursor) =
            pair_frame(key, joined).unwrap_or_else(|| panic!("{context}: no frame"));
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
    let mut steps = vec![composer()];
    steps.extend(plan.iter().map(|(_, step, _, _)| step.clone()));
    steps.extend([
        wait_for("window", DEFAULT_FOOTER),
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
        assert_eq!(
            row(capture.screen(label), 39),
            DEFAULT_FOOTER,
            "{label}: footer"
        );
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
    steps.push(wait_for("window", DEFAULT_FOOTER));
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
    let mut steps = vec![composer()];
    for (case, moves, key) in cases {
        steps.extend([
            text(&format!("{case}-ab"), "ab"),
            paste(&format!("{case}-paste"), &five_lines()),
            text(&format!("{case}-cd"), "cd"),
            keys(&format!("{case}-move"), moves),
            keys(&format!("{case}-key"), &[key]),
            // edges: the first edit still holds at the one-second snapshot.
            sleep(&format!("{case}-later"), 1000),
            keys(&format!("{case}-again"), &[key]),
        ]);
        steps.extend(clear_draft(
            &format!("{case}-clear"),
            &format!("{case}-window"),
        ));
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    let footer = |text: &str| match text.starts_with("  ⏵⏵") {
        true => DRAFT_FOOTER.to_owned(),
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
    let mut steps = vec![composer()];
    for (case, keys_of) in &cases {
        steps.extend([
            text(&format!("{case}-ab"), "ab "),
            paste(&format!("{case}-paste"), &five_lines()),
        ]);
        steps.extend(keys_of.iter().cloned());
        steps.extend([
            // hintEndings: the hint must not return at 1 s or 3 s.
            sleep(&format!("{case}-1s"), 1000),
            sleep(&format!("{case}-3s"), 2000),
        ]);
        steps.extend(clear_draft(
            &format!("{case}-clear"),
            &format!("{case}-window"),
        ));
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
        let footer = if kept == PROMPT {
            DEFAULT_FOOTER
        } else {
            DRAFT_FOOTER
        };
        for label in ["key", "1s", "3s"] {
            let context = format!("{case}: {label}");
            let screen = capture.screen(&format!("{case}-{label}"));
            assert_rows(
                screen,
                &[(35, String::new()), (37, kept.clone()), (39, footer.into())],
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
            quick(text("one", "draft one")),
            wait_for("pause", "draft one"),
            quick(keys("esc-1", &["Esc"])),
            // escwin-cc and escwin-new put Ctrl+C 200 ms into the Esc window.
            sleep("hint", 200),
            quick(keys("ctrl-c", &["Ctrl+C"])),
        ];
        let mut labels = vec!["hint".to_owned(), "ctrl-c".to_owned()];
        if new_draft {
            labels.push("gap".into());
        }
        if new_draft {
            steps.extend([
                // escwin-new gaps from Ctrl+C to typing and from typing to Esc.
                sleep("gap", 120),
                quick(text("two", "two")),
                sleep("typed", 100),
                quick(keys("esc-2", &["Esc"])),
            ]);
            labels.push("typed".into());
        }
        // Sample the two overlapping 800 ms windows at the recorded cadence.
        for at in 0..12 {
            let label = format!("t{at}");
            steps.push(sleep(&label, 100));
            labels.push(label);
        }
        if new_draft {
            steps.push(quick(keys("esc-3", &["Esc"])));
            // The output check below covers 700 ms after the third Esc.
            steps.push(sleep("quiet", 700));
        }
        // Both recordings leave 1.5 s without input before the exit pair.
        steps.push(sleep("rest", 1500));
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let context = format!("Esc window after Ctrl+C, new draft {new_draft}");
        let mut expected = vec![[hint.clone(), draft("draft one"), DRAFT_FOOTER.into()]];
        expected.push([hint.clone(), draft(""), CTRL_C_HINT.into()]);
        if new_draft {
            expected.push([hint.clone(), draft("two"), CTRL_C_HINT.into()]);
            expected.push([String::new(), draft(""), CTRL_C_HINT.into()]);
        } else {
            expected.push([String::new(), draft(""), CTRL_C_HINT.into()]);
        }
        expected.push([String::new(), draft(""), DEFAULT_FOOTER.into()]);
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
            text("a", "a"),
            quick(keys("ctrl-j", &["Ctrl+J"])),
            wait_for("hint", &format!("ctrl+g to edit in {name}")),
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

/// paste-threshold-short-screens.json at 12 to 8 rows: the threshold, the numbering, and the
/// frame without its footer row at 9 and 8 rows and when the inserted lines fill the screen.
fn paste_threshold_on_short_screens() {
    let pastes = [
        "one line paste",
        "line one\nline two",
        "line one\nline two\nline three",
        "line one\nline two\nline three\nline four",
    ];
    for rows in [12_usize, 11, 10, 9, 8] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        // Below 9 rows the header's first row is scrolled away.
        let inline = 2.min(rows.saturating_sub(10));
        let mut steps = vec![wait_for("composer", "❯")];
        for (index, text) in pastes.iter().enumerate() {
            // The previous clear leaves neither the inline text nor a placeholder.
            let shown = if index <= inline {
                text.lines().next_back().unwrap()
            } else {
                "[Pasted text #"
            };
            steps.push(quick(paste(&format!("send-{index}"), text)));
            steps.push(wait_for(&format!("paste-{index}"), shown));
            let clear = format!("clear-{index}");
            let window = format!("window-{index}");
            steps.push(quick(keys(&format!("ctrl-c-{index}"), &["Ctrl+C"])));
            if rows >= 10 {
                steps.push(wait_for(&clear, CTRL_C_HINT));
                steps.push(wait_gone(&window, CTRL_C_HINT));
            } else {
                steps.push(wait_gone(&clear, shown));
                // No footer to signal the end of the 800 ms exit window.
                steps.push(sleep(&window, 1200));
            }
        }
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (120, rows), &steps);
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
                    (draft, DRAFT_FOOTER.into())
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
            // No footer row is drawn at 9 and 8 rows, nor when the inserted lines fill the
            // screen: three at 12 rows and two at 11. The frame then ends with the lower rule on
            // the last row (screens.layout and screens.inline).
            let footer_row = rows >= 10 && !matches!((rows, draft.len()), (12, 3) | (11, 2));
            let lower = match footer_row {
                true => rows - 2,
                false => rows - 1,
            };
            let top = lower - draft.len();
            let mut expected: Vec<(usize, String)> = (top..).zip(draft.iter().cloned()).collect();
            expected.push((top - 1, rule(120)));
            expected.push((lower, rule(120)));
            let hint = match draft.len() > 1 {
                true => ending_at(EDITOR_HINT, 118),
                false => String::new(),
            };
            expected.push((top - 2, hint));
            if footer_row {
                expected.push((rows - 1, footer));
            }
            assert_rows(screen, &expected, &context);
            // The emptied draft keeps its footer row only from 10 rows up.
            let lower = match rows >= 10 {
                true => rows - 2,
                false => rows - 1,
            };
            assert_rows(
                capture.screen(&format!("clear-{index}")),
                &[(lower - 2, rule(120)), (lower, rule(120))],
                &format!("{context}, after Ctrl+C"),
            );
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
            quick(text("typed", "/tui fullscreen")),
            wait_for("pause", "/tui fullscreen"),
            keys("enter", &["Enter"]),
            // tui-noops compares the same result again two seconds after Enter's snapshot.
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

const MODEL: &str = "claude-sonnet-4-6";

/// Whether any row of `screen` holds `text`.
fn shows(screen: &Json, text: &str) -> bool {
    (0..screen["rows"].array().len()).any(|index| row(screen, index).contains(text))
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_editor_name_from_the_ide_table() {
    let fixture = common::fixture("terminal/editor-ide-name-hint-120x40.json");
    let cases: [(&str, &'static str, &str, &str); 5] = [
        ("ide-vscode", "VISUAL", "vscode", "VS Code"),
        ("ide-intellij", "EDITOR", "intellij", "IntelliJ IDEA"),
        (
            "ide-androidstudio",
            "VISUAL",
            "androidstudio",
            "Android Studio",
        ),
        ("ide-case", "VISUAL", "IntelliJ", "Intellij"),
        ("ide-args", "VISUAL", "pycharm --wait", "Pycharm"),
    ];
    for (case, variable, value, name) in cases {
        let measured = fixture["cases"]
            .array()
            .iter()
            .find(|measured| measured["name"].str() == case)
            .unwrap();
        assert_eq!(measured["env"][variable].str(), value, "{case}");
        let hint = format!("ctrl+g to edit in {name}");
        assert_eq!(measured["hint"].str(), hint, "{case}");
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            text("a", "a"),
            quick(keys("ctrl-j", &["Ctrl+J"])),
            wait_for("hint", &hint),
            quick(keys("clear", &["Ctrl+C"])),
            wait_gone("cleared", "ctrl+g"),
        ];
        steps.extend(exit_steps());
        let extra = [(variable, value.to_owned())];
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let screen = capture.screen("hint");
        let rows = [
            (34, ending_at(&hint, 118)),
            (36, format!("{PROMPT}a")),
            (37, String::new()),
        ];
        assert_rows(screen, &rows, case);
        assert_drawn_cursor(screen, 37, 2, case);
        assert!(!shows(capture.screen("cleared"), "ctrl+g"), "{case}");
        assert_eq!(capture.exit_code(), 0, "{case}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn editor_names_are_trimmed_and_every_ide_key_is_named() {
    // editor-name-trim-and-ide-keys-120x40.json: VISUAL and EDITOR trimmed as JavaScript trims
    // (U+FEFF and U+00A0 go, U+0085 stays and takes no cell), a blank one unset, and the IDE
    // table's other fifteen keys. Each case's hint row is compared by its text and cells.
    let fixture = common::fixture("terminal/editor-name-trim-and-ide-keys-120x40.json");
    let cases = fixture["cases"]
        .array()
        .iter()
        .chain(fixture["ideKeys"].array());
    for case in cases {
        let extra: Vec<(&'static str, String)> = ["VISUAL", "EDITOR"]
            .into_iter()
            .filter_map(|name| Some((name, case["env"].get(name)?.str().to_owned())))
            .collect();
        let context = format!("{extra:?}");
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            text("a", "a"),
            quick(keys("ctrl-j", &["Ctrl+J"])),
            wait_for("hint", case["hint"].str()),
            quick(keys("clear", &["Ctrl+C"])),
            wait_gone("cleared", "ctrl+g"),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let screen = capture.screen("hint");
        let cells = case["cells"].array();
        let (first, last) = (cells[0].integer() as usize, cells[1].integer() as usize);
        let hint = case["hint"].str();
        assert_eq!(
            first + hint.chars().count() - 1,
            last,
            "{context}: the fixture"
        );
        let rows = [
            (34, format!("{}{hint}", " ".repeat(first))),
            (36, format!("{PROMPT}a")),
            (37, String::new()),
        ];
        assert_rows(screen, &rows, &context);
        assert_drawn_cursor(screen, 37, 2, &context);
        assert!(!shows(capture.screen("cleared"), "ctrl+g"), "{context}");
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

/// A fixture row with its '{N × ─}' runs written out.
fn rule_runs(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find(" × ─}") else {
            break;
        };
        let count: usize = rest[start + 1..start + end].parse().unwrap();
        out.push_str(&rest[..start]);
        out.push_str(&rule(count));
        rest = &rest[start + end + " × ─}".len()..];
    }
    out.push_str(rest);
    out
}

/// The wide cells of `screen` on `row`, as [column, text].
fn row_wide_cells(screen: &Json, row: usize) -> Vec<(usize, String)> {
    screen["wideCells"]
        .array()
        .iter()
        .filter(|cell| cell[0].integer() as usize == row)
        .map(|cell| (cell[1].integer() as usize, cell[2].str().to_owned()))
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_editor_hint_names_an_editor_of_grapheme_clusters() {
    // editor-hint-graphemes-120x40.json: VISUAL holding a ZWJ emoji, a skin-tone modifier, a
    // flag and a Han name. Each case's hint row, the rows under it and the drawn cursor after
    // Ctrl+J, and the frame after Ctrl+C clears the draft.
    let fixture = common::fixture("terminal/editor-hint-graphemes-120x40.json");
    let expected = &fixture["expected"];
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 4, "the fixture");
    for case in cases {
        let name = case["name"].str();
        let visual = case["env"]["VISUAL"].str().to_owned();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            sleep("start", 1500),
            text("draft", "EDITOR_DRAFT"),
            sleep("typed", 300),
            keys("ctrl-j", &["Ctrl+J"]),
            wait_for("editor-hint", "ctrl+g to edit in"),
            keys("ctrl-c", &["Ctrl+C"]),
            // The exit hint holds the footer's row for EXIT_WINDOW, 800 ms
            // (apps/cli/src/adapters/input/tui/composer/types.rs). The frame compared is the one
            // after it: the footer of an empty draft, which ends in the shortcuts hint.
            wait_for("editor-clear", "? for shortcuts"),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &[("VISUAL", visual)]);
        let screen = capture.screen("editor-hint");
        let first = case["cells"][0].integer() as usize;
        let mut rows = vec![(34, format!("{}{}", " ".repeat(first), case["hint"].str()))];
        let Json::Object(below) = case.get("rows").unwrap_or(&expected["rows"]) else {
            panic!("{name}: rows")
        };
        rows.extend(
            below
                .iter()
                .map(|(row, text)| (row.parse().unwrap(), rule_runs(text.str()))),
        );
        if case.get("rows").is_none() {
            rows.push((35, rule(120)));
        }
        assert_rows(screen, &rows, name);
        let wide: Vec<(usize, String)> = case["wideCells"]
            .array()
            .iter()
            .map(|cell| (cell[1].integer() as usize, cell[2].str().to_owned()))
            .collect();
        assert_eq!(row_wide_cells(screen, 34), wide, "{name}: wide cells");
        let styles = |member: &str| -> Vec<(usize, usize)> {
            case[member]
                .array()
                .iter()
                .map(|run| (run[0].integer() as usize, run[1].integer() as usize))
                .collect()
        };
        assert_eq!(
            inverse_cells(screen),
            styles("styles"),
            "{name}: drawn cursor"
        );
        let clear = capture.screen("editor-clear");
        let cleared = rule_runs(expected["editorClear"]["rows"]["37"].str());
        assert_rows(
            clear,
            &[
                (34, String::new()),
                (36, rule(120)),
                (37, cleared),
                (38, rule(120)),
                (39, DEFAULT_FOOTER.into()),
            ],
            &format!("{name}: editor-clear"),
        );
        assert_eq!(
            inverse_cells(clear),
            styles("clearStyles"),
            "{name}: editor-clear drawn cursor"
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_ctrl_c_hint_wraps_at_narrow_widths() {
    let fixture = common::fixture("terminal/ctrl-c-hint-narrow-widths.json");
    let groups = fixture["expected"]["rowsByWidth"].array();
    for columns in [20, 21, 22, 24, 25, 29, 30, 60] {
        let group = groups
            .iter()
            .find(|group| {
                let (low, high) = group["columns"].str().split_once('-').unwrap();
                let (low, high): (usize, usize) = (low.parse().unwrap(), high.parse().unwrap());
                (low..=high).contains(&columns)
            })
            .unwrap();
        let hint = group["rows"].strings();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            wait_for("idle", &clipped(DEFAULT_FOOTER, columns)),
            quick(keys("ctrl-c", &["Ctrl+C"])),
            // ctrl-c-hint-narrow-widths samples inside and beyond the 800 ms window.
            sleep("hint", 200),
            sleep("after", 1100),
        ];
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (columns, 24), &steps);
        // The frame's rows end at the last row: the rules at 20 and 22 with a one-row footer,
        // one row higher with a two-row hint.
        let frame = |footer: &[String]| -> Vec<(usize, String)> {
            let lower = 23 - footer.len();
            let mut rows = vec![
                (lower - 2, rule(columns)),
                (lower - 1, PROMPT.to_owned()),
                (lower, rule(columns)),
            ];
            rows.extend((lower + 1..).zip(footer.iter().cloned()));
            rows
        };
        let context = format!("{columns} columns");
        assert_rows(capture.screen("hint"), &frame(&hint), &context);
        for label in ["idle", "after"] {
            let screen = capture.screen(label);
            assert_rows(
                screen,
                &frame(&[clipped(DEFAULT_FOOTER, columns)]),
                &format!("{context}: {label}"),
            );
        }
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

/// The lines 'line 01' to 'line {count}' of a tall draft as the frame shows them from
/// `first`, one per row.
fn tall_rows(first: usize, last: usize) -> Vec<String> {
    (first..=last)
        .map(|n| match n {
            1 => format!("{PROMPT}line 01"),
            n => format!("  line {n:02}"),
        })
        .collect()
}

/// A rule row that starts with '─── {label} ', as tall-draft-footer.json spells it.
fn labelled_rule(columns: usize, label: &str) -> String {
    format!("─── {label} {}", rule(columns - 5 - label.chars().count()))
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_tall_draft_keeps_the_footer_row() {
    // tall-draft-footer.json, and the comparator stepping through a capped draft (evidence
    // 4b61f604-8c52-4460-972d-5a369d63eb93, tall-mid-80x24): the area shows the cursor's line
    // as near its middle as the draft allows.
    let fixture = common::fixture("terminal/tall-draft-footer.json");
    assert!(fixture["expected"]["visibleDraftRows"]
        .str()
        .contains("rows / 2 − 5"));
    for (columns, rows, lines) in [(80, 24, 12), (120, 40, 20)] {
        let area = rows / 2 - 5;
        let lower = rows - 2;
        // (label, lines in the draft, the cursor's line): the area starts so that the cursor's
        // line is as near its middle as the draft allows.
        let mut plan: Vec<(String, usize, usize)> =
            (1..=lines).map(|n| (format!("line{n:02}"), n, n)).collect();
        plan.push(("top".into(), lines, 1));
        plan.extend((1..=4).map(|n| (format!("down-{n}"), lines, 1 + n)));
        // The rows and the drawn cursor's row of each, with the keys that lead there.
        let mut frames = Vec::new();
        for (label, count, line) in plan {
            let first = (line - 1)
                .saturating_sub(area / 2)
                .min(count.saturating_sub(area))
                + 1;
            let last = (first + area - 1).min(count);
            let above = (first > 1).then(|| format!("↑ {} more", first - 1));
            let below = (last < count).then(|| format!("↓ {} more", count - last));
            let shown = tall_rows(first, last);
            let upper = lower - shown.len() - 1;
            let mut expected = vec![
                (
                    upper,
                    above.map_or_else(|| rule(columns), |a| labelled_rule(columns, &a)),
                ),
                (
                    lower,
                    below.map_or_else(|| rule(columns), |b| labelled_rule(columns, &b)),
                ),
                (rows - 1, DRAFT_FOOTER.into()),
            ];
            expected.extend((upper + 1..).zip(shown));
            let step = match label.strip_prefix("line") {
                Some(n) => text(&label, &format!("line {n}")),
                None if label == "top" => keys_apart("top", &vec!["Up"; lines - 1], 60),
                None => keys(&label, &["Down"]),
            };
            frames.push((label, step, expected, upper + 1 + line - first));
        }
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![composer(), sleep("idle", 2500)];
        let mut before = None;
        for (label, step, expected, cursor) in &frames {
            if label.starts_with("line") && label != "line01" {
                steps.push(keys(&format!("nl-{label}"), &["Ctrl+J"]));
            }
            // The frame is drawn once its rows are, the footer's last word is gone and only the
            // cursor's new cell is inverse.
            let part = |what: &str| format!("{label}-{what}");
            steps.push(acting(step.clone()));
            steps.push(quick(wait_gone(&part("footer"), "shortcuts")));
            steps.push(quick(wait_for_inverse(&part("cursor"), *cursor, 9)));
            // The Ups go through the line below the first.
            let left = if label == "top" {
                Some(*cursor + 1)
            } else {
                before
            };
            if let Some(old) = left.filter(|old| old != cursor) {
                steps.push(quick(wait_for_not_inverse(&part("left"), old, 9)));
            }
            steps.push(wait_for_rows(label, expected, rows));
            before = Some(*cursor);
        }
        let cleared = frame_rows(columns, rows, PROMPT);
        steps.extend(clear_draft("clear", "hint-gone"));
        steps.push(wait_for_rows("cleared", &cleared, rows));
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (columns, rows), &steps);
        for (label, _, expected, cursor) in &frames {
            let context = format!("{columns}x{rows}: {label}");
            let screen = capture.screen(label);
            assert_rows(screen, expected, &context);
            assert_drawn_cursor(screen, *cursor, 9, &context);
        }
        assert_rows(
            capture.screen("cleared"),
            &cleared,
            &format!("{columns}x{rows}"),
        );
        assert_eq!(capture.exit_code(), 0);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_tall_draft_scrolls_around_its_middle_row() {
    // tall-draft-middle-row.json at both sizes: Up from the last line, then Down as often, each
    // key followed by a snapshot. The row above the upper rule changes on a timer and
    // is not compared.
    let fixture = common::fixture("terminal/tall-draft-middle-row.json");
    for (columns, rows, lines, key) in [(80, 24, 12, "steps80x24"), (120, 40, 20, "steps120x40")] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![composer()];
        for n in 1..=lines {
            steps.push(quick(text(&format!("line{n:02}"), &format!("line {n:02}"))));
            if n < lines {
                steps.push(quick(keys(&format!("nl{n:02}"), &["Ctrl+J"])));
            }
        }
        steps.push(wait_for("typed", &format!("line {lines:02}")));
        let measured = fixture["expected"][key].array();
        for pair in measured.windows(2) {
            let label = pair[1]["at"].str();
            let up = label.starts_with("up");
            let key = if up { "Up" } else { "Down" };
            steps.push(quick(keys(&format!("{label}-key"), &[key])));
            let shown = pair[1]["shown"].str();
            if shown == pair[0]["shown"].str() {
                // Only the inverse cursor moves. Keep the recorded key spacing, then wait for
                // the cursor's new cell.
                let cursor = pair[1]["cursor"].array();
                let (row, cell) = (cursor[0].integer(), cursor[1].integer());
                steps.push(sleep(&format!("{label}-spacing"), 200));
                steps.push(wait_for_inverse(label, row as usize, cell as usize));
            } else {
                let (first, last) = shown.split_once('–').unwrap();
                let entering = if up { first } else { last };
                steps.push(wait_for(label, &format!("line {entering}")));
            }
        }
        steps.extend(clear_draft("clear", "cleared"));
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (columns, rows), &steps);
        let lower = rows - 2;
        let upper = lower - (rows / 2 - 5) - 1;
        let ruled = |label: &str| match label {
            "plain" => rule(columns),
            head => format!("{head}{}", rule(columns - head.chars().count())),
        };
        assert_eq!(measured.len(), 2 * lines - 1, "{key}");
        for step in measured {
            let label = step["at"].str();
            let context = format!("{columns}x{rows}: {label}");
            let (first, last) = step["shown"].str().split_once('–').unwrap();
            let (first, last): (usize, usize) = (first.parse().unwrap(), last.parse().unwrap());
            let mut expected = vec![
                (upper, ruled(step["upperRule"].str())),
                (lower, ruled(step["lowerRule"].str())),
                (rows - 1, DRAFT_FOOTER.into()),
            ];
            expected.extend((upper + 1..).zip(tall_rows(first, last)));
            assert_eq!(expected.len(), lower - upper + 2, "{context}");
            let screen = capture.screen(label);
            assert_rows(screen, &expected, &context);
            let cursor = step["cursor"].array();
            let (row, cell) = (cursor[0].integer(), cursor[1].integer());
            assert_drawn_cursor(screen, row as usize, cell as usize, &context);
        }
        assert_rows(
            capture.screen("cleared"),
            &frame_rows(columns, rows, PROMPT),
            &format!("{columns}x{rows}: cleared"),
        );
        assert_drawn_cursor(capture.screen("cleared"), rows - 3, 2, "cleared");
        assert_eq!(capture.exit_code(), 0);
    }
}

/// The pastes P, Q and R of second-paste-expand-120x40.json, with LF breaks (the harness sends
/// CR).
fn lines_of(prefix: &str, count: usize) -> String {
    ["one", "two", "three", "four", "five"][..count]
        .iter()
        .map(|n| format!("{prefix} {n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows of a fixture's `{"row": "text"}` object, with the prompt's U+00A0 and the comparator's
/// auto-mode label replaced by the default mode's label for a nonempty draft.
fn measured_rows(rows: &Json) -> Vec<(usize, String)> {
    common::shell::fixture_rows(rows, SIZE.0, "")
        .into_iter()
        .map(|(index, text)| match text.starts_with("  ⏵⏵") {
            true => (index, DRAFT_FOOTER.into()),
            false => (index, text.replacen("❯ ", PROMPT, 1)),
        })
        .collect()
}

/// The drawn cursor of a fixture step's "row R, cell C".
fn measured_cursor(step: &Json) -> Option<(usize, usize)> {
    let text = step.get("cursor")?.str();
    let (r, c) = text.strip_prefix("row ")?.split_once(", cell ")?;
    let c: String = c.chars().take_while(char::is_ascii_digit).collect();
    Some((r.parse().ok()?, c.parse().ok()?))
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_second_paste_expands_the_last_placeholder() {
    // second-paste-expand-120x40.json. Submitting the draft (ph2-same's Enter) waits for M2
    // (ADR 0007).
    let fixture = common::fixture("terminal/second-paste-expand-120x40.json");
    let (p, q, r) = (
        lines_of("pasted", 5),
        lines_of("other", 5),
        lines_of("third", 4),
    );
    let pasted = |label: &str, text: &str, shown: &str| {
        [
            quick(paste(label, text)),
            wait_for(&format!("{label}-w"), shown),
        ]
    };
    let cases: [(&str, Vec<Step>, Vec<&str>); 3] = [
        (
            // ph2-same spaces the repeat pastes by 700, 1000, 500 and 500 ms.
            // Both 9 s snapshots check expiry of the 8 s placeholder hint.
            "ph2-same",
            [
                vec![text("ab", "ab ")],
                pasted("p", &p, "[Pasted text #1").to_vec(),
                vec![sleep("p-gap", 700)],
                pasted("p-again", &p, "pasted five").to_vec(),
                vec![sleep("p-again-1s", 1000)],
                pasted("q", &q, "[Pasted text #2").to_vec(),
                vec![sleep("q-gap", 500)],
                pasted("q-again", &q, "other five").to_vec(),
                vec![sleep("q-again-gap", 500)],
                pasted("r", &r, "[Pasted text #3").to_vec(),
                vec![sleep("r-9s", 9000)],
            ]
            .concat(),
            vec!["p-w", "p-again-w", "q-w", "q-again-w", "r-w", "r-9s"],
        ),
        (
            "ph2-diff",
            [
                vec![text("ab", "ab ")],
                pasted("p", &p, "[Pasted text #1").to_vec(),
                pasted("q", &q, "[Pasted text #2").to_vec(),
                pasted("p-again", &p, "[Pasted text #3").to_vec(),
                pasted("p-again-2", &p, "pasted five").to_vec(),
                pasted("q-again", &q, "[Pasted text #4").to_vec(),
            ]
            .concat(),
            vec!["p-w", "q-w", "p-again-w", "p-again-2-w", "q-again-w"],
        ),
        (
            "ph2-late",
            [
                vec![text("ab", "ab ")],
                pasted("p", &p, "[Pasted text #1").to_vec(),
                vec![sleep("p-9s", 9000)],
                pasted("p-again", &p, "pasted five").to_vec(),
                vec![text("x", " x")],
                pasted("q", &q, "[Pasted text #2").to_vec(),
                vec![quick(text("y", " y")), wait_for("typed", "] y")],
                pasted("q-again", &q, "other five").to_vec(),
            ]
            .concat(),
            vec!["p-9s", "p-again-w", "typed", "q-again-w"],
        ),
    ];
    for (case, case_steps, labels) in cases {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![composer()];
        steps.extend(case_steps);
        steps.extend(clear_draft("clear", "cleared"));
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, SIZE, &steps);
        let measured: Vec<&Json> = fixture["expected"][case]
            .array()
            .iter()
            .filter(|step| step.get("rows").is_some())
            .collect();
        assert_eq!(measured.len(), labels.len(), "{case}");
        for (step, label) in measured.into_iter().zip(labels) {
            let context = format!("{case}: {label} ({})", step["at"].str());
            let screen = capture.screen(label);
            assert_rows(screen, &measured_rows(&step["rows"]), &context);
            if let Some((r, c)) = measured_cursor(step) {
                assert_drawn_cursor(screen, r, c, &context);
            }
        }
        assert_eq!(capture.exit_code(), 0, "{case}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_on_a_typed_draft_after_an_armed_exit() {
    // esc-after-armed-exit-120x40.json. The effort notice on row 35 is omitted.
    // The recorded 800 ms windows, with room for a busy machine.
    const WINDOW: std::ops::RangeInclusive<i64> = 750..=1400;
    let fixture = common::fixture("terminal/esc-after-armed-exit-120x40.json");
    assert!(fixture["expected"]["escOnTypedDraft"]
        .str()
        .contains("both windows run at once"));
    let esc_hint = ending_at(ESC_HINT, 118);
    let draft = |text: &str| format!("{PROMPT}{text}");
    for (tag, arm) in [("cd", "Ctrl+D"), ("cc", "Ctrl+C")] {
        let exit_hint = format!("  Press {} again to exit", arm.replace('+', "-"));
        for second in ["esc2", "again", "noesc", "none"] {
            let case = format!("escarm-{tag}-{second}");
            let probe = Probe::new();
            let workspace = probe.dir("ws");
            probe.seed_profile(&[&workspace]);
            // Each frame is read as soon as it is drawn, so that typing, Esc and the second
            // key come inside the 800 ms exit window.
            let mut steps = vec![
                composer(),
                quick(keys("arm", &[arm])),
                quick(wait_for("armed", &exit_hint)),
                quick(text("typed", "abc")),
                quick(wait_for("typed-w", &draft("abc"))),
            ];
            let mut labels = vec!["armed", "typed-w"];
            if second != "noesc" {
                steps.push(quick(keys("esc", &["Esc"])));
                steps.push(quick(wait_for("escaped", &esc_hint)));
                labels.push("escaped");
            }
            match second {
                "esc2" => steps.push(quick(keys("second", &["Esc"]))),
                "again" | "noesc" => steps.push(quick(keys("second", &[arm]))),
                _ => {}
            }
            let exits = tag == "cc" && matches!(second, "again" | "noesc");
            if exits {
                steps.push(wait_exit("exit"));
            } else {
                if second == "esc2" {
                    steps.push(quick(wait_gone("cleared-draft", &esc_hint)));
                    labels.push("cleared-draft");
                }
                // The exit window closes first, then the Esc window where no Esc ended it.
                steps.push(quick(wait_gone("exit-gone", &exit_hint)));
                labels.push("exit-gone");
                if matches!(second, "again" | "none") {
                    steps.push(quick(wait_gone("esc-gone", &esc_hint)));
                    labels.push("esc-gone");
                }
                // Nothing else changes in one more exit window.
                steps.push(sleep("settled", 800));
                labels.push("settled");
                steps.extend(clear_draft("clear", "window"));
                steps.extend(exit_steps());
            }
            let capture = probe.launch(&workspace, SIZE, &steps);
            let state = |notice: &str, text: &str, footer: &str| {
                [notice.to_owned(), draft(text), footer.to_owned()]
            };
            let armed = state("", "", &exit_hint);
            let typed = state("", "abc", &exit_hint);
            let both = state(&esc_hint, "abc", &exit_hint);
            let expected: Vec<[String; 3]> = match second {
                "esc2" => vec![
                    armed,
                    typed,
                    both,
                    state("", "", &exit_hint),
                    state("", "", DEFAULT_FOOTER),
                ],
                "again" | "none" if !exits => vec![
                    armed,
                    typed,
                    both,
                    state(&esc_hint, "abc", DRAFT_FOOTER),
                    state("", "abc", DRAFT_FOOTER),
                ],
                "noesc" if !exits => vec![armed, typed, state("", "abc", DRAFT_FOOTER)],
                "again" => vec![armed, typed, both],
                _ => vec![armed, typed],
            };
            let labels: Vec<String> = labels.iter().map(|label| (*label).to_owned()).collect();
            assert_eq!(states(&capture, &labels), expected, "{case}");
            // Each window runs from its key to the last output of the frame that ends its hint.
            let lasted = |key: &str, gone: &str| {
                let seen = capture.snapshot_time(gone);
                let drawn = capture
                    .output_times()
                    .into_iter()
                    .take_while(|at| *at <= seen);
                drawn.last().unwrap() - capture.input_times(key)[0]
            };
            if !exits {
                let exit = lasted("arm", "exit-gone");
                assert!(
                    WINDOW.contains(&exit),
                    "{case}: the exit hint lasted {exit} ms"
                );
                if matches!(second, "again" | "none") {
                    let esc = lasted("esc", "esc-gone");
                    assert!(
                        WINDOW.contains(&esc),
                        "{case}: the Esc hint lasted {esc} ms"
                    );
                }
            }
            if second == "esc2" {
                let kept: Vec<String> = probe
                    .history()
                    .iter()
                    .map(|record| record["display"].str().to_owned())
                    .collect();
                assert_eq!(kept, ["abc"], "{case}: history");
            }
            assert_eq!(capture.exit_code(), 0, "{case}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_launch_survives_a_harness_stall_between_its_last_two_keys() {
    // Wave 8's one timeout of esc_on_a_typed_draft_after_an_armed_exit: one of its runs did not
    // exit within 15 s of its last Ctrl+C pair. A harness that wrote its pair 932 ms apart got the
    // same (evidence 23c1c301-3413-49af-9558-f92eb274c377, escarm-cc-esc2 r01): a second press
    // after the 800 ms window arms it again (exit-paths.json). The stall is simulated here by
    // writing the pair 900 ms apart; the launch still ends by itself, exit code 0, and the
    // screen is restored.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![composer(), sleep("idle", 1500)];
    steps.extend(exit_steps_apart(900));
    let capture = probe.launch(&workspace, SIZE, &steps);
    let times = capture.input_times("ctrl-c-twice");
    assert!(times[times.len() - 1] - times[0] >= 900, "{times:?}");
    assert!(!capture.waited("exit-first"), "the stalled pair exited");
    assert_clean_exit(&capture, "after the stalled pair");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn more_keys_after_esc_lower() {
    let keys: Vec<String> = "aceghijklmnqrsuxyz".chars().map(String::from).collect();
    assert_esc_pairs(&keys, &["a"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn more_keys_after_esc_upper() {
    let keys: Vec<String> = "ABDFPTYZ".chars().map(String::from).collect();
    assert_esc_pairs(&keys, &["B"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn more_keys_after_esc_digit_tab() {
    let mut digits: Vec<String> = ('0'..='9').map(String::from).collect();
    digits.push("Tab".into());
    assert_esc_pairs(&digits, &["5", "Tab"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn more_keys_after_esc_otw() {
    let keys: Vec<String> = "otw".chars().map(String::from).collect();
    assert_esc_pairs(&keys, &[]);
}

fn assert_esc_pairs(keys_tried: &[String], after_hold: &[&str]) {
    // esc-key-pairs-more-keys-120x40.json: within the hold nothing changes and no hint shows;
    // after it the Esc is Escape and the key acts alone. meta-t's notice in the comparator names
    // the Active Model and waits for M2 (ADR 0018).
    let fixture = common::fixture("terminal/esc-key-pairs-more-keys-120x40.json");
    assert!(fixture["expected"]["withinHold"]
        .str()
        .contains("Capitals do not act as their lowercase meta keys"));
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut trials: Vec<(String, &str, u64)> = Vec::new();
    for key in keys_tried {
        for gap in [0, 20] {
            trials.push((format!("{key}-{gap}"), key.as_str(), gap));
        }
    }
    for key in after_hold {
        trials.push((format!("{key}-100"), *key, 100));
    }
    let mut steps = vec![composer()];
    for (name, key, gap) in &trials {
        steps.extend([
            quick(text(&format!("hello-{name}"), "hello world")),
            wait_for(&format!("pre-{name}"), "hello world"),
            keys_apart(&format!("pair-{name}"), &["Esc", key], *gap),
            // withinHold: check the unchanged draft again at the recorded post gap.
            sleep(&format!("post-{name}"), 400),
            keys(&format!("esc-{name}"), &["Esc"]),
            // Reset Esc can arm or clear depending on the measured pair gap.
            sleep(&format!("esc-w-{name}"), 300),
        ]);
        steps.extend(clear_draft(
            &format!("clear-{name}"),
            &format!("window-{name}"),
        ));
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    for (name, key, _) in &trials {
        let gap = gap_of(&capture, &format!("pair-{name}"));
        let joined = match gap {
            g if g <= 44 => true,
            g if g >= 57 => false,
            _ => continue,
        };
        let context = format!("Esc and {key} {gap} ms apart");
        // The pair's own snapshot, once the output has settled after it: inside the Esc
        // window when the Esc was Escape, unless a busy shell took the keys up after its 800 ms,
        // when the hint may be over.
        let pair = format!("pair-{name}");
        let screen = capture.screen(&pair);
        let shown = capture.snapshot_time(&pair) - capture.input_times(&pair)[0];
        let hint = (shown < 700 || row(screen, 35).contains(ESC_HINT)).then_some(ESC_HINT);
        let (rows, cursor) = match (joined, *key) {
            (true, _) => (draft_at_120("hello world", None), 13),
            (false, "Tab") => (draft_at_120("hello world", hint), 13),
            (false, key) => (draft_at_120(&format!("hello world{key}"), hint), 14),
        };
        assert_rows(screen, &rows, &context);
        assert_drawn_cursor(screen, 37, cursor, &context);
        if joined {
            let later = capture.screen(&format!("post-{name}"));
            assert_rows(later, &rows, &format!("{context}, later"));
        }
    }
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn more_keys_after_esc_mid() {
    let fixture = common::fixture("terminal/esc-key-pairs-more-keys-120x40.json");
    // kp-mid: meta-d and meta-Backspace inside the draft, as Esc and the key in one write or as
    // one Alt+key.
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mid = &fixture["expected"]["kp-mid"]["rows"];
    let mut trials: Vec<(String, usize, &Json, Vec<&str>)> = Vec::new();
    for (rights, measured) in [9, 6, 11].into_iter().zip(mid.array()) {
        for (key, field) in [("d", "meta-d"), ("Backspace", "meta-Backspace")] {
            trials.push((
                format!("{rights}-{key}-esc"),
                rights,
                &measured[field],
                vec!["Esc", key],
            ));
            let alt = match key {
                "d" => "Alt+d",
                _ => "Alt+Backspace",
            };
            trials.push((
                format!("{rights}-{key}-alt"),
                rights,
                &measured[field],
                vec![alt],
            ));
        }
    }
    let mut steps = vec![composer()];
    for (name, rights, _, pair) in &trials {
        steps.extend([
            text(&format!("draft-{name}"), "hello brave new world"),
            keys(&format!("home-{name}"), &["Home"]),
            keys_apart(&format!("rights-{name}"), &vec!["Right"; *rights], 30),
            // kp-mid pre: Right moves only the drawn cursor.
            sleep(&format!("pre-{name}"), 300),
            quick(keys_apart(&format!("pair-{name}"), pair, 0)),
            wait_gone(&format!("post-{name}"), "hello brave new world"),
            keys(&format!("esc-{name}"), &["Esc"]),
            // As above, a delayed pair can have armed Esc already.
            sleep(&format!("esc-w-{name}"), 300),
        ]);
        steps.extend(clear_draft(
            &format!("clear-{name}"),
            &format!("window-{name}"),
        ));
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    for (name, _, measured, pair) in &trials {
        if pair.len() == 2 && gap_of(&capture, &format!("pair-{name}")) > 44 {
            continue;
        }
        let context = format!("kp-mid {name}");
        let screen = capture.screen(&format!("post-{name}"));
        let draft = measured["37"].str().replacen("❯ ", "", 1);
        assert_rows(screen, &draft_at_120(&draft, None), &context);
        let column = measured["drawnCursor"].integer() as usize;
        assert_drawn_cursor(screen, 37, column, &context);
    }
    assert_eq!(capture.exit_code(), 0);
}

/// Requires row `index` of `screen` to show `text` (as Ryuzi places it) or the same text moved
/// left by up to `flags` cells, as the harness shows rows written after a row with a flag
/// (emoji-sequences-draft-transcript-header-120x40.json, narrowed by the clearance). Returns
/// how far it moved.
fn assert_shifted(screen: &Json, index: usize, text: &str, flags: usize, context: &str) -> usize {
    let shown = row(screen, index).replace('\u{a0}', " ");
    let text = text.replace('\u{a0}', " ");
    let lead = |row: &str| row.len() - row.trim_start_matches(' ').len();
    assert_eq!(
        shown.trim_start_matches(' '),
        text.trim_start_matches(' ').trim_end_matches(' '),
        "{context}: row {index}"
    );
    let moved = lead(&text).checked_sub(lead(&shown));
    assert!(
        moved.is_some_and(|moved| moved <= flags),
        "{context}: row {index} starts at {} for {}",
        lead(&shown),
        lead(&text)
    );
    moved.unwrap()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn emoji_sequences_in_the_draft_transcript_and_header() {
    // emoji-sequences-draft-transcript-header-120x40.json, zwj-draft; the header cases are in
    // header_paths_are_cut_by_grapheme_and_cell. The pseudo console shows WT as the woman alone
    // in two cells, JP as its first regional indicator in one and TH as the thumb in two.
    const WT: &str = "\u{1f469}\u{200d}\u{1f4bb}";
    const JP: &str = "\u{1f1ef}\u{1f1f5}";
    const TH: &str = "\u{1f44d}\u{1f3fd}";
    let (wt, jp, th) = ("\u{1f469}", "\u{1f1ef}", "\u{1f44d}");
    let fixture = common::fixture("terminal/emoji-sequences-draft-transcript-header-120x40.json");
    assert!(fixture["expected"]["draftWrap"]["rule"]
        .str()
        .contains("after 116 cells"));
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let reply = format!(
        "a {WT} b\n\nc {JP} d\n\ne {TH} f\n\n{WT}{}",
        "z".repeat(130)
    );
    let mock = MockProvider::start(&probe.dir("mock"), &reply);
    let two = format!("{WT}{WT}");
    let wraps = [
        ("plain", ""),
        ("wt", WT),
        ("flag", JP),
        ("thumb", TH),
        ("wt2", two.as_str()),
    ];
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (tag, start) in &wraps {
        steps.extend([
            paste(
                &format!("wrap-{tag}"),
                &format!("{start}{}", "x".repeat(130)),
            ),
            sleep(&format!("wrap-{tag}-w"), 400),
            keys(&format!("wrap-{tag}-clear"), &["Ctrl+C"]),
            sleep(&format!("wrap-{tag}-window"), 1200),
        ]);
    }
    steps.extend([
        paste("paste1", &format!("a {WT} b\naa {WT} b\n{WT}{WT} b")),
        sleep("paste1-w", 400),
        keys("nl", &["Ctrl+J"]),
        paste("paste2", &format!("c {JP} d\ne {TH} f\ng {JP}{TH} h")),
        sleep("paste2-w", 400),
        text("x", "x"),
        sleep("x-w", 300),
    ]);
    for n in 1..=5 {
        steps.extend([
            keys(&format!("left{n}"), &["Left"]),
            sleep(&format!("left{n}-w"), 300),
        ]);
    }
    steps.extend([
        keys("end", &["End"]),
        sleep("end-w", 300),
        keys("nl2", &["Ctrl+J"]),
        paste("paste3", &format!("{WT}{}", "y".repeat(130))),
        sleep("paste3-w", 400),
        keys("submit", &["Enter"]),
        wait_for("reply", &"z".repeat(14)),
        sleep("reply-w", 1000),
    ]);
    steps.extend(exit_steps());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let x = |n: usize| "x".repeat(n);

    // draftWrap: the first row holds 116 cells by the comparator's count.
    let wrapped = [
        ("plain", String::new(), 116, 0),
        ("wt", wt.to_owned(), 114, 0),
        ("flag", jp.to_owned(), 114, 1),
        ("thumb", th.to_owned(), 114, 0),
        ("wt2", format!("{wt}{wt}"), 112, 0),
    ];
    for (tag, start, first, flags) in wrapped {
        let context = format!("wrap-{tag}");
        let screen = capture.screen(&format!("wrap-{tag}-w"));
        assert_eq!(
            row(screen, 36),
            format!("{PROMPT}{start}{}", x(first)),
            "{context}"
        );
        let rest = 130 - first;
        let moved = assert_shifted(screen, 37, &format!("  {}", x(rest)), flags, &context);
        assert_drawn_cursor(screen, 37, 2 + rest - moved, &context);
    }

    // draftRows: the rows of each sequence, the text after each right after its cells.
    let screen = capture.screen("paste1-w");
    let first = [
        format!("{PROMPT}a {wt} b"),
        format!("  aa {wt} b"),
        format!("  {wt}{wt} b"),
    ];
    assert_rows(
        screen,
        &[
            (35, first[0].clone()),
            (36, first[1].clone()),
            (37, first[2].clone()),
        ],
        "paste1",
    );
    assert_drawn_cursor(screen, 37, 8, "paste1");
    let screen = capture.screen("paste2-w");
    let context = "paste2";
    assert_rows(
        screen,
        &(32..).zip(first.iter().cloned()).collect::<Vec<_>>(),
        context,
    );
    assert_eq!(row(screen, 35), format!("  c {jp} d"), "{context}");
    assert_shifted(screen, 36, &format!("  e {th} f"), 1, context);
    let moved = assert_shifted(screen, 37, &format!("  g {jp}{th} h"), 1, context);
    assert_drawn_cursor(screen, 37, 9 - moved, context);
    // A row redrawn from its start shows no shift.
    let screen = capture.screen("x-w");
    assert_eq!(row(screen, 37), format!("  g {jp}{th} hx"), "after x");
    assert_drawn_cursor(screen, 37, 10, "after x");
    for (n, column) in [(1, 9), (2, 8), (3, 7), (4, 5), (5, 4)] {
        let context = format!("Left {n}");
        let screen = capture.screen(&format!("left{n}-w"));
        assert_drawn_cursor(screen, 37, column, &context);
        assert_shifted(screen, 36, &format!("  e {th} f"), 1, &context);
    }
    assert_drawn_cursor(capture.screen("end-w"), 37, 10, "End");
    let screen = capture.screen("paste3-w");
    let context = "paste3";
    let mut flags = 0;
    let rows3 = [
        first[0].clone(),
        first[1].clone(),
        first[2].clone(),
        format!("  c {jp} d"),
        format!("  e {th} f"),
        format!("  g {jp}{th} hx"),
        format!("  {wt}{}", "y".repeat(114)),
    ];
    for (index, text) in (30..).zip(rows3) {
        assert_shifted(screen, index, &text, flags, context);
        flags += usize::from(text.contains(jp));
    }
    let moved = assert_shifted(screen, 37, &format!("  {}", "y".repeat(16)), flags, context);
    // The second inverse cell at row 37, cell 0, which the capture's emulator shows for the
    // comparator too, is the harness's (narrowed).
    let cursor = inverse_cells(screen);
    assert!(
        cursor == [(37, 18 - moved)] || cursor == [(37, 0), (37, 18 - moved)],
        "{context}: drawn cursor {cursor:?}"
    );

    // transcript: the echo breaks after 117 cells and the reply after 118, every row at its
    // own column.
    let screen = capture.screen("reply-w");
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let echo = rows
        .iter()
        .position(|text| text.replace('\u{a0}', " ") == format!("❯ a {wt} b"))
        .expect("the echo");
    let transcript = [
        (0, format!("❯ a {wt} b")),
        (1, format!("  aa {wt} b")),
        (2, format!("  {wt}{wt} b")),
        (3, format!("  c {jp} d")),
        (4, format!("  e {th} f")),
        (5, format!("  g {jp}{th} hx")),
        (6, format!("  {wt}{}", "y".repeat(115))),
        (7, format!("  {}", "y".repeat(15))),
        (8, String::new()),
        (9, format!("● a {wt} b")),
        (10, String::new()),
        (11, format!("  c {jp} d")),
        (12, String::new()),
        (13, format!("  e {th} f")),
        (14, String::new()),
        (15, format!("  {wt}{}", "z".repeat(116))),
        (16, format!("  {}", "z".repeat(14))),
    ];
    for (offset, text) in transcript {
        let shown = rows[echo + offset].replace('\u{a0}', " ");
        assert_eq!(shown, text, "transcript row {}", echo + offset);
    }
    // The reply's frame leaves none of the draft's cells: below the transcript, every row above
    // the composer's upper rule is blank but the completion row, whose verb and time are not
    // compared.
    let prompt = rows
        .iter()
        .rposition(|text| text.starts_with('❯'))
        .expect("the composer");
    for (index, shown) in rows.iter().enumerate().take(prompt - 1).skip(echo + 17) {
        assert!(
            shown.trim().is_empty() || shown.starts_with('✻'),
            "row {index} below the transcript: {shown:?}"
        );
    }
    // reply-frame-blank-rows-120x40.json: the spinner row reaches the terminal as one run of
    // 120 spaces from its first cell.
    assert!(
        sends_row_whole(&capture, &["submit", "reply", "reply-w"], 34),
        "row 34 after the reply"
    );
    mock.finish();
    assert_eq!(capture.exit_code(), 0);
}

/// Whether the output recorded by the steps `labels` moves to the first cell of row `row` and
/// writes 120 spaces there, the row's whole width and no more
/// (reply-frame-blank-rows-120x40.json, replyFrame.conhostSends).
fn sends_row_whole(capture: &Capture, labels: &[&str], row: usize) -> bool {
    let raw: Vec<u8> = labels
        .iter()
        .flat_map(|label| capture.raw_of(label).to_vec())
        .collect();
    let mut whole = format!("\x1b[{};1H", row + 1).into_bytes();
    whole.extend([b' '; 120]);
    raw.windows(whole.len() + 1)
        .any(|window| window[..whole.len()] == whole[..] && window[whole.len()] != b' ')
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_reply_frame_after_a_plain_draft_writes_its_blank_row_whole() {
    // reply-frame-blank-rows-120x40.json, plain-draft: the emoji draft's shapes with QQ for each
    // emoji, without the wrap and Left steps. The rows below the transcript are blank but the
    // completion row, and the spinner row reaches the terminal as 120 spaces, as after the emoji
    // draft.
    let fixture = common::fixture("terminal/reply-frame-blank-rows-120x40.json");
    assert!(fixture["expected"]["negativePath"]
        .str()
        .contains("the same 120 spaces from conhost on row 34"));
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let reply = format!("a QQ b\n\nc QQ d\n\ne QQ f\n\nQQ{}", "z".repeat(130));
    let mock = MockProvider::start(&probe.dir("mock"), &reply);
    let mut steps = vec![
        composer(),
        sleep("idle", 2500),
        paste("paste1", "a QQ b\naa QQ b\nQQQQ b"),
        sleep("paste1-w", 400),
        keys("nl", &["Ctrl+J"]),
        paste("paste2", "c QQ d\ne QQ f\ng QQQQ h"),
        sleep("paste2-w", 400),
        text("x", "x"),
        sleep("x-w", 300),
        keys("nl2", &["Ctrl+J"]),
        paste("paste3", &format!("QQ{}", "y".repeat(130))),
        sleep("paste3-w", 400),
        keys("submit", &["Enter"]),
        wait_for("reply", &"z".repeat(14)),
        sleep("reply-w", 1000),
    ];
    steps.extend(exit_steps());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    // fixtures/terminal/reply-frame-blank-rows-120x40.json, plain-draft: its normalizations
    // exclude the footer row's timed suffix and row 35's timed effort notice.
    let screen =
        common::shell::without_effort_notice(capture.screen("reply-w"), "● high · /effort");
    let rows: Vec<String> = (0..SIZE.1)
        .map(|index| row(&screen, index).replace('\u{a0}', " "))
        .collect();
    let echo = rows
        .iter()
        .position(|text| text == "❯ a QQ b")
        .expect("the echo");
    let transcript = [
        "❯ a QQ b".to_owned(),
        "  aa QQ b".into(),
        "  QQQQ b".into(),
        "  c QQ d".into(),
        "  e QQ f".into(),
        "  g QQQQ hx".into(),
        format!("  QQ{}", "y".repeat(115)),
        format!("  {}", "y".repeat(15)),
        String::new(),
        "● a QQ b".into(),
        String::new(),
        "  c QQ d".into(),
        String::new(),
        "  e QQ f".into(),
        String::new(),
        format!("  QQ{}", "z".repeat(116)),
        format!("  {}", "z".repeat(14)),
    ];
    for (offset, text) in transcript.iter().enumerate() {
        assert_eq!(
            &rows[echo + offset],
            text,
            "transcript row {}",
            echo + offset
        );
    }
    let prompt = rows
        .iter()
        .rposition(|text| text.starts_with('❯'))
        .expect("the composer");
    for (index, shown) in rows.iter().enumerate().take(prompt - 1).skip(echo + 17) {
        assert!(
            shown.trim().is_empty() || shown.starts_with('✻'),
            "row {index} below the transcript: {shown:?}"
        );
    }
    assert!(
        sends_row_whole(&capture, &["submit", "reply", "reply-w"], 34),
        "row 34 after the reply"
    );
    mock.finish();
    assert_eq!(capture.exit_code(), 0);
}

/// One launch at 120x40 with `settings`, when given, as the user settings file, whose Model
/// answers each turn's prompt with its reply: the prompt typed and submitted, a wait for the
/// completion row or the follow-up reply, and a snapshot at that step. Returns the capture
/// and the requests the mock logged.
fn replied(settings: Option<&str>, turns: &[(&str, &str, &str)]) -> (Capture, Vec<Json>) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    if let Some(settings) = settings {
        probe.write_settings(settings);
    }
    let dir = probe.dir("mock");
    let queue: Vec<String> = turns
        .iter()
        .enumerate()
        .map(|(index, (_, _, reply))| {
            let path = dir.join(format!("queue-{index}.sse"));
            fs::write(&path, text_script(&format!("msg_{index}"), reply)).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    let mut args = vec!["--target-model", MODEL];
    for path in &queue {
        args.extend(["--queue-events", path.as_str()]);
    }
    let mock = MockProvider::start_with(&dir, &args);
    let mut steps = vec![composer(), sleep("idle", 2500)];
    for (index, (label, prompt, reply)) in turns.iter().enumerate() {
        steps.extend([
            text(&format!("{label}-type"), prompt),
            keys(&format!("{label}-submit"), &["Enter"]),
            // The second reply shares the screen with the first completion row.
            wait_for(label, if index == 0 { "✻ Worked for " } else { reply }),
        ]);
    }
    steps.extend(exit_steps());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    (capture, mock.finish())
}

/// Compares a recorded rows map with the screen, a no-break space shown as a space. A recorded
/// completion row ('✻ <word> for 0s · done {clock}') holds a word and a time of its own run:
/// the screen's row is only required to be one.
fn assert_recorded_rows(screen: &Json, recorded: &[(usize, String)], context: &str) {
    for (index, text) in recorded {
        let shown = row(screen, *index).replace('\u{a0}', " ");
        let shown = shown.trim_end_matches(' ');
        if text.starts_with("✻ ") {
            assert!(
                shown.starts_with("✻ ") && shown.contains(" for "),
                "{context}: row {index} is the completion row: {shown:?}"
            );
            continue;
        }
        let text = text.replace('\u{a0}', " ");
        assert_eq!(shown, text.trim_end_matches(' '), "{context}: row {index}");
    }
}

/// A fixture's wideCells list as row, first column and text.
fn recorded_wide_cells(cells: &Json) -> Vec<(usize, usize, String)> {
    cells
        .array()
        .iter()
        .map(|cell| {
            (
                cell[0].integer() as usize,
                cell[1].integer() as usize,
                cell[2].str().to_owned(),
            )
        })
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn replies_wrap_their_prose_at_max_prose_width() {
    // reply-max-prose-width-120x40.json: with maxProseWidth 60 the paragraphs, headings, lists
    // and quotes of a reply wrap in a 60-cell column while its table and code keep the full
    // width; 39 (below the minimum of 40) and 60.5 (not an integer) are ignored. Only the screen
    // wraps: the reply goes back to the Model unchanged.
    let fixture = common::fixture("terminal/reply-max-prose-width-120x40.json");
    assert_eq!(
        fixture["comparator"].str(),
        "Claude Code 2.1.337, sha256 prefix 22c67de30d21ccd5"
    );
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let setting = variant["userSettings"]["maxProseWidth"].to_text();
        let settings = format!("{{\"maxProseWidth\": {setting}}}");
        let reply = variant["replyUtf8"].str();
        let mut turns = vec![(
            variant["snapshot"].str(),
            variant["promptUtf8"].str(),
            reply,
        )];
        let second = variant.get("secondPrompt");
        if let Some(second) = second {
            turns.push((
                second["snapshot"].str(),
                second["promptUtf8"].str(),
                second["replyUtf8"].str(),
            ));
        }
        let (capture, requests) = replied(Some(&settings), &turns);
        let context = format!("{name} (maxProseWidth {setting})");
        let screen = capture.screen(variant["snapshot"].str());
        let rows = fixture_rows(&variant["rows"], SIZE.0, "");
        assert_recorded_rows(screen, &rows, &context);
        if let Some(second) = second {
            let rows = fixture_rows(&second["rows"], SIZE.0, "");
            let context = format!("{context}, second prompt");
            assert_recorded_rows(capture.screen(second["snapshot"].str()), &rows, &context);
            assert!(
                second["assistantTextInNextRequest"]["equalsReplyUtf8"].bool(),
                "{context}"
            );
            let main: Vec<Json> = requests
                .iter()
                .map(|request| Json::parse(request["bodyUtf8"].str()))
                .filter(|body| body["model"].str() == MODEL)
                .collect();
            let body = main.last().expect("the second request");
            let assistant = body["messages"]
                .array()
                .iter()
                .find(|message| message["role"].str() == "assistant")
                .expect("the reply in the second request");
            let content = &assistant["content"];
            let text = match content {
                Json::String(text) => text.as_str(),
                _ => content.array()[0]["text"].str(),
            };
            assert_eq!(text, reply, "{context}: the reply sent back");
        }
        assert_eq!(capture.exit_code(), 0, "{context}");
    }
}

/// The rows a variant of reply-wrap-and-markdown-more-120x40.json leaves to its note, as the
/// rows of reply-wrap-and-markdown.json it names.
fn rows_named_in_the_note(variant: &str) -> Vec<(usize, String)> {
    let named = common::fixture("terminal/reply-wrap-and-markdown.json");
    let rows = |index: usize, row: &str| {
        named["variants"].array()[index]["rows"][row]
            .str()
            .to_owned()
    };
    match variant {
        // "Row 9 matches ... $.variants[10].rows["13"]".
        "full-row-chain-3" => vec![(9, rows(10, "13"))],
        // "Row 18 uses the indent in ... $.variants[18].rows["17"] with “b. LIST_NEST”".
        "ordered-list-numbers" => vec![(18, rows(18, "17").replace("a. sub", "b. LIST_NEST"))],
        // "Row 8 starts with “● ” and uses the quote prefix in ... $.variants[22].rows["11"]".
        "extra-markdown-blocks" => {
            let quote = rows(22, "11");
            let prefix = quote.trim_start().trim_end_matches("a block quote");
            vec![(8, format!("● {prefix}QUOTE_MARK"))]
        }
        _ => Vec::new(),
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn replies_draw_the_recorded_markdown_rows_and_cells() {
    // reply-wrap-and-markdown-more-120x40.json: rows after a full row, list numbering, line
    // ends, tabs, a space before a modifier, and more Markdown blocks; the transcript rows of
    // each variant (its menu steps are the composer's, not the reply's).
    let more = common::fixture("terminal/reply-wrap-and-markdown-more-120x40.json");
    for variant in more["variants"].array() {
        let name = variant["variant"].str();
        let reply = variant["replyUtf8"].str();
        let label = variant["snapshot"].str();
        let turn = (label, variant["promptUtf8"].str(), reply);
        let (capture, _) = replied(None, &[turn]);
        let screen = capture.screen(label);
        let mut rows = fixture_rows(&variant["rows"], SIZE.0, "");
        rows.extend(rows_named_in_the_note(name));
        assert_recorded_rows(screen, &rows, name);
        if let Some(cells) = variant.get("wideCells") {
            let shown: Vec<_> = wide_cells(screen)
                .into_iter()
                .filter(|(index, ..)| rows.iter().any(|(row, _)| row == index))
                .collect();
            assert_eq!(shown, recorded_wide_cells(cells), "{name}: wide cells");
        }
        assert_drawn_cursor(screen, 37, 2, name);
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
    // reply-quote-depth-and-cells-120x40.json: 1000, 3000 and 10000 leading '>' in the reply's
    // settled rows; the rows the fixture's note calls identical repeat the row before them.
    let depth = common::fixture("terminal/reply-quote-depth-and-cells-120x40.json");
    for variant in depth["variants"].array() {
        let name = variant["variant"].str();
        let step = &variant["steps"].array()[0];
        let label = step["labels"].array()[0].str();
        let turn = (
            label,
            variant["promptUtf8"].str(),
            variant["replyUtf8"].str(),
        );
        let (capture, _) = replied(None, &[turn]);
        let mut rows = fixture_rows(&step["rows"], SIZE.0, "");
        let (repeated, text) = rows[rows.len() - 2].clone();
        let last = rows[rows.len() - 1].0;
        rows.extend((repeated + 1..last).map(|index| (index, text.clone())));
        let screen = capture.screen(label);
        assert_recorded_rows(screen, &rows, name);
        let marker = &step["markerPos"];
        let shown = row(screen, marker["row"].integer() as usize);
        assert_eq!(
            shown.chars().position(|c| c == 'Q'),
            Some(marker["column"].integer() as usize),
            "{name}: the marker's column"
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_editor_hint_takes_the_recorded_cells_of_its_graphemes() {
    // editor-hint-graphemes-120x40.json: an editor named by a ZWJ sequence, a skin tone, a flag
    // and Han characters, in the hint after Ctrl+J beside a two-row draft; Ctrl+C clears both.
    let fixture = common::fixture("terminal/editor-hint-graphemes-120x40.json");
    let expected = &fixture["expected"];
    let inverse = |styles: &Json| -> Vec<(usize, usize)> {
        styles
            .array()
            .iter()
            .map(|run| (run[0].integer() as usize, run[1].integer() as usize))
            .collect()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let mut steps = vec![
            composer(),
            text("draft", "EDITOR_DRAFT"),
            wait_for("draft-w", "EDITOR_DRAFT"),
            keys("ctrl-j", &["Ctrl+J"]),
            wait_for("editor-hint", "ctrl+g to edit in"),
            keys("clear", &["Ctrl+C"]),
            wait_for("editor-clear", "Press Ctrl-C again to exit"),
        ];
        steps.extend(exit_steps());
        let extra = [("VISUAL", case["env"]["VISUAL"].str().to_owned())];
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        let screen = capture.screen("editor-hint");
        let first = case["cells"].array()[0].integer() as usize;
        let mut rows = vec![(34, format!("{}{}", " ".repeat(first), case["hint"].str()))];
        let drawn = case.get("rows").unwrap_or(&expected["rows"]);
        for (index, text) in fixture_rows(drawn, SIZE.0, "") {
            rows.push((index, text.replace("{118 × ─}", &"─".repeat(118))));
        }
        assert_recorded_rows(screen, &rows, name);
        let row_34: Vec<_> = wide_cells(screen)
            .into_iter()
            .filter(|(index, ..)| *index == 34)
            .collect();
        assert_eq!(row_34, recorded_wide_cells(&case["wideCells"]), "{name}");
        assert_eq!(inverse_cells(screen), inverse(&case["styles"]), "{name}");
        let cleared = capture.screen("editor-clear");
        assert_recorded_rows(
            cleared,
            &[(37, "❯ ".to_owned())],
            &format!("{name}: cleared"),
        );
        assert!(!shows(cleared, "ctrl+g"), "{name}: the hint after Ctrl+C");
        assert_eq!(
            inverse_cells(cleared),
            inverse(&case["clearStyles"]),
            "{name}: cleared"
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn draft_cursor_after_a_spacing_mark_and_a_toned_emoji() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![
        composer(),
        paste("spacing", "MARK \u{903}"),
        wait_for("after-spacing", "MARK"),
        paste("tone", " TONE \u{1f44d}\u{1f3fd}"),
        wait_for("after-tone", "TONE"),
    ];
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, SIZE, &steps);
    assert_drawn_cursor(capture.screen("after-spacing"), 37, 8, "spacing mark");
    assert_drawn_cursor(capture.screen("after-tone"), 37, 16, "toned emoji");
    assert_eq!(capture.exit_code(), 0);
}

/// A file a Write makes holds an OSC 52: neither the classic renderer's prompt nor the rows it
/// prints of the written file send the terminal a sequence of the file's
/// (fixtures/terminal/control-characters-120x40.json, files-classic).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_written_files_clipboard_sequence_never_reaches_the_classic_renderer() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC_SETTINGS);
    let file = workspace.join("new.txt");
    let input = format!(
        r#"{{"file_path":"{}","content":"before\u001b]52;c;cnl1emktb3NjNTItcHJvYmU=\u0007after\n"}}"#,
        file.display().to_string().replace('\\', "\\\\"),
    );
    let mock_dir = probe.dir("mock");
    let call = mock_dir.join("write.sse");
    fs::write(
        &call,
        tool_use_script("msg_f02113_1", "toolu_f02113_1", "Write", &input),
    )
    .unwrap();
    let done = mock_dir.join("done.sse");
    fs::write(&done, text_script("msg_f02113_2", "WRITE-DONE")).unwrap();
    let mock = MockProvider::start_with(
        &mock_dir,
        &[
            "--reply",
            "ok",
            "--target-model",
            MODEL,
            "--queue-events",
            call.to_str().unwrap(),
            "--queue-events",
            done.to_str().unwrap(),
        ],
    );
    let mut steps = vec![
        composer(),
        text("type", "Write it."),
        wait_for("typed", "Write it."),
        keys("submit", &["Enter"]),
        wait_for("ask", "Do you want to create new.txt?"),
        keys("answer", &["1"]),
        wait_for("done", "WRITE-DONE"),
        wait_gone("ended", "esc to interrupt"),
    ];
    steps.extend(exit_steps());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    let written = fs::read(&file).unwrap();
    assert!(written.windows(4).any(|bytes| bytes == b"\x1b]52"));
    assert_eq!(capture.raw_count(b"\x1b]52"), 0);
    assert!(capture.raw_count(b"beforeafter") > 0, "the line is drawn");
}
