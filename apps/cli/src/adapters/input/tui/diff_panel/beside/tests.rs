//! The changes beside the transcript against the recorded screens, without a shell: a repository
//! in each case's state, the changes read by git, and the recorded keys and clicks.

use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::super::tests::{look, numbered, Work};
use super::super::{reader, Attached};
use super::*;

/// The Session starts between the files from before it and its own.
const APART: Duration = Duration::from_millis(30);

fn case(name: &str) -> Value {
    let recorded =
        include_str!("../../../../../../../../tests/fixtures/terminal/diff-sidebar-120x40.json");
    let recorded: Value = serde_json::from_str(recorded).unwrap();
    let mut cases = recorded["cases"].as_array().unwrap().iter();
    cases.find(|case| case["name"] == name).unwrap().clone()
}

/// What a step does: a key, a move of the list, the next base, or a mouse report at a row and
/// column of the screen.
#[derive(Clone, Copy)]
enum Does {
    Nothing,
    Focus,
    Key(Key),
    List(isize),
    Base,
    Click(usize, usize),
    Point(usize, usize),
    Wheel(bool, usize),
}

struct Bench {
    work: Work,
    panel: Sidebar,
    attached: Option<Attached>,
    closed: bool,
    border: usize,
    rows: usize,
}

impl Bench {
    /// The changes of a Session in `work`, which `turns` makes after its start.
    fn open(work: Work, turns: impl FnOnce(&Work) -> Vec<Turn>) -> Self {
        std::thread::sleep(APART);
        let since = SystemTime::now();
        std::thread::sleep(APART);
        // They were read before the first Turn, as `/diff` or the first edit reads them.
        let turns = turns(&work);
        let mut panel = Sidebar::new(since, reader(work.root.clone()));
        panel.shown = true;
        panel.tell(turns);
        let mut bench = Self {
            work,
            panel,
            attached: None,
            closed: false,
            border: 70,
            rows: 36,
        };
        bench.read();
        bench
    }

    /// Lets the changes take what git told.
    fn read(&mut self) {
        let limit = Instant::now() + Duration::from_secs(60);
        while self.panel.deadline(Instant::now()).is_some() {
            assert!(Instant::now() < limit, "git gave no answer");
            std::thread::sleep(Duration::from_millis(5));
            self.panel.poll(|_| false, reader(self.work.root.clone()));
        }
    }

