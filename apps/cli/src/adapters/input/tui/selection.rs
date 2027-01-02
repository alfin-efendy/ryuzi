//! Mouse selection in the fullscreen renderer (mouse-selection-120x40.json,
//! screen-selection-120x40.json and fixed-selection-scroll-120x40.json). A selection anchored in
//! the transcript's scroll box follows its text out of view; any other stays on its screen cells.

use std::time::{Duration, Instant};

use unicode_segmentation::UnicodeSegmentation;

use super::keys::{Decoded, Name};
use super::wrap;

/// Two presses within this time and one cell of each other are one more click
/// (chunk-jejvrp4j.js `GJt` and `ys`).
pub(super) const MULTI_CLICK: Duration = Duration::from_millis(500);
/// The cells at the start of an entry's row that are never selected.
const GUTTER: usize = 2;
/// The screen row the transcript's scroll box starts at: an anchor on the row above it does not
/// move (fixtures/terminal/fixed-selection-scroll-120x40.json, top-row), and a focus released
/// there keeps both ends in place.
const BOX_TOP: usize = 1;
/// The indent of a call's result rows, whose cells are never selected.
const RESULT_INDENT: &str = "     ";

/// The notice of a copy: `copied 44 chars to clipboard` (chunk-xxmeht65.js `_Ar`).
pub fn copied(text: &str) -> String {
    // chunk-598skg2w.js Yye counts graphemes, including a combining sequence as one.
    let count = text.graphemes(true).count();
    let noun = if count == 1 { "char" } else { "chars" };
    format!("copied {count} {noun} to clipboard")
}

/// The hint an automatic copy's notice ends with while `copyOnSelect` is not set, on the first
/// [`HINTED_COPIES`] of a Session, and how long its notice shows then and otherwise
/// (chunk-7efwbsvy.js `Kt`; chunk-xxmeht65.js `_Ar`).
pub const AUTO_COPY_HINT: &str = " · turn off auto-copy in /config";
pub const HINTED_COPIES: usize = 5;
pub const HINTED_NOTICE: Duration = Duration::from_millis(4000);
pub const PLAIN_NOTICE: Duration = Duration::from_millis(2000);
/// What the footer row ends with while a selection shows and `copyOnSelect` is false.
pub const COPY_HINT: &str = " · ctrl+c to copy";

/// A cell of the screen or, with the transcript's rows above the screen counted in its row, of
/// the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
}

impl Cell {
    fn down(self, rows: usize) -> Self {
        Self {
            row: self.row + rows,
            ..self
        }
    }
}

/// Where the transcript is on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    /// How many of the transcript's rows are above the screen.
    pub skipped: usize,
    /// The screen row the transcript's scroll box ends before.
    pub shown: usize,
}

impl View {
    /// Whether the screen row `row` is in the transcript's scroll box.
    fn holds(self, row: usize) -> bool {
        (BOX_TOP..self.shown).contains(&row)
    }
}

/// A row a double click or its drag reads: its text, the cells at its start that are never
/// selected, and the first and last columns of the URL under the pointer.
pub(super) type WordRow = (String, usize, Option<(usize, usize)>);

/// The selection and the clicks that make it.
#[derive(Debug, Default)]
pub struct Selection {
    /// A cell of the transcript while [`Self::scrolls`], else of the screen.
    anchor: Option<Cell>,
    /// A cell of the screen.
    focus: Option<Cell>,
    dragging: bool,
    anchor_span: Option<(Cell, Cell)>,
    /// The first column it can take and the one it ends before.
    columns: (usize, usize),
    /// The anchor is in the transcript's scroll box, so it moves with the transcript's text.
    scrolls: bool,
    /// The view the focus was last left in.
    placed: View,
    /// The focus was left outside the box, so neither end moves any more.
    stays: bool,
    /// Another button was released during the drag, so motion no longer extends it.
    stopped: bool,
    /// Transcript cells out of view that an anchor which moved on left behind: those copied
    /// before the selection's and those copied after.
    left: [Option<(Cell, Cell)>; 2],
    /// The text copied on release, while the selection has not changed since
    /// (chunk-xxmeht65.js `bXt`, its `peek`).
    pub copied: Option<String>,
    /// `copyOnSelect` of the global state file, read at the press.
    pub copy_on_select: Option<bool>,
    /// The automatic copies of this Session whose notice carried [`AUTO_COPY_HINT`].
    pub hinted: usize,
    /// The press was on the changes beside the transcript, whose rows are read as drawn.
    pub beside: bool,
    /// The screen's width and height at the press.
    pub screen: (usize, usize),
    /// The press brought the window to the front: it is no click of a double or triple one
    /// (chunk-jejvrp4j.js `pressIsWindowActivation`), and its click chooses no option and opens
    /// no link.
    pub activating: bool,
    last_press: Option<(Instant, Cell)>,
    clicks: usize,
}

