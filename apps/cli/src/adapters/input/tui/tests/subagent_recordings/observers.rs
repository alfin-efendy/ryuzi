//! Observer agents in the shell (F12 R64): what an observer is sent, its row under the composer,
//! its view and what its report draws, replayed from fixtures/background/observer-120x40.json. An
//! observer's request is the one offered ObserverReport, which the offline Provider holds.

use super::*;
use crate::adapters::output::recording::Queued;
use crate::application::tools::agent::observers::{advice, SPEC};
use crate::domain::agent::agent;

/// The report the recorded observers send, as the Model reads it.
const REPORT: &str =
    "<agent-message from=\"observer:watcher\">\nREPORT_MARKER: check the note.\n</agent-message>";

/// A recorded launch, replayed.
struct Watched {
    launch: Value,
}

impl Watched {
    fn new(case: &str) -> Self {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../../../../tests/fixtures/background/observer-120x40.json"
        ))
        .unwrap();
        let launch = (fixture["launches"].as_array().unwrap().iter())
            .find(|launch| launch["case"] == case)
            .unwrap_or_else(|| panic!("no case {case}"))
            .clone();
        Self { launch }
    }

    /// The queued reply `index` of the conversation routed by `key`, or of the main one.
    fn reply(&self, key: Option<&str>, index: usize) -> Vec<Content> {
        let queue = match key {
            Some(key) => &self.launch["routes"][key],
            None => &self.launch["queue"],
        };
        let entry = &queue[index];
        match entry["queuedToolUse"].is_object() {
            true => queued(&entry["queuedToolUse"]),
            false => text(entry["text"].as_str().unwrap()),
        }
    }

    /// The main conversation's first `count` replies.
    fn main(&self, count: usize) -> Vec<Vec<Content>> {
        (0..count).map(|index| self.reply(None, index)).collect()
    }

    /// The digests the recording's observer was sent with its request `index`.
    fn digests(&self, index: usize) -> Vec<String> {
        let requests = self.launch["requests"].as_array().unwrap();
        let of_observer = |request: &&Value| {
            let offered = |tool: &Value| tool == SPEC.name;
            let first = requests.iter().find(|other| {
                other["conversation"] == request["conversation"] && !other["toolsOffered"].is_null()
            });
            first.is_some_and(|first| {
                (first["toolsOffered"].as_array().unwrap().iter()).any(offered)
            })
        };
        let request = requests.iter().filter(of_observer).nth(index).unwrap();
        let blocks = request["lastUser"].as_array().unwrap().iter();
        blocks
            .filter_map(|block| block["digest"].as_str().map(str::to_owned))
            .collect()
    }

    /// Asserts that `rows` of `screen` are those of the recording's step `label`, but for what a
    /// replay cannot repeat: the clock, a completion's verb, seconds, and the blanks before them.
    #[track_caller]
    fn compare(&self, screen: &[String], label: &str, rows: impl IntoIterator<Item = usize>) {
        let step = (self.launch["steps"].as_array().unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap_or_else(|| panic!("no step {label}"));
        for row in rows {
            let recorded = step["rows"][row.to_string()].as_str().unwrap_or("");
            let recorded = recorded.replace("{verb}", "Worked").replace('✶', "✻");
            let recorded = recorded.replace("{ruleFullWidth}", &"─".repeat(120));
            assert_eq!(
                bare(&screen[row]),
                bare(&expanded(&recorded)),
                "{label} row {row}: {screen:#?}"
            );
        }
    }
}

/// `row` without the clock, the count of seconds and the width of its blanks. An offer the
/// comparator takes back by itself, `← for agents`, is left out.
fn bare(row: &str) -> String {
    let clock = regex::Regex::new(r"(\{clock\}|\d{1,2}:\d\d [AP]M)").unwrap();
    let time = regex::Regex::new(r"\b(\d+m )?\d+s\b").unwrap();
    let blanks = regex::Regex::new(r"  +").unwrap();
    let row = row.replace(" · ← for agents", "");
    let row = clock.replace_all(row.trim_end(), "{clock}");
    let row = time.replace_all(&row, "Ns");
    blanks.replace_all(&row, "  ").into_owned()
}

fn on() -> Switches {
    Switches {
        observers: true,
        ..Switches::default()
    }
}

