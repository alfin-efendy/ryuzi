//! The option of an open prompt or dialog under the pointer (f02-terminal-interaction R22 and
//! R65; tests/fixtures/terminal/option-hover-120x40.json).
use std::collections::{BTreeMap, BTreeSet};

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use serde_json::Value;

use super::super::option_clicks::SETTLE;
use super::dialog_clicks as dialogs;
use super::option_clicks::{self as prompts, click, row_of, SCREEN};
use super::permissions_answers::{self as answers, Question};
use super::*;

const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/option-hover-120x40.json");

/// The userMessageBackground of the dark and of the light theme.
const MARKS: [Color; 2] = [Color::Rgb(0x37, 0x37, 0x37), Color::Rgb(0xf0, 0xf0, 0xf0)];

type Cells = BTreeSet<(usize, usize)>;

/// `shell` in true colour, or without colours.
fn coloured(mut shell: Shell<'_>, coloured: bool) -> Shell<'_> {
    if coloured {
        shell.conversation = shell.conversation.with_theme(theme::Theme::true_colour());
    }
    shell
}

fn painted(shell: &Shell, (width, height): (usize, usize)) -> Buffer {
    let (_, frame) = shell.frame(None, width, height);
    let area = Rect::new(0, 0, width as u16, height as u16);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

/// The cells of the open panel drawn on a mark's background, and those in inverse video.
fn drawn(shell: &Shell, size: (usize, usize)) -> (Cells, Cells) {
    let buf = painted(shell, size);
    let panel = shell.frame(None, size.0, size.1).0.panel;
    let first = size.1.saturating_sub(panel.map_or(0, |rows| rows.len()));
    let cells = |test: &dyn Fn(&Cell) -> bool| {
        (first..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (y, x)))
            .filter(|&(y, x)| test(&buf[(x as u16, y as u16)]))
            .collect()
    };
    (
        cells(&|cell| MARKS.contains(&cell.bg)),
        cells(&|cell| cell.modifier.contains(Modifier::REVERSED)),
    )
}

/// The cells of the marked option.
fn marked(shell: &Shell) -> Cells {
    drawn(shell, SCREEN).0
}

/// The cells of `rows` from column `from` to `to`, exclusive.
fn block(rows: std::ops::Range<usize>, from: usize, to: usize) -> Cells {
    rows.flat_map(|row| (from..to).map(move |column| (row, column)))
        .collect()
}

/// Sends the bytes `raw`, read at `at`.
fn send(shell: &mut Shell, raw: &str, at: Instant) -> Vec<Effect> {
    (keys::Parser::default().push(raw).into_iter())
        .flat_map(|input| shell.input(input, at, WIDTH, HEIGHT))
        .collect()
}

/// Moves the pointer, no button held, to the 0-based cell.
fn point(shell: &mut Shell, (row, column): (usize, usize)) {
    let raw = format!("\x1b[<35;{};{}M", column + 1, row + 1);
    assert!(send(shell, &raw, Instant::now()).is_empty());
}

fn press(shell: &mut Shell, key: Key) {
    shell.key(key);
    // As the terminal does after each key.
    shell.screen();
    shell.conversation.drawn();
}

/// The steps of the recorded case `name`.
fn steps(name: &str) -> Vec<Value> {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    (recording["cases"].as_array().unwrap().iter())
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("{name}"))["steps"]
        .as_array()
        .unwrap()
        .clone()
}

