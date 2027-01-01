//! Keys around the frames of an open prompt. Each test says when a frame is published and when
//! each key is read, so none of them needs a busy machine to lose a key.
use super::*;
use crate::adapters::input::tui::dialogs::dialog_key;
use crate::adapters::input::tui::tests::{self, ToolRecord};
use crate::adapters::output::settings::McpChoice;
use crate::domain::permission::Mode;
use crate::domain::workspace::TrustRoot;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

const DOWN: &str = "\x1b[B";
const ESCAPE: &str = "\x1b[27u";
/// A pause after which a key is not typed in one go with the key before it.
const PAUSED: u64 = 1600;

/// The reader thread's half of the console: it tags what it reads with the frame that stands.
#[derive(Clone)]
struct Keyboard {
    reader: Arc<Mutex<super::super::super::reading::Reader>>,
    wake: Sender<Received>,
}

impl Keyboard {
    fn read(&self, text: &str, at: Instant) {
        self.read_between(text, at, at);
    }

    /// `text` arrives at `from` or up to `by`, when the reader finds it.
    fn read_between(&self, text: &str, from: Instant, by: Instant) {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        while !units.is_empty() {
            let mut reader = self.reader.lock().unwrap();
            let (frame, count) = reader.batch(units.len());
            let came = reader.arrival(from, by);
            reader.consumed(count);
            let batch: Vec<u16> = units.drain(..count).collect();
            let text = String::from_utf16(&batch).unwrap();
            let mut read = Read::new(false, text == "\x03");
            read.at = by;
            let read = read.since(came);
            self.wake.send(Received::Text(frame, text, read)).unwrap();
        }
    }
}

/// A text to wait for, the key pressed as soon as it stands on the screen, and when it is read.
type Typed = Rc<RefCell<VecDeque<(&'static str, &'static str, Instant)>>>;
/// The size that the screen gets right after its next frame, before the shell is told.
type Resized = Rc<RefCell<Option<(u16, u16)>>>;

/// A terminal at which keys are pressed once it shows a frame, before the shell published it.
struct Pressed {
    shown: TestBackend,
    keyboard: Keyboard,
    keys: Typed,
    resized: Resized,
}

impl Backend for Pressed {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        self.shown.draw(content)
    }
    fn hide_cursor(&mut self) -> io::Result<()> {
        self.shown.hide_cursor()
    }
    fn show_cursor(&mut self) -> io::Result<()> {
        self.shown.show_cursor()
    }
    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.shown.get_cursor_position()
    }
    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.shown.set_cursor_position(position)
    }
    fn clear(&mut self) -> io::Result<()> {
        self.shown.clear()
    }
    fn clear_region(&mut self, region: ratatui::backend::ClearType) -> io::Result<()> {
        self.shown.clear_region(region)
    }
    fn size(&self) -> io::Result<Size> {
        self.shown.size()
    }
    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.shown.window_size()
    }
    fn flush(&mut self) -> io::Result<()> {
        let cells = self.shown.buffer().content();
        let screen: String = cells.iter().map(|cell| cell.symbol()).collect();
        let mut keys = self.keys.borrow_mut();
        if keys.front().is_some_and(|(text, ..)| screen.contains(text)) {
            let (_, key, at) = keys.pop_front().unwrap();
            self.keyboard.read(key, at);
        }
        if let Some((width, height)) = self.resized.take() {
            self.shown.resize(width, height);
        }
        self.shown.flush()
    }
}

/// A shell at its terminal, and the clock by which its keys are typed.
struct Scene<'a> {
    shell: Shell<'a>,
    console: Console,
    screen: Drawing<Pressed>,
    keyboard: Keyboard,
    pressed: Typed,
    resized: Resized,
    start: Instant,
}

impl<'a> Scene<'a> {
    fn new(shell: Shell<'a>) -> Self {
        let console = console();
        let keyboard = Keyboard {
            reader: Arc::clone(&console.reader),
            wake: console.wake.clone(),
        };
        let pressed = Typed::default();
        let resized = Resized::default();
        let backend = Pressed {
            shown: TestBackend::new(120, 40),
            keyboard: keyboard.clone(),
            keys: Rc::clone(&pressed),
            resized: Rc::clone(&resized),
        };
        Scene {
            shell,
            console,
            screen: Drawing {
                screen: Screen::Fullscreen(Box::new(Terminal::new(backend).unwrap())),
                message: None,
                shown: None,
            },
            keyboard,
            pressed,
            resized,
            start: Instant::now(),
        }
    }

    /// The question on the screen has stood there for a while: the keys' clock starts then.
    fn stood(&mut self) {
        self.settle();
        assert!(!self.shell.conversation.undrawn_prompt());
        self.start = Instant::now() + Duration::from_secs(1);
    }

