//! The highlighter's engine in the shell's Session (R4, ADR 0085): a Session that shows no code
//! starts none; the shell's thread starts it on its first request and keeps it. A reply's code
//! blocks in the frame, in the colours case (f) records, and how often they reach the engine.
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;

use super::super::draft::Draft;
use super::super::highlight::reply;
use super::super::highlight::runtime::{self, Reason, Tokens};
use super::super::theme::custom::{self, Custom};
use super::super::theme::{Level, Theme};
use super::super::view::{DraftView, Entry, Frame};
use super::*;

/// The Rust block of fixtures/terminal/custom-themes-and-highlighting-120x40.json, case (f).
const RUST: &str = "use std::fmt;\n// greet the user\nfn greet(name: &str) -> String {\n    let n: u32 = 42;\n    format!(\"Hello, {}! {}\", name, n)\n}";

/// A Session whose reply has no code draws it and starts no engine. The first Rust request
/// starts one and loads the core and the Rust grammar; a repeat loads nothing. A request that
/// fails, `lsl` with QuickJS's "too many captures" (ADR 0085), gives its text back plain and
/// keeps the engine, so the next Rust request starts nothing either.
#[test]
fn a_session_without_code_starts_no_engine_and_the_first_rust_request_starts_one() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &["Nothing to highlight here."]);
    shell.prompt("Say something.");
    assert!(
        shell
            .screen()
            .contains(&"● Nothing to highlight here.".to_owned()),
        "{:#?}",
        shell.screen()
    );
    assert_eq!(runtime::starts(), 0);
    assert!(runtime::loads().is_empty());

    let first = runtime::tokenize(RUST, "rust", &["rust"]);
    let Tokens::Tree(tree) = &first else {
        panic!("{first:?}");
    };
    let leaves = tree.leaves();
    assert!(leaves.contains(&("fn", vec!["keyword"])), "{leaves:?}");
    assert!(
        leaves.contains(&("greet", vec!["title.function"])),
        "{leaves:?}"
    );
    assert_eq!(
        leaves.iter().map(|(text, _)| *text).collect::<String>(),
        RUST
    );
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust"]);

    assert_eq!(runtime::tokenize(RUST, "rust", &["rust"]), first);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust"]);

    let failed = runtime::tokenize("lsl\n", "lsl", &["lsl"]);
    assert!(
        matches!(&failed, Tokens::Plain { text, reason: Reason::Error(message) }
            if text == "lsl\n" && message.contains("too many captures")),
        "{failed:?}"
    );
    assert_eq!(runtime::tokenize(RUST, "rust", &["rust"]), first);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust", "lsl"]);
}

