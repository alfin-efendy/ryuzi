//! The mark of the option under the pointer in an open prompt or a command's dialog
//! (f02-terminal-interaction R22 and R65; tests/fixtures/terminal/option-hover-120x40.json). The
//! pointer marks an option when it goes in to it. The mark stays while keys move the focus, and
//! goes for good when the list scrolls; a row that counts what the list hides is marked while it
//! is drawn under the pointer (chunk-158yfgs5.js `Tv` and `N$e`, chunk-jejvrp4j.js
//! `handleMouseEvent` and `followHover`).

use std::ops::Range;
use std::time::Instant;

use super::model_picker::{MORE_ABOVE, MORE_BELOW};
use super::option_clicks::Options;
use super::shell::Shell;
use super::view::Frame;

/// The cells to mark, their rows counted from the panel's first. Without colours only the column
/// `pointer` of the first row is drawn, in inverse video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mark {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
    pub pointer: usize,
}

/// The option the pointer went in to.
#[derive(Debug)]
struct Entered {
    option: usize,
    /// Whether it was an input, as Tab makes a choice one: the pointer enters it anew.
    input: bool,
    /// When its prompt or dialog appeared, which tells that one from any other.
    appeared: Instant,
    /// The options that the panel showed.
    list: Vec<usize>,
    marked: bool,
}

/// The pointer, as the mouse reports of the fullscreen renderer place it.
#[derive(Debug, Default)]
pub(super) struct Pointer {
    /// The screen cell, as row and column, of the last motion with no button held.
    at: Option<(usize, usize)>,
    /// Another report came at another cell since: a motion to `at` is one again.
    left: bool,
    entered: Option<Entered>,
}

impl Pointer {
    /// A report at `cell` of the wheel or of a button.
    pub fn other_report(&mut self, cell: (usize, usize)) {
        self.left |= self.at != Some(cell);
    }
}

impl Shell<'_> {
    /// The row of the open panel's list that the panel's first row shows, and the height the
    /// options are laid out for on a screen `width` x `height`: a list paged by the wheel or
    /// PageDown shows the whole list's rows.
    pub(super) fn option_rows(&self, width: usize, height: usize) -> (usize, usize) {
        let paged = self.list_start.and_then(|start| {
            let rows = self.conversation.list_rows(width, self.composer.classic)?;
            Some(start.min(rows.len().saturating_sub(height)))
        });
        paged.map_or((0, height), |start| (start, usize::MAX))
    }

    /// The cells of the open panel's options, and the options it shows.
    fn shown_options(&self, width: usize, height: usize) -> Option<(Options, Vec<usize>)> {
        if self.composer.classic || self.export.is_some() {
            return None;
        }
        let (first, tall) = self.option_rows(width, height);
        let mut options = self.conversation.options(width, tall);
        if tall != height {
            options.keep(first..first + height);
        }
        let list = options.drawn().filter(|&option| !counts(option)).collect();
        Some((options, list))
    }

    /// Moves the pointer to the screen's `cell`, which is on the panel's row `row`. A motion read
    /// before the panel's frame (`early`) enters no option.
    pub(super) fn point_at(
        &mut self,
        cell: (usize, usize),
        row: Option<usize>,
        early: bool,
        (width, height): (usize, usize),
    ) {
        if self.pointer.at == Some(cell) && !self.pointer.left {
            return;
        }
        self.pointer.at = Some(cell);
        self.pointer.left = false;
        let over = row.filter(|_| !early).and_then(|row| {
            let appeared = self.conversation.appeared()?;
            let (options, list) = self.shown_options(width, height)?;
            let option = options.at((row, cell.1)).filter(|&at| !counts(at))?;
            if self.conversation.options_rest() && !self.conversation.is_submit(option) {
                return None;
            }
            Some(Entered {
                option,
                input: self.conversation.is_input(option),
                appeared,
                list,
                marked: true,
            })
        });
        let node = |entered: &Option<Entered>| {
            (entered.as_ref()).map(|entered| (entered.option, entered.input, entered.appeared))
        };
        if node(&over) != node(&self.pointer.entered) {
            self.pointer.entered = over;
        }
    }

    /// Follows the open panel after an input: an option that is gone was left, and one in a list
    /// that shows others now, or that takes no pointer while "Chat about this" has the focus, is
    /// not marked again before the pointer enters it anew. Submit is, once that focus moves on.
    pub(super) fn follow_options(&mut self, width: usize, height: usize) {
        let Some(mut entered) = self.pointer.entered.take() else {
            return;
        };
        let Some((_, list)) = self.shown_options(width, height) else {
            return;
        };
        if self.conversation.appeared() == Some(entered.appeared)
            && list.contains(&entered.option)
            && self.conversation.is_input(entered.option) == entered.input
        {
            let option = entered.option;
            let rests = self.conversation.options_rest() && !self.conversation.is_submit(option);
            entered.marked &= list == entered.list && !rests;
            entered.list = list;
            self.pointer.entered = Some(entered);
        }
    }

    /// What `frame` marks on a screen `width` x `height`.
    pub(super) fn mark(&self, frame: &Frame, width: usize, height: usize) -> Option<Mark> {
        let (row, column) = self.pointer.at?;
        frame.panel.as_ref()?;
        let (options, list) = self.shown_options(width, height)?;
        let under = (frame.panel_row(row, height))
            .and_then(|row| options.at((row, column)))
            .filter(|&option| counts(option));
        let entered = || {
            let entered = self.pointer.entered.as_ref()?;
            let same = entered.marked
                && self.conversation.appeared() == Some(entered.appeared)
                && list == entered.list
                && self.conversation.is_input(entered.option) == entered.input
                && !self.conversation.options_rest();
            same.then_some(entered.option)
        };
        let option = under.or_else(entered)?;
        let (rows, columns) = options.cells(option)?;
        Some(Mark {
            // The arrow of a row that counts is one column in.
            pointer: columns.start + usize::from(counts(option)),
            rows,
            columns,
        })
    }
}

/// Whether `option` is a row that counts what the list hides.
fn counts(option: usize) -> bool {
    matches!(option, MORE_ABOVE | MORE_BELOW)
}
