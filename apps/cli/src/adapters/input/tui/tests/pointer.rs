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

/// chunk-507xrg0c.js `RVe`: the row of a message another Session sent is dim (read from the
/// source and not measured).
#[test]
fn a_received_message_is_drawn_dim_until_the_detailed_transcript() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.transcript = vec![Entry::PeerMessage {
        name: "beta".into(),
        body: "Hello".into(),
    }];
    let row = |shell: &Shell, text: &str| {
        let at = shell.screen().iter().position(|row| row.contains(text));
        painted(shell)[(4, at.unwrap() as u16)].modifier
    };
    assert!(row(&shell, "Message from @beta: Hello").contains(Modifier::DIM));
    shell.key(Key::CtrlO);
    assert!(!row(&shell, "  Hello").contains(Modifier::DIM));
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
        full: Some(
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
        full: Some(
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

// result-kinds-120x40.json. Exercise the same completed calls in both renderers.
#[cfg(windows)]
mod result_kinds {
    use super::*;

    const PATH: &str = r"D:\p\ws\note.txt";

    fn finished(boot: &mut Boot, call: Content, existing: bool) -> Shell<'_> {
        let launch = permission::Launch {
            allow: ["Read", "Write", "Edit"]
                .map(|name| Rule::parse(name).unwrap())
                .to_vec(),
            ..Default::default()
        };
        let files = if existing {
            vec![(PathBuf::from(PATH), b"old\n".to_vec())]
        } else {
            vec![]
        };
        let (mut shell, _record) = tool_shell_in(
            boot,
            vec![vec![call], text("CASE-DONE")],
            Policy::new(&launch, &[], true),
            None,
            read_places(),
            files,
        );
        shell.conversation = shell.conversation.with_theme(theme::Theme::true_colour());
        shell.prompt("Run it.");
        shell
    }

    fn click(shell: &mut Shell, column: usize, row: usize) {
        report(
            shell,
            &format!("\x1b[<0;{column};{row}M\x1b[<0;{column};{row}m"),
            Instant::now(),
        );
    }

    fn detailed(shell: &mut Shell, needle: &str) {
        shell.key(Key::CtrlO);
        assert!(
            shell.screen().iter().any(|s| s.contains(needle)),
            "fullscreen missing {needle}"
        );
        let (_, frame) = shell.frame(None, 120, 40);
        let rows = view::classic_frame(120, 40, &frame);
        assert!(
            rows.iter().any(|s| s.contains(needle)),
            "classic missing {needle}"
        );
        shell.key(Key::CtrlO);
    }

    fn lines(n: usize) -> String {
        (0..n).map(|i| format!("line {i:02}\n")).collect()
    }

    #[test]
    fn short_write_overwrite_and_ordinary_edits_stay_open() {
        for (call, existing, body) in [
            (write_call("new", PATH, &lines(3)), false, "line 02"),
            (write_call("over", PATH, &lines(12)), true, "+line 11"),
            (
                edit_call("edit", PATH, "old", "fresh", None),
                true,
                "+fresh",
            ),
            (
                edit_call("long", PATH, "old", lines(60).trim_end(), None),
                true,
                "+line 59",
            ),
        ] {
            let mut boot = Boot::default();
            let mut shell = finished(&mut boot, call, existing);
            let before = shell.screen();
            assert!(before.iter().any(|s| s.contains(body)));
            assert!(shell.transcript[1]
                .transcript_rows(120, false, true)
                .iter()
                .any(|s| s.contains(body)));
            click(&mut shell, 8, 10);
            assert!(shell.expanded.opened().is_empty());
            assert_eq!(before, shell.screen());
            detailed(&mut shell, body);
        }
    }

    #[test]
    fn sixty_lines_in_both_detailed_transcripts() {
        let mut boot = Boot::default();
        let mut shell = finished(&mut boot, write_call("new", PATH, &lines(60)), false);
        assert_eq!(shell.screen()[20], "     … +50 lines");
        assert_eq!(
            shell.transcript[1].transcript_rows(120, false, true)[12],
            "     … +50 lines (ctrl+o to expand)"
        );
        detailed(&mut shell, "line 59");
        assert_eq!(shell.screen()[20], "     … +50 lines");
    }

    #[test]
    fn wrapping_can_fold_even_six_lines() {
        let mut boot = Boot::default();
        let mut shell = finished(
            &mut boot,
            write_call("wide", PATH, &format!("{}\n", "x".repeat(109)).repeat(6)),
            false,
        );
        assert_eq!(shell.screen()[20], "     … +1 line");
        assert_eq!(shell.screen()[10].len(), 113);
        assert_eq!(shell.screen()[11], "        xxxx");
        click(&mut shell, 8, 10);
        assert_eq!(shell.screen()[9], "");
        assert!(shell.screen()[10].contains(PATH));
        assert!(shell.screen()[21].starts_with("      6 "));
        assert_eq!(painted(&shell)[(90, 23)].bg, Color::Rgb(70, 70, 70));
        detailed(&mut shell, "      6 ");
        assert!(!shell.screen_at(160, 40).iter().any(|s| s.contains("… +")));
    }

    // chunk-bf09em2v.js $e measures the code before the line number takes space.
    #[test]
    fn write_click_threshold_uses_columns_minus_twelve() {
        for (width, opens) in [(108, false), (109, true)] {
            let mut boot = Boot::default();
            let body = format!("{}\n", "x".repeat(width)).repeat(6);
            let mut shell = finished(&mut boot, write_call("wide", PATH, &body), false);
            click(&mut shell, 8, 10);
            assert_eq!(!shell.expanded.opened().is_empty(), opens);
        }
    }

    #[test]
    fn failed_result_hover_lifts_the_dim_connector() {
        let mut boot = Boot::default();
        let old = "absent\n".repeat(12);
        let mut shell = finished(&mut boot, edit_call("fail", PATH, &old, "new", None), true);
        assert_eq!(painted(&shell)[(2, 9)].fg, Color::Rgb(153, 153, 153));
        report(&mut shell, "\x1b[<35;8;10M", Instant::now());
        assert_eq!(painted(&shell)[(2, 9)].fg, Color::Reset);
        assert_eq!(painted(&shell)[(7, 9)].fg, Color::Rgb(255, 107, 128));
    }

    #[test]
    fn diff_cost_counts_markers_and_folds_only_past_four_thousand() {
        for (n, fold) in [(3999, false), (4001, true)] {
            let mut boot = Boot::default();
            let new = (0..n)
                .map(|i| format!("fresh {i:04}"))
                .collect::<Vec<_>>()
                .join("\n");
            let mut shell = finished(&mut boot, edit_call("big", PATH, "old", &new, None), true);
            let last = format!("+fresh {:04}", n - 1);
            if fold {
                assert_eq!(shell.screen()[10], "     … +4002 lines (~44 KB)");
                click(&mut shell, 8, 10);
                let buf = painted(&shell);
                assert_eq!(buf[(116, 9)].bg, Color::Rgb(70, 70, 70));
                assert_eq!(buf[(10, 9)].bg, Color::Rgb(2, 40, 0));
            }
            assert!(shell.screen().iter().any(|s| s.contains(&last)));
            detailed(&mut shell, &last);
        }
    }

    #[test]
    fn verbose_large_patch_uses_the_full_diff_for_highlighting() {
        use crate::adapters::output::settings::transcript::ViewMode;
        let mut boot = Boot::default();
        let new = "new line\n".repeat(4001);
        let mut shell = finished(&mut boot, edit_call("big", PATH, "old", &new, None), true);
        shell.conversation.preferences.mode = ViewMode::Verbose;
        assert_eq!(painted(&shell)[(10, 9)].bg, Color::Rgb(2, 40, 0));
    }

    #[test]
    fn error_click_counts_newlines_but_detail_always_shows_the_reason() {
        for count in [15, 10, 9] {
            let mut boot = Boot::default();
            let old = (0..count)
                .map(|i| format!("absent {i:02}"))
                .collect::<Vec<_>>()
                .join("\n");
            let mut shell = finished(&mut boot, edit_call("bad", PATH, &old, "new", None), true);
            assert!(shell.screen()[9].contains("Couldn't edit file"));
            click(&mut shell, 8, 10);
            assert_eq!(!shell.expanded.opened().is_empty(), count >= 10);
            if count >= 10 {
                assert!(shell.screen()[10].contains("Error: String to replace not found"));
                assert_eq!(painted(&shell)[(6, 10)].fg, Color::Rgb(255, 107, 128));
            }
            detailed(&mut shell, &format!("absent {:02}", count - 1));
        }
    }

    #[test]
    fn failed_read_keeps_the_error_in_the_group() {
        let mut boot = Boot::default();
        let mut shell = finished(&mut boot, read_call("missing", PATH), false);
        assert_eq!(shell.screen()[8], "  Read 1 file · 1 failed");
        click(&mut shell, 6, 9);
        assert!(shell.screen()[9].contains("Error: File does not exist"));
        assert_eq!(painted(&shell)[(0, 8)].fg, Color::Rgb(255, 107, 128));
        detailed(&mut shell, "Error: File does not exist");
    }

    #[test]
    fn failed_command_colours_its_bullet_and_result() {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        shell.transcript[1] = Entry::Group(vec![grouped::Folded {
            kind: grouped::Kind::Command,
            path: None,
            failed: true,
            detail: Some(("● Bash(exit 1)".into(), vec!["Error: Exit code 1".into()])),
        }]);
        click(&mut shell, 6, 9);
        let buf = painted(&shell);
        for (x, y) in [(0, 8), (8, 9)] {
            assert_eq!(buf[(x, y)].fg, Color::Rgb(255, 107, 128));
        }
        detailed(&mut shell, "Error: Exit code 1");
    }

    #[test]
    fn clipped_write_retains_number_and_text_colours() {
        let mut boot = Boot::default();
        let mut shell = finished(&mut boot, write_call("new", PATH, &lines(60)), false);
        click(&mut shell, 8, 10);
        let buf = painted(&shell);
        assert_eq!(buf[(10, 9)].fg, Color::Rgb(248, 248, 242));
        assert!(buf[(6, 9)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn failed_count_is_red() {
        let mut boot = Boot::default();
        let shell = finished(&mut boot, read_call("missing", PATH), false);
        assert_eq!(painted(&shell)[(20, 8)].fg, Color::Rgb(255, 107, 128));
    }

    #[test]
    fn shell_input_stays_outside_the_output_box() {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        shell.transcript = vec![
            Entry::Shell {
                line: "seq 1 20".into(),
                result: (1..=20).map(|i| i.to_string()).collect(),
            },
            Entry::Shell {
                line: "echo tail".into(),
                result: vec!["tail".into()],
            },
        ];
        let buf = painted(&shell);
        assert!(buf[(6, 10)].modifier.contains(Modifier::DIM));
        click(&mut shell, 6, 8);
        let buf = painted(&shell);
        assert_eq!(buf[(3, 6)].bg, Color::Rgb(65, 60, 65));
        assert_eq!(buf[(1, 6)].fg, Color::Rgb(253, 93, 177));
        assert_eq!(buf[(90, 7)].bg, Color::Rgb(70, 70, 70));
        click(&mut shell, 3, 7);
        shell.expire_results(Instant::now() + Duration::from_secs(1));
        assert!(!shell.expanded.opened().is_empty());
    }

    #[test]
    fn only_older_shell_output_folds_and_four_rows_fit() {
        for n in [4, 5, 20] {
            let mut boot = Boot::default();
            let mut shell = start(&mut boot);
            shell.transcript = vec![Entry::Shell {
                line: format!("seq 1 {n}"),
                result: (1..=n).map(|i| i.to_string()).collect(),
            }];
            assert_eq!(shell.screen()[6 + n], format!("     {n}"));
            shell.transcript.push(Entry::Shell {
                line: "echo tail".into(),
                result: vec!["tail".into()],
            });
            if n == 4 {
                assert_eq!(shell.screen()[10], "     4");
            } else {
                assert_eq!(shell.screen()[10], format!("     … +{} lines", n - 3));
            }
            click(&mut shell, 6, 8);
            assert_eq!(!shell.expanded.opened().is_empty(), n > 4);
            assert_eq!(shell.screen()[6 + n], format!("     {n}"));
            detailed(&mut shell, &format!("     {n}"));
        }
    }
}
