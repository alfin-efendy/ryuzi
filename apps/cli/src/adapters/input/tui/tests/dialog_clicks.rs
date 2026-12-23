//! A click on an option of a dialog that a command opens (f02-terminal-interaction R22;
//! tests/fixtures/terminal/dialog-option-clicks-120x40.json).
use super::super::conversation::PromptFrame;
use super::super::option_clicks::SETTLE;
use super::option_clicks::row_of;
use super::*;
use crate::domain::permission::Launch;

/// Presses and releases the left button on the 0-based cell at `at`, on a screen `height` rows
/// tall, and returns the effects.
fn click_on(
    shell: &mut Shell,
    (row, column): (usize, usize),
    at: Instant,
    height: usize,
) -> Vec<Effect> {
    let (row, column) = (row + 1, column + 1);
    let reports = format!("\x1b[<0;{column};{row}M\x1b[<0;{column};{row}m");
    (keys::Parser::default().push(&reports).into_iter())
        .flat_map(|input| shell.input(input, at, WIDTH, height))
        .collect()
}

fn click(shell: &mut Shell, cell: (usize, usize), at: Instant) -> Vec<Effect> {
    click_on(shell, cell, at, HEIGHT)
}

/// Publishes the frame of the open dialog at `shown`.
fn publish(shell: &mut Shell, shown: Instant) {
    shell.screen();
    shell.conversation.prompt_frame(PromptFrame::Visible);
    shell.conversation.drawn_at(1, shown);
}

/// What a choice leaves: the dialog still open, the transcript and the effects.
fn state(shell: &Shell, effects: &[Effect]) -> (Option<Vec<String>>, Vec<String>, String) {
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
    let effects = click(shell, cell, shown + SETTLE);
    let after = (shell.conversation.panel(WIDTH), shell.transcript.clone());
    before != after || !effects.is_empty()
}

fn themed(boot: &mut Boot) -> (Shell<'_>, Instant) {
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
            let row = row_of(&shell, label);
            let effects = click(&mut shell, (row, 8), shown + SETTLE);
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
    click(&mut shell, (row, 8), start + Duration::from_secs(5));
    assert_eq!(shell.conversation.panel(WIDTH), open);
    let shown = start + Duration::from_secs(10);
    publish(&mut shell, shown);
    // A later frame of the same dialog does not start the time anew.
    publish(&mut shell, shown + Duration::from_millis(200));
    click(
        &mut shell,
        (row, 8),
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
    click(&mut shell, (row, 8), shown + Duration::from_secs(2));
    assert!(!shell.conversation.modal());
    // The same dialog opened anew waits for its own frame.
    shell.enter("/theme");
    click(&mut shell, (row, 8), shown + Duration::from_secs(9));
    assert!(shell.conversation.modal());
}

/// A published Model picker over five Models, its saved defaults and the time of its frame.
fn listed(boot: &mut Boot) -> (Shell<'_>, Saved, Instant) {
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
            let row = row_of(&shell, &format!("{number}. "));
            let effects = click(&mut shell, (row, 40), shown + SETTLE);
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
        for _ in 0..2 {
            shell.key_at(Key::Down, WIDTH, SHORT);
        }
        let shown = Instant::now();
        shell.screen_at(WIDTH, SHORT);
        shell.conversation.drawn_at(1, shown);
        shown
    };
    for (number, id) in [(1, "example-model-primary"), (5, "five")] {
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
        click_on(&mut shell, (row, 8), shown + SETTLE, SHORT);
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
    click_on(&mut shell, (row, 8), shown + SETTLE, SHORT);
    assert_eq!(saved(&saves), ["anthropic::four"], "{screen:#?}");
}

/// A published 'Switch model?' after one reply.
fn switching(boot: &mut Boot) -> (Shell<'_>, Saved, Instant) {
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
            let row = row_of(&shell, choice);
            let effects = click(&mut shell, (row, 100), shown + SETTLE);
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
    shell.enter(r"/add-dir D:\p\extraA");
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
            let row = row_of(&shell, option);
            let effects = click(&mut shell, (row, 8), shown + SETTLE);
            assert_eq!(after(&shell, &effects), keyed, "{option} {focused}");
        }
    }
}

/// dialog-option-clicks-120x40.json, the trust question and the choices of /add-dir.
#[test]
fn a_click_on_an_add_dir_choice_answers_as_enter_on_it_does() {
    let after = |shell: &Shell, effects: &[Effect]| {
        let working = shell.conversation.places().unwrap().working.clone();
        (state(shell, effects), working)
    };
    compare(
        &["No, leave it out", "Yes, add it"],
        |boot| adding(boot, false).0,
        after,
    );
    compare(
        &["1. Yes, for this session", "2. Yes, and remember", "3. No"],
        |boot| adding(boot, true).0,
        after,
    );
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
    let row = row_of(&shell, "Yes, add it");
    click(&mut shell, (row, 8), shown + SETTLE);
    let choices = shell.conversation.panel(WIDTH);
    let row = row_of(&shell, "1. Yes, for this session");
    click(&mut shell, (row, 8), shown + SETTLE + SETTLE);
    assert_eq!(shell.conversation.panel(WIDTH), choices);
    let next = shown + Duration::from_secs(1);
    publish(&mut shell, next);
    click(&mut shell, (row, 8), next + SETTLE);
    assert!(!shell.conversation.modal());
}

