//! The panel of `/diff` (F08 R44): the uncommitted changes of the repository and the files each
//! Turn changed, a list of files and one file's lines, with the keys that move between them
//! (tests/fixtures/terminal/diff-panel-120x40.json). It stands above the composer, which keeps the
//! keys it does not take.
//!
//! [`Panel::rows`] draws it for any width without a frame, [`Panel::boxed`] puts a frame around as
//! many of those rows as fit. Neither asks git: the changes are read on a thread of their own and
//! told to the panel when they are there.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use super::conversation::{gutter, DIFF_INDENT};
use super::highlight::edit::cut_hunks;
use super::keys::Key;
use super::markdown::Mark;
use super::theme::{edit_marks, Colours, Span};
use super::view::cut_path;
use super::{printable, wrap};
use crate::application::hooks::escape;
use crate::domain::patch::{Hunk, Kind};
use crate::domain::working_diff::{cut, unified, Body, ChangedFile, Edited, Placed, WorkingDiff};
use told::{Source, Stopped, Told};

/// How many files the list shows at a time, and how many rows above the chosen one stay in it.
const SHOWN: usize = 5;
const ABOVE: usize = 2;
/// How much of a Turn's prompt its title shows.
const PREVIEW: usize = 30;
/// The cells a file's name leaves to what stands at the row's end, and the least it has.
const NAME_MARGIN: usize = 23;
const NAME_LEAST: usize = 20;
/// The rows of the screen the panel leaves to everything else, and the most characters of a diff
/// that a prompt takes along.
const LEFT_FREE: usize = 13;
const MOST_ATTACHED: usize = 32_000;
const LOADING: &str = "Loading diff…";
const EMPTY: &str = "No changes yet";
const MANY: &str = "Too many files to display details";
const UNREAD: &str = "The changes could not be read; run /diff again to retry";
const LIST_KEYS: &str = "↑/↓ to select · Enter to view · Esc to close";
const DETAIL_KEYS: &str = "↑/↓ to scroll · Esc to back";
const CUT: &str = "… diff truncated (exceeded 400 line limit)";
const CLOSE: &str = "✕";

pub const NO_REPOSITORY: &str =
    "The diff panel shows git changes — the current directory isn't in a git repository";

/// A Turn that changed files with a file tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// Its prompt's place among the Session's prompts, from 1, and the prompt.
    pub number: usize,
    pub prompt: String,
    pub files: Vec<ChangedFile>,
    /// How many more files a Read rule hides.
    pub hidden: usize,
    /// Where each of its files is, which the path a tool was given does not say once the Session
    /// went to another folder.
    places: Vec<PathBuf>,
}

impl Turn {
    /// The Turn with the prompt `prompt`, whose changes are `changed`: the path of each and what
    /// it changed. The changes of one file stand together. None when there are none.
    pub fn new<'a>(
        number: usize,
        prompt: &str,
        changed: impl Iterator<Item = (&'a str, &'a Edited)>,
    ) -> Option<Turn> {
        let mut files: Vec<(&str, Edited)> = Vec::new();
        let mut places: Vec<PathBuf> = Vec::new();
        for (path, edited) in changed {
            let place = edited.file.clone().unwrap_or_else(|| path.into());
            let known = places.iter().position(|known| *known == place);
            match known.map(|at| &mut files[at]) {
                Some((_, held)) => {
                    held.added += edited.added;
                    held.removed += edited.removed;
                    held.hunks.extend(edited.hunks.iter().cloned());
                    held.cut |= edited.cut;
                }
                None => {
                    files.push((path, edited.clone()));
                    places.push(place);
                }
            }
        }
        let files: Vec<ChangedFile> = files
            .into_iter()
            .map(|(path, edited)| {
                let (hunks, more) = cut(edited.hunks);
                let cut = more || edited.cut;
                let body = match hunks.is_empty() {
                    true => Body::Empty,
                    false => Body::Lines { hunks, cut },
                };
                ChangedFile {
                    path: path.to_owned(),
                    before: None,
                    added: edited.added,
                    removed: edited.removed,
                    body,
                    modified: None,
                }
            })
            .collect();
        (!files.is_empty()).then(|| Turn {
            number,
            prompt: prompt.to_owned(),
            files,
            hidden: 0,
            places,
        })
    }

    /// Takes the files out that `denied` says a Read rule hides, by where they are.
    fn hide(&mut self, denied: impl Fn(&Path) -> bool) {
        let all = self.files.len();
        let places = std::mem::take(&mut self.places);
        let files = std::mem::take(&mut self.files).into_iter().zip(places);
        (self.files, self.places) = files.filter(|(_, place)| !denied(place)).unzip();
        self.hidden = all - self.files.len();
    }

    fn title(&self) -> String {
        let prompt = self.prompt.split_whitespace().collect::<Vec<_>>().join(" ");
        let shown = match prompt.chars().count() > PREVIEW {
            true => prompt.chars().take(PREVIEW - 1).chain(['…']).collect(),
            false => prompt,
        };
        format!("Turn {} \"{shown}\"", self.number)
    }
}

