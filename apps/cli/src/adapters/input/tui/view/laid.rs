//! Rows of the transcript together with what a selection copies of them
//! (fixtures/terminal/copy-soft-wraps-120x40.json).

use super::wrap;
use crate::adapters::input::tui::selection::{Copying, Join};

/// Rows of the transcript and what a selection copies of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::adapters::input::tui) struct Laid {
    pub rows: Vec<String>,
    pub copying: Copying,
}

/// It reads as its rows.
impl std::ops::Deref for Laid {
    type Target = Vec<String>;

    fn deref(&self) -> &Vec<String> {
        &self.rows
    }
}

impl From<Vec<String>> for Laid {
    /// Rows that continue none and leave out the cells their glyph or indent says.
    fn from(rows: Vec<String>) -> Self {
        Self {
            rows,
            copying: Copying::default(),
        }
    }
}

impl Laid {
    /// `text` with each of its lines wrapped at `width` cells ([`wrap::hard`]), the first row
    /// after `first` and the others after `rest`. The rows a line wraps to continue it.
    pub fn wrapped(text: &str, width: usize, first: &str, rest: &str) -> Self {
        let mut laid = Self::default();
        for line in text.split('\n') {
            let first = if laid.rows.is_empty() { first } else { rest };
            laid.append(Self::pieces(line, wrap::hard(line, width), first, rest));
        }
        laid
    }

    /// The rows `pieces` that the line `line` was wrapped to, the first after `first` and the
    /// others, which continue it, after `rest`.
    pub fn pieces(line: &str, pieces: Vec<String>, first: &str, rest: &str) -> Self {
        let mut laid = Self::default();
        let left = wrap::left_out(line, &pieces);
        for (index, (piece, skipped)) in pieces.into_iter().zip(left).enumerate() {
            let prefix = if index == 0 { first } else { rest };
            if index > 0 {
                laid.join(skipped, wrap::cells(prefix));
            }
            laid.push(format!("{prefix}{piece}"));
        }
        laid
    }

    /// Notes that the row pushed next continues the last one, its text from `column`.
    pub fn join(&mut self, skipped: usize, column: usize) {
        let join = Join {
            trailing: 0,
            skipped,
            column,
        };
        self.copying.joins.push((self.rows.len(), join));
    }

    pub fn push(&mut self, row: String) {
        self.rows.push(row);
    }

    pub fn append(&mut self, other: Self) {
        self.copying.append(other.copying, self.rows.len(), 0);
        self.rows.extend(other.rows);
    }

    /// Every row is selected from its first cell, as a prompt's, a notice's and a call's are.
    pub fn selectable(mut self) -> Self {
        self.copying.gutters = (0..self.rows.len()).map(|row| (row, 0)).collect();
        self
    }

    /// [`Laid::selectable`] for the rows of a call, whose first names it with its input: the
    /// reference draws a call's bullet as text (chunk-cmp2kfjv.js `Ipe`), and that of any other
    /// row, such as '● Entered plan mode', where no selection takes it (chunk-mkqsfv3s.js `Qi`).
    pub fn selectable_call(self) -> Self {
        let call =
            |row: &String| row.starts_with("● ") && (row.contains('(') || row == "● Updated plan");
        if self.rows.first().is_some_and(call) {
            self.selectable()
        } else {
            self
        }
    }

    /// Puts an empty row before row `at`.
    pub fn insert_blank(&mut self, at: usize) {
        self.rows.insert(at, String::new());
        for (row, _) in &mut self.copying.joins {
            *row += usize::from(*row >= at);
        }
        for (row, _) in &mut self.copying.gutters {
            *row += usize::from(*row >= at);
        }
    }
}