/// A frame at 120x40 whose transcript is `entries`, in the theme `setting` (with the custom
/// themes `customs`) at true colours, highlighting off when `plain`.
fn reply_frame(entries: &[Entry], setting: &str, customs: Vec<Custom>, plain: bool) -> Buffer {
    let theme = Theme::from_environment(Some(setting.to_owned())).with_customs(customs);
    let mut colours = theme.colours(None);
    colours.level = Level::TrueColour;
    let frame = Frame {
        transcript: entries,
        colours,
        plain_code: plain,
        draft: DraftView::new(&Draft::default(), 120),
        ..Default::default()
    };
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

fn buffer_row(buf: &Buffer, y: u16) -> String {
    (0..120)
        .map(|x| buf[(x, y)].symbol().to_owned())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// A cell's attributes as the recordings name them, sorted.
fn cell_attributes(buf: &Buffer, x: u16, y: u16) -> Vec<String> {
    let cell = &buf[(x, y)];
    let colour = |side: &str, colour: Color| match colour {
        Color::Rgb(r, g, b) => Some(format!("{side}=#{r:02x}{g:02x}{b:02x}")),
        Color::Indexed(index) => Some(format!("{side}={index}")),
        _ => None,
    };
    let mut out: Vec<String> = [colour("fg", cell.fg), colour("bg", cell.bg)]
        .into_iter()
        .flatten()
        .collect();
    for (modifier, name) in [
        (Modifier::BOLD, "bold"),
        (Modifier::DIM, "dim"),
        (Modifier::ITALIC, "italic"),
        (Modifier::UNDERLINED, "underline"),
        (Modifier::REVERSED, "inverse"),
    ] {
        if cell.modifier.contains(modifier) {
            out.push(name.to_owned());
        }
    }
    out.sort();
    out
}

/// The recorded attributes of each cell of `row` in `step`, sorted.
fn recorded_attributes(step: &serde_json::Value, row: usize) -> Vec<Vec<String>> {
    let mut cells = vec![Vec::new(); 120];
    for run in step["styles"].as_array().unwrap() {
        if run[0].as_u64() != Some(row as u64) {
            continue;
        }
        let (from, to) = (run[1].as_u64().unwrap(), run[2].as_u64().unwrap());
        let mut attributes: Vec<String> = run[3]
            .as_str()
            .unwrap()
            .split(',')
            .map(String::from)
            .collect();
        attributes.sort();
        cells[from as usize..to as usize].fill(attributes);
    }
    cells
}

/// The cells where the replies Ryuzi draws differ from case (f): spaces the recording shows in
/// the colour of the glyph before them, which no style of the reply gives them (see
/// `research/highlighting-measurements.md`, section 8, and the R4 row of the ledger). The
/// console host leaves such a foreground on a blank cell depending on the frames before it,
/// which the recording does not compare (`normalizations`); Ryuzi's captures show it too, on
/// other blanks. Each is (variant, step, recorded row, column, recorded, drawn).
const SPACE_RESIDUALS: &[(&str, &str, usize, usize, &str, &str)] = &[
    ("dark", "javascript", 27, 10, "fg=12", ""),
    ("dark", "javascript", 29, 10, "fg=12", ""),
    ("dark", "bash", 29, 8, "fg=6", ""),
    ("dark", "yaml", 25, 7, "fg=6", ""),
    ("dark", "yaml", 27, 10, "fg=6", ""),
    ("dark", "toml", 29, 9, "fg=6", ""),
    ("dark", "html", 25, 7, "fg=12", "fg=8"),
    ("dark", "html", 26, 9, "fg=12", "fg=8"),
    ("dark", "html", 28, 8, "fg=12", "fg=8"),
    ("dark", "go", 22, 9, "fg=12", ""),
    ("dark", "go", 27, 6, "fg=12", "fg=3"),
    ("light", "javascript", 27, 10, "fg=4", ""),
    ("light", "javascript", 29, 10, "fg=4", ""),
    ("light", "bash", 29, 8, "fg=6", ""),
    ("light", "yaml", 25, 7, "fg=6", ""),
    ("light", "yaml", 27, 10, "fg=6", ""),
    ("light", "toml", 29, 9, "fg=6", ""),
    ("light", "html", 25, 7, "fg=4", "fg=8"),
    ("light", "html", 26, 9, "fg=4", "fg=8"),
    ("light", "html", 28, 8, "fg=4", "fg=8"),
    ("light", "go", 22, 9, "fg=4", ""),
    ("light", "go", 27, 6, "fg=4", "fg=3"),
    ("dark-ansi", "javascript", 27, 10, "fg=12", ""),
    ("dark-ansi", "javascript", 29, 10, "fg=12", ""),
    ("dark-ansi", "bash", 29, 8, "fg=6", ""),
    ("dark-ansi", "yaml", 25, 7, "fg=6", ""),
    ("dark-ansi", "yaml", 27, 10, "fg=6", ""),
    ("dark-ansi", "toml", 29, 9, "fg=6", ""),
    ("dark-ansi", "html", 25, 7, "fg=12", "fg=8"),
    ("dark-ansi", "html", 26, 9, "fg=12", "fg=8"),
    ("dark-ansi", "html", 28, 8, "fg=12", "fg=8"),
    ("dark-ansi", "go", 22, 9, "fg=12", ""),
    ("dark-ansi", "go", 27, 6, "fg=12", "fg=3"),
    ("custom", "javascript", 27, 10, "fg=12", ""),
    ("custom", "javascript", 29, 10, "fg=12", ""),
    ("custom", "bash", 29, 8, "fg=6", ""),
    ("custom", "yaml", 25, 7, "fg=6", ""),
    ("custom", "yaml", 27, 10, "fg=6", ""),
    ("custom", "toml", 29, 9, "fg=6", ""),
    ("custom", "html", 25, 7, "fg=12", "fg=8"),
    ("custom", "html", 26, 9, "fg=12", "fg=8"),
    ("custom", "html", 28, 8, "fg=12", "fg=8"),
    ("custom", "go", 22, 9, "fg=12", ""),
    ("custom", "go", 27, 6, "fg=12", "fg=3"),
];

/// A cell where a drawn reply differs from its recording: (variant, step, recorded row, column,
/// recorded, drawn).
type Difference = (String, String, usize, usize, String, String);

/// Each reply of `fixture`'s `codeHighlighting`, its fenced block and its last line, drawn alone
/// at 120x40 in its variant's theme and compared with the latest reply of its step, from the
/// bullet to the last code row, cell by cell, spaces included: the cells that differ and the
/// number of cells compared.
fn reply_differences(fixture: &serde_json::Value) -> (Vec<Difference>, usize) {
    let code = &fixture["codeHighlighting"];
    let mut mine = Custom::new("my-theme", "dark", &[]);
    if let Some(overrides) = code["customThemeFile"]["overrides"].as_object() {
        for (token, value) in overrides {
            let value = value.as_str().unwrap().to_owned();
            mine.set(custom::token(token).unwrap(), value);
        }
    }
    let mut differences = Vec::new();
    let mut compared = 0;
    for variant in code["variants"].as_array().unwrap() {
        let name = variant["variant"].as_str().unwrap();
        let settings = &variant["userSettings"];
        let plain = settings["syntaxHighlightingDisabled"] == true;
        let setting = settings["theme"].as_str().unwrap();
        let steps = variant["steps"].as_array().unwrap();
        for (block, step) in code["blocks"].as_array().unwrap().iter().zip(steps) {
            let language = block["language"].as_str().unwrap();
            let done = step["input"]["waitFor"].as_str().unwrap();
            let text = format!(
                "```{language}\n{}\n```\n\n{done}",
                block["code"].as_str().unwrap()
            );
            let buf = reply_frame(&[Entry::reply(text)], setting, vec![mine.clone()], plain);
            let recorded = |row: usize| {
                step["rows"][row.to_string()]
                    .as_str()
                    .unwrap_or("")
                    .to_owned()
            };
            let prompt = (0..40)
                .rev()
                .find(|&row| recorded(row).starts_with("❯ Show"))
                .unwrap();
            let first = prompt + 2;
            let last = (first..40)
                .find(|&row| recorded(row) == format!("  {done}"))
                .unwrap()
                - 2;
            let top = (0..40u16)
                .find(|&y| buffer_row(&buf, y) == recorded(first))
                .unwrap_or_else(|| panic!("{name} {language}: {:?}", recorded(first)));
            for row in first..=last {
                let y = top + (row - first) as u16;
                assert_eq!(
                    buffer_row(&buf, y),
                    recorded(row),
                    "{name} {language} row {row}"
                );
                let wanted = recorded_attributes(step, row);
                for column in 0..120u16 {
                    let drawn = cell_attributes(&buf, column, y);
                    let expected = &wanted[usize::from(column)];
                    if drawn != *expected {
                        differences.push((
                            name.to_owned(),
                            language.to_owned(),
                            row,
                            usize::from(column),
                            expected.join(","),
                            drawn.join(","),
                        ));
                    }
                    compared += 1;
                }
            }
        }
    }
    (differences, compared)
}

/// AC4 at the frame: each reply of case (f) of
/// fixtures/terminal/custom-themes-and-highlighting-120x40.json, its fenced block and its last
/// line, under `dark`, `light`, `dark-ansi`, `custom:my-theme` and `dark` with highlighting off,
/// drawn alone at 120x40 and compared with the latest reply of its step, from the bullet to the
/// last code row, cell by cell, spaces included. Only [`SPACE_RESIDUALS`] differ.
#[test]
fn replies_take_the_colours_case_f_records() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
    ))
    .unwrap();
    let (differences, compared) = reply_differences(&fixture);
    let expected: Vec<Difference> = SPACE_RESIDUALS
        .iter()
        .map(|&(variant, step, row, column, recorded, drawn)| {
            let text = |text: &str| text.to_owned();
            (
                text(variant),
                text(step),
                row,
                column,
                text(recorded),
                text(drawn),
            )
        })
        .collect();
    assert_eq!(differences, expected, "{differences:#?}");
    assert!(compared > 5 * 12 * 5 * 120, "{compared}");
}

