//! A click on an option of a question, permission or plan prompt (f02-terminal-interaction R65;
//! tests/fixtures/terminal/prompt-option-clicks-120x40.json).
use super::super::option_clicks::SETTLE;
use super::*;

/// The columns and rows of the tests' screen.
pub(super) const SCREEN: (usize, usize) = (WIDTH, HEIGHT);

/// Presses and releases the left button on the 0-based cell at `at`, on a screen of `size`, and
/// returns the effects.
pub(super) fn click(
    shell: &mut Shell,
    (row, column): (usize, usize),
    (width, height): (usize, usize),
    at: Instant,
) -> Vec<Effect> {
    let (row, column) = (row + 1, column + 1);
    let reports = format!("\x1b[<0;{column};{row}M\x1b[<0;{column};{row}m");
    (keys::Parser::default().push(&reports).into_iter())
        .flat_map(|input| shell.input(input, at, width, height))
        .collect()
}

/// [`click`] on `column` of the screen row, at `size`, that holds `text`.
pub(super) fn click_text(
    shell: &mut Shell,
    text: &str,
    column: usize,
    size: (usize, usize),
    at: Instant,
) -> Vec<Effect> {
    let row = row_at(shell, text, size);
    click(shell, (row, column), size, at)
}

/// The screen row holding `text`.
pub(super) fn row_of(shell: &Shell, text: &str) -> usize {
    row_at(shell, text, SCREEN)
}

/// The row holding `text` on a screen of `size`.
fn row_at(shell: &Shell, text: &str, (width, height): (usize, usize)) -> usize {
    let screen = shell.screen_at(width, height);
    screen
        .iter()
        .position(|row| row.contains(text))
        .unwrap_or_else(|| panic!("{text:?} is not shown: {screen:#?}"))
}

/// Runs the shell to its prompt and publishes the prompt's frame at `shown`. A key that is pressed
/// next answers it.
pub(super) fn publish(shell: &mut Shell, shown: Instant) {
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell.screen();
    shell.conversation.drawn_at(1, shown);
    shell.conversation.typing_paused();
}

/// A published `mkdir marker` or Edit prompt, its record and the time of its frame.
pub(super) fn asked<'a>(boot: &'a mut Boot, edit: bool) -> (Shell<'a>, ToolRecord, Instant) {
    let call = match edit {
        true => edit_call(
            "c1",
            fixture_path!("ws", "unread.txt"),
            "unread line",
            "edited",
            None,
        ),
        false => bash_call("c1", "mkdir marker", "Create a marker directory"),
    };
    let turns = vec![vec![call], text("Done.")];
    let policy = Policy::default();
    let (mut shell, record) = tool_shell_in(boot, turns, policy, None, read_places(), edit_files());
    shell.enter("Go.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, record, shown)
}

/// What an answered prompt leaves behind: the transcript, the requests to the Model, the saved
/// rules, the commands run, the file and the mode.
fn outcome(mut shell: Shell, record: &ToolRecord) -> impl PartialEq + std::fmt::Debug {
    finish_turn(&mut shell);
    let requests: Vec<_> = (record.provider.requests().into_iter())
        .map(|request| request.messages)
        .collect();
    let rules = record.rules.lock().unwrap().clone();
    let rows: Vec<_> = (shell.transcript.iter())
        .flat_map(|entry| entry.rows(WIDTH))
        .filter(|row| !row.starts_with('✻'))
        .collect();
    let file = record.file(fixture_path!("ws", "unread.txt"));
    (
        rows,
        requests,
        rules,
        record.ran(),
        file,
        shell.conversation.mode(),
    )
}

#[test]
fn a_click_on_a_bash_or_edit_choice_answers_as_its_number_does() {
    for edit in [false, true] {
        for number in 1..=3 {
            let mut boot = Boot::default();
            let (mut shell, record, _) = asked(&mut boot, edit);
            shell.key(Key::Char(char::from_digit(number, 10).unwrap()));
            let keyed = outcome(shell, &record);
            // The pointer's cell, the number, the label and the far end of the choice's row, one
            // column before the screen's edge (edit-o2-blank).
            for column in [1, 3, 6, WIDTH - 2] {
                let mut boot = Boot::default();
                let (mut shell, record, shown) = asked(&mut boot, edit);
                click_text(
                    &mut shell,
                    &format!("{number}. "),
                    column,
                    SCREEN,
                    shown + SETTLE,
                );
                assert!(!shell.conversation.modal(), "{edit} {number} {column}");
                assert_eq!(outcome(shell, &record), keyed, "{edit} {number} {column}");
            }
        }
    }
}

#[test]
fn a_click_outside_the_choices_approves_nothing() {
    for edit in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, record, shown) = asked(&mut boot, edit);
        // The panel and not the screen, whose running row above it blinks.
        let before = shell.conversation.panel_at(WIDTH, HEIGHT);
        let first = row_of(&shell, "1. Yes");
        let last = row_of(&shell, "3. No");
        let mut at = shown;
        for row in 0..HEIGHT {
            for column in 0..WIDTH {
                // The prompt keeps a blank column at each edge of the screen.
                if (first..=last).contains(&row) && (1..WIDTH - 1).contains(&column) {
                    continue;
                }
                // Apart in time, so that no press is a double click.
                at += Duration::from_secs(1);
                click(&mut shell, (row, column), SCREEN, at);
                assert!(shell.conversation.modal(), "{edit} ({row}, {column})");
            }
        }
        assert_eq!(shell.conversation.panel_at(WIDTH, HEIGHT), before, "{edit}");
        assert_eq!(record.provider.requests().len(), 1);
        assert!(record.ran().is_empty() && record.rules.lock().unwrap().is_empty());
    }
}

