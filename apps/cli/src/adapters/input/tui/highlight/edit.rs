//! The base of an Edit result's rows (R4): each line's gutter, marker and code, their styles, the
//! line backgrounds and the ranges of the changed words, with syntax highlighting on and off, as
//! the comparator draws them (chunk-h3v5g6aa.js, `Q.buildRows`, with highlighting on;
//! chunk-nvn26ctv.js, `Se` and `Xe`, with it off), checked against case (f) of
//! fixtures/terminal/custom-themes-and-highlighting-120x40.json. [`edit_rows`] lays the syntax
//! foregrounds of context and added lines over them (`de`, `ge`, `Ie`, `fe` and `Ae`); removed
//! lines never take them.

use std::ops::Range;
use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use regex::Regex;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::super::javascript;
use super::super::theme::{self, Level};
use super::registry;
use super::runtime::{Node, Reason, Tokens};
use crate::domain::patch::{Hunk, Kind};

/// A colour as the Edit renderer keeps it: a true colour (`u`), a palette index (`C`) or the
/// terminal's default (`E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::adapters::input::tui) enum Paint {
    Rgb(u8, u8, u8),
    Index(u8),
    Default,
}

/// A custom theme's value of one diff token, as `De` reads it: none, one that names no colour,
/// or a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::adapters::input::tui) enum Token {
    #[default]
    Unset,
    Invalid,
    Colour(Paint),
}

/// The diff tokens a custom theme overrides: `diffAdded`, `diffRemoved`, their dimmed forms and
/// `diffAddedWord` and `diffRemovedWord` (chunk-nvn26ctv.js, `Oe`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::adapters::input::tui) struct Overrides {
    pub added: Token,
    pub removed: Token,
    pub added_dimmed: Token,
    pub removed_dimmed: Token,
    pub added_word: Token,
    pub removed_word: Token,
}

impl Overrides {
    /// A built-in theme's: no token overridden.
    pub const NONE: Overrides = Overrides {
        added: Token::Unset,
        removed: Token::Unset,
        added_dimmed: Token::Unset,
        removed_dimmed: Token::Unset,
        added_word: Token::Unset,
        removed_word: Token::Unset,
    };
}

/// The theme's colours an Edit result takes with highlighting off: its text, its inactive
/// colour for dimmed cells, and its diff tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::adapters::input::tui) struct Plain {
    pub text: Color,
    pub inactive: Style,
    pub added: Color,
    pub removed: Color,
    pub added_word: Color,
    pub removed_word: Color,
    pub added_dimmed: Color,
    pub removed_dimmed: Color,
}

/// What an Edit result is drawn in: the built-in theme whose Edit colours apply (a custom
/// theme's base), a custom theme's diff tokens and the colours with highlighting off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::adapters::input::tui) struct Theme {
    pub name: &'static str,
    pub overrides: Overrides,
    pub plain: Plain,
}

/// One line of an Edit result: its kind, its gutter (the line number and a space, one cell in),
/// its marker and code, the styles of each, the style of the padding after a changed line, the
/// byte ranges of the code's changed words with their style, and the code's syntax foregrounds by
/// byte range (none with highlighting off, on a removed line or in code of no grammar). A line
/// [`cut`] keeps its code, and the units it leaves out are counted after it in the [`omitted`]
/// marker's style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::adapters::input::tui) struct Row {
    pub kind: Kind,
    pub gutter: String,
    pub marker: char,
    pub code: String,
    pub omitted: usize,
    pub omitted_style: Style,
    pub gutter_style: Style,
    pub marker_style: Style,
    pub code_style: Style,
    pub padding: Option<Style>,
    pub words: Vec<Range<usize>>,
    pub word_style: Style,
    pub syntax: Vec<(Range<usize>, Color)>,
}

/// The rows of `hunk` in `theme` at colour `level`, `dimmed` or not, with syntax highlighting on
/// or off, each line [`cut`] first, as both of the Edit renderers cut it. With it on the colours
/// are the Edit renderer's own (`ae`, with a custom theme's tokens over them, `De`), the
/// 256-colour palette below true colours and at no colour level; with it off they are the
/// theme's text and diff tokens, none at no colour level. Dimmed rows mark no changed words.
pub(in crate::adapters::input::tui) fn edit_base(
    hunk: &Hunk,
    theme: &Theme,
    level: Level,
    dimmed: bool,
    highlighting: bool,
) -> Vec<Row> {
    let numbered = numbers(hunk);
    let digits = numbered
        .iter()
        .map(|number| number.to_string().len())
        .max()
        .unwrap_or(1);
    let words = if dimmed {
        vec![Vec::new(); hunk.lines.len()]
    } else {
        changed_words(hunk, highlighting)
    };
    hunk.lines
        .iter()
        .zip(numbered)
        .zip(words)
        .map(|((line, number), words)| {
            let marker = match line.kind {
                Kind::Removed => '-',
                Kind::Added => '+',
                Kind::Context => ' ',
            };
            let styles = if highlighting {
                highlighted(line.kind, theme, level, dimmed)
            } else {
                plain(line.kind, theme, level, dimmed)
            };
            let (code, omitted) = cut(&line.text);
            Row {
                kind: line.kind,
                gutter: format!("{number:>width$} ", width = digits + 1),
                marker,
                code: code.to_owned(),
                omitted,
                omitted_style: styles.omitted,
                gutter_style: styles.gutter,
                marker_style: styles.marker,
                code_style: styles.code,
                padding: styles.padding,
                words,
                word_style: styles.word,
                syntax: Vec::new(),
            }
        })
        .collect()
}

/// The rows of `hunk` of the file `file`, whose first line is `first_line` when known, with
/// syntax highlighting on: [`edit_base`]'s rows with the syntax foregrounds of their context and
/// added code (`Q.buildRows`). The grammar is the one [`language`] names for the file. Each line
/// goes to the tokenizer alone with a line end after it, in the hunk's order, and carries nothing
/// of the line before but the hunk's language: a line whose call throws leaves it and every later
/// line plain. Once the lines' work (Registry `dPa`) passes [`WORK`], a line of any work stays
/// plain (`ge`).
pub(in crate::adapters::input::tui) fn edit_rows(
    hunk: &Hunk,
    file: &str,
    first_line: Option<&str>,
    theme: &Theme,
    level: Level,
    dimmed: bool,
) -> Vec<Row> {
    syntax_rows(
        hunk,
        language(file, first_line),
        theme,
        level,
        dimmed,
        registry::line_cost,
        |canonical, text| registry::bounded(canonical, text).tokens,
    )
}

/// The work of a hunk's lines past which a line of any work stays plain (Registry `I7r`).
const WORK: usize = 16_000_000;

/// The UTF-16 units of an Edit line drawn before it is cut (chunk-8330a729.js `pBe`).
const CUT: usize = 2_000;

/// What a broken row's continuation starts with (chunk-8330a729.js `DJ`): a line starting with
/// it keeps that many units more.
const CONTINUATION: &str = "[line break] ";

