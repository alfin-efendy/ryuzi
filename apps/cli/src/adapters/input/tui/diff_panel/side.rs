//! How the shell opens the changes beside the fullscreen transcript, by `/diff` and by themselves,
//! and gives them its keys and the mouse ([`super::beside`]).

use std::cell::OnceCell;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::beside::{self, Drawn, Room, Sidebar};
use super::{reader, Attached, Boxed, Look, Pressed, NO_REPOSITORY};
use crate::adapters::input::debug::{self, Level};
use crate::adapters::input::tui::keys::{Key, Mouse, MouseAction};
use crate::adapters::input::tui::shell::Shell;
use crate::adapters::input::tui::view::{Entry, Frame};
use crate::adapters::output::{git, profile};
#[cfg(test)]
use crate::domain::working_diff::WorkingDiff;

const SHOWN: &str = "Diff panel shown";
const HIDDEN: &str = "Diff panel hidden";
/// How often the changes are read again while a Turn runs: a command changes files before it ends
/// (the `running` case).
const WHILE_RUNNING: Duration = Duration::from_secs(2);

/// The changes beside the transcript, and what the shell knows of them.
#[derive(Debug)]
pub struct Side {
    panel: Option<Sidebar>,
    /// The width its border was dragged to, or that the keys gave it.
    wide: Option<usize>,
    /// The border is held.
    dragged: bool,
    /// They opened by themselves in this Session, or the person opened or closed them: from then
    /// on they do not open by themselves.
    settled: bool,
    /// How many of the transcript's entries were looked through for a changed file.
    looked: usize,
    /// When the Session started.
    since: SystemTime,
    /// The screen's width at its last frame; 0 before the first.
    pub screen: usize,
    /// The cell of the last mouse report, by row and column: the wheel's reports carry none.
    pointer: Option<(usize, usize)>,
    /// Reads and writes whether they were left open.
    kept: fn() -> Option<bool>,
    keep: fn(bool),
}

impl Side {
    /// Those of a Session whose journal is `journal`, which a new one has not yet.
    pub fn new(journal: Option<PathBuf>) -> Self {
        Self {
            panel: None,
            wide: None,
            dragged: false,
            settled: false,
            looked: 0,
            since: started(journal),
            screen: 0,
            pointer: None,
            kept: profile::diff_sidebar_open,
            keep: record,
        }
    }

    /// Another Session, whose journal is `journal`, takes the place of the one before. Open
    /// changes stay open (the `clear` case).
    pub fn renew(&mut self, journal: Option<PathBuf>) {
        self.since = started(journal);
        self.looked = 0;
        match &mut self.panel {
            Some(panel) if panel.shown => panel.renew(self.since),
            panel => {
                *panel = None;
                self.settled = false;
            }
        }
    }

    /// Those of a shell under test, which leaves the global state file alone.
    #[cfg(test)]
    pub fn unkept() -> Self {
        Self {
            kept: || None,
            keep: |_| {},
            ..Self::new(None)
        }
    }

    /// Opens changes that `read` tells, on a screen 120 columns wide.
    #[cfg(test)]
    pub fn open_with(
        &mut self,
        read: impl FnOnce(super::told::Stopped<'_>) -> WorkingDiff + Send + 'static,
    ) {
        let mut panel = Sidebar::new(self.since, read);
        panel.shown = true;
        self.panel = Some(panel);
        self.settled = true;
        self.screen = 120;
    }

    fn shown(&self) -> Option<&Sidebar> {
        self.panel.as_ref().filter(|panel| panel.shown)
    }
}

fn started(journal: Option<PathBuf>) -> SystemTime {
    let written = journal.and_then(|path| path.metadata().ok()?.created().ok());
    written.unwrap_or_else(SystemTime::now)
}

/// The preference is kept as far as the global state file lets itself be written.
fn record(open: bool) {
    let recorded: io::Result<()> = profile::record_diff_sidebar(open);
    if let Err(error) = recorded {
        debug::try_log(Level::Error, &format!("Saving diffSidebarOpen: {error}"));
    }
}

impl Shell<'_> {
    /// How many cells of a screen `width` wide the changes take beside the transcript, whose
    /// detailed view has all of them.
    pub(in crate::adapters::input::tui) fn side_cells(&self, width: usize) -> usize {
        match self.side.shown() {
            Some(_) if self.has_side() && !self.conversation.detailed() => {
                beside::cells(width, self.side.wide)
            }
            _ => 0,
        }
    }

