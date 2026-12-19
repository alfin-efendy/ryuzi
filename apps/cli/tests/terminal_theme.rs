//! The theme picker of /theme and the `theme` setting on a Windows pseudo console, driven through
//! `tools/conpty-capture` with `NO_COLOR` unset and checked against
//! fixtures/terminal/theme-picker-120x40.json after Ryuzi's identity substitutions (seams S2 and
//! S4): the rows and cell styles of the picker for each highlight, of the frame after Enter and
//! after a relaunch with the saved theme, `auto` under COLORFGBG, Esc, and the settings and
//! history files the profile keeps.
//!
//! Custom themes and the syntax highlighting toggle are checked against
//! fixtures/terminal/custom-themes-and-highlighting-120x40.json the same way: the new theme's
//! steps, Ctrl+E, the themes folder, Ctrl+T, the setting and the variable, and a code block
//! with highlighting off, with the theme files and the settings file after exit.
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
        let actual_cells = cell_styles(screen, index);
        let mut cells = fixture_cells(shot, index);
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

/// fixtures/terminal/custom-themes-and-highlighting-120x40.json.
fn custom_fixture() -> Json {
    common::fixture("terminal/custom-themes-and-highlighting-120x40.json")
}

/// The comparator's syntax-highlight variable, and Ryuzi's name for it (ADR 0004).
const SYNTAX_VARIABLE: (&str, &str) = ("CLAUDE_CODE_SYNTAX_HIGHLIGHT", "RYUZI_SYNTAX_HIGHLIGHT");

/// As [`assert_shot`] for a shot of the custom themes fixture: `{profile}` is Ryuzi's profile
/// folder, and the comparator's syntax-highlight variable is Ryuzi's. A row whose text one of
/// them changes is compared over Ryuzi's own cells, each cell that shows a glyph taking the
/// style of the fixture's first styled cell of that row.
fn assert_custom_shot(screen: &Json, shot: &Json, profile: &std::path::Path, context: &str) {
    let profile = profile.display().to_string();
    let Json::Object(members) = &shot["rows"] else {
        panic!("{context}: rows")
    };
    let mut respelled = Vec::new();
    let mut rows = Vec::new();
    for (index, text) in members {
        let text = text.str();
        if text.contains("{profile}") || text.contains(SYNTAX_VARIABLE.0) {
            respelled.push(index.parse::<usize>().unwrap());
        }
        let text = text
            .replace("{profile}", &profile)
            .replace(SYNTAX_VARIABLE.0, SYNTAX_VARIABLE.1);
        rows.push((index.clone(), Json::String(text)));
    }
    let Json::Object(mut ryuzi) = shot.clone() else {
        panic!("{context}: shot")
    };
    for (key, value) in &mut ryuzi {
        if key == "rows" {
            *value = Json::Object(rows.clone());
        }
    }
    let ryuzi = Json::Object(ryuzi);
    assert_shot(screen, &ryuzi, &respelled, context);
    for index in respelled {
        let actual = row(screen, index);
        let expected = expected_text(index, ryuzi["rows"][index.to_string().as_str()].str());
        assert_eq!(actual, expected, "{context}: row {index}");
        let style = fixture_cells(shot, index)
            .into_iter()
            .find(|cell| !cell.is_empty())
            .unwrap_or_default();
        let cells: Vec<String> = actual
            .chars()
            .chain(std::iter::repeat(' '))
            .take(SIZE.0)
            .map(|c| {
                if c == ' ' {
                    String::new()
                } else {
                    style.clone()
                }
            })
            .collect();
        assert_eq!(
            cell_styles(screen, index),
            cells,
            "{context}: styles of row {index}: {actual:?}"
        );
    }
}