/// A recorded row, the text of its Ryuzi row, and how many rows below that text it is.
type Row = (usize, &'static str, usize);

/// Sends the recorded gestures of `name`, in true colour and without colours, to the dialog
/// `open` publishes, and compares what is marked after each. `rows` holds each recorded row that a
/// gesture or a mark is on.
fn replay(name: &str, rows: &[Row], open: impl for<'a> Fn(&'a mut Boot) -> Shell<'a>) {
    for (tail, colour) in [("", true), ("-mono", false)] {
        let mut boot = Boot::default();
        let mut shell = coloured(open(&mut boot), colour);
        dialogs::publish(&mut shell, Instant::now());
        let rows: BTreeMap<usize, usize> = (rows.iter())
            .map(|&(recorded, text, below)| (recorded, row_of(&shell, text) + below))
            .collect();
        let row = |recorded: usize| {
            let found = rows.get(&recorded);
            *found.unwrap_or_else(|| panic!("{name}: recorded row {recorded}"))
        };
        let mut styles = serde_json::Map::new();
        let mut at = Instant::now();
        for step in steps(&format!("{name}{tail}")) {
            let label = format!("{name}{tail}: {}", step["label"].as_str().unwrap());
            at += Duration::from_secs(1);
            let before = shell.conversation.panel_at(WIDTH, HEIGHT);
            let mut effects = Vec::new();
            if let Some(raw) = step["raw"].as_str() {
                let reports: Vec<_> = (raw.split("\x1b[<").skip(1))
                    .map(|report| {
                        let (fields, end) = report.split_at(report.len() - 1);
                        let fields: Vec<_> = fields.split(';').collect();
                        let line = row(fields[2].parse::<usize>().unwrap() - 1) + 1;
                        format!("\x1b[<{};{};{line}{end}", fields[0], fields[1])
                    })
                    .collect();
                effects = send(&mut shell, &reports.concat(), at);
                // Only a click changes a row, where the recording's screen changed too.
                let after = shell.conversation.panel_at(WIDTH, HEIGHT);
                let changed = !step["rows"].is_null();
                assert_eq!(after != before, changed, "{label}: the panel's rows");
            }
            for key in step["keys"].as_array().into_iter().flatten() {
                effects.extend(shell.key(match key.as_str().unwrap() {
                    "Down" => Key::Down,
                    "Up" => Key::Up,
                    "Tab" => Key::Tab,
                    other => panic!("{other}"),
                }));
            }
            assert_eq!(effects, [], "{label}");
            shell.screen();
            shell.conversation.drawn();
            if let Some(changed) = step["styles"].as_object() {
                styles.extend(changed.clone());
            }
            let recorded = |test: &dyn Fn(&str) -> bool| {
                let mut cells = Cells::new();
                for (at, runs) in &styles {
                    for run in runs.as_array().unwrap() {
                        if test(run[2].as_str().unwrap()) {
                            let line = row(at.parse().unwrap());
                            let (from, to) = (run[0].as_u64().unwrap(), run[1].as_u64().unwrap());
                            cells.extend(block(line..line + 1, from as usize, to as usize));
                        }
                    }
                }
                cells
            };
            let (marks, inverse) = drawn(&shell, SCREEN);
            let mark = |kind: &str| kind.contains("bg=#373737") || kind.contains("bg=#f0f0f0");
            assert_eq!(marks, recorded(&mark), "{label}: the marked cells");
            if !colour {
                let cells = recorded(&|kind| kind.contains("inverse"));
                assert_eq!(inverse, cells, "{label}: the inverse cells");
            }
        }
    }
}

const THEME: [Row; 13] = [
    (19, "  Theme", 0),
    (21, "Choose the text", 1),
    (22, "Auto (match", 0),
    (23, "Dark mode", 0),
    (24, "Light mode", 0),
    (25, "Dark mode (color", 0),
    (26, "Light mode (color", 0),
    (27, "Dark mode (ANSI", 0),
    (28, "Light mode (ANSI", 0),
    (29, "New custom theme…", 0),
    (30, "New custom theme…", 1),
    (33, "2 -  console", 0),
    (39, "Esc to cancel", 0),
];

fn themed(boot: &mut Boot) -> Shell<'_> {
    dialogs::themed(boot).0
}

