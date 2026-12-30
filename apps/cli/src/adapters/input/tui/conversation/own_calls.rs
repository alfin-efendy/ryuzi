//! TaskStop, EnterWorktree and ExitWorktree, whose calls are named and stand between the groups
//! (fixtures/terminal/own-tool-rows-120x40.json, and variant own of
//! grouped-other-tools-120x40.json).
use super::running::{tool_error, unwrapped, Call};
use super::*;
use crate::domain::worktree;
use serde_json::{json, Map, Value};
use unicode_segmentation::UnicodeSegmentation;

/// The row of a call of `tool` with `input`, without its mark; None for a tool that has none of
/// its own. An `input` still streaming is empty.
pub(super) fn title(tool: &str, input: &Map<String, Value>) -> Option<String> {
    let given = |key| {
        let text = input.get(key).and_then(Value::as_str);
        text.filter(|text| !text.is_empty())
    };
    let (name, target) = match tool {
        "TaskStop" => ("Stop Task", None),
        "EnterWorktree" => match given("path") {
            Some(path) => ("Entering worktree", Some(path)),
            None => ("Creating worktree", given("name")),
        },
        "ExitWorktree" if given("action") == Some("remove") => ("Cleaning up worktree", None),
        "ExitWorktree" => ("Exiting worktree", None),
        _ => return None,
    };
    Some(match target {
        Some(target) => format!("{name}({})", web_permission_text(target, false)),
        None => name.to_owned(),
    })
}

/// The cells a stopped task's rows leave free at the right edge (own-tool-rows-120x40.json, column
/// and commands: 110 cells are the most a row of them holds at 120).
const STOP_MARGIN: usize = 5;

/// Two lines and 160 cells of `command` at most, without the spaces around them, and '…' where
/// that is not the whole of it (chunk-d6s07s7y.js `AB` and `lS`). A command's own row counts
/// characters instead ([`view::shortened_command`]).
fn shortened(command: &str) -> String {
    const LINES: usize = 2;
    const CELLS: usize = 160;
    let lines = command.match_indices('\n').nth(LINES - 1);
    let mut end = lines.map_or(command.len(), |(at, _)| at);
    let mut used = 0;
    for (at, grapheme) in command[..end].grapheme_indices(true) {
        used += match grapheme {
            "\n" | "\r\n" => 0,
            _ => wrap::cells(grapheme),
        };
        if used > CELLS {
            end = at;
            break;
        }
    }
    let kept = command[..end].trim();
    match kept == command {
        true => kept.to_owned(),
        false => format!("{kept}…"),
    }
}

/// The row under a stop that ended a task: what the task ran, cut ([`shortened`]), and the whole
/// of it for the detailed transcript.
fn stopped(content: &str) -> Option<(Vec<String>, Option<Vec<String>>)> {
    let result: Value = serde_json::from_str(content).ok()?;
    let command = permission_rows::result_text(result["command"].as_str()?);
    let lines = |command: &str| -> Vec<String> {
        let row = format!("{command} \u{b7} stopped");
        row.lines().map(str::to_owned).collect()
    };
    let cut = lines(&shortened(&command));
    let whole = lines(&command);
    let detail = (whole != cut).then_some(whole);
    Some((cut, detail))
}

/// The rows under a failed call: ten lines of its error at most and the count of the others, and
/// the whole error for the detailed transcript where it was cut (chunk-kg3gryd5.js `yE`).
fn error_lines(error: &str) -> (Vec<String>, Option<Vec<String>>) {
    const LINES: usize = 10;
    let whole: Vec<String> = error.lines().map(str::to_owned).collect();
    let extra = whole.len().saturating_sub(LINES);
    if extra == 0 {
        return (whole, None);
    }
    let noun = if extra == 1 { "line" } else { "lines" };
    let mut cut = whole[..LINES].to_vec();
    cut.push(format!("… +{extra} {noun}"));
    (cut, Some(whole))
}

/// The rows under a move a reopened Session made, whose journal holds the result's text alone. The
/// text of a removal names no branch.
fn moved_before(content: &str) -> Option<Vec<String>> {
    let (path, branch, back) = worktree::named(content)?;
    let mut record = json!({"worktreePath": path, "worktreeBranch": branch});
    if let Some(back) = back {
        record["action"] = "keep".into();
        record["restoredCwd"] = back.into();
    }
    moved(&record)
}

/// The rows under a move into or out of a worktree, from its record.
fn moved(record: &Value) -> Option<Vec<String>> {
    let text = |key: &str| record[key].as_str().map(permission_rows::result_text);
    let branch = text("worktreeBranch");
    let Some(action) = record["action"].as_str() else {
        let on = branch.map_or_else(String::new, |branch| format!(" on branch {branch}"));
        return Some(vec![
            format!("Switched to worktree{on}"),
            text("worktreePath")?.into_owned(),
        ]);
    };
    let verb = match action {
        "keep" => "Kept",
        _ => "Removed",
    };
    let of = branch.map_or_else(String::new, |branch| format!(" (branch {branch})"));
    let back = text("restoredCwd").or_else(|| text("originalCwd"))?;
    Some(vec![
        format!("{verb} worktree{of}"),
        format!("Returned to {back}"),
    ])
}

impl Call {
    /// The entry of a call with a row of its own that ended as `report` with the result text
    /// `content`; None for any other call, and for an end no recording shows under that row: a
    /// denial, a rejection, an input the schema refused or a tool the Session does not offer.
    pub(super) fn own_entry(&self, report: &Report, content: &str, failed: bool) -> Option<Entry> {
        let title = self.own.clone()?;
        let error = |text: &str| {
            let (result, detail) = error_lines(text);
            Entry::OwnCall {
                title: title.clone(),
                result,
                detail,
                margin: 0,
                failed: true,
            }
        };
        match report {
            Report::Refused => {
                let message = unwrapped(content);
                let known = !message.starts_with("InputValidationError: ")
                    && !message.starts_with("Error: No such tool available: ");
                known.then(|| error(&tool_error(content)))
            }
            Report::Ran { .. } if failed => Some(error(&tool_error(content))),
            Report::Ran { .. } => {
                let (result, detail, margin) = match moved_before(content) {
                    Some(rows) => (rows, None, 0),
                    None => {
                        let (rows, detail) = stopped(content)?;
                        (rows, detail, STOP_MARGIN)
                    }
                };
                Some(Entry::OwnCall {
                    title,
                    result,
                    detail,
                    margin,
                    failed: false,
                })
            }
            Report::Worktree { record, .. } => match record.as_str() {
                Some(text) => Some(error(&permission_rows::result_text(text))),
                None => Some(Entry::OwnCall {
                    title,
                    result: moved(record)?,
                    detail: None,
                    margin: 0,
                    failed: false,
                }),
            },
            _ => None,
        }
    }
}
