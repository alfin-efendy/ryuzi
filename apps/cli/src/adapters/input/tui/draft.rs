//! The composer's draft: its text, the cursor, and the rows it wraps into. Text wraps by cell
//! width at word boundaries, breaking words longer than a row, as the comparator's input does
//! (fixtures/terminal/composer-editing-120x40.json): a space stays at the end of the row it
//! follows, and a word that would cross the edge starts the next row. Widths are counted, rows
//! broken and the cursor moved by whole graphemes, each taking the cells [`grapheme_cells`] gives
//! it (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json).

use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::time::Instant;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

use super::javascript;
use super::prompt_cleaning::{self, Removed};
use crate::domain::action::Image;

/// One drawn row of the draft: the characters `start..end` of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub start: usize,
    pub end: usize,
}

/// The text being composed and the cursor in it, as a character index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    text: Vec<char>,
    cursor: usize,
    // Only spans inserted by the paste handler stand for text. A literal copy of the
    // same marker, even in a repeated paste expanded in place, never acquires its value.
    pastes: Vec<Paste>,
    /// The images pasted into the draft, in the order pasted. A chip of one in the text sends it.
    images: Vec<PastedImage>,
}

/// An image the image paste key put in the draft: the number its chip `[Image #N]` shows, the
/// image, and the path it is stored at, which the request names after the images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastedImage {
    pub number: usize,
    pub image: Arc<Image>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Paste {
    start: usize,
    end: usize,
    number: usize,
    text: Arc<str>,
}

/// Text a deletion took out of the draft, with the pastes whose placeholders it took, at
/// character indexes in the text, so that Ctrl+Y puts a placeholder back with its paste
/// (chunk-vd2jpngb.js killRange, chunk-ph6xccwn.js keepPastes;
/// fixtures/terminal/composer-kill-yank-120x40.json, paste).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Killed {
    text: Vec<char>,
    pastes: Vec<Paste>,
}

impl Killed {
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// Adds `more` after this text, or before it when `before`.
    pub fn join(&mut self, more: Killed, before: bool) {
        let (mut first, second) = match before {
            true => (more, std::mem::take(self)),
            false => (std::mem::take(self), more),
        };
        let offset = first.text.len();
        first.text.extend(second.text);
        first.pastes.extend(second.pastes.into_iter().map(|mut p| {
            p.start += offset;
            p.end += offset;
            p
        }));
        *self = first;
    }
}

/// Reserve the literal closing tags as well as the ids assigned to earlier blocks.
/// Try every four-digit spelling before widening in the event of exhaustion.
fn paste_id(text: &str, used: &mut HashSet<String>) -> String {
    let seed = RandomState::new().hash_one(Instant::now()) & 0xffff;
    let closing: HashSet<_> = text
        .split("</pasted_content id=\"")
        .skip(1)
        .filter_map(|suffix| suffix.split_once("\">").map(|(id, _)| id))
        .collect();
    for offset in 0.. {
        let id = format!("{:04x}", seed ^ offset);
        if !closing.contains(id.as_str()) && used.insert(id.clone()) {
            return id;
        }
    }
    unreachable!()
}

impl From<&str> for Draft {
    fn from(text: &str) -> Self {
        let mut draft = Draft::default();
        draft.set(text, true);
        draft
    }
}

/// The cells a character takes.
pub fn cells(c: char) -> usize {
    c.width().unwrap_or(0)
}

/// The cells a grapheme takes as the comparator counts them: two for an emoji sequence with a
/// zero-width joiner or a skin-tone modifier, else the sum of its characters' cells, which is two
/// for a flag's pair of regional indicators
/// (fixtures/terminal/header-emoji-and-combining-paths-120x40.json,
/// emoji-sequences-draft-transcript-header-120x40.json). A spacing mark joined to the character
/// before it takes a cell of its own (reply-wrap-and-markdown-more-120x40.json, space-mod-0903).
pub fn grapheme_cells(grapheme: &str) -> usize {
    let joined = grapheme
        .chars()
        .any(|c| c == '\u{200d}' || ('\u{1f3fb}'..='\u{1f3ff}').contains(&c));
    match joined {
        true => 2,
        // A legacy cluster after the first starts with what only an extended grapheme joins: a
        // spacing mark.
        false => grapheme
            .graphemes(false)
            .enumerate()
            .map(|(index, cluster)| {
                let cells: usize = cluster.chars().map(cells).sum();
                match index {
                    0 => cells,
                    _ => cells.max(1),
                }
            })
            .sum(),
    }
}

/// The cells between tab stops.
const TAB: usize = 8;

/// The cells a tab at cell `column` spans: to the next tab stop
/// (fixtures/terminal/vim-motions-120x40.json, tab).
fn tab_cells(column: usize) -> usize {
    TAB - column % TAB
}

/// The graphemes of `text[start..end]`: the index each starts at, the index it ends at and its
/// cells, a tab's counted from `start`.
fn graphemes(text: &[char], start: usize, end: usize) -> Vec<(usize, usize, usize)> {
    let span: String = text[start..end].iter().collect();
    let mut at = start;
    let mut column = 0;
    span.graphemes(true)
        .map(|grapheme| {
            let from = at;
            at += grapheme.chars().count();
            let cells = match grapheme {
                "\t" => tab_cells(column),
                _ => grapheme_cells(grapheme),
            };
            column += cells;
            (from, at, cells)
        })
        .collect()
}