/// AC2, the dialogs of commands, but for the scrolled Model lists below.
#[test]
fn the_pointer_marks_the_options_of_each_commands_dialog_as_recorded() {
    replay("theme", &THEME, themed);
    replay("theme-modified", &THEME, themed);
    let model = [
        (27, "Select model", 0),
        (29, "Select model", 1),
        (30, " 1. ", 0),
        (31, " 2. ", 0),
        (32, " 3. ", 0),
        // The recorded Model takes two rows.
        (34, " 5. ", 0),
        (35, " 5. ", 0),
        (36, "to adjust", 1),
        (37, "to adjust", 0),
    ];
    replay("model", &model, |boot| dialogs::listed(boot).0);
    let switch = [(36, "1. Yes, switch to", 0), (37, "2. No, go back", 0)];
    replay("switch", &switch, |boot| dialogs::switching(boot).0);
    let trust = [(36, "No, leave it out", 0), (37, "Yes, add it", 0)];
    replay("trust", &trust, dialogs::trusting);
    let choices = [(35, "1. Yes, for this", 0), (36, "2. Yes, and rem", 0)];
    replay("choices", &choices, dialogs::choosing);
    let places = [(35, "1. Project", 0), (36, "2. Project", 0)];
    replay("destination", &places, dialogs::destinations);
    let exit = [(35, "1. Exit and stop", 0), (37, "2. Stay", 0)];
    replay("exit", &exit, dialogs::leaving);
    let offer = [(36, "1. Yes, try it", 0), (37, "2. Not now", 0)];
    replay("offerfull", &offer, dialogs::offered);
    let scratches = [0, 1].map(|run| Scratch::new(&format!("hover-rewind-{run}")));
    let run = std::cell::Cell::new(0);
    let rewind = [
        (36, "1. Restore", 0),
        (37, "2. Summarize", 0),
        (38, "3. Summarize", 0),
        (39, "4. Never mind", 0),
    ];
    replay("rewind", &rewind, |boot| {
        dialogs::rewinding(boot, &scratches[run.replace(1)], 1)
    });
}

/// The `modelwrap` cases: every row of a Model whose name wraps.
#[test]
fn the_pointer_marks_every_row_of_a_wrapped_model() {
    let rows = [
        (30, " 5. ", 0),
        (31, " 5. ", 1),
        (33, " 7. ", 0),
        (34, " 7. ", 1),
        (35, " 8. ", 0),
    ];
    replay("modelwrap", &rows, |boot| {
        let (one, two) = ("x".repeat(130), "y".repeat(130));
        let ids = ["a", "b", "c", "d", &one, "f", &two, "h"];
        let (mut shell, ..) = model_picker::picker_over(boot, &ids, 0);
        model_picker::open(&mut shell);
        shell
    });
}

const SINGLE: [Row; 8] = [
    (27, "☐ Color", 0),
    (31, "1. Red", 0),
    (32, "Red option", 0),
    (33, "2. Blue", 0),
    (34, "Blue option", 0),
    (35, "3. Type something.", 0),
    (36, "3. Type something.", 1),
    (37, "4. Chat about this", 0),
];

const MULTI: [Row; 10] = [
    (28, "] A", 0),
    (29, "A option", 0),
    (30, "] B", 0),
    (31, "B option", 0),
    (32, "] C", 0),
    (33, "C option", 0),
    (34, "] Type something", 0),
    (35, "] Type something", 1),
    (36, "] Type something", 2),
    (37, "5. Chat about this", 0),
];

fn single(boot: &mut Boot) -> Shell<'_> {
    prompts::questioned(boot, &[prompts::colour()]).0
}

fn multi(boot: &mut Boot) -> Shell<'_> {
    prompts::questioned(boot, &[prompts::parts()]).0
}

/// A second question whose options stand on the rows of the first one's.
fn size() -> Value {
    serde_json::json!({"question": "Which size?", "header": "Size", "multiSelect": false,
        "options": [{"label": "Small", "description": "Small option"},
                    {"label": "Big", "description": "Big option"}]})
}

