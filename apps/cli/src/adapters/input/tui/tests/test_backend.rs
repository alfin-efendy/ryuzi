//! Ratatui's memory backend with the console's error type, which the shell asks of a backend.
use ratatui::backend::{Backend, ClearType, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};
use std::io;
use std::ops::{Deref, DerefMut};

pub(in crate::adapters::input::tui) struct TestBackend(ratatui::backend::TestBackend);

impl TestBackend {
    pub(in crate::adapters::input::tui) fn new(width: u16, height: u16) -> TestBackend {
        TestBackend(ratatui::backend::TestBackend::new(width, height))
    }
}

impl Deref for TestBackend {
    type Target = ratatui::backend::TestBackend;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for TestBackend {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// The memory backend's calls cannot fail.
fn ok<T>(result: Result<T, std::convert::Infallible>) -> io::Result<T> {
    result.map_err(|never| match never {})
}

impl Backend for TestBackend {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        ok(self.0.draw(content))
    }
    fn append_lines(&mut self, n: u16) -> io::Result<()> {
        ok(self.0.append_lines(n))
    }
    fn hide_cursor(&mut self) -> io::Result<()> {
        ok(self.0.hide_cursor())
    }
    fn show_cursor(&mut self) -> io::Result<()> {
        ok(self.0.show_cursor())
    }
    fn get_cursor_position(&mut self) -> io::Result<Position> {
        ok(self.0.get_cursor_position())
    }
    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        ok(self.0.set_cursor_position(position))
    }
    fn clear(&mut self) -> io::Result<()> {
        ok(self.0.clear())
    }
    fn clear_region(&mut self, region: ClearType) -> io::Result<()> {
        ok(self.0.clear_region(region))
    }
    fn size(&self) -> io::Result<Size> {
        ok(self.0.size())
    }
    fn window_size(&mut self) -> io::Result<WindowSize> {
        ok(self.0.window_size())
    }
    fn flush(&mut self) -> io::Result<()> {
        ok(self.0.flush())
    }
}
