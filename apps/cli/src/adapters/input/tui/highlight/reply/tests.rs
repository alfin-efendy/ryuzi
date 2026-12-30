//! A reply's code block in the reference's reply colours (R4): the language Markdown `Pt` and
//! Reply `H` and `b` choose, the dim label, Reply `h` and `f`, `d`, `m`, `r` and `S`, and the
//! cells the styles leave, against case (f) of
//! fixtures/terminal/custom-themes-and-highlighting-120x40.json.

use ratatui::style::{Color, Modifier, Style};

use super::*;

/// The blocks of case (f) (`codeHighlighting.blocks`) used here.
const RUST: &str = "use std::fmt;\n// greet the user\nfn greet(name: &str) -> String {\n    let n: u32 = 42;\n    format!(\"Hello, {}! {}\", name, n)\n}";
const JAVASCRIPT: &str = "const fs = require(\"fs\");\n// greet the user\nfunction greet(name) {\n  let n = 42;\n  return `Hello, ${name}!` + n;\n}";
const PYTHON: &str = "import os\n# greet the user\ndef greet(name: str) -> str:\n    n = 42\n    return f\"Hello, {name}!\" + str(n)";
const BASH: &str = "#!/bin/bash\n# greet the user\nNAME=\"world\"\nif [ -n \"$NAME\" ]; then\n  echo \"Hello, $NAME\" | grep -c Hello\nfi";
const YAML: &str =
    "# settings\nname: demo\nversion: 3\nenabled: true\nitems:\n  - \"one\"\n  - two";
const TOML: &str =
    "# settings\n[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = 2021\nenabled = true";
const HTML: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n  <body class=\"main\">\n    <!-- greet -->\n    <p id=\"x\">Hello</p>\n  </body>\n</html>";
const GO: &str = "package main\n\nimport \"fmt\"\n\n// greet the user\nfunc main() {\n\tn := 42\n\tfmt.Println(\"Hello\", n)\n}";

const ON: Level = Level::TrueColour;

fn fg(index: u8) -> Option<Style> {
    Some(Style::new().fg(Color::Indexed(index)))
}

fn text(block: &Block) -> Vec<String> {
    block
        .rows
        .iter()
        .map(|row| row.iter().map(|(c, _)| c).collect())
        .collect()
}

fn unstyled(block: &Block) -> bool {
    block
        .rows
        .iter()
        .flatten()
        .all(|(_, style)| style.is_none())
}

/// The style of the cell at `column` of `line`, counted in characters of the block's text.
fn at(block: &Block, line: usize, column: usize) -> (char, Option<Style>) {
    block.rows[line][column]
}

/// AC1: Markdown `Pt` asks Reply `H` about the whole info string, then about its leading run of
/// `[\w.+#-]`, else takes `plaintext`. A whole info string that names no grammar is drawn dim on
/// its own row, also when its leading run chooses one; `plaintext` (an unknown label, `text`, an
/// indented block) is given back unchanged without the engine (Message `mr`).
#[test]
fn the_whole_label_then_its_leading_run_chooses_the_grammar() {
    let dark = Some("dark");
    let whole = reply_block(Fence(0), RUST, "rust", dark, ON);
    assert_eq!(whole.label, None);
    assert_eq!(whole.fence, Fence(0));
    assert_eq!(text(&whole), RUST.split('\n').collect::<Vec<_>>());
    assert_eq!(at(&whole, 0, 0), ('u', fg(12)));
    assert!(whole.spent > 0, "{whole:?}");
    assert_eq!(reply_block(Fence(0), RUST, "RS", dark, ON).label, None);

    for label in ["rust,ignore", "rust extra", "rs{.numberLines}"] {
        let block = reply_block(Fence(3), RUST, label, dark, ON);
        assert_eq!(block.label.as_deref(), Some(label), "{label}");
        assert_eq!(block.fence, Fence(3));
        assert_eq!(block.rows, whole.rows, "{label}");
    }

    let calls = engine_calls();
    for label in ["nosuchlang", "nosuch rust", "+rust"] {
        let block = reply_block(Fence(1), RUST, label, dark, ON);
        assert_eq!(block.label.as_deref(), Some(label), "{label}");
        assert_eq!(text(&block), text(&whole), "{label}");
        assert!(unstyled(&block), "{label}");
        assert_eq!(block.spent, 0, "{label}");
    }
    for label in ["text", "txt", "plaintext", ""] {
        let block = reply_block(Fence(2), RUST, label, dark, ON);
        assert_eq!(block.label, None, "{label:?}");
        assert!(unstyled(&block), "{label:?}");
    }
    assert_eq!(engine_calls(), calls);
}

