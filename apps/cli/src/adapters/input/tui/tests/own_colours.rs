//! The colours a command's output, a file change's rows and a reply bring themselves (R6 and R13;
//! ticket 136): both renderers draw the cells of fixtures/terminal/own-colours-120x40.json,
//! recorded from the comparator, and of the RED rows of control-characters-120x40.json; a copy and
//! the screen reader have none of them.

use std::collections::BTreeSet;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use regex::Regex;
use serde_json::Value;

use super::grouped::{Folded, Kind};
use super::theme::{Level, Theme};
use super::*;

const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/own-colours-120x40.json");

/// A row of the screen: its text and the attributes of each of its cells.
#[derive(Debug, Clone)]
struct Row {
    text: String,
    cells: Vec<BTreeSet<String>>,
}

fn attributes(style: &str) -> BTreeSet<String> {
    let parts = style.split(',').filter(|part| !part.is_empty());
    parts.map(str::to_owned).collect()
}

/// What of a cell's style shows on a blank cell.
fn visible(style: &BTreeSet<String>) -> BTreeSet<String> {
    let shown = |part: &&String| {
        part.starts_with("bg=") || ["inverse", "underline", "strike"].contains(&part.as_str())
    };
    style.iter().filter(shown).cloned().collect()
}

impl Row {
    fn new(text: &str, cells: Vec<BTreeSet<String>>) -> Row {
        let mut row = Row {
            text: text.trim_end().replace('\u{a0}', " "),
            cells,
        };
        row.cells.resize(WIDTH, BTreeSet::new());
        for (x, c) in text.chars().chain(std::iter::repeat(' ')).enumerate() {
            match row.cells.get_mut(x) {
                Some(cell) if matches!(c, ' ' | '\u{a0}') => *cell = visible(cell),
                Some(_) => {}
                None => break,
            }
        }
        row
    }

    /// The runs of cells of one style, without the `dropped` attributes.
    fn runs(&self, dropped: &[&str]) -> Vec<String> {
        let mut runs: Vec<(usize, usize, String)> = Vec::new();
        for (x, cell) in self.cells.iter().enumerate() {
            let kept = cell.iter().filter(|part| !dropped.contains(&part.as_str()));
            let style = kept.cloned().collect::<Vec<_>>().join(",");
            match runs.last_mut() {
                Some((_, end, last)) if *last == style => *end = x + 1,
                _ => runs.push((x, x + 1, style)),
            }
        }
        runs.retain(|(_, _, style)| !style.is_empty());
        runs.iter()
            .map(|(from, to, style)| format!("{from}-{to} {style}"))
            .collect()
    }
}

fn fixture() -> Value {
    serde_json::from_str(RECORDING).unwrap()
}

/// The recording's rows of `case` at `step`, from the top.
fn recorded(case: &str, step: &str) -> Vec<Row> {
    let fixture = fixture();
    let steps = fixture["cases"][case]["steps"].as_array().unwrap();
    let step = steps
        .iter()
        .find(|s| s["label"] == step)
        .unwrap_or_else(|| panic!("no step {step} of {case}"));
    let mut rows: Vec<(usize, Row)> = step["rows"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(at, text)| {
            let mut cells = vec![BTreeSet::new(); WIDTH];
            for run in step["styles"][at].as_array().into_iter().flatten() {
                let (columns, style) = run.as_str().unwrap().split_once(' ').unwrap();
                let (from, to) = columns.split_once('-').unwrap();
                for cell in &mut cells[from.parse().unwrap()..to.parse().unwrap()] {
                    *cell = attributes(style);
                }
            }
            (at.parse().unwrap(), Row::new(text.as_str().unwrap(), cells))
        })
        .collect();
    rows.sort_by_key(|(at, _)| *at);
    rows.into_iter().map(|(_, row)| row).collect()
}

/// A file of the recording's workspace, or a text of its `inputs`.
fn input(path: &[&str]) -> String {
    let fixture = fixture();
    let mut value = &fixture["inputs"];
    for name in path {
        value = &value[name];
    }
    value
        .as_str()
        .unwrap_or_else(|| panic!("{path:?}"))
        .to_owned()
}

fn colour(name: &str, colour: Color) -> Option<String> {
    match colour {
        Color::Reset => None,
        Color::Indexed(index) => Some(format!("{name}={index}")),
        Color::Rgb(r, g, b) => Some(format!("{name}=#{r:02x}{g:02x}{b:02x}")),
        other => Some(format!("{name}={other}")),
    }
}

