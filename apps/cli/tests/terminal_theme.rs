//! The theme picker of /theme and the `theme` setting on a Windows pseudo console, driven through
//! `tools/conpty-capture` with `NO_COLOR` unset and checked against
//! fixtures/terminal/theme-picker-120x40.json after Ryuzi's identity substitutions (seams S2 and
//! S4): the rows and cell styles of the picker for each highlight, of the frame after Enter and
//! after a relaunch with the saved theme, `auto` under COLORFGBG, Esc, and the settings and
//! history files the profile keeps; and the composer's rules in the Session colour /color sets,
//! against fixtures/terminal/prompt-bar-colour-120x40.json.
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
#[path = "common/option_hover.rs"]
mod option_hover;

use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, header_row, keys, resize, row, substitute, text, wait_for,
    wait_for_rows, wait_gone, Capture, Probe, Step, COMMAND, PRODUCT, VERSION,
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

/// Capture the start frame once the header and composer footer are visible.
fn start() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        wait_for("start", "? for shortcuts"),
    ]
}

/// Submit /theme once the composer shows it, then wait for the picker.
fn open_picker() -> Vec<Step> {
    vec![
        text("type", "/theme"),
        wait_for("typed", "/theme"),
        keys("open", &["Enter"]),
        wait_for("picker", PICKER),
    ]
}

/// The picker is gone and the composer has the keys again. A Ctrl+C that
/// reaches a picker still open asks before cancelling it instead of exiting.
fn closed() -> [Step; 2] {
    [
        wait_gone("esc-gone", PICKER),
        wait_for("esc-back", "for shortcuts"),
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
        steps.extend(closed());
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
        steps.extend(closed());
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
        steps.extend(closed());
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
    steps.extend(closed());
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

/// Case `name` of fixtures/terminal/option-hover-120x40.json: the picker's option under the
/// pointer, after each recorded gesture. `settings` and `variable` are the case's own.
fn pointed(name: &str, settings: &str, variable: Option<&'static str>) -> Capture {
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(settings);
    let mut steps = start();
    steps.extend(open_picker());
    steps.extend(option_hover::gestures(name));
    steps.push(keys("esc", &["Esc"]));
    steps.extend(closed());
    steps.extend(exit_by_ctrl_c_twice());
    let extra: Vec<_> = (variable.into_iter())
        .map(|name| (name, "1".to_owned()))
        .collect();
    let capture = match name.ends_with("-mono") {
        true => probe.launch_with(&[], &ws, SIZE, &steps, &extra),
        false => probe.launch_coloured(&[], &ws, SIZE, &steps, &extra),
    };
    assert_eq!(capture.exit_code(), 0, "{name}");
    option_hover::check(name, &capture);
    // Neither the pointer nor a click without clicks saves a theme.
    let saved = fs::read_to_string(probe.profile.join("settings.json")).unwrap();
    assert_eq!(saved, settings, "{name}");
    probe.assert_no_provider_request();
    capture
}

/// R22: the theme under the pointer, with colours and without.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_pointer_marks_the_theme_under_it() {
    for name in ["theme", "theme-mono"] {
        let capture = pointed(name, SETTINGS, None);
        assert!(capture.mouse_modes().contains(&"h1003".to_owned()));
    }
}

/// R22: the classic renderer asks for no mouse report and marks nothing. Without clicks Ryuzi asks
/// for no motion, so a terminal sends none; one written to its input marks the theme as recorded,
/// and a click chooses none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_pointer_marks_no_theme_in_classic_and_is_not_followed_without_clicks() {
    let classic = SETTINGS.replacen('{', "{\n  \"tui\": \"default\",", 1);
    for name in ["theme-classic", "theme-classic-mono"] {
        let capture = pointed(name, &classic, None);
        let set = |mode: &String| mode.starts_with('h');
        assert!(!capture.mouse_modes().iter().any(set), "{name}");
    }
    for name in ["theme-clicksoff", "theme-clicksoff-mono"] {
        let capture = pointed(name, SETTINGS, Some("RYUZI_DISABLE_MOUSE_CLICKS"));
        let mut modes = capture.mouse_modes();
        modes.retain(|mode| mode.starts_with('h'));
        modes.dedup();
        assert_eq!(modes[..2], ["h1000", "h1006"], "{name}");
        let motion = |mode: &String| mode == "h1002" || mode == "h1003";
        assert!(!modes.iter().any(motion), "{name}: {modes:?}");
    }
}

/// fixtures/terminal/custom-themes-and-highlighting-120x40.json.
fn custom_fixture() -> Json {
    common::fixture("terminal/custom-themes-and-highlighting-120x40.json")
}

/// The comparator's syntax-highlight variable, and Ryuzi's name for it (ADR 0004).
const SYNTAX_VARIABLE: (&str, &str) = ("CLAUDE_CODE_SYNTAX_HIGHLIGHT", "RYUZI_SYNTAX_HIGHLIGHT");

/// A row of the custom themes fixture with Ryuzi's `profile` folder for `{profile}` and Ryuzi's
/// name for the comparator's syntax-highlight variable.
fn custom_text(text: &str, profile: &std::path::Path) -> String {
    text.replace("{profile}", &profile.display().to_string())
        .replace(SYNTAX_VARIABLE.0, SYNTAX_VARIABLE.1)
}