/// AC1 and AC4: with highlighting off (no highlighter, Message `bf`) every info string is drawn
/// dim before the code, the code is plain and nothing reaches the engine; at colour level zero
/// Reply `b` gives the text back plain and only a label no grammar answers to is drawn.
#[test]
fn highlighting_off_and_colour_level_zero_reach_no_engine() {
    let calls = engine_calls();
    for (label, shown) in [
        ("rust", Some("rust")),
        ("go extra", Some("go extra")),
        ("nosuchlang", Some("nosuchlang")),
        ("", None),
    ] {
        let block = reply_block(Fence(0), RUST, label, None, ON);
        assert_eq!(block.label.as_deref(), shown, "{label:?}");
        assert!(unstyled(&block), "{label:?}");
        assert_eq!(text(&block), RUST.split('\n').collect::<Vec<_>>());
        assert_eq!(block.spent, 0);
    }
    for (label, shown) in [
        ("rust", None),
        ("rust extra", Some("rust extra")),
        ("nosuch", Some("nosuch")),
    ] {
        let block = reply_block(Fence(0), RUST, label, Some("dark"), Level::None);
        assert_eq!(block.label.as_deref(), shown, "{label:?}");
        assert!(unstyled(&block), "{label:?}");
    }
    assert_eq!(engine_calls(), calls);
}

/// AC2: Reply `h` scope by scope, and `f` under a light theme, `blue` for every `blueBright`.
#[test]
fn the_sixteen_colour_map_and_its_light_form() {
    let expected: [(&str, Paint, Paint); 36] = [
        ("keyword", BLUE_BRIGHT, BLUE),
        ("built_in", CYAN, CYAN),
        ("type", CYAN_DIM, CYAN_DIM),
        ("literal", BLUE_BRIGHT, BLUE),
        ("number", GREEN, GREEN),
        ("regexp", RED, RED),
        ("string", RED, RED),
        ("subst", R, R),
        ("symbol", R, R),
        ("class", BLUE_BRIGHT, BLUE),
        ("function", YELLOW, YELLOW),
        ("title", R, R),
        ("title.function", YELLOW, YELLOW),
        ("title.class", BLUE_BRIGHT, BLUE),
        ("params", R, R),
        ("comment", GREEN, GREEN),
        ("doctag", GREEN, GREEN),
        ("meta", GREY, GREY),
        ("meta-keyword", R, R),
        ("meta-string", R, R),
        ("meta.keyword", R, R),
        ("meta.string", R, R),
        ("section", R, R),
        ("tag", GREY, GREY),
        ("name", BLUE_BRIGHT, BLUE),
        ("attr", CYAN, CYAN),
        ("attribute", R, R),
        ("variable", R, R),
        ("bullet", R, R),
        ("code", R, R),
        ("emphasis", ITALIC, ITALIC),
        ("strong", BOLD, BOLD),
        ("link", UNDERLINE, UNDERLINE),
        ("quote", R, R),
        ("addition", GREEN, GREEN),
        ("deletion", RED, RED),
    ];
    for (scope, dark, light) in expected {
        assert_eq!(paint(scope, false), Some(dark), "{scope}");
        assert_eq!(paint(scope, true), Some(light), "{scope}");
    }
    let rust = |theme| reply_block(Fence(0), RUST, "rust", Some(theme), ON);
    // Rust row 8 of each variant: `use` at fg=12 in dark, fg=4 in light.
    for (theme, colour) in [
        ("dark", 12),
        ("dark-ansi", 12),
        ("dark-daltonized", 12),
        ("light", 4),
        ("light-ansi", 4),
        ("light-daltonized", 4),
    ] {
        let block = rust(theme);
        for column in 0..3 {
            assert_eq!(at(&block, 0, column).1, fg(colour), "{theme}");
        }
    }
}

