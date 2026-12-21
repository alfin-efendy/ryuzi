//! The shell's commands for sub-agents: /subtask sends a fork of the conversation off and its
//! result comes back (tests/fixtures/background/subtask-command-120x40.json), /agents prints the
//! notice that it was removed (agents-command-with-project-agent-120x40.json), and /bashes opens
//! what /tasks opens (bashes-command-120x40.json, subagent-tasks-120x40.json). A background
//! sub-agent launches one of its own and waits for its end (nested-agents-120x40.json).

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, post, text, wait_for, wait_for_within, Capture, Probe,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
/// Events of one reply of the mock: a tool use, or a text of one word; each further word of a
/// text adds one.
const REPLY_EVENTS: usize = 6;

/// The events of the mock's reply `text`.
fn events(text: &str) -> usize {
    REPLY_EVENTS - 1 + text.split_whitespace().count()
}

/// A recorded row with its placeholders written out (the fixtures' normalizations).
fn expand(row: &str) -> String {
    let mut row = row
        .replace("{ruleFullWidth}", &"─".repeat(120))
        .replace("{overlineFullWidth}", &"▔".repeat(120));
    while let Some(start) = row.find("{pad") {
        let end = start + row[start..].find('}').unwrap();
        let count: usize = row[start + 4..end].parse().unwrap();
        row.replace_range(start..=end, &" ".repeat(count));
    }
    row.trim_end().to_owned()
}

/// Row `n` of the screen after step `label`.
fn row(capture: &Capture, label: &str, n: usize) -> String {
    capture.screen(label)["rows"][n].str().trim_end().to_owned()
}

/// Recorded row `n` of `step`.
fn recorded(step: &Json, n: usize) -> String {
    expand(step["rows"][n.to_string().as_str()].str())
}

fn body(request: &Json) -> Value {
    serde_json::from_str(request["bodyUtf8"].str()).unwrap()
}

