//! A sub-agent's messages in the shell, to the main conversation and to another sub-agent, whose
//! run they start (fixtures/background/sub-agent-messages-120x40.json and
//! sub-agent-senders-120x40.json, f12-background-and-delegated-work/94).

use super::*;
use crate::domain::agent_message;

const PROMPT: &str = "CHILD_ALPHA: do your part, then report.";

/// The recorded launch `label`.
fn launch(label: &str) -> Value {
    let recordings = [
        include_str!(
            "../../../../../../../../tests/fixtures/background/sub-agent-messages-120x40.json"
        ),
        include_str!(
            "../../../../../../../../tests/fixtures/background/sub-agent-senders-120x40.json"
        ),
    ];
    let recordings = recordings.map(|text| serde_json::from_str::<Value>(text).unwrap());
    let mut launches = (recordings.iter()).flat_map(|of| of["launches"].as_array().unwrap());
    let launch = launches.find(|launch| launch["label"] == label);
    launch.unwrap().clone()
}

/// The recorded reply `n` of the conversation `queue`.
fn reply(launch: &Value, queue: &str, n: usize) -> Vec<Content> {
    let entry = &launch["queue"][queue][n];
    match entry.get("toolUse") {
        Some(tool) => queued(tool),
        None => text(entry["text"].as_str().unwrap()),
    }
}

/// `rows` of `screen` are those of the recorded step `label`, but for the seconds of a time and
/// the word of a completion row.
#[track_caller]
fn compare(screen: &[String], launch: &Value, label: &str, rows: impl Iterator<Item = usize>) {
    let steps = launch["steps"].as_array().unwrap().iter();
    let step = (steps.clone().find(|step| step["label"] == label)).unwrap();
    let time = regex::Regex::new(r"\b\d+s\b").unwrap();
    let done = regex::Regex::new(r"^✻ \S+ for .*").unwrap();
    let shown = |row: &str| {
        let row = time.replace_all(row.trim_end(), "Ns").into_owned();
        match row.starts_with("✻ Waiting") {
            true => row,
            false => done.replace(&row, "✻ done").into_owned(),
        }
    };
    for row in rows {
        let recorded = step["rows"][row.to_string()].as_str().unwrap_or("");
        assert_eq!(
            shown(&screen[row]),
            shown(recorded),
            "{label} row {row}: {screen:#?}"
        );
    }
}

