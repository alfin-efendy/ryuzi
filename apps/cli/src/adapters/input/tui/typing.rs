//! How long the person who edits the draft is left alone: a question that asks by itself, such as
//! a permission prompt, waits until the last edit is some time ago, and the composer goes on
//! taking the keys (chunk-7efwbsvy.js `holdDialogs` and the draft around it;
//! fixtures/authorization/question-while-typing-120x40.json). What the person opens, such as
//! /help, does not wait.

use super::keys::ONE_GO;
use std::time::{Duration, Instant};

/// How long an edit that leaves text in the draft, or Shift+Tab, holds a question back: as long
/// as keys are typed in one go.
const PAUSE: Duration = ONE_GO;
/// How long an edit that leaves no text in the draft holds a question back, with one that left
/// text just before it: a draft that was sent or emptied.
const EMPTIED: Duration = Duration::from_millis(600);

/// The row above the composer while a question waits.
pub(super) const WAITING: &str = "  Waiting for permission…";

/// The draft as it was last seen, and until when its edits hold a question back.
#[derive(Debug, Default)]
pub(super) struct Typing {
    draft: String,
    until: Option<Instant>,
    /// The time that a test's keys have come to.
    #[cfg(test)]
    pub(super) fixed_now: Option<Instant>,
}

impl Typing {
    /// The draft reads `draft` after a key read at `now`. A key that only moves the cursor changes
    /// nothing, and an edit from one blank draft to another holds nothing back.
    pub(super) fn follow(&mut self, draft: &str, now: Instant) {
        if self.draft == draft {
            return;
        }
        draft.clone_into(&mut self.draft);
        if !draft.trim().is_empty() {
            self.hold(now);
        } else if self.until.is_some_and(|until| now < until) {
            self.until = Some(now + EMPTIED);
        }
    }

    /// A key that is no edit, but after which more come, was read at `now`: Shift+Tab, which goes
    /// through the permission modes.
    pub(super) fn hold(&mut self, now: Instant) {
        self.until = Some(now + PAUSE);
    }

    /// Whether a question waits at `now`.
    pub(super) fn holds(&self, now: Instant) -> bool {
        self.deadline(now).is_some()
    }

    /// When a question waits no longer, if it does at `now`.
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        #[cfg(test)]
        let now = self.fixed_now.unwrap_or(now);
        self.until.filter(|until| now < *until)
    }

    /// The person paused for long enough.
    #[cfg(test)]
    pub(super) fn left_alone(&mut self) {
        self.until = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The times of fixtures/authorization/question-while-typing-120x40.json, without a clock.
    #[test]
    fn an_edit_holds_a_question_until_the_person_pauses() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut typing = Typing::default();
        assert!(!typing.holds(at(0)));
        typing.follow(" ", at(0));
        assert!(!typing.holds(at(0)), "a blank draft");
        typing.follow("a", at(100));
        typing.follow("ab", at(1000));
        // The cursor moved.
        typing.follow("ab", at(2000));
        assert_eq!(typing.deadline(at(2499)), Some(at(2500)));
        assert!(!typing.holds(at(2500)));
        // Sent long after the last edit.
        typing.follow("", at(3000));
        assert!(!typing.holds(at(3000)));
        typing.follow("c", at(4000));
        typing.follow("", at(4200));
        assert_eq!(typing.deadline(at(4200)), Some(at(4800)));
    }
}
