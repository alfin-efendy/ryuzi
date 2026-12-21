//! Mermaid fences on the reply paths (R82, R83 and R86; ticket 90): the fullscreen frame, the
//! classic renderer and a reply's rows show what [`mermaid::shown`] makes of a reply at the
//! screen's columns, the screen-reader mode reads the original and the Session keeps it. Most
//! drawings here are the ones the reference drew (fixtures/terminal/mermaid-fences-120x40.json,
//! `seed-*` and `more-*`), supplied through [`mermaid::controlled`]; since ticket 93 Ryuzi's own
//! flowchart draws the simple ones too (`the_flowchart_draws_the_recorded_simple_paths`), and
//! ticket 91's tests draw the sequence diagram itself.

use std::cell::RefCell;
use std::rc::Rc;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use serde_json::Value;

use super::super::draft::Draft;
use super::super::mermaid::{self, Diagram, Kind};
use super::super::reader;
use super::super::theme::{Colours, Level, Theme};
use super::super::view::{self, DraftView, Entry, Frame, COMMAND};
use super::*;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/mermaid-fences-120x40.json"
    ))
    .unwrap()
}

/// One recorded reply: the reply streamed, its visible rows and each row's cells' attributes.
struct Recorded {
    reply: String,
    rows: Vec<String>,
    cells: Vec<Vec<String>>,
}

/// The reply of `case` in the recorded launch `launch`, its block found by pairing the launch's
/// block keys with its input list in order.
fn recorded(launch: &str, case: &str) -> Recorded {
    let fixture = fixture();
    let expected = &fixture["expected"][launch];
    let inputs = fixture["inputs"][expected["inputs"].as_str().unwrap()]
        .as_array()
        .unwrap();
    let at = inputs
        .iter()
        .position(|input| input["case"] == case)
        .unwrap_or_else(|| panic!("{launch}: no {case}"));
    let block = &fixture["blocks"][expected["blocks"][at].as_str().unwrap()];
    let rows: Vec<String> = block["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            row.as_str()
                .unwrap()
                .replace("claude: ", &format!("{COMMAND}: "))
        })
        .collect();
    let mut cells = vec![vec![String::new(); size(launch).0.into()]; rows.len()];
    for run in block["styles"].as_array().unwrap() {
        let row = run[0].as_u64().unwrap() as usize;
        let (from, to) = (run[1].as_u64().unwrap(), run[2].as_u64().unwrap());
        cells[row][from as usize..to as usize].fill(run[3].as_str().unwrap().to_owned());
    }
    Recorded {
        reply: inputs[at]["reply"].as_str().unwrap().to_owned(),
        rows,
        cells,
    }
}

/// The screen of a recorded launch: 80x24 for a name ending in `-80`, else 120x40.
fn size(launch: &str) -> (u16, u16) {
    match launch.ends_with("-80") {
        true => (80, 24),
        false => (120, 40),
    }
}

/// The drawings the fullscreen recording shows for `case`, in order: the rows after each label up to
/// the blank row after them, less the reply's two-cell margin.
fn drawn_in(case: &str) -> Vec<Diagram> {
    let launch = if case == "twice" {
        "more-full-120"
    } else {
        "seed-full-120"
    };
    let rows = recorded(launch, case).rows;
    let mut drawings = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let kind = match row.trim() {
            "mermaid · flowchart" => Kind::Flowchart,
            "mermaid · sequence diagram" => Kind::Sequence,
            _ => continue,
        };
        let rows = rows[at + 1..]
            .iter()
            .take_while(|row| !row.is_empty())
            .map(|row| row[2..].to_owned())
            .collect();
        drawings.push(Diagram { kind, rows });
    }
    drawings
}

