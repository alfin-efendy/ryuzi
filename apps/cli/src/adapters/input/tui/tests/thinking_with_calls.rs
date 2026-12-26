//! Thinking and calls that share the transcript's rows, replayed from
//! fixtures/terminal/thinking-with-calls-120x40.json: each event of a recorded reply reaches the
//! shell at the time the recording's mock sent it, and each call answers when its command would.
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::super::reader;
use super::*;
use crate::adapters::output::settings::transcript::ViewMode;
use crate::application::driver::{Called, Event};
use crate::application::hooks::Meta;
use crate::application::tools::Report;
use crate::domain::permission::Grant;

const FIXTURE: &str =
    include_str!("../../../../../../../tests/fixtures/terminal/thinking-with-calls-120x40.json");
pub(super) const RUN: &str = r"R:\run";
/// How long a recorded `ping -n 4` runs.
pub(super) const PING: u64 = 3_100;

pub(super) fn variant(name: &str) -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    let fixture = PARSED.get_or_init(|| serde_json::from_str(FIXTURE).unwrap());
    (fixture["variants"].as_array().unwrap().iter())
        .find(|variant| variant["variant"] == name)
        .unwrap_or_else(|| panic!("no variant {name}"))
}

/// The recorded rows of `rows` under the prompt, as the replay compares them.
fn recorded(rows: &Value) -> Vec<String> {
    let mut screen = Vec::new();
    for (at, row) in rows.as_object().unwrap() {
        let at = at.parse::<usize>().unwrap();
        while screen.len() < at {
            screen.push(String::new());
        }
        screen.push(row.as_str().unwrap().to_owned());
    }
    turn(screen)
}

/// The rows of the last Turn of `screen`, from its prompt to the spinner row, as they are compared.
fn turn(mut screen: Vec<String>) -> Vec<String> {
    // The spinner row of the screen reader is its verb alone.
    let ends = |row: &String| {
        let verb = row.ends_with("ing…") && !row.contains(' ');
        row.starts_with(['·', '✢', '✳', '✶', '✻', '✽', '*', '─'])
            || row.starts_with("{rule}")
            || row.starts_with("manual mode on")
            || row.ends_with("(shift+tab to cycle)")
            || verb && row != "Running…" && row != "Waiting…"
    };
    let prompt = |row: &String| row.starts_with("❯ ") || row.starts_with("you: ");
    if let Some(at) = screen.iter().rposition(prompt) {
        screen.drain(..=at);
    }
    if let Some(end) = screen.iter().position(ends) {
        screen.truncate(end);
    }
    plain(screen)
}

/// `rows` without what the replay does not fix: times, the blinking mark, blank rows, the label
/// above a reply, the row that offers the background and the row of the Turn's end.
pub(super) fn plain(rows: Vec<String>) -> Vec<String> {
    let mut plain = Vec::new();
    for row in rows {
        let row = row.replace('\u{a0}', " ").replace(RUN, "{run}");
        let row = row.replace(r"{ws}", r"{run}\ws");
        let row = row.strip_prefix("{blink}").unwrap_or(&row).trim_end();
        if row.is_empty()
            || row.contains(" · done ")
            || row.starts_with("{right}")
            || row.contains("to run in background)")
        {
            continue;
        }
        let row = row.strip_prefix("● ").unwrap_or(row);
        let row = row.replace("claude: ", "ryuzi: ");
        let row = row.as_str();
        plain.push(timeless(row.trim_start()));
    }
    plain
}

