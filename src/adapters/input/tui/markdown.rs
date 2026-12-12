//! A reply's markdown as the comparator draws it without colors
//! (fixtures/terminal/reply-rendering-120x40.json, reply-rendering-80x24.json and
//! reply-wrap-and-markdown.json): headings and paragraphs as their text, emphasis, code and link
//! markers removed (a link shows its text), bullets as '- ' and numbered items renumbered from
//! the list's first, a nested list one column past its parent's marker, fenced and indented code
//! without its fences or indentation, a block quote after '▎ ', and a table drawn with
//! box-drawing lines, a rule between every two rows.
//!
//! The rows are laid out as the comparator's reply component lays them out (chunk-jqy333nh.js):
//! paragraphs, headings, code and blank lines gather into one text, each source line of which
//! keeps its own rows, wrapped at words as the comparator wraps a reply's lines ([`wrap::hard`]);
//! a list, a table or a block quote is drawn on its own, after the text before it is drawn
//! without the whitespace it ends with (P03-reply-line-before-block.json).

use unicode_width::UnicodeWidthStr;

use super::wrap;

/// The rows of `text` in a column `width` cells wide. Line ends of CR LF or a lone CR are read
/// as LF, as the comparator's lexer reads them (fixtures/terminal/reply-line-before-block.json,
/// cr-lf-at-full-width).
pub fn rows(text: &str, width: usize) -> Vec<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut reply = Reply {
        width,
        ..Reply::default()
    };
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        at = if blank(line) {
            reply.prose.push('\n');
            skip(&lines, at, blank)
        } else if indented(line) {
            let (code, next) = indented_code(&lines, at);
            reply.text(&code, 1);
            next
        } else if let Some(fence) = fence(line) {
            let (code, next) = code(&lines, at, fence);
            reply.text(&code, 1);
            next
        } else if let Some(title) = heading(line) {
            reply.text(&inline(title), 2);
            skip(&lines, at + 1, str::is_empty)
        } else if is_table(&lines, at) {
            let (rows, next) = table(&lines, at);
            reply.block(rows, Drawn::Block);
            next
        } else if quote(line).is_some() {
            let (rows, next) = quotation(&lines, at, width);
            reply.block(rows, Drawn::Block);
            next
        } else if item(line).is_some() {
            let (rows, next) = list(&lines, at, width);
            reply.block(rows, Drawn::List);
            next
        } else {
            let (text, next) = paragraph(&lines, at);
            reply.text(&text, 1);
            next
        };
    }
    reply.flush();
    reply.rows
}

/// What a reply drew last, which decides the blank row before what follows.
#[derive(Clone, Copy, Default, PartialEq)]
enum Drawn {
    #[default]
    Nothing,
    Prose,
    List,
    Block,
}

#[derive(Default)]
struct Reply {
    width: usize,
    rows: Vec<String>,
    /// The paragraphs, headings, code and blank lines since the last list, table or block
    /// quote, as the comparator gathers them: a paragraph's text and a line end, a heading's and
    /// two, code's and one, and one line end for a run of blank lines.
    prose: String,
    drawn: Drawn,
    /// Whether the prose drawn last ended with a blank line, or only blank lines came after it.
    blank_line: bool,
}

impl Reply {
    /// Adds `text` and `ends` line ends to the prose.
    fn text(&mut self, text: &str, ends: usize) {
        self.prose.push_str(text);
        self.prose.push_str(&"\n".repeat(ends));
    }

    /// Draws the prose gathered, without the line ends it starts with or the whitespace it ends
    /// with, after a blank row unless it is the reply's first or follows a list with no blank
    /// line between.
    fn flush(&mut self) {
        let prose = std::mem::take(&mut self.prose);
        if prose.is_empty() {
            return;
        }
        let text = prose.trim_start_matches('\n').trim_end();
        if text.is_empty() {
            self.blank_line = true;
            return;
        }
        let blank_row = match self.drawn {
            Drawn::Nothing => false,
            Drawn::List => prose.starts_with('\n'),
            Drawn::Prose | Drawn::Block => true,
        };
        if blank_row {
            self.rows.push(String::new());
        }
        for line in text.split('\n') {
            self.rows.extend(wrapped(line, self.width));
        }
        self.drawn = Drawn::Prose;
        self.blank_line = ends_with_blank_line(&prose);
    }

