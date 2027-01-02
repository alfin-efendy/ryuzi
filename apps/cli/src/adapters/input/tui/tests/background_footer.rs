use super::*;
use serde_json::Value;

mod exit;

const ONE: &str =
    include_str!("../../../../../../../tests/fixtures/background/shell-turn-footer-120x40.json");
const TWO: &str =
    include_str!("../../../../../../../tests/fixtures/background/two-shells-120x40.json");
const CONTROL: &str = include_str!(
    "../../../../../../../tests/fixtures/authorization/bash-process-control-120x40.json"
);

pub(super) fn started(boot: &mut Boot, count: usize) -> (Shell<'_>, ToolRecord, Sender<()>) {
    let replies = vec![background_calls(count), text("Started.")];
    let (provider, release) = anthropic().turns(replies).gated(&["Done."]);
    let (mut shell, record) = tool_shell_with(
        boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    assert_eq!(record.ran().len(), count);
    (shell, record, release)
}

// Omit only the timed agents cell.
fn footer(fixture: &str, step: usize) -> String {
    let case: Value = serde_json::from_str(fixture).unwrap();
    let steps = case.get("steps").unwrap_or(&case["launches"][0]["steps"]);
    steps[step]["rows"]["39"]
        .as_str()
        .unwrap()
        .replace(" · ← for agents", "")
}

#[test]
fn one_idle() {
    let mut boot = Boot::default();
    let (shell, _, _) = started(&mut boot, 1);
    assert_eq!(shell.screen()[39], footer(ONE, 0));
}

/// With the agent view off the footer offers no way to it (bg-disabled-120x40.json).
#[test]
fn one_idle_with_the_agent_view_off() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    shell.conversation.turn_off_agent_view();
    let row = shell.screen()[39].clone();
    assert!(!row.contains("for agents"), "{row}");
    assert!(row.contains("↓ to manage"), "{row}");
}

#[test]
fn one_shell_after_help_model_and_effort() {
    use crate::adapters::output::catalog::Effort;
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    let config = serde_json::json!({"modelSettings": {"anthropic::anthropic-default": {
        "effortLevels": ["low", "medium", "high"], "defaultEffort": "medium"
    }}});
    let effort = Effort::from_settings(&config);
    shell.conversation = shell.conversation.with_effort(effort);
    let row = footer(ONE, 0);
    assert_eq!(shell.screen()[39], row);
    model_picker::check_panel_footers(&mut shell, &row);
}

#[test]
fn running_turn() {
    let mut boot = Boot::default();
    let (mut shell, record, _release) = started(&mut boot, 1);
    shell.enter("Wait for second turn.");
    shell.wait(|_| record.provider.requests().len() == 3);
    assert!(shell.conversation.turn_running());
    assert_eq!(shell.screen()[39], footer(ONE, 1));
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    assert_eq!(shell.composer.draft().text(), "Wait for second turn.");
    assert_eq!(shell.screen()[39], footer(ONE, 2));
}

#[test]
fn idle_draft() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    for c in "abc".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(shell.screen()[39], footer(ONE, 2));
}

#[test]
fn running_draft() {
    // shell-turn-footer coverage leaves this combination unmeasured.
    let mut boot = Boot::default();
    let (mut shell, _, _release) = started(&mut boot, 1);
    shell.enter("Wait for second turn.");
    shell.key(Key::Char('a'));
    assert!(shell.conversation.turn_running());
    assert_eq!(shell.screen()[39], "  ⏸ manual mode on");
}

#[test]
fn two_idle() {
    let mut boot = Boot::default();
    let (shell, _, _) = started(&mut boot, 2);
    assert_eq!(shell.screen()[39], footer(TWO, 0));
}

fn after_keys(count: usize, keys: &[Key]) -> String {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, count);
    for &key in keys {
        shell.key(key);
    }
    assert!(!shell.conversation.modal());
    let row = shell.screen()[39].clone();
    shell.key(Key::Char('x'));
    assert_eq!(shell.composer.draft().text(), "x");
    row
}

#[test]
fn one_down() {
    assert_eq!(after_keys(1, &[Key::Down]), footer(CONTROL, 2));
}

#[test]
fn focus_after_changing_mode() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    shell.key(Key::BackTab);
    shell.key(Key::Down);
    let prefix = "  ⏵⏵ accept edits on · ";
    let start = wrap::cells(prefix);
    let focused: Vec<_> = (start..start + 7).map(|x| (39, x)).collect();
    assert_eq!(
        shell
            .inverse()
            .into_iter()
            .filter(|&(y, _)| y == 39)
            .collect::<Vec<_>>(),
        focused
    );
    assert_eq!(
        shell.screen()[39],
        format!("{prefix}1 shell · enter to view tasks")
    );
    shell.key(Key::Enter);
    assert!(shell.conversation.modal());
}

#[test]
fn two_down() {
    assert_eq!(after_keys(2, &[Key::Down]), footer(TWO, 1));
}

#[test]
fn one_escape() {
    assert_eq!(
        after_keys(1, &[Key::Down, Key::Enter, Key::Esc]),
        footer(CONTROL, 4)
    );
}

#[test]
fn two_escape() {
    assert_eq!(
        after_keys(2, &[Key::Down, Key::Enter, Key::Esc]),
        footer(TWO, 6)
    );
}

#[test]
fn completed() {
    // background/shell-completion and shell-output both point to this step.
    let cycle = include_str!(
        "../../../../../../../tests/fixtures/authorization/mode-cycle-no-auto-120x40.json"
    );
    let completion =
        include_str!("../../../../../../../tests/fixtures/background/shell-completion-120x40.json");
    let mut boot = Boot::default();
    let (mut shell, record, steps) = replay(&mut boot, completion);
    record.end_task(TASK, 0);
    shell.tick(Instant::now());
    shell.wait(|s| !s.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[39], footer(cycle, 7));
    assert_eq!(screen[14], steps[1]["rows"]["14"]);
    assert_eq!(screen[16], steps[1]["rows"]["16"]);
    assert!(!screen[12].contains("still running"));
}