    /// The keys' clock comes to `ms`: a question that the draft held back until then opens.
    fn pass(&mut self, ms: u64) {
        let at = self.at(ms);
        let typing = &mut self.shell.conversation.typing;
        let held = typing.holds(at.min(typing.fixed_now.unwrap_or(self.start)));
        typing.fixed_now = typing.fixed_now.max(Some(at));
        if held && !typing.holds(at) {
            self.settle();
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    /// The next frame is on the screen, and `key` is pressed, before the shell published it. A
    /// second key waits for the frame after that one.
    fn press_during_draw(&mut self, ms: u64, key: &'static str) {
        self.press_as_shown("", ms, key);
    }

    /// As [`Scene::press_during_draw`], with the first frame that shows `text`.
    fn press_as_shown(&mut self, text: &'static str, ms: u64, key: &'static str) {
        let at = self.at(ms);
        self.pressed.borrow_mut().push_back((text, key, at));
    }

    /// `text` is read `ms` after the start, under the frame that stands.
    fn read(&mut self, ms: u64, text: &str) {
        self.pass(ms);
        self.keyboard.read(text, self.at(ms));
    }

    /// Lets the shell take every key read so far and draw what they did.
    fn settle(&mut self) {
        // A step takes one event or draws: the last ones find nothing to take.
        let mut idle = 0;
        while idle < 3 {
            let console = &mut self.console;
            console.buffered.extend(console.received.try_iter());
            (console.buffered).retain(|event| !matches!(event, Received::Wake));
            idle = match console.buffered.is_empty() && console.inputs.is_empty() {
                true => idle + 1,
                false => 0,
            };
            console.wake.send(Received::Wake).unwrap();
            step(&mut self.shell, &mut self.console, &mut self.screen);
        }
    }

    /// `key` is read `ms` after the start and taken.
    fn press(&mut self, ms: u64, key: &str) {
        self.read(ms, key);
        self.settle();
    }

    fn resize(&mut self) {
        self.console
            .wake
            .send(Received::Resize(Instant::now()))
            .unwrap();
    }

    /// The screen has another size, which the shell was not told yet.
    fn set_size(&mut self, width: u16, height: u16) {
        let Screen::Fullscreen(terminal) = &mut self.screen.screen else {
            unreachable!()
        };
        terminal.backend_mut().shown.resize(width, height);
    }

    fn asking(&self) -> bool {
        self.shell.conversation.modal()
    }

    fn draft(&self) -> String {
        self.shell.composer.draft().text()
    }
}

/// The prompts that share the way of a key. Each has its No, or an answer that allows nothing,
/// two Downs from its first choice.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Prompt {
    Permission,
    WorkflowReview,
    AgentPermission,
    Plan,
    Question,
}

const PROMPTS: [Prompt; 5] = [
    Prompt::Permission,
    Prompt::WorkflowReview,
    Prompt::AgentPermission,
    Prompt::Plan,
    Prompt::Question,
];

struct Asked<'a> {
    prompt: Prompt,
    record: Option<ToolRecord>,
    scene: Scene<'a>,
}

fn ask(prompt: Prompt, boot: &mut Boot) -> Asked<'_> {
    let (shell, record) = match prompt {
        Prompt::Permission => {
            let (shell, record) = tests::recorded_permission(boot);
            (shell, Some(record))
        }
        Prompt::WorkflowReview => {
            let (shell, record) = tests::workflow_review(boot);
            (shell, Some(record))
        }
        Prompt::AgentPermission => {
            let (shell, record) = tests::agent_permission(boot);
            (shell, Some(record))
        }
        Prompt::Plan => (tests::plan_dialog_shell(boot), None),
        Prompt::Question => (tests::question_shell(boot), None),
    };
    assert!(shell.conversation.undrawn_prompt(), "{prompt:?}");
    Asked {
        prompt,
        record,
        scene: Scene::new(shell),
    }
}

/// What came of a prompt.
#[derive(Debug, PartialEq)]
enum End {
    /// It still asks.
    Asks,
    /// Its No was taken.
    Refused,
    /// Something was allowed or answered.
    Approved,
    /// A key waits for a frame that was not drawn.
    Undrawn,
}

impl Asked<'_> {
    fn end(&mut self) -> End {
        if !self.scene.pressed.borrow().is_empty() {
            return End::Undrawn;
        }
        // The person leaves the draft alone.
        self.scene.pass(1_000_000);
        let shell = &mut self.scene.shell;
        shell.wait(|s| {
            s.conversation.modal() || !s.conversation.busy() && s.conversation.agent_count() == 0
        });
        if shell.conversation.modal() {
            // The third choice of these two is a field, which takes no empty text.
            let field = matches!(self.prompt, Prompt::Plan | Prompt::Question);
            let screen = shell.screen();
            let focused = screen.iter().any(|r| r.trim_start().starts_with("❯ 3."));
            return match field && focused {
                true => End::Refused,
                false => End::Asks,
            };
        }
        let approved = match &self.record {
            Some(record) => !record.ran().is_empty() || !record.rules().is_empty(),
            None if self.prompt == Prompt::Plan => shell.conversation.mode() != Mode::Plan,
            None => shell.screen().join("\n").contains("Which color? → "),
        };
        match approved {
            true => End::Approved,
            false => End::Refused,
        }
    }
}