/// What the recorded and a replayed screen share from the main conversation's first answer on:
/// their rows without the blank ones, the rules, the effort's and the keys' hints (Ryuzi names
/// Ctrl-C's second press alone), one space between columns, but for times, token counts and the
/// word of a completion row. The rows of two replies' launches above, which Ryuzi draws as one,
/// are not compared.
fn shared<'a>(screen: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mask = |row: &str, pattern: &str, with: &str| {
        let pattern = regex::Regex::new(pattern).unwrap();
        pattern.replace(row, with).into_owned()
    };
    let rows = screen
        .map(str::trim)
        .skip_while(|row| *row != "● LAUNCHED_DONE");
    let apart = ["─", "◐", "⏸", "enter to view", "Press Ctrl-C"];
    rows.filter(|row| !row.is_empty() && !apart.iter().any(|start| row.starts_with(start)))
        .map(|row| {
            let row = mask(row, r"\b\d+s\b( · [↑↓] \d+ tokens)?$", "Ns");
            let row = mask(&row, r"^✻ \S+ for \d+s · done .*", "✻ done");
            row.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// `shell` shows what the recorded step `label` of `launch` does ([`shared`]).
#[track_caller]
fn assert_step(shell: &Shell<'_>, launch: &Value, label: &str) {
    let mut steps = launch["steps"].as_array().unwrap().iter();
    let step = steps.find(|step| step["label"] == label).unwrap();
    let rows = step["rows"].as_object().unwrap();
    let recorded = rows.values().map(|row| row.as_str().unwrap());
    let screen = shell.screen();
    let shown = shared(screen.iter().map(String::as_str));
    assert_eq!(shown, shared(recorded), "{label}: {screen:#?}");
}

/// The texts of alpha's messages in `request`, by the message that carries them.
fn carried(request: &Request) -> Vec<Vec<String>> {
    let texts = request.messages.iter().filter_map(|message| match message {
        Message::User(text) | Message::System(text) => Some(text),
        _ => None,
    });
    let frames = texts.filter_map(|text| agent_message::unframed(text));
    frames
        .map(|(from, bodies)| {
            assert_eq!(from, "alpha");
            bodies.into_iter().map(str::to_owned).collect()
        })
        .collect()
}

fn idle(shell: &Shell<'_>, text: &str) -> bool {
    !shell.conversation.busy() && shows(shell, text)
}

/// AC2, t-main-idle: once the main conversation waits, the message draws one row that names its
/// sender and starts a Turn with it, before the sender's end. The detailed transcript shows what
/// it says.
#[test]
fn a_sub_agents_message_draws_its_row_and_starts_a_turn() {
    let launch = launch("t-main-idle");
    let mut turns: Vec<_> = (0..4).map(|n| reply(&launch, "main", n)).collect();
    turns.extend(vec![vec![]; 3]);
    let mut provider = anthropic().turns(turns);
    let alpha = [PROMPT, "toolu_alpha_ts", "toolu_alpha_sm1"].map(|of| provider.hold_prompt(of));
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    alpha[0].send(reply(&launch, "CHILD_ALPHA", 0)).unwrap();
    shell.enter("Start the workers.");
    shell.wait(|shell| idle(shell, "LAUNCHED_DONE"));
    for (n, text) in [(1, "MAIN_TAIL_1"), (2, "MAIN_TAIL_2")] {
        alpha[n].send(reply(&launch, "CHILD_ALPHA", n)).unwrap();
        shell.wait(|shell| idle(shell, text));
    }
    compare(&shell.screen(), &launch, "noted", 6..=23);
    let requests = record.provider.requests();
    let told: Vec<_> = requests.iter().filter(|r| !carried(r).is_empty()).collect();
    assert_eq!(told.len(), 2, "its Turn's request, and the next with it");
    assert!(matches!(told[0].messages.last(), Some(Message::User(_))));
    for request in told {
        assert_eq!(carried(request), [["MARKER_94_1 from alpha."]]);
    }
    shell.key(Key::CtrlO);
    compare(&shell.screen(), &launch, "expanded", 17..=20);
}

/// AC2, t-main-round: a message that waits when a tool round of the running Turn ends joins its
/// next request, and draws its row after the round's.
#[test]
fn a_sub_agents_message_joins_the_running_turn_after_its_tool_round() {
    let launch = launch("t-main-round");
    let mut turns: Vec<_> = ([0, 2, 3].into_iter())
        .map(|n| reply(&launch, "main", n))
        .collect();
    turns.extend(vec![vec![]; 4]);
    let mut provider = anthropic().turns(turns);
    let alpha = [PROMPT, "toolu_alpha_ts", "toolu_alpha_sm1"].map(|of| provider.hold_prompt(of));
    let read = provider.hold_prompt("toolu_f1294_alpha");
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    put_file(
        &record.files,
        Path::new(fixture_path!("ws", "note.txt")),
        b"NOTE_CONTENT_94\n",
    );
    alpha[0].send(reply(&launch, "CHILD_ALPHA", 0)).unwrap();
    shell.enter("Start the workers.");
    // The main conversation's request after the launch, and alpha's after its search. A message
    // sent before that request is made would join it, ahead of the Read.
    shell.wait(|_| record.provider.requests().len() == 4);
    alpha[1].send(reply(&launch, "CHILD_ALPHA", 1)).unwrap();
    // Alpha's request after its send.
    shell.wait(|_| record.provider.requests().len() == 5);
    read.send(reply(&launch, "main", 1)).unwrap();
    shell.wait(|shell| idle(shell, "JOINED_DONE"));
    let requests = record.provider.requests();
    let joined = &requests[5];
    assert!(matches!(joined.messages.last(), Some(Message::System(_))));
    assert_eq!(carried(joined), [["MARKER_94_1 from alpha."]]);
    alpha[2].send(reply(&launch, "CHILD_ALPHA", 2)).unwrap();
    shell.wait(|shell| idle(shell, "MAIN_TAIL_1"));
    compare(&shell.screen(), &launch, "noted", 6..=23);
    shell.key(Key::CtrlO);
    // The read above it has one more row than the recorded one, the clock of its reply.
    let mut screen = shell.screen();
    let at = screen.iter().position(|row| row == "● Read(note.txt)");
    screen.drain(13..at.unwrap());
    compare(&screen, &launch, "expanded", 13..=18);
}

const BETA: &str = "CHILD_BETA: do your part, then report.";

/// The shell of a recorded launch in which alpha's message resumed beta: alpha waits for its reply
/// to the send and beta for the one to the message, which the senders give.
struct Resumed<'a> {
    launch: Value,
    shell: Shell<'a>,
    record: ToolRecord,
    alpha: Sender<Vec<Content>>,
    beta: Sender<Vec<Content>>,
}

/// Replays the launch `label` until beta runs again. `last` are the replies to the requests that
/// come after that, in their order, but for alpha's and beta's next.
fn resumed<'a>(boot: &'a mut Boot, label: &str, last: Vec<Vec<Content>>) -> Resumed<'a> {
    let launch = launch(label);
    let mut turns: Vec<_> = (0..4).map(|n| reply(&launch, "main", n)).collect();
    turns.extend(last);
    turns.extend(vec![vec![]; 5]);
    let mut provider = anthropic().turns(turns);
    let [first, search, alpha] =
        [PROMPT, "toolu_alpha_ts", "toolu_alpha_sm1"].map(|of| provider.hold_prompt(of));
    let message = agent_message::framed("alpha", ["MARKER_94_1 from alpha."], true);
    let [ended, beta] = [BETA, &message].map(|of| provider.hold_prompt(of));
    let (mut shell, record) = background_shell(boot, provider);
    put_file(
        &record.files,
        Path::new(fixture_path!("ws", "note.txt")),
        b"NOTE_CONTENT_94\n",
    );
    first.send(reply(&launch, "CHILD_ALPHA", 0)).unwrap();
    shell.enter("Start the workers.");
    shell.wait(|shell| idle(shell, "LAUNCHED_DONE"));
    ended.send(reply(&launch, "CHILD_BETA", 0)).unwrap();
    shell.wait(|shell| idle(shell, "MAIN_TAIL_1") && !shows(shell, "◯ beta"));
    search.send(reply(&launch, "CHILD_ALPHA", 1)).unwrap();
    shell.wait(|shell| shows(shell, "◯ beta"));
    Resumed {
        launch,
        shell,
        record,
        alpha,
        beta,
    }
}

