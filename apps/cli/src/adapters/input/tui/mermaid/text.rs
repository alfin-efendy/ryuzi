//! Labels, hidden identifiers and cell widths of a Mermaid fence's text, shared by the flowchart
//! and the sequence diagram (research/mermaid-fences.md, section 3, "Statements, labels and
//! width": `_`, `Y`, `te`, `Ae`, `Me`, `ke`, `fe` and `w`). Lengths the reference counts in
//! JavaScript string units are counted in UTF-16 code units here.

use std::sync::LazyLock;

use regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

/// The hidden cells a whole diagram may spend on identifiers its labels hide (`te`).
pub(super) const HIDDEN_BUDGET: usize = 128;

/// The most cells one hidden identifier may take (`Y`).
const HIDDEN_ID: usize = 16;

/// `text`'s length in UTF-16 code units, as JavaScript counts a string.
pub(super) fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// What JavaScript's `trim` removes and its `\s` matches: its white space and line ends, U+FEFF
/// among them, and not U+0085.
pub(super) fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// `text` without JavaScript's white space at either end (`String.prototype.trim`).
pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(space)
}

/// `text` without JavaScript's white space at its end (`String.prototype.trimEnd`).
pub(super) fn trim_end(text: &str) -> &str {
    text.trim_end_matches(space)
}

/// A label's lines (`_`): `text` trimmed, one pair of outer double quotes removed, split at each
/// `<br>`, `<br/>` or `<br />` in any case, a tab made a space and every other C0 control and
/// U+007F to U+009F dropped, each line trimmed. Empty lines stay; nothing wraps.
pub(super) fn label(text: &str) -> Vec<String> {
    // JavaScript's \s: U+FEFF in, U+0085 out.
    static BREAK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<br[[\s\x{feff}]--\x{85}]*/?>").expect("label line break")
    });
    let text = trim(text);
    let text = match text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        true => &text[1..text.len() - 1],
        false => text,
    };
    BREAK
        .split(text)
        .map(|line| {
            let kept: String = line
                .chars()
                .filter_map(|c| match c {
                    '\t' => Some(' '),
                    '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' => None,
                    c => Some(c),
                })
                .collect();
            trim(&kept).to_owned()
        })
        .collect()
}

/// The cells identifier `id` hides when it shows `lines` (`Y`): none when it shows itself on one
/// line; else its width, for an identifier of Unicode letters, numbers and underscores at most
/// [`HIDDEN_ID`] cells wide. `None` stands for the reference's infinite charge.
pub(super) fn hidden(id: &str, lines: &[String]) -> Option<usize> {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_]*$").expect("hidden identifier"));
    if let [line] = lines {
        if line == id {
            return Some(0);
        }
    }
    let cells = width(id);
    (WORD.is_match(id) && cells <= HIDDEN_ID).then_some(cells)
}

/// The hidden cells a diagram spent, within [`HIDDEN_BUDGET`].
#[derive(Debug, Default)]
pub(super) struct Hidden {
    spent: usize,
}

impl Hidden {
    /// Spends what `id` hides behind `lines` ([`hidden`]): false once the identifier cannot be
    /// hidden or the diagram has spent more than [`HIDDEN_BUDGET`] cells.
    pub(super) fn spend(&mut self, id: &str, lines: &[String]) -> bool {
        self.spent = hidden(id, lines).map_or(usize::MAX, |cells| self.spent.saturating_add(cells));
        self.spent <= HIDDEN_BUDGET
    }
}

/// Whether `text` lies wholly in the ranges whose every scalar takes one cell (`Ae`).
fn single(text: &str) -> bool {
    text.chars().all(|c| {
        matches!(c,
            '\u{20}'..='\u{7e}'
                | '\u{a0}'..='\u{ac}'
                | '\u{ae}'..='\u{2ff}'
                | '\u{2190}'..='\u{22ff}'
                | '\u{2500}'..='\u{25fc}')
    })
}

/// Whether `c` belongs to the Unicode classes of `pattern`, a pattern of one scalar.
fn of(pattern: &Regex, c: char) -> bool {
    pattern.is_match(c.encode_utf8(&mut [0; 4]))
}