    /// The width of the open panel on a screen `width` wide: a question to the person stands under
    /// the transcript beside the changes, any other panel across the screen (the `over` and
    /// `question` cases).
    pub(in crate::adapters::input::tui) fn panel_width(&self, width: usize) -> usize {
        match self.export.is_none() && self.conversation.asks_beside() {
            true => width - self.side_cells(width),
            false => width,
        }
    }

    /// Whether the renderer has a place beside its transcript.
    fn has_side(&self) -> bool {
        !self.composer.classic && self.reader.is_none()
    }

    /// `/diff` in the fullscreen renderer: what it says.
    pub(super) fn toggle_side(&mut self) -> &'static str {
        if self.side.shown().is_some() {
            self.close_side();
            return HIDDEN;
        }
        let folder = self.folder();
        if !git::in_repository(&folder) {
            return NO_REPOSITORY;
        }
        if self.side.screen < beside::LEAST_SCREEN {
            return beside::TOO_NARROW;
        }
        let mut panel = match self.side.panel.take() {
            Some(panel) => panel,
            None => Sidebar::new(self.side.since, reader(folder)),
        };
        panel.shown = true;
        self.side.panel = Some(panel);
        self.side.settled = true;
        self.selection.clear();
        self.tell_side();
        (self.side.keep)(true);
        SHOWN
    }

    /// Closes the changes for who asked for it.
    fn close_side(&mut self) {
        self.side.panel = None;
        self.side.dragged = false;
        self.side.settled = true;
        self.selection.clear();
        (self.side.keep)(false);
    }

    /// Opens the changes by themselves, once this Session changed a file with a file tool: from 144
    /// columns, or from 110 for who left them open the last time, and never for who left them
    /// closed. They are read first, and are not shown when nothing differs.
    fn open_side(&mut self) {
        if self.side.settled || self.side.screen == 0 || !self.has_side() {
            return;
        }
        if let Some(panel) = &mut self.side.panel {
            match panel.has_changes() {
                Some(true) => {
                    panel.shown = true;
                    self.side.settled = true;
                    self.selection.clear();
                }
                Some(false) => self.side.panel = None,
                None => {}
            }
            return;
        }
        let count = self.transcript.len();
        let looked = std::mem::replace(&mut self.side.looked, count).min(count);
        let mut new = self.transcript[looked..].iter();
        if !new.any(|entry| matches!(entry, Entry::FileChange { .. })) {
            return;
        }
        let least = match (self.side.kept)() {
            Some(true) => beside::LEAST_SCREEN,
            Some(false) => return,
            None => beside::ROOMY_SCREEN,
        };
        let folder = self.folder();
        if self.side.screen >= least && git::in_repository(&folder) {
            self.side.panel = Some(Sidebar::new(self.side.since, reader(folder)));
        }
    }

    /// Tells the changes of a Turn's new entries, and of its start and its end.
    fn tell_side(&mut self) {
        let Some(panel) = &mut self.side.panel else {
            return;
        };
        let running = self.conversation.busy();
        let now = Some((self.transcript.len(), running));
        let before = std::mem::replace(&mut panel.seen, now);
        if before != now {
            let turns = self.changing_turns();
            if let Some(panel) = &mut self.side.panel {
                panel.tell(turns);
                if before.is_some() {
                    panel.changed();
                }
            }
        } else if running && panel.read_before(Instant::now(), WHILE_RUNNING) {
            panel.changed();
        }
    }

    /// Takes what was read of the changes, and opens them by themselves.
    pub(super) fn poll_side(&mut self) {
        self.open_side();
        if self.side.panel.is_none() {
            return;
        }
        self.tell_side();
        let folder = self.folder();
        let conversation = &self.conversation;
        if let Some(panel) = &mut self.side.panel {
            let denials = OnceCell::new();
            let denied = |path: &Path| denials.get_or_init(|| conversation.read_denials())(path);
            panel.poll(denied, reader(folder));
        }
        self.open_side();
    }

    pub(super) fn side_deadline(&self, now: Instant) -> Option<Instant> {
        let panel = self.side.panel.as_ref()?;
        let again = match self.conversation.busy() {
            true => Some(panel.read_again_at(now, WHILE_RUNNING)),
            false => None,
        };
        [panel.deadline(now), again].into_iter().flatten().min()
    }

    fn side_look(&self) -> Look {
        Look {
            colours: self.conversation.colours(),
            plain: self.conversation.plain_code(),
        }
    }

    /// Calls `act` with the changes and their inside on a screen `width` wide, on which they have
    /// `rows` rows.
    fn on_side<T>(
        &mut self,
        width: usize,
        rows: usize,
        act: impl FnOnce(&mut Sidebar, Room<'_>) -> T,
    ) -> Option<T> {
        let cells = self.side_cells(width);
        let look = self.side_look();
        let attached = self.conversation.attached.as_ref();
        let room = Room {
            width: cells.checked_sub(2)?,
            rows,
            attached: attached.map(|attached| attached.path.as_str()),
            look,
        };
        Some(act(self.side.panel.as_mut()?, room))
    }

    /// The changes as `frame` draws them beside its transcript on a screen `width` x `height`.
    pub(in crate::adapters::input::tui) fn side_drawn(
        &self,
        frame: &Frame<'_>,
        width: usize,
        height: usize,
    ) -> Option<Drawn> {
        let panel = self.side.shown()?;
        let attached = self.conversation.attached.as_ref();
        let room = Room {
            width: frame.side.checked_sub(2)?,
            rows: frame.beside_rows(width, height)?,
            attached: attached.map(|attached| attached.path.as_str()),
            look: self.side_look(),
        };
        Some(panel.drawn(room))
    }

    /// What stands above the composer in the place of open changes that the screen has become too
    /// narrow for (the `narrow` case).
    pub(super) fn too_narrow(&self, width: usize) -> Option<Boxed> {
        self.side.shown()?;
        (self.has_side() && width < beside::LEAST_SCREEN).then(|| beside::too_narrow(width))
    }

    /// Whether the changes have the composer's keys: the footer then names none of its own.
    pub(in crate::adapters::input::tui) fn side_focused(&self) -> bool {
        self.side_open() && self.side.shown().is_some_and(|panel| panel.focused)
    }

    /// Whether the changes stand beside the transcript, on the last frame's screen.
    pub(in crate::adapters::input::tui) fn side_open(&self) -> bool {
        self.side_cells(self.side.screen) > 0
    }

    /// The action `action` of the open changes: whether it is one, for them now.
    pub(in crate::adapters::input::tui) fn side_action(&mut self, action: &str) -> bool {
        if !self.side_open() {
            return false;
        }
        let screen = self.side.screen;
        let cells = self.side_cells(screen);
        let Some(panel) = &mut self.side.panel else {
            return false;
        };
        match action {
            "abovePrompt:focus" => panel.focus(!panel.focused),
            "app:cycleDiffBase" => panel.cycle_base(),
            "app:diffFileListUp" => return panel.list_by(-1),
            "app:diffFileListDown" => return panel.list_by(1),
            "pane:grow" => self.side.wide = Some(cells + beside::STEP),
            "pane:shrink" => self.side.wide = Some(cells.saturating_sub(beside::STEP)),
            "pane:close" => self.close_side(),
            _ => return false,
        }
        if matches!(action, "pane:grow" | "pane:shrink") {
            self.side.wide = Some(beside::cells(screen, self.side.wide));
            self.selection.clear();
        }
        true
    }

    /// Ctrl+C takes the mark off what the changes have marked, and does nothing else.
    pub(in crate::adapters::input::tui) fn side_interrupt(&mut self) -> bool {
        let focused = self.side_focused();
        let panel = self.side.panel.as_mut().filter(|_| focused);
        panel.is_some_and(Sidebar::unmark)
    }

    /// Whether the changes took `key`: while they have the keys, and the wheel over them.
    pub(super) fn side_key(&mut self, key: &Key, width: usize, height: usize) -> bool {
        let cells = self.side_cells(width);
        let wheel = matches!(key, Key::WheelUp | Key::WheelDown);
        if cells == 0 || !(wheel || self.side_focused()) {
            return false;
        }
        let (_, frame) = self.frame(None, width, height);
        let Some(rows) = frame.beside_rows(width, height) else {
            return false;
        };
        drop(frame);
        if wheel {
            let over =
                (self.side.pointer).filter(|&(row, column)| row < rows && column >= width - cells);
            let Some((row, _)) = over else {
                return false;
            };
            let up = *key == Key::WheelUp;
            self.on_side(width, rows, |panel, room| panel.wheel(up, row, room));
            return true;
        }
        let pressed = self.on_side(width, rows, |panel, room| panel.key(key, room));
        pressed.is_some_and(|pressed| self.side_pressed(pressed))
    }

    fn side_pressed(&mut self, pressed: Pressed) -> bool {
        match pressed {
            Pressed::Taken => {}
            Pressed::Passed => return false,
            Pressed::Closed => self.close_side(),
            Pressed::Ask(path, attached) => self.attach(&path, attached),
        }
        true
    }

    /// `[ ask ]` of the file at `path`: its diff goes with the next prompt, or no longer does.
    pub(super) fn attach(&mut self, path: &str, attached: Option<Attached>) {
        let waiting = &mut self.conversation.attached;
        *waiting = match waiting.as_ref().is_some_and(|waits| waits.path == path) {
            true => None,
            false => attached,
        };
    }

    /// Whether the mouse report is the changes': on their border, which it drags, or a motion over
    /// them, which marks what is under it.
    pub(in crate::adapters::input::tui) fn side_mouse(
        &mut self,
        frame_rows: Option<usize>,
        mouse: Mouse,
        width: usize,
    ) -> bool {
        self.side.pointer = Some((mouse.row, mouse.column));
        let cells = self.side_cells(width);
        let Some(rows) = frame_rows.filter(|_| cells > 0) else {
            return false;
        };
        let border = width - cells;
        let there = mouse.row < rows && mouse.column >= border;
        match mouse.action {
            MouseAction::Press if there && mouse.column == border => {
                self.side.dragged = true;
                self.selection.clear();
                true
            }
            MouseAction::Drag if self.side.dragged => {
                let wide = Some(width.saturating_sub(mouse.column));
                self.side.wide = Some(beside::cells(width, wide));
                true
            }
            MouseAction::Release if self.side.dragged => {
                self.side.dragged = false;
                true
            }
            MouseAction::Move => {
                let cell = (there && mouse.column > border)
                    .then(|| (mouse.row, mouse.column - border - 1));
                self.on_side(width, rows, |panel, room| panel.point(cell, room));
                there
            }
            _ => false,
        }
    }

    /// Whether the cell (`row`, `column`) is one of the changes' inside.
    pub(in crate::adapters::input::tui) fn in_side(
        &self,
        rows: Option<usize>,
        (row, column): (usize, usize),
        width: usize,
    ) -> bool {
        let cells = self.side_cells(width);
        cells > 0 && column > width - cells && rows.is_some_and(|rows| row < rows)
    }

    /// A click on the changes at (`row`, `column`) of the screen: whether it pressed something.
    pub(in crate::adapters::input::tui) fn click_side(
        &mut self,
        rows: usize,
        (row, column): (usize, usize),
        width: usize,
    ) -> bool {
        let from = width - self.side_cells(width) + 1;
        let Some(column) = column.checked_sub(from) else {
            return false;
        };
        let pressed = self.on_side(width, rows, |panel, room| panel.click(row, column, room));
        pressed.is_some_and(|pressed| self.side_pressed(pressed))
    }
}
