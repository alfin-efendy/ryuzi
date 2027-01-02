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
                id: String::new(),
                kind: grouped::Kind::Read,
                path: Some(format!("{name}.txt")),
                failed: false,
                detail: Some((format!("● Read({name}.txt)"), vec!["Read 3 lines".into()])),
            })
            .to_vec(),
    )
}

/// The view of a transcript that fits the screen.
const UNSCROLLED: selection::View = selection::View {
    skipped: 0,
    shown: 35,
};

/// The transcript's view of `shell` as drawn now.
fn view_of(shell: &Shell) -> selection::View {
    let (_, skipped, shown) = shell
        .frame(None, 120, 40)
        .1
        .transcript_view(120, 40)
        .expect("a transcript view");
    selection::View { skipped, shown }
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
    ]
    .into();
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
    assert_eq!(shell.selection.range(view_of(&shell)).unwrap().1.column, 43);
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
    shell.transcript[3] = Entry::reply("changed".into());
    assert!(shell.screen().iter().any(|row| row.contains("changed")));
}

#[test]
fn a_new_entry_lays_out_no_reply_again() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    grow(&mut shell, 1);
    shell.screen();
    let laid = view::REPLY_LAYOUTS.get();
    grow(&mut shell, 4);
    let screen = shell.screen();
    assert_eq!(view::REPLY_LAYOUTS.get() - laid, 1);
    for text in ["READ-DONE".to_owned(), numbered(1), numbered(6)] {
        assert!(screen.iter().any(|row| row.contains(&text)), "{text}");
    }
    // Another width has other rows.
    let narrow = shell.frame(None, 60, 40).1;
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 40));
    (&narrow).render(buf.area, &mut buf);
    assert_eq!(view::REPLY_LAYOUTS.get() - laid, 4);
}

/// Only what changed is laid out again, with what stands after it.
#[test]
fn a_changed_entry_lays_out_none_above_it_again() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    (0..50).for_each(|at| grow(&mut shell, at));
    let count = shell.transcript.len();
    let command = |line: &str| Entry::Shell {
        line: line.into(),
        result: (0..9).map(numbered).collect(),
    };
    let mut laid = |change: &dyn Fn(&mut view::Entries)| {
        shell.screen();
        let before = view::ENTRY_LAYOUTS.get();
        change(&mut shell.transcript);
        let screen = shell.screen();
        (view::ENTRY_LAYOUTS.get() - before, screen)
    };
    assert_eq!(laid(&|_| {}).0, 0);
    assert_eq!(laid(&|all| all.push(Entry::reply("new".into()))).0, 1);
    let (streamed, screen) = laid(&|all| *all.last_mut().unwrap() = Entry::reply("newer".into()));
    assert_eq!(streamed, 1);
    assert!(screen.iter().any(|row| row == "● newer"), "{screen:#?}");
    assert_eq!(laid(&|all| drop(all.pop())).0, 0);
    assert_eq!(laid(&|all| drop(all.remove(count - 3))).0, 2);
    assert_eq!(laid(&|all| all.push(command("first"))).0, 1);
    // The output of a command before the last is cut shorter, and whole again once it is the last.
    let more = |screen: &[String]| screen.iter().filter(|row| row.contains("lines")).count();
    let (commands, screen) =
        laid(&|all| all.extend([Entry::reply("between".into()), command("second")]));
    assert_eq!((commands, more(&screen)), (3, 1), "{screen:#?}");
    let (whole, screen) = laid(&|all| drop(all.pop()));
    assert_eq!((whole, more(&screen)), (2, 0), "{screen:#?}");
}

/// The rows of an entry that takes the place of any other stand as in a layout made afresh, which
/// every layout of a test is compared with: under an opened entry, of a kind that has no blank row
/// over it or no row at all, before the last shell command and after it.
#[test]
fn each_kind_of_entry_takes_the_place_of_each_other() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let (line, result) = ("wait".to_owned(), (0..9).map(numbered).collect::<Vec<_>>());
    let kinds = [
        Entry::reply(
            "one

```sh
echo two
```"
            .into(),
        ),
        Entry::Submitted {
            line: line.clone(),
            result: result.clone(),
        },
        group(),
        Entry::Refusal("No.".into()),
        Entry::Shell { line, result },
        Entry::Summary("not shown".into()),
        Entry::CallError {
            shown: "Error: no such tool".into(),
            detail: vec!["● Tool()".into()],
        },
        Entry::Agent {
            row: "● Agent(a)".into(),
            result: Some("It found nothing.".into()),
            done: None,
            prompt: "Look.".into(),
            calls: Vec::new(),
            label: "model".into(),
            managed: false,
        },
    ];
    shell.transcript = kinds
        .iter()
        .chain(&kinds)
        .cloned()
        .collect::<Vec<_>>()
        .into();
    type Change = fn(&mut view::Frame);
    let changes: [Change; 4] = [
        |_| {},
        |frame| frame.opened = (0..16).collect(),
        |frame| frame.focus = true,
        |frame| frame.detailed = true,
    ];
    let lay = |shell: &Shell, change: Change| {
        let mut frame = shell.frame(None, 60, 40).1;
        change(&mut frame);
        frame.transcript_view(60, 40).unwrap();
    };
    for change in changes {
        for at in 0..kinds.len() + 1 {
            for kind in &kinds {
                lay(&shell, change);
                let was = shell.transcript.splice(at..=at, [kind.clone()]);
                lay(&shell, change);
                shell.transcript.splice(at..=at, was);
            }
        }
    }
}

