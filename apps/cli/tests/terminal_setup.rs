//! `/terminal-setup` and the terminal identity on a Windows pseudo console, driven through
//! `tools/conpty-capture` and compared with fixtures/terminal/terminal-setup-120x40.json (seams
//! S2 and S4): for each set of terminal variables the comparator was launched with, the menu's
//! description row, the rows the command prints at 120x40 and, after a resize, at 80x24, the
//! files it writes under the temporary home and the global state it records.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::shell::{
    cell_width, exit_by_ctrl_c_twice, keys, resize, row, text, tree, wait_for, Capture, Probe,
    Step, PRODUCT, VERSION,
};

const FIXTURE: &str = "terminal/terminal-setup-120x40.json";
/// The description column of the command menu: Ryuzi's and the comparator's.
const COLUMN: usize = 23;
const COMPARATOR_COLUMN: usize = 32;
/// The variables every launch of the probe sets that a case may leave unset: an empty value
/// counts as unset, as it does for the comparator.
const PROBE_TERMINAL: &str = "WT_SESSION";

fn cases(table: &str) -> Vec<Json> {
    common::fixture(FIXTURE)["cases"]
        .array()
        .iter()
        .filter(|case| case["table"].str() == table)
        .cloned()
        .collect()
}

/// The pointer the recording drew in the menu and the echo row of `case`: '❯' where its
/// variables mark a Unicode terminal, '>' elsewhere (identity.notThisTicket).
fn pointer(case: &Json) -> char {
    case["menu"]["pointer"].str().chars().next().unwrap()
}

/// The first row of the result at 120 columns, as the steps wait for it, after its lead.
fn first_result(case: &Json, home: &str) -> String {
    expected_rows(&case["result"], home, 120, '❯')[1]
        .chars()
        .skip(5)
        .collect()
}

/// The text of a fixture's line with the run folder replaced by the probe's home and the
/// comparator's name by Ryuzi's (ADR 0003).
fn substituted(text: &str, home: &str) -> String {
    text.replace("<run>", home)
        .replace("{productName}", PRODUCT)
}

/// The command's echo row after `pointer`, then the rows of the result's lines wrapped at
/// `columns`: the first after the recorded lead ('⎿', a space and a no-break space), the others
/// five cells in.
fn expected_rows(result: &Json, home: &str, columns: usize, pointer: char) -> Vec<String> {
    let lead = result["lead"].str().to_owned();
    let mut rows = vec![format!("{pointer} /terminal-setup")];
    for line in result["lines"].strings() {
        for piece in wrap(&substituted(&line, home), columns - 5) {
            let prefix = match rows.len() {
                1 => lead.clone(),
                _ => "     ".to_owned(),
            };
            rows.push(format!("{prefix}{piece}").trim_end().to_owned());
        }
    }
    rows
}

/// The rows of the command's echo and result on `screen`: from the echo row after `pointer` to
/// the last non-blank row before the composer's top rule. When the echo row has scrolled away,
/// the rows above the rule.
fn shown_block(screen: &Json, pointer: char) -> Vec<String> {
    let rows: Vec<String> = (0..screen["rows"].array().len())
        .map(|index| row(screen, index))
        .collect();
    let start = rows
        .iter()
        .position(|row| *row == format!("{pointer} /terminal-setup"))
        .unwrap_or(0);
    let mut block: Vec<String> = rows[start..]
        .iter()
        .take_while(|row| !row.starts_with('─'))
        .cloned()
        .collect();
    while block.last().is_some_and(|row| row.is_empty()) {
        block.pop();
    }
    block
}

fn cells(text: &str) -> usize {
    text.chars().map(cell_width).sum()
}

