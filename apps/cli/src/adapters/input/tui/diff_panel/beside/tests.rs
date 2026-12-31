//! The changes beside the transcript against the recorded screens, without a shell: a repository
//! in each case's state, the changes read by git, and the recorded keys and clicks.

use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::super::tests::{look, numbered, Work};
use super::super::{reader, Attached, Edited};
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
        let mut panel = Sidebar::new(since, reader(work.root.clone(), Some(since), |_| false));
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
            self.panel.poll();
            if self.panel.due() {
                let (root, since) = (self.work.root.clone(), Some(self.panel.since));
                self.panel.read(reader(root, since, |_| false));
            }
        }
    }

    fn on<T>(&mut self, act: impl FnOnce(&mut Sidebar, &Room) -> T) -> T {
        let room = Room {
            width: 120 - self.border - 2,
            rows: self.rows,
            attached: self.attached.as_ref().map(|held| held.path.clone()),
            look: look(),
            covered: false,
        };
        act(&mut self.panel, &room)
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
    bench.panel.point(None, &on_nothing());
    bench.replay("pre", &[("t1-late", Nothing)]);
    assert_eq!(bench.panel.has_changes(), Some(true));
}

fn on_nothing() -> Room {
    Room {
        width: 48,
        rows: 36,
        attached: None,
        look: look(),
        covered: false,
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
    // (s2-Enter)
    bench.does(key(Key::Enter));
    assert_eq!(bench.panel.source, Source::Turn(2));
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

/// The first Ctrl+C closes the list of sources, the next takes the mark away, and only then it is
/// the composer's.
#[test]
fn ctrl_c_goes_back_one_step_at_a_time() {
    let mut bench = Bench::open(work("back"), first_turn);
    let steps = [
        ("focus-1", Focus),
        ("tab2-1", key(Key::Tab)),
        ("cc2-1", key(Key::CtrlC)),
        ("cc3-1", key(Key::CtrlC)),
    ];
    bench.replay("busy-keys", &steps);
    assert!(!bench.panel.unmark());
}

/// Neither its name nor its lines are shown of a Turn's file that a Read rule hides.
#[test]
fn a_turns_hidden_file_is_only_counted() {
    let mut bench = Bench::open(work("hidden"), |work| {
        let mut turns = both_turns(work);
        for turn in &mut turns {
            turn.hide(|path| path.ends_with("notes.md"));
        }
        turns
    });
    bench.panel.source = Source::Turn(1);
    assert!(!bench.drawn().0.iter().any(|row| row.contains("denied")));
    bench.panel.source = Source::Turn(2);
    let (rows, _) = bench.drawn();
    assert!(
        !rows.iter().any(|row| row.contains("notes.md")),
        "{rows:#?}"
    );
    let said = "Only read-denied files changed";
    assert!(rows.iter().any(|row| row.trim() == said), "{rows:#?}");
}

/// The list of sources moves with its mark when it has more than the screen has rows.
#[test]
fn the_marked_source_is_always_seen() {
    let mut bench = Bench::open(work("sources"), |work| {
        let edited = first_turn(work).remove(0);
        let turn = |number| Turn {
            number,
            ..edited.clone()
        };
        (1..=60).map(turn).collect()
    });
    bench.does(Focus);
    bench.does(key(Key::Tab));
    for at in 0..=60 {
        assert_eq!(bench.panel.open, Some(at));
        let (rows, inverse) = bench.drawn();
        let name = match at {
            0 => "Current".to_owned(),
            at => format!("T{}", 61 - at),
        };
        let row = inverse[0][0].as_u64().unwrap() as usize;
        assert!(rows[row].ends_with(&name), "{at}: {rows:#?}");
        bench.does(key(Key::Down));
    }
    assert_eq!(bench.panel.open, Some(0));
}

/// A first reading that named only some of the files says nothing of the others, and a worktree's
/// files are not those of the repository the Session came from.
#[test]
fn files_the_first_reading_did_not_name_are_told_apart_by_their_time() {
    let mut bench = Bench::open(work("late"), |_| Vec::new());
    let named = |bench: &mut Bench, names| {
        bench.panel.first.as_mut().unwrap().1 = names;
        bench.panel.count_early();
    };
    named(&mut bench, None);
    bench.work.write("late.txt", "late\n");
    let late = std::fs::File::options()
        .write(true)
        .open(bench.work.root.join("late.txt"));
    let before = bench.panel.since - Duration::from_secs(60);
    late.unwrap().set_modified(before).unwrap();
    bench.panel.changed();
    bench.read();
    assert_eq!(bench.panel.told.files(Source::Current).len(), 1);
    assert_eq!(bench.panel.has_changes(), Some(false));

    // Had it named all, the file would not be from before the Session: only its time says so.
    named(&mut bench, Some(HashSet::new()));
    assert_eq!(bench.panel.has_changes(), Some(true));
    let other = self::work("elsewhere");
    other.write("there.txt", "there\n");
    let there = std::fs::File::options()
        .write(true)
        .open(other.root.join("there.txt"));
    there.unwrap().set_modified(before).unwrap();
    bench.work = other;
    bench.panel.changed();
    bench.read();
    assert_eq!(bench.panel.told.files(Source::Current).len(), 1);
    assert_eq!(bench.panel.has_changes(), Some(false));
}

/// Names and lines reach the screen without what a terminal would obey, and no row is wider than
/// the column.
#[test]
fn odd_names_and_lines_stay_in_their_cells() {
    use crate::domain::patch;
    use crate::domain::working_diff::{placed, Changes};
    let odd = "\u{1b}]0;title\u{7}\u{1b}[31mred\tta\rb\u{200b}\u{202e}漢字";
    let long = odd.repeat(9);
    let hunks = placed(patch::hunks("one\n", &format!("{odd}\n{long}\n")));
    let file = |path: String, before: Option<String>, body: Body| ChangedFile {
        path,
        before,
        added: 2,
        removed: 1,
        body,
        modified: None,
    };
    let lines = Body::Lines { hunks, cut: false };
    let listed = vec![
        file(format!("{odd}.txt"), None, lines.clone()),
        file(format!("{long}.txt"), Some(odd.into()), lines),
        file(format!("-{odd}"), None, Body::Untracked),
        file(format!("--{long}"), Some(long.clone()), Body::Binary),
    ];
    let files = listed.len();
    let changes = Changes {
        committed: true,
        files,
        listed,
        ..Changes::default()
    };
    let mut panel = Sidebar::new(SystemTime::now(), |_| WorkingDiff::Read(changes));
    while panel.deadline(Instant::now()).is_some() {
        panel.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    let edited = Edited::new(&patch::hunks("", "x\n"));
    let turn = Turn::new(1, &long, [(odd, &edited)].into_iter()).unwrap();
    panel.tell(vec![turn]);
    for source in [Source::Current, Source::Turn(1)] {
        panel.source = source;
        for width in [22, 48, 90] {
            let room = Room {
                width,
                rows: 200,
                ..on_nothing()
            };
            let rows = panel.drawn(&room).rows;
            assert!(rows.iter().any(|row| row.contains("red")), "{rows:#?}");
            for row in &rows {
                assert!(!row.contains(char::is_control), "{row:?}");
                assert!(!row.contains('\u{202e}'), "{row:?}");
                assert!(wrap::cells(row) <= width, "{width}: {row:?}");
            }
        }
    }
}

/// Over a question `/diff` cannot be typed, so nothing says that it closes the changes.
#[test]
fn how_to_close_is_told_only_where_it_can_be_typed() {
    let mut bench = Bench::open(work("hint"), |_| Vec::new());
    let mut room = on_nothing();
    let first = |bench: &mut Bench, room: &Room| bench.panel.drawn(room).rows[1].clone();
    let open = first(&mut bench, &room);
    room.covered = true;
    let covered = first(&mut bench, &room);
    assert!(open.contains("/diff to close"), "{open}");
    assert!(!covered.contains("/diff to close"), "{covered}");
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

/// The files of the list move with each reading. A marked one keeps its mark and loses it when it
/// goes: Enter is never about the file that stands in its place.
#[test]
fn a_mark_stays_on_its_file() {
    let mut bench = Bench::open(dirty("mark"), |_| Vec::new());
    bench.panel.cycle_base();
    bench.does(Focus);
    while bench.panel.spot != Some(Spot::Ask(0)) {
        bench.does(key(Key::Tab));
    }
    let (rows, _) = bench.drawn();
    let row = rows.iter().position(|row| row.contains("[ ask ]"));
    bench.does(Point(row.unwrap(), 114));
    assert_eq!(bench.panel.hover, Some(Spot::Ask(0)));
    bench.work.edit("a.txt", "line 3", "line three");
    bench.panel.changed();
    bench.read();
    let marks = |bench: &Bench| [bench.panel.spot, bench.panel.hover];
    assert_eq!(marks(&bench), [Some(Spot::Ask(1)); 2]);
    bench.does(key(Key::Enter));
    assert_eq!(bench.attached.take().unwrap().path, "src/lib.rs");
    bench.work.edit("src/lib.rs", "let x = 5;", "let x = 1;");
    bench.panel.changed();
    bench.read();
    assert_eq!(marks(&bench), [None; 2]);
    bench.does(key(Key::Enter));
    assert!(bench.attached.is_none());
}

/// Enter presses only what is on the screen.
#[test]
fn a_mark_that_was_scrolled_away_is_not_pressed() {
    let mut bench = Bench::open(work("away"), |work| {
        work.write("a.txt", numbered(90));
        work.edit("src/lib.rs", "let x = 1;", "let x = 5;");
        Vec::new()
    });
    bench.does(Focus);
    while bench.panel.spot != Some(Spot::Ask(0)) {
        bench.does(key(Key::Tab));
    }
    bench.does(key(Key::End));
    bench.does(key(Key::Enter));
    assert!(bench.attached.is_none());
}

/// The diff of a file from before the Session can be attached as any other.
#[test]
fn a_file_from_before_the_session_can_be_asked_about() {
    let mut bench = Bench::open(dirty("earlier"), |_| Vec::new());
    bench.does(Click(33, 80));
    assert!(bench.panel.earlier);
    let (rows, _) = bench.drawn();
    let row = rows.iter().position(|row| row.contains("[ ask ]"));
    bench.does(Click(row.unwrap(), 114));
    assert_eq!(bench.attached.take().unwrap().path, "src/lib.rs");
    bench.does(Focus);
    while bench.panel.spot != Some(Spot::Ask(0)) {
        bench.does(key(Key::Tab));
    }
    bench.does(key(Key::Enter));
    assert_eq!(bench.attached.unwrap().path, "src/lib.rs");
}

/// What the Session changed is listed and counted alone, however many files were changed before.
#[test]
fn a_crowd_from_before_the_session_is_not_its_own() {
    let work = Work::new("beside-crowd");
    let names = || (0..60).map(|at| format!("old/{at:02}.txt"));
    names().for_each(|name| work.write(&name, "old\n"));
    work.commit();
    names().for_each(|name| work.write(&name, "changed\n"));
    let mut bench = Bench::open(work, |_| Vec::new());
    assert_eq!(bench.panel.has_changes(), Some(false));
    bench.work.edit("src/lib.rs", "let x = 1;", "let x = 5;");
    bench.panel.changed();
    bench.read();
    let shows = |bench: &mut Bench, texts: &[&str]| {
        let (rows, _) = bench.drawn();
        for text in texts {
            assert!(
                rows.iter().any(|row| row.contains(text)),
                "{text}: {rows:#?}"
            );
        }
    };
    bench.rows = 80;
    let before = "+60 files edited before this session";
    shows(&mut bench, &["1 file changed +1 -1", "src/lib.rs", before]);
    bench.panel.earlier = true;
    let more = [
        "old/48.txt",
        "… 11 not shown",
        "diffs hidden above 20 files",
    ];
    shows(&mut bench, &more);
}

/// Of more files than any are listed of, those from before the Session are not its own either.
#[test]
fn more_than_can_be_listed_from_before_the_session_are_not_its_own() {
    let work = Work::new("beside-many");
    let names = || (0..=MOST_CHANGED).map(|at| format!("old/{at:03}.txt"));
    names().for_each(|name| work.write(&name, "old\n"));
    work.commit();
    names().for_each(|name| work.write(&name, "changed\n"));
    let mut bench = Bench::open(work, |_| Vec::new());
    assert_eq!(bench.panel.has_changes(), Some(false));
    let shows = |bench: &mut Bench, text: &str| {
        let (rows, _) = bench.drawn();
        assert!(
            rows.iter().any(|row| row.contains(text)),
            "{text}: {rows:#?}"
        );
    };
    shows(&mut bench, "No changes this session");
    shows(&mut bench, "+501 files edited before this session");
    bench.panel.cycle_base();
    shows(&mut bench, "501 files changed +501 -501");
    shows(&mut bench, "Too many changed files to show diff");
}

/// The folder the Session goes to can have a file of the same name.
#[test]
fn a_mark_does_not_go_to_another_folder() {
    let changed = |name: &str| {
        let work = work(name);
        work.edit("a.txt", "line 3\n", "");
        work
    };
    // The repository around the folder can also become another one, with no move of the Session.
    for moved in [true, false] {
        let mut bench = Bench::open(changed("mark-here"), |work| {
            work.edit("a.txt", "line 4\n", "");
            Vec::new()
        });
        bench.does(Focus);
        while !matches!(bench.panel.spot, Some(Spot::Ask(_))) {
            bench.does(key(Key::Tab));
        }
        bench.work = changed("mark-there");
        bench.panel.changed();
        if moved {
            bench.panel.judge(true, |_| false);
            assert!(bench.panel.told.read.is_none());
        }
        bench.read();
        assert_eq!(bench.panel.told.files(Source::Current)[0].path, "a.txt");
        assert_eq!(bench.panel.spot, None);
        bench.does(key(Key::Enter));
        assert!(bench.attached.is_none());
    }
}

/// Only what stands for a file is another one there: the open list of sources keeps its mark.
#[test]
fn an_open_list_of_sources_outlives_its_repository() {
    let mut bench = Bench::open(work("sources-here"), first_turn);
    bench.does(Focus);
    bench.does(key(Key::Tab));
    assert_eq!(bench.panel.open, Some(0));
    bench.work = dirty("sources-there");
    bench.panel.changed();
    bench.read();
    assert_eq!(bench.panel.told.changes().unwrap().root, bench.work.root);
    bench.does(key(Key::Down));
    bench.does(key(Key::Enter));
    assert_eq!(
        (bench.panel.open, bench.panel.source),
        (None, Source::Turn(1))
    );
}

/// Of a file that a Read rule hides not even the lines are counted.
#[test]
fn a_new_rule_takes_a_files_lines_from_the_counts() {
    let mut bench = Bench::open(work("rule"), |work| {
        work.edit("src/lib.rs", "let x = 1;", "let x = 5;");
        work.edit("a.txt", "line 3\n", "");
        Vec::new()
    });
    let first = |bench: &mut Bench| bench.drawn().0[1].clone();
    assert!(first(&mut bench).starts_with("2 files changed +1 -2"));
    bench.panel.judge(false, |path| path.ends_with("a.txt"));
    let (rows, _) = bench.drawn();
    assert!(rows[1].starts_with("2 files changed +1 -1"), "{rows:#?}");
    assert!(
        rows.iter().any(|row| row.contains("1 read-denied")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|row| row.contains("a.txt")), "{rows:#?}");
    // Those of a file from before the Session were not in them, and are not taken twice.
    let mut bench = Bench::open(dirty("rule-before"), |work| {
        work.edit("a.txt", "line 3\n", "");
        Vec::new()
    });
    let counted = first(&mut bench);
    assert!(counted.starts_with("1 file changed"), "{counted}");
    bench.panel.judge(false, |path| path.ends_with("lib.rs"));
    assert_eq!(first(&mut bench), counted);
}
