//! A click on an option of a dialog that a command opens (f02-terminal-interaction R22;
//! tests/fixtures/terminal/dialog-option-clicks-120x40.json).
use super::super::conversation::PromptFrame;
use super::super::option_clicks::{ADDED_ROWS, SETTLE};
use super::super::theme::THEMES;
use super::option_clicks::{click, click_text, row_of, SCREEN};
use super::*;
use crate::domain::permission::Launch;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Publishes the frame of the open dialog at `shown`.
pub(super) fn publish(shell: &mut Shell, shown: Instant) {
    shell.screen();
    shell.conversation.prompt_frame(PromptFrame::Visible);
    shell.conversation.drawn_at(1, shown);
}

/// The dialog still open, the transcript and the effects.
type State = (Option<Vec<String>>, Vec<String>, String);

/// What a choice leaves.
fn state(shell: &Shell, effects: &[Effect]) -> State {
    (
        shell.conversation.panel(WIDTH),
        (shell.transcript.iter())
            .flat_map(|entry| entry.rows(WIDTH))
            .filter(|row| !row.starts_with('✻'))
            .collect(),
        format!("{effects:?}"),
    )
}

/// Whether the left button on `cell`, after the settle time, changes anything.
fn acts(shell: &mut Shell, cell: (usize, usize), shown: Instant) -> bool {
    let before = (shell.conversation.panel(WIDTH), shell.transcript.clone());
    let effects = click(shell, cell, SCREEN, shown + SETTLE);
    let after = (shell.conversation.panel(WIDTH), shell.transcript.clone());
    before != after || !effects.is_empty()
}

pub(super) fn themed(boot: &mut Boot) -> (Shell<'_>, Instant) {
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(boot, conversation);
    shell.enter("/theme");
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, shown)
}

/// dialog-option-clicks-120x40.json, the theme cases: a theme, the current one and
/// 'New custom theme…', with the focus on the clicked row and off it.
#[test]
fn a_click_on_a_theme_chooses_as_enter_on_it_does() {
    let current = {
        let mut boot = Boot::default();
        let (shell, _) = themed(&mut boot);
        let rows = shell.screen();
        rows.iter().position(|row| row.contains('✔')).unwrap() - row_of(&shell, "Auto (match")
    };
    let labels = ["Auto (match", "Dark mode", "New custom theme…"];
    for (index, label) in [0, 1, 7].into_iter().zip(labels) {
        for focused in [false, true] {
            let mut boot = Boot::default();
            let (mut shell, _) = themed(&mut boot);
            let focus = if focused {
                index
            } else {
                usize::from(index == 0)
            };
            let go = |shell: &mut Shell, from: usize, to: usize| {
                for _ in from..to {
                    shell.key(Key::Down);
                }
                for _ in to..from {
                    shell.key(Key::Up);
                }
            };
            go(&mut shell, current, index);
            let effects = shell.key(Key::Enter);
            let keyed = state(&shell, &effects);

            let mut boot = Boot::default();
            let (mut shell, _) = themed(&mut boot);
            go(&mut shell, current, focus);
            let shown = Instant::now();
            publish(&mut shell, shown);
            let effects = click_text(&mut shell, label, 8, SCREEN, shown + SETTLE);
            assert_eq!(state(&shell, &effects), keyed, "{label} {focused}");
        }
    }
}

/// dialog-option-clicks-120x40.json, the columns a dialog's option takes: from the pointer's
/// column to the last one before the right padding, and no row but the options'.
#[test]
fn a_click_takes_an_option_between_the_dialogs_paddings() {
    for (column, chosen) in [
        (0, false),
        (1, false),
        (2, true),
        (4, true),
        (60, true),
        (WIDTH - 3, true),
        (WIDTH - 2, false),
        (WIDTH - 1, false),
    ] {
        let mut boot = Boot::default();
        let (mut shell, shown) = themed(&mut boot);
        let row = row_of(&shell, "Light mode");
        assert_eq!(acts(&mut shell, (row, column), shown), chosen, "{column}");
    }
    let mut boot = Boot::default();
    let (mut shell, shown) = themed(&mut boot);
    let mut at = shown;
    for text in [
        "  Theme",
        "Choose the text",
        "function greet",
        "Enter to select",
    ] {
        let row = row_of(&shell, text);
        at += Duration::from_secs(1);
        assert!(!acts(&mut shell, (row, 8), at), "{text}");
    }
}

