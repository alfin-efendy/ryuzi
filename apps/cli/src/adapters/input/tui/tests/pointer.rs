//! Mouse reports from result-hover-120x40.json, through the parser and the fullscreen frame.
use super::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;

fn group() -> Entry {
    Entry::Group(
        ["sample", "other"]
            .map(|name| grouped::Folded {
                kind: grouped::Kind::Read,
                path: Some(format!("{name}.txt")),
                failed: false,
                detail: Some((format!("● Read({name}.txt)"), vec!["Read 3 lines".into()])),
            })
            .to_vec(),
    )
}

fn start(boot: &mut Boot) -> Shell<'_> {
    let mut shell = answering(boot, &[]);
    shell.conversation = shell.conversation.with_theme(theme::Theme::true_colour());
    shell.transcript = vec![
        Entry::Submitted {
            line: "Read both.".into(),
            result: vec![],
        },
        group(),
        Entry::reply("READ-DONE".into()),
    ];
    shell
}

fn report(shell: &mut Shell, raw: &str, at: Instant) {
    for input in keys::Parser::default().push(raw) {
        shell.input(input, at, 120, 40);
    }
}

fn painted(shell: &Shell) -> Buffer {
    let (_, frame) = shell.frame(None, 120, 40);
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

#[test]
fn hover_brightens_only_the_group_text_and_keeps_the_count_bold() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let now = Instant::now();
    assert_eq!(shell.screen()[8], "  Read 2 files");
    let dim = Color::Rgb(153, 153, 153);
    assert_eq!(painted(&shell)[(3, 8)].fg, dim);
    for column in [4, 7] {
        report(&mut shell, &format!("\x1b[<35;{column};9M"), now);
        let buf = painted(&shell);
        assert_eq!(buf[(3, 8)].fg, Color::Reset);
        assert!(buf[(7, 8)].modifier.contains(Modifier::BOLD));
        report(&mut shell, "\x1b[<35;113;9M", now);
        assert_eq!(painted(&shell)[(3, 8)].fg, dim);
    }
}

#[test]
fn inside_spaces_open_but_trailing_spaces_do_not() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let now = Instant::now();
    report(&mut shell, "\x1b[<0;113;9M\x1b[<0;113;9m", now);
    assert_eq!(shell.screen()[8], "  Read 2 files");
    report(&mut shell, "\x1b[<0;7;9M\x1b[<0;7;9m", now);
    assert_eq!(shell.screen()[8], "● Read(sample.txt)");
}

#[test]
fn empty_cells_and_padding_close_after_the_delay() {
    let mut failures = Vec::new();
    for n in 0..20 {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        let now = Instant::now();
        report(&mut shell, "\x1b[<0;4;9M\x1b[<0;4;9m", now);
        let row = if n % 2 == 0 { 9 } else { 14 };
        report(
            &mut shell,
            &format!("\x1b[<35;113;{row}M\x1b[<0;113;{row}M\x1b[<0;113;{row}m"),
            now,
        );
        shell.expire_results(now + Duration::from_millis(249));
        let buf = painted(&shell);
        assert_eq!(buf[(112, row - 1)].bg, Color::Rgb(70, 70, 70));
        assert_eq!(buf[(2, 9)].fg, Color::Rgb(153, 153, 153));
        shell.expire_results(now + Duration::from_millis(250));
        if shell.screen()[8] != "  Read 2 files" {
            failures.push(row);
        }
    }
    assert!(failures.is_empty(), "still open on wire rows {failures:?}");
}

#[test]
fn a_pill_has_one_cell_of_padding_and_changes_background_on_hover() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript.push(Entry::reply("row\n".repeat(70)));
    shell.scroll = 5;
    let now = Instant::now();
    for (x, shade) in [(46, 55), (47, 70), (75, 70), (76, 55)] {
        report(&mut shell, &format!("\x1b[<35;{x};35M"), now);
        let buf = painted(&shell);
        for col in 46..75 {
            assert_eq!(buf[(col, 34)].bg, Color::Rgb(shade, shade, shade));
            assert_eq!(buf[(col, 34)].fg, Color::Rgb(255, 255, 255));
        }
        assert_eq!(buf[(75, 34)].bg, Color::Reset);
    }
}

