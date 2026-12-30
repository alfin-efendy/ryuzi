//! Progress summaries of a background sub-agent in print mode
//! (fixtures/background/agent-progress-print.json), with the packaged binary against the mock
//! Provider (seam AS3). The main conversation launches a sub-agent that reads note.txt, and both
//! conversations' next replies wait at one gate past the first look, 30 seconds after the
//! sub-agent started: with RYUZI_AGENT_PROGRESS_SUMMARIES set, a summary request goes out then.
//! Each reply goes to the request of the conversation it is for, picked by what only that
//! conversation's requests hold (`@match` and `@unless`, tools/mock-provider/README.md).

use super::mock_session::workspace;
use super::{FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";
/// What only a summary request holds: Ryuzi's guidance for the label.
const GUIDE: &str = "give a progress label instead";
const LABEL: &str = "Checking the seeded note";
/// The time from the sub-agent's first request to its first look, and a margin past it.
const LOOK: Duration = Duration::from_secs(30);
const PAST_LOOK: Duration = Duration::from_secs(34);
/// The longest a case waits for what it holds a reply for, and for its run to end.
const BOUND: Duration = Duration::from_secs(120);
const ON: (&str, &str) = ("RYUZI_AGENT_PROGRESS_SUMMARIES", "1");
const OFF: (&str, &str) = ("RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES", "1");
const ARGV: [&str; 7] = [
    "-p",
    "Check the note.",
    "--model",
    MODEL,
    "--output-format",
    "stream-json",
    "--verbose",
];

/// The expectations of recording case `name`.
fn recorded(name: &str) -> Value {
    let recording: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/agent-progress-print.json"
    ))
    .unwrap();
    let cases = recording["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("case {name}"))["expect"].clone()
}

/// `script` for the requests whose bodies hold each of `matches` and none of `unless`, held
/// until the gate file `hold` exists when given.
fn routed(matches: &[&str], unless: &[&str], hold: Option<&Path>, script: String) -> String {
    let mut rules: Vec<String> = matches.iter().map(|m| format!("@match {m}")).collect();
    rules.extend(unless.iter().map(|u| format!("@unless {u}")));
    rules.extend(hold.map(|gate| format!("@hold {}", gate.display())));
    format!("{}\n\n{script}", rules.join("\n"))
}

/// The recording's queue, each entry routed to its conversation: the main conversation's Agent
/// call, Read, held text and notification reply; the sub-agent's Read and held text; and the
/// summary's label, which no other request takes.
fn queue(dirs: &FreshDirs, gate: &Path, case: &str) -> Vec<String> {
    let path = dirs.workspace.join("note.txt");
    let read = json!({"file_path": path.to_string_lossy()}).to_string();
    let read = tool_use_script("msg_read06", "toolu_read06", "Read", &read);
    let agent = json!({"description": "Check the note", "prompt": "Read note.txt and report it.",
        "subagent_type": "general-purpose", "run_in_background": true});
    let agent = tool_use_script("msg_agent06", "toolu_agent06", "Agent", &agent.to_string());
    let done = text_script("msg_done06", "DONE-SIX");
    let summary = match case {
        "tool-reply" => {
            let input = json!({"file_path": dirs.workspace.join("other.txt")});
            tool_use_script("msg_tool06", "toolu_read06s", "Read", &input.to_string())
        }
        "two-lines" => text_script("msg_label06", &format!("{LABEL}\nand more")),
        _ => text_script("msg_label06", LABEL),
    };
    vec![
        routed(&[], &[CHILD], None, agent),
        routed(&[], &[CHILD], None, read.clone()),
        routed(&[CHILD], &[GUIDE], None, read),
        routed(&[], &[CHILD], Some(gate), done.clone()),
        routed(&[CHILD], &[GUIDE], Some(gate), done),
        routed(&[GUIDE], &[], None, summary),
        routed(
            &[],
            &[CHILD],
            None,
            text_script("msg_note06", "NOTIFIED-SIX"),
        ),
    ]
}

/// A finished case: its stream-json records and the mock's log.
struct Ran {
    records: Vec<Value>,
    log: Vec<Value>,
}

