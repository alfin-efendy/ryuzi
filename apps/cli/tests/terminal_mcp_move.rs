//! A tool server's slow call in the shell (F12 R36): the packaged binary on a Windows pseudo
//! console against the mock Provider and a stdio peer, replayed against the comparator's
//! recording fixtures/background/bg-mcp-task-tty-120x40.json with no switch set, so that the
//! foreground wait runs past the 120000 ms default. The recording's cases run at once, the
//! longest for 150 s.
#![cfg(windows)]

mod common;
#[path = "common/mcp_peer.rs"]
mod mcp_peer;

use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_for_within, Capture, Probe, Step,
    PRODUCT, VERSION,
};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, Write};
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
const PEER: &str = "RYUZI_TEST_MODERN_PEER";

/// The recording's 2026-07-28 peer as the test binary: `slow` answers with a Task that is asked
/// about every 5 s and completes `RYUZI_TEST_MODERN_PEER` milliseconds after the call. Every
/// line it receives goes to `peer.jsonl`.
#[test]
fn modern_peer() {
    let Ok(work) = std::env::var(PEER) else {
        return;
    };
    let work = Duration::from_millis(work.parse().unwrap());
    let mut log = fs::File::create("peer.jsonl").unwrap();
    let mut called = Instant::now();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        writeln!(log, "{{\"type\":\"in\",\"msg\":{line}}}").unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        let result = match message["method"].as_str().unwrap() {
            "server/discover" => json!({
                "resultType": "complete", "supportedVersions": ["2026-07-28"],
                "capabilities": {"tools": {}, "extensions": {"io.modelcontextprotocol/tasks": {}}},
                "_meta": {"io.modelcontextprotocol/serverInfo":
                    {"name": "peer-server", "version": "0.1.0"}},
            }),
            "tools/list" => json!({"tools": [{"name": "slow", "inputSchema": {"type": "object"}}]}),
            "tools/call" => {
                called = Instant::now();
                json!({"resultType": "task", "taskId": "peer-task-1", "status": "working",
                    "pollIntervalMs": 5000})
            }
            "tasks/get" if called.elapsed() < work => {
                json!({"resultType": "complete", "taskId": "peer-task-1", "status": "working"})
            }
            "tasks/get" => json!({"resultType": "complete", "taskId": "peer-task-1",
                "status": "completed",
                "result": {"content": [{"type": "text", "text": "slow done: one"}]}}),
            _ => continue,
        };
        println!(
            "{}",
            json!({"jsonrpc": "2.0", "id": message["id"], "result": result})
        );
    }
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/background/bg-mcp-task-tty-120x40.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    cases.iter().find(|c| c["name"] == name).unwrap().clone()
}

/// What a replay of a case left: its screens, the model requests with when the mock took them,
/// and what the peer received.
struct Replay {
    capture: Capture,
    requests: Vec<(i64, Value)>,
    received: Vec<Value>,
}

impl Replay {
    fn screen(&self, label: &str) -> Vec<String> {
        let screen = self.capture.screen(label);
        (0..40).map(|at| row(screen, at)).collect()
    }

    /// The milliseconds from the first model request to request `index`.
    fn at(&self, index: usize) -> i64 {
        self.requests[index].0 - self.requests[0].0
    }

    fn methods(&self) -> Vec<&str> {
        let sent = self.received.iter();
        sent.filter_map(|message| message["method"].as_str())
            .collect()
    }