/// The reference's drawing of each fence the recordings drew, found by the fence's statements;
/// every other fence declines, as the `pie` of `mixed` does.
fn reference_drawings() -> impl Fn(&[String], usize) -> Option<Diagram> {
    let statements = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect();
    let pair = drawn_in("pair");
    let twice = drawn_in("twice");
    let known: Vec<(Vec<String>, Diagram)> = vec![
        (
            statements(&["flowchart LR", "A --> B"]),
            drawn_in("flow")[0].clone(),
        ),
        (
            statements(&["graph LR", "A --> B"]),
            drawn_in("list")[0].clone(),
        ),
        (statements(&["graph LR", "X --> Y"]), pair[0].clone()),
        (statements(&["graph LR", "A"]), twice[0].clone()),
        (statements(&["flowchart RL", "B --> C"]), twice[1].clone()),
        (
            statements(&["sequenceDiagram", "C-->>D: go"]),
            pair[1].clone(),
        ),
    ];
    move |statements: &[String], _: usize| {
        known
            .iter()
            .find(|(known, _)| known == statements)
            .map(|(_, drawing)| drawing.clone())
    }
}

/// The dark theme's colours at true colour, as the recordings ran.
fn dark() -> Colours {
    let mut colours = Theme::from_environment(Some("dark".to_owned())).colours(None);
    colours.level = Level::TrueColour;
    colours
}

/// The fullscreen frame of a transcript of `reply` alone on a `columns` by `height` screen,
/// highlighting off when `plain`.
fn fullscreen(reply: &str, (columns, height): (u16, u16), plain: bool) -> Buffer {
    let transcript = [Entry::reply(reply.to_owned())];
    let frame = Frame {
        transcript: &transcript,
        colours: dark(),
        plain_code: plain,
        draft: DraftView::new(&Draft::default(), usize::from(columns)),
        ..Default::default()
    };
    let area = Rect::new(0, 0, columns, height);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

fn buffer_row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_owned())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// A cell's attributes as the recordings name them, including spaces.
fn attributes(buf: &Buffer, x: u16, y: u16) -> String {
    let cell = &buf[(x, y)];
    let colour = |side: &str, colour: Color| match colour {
        Color::Rgb(r, g, b) => Some(format!("{side}=#{r:02x}{g:02x}{b:02x}")),
        Color::Indexed(index) => Some(format!("{side}={index}")),
        Color::Reset => None,
        other => panic!("unexpected {side} colour {other:?}"),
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
        (Modifier::CROSSED_OUT, "strikethrough"),
    ] {
        if cell.modifier.contains(modifier) {
            out.push(name.to_owned());
        }
    }
    out.sort();
    out.join(",")
}

/// `case` of `launch` drawn by the fullscreen frame: the recorded visible rows, aligned on their
/// last row (a clipped recording shows only the end of the reply), and every cell's attributes.
fn assert_fullscreen(launch: &str, case: &str, plain: bool) {
    assert_fullscreen_rows(launch, case, recorded(launch, case), plain);
}

/// The recorded rows of `recorded` from its row `label` on: a drawing's part of a reply,
/// aligned on its own.
fn from_label(mut recorded: Recorded, label: &str) -> Recorded {
    let at = recorded
        .rows
        .iter()
        .position(|row| row == label)
        .unwrap_or_else(|| panic!("no {label:?} in {:#?}", recorded.rows));
    recorded.rows.drain(..at);
    recorded.cells.drain(..at);
    recorded
}