/// `row` without its times: `Thought for 14s`, ` · 3s`, ` (3s)`.
fn timeless(row: &str) -> String {
    let time = |word: &str| {
        word == "{t}s"
            || word == "{g}s"
            || word
                .strip_suffix('s')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut words: Vec<&str> = row.split(' ').collect();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].trim_end_matches(['…', ',']);
        let counted = at > 0 && words[at - 1] == "for";
        match words[at] {
            _ if time(word) && counted => {
                words[at] = &words[at][word.len()..];
            }
            _ if time(word) && at > 0 && words[at - 1] == "·" => {
                words.drain(at - 1..=at);
                continue;
            }
            last if last
                .strip_prefix('(')
                .and_then(|last| last.strip_suffix(')'))
                .is_some_and(time) =>
            {
                words.remove(at);
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    words.join(" ")
}

/// What a recorded command or Read answered: whether it failed, and its text.
fn result(call: &ToolUse) -> (bool, String) {
    let Some(command) = call.text("command") else {
        return (false, "1\talpha\n2\tbeta\n".to_owned());
    };
    let (echoed, code) = match command.split_once("; exit ") {
        Some((command, code)) => (command, Some(code)),
        None => (command, None),
    };
    let word = echoed.rsplit("echo ").next().unwrap();
    match code {
        Some(code) => (true, format!("Exit code {code}\n{word}")),
        None => (false, word.to_owned()),
    }
}

/// How the driver answers `call`.
pub(super) fn answered(call: &ToolUse) -> Event {
    let (failed, content) = result(call);
    ran(call, failed, content)
}

/// The answer of `call`, which ran with the result `content`.
pub(super) fn ran(call: &ToolUse, failed: bool, content: String) -> Event {
    let is_error = failed.then_some(true);
    Event::Answered {
        id: call.id.clone(),
        content: content.clone(),
        failed,
        hook: false,
        report: Report::Ran {
            grant: Grant::Workspace,
            shell: None,
            change: None,
        },
        called: Box::new(Called {
            call: call.clone(),
            result: ToolResult::ran(&call.id, content, is_error),
            meta: Meta::Ordinary,
        }),
    }
}

/// What draws the transcript.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Compact,
    Detailed,
    Verbose,
    Classic,
    Reader,
    Focus,
}

/// A shell whose Turn takes the recorded events of the test.
pub(super) struct Replay<'a> {
    pub(super) shell: Shell<'a>,
    look: Look,
    events: Sender<Event>,
    pub(super) ended: Option<Event>,
    start: Instant,
    pub(super) ms: u64,
    /// Each distinct state of the rows and when it came.
    pub(super) seen: Vec<State>,
    /// What the Turn's journal would keep of the events.
    records: Vec<Record>,
}

impl<'a> Replay<'a> {
    pub(super) fn new(boot: &'a mut Boot, look: Look) -> Self {
        let places = Places {
            working: vec![PathBuf::from(format!(r"{RUN}\ws"))],
            home: None,
        };
        let turns = vec![text("Unused.")];
        let (mut shell, _) = tool_shell_in(boot, turns, Policy::default(), None, places, vec![]);
        match look {
            Look::Compact | Look::Detailed => {}
            Look::Verbose => shell.conversation.preferences.mode = ViewMode::Verbose,
            Look::Classic => shell.composer.classic = true,
            Look::Reader => shell.conversation.read_flat(),
            Look::Focus => shell.conversation.preferences.focus = true,
        }
        shell.enter("Do the work.");
        let (events, ended) = shell.conversation.feed_to_end();
        if look == Look::Detailed {
            shell.key(Key::CtrlO);
        }
        Self {
            shell,
            look,
            events,
            ended: Some(ended),
            start: Instant::now(),
            ms: 0,
            seen: Vec::new(),
            records: Vec::new(),
        }
    }

    /// The rows of the transcript at the replay's time.
    pub(super) fn rows(&self) -> Vec<String> {
        let now = self.start + Duration::from_millis(self.ms);
        let conversation = &self.shell.conversation;
        let (_, frame) = self.shell.frame_at(None, WIDTH, HEIGHT, now);
        let last = self.shell.transcript.last();
        let rows = match self.look {
            Look::Reader => {
                let extra = reader::Extra {
                    live: conversation.reader_live(now, WIDTH, last),
                    digits: "",
                    permission: false,
                    draft: (String::new(), String::new()),
                    question: None,
                };
                reader::lines(&frame, &extra, WIDTH).0
            }
            Look::Focus => drawn(&frame, WIDTH, HEIGHT),
            look => {
                let (verbose, classic) = (frame.verbose || frame.detailed, look == Look::Classic);
                let rows = (frame.transcript.iter())
                    .flat_map(|entry| entry.transcript_rows(WIDTH, verbose, classic));
                let group = match classic {
                    true => conversation.classic_group(now, WIDTH, last),
                    false => conversation.group(now, WIDTH, last),
                };
                rows.chain(group.into_iter().flat_map(|laid| laid.rows))
                    .collect::<Vec<_>>()
            }
        };
        turn(rows)
    }