#[test]
fn clicking_the_new_message_padding_returns_to_the_bottom() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript.push(Entry::reply("row\n".repeat(70)));
    shell.key(Key::PageUp);
    shell.transcript.push(Entry::reply("NEW-DONE".into()));
    assert!(shell.screen()[34].contains("1 new message"));
    report(&mut shell, "\x1b[<0;47;35M\x1b[<0;47;35m", Instant::now());
    assert_eq!(shell.scroll, 0);
    assert!(shell.anchor.is_none());
    assert!(shell.screen()[34].contains("NEW-DONE"));
}

#[test]
fn motion_reuses_the_drawn_transcript() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.expanded.click(1, Instant::now());
    let lines = (0..320)
        .map(|n| format!("Line{n:03} {}", "abcdefghij".repeat(6)))
        .collect::<Vec<_>>()
        .join("\n");
    let big = format!(
        "```python\nprint(42)\n```\n\n```rust\nfn main() {{}}\n```\n\n```mermaid\ngraph TD\nA --> B\n```\n\n{lines}"
    );
    shell.transcript.extend([
        Entry::reply(big),
        Entry::Submitted {
            line: "Read again.".into(),
            result: vec![],
        },
        group(),
        Entry::reply("LAST-DONE".into()),
        Entry::Row("✻ Done".into()),
    ]);
    let before = shell.screen();
    assert!(before[30].contains("Read 2"));
    let layouts = view::LAYOUTS.get();
    let now = Instant::now();
    for _ in 0..20 {
        report(&mut shell, "\x1b[<35;5;31M\x1b[<35;100;31M", now);
    }
    report(&mut shell, "\x1b[<0;4;11M", now);
    for x in 5..45 {
        report(&mut shell, &format!("\x1b[<32;{x};11M"), now);
    }
    assert_eq!(shell.screen(), before);
    assert_eq!(shell.selection.range().unwrap().1.column, 43);
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
    shell.transcript[3] = Entry::reply("changed".into());
    assert!(shell.screen().iter().any(|row| row.contains("changed")));
}

#[test]
fn hover_lifts_the_dimming_of_a_truncated_write_result() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript[1] = Entry::FileChange {
        rows: vec![
            "● Write(new.txt)".into(),
            "  ⎿ \u{a0}Wrote 25 lines to new.txt".into(),
            "       1 line 00".into(),
            "     … +15 lines".into(),
        ],
        path: "new.txt".into(),
        written: Some(
            (0..25)
                .map(|i| format!("      {:2} line {i:02}", i + 1))
                .collect(),
        ),
        added: 25,
        removed: 0,
    };
    report(&mut shell, "\x1b[<35;11;10M", Instant::now());
    let buf = painted(&shell);
    assert_eq!(buf[(2, 9)].fg, Color::Reset);
    assert_eq!(buf[(6, 11)].fg, Color::Reset);
    assert!(buf[(11, 9)].modifier.contains(Modifier::BOLD));
    report(&mut shell, "\x1b[<35;91;4M", Instant::now());
    let buf = painted(&shell);
    assert_eq!(buf[(2, 9)].fg, Color::Rgb(153, 153, 153));
    assert_eq!(buf[(6, 11)].fg, Color::Rgb(153, 153, 153));
}

