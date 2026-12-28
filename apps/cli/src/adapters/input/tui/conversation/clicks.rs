//! A click on an option of an open question, permission or plan prompt (R65), or of a command's
//! dialog (R22): an option that is an input takes the focus, and any other is chosen as its number
//! key chooses it (chunk-mj5w9p1s.js `Ba`).

use std::mem::{discriminant, Discriminant};

use super::super::model_picker::{MORE_ABOVE, MORE_BELOW};
use super::panels::switch_rows;
use super::*;

/// A command's dialog with options to click, and which of its screens: each takes no click before
/// it settled.
pub(super) type Dialogue = (Discriminant<Panel>, usize);

impl Conversation {
    /// The dialog of a command that stands in the composer's place with options to click. Ryuzi's
    /// own dialogs, the transfer consent among them, take no click.
    fn command_dialog(&self) -> Option<Dialogue> {
        let panel = self.panel.as_ref()?;
        let screen = match panel {
            Panel::Theme(picker) if picker.on_list() => 0,
            Panel::ModelPicker(picker) if !picker.building() => 0,
            Panel::Switch(Switch {
                reason: SwitchReason::Cache,
                ..
            })
            | Panel::BackgroundExit(_)
            | Panel::WorktreeExit(_)
            | Panel::Offer(_) => 0,
            Panel::AddDir { dialog, .. } => dialog.question()?,
            Panel::Permissions { panel, .. } => panel.question()?,
            Panel::Rewind(picker) if picker.confirming() => 0,
            _ => return None,
        };
        Some((discriminant(panel), screen))
    }

    /// Whether the open dialog has options to click.
    pub fn takes_clicks(&self) -> bool {
        self.command_dialog().is_some()
    }

    /// Starts the settle time of the command's dialog, or of the question about another Provider,
    /// that the frame published at `now` first shows, and of a prompt that this frame shows on
    /// another size of screen.
    pub fn dialog_drawn(&mut self, now: Instant) {
        if self.prompt_shown() == Some(true) {
            self.prompt_appeared.get_or_insert(now);
        }
        let release = self.release_open();
        if release != self.release_shown.map(|(shown, _)| shown) {
            self.release_shown = release.map(|release| (release, now));
        }
        let dialog = self.command_dialog();
        if dialog != self.dialog_shown.map(|(shown, _)| shown) {
            self.dialog_shown = dialog.map(|dialog| (dialog, now));
        }
    }

    /// Ends the settle time of a command's dialog that input closed or turned to another screen:
    /// one opened anew waits for its own frame.
    pub fn forget_dialog(&mut self) {
        if self.dialog_shown.map(|(shown, _)| shown) != self.command_dialog() {
            self.dialog_shown = None;
        }
    }

    /// When the open prompt, or the dialog with options to click, appeared; none before its first
    /// frame. One that waits for a frame of its turned plan or of its moved focus has appeared.
    pub fn appeared(&self) -> Option<Instant> {
        let drawn = match &self.panel {
            Some(Panel::Permission(prompt)) => prompt.drawn,
            Some(Panel::Collect(dialog)) => dialog.drawn,
            Some(Panel::Plan(dialog)) => dialog.shown,
            _ => {
                let dialog = self.command_dialog()?;
                return (self.dialog_shown)
                    .filter(|&(shown, _)| shown == dialog)
                    .map(|(_, at)| at);
            }
        };
        self.prompt_appeared.filter(|_| drawn)
    }

    /// When the open prompt or dialog appeared, if its options take the pointer at `read`: not
    /// before that, nor while they are disabled, as those of the question that trusts a directory
    /// are at first (chunk-5evxgd5d.js `Ts`), nor when the screen shows too little of it to take
    /// a click.
    pub fn takes_pointer(&self, read: Instant) -> Option<Instant> {
        let appeared = self.appeared()?;
        let disabled = match &self.panel {
            Some(Panel::Permissions { panel, .. }) => match panel.settle() {
                (disabled, Clicked::Nothing) => disabled,
                _ => Duration::ZERO,
            },
            _ => Duration::ZERO,
        };
        let cut = self.unread_plan() || self.history_frame() == Some(PromptFrame::Clipped);
        let since = read.checked_duration_since(appeared)?;
        (since >= disabled && !cut).then_some(appeared)
    }

