//! Where a Vim motion or find moves the draft's cursor (spec f02 R50): the motions and finds of
//! chunk-d3cxpte3.js (`pn`, `Z`, `Nn`, `Yt`, `Ce`, `mn`, `me`, `pe` and `WXe`) over the cursor of
//! chunk-vd2jpngb.js (`od`), as fixtures/terminal/vim-motions-120x40.json records them. Offsets
//! are character indices and a motion moves by whole graphemes. A paste placeholder is not
//! skipped as one unit: the recording has none.

use std::sync::LazyLock;

use unicode_segmentation::UnicodeSegmentation;

use super::super::super::draft::{grapheme_cells, Row};
use crate::domain::turn::is_whitespace;

/// The column `$` asks for: past the end of every line.
pub(super) const END: usize = usize::MAX;

/// The cells a tab stop spans (chunk-aesextkh.js `Eit`).
const TAB: usize = 8;

/// The draft's text and the start of each of its graphemes.
pub(super) struct Text<'a> {
    pub(super) chars: &'a [char],
    /// Each grapheme's start, then the text's length.
    bounds: Vec<usize>,
}

/// Where `gj` or `gk` lands: the offset, and the column it aimed for when both rows start a line.
/// NORMAL ignores running out of rows (`rowsRunOut`), which only operators read.
pub(super) struct Screen {
    pub offset: usize,
    pub column: Option<usize>,
}

/// A word character (`es`: letters, numbers, marks and `_`).
pub(super) fn word(grapheme: &[char]) -> bool {
    static WORD: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\A[\p{L}\p{N}\p{M}_]+\z").unwrap());
    !grapheme.is_empty() && WORD.is_match(&grapheme.iter().collect::<String>())
}

/// A grapheme holding white space (`FUt`).
pub(super) fn blank(grapheme: &[char]) -> bool {
    grapheme.iter().any(|c| is_whitespace(*c))
}

/// Neither a word character nor white space (`bTn`).
pub(super) fn punctuation(grapheme: &[char]) -> bool {
    !grapheme.is_empty() && !blank(grapheme) && !word(grapheme)
}

/// The cells `grapheme` takes at cell `column` (`Ge`): a tab runs to the next tab stop.
fn width(grapheme: &[char], column: usize) -> usize {
    match grapheme {
        ['\t'] => TAB - column % TAB,
        _ => grapheme_cells(&grapheme.iter().collect::<String>()),
    }
}