/// Types `keys` at each prompt: what came of it.
fn ends(keys: impl Fn(&mut Scene<'_>)) -> [(Prompt, End); 5] {
    PROMPTS.map(|prompt| {
        let mut boot = Boot::default();
        let mut asked = ask(prompt, &mut boot);
        keys(&mut asked.scene);
        (prompt, asked.end())
    })
}

/// Types `keys` at each prompt, and names those that did not end in `end`.
#[track_caller]
fn all_end(end: End, keys: impl Fn(&mut Scene<'_>)) {
    let mut others = Vec::from(ends(keys));
    others.retain(|(_, ended)| *ended != end);
    assert!(others.is_empty(), "not {end:?}: {others:?}");
}

/// The first run of the finding: each Down was read with the prompt on the screen and its frame
/// not published, the second one as the prompt was drawn anew for the first. Enter took Yes.
#[test]
fn two_downs_pressed_as_the_prompt_is_drawn_still_lead_to_no() {
    all_end(End::Refused, |scene| {
        scene.press_during_draw(0, DOWN);
        scene.press_during_draw(600, DOWN);
        scene.settle();
        scene.press(1200, "\r");
    });
}

/// The second run of the finding: only the first Down was read so. However slowly the person
/// goes on, Enter takes No and not the choice before it.
#[test]
fn a_down_pressed_as_the_prompt_appears_still_leads_to_no() {
    for gap in [600, 3400] {
        all_end(End::Refused, |scene| {
            scene.press_during_draw(0, DOWN);
            scene.settle();
            scene.press(gap, DOWN);
            scene.press(2 * gap, "\r");
        });
    }
}

/// A later frame of an open prompt makes no key early, here the redraw for the Down before it.
#[test]
fn a_down_pressed_during_a_later_frame_still_leads_to_no() {
    all_end(End::Refused, |scene| {
        scene.settle();
        scene.press_during_draw(3400, DOWN);
        scene.press(0, DOWN);
        scene.press(4000, "\r");
    });
}

/// The records the console still holds as a later frame is published are the prompt's too.
#[test]
fn a_down_unread_at_a_later_frame_still_leads_to_no() {
    all_end(End::Refused, |scene| {
        scene.settle();
        scene.console.available = || Ok(DOWN.len());
        scene.console.progress_drawn().unwrap();
        scene.console.available = || Ok(0);
        scene.press(0, DOWN);
        scene.press(3400, DOWN);
        scene.press(6800, "\r");
    });
}

#[test]
fn a_down_pressed_between_a_resize_and_its_frame_still_leads_to_no() {
    all_end(End::Refused, |scene| {
        scene.settle();
        scene.resize();
        scene.press(0, DOWN);
        scene.press(3400, DOWN);
        scene.press(6800, "\r");
    });
}

/// A Down whose bytes came in two reads, with a frame of the open prompt between them.
#[test]
fn a_down_split_by_a_later_frame_still_leads_to_no() {
    all_end(End::Refused, |scene| {
        scene.settle();
        scene.read(0, "\x1b");
        scene.settle();
        scene.console.progress_drawn().unwrap();
        scene.press(1, "[B");
        scene.press(3400, DOWN);
        scene.press(6800, "\r");
    });
}

/// A key read before the prompt was drawn is the composer's, and the prompt waits for the draft:
/// what is typed in one go with it is the composer's too, and the same key answers after a pause.
#[test]
fn an_enter_in_one_go_with_a_key_for_the_composer_approves_nothing() {
    for (answer, draft) in [("\r", ""), ("1", "x1")] {
        for (paused, end) in [(false, End::Asks), (true, End::Approved)] {
            all_end(end, |scene| {
                scene.read(0, "x");
                scene.settle();
                scene.press(600, answer);
                assert!(!scene.asking());
                if paused {
                    scene.press(600 + PAUSED, answer);
                }
                assert_eq!(scene.draft(), draft);
            });
        }
    }
}

/// Enter held down since before the prompt was drawn. It counts once it was let go.
#[test]
fn an_enter_held_since_before_the_prompt_approves_nothing() {
    for (released, end) in [(false, End::Asks), (true, End::Approved)] {
        all_end(end, |scene| {
            scene.read(0, "\r");
            scene.settle();
            for repeat in 0..60 {
                scene.read(500 + repeat * 33, "\r");
            }
            scene.settle();
            if released {
                scene.press(2447 + 601, "\r");
            }
        });
    }
}

/// Enter pressed as the pause is nearly over, and held down: its first repeat comes half a second
/// after it.
#[test]
fn an_enter_held_down_in_one_go_with_a_key_for_the_composer_approves_nothing() {
    all_end(End::Asks, |scene| {
        scene.read(0, "x");
        scene.settle();
        scene.press(1200, "\r");
        for repeat in 0..60 {
            scene.press(1700 + repeat * 33, "\r");
        }
    });
}

/// Text that runs on after the prompt took the composer's place holds digits.
#[test]
fn a_digit_in_text_that_runs_on_over_the_prompt_approves_nothing() {
    all_end(End::Asks, |scene| {
        scene.read(0, "p");
        scene.settle();
        for (index, key) in "ort is not x but 1".char_indices() {
            scene.read(100 + index as u64 * 150, &key.to_string());
        }
        scene.settle();
        assert_eq!(scene.draft(), "port is not x but 1");
    });
}

/// Keys pressed as the first frame is written, when nobody can say what the person saw.
#[test]
fn text_and_answers_pressed_as_the_prompt_appears_stay_the_composers() {
    let paste = "\x1b[200~1\ry\x1b[201~";
    for (key, draft) in [
        ("x", "x"),
        ("y", "y"),
        ("1", "1"),
        ("\r", ""),
        (paste, "1\ny"),
    ] {
        all_end(End::Asks, |scene| {
            scene.press_during_draw(0, key);
            scene.settle();
            assert_eq!(scene.draft(), draft);
        });
    }
}

/// Escape needs no focus: whoever saw the prompt or not, it refuses.
#[test]
fn an_escape_pressed_as_the_prompt_appears_refuses() {
    all_end(End::Refused, |scene| {
        scene.press_during_draw(0, ESCAPE);
        scene.settle();
    });
}

/// It stops the Turn that is about to ask. No Turn waits for a background agent's prompt, which
/// nobody has seen: that one still asks.
#[test]
fn an_escape_read_before_the_prompt_is_the_turns() {
    let ends = ends(|scene| {
        scene.read(0, ESCAPE);
        scene.settle();
    });
    for (prompt, end) in ends {
        let asks = prompt == Prompt::AgentPermission;
        assert_eq!(
            end,
            if asks { End::Asks } else { End::Refused },
            "{prompt:?}"
        );
    }
}

/// No key went past the prompt: it answers to the first one, unless that came right after the
/// first frame (fixtures/authorization/question-while-typing-120x40.json, direct-0 and direct-300).
#[test]
fn a_key_read_right_after_the_first_frame_approves_nothing() {
    for answer in ["\r", "1"] {
        all_end(End::Asks, |scene| {
            scene.settle();
            scene.press(0, answer);
        });
        all_end(End::Approved, |scene| {
            scene.stood();
            scene.press(0, answer);
        });
    }
}

/// No needs no pause: it allows nothing, also after a key that was lost on the way.
#[test]
fn a_no_in_one_go_with_a_lost_key_is_taken() {
    all_end(End::Refused, |scene| {
        scene.read(0, "\x1b[");
        step_to_draw(scene);
        scene.press(0, "B");
        for (ms, key) in [(200, DOWN), (400, DOWN), (600, "\r")] {
            scene.press(ms, key);
        }
    });
}

/// A Down that began before the first frame and ended after it is neither the composer's nor the
/// prompt's, and an Enter in one go with it approves nothing.
#[test]
fn an_enter_after_a_down_split_by_the_first_frame_approves_nothing() {
    all_end(End::Asks, |scene| {
        scene.read(0, "\x1b[");
        step_to_draw(scene);
        scene.press(40, "B");
        scene.press(600, "\r");
        assert_eq!(scene.draft(), "");
    });
}

/// Draws the prompt although a key sequence is unfinished, as after its hold.
fn step_to_draw(scene: &mut Scene<'_>) {
    scene.console.wake.send(Received::Wake).unwrap();
    step(&mut scene.shell, &mut scene.console, &mut scene.screen);
    scene.console.prompt_deadline = Some(Instant::now());
    scene.console.wake.send(Received::Wake).unwrap();
    step(&mut scene.shell, &mut scene.console, &mut scene.screen);
    assert!(!scene.shell.conversation.undrawn_prompt());
}

/// The next question of a dialog is a prompt of its own: a Down pressed as it appears moves its
/// focus, and an Enter in one go with one pressed before it appears answers nothing.
#[test]
fn a_new_page_of_a_question_keeps_the_same_rules() {
    let first = |rows: &[String], choice: &str| rows.iter().any(|row| row.starts_with(choice));
    let mut boot = Boot::default();
    let mut scene = Scene::new(tests::three_question_shell(&mut boot));
    scene.stood();
    scene.press_as_shown("Which parts?", 100, DOWN);
    scene.press(0, "\r");
    let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
    assert!(first(&rows, "❯ 2. [ ] B"), "{rows:#?}");

    let mut boot = Boot::default();
    let mut scene = Scene::new(tests::three_question_shell(&mut boot));
    scene.stood();
    scene.read(0, "\r");
    scene.read(100, DOWN);
    scene.settle();
    scene.press(600, "\r");
    let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
    assert!(first(&rows, "❯ 1. [ ] A"), "{rows:#?}");
    assert_eq!(scene.draft(), "");
    scene.press(600 + PAUSED, "\r");
    let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
    assert!(first(&rows, "❯ 1. [✔] A"), "{rows:#?}");
}

/// Cancel on the review of the answers is a No as well: it needs no pause.
#[test]
fn a_cancel_of_the_answers_in_one_go_with_a_lost_key_is_taken() {
    for cancel in [&[DOWN, "\r"][..], &["2"]] {
        let mut boot = Boot::default();
        let mut scene = Scene::new(tests::three_question_shell(&mut boot));
        scene.settle();
        for ms in [0, 100] {
            scene.press(ms, "\x1b[C");
        }
        scene.read(200, "\x1b[C");
        scene.read(300, "x");
        scene.settle();
        let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
        assert!(
            rows.iter().any(|row| row == "❯ 1. Submit answers"),
            "{rows:#?}"
        );
        for (ms, key) in (500..).step_by(200).zip(cancel) {
            scene.press(ms, key);
        }
        assert!(!scene.asking(), "{cancel:?}");
    }
}

/// Scrolling the plan makes no key early, but a plan that no frame shows is not approved, nor
/// by the Enter that follows in one go.
#[test]
fn a_scrolled_plan_keeps_its_keys_and_waits_for_its_frame() {
    let mut boot = Boot::default();
    let mut scene = Scene::new(tests::plan_dialog_shell(&mut boot));
    scene.settle();
    scene.read(0, "\x1b[6~");
    scene.read(100, DOWN);
    scene.settle();
    let focused = |scene: &Scene<'_>, choice: &str| {
        let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
        rows.iter().any(|row| row.trim_start().starts_with(choice))
    };
    assert!(focused(&scene, "❯ 2. Yes, manually"));
    scene.read(1000, "\x1b[6~");
    scene.read(1000, "\r");
    scene.settle();
    scene.press(1500, "\r");
    assert!(scene.asking());
    scene.press(1500 + PAUSED, "\r");
    assert!(!scene.asking());
    assert_eq!(scene.shell.conversation.mode(), Mode::Default);
}

/// The choices of /rewind: each Down is drawn before the next is read, and none is lost to it.
#[test]
fn a_down_pressed_during_a_frame_of_the_rewind_choices_moves_their_focus() {
    let scratch = crate::adapters::output::profile::tests::Scratch::new("rewind-during-frame");
    let mut boot = Boot::default();
    let mut scene = Scene::new(tests::rewind_choices(&mut boot, &scratch));
    scene.settle();
    scene.read(0, DOWN);
    scene.read(1, DOWN);
    scene.press_during_draw(100, DOWN);
    scene.settle();
    let rows = scene.shell.conversation.panel_at(120, 40).unwrap();
    assert!(rows.iter().any(|row| row.contains("❯ 4. ")), "{rows:#?}");
}

/// An Enter read in one go with the Down before it is lost to the choices of /rewind. The context
/// typed after it stands in the field that has the focus, so the next Enter sends it without a
/// pause (rewind-summarize-120x40.json, sum-from-middle). Without a context it waits for one.
#[test]
fn an_enter_after_a_typed_context_summarizes_in_one_go_with_a_lost_one() {
    for (context, sent) in [("Keep 4", true), ("", false)] {
        let scratch = crate::adapters::output::profile::tests::Scratch::new("rewind-context");
        let mut boot = Boot::default();
        let mut scene = Scene::new(tests::rewind_choices(&mut boot, &scratch));
        scene.settle();
        scene.press(20, &format!("{DOWN}\r"));
        let rows = |scene: &Scene| scene.shell.conversation.panel_at(120, 40).unwrap();
        let focused = |row: &String| row.contains("from here: add context");
        assert!(rows(&scene).iter().any(focused), "{:#?}", rows(&scene));
        scene.press(300, context);
        scene.press(600, "\r");
        let choices = |scene: &Scene| {
            let rows = scene.shell.conversation.panel_at(120, 40);
            rows.is_some_and(|rows| rows.iter().any(|row| row.contains("Never mind")))
        };
        assert_eq!(!choices(&scene), sent, "{context:?}");
    }
}

/// A start-up dialog drops what was typed before it, but not a key pressed as it appears that
/// moves its focus. An Enter in one go with a lost key takes only the choice it opened on.
#[test]
fn a_start_up_dialog_keeps_the_focus_where_the_person_put_it() {
    const UP: &str = "\x1b[A";
    // (read before the dialog, pressed as it appears, read after), the last focus, answered
    for (before, during, after, focused, answered) in [
        ("", UP, [(600, UP), (3000, "\r")], "❯ Use this MCP", true),
        (
            UP,
            "",
            [(600, UP), (900, "\r")],
            "❯ Use this and all",
            false,
        ),
        (
            "",
            "x",
            [(600, UP), (900, "\r")],
            "❯ Use this and all",
            false,
        ),
        (
            "x",
            "",
            [(600, UP), (3000, "\r")],
            "❯ Use this and all",
            true,
        ),
    ] {
        let mut console = console();
        let keyboard = Keyboard {
            reader: Arc::clone(&console.reader),
            wake: console.wake.clone(),
        };
        let start = Instant::now();
        keyboard.read(before, start);
        let mut frames = 0;
        let mut row = String::new();
        let dialog = Dialog::ProjectMcp("example");
        let ended = ask_with(&mut console, &Boot::default(), &dialog, |rows| {
            let focus = rows.iter().find(|row| row.contains('❯')).unwrap();
            row = focus.trim().to_owned();
            frames += 1;
            if frames > 1 {
                return Ok(());
            }
            keyboard.read(during, start);
            let keyboard = keyboard.clone();
            let drawn = keyboard.reader.lock().unwrap().frame;
            std::thread::spawn(move || {
                while keyboard.reader.lock().unwrap().frame == drawn {
                    std::thread::sleep(Duration::from_millis(1));
                }
                for (ms, key) in after {
                    keyboard.read(key, start + Duration::from_millis(ms));
                }
                let _ = keyboard.wake.send(Received::Closed);
            });
            Ok(())
        });
        assert!(row.starts_with(focused), "{before:?} {during:?}: {row}");
        assert_eq!(ended.is_ok(), answered, "{before:?} {during:?}");
    }
}

/// In one go with a lost key, every start-up dialog takes the one choice that allows nothing.
#[test]
fn a_start_up_dialog_allows_nothing_in_one_go_with_a_lost_key() {
    let folder = Path::new("folder");
    for dialog in [
        Dialog::Bypass,
        Dialog::ApiKey {
            variable: "ANTHROPIC_API_KEY",
            tail: "tail",
        },
        Dialog::Trust {
            workspace: folder,
            root: &TrustRoot::Folder,
            sets_environment: false,
        },
        Dialog::Transfer("openai"),
        Dialog::AddDirectory(folder),
        Dialog::ExternalImports(&[]),
        Dialog::ProjectMcp("example"),
        Dialog::Settings(&[]),
    ] {
        let mut console = console();
        console.lost = Some(console.last_read);
        let mut taken = 0;
        for mut focus in 0..dialog.choices() {
            let row = dialog.rows(120, focus, false).join("\n");
            let Some(answer) = dialog_key(&dialog, Key::Enter, &mut focus, &mut console) else {
                continue;
            };
            taken += 1;
            assert!(
                matches!(
                    answer,
                    Answer::End(_)
                        | Answer::Erase(_)
                        | Answer::Approve(false)
                        | Answer::Mcp(McpChoice::Continue)
                ),
                "{row}"
            );
        }
        assert_eq!(taken, 1, "{}", dialog.rows(120, 0, false).join("\n"));
    }
}

/// Up leads from No to Yes. The one before it was lost, and an Enter in one go with either does
/// not trust the folder.
#[test]
fn a_start_up_dialog_counts_the_pause_from_the_last_key() {
    let dialog = Dialog::Trust {
        workspace: Path::new("folder"),
        root: &TrustRoot::Folder,
        sets_environment: false,
    };
    let mut console = console();
    let lost = console.last_read;
    console.lost = Some(lost);
    let mut focus = dialog.first_focus();
    let mut press = |ms: u64, key: Key| {
        console.last_read = lost + Duration::from_millis(ms);
        dialog_key(&dialog, key, &mut focus, &mut console)
    };
    assert!(press(1200, Key::Up).is_none());
    // Held down: the first repeat comes half a second after the press.
    assert!(press(2400, Key::Enter).is_none());
    assert!(press(2900, Key::Enter).is_none());
    let answer = press(2900 + 601, Key::Enter);
    assert!(matches!(answer, Some(Answer::Proceed)));
}

/// An arrow that came on another size of screen than the dialog was drawn for is lost.
#[test]
fn a_start_up_dialog_counts_the_keys_it_drops() {
    for (ms, sends) in [(1400, false), (500 + PAUSED, true)] {
        let mut console = console();
        let start = Instant::now();
        console.history_frame_time = Some(start);
        for (frame, after, key) in [(1, 400, "\x1b[A"), (2, 500, "\x1b[A"), (2, ms, "\r")] {
            let at = start + Duration::from_millis(after);
            send_at(&console, frame, key, at);
        }
        console.wake.send(Received::Closed).unwrap();
        let sizes = Resizing(Size::new(120, 40), Size::new(119, 40), Rc::default());
        let mut terminal = Inline::new(sizes, 40).unwrap();
        let answer = ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal);
        assert_eq!(matches!(answer, Ok(Answer::Proceed)), sends, "{ms}");
    }
}