/// The text of each block of `message`, or its text when it is one string.
fn texts(message: &Value) -> Vec<String> {
    match &message["content"] {
        Value::String(text) => vec![text.clone()],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// The text blocks of the last run of user messages of a request's conversation, which only the
/// environment or a note, a system message, may follow.
fn last_user_blocks(body: &Value) -> Vec<String> {
    let messages = body["messages"].as_array().unwrap();
    let end = messages.iter().rposition(|m| m["role"] == "user").unwrap() + 1;
    let start = messages[..end]
        .iter()
        .rposition(|message| message["role"] != "user")
        .map_or(0, |at| at + 1);
    messages[start..end].iter().flat_map(texts).collect()
}

/// Each message of a request's conversation as its role and its texts.
fn conversation(body: &Value) -> Vec<(String, Vec<String>)> {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| (message["role"].as_str().unwrap().to_owned(), texts(message)))
        .collect()
}

fn tool_names(body: &Value) -> Vec<String> {
    body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The task ID a notification names.
fn task_id(note: &str) -> String {
    let start = note.find("<task-id>").unwrap() + "<task-id>".len();
    let end = note[start..].find("</task-id>").unwrap();
    note[start..start + end].to_owned()
}

/// Checks the notification that ended the fork described as `task` and the command's blocks
/// before it, with the fork's `name` and final message `result`, against the recording's
/// `notified`; gives the fork's task ID.
fn check_notified(
    blocks: &[String],
    notified: &Json,
    name: &str,
    task: &str,
    result: &str,
) -> String {
    let note = blocks.last().unwrap();
    let id = task_id(note);
    // A followed by 16 hexadecimal digits, as the recording's.
    assert_eq!(id.len(), 17, "{id}");
    assert!(id.starts_with('a') && id[1..].chars().all(|c| c.is_ascii_hexdigit()));
    let command = notified["commandBlock"].str();
    let shown = format!("⑂ forked {name} ({})", &id[id.len() - 4..]);
    let output = format!("<local-command-stdout>{shown}</local-command-stdout>\n");
    let at = blocks.len() - 3;
    assert_eq!(
        blocks[at..at + 2],
        [command.to_owned(), output],
        "{blocks:?}"
    );
    let facts = &notified["notification"];
    assert_eq!(facts["status"].str(), "completed");
    for fact in [
        format!("<status>{}</status>", facts["status"].str()),
        format!(
            "<summary>{}</summary>",
            facts["summary"].str().replace('"', "&quot;")
        ),
        format!("<result>{result}</result>"),
        format!("{id}.output</output-file>"),
    ] {
        let fact = fact.replace("&quot;", "\"");
        assert!(note.contains(&fact), "{fact} in {note}");
    }
    assert!(note.contains(&format!("Agent \"{task}\" finished")));
    // The fork was started by no call.
    assert!(!note.contains("<tool-use-id>"), "{note}");
    id
}

/// Checks the fork's request against the main conversation's request `main`, which its reply
/// `reply` answered: the same system, tools and conversation, then the directive with `task` as
/// the last user message, which holds no tool result, followed by what the recording's `facts`
/// name (fork in the recording).
fn check_fork(fork: &Value, main: Option<&Value>, reply: &str, task: &str, facts: &Json) {
    let mut expected = main.map(conversation).unwrap_or_default();
    if main.is_some() {
        expected.push(("assistant".into(), vec![reply.into()]));
    }
    let messages = conversation(fork);
    let at = messages
        .iter()
        .rposition(|(role, _)| role == "user")
        .unwrap();
    assert_eq!(messages[..at], expected[..]);
    let after: Vec<String> = messages[at + 1..]
        .iter()
        .map(|(role, _)| role.clone())
        .collect();
    assert_eq!(after, facts["messagesAfterDirective"].strings());
    let directive = messages[at].1.last().unwrap();
    assert!(directive.ends_with(task), "{directive}");
    assert!(facts["directiveEndsWithTask"].bool());
    assert!(facts["toolResults"].array().is_empty());
    assert!(!fork.to_string().contains("tool_result"));
    if let Some(main) = main {
        assert_eq!(fork["system"], main["system"]);
        assert_eq!(tool_names(fork), tool_names(main));
        assert!(facts["inheritsParentSystem"].bool() && facts["inheritsParentTools"].bool());
        assert!(facts["parentMessagesKept"].bool());
    }
}

/// /subtask without a task answers with its usage; with one it sends a fork of the conversation
/// off, listed under its name while it runs, and its end starts a Turn of the main conversation
/// with the command's blocks and the notification (subtask-command-120x40.json, launch 1).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn subtask_sends_a_fork_off_and_its_result_comes_back() {
    let fixture = common::fixture("background/subtask-command-120x40.json");
    let run = &fixture["launches"][0];
    let recorded_step = |label: &str| {
        run["steps"]
            .array()
            .iter()
            .find(|step| step["label"].str() == label)
            .unwrap()
            .clone()
    };
    let scripts = &run["provider"]["scripts"];
    let reply = |i: usize| scripts[i]["text"].str().to_owned();
    let (hello, result, after) = (reply(0), reply(1), reply(2));
    let task = "Say SUBTASK_RESULT.";
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let plans: Vec<String> = [&hello, &result, &after]
        .iter()
        .map(|text| format!("reply:{text}"))
        .collect();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--manual-ticks",
            "--respond",
            &plans[0],
            "--respond",
            &plans[1],
            "--respond",
            &plans[2],
        ],
    );
    let tick =
        |label, count: usize| post(label, &format!("{}/__mock/tick?n={count}", mock.base_url()));
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-empty", "/subtask"),
        keys("subtask-empty", &["Enter"]),
        text("type-hello", "Say hello."),
        keys("submit-hello", &["Enter"]),
        tick("hello reply", events(&hello)),
        wait_for("hello", &hello),
        text("type-started", &format!("/subtask {task}")),
        keys("submit-started", &["Enter"]),
        wait_for("subtask-started", "◯ say-subtaskresult"),
        tick(
            "fork and notification replies",
            events(&result) + events(&after),
        ),
        wait_for_within("subtask-ended", &after, 20_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let requests = mock.finish();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("subtask-started") && capture.waited("subtask-ended"));

    // Usage under the line, and nothing sent.
    let empty = recorded_step("subtask-empty");
    for n in [6, 7] {
        assert_eq!(row(&capture, "subtask-empty", n), recorded(&empty, n));
    }
    // The fork's line and the footer that lists it while it runs: its name and task, and its
    // runtime, which is an observation.
    let started = recorded_step("subtask-started");
    let line = row(&capture, "subtask-started", 16);
    let tail = &line[line.len() - 5..line.len() - 1];
    assert_eq!(row(&capture, "subtask-started", 15), recorded(&started, 15));
    let shown = recorded(&started, 16);
    assert_eq!(line, format!("{}{tail})", &shown[..shown.len() - 5]));
    // Row 36, the footer's hints, is left out: the comparator's shows "← for agents" in one
    // recording of this state and not in another (subagent-tasks-120x40.json, launched).
    assert_eq!(row(&capture, "subtask-started", 38), recorded(&started, 38));
    let listed = recorded(&started, 39);
    let listed = listed.trim_end_matches(|c: char| c.is_ascii_digit() || c == 's');
    assert!(
        row(&capture, "subtask-started", 39).starts_with(listed),
        "{:?}",
        row(&capture, "subtask-started", 39)
    );
    // Its end in the transcript, after the duration, and the reply of the Turn it started.
    let ended = recorded_step("subtask-ended");
    let finished = recorded(&ended, 18);
    let finished = finished.trim_end_matches(|c: char| c.is_ascii_digit() || c == 's');
    assert!(row(&capture, "subtask-ended", 18).starts_with(finished));
    for n in [15, 16, 20, 39] {
        let expected = match n {
            16 => format!("{}{tail})", &shown[..shown.len() - 5]),
            n => recorded(&ended, n),
        };
        assert_eq!(row(&capture, "subtask-ended", n), expected);
    }

    // The prompt's request carries the empty command's blocks; the fork's is the main
    // conversation's with the directive; the notification's Turn carries the command's blocks.
    assert_eq!(requests.len(), 3);
    let bodies: Vec<Value> = requests.iter().map(body).collect();
    let empty_blocks = run["emptyCommandBlocks"].strings();
    let first = last_user_blocks(&bodies[0]);
    assert_eq!(first[first.len() - 3..first.len() - 1], empty_blocks[..]);
    assert_eq!(first.last().unwrap(), "Say hello.");
    check_fork(&bodies[1], Some(&bodies[0]), &hello, task, &run["fork"]);
    let blocks = last_user_blocks(&bodies[2]);
    let id = check_notified(
        &blocks,
        &run["notified"],
        "say-subtaskresult",
        task,
        &result,
    );
    assert!(id.ends_with(tail));
}

