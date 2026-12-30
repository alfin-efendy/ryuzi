//! The changes beside the fullscreen transcript (F02 R74): a column at the screen's right with the
//! files this Session changed and all of their lines, one under another
//! (tests/fixtures/terminal/diff-sidebar-120x40.json). The boxed panel shows one file at a time
//! instead; what both show alike is in [`super`] and [`super::told`].
//!
//! The composer keeps the keys until a click or Ctrl+X Tab gives them to the column.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::super::keys::Key;
use super::super::{printable, view, wrap};
use super::told::{Source, Stopped, Told};
use super::{
    cut_path, goes_on, lines, name_row, shown_name, signed_counts, why_no_lines, Body, Boxed,
    ChangedFile, Look, Pressed, Row, Seen, Turn, CLOSE, LOADING,
};
use crate::domain::working_diff::{Changes, WorkingDiff, MOST_CHANGED};

/// The least columns of a screen with room for both, and the columns from which the changes open
/// by themselves for who never opened or closed them.
pub const LEAST_SCREEN: usize = 110;
pub const ROOMY_SCREEN: usize = 144;
/// The column's width: 45 hundredths of the screen up to 90 cells, and 70 cells stay the
/// transcript's. Made wider by hand it may leave the transcript 60.
const SHARE: usize = 45;
const WIDEST: usize = 90;
const TRANSCRIPT: usize = 70;
const TRANSCRIPT_LEAST: usize = 60;
const NARROWEST: usize = 24;
/// The cells a key makes it wider or narrower by.
pub const STEP: usize = 4;
/// How many files the list shows at a time, and how many diffs from before the Session are shown.
const LISTED: usize = 8;
const MOST_EARLIER: usize = 20;
/// The cells a listed file's path leaves to its counts, and the least it has.
const PATH_MARGIN: usize = 12;
const PATH_LEAST: usize = 8;
/// The rows an arrow moves, and the files of the list and the rows of the lines that a notch of the
/// wheel moves (`w-list` and `w-body` of the `long-keys` case).
const ARROW: isize = 3;
const NOTCH: isize = 3;
const NOTCH_ROWS: isize = 9;

const LABEL: &str = "source: ";
const CLOSE_HINT: &str = "/diff to close";
const HIDDEN_TESTS: &str =
    "Tests and generated files are hidden · click \"show\" above to view them";

/// What the panel says on a screen that has become too narrow for it, and `/diff` on such a one.
pub const TOO_NARROW: &str = "Resize your terminal to at least 110 columns to show the diff panel";

/// Which uncommitted changes the column is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Base {
    /// Those made since the Session started.
    #[default]
    Session,
    /// All of them.
    Uncommitted,
}

impl Base {
    fn next(self) -> Self {
        match self {
            Base::Session => Base::Uncommitted,
            Base::Uncommitted => Base::Session,
        }
    }
}

/// What can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Source,
    /// One of the open list of sources.
    Option(usize),
    Base,
    Up,
    /// A listed file, by its place in the list.
    File(usize),
    Down,
    Tests,
    /// `[ ask ]` of a listed file, or of one from before the Session, by its place after them.
    Ask(usize),
    Earlier,
    Close,
}

/// The column's inside: its cells, its rows with the one of `✕`, and how lines are coloured.
#[derive(Debug)]
pub struct Room {
    pub width: usize,
    pub rows: usize,
    /// The file whose diff waits for the next prompt.
    pub attached: Option<String>,
    pub look: Look,
    /// Something covers the composer, where `/diff` would be typed.
    pub covered: bool,
}

/// A row and what can be pressed in it, by its cells.
#[derive(Debug, Clone, Default)]
struct Line {
    row: Row,
    spots: Vec<(usize, usize, Spot)>,
}

impl From<Row> for Line {
    fn from(row: Row) -> Self {
        let spots = Vec::new();
        Self { row, spots }
    }
}

impl Line {
    fn said(text: impl Into<String>) -> Self {
        Row::new(text).into()
    }

    /// The row `text`, all of which presses `spot`.
    fn pressed(text: String, spot: Spot) -> Self {
        let spots = vec![(0, wrap::cells(&text), spot)];
        let row = Row::new(text);
        Self { row, spots }
    }
}

/// The rows under the one of `✕`: those that stay, and those that scroll under them.
#[derive(Debug, Default)]
struct Laid {
    head: Vec<Line>,
    /// Which of the head's rows are the list's.
    list: std::ops::Range<usize>,
    body: Vec<Part>,
    /// How many rows the body has, how many of them are shown, and where each listed file starts
    /// among them.
    long: usize,
    shown: usize,
    starts: Vec<usize>,
}

/// A row of the body, or the lines of a file, by its place among the [`Kept`] ones.
#[derive(Debug)]
enum Part {
    Row(Line),
    Lines(usize, usize),
}

impl Laid {
    fn most(&self) -> usize {
        self.long.saturating_sub(self.shown)
    }

    fn push(&mut self, line: Line) {
        self.body.push(Part::Row(line));
        self.long += 1;
    }
}