const EMPTY: &str = include_str!(
    "../../../../../../../tests/fixtures/background/shell-no-output-and-stop-120x40.json"
);
const OUTPUT: &str =
    include_str!("../../../../../../../tests/fixtures/background/shell-output-120x40.json");

fn expand(text: &str) -> String {
    let python = format!("D:/{}python.exe", "p".repeat(38));
    text.replace("{pythonPrefix}", &python[..48])
        .replace("{pythonFwd}", &python)
        .replace("{python}", &python)
        .replace("{homeFwd}", &"h".repeat(62))
        .replace("{boxRule}", &"─".repeat(120))
        .replace("{ruleFullWidth}", &"─".repeat(120))
        .replace("{boxRule114}", &"─".repeat(114))
        .replace("{padTo117}", &" ".repeat(104))
        .replace("{spaces114}", &" ".repeat(114))
        .replace("{seconds}", "0")
        .replace("{rule120}", &"─".repeat(120))
        .replace("{pad12}", &" ".repeat(12))
        .replace("{pad103}", &" ".repeat(103))
}

fn replay<'a>(boot: &'a mut Boot, fixture: &str) -> (Shell<'a>, ToolRecord, Value) {
    let case: Value = serde_json::from_str(fixture).unwrap();
    let launch = case.get("launches").map_or(&case, |runs| &runs[0]);
    let first = &launch["provider"]["scripts"][0];
    let calls = match fixture {
        EMPTY => vec![&launch["provider"]["replies"][0]],
        TWO => first["toolUses"].as_array().unwrap().iter().collect(),
        _ => vec![&first["toolUse"]],
    };
    let calls = calls
        .into_iter()
        .map(|call| {
            let mut input = call["input"].as_object().unwrap().clone();
            input["command"] = expand(input["command"].as_str().unwrap()).into();
            Content::ToolUse(ToolUse {
                id: call["id"].as_str().unwrap().into(),
                name: "Bash".into(),
                input,
            })
        })
        .collect();
    let steps = &launch["steps"];
    let reply = steps[0]["rows"]["10"]
        .as_str()
        .unwrap()
        .trim_start_matches("● ");
    let mut turns = vec![calls, text(reply)];
    if let Some(next) = launch["provider"]["scripts"][2]["text"].as_str() {
        turns.push(text(next));
    }
    let (mut shell, record) = tool_shell(boot, turns, allow_bash(), None);
    shell.prompt(
        steps[0]["rows"]["6"]
            .as_str()
            .unwrap()
            .trim_start_matches("❯ "),
    );
    (shell, record, steps.clone())
}

fn check(screen: &[String], rows: &Value) {
    for (index, template) in rows.as_object().unwrap() {
        let mut actual = screen[index.parse::<usize>().unwrap()].clone();
        let mut expected = expand(template.as_str().unwrap());
        if expected.contains("{clock}") {
            let (_, end) = actual.split_once(" · done ").unwrap();
            let clock = end.split(" · ").next().unwrap().to_owned();
            expected = expected
                .replace("{pastVerb}", "Worked")
                .replace("{clock}", &clock);
            // The recorded Turn took under a second; a loaded machine can take one more. The
            // seconds are the Turn's own time, not what the row is checked for.
            let seconds = |row: &str| {
                let (head, rest) = row.split_once("Worked for ")?;
                let (_, tail) = rest.split_once("s · done ")?;
                Some(format!("{head}Worked for {{n}}s · done {tail}"))
            };
            if let (Some(got), Some(want)) = (seconds(&actual), seconds(&expected)) {
                actual = got;
                expected = want;
            }
        }
        assert_eq!(actual, expected, "row {index}");
    }
}

#[test]
fn one_enter() {
    let case: Value = serde_json::from_str(CONTROL).unwrap();
    let steps = &case["steps"];
    let rows = &steps[3]["rows"];
    let mut boot = Boot::default();
    let mut calls = background_calls(1);
    if let Content::ToolUse(call) = &mut calls[0] {
        call.input["command"] = rows["22"].as_str().unwrap()[12..].into();
        call.input["description"] = rows["17"].as_str().unwrap().trim().into();
    }
    let (mut shell, record) =
        tool_shell(&mut boot, vec![calls, text("Moved.")], allow_bash(), None);
    shell.prompt(steps[0]["input"]["text"].as_str().unwrap());
    put_file(&record.files, Path::new(TASK_FILE), b"c08-start\n");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    // The runtime on the screen is that of the time given here, not of the computer's clock.
    shell.tick(shell.conversation.command_started(0));
    check(&shell.screen(), rows);
    for _ in 0..2 {
        shell.key(Key::Esc);
        assert_eq!(shell.screen()[39], footer(CONTROL, 4));
    }
}

fn two_at<'a>(boot: &'a mut Boot, step: usize) -> (Shell<'a>, ToolRecord, Value) {
    let (mut shell, record, steps) = replay(boot, TWO);
    for &key in &[Key::Down, Key::Enter, Key::Down, Key::Enter, Key::Left][..step] {
        shell.key(key);
    }
    (shell, record, steps)
}

fn list_rows(steps: &Value) -> Value {
    let mut rows = steps[2]["rows"].clone();
    // Omit the x cell from two-shells-120x40.json because x does nothing in the list.
    rows["39"] = rows["39"]
        .as_str()
        .unwrap()
        .replace(" · x to stop", "")
        .into();
    rows
}