/// dialog-option-clicks-120x40.json, t-early, t-drag, step-trust: a dialog takes no click in its
/// first 300 ms or before its frame, and a drag selects text and chooses nothing.
#[test]
fn a_dialog_takes_no_click_before_it_settled() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/theme");
    let start = Instant::now();
    let row = row_of(&shell, "Dark mode");
    let open = shell.conversation.panel(WIDTH);
    // No frame was published.
    click(&mut shell, (row, 8), SCREEN, start + Duration::from_secs(5));
    assert_eq!(shell.conversation.panel(WIDTH), open);
    let shown = start + Duration::from_secs(10);
    publish(&mut shell, shown);
    // A later frame of the same dialog does not start the time anew.
    publish(&mut shell, shown + Duration::from_millis(200));
    click(
        &mut shell,
        (row, 8),
        SCREEN,
        shown + SETTLE - Duration::from_millis(1),
    );
    assert_eq!(shell.conversation.panel(WIDTH), open);
    // A drag over the options selects them.
    let reports = format!(
        "\x1b[<0;7;{0}M\x1b[<32;21;{1}M\x1b[<0;21;{1}m",
        row + 1,
        row + 2
    );
    for input in keys::Parser::default().push(&reports) {
        shell.input(input, shown + Duration::from_secs(1), WIDTH, HEIGHT);
    }
    assert_eq!(shell.conversation.panel(WIDTH), open);
    assert!(shell.selection.shown());
    // The click that clears the selection is a click like any other.
    click(&mut shell, (row, 8), SCREEN, shown + Duration::from_secs(2));
    assert!(!shell.conversation.modal());
    // The same dialog opened anew waits for its own frame.
    shell.enter("/theme");
    click(&mut shell, (row, 8), SCREEN, shown + Duration::from_secs(9));
    assert!(shell.conversation.modal());
}

/// A published Model picker over five Models, its saved defaults and the time of its frame.
pub(super) fn listed(boot: &mut Boot) -> (Shell<'_>, Saved, Instant) {
    let (mut shell, _, saves) = model_picker::picker_with_output(boot, 0);
    model_picker::open(&mut shell);
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, saves, shown)
}

/// dialog-option-clicks-120x40.json, the Model picker cases.
#[test]
fn a_click_on_a_model_chooses_as_its_number_does() {
    for number in 1..=6 {
        for focused in [false, true] {
            let mut boot = Boot::default();
            let (mut shell, saves, _) = listed(&mut boot);
            let digit = char::from_digit(number, 10).unwrap();
            let effects = shell.key(Key::Char(digit));
            let keyed = (state(&shell, &effects), saved(&saves));

            let mut boot = Boot::default();
            let (mut shell, saves, _) = listed(&mut boot);
            // The focus is on the first Model, or is brought to the clicked one.
            let focus = match (focused, number) {
                (true, _) => number - 1,
                (false, 1) => 1,
                (false, _) => 0,
            };
            for _ in 0..focus {
                shell.key(Key::Down);
            }
            let shown = Instant::now();
            publish(&mut shell, shown);
            let effects = click_text(
                &mut shell,
                &format!("{number}. "),
                40,
                SCREEN,
                shown + SETTLE,
            );
            assert_eq!(
                (state(&shell, &effects), saved(&saves)),
                keyed,
                "{number} {focused}"
            );
        }
    }
    let mut boot = Boot::default();
    let (mut shell, saves, shown) = listed(&mut boot);
    let mut at = shown;
    for text in ["Select model", "Anthropic · Default", "effort", "to filter"] {
        let row = row_of(&shell, text);
        at += Duration::from_secs(1);
        assert!(!acts(&mut shell, (row, 8), at), "{text}");
    }
    assert!(saved(&saves).is_empty());
}