/// `text` wrapped in `width` cells as the recording wraps a result line (`followsWrapRule`): at
/// single spaces, rows filled greedily; a word wider than a row breaks by character from the row
/// it follows unless that takes more rows than starting a new one; after an exactly full row
/// the next starts without the space; leading spaces stay.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for (index, word) in text.split(' ').enumerate() {
        let length = cells(word);
        let mut used = cells(rows.last().unwrap());
        if index > 0 {
            if used >= width {
                rows.push(String::new());
                used = 0;
            }
            rows.last_mut().unwrap().push(' ');
            used += 1;
        }
        if length > width {
            let this_row = 1 + (length - (width - used) - 1) / width;
            let next_row = (length - 1) / width;
            if next_row < this_row {
                rows.push(String::new());
                used = 0;
            }
            let mut chars = word.chars().peekable();
            while let Some(c) = chars.next() {
                if used + cell_width(c) > width {
                    rows.push(String::new());
                    used = 0;
                }
                rows.last_mut().unwrap().push(c);
                used += cell_width(c);
                if used == width && chars.peek().is_some() {
                    rows.push(String::new());
                    used = 0;
                }
            }
            continue;
        }
        if used > 0 && length > 0 && used + length > width {
            rows.push(String::new());
        }
        rows.last_mut().unwrap().push_str(word);
    }
    rows.iter()
        .enumerate()
        .map(|(index, row)| match row.strip_prefix(' ') {
            Some(rest) if index > 0 && !rest.trim().is_empty() => rest.trim_end().to_owned(),
            _ => row.trim_end().to_owned(),
        })
        .collect()
}

/// The menu's rows for `/terminal-setup` with `description` from `column` on, wrapped at words
/// in the 120 columns less the column and two cells, the first after the selected entry's
/// pointer and its label.
fn menu_rows(description: &str, pointer: char, column: usize) -> Vec<String> {
    wrap(description, 120 - 2 - column)
        .into_iter()
        .enumerate()
        .map(|(index, text)| match index {
            0 => format!(
                "  {pointer} {:<width$}{text}",
                "/terminal-setup",
                width = column - 4
            ),
            _ => format!("{}{text}", " ".repeat(column)),
        })
        .collect()
}

/// The menu's rows as the fixture recorded them: the comparator's column, 32 cells, follows
/// its own longest command name. Ryuzi's follows its own commands, 23 cells (as
/// apps/cli/tests/terminal_discovery.rs lays out every menu).
fn expected_menu(case: &Json) -> Vec<String> {
    let menu = &case["menu"];
    let description = menu["description"].str();
    let pointer = pointer(case);
    assert_eq!(
        menu_rows(description, pointer, COMPARATOR_COLUMN),
        menu["rows"].strings(),
        "{}: the recorded menu rows",
        case["name"].str()
    );
    menu_rows(description, pointer, COLUMN)
}

fn shown_menu(screen: &Json, rows: usize, pointer: char) -> Vec<String> {
    let all: Vec<String> = (0..screen["rows"].array().len())
        .map(|index| row(screen, index))
        .collect();
    let start = all
        .iter()
        .position(|row| row.starts_with(&format!("  {pointer} /terminal-setup ")))
        .unwrap_or_else(|| panic!("no menu row: {all:#?}"));
    all[start..start + rows].to_vec()
}

/// The files the launch left under the home with their text, sorted; a backup's random part is
/// written `{hex8}`.
fn files_under(home: &Path) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = tree(home)
        .into_iter()
        .filter(|entry| home.join(entry).is_file())
        .map(|entry| {
            let text = fs::read_to_string(home.join(&entry)).unwrap();
            let name = match entry.rsplit_once(".bak") {
                Some((stem, "")) if stem.len() > 9 && stem.as_bytes()[stem.len() - 9] == b'.' => {
                    let (base, hex) = stem.split_at(stem.len() - 8);
                    assert!(
                        hex.chars()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                        "{entry}"
                    );
                    format!("{base}{{hex8}}.bak")
                }
                _ => entry,
            };
            (name, text)
        })
        .collect();
    files.sort();
    files
}