impl Selection {
    /// Whether a selection is shown.
    pub fn shown(&self) -> bool {
        self.anchor.is_some() && self.focus.is_some()
    }

    /// Whether the button pressed on the screen is still held.
    pub fn held(&self) -> bool {
        self.dragging
    }

    /// The selection's first and last cells in `view`, in reading order.
    #[cfg(test)]
    pub fn range(&self, view: View) -> Option<(Cell, Cell)> {
        Some(self.placement()?.highlight(view, self.screen.0).cells)
    }

    pub fn clear(&mut self) {
        self.anchor = None;
        self.focus = None;
        self.dragging = false;
        self.stays = false;
        self.stopped = false;
        self.left = [None; 2];
        self.anchor_span = None;
        self.copied = None;
    }

    /// A press of another button: the next press of the left one is a first click
    /// (chunk-jejvrp4j.js `clickCount=0`).
    pub fn other_press(&mut self) {
        self.last_press = None;
    }

    /// A release of another button: a drag held now is extended no further, while the left
    /// button's release still ends it as a click or a selection.
    pub fn stop_extending(&mut self) {
        self.stopped = self.dragging;
    }

    fn count(&self, cell: Cell, at: Instant) -> usize {
        match self.last_press {
            Some((last, previous))
                if at.duration_since(last) < MULTI_CLICK
                    && previous.row.abs_diff(cell.row) <= 1
                    && previous.column.abs_diff(cell.column) <= 1 =>
            {
                self.clicks + 1
            }
            _ => 1,
        }
    }
    pub fn needs_word(&self, action: super::keys::MouseAction, cell: Cell, at: Instant) -> bool {
        use super::keys::MouseAction;
        match action {
            MouseAction::Press => self.count(cell, at) == 2,
            MouseAction::Drag => self.clicks == 2 && self.held(),
            _ => false,
        }
    }

    /// Start a selection at the screen cell `cell`, which takes only cells of `columns`: a
    /// scrollable box restricts them, and so does what stands beside another. Only a second press
    /// needs to read the word under the pointer.
    pub fn start(
        &mut self,
        cell: Cell,
        view: View,
        at: Instant,
        screen: (usize, usize),
        columns: (usize, usize),
        row: WordRow,
    ) {
        self.clear();
        self.screen = screen;
        self.columns = columns;
        if self.activating {
            self.clicks = 0;
        } else {
            self.clicks = self.count(cell, at);
            self.last_press = Some((at, cell));
        }
        self.dragging = true;
        self.scrolls = view.holds(cell.row);
        let base = self.base(view);
        self.anchor = Some(cell.down(base));
        if self.clicks >= 2 {
            let (lo, hi) = self.span(cell, row);
            self.anchor = Some(lo.down(base));
            self.focus = Some(hi);
            self.anchor_span = Some((lo.down(base), hi.down(base)));
        }
    }

    /// What the anchor's row adds to the screen row it is pressed at.
    fn base(&self, view: View) -> usize {
        if self.scrolls {
            view.skipped
        } else {
            0
        }
    }

    fn span(&self, cell: Cell, row: WordRow) -> (Cell, Cell) {
        let (first, end) = (self.columns.0, self.columns.1.saturating_sub(1));
        let (from, to) = if self.clicks == 2 {
            let (text, gutter, url) = row;
            let start = wrap::cells(text.trim_end_matches(' '));
            if cell.column >= start {
                (start.max(gutter), end)
            } else {
                // A URL is taken whole before the word rule (chunk-jejvrp4j.js `fx`).
                url.or_else(|| word(&text, cell.column, gutter))
                    .unwrap_or((cell.column, cell.column))
            }
        } else {
            (first, end)
        };
        (
            Cell {
                column: from.max(first),
                ..cell
            },
            Cell {
                column: to.min(end),
                ..cell
            },
        )
    }