/// A fixture launch's steps: for each shot, the text or keys that took it there, under the
/// shot's step name; a key the fixture repeats (`downs`) is sent that many times.
fn recorded_steps(shots: &[Json]) -> Vec<Step> {
    let mut steps = Vec::new();
    for shot in shots {
        let label = shot["step"].str();
        let input = &shot["input"];
        if let Some(typed) = input.get("text") {
            match input.get("keys") {
                // As the recording, 0.5 s between the text and its key.
                Some(_) => steps.extend([
                    text(&format!("type-{label}"), typed.str()),
                    sleep(&format!("typed-{label}"), 500),
                ]),
                None => {
                    steps.push(text(label, typed.str()));
                    continue;
                }
            }
        }
        let count = input
            .get("downs")
            .map_or(1, |downs| downs.integer() as usize);
        let names: Vec<String> = input["keys"]
            .strings()
            .into_iter()
            .map(|name| match name.as_str() {
                "Escape" => "Esc".to_owned(),
                _ => name,
            })
            .collect();
        let names: Vec<&str> = (0..count)
            .flat_map(|_| names.iter().map(String::as_str))
            .collect();
        match input.get("waitFor") {
            Some(shown) => {
                steps.push(keys(&format!("send-{label}"), &names));
                steps.push(wait_for(label, shown.str()));
            }
            None => steps.push(keys(label, &names)),
        }
    }
    steps
}

/// The profile's themes folder, by file name.
fn themes_folder(probe: &Probe) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(probe.profile.join("themes"))
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// AC2 (a): 'New custom theme…', the name my-theme, autoAccept set to #ff0000 and saved, Esc:
/// the rows and styles of every step, then the theme file and the `theme` setting (AS4); after a
/// relaunch, the picker, Ctrl+E on the saved theme's row and Esc twice.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_custom_theme_is_made_saved_and_chosen_from_the_picker() {
    let fixture = custom_fixture();
    let case = &fixture["newCustomTheme"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    for (launch_name, shots) in [
        ("launch", case["launch"].array()),
        ("relaunch", case["relaunch"].array()),
    ] {
        let mut steps = start();
        steps.extend(recorded_steps(shots));
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &steps, &[]);
        for shot in shots {
            let label = shot["step"].str();
            let context = format!("{launch_name} {label}");
            assert_custom_shot(capture.screen(label), shot, &probe.profile, &context);
        }
        assert_eq!(themes_folder(&probe), case["themesFolderAfter"].strings());
        assert_eq!(
            fs::read_to_string(probe.profile.join(r"themes\my-theme.json")).unwrap(),
            case["themeFileAfter"].str(),
            "{launch_name}: the theme file"
        );
        assert_eq!(
            fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
            case["settingsAfter"].str(),
            "{launch_name}: settings.json"
        );
    }
    probe.assert_no_provider_request();
}

/// AC2 (b): Ctrl+E on a built-in theme's row does nothing; Esc then closes the picker, and the
/// settings file is unchanged (AS4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_e_on_a_built_in_theme_does_nothing() {
    let fixture = custom_fixture();
    let case = &fixture["ctrlEBuiltIn"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    let shots = case["steps"].array();
    let mut steps = start();
    steps.extend(open_picker());
    steps.extend(recorded_steps(shots));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &[]);
    for shot in shots {
        let label = shot["step"].str();
        assert_custom_shot(capture.screen(label), shot, &probe.profile, label);
    }
    assert_eq!(
        fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
        case["settingsAfter"].str()
    );
    assert!(themes_folder(&probe).is_empty());
}

/// The names of the fixture's theme files, in the order [`seed_themes`] writes them.
const SEEDED: [&str; 3] = ["good.json", "bad.json", "big.json"];

/// Writes the fixture's themes folder: a valid file, one of invalid JSON and one larger than
/// 262144 bytes.
fn seed_themes(probe: &Probe, seeded: &Json) {
    let folder = probe.dir(r"profile\themes");
    fs::write(folder.join(SEEDED[0]), seeded[SEEDED[0]].to_text()).unwrap();
    fs::write(folder.join(SEEDED[1]), seeded[SEEDED[1]]["text"].str()).unwrap();
    let big = seeded[SEEDED[2]]["text"]
        .str()
        .replace("<262200 x>", &"x".repeat(262_200));
    assert!(big.len() > 262_144);
    fs::write(folder.join(SEEDED[2]), big).unwrap();
}

