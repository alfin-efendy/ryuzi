//! Whose a key is while a prompt is open. What was typed before the prompt's first frame is not
//! for the prompt; from that frame on every key is, also while a later frame is drawn. Where an
//! earlier key went past the prompt, no key typed in one go with it approves anything: the focus
//! may not stand where the person put it.

use super::super::keys::{Input, ONE_GO, REPEAT};
use super::*;

/// When a key was read, by the frames of the open prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typed {
    /// Before the prompt was drawn: nobody has seen it.
    Before,
    /// While its first frame was written: the person may have seen it, and the shell cannot tell.
    During,
    After,
}

impl Conversation {
    /// Whether the open panel is a prompt that takes keys only from its first frame on, and
    /// whether a frame has shown it since it opened or came back from under another panel.
    pub(in super::super) fn prompt_shown(&self) -> Option<bool> {
        match self.panel.as_ref()? {
            Panel::Permission(prompt) => Some(prompt.drawn),
            Panel::Collect(dialog) => Some(dialog.drawn),
            Panel::Plan(dialog) => Some(dialog.shown),
            Panel::PeerReview(review) => Some(review.drawn),
            Panel::Rewind(picker) => Some(picker.shown),
            Panel::Status {
                panel, first_frame, ..
            } if panel.tab == Tab::Usage => Some(first_frame.is_some()),
            _ => None,
        }
    }

    /// When a key was read under frame `read`, or under the latest one if that is `None`.
    fn typed(&self, read: Option<u64>) -> Typed {
        let first = match &self.panel {
            Some(Panel::Status { first_frame, .. }) => *first_frame,
            _ => self.prompt_first,
        };
        match (self.prompt_shown(), read, first) {
            (Some(false), ..) => Typed::Before,
            (_, None, _) => Typed::After,
            (_, Some(read), Some(first)) if read >= first => Typed::After,
            // The writer counts a frame before it writes the first one and another after it.
            (_, Some(read), Some(first)) if first.checked_sub(1) == Some(read) => Typed::During,
            _ => Typed::Before,
        }
    }

    /// Whether the open prompt reads a key read under frame `read` by its own bindings.
    pub(in super::super) fn reads_key(&self, read: Option<u64>) -> bool {
        self.typed(read) == Typed::After
    }

    /// Whether `input`, read at `at` under frame `read`, goes on: to the open prompt, or to the
    /// composer, for which the prompt is put back. A question's new page, a review, the rewind
    /// panel and the usage panel have no composer to give a key to and drop it.
    pub fn route_input(&mut self, input: &Input, read: Option<u64>, at: Instant) -> bool {
        let typed = match self.prompt_shown() {
            Some(_) => self.typed(read),
            // What was typed before a consent panel had stood for a moment did not come this far.
            None if self.history_frame().is_some() => Typed::After,
            None => {
                // The composer has the key, but a question waits: what is typed in one go with it,
                // such as the repeats of a held Enter, must not answer that as it opens.
                if input.types() && self.question_pending() {
                    self.key_went_past(at + self.read_late);
                }
                return true;
            }
        };
        let taken = match typed {
            Typed::Before => false,
            Typed::During => input.moves(),
            Typed::After => !self.unseen(input, read),
        };
        let went_past = typed != Typed::After || !taken;
        if input.types() && (went_past || self.in_one_go(at) && !self.approves(input)) {
            self.key_went_past(at + self.read_late);
        }
        if taken {
            return true;
        }
        let deferred = match &self.panel {
            Some(Panel::Collect(dialog)) => !dialog.page_changed,
            Some(Panel::Permission(_)) => true,
            Some(Panel::Plan(_)) => typed != Typed::After,
            _ => false,
        };
        if deferred {
            self.defer_prompt();
        }
        deferred
    }

    /// `input`, read by `at`, did not reach the dialog on the screen.
    pub fn input_went_past(&mut self, input: &Input, at: Instant) {
        if input.types() {
            self.key_went_past(at);
        }
    }

    /// As [`Self::input_went_past`], for a key.
    pub fn key_went_past(&mut self, at: Instant) {
        let until = Some(at + ONE_GO);
        if self.one_go < until {
            self.one_go = until;
            self.held_back = None;
        }
    }

