//! The transcript beside the changes of /diff: what reads its width takes the narrower one
//! (fixtures/terminal/diff-sidebar-120x40.json).
use super::*;
use crate::domain::patch;
use crate::domain::working_diff::{placed, Body, ChangedFile, Changes, WorkingDiff};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

const BORDER: usize = 70;

/// The changes of a repository in which a.txt differs in one line, and `more` further files.
fn changes(more: usize) -> WorkingDiff {
    let file = |path: String| {
        let hunks = placed(patch::hunks("one\ntwo\n", "one\nTWO\n"));
        ChangedFile {
            path,
            before: None,
            added: 1,
            removed: 1,
            body: Body::Lines { hunks, cut: false },
            modified: None,
        }
    };
    let names = (0..more).map(|n| format!("more/{n}.txt"));
    let listed: Vec<_> = (["a.txt".to_owned()].into_iter().chain(names))
        .map(file)
        .collect();
    WorkingDiff::Read(Changes {
        committed: true,
        files: listed.len(),
        added: listed.len(),
        removed: listed.len(),
        listed,
        root: r"D:\p\ws".into(),
    })
}

fn start(boot: &mut Boot, transcript: Vec<Entry>) -> Shell<'_> {
    let mut shell = answering(boot, &[]);
    shell.transcript = transcript.into();
    open(&mut shell);
    shell
}

fn open(shell: &mut Shell) {
    shell.side.open_with(|_| changes(0));
    shell.wait(|shell| shell.screen()[1].contains("1 file changed +1 -1"));
}

fn report(shell: &mut Shell, raw: &str) {
    for input in keys::Parser::default().push(raw) {
        shell.input(input, Instant::now(), 120, 40);
    }
}

/// A mouse report of `button` at the cell (`row`, `column`), counted from 0.
fn mouse(shell: &mut Shell, button: usize, (row, column): (usize, usize), end: char) {
    let raw = format!("\x1b[<{button};{};{}{end}", column + 1, row + 1);
    report(shell, &raw);
}

fn drag(shell: &mut Shell, from: (usize, usize), to: (usize, usize)) {
    mouse(shell, 0, from, 'M');
    mouse(shell, 32, to, 'M');
}

fn reply(text: &str) -> Entry {
    Entry::reply(text.into())
}

fn at(shell: &Shell, text: &str) -> usize {
    let screen = shell.screen();
    screen
        .iter()
        .position(|row| row.contains(text))
        .unwrap_or_else(|| panic!("{text}: {screen:#?}"))
}

#[test]
fn a_long_reply_wraps_before_the_border_and_the_composer_has_the_whole_width() {
    let mut boot = Boot::default();
    let words = "word ".repeat(60);
    let shell = start(&mut boot, vec![reply(&words)]);
    let screen = shell.screen();
    for row in &screen[..36] {
        assert_eq!(row.chars().nth(BORDER), Some('│'), "{row}");
    }
    assert!(screen[36].starts_with(&"─".repeat(120)), "{}", screen[36]);
    let shown: usize = (screen[..36].iter())
        .map(|row| row.matches("word").count())
        .sum();
    assert_eq!(shown, 60);
}

#[test]
fn a_selection_stays_on_its_side_of_the_border() {
    let mut boot = Boot::default();
    let mut shell = start(
        &mut boot,
        vec![reply("alpha bravo"), reply("charlie delta")],
    );
    let first = at(&shell, "alpha");
    let last = at(&shell, "charlie");
    drag(&mut shell, (first, 2), (last, 100));
    assert_eq!(shell.selected_text(), "alpha bravo\n\ncharlie delta");
    // The changes' rows as they are drawn, whole from their border on.
    let line = at(&shell, "-two");
    drag(&mut shell, (line, 71), (line + 1, 119));
    assert_eq!(shell.selected_text(), " 2 -two\n 2 +TWO");
    drag(&mut shell, (line + 1, 119), (line, 3));
    assert_eq!(shell.selected_text(), " 2 -two\n 2 +TWO");
    let (_, frame) = shell.frame(None, 120, 40);
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    let inverse = |column: u16| {
        let cell = &buf[(column, line as u16)];
        cell.modifier.contains(ratatui::style::Modifier::REVERSED)
    };
    assert!(inverse(71) && inverse(119) && !inverse(70) && !inverse(3));
}

