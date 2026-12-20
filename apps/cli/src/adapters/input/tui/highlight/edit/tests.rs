use super::*;
use crate::domain::patch::{self, Line};

fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
    ))
    .unwrap()
}

/// The dark theme's tokens with highlighting off.
const DARK_PLAIN: Plain = Plain {
    text: Color::Rgb(255, 255, 255),
    inactive: Style::new().fg(Color::Rgb(153, 153, 153)),
    added: Color::Rgb(34, 92, 43),
    removed: Color::Rgb(122, 41, 54),
    added_word: Color::Rgb(56, 166, 96),
    removed_word: Color::Rgb(179, 89, 107),
    added_dimmed: Color::Rgb(71, 88, 74),
    removed_dimmed: Color::Rgb(105, 72, 77),
};

/// A list of the one range `range`.
fn one(range: Range<usize>) -> Vec<Range<usize>> {
    std::iter::once(range).collect()
}

fn theme(name: &'static str) -> Theme {
    Theme {
        name,
        overrides: Overrides::NONE,
        plain: DARK_PLAIN,
    }
}

fn line(kind: Kind, text: &str) -> Line {
    Line {
        kind,
        text: text.to_owned(),
    }
}

/// A hunk of a context line, one removed line `old` and one added line `new`.
fn pair(old: &str, new: &str) -> Hunk {
    Hunk {
        old_start: 1,
        lines: vec![
            line(Kind::Context, "fn main() {"),
            line(Kind::Removed, old),
            line(Kind::Added, new),
        ],
    }
}

/// The changed words of `old` and `new`, with highlighting on or off.
fn words_of(old: &str, new: &str, highlighting: bool) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let rows = edit_base(
        &pair(old, new),
        &theme("dark"),
        Level::TrueColour,
        false,
        highlighting,
    );
    (rows[1].words.clone(), rows[2].words.clone())
}

/// The hunk of each of case (f)'s Edits: `old_string` replaced by `new_string` in `before`.
fn recorded_hunks() -> Vec<(String, Hunk)> {
    let fixture = fixture();
    fixture["codeHighlighting"]["edits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edit| {
            let before = edit["before"].as_str().unwrap();
            let after = before.replacen(
                edit["old_string"].as_str().unwrap(),
                edit["new_string"].as_str().unwrap(),
                1,
            );
            let mut hunks = patch::hunks(before, &after);
            assert_eq!(hunks.len(), 1);
            (edit["file"].as_str().unwrap().to_owned(), hunks.remove(0))
        })
        .collect()
}

/// Case (f): the changed words of the `lib.rs` Update, with highlighting on (dark, light,
/// custom) and off (off): rows 27 and 28 of `edit-rs`, whose code starts at column 9. The
/// TypeScript and Python Updates change more than 0.4 of their text and mark none.
#[test]
fn the_recorded_updates_mark_the_recorded_words() {
    let removed = vec![8..9, 16..17, 19..20];
    let added = vec![8..14, 15..19, 25..27, 29..31, 33..40];
    for highlighting in [true, false] {
        for (file, hunk) in recorded_hunks() {
            let rows = edit_base(
                &hunk,
                &theme("dark"),
                Level::TrueColour,
                false,
                highlighting,
            );
            let words = |kind: Kind| -> Vec<Range<usize>> {
                rows.iter()
                    .filter(|row| row.kind == kind)
                    .flat_map(|row| row.words.clone())
                    .collect()
            };
            let expected = match file.as_str() {
                "lib.rs" => (removed.clone(), added.clone()),
                _ => (Vec::new(), Vec::new()),
            };
            assert_eq!(
                (words(Kind::Removed), words(Kind::Added)),
                expected,
                "{file}, highlighting {highlighting}"
            );
            assert!(words(Kind::Context).is_empty());
        }
    }
}

/// A changed share of exactly 0.4 still marks its words; above it none are marked (`te`, `Je`).
#[test]
fn words_are_marked_up_to_four_tenths_changed() {
    for highlighting in [true, false] {
        assert_eq!(
            words_of("ab cd", "ab ef", highlighting),
            (one(3..5), one(3..5)),
            "4 of 10 changed, highlighting {highlighting}"
        );
        assert_eq!(
            words_of("ab cd", "ab efg", highlighting),
            (Vec::new(), Vec::new()),
            "5 of 11 changed, highlighting {highlighting}"
        );
    }
}