/// AC2: Reply `d` drops a leading `hljs-` and then the last dotted part until the map has the
/// scope; a scope it never finds takes no style.
#[test]
fn a_scope_falls_back_by_its_dotted_parts() {
    for (scope, value) in [
        ("title.function.invoke", Some(YELLOW)),
        ("title.class.inherited", Some(BLUE_BRIGHT)),
        ("meta.prompt", Some(GREY)),
        ("meta.keyword.x", Some(R)),
        ("variable.language", Some(R)),
        ("variable.constant", Some(R)),
        ("hljs-keyword", Some(BLUE_BRIGHT)),
        ("hljs-title.function_", Some(R)),
        ("punctuation", None),
        ("operator", None),
        ("property", None),
        ("language:xml", None),
        ("keywords", None),
        ("", None),
    ] {
        assert_eq!(paint(scope, false), value, "{scope}");
    }
}

fn node(scope: &str, children: Vec<Child>) -> Child {
    Child::Node(Node {
        scope: (!scope.is_empty()).then(|| scope.to_owned()),
        children,
    })
}

fn leaf(text: &str) -> Child {
    Child::Text(text.to_owned())
}

/// The cells `children` leave under the dark map, as Reply `b` writes a tree's root.
fn drawn(children: Vec<Child>) -> Vec<Row> {
    let pieces: Vec<Piece> = children
        .iter()
        .flat_map(|child| written(child, false))
        .collect();
    cells(&pieces)
}

fn styles(rows: &[Row]) -> Vec<Vec<Option<Style>>> {
    rows.iter()
        .map(|row| row.iter().map(|(_, style)| *style).collect())
        .collect()
}

/// AC2 and AC3: what the styles leave in the cells: `type` dim cyan, `emphasis`, `strong` and
/// `link` as attributes; a colour inside a colour gives way to the outer one after it; a reset
/// inside a colour ends it for the rest of that line, and the line end opens it again; unscoped
/// text and an empty node take nothing.
#[test]
fn styles_reach_the_cells_with_chalks_closes_and_resets() {
    let cyan_dim = Some(
        Style::new()
            .fg(Color::Indexed(6))
            .add_modifier(Modifier::DIM),
    );
    assert_eq!(
        styles(&drawn(vec![node("type", vec![leaf("u3")])])),
        [vec![cyan_dim; 2]]
    );
    for (scope, modifier) in [
        ("emphasis", Modifier::ITALIC),
        ("strong", Modifier::BOLD),
        ("link", Modifier::UNDERLINED),
    ] {
        let style = Some(Style::new().add_modifier(modifier));
        assert_eq!(
            styles(&drawn(vec![node(scope, vec![leaf("a")])])),
            [vec![style]]
        );
    }
    let red = fg(1);
    let blue = fg(12);
    assert_eq!(
        styles(&drawn(vec![node(
            "string",
            vec![leaf("a"), node("keyword", vec![leaf("b")]), leaf("c")]
        )])),
        [vec![red, blue, red]]
    );
    assert_eq!(
        styles(&drawn(vec![
            leaf("x "),
            node(
                "string",
                vec![leaf("a"), node("subst", vec![leaf("b")]), leaf("c\nd")]
            ),
            leaf(" y"),
        ])),
        [vec![None, None, red, None, None], vec![red, None, None]]
    );
    // A reset inside a reset inside a colour, as `r` writes it around text with a reset.
    assert_eq!(
        styles(&drawn(vec![node(
            "string",
            vec![
                node("subst", vec![node("variable", vec![leaf("v")]), leaf("w")]),
                leaf("z")
            ]
        )])),
        [vec![None, None, None]]
    );
    let bold = Style::new().add_modifier(Modifier::BOLD);
    assert_eq!(
        styles(&drawn(vec![node(
            "strong",
            vec![leaf("a"), node("type", vec![leaf("b")]), leaf("c")]
        )])),
        [vec![
            Some(bold),
            Some(bold.fg(Color::Indexed(6)).add_modifier(Modifier::DIM)),
            Some(bold),
        ]]
    );
    assert_eq!(
        styles(&drawn(vec![
            node("keyword", vec![]),
            leaf("a"),
            node("punctuation", vec![leaf("b")])
        ])),
        [vec![None, None]]
    );
    assert_eq!(
        styles(&drawn(vec![node(
            "meta",
            vec![leaf("#!"), node("keyword", vec![leaf("x")]), leaf(" ")]
        )])),
        [vec![fg(8), fg(8), fg(12), fg(8)]]
    );
}

