//! TaskStop, EnterWorktree and ExitWorktree, whose calls are named and stand between the groups
//! (fixtures/terminal/own-tool-rows-120x40.json, and variant own of
//! grouped-other-tools-120x40.json).
use super::running::{tool_error, unwrapped, Call};
use super::*;
use serde_json::{Map, Value};

/// The row of a call of `tool` with `input`, without its mark; None for a tool that has none of
/// its own. An `input` still streaming is empty.
pub(super) fn title(tool: &str, input: &Map<String, Value>) -> Option<String> {
    let given = |key| input.get(key).and_then(Value::as_str);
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
    Some(match target.filter(|target| !target.is_empty()) {
        Some(target) => format!("{name}({})", web_permission_text(target, false)),
        None => name.to_owned(),
    })
}

/// The cells a stopped task's rows leave free at the right edge (own-tool-rows-120x40.json, column
/// and commands: 110 cells are the most a row of them holds at 120).
const STOP_MARGIN: usize = 5;

/// The row under a stop that ended a task: what the task ran, cut as a command's row is, and the
/// whole of it for the detailed transcript.
fn stopped(content: &str) -> Option<(Vec<String>, Option<Vec<String>>)> {
    let result: Value = serde_json::from_str(content).ok()?;
    let command = result["command"].as_str()?;
    let lines = |command: &str| -> Vec<String> {
        let row = format!("{command} \u{b7} stopped");
        row.lines().map(str::to_owned).collect()
    };
    let cut = lines(&view::shortened_command(command));
    let whole = lines(command);
    Some((cut.clone(), (whole != cut).then_some(whole)))
}

/// The rows under a move into or out of a worktree, from its record.
fn moved(record: &Value) -> Option<Vec<String>> {
    let text = |key: &str| record[key].as_str();
    let branch = text("worktreeBranch");
    let Some(action) = text("action") else {
        let on = branch.map_or_else(String::new, |branch| format!(" on branch {branch}"));
        return Some(vec![
            format!("Switched to worktree{on}"),
            text("worktreePath")?.to_owned(),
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
        let error = |text: &str| Entry::OwnCall {
            title: title.clone(),
            result: text.lines().map(str::to_owned).collect(),
            detail: None,
            margin: 0,
            failed: true,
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
                let (result, detail) = stopped(content)?;
                Some(Entry::OwnCall {
                    title,
                    result,
                    detail,
                    margin: STOP_MARGIN,
                    failed: false,
                })
            }
            Report::Worktree { record, .. } => match record.as_str() {
                Some(text) => Some(error(text)),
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