/// A key that was parsed but not yet taken when a dialog opens is lost with those still unread.
#[test]
fn a_key_left_in_the_queue_of_an_opening_dialog_counts_as_lost() {
    for (text, lost) in [("xy", true), ("x", false), ("x\x1b", false)] {
        let mut console = console();
        let start = Instant::now();
        send_at(&console, 0, text, start);
        assert_eq!(
            console.next(Some(start)).unwrap(),
            Some(Event::Input(Input::Key(Key::Char('x'))))
        );
        console.begin_prompt().unwrap();
        console.first_frame().unwrap();
        assert_eq!(console.lost_in_one_go(), lost, "{text:?}");
    }
}

/// Later than any frame of these tests is drawn: a consent panel drops what is typed until its
/// frame has stood for a moment.
const LATER: u64 = 60_000;

/// The question of a sub-agent that is to go to another Provider opens on its No, and an arrow
/// turns it. An Enter on Yes in one go with a key that the question did not get sends nothing,
/// however long the person types on.
#[test]
fn the_question_about_another_provider_sends_nothing_in_one_go_with_a_lost_key() {
    type Lose = fn(&mut Scene<'_>);
    let ways: [(&str, Lose); 2] = [
        ("as it appears", |scene| {
            scene.press_during_draw(LATER, "\x1b[A");
            scene.settle();
        }),
        ("on another size of screen", |scene| {
            scene.settle();
            scene.press(LATER - 200, DOWN);
            // The frame that this arrow draws is the last one of its size.
            scene.resized.replace(Some((100, 40)));
            scene.read(LATER - 100, DOWN);
            scene.press(LATER, "\x1b[A");
        }),
    ];
    for (way, lose) in ways {
        for (keys, sends) in [
            (vec![(1200, DOWN), (1400, "\r")], false),
            (vec![(1200, DOWN), (2400, "\r")], false),
            (vec![(1200, "x"), (2400, DOWN), (3600, "\r")], false),
            (vec![(1200, DOWN), (1200 + PAUSED, "\r")], true),
        ] {
            let mut boot = Boot::default();
            let (shell, second) = tests::agent_elsewhere(&mut boot);
            let mut scene = Scene::new(shell);
            lose(&mut scene);
            for (ms, key) in &keys {
                scene.press(LATER + ms, key);
                if *key == DOWN {
                    let rows = scene.shell.conversation.panel_at(100, 40).unwrap();
                    assert!(
                        rows.iter().any(|row| row.starts_with("  ❯ Yes")),
                        "{rows:#?}"
                    );
                }
            }
            assert_eq!(scene.asking(), !sends, "{way}: {keys:?}");
            if sends {
                scene.shell.wait(|_| second.requests().len() == 1);
            } else {
                assert!(second.requests().is_empty(), "{way}: {keys:?}");
            }
        }
    }
}

/// A screen too small for the question whether to switch the Model gives it no key. An arrow
/// pressed there is lost, and an Enter in one go with it switches nothing; a mouse that moves
/// there types nothing.
#[test]
fn a_question_too_tall_for_the_screen_counts_the_keys_it_drops() {
    for (report, asks) in [(DOWN, true), ("\x1b[<35;5;5M", false)] {
        let mut boot = Boot::default();
        let mut scene = Scene::new(tests::model_switch(&mut boot));
        scene.set_size(120, 6);
        scene.settle();
        scene.press(LATER, report);
        scene.set_size(120, 40);
        scene.resize();
        scene.settle();
        scene.press(LATER + 600, "\r");
        assert_eq!(scene.asking(), asks, "{report:?}");
    }
}

/// A person who gives the same digit again and again is answered, as one who presses Enter again
/// is, when the key before it was lost on the way. After a key for the composer the prompt waits
/// for as long as the digits come, and they stand in the draft.
#[test]
fn a_digit_given_again_counts_once_the_pause_is_over() {
    let digits = |scene: &mut Scene<'_>| {
        scene.settle();
        for ms in [700, 1400, 2100, 2800] {
            scene.press(ms, "1");
        }
    };
    all_end(End::Approved, |scene| {
        scene.read(0, "\x1b[");
        step_to_draw(scene);
        scene.press(0, "B");
        digits(scene);
    });
    all_end(End::Asks, |scene| {
        scene.read(0, "x");
        digits(scene);
        assert_eq!(scene.draft(), "x1111");
    });
}