/// The cells `text[start..end]` takes.
fn span_cells(text: &[char], start: usize, end: usize) -> usize {
    graphemes(text, start, end)
        .iter()
        .map(|(_, _, cells)| cells)
        .sum()
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// The number of lines, counting each newline.
    pub fn lines(&self) -> usize {
        1 + self.text.iter().filter(|c| **c == '\n').count()
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.pastes.clear();
        self.images.clear();
        self.cursor = 0;
    }

    /// Inserts `text` at the cursor and moves the cursor after it.
    pub fn insert(&mut self, text: &str) {
        self.replace(self.cursor, self.cursor, text);
    }

    pub fn insert_paste(&mut self, number: usize, breaks: usize, text: String) {
        let start = self.cursor;
        self.insert(&placeholder(number, breaks));
        let at = self.pastes.partition_point(|p| p.start < start);
        self.pastes.insert(
            at,
            Paste {
                start,
                end: self.cursor,
                number,
                text: text.into(),
            },
        );
    }

    /// Inserts the chip of `image` at the cursor, after a space when `spaced`, and moves the
    /// cursor after it (fixtures/terminal/image-paste-120x40.json).
    pub fn insert_image(&mut self, image: PastedImage, spaced: bool) {
        let chip = image_chip(image.number);
        self.insert(&match spaced {
            true => format!(" {chip}"),
            false => chip,
        });
        self.images.push(image);
    }

    /// The pasted images whose chips the text holds, in the order of their chips, each once.
    pub fn sent_images(&self) -> Vec<&PastedImage> {
        let mut sent: Vec<&PastedImage> = Vec::new();
        let mut at = 0;
        while at < self.text.len() {
            let length = placeholder_length(&self.text[at..]);
            let number = length.and_then(|length| image_number(&self.text[at..at + length]));
            match (length, number) {
                (Some(length), Some(number)) => {
                    let image = self.images.iter().find(|image| image.number == number);
                    if let Some(image) = image.filter(|image| !sent.contains(image)) {
                        sent.push(image);
                    }
                    at += length;
                }
                _ => at += 1,
            }
        }
        sent
    }

    pub fn pastes(&self) -> impl Iterator<Item = (usize, &str)> {
        self.pastes.iter().map(|p| (p.number, p.text.as_ref()))
    }

    /// The character ranges of the paste placeholders.
    pub fn paste_spans(&self) -> Vec<(usize, usize)> {
        self.pastes.iter().map(|p| (p.start, p.end)).collect()
    }

    pub fn expand_repeat(&mut self, last: usize, text: &str) -> bool {
        let Some(paste) = self.pastes.iter().max_by_key(|p| p.number) else {
            return false;
        };
        if paste.number != last || paste.text.as_ref() != text {
            return false;
        }
        self.replace(paste.start, paste.end, text);
        true
    }

    /// A history entry always has its cursor at the end, regardless of where Enter was pressed.
    pub fn snapshot(&self, trim_start: bool, trim_end: bool) -> Self {
        let mut draft = self.clone();
        if trim_start {
            let start = self.text.iter().take_while(|c| c.is_whitespace()).count();
            draft.replace(0, start, "");
        }
        if trim_end {
            let end = draft
                .text
                .iter()
                .rposition(|c| !c.is_whitespace())
                .map_or(0, |i| i + 1);
            draft.replace(end, draft.text.len(), "");
        }
        draft.cursor = draft.text.len();
        draft
    }

    pub fn rewind(&mut self) {
        self.cursor = 0;
    }

    pub fn join(prompts: &[Draft]) -> Self {
        let mut draft = Draft::default();
        for prompt in prompts {
            if !draft.is_empty() {
                draft.insert("\n");
            }
            draft.append(prompt);
        }
        draft
    }

    fn append(&mut self, other: &Draft) {
        let offset = self.text.len();
        self.text.extend(&other.text);
        self.images.extend(other.images.iter().cloned());
        self.cursor = self.text.len();
        self.pastes
            .extend(other.pastes.iter().cloned().map(|mut p| {
                p.start += offset;
                p.end += offset;
                p
            }));
    }

    /// Walk the original spans once. The echo uses line boundaries, the request uses
    /// the blocks in composer-editing-120x40 and second-paste-expand-120x40.
    pub fn echo(&self) -> String {
        let mut echo = self.expanded(false);
        if self.text.first() == Some(&'\n') {
            echo.drain(..echo.len() - echo.trim_start().len());
        }
        echo
    }

    pub fn request(&self) -> String {
        self.expanded(true)
    }

    /// The text with each pasted text in its placeholder's place and no break added around it,
    /// as a command takes its line (fixtures/background/batch-command-120x40.json, paste).
    pub fn unfolded(&self) -> String {
        let mut result = String::new();
        let mut at = 0;
        for paste in &self.pastes {
            result.extend(&self.text[at..paste.start]);
            result.push_str(&paste.text);
            at = paste.end;
        }
        result.extend(&self.text[at..]);
        result
    }

    fn expanded(&self, wrapped: bool) -> String {
        let mut result = String::new();
        let mut at = 0;
        let mut ids = HashSet::new();
        for paste in &self.pastes {
            result.extend(&self.text[at..paste.start]);
            if paste.start > 0 && (wrapped || !result.ends_with('\n')) {
                result.push('\n');
            }
            if wrapped {
                let id = paste_id(&paste.text, &mut ids);
                result.push_str(&format!("\n<pasted_content id=\"{id}\">\n"));
                result.push_str(&paste.text);
                result.push_str(&format!("\n</pasted_content id=\"{id}\">\n"));
            } else {
                result.push_str(&paste.text);
            }
            at = paste.end;
            if at < self.text.len() && (wrapped || self.text[at] != '\n') {
                result.push('\n');
            }
        }
        result.extend(&self.text[at..]);
        result
    }

    /// The cursor as a character index.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn chars(&self) -> &[char] {
        &self.text
    }

    /// Replaces the characters `start..` up to the cursor with `text` and moves the cursor after
    /// it.
    pub fn replace_before_cursor(&mut self, start: usize, text: &str) {
        let start = start.min(self.cursor);
        self.replace(start, self.cursor, text);
    }

    /// The character before the cursor.
    pub fn before_cursor(&self) -> Option<char> {
        self.cursor.checked_sub(1).map(|index| self.text[index])
    }

    /// Replaces the text with `text`, the cursor at its end or at its start.
    pub fn set(&mut self, text: &str, at_end: bool) {
        self.pastes.clear();
        self.images.clear();
        self.text = text.chars().collect();
        self.cursor = if at_end { self.text.len() } else { 0 };
    }

    /// An external editor returns a whole buffer. Reattach only surviving, unambiguous markers.
    pub fn edited(&mut self, text: &str) {
        let edited: Vec<_> = text.chars().collect();
        if edited != self.text {
            self.pastes.retain_mut(|p| {
                let marker = &self.text[p.start..p.end];
                let mut positions = edited
                    .windows(marker.len())
                    .enumerate()
                    .filter_map(|(at, span)| (span == marker).then_some(at));
                let Some(start) = positions.next() else {
                    return false;
                };
                p.start = start;
                p.end = start + marker.len();
                positions.next().is_none()
            });
            self.pastes.sort_by_key(|p| p.start);
            self.text = edited;
        }
        self.cursor = self.text.len();
    }

    /// Deletes the character before the cursor, or the whole paste placeholder that ends there
    /// (fixtures/terminal/paste-placeholder-keys-120x40.json).
    pub fn backspace(&mut self) {
        let end = self.cursor;
        if let Some(start) = self.placeholder_ending_at(end) {
            self.cursor = start;
        } else {
            self.left();
        }
        self.replace(self.cursor, end, "");
    }

    /// Deletes the character under the cursor, or the whole paste placeholder that starts there.
    pub fn delete(&mut self) {
        let end = match placeholder_length(&self.text[self.cursor..]) {
            Some(length) => self.cursor + length,
            None => (self.cursor + 1).min(self.text.len()),
        };
        self.replace(self.cursor, end, "");
    }

    /// Deletes from the cursor to the end of the word after it (meta-d), and returns what it
    /// deleted.
    pub fn delete_word_after(&mut self) -> Killed {
        let start = self.cursor;
        self.word_right();
        self.kill(start, self.cursor)
    }

    /// Ctrl and Meta Backspace use the previous alphanumeric word, skipping
    /// trailing separators (chunk-vd2jpngb.js backwardKillWord and wordsOf).
    pub fn delete_word_before(&mut self) -> Killed {
        let end = self.cursor;
        self.word_left();
        self.kill(self.cursor, end)
    }

    /// Ctrl+K: deletes the line break under the cursor, or else to the end of the cursor's row
    /// at `width` cells, a wrapped row's last space included (chunk-vd2jpngb.js deleteToLineEnd
    /// and pastEndOfLine; fixtures/terminal/composer-kill-yank-120x40.json, ctrl-k and wrap).
    pub fn kill_to_row_end(&mut self, width: usize) -> Killed {
        if self.text.get(self.cursor) == Some(&'\n') {
            return self.kill(self.cursor, self.cursor + 1);
        }
        let rows = self.rows(width);
        let end = rows[self.position(&rows).0].end.max(self.cursor);
        self.kill(self.cursor, end)
    }

    /// Ctrl+U: deletes the line break before the cursor, or else back to where Home goes
    /// (chunk-vd2jpngb.js deleteToLineStart and startOfLine; composer-kill-yank-120x40.json,
    /// ctrl-u and wrap).
    pub fn kill_to_row_start(&mut self, width: usize) -> Killed {
        let end = self.cursor;
        if self.before_cursor() == Some('\n') {
            return self.kill(end - 1, end);
        }
        self.home(width);
        let start = self.cursor;
        self.cursor = end;
        self.kill(start, end)
    }

    /// Ctrl+W: deletes back over blanks and then to the start of the run of other characters,
    /// a grapheme being blank when its first character is (chunk-vd2jpngb.js deleteWORDBefore,
    /// prevWORD and isOverWhitespace; composer-kill-yank-120x40.json, ctrl-w and combining).
    pub fn kill_word_before(&mut self) -> Killed {
        let end = self.cursor;
        let blank = |at: usize| self.text.get(at).is_some_and(|&c| javascript::space(c));
        let mut at = end;
        if at > 0 && blank(self.left_of(at)) {
            at = self.left_of(at);
        }
        while at > 0 && blank(at) {
            at = self.left_of(at);
        }
        if !blank(at) {
            while at > 0 && !blank(self.left_of(at)) {
                at = self.left_of(at);
            }
        }
        self.kill(at, end)
    }

    /// Deletes the characters `start..end`, widened to whole placeholders, leaves the cursor at
    /// the start and returns what it deleted with the pastes of its placeholders
    /// (chunk-vd2jpngb.js killRange and snapOutOfPlaceholder).
    fn kill(&mut self, start: usize, end: usize) -> Killed {
        let start = self
            .placeholder_containing(start)
            .map_or(start, |(from, _)| from);
        let end = self.placeholder_containing(end).map_or(end, |(_, to)| to);
        let pastes = self
            .pastes
            .iter()
            .filter(|p| p.start >= start && p.end <= end)
            .map(|p| Paste {
                start: p.start - start,
                end: p.end - start,
                ..p.clone()
            })
            .collect();
        let killed = Killed {
            text: self.text[start..end].to_vec(),
            pastes,
        };
        self.replace(start, end, "");
        killed
    }

    /// Ctrl+Y: inserts `killed` at the cursor, its placeholders standing for their pastes again,
    /// and moves the cursor after it (chunk-vd2jpngb.js `Wr`).
    pub fn put_back(&mut self, killed: &Killed) {
        let at = self.cursor;
        self.insert(&killed.text());
        for paste in &killed.pastes {
            let index = self.pastes.partition_point(|p| p.start < at + paste.start);
            let mut paste = paste.clone();
            paste.start += at;
            paste.end += at;
            self.pastes.insert(index, paste);
        }
    }

    /// Replaces the characters `start..end` with `text` and moves the cursor after it.
    pub fn replace(&mut self, start: usize, end: usize, text: &str) {
        let count = text.chars().count();
        self.pastes.retain_mut(|p| {
            if p.start >= end {
                p.start = p.start - (end - start) + count;
                p.end = p.end - (end - start) + count;
                true
            } else {
                p.end <= start
            }
        });
        self.text.splice(start..end, text.chars());
        self.cursor = start + count;
    }

    /// The start of the paste placeholder that ends at `end`, if one does.
    fn placeholder_ending_at(&self, end: usize) -> Option<usize> {
        let start = self.text[..end].iter().rposition(|c| *c == '[')?;
        (placeholder_length(&self.text[start..]) == Some(end - start)).then_some(start)
    }

    /// The start and end of the placeholder the character index `at` is inside of, if any.
    fn placeholder_containing(&self, at: usize) -> Option<(usize, usize)> {
        self.text[..at]
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == '[')
            .find_map(|(start, _)| {
                let end = start + placeholder_length(&self.text[start..])?;
                (end > at).then_some((start, end))
            })
    }

    /// The end of the placeholder the character index `at` is inside of, if any: after its
    /// start and before its end.
    fn placeholder_around(&self, at: usize) -> Option<usize> {
        self.placeholder_containing(at).map(|(_, end)| end)
    }

    /// To the start of the grapheme before the cursor, or of the placeholder that ends there
    /// (fixtures/terminal/image-paste-120x40.json, explore and keys2).
    pub fn left(&mut self) {
        self.cursor = self.left_of(self.cursor);
    }

    /// Where Left goes from the character index `at`.
    fn left_of(&self, at: usize) -> usize {
        if let Some(start) = self.placeholder_ending_at(at) {
            return start;
        }
        let before: String = self.text[..at].iter().collect();
        before
            .graphemes(true)
            .next_back()
            .map_or(at, |last| at - last.chars().count())
    }

    /// To the end of the grapheme after the cursor, or of the placeholder that starts there.
    pub fn right(&mut self) {
        if let Some(length) = placeholder_length(&self.text[self.cursor..]) {
            self.cursor += length;
            return;
        }
        let after = graphemes(&self.text, self.cursor, self.text.len());
        self.cursor = after.first().map_or(self.text.len(), |(_, to, _)| *to);
    }

    /// To the start of the word before the cursor.
    pub fn word_left(&mut self) {
        let before: String = self.text[..self.cursor].iter().collect();
        let start = before[..previous_word_start(&before)].chars().count();
        // Word moves snap to the outside of a placeholder (chunk-vd2jpngb.js).
        self.cursor = self
            .placeholder_containing(start)
            .map_or(start, |(from, _)| from);
    }

    /// To the end of the first word that ends after the cursor, or to the end of the draft. A
    /// word is a run of alphanumeric characters, so `_` and other punctuation end it
    /// (chunk-vd2jpngb.js forwardWord and wordsOf,
    /// fixtures/terminal/composer-keys-queued-classic-120x40.json keysEdit).
    pub fn word_right(&mut self) {
        let after: String = self.text[self.cursor..].iter().collect();
        let end = self.cursor + after[..next_word_end(&after)].chars().count();
        self.cursor = self.placeholder_around(end).unwrap_or(end);
    }

    /// To the row above at the same cell column, or that row's end when it is shorter. Returns
    /// false on the first row, where the cursor stays.
    pub fn up(&mut self, width: usize) -> bool {
        let column = self.position(&self.rows(width)).1;
        self.up_to(width, column)
    }

    /// To the row above at cell `column`, or that row's end when it is shorter. Returns false on
    /// the first row, where the cursor stays.
    pub fn up_to(&mut self, width: usize, column: usize) -> bool {
        let rows = self.rows(width);
        let row = self.position(&rows).0;
        if row == 0 {
            return false;
        }
        self.cursor = column_in(&self.text, &rows, row - 1, column);
        self.cursor = self.placeholder_around(self.cursor).unwrap_or(self.cursor);
        true
    }

    /// To the row below at the same cell column, or that row's end when it is shorter. Returns
    /// false on the last row, where the cursor stays.
    pub fn down(&mut self, width: usize) -> bool {
        let column = self.position(&self.rows(width)).1;
        self.down_to(width, column)
    }

    /// To the row below at cell `column`, or that row's end when it is shorter. Returns false on
    /// the last row, where the cursor stays.
    pub fn down_to(&mut self, width: usize, column: usize) -> bool {
        let rows = self.rows(width);
        let row = self.position(&rows).0;
        if row + 1 == rows.len() {
            return false;
        }
        // Landing inside a placeholder, the cursor goes to its end
        // (fixtures/terminal/image-paste-120x40.json, keys2).
        self.cursor = column_in(&self.text, &rows, row + 1, column);
        self.cursor = self.placeholder_around(self.cursor).unwrap_or(self.cursor);
        true
    }

    pub(super) fn line_start(&self) -> usize {
        self.text[..self.cursor]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |i| i + 1)
    }

    pub(super) fn move_to_line_start(&mut self) {
        self.cursor = self.line_start();
    }

    /// To the start of the cursor's row, or from there to the start of the row above
    /// (fixtures/terminal/composer-keys-queued-120x40.json).
    pub fn home(&mut self, width: usize) {
        let rows = self.rows(width);
        let row = self.position(&rows).0;
        self.cursor = match rows[row].start == self.cursor && row > 0 {
            true => rows[row - 1].start,
            false => rows[row].start,
        };
    }

    /// To the end of the cursor's row.
    pub fn end(&mut self, width: usize) {
        let rows = self.rows(width);
        self.cursor = limit(&self.text, &rows, self.position(&rows).0);
    }

    /// The rows the text wraps into at `width` cells.
    pub fn rows(&self, width: usize) -> Vec<Row> {
        wrap(&self.text, width)
    }

    /// The text of `row`, a tab as the spaces it spans.
    pub fn row_text(&self, row: Row) -> String {
        graphemes(&self.text, row.start, row.end)
            .into_iter()
            .map(|(from, to, cells)| match self.text[from] {
                '\t' => " ".repeat(cells),
                _ => self.text[from..to].iter().collect(),
            })
            .collect()
    }

    /// The cursor's row and cell column among `rows`.
    pub fn position(&self, rows: &[Row]) -> (usize, usize) {
        self.position_at(rows, self.cursor)
    }

    /// The cursor's row and the cell column it is drawn at: on a tab, the cell after the spaces
    /// the tab spans (fixtures/terminal/vim-motions-120x40.json, tab).
    pub fn drawn_position(&self, rows: &[Row]) -> (usize, usize) {
        let (row, column) = self.position(rows);
        match self.text.get(self.cursor) {
            Some('\t') => (row, column + tab_cells(column)),
            _ => (row, column),
        }
    }

    /// The row and cell column of the character index `at` among `rows`.
    fn position_at(&self, rows: &[Row], at: usize) -> (usize, usize) {
        let row = rows.iter().rposition(|row| row.start <= at).unwrap_or(0);
        (row, span_cells(&self.text, rows[row].start, at))
    }

    /// The draft without the invisible characters of its text and of its pastes' texts, the
    /// cursor at its end, and what was removed (chunk-19h2agpx.js `Xpt`). A paste whose line
    /// breaks change gets the placeholder of its new count. With nothing removed the draft is
    /// returned as it is.
    pub fn without_invisible(&self) -> (Draft, Removed) {
        let cleaned = prompt_cleaning::clean(&self.text);
        let mut removed = cleaned.removed;
        let moved = |at: usize| at - cleaned.dropped.partition_point(|dropped| *dropped < at);
        let mut draft = Draft {
            text: cleaned.text,
            cursor: 0,
            pastes: Vec::new(),
            images: self.images.clone(),
        };
        // Each placeholder is put back at its moved place, shifted by the placeholders before
        // it that changed length.
        let mut shift = 0isize;
        for paste in &self.pastes {
            let text: Vec<char> = paste.text.chars().collect();
            let pasted = prompt_cleaning::clean(&text);
            removed.add(&pasted.removed);
            let start = moved(paste.start).saturating_add_signed(shift);
            let mut end = moved(paste.end).saturating_add_signed(shift);
            let breaks = |text: &[char]| text.iter().filter(|c| **c == '\n').count();
            let now = breaks(&pasted.text);
            if now != breaks(&text) {
                let marker: Vec<char> = placeholder(paste.number, now).chars().collect();
                shift += marker.len() as isize - (end - start) as isize;
                draft.text.splice(start..end, marker.iter().copied());
                end = start + marker.len();
            }
            draft.pastes.push(Paste {
                start,
                end,
                number: paste.number,
                text: pasted.text.iter().collect::<String>().into(),
            });
        }
        if removed.total == 0 {
            return (self.clone(), removed);
        }
        draft.cursor = draft.text.len();
        (draft, removed)
    }

    /// Moves the cursor to the character index `at`, at most the text's end.
    pub fn set_cursor(&mut self, at: usize) {
        self.cursor = at.min(self.text.len());
    }

    /// The character index a click puts the cursor at on `row` of the rows the text wraps into
    /// at `width` cells, at cell `column` of the row: before the grapheme whose cells hold the
    /// column, or the row's end past its last. Only the end of a row a word wrap ended goes back
    /// before its space; after a word broken at the edge it is the next row's start
    /// (chunk-vd2jpngb.js `getTypingOffset`; fixtures/terminal/draft-clicks-120x40.json).
    pub fn offset_at(&self, width: usize, row: usize, column: usize) -> usize {
        let rows = self.rows(width);
        let index = row.min(rows.len() - 1);
        let Row { start, end } = rows[index];
        let mut used = 0;
        let mut at = start;
        for (_, to, cells) in graphemes(&self.text, start, end) {
            if used + cells > column {
                break;
            }
            used += cells;
            at = to;
        }
        let wrapped = rows.get(index + 1).is_some_and(|next| next.start == at);
        match at.checked_sub(1).map(|before| self.text[before]) {
            Some(before) if wrapped && before.is_whitespace() => self.left_of(at),
            _ => at,
        }
    }

    /// The cells of the characters `start..end` among the rows the text wraps into at `width`
    /// cells, grapheme by grapheme, as their row, first column and cells: a line break takes one
    /// cell on an empty line and none after a nonempty one
    /// (fixtures/terminal/vim-motions-120x40.json, visual), and an `end` past the text one cell
    /// after it.
    pub fn cells_of(&self, start: usize, end: usize, width: usize) -> Vec<(usize, usize, usize)> {
        let rows = self.rows(width);
        let length = self.text.len();
        let mut cells: Vec<_> = graphemes(&self.text, start.min(length), end.min(length))
            .into_iter()
            .filter_map(|(from, _, size)| {
                let (row, column) = self.position_at(&rows, from);
                match self.text[from] {
                    '\n' if column > 0 => None,
                    '\n' => Some((row, column, 1)),
                    '\t' => Some((row, column, tab_cells(column))),
                    _ => Some((row, column, size)),
                }
            })
            .collect();
        if end > length && start <= length {
            let (row, column) = self.position_at(&rows, length);
            cells.push((row, column, 1));
        }
        cells
    }
}

