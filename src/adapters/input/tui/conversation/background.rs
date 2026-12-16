use super::super::{background_panel, Input};
use super::*;

impl Conversation {
    // A Turn holds the Actions lock across Provider requests. Never wait on it from input.
    fn shells(&self) -> Option<Vec<tools::RunningShell>> {
        let (actions, _) = self.actions.as_ref()?;
        let actions = actions.try_lock().ok()?;
        // two-shells-120x40.json opens A from the second row after starting A then B.
        Some(actions.shells().rev().cloned().collect())
    }

    pub(super) fn snapshot_shells(&mut self) {
        if let Some(shells) = self.shells() {
            self.footer_shells = shells;
        }
    }

    pub(super) fn shells_changed(&mut self, transcript: &mut [Entry]) {
        self.snapshot_shells();
        shells_left(&self.footer_shells, &mut self.shell_focus, transcript);
    }

    pub(in super::super) fn ask_background_exit(&mut self) -> bool {
        if self.turn_running() || self.modal() {
            return false;
        }
        self.snapshot_shells();
        if self.footer_shells.is_empty() {
            return false;
        }
        self.panel = Some(Panel::BackgroundExit(Default::default()));
        true
    }

    pub(in super::super) fn exit_confirmed(&self) -> bool {
        matches!(&self.panel, Some(Panel::BackgroundExit(dialog)) if dialog.confirmed)
    }

    pub(in super::super) fn background_input(
        &mut self,
        input: &Input,
        empty: bool,
        now: Instant,
    ) -> bool {
        let focused = std::mem::take(&mut self.shell_focus);
        if self.modal() || !empty || self.mode() != Mode::Default {
            return false;
        }
        match input {
            Input::Key(Key::Down) => {
                self.shell_focus = self.background_count().unwrap_or(self.footer_shells.len()) > 0;
                self.shell_focus
            }
            Input::Key(Key::Enter) if focused => {
                let shells = self.shells().unwrap_or_else(|| self.footer_shells.clone());
                if shells.is_empty() {
                    return false;
                }
                self.panel = Some(Panel::Background(background_panel::Panel::open(shells)));
                self.refresh_background(now);
                true
            }
            Input::Key(Key::Esc) if focused => true,
            _ => false,
        }
    }

    pub(super) fn refresh_background(&mut self, now: Instant) {
        let Some(Panel::Background(panel)) = &mut self.panel else {
            return;
        };
        let Some(id) = panel.refresh(now) else {
            return;
        };
        let lines = self.actions.as_ref().and_then(|(actions, _)| {
            actions
                .try_lock()
                .ok()?
                .shell_output(id, background_panel::OUTPUT_ROWS)
        });
        if let Some(lines) = lines {
            panel.output(lines);
        }
    }

    pub(super) fn background_key(&mut self, key: Key, transcript: &mut [Entry]) {
        let Some(Panel::Background(panel)) = &mut self.panel else {
            return;
        };
        match panel.key(key) {
            background_panel::Action::Stay => self.refresh_background(Instant::now()),
            background_panel::Action::Close => self.panel = None,
            background_panel::Action::Stop(id) => {
                let left = self.actions.as_ref().and_then(|(actions, _)| {
                    let mut actions = actions.try_lock().ok()?;
                    let ended = actions.stop_shell(&id);
                    ended.then(|| actions.shells().cloned().collect())
                });
                if let Some(left) = left {
                    stopped(
                        &mut self.panel,
                        &mut self.footer_shells,
                        &mut self.shell_focus,
                        left,
                        transcript,
                    );
                }
            }
        }
    }
}

/// A background command was stopped, by the user in the background panel or by the Model's
/// TaskStop during a Turn: the background panel closes, the footer counts the commands `left`,
/// as the Actions list them, and with none left the completion rows lose their tail. A Turn
/// holds the Actions, so the stop's own list stands for them.
pub(super) fn stopped(
    panel: &mut Option<Panel>,
    footer: &mut Vec<tools::RunningShell>,
    focus: &mut bool,
    left: Vec<tools::RunningShell>,
    transcript: &mut [Entry],
) {
    if matches!(panel, Some(Panel::Background(_))) {
        *panel = None;
    }
    // two-shells-120x40.json opens A from the second row after starting A then B.
    *footer = left.into_iter().rev().collect();
    shells_left(footer, focus, transcript);
}

/// The footer's shells changed to `left`: its focus goes, and with none left the completion
/// rows lose their tail.
fn shells_left(left: &[tools::RunningShell], focus: &mut bool, transcript: &mut [Entry]) {
    *focus = false;
    if left.is_empty() {
        for entry in transcript.iter_mut().rev() {
            if let Entry::Row(row) = entry {
                if row.starts_with("✻ Worked for ") && row.ends_with(STILL_RUNNING) {
                    row.truncate(row.len() - STILL_RUNNING.len());
                }
            }
        }
    }
}
