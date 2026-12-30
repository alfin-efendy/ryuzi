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

use super::super::runtime::{bounded_starts, Bound, Child};

/// Edit `de`: the file's name or the part before its first dot (`ee`), then its extension, then
/// its first line after a byte order mark; nothing else names a grammar.
#[test]
fn the_grammar_follows_the_name_then_the_extension_then_the_first_line() {
    let cases: [(&str, Option<&str>, Option<&str>); 33] = [
        ("Dockerfile", None, Some("dockerfile")),
        ("src/Dockerfile.dev", None, Some("dockerfile")),
        ("Makefile", None, Some("makefile")),
        ("Rakefile", None, Some("ruby")),
        ("Gemfile", None, Some("ruby")),
        (r"C:\work\CMakeLists.txt", None, Some("cmake")),
        // The name comes before the extension, the extension before the first line.
        ("Makefile.py", None, Some("makefile")),
        ("main.py", Some("#!/bin/bash"), Some("python")),
        ("lib.rs", None, Some("rust")),
        ("dir.d/app.TS", None, Some("typescript")),
        ("view.html", None, Some("xml")),
        ("rule.cedar", None, Some("cedar")),
        // A name the table does not hold as written, and extensions that name no grammar.
        ("dockerfile", None, None),
        ("archive.tar.gz", None, None),
        (".bashrc", None, None),
        (".rs", Some("#!/bin/bash"), Some("bash")),
        ("..rs", Some("#!/bin/bash"), Some("rust")),
        ("notes.", None, None),
        ("README", None, None),
        ("README", Some(""), None),
        // A first line: the shebang's names in order, '/sh' before 'python'.
        ("run", Some("#!/bin/bash"), Some("bash")),
        ("run", Some("#!/bin/sh -e"), Some("bash")),
        ("run", Some("#!/usr/bin/env python3"), Some("python")),
        ("run", Some("#!/opt/shiny/python"), Some("bash")),
        ("run", Some("#!/usr/bin/env node"), Some("javascript")),
        ("run", Some("#!/usr/bin/ruby -w"), Some("ruby")),
        ("run", Some("#!/usr/bin/perl"), Some("perl")),
        ("run", Some("\u{feff}#!/bin/bash"), Some("bash")),
        ("run", Some("#!/usr/bin/fish"), None),
        ("index", Some("<?php echo 1;"), Some("php")),
        ("feed", Some("\u{feff}<?xml version=\"1.0\"?>"), Some("xml")),
        ("feed", Some(" <?xml version=\"1.0\"?>"), None),
        ("run", Some("# bash"), None),
    ];
    for (file, first_line, expected) in cases {
        assert_eq!(
            language(file, first_line),
            expected,
            "{file} {first_line:?}"
        );
    }
}

/// Every hunk of one Update gets the file's first line. The next Update starts afresh.
#[test]
fn a_shebang_in_the_first_hunk_colours_the_later_hunks_of_that_file() {
    let rows = [
        "● Update(run)",
        "  ⎿ \u{a0}Added 2 lines",
        "      1  #!/usr/bin/env python3",
        "      2 +pass",
        "     ...",
        "      9 +pass",
        "● Update(other)",
        "  ⎿ \u{a0}Added 1 line",
        "      9 +pass",
    ]
    .map(String::from);
    let marks = runs(&rows, &theme("dark"), Level::TrueColour, true, 40);
    let keyword = (9, 13, on(rgb(0xf92672), rgb(0x022800)));
    assert_eq!(marks[3][1], keyword);
    assert_eq!(marks[5][1], keyword);
    assert_eq!(marks[8][1].2.fg, Some(rgb(0xf8f8f2)));
}

/// A scope tree of `pieces`: text leaves, each in a node of its scope if it has one.
fn tree(pieces: &[(&str, Option<&str>)]) -> Node {
    Node {
        scope: None,
        children: pieces
            .iter()
            .map(|&(text, scope)| match scope {
                None => Child::Text(text.to_owned()),
                Some(scope) => Child::Node(Node {
                    scope: Some(scope.to_owned()),
                    children: vec![Child::Text(text.to_owned())],
                }),
            })
            .collect(),
    }
}

/// A hunk of context, removed, added and context lines.
fn traced() -> Hunk {
    Hunk {
        old_start: 4,
        lines: vec![
            line(Kind::Context, "fn main() {"),
            line(Kind::Removed, "    let x = 1;"),
            line(Kind::Added, "    let y = 2;"),
            line(Kind::Context, "}"),
        ],
    }
}

