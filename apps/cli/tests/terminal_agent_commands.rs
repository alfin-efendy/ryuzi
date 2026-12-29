//! The shell's commands for sub-agents: /subtask sends a fork of the conversation off and its
//! result comes back (tests/fixtures/background/subtask-command-120x40.json), /agents prints the
//! notice that it was removed (agents-command-with-project-agent-120x40.json), /bashes opens
//! what /tasks opens (bashes-command-120x40.json, subagent-tasks-120x40.json), and /list-agents
//! lists the Session and its sub-agents, beside ListAgents and SendMessage
//! (list-agents-command-120x40.json, list-agents-and-send-message-120x40.json). A background
//! sub-agent launches one of its own and waits for its end (nested-agents-120x40.json), and one
//! with isolation works in a worktree of its own (agent-shell-offer-120x40.json).

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, forward, keys, observe_text, post, text, tree, wait_for, wait_for_within,
    Capture, Probe, Step,
};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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

/// The shell says at launch which observer a hook keeps from starting, as print mode does, and
/// the conversation goes on without it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_launch_names_an_observer_that_a_hook_keeps_from_starting() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "LEAD-DONE");
    let hook = json!({"Stop": [{"hooks": [{"type": "command", "command": "exit 0"}]}]});
    let types = json!({
        "lead": {"description": "D", "prompt": "LEAD_PROMPT", "observer": "hooked"},
        "hooked": {"description": "D", "prompt": "HOOKED_PROMPT", "hooks": hook},
    });
    let types = types.to_string();
    let args = ["--model", MODEL, "--agents", &types, "--agent", "lead"];
    let mut steps = vec![
        wait_for("told", "Agent type 'hooked' was not started"),
        text("prompt", "Say done."),
        keys("send", &["Enter"]),
        wait_for("done", "LEAD-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("RYUZI_EXPERIMENTAL_OBSERVER_AGENTS", "1".to_owned()),
    ];
    let capture = probe.launch_with(&args, &ws, (120, 40), &steps, &env);
    let screen = capture.screen("told")["rows"].strings().join("\n");
    let words = screen.split_whitespace().collect::<Vec<_>>().join(" ");
    let said = "its definition sets hooks, which is not supported yet for a sub-agent";
    assert!(words.contains(said), "{screen}");
    let first = mock.finish()[0]["bodyUtf8"].str().to_owned();
    assert!(first.contains("LEAD_PROMPT"), "{first}");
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

/// What the launching Turn of [`bashes_mock`] is asked.
const BASHES_PROMPT: &str = "Run the sub-agent.";

/// The mock of [`bashes_opens_what_tasks_opens`], holding every event until a tick, with the
/// recorded `scripts` of bashes-command-120x40.json: the Agent call, the Turn's reply after it,
/// the sub-agent's reply and the notification's. The Turn's request after the call and the
/// sub-agent's first one leave together and reach the mock in either order, so each reply names
/// the request it answers: the Turn's holds the call's ID and the prompt, the sub-agent's only its
/// task. The sub-agent's waits for `gate` as well, so that it takes none of the events released
/// for the Turn's. Each reply is [`REPLY_EVENTS`] events: a text is one delta.
fn bashes_mock(probe: &Probe, scripts: &Json, gate: &Path) -> MockProvider {
    let agent = &scripts[0]["toolUse"];
    let id = agent["id"].str();
    let said = |n: usize| text_script(scripts[n]["id"].str(), scripts[n]["text"].str());
    let call = tool_use_script(
        scripts[0]["id"].str(),
        id,
        agent["name"].str(),
        &agent["input"].to_text(),
    );
    let queue = [
        routed(&[BASHES_PROMPT], &[id], None, call),
        routed(&[id], &["task-notification"], None, said(1)),
        routed(&[], &[BASHES_PROMPT], Some(gate), said(2)),
        routed(&["task-notification"], &[], None, said(3)),
    ];
    let mut args = vec!["--manual-ticks".to_owned()];
    for (n, script) in queue.iter().enumerate() {
        let file = probe.dir("queue").join(format!("{n}.sse"));
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&probe.dir("mock"), &args)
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
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let gate = probe.dir("gate").join("open");
    let mock = bashes_mock(&probe, scripts, &gate);
    let tick =
        |label, count: usize| post(label, &format!("{}/__mock/tick?n={count}", mock.base_url()));
    let (launched, done) = (scripts[1]["text"].str(), scripts[3]["text"].str());
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-bas", "/bas"),
        wait_for("list-bas", "❯\u{a0}/bas"),
        text("type-bashes", "hes"),
        wait_for("list-bashes", "❯\u{a0}/bashes"),
        keys("list-clear", &["Backspace"; 7]),
        text("type-launched", BASHES_PROMPT),
        keys("submit-launched", &["Enter"]),
        tick("launch replies", 2 * REPLY_EVENTS),
        wait_for("launched", launched),
        text("type-running", "/bashes"),
        keys("open-running", &["Enter"]),
        wait_for("bashes-running", "← to go back"),
        keys("close-running", &["Escape"]),
        wait_for("bashes-esc-1", "● main"),
        tick("agent and notification replies", 2 * REPLY_EVENTS),
        wait_for_within("done", done, 20_000),
        text("type-ended", "/bashes"),
        keys("open-ended", &["Enter"]),
        wait_for("bashes-ended", "Earlier in this session"),
        keys("close-ended", &["Escape"]),
        wait_for("bashes-esc-2", "/tasks to see subagents"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    // The sub-agent's request waits at its gate while the Turn's reply streams, and the ticks that
    // follow release its reply: the gate opens with the step before them.
    let capture = probe.launch_observed(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
        |record| {
            if record["label"].str() == "bashes-esc-1" {
                fs::write(&gate, "").unwrap();
            }
        },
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
    // Ryuzi names the effort of a sub-agent's requests after its Model (ADR 0096).
    const EFFORT: &str = " · medium effort";
    let without_effort = |label: &str, n: usize| row(&capture, label, n).replace(EFFORT, "");
    // With one running sub-agent: its detail, as /tasks shows it; its runtime is an observation.
    let running = step("bashes-running");
    let tasks_running = tasks_step("tasks-running");
    for n in [33, 36, 37, 39] {
        assert_eq!(recorded(&running, n), recorded(&tasks_running, n));
        assert_eq!(row(&capture, "bashes-running", n), recorded(&running, n));
    }
    let kind = row(&capture, "bashes-running", 34);
    assert!(
        kind.starts_with("  general-purpose · ") && kind.ends_with(&format!(" · Opus 5.5{EFFORT}")),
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
        assert_eq!(without_effort("bashes-ended", n), recorded(&ended, n));
    }
    let closed = step("bashes-esc-2");
    for n in [37, 39] {
        assert_eq!(row(&capture, "bashes-esc-2", n), recorded(&closed, n));
    }
}

/// The Turn's request after the Agent call and the sub-agent's first one leave together and reach
/// the mock in either order. The Turn takes the launch reply with the events released for it, and
/// the sub-agent's reply stays held until its gate opens, also when the sub-agent's request
/// arrives first. The mock handed its replies out by arrival: that request took the launch reply
/// and the events, and the Turn waited for a reply that no longer came (gate flake: mock replies
/// by arrival while sub-agents run).
#[test]
fn bashes_mock_answers_each_request_whichever_arrives_first() {
    let fixture = common::fixture("background/bashes-command-120x40.json");
    let scripts = &fixture["launches"][0]["provider"]["scripts"];
    let agent = &scripts[0]["toolUse"];
    let (id, task) = (agent["id"].str(), agent["input"]["prompt"].str());
    let probe = Probe::new();
    let gate = probe.dir("gate").join("open");
    let mock = bashes_mock(&probe, scripts, &gate);
    // What the test releases at its launch: the Agent call and the Turn's reply after it.
    mock.tick(2 * REPLY_EVENTS);
    let call = json!({"type":"tool_use","id":id,"name":agent["name"].str(),
        "input":{"prompt":task}});
    let result = json!({"type":"tool_result","tool_use_id":id,
        "content":"Async agent launched successfully.\nagentId: a0123456789abcdef"});
    let launch = json!([
        {"role":"user","content":BASHES_PROMPT},
        {"role":"assistant","content":[call]},
        {"role":"user","content":[result]},
    ]);
    let called = mock.ask(json!([{"role":"user","content":BASHES_PROMPT}]));
    // The sub-agent's first request reaches the mock before the Turn's.
    let child = mock.send(json!([{"role":"user","content":task}]));
    let turn = mock.ask(launch);
    fs::write(&gate, "").unwrap();
    mock.tick(REPLY_EVENTS);
    let child = child.answer();
    let said = |script: usize| (200, scripts[script]["text"].str().to_owned());
    assert_eq!(
        [called, turn, child],
        [(200, String::new()), said(1), said(2)]
    );
}

/// `row` with the Session's drawn name and ref, `ws-` with two and six hexadecimal characters,
/// written as the fixtures' placeholders, and an age as `{age}`.
fn masked(row: &str) -> String {
    let mut row = row.to_owned();
    if let Some(at) = row.find("ws-") {
        let drawn = &row[at + 3..];
        let hex = |s: &str| s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
        if drawn.len() >= 11
            && hex(&drawn[..2])
            && &drawn[2..4] == " ["
            && hex(&drawn[4..10])
            && drawn[10..].starts_with(']')
        {
            row.replace_range(at..at + 14, "ws-{suffix} [{short}]");
        }
    }
    if let Some(at) = row.find("started ") {
        if let Some(end) = row[at..].find(" ago") {
            let range = at + "started ".len()..at + end;
            if row[range.clone()]
                .strip_suffix(['s', 'm', 'h', 'd'])
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                row.replace_range(range, "{age}");
            }
        }
    }
    row
}

#[test]
fn list_agents_masks_only_valid_ages() {
    assert_eq!(masked("started 12s ago"), "started {age} ago");
    for invalid in ["", "soon", "s", "12", "12ms"] {
        let row = format!("started {invalid} ago");
        assert_eq!(masked(&row), row);
    }
}

/// The `count` rows from the `nth` row (from 0) that reads `first` on the screen after `label`,
/// masked.
fn rows_from(capture: &Capture, label: &str, first: &str, nth: usize, count: usize) -> Vec<String> {
    let rows: Vec<String> = capture.screen(label)["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let at = (rows.iter().enumerate())
        .filter(|(_, row)| *row == first)
        .nth(nth)
        .unwrap_or_else(|| panic!("{first} #{nth} after {label}: {rows:#?}"))
        .0;
    rows[at..at + count].iter().map(|row| masked(row)).collect()
}

/// The recorded rows `from..from + count` of `step`, masked, with Ryuzi named (ADR 0003).
fn recorded_rows(step: &Json, from: usize, count: usize) -> Vec<String> {
    (from..from + count)
        .map(|n| masked(&recorded(step, n)).replace("Claude sessions", "Ryuzi sessions"))
        .collect()
}

/// A queued script `script` that only a request holding `marker` takes, held until `gate`
/// exists.
fn held_script(marker: &str, gate: &std::path::Path, script: &str) -> String {
    format!("@match {marker}\n@hold {}\n\n{script}", gate.display())
}

/// A tool_result block `id` of a request's conversation.
fn result_of(body: &Value, id: &str) -> Value {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|message| message["content"].as_array().cloned().unwrap_or_default())
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("{id}"))
}

/// The command recording keeps all schema constraints. The earlier tool recording
/// keeps the input members, types, required list and whether other members are allowed.
/// Descriptions are Ryuzi's own (ADR 0079).
fn check_messaging_schema(tool: &Value, fixture: &Json, earlier: &Json) {
    let name = tool["name"].as_str().unwrap();
    let recorded = |source: &Json| {
        let schema = &source["expected"]["definitions"][name]["input_schema"];
        serde_json::from_str::<Value>(&schema.to_text()).unwrap()
    };
    let mut schema = tool["input_schema"].clone();
    let mut expected = recorded(fixture);
    for (key, value) in [
        ("description", &mut schema),
        ("descriptionLength", &mut expected),
    ] {
        for field in value["properties"].as_object_mut().unwrap().values_mut() {
            assert!(field.as_object_mut().unwrap().remove(key).is_some());
        }
    }
    assert_eq!(schema, expected);
    schema.as_object_mut().unwrap().remove("$schema");
    for field in schema["properties"].as_object_mut().unwrap().values_mut() {
        field
            .as_object_mut()
            .unwrap()
            .retain(|key, _| key == "type");
    }
    assert_eq!(schema, recorded(earlier));
}

enum ListingCase {
    Named,
    NamesDisabled,
    Unnamed,
}

/// fixtures/background/list-agents-command-120x40.json (names-1, and nonames-1 with
/// RYUZI_DISABLE_SUBAGENT_NAMES set, ADR 0004): /list-agents names this Session and lists no
/// agent, then the background sub-agent called with the name alpha as running and as
/// completed. The unnamed case uses the launch and agent ID form from
/// list-agents-and-send-message-120x40.json (run 3). All three follow its Turns:
/// ToolSearch for ListAgents and SendMessage, an empty ListAgents, the launch; after the end,
/// ListAgents with the completed agent, then SendMessage to a missing name, to `*`, to an
/// address with an at sign and to alpha, which has ended and so is resumed (ticket 57), where it
/// has that name; its resumed run ends and notifies once more. The sub-agent's reply waits for a gate the test opens after the
/// running listing, so the order is the recording's whatever the load. Ryuzi's prose (the
/// caveat, the reminder, the listing's sentences, the guidance) is compared by the facts named
/// beside each check (ADR 0025 as amended by ADR 0079).
fn list_agents_and_sends(case: ListingCase) {
    let disabled = matches!(case, ListingCase::NamesDisabled);
    let unnamed = matches!(case, ListingCase::Unnamed);
    let fixture = common::fixture("background/list-agents-command-120x40.json");
    let launch = &fixture["launches"][if disabled { 2 } else { 0 }];
    let step = |label: &str| {
        launch["steps"]
            .array()
            .iter()
            .find(|step| step["label"].str() == label)
            .unwrap()
            .clone()
    };
    let earlier = common::fixture("background/list-agents-and-send-message-120x40.json");
    let run3 = &earlier["launches"][2];
    let scripts = &launch["provider"]["scripts"];
    let agent = if unnamed {
        &run3["provider"]["scripts"][2]["toolUse"]
    } else {
        &scripts[0]["toolUse"]
    };
    let text_of = |id: &str| {
        (scripts.array().iter())
            .find(|script| script.get("id").is_some_and(|found| found.str() == id))
            .unwrap()["text"]
            .str()
            .to_owned()
    };
    let (launched, worker) = (text_of("msg_f1209_launched"), text_of("msg_f1209_sub"));
    let (noted, sent) = (text_of("msg_f1209_noted"), text_of("msg_f1209_sent"));
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let gate = probe.dir("gate").join("release");
    let use_script = |id: &str, name: &str, input: Value| {
        tool_use_script(&format!("msg_{id}"), id, name, &input.to_string())
    };
    let prompt = agent["input"]["prompt"].str();
    let marker = format!("\"text\":\"{prompt}\"");
    let send = |to: &str, message: &str| serde_json::json!({"to": to, "message": message});
    let queue = [
        held_script(&marker, &gate, &text_script("msg_sub", &worker)),
        use_script(
            "toolu_ts",
            "ToolSearch",
            serde_json::json!({"query": "select:ListAgents,SendMessage"}),
        ),
        use_script("toolu_la1", "ListAgents", serde_json::json!({})),
        tool_use_script(
            "msg_agent",
            agent["id"].str(),
            agent["name"].str(),
            &agent["input"].to_text(),
        ),
        text_script("msg_launched", &launched),
        text_script("msg_noted", &noted),
        use_script("toolu_la2", "ListAgents", serde_json::json!({})),
        use_script("toolu_sm1", "SendMessage", send("nobody", "Say HELLO.")),
        use_script("toolu_sm2", "SendMessage", send("*", "Say HELLO.")),
        use_script(
            "toolu_sm3",
            "SendMessage",
            send("@general-purpose", "Say AGAIN_DONE."),
        ),
        use_script("toolu_sm4", "SendMessage", send("alpha", "Say HELLO.")),
        // The resumed sub-agent's request and the main one after the sends start together.
        routed(&[], &[CHILD], None, text_script("msg_sent", &sent)),
        routed(
            &[CHILD],
            &[],
            None,
            text_script("msg_resumed", "RESUMED_DONE"),
        ),
        text_script("msg_renoted", "RENOTED"),
    ];
    let mut args = Vec::new();
    for (i, script) in queue.iter().enumerate() {
        let path = probe.dir("queue").join(format!("{i:02}.sse"));
        fs::write(&path, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(path.display().to_string());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-empty", "/list-agents"),
        keys("submit-empty", &["Enter"]),
        wait_for("list-empty", "messaging itself is available."),
        text("type-launch", "Start a worker."),
        keys("submit-launch", &["Enter"]),
        wait_for("launch", &launched),
        text("type-running", "/list-agents"),
        keys("submit-running", &["Enter"]),
        wait_for("list-running", "[running]"),
        post("release", &format!("{}/__mock/tick?n=0", mock.base_url())),
        wait_for_within("finished", &noted, 30_000),
        text("type-completed", "/list-agents"),
        keys("submit-completed", &["Enter"]),
        wait_for("list-completed", "[completed]"),
        text("type-sends", "Send the messages."),
        keys("submit-sends", &["Enter"]),
        wait_for_within("sends", &sent, 20_000),
    ];
    // The send to alpha, which has ended, resumes it (ticket 57).
    if !unnamed {
        steps.push(wait_for_within("resumed", "RENOTED", 30_000));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let mut env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    if disabled {
        env.push(("RYUZI_DISABLE_SUBAGENT_NAMES", "1".to_owned()));
    }
    // The tick the release step posts opens the sub-agent's gate.
    let log = probe.dir("mock").join("mock.jsonl");
    let done = AtomicBool::new(false);
    /// Ends the gate's watch when the launch returns or fails.
    struct Done<'a>(&'a AtomicBool);
    impl Drop for Done<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let capture = std::thread::scope(|scope| {
        scope.spawn(|| {
            let start = Instant::now();
            while !done.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(180) {
                if fs::read_to_string(&log).is_ok_and(|log| log.contains(r#""type":"tick""#)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            fs::write(&gate, "").unwrap();
        });
        let _done = Done(&done);
        probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &env)
    });
    let requests: Vec<Json> = mock
        .finish()
        .into_iter()
        .filter(|record| record["type"].str() == "request")
        .collect();
    assert_eq!(capture.exit_code(), 0);
    for label in [
        "list-empty",
        "launch",
        "list-running",
        "finished",
        "list-completed",
        "sends",
    ] {
        assert!(capture.waited(label), "{label}");
    }

    // The three listings, under their command's line (list-empty rows 6-10, list-running
    // 21-25, list-completed 30-34).
    let listing = |label: &str, nth: usize, from: usize| {
        assert_eq!(
            rows_from(&capture, label, "❯ /list-agents", nth, 5),
            recorded_rows(&step(label), from, 5),
            "{label}"
        );
    };
    listing("list-empty", 0, 6);
    if !unnamed {
        listing("list-running", 1, 21);
        listing("list-completed", 2, 30);
    }
    // The sends' rows: no row for ToolSearch or ListAgents, a row under each of the first two
    // SendMessage calls (names-1 sends rows 28-30, nonames-1 rows 21-23), and the at sign's
    // (list-agents-and-send-message-120x40.json run 3 row 17).
    let sends = step("sends");
    let Json::Object(rows) = &sends["rows"] else {
        panic!("sends rows");
    };
    let first = (rows.iter())
        .find(|(_, row)| row.str() == "❯ Send the messages.")
        .unwrap()
        .0
        .parse()
        .unwrap();
    let mut expected = recorded_rows(&sends, first, 3);
    expected.push(recorded(&run3["steps"][0], 17));
    // The send by name to alpha, which has ended, resumes it, as nonames-1 showed (row 24); with
    // no name given there is no agent to reach.
    let nonames = fixture["launches"][2]["steps"].array().iter();
    let mut nonames = nonames.filter(|step| step["label"].str() == "sends");
    let resumed = recorded(nonames.next().unwrap(), 24);
    expected.push(match unnamed {
        true => "  ⎿ \u{a0}Not sent — no agent named 'alpha' is reachable.".to_owned(),
        false => resumed,
    });
    assert_eq!(
        rows_from(&capture, "sends", "❯ Send the messages.", 0, 5),
        expected
    );

    let bodies: Vec<Value> = requests
        .iter()
        .map(body)
        .filter(|body| body["model"] == MODEL)
        .collect();
    let is_sub = |body: &Value| body["messages"][0].to_string().contains(prompt);
    let main: Vec<&Value> = bodies.iter().filter(|body| !is_sub(body)).collect();
    let subs: Vec<&Value> = bodies.iter().filter(|body| is_sub(body)).collect();
    let runs = if unnamed { 1 } else { 2 };
    assert_eq!(main.len(), 10 + runs, "main requests");
    assert_eq!(subs.len(), runs, "sub-agent requests");
    // ListAgents is offered to main directly in its recorded place, restricted to Ryuzi's tools;
    // SendMessage only from the request after the search, as an ordinary tool (ADR 0058).
    let main_tools: Vec<String> = fixture["expected"]["requests"]["mainTools"]
        .strings()
        .into_iter()
        .filter(|name| common::SHELL_OFFERED.contains(&name.as_str()) || name == "ListAgents")
        .collect();
    assert!(main_tools.contains(&"ListAgents".to_owned()));
    assert_eq!(tool_names(main[0]), main_tools);
    let mut searched = main_tools.clone();
    let at = (searched.iter())
        .position(|name| name.as_str() > "SendMessage")
        .unwrap();
    searched.insert(at, "SendMessage".into());
    assert_eq!(tool_names(main[1]), searched);
    let send = main[1]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "SendMessage")
        .unwrap();
    assert!(send.get("defer_loading").is_none());
    check_messaging_schema(send, &fixture, &earlier);
    // Guidance facts (ADR 0079): how to find a recipient and when to wait for a reply.
    let guidance = send["description"].as_str().unwrap();
    assert!(guidance.contains("ListAgents") && guidance.contains("agent ID"));
    assert!(guidance.contains("Do not wait") && guidance.contains("arrives later"));
    let listed = main[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "ListAgents")
        .unwrap();
    check_messaging_schema(listed, &fixture, &earlier);
    assert!(listed.get("defer_loading").is_none());
    // The sub-agent is offered neither; SendMessage is announced to both as deferred.
    let sub_tools = tool_names(subs[0]);
    let child: Vec<_> = fixture["expected"]["requests"]["subagentTools"]
        .strings()
        .into_iter()
        .filter(|name| common::SUBAGENT_OFFERED.contains(&name.as_str()))
        .collect();
    assert_eq!(sub_tools, child);
    assert!(!(sub_tools.iter()).any(|name| name == "ListAgents" || name == "SendMessage"));
    for body in [main[0], subs[0]] {
        let environment = texts(&body["messages"][1]).concat();
        let announced = environment
            .split("\n\n")
            .find(|part| part.starts_with("The following deferred tools"))
            .unwrap();
        assert!(
            announced.lines().any(|line| line == "SendMessage"),
            "{announced}"
        );
    }
    // The command's blocks before the prompt: Ryuzi's caveat, the command as recorded, Ryuzi's
    // reminder; facts: the output went to the user and not to the Model, ListAgents shows it.
    let blocks = texts(&main[0]["messages"][0]);
    let n = blocks.len();
    let recorded_blocks = &launch["commandBlocks"]["blocks"];
    assert_eq!(blocks[n - 1], recorded_blocks[3]["text"].str());
    assert_eq!(blocks[n - 3], recorded_blocks[1]["text"].str());
    let caveat = &blocks[n - 4];
    assert!(caveat.starts_with("<local-command-caveat>"), "{caveat}");
    assert!(caveat.ends_with("</local-command-caveat>\n"), "{caveat}");
    let reminder = &blocks[n - 2];
    assert!(reminder.starts_with("<system-reminder>\n"), "{reminder}");
    assert!(reminder.ends_with("\n</system-reminder>\n"), "{reminder}");
    assert!(reminder.contains("/list-agents") && reminder.contains("ListAgents"));
    assert!(reminder.contains("not to you"), "{reminder}");
    // ToolSearch gives both definitions as text (ADR 0058).
    let last = main.last().unwrap();
    let found = result_of(last, "toolu_ts")["content"]
        .as_str()
        .unwrap()
        .to_owned();
    let definitions: Vec<Value> = found
        .strip_prefix("<functions>\n")
        .unwrap()
        .strip_suffix("\n</functions>")
        .unwrap()
        .lines()
        .map(|line| {
            let json = line
                .strip_prefix("<function>")
                .unwrap()
                .strip_suffix("</function>")
                .unwrap();
            serde_json::from_str(json).unwrap()
        })
        .collect();
    let hits = earlier["expected"]["searchResult"]["content"].array();
    assert_eq!(definitions.len(), hits.len());
    for (definition, hit) in definitions.iter().zip(hits) {
        assert_eq!(definition["name"], hit["tool_name"].str());
    }
    assert_eq!(definitions[0]["parameters"], listed["input_schema"]);
    assert_eq!(definitions[1]["parameters"], send["input_schema"]);
    // The empty listing (listResults[0]; facts: this Session's name and ref, no agent
    // reachable) and the one with the completed agent (listResult textEnd).
    let empty = result_of(last, "toolu_la1")["content"]
        .as_str()
        .unwrap()
        .to_owned();
    let lists = &earlier["expected"]["listResults"];
    let (own, rest) = empty.split_once("\n\n").unwrap();
    assert!(
        masked(own).starts_with(lists[0]["content"]["textStart"].str()),
        "{own}"
    );
    assert!(rest.starts_with("No agent is reachable"), "{rest}");
    assert!(own.contains("ref in the brackets") && rest.contains("no other Ryuzi session"));
    let full = result_of(last, "toolu_la2")["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(own, full.split_once("\n\n").unwrap().0);
    let launch_result = result_of(last, agent["id"].str())["content"]
        .as_str()
        .unwrap()
        .to_owned();
    let id = launch_result
        .split("agentId: ")
        .nth(1)
        .unwrap()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap();
    assert!(!id.is_empty());
    let end = if unnamed {
        lists[1]["content"]["textEnd"]
            .str()
            .replace("{agentId}", id)
    } else {
        let digest =
            ring::digest::digest(&ring::digest::SHA256, format!("subagent:{id}").as_bytes());
        let reference: String = digest.as_ref()[..3]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        launch["listResult"]["textEnd"]
            .str()
            .replace("{ref}", &reference)
    };
    assert_eq!(
        masked(&format!("\n\n{}", full.split_once("\n\n").unwrap().1)),
        masked(&end)
    );
    // A missing name: one JSON object without the error mark; `*` and the at sign: refused.
    let answer_of = |result: &Value| -> Value {
        assert!(result.get("is_error").is_none());
        let content = &result["content"];
        assert!(content.is_array(), "expected one text block, got {content}");
        let blocks = content.as_array().unwrap();
        let recorded = earlier["launches"][1]["toolResults"][1]["content"].array();
        assert_eq!(blocks.len(), recorded.len());
        assert_eq!(blocks[0]["type"], recorded[0]["type"].str());
        serde_json::from_str(blocks[0]["text"].as_str().unwrap()).unwrap()
    };
    let missing = result_of(last, "toolu_sm1");
    let answer = answer_of(&missing);
    assert_eq!(answer["success"], false);
    let message = answer["message"].as_str().unwrap();
    assert!(
        message.starts_with("No agent named 'nobody' is reachable.\n"),
        "{message}"
    );
    assert!(message.contains("ListAgents") && message.contains("everyone you can message"));
    // nonames-1 resumed alpha, with either setting here.
    let alpha = answer_of(&result_of(last, "toolu_sm4"));
    let message = alpha["message"].as_str().unwrap();
    if unnamed {
        assert_eq!(alpha["success"], false);
        assert!(message.starts_with("No agent named 'alpha' is reachable.\n"));
    } else {
        assert_eq!(alpha["success"], true);
        assert_eq!(message, "Resuming agent alpha");
        assert_eq!(alpha["resumedAgentId"], id);
    }
    for (id, recorded) in [
        ("toolu_sm2", &launch["sendResults"][1]),
        ("toolu_sm3", &run3["toolResults"][2]),
    ] {
        let refused = result_of(last, id);
        assert_eq!(refused["is_error"], true);
        assert_eq!(refused["content"], recorded["content"].str());
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn list_agents_lists_the_session_and_its_sub_agent_and_sends_are_refused() {
    list_agents_and_sends(ListingCase::Named);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn list_agents_is_the_same_with_sub_agent_names_switched_off() {
    list_agents_and_sends(ListingCase::NamesDisabled);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn list_agents_lists_an_unnamed_sub_agent_by_its_launch_id() {
    list_agents_and_sends(ListingCase::Unnamed);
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
/// is written. The outer sub-agent starts at its call (ADR 0091 as amended 2026-12-22); its first
/// reply waits until 1 s after the main follow-up was answered, so that it still runs when the
/// launching Turn ends, as recorded.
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
    let outer_gate = mock_dir.join("outer.gate");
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
            Some(&outer_gate),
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
    let answered = std::sync::Mutex::new(None::<Instant>);
    let outer_opener = open_when(mock_dir.join("mock.jsonl"), outer_gate, done.clone(), {
        move |records| {
            let follow_up = records.iter().find(|r| {
                let body = r["bodyUtf8"].as_str().unwrap_or_default();
                r["type"] == "request" && body.contains("toolu_ag_nest_1") && !body.contains(CHILD)
            });
            let replied = follow_up.is_some_and(|follow_up| {
                (records.iter()).any(|r| r["type"] == "response" && r["seq"] == follow_up["seq"])
            });
            let mut answered = answered.lock().unwrap();
            if replied && answered.is_none() {
                *answered = Some(Instant::now());
            }
            answered.is_some_and(|at| at.elapsed() >= Duration::from_secs(1))
        }
    });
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
    outer_opener.join().unwrap();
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
    // The outer sub-agent starts at its call, so its first request races the main follow-up.
    if racing.len() == 7 && racing[1..3] == ["outer", "main"] {
        racing.swap(1, 2);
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

/// The launch `label` of send-message-delivery-120x40.json.
fn delivery_launch(label: &str) -> Json {
    let fixture = common::fixture("background/send-message-delivery-120x40.json");
    let launches = fixture["launches"].array().iter();
    let mut found = launches.filter(|launch| launch["label"].str() == label);
    found.next().expect("the recorded launch").clone()
}

/// The recorded reply `entry` of a delivery case as the mock's events.
fn delivery_script(entry: &Json, id: &str) -> String {
    match entry.get("toolUse") {
        Some(tool) => tool_use_script(
            id,
            tool["id"].str(),
            tool["name"].str(),
            &tool["input"].to_text(),
        ),
        None => text_script(id, entry["text"].str()),
    }
}

/// The mock of `queue`, each script a file under the probe's folder.
fn delivery_mock(probe: &Probe, queue: &[String]) -> MockProvider {
    let mut args = Vec::new();
    for (n, script) in queue.iter().enumerate() {
        let file = probe.dir("queue").join(format!("{n:02}.sse"));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&probe.dir("mock"), &args)
}

/// Whether the mock's `records` hold a response to a request whose body holds each of `marks`.
fn answered(records: &[Value], marks: &[&str]) -> bool {
    let request = records.iter().find(|r| {
        let body = r["bodyUtf8"].as_str().unwrap_or_default();
        r["type"] == "request" && marks.iter().all(|mark| body.contains(mark))
    });
    request.is_some_and(|request| {
        (records.iter()).any(|r| r["type"] == "response" && r["seq"] == request["seq"])
    })
}

/// The rows of the screen after step `label`, without trailing spaces.
fn screen_rows(capture: &Capture, label: &str) -> Vec<String> {
    (capture.screen(label)["rows"].array().iter())
        .map(|row| row.str().trim_end().to_owned())
        .collect()
}

/// The `toolUseResult` the Session's journal under `probe`'s profile keeps for the call `id`.
fn journaled(probe: &Probe, id: &str) -> Value {
    let root = probe.profile.join("projects");
    let journals = tree(&root).into_iter().filter(|p| p.ends_with(".jsonl"));
    let records: Vec<Value> = journals
        .flat_map(|path| {
            let text = fs::read_to_string(root.join(path)).unwrap();
            let lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
            lines.collect::<Vec<Value>>()
        })
        .collect();
    let mut found = (records.iter()).filter(|record| {
        record["message"]["content"][0]["tool_use_id"] == id
            && record.get("toolUseResult").is_some()
    });
    found.next().expect("the call's result")["toolUseResult"].clone()
}

/// The row under the launch that shows a send's answer and those it wraps onto, joined.
fn answer_rows(rows: &[String]) -> String {
    let at = rows
        .iter()
        .position(|row| row.starts_with("  ⎿ \u{a0}Message queued"));
    let at = at.unwrap_or_else(|| panic!("no row of the answer: {rows:#?}"));
    // A wrapped row is five cells in; the right-aligned time of a detailed view is not.
    let wrapped = rows[at + 1..]
        .iter()
        .take_while(|row| row.len() - row.trim_start().len() == 5);
    std::iter::once(&rows[at])
        .chain(wrapped)
        .map(|row| row.trim_start_matches("  ⎿ \u{a0}").trim())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The texts of the system messages of `body` that hold the marker.
fn framed(body: &Value) -> Vec<String> {
    (body["messages"].as_array().unwrap().iter())
        .filter(|message| message["role"] == "system")
        .flat_map(texts)
        .filter(|text| text.contains("MARKER_56"))
        .collect()
}

/// f12-background-and-delegated-work/56 AC1 and AC2 (send-message-delivery-120x40.json, t-send):
/// in the shell a send to the running sub-agent alpha shows its answer under the launch, with no
/// row of the call, and the agent's panel row counts the queued message; alpha's held Read reply
/// released, its next request holds the message once, after the Read's result. The answer's first
/// sentence is the recording's; its other sentences are Ryuzi's (ADR 0025; facts: nothing was
/// moved to the background, so the message waits for that round, and alpha is resumed with it if
/// it ends first).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_message_reaches_a_running_sub_agent_in_the_shell() {
    send_in_the_shell("t-send");
}

/// f12-background-and-delegated-work/56 AC1 (send-message-delivery-120x40.json, t-nonames): with
/// sub-agent names switched off the lookup by name, the answer, its row and the delivery are the
/// same. Ryuzi leaves the variable unread, under its own name (ADR 0004).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_message_reaches_the_named_sub_agent_with_names_switched_off() {
    send_in_the_shell("t-nonames");
}

/// Replays the recorded launch `label`, one send to the running sub-agent alpha; t-send expands
/// the transcript after it.
fn send_in_the_shell(label: &str) {
    let launch = delivery_launch(label);
    let expands = label == "t-send";
    let queue = &launch["queue"];
    let (main, child) = (&queue["main"], &queue["CHILD_ALPHA"]);
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    fs::write(ws.join("note.txt"), "NOTE_CONTENT_56\n").unwrap();
    let gate = probe.dir("gate").join("child");
    let of_child = [CHILD, "CHILD_ALPHA"];
    let mut scripts: Vec<String> = (main.array().iter().enumerate())
        .map(|(n, entry)| {
            let script = delivery_script(entry, &format!("msg_main{n}"));
            routed(&[], &[CHILD], None, script)
        })
        .collect();
    scripts.extend(child.array().iter().enumerate().map(|(n, entry)| {
        let hold = (n == 0).then_some(gate.as_path());
        let script = delivery_script(entry, &format!("msg_child{n}"));
        routed(&of_child, &[], hold, script)
    }));
    let mock = delivery_mock(&probe, &scripts);
    let done = Arc::new(AtomicBool::new(false));
    let opener = open_when(
        probe.dir("mock").join("mock.jsonl"),
        gate,
        done.clone(),
        |records| records.iter().any(|record| record["type"] == "tick"),
    );
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", launch["prompt"].str()),
        keys("submit-run", &["Enter"]),
        // The count of the queued message comes while the Turn still runs, and the launch's row says
        // how to manage the agent once that has ended.
        wait_for_within("ended", "Backgrounded agent (↓ to manage", 30_000),
        wait_for_within("sent", "· 1 queued", 30_000),
        post("release", &format!("{}/__mock/tick?n=0", mock.base_url())),
        wait_for_within("noted", "NOTED", 30_000),
    ];
    if expands {
        steps.extend([
            keys("expanded", &["Ctrl+O"]),
            wait_for("detail", "Showing detailed transcript"),
            keys("collapsed", &["Ctrl+O"]),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let mut env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    if label == "t-nonames" {
        let recorded = launch["env"]["CLAUDE_CODE_DISABLE_SUBAGENT_NAMES"].str();
        env.push(("RYUZI_DISABLE_SUBAGENT_NAMES", recorded.to_owned()));
    }
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &env);
    done.store(true, Ordering::SeqCst);
    opener.join().unwrap();
    let requests: Vec<Value> = mock.finish().iter().map(body).collect();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("noted"));

    let sent = screen_rows(&capture, "sent");
    let recorded = &launch["steps"].array()[0]["rows"];
    let recorded_answer = recorded["10"].str().trim_start_matches("  ⎿ \u{a0}");
    let first = &recorded_answer[..recorded_answer.find(" tool round.").unwrap() + 12];
    let answer = answer_rows(&sent);
    assert!(answer.starts_with(first), "{answer}");
    assert!(
        answer.contains("was moved to the background")
            && answer.contains("waits for that round")
            && answer.contains("finishes before that round, it is resumed with the message"),
        "{answer}"
    );
    assert!(
        !sent.iter().any(|row| row.contains("SendMessage")),
        "{sent:#?}"
    );
    // The launch's rows as recorded, the answer's row right under them.
    let launched = sent.iter().position(|row| row == recorded["8"].str());
    let launched = launched.expect("the launch's row");
    assert_eq!(sent[launched + 1], recorded["9"].str());
    assert!(
        sent[launched + 2].starts_with("  ⎿ \u{a0}Message queued"),
        "{sent:#?}"
    );
    // The panel's row of the agent ends as the recorded one does, with the queued message.
    let panel = sent
        .iter()
        .find(|row| row.contains("◯ "))
        .expect("the panel");
    assert!(
        panel.contains("Worker Alpha") && panel.ends_with("s · 1 queued"),
        "{panel}"
    );
    // Ctrl+O: the answer right under the launch's prompt, then a blank row and the time, as
    // recorded.
    if expands {
        let detail = screen_rows(&capture, "detail");
        let expanded = &launch["steps"].array()[2]["rows"];
        let prompt = detail.iter().position(|row| row == expanded["11"].str());
        let prompt = prompt.expect("the launch's prompt");
        assert!(
            detail[prompt + 1].starts_with("  ⎿ \u{a0}Message queued"),
            "{detail:#?}"
        );
        let blank = (detail[prompt + 1..].iter())
            .position(String::is_empty)
            .unwrap();
        let time = &detail[prompt + 1 + blank + 1];
        assert!(time.ends_with("claude-opus-5-5"), "{detail:#?}");
    }
    // Once delivered, and alpha ended, the same row of the answer stays, under Ctrl+O too.
    let after: &[&str] = if expands {
        &["noted", "detail"]
    } else {
        &["noted"]
    };
    for label in after {
        let rows = screen_rows(&capture, label);
        assert_eq!(answer_rows(&rows), answer, "{label}");
        assert!(
            !rows.iter().any(|row| row.ends_with("1 queued")),
            "{rows:#?}"
        );
    }

    let child: Vec<&Value> = (requests.iter())
        .filter(|body| body.to_string().contains(CHILD))
        .collect();
    assert_eq!(child.len(), 2);
    assert!(framed(child[0]).is_empty());
    let delivered = framed(child[1]);
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].matches("MARKER_56").count(), 1);
    assert!(result_text(child[1], "toolu_alpha_read").contains("NOTE_CONTENT_56"));
    let answered = result_text(requests.last().unwrap(), "toolu_f1256_sm");
    let answered: Value = serde_json::from_str(&answered).unwrap();
    assert_eq!(answered["success"], true);
    assert_eq!(answered["pin"]["name"], "alpha");
    // The journal keeps the answer as an object, without queuedForAgent: it says what was moved.
    assert_eq!(answered.get("queuedForAgent"), None);
    assert_eq!(journaled(&probe, "toolu_f1256_sm"), answered);
}

/// f12-background-and-delegated-work/56 (send-message-delivery-120x40.json, t-ping): a send
/// while the sub-agent's command runs moves the command to the background, so that the message
/// reaches its next request at once, and the answer says so.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_message_moves_a_sub_agents_running_command_in_the_shell() {
    let answer = move_in_the_shell(false);
    assert!(
        answer.contains("command it is running was moved to the background")
            && answer.contains("does not wait for it"),
        "{answer}"
    );
}

/// f12-background-and-delegated-work/56: a message sent while the sub-agent waits for its Model
/// moves nothing by then, and moves the command the sub-agent starts next once that has run for
/// two seconds (chunk-debmregp.js `oZt`; read from source, unmeasured). The replies are t-ping's.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_message_that_waits_moves_a_later_command_in_the_shell() {
    let answer = move_in_the_shell(true);
    assert!(
        answer.contains("Nothing it is running was moved to the background")
            && answer.contains("unless a command it runs is moved sooner"),
        "{answer}"
    );
}

/// Replays t-ping, with the send before the sub-agent's command when `first`, else once the
/// command has run for as long as in the recording, and gives the send's answer. The command is
/// moved and not stopped: the sub-agent's next request holds the message, and the sub-agent waits
/// for the command's end before it finishes, and hears of it. Ryuzi starts a sub-agent once the
/// Turn that launched it has ended, so the send is a second prompt's here. Facts of the command's
/// result, in Ryuzi's words: moved to the background with this ID, so that a message can reach the
/// sub-agent, not interrupted, its output file, a notification at its end, not to be started
/// twice, readable with Read.
fn move_in_the_shell(first: bool) -> String {
    let launch = delivery_launch("t-ping");
    let queue = &launch["queue"];
    let (main, child) = (queue["main"].array(), queue["CHILD_ALPHA"].array());
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    fs::write(ws.join("note.txt"), "NOTE_CONTENT_56\n").unwrap();
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    fs::write(
        ws.join(".ryuzi/settings.local.json"),
        r#"{"permissions":{"allow":["Read","Bash(ping:*)"]}}"#,
    )
    .unwrap();
    // Holds the send's reply, or the sub-agent's command until the send was answered.
    let gate = probe.dir("gate").join("held");
    let hold = |held: bool| held.then_some(gate.as_path());
    let of_child = [CHILD, "CHILD_ALPHA"];
    let of_main = |script: String| routed(&[], &[CHILD], None, script);
    // The recorded main replies, with a reply that ends the launching Turn between them.
    let mut scripts = vec![
        of_main(delivery_script(&main[1], "msg_main_agent")),
        of_main(text_script("msg_main_launched", "LAUNCHED_56")),
        of_main(delivery_script(&main[0], "msg_main_search")),
        routed(
            &[],
            &[CHILD],
            hold(!first),
            delivery_script(&main[2], "msg_main_send"),
        ),
    ];
    let ends = main[3..].iter().enumerate();
    scripts.extend(
        ends.map(|(n, entry)| of_main(delivery_script(entry, &format!("msg_main_end{n}")))),
    );
    // The command, the recorded Read and final reply after it moved, then the spare reply that
    // answers the notification of its end.
    scripts.extend(child.iter().enumerate().map(|(n, entry)| {
        let script = delivery_script(entry, &format!("msg_child{n}"));
        routed(&of_child, &[], hold(first && n == 0), script)
    }));
    let mock = delivery_mock(&probe, &scripts);
    let done = Arc::new(AtomicBool::new(false));
    // The send's reply comes four seconds after the command was asked for, as recorded: it can
    // be moved from its third second on.
    let log = probe.dir("mock").join("mock.jsonl");
    let asked = std::sync::Mutex::new(None::<Instant>);
    let opener = open_when(log, gate.clone(), done.clone(), move |records| {
        if first {
            return answered(records, &["\"tool_use_id\":\"toolu_f1256_sm\""]);
        }
        if !answered(records, &[CHILD, "CHILD_ALPHA"]) {
            return false;
        }
        let since = *asked.lock().unwrap().get_or_insert_with(Instant::now);
        since.elapsed() > Duration::from_secs(4)
    });
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Start a worker."),
        keys("submit-run", &["Enter"]),
        wait_for("launched", "LAUNCHED_56"),
        text("type-send", "Message it."),
        keys("submit-send", &["Enter"]),
        wait_for_within("sent", "SENT_DONE", 30_000),
        wait_for_within("noted", "NOTED", 60_000),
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
    let requests: Vec<Value> = mock.finish().iter().map(body).collect();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("noted"));

    let child: Vec<&Value> = (requests.iter())
        .filter(|body| body.to_string().contains(CHILD))
        .collect();
    assert_eq!(child.len(), 4);
    let moved = result_text(child[1], "toolu_alpha_bash");
    let id = moved.split("(ID: ").nth(1).expect("the ID");
    let id = id.split(')').next().unwrap();
    let output = format!("{id}.output");
    for fact in [
        "moved to the background",
        "message",
        "not interrupted",
        output.as_str(),
        "notified",
        "do not start a second",
        "Read",
    ] {
        assert!(moved.contains(fact), "{fact}: {moved}");
    }
    assert_eq!(framed(child[1]).len(), 1);
    // The command ran to its end, and the sub-agent heard of it before it finished.
    let told = last_user_blocks(child[3]).join("\n");
    assert!(
        told.contains(&format!("<task-id>{id}</task-id>"))
            && told.contains("completed (exit code 0)"),
        "{told}"
    );
    // The main conversation hears of alpha once, with the reply that followed the command's end.
    let notices: Vec<String> = (requests.iter())
        .filter(|body| !body.to_string().contains(CHILD))
        .map(|body| last_user_blocks(body).join("\n"))
        .filter(|text| text.contains("<task-notification>"))
        .collect();
    assert_eq!(notices.len(), 1, "{notices:#?}");
    assert!(notices[0].contains("ALPHA_SPARE"), "{}", notices[0]);
    answer_rows(&screen_rows(&capture, "sent"))
}

/// The launch `label` of agent-resume-120x40.json.
fn resume_launch(label: &str) -> Json {
    let fixture = common::fixture("background/agent-resume-120x40.json");
    let launches = fixture["launches"].array().iter();
    let mut found = launches.filter(|launch| launch["label"].str() == label);
    found.next().expect("the recorded launch").clone()
}

/// What a resume replay left: the capture, the Provider requests and the probe.
struct Resumed {
    capture: Capture,
    requests: Vec<Value>,
    probe: Probe,
}

impl Resumed {
    /// The requests of the sub-agent, in order.
    fn child(&self) -> Vec<&Value> {
        (self.requests.iter())
            .filter(|body| body.to_string().contains(CHILD))
            .collect()
    }

    /// The sub-agent's journal as the roles and first words of its user and assistant records,
    /// with its metadata.
    fn transcript(&self) -> (Vec<(String, String)>, Value) {
        let root = self.probe.profile.join("projects");
        let files = tree(&root);
        let of = |end: &str| {
            let found = (files.iter()).find(|p| p.contains("/subagents/") && p.ends_with(end));
            let path = found.unwrap_or_else(|| panic!("no {end} in {files:?}"));
            fs::read_to_string(root.join(path)).unwrap()
        };
        let records = of(".jsonl");
        let said = (records.lines())
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|record| matches!(record["type"].as_str(), Some("user" | "assistant")))
            .map(|record| {
                let content = &record["message"]["content"];
                let block = content.get(0).unwrap_or(content);
                let words = (block.as_str().map(str::to_owned))
                    .or_else(|| block["text"].as_str().map(str::to_owned))
                    .or_else(|| block["name"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| block["type"].as_str().unwrap().to_owned());
                (record["type"].as_str().unwrap().to_owned(), words)
            })
            .collect();
        (said, serde_json::from_str(&of(".meta.json")).unwrap())
    }
}

/// The recorded replies of `launch` in the order Ryuzi asks for them: it starts a sub-agent once
/// the Turn that launched it has ended, so a reply that ends that Turn follows the launch.
/// `holds` gives the gate of the sub-agent's reply `n`, if any.
fn resume_queue<'a>(
    launch: &Json,
    main: &[usize],
    holds: impl Fn(usize) -> Option<&'a Path>,
) -> Vec<String> {
    let recorded = launch["queue"]["main"].array();
    let mut scripts: Vec<String> = [0, 1]
        .map(|n| delivery_script(&recorded[n], &format!("msg_launch{n}")))
        .into_iter()
        .chain([text_script("msg_launched", "LAUNCHED_57")])
        .chain(
            main.iter()
                .map(|n| delivery_script(&recorded[*n], &format!("msg_main{n}"))),
        )
        .map(|script| routed(&[], &[CHILD], None, script))
        .collect();
    let child = launch["queue"]["CHILD_ALPHA"].array().iter();
    scripts.extend(child.enumerate().map(|(n, entry)| {
        let script = delivery_script(entry, &format!("msg_child{n}"));
        routed(&[CHILD, "CHILD_ALPHA"], &[], holds(n), script)
    }));
    scripts
}

fn resume_workspace(probe: &Probe) -> PathBuf {
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    fs::write(ws.join("note.txt"), "NOTE_CONTENT_57\n").unwrap();
    ws
}

/// The rows of `screen` from the one that starts with `first` to the next blank one.
fn block(screen: &[String], first: &str, nth: usize) -> Vec<String> {
    let mut at = screen
        .iter()
        .enumerate()
        .filter(|(_, row)| row.starts_with(first));
    let (at, _) = at
        .nth(nth)
        .unwrap_or_else(|| panic!("{first}: {screen:#?}"));
    screen[at..]
        .iter()
        .take_while(|row| !row.is_empty())
        .cloned()
        .collect()
}

/// The recorded rows of step `label`, in screen order, without trailing spaces.
fn resume_rows(launch: &Json, label: &str) -> Vec<String> {
    let mut steps = launch["steps"].array().iter();
    let step = steps
        .find(|step| step["label"].str() == label)
        .expect("the step");
    let Json::Object(rows) = &step["rows"] else {
        panic!("rows");
    };
    let mut rows: Vec<(usize, String)> = (rows.iter())
        .map(|(n, row)| (n.parse().unwrap(), row.str().to_owned()))
        .collect();
    rows.sort();
    rows.into_iter().map(|(_, row)| row).collect()
}

/// A row's `· Ns` as `· {n}s`, and the number.
fn aged(row: &str) -> (String, u64) {
    let (head, age) = row.rsplit_once(" · ").expect("an age");
    let n = age.trim_end_matches('s').parse().expect("seconds");
    (format!("{head} · {{n}}s"), n)
}

/// f12-background-and-delegated-work/57 AC1 and AC3 (agent-resume-120x40.json, t-done): in the
/// shell, the send that resumes alpha from the Turn its notification starts shows 'Resuming agent
/// alpha' under the finished row, alpha's panel row returns, and its second end shows a finished
/// row that counts from the launch. Its next request is its history, the Read's result included,
/// its report and then the message; its journal gets the message and the next report, and its
/// metadata is finished again under the launching call.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_ended_sub_agent_is_resumed_by_a_message_in_the_shell() {
    let launch = resume_launch("t-done");
    let probe = Probe::new();
    let ws = resume_workspace(&probe);
    let gate = probe.dir("gate").join("again");
    // Alpha's second report waits until the screen of the send was taken.
    let scripts = resume_queue(&launch, &[3, 4, 5], |n| (n == 2).then_some(gate.as_path()));
    let mock = delivery_mock(&probe, &scripts);
    let done = Arc::new(AtomicBool::new(false));
    let opener = open_when(
        probe.dir("mock").join("mock.jsonl"),
        gate.clone(),
        done.clone(),
        |records| records.iter().any(|record| record["type"] == "tick"),
    );
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Start a worker and message it."),
        keys("submit-run", &["Enter"]),
        wait_for_within("sent", "SENT_DONE", 30_000),
        post("release", &format!("{}/__mock/tick?n=0", mock.base_url())),
        wait_for_within("noted", "NOTED_FINAL", 30_000),
        keys("expanded", &["Ctrl+O"]),
        wait_for("detail", "Showing detailed transcript"),
        keys("collapsed", &["Ctrl+O"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &env);
    done.store(true, Ordering::SeqCst);
    opener.join().unwrap();
    let requests = mock.finish().iter().map(body).collect();
    let resumed = Resumed {
        capture,
        requests,
        probe,
    };
    assert_eq!(resumed.capture.exit_code(), 0);
    assert!(resumed.capture.waited("noted"));

    // The finished row with the send's answer right under it, as recorded, and no row of the
    // call itself.
    let recorded = resume_rows(&launch, "sent");
    let theirs = block(&recorded, "● Agent \"Worker Alpha\" finished", 0);
    let sent = screen_rows(&resumed.capture, "sent");
    let mine = block(&sent, "● Agent \"Worker Alpha\" finished", 0);
    assert_eq!(aged(&mine[0]).0, aged(&theirs[0]).0);
    // The fixture keeps no blank row, so its block runs on past the answer's.
    assert_eq!(mine[1..], theirs[1..2], "{sent:#?}");
    assert!(
        !sent.iter().any(|row| row.contains("SendMessage")),
        "{sent:#?}"
    );
    // Alpha's row is back in the panel while its resumed run goes on.
    let panel = sent.iter().find(|row| row.contains("◯ "));
    assert!(
        panel.is_some_and(|row| row.contains("Worker Alpha")),
        "{sent:#?}"
    );
    // Both ends, the second counted from the launch.
    let noted = screen_rows(&resumed.capture, "noted");
    let ends: Vec<(String, u64)> = (noted.iter())
        .filter(|row| row.starts_with("● Agent \"Worker Alpha\" finished"))
        .map(|row| aged(row))
        .collect();
    assert_eq!(ends.len(), 2, "{noted:#?}");
    assert!(ends[1].1 >= ends[0].1, "{ends:?}");
    assert!(noted.iter().any(|row| row == "● NOTED_FINAL"), "{noted:#?}");
    assert!(!noted.iter().any(|row| row.contains("◯ ")), "{noted:#?}");

    let child = resumed.child();
    assert_eq!(child.len(), 3);
    let before = child[1]["messages"].as_array().unwrap();
    let after = child[2]["messages"].as_array().unwrap();
    assert_eq!(after.len(), before.len() + 2, "{after:#?}");
    let without_caching = |message: &Value| (message["role"].clone(), texts(message));
    for (old, new) in before.iter().zip(after) {
        assert_eq!(without_caching(old), without_caching(new));
    }
    assert_eq!(texts(&after[before.len()]), ["ALPHA_REPORT_1"]);
    let prompt = texts(after.last().unwrap()).concat();
    assert!(
        prompt.contains("\nMARKER_57: also report other.txt.\n"),
        "{prompt}"
    );
    assert!(result_text(child[2], "toolu_alpha_read").contains("NOTE_CONTENT_57"));

    let (said, meta) = resumed.transcript();
    let recorded = launch["transcript"]["records"].array();
    assert_eq!(said.len(), recorded.len(), "{said:#?}");
    for (mine, theirs) in said.iter().zip(recorded) {
        assert_eq!(mine.0, theirs["type"].str());
    }
    assert!(said[4].1.contains("MARKER_57"), "{said:#?}");
    assert_eq!(said[5].1, "ALPHA_REPORT_2");
    assert_eq!(meta["finished"], true);
    assert_eq!(meta["toolUseId"], "toolu_f1257_ag");
    assert_eq!(meta.get("stoppedByUser"), None);
    assert_eq!(
        journaled(&resumed.probe, "toolu_f1257_sm")["revivedAgentId"],
        journaled(&resumed.probe, "toolu_f1257_sm")["resumedAgentId"]
    );
}

/// f12-background-and-delegated-work/57 AC2 (agent-resume-120x40.json, t-race): a message sent
/// while alpha's last reply is held is queued, with the facts that finishing first resumes it;
/// alpha finishes, its notification starts a Turn, and it is resumed with the message once and
/// notifies again. Ryuzi starts a sub-agent once the Turn that launched it has ended, so the send
/// is a second prompt's here.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_message_left_when_a_sub_agent_ends_resumes_it_once_in_the_shell() {
    let launch = resume_launch("t-race");
    let probe = Probe::new();
    let ws = resume_workspace(&probe);
    let gate = probe.dir("gate").join("report");
    let scripts = resume_queue(&launch, &[2, 3, 4, 5], |n| {
        (n == 1).then_some(gate.as_path())
    });
    let mock = delivery_mock(&probe, &scripts);
    let done = Arc::new(AtomicBool::new(false));
    // Alpha's last reply is released once the send was answered.
    let opener = open_when(
        probe.dir("mock").join("mock.jsonl"),
        gate.clone(),
        done.clone(),
        |records| records.iter().any(|record| record["type"] == "tick"),
    );
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Start a worker and message it."),
        keys("submit-run", &["Enter"]),
        wait_for_within("launched", "LAUNCHED_57", 30_000),
        text("type-send", "Message it."),
        keys("submit-send", &["Enter"]),
        wait_for_within("sent", "SENT_DONE", 30_000),
        post("release", &format!("{}/__mock/tick?n=0", mock.base_url())),
        wait_for_within("noted", "NOTED_TWO", 30_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &env);
    done.store(true, Ordering::SeqCst);
    opener.join().unwrap();
    let requests = mock.finish().iter().map(body).collect();
    let resumed = Resumed {
        capture,
        requests,
        probe,
    };
    assert_eq!(resumed.capture.exit_code(), 0);
    assert!(resumed.capture.waited("noted"));

    let sent = screen_rows(&resumed.capture, "sent");
    let answer = answer_rows(&sent);
    let recorded = resume_rows(&launch, "sent");
    let theirs = answer_rows(&recorded);
    let first = &theirs[..theirs.find(" tool round.").unwrap() + " tool round.".len()];
    assert!(answer.starts_with(first), "{answer}");
    for fact in [
        "it is resumed with the message",
        "another notification",
        "wait for that notification before you send it again",
    ] {
        assert!(answer.contains(fact), "{fact}: {answer}");
    }
    assert!(
        sent.iter().any(|row| row.ends_with("· 1 queued")),
        "{sent:#?}"
    );
    let noted = screen_rows(&resumed.capture, "noted");
    let ends = (noted.iter())
        .filter(|row| row.starts_with("● Agent \"Worker Alpha\" finished"))
        .count();
    assert_eq!(ends, 2, "{noted:#?}");

    let child = resumed.child();
    assert_eq!(child.len(), 3);
    let marked = |body: &Value| body["messages"].to_string().matches("MARKER_57").count();
    assert_eq!(
        child.iter().map(|body| marked(body)).collect::<Vec<_>>(),
        [0, 0, 1]
    );
    // The first notification names the launching call, the second none.
    let told = resumed.requests.last().unwrap()["messages"].to_string();
    assert_eq!(told.matches("<task-notification>").count(), 2, "{told}");
    assert_eq!(told.matches("<tool-use-id>").count(), 1, "{told}");
    let (said, meta) = resumed.transcript();
    assert_eq!(said.len(), 6, "{said:#?}");
    assert_eq!(meta["finished"], true);
}

/// f12-background-and-delegated-work/57 AC1 (agent-resume-120x40.json, t-userstop): a sub-agent
/// the person stopped in the agents panel is not resumed: the send's row reads the recorded first
/// sentence and Ryuzi's facts, alpha gets no further request, and its metadata says who stopped
/// it. The send by agent ID is checked by the engine's tests.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agent_the_person_stopped_is_not_resumed_in_the_shell() {
    let launch = resume_launch("t-userstop");
    let probe = Probe::new();
    let ws = resume_workspace(&probe);
    // Alpha's first reply is never released.
    let gate = probe.dir("gate").join("never");
    let scripts = resume_queue(&launch, &[3, 5], |n| (n == 0).then_some(gate.as_path()));
    let mock = delivery_mock(&probe, &scripts);
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Start a worker."),
        keys("submit-run", &["Enter"]),
        wait_for_within("launched", "LAUNCHED_57", 30_000),
        keys("panel", &["Down"]),
        keys("row", &["Down"]),
        wait_for("focused", "x to stop"),
        keys("stop", &["x"]),
        keys("closed", &["Escape"]),
        text("type-send", "Message it."),
        keys("submit-send", &["Enter"]),
        wait_for_within("sent", "SENT_DONE", 30_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    let capture = probe.launch_with(&["--model", MODEL], &ws, (120, 40), &steps, &env);
    let requests = mock.finish().iter().map(body).collect();
    let resumed = Resumed {
        capture,
        requests,
        probe,
    };
    assert_eq!(resumed.capture.exit_code(), 0);
    assert!(resumed.capture.waited("sent"));

    let sent = screen_rows(&resumed.capture, "sent");
    let at = (sent.iter())
        .position(|row| row.starts_with("  ⎿ \u{a0}Agent \"alpha\""))
        .unwrap_or_else(|| panic!("no row of the refusal: {sent:#?}"));
    let row = [&sent[at][..], sent[at + 1].trim()].join(" ");
    let row = row.trim_start_matches("  ⎿ \u{a0}");
    assert!(
        row.starts_with("Agent \"alpha\" was stopped and was not resumed. ")
            && row.contains("cancelled")
            && row.contains("only if the user asks"),
        "{row}"
    );
    assert_eq!(resumed.child().len(), 1);
    let (_, meta) = resumed.transcript();
    assert_eq!(meta["stoppedByUser"], true);
}

/// The mock's arguments that queue each of `scripts` as a reply, in order.
fn queued_replies(probe: &Probe, scripts: &[String]) -> Vec<String> {
    let mut args = Vec::new();
    for (n, script) in scripts.iter().enumerate() {
        let file = probe.dir("queue").join(format!("{n}.sse"));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    args
}

/// Dogfood finding 2026-12-22 22:30 (spec f12-background-and-delegated-work R3, R4): a
/// background sub-agent starts at the Agent call that launches it, as the comparator's does
/// (subagent-escape-120x40.json, run-1: the sub-agent's request is answered while the main
/// conversation's follow-up is held), so its request goes out while the launching Turn still
/// runs, and the footer lists it while the Turn runs (background-controls-120x40.json,
/// busy-agent-once). The main follow-up is held until 3 s after the sub-agent's request came, or
/// 60 s; the sub-agent's reply until the main follow-up is released.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_sub_agent_runs_beside_its_launching_turn() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock_dir = probe.dir("mock");
    let (main_gate, child_gate) = (mock_dir.join("main.gate"), mock_dir.join("child.gate"));
    let input = json!({
        "description": "Beside the turn",
        "prompt": "Say BESIDE_DONE.",
        "subagent_type": "general-purpose",
    });
    let queue = [
        routed(
            &[],
            &[CHILD, "toolu_bt_1"],
            None,
            tool_use_script("msg_bt_1", "toolu_bt_1", "Agent", &input.to_string()),
        ),
        routed(
            &["toolu_bt_1"],
            &[CHILD, "MAIN_HELD"],
            Some(&main_gate),
            text_script("msg_bt_2", "MAIN_HELD"),
        ),
        routed(
            &[CHILD],
            &[],
            Some(&child_gate),
            text_script("msg_bt_3", "BESIDE_REPLY"),
        ),
        routed(
            &["MAIN_HELD"],
            &[CHILD],
            None,
            text_script("msg_bt_4", "NOTIFIED"),
        ),
    ];
    let args = queued_replies(&probe, &queue);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&mock_dir, &args);
    let done = Arc::new(AtomicBool::new(false));
    let log = mock_dir.join("mock.jsonl");
    let stop = done.clone();
    let opener = std::thread::spawn(move || {
        let started = Instant::now();
        let mut child_seen = None;
        while !stop.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(150) {
            let records: Vec<Value> = (fs::read_to_string(&log).unwrap_or_default().lines())
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect();
            let child = records.iter().any(|r| {
                r["type"] == "request" && r["bodyUtf8"].as_str().unwrap_or_default().contains(CHILD)
            });
            if child && child_seen.is_none() {
                child_seen = Some(Instant::now());
            }
            let waited = child_seen.is_some_and(|seen| seen.elapsed() >= Duration::from_secs(3));
            if !main_gate.exists() && (waited || started.elapsed() >= Duration::from_secs(60)) {
                fs::write(&main_gate, "").unwrap();
            }
            if main_gate.exists() && records.iter().any(|r| r["type"] == "released") {
                fs::write(&child_gate, "").unwrap();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Run the sub-agent."),
        keys("submit-run", &["Enter"]),
        observe_text("footer", "general-purpose  Beside the turn", 20_000),
        wait_for_within("after-run", "NOTIFIED", 150_000),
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
    let log = mock.finish_log();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("after-run"));
    let request = |child: bool| {
        log.iter().find(|r| {
            r["type"].str() == "request" && {
                let body = r["bodyUtf8"].str();
                body.contains(CHILD) == child && (child || body.contains("toolu_bt_1"))
            }
        })
    };
    let child_sent = request(true).map(|r| r["tMs"].integer());
    let main_released = request(false).and_then(|main| {
        let released = log
            .iter()
            .find(|r| r["type"].str() == "released" && r["seq"].integer() == main["seq"].integer());
        released.map(|r| r["tMs"].integer())
    });
    assert!(
        child_sent
            .zip(main_released)
            .is_some_and(|(sent, released)| sent < released),
        "the sub-agent's request at {child_sent:?} ms, the main follow-up released at \
         {main_released:?} ms"
    );
    let footer = capture.screen("footer")["rows"].strings();
    assert!(capture.waited("footer"), "no footer row: {footer:#?}");
    assert!(
        !footer.iter().any(|row| row.contains("MAIN_HELD")),
        "the Turn had ended: {footer:#?}"
    );
    // The sub-agent's journal keeps its reply beside its prompt.
    let mut kept = Vec::new();
    let mut folders = vec![probe.profile.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.starts_with("agent-") && name.ends_with(".jsonl") {
                kept.push(fs::read_to_string(&path).unwrap());
            }
        }
    }
    let [journal] = kept.as_slice() else {
        panic!("one sub-agent journal: {kept:?}");
    };
    assert!(
        (journal.lines()).any(|line| line.contains("assistant") && line.contains("BESIDE_REPLY")),
        "{journal}"
    );
}

/// Dogfood finding 2026-12-22 22:30 (spec f12-background-and-delegated-work R12): in the shell,
/// as in print mode, a background sub-agent's chosen Model resolves among the Session's
/// Providers at its call. One that none of them offers is refused as the call's result, the
/// refusal `--model` gets for it, and no request goes out for the sub-agent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_sub_agents_unresolvable_model_is_refused_at_its_call() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock_dir = probe.dir("mock");
    let input = json!({
        "description": "Probe the model",
        "prompt": "Say MODEL_DONE.",
        "subagent_type": "general-purpose",
    });
    let queue = [
        routed(
            &[],
            &[CHILD, "toolu_md_1"],
            None,
            tool_use_script("msg_md_1", "toolu_md_1", "Agent", &input.to_string()),
        ),
        routed(
            &["toolu_md_1"],
            &[CHILD, "MAIN_AFTER"],
            None,
            text_script("msg_md_2", "MAIN_AFTER"),
        ),
        routed(&[CHILD], &[], None, text_script("msg_md_3", "MODEL_DONE")),
        routed(
            &["MAIN_AFTER"],
            &[CHILD],
            None,
            text_script("msg_md_4", "NOTIFIED"),
        ),
    ];
    let args = queued_replies(&probe, &queue);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&mock_dir, &args);
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Run the sub-agent."),
        keys("submit-run", &["Enter"]),
        wait_for_within("after-run", "MAIN_AFTER", 60_000),
        // Time for a sub-agent that was launched to send and be told.
        observe_text("settled", "NOTIFIED", 5_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("RYUZI_SUBAGENT_MODEL", "nosuch::probe-model".to_owned()),
        ],
    );
    let requests = mock.finish();
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("after-run"));
    let bodies: Vec<Value> = requests.iter().map(body).collect();
    let sent: Vec<&Value> = (bodies.iter())
        .filter(|body| body.to_string().contains(CHILD))
        .map(|body| &body["model"])
        .collect();
    assert!(
        sent.is_empty(),
        "the sub-agent sent its requests for {sent:?}"
    );
    let follow_up = (bodies.iter())
        .find(|body| {
            let text = body.to_string();
            text.contains("toolu_md_1") && !text.contains(CHILD)
        })
        .expect("the main follow-up");
    let result = result_text(follow_up, "toolu_md_1");
    assert!(
        result.contains("Not logged in to provider: nosuch"),
        "the call's result: {result:?}"
    );
}

