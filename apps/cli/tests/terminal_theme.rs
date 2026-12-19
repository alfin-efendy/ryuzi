//! The theme picker of /theme and the `theme` setting on a Windows pseudo console, driven through
//! `tools/conpty-capture` with `NO_COLOR` unset and checked against
//! fixtures/terminal/theme-picker-120x40.json after Ryuzi's identity substitutions (seams S2 and
//! S4): the rows and cell styles of the picker for each highlight, of the frame after Enter and
//! after a relaunch with the saved theme, `auto` under COLORFGBG, Esc, and the settings and
//! history files the profile keeps.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, header_row, keys, row, sleep, substitute, text, wait_for,
    Capture, Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The user settings every case starts with, as the comparator's harness wrote them.
const SETTINGS: &str = "{\n  \"theme\": \"auto\",\n  \"disableAutoMode\": \"disable\"\n}";
const PICKER: &str = "Choose the text style";

fn fixture() -> Json {
    common::fixture("terminal/theme-picker-120x40.json")
}

/// A fixture row's text as Ryuzi draws it at 120 columns.
fn expected_text(index: usize, text: &str) -> String {
    let label = format!("{MODEL} · API Usage Billing");
    let text = text
        .replace("{upperRuleFullWidth}", &"▔".repeat(SIZE.0))
        .replace("{activeModelLabel} · {billingLabel}", &label);
    match index {
        1..=3 => header_row(index, &text, SIZE.0, ""),
        _ => substitute(&text, SIZE.0, ""),
    }
}

/// Whether Ryuzi's row and the fixture's are the same row. The completion row's verb and clock
/// differ from run to run; the footer's timed agents hint and its row are not Ryuzi's
/// (fixtures/terminal/esc-in-pickers-120x40.json leaves it out).
fn same_row(actual: &str, expected: &str) -> bool {
    match expected.strip_prefix("✻ {verb} for ") {
        Some(rest) => {
            let seconds = rest.split(' ').next().unwrap();
            actual.starts_with("✻ ")
                && actual.contains(&format!(" for {seconds} · done "))
                && actual.ends_with('M')
        }
        None => actual == expected.trim_end_matches(" · ← for agents"),
    }
}

/// The cells of the fixture's `row` in `shot`, as [`cell_styles`] gives Ryuzi's, measured on
/// the comparator's own text: its placeholders stand for the spans the recording showed.
fn fixture_cells(shot: &Json, index: usize) -> Vec<String> {
    let text = shot["rows"]
        .get(&index.to_string())
        .map_or(String::new(), |text| {
            text.str()
                .replace("{logo}", &"#".repeat(10))
                .replace("{productName}", "Claude Code")
                .replace("{version}", "2.1.337")
                .replace(
                    "{activeModelLabel} · {billingLabel}",
                    "Opus 5.5 · API Usage Billing",
                )
                .replace("{assistantName}", "Claude")
                .replace("{verb}", "Baked")
                .replace("{clock}", "1:00 AM")
                .replace("{ruleFullWidth}", &"─".repeat(SIZE.0))
                .replace("{upperRuleFullWidth}", &"▔".repeat(SIZE.0))
        });
    let mut rows = vec!["\"\"".to_owned(); index];
    rows.push(common::json::quote(&text));
    let screen = Json::parse(&format!(
        r#"{{"size": {{"columns": {}}}, "rows": [{}], "styles": {}}}"#,
        SIZE.0,
        rows.join(", "),
        shot["styles"].to_text()
    ));
    cell_styles(&screen, index)
}

/// Compares the rows the fixture's `shot` lists, and every other row as blank, except rows
/// `skip`; then the cell styles of every compared row. On header rows 1 to 3 the mark is Ryuzi's
/// own and each text part takes the style the fixture gives its first cell: the product name,
/// the version, the model label and the path. A row Ryuzi draws shorter than the fixture's
/// (the completion row's verb, the footer without the agents hint) is compared over its own
/// cells, the completion row's text taking the style of the fixture's first text cell.
fn assert_shot(screen: &Json, shot: &Json, skip: &[usize], context: &str) {
    assert_shot_of(screen, shot, skip, context, |_| true);
}