    /// The results the last request holds for the call `id`.
    fn results(&self, id: &str) -> Vec<Value> {
        let body = &self.requests.last().unwrap().1;
        let messages = body["messages"].as_array().unwrap().iter();
        let blocks = messages.filter_map(|message| message["content"].as_array());
        blocks
            .flatten()
            .filter(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .cloned()
            .collect()
    }
}

/// Runs the recorded case `name`, its queue on the mock and its peer as `server` configures it,
/// through `steps` in a shell of its own.
fn replay(name: &str, server: impl FnOnce() -> Value, steps: Vec<Step>) -> Replay {
    let case = case(name);
    assert_eq!(case["env"], json!({}), "{name} sets no switch");
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    fs::write(
        ws.join("mcp.json"),
        json!({"mcpServers": {"peer": server()}}).to_string(),
    )
    .unwrap();
    let root = probe.dir("mock");
    let mut args = vec![
        "--target-model".to_owned(),
        MODEL.to_owned(),
        "--target-tools".to_owned(),
    ];
    for (n, entry) in case["queue"].as_array().unwrap().iter().enumerate() {
        let message = format!("msg_move_{n}");
        let script = match entry.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &message,
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&message, entry["text"].as_str().unwrap()),
        };
        let path = root.join(format!("{n}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let mut argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    argv.extend(["--model", MODEL]);
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let capture = probe.launch_with(&argv, &ws, (120, 40), &steps, &env);
    assert_eq!(capture.exit_code(), 0, "{name}");
    let requests = mock
        .finish()
        .iter()
        .map(|record| {
            let body: Value = serde_json::from_str(record["bodyUtf8"].str()).unwrap();
            (record["tMs"].integer(), body)
        })
        .filter(|(_, body)| body["tools"].is_array())
        .collect();
    let received = fs::read_to_string(ws.join("peer.jsonl"))
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| entry["type"] == "in")
        .map(|entry| entry["msg"].clone())
        .collect();
    Replay {
        capture,
        requests,
        received,
    }
}

/// tools/mcp-peer as the recording's peer without the Tasks of 2026-07-28: its one tool `slow`
/// answers `echo: one` after `work` ms.
fn legacy(work: u32, extra: &[&str]) -> Value {
    let fault = format!("1=slow:{work}");
    let mut args = vec![
        "--log",
        "peer.jsonl",
        "--name",
        "peer-server",
        "--list-names",
        "slow",
        "--fault",
        &fault,
    ];
    args.extend_from_slice(extra);
    json!({"command": mcp_peer::peer(), "args": args})
}

fn modern(work: u32) -> Value {
    let command = std::env::current_exe().unwrap();
    let args = ["--exact", "modern_peer", "--nocapture", "--quiet"];
    json!({"command": command, "args": args, "env": {PEER: work.to_string()}})
}

fn submit() -> Vec<Step> {
    vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Run the slow tool."),
        keys("submit", &["Enter"]),
    ]
}

/// Types /tasks and takes the screen that shows `shows` as `label`.
fn tasks(label: &str, shows: &str) -> [Step; 4] {
    [
        text(&format!("{label} typed"), "/tasks"),
        sleep(&format!("{label} listed"), 300),
        keys(&format!("{label} entered"), &["Enter"]),
        wait_for(label, shows),
    ]
}