/// As [`assert_shot`] for a shot of the custom themes fixture, its rows as [`custom_text`] gives
/// them. A row that this changes is compared over Ryuzi's own cells, each cell that shows a glyph
/// taking the style of the fixture's first styled cell of that row.
fn assert_custom_shot(screen: &Json, shot: &Json, profile: &std::path::Path, context: &str) {
    let Json::Object(members) = &shot["rows"] else {
        panic!("{context}: rows")
    };
    let mut respelled = Vec::new();
    let mut rows = Vec::new();
    for (index, recorded) in members {
        let text = custom_text(recorded.str(), profile);
        if text != recorded.str() {
            respelled.push(index.parse::<usize>().unwrap());
        }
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

/// A fixture launch's steps: for each shot, the text or keys that took it there, then the wait
/// for the shot's whole screen under the shot's step name; a key the fixture repeats (`downs`) is
/// sent that many times. A key that the recording shows changing nothing has no frame of its own:
/// the quiet after its `send-` step is all there is to wait for.
fn recorded_steps(shots: &[Json], profile: &std::path::Path) -> Vec<Step> {
    let mut steps = Vec::new();
    for shot in shots {
        let label = shot["step"].str();
        let screen: Vec<(usize, String)> = (0..SIZE.1)
            .map(|index| {
                let recorded = shot["rows"].get(&index.to_string());
                let text = recorded.map_or(String::new(), |text| custom_text(text.str(), profile));
                (index, expected_text(index, &text))
            })
            .collect();
        let input = &shot["input"];
        if let Some(typed) = input.get("text") {
            steps.push(text(&format!("type-{label}"), typed.str()));
            if input.get("keys").is_none() {
                steps.push(wait_for_rows(label, &screen, SIZE.1));
                continue;
            }
            steps.push(wait_for(&format!("typed-{label}"), typed.str()));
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
        steps.push(keys(&format!("send-{label}"), &names));
        steps.push(wait_for_rows(label, &screen, SIZE.1));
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
        steps.extend(recorded_steps(shots, &probe.profile));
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
    steps.extend(recorded_steps(shots, &probe.profile));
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
        steps.extend(recorded_steps(shots, &probe.profile));
        steps.push(keys("close", &["Esc"]));
        steps.extend(closed());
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
        steps.extend(recorded_steps(shots, &probe.profile));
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
    steps.extend(recorded_steps(shots, &probe.profile));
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
/// (codeHighlighting.variants[off], rust). The Edit uses the theme's text and diff colours.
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
    // The Update's rows in the theme's text and diff colours, its changed words marked
    // (`edit-rs`, rows 24 to 30).
    let edit_shot = &variant["steps"][12];
    assert_eq!(edit_shot["step"].str(), "edit-rs");
    assert_edit_rows(capture.screen("edit"), edit_shot, "lib.rs", "off edit-rs");
}

/// The last row of `screen` that is `text`.
fn last_row_of(screen: &Json, text: &str) -> Option<usize> {
    (0..SIZE.1).rev().find(|&index| row(screen, index) == text)
}

/// Keep the attributes of spaces too, including the padding after the code.
fn edit_cells(screen: &Json, index: usize) -> Vec<String> {
    let mut cells = vec![String::new(); SIZE.0];
    for run in screen["styles"].array() {
        if run[0].integer() as usize == index {
            cells[run[1].integer() as usize..run[2].integer() as usize]
                .fill(run[3].str().to_owned());
        }
    }
    cells
}

fn compare_edit_foreground(style: &str, blank: bool) -> bool {
    !blank
        || style
            .split(',')
            .any(|attr| matches!(attr, "inverse" | "underline" | "strike"))
}

#[test]
fn edit_foregrounds_include_visibly_styled_spaces() {
    assert!(compare_edit_foreground("fg=7", false));
    assert!(!compare_edit_foreground("dim,fg=7", true));
    for style in ["inverse,fg=7", "underline,fg=7", "strike,fg=7"] {
        assert!(compare_edit_foreground(style, true), "{style}");
    }
}

/// The rows of the Update of `file` on `screen` against the recording's `shot`: from the row
/// after its result row to its last diff row. Compare backgrounds and attributes even on
/// spaces, and foregrounds on every glyph, syntax colours included. Report raw foreground
/// differences too, including the blank cells that vary with preceding frames on conhost (R4).
fn assert_edit_rows(screen: &Json, shot: &Json, file: &str, context: &str) {
    let header = format!("● Update({file})");
    let recorded_rows = |index: usize| {
        shot["rows"]
            .get(&index.to_string())
            .map_or(String::new(), |text| text.str().to_owned())
    };
    let recorded_header = (0..SIZE.1)
        .rev()
        .find(|&index| recorded_rows(index) == header)
        .unwrap_or_else(|| panic!("{context}: the recorded {header}"));
    let header_at = last_row_of(screen, &header).unwrap_or_else(|| panic!("{context}: {header}"));
    assert!(recorded_rows(recorded_header + 1).starts_with("  ⎿ \u{a0}Added "));
    let mut compared = 0;
    for offset in 2.. {
        let recorded = recorded_header + offset;
        let expected = recorded_rows(recorded);
        if !expected.starts_with("     ") || expected.trim().is_empty() {
            break;
        }
        let index = header_at + offset;
        let actual = row(screen, index);
        assert_eq!(actual, expected, "{context}: row {index}");
        let captured = edit_cells(screen, index);
        let wanted = edit_cells(shot, recorded);
        let mut start = 0;
        while start < SIZE.0 {
            let mut end = start + 1;
            while end < SIZE.0 && wanted[end] == wanted[start] && captured[end] == captured[start] {
                end += 1;
            }
            if wanted[start] != captured[start] {
                eprintln!(
                    "{context} row {recorded} {start}..{end} expected {:?} actual {:?}",
                    wanted[start], captured[start]
                );
            }
            start = end;
        }
        let text: Vec<char> = expected.chars().collect();
        for (column, (actual, expected)) in captured.iter().zip(&wanted).enumerate() {
            let blank = matches!(text.get(column), None | Some(' '));
            let compare_fg = compare_edit_foreground(expected, blank);
            let keep = |attr: &&str| !attr.is_empty() && (compare_fg || !attr.starts_with("fg="));
            assert_eq!(
                actual.split(',').filter(keep).collect::<Vec<_>>(),
                expected.split(',').filter(keep).collect::<Vec<_>>(),
                "{context} row {recorded} column {column}: expected {expected:?}, got {actual:?}"
            );
        }
        compared += 1;
    }
    assert!(compared >= 6, "{context}: {compared} diff rows");
}

/// Case (f): an Update of a .rs, a .ts and a .py file under each recorded variant, `dark`,
/// `light`, `dark-ansi`, `custom:my-theme` and `dark` with `syntaxHighlightingDisabled`: each
/// Update's rows in its recorded gutters, markers, line and word backgrounds, removed lines and
/// syntax colours of context and added code, and with highlighting off in its recorded colours
/// throughout (AS2).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn edit_results_take_their_recorded_backgrounds() {
    let fixture = custom_fixture();
    let code = &fixture["codeHighlighting"];
    let edits = code["edits"].array();
    for variant in code["variants"].array() {
        let name = variant["variant"].str();
        let probe = Probe::new();
        let ws = workspace(&probe);
        let settings = &variant["userSettings"];
        probe.write_settings(&settings.to_text());
        if name == "custom" {
            let folder = probe.dir(r"profile\themes");
            fs::write(
                folder.join("my-theme.json"),
                code["customThemeFile"].to_text(),
            )
            .unwrap();
        }
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        let mut steps = start();
        for (block, shot) in code["blocks"].array().iter().zip(variant["steps"].array()) {
            let language = block["language"].str();
            let input = &shot["input"];
            let done = input["waitFor"].str();
            let reply = format!("```{language}\n{}\n```\n\n{done}", block["code"].str());
            let path = root.join(format!("script-{language}.sse"));
            fs::write(&path, text_script(&format!("msg_{language}"), &reply)).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
            steps.extend([
                text(&format!("type-{language}"), input["text"].str()),
                keys(&format!("send-{language}"), &["Enter"]),
                wait_for(language, done),
            ]);
        }
        for (n, edit) in edits.iter().enumerate() {
            let file = ws.join(edit["file"].str());
            fs::write(&file, edit["before"].str()).unwrap();
            let path = common::json::quote(&file.display().to_string());
            let extension = edit["file"].str().rsplit('.').next().unwrap().to_owned();
            let edited = format!(
                r#"{{"file_path":{path},"old_string":{},"new_string":{}}}"#,
                common::json::quote(edit["old_string"].str()),
                common::json::quote(edit["new_string"].str())
            );
            let scripts = [
                tool_use_script(
                    &format!("msg_read_{n}"),
                    &format!("toolu_read_{n}"),
                    "Read",
                    &format!(r#"{{"file_path":{path}}}"#),
                ),
                tool_use_script(
                    &format!("msg_edit_{n}"),
                    &format!("toolu_edit_{n}"),
                    "Edit",
                    &edited,
                ),
                text_script(&format!("msg_edited_{n}"), &format!("Edited {extension}.")),
            ];
            for (m, script) in scripts.iter().enumerate() {
                let path = root.join(format!("script-{n}-{m}.sse"));
                fs::write(&path, script).unwrap();
                args.extend(["--queue-events".to_owned(), path.display().to_string()]);
            }
            steps.extend([
                text(
                    &format!("type-{extension}"),
                    &format!("Edit the {extension} file."),
                ),
                keys(&format!("send-{extension}"), &["Enter"]),
                wait_for(
                    &format!("edit-{extension}"),
                    &format!("Edited {extension}."),
                ),
            ]);
        }
        steps.extend(exit_by_ctrl_c_twice());
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let capture =
            probe.launch_coloured(&["--allowedTools", "Read,Edit"], &ws, SIZE, &steps, &extra);
        assert_eq!(capture.exit_code(), 0, "{name}");
        for (edit, shot) in edits.iter().zip(&variant["steps"].array()[12..]) {
            let file = edit["file"].str();
            let extension = file.rsplit('.').next().unwrap();
            let context = format!("{name} {}", shot["step"].str());
            let label = format!("edit-{extension}");
            assert_edit_rows(capture.screen(&label), shot, file, &context);
        }
    }
}

/// The attributes of a cell, in a fixed order; of a blank cell only those the recording
/// compares there, its background and inverse video (`normalizations`).
fn compared(cell: &str, blank: bool) -> String {
    let mut attributes: Vec<&str> = cell
        .split(',')
        .filter(|attr| {
            !attr.is_empty() && (!blank || attr.starts_with("bg=") || *attr == "inverse")
        })
        .collect();
    attributes.sort_unstable();
    attributes.join(",")
}

/// AC4 of ticket 64, case (f): the twelve replies under each recorded variant, `dark`, `light`,
/// `dark-ansi`, `custom:my-theme` and `dark` with `syntaxHighlightingDisabled`, each from its
/// bullet to its last code row against the latest reply of its step, text and cell styles,
/// spaces and the Go tabs included (AS2). A blank cell is compared by its background and
/// inverse video, as the recording's `normalizations` say: conhost leaves a foreground on a
/// blank cell that depends on the frames before, in the recording and in Ryuzi's captures alike.
/// Those raw foregrounds are printed; the drawn ones are checked at the frame
/// (`tui::tests::highlighting::replies_take_the_colours_case_f_records`).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn replies_take_their_recorded_colours() {
    assert_replies_as_recorded(&custom_fixture());
}

/// AC4 of ticket 77: the Cedar policy of fixtures/terminal/cedar-highlighting-120x40.json in its
/// `cedar` and its `cedarpolicy` fence, under `dark`, `light` and `dark` with
/// `syntaxHighlightingDisabled`, as [`replies_take_their_recorded_colours`] compares case (f):
/// text and cell styles from the bullet to the last code row, spaces included (AS2).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn cedar_replies_take_their_recorded_colours() {
    assert_replies_as_recorded(&common::fixture("terminal/cedar-highlighting-120x40.json"));
}

/// Each reply of `fixture`'s `codeHighlighting`, one launch per variant, from its bullet to its
/// last code row against the latest reply of its step: text and cell styles, a blank cell by
/// its background and inverse video.
fn assert_replies_as_recorded(fixture: &Json) {
    let code = &fixture["codeHighlighting"];
    let mut differences: Vec<String> = Vec::new();
    for variant in code["variants"].array() {
        let name = variant["variant"].str();
        let probe = Probe::new();
        let ws = workspace(&probe);
        probe.write_settings(&variant["userSettings"].to_text());
        if name == "custom" {
            let folder = probe.dir(r"profile\themes");
            fs::write(
                folder.join("my-theme.json"),
                code["customThemeFile"].to_text(),
            )
            .unwrap();
        }
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        let mut steps = start();
        let shots = variant["steps"].array();
        for (block, shot) in code["blocks"].array().iter().zip(shots) {
            let language = block["language"].str();
            let input = &shot["input"];
            let done = input["waitFor"].str();
            let reply = format!("```{language}\n{}\n```\n\n{done}", block["code"].str());
            let path = root.join(format!("script-{language}.sse"));
            fs::write(&path, text_script(&format!("msg_{language}"), &reply)).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
            steps.extend([
                text(&format!("type-{language}"), input["text"].str()),
                keys(&format!("send-{language}"), &["Enter"]),
                wait_for(language, done),
            ]);
        }
        steps.extend(exit_by_ctrl_c_twice());
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let capture = probe.launch_coloured(&[], &ws, SIZE, &steps, &extra);
        assert_eq!(capture.exit_code(), 0, "{name}");
        for (block, shot) in code["blocks"].array().iter().zip(shots) {
            let language = block["language"].str();
            let done = format!("  {}", shot["input"]["waitFor"].str());
            let recorded = |index: usize| {
                shot["rows"]
                    .get(&index.to_string())
                    .map_or(String::new(), |text| text.str().to_owned())
            };
            let prompt = (0..SIZE.1)
                .rev()
                .find(|&index| recorded(index).starts_with("❯ Show"))
                .unwrap();
            let first = prompt + 2;
            let end = (first..SIZE.1)
                .find(|&index| recorded(index) == done)
                .unwrap();
            let screen = capture.screen(language);
            let drawn_end =
                last_row_of(screen, &done).unwrap_or_else(|| panic!("{name} {language}: {done:?}"));
            for index in first..end - 1 {
                let at = drawn_end + index - end;
                let context = format!("{name} {language} row {index}");
                assert_eq!(row(screen, at), recorded(index), "{context}");
                let text: Vec<char> = recorded(index).chars().collect();
                let (drawn, wanted) = (edit_cells(screen, at), edit_cells(shot, index));
                for (column, (drawn, wanted)) in drawn.iter().zip(&wanted).enumerate() {
                    let blank = matches!(text.get(column), None | Some(' '));
                    if compared(drawn, false) != compared(wanted, false) {
                        eprintln!(
                            "{context} column {column}: recorded {wanted:?}, drawn {drawn:?}"
                        );
                    }
                    if compared(drawn, blank) != compared(wanted, blank) {
                        differences
                            .push(format!("{context} column {column}: {wanted:?} {drawn:?}"));
                    }
                }
            }
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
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
    steps.extend(recorded_steps(keyed, &probe.profile));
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

/// The recording of the colour variables: fixtures/terminal/colour-levels-120x40.json.
fn levels_fixture() -> Json {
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
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend([
        text("type-reply", "Show the styles."),
        keys("send-reply", &["Enter"]),
        wait_for("reply", "STYLE_REPLY_END"),
        wait_for("reply-done", " · done "),
        text("type-edit", "Edit the note."),
        keys("send-edit", &["Enter"]),
        wait_for("final", "STYLE_DONE"),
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
fn is_colour(attribute: &str) -> bool {
    attribute.starts_with("fg=") || attribute.starts_with("bg=")
}

/// AC2 for the launches of `group`: the level the test states, then the rows and the foreground
/// and background colours of every cell of Ryuzi's frame against the recording's.
fn colour_group(group: &str) {
    let fixture = levels_fixture();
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
        assert_shot_of(&screen, &shot, &[], case, is_colour);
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
    let fixture = levels_fixture();
    let colours = |case: &str| -> Vec<Vec<String>> {
        let shot = &colour_launch(&fixture, case)["final"];
        (0..SIZE.1)
            .map(|index| {
                let mut cells: Vec<String> = fixture_cells(shot, index)
                    .into_iter()
                    .map(|cell| {
                        let kept: Vec<&str> = cell.split(',').filter(|a| is_colour(a)).collect();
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
    let fixture = levels_fixture();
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

/// fixtures/terminal/prompt-bar-colour-120x40.json: /color and the composer's rules.
fn colour_fixture() -> Json {
    common::fixture("terminal/prompt-bar-colour-120x40.json")
}

/// The notice /color gives for `name`.
fn colour_notice(name: &str) -> String {
    match name {
        "default" => "Session color reset to default".to_owned(),
        _ => format!("Session color set to: {name}"),
    }
}

/// Submit /color once the draft appears, then wait for its notice.
fn colour(label: &str, argument: &str, notice: &str) -> Vec<Step> {
    let line = match argument {
        "" => "/color".to_owned(),
        _ => format!("/color {argument}"),
    };
    vec![
        text(&format!("type-{label}"), &line),
        wait_for(&format!("typed-{label}"), &line),
        keys(&format!("submit-{label}"), &["Enter"]),
        wait_for(label, notice),
    ]
}

/// The cells of the fixture's `row` in `shot`, at the shot's own width, as [`cell_styles`] gives
/// Ryuzi's.
fn shot_cells(shot: &Json, index: usize) -> Vec<String> {
    let columns = shot["size"]["columns"].integer() as usize;
    let text = shot["rows"]
        .get(&index.to_string())
        .map_or(String::new(), |text| {
            text.str().replace("{ruleFullWidth}", &"─".repeat(columns))
        });
    let mut rows = vec!["\"\"".to_owned(); index];
    rows.push(common::json::quote(&text));
    let screen = Json::parse(&format!(
        r#"{{"size": {{"columns": {columns}}}, "rows": [{}], "styles": {}}}"#,
        rows.join(", "),
        shot["styles"].to_text()
    ));
    cell_styles(&screen, index)
}

/// [`assert_shot`] for a frame with /color lines in the transcript, a command line's cells to
/// the right edge: its background ends one cell after its text, as recorded (R76).
/// Skip the timed effort notice above the composer (row 35). In the recording it is still
/// visible when the blue answer appears and gone by the later blue snapshot.
fn assert_colour_shot(screen: &Json, shot: &Json, context: &str) {
    let Json::Object(rows) = &shot["rows"] else {
        panic!("rows")
    };
    let lines: Vec<usize> = rows
        .iter()
        .filter(|(_, text)| text.str().starts_with("❯ /"))
        .map(|(index, _)| index.parse().unwrap())
        .collect();
    let mut skipped = lines.clone();
    skipped.push(35);
    assert_shot(screen, shot, &skipped, context);
    for index in lines {
        let text = shot["rows"][index.to_string().as_str()].str();
        assert_eq!(row(screen, index), text, "{context}: row {index}");
        assert_eq!(
            cell_styles(screen, index),
            shot_cells(shot, index),
            "{context}: styles of row {index}"
        );
    }
}

/// The composer's rules and the prompt row between them, which a width does not move from the
/// bottom: their text and their cells' styles. After the resize the comparator's prompt row
/// holds '❯' and a space where it drew U+00A0 before, which looks the same.
fn assert_bar(screen: &Json, shot: &Json, context: &str) {
    let rows = shot["size"]["rows"].integer() as usize;
    let columns = shot["size"]["columns"].integer() as usize;
    for index in rows - 4..=rows - 2 {
        let expected = shot["rows"][index.to_string().as_str()]
            .str()
            .replace("{ruleFullWidth}", &"─".repeat(columns));
        assert_eq!(
            row(screen, index).replace('\u{a0}', " ").trim_end(),
            expected.trim_end(),
            "{context}: row {index}"
        );
        assert_eq!(
            cell_styles(screen, index),
            shot_cells(shot, index),
            "{context}: styles of row {index}"
        );
    }
}

/// The record kinds the comparator's Session file and Ryuzi's share, in file order: each
/// agent-color record that a /color wrote before its command (the comparator writes it again
/// with its other metadata at moments that vary from run to run, which are left out), the
/// /color command, and the prompts and replies.
fn colour_records(records: &[Json]) -> Vec<String> {
    let mut kinds = Vec::new();
    for (at, record) in records.iter().enumerate() {
        let kind = match record["type"].str() {
            "agent-color" => {
                let next = records.get(at + 1).map(Json::to_text);
                if !next.is_some_and(|next| next.contains("/color")) {
                    continue;
                }
                format!("agent-color {}", record["agentColor"].str())
            }
            "system" if record.get("subtype").map(Json::str) == Some("local_command") => {
                // The comparator writes the command's name and its output as two records,
                // Ryuzi one with the line.
                let text = record.to_text();
                if text.contains("local-command-stdout") {
                    continue;
                }
                match record.get("line") {
                    Some(line) => format!("command {}", line.str()),
                    None => format!(
                        "command /color {}",
                        text.split("<command-args>")
                            .nth(1)
                            .and_then(|rest| rest.split("</command-args>").next())
                            .unwrap()
                    ),
                }
            }
            "user" | "assistant" => {
                let text = record.get("text").map_or_else(
                    || record["message"]["content"].to_text(),
                    |text| text.str().to_owned(),
                );
                match ["Say it.", "COLOR_REPLY_1", "COLOR_REPLY_2"]
                    .into_iter()
                    .find(|word| text.contains(word))
                {
                    Some(word) => format!("{} {word}", record["type"].str()),
                    None => continue,
                }
            }
            _ => continue,
        };
        kinds.push(kind);
    }
    kinds
}

/// The records of the profile's only Session file, and the file's name.
fn session_file(probe: &Probe) -> (String, Vec<Json>) {
    let mut files = Vec::new();
    for project in fs::read_dir(probe.profile.join("projects")).unwrap() {
        for entry in fs::read_dir(project.unwrap().path()).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_some_and(|extension| extension == "jsonl")
            {
                files.push(path);
            }
        }
    }
    assert_eq!(files.len(), 1, "Session files: {files:?}");
    let records = fs::read_to_string(&files[0])
        .unwrap()
        .lines()
        .map(Json::parse)
        .collect();
    let stem = files[0].file_stem().unwrap().to_string_lossy().into_owned();
    (stem, records)
}

/// R31 AC2: /color with each name of the list, then default: the transcript's line and notice
/// and the composer's rules in the colour the recording shows, under the auto theme; at AS4 an
/// agent-color record before each /color's command.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn color_names_set_the_prompt_bar_colour() {
    let fixture = colour_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = start();
    for shot in fixture["colors"].array() {
        let name = shot["step"].str();
        steps.extend(colour(name, name, &colour_notice(name)));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &[]);
    assert_shot(capture.screen("start"), &fixture["start"], &[], "start");
    for shot in fixture["colors"].array() {
        let name = shot["step"].str();
        assert_colour_shot(capture.screen(name), shot, name);
    }
    probe.assert_no_provider_request();
    let (id, records) = session_file(&probe);
    assert_eq!(
        colour_records(&records),
        colour_records(fixture["colorsSession"].array())
    );
    for record in records.iter().filter(|r| r["type"].str() == "agent-color") {
        assert_eq!(record["sessionId"].str(), id);
    }
}

/// R31 AC2: /color with no argument names one colour of the list and draws the rules in it; at
/// 80x24 the rules keep the colour over the narrower width.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn color_without_a_name_and_at_80_columns() {
    let fixture = colour_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = start();
    steps.extend(colour("noarg", "", "Session color set to: "));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &[]);
    let screen = capture.screen("noarg");
    let recorded = &fixture["noArgument"][0];
    let notice = row(screen, 7);
    let name = notice
        .strip_prefix("  ⎿ \u{a0}Session color set to: ")
        .unwrap_or_else(|| panic!("notice: {notice:?}"));
    assert!(
        ["red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan"].contains(&name),
        "{name}"
    );
    assert_eq!(row(screen, 6), recorded["rows"]["6"].str());
    for index in [6, 7] {
        assert_eq!(
            cell_styles(screen, index)[..5],
            shot_cells(recorded, index)[..5],
            "styles of row {index}"
        );
    }
    let rule = fixture["barByTheme"]["auto"][name].str();
    for index in [36, 38] {
        assert_eq!(cell_styles(screen, index), vec![rule.to_owned(); SIZE.0]);
    }

    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = start();
    steps.extend(colour("blue", "blue", &colour_notice("blue")));
    steps.push(resize("resize", 80, 24));
    steps.push(wait_for("w80", &colour_notice("blue")));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &[]);
    let [wide, narrow] = fixture["width"].array() else {
        panic!("width")
    };
    assert_colour_shot(capture.screen("blue"), wide, "blue at 120x40");
    assert_bar(capture.screen("w80"), narrow, "blue at 80x24");
}

/// R31 AC3: a colour set before a Turn is back after a relaunch with --continue, and the
/// Session file carries the agent-color record the recording shows, at AS4 after each exit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn continue_brings_the_colour_back() {
    let fixture = colour_fixture();
    let case = &fixture["continue"];
    let probe = Probe::new();
    let ws = workspace(&probe);
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for n in 1..=2 {
        let reply = root.join(format!("reply-{n}.sse"));
        fs::write(
            &reply,
            text_script(&format!("msg_reply_{n}"), &format!("COLOR_REPLY_{n}")),
        )
        .unwrap();
        args.extend(["--queue-events".to_owned(), reply.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let url = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let said = |label: &str, reply: &str| {
        vec![
            text(&format!("type-{label}"), "Say it."),
            keys(&format!("send-{label}"), &["Enter"]),
            wait_for(&format!("replied-{label}"), reply),
            wait_for(label, " · done "),
        ]
    };
    let mut steps = start();
    steps.extend(colour("green", "green", &colour_notice("green")));
    steps.extend(said("reply-1", "COLOR_REPLY_1"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &url);
    let shots = case["launch"].array();
    assert_colour_shot(capture.screen("green"), &shots[0], "green");
    assert_colour_shot(capture.screen("reply-1"), &shots[1], "reply-1");
    let (id, records) = session_file(&probe);
    assert_eq!(
        colour_records(&records),
        colour_records(case["sessionAfterLaunch"].array()),
        "after the first launch"
    );

    let mut steps = start();
    steps.extend(said("reply-2", "COLOR_REPLY_2"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_coloured(
        &["--continue"],
        &ws,
        SIZE,
        &steps,
        &[url[0].clone(), ("ANTHROPIC_MODEL", MODEL.to_owned())],
    );
    assert_eq!(capture.exit_code(), 0);
    let shots = case["relaunch"]["shots"].array();
    assert_colour_shot(capture.screen("start"), &shots[0], "relaunch start");
    assert_colour_shot(capture.screen("reply-2"), &shots[1], "reply-2");
    let (relaunched, records) = session_file(&probe);
    assert_eq!(relaunched, id);
    assert_eq!(
        colour_records(&records),
        colour_records(case["sessionAfterRelaunch"].array()),
        "after the relaunch"
    );
    for record in records.iter().filter(|r| r["type"].str() == "agent-color") {
        assert_eq!(record["sessionId"].str(), id);
    }
}

/// Each press starts in a fresh process so no previous hint can satisfy a wait.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_dialog_cancellation() {
    use common::shell::quick;

    let fixture = common::fixture("terminal/dialog-cancellation-120x40.json");
    for (name, guide) in [
        ("colour-theme-fullscreen", 39),
        ("colour-theme-classic", 28),
    ] {
        let case = &fixture["expected"][name];
        let frames = &case["frames"];
        let hint = frames["single"]["rows"][guide.to_string().as_str()].str();
        for pair in [false, true] {
            for run in 1..=7 {
                let context = format!("{name}, pair={pair}, launch {run}");
                let probe = Probe::new();
                let ws = workspace(&probe);
                probe.write_settings(&case["settings"].to_text());
                let mut steps = start();
                steps.extend(open_picker());
                steps.extend([
                    keys("down", &["Down"]),
                    wait_for("preview", "❯   Dark mode"),
                    quick(keys("first", &["Ctrl+C"])),
                    quick(wait_for("single", hint)),
                ]);
                if pair {
                    steps.push(quick(keys("second", &["Ctrl+C"])));
                }
                steps.push(wait_gone("gone", hint));
                if !pair {
                    steps.push(wait_for("single-expired", "Esc to cancel"));
                    steps.push(keys("dismiss", &["Esc"]));
                }
                steps.extend([
                    wait_gone("closed", PICKER),
                    wait_for("back", "for shortcuts"),
                ]);
                steps.extend(exit_by_ctrl_c_twice());
                let capture = launch(&probe, &ws, &steps, &[]);
                if pair {
                    let gap = capture.input_times("second")[0] - capture.input_times("first")[0];
                    assert!((1..800).contains(&gap), "{context}: {gap} ms");
                }
                // The classic header differs in height. Keep the guide at its
                // recorded distance from the moved highlight. The extra colour
                // recording in classic kept Auto selected, so use it for styles.
                let moved = &fixture["expected"][name.trim_start_matches("colour-")]["frames"];
                let preview = (0..SIZE.1)
                    .find(|&i| row(capture.screen("preview"), i) == "  ❯   Dark mode")
                    .unwrap();
                for label in ["single"]
                    .into_iter()
                    .chain((!pair).then_some("single-expired"))
                {
                    let shot = &frames[label];
                    let screen = capture.screen(label);
                    let focus = &moved[label]["focus"]["selected"];
                    let line = preview + guide - focus[0].integer() as usize;
                    assert_eq!(row(screen, preview), focus[1].str(), "{context}");
                    assert_eq!(
                        row(screen, line),
                        shot["rows"][guide.to_string().as_str()].str(),
                        "{context}"
                    );
                    assert_eq!(
                        cell_styles(screen, line),
                        fixture_cells(shot, guide),
                        "{context}"
                    );
                }
                let back = capture.screen("back");
                assert_eq!(
                    cell_styles(back, 1),
                    cell_styles(capture.screen("start"), 1),
                    "{context}"
                );
                probe.assert_no_provider_request();
            }
        }
    }
}

/// A second dialog in the same Session has a different verb and its own window.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn theme_dialog_cancellation_close_hint() {
    use common::shell::{quick, raw};

    let fixture = common::fixture("terminal/dialog-cancellation-120x40.json");
    for name in ["colour-help-fullscreen", "colour-help-classic"] {
        let case = &fixture["expected"][name];
        let probe = Probe::new();
        let ws = workspace(&probe);
        probe.write_settings(&case["settings"].to_text());
        let mut steps = start();
        steps.extend(open_picker());
        steps.extend([
            quick(keys("arm", &["Ctrl+C"])),
            quick(wait_for("armed", "Press Ctrl-C again to cancel")),
            quick(keys("dismiss", &["Esc"])),
            quick(wait_gone("closed", PICKER)),
            quick(text("help", "/help")),
            quick(wait_for("typed-help", "/help")),
            quick(keys("show", &["Enter"])),
            quick(wait_for("guide", "Esc to close")),
            quick(raw("kitty", "\x1b[99;5u")),
            quick(wait_for("close", "Press Ctrl-C again to close")),
            keys("confirm", &["Ctrl+C"]),
            wait_gone("gone", "Press Ctrl-C again to close"),
            wait_gone("dismissed", "Esc to close"),
            wait_for("restored", "for shortcuts"),
        ]);
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &steps, &[]);
        let screen = capture.screen("close");
        let recorded = &case["frames"]["single"];
        let line = (0..SIZE.1)
            .find(|&i| row(screen, i).contains("Press Ctrl-C"))
            .unwrap();
        let index = recorded["styles"][0][0].integer() as usize;
        assert_eq!(
            row(screen, line),
            recorded["rows"][index.to_string().as_str()].str()
        );
        assert_eq!(
            cell_styles(screen, line),
            fixture_cells(recorded, index),
            "{name}"
        );
        assert!(capture.input_times("confirm")[0] - capture.input_times("kitty")[0] < 800);
    }
}

/// fixtures/terminal/command-echo-120x40.json: where a submitted line's background ends.
fn echo_fixture() -> Json {
    common::fixture("terminal/command-echo-120x40.json")
}

/// The background of a submitted line under the auto theme (dark on the pseudo console).
const ECHO_BACKGROUND: &str = "bg=#373737";

/// Each row of `screen` that carries a submitted line's background, in order: its text without
/// trailing spaces and the exclusive end of the background.
fn background_ends(screen: &Json) -> Vec<(String, usize)> {
    let mut ends = std::collections::BTreeMap::new();
    for run in screen["styles"].array() {
        if run[3].str().split(',').any(|attr| attr == ECHO_BACKGROUND) {
            let end = ends.entry(run[0].integer() as usize).or_insert(0);
            *end = (*end).max(run[2].integer() as usize);
        }
    }
    ends.into_iter()
        .map(|(index, end)| (row(screen, index).trim_end().to_owned(), end))
        .collect()
}

/// The fixture shot's rows with a background, as [`background_ends`] gives Ryuzi's.
fn recorded_ends(shot: &Json) -> Vec<(String, usize)> {
    shot["echo"]
        .array()
        .iter()
        .map(|echo| {
            let index = echo["row"].integer().to_string();
            (
                shot["rows"][index.as_str()].str().to_owned(),
                echo["backgroundEnd"].integer() as usize,
            )
        })
        .collect()
}

/// R76: the submitted lines of `screen` end their background where the fixture's `shot` does,
/// and every cell of a line without wide characters takes the recorded style.
fn assert_echo(screen: &Json, shot: &Json, context: &str) {
    assert_eq!(
        background_ends(screen),
        recorded_ends(shot),
        "{context}: rows and background ends"
    );
    for echo in shot["echo"].array() {
        let index = echo["row"].integer() as usize;
        let text = shot["rows"][index.to_string().as_str()].str();
        if echo["textCells"].integer() as usize != text.chars().count() {
            continue;
        }
        assert_eq!(
            cell_styles(screen, index),
            shot_cells(shot, index),
            "{context}: styles of row {index}"
        );
    }
}

/// Type `line` and submit it, then wait for `shown`.
fn submit(label: &str, line: &str, shown: &str) -> Vec<Step> {
    vec![
        text(&format!("type-{label}"), line),
        keys(&format!("submit-{label}"), &["Enter"]),
        wait_for(label, shown),
    ]
}

/// The fixture's shot `step` of `case`.
fn echo_shot<'a>(fixture: &'a Json, case: &str, step: &str) -> &'a Json {
    fixture[case]
        .array()
        .iter()
        .find(|shot| shot["step"].str() == step)
        .unwrap_or_else(|| panic!("{case} {step}"))
}

/// The text the recording typed for `step` of `case`.
fn echo_input<'a>(fixture: &'a Json, case: &str, step: &str) -> &'a str {
    echo_shot(fixture, case, step)["input"]["text"].str()
}

/// A mock Provider that answers the main Model's requests with `replies` in order.
fn echo_provider(probe: &Probe, replies: &[&str]) -> MockProvider {
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (n, reply) in replies.iter().enumerate() {
        let path = root.join(format!("echo-{n}.sse"));
        fs::write(&path, text_script(&format!("msg_echo_{n}"), reply)).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// R76 AC1 and AC2: /rename, /tui and /color end their line's background one cell after the
/// text; /effort low fills the row (command-echo-120x40.json, commands).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn command_lines_end_their_background_as_recorded() {
    let fixture = echo_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = start();
    for (step, shown) in [
        ("rename", "Session renamed to: Alpha"),
        ("tui", "Current renderer"),
        ("red", "Session color set to: red"),
        ("effort", "Set effort level to low"),
    ] {
        steps.extend(submit(step, echo_input(&fixture, "commands", step), shown));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &steps, &[]);
    for step in ["rename", "tui", "red", "effort"] {
        assert_echo(
            capture.screen(step),
            echo_shot(&fixture, "commands", step),
            step,
        );
    }
}

/// R76 AC2: prompts fill the row, wide text included; /rename with wide text ends one cell
/// after its twelve cells of wide characters (command-echo-120x40.json, prompts).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn wide_prompts_fill_and_wide_commands_end_as_recorded() {
    let fixture = echo_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mock = echo_provider(&probe, &["ECHO_REPLY_1", "ECHO_REPLY_2"]);
    let mut steps = start();
    steps.extend(submit(
        "prompt",
        echo_input(&fixture, "prompts", "prompt"),
        "ECHO_REPLY_1",
    ));
    steps.push(wait_for("prompt-done", " · done "));
    steps.extend(submit(
        "wide",
        echo_input(&fixture, "prompts", "wide"),
        "ECHO_REPLY_2",
    ));
    steps.extend(submit(
        "rename-wide",
        echo_input(&fixture, "prompts", "rename-wide"),
        "Session renamed to: 日本語の名前",
    ));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_echo(
        capture.screen("rename-wide"),
        echo_shot(&fixture, "prompts", "rename-wide"),
        "rename-wide",
    );
}

/// R76 AC2: at the right edge a command line's background ends at the screen's width; a line
/// that wraps gives every row the end of its widest, its later rows at the left edge; a prompt
/// that wraps fills its rows (command-echo-120x40.json, wrap).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn command_lines_at_the_right_edge_and_wrapped_end_as_recorded() {
    let fixture = echo_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mock = echo_provider(&probe, &["ECHO_REPLY_3"]);
    let mut steps = start();
    for step in ["edge-118", "edge-119", "edge-120", "wraps"] {
        steps.push(text(
            &format!("type-{step}"),
            echo_input(&fixture, "wrap", step),
        ));
        steps.push(keys(step, &["Enter"]));
    }
    steps.extend(submit(
        "long-prompt",
        echo_input(&fixture, "wrap", "long-prompt"),
        "ECHO_REPLY_3",
    ));
    steps.push(wait_for("long-prompt-done", " · done "));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_echo(
        capture.screen("long-prompt-done"),
        echo_shot(&fixture, "wrap", "long-prompt"),
        "wrap",
    );
}

/// R76 AC2: a resize to 80x24 and back keeps each line's end, the full rows taking the new
/// width (command-echo-120x40.json, resize).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn command_line_ends_survive_a_resize() {
    let fixture = echo_fixture();
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mock = echo_provider(&probe, &["ECHO_REPLY_4"]);
    // The /effort result's second row at 80 columns, split over two rows at 120.
    let narrow = "straightforward implementation with minimal overhead";
    let mut steps = start();
    for (step, shown) in [
        ("rename", "Session renamed to: Alpha"),
        ("red", "Session color set to: red"),
        ("effort", "Set effort level to low"),
        ("prompt", "ECHO_REPLY_4"),
    ] {
        steps.extend(submit(step, echo_input(&fixture, "resize", step), shown));
    }
    steps.push(wait_for("prompt-done", " · done "));
    steps.push(resize("resize-80", 80, 24));
    steps.push(wait_for("w80", narrow));
    steps.push(resize("resize-120", 120, 40));
    steps.push(wait_gone("w120", narrow));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(
        &probe,
        &ws,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    for (label, step) in [("prompt-done", "prompt"), ("w80", "w80"), ("w120", "w120")] {
        assert_eq!(
            background_ends(capture.screen(label)),
            recorded_ends(echo_shot(&fixture, "resize", step)),
            "{step}: rows and background ends"
        );
    }
}

/// The recording of Mermaid fences in replies, fixtures/terminal/mermaid-fences-120x40.json
/// (research/mermaid-fences.md, section 1; R82, R83 and D28).
fn mermaid_fixture() -> Json {
    common::fixture("terminal/mermaid-fences-120x40.json")
}

/// How a launch of the Mermaid recording drew: `full` leaves `tui` unset, `classic` sets it to
/// `default`, `reader` adds `--ax-screen-reader`; the controls are fullscreen launches.
#[derive(Clone, Copy, Debug, PartialEq)]
enum MermaidRenderer {
    Fullscreen,
    Classic,
    Reader,
}

/// The renderer and the screen size (columns, rows) of the recorded launch `launch`: a name
/// ending in `-80` was resized to 80x24 before its first prompt, every other one stayed 120x40.
fn mermaid_mode(launch: &str) -> (MermaidRenderer, (usize, usize)) {
    let renderer = if launch.contains("classic") {
        MermaidRenderer::Classic
    } else if launch.contains("reader") {
        MermaidRenderer::Reader
    } else {
        MermaidRenderer::Fullscreen
    };
    let size = match launch.ends_with("-80") {
        true => (80, 24),
        false => SIZE,
    };
    (renderer, size)
}

/// One recorded reply of a launch of the Mermaid recording.
struct MermaidReplay {
    /// The prompt the recording typed and submitted with Enter.
    prompt: String,
    /// The reply the mock Provider streamed; the next main request carries it unchanged.
    reply: String,
    /// The reply's visible rows, from `Before <case>` (or screen row zero when clipped) to
    /// `After <case>` inclusive, with the reply margins and blank rows, trailing blanks omitted,
    /// in Ryuzi's identity (the reader's `claude: ` label is `ryuzi: `, ADR 0001 and ADR 0003).
    rows: Vec<String>,
    /// Each visible row's cells, as many as the screen has columns: the recorded attributes,
    /// spaces included ("" for the default style).
    cells: Vec<Vec<String>>,
    /// The top of the reply scrolled out of the snapshot: `rows` begin at screen row zero.
    clipped: bool,
    /// The screen's width in the launch.
    columns: usize,
}

/// The recorded reply of `case` in the recorded launch `launch` (`seed-full-120`,
/// `default-reader-80`, `stock`, `more-classic-80` and so on): the launch's block keys paired
/// with its named input list in order, and the shared block resolved by its key. Tickets 90 to
/// 96 replay the other cases through it.
fn mermaid_replay(launch: &str, case: &str) -> MermaidReplay {
    let fixture = mermaid_fixture();
    let expected = &fixture["expected"][launch];
    let inputs = fixture["inputs"][expected["inputs"].str()].array();
    let keys = expected["blocks"].array();
    assert_eq!(inputs.len(), keys.len(), "{launch}: inputs and blocks");
    let (input, key) = inputs
        .iter()
        .zip(keys)
        .find(|(input, _)| input["case"].str() == case)
        .unwrap_or_else(|| panic!("{launch}: no case {case}"));
    let block = &fixture["blocks"][key.str()];
    let columns = mermaid_mode(launch).1 .0;
    let mut rows = block["rows"].strings();
    let clipped = block.get("clipped").is_some_and(Json::bool);
    assert_eq!(
        rows.last().map(|row| row.trim_start()),
        Some(format!("After {case}").as_str()),
        "{launch} {case}: incomplete reply"
    );
    if !clipped {
        assert!(
            rows[0].ends_with(&format!("Before {case}")),
            "{launch} {case}: missing opening paragraph"
        );
    } else {
        assert_eq!(
            rows.len(),
            if launch.contains("classic") { 16 } else { 17 },
            "{launch} {case}: incomplete suffix"
        );
    }
    let mut cells = vec![vec![String::new(); columns]; rows.len()];
    for run in block["styles"].array() {
        let row = run[0].integer() as usize;
        let (start, end) = (run[1].integer() as usize, run[2].integer() as usize);
        cells[row][start..end].fill(run[3].str().to_owned());
    }
    if let Some(rest) = rows
        .first()
        .and_then(|first| first.strip_prefix("claude: "))
    {
        assert!(
            cells[0].iter().all(String::is_empty),
            "{launch} {case}: a styled reader label"
        );
        rows[0] = format!("{COMMAND}: {rest}");
    }
    MermaidReplay {
        prompt: input["prompt"].str().to_owned(),
        reply: input["reply"].str().to_owned(),
        rows,
        cells,
        clipped,
        columns,
    }
}

/// The cells of `row` on `screen`, every attribute kept, spaces included.
fn every_cell(screen: &Json, row: usize) -> Vec<String> {
    let columns = screen["size"]["columns"].integer() as usize;
    let mut cells = vec![String::new(); columns];
    for run in screen["styles"].array() {
        if run[0].integer() as usize == row {
            cells[run[1].integer() as usize..run[2].integer() as usize]
                .fill(run[3].str().to_owned());
        }
    }
    cells
}

/// The synthetic prompt after the last recorded case, and its reply: the recording's last input
/// has no successor, so this request is the one that carries the last case's reply.
const MERMAID_FOLLOW_UP: (&str, &str) = ("Show follow-up.", "After follow-up");

/// Ryuzi launched as the recorded launch `launch` was: a fresh trusted Workspace, the dark theme
/// and true colour, a mock Provider that streams each case's reply, the renderer and the screen
/// size of [`mermaid_mode`]. Each of `cases` is typed and submitted with Enter, and its snapshot
/// (labelled with the case's name) taken once `After <case>` is shown. A synthetic last prompt,
/// [`MERMAID_FOLLOW_UP`], makes the request that carries the last case's reply. Returns the
/// capture, the bodies of the main requests and the composer row before the first prompt.
fn mermaid_launch(launch: &str, cases: &[&str]) -> (Capture, Vec<Json>, String) {
    let replays: Vec<MermaidReplay> = cases
        .iter()
        .map(|case| mermaid_replay(launch, case))
        .collect();
    mermaid_launch_replies(launch, cases, &replays)
}

fn mermaid_launch_replies(
    launch: &str,
    cases: &[&str],
    replays: &[MermaidReplay],
) -> (Capture, Vec<Json>, String) {
    let (renderer, size) = mermaid_mode(launch);
    let probe = Probe::new();
    let ws = workspace(&probe);
    probe.write_settings(match renderer {
        MermaidRenderer::Classic => {
            "{\n  \"theme\": \"dark\",\n  \"disableAutoMode\": \"disable\",\n  \"tui\": \"default\"\n}"
        }
        _ => "{\n  \"theme\": \"dark\",\n  \"disableAutoMode\": \"disable\"\n}",
    });
    let root = probe.dir("mock");
    let mut args: Vec<String> = ["--reply", "ok", "--target-model", MODEL]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let replies = replays
        .iter()
        .map(|replay| replay.reply.as_str())
        .chain([MERMAID_FOLLOW_UP.1]);
    for (n, reply) in replies.enumerate() {
        let path = root.join(format!("reply-{n}.sse"));
        fs::write(&path, text_script(&format!("msg_mermaid_{n}"), reply)).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    if renderer != MermaidRenderer::Reader {
        steps.push(wait_for("start", "? for shortcuts"));
    }
    if size != SIZE {
        steps.push(resize("resize", size.0, size.1));
    }
    steps.push(wait_for("ready", &format!("{PRODUCT} v{VERSION}")));
    let prompts = cases
        .iter()
        .zip(replays)
        .map(|(case, replay)| (*case, replay.prompt.as_str()))
        .chain([("follow-up", MERMAID_FOLLOW_UP.0)]);
    for (case, prompt) in prompts {
        steps.extend([
            text(&format!("type-{case}"), prompt),
            wait_for(&format!("typed-{case}"), prompt),
            keys(&format!("send-{case}"), &["Enter"]),
            wait_for(case, &format!("After {case}")),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let mut flags = Vec::new();
    if renderer == MermaidRenderer::Reader {
        flags.push("--ax-screen-reader");
    }
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ("COLORTERM", "truecolor".to_owned()),
        ("FORCE_COLOR", "3".to_owned()),
    ];
    let capture = probe.launch_coloured(&flags, &ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0, "{launch}");
    let requests = mock
        .finish()
        .iter()
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .filter(|body| body["model"].str() == MODEL)
        .collect();
    let composer = composer_row(capture.screen("ready"), renderer);
    (capture, requests, composer)
}

/// The composer's input row: the last row that starts with the prompt mark.
fn composer_row(screen: &Json, renderer: MermaidRenderer) -> String {
    let mark = match renderer {
        MermaidRenderer::Reader => "$",
        _ => "❯",
    };
    let rows = screen["rows"].array().len();
    (0..rows)
        .rev()
        .map(|index| row(screen, index))
        .find(|text| text.starts_with(mark))
        .unwrap_or_else(|| {
            panic!(
                "no composer row in\n{}",
                screen["rows"].strings().join("\n")
            )
        })
}

/// Conhost can retain a foreground on a space from an earlier frame (R4). Pin the two
/// observed differences, including their exact styles, without dropping other attributes.
fn mermaid_cell_matches(replay: &MermaidReplay, row: usize, column: usize, drawn: &str) -> bool {
    let wanted = &replay.cells[row][column];
    if compared(drawn, false) == compared(wanted, false) {
        return true;
    }
    match (row, column, wanted.as_str(), drawn) {
        (0, 1, "fg=#d77757", "fg=#ffffff") => replay.rows[row].starts_with("● "),
        (2, 7, "", "fg=12") => replay.rows[row].starts_with("  const "),
        _ => false,
    }
}

#[test]
fn mermaid_spaces_keep_their_recorded_styles() {
    // The spaces inside the flowchart label are dim, unlike the space after the label.
    let flow = mermaid_replay("seed-full-120", "flow");
    assert!(!mermaid_cell_matches(&flow, 2, 9, ""));
    assert!(!mermaid_cell_matches(&flow, 2, 21, "fg=12"));
    let ordinary = mermaid_replay("seed-classic-80", "ordinary");
    assert!(!mermaid_cell_matches(&ordinary, 0, 1, "fg=#ffffff,dim"));
    assert!(!mermaid_cell_matches(&ordinary, 2, 7, "fg=12,bg=2"));
}

/// A controlled input to Markdown, to check the space after the bullet on conhost. The mock
/// Provider supplies the first fence already drawn. This does not exercise flowchart layout.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_mixed_at_the_markdown_boundary_80() {
    let launch = "more-full-80";
    let mut mixed = mermaid_replay(launch, "mixed");
    mixed.reply = mixed.reply.replace(
        "```mermaid\ngraph LR\nA --> B\n```",
        "```mermaid · flowchart\n┌───┐   ┌───┐\n│ A ├──▶│ B │\n└───┘   └───┘\n```",
    );
    let (capture, requests, composer) =
        mermaid_launch_replies(launch, &["mixed"], std::slice::from_ref(&mixed));
    assert_mermaid_reply(&capture, launch, "mixed", &composer);
    assert_eq!(requests.len(), 2);
    let previous = requests[1]["messages"]
        .array()
        .iter()
        .find(|message| message["role"].str() == "assistant")
        .unwrap();
    assert_eq!(message_text(previous), mixed.reply);
}

/// The snapshot of `case` in Ryuzi's `capture` against the recorded launch `launch`: the reply's
/// visible rows, aligned on its first row (or on screen row zero when the recording was
/// clipped), with their wrapping, each cell's foreground, background and attributes including
/// spaces, and the composer row as it was before the first prompt.
fn assert_mermaid_reply(capture: &Capture, launch: &str, case: &str, composer: &str) {
    assert_mermaid_replay(
        capture,
        launch,
        case,
        &mermaid_replay(launch, case),
        composer,
        mermaid_cell_matches,
    );
}

/// [`assert_mermaid_reply`] against `replay`, the recorded reply of `case` in `launch`.
fn assert_mermaid_replay(
    capture: &Capture,
    launch: &str,
    case: &str,
    replay: &MermaidReplay,
    composer: &str,
    matches: fn(&MermaidReplay, usize, usize, &str) -> bool,
) {
    let screen = capture.screen(case);
    let shown = || screen["rows"].strings().join("\n");
    assert_eq!(
        screen["size"]["columns"].integer() as usize,
        replay.columns,
        "{launch} {case}: columns"
    );
    let height = screen["rows"].array().len();
    let first = match replay.clipped {
        true => 0,
        false => (0..height)
            .rev()
            .find(|&index| row(screen, index) == replay.rows[0])
            .unwrap_or_else(|| {
                panic!(
                    "{launch} {case}: no row {:?} in\n{}",
                    replay.rows[0],
                    shown()
                )
            }),
    };
    let mut differences = Vec::new();
    for (offset, (expected, cells)) in replay.rows.iter().zip(&replay.cells).enumerate() {
        let index = first + offset;
        let context = format!("{launch} {case} row {offset}");
        assert_eq!(
            row(screen, index),
            expected.trim_end_matches(' '),
            "{context}\n{}",
            shown()
        );
        for (column, (drawn, wanted)) in every_cell(screen, index).iter().zip(cells).enumerate() {
            if !matches(replay, offset, column, drawn) {
                differences.push(format!(
                    "{context} column {column}: recorded {wanted:?}, drawn {drawn:?}"
                ));
            } else if drawn != wanted {
                eprintln!("{context} column {column}: recorded {wanted:?}, drawn {drawn:?}");
            }
        }
    }
    assert!(differences.is_empty(), "{differences:#?}\n{}", shown());
    let renderer = mermaid_mode(launch).0;
    assert_eq!(
        composer_row(screen, renderer),
        composer,
        "{launch} {case}: the composer\n{}",
        shown()
    );
}

/// The text of a message's content: a string, or its text blocks joined.
fn message_text(message: &Json) -> String {
    match &message["content"] {
        Json::String(text) => text.clone(),
        Json::Array(blocks) => blocks
            .iter()
            .filter(|block| block["type"].str() == "text")
            .map(|block| block["text"].str())
            .collect(),
        other => panic!("content {other:?}"),
    }
}

/// Every main request carries each earlier reply of the launch unchanged, in order, as the
/// assistant's messages, and its last user message holds its own prompt (the next-request check,
/// section 1): the Session keeps the original reply, whatever the screen drew.
fn assert_original_replies(requests: &[Json], launch: &str, cases: &[&str]) {
    let replays: Vec<MermaidReplay> = cases
        .iter()
        .map(|case| mermaid_replay(launch, case))
        .collect();
    assert_replies_carried(requests, launch, &replays);
}

/// [`assert_original_replies`] for the replies of `replays`, in order, launched as `launch`.
fn assert_replies_carried(requests: &[Json], launch: &str, replays: &[MermaidReplay]) {
    let prompts: Vec<&str> = replays
        .iter()
        .map(|replay| replay.prompt.as_str())
        .chain([MERMAID_FOLLOW_UP.0])
        .collect();
    assert_eq!(requests.len(), prompts.len(), "{launch}: main requests");
    for (n, (request, prompt)) in requests.iter().zip(&prompts).enumerate() {
        let messages = request["messages"].array();
        let replies: Vec<String> = messages
            .iter()
            .filter(|message| message["role"].str() == "assistant")
            .map(message_text)
            .collect();
        let expected: Vec<&str> = replays[..n]
            .iter()
            .map(|replay| replay.reply.as_str())
            .collect();
        assert_eq!(replies, expected, "{launch}: replies in request {n}");
        let last = messages
            .iter()
            .rev()
            .find(|message| message["role"].str() == "user")
            .unwrap();
        assert!(
            message_text(last).contains(prompt),
            "{launch}: request {n} ends with {prompt:?}: {:?}",
            message_text(last)
        );
    }
}

/// The cases every visual arm draws as source, with or without the Mermaid switch.
const MERMAID_SOURCE_CASES: [&str; 4] = ["unsupported", "malformed", "wide", "ordinary"];

/// Ticket 89, AC1 and AC2 (R82, R83): the unsupported, malformed and too wide fences stay in the
/// ordinary reply renderer, label, code and both paragraphs in their recorded cells, and so does
/// the ordinary JavaScript control, against the seeded and the fresh-profile launch of
/// `renderer` at `columns` (the two recordings agree there); the composer is unchanged and each
/// next request carries the original reply.
fn mermaid_source_arm(renderer: &str, columns: usize) {
    let seeded = format!("seed-{renderer}-{columns}");
    let fresh = format!("default-{renderer}-{columns}");
    let (capture, requests, composer) = mermaid_launch(&seeded, &MERMAID_SOURCE_CASES);
    for case in MERMAID_SOURCE_CASES {
        assert_mermaid_reply(&capture, &seeded, case, &composer);
        assert_mermaid_reply(&capture, &fresh, case, &composer);
    }
    assert_original_replies(&requests, &seeded, &MERMAID_SOURCE_CASES);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_fallback_fullscreen_120() {
    mermaid_source_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_fallback_fullscreen_80() {
    mermaid_source_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_fallback_classic_120() {
    mermaid_source_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_fallback_classic_80() {
    mermaid_source_arm("classic", 80);
}

/// The recorded rows of `case` in `launch` from its row `label` on, aligned on that row: a
/// drawing's part of a reply, compared on its own whatever the reply draws above it.
fn mermaid_replay_from(launch: &str, case: &str, label: &str) -> MermaidReplay {
    let mut replay = mermaid_replay(launch, case);
    let at = replay
        .rows
        .iter()
        .position(|row| row == label)
        .unwrap_or_else(|| panic!("{launch} {case}: no {label:?}"));
    replay.rows.drain(..at);
    replay.cells.drain(..at);
    replay.clipped = false;
    replay
}

/// Ticket 91, AC1 (R85, R86). Compare all styles in `sequence` and from the sequence label of
/// `pair` through its last paragraph, including the classic label's plain spaces. Both diagrams
/// of `pair` now draw, so also check the entire recorded reply with the flowchart comparison
/// (only the visible suffix at 80). Check the composer and original replies in later requests.
fn mermaid_sequence_arm(renderer: &str, columns: usize) {
    let launch = format!("seed-{renderer}-{columns}");
    let label = "  mermaid · sequence diagram";
    let cases = ["sequence", "pair"];
    let (capture, requests, composer) = mermaid_launch(&launch, &cases);
    assert_mermaid_reply(&capture, &launch, "sequence", &composer);
    let pair = mermaid_replay_from(&launch, "pair", label);
    assert_mermaid_replay(
        &capture,
        &launch,
        "pair",
        &pair,
        &composer,
        mermaid_cell_matches,
    );
    // Since ticket 93 the flowchart of `pair` draws too: the whole reply, both drawings in order,
    // with the comparison of the flowchart replays (blank cells by background and inverse video).
    assert_mermaid_replay(
        &capture,
        &launch,
        "pair",
        &mermaid_replay(&launch, "pair"),
        &composer,
        mermaid_path_cell_matches,
    );
    assert_original_replies(&requests, &launch, &cases);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_sequence_fullscreen_120() {
    mermaid_sequence_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_sequence_fullscreen_80() {
    mermaid_sequence_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_sequence_classic_120() {
    mermaid_sequence_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_sequence_classic_80() {
    mermaid_sequence_arm("classic", 80);
}

/// Ticket 92, AC1 (R85): `exchange` of the seeded launch, and `notes` and `self` of the `more`
/// launch, of `renderer` at `columns` take their recorded rows and cells: the numbered messages
/// in opposite directions, the frame rules and the note of `exchange`, the note over two
/// participants of `notes`, the dotted self return and the cross of `self`. Where the recording
/// is clipped (`exchange` at 80, `more-classic-80/self`) only its visible suffix is compared. The
/// composer is unchanged and each next request carries the original reply.
///
/// Use the same comparison as the flowcharts. Conhost can keep an earlier foreground
/// on blanks. The frame and classic printer pin all their attributes in process.
fn mermaid_exchanges_arm(renderer: &str, columns: usize) {
    let more = format!("more-{renderer}-{columns}");
    mermaid_drawings_arm(&[
        (format!("seed-{renderer}-{columns}"), "exchange"),
        (more.clone(), "notes"),
        (more, "self"),
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_exchanges_fullscreen_120() {
    mermaid_exchanges_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_exchanges_fullscreen_80() {
    mermaid_exchanges_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_exchanges_classic_120() {
    mermaid_exchanges_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_exchanges_classic_80() {
    mermaid_exchanges_arm("classic", 80);
}

/// The cases of the recorded input list `inputs` (`matrix`, `more80`, `more120`), in
/// the order the recording typed them.
fn mermaid_cases(inputs: &str) -> Vec<String> {
    let names: Vec<String> = mermaid_fixture()["inputs"][inputs]
        .array()
        .iter()
        .map(|input| input["case"].str().to_owned())
        .collect();
    // Pin section 1 independently of the fixture. Losing a case and its block together
    // can leave the number of D28 differences unchanged.
    let expected: &[&str] = match inputs {
        "matrix" => &[
            "flow",
            "sequence",
            "branch",
            "exchange",
            "unsupported",
            "malformed",
            "wide",
            "fit",
            "list",
            "pair",
            "ordinary",
        ],
        "more80" | "more120" => &[
            "notes", "twice", "self", "group", "cycle", "compact", "edge", "over", "mixed",
            "verify",
        ],
        _ => panic!("unknown Mermaid set {inputs}"),
    };
    assert_eq!(names, expected, "{inputs} order");
    names
}

/// Ticket 89, AC1, and ticket 96, AC1 (R82): with `--ax-screen-reader` every fence of the whole
/// `matrix`, typed in its recorded order, stays source, flat at column zero with the reply label
/// in Ryuzi's identity, against the seeded and the fresh-profile reader launch at `columns`, each
/// compared on its own; the next requests carry the original replies. Screen-reader mode keeps
/// the drawable fences as source too (D28).
fn mermaid_reader_arm(columns: usize) {
    let seeded = format!("seed-reader-{columns}");
    let fresh = format!("default-reader-{columns}");
    let names = mermaid_cases("matrix");
    let cases: Vec<&str> = names.iter().map(String::as_str).collect();
    let (capture, requests, composer) = mermaid_launch(&seeded, &cases);
    for case in &cases {
        assert_mermaid_reply(&capture, &seeded, case, &composer);
        assert_mermaid_reply(&capture, &fresh, case, &composer);
    }
    assert_original_replies(&requests, &seeded, &cases);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_reader_keeps_source_120() {
    mermaid_reader_arm(120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_reader_keeps_source_80() {
    mermaid_reader_arm(80);
}

/// The simple paths ticket 93 draws, each with the recorded launch it is compared against:
/// `flow`, `list` and `fit` of the seeded matrix, `twice`, `edge` and `over` of the `more` set.
fn mermaid_path_cases(renderer: &str, columns: usize) -> [(String, &'static str); 6] {
    let seeded = format!("seed-{renderer}-{columns}");
    let more = format!("more-{renderer}-{columns}");
    [
        (seeded.clone(), "flow"),
        (seeded.clone(), "list"),
        (seeded, "fit"),
        (more.clone(), "twice"),
        (more.clone(), "edge"),
        (more, "over"),
    ]
}

/// As in R4, conhost can leave a foreground from a preceding frame on a blank cell.
/// The frame and classic printer tests check every attribute there, including foreground.
/// Each character in these recorded paths occupies one cell.
fn mermaid_path_cell_matches(
    replay: &MermaidReplay,
    row: usize,
    column: usize,
    drawn: &str,
) -> bool {
    let blank = matches!(replay.rows[row].chars().nth(column), None | Some(' '));
    compared(drawn, blank) == compared(&replay.cells[row][column], blank)
}

/// Ticket 93, AC1 (R84, R83, R86, D28): Ryuzi's own flowchart draws the simple paths of `renderer`
/// at `columns` as the reference drew them with its switch on, in one launch: `flow` and the
/// one-node and right-to-left fences of `twice` as boxes and arrows, `list` from column 2 under
/// its item, the label of 80 Zs of `fit` at 120 only, `edge` at exactly the columns less two and
/// `over`, one cell wider, as source; visible styles, the composer unchanged, and each
/// next request carrying the original reply. A fresh profile of the reference (`default-*`,
/// `stock`) shows these fences as source; Ryuzi draws them in every Session (D28), and that source
/// baseline stays at the ordinary Markdown boundary:
/// `tui::tests::mermaid::a_declined_drawing_leaves_the_source_the_fresh_profile_shows`.
fn mermaid_paths_arm(renderer: &str, columns: usize) {
    mermaid_drawings_arm(&mermaid_path_cases(renderer, columns));
}

/// Each of `cases`, a recorded launch and a case of it, typed in one launch made as the first
/// case's launch: each reply compared with its own recording through
/// [`mermaid_path_cell_matches`], the composer unchanged, and each next request carrying the
/// original replies. Returns the capture and the main requests.
fn mermaid_drawings_arm(cases: &[(String, &str)]) -> (Capture, Vec<Json>) {
    let replays: Vec<MermaidReplay> = cases
        .iter()
        .map(|(launch, case)| mermaid_replay(launch, case))
        .collect();
    let names: Vec<&str> = cases.iter().map(|(_, case)| *case).collect();
    let launch = &cases[0].0;
    let (capture, requests, composer) = mermaid_launch_replies(launch, &names, &replays);
    for ((launch, case), replay) in cases.iter().zip(&replays) {
        assert_mermaid_replay(
            &capture,
            launch,
            case,
            replay,
            &composer,
            mermaid_path_cell_matches,
        );
    }
    assert_replies_carried(&requests, launch, &replays);
    (capture, requests)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_paths_fullscreen_120() {
    mermaid_paths_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_paths_fullscreen_80() {
    mermaid_paths_arm("full", 80);
}

#[test]
fn mermaid_paths_compare_visible_styles_on_conhost() {
    let twice = mermaid_replay("more-full-80", "twice");
    assert!(mermaid_path_cell_matches(&twice, 3, 1, "fg=#ffffff"));
    assert!(!mermaid_path_cell_matches(&twice, 3, 1, "fg=#ffffff,bg=2"));
    assert!(!mermaid_path_cell_matches(&twice, 3, 1, "inverse"));
    let fit = mermaid_replay("seed-full-120", "fit");
    assert!(mermaid_path_cell_matches(&fit, 4, 84, ""));
    assert!(mermaid_path_cell_matches(&fit, 4, 119, ""));
    assert!(!mermaid_path_cell_matches(&fit, 4, 83, "fg=#999999"));
    assert!(!mermaid_path_cell_matches(&fit, 2, 2, ""));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_paths_classic_120() {
    mermaid_paths_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_paths_classic_80() {
    mermaid_paths_arm("classic", 80);
}

/// Ticket 94, AC1 (R84, R86, D28): Ryuzi's own flowchart draws the split and join of `branch`
/// (`seed-*`: rounded ends, the yes label, dotted and thick strokes, the join on one track) and
/// the two boxes of `compact` (`more-*`), which fit only at compact spacing, in one launch of
/// `renderer` at `columns`, compared as the simple paths are; the composer is unchanged and each
/// next request carries the original reply.
fn mermaid_branches_arm(renderer: &str, columns: usize) {
    mermaid_drawings_arm(&[
        (format!("seed-{renderer}-{columns}"), "branch"),
        (format!("more-{renderer}-{columns}"), "compact"),
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_branches_fullscreen_120() {
    mermaid_branches_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_branches_fullscreen_80() {
    mermaid_branches_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_branches_classic_120() {
    mermaid_branches_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_branches_classic_80() {
    mermaid_branches_arm("classic", 80);
}

/// Ticket 95, AC1 (R84, R83, R86, D28): Ryuzi's own flowchart draws the summary of `group`
/// (`subgraph One: Top, Done` below the boxes, no rectangle around them) and the return path of
/// `cycle` (`graph BT`, up the channel on the right) in one launch of `renderer` at `columns`
/// (`more-*`), compared as the simple paths are; at 80x24 the classic `cycle` shows only its
/// visible suffix, the reply's top scrolled off. The composer is unchanged and each next request
/// carries the original reply.
fn mermaid_returns_arm(renderer: &str, columns: usize) {
    let launch = format!("more-{renderer}-{columns}");
    mermaid_drawings_arm(&[(launch.clone(), "group"), (launch, "cycle")]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_returns_fullscreen_120() {
    mermaid_returns_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_returns_fullscreen_80() {
    mermaid_returns_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_returns_classic_120() {
    mermaid_returns_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_returns_classic_80() {
    mermaid_returns_arm("classic", 80);
}

/// Whether `screen` shows `rows` one under the other, trailing spaces aside.
fn shows_rows(screen: &Json, rows: &[String]) -> bool {
    let case = rows
        .first()
        .and_then(|line| line.strip_prefix("● Before "))
        .expect("incomplete source");
    assert_eq!(
        rows.last(),
        Some(&format!("  After {case}")),
        "incomplete source for {case}"
    );
    let shown: Vec<String> = (0..screen["rows"].array().len())
        .map(|index| row(screen, index))
        .collect();
    shown.windows(rows.len()).any(|window| {
        window
            .iter()
            .zip(rows)
            .all(|(shown, wanted)| shown == wanted.trim_end_matches(' '))
    })
}

/// Ticket 96, AC1, AC3 and AC4 (R82 to R86, D28): the whole `matrix` of the seeded launch of
/// `renderer` at `columns`, typed in its recorded order in one new Session with no Mermaid
/// control, each reply compared with its recording as the drawings are (the visible suffix of
/// `exchange` and `pair` at 80, whose tops scrolled off): `pair`'s flowchart and sequence diagram
/// around Between, the labels, `list` at column 2, `fit` drawn at 120 and source at 80, the
/// fallbacks and the ordinary control; the composer unchanged and each next request carrying
/// every earlier reply verbatim, delimiters included. The fresh-profile launch (`default-*`) and
/// `stock` stay the source evidence of the D28 difference: where they recorded what the seeded
/// launch recorded, Ryuzi shows it; where they recorded source and the seeded launch a drawing,
/// Ryuzi shows the drawing and not that source.
fn mermaid_matrix_arm(renderer: &str, columns: usize) {
    let seeded = format!("seed-{renderer}-{columns}");
    let fresh = format!("default-{renderer}-{columns}");
    let names = mermaid_cases("matrix");
    let cases: Vec<(String, &str)> = names
        .iter()
        .map(|case| (seeded.clone(), case.as_str()))
        .collect();
    let (capture, _) = mermaid_drawings_arm(&cases);
    let mut differences = 0;
    for case in &names {
        let drawn = mermaid_replay(&seeded, case).rows;
        let source = mermaid_replay(&fresh, case).rows;
        let same = drawn == source;
        let differs = matches!(
            case.as_str(),
            "flow" | "sequence" | "branch" | "exchange" | "list" | "pair"
        ) || (case == "fit" && columns == 120);
        assert_eq!(!same, differs, "{seeded} {case}: D28");
        assert_eq!(
            shows_rows(capture.screen(case), &source),
            same,
            "{fresh} {case}: the fresh profile's rows"
        );
        differences += usize::from(!same);
    }
    // Every drawable case at 120; `fit` keeps its source at 80 in both recordings.
    assert_eq!(differences, if columns == 120 { 7 } else { 6 });
    if (renderer, columns) == ("full", 120) {
        let stock = mermaid_replay("stock", "flow").rows;
        assert_eq!(stock, mermaid_replay(&fresh, "flow").rows);
        assert!(!shows_rows(capture.screen("flow"), &stock));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_matrix_fullscreen_120() {
    mermaid_matrix_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_matrix_fullscreen_80() {
    mermaid_matrix_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_matrix_classic_120() {
    mermaid_matrix_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_matrix_classic_80() {
    mermaid_matrix_arm("classic", 80);
}

/// Ticket 96, AC2 and AC3 (R82 to R86): the whole `more` set of `renderer` at `columns`, typed in
/// its recorded order in one new Session, each reply compared with its recording as the drawings
/// are (the visible suffix of the classic `self` and `cycle` at 80): `notes`, `twice`, `self`,
/// `group`, `cycle`, `compact`, `edge`, `over`, then `mixed` with its first fence drawn, its
/// tilde fence in its original capitals and its text control, then `verify`, whose request
/// carries `mixed` verbatim, both kinds of delimiter included. The composer is unchanged and each
/// next request carries every earlier reply.
fn mermaid_more_arm(renderer: &str, columns: usize) {
    let launch = format!("more-{renderer}-{columns}");
    let names = mermaid_cases(&format!("more{columns}"));
    let cases: Vec<(String, &str)> = names
        .iter()
        .map(|case| (launch.clone(), case.as_str()))
        .collect();
    let (_, requests) = mermaid_drawings_arm(&cases);
    let verify = names.iter().position(|case| case == "verify").unwrap();
    assert_eq!(names[verify - 1], "mixed");
    let carried = requests[verify]["messages"]
        .array()
        .iter()
        .rev()
        .find(|message| message["role"].str() == "assistant")
        .map(message_text)
        .unwrap();
    assert_eq!(carried, mermaid_replay(&launch, "mixed").reply);
    for delimiters in [
        "```mermaid\ngraph LR\n",
        "\n```\n",
        "~~~Mermaid\npie\n",
        "\n~~~\n",
    ] {
        assert!(
            carried.contains(delimiters),
            "{delimiters:?} in {carried:?}"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_more_fullscreen_120() {
    mermaid_more_arm("full", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_more_fullscreen_80() {
    mermaid_more_arm("full", 80);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_more_classic_120() {
    mermaid_more_arm("classic", 120);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mermaid_more_classic_80() {
    mermaid_more_arm("classic", 80);
}

/// The Mermaid reader pairs each launch's block keys with its named inputs in order, resolves
/// shared blocks by key, and gives the visible rows, the cells and the clipping recorded.
#[test]
fn the_mermaid_reader_pairs_blocks_with_inputs() {
    let flow = mermaid_replay("seed-full-120", "flow");
    assert_eq!(flow.prompt, "Show flow.");
    assert!(flow.reply.starts_with("Before flow\n\n```mermaid\n"));
    assert_eq!(flow.rows[2], "  mermaid · flowchart");
    assert_eq!(flow.cells[0][0], "fg=#ffffff");
    assert_eq!(flow.cells[0][1], "");
    assert_eq!(flow.cells[2][2..21], vec!["dim".to_owned(); 19][..]);
    assert_eq!(flow.cells[2][21], "");
    assert!(!flow.clipped);
    assert_eq!(flow.columns, 120);
    // `ordinary` is the eleventh input and the eleventh block key of the classic arm at 80.
    let ordinary = mermaid_replay("seed-classic-80", "ordinary");
    assert_eq!(ordinary.rows[2], "  const answer = 42;");
    assert_eq!(ordinary.cells[0][1], "fg=#d77757");
    assert_eq!(ordinary.columns, 80);
    assert_eq!(ordinary.cells[0].len(), 80);
    let reader = mermaid_replay("default-reader-80", "wide");
    assert_eq!(reader.rows[0], format!("{COMMAND}: Before wide"));
    assert_eq!(reader.rows[4].chars().count(), 80);
    let clipped = mermaid_replay("seed-full-80", "exchange");
    assert!(clipped.clipped);
    assert_eq!(clipped.rows.last().unwrap(), "  After exchange");
    let stock = mermaid_replay("stock", "flow");
    assert_eq!(stock.rows[2], "  mermaid");
    assert_eq!(mermaid_mode("stock"), (MermaidRenderer::Fullscreen, SIZE));
    assert_eq!(
        mermaid_mode("more-classic-80"),
        (MermaidRenderer::Classic, (80, 24))
    );
    assert_eq!(
        mermaid_replay("more-full-120", "notes").prompt,
        "Show notes."
    );
}

/// Dropping the last paragraph of a source recording must fail before a negative
/// comparison can mistake missing evidence for the D28 difference.
#[test]
#[should_panic(expected = "incomplete source")]
fn mermaid_rejects_a_truncated_source_comparison() {
    let mut source = mermaid_replay("default-full-120", "flow").rows;
    source.pop();
    shows_rows(&mermaid_fixture()["blocks"]["flow"], &source);
}