    /// Extend to the screen cell `cell` by the unit of the initial press, preserving that whole
    /// word or row when the pointer crosses its anchor (chunk-jejvrp4j.js gx). The anchor's word
    /// or row moves with its text (chunk-jejvrp4j.js `Sx`, its `anchorSpan`).
    pub fn motion(&mut self, cell: Cell, view: View, row: WordRow) {
        if !self.dragging || self.stopped {
            return;
        }
        let base = self.base(view);
        let pointed = cell.down(base);
        if let Some((lo, hi)) = self.anchor_span {
            let (from, to) = self.span(pointed, row);
            let (a, b) = if to < lo {
                (hi, from)
            } else if from > hi {
                (lo, to)
            } else {
                (lo, hi)
            };
            self.anchor = Some(a);
            self.focus = Some(Cell {
                row: b.row.saturating_sub(base),
                ..b
            });
        } else if self.focus.is_some() || self.anchor != Some(pointed) {
            self.focus = Some(cell);
        }
        self.copied = None;
    }

    /// The selection as the frame draws and copies it, wherever the transcript then is.
    pub(super) fn placement(&self) -> Option<Placement> {
        Some(Placement {
            anchor: self.anchor?,
            focus: self.focus?,
            columns: self.columns,
            beside: self.beside,
            left: self.left,
            moves: match (self.scrolls, self.dragging, self.stays) {
                (false, ..) => Moves::Neither,
                (true, true, _) => Moves::Anchor,
                (true, false, true) => Moves::Stopped(self.placed),
                (true, false, false) => Moves::Both(self.placed),
            },
        })
    }

    /// The button's release: whether a selection is left to copy. A press with no motion leaves
    /// none. From here both ends move with the text, or with the focus outside the box neither does
    /// (chunk-jejvrp4j.js `followScroll`).
    pub fn release(&mut self, view: View) -> bool {
        if !std::mem::take(&mut self.dragging) {
            return false;
        }
        if !self.shown() {
            self.clear();
        }
        self.placed = view;
        self.stays = self.scrolls && self.focus.is_some_and(|focus| !view.holds(focus.row));
        self.shown()
    }

    /// Moves the selection's end from where it is drawn and returns the new first visible row.
    /// With the anchor in view, Up and Down at an edge also scroll one row. With nothing of the
    /// selection in view no key moves it (chunk-7efwbsvy.js so).
    pub fn extend(
        &mut self,
        action: &str,
        mut first: usize,
        rows: usize,
        limit: usize,
    ) -> Option<usize> {
        let view = View {
            skipped: first,
            shown: rows,
        };
        let placement = self.placement()?;
        if placement.scrolled_away(view) {
            return Some(first);
        }
        let drawn = placement.highlight(view, self.screen.0);
        let (anchor, before) = drawn.ends;
        let in_box = self.scrolls && !drawn.below;
        // The transcript's rows end where the changes beside it start.
        let width = if self.scrolls {
            self.columns.1
        } else {
            self.screen.0
        };
        let rows = if in_box { rows } else { self.screen.1 };
        let last = first + rows.checked_sub(1)?;
        let can_scroll = in_box && (first..=last).contains(&anchor.row);
        // A focus scrolled out of view moves from the box's edge row it is held at: the first
        // cell above, the last below (chunk-jejvrp4j.js vx).
        let top = first + BOX_TOP;
        let away = matches!(placement.moves, Moves::Both(_)) && before.row < top;
        let held = if away {
            Cell {
                row: top,
                column: 0,
            }
        } else if before.row > last {
            Cell {
                row: last,
                column: width.saturating_sub(1),
            }
        } else {
            before
        };
        let mut moved = held;
        let focus = &mut moved;
        let start = first;
        // Horizontal moves cross the row boundary (chunk-jejvrp4j.js moveSelectionFocus).
        match action {
            "selection:extendLeft" if focus.column == 0 && focus.row > first => {
                focus.row -= 1;
                focus.column = width.saturating_sub(1);
            }
            "selection:extendLeft" => focus.column = focus.column.saturating_sub(1),
            "selection:extendRight" if focus.column + 1 >= width && focus.row < last => {
                focus.row += 1;
                focus.column = 0;
            }
            "selection:extendRight" => {
                focus.column = (focus.column + 1).min(width.saturating_sub(1));
            }
            "selection:extendUp" => {
                if focus.row <= top && can_scroll && first > 0 {
                    first -= 1;
                    focus.row = first + BOX_TOP;
                } else if focus.row > first {
                    focus.row -= 1;
                }
            }
            "selection:extendDown" => {
                if focus.row == last && can_scroll && first < limit {
                    first += 1;
                }
                if focus.row < first + rows - 1 {
                    focus.row += 1;
                }
            }
            "selection:extendLineStart" => focus.column = 0,
            "selection:extendLineEnd" => focus.column = width.saturating_sub(1),
            _ => return None,
        }
        // A move that goes nowhere leaves the selection as it was.
        if moved != held || first != start {
            let row = moved.row.saturating_sub(first);
            let stays = self.scrolls && !view.holds(row);
            // An anchor that had stopped moving starts again from the cell it is drawn at.
            if self.stays && !stays && self.placed != view {
                self.anchor = Some(anchor);
                self.left = [drawn.above, drawn.under];
            }
            if !(self.stays && stays) {
                self.placed = View {
                    skipped: first,
                    ..view
                };
            }
            self.stays = stays;
            self.focus = Some(Cell { row, ..moved });
            if moved != before {
                self.copied = None;
            }
        }
        Some(first)
    }
}