/// The picker scrolled by one on a screen 15 rows tall, and its list's first and last rows.
#[test]
fn a_click_in_a_scrolled_model_list_reaches_the_row_it_shows() {
    const SHORT: usize = 15;
    let scrolled = |shell: &mut Shell| {
        model_picker::open(shell);
        for _ in 0..4 {
            shell.key_at(Key::Down, WIDTH, SHORT);
            shell.screen_at(WIDTH, SHORT);
        }
        let shown = Instant::now();
        shell.screen_at(WIDTH, SHORT);
        shell.conversation.drawn_at(1, shown);
        shown
    };
    for (number, id) in [(2, "two"), (5, "five")] {
        let mut boot = Boot::default();
        let (mut shell, _, saves) = model_picker::picker_with_output(&mut boot, 0);
        scrolled(&mut shell);
        shell.key_at(
            Key::Char(char::from_digit(number, 10).unwrap()),
            WIDTH,
            SHORT,
        );
        let keyed = saved(&saves);

        let mut boot = Boot::default();
        let (mut shell, _, saves) = model_picker::picker_with_output(&mut boot, 0);
        let shown = scrolled(&mut shell);
        let screen = shell.screen_at(WIDTH, SHORT);
        assert!(
            !screen.iter().any(|row| row.contains("Anthropic · Default")),
            "the list is not scrolled: {screen:#?}"
        );
        let row = (screen.iter())
            .position(|row| row.contains(&format!("{number}. {id}")))
            .unwrap_or_else(|| panic!("{id}: {screen:#?}"));
        click(&mut shell, (row, 8), (WIDTH, SHORT), shown + SETTLE);
        assert!(!shell.conversation.modal(), "{id}");
        assert_eq!(saved(&saves), keyed, "{id}");
        assert_eq!(keyed, [format!("anthropic::{id}")], "{id}");
    }
}

/// A list paged away from its focus by the wheel or PageDown keeps each row's own option.
#[test]
fn a_click_in_a_paged_model_list_reaches_the_row_it_shows() {
    // The picker windows its list to 14 rows; paging shows the rows of the whole list.
    const SHORT: usize = 14;
    let mut boot = Boot::default();
    let (mut shell, _, saves) = model_picker::picker_with_output(&mut boot, 0);
    model_picker::open(&mut shell);
    shell.key_at(Key::PageDown, WIDTH, SHORT);
    let shown = Instant::now();
    shell.screen_at(WIDTH, SHORT);
    shell.conversation.drawn_at(1, shown);
    let screen = shell.screen_at(WIDTH, SHORT);
    assert!(
        !screen.iter().any(|row| row.contains("Select model")),
        "the list is not paged: {screen:#?}"
    );
    let row = (screen.iter())
        .position(|row| row.contains("4. four"))
        .unwrap_or_else(|| panic!("{screen:#?}"));
    click(&mut shell, (row, 8), (WIDTH, SHORT), shown + SETTLE);
    assert_eq!(saved(&saves), ["anthropic::four"], "{screen:#?}");
}

/// One line for each row of a `width` by `height` screen with cells that choose an option of the
/// open dialog, as a click reads them: each run of columns and its option.
pub(super) fn cells(shell: &Shell, width: usize, height: usize) -> String {
    assert!(shell.conversation.takes_clicks());
    let frame = shell.mouse_frame(width, height);
    let options = shell.conversation.options(width, height);
    let rows = (0..height).filter_map(|row| {
        let panel_row = frame.panel_row(row, height)?;
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for column in 0..width {
            let Some(option) = options.at((panel_row, column)) else {
                continue;
            };
            match runs.last_mut() {
                Some((_, to, last)) if *to == column && *last == option => *to += 1,
                _ => runs.push((column, column + 1, option)),
            }
        }
        let runs: Vec<_> = (runs.into_iter())
            .map(|(from, to, option)| format!(" {from}..{to}={option}"))
            .collect();
        (!runs.is_empty()).then(|| format!("{row}:{}", runs.concat()))
    });
    rows.collect::<Vec<_>>().join(", ")
}

/// The option under every cell of each command's dialog, at both recorded sizes.
#[test]
fn every_cell_of_each_dialog_keeps_its_option() {
    let mut got = Vec::new();
    let mut add = |name: &str, shell: &Shell| {
        for (width, height) in [(120, 40), (80, 24)] {
            got.push(cells(shell, width, height));
            got.last_mut()
                .unwrap()
                .insert_str(0, &format!("{name} {width}x{height} | "));
        }
    };
    add("theme", &themed(&mut Boot::default()).0);
    add("switch", &switching(&mut Boot::default()).0);
    add("trust", &adding(&mut Boot::default(), false).0);
    add("add-dir", &adding(&mut Boot::default(), true).0);
    add("destinations", &destinations(&mut Boot::default()));
    add("exit", &leaving(&mut Boot::default()));
    for (name, prompts) in [("rewind", 1), ("rewind-files", 2)] {
        let scratch = Scratch::new(&format!("click-cells-{name}"));
        add(name, &rewinding(&mut Boot::default(), &scratch, prompts));
    }
    add("offer", &offered(&mut Boot::default()));
    assert_eq!(got, CELLS, "{}", got.join("\n"));
}

