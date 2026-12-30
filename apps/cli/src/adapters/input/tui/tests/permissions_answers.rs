//! A click on an answer of a question of /permissions: the ones that trust a directory, delete a
//! rule and remove a directory (f02-terminal-interaction R22;
//! tests/fixtures/terminal/permissions-answer-clicks-120x40.json).
use super::dialog_clicks::{cells, publish, with_a_row_added};
use super::option_clicks::{click, click_text, row_of, SCREEN};
use super::*;
use crate::domain::permission::{Launch, SourceSettings};
use serde_json::Value;

const RECORDING: &str = include_str!(
    "../../../../../../../tests/fixtures/terminal/permissions-answer-clicks-120x40.json"
);

const RULE: &str = "Bash(echo local-allow)";
const EXTRA_A: &str = fixture_path!("extraA");
const EXTRA_B: &str = fixture_path!("extraB");

/// A question of the panel, as the recording names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Question {
    Trust,
    Delete,
    Remove,
}
use Question::{Delete, Remove, Trust};

const QUESTIONS: [Question; 3] = [Trust, Delete, Remove];

impl Question {
    /// The answers from the top, and the one that has the focus at first.
    fn answers(self) -> ([&'static str; 2], usize) {
        match self {
            Trust => (["No, leave it out", "Yes, add it"], 0),
            Delete => (["Yes, delete", "No, cancel"], 1),
            Remove => (["Yes, remove", "No, cancel"], 1),
        }
    }

    /// How long it takes no click after its frame: the reference's own times, which the
    /// recording's at cases lie on both sides of (chunk-5evxgd5d.js `Fpe`, chunk-jejvrp4j.js
    /// `PUs`).
    fn settle(self) -> Duration {
        Duration::from_millis(if self == Trust { 500 } else { 300 })
    }
}

/// The panel with `question` open, over the local rules `rule` and another or over two added
/// folders, and the log of what it saves.
pub(super) fn asking<'a>(
    boot: &'a mut Boot,
    question: Question,
    rule: &str,
) -> (Shell<'a>, Arc<Mutex<Vec<String>>>) {
    let local = SourceSettings {
        allow: [rule, "Bash(echo second)"]
            .map(|text| Rule::parse(text).unwrap())
            .to_vec(),
        ..SourceSettings::default()
    };
    let rules = (Launch::default(), vec![(Source::Local, local)]);
    let (mut shell, _, log) =
        panel::panel_shell(boot, Vec::new(), rules, panel::extra_files(), None);
    let press = |shell: &mut Shell, keys: &[Key]| {
        for key in keys {
            shell.key(*key);
        }
    };
    let ask_trust = |shell: &mut Shell, folder: &str| {
        shell.key(Key::Enter);
        for c in folder.chars() {
            shell.key(Key::Char(c));
        }
        shell.key(Key::Enter);
    };
    shell.enter("/permissions");
    if question == Delete {
        press(&mut shell, &[Key::Down, Key::Down, Key::Enter]);
        return (shell, log);
    }
    press(&mut shell, &[Key::Right, Key::Right, Key::Right, Key::Down]);
    if question == Trust {
        ask_trust(&mut shell, EXTRA_A);
        return (shell, log);
    }
    for folder in [EXTRA_A, EXTRA_B] {
        ask_trust(&mut shell, folder);
        press(&mut shell, &[Key::Down, Key::Enter]);
    }
    press(&mut shell, &[Key::Down, Key::Enter]);
    (shell, log)
}

/// [`asking`] with its frame published, and the time of the frame.
pub(super) fn asked(
    boot: &mut Boot,
    question: Question,
) -> (Shell<'_>, Arc<Mutex<Vec<String>>>, Instant) {
    let (mut shell, log) = asking(boot, question, RULE);
    let shown = Instant::now();
    publish(&mut shell, shown);
    (shell, log, shown)
}

/// What the panel shows, the working directories and what was saved.
type State = (Option<Vec<String>>, Vec<PathBuf>, Vec<String>);

fn state(shell: &Shell, log: &Mutex<Vec<String>>) -> State {
    (
        shell.conversation.panel(WIDTH),
        shell.conversation.places().unwrap().working.clone(),
        log.lock().unwrap().clone(),
    )
}