impl Resumed<'_> {
    /// Alpha's reply after its send.
    fn reply_alpha(&self) {
        let reply = reply(&self.launch, "CHILD_ALPHA", 2);
        self.alpha.send(reply).unwrap();
    }

    /// Beta's second run ends, and its row goes.
    fn end_beta(&mut self) {
        let report = reply(&self.launch, "CHILD_BETA", 1);
        self.beta.send(report).unwrap();
        self.shell.wait(|shell| !shows(shell, "◯ beta"));
    }

    /// The requests that came first with the end of beta's second run: the first words of each
    /// one's conversation, and whether that end started a Turn.
    fn told(&self) -> Vec<(String, bool)> {
        let requests = self.record.provider.requests();
        let told = requests.iter().filter_map(|request| {
            let Some(Message::User(prompt)) = request.messages.first() else {
                panic!("{:?}", request.messages.first());
            };
            let (text, turn) = match request.messages.last()? {
                Message::User(text) => (text, true),
                Message::System(text) => (text, false),
                _ => return None,
            };
            text.contains("BETA_REPORT_2").then(|| {
                for told in [
                    "<summary>Agent \"Worker Beta\" finished</summary>",
                    "<tool-use-id>toolu_alpha_sm1</tool-use-id>",
                ] {
                    assert!(text.contains(told), "{told}: {text}");
                }
                (prompt.split(':').next().unwrap().to_owned(), turn)
            })
        });
        told.collect()
    }
}