/// Row `r` of the screen, then each run of columns and the option its cells choose.
#[rustfmt::skip]
const CELLS: [&str; 18] = [
    "theme 120x40 | 22: 2..118=0, 23: 2..118=1, 24: 2..118=2, 25: 2..118=3, 26: 2..118=4, 27: 2..118=5, 28: 2..118=6, 29: 2..118=7",
    "theme 80x24 | 6: 2..78=0, 7: 2..78=1, 8: 2..78=2, 9: 2..78=3, 10: 2..78=4, 11: 2..78=5, 12: 2..78=6, 13: 2..78=7",
    "switch 120x40 | 36: 2..118=0, 37: 2..118=1",
    "switch 80x24 | 20: 2..78=0, 21: 2..78=1",
    "trust 120x40 | 36: 3..117=0, 37: 3..117=1",
    "trust 80x24 | 20: 3..77=0, 21: 3..77=1",
    "add-dir 120x40 | 35: 2..118=0, 36: 2..118=1, 37: 2..118=2",
    "add-dir 80x24 | 19: 2..78=0, 20: 2..78=1, 21: 2..78=2",
    "destinations 120x40 | 35: 2..118=0, 36: 2..118=1, 37: 2..118=2",
    "destinations 80x24 | 19: 2..78=0, 20: 2..78=1, 21: 2..78=2",
    "exit 120x40 | 36: 2..118=0, 37: 2..118=1",
    "exit 80x24 | 20: 2..78=0, 21: 2..78=1",
    "rewind 120x40 | 36: 2..118=0, 37: 2..118=1, 38: 2..118=2, 39: 2..118=3",
    "rewind 80x24 | 20: 2..78=0, 21: 2..78=1, 22: 2..78=2, 23: 2..78=3",
    "rewind-files 120x40 | 31: 2..118=0, 32: 2..118=1, 33: 2..118=2, 34: 2..118=3, 35: 2..118=4, 36: 2..118=5",
    "rewind-files 80x24 | 15: 2..78=0, 16: 2..78=1, 17: 2..78=2, 18: 2..78=3, 19: 2..78=4, 20: 2..78=5",
    "offer 120x40 | 36: 2..118=0, 37: 2..118=1",
    "offer 80x24 | 20: 2..78=0, 21: 2..78=1",
];

/// A published 'Switch model?' after one reply.
pub(super) fn switching(boot: &mut Boot) -> (Shell<'_>, Saved, Instant) {
    let (mut shell, _, saves) = model_picker::picker_with_output(boot, 5);
    shell.prompt("Hello");
    model_picker::open(&mut shell);
    for key in [Key::Down, Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert!(shell.screen().contains(&"  Switch model?".into()));
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, saves, shown)
}

/// dialog-option-clicks-120x40.json, the model switch confirmation cases.
#[test]
fn a_click_on_a_switch_confirmation_answers_as_its_number_does() {
    for (number, choice) in [('1', "1. Yes, switch to"), ('2', "2. No, go back")] {
        for focus in [None, Some(Key::Down)] {
            let mut boot = Boot::default();
            let (mut shell, saves, _) = switching(&mut boot);
            let effects = shell.key(Key::Char(number));
            let keyed = (state(&shell, &effects), saved(&saves));

            let mut boot = Boot::default();
            let (mut shell, saves, _) = switching(&mut boot);
            if let Some(key) = focus {
                shell.key(key);
            }
            let shown = Instant::now();
            publish(&mut shell, shown);
            let effects = click_text(&mut shell, choice, 100, SCREEN, shown + SETTLE);
            assert_eq!(
                (state(&shell, &effects), saved(&saves)),
                keyed,
                "{choice} {focus:?}"
            );
        }
    }
}

/// A published /add-dir trust question, or with `trusted` the three choices after it.
fn adding(boot: &mut Boot, trusted: bool) -> (Shell<'_>, Instant) {
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, _) = panel::panel_shell(boot, Vec::new(), none, panel::extra_files(), None);
    shell.enter(&format!("/add-dir {}", fixture_path!("extraA")));
    if trusted {
        shell.key(Key::Down);
        shell.key(Key::Enter);
    }
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, shown)
}

/// The number of Downs that bring the focus to option `index`, and then Enter.
fn keyed_on(shell: &mut Shell, index: usize) -> Vec<Effect> {
    for _ in 0..index {
        shell.key(Key::Down);
    }
    shell.key(Key::Enter)
}