/// Byte offset of the previous word in a draft prefix or single-line search.
pub(super) fn previous_word_start(text: &str) -> usize {
    let mut in_word = false;
    for (start, cluster) in text.grapheme_indices(true).rev() {
        let word = cluster.chars().any(char::is_alphanumeric);
        if in_word && !word {
            return start + cluster.len();
        }
        in_word |= word;
    }
    0
}

/// Byte offset of the end of the first word in `text`, or its length when it holds none.
pub(super) fn next_word_end(text: &str) -> usize {
    let mut in_word = false;
    for (start, cluster) in text.grapheme_indices(true) {
        let word = cluster.chars().any(char::is_alphanumeric);
        if in_word && !word {
            return start;
        }
        in_word |= word;
    }
    text.len()
}

/// The parts of a paste placeholder around its numbers, and the start of an image's chip,
/// which the same keys treat as one unit (chunk-vd2jpngb.js `en`).
const PLACEHOLDER_START: &str = "[Pasted text #";
const IMAGE_START: &str = "[Image #";
const PLACEHOLDER_BREAKS: &str = " +";
const PLACEHOLDER_LINES: &str = " lines";
const PLACEHOLDER_END: char = ']';

/// The placeholder of the `number`th long paste of a launch, which held `breaks` line breaks:
/// '[Pasted text #N]', or '[Pasted text #N +M lines]' with M breaks
/// (fixtures/terminal/composer-editing-120x40.json, paste-threshold-short-screens.json).
pub fn placeholder(number: usize, breaks: usize) -> String {
    match breaks {
        0 => format!("{PLACEHOLDER_START}{number}{PLACEHOLDER_END}"),
        _ => format!(
            "{PLACEHOLDER_START}{number}{PLACEHOLDER_BREAKS}{breaks}{PLACEHOLDER_LINES}{PLACEHOLDER_END}"
        ),
    }
}