/// The units at a line's start searched for `<U+XXXX>` escapes (chunk-aesextkh.js `h7e`).
const SEARCHED: usize = 4_096;

/// `line` as the Edit renderer cuts it before highlighting and drawing it (chunk-8330a729.js
/// `dEt`): the code it keeps and the UTF-16 units it leaves out. A line of up to [`CUT`] units,
/// [`CONTINUATION`]'s more after it, is whole; each `<U+XXXX>` escape (chunk-sgwgm3b0.js `Y8e`) in
/// the first [`SEARCHED`] units and before the cut counts as one unit. The cut leaves out a high
/// surrogate it would end on (chunk-wpg1dt0m.js `oe`) and an escape, `<U+XXXX>` or `\u{XXXX}`, it
/// would split (chunk-sgwgm3b0.js `rst`).
pub(in crate::adapters::input::tui) fn cut(line: &str) -> (&str, usize) {
    let units: Vec<u16> = line.encode_utf16().collect();
    let mut limit = CUT;
    if line.starts_with(CONTINUATION) {
        limit += CONTINUATION.len();
    }
    let searched = &units[..units.len().min(SEARCHED)];
    let mut at = 0;
    while let Some((start, length)) = next_escape(searched, at, false) {
        if start >= limit {
            break;
        }
        limit += length - 1;
        at = start + length;
    }
    if units.len() <= limit {
        return (line, 0);
    }
    let end = if (0xd800..=0xdbff).contains(&units[limit - 1]) {
        limit - 1
    } else {
        limit
    };
    let window = &units[..units.len().min(limit + 10)];
    let mut keep = end;
    let mut at = 0;
    while let Some((start, length)) = next_escape(window, at, true) {
        if start < end && start + length > end {
            keep = start;
            break;
        }
        at = start + length;
    }
    let mut seen = 0;
    let byte = line
        .char_indices()
        .find(|&(_, c)| {
            let reached = seen >= keep;
            seen += c.len_utf16();
            reached
        })
        .map_or(line.len(), |(byte, _)| byte);
    (&line[..byte], units.len() - keep)
}

/// The first escape in `units` from `from` on, its start and length: `<U+` with four to six
/// upper-case hex digits and `>`, or with `either` also `\u{` with one to six and `}`.
fn next_escape(units: &[u16], from: usize, either: bool) -> Option<(usize, usize)> {
    let is = |at: usize, text: &str| {
        text.encode_utf16()
            .enumerate()
            .all(|(offset, unit)| units.get(at + offset) == Some(&unit))
    };
    let hex = |unit: &&u16| matches!(**unit, 0x30..=0x39 | 0x41..=0x46);
    let escape = |at: usize| {
        let (close, digits) = if is(at, "<U+") {
            (">", 4..=6)
        } else if either && is(at, "\\u{") {
            ("}", 1..=6)
        } else {
            return None;
        };
        let length = units[at + 3..].iter().take_while(hex).count();
        (digits.contains(&length) && is(at + 3 + length, close)).then_some(length + 4)
    };
    (from..units.len()).find_map(|at| escape(at).map(|length| (at, length)))
}

/// The marker after a cut line's code (chunk-8330a729.js `G$t`).
pub(in crate::adapters::input::tui) fn omitted(count: usize) -> String {
    format!(" … [+{count} chars]")
}

/// `hunks` as an Edit result's rows draw them: each line [`cut`], the marker of what it leaves
/// out after it.
pub(in crate::adapters::input::tui) fn cut_hunks(hunks: &[Hunk]) -> Vec<Hunk> {
    hunks
        .iter()
        .map(|hunk| Hunk {
            old_start: hunk.old_start,
            lines: hunk
                .lines
                .iter()
                .map(|line| {
                    let (code, left_out) = cut(&line.text);
                    let marker = if left_out > 0 {
                        omitted(left_out)
                    } else {
                        String::new()
                    };
                    crate::domain::patch::Line {
                        kind: line.kind,
                        text: format!("{code}{marker}"),
                    }
                })
                .collect(),
        })
        .collect()
}

/// A marker belongs to the renderer only if the row exceeds its allowance. A continuation
/// or a line containing escapes can fit a literal marker even past [`CUT`].
fn kept_and_left_out(text: &str) -> (&str, usize) {
    let split = || {
        let open = text.rfind(" … [+")?;
        let count: usize = text[open + " … [+".len()..]
            .strip_suffix(" chars]")?
            .parse()
            .ok()?;
        let code = &text[..open];
        let whole = count > 0 && text[open..] == omitted(count);
        (whole && cut(text).1 > 0).then_some((code, count))
    };
    split().unwrap_or((text, 0))
}

/// [`edit_rows`] with the grammar `language` decided, the work of a line given by `cost` (for the
/// line without its line end) and its scope tree by `tokens` (for the line with it).
fn syntax_rows(
    hunk: &Hunk,
    language: Option<&'static str>,
    theme: &Theme,
    level: Level,
    dimmed: bool,
    mut cost: impl FnMut(&str, &str) -> usize,
    mut tokens: impl FnMut(&str, &str) -> Tokens,
) -> Vec<Row> {
    let mut rows = edit_base(hunk, theme, level, dimmed, true);
    let mode = mode(theme, level);
    let mut language = language;
    let mut work = 0usize;
    for row in &mut rows {
        let Some(canonical) = language.filter(|_| row.kind != Kind::Removed) else {
            continue;
        };
        let charged = cost(canonical, &row.code);
        work = work.saturating_add(charged);
        if charged > 0 && work > WORK {
            continue;
        }
        match tokens(canonical, &format!("{}\n", row.code)) {
            Tokens::Tree(tree) => {
                row.syntax = foregrounds(&tree, &row.code, theme.name, mode, row.kind);
            }
            Tokens::Plain {
                reason: Reason::Skipped,
                ..
            } => {}
            Tokens::Plain { .. } => language = None,
        }
    }
    rows
}

/// The files the Edit renderer names a grammar for by their name or the part of it before the
/// first dot (`ee`).
const NAMED: [(&str, &str); 5] = [
    ("Dockerfile", "dockerfile"),
    ("Makefile", "makefile"),
    ("Rakefile", "ruby"),
    ("Gemfile", "ruby"),
    ("CMakeLists", "cmake"),
];

