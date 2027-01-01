//! Joined emoji on the Windows console. A frame gives an emoji sequence with a zero-width joiner
//! two cells, as the comparator counts it; conhost draws the joiner in a cell of its own and each
//! character after it beside it. Written cell by cell, a frame would leave that tail on screen
//! where the comparator's row shows blank cells or the next character
//! (fixtures/terminal/header-emoji-and-combining-paths-120x40.json: no joiner or laptop on the
//! emoji rows).
//!
//! A flag, a pair of regional indicators, takes two cells in a frame, and conpty sends a row it
//! repaints from its first cell as one run of text. Written cell by cell, a row that showed a
//! flag would be repainted from the changed cells only when it changes, and what follows the
//! flag would stand where the frame put it; the comparator repaints such a row whole, and the
//! text after its flag follows the flag's cells directly on the harness's screen
//! (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json, cellsOnScreen). A row
//! that shows or showed a flag is therefore written whole when it changes, unless it was blank
//! before the frame: then its changed cells are all it shows, and its blanks are left unwritten,
//! as they were before, since conhost gives a combining mark and a skin tone cells of their own
//! and a blank written after either lands on what follows it (on the emo-short header row of
//! header-emoji-and-combining-paths-120x40.json it erased the flag and the thumb's tone).
//!
//! A row of the frame below a row that shows a flag, after it showed cells, is written whole as
//! well: the capture shows the rows under a flag that ends at the right edge shifted, and the
//! comparator's draft row there holds none of the draft's earlier cells
//! (fixtures/terminal/editor-hint-graphemes-120x40.json, eh-flag).
//!
//! A row the frame leaves blank, after it showed cells, is written whole as well. The comparator
//! erases such a row in line, and conhost sends the erased row on as one run of spaces from its
//! first cell, as it sends a row of blank cells written whole
//! (fixtures/terminal/reply-frame-blank-rows-120x40.json: the reply frame's spinner row as
//! `ESC[35;1H` and 120 spaces). Where the harness showed such a row shifted after a flag row, a
//! cell blank in both frames would otherwise keep what the shift put there, and the fixture's
//! transcript shows none of the draft's cells after the reply's frame. With nothing left on the
//! row, no blank can land on what follows a combining mark or a skin tone.
//!
//! Where the tail runs past the row's end, the comparator's hint row shows the joiner in the
//! emoji's cell, blank cells after it and no wrap (fixtures/terminal/editor-hint-graphemes-120x40.json,
//! eh-zwj): the sequence is sent up to its joiner, when the frame shows nothing in the joiner's
//! cell.
//!
//! A space that U+FE0F joins to the next character is written as the space alone. The
//! comparator's frame keeps the selector in the space's cell and its writer sends the space
//! without it; conhost gives the selector a cell of its own, so a full row that held one pushed
//! its last cell onto the next row (fixtures/terminal/reply-line-end-spaces.json,
//! joined-space-after-full-row and joined-space-before-long-word-80-b).
//!
//! A space that a skin tone modifier joins is written as the space, and the modifier in the two
//! cells after it, after a move to them: the frame keeps the modifier in the space's cell, and
//! written on after the space, conhost joined it to that space and the row showed blank cells
//! where the comparator's row shows the modifier in two
//! (fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, space-mod-1f3fb).
//!
use std::collections::{BTreeMap, BTreeSet};
use std::io;

use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::{Buffer, Cell, CellDiffOption, CellWidth};
use ratatui::layout::{Position, Size};
use ratatui::{CompletedFrame, Frame, Terminal};
use unicode_width::UnicodeWidthStr;

use super::draft;
use super::terminal::{Console, CursorQuery};

const JOINER: char = '\u{200d}';

/// A backend that, right after it writes a joined emoji, writes blank cells over the cells the
/// console draws its tail in, and then writes again what the frame shows there; that writes
/// whole a row, not blank before, that shows or showed a flag or that the frame leaves blank;
/// and that writes a space U+FE0F joins without the selector.
pub struct Joined<B> {
    inner: B,
    cursor_query: Option<CursorQuery>,
    /// What the frames drawn since the screen was last cleared show, by row and column, without
    /// their blank cells.
    shown: BTreeMap<(u16, u16), Cell>,
}