/// AC2 (c): of a themes folder with a valid file, a file of invalid JSON and a file larger than
/// 256 KB, the picker lists the valid one; Ctrl+E on it opens the editor in its base's colours
/// with only its valid override; the files are left as they were (AS4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_themes_folder_lists_only_the_files_that_read() {
    let fixture = custom_fixture();
    let case = &fixture["themesFolder"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    seed_themes(&probe, &case["themesFolder"]);
    let files = || -> Vec<Vec<u8>> {
        SEEDED
            .iter()
            .map(|name| fs::read(probe.profile.join("themes").join(name)).unwrap())
            .collect()
    };
    let before = files();
    for (launch_name, shots, opened) in [
        ("folder", case["steps"].array(), false),
        ("edit", case["edit"]["steps"].array(), true),
    ] {
        let mut steps = start();
        if opened {
            steps.extend(open_picker());
        }
        steps.extend(recorded_steps(shots));
        steps.push(keys("close", &["Esc"]));
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &steps, &[]);
        for shot in shots {
            let label = shot["step"].str();
            let context = format!("{launch_name} {label}");
            assert_custom_shot(capture.screen(label), shot, &probe.profile, &context);
        }
    }
    assert!(before == files(), "the theme files changed");
    probe.assert_no_provider_request();
}

/// AC3 (d): Ctrl+T in the picker once, twice, and from `syntaxHighlightingDisabled` true: the
/// syntax line and the preview's styles, and the settings file, written at once and kept by Esc
/// (AS4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_t_turns_syntax_highlighting_off_and_on() {
    let fixture = custom_fixture();
    for case in &fixture["syntaxToggle"].array()[..3] {
        let name = case["case"].str();
        let probe = Probe::new();
        let ws = workspace(&probe);
        if case["userSettings"]
            .get("syntaxHighlightingDisabled")
            .is_some()
        {
            probe.write_settings(&SETTINGS.replace(
                "\"disable\"\n",
                "\"disable\",\n  \"syntaxHighlightingDisabled\": true\n",
            ));
        }
        assert_eq!(probe.settings(), case["userSettings"], "{name}: the seed");
        let shots = case["steps"].array();
        let mut steps = start();
        steps.extend(recorded_steps(shots));
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &steps, &[]);
        for shot in shots {
            let label = shot["step"].str();
            let context = format!("{name}: {label}");
            assert_custom_shot(capture.screen(label), shot, &probe.profile, &context);
        }
        assert_eq!(
            fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
            case["settingsAfter"].str(),
            "{name}: settings.json"
        );
    }
}

/// AC3 (e): `RYUZI_SYNTAX_HIGHLIGHT=false` turns highlighting off, the syntax line names the
/// variable, and Ctrl+T changes nothing (AS4: the settings file is unchanged).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_syntax_highlight_variable_turns_highlighting_off() {
    let fixture = custom_fixture();
    let case = &fixture["syntaxToggle"][3];
    assert_eq!(case["env"][SYNTAX_VARIABLE.0].str(), "false");
    let probe = Probe::new();
    let ws = workspace(&probe);
    let shots = case["steps"].array();
    let mut steps = start();
    steps.extend(recorded_steps(shots));
    steps.extend(exit_by_ctrl_c_twice());
    let variable = [(SYNTAX_VARIABLE.1, "false".to_owned())];
    let capture = launch(&probe, &ws, &steps, &variable);
    for shot in shots {
        let label = shot["step"].str();
        assert_custom_shot(capture.screen(label), shot, &probe.profile, label);
    }
    assert_eq!(
        fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
        case["settingsAfter"].str()
    );
}