/// A file's diff that goes with the next prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Attached {
    pub path: String,
    /// Where the file is, and was before it was renamed.
    pub files: Vec<PathBuf>,
    /// What the Model reads of it, before the prompt.
    pub text: String,
}

impl Attached {
    /// The diff of `file` under `root`, or None when it is too long for a prompt.
    fn new(file: &ChangedFile, root: &Path, hunks: &[Placed], cut: bool) -> Option<Self> {
        let path = &file.path;
        let diff = unified(hunks, MOST_ATTACHED)?;
        let part = if cut {
            ", as far as the panel shows it"
        } else {
            ""
        };
        // Neither the file's name nor its lines can end the reminder.
        let told = escape(&format!(
            "The person attached the uncommitted diff of {path} to this prompt{part}:\n{diff}"
        ));
        let text = format!("<system-reminder>\n{told}</system-reminder>\n");
        Some(Self {
            path: path.to_owned(),
            files: file.places(root).collect(),
            text,
        })
    }

    /// The row under the composer while it waits for the prompt.
    pub fn row(&self) -> String {
        let name = printable::line(self.path.clone());
        format!("  ⚠ {name} rides your next prompt (press asked ✓ to drop it)")
    }
}

/// What a key did.
#[derive(Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The panel took it.
    Taken,
    /// It is the composer's.
    Passed,
    Closed,
    /// `[ ask ]`: attach this diff to the next prompt, or drop it when it is attached; None for
    /// one too long to attach.
    Ask(String, Option<Attached>),
}

/// What of the panel has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Close,
    Source,
    File(usize),
    Ask,
}

/// A row of the panel without its frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    left: String,
    /// What follows `left` at once, and what ends the row.
    note: String,
    right: String,
    /// The cells of what has the focus.
    pub inverse: Option<(usize, usize)>,
    /// The cells of a diff's row in their colours.
    pub styles: Vec<(usize, usize, ratatui::style::Style)>,
}

impl Row {
    fn new(text: impl Into<String>) -> Self {
        Self {
            left: text.into(),
            ..Self::default()
        }
    }

    /// The row's text in `width` cells.
    pub fn text(&self, width: usize) -> String {
        let used = wrap::cells(&self.left) + wrap::cells(&self.note) + wrap::cells(&self.right);
        let gap = " ".repeat(width.saturating_sub(used));
        format!("{}{}{gap}{}", self.left, self.note, self.right)
    }
}

/// The panel in its frame: its rows, the cells that have the focus and those with colours, by row
/// and column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Boxed {
    pub rows: Vec<String>,
    pub inverse: Option<(usize, usize, usize)>,
    pub styles: Vec<Span>,
    /// What the screen-reader mode reads in the place of the rows.
    pub read: Vec<String>,
}

/// How far the work has come that changes files: how many entries the transcript has, whether a
/// Turn runs, and how often `/rewind` put files back, which leaves no entry.
pub type Seen = (usize, bool, usize);

/// How a diff's lines are coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub colours: Colours,
    pub plain: bool,
}

/// What the rows of the open file's lines were laid out for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drawn {
    times: usize,
    source: Source,
    chosen: usize,
    width: usize,
    look: Option<Look>,
}

#[derive(Debug)]
pub struct Panel {
    told: Told,
    /// How often other files were told, and the rows of the open file's lines as they were last
    /// laid out: that takes the highlighter some time, and a key and a frame both ask for them.
    times: usize,
    drawn: RefCell<Option<(Drawn, Vec<Row>)>>,
    source: Source,
    /// Whether one file's lines are shown in the place of the list.
    detail: bool,
    /// The chosen file of the list.
    chosen: usize,
    focus: Option<Focus>,
    /// Whether the panel has the keys; the composer has them once something is typed.
    focused: bool,
    /// The marked option of the open list of sources.
    open: Option<usize>,
    /// How many rows are scrolled past.
    scroll: usize,
    /// What of the conversation it was last told.
    pub seen: Option<Seen>,
}