/// How a selection's ends follow the transcript when it scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moves {
    /// Both ends are screen cells: the anchor is outside the scroll box.
    Neither,
    /// The button is held: the anchor moves with the text, the focus stays where it is on the
    /// screen.
    Anchor,
    /// Both move with the text, from a release in this view.
    Both(View),
    /// Neither moves any more, from a release outside the box in this view.
    Stopped(View),
}

/// A selection's two ends, to be placed in a view of the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placement {
    anchor: Cell,
    focus: Cell,
    columns: (usize, usize),
    beside: bool,
    left: [Option<(Cell, Cell)>; 2],
    moves: Moves,
}

impl Placement {
    /// Whether both ends follow the text and have left the box the same way, so that nothing of
    /// the selection is shown (chunk-jejvrp4j.js `zlt`).
    pub fn scrolled_away(self, view: View) -> bool {
        let top = view.skipped + BOX_TOP;
        let end = view.skipped.saturating_add(view.shown);
        matches!(self.moves, Moves::Both(at)
            if self.anchor.row.max(self.focus.row + at.skipped) < top
                || self.anchor.row.min(self.focus.row + at.skipped) >= end)
    }

    /// The cells the selection takes in `view` on a screen `width` wide.
    pub fn highlight(self, view: View, width: usize) -> Highlight {
        let (skipped, end) = (view.skipped, view.skipped.saturating_add(view.shown));
        let Self { anchor, focus, .. } = self;
        // The row above the box is selected only from an anchor there or up to a focus there.
        let edge = match self.moves {
            Moves::Neither => 0,
            Moves::Anchor | Moves::Stopped(_) if focus.row < BOX_TOP => 0,
            _ => BOX_TOP,
        };
        let top = skipped + edge;
        let last = Cell {
            row: end.saturating_sub(1),
            column: width.saturating_sub(1),
        };
        let below = match self.moves {
            Moves::Neither => anchor.row.max(focus.row) >= view.shown,
            Moves::Both(_) => false,
            Moves::Anchor | Moves::Stopped(_) => focus.row >= view.shown,
        };
        let [mut above, mut under] = self.left;
        let (mut from, to) = match self.moves {
            Moves::Neither => (anchor.down(skipped), focus.down(skipped)),
            Moves::Anchor => (anchor, focus.down(skipped)),
            Moves::Both(at) => (anchor, focus.down(at.skipped)),
            // The rows the anchor scrolled through while the button was held are still copied
            // (chunk-jejvrp4j.js `zh`), before or after the cells from the box's edge.
            Moves::Stopped(at) => {
                let (first, limit) = (at.skipped + edge, at.skipped.saturating_add(at.shown));
                let from = if anchor.row < first {
                    let before = Cell {
                        row: first - 1,
                        column: width,
                    };
                    above = Some((anchor, before));
                    Cell {
                        row: top,
                        column: 0,
                    }
                } else if anchor.row >= limit && !below {
                    let after = Cell {
                        row: limit,
                        column: 0,
                    };
                    under = Some((after, anchor));
                    last
                } else {
                    Cell {
                        row: anchor.row - at.skipped + skipped,
                        ..anchor
                    }
                };
                (from, focus.down(skipped))
            }
        };
        // A wheel can take the anchor's text below the box while the pointer is below it. The
        // anchor is then drawn on the box's last row, in its own column (chunk-jejvrp4j.js `Sx`).
        if below && self.moves != Moves::Neither {
            from.row = from.row.min(last.row);
        }
        Highlight {
            cells: (from.min(to), from.max(to)),
            ends: (from, to),
            columns: self.columns,
            beside: self.beside,
            below,
            top,
            above,
            under,
        }
    }
}