#[test]
fn the_pill_the_links_and_the_wheel_are_the_transcripts() {
    let mut boot = Boot::default();
    let lines: String = (0..80).map(|n| format!("- line {n}\n")).collect();
    let mut shell = start(
        &mut boot,
        vec![reply(&lines), reply("https://example.com/a")],
    );
    let row = at(&shell, "https://example.com/a");
    let (_, frame) = shell.frame(None, 120, 40);
    let view = frame.transcript_view(120, 40).unwrap();
    let link = |column| frame.link_at(&view, (120, 40), (row, column), &shell.conversation);
    assert!(link(4).is_some());
    assert!(link(90).is_none());
    drop(frame);
    // The wheel over the changes leaves the transcript where it is.
    mouse(&mut shell, 35, (20, 100), 'M');
    mouse(&mut shell, 64, (20, 100), 'M');
    assert_eq!(shell.scroll, 0);
    mouse(&mut shell, 35, (20, 10), 'M');
    mouse(&mut shell, 64, (20, 10), 'M');
    assert!(shell.scroll > 0);
    let screen = shell.screen();
    let pill = screen.iter().find(|row| row.contains("Jump to bottom"));
    let pill = pill.unwrap_or_else(|| panic!("{screen:#?}"));
    let from = pill.chars().take_while(|cell| *cell == ' ').count();
    let row = at(&shell, "Jump to bottom");
    let column = pill
        .find("Jump")
        .map(|at| pill[..at].chars().count())
        .unwrap();
    assert!(from <= column && column < BORDER, "{pill}");
    mouse(&mut shell, 0, (row, column), 'M');
    mouse(&mut shell, 0, (row, column), 'm');
    assert_eq!(shell.scroll, 0);
}

/// Two quick clicks on `[ ask ]` are two, not one that selects a word.
#[test]
fn a_quick_second_click_presses_again() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    let row = at(&shell, "[ ask ]");
    let click = |shell: &mut Shell| {
        mouse(shell, 0, (row, 114), 'M');
        mouse(shell, 0, (row, 114), 'm');
        shell.conversation.attached.is_some()
    };
    assert!(click(&mut shell));
    assert!(!click(&mut shell));
    assert!(click(&mut shell));
}

/// The preference is a person's: `✕` and /diff write it, and both close the changes.
#[test]
fn the_close_mark_closes_and_the_transcript_has_the_screen_again() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply(&"word ".repeat(30))]);
    let narrow = shell.screen();
    mouse(&mut shell, 0, (0, 118), 'M');
    mouse(&mut shell, 0, (0, 118), 'm');
    let wide = shell.screen();
    assert!(!wide[0].contains('✕'), "{wide:#?}");
    let rows = |screen: &[String]| screen.iter().filter(|row| row.contains("word")).count();
    assert!(rows(&wide) < rows(&narrow));
}

/// Typing goes to the composer until a click or Ctrl+X Tab gives the changes the keys, and a
/// letter goes there still.
#[test]
fn the_composer_keeps_the_letters() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    shell.key(Key::Char('a'));
    assert_eq!(shell.composer.draft().text(), "a");
    report(&mut shell, "\x18\t");
    assert!(shell.side_focused());
    // Tab marks the source or the first file instead of completing the draft.
    report(&mut shell, "\t\t\t");
    shell.key(Key::Char('b'));
    assert_eq!(shell.composer.draft().text(), "a");
    shell.key(Key::Esc);
    assert!(!shell.side_focused());
    shell.key(Key::Char('b'));
    assert_eq!(shell.composer.draft().text(), "ab");
}

/// The detailed transcript has the whole screen, and a screen that became narrow says why the
/// changes are gone.
#[test]
fn the_detailed_transcript_and_a_narrow_screen_have_no_changes_beside() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    shell.key(Key::CtrlO);
    assert_eq!(shell.side_cells(120), 0);
    shell.key(Key::CtrlO);
    assert_eq!(shell.side_cells(120), 50);
    let (_, frame) = shell.frame(None, 109, 40);
    assert_eq!(frame.side, 0);
    let area = Rect::new(0, 0, 109, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    let row: String = (0..109).map(|x| buf[(x, 33)].symbol().to_owned()).collect();
    assert!(
        row.starts_with("│ Resize your terminal to at least 110 columns"),
        "{row}"
    );
}

