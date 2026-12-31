//! What /diff shows beside the fullscreen transcript (F02 R74), against
//! fixtures/terminal/diff-sidebar-120x40.json. Its keys and clicks in the recorded cases are
//! replayed without a console in `tui/diff_panel/beside/tests.rs`.

use super::*;
use crate::common::shell::{observe_text, raw, resize};
use crate::mouse::report;

const FIXTURE: &str = "diff-sidebar-120x40.json";
const SHOWN: &str = "⎿ \u{a0}Diff panel shown";
const HIDDEN: &str = "⎿ \u{a0}Diff panel hidden";
const CLOSE: &str = "✕";
const TOO_NARROW: &str = "Resize your terminal to at least 110 columns to show the diff panel";

/// The files of the recording, the sidebar's own case `name` and a repository of them. The boxed
/// panel's fixture has the files and the settings.
fn bench() -> (Bench, Vec<String>) {
    let case = case();
    let argv = case.argv().iter().map(|arg| (*arg).to_owned()).collect();
    (Bench::new(&case), argv)
}

fn case() -> Case {
    let mut case = Case::new("diff-panel-120x40.json", "diff-inline");
    case.recorded["userSettings"]["tui"] = json!("fullscreen");
    case
}

fn recording() -> Value {
    let path = format!(
        "{}/../../tests/fixtures/terminal/{FIXTURE}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn step(name: &str, launch: Option<i64>, label: &str) -> Value {
    let fixture = recording();
    let mut cases = fixture["cases"].as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name && case["launch"].as_i64() == launch);
    let case = case.unwrap();
    let mut steps = case["steps"].as_array().unwrap().iter();
    steps.find(|step| step["step"] == label).unwrap().clone()
}

/// The column of the line between the transcript and the changes on the screen `label`, and the
/// rows right of it.
fn pane(capture: &Capture, label: &str) -> Option<(usize, Vec<String>)> {
    let rows = rows(capture, label);
    let first: Vec<char> = rows[0].chars().collect();
    let border = first.iter().position(|&cell| cell == '│')?;
    let part = |row: &String| {
        let row: String = row.chars().skip(border).collect();
        row.strip_prefix('│').map(|row| row.trim_end().to_owned())
    };
    Some((border, rows.iter().map_while(part).collect()))
}

fn assert_pane(capture: &Capture, label: &str, recorded: &Value) {
    let (border, shown) = pane(capture, label).unwrap_or_else(|| panic!("no changes at {label}"));
    assert_eq!(json!(border), recorded["border"], "{label}");
    assert_eq!(json!(shown), recorded["pane"], "{label}");
    // What stands under both has the whole width.
    let rule = &rows(capture, label)[36];
    assert!(rule.starts_with(&"─".repeat(border + 1)), "{label}: {rule}");
}

fn preference(bench: &Bench) -> Value {
    let state = fs::read_to_string(bench.probe.global_state_path()).unwrap();
    serde_json::from_str::<Value>(&state).unwrap()["diffSidebarOpen"].clone()
}

fn prefer(bench: &Bench, open: Option<bool>) {
    let path = bench.probe.global_state_path();
    let mut state: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let state_file = state.as_object_mut().unwrap();
    state_file.remove("diffSidebarOpen");
    state_file.extend(open.map(|open| ("diffSidebarOpen".to_owned(), json!(open))));
    fs::write(path, state.to_string()).unwrap();
}

/// A press and a release of the left button at `row` and `column`.
fn click(label: &str, row: i64, column: i64) -> Step {
    let cell = |button, end| report(button, row, column, end);
    raw(
        label,
        &format!("{}{}{}", cell(35, 'M'), cell(0, 'M'), cell(0, 'm')),
    )
}