/// /subtask as the Session's first input sends the fork off with the directive alone
/// (subtask-command-120x40.json, launch 2).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn subtask_as_the_first_input_forks_an_empty_conversation() {
    let fixture = common::fixture("background/subtask-command-120x40.json");
    let run = &fixture["launches"][1];
    let scripts = &run["provider"]["scripts"];
    let (result, notified) = (scripts[0]["text"].str(), scripts[1]["text"].str());
    let task = "Say FIRST_RESULT.";
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let plans = [format!("reply:{result}"), format!("reply:{notified}")];
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--respond", &plans[0], "--respond", &plans[1]],
    );
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-first", &format!("/subtask {task}")),
        keys("first-started", &["Enter"]),
        wait_for_within("first-ended", notified, 20_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let requests = mock.finish();
    assert_eq!(capture.exit_code(), 0);
    let ended = &run["steps"][1];
    assert_eq!(row(&capture, "first-ended", 6), recorded(ended, 6));
    let shown = recorded(ended, 7);
    assert!(row(&capture, "first-ended", 7).starts_with(&shown[..shown.len() - 5]));
    assert_eq!(requests.len(), 2);
    let bodies: Vec<Value> = requests.iter().map(body).collect();
    assert_eq!(run["fork"]["messagesBeforeDirective"].integer(), 0);
    check_fork(&bodies[0], None, "", task, &run["fork"]);
    let blocks = last_user_blocks(&bodies[1]);
    check_notified(&blocks, &run["notified"], "say-firstresult", task, result);
}