/// A shell with the recording's agent files, run as `main`, and the sender of its observers'
/// replies.
fn watched_shell<'a>(
    boot: &'a mut Boot,
    mut provider: Recording,
    main: Option<&'static str>,
    switches: Switches,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    let observer = provider.hold_tool(SPEC.name);
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let mut lead = agent("lead", "DESC_LEAD");
    let mut worker = agent("worker", "DESC_WORKER");
    for observed in [&mut lead, &mut worker] {
        observed.definition.observer = Some("watcher".into());
    }
    let setup = Setup {
        policy: Policy::default(),
        switches,
        agents: vec![lead, worker, agent("watcher", "DESC_WATCHER")],
        main,
        ..Setup::default()
    };
    let (shell, record) = background_shell_from(boot, provider, setup);
    put_file(
        &record.files,
        Path::new(r"D:\p\ws\note.txt"),
        b"NOTE_CONTENT\n",
    );
    (shell, record, observer)
}

/// The shell of the recorded launch `run`, whose main conversation runs as lead and is given the
/// first `count` replies of its queue, with the greeting's Turn done.
fn greeted<'a>(
    boot: &'a mut Boot,
    run: &Watched,
    count: usize,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    let provider = anthropic().turns(run.main(count));
    let (mut shell, record, observer) = watched_shell(boot, provider, Some("lead"), on());
    shell.prompt("Say hello.");
    (shell, record, observer)
}

/// The requests of the observers.
fn observing(record: &ToolRecord) -> Vec<Request> {
    let offered = |request: &Request| request.tools.iter().any(|tool| tool.name == SPEC.name);
    let requests = record.provider.requests().into_iter();
    requests.filter(offered).collect()
}

fn texts(message: Option<&Message>) -> Vec<String> {
    match message {
        Some(Message::UserBlocks(blocks)) => (blocks.iter())
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        Some(Message::User(text) | Message::System(text)) => vec![text.clone()],
        other => panic!("{other:?}"),
    }
}