/// A transcript row that continues the row above it in the same text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Join {
    /// The spaces the row above ends with in the text and is drawn without.
    pub trailing: usize,
    /// The spaces the wrap left out before this row.
    pub skipped: usize,
    /// The column this row's text starts in.
    pub column: usize,
}

/// What a selection knows of the transcript's rows beyond their cells, each list in row order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Copying {
    pub joins: Vec<(usize, Join)>,
    /// The rows whose cells that are never selected [`row_gutter`] does not tell, and how many
    /// they have.
    pub gutters: Vec<(usize, usize)>,
}

impl Copying {
    pub fn join(&self, row: usize) -> Option<Join> {
        let at = self.joins.binary_search_by_key(&row, |join| join.0).ok()?;
        Some(self.joins[at].1)
    }

    /// The cells at the start of row `index` of `rows` that a selection never takes.
    pub fn gutter(&self, rows: &[String], index: usize) -> usize {
        match self.gutters.binary_search_by_key(&index, |gutter| gutter.0) {
            Ok(at) => self.gutters[at].1,
            Err(_) => row_gutter(rows, index),
        }
    }

    /// Forgets the rows from `row` on.
    pub fn cut(&mut self, row: usize) {
        let joins = self.joins.partition_point(|&(at, _)| at < row);
        self.joins.truncate(joins);
        let gutters = self.gutters.partition_point(|&(at, _)| at < row);
        self.gutters.truncate(gutters);
    }

    /// Adds what `other` knows of rows that start at `row` and `column` of these.
    pub fn append(&mut self, other: Self, row: usize, column: usize) {
        self.joins
            .extend(other.joins.into_iter().map(|(at, mut join)| {
                join.column += column;
                (row + at, join)
            }));
        self.gutters.extend(
            other
                .gutters
                .into_iter()
                .map(|(at, gutter)| (row + at, column + gutter)),
        );
    }
}

/// Transcript rows retain their scroll coordinates. A selection reaching a
/// fixed part of the screen also includes its cells below the viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Highlight {
    /// The first and last cells, in reading order.
    cells: (Cell, Cell),
    /// The anchor and the focus.
    ends: (Cell, Cell),
    columns: (usize, usize),
    /// All of it is on the changes beside the transcript, which are read as drawn.
    pub beside: bool,
    /// An end is a screen cell below the scroll box.
    pub below: bool,
    /// The rows before this one have scrolled out of the box and are not drawn.
    pub top: usize,
    /// Transcript cells out of view that are copied before the cells.
    above: Option<(Cell, Cell)>,
    /// Transcript cells out of view that are copied after the cells.
    under: Option<(Cell, Cell)>,
}

impl Highlight {
    /// Half-open column runs for painting and copying. Only the transcript
    /// has entry gutters. Its empty separators start at the left edge.
    pub fn runs<'a>(
        self,
        rows: &'a [String],
        width: usize,
        bottom: usize,
        copying: &'a Copying,
    ) -> impl Iterator<Item = (usize, usize, usize)> + 'a {
        let (start, end) = self.cells;
        (start.row..=end.row).filter_map(move |row| {
            let gutter = if row < bottom && row < rows.len() {
                copying.gutter(rows, row)
            } else {
                0
            };
            let from = if row == start.row { start.column } else { 0 };
            let to = if row == end.row {
                end.column + 1
            } else {
                width
            };
            let from = from.max(gutter).max(self.columns.0);
            let to = to.min(self.columns.1);
            (from < to).then_some((row, from, to))
        })
    }

    /// The renderer joins continuations of a single text node and restores
    /// spaces elided by wrapping. Independently drawn rows (including draft
    /// rows) keep their line breaks (chunk-jejvrp4j.js Ih, Fh, wx;
    /// fixtures/terminal/copy-soft-wraps-120x40.json).
    pub fn text(
        self,
        rows: &[String],
        width: usize,
        bottom: usize,
        copying: &Copying,
        below: &[String],
    ) -> String {
        let mut out = String::new();
        // Rows out of view are the transcript's, wherever the view then is.
        let out_of_view = |cells: Option<(Cell, Cell)>| {
            cells
                .into_iter()
                .flat_map(|cells| Self { cells, ..self }.runs(rows, width, rows.len(), copying))
                .map(|run| (run, true))
        };
        let shown = self.runs(rows, width, bottom, copying);
        let runs = out_of_view(self.above)
            .chain(shown.map(|run| (run, run.0 < bottom)))
            .chain(out_of_view(self.under));
        for (i, ((row, from, to), transcript)) in runs.enumerate() {
            let text = if transcript {
                rows.get(row)
            } else {
                below.get(row - bottom)
            };
            let text = text.map_or("", String::as_str);
            let join = copying.join(row).filter(|_| transcript);
            if i > 0 {
                match join {
                    // What the wrap left out is copied once the selection reaches the text.
                    Some(join) if (from..to).contains(&join.column) => {
                        out.extend(std::iter::repeat_n(' ', join.skipped));
                    }
                    Some(_) => {}
                    None => out.push('\n'),
                }
            }
            let from = join.map_or(from, |join| from.max(join.column));
            let mut column = 0;
            let start = out.len();
            for grapheme in text.graphemes(true) {
                if column >= to {
                    break;
                }
                if column >= from {
                    out.push_str(grapheme);
                }
                column += wrap::cells(grapheme);
            }
            match copying.join(row + 1).filter(|_| transcript) {
                // A wrapped row keeps the spaces it ends with, those it is drawn without too.
                Some(next) => {
                    let end = wrap::cells(text).max(from);
                    let spaces = next.trailing.min(to.saturating_sub(end));
                    out.extend(std::iter::repeat_n(' ', spaces));
                }
                None => out.truncate(start + out[start..].trim_end().len()),
            }
        }
        out
    }
}