#[test]
fn only_the_two_slower_pairs_close_and_same_cell_drag_is_a_click() {
    for ms in [100, 300, 600, 1000] {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        let now = Instant::now();
        report(&mut shell, "\x1b[<0;5;9M\x1b[<32;5;9M\x1b[<0;5;9m", now);
        assert_eq!(shell.screen()[8], "● Read(sample.txt)");
        let next = now + Duration::from_millis(ms);
        report(&mut shell, "\x1b[<0;5;9M", next);
        shell.selection.copy_on_select = Some(false);
        report(&mut shell, "\x1b[<0;5;9m", next);
        shell.expire_results(next + Duration::from_millis(250));
        assert_eq!(shell.selection.shown(), ms < 500);
        assert_eq!(shell.screen()[8] == "  Read 2 files", ms >= 500);
    }
}

#[test]
fn pointer_double_click_on_an_open_background_selects_the_blank_run() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let now = Instant::now();
    report(&mut shell, "\x1b[<0;4;9M\x1b[<0;4;9m", now);
    report(&mut shell, "\x1b[<0;113;10M\x1b[<0;113;10m", now);
    report(
        &mut shell,
        "\x1b[<0;113;10M\x1b[<0;113;10m",
        now + Duration::from_millis(100),
    );
    shell.expire_results(now + Duration::from_secs(1));
    let (first, last) = shell
        .selection
        .range()
        .expect("second press selects the blank run");
    assert_eq!((first.column, last.column), (17, 119));
    assert_eq!(shell.screen()[8], "● Read(sample.txt)");
}

#[test]
fn pointer_open_read_count_stays_bold_on_hover() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    report(
        &mut shell,
        "\x1b[<0;4;9M\x1b[<0;4;9m\x1b[<35;4;9M",
        Instant::now(),
    );
    let buf = painted(&shell);
    assert!(buf[(10, 9)].modifier.contains(Modifier::BOLD));
    assert_eq!(buf[(10, 9)].bg, Color::Rgb(70, 70, 70));
}

#[test]
fn pointer_open_write_colours_the_numbered_lines_and_padding() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript[1] = Entry::FileChange {
        rows: vec![
            "● Write(new.txt)".into(),
            "  ⎿ \u{a0}Wrote 25 lines to new.txt".into(),
            "     … +15 lines".into(),
        ],
        path: "new.txt".into(),
        written: Some(
            (0..25)
                .map(|i| format!("      {:2} line {i:02}", i + 1))
                .collect(),
        ),
        added: 25,
        removed: 0,
    };
    let now = Instant::now();
    report(&mut shell, "\x1b[<0;5;9M\x1b[<0;5;9m", now);
    assert!(shell.expanded.opened().is_empty());
    report(&mut shell, "\x1b[<0;11;10M\x1b[<0;11;10m", now);
    let buf = painted(&shell);
    let line = shell
        .screen()
        .iter()
        .position(|row| row.contains("line 24"))
        .unwrap() as u16;
    assert_eq!(buf[(90, line + 1)].bg, Color::Rgb(70, 70, 70));
    assert_eq!(buf[(10, line)].fg, Color::Rgb(248, 248, 242));
    assert!(buf[(6, line)].modifier.contains(Modifier::DIM));
}

// screen-selection-120x40.json. Stop before release so the unit tests never
// write a clipboard. The conhost replays compare writes through the stand-in.
#[test]
fn screen_selection_draft_to_transcript_includes_the_prompt_and_rule() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    assert!(shell.screen()[37].contains("Alpha bravo"));
    let rows = shell.screen();
    let start = rows.iter().position(|s| s.contains("READ-DONE")).unwrap();
    report(
        &mut shell,
        &format!("\x1b[<0;13;38M\x1b[<32;3;{}M", start + 1),
        Instant::now(),
    );
    let expected = format!(
        "READ-DONE\n{}\n❯\u{a0}Alpha bravo",
        rows[start + 1..37].join("\n")
    );
    assert_eq!(shell.selected_text(), expected);
    assert!(painted(&shell)[(0, 36)]
        .modifier
        .contains(Modifier::REVERSED));
}