/// The mark of a running call blinks and its time goes on under the entries, which are not laid out
/// again for it.
#[test]
fn a_running_call_lays_out_no_entry_again() {
    let mut boot = Boot::default();
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let call = Content::ToolUse(ToolUse {
        id: "toolu_wait".into(),
        name: "Bash".into(),
        input: serde_json::json!({"command": "wait"})
            .as_object()
            .unwrap()
            .clone(),
    });
    let turns = vec![vec![call], text("Waited.")];
    let held = Some(("wait", release.clone()));
    let (mut shell, record) = tool_shell(&mut boot, turns, allow_bash(), held);
    shell.enter("Wait.");
    shell.wait(|_| record.ran().len() == 1);
    shell.screen();
    let layouts = view::LAYOUTS.get();
    let now = Instant::now();
    let screens = (0..8).map(|half| {
        let at = now + Duration::from_millis(500 * half);
        drawn(&shell.frame_at(None, WIDTH, HEIGHT, at).1, WIDTH, HEIGHT)
    });
    let screens: std::collections::HashSet<_> = screens.collect();
    assert!(screens.len() > 2, "{screens:#?}");
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
}

/// A prompt can be hundreds of kilobytes long: it is laid out once, not with each entry after it.
#[test]
fn a_new_entry_lays_out_no_prompt_again() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let prompt = |shell: &mut Shell<'_>, line: &str| {
        shell.transcript.push(Entry::Submitted {
            line: line.into(),
            result: Vec::new(),
        });
    };
    shell.screen();
    let laid = view::ECHO_LAYOUTS.get();
    prompt(&mut shell, "the first prompt");
    shell.screen();
    assert_eq!(view::ECHO_LAYOUTS.get() - laid, 1);
    prompt(&mut shell, "the second prompt");
    let screen = shell.screen();
    assert_eq!(view::ECHO_LAYOUTS.get() - laid, 2);
    for text in ["❯ the first prompt", "❯ the second prompt"] {
        assert!(screen.iter().any(|row| row.trim_end() == text), "{text}");
    }
    // Another width has other rows, also of the prompt before both.
    let narrow = shell.frame(None, 14, 40).1;
    let mut buf = Buffer::empty(Rect::new(0, 0, 14, 40));
    (&narrow).render(buf.area, &mut buf);
    assert_eq!(view::ECHO_LAYOUTS.get() - laid, 5);
}

/// What is kept of a prompt is what it would be laid out to now, whatever changed since: the
/// width, the theme, the pointer's glyph, the verbose and the detailed transcript, an entry
/// opened by a click.
#[test]
fn a_kept_prompt_looks_as_one_laid_out_anew() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let line = format!(
        "{}\n\n  indented e\u{301} \u{754c}\u{754c}",
        "word ".repeat(70)
    );
    let result = vec!["one".to_owned(), "two".to_owned()];
    shell.transcript.extend([
        Entry::Submitted {
            line,
            result: Vec::new(),
        },
        Entry::SlashPrompt {
            line: format!("/review {}", "word ".repeat(40)),
            result: result.clone(),
        },
        Entry::Submitted {
            line: "/compact".into(),
            result,
        },
    ]);
    type Change = fn(&mut view::Frame);
    let changes: [Change; 5] = [
        |_| {},
        |frame| frame.verbose = true,
        |frame| frame.detailed = true,
        |frame| frame.opened = vec![1, 3],
        |frame| frame.colours = theme::Colours::default(),
    ];
    let same = || {
        for width in [120, 60, 120] {
            for (at, change) in changes.iter().enumerate() {
                let draw = |kept: bool| {
                    let mut frame = shell.frame(None, width, 60).1;
                    change(&mut frame);
                    if !kept {
                        frame.layout = None;
                    }
                    let mut buf = Buffer::empty(Rect::new(0, 0, width as u16, 60));
                    (&frame).render(buf.area, &mut buf);
                    buf
                };
                assert_eq!(draw(true), draw(false), "{width} cells, change {at}");
            }
        }
    };
    same();
    glyphs::with_fallback(same);
    same();
}

/// A prompt that has left the transcript, as by /clear, is laid out again when it comes back.
#[test]
fn a_kept_prompt_goes_with_its_entry() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.screen();
    let entries = std::mem::take(&mut shell.transcript);
    shell.screen();
    shell.transcript = entries;
    let laid = view::ECHO_LAYOUTS.get();
    shell.screen();
    assert_eq!(view::ECHO_LAYOUTS.get() - laid, 1);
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
        edited: Default::default(),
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
        .range(UNSCROLLED)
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
        edited: Default::default(),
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

