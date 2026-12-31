//! The questions of two answers in the screen-reader mode: the confirmation of a model switch, the
//! question that trusts a directory, the questions of /permissions and the offer of the fullscreen
//! renderer read `y.` and `n.` and take a typed answer (f02-terminal-interaction R40;
//! tests/fixtures/terminal/screen-reader-yes-no-120x40.json).
#[cfg(windows)]
use serde_json::Value;

#[cfg(windows)]
use super::super::yes_no::{TRUST_WINDOW, WINDOW};
#[cfg(windows)]
use super::dialog_clicks::choosing;
#[cfg(windows)]
use super::dialog_clicks::{offered, switching, trusting};
#[cfg(windows)]
use super::permissions_answers::{asking, Question};
use super::*;

#[cfg(windows)]
const RECORDING: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/screen-reader-yes-no-120x40.json");

#[cfg(windows)]
const FOLDER: &str = r"D:\p\extraA";

/// A dialog of the recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(windows)]
enum Asks {
    Switch,
    AddDir,
    Panel(Question),
    Offer,
}
#[cfg(windows)]
use Asks::{AddDir, Offer, Panel, Switch};

/// Each launch of the recording that asks once the dialog is on the screen, its dialog, the input
/// that opened it, and what the person is left with: yes, no, or the question still open.
#[cfg(windows)]
const LAUNCHES: [(&str, Asks, &str, Option<bool>); 20] = [
    ("switch-y", Switch, "submit-ask", Some(true)),
    ("switch-no", Switch, "submit-ask", Some(false)),
    ("switch-empty", Switch, "submit-ask", Some(false)),
    ("switch-x", Switch, "submit-ask", None),
    ("switch-y-keys", Switch, "submit-ask", Some(true)),
    ("switch-paste", Switch, "submit-ask", Some(true)),
    ("switch-paste-empty", Switch, "submit-ask", Some(false)),
    ("switch-window", Switch, "submit-ask", Some(false)),
    ("trust-esc", AddDir, "submit-ask", Some(false)),
    ("trust-n", AddDir, "submit-ask", Some(false)),
    ("trust-y", AddDir, "submit-ask", Some(true)),
    ("trust-window", AddDir, "submit-ask", Some(false)),
    ("trust-window-esc", AddDir, "submit-ask", Some(false)),
    (
        "panel-trust",
        Panel(Question::Trust),
        "question-key",
        Some(false),
    ),
    ("delete", Panel(Question::Delete), "ask-key", Some(false)),
    ("delete-n", Panel(Question::Delete), "ask-key", Some(false)),
    ("remove", Panel(Question::Remove), "ask-key", Some(false)),
    ("offer-n", Offer, "wait-ask", Some(false)),
    ("offer-esc", Offer, "wait-ask", Some(false)),
    ("offer-window", Offer, "wait-early", Some(false)),
];

#[cfg(windows)]
impl Asks {
    /// The open dialog in the screen-reader mode, whose first frame was written at `shown`.
    fn open(self, boot: &mut Boot, shown: Instant) -> Shell<'_> {
        let mut shell = match self {
            Switch => switching(boot).0,
            AddDir => trusting(boot),
            Panel(question) => asking(boot, question, "Bash(echo local-allow)").0,
            Offer => offered(boot),
        };
        read_aloud(&mut shell);
        shell.question_drawn(shown);
        shell
    }

    /// The line the dialog starts with.
    fn title(self) -> &'static str {
        match self {
            Switch => "Switch model?",
            AddDir | Panel(Question::Trust) => "Permission Required: Adding a new directory:",
            Panel(Question::Delete) => "Delete allow rule?",
            Panel(Question::Remove) => "Remove directory from workspace?",
            Offer => "Try the new fullscreen renderer?",
        }
    }
}

/// Turns the screen-reader mode on.
fn read_aloud(shell: &mut Shell) {
    let settings = reader::Settings::read(true, |_| None).unwrap();
    shell.reader = Some(shell::Reader::new(settings));
}