impl<'a> Text<'a> {
    pub fn new(chars: &'a [char]) -> Text<'a> {
        let text: String = chars.iter().collect();
        let mut bounds = Vec::new();
        let mut at = 0;
        for grapheme in text.graphemes(true) {
            bounds.push(at);
            at += grapheme.chars().count();
        }
        bounds.push(at);
        Text { chars, bounds }
    }

    fn len(&self) -> usize {
        self.chars.len()
    }

    fn char_at(&self, at: usize) -> Option<char> {
        self.chars.get(at).copied()
    }

    /// The end of the grapheme at `at`, or the text's end.
    pub fn next(&self, at: usize) -> usize {
        let index = self.bounds.partition_point(|bound| *bound <= at);
        self.bounds.get(index).copied().unwrap_or(self.len())
    }

    /// The start of the grapheme before `at`, or 0.
    pub fn prev(&self, at: usize) -> usize {
        let index = self.bounds.partition_point(|bound| *bound < at);
        index.checked_sub(1).map_or(0, |index| self.bounds[index])
    }

    fn grapheme(&self, at: usize) -> &[char] {
        match at < self.len() {
            true => &self.chars[at..self.next(at)],
            false => &[],
        }
    }

    pub fn line_start(&self, at: usize) -> usize {
        self.chars[..at]
            .iter()
            .rposition(|c| *c == '\n')
            .map_or(0, |index| index + 1)
    }

    pub fn line_end(&self, at: usize) -> usize {
        self.chars[at..]
            .iter()
            .position(|c| *c == '\n')
            .map_or(self.len(), |length| at + length)
    }

    pub(super) fn empty_line(&self, at: usize) -> bool {
        self.char_at(at) == Some('\n') && (at == 0 || self.chars[at - 1] == '\n')
    }

    fn over_blank(&self, at: usize) -> bool {
        self.char_at(at).is_some_and(is_whitespace)
    }

    /// Where a NORMAL cursor rests for `at` (`WXe`): on the grapheme before a line break that ends
    /// a nonempty line, and on the last grapheme for the text's end.
    pub fn rest(&self, at: usize) -> usize {
        if self.char_at(at) == Some('\n') && at > 0 && self.chars[at - 1] != '\n' {
            return self.prev(at);
        }
        if at >= self.len() && self.chars.last() != Some(&'\n') {
            return self.prev(self.len());
        }
        at
    }

    fn left(&self, at: usize) -> usize {
        self.prev(at)
    }

    fn right(&self, at: usize) -> usize {
        match at >= self.len() {
            true => at,
            false => self.next(at),
        }
    }

    /// The last grapheme of the line, or its start when it is empty.
    pub fn last_char(&self, at: usize) -> usize {
        let (start, end) = (self.line_start(at), self.line_end(at));
        match end > start {
            true => self.prev(end),
            false => start,
        }
    }

    fn first_non_blank(&self, at: usize) -> usize {
        let (start, end) = (self.line_start(at), self.line_end(at));
        (start..end)
            .find(|index| !is_whitespace(self.chars[*index]))
            .unwrap_or_else(|| self.last_char(at))
    }

    /// The start of the last line.
    pub fn last_line(&self) -> usize {
        self.line_start(self.len())
    }

    /// The start of line `number`, counted from 1 and kept within the draft (`goToLine`).
    pub fn line(&self, number: usize) -> usize {
        let lines: Vec<&[char]> = self.chars.split(|c| *c == '\n').collect();
        let index = number.saturating_sub(1).min(lines.len() - 1);
        lines[..index].iter().map(|line| line.len() + 1).sum()
    }

    /// One step of the motion `key` from `at` (`pn`); Backspace is `\u{8}`.
    fn step(&self, key: char, at: usize) -> usize {
        match key {
            'h' if at == self.line_start(at) => at,
            'h' | '\u{8}' => self.left(at),
            'l' if at == self.line_end(at) => at,
            'l' | ' ' => self.right(at),
            'w' => self.next_word(at),
            'b' => self.blank_line_stop(at, self.prev_word(at)),
            'e' => self.end_of_word(at),
            'W' => self.next_big_word(at),
            'B' => self.blank_line_stop(at, self.prev_big_word(at)),
            'E' => self.end_of_big_word(at),
            '0' => self.line_start(at),
            '^' => self.first_non_blank(at),
            '$' => self.last_char(at),
            '%' => self.matching(at).unwrap_or(at),
            _ => at,
        }
    }

    /// The motion `key` from `at`, `count` times or until it stops moving (`Z`).
    pub fn motion(&self, key: char, at: usize, count: usize) -> usize {
        if key == '%' && count != 1 {
            return at;
        }
        let mut at = at;
        for _ in 0..count {
            let next = self.step(key, at);
            if next == at {
                break;
            }
            at = next;
        }
        at
    }

    /// Space and Backspace in NORMAL (`Nn`): they cross a line break as if it were not there.
    pub fn spaced(&self, key: char, at: usize, count: usize) -> usize {
        let mut at = at;
        for _ in 0..count {
            let mut next = self.motion(key, at, 1);
            if self.char_at(next) == Some('\n') && next > 0 && self.chars[next - 1] != '\n' {
                next = match key {
                    '\u{8}' => self.rest(next),
                    _ => self.motion(key, next, 1),
                };
            }
            if next == at {
                break;
            }
            at = next;
        }
        at
    }

    fn skip_blanks(&self, at: usize) -> usize {
        let mut at = at;
        while at < self.len() && blank(self.grapheme(at)) && !self.empty_line(at) {
            at = self.next(at);
        }
        at
    }

    /// `w` (`nextVimWord`).
    fn next_word(&self, at: usize) -> usize {
        let first = self.grapheme(at);
        if first.is_empty() {
            return at;
        }
        let mut at = at;
        if self.empty_line(at) {
            at = self.next(at);
        } else {
            let class: fn(&[char]) -> bool = if word(first) {
                word
            } else if punctuation(first) {
                punctuation
            } else {
                |_| false
            };
            while at < self.len() && class(self.grapheme(at)) {
                at = self.next(at);
            }
        }
        self.skip_blanks(at)
    }

    /// The end of the run of `grapheme`'s class that `at` starts, going forwards or backwards.
    fn run_end(&self, at: usize, forward: bool) -> usize {
        let grapheme = self.grapheme(at);
        let class: fn(&[char]) -> bool = if word(grapheme) {
            word
        } else if punctuation(grapheme) {
            punctuation
        } else {
            return at;
        };
        let mut at = at;
        loop {
            let next = match forward {
                true => self.next(at),
                false if at == 0 => return at,
                false => self.prev(at),
            };
            if (forward && next >= self.len()) || !class(self.grapheme(next)) {
                return at;
            }
            at = next;
        }
    }

    /// `e` (`endOfVimWord`).
    fn end_of_word(&self, at: usize) -> usize {
        if at >= self.len() {
            return at;
        }
        let mut at = self.next(at);
        while at < self.len() && blank(self.grapheme(at)) {
            at = self.next(at);
        }
        if at >= self.len() {
            return self.len();
        }
        self.run_end(at, true)
    }

    /// `b` (`prevVimWord`).
    fn prev_word(&self, at: usize) -> usize {
        if at == 0 {
            return at;
        }
        let mut at = self.prev(at);
        while at > 0 && blank(self.grapheme(at)) {
            at = self.prev(at);
        }
        if at == 0 && blank(self.grapheme(0)) {
            return 0;
        }
        self.run_end(at, false)
    }

    /// `b` and `B` stop after the last blank line they cross (`bt`).
    fn blank_line_stop(&self, from: usize, to: usize) -> usize {
        let crossed = &self.chars[to..from];
        crossed
            .windows(2)
            .rposition(|pair| pair == ['\n', '\n'])
            .map_or(to, |index| to + index + 1)
    }

    /// `W` (`nextWORD`).
    fn next_big_word(&self, from: usize) -> usize {
        let mut at = from;
        if self.empty_line(from) {
            at = self.right(at);
        } else {
            while !self.over_blank(at) && at < self.len() {
                at = self.right(at);
            }
        }
        while self.over_blank(at) && at < self.len() && !self.empty_line(at) {
            at = self.right(at);
        }
        at
    }

    /// `E` (`endOfWORD`).
    fn end_of_big_word(&self, at: usize) -> usize {
        if at >= self.len() {
            return at;
        }
        let mut at = at;
        let right = self.right(at);
        if !self.over_blank(at) && (self.over_blank(right) || right >= self.len()) {
            return self.end_of_big_word(right);
        }
        while self.over_blank(at) && at < self.len() {
            at = self.next_big_word(at);
        }
        while !self.over_blank(self.right(at)) && at < self.len() {
            at = self.right(at);
        }
        at
    }

    /// `B` (`prevWORD`).
    fn prev_big_word(&self, from: usize) -> usize {
        let mut at = from;
        if self.over_blank(self.left(at)) {
            at = self.left(at);
        }
        while self.over_blank(at) && at > 0 {
            at = self.left(at);
        }
        if !self.over_blank(at) {
            while !self.over_blank(self.left(at)) && at > 0 {
                at = self.left(at);
            }
        }
        at
    }

    /// `%` (`mn`): the bracket that pairs with the first bracket from `at` to the line's end.
    fn matching(&self, at: usize) -> Option<usize> {
        let end = self.line_end(at);
        let first = (at..end).find(|index| "()[]{}".contains(self.chars[*index]))?;
        let (open, close) = match self.chars[first] {
            '(' | ')' => ('(', ')'),
            '[' | ']' => ('[', ']'),
            _ => ('{', '}'),
        };
        let mut depth = 0usize;
        let mut start = None;
        for index in (0..=first).rev() {
            let c = self.chars[index];
            if c == close && index != first {
                depth += 1;
            } else if c == open {
                if depth == 0 {
                    start = Some(index);
                    break;
                }
                depth -= 1;
            }
        }
        let start = start?;
        let mut depth = 0usize;
        let stop = (start + 1..self.len()).find(|index| {
            let c = self.chars[*index];
            if c == open {
                depth += 1;
            } else if c == close {
                if depth == 0 {
                    return true;
                }
                depth -= 1;
            }
            false
        })?;
        Some(if start == first { stop } else { start })
    }

    /// The cells from `start` to `end` on one line, tabs running to their stops (`ln`).
    fn cells(&self, start: usize, end: usize) -> usize {
        let mut column = 0;
        let mut at = start;
        while at < end {
            column += width(self.grapheme(at), column);
            at = self.next(at);
        }
        column
    }

    /// The cell column of `at` on its line, a tab counted at its last cell (`pe` without a kept
    /// column).
    pub fn column(&self, at: usize) -> usize {
        let column = self.cells(self.line_start(at), at);
        match self.char_at(at) {
            Some('\t') => column + width(&['\t'], column) - 1,
            _ => column,
        }
    }

    /// The first grapheme of `start..end` that passes cell `column`, or `end` (`me`).
    fn at_column(&self, start: usize, end: usize, column: usize) -> usize {
        let mut used = 0;
        let mut at = start;
        while at < end {
            used += width(self.grapheme(at), used);
            if used > column {
                return at;
            }
            at = self.next(at);
        }
        end
    }

    /// `j` or `k` `count` times by line from `at`, aiming for `column` (`Yt`); `None` where no
    /// line is left that way.
    pub fn logical(&self, down: bool, count: usize, at: usize, column: usize) -> Option<usize> {
        let start = self.line_start(at);
        let mut line = start;
        for _ in 0..count {
            if down {
                match self.chars[line..].iter().position(|c| *c == '\n') {
                    Some(length) => line += length + 1,
                    None => break,
                }
            } else if line == 0 {
                break;
            } else {
                line = self.line_start(line - 1);
            }
        }
        (line != start).then(|| self.at_column(line, self.line_end(line), column))
    }

    /// Screen motions count from the first nonblank on a continuation row, but
    /// include indentation at the start of a logical line (chunk-vd2jpngb.js `Qt`).
    fn display_start(&self, row: Row) -> usize {
        if row.start == 0 || self.chars[row.start - 1] == '\n' {
            return row.start;
        }
        (row.start..row.end)
            .find(|at| !self.over_blank(*at))
            .unwrap_or(row.end)
    }

    /// The row of `rows` that `at` is drawn on and its cell column there.
    fn position(&self, rows: &[Row], at: usize) -> (usize, usize) {
        let row = rows.iter().rposition(|row| row.start <= at).unwrap_or(0);
        (row, self.cells(self.display_start(rows[row]), at))
    }

    /// The row next to `at`'s at the same cell column, or that row's end when it is shorter
    /// (`down` and `up`); the last grapheme when the row's end is the next row's start.
    pub(super) fn row_step(&self, rows: &[Row], at: usize, down: bool) -> usize {
        let (row, column) = self.position(rows, at);
        let target = match down {
            true if row + 1 < rows.len() => row + 1,
            false if row > 0 => row - 1,
            _ => return at,
        };
        let Row { start, end } = rows[target];
        let mut used = 0;
        let mut offset = self.display_start(rows[target]);
        while offset < end {
            let cells = width(self.grapheme(offset), used);
            if used + cells > column {
                break;
            }
            used += cells;
            offset = self.next(offset);
        }
        match rows.get(target + 1) {
            Some(next) if next.start == offset && offset > start => self.prev(offset),
            _ => offset,
        }
    }

    /// `gj` or `gk` `count` times from `at` among `rows` (`Ce`): by drawn row, aiming for
    /// `column` only between rows that each start a line.
    pub fn screen(
        &self,
        rows: &[Row],
        down: bool,
        count: usize,
        at: usize,
        column: usize,
    ) -> Screen {
        let mut to = at;
        for _ in 0..count {
            let next = self.row_step(rows, to, down);
            if next == to {
                break;
            }
            to = next;
        }
        let starts = |row: Row| row.start == 0 || self.chars[row.start - 1] == '\n';
        let from = rows[self.position(rows, at).0];
        let row = rows[self.position(rows, to).0];
        if to == at || !starts(from) || !starts(row) {
            return Screen {
                offset: to,
                column: None,
            };
        }
        let end = row.end;
        let found = self.at_column(row.start, end, column);
        let continues = self.char_at(end) != Some('\n') && end < self.len();
        Screen {
            offset: match found == end && continues {
                true => self.prev(end),
                false => found,
            },
            column: Some(column),
        }
    }

    /// The `count`th `grapheme` after `at` on its line for `f` and `t`, or before it for `F` and
    /// `T`; `t` and `T` stop next to it (`findCharacter`).
    pub fn find(&self, kind: char, grapheme: &[char], count: usize, at: usize) -> Option<usize> {
        let till = matches!(kind, 't' | 'T');
        let mut seen = 0;
        if matches!(kind, 'f' | 't') {
            let end = self.line_end(at);
            let mut index = self.next(at);
            while index < end {
                if self.grapheme(index) == grapheme {
                    seen += 1;
                    if seen == count {
                        return Some(if till {
                            at.max(self.prev(index))
                        } else {
                            index
                        });
                    }
                }
                index = self.next(index);
            }
        } else {
            let start = self.line_start(at);
            if at <= start {
                return None;
            }
            let mut index = self.prev(at);
            loop {
                if self.grapheme(index) == grapheme {
                    seen += 1;
                    if seen == count {
                        return Some(if till {
                            at.min(self.next(index))
                        } else {
                            index
                        });
                    }
                }
                if index == start {
                    break;
                }
                index = self.prev(index);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn words_stop_where_the_classes_change() {
        let text = chars("foo.bar(baz) x-y_z  end\nsecond line, here\n\nlast");
        let text = Text::new(&text);
        let mut at = 0;
        let mut stops = Vec::new();
        for _ in 0..11 {
            at = text.rest(text.motion('w', at, 1));
            stops.push(at);
        }
        assert_eq!(stops, [3, 4, 7, 8, 11, 13, 14, 15, 20, 24, 31]);
    }

    #[test]
    fn a_kept_column_past_a_short_line_lands_on_its_last_grapheme() {
        let text = chars("the first line is long enough\nshort\n\na fourth line");
        let text = Text::new(&text);
        assert_eq!(
            text.logical(true, 1, 20, 20).map(|at| text.rest(at)),
            Some(34)
        );
        assert_eq!(text.logical(true, 2, 20, 20), Some(36));
        assert_eq!(text.logical(false, 1, 20, 20), None);
        assert_eq!(
            text.logical(true, 9, 20, END).map(|at| text.rest(at)),
            Some(49)
        );
    }

    #[test]
    fn finds_count_on_the_line_only() {
        let text = chars("a(b)c a(b)c xyz (q) end\nnext a( line");
        let text = Text::new(&text);
        assert_eq!(text.find('f', &['('], 1, 0), Some(1));
        assert_eq!(text.find('f', &['('], 2, 0), Some(7));
        assert_eq!(text.find('f', &['('], 9, 0), None);
        assert_eq!(text.find('t', &[')'], 1, 2), Some(2));
        assert_eq!(text.find('T', &['('], 1, 22), Some(17));
        assert_eq!(text.find('F', &['('], 1, 30), None);
    }

    #[test]
    fn percent_pairs_the_first_bracket_on_the_line() {
        let text = chars("ab (c [d] e) f\nx");
        let text = Text::new(&text);
        assert_eq!(text.motion('%', 0, 1), 11);
        assert_eq!(text.motion('%', 11, 1), 3);
        assert_eq!(text.motion('%', 6, 1), 8);
        assert_eq!(text.motion('%', 12, 1), 12);
        assert_eq!(text.motion('%', 0, 3), 0);
    }
}