/// As [`assert_shot`], comparing only the cell attributes `kept` keeps.
fn assert_shot_of(
    screen: &Json,
    shot: &Json,
    skip: &[usize],
    context: &str,
    kept: fn(&str) -> bool,
) {
    let only = |cells: Vec<String>| -> Vec<String> {
        cells
            .iter()
            .map(|cell| {
                let attributes: Vec<&str> = cell.split(',').filter(|attr| kept(attr)).collect();
                attributes.join(",")
            })
            .collect()
    };
    for index in 0..SIZE.1 {
        if skip.contains(&index) {
            continue;
        }
        let expected = shot["rows"]
            .get(&index.to_string())
            .map_or(String::new(), |text| expected_text(index, text.str()));
        let actual = row(screen, index);
        assert!(
            same_row(&actual, &expected),
            "{context}: row {index}\n  actual: {actual:?}\nexpected: {expected:?}"
        );
        let actual_cells = only(cell_styles(screen, index));
        let mut cells = only(fixture_cells(shot, index));
        let width = actual.chars().count();
        if (1..=3).contains(&index) && width > 11 {
            // Row 1: the product name, a space and 'v' with the version (fixture columns 11 and
            // 23); rows 2 and 3: the model label and the path from column 11.
            let mut expected = vec![String::new(); SIZE.0];
            let parts = match index {
                1 => vec![
                    (11, PRODUCT.len(), cells[11].clone()),
                    (12 + PRODUCT.len(), 1 + VERSION.len(), cells[23].clone()),
                ],
                _ => vec![(11, width - 11, cells[11].clone())],
            };
            for (from, count, style) in parts {
                for cell in &mut expected[from..from + count] {
                    *cell = style.clone();
                }
            }
            for (cell, c) in expected.iter_mut().zip(actual.chars()) {
                if c == ' ' {
                    cell.clear();
                }
            }
            assert_eq!(
                actual_cells[11..],
                expected[11..],
                "{context}: styles of header row {index}"
            );
            continue;
        }
        if actual.starts_with("✻ ") {
            let text_style = cells[2].clone();
            for cell in cells.iter_mut().take(width).skip(2) {
                *cell = text_style.clone();
            }
            for (column, cell) in cells.iter_mut().enumerate() {
                if column >= width || actual.chars().nth(column) == Some(' ') {
                    cell.clear();
                }
            }
        }
        if expected.contains(&format!("Hello, {PRODUCT}!")) {
            cells = respelled(cells, "Claude", PRODUCT, &expected);
        }
        let compared = if expected.ends_with(" · ← for agents") {
            width
        } else {
            SIZE.0
        };
        assert_eq!(
            actual_cells[..compared],
            cells[..compared],
            "{context}: styles of row {index}: {actual:?}"
        );
    }
}

/// The fixture's cells of the preview's added line, recorded with `from` (the comparator's
/// assistant name), for the row `text` that says `to` instead: the name's cells take the style of
/// its first cell, the cells after it move with the text, and the line's background still ends
/// where the recording's does.
fn respelled(cells: Vec<String>, from: &str, to: &str, text: &str) -> Vec<String> {
    let start = text.find(to).unwrap();
    let start = text[..start].chars().count();
    let (removed, added) = (from.chars().count(), to.chars().count());
    let end = cells.iter().rposition(|cell| !cell.is_empty()).unwrap() + 1;
    let mut out = cells[..start].to_vec();
    out.extend(vec![cells[start].clone(); added]);
    out.extend(cells[start + removed..end].iter().cloned());
    // A background that fills the row still ends where it did.
    while out.len() < end && cells[end - 1].contains("bg=") {
        out.push(cells[end - 1].clone());
    }
    out.resize(cells.len(), String::new());
    // A cell the respelling leaves blank shows only its background.
    for (cell, c) in out
        .iter_mut()
        .zip(text.chars().chain(std::iter::repeat(' ')))
    {
        if c == ' ' {
            *cell = cell
                .split(',')
                .filter(|attr| attr.starts_with("bg="))
                .collect::<Vec<_>>()
                .join(",");
        }
    }
    out
}

/// The workspace of a probe, `~\ws` on the header as the recording's run directory shows it.
fn workspace(probe: &Probe) -> std::path::PathBuf {
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(SETTINGS);
    ws
}