impl<B> Joined<B> {
    pub fn new(inner: B) -> Joined<B> {
        Joined {
            inner,
            cursor_query: None,
            shown: BTreeMap::new(),
        }
    }

    /// Inline viewports ask for the cursor position at startup and on resize.
    pub(super) fn inline(mut self, console: &Console) -> Self {
        self.cursor_query = CursorQuery::for_console(console);
        self
    }

    /// Records `cell` as shown at `x`, `y`, over the cells a wide one covers.
    fn remember(&mut self, x: u16, y: u16, cell: &Cell) {
        for covered in 1..cells(cell.symbol()) {
            self.shown.remove(&(y, x.saturating_add(covered)));
        }
        match *cell == Cell::EMPTY {
            true => self.shown.remove(&(y, x)),
            false => self.shown.insert((y, x), cell.clone()),
        };
    }

    /// The rows among `rows` whose shown cells hold a flag, or with `any`, any cell.
    fn showing(&self, rows: &BTreeSet<u16>, any: bool) -> BTreeSet<u16> {
        self.shown
            .iter()
            .filter(|((y, _), cell)| rows.contains(y) && (any || flag(cell.symbol())))
            .map(|((y, _), _)| *y)
            .collect()
    }
}

/// Whether `symbol` holds a regional indicator.
fn flag(symbol: &str) -> bool {
    symbol
        .chars()
        .any(|c| ('\u{1f1e6}'..='\u{1f1ff}').contains(&c))
}

/// Whether `symbol` starts with a skin tone modifier.
fn modifier(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .is_some_and(|c| ('\u{1f3fb}'..='\u{1f3ff}').contains(&c))
}

/// Whether `symbol` is a space a skin tone modifier joins.
fn toned_space(symbol: &str) -> bool {
    symbol.strip_prefix(' ').is_some_and(modifier)
}

/// The cells the frame gives `symbol`.
fn cells(symbol: &str) -> u16 {
    u16::try_from(symbol.width()).unwrap_or(u16::MAX)
}

/// The cells past its own that the console draws `symbol` in: for a sequence with a zero-width
/// joiner, one for each joiner and its own width for each other character, less the cells the
/// frame gives the sequence.
fn tail(symbol: &str) -> u16 {
    if !symbol.contains(JOINER) {
        return 0;
    }
    let drawn: usize = symbol
        .chars()
        .map(|c| match c {
            JOINER => 1,
            c => draft::cells(c),
        })
        .sum();
    u16::try_from(drawn)
        .unwrap_or(u16::MAX)
        .saturating_sub(cells(symbol))
}

/// `cell` with only the characters of its joined sequence that the console draws in the `room`
/// cells left on the row: the comparator's row keeps the joiner after the last character that
/// fits and nothing of the rest (fixtures/terminal/editor-hint-graphemes-120x40.json, eh-zwj).
fn within(mut cell: Cell, room: u16) -> Cell {
    if !cell.symbol().contains(JOINER) {
        return cell;
    }
    let mut used = 0;
    let kept: String = cell
        .symbol()
        .chars()
        .take_while(|&c| {
            used += match c {
                JOINER => 1,
                c => draft::cells(c),
            };
            used <= usize::from(room)
        })
        .collect();
    if !kept.is_empty() {
        cell.set_symbol(&kept);
    }
    cell
}

/// Marks each cell that a wide one of `frame` covers. A frame's changes are found by comparing it
/// with the last one, where a covered cell holds what it will hold once nothing covers it, its
/// style included; marked, it differs then and is written.
pub(super) fn mark_covered(frame: &mut Buffer) {
    let mut covered = 0;
    for cell in &mut frame.content {
        if covered > 0 {
            cell.set_diff_option(CellDiffOption::AlwaysUpdate);
            covered -= 1;
        } else {
            covered = cell.cell_width().saturating_sub(1);
        }
    }
}

/// [`Terminal::draw`], with the frame's covered cells marked. Every frame of a `Terminal` is drawn
/// through this.
pub(super) fn draw_frame<B: Backend>(
    terminal: &mut Terminal<B>,
    render: impl FnOnce(&mut Frame),
) -> Result<CompletedFrame<'_>, B::Error> {
    terminal.draw(|frame| {
        render(frame);
        mark_covered(frame.buffer_mut());
    })
}