    /// Whether the open plan prompt shows no line of its plan.
    fn unread_plan(&self) -> bool {
        matches!(&self.panel, Some(Panel::Plan(dialog)) if !dialog.visible.get())
    }

    /// Whether the options of the open question take no pointer, "Submit" among them.
    pub fn options_rest(&self) -> bool {
        matches!(&self.panel, Some(Panel::Collect(dialog)) if dialog.on_chat())
    }

    pub fn is_submit(&self, option: usize) -> bool {
        matches!(&self.panel, Some(Panel::Collect(dialog)) if dialog.is_submit(option))
    }

    /// Whether `option` is a permission prompt's choice that Tab made an input.
    pub fn is_input(&self, option: usize) -> bool {
        matches!(&self.panel, Some(Panel::Permission(prompt)) if prompt.input(option).is_some())
    }

    /// The cells of the options of the open panel, as its rows draw them on a screen `width`
    /// columns wide and `height` rows high.
    pub(in super::super) fn options(&self, width: usize, height: usize) -> Options {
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
            Some(Panel::Theme(picker)) => {
                picker.rows_in(width, None, self.theme.syntax(), &mut options);
            }
            Some(Panel::ModelPicker(picker)) => {
                picker.rows_in(width, height, false, &mut options);
            }
            Some(Panel::Switch(switch)) => {
                switch_rows(switch, width, &mut options);
            }
            Some(Panel::AddDir { dialog, .. }) => {
                dialog.rows_in(width, &mut options);
            }
            Some(Panel::Permissions { panel, .. }) => {
                panel.rows_in(width, self.host(), &mut options);
            }
            Some(Panel::BackgroundExit(dialog)) => {
                dialog.rows_in(width, height, &mut options);
            }
            Some(Panel::WorktreeExit(dialog)) => {
                dialog.rows_in(width, &mut options);
            }
            Some(Panel::Offer(offer)) => {
                offer.rows_in(width, &mut options);
            }
            Some(Panel::Rewind(picker)) => {
                picker.rows_in(&self.points, width, &mut options);
            }
            _ => {}
        }
        options
    }

    /// Takes a click read at `read` on the open panel's `cell`, its row counted from the panel's
    /// first; `read` is `None` for a click that brought the window to the front or was read before
    /// the panel's frame. Such a click chooses nothing, nor does one on a prompt or dialog newer
    /// than its settle time, nor one on a plan prompt that shows no line of its plan, which takes
    /// no key either.
    pub(in super::super) fn click_option(
        &mut self,
        cell: (usize, usize),
        (width, height): (usize, usize),
        read: Option<Instant>,
        composer: &mut super::super::Composer,
        transcript: &mut Vec<Entry>,
    ) -> Clicked {
        let prompt = matches!(
            self.panel,
            Some(Panel::Permission(_) | Panel::Collect(_) | Panel::Plan(_))
        );
        if !prompt && !self.takes_clicks() || self.options_rest() {
            return Clicked::Nothing;
        }
        let Some(option) = self.options(width, height).at(cell) else {
            return Clicked::Nothing;
        };
        let (settle, dropped) = match &self.panel {
            Some(Panel::Permissions { panel, .. }) => panel.settle(),
            _ => (SETTLE, Clicked::Stray),
        };
        let settled = read
            .zip(self.appeared())
            .is_some_and(|(read, appeared)| read.saturating_duration_since(appeared) >= settle);
        if self.undrawn_prompt() || !settled || self.unread_plan() {
            return dropped;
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
            // A command's dialog chooses the option it gave the focus, as Enter does.
            Some(Panel::Theme(picker)) => {
                picker.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::ModelPicker(picker)) => {
                if matches!(option, MORE_ABOVE | MORE_BELOW) {
                    picker.page(option, width, height);
                    return Clicked::Taken;
                }
                picker.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::Switch(switch)) => {
                switch.focus = option;
                return Clicked::Enter;
            }
            Some(Panel::AddDir { dialog, .. }) => {
                dialog.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::Permissions { panel, .. }) => {
                panel.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::BackgroundExit(dialog)) => {
                dialog.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::WorktreeExit(dialog)) => {
                dialog.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::Offer(offer)) => {
                offer.focus_on(option);
                return Clicked::Enter;
            }
            Some(Panel::Rewind(picker)) => {
                if picker.click(option) {
                    return Clicked::Enter;
                }
            }
            _ => return Clicked::Nothing,
        }
        Clicked::Taken
    }
}
