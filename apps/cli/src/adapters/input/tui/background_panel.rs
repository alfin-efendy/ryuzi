//! The list and detail in fixtures/background. Shell commands, agents and the MCP calls moved
//! to the background share a list.

use super::subagent_line::{self, AgentTask};
use super::{conversation::duration, keys::Key, view, wrap};
use crate::application::tools::mcp_task::McpRow;
use crate::application::tools::{Background, RunningShell};
use std::time::{Duration, Instant};

pub(super) const FOCUSED: &str = " · enter to view tasks";
/// The mode row while a workflow run's row under the composer is selected, of a run that runs
/// and of one that ended (fixtures/background/workflow-shell-120x40.json, t-stop: down, stop).
pub(super) const WORKFLOW_FOCUSED: [&str; 2] = [
    "  enter to view · x to stop",
    "  enter to view · x to clear",
];
pub(super) const OUTPUT_ROWS: usize = 10;

/// A Model as a row of a panel names it.
pub(super) fn model_name(model: &str) -> String {
    match model {
        "claude-opus-5-5" => "Opus 5.5".into(),
        "claude-opus-5-6" => "Opus 5.6".into(),
        "claude-sonnet-5-6" => "Sonnet 5.6".into(),
        other => plain(other),
    }
}

/// How many commands, commands of Monitors and moved MCP calls run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Count {
    pub shells: usize,
    pub monitors: usize,
    calls: usize,
}

impl Count {
    pub fn of<'a>(commands: impl Iterator<Item = &'a RunningShell>, calls: usize) -> Count {
        let (monitors, shells): (Vec<_>, Vec<_>) = commands.partition(|command| command.monitor);
        Count {
            shells: shells.len(),
            monitors: monitors.len(),
            calls,
        }
    }

    pub fn total(self) -> usize {
        self.shells + self.monitors + self.calls
    }

    /// How the footer and the list count them: commands and Monitors beside each other
    /// (bg-monitor-tty-120x40.json, MON_T1; both at once
    /// exit-dialog-kinds-120x40.json, move-mix), and
    /// either beside moved calls as background tasks (bg-mcp-task-tty-120x40.json, two and
    /// mixed).
    pub fn said(self) -> Option<String> {
        let some = |count: usize, one: &str| match count {
            0 => None,
            1 => Some(format!("1 {one}")),
            _ => Some(format!("{count} {one}s")),
        };
        let commands = [some(self.shells, "shell"), some(self.monitors, "monitor")];
        let commands: Vec<String> = commands.into_iter().flatten().collect();
        match (commands.is_empty(), self.calls) {
            (true, calls) => some(calls, "MCP task"),
            (false, 0) => Some(commands.join(", ")),
            (false, _) => Some(format!("{} background tasks", self.total())),
        }
    }
}

pub(super) enum Action {
    Stay,
    Close,
    Stop(String),
    /// Stop the moved MCP call with this ID.
    StopCall(String),
    /// Open the view of the running agent with this ID.
    View(String),
}

pub(super) struct Panel {
    shells: Vec<RunningShell>,
    agents: Vec<Background>,
    /// The moved MCP calls, newest first, listed after the commands and the agents.
    calls: Vec<McpRow>,
    /// The Model and the effort each agent runs on, by Task id.
    runs_on: Vec<(String, String)>,
    /// The Task ids of the agents that were stopped.
    stopped: Vec<String>,
    /// The row the pointer is on: the number of rows for the one of earlier work, which the
    /// pointer reaches only past a moved call.
    selected: usize,
    detail: bool,
    runtime: Option<Duration>,
    lines: Vec<String>,
}

impl Panel {
    pub fn open(shells: Vec<RunningShell>) -> Self {
        Self {
            detail: shells.len() == 1,
            shells,
            agents: Vec::new(),
            calls: Vec::new(),
            runs_on: Vec::new(),
            stopped: Vec::new(),
            selected: 0,
            runtime: None,
            lines: Vec::new(),
        }
    }