/// The changed cells of a frame by row and column, without those a wide one of them covers.
fn frame_cells<'a>(
    content: impl Iterator<Item = (u16, u16, &'a Cell)>,
) -> BTreeMap<(u16, u16), Cell> {
    let mut frame: BTreeMap<_, _> = content.map(|(x, y, cell)| ((y, x), cell.clone())).collect();
    let covered: BTreeSet<(u16, u16)> = frame
        .iter()
        .flat_map(|(&(y, x), cell)| {
            (1..cells(cell.symbol())).map(move |n| (y, x.saturating_add(n)))
        })
        .collect();
    frame.retain(|at, _| !covered.contains(at));
    frame
}

/// `cell` as the console is sent it: a space U+FE0F joins without the selector.
fn sent(mut cell: Cell) -> Cell {
    if cell.symbol().starts_with(' ') && cell.symbol().contains('\u{fe0f}') {
        let symbol = cell.symbol().replace('\u{fe0f}', "");
        cell.set_symbol(&symbol);
    }
    cell
}

/// Erases a fullscreen viewport and forgets its last frame. `Terminal::clear` would also ask the
/// console where its cursor is, and the answer arrives in the input the shell's key reader takes.
/// Call it between frames only.
pub(super) fn erase<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    terminal.backend_mut().clear_region(ClearType::All)?;
    // Between frames the buffer being filled is blank, so this leaves both blank.
    terminal.swap_buffers();
    Ok(())
}