/// Sends the mouse and focus `reports` at `at`. A selection they make is not copied: that would
/// write this machine's clipboard.
pub(super) fn send(shell: &mut Shell, parser: &mut keys::Parser, reports: &str, at: Instant) {
    for input in parser.push_at(reports, at) {
        // A press reads the setting anew.
        shell.selection.copy_on_select = Some(false);
        shell.input(input, at, WIDTH, HEIGHT);
    }
}

/// Moves the focus from the answer `from` to `to`.
fn focus(shell: &mut Shell, from: usize, to: usize) {
    if from != to {
        shell.key(if to > from { Key::Down } else { Key::Up });
    }
}

/// Every answer, with the focus on it and off it: a click answers as Enter on it does, and only
/// Yes gives access to a directory, deletes a rule or takes a directory away. Esc is No, as in the
/// source (chunk-ck6vdy5z.js `VT`, and chunk-7cdkk51b.js `TJt` for the trust question).
#[test]
fn a_click_on_an_answer_answers_as_enter_on_it_does() {
    for question in QUESTIONS {
        let (answers, focused) = question.answers();
        for (index, answer) in answers.into_iter().enumerate() {
            let mut boot = Boot::default();
            let (mut shell, log, _) = asked(&mut boot, question);
            let before = state(&shell, &log);
            focus(&mut shell, focused, index);
            shell.key(Key::Enter);
            let keyed = state(&shell, &log);
            let changed = (&before.1, &before.2) != (&keyed.1, &keyed.2);
            assert_eq!(changed, answer.starts_with("Yes"), "{question:?} {answer}");
            if !changed {
                let mut boot = Boot::default();
                let (mut shell, log, _) = asked(&mut boot, question);
                shell.key(Key::Esc);
                assert_eq!(state(&shell, &log), keyed, "{question:?} Esc");
            }

            for on in [0, 1] {
                let mut boot = Boot::default();
                let (mut shell, log, shown) = asked(&mut boot, question);
                focus(&mut shell, focused, on);
                let at = shown + question.settle();
                let effects = click_text(&mut shell, answer, 8, SCREEN, at);
                assert!(effects.is_empty(), "{question:?} {answer}");
                let clicked = state(&shell, &log);
                assert_eq!(clicked, keyed, "{question:?} {answer}, focus on {on}");
            }
        }
    }
}

/// The option under every cell of each question, at both sizes: an answer's own row between the
/// dialog's paddings, and no other cell.
#[test]
fn every_cell_of_each_question_keeps_its_answer() {
    let mut got = Vec::new();
    for question in QUESTIONS {
        let mut boot = Boot::default();
        let (shell, _, _) = asked(&mut boot, question);
        for (width, height) in [(120, 40), (80, 24)] {
            got.push(format!(
                "{question:?} {width}x{height} | {}",
                cells(&shell, width, height)
            ));
        }
    }
    let expected = [
        "Trust 120x40 | 36: 3..117=0, 37: 3..117=1",
        "Trust 80x24 | 20: 3..77=0, 21: 3..77=1",
        "Delete 120x40 | 36: 2..118=0, 37: 2..118=1",
        "Delete 80x24 | 20: 2..78=0, 21: 2..78=1",
        "Remove 120x40 | 36: 2..118=0, 37: 2..118=1",
        "Remove 80x24 | 20: 2..78=0, 21: 2..78=1",
    ];
    assert_eq!(got, expected, "{}", got.join("\n"));
}

/// A rule wider than the screen or of two lines, and a screen shorter than the question, move no
/// answer away from the cells that choose it.
#[test]
fn the_answers_stay_under_their_cells_whatever_the_rule() {
    let long = format!("Bash(echo {})", "long ".repeat(60).trim_end());
    for rule in [long.as_str(), "Bash(echo one\necho two)"] {
        for size in [(120, 40), (80, 24), (60, 7)] {
            for (answer, deletes) in [("No, cancel", false), ("Yes, delete", true)] {
                let mut boot = Boot::default();
                let (mut shell, log) = asking(&mut boot, Delete, rule);
                let shown = Instant::now();
                publish(&mut shell, shown);
                click_text(&mut shell, answer, 8, size, shown + Delete.settle());
                let saved = log.lock().unwrap().clone();
                assert_eq!(saved.len(), usize::from(deletes), "{size:?} {answer}");
                let open = shell.conversation.panel(WIDTH).unwrap();
                assert!(
                    !open.iter().any(|row| row.contains("No, cancel")),
                    "{size:?} {answer}: {open:#?}"
                );
            }
        }
    }
}