/// The fullscreen screen of `shell`, `height` rows high.
fn full(shell: &Shell, height: usize) -> Vec<Row> {
    let (_, frame) = shell.frame(None, WIDTH, height);
    let area = Rect::new(0, 0, WIDTH as u16, height as u16);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    (0..area.height)
        .map(|y| {
            let mut text = String::new();
            let cells = (0..area.width).map(|x| {
                let cell = &buf[(x, y)];
                text.push_str(cell.symbol());
                let modifiers = [
                    (Modifier::BOLD, "bold"),
                    (Modifier::DIM, "dim"),
                    (Modifier::ITALIC, "italic"),
                    (Modifier::UNDERLINED, "underline"),
                    (Modifier::SLOW_BLINK, "blink"),
                    (Modifier::REVERSED, "inverse"),
                    (Modifier::CROSSED_OUT, "strike"),
                ];
                let held = modifiers
                    .into_iter()
                    .filter(|(modifier, _)| cell.modifier.contains(*modifier))
                    .map(|(_, name)| name.to_owned());
                held.chain(colour("fg", cell.fg))
                    .chain(colour("bg", cell.bg))
                    .collect()
            });
            let cells = cells.collect();
            Row::new(&text, cells)
        })
        .collect()
}

/// The rows the classic renderer writes for `shell`, read as a terminal reads them. No sequence but
/// a style's and a link's is among them, and none in the form the text used.
fn classic(shell: &mut Shell) -> Vec<Row> {
    let styles = Regex::new(r"\x1b\[([0-9;]*)m").unwrap();
    let links = Regex::new(r"\x1b\]8;;[^\x1b]*\x1b\\").unwrap();
    classic_rows_now(shell)
        .iter()
        .map(|row| {
            assert!(!row.contains("\x1b[31m"), "{row:?}");
            let row = links.replace_all(row, "");
            let mut text = String::new();
            let mut cells = Vec::new();
            let mut style = BTreeSet::new();
            let mut rest = &row[..];
            while let Some(c) = rest.chars().next() {
                if c != '\x1b' {
                    assert!(!c.is_control(), "{row:?}");
                    text.push(c);
                    cells.push(style.clone());
                    rest = &rest[c.len_utf8()..];
                    continue;
                }
                let found = styles.captures(rest).filter(|found| {
                    let whole = found.get(0).unwrap();
                    whole.start() == 0
                });
                let found = found.unwrap_or_else(|| panic!("{row:?}"));
                write_style(&mut style, &found[1]);
                rest = &rest[found[0].len()..];
            }
            assert!(style.is_empty(), "{style:?} goes on after the row {row:?}");
            Row::new(&text, cells)
        })
        .collect()
}

fn write_style(style: &mut BTreeSet<String>, codes: &str) {
    let codes: Vec<&str> = codes.split(';').collect();
    let plain = |code: &str| {
        Some(match code {
            "1" => "bold",
            "2" => "dim",
            "3" => "italic",
            "4" => "underline",
            "5" => "blink",
            "7" => "inverse",
            "9" => "strike",
            _ => return None,
        })
    };
    let name = |code: &str| if code == "38" { "fg" } else { "bg" };
    match codes[..] {
        ["" | "0"] => style.clear(),
        ["27"] => drop(style.remove("inverse")),
        [code] if plain(code).is_some() => {
            style.insert(plain(code).unwrap().to_owned());
        }
        [code @ ("38" | "48"), "5", index] => {
            style.insert(format!("{}={index}", name(code)));
        }
        [code @ ("38" | "48"), "2", r, g, b] => {
            let hex = |part: &str| format!("{:02x}", part.parse::<u8>().unwrap());
            style.insert(format!("{}=#{}{}{}", name(code), hex(r), hex(g), hex(b)));
        }
        _ => panic!("an unknown style {codes:?}"),
    }
}

/// Whether the recording's row is one the shell draws itself, not a text's.
fn chrome(text: &str) -> bool {
    let starts = [
        "●",
        "✻",
        "❯",
        "! ",
        " ▐",
        "▝",
        " ▝",
        "  ⏸",
        "  Showing ",
        "  Ran ",
        "  ⎿  Wrote ",
        "  ⎿  Added ",
        "  ⎿  after",
    ];
    starts.iter().any(|start| text.starts_with(start))
        || text.contains("/effort")
        || text.contains("claude-opus")
}

/// What of a recorded screen Ryuzi draws in another way for a reason of its own.
#[derive(Default)]
struct Apart<'a> {
    /// Attributes the shell's own styles give, which are compared elsewhere.
    dropped: &'a [&'a str],
    /// The first column compared.
    from: usize,
    /// Rows that break or count in another place.
    skipped: Option<&'a str>,
}

/// Asserts that `drawn` holds the recording's rows of texts, one after the other, in the recorded
/// styles.
fn assert_styles(context: &str, recorded: &[Row], drawn: &[Row], apart: &Apart) {
    let skipped = apart.skipped.map(|skipped| Regex::new(skipped).unwrap());
    let mut from = 0;
    let mut compared = 0;
    for row in recorded {
        if chrome(&row.text) || skipped.as_ref().is_some_and(|s| s.is_match(&row.text)) {
            continue;
        }
        let at = drawn[from..]
            .iter()
            .position(|drawn| drawn.text == row.text);
        let at = at.unwrap_or_else(|| {
            let shown: Vec<&str> = drawn[from..].iter().map(|row| row.text.as_str()).collect();
            panic!("{context}: no row {:?} in {shown:#?}", row.text)
        });
        let found = &drawn[from + at];
        from += at + 1;
        let cut = |row: &Row| {
            let mut row = row.clone();
            row.cells[..apart.from].fill(BTreeSet::new());
            row.runs(apart.dropped)
        };
        assert_eq!(cut(found), cut(row), "{context}: {:?}", row.text);
        compared += 1;
    }
    assert!(compared > 0, "{context}: no row to compare");
}

