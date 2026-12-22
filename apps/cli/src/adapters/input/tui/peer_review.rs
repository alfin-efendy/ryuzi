//! The review of a held message from another Session: who sent it, why it waits, what would be
//! delivered, and the two answers, in the composer's place (the comparator's chunk-7efwbsvy.js
//! `h$e`; read from the source and not measured). The offer to always deliver
//! (`heldMessage:alwaysDeliver`) is F02's and not built, and a denial sends no receipt, so the
//! option does not say the sender is told.

use super::keys::Key;
use super::wrap;

/// The most rows of the message's body the review shows.
const BODY: usize = 8;

pub(super) struct Review {
    /// The held message it decides.
    pub id: u64,
    identity: String,
    reason: &'static str,
    body: String,
    /// The second answer, to deliver, has the focus; the first, to deny, has it at first.
    deliver: bool,
    /// Whether a frame has shown it, before which a key does not answer it.
    pub drawn: bool,
}

impl Review {
    pub fn new(id: u64, identity: String, reason: &'static str, body: String) -> Review {
        Review {
            id,
            identity,
            reason,
            body,
            deliver: false,
            drawn: false,
        }
    }

    /// Moves the focus, or gives the answer: whether to deliver the message.
    pub fn key(&mut self, key: Key) -> Option<bool> {
        if !self.drawn {
            return None;
        }
        match key {
            Key::Up => self.deliver = false,
            Key::Down => self.deliver = true,
            Key::Esc => return Some(false),
            Key::Enter => return Some(self.deliver),
            _ => {}
        }
        None
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        let inner = width.saturating_sub(2).max(1);
        let indented = |text: &str| {
            wrap::hard(text, inner)
                .into_iter()
                .map(|row| format!(" {row}"))
                .collect::<Vec<_>>()
        };
        let mut rows = vec![String::new(), "─".repeat(width)];
        rows.extend(indented(&self.identity));
        rows.extend(indented(self.reason));
        rows.push(String::new());
        rows.push(" Message body (this is what will be delivered):".into());
        let body = indented(&self.body);
        let lines = self.body.lines().count();
        let cut = body.len() > BODY;
        rows.extend(body.into_iter().take(BODY));
        if cut {
            let characters = self.body.chars().count();
            rows.extend(indented(&format!(
                "…[{lines} lines, {characters} chars total — full body will be delivered on \
                 approve]"
            )));
        }
        rows.push(String::new());
        for (focused, label) in [
            (!self.deliver, "Deny — drop it"),
            (self.deliver, "Deliver this message to Ryuzi"),
        ] {
            let mark = if focused { "❯" } else { " " };
            rows.push(format!(" {mark} {label}"));
        }
        rows
    }
}