/// The export dialog lies over a background agent's prompt that the Enter of /export came too
/// early for. It has its keys, and what is typed on as it closes does not answer the prompt.
#[test]
fn the_export_dialog_has_its_keys_over_a_prompt() {
    for ms in [500, 3000] {
        let mut boot = Boot::default();
        let mut asked = ask(Prompt::AgentPermission, &mut boot);
        let scene = &mut asked.scene;
        for key in "/export".chars() {
            scene.read(0, &key.to_string());
        }
        scene.press_during_draw(100, "\r");
        scene.settle();
        let shows = |scene: &Scene<'_>, text: &str| {
            let rows = scene.shell.screen();
            assert!(
                rows.iter().any(|row| row.contains(text)),
                "{text}: {rows:#?}"
            );
        };
        shows(scene, "Export conversation");
        scene.press(ms, DOWN);
        scene.press(ms + 400, "\r");
        shows(scene, "Enter to save");
        scene.press(ms + 5000, &format!("{ESCAPE}{ESCAPE}\r"));
        shows(scene, "Export cancelled");
        assert_eq!(asked.end(), End::Asks, "{ms}");
    }
}

/// The reader finds a key when it is done with the batch before it, and cannot tell when in that
/// time it was typed. The pause after a lost Down is counted from the latest moment, and an Enter
/// from the earliest.
#[test]
fn a_pause_that_the_reader_cannot_vouch_for_approves_nothing() {
    for (down, enter, end) in [
        ((0, 1000), (PAUSED + 500, PAUSED + 500), End::Asks),
        ((0, 0), (PAUSED - 500, PAUSED + 500), End::Asks),
        ((0, 1000), (PAUSED + 1000, PAUSED + 1000), End::Approved),
    ] {
        let mut boot = Boot::default();
        let mut asked = ask(Prompt::Permission, &mut boot);
        let scene = &mut asked.scene;
        for ((from, by), key) in [(down, "x"), (enter, "\r")] {
            scene.pass(by);
            let (from, by) = (scene.at(from), scene.at(by));
            scene.keyboard.read_between(key, from, by);
            scene.settle();
        }
        assert_eq!(asked.end(), end, "{down:?} {enter:?}");
    }
}