/// The recording of ticket 77, fixtures/terminal/cedar-highlighting-120x40.json.
fn cedar_fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/cedar-highlighting-120x40.json"
    ))
    .unwrap()
}

/// AC4 of ticket 77 at the frame: the recorded Cedar policy in its `cedar` and its
/// `cedarpolicy` fence, under `dark`, `light` and `dark` with highlighting off, drawn alone at
/// 120x40: every cell from the bullet to the last code row is the recording's, spaces included.
#[test]
fn cedar_fences_take_the_colours_their_recording_shows() {
    let (differences, compared) = reply_differences(&cedar_fixture());
    assert_eq!(differences, [], "{differences:#?}");
    // Three variants, two fences, six code rows each, and the label row with highlighting off.
    assert_eq!(compared, (3 * 2 * 6 + 2) * 120);
}

/// A reply whose first block spends the message's allowance, then a Cedar block, and a second
/// reply with a Cedar block under the alias.
fn cedar_after_spent_replies() -> [Entry; 2] {
    let reply = format!(
        "```rust\n{}\n```\n\n```cedar\npermit(principal, action, resource);\n```\n\nDone.",
        too_deep(50_000)
    );
    [
        Entry::reply(reply),
        Entry::reply("```cedarpolicy\nforbid(principal, action, resource);\n```".to_owned()),
    ]
}

