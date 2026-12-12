//! A reply's markdown as the comparator draws it without colors
//! (fixtures/terminal/reply-rendering-120x40.json and reply-rendering-80x24.json): headings and
//! paragraphs as their text, emphasis, code and link markers removed (a link shows its text),
//! bullets as '- ' nested two columns further in per level, numbered items as written, fenced
//! code verbatim without its fences, and a table drawn with box-drawing lines, a rule between
//! every two rows. Blocks are separated by one blank row; each source line of a paragraph keeps
//! its own rows, wrapped at words as the comparator wraps a reply's lines ([`wrap::hard`]).

use unicode_width::UnicodeWidthStr;

use super::wrap;

/// The rows of `text` in a column `width` cells wide.
pub fn rows(text: &str, width: usize) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        let (block, next) = if let Some(fence) = fence(line) {
            code(&lines, at, fence)
        } else if let Some(title) = heading(line) {
            (wrapped(&inline(title), width), at + 1)
        } else if is_table(&lines, at) {
            table(&lines, at)
        } else if item(line).is_some() {
            list(&lines, at, width)
        } else {
            paragraph(&lines, at, width)
        };
        blocks.push(block);
        at = next;
    }
    let mut rows = Vec::new();
    for (index, block) in blocks.into_iter().enumerate() {
        if index > 0 {
            rows.push(String::new());
        }
        rows.extend(block);
    }
    rows
}

/// A line's rows, wrapped at words as the comparator wraps a reply's lines: a word longer than the
/// row starts on the row of the word before it unless that takes more rows, and after a row that
/// is exactly full the next holds one cell less ([`wrap::hard`], evidence
/// 694b6f36-cf78-48de-b5e2-598987e0358d and 0a59ade9-9b6a-470f-883a-bb7feeb07bcf). The space a
/// row ends with is not drawn. An empty line keeps one row.
fn wrapped(line: &str, width: usize) -> Vec<String> {
    match line.is_empty() {
        true => vec![String::new()],
        false => wrap::hard(line, width)
            .into_iter()
            .map(|row| row.trim_end_matches(' ').to_owned())
            .collect(),
    }
}

/// The fence a code block starts with: three or more backticks or tildes.
fn fence(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    ["```", "~~~"].into_iter().find_map(|marker| {
        let run = trimmed.len() - trimmed.trim_start_matches(&marker[..1]).len();
        (trimmed.starts_with(marker)).then(|| &trimmed[..run])
    })
}

/// The lines of a fenced code block from its opening fence at `at`, and the line after its
/// closing fence (or the end).
fn code(lines: &[&str], at: usize, fence: &str) -> (Vec<String>, usize) {
    let mut rows = Vec::new();
    let mut next = at + 1;
    while next < lines.len() {
        let line = lines[next];
        next += 1;
        if line.trim_start().starts_with(fence) && line.trim().chars().all(|c| fence.contains(c)) {
            break;
        }
        rows.push(line.to_owned());
    }
    (rows, next)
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

/// A list item: its nesting level (two columns per level), its marker as drawn and its text.
fn item(line: &str) -> Option<(usize, String, &str)> {
    let rest = line.trim_start_matches(' ');
    let level = (line.len() - rest.len()) / 2;
    if let Some(text) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|marker| rest.strip_prefix(marker))
    {
        return Some((level, "- ".to_owned(), text));
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = &rest[digits..];
    match (digits, after.chars().next()) {
        (1..=9, Some('.' | ')')) if after[1..].starts_with(' ') => {
            Some((level, format!("{} ", &rest[..=digits]), &after[2..]))
        }
        _ => None,
    }
}

/// The rows of the list that starts at `at`, and the line after it.
fn list(lines: &[&str], at: usize, width: usize) -> (Vec<String>, usize) {
    let mut rows = Vec::new();
    let mut next = at;
    while let Some((level, marker, text)) = lines.get(next).and_then(|line| item(line)) {
        let indent = "  ".repeat(level);
        let hanging = " ".repeat(indent.len() + marker.width());
        let room = width.saturating_sub(hanging.len());
        for (index, row) in wrapped(&inline(text), room).into_iter().enumerate() {
            rows.push(match index {
                0 => format!("{indent}{marker}{row}"),
                _ => format!("{hanging}{row}"),
            });
        }
        next += 1;
    }
    (rows, next)
}

/// The rows of the paragraph that starts at `at`, each line on rows of its own, and the line
/// after it. A line keeps the spaces it ends with: one that wraps after a full row takes a blank
/// row (P03-wrap-cells.json, cases iw-sp-m and iw-sp-80-m). Two or more spaces before the
/// paragraph's next line are a hard break, drawn without them (evidence
/// 4b34a15c-e023-49d6-a847-70c41febc9f7, cases iw-sp2-m and iw-sp2-80-m). Other whitespace around
/// a line is dropped.
fn paragraph(lines: &[&str], at: usize, width: usize) -> (Vec<String>, usize) {
    let continues = |next: usize| {
        lines.get(next).is_some_and(|line| {
            let starts_block = next > at
                && (fence(line).is_some() || heading(line).is_some() || item(line).is_some());
            !line.trim().is_empty() && !starts_block
        })
    };
    let mut rows = Vec::new();
    let mut next = at;
    while continues(next) {
        let mut line = lines[next]
            .trim_start()
            .trim_end_matches(|c: char| c != ' ' && c.is_whitespace());
        if continues(next + 1) && line.ends_with("  ") {
            line = line.trim_end_matches(' ');
        }
        rows.extend(wrapped(&inline(line), width));
        next += 1;
    }
    (rows, next)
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
/// emphasis delimiters (`**`, `__`, `*`, `_`) that close later on the line; a backslash escapes
/// the character after it.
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
                let double = chars.get(at + 1) == Some(&c);
                let marker: &[char] = if double { &[c, c] } else { &[c] };
                let start = at + marker.len();
                let opens = chars.get(start).is_some_and(|next| !next.is_whitespace())
                    && (c == '*' || at == 0 || !chars[at - 1].is_alphanumeric());
                match closing(&chars, start, marker).filter(|&end| {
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
                        out.extend(marker);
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