/// The matrix of the recording: what a launch shows at rest and after its first file edit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_changes_open_by_themselves_by_width_and_preference() {
    let fixture = recording();
    let matrix = fixture["matrix"].as_array().unwrap();
    assert_eq!(matrix.len(), 12);
    for recorded in matrix {
        let columns = recorded["columns"].as_u64().unwrap() as usize;
        let kept = match recorded["diffSidebarOpen"].as_str().unwrap() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        };
        let name = format!("{columns} {kept:?}");
        let (bench, argv) = bench();
        prefer(&bench, kept);
        let mock = bench.mock(&bench.turns()[..3], &[]);
        let mut steps = vec![started()];
        steps.extend(say("one", "Change the third line.", "ONE-DONE"));
        let opens = &recorded["border after the first Edit"];
        steps.push(match opens.is_null() {
            true => observe_text("after", CLOSE, 1500),
            false => wait_for("after", "[ ask ]"),
        });
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let capture = bench.launch_sized(&mock, &argv, steps, &[], (columns, 40));
        assert!(pane(&capture, "composer").is_none(), "{name}");
        let border = pane(&capture, "after").map(|(border, _)| border);
        assert_eq!(json!(border), *opens, "{name}");
        // Only a person's opening and closing is remembered.
        assert_eq!(preference(&bench), json!(kept), "{name}");
    }
}

/// Outside a repository there is nothing to open, also for who left the changes open.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn nothing_opens_outside_a_repository() {
    let case = case();
    let bench = Bench::without_a_repository(&case);
    prefer(&bench, Some(true));
    let mock = bench.mock(&bench.turns()[..3], &[]);
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.push(observe_text("after", CLOSE, 1500));
    steps.extend(slash("/diff"));
    steps.push(wait_for("said", "isn't in a git repository"));
    let capture = bench.launch_sized(&mock, &case.argv(), steps, &[], (150, 40));
    assert!(pane(&capture, "after").is_none());
    assert!(pane(&capture, "said").is_none());
    assert_eq!(preference(&bench), json!(true));
}

/// (cases relaunch, relaunch-continue and auto-plain-150)
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_next_launch_remembers_whether_the_changes_were_open() {
    let (bench, argv) = bench();
    let path = |name: &str| bench.ws.join(name).display().to_string();
    let write = |name: &str, text: &str| {
        let input = json!({"file_path": path(name), "content": text}).to_string();
        tool_use_script(
            &format!("msg_{name}"),
            &format!("toolu_{name}"),
            "Write",
            &input,
        )
    };
    let mut replies = bench.turns()[..3].to_vec();
    replies.push(write("notes.md", "# Notes\n\nfirst\n"));
    replies.push(text_script("msg_n", "TWO-DONE"));
    replies.push(write("more.md", "m\n"));
    replies.push(text_script("msg_m", "THREE-DONE"));
    let mock = bench.mock(&replies, &[]);
    let mut argv: Vec<&str> = argv.iter().map(String::as_str).collect();

    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.extend(slash("/diff"));
    steps.extend([wait_for("said", SHOWN), wait_for("open", "[ ask ]")]);
    let capture = bench.launch(&mock, &argv, steps, &[]);
    assert_pane(&capture, "open", &step("relaunch", None, "open"));
    assert_eq!(preference(&bench), json!(true));

    let mut steps = vec![started()];
    steps.extend(say("two", "Write the notes.", "TWO-DONE"));
    steps.push(wait_for("open", "notes.md (untracked)"));
    steps.extend(slash("/diff"));
    steps.extend([wait_for("said", HIDDEN), wait_gone("closed", CLOSE)]);
    let capture = bench.launch(&mock, &argv, steps, &[]);
    assert!(pane(&capture, "composer").is_none());
    assert_pane(&capture, "open", &step("relaunch", Some(2), "t2-late"));
    assert_eq!(preference(&bench), json!(false));

    let mut steps = vec![started()];
    steps.extend(say("three", "Write more.", "THREE-DONE"));
    steps.push(observe_text("still", CLOSE, 1500));
    steps.extend(slash("/diff"));
    steps.push(wait_for("open", "more.md (untracked)"));
    let capture = bench.launch(&mock, &argv, steps, &[]);
    assert!(pane(&capture, "still").is_none());
    assert_eq!(preference(&bench), json!(true));

    // The Session's own files are its own after it is continued too.
    argv.push("--continue");
    let steps = vec![started(), wait_for("open", "more.md (untracked)")];
    let capture = bench.launch(&mock, &argv, steps, &[]);
    let (_, shown) = pane(&capture, "open").unwrap();
    assert!(shown[1].starts_with("1 file changed "), "{shown:#?}");
    assert!(shown.contains(&"+2 files edited before this session (show)".to_owned()));
}