/// Dogfood finding 2026-12-23 02:01 (spec f12-background-and-delegated-work R12): in the shell, as
/// in print mode, a background sub-agent whose call names a Model family runs on the ID of its
/// newest Model (ADR 0099), not on the family's name, which the Anthropic API refuses with 404.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_sub_agents_family_goes_out_as_its_newest_model_id() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock_dir = probe.dir("mock");
    let input = json!({
        "description": "Probe the model",
        "prompt": "Say MODEL_DONE.",
        "subagent_type": "general-purpose",
        "model": "sonnet",
    });
    let queue = [
        routed(
            &[],
            &[CHILD, "toolu_md_1"],
            None,
            tool_use_script("msg_md_1", "toolu_md_1", "Agent", &input.to_string()),
        ),
        routed(
            &["toolu_md_1"],
            &[CHILD, "MAIN_AFTER"],
            None,
            text_script("msg_md_2", "MAIN_AFTER"),
        ),
        routed(&[CHILD], &[], None, text_script("msg_md_3", "MODEL_DONE")),
        routed(
            &["MAIN_AFTER"],
            &[CHILD],
            None,
            text_script("msg_md_4", "NOTIFIED"),
        ),
    ];
    let args = queued_replies(&probe, &queue);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&mock_dir, &args);
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("type-run", "Run the sub-agent."),
        keys("submit-run", &["Enter"]),
        wait_for_within("after-run", "MAIN_AFTER", 60_000),
        wait_for_within("notified", "NOTIFIED", 60_000),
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
    assert!(capture.waited("notified"));
    let bodies: Vec<Value> = requests.iter().map(body).collect();
    let sent: Vec<&Value> = (bodies.iter())
        .filter(|body| body.to_string().contains(CHILD))
        .map(|body| &body["model"])
        .collect();
    assert_eq!(sent, [&json!("claude-sonnet-5-6")]);
}