/// The grammar of the file `file` whose first line is `first_line`, as the Edit renderer picks it
/// (`de`): by the file's name or the part of it before the first dot, then by its extension, then
/// by its first line after a byte order mark: a `#!` line naming `bash` or `/sh`, `python`,
/// `node`, `ruby` or `perl`, in that order, or a line starting `<?php` or `<?xml`. None leaves the
/// code plain.
fn language(file: &str, first_line: Option<&str>) -> Option<&'static str> {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = base.split('.').next().unwrap_or(base);
    let named = |name: &str| NAMED.iter().find(|(known, _)| *known == name);
    if let Some(grammar) = named(base)
        .or_else(|| named(stem))
        .and_then(|(_, grammar)| registry::resolve(grammar))
    {
        return Some(grammar);
    }
    // As in extname, the first dot of a hidden file cannot start an extension. A later one can.
    if let Some(grammar) = std::path::Path::new(base)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(registry::resolve)
    {
        return Some(grammar);
    }
    let line = first_line?;
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    if line.starts_with("#!") {
        const SHEBANGS: [(&[&str], &str); 5] = [
            (&["bash", "/sh"], "bash"),
            (&["python"], "python"),
            (&["node"], "javascript"),
            (&["ruby"], "ruby"),
            (&["perl"], "perl"),
        ];
        let (_, grammar) = SHEBANGS
            .iter()
            .find(|(names, _)| names.iter().any(|name| line.contains(name)))?;
        return registry::resolve(grammar);
    }
    if line.starts_with("<?php") {
        return registry::resolve("php");
    }
    if line.starts_with("<?xml") {
        return registry::resolve("xml");
    }
    None
}

/// The words a `keyword` scope is drawn in the storage colour for (`Ee`).
const STORAGE: [&str; 16] = [
    "const",
    "let",
    "var",
    "function",
    "class",
    "type",
    "interface",
    "enum",
    "namespace",
    "module",
    "def",
    "fn",
    "func",
    "struct",
    "trait",
    "impl",
];

/// The foregrounds of Monokai Extended and of GitHub (`_` and `W`).
const MONOKAI_TEXT: Paint = u(248, 248, 242);
const GITHUB_TEXT: Paint = u(51, 51, 51);

/// The scope colours of a dark theme, Monokai Extended's (`q`).
const MONOKAI: [(&str, Paint); 24] = [
    ("keyword", u(249, 38, 114)),
    ("_storage", u(102, 217, 239)),
    ("built_in", u(166, 226, 46)),
    ("type", u(166, 226, 46)),
    ("literal", u(190, 132, 255)),
    ("number", u(190, 132, 255)),
    ("string", u(230, 219, 116)),
    ("title", u(166, 226, 46)),
    ("title.function", u(166, 226, 46)),
    ("title.class", u(166, 226, 46)),
    ("title.class.inherited", u(166, 226, 46)),
    ("params", u(253, 151, 31)),
    ("comment", u(117, 113, 94)),
    ("meta", u(117, 113, 94)),
    ("attr", u(166, 226, 46)),
    ("attribute", u(166, 226, 46)),
    ("variable", MONOKAI_TEXT),
    ("variable.language", MONOKAI_TEXT),
    ("property", MONOKAI_TEXT),
    ("operator", u(249, 38, 114)),
    ("punctuation", MONOKAI_TEXT),
    ("symbol", u(190, 132, 255)),
    ("regexp", u(230, 219, 116)),
    ("subst", MONOKAI_TEXT),
];

/// What a dark theme's added lines take over [`MONOKAI`] below true colours (`Re`).
const MONOKAI_ADDED: [(&str, Paint); 8] = [
    ("keyword", Paint::Index(218)),
    ("operator", Paint::Index(218)),
    ("literal", Paint::Index(183)),
    ("number", Paint::Index(183)),
    ("symbol", Paint::Index(183)),
    ("params", Paint::Index(215)),
    ("comment", Paint::Index(250)),
    ("meta", Paint::Index(250)),
];

/// The scope colours of any other theme, GitHub's (`Z`).
const GITHUB: [(&str, Paint); 24] = [
    ("keyword", u(167, 29, 93)),
    ("_storage", u(167, 29, 93)),
    ("built_in", u(0, 134, 179)),
    ("type", u(0, 134, 179)),
    ("literal", u(0, 134, 179)),
    ("number", u(0, 134, 179)),
    ("string", u(24, 54, 145)),
    ("title", u(121, 93, 163)),
    ("title.function", u(121, 93, 163)),
    ("title.class", GITHUB_TEXT),
    ("title.class.inherited", GITHUB_TEXT),
    ("params", u(0, 134, 179)),
    ("comment", u(150, 152, 150)),
    ("meta", u(150, 152, 150)),
    ("attr", u(0, 134, 179)),
    ("attribute", u(0, 134, 179)),
    ("variable", u(0, 134, 179)),
    ("variable.language", u(0, 134, 179)),
    ("property", u(0, 134, 179)),
    ("operator", u(167, 29, 93)),
    ("punctuation", GITHUB_TEXT),
    ("symbol", u(0, 134, 179)),
    ("regexp", u(24, 54, 145)),
    ("subst", GITHUB_TEXT),
];

/// The scope colours of an ANSI theme, palette indices (`Me`).
const ANSI_SCOPES: [(&str, Paint); 12] = [
    ("keyword", Paint::Index(13)),
    ("_storage", Paint::Index(14)),
    ("built_in", Paint::Index(14)),
    ("type", Paint::Index(14)),
    ("literal", Paint::Index(12)),
    ("number", Paint::Index(12)),
    ("string", Paint::Index(10)),
    ("title", Paint::Index(11)),
    ("title.function", Paint::Index(11)),
    ("title.class", Paint::Index(11)),
    ("comment", Paint::Index(8)),
    ("meta", Paint::Index(8)),
];

/// A table of scope colours.
type Scopes = &'static [(&'static str, Paint)];

/// The colour of code in `scope` on a line of `kind` in the theme `name` written in `mode` (`ae`
/// and `Ae`): the theme's colour of the whole scope, else of its part before the first dot, else
/// the theme's foreground, which unscoped code takes too. A dark theme's added lines take
/// [`MONOKAI_ADDED`] first below true colours.
fn scope_paint(scope: Option<&str>, name: &str, mode: Mode, kind: Kind) -> Paint {
    let dark = name.contains("dark");
    let (scopes, added, foreground): (Scopes, Scopes, Paint) = match mode {
        Mode::Ansi => (&ANSI_SCOPES, &[], Paint::Index(if dark { 7 } else { 0 })),
        Mode::Palette256 if dark && kind == Kind::Added => (&MONOKAI, &MONOKAI_ADDED, MONOKAI_TEXT),
        _ if dark => (&MONOKAI, &[], MONOKAI_TEXT),
        _ => (&GITHUB, &[], GITHUB_TEXT),
    };
    let find = |key: &str| {
        added
            .iter()
            .chain(scopes)
            .find(|(known, _)| *known == key)
            .map(|&(_, paint)| paint)
    };
    scope
        .and_then(|scope| find(scope).or_else(|| find(scope.split('.').next().unwrap_or(scope))))
        .unwrap_or(foreground)
}