/// AC4 of ticket 77 under the message budget, 120x40 in `dark`: a Cedar block after a block that
/// spends the reply's allowance is drawn plain after the notice; the next reply's Cedar block
/// takes Cedar's colours. Drawn again, the frame is the same and reaches no engine.
#[test]
fn a_cedar_block_shares_the_message_allowance_and_is_drawn_again_from_the_cache() {
    let entries = cedar_after_spent_replies();
    let buf = reply_frame(&entries, "dark", Vec::new(), false);
    let at = rows_of(&buf, &notice());
    assert_eq!(at.len(), 1);
    let y = at[0] + 1;
    assert_eq!(
        buffer_row(&buf, y),
        "  permit(principal, action, resource);"
    );
    for x in 0..120u16 {
        assert_eq!(cell_attributes(&buf, x, y), Vec::<String>::new(), "{x}");
    }
    let next = rows_of(&buf, "● forbid(principal, action, resource);");
    assert_eq!(next.len(), 1);
    // `forbid` is a keyword, `principal` a built-in, the punctuation between them plain.
    assert_eq!(cell_attributes(&buf, 2, next[0]), ["fg=12"]);
    assert_eq!(cell_attributes(&buf, 8, next[0]), Vec::<String>::new());
    assert_eq!(cell_attributes(&buf, 9, next[0]), ["fg=6"]);

    let calls = reply::engine_calls();
    let again = reply_frame(&entries, "dark", Vec::new(), false);
    assert_eq!(again, buf);
    assert_eq!(reply::engine_calls(), calls);
}

/// The Rust block of case (f) in a reply, its fence closed and its last line after it.
fn rust_reply() -> String {
    format!("```rust\n{RUST}\n```\n\nDone rust.")
}