fn assert_fullscreen_rows(launch: &str, case: &str, recorded: Recorded, plain: bool) {
    let size = size(launch);
    let buf = fullscreen(&recorded.reply, size, plain);
    let screen: Vec<String> = (0..size.1).map(|y| buffer_row(&buf, y)).collect();
    let last = screen
        .iter()
        .rposition(|row| row == recorded.rows.last().unwrap())
        .unwrap_or_else(|| panic!("{launch} {case}: {screen:#?}"));
    let first = last + 1 - recorded.rows.len();
    let mut kept_grey = Vec::new();
    for (offset, (row, cells)) in recorded.rows.iter().zip(&recorded.cells).enumerate() {
        let y = u16::try_from(first + offset).unwrap();
        assert_eq!(
            screen[usize::from(y)],
            row.trim_end(),
            "{launch} {case} row {offset}: {screen:#?}"
        );
        for (x, cell) in cells.iter().enumerate() {
            let x = u16::try_from(x).unwrap();
            let actual = attributes(&buf, x, y);
            if matches!(
                (launch, case, offset, x),
                ("more-full-80", "mixed" | "notes", 0, 1) | ("more-full-80", "self", 1, 1)
            ) {
                // Conhost recorded white after the bullet in mixed and notes, and on the
                // blank row below the opening paragraph in self. Pin the frame's default
                // foreground here, including the blanks the exchange replays check by
                // background and inverse video only (R83).
                assert_eq!(cell, "fg=#ffffff");
                assert_eq!(actual, "");
            } else if (launch, case, offset, x) == ("more-full-80", "cycle", 1, 1) {
                // The blank row under the first paragraph, where conhost kept the white of an
                // earlier frame (R4); the frame leaves it default.
                assert_eq!(cell, "fg=#ffffff");
                assert_eq!(buf[(x, y)].symbol(), " ");
                assert_eq!(actual, "");
            } else if (launch, case, offset) == ("seed-full-120", "fit", 4) && cell == "fg=#999999"
            {
                // Blank cells of the recorded row where conhost kept the grey of an earlier
                // frame (R4); the frame leaves them default.
                assert_eq!(buf[(x, y)].symbol(), " ");
                assert_eq!(actual, "");
                kept_grey.push(x);
            } else {
                assert_eq!(actual, *cell, "{launch} {case} row {offset} column {x}");
            }
        }
    }
    if (launch, case) == ("seed-full-120", "fit") {
        let expected: Vec<u16> = [84, 90, 92].into_iter().chain(94..120).collect();
        assert_eq!(kept_grey, expected, "the 29 blank cells of fit row 4");
    }
}

/// The text and styles in a printed row of this recording. Every glyph here takes one cell.
fn classic_cells(row: &str, columns: usize) -> (String, Vec<&'static str>) {
    let mut text = String::new();
    let mut cells = Vec::new();
    let mut style = "";
    let mut rest = row;
    while !rest.is_empty() {
        let (run, next) = rest.split_once("\x1b[").unwrap_or((rest, ""));
        text.push_str(run);
        cells.extend(run.chars().map(|_| style));
        if next.is_empty() {
            break;
        }
        let (codes, tail) = next.split_once('m').unwrap();
        style = match codes {
            "0" => "",
            "2" => "dim",
            "38;2;255;255;255" => "fg=#ffffff",
            "38;5;12" => "fg=12",
            "38;5;2" => "fg=2",
            _ => panic!("unexpected SGR {codes:?} in {row:?}"),
        };
        rest = tail;
    }
    assert_eq!(style, "", "style left active in {row:?}");
    assert!(cells.len() <= columns);
    cells.resize(columns, "");
    (text, cells)
}

/// Compare the visible suffix and all its cells, including the spaces between dim words.
fn assert_classic(launch: &str, case: &str) {
    assert_classic_rows(launch, case, recorded(launch, case));
}

fn assert_classic_rows(launch: &str, case: &str, recorded: Recorded) {
    let columns = usize::from(size(launch).0);
    let printed = view::classic_reply_rows(&recorded.reply, columns, dark(), false);
    let first = printed.len() - recorded.rows.len();
    for (y, row) in printed[first..].iter().enumerate() {
        let (text, cells) = classic_cells(row, columns);
        assert_eq!(text.trim_end(), recorded.rows[y], "{launch} {case} row {y}");
        for (x, actual) in cells.into_iter().enumerate() {
            let expected = recorded.cells[y][x].as_str();
            // The printer resets after the bullet. Conhost retains a foreground here (R4).
            if (y, x, expected) == (0, 1, "fg=#d77757") && text.starts_with("● ") {
                assert_eq!(actual, "", "{launch} {case} space after the bullet");
            } else {
                assert_eq!(actual, expected, "{launch} {case} row {y} column {x}");
            }
        }
    }
}