/// The syntax foregrounds of `code` on a line of `kind` from the scope `tree` of the line with its
/// line end: each text leaf in the scope of the innermost node it is in, a `keyword` among
/// [`STORAGE`] in `_storage` (`fe`), the leaves widened to whole graphemes (chunk-598skg2w.js
/// `dAs`) and coloured by [`scope_paint`], and the theme's foreground on a context line's default
/// background shown as the terminal's own (`ke`).
fn foregrounds(
    tree: &Node,
    code: &str,
    name: &str,
    mode: Mode,
    kind: Kind,
) -> Vec<(Range<usize>, Color)> {
    let leaves: Vec<(&str, Option<&str>)> = tree
        .leaves()
        .into_iter()
        .map(|(text, path)| {
            let scope = match path.last().copied() {
                Some("keyword") if STORAGE.contains(&text.trim_matches(javascript::space)) => {
                    Some("_storage")
                }
                scope => scope,
            };
            (text, scope)
        })
        .collect();
    let mut out = Vec::new();
    let mut at = 0;
    for (length, scope) in whole_graphemes(&leaves) {
        let (start, end) = (at.min(code.len()), (at + length).min(code.len()));
        at += length;
        if start == end {
            continue;
        }
        let paint = match scope_paint(scope, name, mode, kind) {
            MONOKAI_TEXT | GITHUB_TEXT if kind == Kind::Context => Paint::Default,
            paint => paint,
        };
        out.push((start..end, colour(paint, mode)));
    }
    out
}

/// The byte lengths of `leaves`' texts with their scopes, moved so that no grapheme is split
/// between two of them: each grapheme to the leaf it starts in (`dAs`).
fn whole_graphemes<'a>(leaves: &[(&str, Option<&'a str>)]) -> Vec<(usize, Option<&'a str>)> {
    let text: String = leaves.iter().map(|(text, _)| *text).collect();
    let starts: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).collect();
    let mut end = 0;
    let whole = leaves.iter().all(|(leaf, _)| {
        end += leaf.len();
        end == text.len() || starts.binary_search(&end).is_ok()
    });
    if whole {
        return leaves
            .iter()
            .map(|&(leaf, scope)| (leaf.len(), scope))
            .collect();
    }
    let mut lengths = vec![0; leaves.len()];
    let (mut leaf, mut ends) = (0, leaves.first().map_or(0, |(text, _)| text.len()));
    for (at, grapheme) in text.grapheme_indices(true) {
        while at >= ends && leaf + 1 < leaves.len() {
            leaf += 1;
            ends += leaves[leaf].0.len();
        }
        lengths[leaf] += grapheme.len();
    }
    lengths
        .into_iter()
        .zip(leaves)
        .map(|(length, &(_, scope))| (length, scope))
        .collect()
}

/// The result line immediately before the numbered rows of a file change.
pub(in crate::adapters::input::tui) fn result_header(row: &str) -> bool {
    row.strip_prefix("  ⎿ \u{a0}").is_some_and(|rest| {
        rest.starts_with("Added ") || rest.starts_with("Removed ") || shell_file(row).is_some()
    })
}

/// The file whose lines a command changed, as its result names it: 'Updated a.txt +1 -1'
/// (fixtures/terminal/bash-file-diff-120x40.json).
fn shell_file(row: &str) -> Option<&str> {
    let named = row.strip_prefix("  ⎿ \u{a0}")?;
    let file = ["Updated ", "Created ", "Deleted "]
        .iter()
        .find_map(|change| named.strip_prefix(change))?;
    let count = |file: &str, sign: char| {
        let (name, count) = file.rsplit_once(' ')?;
        let digits = count.strip_prefix(sign)?;
        digits.parse::<usize>().is_ok().then_some(name.len())
    };
    let removed = count(file, '-').map_or(file, |end| &file[..end]);
    let added = count(removed, '+').map_or(removed, |end| &removed[..end]);
    (added.len() < file.len()).then_some(added)
}

/// The style runs of the Edit results among a transcript entry's `rows`, row by row, on a screen
/// `width` cells wide: the rows after an 'Added …' or 'Removed …' result whose gutter holds a
/// number and a marker, hunk by hunk, as `conversation::diff_rows` drew them five cells in. A
/// changed line's background fills the row to [`MARGIN`] cells before its end. With highlighting
/// on, the code takes the syntax colours of the file the 'Update(…)' row above names
/// ([`edit_rows`]), whose first line is known when a hunk shows it. Rows that are no diff's, or
/// whose text the hunk does not give again, have none.
pub(in crate::adapters::input::tui) fn runs(
    rows: &[String],
    theme: &Theme,
    level: Level,
    highlighting: bool,
    width: usize,
) -> Vec<Vec<(usize, usize, Style)>> {
    let mut out = vec![Vec::new(); rows.len()];
    let mut at = 0;
    while at < rows.len() {
        if !result_header(&rows[at]) {
            at += 1;
            continue;
        }
        let file = at
            .checked_sub(1)
            .and_then(|above| updated_file(&rows[above]))
            .or_else(|| shell_file(&rows[at]))
            .unwrap_or_default();
        at += 1;
        // The first line belongs to the file. Each hunk starts its own tokenizer state.
        let mut hint = None;
        loop {
            let first = at;
            let mut lines = Vec::new();
            while let Some(line) = rows.get(at).and_then(|row| parse(row)) {
                lines.push(line);
                at += 1;
            }
            let Some(&(old_start, _, _)) = lines.first() else {
                break;
            };
            // A cut line's row holds the code it kept and its marker.
            let (lines, left_out): (Vec<_>, Vec<_>) = lines
                .iter()
                .map(|(_, kind, text)| {
                    let (code, count) = kept_and_left_out(text);
                    let line = crate::domain::patch::Line {
                        kind: *kind,
                        text: code.to_owned(),
                    };
                    (line, count)
                })
                .unzip();
            let hunk = Hunk { old_start, lines };
            let mut lines = if highlighting {
                if hint.is_none() {
                    hint = first_line(&hunk).map(str::to_owned);
                }
                edit_rows(&hunk, file, hint.as_deref(), theme, level, false)
            } else {
                edit_base(&hunk, theme, level, false, false)
            };
            for (row, left_out) in lines.iter_mut().zip(left_out) {
                if left_out > 0 {
                    row.omitted = left_out;
                }
            }
            for (offset, row) in lines.iter().enumerate() {
                out[first + offset] = cells(&rows[first + offset], row, width, highlighting);
            }
            // Hunks are parted by a '...' row.
            if rows.get(at).map(String::as_str) != Some(&format!("{INDENT}...")) {
                break;
            }
            at += 1;
        }
    }
    out
}

/// The file an 'Update(…)' row names.
fn updated_file(row: &str) -> Option<&str> {
    let rest = &row[row.find("Update(")? + "Update(".len()..];
    Some(&rest[..rest.rfind(')')?])
}

/// The edited file's first line, when `hunk` shows it: its first line that is not removed, if
/// the hunk starts at the file's first line.
fn first_line(hunk: &Hunk) -> Option<&str> {
    (hunk.old_start == 1)
        .then(|| hunk.lines.iter().find(|line| line.kind != Kind::Removed))
        .flatten()
        .map(|line| line.text.as_str())
}

/// The cells an Edit result's rows start at.
const INDENT: &str = "     ";

/// The cells at the end of a row that a changed line's background leaves out
/// (colour-levels-120x40.json and custom-themes-and-highlighting-120x40.json: it ends at column
/// 113 of 120).
const MARGIN: usize = 7;

