//! Breaking text into rows: at words, for a dialog's sentences, a reply or a notice, or by
//! grapheme, for a path. Words are measured in the cells of their whole graphemes as the comparator
//! counts them ([`draft::grapheme_cells`]), which is one per character for a dialog's text
//! (fixtures/terminal/emoji-sequences-draft-transcript-header-120x40.json).

use unicode_segmentation::UnicodeSegmentation;

use super::draft;
use super::own_colours;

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
/// no-match row (evidence 72a1d676, long80 and long120) and a reply's lines (evidence
/// 0a59ade9-9b6a-470f-883a-bb7feeb07bcf, zwj-fullrow-m, zwj-fullrow-80-m and zwj-words-120-m):
/// each line at single spaces, filling rows greedily, the space at a break ending the row it
/// follows. After a row that is exactly full, the space starts the next row, which is drawn
/// without it but holds one cell less. A word wider than a row is broken by grapheme, from the row
/// it follows unless that takes more rows than starting a new one. A space that a mark or a joiner
/// follows is no break but part of the word around it
/// (fixtures/terminal/reply-line-end-spaces.json, joined-space-after-full-row and
/// joined-space-before-long-word); a space that a skin tone modifier follows is a break, and the
/// modifier starts the next word (fixtures/terminal/reply-wrap-and-markdown-more-120x40.json,
/// space-mod-1f3fb).
pub fn hard(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let rows = |line: &str| {
        let mut rows = hard_line(line, width);
        for row in rows.iter_mut().skip(1) {
            *row = unseen_space(std::mem::take(row));
        }
        rows
    };
    text.split('\n')
        .flat_map(|line| own_colours::through(line, rows))
        .collect()
}

/// The rows of the one line `line` as [`hard`] breaks it, but with the space that starts a row
/// after a full one drawn, as the comparator wraps a table's cell
/// (fixtures/terminal/table-cell-wraps-120x40.json, two).
pub fn kept(line: &str, width: usize) -> Vec<String> {
    own_colours::through(line, |line| hard_line(line, width.max(1)))
}

fn hard_line(line: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut words = Vec::new();
    let mut start = 0;
    for (at, grapheme) in line.grapheme_indices(true) {
        if breaks(grapheme) {
            words.push(&line[start..at]);
            start = at + 1;
        }
    }
    words.push(&line[start..]);
    let last_row = |rows: &[String]| rows.last().map_or(0, |row| cells(row));
    // The cells the last row takes.
    let mut used = 0;
    for (index, word) in words.into_iter().enumerate() {
        let length = cells(word);
        if index > 0 {
            if used >= width {
                rows.push(String::new());
                used = 0;
            }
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
            used = last_row(&rows);
            continue;
        }
        if used > 0 && length > 0 && used + length > width {
            rows.push(String::new());
            used = 0;
        }
        push(&mut rows, word);
        used += length;
        // A skin tone modifier joins the space before it.
        if word.starts_with(|c| ('\u{1f3fb}'..='\u{1f3ff}').contains(&c)) {
            used = last_row(&rows);
        }
    }
    rows
}

/// Whether `grapheme` is a space a line breaks at: a lone space, or one a skin tone modifier
/// follows, which starts the next word.
fn breaks(grapheme: &str) -> bool {
    grapheme == " "
        || grapheme
            .strip_prefix(' ')
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| ('\u{1f3fb}'..='\u{1f3ff}').contains(&c))
}

/// A row after a line's first as the comparator draws it: without the lone space a break after a
/// full row started it with, unless nothing would be left to see.
fn unseen_space(row: String) -> String {
    match row.graphemes(true).next() {
        Some(first) if breaks(first) && cells(&row[1..]) > 0 => row[1..].to_owned(),
        _ => row,
    }
}

