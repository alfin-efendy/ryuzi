//! A reply's table that does not fit the terminal (R13 and R22; ticket 118): the fullscreen frame
//! and the classic renderer draw the tables of fixtures/terminal/table-cell-wraps-120x40.json,
//! recorded from the comparator, a teammate's message and an export fit theirs, and the
//! screen-reader mode keeps natural widths.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use serde_json::Value;

use super::super::draft::Draft;
use super::super::markdown;
use super::super::reader;
use super::super::theme::{Colours, Level, Theme};
use super::super::view::{self, DraftView, Entry, Frame};

const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/table-cell-wraps-120x40.json");

fn recorded(renderer: &str, name: &str) -> Value {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    recording[renderer]
        .as_array()
        .unwrap()
        .iter()
        .find(|table| table["name"] == name)
        .unwrap_or_else(|| panic!("no {renderer} table {name}"))
        .clone()
}

fn reply(table: &Value) -> &str {
    table["reply"].as_str().unwrap()
}

fn rows(table: &Value) -> Vec<String> {
    table["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row.as_str().unwrap().to_owned())
        .collect()
}

fn dark(level: Level) -> Colours {
    let mut colours = Theme::from_environment(Some("dark".to_owned())).colours(None);
    colours.level = level;
    colours
}

/// The fullscreen frame of a transcript of `reply` alone on a 120x40 screen.
fn fullscreen(reply: &str, level: Level) -> Buffer {
    let transcript = [Entry::reply(reply.to_owned())];
    let frame = Frame {
        transcript: &transcript,
        colours: dark(level),
        draft: DraftView::new(&Draft::default(), 120),
        ..Default::default()
    };
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

fn text(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_owned())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The frame's row of the first of the table's recorded rows, which the reply's last line,
/// `end-<name>`, follows after one blank row. A wide character's second cell reads as a space.
fn first_row(buf: &Buffer, table: &Value) -> u16 {
    let end = format!("  end-{}", table["name"].as_str().unwrap());
    let shown: Vec<String> = (0..buf.area.height).map(|y| text(buf, y)).collect();
    let end = shown
        .iter()
        .position(|row| *row == end)
        .unwrap_or_else(|| panic!("no {end:?} in {shown:#?}"));
    let count = rows(table).len();
    u16::try_from(
        end.checked_sub(count + 1).unwrap_or_else(|| {
            panic!("only {end} rows above the last line, not {count}: {shown:#?}")
        }),
    )
    .unwrap()
}

/// A row as the harness reads it: a two-cell grapheme without the blank cell after it.
fn as_recorded(buf: &Buffer, y: u16) -> String {
    let mut row = String::new();
    let mut x = 0;
    while x < buf.area.width {
        let symbol = buf[(x, y)].symbol();
        row.push_str(symbol);
        x += u16::try_from(unicode_width::UnicodeWidthStr::width(symbol).max(1)).unwrap();
    }
    row.trim_end().to_owned()
}

fn assert_fullscreen(name: &str) {
    let table = recorded("fullscreen", name);
    let buf = fullscreen(reply(&table), Level::None);
    let first = first_row(&buf, &table);
    let drawn: Vec<String> = (0..rows(&table).len())
        .map(|y| as_recorded(&buf, first + u16::try_from(y).unwrap()))
        .collect();
    assert_eq!(drawn, rows(&table), "{name}: {drawn:#?}");
}

/// AC2: the columns' widths and the breaks of the cells, a word longer than its column.
#[test]
fn a_wide_table_wraps_its_cells_in_the_recorded_columns() {
    for name in ["two", "five", "word", "words", "long-url"] {
        assert_fullscreen(name);
    }
}

/// AC2 and AC3: a table whose natural widths fit has its narrowest columns too, follows the
/// delimiter row's colons and rules off a header without rows.
#[test]
fn a_table_that_fits_is_drawn_as_recorded() {
    for name in ["small", "bare"] {
        assert_fullscreen(name);
    }
}

/// AC2 and AC4: text without spaces counts as one word, a longer word keeps a row of its own in
/// a list, and a long label takes from the first line's room.
#[test]
fn words_are_measured_and_listed_as_recorded() {
    for name in ["solid", "mixed", "long-list", "long-label"] {
        assert_fullscreen(name);
    }
}

/// AC2: wide characters, bold text and inline code, a URL.
#[test]
fn a_wide_table_wraps_wide_characters_marks_and_urls_as_recorded() {
    for name in ["wide", "marks", "url"] {
        assert_fullscreen(name);
    }
}

/// AC3: the shorter cells of a row stand in the middle, in left, centred and right columns.
#[test]
fn the_shorter_cells_of_a_row_stand_in_the_middle() {
    for name in ["align", "word", "four"] {
        assert_fullscreen(name);
    }
}

/// AC4: a cell of five lines, more columns than fit, and a header without rows.
#[test]
fn a_table_that_cannot_keep_its_cells_is_a_list() {
    for name in ["five-lines", "many", "header-only"] {
        assert_fullscreen(name);
    }
}

/// AC5: the rows after the two hundredth are one line, in a table and in a list.
#[test]
fn rows_after_the_two_hundredth_are_one_line() {
    for name in ["rows", "rows-vertical"] {
        assert_fullscreen(name);
    }
}

/// AC2 and AC4, styles: inline code and link colours in a wrapped cell, and the bold labels of a
/// list. Bold and italic text in a cell are drawn plain, as everywhere in a reply.
#[test]
fn a_wide_table_keeps_the_recorded_cell_styles() {
    for name in ["marks", "url", "five-lines"] {
        let table = recorded("colour", name);
        let buf = fullscreen(reply(&table), Level::TrueColour);
        let first = first_row(&buf, &table);
        for (index, row) in rows(&table).iter().enumerate() {
            let y = first + u16::try_from(index).unwrap();
            assert_eq!(as_recorded(&buf, y), *row, "{name}");
            for (x, glyph) in row.chars().enumerate() {
                if glyph == ' ' {
                    continue;
                }
                let recorded = table["styles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|run| {
                        run[0] == index
                            && run[1].as_u64().unwrap() as usize <= x
                            && x < run[2].as_u64().unwrap() as usize
                    })
                    .map_or("", |run| run[3].as_str().unwrap());
                // A cell's own bold and italic are not drawn; a list's labels are.
                let shown: Vec<&str> = recorded
                    .split(',')
                    .filter(|attr| !attr.is_empty())
                    .filter(|&attr| attr != "italic" && (attr != "bold" || name == "five-lines"))
                    .collect();
                let cell = &buf[(u16::try_from(x).unwrap(), y)];
                let mut drawn = Vec::new();
                match cell.fg {
                    Color::Rgb(r, g, b) => drawn.push(format!("fg=#{r:02x}{g:02x}{b:02x}")),
                    Color::Indexed(colour) => drawn.push(format!("fg={colour}")),
                    _ => {}
                }
                if cell.modifier.contains(Modifier::BOLD) {
                    drawn.push("bold".to_owned());
                }
                assert_eq!(drawn, shown, "{name}: row {index}, column {x} ({glyph})");
            }
        }
    }
}

/// AC2 and AC4: the classic renderer prints the same rows.
#[test]
fn the_classic_renderer_wraps_a_wide_table() {
    for name in ["two", "five-lines", "many"] {
        let table = recorded("classic", name);
        let drawn = view::classic_reply_rows(reply(&table), 120, dark(Level::None), false);
        let drawn: Vec<&str> = drawn.iter().map(|row| row.trim_end()).collect();
        let count = rows(&table).len();
        assert_eq!(drawn[..count], rows(&table)[..], "{name}");
    }
}

/// The rows of `source` as a reply draws them on a screen 120 columns wide.
fn fitted(source: &str) -> Vec<String> {
    let code = markdown::Code {
        theme: Some("dark"),
        level: Level::None,
    };
    markdown::layout(source, 118, 118, false, code, markdown::Tables::Fitted).0
}

/// A table of two columns whose natural widths take `width` cells with their borders.
fn of_width(width: usize) -> String {
    // Three borders, two spaces in each column and a three-cell first column.
    format!("| aaa | b |\n|---|---|\n| 1 | {} |", "x".repeat(width - 10))
}

/// AC2: four cells stay free at the edge, so a table of the screen's width less four fits, and
/// one cell more does not (chunk-jqy333nh.js, `Cr`: `n-F-4` for the columns).
#[test]
fn a_table_leaves_four_cells_free_at_the_edge() {
    let fits = fitted(&of_width(116));
    assert_eq!(fits.len(), 5, "{fits:#?}");
    assert_eq!(fits[0].chars().count(), 116);
    let wraps = fitted(&of_width(117));
    assert_eq!(wraps.len(), 6, "{wraps:#?}");
    assert_eq!(wraps[0].chars().count(), 116, "{wraps:#?}");
}

/// AC5: two hundred rows are all drawn; more are counted, the count grouped in thousands.
#[test]
fn a_table_of_more_than_two_hundred_rows_counts_the_rest() {
    let table = |rows: usize| format!("| a |\n|---|\n{}", "| 1 |\n".repeat(rows));
    let last = |rows: usize| fitted(&table(rows)).pop().unwrap();
    // The column is three cells wide, its narrowest.
    assert_eq!(last(200), "└─────┘");
    assert_eq!(last(201), "… 1 more row not shown");
    assert_eq!(last(1402), "… 1,202 more rows not shown");
}

/// AC7: an emoji with a variation selector is one cell to the comparator's count and two on the
/// screen; the borders stand by the screen's cells, whether the cell wraps or not.
#[test]
fn the_borders_stand_by_the_cells_the_screen_draws() {
    for value in ["\u{2764}\u{fe0f}".repeat(3), "\u{2764}\u{fe0f} ".repeat(90)] {
        let table = format!("| a | b |\n|---|---|\n| 1 | {value} |\n\nend-hearts");
        let buf = fullscreen(&table, Level::None);
        let edges: Vec<u16> = (0..buf.area.height)
            .filter_map(|y| {
                (0..buf.area.width)
                    .rev()
                    .find(|&x| ["┐", "│", "┤", "┘"].contains(&buf[(x, y)].symbol()))
            })
            .collect();
        let shown: Vec<String> = (0..buf.area.height).map(|y| text(&buf, y)).collect();
        assert!(edges.len() >= 5, "{shown:#?}");
        assert!(edges.iter().all(|x| *x == edges[0]), "{edges:?} {shown:#?}");
    }
}

/// A data row's cells after the header's last column are left out, as the comparator reads a table
/// (chunk-3ng23a62.js, `Lt`), and a row with fewer has empty ones.
#[test]
fn a_row_has_the_headers_columns() {
    let drawn = fitted(
        "| a | b |
|---|---|
| 1 | 2 | 3 |
| 4 |",
    );
    let expected = [
        "┌─────┬─────┐",
        "│  a  │  b  │",
        "├─────┼─────┤",
        "│ 1   │ 2   │",
        "├─────┼─────┤",
        "│ 4   │     │",
        "└─────┴─────┘",
    ];
    assert_eq!(drawn, expected);
    let long = "word ".repeat(100);
    let listed = fitted(&format!(
        "| a | b |
|---|---|
| {long} | 2 | 3 |"
    ));
    assert_eq!(listed.last().unwrap(), "b: 2", "{listed:#?}");
}

/// A teammate's message in the detailed transcript is fitted as a reply is: the comparator draws
/// both with one Markdown component, two cells in (chunk-9pcrr9y5.js, `q`).
#[test]
fn a_teammates_message_fits_its_table_as_a_reply_does() {
    for name in ["two", "align", "five-lines"] {
        let table = recorded("fullscreen", name);
        let message = Entry::PeerMessage {
            name: "mate".to_owned(),
            summary: None,
            body: reply(&table).to_owned(),
        };
        let laid = message.laid(120, true, false);
        let drawn: Vec<&str> = laid.rows[1..].iter().map(|row| row.trim_end()).collect();
        let mut expected = rows(&table);
        expected[0] = expected[0].replacen('●', " ", 1);
        assert_eq!(drawn[..expected.len()], expected[..], "{name}");
    }
}

/// An export is drawn by the transcript's own components (chunk-95501bc6.js, `EV`), so a reply's
/// table is fitted to the export's 80 columns: 40 words of four letters stand in a column of 66
/// cells, 13 to a line.
#[test]
fn an_export_fits_a_replys_table_to_its_width() {
    let source = format!(
        "| a | b |
|---|---|
| 1 | {} |",
        "word ".repeat(40).trim_end()
    );
    let mask = crate::application::chat::CredentialMask::default();
    let exported = view::export("D:/work", None, &[Entry::reply(source)], &mask);
    let drawn: Vec<&str> = exported
        .lines()
        .skip_while(|row| !row.contains('┌'))
        .collect();
    let line = |words: usize| format!("{:<66}", "word ".repeat(words).trim_end());
    let expected = [
        format!("● ┌─────┬{}┐", "─".repeat(68)),
        format!("  │  a  │ {:^66} │", "b"),
        format!("  ├─────┼{}┤", "─".repeat(68)),
        format!("  │     │ {} │", line(13)),
        format!("  │ 1   │ {} │", line(13)),
        format!("  │     │ {} │", line(13)),
        format!("  │     │ {} │", line(1)),
        format!("  └─────┴{}┘", "─".repeat(68)),
    ];
    assert_eq!(drawn, expected);
}

/// A cell loses its control characters before its width is measured, so the borders stay whole in
/// both renderers.
#[test]
fn a_tables_control_characters_go_before_its_columns_are_measured() {
    let source = "| a | b |\n|---|---|\n| 1 | be\u{7}ll and \u{8}more |\n| 2 | bell |";
    let entry = Entry::reply(source.to_owned());
    let classic = view::classic_reply_rows(source, 120, dark(Level::None), false);
    for drawn in [entry.rows(120), classic] {
        let widths: Vec<usize> = drawn
            .iter()
            .map(|row| row.trim_end().chars().count())
            .collect();
        assert_eq!(widths, [widths[0]; 7], "{drawn:#?}");
        assert!(!drawn.concat().contains(char::is_control), "{drawn:#?}");
    }
}

/// The screen-reader mode draws no table: it reads each row as words, which wrap as a paragraph's
/// do (fixtures/terminal/screen-reader-tables-120x40.json, bare).
#[test]
fn the_screen_reader_reads_a_wide_row_as_words() {
    let long = "word ".repeat(40);
    let source = format!(
        "| a | b |
|---|---|
| 1 | {} |",
        long.trim_end()
    );
    let transcript = [Entry::reply(source)];
    let frame = Frame {
        transcript: &transcript,
        ..Default::default()
    };
    let read = reader::lines(&frame, &reader::Extra::default(), 120).0;
    assert!(
        read.join(" ")
            .contains(&format!("a: 1. b: {}.", long.trim_end())),
        "{read:#?}"
    );
}