/// The activity blocks of the last message of `request`, as the recording keeps them.
fn digests(request: &Request) -> Vec<String> {
    let nonce = regex::Regex::new(r#"nonce="[^"]*""#).unwrap();
    let block = regex::Regex::new(r"(?s)<[\w-]+-activity .*</[\w-]+-activity>").unwrap();
    texts(request.messages.last())
        .iter()
        .filter_map(|text| block.find(text))
        .map(|found| {
            nonce
                .replace_all(found.as_str(), r#"nonce="{nonce}""#)
                .into_owned()
        })
        .collect()
}

/// Waits until the observers sent `count` requests in all and the shell shows them.
fn sent(shell: &mut Shell, record: &ToolRecord, count: usize) {
    shell.wait(|s| !s.conversation.busy() && observing(record).len() >= count);
    shell.tick(Instant::now());
}

/// The row of the watcher under the composer.
fn row(shell: &Shell<'_>) -> Option<String> {
    let rows = shell.screen();
    let mut footer = rows.into_iter().skip(30);
    footer.find(|row| row.contains("◯ watcher") || row.contains("● watcher"))
}

/// Waits until the watcher's row says that nothing runs: its pointer's hint is to clear it.
fn answered(shell: &mut Shell, observer: &Sender<Queued>, reply: &str) {
    observer.send(Ok(text(reply))).unwrap();
    shell.wait(|s| !s.conversation.observers_working());
    shell.tick(Instant::now());
}

/// F12 R64, AC2: the shell's observer is sent one digest for each Turn after the one that set it
/// up, each once, as print mode's is, and its row comes with the first
/// (observer-120x40.json, main-silent).
#[test]
fn the_shell_sends_an_observer_each_digest_once() {
    let run = Watched::new("main-silent");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    assert!(row(&shell).is_none());
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    assert!(row(&shell).unwrap().contains("◯ watcher  watcher@lead"));
    answered(&mut shell, &observer, "OBS_ONE");
    run.compare(&shell.screen(), "late", [38, 39]);
    shell.prompt("Say two.");
    sent(&mut shell, &record, 2);
    answered(&mut shell, &observer, "OBS_TWO");
    run.compare(&shell.screen(), "later", (6..=22).chain([36, 38, 39]));

    let requests = observing(&record);
    assert_eq!(requests.len(), 2);
    for (index, request) in requests.iter().enumerate() {
        assert_eq!(digests(request), run.digests(index), "{index}");
    }
    let first = texts(requests[0].messages.last());
    assert_eq!((requests[0].messages.len(), first.len()), (1, 2));
    // The second goes on in the observer's conversation, after its first answer.
    let (history, last) = requests[1].messages.split_at(2);
    assert_eq!(history[..1], requests[0].messages[..]);
    assert_eq!(texts(last.first()).len(), 1);
    // The observer's words are not the main conversation's.
    let main = record.provider.requests().len() - requests.len();
    assert_eq!(main, 3);
}

/// What came while an observer worked goes to it together, and the completion row counts one that
/// worked before its Turn ended, not the one whose digest the Turn's end sent (main-slow).
#[test]
fn what_came_while_an_observer_worked_goes_to_it_together() {
    let run = Watched::new("main-slow");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 4);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    run.compare(&shell.screen(), "first", [12, 14, 16, 36, 38, 39]);
    shell.prompt("Say two.");
    run.compare(&shell.screen(), "second", [18, 20, 22, 36, 38, 39]);
    shell.prompt("Say three.");
    assert_eq!(observing(&record).len(), 1);
    observer.send(Ok(text("OBS_ONE"))).unwrap();
    sent(&mut shell, &record, 2);
    assert_eq!(digests(&observing(&record)[1]), run.digests(1));
    assert!(row(&shell).unwrap().contains("◯ watcher  (resumed)"));
}

/// F12 R64, AC3: a report that comes while the shell is idle draws its row and starts a Turn of
/// its own, of which its observer is sent nothing (report-idle and expand).
#[test]
fn a_report_to_the_idle_shell_starts_a_turn() {
    let run = Watched::new("report-idle");
    let mut boot = Boot::default();
    let mut provider = anthropic().turns([run.main(2), vec![vec![]]].concat());
    let told = provider.hold_prompt(&advice("observer:watcher", REPORT, false));
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.prompt("Say hello.");
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let report = run.reply(Some("OBS_WATCHER"), 0);
    observer.send(Ok(report)).unwrap();
    shell.wait(|_| observing(&record).len() == 2);
    // As the recorded one, it is done before the report's Turn ends.
    answered(&mut shell, &observer, "OBS_ONE");
    told.send(run.reply(None, 2)).unwrap();
    shell.wait(|s| !s.conversation.busy() && shows(s, "LEAD_TWO"));
    run.compare(
        &shell.screen(),
        "reported",
        (6..=22).filter(|row| *row != 16),
    );
    let told = record.provider.requests();
    let told = told
        .iter()
        .rfind(|request| !request.tools.iter().any(|tool| tool.name == SPEC.name));
    let told = texts(told.unwrap().messages.last());
    assert_eq!(told, [advice("observer:watcher", REPORT, false)]);
    assert_eq!(observing(&record).len(), 2);

    // The detailed transcript shows the whole of what the Model was sent.
    shell.key(Key::CtrlO);
    let expand = Watched::new("expand");
    let screen = shell.screen();
    expand.compare(&screen, "expanded", [20]);
    let shown: Vec<&str> = screen.iter().map(|row| row.trim()).collect();
    assert_eq!(
        shown[22..25],
        REPORT.lines().collect::<Vec<_>>()[..],
        "{screen:#?}"
    );
    assert!(screen[22].starts_with("  <"), "{screen:#?}");
}

/// F12 R64, AC3: a report that comes during a Turn goes with its next request and is drawn under
/// the rows of the calls before it (report-turn).
#[test]
fn a_report_during_a_turn_goes_with_its_next_request() {
    let run = Watched::new("report-turn");
    let mut provider =
        anthropic().turns(vec![run.reply(None, 0), run.reply(None, 1), vec![], vec![]]);
    let second = provider.hold_prompt("toolu_t98_read");
    let third = provider.hold_prompt(&advice("observer:watcher", REPORT, true));
    let mut boot = Boot::default();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.prompt("Say hello.");
    shell.enter("Read it.");
    shell.wait(|_| observing(&record).len() == 1);
    observer
        .send(Ok(run.reply(Some("OBS_WATCHER"), 0)))
        .unwrap();
    shell.wait(|_| observing(&record).len() == 2);
    // As the recorded one, it rests whenever the Turn goes on.
    answered(&mut shell, &observer, "OBS_ONE");
    second.send(run.reply(None, 2)).unwrap();
    shell.wait(|_| observing(&record).len() == 3);
    answered(&mut shell, &observer, "OBS_TWO");
    third.send(run.reply(None, 3)).unwrap();
    sent(&mut shell, &record, 4);
    answered(&mut shell, &observer, "OBS_THREE");
    run.compare(&shell.screen(), "ended", 6..=20);
    let requests = record.provider.requests();
    let told = follow_up_with(&requests, "REPORT_MARKER");
    assert!(told
        .messages
        .iter()
        .any(|message| matches!(message, Message::UserBlocks(blocks)
            if matches!(blocks.first(), Some(Content::ToolResult(result))
                if result.tool_use_id == "toolu_t98_read2"))));
    // Its own observer is not told of it.
    let requests = observing(&record);
    assert_eq!(digests(&requests[0]), run.digests(0));
    let later: Vec<String> = requests[2..].iter().flat_map(digests).collect();
    let recorded: Vec<String> = [2, 3].iter().flat_map(|at| run.digests(*at)).collect();
    assert_eq!(later, recorded);
}

/// The first request of the main conversation whose last messages hold `words`.
fn follow_up_with<'a>(requests: &'a [Request], words: &str) -> &'a Request {
    let holds = |request: &&Request| {
        !request.tools.iter().any(|tool| tool.name == SPEC.name)
            && (request.messages.iter()).any(|message| format!("{message:?}").contains(words))
    };
    (requests.iter().find(holds)).unwrap_or_else(|| panic!("no request holds {words}"))
}

