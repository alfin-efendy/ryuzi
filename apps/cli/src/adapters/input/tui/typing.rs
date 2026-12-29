//! How long the person who edits the draft is left alone: a question that asks by itself, such as
//! a permission prompt, waits until the last edit is some time ago, and the composer goes on
//! taking the keys (chunk-7efwbsvy.js `holdDialogs` and the draft around it;
//! fixtures/authorization/question-while-typing-120x40.json). What the person opens, such as
//! /help, does not wait.

use super::keys::ONE_GO;
use super::yes_no::WINDOW;
use std::time::{Duration, Instant};

/// How long an edit that leaves text in the draft, or Shift+Tab, holds a question back: as long
/// as keys are typed in one go.
const PAUSE: Duration = ONE_GO;
/// How long an edit that leaves no text in the draft holds a question back, with one that left
/// text just before it: a draft that was sent or emptied.
const EMPTIED: Duration = Duration::from_millis(600);
/// How long a question that waited takes no answer after it opened over a draft with text, whose
/// next key may be on its way (chunk-7efwbsvy.js `Wee`; release-* in the fixture).
const RELEASED: Duration = Duration::from_millis(600);

/// The row above the composer while a question waits.
pub(super) const WAITING: &str = "  Waiting for permission…";

/// The draft as it was last seen, and until when its edits hold a question back.
#[derive(Debug, Default)]
pub(super) struct Typing {
    draft: Vec<char>,
    until: Option<Instant>,
    /// Until when Shift+Tab does, which no edit makes shorter.
    held: Option<Instant>,
    /// Until when a question that waited and that no frame has shown yet takes no answer.
    released: Option<Instant>,
    /// The time that a test's keys have come to.
    #[cfg(test)]
    pub(super) fixed_now: Option<Instant>,
}

impl Typing {
    /// The draft reads `draft` after a key read at `now`. A key that only moves the cursor changes
    /// nothing, and an edit from one blank draft to another holds nothing back.
    pub(super) fn follow(&mut self, draft: &[char], now: Instant) {
        if self.draft == draft {
            return;
        }
        draft.clone_into(&mut self.draft);
        if !self.blank() {
            self.until = Some(now + PAUSE);
        } else if self.until.is_some_and(|until| now < until) {
            self.until = Some(now + EMPTIED);
        }
    }

    /// A key that is no edit, but after which more come, was read at `now`: Shift+Tab, which goes
    /// through the permission modes.
    pub(super) fn hold(&mut self, now: Instant) {
        self.held = Some(now + PAUSE);
    }

    fn blank(&self) -> bool {
        self.draft.iter().all(|c| c.is_whitespace())
    }

    /// A question that waited opens at `now`.
    pub(super) fn release(&mut self, now: Instant) {
        self.released = (!self.blank()).then(|| now + RELEASED);
    }

    /// From when on the question that a frame first showed at `drawn` takes an answer: a key that
    /// comes sooner was typed for the draft.
    pub(super) fn answered_from(&mut self, drawn: Instant) -> Instant {
        let released = self.released.take();
        released.map_or(drawn + WINDOW, |until| until.max(drawn + WINDOW))
    }

    /// Whether a question waits at `now`.
    pub(super) fn holds(&self, now: Instant) -> bool {
        self.deadline(now).is_some()
    }

    /// When a question waits no longer, if it does at `now`.
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        #[cfg(test)]
        let now = self.fixed_now.unwrap_or(now);
        self.until.max(self.held).filter(|until| now < *until)
    }

    /// The person paused for long enough.
    #[cfg(test)]
    pub(super) fn left_alone(&mut self) {
        (self.until, self.held) = (None, None);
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
        typing.follow(&[' '], at(0));
        assert!(!typing.holds(at(0)), "a blank draft");
        typing.follow(&['a'], at(100));
        typing.follow(&['a', 'b'], at(1000));
        // The cursor moved.
        typing.follow(&['a', 'b'], at(2000));
        assert_eq!(typing.deadline(at(2499)), Some(at(2500)));
        assert!(!typing.holds(at(2500)));
        // Sent long after the last edit.
        typing.follow(&[], at(3000));
        assert!(!typing.holds(at(3000)));
        typing.follow(&['c'], at(4000));
        typing.follow(&[], at(4200));
        assert_eq!(typing.deadline(at(4200)), Some(at(4800)));
    }

    /// The draft that is emptied after Shift+Tab does not end what Shift+Tab holds.
    #[test]
    fn an_emptied_draft_leaves_the_wait_of_shift_tab_as_it_is() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut typing = Typing::default();
        typing.follow(&['a'], at(0));
        typing.hold(at(100));
        typing.follow(&[], at(200));
        assert_eq!(typing.deadline(at(200)), Some(at(1600)));
        // The edit's own wait may be the longer one.
        typing.follow(&['b'], at(1000));
        typing.follow(&[], at(1200));
        assert_eq!(typing.deadline(at(1200)), Some(at(1800)));
    }

    /// A frame that comes late shortens no wait for the answer below that of any question.
    #[test]
    fn a_question_that_waited_takes_no_answer_right_away() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut typing = Typing::default();
        assert_eq!(typing.answered_from(at(0)), at(150), "it did not wait");
        typing.follow(&['a'], at(0));
        for (drawn, answered) in [(1510, 2100), (1950, 2100), (1951, 2101)] {
            typing.release(at(1500));
            assert_eq!(typing.answered_from(at(drawn)), at(answered));
        }
        assert_eq!(typing.answered_from(at(5000)), at(5150), "the next one");
        typing.follow(&[' '], at(6000));
        typing.release(at(6600));
        assert_eq!(typing.answered_from(at(6610)), at(6760), "a blank draft");
    }
}
