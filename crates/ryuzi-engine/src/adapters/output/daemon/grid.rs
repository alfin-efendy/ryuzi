//! The screen a background Session's console output has drawn, kept by its service so that `logs`
//! can draw it again (fixtures/background/logs-piped.json). The reference's service keeps the raw
//! output and `logs` replays its tail (chunk-dmyq58fg.js `pushRing`, chunk-06334fgv.js `_t`).
//! Ryuzi's shell writes only the cells that change, so a tail of its output would lose the rows it
//! wrote long ago: the screen is kept instead. It reads what a Windows pseudo console writes.

use std::fmt::Write;
use std::mem;
use std::ops::Range;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The widest and tallest screen kept, however large a Client asks the console to be.
const LARGEST: u16 = 1000;
/// The longest sequence kept while its end has not arrived.
const PENDING: usize = 4096;
/// What clears the screen a replay draws on (logs-piped.json, `expected.duringTurn.stdout`).
const CLEAR: &str = "\x1b[2J\x1b[m\x1b[H\x1b[2J\x1b[K";
/// The attributes SGR sets, by their codes: bit `code` of [`Style::attributes`].
const ATTRIBUTES: [u16; 8] = [1, 2, 3, 4, 5, 7, 8, 9];
const INVERSE: u16 = 1 << 7;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Colour {
    #[default]
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// How a cell is drawn.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Style {
    attributes: u16,
    foreground: Colour,
    background: Colour,
}

impl Style {
    /// Writes the SGR sequence that sets this style over any other.
    fn write(self, out: &mut String) {
        out.push_str("\x1b[0");
        for code in ATTRIBUTES {
            if self.attributes & (1 << code) != 0 {
                let _ = write!(out, ";{code}");
            }
        }
        for (set, colour) in [(38, self.foreground), (48, self.background)] {
            let _ = match colour {
                Colour::Default => Ok(()),
                Colour::Indexed(index) => write!(out, ";{set};5;{index}"),
                Colour::Rgb(red, green, blue) => write!(out, ";{set};2;{red};{green};{blue}"),
            };
        }
        out.push('m');
    }
}

/// One cell: its character with the marks on it, or nothing for the right half of a wide one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cell {
    text: String,
    style: Style,
}

impl Cell {
    fn blank(style: Style) -> Cell {
        Cell {
            text: " ".into(),
            style,
        }
    }
}

type Lines = Vec<Vec<Cell>>;

fn blank(columns: usize, rows: usize, style: Style) -> Lines {
    vec![vec![Cell::blank(style); columns]; rows]
}

/// What a save of the cursor keeps.
#[derive(Debug, Default, Clone, Copy)]
struct Cursor {
    row: usize,
    column: usize,
    style: Style,
    wrap: bool,
}

/// The screen of a console.
#[derive(Debug)]
pub struct Grid {
    columns: usize,
    rows: usize,
    /// The buffer shown.
    lines: Lines,
    /// The main buffer while the alternate one is shown.
    main: Option<Lines>,
    cursor: Cursor,
    saved: Cursor,
    /// The cursor as it was when the alternate buffer was taken.
    before_alternate: Cursor,
    /// The first and last row of the scroll region.
    top: usize,
    bottom: usize,
    /// Whether the console's cursor is hidden.
    hidden: bool,
    /// A sequence whose end has not arrived yet.
    pending: Vec<u8>,
    /// Whether the output is within an OSC, DCS, SOS, PM or APC string, which draws nothing.
    in_string: bool,
}

impl Default for Grid {
    /// The screen of the console a new background Session starts in.
    fn default() -> Grid {
        Grid::new(200, 50)
    }
}

impl Grid {
    pub fn new(columns: u16, rows: u16) -> Grid {
        let columns = usize::from(columns.clamp(1, LARGEST));
        let rows = usize::from(rows.clamp(1, LARGEST));
        Grid {
            columns,
            rows,
            lines: blank(columns, rows, Style::default()),
            main: None,
            cursor: Cursor::default(),
            saved: Cursor::default(),
            before_alternate: Cursor::default(),
            top: 0,
            bottom: rows - 1,
            hidden: false,
            pending: Vec::new(),
            in_string: false,
        }
    }

