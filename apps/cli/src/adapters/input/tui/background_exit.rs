//! The question at exit while work runs that ends with the shell: what it would stop, and the
//! choice to stop it, to move the Session to the background, or to stay
//! (fixtures/authorization/bash-process-control-120x40.json,
//! fixtures/background/exit-dialog-kinds-120x40.json).

use std::time::Instant;

use super::keys::Key;
use super::option_clicks::Options;
use super::view;
use crate::application::tools::left_behind;

/// The kinds of work that end with the shell, under the names of the question's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Shell,
    Monitor,
    Agent,
    Teammate,
    Workflow,
    Call,
    Job,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Shell => "shell",
            Kind::Monitor => "monitor",
            Kind::Agent => "subagent",
            Kind::Teammate => "teammate",
            Kind::Workflow => "workflow",
            Kind::Call => "MCP task",
            Kind::Job => "scheduled task",
        }
    }
}

/// One piece of work, as the question lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Work {
    pub kind: Kind,
    row: String,
}

/// The cells a row leaves for a description or a prompt.
const ROOM: usize = 50;

/// The first line of `text` in the cells of a row.
fn first_line(text: &str) -> String {
    let line = match text.split_once('\n') {
        Some((line, _)) => format!("{line}…"),
        None => text.to_owned(),
    };
    view::cut(&line.replace(char::is_control, " "), ROOM)
}

impl Work {
    pub fn of(work: &left_behind::Work) -> Work {
        use left_behind::Kind as Left;
        let kind = match &work.kind {
            Left::Command => Kind::Shell,
            Left::Monitor => Kind::Monitor,
            Left::Call => Kind::Call,
            Left::Agent => Kind::Agent,
            Left::Teammate => Kind::Teammate,
            Left::Workflow { .. } => Kind::Workflow,
            Left::Job { schedule } => return Work::job(schedule, &work.about),
        };
        Work::task(kind, &work.about)
    }

    /// The running task `description`.
    fn task(kind: Kind, description: &str) -> Work {
        let row = format!("{} · {}", kind.label(), first_line(description));
        Work { kind, row }
    }

    /// The scheduled job that sends `prompt` as `schedule` says.
    fn job(schedule: &str, prompt: &str) -> Work {
        let label = Kind::Job.label();
        let row = format!("{label} · {schedule} · {}", first_line(prompt));
        Work {
            kind: Kind::Job,
            row,
        }
    }
}

/// `tasks` in the order they started, then `jobs` (exit-dialog-kinds-120x40.json, two-kinds).
pub(super) fn listed<T>(mut tasks: Vec<(Instant, T)>, jobs: Vec<T>) -> Vec<T> {
    tasks.sort_by_key(|(started, _)| *started);
    tasks
        .into_iter()
        .map(|(_, work)| work)
        .chain(jobs)
        .collect()
}

/// What the shell prints under a moved Session's block for the `work` that could not go with it
/// (exit-dialog-kinds-120x40.json, move-mcp, move-mix and move-stops). A scheduled job goes with
/// the reference's Session, so its words here are those of the question.
pub(super) fn not_moved(work: &[Work]) -> Option<String> {
    let count = |kinds: &[Kind]| work.iter().filter(|w| kinds.contains(&w.kind)).count();
    let some = |count: usize, one: &str, more: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        count => Some(format!("{count} {more}")),
    };
    let jobs = count(&[Kind::Job]);
    let tasks = work.len() - jobs;
    let (shells, monitors) = (count(&[Kind::Shell]), count(&[Kind::Monitor]));
    let named = [
        some(shells, "shell", "shells"),
        some(monitors, "monitor", "monitors"),
        some(
            count(&[Kind::Agent]),
            "background agent",
            "background agents",
        ),
        // The Session's teammates are one team.
        some(count(&[Kind::Teammate]).min(1), "team", "teams"),
        some(
            count(&[Kind::Workflow]),
            "background dynamic workflow",
            "background dynamic workflows",
        ),
        some(count(&[Kind::Call]), "MCP task", "MCP tasks"),
    ];
    let named: Vec<String> = named.into_iter().flatten().collect();
    // Commands and monitors are named beside each other, any other two kinds only counted
    // (chunk-jg1bzv5f.js `LAn`).
    let mut parts = match named.len() > 1 && shells + monitors != tasks {
        true => vec![format!("{tasks} background tasks")],
        false => named,
    };
    parts.extend(some(jobs, "scheduled task", "scheduled tasks"));
    let was = if work.len() == 1 { "was" } else { "were" };
    (!parts.is_empty())
        .then(|| format!("{} couldn't be moved and {was} stopped.", parts.join(", ")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Exit,
    Move,
    Stay,
}

impl Choice {
    fn label(self) -> &'static str {
        match self {
            Choice::Exit => "Exit and stop tasks",
            Choice::Move => "Move to background and exit",
            Choice::Stay => "Stay",
        }
    }
}

/// What asked the question, which decides its rule and how much of the screen it may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// An exit key in the fullscreen renderer.
    ByKey,
    /// A command in the fullscreen renderer.
    ByCommand,
    Classic,
}

impl Asked {
    pub fn rule(self, width: usize) -> String {
        match self {
            Asked::ByCommand => "▔".repeat(width),
            Asked::ByKey | Asked::Classic => "─".repeat(width),
        }
    }

    /// The rows of a screen `height` rows high that the question may take
    /// (exit-dialog-kinds-120x40.json, too-many and too-many-ctrlc; the classic renderer's from
    /// chunk-7efwbsvy.js `Rfe`).
    fn rows(self, height: usize) -> usize {
        match self {
            Asked::ByKey => height / 2,
            Asked::ByCommand => height.saturating_sub(3),
            Asked::Classic => height,
        }
    }
}

