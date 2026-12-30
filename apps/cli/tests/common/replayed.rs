//! The replays of replayed-results-120x40.json: a Session with one file call, run live and then
//! reopened. `terminal_tool_rows` takes the launches that reopen it by its id and
//! `terminal_sessions` those that reopen it through the picker, so both include this file.
use std::fs;

use crate::common;
use crate::common::json::Json;
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::shell::{
    acting, exit_by_ctrl_c_twice, keys, raw, row, sleep, text, wait_for, wait_gone, Capture, Probe,
    Step, PRODUCT, VERSION,
};

const MODEL: &str = "claude-opus-5-5";
const DETAILED: &str = "Showing detailed transcript";
/// The last words of the /resume picker: a key read before its frame is whole is dropped.
const PICKER_END: &str = "rename · Esc to close";

fn input(name: &str, path: &std::path::Path) -> (&'static str, serde_json::Value) {
    let lines = |count: usize| -> String { (0..count).map(|i| format!("line {i:02}\n")).collect() };
    let fresh = |count: usize| {
        (0..count)
            .map(|i| format!("fresh {i:04}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let absent = (0..15)
        .map(|i| format!("absent {i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let write = |content: String| {
        (
            "Write",
            serde_json::json!({"file_path": path, "content": content}),
        )
    };
    let edit = |old: String, new: String| {
        (
            "Edit",
            serde_json::json!({"file_path": path, "old_string": old, "new_string": new}),
        )
    };
    match name {
        "short" => write(lines(3)),
        "sixty" => write(lines(60)),
        "over" => write(lines(12)),
        "wide" => write(format!("{}\n", "x".repeat(109)).repeat(6)),
        "edit" => edit("old".into(), fresh(1)),
        "huge" => edit("old".into(), fresh(4001)),
        "error" => edit(absent, "new".into()),
        "focus-over" => write("a\nNEW\nc\n".into()),
        "focus-shared" => edit("a\nb\nc".into(), "a\nB\nc\nd".into()),
        "focus-refused" => edit("x\ny\nz".into(), "p\nq".into()),
        "focus-removed" => edit("b\n".into(), String::new()),
        _ => panic!("no case {name}"),
    }
}

/// The rows of a recorded step, or of the earlier step of the case it repeats.
fn recorded_rows(case: &Json, step: &Json) -> Vec<String> {
    let step = match step.get("same") {
        Some(earlier) => {
            let (kind, label) = earlier.str().split_once('/').expect("launch/label");
            case["launches"]
                .array()
                .iter()
                .find(|launch| launch["name"].str() == kind)
                .and_then(|launch| {
                    let mut steps = launch["steps"].array().iter();
                    steps.find(|other| other["label"].str() == label)
                })
                .expect("the step it repeats")
        }
        None => step,
    };
    let mut rows = vec![String::new(); 40];
    for pair in step["rows"].array() {
        rows[pair[0].integer() as usize] = pair[1].str().to_owned();
    }
    rows
}

/// Whether a row holds only what a run or the product changes: the header, the completion row's
/// verb and clock, a reply's clock and the effort notice.
fn varies(row: &str) -> bool {
    let row = row.trim();
    row.starts_with("✻ ")
        || row.ends_with("M claude-opus-5-5")
        || ["▐▛", "▝▜", "▝▝", "{completion}", "{stamp}", "/effort"]
            .iter()
            .any(|part| row.contains(part))
}

/// What of a row that [`varies`] is compared: how many messages the focus view hides.
fn hidden_count(row: &str) -> &str {
    row.rsplit_once(" · ")
        .map(|(_, end)| end)
        .filter(|end| end.ends_with(" hidden (/focus to show)"))
        .unwrap_or_default()
}

/// The rows a screen is compared by: from the file result's row, or the focus view's summary, to
/// the rule above the composer or above the detailed transcript's footer, wherever the header and
/// a renderer's notice put it. Of a screen scrolled past that row, every row up to there.
fn compared(rows: &[String]) -> impl Iterator<Item = &String> {
    let start = rows.iter().position(|row| {
        ["● Write(", "● Update(", "  Edited "]
            .iter()
            .any(|title| row.starts_with(title))
    });
    let from = start.unwrap_or(0);
    rows[from..]
        .iter()
        .take_while(|row| !row.starts_with("────"))
        .take(if start.is_some() { 40 } else { 34 })
}

/// The [`compared`] rows, of those that [`varies`] only what is compared of them.
fn body(rows: &[String]) -> Vec<String> {
    let mut body: Vec<String> = compared(rows)
        .map(|row| match varies(row) {
            true => hidden_count(row).to_owned(),
            false => row.clone(),
        })
        .collect();
    while body.last().is_some_and(String::is_empty) {
        body.pop();
    }
    body
}

/// The [`compared`] rows as they are drawn in `home`, each run of them between two that
/// [`varies`] as the text a wait matches, up to its last row's end. The blank rows below the last
/// one are part of it, since the rows of the screen before can still stand there, except the row
/// above the rule, where the effort notice comes and goes.
fn drawn(rows: &[String], home: &str) -> Vec<String> {
    let mut rows: Vec<&String> = compared(rows).collect();
    if rows.last().is_some_and(|row| row.is_empty() || varies(row)) {
        rows.pop();
    }
    let line = |row: &&String| row.replace("<run>", home) + "\n";
    let runs = rows.split(|row| varies(row));
    let mut runs: Vec<String> = runs.map(|run| run.iter().map(line).collect()).collect();
    let last = match runs.pop().expect("a run") {
        // After the end of the row above, which varies.
        blank if blank.trim().is_empty() => format!("\n{blank}"),
        run => run.trim_start_matches('\n').to_owned(),
    };
    let others = runs.iter().filter(|run| !run.trim().is_empty());
    others
        .map(|run| format!("{}\n", run.trim_matches('\n')))
        .chain([last])
        .collect()
}

/// The steps of a recorded launch: what was written, then a wait for a row that only the screen
/// recorded after it holds, and for every row that screen is compared by: a snapshot of the first
/// new row alone can show the frame half drawn.
fn launch_steps(case: &Json, launch: &Json, home: &str) -> Vec<Step> {
    let kind = launch["name"].str();
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    let mut before = vec![String::new(); 40];
    let mut picking = false;
    let reopens = launch["argv"].strings().iter().any(|arg| arg == "--resume");
    for step in launch["steps"].array() {
        let label = step["label"].str();
        let after = recorded_rows(case, step);
        if label.ends_with("-second-click") || label.ends_with("-closed") {
            // Break the double press on an empty cell outside the result.
            steps.push(raw(
                &format!("blank-{label}"),
                "\x1b[<0;119;35M\x1b[<0;119;35m",
            ));
        }
        for (i, input) in step
            .get("input")
            .into_iter()
            .flat_map(Json::array)
            .enumerate()
        {
            let sent = format!("send-{label}-{i}");
            steps.push(if let Some(value) = input.get("raw") {
                // Under the notice of /tui fullscreen the comparator leaves two blank rows and
                // Ryuzi one, so a click there goes one row higher.
                match label.starts_with("tui-") {
                    true => raw(
                        &sent,
                        &value.str().replace(";16", ";15").replace(";17", ";16"),
                    ),
                    false => raw(&sent, value.str()),
                }
            } else if let Some(value) = input.get("text") {
                text(&sent, value.str())
            } else {
                let names = input["keys"].strings();
                keys(&sent, &names.iter().map(String::as_str).collect::<Vec<_>>())
            });
        }
        if std::mem::replace(&mut picking, label == "picker") {
            // The transcript is drawn above the picker's last rows, which go after it.
            steps.push(acting(wait_gone(&format!("{label}-picked"), PICKER_END)));
        }
        let new = after.iter().map(|row| row.trim()).find(|row| {
            !row.is_empty()
                && !varies(row)
                && !row.contains("<run>")
                && !before.iter().any(|old| old.contains(row))
        });
        let first = if label.ends_with("-detail") {
            wait_for(label, DETAILED)
        } else if label.ends_with("-back") {
            wait_gone(label, DETAILED)
        } else if label == "picker" {
            wait_for(label, PICKER_END)
        } else if label == "start" && !reopens {
            // A new Session's first screen holds only what varies with the product.
            sleep(label, 300)
        } else if label == "start" || label.ends_with("-before") {
            wait_for(label, "CASE-DONE")
        } else if let Some(new) = new {
            wait_for(label, new)
        } else {
            sleep(label, 300)
        };
        let whole = if uncompared(kind, label) {
            Vec::new()
        } else {
            drawn(&after, home)
        };
        match whole.split_last() {
            Some((last, others)) => {
                steps.push(acting(first));
                for (i, run) in others.iter().enumerate() {
                    steps.push(acting(wait_for(&format!("{label}-{i}"), run)));
                }
                steps.push(wait_for(label, last));
            }
            None => steps.push(first),
        }
        before = after;
    }
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// Whether a step's screen is left out of the comparison: the picker's, and a new Session's
/// before its call or its /resume, which shows no result.
fn uncompared(kind: &str, label: &str) -> bool {
    label == "picker"
        || matches!(kind, "live" | "slash" | "focus") && matches!(label, "start" | "focus")
}

/// The style of each cell of the transcript's rows that shows one: a character, or a painted
/// background. The colour of a blank cell without one is what was drawn there before.
fn body_styles(screen: &Json) -> Vec<(i64, i64, String)> {
    let mut cells = Vec::new();
    for run in screen["styles"].array() {
        let at = run[0].integer();
        if !(5..34).contains(&at) {
            continue;
        }
        let text: Vec<char> = row(screen, at as usize).chars().collect();
        let style = run[3].str();
        for column in run[1].integer()..run[2].integer() {
            let shown = text
                .get(column as usize)
                .is_some_and(|c| !c.is_whitespace());
            if shown {
                cells.push((at, column, style.to_owned()));
            } else if style.contains("bg=") {
                // A blank cell shows no text colour, and the pseudo-console does not always keep
                // it there.
                let kept: Vec<&str> = style.split(',').filter(|s| !s.starts_with("fg=")).collect();
                cells.push((at, column, kept.join(",")));
            }
        }
    }
    cells
}

/// Runs the case `name` of the recording and compares, of its launches, those `wanted` names.
/// The live launch always runs: it makes the Session the others reopen.
pub fn replay(name: &str, wanted: &[&str]) {
    let fixture = common::fixture("terminal/replayed-results-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let probe = Probe::new();
    let ws = probe.home.join("ws");
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"theme":"auto"}"#);
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        r#"{"permissions":{"allow":["Read","Edit","Write","Bash"]}}"#,
    )
    .unwrap();
    let path = ws.join("note.txt");
    if let Some(text) = case["call"]["workspaceFiles"].get("note.txt") {
        fs::write(&path, text.str()).unwrap();
    }
    let (tool, call) = input(name, &path);
    let scripts = [
        tool_use_script("msg_call", "toolu_call", tool, &call.to_string()),
        text_script("msg_end", "CASE-DONE"),
    ];
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (i, script) in scripts.into_iter().enumerate() {
        let file = probe.dir("mock").join(format!("replayed-{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".into(), file.display().to_string()]);
    }
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.into()),
    ];
    let home = probe.home.display().to_string();
    let mut live: Option<Capture> = None;
    let launches = case["launches"]
        .array()
        .iter()
        .filter(|launch| launch["name"].str() == "live" || wanted.contains(&launch["name"].str()));
    for launch in launches {
        let kind = launch["name"].str();
        // The recording's --settings picks the classic renderer for that one launch.
        let mut argv = launch["argv"].strings();
        if let Some(at) = argv.iter().position(|arg| arg == "--settings") {
            argv.drain(at..at + 2);
            probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
        } else {
            probe.write_settings(r#"{"theme":"auto"}"#);
        }
        let capture = probe.launch_coloured(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            (120, 40),
            &launch_steps(case, launch, &home),
            &env,
        );
        assert_eq!(capture.exit_code(), 0, "{name} {kind}");
        for step in launch["steps"].array() {
            if !wanted.contains(&kind) {
                break;
            }
            let label = step["label"].str();
            if uncompared(kind, label) {
                continue;
            }
            let screen = capture.screen(label);
            let want = recorded_rows(case, step);
            let actual: Vec<String> = (0..40)
                .map(|at| row(screen, at).replace(&home, "<run>"))
                .collect();
            let want = body(&want);
            assert!(!want.is_empty(), "{name} {kind} {label}");
            assert_eq!(body(&actual), want, "{name} {kind} {label}");
            // Reopened in the live renderer, the result is drawn in the styles it ran in.
            let reopened = ["resume-", "slash-"]
                .iter()
                .find_map(|tag| label.strip_prefix(tag))
                .filter(|state| matches!(*state, "before" | "first-click"));
            if let Some((state, live)) = reopened.zip(live.as_ref()) {
                let ran = live.screen(&format!("live-{state}"));
                assert_eq!(
                    body_styles(screen),
                    body_styles(ran),
                    "{name} {kind} {label}"
                );
            }
        }
        if kind == "live" {
            live = Some(capture);
        }
    }
    mock.finish();
}