/// The column as it is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawn {
    rows: Vec<String>,
    /// The cells with a style, by row and column.
    styles: Vec<super::Span>,
    border: Style,
}

impl Drawn {
    /// Puts the first `rows` of it into `buf`, whose cells from `column` on are the column's.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, column: usize, rows: usize) {
        let left = area.x + column as u16;
        let inside = usize::from(area.width).saturating_sub(column + 1);
        for y in 0..rows.min(usize::from(area.height)) {
            let at = area.y + y as u16;
            for x in left..area.right() {
                buf[(x, at)].reset();
            }
            buf.set_string(left, at, "│", self.border);
            if let Some(row) = self.rows.get(y) {
                buf.set_stringn(left + 1, at, row, inside, Style::default());
            }
        }
        for &(row, from, to, style) in self.styles.iter().filter(|cells| cells.0 < rows) {
            for x in from..to.min(inside) {
                let at = (left + 1 + x as u16, area.y + row as u16);
                if let Some(cell) = buf.cell_mut(at) {
                    cell.set_style(style);
                }
            }
        }
    }
}

/// How many cells the column takes of a screen `width` cells wide, its border included; `wide` is
/// the width it was given by hand. None on a screen without room for it.
pub fn cells(width: usize, wide: Option<usize>) -> usize {
    if width < LEAST_SCREEN {
        return 0;
    }
    let share = width * SHARE / 100;
    match wide {
        Some(wide) => wide.clamp(NARROWEST, share.min(width - TRANSCRIPT_LEAST)),
        None => share.min(WIDEST).min(width - TRANSCRIPT),
    }
}

/// The box above the composer that says so.
pub fn too_narrow(width: usize) -> Boxed {
    let inside = width.saturating_sub(4);
    let said = view::cut(TOO_NARROW, inside);
    let gap = " ".repeat(inside.saturating_sub(wrap::cells(&said)));
    Boxed {
        rows: vec![
            format!("╭{}{CLOSE}─╮", "─".repeat(width.saturating_sub(4))),
            format!("│ {said}{gap} │"),
            format!("╰{}╯", "─".repeat(width.saturating_sub(2))),
        ],
        ..Boxed::default()
    }
}

/// The uncommitted files from before the Session: those no Read rule hides, with their lines, how
/// many of them are not listed, and how many files a rule hides.
#[derive(Debug, Clone, Copy, Default)]
struct Early {
    files: usize,
    added: usize,
    removed: usize,
    unlisted: usize,
    denied: usize,
}

/// The files of `changes` that are known by name.
fn all_of(changes: &Changes) -> impl Iterator<Item = &ChangedFile> + Clone {
    let files = changes.listed.iter().chain(&changes.unlisted);
    files.chain(&changes.denied)
}

/// `file` in a list of files: its path and its counts.
fn file_row(file: &ChangedFile, width: usize) -> Row {
    let room = width.saturating_sub(PATH_MARGIN).max(PATH_LEAST);
    Row {
        left: cut_path(&shown_name(file), room, 0),
        right: signed_counts(file.added, file.removed),
        ..Row::default()
    }
}

fn source_name(source: Source) -> String {
    match source {
        Source::Current => "Current".to_owned(),
        Source::Turn(number) => format!("T{number}"),
    }
}

#[derive(Debug)]
pub struct Sidebar {
    told: Told,
    /// Whether it is shown, or only waits to see whether there is something to show.
    pub shown: bool,
    pub base: Base,
    /// When the Session started, and the files that differed when the changes of the repository with
    /// this root were first read, where that named all of them. A file last written before the
    /// Session is not the Session's, unless it differs only since then.
    since: SystemTime,
    first: Option<(PathBuf, Option<HashSet<String>>)>,
    /// Counted once for the changes that were read, the base and the Session: there can be thousands.
    early: Early,
    source: Source,
    /// The marked option of the open list of sources.
    open: Option<usize>,
    /// Whether the tests and the files from before the Session are shown.
    tests: bool,
    earlier: bool,
    /// Whether it has the keys, and what of it they press.
    pub focused: bool,
    spot: Option<Spot>,
    /// How many rows of the body, and files of the list, are scrolled past.
    scroll: usize,
    passed: usize,
    /// What of it is under the pointer.
    hover: Option<Spot>,
    /// The lines of each file as they were last laid out.
    lines: RefCell<Kept>,
    times: usize,
    /// What of the conversation it was last told.
    pub seen: Option<Seen>,
}

/// The lines of files, and what they were laid out for.
#[derive(Debug, Default)]
struct Kept {
    of: Option<(usize, Source, usize, Look)>,
    files: Vec<Lines>,
}

/// The lines of the file at this place among those of the source: without colours, which says how
/// many rows they take, and with them once one is shown, since the highlighter takes some time.
#[derive(Debug)]
struct Lines {
    file: usize,
    plain: Vec<Row>,
    coloured: Option<Vec<Row>>,
}