    /// Draws a list, a table or a block quote after the prose before it, a blank row between
    /// them when that prose ended with a blank line or a table or a block quote is on either
    /// side.
    fn block(&mut self, rows: Vec<String>, drawn: Drawn) {
        self.flush();
        if self.drawn != Drawn::Nothing
            && (drawn == Drawn::Block || self.drawn == Drawn::Block || self.blank_line)
        {
            self.rows.push(String::new());
        }
        self.rows.extend(rows);
        self.drawn = drawn;
        self.blank_line = false;
    }
}

/// Whether `prose` ends with a line end that only whitespace separates from the one before it.
fn ends_with_blank_line(prose: &str) -> bool {
    prose.strip_suffix('\n').is_some_and(|rest| {
        rest.trim_end_matches(|c: char| c.is_whitespace() && c != '\n')
            .ends_with('\n')
    })
}

/// Whether `line` holds only spaces and tabs.
fn blank(line: &str) -> bool {
    line.trim_matches([' ', '\t']).is_empty()
}

/// The first line from `from` that `skipped` does not hold for, or the end.
fn skip(lines: &[&str], from: usize, skipped: impl Fn(&str) -> bool) -> usize {
    (from..lines.len())
        .find(|&at| !skipped(lines[at]))
        .unwrap_or(lines.len())
}

/// The spaces `line` starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A line's rows, wrapped at words as the comparator wraps a reply's lines: a word longer than the
/// row starts on the row of the word before it unless that takes more rows, and after a row that
/// is exactly full the next holds one cell less ([`wrap::hard`], evidence
/// 694b6f36-cf78-48de-b5e2-598987e0358d and 0a59ade9-9b6a-470f-883a-bb7feeb07bcf). A tab moves to
/// the next multiple of eight cells from the line's first column before the line is wrapped
/// (reply-wrap-and-markdown.json, leading). The space a row ends with is not drawn. An empty line
/// keeps one row.
fn wrapped(line: &str, width: usize) -> Vec<String> {
    let mut expanded = String::new();
    for (index, piece) in line.split('\t').enumerate() {
        if index > 0 {
            expanded.push_str(&" ".repeat(8 - wrap::cells(&expanded) % 8));
        }
        expanded.push_str(piece);
    }
    wrap::hard(&expanded, width)
        .into_iter()
        .map(|row| row.trim_end_matches(' ').to_owned())
        .collect()
}

/// Whether `line` starts indented code: four spaces, or a tab after up to three.
fn indented(line: &str) -> bool {
    !blank(line) && (indent(line) >= 4 || line[indent(line)..].starts_with('\t'))
}

/// The text of the indented code that starts at `at`, each line without four columns of its
/// indentation, and the line after the blank lines that follow it, which it takes
/// (reply-wrap-and-markdown.json, leading: the next paragraph follows with no blank row).
fn indented_code(lines: &[&str], at: usize) -> (String, usize) {
    let mut end = at;
    let mut next = at;
    while let Some(line) = lines.get(next) {
        if indented(line) {
            end = next + 1;
        } else if !blank(line) {
            break;
        }
        next += 1;
    }
    let text: Vec<&str> = lines[at..end]
        .iter()
        .map(|line| {
            let rest = &line[indent(line).min(3)..];
            match (indent(line).min(3), rest.chars().next()) {
                (3, Some(' ')) | (0, Some('\t')) => &rest[1..],
                _ => rest,
            }
        })
        .collect();
    (text.join("\n"), next)
}

/// The fence a code block starts with: three or more backticks or tildes.
fn fence(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    ["```", "~~~"].into_iter().find_map(|marker| {
        let run = trimmed.len() - trimmed.trim_start_matches(&marker[..1]).len();
        (trimmed.starts_with(marker)).then(|| &trimmed[..run])
    })
}

/// The text of a fenced code block from its opening fence at `at`, and the line after its
/// closing fence (or the end).
fn code(lines: &[&str], at: usize, fence: &str) -> (String, usize) {
    let mut text = Vec::new();
    let mut next = at + 1;
    while next < lines.len() {
        let line = lines[next];
        next += 1;
        if line.trim_start().starts_with(fence) && line.trim().chars().all(|c| fence.contains(c)) {
            break;
        }
        text.push(line);
    }
    (text.join("\n"), next)
}