/// A diff row's line number, kind and code: five spaces, the number right-aligned and a space,
/// then '-', '+' or a space.
fn parse(row: &str) -> Option<(usize, Kind, String)> {
    let rest = row.strip_prefix(INDENT)?;
    let digits = rest.trim_start_matches(' ');
    let end = digits.find(|c: char| !c.is_ascii_digit())?;
    let number = digits[..end].parse().ok()?;
    let mut tail = digits[end..].chars();
    if tail.next() != Some(' ') {
        return None;
    }
    let kind = match tail.next()? {
        '-' => Kind::Removed,
        '+' => Kind::Added,
        ' ' => Kind::Context,
        _ => return None,
    };
    Some((number, kind, tail.as_str().to_owned()))
}

/// The style runs of `row`'s cells as `line` styles them, merged where neighbours share a style;
/// none when the row is not `line`'s text. Cells are laid out as the buffer lays out a string:
/// by grapheme, leaving out control characters and graphemes of no width. A code cell takes its
/// syntax foreground.
///
/// With highlighting on, a space of the code whose background and attributes are those of the
/// cell before it, the marker's for the first, takes that cell's foreground. The comparator's
/// Edit renderer gives a space the theme's foreground (`fe`, `Ae`), but its spaces show on
/// conhost in the colour of the glyph before them: the indentation after '+' in the marker's, a
/// space after `let`, `const`, `return` or a type in that word's
/// (highlighting-measurements.md, section 8), as a space after a coloured glyph of Ryuzi's does
/// even when drawn in the terminal's colours.
fn cells(row: &str, line: &Row, width: usize, highlighting: bool) -> Vec<(usize, usize, Style)> {
    let tail = match line.omitted {
        0 => String::new(),
        count => omitted(count),
    };
    let drawn = format!("{INDENT}{}{}{}{tail}", line.gutter, line.marker, line.code);
    if drawn != row {
        return Vec::new();
    }
    let mut styled: Vec<(usize, usize, Style)> = Vec::new();
    let mut push = |from: usize, to: usize, style: Style| {
        if from >= to {
            return;
        }
        match styled.last_mut() {
            Some((_, end, last)) if *end == from && *last == style => *end = to,
            _ => styled.push((from, to, style)),
        }
    };
    let gutter = INDENT.len() + line.gutter.len();
    push(INDENT.len(), gutter, line.gutter_style);
    push(gutter, gutter + 1, line.marker_style);
    let mut column = gutter + 1;
    let mut before = line.marker_style;
    for (offset, grapheme) in line.code.grapheme_indices(true) {
        if grapheme.contains(char::is_control) {
            continue;
        }
        let cells = grapheme.width();
        if cells == 0 {
            continue;
        }
        let word = line.words.iter().any(|range| range.contains(&offset));
        let mut style = if word {
            line.word_style
        } else {
            line.code_style
        };
        if let Some((_, fg)) = line
            .syntax
            .iter()
            .find(|(range, _)| range.contains(&offset))
        {
            style = style.fg(*fg);
        }
        if highlighting
            && grapheme == " "
            && style.bg == before.bg
            && style.add_modifier == before.add_modifier
        {
            style.fg = before.fg;
        }
        push(column, column + cells, style);
        before = style;
        column += cells;
    }
    push(column, column + tail.width(), line.omitted_style);
    column += tail.width();
    if let Some(padding) = line.padding {
        push(column, width.saturating_sub(MARGIN).max(column), padding);
    }
    styled
        .into_iter()
        .filter(|&(from, _, _)| from < width)
        .map(|(from, to, style)| (from, to.min(width), style))
        .filter(|&(_, _, style)| style != Style::new())
        .collect()
}

/// The line numbers of `hunk`'s lines as its rows show them: within a run of changes the removed
/// lines from the run's first old line, and the added lines from the same line on.
fn numbers(hunk: &Hunk) -> Vec<usize> {
    let lines = &hunk.lines;
    let mut numbers = Vec::with_capacity(lines.len());
    let mut number = hunk.old_start;
    let mut at = 0;
    while at < lines.len() {
        let first = number;
        while at < lines.len() && lines[at].kind == Kind::Removed {
            numbers.push(number);
            number += 1;
            at += 1;
        }
        if number != first {
            number = first;
            continue;
        }
        numbers.push(number);
        number += 1;
        at += 1;
    }
    numbers
}

/// The styles of one line's parts.
struct Styles {
    gutter: Style,
    marker: Style,
    code: Style,
    word: Style,
    omitted: Style,
    padding: Option<Style>,
}

/// How the Edit renderer writes colours (`ce`): palette indices for an ANSI theme, true colours
/// at that level, and otherwise the 256-colour palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Ansi,
    TrueColour,
    Palette256,
}

/// How `theme` is written at colour `level` (`ce`).
fn mode(theme: &Theme, level: Level) -> Mode {
    if theme.name.contains("ansi") {
        Mode::Ansi
    } else if level == Level::TrueColour {
        Mode::TrueColour
    } else {
        Mode::Palette256
    }
}

/// The Edit renderer's colours for a theme (`ae`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Table {
    add_line: Paint,
    add_word: Paint,
    add_decoration: Paint,
    delete_line: Paint,
    delete_word: Paint,
    delete_decoration: Paint,
    foreground: Paint,
    background: Paint,
}

const fn u(r: u8, g: u8, b: u8) -> Paint {
    Paint::Rgb(r, g, b)
}

/// The Edit renderer's colours of the theme `name` in `mode` (`ae`): every line on the
/// terminal's colours for an ANSI theme, Monokai Extended's for a dark one and GitHub's for any
/// other; the colour-blind themes take blue additions.
fn table(name: &str, mode: Mode) -> Table {
    const E: Paint = Paint::Default;
    let dark = name.contains("dark");
    let daltonized = name.contains("daltonized");
    let true_colour = mode == Mode::TrueColour;
    if name.contains("ansi") {
        return Table {
            add_line: E,
            add_word: E,
            add_decoration: Paint::Index(10),
            delete_line: E,
            delete_word: E,
            delete_decoration: Paint::Index(9),
            foreground: Paint::Index(if dark { 7 } else { 0 }),
            background: E,
        };
    }
    if dark {
        let pick = |rgb: Paint, index: u8| {
            if true_colour {
                rgb
            } else {
                Paint::Index(index)
            }
        };
        let (add_line, add_word, add_decoration) = if daltonized {
            (
                pick(u(0, 27, 41), 17),
                pick(u(0, 48, 71), 24),
                u(81, 160, 200),
            )
        } else {
            (pick(u(2, 40, 0), 22), pick(u(4, 71, 0), 28), u(80, 200, 80))
        };
        return Table {
            add_line,
            add_word,
            add_decoration,
            delete_line: u(61, 1, 0),
            delete_word: u(92, 2, 0),
            delete_decoration: u(220, 90, 90),
            foreground: u(248, 248, 242),
            background: E,
        };
    }
    let (add_line, add_word, add_decoration) = if daltonized {
        (u(219, 237, 255), u(179, 217, 255), u(36, 87, 138))
    } else {
        (u(220, 255, 220), u(178, 255, 178), u(36, 138, 61))
    };
    Table {
        add_line,
        add_word,
        add_decoration,
        delete_line: u(255, 220, 220),
        delete_word: u(255, 199, 199),
        delete_decoration: u(207, 34, 46),
        foreground: u(51, 51, 51),
        background: E,
    }
}