    /// A frame showed the open question for the first time at `now`. What would approve it right
    /// then was typed for the draft (fixtures/authorization/question-while-typing-120x40.json,
    /// release-* and direct-*). The next page of a question answers one that the person sees.
    pub(super) fn question_appeared(&mut self, now: Instant) {
        let asks = match &self.panel {
            Some(Panel::Collect(dialog)) => !dialog.page_changed,
            Some(Panel::Permission(_) | Panel::Plan(_) | Panel::PeerReview(_)) => true,
            _ => false,
        };
        if asks {
            self.one_go = self.one_go.max(Some(self.typing.answered_from(now)));
        }
    }

    /// As after a pause, when no key is typed in one go with the last one.
    #[cfg(test)]
    pub fn typing_paused(&mut self) {
        self.one_go = None;
    }

    /// Opens the question that an early key put back, as if the last edit of the draft were long
    /// ago: what guards it from the keys around its frame holds without that wait too.
    #[cfg(test)]
    pub fn reopen_prompt(&mut self) {
        self.typing.left_alone();
        self.show_waiting_prompt(Instant::now());
    }

    fn in_one_go(&self, at: Instant) -> bool {
        self.one_go.is_some_and(|until| at < until)
    }

    /// Whether the open dialog must not take the answer `input`, read at `at`, because a key
    /// typed in one go with it went past the dialog. The same answer counts after a pause, and a
    /// held key makes none. A digit may belong to a text that is typed on, but not one that is
    /// given again: a person who insists is answered as with Enter. A context typed into the field
    /// of /rewind shows where the focus is, so the Enter after it is not held.
    pub fn holds_back(&mut self, input: &Input, at: Instant) -> bool {
        let filled = matches!(&self.panel, Some(Panel::Rewind(picker)) if picker.filled());
        let held = self.in_one_go(at) && self.approves(input) && !filled;
        if held && (*input == Input::Key(Key::Enter) || self.held_back.as_ref() == Some(input)) {
            self.one_go = self.one_go.max(Some(at + self.read_late + REPEAT));
        } else if held {
            self.key_went_past(at + self.read_late);
            self.held_back = Some(input.clone());
        }
        held
    }

    /// Whether `input` would approve what the open dialog asks, or answer its question.
    fn approves(&self, input: &Input) -> bool {
        let Input::Key(key) = *input else {
            return false;
        };
        match &self.panel {
            Some(Panel::Permission(prompt)) => prompt.approves(key),
            Some(Panel::Plan(dialog)) => dialog.approves(key),
            Some(Panel::Collect(dialog)) => dialog.answers(key),
            Some(Panel::Rewind(picker)) => picker.answers(key),
            Some(Panel::PeerReview(_) | Panel::Status { .. }) => key == Key::Enter,
            Some(Panel::Transfer { confirm, .. } | Panel::Account { confirm, .. }) => {
                *confirm && key == Key::Enter
            }
            Some(Panel::Switch(switch)) => {
                key.folded_digit() == Key::Char('1') || key == Key::Enter && switch.focus == 0
            }
            _ => false,
        }
    }

    /// Whether `input`, read under frame `read`, would answer what this frame did not show as it
    /// is now: a plan scrolled, edited or on a screen too small for one of its lines, or a choice
    /// of /rewind that has just taken the focus.
    fn unseen(&self, input: &Input, read: Option<u64>) -> bool {
        let (drawn, visible) = match &self.panel {
            Some(Panel::Plan(dialog)) => (dialog.drawn, dialog.visible.get()),
            Some(Panel::Rewind(picker)) => (picker.drawn, true),
            _ => return false,
        };
        let seen = drawn.is_some_and(|drawn| read.is_none_or(|read| read >= drawn));
        self.approves(input) && !(seen && visible)
    }
}

impl Prompt {
    /// Whether `key` allows the call, by the focused choice, a choice's number or Shift+Tab.
    fn approves(&self, key: Key) -> bool {
        let choices = self.choices().len();
        let allows = |index: usize| {
            let toggles = (self.workflow.as_ref())
                .is_some_and(|r| r.choice(index) == Some(workflow_review::Choice::Toggle));
            index + 1 < choices && !toggles
        };
        // A field takes a digit as text.
        let field = self.is_rule(self.focus) || self.input(self.focus).is_some();
        match key.folded_digit() {
            Key::Enter => allows(self.focus),
            Key::BackTab => self.file_shortcut(),
            Key::Char(digit @ '1'..='9') if !field && self.call.name != tools::plan::ENTER.name => {
                allows(digit as usize - '1' as usize)
            }
            _ => false,
        }
    }
}