/// AC1 of ticket 90: `list`, `pair` and `mixed` with the reference's drawings, in fullscreen at
/// both sizes. The drawing replaces its fence in order between the paragraphs, at the reply's
/// column even under a list item, the unsupported tilde fence of `mixed` stays source with its
/// capitals and the `txt` fence stays ordinary; each label is dim and the drawing's rows plain.
#[test]
fn the_fullscreen_frame_draws_the_recorded_list_pair_and_mixed() {
    mermaid::controlled(reference_drawings(), || {
        for launch in ["seed-full-120", "seed-full-80"] {
            for case in ["flow", "list", "pair"] {
                assert_fullscreen(launch, case, false);
            }
        }
        for launch in ["more-full-120", "more-full-80"] {
            assert_fullscreen(launch, "mixed", false);
            assert_fullscreen(launch, "twice", false);
        }
    });
}

#[test]
fn classic_keeps_the_recorded_spaces_in_repeated_flowchart_labels() {
    mermaid::controlled(reference_drawings(), || {
        for launch in ["more-classic-120", "more-classic-80"] {
            assert_classic(launch, "twice");
        }
    });
}

#[test]
fn exporting_a_drawable_reply_keeps_its_source_in_the_markdown_rows() {
    let flow = recorded("default-full-80", "flow");
    let entries = [Entry::reply(flow.reply)];
    mermaid::controlled(reference_drawings(), || {
        let exported = view::export("workspace", None, &entries, &Default::default());
        assert!(exported.ends_with(&flow.rows.join("\n")), "{exported}");
    });
}

/// AC2 of ticket 90: with highlighting off the label is still dim and the rows plain
/// (`Pt`, traced: no recording has highlighting off here). `mixed` is left out: its `txt` fence
/// names its language with highlighting off (R4).
#[test]
fn with_highlighting_off_the_label_is_still_dim_and_the_rows_plain() {
    mermaid::controlled(reference_drawings(), || {
        assert_fullscreen("seed-full-120", "pair", true);
        assert_fullscreen("seed-full-80", "list", true);
    });
}

/// AC1 of ticket 90: the classic renderer prints the same rows, at both sizes, each label dim.
#[test]
fn the_classic_renderer_prints_the_recorded_list_pair_and_mixed() {
    mermaid::controlled(reference_drawings(), || {
        for launch in ["seed-classic-120", "seed-classic-80"] {
            for case in ["flow", "list", "pair"] {
                assert_classic(launch, case);
            }
        }
        for launch in ["more-classic-120", "more-classic-80"] {
            assert_classic(launch, "mixed");
        }
    });
}

/// AC1 of ticket 93: Ryuzi's own flowchart, with no drawing supplied, draws `flow`, `list` and
/// `fit` (`seed-*`) and `twice`, `edge`, `over` and `mixed` (`more-*`) as recorded, in both renderers at
/// both sizes: the `list` drawing from column 2, the label of 80 Zs at 120 only, `edge` at
/// exactly the columns less two and `over`, one cell wider, as source.
#[test]
fn the_flowchart_draws_the_recorded_simple_paths() {
    for columns in [120, 80] {
        for case in ["flow", "list", "fit"] {
            assert_fullscreen(&format!("seed-full-{columns}"), case, false);
            assert_classic(&format!("seed-classic-{columns}"), case);
        }
        for case in ["twice", "edge", "over", "mixed"] {
            assert_fullscreen(&format!("more-full-{columns}"), case, false);
            assert_classic(&format!("more-classic-{columns}"), case);
        }
    }
}

/// AC1 of ticket 94: Ryuzi's own flowchart draws the split and join of `branch` (`seed-*`) and
/// the tighter spacing of `compact` (`more-*`) as recorded, in both renderers at both sizes, every
/// cell's style included.
#[test]
fn the_flowchart_draws_the_recorded_branch_and_compact_spacing() {
    for columns in [120, 80] {
        assert_fullscreen(&format!("seed-full-{columns}"), "branch", false);
        assert_classic(&format!("seed-classic-{columns}"), "branch");
        assert_fullscreen(&format!("more-full-{columns}"), "compact", false);
        assert_classic(&format!("more-classic-{columns}"), "compact");
    }
}