/// The flat lines of the open question, wrapped on a screen of 120 columns, and the caret's line
/// and column among them.
#[cfg(windows)]
fn read(shell: &Shell) -> (Vec<String>, (usize, usize)) {
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    let question = shell.reader_question(&frame, WIDTH, HEIGHT);
    assert!(question.is_some(), "no question is open");
    let extra = reader::Extra {
        question,
        ..reader::Extra::default()
    };
    let (lines, caret) = reader::lines(&frame, &extra, WIDTH);
    assert!(lines.iter().all(|line| wrap::cells(line) <= WIDTH));
    let (row, column) = caret.expect("the caret stands on the answer line");
    let titles = [Switch, AddDir, Offer]
        .into_iter()
        .chain([Question::Delete, Question::Remove].map(Panel))
        .map(Asks::title);
    let titles: Vec<_> = titles.collect();
    let start = lines
        .iter()
        .rposition(|line| titles.contains(&line.as_str()))
        .unwrap_or_else(|| panic!("no question among {lines:#?}"));
    (lines[start..].to_vec(), (row - start, column))
}

/// `lines` with the words that say what a trusted directory allows on one line: they break where
/// the product's name lets them.
#[cfg(windows)]
fn unbroken(lines: &[String]) -> Vec<String> {
    let mut joined: Vec<String> = Vec::new();
    for line in lines {
        let rest = (joined.last()).is_some_and(|last| last.contains("'ll be able to read, edit"));
        match joined.last_mut() {
            Some(last) if rest && line != "Security guide" => {
                last.push(' ');
                last.push_str(line);
            }
            _ => joined.push(line.clone()),
        }
    }
    joined
}

/// The lines of a recorded snapshot from the dialog's title down, in Ryuzi's words, and the
/// recorded caret among them, or none when the dialog is closed there.
#[cfg(windows)]
fn recorded(snapshot: &Value, asks: Asks, model: &str) -> Option<(Vec<String>, (usize, usize))> {
    let rows = snapshot["rows"].as_object().unwrap();
    let mut rows: Vec<(usize, &str)> = (rows.iter())
        .map(|(row, text)| (row.parse().unwrap(), text.as_str().unwrap()))
        .collect();
    rows.sort_unstable();
    let start = rows.iter().position(|(_, text)| *text == asks.title())?;
    let lines = rows[start..].iter().map(|(_, text)| {
        text.replace("{home}\\extraA", FOLDER)
            .replace("{home}\\extraB", r"D:\p\extraB")
            .replace("Claude Code", view::PRODUCT)
            .replace("Sonnet 4.6", model)
    });
    let caret = &snapshot["cursor"];
    let caret = |name: &str| caret[name].as_u64().unwrap() as usize;
    Some((
        lines.collect(),
        (caret("row") - rows[start].0, caret("col")),
    ))
}

/// Gives a recorded input, read at `at`, to `shell`: a text is written at once.
#[cfg(windows)]
fn give(shell: &mut Shell, input: &Value, at: Instant) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut take = |more: bool, input: Input| {
        effects.extend(shell.take_console_input(None, more, input, at, WIDTH, HEIGHT));
    };
    if let Some(text) = input["text"].as_str() {
        let count = text.chars().count();
        for (index, c) in text.chars().enumerate() {
            take(index + 1 < count, Input::Key(Key::Char(c)));
        }
    }
    for key in input["keys"].as_array().into_iter().flatten() {
        let key = match key.as_str().unwrap() {
            "Enter" => Key::Enter,
            "Escape" => Key::Esc,
            "Backspace" => Key::Backspace,
            "Space" => Key::Char(' '),
            key => Key::Char(key.parse().unwrap()),
        };
        take(false, Input::Key(key));
    }
    if let Some(raw) = input["raw"].as_str() {
        let pasted =
            (raw.strip_prefix("\x1b[200~")).and_then(|text| text.strip_suffix("\x1b[201~"));
        take(false, Input::Paste(pasted.unwrap().to_owned()));
    }
    effects
}