    /// Lists `agents` too, each with what `known` tells that it runs on.
    pub fn with_agents(mut self, agents: Vec<Background>, known: &[AgentTask]) -> Self {
        let runs_on = known.iter().map(|task| (task.id.clone(), task.runs_on()));
        // An observer is on no list of the shell's.
        let watching = agents.iter().filter_map(|agent| {
            let ran = agent.launched.as_ref()?.turn.ran()?;
            let runs_on = subagent_line::runs_on(&ran.model.id, ran.effort.as_deref());
            Some((agent.task.id.clone(), runs_on))
        });
        self.runs_on = runs_on.chain(watching).collect();
        let stopped = known.iter().filter(|task| task.status == "killed");
        self.stopped = stopped.map(|task| task.id.clone()).collect();
        self.shells.extend(agents.iter().map(|a| a.shell.clone()));
        self.agents = agents;
        self.detail = self.shells.len() == 1 && !self.ended(0);
        self
    }

    /// Lists `calls` too; one task alone opens its detail.
    pub fn with_calls(mut self, calls: Vec<McpRow>) -> Self {
        self.calls = calls;
        self.detail = self.len() == 1 && !self.ended(0);
        self
    }

    fn len(&self) -> usize {
        self.shells.len() + self.calls.len()
    }

    fn call(&self, index: usize) -> Option<&McpRow> {
        self.calls.get(index.checked_sub(self.shells.len())?)
    }

    /// The moved call `id` was stopped: the list of what is left takes its place.
    pub fn stopped_call(&mut self, id: &str) {
        self.calls.retain(|call| call.id != id);
        self.back_to_list();
        self.selected = self.selected.min(self.len().saturating_sub(1));
    }

    fn back_to_list(&mut self) {
        self.detail = false;
        self.lines.clear();
        self.runtime = None;
    }

    fn stop_selected(&self) -> Action {
        match self.call(self.selected) {
            Some(call) => Action::StopCall(call.id.clone()),
            None => Action::Stop(self.shells[self.selected].id.clone()),
        }
    }

    fn agent(&self, index: usize) -> Option<&crate::application::tools::agent::Launched> {
        let id = &self.shells.get(index)?.id;
        self.agents
            .iter()
            .find(|a| &a.task.id == id)?
            .launched
            .as_ref()
    }

    /// The Model and the effort the agent at `index` runs on.
    fn runs_on(&self, index: usize) -> &str {
        let id = &self.shells[index].id;
        let known = self.runs_on.iter().find(|(task, _)| task == id);
        known.map_or("", |(_, runs_on)| runs_on)
    }

    fn completed(&self, index: usize) -> bool {
        self.agent(index).is_some_and(|a| a.end.is_some())
    }

    fn stopped(&self, index: usize) -> bool {
        (self.shells.get(index)).is_some_and(|shell| self.stopped.contains(&shell.id))
    }

    fn ended(&self, index: usize) -> bool {
        self.completed(index) || self.stopped(index)
    }

    pub fn key(&mut self, key: Key) -> Action {
        // A moved call's detail goes back to the list, even of one
        // (bg-mcp-task-tty-120x40.json, detail-keys).
        let call = self.detail && self.call(self.selected).is_some();
        let past = usize::from(!self.calls.is_empty());
        match key {
            Key::Esc if call => self.back_to_list(),
            Key::Esc | Key::CtrlC => return Action::Close,
            Key::Up if !self.detail => self.selected = self.selected.saturating_sub(1),
            Key::Down if !self.detail && self.selected + 1 < self.len() + past => {
                self.selected += 1;
            }
            Key::Enter if !self.detail && self.selected < self.len() => self.detail = true,
            Key::Enter | Key::Char(' ') if self.detail => return Action::Close,
            Key::Left if self.detail => {
                if self.len() == 1 && !call {
                    return Action::Close;
                }
                self.back_to_list();
            }
            Key::Char('x') if self.detail && !self.ended(self.selected) => {
                return self.stop_selected();
            }
            // observer-review-120x40.json, foreground.
            Key::Char('f')
                if self.detail
                    && self.agent(self.selected).is_some()
                    && !self.ended(self.selected) =>
            {
                return Action::View(self.shells[self.selected].id.clone());
            }
            // The list that holds a moved call stops the task the pointer is on.
            Key::Char('x')
                if !self.calls.is_empty()
                    && self.selected < self.len()
                    && !self.ended(self.selected) =>
            {
                return self.stop_selected();
            }
            _ => {}
        }
        Action::Stay
    }