/// Whether `c` takes no cell: an Indic sign of the traced positions that is no spacing mark, or a
/// scalar of `nt` (research/mermaid-fences.md, section 3).
fn zero(c: char) -> bool {
    static SPACING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Mc}$").expect("Mc"));
    let code = u32::from(c);
    let low = code & 0x7f;
    let indic = (0x900..=0xd4f).contains(&code)
        && (low <= 2
            || ((58..=77).contains(&low) && low != 61)
            || (81..=87).contains(&low)
            || low == 98
            || low == 99)
        && !of(&SPACING, c);
    indic
        || matches!(c,
            '\u{ad}'
                | '\u{300}'..='\u{36f}'
                | '\u{600}'..='\u{605}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{8e2}'
                | '\u{e31}'
                | '\u{e34}'..='\u{e3a}'
                | '\u{e47}'..='\u{e4e}'
                | '\u{eb1}'
                | '\u{eb4}'..='\u{ebc}'
                | '\u{ec8}'..='\u{ecd}'
                | '\u{1ab0}'..='\u{1aff}'
                | '\u{1dc0}'..='\u{1dff}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2060}'..='\u{2064}'
                | '\u{20d0}'..='\u{20ff}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{fe20}'..='\u{fe2f}'
                | '\u{feff}'
                | '\u{e0000}'..='\u{e007f}'
                | '\u{e0100}'..='\u{e01ef}')
}

/// Whether `c`'s width is undefined: a mark, format, unassigned or private use scalar, or one of
/// the extras of `ot`.
fn undefined(c: char) -> bool {
    static CLASSES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[\p{Mn}\p{Me}\p{Cf}\p{Cn}\p{Co}]$").expect("undefined widths")
    });
    matches!(c,
        '\u{1160}'..='\u{11ff}'
            | '\u{d7b0}'..='\u{d7ff}'
            | '\u{2630}'..='\u{2637}'
            | '\u{268a}'..='\u{268f}'
            | '\u{302a}'..='\u{302d}'
            | '\u{3099}'
            | '\u{309a}'
            | '\u{31e4}'
            | '\u{31e5}'
            | '\u{4dc0}'..='\u{4dff}'
            | '\u{16fe4}'
            | '\u{16ff2}'..='\u{16ff6}'
            | '\u{187f8}'..='\u{187ff}'
            | '\u{18cff}'
            | '\u{18d09}'..='\u{18df2}'
            | '\u{1d300}'..='\u{1d376}'
            | '\u{1f6d8}'
            | '\u{1fa89}'..='\u{1fa8f}'
            | '\u{1fabe}'
            | '\u{1fac6}'..='\u{1facd}'
            | '\u{1fadc}'..='\u{1fadf}'
            | '\u{1fae9}'..='\u{1faef}')
        || of(&CLASSES, c)
}