/// AC3, t-ended-round: the end of the run that a sub-agent's message started is in that
/// sub-agent's next request after a tool round, and the main conversation hears of the sender's
/// end alone.
#[test]
fn a_run_a_message_started_ends_in_its_senders_next_round() {
    let mut boot = Boot::default();
    let last = vec![text("ALPHA_REPORT_1"), text("MAIN_TAIL_2")];
    let mut run = resumed(&mut boot, "t-ended-round", last);
    run.end_beta();
    run.reply_alpha();
    run.shell.wait(|shell| idle(shell, "MAIN_TAIL_2"));
    assert_eq!(run.told(), [("CHILD_ALPHA".to_owned(), false)]);
    assert_step(&run.shell, &run.launch, "noted");
}

/// AC3, t-ended: a sub-agent whose Turn is over waits for the end of the run its message started,
/// and hears of it in a Turn of its own, whichever comes first.
#[test]
fn a_sender_waits_for_the_end_of_the_run_it_started() {
    for sender_first in [false, true] {
        let mut boot = Boot::default();
        let last = vec![text("ok"), text("MAIN_TAIL_2")];
        let mut run = resumed(&mut boot, "t-ended", last);
        if sender_first {
            run.reply_alpha();
        }
        run.end_beta();
        if !sender_first {
            run.reply_alpha();
        }
        run.shell.wait(|shell| idle(shell, "MAIN_TAIL_2"));
        assert_eq!(run.told(), [("CHILD_ALPHA".to_owned(), true)]);
        assert_step(&run.shell, &run.launch, "noted");
    }
}

/// AC3, t-sender-panel: the footer lists a sub-agent again once a message resumed it, beside the
/// one that sent it. The person's stop of the sender leaves it running, and its end starts a Turn
/// of the main conversation.
#[test]
fn a_resumed_sub_agent_has_its_row_and_outlives_its_sender() {
    let mut boot = Boot::default();
    let last = vec![text("MAIN_TAIL_2"), text("MAIN_TAIL_3")];
    let mut run = resumed(&mut boot, "t-sender-panel", last);
    assert_step(&run.shell, &run.launch, "both");
    run.shell.key(Key::Down);
    run.shell.key(Key::Down);
    run.shell.key(Key::Char('x'));
    run.shell.wait(|shell| idle(shell, "MAIN_TAIL_2"));
    assert_step(&run.shell, &run.launch, "key-stopped");
    run.end_beta();
    run.shell.wait(|shell| idle(shell, "MAIN_TAIL_3"));
    run.shell.key(Key::Esc);
    assert_eq!(run.told(), [("Start the workers.".to_owned(), true)]);
    assert_step(&run.shell, &run.launch, "noted");
}

/// AC3, t-sender-ctrl-c: Ctrl+C with no Turn running stops the sub-agent that a message resumed
/// with the one that sent it, and nobody hears of either.
#[test]
fn ctrl_c_stops_the_run_a_message_started() {
    let mut boot = Boot::default();
    let last = vec![text("GONE_ON")];
    let mut run = resumed(&mut boot, "t-sender-ctrl-c", last);
    assert_step(&run.shell, &run.launch, "both");
    let sent = run.record.provider.requests().len();
    run.shell.key(Key::CtrlC);
    assert_step(&run.shell, &run.launch, "stopped");
    // An end left to tell would start its Turn before the prompt's.
    run.shell.enter("Go on.");
    run.shell.wait(|shell| idle(shell, "GONE_ON"));
    assert_eq!(run.told(), []);
    assert_eq!(run.record.provider.requests().len(), sent + 1);
}