fn log(dirs: &FreshDirs) -> Vec<Value> {
    let log = fs::read_to_string(dirs.harness().join("mock.jsonl")).unwrap_or_default();
    log.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn body(record: &Value) -> Value {
    serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap()
}

fn holds(record: &Value, mark: &str) -> bool {
    record["type"] == "request" && record["bodyUtf8"].as_str().unwrap().contains(mark)
}

/// Waits until `ready` holds for the mock's log, at most [`BOUND`].
fn until(dirs: &FreshDirs, what: &str, ready: impl Fn(&[Value]) -> bool) {
    let started = Instant::now();
    while !ready(&log(dirs)) {
        assert!(started.elapsed() < BOUND, "never {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Runs the recording's case with the variables `vars`: once both held replies wait at the gate,
/// it waits for the label, the unusable reply or the end of the first look's window.
fn run(vars: &[(&str, &str)], case: &str) -> Ran {
    let dirs = workspace(json!({"allow": ["Read"]}));
    fs::write(dirs.workspace.join("note.txt"), "NOTE-SIX\n").unwrap();
    fs::write(dirs.workspace.join("other.txt"), "OTHER-SIX\n").unwrap();
    let gate = dirs.harness().join("release.gate");
    let mut args = Vec::new();
    for (n, script) in queue(&dirs, &gate, case).iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let mut command = dirs.command(&ARGV);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(vars.iter().copied())
        .envs(dirs.git_guard())
        .stdin(Stdio::null())
        .stdout(fs::File::create(dirs.harness().join("stdout.txt")).unwrap())
        .stderr(fs::File::create(dirs.harness().join("stderr.txt")).unwrap());
    let mut child = command.spawn().expect("launch the packaged binary");
    let opened = || fs::write(&gate, "").unwrap();
    let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        until(&dirs, "the sub-agent's request", |log| {
            log.iter().any(|r| holds(r, CHILD))
        });
        let seen = Instant::now();
        until(&dirs, "two held replies", |log| {
            log.iter().filter(|r| r["type"] == "held").count() == 2
        });
        if case == "enabled" {
            until(&dirs, "a summary request", |log| {
                log.iter().any(|r| holds(r, GUIDE))
            });
            // In enabled the label precedes both held replies. A summary request alone
            // does not show that the reader got the label while the Task was running.
            let started = Instant::now();
            loop {
                let written = fs::read_to_string(dirs.harness().join("stdout.txt")).unwrap();
                let mut records = written
                    .lines()
                    .filter_map(|line| serde_json::from_str::<Value>(line).ok());
                if records.any(|r| r["subtype"] == "task_progress" && r["summary"] == LABEL) {
                    break;
                }
                assert!(started.elapsed() < LOOK, "no label before the held replies");
                thread::sleep(Duration::from_millis(20));
            }
        } else if matches!(case, "tool-reply" | "two-lines") {
            until(&dirs, "the summary reply", |log| {
                log.iter().any(|r| r["type"] == "response" && r["seq"] == 6)
            });
        } else {
            while seen.elapsed() < PAST_LOOK {
                assert!(!log(&dirs).iter().any(|r| holds(r, GUIDE)));
                thread::sleep(Duration::from_millis(100));
            }
        }
    }));
    opened();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > BOUND {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the run did not end");
        }
        thread::sleep(Duration::from_millis(20));
    };
    if let Err(panic) = waited {
        std::panic::resume_unwind(panic);
    }
    mock.finish_log();
    let log = log(&dirs);
    let stderr = fs::read_to_string(dirs.harness().join("stderr.txt")).unwrap();
    assert_eq!((stderr.as_str(), status.code()), ("", Some(0)));
    let stdout = fs::read_to_string(dirs.harness().join("stdout.txt")).unwrap();
    Ran {
        records: stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        log,
    }
}

impl Ran {
    fn requests(&self) -> Vec<&Value> {
        let requests = self.log.iter().filter(|r| r["type"] == "request");
        requests.filter(|r| r["path"] == "/v1/messages").collect()
    }

    /// The summary requests.
    fn summaries(&self) -> Vec<&Value> {
        let requests = self.requests().into_iter();
        requests.filter(|r| holds(r, GUIDE)).collect()
    }

    /// The task records, by subtype, in order.
    fn task_records(&self) -> Vec<&str> {
        let tasks = (self.records.iter()).filter_map(|r| r["subtype"].as_str());
        tasks
            .filter(|subtype| subtype.starts_with("task_"))
            .collect()
    }

