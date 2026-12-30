//! Which cells of an open prompt or of a command's dialog choose which of its options
//! (f02-terminal-interaction R22 and R65; tests/fixtures/terminal/prompt-option-clicks-120x40.json,
//! dialog-option-clicks-120x40.json and permissions-answer-clicks-120x40.json).

use std::ops::Range;
use std::time::Duration;

use super::wrap;

/// A click on a prompt this new chooses nothing (chunk-158yfgs5.js `LVe`; chunk-jejvrp4j.js
/// `PUs`).
pub(super) const SETTLE: Duration = Duration::from_millis(300);

/// What a click on an option of the open prompt or dialog did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clicked {
    /// No option was there, or one that is disabled at first.
    Nothing,
    /// The option ignored it: it came before the panel's frame or too soon after it, or brought
    /// the window to the front.
    Stray,
    /// The panel took it.
    Taken,
    /// The clicked option of a command's dialog has the focus: Enter is to choose it.
    Enter,
}

#[cfg(test)]
thread_local! {
    /// Whether a command's dialog draws one more row above its options (`.0`) and below its
    /// footer (`.1`), as a later change of it may: a test sets it to see that no click moves.
    pub(super) static ADDED_ROWS: std::cell::Cell<(bool, bool)> = Default::default();
}

/// The test's row below a dialog's footer.
#[cfg(test)]
pub(super) fn row_below(rows: &mut Vec<String>) {
    if ADDED_ROWS.get().1 {
        rows.push("  A row added below".to_owned());
    }
}

/// The cells of the options of an open panel, as its rows drew them: for each, rows counted from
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
        self.add_padded(rows, width, 1, option);
    }

    /// `option` on `rows`, with `padding` blank columns free at each edge of a screen `width`
    /// columns wide.
    pub fn add_padded(&mut self, rows: Range<usize>, width: usize, padding: usize, option: usize) {
        self.add(rows, padding..width.saturating_sub(padding), option);
    }

    /// Draws `row`, the one row of `option` of a command's dialog, after the panel's `rows`, and
    /// records its cells as [`Self::add_padded`] does.
    pub fn draw(
        &mut self,
        rows: &mut Vec<String>,
        row: String,
        width: usize,
        padding: usize,
        option: usize,
    ) {
        #[cfg(test)]
        if option == 0 && ADDED_ROWS.get().0 {
            rows.push("  A row added above".to_owned());
        }
        self.add_padded(rows.len()..rows.len() + 1, width, padding, option);
        rows.push(row);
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

    /// The panel's row that `option` starts on.
    pub fn row_of(&self, option: usize) -> Option<usize> {
        (self.0.iter())
            .find(|(.., drawn)| *drawn == option)
            .map(|(rows, ..)| rows.start)
    }

    /// Keeps the options drawn on `shown` rows and counts their rows from its first: the screen's
    /// part of a list paged away from its focus.
    pub fn keep(&mut self, shown: Range<usize>) {
        self.0
            .retain(|(rows, ..)| rows.start < shown.end && rows.end > shown.start);
        self.cut(shown.start);
    }

    /// The options, in the order they were drawn.
    pub fn drawn(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().map(|&(.., option)| option)
    }

    /// The rows and columns of `option`.
    pub fn cells(&self, option: usize) -> Option<(Range<usize>, Range<usize>)> {
        (self.0.iter())
            .find(|(.., drawn)| *drawn == option)
            .map(|(rows, columns, _)| (rows.clone(), columns.clone()))
    }

    /// The option drawn on the panel's cell at `row` and `column`.
    pub fn at(&self, (row, column): (usize, usize)) -> Option<usize> {
        self.0
            .iter()
            .find(|(rows, columns, _)| rows.contains(&row) && columns.contains(&column))
            .map(|&(.., option)| option)
    }
}