/// Every launch of the recording that asks: each snapshot of the open dialog, line by line with
/// its caret, at the recorded times after the dialog appeared, and what the answer does.
#[test]
#[cfg(windows)]
fn every_recorded_question_is_read_and_answered_as_the_recording_shows() {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let mut compared = 0;
    for (name, asks, opened, answered) in LAUNCHES {
        let launches = recording["launches"].as_array().unwrap();
        let launch = launches.iter().find(|launch| launch["name"] == name);
        let launch = launch.unwrap_or_else(|| panic!("no launch {name}"));
        let time = |event: &Value| event["atMs"].as_u64().unwrap();
        let inputs = launch["inputs"].as_array().unwrap();
        let first = inputs.iter().position(|input| input["label"] == opened);
        let first = first.unwrap_or_else(|| panic!("no input {opened} in {name}"));
        let start = time(&inputs[first]);
        let mut events: Vec<(u64, bool, &Value)> = (inputs[first + 1..].iter())
            .map(|input| (time(input), true, input))
            .collect();
        let snapshots = launch["snapshots"].as_array().unwrap().iter();
        events.extend(snapshots.map(|snapshot| (time(snapshot), false, snapshot)));
        events.retain(|(at, ..)| *at > start);
        events.sort_by_key(|(at, ..)| *at);

        let shown = Instant::now();
        let mut boot = Boot::default();
        let mut shell = asks.open(&mut boot, shown);
        let model = (shell.screen().iter())
            .find_map(|row| Some(row.split_once("Yes, switch to ")?.1.to_owned()))
            .unwrap_or_default();
        let entries = shell.transcript.len();
        let mut open = true;
        for (at, input, event) in events {
            let label = event["label"].as_str().unwrap();
            if !open {
                break;
            }
            if input {
                let effects = give(&mut shell, event, shown + Duration::from_millis(at - start));
                assert!(effects.is_empty(), "{name} {label}: {effects:?}");
                continue;
            }
            match recorded(event, asks, &model) {
                Some((lines, caret)) => {
                    let (ours, our_caret) = read(&shell);
                    // The caret counts from the end: only the words above it can break elsewhere.
                    let below = |lines: &[String], (row, column)| (lines.len() - row, column);
                    assert_eq!(unbroken(&ours), unbroken(&lines), "{name} {label}");
                    assert_eq!(
                        below(&ours, our_caret),
                        below(&lines, caret),
                        "{name} {label}"
                    );
                    compared += 1;
                }
                None => {
                    assert!(shell.conversation.yes_no().is_none(), "{name} {label}");
                    open = false;
                }
            }
        }
        assert_eq!(!open, answered.is_some(), "{name}");
        let said: Vec<String> = (shell.transcript[entries..].iter())
            .flat_map(|entry| entry.rows(WIDTH))
            .collect();
        let screen = shell.screen();
        let shows = |text: &str| screen.iter().any(|row| row.contains(text));
        let kept = r"Did not add D:\p\extraA as a working directory.";
        match (asks, answered) {
            (Switch, Some(true)) => {
                assert!(!said.is_empty() && !shell.conversation.modal(), "{name}")
            }
            (Switch, Some(false)) => {
                assert!(
                    said.is_empty() && shows("Select model"),
                    "{name}: {screen:#?}"
                );
            }
            (AddDir, Some(true)) => assert!(shows("Yes, for this session"), "{name}"),
            (AddDir, Some(false)) => {
                assert!(
                    said.iter().any(|row| row.contains(kept)),
                    "{name}: {said:?}"
                );
                assert!(!shell.conversation.modal(), "{name}");
            }
            (Panel(Question::Trust), _) => assert!(shows("Add directory…"), "{name}: {screen:#?}"),
            (Panel(Question::Delete), _) => {
                assert!(
                    shows("Bash(echo local-allow)") && shows("Bash(echo second)"),
                    "{name}"
                );
            }
            (Panel(Question::Remove), _) => assert!(shows(FOLDER), "{name}: {screen:#?}"),
            (Offer, _) => assert!(!shell.conversation.modal(), "{name}"),
            (Switch, None) => assert!(shell.conversation.yes_no().is_some(), "{name}"),
            (AddDir, None) => unreachable!(),
        }
    }
    assert!(compared > 50, "{compared} snapshots compared");
}

