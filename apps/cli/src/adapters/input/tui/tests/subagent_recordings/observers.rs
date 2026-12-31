//! Observer agents in the shell (F12 R64): what an observer is sent, its row under the composer,
//! its view and what its report draws, replayed from fixtures/background/observer-120x40.json and
//! observer-review-120x40.json. An observer's request is the one offered ObserverReport, which the
//! offline Provider holds.

use super::super::leaving::{asked_for, refused};
use super::*;
use crate::adapters::input::tui::conversation::preview;
use crate::adapters::output::recording::Queued;
use crate::application::tools::agent::observers::{advice, SPEC};
use crate::domain::agent::agent;
use serde_json::json;
use std::sync::mpsc;

/// The report the recorded observers send, as the Model reads it.
const REPORT: &str =
    "<agent-message from=\"observer:watcher\">\nREPORT_MARKER: check the note.\n</agent-message>";

/// A recorded launch, replayed.
struct Watched {
    launch: Value,
}

impl Watched {
    fn new(case: &str) -> Self {
        Self::of(
            include_str!("../../../../../../../../tests/fixtures/background/observer-120x40.json"),
            case,
        )
    }

    /// A launch of the review's recording.
    fn reviewed(case: &str) -> Self {
        Self::of(
            include_str!(
                "../../../../../../../../tests/fixtures/background/observer-review-120x40.json"
            ),
            case,
        )
    }

    /// The launch that opened this one's Session again.
    fn again(&self) -> Self {
        let launch = self.launch["again"].clone();
        Self { launch }
    }

    fn of(fixture: &str, case: &str) -> Self {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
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
    provider: Recording,
    main: Option<&'static str>,
    switches: Switches,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    shell_watched_by(boot, provider, "watcher", main, switches)
}

/// As [`watched_shell`], with `observers` as the member of the observed types.
fn shell_watched_by<'a>(
    boot: &'a mut Boot,
    provider: Recording,
    observers: &str,
    main: Option<&'static str>,
    switches: Switches,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    shell_with(boot, provider, Some(observers), observers, main, switches)
}