/// A shell on a screen of colour `level` that shows `transcript`.
fn showing(boot: &mut Boot, level: Level, transcript: Vec<Entry>) -> Shell<'_> {
    let mut shell = shell(boot, talk(chat(&[])).0);
    shell.conversation = shell.conversation.with_theme(Theme::at(level));
    shell.transcript = transcript.into();
    shell
}

fn bang(line: &str, output: &str) -> Entry {
    Entry::Shell {
        line: line.into(),
        result: output.lines().map(str::to_owned).collect(),
    }
}

/// `!` on the recording's file `name`.
fn cat(name: &str) -> Entry {
    bang(&format!("cat {name}"), &input(&["files", name]))
}

fn command(line: &str, output: &str, failed: bool) -> Entry {
    Entry::Group(vec![Folded {
        id: String::new(),
        kind: Kind::Command,
        path: None,
        failed,
        detail: Some((
            format!("● Bash({line})"),
            output.lines().map(str::to_owned).collect(),
        )),
    }])
}

const NONE: Apart = Apart {
    dropped: &[],
    from: 0,
    skipped: None,
};

/// The classic renderer draws the '⎿' and its rows' line numbers and counts plain.
const CLASSIC: Apart = Apart {
    dropped: &["fg=#999999"],
    from: 5,
    skipped: Some(r"… \+"),
};

/// AC2 and AC3: every attribute, the colours over a wrap and a line end, the sequences that are
/// cut, long or in another form, the output of the last command and of one before it.
#[test]
fn a_shell_commands_output_takes_its_own_colours() {
    let entries = [
        cat("attrs.txt"),
        cat("spans.txt"),
        cat("edges.txt"),
        bang("cat attrs.txt; (exit 3)", &input(&["files", "attrs.txt"])),
    ];
    for (count, step) in [(1, "attrs"), (2, "spans"), (3, "edges"), (4, "failed")] {
        let mut boot = Boot::default();
        let mut shell = showing(&mut boot, Level::TrueColour, entries[..count].to_vec());
        // Ryuzi draws a failed command's output without the error colour.
        let dropped = ["fg=#ff6b80"];
        let whole = Apart {
            dropped: &dropped,
            ..NONE
        };
        let rows = full(&shell, 200);
        assert_styles(step, &recorded("bang-full", step), &rows, &whole);
        // The classic renderer prints the output of an earlier command whole, whose rows are five
        // cells wider than those of the comparator's preview.
        let both = ["fg=#ff6b80", "fg=#999999"];
        let apart = Apart {
            dropped: &both,
            skipped: Some(match step {
                "edges" => r"… \+|s02 ",
                _ => r"… \+",
            }),
            ..CLASSIC
        };
        let rows = classic(&mut shell);
        assert_styles(step, &recorded("bang-classic", step), &rows, &apart);
    }
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, entries.to_vec());
    shell.key(Key::CtrlO);
    let apart = Apart {
        dropped: &["fg=#ff6b80", "fg=#999999"],
        ..NONE
    };
    let detail = recorded("bang-full", "detail");
    assert_styles("detail", &detail, &full(&shell, 200), &apart);
}

/// AC2, bang-classic: the classic renderer prints a command once it ended, with what it printed. Until
/// then the command stands in the frame that the next one replaces.
#[test]
fn the_classic_renderer_prints_a_command_at_its_end() {
    let mut boot = Boot::default();
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        vec![text("Seen.")],
        allow_bash(),
        Some(("red", release.clone())),
        places,
        vec![("red".into(), b"a \x1b[31mred\x1b[0m word\n".to_vec())],
    );
    shell.conversation = shell.conversation.with_theme(Theme::at(Level::TrueColour));
    shell.composer.classic = true;
    let mut drawing: Drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    let mut draw = |shell: &mut Shell| {
        let mut drawn = (Vec::new(), Vec::new());
        shell
            .draw_with(
                &mut drawing,
                || Ok((WIDTH, HEIGHT)),
                |_, printed, rows| {
                    drawn = (printed.to_vec(), rows.to_vec());
                    Ok(())
                },
            )
            .unwrap();
        drawn
    };
    shell.enter("!red");
    shell.wait(|_| record.ran() == ["red"]);
    let (printed, frame) = draw(&mut shell);
    assert_eq!(printed, Vec::<String>::new());
    assert_eq!(frame[..3], ["! red", "  ⎿ \u{a0}Running…", ""]);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
    let (printed, frame) = draw(&mut shell);
    let red = "  ⎿ \u{a0}a \x1b[0m\x1b[38;5;1mred\x1b[0m word";
    assert_eq!(printed[..3], ["! red", red, ""]);
    assert!(!frame.iter().any(|row| row.starts_with("! ")), "{frame:#?}");
}