/// With highlighting on, an unmatched middle of 32 tokens or more is first estimated by its
/// tokens' counts (`Oe`): a middle of other words is rejected before any comparison, and a
/// middle of the same words in another order is still compared and marked.
#[test]
fn a_long_unmatched_middle_is_estimated_first() {
    let joined = |prefix: &str| {
        (0..16)
            .map(|i| format!("{prefix}{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (old, other) = (joined("a"), joined("b"));
    assert!(tokens(&old).len() + tokens(&other).len() >= EARLY);
    assert_eq!(words_highlighted(&old, &other), (Vec::new(), Vec::new()));
    let rotated = format!("{} a0", old.strip_prefix("a0 ").unwrap());
    assert_eq!(words_highlighted(&old, &rotated), (one(0..3), one(50..53)));
}

/// With highlighting on, a changed range widens to whole graphemes (`qe`): the removed accent
/// marks its letter too. With it off the comparison's range stays as it is.
#[test]
fn changed_words_widen_to_whole_graphemes_with_highlighting_on() {
    let old = "cafe\u{301} x";
    assert_eq!(words_of(old, "cafe x", true), (one(3..6), Vec::new()));
    assert_eq!(words_of(old, "cafe x", false), (one(4..6), Vec::new()));
    assert_eq!(graphemes("ab", vec![0..1, 1..2]), one(0..2));
    assert_eq!(graphemes("a\u{1f600}b", one(1..3)), one(1..5));
}

/// The tokens of each comparison: with highlighting on letters, numbers and underscores in any
/// script, white space and single characters; with it off Latin words, and a carriage return
/// with its line feed.
#[test]
fn lines_are_cut_into_their_comparisons_tokens() {
    assert_eq!(
        tokens("let été_2 = x;\u{a0}\u{1f600}"),
        [
            "let",
            " ",
            "été_2",
            " ",
            "=",
            " ",
            "x",
            ";",
            "\u{a0}",
            "\u{1f600}"
        ]
    );
    assert_eq!(tokens("日本語 текст"), ["日本語", " ", "текст"]);
    assert_eq!(
        words("日本 ab_1\u{ad}\r\nx×y"),
        ["日", "本", " ", "ab_1\u{ad}", "\r\n", "x", "×", "y"]
    );
    assert_eq!(words("Ḁb  c\u{2028}"), ["Ḁb", "  ", "c", "\u{2028}"]);
}

/// Removed and added lines are compared in order within each run of changes (`ve`).
#[test]
fn removals_pair_with_the_additions_that_follow_them() {
    use Kind::{Added as A, Context as C, Removed as R};
    assert_eq!(pairs([R, R, A].into_iter()), [(0, 2)]);
    assert_eq!(pairs([R, A, A, C, R, A].into_iter()), [(0, 1), (4, 5)]);
    assert_eq!(pairs([R, C, A].into_iter()), []);
    assert_eq!(pairs([A, R].into_iter()), []);
}

/// The comparison of token lists keeps the comparator's order: in each gap the removals, then
/// the additions, then the shared run.
#[test]
fn comparisons_put_removals_before_additions() {
    let changes = diff(&["a", "b", "c"], &["a", "x", "c"]);
    let sides: Vec<(Side, Vec<&str>)> = changes.into_iter().map(|c| (c.side, c.tokens)).collect();
    assert_eq!(
        sides,
        [
            (Side::Both, vec!["a"]),
            (Side::Removed, vec!["b"]),
            (Side::Added, vec!["x"]),
            (Side::Both, vec!["c"]),
        ]
    );
    let none: [&str; 0] = [];
    assert!(diff(&none, &none).is_empty());
    assert_eq!(matches(&[1, 2], &[]), [(2, 0, 0)]);
    assert_eq!(matches(&[], &[1]), [(0, 1, 0)]);
}

/// The styles of a removed, an added and a context line.
fn line_styles(
    name: &'static str,
    level: Level,
    dimmed: bool,
) -> [(Style, Style, Style, Style); 3] {
    let rows = edit_base(&pair("a", "b"), &theme(name), level, dimmed, true);
    let of = |row: &Row| {
        (
            row.gutter_style,
            row.marker_style,
            row.code_style,
            row.word_style,
        )
    };
    [of(&rows[1]), of(&rows[2]), of(&rows[0])]
}

fn on(fg: Color, bg: Color) -> Style {
    Style::new().fg(fg).bg(bg)
}

/// With highlighting on, the colours of each branch of the Edit renderer's table (`ae`): dark,
/// light and their colour-blind forms at true colours and in the 256-colour palette, which no
/// colour level also uses, and the ANSI themes; a context line's gutter dim, its colours the
/// terminal's, and a removed line's code dim in an ANSI theme.
#[test]
fn edit_colours_follow_the_theme_and_the_colour_level() {
    let reset = on(Color::Reset, Color::Reset);
    let context = (reset.add_modifier(Modifier::DIM), reset, reset, reset);
    let i = Color::Indexed;
    for (name, level, removed, added) in [
        (
            "dark",
            Level::TrueColour,
            (rgb(0xdc5a5a), rgb(0xf8f8f2), rgb(0x3d0100), rgb(0x5c0200)),
            (rgb(0x50c850), rgb(0xf8f8f2), rgb(0x022800), rgb(0x044700)),
        ),
        (
            "dark",
            Level::Palette256,
            (i(167), i(231), i(52), i(52)),
            (i(77), i(231), i(22), i(28)),
        ),
        (
            "dark",
            Level::None,
            (i(167), i(231), i(52), i(52)),
            (i(77), i(231), i(22), i(28)),
        ),
        (
            "dark-daltonized",
            Level::TrueColour,
            (rgb(0xdc5a5a), rgb(0xf8f8f2), rgb(0x3d0100), rgb(0x5c0200)),
            (rgb(0x51a0c8), rgb(0xf8f8f2), rgb(0x001b29), rgb(0x003047)),
        ),
        (
            "dark-daltonized",
            Level::Palette256,
            (i(167), i(231), i(52), i(52)),
            (i(74), i(231), i(17), i(24)),
        ),
        (
            "light",
            Level::TrueColour,
            (rgb(0xcf222e), rgb(0x333333), rgb(0xffdcdc), rgb(0xffc7c7)),
            (rgb(0x248a3d), rgb(0x333333), rgb(0xdcffdc), rgb(0xb2ffb2)),
        ),
        (
            "light",
            Level::Palette256,
            (i(160), i(236), i(224), i(224)),
            (i(29), i(236), i(194), i(157)),
        ),
        (
            "light-daltonized",
            Level::TrueColour,
            (rgb(0xcf222e), rgb(0x333333), rgb(0xffdcdc), rgb(0xffc7c7)),
            (rgb(0x24578a), rgb(0x333333), rgb(0xdbedff), rgb(0xb3d9ff)),
        ),
    ] {
        let context_line = format!("{name} {level:?}");
        let [r, a, c] = line_styles(name, level, false);
        let (decoration, text, line, word) = removed;
        assert_eq!(
            r,
            (
                on(decoration, line),
                on(decoration, line),
                on(text, line),
                on(text, word)
            ),
            "{context_line}: removed"
        );
        let (decoration, text, line, word) = added;
        assert_eq!(
            a,
            (
                on(decoration, line),
                on(decoration, line),
                on(text, line),
                on(text, word)
            ),
            "{context_line}: added"
        );
        assert_eq!(c, context, "{context_line}: context");
    }
    for (name, text) in [("dark-ansi", 7), ("light-ansi", 0)] {
        for level in [Level::TrueColour, Level::Palette256, Level::None] {
            let [r, a, c] = line_styles(name, level, false);
            let dim = |style: Style| style.add_modifier(Modifier::DIM);
            let text = on(i(text), Color::Reset);
            let removed = on(i(9), Color::Reset);
            assert_eq!(
                r,
                (removed, removed, dim(text), dim(text)),
                "{name} {level:?}"
            );
            let added = on(i(10), Color::Reset);
            assert_eq!(a, (added, added, text, text), "{name} {level:?}");
            assert_eq!(c, (dim(text), text, text, text), "{name} {level:?}");
        }
    }
}

/// A dimmed diff is dim throughout and marks no changed word, with highlighting on and off.
#[test]
fn a_dimmed_diff_is_dim_and_marks_no_word() {
    let hunk = pair("ab cd", "ab ef");
    for highlighting in [true, false] {
        let rows = edit_base(&hunk, &theme("dark"), Level::TrueColour, true, highlighting);
        assert!(
            rows.iter().all(|row| row.words.is_empty()),
            "{highlighting}"
        );
    }
    let rows = edit_base(&hunk, &theme("dark"), Level::TrueColour, true, true);
    for row in &rows {
        for style in [row.gutter_style, row.marker_style, row.code_style] {
            assert!(style.add_modifier.contains(Modifier::DIM), "{row:?}");
        }
    }
    let rows = edit_base(&hunk, &theme("dark"), Level::TrueColour, true, false);
    let inactive = rgb(0x999999);
    assert_eq!(rows[1].code_style, on(inactive, rgb(0x69484d)));
    assert_eq!(rows[2].code_style, on(inactive, rgb(0x47584a)));
    assert_eq!(rows[0].code_style, Style::new().fg(inactive));
}

/// With highlighting off, a changed line takes the theme's text on its diff tokens and a context
/// line's gutter the inactive colour (case (f), `off`, rows 24 to 30 of `edit-rs`); below true
/// colours they go to the 256-colour palette, and at no colour level there are none.
#[test]
fn without_highlighting_lines_take_the_themes_tokens() {
    let rows = edit_base(
        &pair("ab cd", "ab ef"),
        &theme("dark"),
        Level::TrueColour,
        false,
        false,
    );
    let white = rgb(0xffffff);
    let removed = on(white, rgb(0x7a2936));
    assert_eq!(
        (
            rows[1].gutter_style,
            rows[1].marker_style,
            rows[1].code_style,
            rows[1].padding
        ),
        (removed, removed, removed, Some(removed))
    );
    assert_eq!(rows[1].word_style, on(white, rgb(0xb3596b)));
    let added = on(white, rgb(0x225c2b));
    assert_eq!(
        (rows[2].gutter_style, rows[2].padding),
        (added, Some(added))
    );
    assert_eq!(rows[2].word_style, on(white, rgb(0x38a660)));
    let inactive = Style::new().fg(rgb(0x999999));
    assert_eq!(
        (
            rows[0].gutter_style,
            rows[0].marker_style,
            rows[0].code_style,
            rows[0].padding
        ),
        (inactive, inactive, Style::new(), None)
    );
    let rows = edit_base(
        &pair("ab cd", "ab ef"),
        &theme("dark"),
        Level::Palette256,
        false,
        false,
    );
    let i = Color::Indexed;
    assert_eq!(
        rows[1].code_style,
        on(i(231), theme::palette_256(rgb(0x7a2936)))
    );
    assert_eq!(rows[0].gutter_style, Style::new().fg(i(246)));
    let rows = edit_base(
        &pair("ab cd", "ab ef"),
        &theme("dark"),
        Level::None,
        false,
        false,
    );
    for row in &rows {
        for style in [
            row.gutter_style,
            row.marker_style,
            row.code_style,
            row.word_style,
        ] {
            assert_eq!(style, Style::new());
        }
    }
}

/// A custom theme's diff tokens over the Edit renderer's colours (`De`): a valid line or word
/// token replaces the table's, an invalid one keeps it; a dimmed diff takes the dimmed line token
/// where one is set, even one that names no colour, and the plain token where none is.
#[test]
fn custom_diff_tokens_replace_the_lines_and_words() {
    let mut theme = theme("dark");
    theme.overrides = Overrides {
        added: token("#ff0000"),
        removed: token("rgb(0, 0, 255)"),
        added_dimmed: Token::Unset,
        removed_dimmed: token("blue-ish"),
        added_word: token("ansi:blue"),
        removed_word: token("not a colour"),
    };
    let styles = |theme: &Theme, dimmed: bool| {
        let rows = edit_base(
            &pair("ab cd", "ab ef"),
            theme,
            Level::TrueColour,
            dimmed,
            true,
        );
        [&rows[1], &rows[2]].map(|row| (row.code_style.bg, row.word_style.bg))
    };
    let [removed, added] = styles(&theme, false);
    assert_eq!(removed, (Some(rgb(0x0000ff)), Some(rgb(0x5c0200))));
    assert_eq!(added, (Some(rgb(0xff0000)), Some(Color::Indexed(4))));
    let [removed, added] = styles(&theme, true);
    assert_eq!(
        removed.0,
        Some(rgb(0x3d0100)),
        "an invalid dimmed token keeps the table's"
    );
    assert_eq!(
        added.0,
        Some(rgb(0xff0000)),
        "no dimmed token: the plain one"
    );
    theme.overrides.added_dimmed = token("#00ff00");
    let [_, added] = styles(&theme, true);
    assert_eq!(added.0, Some(rgb(0x00ff00)));
    let [_, added] = styles(&theme, false);
    assert_eq!(
        added.0,
        Some(rgb(0xff0000)),
        "a dimmed token leaves undimmed diffs alone"
    );
    // In the 256-colour palette an overriding true colour is quantised as the table's are.
    let rows = edit_base(&pair("a", "b"), &theme, Level::Palette256, false, true);
    assert_eq!(rows[2].code_style.bg, Some(Color::Indexed(196)));
}

/// The colours a custom theme's value names for the Edit renderer (`H`).
#[test]
fn values_name_colours_as_the_edit_renderer_reads_them() {
    for (value, expected) in [
        ("rgb(175,135,255)", Token::Colour(u(175, 135, 255))),
        ("rgb( 1, 2, 3 )", Token::Colour(u(1, 2, 3))),
        ("rgb(1 ,2,3)", Token::Invalid),
        ("rgb(1,  2,3)", Token::Invalid),
        ("rgb(0,0,256)", Token::Invalid),
        ("#FF0000", Token::Colour(u(255, 0, 0))),
        ("#abc", Token::Colour(u(0xaa, 0xbb, 0xcc))),
        ("#ff00", Token::Invalid),
        (" #ff0000", Token::Invalid),
        ("ansi256(42)", Token::Colour(Paint::Index(42))),
        ("ansi256( 7 )", Token::Colour(Paint::Index(7))),
        ("ansi:redBright", Token::Colour(Paint::Index(9))),
        ("ansi:purple", Token::Invalid),
        ("", Token::Invalid),
    ] {
        assert_eq!(token(value), expected, "{value:?}");
    }
}

/// True colours in the Edit renderer's 256-colour palette (`we`), as colour-levels-120x40.json
/// records the dark theme's diff (rows 28 and 29 of d-vscode).
#[test]
fn true_colours_take_the_edit_renderers_palette_indices() {
    for ((r, g, b), index) in [
        ((61, 1, 0), 52),
        ((220, 90, 90), 167),
        ((248, 248, 242), 231),
        ((80, 200, 80), 77),
        ((255, 0, 0), 196),
        ((0, 0, 255), 21),
        ((128, 128, 128), 244),
        ((3, 3, 3), 16),
        ((51, 51, 51), 236),
    ] {
        assert_eq!(quantised(r, g, b), index, "{r},{g},{b}");
    }
}

/// A diff row's line number, kind and code, read from the text `diff_rows` draws.
#[test]
fn a_diff_row_is_read_from_its_text() {
    assert_eq!(
        parse("      1 -alpha"),
        Some((1, Kind::Removed, "alpha".into()))
    );
    assert_eq!(
        parse("      1 +gamma"),
        Some((1, Kind::Added, "gamma".into()))
    );
    assert_eq!(
        parse("      2  beta"),
        Some((2, Kind::Context, "beta".into()))
    );
    assert_eq!(
        parse("     12 -x  "),
        Some((12, Kind::Removed, "x  ".into()))
    );
    assert_eq!(parse("      4  "), Some((4, Kind::Context, String::new())));
    assert_eq!(parse("     ..."), None);
    assert_eq!(parse("  ⎿  Added 1 line"), None);
    assert_eq!(parse("      1 *x"), None);
}

/// The style runs of an Edit result's rows: every hunk after the result row, '...' between
/// them, and no other row; the background of a changed line fills its row to seven cells before
/// the end.
#[test]
fn runs_cover_each_hunks_rows_and_no_other() {
    let rows: Vec<String> = [
        "● Update(a.txt)",
        "  ⎿ \u{a0}Added 2 lines, removed 2 lines",
        "      1 -old",
        "      1 +new",
        "     ...",
        "      7  same",
        "      8 -x",
        "      8 +y",
        "● Done",
        "      1 -not a diff's row",
    ]
    .map(String::from)
    .to_vec();
    let runs = runs(&rows, &theme("dark"), Level::TrueColour, true, 40);
    let removed = on(rgb(0xdc5a5a), rgb(0x3d0100));
    let text = on(rgb(0xf8f8f2), rgb(0x3d0100));
    assert_eq!(runs[2], [(5, 9, removed), (9, 33, text)]);
    let with_runs: Vec<usize> = (0..rows.len()).filter(|&at| !runs[at].is_empty()).collect();
    assert_eq!(with_runs, [2, 3, 5, 6, 7]);
    // A row whose gutter the hunk does not draw again keeps no style.
    let mut changed = rows.clone();
    changed[3] = "      2 +new".into();
    let runs = super::runs(&changed, &theme("dark"), Level::TrueColour, true, 40);
    assert!(runs[3].is_empty());
}

/// A wide character takes two cells and the word after it starts two cells on.
#[test]
fn runs_count_cells_by_grapheme_width() {
    let rows: Vec<String> = [
        "  ⎿ \u{a0}Added 1 line, removed 1 line",
        "      1 -日 ab cd",
        "      1 +日 ab ef",
    ]
    .map(String::from)
    .to_vec();
    let runs = runs(&rows, &theme("dark"), Level::TrueColour, true, 40);
    let line = on(rgb(0xf8f8f2), rgb(0x3d0100));
    let word = on(rgb(0xf8f8f2), rgb(0x5c0200));
    assert_eq!(
        runs[1][1..],
        [(9, 15, line), (15, 17, word), (17, 33, line)]
    );
}
