//! The bottom-aligned picker of rewind-picker-open-cancel-120x40.json.
use std::time::Instant;

use super::keys::Key;
use crate::domain::rewind::Entry;

/// Where the Session stood when a prompt was sent.
pub struct Point {
    pub line: String,
    pub sent: Instant,
    /// How many messages the history held before the prompt.
    pub history: Option<usize>,
    /// How many transcript entries stood above the prompt.
    pub transcript: usize,
    /// The prompt's number on the current journal chain, which is how
    /// the journal finds it: the list of points can be shorter than the journal's.
    pub index: usize,
}

pub enum Decision {
    Stay,
    Close,
    Previous(String),
    Restore {
        at: usize,
        files: bool,
        conversation: bool,
    },
}

pub struct Picker {
    previous: Option<String>,
    changes: Vec<Entry>,
    focus: usize,
    option: Option<usize>,
    failed: Option<[String; 2]>,
}

#[derive(Clone, Copy)]
enum Action {
    Both,
    Conversation,
    Code,
    From,
    Until,
    Cancel,
}

use Action::*;

impl Action {
    fn label(self) -> &'static str {
        match self {
            Both => "Restore code and conversation",
            Conversation => "Restore conversation",
            Code => "Restore code",
            From => "Summarize from here",
            Until => "Summarize up to here",
            Cancel => "Never mind",
        }
    }
}

const CONTEXT: &str = ": add context (optional)";

impl Picker {
    fn offset(&self) -> usize {
        usize::from(self.previous.is_some())
    }

    fn with_files(&self) -> bool {
        self.changes
            .get(self.focus - self.offset())
            .is_some_and(|entry| entry.restore.changed())
    }

