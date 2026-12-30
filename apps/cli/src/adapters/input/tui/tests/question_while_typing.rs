//! A question that comes while the draft is being edited, replayed from
//! fixtures/authorization/question-while-typing-120x40.json on a clock of its own: the inputs and
//! the question come at the recorded times.
use super::*;
use serde_json::{json, Value};

const PATH: &str = if cfg!(windows) {
    r"D:\p\ws\race.txt"
} else {
    "/p/ws/race.txt"
};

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
            working: vec![Path::new(PATH).parent().unwrap().to_owned()],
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
        let name = case["name"].as_str().unwrap();
        let fast = name == "sent-fast" || name.starts_with("release-empty");
        let before = Duration::from_millis(if fast { 50 } else { 1800 });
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
            let early = self.at(question - 250);
            self.shell.tick(early);
            assert!(self.waits(question - 250), "{name}: too early");
            // The shell wakes when the wait ends, before the recorded frame.
            let opens = self.shell.conversation.typing.deadline(early).unwrap();
            assert!(opens <= self.at(question), "{name}: too late");
            self.shell.tick(opens);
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

/// A key that comes right after the question shows was typed for the draft, and approves nothing.
/// No needs no pause.
#[test]
fn an_answer_right_after_the_question_shows_approves_nothing() {
    let answered = cases()
        .into_iter()
        .filter(|case| case.get("answer").is_some());
    let mut count = 0;
    for case in answered {
        count += 1;
        let name = case["name"].as_str().unwrap();
        let mut boot = Boot::default();
        let mut replay = Replay::new(&mut boot, &case);
        replay.run(&case);
        let shown = case["questionAtMs"].as_u64().unwrap();
        replay.shell.conversation.drawn_at(1, replay.at(shown));
        replay.inputs(&case, shown + 1, u64::MAX);
        let modal = replay.shell.conversation.modal();
        assert_eq!(modal, case["answer"].is_null(), "{name}");
        let drafted = if name.contains("empty") { "" } else { "abc" };
        assert_eq!(replay.drafted(), drafted, "{name}");
        if !modal {
            replay.until(20_000, |s| !s.conversation.busy());
            let written = (case["answer"] == "approved").then_some("RACE_FILE\n");
            assert_eq!(replay.record.file(PATH).as_deref(), written, "{name}");
        }
    }
    assert_eq!(count, 9);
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

/// A frame that takes long to draw takes nothing from the time that its question takes no answer:
/// nobody saw it before it was written.
#[test]
fn a_slow_first_frame_leaves_the_time_before_an_answer_whole() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("c1", "mkdir marker", "Create a folder")],
        vec![],
    ];
    let (mut shell, _) =
        subagent_recordings::agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
    shell.enter("Go on.");
    shell.take_until(|s| s.conversation.modal());
    shell
        .publish_prompt(|_| {
            thread::sleep(super::super::yes_no::WINDOW * 2);
            Ok(Some(1))
        })
        .unwrap();
    shell.input(Input::Key(Key::Enter), Instant::now(), WIDTH, HEIGHT);
    assert!(shell.conversation.modal());
}

/// A shell with a sub-agent at work, and a person whose clock is an hour ahead of the test's, so
/// that no wait ends on that one.
struct Delegating<'a> {
    shell: Shell<'a>,
    record: ToolRecord,
    /// What is sent is what the sub-agent's Model says next.
    agent: std::sync::mpsc::Sender<Vec<Content>>,
    /// And what answers the prompt [`Delegating::go_on`] sends.
    turn: std::sync::mpsc::Sender<Vec<Content>>,
    start: Instant,
}