/// AC3: a colour that is never reset goes to the end of its own output, the row that counts the
/// lines left out included, and into neither the next entry nor the draft or the footer.
#[test]
fn a_colour_never_reset_ends_with_its_output() {
    let entries = || {
        vec![
            cat("open.txt"),
            Entry::reply("OPEN-ANSWER-1".into()),
            bang("echo after", "after\n"),
            Entry::reply("OPEN-ANSWER-2".into()),
        ]
    };
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, entries());
    for c in "a draft".chars() {
        shell.key(Key::Char(c));
    }
    let rows = full(&shell, 40);
    assert_styles("open", &recorded("open-full", "draft"), &rows, &NONE);
    let inline = classic(&mut shell);
    assert_styles(
        "open",
        &recorded("open-classic", "draft"),
        &inline,
        &CLASSIC,
    );
    for rows in [rows, inline] {
        let mine = rows.iter().filter(|row| {
            let runs = row.runs(&[]);
            runs.iter().any(|run| run.ends_with("fg=5"))
        });
        let texts: Vec<&str> = mine.map(|row| row.text.as_str()).collect();
        assert_eq!(texts, ["  ⎿  o01 [never", "     o02 reset"]);
    }

    // The classic renderer prints the output of an earlier command whole.
    let entries = vec![
        cat("late.txt"),
        cat("early.txt"),
        bang("echo after", "after\n"),
    ];
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, entries);
    let rows = full(&shell, 60);
    assert_styles("fold", &recorded("fold-full", "after"), &rows, &NONE);
    let inline = classic(&mut shell);
    let screen = recorded("fold-classic", "after");
    assert_styles("fold", &screen, &inline, &CLASSIC);
}

/// AC2: a Bash result that succeeded, where a renderer shows it, and one that failed, which keeps
/// the error's look alone.
#[test]
fn a_bash_result_takes_its_own_colours_and_an_error_none() {
    let all = || command("sed -n p all.txt", &input(&["files", "all.txt"]), false);
    let entries = vec![
        all(),
        command("sed -n p early.txt", &input(&["files", "early.txt"]), false),
        command(
            "sed -n p open.txt; (exit 3)",
            &format!("Error: Exit code 3\n{}", input(&["files", "open.txt"])),
            true,
        ),
    ];
    // Ryuzi breaks a word longer than the row five cells later than the comparator's Bash result.
    let broken = r"s02 |027x028";
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, entries);
    for (step, dropped) in [("long", &["dim"][..]), ("fail", &["fg=#ff6b80", "dim"])] {
        let dropped = [dropped, &["fg=#999999"]].concat();
        let apart = Apart {
            dropped: &dropped,
            from: 5,
            skipped: Some(r"… \+20"),
        };
        // The count row of the long output goes on in its colour.
        let rows = classic(&mut shell);
        let mut recorded = recorded("bash-classic", step);
        for row in &mut recorded {
            row.cells.iter_mut().for_each(|cell| {
                cell.remove("dim");
            });
        }
        assert_styles(step, &recorded, &without(&rows, "dim"), &apart);
    }
    shell.key(Key::CtrlO);
    let rows = full(&shell, 200);
    let apart = Apart {
        dropped: &["fg=#999999"],
        skipped: Some(broken),
        ..NONE
    };
    let detail = recorded("bash-full", "run-detail");
    assert_styles("run-detail", &detail, &rows, &apart);
    let detail = recorded("bash-full", "fail-detail");
    assert_styles("fail-detail", &detail, &rows, &apart);
    let apart = Apart {
        skipped: Some(broken),
        ..CLASSIC
    };
    // The classic renderer draws the last rows of the detailed transcript.
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, vec![all()]);
    shell.key(Key::CtrlO);
    let rows = classic(&mut shell);
    let detail = recorded("bash-classic", "run-detail");
    assert_styles("run-detail", &detail, &rows, &apart);
}

fn without(rows: &[Row], attribute: &str) -> Vec<Row> {
    let mut rows = rows.to_vec();
    for cell in rows.iter_mut().flat_map(|row| &mut row.cells) {
        cell.remove(attribute);
    }
    rows
}

/// The shell after the recording's writes and edits, each allowed.
#[cfg(windows)]
fn changed(boot: &mut Boot, level: Level, calls: Vec<Content>) -> Shell<'_> {
    let count = calls.len();
    let turns = calls
        .into_iter()
        .flat_map(|call| [vec![call], text("DONE")]);
    let (mut shell, _) = edit_shell(boot, turns.collect());
    shell.conversation = shell.conversation.with_theme(Theme::at(level));
    for _ in 0..count {
        shell.enter("Go.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        shell.key(Key::Char('1'));
        shell.wait(|shell| !shell.conversation.busy());
    }
    shell
}

#[cfg(windows)]
fn write(name: &str) -> Content {
    let file = name.rsplit(' ').next().unwrap();
    let path = format!(r"D:\p\ws\{file}");
    write_call(&format!("w-{name}"), &path, &input(&["writes", name]))
}