/// Compares a click on each of `options`, with the focus on it and off it, with Enter on it.
/// `open` publishes the dialog with the focus on its first option.
fn compare<O: PartialEq + std::fmt::Debug>(
    options: &[&str],
    open: impl for<'a> Fn(&'a mut Boot) -> Shell<'a>,
    after: impl Fn(&Shell, &[Effect]) -> O,
) {
    for (index, option) in options.iter().enumerate() {
        for focused in [false, true] {
            let mut boot = Boot::default();
            let mut shell = open(&mut boot);
            let effects = keyed_on(&mut shell, index);
            let keyed = after(&shell, &effects);

            let mut boot = Boot::default();
            let mut shell = open(&mut boot);
            let focus = match (focused, index) {
                (true, _) => index,
                (false, 0) => 1,
                (false, _) => 0,
            };
            for _ in 0..focus {
                shell.key(Key::Down);
            }
            let shown = Instant::now();
            publish(&mut shell, shown);
            let effects = click_text(&mut shell, option, 8, SCREEN, shown + SETTLE);
            assert_eq!(after(&shell, &effects), keyed, "{option} {focused}");
        }
    }
}

/// Ryuzi's own transfer consent, which the same rows draw, takes no click: a double click on one of
/// its choices selects a word, as on any other text.
#[test]
fn a_double_click_on_a_transfer_choice_selects_a_word() {
    let mut chat = chat(&[anthropic().shared(), openai().shared()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.prompt("Hello");
    shell.enter("/model openai::openai-default");
    let shown = Instant::now();
    publish(&mut shell, shown);
    let open = shell.conversation.panel(WIDTH);
    let row = row_of(&shell, "1. Yes, switch to");
    let click = format!("[<0;9;{0}M[<0;9;{0}m", row + 1);
    let mut parser = keys::Parser::default();
    for after in [1000, 1200] {
        let at = shown + Duration::from_millis(after);
        permissions_answers::send(&mut shell, &mut parser, &click, at);
    }
    assert_eq!(shell.conversation.panel(WIDTH), open);
    assert!(shell.selection.shown());
}

const TRUST: [&str; 2] = ["No, leave it out", "Yes, add it"];
const ADD_DIR: [&str; 3] = ["1. Yes, for this session", "2. Yes, and remember", "3. No"];

/// The /add-dir trust question.
pub(super) fn trusting(boot: &mut Boot) -> Shell<'_> {
    adding(boot, false).0
}

/// The choices after the trust question.
pub(super) fn choosing(boot: &mut Boot) -> Shell<'_> {
    adding(boot, true).0
}

/// What an /add-dir choice leaves, with the working directories.
fn added_dirs(shell: &Shell, effects: &[Effect]) -> (State, Vec<PathBuf>) {
    let working = shell.conversation.places().unwrap().working.clone();
    (state(shell, effects), working)
}

/// dialog-option-clicks-120x40.json, the trust question and the choices of /add-dir.
#[test]
fn a_click_on_an_add_dir_choice_answers_as_enter_on_it_does() {
    compare(&TRUST, trusting, added_dirs);
    compare(&ADD_DIR, choosing, added_dirs);
    // The trust question keeps three columns free at each edge.
    for (column, chosen) in [(2, false), (3, true), (WIDTH - 4, true), (WIDTH - 3, false)] {
        let mut boot = Boot::default();
        let (mut shell, shown) = adding(&mut boot, false);
        let row = row_of(&shell, "Yes, add it");
        assert_eq!(acts(&mut shell, (row, column), shown), chosen, "{column}");
    }
    // The choices are a new dialog: they take no click before they settled.
    let mut boot = Boot::default();
    let (mut shell, shown) = adding(&mut boot, false);
    click_text(&mut shell, "Yes, add it", 8, SCREEN, shown + SETTLE);
    let choices = shell.conversation.panel(WIDTH);
    let row = row_of(&shell, "1. Yes, for this session");
    click(&mut shell, (row, 8), SCREEN, shown + SETTLE + SETTLE);
    assert_eq!(shell.conversation.panel(WIDTH), choices);
    let next = shown + Duration::from_secs(1);
    publish(&mut shell, next);
    click(&mut shell, (row, 8), SCREEN, next + SETTLE);
    assert!(!shell.conversation.modal());
}

/// The destinations of a new rule.
pub(super) fn destinations(boot: &mut Boot) -> Shell<'_> {
    let none = (Launch::default(), Vec::new());
    let (mut shell, _, _) = panel::panel_shell(boot, Vec::new(), none, Vec::new(), None);
    shell.enter("/permissions");
    for key in [Key::Right, Key::Down, Key::Enter] {
        shell.key(key);
    }
    for c in "Bash(echo c09-ask)".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Enter);
    shell
}