/// The chip of the `number`th pasted image: '[Image #N]'.
pub fn image_chip(number: usize) -> String {
    format!("{IMAGE_START}{number}{PLACEHOLDER_END}")
}

/// The number of the image chip `text` is.
fn image_number(text: &[char]) -> Option<usize> {
    let text: String = text.iter().collect();
    text.strip_prefix(IMAGE_START)?
        .strip_suffix(PLACEHOLDER_END)?
        .parse()
        .ok()
}

/// The length of the paste [`placeholder`] or image chip `text` starts with.
fn placeholder_length(text: &[char]) -> Option<usize> {
    let digits = |from: usize| {
        text[from..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let starts = |from: usize, word: &str| {
        let word: Vec<char> = word.chars().collect();
        text.get(from..from + word.len()) == Some(&word[..])
    };
    let start = [PLACEHOLDER_START, IMAGE_START]
        .into_iter()
        .find(|start| starts(0, start))?;
    let mut at = start.chars().count();
    if digits(at) == 0 {
        return None;
    }
    at += digits(at);
    let breaks = at + PLACEHOLDER_BREAKS.len();
    if starts(at, PLACEHOLDER_BREAKS) && digits(breaks) > 0 {
        let lines = breaks + digits(breaks);
        if !starts(lines, PLACEHOLDER_LINES) {
            return None;
        }
        at = lines + PLACEHOLDER_LINES.len();
    }
    (text.get(at) == Some(&PLACEHOLDER_END)).then_some(at + 1)
}

/// The last place the cursor can take in row `index`: its end, or before its last grapheme when
/// the next row continues it, since its end is the next row's start.
fn limit(text: &[char], rows: &[Row], index: usize) -> usize {
    let row = rows[index];
    match rows.get(index + 1) {
        Some(next) if next.start == row.end && row.end > row.start => {
            graphemes(text, row.start, row.end)
                .last()
                .map_or(row.start, |(from, _, _)| *from)
        }
        _ => row.end,
    }
}

/// The index in row `index` whose cells before it come closest to `column` without passing it.
fn column_in(text: &[char], rows: &[Row], index: usize, column: usize) -> usize {
    let start = rows[index].start;
    let mut used = 0;
    let mut at = start;
    for (_, to, cells) in graphemes(text, start, limit(text, rows, index)) {
        if used + cells > column {
            break;
        }
        used += cells;
        at = to;
    }
    at
}

/// Wraps `text` at `width` cells: each line on its own, at its spaces, and words wider than a row
/// across rows.
pub fn wrap(text: &[char], width: usize) -> Vec<Row> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split(|c| *c == '\n') {
        wrap_line(text, start, start + line.len(), width, &mut rows);
        start += line.len() + 1;
    }
    rows
}

fn wrap_line(text: &[char], start: usize, end: usize, width: usize, rows: &mut Vec<Row>) {
    let row_width = |rows: &Vec<Row>| -> usize {
        let row: &Row = rows.last().expect("a row");
        span_cells(text, row.start, row.end)
    };
    rows.push(Row { start, end: start });
    let mut word_start = start;
    let mut first = true;
    while word_start <= end {
        let word_end = text[word_start..end]
            .iter()
            .position(|c| *c == ' ')
            .map_or(end, |at| word_start + at);
        let mut used = row_width(rows);
        if !first {
            // The space before this word.
            if used >= width {
                rows.push(Row {
                    start: word_start - 1,
                    end: word_start - 1,
                });
                used = 0;
            }
            rows.last_mut().expect("a row").end = word_start;
            used += 1;
        }
        first = false;
        let length = span_cells(text, word_start, word_end);
        if length > width {
            let remaining = width.saturating_sub(used);
            let breaks_here = 1 + (length - remaining - 1) / width;
            let breaks_next = (length - 1) / width;
            if breaks_next < breaks_here {
                rows.push(Row {
                    start: word_start,
                    end: word_start,
                });
            }
            break_word(text, word_start, word_end, width, rows);
        } else {
            if used + length > width && used > 0 && length > 0 {
                rows.push(Row {
                    start: word_start,
                    end: word_start,
                });
            }
            rows.last_mut().expect("a row").end = word_end;
        }
        word_start = word_end + 1;
    }
}

/// Lays the word `start..end` out grapheme by grapheme, starting a row at the edge.
fn break_word(text: &[char], start: usize, end: usize, width: usize, rows: &mut Vec<Row>) {
    let last = rows.last().expect("a row");
    let mut visible = span_cells(text, last.start, last.end);
    for (from, to, cells) in graphemes(text, start, end) {
        if visible + cells <= width {
            rows.last_mut().expect("a row").end = to;
        } else {
            rows.push(Row {
                start: from,
                end: to,
            });
            visible = 0;
        }
        visible += cells;
        if visible == width && to < end {
            rows.push(Row { start: to, end: to });
            visible = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spacing_mark_after_a_character_takes_a_cell() {
        // fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, space-mod-0903.
        assert_eq!(grapheme_cells(" \u{903}"), 2);
        assert_eq!(grapheme_cells("e\u{301}"), 1);
        assert_eq!(grapheme_cells(" \u{1f3fb}"), 2);
        assert_eq!(grapheme_cells("\u{6f22}"), 2);
    }

    fn typed(text: &str) -> Draft {
        let mut draft = Draft::default();
        draft.insert(text);
        draft
    }

    fn shown(draft: &Draft, width: usize) -> Vec<String> {
        draft
            .rows(width)
            .into_iter()
            .map(|row| draft.row_text(row))
            .collect()
    }

    #[test]
    fn placeholders_are_read_back_as_they_are_made() {
        assert_eq!(placeholder(1, 0), "[Pasted text #1]");
        assert_eq!(placeholder(12, 3), "[Pasted text #12 +3 lines]");
        for made in [placeholder(1, 0), placeholder(12, 3)] {
            let text: Vec<char> = format!("{made}x").chars().collect();
            assert_eq!(placeholder_length(&text), Some(made.chars().count()));
        }
    }

    #[test]
    fn a_deletion_that_ends_inside_a_placeholder_takes_it_whole_with_its_paste() {
        // chunk-vd2jpngb.js killRange: a wrapped row ends inside the placeholder, and Ctrl+K
        // takes the whole placeholder; Ctrl+Y puts it back standing for its paste.
        let mut draft = typed("ab ");
        draft.insert_paste(1, 0, "PASTED".into());
        draft.insert(" cd");
        assert_eq!(shown(&draft, 12), ["ab [Pasted ", "text #1] cd"]);
        draft.set_cursor(0);
        let killed = draft.kill_to_row_end(12);
        assert_eq!(killed.text(), "ab [Pasted text #1]");
        assert_eq!((draft.text().as_str(), draft.cursor()), (" cd", 0));
        assert_eq!(draft.pastes().count(), 0);
        draft.put_back(&killed);
        assert_eq!(draft.text(), "ab [Pasted text #1] cd");
        assert_eq!(draft.pastes().collect::<Vec<_>>(), [(1, "PASTED")]);
        assert_eq!(draft.paste_spans(), [(3, 19)]);
    }

    #[test]
    fn a_placeholder_goes_whole_by_backspace_after_it_or_delete_before_it() {
        // fixtures/terminal/paste-placeholder-keys-120x40.json.
        let placeholder = "[Pasted text #1 +4 lines]";
        let mut draft = typed(&format!("ab{placeholder}cd"));
        draft.left();
        draft.left();
        draft.backspace();
        assert_eq!((draft.text().as_str(), draft.cursor()), ("abcd", 2));

        let mut draft = typed(&format!("ab{placeholder}cd"));
        draft.cursor = 2;
        draft.delete();
        assert_eq!((draft.text().as_str(), draft.cursor()), ("abcd", 2));

        // From the other side the neighbouring character goes, and the placeholder stays.
        let mut draft = typed(&format!("ab{placeholder}cd"));
        draft.cursor = 2;
        draft.backspace();
        assert_eq!(draft.text(), format!("a{placeholder}cd"));
        let mut draft = typed(&format!("ab{placeholder}cd"));
        draft.cursor = 27;
        draft.delete();
        assert_eq!(draft.text(), format!("ab{placeholder}d"));
        // Text that only looks like the start of one is ordinary text.
        let mut draft = typed("[Pasted text #x]");
        draft.backspace();
        assert_eq!(draft.text(), "[Pasted text #x");
    }

    /// fixtures/terminal/image-paste-120x40.json, explore: Left over a chip's end goes to its
    /// start, Backspace before a chip takes the space, and Delete at its start the whole chip.
    #[test]
    fn an_image_chip_is_crossed_and_deleted_whole() {
        let mut draft = typed("[Image #1] [Image #2] [Image #3]");
        draft.left();
        assert_eq!(draft.cursor(), 22);
        draft.left();
        assert_eq!(draft.cursor(), 21);
        draft.right();
        assert_eq!(draft.cursor(), 22);
        draft.backspace();
        assert_eq!(
            (draft.text().as_str(), draft.cursor()),
            ("[Image #1] [Image #2][Image #3]", 21)
        );
        draft.delete();
        assert_eq!(
            (draft.text().as_str(), draft.cursor()),
            ("[Image #1] [Image #2]", 21)
        );
    }

    /// fixtures/terminal/image-paste-120x40.json, keys2: Backspace at a chip's end takes it
    /// whole, and Right at its start crosses it.
    #[test]
    fn backspace_and_right_take_a_chip_whole() {
        let mut draft = typed("[Image #1] [Image #2]");
        draft.backspace();
        assert_eq!((draft.text().as_str(), draft.cursor()), ("[Image #1] ", 11));
        draft.backspace();
        assert_eq!((draft.text().as_str(), draft.cursor()), ("[Image #1]", 10));
        draft.home(116);
        draft.right();
        assert_eq!(draft.cursor(), 10);
        draft.left();
        assert_eq!(draft.cursor(), 0);
        draft.delete();
        assert_eq!(draft.text(), "");
    }

    /// fixtures/terminal/image-paste-120x40.json, keys2: Down that lands inside a chip puts the
    /// cursor at its end.
    #[test]
    fn down_into_a_chip_lands_at_its_end() {
        let mut draft = typed("abcdefghijkl\n[Image #3]");
        draft.up(116);
        assert_eq!(draft.cursor(), 10);
        for _ in 0..5 {
            draft.left();
        }
        draft.down(116);
        assert_eq!(draft.cursor(), 23);
        draft.delete();
        assert_eq!(draft.text(), "abcdefghijkl\n[Image #3]");
        draft.backspace();
        assert_eq!(
            (draft.text().as_str(), draft.cursor()),
            ("abcdefghijkl\n", 13)
        );
    }

    #[test]
    fn home_at_a_rows_start_goes_to_the_start_of_the_row_above() {
        // fixtures/terminal/composer-keys-queued-120x40.json, keys-first-row.
        let mut draft = typed("line one\nline two\nline three");
        draft.home(116);
        assert_eq!(draft.cursor(), 18);
        draft.home(116);
        assert_eq!(draft.cursor(), 9);
        draft.home(116);
        draft.home(116);
        assert_eq!(draft.cursor(), 0);
    }

    #[test]
    fn wide_characters_take_two_cells() {
        let draft = typed("漢字テスト 👍 one");
        let rows = draft.rows(116);
        assert_eq!(draft.position(&rows), (0, 17));
    }

    const WT: &str = "\u{1f469}\u{200d}\u{1f4bb}";
    const JP: &str = "\u{1f1ef}\u{1f1f5}";
    const TH: &str = "\u{1f44d}\u{1f3fd}";

    #[test]
    fn emoji_sequences_take_the_two_cells_the_comparator_counts() {
        // fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json, draftWrap.
        for (start, first, second) in [
            (String::new(), 116, 14),
            (WT.to_owned(), 114, 16),
            (JP.to_owned(), 114, 16),
            (TH.to_owned(), 114, 16),
            (format!("{WT}{WT}"), 112, 18),
        ] {
            let draft = typed(&format!("{start}{}", "x".repeat(130)));
            assert_eq!(
                shown(&draft, 116),
                [format!("{start}{}", "x".repeat(first)), "x".repeat(second)],
                "{start}"
            );
            assert_eq!(draft.position(&draft.rows(116)), (1, second), "{start}");
        }
        let draft = typed(&format!("{WT}{WT} b"));
        assert_eq!(draft.position(&draft.rows(116)), (0, 6));
    }

    #[test]
    fn left_and_right_move_by_whole_graphemes() {
        // draftRows.leftSteps: x, h, the space, the thumb and the flag, one Left each.
        let mut draft = typed(&format!("g {JP}{TH} hx"));
        let rows = draft.rows(116);
        let mut columns = vec![draft.position(&rows).1];
        for _ in 0..5 {
            draft.left();
            columns.push(draft.position(&rows).1);
        }
        assert_eq!(columns, [9, 8, 7, 6, 4, 2]);
        draft.right();
        assert_eq!(draft.position(&rows).1, 4);
        assert_eq!(draft.cursor(), 4);
        draft.end(116);
        assert_eq!(draft.position(&rows).1, 9);
    }

    #[test]
    fn a_space_stays_on_its_row_and_a_word_that_crosses_the_edge_moves_down() {
        let draft = typed(&format!("second line {}", "wrap-me ".repeat(14)));
        assert_eq!(
            shown(&draft, 76),
            [
                format!("second line {}", "wrap-me ".repeat(8)),
                "wrap-me ".repeat(6),
            ]
        );
        assert_eq!(draft.position(&draft.rows(76)), (1, 48));
        assert_eq!(
            shown(&draft, 116),
            [
                format!("second line {}", "wrap-me ".repeat(13)),
                "wrap-me ".into(),
            ]
        );
    }

    #[test]
    fn a_long_word_breaks_at_the_edge_or_starts_a_row_when_that_saves_one() {
        let draft = typed(&"x".repeat(800));
        let rows = shown(&draft, 116);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[6].len(), 104);
        assert_eq!(draft.position(&draft.rows(116)), (6, 104));

        let letters = "ABCDEFGHIJ".repeat(14);
        let draft = typed(&format!("thrpasted line one {letters}"));
        // At 116 cells the word fills the first row; at 76 it would take three rows from there
        // and two from a row of its own.
        assert_eq!(
            shown(&draft, 116),
            [
                format!("thrpasted line one {}", &letters[..97]),
                letters[97..].to_owned()
            ]
        );
        assert_eq!(
            shown(&draft, 76),
            [
                "thrpasted line one ".to_owned(),
                letters[..76].to_owned(),
                letters[76..].to_owned()
            ]
        );
    }

    #[test]
    fn lines_wrap_on_their_own() {
        let draft = typed("one\n\ntwo");
        assert_eq!(shown(&draft, 10), ["one", "", "two"]);
        assert_eq!(draft.lines(), 3);
        assert_eq!(draft.position(&draft.rows(10)), (2, 3));
    }

    #[test]
    fn the_cursor_keys_move_by_rows_and_cells() {
        let mut draft = typed("漢字テスト 👍 one\ntwo\nthree ✨");
        draft.left();
        draft.left();
        assert_eq!(draft.position(&draft.rows(116)), (2, 5));
        draft.home(116);
        assert_eq!(draft.position(&draft.rows(116)), (2, 0));
        draft.up(116);
        assert_eq!(draft.position(&draft.rows(116)), (1, 0));
        draft.end(116);
        assert_eq!(draft.position(&draft.rows(116)), (1, 3));
        draft.down(116);
        assert_eq!(draft.position(&draft.rows(116)), (2, 3));
        draft.up(116);
        draft.up(116);
        // Column 3 falls inside '字'; the cursor stays before it.
        assert_eq!(draft.position(&draft.rows(116)), (0, 2));
    }

    #[test]
    fn word_keys_cross_a_paste_placeholder_in_one_move() {
        let mut draft = typed("alpha ");
        draft.insert_paste(1, 4, "one\ntwo\nthree\nfour\nfive".into());
        draft.insert(" beta");
        draft.word_left();
        assert_eq!(draft.cursor(), 32);
        draft.word_left();
        assert_eq!(draft.cursor(), 6);
        draft.word_right();
        assert_eq!(draft.cursor(), 31);
        draft.word_right();
        assert_eq!(draft.cursor(), 36);
    }

    #[test]
    fn word_keys_stop_at_punctuation_in_both_directions() {
        let mut draft = typed("alpha beta,gamma_delta");
        draft.word_left();
        assert_eq!(draft.cursor(), 17);
        draft.word_left();
        assert_eq!(draft.cursor(), 11);
        draft.word_right();
        assert_eq!(draft.cursor(), 16);
    }

    #[test]
    fn words_and_deletion() {
        let mut draft = typed("hello world");
        draft.word_left();
        assert_eq!(draft.before_cursor(), Some(' '));
        draft.word_left();
        assert_eq!(draft.before_cursor(), None);
        draft.delete();
        assert_eq!(draft.text(), "ello world");
        draft.word_right();
        draft.backspace();
        assert_eq!(draft.text(), "ell world");
    }

    /// Enter cleans the draft and the texts of its pastes: the placeholder of a paste whose line
    /// breaks change takes the new count, the spans after a removal move with the text and the
    /// cursor goes to the end (fixtures/terminal/prompt-cleaning-120x40.json, paste-count).
    #[test]
    fn cleaning_renumbers_a_paste_whose_lines_change() {
        let mut draft = typed("Re\u{200b}ad ");
        draft.insert_paste(
            1,
            3,
            "row one\nrow\u{202e}two\u{2028}half\nrow three\nrow four".into(),
        );
        draft.insert(" and \u{200b}");
        draft.insert_paste(2, 2, "a\u{200b}\nb\nc".into());
        draft.rewind();
        let (cleaned, removed) = draft.without_invisible();
        assert_eq!(
            cleaned.text(),
            "Read [Pasted text #1 +4 lines] and [Pasted text #2 +2 lines]"
        );
        assert_eq!(cleaned.cursor(), cleaned.chars().len());
        assert_eq!(
            removed,
            Removed {
                total: 5,
                bidi: 1,
                zero_width: 3,
                other: 1,
                ..Removed::default()
            }
        );
        assert_eq!(
            cleaned.pastes().collect::<Vec<_>>(),
            [
                (1, "row one\nrowtwo\nhalf\nrow three\nrow four"),
                (2, "a\nb\nc")
            ]
        );
        assert_eq!(
            cleaned.paste_spans(),
            [(5, 30), (35, cleaned.chars().len())]
        );
    }

    /// A draft with nothing to remove comes back as it was, the cursor where it was.
    #[test]
    fn cleaning_leaves_a_clean_draft_as_it_is() {
        let mut draft = typed("one \r\n two");
        draft.insert_paste(1, 3, "a\nb\nc\nd".into());
        draft.rewind();
        let (cleaned, removed) = draft.without_invisible();
        assert_eq!(removed, Removed::default());
        assert_eq!(cleaned, draft);
    }

    #[test]
    fn meta_f_ends_words_at_punctuation() {
        let mut draft = typed("AFT_FIRST DRAFT_SECOND ..");
        draft.home(116);
        let mut ends = Vec::new();
        for _ in 0..5 {
            draft.word_right();
            ends.push(draft.cursor);
        }
        assert_eq!(ends, [3, 9, 15, 22, 25]);
    }

    /// The places the clicks of fixtures/terminal/draft-clicks-120x40.json put the cursor at in
    /// its drafts, wrapped at 116 cells, by their row and their cell column in the text (two
    /// cells left of the screen's).
    fn clicked(text: &str, clicks: &[(usize, usize)]) -> Vec<usize> {
        let draft = typed(text);
        clicks
            .iter()
            .map(|&(row, column)| draft.offset_at(116, row, column))
            .collect()
    }

    const EXPLICIT: &str = "漢字テスト 👍 one\ntwo\nthree ✨";

    /// draft-clicks single and explicit: a click goes before the character whose cells hold
    /// it, either half of a wide character before that character.
    #[test]
    fn a_click_lands_before_the_character_under_it() {
        assert_eq!(
            clicked("alpha bravo charlie", &[(0, 8), (0, 12), (0, 3), (0, 17)]),
            [8, 12, 3, 17]
        );
        assert_eq!(
            clicked(EXPLICIT, &[(0, 4), (0, 7), (0, 12), (1, 0), (1, 1), (2, 7)]),
            [2, 3, 6, 12, 13, 22]
        );
    }

    /// draft-clicks wrapped, broken and explicit: past a row's text the cursor goes to the row's
    /// end: before the space of a word wrap, at the next row's start after a word broken at the
    /// edge, before an explicit line break.
    #[test]
    fn a_click_past_a_rows_text_lands_at_its_end() {
        let wrapped: Vec<String> = (0..20).map(|i| format!("lima{i:02}")).collect();
        assert_eq!(
            clicked(
                &wrapped.join(" "),
                &[(0, 115), (0, 111), (0, 110), (1, 58), (1, 9)]
            ),
            [111, 111, 110, 139, 121]
        );
        assert_eq!(
            clicked(
                &"abcdefghij".repeat(13),
                &[(0, 117), (0, 116), (0, 115), (1, 0), (1, 38)]
            ),
            [116, 116, 115, 116, 130]
        );
        assert_eq!(
            clicked(EXPLICIT, &[(1, 28), (0, 38), (2, 48)]),
            [15, 11, 23]
        );
        assert_eq!(clicked("one\n", &[(1, 5)]), [4]);
    }

    /// draft-clicks hidden: a hidden character takes no cell for a click, though the console
    /// draws it as one.
    #[test]
    fn a_hidden_character_takes_no_cell_for_a_click() {
        assert_eq!(clicked("abc\u{202e}def ghi", &[(0, 5), (0, 3)]), [6, 4]);
    }
}
