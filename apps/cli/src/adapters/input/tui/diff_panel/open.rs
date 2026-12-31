//! How the shell opens the panel of `/diff`, tells it what changed and asks it for its rows.

use std::time::Instant;

use super::{reader, Boxed, Look, Panel, Pressed, Turn, NO_REPOSITORY};
use crate::adapters::input::tui::keys::Key;
use crate::adapters::input::tui::shell::Shell;
use crate::adapters::input::tui::view::{Entry, Frame};
use crate::adapters::output::git;

/// What `/diff` says when it closes the panel.
const DISMISSED: &str = "Diff dialog dismissed";

impl Shell<'_> {
    /// `/diff`, typed as `line`: opens the panel or closes the open one, which in the fullscreen
    /// renderer stands beside the transcript.
    pub(in crate::adapters::input::tui) fn toggle_diff(&mut self, line: String) {
        // What is read from now on is judged by these rules.
        self.judge_diffs();
        let folder = self.folder();
        let said = if !self.composer.classic && self.reader.is_none() {
            self.toggle_side()
        } else if self.diff.take().is_some() {
            DISMISSED
        } else if !git::in_repository(&folder) {
            NO_REPOSITORY
        } else {
            let denied = self.conversation.read_denials();
            let mut panel = Panel::new(reader(folder, None, denied));
            panel.tell(self.changing_turns());
            self.diff = Some(panel);
            self.tell_diff();
            return;
        };
        let result = vec![said.to_owned()];
        self.say_diff(Entry::Submitted { line, result });
    }

    /// The Turns of the conversation that changed files with a file tool.
    pub(super) fn changing_turns(&self) -> Vec<Turn> {
        let mut turns = Vec::new();
        let points = self.conversation.prompt_points();
        for (at, point) in points.iter().enumerate() {
            let end = points
                .get(at + 1)
                .map_or(self.transcript.len(), |next| next.transcript);
            let entries = self.transcript.get(point.transcript..end);
            let changed = entries.unwrap_or_default().iter();
            let changed = changed.filter_map(|entry| match entry {
                Entry::FileChange { path, edited, .. } => Some((path.as_str(), &**edited)),
                _ => None,
            });
            turns.extend(
                Turn::new(point.index + 1, &point.line, changed).map(|mut turn| {
                    turn.hide(|path| self.hides(path));
                    turn
                }),
            );
        }
        turns
    }

    /// Tells the open panel of a Turn's new entries, and of its start and its end.
    fn tell_diff(&mut self) {
        let now = self.at_work();
        let Some(panel) = &mut self.diff else {
            return;
        };
        let before = std::mem::replace(&mut panel.seen, now);
        if before.is_some() && before != now {
            let turns = self.changing_turns();
            if let Some(panel) = &mut self.diff {
                panel.changed();
                panel.tell(turns);
            }
        }
    }

    /// Takes the changes the panel waits for.
    pub(in crate::adapters::input::tui) fn poll_diff(&mut self) {
        self.judge_diffs();
        self.poll_side();
        if self.diff.is_none() {
            return;
        }
        self.tell_diff();
        let folder = self.folder();
        if let Some(panel) = &mut self.diff {
            panel.poll();
            if panel.due() {
                panel.read(reader(folder, None, self.conversation.read_denials()));
            }
        }
    }

    pub(in crate::adapters::input::tui) fn diff_deadline(&self, now: Instant) -> Option<Instant> {
        let panel = self.diff.as_ref().and_then(|panel| panel.deadline(now));
        [panel, self.side_deadline(now)].into_iter().flatten().min()
    }

    /// Whether the open panel took `key`. It stands above the composer, so what has the keys
    /// before the composer, and a list or a search of the composer, has them before it too.
    pub(in crate::adapters::input::tui) fn diff_key(
        &mut self,
        key: &Key,
        width: usize,
        height: usize,
    ) -> bool {
        let composer = &self.composer;
        let empty = composer.draft().is_empty() && !composer.shell_mode();
        if self.export.is_some()
            || self.conversation.modal()
            || self.conversation.detailed()
            || composer.shortcuts
            || composer.list_open()
            || composer.searching()
        {
            return false;
        }
        if self.side_key(key, width, height) {
            return true;
        }
        let Some(panel) = &mut self.diff else {
            return false;
        };
        // Without the keys the panel is closed after a Turn is stopped and vim's insert mode left.
        let sooner = self.conversation.busy() || self.composer.vim_editing();
        if *key == Key::Esc && sooner && !panel.has_the_keys() {
            return false;
        }
        match panel.key(key, empty, (width, height)) {
            Pressed::Taken => {}
            Pressed::Passed => return false,
            Pressed::Closed => self.diff = None,
            Pressed::Ask(path, attached) => self.attach(&path, attached),
        }
        true
    }

    /// The open panel above the composer of `frame`, as high as the screen has room for.
    pub(in crate::adapters::input::tui) fn diff_rows(
        &self,
        frame: &Frame<'_>,
        width: usize,
        height: usize,
    ) -> Option<Boxed> {
        let narrow = self.too_narrow(width);
        if narrow.is_none() && self.diff.is_none() {
            return None;
        }
        let most = frame.free_above(width, height)?;
        if let Some(narrow) = narrow {
            return (narrow.rows.len() <= most).then_some(narrow);
        }
        let panel = self.diff.as_ref()?;
        let attached = self.conversation.attached.as_ref();
        let look = Look {
            colours: frame.colours,
            plain: frame.plain_code,
        };
        let attached = attached.map(|attached| attached.path.as_str());
        let boxed = panel.boxed((width, height), most, attached, look);
        (!boxed.rows.is_empty()).then_some(boxed)
    }
}