/// dialog-option-clicks-120x40.json, the destinations of a new rule.
#[test]
fn a_click_on_a_destination_saves_as_enter_on_it_does() {
    compare(
        &[
            "1. Project settings (local)",
            "2. Project settings",
            "3. User settings",
        ],
        destinations,
        |shell, effects| {
            let rules = shell.conversation.panel(WIDTH);
            (state(shell, effects), rules)
        },
    );
}

/// The exit dialog over one background command, in a Session that nothing keeps.
pub(super) fn leaving(boot: &mut Boot) -> Shell<'_> {
    leaving_from(boot, None)
}

/// The exit dialog over one background command, in a Session `journal` keeps.
fn leaving_from<'a>(boot: &'a mut Boot, journal: Option<&Path>) -> Shell<'a> {
    let call = tool_call(
        "bg",
        "Bash",
        serde_json::json!({"command": "sleep 90", "description": "Wait in the background",
            "run_in_background": true}),
    );
    let turns = vec![vec![call], text("Started.")];
    let (mut shell, _) = match journal {
        Some(journal) => journal_shell(boot, turns, allow_bash(), None, journal),
        None => tool_shell(boot, turns, allow_bash(), None),
    };
    // Answers when nothing looks any more.
    shell.conversation.service = |_, _| {
        thread::sleep(Duration::from_secs(1));
        Err("no service in a test".into())
    };
    shell.prompt("Go.");
    shell.key(Key::CtrlC);
    shell.key(Key::CtrlC);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Background work is running")));
    shell
}

/// dialog-option-clicks-120x40.json, the exit with background work.
#[test]
fn a_click_on_an_exit_choice_answers_as_enter_on_it_does() {
    compare(
        &["1. Exit and stop tasks", "2. Stay"],
        leaving,
        |shell, effects| (state(shell, effects), effects.contains(&Effect::Exit)),
    );
    // Two tests run this at once.
    static RUN: AtomicUsize = AtomicUsize::new(0);
    let run = || RUN.fetch_add(1, Ordering::SeqCst);
    let scratch = Scratch::new(&format!("click-exit-choices-{}", run()));
    compare(
        &[
            "1. Exit and stop tasks",
            "2. Move to background and exit",
            "3. Stay",
        ],
        |boot| {
            let journal = scratch.0.join(format!("session-{}.jsonl", run()));
            leaving_from(boot, Some(&journal))
        },
        |shell, effects| (state(shell, effects), effects.contains(&Effect::Exit)),
    );
}

/// The choices of /rewind for the last of `prompts` prompts; the second one changed a file.
pub(super) fn rewinding<'a>(boot: &'a mut Boot, scratch: &Scratch, prompts: usize) -> Shell<'a> {
    let (mut shell, _) = panel::rewind_shell(boot, scratch, prompts);
    // The panels of two runs are compared.
    shell.conversation.hold_point_ages();
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter] {
        shell.screen();
        shell.conversation.drawn();
        shell.key(key);
    }
    shell.screen();
    shell
}

/// Compares a click on each choice of /rewind after `prompts` prompts with its key: `chosen`
/// are the choices with their digits, and `inputs` those that take the focus, with the Downs
/// that give it to them. `label` names the workspaces.
fn rewind_clicks(label: &str, prompts: usize, chosen: &[(&str, char)], inputs: &[(&str, usize)]) {
    let mut run = 0;
    let mut scratch_of = || {
        run += 1;
        Scratch::new(&format!("{label}-{run}"))
    };
    let after = |shell: &Shell, effects: &[Effect], scratch: &Scratch| {
        let notes = std::fs::read_to_string(scratch.0.join("notes.txt")).ok();
        (state(shell, effects), notes)
    };
    for &(option, digit) in chosen {
        // With the focus on the first choice, and on the last.
        for downs in [0, chosen.len() + inputs.len() - 1] {
            let scratch = scratch_of();
            let mut boot = Boot::default();
            let mut shell = rewinding(&mut boot, &scratch, prompts);
            shell.conversation.drawn();
            let effects = shell.key(Key::Char(digit));
            let keyed = after(&shell, &effects, &scratch);

            let scratch = scratch_of();
            let mut boot = Boot::default();
            let mut shell = rewinding(&mut boot, &scratch, prompts);
            for _ in 0..downs {
                shell.conversation.drawn();
                shell.key(Key::Down);
            }
            let shown = Instant::now();
            publish(&mut shell, shown);
            let effects = click_text(&mut shell, option, 8, SCREEN, shown + SETTLE);
            assert_eq!(after(&shell, &effects, &scratch), keyed, "{option} {downs}");
        }
    }
    for &(option, downs) in inputs {
        let scratch = scratch_of();
        let mut boot = Boot::default();
        let mut shell = rewinding(&mut boot, &scratch, prompts);
        for _ in 0..downs {
            shell.conversation.drawn();
            shell.key(Key::Down);
        }
        let arrowed = shell.conversation.panel(WIDTH);

        let scratch = scratch_of();
        let mut boot = Boot::default();
        let mut shell = rewinding(&mut boot, &scratch, prompts);
        let shown = Instant::now();
        publish(&mut shell, shown);
        let row = row_of(&shell, option);
        click(&mut shell, (row, 8), SCREEN, shown + SETTLE);
        assert_eq!(shell.conversation.panel(WIDTH), arrowed, "{option}");
        // A click on the focused input sends nothing.
        publish(&mut shell, shown);
        click(&mut shell, (row, 8), SCREEN, shown + Duration::from_secs(1));
        assert_eq!(shell.conversation.panel(WIDTH), arrowed, "{option}");
    }
}