impl Panel {
    /// The panel, which starts to read the changes with `read`, called on a thread of its own.
    pub fn new(read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) -> Self {
        Self {
            told: Told::new(read),
            times: 0,
            drawn: RefCell::default(),
            source: Source::Current,
            detail: false,
            chosen: 0,
            focus: None,
            focused: true,
            open: None,
            scroll: 0,
            seen: None,
        }
    }

    /// Files may have changed: they are read again.
    pub fn changed(&mut self) {
        self.told.changed();
    }

    /// Takes what was read.
    pub fn poll(&mut self) {
        if let Some(diff) = self.told.arrived() {
            let first = self.told.read.is_none();
            let file = self.file().filter(|_| !self.told.is_elsewhere(&diff));
            let path = file.map(|file| file.path.clone());
            self.told.read = Some(diff);
            self.keep(path, first);
        }
    }

    /// Whether the changes are to be read again now, with [`Self::read`].
    pub fn due(&self) -> bool {
        self.told.due()
    }

    pub fn read(&mut self, read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) {
        self.told.start(read);
    }

    /// The Read rules are others, or the Session has `moved` to another folder: `denied` says which
    /// files they hide now.
    pub fn judge(&mut self, moved: bool, denied: impl Fn(&Path) -> bool) {
        let path = self.file().map(|file| file.path.clone());
        self.told.judge(moved, denied);
        self.keep(path, false);
    }