/// The task's detail, closed with Enter; its end; then /tasks with nothing left to list.
fn detail_end_and_empty(end_within: u64) -> Vec<Step> {
    let mut steps = tasks("detail", "Esc to go back").to_vec();
    steps.push(keys("closed", &["Enter"]));
    steps.push(wait_for_within("done", "● Noted.", end_within));
    steps.push(sleep("settled", 1_000));
    steps.extend(tasks("empty", "No tasks currently running"));
    steps.push(keys("after", &["Esc"]));
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// A call that is waited for in the foreground: 100 s, then moved by the default delay.
fn waits_then_moves() -> Vec<Step> {
    let mut steps = submit();
    steps.extend([
        sleep("early", 10_000),
        sleep("waiting", 95_000),
        wait_for_within("moved", "1 MCP task still running", 30_000),
    ]);
    steps.extend(detail_end_and_empty(60_000));
    steps
}

/// The rows of `screen` from the panel's rule down, against those the recording took as `label`,
/// with the task ID `id` for its placeholder and the runtime's number read as N.
fn assert_panel(screen: &[String], name: &str, label: &str, id: &str) {
    let case = case(name);
    let screens = case["expect"]["screens"].as_array().unwrap();
    let at = screens.iter().position(|s| s["label"] == label).unwrap();
    let rows = screens[..=at]
        .iter()
        .rev()
        .find_map(|s| s["rows"].as_array());
    let rows = rows.unwrap();
    let rule = rows.iter().find(|row| {
        let text = row[1].as_str().unwrap();
        text.starts_with('▔') || text.starts_with('─')
    });
    let top = rule.unwrap()[0].as_u64().unwrap() as usize;
    let timeless = |row: &str| match row.strip_prefix("  Runtime:") {
        Some(rest) => {
            let value = rest.trim_start();
            let after = value.trim_start_matches(|c: char| c.is_ascii_digit());
            format!("  Runtime: N{after}")
        }
        None => row.to_owned(),
    };
    for (at, shown) in screen.iter().enumerate().skip(top + 1) {
        let want = rows.iter().find(|row| row[0].as_u64() == Some(at as u64));
        let want = want.map_or("", |row| row[1].as_str().unwrap());
        let want = want.replace("{taskId}", id);
        assert_eq!(timeless(shown), timeless(&want), "{name} {label}: row {at}");
    }
}

/// The task ID the detail of `screen` names.
fn task_id(screen: &[String]) -> String {
    let row = screen.iter().find(|row| row.starts_with("  Task:"));
    let row = row.unwrap_or_else(|| panic!("no task: {screen:#?}"));
    row.split_whitespace().last().unwrap().to_owned()
}

/// The screens and requests of a call that moved and ended: the move's rows, the footer, the
/// detail, the end's summary and notification, the empty list, and one result for the call.
/// `summary` names the task as the end's row does.
fn assert_moved(replay: &Replay, name: &str, call: &str, moved: &str, summary: Option<&str>) {
    let screen = replay.screen(moved);
    assert!(
        screen.iter().any(|row| row == "  Called peer"),
        "{name}: {screen:#?}"
    );
    let worked = screen.iter().find(|row| row.starts_with("✻ Worked for "));
    let worked = worked.unwrap_or_else(|| panic!("{name}: {screen:#?}"));
    assert!(
        worked.ends_with(" · 1 MCP task still running"),
        "{name}: {worked}"
    );
    assert!(
        screen[39].ends_with(" · 1 MCP task · ↓ to manage"),
        "{name}: {}",
        screen[39]
    );
    let detail = replay.screen("detail");
    let id = task_id(&detail);
    assert_panel(&detail, name, "running-list", &id);

    let done = replay.screen("done");
    let summary = summary.unwrap_or(&id);
    let ended = format!("● MCP task {summary} (peer/slow) completed.");
    assert!(done.contains(&ended), "{name}: {done:#?}");
    assert!(
        !done.iter().any(|row| row.contains("still running")),
        "{name}: {done:#?}"
    );
    assert_panel(&replay.screen("empty"), name, "after-list", "");

    assert_eq!(replay.requests.len(), 3, "{name}");
    let results = replay.results(call);
    assert_eq!(results.len(), 1, "{name}: {results:#?}");
    let result = results[0].to_string();
    assert!(
        result.contains("peer/slow") && result.contains(&id),
        "{name}: {result}"
    );
    let told = replay.requests[2].1["messages"].as_array().unwrap();
    let told = told.last().unwrap().to_string();
    assert!(
        told.contains(&format!("<task-id>{id}</task-id>")),
        "{name}: {told}"
    );
    assert!(
        told.contains("<status>completed</status>"),
        "{name}: {told}"
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn a_slow_call_waits_two_minutes_then_moves_to_the_background() {
    thread::scope(|scope| {
        // Answered after 100 s: waited for in the foreground to its end.
        let control = scope.spawn(|| {
            let mut steps = submit();
            steps.extend([
                sleep("early", 10_000),
                wait_for_within("done", "● Done.", 120_000),
                sleep("settled", 1_000),
            ]);
            steps.extend(exit_by_ctrl_c_twice());
            replay("control", || legacy(100_000, &[]), steps)
        });
        // Answered after 150 s, by a server without Tasks and by one with those of 2025-11-25,
        // which are not asked for.
        let slow = scope.spawn(|| replay("slow", || legacy(150_000, &[]), waits_then_moves()));
        let tasks = scope.spawn(|| {
            let server = || legacy(150_000, &["--declare-tasks"]);
            replay("slow-tasks", server, waits_then_moves())
        });
        // A 2026-07-28 server makes the call its Task, which moves at once and ends after 140 s.
        let modern = scope.spawn(|| {
            let mut steps = submit();
            steps.push(wait_for_within("moved", "1 MCP task still running", 20_000));
            steps.extend(detail_end_and_empty(170_000));
            replay("slow-modern-tasks", || modern(140_000), steps)
        });

        let control = control.join().unwrap();
        let early = control.screen("early");
        let calling = |row: &String| row.contains("Calling peer · ");
        assert!(early.iter().any(calling), "{early:#?}");
        let done = control.screen("done");
        let worked = done.iter().find(|row| row.starts_with("✻ Worked for "));
        assert!(
            worked.is_some_and(|row| row.starts_with("✻ Worked for 1m 4")),
            "{done:#?}"
        );
        assert!(
            !done.iter().any(|row| row.contains("MCP task")),
            "{done:#?}"
        );
        assert_eq!(control.requests.len(), 2);
        assert!(control.at(1) >= 99_000, "{}", control.at(1));
        let results = control.results("toolu_co_slow");
        assert_eq!(results.len(), 1, "{results:#?}");
        assert!(results[0].to_string().contains("echo: one"), "{results:#?}");

        for (name, call, replayed) in [
            ("slow", "toolu_sl_slow", slow.join().unwrap()),
            ("slow-tasks", "toolu_st_slow", tasks.join().unwrap()),
        ] {
            for label in ["early", "waiting"] {
                let screen = replayed.screen(label);
                assert!(screen.iter().any(calling), "{name} {label}: {screen:#?}");
                let moved = screen.iter().any(|row| row.contains("MCP task"));
                assert!(!moved, "{name} {label}: {screen:#?}");
            }
            assert_moved(&replayed, name, call, "moved", None);
            assert!(replayed.at(1) >= 119_000, "{name}: {}", replayed.at(1));
            assert!(replayed.at(2) >= 149_000, "{name}: {}", replayed.at(2));
            let methods = replayed.methods();
            let calls = methods.iter().filter(|method| **method == "tools/call");
            assert_eq!(calls.count(), 1, "{name}: {methods:?}");
            let task = |method: &&str| {
                method.starts_with("tasks/") || *method == "notifications/cancelled"
            };
            assert!(!methods.iter().any(task), "{name}: {methods:?}");
            let mut sent = replayed.received.iter();
            let call = sent.find(|message| message["method"] == "tools/call");
            let call = call.unwrap();
            assert!(call["params"].get("task").is_none(), "{name}: {call}");
        }

        let modern = modern.join().unwrap();
        assert_moved(
            &modern,
            "slow-modern-tasks",
            "toolu_mt_slow",
            "moved",
            Some("peer-task-1"),
        );
        assert!(modern.at(1) < 20_000, "{}", modern.at(1));
        assert!(modern.at(2) >= 139_000, "{}", modern.at(2));
        let methods = modern.methods();
        let polls = methods.iter().filter(|method| **method == "tasks/get");
        assert!(polls.count() >= 20, "{methods:?}");
        assert!(!methods.contains(&"tasks/cancel"), "{methods:?}");
    });
}