    fn look(&mut self) {
        let rows = self.rows();
        if self.seen.last().is_none_or(|(_, last)| *last != rows) {
            self.seen.push((self.ms, rows));
        }
    }

    /// Looks at the rows until `ms`, as the recording's film does.
    pub(super) fn until(&mut self, ms: u64) {
        while self.ms < ms {
            self.ms = (self.ms + 50).min(ms);
            self.look();
        }
    }

    pub(super) fn take(&mut self, event: Event) {
        self.events.send(event).unwrap();
        self.shell.tick(self.start + Duration::from_millis(self.ms));
        self.look();
    }
}

/// The delta an event of the recorded reply brings the shell.
fn delta(event: &Value, open: &mut Option<ToolUse>, thinking: &mut bool) -> Option<Delta> {
    match event["event"].as_str().unwrap() {
        "content_block_start" if event["block"] == "tool_use" => {
            let name = event["name"].as_str().unwrap().to_owned();
            *open = Some(ToolUse {
                id: event["id"].as_str().unwrap().to_owned(),
                name: name.clone(),
                input: Map::new(),
            });
            Some(Delta::ToolStart(name))
        }
        "content_block_start" => {
            *thinking = event["block"] == "thinking";
            Some(Delta::BlockStart {
                thinking: *thinking,
            })
        }
        "thinking_delta" => Some(Delta::Thinking(event["text"].as_str()?.to_owned())),
        "text_delta" => Some(Delta::Text(event["text"].as_str()?.to_owned())),
        "input_json_delta" => {
            let input = event["input"].to_string();
            let run = json!(RUN).to_string();
            let input = input.replace("{run}", run.trim_matches('"'));
            open.as_mut()?.input = serde_json::from_str(&input).unwrap();
            Some(Delta::ToolInput(input))
        }
        "content_block_stop" => Some(match open.take() {
            Some(call) => Delta::ToolUse(call),
            None => Delta::BlockEnd,
        }),
        _ => None,
    }
}

/// A state of the recording that stood for less is a moment between two drawings of it.
const MOMENT: u64 = 200;
/// How far apart a state of the replay and the recorded one may come: the mock's waits are a
/// little longer than they say, and the film took a screen every 0.15 s.
const APART: u64 = 400;

/// A state of the rows and when it came.
pub(super) type State = (u64, Vec<String>);

/// `states` without the moments and those that only scrolled in an `opened` transcript.
fn standing(states: impl IntoIterator<Item = State>, opened: bool) -> Vec<State> {
    let mut film: Vec<State> = Vec::new();
    for (at, rows) in states {
        let same = |last: &State| {
            last.1 == rows || opened && (last.1.ends_with(&rows) || rows.ends_with(&last.1))
        };
        if film.last().is_some_and(same) {
            continue;
        }
        film.pop_if(|(before, _)| at - *before < MOMENT);
        if !rows.is_empty() && !film.last().is_some_and(same) {
            film.push((at, rows));
        }
    }
    film
}

/// The recorded states of the events of `variant`, which went out at the times of `sent`.
fn film(variant: &Value, sent: &[u64]) -> Vec<State> {
    let events =
        (variant["replies"].as_array().unwrap().iter()).flat_map(|reply| reply.as_array().unwrap());
    let states = events.zip(sent).flat_map(|(event, sent)| {
        let shown = event["shown"].as_array().into_iter().flatten();
        shown.map(move |state| {
            let rows = recorded(&state["rows"]);
            (sent + state["ms"].as_u64().unwrap(), rows)
        })
    });
    states.collect()
}