    /// When the shell must look again.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.told.deadline(now)
    }

    /// Whether the panel has the keys.
    pub fn has_the_keys(&self) -> bool {
        self.focused
    }

    /// The Turns that changed files, the oldest first.
    pub fn tell(&mut self, turns: Vec<Turn>) {
        let path = self.file().map(|file| file.path.clone());
        if !self.told.tell(turns, &mut self.open) {
            return;
        }
        let known = self.source == Source::Current || self.told.turn(self.source).is_some();
        if !known {
            self.source = Source::Current;
        }
        self.keep(path, false);
    }

    /// Keeps the file at `path` chosen after the files changed; `first`, when there were none yet,
    /// puts the focus on the first.
    fn keep(&mut self, path: Option<String>, first: bool) {
        self.times += 1;
        let count = self.files().len();
        let found = path.and_then(|path| self.files().iter().position(|file| file.path == path));
        if self.detail && found.is_none() {
            self.detail = false;
            self.scroll = 0;
        }
        self.chosen = found.unwrap_or(self.chosen.min(count.saturating_sub(1)));
        self.focus = match self.focus {
            None if first && count > 0 => Some(Focus::File(0)),
            Some(Focus::File(_)) => (count > 0).then_some(Focus::File(self.chosen)),
            Some(Focus::Ask) if !self.detail => (count > 0).then_some(Focus::File(self.chosen)),
            Some(Focus::Source) if self.told.turns.is_empty() => None,
            focus => focus,
        };
    }

    fn turn(&self) -> Option<&Turn> {
        self.told.turn(self.source)
    }

    fn files(&self) -> &[ChangedFile] {
        self.told.files(self.source)
    }

    fn file(&self) -> Option<&ChangedFile> {
        self.files().get(self.chosen)
    }

    /// Whether the open file's diff can go with a prompt: only lines that are not committed.
    fn askable(&self) -> bool {
        let lines = |file: &ChangedFile| matches!(file.body, Body::Lines { .. });
        self.detail && self.source == Source::Current && self.file().is_some_and(lines)
    }

    /// What Tab walks through.
    fn ring(&self) -> Vec<Focus> {
        let mut ring = vec![Focus::Close];
        ring.extend((!self.told.turns.is_empty()).then_some(Focus::Source));
        match self.detail {
            true => ring.extend(self.askable().then_some(Focus::Ask)),
            false => ring.extend((0..self.files().len()).map(Focus::File)),
        }
        ring
    }

    /// The key `key`, with the composer's draft `empty` or not and the panel drawn on a screen
    /// `size` cells wide and high.
    pub fn key(&mut self, key: &Key, empty: bool, size: (usize, usize)) -> Pressed {
        if !empty || !self.focused {
            self.focused &= empty;
            return match key {
                Key::Esc if empty => self.back(),
                _ => Pressed::Passed,
            };
        }
        let (content, height) = self.measured(size);
        let most = content.saturating_sub(height);
        let scrolls = self.detail && most > 0 && self.open.is_none();
        match key {
            Key::Esc => return self.back(),
            Key::Enter => return self.enter(size),
            Key::Tab => self.walk(1, true),
            Key::BackTab => self.walk(-1, true),
            Key::Up if scrolls => self.scroll = self.scroll.min(most).saturating_sub(1),
            Key::Down if scrolls => self.scroll = (self.scroll + 1).min(most),
            Key::PageUp if scrolls => self.scroll = self.scroll.min(most).saturating_sub(height),
            Key::PageDown if scrolls => self.scroll = (self.scroll + height).min(most),
            Key::Home if scrolls => self.scroll = 0,
            Key::End if scrolls => self.scroll = most,
            Key::Up => self.step(-1),
            Key::Down => self.step(1),
            Key::Left | Key::Right if self.focus == Some(Focus::Source) => {}
            Key::Char(_) | Key::Newline => {
                self.focused = false;
                return Pressed::Passed;
            }
            _ => return Pressed::Passed,
        }
        Pressed::Taken
    }

    fn back(&mut self) -> Pressed {
        if !self.detail {
            return Pressed::Closed;
        }
        self.detail = false;
        self.scroll = 0;
        self.open = None;
        self.focus = Some(Focus::File(self.chosen));
        Pressed::Taken
    }

    fn enter(&mut self, size: (usize, usize)) -> Pressed {
        match (self.focus, self.open) {
            (Some(Focus::Close), _) => return self.back(),
            (Some(Focus::Source), Some(option)) => {
                self.source = self.told.options()[option];
                self.detail = false;
                self.chosen = 0;
                self.scroll = 0;
                self.open = None;
            }
            (Some(Focus::Source), None) => self.unfold(),
            (Some(Focus::File(at)), _) => {
                let rows = self.laid(size.0.saturating_sub(4), None, None);
                let row = rows.iter().position(|row| row.inverse.is_some());
                self.focus = self
                    .ring()
                    .iter()
                    .position(|f| *f == Focus::File(at))
                    .and_then(|place| {
                        // What stands there in the file's own view takes the focus.
                        self.detail = true;
                        self.ring().get(place).copied()
                    });
                // The reference scrolls to where the pressed row was, which then no longer is
                // there: the last of many files opens a row further down when it has few rows
                // (`diff-odd`, a23 and a28; `last-file`).
                let (content, height) = self.measured(size);
                let below = row.map_or(0, |row| (row + 1).saturating_sub(height));
                self.scroll = below.min(content.saturating_sub(height));
            }
            (Some(Focus::Ask), _) => {
                return (self.file()).map_or(Pressed::Taken, |file| self.told.ask(file));
            }
            (None, _) => {}
        }
        Pressed::Taken
    }

    /// Opens the list of sources with its mark on the shown one.
    fn unfold(&mut self) {
        self.open = Some(self.told.place(self.source));
    }

    /// Up and Down: through the open list of sources, or through what Tab walks but `✕`.
    fn step(&mut self, by: isize) {
        match (self.focus, self.open) {
            (Some(Focus::Source), Some(open)) => {
                let count = self.told.options().len() as isize;
                self.open = Some((open as isize + by).rem_euclid(count) as usize);
            }
            (Some(Focus::Source), None) => self.unfold(),
            _ => self.walk(by, false),
        }
    }

    fn walk(&mut self, by: isize, whole: bool) {
        let mut ring = self.ring();
        if !whole {
            ring.remove(0);
        }
        if ring.is_empty() {
            return;
        }
        let count = ring.len() as isize;
        let at = ring.iter().position(|focus| Some(*focus) == self.focus);
        let to = match at {
            // Without a source to go to, Up and Down stop at the ends.
            Some(at) if !whole && self.told.turns.is_empty() => {
                (at as isize + by).clamp(0, count - 1)
            }
            Some(at) => (at as isize + by).rem_euclid(count),
            None if by > 0 => 0,
            None => count - 1,
        };
        let focus = ring[to as usize];
        self.focus = Some(focus);
        self.open = None;
        match focus {
            Focus::Source => self.unfold(),
            Focus::File(at) => self.chosen = at,
            Focus::Close | Focus::Ask => {}
        }
    }

    /// How many rows the panel has, and how many of them it shows on a screen of `size`.
    fn measured(&self, size: (usize, usize)) -> (usize, usize) {
        let width = size.0.saturating_sub(4);
        let count = self.laid(width, None, None).len();
        let most = size.1.saturating_sub(LEFT_FREE).max(1);
        (count, count.min(self.planned()).min(most))
    }

    /// The height the panel is given for what it shows. An open list of sources gets no room of
    /// its own, and the two rows under an untracked file's name are counted as one: the last rows
    /// are then left out, as recorded.
    fn planned(&self) -> usize {
        if self.loading() {
            return 6;
        }
        let shown = match self.detail {
            true => {
                2 + self.file().map_or(1, |file| {
                    let lines = |hunk: &Hunk| 1 + hunk.lines.len();
                    match &file.body {
                        Body::Lines { hunks, cut } => {
                            let rows: usize = hunks.iter().map(|placed| lines(&placed.hunk)).sum();
                            rows + usize::from(self.goes_on(*cut))
                        }
                        _ => 1,
                    }
                })
            }
            false => match self.files().len() {
                0 => 1,
                count if count > SHOWN => SHOWN + 2,
                count => count,
            },
        };
        let counted = usize::from(self.counted().is_some());
        let hidden = usize::from(self.shows_hidden());
        5 + counted + usize::from(!self.told.turns.is_empty()) + shown + hidden
    }

    fn loading(&self) -> bool {
        self.told.read.is_none() && self.source == Source::Current
    }

    fn shows_hidden(&self) -> bool {
        self.told.hidden(self.source) > 0 && !self.detail
    }

    /// Whether a blank row follows the open file's lines.
    fn goes_on(&self, cut: bool) -> bool {
        let file = self.file();
        !cut && self.source == Source::Current
            && file.is_some_and(|file| goes_on(self.files(), file))
    }

    /// The files and lines the shown source changes.
    fn counted(&self) -> Option<(usize, usize, usize)> {
        self.told.counted(self.source)
    }

    fn title(&self) -> String {
        match (self.turn(), &self.told.read) {
            (Some(turn), _) => turn.title(),
            (None, Some(WorkingDiff::Read(changes))) if !changes.committed => {
                "Staged and new files (no commits yet)".into()
            }
            _ => "Uncommitted changes (git diff HEAD)".into(),
        }
    }

    /// The panel's rows in `width` cells, without a frame and in their whole height; `attached` is
    /// the file whose diff waits for the next prompt.
    pub fn rows(&self, width: usize, attached: Option<&str>, look: Look) -> Vec<Row> {
        self.laid(width, attached, Some(look))
    }

    fn laid(&self, width: usize, attached: Option<&str>, look: Option<Look>) -> Vec<Row> {
        let blank = Row::default;
        if self.loading() {
            let start = width.saturating_sub(wrap::cells(LOADING)) / 2;
            let loading = Row::new(format!("{}{LOADING}", " ".repeat(start)));
            return vec![blank(), blank(), blank(), loading, blank(), blank()];
        }
        let title = printable::line(self.title());
        let mut rows = vec![Row::new(super::view::cut(&title, width)), blank()];
        if let Some((files, added, removed)) = self.counted() {
            let noun = if files == 1 { "file" } else { "files" };
            let counts = signed_counts(added, removed);
            let gap = if counts.is_empty() { "" } else { " " };
            rows.push(Row::new(format!("{files} {noun} changed{gap}{counts}")));
        }
        self.sources(&mut rows);
        rows.push(blank());
        match (self.detail, self.file()) {
            (true, Some(file)) => {
                self.file_rows(file, width, attached, look, &mut rows);
                rows.extend([blank(), Row::new(DETAIL_KEYS)]);
            }
            _ => {
                self.listed(width, &mut rows);
                rows.extend([blank(), Row::new(LIST_KEYS)]);
            }
        }
        rows
    }

    /// The row that names the source, once a Turn changed files, and the open list under it.
    fn sources(&self, rows: &mut Vec<Row>) {
        if self.told.turns.is_empty() {
            return;
        }
        let name = |source: Source| match source {
            Source::Current => "Current".to_owned(),
            Source::Turn(number) => format!("T{number}"),
        };
        const LABEL: &str = "source: ";
        let shown = name(self.source);
        let arrow = if self.open.is_some() { '▴' } else { '▾' };
        let mut row = Row::new(format!("{LABEL}{shown} {arrow}"));
        if self.has(Focus::Source) && self.open.is_none() {
            row.inverse = Some((LABEL.len(), LABEL.len() + shown.len()));
        }
        rows.push(row);
        for (at, option) in self.told.options().into_iter().enumerate() {
            let Some(open) = self.open else { break };
            let mut row = Row::new(format!("  {}", name(option)));
            if at == open && self.focused {
                row.inverse = Some((0, row.left.len()));
            }
            rows.push(row);
        }
    }

    fn has(&self, focus: Focus) -> bool {
        self.focused && self.focus == Some(focus)
    }

    /// The list of files, or what stands in its place.
    fn listed(&self, width: usize, rows: &mut Vec<Row>) {
        let files = self.files();
        if files.is_empty() {
            let hidden = self.told.hidden(self.source);
            let changed = self.counted().is_some_and(|(files, ..)| files > hidden);
            let message = match &self.told.read {
                Some(WorkingDiff::Unavailable(_)) if self.turn().is_none() => UNREAD,
                _ if changed => MANY,
                _ => EMPTY,
            };
            if !self.shows_hidden() || changed {
                rows.push(Row::new(message));
            }
        }
        let windowed = files.len() > SHOWN;
        let start = match windowed {
            true => self.chosen.saturating_sub(ABOVE).min(files.len() - SHOWN),
            false => 0,
        };
        let more = |arrow: char, count: usize| {
            let noun = if count == 1 { "file" } else { "files" };
            match count {
                0 => Row::default(),
                count => Row::new(format!(" {arrow} {count} more {noun}")),
            }
        };
        rows.extend(windowed.then(|| more('↑', start)));
        for (at, file) in files.iter().enumerate().skip(start).take(SHOWN) {
            let mark = if at == self.chosen { '❯' } else { ' ' };
            let room = width.saturating_sub(NAME_MARGIN).max(NAME_LEAST);
            let left = format!("{mark} {}", cut_path(&shown_name(file), room, 0));
            let cells = wrap::cells(&left);
            rows.push(Row {
                left,
                right: match file.body {
                    Body::Untracked => "untracked".into(),
                    Body::Binary => "Binary file".into(),
                    _ => signed_counts(file.added, file.removed),
                },
                inverse: self.has(Focus::File(at)).then_some((0, cells)),
                ..Row::default()
            });
        }
        let below = files.len().saturating_sub(start + SHOWN);
        rows.extend(windowed.then(|| more('↓', below)));
        if self.shows_hidden() {
            let hidden = self.told.hidden(self.source);
            let noun = if hidden == 1 { "file is" } else { "files are" };
            rows.push(Row::new(format!("  {hidden} {noun} hidden by a Read rule")));
        }
    }

    /// The name of the open file and its lines, or why it has none.
    fn file_rows(
        &self,
        file: &ChangedFile,
        width: usize,
        attached: Option<&str>,
        look: Option<Look>,
        rows: &mut Vec<Row>,
    ) {
        let ask = (self.askable()).then(|| attached == Some(file.path.as_str()));
        let mut name = name_row(file, width, ask);
        if !self.has(Focus::Ask) {
            name.inverse = None;
        }
        rows.push(name);
        rows.push(Row::new("─".repeat(width)));
        let Body::Lines { hunks, cut } = &file.body else {
            return rows.extend(why_no_lines(file, width));
        };
        let drawn = Drawn {
            times: self.times,
            source: self.source,
            chosen: self.chosen,
            width,
            look,
        };
        // Without a look only their number counts.
        let serves = |of: &Drawn| {
            let look = look.or(of.look);
            Drawn { look, ..drawn } == *of
        };
        let mut held = self.drawn.borrow_mut();
        let laid = match held.take_if(|(of, _)| serves(of)) {
            Some(held) => held,
            None => {
                let more = self.goes_on(*cut);
                (drawn, lines(file, hunks, *cut, more, width, look))
            }
        };
        rows.extend(laid.1.iter().cloned());
        *held = Some(laid);
    }

    /// The panel in its frame on a screen of `size`, of at most `most` rows with the frame.
    pub fn boxed(
        &self,
        size: (usize, usize),
        most: usize,
        attached: Option<&str>,
        look: Look,
    ) -> Boxed {
        let width = size.0.saturating_sub(4);
        let rows = self.rows(width, attached, look);
        let height = self.measured(size).1.min(most.saturating_sub(2));
        if width < NAME_LEAST || height == 0 {
            return Boxed::default();
        }
        let mut scroll = self.scroll.min(rows.len() - height);
        // The marked source is never below the panel's last row.
        if let Some(marked) = rows.iter().position(|row| row.inverse.is_some()) {
            if self.open.is_some() {
                scroll = scroll.max((marked + 1).saturating_sub(height));
            }
        }
        let rule = "─".repeat(width);
        let mut boxed = Boxed {
            rows: vec![format!("╭{rule}{CLOSE}─╮")],
            inverse: self.has(Focus::Close).then_some((0, width + 1, width + 2)),
            styles: Vec::new(),
            read: self.read_out(&rows),
        };
        for (at, row) in rows.iter().skip(scroll).take(height).enumerate() {
            boxed.rows.push(format!("│ {} │", row.text(width)));
            if let Some((from, to)) = row.inverse {
                boxed.inverse = Some((at + 1, from + 2, to + 2));
            }
            let styles = row.styles.iter();
            (boxed.styles)
                .extend(styles.map(|&(from, to, style)| (at + 1, from + 2, to + 2, style)));
        }
        boxed.rows.push(format!("╰──{rule}╯"));
        boxed
    }

    /// `rows` one under another without blank ones, as the screen-reader mode reads them.
    fn read_out(&self, rows: &[Row]) -> Vec<String> {
        let mut read: Vec<String> = rows
            .iter()
            .map(|row| {
                let words = [&row.left, &row.note, &row.right];
                let words: Vec<&str> = (words.into_iter())
                    .map(String::as_str)
                    .filter(|word| !word.is_empty())
                    .collect();
                words.join(" ")
            })
            .filter(|row| !row.trim().is_empty())
            .collect();
        read.push(CLOSE.into());
        read
    }
}