/// The calls the rows of `hunk` make to the tokenizer, when it answers each with `answer` and
/// the work of each line is `costs`' next value.
fn calls(
    hunk: &Hunk,
    language: Option<&'static str>,
    costs: &[usize],
    mut answer: impl FnMut(usize, &str) -> Tokens,
) -> (Vec<(String, String)>, Vec<Row>) {
    let mut called = Vec::new();
    let mut costed = costs.iter();
    let rows = syntax_rows(
        hunk,
        language,
        &theme("dark"),
        Level::TrueColour,
        false,
        |_, _| costed.next().copied().unwrap_or(0),
        |canonical, text| {
            called.push((canonical.to_owned(), text.to_owned()));
            answer(called.len() - 1, text)
        },
    );
    (called, rows)
}

fn plain_tokens(text: &str, reason: Reason) -> Tokens {
    Tokens::Plain {
        text: text.to_owned(),
        reason,
    }
}

/// Edit `Q.buildRows`, `ge` and `Ie`: each context and added line goes to the tokenizer alone with
/// a line end after it, in order, and never a removed line; no grammar makes no call.
#[test]
fn each_context_and_added_line_is_highlighted_alone() {
    let (called, rows) = calls(&traced(), Some("rust"), &[], |_, text| {
        Tokens::Tree(tree(&[(text, None)]))
    });
    let expected: Vec<(String, String)> = ["fn main() {\n", "    let y = 2;\n", "}\n"]
        .iter()
        .map(|text| ("rust".to_owned(), (*text).to_owned()))
        .collect();
    assert_eq!(called, expected);
    assert!(rows[1].syntax.is_empty());
    assert_eq!(rows[0].syntax, [(0..11, Color::Reset)]);
    assert_eq!(rows[2].syntax, [(0..14, Color::Rgb(248, 248, 242))]);
    let (called, rows) = calls(&traced(), None, &[], |_, _| unreachable!());
    assert!(called.is_empty());
    assert!(rows.iter().all(|row| row.syntax.is_empty()));
}

/// Edit results use whole lines. A missing final newline makes no backslash note, and a
/// literal "[line break] " on an added line is code, not a broken-row continuation: one call,
/// with the code `dEt` keeps, its 13 units more than 2,000 (`DJ`).
#[test]
fn a_long_addition_without_a_final_newline_is_one_call() {
    let added = format!("[line break] {}", "x".repeat(2001));
    let hunk = patch::hunks("old", &added).remove(0);
    let (called, _) = calls(&hunk, Some("rust"), &[], |_, text| {
        Tokens::Tree(tree(&[(text, None)]))
    });
    let kept = format!("[line break] {}", "x".repeat(2000));
    assert_eq!(called, [("rust".to_owned(), format!("{kept}\n"))]);
}

