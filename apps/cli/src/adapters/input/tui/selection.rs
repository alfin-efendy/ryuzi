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
/// move (fixtures/terminal/fixed-selection-scroll-120x40.json, top-row).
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
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// How many of the transcript's rows are above the screen.
    pub skipped: usize,
    /// The screen row the transcript's scroll box ends before.
    pub shown: usize,
}

/// The selection and the clicks that make it.
#[derive(Debug, Default)]
pub struct Selection {
    /// A cell of the transcript while [`Self::scrolls`], else of the screen.
    anchor: Option<Cell>,
    /// A cell of the screen.
    focus: Option<Cell>,
    dragging: bool,
    anchor_span: Option<(Cell, Cell)>,
    inset: usize,
    /// The anchor is in the transcript's scroll box, so it moves with the transcript's text.
    scrolls: bool,
    /// The transcript's rows above the screen when the focus was last left on the screen.
    placed: usize,
    /// The focus was left below the box, so neither end moves any more.
    stays: bool,
    /// The text copied on release, while the selection has not changed since
    /// (chunk-xxmeht65.js `bXt`, its `peek`).
    pub copied: Option<String>,
    /// `copyOnSelect` of the global state file, read at the press.
    pub copy_on_select: Option<bool>,
    /// The automatic copies of this Session whose notice carried [`AUTO_COPY_HINT`].
    pub hinted: usize,
    /// The screen's width and height at the press.
    pub screen: (usize, usize),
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
        self.anchor_span = None;
        self.copied = None;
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