/// Opening lays the transcript out once for its new width. Typing, the pointer and the changes'
/// own keys leave that layout.
#[test]
fn a_long_transcript_is_laid_out_once_for_the_new_width() {
    let mut boot = Boot::default();
    let entries = (0..200).map(|n| reply(&format!("**{n}** {}", "word ".repeat(40))));
    let mut shell = start(&mut boot, entries.collect());
    shell.screen();
    let layouts = view::LAYOUTS.get();
    for letter in "abc".chars() {
        shell.key(Key::Char(letter));
        shell.screen();
    }
    mouse(&mut shell, 35, (20, 100), 'M');
    mouse(&mut shell, 35, (20, 10), 'M');
    report(&mut shell, "\x18\t\x1b[B");
    shell.screen();
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
}

/// Esc gives the keys back and the Turn runs on; Ctrl+C stops it wherever the keys are
/// (fixtures/terminal/diff-sidebar-120x40.json, busy-keys).
#[test]
fn ctrl_c_stops_a_turn_while_the_changes_have_the_keys() {
    let mut boot = Boot::default();
    let calls = vec![bash_call("a", "echo a", "Print a")];
    let (mut shell, _record, steps) = held_turn(&mut boot, calls, false);
    let call = at_step(&steps, ToolStep::Running);
    open(&mut shell);
    let (cancel, _) = shell.conversation.turn_control();
    report(&mut shell, "\x18\t");
    assert!(shell.side_focused());
    shell.key(Key::Esc);
    assert!(!shell.side_focused() && !cancel.stopped());
    report(&mut shell, "\x18\t");
    shell.key(Key::CtrlC);
    assert!(cancel.stopped());
    call.send(()).unwrap();
    drop(steps);
    shell.wait(|shell| !shell.conversation.busy());
}

/// The first /diff waits for the end of the Turn. Once the changes were open the next ones do
/// not, and what they said stands under what the Turn did (busy-diff).
#[test]
fn diff_no_longer_waits_for_a_turn_once_it_was_open() {
    let mut boot = Boot::default();
    let calls = vec![bash_call("a", "echo a", "Print a")];
    let (mut shell, _record, steps) = held_turn(&mut boot, calls, false);
    let call = at_step(&steps, ToolStep::Running);
    shell.enter("/diff");
    assert_eq!(shell.queue.len(), 1);
    shell.queue.clear();
    open(&mut shell);
    shell.enter("/diff");
    assert!(shell.queue.is_empty());
    assert_eq!(shell.side_cells(120), 0);
    let said = |shell: &Shell| {
        let screen = shell.screen();
        screen
            .iter()
            .position(|row| row.contains("Diff panel hidden"))
    };
    shell.tick(Instant::now());
    assert_eq!(said(&shell), None);
    call.send(()).unwrap();
    drop(steps);
    shell.wait(|shell| !shell.conversation.busy());
    shell.wait(|shell| said(shell).is_some());
    let said = said(&shell).unwrap();
    assert!(at(&shell, "Done.") < said && said < at(&shell, "✻ Worked for"));
}

/// Without a place on the screen the changes are not read, and once they are back they are.
#[test]
fn changes_that_are_not_seen_are_not_read() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    assert_eq!(shell.diff_deadline(Instant::now()), None);
    let hide = |shell: &mut Shell, narrow: bool| match narrow {
        true => shell.side.screen = 100,
        false => drop(shell.key(Key::CtrlO)),
    };
    for narrow in [true, false] {
        hide(&mut shell, narrow);
        shell.transcript.push(reply("bravo"));
        shell.tick(Instant::now());
        assert_eq!(shell.diff_deadline(Instant::now()), None, "{narrow}");
        shell.side.screen = 120;
        if !narrow {
            shell.key(Key::CtrlO);
        }
        assert!(shell.diff_deadline(Instant::now()).is_some(), "{narrow}");
        shell.wait(|shell| shell.diff_deadline(Instant::now()).is_none());
    }
}