/// The shell after the main conversation of `variant`, and when each of its events went out.
fn replayed<'a>(boot: &'a mut Boot, variant: &Value, look: Look) -> (Replay<'a>, Vec<u64>) {
    let mut replay = Replay::new(boot, look);
    let mut sent = Vec::new();
    // When what came before the block ended, and whether the block says anything.
    let (mut before, mut said) = (0, false);
    for reply in variant["replies"].as_array().unwrap() {
        replay.take(Event::Requesting);
        let mut calls: Vec<(u64, ToolUse)> = Vec::new();
        let (mut open, mut thinking) = (None, false);
        let (mut blocks, mut written) = (Vec::new(), String::new());
        for event in reply.as_array().unwrap() {
            replay.until(replay.ms + event["waitMs"].as_u64().unwrap());
            sent.push(replay.ms);
            said |= event.get("text").is_some();
            let mut thought = None;
            if event["event"] == "content_block_stop" {
                if std::mem::take(&mut thinking) {
                    let took = said.then(|| Duration::from_millis(replay.ms - before));
                    thought = Some(took);
                    if let Some(took) = took {
                        replay.take(Event::Delta(Delta::Thought(took)));
                    }
                }
                (before, said) = (replay.ms, false);
            }
            if let Some(delta) = delta(event, &mut open, &mut thinking) {
                match (&delta, thought) {
                    (Delta::ToolUse(call), _) => {
                        calls.push((replay.ms, call.clone()));
                        blocks.push(Content::ToolUse(call.clone()));
                    }
                    (Delta::Thinking(text) | Delta::Text(text), _) => written.push_str(text),
                    (Delta::BlockEnd, Some(took)) => blocks.push(Content::Thinking {
                        thinking: std::mem::take(&mut written),
                        signature: String::new(),
                        origin: None,
                        took,
                    }),
                    (Delta::BlockEnd, None) => {
                        blocks.push(Content::Text(std::mem::take(&mut written)));
                    }
                    _ => {}
                }
                replay.take(Event::Delta(delta));
            }
        }
        // The recorded first call starts at its block's stop, a later one after the one before
        // it; Ryuzi starts them once the reply ended.
        let mut free = 0;
        replay
            .records
            .push(Record::Message(Message::AssistantBlocks(blocks)));
        for (stopped, call) in calls {
            replay.take(Event::Running(call.id.clone()));
            let length = if call.name == "Bash" { PING } else { 50 };
            free = (free.max(stopped) + length).max(replay.ms + 1);
            replay.until(free);
            let answered = answered(&call);
            if let Event::Answered { called, .. } = &answered {
                let result = Content::ToolResult(called.result.clone());
                let result = Message::UserBlocks(vec![result]);
                replay.records.push(Record::Message(result));
            }
            replay.take(answered);
            before = replay.ms;
        }
    }
    let ended = replay.ended.take().unwrap();
    replay.take(ended);
    (replay, sent)
}

