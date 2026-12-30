//! A reply's table as the comparator fits it to the terminal (chunk-jqy333nh.js, `Cr`, `qe` and
//! `eo`; fixtures/terminal/table-cell-wraps-120x40.json): columns as wide as their widest cells,
//! or narrower ones whose cells wrap, or, when a cell would take more than [`LINES`] lines or the
//! columns still do not fit, a list of `header: value` lines. The rows after the first [`ROWS`]
//! are only counted.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{cells, inline_marked, own_colours, unmarked, wrap, wrapped, Chars, ListRow, Mark};

/// The data rows a table draws at most.
pub(super) const ROWS: usize = 200;

/// The lines a cell takes at most in a table.
const LINES: usize = 4;

/// The narrowest column.
const COLUMN: usize = 3;

/// The cells of a rule between the rows of a list at most.
const RULE: usize = 40;

/// The cells of the place a table is drawn in that it leaves free (`we`).
const FREE: usize = 4;

/// The rows of the table that starts at `at`, and the line after it: fitted to a `place` of so
/// many cells, the terminal for a reply, in rows of at most `width` cells.
pub(super) fn table(
    lines: &[&str],
    at: usize,
    width: usize,
    place: usize,
    struck: bool,
) -> (Vec<ListRow>, usize) {
    let mut next = at + 2;
    while lines
        .get(next)
        .is_some_and(|line| line.trim().starts_with('|'))
    {
        next += 1;
    }
    let hidden = (next - at - 2).saturating_sub(ROWS);
    let columns = cells(lines[at]).len();
    let table: Vec<Vec<Chars>> = std::iter::once(at)
        .chain(at + 2..next - hidden)
        .map(|row| {
            // A row's cells after the header's last column are left out (chunk-3ng23a62.js, `Lt`).
            cells(lines[row])
                .iter()
                .take(columns)
                .map(|cell| inline_marked(cell, struck))
                .collect()
        })
        .collect();
    let room = place.saturating_sub(FREE);
    let natural = widest(&table, columns, cells_of);
    // A border before each column and one after the last, and a space on each side of a cell.
    let widths = narrowed(&table, natural, room.saturating_sub(1 + columns * 3));
    let drawn = boxed(&table, &widths, &cells(lines[at + 1]))
        .filter(|rows| rows.iter().all(|row| cells_of(row) <= room));
    let listed = drawn.is_none();
    let mut rows: Vec<Chars> = drawn.unwrap_or_else(|| list(&table, room));
    if hidden > 0 {
        if listed && !rows.is_empty() {
            rows.push(rule(room));
        }
        rows.push(unmarked(&more(hidden)));
    }
    // A list's line that is longer than the reply wraps in it.
    let rows = rows
        .into_iter()
        .flat_map(|row| match cells_of(&row) <= width {
            true => vec![(row, false, None)],
            false => wrapped(row, width)
                .into_iter()
                .map(|(row, join)| (row, false, join))
                .collect(),
        })
        .collect();
    (rows, next)
}

fn text(chars: &[(char, Option<Mark>)]) -> String {
    chars.iter().map(|c| c.0).collect()
}

fn cells_of(chars: &[(char, Option<Mark>)]) -> usize {
    drawn(&text(chars))
}

/// The cells the frame draws `text` in, by which the borders stand. [`wrap::cells`], the
/// comparator's count, gives an emoji with a variation selector one cell where the frame has two.
fn drawn(text: &str) -> usize {
    text.graphemes(true)
        .filter(|grapheme| !grapheme.starts_with(own_colours::is_mark))
        .map(UnicodeWidthStr::width)
        .sum()
}

/// Each column's widest measure of its cells, and at least [`COLUMN`].
fn widest(
    table: &[Vec<Chars>],
    columns: usize,
    measure: impl Fn(&[(char, Option<Mark>)]) -> usize,
) -> Vec<usize> {
    (0..columns)
        .map(|column| {
            table
                .iter()
                .filter_map(|row| row.get(column))
                .map(|cell| measure(cell))
                .fold(COLUMN, usize::max)
        })
        .collect()
}

/// The widths of columns that share `room` cells: each its longest word and a share of the rest by
/// how much more its natural width is; when the words do not fit, the longest words cut to one
/// limit, so that they break.
fn narrowed(table: &[Vec<Chars>], natural: Vec<usize>, room: usize) -> Vec<usize> {
    let columns = natural.len();
    let room = room.max(columns * COLUMN);
    if natural.iter().sum::<usize>() <= room {
        return natural;
    }
    let words = widest(table, columns, |cell| {
        text(cell).split(' ').map(drawn).max().unwrap_or(0)
    });
    let least: usize = words.iter().sum();
    if let Some(spare) = room.checked_sub(least) {
        // Not zero: the natural widths take more than the room, and the words do not.
        let wanted: usize = natural
            .iter()
            .zip(&words)
            .map(|(all, word)| all - word)
            .sum();
        return natural
            .iter()
            .zip(&words)
            // In floating point, as the comparator rounds the share down.
            .map(|(all, word)| word + ((all - word) as f64 / wanted as f64 * spare as f64) as usize)
            .collect();
    }
    let mut limit = room - columns.saturating_sub(1) * COLUMN;
    while words.iter().map(|word| word.min(&limit)).sum::<usize>() > room {
        limit -= 1;
    }
    words.into_iter().map(|word| word.min(limit)).collect()
}