/// The files of a source, parted.
#[derive(Debug, Default)]
struct Parted<'a> {
    listed: Vec<&'a ChangedFile>,
    /// How many tests and generated files there are, and those from before the Session.
    tests: usize,
    earlier: Vec<&'a ChangedFile>,
}

impl<'a> Parted<'a> {
    /// The file that `spot` is about.
    fn file(&self, spot: Spot) -> Option<&'a ChangedFile> {
        match spot {
            Spot::File(at) => self.listed.get(at).copied(),
            Spot::Ask(at) => self.listed.iter().chain(&self.earlier).nth(at).copied(),
            _ => None,
        }
    }

    /// Where `spot` went, which was about the file at `path`.
    fn moved(&self, spot: Spot, path: &str) -> Option<Spot> {
        let at = |files: &[&ChangedFile]| files.iter().position(|file| file.path == path);
        let listed = at(&self.listed);
        match spot {
            Spot::File(_) => listed.map(Spot::File),
            Spot::Ask(_) => {
                let earlier = || Some(self.listed.len() + at(&self.earlier)?);
                listed.or_else(earlier).map(Spot::Ask)
            }
            spot => Some(spot),
        }
    }
}

impl Sidebar {
    /// The column of a Session that started at `since`, which starts to read the changes with
    /// `read`, called on a thread of its own.
    pub fn new(
        since: SystemTime,
        read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static,
    ) -> Self {
        Self {
            told: Told::new(read),
            shown: false,
            base: Base::Session,
            since,
            first: None,
            early: Early::default(),
            source: Source::Current,
            open: None,
            tests: false,
            earlier: false,
            focused: false,
            spot: None,
            scroll: 0,
            passed: 0,
            hover: None,
            lines: RefCell::default(),
            times: 0,
            seen: None,
        }
    }

    /// Files may have changed: they are read again.
    pub fn changed(&mut self) {
        self.told.changed();
    }

    /// Takes what was read.
    pub fn poll(&mut self) {
        let Some(diff) = self.told.arrived() else {
            return;
        };
        if self.told.is_elsewhere(&diff) {
            for mark in [&mut self.spot, &mut self.hover] {
                mark.take_if(|spot| matches!(spot, Spot::File(_) | Spot::Ask(_)));
            }
        }
        if let WorkingDiff::Read(changes) = &diff {
            // The Session went to a worktree, or came back from one.
            self.first.take_if(|(root, _)| *root != changes.root);
            self.first.get_or_insert_with(|| {
                let files = all_of(changes);
                let whole = files.clone().count() == changes.files;
                let names = whole.then(|| files.map(|file| file.path.clone()).collect());
                (changes.root.clone(), names)
            });
        }
        if self.told.read.as_ref() != Some(&diff) {
            self.relist(|panel| {
                panel.told.read = Some(diff);
                panel.count_early();
            });
            self.times += 1;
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
        self.relist(|panel| {
            panel.told.judge(moved, denied);
            panel.count_early();
        });
        self.times += 1;
    }

    /// Calls `act`, which can change what is listed. A mark on a file goes with it, and goes when the
    /// file does: Enter is never about another one.
    fn relist(&mut self, act: impl FnOnce(&mut Self)) {
        let parted = self.parted();
        let marks = [self.spot, self.hover].map(|spot| {
            let path = parted.file(spot?).map(|file| file.path.clone());
            Some((spot?, path))
        });
        act(self);
        let parted = self.parted();
        [self.spot, self.hover] = marks.map(|mark| match mark? {
            (spot, Some(path)) => parted.moved(spot, &path),
            (Spot::File(_) | Spot::Ask(_), None) => None,
            (spot, None) => Some(spot),
        });
    }

    /// `/clear` put another Session in the place of the one before: what differs now is from
    /// before it.
    pub fn renew(&mut self, since: SystemTime) {
        self.since = since;
        self.first = None;
        self.source = Source::Current;
        self.focus(false);
        self.scroll = 0;
        self.passed = 0;
        self.count_early();
        self.told.changed();
    }

    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.told.deadline(now)
    }

    /// Whether the changes were read, and hold a file that this Session changed.
    pub fn has_changes(&self) -> Option<bool> {
        self.told.read.as_ref()?;
        let (files, ..) = self.told.counted(Source::Current).unwrap_or_default();
        Some(files > self.early.files + self.early.denied)
    }

    /// The Turns that changed files, the oldest first.
    pub fn tell(&mut self, turns: Vec<Turn>) {
        self.relist(|panel| {
            if !panel.told.tell(turns, &mut panel.open) {
                return;
            }
            panel.times += 1;
            if panel.told.turns.is_empty() {
                panel.open = None;
            }
            if panel.source != Source::Current && panel.told.turn(panel.source).is_none() {
                panel.source = Source::Current;
                panel.scroll = 0;
            }
        });
    }

    /// Whether `file` was changed before the Session and not since.
    fn is_early(&self, file: &ChangedFile) -> bool {
        let first = self.first.as_ref().and_then(|(_, first)| first.as_ref());
        self.base == Base::Session
            && file.modified.is_some_and(|at| at < self.since)
            && first.is_none_or(|first| first.contains(&file.path))
    }