/// A key read once the first frame of a screen is written and before it is published: while the
/// console is asked how much it holds.
struct Coming {
    /// Empty once that frame is written.
    unwritten: Typed,
    key: &'static str,
    wake: Sender<Received>,
    /// The frame that stands.
    frame: u64,
    /// What the console holds then all the same.
    held: usize,
    /// Told that it was counted.
    counted: Sender<()>,
}

thread_local! {
    static COMING: RefCell<Option<Coming>> = const { RefCell::new(None) };
}

fn count_as_a_key_comes() -> io::Result<usize> {
    let Some(mut coming) = COMING.take() else {
        return Ok(0);
    };
    if !coming.unwritten.borrow().is_empty() {
        coming.frame += 1;
        COMING.set(Some(coming));
        return Ok(0);
    }
    let read = Received::Text(coming.frame, coming.key.into(), Read::new(false, false));
    coming.wake.send(read).unwrap();
    coming.counted.send(()).unwrap();
    Ok(coming.held)
}

/// What the start-up screen `open` takes of three texts: one typed before its first frame is
/// begun, one while that is written, and one once it stands but is not published yet. The reader
/// runs late for the first two, as on a busy machine, and for the second only once the frame is
/// published. Two presses of Ctrl+C then leave a screen on which nothing was chosen.
fn at_the_first_frame<T>(
    [before, during, after]: [&'static str; 3],
    open: impl FnOnce(&mut Console, Pressed) -> T,
) -> T {
    let mut console = console();
    let keyboard = Keyboard {
        reader: Arc::clone(&console.reader),
        wake: console.wake.clone(),
    };
    let late = Duration::from_secs(1);
    keyboard.read(before, Instant::now() + late);
    // Its first frame is written with the draw that finds this.
    let unwritten = Typed::default();
    (unwritten.borrow_mut()).push_back(("", "", Instant::now()));
    let (counted, published) = std::sync::mpsc::channel();
    COMING.set(Some(Coming {
        unwritten: Rc::clone(&unwritten),
        key: after,
        wake: console.wake.clone(),
        frame: 0,
        held: during.len(),
        counted,
    }));
    console.available = count_as_a_key_comes;
    let shown = Pressed {
        shown: TestBackend::new(120, 40),
        keyboard: keyboard.clone(),
        keys: unwritten,
        resized: Resized::default(),
    };
    let reader = std::thread::spawn(move || {
        if published.recv().is_ok() {
            // The lock is free once the frame is published.
            keyboard.read(during, Instant::now() + late);
            keyboard.read("\x03", Instant::now() + late);
            keyboard.read("\x03", Instant::now() + late);
        }
    });
    let taken = open(&mut console, shown);
    COMING.set(None);
    reader.join().unwrap();
    taken
}

/// Whether an Enter typed before a picker's first frame, while that is written, or once it stands
/// chooses.
const ENTERS: [([&str; 3], bool); 5] = [
    (["", "", "\r"], true),
    (["", "\r", ""], false),
    (["\r", "", ""], false),
    (["\r", "\r", ""], false),
    (["\r", "\r", "\r"], true),
];

/// An Enter typed with the Session picker on the screen chooses, also before its frame is
/// published. One typed before that chooses nothing.
#[test]
fn an_enter_typed_as_the_session_picker_appears_chooses() {
    use crate::adapters::input::tui::resume;
    use crate::adapters::output::journal::{Entrypoint, Projects};
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Store;
    use crate::domain::journal::Record;
    use crate::domain::session::Message;
    let scratch = Scratch::new("picker-first-frame");
    let store = Projects {
        data: scratch.0.join("profile"),
        workspace: scratch.0.join("ws"),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let saved = Record::Message(Message::User("SAVED".into()));
    store.create("saved").append(&saved).unwrap();
    for (keys, chooses) in ENTERS {
        let chosen = at_the_first_frame(keys, |console, mut shown| {
            let (boot, own) = (Boot::default(), &store.workspace);
            let draw = |_, _| shown.flush();
            resume::choose(console, &boot, own, Some(&store), None, |_| None, draw).unwrap()
        });
        assert_eq!(chosen.is_some(), chooses, "{keys:?}");
    }
}

/// As the Session picker, the theme picker of a first launch and the step that offers the lessons.
#[test]
fn an_enter_typed_as_an_onboarding_picker_appears_chooses() {
    use crate::adapters::input::tui::keybindings::Chords;
    use crate::adapters::input::tui::onboarding;
    use crate::adapters::input::tui::theme::{Picker, Theme};
    let screen = (&[][..], 120);
    for (keys, chooses) in ENTERS {
        let theme = at_the_first_frame(keys, |console, shown| {
            let mut terminal = Inline::new(shown, 40).unwrap();
            let mut theme = Theme::from_environment(Some("dark".into()));
            let mut picker = Picker::new(&theme, String::new());
            onboarding::choose_theme(console, &mut terminal, screen, &mut theme, &mut picker)
        });
        assert_eq!(theme.unwrap().is_some(), chooses, "theme {keys:?}");
        let tour = at_the_first_frame(keys, |console, shown| {
            let mut terminal = Inline::new(shown, 40).unwrap();
            let bindings = (&mut None, &mut Chords::default());
            onboarding::take_tour(console, &mut terminal, screen, bindings)
        });
        assert_eq!(tour.unwrap().is_some(), chooses, "tour {keys:?}");
    }
}

/// As the pickers before them, the security notes of a first launch: an Enter typed before they
/// were on the screen does not pass them.
#[test]
fn an_enter_typed_as_the_security_notes_appear_passes_them() {
    use crate::adapters::input::tui::onboarding;
    let notes = [" Security notes:".to_owned()];
    // From the last case on: notes that take an early Enter fail there, where in the first one
    // they would wait for ever.
    for (keys, passes) in ENTERS.into_iter().rev() {
        let passed = at_the_first_frame(keys, |console, shown| {
            let mut terminal = Inline::new(shown, 40).unwrap();
            onboarding::read_notes(console, &mut terminal, &[], &notes)
        });
        assert_eq!(passed.unwrap(), passes, "{keys:?}");
    }
}

/// Ctrl+C counts on the security notes as on the picker before them, also typed before their first
/// frame or while that is written, however late it is read. An Enter typed with it then passes
/// neither.
#[test]
fn a_ctrl_c_typed_as_the_security_notes_appear_counts_as_on_a_picker() {
    use crate::adapters::input::tui::keybindings::Chords;
    use crate::adapters::input::tui::onboarding;
    let notes = [" Security notes:".to_owned()];
    for (keys, passes) in [
        (["\x03", "", ""], false),
        (["\x03", "\r", ""], false),
        (["\r", "\x03", ""], false),
        (["\x03\x03", "", "\r"], false),
        (["\x03", "", "\r"], true),
    ] {
        let passed = at_the_first_frame(keys, |console, shown| {
            let mut terminal = Inline::new(shown, 40).unwrap();
            onboarding::read_notes(console, &mut terminal, &[], &notes)
        });
        let taken = at_the_first_frame(keys, |console, shown| {
            let mut terminal = Inline::new(shown, 40).unwrap();
            let bindings = (&mut None, &mut Chords::default());
            onboarding::take_tour(console, &mut terminal, (&[], 120), bindings)
        });
        let answers = (passed.unwrap(), taken.unwrap().is_some());
        assert_eq!(answers, (passes, passes), "{keys:?}");
    }
}