pub(super) struct Dialog {
    /// The list stays as it was when the dialog opened, even as a command finishes
    /// (composer-shell-background-120x40.json, exit-2 and wait-exit).
    work: Vec<Work>,
    pub asked: Asked,
    /// The line of the command that asked, which the Session keeps when the person stays.
    pub typed: Option<String>,
    choices: &'static [Choice],
    /// The choice in focus, by its place among them.
    focus: usize,
    chosen: Option<Choice>,
}

impl Dialog {
    /// Asks about `work`, with the choice to move the Session when it `moves`.
    pub fn open(work: Vec<Work>, asked: Asked, typed: Option<String>, moves: bool) -> Self {
        Self {
            work,
            asked,
            typed,
            choices: match moves {
                true => &[Choice::Exit, Choice::Move, Choice::Stay],
                false => &[Choice::Exit, Choice::Stay],
            },
            focus: 0,
            chosen: None,
        }
    }

    /// What the person chose, unless it is to stay.
    pub fn chosen(&self) -> Option<Choice> {
        self.chosen
    }

    /// Returns true to dismiss the dialog and stay in the Session.
    pub fn key(&mut self, key: Key) -> bool {
        let choices = self.choices.len();
        let choice = match key.folded_digit() {
            // The focus goes round (exit-dialog-kinds-120x40.json, keys).
            Key::Up => {
                self.focus = (self.focus + choices - 1) % choices;
                return false;
            }
            Key::Down => {
                self.focus = (self.focus + 1) % choices;
                return false;
            }
            Key::Esc => Some(&Choice::Stay),
            Key::Enter => self.choices.get(self.focus),
            // A digit takes the option of that number, wherever the focus is
            // (fixtures/authorization/exit-dialog-digits-120x40.json).
            Key::Char(digit) => (digit.to_digit(10))
                .and_then(|digit| self.choices.get((digit as usize).checked_sub(1)?)),
            _ => None,
        };
        match choice {
            Some(Choice::Stay) => return true,
            Some(choice) => self.chosen = Some(*choice),
            None => {}
        }
        false
    }

    pub fn focus_on(&mut self, option: usize) {
        self.focus = option.min(self.choices.len() - 1);
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        self.rows_in(width, height, &mut Options::default())
    }

    /// The dialog's rows, and in `options` the cells of the choices.
    pub fn rows_in(&self, width: usize, height: usize, options: &mut Options) -> Vec<String> {
        let mut rows = Vec::new();
        if self.asked != Asked::ByCommand {
            rows.push(String::new());
        }
        rows.extend([
            self.asked.rule(width),
            "  Background work is running".into(),
            "  The following will stop when you exit:".into(),
            String::new(),
        ]);
        // What the question takes beside its list.
        let taken = 10 + self.choices.len();
        let room = self.asked.rows(height).saturating_sub(taken).max(1);
        let shown = self.work.iter().take(room);
        rows.extend(shown.map(|work| format!("  {}", work.row)));
        let left_out = self.work.len().saturating_sub(room);
        if left_out > 0 {
            let s = if left_out == 1 { "" } else { "s" };
            rows.push(format!("  … +{left_out} item{s}"));
        }
        rows.push(String::new());
        for (option, choice) in self.choices.iter().enumerate() {
            let mark = if option == self.focus { "❯" } else { " " };
            let row = format!("  {mark} {}. {}", option + 1, choice.label());
            options.draw(&mut rows, row, width, 2, option);
        }
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".into());
        #[cfg(test)]
        super::option_clicks::row_below(&mut rows);
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded last row of the printed block of `case`.
    fn recorded(case: &str) -> String {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/background/exit-dialog-kinds-120x40.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        let case = cases.iter().find(|c| c["name"] == case).unwrap();
        let screens = case["screens"].as_array().unwrap();
        let screen = screens.iter().find(|s| s["label"] == "move-exit").unwrap();
        let rows = screen["rows"].as_array().unwrap().iter();
        let row = rows.rev().find(|row| {
            let row = row[1].as_str().unwrap();
            row.contains("couldn't be moved")
        });
        row.unwrap()[1].as_str().unwrap().to_owned()
    }

    #[test]
    fn the_shell_names_what_it_stopped() {
        let said = |kinds: &[Kind]| {
            let work: Vec<Work> = kinds.iter().map(|kind| Work::task(*kind, "x")).collect();
            not_moved(&work)
        };
        use Kind::*;
        assert_eq!(said(&[]), None);
        assert_eq!(said(&[Call]).unwrap(), recorded("move-mcp"));
        assert_eq!(said(&[Monitor]).unwrap(), recorded("move-mix"));
        // The recording's workflow is left at its checkpoint and not counted.
        assert_eq!(
            said(&[Monitor, Monitor, Call]).unwrap(),
            recorded("move-stops")
        );
        for (kinds, words) in [
            (
                &[Shell, Shell][..],
                "2 shells couldn't be moved and were stopped.",
            ),
            (
                &[Shell, Monitor],
                "1 shell, 1 monitor couldn't be moved and were stopped.",
            ),
            (
                &[Teammate, Teammate],
                "1 team couldn't be moved and were stopped.",
            ),
            (
                &[Job],
                "1 scheduled task couldn't be moved and was stopped.",
            ),
            (
                &[Shell, Agent, Job, Job],
                "2 background tasks, 2 scheduled tasks couldn't be moved and were stopped.",
            ),
        ] {
            assert_eq!(said(kinds).unwrap(), words);
        }
    }
}