/// A line after a list item wraps under the item's text, and a copy joins its rows without that
/// indent (R13; ticket 133).
#[test]
fn a_copy_joins_the_rows_of_a_line_after_a_list_item() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let line = "ab ".repeat(37) + "lastword";
    shell.transcript[2] = Entry::reply(format!("- item\n{line}"));
    let row = row_of(&shell, "- item") + 1;
    assert_eq!(shell.screen()[row + 1], "    lastword");
    report(
        &mut shell,
        &format!("\x1b[<0;3;{row}M\x1b[<32;12;{}M", row + 2),
        Instant::now(),
    );
    assert_eq!(shell.selected_text(), format!("- item\n  {line}"));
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
        shell.selection.range(UNSCROLLED).unwrap().1,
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

// fixed-selection-scroll-120x40.json. The releases run with copyOnSelect false, so the unit tests
// never write a clipboard. The conhost replays compare the writes through the stand-in.

/// A transcript long enough that the view follows it: `Line001` to `Line060`.
fn followed(boot: &mut Boot) -> Shell<'_> {
    let mut shell = start(boot);
    let lines: Vec<_> = (1..=60).map(numbered).collect();
    shell.transcript.push(Entry::reply(lines.join("\n")));
    shell
}

fn numbered(line: usize) -> String {
    format!("Line{line:03} sierra tango")
}

/// Append a reply of three lines from `first`, which scrolls the followed view four rows.
fn grow(shell: &mut Shell, first: usize) {
    let lines: Vec<_> = (first..first + 3).map(numbered).collect();
    shell.transcript.push(Entry::reply(lines.join("\n")));
}

/// A report of `button` at the zero-based screen cell (`row`, `column`).
fn pointer(shell: &mut Shell, button: u8, row: usize, column: usize, released: bool) {
    let end = if released { 'm' } else { 'M' };
    let raw = format!("\x1b[<{button};{};{}{end}", column + 1, row + 1);
    report(shell, &raw, Instant::now());
}

fn press_at(shell: &mut Shell, row: usize, column: usize) {
    pointer(shell, 0, row, column, false);
    shell.selection.copy_on_select = Some(false);
}

fn move_to(shell: &mut Shell, row: usize, column: usize) {
    pointer(shell, 32, row, column, false);
}

fn release_at(shell: &mut Shell, row: usize, column: usize) {
    pointer(shell, 0, row, column, true);
}

/// The runs of cells drawn in inverse video, the composer's cursor left out where it stands alone.
fn inverse(shell: &Shell) -> Vec<(usize, usize, usize)> {
    let buf = painted(shell);
    // The draft of these tests is one row of ASCII, after the pointer's two cells.
    let cursor = shell.composer.draft().cursor() + 2;
    let reversed = |row: usize, column: usize| {
        buf[(column as u16, row as u16)]
            .modifier
            .contains(Modifier::REVERSED)
    };
    let alone = !reversed(37, cursor - 1) && !reversed(37, cursor + 1);
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for row in 0..40 {
        for column in 0..120 {
            if !reversed(row, column) || (alone && (row, column) == (37, cursor)) {
                continue;
            }
            match runs.last_mut() {
                Some(run) if run.0 == row && run.2 == column => run.2 += 1,
                _ => runs.push((row, column, column + 1)),
            }
        }
    }
    runs
}

fn row_of(shell: &Shell, text: &str) -> usize {
    let rows = shell.screen();
    rows.iter()
        .position(|row| row.contains(text))
        .unwrap_or_else(|| panic!("no row with {text}: {rows:#?}"))
}

/// The text of the numbered lines `from` to `to`, from the first line's `sierra` up to the last
/// one's.
fn sierra_to_sierra(from: usize, to: usize) -> String {
    let mut lines = vec!["sierra tango".to_owned()];
    lines.extend((from + 1..to).map(numbered));
    lines.push(format!("Line{to:03} sierra"));
    lines.join("\n")
}

#[test]
fn a_selection_below_the_transcript_stays_while_it_scrolls() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    // The draft, held across a scroll, moved and released.
    press_at(&mut shell, 37, 8);
    move_to(&mut shell, 37, 11);
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), [(37, 8, 12)]);
    move_to(&mut shell, 37, 12);
    release_at(&mut shell, 37, 12);
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell), [(37, 8, 13)]);
    assert_eq!(shell.selected_text(), "bravo");
    // The footer, by the wheel.
    press_at(&mut shell, 39, 4);
    move_to(&mut shell, 39, 12);
    release_at(&mut shell, 39, 12);
    let footer = shell.selected_text();
    pointer(&mut shell, 64, 20, 30, false);
    let rows = shell.screen();
    assert!(
        !rows.iter().any(|row| row.contains(&numbered(66))),
        "{rows:#?}"
    );
    assert_eq!(inverse(&shell), [(39, 4, 13)]);
    assert_eq!(shell.selected_text(), footer);
}