fn expected_files(case: &Json, home: &str) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = case["files"]
        .array()
        .iter()
        .map(|file| {
            let text = file["text"].str().replace("<run>", home);
            (file["path"].str().to_owned(), text)
        })
        .collect();
    files.sort();
    files
}

fn launch(probe: &Probe, case: &Json, steps: &[Step]) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    if let Some(Json::Object(seeded)) = case.get("seeded") {
        for (name, text) in seeded {
            let path = probe.home.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text.str()).unwrap();
        }
    }
    if let Some(folders) = case.get("seededFolders") {
        for name in folders.strings() {
            fs::create_dir_all(probe.home.join(name)).unwrap();
        }
    }
    let Json::Object(variables) = &case["variables"] else {
        panic!("variables is not an object")
    };
    let names: Vec<&'static str> = variables
        .iter()
        .map(|(name, _)| &*Box::leak(name.clone().into_boxed_str()))
        .collect();
    let mut extra: Vec<(&'static str, String)> = names
        .iter()
        .zip(variables)
        .map(|(name, (_, value))| (*name, value.str().to_owned()))
        .collect();
    if !names.contains(&PROBE_TERMINAL) {
        extra.push((PROBE_TERMINAL, String::new()));
    }
    probe.launch_with(&[], &workspace, (120, 40), steps, &extra)
}