/// AC1 of ticket 95: Ryuzi's own flowchart draws the return path of `cycle` on the right and the
/// summary of `group` below its boxes (`more-*`) as recorded, in both renderers at both sizes,
/// every cell's style included; the classic `cycle` at 80 columns by its visible suffix.
#[test]
fn the_flowchart_draws_the_recorded_return_path_and_group_summary() {
    for columns in [120, 80] {
        for case in ["group", "cycle"] {
            assert_fullscreen(&format!("more-full-{columns}"), case, false);
            assert_classic(&format!("more-classic-{columns}"), case);
        }
    }
}

#[test]
fn reader_and_exports_keep_return_and_group_source() {
    for case in ["cycle", "group"] {
        let reply = recorded("more-full-120", case).reply;
        let source = reply.split("```").nth(1).unwrap().trim_end().to_owned();
        let transcript = [Entry::reply(reply)];
        let frame = Frame {
            transcript: &transcript,
            ..Default::default()
        };
        for columns in [80, 120] {
            let lines = reader::lines(&frame, &reader::Extra::default(), columns).0;
            assert!(lines.join("\n").contains(&source), "{case}: {lines:?}");
        }
        let exported = view::export("workspace", None, &transcript, &Default::default());
        let expected = source.replace('\n', "\n  ");
        assert!(exported.contains(&format!("  {expected}")), "{exported}");
    }
}

#[test]
fn the_reader_and_exports_keep_the_branch_source() {
    let source = recorded("default-full-80", "branch");
    let transcript = [Entry::reply(source.reply)];
    let exported = view::export("workspace", None, &transcript, &Default::default());
    assert!(exported.ends_with(&source.rows.join("\n")), "{exported}");

    let frame = Frame {
        transcript: &transcript,
        ..Default::default()
    };
    for columns in [80, 120] {
        let expected = recorded(&format!("seed-reader-{columns}"), "branch");
        let lines = reader::lines(&frame, &reader::Extra::default(), columns).0;
        assert!(
            lines
                .windows(expected.rows.len())
                .any(|rows| rows == expected.rows),
            "{lines:#?}"
        );
    }
}

/// AC1 of ticket 90 and 89's source cases, with the kinds as they are: the unsupported, malformed
/// and too wide fences and the ordinary control stay source in both renderers at both sizes.
#[test]
fn the_recorded_source_cases_stay_source_with_the_real_kinds() {
    for launch in ["seed-full-120", "seed-full-80"] {
        for case in ["unsupported", "malformed", "wide", "ordinary"] {
            assert_fullscreen(launch, case, false);
        }
    }
    for launch in ["seed-classic-120", "seed-classic-80"] {
        for case in ["unsupported", "malformed", "wide", "ordinary"] {
            assert_classic(launch, case);
        }
    }
}

/// The source baseline at the ordinary Markdown boundary (R82, D28): with every drawing declined,
/// each drawable fence shows as the fresh profile (`default-*`) and the `stock` control recorded
/// it, in both renderers at both sizes. It holds whatever the kinds draw, so it stays the source
/// baseline once tickets 91 and 93 draw on the screen.
#[test]
fn a_declined_drawing_leaves_the_source_the_fresh_profile_shows() {
    let drawable = [
        "flow", "sequence", "branch", "exchange", "fit", "list", "pair",
    ];
    mermaid::controlled(
        |_: &[String], _: usize| None,
        || {
            assert_fullscreen("stock", "flow", false);
            for launch in ["default-full-120", "default-full-80"] {
                for case in drawable {
                    assert_fullscreen(launch, case, false);
                }
            }
            for launch in ["default-classic-120", "default-classic-80"] {
                for case in drawable {
                    assert_classic(launch, case);
                }
            }
        },
    );
}

/// AC1 of ticket 90: a fence that declines between two that draw keeps its place, as a reply's
/// rows show it.
#[test]
fn a_declined_fence_between_two_drawn_ones_keeps_its_place() {
    let pair = recorded("seed-full-120", "pair");
    let unsupported = recorded("seed-full-120", "unsupported");
    let pie = "```mermaid\npie\n\"one\" : 1\n```";
    let reply = pair
        .reply
        .replacen("Between", &format!("Between\n\n{pie}\n\nAnd"), 1);
    let rows = mermaid::controlled(reference_drawings(), || Entry::reply(reply).rows(120));
    let mut expected: Vec<String> = pair.rows[..9].to_vec();
    expected.extend(unsupported.rows[2..6].iter().cloned());
    expected.push("  And".to_owned());
    expected.extend(pair.rows[8..].iter().cloned());
    let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
    assert_eq!(rows, expected);
}

