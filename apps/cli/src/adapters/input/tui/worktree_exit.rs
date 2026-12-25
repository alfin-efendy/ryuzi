//! The question whether to keep the Session's worktree when the person leaves, and what follows
//! the end of the shell (fixtures/background/worktree-shell-120x40.json; F12 R58).

use std::env;
use std::io::{self, Write};

use super::keys::Key;
use super::option_clicks::Options;
use super::{view, wrap};
use crate::adapters::output::git::worktree as git;
use crate::domain::worktree::leaving::{self, Question, Standing};
use crate::domain::worktree::Session;

/// What becomes of the worktree once the shell has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Parting {
    /// The Session did not make it.
    Left,
    /// Its folder is gone.
    Gone,
    Kept,
    /// Removed, knowing what goes with it: `asked` when the person chose it.
    Removed {
        told: Option<Standing>,
        asked: bool,
    },
}

impl Parting {
    /// Does it and says so on the main screen. The shell has ended, and with it the commands that
    /// worked in the folder.
    pub fn carry_out(self, session: &Session) {
        // A launch with -w works in the worktree itself, which Windows would not delete then.
        let _ = env::set_current_dir(&session.original);
        let said = match self {
            Parting::Left => leaving::returned(session),
            Parting::Gone => leaving::gone(session),
            Parting::Kept => {
                let _ = git::unlock(session);
                leaving::kept(session)
            }
            Parting::Removed { told, asked } => {
                say(leaving::REMOVING);
                match (git::leaving::remove(session, told.as_ref()), told) {
                    (Err(why), _) => leaving::stays(session, why),
                    (Ok(()), Some(told)) if !asked => leaving::removed_unasked(&told.head),
                    (Ok(()), told) => leaving::removed(session, told.as_ref()),
                }
            }
        };
        say(&said);
    }
}

fn say(line: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

pub(super) struct Dialog {
    question: Question,
    /// The line of the `/exit` that asked, for the transcript when the person stays.
    pub typed: Option<String>,
    /// The rule of a command's dialog, and not that of the keys' or the classic renderer's.
    upper: bool,
    remove: bool,
    answered: bool,
}

/// Where the text of the options starts, and the blank columns after it.
const COLUMN: usize = 24;
const PADDING: usize = 2;

impl Dialog {
    pub fn open(question: Question, typed: Option<String>, upper: bool) -> Dialog {
        Dialog {
            question,
            typed,
            upper,
            remove: false,
            answered: false,
        }
    }

    /// Returns true to dismiss the dialog and stay in the Session.
    pub fn key(&mut self, key: Key) -> bool {
        match key.folded_digit() {
            Key::Up => self.remove = false,
            Key::Down => self.remove = true,
            Key::Esc => return true,
            Key::Enter => self.answered = true,
            Key::Char(digit @ ('1' | '2')) => {
                self.remove = digit == '2';
                self.answered = true;
            }
            _ => {}
        }
        false
    }

    pub fn focus_on(&mut self, option: usize) {
        self.remove = option == 1;
    }

    /// What the person chose, once they did.
    pub fn answer(&self) -> Option<Parting> {
        self.answered.then(|| match self.remove {
            false => Parting::Kept,
            true => Parting::Removed {
                told: self.question.told.clone(),
                asked: true,
            },
        })
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        self.rows_in(width, &mut Options::default())
    }

    /// The dialog's rows, and in `options` the cells of the two choices.
    pub fn rows_in(&self, width: usize, options: &mut Options) -> Vec<String> {
        let rule = if self.upper { "▔" } else { "─" };
        let mut rows = vec![rule.repeat(width), format!("  {}", leaving::TITLE)];
        let about = wrap::words(&self.question.about, view::text_width(width));
        rows.extend(about.into_iter().map(|line| format!("  {line}")));
        rows.push(String::new());
        let choices = [
            (leaving::KEEP, &self.question.keep),
            (leaving::REMOVE, &self.question.remove),
        ];
        for (option, (label, does)) in choices.into_iter().enumerate() {
            let mark = if self.remove == (option == 1) {
                "❯"
            } else {
                " "
            };
            let label = format!("  {mark} {}. {label}", option + 1);
            let does = wrap::hard(does, width.saturating_sub(COLUMN + PADDING).max(1));
            let mut does = does.into_iter();
            let first = does.next().unwrap_or_default();
            let start = rows.len();
            let pad = COLUMN - wrap::cells(&label).min(COLUMN);
            options.draw(
                &mut rows,
                format!("{label}{}{first}", " ".repeat(pad)),
                width,
                PADDING,
                option,
            );
            rows.extend(does.map(|line| format!("{}{line}", " ".repeat(COLUMN))));
            options.add_padded(start + 1..rows.len(), width, PADDING, option);
        }
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".into());
        #[cfg(test)]
        super::option_clicks::row_below(&mut rows);
        rows
    }
}