/// A Read rule that comes while the changes are open hides its file at once, and the diff that
/// waited for the next prompt is not sent.
#[test]
fn a_new_read_rule_hides_what_is_shown() {
    let mut boot = Boot::default();
    let calls = vec![bash_call("a", "echo a", "Print a")];
    let (mut shell, record, steps) = held_turn(&mut boot, calls, false);
    drop(steps);
    shell.wait(|shell| !shell.conversation.busy());
    open(&mut shell);
    let row = at(&shell, "[ ask ]");
    mouse(&mut shell, 0, (row, 114), 'M');
    mouse(&mut shell, 0, (row, 114), 'm');
    assert!(shell.conversation.attached.is_some());
    let deny = vec![Rule::parse("Read(a.txt)").unwrap()];
    crate::application::tools::judged(&record.judgement).policy = Policy::new(
        &permission::Launch {
            deny,
            ..Default::default()
        },
        &[],
        true,
    );
    shell.tick(Instant::now());
    let screen = shell.screen();
    assert!(
        !screen.iter().any(|row| row.contains("a.txt")),
        "{screen:#?}"
    );
    assert!(shell.conversation.attached.is_none());
}

/// The border moves with the pointer. A long transcript is laid out for the width at which the
/// pointer rests or is released, not for each on the way.
#[test]
fn a_dragged_border_lays_a_long_transcript_out_once() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    drag(&mut shell, (5, BORDER), (5, 80));
    assert_eq!(shell.side_cells(120), 40);
    mouse(&mut shell, 0, (5, 80), 'm');

    let entries: Vec<_> = (0..1_100).map(|n| reply(&format!("**{n}**"))).collect();
    shell.transcript = entries.into();
    shell.wait(|shell| shell.diff_deadline(Instant::now()).is_none());
    shell.screen();
    let layouts = view::LAYOUTS.get();
    drag(&mut shell, (5, 80), (5, 78));
    for column in (70..78).rev() {
        mouse(&mut shell, 32, (5, column), 'M');
    }
    shell.screen();
    assert_eq!(shell.side_cells(120), 40);
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
    mouse(&mut shell, 0, (5, 70), 'm');
    assert_eq!(shell.side_cells(120), 50);
    drag(&mut shell, (5, BORDER), (5, 90));
    assert_eq!(shell.side_cells(120), 50);
    // The pointer rests.
    shell.wait(|shell| shell.side_cells(120) == 30);
}

/// The border that was held when the changes went is not held once they are back.
#[test]
fn a_border_released_out_of_sight_is_released() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    mouse(&mut shell, 0, (5, BORDER), 'M');
    shell.key(Key::CtrlO);
    mouse(&mut shell, 0, (5, BORDER), 'm');
    shell.key(Key::CtrlO);
    mouse(&mut shell, 32, (5, 80), 'M');
    assert_eq!(shell.side_cells(120), 50);
}

/// What is pasted is the composer's as what is typed is, and so is the Enter after it.
#[test]
fn a_paste_gives_the_composer_its_keys_back() {
    let mut boot = Boot::default();
    let mut shell = start(&mut boot, vec![reply("alpha")]);
    report(&mut shell, "\x18\t");
    assert!(shell.side_focused());
    report(&mut shell, "\x1b[200~pasted\x1b[201~");
    assert_eq!(shell.composer.draft().text(), "pasted");
    assert!(!shell.side_focused());
}

/// A question keeps the keys, also after a click on the changes beside it, and the composer has
/// them once it is answered (ask-wheel).
#[test]
fn a_click_beside_a_question_takes_no_keys() {
    let mut boot = Boot::default();
    let turns = vec![vec![bash_call("a", "mkdir made", "Make it")], text("Done.")];
    let (mut shell, _record) = tool_shell(&mut boot, turns, Policy::default(), None);
    open(&mut shell);
    shell.enter("A");
    shell.wait(|shell| shell.conversation.modal());
    mouse(&mut shell, 0, (20, 90), 'M');
    mouse(&mut shell, 0, (20, 90), 'm');
    assert!(!shell.side_focused());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    shell.key(Key::Char('a'));
    assert_eq!(shell.composer.draft().text(), "a");
}
