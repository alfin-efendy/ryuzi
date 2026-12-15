//! The list and detail in fixtures/background. Only running shells are available.

use super::{conversation::duration, keys::Key, view, wrap};
use crate::application::tools::RunningShell;
use std::time::{Duration, Instant};

pub(super) const FOCUSED: &str = " · enter to view tasks";
pub(super) const OUTPUT_ROWS: usize = 10;

pub(super) enum Action {
    Stay,
    Close,
    Stop(String),
}

pub(super) struct Panel {
    shells: Vec<RunningShell>,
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
            selected: 0,
            runtime: None,
            lines: Vec::new(),
        }
    }

    pub fn key(&mut self, key: Key) -> Action {
        match key {
            Key::Esc => return Action::Close,
            Key::Up if !self.detail => self.selected = self.selected.saturating_sub(1),
            Key::Down if !self.detail && self.selected + 1 < self.shells.len() => {
                self.selected += 1;
            }
            Key::Enter if !self.detail => self.detail = true,
            Key::Enter | Key::Char(' ') if self.detail => return Action::Close,
            Key::Left if self.detail => {
                if self.shells.len() == 1 {
                    return Action::Close;
                }
                self.detail = false;
                self.lines.clear();
                self.runtime = None;
            }
            Key::Char('x') if self.detail => {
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
            rows.push(format!("  {} shells", self.shells.len()));
            rows.push(String::new());
            for (index, shell) in self.shells.iter().enumerate() {
                let mark = if index == self.selected { "❯" } else { " " };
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
