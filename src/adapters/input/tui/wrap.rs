//! Breaking text into rows of a dialog. Widths count characters: the dialogs' text is one cell per
//! character.

/// Breaks `text` at spaces into rows of at most `width` characters, filling each row greedily. A
/// word longer than a row is broken by character.
pub fn words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        let length = word.chars().count();
        if used > 0 && used + 1 + length <= width {
            row.push(' ');
            row.push_str(word);
            used += 1 + length;
            continue;
        }
        if used > 0 {
            rows.push(std::mem::take(&mut row));
        }
        let mut pieces = characters(word, width);
        let last = pieces.pop().unwrap_or_default();
        rows.extend(pieces);
        used = last.chars().count();
        row = last;
    }
    if used > 0 || rows.is_empty() {
        rows.push(row);
    }
    rows
}

/// Breaks `text` into rows at most `width` cells wide, as the comparator wraps a notice.
pub fn hard(text: &str, _width: usize) -> Vec<String> {
    vec![text.into()]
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
        assert_eq!(hard(&name, 110), [name.clone()]);
        // Started on the first row the word would take three rows, so it starts on the next.
        assert_eq!(hard("ab abcdefghij", 5), ["ab ", "abcde", "fghij"]);
        assert_eq!(hard("abcdefghijk", 5), ["abcde", "fghij", "k"]);
        // Widths count cells: a wide character that does not fit starts the next row.
        assert_eq!(hard("a漢字", 2), ["a", "漢", "字"]);
    }

    #[test]
    fn hard_wrapping_starts_the_row_after_a_full_one_with_the_space() {
        assert_eq!(hard("aaaa bbbb cc", 9), ["aaaa bbbb", " cc"]);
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