/// chunk-8330a729.js `dEt`, as `Q.buildRows` calls it on each line before it highlights it: up
/// to 2,000 UTF-16 units (`pBe`) a line is whole; past them it keeps 2,000 and counts the rest.
/// A line starting `[line break] ` (`DJ`) keeps 13 more. Each `<U+XXXX>` escape (`Y8e`) in the
/// first 4,096 units and before the cut counts as one unit. The cut leaves out a high surrogate
/// it would end on, and an escape (`<U+XXXX>` or `\u{XXXX}`) it would split.
#[test]
fn a_line_past_two_thousand_units_is_cut() {
    let a = |n: usize| "a".repeat(n);
    let escape = "<U+200B>";
    let cases: Vec<(String, String, usize)> = vec![
        // Below, at and above the cut.
        (a(1999), a(1999), 0),
        (a(2000), a(2000), 0),
        (a(2001), a(2000), 1),
        (a(5000), a(2000), 3000),
        // Units, not bytes or characters.
        ("é".repeat(2001), "é".repeat(2000), 1),
        ("😀".repeat(1000), "😀".repeat(1000), 0),
        ("😀".repeat(1001), "😀".repeat(1000), 2),
        // The 2,000th unit would be a high surrogate: the cut moves before it.
        (
            format!("a{}", "😀".repeat(1000)),
            format!("a{}", "😀".repeat(999)),
            2,
        ),
        // A marked continuation keeps 13 units more; the marker elsewhere does not.
        (
            format!("[line break] {}", a(2000)),
            format!("[line break] {}", a(2000)),
            0,
        ),
        (
            format!("[line break] {}", a(2001)),
            format!("[line break] {}", a(2000)),
            1,
        ),
        (
            format!("x[line break] {}", a(2000)),
            format!("x[line break] {}", a(1986)),
            14,
        ),
        // An escape counts as one unit; a lower-case one is no escape.
        (
            format!("{escape}{}", a(1999)),
            format!("{escape}{}", a(1999)),
            0,
        ),
        (
            format!("{escape}{}", a(2000)),
            format!("{escape}{}", a(1999)),
            1,
        ),
        (
            format!("<U+200b>{}", a(1999)),
            format!("<U+200b>{}", a(1992)),
            7,
        ),
        // An escape at the cut is not counted.
        (format!("{}{escape}", a(2000)), a(2000), 8),
        // Only escapes in the first 4,096 units count: 512 of the 600, 2,000 + 512 × 7 units.
        (
            format!("{}{}", escape.repeat(600), a(800)),
            format!("{}{}", escape.repeat(600), a(784)),
            16,
        ),
        // The cut would split an escape: it moves before it.
        (
            format!("{}\\u{{200B}}{}", a(1995), "b".repeat(10)),
            a(1995),
            18,
        ),
        (
            format!("{}{}{escape}{}", escape.repeat(512), a(1484), a(10)),
            format!("{}{}", escape.repeat(512), a(1484)),
            18,
        ),
    ];
    for (line, kept, left_out) in &cases {
        let units = line.encode_utf16().count();
        assert_eq!(cut(line), (kept.as_str(), *left_out), "{units} units");
    }
}

/// chunk-8330a729.js `G$t`: what a cut line shows after the code it keeps.
#[test]
fn the_marker_counts_the_units_left_out() {
    assert_eq!(omitted(1), " … [+1 chars]");
    assert_eq!(omitted(3000), " … [+3000 chars]");
}

/// An Edit result's rows draw each line as `dEt` cuts it, with the marker after the code it
/// keeps; a line of up to 2,000 units is drawn whole.
#[test]
fn a_cut_line_is_drawn_with_its_marker() {
    let hunk = Hunk {
        old_start: 1,
        lines: vec![
            line(Kind::Context, "fn main() {"),
            line(Kind::Removed, &"y".repeat(2000)),
            line(Kind::Added, &"x".repeat(2005)),
        ],
    };
    let drawn = cut_hunks(std::slice::from_ref(&hunk));
    let expected = Hunk {
        old_start: 1,
        lines: vec![
            line(Kind::Context, "fn main() {"),
            line(Kind::Removed, &"y".repeat(2000)),
            line(Kind::Added, &format!("{} … [+5 chars]", "x".repeat(2000))),
        ],
    };
    assert_eq!(drawn, [expected]);
}

/// The style of the cells covering `column` among a row's runs.
fn style_at(runs: &[(usize, usize, Style)], column: usize) -> Option<Style> {
    runs.iter()
        .find(|(from, to, _)| (*from..*to).contains(&column))
        .map(|&(_, _, style)| style)
}