/// The composer, then the frame 1.5 s later, as the recording's start snapshot waits.
fn start() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start", 1500),
    ]
}

/// /theme typed, Enter after 0.5 s, and the picker.
fn open_picker() -> Vec<Step> {
    vec![
        text("type", "/theme"),
        sleep("typed", 500),
        keys("open", &["Enter"]),
        wait_for("picker", PICKER),
    ]
}

fn prompt(label: &str) -> Vec<Step> {
    vec![
        text(&format!("type-{label}"), "Run the tool."),
        keys(&format!("send-{label}"), &["Enter"]),
        wait_for(&format!("replied-{label}"), "THEME_REPLY"),
        wait_for(label, " · done "),
    ]
}

/// The mock Provider of a theme case: a Write call and a reply for each of two prompts.
fn provider(probe: &Probe, ws: &std::path::Path) -> MockProvider {
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for n in 1..=2 {
        let path = ws.join(format!("note{n}.txt"));
        let input = format!(
            r#"{{"file_path":{},"content":"THEME_TOOL\n"}}"#,
            common::json::quote(&path.display().to_string())
        );
        let call = root.join(format!("call-{n}.sse"));
        fs::write(
            &call,
            tool_use_script(
                &format!("msg_call_{n}"),
                &format!("toolu_{n}"),
                "Write",
                &input,
            ),
        )
        .unwrap();
        let reply = root.join(format!("reply-{n}.sse"));
        fs::write(
            &reply,
            text_script(&format!("msg_reply_{n}"), "THEME_REPLY"),
        )
        .unwrap();
        for script in [call, reply] {
            args.extend(["--queue-events".to_owned(), script.display().to_string()]);
        }
    }
    MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

fn launch(
    probe: &Probe,
    ws: &std::path::Path,
    steps: &[Step],
    extra: &[(&'static str, String)],
) -> Capture {
    let mut extra = extra.to_vec();
    extra.push(("ANTHROPIC_MODEL", MODEL.to_owned()));
    let capture = probe.launch_coloured(&["--allowedTools", "Write"], ws, SIZE, steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    capture
}

/// AC2 and AC3 for the theme at `index` of the fixture's themes: Down to it from auto, the
/// picker's rows and styles; Enter, the frame with a tool call and a reply; the settings and
/// history files; and a relaunch with the saved theme.
fn theme_case(index: usize) {
    let fixture = fixture();
    let case = &fixture["themes"][index];
    let value = case["theme"].str();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mock = provider(&probe, &ws);
    let url = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let mut steps = start();
    steps.extend(open_picker());
    for n in 1..=index {
        steps.push(keys(&format!("down-{n}"), &["Down"]));
    }
    steps.push(keys("enter", &["Enter"]));
    steps.push(wait_for("entered", &format!("Theme set to {value}")));
    steps.extend(prompt("reply"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &url);
    let shots = case["launch"].array();
    let highlight = match index {
        0 => "picker".to_owned(),
        n => format!("down-{n}"),
    };
    assert_shot(
        capture.screen(&highlight),
        &shots[1],
        &[],
        &format!("{value}: picker"),
    );
    assert_shot(
        capture.screen("entered"),
        &shots[2],
        &[],
        &format!("{value}: enter"),
    );
    assert_shot(
        capture.screen("reply"),
        &shots[3],
        &[],
        &format!("{value}: reply"),
    );
    // AS4: the settings file as the comparator wrote it, and the history.
    let settings = fs::read_to_string(probe.profile.join("settings.json")).unwrap();
    assert_eq!(
        settings,
        case["settingsAfter"].str(),
        "{value}: settings.json"
    );
    let mut relaunch = start();
    relaunch.extend(prompt("reply-2"));
    relaunch.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &relaunch, &url);
    let shots = case["relaunch"].array();
    assert_shot(
        capture.screen("start"),
        &shots[0],
        &[],
        &format!("{value}: relaunch"),
    );
    assert_shot(
        capture.screen("reply-2"),
        &shots[1],
        &[],
        &format!("{value}: relaunch reply"),
    );
    let history = probe.history();
    let shown: Vec<&str> = history.iter().map(|entry| entry["display"].str()).collect();
    assert_eq!(shown, case["history"].strings(), "{value}: history");
    assert_eq!(
        fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
        case["settingsAfter"].str(),
        "{value}: settings.json after the relaunch"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_auto() {
    theme_case(0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_dark() {
    theme_case(1);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_light() {
    theme_case(2);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_dark_daltonized() {
    theme_case(3);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_light_daltonized() {
    theme_case(4);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_dark_ansi() {
    theme_case(5);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_light_ansi() {
    theme_case(6);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn quoted_rows_keep_the_colours_of_the_message() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--target-model", MODEL, "--reply", "❯ /theme"],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "● Write(note1.txt)"),
        keys("send", &["Enter"]),
        wait_for("reply", "● ❯ /theme"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let screen = capture.screen("reply");
    let recorded = &fixture()["themes"][1]["launch"][3];
    assert_eq!(row(screen, 6), "❯ ● Write(note1.txt)");
    let prompt = cell_styles(screen, 6);
    let expected = fixture_cells(recorded, 9);
    assert_eq!(prompt[0], expected[0]);
    assert_eq!(prompt[2], expected[2]);
    assert!(prompt[4..20].iter().all(|cell| cell == &expected[2]));
    assert_eq!(row(screen, 8), "● ❯ /theme");
    assert_eq!(cell_styles(screen, 8), fixture_cells(recorded, 15));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn refused_write_does_not_show_the_success_colour() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    // Overwriting an unread file outside the Workspace is refused before Write can run.
    let outside = probe.dir(r"home\outside");
    fs::write(outside.join("note1.txt"), "unread").unwrap();
    let mock = provider(&probe, &outside);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(prompt("reply"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let screen = capture.screen("reply");
    assert_eq!(row(screen, 8), r"● Write(~\outside\note1.txt)");
    assert!(row(screen, 9).contains("Couldn't write file"));
    let recorded = &fixture()["themes"][1]["launch"][3];
    assert_ne!(cell_styles(screen, 8)[0], fixture_cells(recorded, 11)[0]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failed_theme_save_is_logged_and_keeps_the_file_intact() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    // The settings writer refuses to replace a non-object.
    probe.write_settings("[]");
    let mock = MockProvider::start(&probe.dir("mock"), "DEBUG_READY");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("debug", "/debug"),
        keys("submit", &["Enter"]),
        wait_for("started", "DEBUG_READY"),
        wait_for("done", " · done "),
    ];
    steps.extend(open_picker());
    steps.push(keys("choose-light", &["Down", "Enter"]));
    steps.push(wait_for("set", "Theme set to light"));
    steps.extend(exit_by_ctrl_c_twice());
    launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(probe.settings(), Json::parse("[]"));
    let log = fs::read_to_string(probe.profile.join("debug/latest")).unwrap();
    assert!(log.lines().any(|line| {
        line.contains("[ERROR]") && line.contains("theme") && line.contains("not a JSON object")
    }));
}

/// AC5: `auto` is the dark or the light theme by COLORFGBG's last number, and dark when it is
/// unset or not a number: the first frame and the picker's preview.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn auto_follows_colorfgbg() {
    let fixture = fixture();
    for case in fixture["colorfgbg"].array() {
        let probe = Probe::new();
        let ws = workspace(&probe);
        let mut steps = start();
        steps.extend(open_picker());
        steps.push(keys("esc", &["Esc"]));
        steps.extend(exit_by_ctrl_c_twice());
        let extra: Vec<(&'static str, String)> = match case.get("COLORFGBG") {
            Some(Json::String(value)) => vec![("COLORFGBG", value.clone())],
            _ => Vec::new(),
        };
        let capture = launch(&probe, &ws, &steps, &extra);
        let context = format!("COLORFGBG {:?}", case.get("COLORFGBG"));
        assert_shot(capture.screen("start"), &case["start"], &[], &context);
        assert_shot(capture.screen("picker"), &case["picker"], &[], &context);
        probe.assert_no_provider_request();
    }
}

/// AC4: Down, then Esc: the picker closes with no transcript row and no Provider request, the
/// saved theme's styles return, the settings file is unchanged and the history holds /theme.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_restores_the_saved_theme() {
    let fixture = fixture();
    for case in fixture["esc"].array() {
        let value = case["theme"].str();
        let probe = Probe::new();
        let ws = workspace(&probe);
        let settings = SETTINGS.replace("\"auto\"", &format!("\"{value}\""));
        probe.write_settings(&settings);
        let mut steps = start();
        steps.extend(open_picker());
        steps.push(keys("down", &["Down"]));
        steps.push(keys("esc", &["Esc"]));
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &steps, &[]);
        let shots = case["steps"].array();
        for (label, shot) in ["picker", "down", "esc"].iter().zip(shots) {
            assert_shot(
                capture.screen(label),
                shot,
                &[],
                &format!("{value}: {label}"),
            );
        }
        probe.assert_no_provider_request();
        assert_eq!(
            fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
            case["settingsAfter"].str(),
            "{value}: settings.json"
        );
        let history = probe.history();
        let shown: Vec<&str> = history.iter().map(|entry| entry["display"].str()).collect();
        assert_eq!(shown, case["history"].strings(), "{value}: history");
        assert!(
            !probe.profile.join("projects").exists(),
            "{value}: a session transcript was written"
        );
    }
}

/// Edge cases: with no `theme` key the dark theme is the current one, and a `custom:<slug>`
/// value is kept and draws the dark theme, with the highlight on Auto and no check mark.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn unset_and_custom_themes_draw_dark() {
    let fixture = fixture();
    for case in fixture["otherSettings"].array() {
        let probe = Probe::new();
        let ws = workspace(&probe);
        let settings = case["userSettings"].to_text();
        probe.write_settings(&settings);
        let mut steps = start();
        steps.extend(open_picker());
        steps.push(keys("esc", &["Esc"]));
        steps.extend(exit_by_ctrl_c_twice());
        let colours = [("COLORFGBG", case["COLORFGBG"].str().to_owned())];
        let capture = launch(&probe, &ws, &steps, &colours);
        let context = case["case"].str();
        assert_shot(capture.screen("start"), &case["start"], &[], context);
        assert_shot(capture.screen("picker"), &case["picker"], &[], context);
        assert_eq!(
            probe.settings(),
            Json::parse(&settings),
            "{context}: settings"
        );
    }
}

/// AC2 under `NO_COLOR`, as every earlier recording ran: the picker's rows are those of
/// fixtures/terminal/esc-in-pickers-120x40.json (expected.theme.picker), and Down moves '❯' to
/// Dark mode while the check mark stays on Auto.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn picker_rows_without_colours() {
    let pickers = common::fixture("terminal/esc-in-pickers-120x40.json");
    let picker = &pickers["expected"]["theme"]["picker"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = start();
    steps.extend(open_picker());
    steps.push(keys("down", &["Down"]));
    steps.push(keys("esc", &["Esc"]));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &[]);
    assert_eq!(capture.exit_code(), 0);
    let Json::Object(rows) = &picker["rows"] else {
        panic!("rows")
    };
    let mut expected: Vec<(usize, String)> = rows
        .iter()
        .map(|(index, text)| {
            let index: usize = index.parse().unwrap();
            (index, expected_text(index, text.str()))
        })
        .collect();
    // Rows 31 to 36 hold the diff preview, as the coloured recording shows it.
    let themes = fixture();
    let preview = &themes["themes"][0]["launch"][1]["rows"];
    for index in 31..=36 {
        expected.push((
            index,
            expected_text(index, preview[index.to_string().as_str()].str()),
        ));
    }
    for index in 18..SIZE.1 {
        let want = expected
            .iter()
            .find(|(row, _)| *row == index)
            .map_or("", |(_, text)| text.as_str());
        assert_eq!(
            row(capture.screen("picker"), index),
            want,
            "picker: row {index}"
        );
    }
    // The note's rows after Down.
    expected.retain(|(row, _)| !matches!(row, 22 | 23));
    expected.push((22, "    ✔ Auto (match terminal)".to_owned()));
    expected.push((23, "  ❯   Dark mode".to_owned()));
    for (index, want) in &expected {
        assert_eq!(
            &row(capture.screen("down"), *index),
            want,
            "down: row {index}"
        );
    }
}

/// The recording of the colour variables: fixtures/terminal/colour-levels-120x40.json.
fn colour_fixture() -> Json {
    common::fixture("terminal/colour-levels-120x40.json")
}

/// The launch `case` of the colour recording.
fn colour_launch(fixture: &Json, case: &str) -> Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["case"].str() == case)
        .unwrap_or_else(|| panic!("no launch {case}"))
        .clone()
}

/// The colour level each launch of the recording reached (AC2): 0 without colours, 2 in the
/// 256-colour palette, 3 in true colours. No launch reached level 1 (16 colours).
const LEVELS: [(&str, i64); 26] = [
    ("a-nocolor", 0),
    ("a-unset", 3),
    ("b-fc0", 0),
    ("b-fc1", 3),
    ("b-fc2", 3),
    ("b-fc3", 3),
    ("b-fctrue", 3),
    ("b-fcfalse", 0),
    ("b-fcempty", 3),
    ("b-fc2-alone", 3),
    ("c-truecolor", 3),
    ("c-24bit", 3),
    ("c-truecolor-fc1", 3),
    ("c-24bit-fc1", 3),
    ("c-unset-fc1", 3),
    ("d-vscode", 2),
    ("d-vscode-alone", 2),
    ("e-alacritty", 3),
    ("e-kitty", 3),
    ("e-alacritty-fc1", 3),
    ("e-kitty-fc1", 3),
    ("f-fc3", 3),
    ("f-tmux", 2),
    ("f-sty", 2),
    ("f-tmux-truecolor", 3),
    ("f-tmux-alone", 2),
];

/// Ryuzi's environment for a launch of the recording: the variables it sets, the comparator's
/// own under Ryuzi's names (ADR 0004), and those it removes.
fn colour_environment(launch: &Json) -> (Vec<(&'static str, String)>, Vec<String>) {
    let Json::Object(set) = &launch["set"] else {
        panic!("set")
    };
    let extra = set
        .iter()
        .map(|(name, value)| {
            let name = match name.as_str() {
                "CLAUDE_CODE_TMUX_TRUECOLOR" => "RYUZI_TMUX_TRUECOLOR",
                "CLAUDE_CODE_FORCE_STRIKETHROUGH" => "RYUZI_FORCE_STRIKETHROUGH",
                "FORCE_COLOR" => "FORCE_COLOR",
                "COLORTERM" => "COLORTERM",
                "TERM" => "TERM",
                "TERM_PROGRAM" => "TERM_PROGRAM",
                "TMUX" => "TMUX",
                "STY" => "STY",
                other => panic!("unexpected variable {other}"),
            };
            (name, value.str().to_owned())
        })
        .collect();
    (extra, launch["unset"].strings())
}

/// The mock Provider of a colour launch: the recording's reply, a Write call, an Edit call on
/// the written file and a last reply.
fn colour_provider(probe: &Probe, ws: &std::path::Path, reply: &str) -> MockProvider {
    let root = probe.dir("mock");
    let note = common::json::quote(&ws.join("note.txt").display().to_string());
    let write = format!(r#"{{"file_path":{note},"content":"alpha\nbeta\n"}}"#);
    let edit = format!(r#"{{"file_path":{note},"old_string":"alpha","new_string":"gamma"}}"#);
    let scripts = [
        text_script("msg_colour_1", reply),
        tool_use_script("msg_colour_2", "toolu_colour_w", "Write", &write),
        tool_use_script("msg_colour_3", "toolu_colour_e", "Edit", &edit),
        text_script("msg_colour_4", "STYLE_DONE"),
    ];
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (n, script) in scripts.iter().enumerate() {
        let path = root.join(format!("colour-{n}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Runs the recording's steps for `launch` (theme dark, Write and Edit allowed) and returns its
/// final frame, without the effort notice the recording's frame no longer shows.
fn colour_frame(fixture: &Json, launch: &Json) -> Json {
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(&fixture["userSettings"].to_text());
    let mock = colour_provider(&probe, &ws, fixture["reply"].str());
    let mut steps = start();
    steps.extend([
        text("type-reply", "Show the styles."),
        keys("send-reply", &["Enter"]),
        wait_for("reply", "STYLE_REPLY_END"),
        wait_for("reply-done", " · done "),
        text("type-edit", "Edit the note."),
        keys("send-edit", &["Enter"]),
        wait_for("edit", "STYLE_DONE"),
        // The recording's pause before its snapshot.
        sleep("final", 1500),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let (mut extra, unset) = colour_environment(launch);
    extra.push(("ANTHROPIC_BASE_URL", mock.base_url()));
    extra.push(("ANTHROPIC_MODEL", MODEL.to_owned()));
    let unset: Vec<&str> = unset.iter().map(String::as_str).collect();
    let capture = probe.launch_unsetting(
        &["--allowedTools", "Write,Edit"],
        &ws,
        SIZE,
        &steps,
        (&extra, &unset),
    );
    assert_eq!(capture.exit_code(), 0);
    common::shell::without_effort_notice(capture.screen("final"), "◐ medium · /effort")
}

/// Whether a cell attribute is a colour.
fn colour(attribute: &str) -> bool {
    attribute.starts_with("fg=") || attribute.starts_with("bg=")
}

/// AC2 for the launches of `group`: the level the test states, then the rows and the foreground
/// and background colours of every cell of Ryuzi's frame against the recording's.
fn colour_group(group: &str) {
    let fixture = colour_fixture();
    let launches: Vec<&Json> = fixture["launches"]
        .array()
        .iter()
        .filter(|launch| launch["group"].str() == group)
        .collect();
    assert!(!launches.is_empty());
    for launch in launches {
        let case = launch["case"].str();
        let level = LEVELS.iter().find(|(name, _)| *name == case).unwrap().1;
        assert_eq!(launch["level"].integer(), level, "{case}: level");
        let screen = colour_frame(&fixture, launch);
        let shot = with_seconds(&launch["final"], &screen);
        assert_shot_of(&screen, &shot, &[], case, colour);
    }
}

/// The recording's `shot` with each completion row's seconds those of Ryuzi's row on `screen`:
/// how long a Turn took is no colour.
fn with_seconds(shot: &Json, screen: &Json) -> Json {
    let mut shot = shot.clone();
    let Json::Object(members) = &mut shot else {
        return shot;
    };
    let Some((_, Json::Object(rows))) = members.iter_mut().find(|(name, _)| name == "rows") else {
        return shot;
    };
    for (index, text) in rows.iter_mut() {
        let Json::String(text) = text else { continue };
        let Some(rest) = text.strip_prefix("✻ {verb} for ") else {
            continue;
        };
        let actual = row(screen, index.parse().unwrap());
        let seconds = actual
            .split(" for ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next());
        if let (Some(seconds), Some((_, after))) = (seconds, rest.split_once(' ')) {
            *text = format!("✻ {{verb}} for {seconds} {after}");
        }
    }
    shot
}

/// (a) `NO_COLOR=1`, the harness's default, draws no colour but the diff rows' palette colours;
/// without it, true colours.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn colour_levels_under_no_color() {
    colour_group("a");
}

/// (b) `FORCE_COLOR` set to any value but `0` and `false`, the empty one included, overrides
/// `NO_COLOR`; `0` and `false` draw no colour.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn force_color_overrides_no_color() {
    colour_group("b");
}

/// (c) `COLORTERM` with and without `FORCE_COLOR=1`: true colours, as without it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn colorterm_keeps_true_colours() {
    colour_group("c");
}

/// (d) `TERM_PROGRAM=vscode`, with `FORCE_COLOR=2` and without: the 256-colour palette.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vscode_draws_the_256_colour_palette() {
    colour_group("d");
}

/// (e) `TERM` naming a true-colour terminal, with and without `FORCE_COLOR=1`: true colours, as
/// without it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn terminal_names_keep_true_colours() {
    colour_group("e");
}

/// (f) `TMUX` or `STY` draw the 256-colour palette, with `FORCE_COLOR=3` and without, unless
/// `RYUZI_TMUX_TRUECOLOR` is set.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tmux_and_screen_draw_the_256_colour_palette() {
    colour_group("f");
}

/// AC2: the variables whose launches differ from the launch without them in no cell's colour
/// are read and change nothing on the Windows pseudo console: `COLORTERM` and `TERM` (against
/// the launch with `NO_COLOR` unset, or with `FORCE_COLOR=1`), `FORCE_COLOR` 1, 2, 3, `true`
/// and empty under `NO_COLOR=1` and `FORCE_COLOR=2` alone (against `NO_COLOR` unset),
/// `RYUZI_TMUX_TRUECOLOR` beside `TMUX` (against `FORCE_COLOR=3`), `STY` (against `TMUX`), and
/// `FORCE_COLOR` beside `TERM_PROGRAM=vscode` and `TMUX` (against each alone).
#[test]
fn variables_that_change_no_colour_here() {
    let fixture = colour_fixture();
    let colours = |case: &str| -> Vec<Vec<String>> {
        let shot = &colour_launch(&fixture, case)["final"];
        (0..SIZE.1)
            .map(|index| {
                let mut cells: Vec<String> = fixture_cells(shot, index)
                    .into_iter()
                    .map(|cell| {
                        let kept: Vec<&str> = cell.split(',').filter(|a| colour(a)).collect();
                        kept.join(",")
                    })
                    .collect();
                // A completion row's length follows how long the Turn took.
                let completion = shot["rows"]
                    .get(&index.to_string())
                    .is_some_and(|text| text.str().starts_with("✻ "));
                if completion {
                    cells.truncate(3);
                }
                // The mark's cells keep what earlier frames painted on them.
                if (1..=3).contains(&index) {
                    cells.drain(..11);
                }
                cells
            })
            .collect()
    };
    for (case, without) in [
        ("c-truecolor", "a-unset"),
        ("c-24bit", "a-unset"),
        ("e-alacritty", "a-unset"),
        ("e-kitty", "a-unset"),
        ("c-unset-fc1", "a-unset"),
        ("c-truecolor-fc1", "c-unset-fc1"),
        ("c-24bit-fc1", "c-unset-fc1"),
        ("e-alacritty-fc1", "c-unset-fc1"),
        ("e-kitty-fc1", "c-unset-fc1"),
        ("b-fc1", "a-unset"),
        ("b-fc2", "a-unset"),
        ("b-fc3", "a-unset"),
        ("b-fctrue", "a-unset"),
        ("b-fcempty", "a-unset"),
        ("b-fc2-alone", "a-unset"),
        ("f-fc3", "a-unset"),
        ("f-tmux-truecolor", "f-fc3"),
        ("f-sty", "f-tmux"),
        ("d-vscode", "d-vscode-alone"),
        ("f-tmux", "f-tmux-alone"),
        ("b-fc0", "a-nocolor"),
        ("b-fcfalse", "a-nocolor"),
    ] {
        assert_eq!(colours(case), colours(without), "{case} against {without}");
    }
}

/// AC3: with `WT_SESSION` unset, `~~struck text~~` is struck through under
/// `RYUZI_FORCE_STRIKETHROUGH` and keeps its tildes, unstruck, under
/// `TERM_PROGRAM=Apple_Terminal`, under `TERM=linux` and with none of them: the reply's row and
/// the strike attribute of each of its cells are the recording's.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn strikethrough_follows_the_terminal() {
    let fixture = colour_fixture();
    let struck = |cells: Vec<String>| -> Vec<bool> {
        cells
            .iter()
            .map(|cell| cell.split(',').any(|attr| attr == "strike"))
            .collect()
    };
    for launch in fixture["launches"].array() {
        if launch["group"].str() != "g" {
            continue;
        }
        let case = launch["case"].str();
        assert_eq!(launch["struck"].bool(), case == "g-force", "{case}: struck");
        let shot = &launch["final"];
        let index = (0..SIZE.1)
            .find(|&index| {
                shot["rows"]
                    .get(&index.to_string())
                    .is_some_and(|row| row.str().starts_with("  Some bold words"))
            })
            .unwrap();
        let screen = colour_frame(&fixture, launch);
        assert_eq!(
            row(&screen, index),
            shot["rows"][index.to_string().as_str()].str(),
            "{case}: row {index}"
        );
        assert_eq!(
            struck(cell_styles(&screen, index)),
            struck(fixture_cells(shot, index)),
            "{case}: strike on row {index}"
        );
    }
}
