//! A click on an option of an open question, permission or plan prompt (R65): the option that is
//! an input takes the focus, and any other is chosen as its number key chooses it
//! (chunk-mj5w9p1s.js `Ba`).

use super::*;

impl Conversation {
    /// The cells of the options of the open prompt, as its rows draw them on a screen `width`
    /// columns wide and `height` rows high.
    fn options(&self, width: usize, height: usize) -> Options {
        let mut options = Options::default();
        match &self.panel {
            Some(Panel::Permission(prompt)) => {
                permission_rows_from(prompt, width, height, None, &mut options);
            }
            Some(Panel::Collect(dialog)) => {
                let judged = tools::judged(&self.judgement);
                dialog.rows_in(width, judged.plan_path(), Some(height / 2), &mut options);
            }
            Some(Panel::Plan(dialog)) => options = dialog.layout(width, height).1.options,
            _ => {}
        }
        options
    }

    /// Takes a click read at `read` on the open prompt's `cell`, its row counted from the panel's
    /// first. A click on a prompt newer than [`SETTLE`] chooses nothing, nor does one on a plan
    /// prompt that shows no line of its plan, which takes no key either. Whether an option took it.
    pub(in super::super) fn click_option(
        &mut self,
        cell: (usize, usize),
        (width, height): (usize, usize),
        read: Instant,
        composer: &mut super::super::Composer,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        let Some(option) = self.options(width, height).at(cell) else {
            return false;
        };
        let settled = (self.prompt_appeared)
            .is_some_and(|appeared| read.saturating_duration_since(appeared) >= SETTLE);
        let unread = matches!(&self.panel, Some(Panel::Plan(dialog)) if !dialog.visible.get());
        if self.undrawn_prompt() || !settled || unread {
            return false;
        }
        match &mut self.panel {
            // A choice that is an input, as Tab makes one or as the rule that can be edited is,
            // takes the focus; Enter sends it.
            Some(Panel::Permission(prompt))
                if prompt.input(option).is_some()
                    || prompt.is_rule(option)
                        && matches!(
                            &prompt.question.offer,
                            Offer::Rule(Rule {
                                content: Some(_),
                                ..
                            })
                        ) =>
            {
                prompt.focus_on(option);
                prompt.past = 0;
            }
            Some(Panel::Permission(_)) => self.answer(option),
            Some(Panel::Collect(dialog)) => {
                if dialog.click(option, width, transcript) {
                    composer.pasted_up_to(dialog.numbered());
                    self.panel = None;
                }
            }
            Some(Panel::Plan(dialog)) => {
                let before = tools::judged(&self.judgement).shell_mode();
                if dialog.click(option, (width, height), &self.judgement, transcript) {
                    self.panel = None;
                    let mode = self.mode();
                    if mode != before {
                        self.record_mode(mode, ModeOrigin::Unmarked);
                    }
                }
            }
            _ => {}
        }
        true
    }
}
