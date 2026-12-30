//! The rows of the files that reads attached, replayed from
//! fixtures/terminal/reopened-call-kinds-120x100.json, the loaded-* cases.
use serde_json::Value;

use super::thinking_with_calls::{plain, ran, Look, Replay, PING, RUN};
use super::*;
use crate::application::driver::Event;

const FIXTURE: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/reopened-call-kinds-120x100.json");

fn strings(rows: &Value) -> Vec<String> {
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| row.as_str().unwrap().to_owned()).collect()
}

/// The shell once the `replies` of one Turn came, with the folders of the files read holding
/// instructions but for the workspace itself.
fn replayed<'a>(boot: &'a mut Boot, look: Look, replies: &[Value]) -> Replay<'a> {
    let mut replay = Replay::new(boot, look);
    let mut called = 0;
    for reply in replies {
        replay.take(Event::Requesting);
        let mut calls = Vec::new();
        for block in reply.as_array().unwrap() {
            if let Some(text) = block["text"].as_str() {
                replay.take(Event::Delta(Delta::BlockStart { thinking: false }));
                replay.take(Event::Delta(Delta::Text(text.into())));
                replay.take(Event::Delta(Delta::BlockEnd));
                continue;
            }
            called += 1;
            let input = recorded_input(&block["input"], "{run}", RUN).to_string();
            let call = ToolUse {
                id: format!("c{called}"),
                name: block["tool"].as_str().unwrap().into(),
                input: serde_json::from_str(&input).unwrap(),
            };
            replay.take(Event::Delta(Delta::ToolStart(call.name.clone())));
            replay.until(replay.ms + 1_000);
            replay.take(Event::Delta(Delta::ToolUse(call.clone())));
            calls.push(call);
        }
        replay.until(replay.ms + 700);
        for call in calls {
            replay.take(Event::Running(call.id.clone()));
            let file = call.file_path().map(str::to_owned);
            replay.until(replay.ms + if file.is_some() { 50 } else { PING });
            let below = file.as_ref().and_then(|file| {
                let below = Path::new(file)
                    .strip_prefix(Path::new(RUN).join("ws"))
                    .ok()?;
                let folder = below.parent()?;
                (!folder.as_os_str().is_empty() && below.ends_with("file.txt"))
                    .then(|| folder.display().to_string())
            });
            let content = match (&file, &below) {
                (Some(_), Some(_)) => "1\to",
                (Some(_), None) => "1\talpha\n2\tbeta\n",
                _ => "four",
            };
            replay.take(ran(&call, false, content.into()));
            if let Some(folder) = below {
                let files = vec![format!(r"{folder}\CLAUDE.md")];
                replay.take(Event::Loaded(call.id.clone(), files));
            }
        }
        replay.until(replay.ms + 1_500);
    }
    let ended = replay.ended.take().unwrap();
    replay.take(ended);
    replay
}

/// Replays both Turns of the case `name`: each recorded state of their rows comes, in its order, no
/// other names an attached file, and what stays is what was recorded, in the detailed transcript
/// too.
fn attached(name: &str, look: Look) {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name).unwrap();
    let replies = case["replies"].as_array().unwrap();
    let ends = |reply: &Value| reply[0].get("text").is_some();
    let turns = replies.split_inclusive(ends);
    for (prompt, replies) in ["Read them.", "And run."].into_iter().zip(turns) {
        let mut boot = Boot::default();
        let mut replay = replayed(&mut boot, look, replies);
        let states: Vec<Vec<String>> = replay.seen.iter().map(|(_, rows)| rows.clone()).collect();
        let shown = case["shown"].as_array().unwrap().iter().map(strings);
        let shown = shown.filter(|rows| rows[0].ends_with(prompt));
        let mut recorded: Vec<_> = shown.map(|rows| plain(rows[1..].to_vec())).collect();
        recorded.dedup();
        // The reference reads a command so for the moment its result takes.
        recorded.retain(|rows| rows.last().is_none_or(|row| row != "Waiting…"));
        let mut coming = states.iter();
        for want in &recorded {
            assert!(
                want.is_empty() || coming.any(|rows| rows == want),
                "{name}: {want:?} is not in its place of {states:#?}"
            );
        }
        let names = |rows: &Vec<String>| rows.iter().any(|row| row.contains("Loaded "));
        for rows in states.iter().filter(|rows| names(rows)) {
            assert!(recorded.contains(rows), "{name}: {rows:?} is not recorded");
        }

        for part in ["ended", "detail"] {
            if part == "detail" {
                replay.shell.key(Key::CtrlO);
            }
            let want = strings(&case[part]);
            let first = want.iter().position(|row| row.ends_with(prompt)).unwrap() + 1;
            let turn = want[first..].split(|row| row.contains(" · done ")).next();
            let turn = turn.unwrap().to_vec();
            // The label above a reply names Ryuzi's Model.
            let label = |row: &String| {
                row.contains("claude-")
                    || row.ends_with("anthropic-default")
                    || row.starts_with("Showing ")
            };
            let (mut live, mut recorded) = (replay.rows(), plain(turn.clone()));
            live.retain(|row| !label(row));
            recorded.retain(|row| !label(row));
            assert_eq!(live, recorded, "{name}, {part}");
            // The blank rows, where the shell draws a whole screen of them.
            if matches!(look, Look::Compact | Look::Focus) {
                let screen = replay.shell.screen();
                let start = screen.iter().position(|row| row.starts_with("❯ ")).unwrap() + 1;
                let ends = |row: &String| row.contains(" · done ");
                let end = screen.iter().position(ends).unwrap();
                let blanks = |rows: &[String]| {
                    let label =
                        |row: &str| row.starts_with("{right}") || row.starts_with(&" ".repeat(60));
                    let rows = rows.iter().filter(|row| !label(row));
                    rows.map(|row| row.trim().is_empty()).collect::<Vec<_>>()
                };
                assert_eq!(
                    blanks(&screen[start..end]),
                    blanks(&turn),
                    "{name}, {part}: {screen:#?}"
                );
            }
        }
    }
}

#[test]
fn attached_files_stand_under_the_calls_of_their_reply() {
    attached("loaded-full", Look::Compact);
}

#[test]
fn the_classic_renderer_draws_attached_files_under_their_run() {
    attached("loaded-classic", Look::Classic);
}

#[test]
fn the_focus_view_names_no_attached_file() {
    attached("loaded-focus", Look::Focus);
}

#[test]
fn the_screen_reader_reads_attached_files_after_their_run() {
    attached("loaded-reader", Look::Reader);
}
