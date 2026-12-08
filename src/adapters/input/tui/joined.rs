//! Joined emoji on the Windows console. A frame gives an emoji sequence with a zero-width joiner
//! two cells, as the comparator counts it; conhost draws the joiner in a cell of its own and each
//! character after it beside it. Written cell by cell, a frame would leave that tail on screen
//! where the comparator's row shows blank cells or the next character
//! (fixtures/terminal/header-emoji-and-combining-paths-120x40.json: no joiner or laptop on the
//! emoji rows).

use std::collections::BTreeMap;
use std::io;

use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};
use unicode_width::UnicodeWidthStr;

use super::draft;

const JOINER: char = '\u{200d}';

/// A backend that, right after it writes a joined emoji, writes blank cells over the cells the
/// console draws its tail in, and then writes again what the frame shows there.
pub struct Joined<B> {
    inner: B,
    /// What the frames drawn since the screen was last cleared show, by row and column, without
    /// their blank cells.
    shown: BTreeMap<(u16, u16), Cell>,
}

impl<B> Joined<B> {
    pub fn new(inner: B) -> Joined<B> {
        Joined {
            inner,
            shown: BTreeMap::new(),
        }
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

impl<B: Backend> Backend for Joined<B> {
    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let mut pending = BTreeMap::new();
        for (x, y, cell) in content {
            self.remember(x, y, cell);
            pending.insert((y, x), cell.clone());
        }
        let columns = self.inner.size()?.width;
        let mut written = Vec::with_capacity(pending.len());
        while let Some(((y, x), cell)) = pending.pop_first() {
            let from = x.saturating_add(cells(cell.symbol()));
            let to = from.saturating_add(tail(cell.symbol())).min(columns);
            written.push((x, y, cell));
            for column in from..to {
                written.push((column, y, Cell::EMPTY));
                if let Some(shown) = self.shown.get(&(y, column)) {
                    pending.entry((y, column)).or_insert_with(|| shown.clone());
                }
            }
        }
        self.inner
            .draw(written.iter().map(|(x, y, cell)| (*x, *y, cell)))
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

    /// A backend that records what it is asked to write, in order.
    struct Recorder {
        written: Vec<(u16, u16, String)>,
        columns: u16,
    }

    impl Backend for Recorder {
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
            Ok(Position::new(0, 0))
        }
        fn set_cursor_position<P: Into<Position>>(&mut self, _: P) -> io::Result<()> {
            Ok(())
        }
        fn clear(&mut self) -> io::Result<()> {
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
    fn a_row_that_holds_or_held_a_flag_is_written_whole() {
        // fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json: conpty sends a
        // row as one run from its first cell when all of it was written, as the comparator
        // writes its rows; the capture then shows the text after a flag right after its cell.
        let mut backend = joined(8);
        draw(&mut backend, &[(0, "c"), (2, FLAG), (5, "d")]);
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
    fn a_tail_ends_at_the_right_edge_and_a_clear_forgets_the_screen() {
        let mut backend = joined(10);
        draw(&mut backend, &[(9, "z")]);
        let written = draw(&mut backend, &[(7, WOMAN)]);
        assert_eq!(written, cells_of(&[(7, WOMAN), (9, " "), (9, "z")]));
        backend.clear().unwrap();
        let written = draw(&mut backend, &[(7, WOMAN)]);
        assert_eq!(written, cells_of(&[(7, WOMAN), (9, " ")]));
    }
}