#[test]
fn a_drag_in_the_transcript_moves_its_anchor_with_the_text_and_keeps_its_end_under_the_pointer() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    let row = row_of(&shell, &numbered(40));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, row + 2, 15);
    grow(&mut shell, 61);
    let mut held = vec![(row - 4, 10, 120)];
    held.extend((row - 3..row + 2).map(|row| (row, 2, 120)));
    held.push((row + 2, 2, 16));
    assert_eq!(inverse(&shell), held);
    assert_eq!(shell.selected_text(), sierra_to_sierra(40, 46));
    move_to(&mut shell, row + 4, 15);
    release_at(&mut shell, row + 4, 15);
    assert_eq!(shell.selected_text(), sierra_to_sierra(40, 48));
    // Released inside the box: both ends go with the text, also out of view.
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell)[0], (row - 8, 10, 120));
    assert_eq!(inverse(&shell).last(), Some(&(row, 2, 16)));
    for first in [67, 70, 73, 76, 79, 82, 85, 88] {
        grow(&mut shell, first);
    }
    assert_eq!(inverse(&shell), []);
    assert_eq!(shell.selected_text(), sierra_to_sierra(40, 48));
}

#[test]
fn a_drag_from_the_draft_into_the_transcript_stays_on_its_cells() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    press_at(&mut shell, 37, 12);
    move_to(&mut shell, 30, 9);
    let cells = inverse(&shell);
    // Scrolled four rows, row 31 shows a blank row between replies, which is selected from its
    // first cell.
    let mut moved = cells.clone();
    assert_eq!(moved[1], (31, 2, 120));
    moved[1].1 = 0;
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), moved);
    release_at(&mut shell, 30, 9);
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell), moved);
    // The copy reads what those cells show now.
    let shown: String = shell.screen()[30].chars().skip(9).collect();
    let text = shell.selected_text();
    assert!(text.starts_with(shown.trim_end()), "{text}");
    assert!(text.ends_with("❯\u{a0}Alpha bravo"), "{text}");
}

#[test]
fn a_drag_into_the_draft_moves_its_anchor_while_held_and_nothing_after_its_release() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    let row = row_of(&shell, &numbered(56));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, 37, 6);
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell)[0], (row - 4, 10, 120));
    assert_eq!(inverse(&shell).last(), Some(&(37, 0, 7)));
    release_at(&mut shell, 37, 6);
    let cells = inverse(&shell);
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell)[0], cells[0]);
    assert_eq!(inverse(&shell).last(), cells.last());
    let text = shell.selected_text();
    let shown: String = shell.screen()[row - 4].chars().skip(10).collect();
    assert!(
        text.starts_with(&format!("{}\n", shown.trim_end())),
        "{text}"
    );
    assert!(text.ends_with("❯\u{a0}Alpha"), "{text}");
}

#[test]
fn an_anchor_scrolled_out_before_a_release_below_the_transcript_is_still_copied() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    let row = row_of(&shell, &numbered(29));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, 37, 6);
    grow(&mut shell, 61);
    release_at(&mut shell, 37, 6);
    grow(&mut shell, 64);
    let runs = inverse(&shell);
    assert_eq!((runs[0].0, runs[0].1), (1, 2), "{runs:?}");
    // The rows the anchor scrolled through before the release, then the screen from row 1.
    let text = shell.selected_text();
    let first = shell.screen()[1].trim().to_owned();
    assert!(text.starts_with("sierra tango\n"), "{text}");
    assert!(text.contains(&format!("\n{first}\n")), "{text}");
    assert!(text.ends_with("❯\u{a0}Alpha"), "{text}");
}

#[test]
fn a_selection_from_row_zero_stays_on_its_cells() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    press_at(&mut shell, 0, 10);
    move_to(&mut shell, 2, 15);
    release_at(&mut shell, 2, 15);
    let cells = inverse(&shell);
    assert_eq!(cells, [(0, 10, 120), (1, 2, 120), (2, 2, 16)]);
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), cells);
}

#[test]
fn a_drag_up_to_row_zero_is_drawn_there_and_stays_once_released() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    press_at(&mut shell, 2, 15);
    move_to(&mut shell, 0, 10);
    let cells = [(0, 10, 120), (1, 2, 120), (2, 2, 16)];
    assert_eq!(inverse(&shell), cells);
    release_at(&mut shell, 0, 10);
    // Only the anchor is inside the scroll box, so nothing moves (chunk-jejvrp4j.js
    // `followScroll`).
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), cells);
    let shown: String = shell.screen()[0].chars().skip(10).collect();
    let text = shell.selected_text();
    assert!(
        text.starts_with(&format!(
            "{}
",
            shown.trim_end()
        )),
        "{text}"
    );
}