/// Adds `word` to the last row and the ones after it, grapheme by grapheme, starting a row at
/// each grapheme that would not fit and after each grapheme that fills one.
fn break_word(rows: &mut Vec<String>, word: &str, width: usize) {
    let mut used = rows.last().map_or(0, |row| cells(row));
    let mut graphemes = word.graphemes(true).peekable();
    while let Some(grapheme) = graphemes.next() {
        let length = grapheme_cells(grapheme);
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

/// For each of `rows`, which one of the breakers above made of the line `text`, how many spaces of
/// `text` the break before it left out: none before the first, and none where the row above ends
/// with the space or a word was broken.
pub fn left_out(text: &str, rows: &[String]) -> Vec<usize> {
    let spaces = |text: &str| text.len() - text.trim_start_matches(' ').len();
    let mut rest = text;
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            // A row that follows at once, as most do, spares the count of a long run of spaces.
            let left = if rest.starts_with(row.as_str()) {
                0
            } else {
                spaces(rest).saturating_sub(spaces(row))
            };
            rest = &rest[left..];
            for c in row.chars() {
                // `words` joins a row's words with one space, however many the text has.
                rest = rest
                    .strip_prefix(c)
                    .or_else(|| rest.trim_start_matches(' ').strip_prefix(c))
                    .unwrap_or(rest);
            }
            if index == 0 {
                0
            } else {
                left
            }
        })
        .collect()
}