/// A cut line's row ends with its marker after the code: with highlighting on in the theme's
/// foreground and background (`D(c)`), which a dark or light theme shows as the terminal's own
/// (`ke`) and an ANSI theme as its foreground, dim on a removed line (`je`); with highlighting off
/// dim (`Se`). The line's padding follows it. The code before it is highlighted alone. A row of
/// short code that ends as a marker does is code.
#[test]
fn a_cut_lines_marker_takes_the_renderers_style() {
    let kept = format!("let {}", "x".repeat(1996));
    let tail = " … [+5 chars]";
    let rows: Vec<String> = vec![
        "● Update(lib.rs)".into(),
        "  ⎿ \u{a0}Added 2 lines, removed 1 line".into(),
        format!("      1 -{kept}{tail}"),
        format!("      1 +{kept}{tail}"),
        format!("      2 +a{tail}"),
    ];
    let width = 2100;
    let (start, end) = (9 + 2000, 9 + 2000 + 13);
    let dark = runs(&rows, &theme("dark"), Level::TrueColour, true, width);
    let terminal = Style::new().fg(Color::Reset).bg(Color::Reset);
    assert_eq!(style_at(&dark[3], start), Some(terminal));
    assert_eq!(style_at(&dark[3], end - 1), Some(terminal));
    assert_eq!(
        style_at(&dark[3], end),
        Some(on(rgb(0xf8f8f2), rgb(0x022800)))
    );
    assert_eq!(
        style_at(&dark[3], 9),
        Some(on(rgb(0x66d9ef), rgb(0x022800)))
    );
    assert_eq!(style_at(&dark[2], start), Some(terminal));
    let ansi = runs(&rows, &theme("dark-ansi"), Level::TrueColour, true, width);
    let foreground = Style::new().fg(Color::Indexed(7)).bg(Color::Reset);
    assert_eq!(style_at(&ansi[3], start), Some(foreground));
    assert_eq!(
        style_at(&ansi[2], start),
        Some(foreground.add_modifier(Modifier::DIM))
    );
    let off = runs(&rows, &theme("dark"), Level::TrueColour, false, width);
    let dim = Style::new().add_modifier(Modifier::DIM);
    assert_eq!(style_at(&off[3], start), Some(dim));
    assert_eq!(style_at(&off[2], start), Some(dim));
    assert_eq!(
        style_at(&off[3], end),
        Some(on(Color::Rgb(255, 255, 255), Color::Rgb(34, 92, 43)))
    );
    // Short code ending as a marker does is drawn as code, on the line's background.
    assert_eq!(
        style_at(&dark[4], 9 + 2),
        Some(on(rgb(0xf8f8f2), rgb(0x022800)))
    );
}

/// A continuation can fit the literal marker after 2,000 units. Nothing was cut.
#[test]
fn a_literal_marker_at_the_continuation_limit_is_code() {
    let code = format!("[line break] {} … [+5 chars]", "x".repeat(1987));
    assert_eq!(code.encode_utf16().count(), 2013);
    let rows = [
        "● Update(a.txt)".to_owned(),
        "  ⎿ \u{a0}Added 1 line".to_owned(),
        format!("      1 +{code}"),
    ];
    let marks = runs(&rows, &theme("dark"), Level::TrueColour, true, 2100);
    assert_eq!(
        style_at(&marks[2], 9 + 2012),
        Some(on(rgb(0xf8f8f2), rgb(0x022800)))
    );
}

/// Edit `ge` with the work Registry `dPa` charges: a line of 2,000 units is one run, charged its
/// length squared, 4,000,000; four such added lines bring the hunk to 16,000,000 and are
/// highlighted, the fifth passes it and stays plain, a short line after it costs nothing and is
/// highlighted, and the next hunk starts from nothing.
#[test]
fn line_work_adds_up_within_a_hunk_and_starts_again_in_the_next() {
    let long = format!("let {}", "x".repeat(1996));
    let mut rows: Vec<String> = vec!["● Update(lib.rs)".into(), "  ⎿ \u{a0}Added 7 lines".into()];
    rows.extend((1..=5).map(|n| format!("      {n} +{long}")));
    rows.push("      6 +let a = 1;".into());
    rows.push("     ...".into());
    rows.push(format!("      9 +{long}"));
    let marks = runs(&rows, &theme("dark"), Level::TrueColour, true, 40);
    let storage = Some(on(rgb(0x66d9ef), rgb(0x022800)));
    let plain = Some(on(rgb(0xf8f8f2), rgb(0x022800)));
    let keyword_cells: Vec<Option<Style>> = [2, 3, 4, 5, 6, 7, 9]
        .iter()
        .map(|&row| style_at(&marks[row], 9))
        .collect();
    assert_eq!(
        keyword_cells,
        [storage, storage, storage, storage, plain, storage, storage]
    );
}

/// Edit `ge` stops at no count of lines: a hunk of 600 lines highlights each (chunk-nvn26ctv.js
/// `IJt`, 500, picks a layout after highlighting failed or was skipped).
#[test]
fn no_count_of_lines_stops_highlighting() {
    let hunk = Hunk {
        old_start: 1,
        lines: (0..600).map(|_| line(Kind::Context, "fn")).collect(),
    };
    let (called, rows) = calls(&hunk, Some("rust"), &[], |_, text| {
        Tokens::Tree(tree(&[(text, Some("keyword"))]))
    });
    assert_eq!(called.len(), 600);
    assert!(rows.iter().all(|row| !row.syntax.is_empty()));
}