#[test]
fn an_anchor_the_wheel_takes_below_the_transcript_is_held_on_its_last_row() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    let row = row_of(&shell, &numbered(56));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, 37, 6);
    for _ in 0..6 {
        pointer(&mut shell, 64, 20, 30, false);
    }
    // The anchor keeps its column there (chunk-jejvrp4j.js `Sx`).
    let held = [(34, 10, 120), (35, 0, 120), (36, 0, 120), (37, 0, 7)];
    assert_eq!(inverse(&shell), held);
    release_at(&mut shell, 37, 6);
    assert_eq!(inverse(&shell), held);
    pointer(&mut shell, 64, 20, 30, false);
    assert_eq!(inverse(&shell), held);
}

/// What the copy of [`release_after_scroll`]'s selection starts with.
fn scrolled_off() -> String {
    let lines: Vec<_> = (30..=60).map(numbered).collect();
    format!(
        "sierra tango
{}
",
        lines.join(
            "
"
        )
    )
}

/// A drag from `Line029` to the composer's upper rule, held until its first rows have scrolled out
/// of view and released there.
fn release_after_scroll(shell: &mut Shell) {
    let row = row_of(shell, &numbered(29));
    press_at(shell, row, 10);
    move_to(shell, 36, 6);
    for first in (61..97).step_by(3) {
        grow(shell, first);
    }
    release_at(shell, 36, 6);
    assert!(shell.selected_text().starts_with(&scrolled_off()));
}

#[test]
fn rows_scrolled_out_before_a_release_are_copied_wherever_the_view_then_is() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    release_after_scroll(&mut shell);
    // The view goes back above those rows.
    for _ in 0..100 {
        pointer(&mut shell, 64, 20, 30, false);
    }
    let text = shell.selected_text();
    assert!(text.starts_with(&scrolled_off()), "{text}");
}

/// A prompt that wraps over several rows is copied as the line it was, also when its first and
/// middle rows have scrolled out of view (fixtures/terminal/copy-soft-wraps-120x40.json, prompt).
#[test]
fn a_joined_text_is_copied_after_its_middle_row_scrolled_out_of_view() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    let prompt = (1..=60)
        .map(|n| format!("word{n:02}"))
        .collect::<Vec<_>>()
        .join(" ");
    shell.transcript.push(Entry::Submitted {
        line: prompt.clone(),
        result: vec![],
    });
    shell.transcript.push(Entry::reply(
        (1..=60).map(numbered).collect::<Vec<_>>().join("\n"),
    ));
    for _ in 0..100 {
        pointer(&mut shell, 64, 20, 30, false);
    }
    let first = shell
        .screen()
        .iter()
        .position(|row| row.starts_with("❯ word01"))
        .unwrap();
    press_at(&mut shell, first, 0);
    move_to(&mut shell, first + 3, 119);
    release_at(&mut shell, first + 3, 119);
    for _ in 0..100 {
        pointer(&mut shell, 65, 20, 30, false);
        if !shell.screen().iter().any(|row| row.contains("word30")) {
            break;
        }
    }
    let shown = shell.screen();
    assert!(!shown.iter().any(|row| row.contains("word30")), "{shown:?}");
    assert_eq!(shell.selected_text(), format!("❯ {prompt}"));
}

/// The bullet of a call's row is selected with it (fixtures/terminal/copy-soft-wraps-120x40.json,
/// bash and write). The bullet of a row that names no call is not: the reference draws it in a box
/// that a selection leaves out (chunk-mkqsfv3s.js `Qi`, used by `OS`, `Ow`, `jw` and `fm` of
/// chunk-d6s07s7y.js).
#[test]
fn only_a_calls_bullet_is_copied_with_its_row() {
    let copied = |entry: Entry, title: &str| {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        shell.transcript.push(entry);
        let row = row_of(&shell, title);
        press_at(&mut shell, row, 0);
        move_to(&mut shell, row, 119);
        release_at(&mut shell, row, 119);
        shell.selected_text()
    };
    let answered = |row: &str| Entry::Answered {
        row: row.into(),
        result: vec!["done".into()],
    };
    let rows = |row: &str| Entry::Rows(vec![row.into(), "  ⎿ \u{a0}done".into()]);
    for title in [
        "Entered plan mode",
        "Answered Ryuzi's questions:",
        "Declined to answer Ryuzi's questions:",
    ] {
        assert_eq!(copied(answered(&format!("● {title}")), title), title);
    }
    let title = "Summarized conversation";
    assert_eq!(copied(rows(&format!("● {title}")), title), title);
    for title in [
        "● Skill(review)",
        "● Updated plan",
        "● 2 background agents launched (↓ to manage)",
    ] {
        assert_eq!(copied(rows(title), title), title);
    }
    let title = "● Update(notes.txt)";
    assert_eq!(copied(answered(title), title), title);
}

