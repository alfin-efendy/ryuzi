//! The review of a held message from another Session: who sent it, why it waits, what would be
//! delivered, and the two answers, in the composer's place (the comparator's chunk-7efwbsvy.js
//! `h$e` in the frame of chunk-9z2md7fs.js `Vl`; read from the source and not measured). The
//! offer to always deliver (`heldMessage:alwaysDeliver`) is F02's and not built, and a denial
//! sends no receipt, so the option does not say the sender is told.

use super::conversation::command_rows;
use super::keys::Key;
use super::wrap;

/// The title's row, whose end takes the hint of a pressed Ctrl-C: the review has no row of hints
/// (`Vl`'s `aside`).
pub(super) const TITLE: &str = " Held message from another session";
/// The answers' labels, the first to deny and the second to deliver.
const ANSWERS: [&str; 2] = ["Deny — drop it", "Deliver this message to Ryuzi"];
/// The rows of the frame around the heading, the body and the answers: the rule, the title and
/// the dashed rules (`pVt`).
const FRAME: usize = 4;
/// The blank rows and the body's heading, which a low screen leaves out (`mVt`).
const MARGINS: usize = 5;

/// What the review shows of the message's text.
pub(super) struct Body {
    pub lines: Vec<String>,
    /// Whether `lines` leave something out.
    pub cut: bool,
    /// How much text there is, which stands for what is left out.
    pub totals: String,
}

pub(super) struct Review {
    /// The held message it decides.
    pub id: u64,
    sender: String,
    reason: &'static str,
    body: Body,
    /// The second answer, to deliver, has the focus; the first, to deny, has it at first.
    deliver: bool,
    /// Whether a frame has shown it, before which a key does not answer it.
    pub drawn: bool,
}

impl Review {
    pub fn new(id: u64, sender: String, reason: &'static str, body: Body) -> Review {
        Review {
            id,
            sender,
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

    /// The body's rows, with the totals when it is `cut`.
    fn body(&self, width: usize, cut: bool) -> Vec<String> {
        let mut text = self.body.lines.join("\n");
        if cut {
            text = format!("{text}\n{}", self.body.totals);
        }
        match text.trim().is_empty() {
            true => Vec::new(),
            false => command_rows(&text, width),
        }
    }

    /// The rows on a screen `width` columns wide and `height` rows high. A low screen loses the
    /// margins, then the longer heading, then rows of the body, never the answers.
    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let inner = width.saturating_sub(2).max(1);
        let indented = |text: &str| -> Vec<String> {
            let rows = wrap::hard(text, inner).into_iter();
            rows.map(|row| format!(" {row}")).collect()
        };
        let mut body = self.body(width, self.body.cut);
        let totals = wrap::hard(&self.body.totals, width.saturating_sub(4).max(1)).len();
        let full = indented(&format!(
            "Another Ryuzi session sent a message: from {}",
            self.sender
        ));
        let reason = indented(self.reason);
        let left = |heading: usize| height.saturating_sub(FRAME + heading + ANSWERS.len());
        let (heading, reason) = match left(full.len() + reason.len()) >= body.len().min(1 + totals)
        {
            true => (full, reason),
            false => (indented(&format!("From {}", self.sender)), Vec::new()),
        };
        let left = left(heading.len() + reason.len());
        let margin = body.len() + MARGINS <= left;
        if body.len() > left {
            body = self.body(width, true);
            let kept = left.saturating_sub(totals).max(1);
            body.drain(kept.min(body.len() - totals)..body.len() - totals);
        }
        let gap = |rows: &mut Vec<String>| rows.extend(margin.then(String::new));
        let mut rows = Vec::new();
        gap(&mut rows);
        rows.push("─".repeat(width));
        rows.push(TITLE.into());
        gap(&mut rows);
        rows.extend(heading);
        if !reason.is_empty() {
            gap(&mut rows);
            rows.extend(reason);
        }
        if body.is_empty() {
            rows.push(String::new());
        } else {
            if margin {
                gap(&mut rows);
                rows.push(" Message body (this is what will be delivered):".into());
            }
            rows.push("╌".repeat(width));
            rows.extend(body);
            rows.push("╌".repeat(width));
        }
        for (index, label) in ANSWERS.into_iter().enumerate() {
            let mark = match (index == 1) == self.deliver {
                true => "❯",
                false => " ",
            };
            rows.push(format!(" {mark} {label}"));
        }
        rows
    }
}