/// The cells each drawing of `flow` and `list` is offered when `path` shows their replies, with
/// nothing kept from before: one call per fence, since a result is kept by its columns.
fn offered(path: impl Fn(&str)) -> Vec<usize> {
    let offered = Rc::new(RefCell::new(Vec::new()));
    let note = {
        let offered = Rc::clone(&offered);
        move |_: &[String], cells: usize| {
            offered.borrow_mut().push(cells);
            Some(Diagram {
                kind: Kind::Flowchart,
                rows: vec!["┌───┐".into(), "│ A │".into(), "└───┘".into()],
            })
        }
    };
    mermaid::controlled(note, || {
        for case in ["flow", "list"] {
            path(&recorded("seed-full-120", case).reply);
        }
    });
    let offered = offered.borrow().clone();
    offered
}

/// AC1 and AC3 of ticket 90: the fullscreen frame, a reply's rows and the classic renderer offer a
/// drawing the screen's columns less the margin and the fence's indent, so a fence that fits one
/// fits all three; the screen-reader mode asks for no drawing and reads the source.
#[test]
fn every_visual_path_offers_the_same_cells_and_the_reader_none() {
    let fullscreen_at = |size: (u16, u16)| {
        move |reply: &str| {
            fullscreen(reply, size, false);
        }
    };
    assert_eq!(offered(fullscreen_at((120, 40))), [118, 116]);
    assert_eq!(offered(fullscreen_at((80, 24))), [78, 76]);
    assert_eq!(
        offered(|reply| {
            Entry::reply(reply.to_owned()).rows(120);
        }),
        [118, 116]
    );
    assert_eq!(
        offered(|reply| {
            view::classic_reply_rows(reply, 120, dark(), false);
        }),
        [118, 116]
    );
    let read = recorded("seed-reader-120", "flow");
    let lines = RefCell::new(Vec::new());
    let asked = offered(|reply| {
        let transcript = [Entry::reply(reply.to_owned())];
        let frame = Frame {
            transcript: &transcript,
            ..Default::default()
        };
        lines
            .borrow_mut()
            .push(reader::lines(&frame, &reader::Extra::default(), 120).0);
    });
    assert!(asked.is_empty(), "{asked:?}");
    let lines = &lines.borrow()[0];
    let first = lines
        .iter()
        .position(|line| *line == read.rows[0])
        .unwrap_or_else(|| panic!("{lines:#?}"));
    assert_eq!(lines[first..first + read.rows.len()], read.rows[..]);
}

/// AC1 of ticket 90: a drawn reply leaves the Conversation History alone: the transcript keeps
/// the reply as written and the next request carries it unchanged (section 1's next-request
/// check).
#[test]
fn the_next_request_carries_the_reply_a_drawing_replaced() {
    let flow = recorded("seed-full-120", "flow");
    mermaid::controlled(reference_drawings(), || {
        let anthropic = anthropic()
            .replying(&[flow.reply.as_str(), "After follow-up"])
            .shared();
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&anthropic))).0);
        shell.login_recording("anthropic");
        shell.transcript.clear();
        shell.prompt("Show flow.");
        let screen = shell.screen();
        let at = screen
            .iter()
            .position(|row| *row == flow.rows[0])
            .unwrap_or_else(|| panic!("{screen:#?}"));
        assert_eq!(screen[at..at + flow.rows.len()], flow.rows[..]);
        assert!(shell
            .transcript
            .iter()
            .any(|entry| matches!(entry, Entry::Reply { text, .. } if *text == flow.reply)));
        shell.prompt("Show follow-up.");
        let requests = anthropic.requests();
        assert_eq!(requests.len(), 2);
        assert!(
            requests[1].messages.contains(&assistant(&flow.reply)),
            "{:#?}",
            requests[1].messages
        );
    });
}