/// `table` with a custom theme's tokens over it (`De`): a dimmed diff takes the dimmed line
/// tokens where the theme sets them, and a token that names no colour keeps the table's.
fn overridden(table: Table, overrides: &Overrides, dimmed: bool) -> Table {
    let line = |dimmed_token: Token, token: Token, fallback: Paint| {
        let chosen = match dimmed_token {
            Token::Unset => token,
            _ if dimmed => dimmed_token,
            _ => token,
        };
        match chosen {
            Token::Colour(paint) => paint,
            _ => fallback,
        }
    };
    let word = |token: Token, fallback: Paint| match token {
        Token::Colour(paint) => paint,
        _ => fallback,
    };
    Table {
        add_line: line(overrides.added_dimmed, overrides.added, table.add_line),
        delete_line: line(
            overrides.removed_dimmed,
            overrides.removed,
            table.delete_line,
        ),
        add_word: word(overrides.added_word, table.add_word),
        delete_word: word(overrides.removed_word, table.delete_word),
        ..table
    }
}

/// A custom theme's `value` as the Edit renderer reads a colour (`H`): `rgb(r,g,b)` with at most
/// one space around each number, `#rrggbb`, `#rgb`, `ansi256(n)` and `ansi:<name>`.
pub(in crate::adapters::input::tui) fn token(value: &str) -> Token {
    fn number(text: &str) -> Option<u8> {
        (!text.is_empty() && text.len() <= 3 && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse().ok())
            .flatten()
    }
    fn space(text: &str) -> &str {
        let mut chars = text.chars();
        match chars.next() {
            Some(c) if javascript::space(c) => chars.as_str(),
            _ => text,
        }
    }
    fn trailing(text: &str) -> &str {
        let mut chars = text.chars();
        match chars.next_back() {
            Some(c) if javascript::space(c) => chars.as_str(),
            _ => text,
        }
    }
    let paint = (|| {
        if let Some(inner) = value.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').collect();
            let [r, g, b] = parts[..] else { return None };
            let (r, g, b) = (space(r), space(g), trailing(space(b)));
            return Some(u(number(r)?, number(g)?, number(b)?));
        }
        if let Some(hex) = value.strip_prefix('#') {
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let digit = |at: usize| u8::from_str_radix(&hex[at..at + 1], 16).ok();
            return match hex.len() {
                6 => {
                    let n = u32::from_str_radix(hex, 16).ok()?;
                    Some(u((n >> 16) as u8, (n >> 8) as u8, n as u8))
                }
                3 => Some(u(digit(0)? * 17, digit(1)? * 17, digit(2)? * 17)),
                _ => None,
            };
        }
        if let Some(inner) = value
            .strip_prefix("ansi256(")
            .and_then(|v| v.strip_suffix(')'))
        {
            return number(trailing(space(inner))).map(Paint::Index);
        }
        let name = value.strip_prefix("ansi:")?;
        let index = ANSI.iter().position(|known| *known == name)?;
        Some(Paint::Index(index as u8))
    })();
    paint.map_or(Token::Invalid, Token::Colour)
}

/// The sixteen ANSI colours by name, in their palette order.
const ANSI: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "blackBright",
    "redBright",
    "greenBright",
    "yellowBright",
    "blueBright",
    "magentaBright",
    "cyanBright",
    "whiteBright",
];

/// `paint` as a cell colour in `mode`: a true colour keeps its value only at true colours and
/// goes to the 256-colour palette otherwise, as the Edit renderer quantises it (`we`).
fn colour(paint: Paint, mode: Mode) -> Color {
    match paint {
        Paint::Default => Color::Reset,
        Paint::Index(index) => Color::Indexed(index),
        Paint::Rgb(r, g, b) if mode == Mode::TrueColour => Color::Rgb(r, g, b),
        Paint::Rgb(r, g, b) => Color::Indexed(quantised(r, g, b)),
    }
}

/// The 256-colour palette index of a true colour, as the Edit renderer picks it (`we`): the
/// nearer of the 6x6x6 cube's colour and the grey ramp's.
pub(in crate::adapters::input::tui) fn quantised(r: u8, g: u8, b: u8) -> u8 {
    const STEPS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let step = |x: i32| match x {
        ..48 => 0,
        48..115 => 1,
        115..155 => 2,
        155..195 => 3,
        195..235 => 4,
        _ => 5,
    };
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let (l, o, s) = (step(r), step(g), step(b));
    let cube = 16 + 36 * l + 6 * o + s;
    let round = |x: f64| (x + 0.5).floor() as i32;
    let grey = round(f64::from(r + g + b) / 3.0);
    if grey < 5 {
        return 16;
    }
    if grey > 244 && l == o && o == s {
        return cube as u8;
    }
    let at = round(f64::from(grey - 8) / 10.0).clamp(0, 23);
    let level = 8 + at * 10;
    let square = |x: i32| x * x;
    let to_cube = square(r - STEPS[l as usize])
        + square(g - STEPS[o as usize])
        + square(b - STEPS[s as usize]);
    let to_grey = square(r - level) + square(g - level) + square(b - level);
    if to_grey < to_cube {
        (232 + at) as u8
    } else {
        cube as u8
    }
}

/// The styles of a line of `kind` with highlighting on (`Q.buildRows`): the gutter and marker in
/// the marker's colour on the line's background, a context gutter dim unless the diff is, the
/// code in the theme's foreground, which shows as the terminal's own on the default background
/// (`ke`), a removed line's code dim in an ANSI theme (`je`), and a dimmed diff dim throughout.
/// A cut line's marker takes the theme's foreground and background on every line (`D(c)`).
fn highlighted(kind: Kind, theme: &Theme, level: Level, dimmed: bool) -> Styles {
    let mode = mode(theme, level);
    let table = overridden(table(theme.name, mode), &theme.overrides, dimmed);
    let (line, word, decoration) = match kind {
        Kind::Added => (table.add_line, table.add_word, table.add_decoration),
        Kind::Removed => (
            table.delete_line,
            table.delete_word,
            table.delete_decoration,
        ),
        Kind::Context => (table.background, table.background, table.foreground),
    };
    let shown = |fg: Paint, bg: Paint| {
        let fg = if bg == Paint::Default && mode != Mode::Ansi && fg == table.foreground {
            Paint::Default
        } else {
            fg
        };
        let style = Style::new().fg(colour(fg, mode)).bg(colour(bg, mode));
        if dimmed {
            style.add_modifier(Modifier::DIM)
        } else {
            style
        }
    };
    let dim = |style: Style, on: bool| {
        if on {
            style.add_modifier(Modifier::DIM)
        } else {
            style
        }
    };
    let ansi_removal = mode == Mode::Ansi && kind == Kind::Removed;
    Styles {
        gutter: dim(shown(decoration, line), kind == Kind::Context),
        marker: shown(decoration, line),
        code: dim(shown(table.foreground, line), ansi_removal),
        word: dim(shown(table.foreground, word), ansi_removal),
        omitted: dim(shown(table.foreground, table.background), ansi_removal),
        padding: (kind != Kind::Context).then(|| dim(shown(table.foreground, line), ansi_removal)),
    }
}