/// Reply `r` wraps an already reset span once, preserving the resets inside it.
#[test]
fn nested_resets_keep_one_pair_per_scope_and_line() {
    let mut span = leaf("a\nb");
    for depth in 1..=12 {
        span = node("subst", vec![span]);
        let pieces = written(&span, false);
        let resets = pieces.iter().filter(|p| **p == Piece::Sgr(0)).count();
        assert_eq!(resets, 4 * depth, "depth {depth}");
        assert_eq!(cells(&pieces), [vec![('a', None)], vec![('b', None)]]);
    }
}

/// AC3, section 8 of research/highlighting-measurements.md: the six cells after a reset nested in
/// a string keep the terminal's default colour, under both maps (JavaScript row 29 columns 26
/// and 27, Python row 30 columns 28 and 29, Bash row 28 column 16 and row 29 column 22; the
/// reply starts at column 2).
#[test]
fn text_after_a_nested_reset_keeps_the_default_colour() {
    for theme in ["dark", "light"] {
        let javascript = reply_block(Fence(0), JAVASCRIPT, "javascript", Some(theme), ON);
        assert_eq!(at(&javascript, 4, 9), ('`', fg(1)), "{theme}");
        assert_eq!(at(&javascript, 4, 17), ('$', None), "{theme}");
        assert_eq!(at(&javascript, 4, 24), ('!', None), "{theme}");
        assert_eq!(at(&javascript, 4, 25), ('`', None), "{theme}");
        let python = reply_block(Fence(0), PYTHON, "python", Some(theme), ON);
        assert_eq!(at(&python, 4, 11), ('f', fg(1)), "{theme}");
        assert_eq!(at(&python, 4, 26), ('!', None), "{theme}");
        assert_eq!(at(&python, 4, 27), ('"', None), "{theme}");
        let bash = reply_block(Fence(0), BASH, "bash", Some(theme), ON);
        assert_eq!(at(&bash, 3, 8), ('"', fg(1)), "{theme}");
        assert_eq!(at(&bash, 3, 9), ('$', None), "{theme}");
        assert_eq!(at(&bash, 3, 14), ('"', None), "{theme}");
        assert_eq!(at(&bash, 4, 20), ('"', None), "{theme}");
    }
}

/// AC3: a space between tokens takes no style of its own: those the recording shows in the
/// colour of the glyph before them (section 8: JavaScript, Bash, YAML, TOML and Go) are drawn
/// in the default colour, as the space after YAML `version:` is recorded; a space inside an
/// HTML tag takes the tag's grey, and the one inside `<!DOCTYPE html>` its `meta` grey, as
/// recorded.
#[test]
fn spaces_between_tokens_take_their_enclosing_style() {
    for theme in ["dark", "light"] {
        let space = |code: &str, label: &str, line: usize, column: usize| {
            let block = reply_block(Fence(0), code, label, Some(theme), ON);
            let (c, style) = at(&block, line, column);
            assert_eq!(c, ' ', "{label} {line} {column}");
            style
        };
        for (code, label, line, column) in [
            (JAVASCRIPT, "javascript", 2, 8),
            (JAVASCRIPT, "javascript", 4, 8),
            (BASH, "bash", 4, 6),
            (YAML, "yaml", 1, 5),
            (YAML, "yaml", 2, 8),
            (YAML, "yaml", 3, 8),
            (TOML, "toml", 4, 7),
            (GO, "go", 0, 7),
            (RUST, "rust", 0, 3),
        ] {
            assert_eq!(
                space(code, label, line, column),
                None,
                "{theme} {label} {line} {column}"
            );
        }
        // `func main`: the space is in Go's `function` node, yellow.
        assert_eq!(space(GO, "go", 5, 4), fg(3), "{theme}");
        for (line, column) in [(0, 9), (1, 5), (2, 7), (4, 6)] {
            assert_eq!(
                space(HTML, "html", line, column),
                fg(8),
                "{theme} html {line} {column}"
            );
        }
    }
}