/// Replays the main conversation of the variant `name` and compares each state of its rows, and
/// the thinking times once it ended.
fn main_replays(name: &str) {
    let variant = variant(name);
    let look = match name.split_once('-').unwrap() {
        (_, rest) if rest.ends_with("-detail") => Look::Detailed,
        ("verbose", _) => Look::Verbose,
        ("classic", _) => Look::Classic,
        ("reader", _) => Look::Reader,
        _ => Look::Compact,
    };
    let mut boot = Boot::default();
    let (mut replay, sent) = replayed(&mut boot, variant, look);
    let opened = matches!(look, Look::Detailed | Look::Verbose);
    let want = standing(film(variant, &sent), opened);
    // An opened Read stands without its result until the reply ended, which the recorded one
    // does not wait for.
    let waits = |rows: &[String]| rows.last().is_some_and(|row| row.starts_with("Read("));
    let mut got = std::mem::take(&mut replay.seen);
    got.retain(|(_, rows)| !(opened && waits(rows)));
    let got = standing(got, opened);
    let apart = if opened { 1_000 } else { APART };
    let same = |got: &[String], want: &[String]| match opened {
        true => got.ends_with(want),
        false => got == want,
    };
    let first = got
        .iter()
        .zip(&want)
        .position(|((got_at, got), (at, want))| !same(got, want) || got_at.abs_diff(*at) > apart);
    let at = first.unwrap_or(got.len().min(want.len()));
    assert_eq!(
        got.get(at),
        want.get(at),
        "{name}: state {at} of {}",
        want.len()
    );

    // The comparator's requests after a call took up to half a second more than the replay's.
    let seconds = |time: &str| time.trim_end_matches('s').parse::<i64>().unwrap();
    let times = (replay.shell.transcript.iter())
        .flat_map(|entry| entry.transcript_rows(WIDTH, false, look == Look::Classic))
        .filter_map(|row| {
            let (_, time) = row.split_once("Thought for ")?;
            Some(seconds(time.split([',', ' ']).next()?))
        });
    let recorded = variant["thoughtFor"]["ended"].as_array().unwrap();
    let recorded = recorded.iter().map(|time| seconds(time.as_str().unwrap()));
    if !matches!(look, Look::Detailed | Look::Verbose) {
        let (times, recorded): (Vec<_>, Vec<_>) = (times.collect(), recorded.collect());
        let near = |(time, recorded): (&i64, &i64)| (0..=2).contains(&(recorded - time));
        let near = times.iter().zip(&recorded).all(near) && times.len() == recorded.len();
        assert!(near, "{name}: {times:?}, recorded {recorded:?}");
    }
}

#[test]
fn thinking_without_text_leaves_the_calls_one_group() {
    main_replays("main-silent");
}

#[test]
fn thinking_with_text_joins_the_group_of_the_calls() {
    main_replays("main-worded");
}

#[test]
fn some_thinking_with_text_joins_the_group_of_the_calls() {
    main_replays("main-mixed");
}

#[test]
fn a_long_thinking_is_the_groups_hint() {
    main_replays("main-long");
}

#[test]
fn the_detailed_transcript_draws_thinking_and_calls_in_their_order() {
    main_replays("main-worded-detail");
    main_replays("main-silent-detail");
}

#[test]
fn the_verbose_view_draws_thinking_and_calls_in_their_order() {
    main_replays("verbose-worded");
}

#[test]
fn the_classic_renderer_counts_thinking_with_reads_and_draws_commands_apart() {
    main_replays("classic-worded");
}

#[test]
fn the_screen_reader_counts_thinking_with_reads_and_reads_commands_apart() {
    main_replays("reader-worded");
}

/// The records of each recorded script give the entries it left as it ran.
#[test]
fn each_recorded_scripts_records_give_its_entries() {
    use super::one_transcript::compared;
    for name in [
        "main-silent",
        "main-worded",
        "main-mixed",
        "main-long",
        "view-silent",
        "view-worded",
        "view-mixed",
        "mate-worded",
    ] {
        let mut boot = Boot::default();
        let (replay, _) = replayed(&mut boot, variant(name), Look::Compact);
        let mut live = compared(&replay.shell.transcript);
        // The prompt, and the row of the Turn's end, which the records of an agent do not hold.
        live.remove(0);
        live.pop_if(|entry| matches!(entry, Entry::Row(_)));
        let made = conversation::preview(&replay.records);
        assert_eq!(compared(&made), live, "{name}");
    }
}

/// The focus view names the calls under its row and none of the thinking.
#[test]
fn the_focus_view_shows_no_thinkings_text() {
    let variant = variant("focus-worded");
    let mut boot = Boot::default();
    let (replay, _) = replayed(&mut boot, variant, Look::Focus);
    let shows = |text: &str| {
        let mut rows = replay.seen.iter().flat_map(|(_, rows)| rows);
        rows.any(|row| row.contains(text))
    };
    let events = (variant["replies"].as_array().unwrap().iter())
        .flat_map(|reply| reply.as_array().unwrap())
        .filter(|event| event["event"] == "thinking_delta");
    for thinking in events.filter_map(|event| event["text"].as_str()) {
        let words: Vec<&str> = thinking.split_whitespace().take(4).collect();
        assert!(!shows(&words.join(" ")), "{thinking}");
    }
    assert!(shows("⎿  $ ping") && shows("Thinking for"));
}
