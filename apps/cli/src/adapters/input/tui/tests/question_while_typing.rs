//! A question that comes while the draft is being edited, replayed from
//! fixtures/authorization/question-while-typing-120x40.json on a clock of its own: the inputs and
//! the question come at the recorded times.
use super::authorization::rows;
use super::*;
use serde_json::{json, Value};

const PATH: &str = r"D:\p\ws\race.txt";

struct Replay<'a> {
    shell: Shell<'a>,
    record: ToolRecord,
    /// The Enter that sends PROMPT_RACE. It is so far ahead that no hold ends on the test's own
    /// clock.
    sent: Instant,
}

fn cases() -> Vec<Value> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/question-while-typing-120x40.json"
    ))
    .unwrap();
    fixture["cases"].as_array().unwrap().clone()
}

fn case(name: &str) -> Value {
    let named = cases().into_iter().find(|case| case["name"] == name);
    named.unwrap_or_else(|| panic!("no case {name}"))
}

/// The replies of the recording's Provider to `case`, for the calls Ryuzi has.
fn turns(case: &Value) -> Vec<Vec<Content>> {
    let write = |id, name| vec![write_call(id, &PATH.replace("race", name), "RACE_FILE\n")];
    let call = match case["reply"].as_str().unwrap() {
        "Write" => write("w1", "race"),
        "Bash" => vec![bash_call("b1", "node race.js", "Run the script")],
        "AskUserQuestion" => {
            let options = ["Red", "Blue"]
                .map(|label| json!({"label": label, "description": format!("{label} option")}));
            let question = json!({"question": "Which color?", "header": "Color",
                "multiSelect": false, "options": options});
            let input = json!({ "questions": [question] });
            vec![tool_call("a1", "AskUserQuestion", input)]
        }
        "ExitPlanMode" => {
            let plan = json!({"plan": "# Plan\n\n1. Write race.txt."});
            vec![tool_call("p1", "ExitPlanMode", plan)]
        }
        _ => {
            let second = write("w2", "second");
            return vec![write("w1", "race"), second, text("RACE_DONE")];
        }
    };
    vec![call, text("RACE_DONE"), text("RACE_EXTRA")]
}

