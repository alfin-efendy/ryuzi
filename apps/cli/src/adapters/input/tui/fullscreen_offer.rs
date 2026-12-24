//! The offer of a trial of the fullscreen renderer, in the composer's place
//! (fixtures/terminal/fullscreen-offer-120x40.json).

use super::keys::Key;
use super::option_clicks::Options;

/// What the offer was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// `Yes, try it`: the trial's relaunch.
    Try,
    /// `Not now`, or Esc.
    NotNow,
}

#[derive(Default)]
pub(super) struct Offer {
    /// The second choice, `Not now`, has the focus.
    not_now: bool,
}

impl Offer {
    /// Moves the focus, or answers the offer.
    pub fn key(&mut self, key: Key) -> Option<Answer> {
        match key {
            Key::Up => self.not_now = false,
            Key::Down => self.not_now = true,
            // A digit answers with the option of that number, wherever the focus is
            // (fixtures/terminal/fullscreen-offer-digits-120x40.json).
            Key::Esc | Key::Char('2') => return Some(Answer::NotNow),
            Key::Char('1') => return Some(Answer::Try),
            Key::Enter if self.not_now => return Some(Answer::NotNow),
            Key::Enter => return Some(Answer::Try),
            _ => {}
        }
        None
    }

    /// The cells of the two choices: the rows above the footer and its blank row.
    pub fn options(&self, width: usize) -> Options {
        Options::list(self.rows(width).len() - 4, 2, width, 2)
    }

    pub fn focus_on(&mut self, option: usize) {
        self.not_now = option == 1;
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        let mut rows = vec![
            String::new(),
            "─".repeat(width),
            "  Try the new fullscreen renderer?".into(),
            String::new(),
            "  · Flicker-free output".into(),
            "  · Mouse support: click to move your cursor or expand results".into(),
            "  · Selected text auto-copies to your clipboard".into(),
            String::new(),
        ];
        for (focused, label) in [
            (!self.not_now, "1. Yes, try it"),
            (self.not_now, "2. Not now"),
        ] {
            let mark = if focused { "❯" } else { " " };
            rows.push(format!("  {mark} {label}"));
        }
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".into());
        rows
    }
}