/// permissions-answer-clicks-120x40.json, the at, activation and drag cases: a question takes no
/// click before its frame, in its first moments or from the press that brings the window to the
/// front, and a drag over its answers selects them.
#[test]
fn a_question_drops_an_early_an_activating_and_a_dragged_click() {
    for question in QUESTIONS {
        let (answers, _) = question.answers();
        let mut boot = Boot::default();
        let (mut shell, log) = asking(&mut boot, question, RULE);
        let open = state(&shell, &log);
        let rows = answers.map(|answer| row_of(&shell, answer));
        let start = Instant::now();
        // No frame was published. The clicks are too far apart for a double click.
        for cell in rows.into_iter().zip([8, 20]) {
            click(&mut shell, cell, SCREEN, start + Duration::from_secs(5));
        }
        assert_eq!(state(&shell, &log), open, "{question:?} before its frame");
        let shown = start + Duration::from_secs(10);
        publish(&mut shell, shown);
        for (row, column) in rows.into_iter().zip([8, 20]) {
            let early = shown + question.settle() - Duration::from_millis(1);
            click(&mut shell, (row, column), SCREEN, early);
        }
        assert_eq!(state(&shell, &log), open, "{question:?} early");

        let mut at = shown + Duration::from_secs(1);
        for row in rows {
            let cell = format!("9;{}", row + 1);
            let reports = format!("\x1b[O\x1b[I\x1b[<0;{cell}M\x1b[<0;{cell}m");
            send(&mut shell, &mut keys::Parser::default(), &reports, at);
            at += Duration::from_secs(1);
        }
        assert_eq!(state(&shell, &log), open, "{question:?} activation");

        let (top, bottom) = (rows[0] + 1, rows[1] + 1);
        let drag = format!("\x1b[<0;9;{top}M\x1b[<32;21;{bottom}M\x1b[<0;21;{bottom}m");
        send(&mut shell, &mut keys::Parser::default(), &drag, at);
        assert_eq!(state(&shell, &log), open, "{question:?} drag");
        assert!(shell.selection.shown(), "{question:?}");
        // The same cell answers once it is a click like any other.
        at += Duration::from_secs(1);
        click(&mut shell, (rows[1], 8), SCREEN, at);
        assert_ne!(shell.conversation.panel(WIDTH), open.0, "{question:?}");
    }
}

/// A double click on Yes whose first press came too early. The trust question's answers are disabled
/// then and leave the click alone, so the second press selects a word and trusts nothing; the other
/// questions drop the first click as a stray one, and the second answers (from the source,
/// chunk-mj5w9p1s.js `Ba` and chunk-jejvrp4j.js `clickCount`; not recorded).
#[test]
fn a_double_click_begun_too_early_trusts_no_directory() {
    for question in QUESTIONS {
        let mut boot = Boot::default();
        let (mut shell, log, shown) = asked(&mut boot, question);
        let open = state(&shell, &log);
        let (answers, _) = question.answers();
        let yes = answers.into_iter().find(|answer| answer.starts_with("Yes"));
        let cell = format!("7;{}", row_of(&shell, yes.unwrap()) + 1);
        let click = format!("\x1b[<0;{cell}M\x1b[<0;{cell}m");
        let mut parser = keys::Parser::default();
        let early = shown + question.settle() - Duration::from_millis(1);
        send(&mut shell, &mut parser, &click, early);
        assert_eq!(state(&shell, &log), open, "{question:?} early");
        let second = early + Duration::from_millis(400);
        send(&mut shell, &mut parser, &click, second);
        let answered = state(&shell, &log) != open;
        assert_eq!(answered, question != Trust, "{question:?}");
        assert_eq!(shell.selection.shown(), question == Trust, "{question:?}");
        if question == Trust {
            let later = second + Duration::from_secs(1);
            send(&mut shell, &mut parser, &click, later);
            assert_ne!(state(&shell, &log), open, "a click after the double click");
        }
    }
}