/// Ticket 91, AC1 (R85, R86): with the real kinds, `sequence` takes the recorded rows and every
/// cell in the fullscreen frame and the classic renderer at 120x40 and 80x24.
#[test]
fn the_sequence_diagram_draws_the_recorded_rows() {
    for launch in ["seed-full-120", "seed-full-80"] {
        assert_fullscreen(launch, "sequence", false);
    }
    for launch in ["seed-classic-120", "seed-classic-80"] {
        assert_classic(launch, "sequence");
    }
}

/// Ticket 92, AC1 (R85): with the real kinds, `exchange` (`seed-*`) and `notes` and `self`
/// (`more-*`) take the recorded rows and every cell in the fullscreen frame and the classic
/// renderer at 120x40 and 80x24; where the recording is clipped, its visible suffix.
#[test]
fn the_exchange_notes_and_self_draw_the_recorded_rows() {
    for size in ["120", "80"] {
        assert_fullscreen(&format!("seed-full-{size}"), "exchange", false);
        assert_classic(&format!("seed-classic-{size}"), "exchange");
        for case in ["notes", "self"] {
            assert_fullscreen(&format!("more-full-{size}"), case, false);
            assert_classic(&format!("more-classic-{size}"), case);
        }
    }
}

#[test]
fn exporting_a_drawable_sequence_keeps_the_original_message() {
    let source = recorded("default-full-80", "sequence");
    let entries = [Entry::reply(source.reply)];
    let exported = view::export("workspace", None, &entries, &Default::default());
    assert!(exported.ends_with(&source.rows.join("\n")), "{exported}");
}

#[test]
fn reader_and_exports_keep_the_exchange_source() {
    for (launch, case) in [
        ("seed-full-120", "exchange"),
        ("more-full-120", "notes"),
        ("more-full-120", "self"),
    ] {
        let reply = recorded(launch, case).reply;
        let source = reply.split("```").nth(1).unwrap().trim_end().to_owned();
        let transcript = [Entry::reply(reply)];
        let frame = Frame {
            transcript: &transcript,
            ..Default::default()
        };
        let lines = reader::lines(&frame, &reader::Extra::default(), 120).0;
        assert!(lines.join("\n").contains(&source), "{case}: {lines:?}");
        let exported = view::export("workspace", None, &transcript, &Default::default());
        let expected = source.replace('\n', "\n  ");
        assert!(exported.contains(&format!("  {expected}")), "{exported}");
    }
}

/// The reference's flowchart of `pair` (ticket 93's) beside the real sequence diagram, or, when
/// `flowchart` is false, the flowchart declined.
fn real_sequence_diagrams(flowchart: bool) -> impl Fn(&[String], usize) -> Option<Diagram> {
    let pair = drawn_in("pair");
    move |statements: &[String], cells: usize| match statements.first().map(String::as_str) {
        Some("sequenceDiagram") => mermaid::diagram(statements, cells),
        _ if flowchart && statements == ["graph LR", "X --> Y"] => Some(pair[0].clone()),
        _ => None,
    }
}

/// Ticket 91, AC1: the real sequence diagram after the reference's flowchart makes the whole of
/// `pair` in both renderers at both sizes, the classic labels in their separate dim runs.
#[test]
fn the_sequence_part_of_pair_draws_the_recorded_rows() {
    mermaid::controlled(real_sequence_diagrams(true), || {
        for launch in ["seed-full-120", "seed-full-80"] {
            assert_fullscreen(launch, "pair", false);
        }
        for launch in ["seed-classic-120", "seed-classic-80"] {
            assert_classic(launch, "pair");
        }
    });
}