/// Yes, where the recording does not show it: the offer starts its trial, and the questions of
/// /permissions do what their Yes does.
#[test]
#[cfg(windows)]
fn yes_answers_the_questions_the_recording_declines() {
    let shown = Instant::now();
    let later = shown + Duration::from_secs(1);
    let yes = |shell: &mut Shell| {
        shell.input(Input::Key(Key::Char('y')), later, WIDTH, HEIGHT);
        shell.input(Input::Key(Key::Enter), later, WIDTH, HEIGHT)
    };
    let mut boot = Boot::default();
    let mut shell = Offer.open(&mut boot, shown);
    assert_eq!(yes(&mut shell), [Effect::TryFullscreen]);
    for (question, gone) in [
        (Question::Delete, "Bash(echo local-allow)"),
        (Question::Remove, FOLDER),
    ] {
        let mut boot = Boot::default();
        let mut shell = Panel(question).open(&mut boot, shown);
        yes(&mut shell);
        let screen = shell.screen();
        assert!(shell.conversation.yes_no().is_none(), "{question:?}");
        assert!(!screen.iter().any(|row| row.contains(gone)), "{screen:#?}");
    }
    let mut boot = Boot::default();
    let mut shell = Panel(Question::Trust).open(&mut boot, shown);
    yes(&mut shell);
    assert_eq!(shell.conversation.places().unwrap().working.len(), 2);
}

/// The same recording, trust-early: `y` and Enter that came before the question was on the screen
/// leave its answer line empty and the directory out of the Session; Esc then declines. The other
/// questions take no earlier key either.
#[test]
#[cfg(windows)]
fn no_key_typed_before_the_question_appeared_answers_it() {
    let mut boot = Boot::default();
    let none = (permission::Launch::default(), Vec::new());
    let (mut shell, _, _) =
        panel::panel_shell(&mut boot, Vec::new(), none, panel::extra_files(), None);
    read_aloud(&mut shell);
    shell.enter(r"/add-dir D:\p\extraA");
    shell.key(Key::Char('y'));
    shell.key(Key::Enter);
    let typed = Instant::now();
    let shown = typed + Duration::from_millis(1);
    shell.question_drawn(shown);
    // Keys that wait in the console while the frame is written were read before it too.
    for key in [Key::Char('y'), Key::Enter, Key::Esc] {
        assert!(shell
            .input(Input::Key(key), typed, WIDTH, HEIGHT)
            .is_empty());
    }
    let (lines, _) = read(&shell);
    assert_eq!(
        lines[lines.len() - 4..],
        [
            "y. Yes, add it",
            "n. No, leave it out",
            "Enter y/n:",
            "Enter to confirm · Esc to cancel"
        ]
    );
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);
    let later = shown + Duration::from_secs(1);
    shell.input(Input::Key(Key::Esc), later, WIDTH, HEIGHT);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.conversation.places().unwrap().working.len(), 1);

    for asks in [
        Switch,
        Offer,
        Panel(Question::Delete),
        Panel(Question::Remove),
    ] {
        let shown = Instant::now() + Duration::from_secs(1);
        let mut boot = Boot::default();
        let mut shell = asks.open(&mut boot, shown);
        let early = shown - Duration::from_millis(1);
        for key in [
            Key::Char('y'),
            Key::Enter,
            Key::Char('n'),
            Key::Enter,
            Key::Esc,
        ] {
            assert!(shell
                .input(Input::Key(key), early, WIDTH, HEIGHT)
                .is_empty());
        }
        let (lines, _) = read(&shell);
        assert_eq!(lines[lines.len() - 2], "Enter y/n:", "{asks:?}");
    }
}