impl<B: Backend<Error = io::Error>> Backend for Joined<B> {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let mut pending = frame_cells(content);
        let rows: BTreeSet<u16> = pending.keys().map(|(y, _)| *y).collect();
        let drawn = self.showing(&rows, true);
        let mut whole = self.showing(&rows, false);
        for (&(y, x), cell) in &pending {
            self.remember(x, y, cell);
        }
        let flags = self.showing(&rows, false);
        whole.extend(&flags);
        let still = self.showing(&rows, true);
        whole.extend(rows.difference(&still));
        // The rows the frame changes below a row that shows a flag are written whole as well.
        if let Some(first) = flags.first().copied() {
            whole.extend(rows.range(first.saturating_add(1)..));
        }
        whole.retain(|y| drawn.contains(y));
        let columns = self.inner.size()?.width;
        for y in whole {
            let mut x = 0;
            while x < columns {
                let cell = pending
                    .entry((y, x))
                    .or_insert_with(|| self.shown.get(&(y, x)).cloned().unwrap_or(Cell::EMPTY));
                x = x.saturating_add(cells(cell.symbol()).max(1));
            }
        }
        let mut written = Vec::with_capacity(pending.len());
        while let Some(((y, x), cell)) = pending.pop_first() {
            // A blank in the cells of a space a skin tone modifier joins would erase the
            // modifier the console shows there.
            let toned =
                self.shown
                    .range((y, 0)..(y, x))
                    .next_back()
                    .is_some_and(|((_, column), shown)| {
                        toned_space(shown.symbol())
                            && column.saturating_add(cells(shown.symbol())) > x
                    });
            if toned && cell == Cell::EMPTY {
                continue;
            }
            let from = x.saturating_add(cells(cell.symbol()));
            let end = from.saturating_add(tail(cell.symbol()));
            let mut to = end.min(columns);
            // With room beyond an occupied joiner cell, the console takes the full
            // sequence before the frame restores that cell. At the last column even
            // an occupied joiner cell needs the cut.
            let mut sent_cell = cell;
            if end > columns
                && (from.saturating_add(1) >= columns || !self.shown.contains_key(&(y, from)))
            {
                sent_cell = within(sent_cell, columns.saturating_sub(x));
                // Cut at the row's end: past the last cell the frame shows on the row the
                // joiner keeps its cell.
                to = self
                    .shown
                    .range((y, from.min(columns))..(y, columns))
                    .next_back()
                    .map_or(from, |((_, column), shown)| {
                        column.saturating_add(cells(shown.symbol()).max(1))
                    })
                    .min(to);
            }
            match sent_cell.symbol().strip_prefix(' ') {
                // A space a skin tone modifier joins: the space, and the modifier in the cell
                // after it.
                Some(rest) if toned_space(sent_cell.symbol()) => {
                    let mut tone = sent_cell.clone();
                    tone.set_symbol(rest);
                    let mut space = sent_cell;
                    space.set_symbol(" ");
                    written.push((x, y, space));
                    written.push((x.saturating_add(1), y, tone));
                }
                _ => written.push((x, y, sent(sent_cell))),
            }
            for column in from..to {
                written.push((column, y, Cell::EMPTY));
                if let Some(shown) = self.shown.get(&(y, column)) {
                    pending.entry((y, column)).or_insert_with(|| shown.clone());
                }
            }
        }
        // A skin tone modifier starts a write of its own, so that the console does not join it to
        // the space before it.
        let mut start = 0;
        for end in 1..=written.len() {
            if end == written.len() || modifier(written[end].2.symbol()) {
                self.inner.draw(
                    written[start..end]
                        .iter()
                        .map(|(x, y, cell)| (*x, *y, cell)),
                )?;
                start = end;
            }
        }
        Ok(())
    }

    fn append_lines(&mut self, n: u16) -> io::Result<()> {
        self.shown.clear();
        self.inner.append_lines(n)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        let _guard = self.cursor_query.as_ref().map(CursorQuery::lock);
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.shown.clear();
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        self.shown.clear();
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        self.inner.size()
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::input::tui::tests::TestBackend;
    use ratatui::style::{Color, Style};
    use ratatui::text::Line;

    /// A backend that records what it is asked to write, in order.
    struct Recorder {
        written: Vec<(u16, u16, String)>,
        columns: u16,
        cursor_queries: usize,
    }

    impl Backend for Recorder {
        type Error = io::Error;

        fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
        where
            I: Iterator<Item = (u16, u16, &'a Cell)>,
        {
            for (x, y, cell) in content {
                self.written.push((x, y, cell.symbol().to_owned()));
            }
            Ok(())
        }
        fn hide_cursor(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn show_cursor(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn get_cursor_position(&mut self) -> io::Result<Position> {
            self.cursor_queries += 1;
            Ok(Position::new(0, 0))
        }
        fn set_cursor_position<P: Into<Position>>(&mut self, _: P) -> io::Result<()> {
            Ok(())
        }
        fn clear(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn clear_region(&mut self, _: ClearType) -> io::Result<()> {
            Ok(())
        }
        fn size(&self) -> io::Result<Size> {
            Ok(Size::new(self.columns, 4))
        }
        fn window_size(&mut self) -> io::Result<WindowSize> {
            Ok(WindowSize {
                columns_rows: Size::new(self.columns, 4),
                pixels: Size::new(0, 0),
            })
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn joined(columns: u16) -> Joined<Recorder> {
        Joined::new(Recorder {
            written: Vec::new(),
            columns,
            cursor_queries: 0,
        })
    }

    /// Draws `cells` and returns what the inner backend was asked to write.
    fn draw(backend: &mut Joined<Recorder>, cells: &[(u16, &str)]) -> Vec<(u16, String)> {
        let cells: Vec<(u16, Cell)> = cells
            .iter()
            .map(|(x, symbol)| {
                let mut cell = Cell::EMPTY;
                cell.set_symbol(symbol);
                (*x, cell)
            })
            .collect();
        backend.inner.written.clear();
        backend
            .draw(cells.iter().map(|(x, cell)| (*x, 1, cell)))
            .unwrap();
        backend
            .inner
            .written
            .iter()
            .map(|(x, y, symbol)| {
                assert_eq!(*y, 1);
                (*x, symbol.clone())
            })
            .collect()
    }

    fn cells_of(list: &[(u16, &str)]) -> Vec<(u16, String)> {
        list.iter().map(|(x, s)| (*x, (*s).to_owned())).collect()
    }

    const WOMAN: &str = "\u{1f469}\u{200d}\u{1f4bb}";

    #[test]
    fn a_space_a_skin_tone_joins_is_written_apart_and_its_cells_are_kept() {
        // fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, space-mod-1f3fb.
        let mut backend = joined(10);
        let written = draw(&mut backend, &[(1, " \u{1f3fb}")]);
        assert_eq!(written, cells_of(&[(1, " "), (2, "\u{1f3fb}")]));
        let written = draw(&mut backend, &[(2, " "), (3, " "), (5, "x")]);
        assert_eq!(written, cells_of(&[(5, "x")]));
    }

    #[test]
    fn the_tail_is_the_joiner_and_what_follows_it_past_two_cells() {
        assert_eq!(tail(WOMAN), 3);
        assert_eq!(tail("e\u{301}"), 0);
        assert_eq!(tail("\u{1f44d}\u{1f3fd}"), 0);
        assert_eq!(tail("\u{1f1ef}\u{1f1f5}"), 0);
        assert_eq!(tail("a"), 0);
    }

    #[test]
    fn blanks_follow_a_joined_emoji_before_the_cells_drawn_there() {
        // emo-short: the woman, a space, e with its mark and the thumb (the flag between them
        // would have the row written whole).
        let mut backend = joined(20);
        let written = draw(
            &mut backend,
            &[(3, WOMAN), (6, "e\u{301}"), (8, "\u{1f44d}\u{1f3fd}")],
        );
        assert_eq!(
            written,
            cells_of(&[
                (3, WOMAN),
                (5, " "),
                (6, " "),
                (7, " "),
                (6, "e\u{301}"),
                (8, "\u{1f44d}\u{1f3fd}"),
            ])
        );
    }

    #[test]
    fn a_tail_over_cells_already_shown_writes_them_again() {
        let mut backend = joined(20);
        draw(&mut backend, &[(5, "a"), (6, "\u{6f22}"), (8, "b")]);
        // Only the emoji changed; 'a' and the wide character under its tail come back, the
        // cell the wide one covers is left to it, and 'b' past the tail is not written.
        let written = draw(&mut backend, &[(3, WOMAN)]);
        assert_eq!(
            written,
            cells_of(&[
                (3, WOMAN),
                (5, " "),
                (6, " "),
                (7, " "),
                (5, "a"),
                (6, "\u{6f22}"),
            ])
        );
    }

    const FLAG: &str = "\u{1f1ef}\u{1f1f5}";

    #[test]
    fn a_row_that_shows_or_showed_a_flag_is_written_whole_when_it_changes() {
        // fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json: conpty sends a
        // row as one run from its first cell when all of it was written, as the comparator
        // writes its rows; the capture then shows the text after a flag right after its cell.
        // On a blank row only the cells drawn are written
        // (header-emoji-and-combining-paths-120x40.json, emo-short).
        let mut backend = joined(8);
        let written = draw(&mut backend, &[(0, "c"), (2, FLAG), (5, "d")]);
        assert_eq!(written, cells_of(&[(0, "c"), (2, FLAG), (5, "d")]));
        let mut other = joined(4);
        draw(&mut other, &[(0, "a")]);
        let written = draw(&mut other, &[(1, FLAG)]);
        assert_eq!(written, cells_of(&[(0, "a"), (1, FLAG), (3, " ")]));
        // Only the cursor's cell changed; the whole row is written, the flag's second cell
        // left to it.
        let written = draw(&mut backend, &[(6, "x")]);
        assert_eq!(
            written,
            cells_of(&[
                (0, "c"),
                (1, " "),
                (2, FLAG),
                (4, " "),
                (5, "d"),
                (6, "x"),
                (7, " "),
            ])
        );
        // The row no longer holds the flag: it is written whole once more, then by its changes.
        let written = draw(&mut backend, &[(2, " "), (3, " ")]);
        assert_eq!(written.len(), 8);
        assert_eq!(written[2], (2, " ".to_owned()));
        let written = draw(&mut backend, &[(6, "y")]);
        assert_eq!(written, cells_of(&[(6, "y")]));
    }

    #[test]
    fn a_row_the_frame_leaves_blank_is_written_whole() {
        // emoji-sequences-draft-transcript-header-120x40.json, transcript: the reply's frame
        // shows none of the draft's cells. Conhost sends the comparator's erased row as a whole
        // row of spaces (reply-frame-blank-rows-120x40.json); written by its changed cells, a row
        // the capture showed shifted after a flag row kept the cell its frame left unwritten.
        let mut backend = joined(8);
        draw(
            &mut backend,
            &[(2, "e"), (4, "\u{1f44d}\u{1f3fd}"), (7, "f")],
        );
        let written = draw(&mut backend, &[(2, " "), (4, " "), (5, " "), (7, " ")]);
        assert_eq!(
            written,
            (0..8).map(|x| (x, " ".to_owned())).collect::<Vec<_>>()
        );
        // A row that keeps a cell is written by its changes, and a blank row by its own cells.
        draw(&mut backend, &[(2, "a"), (5, "b")]);
        let written = draw(&mut backend, &[(5, " ")]);
        assert_eq!(written, cells_of(&[(5, " ")]));
        let mut other = joined(8);
        let written = draw(&mut other, &[(3, " ")]);
        assert_eq!(written, cells_of(&[(3, " ")]));
    }

    #[test]
    fn a_space_u_fe0f_joins_is_written_without_it() {
        // reply-line-end-spaces.json, joined-space-after-full-row and
        // joined-space-before-long-word-80-b: the comparator's frame keeps U+FE0F with the space
        // before it and its writer sends the space alone. Conhost gives the selector a cell of
        // its own, so a full row that held it pushed its last cell onto the next row.
        let mut backend = joined(8);
        let written = draw(&mut backend, &[(0, "a"), (1, " \u{fe0f}"), (2, "b")]);
        assert_eq!(written, cells_of(&[(0, "a"), (1, " "), (2, "b")]));
        // An emoji keeps its selector.
        let written = draw(&mut backend, &[(3, "\u{2764}\u{fe0f}")]);
        assert_eq!(written, cells_of(&[(3, "\u{2764}\u{fe0f}")]));
    }

    #[test]
    fn a_tail_ends_at_the_right_edge_and_a_clear_forgets_the_screen() {
        let mut backend = joined(10);
        draw(&mut backend, &[(9, "z")]);
        // The sequence is sent as far as the row holds it: the woman and the joiner
        // (fixtures/terminal/editor-hint-graphemes-120x40.json, eh-zwj).
        let cut = WOMAN.trim_end_matches(|c| c != JOINER);
        let written = draw(&mut backend, &[(7, WOMAN)]);
        assert_eq!(written, cells_of(&[(7, cut), (9, " "), (9, "z")]));
        backend.clear().unwrap();
        // Nothing is written over a tail past the last cell the frame shows on the row.
        let written = draw(&mut backend, &[(7, WOMAN)]);
        assert_eq!(written, cells_of(&[(7, cut)]));
    }

    #[test]
    fn a_tail_past_the_right_edge_keeps_the_joiner_beside_the_emoji() {
        // fixtures/terminal/editor-hint-graphemes-120x40.json, eh-zwj: the hint's woman ends two
        // cells before the edge, and the screen shows the joiner in her cell, the two cells after
        // her blank and no wrap; the laptop is not sent, and the blank cells are left alone.
        let mut backend = joined(120);
        let written = draw(&mut backend, &[(116, WOMAN)]);
        assert_eq!(written, cells_of(&[(116, "\u{1f469}\u{200d}")]));
        // A cell the frame shows there is written again over the joiner.
        let mut backend = joined(120);
        draw(&mut backend, &[(118, "z")]);
        let written = draw(&mut backend, &[(116, WOMAN)]);
        assert_eq!(
            written,
            cells_of(&[(116, WOMAN), (118, " "), (119, " "), (118, "z")])
        );
    }

    #[test]
    fn a_row_below_a_flag_row_of_the_same_frame_is_written_whole() {
        // fixtures/terminal/editor-hint-graphemes-120x40.json, eh-flag: the hint's flag ends at
        // the right edge, and the capture shows the rows under it shifted; the comparator's
        // draft row after Ctrl+J holds none of the draft's cells. Written by its changed cells,
        // the row kept the draft's last letter.
        let mut backend = joined(6);
        let cells = |list: &[(u16, u16, &str)]| -> Vec<(u16, u16, Cell)> {
            list.iter()
                .map(|(x, y, symbol)| {
                    let mut cell = Cell::EMPTY;
                    cell.set_symbol(symbol);
                    (*x, *y, cell)
                })
                .collect()
        };
        let first = cells(&[(0, 2, "a"), (1, 2, "b"), (2, 2, "c")]);
        backend
            .draw(first.iter().map(|(x, y, cell)| (*x, *y, cell)))
            .unwrap();
        backend.inner.written.clear();
        let second = cells(&[(4, 1, FLAG), (0, 2, "x"), (1, 2, " "), (2, 2, " ")]);
        backend
            .draw(second.iter().map(|(x, y, cell)| (*x, *y, cell)))
            .unwrap();
        let row: Vec<(u16, String)> = backend
            .inner
            .written
            .iter()
            .filter(|(_, y, _)| *y == 2)
            .map(|(x, _, symbol)| (*x, symbol.clone()))
            .collect();
        assert_eq!(
            row,
            cells_of(&[(0, "x"), (1, " "), (2, " "), (3, " "), (4, " "), (5, " ")])
        );
        // Without a flag above, the row is written by its changes.
        let mut backend = joined(6);
        backend
            .draw(first.iter().map(|(x, y, cell)| (*x, *y, cell)))
            .unwrap();
        backend.inner.written.clear();
        let third = cells(&[(4, 1, "z"), (0, 2, "x"), (1, 2, " "), (2, 2, " ")]);
        backend
            .draw(third.iter().map(|(x, y, cell)| (*x, *y, cell)))
            .unwrap();
        assert_eq!(backend.inner.written.len(), 4);
    }

    /// Renders `rows` one after the other and returns what each frame wrote.
    fn frames(rows: &[&str]) -> Vec<Vec<(u16, String)>> {
        let mut terminal = Terminal::new(joined(8)).unwrap();
        rows.iter()
            .map(|row| {
                terminal.backend_mut().inner.written.clear();
                draw_frame(&mut terminal, |frame| {
                    frame.render_widget(Line::raw(*row), frame.area());
                })
                .unwrap();
                let written = terminal.backend().inner.written.iter();
                written.map(|(x, _, symbol)| (*x, symbol.clone())).collect()
            })
            .collect()
    }

    #[test]
    fn a_cell_a_wide_character_leaves_is_written_again() {
        let narrowed = frames(&["\u{6f22}z", "a z"]);
        assert_eq!(narrowed[1], cells_of(&[(0, "a"), (1, " ")]));
        let moved = frames(&["z \u{6f22}y", "z\u{6f22} y"]);
        assert_eq!(moved[1], cells_of(&[(1, "\u{6f22}"), (3, " ")]));
    }

    #[test]
    fn a_cell_a_wide_character_covers_is_not_written() {
        let heart = "\u{2764}\u{fe0f}";
        let covered = frames(&["ab", heart]);
        assert_eq!(covered[1], cells_of(&[(0, heart)]));
    }

    #[test]
    fn a_cell_a_wide_character_leaves_keeps_its_style() {
        let mut terminal = Terminal::new(Joined::new(TestBackend::new(8, 1))).unwrap();
        for row in ["a\u{6f22}", "\u{6f22}"] {
            draw_frame(&mut terminal, |frame| {
                let area = frame.area();
                frame.render_widget(Line::raw(row), area);
                // As the shell's rows are styled: after the text, over the covered cells too.
                let grey = Style::new().bg(Color::Gray);
                frame.buffer_mut().set_style(area, grey);
            })
            .unwrap();
        }
        let screen = terminal.backend().inner.buffer();
        assert_eq!(screen[(2, 0)].bg, Color::Gray);
    }

    #[test]
    fn erasing_asks_for_no_cursor_position_and_the_next_frame_is_written_anew() {
        let mut terminal = Terminal::new(joined(8)).unwrap();
        let render = |frame: &mut ratatui::Frame| {
            frame.render_widget(Line::raw("a"), frame.area());
        };
        terminal.draw(render).unwrap();
        erase(&mut terminal).unwrap();
        terminal.backend_mut().inner.written.clear();
        terminal.draw(render).unwrap();
        assert_eq!(terminal.backend().inner.written, [(0, 0, "a".to_owned())]);
        assert_eq!(terminal.backend().inner.cursor_queries, 0);
    }
}