/// Ticket 91, AC1: with the flowchart of `pair` kept as source (until ticket 93 draws it), the
/// sequence part from its label to the last paragraph keeps the recorded rows and cells, aligned
/// on its own. The preceding Mermaid label still makes this the second one in classic.
#[test]
fn the_sequence_part_of_pair_keeps_its_cells_after_a_source_flowchart() {
    let label = "  mermaid · sequence diagram";
    mermaid::controlled(real_sequence_diagrams(false), || {
        for launch in ["seed-full-120", "seed-full-80"] {
            let recorded = from_label(recorded(launch, "pair"), label);
            assert_fullscreen_rows(launch, "pair", recorded, false);
        }
        for launch in ["seed-classic-120", "seed-classic-80"] {
            let recorded = from_label(recorded(launch, "pair"), label);
            assert_classic_rows(launch, "pair", recorded);
        }
    });
}

/// The cases of the recorded launch `launch`, in the order they were typed.
fn cases(launch: &str) -> Vec<String> {
    let fixture = fixture();
    let inputs = fixture["expected"][launch]["inputs"].as_str().unwrap();
    fixture["inputs"][inputs]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| input["case"].as_str().unwrap().to_owned())
        .collect()
}

/// Ticket 96, AC1 to AC4 (R82 to R86): with both real kinds and no drawing supplied, every reply
/// of the seeded matrix and of the `more` sets takes its recorded rows and every cell's style,
/// spaces included, in the fullscreen frame and the classic renderer at 120x40 and 80x24: the
/// drawings, the replies that keep their source, `pair`'s two drawings around Between, `mixed`'s
/// tilde fence and `verify`; where the recording is clipped, its visible suffix.
#[test]
fn every_recorded_reply_draws_with_both_kinds_active() {
    for columns in [120, 80] {
        for set in ["seed", "more"] {
            let full = format!("{set}-full-{columns}");
            let classic = format!("{set}-classic-{columns}");
            assert_eq!(cases(&full), cases(&classic));
            for case in cases(&full) {
                assert_fullscreen(&full, &case, false);
                assert_classic(&classic, &case);
            }
        }
    }
}

/// Ticket 96, AC3 and AC4 (R84 to R86): `pair` with both of Ryuzi's own drawings, the flowchart
/// above Between and the sequence diagram below it, in every cell of both renderers at both sizes:
/// the classic second label's plain spaces, and the same rows with highlighting off.
#[test]
fn pair_takes_both_real_drawings_around_between() {
    for columns in [120, 80] {
        let full = format!("seed-full-{columns}");
        assert_fullscreen(&full, "pair", false);
        assert_fullscreen(&full, "pair", true);
        assert_classic(&format!("seed-classic-{columns}"), "pair");
    }
    let rows = recorded("seed-full-120", "pair").rows;
    let at = |row: &str| rows.iter().position(|shown| shown == row).unwrap();
    assert!(at("  mermaid · flowchart") < at("  Between"));
    assert!(at("  Between") < at("  mermaid · sequence diagram"));
}

/// Ticket 96, AC5 (R83): with the real kinds, the recorded `malformed` fence between `pair`'s two
/// drawings keeps its place and its source, and both drawings around it still draw, with no error
/// row.
#[test]
fn a_real_refusal_between_two_real_drawings_keeps_its_place() {
    let pair = recorded("seed-full-120", "pair");
    let malformed = recorded("seed-full-120", "malformed");
    let fence = "```mermaid\ngraph TD\nA -->\n```";
    assert!(malformed.reply.contains(fence));
    let reply = pair
        .reply
        .replacen("Between", &format!("Between\n\n{fence}\n\nAnd"), 1);
    let rows = Entry::reply(reply).rows(120);
    let mut expected: Vec<String> = pair.rows[..9].to_vec();
    expected.extend(malformed.rows[2..6].iter().cloned());
    expected.push("  And".to_owned());
    expected.extend(pair.rows[8..].iter().cloned());
    let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
    assert_eq!(rows, expected);
}

// File and clipboard use the same redacted 80-column Markdown rows.
#[test]
fn exports_keep_the_source_of_every_matrix_reply() {
    for case in cases("default-full-80") {
        let source = recorded("default-full-80", &case);
        let entries = [Entry::reply(source.reply)];
        let exported = view::export("workspace", None, &entries, &Default::default());
        assert!(
            exported.ends_with(&source.rows.join("\n")),
            "{case}: {exported}"
        );
    }
}