/// The text of an ATX heading.
fn heading(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let level = trimmed.len() - trimmed.trim_start_matches('#').len();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some(rest.trim().trim_end_matches('#').trim_end())
}

/// A list item: the spaces before its marker, its number (none for a bullet), the width of its
/// marker as written and its text.
fn item(line: &str) -> Option<(usize, Option<u64>, usize, &str)> {
    let rest = &line[indent(line)..];
    if let Some(text) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|marker| rest.strip_prefix(marker))
    {
        return Some((indent(line), None, 1, text));
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = &rest[digits..];
    match (digits, after.chars().next()) {
        (1..=9, Some('.' | ')')) if after[1..].starts_with(' ') => Some((
            indent(line),
            rest[..digits].parse().ok(),
            digits + 1,
            &after[2..],
        )),
        _ => None,
    }
}

/// An open list: the column its items' text starts at in the source, the column its markers
/// are drawn at, the width of the marker drawn last, and its first and next number (none for
/// bullets).
struct Open {
    content: usize,
    column: usize,
    marker: usize,
    numbers: Option<(u64, u64)>,
}

/// The rows of the list that starts at `at`, and the line after it. An item whose marker is at
/// or past the text of the item before it starts a list nested in that item, drawn one column
/// past that item's marker; a numbered item is drawn with its list's first number and its place
/// in the list, as a letter in a list nested once and a roman numeral in one nested twice
/// (chunk-8ztk2q1k.js, x4i; reply-wrap-and-markdown.json, md-lists).
fn list(lines: &[&str], at: usize, width: usize) -> (Vec<String>, usize) {
    let mut open: Vec<Open> = Vec::new();
    let mut rows = Vec::new();
    let mut next = at;
    while let Some((spaces, number, written, text)) = lines.get(next).and_then(|line| item(line)) {
        let depth = open
            .iter()
            .take_while(|list| list.content <= spaces)
            .count();
        open.truncate(depth + 1);
        if open
            .get(depth)
            .is_some_and(|list| list.numbers.is_some() != number.is_some())
        {
            open.truncate(depth);
        }
        match open.get_mut(depth) {
            Some(list) => {
                if let Some((_, next)) = &mut list.numbers {
                    *next += 1;
                }
            }
            None => {
                let column = open.last().map_or(0, |list| list.column + list.marker + 1);
                open.push(Open {
                    content: 0,
                    column,
                    marker: 0,
                    numbers: number.map(|first| (first, first)),
                });
            }
        }
        let list = &mut open[depth];
        let marker = match list.numbers {
            None => "-".to_owned(),
            Some((first, number)) => format!("{}.", numeral(depth, first, number)),
        };
        list.content = spaces + written + 1;
        list.marker = marker.width();
        let hanging = list.column + list.marker + 1;
        for (index, row) in wrapped(&inline(text), width.saturating_sub(hanging))
            .into_iter()
            .enumerate()
        {
            rows.push(match index {
                0 => format!("{}{marker} {row}", " ".repeat(list.column)),
                _ => format!("{}{row}", " ".repeat(hanging)),
            });
        }
        next += 1;
    }
    (rows, next)
}

