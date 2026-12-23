//! Which cells of an open question, permission or plan prompt choose which of its options
//! (f02-terminal-interaction R65; tests/fixtures/terminal/prompt-option-clicks-120x40.json).

use std::ops::Range;
use std::time::Duration;

use super::wrap;

/// A click on a prompt this new chooses nothing (chunk-158yfgs5.js `LVe`; chunk-jejvrp4j.js
/// `PUs`).
pub(super) const SETTLE: Duration = Duration::from_millis(300);

/// The cells of the options of an open prompt, as its rows drew them: for each, rows counted from
/// the panel's first, columns, and the option they choose.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Options(Vec<(Range<usize>, Range<usize>, usize)>);

impl Options {
    pub fn add(&mut self, rows: Range<usize>, columns: Range<usize>, option: usize) {
        self.0.push((rows, columns, option));
    }

    /// The choice `option` of a permission prompt on a screen `width` columns wide. The prompt
    /// keeps a blank column at each edge of the screen, which is no cell of a choice
    /// (chunk-9z2md7fs.js `Vl`, `paddingX`).
    pub fn add_choice(&mut self, rows: Range<usize>, width: usize, option: usize) {
        self.add(rows, 1..width.saturating_sub(1), option);
    }

    /// Follows the panel's rows when its first `hidden` rows are cut.
    pub fn cut(&mut self, hidden: usize) {
        for (rows, ..) in &mut self.0 {
            *rows = rows.start.saturating_sub(hidden)..rows.end.saturating_sub(hidden);
        }
    }

    /// Ends every option's cells with the widest of `list`, the rows of the list they are in:
    /// the reference's list is no wider than that.
    pub fn end_with(&mut self, list: &[String]) {
        let end = list.iter().map(|row| wrap::cells(row.trim_end())).max();
        for (_, columns, _) in &mut self.0 {
            columns.end = columns.end.min(end.unwrap_or(0));
        }
    }

    /// The option drawn on the panel's cell at `row` and `column`.
    pub fn at(&self, (row, column): (usize, usize)) -> Option<usize> {
        self.0
            .iter()
            .find(|(rows, columns, _)| rows.contains(&row) && columns.contains(&column))
            .map(|&(.., option)| option)
    }
}