#[test]
fn a_shift_key_back_into_the_transcript_keeps_the_rows_scrolled_out() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    release_after_scroll(&mut shell);
    report(&mut shell, "\x1b[1;2A\x1b[1;2A", Instant::now());
    assert_eq!(inverse(&shell).last(), Some(&(34, 2, 7)));
    let text = shell.selected_text();
    assert!(text.starts_with(&scrolled_off()), "{text}");
}

#[test]
fn a_shift_key_back_into_a_transcript_that_grew_keeps_the_rows_scrolled_out() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    release_after_scroll(&mut shell);
    grow(&mut shell, 97);
    report(&mut shell, "\x1b[1;2A\x1b[1;2A", Instant::now());
    assert_eq!(inverse(&shell).last(), Some(&(34, 2, 7)));
    // The rows from before the release, then those shown now (chunk-jejvrp4j.js `wx`).
    let first = shell.screen()[1].trim().to_owned();
    let text = shell.selected_text();
    assert!(text.starts_with(&scrolled_off()), "{text}");
    assert!(
        text.contains(&format!(
            "
{first}
"
        )),
        "{text}"
    );
}

#[test]
fn rows_scrolled_below_a_drag_to_row_zero_are_still_copied() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    let row = row_of(&shell, &numbered(56));
    press_at(&mut shell, row, 13);
    move_to(&mut shell, 0, 10);
    for _ in 0..6 {
        pointer(&mut shell, 64, 20, 30, false);
    }
    release_at(&mut shell, 0, 10);
    let ends = |shell: &Shell| {
        let cells = inverse(shell);
        (cells[0], cells[cells.len() - 1])
    };
    assert_eq!(ends(&shell), ((0, 10, 120), (34, 2, 120)));
    let end = "
Line055 sierra tango
Line056 sier";
    let text = shell.selected_text();
    assert!(text.ends_with(end), "{text}");
    pointer(&mut shell, 64, 20, 30, false);
    assert_eq!(ends(&shell), ((0, 10, 120), (34, 2, 120)));
    let text = shell.selected_text();
    assert!(text.ends_with(end), "{text}");
}

#[test]
fn a_shift_key_leaves_a_selection_scrolled_out_of_view_alone() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    let row = row_of(&shell, &numbered(40));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, row + 1, 15);
    release_at(&mut shell, row + 1, 15);
    for first in (61..97).step_by(3) {
        grow(&mut shell, first);
    }
    assert_eq!(inverse(&shell), []);
    report(&mut shell, "\x1b[1;2C\x1b[1;2B", Instant::now());
    assert_eq!(inverse(&shell), []);
    assert_eq!(shell.selected_text(), sierra_to_sierra(40, 41));
}

/// A double click on 'bravo' in the draft.
fn double_click(shell: &mut Shell, row: usize, column: usize) {
    press_at(shell, row, column);
    release_at(shell, row, column);
    press_at(shell, row, column);
}

#[test]
fn a_double_click_in_the_draft_keeps_its_word_and_shift_extends_from_where_it_is_drawn() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    double_click(&mut shell, 37, 9);
    release_at(&mut shell, 37, 9);
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), [(37, 8, 13)]);
    report(&mut shell, "\x1b[1;2C", Instant::now());
    assert_eq!(inverse(&shell), [(37, 8, 14)]);
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell), [(37, 8, 14)]);
    assert_eq!(shell.selected_text(), "bravo");
}

#[test]
fn a_word_drag_keeps_its_unit_while_the_transcript_scrolls() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    let row = row_of(&shell, &numbered(40));
    double_click(&mut shell, row, 11);
    grow(&mut shell, 61);
    // The word goes with the text and the other end stays where the word ended on the screen.
    let runs = inverse(&shell);
    assert_eq!(runs[0], (row - 4, 10, 120));
    assert_eq!(runs.last(), Some(&(row, 2, 16)));
    move_to(&mut shell, row + 1, 18);
    assert_eq!(inverse(&shell).last(), Some(&(row + 1, 2, 22)));
    // Before the word, the drag starts from the word's end.
    move_to(&mut shell, row - 8, 3);
    assert_eq!(inverse(&shell)[0], (row - 8, 2, 120));
    assert_eq!(inverse(&shell).last(), Some(&(row - 4, 2, 16)));
}

#[test]
fn a_selection_in_the_help_panel_stays_while_the_reply_scrolls_under_it() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    shell.conversation.show_help(super::super::help::Panel::new(
        Vec::new(),
        [&["! for shell mode"], &[], &[]],
        false,
    ));
    let row = row_of(&shell, "! for shell mode");
    press_at(&mut shell, row, 4);
    move_to(&mut shell, row, 12);
    release_at(&mut shell, row, 12);
    let cells = |shell: &Shell| -> Vec<_> {
        let runs = inverse(shell);
        runs.into_iter().filter(|run| run.0 == row).collect()
    };
    assert_eq!(cells(&shell), [(row, 4, 13)]);
    grow(&mut shell, 61);
    assert!(shell.screen().iter().any(|row| row.contains(&numbered(63))));
    assert_eq!(cells(&shell), [(row, 4, 13)]);
    assert_eq!(shell.selected_text(), "for shell");
}