#[cfg(windows)]
fn edit(name: &str) -> Content {
    let old = input(&["edits", name, "old_string"]);
    let new = input(&["edits", name, "new_string"]);
    edit_call(&format!("e-{name}"), r"D:\p\ws\diff.txt", &old, &new, None)
}

/// The rows on which the comparator's diff renderer reads a cut or unknown sequence on as further
/// codes, whose bold and blink then go on into the next row's line number. A line that wraps in
/// the comparator is one row here.
#[cfg(windows)]
const RAW: &str = r"\+(e02|e03|e04) |s01|wide";

/// The classic renderer draws an Edit's rows without their backgrounds and colours.
#[cfg(windows)]
const CHANGE: [&str; 11] = [
    "fg=#999999",
    "fg=#dc5a5a",
    "fg=#50c850",
    "fg=#f8f8f2",
    "bg=#022800",
    "bg=#3d0100",
    "fg=77",
    "fg=167",
    "fg=231",
    "bg=22",
    "bg=52",
];

/// AC2 and AC3: each row of a file change on its own, over the row's own look.
#[test]
#[cfg(windows)]
fn the_rows_of_a_file_change_take_their_own_colours() {
    for (group, calls, steps) in [
        (
            "files",
            vec![
                write("attrs-new.txt"),
                write("spans-new.txt"),
                write("diff.txt"),
                edit("files 1"),
                edit("files 2"),
            ],
            &["write", "write-spans", "seed", "edit", "word"][..],
        ),
        (
            "fileedges",
            vec![write("edges-new.txt"), write("diff.txt"), edit("fileedges")],
            &["write", "edit"],
        ),
    ] {
        let mut boot = Boot::default();
        let mut shell = changed(&mut boot, Level::TrueColour, calls);
        let rows = full(&shell, 200);
        let inline = classic(&mut shell);
        for step in steps {
            let edited = matches!(*step, "edit" | "word");
            // The comparator counts a sequence's characters where it wraps a Write's rows.
            // The line number after a wrapped row is not dim here.
            let apart = Apart {
                dropped: match *step {
                    "write-spans" | "seed" => &["dim"],
                    _ => &[],
                },
                skipped: Some(if edited { RAW } else { "s01|wide" }),
                ..NONE
            };
            let context = format!("{group}-full {step}");
            let screen = recorded(&format!("{group}-full"), step);
            assert_styles(&context, &screen, &rows, &apart);
            let apart = Apart {
                dropped: &CHANGE,
                from: if edited { 10 } else { 8 },
                skipped: apart.skipped,
            };
            let context = format!("{group}-classic {step}");
            let screen = recorded(&format!("{group}-classic"), step);
            assert_styles(&context, &screen, &inline, &apart);
        }
        if group == "files" {
            // The first row of the long lines has their colour.
            for (from, to, rows, text) in [
                (13, 113, &rows, "3 s01 [wide01"),
                (13, 113, &inline, "3 s01 [wide01"),
                (15, 113, &rows, "+s01 [wide01"),
                (15, 113, &inline, "+s01 [wide01"),
            ] {
                let row = rows.iter().find(|row| row.text.contains(text)).unwrap();
                let red = |cell: &BTreeSet<String>| cell.contains("fg=1");
                let blank = |x: usize| row.text.chars().nth(x) == Some(' ');
                let all = (from..to).all(|x| red(&row.cells[x]) || blank(x));
                assert!(all, "{:?}", row.runs(&[]));
            }
        }
    }
}

/// The attributes a reply's Markdown gives, which Ryuzi draws in part.
const MARKDOWN: [&str; 4] = ["bold", "dim", "italic", "underline"];

/// AC2 and AC3: a reply's text, its Markdown and its blocks, and what follows it.
#[test]
fn a_reply_takes_its_own_colours() {
    let reply = |name: &str| Entry::reply(input(&["replies", name]));
    let names = ["attrs", "spans", "markdown", "edges", "open", "after"];
    let mut boot = Boot::default();
    let entries = names.map(reply).to_vec();
    let mut shell = showing(&mut boot, Level::TrueColour, entries);
    let rows = full(&shell, 300);
    let inline = classic(&mut shell);
    for step in names {
        let apart = Apart {
            dropped: if step == "markdown" { &MARKDOWN } else { &[] },
            ..NONE
        };
        // The rows of the markdown step are above the next one's.
        let apart = Apart {
            skipped: (step == "edges").then_some(r"m\d\d|│|[┌├└]"),
            ..apart
        };
        let context = format!("reply-full {step}");
        assert_styles(&context, &recorded("reply-full", step), &rows, &apart);
        let context = format!("reply-classic {step}");
        assert_styles(&context, &recorded("reply-classic", step), &inline, &apart);
    }
    let mut boot = Boot::default();
    let mut shell = showing(&mut boot, Level::TrueColour, vec![reply("blocks")]);
    let apart = Apart {
        dropped: &MARKDOWN,
        ..NONE
    };
    let screen = recorded("blocks-full", "blocks");
    assert_styles("blocks-full", &screen, &full(&shell, 60), &apart);
    let screen = recorded("blocks-classic", "blocks");
    assert_styles("blocks-classic", &screen, &classic(&mut shell), &apart);
}