    /// Start a selection at the screen cell `cell`. A scrollable box can restrict its
    /// columns. Only a second press needs to read the word under the pointer.
    pub fn start(
        &mut self,
        cell: Cell,
        view: View,
        at: Instant,
        screen: (usize, usize),
        inset: usize,
        row: (String, usize),
    ) {
        self.clear();
        self.screen = screen;
        self.inset = inset;
        self.clicks = self.count(cell, at);
        self.last_press = Some((at, cell));
        self.dragging = true;
        self.scrolls = (BOX_TOP..view.shown).contains(&cell.row);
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

    fn span(&self, cell: Cell, row: (String, usize)) -> (Cell, Cell) {
        let end = self.screen.0.saturating_sub(self.inset + 1);
        let (from, to) = if self.clicks == 2 {
            let (text, gutter) = row;
            let start = wrap::cells(text.trim_end_matches(' '));
            if cell.column >= start {
                (start.max(gutter), end)
            } else {
                word(&text, cell.column, gutter).unwrap_or((cell.column, cell.column))
            }
        } else {
            (self.inset, end)
        };
        (
            Cell {
                column: from.max(self.inset),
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
    pub fn motion(&mut self, cell: Cell, view: View, row: (String, usize)) {
        if !self.dragging {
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
            inset: self.inset,
            moves: match (self.scrolls, self.dragging, self.stays) {
                (false, ..) => Moves::Neither,
                (true, true, _) => Moves::Anchor,
                (true, false, true) => Moves::Stopped(self.placed),
                (true, false, false) => Moves::Both(self.placed),
            },
        })
    }

    /// The button's release: whether a selection is left to copy. A press with no motion leaves
    /// none. From here both ends move with the text, or with the focus below the box neither does
    /// (chunk-jejvrp4j.js `followScroll`).
    pub fn release(&mut self, view: View) -> bool {
        if !std::mem::take(&mut self.dragging) {
            return false;
        }
        if !self.shown() {
            self.clear();
        }
        self.placed = view.skipped;
        self.stays = self.scrolls && self.focus.is_some_and(|focus| focus.row >= view.shown);
        self.shown()
    }

    /// Moves the selection's end from where it is drawn and returns the new first visible row.
    /// With the anchor in view, Up and Down at an edge also scroll one row (chunk-7efwbsvy.js
    /// so).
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
        let drawn = self.placement()?.highlight(view, self.screen.0);
        let (anchor, before) = drawn.ends;
        let in_box = self.scrolls && !drawn.below;
        let box_rows = rows;
        let width = self.screen.0;
        let rows = if in_box { rows } else { self.screen.1 };
        let last = first + rows.checked_sub(1)?;
        let can_scroll = in_box && (first..=last).contains(&anchor.row);
        // A focus scrolled out of view moves from the edge row it is held at: the first cell
        // above, the last below (chunk-jejvrp4j.js vx).
        let held = if before.row < first {
            Cell {
                row: first,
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
                if focus.row == first && can_scroll && first > 0 {
                    first -= 1;
                }
                if focus.row > first {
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
            let stays = self.scrolls && row >= box_rows;
            // An anchor that had stopped moving starts again from the cell it is drawn at.
            if self.stays && !stays {
                self.anchor = Some(anchor);
            }
            if !(self.stays && stays) {
                self.placed = first;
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
    /// Both move with the text, from a release with this many rows above the screen.
    Both(usize),
    /// Neither moves any more, from a release below the box with this many rows above the screen.
    Stopped(usize),
}

/// A selection's two ends, to be placed in a view of the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placement {
    anchor: Cell,
    focus: Cell,
    inset: usize,
    moves: Moves,
}

impl Placement {
    /// Whether both ends follow the text and have left the box the same way, so that nothing of
    /// the selection is shown (chunk-jejvrp4j.js `zlt`).
    pub fn scrolled_away(self, view: View) -> bool {
        let top = view.skipped + BOX_TOP;
        let end = view.skipped.saturating_add(view.shown);
        matches!(self.moves, Moves::Both(at)
            if self.anchor.row.max(self.focus.row + at) < top
                || self.anchor.row.min(self.focus.row + at) >= end)
    }

    /// The cells the selection takes in `view` on a screen `width` wide.
    pub fn highlight(self, view: View, width: usize) -> Highlight {
        let (skipped, end) = (view.skipped, view.skipped.saturating_add(view.shown));
        let top = skipped + BOX_TOP;
        let Self { anchor, focus, .. } = self;
        let mut scrolled_off = None;
        let (mut anchor, focus, below) = match self.moves {
            Moves::Neither => (
                anchor.down(skipped),
                focus.down(skipped),
                anchor.row >= view.shown || focus.row >= view.shown,
            ),
            Moves::Anchor => (anchor, focus.down(skipped), focus.row >= view.shown),
            Moves::Both(at) => (anchor, focus.down(at), false),
            // The rows the anchor scrolled through while the button was held are still copied
            // (chunk-jejvrp4j.js `zh`), before the cells from the box's first row.
            Moves::Stopped(at) if anchor.row < at + BOX_TOP => {
                scrolled_off = Some((anchor, at + BOX_TOP));
                let first = Cell {
                    row: top,
                    column: 0,
                };
                (first, focus.down(skipped), true)
            }
            Moves::Stopped(at) => {
                let row = anchor.row - at + skipped;
                (Cell { row, ..anchor }, focus.down(skipped), true)
            }
        };
        // A wheel can take the anchor's text below the box while the pointer is below it.
        if below && anchor.row >= end && self.moves == Moves::Anchor {
            anchor = Cell {
                row: end.saturating_sub(1),
                column: width.saturating_sub(1),
            };
        }
        Highlight {
            cells: (anchor.min(focus), anchor.max(focus)),
            ends: (anchor, focus),
            inset: self.inset,
            below,
            top: if self.moves == Moves::Neither { 0 } else { top },
            scrolled_off,
        }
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
    inset: usize,
    /// An end is a screen cell below the scroll box.
    pub below: bool,
    /// The rows before this one have scrolled out of the box and are not drawn.
    pub top: usize,
    /// Transcript rows that are copied before the cells: from this cell to before this row.
    scrolled_off: Option<(Cell, usize)>,
}

impl Highlight {
    /// Half-open column runs for painting and copying. Only the transcript
    /// has entry gutters. Its empty separators start at the left edge.
    pub fn runs(
        self,
        rows: &[String],
        width: usize,
        bottom: usize,
    ) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        let (start, end) = self.cells;
        (start.row..=end.row).filter_map(move |row| {
            let gutter = if row < bottom && row < rows.len() {
                row_gutter(rows, row)
            } else {
                0
            };
            let from = if row == start.row { start.column } else { 0 };
            let to = if row == end.row {
                end.column + 1
            } else {
                width
            };
            let from = from.max(gutter).max(self.inset);
            let to = to.min(width.saturating_sub(self.inset));
            (from < to).then_some((row, from, to))
        })
    }

    /// The renderer joins continuations of a single text node and restores
    /// spaces elided by wrapping. Independently drawn rows (including draft
    /// rows) keep their line breaks (chunk-jejvrp4j.js Ih, Fh, wx).
    pub fn text(
        self,
        rows: &[String],
        width: usize,
        bottom: usize,
        wraps: &[(usize, usize)],
        below: &[String],
    ) -> String {
        let mut out = String::new();
        let scrolled_off = self.scrolled_off.into_iter().flat_map(|(start, end)| {
            let last = Cell {
                row: end.saturating_sub(1),
                column: width,
            };
            Self {
                cells: (start, last),
                ..self
            }
            .runs(rows, width, bottom)
        });
        let runs = scrolled_off.chain(self.runs(rows, width, bottom));
        for (i, (row, from, to)) in runs.enumerate() {
            let text = if row < bottom {
                rows.get(row)
            } else {
                below.get(row - bottom)
            };
            if i > 0 {
                if let Some(spaces) = wraps
                    .binary_search_by_key(&row, |w| w.0)
                    .ok()
                    .filter(|_| row < bottom)
                    .map(|j| wraps[j].1)
                {
                    out.extend(std::iter::repeat_n(' ', spaces));
                } else {
                    out.push('\n');
                }
            }
            let mut column = 0;
            let start = out.len();
            for grapheme in text.map_or("", String::as_str).graphemes(true) {
                if column >= to {
                    break;
                }
                if column >= from {
                    out.push_str(grapheme);
                }
                column += wrap::cells(grapheme);
            }
            out.truncate(start + out[start..].trim_end().len());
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
pub(super) fn row_gutter(rows: &[String], index: usize) -> usize {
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
                (text.clone(), row_gutter(rows, cell.row))
            });
            self.start(cell, UNSCROLLED, at, screen, 0, line);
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
                .text(rows, self.screen.0, rows.len(), &[], &[])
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
            inset: 0,
            below: false,
            top: 0,
            scrolled_off: None,
        }
        .runs(rows, width, rows.len())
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
    /// scrolls one row and holds the focus on the edge row, at the first or last cell
    /// (chunk-7efwbsvy.js `so`, its `focus.row<=top` and `focus.row>=bottom`; chunk-jejvrp4j.js
    /// `vx` keeps such a focus on the edge row at that cell).
    #[test]
    fn a_vertical_shift_brings_a_focus_scrolled_out_of_view_to_the_edge() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(30, 8), at, &rows, (120, 40));
        selection.drag(cell(5, 7));
        assert!(selection.lift());
        assert_eq!(selection.extend("selection:extendUp", 12, 20, 40), Some(11));
        assert_eq!(selection.range(after(11)), Some((cell(11, 0), cell(30, 8))));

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
    /// reads the focus `vx` left there); a move that goes nowhere keeps the selection as it was.
    #[test]
    fn a_horizontal_shift_starts_from_the_edge_a_scrolled_focus_is_held_at() {
        let (rows, at) = (rows(), Instant::now());
        let mut selection = Selection::default();
        selection.press(cell(30, 8), at, &rows, (120, 40));
        selection.drag(cell(5, 7));
        assert!(selection.lift());
        assert_eq!(
            selection.extend("selection:extendLeft", 12, 20, 40),
            Some(12)
        );
        assert_eq!(selection.range(after(12)), Some((cell(5, 7), cell(30, 8))));
        assert_eq!(
            selection.extend("selection:extendRight", 12, 20, 40),
            Some(12)
        );
        assert_eq!(selection.range(after(12)), Some((cell(12, 1), cell(30, 8))));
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