/// The row that names `file` over its lines; with `ask`, whether its diff waits for the next
/// prompt, that row's end attaches the diff or drops it.
fn name_row(file: &ChangedFile, width: usize, ask: Option<bool>) -> Row {
    let note = match &file.body {
        Body::Untracked => " (untracked)",
        Body::Lines { cut: true, .. } => " (truncated)",
        _ => "",
    };
    let right = match ask {
        None => "",
        Some(false) => "[ ask ]",
        Some(true) => "[ asked ✓ ]",
    };
    let cells = wrap::cells(right);
    let room = width.saturating_sub(note.len() + cells + usize::from(cells > 0));
    Row {
        left: cut_path(&shown_name(file), room, 0),
        note: note.into(),
        right: right.into(),
        inverse: (cells > 0).then_some((width.saturating_sub(cells), width)),
        ..Row::default()
    }
}

/// Why `file` shows no lines.
fn why_no_lines(file: &ChangedFile, width: usize) -> Vec<Row> {
    let said = match &file.body {
        Body::Lines { .. } => Vec::new(),
        Body::Untracked => {
            let plain = |c: char| c.is_ascii_alphanumeric() || "._/@+-".contains(c);
            let stage = match file.path.chars().all(plain) {
                true => format!("Run `git add :/{}` to see line counts.", file.path),
                // A name the shell would read in another way is not put in a command.
                false => "Stage it with git add to see line counts.".into(),
            };
            vec!["New file not yet staged.".into(), stage]
        }
        Body::Binary => vec!["Binary file - cannot display diff".into()],
        Body::Large => vec!["Large file - diff exceeds 1 MB limit".into()],
        Body::Empty => vec!["No diff content".into()],
        Body::Unavailable => vec!["Diff unavailable".into()],
    };
    let wrapped = said.iter().flat_map(|text| wrap::words(text, width.max(1)));
    wrapped.map(Row::new).collect()
}