    fn options(&self) -> &'static [Action] {
        if self.with_files() {
            &[Both, Conversation, Code, From, Until, Cancel]
        } else {
            &[Conversation, From, Until, Cancel]
        }
    }

    /// The summarize actions have no measured behavior beyond their rows
    /// (rewind-confirmation-120x40.json).
    fn choose(&mut self, action: Action) -> Decision {
        match action {
            Cancel => self.option = None,
            Conversation | Code | Both => {
                return Decision::Restore {
                    at: self.focus - self.offset(),
                    files: matches!(action, Code | Both),
                    conversation: matches!(action, Conversation | Both),
                }
            }
            From | Until => {}
        }
        Decision::Stay
    }

    pub fn cursor(&self) -> Option<(usize, usize)> {
        let focus = self.option?;
        let action = self.options()[focus];
        matches!(action, From | Until)
            .then(|| (10 + focus, 7 + action.label().len() + CONTEXT.len()))
    }

    /// rewind-confirmation-120x40.json. The one-line summaries move the top rule down.
    fn confirmation(&self, rows: &mut Vec<String>, point: &Point, focus: usize) {
        let elapsed = point.sent.elapsed().as_secs();
        let age = if elapsed < 60 {
            format!("{elapsed}s")
        } else {
            format!("{}m", elapsed / 60)
        };
        rows.extend([
            "  Restore to the point before you sent this message:".into(),
            String::new(),
            format!("  │ {}", point.line),
            format!("  │ ({age} ago)"),
            String::new(),
        ]);
        let options = self.options();
        let selected = options[focus];
        match selected {
            From => rows.push("  Messages after this point will be summarized.".into()),
            Until => rows.push("  Earlier messages will be summarized. This message and later ones stay as they are.".into()),
            _ => {
                rows.push(if matches!(selected, Both | Conversation) {
                    "  The conversation goes back to before this message."
                } else {
                    "  The conversation will be unchanged."
                }.into());
                rows.push(if matches!(selected, Both | Code) {
                    format!("  {}", self.changes[self.focus - self.offset()].restore.preview())
                } else {
                    "  The code will be unchanged.".into()
                });
            }
        }
        rows.push(String::new());
        for (i, action) in options.iter().enumerate() {
            let marker = if i == focus { '❯' } else { ' ' };
            let context = if i == focus && matches!(action, From | Until) {
                CONTEXT
            } else {
                ""
            };
            rows.push(format!("  {marker} {}. {}{context}", i + 1, action.label()));
        }
        if self.with_files() {
            rows.extend([
                String::new(),
                "  ⚠ Restored files go back whole, losing later changes by anyone. \
                 Bash changes to other files are not undone."
                    .into(),
                String::new(),
            ]);
        }
    }

    pub fn new(previous: Option<String>, changes: Vec<Entry>) -> Self {
        Self {
            focus: changes.len() + usize::from(previous.is_some()),
            previous,
            changes,
            option: None,
            failed: None,
        }
    }

    pub fn failure(&mut self, count: usize) {
        self.option = None;
        let noun = if count == 1 { "file" } else { "files" };
        self.failed = Some([
            "  ✘ Failed to restore the code:".into(),
            format!("    No files were restored: {count} {noun} failed (backup missing, or the file could not be updated)"),
        ]);
    }

    pub fn conversation_failure(&mut self) {
        self.option = None;
        self.failed = Some([
            "  ✘ Failed to restore the conversation.".into(),
            "    The code was restored. The conversation is unchanged.".into(),
        ]);
    }

    pub fn key(&mut self, key: Key) -> Decision {
        let count = self.changes.len() + self.offset();
        if self.failed.is_some() {
            return if key == Key::Esc {
                Decision::Close
            } else {
                Decision::Stay
            };
        }
        if let Some(focus) = self.option {
            let options = self.options();
            let n = options.len();
            match key {
                Key::Esc => self.option = None,
                Key::Up => self.option = Some((focus + n - 1) % n),
                Key::Down => self.option = Some((focus + 1) % n),
                Key::Enter => return self.choose(options[focus]),
                Key::Char(digit @ '1'..='6') => {
                    if let Some(&action) = options.get(digit as usize - '1' as usize) {
                        return self.choose(action);
                    }
                }
                _ => {}
            }
            return Decision::Stay;
        }
        match key {
            Key::Esc => return Decision::Close,
            Key::Enter if self.focus < self.offset() => {
                return Decision::Previous(self.previous.take().unwrap())
            }
            Key::Enter if self.focus < count => self.option = Some(0),
            Key::Enter if count > 0 && self.focus == count => return Decision::Close,
            Key::Up | Key::CtrlP | Key::Char('k') => self.focus = self.focus.saturating_sub(1),
            Key::Down | Key::CtrlN | Key::Char('j') => self.focus = (self.focus + 1).min(count),
            Key::Home => self.focus = 0,
            Key::End => self.focus = count,
            _ => {}
        }
        Decision::Stay
    }

    pub fn rows(&self, points: &[Point], width: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Rewind".into(), String::new()];
        if let Some(failed) = &self.failed {
            rows.extend(failed.iter().cloned());
            rows.extend([String::new(), "  Esc to cancel".into()]);
            return rows;
        }
        if let Some(focus) = self.option {
            self.confirmation(&mut rows, &points[self.focus - self.offset()], focus);
            return rows;
        }
        if points.is_empty() && self.previous.is_none() {
            rows.extend([
                "  Nothing to rewind to yet.".into(),
                String::new(),
                "  Esc to cancel".into(),
            ]);
            return rows;
        }
        rows.push("  Restore the code and/or conversation to the point before…".into());
        rows.push(String::new());
        let marker = |i| if i == self.focus { '❯' } else { ' ' };
        if let Some(id) = &self.previous {
            rows.extend([
                format!("  {} /resume {id} (previous session)", marker(0)),
                String::new(),
                String::new(),
            ]);
        }
        for (i, point) in points.iter().enumerate() {
            let summary = self
                .changes
                .get(i)
                .map(|entry| entry.turn.summary())
                .unwrap_or_else(|| "No code changes".into());
            rows.push(format!("  {} {}", marker(i + self.offset()), point.line));
            rows.push(format!("    {summary}"));
            rows.push(String::new());
        }
        rows.push(format!(
            "  {} (current)",
            marker(points.len() + self.offset())
        ));
        rows.extend([String::new(), String::new(), String::new()]);
        rows.push("  ↑/↓ to navigate · Enter to continue · Esc to cancel".into());
        rows
    }
}