/// A call that throws, runs out of a bound or loses text leaves its line and every later line of
/// the hunk plain (`Ie` clears the language); a grammar Ryuzi lacks only its own line.
#[test]
fn a_failed_call_leaves_the_rest_of_the_hunk_plain() {
    for reason in [
        Reason::Error("Unknown language".into()),
        Reason::Exhausted(Bound::Time),
    ] {
        let (called, rows) = calls(&traced(), Some("rust"), &[], |at, text| match at {
            0 => plain_tokens(text, reason.clone()),
            _ => Tokens::Tree(tree(&[(text, Some("keyword"))])),
        });
        assert_eq!(called.len(), 1, "{reason:?}");
        assert!(rows.iter().all(|row| row.syntax.is_empty()), "{reason:?}");
    }
    let (called, rows) = calls(&traced(), Some("cedar"), &[], |at, text| match at {
        0 => plain_tokens(text, Reason::Skipped),
        _ => Tokens::Tree(tree(&[(text, Some("keyword"))])),
    });
    assert_eq!(called.len(), 3);
    assert!(rows[0].syntax.is_empty());
    assert_eq!(rows[3].syntax, [(0..1, Color::Rgb(249, 38, 114))]);
}

/// Edit `ge`: past 16,000,000 units of work over the hunk's lines a line of any work stays
/// plain without a call, and a later line of none is still highlighted.
#[test]
fn work_past_sixteen_million_leaves_costly_lines_plain() {
    let keyword = |_: usize, text: &str| Tokens::Tree(tree(&[(text, Some("keyword"))]));
    let (called, rows) = calls(&traced(), Some("rust"), &[16_000_000, 1, 0], keyword);
    assert_eq!(called.len(), 2);
    assert_eq!(called[1].1, "}\n");
    assert!(!rows[0].syntax.is_empty());
    assert!(rows[2].syntax.is_empty());
    assert!(!rows[3].syntax.is_empty());
    let (called, _) = calls(&traced(), Some("rust"), &[15_999_999, 1, 1], keyword);
    assert_eq!(called.len(), 2);
}

/// Edit `fe`: a leaf takes the scope of the innermost node around it, a `keyword` among `Ee`
/// (trimmed) the storage colour, an unscoped leaf the theme's foreground; the line end takes no
/// cell; leaves that split a grapheme give it to the leaf it starts in (`dAs`).
#[test]
fn leaves_take_their_innermost_scope_and_storage_words() {
    let nested = Node {
        scope: None,
        children: vec![
            Child::Node(Node {
                scope: Some("function".into()),
                children: vec![
                    Child::Node(Node {
                        scope: Some("keyword".into()),
                        children: vec![Child::Text("fn ".into())],
                    }),
                    Child::Text("go".into()),
                ],
            }),
            Child::Node(Node {
                scope: Some("keyword".into()),
                children: vec![Child::Text("return".into())],
            }),
            Child::Text("\n".into()),
        ],
    };
    let code = "fn goreturn";
    let colours = foregrounds(&nested, code, "dark", Mode::TrueColour, Kind::Added);
    assert_eq!(
        colours,
        [
            (0..3, Color::Rgb(102, 217, 239)),
            (3..5, Color::Rgb(248, 248, 242)),
            (5..11, Color::Rgb(249, 38, 114)),
        ]
    );
    // 'e' and a combining acute accent split between a string and an unscoped leaf.
    let split = tree(&[("\"e", Some("string")), ("\u{301}\"", None), ("\n", None)]);
    let colours = foregrounds(
        &split,
        "\"e\u{301}\"",
        "dark",
        Mode::TrueColour,
        Kind::Added,
    );
    assert_eq!(
        colours,
        [
            (0..4, Color::Rgb(230, 219, 116)),
            (4..5, Color::Rgb(248, 248, 242)),
        ]
    );
}