/// The folder that holds git, from this process's PATH.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// What git prints in `dir`, with a probe-local home and no system configuration.
fn git(probe: &Probe, dir: &Path, args: &[&str]) -> String {
    let output = Command::new(git_folder().join("git.exe"))
        .args(args)
        .current_dir(dir)
        .env("HOME", &probe.home)
        .env("USERPROFILE", &probe.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("run git");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?}: {stderr}");
    String::from_utf8(output.stdout).unwrap()
}

/// What only a fork's requests hold: Ryuzi's directive of a fork.
const FORK: &str = "You are a fork of the conversation above:";
/// The call that starts the isolated sub-agent or fork, and its calls.
const ISOLATED: &str = "toolu_isolated";
const LOOKED: &str = "toolu_look";
const WROTE: &str = "toolu_write";
/// Typed while git makes the worktree.
const DRAFT: &str = "typed while the worktree is made";

/// What a recorded case of agent-shell-offer-120x40.json comes to in the shell.
struct Isolated {
    case: Json,
    probe: Probe,
    ws: PathBuf,
    capture: Capture,
    /// The requests of the main conversation and those of the sub-agent or fork.
    main: Vec<Value>,
    child: Vec<Value>,
}

impl Isolated {
    /// Runs the recorded case `name`, whose sub-agent `marker` tells from the main conversation:
    /// it looks at its checkout, makes a file when `writes`, and reports. A hook of the
    /// repository holds the new worktree until the test has read the screen on which the person's
    /// draft shows: the main conversation's reply, which the draft follows, waits for the hook
    /// to have started, and the hook for the test, at most a minute.
    fn run(name: &str, marker: &str, writes: bool) -> Isolated {
        let fixture = common::fixture("background/agent-shell-offer-120x40.json");
        let mut launches = fixture["launches"].array().iter();
        let case = launches.find(|case| case["case"].str() == name).unwrap();
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        fs::write(ws.join("README.md"), "probe\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "Probe"],
            &["config", "user.email", "probe@example.invalid"],
            &["add", "-A"],
            &["commit", "-q", "-m", "first"],
        ] {
            git(&probe, &ws, args);
        }
        let gate = probe.dir("gate");
        let [making, shown, late] = ["making", "shown", "late"].map(|name| gate.join(name));
        let [m, s, l] = [&making, &shown, &late].map(|path| forward(path));
        let hook = format!(
            "#!/bin/sh\n: > '{m}'\nn=0\nwhile [ ! -e '{s}' ]; do\n  n=$((n+1))\n  \
             if [ $n -gt 600 ]; then : > '{l}'; exit 0; fi\n  sleep 0.1\ndone\n"
        );
        fs::write(ws.join(".git/hooks/post-checkout"), hook).unwrap();

        let shell = |id: &str, command: &str| {
            let input = json!({"command": command, "description": "Use the checkout"});
            tool_use_script(&format!("msg_{id}"), id, "Bash", &input.to_string())
        };
        let said = |text: &str| text_script(&format!("msg_{text}"), text);
        let call = case["agentCall"]["input"].to_text();
        let call = tool_use_script("msg_call", ISOLATED, "Agent", &call);
        let look = shell(LOOKED, "pwd && git worktree list --porcelain");
        let (run, note) = ("Delegate it.", "<task-notification>");
        let mut queue = vec![
            routed(&[], &[marker, run], None, said("HELLO_DONE")),
            routed(&[run], &[marker, ISOLATED], None, call),
            routed(
                &[ISOLATED],
                &[marker, note],
                Some(&making),
                said("LAUNCHED_DONE"),
            ),
            routed(&[note], &[marker], None, said("MAIN_AFTER")),
            routed(&[marker], &[LOOKED], None, look),
        ];
        let last = if writes {
            let write = shell(WROTE, "echo made > made.txt");
            queue.push(routed(&[marker, LOOKED], &[WROTE], None, write));
            WROTE
        } else {
            LOOKED
        };
        queue.push(routed(&[marker, last], &[], None, said("CHILD_REPORT")));
        let args = queued_replies(&probe, &queue);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&probe.dir("mock"), &args);
        let mut steps = vec![
            wait_for("composer", MODEL),
            text("type-hello", "Say hello."),
            keys("submit-hello", &["Enter"]),
            wait_for("hello", "HELLO_DONE"),
            text("type-run", run),
            keys("submit-run", &["Enter"]),
            wait_for("launched", "LAUNCHED_DONE"),
            text("type-draft", DRAFT),
            wait_for("draft", DRAFT),
            wait_for_within("ended", "MAIN_AFTER", 60_000),
            keys("clear", &["Backspace"; DRAFT.len()]),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let system = r"C:\Windows\System32;C:\Windows";
        let path = format!("{system};{}", git_folder().display());
        let capture = probe.launch_observed(
            &["--model", MODEL, "--allowedTools", "Bash"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("PATH", path),
                ("GIT_CONFIG_NOSYSTEM", "1".into()),
                ("GIT_ALLOW_PROTOCOL", "file".into()),
            ],
            |record| {
                if record["label"].str() == "draft" {
                    fs::write(&shown, "").unwrap();
                }
            },
        );
        let requests = mock.finish();
        assert_eq!(capture.exit_code(), 0);
        for label in ["launched", "draft", "ended"] {
            assert!(capture.waited(label), "{label}");
        }
        // The hook saw the draft's screen in time: no key waited for git.
        assert!(making.exists() && !late.exists());
        let of_child = |body: &Value| body.to_string().contains(marker);
        let (child, main) = requests.iter().map(body).partition(of_child);
        Isolated {
            case: case.clone(),
            probe,
            ws,
            capture,
            main,
            child,
        }
    }

