//! Collect one single-choice answer for a pending tool call.
use super::composer::editor_name;
use super::conversation::web_permission_text;
use super::keys::Key;
use super::view::Entry;
use super::wrap;
use crate::application::tools::{question::Item, Answer, Report};
use std::sync::mpsc::Sender;

pub(super) struct Dialog {
    item: Item,
    focus: usize,
    other: String,
    pub drawn: bool,
    reply: Sender<Answer>,
}

fn shown(text: &str) -> std::borrow::Cow<'_, str> {
    web_permission_text(text, false)
}

impl Dialog {
    pub fn new(item: &Item, reply: Sender<Answer>) -> Self {
        Self {
            item: item.clone(),
            focus: 0,
            other: String::new(),
            drawn: false,
            reply,
        }
    }

    pub fn paste(&mut self, chars: impl Iterator<Item = char>) {
        if self.focus == self.item.options.len() {
            self.other.extend(chars);
        }
    }

    pub fn key(
        &mut self,
        key: Key,
        (width, height): (usize, usize),
        transcript: &mut Vec<Entry>,
    ) -> bool {
        let item = &self.item;
        let other = item.options.len();
        match key {
            Key::Down if self.focus <= other => self.focus += 1,
            Key::Up => self.focus = self.focus.saturating_sub(1),
            Key::Char(c) if self.focus == other => self.other.push(c),
            Key::Backspace if self.focus == other => {
                self.other.pop();
            }
            Key::Esc => return self.finish(Answer::No, transcript),
            Key::Enter
                if width == 0
                    || !super::view::fitted(self.rows(width, None), height)
                        .0
                        .iter()
                        .any(|row| row.starts_with('❯')) => {}
            Key::Enter if self.focus == other + 1 => return self.finish(Answer::Chat, transcript),
            Key::Enter if self.focus == other && self.other.trim().is_empty() => {}
            Key::Enter => {
                let label = item.options.get(self.focus).map_or(&self.other, |o| &o.0);
                return self.finish(Answer::Selected(label.clone()), transcript);
            }
            _ => {}
        }
        false
    }

    fn finish(&self, answer: Answer, transcript: &mut Vec<Entry>) -> bool {
        let question = shown(&self.item.question);
        let (verb, result) = match &answer {
            Answer::Selected(value) => ("Answered", format!("· {question} → {}", shown(value))),
            _ => {
                let labels = self
                    .item
                    .options
                    .iter()
                    .map(|(l, _)| shown(l))
                    .collect::<Vec<_>>();
                (
                    "Declined to answer",
                    format!("· {question} ({})", labels.join(" / ")),
                )
            }
        };
        transcript.push(Entry::Answered {
            row: format!("● {verb} Ryuzi's questions:"),
            result: vec![result],
        });
        let _ = self.reply.send(answer);
        true
    }

    pub fn cursor(&self, planning: bool) -> Option<(usize, usize)> {
        let count = self.item.options.len();
        (self.focus == count).then(|| {
            (
                5 + count * 2 + 2 * usize::from(planning),
                5 + wrap::cells(&shown(&self.other)),
            )
        })
    }

    pub fn rows(&self, width: usize, plan: Option<&std::path::Path>) -> Vec<String> {
        let item = &self.item;
        let rule = "─".repeat(width);
        let mut rows = Vec::new();
        if let Some(path) = plan {
            rows.push(rule.clone());
            rows.push(format!("Planning: {}", shown(&path.to_string_lossy())));
        }
        rows.extend([
            rule.clone(),
            format!(" ☐ {}", shown(&item.header)),
            String::new(),
            shown(&item.question).into_owned(),
            String::new(),
        ]);
        let choice = |i, label: &str| {
            let pointer = if i == self.focus { '❯' } else { ' ' };
            format!("{pointer} {}. {}", i + 1, shown(label))
        };
        for (i, (label, description)) in item.options.iter().enumerate() {
            rows.push(choice(i, label));
            rows.push(format!("     {}", shown(description)));
        }
        let count = item.options.len();
        let other = if self.other.is_empty() {
            "Type something."
        } else {
            &self.other
        };
        rows.push(choice(count, other));
        rows.push(rule);
        rows.push(choice(count + 1, "Chat about this"));
        rows.push(String::new());
        let mut hint = String::from("Enter to select · ↑/↓ to navigate");
        if self.focus >= count {
            hint.push_str(&format!(" · ctrl+g to edit in {}", editor_name()));
        }
        rows.push(format!("{hint} · Esc to cancel"));
        rows
    }
}

pub(super) fn error(report: &Report, content: &str, transcript: &mut Vec<Entry>) {
    let reason = match report {
        Report::Refused => "Invalid tool parameters".into(),
        Report::Denied => format!("Error: {}.", content.split('.').next().unwrap_or(content)),
        _ => return,
    };
    transcript.push(Entry::Refusal(reason));
}