    fn progress(&self) -> Vec<&Value> {
        let progress = self.records.iter();
        progress
            .filter(|r| r["subtype"] == "task_progress")
            .collect()
    }

    /// The input tokens of the last result's modelUsage: the run's.
    fn run_input(&self) -> &Value {
        let result = self.records.iter().rfind(|r| r["type"] == "result");
        &result.expect("a result")["modelUsage"][MODEL]["inputTokens"]
    }
}

/// The recorded task records of case `name`, by subtype, in order.
fn recorded_task_records(expect: &Value) -> Vec<&str> {
    let records = expect["stdoutRecords"].as_array().unwrap().iter();
    let subtypes = records.filter_map(|r| r.as_str()?.strip_prefix("system/"));
    subtypes.filter(|s| s.starts_with("task_")).collect()
}

/// The task_progress records agree with the recorded ones: the same members in the same order,
/// the same description, summary and last tool, and the usage counts as numbers.
fn agrees(progress: &[&Value], expect: &Value) {
    let recorded = expect["taskProgress"].as_array().unwrap();
    assert_eq!(progress.len(), recorded.len());
    for (record, recorded) in progress.iter().zip(recorded) {
        let keys: Vec<&str> = record
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(json!(keys), recorded["keys"]);
        for member in [
            "tool_use_id",
            "description",
            "subagent_type",
            "summary",
            "last_tool_name",
        ] {
            assert_eq!(record[member], recorded[member], "{member}");
        }
        for count in ["total_tokens", "tool_uses", "duration_ms"] {
            assert!(record["usage"][count].is_u64(), "{count}");
        }
    }
}

/// AC1, AC4: without the switch no summary request is sent and no record has a summary
/// (unset: six requests, one task_progress record, of the Read).
#[test]
fn without_the_switch_no_summary_is_asked_for() {
    let expect = recorded("unset");
    let ran = run(&[], "unset");
    assert_eq!(ran.summaries().len(), 0);
    assert_eq!(json!(ran.requests().len()), expect["providerRequests"]);
    assert_eq!(ran.task_records(), recorded_task_records(&expect));
    agrees(&ran.progress(), &expect);
    let results = expect["results"].as_array().unwrap();
    assert_eq!(
        ran.run_input(),
        &results.last().unwrap()["modelUsageInputTokens"]
    );
}

/// AC1: the disable switch wins over the switch (disabled).
#[test]
fn the_disable_switch_wins_over_the_switch() {
    let expect = recorded("disabled");
    let ran = run(&[ON, OFF], "disabled");
    assert_eq!(ran.summaries().len(), 0);
    assert_eq!(json!(ran.requests().len()), expect["providerRequests"]);
    assert_eq!(ran.task_records(), recorded_task_records(&expect));
    agrees(&ran.progress(), &expect);
}