/// The same recording, switch-window, trust-window and offer-window: how long after its first
/// frame each question refuses keys, which Enter then says. The questions of /permissions are not
/// timed in it; the source gives them the switch's time.
#[test]
#[cfg(windows)]
fn each_question_refuses_keys_for_its_own_time() {
    for (asks, window) in [
        (Switch, WINDOW),
        (AddDir, TRUST_WINDOW),
        (Panel(Question::Trust), TRUST_WINDOW),
        (Panel(Question::Delete), WINDOW),
        (Panel(Question::Remove), WINDOW),
        (Offer, Duration::ZERO),
    ] {
        let millisecond = Duration::from_millis(1);
        for (after, taken) in [
            (window.checked_sub(millisecond), false),
            (Some(window), true),
        ] {
            let Some(after) = after else { continue };
            let shown = Instant::now();
            let mut boot = Boot::default();
            let mut shell = asks.open(&mut boot, shown);
            shell.input(Input::Key(Key::Char('n')), shown + after, WIDTH, HEIGHT);
            let (lines, _) = read(&shell);
            let answer = if taken { "Enter y/n: n" } else { "Enter y/n:" };
            assert_eq!(lines[lines.len() - 2], answer, "{asks:?} {after:?}");
            let later = shown + Duration::from_secs(1);
            shell.input(Input::Key(Key::Enter), later, WIDTH, HEIGHT);
            assert_eq!(
                shell.conversation.yes_no().is_none(),
                taken,
                "{asks:?} {after:?}"
            );
        }
    }
}

/// An interrupt closes a question as it closes the decorated dialog, also before it was drawn, and
/// the hint of a first one stands in the place of the dialog's own.
#[test]
#[cfg(windows)]
fn an_interrupt_still_closes_a_question() {
    let shown = Instant::now() + Duration::from_secs(1);
    let mut boot = Boot::default();
    let mut shell = AddDir.open(&mut boot, shown);
    shell.key(Key::CtrlC);
    assert!(!shell.conversation.modal());

    let mut boot = Boot::default();
    let mut shell = Panel(Question::Remove).open(&mut boot, shown);
    shell.key(Key::CtrlC);
    let (lines, _) = read(&shell);
    assert_eq!(
        lines[lines.len() - 2..],
        ["Enter y/n:", "Press Ctrl-C again to cancel"]
    );
    shell.key(Key::CtrlC);
    assert!(shell.conversation.yes_no().is_none());
}

/// The question refuses early keys itself, and a typed answer names its option: a key that went
/// past the question holds it back no longer than that.
#[test]
#[cfg(windows)]
fn a_typed_answer_counts_in_one_go_with_a_key_that_went_past() {
    let shown = Instant::now();
    let mut boot = Boot::default();
    let mut shell = Switch.open(&mut boot, shown);
    shell.conversation.key_went_past(shown);
    for (ms, key) in [(400, Key::Char('y')), (600, Key::Enter)] {
        let at = shown + Duration::from_millis(ms);
        shell.input(Input::Key(key), at, WIDTH, HEIGHT);
    }
    assert!(!shell.conversation.modal());
}

/// A question that opens after another one starts with an empty answer line and its own time.
#[test]
#[cfg(windows)]
fn a_new_question_starts_with_an_empty_answer() {
    let shown = Instant::now();
    let at = |ms| shown + Duration::from_millis(ms);
    let mut boot = Boot::default();
    let mut shell = Panel(Question::Remove).open(&mut boot, shown);
    for key in [Key::Char('x'), Key::Esc, Key::Enter] {
        shell.input(Input::Key(key), at(1_000), WIDTH, HEIGHT);
    }
    assert!(shell.conversation.yes_no().is_some());
    let (lines, _) = read(&shell);
    assert_eq!(lines[lines.len() - 2], "Enter y/n:");
    // It is not on the screen yet.
    shell.input(Input::Key(Key::Char('y')), at(1_001), WIDTH, HEIGHT);
    shell.question_drawn(at(1_002));
    shell.input(Input::Key(Key::Char('n')), at(1_100), WIDTH, HEIGHT);
    let (lines, _) = read(&shell);
    assert_eq!(lines[lines.len() - 2], "Enter y/n:");
}