#[test]
fn a_copy_over_the_spinner_row_reads_the_spinner() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    // The spinner's glyph would change between the two looks at it.
    shell.conversation = shell.conversation.with_reduced_motion(true);
    shell.enter("Go on.");
    type_text(&mut shell, "Alpha bravo charlie");
    let spinner = row_of(&shell, "…");
    let shown = shell.screen()[spinner].trim_end().to_owned();
    // From the transcript into the draft, and inside the transcript's box alone.
    for (end, column) in [(37, 6), (spinner, 40)] {
        press_at(&mut shell, spinner - 4, 2);
        move_to(&mut shell, end, column);
        release_at(&mut shell, end, column);
        let text = shell.selected_text();
        assert!(text.contains(&shown), "{shown} not in {text}");
        report(&mut shell, "\x1b[<0;60;20M\x1b[<0;60;20m", Instant::now());
        report(&mut shell, "\x1b[<0;60;10M\x1b[<0;60;10m", Instant::now());
    }
}

#[test]
fn a_selection_scrolled_wholly_out_of_view_no_longer_hides_the_jump_hint() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    let row = row_of(&shell, &numbered(50));
    press_at(&mut shell, row, 10);
    move_to(&mut shell, row + 1, 15);
    release_at(&mut shell, row + 1, 15);
    let hint = |shell: &Shell| {
        shell
            .screen()
            .iter()
            .any(|row| row.contains("Jump to bottom"))
    };
    pointer(&mut shell, 64, 20, 30, false);
    assert!(!inverse(&shell).is_empty(), "{:#?}", shell.screen());
    assert!(!hint(&shell), "{:#?}", shell.screen());
    for _ in 0..12 {
        pointer(&mut shell, 64, 20, 30, false);
    }
    assert_eq!(inverse(&shell), []);
    assert!(hint(&shell), "{:#?}", shell.screen());
}

#[test]
fn a_triple_click_keeps_its_row_while_the_transcript_scrolls() {
    let mut boot = Boot::default();
    let mut shell = followed(&mut boot);
    type_text(&mut shell, "Alpha bravo charlie");
    // In the draft the row stays where it is.
    double_click(&mut shell, 37, 9);
    release_at(&mut shell, 37, 9);
    press_at(&mut shell, 37, 9);
    release_at(&mut shell, 37, 9);
    grow(&mut shell, 61);
    assert_eq!(inverse(&shell), [(37, 0, 120)]);
    // In the transcript, held, the row goes with its text and the other end stays.
    let row = row_of(&shell, &numbered(40));
    double_click(&mut shell, row, 11);
    release_at(&mut shell, row, 11);
    press_at(&mut shell, row, 11);
    grow(&mut shell, 64);
    assert_eq!(inverse(&shell)[0], (row - 4, 2, 120));
    assert_eq!(inverse(&shell).last(), Some(&(row, 2, 120)));
    move_to(&mut shell, row + 1, 5);
    assert_eq!(inverse(&shell)[0], (row - 4, 2, 120));
    assert_eq!(inverse(&shell).last(), Some(&(row + 1, 2, 120)));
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
            id: String::new(),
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
        ]
        .into();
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
            }]
            .into();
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

/// The reference reads a URL from the cells of the screen (chunk-jejvrp4j.js `yx`): the rows of
/// one that scrolled out, or that the pinned prompt covers, are no part of it, so without its
/// scheme the word rule selects.
#[test]
fn a_double_click_reads_only_the_rows_of_a_url_that_are_on_the_screen() {
    let part = format!("{}?{}", "m".repeat(50), "n".repeat(67));
    let url = format!("https://a.invalid/{}{part}{part}end", "a".repeat(100));
    let word = "n".repeat(67);
    // The screen row of the URL's first row (-1 above the screen), whether the transcript is
    // scrolled up, which pins the prompt over row 0, and what a double click selects two rows on.
    for (first, scrolled, expected) in [
        (0, false, &part),
        (-1, false, &word),
        (1, true, &part),
        (0, true, &word),
        (-1, true, &word),
    ] {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        let mut lay = |lines: usize| {
            shell.transcript = vec![
                Entry::Submitted {
                    line: "Show it.".into(),
                    result: vec![],
                },
                Entry::reply(url.clone()),
                Entry::reply(vec!["filler"; lines].join("\n")),
            ]
            .into();
            let (_, frame) = shell.frame(None, 120, 40);
            let (above, skipped, _) = frame.transcript_view(120, 40).unwrap();
            let at = above.rows.iter().position(|row| row.contains("https://"));
            (at.unwrap().checked_add_signed(-first).unwrap(), skipped)
        };
        let (top, skipped) = lay(60);
        if scrolled {
            shell.scroll = skipped - top;
        } else {
            assert_eq!(lay(60 + top - skipped), (top, top));
        }
        let row = first + 3;
        let click = format!("\x1b[<0;100;{row}M\x1b[<0;100;{row}m");
        report(&mut shell, &format!("{click}{click}"), Instant::now());
        assert_eq!(
            &shell.selected_text(),
            expected,
            "first row {first}, scrolled {scrolled}"
        );
    }
}