/// dialog-option-clicks-120x40.json, the destinations of a new rule.
#[test]
fn a_click_on_a_destination_saves_as_enter_on_it_does() {
    fn open(boot: &mut Boot) -> Shell<'_> {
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
    compare(
        &[
            "1. Project settings (local)",
            "2. Project settings",
            "3. User settings",
        ],
        open,
        |shell, effects| {
            let rules = shell.conversation.panel(WIDTH);
            (state(shell, effects), rules)
        },
    );
}

/// dialog-option-clicks-120x40.json, the exit with background work.
#[test]
fn a_click_on_an_exit_choice_answers_as_enter_on_it_does() {
    fn open(boot: &mut Boot) -> Shell<'_> {
        let call = tool_call(
            "bg",
            "Bash",
            serde_json::json!({"command": "sleep 90", "description": "Wait in the background",
                "run_in_background": true}),
        );
        let turns = vec![vec![call], text("Started.")];
        let (mut shell, _) = tool_shell(boot, turns, allow_bash(), None);
        shell.prompt("Go.");
        shell.key(Key::CtrlC);
        shell.key(Key::CtrlC);
        assert!(shell
            .screen()
            .iter()
            .any(|row| row.contains("Background work is running")));
        shell
    }
    compare(
        &["1. Exit and stop tasks", "2. Stay"],
        open,
        |shell, effects| (state(shell, effects), effects.contains(&Effect::Exit)),
    );
}

/// dialog-option-clicks-120x40.json, the choices of /rewind: an option that is an input takes
/// the focus, as the arrows give it, and any other is chosen.
#[test]
fn a_click_on_a_rewind_choice_answers_as_its_number_does() {
    fn open<'a>(boot: &'a mut Boot, scratch: &Scratch) -> Shell<'a> {
        let (mut shell, _) = panel::rewind_shell(boot, scratch, 1);
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter] {
            shell.screen();
            shell.conversation.drawn();
            shell.key(key);
        }
        shell.screen();
        shell
    }
    let mut run = 0;
    let mut scratch_of = || {
        run += 1;
        Scratch::new(&format!("click-rewind-{run}"))
    };
    for (option, key) in [
        ("1. Restore conversation", Key::Char('1')),
        ("4. Never mind", Key::Char('4')),
    ] {
        for downs in [0, 3] {
            let scratch = scratch_of();
            let mut boot = Boot::default();
            let mut shell = open(&mut boot, &scratch);
            shell.conversation.drawn();
            let effects = shell.key(key);
            let keyed = state(&shell, &effects);

            let scratch = scratch_of();
            let mut boot = Boot::default();
            let mut shell = open(&mut boot, &scratch);
            for _ in 0..downs {
                shell.conversation.drawn();
                shell.key(Key::Down);
            }
            let shown = Instant::now();
            publish(&mut shell, shown);
            let row = row_of(&shell, &option[3..]);
            let effects = click(&mut shell, (row, 8), shown + SETTLE);
            assert_eq!(state(&shell, &effects), keyed, "{option} {downs}");
        }
    }
    for (option, downs) in [("2. Summarize from here", 1), ("3. Summarize up to", 2)] {
        let scratch = scratch_of();
        let mut boot = Boot::default();
        let mut shell = open(&mut boot, &scratch);
        for _ in 0..downs {
            shell.conversation.drawn();
            shell.key(Key::Down);
        }
        let arrowed = shell.conversation.panel(WIDTH);

        let scratch = scratch_of();
        let mut boot = Boot::default();
        let mut shell = open(&mut boot, &scratch);
        let shown = Instant::now();
        publish(&mut shell, shown);
        let row = row_of(&shell, option);
        click(&mut shell, (row, 8), shown + SETTLE);
        assert_eq!(shell.conversation.panel(WIDTH), arrowed, "{option}");
        // A click on the focused input sends nothing.
        publish(&mut shell, shown);
        click(&mut shell, (row, 8), shown + Duration::from_secs(1));
        assert_eq!(shell.conversation.panel(WIDTH), arrowed, "{option}");
    }
}

/// dialog-option-clicks-120x40.json, of-1 and of-2 for the fullscreen renderer, o-1 and o-2 for
/// the classic one.
#[test]
fn a_click_on_the_fullscreen_offer_answers_it_only_in_fullscreen() {
    fn offered(boot: &mut Boot) -> Shell<'_> {
        let (conversation, _) = talk(chat(&[anthropic().shared()]));
        let mut shell = shell(boot, conversation);
        shell.conversation.offer_fullscreen();
        shell
    }
    // `Yes, try it` is the trial's relaunch.
    let mut boot = Boot::default();
    let mut shell = offered(&mut boot);
    let shown = Instant::now();
    publish(&mut shell, shown);
    let row = row_of(&shell, "1. Yes, try it");
    let effects = click(&mut shell, (row, 8), shown + SETTLE);
    assert_eq!(effects, [Effect::TryFullscreen]);
    assert!(!shell.conversation.modal());

    let mut boot = Boot::default();
    let mut shell = offered(&mut boot);
    let shown = Instant::now();
    publish(&mut shell, shown);
    let row = row_of(&shell, "2. Not now");
    assert!(click(&mut shell, (row, 8), shown + SETTLE).is_empty());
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