    fn count_early(&mut self) {
        self.early = self.told.changes().map_or_else(Early::default, |changes| {
            let early = |file: &&ChangedFile| self.is_early(file);
            let mut counted = Early {
                unlisted: changes.unlisted.iter().filter(early).count(),
                denied: changes.denied.iter().filter(early).count(),
                ..Early::default()
            };
            let files = changes.listed.iter().chain(&changes.unlisted);
            for file in files.filter(early) {
                counted.files += 1;
                counted.added += file.added;
                counted.removed += file.removed;
            }
            counted
        });
    }

    fn parted(&self) -> Parted<'_> {
        let files = self.told.files(self.source).iter();
        if self.source != Source::Current {
            let listed = files.collect();
            return Parted {
                listed,
                ..Parted::default()
            };
        }
        let (earlier, now): (Vec<_>, Vec<_>) = files.partition(|file| self.is_early(file));
        let (tests, other): (Vec<_>, Vec<_>) = now
            .iter()
            .copied()
            .partition(|file| noise::is_noise(&file.path));
        Parted {
            tests: tests.len(),
            listed: if self.tests { now } else { other },
            earlier,
        }
    }

    /// The files and lines of the shown source, without those from before the Session.
    fn counted(&self) -> Option<(usize, usize, usize)> {
        let (mut files, mut added, mut removed) = self.told.counted(self.source)?;
        if self.source == Source::Current {
            files = files.saturating_sub(self.early.files + self.early.denied);
            added = added.saturating_sub(self.early.added);
            removed = removed.saturating_sub(self.early.removed);
        }
        Some((files, added, removed))
    }

    /// Why no file is listed: what stands in the middle of the column.
    fn message(&self, parted: &Parted<'_>) -> &'static [&'static str] {
        const DENIED: &[&str] = &[
            "Only read-denied files changed",
            "Read-denied files are hidden in this panel",
        ];
        if !parted.listed.is_empty() {
            return &[];
        }
        if self.source != Source::Current {
            return DENIED;
        }
        let changes = match &self.told.read {
            None => return &[LOADING],
            Some(WorkingDiff::Read(changes)) => changes,
            Some(WorkingDiff::Merging(_) | WorkingDiff::Unavailable(_)) => {
                return &[
                    "Diff unavailable",
                    "Couldn't read the git diff — it will retry on the next change",
                ];
            }
        };
        let (files, ..) = self.counted().unwrap_or_default();
        if files == 0 {
            return match (changes.committed, self.base) {
                (false, _) => &[
                    "No commits yet",
                    "Nothing to diff against until the repo's first commit",
                ],
                (true, Base::Session) => &["No changes this session"],
                (true, Base::Uncommitted) => &["No uncommitted changes"],
            };
        }
        if changes.files > MOST_CHANGED {
            return &[
                "Too many changed files to show diff",
                "Per-file diff is skipped above 500 files",
            ];
        }
        match (self.hidden() > 0, parted.tests > 0) {
            (true, true) => &[
                "Only hidden files changed",
                "Read-denied, test, and generated files are hidden in this panel",
            ],
            (true, false) => DENIED,
            _ => &["Only tests and generated files changed", HIDDEN_TESTS],
        }
    }

    /// How many files of the shown source a Read rule hides, those from before the Session left
    /// out.
    fn hidden(&self) -> usize {
        let early = match self.source {
            Source::Current => self.early.denied,
            Source::Turn(_) => 0,
        };
        self.told.hidden(self.source) - early
    }

    /// The row with the counts and the source; how to close the column, while the composer has the
    /// keys.
    fn first_row(&self, room: &Room) -> Line {
        let width = room.width;
        let counted = self.counted().filter(|(files, ..)| *files > 0);
        let left = counted.map_or_else(String::new, |(files, added, removed)| {
            let noun = if files == 1 { "file" } else { "files" };
            let counts = signed_counts(added, removed);
            let gap = if counts.is_empty() { "" } else { " " };
            format!("{files} {noun} changed{gap}{counts}")
        });
        let source = match self.told.turns.is_empty() {
            true => String::new(),
            false => format!("{LABEL}{} ▾", source_name(self.source)),
        };
        let cells = wrap::cells(&source);
        let used = wrap::cells(&left) + cells;
        let hint = CLOSE_HINT.len() + 4;
        let typing = !self.focused && !room.covered;
        let hint = match typing && used + hint <= width {
            true => format!("  {CLOSE_HINT}  "),
            false => String::new(),
        };
        let mut line = Line::said(view::cut(&left, width.saturating_sub(cells)));
        line.row.right = format!("{hint}{source}");
        if cells > 0 {
            // The mark covers the source's name alone.
            let from = width.saturating_sub(cells) + LABEL.len();
            line.spots
                .push((from, width.saturating_sub(2), Spot::Source));
        }
        // It shows nothing, as in the reference, and stands between the source and the files.
        line.spots.push((width, width, Spot::Base));
        line
    }

    /// The rows of the list.
    fn list(&self, parted: &Parted<'_>, width: usize) -> Vec<Line> {
        let count = parted.listed.len();
        let start = self.passed.min(count.saturating_sub(LISTED));
        let below = count.saturating_sub(start + LISTED);
        let mut rows = Vec::new();
        if start > 0 {
            rows.push(Line::pressed(format!("↑ {start} more above"), Spot::Up));
        }
        for (at, file) in parted.listed.iter().enumerate().skip(start).take(LISTED) {
            let row = file_row(file, width);
            let cells = width.saturating_sub(wrap::cells(&row.right));
            let spots = vec![(0, cells, Spot::File(at))];
            rows.push(Line { row, spots });
        }
        let hidden = self.hidden();
        let unlisted = match self.source {
            Source::Current => {
                let told = self.told.files(self.source).len() + self.told.denied().len();
                let files = self.told.counted(self.source).unwrap_or_default().0;
                files.saturating_sub(told + self.early.unlisted)
            }
            Source::Turn(_) => 0,
        };
        let more = [
            (below > 0).then(|| format!("{below} more below (opt+↓ to scroll)")),
            (hidden > 0).then(|| format!("{hidden} read-denied")),
            (unlisted > 0).then(|| format!("{unlisted} not shown")),
        ];
        let more: Vec<String> = more.into_iter().flatten().collect();
        let more = more.join(" · ");
        if below > 0 {
            let more = view::cut(&format!("↓ {more}"), width);
            rows.push(Line::pressed(more, Spot::Down));
        } else if !more.is_empty() {
            rows.push(Line::said(view::cut(&format!("… {more}"), width)));
        }
        if parted.tests > 0 {
            let noun = if parted.tests == 1 { "test" } else { "tests" };
            let verb = if self.tests { "hide" } else { "show" };
            let toggle = format!("{} {noun}/generated ({verb})", parted.tests);
            rows.push(Line::pressed(toggle, Spot::Tests));
        }
        rows
    }

    /// What the column is about, where that is not this Session's changes.
    fn about(&self) -> Option<String> {
        let counted = self.counted().unwrap_or_default().0;
        match (self.told.turn(self.source), &self.told.read) {
            (Some(turn), _) => Some(printable::line(turn.title())),
            (None, Some(WorkingDiff::Read(changes))) if !changes.committed => {
                (counted > 0).then(|| "no commits yet — showing staged and new files".to_owned())
            }
            _ => (self.base == Base::Uncommitted).then(|| "uncommitted (vs HEAD)".to_owned()),
        }
    }

    /// Puts the rows of `file` at the end of `laid`'s body; `at`, its place for [`Spot::Ask`].
    fn put_file(&self, laid: &mut Laid, file: &ChangedFile, at: usize, room: &Room) {
        let width = room.width;
        let rule = || Line::said("─".repeat(width));
        let lined = matches!(file.body, Body::Lines { .. }) && self.source == Source::Current;
        let ask = lined.then(|| room.attached.as_ref() == Some(&file.path));
        let mut name = Line::from(name_row(file, width, ask));
        if let Some((from, to)) = name.row.inverse.take() {
            name.spots.push((from, to, Spot::Ask(at)));
        }
        for line in [rule(), name, rule()] {
            laid.push(line);
        }
        if !matches!(file.body, Body::Lines { .. }) {
            let why = why_no_lines(file, width).into_iter();
            return why.for_each(|row| laid.push(row.into()));
        }
        let mut kept = self.lines.borrow_mut();
        let of = Some((self.times, self.source, width, room.look));
        if kept.of != of {
            *kept = Kept {
                of,
                files: Vec::new(),
            };
        }
        // Two of a Turn's files can have the same path, each from its folder.
        let mut files = self.told.files(self.source).iter();
        let place = files.position(|other| std::ptr::eq(other, file));
        let place = place.unwrap_or_default();
        let known = kept.files.iter().position(|known| known.file == place);
        let known = known.unwrap_or_else(|| {
            kept.files.push(Lines {
                file: place,
                plain: self.lines_of(file, width, None),
                coloured: None,
            });
            kept.files.len() - 1
        });
        let long = kept.files[known].plain.len();
        laid.body.push(Part::Lines(known, long));
        laid.long += long;
    }

    /// The rows of `file`'s lines.
    fn lines_of(&self, file: &ChangedFile, width: usize, look: Option<Look>) -> Vec<Row> {
        let Body::Lines { hunks, cut } = &file.body else {
            return Vec::new();
        };
        let files = self.told.files(self.source);
        let more = !cut && self.source == Source::Current && goes_on(files, file);
        lines(file, hunks, *cut, more, width, look)
    }

    /// The rows of `laid`'s body that are shown, `scroll` rows of it passed.
    fn shown_body(&self, laid: Laid, scroll: usize, room: &Room) -> Vec<Line> {
        let mut rows = Vec::new();
        let mut at = 0;
        let end = scroll + laid.shown;
        for part in laid.body {
            let long = match part {
                Part::Row(_) => 1,
                Part::Lines(_, long) => long,
            };
            let (from, to) = (at.max(scroll), (at + long).min(end));
            if from < to {
                match part {
                    Part::Row(line) => rows.push(line),
                    Part::Lines(known, _) => {
                        let mut kept = self.lines.borrow_mut();
                        let lines = &mut kept.files[known];
                        if lines.coloured.is_none() {
                            let file = self.told.files(self.source).get(lines.file);
                            let look = Some(room.look);
                            lines.coloured = file.map(|file| self.lines_of(file, room.width, look));
                        }
                        let drawn = lines.coloured.as_ref().unwrap_or(&lines.plain);
                        let drawn = drawn.iter().skip(from - at).take(to - from);
                        rows.extend(drawn.cloned().map(Line::from));
                    }
                }
            }
            at += long;
        }
        rows
    }

    fn laid(&self, room: &Room) -> Laid {
        let width = room.width;
        // Under the row of `✕`, and over a blank one.
        let height = room.rows.saturating_sub(2);
        let parted = self.parted();
        let message = self.message(&parted);
        let mut laid = Laid::default();
        laid.head.push(self.first_row(room));
        let about = self.about().map(|about| view::cut(&about, width));
        laid.head.extend(about.map(Line::said));
        let list = self.list(&parted, width);
        let unlisted = match self.source {
            Source::Current => self.early.unlisted,
            Source::Turn(_) => 0,
        };
        let count = parted.earlier.len() + unlisted;
        let earlier = (count > 0).then(|| {
            let noun = if count == 1 { "file" } else { "files" };
            let verb = if self.earlier { "hide" } else { "show" };
            let toggle = format!("+{count} {noun} edited before this session ({verb})");
            Line::pressed(toggle, Spot::Earlier)
        });
        let unfolded = self.earlier && earlier.is_some();
        if !message.is_empty() && !unfolded {
            let from = laid.head.len();
            laid.list = from..from + list.len();
            laid.head.extend(list);
            return self.centred(laid, message, earlier, width, height);
        }
        laid.head.push(Line::default());
        let from = laid.head.len();
        laid.list = from..from + list.len();
        if message.is_empty() && !list.is_empty() {
            laid.head.extend(list);
            laid.head.push(Line::default());
        }
        laid.shown = height.saturating_sub(laid.head.len());
        if !message.is_empty() {
            let message = message.iter().flat_map(|text| wrap::words(text, width));
            message.map(Line::said).for_each(|line| laid.push(line));
            laid.push(Line::default());
        }
        for (at, file) in parted.listed.iter().enumerate() {
            laid.starts.push(laid.long);
            self.put_file(&mut laid, file, at, room);
            laid.push(Line::default());
        }
        earlier.into_iter().for_each(|line| laid.push(line));
        if unfolded {
            laid.push(Line::default());
            for file in &parted.earlier {
                laid.push(file_row(file, width).into());
            }
            if unlisted > 0 {
                laid.push(Line::said(format!("… {unlisted} not shown")));
            }
            if count > MOST_EARLIER {
                let many = format!("diffs hidden above {MOST_EARLIER} files");
                laid.push(Line::said(many));
            } else {
                for (at, file) in (parted.listed.len()..).zip(&parted.earlier) {
                    self.put_file(&mut laid, file, at, room);
                }
            }
        }
        laid
    }

    /// `message` in the middle of what `laid` leaves of `height` rows, with `earlier` under it.
    fn centred(
        &self,
        mut laid: Laid,
        message: &[&str],
        earlier: Option<Line>,
        width: usize,
        height: usize,
    ) -> Laid {
        let message: Vec<String> = (message.iter())
            .flat_map(|text| wrap::words(text, width.max(1)))
            .collect();
        laid.head.push(Line::default());
        let under = if earlier.is_some() { 3 } else { 0 };
        let free = height.checked_sub(laid.head.len() + under + message.len());
        let before = free.unwrap_or(0) / 2;
        laid.head.extend(vec![Line::default(); before]);
        for text in message {
            let left = match free {
                Some(_) => width.saturating_sub(wrap::cells(&text)) / 2,
                None => 0,
            };
            laid.head
                .push(Line::said(format!("{}{text}", " ".repeat(left))));
        }
        let after = free.map_or(1, |free| free - before + 1);
        if let Some(earlier) = earlier {
            laid.head.extend(vec![Line::default(); after]);
            laid.head.push(earlier);
        }
        laid
    }

    /// The rows on the screen, the one of `✕` first.
    fn visible(&self, room: &Room) -> Vec<Line> {
        let mut laid = self.laid(room);
        let scroll = self.scroll.min(laid.most());
        let from = room.width.saturating_sub(1);
        let mut first = Line::said(format!("{}{CLOSE}", " ".repeat(from)));
        first.spots.push((from, room.width, Spot::Close));
        let head = std::mem::take(&mut laid.head);
        let body = self.shown_body(laid, scroll, room);
        let rows = [first].into_iter().chain(head).chain(body);
        let mut rows: Vec<Line> = rows.take(room.rows).collect();
        if let Some(open) = self.open {
            self.unfolded(&mut rows, open, room);
        }
        rows
    }

    /// Puts the open list of sources over the ends of `rows`, from the one that names the source
    /// (the `long-keys` case, a13): as many of them as fit, the marked one `open` among them.
    fn unfolded(&self, rows: &mut Vec<Line>, open: usize, room: &Room) {
        let width = room.width;
        let from = width.saturating_sub(LABEL.len() + wrap::cells(&source_name(self.source)) + 2);
        let options = self.told.options();
        let fit = room.rows.saturating_sub(1).min(options.len());
        let start = (open + 1).saturating_sub(fit);
        rows.resize_with(rows.len().max(fit + 1), Line::default);
        for (at, line) in (start..start + fit).zip(&mut rows[1..]) {
            let option = options[at];
            let name = format!("  {}", source_name(option));
            let cells = wrap::cells(&name);
            let text = line.row.text(width);
            let before = wrap::hard(&text, from.max(1)).swap_remove(0);
            let gap = " ".repeat(from.saturating_sub(wrap::cells(&before)));
            line.row = Row {
                styles: std::mem::take(&mut line.row.styles),
                ..Row::new(format!("{before}{gap}{name}"))
            };
            line.row.styles.retain(|&(_, to, _)| to <= from);
            line.spots.retain(|&(_, to, _)| at > start && to <= from);
            line.spots.push((from, from + cells, Spot::Option(at)));
        }
    }

    /// What can be pressed now, in the order Tab walks it: `✕` last.
    fn ring(&self, room: &Room) -> Vec<Spot> {
        let rows = self.visible(room);
        let spots = |line: &Line| line.spots.iter().map(|spot| spot.2).collect::<Vec<_>>();
        let mut ring: Vec<Spot> = rows.iter().skip(1).flat_map(spots).collect();
        if self.open.is_some() {
            // The list stands in the place of its button.
            ring.retain(|spot| !matches!(spot, Spot::Option(_)));
            ring.splice(0..0, [Spot::Source, Spot::Base]);
        }
        ring.push(Spot::Close);
        ring
    }

    /// Whether the rows that scroll have more of them than are shown.
    fn scrolls(&self, room: &Room) -> bool {
        self.laid(room).most() > 0
    }

    /// Gives it the keys, or takes them away.
    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
        self.spot = None;
        self.open = None;
    }

    /// The key `key`, which it has.
    pub fn key(&mut self, key: &Key, room: &Room) -> Pressed {
        match key {
            Key::Esc => self.focus(false),
            Key::Tab => self.walk(1, room),
            Key::BackTab => self.walk(-1, room),
            Key::Enter => {
                let Some(spot) = self.spot else {
                    return Pressed::Taken;
                };
                let at = self.ring(room).iter().position(|other| *other == spot);
                // Only what is seen is pressed.
                let Some(at) = at else {
                    self.spot = None;
                    return Pressed::Taken;
                };
                let pressed = self.press(spot, room);
                // What stands in the place of a spot that went takes the mark (a16).
                let ring = self.ring(room);
                if !ring.contains(&spot) {
                    self.spot = ring.get(at).or(ring.last()).copied();
                }
                return pressed;
            }
            Key::Up | Key::Down if self.open.is_some() => {
                let count = self.told.options().len();
                let by = if *key == Key::Up { count - 1 } else { 1 };
                self.open = self.open.map(|open| (open + by) % count);
            }
            Key::Up | Key::Down if !self.scrolls(room) => {
                self.walk(if *key == Key::Up { -1 } else { 1 }, room);
            }
            Key::Up => self.scroll_by(-ARROW, room),
            Key::Down => self.scroll_by(ARROW, room),
            Key::PageUp => self.scroll_by(-(self.laid(room).shown as isize), room),
            Key::PageDown => self.scroll_by(self.laid(room).shown as isize, room),
            Key::Home => self.scroll = 0,
            Key::End => self.scroll = self.laid(room).most(),
            // What is typed is the composer's, unless something is marked (the `keys2` case, a14,
            // and `mouse`).
            _ if self.spot.is_none() => {
                self.focused = false;
                return Pressed::Passed;
            }
            _ => {}
        }
        Pressed::Taken
    }

    fn scroll_by(&mut self, by: isize, room: &Room) {
        let most = self.laid(room).most();
        self.scroll = self.scroll.min(most).saturating_add_signed(by).min(most);
    }

    fn walk(&mut self, by: isize, room: &Room) {
        let ring = self.ring(room);
        let count = ring.len() as isize;
        let at = ring.iter().position(|spot| Some(*spot) == self.spot);
        let to = match at {
            Some(at) => (at as isize + by).rem_euclid(count),
            None if by > 0 => 0,
            None => count - 1,
        };
        let spot = ring[to as usize];
        self.spot = Some(spot);
        self.open = None;
        if spot == Spot::Source {
            self.unfold();
        }
    }

    fn choose(&mut self, option: usize) {
        self.open = None;
        if let Some(source) = self.told.options().get(option) {
            self.source = *source;
        }
        self.scroll = 0;
        self.passed = 0;
    }

    /// Opens the list of sources with its mark on the shown one.
    fn unfold(&mut self) {
        self.open = Some(self.told.place(self.source));
    }

    /// Moves the list by `by` files: whether it has more of them than it shows.
    pub fn list_by(&mut self, by: isize) -> bool {
        let most = self.parted().listed.len().saturating_sub(LISTED);
        self.passed = self.passed.min(most).saturating_add_signed(by).min(most);
        most > 0
    }

    /// Closes the open list of sources, or else takes the mark off what is marked: whether there
    /// was one of them (the `busy-keys` case).
    pub fn unmark(&mut self) -> bool {
        self.open.take().is_some() || self.spot.take().is_some()
    }

    /// Shows the next of the changes it can be about.
    pub fn cycle_base(&mut self) {
        self.relist(|panel| {
            panel.base = panel.base.next();
            panel.count_early();
        });
        self.scroll = 0;
    }

    fn press(&mut self, spot: Spot, room: &Room) -> Pressed {
        match spot {
            Spot::Close => return Pressed::Closed,
            Spot::Source => {
                self.spot = Some(spot);
                match self.open {
                    Some(option) => self.choose(option),
                    None => self.unfold(),
                }
            }
            Spot::Option(option) => {
                self.choose(option);
                self.spot = Some(Spot::Source);
            }
            Spot::Base => self.cycle_base(),
            Spot::Up | Spot::Down => {
                self.list_by(if spot == Spot::Up { -1 } else { 1 });
            }
            Spot::Tests => self.relist(|panel| panel.tests = !panel.tests),
            Spot::Earlier => self.earlier = !self.earlier,
            Spot::File(at) => {
                let laid = self.laid(room);
                let start = laid.starts.get(at).copied();
                self.scroll = start.unwrap_or(self.scroll).min(laid.most());
            }
            Spot::Ask(_) => {
                let file = self.parted().file(spot);
                return file.map_or(Pressed::Taken, |file| self.told.ask(file));
            }
        }
        Pressed::Taken
    }

    /// A click on the cell (`row`, `column`) of its inside, which gives it the keys. Passed where
    /// nothing can be pressed.
    pub fn click(&mut self, row: usize, column: usize, room: &Room) -> Pressed {
        let rows = self.visible(room);
        let spots = rows
            .get(row)
            .map_or(Default::default(), |line| line.spots.clone());
        let hit = spots.into_iter().find(|&(from, to, spot)| match spot {
            // The label before the source and the arrow after it are part of it.
            Spot::Source => (from - LABEL.len()..to + 2).contains(&column),
            _ => (from..to).contains(&column),
        });
        if !matches!(hit, Some((.., Spot::Option(_)))) {
            self.open = None;
        }
        // `[ ask ]` is pressed with the keys left where they are (the `ask` case).
        self.focused |= !matches!(hit, Some((.., Spot::Ask(_))));
        self.spot = None;
        let pressed = hit.map_or(Pressed::Passed, |(.., spot)| self.press(spot, room));
        // What was pressed can have moved away from the pointer (the `pre` case).
        self.point(Some((row, column)), room);
        pressed
    }

    /// The pointer moved to the cell (`row`, `column`) of its inside, or away.
    pub fn point(&mut self, cell: Option<(usize, usize)>, room: &Room) {
        self.hover = cell.and_then(|(row, column)| {
            let rows = self.visible(room);
            let mut spots = rows.get(row)?.spots.iter();
            let over = spots.find(|(from, to, _)| (*from..*to).contains(&column));
            over.map(|(.., spot)| *spot)
        });
    }

    /// A notch of the wheel over the row `row`: a long list moves under the pointer, else the
    /// lines.
    pub fn wheel(&mut self, up: bool, row: usize, room: &Room) {
        let laid = self.laid(room);
        let by = if up { -1 } else { 1 };
        let over = row
            .checked_sub(1)
            .is_some_and(|row| laid.list.contains(&row));
        if !over || !self.list_by(by * NOTCH) {
            self.scroll_by(by * NOTCH_ROWS, room);
        }
    }

    /// The column drawn in `room`.
    pub fn drawn(&self, room: &Room) -> Drawn {
        let mut drawn = Drawn {
            border: room.look.colours.border_beside(self.focused),
            ..Drawn::default()
        };
        for (at, line) in self.visible(room).into_iter().enumerate() {
            drawn.rows.push(line.row.text(room.width));
            let styles = line.row.styles.iter();
            (drawn.styles).extend(styles.map(|&(from, to, style)| (at, from, to, style)));
            for (from, to, spot) in line.spots {
                let marked = match spot {
                    Spot::Option(option) => self.open == Some(option),
                    spot => self.focused && self.spot == Some(spot),
                };
                if marked || self.hover == Some(spot) {
                    let inverse = Style::new().add_modifier(Modifier::REVERSED);
                    drawn.styles.push((at, from, to, inverse));
                }
            }
        }
        drawn
    }
}

mod noise;
#[cfg(test)]
mod tests;