/// The two shells that [`rewind_clicks`] compares show the same age, also when the computer paused
/// between them.
#[test]
fn the_age_of_a_prompt_stands_still_in_the_compared_panels() {
    let scratch = Scratch::new("rewind-age");
    let mut boot = Boot::default();
    let mut shell = rewinding(&mut boot, &scratch, 1);
    let shown = shell.conversation.panel(WIDTH);
    shell.conversation.age_points(Duration::from_secs(1));
    assert_eq!(shell.conversation.panel(WIDTH), shown);
    // Without the hold the panel would tell them apart.
    shell.conversation.age_points(Duration::from_secs(3600));
    assert_ne!(shell.conversation.panel(WIDTH), shown);
}

/// dialog-option-clicks-120x40.json, the choices of /rewind: an option that is an input takes
/// the focus, as the arrows give it, and any other is chosen.
#[test]
fn a_click_on_a_rewind_choice_answers_as_its_number_does() {
    rewind_clicks(
        "click-rewind",
        1,
        &[("1. Restore conversation", '1'), ("4. Never mind", '4')],
        &[("2. Summarize from here", 1), ("3. Summarize up to", 2)],
    );
}

/// A click names its option, and an Enter takes the one that has the focus: only the Enter waits
/// for a pause after a key that went past the dialog.
#[test]
fn a_click_answers_in_one_go_with_a_key_that_went_past() {
    let mut boot = Boot::default();
    let (mut shell, _, shown) = switching(&mut boot);
    shell.conversation.key_went_past(shown);
    let at = shown + SETTLE;
    click_text(&mut shell, "1. Yes, switch to", 100, SCREEN, at);
    assert!(!shell.conversation.modal());

    let scratch = Scratch::new("click-in-one-go");
    let mut boot = Boot::default();
    let mut shell = rewinding(&mut boot, &scratch, 1);
    let shown = Instant::now();
    publish(&mut shell, shown);
    shell.conversation.key_went_past(shown);
    let at = shown + SETTLE;
    click_text(&mut shell, "1. Restore conversation", 8, SCREEN, at);
    assert!(!shell.conversation.modal());
}

/// The offer of a trial of the fullscreen renderer.
pub(super) fn offered(boot: &mut Boot) -> Shell<'_> {
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(boot, conversation);
    shell.conversation.offer_fullscreen();
    shell
}

/// dialog-option-clicks-120x40.json, of-1 and of-2 for the fullscreen renderer, o-1 and o-2 for
/// the classic one.
#[test]
fn a_click_on_the_fullscreen_offer_answers_it_only_in_fullscreen() {
    // `Yes, try it` is the trial's relaunch.
    let mut boot = Boot::default();
    let mut shell = offered(&mut boot);
    let shown = Instant::now();
    publish(&mut shell, shown);
    let effects = click_text(&mut shell, "1. Yes, try it", 8, SCREEN, shown + SETTLE);
    assert_eq!(effects, [Effect::TryFullscreen]);
    assert!(!shell.conversation.modal());

    let mut boot = Boot::default();
    let mut shell = offered(&mut boot);
    let shown = Instant::now();
    publish(&mut shell, shown);
    assert!(click_text(&mut shell, "2. Not now", 8, SCREEN, shown + SETTLE).is_empty());
    assert!(!shell.conversation.modal());

    let mut boot = Boot::default();
    let mut shell = offered(&mut boot);
    shell.composer.classic = true;
    let shown = Instant::now();
    publish(&mut shell, shown);
    for choice in ["1. Yes, try it", "2. Not now"] {
        let row = row_of(&shell, choice);
        assert!(!acts(&mut shell, (row, 8), shown), "{choice}");
    }
}