/// /agents with a project agent prints the removal notice in Ryuzi's identity, without the
/// row that links the comparator's documentation, and stays in the composer: Down, Enter and
/// Escape select nothing and send nothing (agents-command-with-project-agent-120x40.json).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn agents_prints_the_removal_notice_and_stays_in_the_composer() {
    let fixture = common::fixture("background/agents-command-with-project-agent-120x40.json");
    let notice = common::fixture("discovery/argument-rows-and-hidden-commands-120x40.json");
    let notice = &notice["launches"][2]["steps"][1]["rowsChanged"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    for (path, content) in match &fixture["contributions"] {
        Json::Object(files) => files.clone(),
        _ => unreachable!(),
    } {
        let path = ws.join(path.replace(".claude/", ".ryuzi/"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content.str()).unwrap();
    }
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-agents", "/agents"),
        keys("agents-open", &["Enter"]),
        keys("agents-down", &["Down"]),
        keys("agents-select", &["Enter"]),
        keys("agents-esc-1", &["Escape"]),
        keys("agents-esc-2", &["Escape"]),
        keys("agents-esc-3", &["Escape"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &[]);
    assert_eq!(capture.exit_code(), 0);
    let ryuzi = |row: &str| {
        row.replace("{assistantName}", "Ryuzi")
            .replace(".claude/agents/", ".ryuzi/agents/")
    };
    for label in [
        "agents-open",
        "agents-down",
        "agents-select",
        "agents-esc-3",
    ] {
        for n in [6, 7, 9, 10, 11, 12] {
            assert_eq!(
                row(&capture, label, n),
                ryuzi(notice[n.to_string().as_str()].str()),
                "{label} {n}"
            );
        }
        // The notice ends before the row of the comparator's documentation (ADR 0023).
        for n in [8, 13, 14] {
            assert_eq!(row(&capture, label, n), "", "{label} {n}");
        }
        assert_eq!(row(&capture, label, 37), "❯");
    }
    let recorded_open = &fixture["launches"][0]["steps"][7];
    assert_eq!(recorded_open["label"].str(), "agents-open");
    assert_eq!(row(&capture, "agents-open", 6), recorded(recorded_open, 6));
    assert_eq!(fixture["launches"][0]["providerRequests"].integer(), 0);
    probe.assert_no_provider_request();
}

/// /bashes is listed as /tasks' alias and opens what /tasks opens: the running sub-agent's
/// detail, and once it ended the Background list (bashes-command-120x40.json, with the rows of
/// subagent-tasks-120x40.json at tasks-running and tasks-ended).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bashes_opens_what_tasks_opens() {
    let fixture = common::fixture("background/bashes-command-120x40.json");
    let tasks = common::fixture("background/subagent-tasks-120x40.json");
    let run = &fixture["launches"][0];
    let step = |label: &str| {
        run["steps"]
            .array()
            .iter()
            .find(|step| step["label"].str() == label)
            .unwrap()
            .clone()
    };
    let tasks_step = |label: &str| {
        tasks["launches"][0]["steps"]
            .array()
            .iter()
            .find(|step| step["label"].str() == label)
            .unwrap()
            .clone()
    };
    let scripts = &run["provider"]["scripts"];
    let agent = &scripts[0]["toolUse"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let script = probe.dir("queue").join("agent.sse");
    fs::write(
        &script,
        tool_use_script(
            scripts[0]["id"].str(),
            agent["id"].str(),
            agent["name"].str(),
            &agent["input"].to_text(),
        ),
    )
    .unwrap();
    let plans: Vec<String> = (1..4)
        .map(|i| format!("reply:{}", scripts[i]["text"].str()))
        .collect();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--manual-ticks",
            "--queue-events",
            script.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            &plans[0],
            "--respond",
            &plans[1],
            "--respond",
            &plans[2],
        ],
    );
    let tick =
        |label, count: usize| post(label, &format!("{}/__mock/tick?n={count}", mock.base_url()));
    let (launched, done) = (scripts[1]["text"].str(), scripts[3]["text"].str());
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("list-bas", "/bas"),
        text("list-bashes", "hes"),
        keys("list-clear", &["Backspace"; 7]),
        text("type-launched", "Run the sub-agent."),
        keys("submit-launched", &["Enter"]),
        tick("launch replies", REPLY_EVENTS + events(launched)),
        wait_for("launched", launched),
        text("type-running", "/bashes"),
        keys("bashes-running", &["Enter"]),
        keys("bashes-esc-1", &["Escape"]),
        tick(
            "agent and notification replies",
            events(scripts[2]["text"].str()) + events(done),
        ),
        wait_for_within("done", done, 20_000),
        text("type-ended", "/bashes"),
        keys("bashes-ended", &["Enter"]),
        keys("bashes-esc-2", &["Escape"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    let requests = mock.finish();
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(requests.len(), 4);

    // Not hidden: the list names /tasks with the alias typed and its description. The width of
    // the name column is the command list's (F03), which pads it to the comparator's column 30
    // where Ryuzi follows the listed name: words are compared.
    let words = |row: &str| {
        row.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let listed = step("list-bashes");
    assert_eq!(
        words(&row(&capture, "list-bashes", 35)),
        words(&recorded(&listed, 35))
    );
    assert_eq!(row(&capture, "list-bashes", 37), recorded(&listed, 37));
    let bas = words(&recorded(&step("list-bas"), 34));
    assert!(capture.screen("list-bas")["rows"]
        .strings()
        .iter()
        .any(|row| words(row) == bas));
    // With one running sub-agent: its detail, as /tasks shows it; its runtime is an observation.
    let running = step("bashes-running");
    let tasks_running = tasks_step("tasks-running");
    for n in [33, 36, 37, 39] {
        assert_eq!(recorded(&running, n), recorded(&tasks_running, n));
        assert_eq!(row(&capture, "bashes-running", n), recorded(&running, n));
    }
    let kind = row(&capture, "bashes-running", 34);
    assert!(
        kind.starts_with("  general-purpose · ") && kind.ends_with(" · Opus 5.5"),
        "{kind}"
    );
    let esc = step("bashes-esc-1");
    for n in [34, 36, 38] {
        assert_eq!(row(&capture, "bashes-esc-1", n), recorded(&esc, n));
    }
    // After it ended: the Background list.
    let ended = step("bashes-ended");
    let tasks_ended = tasks_step("tasks-ended");
    for n in [13, 17, 32, 34, 35, 37] {
        assert_eq!(recorded(&ended, n), recorded(&tasks_ended, n));
        assert_eq!(row(&capture, "bashes-ended", n), recorded(&ended, n));
    }
    let closed = step("bashes-esc-2");
    for n in [37, 39] {
        assert_eq!(row(&capture, "bashes-esc-2", n), recorded(&closed, n));
    }
}

/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";

/// `script` for the requests whose bodies hold each of `matches` and none of `unless`, held until
/// the file `hold` exists when given (tools/mock-provider/README.md, `@match`, `@unless`,
/// `@hold`).
fn routed(matches: &[&str], unless: &[&str], hold: Option<&Path>, script: String) -> String {
    let mut rules: Vec<String> = matches.iter().map(|m| format!("@match {m}")).collect();
    rules.extend(unless.iter().map(|u| format!("@unless {u}")));
    rules.extend(hold.map(|gate| format!("@hold {}", gate.display())));
    format!("{}\n\n{script}", rules.join("\n"))
}

/// The recorded script `n` of a launch as the mock's events.
fn scripted(scripts: &Json, n: usize) -> String {
    let script = &scripts[n];
    match script.get("toolUse") {
        Some(tool) => tool_use_script(
            script["id"].str(),
            tool["id"].str(),
            tool["name"].str(),
            &tool["input"].to_text(),
        ),
        None => text_script(script["id"].str(), script["text"].str()),
    }
}

/// Opens the gate file `gate` once `ready` holds of the mock's log records, at most 90 s; stops
/// looking once `done` is set.
fn open_when(
    log: PathBuf,
    gate: PathBuf,
    done: Arc<AtomicBool>,
    ready: impl Fn(&[Value]) -> bool + Send + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let started = Instant::now();
        while !done.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(90) {
            let records: Vec<Value> = (fs::read_to_string(&log).unwrap_or_default().lines())
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect();
            if ready(&records) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::write(&gate, "").unwrap();
    })
}

/// The conversation a request of the nested replay belongs to: main, outer or inner, by its
/// first message.
fn nested_conversation(body: &Value) -> &'static str {
    let first = texts(&body["messages"][0]).join("\n");
    if first.contains("Spawn a nested agent.") {
        "outer"
    } else if first.contains("Say NESTED_DONE.") {
        "inner"
    } else {
        "main"
    }
}

/// The text of the tool result of call `call` in request `body`.
fn result_text(body: &Value, call: &str) -> String {
    let messages = body["messages"].as_array().unwrap().iter();
    let mut blocks = messages.filter_map(|m| m["content"].as_array()).flatten();
    let result = (blocks.rfind(|b| b["type"] == "tool_result" && b["tool_use_id"] == call))
        .unwrap_or_else(|| panic!("no result of {call}"));
    match &result["content"] {
        Value::String(text) => text.clone(),
        content => texts(&json!({ "content": content })).join("\n"),
    }
}

/// f12-background-and-delegated-work/02, AC1 to AC3 (fixtures/background/nested-agents-120x40.json,
/// with the inner sub-agent's reply held as in nested-agents-held-120x40.json): the outer
/// sub-agent is offered Agent, its call with run_in_background false is launched in the
/// background, the inner sub-agent runs, and the outer one waits for it and hears of its end,
/// with the inner call's ID, in a Turn of its own; the main transcript shows only the outer call
/// and its completion, whose notification names no call; the inner sub-agent's metadata names
/// the outer one as its parent at depth 2. Each reply goes to the request of its conversation by
/// what only that request holds; the inner sub-agent's waits until the outer one's second reply
/// is written.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_sub_agent_launches_a_nested_one_and_hears_of_its_end() {
    let fixture = common::fixture("background/nested-agents-120x40.json");
    let run = &fixture["launches"][0];
    let scripts = &run["provider"]["scripts"];
    let expected = &fixture["expected"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock_dir = probe.dir("mock");
    let gate = mock_dir.join("inner.gate");
    let (outer, inner) = ("Spawn a nested agent.", "Say NESTED_DONE.");
    let queue = [
        routed(&[], &[CHILD, "toolu_ag_nest_1"], None, scripted(scripts, 0)),
        routed(
            &["toolu_ag_nest_1"],
            &[CHILD, "NEST_LAUNCHED"],
            None,
            scripted(scripts, 1),
        ),
        routed(
            &[CHILD, outer],
            &["toolu_ag_nest_sub1"],
            None,
            scripted(scripts, 2),
        ),
        routed(
            &[CHILD, outer, "toolu_ag_nest_sub1"],
            &["NEST_R4"],
            None,
            scripted(scripts, 3),
        ),
        routed(&[CHILD, inner], &[outer], Some(&gate), scripted(scripts, 4)),
        routed(&[CHILD, "NEST_R4"], &[], None, scripted(scripts, 5)),
        routed(&["NEST_LAUNCHED"], &[CHILD], None, scripted(scripts, 6)),
    ];
    let mut args = Vec::new();
    for (n, script) in queue.iter().enumerate() {
        let file = probe.dir("queue").join(format!("{n}.sse"));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&mock_dir, &args);
    let done = Arc::new(AtomicBool::new(false));
    let opener = open_when(mock_dir.join("mock.jsonl"), gate, done.clone(), |records| {
        let second = records.iter().find(|r| {
            let body = r["bodyUtf8"].as_str().unwrap_or_default();
            r["type"] == "request"
                && body.contains(CHILD)
                && body.contains("Spawn a nested agent.")
                && body.contains("toolu_ag_nest_sub1")
        });
        second.is_some_and(|second| {
            (records.iter()).any(|r| r["type"] == "response" && r["seq"] == second["seq"])
        })
    });
    let step = &run["steps"][0];
    let prompt = step["input"][0]["text"].str();
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", prompt),
        keys("submit-run", &["Enter"]),
        wait_for_within("after-nest", "NEST_R7", 60_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    done.store(true, Ordering::SeqCst);
    opener.join().unwrap();
    let requests = mock.finish();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("after-nest"));

    // AC2: the launch and its end in the main transcript; nothing of the inner call.
    for n in [6, 8, 9, 11, 13, 17] {
        assert_eq!(row(&capture, "after-nest", n), recorded(step, n), "row {n}");
    }
    let finished = recorded(step, 15);
    let finished = finished.trim_end_matches(|c: char| c.is_ascii_digit() || c == 's');
    assert!(row(&capture, "after-nest", 15).starts_with(finished));
    let screen = capture.screen("after-nest")["rows"].strings();
    assert!(!screen.iter().any(|row| row.contains("Inner agent")));

    // AC1: the requests, in the recorded order but for the title request this build does not
    // send; the outer sub-agent's second request and the inner one's first go out together.
    let bodies: Vec<Value> = requests.iter().map(body).collect();
    let order: Vec<&str> = bodies.iter().map(nested_conversation).collect();
    let recorded_order: Vec<&str> = (expected["requests"]["order"].array().iter())
        .skip(1)
        .map(|line| line.str().split_whitespace().nth(1).unwrap())
        .map(|word| word.trim_end_matches(','))
        .collect();
    assert_eq!(recorded_order.len(), 7);
    let mut racing = order.clone();
    if racing.len() == 7 && racing[3..5] == ["inner", "outer"] {
        racing.swap(3, 4);
    }
    assert_eq!(racing, recorded_order, "{order:?}");
    let of = |name: &str| -> Vec<&Value> {
        (bodies.iter())
            .filter(|body| nested_conversation(body) == name)
            .collect()
    };
    let (main, outers, inners) = (of("main"), of("outer"), of("inner"));
    let subagent_tools: Vec<String> = (expected["requests"]["subagentTools"].array().iter())
        .map(|name| name.str().to_owned())
        .filter(|name| name != "DeferredToolPlaceholder")
        .collect();
    assert_eq!(tool_names(outers[0]), subagent_tools);
    assert_eq!(tool_names(inners[0]), subagent_tools);
    assert!(tool_names(main[0]).contains(&"AskUserQuestion".to_owned()));
    let inner_launch = result_text(outers[1], "toolu_ag_nest_sub1");
    let outer_launch = result_text(main[1], "toolu_ag_nest_1");
    assert!(inner_launch.starts_with("Async agent launched successfully."));
    assert_eq!(inners.len(), 1);
    let notice = |body: &Value| last_user_blocks(body).join("\n");
    // The comparator's own words in a notice are Ryuzi's own in its notices (ADR 0025).
    let own_words = "[SYSTEM NOTIFICATION - NOT USER INPUT]";
    // The inner end in the outer sub-agent's next request, with the inner call's ID.
    let inner_end = notice(outers[2]);
    for marker in expected["notifications"][0]["markers"]
        .array()
        .iter()
        .map(Json::str)
    {
        let marker = match marker {
            _ if marker == own_words => continue,
            "toolu_ag_nest_sub1" => "<tool-use-id>toolu_ag_nest_sub1</tool-use-id>".to_owned(),
            "completed" => "<status>completed</status>".to_owned(),
            other => other.to_owned(),
        };
        assert!(inner_end.contains(&marker), "{marker} in {inner_end}");
    }
    assert!(inner_end.contains("<result>NEST_R5</result>"));
    // The outer end in the main conversation: no tool-use-id element.
    let outer_end = notice(main[2]);
    for marker in expected["notifications"][1]["markers"]
        .array()
        .iter()
        .map(Json::str)
    {
        let marker = match marker {
            _ if marker == own_words => continue,
            "completed" => "<status>completed</status>".to_owned(),
            other => other.to_owned(),
        };
        assert!(outer_end.contains(&marker), "{marker} in {outer_end}");
    }
    assert!(outer_end.contains("<result>NEST_R6</result>"));
    assert!(!outer_end.contains("<tool-use-id>"), "{outer_end}");

    // AC3: the metadata of both sub-agents.
    let mut metadata = Vec::new();
    let mut folders = vec![probe.profile.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if let Some(id) = name
                .strip_prefix("agent-")
                .and_then(|rest| rest.strip_suffix(".meta.json"))
            {
                let meta: Value =
                    serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
                metadata.push((id.to_owned(), meta));
            }
        }
    }
    assert_eq!(metadata.len(), 2);
    let find = |description: &str| {
        (metadata.iter())
            .find(|(_, meta)| meta["description"] == description)
            .unwrap_or_else(|| panic!("the metadata of {description}"))
    };
    let (outer_id, _) = find("Outer agent");
    let (inner_id, _) = find("Inner agent");
    assert_eq!(task_id(&inner_end), *inner_id);
    assert_eq!(task_id(&outer_end), *outer_id);
    assert!(inner_launch
        .lines()
        .any(|line| line == format!("agentId: {inner_id}")));
    assert!(outer_launch
        .lines()
        .any(|line| line == format!("agentId: {outer_id}")));
    for recorded_meta in expected["files"]["metadata"].array() {
        let (_, meta) = find(recorded_meta["description"].str());
        let Json::Object(members) = recorded_meta else {
            unreachable!()
        };
        for (key, value) in members {
            let expected_value = match key.as_str() {
                "parentAgentId" => json!(outer_id),
                _ => serde_json::from_str::<Value>(&value.to_text()).unwrap(),
            };
            assert_eq!(
                meta[key], expected_value,
                "{key} of {}",
                meta["description"]
            );
        }
        if recorded_meta.get("parentAgentId").is_none() {
            assert!(meta.get("parentAgentId").is_none());
        }
    }
}