/// The observer's row takes the pointer, and Enter opens its view: what it was told before the
/// digest, the digest and what it says. The second Escape in the view stops it (main-row).
#[test]
fn an_observers_view_shows_what_it_was_sent() {
    let run = Watched::new("main-row");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    for label in ["down-1", "down-2"] {
        shell.key(Key::Down);
        run.compare(&shell.screen(), label, [36, 38, 39]);
    }
    shell.key(Key::Enter);
    let screen = shell.screen();
    run.compare(&screen, "view", [36, 38, 39]);
    let view = screen.join("\n");
    assert!(view.contains("Say one.") && view.contains("LEAD_ONE"));
    assert!(view.contains("❯ [The tags of this digest carry"), "{view}");
    assert!(!view.contains("from main"), "{view}");
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "esc-1", [36, 38, 39]);
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "esc-2", [38, 39]);
}

/// The view of an observer that reported has no row for the call (view-report).
#[test]
fn an_observers_view_has_no_row_for_its_report() {
    let run = Watched::new("view-report");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let report = run.reply(Some("OBS_WATCHER"), 0);
    observer.send(Ok(report)).unwrap();
    shell.wait(|s| shows(s, "LEAD_TWO"));
    answered(&mut shell, &observer, "OBS_ONE");
    for label in ["down-1", "down-2", "view"] {
        shell.key(match label {
            "view" => Key::Enter,
            _ => Key::Down,
        });
        run.compare(&shell.screen(), label, [36, 38, 39]);
    }
    let screen = shell.screen();
    run.compare(&screen, "view", [31]);
    assert!(!shows(&shell, "ObserverReport("), "{screen:#?}");
}

/// Escape stops the Turn and leaves the observer at work, which is told of the interruption
/// (esc-turn and esc-tool).
#[test]
fn escape_during_a_turn_leaves_the_observer_at_work() {
    let run = Watched::new("esc-turn");
    let mut provider = anthropic().turns(vec![run.reply(None, 0), run.reply(None, 1), vec![]]);
    let _second = provider.hold_prompt("toolu_t98_read");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.prompt("Say hello.");
    shell.enter("Read it.");
    shell.wait(|s| observing(&record).len() == 1 && shows(s, "watcher@lead"));
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    run.compare(&shell.screen(), "escape", [38, 39]);
    observer.send(Ok(text("OBS_ONE"))).unwrap();
    sent(&mut shell, &record, 2);
    assert_eq!(digests(&observing(&record)[1]), run.digests(1));
}