#[test]
fn open_list() {
    let mut boot = Boot::default();
    let (shell, _, steps) = two_at(&mut boot, 2);
    check(&shell.screen(), &list_rows(&steps));
}

#[test]
fn list_up() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = two_at(&mut boot, 2);
    let first = shell.screen();
    shell.key(Key::Down);
    for _ in 0..2 {
        shell.key(Key::Up);
        assert_eq!(shell.screen(), first);
    }
}

#[test]
fn detail_enter_and_space() {
    for key in [Key::Enter, Key::Char(' ')] {
        assert_eq!(
            after_keys(1, &[Key::Down, Key::Enter, key]),
            footer(CONTROL, 4)
        );
        assert_eq!(
            after_keys(2, &[Key::Down, Key::Enter, Key::Enter, key]),
            footer(TWO, 6)
        );
    }
}

#[test]
fn detail_left_one_shell() {
    assert_eq!(
        after_keys(1, &[Key::Down, Key::Enter, Key::Left]),
        footer(CONTROL, 4)
    );
}

#[test]
fn list_x() {
    let mut boot = Boot::default();
    let (mut shell, record, _) = two_at(&mut boot, 2);
    let before = shell.screen();
    shell.key(Key::Char('x'));
    assert!(record.ended.lock().unwrap().is_empty());
    assert_eq!(shell.screen(), before);
    assert_eq!(
        before[39],
        "  ↑/↓ to navigate · Enter to view · Esc to close"
    );
}

#[test]
fn down_second() {
    let mut boot = Boot::default();
    let (shell, _, steps) = two_at(&mut boot, 3);
    check(&shell.screen(), &steps[3]["rows"]);
}

#[test]
fn open_second() {
    let mut boot = Boot::default();
    let (mut shell, _, steps) = two_at(&mut boot, 4);
    let started = shell.conversation.command_started(1);
    shell.tick(started + Duration::from_secs(10));
    let screen = shell.screen();
    check(&screen, &steps[4]["rows"]);
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    for (to, from) in [(30, "18"), (32, "20"), (36, "24"), (39, "39")] {
        assert_eq!(screen[to], control["steps"][3]["rows"][from]);
    }
}

#[test]
fn go_back() {
    let mut boot = Boot::default();
    let (mut shell, _, steps) = two_at(&mut boot, 5);
    let mut list = list_rows(&steps);
    for row in ["34", "35"] {
        list[row] = steps[3]["rows"][row].clone();
    }
    check(&shell.screen(), &list);
    for _ in 0..2 {
        shell.key(Key::Esc);
        check(&shell.screen(), &steps[6]["rows"]);
    }
}

#[test]
fn selected_shell_only() {
    let mut boot = Boot::default();
    let (mut shell, record, _) = two_at(&mut boot, 4);
    shell.key(Key::Char('x'));
    assert_eq!(*record.ended.lock().unwrap(), [(TASK.into(), 1)]);
    assert_eq!(shell.screen()[39], footer(ONE, 0));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_eq!(shell.screen()[29], "  Sleep B 40s");
}

fn ticker(step: usize, seconds: u64) {
    let mut boot = Boot::default();
    let (mut shell, record, steps) = replay(&mut boot, OUTPUT);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let started = shell.conversation.command_started(0);
    for elapsed in [10, seconds] {
        let output: String = (1..=elapsed + 1)
            .map(|i| format!("BG_LINE_{i:02}\r\n"))
            .collect();
        put_file(&record.files, Path::new(TASK_FILE), output.as_bytes());
        shell.tick(started + Duration::from_secs(elapsed));
    }
    let screen = shell.screen();
    check(&screen, &steps[step]["rows"]);
    assert_eq!(screen[37], steps[2]["rows"]["37"]);
    shell.key(Key::Esc);
    check(&shell.screen(), &steps[4]["rows"]);
    assert_eq!(shell.screen()[39], footer(CONTROL, 4));
}

#[test]
fn open_view() {
    ticker(2, 10);
}

#[test]
fn after_5s_more() {
    ticker(3, 16);
}

#[test]
fn open_entry() {
    let mut boot = Boot::default();
    let (mut shell, _, steps) = replay(&mut boot, EMPTY);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let started = shell.conversation.command_started(0);
    shell.tick(started + Duration::from_secs(7));
    check(&shell.screen(), &steps[2]["rows"]);
    assert_eq!(shell.screen()[39], footer(CONTROL, 3));
}

#[test]
fn focus_count() {
    let mut boot = Boot::default();
    let (mut shell, _, steps) = replay(&mut boot, EMPTY);
    shell.key(Key::Down);
    let (_, frame) = shell.frame(None, 120, 40);
    let (_, inverse) = view::tests::drawn(&frame, 120, 40);
    let span = &steps[1]["inverse"][0];
    let cells = span[1].as_u64().unwrap()..span[2].as_u64().unwrap();
    assert_eq!(inverse, cells.map(|x| (39, x as usize)).collect::<Vec<_>>());
}

#[test]
fn stop_task() {
    let mut boot = Boot::default();
    let (mut shell, record, steps) = replay(&mut boot, EMPTY);
    assert!(shell.screen()[12].ends_with(" · 1 shell still running"));
    for key in [Key::Down, Key::Enter, Key::Char('x')] {
        shell.key(key);
    }
    check(&shell.screen(), &steps[3]["rows"]);
    shell.tick(Instant::now());
    for _ in 0..2 {
        shell.key(Key::Esc);
        shell
            .composer
            .idle_until(Instant::now() + Duration::from_secs(1));
        check(&shell.screen(), &steps[4]["rows"]);
    }
    assert_eq!(record.provider.requests().len(), 2);
}

