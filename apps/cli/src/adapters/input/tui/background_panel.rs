//! The list and detail in fixtures/background. Shell commands and agents share a list.

use super::{conversation::duration, keys::Key, view, wrap};
use crate::application::tools::{Background, RunningShell};
use std::time::{Duration, Instant};

pub(super) const FOCUSED: &str = " · enter to view tasks";
/// The mode row while a workflow run's row under the composer is selected, without the stop
/// Ryuzi has not built ("  enter to view · x to stop" in
/// fixtures/background/workflow-shell-120x40.json, t-inline: down).
pub(super) const WORKFLOW_FOCUSED: &str = "  enter to view";
pub(super) const OUTPUT_ROWS: usize = 10;

/// A Model as a row of a panel names it.
pub(super) fn model_name(model: &str) -> String {
    match model {
        "claude-opus-5-5" => "Opus 5.5".into(),
        other => plain(other),
    }
}

pub(super) enum Action {
    Stay,
    Close,
    Stop(String),
}

pub(super) struct Panel {
    shells: Vec<RunningShell>,
    agents: Vec<Background>,
    model: String,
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
            model: String::new(),
            selected: 0,
            runtime: None,
            lines: Vec::new(),
        }
    }

    pub fn with_agents(mut self, agents: Vec<Background>, model: &str) -> Self {
        self.model = model_name(model);
        self.shells.extend(agents.iter().map(|a| a.shell.clone()));
        self.agents = agents;
        self.detail = self.shells.len() == 1 && !self.completed(0);
        self
    }

    fn agent(&self, index: usize) -> Option<&crate::application::tools::agent::Launched> {
        let id = &self.shells.get(index)?.id;
        self.agents
            .iter()
            .find(|a| &a.task.id == id)?
            .launched
            .as_ref()
    }

    fn completed(&self, index: usize) -> bool {
        self.agent(index).is_some_and(|a| a.end.is_some())
    }

    pub fn key(&mut self, key: Key) -> Action {
        match key {
            Key::Esc | Key::CtrlC => return Action::Close,
            Key::Up if !self.detail => self.selected = self.selected.saturating_sub(1),
            Key::Down if !self.detail && self.selected + 1 < self.shells.len() => {
                self.selected += 1;
            }
            Key::Enter if !self.detail && !self.shells.is_empty() => self.detail = true,
            Key::Enter | Key::Char(' ') if self.detail => return Action::Close,
            Key::Left if self.detail => {
                if self.shells.len() == 1 {
                    return Action::Close;
                }
                self.detail = false;
                self.lines.clear();
                self.runtime = None;
            }
            Key::Char('x') if self.detail && !self.completed(self.selected) => {
                return Action::Stop(self.shells[self.selected].id.clone());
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

    pub fn rows(&self, width: usize) -> Vec<String> {
        let mut rows = vec!["─".repeat(width)];
        if !self.detail {
            rows.push("  Background".into());
            if self.agents.is_empty() {
                rows.push(format!("  {} shells", self.shells.len()));
            }
            rows.push(String::new());
            for (index, shell) in self.shells.iter().enumerate() {
                let mark = if index == self.selected { "❯" } else { " " };
                if self.agent(index).is_some() {
                    let done = self.completed(index);
                    if index == 0 || self.completed(index - 1) != done {
                        rows.push(if done { "    Completed" } else { "    Running" }.into());
                    }
                    let (icon, status) = if done {
                        ("✔", "done")
                    } else {
                        ("◯", "running")
                    };
                    let label = plain(&shell.description);
                    rows.push(format!(
                        "  {mark} {icon} {label}   {status} · {}",
                        self.model
                    ));
                    continue;
                }
                let label = view::cut(&plain(&shell.command), 50.min(width.saturating_sub(16)));
                rows.push(format!("  {mark} ● {label}   running"));
            }
            rows.push(String::new());
            rows.push("      Earlier in this session (0)".into());
            rows.push(String::new());
            rows.push("  ↑/↓ to navigate · Enter to view · Esc to close".into());
            return rows;
        }
        let shell = &self.shells[self.selected];
        rows.push(format!("  {}", plain(&shell.description)));
        if let Some(agent) = self.agent(self.selected) {
            let kind = plain(&agent.kind);
            let elapsed = duration(self.runtime.unwrap_or_default());
            rows.push(format!("  {kind} · {elapsed} · {}", self.model));
            rows.push(String::new());
            rows.push("  Prompt".into());
            for line in agent.prompt.lines() {
                for part in wrap::hard(&plain(line), width.saturating_sub(2)) {
                    rows.push(format!("  {part}"));
                }
            }
            rows.push(String::new());
            rows.push("  ← to go back · x to stop · f to foreground · Enter/Space to close · Esc to close".into());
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

fn plain(text: &str) -> String {
    text.replace(char::is_control, " ")
}
