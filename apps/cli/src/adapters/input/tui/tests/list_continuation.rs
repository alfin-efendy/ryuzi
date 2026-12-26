//! A line that follows a list item (R13; ticket 133): the fullscreen frame and the classic
//! renderer draw the replies of fixtures/terminal/list-continuation-120x40.json, recorded from
//! the comparator.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use serde_json::Value;

use super::super::draft::Draft;
use super::super::theme::{Colours, Level, Theme};
use super::super::view::{self, DraftView, Entry, Frame};

const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/list-continuation-120x40.json");

fn colours() -> Colours {
    let mut colours = Theme::from_environment(Some("dark".to_owned())).colours(None);
    colours.level = Level::None;
    colours
}

fn fullscreen(reply: &str) -> Vec<String> {
    let transcript = [Entry::reply(reply.to_owned())];
    let frame = Frame {
        transcript: &transcript,
        colours: colours(),
        draft: DraftView::new(&Draft::default(), 120),
        ..Default::default()
    };
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    (0..area.height)
        .map(|y| {
            let row: String = (0..area.width).map(|x| buf[(x, y)].symbol()).collect();
            row.trim_end().to_owned()
        })
        .collect()
}

fn classic(reply: &str) -> Vec<String> {
    view::classic_reply_rows(reply, 120, colours(), false)
        .iter()
        .map(|row| row.trim_end().to_owned())
        .collect()
}

/// Compares the rows from the reply's first to the blank one above its last line, `end-<name>`,
/// in both renderers.
fn assert_recorded(names: &[&str]) {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    for (renderer, draw) in [
        ("fullscreen", fullscreen as fn(&str) -> Vec<String>),
        ("classic", classic),
    ] {
        for name in names {
            let replies = recording[renderer].as_array().unwrap();
            let reply = replies
                .iter()
                .find(|reply| reply["name"] == *name)
                .unwrap_or_else(|| panic!("no {renderer} reply {name}"));
            let drawn = draw(reply["reply"].as_str().unwrap());
            let first = drawn.iter().position(|row| row.starts_with('●')).unwrap();
            let end = format!("  end-{name}");
            let end = drawn.iter().position(|row| *row == end).unwrap();
            assert_eq!(drawn[end - 1], "", "{renderer} {name}: {drawn:#?}");
            let expected: Vec<&str> = reply["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row.as_str().unwrap())
                .collect();
            assert_eq!(drawn[first..end - 1], expected[..], "{renderer} {name}");
        }
    }
}

/// AC2: under a bullet, a number and a nested item, one row and several.
#[test]
fn a_line_after_an_item_stands_under_its_text() {
    assert_recorded(&[
        "bullets-short",
        "bullets-long",
        "numbers-short",
        "numbers-long",
        "nested-short",
        "nested-long",
        "nested-numbers",
    ]);
}

/// AC2: several lines, items after them, and the indentation such a line keeps.
#[test]
fn an_item_takes_every_line_up_to_the_next_item() {
    assert_recorded(&[
        "lines",
        "then-number",
        "number-start",
        "nested-outer",
        "indents",
        "indent-seven",
        "break",
    ]);
}

/// AC4: a blank line ends the list.
#[test]
fn a_blank_line_ends_the_list() {
    assert_recorded(&[
        "blank-bullets",
        "blank-bullets-long",
        "blank-numbers",
        "blank-nested",
    ]);
}

/// AC4: a heading, a fence and a rule end the list, and a line after an item's code does too.
#[test]
fn a_heading_a_fence_and_a_rule_end_the_list() {
    assert_recorded(&["heading", "fence", "rule", "after-fence"]);
}

/// AC4: a quote belongs to the item, without its indent and a blank row above it, and takes the
/// line after it.
#[test]
fn a_quote_after_an_item_stays_in_the_list() {
    assert_recorded(&[
        "quote",
        "quote-long",
        "quote-line",
        "quote-item",
        "nested-quote",
    ]);
}

/// AC4: a table belongs to the item, drawn with '|' and '-' at the reply's edge.
#[test]
fn a_table_after_an_item_stays_in_the_list() {
    assert_recorded(&[
        "table",
        "table-nested",
        "table-numbers",
        "table-line",
        "table-item",
        "table-wide",
    ]);
}

/// An item whose text is a heading takes no line after it. The recording draws the heading
/// without its '#', which Ryuzi does not.
#[test]
fn a_line_after_a_heading_item_leaves_the_list() {
    let drawn = classic("- # Title words\nplain line after the item");
    assert_eq!(drawn[1], "  plain line after the item", "{drawn:#?}");
}

/// Markup that opens an HTML block and a marker without text end the item too
/// (chunk-3ng23a62.js, `Yr`).
#[test]
fn html_and_a_bare_marker_are_no_lines_of_an_item() {
    for line in ["<!-- note", "<b>bold</b>", "#tag", "* * *"] {
        let drawn = classic(&format!("- item one\n{line}"));
        assert!(!drawn[1].starts_with("    "), "{line}: {drawn:#?}");
    }
    let drawn = classic("- item one\n<b is less");
    assert_eq!(drawn[1], "    <b is less", "{drawn:#?}");
}
/// Markup ends the item only on a line without an indent, not in the item's own text or on a line
/// indented into it. After a '#' that is no heading, the next line without an indent leaves the
/// list (chunk-3ng23a62.js, `ze` and `ni`; not recorded).
#[test]
fn an_items_own_markup_and_hash_decide_whether_the_next_line_is_held() {
    for (reply, last) in [
        ("- <b>bold</b> words\nplain line", "    plain line"),
        ("- <https://example.com/x>\nplain line", "    plain line"),
        ("- one\n  <b>bold</b> words\nplain line", "    plain line"),
        ("- #12 is fixed\nplain line", "  plain line"),
        ("- one\n  #12 is fixed\nplain line", "  plain line"),
    ] {
        let drawn = classic(reply);
        assert_eq!(drawn.last().unwrap(), last, "{reply}: {drawn:#?}");
    }
}

/// A marker with a tab after it starts an item too, so its line is no text of the item before it
/// (chunk-3ng23a62.js, `Yr`; not recorded).
#[test]
fn a_marker_and_a_tab_are_no_line_of_an_item() {
    for line in ["-\titem two", "2.\titem two"] {
        let drawn = classic(&format!("- item one\n{line}"));
        assert!(!drawn[1].starts_with("    "), "{line}: {drawn:#?}");
    }
}

/// The blank row under a table stands before the next item of an open list, not before a list
/// that starts there (chunk-jqy333nh.js, `Ki` and `io`; not recorded).
#[test]
fn a_list_that_starts_after_an_items_table_has_no_blank_row_above_it() {
    for (line, row) in [
        ("  - inner item", "    - inner item"),
        ("1. a number", "  1. a number"),
    ] {
        let table = "| a | b |\n|---|---|\n| 1 | 2 |";
        let drawn = classic(&format!("- item one\n{table}\n{line}"));
        assert_eq!(drawn[3..], ["  | 1   | 2   |", row], "{drawn:#?}");
    }
}