/// What was typed for a question that an interrupt closed answers no other one, also when that one
/// opens before a frame shows either gone.
#[test]
#[cfg(windows)]
fn what_was_typed_for_a_closed_question_answers_no_other() {
    let shown = Instant::now();
    let later = shown + Duration::from_secs(1);
    let mut boot = Boot::default();
    let mut shell = AddDir.open(&mut boot, shown);
    for key in [Key::Char('y'), Key::CtrlC] {
        shell.input(Input::Key(key), later, WIDTH, HEIGHT);
    }
    assert!(!shell.conversation.modal());
    let other = r"D:\p\extraB";
    let line = format!("/add-dir {other}");
    (shell.conversation).add_directory(other, line, &mut shell.transcript);
    assert!(shell.conversation.yes_no().is_some());
    shell.input(Input::Key(Key::Enter), later, WIDTH, HEIGHT);
    assert!(shell.conversation.yes_no().is_some(), "{other} is trusted");
}

/// The review page of a question, whose dialog names no time of its own either, takes no key read
/// before its first frame and refuses keys for the same time after it (chunk-7efwbsvy.js `jde`,
/// chunk-5evxgd5d.js `Ts`).
#[test]
#[cfg(windows)]
fn the_review_page_refuses_keys_for_that_time_too() {
    let millisecond = Duration::from_millis(1);
    for (after, taken) in [(WINDOW - millisecond, false), (WINDOW, true)] {
        let mut boot = Boot::default();
        let mut shell = three_question_shell(&mut boot);
        read_aloud(&mut shell);
        let shown = Instant::now() + Duration::from_secs(1);
        let answer_line = |shell: &Shell| {
            let (lines, (row, _)) = shell.conversation.reader_question().unwrap();
            lines[row].clone()
        };
        for _ in 0..3 {
            shell.conversation.drawn_at(1, shown - 2 * WINDOW);
            answer_line(&shell);
            for key in [Key::Char('1'), Key::Enter] {
                shell.input(Input::Key(key), shown, WIDTH, HEIGHT);
            }
        }
        shell.conversation.drawn_at(2, shown);
        for key in [Key::Char('y'), Key::Enter, Key::Esc] {
            shell.input(Input::Key(key), shown - millisecond, WIDTH, HEIGHT);
        }
        assert_eq!(answer_line(&shell), "Enter y/n:", "{after:?}");
        shell.input(Input::Key(Key::Char('y')), shown + after, WIDTH, HEIGHT);
        let answer = if taken { "Enter y/n: y" } else { "Enter y/n:" };
        assert_eq!(answer_line(&shell), answer, "{after:?}");
        let later = shown + Duration::from_secs(1);
        shell.input(Input::Key(Key::Enter), later, WIDTH, HEIGHT);
        assert_eq!(!shell.conversation.modal(), taken, "{after:?}");
    }
}

/// What the recording shows as a numbered list stays one: the choices after the trust question.
#[test]
#[cfg(windows)]
fn a_numbered_list_stays_one() {
    let mut boot = Boot::default();
    let mut shell = choosing(&mut boot);
    read_aloud(&mut shell);
    assert!(shell.conversation.yes_no().is_none());
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    let (lines, _) = reader::lines(&frame, &reader::Extra::default(), WIDTH);
    let answer = "Select with numbers [1-3]. Then Enter to submit or Escape to cancel:";
    assert!(lines.contains(&answer.to_owned()), "{lines:#?}");
}

/// Ryuzi's own transfer consent, which the rows of the model switch draw too, stays a numbered
/// prompt.
#[test]
fn the_transfer_consent_stays_a_numbered_prompt() {
    let mut chat = chat(&[anthropic().shared(), openai().shared()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.prompt("Hello");
    shell.enter("/model openai::openai-default");
    read_aloud(&mut shell);
    assert!(shell.conversation.yes_no().is_none());
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    let (lines, _) = reader::lines(&frame, &reader::Extra::default(), WIDTH);
    assert!(lines.iter().any(|line| line.ends_with("Switch model?")));
    let answer = "Select with numbers [1-2]. Then Enter to submit or Escape to cancel:";
    assert!(lines.contains(&answer.to_owned()), "{lines:#?}");
}