/// A question opened after another was answered waits for its own frame: a second click there
/// deletes no second rule.
#[test]
fn the_next_question_waits_for_its_own_frame() {
    let mut boot = Boot::default();
    let (mut shell, log, shown) = asked(&mut boot, Delete);
    let row = row_of(&shell, "Yes, delete");
    let settle = Delete.settle();
    let answered = shown + settle;
    click(&mut shell, (row, 8), SCREEN, answered);
    assert_eq!(log.lock().unwrap().len(), 1);
    // The mark is on the rule that took the deleted one's place.
    shell.key(Key::Enter);
    let open = shell.conversation.panel(WIDTH);
    assert_eq!(row_of(&shell, "Yes, delete"), row);
    click(&mut shell, (row, 20), SCREEN, answered + settle + settle);
    assert_eq!(shell.conversation.panel(WIDTH), open);
    let next = answered + Duration::from_secs(2);
    publish(&mut shell, next);
    let early = next + settle - Duration::from_millis(1);
    click(&mut shell, (row, 8), SCREEN, early);
    assert_eq!(shell.conversation.panel(WIDTH), open);
    assert_eq!(log.lock().unwrap().len(), 1);
    click(&mut shell, (row, 20), SCREEN, next + settle);
    assert_eq!(log.lock().unwrap().len(), 2);
}

/// A later row above the answers or below the footer moves no click.
#[test]
fn a_row_added_to_a_question_of_permissions_moves_no_click() {
    fn trusting(boot: &mut Boot) -> Shell<'_> {
        asking(boot, Trust, RULE).0
    }
    fn deleting(boot: &mut Boot) -> Shell<'_> {
        asking(boot, Delete, RULE).0
    }
    fn removing(boot: &mut Boot) -> Shell<'_> {
        asking(boot, Remove, RULE).0
    }
    with_a_row_added(trusting, a_click_on_an_answer_answers_as_enter_on_it_does);
    // The clicks above ran over all three questions; these two draw the added rows as well.
    with_a_row_added(deleting, || ());
    with_a_row_added(removing, || ());
}