    /// The recorded text as Ryuzi's: its folders and lock reason (ADR 0005, ADR 0087), this
    /// run's folders, the `id` of its sub-agent and the repository's commit.
    fn ours(&self, recorded: &str, id: &str) -> String {
        let ws = forward(&self.ws);
        let (drive, rest) = ws.split_once(':').unwrap();
        let head = git(&self.probe, &self.ws, &["rev-parse", "HEAD"]);
        recorded
            .replace(".claude", ".ryuzi")
            .replace("claude agent ", "ryuzi agent ")
            .replace("{ws}", &self.ws.display().to_string())
            .replace("{wsSlash}", &ws)
            .replace("{wsPosix}", &format!("/{}{rest}", drive.to_lowercase()))
            .replace("{agentId}", id)
            .replace("{head}", head.trim())
    }

    /// Checks the sub-agent's checkout, its end and what is left of its worktree against the
    /// recording; the sub-agent's ID.
    fn check(&self) -> String {
        let note = last_user_blocks(self.main.last().unwrap()).join("\n");
        let id = task_id(&note);
        // It worked in its own checkout, locked while it ran.
        let mut results = self.case["results"].array().iter();
        let look = results.find(|result| result["toolUseId"].str().ends_with("look"));
        let look = self.ours(look.unwrap()["content"].str(), &id);
        let looked = result_text(self.child.last().unwrap(), LOOKED);
        let (before, _) = look.split_once("{pid}").unwrap();
        assert!(looked.starts_with(before), "{looked}\nrecorded:\n{look}");
        // The notice names the worktree that was kept, and no other.
        let recorded = self.ours(self.case["notices"][0]["text"].str(), &id);
        let named = |text: &str| {
            let (from, to) = (text.find("<worktree>")?, text.find("</worktree>")?);
            Some(text[from..to].to_owned())
        };
        assert_eq!(named(&note), named(&recorded), "{note}");
        assert!(note.contains("<result>CHILD_REPORT</result>"));
        // No row of the screen names it.
        let screen = self.capture.screen("ended")["rows"].strings();
        let shown = |part: &str| screen.iter().any(|row| row.contains(part));
        assert!(!shown("worktree-agent-") && !shown(".ryuzi"), "{screen:#?}");
        // What git lists after the exit: the worktree unlocked, or nothing of it.
        let lines = |args: &[&str]| -> Vec<String> {
            let text = git(&self.probe, &self.ws, args);
            let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
            lines.map(str::to_owned).collect()
        };
        let expected = |key: &str| -> Vec<String> {
            let recorded = self.case["gitAfterExit"][key].strings();
            recorded.iter().map(|line| self.ours(line, &id)).collect()
        };
        let listed = lines(&["worktree", "list", "--porcelain"]);
        assert_eq!(listed, expected("worktreeList"));
        let branches = lines(&["branch", "--format", "%(refname:short)"]);
        assert_eq!(branches, expected("branches"));
        id
    }

