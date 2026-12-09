//! Breaking text into rows: at words, for a dialog, a reply or a notice, or by character, for a
//! path in a dialog. Words are measured in the cells of their whole graphemes as the comparator
//! counts them ([`draft::grapheme_cells`]), which is one per character for a dialog's text
//! (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json).

use unicode_segmentation::UnicodeSegmentation;

use super::draft;

/// Breaks `text` at spaces into rows of at most `width` cells, filling each row greedily. A word
/// wider than a row is broken by grapheme.
pub fn words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        let length = cells(word);
        if used > 0 && used + 1 + length <= width {
            row.push(' ');
            row.push_str(word);
            used += 1 + length;
            continue;
        }
        if used > 0 {
            rows.push(std::mem::take(&mut row));
        }
        let mut pieces = graphemes(word, width);
        let last = pieces.pop().unwrap_or_default();
        rows.extend(pieces);
        used = cells(&last);
        row = last;
    }
    if used > 0 || rows.is_empty() {
        rows.push(row);
    }
    rows
}

/// Breaks `text` into rows at most `width` cells wide as the comparator wraps a notice or the
/// no-match row (evidence 72a1d676, long80 and long120): each line at single spaces, filling
/// rows greedily, the space at a break ending the row it follows; after a row that is exactly
/// full, the space is dropped. A word wider than a row is broken by grapheme, from the row it
/// follows unless that takes more rows than starting a new one.
pub fn hard(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    text.split('\n')
        .flat_map(|line| hard_line(line, width))
        .collect()
}

fn hard_line(line: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for (index, word) in line.split(' ').enumerate() {
        let length = cells(word);
        let mut used = rows.last().map_or(0, |row| cells(row));
        if index > 0 && used >= width {
            rows.push(String::new());
            used = 0;
        } else if index > 0 {
            push(&mut rows, " ");
            used += 1;
        }
        if length > width {
            let this_row = 1 + (length - (width - used) - 1) / width;
            let next_row = (length - 1) / width;
            if next_row < this_row {
                rows.push(String::new());
            }
            break_word(&mut rows, word, width);
            continue;
        }
        if used > 0 && length > 0 && used + length > width {
            rows.push(String::new());
        }
        push(&mut rows, word);
    }
    rows
}

/// Adds `word` to the last row and the ones after it, grapheme by grapheme, starting a row at
/// each grapheme that would not fit and after each grapheme that fills one.
fn break_word(rows: &mut Vec<String>, word: &str, width: usize) {
    let mut used = rows.last().map_or(0, |row| cells(row));
    let mut graphemes = word.graphemes(true).peekable();
    while let Some(grapheme) = graphemes.next() {
        let length = draft::grapheme_cells(grapheme);
        if used + length > width {
            rows.push(String::new());
            used = 0;
        }
        push(rows, grapheme);
        used += length;
        if used == width && graphemes.peek().is_some() {
            rows.push(String::new());
            used = 0;
        }
    }
}

fn push(rows: &mut [String], text: &str) {
    if let Some(row) = rows.last_mut() {
        row.push_str(text);
    }
}

/// The cells `text` takes, grapheme by grapheme.
pub fn cells(text: &str) -> usize {
    text.graphemes(true).map(draft::grapheme_cells).sum()
}

/// `text` broken into rows of at most `width` cells, by whole graphemes.
pub fn graphemes(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        let length = draft::grapheme_cells(grapheme);
        if used > 0 && used + length > width {
            rows.push(String::new());
            used = 0;
        }
        push(&mut rows, grapheme);
        used += length;
    }
    rows
}

/// Breaks `text` into rows of exactly `width` characters, the last one shorter, without regard
/// to spaces or separators.
pub fn characters(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars
        .chunks(width.max(1))
        .map(|chunk| chunk.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAFETY: &str = "Quick safety check: Is this a project you created or one you trust? \
        (Like your own code, a well-known open source project, or work from your team). If not, \
        take a moment to review what's in this folder first.";

    #[test]
    fn the_safety_paragraph_at_120_columns() {
        assert_eq!(
            words(SAFETY, 118),
            [
                "Quick safety check: Is this a project you created or one you trust? (Like your \
                 own code, a well-known open source",
                "project, or work from your team). If not, take a moment to review what's in this \
                 folder first.",
            ]
        );
    }

    #[test]
    fn the_safety_paragraph_at_80_columns() {
        let rows = words(SAFETY, 78);
        let widths: Vec<usize> = rows.iter().map(|row| row.chars().count()).collect();
        assert_eq!(widths, [78, 76, 52]);
        assert_eq!(
            rows[2],
            "take a moment to review what's in this folder first."
        );
    }

    #[test]
    fn a_long_word_is_broken_by_character() {
        assert_eq!(words("ab abcdefg", 3), ["ab", "abc", "def", "g"]);
        assert_eq!(words("", 3), [""]);
    }

    #[test]
    fn hard_wrapping_leaves_the_space_at_a_break_on_the_row_it_ends() {
        // The comparator's notices at 80 and 120 columns, whose text column is ten cells
        // narrower (evidence 72a1d676, long80 and long120).
        let args = "Args from unknown skill: this is a fairly long argument list that keeps going \
                    well past the right edge of the screen";
        assert_eq!(
            hard(args, 70),
            [
                "Args from unknown skill: this is a fairly long argument list that ",
                "keeps going well past the right edge of the screen",
            ]
        );
        assert_eq!(hard(args, 110)[1], "screen");
        assert_eq!(hard("one\ntwo three", 5), ["one", "two ", "three"]);
        assert_eq!(hard("", 5), [""]);
    }

    #[test]
    fn hard_wrapping_starts_a_long_word_on_the_row_it_follows_unless_that_takes_more_rows() {
        // '/' and 70 x's and '-tail' after 'Unknown command: ' at 80 columns (long80).
        let name = format!("Unknown command: /{}-tail", "x".repeat(70));
        assert_eq!(
            hard(&name, 70),
            [
                format!("Unknown command: /{}", "x".repeat(52)),
                format!("{}-tail", "x".repeat(18))
            ]
        );
        assert_eq!(hard(&name, 110), [name]);
        // Started on the first row the word would take three rows, so it starts on the next.
        assert_eq!(hard("ab abcdefghij", 5), ["ab ", "abcde", "fghij"]);
        assert_eq!(hard("abcdefghijk", 5), ["abcde", "fghij", "k"]);
        // Widths count cells: a wide character that does not fit starts the next row.
        assert_eq!(hard("a漢字", 2), ["a", "漢", "字"]);
    }

    #[test]
    fn hard_wrapping_drops_the_space_after_a_full_row() {
        // long80's second arguments notice fills its first row's 70 cells exactly, and its next
        // row starts with the next word.
        let args = "Args from unknown skill: with some words after a near miss so that the \
                    suggestion and the arguments both run long";
        assert_eq!(
            hard(args, 70),
            [
                "Args from unknown skill: with some words after a near miss so that the",
                "suggestion and the arguments both run long"
            ]
        );
        assert_eq!(hard("aaaa bbbb cc", 9), ["aaaa bbbb", "cc"]);
        assert_eq!(hard("abcde fg", 5), ["abcde", "fg"]);
    }

    #[test]
    fn a_path_breaks_by_character() {
        let path = format!(r"D:\{}", "x".repeat(99));
        let rows = characters(&path, 78);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].chars().count(), 78);
        assert_eq!(rows[1].chars().count(), 24);
        assert_eq!(characters("", 5), [""]);
    }
}