/// A recorded row of the panel in Ryuzi's words: its name, its folders, no Auto mode tab, the
/// description of a Session without auto mode (ADR 0041), and plain blanks.
fn ryuzi(row: &str) -> String {
    row.replace(
        "won't ask for these. Rules off in auto mode aren't listed.",
        "won't ask before using allowed tools.",
    )
    .replace("Claude Code", "Ryuzi")
    .replace("   Auto mode", "")
    .replace('\u{a0}', " ")
    .replace("{ws}", fixture_path!("ws"))
    .replace(r"{root}\", &format!("{}{MAIN_SEPARATOR}", fixture_path!()))
    .replace("{root}", fixture_path!())
}

/// The screen rows of the open panel that are not blank, from its upper rule down.
fn shown(shell: &Shell) -> Vec<(usize, String)> {
    let panel = shell.conversation.panel(WIDTH).unwrap();
    let top = HEIGHT - panel.len();
    (panel.into_iter().enumerate())
        .filter(|(_, row)| !row.is_empty())
        .map(|(at, row)| (top + at, row))
        .collect()
}

/// The rows of a recorded screen from its row `from` down, in Ryuzi's words.
fn recorded(screen: &Value, from: usize) -> Vec<(usize, String)> {
    let mut rows: Vec<_> = (screen["rows"].as_object().unwrap().iter())
        .map(|(at, row)| (at.parse().unwrap(), ryuzi(row.as_str().unwrap())))
        .filter(|(at, _)| *at >= from)
        .collect();
    rows.sort();
    rows
}

/// The first row of the answers in the recording and in Ryuzi.
const ANSWERS: usize = 36;

/// Makes the gesture of `case` on its recorded cells and compares the panel, the transcript, the
/// working directories and what was saved with the recording.
fn replay(recording: &Value, case: &Value) -> bool {
    let name = case["name"].as_str().unwrap();
    let question = match case["dialog"].as_str().unwrap() {
        "trust" => Trust,
        "delete" => Delete,
        "remove" => Remove,
        other => panic!("{other}"),
    };
    let mut boot = Boot::default();
    let (mut shell, log, published) = asked(&mut boot, question);
    for key in case["keys"].as_array().into_iter().flatten() {
        shell.key(match key.as_str().unwrap() {
            "Up" => Key::Up,
            "Down" => Key::Down,
            other => panic!("{other}"),
        });
    }
    let open = state(&shell, &log);
    // An early case recorded no screen before its click, which left the question open.
    let before = case["before"].as_str();
    if let Some(before) = before {
        let before = recorded(&recording["screens"][before], ANSWERS);
        assert_eq!(shown(&shell)[shown(&shell).len() - 3..], before, "{name}");
    }

    let millis = |key: &str| Duration::from_millis(case[key].as_u64().unwrap());
    let cell = |key: &str| {
        let part = |at: usize| case[key][at].as_u64().unwrap() + 1;
        format!("{};{}", part(1), part(0))
    };
    let mut at = published + Duration::from_millis(1_700);
    let mut parser = keys::Parser::default();
    match case["gesture"].as_str().unwrap() {
        "key" => {
            assert_eq!(case["key"], "Enter", "{name}");
            shell.key(Key::Enter);
        }
        "drag" => {
            let (from, to) = (cell("cell"), cell("to"));
            let drag = format!("\x1b[<0;{from}M\x1b[<32;{to}M\x1b[<0;{to}m");
            send(&mut shell, &mut parser, &drag, at);
            assert!(shell.selection.shown(), "{name}");
        }
        gesture => {
            if gesture == "focus" {
                send(&mut shell, &mut parser, "\x1b[O", at);
                at += millis("awayMs");
                send(&mut shell, &mut parser, "\x1b[I", at);
                at += millis("backMs");
            } else if before.is_none() {
                at = published + millis("measuredMs");
            }
            let click = format!("\x1b[<0;{0}M\x1b[<0;{0}m", cell("cell"));
            send(&mut shell, &mut parser, &click, at);
        }
    }

    let after = &case["after"];
    let title = "  Permissions ";
    let answered = after["rows"].is_object()
        && (recorded(after, 0).iter()).any(|(_, row)| row.starts_with(title));
    if !answered {
        assert_eq!(state(&shell, &log), open, "{name}");
        if after["rows"].is_object() {
            let rows = shown(&shell);
            assert_eq!(rows[rows.len() - 3..], recorded(after, ANSWERS), "{name}");
        }
        return false;
    }
    assert_eq!(shown(&shell), recorded(after, 0), "{name}");
    let allowed = case["saved"]["local"]["permissions"]["allow"].as_array();
    let deleted = allowed.is_some_and(|rules| rules.iter().all(|rule| rule != RULE));
    let saved = match deleted {
        true => vec![format!("delete Local allow {RULE}")],
        false => Vec::new(),
    };
    assert_eq!(*log.lock().unwrap(), saved, "{name}");
    let listed = |folder: &&str| (shown(&shell).iter()).any(|(_, row)| row[..].ends_with(*folder));
    let working: Vec<_> = (["ws", "extraA", "extraB"].iter())
        .filter(|folder| **folder == "ws" || listed(folder))
        .map(|folder| Path::new(fixture_path!()).join(folder))
        .collect();
    assert_eq!(state(&shell, &log).1, working, "{name}");
    if let Some(changes) = case["changes"].as_str() {
        shell.key(Key::Esc);
        let result = match shell.transcript.last() {
            Some(Entry::Submitted { result, .. }) => &result[..],
            None => &[],
            other => panic!("{name}: {other:?}"),
        };
        // Ryuzi's folders to remove were added in the same panel, which the first rows say.
        let added = if question == Remove { 2 } else { 0 };
        let made: Vec<_> = (result[added..].iter())
            .map(|row| format!("⎿  {row}"))
            .collect();
        assert_eq!(made.join(" "), ryuzi(changes), "{name}");
    }
    true
}

/// permissions-answer-clicks-120x40.json, every case.
#[test]
fn every_recorded_gesture_does_what_the_recording_shows() {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let mut answered = 0;
    for case in recording["cases"].as_array().unwrap() {
        answered += usize::from(replay(&recording, case));
    }
    // For each question: both answers with the focus on and off them and by Enter, Yes on the
    // first and last column of its cells and on two clicks late enough.
    assert_eq!(answered, 3 * 10);
}