    /// The folder of the worktree made for the sub-agent `id`.
    fn folder(&self, id: &str) -> PathBuf {
        let folders = self.ws.join(".ryuzi").join("worktrees");
        folders.join(format!("agent-{id}"))
    }
}

/// F12 R61 in the shell (agent-shell-offer-120x40.json, worktree-changed): a background
/// sub-agent with isolation worktree works in a worktree of its own, which stays with its branch
/// when it changed a file, and the notice names both. The shell shows what the person types while
/// git makes the worktree.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_isolated_sub_agents_changed_worktree_is_kept_and_named() {
    let run = Isolated::run("worktree-changed", CHILD, true);
    let id = run.check();
    let made = fs::read_to_string(run.folder(&id).join("made.txt")).unwrap();
    assert_eq!(made.trim(), "made");
    assert!(!run.ws.join("made.txt").exists());
}

/// As above for a sub-agent that changed nothing (worktree-clean): its worktree and its branch
/// are gone, and the notice names none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_isolated_sub_agents_unchanged_worktree_is_removed() {
    let run = Isolated::run("worktree-clean", CHILD, false);
    let id = run.check();
    assert!(!run.folder(&id).exists());
}

/// A fork in a worktree of its own (fork-worktree): it has the conversation's request, a note
/// after its directive names the folder that conversation works in and its own, and an
/// environment update moves it there.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_fork_works_in_a_worktree_of_its_own() {
    let run = Isolated::run("fork-worktree", FORK, true);
    let id = run.check();
    let folder = run.folder(&id);
    assert!(folder.join("made.txt").is_file() && !run.ws.join("made.txt").exists());
    let (asked, first) = (&run.main[1], &run.child[0]);
    assert_eq!(first["system"], asked["system"]);
    assert_eq!(tool_names(first), tool_names(asked));
    let messages = first["messages"].as_array().unwrap();
    let at = messages.iter().rposition(|m| m["role"] == "user").unwrap();
    let told = texts(&messages[at]);
    let task = run.case["agentCall"]["input"]["prompt"].str();
    assert_eq!(told.len(), 2, "{told:#?}");
    assert!(told[0].ends_with(&format!("Directive: {task}")));
    let folders = [&run.ws, &folder].map(|folder| folder.display().to_string());
    for folder in &folders {
        assert!(told[1].contains(folder), "{}", told[1]);
    }
    let update = texts(&messages[at + 1]).join("\n");
    let recorded = run.case["fork"]["environmentUpdate"].strings();
    for line in recorded
        .iter()
        .filter(|line| !line.starts_with("{guidance"))
    {
        let line = run.ours(line, &id);
        assert!(
            update.lines().any(|shown| shown == line),
            "{line}: {update}"
        );
    }
}