/// Escape with no Turn running leaves the observer at work too (esc-idle).
#[test]
fn escape_in_the_idle_shell_leaves_the_observer_at_work() {
    let run = Watched::new("esc-idle");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    for label in ["escape", "escape-2", "escape-3"] {
        shell.key(Key::Esc);
        run.compare(&shell.screen(), label, [38, 39]);
    }
    assert!(shell.conversation.observers_working());
}

/// `x` on the observer's row stops it for good, at work (row-x) or at rest (x-ended).
#[test]
fn x_ends_an_observer_for_good() {
    for case in ["row-x", "x-ended"] {
        let run = Watched::new(case);
        let mut boot = Boot::default();
        let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
        shell.prompt("Say one.");
        sent(&mut shell, &record, 1);
        if case == "x-ended" {
            answered(&mut shell, &observer, "OBS_ONE");
        }
        for (label, key) in [
            ("down-1", Key::Down),
            ("down-2", Key::Down),
            ("x", Key::Char('x')),
        ] {
            shell.key(key);
            // Where the row is gone, the composer stands in the place of the others.
            let gone = label == "x" && case == "x-ended";
            run.compare(&shell.screen(), label, [if gone { 37 } else { 36 }, 38, 39]);
        }
        shell.prompt("Say two.");
        shell.wait(|s| !s.conversation.observers_working());
        for _ in 0..5 {
            shell.tick(Instant::now());
        }
        run.compare(&shell.screen(), "later", [18, 20, 22, 39]);
        assert_eq!(observing(&record).len(), 1, "{case}");
    }
}

/// The row of an observer at rest goes by itself, and comes back with its next digest, as a row
/// that has just begun (row-keeps).
#[test]
fn an_observers_row_goes_by_itself_and_comes_back() {
    let run = Watched::new("row-keeps");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    answered(&mut shell, &observer, "OBS_ONE");
    let ended = Instant::now();
    shell.tick(ended + Duration::from_secs(28));
    run.compare(&shell.screen(), "late", [38, 39]);
    let late = ended + Duration::from_secs(28);
    let goes = shell.conversation.deadline(late).unwrap();
    assert!(goes > ended + Duration::from_secs(28) && goes < ended + Duration::from_secs(32));
    shell.tick(goes);
    assert!(row(&shell).is_none(), "{:#?}", shell.screen());
    shell.prompt("Say two.");
    sent(&mut shell, &record, 2);
    answered(&mut shell, &observer, "OBS_TWO");
    run.compare(&shell.screen(), "second", [38, 39]);
}

/// Ctrl+C with no Turn running interrupts the observer, whose next digest comes with the one it
/// was interrupted at (exit-stay); the stop chord ends it for good (chord).
#[test]
fn ctrl_c_interrupts_an_observer_and_the_chord_ends_it() {
    let run = Watched::new("exit-stay");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.key(Key::CtrlC);
    run.compare(&shell.screen(), "pressed-1", [12, 14, 16, 18, 39]);
    shell.wait(|s| !s.conversation.observers_working());
    shell.prompt("Say two.");
    sent(&mut shell, &record, 2);
    let requests = observing(&record);
    assert_eq!(requests[1].messages.len(), 1);
    assert_eq!(digests(&requests[1]), run.digests(1));
    let said = texts(requests[1].messages.last());
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[2].starts_with("[Request interrupted by user]"));
    assert!(row(&shell).unwrap().contains("◯ watcher  (resumed)"));
    drop(observer);

    let run = Watched::new("chord");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let at = Instant::now();
    stop_chord(&mut shell, at);
    stop_chord(&mut shell, at);
    run.compare(&shell.screen(), "stopped", [12, 14, 16, 18, 39]);
    shell.prompt("Say two.");
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert_eq!(observing(&record).len(), 1);
}

/// A refused delivery leaves a failed row, and the next one holds both digests (fails).
#[test]
fn a_failed_delivery_is_told_again_with_the_next() {
    let run = Watched::new("fails");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let refusal = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "Refused by the mock".into(),
        ..Answer::default()
    }));
    observer.send(Err(refusal)).unwrap();
    shell.wait(|s| !s.conversation.observers_working());
    shell.tick(Instant::now());
    run.compare(&shell.screen(), "failed", [38, 39]);
    let before = observing(&record).len();
    shell.prompt("Say two.");
    sent(&mut shell, &record, before + 1);
    let last = observing(&record);
    let recorded = (0..7).rev().map(|at| run.digests(at));
    let recorded = recorded.into_iter().find(|digests| digests.len() == 2);
    assert_eq!(Some(digests(last.last().unwrap())), recorded);
}