    /// Refresh the open detail on each new runtime second.
    pub fn refresh(&mut self, now: Instant) -> Option<&str> {
        if !self.detail {
            return None;
        }
        // A moved call has no output to read.
        if let Some(call) = self.call(self.selected) {
            self.runtime = Some(now.saturating_duration_since(call.started));
            return None;
        }
        let shell = &self.shells[self.selected];
        let elapsed = now.saturating_duration_since(shell.started);
        let previous = self.runtime.replace(elapsed);
        previous
            .is_none_or(|old| old.as_secs() != elapsed.as_secs())
            .then_some(&shell.id)
    }

    pub fn output(&mut self, lines: Vec<String>) {
        self.lines = lines;
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "Draws the panel's list and its detail of an agent, a call or a shell, each with its rows in the order the screen shows them."
    )]
    pub fn rows(&self, width: usize) -> Vec<String> {
        let mut rows = vec!["─".repeat(width)];
        if !self.detail && self.len() == 0 {
            rows.extend(
                [
                    "  Background",
                    "",
                    "  No tasks currently running",
                    "",
                    "  ❯ Earlier in this session (0)",
                    "",
                    "  Esc to close",
                ]
                .map(String::from),
            );
            return rows;
        }
        if !self.detail {
            rows.push("  Background".into());
            if self.agents.is_empty() {
                let count = Count::of(self.shells.iter(), self.calls.len());
                rows.push(format!("  {}", count.said().unwrap_or_default()));
            }
            rows.push(String::new());
            let cut = 50.min(width.saturating_sub(16));
            let label = |text: &str| view::cut(&plain(text), cut);
            // Beside a moved call the statuses stand in one column (mixed).
            let widest = (self.shells.iter().enumerate())
                .filter(|(index, _)| self.agent(*index).is_none())
                .map(|(_, shell)| wrap::cells(&label(&shell.command)))
                .chain(
                    self.calls
                        .iter()
                        .map(|c| wrap::cells(&label(&c.description))),
                )
                .max()
                .unwrap_or_default();
            let padded = |text: String| {
                let to = match self.calls.is_empty() {
                    true => 0,
                    false => widest.saturating_sub(wrap::cells(&text)),
                };
                format!("{text}{}", " ".repeat(to))
            };
            for (index, shell) in self.shells.iter().enumerate() {
                let mark = if index == self.selected { "❯" } else { " " };
                if self.agent(index).is_some() {
                    let standing = |index| match () {
                        _ if self.completed(index) => ("    Completed", "✔", "done"),
                        _ if self.stopped(index) => ("    Stopped", "✘", "stopped"),
                        _ => ("    Running", "◯", "running"),
                    };
                    let (heading, icon, status) = standing(index);
                    if index == 0 || standing(index - 1).0 != heading {
                        rows.push(heading.into());
                    }
                    let label = plain(&shell.description);
                    let runs_on = self.runs_on(index);
                    rows.push(format!("  {mark} {icon} {label}   {status} · {runs_on}"));
                    continue;
                }
                if index == 0 && !self.calls.is_empty() {
                    rows.push("    Shells".into());
                }
                let label = padded(label(&shell.command));
                rows.push(format!("  {mark} ● {label}   running"));
            }
            if !self.calls.is_empty() {
                if !self.shells.is_empty() {
                    rows.push(String::new());
                }
                rows.push("    MCP tasks".into());
            }
            for (index, call) in self.calls.iter().enumerate() {
                let mark = match self.shells.len() + index == self.selected {
                    true => "❯",
                    false => " ",
                };
                // The server's Task where the call is one, cut as an ID of this client's is.
                let server = call.server_task.as_ref();
                let id = server.map_or(&call.id, |(id, _)| id);
                let id: String = plain(id).chars().take(8).collect();
                let label = padded(label(&call.description));
                rows.push(format!("  {mark} ● {label}   working · {id}"));
            }
            rows.push(String::new());
            let earlier = self.selected == self.len() && !self.calls.is_empty();
            rows.push(if earlier {
                "  ❯   Earlier in this session (0)".into()
            } else {
                "      Earlier in this session (0)".into()
            });
            rows.push(String::new());
            rows.push(
                match (earlier, self.calls.is_empty()) {
                    (true, _) => "  ↑/↓ to navigate · Esc to close",
                    (false, true) => "  ↑/↓ to navigate · Enter to view · Esc to close",
                    (false, false) => {
                        "  ↑/↓ to navigate · x to stop · Enter to view · Esc to close"
                    }
                }
                .into(),
            );
            return rows;
        }
        if let Some(call) = self.call(self.selected) {
            rows.extend(call_detail(call, self.runtime.unwrap_or_default()));
            return rows;
        }
        let shell = &self.shells[self.selected];
        rows.push(format!("  {}", plain(&shell.description)));
        if let Some(agent) = self.agent(self.selected) {
            let kind = plain(&agent.kind);
            let elapsed = duration(self.runtime.unwrap_or_default());
            let runs_on = self.runs_on(self.selected);
            let ended = self.ended(self.selected);
            rows.push(match self.stopped(self.selected) {
                true => format!("  {kind} · stopped · {runs_on}"),
                false => format!("  {kind} · {elapsed} · {runs_on}"),
            });
            if let Some(folder) = agent.choices.worktree.folder() {
                let where_it_is = match ended {
                    true => format!("Left its worktree: {}", folder.display()),
                    false => format!("Works in a worktree: {}", folder.display()),
                };
                let parts = wrap::hard(&plain(&where_it_is), width.saturating_sub(2));
                rows.extend(parts.into_iter().map(|part| format!("  {part}")));
            }
            rows.push(String::new());
            rows.push("  Prompt".into());
            for line in agent.prompt.lines() {
                for part in wrap::hard(&plain(line), width.saturating_sub(2)) {
                    rows.push(format!("  {part}"));
                }
            }
            rows.push(String::new());
            let stop = if self.stopped(self.selected) {
                ""
            } else {
                "x to stop · f to foreground · "
            };
            rows.push(format!(
                "  ← to go back · {stop}Enter/Space to close · Esc to close"
            ));
            return rows;
        }
        rows.push("  shell".into());
        rows.push(String::new());
        rows.push("  Status:   running".into());
        rows.push(format!(
            "  Runtime:  {}",
            duration(self.runtime.unwrap_or_default())
        ));
        let command = plain(&shell.command);
        for (i, part) in wrap::words(&command, width.saturating_sub(14))
            .iter()
            .enumerate()
        {
            let label = if i == 0 {
                "  Command:  "
            } else {
                "            "
            };
            rows.push(format!("{label}{part}"));
        }
        rows.push(String::new());
        rows.push("  Output".into());
        let count = self.lines.len();
        if count == 0 {
            rows.push("  No output yet".into());
        } else {
            let inside = width.saturating_sub(6);
            let rule = "─".repeat(inside);
            rows.push(format!("  ╭{rule}╮"));
            for i in 0..OUTPUT_ROWS {
                let line = self.lines.get(i).map_or("", String::as_str);
                let text = view::cut(&plain(line), inside.saturating_sub(2));
                let pad = " ".repeat(inside.saturating_sub(1 + wrap::cells(&text)));
                rows.push(format!("  │ {text}{pad}│"));
            }
            rows.push(format!("  ╰{rule}╯"));
            let noun = if count == 1 { "line" } else { "lines" };
            rows.push(format!("  Showing {count} {noun}"));
        }
        rows.push(String::new());
        rows.push("  ← to go back · x to stop · Enter/Space to close · Esc to close".into());
        rows
    }
}

/// The detail of a moved call that has run for `elapsed`: a server's Task also says how often it
/// is asked about and that it goes on without the Session (bg-mcp-task-tty-120x40.json, stop and
/// task-stop).
fn call_detail(call: &McpRow, elapsed: Duration) -> Vec<String> {
    let mut rows = vec![
        format!("  {}", plain(&call.description)),
        "  MCP task".into(),
        String::new(),
    ];
    let runtime = duration(elapsed);
    match &call.server_task {
        None => rows.extend([
            "  Status:   working".into(),
            format!("  Runtime:  {runtime}"),
            format!("  Task:     {}", call.id),
        ]),
        Some((server, poll)) => {
            let every = duration((*poll).max(Duration::from_secs(1)));
            rows.extend([
                "  Status:       working".into(),
                format!("  Runtime:      {runtime} · checks every {every}"),
                format!("  Task:         {}", call.id),
                format!("  Server task:  {}", plain(server)),
                String::new(),
                "  Runs on the server, and keeps running after you exit this session.".into(),
            ]);
        }
    }
    rows.push(String::new());
    rows.push("  x to stop · Enter/Space to close · Esc to go back".into());
    rows
}

fn plain(text: &str) -> String {
    text.replace(char::is_control, " ")
}