/// The styles of a line of `kind` with highlighting off (`Se`): a context line's gutter and
/// marker in the inactive colour and its code in the terminal's; a changed line's text in the
/// theme's text colour on its diff token. A dimmed diff takes the dimmed tokens and the inactive
/// colour. Below true colours the colours go to the 256-colour palette; at no colour level there
/// are none. A cut line's marker is dim.
fn plain(kind: Kind, theme: &Theme, level: Level, dimmed: bool) -> Styles {
    let plain = &theme.plain;
    let shown = |style: Style| match level {
        Level::None => Style::new(),
        Level::Palette256 => Style {
            fg: style.fg.map(theme::palette_256),
            bg: style.bg.map(theme::palette_256),
            ..style
        },
        Level::TrueColour => style,
    };
    let text = if dimmed {
        plain.inactive
    } else {
        Style::new().fg(plain.text)
    };
    let omitted = shown(Style::new().add_modifier(Modifier::DIM));
    let (line, word) = match (kind, dimmed) {
        (Kind::Context, _) => {
            let code = if dimmed { plain.inactive } else { Style::new() };
            return Styles {
                gutter: shown(plain.inactive),
                marker: shown(plain.inactive),
                code: shown(code),
                word: shown(code),
                omitted,
                padding: None,
            };
        }
        (Kind::Added, false) => (plain.added, plain.added_word),
        (Kind::Added, true) => (plain.added_dimmed, plain.added_word),
        (Kind::Removed, false) => (plain.removed, plain.removed_word),
        (Kind::Removed, true) => (plain.removed_dimmed, plain.removed_word),
    };
    Styles {
        gutter: shown(text.bg(line)),
        marker: shown(text.bg(line)),
        code: shown(text.bg(line)),
        word: shown(text.bg(word)),
        omitted,
        padding: Some(shown(text.bg(line))),
    }
}

/// The byte ranges of each line's changed words: removed and added lines paired in order within
/// each run of changes (`ve`), compared word by word with highlighting on (`Ne`, aligned to
/// graphemes by `qe`) and with it off (`Xe`).
fn changed_words(hunk: &Hunk, highlighting: bool) -> Vec<Vec<Range<usize>>> {
    let lines = &hunk.lines;
    let mut words = vec![Vec::new(); lines.len()];
    for (removed, added) in pairs(lines.iter().map(|line| line.kind)) {
        let (old, new) = (cut(&lines[removed].text).0, cut(&lines[added].text).0);
        let (old_words, new_words) = if highlighting {
            let (old_words, new_words) = words_highlighted(old, new);
            (graphemes(old, old_words), graphemes(new, new_words))
        } else {
            words_plain(old, new)
        };
        words[removed] = old_words;
        words[added] = new_words;
    }
    words
}

/// The removed and added lines compared word by word (`ve`): in each run of removals followed by
/// additions, the first removal with the first addition and so on, as far as both go.
fn pairs(kinds: impl Iterator<Item = Kind>) -> Vec<(usize, usize)> {
    let kinds: Vec<Kind> = kinds.collect();
    let mut pairs = Vec::new();
    let mut at = 0;
    while at < kinds.len() {
        if kinds[at] != Kind::Removed {
            at += 1;
            continue;
        }
        let removals = at;
        let mut end = at;
        while end < kinds.len() && kinds[end] == Kind::Removed {
            end += 1;
        }
        let additions = end;
        let mut last = end;
        while last < kinds.len() && kinds[last] == Kind::Added {
            last += 1;
        }
        let (removed, added) = (end - removals, last - additions);
        if removed > 0 && added > 0 {
            pairs.extend((0..removed.min(added)).map(|d| (removals + d, additions + d)));
            at = last;
        } else {
            at = end;
        }
    }
    pairs
}

/// The share of changed text above which no changed word is marked (`te` and `Je`).
const THRESHOLD: f64 = 0.4;

/// The tokens in the unmatched middle of two lines from which the share is first estimated
/// without a comparison (`Oe`).
const EARLY: usize = 32;

/// The changed ranges of `old` and `new` with highlighting on (`Ne`): their tokens ([`tokens`])
/// compared; none when the changed share of both lines' length exceeds [`THRESHOLD`], estimated
/// first from the tokens' counts when their unmatched middle holds at least [`EARLY`] tokens.
fn words_highlighted(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (t, i) = (tokens(old), tokens(new));
    let total = utf16(old) + utf16(new);
    let mut prefix = 0;
    while prefix < t.len() && prefix < i.len() && t[prefix] == i[prefix] {
        prefix += 1;
    }
    let (mut s, mut c) = (t.len(), i.len());
    while s > prefix && c > prefix && t[s - 1] == i[c - 1] {
        s -= 1;
        c -= 1;
    }
    if s + c - 2 * prefix >= EARLY {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        let mut changed: i64 = 0;
        for token in &t[prefix..s] {
            match counts.iter_mut().find(|(known, _)| known == token) {
                Some((_, count)) => *count += 1,
                None => counts.push((token, 1)),
            }
            changed += utf16(token) as i64;
        }
        for token in &i[prefix..c] {
            match counts
                .iter_mut()
                .find(|(known, count)| known == token && *count > 0)
            {
                Some((_, count)) => {
                    *count -= 1;
                    changed -= utf16(token) as i64;
                }
                None => changed += utf16(token) as i64,
            }
        }
        if changed as f64 / total as f64 > THRESHOLD {
            return (Vec::new(), Vec::new());
        }
    }
    marked(&diff(&t, &i), total)
}

/// The changed ranges of `old` and `new` with highlighting off (`Xe`): their words ([`words`])
/// compared; none above [`THRESHOLD`].
fn words_plain(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let total = utf16(old) + utf16(new);
    marked(&diff(&words(old), &words(new)), total)
}