    fn on<T>(&mut self, act: impl FnOnce(&mut Sidebar, Room<'_>) -> T) -> T {
        let room = Room {
            width: 120 - self.border - 2,
            rows: self.rows,
            attached: self.attached.as_ref().map(|held| held.path.as_str()),
            look: look(),
        };
        act(&mut self.panel, room)
    }

    fn does(&mut self, does: Does) {
        let border = self.border;
        let pressed = match does {
            Does::Nothing => return,
            Does::Focus => return self.panel.focus(!self.panel.focused),
            Does::Base => return self.panel.cycle_base(),
            Does::List(by) => {
                self.panel.list_by(by);
                return;
            }
            Does::Point(row, column) => {
                let cell = Some((row, column - border - 1));
                return self.on(|panel, room| panel.point(cell, room));
            }
            Does::Wheel(up, row) => return self.on(|panel, room| panel.wheel(up, row, room)),
            Does::Key(Key::CtrlC) => {
                self.panel.unmark();
                return;
            }
            Does::Key(key) => self.on(|panel, room| panel.key(&key, room)),
            Does::Click(row, column) => {
                self.on(|panel, room| panel.point(Some((row, column - border - 1)), room));
                self.on(|panel, room| panel.click(row, column - border - 1, room))
            }
        };
        match pressed {
            Pressed::Closed => self.closed = true,
            Pressed::Ask(path, attached) => {
                let drops = self.attached.take().is_some_and(|held| held.path == path);
                self.attached = attached.filter(|_| !drops);
            }
            Pressed::Taken | Pressed::Passed => {}
        }
    }

    /// The rows, and the cells in inverse video by their place on the screen.
    fn drawn(&mut self) -> (Vec<String>, Vec<Value>) {
        let border = self.border;
        let drawn = self.on(|panel, room| panel.drawn(room));
        let mut rows: Vec<String> = drawn.rows.iter().map(|row| row.trim_end().into()).collect();
        rows.resize(self.rows, String::new());
        let inverse = drawn.styles.iter().filter(|(.., style)| {
            // The highlighter gives none.
            style.add_modifier.contains(Modifier::REVERSED)
        });
        let inverse = inverse.filter(|(_, from, to, _)| from < to);
        let place = |&(row, from, to, _): &(usize, usize, usize, Style)| {
            serde_json::json!([row, from + border + 1, to + border + 1])
        };
        (rows, inverse.map(place).collect())
    }

    /// Does the `steps` of the case `name` and compares the recorded ones.
    fn replay(&mut self, name: &str, steps: &[(&str, Does)]) {
        let recorded = case(name);
        let recorded = recorded["steps"].as_array().unwrap();
        let mut pane = Value::Null;
        let mut compared = 0;
        for (label, does) in steps {
            self.does(*does);
            let Some(step) = recorded.iter().find(|step| step["step"] == *label) else {
                continue;
            };
            if step["pane"].is_array() {
                pane = step["pane"].clone();
            } else if let Some(rows) = step["rows"].as_array() {
                // A whole screen: the part right of the border.
                let part = |row: &Value| {
                    let row: String = row.as_str().unwrap().chars().skip(self.border).collect();
                    row.strip_prefix('│').map(|row| Value::from(row.trim_end()))
                };
                pane = rows.iter().map_while(part).collect();
            }
            let (mut rows, mut inverse) = self.drawn();
            let mut wanted: Vec<String> = serde_json::from_value(pane.clone()).unwrap();
            wanted.resize(rows.len(), String::new());
            if self.panel.open.is_some() && wanted[2].is_empty() {
                // With a short list of files the reference draws its options under the rows they
                // stand over; here they are seen as with a long one (`long-keys`, a13).
                for (at, turn) in self.panel.told.turns.iter().rev().enumerate() {
                    assert!(rows[at + 2].ends_with(&format!("  T{}", turn.number)));
                    rows[at + 2].clone_from(&wanted[at + 2]);
                    inverse.retain(|cells| cells[0] != at + 2);
                }
            }
            for (at, (row, wanted)) in rows.iter().zip(&wanted).enumerate() {
                assert_eq!(row, wanted, "{name} {label} row {at}: {rows:#?}");
            }
            let marked = step["inverse"].as_array().cloned().unwrap_or_default();
            assert_eq!(inverse, marked, "{name} {label}");
            // The footer names the shortcuts only over an empty draft, which `mouse` types in.
            let focused = !step["footer"].as_str().unwrap().contains("? for shortcuts");
            if name != "mouse" {
                assert_eq!(self.panel.focused, focused, "{name} {label}");
            }
            compared += 1;
        }
        assert!(compared > 0, "{name}");
    }
}

/// a.txt and src/lib.rs, committed.
fn work(name: &str) -> Work {
    let work = Work::new(&format!("beside-{name}"));
    work.commit();
    work
}

fn first_turn(work: &Work) -> Vec<Turn> {
    let edited = work.edit("a.txt", "line 3\n", "line three\n");
    let changed = [(edited.0.as_str(), &edited.1)];
    vec![Turn::new(1, "Change the third line.", changed.into_iter()).unwrap()]
}

fn both_turns(work: &Work) -> Vec<Turn> {
    let mut turns = first_turn(work);
    let edited = work.edit("notes.md", "", "# Notes\n\nfirst\n");
    let changed = [(edited.0.as_str(), &edited.1)];
    turns.extend(Turn::new(2, "Write the notes.", changed.into_iter()));
    turns
}

fn dirty(name: &str) -> Work {
    let work = work(name);
    work.edit("src/lib.rs", "let x = 1;", "let x = 5;");
    work
}

use Does::{Click, Focus, List, Nothing, Point, Wheel};

const fn key(key: Key) -> Does {
    Does::Key(key)
}

/// (cases auto-*, resize and wide-200)
#[test]
fn its_width_follows_the_screen_and_the_hand() {
    for (screen, border) in [
        (110, 70),
        (143, 79),
        (144, 80),
        (150, 83),
        (200, 110),
        (210, 120),
    ] {
        assert_eq!(screen - cells(screen, None), border, "{screen}");
    }
    assert_eq!(cells(109, None), 0);
    assert_eq!(cells(109, Some(40)), 0);
    // keys2, a5 and mouse, border: no wider than its share, no narrower than 24.
    assert_eq!(cells(120, Some(50 + STEP)), 54);
    assert_eq!(cells(120, Some(60)), 54);
    assert_eq!(cells(120, Some(3)), 24);
    assert_eq!(cells(110, Some(54)), 49);
}

#[test]
fn one_file_stands_as_recorded_and_its_ask_can_be_clicked() {
    let mut bench = Bench::open(work("ask"), first_turn);
    let steps = [("open", Nothing), ("ask", Click(6, 114))];
    bench.replay("ask", &steps);
    assert_eq!(bench.attached.as_ref().unwrap().path, "a.txt");
    bench.does(Click(6, 114));
    assert!(bench.attached.is_none());
}

#[test]
fn tab_walks_all_that_can_be_pressed() {
    let mut bench = Bench::open(work("keys"), both_turns);
    let tabs = [
        "a2-Tab", "a3-Tab", "a4-Tab", "a5-Tab", "a6-Tab", "a7-Tab", "a8-Tab",
    ];
    let mut steps = vec![("open", Nothing), ("a1-ctrl-x-Tab", Focus)];
    steps.extend(tabs.map(|label| (label, key(Key::Tab))));
    steps.extend([
        ("a9-Shift+Tab", key(Key::BackTab)),
        ("a10-Down", key(Key::Down)),
        ("a11-Up", key(Key::Up)),
        ("a12-Escape", key(Key::Esc)),
        ("b1-ctrl-x-Tab", Focus),
        ("b2-Enter", key(Key::Enter)),
        ("b3-Down", key(Key::Down)),
        ("b4-Enter", key(Key::Enter)),
        ("b5-Tab", key(Key::Tab)),
        ("b6-Enter", key(Key::Enter)),
    ]);
    bench.replay("keys", &steps);
}

#[test]
fn a_long_list_and_long_files_move_as_recorded() {
    let work = Work::new("beside-long-keys");
    let text = |word: &str, n: usize| (1..=20).map(|i| format!("{word}{n} {i}\n")).collect();
    for n in 1..=12 {
        let text: String = text("text", n);
        work.write(&format!("f/{n:02}.txt"), text);
    }
    work.write("tests/one_test.rs", "a\n");
    work.commit();
    work.edit("src/lib.rs", "let x = 1;", "let x = 5;");
    let mut bench = Bench::open(work, |work| {
        let mut edits: Vec<_> = (1..=12)
            .map(|n| {
                let text: String = text("changed", n);
                work.edit(&format!("f/{n:02}.txt"), "", &text)
            })
            .collect();
        edits.push(work.edit("tests/one_test.rs", "a", "b"));
        let changed = edits.iter().map(|(path, edited)| (path.as_str(), edited));
        vec![Turn::new(1, "Change the third line.", changed).unwrap()]
    });
    let steps = [
        ("open", Nothing),
        ("a1-Alt+Down", List(1)),
        ("a2-Alt+Down", List(1)),
        ("a3-Alt+Up", List(-1)),
        ("a4-ctrl-x-Tab", Focus),
        ("a5-Down", key(Key::Down)),
        ("a6-Down", key(Key::Down)),
        ("a7-Up", key(Key::Up)),
        ("a8-PageDown", key(Key::PageDown)),
        ("a9-PageDown", key(Key::PageDown)),
        ("a10-PageUp", key(Key::PageUp)),
        ("a11-End", key(Key::End)),
        // Home went up a page there; here it goes to the first line.
        ("a12-Home", key(Key::PageUp)),
        ("a13-Tab", key(Key::Tab)),
        ("a14-Tab", key(Key::Tab)),
        ("a15-Tab", key(Key::Tab)),
        ("a16-Enter", key(Key::Enter)),
        ("a17-Escape", key(Key::Esc)),
        ("hidden-click2", Click(15, 80)),
        ("w-list", Wheel(false, 8)),
        ("w-list-up", Wheel(true, 8)),
        ("w-body", Wheel(false, 28)),
        ("", Wheel(false, 28)),
        ("", Wheel(false, 28)),
        ("w-body3", Wheel(false, 28)),
        ("w-body-up", Wheel(true, 28)),
    ];
    bench.replay("long-keys", &steps);
    bench.does(key(Key::Home));
    assert_eq!(bench.panel.scroll, 0);
}

#[test]
fn files_from_before_the_session_are_told_apart() {
    let work = dirty("pre");
    let mut bench = Bench::open(work, |_| Vec::new());
    assert_eq!(bench.panel.has_changes(), Some(false));
    bench.replay("pre", &[("open", Nothing), ("show33", Click(33, 80))]);
    bench.panel.focused = false;
    let turns = first_turn(&bench.work);
    bench.panel.changed();
    bench.panel.tell(turns);
    bench.read();
    bench.panel.point(None, on_nothing());
    bench.replay("pre", &[("t1-late", Nothing)]);
    assert_eq!(bench.panel.has_changes(), Some(true));
}

fn on_nothing() -> Room<'static> {
    Room {
        width: 48,
        rows: 36,
        attached: None,
        look: look(),
    }
}