/// The lines of `cell` in a column `width` cells wide: wrapped as a reply's lines, but a space
/// that starts a line is drawn.
fn cell_lines(cell: &[(char, Option<Mark>)], width: usize) -> Vec<Chars> {
    let whole = text(cell);
    // A line the frame would draw wider than the column is wrapped narrower.
    let mut room = width;
    let lines = loop {
        let lines = wrap::kept(whole.trim_end(), room);
        if room <= 1 || lines.len() > LINES || lines.iter().all(|line| drawn(line) <= width) {
            break lines;
        }
        room -= 1;
    };
    let mut source = cell.iter().cloned();
    let lines: Vec<Chars> = lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.chars()
                .map(|c| source.find(|(next, _)| *next == c).unwrap_or((c, None)))
                .collect()
        })
        .collect();
    if lines.is_empty() {
        return vec![Chars::new()];
    }
    lines
}

/// The table in columns of `widths`, the header's cells centred and the others where the
/// delimiter row's colons put them, a shorter cell in the middle of its row; none when a cell
/// takes more than [`LINES`] lines.
fn boxed(table: &[Vec<Chars>], widths: &[usize], delimiters: &[String]) -> Option<Vec<Chars>> {
    let border = |left: &str, middle: &str, right: &str| {
        let parts: Vec<String> = widths.iter().map(|width| "─".repeat(width + 2)).collect();
        unmarked(&format!("{left}{}{right}", parts.join(middle)))
    };
    let mut rows = vec![border("┌", "┬", "┐")];
    for (index, row) in table.iter().enumerate() {
        let row: Vec<Vec<Chars>> = widths
            .iter()
            .enumerate()
            .map(|(column, &width)| {
                cell_lines(row.get(column).map_or(&[][..], Vec::as_slice), width)
            })
            .collect();
        let height = row.iter().map(Vec::len).max().unwrap_or(1);
        if height > LINES {
            return None;
        }
        for line in 0..height {
            let mut drawn = unmarked("│");
            for (column, cell) in row.iter().enumerate() {
                let text = line
                    .checked_sub((height - cell.len()) / 2)
                    .and_then(|at| cell.get(at))
                    .map_or(&[][..], Vec::as_slice);
                let room = widths[column].saturating_sub(cells_of(text));
                let delimiter = delimiters.get(column).map_or("", String::as_str);
                let before = match (delimiter.starts_with(':'), delimiter.ends_with(':')) {
                    _ if index == 0 => room / 2,
                    (true, true) => room / 2,
                    (false, true) => room,
                    _ => 0,
                };
                drawn.extend(unmarked(&" ".repeat(before + 1)));
                drawn.extend_from_slice(text);
                drawn.extend(unmarked(&format!("{} │", " ".repeat(room - before))));
            }
            rows.push(drawn);
        }
        if index == 0 || index + 1 < table.len() {
            rows.push(border("├", "┼", "┤"));
        }
    }
    rows.push(border("└", "┴", "┘"));
    Some(rows)
}

/// Each row as a line for each of its cells, `header: value` with the header in bold, and a rule
/// between the rows. A table of a header alone lists its cells without one.
fn list(table: &[Vec<Chars>], room: usize) -> Vec<Chars> {
    let (headers, rows) = match table {
        [_] => (None, table),
        _ => (table.first(), table.get(1..).unwrap_or_default()),
    };
    let mut out: Vec<Chars> = Vec::new();
    for row in rows {
        let mut entry = Vec::new();
        // A row with fewer cells than the header has empty ones.
        let columns = row.len().max(headers.map_or(0, Vec::len));
        for column in 0..columns {
            let cell = row.get(column).map_or(&[][..], Vec::as_slice);
            let label = headers
                .and_then(|headers| headers.get(column))
                .map_or(String::new(), |header| text(header).trim().to_owned());
            if label.is_empty() && cell.iter().all(|c| c.0.is_whitespace()) {
                continue;
            }
            let first = match label.as_str() {
                "" => room,
                _ => room.saturating_sub(drawn(&label) + 2),
            };
            let mut values = filled(cell, first.max(10), room.saturating_sub(2)).into_iter();
            let mut line: Chars = Vec::new();
            if !label.is_empty() {
                line.extend(format!("{label}:").chars().map(|c| (c, Some(Mark::Bold))));
                line.push((' ', None));
            }
            line.extend(values.next().unwrap_or_default());
            entry.push(line);
            entry.extend(values.map(|value| {
                let mut line = unmarked("  ");
                line.extend(value);
                line
            }));
        }
        if entry.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(rule(room));
        }
        out.extend(entry);
    }
    out
}

/// The words of `value` in rows, the first of at most `first` cells and the others of `rest`, a
/// longer word alone on its row.
fn filled(value: &[(char, Option<Mark>)], first: usize, rest: usize) -> Vec<Chars> {
    let mut rows: Vec<Chars> = Vec::new();
    let mut used = 0;
    for word in value
        .split(|c| c.0.is_whitespace())
        .filter(|word| !word.is_empty())
    {
        let length = cells_of(word);
        let width = if rows.len() <= 1 { first } else { rest };
        match rows.last_mut() {
            Some(row) if used + 1 + length <= width => {
                // The space between two words of one mark has it too.
                let mark = row.last().and_then(|c| c.1.clone());
                row.push((' ', mark.filter(|mark| word[0].1.as_ref() == Some(mark))));
                row.extend_from_slice(word);
                used += 1 + length;
            }
            _ => {
                rows.push(word.to_vec());
                used = length;
            }
        }
    }
    rows
}

fn rule(room: usize) -> Chars {
    unmarked(&"─".repeat(room.min(RULE)))
}

/// The line that stands for `hidden` rows, their count grouped in thousands.
pub(super) fn more(hidden: usize) -> String {
    let digits = hidden.to_string();
    let mut count = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            count.push(',');
        }
        count.push(digit);
    }
    let rows = if hidden == 1 { "row" } else { "rows" };
    format!("… {count} more {rows} not shown")
}