impl<'a> Replay<'a> {
    /// The shell of `case` once it sent PROMPT_RACE as the recording did.
    fn new(boot: &'a mut Boot, case: &Value) -> Self {
        let provider = anthropic().turns(turns(case)).shared();
        let places = Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: None,
        };
        let mut policy = Policy::default();
        if case["permissionMode"] == "plan" {
            policy.mode = Mode::Plan;
        }
        let (mut shell, record) =
            tool_shell_with(boot, provider, policy, None, places, Vec::new(), true);
        let settings = &case["settings"];
        if settings["editorMode"] == "vim" {
            shell.composer.set_vim(&serde_json::Map::new());
        }
        shell.composer.classic = settings["tui"] == "default";
        shell.conversation.preferences.focus = settings["viewMode"] == "focus";
        let sent = Instant::now() + Duration::from_secs(3600);
        let mut replay = Self {
            shell,
            record,
            sent,
        };
        let before = Duration::from_millis(if case["name"] == "sent-fast" {
            50
        } else {
            1800
        });
        for c in "PROMPT_RACE".chars() {
            replay.input(Input::Key(Key::Char(c)), sent - before);
        }
        replay.input(Input::Key(Key::Enter), sent);
        replay
    }

    fn input(&mut self, input: Input, at: Instant) {
        self.shell.input(input, at, WIDTH, HEIGHT);
        // The key's time ended the notice of the launch.
        let notice = Some("◐ medium · /effort".to_owned());
        self.shell.composer.post_effort(notice);
    }

    fn at(&self, ms: u64) -> Instant {
        self.sent + Duration::from_millis(ms)
    }

    /// The recorded inputs from `from` to `to`, in milliseconds.
    fn inputs(&mut self, case: &Value, from: u64, to: u64) {
        for input in case["inputs"].as_array().unwrap() {
            let ms = input["atMs"].as_u64().unwrap();
            // The Enter at zero sent the prompt.
            if ms == 0 || ms < from || ms > to {
                continue;
            }
            let at = self.at(ms);
            if let Some(words) = input["paste"].as_str() {
                self.input(Input::Paste(words.into()), at);
            }
            for c in input["text"].as_str().unwrap_or_default().chars() {
                self.input(Input::Key(Key::Char(c)), at);
            }
            let key = match input["key"].as_str() {
                None => continue,
                Some("Enter") => Key::Enter,
                Some("Escape") => Key::Esc,
                Some("Backspace") => Key::Backspace,
                Some("Left") => Key::Left,
                Some("Up") => Key::Up,
                Some("Shift+Enter") => Key::Newline,
                Some("Shift+Tab") => Key::BackTab,
                Some("Ctrl+C") => Key::CtrlC,
                Some("Ctrl+R") => Key::CtrlR,
                Some(key) if key.len() == 1 => Key::Char(key.chars().next().unwrap()),
                Some(key) => panic!("{key}"),
            };
            self.input(Input::Key(key), at);
        }
    }

    /// Takes the Turn's events at `ms` until `done` holds.
    #[track_caller]
    fn until(&mut self, ms: u64, done: impl Fn(&Shell) -> bool) {
        let (now, hangs) = (self.at(ms), Instant::now() + HANGS);
        while !done(&self.shell) {
            assert!(Instant::now() < hangs, "{:#?}", self.shell.screen());
            self.shell.tick(now);
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn waits(&self, ms: u64) -> bool {
        self.shell.conversation.question_waits(self.at(ms))
    }

    /// Goes through `case` until its question shows, checking its screens. A question that waits
    /// is still waiting 250 ms before the recorded frame, which came up to 215 ms after the hold, and
    /// shows at its time.
    #[track_caller]
    fn run(&mut self, case: &Value) {
        let name = case["name"].as_str().unwrap();
        let question = case["questionAtMs"].as_u64();
        let waiting = case["waitingAtMs"].as_u64();
        let comes = waiting.or(question).unwrap();
        self.inputs(case, 0, comes);
        let now = self.at(comes);
        self.until(comes, |s| {
            s.conversation.modal() || s.conversation.question_waits(now)
        });
        assert_eq!(self.waits(comes), waiting.is_some(), "{name}: waits");
        assert_eq!(self.shell.conversation.modal(), waiting.is_none(), "{name}");
        self.check(case, "waiting");
        let end = question.unwrap_or(u64::MAX);
        let pressed = |input: &Value| (comes + 1..=end).contains(&input["atMs"].as_u64().unwrap());
        let pressed = case["inputs"].as_array().unwrap().iter().any(pressed);
        if waiting.is_some() && pressed {
            self.inputs(case, comes + 1, end);
            if !self.waits(comes) {
                // An interrupt: the Turn ends.
                self.until(comes, |s| !s.conversation.busy());
            }
            self.check(case, "pressed");
        }
        if let (Some(question), true) = (question, waiting.is_some()) {
            self.shell.tick(self.at(question - 250));
            assert!(self.waits(question - 250), "{name}: too early");
            self.shell.tick(self.at(question));
            assert!(self.shell.conversation.modal(), "{name}: too late");
        }
        if name == "typed-at-question" {
            // The question has the keys, and the draft is as it was.
            self.shell.conversation.drawn();
            self.inputs(case, end + 1, u64::MAX);
            self.check(case, "pressed");
            assert_eq!(self.drafted(), "abc", "{name}");
        }
        self.check(case, "question");
    }

    #[track_caller]
    fn check(&self, case: &Value, step: &str) {
        let mut screen = case["screens"][step]["rows"].clone();
        let others = match (case["name"].as_str(), step) {
            // The list has Ryuzi's own commands and column: it ends on the notice's row.
            (Some("menu"), "waiting") => {
                let shown = self.shell.screen();
                assert!(shown[33].starts_with("    /") && shown[34].is_empty());
                29..=33
            }
            // A refused plan's rows have a test of their own.
            (Some("escape-plan"), "pressed") => 7..=12,
            _ => 0..=0,
        };
        if let Some(rows) = screen.as_object_mut() {
            others.for_each(|row| drop(rows.remove(&row.to_string())));
            // The recorded frame may show the call's dot while it is off.
            let shown = self.shell.screen();
            rows.retain(|index, row| {
                let off = row == "  Running the script";
                if off {
                    assert_blinking(
                        &shown[index.parse::<usize>().unwrap()],
                        "Running the script",
                    );
                }
                !off
            });
        }
        // The classic renderer and the screen-reader mode have tests of their own.
        if screen.is_object() && !self.shell.composer.classic && !case["args"].is_array() {
            rows(&self.shell, &screen);
        }
    }

    fn drafted(&self) -> String {
        self.shell.composer.draft().text()
    }
}

/// Every case of the recording: when a question that comes shows, and what stands above the
/// composer until then.
#[test]
fn a_question_waits_until_the_draft_is_left_alone() {
    for case in cases() {
        let mut boot = Boot::default();
        let mut replay = Replay::new(&mut boot, &case);
        replay.run(&case);
    }
}

/// Escape and Ctrl+C go to the Turn: the call is refused, the draft stays, and no question comes.
#[test]
fn an_interrupt_ends_the_wait_and_the_turn() {
    for name in ["escape-draft", "ctrl-c-draft", "escape-ask", "escape-plan"] {
        let case = case(name);
        let mut boot = Boot::default();
        let mut replay = Replay::new(&mut boot, &case);
        replay.run(&case);
        replay.shell.tick(replay.at(20_000));
        assert!(!replay.shell.conversation.modal(), "{name}");
        // The refusal's rows alone say it.
        let interrupted = |row: &String| row.contains("Interrupted");
        assert!(!replay.shell.screen().iter().any(interrupted), "{name}");
        assert_eq!(replay.drafted(), "abc", "{name}");
        assert_eq!(replay.record.file(PATH), None, "{name}");
        assert_eq!(replay.record.provider.requests().len(), 1, "{name}");
    }
}

/// The notification of a question counts its 6 s from the question and not from the row before it.
#[test]
fn a_question_that_waits_is_not_notified_of() {
    let case = case("notify");
    let mut boot = Boot::default();
    let mut replay = Replay::new(&mut boot, &case);
    let ms = |name: &str| case[name].as_u64().unwrap();
    let (waiting, question) = (ms("waitingAtMs"), ms("questionAtMs"));
    replay.inputs(&case, 0, waiting);
    let now = replay.at(waiting);
    replay.until(waiting, |s| s.conversation.question_waits(now));
    assert!(replay.shell.conversation.asking());
    assert!(!replay.shell.conversation.asks_in_view(now));
    let now = replay.at(question);
    replay.shell.tick(now);
    assert!(replay.shell.conversation.asks_in_view(now));
    assert!((5900..6100).contains(&(ms("notifiedAtMs") - question)));
}

/// Neither a digit nor Enter answers the question that waits: the digit is text, and the prompt is
/// queued.
#[test]
fn no_key_answers_a_question_that_waits() {
    for (name, draft) in [("digit", "abc1"), ("enter", "")] {
        let case = case(name);
        let mut boot = Boot::default();
        let mut replay = Replay::new(&mut boot, &case);
        replay.run(&case);
        assert_eq!(replay.drafted(), draft, "{name}");
        assert_eq!(replay.record.file(PATH), None, "{name}");
        assert_eq!(replay.record.provider.requests().len(), 1, "{name}");
        assert_eq!(replay.shell.has_prompts(), name == "enter", "{name}");
    }
}

/// The mode that Shift+Tab turns on allows the write that waits, with no question.
#[test]
fn a_mode_that_allows_the_call_leaves_nothing_to_ask() {
    let case = case("shift-tab");
    let mut boot = Boot::default();
    let mut replay = Replay::new(&mut boot, &case);
    replay.run(&case);
    replay.until(20_000, |s| {
        assert!(!s.conversation.modal());
        !s.conversation.busy()
    });
    let mut settled = case["screens"]["settled"]["rows"].clone();
    // The completion row's word, seconds and time are its own.
    settled.as_object_mut().unwrap().remove("14");
    rows(&replay.shell, &settled);
    assert_eq!(replay.record.file(PATH).as_deref(), Some("RACE_FILE\n"));
}

/// The question after an answered one does not wait for the draft from before it.
#[test]
fn the_next_question_shows_at_once() {
    let case = case("two");
    let mut boot = Boot::default();
    let mut replay = Replay::new(&mut boot, &case);
    replay.run(&case);
    replay.shell.screen();
    replay.shell.conversation.drawn_at(1, replay.at(4500));
    replay.inputs(&case, 5000, 5010);
    let second = " Do you want to create second.txt?";
    replay.until(5010, |s| s.screen().iter().any(|row| row == second));
}

/// The classic renderer and the screen-reader mode, whose rows stand in other places.
#[test]
fn the_waiting_row_of_the_other_renderers() {
    let expected = |case: &Value, from: u64| {
        let rows = &case["screens"]["waiting"]["rows"];
        let rows = (from..from + 5).map(|row| rows[row.to_string()].as_str().unwrap_or_default());
        rows.map(str::to_owned).collect::<Vec<_>>()
    };
    let classic = case("classic");
    let mut boot = Boot::default();
    let mut replay = Replay::new(&mut boot, &classic);
    // The recorded frame came before the call's row, and its rules are left out of the fixture.
    replay.inputs(&classic, 0, 3000);
    let now = replay.at(3000);
    replay.until(3000, |s| s.conversation.question_waits(now));
    let frame = replay.shell.frame(None, WIDTH, HEIGHT).1;
    let shown = view::classic_frame(WIDTH, HEIGHT, &frame);
    let row = expected(&classic, 8)[0].clone();
    let at = shown.iter().position(|shown| *shown == row).unwrap();
    assert_eq!(&shown[at - 2..at], ["", ""], "{shown:#?}");
    assert_eq!(shown[at + 1], "─".repeat(WIDTH));
    assert!(shown[at + 2].starts_with("❯\u{a0}abc"));

    let extra = reader::Extra {
        draft: ("abc".into(), "abc".into()),
        ..Default::default()
    };
    let shown = reader::lines(&frame, &extra, WIDTH).0;
    let want = expected(&case("reader"), 5);
    // The notice's line, which stands under these in Ryuzi, came later in the recording.
    let from = shown.len() - 4;
    assert_eq!(shown[from..from + 2], want[..2], "{shown:#?}");
    assert_eq!(shown.last(), Some(&want[2]));
}