#[test]
fn a_clean_repository_and_a_merge_say_so() {
    let mut bench = Bench::open(work("clean"), |_| Vec::new());
    let steps = [
        ("open", Nothing),
        ("a1-ctrl-x-Tab", Focus),
        ("a2-Tab", key(Key::Tab)),
        ("a3-Enter", key(Key::Enter)),
    ];
    bench.replay("clean", &steps);
    let work = work("merge");
    work.write(".git/MERGE_HEAD", "0\n");
    let mut bench = Bench::open(work, |_| Vec::new());
    bench.replay("merge", &[("open", Nothing)]);
}

/// The recording goes on to the changes of the branch, which Ryuzi does not show.
#[test]
fn the_base_goes_from_the_session_to_all_that_is_uncommitted() {
    let mut bench = Bench::open(dirty("base"), first_turn);
    let steps = [
        ("open", Nothing),
        ("a1-ctrl-x-b", Does::Base),
        ("a3-ctrl-x-b", Does::Base),
    ];
    bench.replay("base", &steps);
}

#[test]
fn the_pointer_marks_and_presses() {
    let work = dirty("mouse");
    let mut bench = Bench::open(work, both_turns);
    let steps = [
        ("open", Nothing),
        ("body", Click(20, 90)),
        ("typed", key(Key::Char('h'))),
        ("hover-file", Point(4, 80)),
        ("hover-close", Point(0, 118)),
        ("hover-off", Point(20, 90)),
        ("file", Click(4, 80)),
        ("source", Click(1, 112)),
        ("s1-Down", key(Key::Down)),
    ];
    bench.replay("mouse", &steps);
    bench.does(Click(0, 118));
    assert!(bench.closed);
}