/// One question of one choice, one of several, and both, as the recording asks them.
pub(super) fn colour() -> serde_json::Value {
    serde_json::json!({"question": "Which color?", "header": "Color", "multiSelect": false,
        "options": [{"label": "Red", "description": "Red option"},
                    {"label": "Blue", "description": "Blue option"}]})
}

pub(super) fn parts() -> serde_json::Value {
    serde_json::json!({"question": "Which parts?", "header": "Parts", "multiSelect": true,
        "options": [{"label": "A", "description": "A option"},
                    {"label": "B", "description": "B option"},
                    {"label": "C", "description": "C option"}]})
}

/// A published dialog of `questions`, its record and the time of its frame.
pub(super) fn questioned<'a>(
    boot: &'a mut Boot,
    questions: &[serde_json::Value],
) -> (Shell<'a>, ToolRecord, Instant) {
    let input = serde_json::json!({ "questions": questions });
    let call = tool_call("q", "AskUserQuestion", input);
    let provider = anthropic().turns(vec![vec![call], text("Done.")]).shared();
    let places = read_places();
    let policy = Policy::default();
    let (mut shell, record) =
        tool_shell_with(boot, provider, policy, None, places, Vec::new(), true);
    shell.enter("Ask me.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, record, shown)
}

/// prompt-option-clicks-120x40.json, the single cases.
#[test]
fn a_click_on_a_choice_of_one_chooses_as_its_number_does() {
    for (number, choice) in [(1, "1. Red"), (2, "2. Blue")] {
        let mut boot = Boot::default();
        let (mut shell, record, _) = questioned(&mut boot, &[colour()]);
        shell.key(Key::Char(char::from_digit(number, 10).unwrap()));
        let keyed = outcome(shell, &record);
        for column in [0, 2, 6, 19] {
            let mut boot = Boot::default();
            let (mut shell, record, shown) = questioned(&mut boot, &[colour()]);
            click_text(&mut shell, choice, column, SCREEN, shown + SETTLE);
            assert!(!shell.conversation.modal(), "{choice}");
            assert_eq!(outcome(shell, &record), keyed, "{choice} {column}");
        }
    }
    let mut boot = Boot::default();
    let (mut shell, record, shown) = questioned(&mut boot, &[colour()]);
    let red = row_of(&shell, "1. Red");
    let mut at = shown;
    let before = shell.conversation.panel_at(WIDTH, HEIGHT);
    // A description, the question, "Chat about this" and the cells right of the choices choose
    // nothing.
    let chat = row_of(&shell, "4. Chat about this");
    for cell in [
        (red + 1, 6),
        (red + 3, 6),
        (red - 2, 3),
        (red, 20),
        (red, 60),
        (chat, 2),
        (chat, 6),
    ] {
        at += Duration::from_secs(1);
        click(&mut shell, cell, SCREEN, at);
        assert_eq!(
            shell.conversation.panel_at(WIDTH, HEIGHT),
            before,
            "{cell:?}"
        );
    }
    // The input takes the focus, as its number gives it.
    at += Duration::from_secs(1);
    let other = row_of(&shell, "3. Type something.");
    click(&mut shell, (other, 6), SCREEN, at);
    assert!(shell.screen()[other].starts_with("❯ 3."));
    assert!(shell.conversation.modal());
    assert_eq!(record.provider.requests().len(), 1);
}

/// prompt-option-clicks-120x40.json, the multi and review cases.
#[test]
fn a_click_on_a_choice_of_several_takes_it_where_the_focus_stays() {
    let mut boot = Boot::default();
    let (mut shell, record, shown) = questioned(&mut boot, &[parts()]);
    let a = row_of(&shell, "1. [ ] A");
    let mut at = shown;
    let mut clicked = |shell: &mut Shell, cell| {
        at += Duration::from_secs(1);
        click(shell, cell, SCREEN, at);
    };
    // B by its box, then A by its description; B again by its label.
    clicked(&mut shell, (a + 2, 6));
    clicked(&mut shell, (a + 1, 10));
    clicked(&mut shell, (a + 3, 10));
    clicked(&mut shell, (a + 2, 6));
    let screen = shell.screen();
    assert_eq!(screen[a], "❯ 1. [✔] A");
    assert_eq!(screen[a + 2], "  2. [✔] B");
    clicked(&mut shell, (a + 2, 6));
    assert_eq!(shell.screen()[a + 2], "  2. [ ] B");
    // The input takes the focus and stays unchosen.
    let other = row_of(&shell, "4. [ ] Type something");
    clicked(&mut shell, (other, 10));
    assert_eq!(shell.screen()[other], "❯ 4. [ ] Type something");
    assert_eq!(shell.screen()[other + 1], "     Submit");
    clicked(&mut shell, (other + 1, 6));
    // The review is a page of its own, whose frame the click waits on.
    assert!(shell.conversation.undrawn_prompt());
    let shown = at + Duration::from_secs(1);
    publish(&mut shell, shown);
    let answers = row_of(&shell, "1. Submit answers");
    click(
        &mut shell,
        (answers, 6),
        SCREEN,
        shown + SETTLE - Duration::from_millis(1),
    );
    assert!(shell.conversation.modal());
    click(&mut shell, (answers, 10), SCREEN, shown + SETTLE);
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    let requests = record.provider.requests();
    let result = format!("{:?}", requests[1].messages);
    assert!(result.contains(r#"\"Which parts?\"=\"A\""#), "{result}");
}

/// A published plan dialog and the time of its frame.
pub(super) fn planned(boot: &mut Boot) -> (Shell<'_>, Instant) {
    let mut shell = planning(boot, PLAN);
    shell.enter("Plan it.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, shown)
}

/// prompt-option-clicks-120x40.json, the plan cases.
#[test]
fn a_click_on_a_plan_choice_approves_or_takes_the_focus() {
    // The list runs from its left edge to the end of its widest row, the hint under the input.
    for (number, choice, column) in [
        (1, "1. Yes, auto-accept edits", 3),
        (2, "2. Yes, manually", 46),
    ] {
        let mut boot = Boot::default();
        let (mut shell, _) = planned(&mut boot);
        shell.key(Key::Char(char::from_digit(number, 10).unwrap()));
        finish_turn(&mut shell);
        let keyed = (shell.transcript.len(), shell.conversation.mode());
        let mut boot = Boot::default();
        let (mut shell, shown) = planned(&mut boot);
        click_text(&mut shell, choice, column, SCREEN, shown + SETTLE);
        assert!(!shell.conversation.modal(), "{choice}");
        finish_turn(&mut shell);
        let clicked = (shell.transcript.len(), shell.conversation.mode());
        assert_eq!(clicked, keyed, "{choice}");
    }
    let mut boot = Boot::default();
    let (mut shell, shown) = planned(&mut boot);
    let first = row_of(&shell, "1. Yes");
    let hint = row_of(&shell, "shift+tab to approve");
    let mut at = shown;
    let at_column = |at: &mut Instant, shell: &mut Shell, cell| {
        *at += Duration::from_secs(1);
        click(shell, cell, SCREEN, *at);
    };
    // The margin, the question, the hint and the cells right of the choices choose nothing.
    for cell in [
        (first, 2),
        (first - 2, 6),
        (hint, 10),
        (first, 47),
        (first + 1, 60),
    ] {
        at_column(&mut at, &mut shell, cell);
        assert!(shell.conversation.modal(), "{cell:?}");
        assert!(shell.screen()[first].contains('❯'), "{cell:?}");
    }
    // The input takes the focus and answers nothing.
    at_column(&mut at, &mut shell, (first + 2, 8));
    assert!(shell.conversation.modal());
    assert!(shell.screen()[first + 2].contains('❯'));
}

/// prompt-option-clicks-120x40.json, bash-amend-yes and bash-amend-no: a choice that Tab made an
/// input takes the focus and answers nothing.
#[test]
fn a_click_on_a_choice_that_is_an_input_only_takes_the_focus() {
    let mut boot = Boot::default();
    let (mut shell, record, shown) = asked(&mut boot, false);
    let yes = row_of(&shell, "1. Yes");
    shell.key(Key::Tab);
    for c in "abc".chars() {
        shell.key(Key::Char(c));
    }
    let mut at = shown + SETTLE;
    // Focused, then from another choice: the words stay and nothing is answered.
    for down in [false, true] {
        if down {
            shell.key(Key::Down);
        }
        at += Duration::from_secs(1);
        click(&mut shell, (yes, 7), SCREEN, at);
        assert!(shell.conversation.modal(), "{down}");
        let screen = shell.screen();
        assert!(screen[yes].starts_with(" ❯ 1. Yes, abc"), "{screen:#?}");
    }
    assert!(record.ran().is_empty());
    // A choice that is no input still answers.
    let no = row_of(&shell, "3. No");
    click(&mut shell, (no, 7), SCREEN, at + Duration::from_secs(1));
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert!(record.ran().is_empty());
}

/// prompt-option-clicks-120x40.json, the rule cases: the choice whose rule can be edited is an
/// input, so a click gives it the focus, from any column, and answers nothing.
#[test]
fn a_click_on_the_rule_that_can_be_edited_only_takes_the_focus() {
    let turns = vec![
        vec![bash_call("c1", "npm run build", "Build the project")],
        text("Done."),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Go.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    let rule = row_of(&shell, "npm run *");
    let mut at = shown + SETTLE;
    // From Yes, and with the focus on it.
    for column in [3, 100, 8] {
        at += Duration::from_secs(1);
        click(&mut shell, (rule, column), SCREEN, at);
        assert!(shell.conversation.modal(), "{column}");
        let screen = shell.screen();
        assert!(screen[rule].starts_with(" ❯ 2. Yes"), "{screen:#?}");
    }
    assert!(record.ran().is_empty() && record.rules.lock().unwrap().is_empty());
    // Its digits and Enter answer as before.
    shell.key(Key::Enter);
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert_eq!(record.ran().len(), 1);
}

/// ADR 0025: only Enter on the bypass choice switches into bypass, so a click on it gives it the
/// focus, as its digit does.
#[test]
fn a_click_on_the_bypass_choice_only_takes_the_focus() {
    let args: Vec<_> = [
        "--allow-dangerously-skip-permissions",
        "--permission-mode",
        "plan",
    ]
    .iter()
    .map(std::ffi::OsString::from)
    .collect();
    let Ok(cli::Invocation::Interactive {
        mut permissions, ..
    }) = cli::parse(&args)
    else {
        panic!("{args:?}");
    };
    permissions.bypass_confirmed = true;
    let mut boot = Boot::default();
    let policy = shell_policy(&permissions, &[], None, ModeOpening::Picker);
    let mut shell = planning_with(&mut boot, PLAN, policy);
    shell.enter("Plan it.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    let row = row_of(&shell, "1. Yes, and switch to BYPASS");
    shell.key(Key::Down);
    click(&mut shell, (row, 8), SCREEN, shown + SETTLE);
    assert!(shell.conversation.modal());
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.screen()[row].contains('❯'));
    click(
        &mut shell,
        (row + 1, 8),
        SCREEN,
        shown + SETTLE + Duration::from_secs(1),
    );
    assert!(!shell.conversation.modal());
}

/// Ryuzi asks before EnterPlanMode, which the reference does not, and its question takes clicks as
/// a permission prompt does.
#[test]
fn a_click_answers_the_question_of_enter_plan_mode() {
    for (below, mode) in [(0, Mode::Plan), (1, Mode::Default)] {
        let call = tool_call("p1", "EnterPlanMode", serde_json::json!({}));
        let provider = anthropic()
            .turns(vec![vec![call], text("Planning.")])
            .shared();
        let mut boot = Boot::default();
        let (policy, places) = (Policy::default(), read_places());
        let (mut shell, _) =
            tool_shell_with(&mut boot, provider, policy, None, places, Vec::new(), true);
        shell.enter("Add a feature.");
        let shown = Instant::now();
        publish(&mut shell, shown);
        let row = row_of(&shell, "Yes, enter plan mode") + below;
        click(&mut shell, (row, WIDTH - 1), SCREEN, shown + SETTLE);
        assert!(shell.conversation.modal(), "{below}: the edge's column");
        let at = shown + SETTLE + Duration::from_secs(1);
        click(&mut shell, (row, 5), SCREEN, at);
        assert!(!shell.conversation.modal(), "{below}");
        finish_turn(&mut shell);
        assert_eq!(shell.conversation.mode(), mode, "{below}");
    }
}

/// prompt-option-clicks-120x40.json, multi-other-typed and multi-other-typed-keys: Up leaves the
/// input of several choices with its cursor at the start, where a click finds it again.
#[test]
fn a_click_returns_to_the_typed_input_of_several_choices_where_up_left_it() {
    let mut boot = Boot::default();
    let (mut shell, _, shown) = questioned(&mut boot, &[parts()]);
    for key in [Key::Down, Key::Down, Key::Down, Key::Char('x'), Key::Up] {
        shell.key(key);
    }
    let other = row_of(&shell, "4. [✔] x");
    click(&mut shell, (other, 6), SCREEN, shown + SETTLE);
    shell.key(Key::Char('y'));
    assert_eq!(shell.screen()[other], "❯ 4. [✔] yx");
}

/// prompt-option-clicks-120x40.json, bash-drag, single-drag-across, plan-drag and
/// bash-selected-option.
#[test]
fn a_drag_over_a_choice_selects_text_and_the_next_click_chooses() {
    let mut boot = Boot::default();
    let (mut shell, record, shown) = asked(&mut boot, false);
    let row = row_of(&shell, "1. Yes") + 1;
    let mut at = shown + SETTLE;
    let drag = format!("\x1b[<0;7;{row}M\x1b[<32;17;{row}M\x1b[<0;17;{row}m");
    for input in keys::Parser::default().push(&drag) {
        shell.input(input, at, WIDTH, HEIGHT);
    }
    assert!(shell.conversation.modal());
    assert!(!shell.selected_text().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
    // A click elsewhere drops the selection and leaves the prompt.
    at += Duration::from_secs(1);
    click(&mut shell, (row - 2, 3), SCREEN, at);
    assert!(shell.conversation.modal());
    assert!(!shell.selection.shown());
    // With a selection shown again, a click on a choice chooses it and drops the selection.
    at += Duration::from_secs(1);
    for input in keys::Parser::default().push(&drag) {
        shell.input(input, at, WIDTH, HEIGHT);
    }
    assert!(shell.selection.shown());
    let no = row_of(&shell, "3. No");
    click(&mut shell, (no, 7), SCREEN, at + Duration::from_secs(1));
    assert!(!shell.conversation.modal());
    assert!(!shell.selection.shown());
    finish_turn(&mut shell);
    assert!(record.ran().is_empty());
}

/// A `mkdir` prompt whose command has `lines` lines, published.
fn long_command<'a>(boot: &'a mut Boot, lines: usize) -> (Shell<'a>, ToolRecord, Instant) {
    let command = (1..=lines)
        .map(|line| format!("mkdir m{line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let turns = vec![
        vec![bash_call("c1", &command, "Print many lines")],
        text("Done."),
    ];
    let (mut shell, record) = tool_shell(boot, turns, Policy::default(), None);
    shell.enter("Go.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, record, shown)
}

#[test]
fn a_click_reaches_the_choice_drawn_on_a_cut_or_wrapped_prompt() {
    // Taller than the screen, its top cut: the choices are drawn at the bottom.
    let mut boot = Boot::default();
    let (mut shell, record, shown) = long_command(&mut boot, 60);
    assert!(!shell.screen().iter().any(|row| row.ends_with("mkdir m1")));
    click_text(&mut shell, "3. No", 6, (WIDTH, HEIGHT), shown + SETTLE);
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert!(record.ran().is_empty());

    // Scrolled up, its bottom cut: the row the click is on is the one drawn there.
    let mut boot = Boot::default();
    let (mut shell, record, shown) = long_command(&mut boot, 30);
    while shell.screen().iter().any(|row| row.contains("3. No")) {
        shell.key(Key::WheelUp);
    }
    click_text(&mut shell, "1. Yes", 6, (WIDTH, HEIGHT), shown + SETTLE);
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert_eq!(record.ran().len(), 1);

    // A wrapped choice (prompt-choice-wrap-120x40-80x24.json), whole and with its first row
    // above the screen.
    for height in [24, 4] {
        let mut boot = Boot::default();
        let (mut shell, record, shown) = asked(&mut boot, false);
        let size = (48, height);
        let screen = shell.screen_at(size.0, size.1);
        assert_eq!(
            screen.iter().any(|row| row.contains("2. Yes")),
            height == 24
        );
        click_text(&mut shell, "from this project", 8, size, shown + SETTLE);
        assert!(!shell.conversation.modal(), "{screen:#?}");
        finish_turn(&mut shell);
        assert_eq!(record.ran().len(), 1, "{height}");
    }
}

#[test]
fn a_click_that_answers_a_scrolled_prompt_leaves_the_next_at_its_end() {
    let command = (1..=30)
        .map(|line| format!("mkdir m{line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let turns = vec![
        vec![
            bash_call("c1", &command, "Print many lines"),
            bash_call("c2", &command, "Print many lines again"),
        ],
        text("Done."),
    ];
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Go.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    while shell.screen().iter().any(|row| row.contains("3. No")) {
        shell.key(Key::WheelUp);
    }
    click_text(&mut shell, "1. Yes", 6, (WIDTH, HEIGHT), shown + SETTLE);
    shell.take_until(|s| s.conversation.undrawn_prompt());
    let screen = shell.screen();
    assert!(
        screen.iter().any(|row| row.contains("3. No")),
        "{screen:#?}"
    );
}

/// Dispatches `reports` at `now` as one read of the console at `read`, with no frame drawn
/// between them.
fn read_at_once(shell: &mut Shell, reports: &str, read: Instant, now: Instant) {
    let mut console = terminal::scripted(reports);
    while let Ok(Some(terminal::Event::Input(input))) = console.next(None) {
        console.last_read = read;
        shell.console_input(&console, input, now, WIDTH, HEIGHT);
    }
    shell.expanded.batch = None;
}

/// A press and its release can come in one read: they are on the prompt as the screen shows it,
/// whatever the scroll of the transcript under it and a wheel turned in the same read.
#[test]
fn a_click_read_at_once_takes_the_choice_on_the_screen() {
    for (transcript, up, turned, choice, ran) in [
        (2, false, false, "3. No", 0),
        (0, true, false, "1. Yes", 1),
        (0, false, true, "3. No", 0),
    ] {
        let mut boot = Boot::default();
        let (mut shell, record, shown) = long_command(&mut boot, 60);
        shell.scroll = transcript;
        while up && shell.screen().iter().any(|row| row.contains("3. No")) {
            shell.key(Key::WheelUp);
        }
        let row = row_of(&shell, choice) + 1;
        let wheel = if turned { "\x1b[<64;7;5M" } else { "" };
        let reports = format!("{wheel}\x1b[<0;7;{row}M\x1b[<0;7;{row}m");
        let at = shown + SETTLE;
        read_at_once(&mut shell, &reports, at, at);
        let case = format!("{choice}, transcript {transcript}, turned {turned}");
        assert!(!shell.conversation.modal(), "{case}: not taken");
        finish_turn(&mut shell);
        assert_eq!(record.ran().len(), ran, "{case}");
    }
}

/// Scrolled up, a question shows a choice that its end does not: the click takes the one drawn.
#[test]
fn a_click_chooses_the_choice_drawn_on_a_scrolled_question() {
    let mut boot = Boot::default();
    let (mut shell, record, shown) = questioned(&mut boot, &[colour()]);
    let size = (WIDTH, 8);
    let shows = |shell: &Shell| {
        let screen = shell.screen_at(size.0, size.1);
        screen.iter().any(|row| row.contains("1. Red"))
    };
    assert!(!shows(&shell));
    for _ in 0..20 {
        if !shows(&shell) {
            shell.key_at(Key::WheelUp, size.0, size.1);
        }
    }
    click_text(&mut shell, "1. Red", 6, size, shown + SETTLE);
    assert!(!shell.conversation.modal(), "the choice was not taken");
    finish_turn(&mut shell);
    let result = format!("{:?}", record.provider.requests()[1].messages);
    assert!(result.contains(r#"\"Which color?\"=\"Red\""#), "{result}");
}

/// A plan prompt on a screen too short for a line of its plan takes no click, as it takes no key.
#[test]
fn a_click_approves_no_plan_that_shows_no_line() {
    for height in [12, 6] {
        let mut boot = Boot::default();
        let mut shell = plan_dialog_shell(&mut boot);
        publish_plan(&mut shell, height);
        for (step, choice) in ["1. Yes", "2. Yes", "3. Tell"].into_iter().enumerate() {
            let at = Instant::now() + SETTLE + Duration::from_secs(step as u64);
            click_text(&mut shell, choice, 8, (WIDTH, height), at);
            assert!(shell.conversation.modal(), "{choice} at {height} rows");
            assert_eq!(shell.conversation.mode(), Mode::Plan);
            let screen = shell.screen_at(WIDTH, height);
            assert!(
                screen.iter().any(|row| row.contains("❯ 1. ")),
                "{choice} at {height} rows: {screen:#?}"
            );
        }
    }
    // Eight rows more hold the first lines of the plan, and the click approves it.
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, 20);
    let at = Instant::now() + SETTLE;
    click_text(&mut shell, "1. Yes", 8, (WIDTH, 20), at);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
}

/// Opens /permissions with keys read before the open prompt's frame, and closes it.
fn cover(shell: &mut Shell) {
    let command = "/permissions".chars().map(Key::Char);
    for key in command.chain([Key::Enter]) {
        shell.read_input(Some(0), Input::Key(key), Instant::now(), WIDTH, HEIGHT);
    }
    shell.conversation.reopen_prompt();
    assert!(
        !shell.conversation.prompt_owns_interrupt(None),
        "not covered"
    );
    shell.key(Key::Esc);
    shell.conversation.reopen_prompt();
}

/// The prompt of a background agent, which no Turn holds, is covered and appears anew as well.
#[test]
fn a_click_waits_for_an_agents_prompt_that_was_covered() {
    let mut boot = Boot::default();
    let (mut shell, record, agent) = subagent_recordings::held_kill_agent(&mut boot);
    let call = bash_call("c1", "mkdir marker", "Create a marker directory");
    agent.send(vec![call]).unwrap();
    publish(&mut shell, Instant::now());
    cover(&mut shell);
    assert!(shell.conversation.undrawn_prompt());
    shell.screen();
    // As if the panel had been open for a minute.
    let shown = Instant::now() + Duration::from_secs(60);
    shell.conversation.drawn_at(2, shown);
    let row = row_of(&shell, "1. Yes");
    click(
        &mut shell,
        (row, 7),
        SCREEN,
        shown + Duration::from_millis(299),
    );
    assert!(shell.conversation.asking() && record.ran().is_empty());
    click(&mut shell, (row, 12), SCREEN, shown + SETTLE);
    assert!(!shell.conversation.asking());
}

/// A panel that a command typed before the plan prompt opened covers the prompt: once it closes,
/// the prompt appears anew and drops a click for 300 ms again.
#[test]
fn a_click_waits_for_a_plan_prompt_that_was_covered() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, HEIGHT);
    cover(&mut shell);
    assert!(shell.conversation.undrawn_prompt());
    shell.screen();
    // As if the panel had been open for a minute.
    let shown = Instant::now() + Duration::from_secs(60);
    shell.conversation.drawn_at(2, shown);
    let row = row_of(&shell, "2. Yes, manually");
    click(
        &mut shell,
        (row, 8),
        SCREEN,
        shown + Duration::from_millis(299),
    );
    assert!(
        shell.conversation.modal(),
        "taken 299 ms after it came back"
    );
    click(&mut shell, (row, 12), SCREEN, shown + SETTLE);
    assert!(!shell.conversation.modal());
}

/// prompt-option-clicks-120x40.json, bash2-double and bash2-double-late: the second click of a
/// pair does not answer the prompt that took the first one's place.
#[test]
fn a_second_click_does_not_answer_the_next_prompt() {
    let turns = vec![
        vec![
            bash_call("c1", "mkdir m1", "Create directory m1"),
            bash_call("c2", "mkdir m2", "Create directory m2"),
        ],
        text("Done."),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Go.");
    let shown = Instant::now();
    publish(&mut shell, shown);
    let row = row_of(&shell, "1. Yes");
    let first = shown + SETTLE;
    click(&mut shell, (row, 7), SCREEN, first);
    publish(&mut shell, first + Duration::from_millis(10));
    click(
        &mut shell,
        (row, 7),
        SCREEN,
        first + Duration::from_millis(80),
    );
    assert!(shell.conversation.modal());
    // Five cells away it is no double click: the next prompt's own 300 ms drop it.
    click(
        &mut shell,
        (row, 12),
        SCREEN,
        first + Duration::from_millis(150),
    );
    assert!(shell.conversation.modal(), "taken by a prompt 140 ms old");
    assert_eq!(record.ran().len(), 1);
    click(
        &mut shell,
        (row, 7),
        SCREEN,
        first + Duration::from_millis(600),
    );
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert_eq!(record.ran().len(), 2);
}

/// A busy shell can handle a click later than it was read: its age is that of the read.
#[test]
fn a_click_read_early_is_dropped_however_late_it_is_handled() {
    let mut boot = Boot::default();
    let (mut shell, record, shown) = asked(&mut boot, false);
    let row = row_of(&shell, "1. Yes") + 1;
    for (column, read, open) in [(7, 299, true), (12, 300, false)] {
        let click = format!("\x1b[<0;{column};{row}M\x1b[<0;{column};{row}m");
        let read = shown + Duration::from_millis(read);
        read_at_once(&mut shell, &click, read, read + Duration::from_secs(1));
        assert_eq!(shell.conversation.modal(), open, "column {column}");
    }
    finish_turn(&mut shell);
    assert_eq!(record.ran().len(), 1);
}

#[test]
fn a_click_is_dropped_until_the_prompt_is_300_ms_old() {
    fn check(mut shell: Shell, option: &str) {
        let shown = Instant::now();
        publish(&mut shell, shown);
        let row = row_of(&shell, option);
        // Two cells apart, so that the second press is no double click.
        click(
            &mut shell,
            (row, 6),
            SCREEN,
            shown + Duration::from_millis(299),
        );
        assert!(shell.conversation.modal(), "{option:?} taken at 299 ms");
        click(
            &mut shell,
            (row, 10),
            SCREEN,
            shown + Duration::from_millis(300),
        );
        assert!(
            !shell.conversation.modal(),
            "{option:?} not taken at 300 ms"
        );
    }
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    check(shell, "1. Yes");
    let mut boot = Boot::default();
    check(question_shell(&mut boot), "1. ");
    let mut boot = Boot::default();
    let mut shell = planning(&mut boot, PLAN);
    shell.enter("Plan it.");
    check(shell, "2. Yes, manually approve edits");
}

const URL_CLICKS: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/option-label-urls-120x40.json");

/// A published prompt of option-label-urls-120x40.json.
fn url_prompt<'a>(boot: &'a mut Boot, prompt: &str) -> (Shell<'a>, ToolRecord, Instant) {
    let question = |text: &str, label: &str, description: &str| {
        serde_json::json!({"question": text, "header": "Link", "multiSelect": false,
            "options": [{"label": label, "description": description},
                        {"label": "Blue", "description": "The cold one"}]})
    };
    let question = match prompt {
        "label" => question("Which link?", "https://example.invalid/a", "The first one"),
        "description" => question("Which link?", "Red", "Read https://example.invalid/d"),
        "text" => question(
            "Is https://example.invalid/q the one?",
            "Red",
            "The warm one",
        ),
        "envvar" => {
            let command = "API_URL=https://example.invalid/a ./run.sh";
            let turns = vec![
                vec![bash_call("c1", command, "Fetch the page")],
                text("Done."),
            ];
            let (mut shell, record) = tool_shell(boot, turns, Policy::default(), None);
            shell.enter("Go.");
            let shown = Instant::now();
            publish(&mut shell, shown);
            return (shell, record, shown);
        }
        other => panic!("{other}"),
    };
    questioned(boot, &[question])
}

/// Ryuzi's words for a recorded row, or nothing for a row it has not: its Bash prompt has no
/// auto-mode choice, so "No" is its third.
fn ryuzi_row(recorded: &str) -> Option<String> {
    let row = recorded.replace("4. No", "3. No");
    (!recorded.contains("switch to auto mode")).then_some(row)
}

/// The screen row that is Ryuzi's for the row `recorded` of the recording.
fn row_of_recorded(screen: &[String], recorded: &str, name: &str) -> usize {
    let text = ryuzi_row(recorded).unwrap_or_else(|| panic!("{name}: {recorded:?}"));
    (screen.iter().position(|row| *row == text))
        .unwrap_or_else(|| panic!("{name}: no row {text:?} in {screen:#?}"))
}

/// Makes the click of the recorded case `name` on the cell of its row's text, and compares what
/// follows with the recording: the rows and the focus of the prompt, the answer and what the
/// stand-in browser was given.
fn replay_url_click(name: &str) {
    let recording: serde_json::Value = serde_json::from_str(URL_CLICKS).unwrap();
    let case = &recording["cases"][name];
    let screen_of = |key: &str| &recording["screens"][case[key].as_str().unwrap()];
    let after = screen_of("after");
    // An early case recorded no screen before its click, which it did not change.
    let before = match case["before"].is_string() {
        true => screen_of("before"),
        false => after,
    };
    let number = |value: &serde_json::Value| value.as_u64().unwrap() as usize;
    let mut boot = Boot::default();
    let (mut shell, record, shown) = url_prompt(&mut boot, case["prompt"].as_str().unwrap());
    let opened = Arc::new(Mutex::new(Vec::new()));
    let log = opened.clone();
    shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
    // The test may itself run in VS Code's terminal.
    shell.links.vscode = false;

    // Ryuzi's prompts are not as tall as the comparator's: the click takes its row by its text.
    let text = before["rows"][number(&case["cell"][0]).to_string()]
        .as_str()
        .unwrap();
    let row = row_of_recorded(&shell.screen(), text, name);
    let report = format!(";{}M", number(&case["cell"][0]) + 1);
    let write = case["write"]
        .as_str()
        .unwrap()
        .replace(&report, &format!(";{}M", row + 1))
        .replace(&report.to_lowercase(), &format!(";{}m", row + 1));
    let at = match case["afterPromptMs"].as_u64() {
        Some(after) => shown + Duration::from_millis(after),
        None => shown + Duration::from_secs(1),
    };
    for input in keys::Parser::default().push(&write) {
        shell.input(input, at, WIDTH, HEIGHT);
    }
    shell.tick(at + Duration::from_secs(2));

    let urls: Vec<_> = (case["opened"].as_array().unwrap().iter())
        .map(|url| url.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(*opened.lock().unwrap(), urls, "{name}");
    let answered = !case["toolResults"].as_array().unwrap().is_empty();
    assert_eq!(shell.conversation.modal(), !answered, "{name}");
    if answered {
        finish_turn(&mut shell);
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), number(&case["mainRequests"]), "{name}");
    assert!(record.ran().is_empty(), "{name}");
    if answered {
        let answer = format!("{:?}", requests[1].messages.last());
        let chosen = r#"\"Which link?\"=\"https://example.invalid/a\""#;
        assert!(answer.contains(chosen), "{name}: {answer}");
        return;
    }
    // The prompt as recorded, from the dialog's title or question down.
    let screen = shell.screen();
    let rows = after["rows"].as_object().unwrap();
    for (recorded, text) in rows {
        let text = text.as_str().unwrap();
        let recorded: usize = recorded.parse().unwrap();
        if recorded >= 27 && !text.starts_with('─') && ryuzi_row(text).is_some() {
            row_of_recorded(&screen, text, name);
        }
    }
    // The focus of the rule's input is at its end, however long Ryuzi's rule is.
    let mut focused = Vec::new();
    for cells in after["inverse"].as_array().unwrap() {
        let text = rows[&number(&cells[0]).to_string()].as_str().unwrap();
        let shorter = text.chars().count() - ryuzi_row(text).unwrap().chars().count();
        let row = row_of_recorded(&screen, text, name);
        let columns = number(&cells[1]) - shorter..number(&cells[2]) - shorter;
        focused.extend(columns.map(|column| (row, column)));
    }
    assert_eq!(shell.inverse(), focused, "{name}: {screen:#?}");
}

/// option-label-urls-120x40.json, the label and permission cases: the option takes the click, with
/// or without Ctrl or Alt, and no URL is opened. The rule that can be edited takes the focus.
#[test]
fn a_click_on_a_url_in_a_choice_chooses_it_and_opens_nothing() {
    for name in [
        "label_plain",
        "label_ctrl",
        "label_alt",
        "permission_plain",
        "permission_ctrl",
        "permission_alt",
    ] {
        replay_url_click(name);
    }
}

/// option-label-urls-120x40.json, label_early and permission_early: a prompt that drops the click
/// keeps it from the URL too.
#[test]
fn a_ctrl_click_on_a_url_in_a_choice_before_300_ms_does_nothing() {
    for name in ["label_early", "permission_early"] {
        replay_url_click(name);
    }
}

/// option-label-urls-120x40.json: a choice of one's description, the question and the command are
/// no choice, so Ctrl or Alt open their URL and a plain click does nothing.
#[test]
fn a_url_in_a_row_that_is_no_choice_opens_with_ctrl_or_alt() {
    for name in [
        "description_plain",
        "description_ctrl",
        "description_alt",
        "text_plain",
        "text_ctrl",
        "command_ctrl",
    ] {
        replay_url_click(name);
    }
}

/// No recording clicks a URL there. The description of an option of several is drawn inside the
/// option (chunk-w66j2zem.js `IJ`), which takes the click and never looks at its link, so the click
/// toggles the option as prompt-option-clicks-120x40.json, multi-o1-desc, shows without a URL.
#[test]
fn a_click_on_a_url_in_a_several_choice_description_toggles_the_option() {
    let question = serde_json::json!({"question": "Which parts?", "header": "Parts",
        "multiSelect": true,
        "options": [{"label": "A", "description": "Read https://example.invalid/d"},
                    {"label": "B", "description": "B option"}]});
    // The button of a plain, a Ctrl and an Alt click, and one dropped as too early.
    for (button, after, toggled) in [
        (0, 300, true),
        (16, 300, true),
        (8, 300, true),
        (16, 299, false),
    ] {
        let case = format!("button {button} after {after} ms");
        let mut boot = Boot::default();
        let (mut shell, record, shown) = questioned(&mut boot, std::slice::from_ref(&question));
        let opened = Arc::new(Mutex::new(Vec::new()));
        let log = opened.clone();
        shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
        shell.links.vscode = false;
        let row = row_of(&shell, "Read https://example.invalid/d");
        assert_eq!(shell.screen()[row - 1], "❯ 1. [ ] A");
        let column = shell.screen()[row].find("example").unwrap();
        let at = shown + Duration::from_millis(after);
        let cell = format!("{button};{};{}", column + 1, row + 1);
        for input in keys::Parser::default().push(&format!("\x1b[<{cell}M\x1b[<{cell}m")) {
            shell.input(input, at, WIDTH, HEIGHT);
        }
        shell.tick(at + Duration::from_secs(2));
        assert_eq!(*opened.lock().unwrap(), Vec::<String>::new(), "{case}");
        let mark = if toggled { "✔" } else { " " };
        assert_eq!(
            shell.screen()[row - 1],
            format!("❯ 1. [{mark}] A"),
            "{case}"
        );
        assert_eq!(record.provider.requests().len(), 1, "{case}");
    }
}