/// A shell with the types lead and worker, which declare `declared`, and those `observers` names.
fn shell_with<'a>(
    boot: &'a mut Boot,
    mut provider: Recording,
    declared: Option<&str>,
    observers: &str,
    main: Option<&'static str>,
    switches: Switches,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    let observer = provider.hold_tool(SPEC.name);
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let mut lead = agent("lead", "DESC_LEAD");
    let mut worker = agent("worker", "DESC_WORKER");
    for observed in [&mut lead, &mut worker] {
        observed.definition.observer = declared.map(str::to_owned);
    }
    let watching = observers
        .split(", ")
        .map(|kind| agent(kind, "DESC_WATCHER"));
    let setup = Setup {
        policy: Policy::default(),
        switches,
        agents: [lead, worker].into_iter().chain(watching).collect(),
        main,
        ..Setup::default()
    };
    let (shell, record) = background_shell_from(boot, provider, setup);
    put_file(
        &record.files,
        Path::new(fixture_path!("ws", "note.txt")),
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

/// The requests of the main conversation.
fn main_requests(record: &ToolRecord) -> Vec<Request> {
    let offered = |request: &Request| request.tools.iter().any(|tool| tool.name == SPEC.name);
    let requests = record.provider.requests().into_iter();
    requests.filter(|request| !offered(request)).collect()
}

/// Waits until the observers sent `count` requests in all, the shell taking none of what comes.
fn arrived(record: &ToolRecord, count: usize) {
    let until = Instant::now() + Duration::from_secs(10);
    while observing(record).len() < count {
        assert!(Instant::now() < until, "{}", observing(record).len());
        thread::sleep(Duration::from_millis(2));
    }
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

/// Answers the observer at work with `reply`, and waits until the shell shows that nothing runs.
fn answered(shell: &mut Shell, observer: &Sender<Queued>, reply: &str) {
    // The shell may not have looked since the observer's request.
    shell.wait(|s| s.conversation.observers_working());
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

/// Over each reply an observer's detailed view names the Model that gave it: one whose type names
/// none goes on with the conversation's new Model after `/model`.
#[test]
fn an_observers_view_names_the_model_of_each_reply() {
    let run = Watched::new("main-silent");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    answered(&mut shell, &observer, "OBS_ONE");
    shell.enter("/model anthropic::anthropic-other");
    shell.prompt("Say two.");
    sent(&mut shell, &record, 2);
    answered(&mut shell, &observer, "OBS_TWO");
    let ran: Vec<String> = observing(&record).into_iter().map(|r| r.model).collect();
    assert_eq!(ran, ["anthropic-default", "anthropic-other"]);

    for key in [Key::Down, Key::Down, Key::Enter, Key::CtrlO] {
        shell.key(key);
    }
    let screen = shell.screen_at(WIDTH, 200);
    let named: Vec<String> = (screen.iter())
        .filter_map(|row| bare(row).strip_prefix("  {clock} ").map(str::to_owned))
        .collect();
    assert_eq!(named, ran, "{screen:#?}");
}

/// A shell with access to `second` too, whose conversation runs as lead: two Turns in, its observer,
/// of a type that names `model`, was sent its first digest, which the sender answers.
fn observed_beside<'a>(
    boot: &'a mut Boot,
    second: &Arc<Recording>,
    model: Option<&str>,
) -> (Shell<'a>, ToolRecord, Sender<Queued>) {
    let run = Watched::new("main-silent");
    let mut first = anthropic().turns(run.main(2));
    let observer = first.hold_tool(SPEC.name);
    let mut lead = agent("lead", "DESC_LEAD");
    lead.definition.observer = Some("watcher".into());
    let mut watcher = agent("watcher", "DESC_WATCHER");
    watcher.definition.model = model.map(str::to_owned);
    let setup = Setup {
        switches: on(),
        agents: vec![lead, watcher],
        main: Some("lead"),
        others: vec![second.clone()],
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, first, setup);
    shell.login_recording("openai");
    shell.prompt("Say hello.");
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    (shell, record, observer)
}

/// Whether `request` is an observer's.
fn watches(request: &Request) -> bool {
    request.tools.iter().any(|tool| tool.name == SPEC.name)
}

/// Waits for an observer's request at `second`, and gives it.
fn observing_there(shell: &mut Shell, second: &Recording) -> Request {
    shell.wait(|_| second.requests().iter().any(watches));
    second.requests().into_iter().find(watches).unwrap()
}

/// An observer whose type names a Model runs on it while the conversation is on that Provider. Once
/// the person moved the conversation to another one, which has no Model of that ID, the observer is
/// on the conversation's, with all it was told: the person let the conversation go there (ADR 0100).
#[test]
fn an_observers_own_model_is_left_when_the_conversation_changes_its_provider() {
    let (mut boot, second) = (Boot::default(), openai().shared());
    let model = Some("anthropic-other");
    let (mut shell, record, observer) = observed_beside(&mut boot, &second, model);
    answered(&mut shell, &observer, "OBS_ONE");
    assert_eq!(observing(&record)[0].model, "anthropic-other");

    shell.enter("/model openai::openai-default");
    shell.key(Key::Enter);
    shell.prompt("Say two.");
    assert_eq!(observing_there(&mut shell, &second).messages.len(), 3);
    let models: Vec<String> = second.requests().into_iter().map(|r| r.model).collect();
    assert_eq!(models, ["openai-default"; 2]);
    assert_eq!(observing(&record).len(), 1);
}

/// An observer still at work as the person moves the conversation away gets what the conversation
/// does after that where it went, and no longer where the observer is at work (ADR 0100).
#[test]
fn a_digest_that_waited_goes_where_the_conversation_went() {
    let (mut boot, second) = (Boot::default(), openai().shared());
    let (mut shell, record, observer) = observed_beside(&mut boot, &second, None);
    shell.enter("/model openai::openai-default");
    shell.key(Key::Enter);
    shell.prompt("Say two.");
    assert_eq!(second.requests().len(), 1);

    observer.send(Ok(text("OBS_ONE"))).unwrap();
    shell.wait(|_| observing(&record).len() == 2 || second.requests().iter().any(watches));
    let there = second.requests().into_iter().find(watches);
    let digests = digests(&there.expect("it went where the conversation was before"));
    assert!(digests.len() == 1 && digests[0].contains("Say two."));
    assert_eq!(observing(&record).len(), 1);
}

/// A rewind to before the first prompt empties the conversation, which then goes to another
/// Provider with no question. What its observer was told does not go there: the conversation gets a
/// new one, as after /clear (ADR 0100).
#[test]
fn an_emptied_conversation_takes_no_observer_to_another_provider() {
    let (mut boot, second) = (Boot::default(), openai().shared());
    let (mut shell, record, observer) = observed_beside(&mut boot, &second, None);
    answered(&mut shell, &observer, "OBS_ONE");
    shell.enter("/rewind");
    for key in [Key::Home, Key::Enter, Key::Enter, Key::CtrlU] {
        shell.key(key);
    }
    shell.enter("/model openai::openai-default");
    shell.prompt("Say two.");
    shell.prompt("Say three.");
    let there = observing_there(&mut shell, &second);
    assert_eq!(there.messages.len(), 1, "{:#?}", there.messages);
    let digests = digests(&there);
    assert!(digests.len() == 1 && digests[0].contains("Say three."));
    assert_eq!(observing(&record).len(), 1);
}

/// What the observer of a sub-agent is told is that sub-agent's conversation, which goes to no other
/// Provider than it ran on. The conversation goes to one by `/model`, with no question once /clear
/// emptied it: what the observer was told before, and what it is told first after that, goes on
/// where both were (ADR 0100).
#[test]
fn a_sub_agents_observer_follows_the_conversation_to_no_other_provider() {
    let run = Watched::new("sub-bg");
    let task = run.launch["queue"][0]["queuedToolUse"]["input"]["prompt"].clone();
    for (told, cleared) in [(true, true), (false, true), (true, false)] {
        let scratch = Scratch::new("observer-other-provider");
        let mut first = anthropic().turns(vec![run.reply(None, 0), run.reply(None, 1)]);
        let begins = first.hold_prompt(task.as_str().unwrap());
        let ends = first.hold_prompt("toolu_t98_wr");
        let observer = first.hold_tool(SPEC.name);
        let second = openai().shared();
        let mut worker = agent("worker", "DESC_WORKER");
        worker.definition.observer = Some("watcher".into());
        let setup = Setup {
            switches: on(),
            agents: vec![worker, agent("watcher", "DESC_WATCHER")],
            others: vec![second.clone()],
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, first, setup);
        shell.session_data = Some(scratch.0.join("data"));
        shell.login_recording("openai");
        shell.enter("Delegate it.");
        if told {
            begins.send(run.reply(Some("BODY_WORKER"), 0)).unwrap();
            shell.wait(|_| observing(&record).len() == 1);
            answered(&mut shell, &observer, "OBS_ONE");
        }
        shell.wait(|s| !s.conversation.busy());
        if cleared {
            assert!(shell.clear("/clear".into()));
        }
        // The worker is still at work, so the person is asked after /clear too.
        shell.enter("/model openai::openai-default");
        shell.key(Key::Enter);
        shell.prompt("Say hello.");
        assert!(!second.requests().is_empty());

        let end = if told { &ends } else { &begins };
        end.send(text("WORKER_DONE")).unwrap();
        let sent = usize::from(told) + 1;
        shell.wait(|_| observing(&record).len() == sent || second.requests().iter().any(watches));
        assert!(!second.requests().iter().any(watches), "{told} {cleared}");
        let last = observing(&record).pop().unwrap();
        assert_eq!(last.model, "anthropic-default");
        assert!(digests(&last)[0].contains("WORKER_DONE"));
        answered(&mut shell, &observer, "OBS_DONE");
    }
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

/// An observer set up in the default mode asks about its Write though the person has the Session
/// accept edits since: what they allowed the conversation then, it was not given (chunk-1rt1r4f8.js,
/// `W`; chunk-6mffxqnw.js, `spawnFirstRun`; read from source, not measured).
#[test]
fn an_observer_asks_though_the_session_accepts_edits_since() {
    let run = Watched::new("asks");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.key(Key::BackTab);
    assert!(shell.screen().join("\n").contains("accept edits on"));
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let seen = fixture_path!("ws", "seen.txt");
    let write = json!({"id": "toolu_w", "name": "Write",
        "input": {"file_path": seen, "content": "x"}});
    observer.send(Ok(queued(&write))).unwrap();
    let written = || {
        let files = record.files.lock().unwrap();
        files.iter().any(|(file, _)| file == Path::new(seen))
    };
    shell.wait(|s| s.conversation.asking() || observing(&record).len() == 2);
    assert!(shell.conversation.asking() && !written());
}

/// /tasks shows the observer at work and what it was sent (tasks). `f` there opens its view, with
/// no pointer on its row, and leaves a row that says so; Escape then stops it (foreground).
#[test]
fn the_task_list_opens_an_observers_view() {
    let run = Watched::reviewed("foreground");
    let mut boot = Boot::default();
    let (mut shell, record, _observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.conversation.show_tasks(Instant::now());
    let screen = shell.screen();
    let has = |row: &str| screen.iter().any(|shown| shown == row);
    assert!(has("  watcher@lead") && has("  Prompt"), "{screen:#?}");
    assert!(
        screen
            .iter()
            .any(|row| bare(row).starts_with("  watcher · Ns · anthropic-default")),
        "{screen:#?}"
    );
    run.compare(&screen, "tasks", [39]);
    shell.key(Key::Char('f'));
    let screen = shell.screen();
    run.compare(&screen, "pressed", [34, 36, 38, 39]);
    assert!(screen.iter().any(|row| row == "  LEAD_ONE"), "{screen:#?}");
    shell.key(Key::Esc);
    shell.tick(Instant::now());
    let screen = shell.screen();
    run.compare(&screen, "escape", [36, 38, 39]);
    assert_eq!(screen[31], "∷ Interrupted · What should Ryuzi do instead?");
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "after-exit", 6..=19);
}

/// /clear retires the observer of the conversation left: what it is doing goes on, with its row,
/// but the report it makes then is refused and starts no Turn, and the next prompt is the new
/// conversation's first (clear-report).
#[test]
fn a_report_to_a_cleared_conversation_is_refused() {
    let run = Watched::reviewed("clear-report");
    let scratch = Scratch::new("observer-clear-report");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 4);
    shell.session_data = Some(scratch.0.join("data"));
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    assert!(shell.clear("/clear".into()));
    shell.tick(Instant::now());
    run.compare(&shell.screen(), "cleared", [6, 38, 39]);
    let report = run.reply(Some("OBS_WATCHER"), 0);
    observer.send(Ok(report)).unwrap();
    sent(&mut shell, &record, 2);
    let recorded = &run.launch["requests"][3]["lastUser"][0];
    let id = recorded["toolResult"].as_str().unwrap();
    assert_eq!(result(&observing(&record)[1], id), recorded["content"]);
    assert_eq!(recorded["isError"], true);
    answered(&mut shell, &observer, "OBS_ONE");
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert_eq!(main_requests(&record).len(), 2);
    run.compare(&shell.screen(), "late", [6, 38, 39]);
    shell.prompt("Say two.");
    run.compare(&shell.screen(), "second", 6..=12);
    assert_eq!(main_requests(&record).len(), 3);
    assert_eq!(observing(&record).len(), 2);
}

/// What waits for an observer when /clear comes is never sent to it (clear-waiting).
#[test]
fn what_waits_at_a_clear_is_never_sent() {
    let run = Watched::reviewed("clear-waiting");
    let scratch = Scratch::new("observer-clear-waiting");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 5);
    shell.session_data = Some(scratch.0.join("data"));
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    shell.prompt("Say two.");
    assert!(shell.clear("/clear".into()));
    answered(&mut shell, &observer, "OBS_ONE");
    run.compare(&shell.screen(), "late", [6, 38, 39]);
    shell.prompt("Say three.");
    run.compare(&shell.screen(), "third", 6..=12);
    assert_eq!(observing(&record).len(), 1);
}

/// Two observers that report on every digest cost each a delivery and a report for each prompt,
/// and one Turn for the two reports, a text each, which neither is told: the Session then sends
/// nothing however long it idles (two).
#[test]
fn observers_that_always_report_come_to_rest() {
    let run = Watched::reviewed("two");
    let mut boot = Boot::default();
    let provider = anthropic().turns(run.main(5));
    let (mut shell, record, observer) =
        shell_watched_by(&mut boot, provider, "watcher, second", Some("lead"), on());
    shell.prompt("Say hello.");
    for (round, prompt) in ["Say one.", "Say two."].into_iter().enumerate() {
        let earlier = 4 * round;
        shell.prompt(prompt);
        arrived(&record, earlier + 2);
        for _ in 0..2 {
            let report = run.reply(Some("OBS_WATCHER"), 2 * round);
            observer.send(Ok(report)).unwrap();
        }
        arrived(&record, earlier + 4);
        for _ in 0..2 {
            observer.send(Ok(text("OBS_DONE"))).unwrap();
        }
        let turns = 1 + 2 * (round + 1);
        shell.wait(|s| !s.conversation.busy() && main_requests(&record).len() == turns);
        shell.wait(|s| !s.conversation.observers_working());
        let told = main_requests(&record);
        let told = texts(told[turns - 1].messages.last());
        assert_eq!(told.len(), 2, "{told:#?}");
        for kind in ["watcher", "second"] {
            let from = format!("<agent-message from=\"observer:{kind}\">");
            assert_eq!(told.iter().filter(|text| text.contains(&from)).count(), 1);
        }
    }
    let quiet = Instant::now() + Duration::from_millis(100);
    shell.wait(|_| Instant::now() > quiet);
    let recorded = run.launch["requests"].as_array().unwrap().len();
    assert_eq!(record.provider.requests().len(), recorded);
    let screen = shell.screen();
    // The last completion row counts an observer that has not answered yet, if there is one.
    run.compare(&screen, "second", [20, 22, 28]);
    let mut rows = [screen[24].as_str(), screen[26].as_str()];
    rows.sort_unstable();
    assert_eq!(
        rows,
        [
            "› Message from @observer-second (ctrl+o to expand)",
            "› Message from @observer-watcher (ctrl+o to expand)"
        ]
    );
}

/// An observer of the main conversation and one of its sub-agent that report on every digest come
/// to rest too: the first is told the second's report, and no observer its own (main-and-worker).
#[test]
fn observers_of_a_conversation_and_of_its_sub_agent_come_to_rest() {
    let run = Watched::reviewed("main-and-worker");
    let mut boot = Boot::default();
    let task = &run.launch["queue"][1]["queuedToolUse"]["input"]["prompt"];
    let mut provider = anthropic().turns([run.main(17), vec![vec![]]].concat());
    let child = provider.hold_prompt(task.as_str().unwrap());
    child.send(text("CHILD_DONE")).unwrap();
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.prompt("Say hello.");
    shell.enter("Delegate it.");
    let report = run.reply(Some("paired with the agent"), 0);
    let mut replied = 0;
    let mut quiet = Instant::now();
    let until = Instant::now() + Duration::from_secs(20);
    while quiet.elapsed() < Duration::from_millis(300) {
        assert!(Instant::now() < until, "{replied} replies");
        shell.tick(Instant::now());
        shell.conversation.drawn();
        let requests = observing(&record);
        if let Some(asked) = requests.get(replied) {
            // A digest is reported on, and the report's answer ends the delivery.
            let reply = match asked.messages.last() {
                Some(Message::UserBlocks(blocks))
                    if matches!(blocks.first(), Some(Content::ToolResult(_))) =>
                {
                    text("OBS_DONE")
                }
                _ => report.clone(),
            };
            observer.send(Ok(reply)).unwrap();
            replied += 1;
            assert!(replied < 30, "they never rest");
        }
        if shell.conversation.busy() || shell.conversation.observers_working() {
            quiet = Instant::now();
        }
        thread::sleep(Duration::from_millis(2));
    }
    let digests: Vec<String> = observing(&record).iter().flat_map(digests).collect();
    let of_worker = |digest: &&String| digest.starts_with("<general-purpose-activity");
    assert_eq!(digests.iter().filter(of_worker).count(), 1, "{digests:#?}");
    let told = |digest: &&String| {
        digest.contains("source=\"observer\"") && digest.contains("observing worker")
    };
    assert_eq!(digests.iter().filter(told).count(), 1, "{digests:#?}");
    let own =
        |digest: &String| digest.contains("<agent-message") && !digest.contains("observing worker");
    assert!(!digests.iter().any(own), "{digests:#?}");
}

/// Left hands the Session over at once with an observer at work, and the Session is told that it was
/// not finished, as for a background sub-agent (left). When the service refuses the Session, the
/// observer goes on here.
#[test]
fn left_does_not_wait_for_an_observer() {
    let run = Watched::reviewed("left");
    let mut boot = Boot::default();
    let provider = anthropic().turns(vec![text("HELLO_DONE"), text("LEAD_ONE")]);
    let (mut shell, record, observer) = watched_shell(&mut boot, provider, Some("lead"), on());
    shell.conversation.service = refused;
    shell.prompt("Say hello.");
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    run.compare(&shell.screen(), "first", [12, 14, 16, 36, 38, 39]);
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(launch.resumed.is_some());
    let ended = launch.carried.unwrap().ended;
    let told: Vec<_> = (ended.iter())
        .flat_map(|told| told.texts.iter().map(|text| (told.asks, text)))
        .collect();
    let unfinished = "\"watcher@lead\" didn't finish before the previous session ended";
    assert!(
        matches!(told[..], [(true, text)] if text.contains(unfinished)),
        "{told:?}"
    );
    assert!(shell.conversation.observers_working());
    answered(&mut shell, &observer, "OBS_ONE");
}

/// /exit asks about an observer at work as about a background sub-agent (exit-command and
/// exit-move), and not about one at rest. Ctrl+C twice leaves without the question, since the
/// first interrupts it (exit).
#[test]
fn the_exit_question_names_an_observer_at_work() {
    let run = Watched::new("exit-command");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    assert!(shell.leave(Some("/exit".into()), WIDTH).is_none());
    // This Session keeps no journal, so the choice to move it is not there.
    let screen = shell.screen();
    let quit = (run.launch["steps"].as_array().unwrap().iter()).find(|s| s["label"] == "quit");
    for row in ["30", "31", "33"] {
        let recorded = quit.unwrap()["rows"][row].as_str().unwrap();
        assert!(screen.iter().any(|shown| shown == recorded), "{screen:#?}");
    }
    shell.key(Key::Esc);
    answered(&mut shell, &observer, "OBS_ONE");
    assert!(shell.leave(Some("/exit".into()), WIDTH).is_some());

    shell.prompt("Say two.");
    sent(&mut shell, &record, 2);
    assert!(shell.leave(None, WIDTH).is_none());
    shell.key(Key::Esc);
    shell.key(Key::CtrlC);
    assert!(shell.leave(None, WIDTH).is_some());
}

/// A reopened Session shows the row of a report that started a Turn and of one that came during a
/// Turn, whose text the detailed transcript shows alone (reopened); a prompt that quotes one stays
/// the user's (quoted).
#[test]
fn a_reopened_session_shows_the_rows_of_its_reports() {
    let element = |report: &str| {
        format!("<agent-message from=\"observer:watcher\">\n{report}\n</agent-message>")
    };
    let say = |text: &str| Record::Message(Message::User(text.into()));
    let reply = |text: &str| Record::Message(Message::Assistant(text.into()));
    let idle = advice("observer:watcher", &element("REPORT_IDLE"), false);
    let within = advice("observer:watcher", &element("REPORT_WITHIN"), true);
    let records = [
        say("Say one."),
        reply("LEAD_ONE"),
        say(&idle),
        reply("LEAD_TWO"),
        say("Read it."),
        Record::Message(Message::System(within.clone())),
        reply("LEAD_THREE"),
    ];
    let run = Watched::reviewed("reopened").again();
    let mut boot = Boot::default();
    let (mut shell, ..) = watched_shell(&mut boot, anthropic(), Some("lead"), on());
    shell.transcript = preview(&records).into();
    let screen = shell.screen();
    let at = |row: &str| screen.iter().position(|shown| shown == row);
    let rows = run.launch["steps"][0]["rows"].as_object().unwrap();
    let message = rows["18"].as_str().unwrap();
    assert_eq!(rows["28"], message);
    let shown: Vec<usize> = (0..screen.len())
        .filter(|&row| screen[row] == message)
        .collect();
    assert_eq!(shown.len(), 2, "{screen:#?}");
    assert!(at("● LEAD_ONE") < Some(shown[0]) && Some(shown[0]) < at("● LEAD_TWO"));
    assert!(at("❯ Read it.") < Some(shown[1]) && Some(shown[1]) < at("● LEAD_THREE"));

    shell.key(Key::CtrlO);
    let screen = shell.screen();
    let expanded = &run.launch["steps"][1]["rows"];
    let names: Vec<usize> = (0..screen.len())
        .filter(|&row| screen[row] == expanded["7"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{screen:#?}");
    assert_eq!(screen[names[0] + 3], expanded["10"].as_str().unwrap());
    assert_eq!(
        [&*screen[names[1] + 1], &*screen[names[1] + 2]],
        [expanded["31"].as_str().unwrap(), ""],
        "{screen:#?}"
    );

    let is_report = |entry: &Entry| matches!(entry, Entry::ObserverReport { .. });
    for quoting in [
        format!("{idle}\nWhat does that mean?"),
        format!("I got this: {within}"),
        "Your background observer (observer:watcher) sent a report: what does that mean?".into(),
        within,
    ] {
        let entries = preview(&[say(&quoting)]);
        assert!(!entries.iter().any(is_report), "{quoting}");
    }
    // Two that started one Turn have a row each.
    let blocks = [&idle, &idle.replace("observer:watcher", "observer:second")];
    let blocks = blocks.map(|text| Content::Text(text.clone())).to_vec();
    let entries = preview(&[Record::Prompt {
        message: Message::UserBlocks(blocks),
        model: String::new(),
    }]);
    assert!(entries.len() == 2 && entries.iter().all(is_report));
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

/// Neither the look at the observers nor a drawing waits for the Actions, which a Turn's thread
/// holds for as long as its tools take.
#[test]
fn the_screen_does_not_wait_for_the_actions() {
    let run = Watched::new("main-silent");
    let mut boot = Boot::default();
    let (mut shell, record, observer) = greeted(&mut boot, &run, 3);
    shell.prompt("Say one.");
    sent(&mut shell, &record, 1);
    let actions = shell.conversation.shared_actions();
    let (release, released) = mpsc::channel::<()>();
    let (holds, holding) = mpsc::channel();
    let holder = thread::spawn(move || {
        let _actions = actions.lock().unwrap();
        holds.send(()).unwrap();
        let _ = released.recv_timeout(Duration::from_secs(5));
    });
    holding.recv().unwrap();
    let held = Instant::now();
    answered(&mut shell, &observer, "OBS_ONE");
    run.compare(&shell.screen(), "late", [38, 39]);
    assert!(
        held.elapsed() < Duration::from_secs(4),
        "{:?}",
        held.elapsed()
    );
    release.send(()).unwrap();
    holder.join().unwrap();
}

/// F12 R64, AC1: with the switch on and no type that declares an observer, and with such a type
/// and the switch off, a Session with a sub-agent sends what it sends without either.
#[test]
fn a_session_without_observers_sends_the_same_requests() {
    let requests = |observer: Option<&str>, switches: Switches| -> Vec<String> {
        let read = |id: &str| vec![tool_call(id, "Read", json!({"file_path": "note.txt"}))];
        let input = json!({"description": "Side task", "prompt": "Look at the note.",
            "subagent_type": "worker", "run_in_background": true});
        let mut provider = anthropic().turns(vec![
            text("HELLO_DONE"),
            read("toolu_read"),
            vec![tool_call("toolu_agent", "Agent", input)],
            text("LEAD_ONE"),
            vec![],
            vec![],
            text("LEAD_TOLD"),
            text("LEAD_TWO"),
        ]);
        let worker = provider.hold_prompt("Look at the note.");
        let ends = provider.hold_prompt("toolu_worker");
        let mut boot = Boot::default();
        let (mut shell, record, _observer) = shell_with(
            &mut boot,
            provider,
            observer,
            "watcher",
            Some("lead"),
            switches,
        );
        shell.prompt("Say hello.");
        shell.prompt("Delegate it.");
        worker.send(read("toolu_worker")).unwrap();
        ends.send(text("WORKER_DONE")).unwrap();
        shell.wait(|s| !s.conversation.busy() && shows(s, "LEAD_TOLD"));
        shell.prompt("Say two.");
        assert!(shows(&shell, "LEAD_TWO") && row(&shell).is_none());
        let changing = regex::Regex::new(r"\ba[0-9a-f]{16}\b|<duration_ms>\d+").unwrap();
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 8);
        let mut requests: Vec<String> = (requests.iter())
            .map(|request| {
                changing
                    .replace_all(&format!("{request:#?}"), "")
                    .into_owned()
            })
            .collect();
        // The sub-agent sends beside the main conversation: which of the two comes first is open.
        requests.sort();
        requests
    };
    let neither = requests(None, Switches::default());
    for (observer, switches) in [(None, on()), (Some("watcher"), Switches::default())] {
        for (sent, plain) in requests(observer, switches).iter().zip(&neither) {
            let mut lines = sent.lines().zip(plain.lines());
            assert_eq!(lines.find(|(sent, plain)| sent != plain), None);
            assert_eq!(sent.len(), plain.len());
        }
    }
}