/// (cases narrow and narrow-plain) `/diff` needs room beside the transcript, and open changes say
/// so when the screen has lost it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_screen_narrower_than_110_columns_says_so() {
    let (bench, argv) = bench();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mock = bench.mock(&bench.turns()[..3], &[]);
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.extend(slash("/diff"));
    steps.push(wait_for("refused", &format!("{NEXT}{TOO_NARROW}")));
    steps.push(resize("to-110", 110, 40));
    steps.push(observe_text("at-110", CLOSE, 1500));
    steps.extend(slash("/diff"));
    steps.push(wait_for("wide", "[ ask ]"));
    steps.push(resize("to-100", 100, 40));
    steps.push(wait_for("at-100", &format!("│ {TOO_NARROW}")));
    steps.push(resize("to-110-again", 110, 40));
    steps.push(wait_for("back", "[ ask ]"));
    steps.push(resize("to-100-again", 100, 40));
    steps.push(wait_gone("gone", "[ ask ]"));
    steps.extend(slash("/diff"));
    steps.extend([wait_for("said", HIDDEN), wait_gone("again", CLOSE)]);
    let capture = bench.launch_sized(&mock, &argv, steps, &[], (109, 40));
    assert!(pane(&capture, "at-110").is_none());
    assert_pane(&capture, "wide", &step("narrow", None, "wide"));
    assert_pane(&capture, "back", &step("narrow", None, "wide"));
    let recorded = step("narrow", None, "at-100");
    let recorded = recorded["rows"].as_array().unwrap();
    let shown = rows(&capture, "at-100");
    assert_eq!(json!(shown[32..36]), json!(recorded[32..36]));
}

/// A prompt of a Turn stands under the transcript with the changes beside both, `/model` across
/// the screen, and the detailed transcript has all of it (the `over` case).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_prompt_stands_beside_the_changes() {
    let (bench, argv) = bench();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let settings = json!({"theme": "auto", "tui": "fullscreen", "permissions":
        {"allow": ["Read", "Edit"], "ask": ["Bash"]}});
    bench.probe.write_settings(&settings.to_string());
    prefer(&bench, Some(true));
    let mut replies = bench.turns()[..3].to_vec();
    let command = json!({"command": "echo asked", "description": "Step 2"}).to_string();
    replies.push(tool_use_script("msg_b", "toolu_b", "Bash", &command));
    replies.push(text_script("msg_2", "TWO-DONE"));
    let mock = bench.mock(&replies, &[]);
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.push(wait_for("open", "[ ask ]"));
    steps.extend([text("type-two", "Run it."), keys("send-two", &["Enter"])]);
    steps.push(wait_for("asked", "Do you want to proceed?"));
    steps.push(keys("yes", &["Enter"]));
    steps.push(wait_for("two", "TWO-DONE"));
    steps.push(keys("detail", &["Ctrl+O"]));
    steps.push(wait_for("detailed", DETAILED));
    steps.push(keys("undetail", &["Ctrl+O"]));
    steps.push(wait_for("undetailed", "[ ask ]"));
    steps.extend(slash("/model"));
    steps.push(wait_for("model", "Esc to cancel"));
    steps.push(keys("leave-model", &["Escape"]));
    steps.push(wait_gone("left-model", "Esc to cancel"));
    let capture = bench.launch(&mock, &argv, steps, &[]);
    let (border, shown) = pane(&capture, "asked").unwrap();
    assert_eq!((border, shown.len()), (70, 40));
    let asked = rows(&capture, "asked");
    let options = asked.iter().find(|row| row.contains("❯ 1. Yes")).unwrap();
    assert!(options.ends_with('│'), "{options}");
    assert!(pane(&capture, "detailed").is_none());
    let (_, shown) = pane(&capture, "model").unwrap();
    assert!(shown.len() < 36, "{}", shown.len());
}