/// The keys that refuse a call in its dialog: Escape, No, and No with the words `NOT_THIS_ONE`.
fn refusals() -> [(&'static str, Vec<Step>); 3] {
    let no = || vec![keys("down-1", &["Down"]), keys("down-2", &["Down"])];
    let mut plain = no();
    plain.push(keys("no", &["Enter"]));
    let mut words = no();
    words.extend([
        keys("amend", &["Tab"]),
        text("words", "NOT_THIS_ONE"),
        wait_for("typed", "NOT_THIS_ONE"),
        keys("no", &["Enter"]),
    ]);
    [
        ("Escape", vec![keys("escape", &["Escape"])]),
        ("No", plain),
        ("No with words", words),
    ]
}

/// The recorded launch `case` of agent-modes-120x40.json, whose sub-agent writes one.txt and then
/// two.txt, with the first Write refused in each of the [`refusals`], of which Escape is the
/// recorded one, and the second allowed: the sub-agent is told of the refusal and goes on, and
/// the main conversation hears of its end.
fn refuses_a_write(case: &str) {
    const REVIEWER: &str = "REVIEWER_PROMPT";
    let fixture = common::fixture("background/agent-modes-120x40.json");
    let launch = (fixture["launches"].array().iter()).find(|launch| launch["case"].str() == case);
    let steps = launch.unwrap()["steps"].array();
    let background = case.starts_with("bg-");
    let (one, two) = ("toolu_one", "toolu_two");
    for (way, refusal) in refusals() {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        let delegate = json!({"description": "Review it", "prompt": "Review CHILD_TASK.",
            "subagent_type": "reviewer", "run_in_background": false});
        let call = |id: &str, tool: &str, input: &Value| {
            tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string())
        };
        let write = |id: &str, file: &str| {
            let path = ws.join(file).display().to_string();
            call(
                id,
                "Write",
                &json!({"file_path": path, "content": "TEXT\n"}),
            )
        };
        let said = |text: &str| text_script(&format!("msg_{text}"), text);
        let agent = "toolu_agent";
        let mut queue = vec![
            routed(
                &[],
                &[REVIEWER, agent],
                None,
                call(agent, "Agent", &delegate),
            ),
            routed(&[agent], &[REVIEWER, "MAIN_ONE"], None, said("MAIN_ONE")),
            routed(&[REVIEWER], &[one], None, write(one, "one.txt")),
            routed(&[REVIEWER, one], &[two], None, write(two, "two.txt")),
            routed(&[REVIEWER, two], &[], None, said("CHILD_DONE")),
        ];
        if background {
            queue.push(routed(&["MAIN_ONE"], &[REVIEWER], None, said("MAIN_NOTED")));
        }
        let args = queued_replies(&probe, &queue);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&probe.dir("mock"), &args);
        let types = json!({"reviewer": {"description": "DESC", "prompt": REVIEWER,
            "tools": ["Read", "Write"]}});
        let types = types.to_string();
        let mut keyed = vec![
            wait_for("composer", MODEL),
            text("type-run", "Delegate it."),
            keys("submit-run", &["Enter"]),
        ];
        // In the background the first question can come before the launching Turn has ended.
        if background {
            keyed.push(wait_for(
                "waits",
                "Waiting for 1 background agent to finish",
            ));
        }
        keyed.push(wait_for("dialog", "Do you want to create one.txt?"));
        keyed.extend(refusal);
        let last = if background { "MAIN_NOTED" } else { "MAIN_ONE" };
        keyed.extend([
            wait_for("answered", "Do you want to create two.txt?"),
            text("yes", "1"),
            wait_for("main-write", last),
        ]);
        keyed.extend(exit_by_ctrl_c_twice());
        let mut env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
        if !background {
            env.push(("RYUZI_DISABLE_BACKGROUND_TASKS", "1".to_owned()));
        }
        let args = ["--model", MODEL, "--agents", &types];
        let capture = probe.launch_with(&args, &ws, (120, 40), &keyed, &env);
        let requests: Vec<Value> = mock.finish().iter().map(body).collect();

        // The rows of each recorded step above the footer, without the sign that blinks, the
        // times, the tokens and the verb of a Turn's end. The call's own row names the tool here,
        // not the type, and the rows below it, while it waits, give the files' whole paths.
        let shown = |row: &str| {
            let row = row.trim_start_matches(['●', ' ']);
            if row.starts_with('✻') && row.contains("· done ") {
                return "✻".to_owned();
            }
            let timed = [" finished · ", " tool uses · "];
            let end = timed.iter().find_map(|mark| row.find(mark));
            row[..end.unwrap_or(row.len())].to_owned()
        };
        for step in steps.iter().filter(|step| step["label"].str() != "ended") {
            let label = step["label"].str();
            assert!(capture.waited(label), "{way}, {label}");
            let waits = !background && label != "main-write";
            // The last row of a dialog is its hint, which names the way out of a sub-agent in the
            // background.
            let hint = (label != "main-write").then_some(39);
            let rows = (6..35).filter(|n| !(waits && (9..27).contains(n)));
            let rows = rows.chain(hint);
            for n in rows.filter(|n| step["rows"].get(n.to_string().as_str()).is_some()) {
                assert_eq!(
                    shown(&row(&capture, label, n)),
                    shown(&recorded(step, n)).replace("reviewer(", "Agent("),
                    "{way}, {label}, row {n}"
                );
            }
        }
        assert_eq!(capture.exit_code(), 0, "{way}");

        assert_eq!(requests.len(), queue.len(), "{way}");
        assert!(!ws.join("one.txt").exists(), "{way}");
        assert_eq!(fs::read_to_string(ws.join("two.txt")).unwrap(), "TEXT\n");
        let child = |request: &&Value| request.to_string().contains(REVIEWER);
        let child: Vec<&Value> = requests.iter().filter(child).collect();
        let refused = result_of(child[1], one);
        let told = refused["content"].as_str().unwrap();
        assert_eq!(refused["is_error"], true, "{way}: {told}");
        assert!(
            told.starts_with("Permission for this tool use was denied. "),
            "{way}: {told}"
        );
        assert_eq!(
            told.ends_with("NOT_THIS_ONE"),
            way == "No with words",
            "{told}"
        );
        // The end the main conversation is told of is that of a sub-agent that completed.
        let main = requests
            .iter()
            .rfind(|request| !request.to_string().contains(REVIEWER));
        let main = main.unwrap();
        let end = match background {
            true => last_user_blocks(main).join("\n"),
            false => result_of(main, agent).to_string(),
        };
        assert!(end.contains("CHILD_DONE"), "{way}: {end}");
        assert_eq!(
            end.contains("<status>completed</status>"),
            background,
            "{way}: {end}"
        );
    }
}

/// F12 R14 (bg-default-none-esc): a background sub-agent whose call the person refuses goes on.
/// Before, the No ended it and nobody was told: the shell waited for it for good.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_sub_agent_goes_on_after_a_refused_call() {
    refuses_a_write("bg-default-none-esc");
}

/// The same within its call (fg-default-none-esc): the Turn that waits for it goes on too.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_foreground_sub_agent_goes_on_after_a_refused_call() {
    refuses_a_write("fg-default-none-esc");
}