/// Edit `Le`, `ae`, `Ae` and `Re`: every scope of the inventory's Edit tables in each theme, then
/// a dotted scope by its first part, and the foreground for no scope or an unknown one.
#[test]
fn every_scope_takes_the_colour_of_its_theme() {
    let (u, c) = (Paint::Rgb, Paint::Index);
    const SCOPES: [&str; 24] = [
        "keyword",
        "_storage",
        "built_in",
        "type",
        "literal",
        "number",
        "string",
        "title",
        "title.function",
        "title.class",
        "title.class.inherited",
        "params",
        "comment",
        "meta",
        "attr",
        "attribute",
        "variable",
        "variable.language",
        "property",
        "operator",
        "punctuation",
        "symbol",
        "regexp",
        "subst",
    ];
    let f = u(248, 248, 242);
    let monokai = [
        u(249, 38, 114),
        u(102, 217, 239),
        u(166, 226, 46),
        u(166, 226, 46),
        u(190, 132, 255),
        u(190, 132, 255),
        u(230, 219, 116),
        u(166, 226, 46),
        u(166, 226, 46),
        u(166, 226, 46),
        u(166, 226, 46),
        u(253, 151, 31),
        u(117, 113, 94),
        u(117, 113, 94),
        u(166, 226, 46),
        u(166, 226, 46),
        f,
        f,
        f,
        u(249, 38, 114),
        f,
        u(190, 132, 255),
        u(230, 219, 116),
        f,
    ];
    let w = u(51, 51, 51);
    let github = [
        u(167, 29, 93),
        u(167, 29, 93),
        u(0, 134, 179),
        u(0, 134, 179),
        u(0, 134, 179),
        u(0, 134, 179),
        u(24, 54, 145),
        u(121, 93, 163),
        u(121, 93, 163),
        w,
        w,
        u(0, 134, 179),
        u(150, 152, 150),
        u(150, 152, 150),
        u(0, 134, 179),
        u(0, 134, 179),
        u(0, 134, 179),
        u(0, 134, 179),
        u(0, 134, 179),
        u(167, 29, 93),
        w,
        u(0, 134, 179),
        u(24, 54, 145),
        w,
    ];
    // `Me` has twelve entries; 'title.class.inherited' takes 'title' by its first part, the
    // others the foreground.
    let ansi = |fg: Paint| {
        [
            c(13),
            c(14),
            c(14),
            c(14),
            c(12),
            c(12),
            c(10),
            c(11),
            c(11),
            c(11),
            c(11),
            fg,
            c(8),
            c(8),
            fg,
            fg,
            fg,
            fg,
            fg,
            fg,
            fg,
            fg,
            fg,
            fg,
        ]
    };
    // `Re`: Monokai Extended with these, for a dark theme's added lines below true colours.
    let mut re = monokai;
    for (scope, paint) in [
        ("keyword", c(218)),
        ("operator", c(218)),
        ("literal", c(183)),
        ("number", c(183)),
        ("symbol", c(183)),
        ("params", c(215)),
        ("comment", c(250)),
        ("meta", c(250)),
    ] {
        re[SCOPES.iter().position(|known| *known == scope).unwrap()] = paint;
    }
    let cases: [(&str, Mode, Kind, [Paint; 24], Paint); 12] = [
        ("dark", Mode::TrueColour, Kind::Added, monokai, f),
        ("dark", Mode::TrueColour, Kind::Context, monokai, f),
        ("dark", Mode::Palette256, Kind::Added, re, f),
        ("dark", Mode::Palette256, Kind::Context, monokai, f),
        ("dark-daltonized", Mode::Palette256, Kind::Added, re, f),
        ("dark-daltonized", Mode::TrueColour, Kind::Added, monokai, f),
        ("light", Mode::TrueColour, Kind::Added, github, w),
        ("light", Mode::Palette256, Kind::Added, github, w),
        (
            "light-daltonized",
            Mode::TrueColour,
            Kind::Context,
            github,
            w,
        ),
        ("dark-ansi", Mode::Ansi, Kind::Added, ansi(c(7)), c(7)),
        ("light-ansi", Mode::Ansi, Kind::Context, ansi(c(0)), c(0)),
        ("light-ansi", Mode::Ansi, Kind::Added, ansi(c(0)), c(0)),
    ];
    for (name, mode, kind, expected, foreground) in cases {
        for (scope, paint) in SCOPES.iter().zip(expected) {
            assert_eq!(
                scope_paint(Some(scope), name, mode, kind),
                paint,
                "{name} {mode:?} {kind:?} {scope}"
            );
        }
        let at = |scope: &str| SCOPES.iter().position(|known| *known == scope).unwrap();
        let context = format!("{name} {mode:?} {kind:?}");
        let paint = |scope| scope_paint(scope, name, mode, kind);
        assert_eq!(
            paint(Some("title.function.invoke")),
            expected[at("title")],
            "{context}"
        );
        assert_eq!(
            paint(Some("meta.string")),
            expected[at("meta")],
            "{context}"
        );
        assert_eq!(paint(Some("function")), foreground, "{context}");
        assert_eq!(paint(Some("language:css")), foreground, "{context}");
        assert_eq!(paint(None), foreground, "{context}");
    }
}