/// Reply `S` (chunk-598skg2w.js `dAs`): leaves whose boundaries split no grapheme stay; when one
/// may split a grapheme, each grapheme goes to the leaf it starts in and the leaves it covers
/// are left empty.
#[test]
fn leaves_line_up_with_graphemes() {
    let tree = |leaves: Vec<Child>| Node {
        scope: None,
        children: leaves,
    };
    let texts = |node: &Node| -> Vec<String> {
        node.leaves()
            .into_iter()
            .map(|(text, _)| text.to_owned())
            .collect()
    };
    let mut ascii = tree(vec![
        leaf("ab"),
        node("keyword", vec![leaf("c")]),
        leaf("\r\n"),
    ]);
    realign(&mut ascii);
    assert_eq!(texts(&ascii), ["ab", "c", "\r\n"]);
    // `e` and a combining acute accent split between two leaves: the accent joins the `e`.
    let mut accent = tree(vec![
        leaf("e"),
        node("string", vec![leaf("\u{301}x")]),
        leaf("y"),
    ]);
    realign(&mut accent);
    assert_eq!(texts(&accent), ["e\u{301}", "x", "y"]);
    // A family emoji split over three leaves goes whole to the first.
    let mut family = tree(vec![
        leaf("\u{1f468}"),
        leaf("\u{200d}"),
        leaf("\u{1f469}"),
        leaf("z"),
    ]);
    realign(&mut family);
    assert_eq!(texts(&family), ["\u{1f468}\u{200d}\u{1f469}", "", "", "z"]);
    // A CR and its LF split: the CR LF is one grapheme.
    let mut line_end = tree(vec![leaf("a\r"), leaf("\nb")]);
    realign(&mut line_end);
    assert_eq!(texts(&line_end), ["a\r\n", "b"]);
    // Two wide characters meet without a joiner: nothing moves.
    let mut wide = tree(vec![leaf("漢"), leaf("字")]);
    realign(&mut wide);
    assert_eq!(texts(&wide), ["漢", "字"]);
}

/// A block drawn again with the same grammar and text does not go to the engine again; each new
/// text, as a block that streams in, does once; the theme and the fence change nothing.
#[test]
fn a_block_goes_to_the_engine_once_for_each_grammar_and_text() {
    let calls = engine_calls();
    let first = reply_block(Fence(0), RUST, "rust", Some("dark"), ON);
    assert_eq!(engine_calls(), calls + 1);
    assert_eq!(reply_block(Fence(0), RUST, "rust", Some("dark"), ON), first);
    assert_eq!(
        reply_block(Fence(4), RUST, "rs", Some("light"), ON).spent,
        first.spent
    );
    assert_eq!(engine_calls(), calls + 1);
    let lines: Vec<&str> = RUST.split('\n').collect();
    for end in 1..=lines.len() {
        reply_block(Fence(0), &lines[..end].join("\n"), "rust", Some("dark"), ON);
    }
    // The last of these is the whole block, already kept.
    assert_eq!(engine_calls(), calls + lines.len());
}

/// A Rust block of exactly `units` UTF-16 units whose comments nest past 32 deep in its first
/// line: its scope tree runs out of its allowance (Registry `I`), so the block is drawn plain and
/// charged the whole allowance, 4,096 and 24 for each unit (Registry `V`). Its lines stay within
/// 256 units, which Registry `dPa` charges nothing.
fn too_deep(units: usize) -> String {
    let line = format!("{}\n", "/*".repeat(100));
    let mut text = line.repeat(units / line.len());
    while text.len() < units {
        text.push(if text.ends_with('x') { '\n' } else { 'x' });
    }
    text
}

/// The dim row Message `mr` writes before the first block a spent allowance leaves plain.
fn notice_row() -> Row {
    NOTICE
        .chars()
        .map(|c| (c, Some(Style::new().add_modifier(Modifier::DIM))))
        .collect()
}

/// A highlighter that colours every character and charges `spent`, and counts its calls.
fn charging(
    spent: usize,
    calls: &mut usize,
) -> impl FnOnce(Fence, &str, &str, Option<&str>, Level) -> Block + '_ {
    move |fence, text, _, _, _| {
        *calls += 1;
        Block {
            fence,
            label: None,
            rows: text
                .split('\n')
                .map(|line| line.chars().map(|c| (c, fg(12))).collect())
                .collect(),
            spent,
        }
    }
}