/// A reply drawn again at the next frame does not go to the engine again; a block that streams
/// in goes to it once for each chunk that changes its text, and not for the chunks after its
/// code: one call for a reply drawn twice, three for a block streamed in three code chunks and
/// drawn twice after each chunk. With highlighting off, or no colours, none.
#[test]
fn a_reply_drawn_again_or_streamed_goes_to_the_engine_once_for_each_text() {
    let calls = reply::engine_calls();
    let whole = [Entry::reply(rust_reply().replace("42", "7"))];
    let first = reply_frame(&whole, "dark", Vec::new(), false);
    let again = reply_frame(&whole, "dark", Vec::new(), false);
    assert_eq!(first, again);
    assert_eq!(reply::engine_calls() - calls, 1);

    let calls = reply::engine_calls();
    let lines: Vec<&str> = RUST.split('\n').collect();
    let chunks = [
        format!("```rust\n{}", lines[..2].join("\n")),
        format!("\n{}", lines[2..4].join("\n")),
        format!("\n{}", lines[4..].join("\n")),
        "\n```".to_owned(),
        "\n\nDone rust.".to_owned(),
    ];
    let mut streamed = String::new();
    for chunk in &chunks {
        streamed.push_str(chunk);
        let entries = [Entry::reply(streamed.clone())];
        reply_frame(&entries, "dark", Vec::new(), false);
        reply_frame(&entries, "dark", Vec::new(), false);
    }
    assert_eq!(streamed, rust_reply());
    assert_eq!(reply::engine_calls() - calls, 3);

    let calls = reply::engine_calls();
    let other = [Entry::reply(rust_reply().replace("42", "43"))];
    reply_frame(&other, "dark", Vec::new(), true);
    let mut colours = Theme::from_environment(Some("dark".into())).colours(None);
    colours.level = Level::None;
    let frame = Frame {
        transcript: &other,
        colours,
        draft: DraftView::new(&Draft::default(), 120),
        ..Default::default()
    };
    let area = Rect::new(0, 0, 120, 40);
    (&frame).render(area, &mut Buffer::empty(area));
    assert_eq!(reply::engine_calls(), calls);
}

/// A Rust block of exactly `units` UTF-16 units whose comments nest past 32 deep: its tree runs
/// out of its allowance, so it is drawn plain and charged all of it, for 50,000 units the whole
/// allowance of a message (Registry `I`, `V` and `$Sc`).
fn too_deep(units: usize) -> String {
    let line = format!("{}\n", "/*".repeat(100));
    let mut text = line.repeat(units / line.len());
    while text.len() < units {
        text.push(if text.ends_with('x') { '\n' } else { 'x' });
    }
    text
}

/// Message `yi` visits the code inside quotes and lists in the same order as top-level code.
#[test]
fn nested_fences_spend_the_same_allowance() {
    let deep = too_deep(25_000);
    let quoted = deep.replace('\n', "\n> ");
    let listed = deep.replace('\n', "\n  ");
    let text = format!(
        "> ~~~rust\n> {quoted}\n> ~~~\n\n- ~~~rust\n  {listed}\n  ~~~\n\n> ~~~go\n> func b() {{}}\n> ~~~\n\n~~~rust\nfn c() {{}}\n~~~"
    );
    let buf = reply_frame(&[Entry::reply(text)], "dark", Vec::new(), false);
    let notices = rows_of(&buf, &format!("  ▎ {}", reply::NOTICE));
    assert_eq!(notices.len(), 1);
    let y = notices[0];
    assert_eq!(cell_attributes(&buf, 4, y), ["dim"]);
    assert_eq!(buffer_row(&buf, y + 1), "  ▎ func b() {}");
    assert!(rows_of(&buf, &notice()).is_empty());
    let last = rows_of(&buf, "  fn c() {}");
    assert_eq!(last.len(), 1);
    assert!(cell_attributes(&buf, 2, last[0]).is_empty());
}

/// A fence under a list item's text receives the notice before later top-level fences.
#[test]
fn a_list_continuation_takes_the_notice_in_order() {
    let text = format!(
        "~~~rust\n{}\n~~~\n\n- Example\n    ~~~rust\n    fn a() {{}}\n    ~~~\n\n~~~rust\nfn b() {{}}\n~~~",
        too_deep(50_000)
    );
    let buf = reply_frame(&[Entry::reply(text)], "dark", Vec::new(), false);
    let at = rows_of(&buf, &notice());
    assert_eq!(at.len(), 1);
    // Tildes preserve the two spaces beyond the item's indentation (lexer uo).
    assert_eq!(buffer_row(&buf, at[0] + 1), "    fn a() {}");
    assert_eq!(cell_attributes(&buf, 2, at[0]), ["dim"]);
}