/// A call of an observer that no rule allows is asked in the shell, without naming the observer
/// (asks), and an answer reaches it.
#[test]
fn an_observers_question_is_asked_in_the_shell() {
    let run = Watched::new("asks");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    observer
        .send(Ok(run.reply(Some("OBS_WATCHER"), 0)))
        .unwrap();
    shell.wait(|s| s.conversation.asking());
    let screen = shell.screen();
    let title = screen.iter().position(|row| row == " Bash command");
    assert!(title.is_some(), "{screen:#?}");
    assert!(!screen.join("\n").contains("agent"), "{screen:#?}");
    shell
        .conversation
        .drawn_at(1, Instant::now() - Duration::from_secs(1));
    shell.key(Key::Esc);
    shell.wait(|_| observing(&record).len() == 2);
    let requests = observing(&record);
    let refused = result(&requests[1], "toolu_t98_mk");
    assert!(refused.contains("denied"), "{refused}");
}

/// /tasks lists the observer at work, and shows what it was sent (tasks).
#[test]
fn the_task_list_names_an_observer_at_work() {
    let run = Watched::new("tasks");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.conversation.show_tasks(Instant::now());
    let screen = shell.screen().join("\n");
    assert!(screen.contains("watcher@lead"), "{screen}");
}

/// F12 R64, AC4: without the switch, and with the background tasks switched off, no observer is
/// started: the requests and the rows are those of the recording without one (control and nobg).
#[test]
fn without_the_switch_the_shell_observes_nothing() {
    let off = Switches {
        no_background: true,
        ..on()
    };
    for (case, switches) in [("control", Switches::default()), ("nobg", off)] {
        let run = Watched::new(case);
        let mut boot = Boot::default();
        let provider = anthropic().turns(run.main(3));
        let (mut shell, record, _observer) =
            watched_shell(&mut boot, provider, Some("lead"), switches);
        for prompt in ["Say hello.", "Say one.", "Say two."] {
            shell.prompt(prompt);
        }
        for _ in 0..5 {
            shell.tick(Instant::now());
        }
        let requests = record.provider.requests();
        assert_eq!(
            requests.len(),
            run.launch["requests"].as_array().unwrap().len()
        );
        assert!(observing(&record).is_empty());
        run.compare(&shell.screen(), "later", 6..=22);
        assert!(row(&shell).is_none());
    }
}

/// F12 R64, AC4: at an exit no observer is left: the one at work is stopped, and what it ran on
/// is given back, with a digest that waits for it (exit).
#[test]
fn an_exit_leaves_no_observer() {
    let run = Watched::new("exit");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 4);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.prompt("Say two.");
    assert!(shell.conversation.observers_working());
    drop(shell);
    // Its thread held the Provider.
    assert_eq!(Arc::strong_count(&record.provider), 1);
    assert_eq!(observing(&record).len(), 1);
}