    /// Reads `bytes` of the console's output.
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut input = mem::take(&mut self.pending);
        input.extend_from_slice(bytes);
        let mut at = 0;
        while at < input.len() {
            match self.step(&input[at..]) {
                Some(read) => at += read,
                None => {
                    if input.len() - at <= PENDING {
                        self.pending = input.split_off(at);
                    }
                    return;
                }
            }
        }
    }

    /// Gives the screen `columns` by `rows`, keeping the rows up to the cursor's. A console
    /// draws its whole screen again after a resize.
    pub fn resize(&mut self, columns: u16, rows: u16) {
        let columns = usize::from(columns.clamp(1, LARGEST));
        let rows = usize::from(rows.clamp(1, LARGEST));
        let above = (self.cursor.row + 1)
            .saturating_sub(rows)
            .min(self.lines.len().saturating_sub(rows));
        self.lines.drain(..above);
        for lines in [Some(&mut self.lines), self.main.as_mut()]
            .into_iter()
            .flatten()
        {
            lines.resize_with(rows, Vec::new);
            for line in lines {
                line.resize(columns, Cell::blank(Style::default()));
                if let Some(last) = line.last_mut().filter(|last| wide(&last.text)) {
                    *last = Cell::blank(last.style);
                }
            }
        }
        (self.columns, self.rows) = (columns, rows);
        (self.top, self.bottom) = (0, rows - 1);
        self.cursor.row = (self.cursor.row - above).min(rows - 1);
        self.cursor.column = self.cursor.column.min(columns - 1);
        self.cursor.wrap = false;
    }

    /// Writes the service's own line about the Session, dimmed, below the caret
    /// (chunk-dmyq58fg.js `dimNotice`). Returns that line as a terminal takes it.
    pub fn notice(&mut self, text: &str) -> String {
        (self.cursor.row, self.cursor.column) = self.caret();
        self.cursor.wrap = false;
        self.hidden = false;
        // The process may have ended within a sequence or a string.
        self.pending.clear();
        self.in_string = false;
        let line = format!("\r\n\x1b[2m[{text}]\x1b[0m\r\n");
        self.feed(line.as_bytes());
        line
    }

    /// What draws this screen on another terminal: it clears it, writes each row that shows
    /// anything with its styles, and leaves the cursor at the caret.
    pub fn replay(&self) -> String {
        let mut out = CLEAR.to_owned();
        let empty = Cell::blank(Style::default());
        for (row, line) in self.lines.iter().enumerate() {
            let Some(last) = line.iter().rposition(|cell| *cell != empty) else {
                continue;
            };
            let _ = write!(out, "\x1b[{};1H", row + 1);
            let mut style = Style::default();
            for cell in line[..=last].iter().filter(|cell| !cell.text.is_empty()) {
                if cell.style != style {
                    style = cell.style;
                    style.write(&mut out);
                }
                out.push_str(&cell.text);
            }
            if style != Style::default() {
                out.push_str("\x1b[m");
            }
        }
        let (row, column) = self.caret();
        let _ = write!(out, "\x1b[{};{}H", row + 1, column + 1);
        out
    }

    /// Where the Session's caret is. Ryuzi's shell hides the console's cursor and draws its
    /// caret as an inverse cell, the last on the screen (shell.rs `terminal_cursor`), where the
    /// reference leaves the console's cursor at its caret.
    fn caret(&self) -> (usize, usize) {
        let drawn = || {
            (self.lines.iter().enumerate().rev()).find_map(|(row, line)| {
                line.iter()
                    .rposition(|cell| cell.style.attributes & INVERSE != 0)
                    .map(|column| (row, column))
            })
        };
        (self.hidden.then(drawn).flatten()).unwrap_or((self.cursor.row, self.cursor.column))
    }

    /// Takes the character or sequence at the start of `bytes` and returns its length, or `None`
    /// when its end has not arrived.
    fn step(&mut self, bytes: &[u8]) -> Option<usize> {
        if self.in_string {
            return self.string(bytes);
        }
        let length = match bytes[0] {
            0x1b => return self.escape(bytes),
            byte @ (0x00..=0x1f | 0x7f) => {
                self.control(byte);
                return Some(1);
            }
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => 1,
        };
        match std::str::from_utf8(bytes.get(..length)?) {
            Ok(text) => {
                text.chars().for_each(|character| self.print(character));
                Some(length)
            }
            Err(_) => {
                self.print(char::REPLACEMENT_CHARACTER);
                Some(1)
            }
        }
    }

    fn control(&mut self, byte: u8) {
        match byte {
            0x08 => self.move_to(self.cursor.row, self.cursor.column.saturating_sub(1)),
            0x09 => self.move_to(self.cursor.row, (self.cursor.column / 8 + 1) * 8),
            0x0a..=0x0c => self.line_feed(),
            0x0d => self.move_to(self.cursor.row, 0),
            _ => {}
        }
    }

    fn escape(&mut self, bytes: &[u8]) -> Option<usize> {
        match *bytes.get(1)? {
            b'[' => {
                let end = 2 + bytes[2..]
                    .iter()
                    .position(|byte| (0x40..=0x7e).contains(byte))?;
                self.sequence(&bytes[2..end], bytes[end]);
                Some(end + 1)
            }
            b']' | b'P' | b'X' | b'^' | b'_' => {
                self.in_string = true;
                Some(2)
            }
            // Intermediate bytes and a final one, such as a character set's designation.
            0x20..=0x2f => {
                let end = 2 + bytes[2..]
                    .iter()
                    .position(|byte| !(0x20..=0x2f).contains(byte))?;
                Some(end + 1)
            }
            byte => {
                match byte {
                    b'7' => self.saved = self.cursor,
                    b'8' => self.restore(self.saved),
                    b'D' => self.line_feed(),
                    b'E' => {
                        self.move_to(self.cursor.row, 0);
                        self.line_feed();
                    }
                    b'M' => self.reverse_index(),
                    b'c' => *self = Grid::new(self.columns as u16, self.rows as u16),
                    _ => {}
                }
                Some(2)
            }
        }
    }

    /// Passes over the string's bytes up to its end, BEL or ST. A string can be longer than a
    /// read, so nothing of it is kept. Another escape sequence ends it too.
    fn string(&mut self, bytes: &[u8]) -> Option<usize> {
        match bytes.iter().position(|byte| matches!(byte, 0x07 | 0x1b)) {
            None => Some(bytes.len()),
            Some(at) if bytes[at] == 0x07 => {
                self.in_string = false;
                Some(at + 1)
            }
            Some(0) => {
                let terminator = *bytes.get(1)? == b'\\';
                self.in_string = false;
                Some(if terminator { 2 } else { 0 })
            }
            Some(at) => Some(at),
        }
    }

    /// A control sequence: `body` between `ESC [` and `action`.
    fn sequence(&mut self, body: &[u8], action: u8) {
        if body.iter().any(|byte| (0x20..=0x2f).contains(byte)) {
            return;
        }
        let number = |text: &[u8]| {
            std::str::from_utf8(text)
                .ok()
                .and_then(|text| text.parse::<u16>().ok())
                .unwrap_or(0)
        };
        match body.first() {
            Some(b'?') if matches!(action, b'h' | b'l') => {
                for mode in body[1..].split(|byte| *byte == b';') {
                    self.mode(number(mode), action == b'h');
                }
                return;
            }
            // Private sequences, such as the keyboard protocol's, draw nothing.
            Some(b'<' | b'=' | b'>' | b'?') => return,
            _ => {}
        }
        let parameters: Vec<Vec<u16>> = (body.split(|byte| *byte == b';'))
            .map(|parameter| parameter.split(|byte| *byte == b':').map(number).collect())
            .collect();
        if action == b'm' {
            return self.graphics(&parameters);
        }
        let parameter = |at: usize| {
            usize::from(
                (parameters.get(at))
                    .and_then(|values| values.first())
                    .copied()
                    .unwrap_or(0),
            )
        };
        let (first, count) = (parameter(0), parameter(0).max(1));
        let Cursor { row, column, .. } = self.cursor;
        let erased = self.erased();
        match action {
            b'A' => self.move_to(row.saturating_sub(count), column),
            b'B' | b'e' => self.move_to(row + count, column),
            b'C' | b'a' => self.move_to(row, column + count),
            b'D' => self.move_to(row, column.saturating_sub(count)),
            b'E' => self.move_to(row + count, 0),
            b'F' => self.move_to(row.saturating_sub(count), 0),
            b'G' | b'`' => self.move_to(row, count - 1),
            b'd' => self.move_to(count - 1, column),
            b'H' | b'f' => self.move_to(count - 1, parameter(1).max(1) - 1),
            b'J' => match first {
                0 => {
                    self.erase(row, column..self.columns);
                    (row + 1..self.rows).for_each(|row| self.erase(row, 0..self.columns));
                }
                1 => {
                    (0..row).for_each(|row| self.erase(row, 0..self.columns));
                    self.erase(row, 0..column + 1);
                }
                2 => (0..self.rows).for_each(|row| self.erase(row, 0..self.columns)),
                _ => {}
            },
            b'K' => match first {
                0 => self.erase(row, column..self.columns),
                1 => self.erase(row, 0..column + 1),
                2 => self.erase(row, 0..self.columns),
                _ => {}
            },
            b'X' => self.erase(row, column..(column + count).min(self.columns)),
            b'@' => {
                let count = count.min(self.columns - column);
                self.split(row, column);
                let line = &mut self.lines[row];
                line[column..].rotate_right(count);
                line[column..column + count].fill(Cell::blank(erased));
                if let Some(last) = line.last_mut().filter(|last| wide(&last.text)) {
                    *last = Cell::blank(erased);
                }
            }
            b'P' => {
                let count = count.min(self.columns - column);
                self.split(row, column);
                self.split(row, column + count);
                let line = &mut self.lines[row];
                line[column..].rotate_left(count);
                line[self.columns - count..].fill(Cell::blank(erased));
            }
            b'L' | b'M' if (self.top..=self.bottom).contains(&row) => {
                self.scroll(row, count, action == b'M');
                self.move_to(row, 0);
            }
            b'S' => self.scroll(self.top, count, true),
            b'T' => self.scroll(self.top, count, false),
            b'r' => {
                let top = count - 1;
                let bottom = match parameter(1) {
                    0 => self.rows - 1,
                    bottom => (bottom - 1).min(self.rows - 1),
                };
                if top < bottom {
                    (self.top, self.bottom) = (top, bottom);
                    self.move_to(0, 0);
                }
            }
            b's' => self.saved = self.cursor,
            b'u' => self.restore(self.saved),
            _ => {}
        }
    }

    fn mode(&mut self, mode: u16, set: bool) {
        match mode {
            25 => self.hidden = !set,
            47 | 1047 | 1049 => {
                if set && self.main.is_none() {
                    self.before_alternate = self.cursor;
                    let cleared = blank(self.columns, self.rows, Style::default());
                    self.main = Some(mem::replace(&mut self.lines, cleared));
                } else if let Some(main) = self.main.take_if(|_| !set) {
                    self.lines = main;
                    if mode == 1049 {
                        self.restore(self.before_alternate);
                    }
                }
            }
            1048 if set => self.saved = self.cursor,
            1048 => self.restore(self.saved),
            _ => {}
        }
    }

    fn graphics(&mut self, parameters: &[Vec<u16>]) {
        let style = &mut self.cursor.style;
        let mut parameters = parameters.iter();
        while let Some(parameter) = parameters.next() {
            let code = parameter[0];
            // A colour follows as `5;n` or `2;r;g;b`, or after colons in this parameter.
            let mut colour = || {
                let values: Vec<u16> = match parameter.len() {
                    1 => {
                        let kind = parameters.next()?[0];
                        let rest = if kind == 2 { 3 } else { 1 };
                        let mut values = vec![kind];
                        values.extend(parameters.by_ref().take(rest).map(|value| value[0]));
                        values
                    }
                    _ => parameter[1..].to_vec(),
                };
                let byte = |value: &u16| u8::try_from(*value).unwrap_or(u8::MAX);
                match values.as_slice() {
                    [5, index] => Some(Colour::Indexed(byte(index))),
                    // The colon form may name a colour space before the three parts.
                    [2, .., red, green, blue] => {
                        Some(Colour::Rgb(byte(red), byte(green), byte(blue)))
                    }
                    _ => None,
                }
            };
            match code {
                0 => *style = Style::default(),
                1..=5 | 7..=9 => style.attributes |= 1 << code,
                6 => style.attributes |= 1 << 5,
                21 => style.attributes |= 1 << 4,
                22 => style.attributes &= !(1 << 1 | 1 << 2),
                23..=25 | 27..=29 => style.attributes &= !(1 << (code - 20)),
                30..=37 => style.foreground = Colour::Indexed((code - 30) as u8),
                38 => style.foreground = colour().unwrap_or(style.foreground),
                39 => style.foreground = Colour::Default,
                40..=47 => style.background = Colour::Indexed((code - 40) as u8),
                48 => style.background = colour().unwrap_or(style.background),
                49 => style.background = Colour::Default,
                // The underline's colour is not kept.
                58 => drop(colour()),
                90..=97 => style.foreground = Colour::Indexed((code - 90 + 8) as u8),
                100..=107 => style.background = Colour::Indexed((code - 100 + 8) as u8),
                _ => {}
            }
        }
    }

    fn print(&mut self, character: char) {
        let width = character.width().unwrap_or(0);
        let Cursor {
            row, column, wrap, ..
        } = self.cursor;
        if width == 0 {
            // A mark joins the character before the cursor.
            let mut at = if wrap {
                column
            } else {
                column.saturating_sub(1)
            };
            if at > 0 && self.lines[row][at].text.is_empty() {
                at -= 1;
            }
            let cell = &mut self.lines[row][at];
            let narrow = !wide(&cell.text);
            cell.text.push(character);
            // U+FE0F can make the character an emoji, which takes two cells.
            if narrow && wide(&cell.text) && at + 1 < self.columns {
                let right = Cell {
                    text: String::new(),
                    style: cell.style,
                };
                self.split(row, at + 2);
                self.lines[row][at + 1] = right;
                self.advance(at + 2);
            }
            return;
        }
        if width > self.columns {
            return;
        }
        if wrap || column + width > self.columns {
            self.move_to(row, 0);
            self.line_feed();
        }
        let Cursor {
            row, column, style, ..
        } = self.cursor;
        self.split(row, column);
        self.split(row, column + width);
        self.lines[row][column] = Cell {
            text: character.into(),
            style,
        };
        if width == 2 {
            self.lines[row][column + 1] = Cell {
                text: String::new(),
                style,
            };
        }
        self.advance(column + width);
    }

    /// Leaves the cursor at `column` after a character. A full row wraps only when the next one
    /// comes.
    fn advance(&mut self, column: usize) {
        self.cursor.wrap = column >= self.columns;
        self.cursor.column = column.min(self.columns - 1);
    }

    fn move_to(&mut self, row: usize, column: usize) {
        self.cursor.row = row.min(self.rows - 1);
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.wrap = false;
    }

    fn restore(&mut self, saved: Cursor) {
        self.cursor = saved;
        self.cursor.row = saved.row.min(self.rows - 1);
        self.cursor.column = saved.column.min(self.columns - 1);
    }

    fn line_feed(&mut self) {
        self.cursor.wrap = false;
        if self.cursor.row == self.bottom {
            self.scroll(self.top, 1, true);
        } else {
            self.move_to(self.cursor.row + 1, self.cursor.column);
        }
    }

    fn reverse_index(&mut self) {
        self.cursor.wrap = false;
        if self.cursor.row == self.top {
            self.scroll(self.top, 1, false);
        } else {
            self.move_to(self.cursor.row.saturating_sub(1), self.cursor.column);
        }
    }

    /// Moves the rows from `first` to the region's end `count` rows `up` or down, the rows left
    /// behind blank.
    fn scroll(&mut self, first: usize, count: usize, up: bool) {
        let erased = self.erased();
        let region = &mut self.lines[first..=self.bottom];
        let count = count.min(region.len());
        let left = if up {
            region.rotate_left(count);
            region.len() - count..region.len()
        } else {
            region.rotate_right(count);
            0..count
        };
        region[left]
            .iter_mut()
            .for_each(|line| line.fill(Cell::blank(erased)));
    }

    /// The style of a cell an erase leaves: the background alone.
    fn erased(&self) -> Style {
        Style {
            background: self.cursor.style.background,
            ..Style::default()
        }
    }

    fn erase(&mut self, row: usize, columns: Range<usize>) {
        let blank = Cell::blank(self.erased());
        self.split(row, columns.start);
        self.split(row, columns.end);
        self.lines[row][columns].fill(blank);
    }

    /// Blanks a wide character that a change starting or ending before `column` would cut.
    fn split(&mut self, row: usize, column: usize) {
        let erased = self.erased();
        let line = &mut self.lines[row];
        if column > 0 && line.get(column).is_some_and(|cell| cell.text.is_empty()) {
            line[column - 1..=column].fill(Cell::blank(erased));
        }
    }
}