/// AC3: where a sequence stands on a line of its own or before a sign of Markdown, the rows below
/// it keep their own colours in both renderers.
#[test]
fn a_reply_keeps_its_colours_below_a_row_laid_out_in_another_way() {
    let end = "\n\nafter \x1b[31mred\x1b[0m end";
    for (reply, text, run) in [
        (format!("one\n\x1b[0m{end}"), "  after red end", "8-11 fg=1"),
        (
            "one\n\x1b[0m\n\n\x1b[31msame\x1b[0m\nsame".to_owned(),
            "  same",
            "2-6 fg=1",
        ),
        (
            format!("\x1b[32m| a | b |\n|---|---|\n| c | d |\x1b[0m{end}"),
            "  after red end",
            "8-11 fg=1",
        ),
        (
            format!("\x1b[32m```\ncode\n\nmore\n```\x1b[0m{end}"),
            "  after red end",
            "8-11 fg=1",
        ),
        (
            format!("\x1b[32m* a\n* b\n\n  c\x1b[0m{end}"),
            "  after red end",
            "8-11 fg=1",
        ),
    ] {
        let mut boot = Boot::default();
        let entries = vec![Entry::reply(reply.clone())];
        let mut shell = showing(&mut boot, Level::TrueColour, entries);
        for rows in [full(&shell, 60), classic(&mut shell)] {
            let red = |row: &&Row| row.runs(&[]).iter().any(|run| run.ends_with("fg=1"));
            let found: Vec<(&str, Vec<String>)> = rows
                .iter()
                .filter(red)
                .map(|row| (row.text.as_str(), row.runs(&[])))
                .collect();
            let shown: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();
            assert_eq!(
                found,
                [(text, vec![run.to_owned()])],
                "{reply:?} {shown:#?}"
            );
        }
    }
}