/// The byte ranges of the removed and of the added runs of `changes`; none when their share of
/// `total` UTF-16 units exceeds [`THRESHOLD`].
fn marked(changes: &[Change<'_>], total: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (mut old_at, mut new_at, mut changed) = (0, 0, 0);
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    for change in changes {
        let bytes: usize = change.tokens.iter().map(|token| token.len()).sum();
        let units: usize = change.tokens.iter().map(|token| utf16(token)).sum();
        match change.side {
            Side::Removed => {
                changed += units;
                removed.push(old_at..old_at + bytes);
                old_at += bytes;
            }
            Side::Added => {
                changed += units;
                added.push(new_at..new_at + bytes);
                new_at += bytes;
            }
            Side::Both => {
                old_at += bytes;
                new_at += bytes;
            }
        }
    }
    if total > 0 && changed as f64 / total as f64 > THRESHOLD {
        return (Vec::new(), Vec::new());
    }
    (removed, added)
}

fn utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The tokens a line is compared in with highlighting on (`re`): runs of letters, numbers and
/// underscores, runs of white space, and every other character alone. A character outside the
/// Basic Multilingual Plane is always alone, as JavaScript sees its two halves.
fn tokens(text: &str) -> Vec<&str> {
    static WORD: OnceLock<Regex> = OnceLock::new();
    let word = WORD.get_or_init(|| Regex::new(r"^[\p{L}\p{N}_]$").unwrap());
    let class = |c: char| {
        if (c as u32) > 0xffff {
            0
        } else if word.is_match(c.encode_utf8(&mut [0; 4])) {
            1
        } else if javascript::space(c) {
            2
        } else {
            0
        }
    };
    classed(text, class)
}

/// The words a line is compared in with highlighting off (`nn`): runs of Latin letters, digits,
/// underscores and soft hyphens, runs of spaces other than line ends, a carriage return with its
/// line feed, and every other character alone.
fn words(text: &str) -> Vec<&str> {
    let class = |c: char| {
        let e = c as u32;
        let r = e | 32;
        let word = if e < 192 {
            (97..=122).contains(&r) || (48..=57).contains(&e) || e == 95 || e == 173
        } else if e < 768 {
            r != 247 && e != 711 && !(728..=733).contains(&e)
        } else {
            e <= 0xffff && e >> 8 == 30
        };
        if word {
            1
        } else if e != 10 && e != 13 && javascript::space(c) {
            2
        } else {
            0
        }
    };
    let mut out: Vec<&str> = Vec::new();
    let mut at = 0;
    for token in classed(text, class) {
        let end = at + token.len();
        match out.last_mut() {
            Some(last) if *last == "\r" && token == "\n" => *last = &text[at - 1..end],
            _ => out.push(token),
        }
        at = end;
    }
    out
}

/// `text` cut into runs of characters of the same nonzero `class`, every character of class zero
/// alone.
fn classed(text: &str, class: impl Fn(char) -> u8) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut current = None;
    for (at, c) in text.char_indices() {
        let kind = class(c);
        match current {
            Some(previous) if previous == kind && kind != 0 => {}
            Some(_) => {
                out.push(&text[start..at]);
                start = at;
            }
            None => {}
        }
        current = Some(kind);
    }
    if current.is_some() {
        out.push(&text[start..]);
    }
    out
}

/// `ranges` of `text` widened to whole graphemes, and merged where they meet or overlap (`qe`).
fn graphemes(text: &str, ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let bounds: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    let mut out: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        let (start, end) = (range.start.min(text.len()), range.end.min(text.len()));
        let start = bounds
            .iter()
            .rev()
            .find(|&&b| b <= start)
            .copied()
            .unwrap_or(0);
        let end = bounds
            .iter()
            .find(|&&b| b >= end)
            .copied()
            .unwrap_or(text.len())
            .max(start);
        match out.last_mut() {
            Some(last) if start <= last.end => last.end = last.end.max(end),
            _ => out.push(start..end),
        }
    }
    out
}

/// Which side of a comparison a run of tokens is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Removed,
    Added,
    Both,
}

/// A run of tokens only `old` has, only `new` has, or both share.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change<'a> {
    side: Side,
    tokens: Vec<&'a str>,
}

/// `old` and `new` compared token by token (chunk-14p9axn1.js, `RPd` and `V`): in each gap
/// between shared runs, the removed tokens, then the added ones, then the shared run.
fn diff<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<Change<'a>> {
    let mut changes = Vec::new();
    let (mut o, mut s) = (0, 0);
    for (old_end, new_end, length) in matches(old, new) {
        let (g, h) = (old_end - length, new_end - length);
        if g > o {
            changes.push(Change {
                side: Side::Removed,
                tokens: old[o..g].to_vec(),
            });
        }
        if h > s {
            changes.push(Change {
                side: Side::Added,
                tokens: new[s..h].to_vec(),
            });
        }
        if length > 0 {
            changes.push(Change {
                side: Side::Both,
                tokens: new[h..new_end].to_vec(),
            });
        }
        o = old_end;
        s = new_end;
    }
    changes
}

/// The shared runs of `a` and `b` as (end in `a`, end in `b`, length), by the comparator's
/// forward Myers search (chunk-14p9axn1.js, `v` and `j`): round by round, each diagonal reached
/// from an insertion where that reaches at least as far as a deletion, then back along the
/// choices made.
pub(in crate::adapters::input::tui) fn matches<T: PartialEq>(
    a: &[T],
    b: &[T],
) -> Vec<(usize, usize, usize)> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let snake = |x: isize, y: isize| -> isize {
        let mut k = 0;
        while x + k < n && y + k < m && a[(x + k) as usize] == b[(y + k) as usize] {
            k += 1;
        }
        k
    };
    let mut reach: Vec<isize> = vec![0; 8];
    let (mut first, mut limit) = (0usize, usize::MAX);
    // Per round: its first slot and, from it, whether each slot came by an insertion.
    let mut choices: Vec<(usize, Vec<bool>)> = Vec::new();
    let mut round = 0usize;
    loop {
        let top = round.min(limit);
        let start = first;
        let mut row = vec![false; (top + 1).saturating_sub(start)];
        let mut previous = if start > 0 { reach[start - 1] } else { -1 };
        let mut done = false;
        let mut slot = start;
        while slot <= top {
            let here = reach[slot];
            let mut x = previous + 1;
            if previous < here {
                x = here;
                row[slot - start] = true;
            }
            previous = here;
            let k = round as isize - 2 * slot as isize;
            x += snake(x, x + k);
            let (old_done, new_done) = (x == n, x + k == m);
            if old_done && new_done {
                done = true;
                break;
            }
            reach[slot] = x;
            if new_done {
                first = slot + 1;
            } else if old_done {
                limit = slot;
                break;
            }
            slot += 1;
        }
        choices.push((start, row));
        if done {
            break;
        }
        if top + 3 > reach.len() {
            reach.resize(2 * reach.len(), 0);
        }
        reach[top + 1] = -1;
        round += 1;
    }
    let mut slot = (round as isize + n - m) / 2;
    let mut inserted = vec![false; round + 1];
    for p in (1..=round).rev() {
        let (start, row) = &choices[p];
        let bit = row
            .get((slot - *start as isize) as usize)
            .copied()
            .unwrap_or(false);
        inserted[p] = bit;
        slot -= 1 - isize::from(bit);
    }
    let (mut x, mut y) = (0isize, 0isize);
    let mut out = Vec::new();
    for (p, &bit) in inserted.iter().enumerate() {
        if p > 0 {
            y += isize::from(bit);
            x += 1 - isize::from(bit);
        }
        let run = snake(x, y);
        x += run;
        y += run;
        if run > 0 || p == round {
            out.push((x as usize, y as usize, run as usize));
        }
    }
    out
}

#[cfg(test)]
mod tests;