/// What each completion row among `rows` ends with of what still runs.
fn tails(rows: &[String]) -> Vec<Option<&str>> {
    let rows = rows.iter().filter(|row| row.starts_with("✻ Worked for "));
    rows.map(|row| {
        let (_, tail) = row.rsplit_once(" · ")?;
        tail.strip_suffix(" still running")
    })
    .collect()
}

/// Several shells are counted in the completion row too (two-shells-120x40.json, turn1;
/// exit-dialog-kinds-120x40.json, long-words), and the row follows the count: stopping one leaves
/// the other, as one of two moved calls does (mcp-move-servers-120x40.json, stdio-stop-one; not
/// recorded with shells).
#[test]
fn the_completion_row_counts_down_the_shells() {
    let mut boot = Boot::default();
    let (mut shell, _, steps) = replay(&mut boot, TWO);
    let recorded = steps[0]["rows"]["12"].as_str().unwrap();
    let recorded = recorded.replace("Sautéed", "Worked");
    check(&shell.screen(), &serde_json::json!({"12": recorded}));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_eq!(tails(&shell.screen()), [Some("2 shells")]);
    shell.key(Key::Enter);
    shell.key(Key::Char('x'));
    assert_eq!(tails(&shell.screen()), [Some("1 shell")]);
    shell.enter("/tasks");
    shell.key(Key::Char('x'));
    assert_eq!(tails(&shell.screen()), [None]);
}

/// What runs is counted at every poll and frame: only a count that changed has the transcript laid
/// out again.
#[test]
fn an_unchanged_count_keeps_the_layout() {
    let mut boot = Boot::default();
    let (mut shell, ..) = replay(&mut boot, TWO);
    shell.screen();
    let layouts = view::LAYOUTS.get();
    for letter in "abc".chars() {
        shell.key(Key::Char(letter));
        shell.tick(Instant::now());
        assert_eq!(tails(&shell.screen()), [Some("2 shells")]);
    }
    assert_eq!(view::LAYOUTS.get() - layouts, 0);
}

/// Only a completion row that nothing follows counts what runs: a later prompt takes the count
/// from it (shell-turn-footer-120x40.json, turn-running), a prompt taken back gives it back, and
/// the later Turn's own row counts the shell that an earlier Turn started (idle-draft;
/// exit-dialog-kinds-120x40.json, busy-slash-stay and busy-queued-stay).
#[test]
fn only_the_last_completion_row_counts_what_runs() {
    let mut boot = Boot::default();
    let (mut shell, record, release) = started(&mut boot, 1);
    assert_eq!(tails(&shell.screen()), [Some("1 shell")]);
    shell.enter("Wait for second turn.");
    assert_eq!(tails(&shell.screen()), [None]);
    shell.wait(|_| record.provider.requests().len() == 3);
    assert_eq!(tails(&shell.screen()), [None]);
    shell.key(Key::Esc);
    assert_eq!(tails(&shell.screen()), [Some("1 shell")]);
    drop(release);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(tails(&shell.screen()), [None, Some("1 shell")]);
    // A job's Turn shows no prompt: its row takes nothing away, its interruption does.
    let fired = view::Entry::Row("∷ Running scheduled task (Jan 1 9:00am)".into());
    shell.transcript.push(fired);
    shell.tick(Instant::now());
    assert_eq!(tails(&shell.screen()), [None, Some("1 shell")]);
    let interrupted = format!("∷ {}", conversation::INTERRUPTION);
    shell.transcript.push(view::Entry::Row(interrupted));
    shell.tick(Instant::now());
    assert_eq!(tails(&shell.screen()), [None, None]);
}

/// The rows the classic renderer wrote, with what it can still redraw at their end.
pub(super) struct Printed {
    drawing: Drawing,
    size: (usize, usize),
    pub(super) rows: Vec<String>,
}

impl Printed {
    pub(super) fn new(shell: &mut Shell) -> Self {
        shell.composer.set_renderer(Renderer::Classic);
        shell.conversation.set_classic(true);
        shell.transcript.print_to(0);
        let drawing = Drawing {
            screen: Screen::Classic(0),
            message: None,
            shown: None,
        };
        Self {
            drawing,
            size: (WIDTH, HEIGHT),
            rows: Vec::new(),
        }
    }

    /// Draws `shell` and returns what its completion rows end with.
    pub(super) fn draw(&mut self, shell: &mut Shell) -> Vec<Option<&str>> {
        let (size, all) = (self.size, &mut self.rows);
        let write = |drawn: &mut usize, printed: &[String], rows: &[String]| {
            all.truncate(all.len() - *drawn);
            all.extend(printed.iter().chain(rows).cloned());
            // What is above the screen is out of the next draw's reach.
            assert!(rows.len() < size.1, "{rows:#?}");
            *drawn = rows.len();
            Ok(())
        };
        let drawn = shell.draw_with(&mut self.drawing, || Ok(size), write);
        drawn.unwrap();
        tails(&self.rows)
    }

    /// Draws `shell`, whose entries were changed in a way that no frame shows.
    pub(super) fn redraw(&mut self, shell: &mut Shell) {
        self.drawing.shown = None;
        self.draw(shell);
    }

    pub(super) fn count(&self, row: &str) -> usize {
        let shown = self.rows.iter().filter(|shown| shown.contains(row));
        shown.count()
    }
}