/// Whether a selection stays after `key`: the wheel, Esc, the page keys, Ctrl with Home or End
/// and the arrows, Home and End with Shift, Alt or Cmd keep it; any other key clears it
/// (chunk-xxmeht65.js `f0o`; fixtures/terminal/mouse-selection-120x40.json, clicks).
pub fn kept_by(key: Decoded) -> bool {
    use Name::{Down, End, Escape, Home, Left, PageDown, PageUp, Right, Up, WheelDown, WheelUp};
    match key.name {
        WheelUp | WheelDown | Escape | PageUp | PageDown => true,
        Home | End if key.ctrl => true,
        Left | Right | Up | Down | Home | End => key.shift || key.meta || key.super_key,
        _ => false,
    }
}

/// The cells at the start of `row` that a selection leaves out: an entry's glyph or indent.
fn gutter(row: &str) -> usize {
    if row.is_empty() || row.starts_with(super::glyphs::glyphs().pointer) {
        0
    } else {
        GUTTER
    }
}

/// The cells at the start of row `index` of `rows` that a selection leaves out: [`gutter`], and
/// in a call's result the cells before its text, '⎿' and the spaces after it on its first row and
/// the indent of the result's rows under it (fixtures/terminal/result-clicks-120x40.json, drag).
/// A row [`Copying::gutters`] names has its own.
fn row_gutter(rows: &[String], index: usize) -> usize {
    let result = rows[..=index]
        .iter()
        .rev()
        .find(|row| !row.starts_with(RESULT_INDENT))
        .is_some_and(|row| row.starts_with("  ⎿"));
    match result {
        true if !rows[index].is_empty() => RESULT_INDENT.len(),
        _ => gutter(&rows[index]),
    }
}

/// The class of a character for a double click: a space, a word character, or another one
/// (chunk-jejvrp4j.js `pT` and `Bu`).
fn class(grapheme: &str) -> u8 {
    let Some(c) = grapheme.chars().next() else {
        return 0;
    };
    if c == ' ' {
        0
    } else if c.is_alphanumeric() || "_/.-+~\\".contains(c) {
        1
    } else {
        2
    }
}