/// Above a prompt the screen's first row stays blank where only the last row of an entry fits, and
/// the colours of that row show on no blank cell, in the detailed transcript as in the other.
#[test]
fn a_row_left_blank_above_a_prompt_takes_no_colour() {
    for detailed in [false, true] {
        let mut boot = Boot::default();
        let call = bash_call("ask", "mkdir marker", "Create marker");
        let turns = vec![vec![call], text("Done.")];
        let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
        shell.conversation = shell.conversation.with_theme(Theme::at(Level::TrueColour));
        shell.transcript = vec![
            bang("one", "above\n\x1b[44mblue words\x1b[0m\n"),
            bang("two", "below\n"),
        ]
        .into();
        shell.enter("Go.");
        if detailed {
            shell.key(Key::CtrlO);
        }
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        assert_eq!(shell.conversation.detailed(), detailed);
        let (mut blue, mut blank) = (0, 0);
        for height in 5..50 {
            let rows = full(&shell, height);
            let own = |row: &&Row| row.runs(&[]).iter().any(|run| run.ends_with("bg=4"));
            let own = rows.iter().filter(own).map(|row| row.text.as_str());
            let own: Vec<&str> = own.collect();
            assert!(!own.contains(&""), "{detailed} {height}: {rows:#?}");
            blue += usize::from(own == ["     blue words"]);
            // The row between the two entries is blank too.
            let left = rows[0].text.is_empty() && rows[1].text.is_empty();
            blank += usize::from(left && rows[2].text.starts_with("! two"));
        }
        assert!(blue > 0 && blank == 1, "{detailed}: {blue} {blank}");
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// The hint of a scrolled view and the prompt pinned over it keep their look, and the cells beside
/// the hint the text's.
#[test]
fn a_scrolled_view_keeps_the_colours_beside_its_hint() {
    let mut boot = Boot::default();
    let entries = vec![
        Entry::Submitted {
            line: "Long.".into(),
            result: vec![],
        },
        Entry::reply(input(&["replies", "scroll"])),
        Entry::Row("✻ Worked for 0s · done 9:38 PM".into()),
    ];
    let mut shell = showing(&mut boot, Level::TrueColour, entries);
    shell.screen();
    for _ in 0..2 {
        shell.input(keys::Input::Key(Key::PageUp), Instant::now(), WIDTH, HEIGHT);
    }
    let screen = recorded("scroll-full", "up-again");
    let rows = full(&shell, HEIGHT);
    assert_styles("scroll", &screen, &rows, &NONE);
    // The prompt pinned over a blue row. Its pointer is another ticket's.
    let apart = ["fg=#999999", "fg=#ffffff"];
    assert_eq!(rows[0].text, screen[0].text);
    assert_eq!(rows[0].runs(&apart), screen[0].runs(&apart));
}

/// AC5: under NO_COLOR a command's output, a file's rows and a reply keep the inverse cells alone,
/// and an Edit's rows, which ignore the variable, their colours from the 256-colour palette.
#[test]
fn without_colours_only_inverse_stays() {
    let mut boot = Boot::default();
    let entries = vec![cat("attrs.txt"), cat("spans.txt")];
    let mut shell = showing(&mut boot, Level::None, entries);
    let screen = recorded("mono-full", "spans");
    assert_styles("mono-full", &screen, &full(&shell, 100), &NONE);
    let screen = recorded("mono-classic", "spans");
    assert_styles("mono-classic", &screen, &classic(&mut shell), &CLASSIC);

    let mut boot = Boot::default();
    let entries =
        ["attrs", "spans", "markdown"].map(|name| Entry::reply(input(&["replies", name])));
    let mut shell = showing(&mut boot, Level::None, entries.to_vec());
    let (rows, inline) = (full(&shell, 200), classic(&mut shell));
    for step in ["attrs", "spans", "markdown"] {
        let context = format!("monoreply {step}");
        assert_styles(&context, &recorded("monoreply-full", step), &rows, &NONE);
        assert_styles(
            &context,
            &recorded("monoreply-classic", step),
            &inline,
            &NONE,
        );
    }
}

#[test]
#[cfg(windows)]
fn without_colours_an_edits_rows_keep_theirs() {
    for (group, calls) in [
        (
            "monofiles",
            vec![write("attrs-new.txt"), write("diff.txt"), edit("files 1")],
        ),
        ("monofileedges", vec![write("diff.txt"), edit("fileedges")]),
    ] {
        let mut boot = Boot::default();
        let mut shell = changed(&mut boot, Level::None, calls);
        let (rows, inline) = (full(&shell, 200), classic(&mut shell));
        if group == "monofiles" {
            let screen = recorded("monofiles-full", "write");
            assert_styles("monofiles-full write", &screen, &rows, &NONE);
            let screen = recorded("monofiles-classic", "write");
            assert_styles("monofiles-classic write", &screen, &inline, &NONE);
        }
        // Here the leak goes on into e05.
        let raw = format!("{RAW}|e05 ");
        let apart = Apart {
            skipped: Some(&raw),
            ..NONE
        };
        let screen = recorded(&format!("{group}-full"), "edit");
        assert_styles(&format!("{group}-full"), &screen, &rows, &apart);
        let apart = Apart {
            dropped: &CHANGE,
            from: 10,
            ..apart
        };
        let screen = recorded(&format!("{group}-classic"), "edit");
        assert_styles(&format!("{group}-classic"), &screen, &inline, &apart);
    }
}

/// A true colour goes to the 256-colour palette where the terminal has no more, an Edit's by the
/// Edit renderer's own rule.
#[test]
#[cfg(windows)]
fn own_colours_follow_the_terminals_palette() {
    let mut boot = Boot::default();
    let entries = vec![cat("attrs.txt"), Entry::reply(input(&["replies", "level"]))];
    let mut shell = showing(&mut boot, Level::Palette256, entries);
    let grey = ["fg=246"];
    let apart = Apart {
        dropped: &grey,
        ..NONE
    };
    let (rows, inline) = (full(&shell, 100), classic(&mut shell));
    for (step, rows, case) in [
        ("attrs", &rows, "level-full"),
        ("reply", &rows, "level-full"),
        ("attrs", &inline, "level-classic"),
        ("reply", &inline, "level-classic"),
    ] {
        assert_styles(
            &format!("{case} {step}"),
            &recorded(case, step),
            rows,
            &apart,
        );
    }
    let mut boot = Boot::default();
    let calls = vec![write("level diff.txt"), edit("level")];
    let mut shell = changed(&mut boot, Level::Palette256, calls);
    let (rows, inline) = (full(&shell, 100), classic(&mut shell));
    let below = |screen: Vec<Row>| -> Vec<Row> {
        let first = screen
            .iter()
            .position(|row| row.text.starts_with("● Update"));
        screen[first.unwrap()..].to_vec()
    };
    let screen = below(recorded("level-full", "edit"));
    assert_styles("level-full edit", &screen, &rows, &apart);
    let apart = Apart {
        dropped: &CHANGE,
        from: 10,
        skipped: None,
    };
    let screen = below(recorded("level-classic", "edit"));
    assert_styles("level-classic edit", &screen, &inline, &apart);
}

/// AC2: the red text of the recording of ticket 113.
#[test]
fn the_red_text_among_control_characters_is_red() {
    let fixture: Value = serde_json::from_str(CONTROLS).unwrap();
    let text = fixture["inputs"]["ctl.txt"].as_str().unwrap();
    let numbered = text.lines().zip(1..);
    let mut rows = vec![
        "● Write(new.txt)".to_owned(),
        "  ⎿ \u{a0}Wrote 16 lines to new.txt".to_owned(),
    ];
    rows.extend(numbered.map(|(line, number)| format!("{number:>8} {line}")));
    let written = Entry::FileChange {
        rows,
        path: "new.txt".into(),
        full: None,
        added: 16,
        removed: 0,
        edited: Default::default(),
    };
    for (case, step, entry) in [
        (
            "reply",
            "reply",
            Entry::reply(format!("REPLY-TOP\n\n{text}\nREPLY-BOTTOM")),
        ),
        (
            "bash",
            "run-detail",
            command("sed -n p ctl.txt", text, false),
        ),
        ("bang", "exit0", bang("cat ctl.txt", text)),
        ("files", "written", written),
    ] {
        let mut boot = Boot::default();
        let mut shell = showing(&mut boot, Level::TrueColour, vec![entry]);
        shell.key(Key::CtrlO);
        let shown = [full(&shell, 200), classic(&mut shell)];
        for (renderer, rows) in ["full", "classic"].into_iter().zip(&shown) {
            let case = format!("{case}-{renderer}");
            let steps = fixture["cases"][&case]["steps"].as_array().unwrap();
            let found = steps.iter().find(|s| s["label"] == step);
            let screen = found.unwrap_or_else(|| {
                let labels: Vec<_> = steps.iter().map(|s| &s["label"]).collect();
                panic!("{case}: {step} is none of {labels:?}")
            });
            let (at, text) = screen["rows"]
                .as_object()
                .unwrap()
                .iter()
                .find(|(_, text)| text.as_str().unwrap().contains(" k03 sgr["))
                .unwrap();
            let at: u64 = at.parse().unwrap();
            let red: Vec<String> = screen["styles"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|run| run[0] == at && run[3] == "fg=1")
                .map(|run| format!("{}-{} fg=1", run[1], run[2]))
                .collect();
            assert_eq!(red.len(), 1, "{case}: {screen}");
            let row = rows.iter().find(|row| row.text == *text).unwrap();
            let own = row.runs(&["fg=#999999", "dim"]);
            assert_eq!(own, red, "{case}: {}", row.text);
        }
    }
}

/// AC5: a copy of the screen and the screen reader's lines hold the text alone.
#[test]
fn a_copy_and_the_screen_reader_hold_no_own_colour() {
    use super::reader;
    let mut boot = Boot::default();
    let entries = vec![
        cat("spans.txt"),
        Entry::reply(input(&["replies", "blocks"])),
    ];
    let mut shell = showing(&mut boot, Level::TrueColour, entries);
    shell.screen();
    shell.selection.copy_on_select = Some(false);
    for raw in ["\x1b[<0;1;1M", "\x1b[<32;120;40M\x1b[<0;120;40m"] {
        for input in keys::Parser::default().push(raw) {
            shell.input(input, Instant::now(), WIDTH, HEIGHT);
        }
    }
    let copied = shell.selected_text();
    assert!(copied.contains("b04 item open"), "{copied:?}");
    let found = copied.chars().find(|c| c.is_control() && *c != '\n');
    assert_eq!(found, None, "{copied:?}");

    let mut boot = Boot::default();
    let entries = vec![cat("attrs.txt"), cat("spans.txt")];
    let shell = showing(&mut boot, Level::TrueColour, entries);
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    let (lines, _) = reader::lines(&frame, &reader::Extra::default(), WIDTH);
    for row in recorded("bang-reader", "spans") {
        // A reader's line is not wrapped.
        let whole = row.text.chars().count() < 100;
        if row.text.contains(" [") && !row.text.starts_with('!') && whole {
            assert!(lines.contains(&row.text), "{:?} in {lines:#?}", row.text);
            assert!(row.runs(&[]).is_empty(), "{:?}", row.runs(&[]));
        }
    }
    let found = lines
        .iter()
        .flat_map(|line| line.chars())
        .find(|c| c.is_control());
    assert_eq!(found, None, "{lines:#?}");
}

/// AC5: a colour changes no row, only cells: the rows of a text with its sequences are those of
/// the text without them.
#[test]
fn own_colours_change_no_row() {
    let sequences = Regex::new(r"\x1b\[[0-9;:]*m").unwrap();
    let inputs = fixture()["inputs"].clone();
    let texts: Vec<String> = ["files", "replies"]
        .iter()
        .flat_map(|group| inputs[group].as_object().unwrap().values().cloned())
        .map(|text| text.as_str().unwrap().to_owned())
        .collect();
    for text in &texts {
        // Only these are colour sequences in a reply as in an output.
        let text = text.replace("\x1b[31 m", "").replace("\x1b[>31m", "");
        let text = text.replace("\x1b[?31m", "");
        let bare = sequences.replace_all(&text, "").into_owned();
        for level in [Level::None, Level::TrueColour] {
            let mut boot = Boot::default();
            let mut texts = |text: &str| {
                let entries = vec![
                    bang("one", text),
                    bang("two", text),
                    command("three", text, false),
                    Entry::reply(text.to_owned()),
                ];
                let mut shell = showing(&mut boot, level, entries);
                let mut rows = Vec::new();
                for _ in 0..2 {
                    rows.extend(full(&shell, 400));
                    rows.extend(classic(&mut shell));
                    shell.key(Key::CtrlO);
                }
                rows.into_iter().map(|row| row.text).collect::<Vec<_>>()
            };
            assert_eq!(texts(&text), texts(&bare), "{text:?}");
        }
    }
}