/// The observer of a background sub-agent outlasts it (sub-bg), and one of a foreground sub-agent
/// reports to it, which its row counts until it takes the report up (sub-fg).
#[test]
fn a_sub_agents_observer_reports_to_it_and_outlasts_it() {
    let run = Watched::new("sub-fg");
    let mut provider = anthropic().turns(vec![run.reply(None, 0), vec![], vec![], vec![]]);
    let task = run.launch["queue"][0]["queuedToolUse"]["input"]["prompt"].clone();
    let first = provider.hold_prompt(task.as_str().unwrap());
    let second = provider.hold_prompt("toolu_t98_wr");
    let third = provider.hold_prompt("toolu_t98_wr2");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, None, on());
    shell.enter("Delegate it.");
    let work = |index| run.reply(Some("BODY_WORKER"), index);
    first.send(work(0)).unwrap();
    shell.wait(|s| observing(&record).len() == 1 && shows(s, "watcher@worker"));
    observer
        .send(Ok(run.reply(Some("OBS_WATCHER"), 0)))
        .unwrap();
    shell.wait(|s| shows(s, "1 queued"));
    second.send(work(1)).unwrap();
    shell.wait(|_| {
        let requests = record.provider.requests();
        requests.iter().any(|r| {
            r.messages.len() > 4 && format!("{:?}", r.messages.last()).contains("REPORT_MARKER")
        })
    });
    assert!(!shows(&shell, "queued") && !shows(&shell, "Message from"));
    third.send(work(2)).unwrap();
    assert_eq!(digests(&observing(&record)[0]), run.digests(0));

    let run = Watched::new("sub-bg");
    let mut provider = anthropic().turns(vec![
        run.reply(None, 0),
        run.reply(None, 1),
        vec![],
        vec![],
        run.reply(None, 2),
    ]);
    let first = provider.hold_prompt(task.as_str().unwrap());
    let second = provider.hold_prompt("toolu_t98_wr");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, None, on());
    shell.enter("Delegate it.");
    first.send(work(0)).unwrap();
    shell.wait(|s| observing(&record).len() == 1 && shows(s, "watcher@worker"));
    shell.wait(|s| !s.conversation.busy());
    run.compare(&shell.screen(), "launched", [38, 39]);
    second.send(text("WORKER_DONE")).unwrap();
    shell.wait(|s| !s.conversation.busy() && shows(s, "LEAD_TWO"));
    shell.tick(Instant::now());
    let rows = shell.screen();
    assert!(
        !rows.iter().any(|row| row.contains("◯ worker")),
        "{rows:#?}"
    );
    assert!(row(&shell).unwrap().contains("watcher@worker"));
    // The digest of the worker's end waits for the first answer.
    observer.send(Ok(text("OBS_ONE"))).unwrap();
    sent(&mut shell, &record, 2);
    assert_eq!(digests(&observing(&record)[1]), run.digests(1));
    answered(&mut shell, &observer, "OBS_TWO");
}

/// A sub-agent the first Turn starts is watched by an observer of the main conversation's type,
/// while that Turn is not observed; its report draws its row in the main conversation
/// (lead-child-first and lead-child).
#[test]
fn the_first_turns_sub_agent_is_observed_and_reported_on() {
    let run = Watched::new("lead-child-first");
    let call = run.reply(None, 0);
    let mut provider = anthropic().turns(vec![call, vec![], vec![]]);
    let child = provider.hold_prompt("CHILD_ONE: say done.");
    let answer = provider.hold_prompt("toolu_t98_agent");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.enter("Delegate it.");
    child.send(text("CHILD_DONE")).unwrap();
    shell.wait(|_| observing(&record).len() == 1);
    let told = texts(observing(&record)[0].messages.last());
    assert!(!told[0].contains("coordinator-task"), "{told:?}");
    assert_eq!(digests(&observing(&record)[0]), run.digests(0));
    let report = run.reply(Some("of the worker"), 0);
    observer.send(Ok(report)).unwrap();
    shell.wait(|_| observing(&record).len() == 2);
    answer.send(text("LEAD_ONE")).unwrap();
    shell.wait(|s| shows(s, "Message from @observer-watcher (ctrl+o to expand)"));
    observer.send(Ok(text("OBS_ONE"))).unwrap();
}

/// /clear leaves the observer at work, with its row, and no later Turn is told to it: the new
/// conversation is observed from its second Turn on by an observer of its own (clear).
#[test]
fn a_cleared_conversation_is_observed_anew() {
    let run = Watched::new("clear");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 4);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.conversation.reset_session();
    shell.transcript.clear();
    shell.tick(Instant::now());
    run.compare(&shell.screen(), "cleared", [38, 39]);
    shell.prompt("Say two.");
    let waits = "✻ Waiting for 1 background agent to finish";
    assert!(shows(&shell, waits), "{:#?}", shell.screen());
    answered(&mut shell, &observer, "OBS_ONE");
    assert_eq!(observing(&record).len(), 1);
    shell.prompt("Say three.");
    sent(&mut shell, &record, 2);
    let requests = observing(&record);
    assert_eq!(requests[1].messages.len(), 1);
    assert_eq!(digests(&requests[1]), run.digests(1));
    answered(&mut shell, &observer, "OBS_TWO");
    run.compare(&shell.screen(), "third", [37, 38, 39]);
}