/// The rows of `text` with no style.
fn plain_rows(text: &str) -> Vec<Row> {
    text.split('\n')
        .map(|line| line.chars().map(|c| (c, None)).collect())
        .collect()
}

/// Message `mr` starts each message with Registry `$Sc`, 4,096 + 50,000 × 24 units of work, the
/// allowance of the longest text a grammar takes. A block charged all of it leaves none: the next
/// labelled block is drawn plain after the dim notice, its label first when it has one, and later
/// blocks plain without it. A block one unit shorter leaves 24 units, and the next block is still
/// highlighted.
#[test]
fn a_message_spends_its_allowance_block_by_block() {
    assert_eq!(MESSAGE_WORK, 1_204_096);
    let dark = Some("dark");
    let mut message = Message::new(false);
    let first = message.block(Fence(0), &too_deep(50_000), "rust", dark, ON);
    assert_eq!(first.spent, 4_096 + 50_000 * 24);
    assert!(unstyled(&first));
    let next = message.block(Fence(1), RUST, "rust,ignore", dark, ON);
    assert_eq!(next.label.as_deref(), Some("rust,ignore"));
    let mut expected = vec![notice_row()];
    expected.extend(plain_rows(RUST));
    assert_eq!(next.rows, expected);
    assert_eq!(next.spent, 0);
    let later = message.block(Fence(2), GO, "go", dark, ON);
    assert_eq!(later.rows, plain_rows(GO));

    let mut message = Message::new(false);
    let first = message.block(Fence(0), &too_deep(49_999), "rust", dark, ON);
    assert_eq!(first.spent, 4_096 + 49_999 * 24);
    let second = message.block(Fence(1), RUST, "rust", dark, ON);
    assert_eq!(second, reply_block(Fence(1), RUST, "rust", dark, ON));
    let third = message.block(Fence(2), RUST, "rust", dark, ON);
    assert_eq!(third.rows[0], notice_row());
    assert_eq!(third.rows[1..], plain_rows(RUST));
}