/// AC3: with `syntaxHighlightingDisabled` true and no key pressed, a reply's code block shows its
/// language name, dim, on its first row and draws its code with no style
/// (codeHighlighting.variants[off], rust), and the changed rows of an Edit's diff carry no
/// foreground colour on their code.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn without_highlighting_a_code_block_names_its_language() {
    let fixture = custom_fixture();
    let code = &fixture["codeHighlighting"];
    let variant = code["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == "off")
        .unwrap();
    let block = &code["blocks"][0];
    assert_eq!(block["language"].str(), "rust");
    let shot = &variant["steps"][0];
    let edit = &code["edits"][0];
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(
        "{\n  \"theme\": \"dark\",\n  \"syntaxHighlightingDisabled\": true,\n  \"disableAutoMode\": \"disable\"\n}",
    );
    let file = ws.join(edit["file"].str());
    fs::write(&file, edit["before"].str()).unwrap();
    let root = probe.dir("mock");
    let reply = format!("```rust\n{}\n```\n\nDone rust.", block["code"].str());
    let path = common::json::quote(&file.display().to_string());
    let edited = format!(
        r#"{{"file_path":{path},"old_string":{},"new_string":{}}}"#,
        common::json::quote(edit["old_string"].str()),
        common::json::quote(edit["new_string"].str())
    );
    let scripts = [
        text_script("msg_code", &reply),
        tool_use_script(
            "msg_read",
            "toolu_read",
            "Read",
            &format!(r#"{{"file_path":{path}}}"#),
        ),
        tool_use_script("msg_edit", "toolu_edit", "Edit", &edited),
        text_script("msg_edited", "Edited rs."),
    ];
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (n, script) in scripts.iter().enumerate() {
        let path = root.join(format!("script-{n}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = start();
    steps.extend([
        text("type-rust", "Show rust."),
        keys("send-rust", &["Enter"]),
        wait_for("replied-rust", "Done rust."),
        wait_for("rust", " · done "),
        text("type-edit", "Edit the rs file."),
        keys("send-edit", &["Enter"]),
        wait_for("replied-edit", "Edited rs."),
        wait_for("edit", " · done "),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    let capture =
        probe.launch_coloured(&["--allowedTools", "Read,Edit"], &ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    // The reply's rows, '● rust' and the code, as recorded (rows 8 to 16).
    let screen = capture.screen("rust");
    for index in 8..=16 {
        let expected = shot["rows"]
            .get(&index.to_string())
            .map_or(String::new(), |text| text.str().to_owned());
        assert_eq!(row(screen, index), expected, "reply row {index}");
        assert_eq!(
            cell_styles(screen, index),
            fixture_cells(shot, index),
            "styles of reply row {index}"
        );
    }
    let screen = capture.screen("edit");
    let changed: Vec<usize> = (0..SIZE.1)
        .filter(|&index| {
            let text = row(screen, index);
            text.contains("let x = add(1, 2);") || text.contains("let total: i32")
        })
        .collect();
    assert_eq!(changed.len(), 2, "the diff's changed rows");
    for index in changed {
        let text = row(screen, index);
        let code = text[..text.find("let ").unwrap()].chars().count();
        for (column, cell) in cell_styles(screen, index).iter().enumerate().skip(code) {
            assert!(
                !cell.split(',').any(|attr| attr.starts_with("fg=")),
                "diff row {index} column {column}: {cell}"
            );
        }
    }
}

/// A custom theme that gives every token a colour of its own (customOverrides): the frame, the
/// picker and its preview with highlighting on and off, Ctrl+E, Tab resetting the first token
/// and a typed filter in the editor, Esc choosing the theme, then a prompt with a Write call and
/// a reply, each in the colours of the tokens the comparator drew them with; the theme file after
/// Tab and the settings file (AS4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_custom_theme_draws_the_frame_in_its_colours() {
    let fixture = custom_fixture();
    let case = &fixture["customOverrides"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings("{\n  \"theme\": \"custom:over\",\n  \"disableAutoMode\": \"disable\"\n}");
    assert_eq!(probe.settings(), case["userSettings"]);
    let folder = probe.dir(r"profile\themes");
    fs::write(folder.join("over.json"), case["themeFile"].to_text()).unwrap();
    let root = probe.dir("mock");
    let input = format!(
        r#"{{"file_path":{},"content":"one\ntwo\n"}}"#,
        common::json::quote(&ws.join("note.txt").display().to_string())
    );
    let scripts = [
        tool_use_script("msg_write", "toolu_write", "Write", &input),
        text_script("msg_wrote", "Wrote it."),
    ];
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (n, script) in scripts.iter().enumerate() {
        let path = root.join(format!("script-{n}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let shots = case["steps"].array();
    let (last, keyed) = shots[1..].split_last().unwrap();
    assert_eq!(last["step"].str(), "write");
    let mut steps = start();
    steps.extend(recorded_steps(keyed));
    steps.extend([
        text("type-write", "Write the note."),
        keys("send-write", &["Enter"]),
        wait_for("replied-write", "Wrote it."),
        wait_for("write", " · done "),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    for shot in shots {
        let label = shot["step"].str();
        assert_custom_shot(capture.screen(label), shot, &probe.profile, label);
    }
    assert_eq!(
        fs::read_to_string(folder.join("over.json")).unwrap(),
        case["themeFileAfter"].str()
    );
    assert_eq!(
        fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
        case["settingsAfter"].str()
    );
}