/// The mouse on the border between them: a selection stays on its side, `[ ask ]` and `✕` are
/// pressed, and `✕` is remembered as /diff is (the `mouse` case). Ctrl+X Tab and Ctrl+X X do the
/// same from the keys.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_mouse_and_the_chords_reach_the_changes() {
    let (bench, argv) = bench();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    prefer(&bench, Some(true));
    let mock = bench.mock(&bench.turns()[..3], &[]);
    let waits = "  ⚠ a.txt rides your next prompt (press asked ✓ to drop it)";
    let drag = |label: &str, from: (i64, i64), to: (i64, i64)| {
        raw(
            label,
            &format!(
                "{}{}{}",
                report(0, from.0, from.1, 'M'),
                report(32, to.0, to.1, 'M'),
                report(0, to.0, to.1, 'm')
            ),
        )
    };
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.extend([
        wait_for("open", "[ ask ]"),
        click("click-ask", 6, 114),
        wait_for("asked", waits),
        click("click-ask-again", 6, 114),
        wait_gone("dropped", waits),
        drag("drag-left", (12, 8), (14, 90)),
        // Each copy by its own notice: the first one may still stand when the second is made.
        wait_for("left", "copied 29 chars"),
        drag("drag-right", (9, 80), (11, 30)),
        wait_for("right", "copied 12 chars"),
        keys("unselect", &["Escape"]),
        keys("focus", &["Ctrl+X", "Tab"]),
        wait_gone("focused", "? for shortcuts"),
        keys("leave", &["Escape"]),
        wait_for("left-focus", "? for shortcuts"),
        click("click-close", 0, 118),
        wait_gone("closed", CLOSE),
    ]);
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open-again", "[ ask ]"),
        keys("focus-again", &["Ctrl+X", "Tab"]),
        wait_gone("focused-again", "? for shortcuts"),
        keys("chord-close", &["Ctrl+X", "x"]),
        wait_gone("closed-again", CLOSE),
    ]);
    let log = bench.probe.dir("clipboard").join("writes.jsonl");
    let writes = [("CLIPBOARD_STAND_IN_LOG", log.display().to_string())];
    let capture = bench.launch(&mock, &argv, steps, &writes);
    let copied: Vec<String> = (fs::read_to_string(log).unwrap().lines())
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["stdin"].clone())
        .map(|text| text.as_str().unwrap().to_owned())
        .collect();
    let left = " line 1\n 2  line 2\n 3 -line 3";
    assert_eq!(copied, [left, "2\n 3 -line 3"]);
    let cells = |label: &str| {
        let runs = inverse_runs(capture.screen(label)).into_iter();
        let runs: Vec<_> = runs.filter(|(row, ..)| (8..36).contains(row)).collect();
        assert!(!runs.is_empty(), "{label}");
        runs
    };
    for (row, _, to) in cells("left") {
        assert!(to <= 70, "left: row {row} to {to}");
    }
    for (row, from, _) in cells("right") {
        assert!(from >= 71, "right: row {row} from {from}");
    }
    assert_eq!(preference(&bench), json!(false));
}

/// A command's change shows once the command has ended, while the Turn goes on (the `running` and
/// `writes` cases).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_file_changed_by_a_command_shows_once_it_ended() {
    let (bench, argv) = bench();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    prefer(&bench, Some(true));
    let mut replies = bench.turns()[..3].to_vec();
    let input = json!({"command": "echo x >> src/lib.rs", "description": "Run it"}).to_string();
    replies.push(tool_use_script("msg_b", "toolu_b", "Bash", &input));
    replies.push(text_script("msg_2", "TWO-DONE"));
    let mock = bench.mock(&replies, &["--manual-ticks"]);
    // The first Turn's events and the command's call; the reply after it is held.
    mock.tick(24);
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.extend([
        wait_for("open", "[ ask ]"),
        text("type-two", "Run it."),
        keys("send-two", &["Enter"]),
        wait_for("changed", "2 files changed"),
        post("release", &format!("{}/__mock/tick?n=100", mock.base_url())),
        wait_for("two", "TWO-DONE"),
    ]);
    let capture = bench.launch(&mock, &argv, steps, &[]);
    let (_, shown) = pane(&capture, "changed").unwrap();
    let listed = shown.iter().any(|row| row.starts_with("src/lib.rs"));
    assert!(listed, "{shown:#?}");
}