/// Runs `clicks` on the dialogs `open` shows while each draws one more row below its footer, and
/// again while each draws one more above its options.
pub(super) fn with_a_row_added(
    open: impl for<'a> Fn(&'a mut Boot) -> Shell<'a>,
    clicks: impl Fn(),
) {
    for (added, words) in [
        ((false, true), "added below"),
        ((true, false), "added above"),
    ] {
        ADDED_ROWS.set(added);
        let mut boot = Boot::default();
        let screen = open(&mut boot).screen();
        assert!(screen.iter().any(|row| row.contains(words)), "{screen:#?}");
        clicks();
    }
    ADDED_ROWS.set((false, false));
}

#[test]
fn a_row_added_to_the_theme_picker_moves_no_click() {
    // The focus starts on the first theme.
    fn first(boot: &mut Boot) -> Shell<'_> {
        let mut shell = themed(boot).0;
        for _ in 0..THEMES.len() {
            shell.key(Key::Up);
        }
        shell
    }
    let labels: Vec<_> = (THEMES.iter().map(|&(_, label)| label))
        .chain(["New custom theme…"])
        .collect();
    with_a_row_added(first, || {
        compare(&labels, first, state);
    });
}

#[test]
fn a_row_added_to_the_switch_confirmation_moves_no_click() {
    with_a_row_added(
        |boot| switching(boot).0,
        a_click_on_a_switch_confirmation_answers_as_its_number_does,
    );
}

#[test]
fn a_row_added_to_the_trust_question_moves_no_click() {
    with_a_row_added(trusting, || compare(&TRUST, trusting, added_dirs));
}

#[test]
fn a_row_added_to_the_add_dir_choices_moves_no_click() {
    with_a_row_added(choosing, || compare(&ADD_DIR, choosing, added_dirs));
}

#[test]
fn a_row_added_to_the_rule_destinations_moves_no_click() {
    with_a_row_added(
        destinations,
        a_click_on_a_destination_saves_as_enter_on_it_does,
    );
}

#[test]
fn a_row_added_to_the_exit_dialog_moves_no_click() {
    with_a_row_added(
        leaving,
        a_click_on_an_exit_choice_answers_as_enter_on_it_does,
    );
}

/// The cursor of a "Summarize" input stands after its text, wherever the choices are drawn.
#[test]
fn a_row_added_to_the_rewind_choices_keeps_the_cursor_on_its_input() {
    fn open(boot: &mut Boot) -> Shell<'_> {
        rewinding(boot, &Scratch::new("added-rewind-cursor"), 2)
    }
    with_a_row_added(open, || {
        let mut boot = Boot::default();
        let mut shell = open(&mut boot);
        for (downs, label) in [(3, "4. Summarize from here"), (1, "5. Summarize up to")] {
            for _ in 0..downs {
                shell.conversation.drawn();
                shell.key(Key::Down);
            }
            let rows = shell.conversation.panel(WIDTH).unwrap();
            let row = rows.iter().position(|row| row.contains(label)).unwrap();
            assert_eq!(
                shell.conversation.panel_cursor(WIDTH, HEIGHT),
                Some((row, rows[row].chars().count())),
                "{rows:#?}"
            );
        }
    });
}

/// After a prompt that changed a file, /rewind has all six choices and a warning below them.
#[test]
fn a_row_added_to_the_rewind_choices_moves_no_click() {
    fn open(boot: &mut Boot) -> Shell<'_> {
        rewinding(boot, &Scratch::new("added-rewind-shown"), 2)
    }
    with_a_row_added(open, || {
        rewind_clicks(
            "added-rewind",
            2,
            &[
                ("1. Restore code and conversation", '1'),
                ("2. Restore conversation", '2'),
                ("3. Restore code", '3'),
                ("6. Never mind", '6'),
            ],
            &[("4. Summarize from here", 3), ("5. Summarize up to", 4)],
        )
    });
}

#[test]
fn a_row_added_to_the_fullscreen_offer_moves_no_click() {
    with_a_row_added(
        offered,
        a_click_on_the_fullscreen_offer_answers_it_only_in_fullscreen,
    );
}