/// Whether `c` takes two cells: a scalar of `tt`.
fn wide(c: char) -> bool {
    matches!(c,
        '\u{1100}'..='\u{115f}'
            | '\u{17a4}'
            | '\u{17d8}'
            | '\u{231a}'
            | '\u{231b}'
            | '\u{2329}'
            | '\u{232a}'
            | '\u{23e9}'..='\u{23ec}'
            | '\u{23f0}'
            | '\u{23f3}'
            | '\u{25fd}'
            | '\u{25fe}'
            | '\u{2614}'
            | '\u{2615}'
            | '\u{261d}'
            | '\u{2648}'..='\u{2653}'
            | '\u{267f}'
            | '\u{2693}'
            | '\u{26a1}'
            | '\u{26aa}'
            | '\u{26ab}'
            | '\u{26bd}'
            | '\u{26be}'
            | '\u{26c4}'
            | '\u{26c5}'
            | '\u{26ce}'
            | '\u{26d4}'
            | '\u{26ea}'
            | '\u{26f2}'
            | '\u{26f3}'
            | '\u{26f5}'
            | '\u{26f9}'
            | '\u{26fa}'
            | '\u{26fd}'
            | '\u{2705}'
            | '\u{270a}'..='\u{270d}'
            | '\u{2728}'
            | '\u{274c}'
            | '\u{274e}'
            | '\u{2753}'..='\u{2755}'
            | '\u{2757}'
            | '\u{2795}'..='\u{2797}'
            | '\u{27b0}'
            | '\u{27bf}'
            | '\u{2b1b}'
            | '\u{2b1c}'
            | '\u{2b50}'
            | '\u{2b55}'
            | '\u{2e3a}'
            | '\u{2e3b}'
            | '\u{2e80}'..='\u{3029}'
            | '\u{302e}'..='\u{303e}'
            | '\u{3041}'..='\u{3096}'
            | '\u{309b}'..='\u{31e3}'
            | '\u{31ef}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{a4c6}'
            | '\u{a960}'..='\u{a97c}'
            | '\u{ac00}'..='\u{d7a3}'
            | '\u{f900}'..='\u{faff}'
            | '\u{fe10}'..='\u{fe19}'
            | '\u{fe30}'..='\u{fe6b}'
            | '\u{ff01}'..='\u{ff60}'
            | '\u{ffe0}'..='\u{ffe6}'
            | '\u{16fe0}'..='\u{16fe3}'
            | '\u{16ff0}'
            | '\u{16ff1}'
            | '\u{17000}'..='\u{187f7}'
            | '\u{18800}'..='\u{18cd5}'
            | '\u{18d00}'..='\u{18d08}'
            | '\u{1aff0}'..='\u{1b2fb}'
            | '\u{1f004}'
            | '\u{1f0cf}'
            | '\u{1f18e}'
            | '\u{1f191}'..='\u{1f19a}'
            | '\u{1f200}'..='\u{1f320}'
            | '\u{1f32d}'..='\u{1f335}'
            | '\u{1f337}'..='\u{1f37c}'
            | '\u{1f37e}'..='\u{1f393}'
            | '\u{1f3a0}'..='\u{1f3cc}'
            | '\u{1f3cf}'..='\u{1f3d3}'
            | '\u{1f3e0}'..='\u{1f3f0}'
            | '\u{1f3f4}'
            | '\u{1f3f8}'..='\u{1f43e}'
            | '\u{1f440}'
            | '\u{1f442}'..='\u{1f4fc}'
            | '\u{1f4ff}'..='\u{1f53d}'
            | '\u{1f54b}'..='\u{1f54e}'
            | '\u{1f550}'..='\u{1f567}'
            | '\u{1f574}'
            | '\u{1f575}'
            | '\u{1f57a}'
            | '\u{1f590}'
            | '\u{1f595}'
            | '\u{1f596}'
            | '\u{1f5a4}'
            | '\u{1f5fb}'..='\u{1f64f}'
            | '\u{1f680}'..='\u{1f6c5}'
            | '\u{1f6cc}'
            | '\u{1f6d0}'..='\u{1f6d2}'
            | '\u{1f6d5}'..='\u{1f6d7}'
            | '\u{1f6dc}'..='\u{1f6df}'
            | '\u{1f6eb}'
            | '\u{1f6ec}'
            | '\u{1f6f4}'..='\u{1f6fc}'
            | '\u{1f7e0}'..='\u{1f7f0}'
            | '\u{1f90c}'..='\u{1f9ff}'
            | '\u{1fa70}'..='\u{1fa88}'
            | '\u{1fa90}'..='\u{1fabd}'
            | '\u{1fabf}'..='\u{1fac5}'
            | '\u{1face}'..='\u{1fadb}'
            | '\u{1fae0}'..='\u{1fae8}'
            | '\u{1faf0}'..='\u{1faf8}'
            | '\u{20000}'..='\u{3fffd}')
}

/// A scalar's cells (`ke`), in the traced order: none ([`zero`]), undefined ([`undefined`],
/// `None`), two ([`wide`]) or one.
fn scalar(c: char) -> Option<usize> {
    if zero(c) {
        Some(0)
    } else if undefined(c) {
        None
    } else if wide(c) {
        Some(2)
    } else {
        Some(1)
    }
}

/// Whether every scalar of `text` has a defined width (`Me`): text of the one-cell ranges only
/// (`Ae`), or text without a scalar [`scalar`] leaves undefined. A statement without one fails
/// its fence.
pub(super) fn measurable(text: &str) -> bool {
    single(text) || text.chars().all(|c| scalar(c).is_some())
}

/// A grapheme cluster's cells (`fe`): two for a regional indicator or a keycap anywhere in it,
/// or for an emoji from U+203C (below U+2C00 or from U+1F000) with a joiner or a skin tone; with
/// a presentation selector not at its start, two when its first scalar is wide or U+FE0F follows
/// a first scalar from U+0080, else one; otherwise the sum of its scalars, an undefined one
/// counted as one cell.
fn cluster_cells(cluster: &str) -> usize {
    static EMOJI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Emoji}$").expect("Emoji"));
    let Some(head) = cluster.chars().next() else {
        return 0;
    };
    let first = u32::from(head);
    let emoji = first >= 0x203c && !(0x2c00..0x1f000).contains(&first) && of(&EMOJI, head);
    let selector = |c: char| c == '\u{fe0e}' || c == '\u{fe0f}';
    let joined = |c: char| c == '\u{200d}' || ('\u{1f3fb}'..='\u{1f3ff}').contains(&c);
    if cluster.contains(|c| ('\u{1f1e6}'..='\u{1f1ff}').contains(&c))
        || cluster.contains('\u{20e3}')
        || (emoji && cluster.contains(joined))
    {
        2
    } else if cluster.contains(selector) && !selector(head) {
        match scalar(head) == Some(2) || (cluster.contains('\u{fe0f}') && first >= 0x80) {
            true => 2,
            false => 1,
        }
    } else {
        cluster.chars().map(|c| scalar(c).unwrap_or(1)).sum()
    }
}

