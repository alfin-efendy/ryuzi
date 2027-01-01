//! The inline viewport of the launch screens, below the shell's text on the main screen. Ratatui's
//! `Terminal` takes such a viewport to the top row and clears the whole screen when the terminal
//! narrows, and asks for the cursor position to clear it; this one stays where the cursor puts it
//! and erases only from its own top down.
use ratatui::backend::{Backend, ClearType};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect, Size};

use super::joined::mark_covered;

pub(super) struct Inline<B: Backend> {
    backend: B,
    /// The rows asked for; a lower terminal gets fewer.
    height: u16,
    terminal: Size,
    area: Rect,
    /// What the last frame shows, blank after an erase.
    shown: Buffer,
    /// Where the cursor was last left, which gives its row in the viewport after a resize.
    cursor: Position,
    hidden_cursor: bool,
}

impl<B: Backend> Inline<B> {
    /// A viewport of `height` rows from the cursor's row down.
    pub(super) fn new(mut backend: B, height: u16) -> Result<Self, B::Error> {
        let terminal = backend.size()?;
        let (area, cursor) = place(&mut backend, height, terminal, 0)?;
        Ok(Self {
            backend,
            height,
            terminal,
            area,
            shown: Buffer::empty(area),
            cursor,
            hidden_cursor: false,
        })
    }

    pub(super) fn area(&self) -> Rect {
        self.area
    }

    pub(super) fn size(&self) -> Result<Size, B::Error> {
        self.backend.size()
    }

    /// Writes what `render` changes, at the terminal's size now, and hides the cursor.
    pub(super) fn draw(&mut self, render: impl FnOnce(Rect, &mut Buffer)) -> Result<(), B::Error> {
        let terminal = self.backend.size()?;
        if terminal != self.terminal {
            let row = self.cursor.y.saturating_sub(self.area.y);
            self.area = place(&mut self.backend, self.height, terminal, row)?.0;
            self.erase()?;
            self.terminal = terminal;
        }
        let mut next = Buffer::empty(self.area);
        render(self.area, &mut next);
        mark_covered(&mut next);
        let mut last = None;
        let changes = self.shown.diff_iter(&next);
        self.backend
            .draw(changes.inspect(|&(x, y, _)| last = Some(Position { x, y })))?;
        self.cursor = last.unwrap_or(self.cursor);
        self.backend.hide_cursor()?;
        self.hidden_cursor = true;
        self.shown = next;
        self.backend.flush()
    }

    /// Erases from the viewport's top down and forgets the last frame.
    pub(super) fn erase(&mut self) -> Result<(), B::Error> {
        // First, so that a failed call leaves no frame of another area.
        self.shown = Buffer::empty(self.area);
        self.backend.set_cursor_position(self.area.as_position())?;
        self.backend.clear_region(ClearType::AfterCursor)
    }

    pub(super) fn set_cursor_position(&mut self, position: Position) -> Result<(), B::Error> {
        self.backend.set_cursor_position(position)?;
        self.cursor = position;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn backend(&self) -> &B {
        &self.backend
    }

    #[cfg(test)]
    pub(super) fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
}

impl<B: Backend> Drop for Inline<B> {
    fn drop(&mut self) {
        if self.hidden_cursor {
            if let Err(error) = self.backend.show_cursor() {
                eprintln!("Failed to show the cursor: {error}");
            }
        }
    }
}

/// The area of a viewport whose `row` the cursor is on, and the cursor's position: lines are
/// appended when the viewport would pass the bottom, which scrolls the screen up.
fn place<B: Backend>(
    backend: &mut B,
    height: u16,
    terminal: Size,
    row: u16,
) -> Result<(Rect, Position), B::Error> {
    let cursor = backend.get_cursor_position()?;
    let below = height.saturating_sub(row).saturating_sub(1);
    backend.append_lines(below)?;
    let free = terminal.height.saturating_sub(cursor.y).saturating_sub(1);
    let top = cursor
        .y
        .saturating_sub(below.saturating_sub(free))
        .saturating_sub(row);
    let area = Rect::new(0, top, terminal.width, height.min(terminal.height));
    Ok((area, cursor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::input::tui::tests::TestBackend;
    use ratatui::buffer::Cell;
    use ratatui::widgets::{Paragraph, Widget};

    /// A 20x10 terminal with a `$` of the shell on the top row and a viewport of 4 rows at `row`,
    /// drawn once with its last cell on the viewport's second row.
    fn drawn(row: u16) -> Inline<TestBackend> {
        let mut backend = TestBackend::new(20, 10);
        let mut shell = Cell::EMPTY;
        shell.set_symbol("$");
        backend.draw([(0, 0, &shell)].into_iter()).unwrap();
        backend.set_cursor_position((0, row)).unwrap();
        let mut terminal = Inline::new(backend, 4).unwrap();
        terminal.draw(dialog).unwrap();
        terminal
    }

    fn dialog(area: Rect, buffer: &mut Buffer) {
        Paragraph::new("dialog\nrows").render(area, buffer);
    }

    /// The top row of the viewport, whose rows are on the screen below the shell's `$`.
    fn top(terminal: &Inline<TestBackend>) -> u16 {
        let screen = terminal.backend().buffer();
        let top = terminal.area().y;
        assert_eq!(screen[(0, top)].symbol(), "d");
        assert_eq!(screen[(0, top + 1)].symbol(), "r");
        top
    }

    #[test]
    fn a_new_width_keeps_the_viewport_where_it_is() {
        for width in [15, 25] {
            let mut terminal = drawn(3);
            // The cursor is on the row of the last cell written, as a console reports it.
            terminal.backend_mut().set_cursor_position((0, 4)).unwrap();
            terminal.backend_mut().resize(width, 10);
            terminal.draw(dialog).unwrap();
            assert_eq!(top(&terminal), 3, "{width}");
            assert_eq!(terminal.backend().buffer()[(0, 0)].symbol(), "$");
        }
    }

    #[test]
    fn a_lower_terminal_moves_the_viewport_up() {
        let mut terminal = drawn(5);
        terminal.backend_mut().set_cursor_position((0, 6)).unwrap();
        terminal.backend_mut().resize(20, 7);
        terminal.draw(dialog).unwrap();
        assert_eq!(top(&terminal), 3);
        // The two appended lines scrolled the shell's row off the screen, into its history.
        assert_eq!(terminal.backend().scrollback()[(0, 0)].symbol(), "$");
    }

    /// The Transfer dialog erases before it draws at the new size: the cursor is then on the
    /// viewport's top, so the viewport moves up by the row it was on.
    #[test]
    fn a_draw_after_an_erase_takes_the_cursor_for_the_row_it_was_on() {
        let mut terminal = drawn(3);
        terminal.backend_mut().resize(15, 10);
        terminal.erase().unwrap();
        terminal.draw(dialog).unwrap();
        assert_eq!(top(&terminal), 2);
        assert_eq!(terminal.backend().buffer()[(0, 0)].symbol(), "$");
    }
}