/// Whether a cell's `text` takes two cells.
fn wide(text: &str) -> bool {
    text.width() == 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What every replay starts with (fixtures/background/logs-piped.json, `duringTurn.stdout`).
    const CLEAR: &str = "\x1b[2J\x1b[m\x1b[H\x1b[2J\x1b[K";

    fn replayed(columns: u16, rows: u16, output: &str) -> String {
        let mut grid = Grid::new(columns, rows);
        grid.feed(output.as_bytes());
        grid.replay()
    }

    fn drawn(rows: &str) -> String {
        format!("{CLEAR}{rows}")
    }

    #[test]
    fn a_replay_draws_each_row_with_its_colours_and_leaves_the_cursor() {
        let output = "\x1b[H\x1b[38;2;1;2;3;1mab\x1b[m c\x1b[3;2H\x1b[48;5;9;2;3;4;5;9mz";
        assert_eq!(
            replayed(10, 3, output),
            drawn(concat!(
                "\x1b[1;1H\x1b[0;1;38;2;1;2;3mab\x1b[0m c",
                "\x1b[3;1H \x1b[0;2;3;4;5;9;48;5;9mz\x1b[m",
                "\x1b[3;3H"
            ))
        );
        // The short colour codes, the colon form and each attribute's end.
        let output = "\x1b[91;44;7;8ma\x1b[27;28;39mb\x1b[49;38:2::4:5:6mc\x1b[0;1;2;22md";
        assert_eq!(
            replayed(10, 1, output),
            drawn(concat!(
                "\x1b[1;1H\x1b[0;7;8;38;5;9;48;5;4ma\x1b[0;48;5;4mb",
                "\x1b[0;38;2;4;5;6mc\x1b[0md",
                "\x1b[1;5H"
            ))
        );
    }

    #[test]
    fn the_screen_wraps_and_scrolls_as_a_terminal() {
        assert_eq!(
            replayed(4, 2, "abcdef\r\ngh"),
            drawn("\x1b[1;1Hef\x1b[2;1Hgh\x1b[2;3H")
        );
        // A full row waits for the next character to wrap, so the last row can be filled.
        assert_eq!(
            replayed(4, 2, "\x1b[2;1Habcd"),
            drawn("\x1b[2;1Habcd\x1b[2;4H")
        );
        // A scroll region, a line feed at its end and a reverse index at its top.
        assert_eq!(
            replayed(4, 4, "1\r\n2\r\n3\r\n4\x1b[2;3r\x1b[3;1H\n\x1b[2;1H\x1bM"),
            drawn("\x1b[1;1H1\x1b[3;1H3\x1b[4;1H4\x1b[2;1H")
        );
    }

    #[test]
    fn erasing_and_editing_change_only_the_cells_they_name() {
        let filled = "abcde\r\nfghij\r\nklmno";
        let after = |edit: &str| replayed(5, 3, &format!("{filled}\x1b[2;3H{edit}"));
        let rows = |first: &str, second: &str, third: &str, cursor: &str| {
            let mut rows = String::new();
            for (at, text) in [first, second, third].iter().enumerate() {
                if !text.is_empty() {
                    rows += &format!("\x1b[{};1H{text}", at + 1);
                }
            }
            drawn(&format!("{rows}\x1b[{cursor}H"))
        };
        assert_eq!(after("\x1b[K"), rows("abcde", "fg", "klmno", "2;3"));
        assert_eq!(after("\x1b[1K"), rows("abcde", "   ij", "klmno", "2;3"));
        assert_eq!(after("\x1b[2K"), rows("abcde", "", "klmno", "2;3"));
        assert_eq!(after("\x1b[J"), rows("abcde", "fg", "", "2;3"));
        assert_eq!(after("\x1b[1J"), rows("", "   ij", "klmno", "2;3"));
        assert_eq!(after("\x1b[2J"), rows("", "", "", "2;3"));
        assert_eq!(after("\x1b[2X"), rows("abcde", "fg  j", "klmno", "2;3"));
        assert_eq!(after("\x1b[2P"), rows("abcde", "fgj", "klmno", "2;3"));
        assert_eq!(after("\x1b[2@"), rows("abcde", "fg  h", "klmno", "2;3"));
        assert_eq!(after("\x1b[L"), rows("abcde", "", "fghij", "2;1"));
        assert_eq!(after("\x1b[M"), rows("abcde", "klmno", "", "2;1"));
        assert_eq!(after("\x1b[S"), rows("fghij", "klmno", "", "2;3"));
        assert_eq!(after("\x1b[T"), rows("", "abcde", "fghij", "2;3"));
        // Cursor moves: up, down, left, right, column and row, held inside the screen.
        for (moves, cursor) in [
            ("\x1b[9A", "1;3"),
            ("\x1b[9B", "3;3"),
            ("\x1b[9D", "2;1"),
            ("\x1b[9C", "2;5"),
            ("\x1b[5G", "2;5"),
            ("\x1b[3d", "3;3"),
            ("\x1b[E", "3;1"),
            ("\x1b[F", "1;1"),
            ("\x08\x08", "2;1"),
            ("\t", "2;5"),
            ("\x1b7\x1b[H\x1b8", "2;3"),
            ("\x1b[s\x1b[H\x1b[u", "2;3"),
        ] {
            assert_eq!(
                after(moves),
                rows("abcde", "fghij", "klmno", cursor),
                "{moves:?}"
            );
        }
    }

    #[test]
    fn output_cut_between_reads_and_private_sequences_draw_nothing_of_their_own() {
        // The start of a Session's console as its worker's pseudo-console passes it on, with a
        // title of each ending.
        let start = "\x1b[?9001h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m\x1b[2J\x1b[m\x1b]0;ryuzi\x07\x1b[?1049h\x1b[H\x1b(B\x1b[2C▀▌\x1b]0;✳\x1b\\x";
        let mut grid = Grid::new(10, 2);
        for byte in start.as_bytes() {
            grid.feed(&[*byte]);
        }
        assert_eq!(grid.replay(), drawn("\x1b[1;1H  ▀▌x\x1b[1;6H"));
    }

    /// A clipboard write can be longer than any sequence kept while it waits for its end.
    #[test]
    fn a_long_control_string_cut_between_reads_draws_nothing() {
        let mut grid = Grid::new(10, 2);
        grid.feed(b"\x1b]52;c;");
        for _ in 0..100 {
            grid.feed(&[b'A'; 100]);
        }
        grid.feed(b"\x1b");
        grid.feed(b"\\x");
        assert_eq!(grid.replay(), drawn("\x1b[1;1Hx\x1b[1;2H"));
        // A notice after a string the process did not finish is drawn.
        grid.feed(b"\x1b]0;half a title");
        grid.notice("gone");
        assert!(
            grid.replay().contains("\x1b[0;2m[gone]"),
            "{:?}",
            grid.replay()
        );
    }

    #[test]
    fn the_alternate_screen_leaves_the_main_one_as_it_was() {
        let mut grid = Grid::new(10, 2);
        grid.feed(b"main\x1b[?1049h\x1b[Halt");
        assert_eq!(grid.replay(), drawn("\x1b[1;1Halt\x1b[1;4H"));
        grid.feed(b"\x1b[?1049l");
        assert_eq!(grid.replay(), drawn("\x1b[1;1Hmain\x1b[1;5H"));
    }

    #[test]
    fn a_wide_character_takes_two_cells_and_a_mark_none() {
        assert_eq!(
            replayed(6, 1, "漢e\u{301}"),
            drawn("\x1b[1;1H漢e\u{301}\x1b[1;4H")
        );
        // Overwriting either half clears the whole character.
        assert_eq!(
            replayed(6, 1, "漢字\x1b[2Gx"),
            drawn("\x1b[1;1H x字\x1b[1;3H")
        );
    }

    /// The Windows console moves two cells on after a character that U+FE0F makes an emoji, so
    /// what it writes later on the row, such as streamed text, stands where it says.
    #[test]
    fn an_emoji_made_by_a_variation_selector_takes_two_cells() {
        let row = "\x1b[1;1HA\x1b[1C⚠\u{fe0f}\x1b[1CCheck";
        assert_eq!(
            replayed(20, 1, &format!("{row}\x1b[1;12Hone")),
            drawn("\x1b[1;1HA ⚠\u{fe0f} Check one\x1b[1;15H")
        );
        // A change of its right half clears it, and it fills the last two cells of a row.
        assert_eq!(
            replayed(20, 1, &format!("{row}\x1b[1;4Hx")),
            drawn("\x1b[1;1HA  x Check\x1b[1;5H")
        );
        assert_eq!(
            replayed(4, 2, "ab⚠\u{fe0f}c"),
            drawn("\x1b[1;1Hab⚠\u{fe0f}\x1b[2;1Hc\x1b[2;2H")
        );
    }

    #[test]
    fn a_resize_keeps_the_rows_up_to_the_cursor_at_the_new_width() {
        let mut grid = Grid::new(8, 4);
        grid.feed(b"one\r\ntwo two\r\nthree");
        grid.resize(5, 2);
        assert_eq!(
            grid.replay(),
            drawn("\x1b[1;1Htwo t\x1b[2;1Hthree\x1b[2;5H")
        );
        grid.resize(8, 3);
        grid.feed(b"\x1b[3;1Hend");
        assert_eq!(
            grid.replay(),
            drawn("\x1b[1;1Htwo t\x1b[2;1Hthree\x1b[3;1Hend\x1b[3;4H")
        );
        grid.resize(10_000, 10_000);
        grid.feed(b"\x1b[5000;5000H");
        assert!(grid.replay().ends_with("\x1b[1000;1000H"));
    }

    /// Ryuzi's shell hides the console's cursor and draws its caret as an inverse cell, so the
    /// replay and a notice stand where the caret is (logs-piped.json, `cursor` and
    /// `afterSessionProcessDied`).
    #[test]
    fn a_hidden_cursor_stands_at_the_drawn_caret_and_a_notice_follows_it() {
        let mut grid = Grid::new(12, 4);
        grid.feed("\x1b[?25l\x1b[H> \x1b[7m \x1b[27m\r\nrule----\r\nfoot\x1b[1;9H".as_bytes());
        assert!(grid.replay().ends_with("\x1b[1;3H"), "{:?}", grid.replay());
        // A sequence the process did not finish does not swallow the notice.
        grid.feed(b"\x1b[38;2;");
        grid.notice("gone");
        assert_eq!(
            grid.replay(),
            drawn(concat!(
                "\x1b[1;1H> \x1b[0;7m \x1b[m",
                "\x1b[2;1H\x1b[0;2m[gone]\x1b[0m--",
                "\x1b[3;1Hfoot",
                "\x1b[3;1H"
            ))
        );
        // A cursor the Session shows stays where the console has it.
        grid.feed(b"\x1b[?25h\x1b[4;2H");
        assert!(grid.replay().ends_with("\x1b[4;2H"));
    }
}