/// Message `mr` keeps each fence's result for the message: the same fence again is neither
/// highlighted nor charged again. A block whose language is `plaintext` bypasses the allowance:
/// it is never charged, never takes the notice, also once the allowance is spent, and leaves the
/// notice to the next block that would be highlighted. At zero or below nothing more is
/// highlighted.
#[test]
fn a_fence_is_highlighted_once_and_plain_text_bypasses_the_allowance() {
    let dark = Some("dark");
    let mut calls = 0;
    let mut message = Message::new(false);
    let half = MESSAGE_WORK as usize / 2;
    let first = message.block_with(Fence(0), "a", "rust", dark, ON, charging(half, &mut calls));
    let again = message.block_with(Fence(0), "a", "rust", dark, ON, charging(half, &mut calls));
    assert_eq!((again, calls), (first, 1));
    let text = message.block_with(Fence(1), "t", "text", dark, ON, charging(1, &mut calls));
    assert_eq!((text.rows, calls), (plain_rows("t"), 1));
    let rest = MESSAGE_WORK as usize - half;
    let last = message.block_with(Fence(2), "b", "go", dark, ON, charging(rest, &mut calls));
    assert_eq!((last.rows[0][0].1, calls), (fg(12), 2));
    let text = message.block_with(Fence(3), "t", "txt", dark, ON, charging(1, &mut calls));
    assert_eq!((text.rows, calls), (plain_rows("t"), 2));
    let stopped = message.block_with(Fence(4), "c", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!(stopped.rows, [notice_row(), plain_rows("c").remove(0)]);
    let again = message.block_with(Fence(4), "c", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!(again, stopped);
    let after = message.block_with(Fence(5), "d", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!((after.rows, calls), (plain_rows("d"), 2));
}

/// The notice is shown only with colour (`He.level>0`): a block that finds the allowance spent at
/// colour level zero is plain without it, and no later block shows it.
#[test]
fn no_notice_without_colour() {
    let dark = Some("dark");
    let mut calls = 0;
    let mut message = Message::new(false);
    let spent = MESSAGE_WORK as usize;
    message.block_with(Fence(0), "a", "rust", dark, ON, charging(spent, &mut calls));
    let none = Level::None;
    let stopped = message.block_with(Fence(1), "b", "rust", dark, none, charging(1, &mut calls));
    assert_eq!(stopped.rows, plain_rows("b"));
    let later = message.block_with(Fence(2), "c", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!(later.rows, plain_rows("c"));
    assert_eq!(calls, 1);
}

/// Each message starts with the whole allowance: a block the last message left plain is
/// highlighted in the next.
#[test]
fn the_next_message_starts_with_the_whole_allowance() {
    let dark = Some("dark");
    let mut calls = 0;
    let spent = MESSAGE_WORK as usize;
    let mut message = Message::new(false);
    message.block_with(Fence(0), "a", "rust", dark, ON, charging(spent, &mut calls));
    let stopped = message.block_with(Fence(1), "b", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!(stopped.rows[0], notice_row());
    let mut next = Message::new(false);
    let block = next.block_with(Fence(1), "b", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!((block.rows[0][0].1, calls), (fg(12), 2));
}

/// The cache keeps a block's result and its work (chunk-tayyysaj.js `fTn`): the same grammar
/// and text again reach no engine, but are charged the work again, for a second fence of the
/// message and in the next message, as a frame drawn again makes.
#[test]
fn work_saved_by_the_cache_is_charged_again() {
    let dark = Some("dark");
    let deep = too_deep(25_000);
    let calls = engine_calls();
    for _ in 0..2 {
        let mut message = Message::new(false);
        let first = message.block(Fence(0), &deep, "rust", dark, ON);
        let second = message.block(Fence(1), &deep, "rust", dark, ON);
        assert_eq!((first.spent, second.spent), (604_096, 604_096));
        let third = message.block(Fence(2), RUST, "rust", dark, ON);
        assert_eq!(third.rows[0], notice_row());
    }
    assert_eq!(engine_calls(), calls + 1);
}

/// Message `bf` while a screen reader reads a streamed message (`Qe()` and `streamed`): a block
/// reaches the highlighter only when its text starts with a line end, ends with white space,
/// holds "css`" or a control character other than a tab or a line end (`Dr`), or its grammar is
/// css, less, scss or stylus (`Br`); any other is plain and charges nothing. The allowance and the
/// notice come first, as Message `mr` wraps that highlighter.
#[test]
fn a_streamed_message_highlights_only_the_blocks_its_gates_pass() {
    let dark = Some("dark");
    let cases = [
        ("fn a() {}", "rust", false),
        ("a\tb", "rust", false),
        ("a\nb", "rust", false),
        ("\nfn a() {}", "rust", true),
        ("fn a() {} ", "rust", true),
        ("fn a() {}\u{a0}", "rust", true),
        ("fn a() {}\u{feff}", "rust", true),
        ("let s = css`a`;", "javascript", true),
        ("a\u{1}b", "rust", true),
        ("a\rb", "rust", true),
        ("a\u{7f}b", "rust", true),
        ("a\u{9f}b", "rust", true),
        ("a {}", "css", true),
        ("a {}", "less", true),
        ("a {}", "scss", true),
        ("a {}", "styl", true),
    ];
    for (at, (text, label, passed)) in cases.into_iter().enumerate() {
        let mut calls = 0;
        let mut message = Message::new(true);
        let block = message.block_with(Fence(at), text, label, dark, ON, charging(1, &mut calls));
        assert_eq!(calls, usize::from(passed), "{text:?} {label}");
        if !passed {
            assert_eq!(block.rows, plain_rows(text), "{text:?}");
        }
        let mut calls = 0;
        let mut whole = Message::new(false);
        whole.block_with(Fence(at), text, label, dark, ON, charging(1, &mut calls));
        assert_eq!(calls, 1, "{text:?} {label}");
    }
    let mut calls = 0;
    let mut message = Message::new(true);
    let spent = MESSAGE_WORK as usize;
    message.block_with(
        Fence(0),
        "a {}",
        "css",
        dark,
        ON,
        charging(spent, &mut calls),
    );
    let stopped = message.block_with(Fence(1), "fn", "rust", dark, ON, charging(1, &mut calls));
    assert_eq!(stopped.rows, [notice_row(), plain_rows("fn").remove(0)]);
}
