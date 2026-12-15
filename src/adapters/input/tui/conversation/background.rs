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
        self.shell_focus = false;
        if self.footer_shells.is_empty() {
            for entry in transcript.iter_mut().rev() {
                if let Entry::Row(row) = entry {
                    if row.starts_with("✻ Worked for ") && row.ends_with(STILL_RUNNING) {
                        row.truncate(row.len() - STILL_RUNNING.len());
                    }
                }
            }
        }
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
                if self.actions.as_ref().is_some_and(|(actions, _)| {
                    actions
                        .try_lock()
                        .is_ok_and(|mut actions| actions.stop_shell(&id))
                }) {
                    self.panel = None;
                    self.shells_changed(transcript);
                }
            }
        }
    }
}