/// Edit `ke` and `G`: on a context line the theme's foreground, from a scope or none, is the
/// terminal's own; on an added line it is written; below true colours a true colour goes to the
/// palette (`we`) and a palette index stays.
#[test]
fn context_lines_show_the_foreground_as_the_terminals_own() {
    let leaves = tree(&[
        ("let", Some("keyword")),
        (" x", Some("variable")),
        (";\n", None),
    ]);
    let context = foregrounds(&leaves, "let x;", "dark", Mode::TrueColour, Kind::Context);
    assert_eq!(
        context,
        [
            (0..3, Color::Rgb(102, 217, 239)),
            (3..5, Color::Reset),
            (5..6, Color::Reset),
        ]
    );
    let light = foregrounds(&leaves, "let x;", "light", Mode::TrueColour, Kind::Context);
    assert_eq!(light[1], (3..5, Color::Rgb(0, 134, 179)));
    assert_eq!(light[2], (5..6, Color::Reset));
    let added = foregrounds(&leaves, "let x;", "dark", Mode::Palette256, Kind::Added);
    assert_eq!(
        added,
        [
            (0..3, Color::Indexed(81)),
            (3..5, Color::Indexed(231)),
            (5..6, Color::Indexed(231)),
        ]
    );
    let ansi = foregrounds(&leaves, "let x;", "dark-ansi", Mode::Ansi, Kind::Context);
    assert_eq!(ansi[2], (5..6, Color::Indexed(7)));
    let keyword = tree(&[("return", Some("keyword")), ("\n", None)]);
    let added = foregrounds(&keyword, "return", "dark", Mode::Palette256, Kind::Added);
    assert_eq!(added, [(0..6, Color::Indexed(218))]);
}