/// AC2, the questions, the review of their answers and the plan.
#[test]
fn the_pointer_marks_the_options_of_a_question_and_a_plan_as_recorded() {
    replay("single", &SINGLE, single);
    replay("multi", &MULTI, multi);
    let review = [
        (28, "✔ Submit", 0),
        (37, "1. Submit answers", 0),
        (38, "2. Cancel", 0),
    ];
    replay("review", &review, |boot| {
        let questions = [prompts::colour(), size()];
        let mut shell = prompts::questioned(boot, &questions).0;
        for _ in 0..2 {
            press(&mut shell, Key::Char('1'));
        }
        shell
    });
    let plan = [
        (11, "Here is", 1),
        (33, "Would you like", 1),
        (34, "1. Yes, auto-accept", 0),
        (35, "2. Yes, manually", 0),
        (36, "3. ", 0),
        (37, "shift+tab to approve", 0),
    ];
    replay("plan", &plan, |boot| prompts::planned(boot).0);
    // An option beside a preview takes no click and no mark.
    let preview = [
        (27, "1. Rows", 0),
        (28, "2. Grid", 0),
        (37, "Chat about this", 0),
    ];
    replay("preview", &preview, |boot| {
        let question = serde_json::json!({"question": "Which layout?", "header": "Layout",
            "multiSelect": false, "options": [
                {"label": "Rows", "description": "Stacked rows", "preview": "## Rows

- one
- two"},
                {"label": "Grid", "description": "A grid", "preview": "## Grid

- one
- two"}]});
        prompts::questioned(boot, &[question]).0
    });
}

/// AC2, the permission prompts.
#[test]
fn the_pointer_marks_the_choices_of_a_permission_prompt_as_recorded() {
    // Ryuzi's prompt has no choice that switches to auto mode between the last two, and its
    // second one takes one row.
    let bash = [
        (32, "Do you want to", 0),
        (33, "1. Yes", 0),
        (34, "2. Yes, and", 0),
        (35, "2. Yes, and", 0),
        (36, "2. Yes, and", 0),
        (37, "3. No", 0),
        (38, "3. No", 1),
    ];
    replay("bash", &bash, |boot| prompts::asked(boot, false).0);
    replay("bash-amend", &bash, |boot| prompts::asked(boot, false).0);
    let edit = [(35, "1. Yes", 0), (36, "2. Yes, and", 0), (37, "3. No", 0)];
    replay("edit", &edit, |boot| prompts::asked(boot, true).0);
    let rule = [(34, "1. Yes", 0), (35, "npm run *", 0)];
    for case in ["rule", "rule-stay"] {
        replay(case, &rule, |boot| {
            let call = bash_call("c1", "npm run build", "Build the project");
            let turns = vec![vec![call], text("Done.")];
            let (mut shell, _) = tool_shell(boot, turns, Policy::default(), None);
            shell.enter("Go.");
            prompts::publish(&mut shell, Instant::now());
            shell
        });
    }
}

/// While "Chat about this" has the focus the options are no targets: none is marked, and a click
/// chooses none.
#[test]
fn no_option_is_marked_or_chosen_while_the_focus_is_on_chat_about_this() {
    for case in ["single-chat", "single-chat-click"] {
        replay(case, &SINGLE, single);
    }
    for case in ["multi-chat-click", "multi-submit-chat", "multi-option-chat"] {
        replay(case, &MULTI, multi);
    }
}

/// The `theme-under` and `pages` cases: a dialog or a question that opens under a pointer that
/// stands still marks nothing until it moves to another cell.
#[test]
fn what_opens_under_a_resting_pointer_is_marked_at_its_next_motion() {
    let (row, light) = {
        let mut boot = Boot::default();
        let shell = themed(&mut boot);
        let row = row_of(&shell, "Light mode");
        (row, block(row..row + 1, 2, 118))
    };
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = coloured(shell(&mut boot, conversation), true);
    point(&mut shell, (row, 8));
    shell.enter("/theme");
    dialogs::publish(&mut shell, Instant::now());
    assert_eq!(marked(&shell), Cells::new());
    point(&mut shell, (row, 8));
    assert_eq!(marked(&shell), Cells::new());
    point(&mut shell, (row, 9));
    assert_eq!(marked(&shell), light);
    // It goes with the dialog, and the same dialog opened again under the pointer has none.
    shell.key(Key::Esc);
    shell.enter("/theme");
    dialogs::publish(&mut shell, Instant::now());
    assert_eq!(marked(&shell), Cells::new());

    let mut boot = Boot::default();
    let questions = [prompts::colour(), size()];
    let mut shell = coloured(prompts::questioned(&mut boot, &questions).0, true);
    let blue = row_of(&shell, "2. Blue");
    point(&mut shell, (blue, 5));
    assert_eq!(marked(&shell), block(blue..blue + 1, 0, 20));
    shell.key(Key::Char('1'));
    assert_eq!(marked(&shell), Cells::new());
    // A motion read before the new question's frame moves the pointer and marks nothing.
    point(&mut shell, (blue, 4));
    dialogs::publish(&mut shell, Instant::now());
    assert_eq!(row_of(&shell, "2. Big"), blue);
    assert_eq!(marked(&shell), Cells::new());
    point(&mut shell, (blue, 6));
    assert_eq!(marked(&shell), block(blue..blue + 1, 0, 20));
}

/// The `theme-click` case: only a motion with no button held moves the mark.
#[test]
fn a_press_a_drag_and_a_release_leave_the_mark() {
    let mut boot = Boot::default();
    let mut shell = coloured(themed(&mut boot), true);
    let light = row_of(&shell, "Light mode");
    point(&mut shell, (light, 8));
    let on = block(light..light + 1, 2, 118);
    assert_eq!(marked(&shell), on);
    let now = Instant::now();
    let to = light + 2;
    for raw in [
        format!("\x1b[<0;9;{}M", light + 1),
        format!("\x1b[<32;9;{}M", to + 1),
        format!("\x1b[<0;9;{}m", to + 1),
    ] {
        send(&mut shell, &raw, now);
        // The selection is not copied to this machine's clipboard; a press reads the setting.
        shell.selection.copy_on_select = Some(false);
        let selected = drawn(&shell, SCREEN).1;
        assert_eq!(&marked(&shell) - &selected, &on - &selected, "{raw:?}");
    }
    point(&mut shell, (to, 9));
    assert!(marked(&shell).contains(&(to, 60)));
    assert!(!marked(&shell).contains(&(light, 4)));
}

/// A plan that the wheel turns leaves its choices where they are, so the pointer left none (from
/// the source, chunk-jejvrp4j.js `followHover`, which enters and leaves only the rows that count;
/// not recorded).
#[test]
fn a_plan_turned_by_the_wheel_keeps_the_mark() {
    let mut boot = Boot::default();
    let mut shell = coloured(plan_dialog_shell(&mut boot), true);
    publish_plan(&mut shell, HEIGHT);
    let row = row_of(&shell, "2. Yes, manually");
    let on = |row: usize| block(row..row + 1, 3, 47);
    point(&mut shell, (row, 8));
    assert_eq!(marked(&shell), on(row));
    let before = shell.screen();
    send(&mut shell, "[<65;9;9M", Instant::now());
    assert_ne!(shell.screen(), before);
    assert!(shell.conversation.undrawn_prompt());
    assert_eq!(marked(&shell), on(row));
    // A motion read before the turned plan is drawn enters the choice under it.
    let raw = format!("[<35;9;{row}M");
    for input in keys::Parser::default().push(&raw) {
        shell.read_input(Some(1), input, Instant::now(), WIDTH, HEIGHT);
    }
    assert_eq!(marked(&shell), on(row - 1));
    shell.conversation.drawn();
    assert_eq!(marked(&shell), on(row - 1));
}

/// Keys that move the focus of the rewind choices leave the mark, as in every other list.
#[test]
fn the_mark_stays_while_the_focus_of_the_rewind_choices_moves() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("hover-rewind-focus");
    let mut shell = coloured(dialogs::rewinding(&mut boot, &scratch, 1), true);
    dialogs::publish(&mut shell, Instant::now());
    let row = row_of(&shell, "4. Never mind");
    let on = block(row..row + 1, 2, 118);
    point(&mut shell, (row, 8));
    assert_eq!(marked(&shell), on);
    for key in [Key::Down, Key::Down, Key::Down, Key::Up] {
        shell.key(key);
        assert_eq!(marked(&shell), on, "{key:?}");
        shell.screen();
        shell.conversation.drawn();
        assert_eq!(marked(&shell), on, "{key:?} drawn");
    }
}

/// The answers of the question that trusts a directory are disabled for 500 ms and take no pointer
/// (from the source, chunk-5evxgd5d.js `Ts` and chunk-mj5w9p1s.js `Li`; not recorded). Those of
/// the other questions only drop a click at first.
#[test]
fn the_trust_question_marks_no_answer_while_its_answers_are_disabled() {
    let mut boot = Boot::default();
    let (shell, _, shown) = answers::asked(&mut boot, Question::Trust);
    let mut shell = coloured(shell, true);
    let row = row_of(&shell, "Yes, add it");
    for (after, column, cells) in [
        (0, 8, Cells::new()),
        (499, 9, Cells::new()),
        // The pointer that rests there does not go in to it.
        (500, 9, Cells::new()),
        (501, 10, block(row..row + 1, 3, 117)),
    ] {
        let raw = format!("[<35;{};{}M", column + 1, row + 1);
        send(&mut shell, &raw, shown + Duration::from_millis(after));
        assert_eq!(marked(&shell), cells, "after {after} ms");
    }
    let mut boot = Boot::default();
    let (shell, _, shown) = answers::asked(&mut boot, Question::Delete);
    let mut shell = coloured(shell, true);
    let row = row_of(&shell, "Yes, delete");
    send(&mut shell, &format!("[<35;9;{}M", row + 1), shown);
    assert_eq!(marked(&shell), block(row..row + 1, 2, 118));
}

/// A plan prompt too short for a line of its plan takes no click, and so marks no choice.
#[test]
fn a_plan_that_shows_no_line_marks_no_choice() {
    for (height, shows) in [(12, false), (20, true)] {
        let mut boot = Boot::default();
        let mut shell = coloured(plan_dialog_shell(&mut boot), true);
        let rows = publish_plan(&mut shell, height);
        let row = rows.iter().position(|row| row.contains("2. Yes, manually"));
        let raw = format!("[<35;9;{}M", row.unwrap() + 1);
        for input in keys::Parser::default().push(&raw) {
            shell.input(input, Instant::now(), WIDTH, height);
        }
        let marks = !drawn(&shell, (WIDTH, height)).0.is_empty();
        assert_eq!(marks, shows, "{height} rows");
    }
}

/// The picker over twenty Models.
fn long(boot: &mut Boot) -> Shell<'_> {
    let ids: Vec<_> = (1..=20).map(|n| format!("row-{n:02}")).collect();
    let ids: Vec<_> = ids.iter().map(String::as_str).collect();
    let (mut shell, ..) = model_picker::picker_over(boot, &ids, 0);
    model_picker::open(&mut shell);
    dialogs::publish(&mut shell, Instant::now());
    coloured(shell, true)
}

/// The `modellong` and `modelreturn` cases: the mark goes when the list shows other Models, and
/// comes back only when the pointer enters an option.
#[test]
fn a_scrolled_list_drops_the_mark_until_the_pointer_enters_an_option() {
    let mut boot = Boot::default();
    let mut shell = long(&mut boot);
    let row = row_of(&shell, "9. row-09");
    let on = |row: usize| block(row..row + 1, 2, 118);
    point(&mut shell, (row, 8));
    // Keys that move only the focus leave it.
    for _ in 0..9 {
        press(&mut shell, Key::Down);
        assert_eq!(marked(&shell), on(row));
    }
    press(&mut shell, Key::Down);
    assert_eq!(row_of(&shell, "9. row-09"), row - 1);
    assert_eq!(marked(&shell), Cells::new());
    // On the row that Model moved to, the pointer never left it.
    point(&mut shell, (row - 1, 8));
    assert_eq!(marked(&shell), Cells::new());
    point(&mut shell, (row, 8));
    assert_eq!(marked(&shell), on(row));
    point(&mut shell, (row - 1, 9));
    assert_eq!(marked(&shell), on(row - 1));
    // A list that scrolled away and back shows the same Models, and the mark stays gone.
    for (key, times) in [(Key::Down, 9), (Key::Up, 19)] {
        for _ in 0..times {
            press(&mut shell, key);
        }
        assert_eq!(marked(&shell), Cells::new());
    }
    assert_eq!(row_of(&shell, "9. row-09"), row);
    point(&mut shell, (row, 9));
    assert_eq!(marked(&shell), on(row));
}

/// The same for the wheel, on a screen that the list does not fit.
#[test]
fn a_list_turned_by_the_wheel_drops_the_mark() {
    const SHORT: (usize, usize) = (WIDTH, 20);
    let turn = |shell: &mut Shell| {
        shell.key_at(Key::WheelDown, SHORT.0, SHORT.1);
        shell.screen_at(SHORT.0, SHORT.1);
        shell.conversation.drawn();
    };
    let point = |shell: &mut Shell, row: usize| {
        let raw = format!("\x1b[<35;9;{}M", row + 1);
        for input in keys::Parser::default().push(&raw) {
            shell.input(input, Instant::now(), SHORT.0, SHORT.1);
        }
    };
    let on = |row: usize| block(row..row + 1, 2, 118);
    let shown = |shell: &Shell| drawn(shell, SHORT).0;
    let mut boot = Boot::default();
    let mut shell = long(&mut boot);
    turn(&mut shell);
    point(&mut shell, 10);
    assert_eq!(shown(&shell), on(10));
    let before = shell.screen_at(SHORT.0, SHORT.1);
    turn(&mut shell);
    assert_ne!(shell.screen_at(SHORT.0, SHORT.1), before);
    assert_eq!(shown(&shell), Cells::new());
    point(&mut shell, 11);
    point(&mut shell, 10);
    assert_eq!(shown(&shell), on(10));
}

/// The `modelmore` and `modelfollow` cases: a row that counts the hidden Models is marked from the
/// column before its words to the one after, and follows what is drawn under the pointer.
#[test]
fn a_more_row_is_marked_while_it_is_drawn_under_the_pointer() {
    let mut boot = Boot::default();
    let mut shell = long(&mut boot);
    let more = row_of(&shell, "↓ 10 more");
    let on = |to: usize| block(more..more + 1, 3, to);
    for (column, end) in [(2, 3), (3, 14), (13, 14), (14, 3), (6, 14)] {
        point(&mut shell, (more, column));
        assert_eq!(marked(&shell), on(end), "{column}");
    }
    for _ in 0..10 {
        press(&mut shell, Key::Down);
    }
    assert_eq!(row_of(&shell, "↓ 9 more"), more);
    assert_eq!(marked(&shell), on(13));
    for (key, times, cells) in [(Key::Down, 9, Cells::new()), (Key::Up, 19, on(14))] {
        for _ in 0..times {
            press(&mut shell, key);
        }
        assert_eq!(marked(&shell), cells, "{key:?}");
    }
    // Without colours, its arrow is inverse.
    let arrow = block(more..more + 1, 4, 5);
    shell.conversation = shell.conversation.with_theme(theme::Theme::default());
    assert_eq!(drawn(&shell, SCREEN), (Cells::new(), arrow));
}

/// AC3: moves over every cell of the screen. The marked option is the one a click on that cell
/// chooses, and the panel stays as it is.
fn compare_every_cell(mut shell: Shell) {
    dialogs::publish(&mut shell, Instant::now());
    let before = shell.conversation.panel_at(WIDTH, HEIGHT);
    let options = shell.conversation.options(WIDTH, HEIGHT);
    let mut cells = BTreeMap::<usize, Cells>::new();
    let mut under = Vec::new();
    {
        let frame = shell.mouse_frame(WIDTH, HEIGHT);
        for row in 0..HEIGHT {
            let panel_row = frame.panel_row(row, HEIGHT);
            for column in 0..WIDTH {
                let option = panel_row.and_then(|row| options.at((row, column)));
                if let Some(option) = option {
                    cells.entry(option).or_default().insert((row, column));
                }
                under.push(((row, column), option));
            }
        }
    }
    assert!(cells.len() >= 3);
    for (cell, option) in under {
        point(&mut shell, cell);
        let expected = option.map(|option| cells[&option].clone());
        assert_eq!(marked(&shell), expected.unwrap_or_default(), "{cell:?}");
    }
    assert_eq!(shell.conversation.panel_at(WIDTH, HEIGHT), before);
    assert!(shell.conversation.modal());
}

#[test]
fn the_marked_option_is_the_one_a_click_on_the_cell_chooses() {
    let mut boot = Boot::default();
    let (shell, record, _) = prompts::asked(&mut boot, false);
    compare_every_cell(coloured(shell, true));
    assert_eq!(record.provider.requests().len(), 1);
    assert!(record.ran().is_empty() && record.rules.lock().unwrap().is_empty());
    let mut boot = Boot::default();
    compare_every_cell(coloured(themed(&mut boot), true));
}

/// AC4: the classic renderer marks nothing (`theme-classic` and `single-classic`).
#[test]
fn the_classic_renderer_marks_no_option() {
    for case in ["theme-classic", "single-classic"] {
        for tail in ["", "-mono"] {
            for step in steps(&format!("{case}{tail}")).iter().skip(1) {
                assert!(step["styles"].is_null(), "{case}{tail} {}", step["label"]);
            }
        }
    }
    let mut boot = Boot::default();
    let mut shell = coloured(themed(&mut boot), true);
    let light = row_of(&shell, "Light mode");
    shell.composer.classic = true;
    point(&mut shell, (light, 8));
    assert_eq!(marked(&shell), Cells::new());
    // Nor does the fullscreen one, before the pointer moves there.
    shell.composer.classic = false;
    assert_eq!(marked(&shell), Cells::new());
    point(&mut shell, (light, 9));
    assert_eq!(marked(&shell), block(light..light + 1, 2, 118));
}

/// AC5: a pointer that moves over an open prompt lays out no transcript row again.
#[test]
fn motion_over_an_option_reuses_the_drawn_transcript() {
    let mut boot = Boot::default();
    let mut shell = coloured(prompts::asked(&mut boot, false).0, true);
    // The mark of the asking call would blink, which lays the rows out again every 500 ms.
    shell.conversation = shell.conversation.with_reduced_motion(true);
    let lines: Vec<_> = (0..320).map(|n| format!("Line{n:03} word")).collect();
    shell.transcript.push(Entry::reply(lines.join("\n")));
    let yes = row_of(&shell, "1. Yes");
    point(&mut shell, (yes, 3));
    let on = block(yes..yes + 1, 1, 119);
    assert_eq!(marked(&shell), on);
    let layouts = view::LAYOUTS.get();
    for column in 4..60 {
        point(&mut shell, (yes, column));
        assert_eq!(marked(&shell), on);
    }
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
}

#[test]
fn a_click_on_the_marked_option_chooses_it() {
    let mut boot = Boot::default();
    let (shell, record, shown) = prompts::asked(&mut boot, false);
    let mut shell = coloured(shell, true);
    let yes = row_of(&shell, "1. Yes");
    point(&mut shell, (yes, 8));
    assert!(!marked(&shell).is_empty());
    click(&mut shell, (yes, 8), SCREEN, shown + SETTLE);
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert_eq!(record.ran().len(), 1);
}