fn run_steps(case: &Json, home: &str, second: bool) -> Vec<Step> {
    // The menu is read once its row is drawn: a snapshot right after the typing can come before it.
    let described = wrap(case["menu"]["description"].str(), 120 - 2 - COLUMN).remove(0);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("typed", "/terminal-setup"),
        wait_for("menu", &described),
        keys("run", &["Enter"]),
        wait_for("result", &first_result(case, home)),
    ];
    if second {
        let again = expected_rows(&case["secondRun"], home, 120, '❯');
        let again: String = again[1].chars().skip(5).collect();
        steps.extend([
            text("menu-2", "/terminal-setup"),
            keys("run-2", &["Enter"]),
            wait_for("result-2", &again),
        ]);
    } else {
        steps.push(resize("small", 80, 24));
    }
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// Runs `/terminal-setup` once for `case` and compares the menu row, the rows at both sizes,
/// the files and the global state.
fn check_case(case: &Json) {
    let name = case["name"].str();
    let probe = Probe::new();
    let home = probe.home.to_string_lossy().into_owned();
    let capture = launch(&probe, case, &run_steps(case, &home, false));
    let pointer = pointer(case);
    let menu = expected_menu(case);
    assert_eq!(
        shown_menu(capture.screen("menu"), menu.len(), pointer),
        menu,
        "{name}: the menu's description row"
    );
    assert!(
        case["followsWrapRule"].bool(),
        "{name}: the recording's rows follow the wrap rule"
    );
    assert_eq!(
        case["result"]["rows"][0].str(),
        format!("{pointer} /terminal-setup"),
        "{name}: the recorded echo row"
    );
    assert_eq!(
        shown_block(capture.screen("result"), pointer),
        expected_rows(&case["result"], &home, 120, pointer),
        "{name}: the rows at 120x40"
    );
    // A block taller than the 80x24 screen shows its end, as many rows as the recording does.
    let mut small = expected_rows(&case["result"], &home, 80, pointer);
    if case["resultAt80x24"]["echoRow"] == Json::Null {
        let shown = case["resultAt80x24"]["rows"].array().len();
        small.drain(..small.len() - shown);
    }
    assert_eq!(
        shown_block(capture.screen("small"), pointer),
        small,
        "{name}: the rows at 80x24"
    );
    assert_eq!(
        files_under(&probe.home),
        expected_files(case, &home),
        "{name}: the files under the home"
    );
    if let Some(folders) = case.get("foldersLeft") {
        for folder in folders.strings() {
            assert!(
                probe.home.join(&folder).is_dir(),
                "{name}: the seeded folder {folder} is left"
            );
        }
    }
    assert_eq!(
        probe.global_state().get("shiftEnterKeyBindingInstalled"),
        case["state"].get("shiftEnterKeyBindingInstalled"),
        "{name}: shiftEnterKeyBindingInstalled"
    );
    assert_eq!(capture.exit_code(), 0, "{name}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn each_identity_runs_the_recorded_setup() {
    for case in cases("identities") {
        check_case(&case);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn two_variables_set_together_run_the_setup_of_the_first_in_order() {
    for case in cases("pairs") {
        check_case(&case);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_setup_over_files_the_user_already_has() {
    for case in cases("existing") {
        check_case(&case);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_second_run_finds_the_binding_installed() {
    for case in cases("twice") {
        let name = case["name"].str();
        let probe = Probe::new();
        let home = probe.home.to_string_lossy().into_owned();
        let capture = launch(&probe, &case, &run_steps(&case, &home, true));
        let pointer = pointer(&case);
        let rows = expected_rows(&case["secondRun"], &home, 120, pointer);
        let screen = capture.screen("result-2");
        let all: Vec<String> = (0..screen["rows"].array().len())
            .map(|index| row(screen, index))
            .collect();
        let second = all
            .iter()
            .rposition(|row| *row == format!("{pointer} /terminal-setup"))
            .unwrap_or_else(|| panic!("{name}: no second echo row: {all:#?}"));
        let shown: Vec<String> = all[second..second + rows.len()].to_vec();
        assert_eq!(shown, rows, "{name}: the second run's rows");
        assert_eq!(
            files_under(&probe.home),
            expected_files(&case, &home),
            "{name}: the files under the home"
        );
        assert_eq!(
            probe.global_state().get("shiftEnterKeyBindingInstalled"),
            case["state"].get("shiftEnterKeyBindingInstalled"),
            "{name}: shiftEnterKeyBindingInstalled"
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn remote_editor_gives_local_instructions_without_writing_settings() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("menu", "/terminal-setup"),
        keys("run", &["Enter"]),
        wait_for("result", "For smoother scrolling"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[
            ("TERM_PROGRAM", "vscode".into()),
            ("VSCODE_GIT_ASKPASS_MAIN", ".vscode-server/bin/git".into()),
        ],
    );
    assert!(files_under(&probe.home).is_empty());
    let rows = shown_block(capture.screen("result"), '❯');
    assert!(rows[1].ends_with("Can't install keybindings from a remote VSCode session."));
    assert!(rows
        .iter()
        .any(|row| row.contains("Preferences: Open Keyboard Shortcuts (JSON)")));
    assert_eq!(
        &rows[rows.len() - 2..],
        [
            "     To fix garbled text, set \"terminal.integrated.gpuAcceleration\": \"off\" in VSCode settings (undo: set it back to",
            "     \"auto\").",
        ]
    );
    assert_eq!(
        probe.global_state().get("shiftEnterKeyBindingInstalled"),
        Some(&Json::Bool(true))
    );
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn remote_iterm_session_describes_clipboard_access_without_changing_it() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("typed", "/terminal-setup"),
        wait_for("menu", "Turn on iTerm2 clipboard access for /copy"),
        keys("run", &["Enter"]),
        wait_for("result", "You seem to be connected from iTerm2"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[
            ("TERM_PROGRAM", "tmux".into()),
            ("LC_TERMINAL", "iTerm2".into()),
            ("__CFBundleIdentifier", "com.googlecode.iterm2".into()),
        ],
    );
    assert_eq!(
        shown_menu(capture.screen("menu"), 1, '❯'),
        menu_rows("Turn on iTerm2 clipboard access for /copy", '❯', COLUMN)
    );
    let rows = shown_block(capture.screen("result"), '❯');
    assert!(rows
        .last()
        .unwrap()
        .ends_with("\"Applications in terminal may access clipboard\""));
    assert!(files_under(&probe.home).is_empty());
    assert_eq!(capture.exit_code(), 0);
}