/// A step of case (f) under `variant`.
fn recorded_step(variant: &str, step: &str) -> serde_json::Value {
    fixture()["codeHighlighting"]["variants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|shot| shot["variant"] == variant)
        .unwrap()["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|shot| shot["step"] == step)
        .unwrap()
        .clone()
}

/// The cells of the rows of the Update of `step` under `variant` from its 'Update(…)' row on, as
/// `runs` styles them, each with the number of its recorded row.
fn recorded_cells(variant: &str, step: &str) -> Vec<(usize, Vec<Style>)> {
    let shot = recorded_step(variant, step);
    let file = match step {
        "edit-rs" => "lib.rs",
        "edit-ts" => "app.ts",
        _ => "main.py",
    };
    let (_, hunk) = recorded_hunks()
        .into_iter()
        .find(|(name, _)| name == file)
        .unwrap();
    // The recording's rows end at their last glyph; the transcript's keep the marker's cell.
    let mut rows = vec![
        format!("● Update({file})"),
        "  ⎿ \u{a0}Added 1 line, removed 1 line".to_owned(),
    ];
    rows.extend(
        edit_base(&hunk, &theme("dark"), Level::TrueColour, false, false)
            .iter()
            .map(|line| format!("     {}{}{}", line.gutter, line.marker, line.code)),
    );
    let header = (0..40)
        .find(|at| shot["rows"][at.to_string()].as_str() == Some(rows[0].as_str()))
        .unwrap();
    let name = match variant {
        "light" => "light",
        "dark-ansi" => "dark-ansi",
        _ => "dark",
    };
    runs(
        &rows,
        &theme(name),
        Level::TrueColour,
        variant != "off",
        120,
    )
    .into_iter()
    .enumerate()
    .map(|(offset, runs)| {
        let mut cells = vec![Style::new(); 120];
        for (from, to, style) in runs {
            cells[from..to].fill(style);
        }
        (header + offset, cells)
    })
    .collect()
}

/// The recorded foreground of the cell at `row`, `column` of `step` under `variant`.
fn recorded_foreground(variant: &str, step: &str, row: usize, column: usize) -> Option<Color> {
    let shot = recorded_step(variant, step);
    let mut found = None;
    for run in shot["styles"].as_array().unwrap() {
        let (at, from, to) = (run[0].as_u64(), run[1].as_u64(), run[2].as_u64());
        if at == Some(row as u64) && (from.unwrap()..to.unwrap()).contains(&(column as u64)) {
            found = run[3]
                .as_str()
                .unwrap()
                .split(',')
                .find_map(|attr| attr.strip_prefix("fg="))
                .map(|fg| match fg.strip_prefix('#') {
                    Some(hex) => rgb(u32::from_str_radix(hex, 16).unwrap()),
                    None => Color::Indexed(fg.parse().unwrap()),
                });
        }
    }
    found
}

/// Measurements section 8: each space of case (f)'s Edit code whose recorded foreground is the
/// cell's before it, the marker's for the indentation after '+', in every highlighted variant,
/// and the context spaces of `dark-ansi`. Spaces that already matched keep their own: after a
/// changed word on the line's background, inside a comment, and with highlighting off.
#[test]
fn a_space_takes_the_foreground_of_the_cell_before_it() {
    // Each step's rows, each with the columns of its spaces.
    type Spaces = (&'static str, &'static [(usize, &'static [usize])]);
    let spaces: [Spaces; 3] = [
        ("edit-rs", &[(28, &[9, 10, 11, 12, 16, 27])]),
        ("edit-ts", &[(25, &[17]), (29, &[14, 28])]),
        ("edit-py", &[(25, &[19])]),
    ];
    let ansi: [Spaces; 1] = [("edit-rs", &[(26, &[11])])];
    let cases = ["dark", "light", "custom", "dark-ansi"]
        .iter()
        .flat_map(|variant| spaces.iter().map(move |space| (*variant, space)))
        .chain(ansi.iter().map(|space| ("dark-ansi", space)));
    for (variant, (step, rows)) in cases {
        let cells = recorded_cells(variant, step);
        for &(row, columns) in *rows {
            let (_, styles) = cells.iter().find(|(at, _)| *at == row).unwrap();
            for &column in columns {
                let expected = recorded_foreground(variant, step, row, column);
                assert!(expected.is_some(), "{variant} {step} {row},{column}");
                assert_eq!(
                    styles[column].fg, expected,
                    "{variant} {step} {row},{column}"
                );
            }
        }
    }
    let kept: [(&str, &str, usize, usize, Option<Color>); 5] = [
        ("dark", "edit-rs", 28, 23, Some(rgb(0xf8f8f2))),
        ("dark", "edit-rs", 28, 45, Some(rgb(0x75715e))),
        ("light", "edit-ts", 29, 21, Some(rgb(0x333333))),
        ("off", "edit-rs", 29, 9, None),
        ("off", "edit-rs", 29, 12, None),
    ];
    for (variant, step, row, column, expected) in kept {
        assert_eq!(
            recorded_foreground(variant, step, row, column),
            expected,
            "the recording: {variant} {step} {row},{column}"
        );
        let cells = recorded_cells(variant, step);
        let (_, styles) = cells.iter().find(|(at, _)| *at == row).unwrap();
        let fg = styles[column].fg.filter(|fg| *fg != Color::Reset);
        assert_eq!(fg, expected, "{variant} {step} {row},{column}");
    }
}

/// With highlighting off an Edit result starts no engine; with it on the first one does.
#[test]
fn without_highlighting_no_line_is_tokenized() {
    std::thread::spawn(|| {
        let rows: Vec<String> = [
            "● Update(lib.rs)",
            "  ⎿ \u{a0}Added 1 line, removed 1 line",
            "      1 -let x = 1;",
            "      1 +let y = 2;",
        ]
        .map(String::from)
        .to_vec();
        runs(&rows, &theme("dark"), Level::TrueColour, false, 40);
        assert_eq!(bounded_starts(), 0);
        let runs = runs(&rows, &theme("dark"), Level::TrueColour, true, 40);
        assert_eq!(bounded_starts(), 1);
        assert_eq!(runs[3][1], (9, 13, on(rgb(0x66d9ef), rgb(0x022800))));
    })
    .join()
    .unwrap();
}

/// JavaScript's white space around a colour's numbers: U+0085 is none of it.
#[test]
fn a_custom_colour_takes_javascripts_white_space_around_its_numbers() {
    for (mark, space) in [
        ('\u{feff}', true),
        ('\u{85}', false),
        ('\u{a0}', true),
        ('\u{3000}', true),
    ] {
        let value = format!("rgb({mark}1,{mark}2,3{mark})");
        let colour = matches!(token(&value), Token::Colour(_));
        assert_eq!(colour, space, "{mark:?}");
    }
}