/// A blank line before the fence keeps it in the item. Backticks strip the remaining
/// indentation before charging the code (chunk-3ng23a62.js `ze`, `uo`).
#[test]
fn an_indented_list_fence_charges_the_code_after_a_blank_line() {
    let deep = too_deep(50_000).replace('\n', "\n    ");
    let text =
        format!("- Example\n\n    ```rust\n    {deep}\n    ```\n\n```rust\nfn b() {{}}\n```");
    let buf = reply_frame(&[Entry::reply(text)], "dark", Vec::new(), false);
    assert_eq!(rows_of(&buf, &notice()).len(), 1);
}

/// The row of a reply that holds the notice Message `mr` writes, as the frame draws it.
fn notice() -> String {
    format!("  {}", reply::NOTICE)
}

/// The rows of `buf` that are `row`.
fn rows_of(buf: &Buffer, row: &str) -> Vec<u16> {
    (0..40u16).filter(|&y| buffer_row(buf, y) == row).collect()
}

/// A reply whose first block spends the message's allowance, then three short blocks, and a
/// second reply with one short block.
fn spent_replies() -> [Entry; 2] {
    let reply = format!(
        "```rust\n{}\n```\n\n```rust\nfn a() {{}}\n```\n\n```text\nplain\n```\n\n```go\nfunc b() {{}}\n```\n\nDone.",
        too_deep(50_000)
    );
    [
        Entry::reply(reply),
        Entry::reply("```rust\nfn c() {}\n```".to_owned()),
    ]
}

/// AC2 at the frame, 120x40 in `dark`: once a reply's blocks spend its allowance, the next block
/// is drawn plain after one dim row of the notice, two cells in as the reply's rows are; the
/// blocks after it are plain without it, a `text` block as always; the next reply highlights
/// again. Drawn again, the frame is the same and reaches no engine: the cache charges the saved
/// work again.
#[test]
fn one_notice_stops_highlighting_for_the_rest_of_the_message() {
    let entries = spent_replies();
    let buf = reply_frame(&entries, "dark", Vec::new(), false);
    let at = rows_of(&buf, &notice());
    assert_eq!(
        at.len(),
        1,
        "{:#?}",
        (0..40).map(|y| buffer_row(&buf, y)).collect::<Vec<_>>()
    );
    let y = at[0];
    let dim = vec!["dim".to_owned()];
    let length = reply::NOTICE.chars().count() as u16;
    for x in 0..120u16 {
        let expected = if (2..2 + length).contains(&x) {
            dim.clone()
        } else {
            Vec::new()
        };
        assert_eq!(cell_attributes(&buf, x, y), expected, "column {x}");
    }
    let below: Vec<String> = (y + 1..y + 8).map(|row| buffer_row(&buf, row)).collect();
    assert_eq!(
        below,
        [
            "  fn a() {}",
            "",
            "  plain",
            "",
            "  func b() {}",
            "",
            "  Done."
        ]
    );
    for row in [y + 1, y + 3, y + 5] {
        for x in 0..120u16 {
            assert_eq!(
                cell_attributes(&buf, x, row),
                Vec::<String>::new(),
                "{row} {x}"
            );
        }
    }
    let next = rows_of(&buf, "● fn c() {}");
    assert_eq!(next.len(), 1);
    assert_eq!(cell_attributes(&buf, 2, next[0]), ["fg=12"]);

    let calls = reply::engine_calls();
    let again = reply_frame(&entries, "dark", Vec::new(), false);
    assert_eq!(again, buf);
    assert_eq!(reply::engine_calls(), calls);
}

/// AC2: with highlighting off, or at colour level zero, the same replies show no notice.
#[test]
fn no_notice_with_highlighting_off_or_without_colour() {
    let entries = spent_replies();
    let off = reply_frame(&entries, "dark", Vec::new(), true);
    assert!(rows_of(&off, &notice()).is_empty());
    assert_eq!(rows_of(&off, "  fn a() {}").len(), 1);
    let mut colours = Theme::from_environment(Some("dark".into())).colours(None);
    colours.level = Level::None;
    let frame = Frame {
        transcript: &entries,
        colours,
        draft: DraftView::new(&Draft::default(), 120),
        ..Default::default()
    };
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    assert!(rows_of(&buf, &notice()).is_empty());
    assert_eq!(rows_of(&buf, "  fn a() {}").len(), 1);
}