/// The classic renderer redraws the count of its last completion row, above `/exit` too while the
/// question is open (exit-dialog-kinds-120x40.json, classic-idle), and prints each entry once.
#[test]
fn the_classic_completion_row_follows_the_count() {
    let mut boot = Boot::default();
    let (mut shell, _, _release) = started(&mut boot, 2);
    let mut screen = Printed::new(&mut shell);
    assert_eq!(screen.draw(&mut shell), [Some("2 shells")]);
    shell.enter("/tasks");
    assert_eq!(screen.draw(&mut shell), [Some("2 shells")]);
    shell.key(Key::Enter);
    shell.key(Key::Char('x'));
    assert_eq!(screen.draw(&mut shell), [Some("1 shell")]);
    assert_eq!(shell.enter("/exit").last(), Some(&Effect::Exit));
    assert!(shell.leave(Some("/exit".into()), WIDTH).is_none());
    assert_eq!(screen.draw(&mut shell), [Some("1 shell")]);
    assert_eq!(screen.count("❯ /exit"), 1);
    shell.key(Key::Esc);
    assert_eq!(screen.draw(&mut shell), [None]);
    assert_eq!(screen.count("❯ /exit"), 1);
    assert_eq!(screen.count("● Started."), 1);
    shell.enter("Wait for second turn.");
    assert_eq!(screen.draw(&mut shell), [None]);
    assert_eq!(screen.count("❯ /exit"), 1);
}

/// A command typed in shell mode is not under the completion row yet while it runs: the row keeps
/// its count (exit-dialog-kinds-120x40.json, shell-mode), also once the command was stopped
/// (shell-mode-ctrlc, press-c-asked-1), in the classic renderer too. One that ended follows it.
#[test]
fn a_running_shell_mode_command_leaves_the_count() {
    for classic in [false, true] {
        let mut boot = Boot::default();
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let turns = vec![background_calls(1), text("Started."), text("Seen.")];
        let held = Some(("wait", release.clone()));
        let (mut shell, record) = tool_shell(&mut boot, turns, allow_bash(), held);
        shell.prompt("Start background work.");
        let mut printed = classic.then(|| Printed::new(&mut shell));
        let mut shown = |shell: &mut Shell| match &mut printed {
            Some(printed) => {
                printed.draw(shell);
                printed.rows.clone()
            }
            None => shell.screen(),
        };
        let typed = |rows: &[String]| rows.iter().filter(|row| *row == "! wait").count();
        assert_eq!(tails(&shown(&mut shell)), [Some("1 shell")]);
        for runs in [2, 3] {
            shell.key(Key::Char('!'));
            shell.enter("wait");
            shell.wait(|_| record.ran().len() == runs);
            let rows = shown(&mut shell);
            assert_eq!(tails(&rows), [Some("1 shell")], "classic {classic}");
            assert_eq!(typed(&rows), 1);
            // Polled within the same second its row stays, and with it the layout.
            let now = Instant::now();
            shell.tick(now);
            let revisions = shell.transcript.revisions().to_vec();
            shell.tick(now);
            assert_eq!(shell.transcript.revisions(), revisions, "classic {classic}");
            if runs == 2 {
                shell.key(Key::Esc);
                shell.wait(|shell| !shell.conversation.busy());
                let rows = shown(&mut shell);
                assert_eq!(tails(&rows), [Some("1 shell")], "classic {classic}");
                for _ in 0.."wait".len() + 1 {
                    shell.key(Key::Backspace);
                }
            }
        }
        release.store(true, std::sync::atomic::Ordering::SeqCst);
        shell.wait(|shell| !shell.conversation.busy());
        let rows = shown(&mut shell);
        assert_eq!(tails(&rows)[0], None, "classic {classic}");
        assert_eq!(typed(&rows), 1, "classic {classic}");
    }
}

/// A completion row with no room above the classic frame is printed for good, so without a count
/// that would go stale.
#[test]
fn a_classic_completion_row_out_of_reach_names_no_count() {
    let mut boot = Boot::default();
    let (mut shell, _, _release) = started(&mut boot, 1);
    let mut screen = Printed::new(&mut shell);
    screen.size.1 = 6;
    assert_eq!(screen.draw(&mut shell), [None]);
    screen.size.1 = HEIGHT;
    shell.key(Key::Char('a'));
    assert_eq!(screen.draw(&mut shell), [None]);
}

/// The Model's TaskStop in a later Turn, of the background command an earlier Turn started, is
/// shown as the panel's stop is (stop_task above): while the Turn still runs, no shell is left in
/// the footer nor to manage, and the earlier Turn's completion row loses its tail; the stopped
/// command sends no notification.
#[test]
fn task_stop_in_a_later_turn() {
    let mut boot = Boot::default();
    let mut input = serde_json::Map::new();
    input.insert("task_id".into(), TASK.into());
    let stop = Content::ToolUse(ToolUse {
        id: "stop".into(),
        name: "TaskStop".into(),
        input,
    });
    let replies = vec![background_calls(1), text("Started."), vec![stop]];
    let (provider, release) = anthropic().turns(replies).gated(&["Stopped."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    let tail = |shell: &Shell<'_>| {
        shell.screen().iter().any(|row| {
            row.starts_with("✻ Worked for ") && row.ends_with(" · 1 shell still running")
        })
    };
    assert!(tail(&shell));
    shell.enter("Stop it.");
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.tick(Instant::now());
    assert!(shell.conversation.turn_running());
    assert!(!tail(&shell));
    let none = footer(ONE, 1)
        .replace(" · 1 shell", "")
        .replace(" · ↓ to manage", "");
    assert_eq!(shell.screen()[39], none);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[39], none);
    assert!(!shell.conversation.modal());
    // The held reply's text, its block's end and its message's end follow.
    drop(release);
    shell.wait(|s| !s.conversation.busy());
    // The tick that would start a notification Turn, as after any Turn.
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
    let screen = shell.screen();
    assert!(screen.iter().any(|row| row == "● Stopped."));
    assert!(!screen.iter().any(|row| row.contains("still running")));
    assert!(!screen[39].contains(" shell"));
    assert_eq!(record.provider.requests().len(), 4);
}

