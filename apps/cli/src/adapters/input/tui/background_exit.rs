//! Exit confirmation from fixtures/authorization/bash-process-control-120x40.json.

use super::keys::Key;
use super::option_clicks::Options;
use crate::application::tools::mcp_task::McpRow;
use crate::application::tools::RunningShell;

#[derive(Default, PartialEq)]
enum Choice {
    #[default]
    Exit,
    Stay,
}

pub(super) struct Dialog {
    focus: Choice,
    pub confirmed: bool,
    descriptions: Vec<String>,
}

impl Dialog {
    /// The list stays as it was when the dialog opened, even as a command
    /// finishes (composer-shell-background-120x40.json, exit-2 and wait-exit).
    /// The moved MCP calls follow the commands (bg-mcp-task-tty-120x40.json, exit-stop).
    pub fn open(shells: &[RunningShell], calls: &[McpRow]) -> Self {
        let listed = |kind: &str, description: &str| {
            let description = description.replace(char::is_control, " ");
            format!("{kind} · {}", super::view::cut(&description, 50))
        };
        // two-shells-120x40.json lists shells in launch order here, newest last.
        let shells = shells.iter().rev();
        let calls = calls.iter().rev();
        let descriptions = shells
            .map(|shell| listed("shell", &shell.description))
            .chain(calls.map(|call| listed("MCP task", &call.description)))
            .collect();
        Self {
            focus: Choice::default(),
            confirmed: false,
            descriptions,
        }
    }

    /// Returns true to dismiss the dialog and stay in the Session.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Up => self.focus = Choice::Exit,
            Key::Down => self.focus = Choice::Stay,
            // A digit takes the option of that number, wherever the focus is
            // (fixtures/authorization/exit-dialog-digits-120x40.json).
            Key::Esc | Key::Char('2') => return true,
            Key::Enter if self.focus == Choice::Stay => return true,
            Key::Char('1') | Key::Enter => self.confirmed = true,
            _ => {}
        }
        false
    }

    pub fn focus_on(&mut self, option: usize) {
        self.focus = match option {
            0 => Choice::Exit,
            _ => Choice::Stay,
        };
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        self.rows_in(width, &mut Options::default())
    }

    /// The dialog's rows, and in `options` the cells of the two choices.
    pub fn rows_in(&self, width: usize, options: &mut Options) -> Vec<String> {
        let mut rows = vec![
            String::new(),
            "─".repeat(width),
            "  Background work is running".into(),
            "  The following will stop when you exit:".into(),
            String::new(),
        ];
        for description in &self.descriptions {
            rows.push(format!("  {description}"));
        }
        rows.push(String::new());
        #[cfg(test)]
        super::option_clicks::row_above(&mut rows);
        let choices = [
            (Choice::Exit, "1. Exit and stop tasks"),
            (Choice::Stay, "2. Stay"),
        ];
        for (option, (choice, label)) in choices.into_iter().enumerate() {
            let mark = if choice == self.focus { "❯" } else { " " };
            options.draw(&mut rows, format!("  {mark} {label}"), width, 2, option);
        }
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".into());
        #[cfg(test)]
        super::option_clicks::row_below(&mut rows);
        rows
    }
}
