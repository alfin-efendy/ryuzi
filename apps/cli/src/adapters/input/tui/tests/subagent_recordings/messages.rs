//! A sub-agent's messages to the main conversation in the shell
//! (fixtures/background/sub-agent-messages-120x40.json, f12-background-and-delegated-work/94).

use super::*;
use crate::domain::agent_message;

const PROMPT: &str = "CHILD_ALPHA: do your part, then report.";

/// The recorded launch `label`.
fn launch(label: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/background/sub-agent-messages-120x40.json"
    ))
    .unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    let launch = launches.iter().find(|launch| launch["label"] == label);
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
        Path::new(r"D:\p\ws\note.txt"),
        b"NOTE_CONTENT_94\n",
    );
    for (n, reply_to) in alpha.iter().take(2).enumerate() {
        reply_to.send(reply(&launch, "CHILD_ALPHA", n)).unwrap();
    }
    shell.enter("Start the workers.");
    // Alpha's request after its send, and the main conversation's after the launch.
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