/// The Model's TaskStop for the only background command, which ended during the Turn before the
/// stop reached it, finds no task (bk-stop-ended-print.json); the end it took up is still to be
/// notified. Returns the shell once that Turn has ended, before any tick after it.
fn stop_after_the_end(boot: &mut Boot) -> (Shell<'_>, ToolRecord) {
    let mut input = serde_json::Map::new();
    input.insert("task_id".into(), TASK.into());
    let stop = Content::ToolUse(ToolUse {
        id: "stop".into(),
        name: "TaskStop".into(),
        input,
    });
    let replies = vec![
        background_calls(1),
        text("Started."),
        vec![stop],
        text("Not found."),
        text("Noted."),
    ];
    let (mut shell, record) = tool_shell_with(
        boot,
        anthropic().turns(replies).shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    assert!(still_running(&shell));
    record.end_task(TASK, 0);
    shell.enter("Stop it.");
    shell.wait(|s| !s.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    let results = format!("{:?}", requests[3].messages.last().unwrap());
    assert!(results.contains(&format!("No task found with ID: {TASK}")));
    assert!(!results.contains("task-notification"));
    (shell, record)
}

/// Whether a completion row on screen still has the tail of one running shell.
fn still_running(shell: &Shell<'_>) -> bool {
    shell
        .screen()
        .iter()
        .any(|row| row.starts_with("✻ Worked for ") && row.ends_with(" · 1 shell still running"))
}

/// The end a TaskStop's lookup took up starts its notification Turn without a key: the shell
/// keeps polling for it, the next tick sends it, and the earlier row loses its tail.
#[test]
fn a_queued_notification_starts_its_turn() {
    let mut boot = Boot::default();
    let (mut shell, record) = stop_after_the_end(&mut boot);
    assert!(shell.conversation.deadline(Instant::now()).is_some());
    shell.tick(Instant::now());
    assert!(shell.conversation.turn_running());
    assert!(!still_running(&shell));
    shell.wait(|s| !s.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5);
    let notification = format!("{:?}", requests[4].messages.last().unwrap());
    assert!(notification.contains(&format!("<task-id>{TASK}</task-id>")));
    let screen = shell.screen();
    assert!(screen.iter().any(|row| row == "● Noted."));
    assert!(!screen.iter().any(|row| row.contains("still running")));
    assert!(!screen[39].contains(" shell"));
}

/// Before the queued notification has started its Turn, a Session switch is refused, as for any
/// ended command whose notification is still to come; once it has, the switch is allowed.
#[test]
fn a_queued_notification_holds_the_session() {
    let mut boot = Boot::default();
    let (mut shell, _) = stop_after_the_end(&mut boot);
    assert!(!shell.conversation.can_resume());
    assert!(!shell.can_resume());
    shell.tick(Instant::now());
    shell.wait(|s| !s.conversation.busy());
    shell.wait(|s| s.can_resume());
}

/// An Esc between the Model's stop and its result, with a prompt waiting, which cuts the result:
/// the stop happened, so no shell is left in the footer nor to manage, and the earlier row loses
/// its tail, while the stopped Turn's thread still holds the Actions and after it has let them go.
#[test]
fn escape_after_a_task_stop() {
    let mut boot = Boot::default();
    let mut input = serde_json::Map::new();
    input.insert("task_id".into(), TASK.into());
    let stop = Content::ToolUse(ToolUse {
        id: "stop".into(),
        name: "TaskStop".into(),
        input,
    });
    let replies = vec![
        background_calls(1),
        text("Started."),
        vec![stop],
        text("Next."),
    ];
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().turns(replies).shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    assert!(still_running(&shell));
    let steps = shell.conversation.hold_steps();
    shell.enter("Stop it.");
    let running = at_step(&steps, ToolStep::Running);
    drop(steps);
    shell.enter("next");
    // Hold the stop's result before it begins.
    let (entered, paused) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    shell.conversation.pause_file(
        release.clone(),
        crate::application::tools::FilePause {
            inside: true,
            entered,
            resume,
        },
    );
    running.send(()).unwrap();
    paused.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(*record.ended.lock().unwrap(), [(TASK.into(), 1)]);
    // The waiting prompt replaces the Turn, whose thread is still held.
    shell.key(Key::Esc);
    assert!(shell.queue.is_empty());
    let shown = |shell: &mut Shell<'_>| {
        assert!(!still_running(shell));
        let screen = shell.screen();
        assert!(!screen[39].contains(" shell"), "{:?}", screen[39]);
        assert!(!screen[39].contains("to manage"), "{:?}", screen[39]);
        shell.key(Key::Down);
        assert!(!shell.conversation.modal());
        assert!(!shell.screen()[39].contains(" shell"));
    };
    shown(&mut shell);
    let _ = release.send(());
    shell.wait(|s| !s.conversation.busy());
    shell.tick(Instant::now());
    shell.wait(|s| s.can_resume());
    assert!(shell.screen().iter().any(|row| row == "● Next."));
    shown(&mut shell);
    // The waiting prompt's request, and no notification of the stopped command.
    assert_eq!(record.provider.requests().len(), 4);
}

#[test]
fn focus_escape() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    for key in [Key::Esc, Key::Down, Key::Esc] {
        shell.key(key);
    }
    assert_eq!(shell.screen()[39], footer(CONTROL, 7));
}

#[test]
fn no_shell() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
    let case: Value = serde_json::from_str(EMPTY).unwrap();
    let steps = &case["negativePaths"][0]["screens"];
    for (step, key) in [(1, Key::Down), (2, Key::Enter), (3, Key::Char('x'))] {
        shell.key(key);
        assert_eq!(
            shell.screen()[39],
            steps[step]["rows"]["39"]
                .as_str()
                .unwrap()
                .replace(" · ← for agents", "")
        );
    }
    check(&shell.screen(), &steps[3]["rows"]);
}