/// An item's number in a list nested `depth` times whose first number is `first`.
fn numeral(depth: usize, first: u64, number: u64) -> String {
    match depth {
        1 if first >= 1 => {
            let mut letters = String::new();
            let mut left = number;
            while left > 0 {
                left -= 1;
                letters.insert(0, char::from(b'a' + (left % 26) as u8));
                left /= 26;
            }
            letters
        }
        2 if first >= 1 && number <= 3999 => {
            const ROMAN: [(u64, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut roman = String::new();
            let mut left = number;
            for (value, numeral) in ROMAN {
                while left >= value {
                    roman.push_str(numeral);
                    left -= value;
                }
            }
            roman
        }
        _ => number.to_string(),
    }
}

/// The text of a block quote's line: after up to three spaces, '>' and the space after it.
fn quote(line: &str) -> Option<&str> {
    let rest = line[indent(line).min(3)..].strip_prefix('>')?;
    Some(rest.strip_prefix([' ', '\t']).unwrap_or(rest))
}

/// The rows of the block quote that starts at `at`, and the line after it: its text drawn as a
/// reply is, two cells narrower, each row after '▎ ' (reply-wrap-and-markdown.json, md-fence).
fn quotation(lines: &[&str], at: usize, width: usize) -> (Vec<String>, usize) {
    let next = skip(lines, at, |line| quote(line).is_some());
    let text: Vec<&str> = lines[at..next]
        .iter()
        .filter_map(|line| quote(line))
        .collect();
    let rows = rows(&text.join("\n"), width.saturating_sub(2))
        .into_iter()
        .map(|row| format!("▎ {row}"))
        .collect();
    (rows, next)
}

/// The text of the paragraph that starts at `at`, and the line after it: its lines as they are
/// written, but two or more spaces directly before the paragraph's next line are a hard break,
/// drawn without them (chunk-3ng23a62.js, Hi; evidence 4b34a15c-e023-49d6-a847-70c41febc9f7,
/// cases iw-sp2-m and iw-sp2-80-m). Any other whitespace there stays, so after a full row it
/// wraps to a blank row (fixtures/terminal/reply-tab-before-line-break.json). A blank line, a
/// fence, a heading, a block quote, a bullet or an item numbered 1 ends the paragraph
/// (chunk-3ng23a62.js, Fe).
fn paragraph(lines: &[&str], at: usize) -> (String, usize) {
    let interrupts = |next: usize| {
        let line = lines[next];
        blank(line)
            || indent(line) <= 3
                && (fence(line).is_some()
                    || heading(line).is_some()
                    || quote(line).is_some()
                    || is_table(lines, next)
                    || item(line).is_some_and(|(_, number, _, _)| number.is_none_or(|n| n == 1)))
    };
    let next = (at + 1..lines.len())
        .find(|&next| interrupts(next))
        .unwrap_or(lines.len());
    let text: Vec<String> = (at..next)
        .map(|line| match lines[line] {
            text if line + 1 < next && text.ends_with("  ") => inline(text.trim_end_matches(' ')),
            text => inline(text),
        })
        .collect();
    (text.join("\n"), next)
}

/// Whether a table starts at `at`: a row of cells, then a delimiter row.
fn is_table(lines: &[&str], at: usize) -> bool {
    let row = |line: &str| line.trim().starts_with('|');
    let delimiter = |line: &str| {
        let cells = cells(line);
        !cells.is_empty()
            && cells.iter().all(|cell| {
                cell.contains('-') && cell.chars().all(|c| matches!(c, '-' | ':' | ' '))
            })
    };
    row(lines[at]) && lines.get(at + 1).is_some_and(|line| delimiter(line))
}

/// The cells of a table row, trimmed.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(|cell| cell.trim().to_owned()).collect()
}

/// The rows of the table that starts at `at`, and the line after it: each column as wide as its
/// widest cell and a space on each side, the cells left-aligned.
fn table(lines: &[&str], at: usize) -> (Vec<String>, usize) {
    let mut table: Vec<Vec<String>> =
        vec![cells(lines[at]).iter().map(|cell| inline(cell)).collect()];
    let mut next = at + 2;
    while let Some(line) = lines.get(next).filter(|line| line.trim().starts_with('|')) {
        table.push(cells(line).iter().map(|cell| inline(cell)).collect());
        next += 1;
    }
    let columns = table.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            table
                .iter()
                .filter_map(|row| row.get(column))
                .map(|cell| cell.width())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let rule = |left: &str, middle: &str, right: &str| {
        let parts: Vec<String> = widths.iter().map(|width| "─".repeat(width + 2)).collect();
        format!("{left}{}{right}", parts.join(middle))
    };
    let mut rows = vec![rule("┌", "┬", "┐")];
    for (index, row) in table.iter().enumerate() {
        if index > 0 {
            rows.push(rule("├", "┼", "┤"));
        }
        let parts: Vec<String> = widths
            .iter()
            .enumerate()
            .map(|(column, width)| {
                let cell = row.get(column).map_or("", String::as_str);
                format!(" {cell}{} ", " ".repeat(width - cell.width()))
            })
            .collect();
        rows.push(format!("│{}│", parts.join("│")));
    }
    rows.push(rule("└", "┴", "┘"));
    (rows, next)
}

/// Inline text with its markers removed: code spans as their text, links as their text, and
/// emphasis delimiters (`***`, `**`, `*` and the same of `_`) that close later on the line; a
/// backslash escapes the character after it.
fn inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '\\' if chars
                .get(at + 1)
                .is_some_and(|next| next.is_ascii_punctuation()) =>
            {
                out.push(chars[at + 1]);
                at += 2;
            }
            '`' => match closing(&chars, at + 1, &['`']) {
                Some(end) => {
                    out.extend(&chars[at + 1..end]);
                    at = end + 1;
                }
                None => {
                    out.push(c);
                    at += 1;
                }
            },
            '[' => match link(&chars, at) {
                Some((label, end)) => {
                    out.push_str(&inline(&label));
                    at = end;
                }
                None => {
                    out.push(c);
                    at += 1;
                }
            },
            '*' | '_' => {
                let run = chars[at..].iter().take_while(|&&next| next == c).count();
                let marker = vec![c; run.min(3)];
                let start = at + marker.len();
                let opens = chars.get(start).is_some_and(|next| !next.is_whitespace())
                    && (c == '*' || at == 0 || !chars[at - 1].is_alphanumeric());
                match closing(&chars, start, &marker).filter(|&end| {
                    opens
                        && end > start
                        && !chars[end - 1].is_whitespace()
                        && (c == '*'
                            || chars
                                .get(end + marker.len())
                                .is_none_or(|after| !after.is_alphanumeric()))
                }) {
                    Some(end) => {
                        out.push_str(&inline(&chars[start..end].iter().collect::<String>()));
                        at = end + marker.len();
                    }
                    None => {
                        out.extend(&marker);
                        at = start;
                    }
                }
            }
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

/// Where `marker` next occurs in `chars` from `from`.
fn closing(chars: &[char], from: usize, marker: &[char]) -> Option<usize> {
    (from..chars.len()).find(|&at| chars[at..].starts_with(marker))
}

/// A link `[label](target)` starting at `at`: its label and the index after it.
fn link(chars: &[char], at: usize) -> Option<(String, usize)> {
    let close = closing(chars, at + 1, &[']'])?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = closing(chars, close + 2, &[')'])?;
    Some((chars[at + 1..close].iter().collect(), end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reply of fixtures/terminal/reply-rendering-120x40.json's markdown variant (evidence
    /// ee1ce2ba-7464-47d5-aa8a-35a88bf3bb91, sse/markdown.sse), drawn after '● ' and two spaces.
    const MARKDOWN: &str = "# Release notes\n\nHere is **bold text**, *italic text* and \
                            `inline code` in one line.\n\n## Lists\n\n- First bullet\n- Second \
                            bullet with **bold**\n  - Nested bullet\n\n1. First step\n2. Second \
                            step\n3. Third step\n\n```python\ndef greet(name):\n    return \
                            f\"Hello, {name}!\"\n```\n\n| Name | Value |\n| --- | --- |\n| alpha \
                            | 1 |\n| beta | 22 |\n\nSee [the docs](https://example.com/docs) for \
                            more.";

    #[test]
    fn markdown_is_drawn_without_its_markers() {
        assert_eq!(
            rows(MARKDOWN, 118),
            [
                "Release notes",
                "",
                "Here is bold text, italic text and inline code in one line.",
                "",
                "Lists",
                "",
                "- First bullet",
                "- Second bullet with bold",
                "  - Nested bullet",
                "",
                "1. First step",
                "2. Second step",
                "3. Third step",
                "",
                "def greet(name):",
                "    return f\"Hello, {name}!\"",
                "",
                "┌───────┬───────┐",
                "│ Name  │ Value │",
                "├───────┼───────┤",
                "│ alpha │ 1     │",
                "├───────┼───────┤",
                "│ beta  │ 22    │",
                "└───────┴───────┘",
                "",
                "See the docs for more.",
            ]
        );
    }

    #[test]
    fn markers_inside_words_and_unclosed_ones_stay() {
        assert_eq!(
            inline("snake_case_name and 2 * 3"),
            "snake_case_name and 2 * 3"
        );
        assert_eq!(inline("an *unclosed marker"), "an *unclosed marker");
        assert_eq!(inline(r"a \*literal\* star"), "a *literal* star");
        assert_eq!(inline("__strong__ and _em_"), "strong and em");
    }

    #[test]
    fn paragraph_lines_keep_their_rows_and_wrap_at_words() {
        assert_eq!(rows("one two three\nfour", 8), ["one two", "three", "four"]);
    }
}