#[cfg(test)]
thread_local! {
    /// The bytes [`cells`] measured.
    static MEASURED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The cells `text` takes, grapheme by grapheme.
pub fn cells(text: &str) -> usize {
    #[cfg(test)]
    MEASURED.set(MEASURED.get() + text.len());
    text.graphemes(true).map(grapheme_cells).sum()
}

/// The cells a grapheme takes as the comparator counts them ([`draft::grapheme_cells`]), but one
/// for a space that a mark or a joiner follows (fixtures/terminal/reply-line-end-spaces.json,
/// joined-space-before-long-word: a space U+200D joins takes one cell, as one U+0301 or U+FE0F
/// joins does), and one more for a spacing mark that follows the space
/// (reply-wrap-and-markdown-more-120x40.json, space-mod-0903).
fn grapheme_cells(grapheme: &str) -> usize {
    match grapheme.starts_with(' ') {
        true => grapheme.graphemes(false).count(),
        false => draft::grapheme_cells(grapheme),
    }
}

/// `text` broken into rows of at most `width` cells, by whole graphemes, a grapheme that does not
/// fit starting the next row: a path in a dialog (the comparator's trust dialog at 120x40,
/// evidence 694b6f36-cf78-48de-b5e2-598987e0358d, case trust-cjk) or in the header.
pub fn graphemes(text: &str, width: usize) -> Vec<String> {
    own_colours::through(text, |text| by_grapheme(text, width))
}

fn by_grapheme(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        let length = grapheme_cells(grapheme);
        if used > 0 && used + length > width {
            rows.push(String::new());
            used = 0;
        }
        push(&mut rows, grapheme);
        used += length;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAFETY: &str = "Quick safety check: Is this a project you created or one you trust? \
        (Like your own code, a well-known open source project, or work from your team). If not, \
        take a moment to review what's in this folder first.";

    /// A pasted prompt can be one line of hundreds of kilobytes.
    #[test]
    fn a_row_is_not_measured_again_for_each_word() {
        let line = "a ".repeat(5000);
        let measured = MEASURED.get();
        let rows = hard(&line, 117);
        assert_eq!(rows.len(), 86);
        let measured = MEASURED.get() - measured;
        assert!(measured <= 2 * line.len(), "{measured} bytes");
    }

    #[test]
    fn a_space_breaks_before_a_skin_tone_but_not_before_a_spacing_mark() {
        // fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, space-mod-1f3fb: the reply's
        // rows at 118 cells and the echo's at 117, without the space a row ends with.
        let hard = |text: &str, width| -> Vec<String> {
            hard(text, width)
                .into_iter()
                .map(|row| row.trim_end().to_owned())
                .collect()
        };
        let reply = format!("{} \u{1f3fb} REPLY_CELLS", "r".repeat(117));
        assert_eq!(
            hard(&reply, 118),
            ["r".repeat(117), "\u{1f3fb} REPLY_CELLS".into()]
        );
        let echo = format!("{} \u{1f3fb} ECHO_CELLS", "e".repeat(117));
        assert_eq!(
            hard(&echo, 117),
            ["e".repeat(117), "\u{1f3fb} ECHO_CELLS".into()]
        );
        // space-mod-0903: a space a spacing mark follows is part of the word; the mark takes a
        // cell.
        let mark = format!("{} \u{903} REPLY_CELLS", "r".repeat(117));
        assert_eq!(
            hard(&mark, 118),
            ["r".repeat(117), " \u{903} REPLY_CELLS".into()]
        );
        let mark = format!("{} \u{903} ECHO_CELLS", "e".repeat(116));
        assert_eq!(
            hard(&mark, 117),
            ["e".repeat(116), " \u{903} ECHO_CELLS".into()]
        );
    }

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
    fn after_a_full_row_the_space_starts_the_next_row_and_takes_one_of_its_cells() {
        // The comparator's reply at 120x40 (evidence 0a59ade9-9b6a-470f-883a-bb7feeb07bcf,
        // zwj-fullrow-m): the next row is drawn without the space but holds 117 cells, so its
        // last word goes on to a third row; after a first row one cell short, the space ends that
        // row and the next holds 118.
        let full = format!("{} {}", "x".repeat(58), "y".repeat(59));
        let short = format!("{} {}", "x".repeat(58), "y".repeat(58));
        let z = "z".repeat(113);
        assert_eq!(
            hard(&format!("{full} {z} dddd"), 118),
            [full.clone(), format!("{z} "), "dddd".to_owned()]
        );
        assert_eq!(
            hard(&format!("{short} {z} dddd"), 118),
            [format!("{short} "), format!("{z} dddd")]
        );
        // With a cell to spare the rows are the same either way.
        let m = "m".repeat(118);
        let n = "n".repeat(112);
        assert_eq!(
            hard(&format!("{m} {n} ooo"), 118),
            [m.clone(), format!("{n} ooo")]
        );
        // The same at 80x24 (zwj-fullrow-80-m), in a 78-cell column.
        let full = format!("{} {}", "x".repeat(38), "y".repeat(39));
        let z = "z".repeat(73);
        assert_eq!(
            hard(&format!("{full} {z} dddd"), 78),
            [full, format!("{z} "), "dddd".to_owned()]
        );
    }

    #[test]
    fn prose_after_a_full_row() {
        // zwj-words-120-m (evidence 0a59ade9, runs r01 and r02): the first row ends exactly at
        // 118 cells, so the second holds 117 and 'down' starts the third.
        const SENTENCE: &str = "The quick brown fox jumps over the lazy dog and keeps running \
                                across the open field until the sun goes down behind the far hills, ";
        let rows = hard(SENTENCE.repeat(3).trim_end(), 118);
        assert_eq!(
            rows,
            [
                "The quick brown fox jumps over the lazy dog and keeps running across the open \
                 field until the sun goes down behind the",
                "far hills, The quick brown fox jumps over the lazy dog and keeps running across \
                 the open field until the sun goes ",
                "down behind the far hills, The quick brown fox jumps over the lazy dog and keeps \
                 running across the open field until ",
                "the sun goes down behind the far hills,",
            ]
        );
    }

    #[test]
    fn a_full_row_costs_the_next_one_a_cell_however_it_was_filled() {
        // The comparator's reply at 120x40 and 80x24 (evidence
        // 99f99725-7a2f-4d31-a752-88a6b76a2ca4, zwj-fr2-m, zwj-fr2a-80-m and zwj-fr2b-80-m), here
        // in five cells. A word exactly as wide as the row after a full row starts a row of its
        // own, leaving the row between blank but for the space.
        assert_eq!(hard("abcde fghij", 5), ["abcde", " ", "fghij"]);
        // A word wider than the row is broken from the row the space starts.
        assert_eq!(hard("abcde fghijkl", 5), ["abcde", "fghi", "jkl"]);
        // A row that the space and the next word fill is full in its turn.
        assert_eq!(
            hard("abcde fghi jkl mn", 5),
            ["abcde", "fghi", "jkl ", "mn"]
        );
        // A word broken to fill its last row exactly.
        assert_eq!(
            hard("abcdefghij klm no", 5),
            ["abcde", "fghij", "klm ", "no"]
        );
        // Spaces after a full row: the first starts the next row and is not drawn.
        assert_eq!(hard("abcde  fg", 5), ["abcde", " fg"]);
    }

    #[test]
    fn a_space_a_mark_or_joiner_follows_is_part_of_the_word() {
        // The comparator at 120x40 (fixtures/terminal/reply-line-end-spaces.json, evidence
        // 2ddffa4d-be82-41a8-aff7-575e14bfb49e, joined-space-after-full-row-120 and
        // joined-space-before-long-word-120): a space that U+200D, U+0301 or U+FE0F joins to the
        // next character is no break, and it takes one cell.
        let full = format!("{} {}", "x".repeat(58), "y".repeat(59));
        for joined in ["\u{200d}", "\u{301}", "\u{fe0f}"] {
            assert_eq!(
                hard(&format!("{full} {joined}abc"), 118),
                [
                    format!("{} ", "x".repeat(58)),
                    format!("{} {joined}abc", "y".repeat(59))
                ],
                "{joined:?}"
            );
            assert_eq!(
                hard(
                    &format!("{} {joined}{}", "x".repeat(100), "y".repeat(30)),
                    118
                ),
                [
                    format!("{} {joined}{}", "x".repeat(100), "y".repeat(17)),
                    "y".repeat(13)
                ],
                "{joined:?}"
            );
        }
        assert_eq!(
            hard(&format!("{} {}", "x".repeat(100), "y".repeat(30)), 118),
            [format!("{} ", "x".repeat(100)), "y".repeat(30)]
        );
    }

    /// A selection joins the rows of a wrap with what it left out
    /// (fixtures/terminal/copy-soft-wraps-120x40.json, spaces): a space a row ends with stays in
    /// it, and only the one after an exactly full row is left out.
    #[test]
    fn a_hard_wrap_leaves_out_only_the_space_after_a_full_row() {
        let left = |text: &str, width| left_out(text, &hard(text, width));
        assert_eq!(left("aaaa    bbbb", 9), [0, 0]);
        assert_eq!(left("abcde fg", 5), [0, 1]);
        assert_eq!(left("abcde  fg", 5), [0, 1]);
        assert_eq!(left("abcde fghij", 5), [0, 0, 0]);
        assert_eq!(left("abcdefgh", 3), [0, 0, 0]);
        assert_eq!(left(&format!("{} \u{1f3fb} x", "r".repeat(5)), 5), [0, 1]);
    }

    /// [`words`] draws no space at a break and one between the words of a row.
    #[test]
    fn a_word_wrap_leaves_out_the_spaces_at_a_break() {
        let left = |text: &str, width| left_out(text, &words(text, width));
        assert_eq!(left("ab cd ef", 5), [0, 1]);
        assert_eq!(left("ab   cd   efgh", 5), [0, 3]);
        assert_eq!(left("ab abcdefg", 3), [0, 1, 0, 0]);
    }

    #[test]
    fn a_wrap_by_grapheme_leaves_nothing_out() {
        assert_eq!(left_out("ab cd ef", &graphemes("ab cd ef", 3)), [0, 0, 0]);
        assert_eq!(left_out("ab漢字", &graphemes("ab漢字", 3)), [0, 0, 0]);
    }

    #[test]
    fn a_path_breaks_by_cells_without_regard_to_separators() {
        let path = format!(r"D:\{}", "x".repeat(99));
        let rows = graphemes(&path, 78);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].chars().count(), 78);
        assert_eq!(rows[1].chars().count(), 24);
        assert_eq!(graphemes("", 5), [""]);
        // A wide character that does not fit starts the next row.
        assert_eq!(graphemes("ab漢字", 3), ["ab", "漢", "字"]);
    }
}