#[test]
fn draft_history_and_submit() {
    let mut boot = Boot::default();
    let (mut shell, _, release) = started(&mut boot, 1);
    shell.key(Key::Down);
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "Start background work.");
    shell.key(Key::Down);
    assert!(shell.composer.draft().is_empty());
    shell.key(Key::Char('a'));
    shell.key(Key::Down);
    assert_eq!(shell.composer.draft().text(), "a");
    shell.key(Key::Enter);
    assert!(shell.conversation.turn_running());
    release.send(()).unwrap();
}

/// The row of `screen` after the step `after` of the case `name` of
/// fixtures/background/second-interrupt-120x40.json.
fn interrupted_row(name: &str, after: &str, row: usize) -> String {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/second-interrupt-120x40.json"
    ))
    .unwrap();
    let case = (fixture["cases"].as_array().unwrap().iter())
        .find(|case| case["name"] == name)
        .unwrap();
    let step = (case["steps"].as_array().unwrap().iter())
        .find(|step| step["after"] == after)
        .unwrap();
    let row = step["rows"][row.to_string()].as_str().unwrap();
    row.replace("Claude", "Ryuzi")
}

/// fixtures/background/second-interrupt-120x40.json, notified-pair and notified-bash-escape: Ctrl+C
/// or Escape on a notification Turn of which nothing has arrived stops it with the interruption
/// row, as any Turn, and arms no exit; the next Ctrl+C is a first press. What the Turn was told
/// stays in the conversation.
#[test]
fn a_ctrl_c_or_escape_stops_a_notification_turn_before_its_reply() {
    for key in [Key::CtrlC, Key::Esc] {
        let mut boot = Boot::default();
        let (provider, release) = anthropic().gated(&["Late."]);
        let provider = provider
            .turns(vec![background_calls(1), text("Started.")])
            .shared();
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider,
            allow_bash(),
            None,
            read_places(),
            vec![],
            true,
        );
        shell.prompt("Start background work.");
        record.end_task(TASK, 0);
        // The notification Turn's reply is past the turns, so it waits at the gate.
        shell.wait(|s| s.conversation.turn_running() && record.provider.requests().len() == 3);
        let at = Instant::now();
        let effects = shell.input(Input::Key(key), at, WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{key:?}: {effects:?}");
        assert!(!shell.conversation.turn_running(), "{key:?}");
        let screen = shell.screen();
        let row = interrupted_row("notified-pair", "pair", 17);
        assert!(screen.contains(&row), "{key:?}: {screen:?}");
        assert!(
            screen.iter().any(|row| row == "❯ Start background work."),
            "{key:?}: {screen:?}"
        );
        let hint = interrupted_row("notified-pair", "pair", 39);
        assert!(!screen.contains(&hint), "{key:?}: {screen:?}");
        let second = at + Duration::from_millis(300);
        let effects = shell.input(Input::Key(Key::CtrlC), second, WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{key:?}: {effects:?}");
        assert_eq!(shell.screen()[39], hint, "{key:?}");

        drop(release);
        shell.prompt("Next.");
        let requests = record.provider.requests();
        let sent = format!("{:?}", requests[3].messages);
        assert!(
            sent.contains(&format!("<task-id>{TASK}</task-id>")),
            "{key:?}: {sent}"
        );
        assert!(
            sent.contains("[Request interrupted by user]"),
            "{key:?}: {sent}"
        );
    }
}

const MONITOR: &str =
    include_str!("../../../../../../../tests/fixtures/background/bg-monitor-tty-120x40.json");
const KINDS: &str =
    include_str!("../../../../../../../tests/fixtures/background/exit-dialog-kinds-120x40.json");

fn monitor_call(id: &str) -> Content {
    let input = serde_json::json!({"command": "sleep 300", "description": "Watch the log"});
    tool_call(id, "Monitor", input)
}

/// A shell that runs commands and Monitors unasked.
pub(super) fn monitoring<'a>(boot: &'a mut Boot, provider: Recording) -> (Shell<'a>, ToolRecord) {
    let launch = permission::Launch {
        allow: ["Bash", "Monitor"].map(|r| Rule::parse(r).unwrap()).into(),
        ..permission::Launch::default()
    };
    let policy = Policy::new(&launch, &[], true);
    let places = read_places();
    tool_shell_with(boot, provider.shared(), policy, None, places, vec![], true)
}

/// The end of the completion row on screen from what ran on, none without one.
fn tail(shell: &Shell<'_>) -> Option<String> {
    let screen = shell.screen();
    let row = screen.iter().find(|row| row.starts_with("✻ Worked for "))?;
    let at = row.rfind(" · ")?;
    let tail = &row[at..];
    tail.ends_with(" still running").then(|| tail.to_owned())
}