#[test]
fn a_low_screen_shows_what_it_has_room_for() {
    let mut bench = Bench::open(dirty("tall"), first_turn);
    bench.rows = 12;
    bench.replay("tall", &[("open", Nothing)]);
}

/// The lines of a file from before the Session are not its counts, though the Session's file
/// that was changed before it too is the Session's as a whole.
#[test]
fn another_session_takes_what_stands_for_its_own_past() {
    let mut bench = Bench::open(work("renew"), first_turn);
    assert_eq!(bench.panel.has_changes(), Some(true));
    std::thread::sleep(APART);
    bench.panel.renew(SystemTime::now());
    assert_eq!(bench.panel.has_changes(), Some(false));
    bench.panel.tell(Vec::new());
    bench.read();
    bench.replay("clear", &[("clear", Nothing)]);
}

/// The numbered rows of long files are laid out once.
#[test]
fn unchanged_lines_are_not_laid_out_again() {
    let work = work("kept");
    work.write("a.txt", numbered(300));
    let mut bench = Bench::open(work, |_| Vec::new());
    bench.panel.cycle_base();
    let first = bench.drawn();
    let laid = bench.panel.lines.borrow().files.len();
    assert_eq!(laid, 1);
    assert_eq!(bench.drawn(), first);
    assert_eq!(bench.panel.lines.borrow().files.len(), laid);
}