// right-click-120x40.json. Each shell reads its own clipboard text, never the machine's.

/// A press of the right button at the zero-based (row, column) `press` and its release at
/// `release`.
fn right_click(shell: &mut Shell, press: (usize, usize), release: (usize, usize)) {
    report(
        shell,
        &format!(
            "\x1b[<2;{};{}M\x1b[<2;{};{}m",
            press.1 + 1,
            press.0 + 1,
            release.1 + 1,
            release.0 + 1
        ),
        Instant::now(),
    );
}

#[test]
fn a_right_click_pastes_the_clipboard_text_into_the_draft() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.clipboard_text = || Some("QQ".into());
    type_text(&mut shell, "ab ");
    right_click(&mut shell, (20, 20), (20, 20));
    assert_eq!(shell.composer.draft().text(), "ab QQ");
}

#[test]
fn a_right_release_two_cells_from_the_press_pastes_nothing() {
    for (release, draft) in [
        ((20, 21), "QQ"),
        ((21, 21), "QQ"),
        ((19, 19), "QQ"),
        ((20, 22), ""),
        ((22, 20), ""),
        ((18, 18), ""),
    ] {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        shell.clipboard_text = || Some("QQ".into());
        right_click(&mut shell, (20, 20), release);
        assert_eq!(
            shell.composer.draft().text(),
            draft,
            "released at {release:?}"
        );
    }
}

#[test]
fn an_empty_clipboard_leaves_the_screen_as_it_was() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.clipboard_text = || None;
    type_text(&mut shell, "abc");
    let before = shell.screen();
    right_click(&mut shell, (20, 20), (20, 20));
    assert_eq!(shell.composer.draft().text(), "abc");
    assert_eq!(shell.screen(), before);
}

#[test]
fn a_right_click_clears_the_selection_and_reads_no_clipboard() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.clipboard_text = || panic!("a right click on a selection reads no clipboard");
    type_text(&mut shell, "abc");
    let now = Instant::now();
    report(&mut shell, "\x1b[<0;3;2M", now);
    shell.selection.copy_on_select = Some(false);
    report(&mut shell, "\x1b[<32;20;2M\x1b[<0;20;2m", now);
    assert!(shell.selection.shown());
    right_click(&mut shell, (20, 20), (20, 20));
    assert!(!shell.selection.shown());
    assert_eq!(shell.composer.draft().text(), "abc");
}

#[test]
fn a_right_click_between_two_presses_starts_the_click_count_over() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.clipboard_text = || None;
    let row = shell
        .screen()
        .iter()
        .position(|row| row.contains("READ-DONE"))
        .unwrap();
    let press = format!("\x1b[<0;4;{}M", row + 1);
    let release = format!("\x1b[<0;4;{}m", row + 1);
    let now = Instant::now();
    report(&mut shell, &format!("{press}{release}"), now);
    right_click(&mut shell, (20, 20), (20, 20));
    let next = now + Duration::from_millis(100);
    report(&mut shell, &press, next);
    assert!(!shell.selection.shown(), "the second press is a first one");
    report(&mut shell, &release, next);
    report(&mut shell, &press, next + Duration::from_millis(100));
    assert!(shell.selection.shown(), "the third press is the second");
}

/// chunk-jejvrp4j.js `pasteOnButtonRelease`: any button's release ends the right button's
/// press, so with both held the left one's release leaves no right click.
#[test]
fn a_left_release_before_the_right_one_leaves_no_right_click() {
    for held in [
        "\x1b[<0;21;21M\x1b[<2;21;21M\x1b[<0;21;21m",
        "\x1b[<2;21;21M\x1b[<0;21;21m",
    ] {
        let mut boot = Boot::default();
        let mut shell = start(&mut boot);
        shell.clipboard_text = || Some("QQ".into());
        report(&mut shell, held, Instant::now());
        report(&mut shell, "\x1b[<2;21;21m", Instant::now());
        assert_eq!(shell.composer.draft().text(), "", "{held:?}");
        right_click(&mut shell, (20, 20), (20, 20));
        assert_eq!(shell.composer.draft().text(), "QQ", "{held:?}");
    }
}

/// A bracketed paste ends a chord that waits for its next key, and so does a right click's.
#[test]
fn a_right_click_paste_ends_a_waiting_chord() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot);
    shell.clipboard_text = || Some("QQ".into());
    type_text(&mut shell, "ab");
    report(&mut shell, "\x18", Instant::now());
    right_click(&mut shell, (20, 20), (20, 20));
    assert_eq!(shell.composer.draft().text(), "abQQ");
    shell.key(Key::CtrlC);
    assert_eq!(shell.composer.draft().text(), "");
}
