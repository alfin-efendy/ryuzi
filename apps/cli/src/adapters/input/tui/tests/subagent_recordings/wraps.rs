//! What a selection copies of the wrapped Workflow call row and of a teammate's view, and a
//! Ctrl+click on a URL that wraps there (fixtures/terminal/background-wraps-copy-120x40.json).

use super::teammates::{spawn, team_shell};
use super::*;
use serde_json::Value;
use std::sync::Mutex;

const RECORDING: &str = include_str!(
    "../../../../../../../../tests/fixtures/terminal/background-wraps-copy-120x40.json"
);

fn recording() -> Value {
    serde_json::from_str(RECORDING).unwrap()
}

fn case(name: &str) -> Value {
    let cases = recording()["cases"].as_array().unwrap().clone();
    cases.into_iter().find(|case| case["name"] == name).unwrap()
}

fn input(name: &str) -> String {
    recording()["inputs"][name].as_str().unwrap().to_owned()
}

/// The reports in `raw`. No release here copies, which would write this machine's clipboard.
fn report(shell: &mut Shell, raw: &str, now: Instant) {
    for input in keys::Parser::default().push(raw) {
        shell.selection.copy_on_select = Some(false);
        shell.input(input, now, WIDTH, HEIGHT);
    }
}

/// Makes the recorded drags of `case` whose labels start with `prefix`, on the rows that hold what
/// the recorded ones held, and compares what each selects with what the reference copied.
fn assert_copies(shell: &mut Shell, case: &Value, prefix: &str) {
    let mut drags = 0;
    for drag in case["drags"].as_array().unwrap() {
        let label = drag["label"].as_str().unwrap();
        if !label.starts_with(prefix) {
            continue;
        }
        drags += 1;
        let cell = |end: &str| {
            let at = |index: usize| drag[end][index].as_u64().unwrap() as usize;
            (at(0), at(1))
        };
        let ((from_row, from), (to_row, to)) = (cell("from"), cell("to"));
        let recorded = case["rows"][from_row.to_string()].as_str().unwrap();
        let screen = shell.screen();
        let row = screen
            .iter()
            .position(|row| row.trim_end() == recorded)
            .unwrap_or_else(|| panic!("{label}: no row {recorded:?} in {screen:#?}"));
        let end = row + to_row - from_row;
        let now = Instant::now();
        let raw = format!(
            "\x1b[<0;{x};{y}M\x1b[<32;{u};{v}M\x1b[<0;{u};{v}m",
            x = from + 1,
            y = row + 1,
            u = to + 1,
            v = end + 1,
        );
        report(shell, &raw, now);
        assert_eq!(
            shell.selected_text(),
            drag["write"].as_str().unwrap(),
            "{label}"
        );
    }
    assert!(drags > 0, "no drag {prefix}");
}

fn workflow_entry(title: &str, script: &str) -> Entry {
    Entry::Workflow {
        title: format!("Workflow({title})"),
        detail: format!("Workflow({script})"),
        task: None,
        result: vec!["✔ Completed in 0s".into()],
    }
}

fn description() -> String {
    let script = input("script");
    let after = script.split("description: '").nth(1).unwrap();
    after.split('\'').next().unwrap().to_owned()
}

#[test]
fn a_wrapped_workflow_call_row_is_copied_as_recorded() {
    for (name, verbose) in [("workflow", false), ("workflow-verbose", true)] {
        let mut boot = Boot::default();
        let (mut shell, _record, _replies) = team_shell(&mut boot, &[]);
        shell
            .transcript
            .push(workflow_entry(&description(), &input("script")));
        if verbose {
            shell.input(Input::Key(Key::CtrlO), Instant::now(), WIDTH, HEIGHT);
        }
        assert_copies(&mut shell, &case(name), "");
    }
}

/// A shell in the view of the teammate alpha, its task `task`, after the line `typed` was typed
/// there and answered with `reply`.
fn viewing<'a>(boot: &'a mut Boot, task: &str, typed: &str, reply: &str) -> Shell<'a> {
    let first = format!(
        "<teammate-message teammate_id=\"team-lead\" summary=\"Worker alpha\">\n{task}\n\
         </teammate-message>"
    );
    let (mut shell, _record, replies) = team_shell(boot, &["Go.", &first, typed]);
    let mut spawned = spawn("alpha");
    if let Content::ToolUse(call) = &mut spawned {
        call.input["prompt"] = task.into();
    }
    replies[0].send(vec![spawned]).unwrap();
    replies[1].send(text("ALPHA-ONE")).unwrap();
    shell.enter("Go.");
    shell.wait(|s| {
        !s.conversation.busy() && s.screen().iter().any(|row| row.contains("alpha  Worker"))
    });
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.wait(|s| s.screen().iter().any(|row| row.contains("ALPHA-ONE")));
    replies[2].send(text(reply)).unwrap();
    shell.enter(typed);
    let last = reply.lines().last().unwrap().to_owned();
    let last = last.rsplit(' ').next().unwrap().to_owned();
    shell.wait(move |s| {
        let rows = s.screen();
        rows.iter()
            .any(|row| row.starts_with(' ') && row.contains(&last))
            || rows
                .iter()
                .any(|row| row.starts_with("● ") && row.contains(&last))
    });
    shell
}