/// The first and last columns of the run of characters of one class around `column` of `row`,
/// outside the excluded cells.
fn word(row: &str, column: usize, first: usize) -> Option<(usize, usize)> {
    if column < first {
        return None;
    }
    let mut cells: Vec<(usize, usize, &str)> = Vec::new();
    let mut at = 0;
    for grapheme in row.graphemes(true) {
        let width = wrap::cells(grapheme);
        cells.push((at, at + width.max(1) - 1, grapheme));
        at += width;
    }
    let index = cells
        .iter()
        .position(|&(from, to, _)| (from..=to).contains(&column))?;
    let kind = class(cells[index].2);
    let mut lo = index;
    while lo > 0 && cells[lo - 1].0 >= first && class(cells[lo - 1].2) == kind {
        lo -= 1;
    }
    let mut hi = index;
    while hi + 1 < cells.len() && class(cells[hi + 1].2) == kind {
        hi += 1;
    }
    Some((cells[lo].0, cells[hi].1))
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Selection {
        fn press(&mut self, cell: Cell, at: Instant, rows: &[String], screen: (usize, usize)) {
            let line = rows.get(cell.row).map_or_else(Default::default, |text| {
                (text.clone(), row_gutter(rows, cell.row), None)
            });
            self.start(cell, UNSCROLLED, at, screen, (0, screen.0), line);
        }
        fn drag(&mut self, cell: Cell) {
            self.motion(cell, UNSCROLLED, Default::default());
        }
        fn lift(&mut self) -> bool {
            self.release(UNSCROLLED)
        }
        fn text(&self, rows: &[String]) -> String {
            self.placement()
                .unwrap()
                .highlight(UNSCROLLED, self.screen.0)
                .text(rows, self.screen.0, rows.len(), &Copying::default(), &[])
        }
    }

    /// A transcript with no row above the screen, in a box that holds every test's cells.
    const UNSCROLLED: View = View {
        skipped: 0,
        shown: usize::MAX,
    };

    /// [`UNSCROLLED`] with `skipped` rows above the screen.
    fn after(skipped: usize) -> View {
        View {
            skipped,
            ..UNSCROLLED
        }
    }

    fn runs(cells: (Cell, Cell), rows: &[String], width: usize) -> Vec<(usize, usize, usize)> {
        Highlight {
            cells,
            ends: cells,
            columns: (0, width),
            beside: false,
            below: false,
            top: 0,
            above: None,
            under: None,
        }
        .runs(rows, width, rows.len(), &Copying::default())
        .collect()
    }

    /// The recorded reply's rows (fixtures/terminal/mouse-selection-120x40.json) from row 8.
    fn rows() -> Vec<String> {
        let mut rows = vec![String::new(); 8];
        rows.extend(
            [
                "● Alpha bravo charlie delta echo foxtrot.",
                "  ",
                "  Golf hotel india juliet kilo lima.",
                "  ",
                "  Mike november oscar papa quebec romeo.",
                "",
            ]
            .map(String::from),
        );
        rows
    }

    fn cell(row: usize, column: usize) -> Cell {
        Cell { row, column }
    }

    /// fixtures/terminal/result-clicks-120x40.json, drag: in a call's result the selection starts
    /// five cells in, after '⎿' and the spaces before the text, on the rows of the result below
    /// too; a reply's row five cells in starts two cells in.
    #[test]
    fn a_drag_over_result_rows_starts_after_their_indent() {
        let rows: Vec<String> = [
            "● Bash(seq 1 12)",
            "  ⎿ \u{a0}1",
            "     2",
            "     3",
            "     4",
            "",
            "● Reply.",
            "     code",
        ]
        .map(String::from)
        .into();
        let at = Instant::now();
        let mut selection = Selection::default();
        selection.press(cell(2, 5), at, &rows, (120, 40));
        selection.drag(cell(4, 6));
        assert!(selection.lift());
        let range = selection.range(UNSCROLLED).unwrap();
        assert_eq!(
            runs(range, &rows, 120),
            [(2, 5, 120), (3, 5, 120), (4, 5, 7)]
        );
        assert_eq!(selection.text(&rows), "2\n3\n4");
        selection.press(cell(0, 9), at + MULTI_CLICK, &rows, (120, 40));
        selection.drag(cell(1, 6));
        assert!(selection.lift());
        assert_eq!(
            runs(selection.range(UNSCROLLED).unwrap(), &rows, 120),
            [(0, 9, 120), (1, 5, 7)]
        );
        selection.press(cell(6, 4), at + MULTI_CLICK * 2, &rows, (120, 40));
        selection.drag(cell(7, 9));
        assert!(selection.lift());
        assert_eq!(
            runs(selection.range(UNSCROLLED).unwrap(), &rows, 120),
            [(6, 4, 120), (7, 2, 10)]
        );
    }

    #[test]
    fn a_drag_selects_from_the_pressed_cell_past_the_gutters_of_the_rows_below() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(8, 8), at, &rows, (120, 40));
        assert!(!selection.shown(), "a press alone selects nothing");
        selection.drag(cell(8, 20));
        selection.drag(cell(10, 10));
        assert!(selection.lift());
        let range = selection.range(UNSCROLLED).unwrap();
        assert_eq!(
            runs(range, &rows, 120),
            [(8, 8, 120), (9, 2, 120), (10, 2, 11)]
        );
        assert_eq!(
            selection.text(&rows),
            "bravo charlie delta echo foxtrot.\n\nGolf hote"
        );
        assert_eq!(
            copied(&selection.text(&rows)),
            "copied 44 chars to clipboard"
        );
        assert_eq!(
            selection.extend("selection:extendLineStart", 0, 35, 0),
            Some(0)
        );
        assert_eq!(
            runs(selection.range(UNSCROLLED).unwrap(), &rows, 120),
            [(8, 8, 120), (9, 2, 120)]
        );
        assert_eq!(
            selection.extend("selection:extendLineEnd", 0, 35, 0),
            Some(0)
        );
        assert_eq!(
            selection.text(&rows),
            "bravo charlie delta echo foxtrot.\n\nGolf hotel india juliet kilo lima."
        );
    }

    /// A focus the view scrolled away from, with the anchor still shown: Shift+Up or Shift+Down
    /// scrolls one row and holds the focus on the scroll box's edge row, at the first or last cell
    /// (chunk-7efwbsvy.js `so`, its `focus.row<=top` and `focus.row>=bottom`; chunk-jejvrp4j.js
    /// `vx` keeps such a focus on the edge row at that cell). The box starts at screen row 1.
    #[test]
    fn a_vertical_shift_brings_a_focus_scrolled_out_of_view_to_the_edge() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(30, 8), at, &rows, (120, 40));
        selection.drag(cell(5, 7));
        assert!(selection.lift());
        assert_eq!(selection.extend("selection:extendUp", 12, 20, 40), Some(11));
        assert_eq!(selection.range(after(11)), Some((cell(12, 0), cell(30, 8))));

        let mut selection = Selection::default();
        selection.press(cell(15, 8), at, &rows, (120, 40));
        selection.drag(cell(40, 7));
        assert!(selection.lift());
        assert_eq!(
            selection.extend("selection:extendDown", 10, 20, 30),
            Some(11)
        );
        assert_eq!(
            selection.range(after(11)),
            Some((cell(15, 8), cell(30, 119)))
        );
    }

    /// The other moves start from that edge cell too (chunk-jejvrp4j.js `moveSelectionFocus`
    /// reads the focus `vx` left there), so Left goes to the end of the row above it; a move that
    /// goes nowhere keeps the selection as it was.
    #[test]
    fn a_horizontal_shift_starts_from_the_edge_a_scrolled_focus_is_held_at() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(30, 8), at, &rows, (120, 40));
        selection.drag(cell(5, 7));
        assert!(selection.lift());
        assert_eq!(
            selection.extend("selection:extendLineStart", 12, 20, 40),
            Some(12)
        );
        assert_eq!(selection.range(after(12)), Some((cell(5, 7), cell(30, 8))));
        assert_eq!(
            selection.extend("selection:extendRight", 12, 20, 40),
            Some(12)
        );
        assert_eq!(selection.range(after(12)), Some((cell(13, 1), cell(30, 8))));
        for (moved, end) in [("Left", cell(13, 0)), ("Left", cell(12, 119))] {
            let action = format!("selection:extend{moved}");
            assert_eq!(selection.extend(&action, 12, 20, 40), Some(12));
            assert_eq!(selection.range(after(12)), Some((end, cell(30, 8))));
        }
    }

    #[test]
    fn a_click_selects_nothing_and_two_and_three_select_a_word_and_a_row() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(12, 30), at, &rows, (120, 40));
        assert!(!selection.lift());
        let later = at + Duration::from_secs(1);
        selection.press(cell(8, 16), later, &rows, (120, 40));
        selection.press(cell(8, 16), later, &rows, (120, 40));
        assert!(selection.lift());
        assert_eq!(selection.text(&rows), "charlie");
        let later = later + Duration::from_secs(1);
        for _ in 0..3 {
            selection.press(cell(10, 12), later, &rows, (120, 40));
        }
        assert_eq!(
            runs(selection.range(UNSCROLLED).unwrap(), &rows, 120),
            [(10, 2, 120)]
        );
        assert_eq!(selection.text(&rows), "Golf hotel india juliet kilo lima.");
    }

    #[test]
    fn only_typing_and_unmodified_movement_clear_a_selection() {
        let key = |name, modifiers| Decoded {
            name,
            ctrl: modifiers & 4 != 0,
            meta: modifiers & 2 != 0,
            shift: modifiers & 1 != 0,
            super_key: false,
        };
        assert!(kept_by(key(Name::Escape, 0)));
        assert!(kept_by(key(Name::Left, 1)));
        assert!(kept_by(key(Name::End, 4)));
        assert!(!kept_by(key(Name::Char('x'), 0)));
        assert!(!kept_by(key(Name::Left, 0)));
        assert!(!kept_by(key(Name::Return, 0)));
    }
}
