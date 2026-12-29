//! Spell checking of the draft on a Windows pseudo console, driven through `tools/conpty-capture`
//! with a stand-in checker (`tools/spell-peer`) copied under the checkers' names into a folder
//! first on PATH, and checked against fixtures/terminal/draft-spelling-120x40.json (seam AS2):
//! the draft row and its cell styles after each step, in both renderers, and what the stand-in
//! was started with and read, for each case of settings, checkers, language and colour.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;
#[path = "common/spell_peer.rs"]
mod spell_peer;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_for_underlined,
    Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
/// The time a step's marks take to show: the draft settles for 250 ms before its words are asked
/// for (chunk-7efwbsvy.js `t1o`), then the checker starts and answers. The recording waited 2 s.
const SETTLED_MS: u64 = 1500;

fn fixture() -> Json {
    common::fixture("terminal/draft-spelling-120x40.json")
}

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// The words marked in the recorded draft row of a step.
fn marked(recorded: &Json) -> Vec<String> {
    let rows = recorded_rows(recorded);
    let at = draft_row(&rows);
    let cells = recorded_cells(recorded, &rows, at);
    let mut words = vec![String::new()];
    for (c, style) in rows[at].chars().zip(&cells) {
        if style.contains("underline") {
            words.last_mut().unwrap().push(c);
        } else if !words.last().unwrap().is_empty() {
            words.push(String::new());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

/// A step's input as the recording sent it, the time for marks it must not show, and the wait for
/// those it shows: the checker is a process of its own, which starts and answers in its own time.
fn step(recorded: &Json) -> [Step; 3] {
    let label = recorded["step"].str();
    let input = &recorded["input"];
    let send = match input.get("text") {
        Some(typed) => text(&format!("send-{label}"), typed.str()),
        None => {
            let names: Vec<&str> = input["keys"].array().iter().map(Json::str).collect();
            keys(&format!("send-{label}"), &names)
        }
    };
    let settled = sleep(&format!("settled-{label}"), SETTLED_MS);
    [
        send,
        settled,
        wait_for_underlined(label, "❯", &marked(recorded)),
    ]
}

/// The index of the draft's first row: the last row that starts with the pointer.
fn draft_row(rows: &[String]) -> usize {
    rows.iter()
        .rposition(|text| text.starts_with('❯'))
        .expect("a draft row")
}

/// The recorded rows of a step, as a list.
fn recorded_rows(step: &Json) -> Vec<String> {
    let mut rows = vec![String::new(); step["size"]["rows"].integer() as usize];
    let Json::Object(members) = &step["rows"] else {
        panic!("rows of {}", step["step"].str());
    };
    for (index, text) in members {
        rows[index.parse::<usize>().unwrap()] = text.str().to_owned();
    }
    rows
}

/// The cell styles of the recorded `row`, as [`cell_styles`] gives them for a capture.
fn recorded_cells(step: &Json, rows: &[String], row: usize) -> Vec<String> {
    let screen = Json::Object(vec![
        (
            "rows".to_owned(),
            Json::Array(rows.iter().cloned().map(Json::String).collect()),
        ),
        ("size".to_owned(), step["size"].clone()),
        ("styles".to_owned(), step["styles"].clone()),
    ]);
    cell_styles(&screen, row)
}

/// Sets up the case's settings, PATH folder and arguments, runs its steps, and checks each
/// step's draft row and its styles, then what the stand-in checker was started with and read.
fn check(name: &str) {
    let fixture = fixture();
    let case = &fixture["cases"][name];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let settings = &case["settings"];
    probe.write_settings(&settings["user"].to_text());
    for (source, file) in [
        ("project", "settings.json"),
        ("local", "settings.local.json"),
    ] {
        if let Some(block) = settings.get(source) {
            fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
            fs::write(workspace.join(".ryuzi").join(file), block.to_text()).unwrap();
        }
    }
    let flag = workspace.join("flag-settings.json");
    if let Some(block) = settings.get("flag") {
        fs::write(&flag, block.to_text()).unwrap();
    }
    let folder = probe.dir("bin");
    for checker in case["pathFolder"].array() {
        fs::copy(
            spell_peer::peer(),
            folder.join(format!("{}.exe", checker.str())),
        )
        .unwrap();
    }
    let args: Vec<String> = case["argv"]
        .array()
        .iter()
        .map(|arg| arg.str().replace(r"<run>\ws", &workspace.to_string_lossy()))
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut steps = vec![composer()];
    for recorded in case["steps"].array() {
        steps.extend(step(recorded));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let path = format!(r"{};C:\Windows\System32;C:\Windows", folder.display());
    let extra = [("PATH", path)];
    let capture = if case["noColor"].bool() {
        probe.launch_with(&args, &workspace, SIZE, &steps, &extra)
    } else {
        probe.launch_coloured(&args, &workspace, SIZE, &steps, &extra)
    };
    for recorded in case["steps"].array() {
        let label = recorded["step"].str();
        let context = format!("{name}, {label}");
        let expected_rows = recorded_rows(recorded);
        let expected_row = draft_row(&expected_rows);
        let screen = capture.screen(label);
        let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
        let actual_row = draft_row(&rows);
        assert_eq!(
            rows[actual_row].trim_end(),
            expected_rows[expected_row].trim_end(),
            "{context}: draft row"
        );
        assert_eq!(
            cell_styles(screen, actual_row),
            recorded_cells(recorded, &expected_rows, expected_row),
            "{context}: cell styles of the draft row"
        );
    }
    check_checker(name, case, &folder);
}

/// The stand-in started, with the recorded arguments, and read the recorded lines; or none
/// started.
fn check_checker(name: &str, case: &Json, folder: &Path) {
    let logs: Vec<_> = ["aspell", "hunspell", "ispell"]
        .into_iter()
        .filter(|checker| folder.join(format!("{checker}.log")).is_file())
        .collect();
    let recorded = &case["checker"];
    if *recorded == Json::Null {
        assert_eq!(logs, Vec::<&str>::new(), "{name}: no checker starts");
        return;
    }
    assert_eq!(
        logs,
        [recorded["started"].str()],
        "{name}: the checker started"
    );
    let log = fs::read_to_string(folder.join(format!("{}.log", logs[0]))).unwrap();
    let mut lines = log.lines();
    let args = lines.next().unwrap().strip_prefix("args\t").unwrap();
    assert_eq!(
        Json::parse(args),
        recorded["args"].clone(),
        "{name}: the checker's arguments"
    );
    let read: Vec<String> = lines
        .filter_map(|line| line.strip_prefix("in\t"))
        .map(|line| Json::parse(line).str().to_owned())
        .collect();
    let expected: Vec<String> = recorded["lines"]
        .array()
        .iter()
        .filter_map(|line| line.get("in"))
        .map(|line| line.str().to_owned())
        .collect();
    assert_eq!(read, expected, "{name}: the lines the checker read");
}

/// auto finds aspell first; the marks follow the draft as it is typed, extended and corrected.
#[test]
#[ignore]
fn auto_all() {
    check("auto-all");
}

#[test]
#[ignore]
fn named_checkers() {
    for name in [
        "named-hunspell",
        "named-ispell",
        "named-aspell-absent",
        "unknown-checker",
    ] {
        check(name);
    }
}

#[test]
#[ignore]
fn auto_without_aspell_and_no_checker() {
    for name in ["auto-hunspell-only", "auto-ispell-only", "missing"] {
        check(name);
    }
}

#[test]
#[ignore]
fn languages() {
    for name in [
        "lang-aspell",
        "lang-hunspell",
        "lang-ispell",
        "lang-invalid",
    ] {
        check(name);
    }
}

#[test]
#[ignore]
fn colours() {
    for name in [
        "color-magenta",
        "color-hex",
        "color-rgb",
        "color-ansi256",
        "color-bad",
        "theme-light",
        "nocolor",
    ] {
        check(name);
    }
}

#[test]
#[ignore]
fn enabled_values() {
    for name in ["disabled", "unset", "absent", "enabled-string"] {
        check(name);
    }
}

#[test]
#[ignore]
fn settings_sources() {
    for name in [
        "flag",
        "flag-over-user",
        "flag-precedence",
        "flag-invalid",
        "project",
        "local",
    ] {
        check(name);
    }
}

#[test]
#[ignore]
fn classic_renderer() {
    check("classic");
}

#[test]
#[ignore]
fn cursor_in_a_misspelled_word() {
    check("cursor-in-word");
}

/// The underlined cells of `row` of `screen`, as runs of (first column, end column, style).
fn underlined(screen: &Json, row: usize) -> Vec<(usize, usize, String)> {
    let mut runs: Vec<(usize, usize, String)> = Vec::new();
    for (column, cell) in cell_styles(screen, row).into_iter().enumerate() {
        if !cell.split(',').any(|attr| attr == "underline") {
            continue;
        }
        match runs.last_mut() {
            Some((_, end, style)) if *end == column && *style == cell => *end += 1,
            _ => runs.push((column, column + 1, cell)),
        }
    }
    runs
}

/// fixtures/terminal/prompt-review-120x40.json, spell: the same misspellings typed in the prompt
/// mode, after `!` in shell mode and back in the prompt mode. Shell text is neither asked for nor
/// marked, also a word already known as misspelled; back in the prompt mode the new words are asked
/// for and every misspelling is marked (chunk-7efwbsvy.js `$Ie`, `active` only in the prompt
/// mode). The sleeps are the recording's: what it shows is that nothing comes in that time.
#[test]
#[ignore]
fn shell_mode_turns_spell_checking_off() {
    let fixture = common::fixture("terminal/prompt-review-120x40.json");
    let case = &fixture["cases"]["spell"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(
        r#"{"theme":"auto","disableAutoMode":"disable","spellcheck":{"enabled":true}}"#,
    );
    let folder = probe.dir("bin");
    for checker in ["aspell", "hunspell", "ispell"] {
        fs::copy(spell_peer::peer(), folder.join(format!("{checker}.exe"))).unwrap();
    }
    let mut steps = vec![composer()];
    let mut labels = Vec::new();
    let recorded_steps = fixture["steps"]["spell"].array();
    for (at, recorded) in recorded_steps.iter().enumerate() {
        if let Some(typed) = recorded.get("type") {
            steps.push(text(&format!("send-{at}"), typed.str()));
        } else if let Some(names) = recorded.get("keys") {
            let names: Vec<&str> = names.array().iter().map(Json::str).collect();
            steps.push(keys(&format!("send-{at}"), &names));
        } else if let Some(ms) = recorded.get("sleepMs") {
            // The snapshot that follows the sleep is taken under its name.
            let label = recorded_steps[at + 1]["snapshot"].str();
            steps.push(sleep(label, ms.integer() as u64));
            labels.push(label);
        }
    }
    steps.extend(exit_by_ctrl_c_twice());
    let path = format!(r"{};C:\Windows\System32;C:\Windows", folder.display());
    let capture = probe.launch_coloured(&[], &workspace, SIZE, &steps, &[("PATH", path)]);
    for label in labels {
        let shown = &case[label];
        let screen = capture.screen(label);
        let draft = shown["rows"]["37"].str();
        // The space after the prompt is a no-break space or not, as either side wrote the row.
        let plain = |row: &str| row.replace('\u{a0}', " ").trim_end().to_owned();
        assert_eq!(plain(&row(screen, 37)), plain(draft), "{label}: draft row");
        let recorded_screen = Json::Object(vec![
            (
                "rows".to_owned(),
                Json::Array(
                    (0..SIZE.1)
                        .map(|at| match at {
                            37 => Json::String(draft.to_owned()),
                            _ => Json::String(String::new()),
                        })
                        .collect(),
                ),
            ),
            (
                "size".to_owned(),
                Json::parse(r#"{"columns":120,"rows":40}"#),
            ),
            ("styles".to_owned(), shown["styles"].clone()),
        ]);
        assert_eq!(
            underlined(screen, 37),
            underlined(&recorded_screen, 37),
            "{label}: the marked words"
        );
    }
    let log = fs::read_to_string(folder.join("aspell.log")).unwrap();
    let read: Vec<String> = log
        .lines()
        .filter_map(|line| line.strip_prefix("in\t"))
        .map(|line| Json::parse(line).str().to_owned())
        .collect();
    let expected: Vec<String> = case["checker"]
        .array()
        .iter()
        .filter_map(|line| line.str().strip_prefix("in\t"))
        .map(|line| Json::parse(line).str().to_owned())
        .collect();
    assert_eq!(read, expected, "the lines the checker read");
}