fn recorded_view(boot: &mut Boot) -> Shell<'_> {
    viewing(boot, &input("prompt"), &input("typed"), &input("reply"))
}

#[test]
fn a_teammates_wrapped_task_is_copied_as_recorded() {
    let mut boot = Boot::default();
    assert_copies(&mut recorded_view(&mut boot), &case("mate"), "prompt");
}

#[test]
fn a_wrapped_line_typed_to_a_teammate_is_copied_as_recorded() {
    let mut boot = Boot::default();
    assert_copies(&mut recorded_view(&mut boot), &case("mate"), "typed");
}

#[test]
fn a_teammates_wrapped_reply_is_copied_as_recorded() {
    let mut boot = Boot::default();
    assert_copies(&mut recorded_view(&mut boot), &case("mate"), "reply");
}

/// The reference draws a launched sub-agent's view with the rows of a teammate's (the source only:
/// chunk-7efwbsvy.js `bke` gives the messages of either), so its reply is copied as one there.
#[test]
fn a_launched_sub_agents_wrapped_reply_is_copied_as_a_teammates() {
    let mut provider = anthropic().turns(vec![text("DONE"); 20]);
    let start = provider.hold_prompt("Go.");
    let answer = provider.hold_prompt("Say SUB_DOWN.");
    let mut boot = Boot::default();
    let (mut shell, _record) = background_shell(&mut boot, provider);
    let launch = serde_json::json!({"description": "Say SUB_DOWN", "prompt": "Say SUB_DOWN.",
        "subagent_type": "general-purpose", "run_in_background": true});
    let launch = tool_call("toolu_down", "Agent", launch);
    start.send(vec![launch]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| {
        !s.conversation.busy()
            && s.screen()
                .iter()
                .any(|row| row.contains("◯ general-purpose"))
    });
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.wait(|s| s.screen().iter().any(|row| row == "› From main"));
    answer.send(text(&input("reply"))).unwrap();
    shell.wait(|s| s.screen().iter().any(|row| row == "  last reply line"));
    assert_copies(&mut shell, &case("mate"), "reply");
}

/// Ctrl+clicks a cell of the URL on each of its two rows and checks that the stand-in browser got
/// it whole each time.
fn assert_both_rows_open(shell: &mut Shell, url: &str) {
    let opened: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = opened.clone();
    shell.links.vscode = false;
    shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
    let screen = shell.screen();
    let first = screen
        .iter()
        .position(|row| row.contains("https://"))
        .unwrap_or_else(|| panic!("no URL: {screen:#?}"));
    let column = screen[first].split("https://").next().unwrap();
    let column = column.chars().count();
    let mut now = Instant::now();
    for (row, x) in [(first, column + 2), (first + 1, 14)] {
        assert!(screen[row].contains("uuuu"), "{screen:#?}");
        let raw = format!("\x1b[<16;{x};{y}M\x1b[<16;{x};{y}m", y = row + 1);
        report(shell, &raw, now);
        shell.tick(now + Duration::from_millis(500));
        now += Duration::from_secs(2);
    }
    assert_eq!(*opened.lock().unwrap(), [url, url]);
}

/// A URL longer than a row, so that it wraps inside itself.
fn long_url() -> String {
    format!("https://example.invalid/long/{}", "u".repeat(130))
}

#[test]
fn a_url_that_wraps_in_a_workflow_call_row_opens_from_both_rows() {
    let url = long_url();
    let mut boot = Boot::default();
    let (mut shell, _record, _replies) = team_shell(&mut boot, &[]);
    shell.transcript.push(workflow_entry(&url, "return 1;"));
    assert_both_rows_open(&mut shell, &url);
}

#[test]
fn a_url_that_wraps_in_a_teammates_view_opens_from_both_rows() {
    let url = long_url();
    for place in ["task", "typed", "reply"] {
        let words = |name: &str| match name == place {
            true => format!("{url} end"),
            false => format!("{name} words"),
        };
        let mut boot = Boot::default();
        let mut shell = viewing(&mut boot, &words("task"), &words("typed"), &words("reply"));
        assert_both_rows_open(&mut shell, &url);
    }
}