/// F12 R30: a running Monitor is counted as one, not as a shell, while its Turn runs
/// (bg-monitor-tty-120x40.json, MON_T1) and after it, where the completion row counts it too
/// (exit-dialog-kinds-120x40.json, monitor); both go once it ended.
#[test]
fn a_monitor_is_counted_as_one() {
    let mut boot = Boot::default();
    let turns = vec![vec![monitor_call("m")]];
    let (provider, release) = anthropic().turns(turns).gated(&["Watching."]);
    let (mut shell, record) = monitoring(&mut boot, provider);
    shell.enter("Watch it.");
    shell.wait(|_| record.provider.requests().len() == 2);
    shell.tick(Instant::now());
    let recorded = footer(MONITOR, 6);
    assert!(recorded.contains(" · 1 monitor · "));
    assert_eq!(shell.screen()[39], recorded);
    drop(release);
    shell.wait(|s| !s.conversation.busy());
    let kinds: Value = serde_json::from_str(KINDS).unwrap();
    let cases = kinds["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == "monitor").unwrap();
    let rows = case["screens"][1]["rows"].as_array().unwrap();
    let row = |at: usize| {
        rows.iter().find(|row| row[0] == at).unwrap()[1]
            .as_str()
            .unwrap()
    };
    assert_eq!(shell.screen()[39], row(39));
    let left = tail(&shell).unwrap();
    assert_eq!(left, " · 1 monitor still running");
    assert!(row(13).ends_with(&left));
    shell.key(Key::Down);
    let focused = shell.screen()[39].clone();
    assert!(
        focused.ends_with(" · 1 monitor · enter to view tasks"),
        "{focused}"
    );
    for key in [Key::Enter, Key::Char('x')] {
        shell.key(key);
    }
    assert_eq!(tail(&shell), None);
    assert!(!shell.screen()[39].contains("monitor"));
}

/// A Monitor that ends while its Turn runs leaves the footer at once (bg-monitor-tty-120x40.json,
/// MON_T2), and a shell does too.
#[test]
fn a_task_that_ends_within_its_turn_leaves_the_footer() {
    for call in [monitor_call("m"), background_calls(1).remove(0)] {
        let mut boot = Boot::default();
        let turns = vec![vec![call]];
        let (provider, _release) = anthropic().turns(turns).gated(&["Started."]);
        let (mut shell, record) = monitoring(&mut boot, provider);
        shell.enter("Start it.");
        shell.wait(|_| record.provider.requests().len() == 2);
        assert!(shell.screen()[39].contains(" · 1 "));
        record.end_task(TASK, 0);
        shell.tick(Instant::now());
        assert_eq!(shell.screen()[39], footer(MONITOR, 8));
    }
}

/// Commands and Monitors are named beside each other (exit-dialog-kinds-120x40.json, move-mix; the
/// plurals chunk-jg1bzv5f.js, `LAn`, read from source).
/// The completion row loses the count once the Turn that tells of an end follows it, as with one of
/// several moved calls (bg-mcp-task-tty-120x40.json, two).
#[test]
fn monitors_are_counted_beside_the_shells() {
    for (shells, monitors, said) in [
        (1, 1, "1 shell, 1 monitor"),
        (2, 1, "2 shells, 1 monitor"),
        (1, 2, "1 shell, 2 monitors"),
        (0, 2, "2 monitors"),
    ] {
        let mut boot = Boot::default();
        let mut calls = background_calls(shells);
        calls.extend((0..monitors).map(|i| monitor_call(&format!("m{i}"))));
        let provider = anthropic().turns(vec![calls, text("Started."), text("Noted.")]);
        let (mut shell, record) = monitoring(&mut boot, provider);
        shell.prompt("Start background work.");
        let row = format!("  ⏸ manual mode on · {said} · ↓ to manage");
        assert_eq!(shell.screen()[39], row);
        assert_eq!(tail(&shell), Some(format!(" · {said} still running")));
        record.end_task(TASK, 0);
        shell.tick(Instant::now());
        shell.wait(|s| !s.conversation.busy());
        let screen = shell.screen();
        let first = screen.iter().find(|row| row.starts_with("✻ Worked for "));
        assert!(!first.unwrap().ends_with(" still running"), "{screen:#?}");
    }
}

/// A task that ended while its Turn ran is not counted as the Turn completes, before the Model is
/// told of its end (bg-monitor-tty-120x40.json, MON_T4).
#[test]
fn the_completion_row_leaves_out_a_task_that_ended_within_the_turn() {
    for (shells, left) in [(0, None), (1, Some("1 monitor"))] {
        let mut boot = Boot::default();
        let mut calls = background_calls(1);
        calls.truncate(shells);
        calls.push(monitor_call("m"));
        let turns = vec![calls];
        let (provider, release) = anthropic().turns(turns).gated(&["Started."]);
        let (mut shell, record) = monitoring(&mut boot, provider);
        shell.enter("Start it.");
        shell.wait(|_| record.provider.requests().len() == 2);
        record.end_task(TASK, 0);
        drop(release);
        // The notification's own Turn follows at once, and its row is the one that counts.
        shell.wait(|shell| tails(&shell.screen()).len() == 2);
        assert_eq!(tails(&shell.screen()), [None, left]);
    }
}

/// The count leaves the footer with the last task, and the selection with it: Escape stops the
/// Turn then, as the footer says.
#[test]
fn a_selected_count_gives_escape_back_once_its_task_ended() {
    let mut boot = Boot::default();
    let turns = vec![vec![monitor_call("m")]];
    let (provider, _release) = anthropic().turns(turns).gated(&["Started."]);
    let (mut shell, record) = monitoring(&mut boot, provider);
    shell.enter("Start it.");
    shell.wait(|_| record.provider.requests().len() == 2);
    shell.key(Key::Down);
    assert!(shell.screen()[39].contains(" · 1 monitor · "));
    record.end_task(TASK, 0);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.turn_running());
}

/// The list's heading counts what it lists as the footer does.
#[test]
fn the_list_counts_a_monitor_beside_the_shells() {
    let mut boot = Boot::default();
    let mut calls = background_calls(1);
    calls.push(monitor_call("m"));
    let provider = anthropic().turns(vec![calls, text("Started.")]);
    let (mut shell, _) = monitoring(&mut boot, provider);
    shell.prompt("Start background work.");
    for key in [Key::Down, Key::Enter] {
        shell.key(key);
    }
    let screen = shell.screen();
    let at = screen.iter().position(|row| row == "  Background").unwrap();
    assert_eq!(screen[at + 1], "  1 shell, 1 monitor");
}
