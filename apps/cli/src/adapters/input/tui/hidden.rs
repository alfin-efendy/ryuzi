//! RYUZI_SHOW_HIDDEN_CHARACTERS (ADR 0004; chunk-wt4btwz5.js, `N4`, which reads
//! `CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS` as a three-state flag and falls back to a hosted flag that
//! Ryuzi lacks): a reply shows each hidden character as `<U+XXXX>` in inverse video
//! (fixtures/terminal/hidden-characters-120x40.json, case 1). The markers are drawn only: the
//! reply's text, the draft and what is sent keep the characters themselves.
//!
//! Which characters are hidden follows the reference's rule (chunk-sgwgm3b0.js, `Iae`, `sf`
//! and `ZVn`): format characters, the line and paragraph separators and the default ignorable
//! code points, except inside an emoji sequence. Control characters are left as they are.

use std::cell::Cell;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

use crate::domain::turn;

thread_local! {
    // Each shell renders on its own thread and sets this when it starts.
    static SHOWN: Cell<bool> = const { Cell::new(false) };
}

/// Whether the variable's value turns the markers on: as the reference's three-state reading, a
/// true value only (an unset, false or other value leaves them off).
pub(super) fn from_env() -> bool {
    crate::adapters::input::debug::truthy(std::env::var("RYUZI_SHOW_HIDDEN_CHARACTERS").ok())
}

pub(super) fn set_shown(shown: bool) {
    SHOWN.set(shown);
}

pub(super) fn shown() -> bool {
    SHOWN.get()
}

/// Whether `c` is drawn as a marker: a format character (Cf), U+2028, U+2029, a default
/// ignorable code point or U+10EEEE. Control characters (Cc) are not.
fn is_hidden(c: char) -> bool {
    const IGNORABLE: [(char, char); 10] = [
        ('\u{34F}', '\u{34F}'),
        ('\u{115F}', '\u{1160}'),
        ('\u{17B4}', '\u{17B5}'),
        ('\u{180B}', '\u{180F}'),
        ('\u{2065}', '\u{2065}'),
        ('\u{3164}', '\u{3164}'),
        ('\u{FE00}', '\u{FE0F}'),
        ('\u{FFA0}', '\u{FFA0}'),
        ('\u{FFF0}', '\u{FFF8}'),
        ('\u{E0000}', '\u{E0FFF}'),
    ];
    let control = c < ' ' || ('\u{7F}'..='\u{9F}').contains(&c);
    (!control && turn::is_control_or_format(c))
        || IGNORABLE
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&c))
        || c == '\u{10EEEE}'
}

/// Whether `grapheme` is an emoji sequence whose joiners, selectors and tags stay as they are:
/// a pictograph or keycap base followed by U+200D, U+FE0F or tag characters.
fn is_emoji(grapheme: &str) -> bool {
    let mut chars = grapheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let base = matches!(first, '#' | '*' | '0'..='9' | '\u{A9}' | '\u{AE}')
        || ('\u{203C}'..='\u{3299}').contains(&first)
        || ('\u{1F000}'..='\u{1FAFF}').contains(&first);
    base && chars.any(|c| matches!(c, '\u{200D}' | '\u{FE0F}' | '\u{E0020}'..='\u{E007F}'))
}

/// The marker of `c`: its code point as at least four uppercase hexadecimal digits.
fn marker(c: char) -> String {
    format!("<U+{:04X}>", u32::from(c))
}

/// `text` with each hidden character as its marker. A `<` that starts text of a marker's form
/// (`lf`, case-insensitive) is first written as `<U+003C>`, so that text is not read as a marker.
pub(super) fn reveal(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        if c == '<' && marker_len(&text[at..], false).is_some() {
            escaped.push_str("<U+003C>");
        } else {
            escaped.push(c);
        }
    }
    let mut shown = String::with_capacity(escaped.len());
    for grapheme in escaped.graphemes(true) {
        if is_emoji(grapheme) {
            shown.push_str(grapheme);
            continue;
        }
        for c in grapheme.chars() {
            if is_hidden(c) {
                shown.push_str(&marker(c));
            } else {
                shown.push(c);
            }
        }
    }
    shown
}

/// The length in bytes of the marker form at the start of `text`: `<U+`, four to six
/// hexadecimal digits and `>`; `exact` asks for an uppercase U and digits.
fn marker_len(text: &str, exact: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    let u = *bytes.get(1)?;
    if bytes.first() != Some(&b'<') || bytes.get(2) != Some(&b'+') {
        return None;
    }
    if !(u == b'U' || !exact && u == b'u') {
        return None;
    }
    let digits = bytes[3..]
        .iter()
        .take_while(|b| {
            b.is_ascii_digit() || (b'A'..=b'F').contains(b) || !exact && (b'a'..=b'f').contains(b)
        })
        .count();
    ((4..=6).contains(&digits) && bytes.get(3 + digits) == Some(&b'>')).then_some(4 + digits)
}

/// The cells of `row` that a marker takes, as each marker's first column and the column after
/// its last.
pub(super) fn marker_cells(row: &str) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut column = 0;
    let mut at = 0;
    while at < row.len() {
        let rest = &row[at..];
        if let Some(len) = marker_len(rest, true) {
            runs.push((column, column + len));
            column += len;
            at += len;
            continue;
        }
        let c = rest.chars().next().unwrap();
        column += c.width().unwrap_or(0);
        at += c.len_utf8();
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters_are_shown_as_markers() {
        // hidden-characters-120x40.json: the zero-width space is revealed, the no-break space
        // and the tab are not.
        assert_eq!(
            reveal("Answer Mint\u{200B}Bee\u{A0}Oak\tElm Done"),
            "Answer Mint<U+200B>Bee\u{A0}Oak\tElm Done"
        );
        assert_eq!(reveal("a\u{2028}b\u{FEFF}"), "a<U+2028>b<U+FEFF>");
        assert_eq!(reveal("x\u{E0001}"), "x<U+E0001>");
        assert_eq!(reveal("\u{1}\u{85}"), "\u{1}\u{85}");
    }

    #[test]
    fn emoji_sequences_keep_their_joiners() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert_eq!(reveal(family), family);
        assert_eq!(reveal("\u{2764}\u{FE0F}"), "\u{2764}\u{FE0F}");
        assert_eq!(reveal("a\u{200D}b"), "a<U+200D>b");
    }

    #[test]
    fn marker_text_is_escaped() {
        assert_eq!(reveal("<U+200B> <u+00ab>"), "<U+003C>U+200B> <U+003C>u+00ab>");
        assert_eq!(reveal("<b> <U+20>"), "<b> <U+20>");
        assert_eq!(
            reveal("<U+0041>\u{200B}"),
            "<U+003C>U+0041><U+200B>"
        );
    }

    #[test]
    fn marker_cells_are_counted_in_cells() {
        assert_eq!(
            marker_cells("● Answer Mint<U+200B>Bee"),
            [(13, 21)]
        );
        assert_eq!(marker_cells("界<U+FEFF><U+003C>"), [(2, 10), (10, 18)]);
        assert_eq!(marker_cells("<U+20> <u+200b>"), []);
    }
}