impl<'a> Delegating<'a> {
    /// The sub-agent runs in the background or holds the Turn.
    fn new(boot: &'a mut Boot, background: bool) -> Self {
        let input = json!({"description": "BG task", "prompt": "BG_PROMPT",
            "run_in_background": background});
        let mut turns = vec![vec![tool_call("agent", "Agent", input)], vec![]];
        if background {
            turns.push(text("Launched."));
        }
        turns.push(vec![]);
        let mut provider = anthropic().turns(turns);
        let agent = provider.hold_prompt("BG_PROMPT");
        let turn = provider.hold_prompt("Go on.");
        let (mut shell, record) = match background {
            true => subagent_recordings::background_shell(boot, provider),
            false => subagent_recordings::agent_shell(boot, provider, Policy::default()),
        };
        shell.enter("Launch it.");
        let asked = if background { 3 } else { 2 };
        shell.wait(|s| {
            s.conversation.busy() != background && record.provider.requests().len() == asked
        });
        let start = Instant::now() + Duration::from_secs(3600);
        Self {
            shell,
            record,
            agent,
            turn,
            start,
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    fn key(&mut self, ms: u64, key: Key) {
        let at = self.at(ms);
        self.shell.input(Input::Key(key), at, WIDTH, HEIGHT);
    }

    #[track_caller]
    fn until(&mut self, ms: u64, done: impl Fn(&Shell) -> bool) {
        let (now, hangs) = (self.at(ms), Instant::now() + HANGS);
        while !done(&self.shell) {
            assert!(Instant::now() < hangs, "{:#?}", self.shell.screen());
            self.shell.tick(now);
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Sends a prompt at zero, whose Turn the test answers.
    fn go_on(&mut self) {
        for c in "Go on.".chars() {
            self.key(0, Key::Char(c));
        }
        self.key(0, Key::Enter);
        self.until(0, |s| s.conversation.busy());
    }

    /// The sub-agent asks to make a folder while the draft is being edited.
    #[track_caller]
    fn asks(&mut self, ms: u64) {
        let call = bash_call("c1", "mkdir marker", "Create a marker directory");
        self.agent.send(vec![call]).unwrap();
        self.until(ms, |s| s.conversation.waiting_questions() != (false, false));
        assert!(!self.shell.conversation.modal());
    }

    /// The question that waited stands on the screen from `ms` on.
    #[track_caller]
    fn shows(&mut self, ms: u64, rows: &[&str]) {
        let now = self.at(ms);
        self.shell.tick(now);
        let screen = self.shell.screen();
        for row in rows {
            assert!(screen.iter().any(|s| s.contains(row)), "{row}: {screen:#?}");
        }
        self.shell.conversation.drawn_at(1, now);
    }

    fn ran(&self, command: &str) -> bool {
        self.record.ran().iter().any(|ran| ran.contains(command))
    }

    fn drafted(&self) -> String {
        self.shell.composer.draft().text()
    }
}

const AGENTS: &str = "from the general-purpose agent";

/// The questions of the Turn and of a sub-agent wait side by side: Escape refuses the Turn's
/// alone, and the sub-agent's is still its own when it shows.
#[test]
fn an_interrupt_leaves_the_question_of_a_sub_agent() {
    for stopped in [false, true] {
        let mut boot = Boot::default();
        let mut two = Delegating::new(&mut boot, true);
        two.go_on();
        two.key(100, Key::Char('x'));
        two.asks(100);
        let second = bash_call("b1", "mkdir second", "Create another directory");
        two.turn.send(vec![second]).unwrap();
        two.until(100, |s| s.conversation.waiting_questions() == (true, true));
        two.key(200, Key::Esc);
        two.until(200, |s| !s.conversation.busy());
        assert_eq!(two.shell.conversation.waiting_questions(), (true, false));
        assert_eq!(two.drafted(), "x");
        two.shows(1700, &["mkdir marker", AGENTS]);
        if stopped {
            // Nobody waits for the answer any more: the question closes.
            two.shell
                .conversation
                .stop_agents_by_chord(&mut Entries::default());
            two.until(1700, |s| !s.conversation.modal());
        } else {
            two.key(4000, Key::Char('1'));
            assert!(!two.shell.conversation.modal());
            let ran = two.record.ran.clone();
            two.until(4000, |_| !ran.lock().unwrap().is_empty());
        }
        assert_eq!(two.ran("marker"), !stopped);
        assert!(!two.ran("second"));
    }
}

/// Of two questions that stand in line the sub-agent's shows first, and each answer goes to the
/// one on the screen.
#[test]
fn each_of_two_waiting_questions_gets_its_own_answer() {
    let mut boot = Boot::default();
    let mut two = Delegating::new(&mut boot, true);
    two.go_on();
    two.key(100, Key::Char('x'));
    two.asks(100);
    let second = bash_call("b1", "mkdir second", "Create another directory");
    two.turn.send(vec![second]).unwrap();
    two.until(100, |s| s.conversation.waiting_questions() == (true, true));
    two.shows(1700, &["mkdir marker", AGENTS]);
    two.key(4000, Key::Char('1'));
    two.shows(4000, &["mkdir second"]);
    let screen = two.shell.screen();
    assert!(
        !screen.iter().any(|row| row.contains(AGENTS)),
        "{screen:#?}"
    );
    two.key(8000, Key::Esc);
    two.until(8000, |s| !s.conversation.busy());
    let ran = two.record.ran.clone();
    two.until(8000, |_| !ran.lock().unwrap().is_empty());
    assert!(two.ran("marker") && !two.ran("second"));
}

/// While only a sub-agent's question waits, Escape does what it does at any other time: it stops
/// the Turn, as Ctrl+C does, or is the composer's. The question stays, and shows once the draft is left alone.
#[test]
fn escape_does_not_answer_the_waiting_question_of_a_sub_agent() {
    for (running, key) in [(false, Key::Esc), (true, Key::Esc), (true, Key::CtrlC)] {
        let mut boot = Boot::default();
        let mut one = Delegating::new(&mut boot, true);
        if running {
            one.go_on();
        }
        one.key(100, Key::Char('x'));
        one.asks(100);
        one.key(200, key);
        one.until(200, |s| !s.conversation.busy());
        assert_eq!(one.drafted(), "x");
        assert_eq!(one.shell.conversation.agent_count(), 1);
        assert_eq!(one.shell.conversation.waiting_questions(), (true, false));
        one.shows(1700, &["mkdir marker", AGENTS]);
        assert!(!one.ran("marker"));
    }
}

/// A sub-agent that is stopped while its question waits takes it along: no question shows.
#[test]
fn a_stopped_sub_agent_takes_its_waiting_question_along() {
    let mut boot = Boot::default();
    let mut one = Delegating::new(&mut boot, true);
    one.key(100, Key::Char('x'));
    one.asks(100);
    // With text in the draft Ctrl+C would clear that first.
    one.key(150, Key::Backspace);
    one.key(200, Key::CtrlC);
    assert_eq!(one.shell.conversation.agent_count(), 0);
    one.until(200, |s| {
        s.conversation.waiting_questions() == (false, false)
    });
    let now = one.at(1700);
    one.shell.tick(now);
    assert!(!one.shell.conversation.modal());
    assert!(!one.ran("marker"));
}

/// Ctrl+C clears the draft that the question waits for and leaves the question; the next press, or
/// the first in the sub-agent's view, stops the sub-agent and takes the question along
/// (fixtures/background/draft-interrupt-120x40.json, agent-one-late and viewed-one-late).
#[test]
fn ctrl_c_on_the_draft_leaves_the_waiting_question_until_the_agent_stops() {
    for viewed in [false, true] {
        let mut boot = Boot::default();
        let mut one = Delegating::new(&mut boot, true);
        if viewed {
            for key in [Key::Down, Key::Down, Key::Enter] {
                one.key(50, key);
            }
            assert!(one.shell.conversation.viewed_agent().is_some());
        }
        one.key(100, Key::Char('x'));
        one.asks(100);
        one.key(200, Key::CtrlC);
        if !viewed {
            assert_eq!(one.shell.conversation.agent_count(), 1);
            assert_eq!(one.shell.conversation.waiting_questions(), (true, false));
            one.key(1100, Key::CtrlC);
        }
        assert_eq!(one.drafted(), if viewed { "x" } else { "" });
        assert_eq!(one.shell.conversation.agent_count(), 0);
        one.until(1100, |s| {
            s.conversation.waiting_questions() == (false, false)
        });
        let now = one.at(2700);
        one.shell.tick(now);
        assert!(!one.shell.conversation.modal());
        assert!(!one.ran("marker"));
    }
}

/// A new Session and a handoff that failed leave the sub-agent at work: its question still shows
/// and takes its answer.
#[test]
fn a_waiting_question_shows_as_long_as_its_sub_agent_works() {
    for cleared in [true, false] {
        let mut boot = Boot::default();
        let mut one = Delegating::new(&mut boot, true);
        one.key(100, Key::Char('x'));
        one.asks(100);
        if cleared {
            one.shell.conversation.reset_session();
        } else {
            one.shell.conversation.service = |_, _| Err("REFUSED".into());
            let (line, folder) = ("/background".to_owned(), Path::new("ws"));
            let told = (one.shell.conversation).background(
                line,
                "",
                &[],
                "session",
                folder,
                &mut Entries::default(),
            );
            assert!(told.is_none() && one.shell.conversation.modal());
            let (now, hangs) = (one.at(200), Instant::now() + HANGS);
            while one.shell.conversation.modal() {
                assert!(Instant::now() < hangs);
                assert!(one.shell.departed(now).is_none());
            }
        }
        let now = one.at(200);
        one.shell.tick(now);
        assert!(one.shell.conversation.question_waits(now), "{cleared}");
        one.shows(1700, &["mkdir marker", AGENTS]);
        one.key(4000, Key::Char('1'));
        let ran = one.record.ran.clone();
        one.until(4000, |_| !ran.lock().unwrap().is_empty());
        assert!(one.ran("marker"), "{cleared}");
    }
}

/// The mode that Shift+Tab turns on is asked again about the call of a sub-agent whose question
/// waited, and allows what it allows with no question.
#[test]
fn a_mode_that_allows_a_sub_agents_call_leaves_nothing_to_ask() {
    let mut boot = Boot::default();
    let mut one = Delegating::new(&mut boot, true);
    one.key(100, Key::Char('x'));
    let write = write_call("c1", "race.txt", "RACE_FILE\n");
    one.agent.send(vec![write]).unwrap();
    one.until(100, |s| s.conversation.waiting_questions() == (true, false));
    one.key(200, Key::BackTab);
    let record = one.record.files.clone();
    let path = read_places().resolve(Path::new("race.txt"));
    one.until(1700, |s| {
        assert!(!s.conversation.modal());
        file(&record, &path).is_some()
    });
}

/// The question of a sub-agent that the Turn waits for: the title rests while it waits, and an
/// Escape that stops the Turn stops the sub-agent and takes the question along.
#[test]
fn the_waiting_question_of_the_turns_own_sub_agent_ends_with_the_turn() {
    for stopped in [false, true] {
        let mut boot = Boot::default();
        let mut one = Delegating::new(&mut boot, false);
        assert!(!one.shell.conversation.asking());
        one.key(100, Key::Char('x'));
        one.asks(100);
        assert!(one.shell.conversation.asking());
        let now = one.at(100);
        assert!(!one.shell.conversation.asks_in_view(now));
        if !stopped {
            one.shows(1700, &["mkdir marker", AGENTS]);
            continue;
        }
        one.key(200, Key::Esc);
        one.until(200, |s| {
            !s.conversation.busy() && s.conversation.waiting_questions() == (false, false)
        });
        let now = one.at(1700);
        one.shell.tick(now);
        assert!(!one.shell.conversation.modal());
        assert_eq!(one.drafted(), "x");
        assert!(!one.ran("marker"));
    }
}

/// The row stands on the row above the composer's upper rule on a screen of any size that has room
/// for it, cut at a narrow one's edge, and never in the place of the draft.
#[test]
fn the_waiting_row_leaves_the_draft_its_place_on_a_small_screen() {
    let case = case("edit-200");
    let mut boot = Boot::default();
    let mut replay = Replay::new(&mut boot, &case);
    let waiting = case["waitingAtMs"].as_u64().unwrap();
    replay.inputs(&case, 0, waiting);
    let now = replay.at(waiting);
    replay.until(waiting, |s| s.conversation.question_waits(now));
    for width in [12, 40, 120] {
        for height in 1..=12 {
            let screen = replay.shell.screen_at(width, height);
            let draft = screen.iter().position(|row| row.starts_with("❯\u{a0}abc"));
            let row = screen.iter().position(|row| row.starts_with("  Waiting f"));
            assert!(
                draft.is_some() || height < 3,
                "{width}x{height}: {screen:#?}"
            );
            let above = draft.and_then(|draft| draft.checked_sub(2));
            assert_eq!(row, above, "{width}x{height}: {screen:#?}");
        }
    }
}