/// AC1, AC3, AC4: with the switch, 30 seconds after the sub-agent started, one summary request
/// goes to its Model with its tools, its system prompt and its messages, the guidance added to
/// its last user message after the Read's result; the label becomes a task_progress record
/// with the label as description and summary, and the request's usage counts in the run's
/// (enabled).
#[test]
fn with_the_switch_a_held_sub_agent_gets_a_label_at_its_first_look() {
    let expect = recorded("enabled");
    let ran = run(&[ON], "enabled");
    let requests = ran.requests();
    assert_eq!(json!(requests.len()), expect["providerRequests"]);
    let [summary] = ran.summaries()[..] else {
        panic!("one summary request");
    };
    let children: Vec<&Value> = (requests.iter().copied())
        .filter(|r| holds(r, CHILD) && !holds(r, GUIDE))
        .collect();
    let [first, held] = children[..] else {
        panic!("two requests of the sub-agent");
    };
    // The look comes 30 seconds after the sub-agent started: after the Agent call's reply, and
    // before its first request was answered 30 seconds ago and a little more.
    let launched = ran
        .log
        .iter()
        .rfind(|r| r["type"] == "event" && r["seq"] == 1);
    let launched = launched.unwrap()["tMs"].as_u64().unwrap();
    let at = summary["tMs"].as_u64().unwrap();
    assert!(at >= launched + LOOK.as_millis() as u64, "{at} {launched}");
    let first_at = first["tMs"].as_u64().unwrap();
    assert!(at <= first_at + 32_000, "{at} {first_at}");
    let (summary, held) = (body(summary), body(held));
    for member in [
        "model",
        "system",
        "tools",
        "max_tokens",
        "thinking",
        "output_config",
    ] {
        assert_eq!(summary[member], held[member], "{member}");
    }
    assert_eq!(summary["model"], MODEL);
    // The sub-agent's messages, with the guidance after the Read's result.
    let mut messages = summary["messages"].as_array().unwrap().clone();
    let last = messages.last_mut().unwrap();
    assert_eq!(last["role"], "user");
    let blocks = last["content"].as_array_mut().unwrap();
    let guidance = blocks.pop().unwrap();
    assert!(guidance["text"].as_str().unwrap().contains(GUIDE));
    assert_eq!(blocks.last().unwrap()["type"], "tool_result");
    assert_eq!(
        uncached(json!(messages)),
        uncached(held["messages"].clone())
    );
    let recorded = &expect["requests"].as_array().unwrap();
    let recorded = recorded
        .iter()
        .find(|r| r["conversation"] == "summary")
        .unwrap();
    assert_eq!(summary["max_tokens"], recorded["maxTokens"]);
    assert_eq!(summary["model"], recorded["model"]);
    // The recorded summary marks the preceding assistant block, leaving the
    // Read result and the new label guidance outside the reusable prefix.
    let messages = summary["messages"].as_array().unwrap();
    let last = messages.last().unwrap()["content"].as_array().unwrap();
    let marked = last
        .iter()
        .any(|block| block.get("cache_control").is_some());
    assert_eq!(
        marked,
        expect["summaryRequests"][0]["cacheMarkerOnNewContent"]
    );
    assert_eq!(
        messages[messages.len() - 2]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );
    let kinds: Vec<&Value> = (recorded["lastUserMessage"]["blocks"]
        .as_array()
        .unwrap()
        .iter())
    .map(|block| &block["type"])
    .collect();
    assert_eq!(kinds, [&json!("tool_result"), &json!("text")]);
    assert_eq!(ran.task_records(), recorded_task_records(&expect));
    agrees(&ran.progress(), &expect);
    let started = ran
        .records
        .iter()
        .find(|r| r["subtype"] == "task_started")
        .unwrap();
    for progress in ran.progress() {
        for key in ["task_id", "run_id", "session_id", "tool_use_id"] {
            assert!(started[key].is_string());
            assert_eq!(progress[key], started[key]);
        }
    }
    let usage = &ran.progress()[1]["usage"];
    for key in ["tool_uses", "total_tokens"] {
        assert_eq!(usage[key], expect["taskProgress"][1]["usage"][key]);
    }
    assert!(usage["duration_ms"].as_u64().unwrap() >= LOOK.as_millis() as u64);
    let results = expect["results"].as_array().unwrap();
    assert_eq!(
        ran.run_input(),
        &results.last().unwrap()["modelUsageInputTokens"]
    );
}

/// AC3, AC4. No label or follow-up. In tool-reply only message_start counts
/// towards usage because the tool block ends the summary request at once.
fn rejected(case: &str) {
    let expect = recorded(case);
    let ran = run(&[ON], case);
    assert_eq!(ran.summaries().len(), 1);
    assert_eq!(json!(ran.requests().len()), expect["providerRequests"]);
    assert_eq!(ran.task_records(), recorded_task_records(&expect));
    agrees(&ran.progress(), &expect);
    let last = expect["results"].as_array().unwrap().last().unwrap();
    assert_eq!(ran.run_input(), &last["modelUsageInputTokens"]);
    let result = ran.records.iter().rfind(|r| r["type"] == "result").unwrap();
    assert_eq!(
        result["modelUsage"][MODEL]["outputTokens"],
        last["modelUsageOutputTokens"]
    );
}

#[test]
fn a_tool_call_stops_the_summary_at_the_start_of_the_call() {
    rejected("tool-reply");
}

#[test]
fn a_two_line_reply_is_counted_without_a_label() {
    rejected("two-lines");
}

/// `value` without its cache markers.
fn uncached(mut value: Value) -> Value {
    match &mut value {
        Value::Object(members) => {
            members.remove("cache_control");
            for member in members.values_mut() {
                *member = uncached(member.take());
            }
        }
        Value::Array(items) => {
            for item in items {
                *item = uncached(item.take());
            }
        }
        _ => {}
    }
    value
}