/// `text`'s grapheme clusters, each with its cells (`fe`); text of the one-cell ranges takes one
/// cell per scalar.
pub(super) fn clusters(text: &str) -> Vec<(&str, usize)> {
    if single(text) {
        return text
            .char_indices()
            .map(|(at, c)| (&text[at..at + c.len_utf8()], 1))
            .collect();
    }
    text.graphemes(true)
        .map(|cluster| (cluster, cluster_cells(cluster)))
        .collect()
}

/// `text`'s cells: the sum of its clusters' cells (`w`).
pub(super) fn width(text: &str) -> usize {
    clusters(text).into_iter().map(|(_, cells)| cells).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn units_count_utf16_code_units() {
        assert_eq!(units(""), 0);
        assert_eq!(units("a\n"), 2);
        assert_eq!(units("中"), 1);
        // A supplementary character takes two units.
        assert_eq!(units("𝔸b"), 3);
    }

    #[test]
    fn trimming_follows_javascript() {
        assert_eq!(trim(" \t\u{a0}a b\u{3000}\u{feff}\r\n"), "a b");
        // U+0085 is no JavaScript white space.
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert_eq!(trim_end(" a \u{feff}"), " a");
    }

    #[test]
    fn a_label_loses_outer_quotes_and_its_ends_white_space() {
        assert_eq!(label("  \"Hello\"  "), ["Hello"]);
        assert_eq!(label("\"\""), [""]);
        // One quote is no pair.
        assert_eq!(label("\""), ["\""]);
        assert_eq!(label("\"a\"b\""), ["a\"b"]);
        assert_eq!(label("x\"y\""), ["x\"y\""]);
    }

    #[test]
    fn a_label_breaks_at_br_in_any_case() {
        assert_eq!(
            label("a<br>b<BR/>c<br />d<Br\t\t/>e< br>f"),
            ["a", "b", "c", "d", "e< br>f"]
        );
        assert_eq!(label("\"a<br>b\""), ["a", "b"]);
        assert_eq!(label(" a <br> b "), ["a", "b"]);
        // Empty lines stay.
        assert_eq!(label("<br>"), ["", ""]);
        assert_eq!(label("a<br><br>b"), ["a", "", "b"]);
        // JavaScript's \s takes U+FEFF and not U+0085, which is then dropped as a control.
        assert_eq!(label("a<br\u{feff}>b"), ["a", "b"]);
        assert_eq!(label("a<br\u{85}>b"), ["a<br>b"]);
        // No implicit wrap.
        let long = "w".repeat(300);
        assert_eq!(label(&long), [long]);
    }

    #[test]
    fn a_label_makes_a_tab_a_space_and_drops_other_controls() {
        assert_eq!(
            label("a\tb\u{1}c\u{1f}d\u{7f}e\u{80}f\u{9f}g\u{a0}h"),
            ["a bcdefg\u{a0}h"]
        );
        // Lines are trimmed after the controls go.
        assert_eq!(label("x\u{1}<br>\u{7}\t y"), ["x", "y"]);
        assert_eq!(label("\u{1} a"), ["a"]);
    }

    #[test]
    fn an_identifier_shown_as_itself_hides_nothing() {
        assert_eq!(hidden("A", &lines(&["A"])), Some(0));
        assert_eq!(hidden("a-b", &lines(&["a-b"])), Some(0));
        assert_eq!(hidden("A", &lines(&["B"])), Some(1));
        // Two lines are no unchanged identifier.
        assert_eq!(hidden("A", &lines(&["A", ""])), Some(1));
    }

    #[test]
    fn only_letters_numbers_and_underscores_can_hide() {
        assert_eq!(hidden("x_1", &lines(&["y"])), Some(3));
        assert_eq!(hidden("é", &lines(&["y"])), Some(1));
        assert_eq!(hidden("中", &lines(&["y"])), Some(2));
        assert_eq!(hidden("a-b", &lines(&["y"])), None);
        assert_eq!(hidden("a b", &lines(&["y"])), None);
        assert_eq!(hidden("a.b", &lines(&["y"])), None);
    }

    #[test]
    fn a_hidden_identifier_takes_at_most_sixteen_cells() {
        assert_eq!(hidden(&"a".repeat(16), &lines(&["y"])), Some(16));
        assert_eq!(hidden(&"a".repeat(17), &lines(&["y"])), None);
        assert_eq!(hidden(&"中".repeat(8), &lines(&["y"])), Some(16));
        assert_eq!(hidden(&"中".repeat(9), &lines(&["y"])), None);
    }

    #[test]
    fn a_diagram_hides_at_most_128_cells() {
        let shown = lines(&["y"]);
        let mut hidden = Hidden::default();
        for _ in 0..8 {
            assert!(hidden.spend(&"a".repeat(16), &shown));
        }
        // At the budget an unchanged identifier still costs nothing.
        assert!(hidden.spend("z", &lines(&["z"])));
        assert!(!hidden.spend("b", &shown));
        let mut hidden = Hidden::default();
        for _ in 0..7 {
            assert!(hidden.spend(&"a".repeat(16), &shown));
        }
        assert!(hidden.spend(&"a".repeat(15), &shown));
        assert!(hidden.spend("c", &shown));
        assert!(!hidden.spend("c", &shown));
        // An identifier that cannot hide spends the whole budget.
        let mut hidden = Hidden::default();
        assert!(!hidden.spend("a-b", &shown));
        assert!(!hidden.spend("A", &lines(&["A"])));
    }

    /// Each case's cells: the one-cell fast path, zero, undefined (counted as one), single and
    /// double widths, selectors, joined emoji, modifiers, flags and keycaps.
    #[test]
    fn widths_follow_the_traced_table() {
        let cases: &[(&str, usize)] = &[
            ("", 0),
            ("abc ~", 5),
            ("\u{a0}\u{ac}\u{ae}\u{2ff}", 4),
            ("→⊿", 2),
            ("─│┌╯▼▲▶◀", 8),
            // Zero: combining marks, joiners, selectors, the soft hyphen.
            ("a\u{301}", 1),
            ("a\u{ad}", 1),
            ("a\u{200b}b", 2),
            ("\u{fe0f}", 0),
            // Indic: a virama is zero, a spacing vowel sign (Mc) is not.
            ("\u{915}\u{94d}", 1),
            ("\u{915}\u{93f}", 2),
            ("\u{903}", 1),
            ("\u{93d}", 1),
            ("\u{900}", 0),
            // Undefined widths count one cell here.
            ("\u{378}", 1),
            ("\u{e000}", 1),
            ("\u{1160}", 1),
            ("\u{1f6d8}", 1),
            // Doubles.
            ("中", 2),
            ("가", 2),
            ("Ａ", 2),
            ("ｱ", 1),
            ("😀", 2),
            ("⌚", 2),
            ("\u{20000}", 2),
            // Selectors: FE0F after a scalar from U+0080 makes two; FE0E keeps a single.
            ("☺\u{fe0f}", 2),
            ("☺\u{fe0e}", 1),
            ("☺", 1),
            ("a\u{fe0f}", 1),
            ("⌚\u{fe0e}", 2),
            // Joined emoji and modifiers.
            ("👨\u{200d}👩\u{200d}👧", 2),
            ("👍\u{1f3fd}", 2),
            ("✋\u{1f3fd}", 2),
            // Flags and a lone regional indicator.
            ("🇯🇵", 2),
            ("🇯", 2),
            ("🇯🇵🇫🇷", 4),
            // Keycaps.
            ("1\u{fe0f}\u{20e3}", 2),
            ("#\u{20e3}", 2),
        ];
        for (text, cells) in cases {
            assert_eq!(width(text), *cells, "{text:?}");
        }
    }

    #[test]
    fn clusters_keep_their_text() {
        assert_eq!(clusters("ab"), [("a", 1), ("b", 1)]);
        assert_eq!(
            clusters("e\u{301}中\u{200b}"),
            [("e\u{301}", 1), ("中", 2), ("\u{200b}", 0)]
        );
        assert_eq!(clusters("🇯🇵a"), [("🇯🇵", 2), ("a", 1)]);
    }

    #[test]
    fn a_statement_with_an_undefined_width_is_not_measurable() {
        for text in [
            "abc",
            "中",
            "\u{ad}",
            "a\u{200b}",
            "a\u{301}",
            "👍\u{1f3fd}",
            "",
        ] {
            assert!(measurable(text), "{text:?}");
        }
        for text in [
            "\u{378}",
            "a\u{378}",
            "\u{e000}",
            "\u{1160}",
            "\u{1f6d8}",
            "\u{4dc0}",
            "\u{ffff}",
            "a\u{360}\u{489}",
        ] {
            assert!(!measurable(text), "{text:?}");
        }
    }
}
