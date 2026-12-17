//! Exit confirmation from fixtures/authorization/bash-process-control-120x40.json.

use super::keys::Key;
use crate::application::tools::RunningShell;

#[derive(Default, PartialEq)]
enum Choice {
    #[default]
    Exit,
    Stay,
}

#[derive(Default)]
pub(super) struct Dialog {
    focus: Choice,
    pub confirmed: bool,
}

impl Dialog {
    /// Returns true to dismiss the dialog and stay in the Session.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Up => self.focus = Choice::Exit,
            Key::Down => self.focus = Choice::Stay,
            Key::Esc | Key::CtrlC => return true,
            Key::Enter if self.focus == Choice::Stay => return true,
            Key::Char('1') if self.focus == Choice::Exit => self.confirmed = true,
            Key::Enter => self.confirmed = true,
            _ => {}
        }
        false
    }

    pub fn rows(&self, width: usize, shells: &[RunningShell]) -> Vec<String> {
        let mut rows = vec![
            String::new(),
            "─".repeat(width),
            "  Background work is running".into(),
            "  The following will stop when you exit:".into(),
            String::new(),
        ];
        // two-shells-120x40.json lists shells in launch order here, newest last.
        for shell in shells.iter().rev() {
            let description = shell.description.replace(char::is_control, " ");
            rows.push(format!("  shell · {description}"));
        }
        rows.push(String::new());
        for (choice, label) in [
            (Choice::Exit, "1. Exit and stop tasks"),
            (Choice::Stay, "2. Stay"),
        ] {
            let mark = if choice == self.focus { "❯" } else { " " };
            rows.push(format!("  {mark} {label}"));
        }
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".into());
        rows
    }
}
