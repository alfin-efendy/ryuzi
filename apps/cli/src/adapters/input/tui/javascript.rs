//! JavaScript's rules for text, where the reference's differ from Rust's.

/// What JavaScript's `trim` removes and its `\s` matches: its white space and line ends, U+FEFF
/// among them, and not U+0085.
pub(super) fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// `text` without JavaScript's white space at either end (`String.prototype.trim`).
pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(space)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_removes_javascripts_white_space_at_both_ends() {
        for (mark, removed) in [
            ('\u{feff}', true),
            ('\u{85}', false),
            ('\u{a0}', true),
            ('\u{3000}', true),
            (' ', true),
        ] {
            let text = format!("{mark}a{mark}b{mark}");
            let kept = format!("a{mark}b");
            let expected = if removed { &kept } else { &text };
            assert_eq!(trim(&text), expected, "{mark:?}");
        }
    }
}