#[test]
fn screen_selection_word_drag_and_triple_click_in_the_draft() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let now = Instant::now();
    type_text(&mut shell, "Alpha bravo charlie");
    assert!(shell.screen()[37].contains("Alpha bravo"));
    let press = "\x1b[<0;6;38M";
    report(&mut shell, &press.repeat(2), now);
    assert_eq!(shell.selected_text(), "Alpha");
    report(&mut shell, "\x1b[<32;11;38M", now);
    assert_eq!(shell.selected_text(), "Alpha bravo");
    report(&mut shell, press, now);
    assert_eq!(shell.selected_text(), "❯\u{a0}Alpha bravo charlie");
}

#[test]
fn screen_selection_help_body_has_two_cells_of_margin_on_both_sides() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.conversation.show_help(super::super::help::Panel::new(
        Vec::new(),
        [&["! for shell mode"], &[], &[]],
        false,
    ));
    assert_eq!(shell.screen()[29], "  Shortcuts");
    report(&mut shell, "\x1b[<0;3;30M\x1b[<32;11;31M", Instant::now());
    assert_eq!(shell.selected_text(), "Shortcuts\n! for she");
    let buf = painted(&shell);
    for x in [1, 2, 117, 118] {
        assert_eq!(
            buf[(x, 29)].modifier.contains(Modifier::REVERSED),
            (2..118).contains(&x)
        );
    }
}

#[test]
fn screen_selection_joins_soft_wraps_but_preserves_hard_breaks() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript[2] = Entry::reply(format!("{}lastword\nSecond line here.", "ab ".repeat(38)));
    assert!(shell.screen()[11].contains("lastword"));
    report(&mut shell, "\x1b[<0;111;11M\x1b[<32;13;13M", Instant::now());
    assert_eq!(shell.selected_text(), "ab ab lastword\nSecond line");
}

#[test]
fn screen_selection_starts_above_an_open_question() {
    let mut boot = Boot::default();
    let mut shell = question_shell(&mut boot);
    shell.conversation.drawn();
    let row = shell
        .screen()
        .iter()
        .position(|s| s.contains("Ask me."))
        .unwrap()
        + 1;
    report(
        &mut shell,
        &format!("\x1b[<0;3;{row}M\x1b[<32;5;{row}M"),
        Instant::now(),
    );
    assert_eq!(shell.selected_text(), "Ask");
}

#[test]
fn screen_selection_includes_the_submitted_prompt_pointer() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    assert_eq!(shell.screen()[6], "❯ Read both.");
    report(&mut shell, "\x1b[<0;1;7M\x1b[<32;16;7M", Instant::now());
    assert_eq!(shell.selected_text(), "❯ Read both.");
}

#[test]
fn screen_selection_reads_the_open_menu_over_the_transcript() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    type_text(&mut shell, "/help");
    let rows = shell.screen();
    let row = rows
        .iter()
        .position(|s| s.contains("/help") && !s.contains("❯\u{a0}"))
        .unwrap();
    let column = rows[row].chars().position(|c| c == '/').unwrap();
    report(
        &mut shell,
        &format!(
            "\x1b[<0;{};{}M\x1b[<32;{};{}M",
            column + 1,
            row + 1,
            column + 5,
            row + 1
        ),
        Instant::now(),
    );
    assert_eq!(shell.selected_text(), "/help");
}

#[test]
fn screen_selection_shift_arrow_extends_in_the_draft_but_a_shift_click_clears() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    let now = Instant::now();
    report(&mut shell, "\x1b[<0;5;38M\x1b[<32;13;38M", now);
    shell.selection.copy_on_select = Some(false);
    report(&mut shell, "\x1b[<0;13;38m\x1b[1;2C", now);
    assert_eq!(
        shell.selection.range().unwrap().1,
        selection::Cell {
            row: 37,
            column: 13
        }
    );
    report(
        &mut shell,
        "\x1b[<4;7;38M\x1b[<4;7;38m",
        now + Duration::from_secs(1),
    );
    assert!(!shell.selection.shown());
    assert_eq!(shell.composer.draft().cursor(), 4);
}