/// Whether a blank row follows the lines of `file` among `files`: the reference ends every diff but
/// the last of its text files with one (the `diff-odd` and `keys-detail` cases).
fn goes_on(files: &[ChangedFile], file: &ChangedFile) -> bool {
    let text = |file: &&ChangedFile| {
        matches!(
            file.body,
            Body::Lines { .. } | Body::Large | Body::Unavailable
        )
    };
    let last = files.iter().rfind(text);
    last.is_some_and(|last| last.path != file.path)
}

/// The lines of `hunks`, numbered as a unified diff counts them: a removed line in the old
/// text, any other in the new one. With `more` a blank row follows the last ([`goes_on`]).
fn lines(
    file: &ChangedFile,
    hunks: &[Placed],
    cut: bool,
    more: bool,
    width: usize,
    look: Option<Look>,
) -> Vec<Row> {
    let texts = cut_hunks(&hunks.iter().map(|p| p.hunk.clone()).collect::<Vec<_>>());
    let mut drawn: Vec<String> = Vec::new();
    // The rows that start a hunk, which nothing parts from the one before.
    let mut starts = Vec::new();
    for (at, (placed, hunk)) in hunks.iter().zip(&texts).enumerate() {
        starts.push(drawn.len());
        let (mut old, mut new) = (hunk.old_start, placed.new_start);
        let mut numbered = Vec::new();
        for line in &hunk.lines {
            let (number, sign) = match line.kind {
                Kind::Removed => (&mut old, '-'),
                Kind::Added => (&mut new, '+'),
                Kind::Context => {
                    old += 1;
                    (&mut new, ' ')
                }
            };
            numbered.push((*number, sign, line.text.as_str()));
            *number += 1;
        }
        if at + 1 == hunks.len() && more {
            numbered.push((new, ' ', ""));
        }
        let digits = numbered.iter().map(|(number, ..)| number.to_string().len());
        let digits = digits.max().unwrap_or(1);
        let room = width.saturating_sub(digits + 3).max(1);
        for (number, sign, text) in numbered {
            let mut text = printable::tabbed(text).into_owned();
            printable::visible(&mut text);
            for (piece, text) in wrap::hard(&text, room).iter().enumerate() {
                let gutter = gutter((piece == 0).then_some(number), digits);
                drawn.push(format!("{gutter}{sign}{text}"));
            }
        }
    }
    // The transcript's rows of the same file, whose colours these take.
    let marks = look.map(|look| {
        let indent = " ".repeat(DIFF_INDENT);
        let head = format!(
            "  ⎿ \u{a0}Updated {} +1",
            printable::line(file.path.clone())
        );
        let mut told = vec![head];
        let mut places = Vec::new();
        for (at, row) in drawn.iter().enumerate() {
            if at > 0 && starts.contains(&at) {
                told.push(format!("{indent}..."));
            }
            places.push(told.len());
            told.push(format!("{indent}{row}"));
        }
        let marks = edit_marks(&told, look.colours, look.plain, width + DIFF_INDENT);
        places
            .into_iter()
            .map(|at| marks[at].clone())
            .collect::<Vec<_>>()
    });
    let mut rows = Vec::new();
    for (at, row) in drawn.into_iter().enumerate() {
        let marks = marks.iter().filter_map(|marks| marks.get(at)).flatten();
        let style = |(from, to, mark): &(usize, usize, Mark)| match mark {
            Mark::Edit(style) => Some((
                from.saturating_sub(DIFF_INDENT),
                to.saturating_sub(DIFF_INDENT),
                *style,
            )),
            _ => None,
        };
        rows.push(Row {
            left: row,
            styles: marks.filter_map(style).collect(),
            ..Row::default()
        });
    }
    if cut {
        rows.push(Row::new(CUT));
    }
    rows
}

/// Where the changes of the repository around `folder` are read, without the files that `denied`
/// says a Read rule hides. Of more files than are listed, those written after `since` come first.
pub fn reader(
    folder: PathBuf,
    since: Option<SystemTime>,
    denied: impl Fn(&Path) -> bool + Send + 'static,
) -> impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static {
    move |stopped| crate::adapters::output::git::working_diff(&folder, since, &denied, stopped)
}

/// `+2 -1`, without what is zero.
fn signed_counts(added: usize, removed: usize) -> String {
    let counts = [('+', added), ('-', removed)].into_iter();
    let counts = counts.filter(|(_, count)| *count > 0);
    let counts: Vec<String> = counts
        .map(|(sign, count)| format!("{sign}{count}"))
        .collect();
    counts.join(" ")
}

/// `file` as the rows name it.
fn shown_name(file: &ChangedFile) -> String {
    printable::line(match &file.before {
        Some(before) => format!("{before} => {}", file.path),
        None => file.path.clone(),
    })
}

pub mod beside;
mod open;
pub mod side;
mod told;

#[cfg(test)]
mod tests;
