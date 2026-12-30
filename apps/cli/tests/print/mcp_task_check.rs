//! McpTaskCheck in print mode (F12 R36), with the packaged binary against the mock Provider and
//! tools/mcp-peer, replayed against the comparator's recording
//! fixtures/background/bg-mcp-check-print.json. The comparator registers the tool and enables it
//! only under a vendor flag that defaults off (the recording's `static`), so no request offers or
//! announces it, ToolSearch does not find it and a call is refused, also while a moved call runs.
//! A recording sets the comparator's `CLAUDE_*` names; a run here sets their `RYUZI_*` names
//! (ADR 0004). The recording's peer answers six seconds after the call; tools/mcp-peer lists its
//! echo tool as `slow` and, in a launch case, answers once the check's result has reached the
//! mock Provider (`--hold`).

use super::mock_session::{provider, workspace};
use super::{feed, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;

#[allow(clippy::duplicate_mod)]
#[path = "../common/mcp_peer.rs"]
mod mcp_peer;
use mcp_peer::peer;

const TOOL: &str = "McpTaskCheck";

/// The task records the recording's stream holds for a moved call, which are F01's shapes
/// (f01/R32) that Ryuzi does not write for it yet (R36's gap).
const MOVE_RECORDS: [&str; 4] = [
    "system/background_tasks_changed",
    "system/task_started",
    "system/task_updated",
    "system/task_notification",
];

fn case(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/bg-mcp-check-print.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["name"] == name)
        .unwrap()
        .clone()
}

/// The Ryuzi name of a comparator variable a recording sets (ADR 0004).
fn ryuzi_name(name: &str) -> String {
    let rest = name
        .strip_prefix("CLAUDE_CODE_")
        .or_else(|| name.strip_prefix("CLAUDE_"));
    format!("RYUZI_{}", rest.unwrap())
}

/// One finished run: its stdout records, the bodies of its requests and the methods the peer
/// received, in order.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    methods: Vec<String>,
    _dirs: FreshDirs,
}

impl Run {
    /// The tool_result block for the call `id`.
    fn result(&self, id: &str) -> &Value {
        let messages = self
            .bodies
            .iter()
            .flat_map(|body| body["messages"].as_array().unwrap());
        let mut blocks = messages
            .filter_map(|message| message["content"].as_array())
            .flatten();
        blocks
            .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .unwrap_or_else(|| panic!("no result for {id}"))
    }

    fn user_record(&self, id: &str) -> &Value {
        let mut records = self.records.iter();
        records
            .find(|record| {
                record["type"] == "user" && record["message"]["content"][0]["tool_use_id"] == id
            })
            .unwrap_or_else(|| panic!("no user record for {id}"))
    }

    fn kinds(&self) -> Vec<String> {
        let kind = |record: &Value| match record["subtype"].as_str() {
            Some(subtype) => format!("{}/{subtype}", record["type"].as_str().unwrap()),
            None => record["type"].as_str().unwrap().to_owned(),
        };
        self.records.iter().map(kind).collect()
    }
}

/// Runs the recorded case `name`: its argv, its variables under Ryuzi's names and its queue, with
/// tools/mcp-peer as the recording's peer, offering Tasks as that one did. The peer answers its
/// call once request `held_until` has reached the mock Provider.
fn replay(name: &str, held_until: usize) -> Run {
    let case = case(name);
    let dirs = workspace(json!({}));
    let log = dirs.harness().join("peer.jsonl");
    let release = dirs.harness().join("release");
    let args = json!([
        "--log",
        log,
        "--name",
        "peer-server",
        "--list-names",
        "slow",
        "--declare-tasks",
        "--hold",
        release
    ]);
    // A call that is never answered fails after a minute rather than holding the run.
    let server = json!({"command": peer(), "args": args, "timeout": 60000});
    let config = json!({"mcpServers": {"peer": server}});
    fs::write(dirs.workspace.join("mcp.json"), config.to_string()).unwrap();
    let queue: Vec<String> = case["queue"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            let message = format!("msg_mcp_check_{n}");
            match entry.get("queuedToolUse") {
                Some(call) => tool_use_script(
                    &message,
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
                ),
                None => text_script(&message, entry["text"].as_str().unwrap()),
            }
        })
        .collect();
    let mock = provider(&dirs, &[], &queue);
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        // The recording's requests went to the built-in default Model, which Ryuzi does not
        // have (ADR 0020).
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .envs(dirs.git_guard());
    for (variable, value) in case["env"].as_object().unwrap() {
        command.env(ryuzi_name(variable), value.as_str().unwrap());
    }
    let output = std::thread::scope(|scope| {
        let run = scope.spawn(|| feed(&mut command, ""));
        while !run.is_finished() {
            let log = mock.log();
            let requests = log
                .iter()
                .filter(|record| record["type"].str() == "request");
            if requests.count() >= held_until {
                fs::write(&release, "").unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        run.join().unwrap()
    });
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{name}");
    assert_eq!(output.status.code(), Some(0), "{name}: {stdout}");
    let requests = mock.finish();
    let peer_log = fs::read_to_string(&log).unwrap();
    let methods = peer_log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|entry| entry["type"] == "in")
        .filter_map(|entry| entry["msg"]["method"].as_str().map(str::to_owned))
        .collect();
    Run {
        records: stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        bodies: requests
            .iter()
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect(),
        methods,
        _dirs: dirs,
    }
}

/// Asserts that `got` is the recorded text `want`. The recording keeps the sentence of a
/// sub-agent's refusal that tells it what to do instead as `{guidance}`, with its facts: complete
/// the task with the tools given, and return the findings to whoever started it. Ryuzi says both
/// in its own words (ADR 0025).
fn assert_recorded(got: &Value, want: &Value, label: &str) {
    let want = want.as_str().unwrap();
    let got = got.as_str().unwrap_or_else(|| panic!("{label}: {got}"));
    let Some((before, after)) = want.split_once("{guidance}") else {
        assert_eq!(got, want, "{label}");
        return;
    };
    let said = got
        .strip_prefix(before)
        .and_then(|rest| rest.strip_suffix(after))
        .unwrap_or_else(|| panic!("{label}: {got}"));
    for fact in [
        "with the tools you have",
        "to the conversation that started you",
    ] {
        assert!(said.contains(fact), "{label}: {fact}: {said}");
    }
}

/// Compares a run with the recorded case: each request offers and announces no McpTaskCheck; the
/// ToolSearch and the McpTaskCheck results, in the requests and in the stream, are the recorded
/// ones word for word with their error flags; no init record lists the tool; the result records
/// are the recorded ones; and the server is asked for no task status.
fn check(run: &Run, case: &Value) {
    let name = case["name"].as_str().unwrap();
    let expect = &case["expect"];
    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap(),
        "{name}"
    );
    for body in &run.bodies {
        let tools = body["tools"].as_array().unwrap();
        assert!(!tools.iter().any(|tool| tool["name"] == TOOL), "{name}");
        let messages = body["messages"].as_array().unwrap().iter();
        for message in messages.filter(|message| message["role"] == "system") {
            assert!(
                !message["content"].to_string().contains(TOOL),
                "{name}: {message}"
            );
        }
    }
    // The search and the check, in the request that carries each result and in the stream. The
    // recorded `tool_use_result` and `tool_result_meta` of these records are F01's shapes, which
    // Ryuzi writes its own way for every search and every refused call (R36's gap).
    let recorded = expect["stdout"]["userRecords"].as_array().unwrap();
    assert_eq!(recorded.len(), 2, "{name}: the search and the check");
    for want in recorded {
        let id = want["tool_use_id"].as_str().unwrap();
        let flagged = want["is_error"].as_bool();
        let label = format!("{name} {id}");
        let sent = run.result(id);
        assert_recorded(&sent["content"], &want["content"], &label);
        assert_eq!(
            sent.get("is_error"),
            flagged.map(Value::from).as_ref(),
            "{name} {id}"
        );
        let written = run.user_record(id);
        let block = &written["message"]["content"][0];
        assert_recorded(&block["content"], &want["content"], &label);
        assert_eq!(
            block.get("is_error"),
            flagged.map(Value::from).as_ref(),
            "{name} {id}"
        );
    }
    for record in run.records.iter().filter(|r| r["subtype"] == "init") {
        let tools = record["tools"].as_array().unwrap();
        assert!(!tools.iter().any(|tool| tool == TOOL), "{name}");
    }
    let results: Vec<&Value> = run
        .records
        .iter()
        .filter(|record| record["type"] == "result")
        .collect();
    let want = expect["stdout"]["resultRecords"].as_array().unwrap();
    assert_eq!(results.len(), want.len(), "{name}");
    for (result, want) in results.iter().zip(want) {
        for (member, value) in want.as_object().unwrap() {
            assert_eq!(&result[member], value, "{name} {member}");
        }
    }
    let recorded = expect["peer"]["methodsReceived"].as_array().unwrap();
    let count =
        |method: &str, methods: &[String]| methods.iter().filter(|sent| *sent == method).count();
    let recorded: Vec<String> = recorded
        .iter()
        .map(|method| method.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        count("tools/call", &run.methods),
        count("tools/call", &recorded),
        "{name}: {:?}",
        run.methods
    );
    assert!(
        !run.methods
            .iter()
            .any(|method| method.starts_with("tasks/")),
        "{name}: {:?}",
        run.methods
    );
}

/// AC1: with Tasks enabled and with RYUZI_DISABLE_MCP_TASKS, McpTaskCheck is neither offered,
/// announced nor found, and a call with an unknown id is refused as disabled for this session.
#[test]
fn mcp_task_check_is_disabled_with_and_without_the_tasks_switch() {
    for name in ["offer", "offer-disabled"] {
        let run = replay(name, 1);
        check(&run, &case(name));
        let recorded = case(name);
        let want = recorded["expect"]["stdout"]["sequence"].as_array().unwrap();
        assert_eq!(json!(run.kinds()), json!(want), "{name}");
    }
}

/// AC1 and AC2: while a moved call runs, the tool is still not found and a call of it is still
/// refused, and the server gets no status request (the recording contradicts the ticket's live
/// checks: no check ever reaches a server).
#[test]
fn mcp_task_check_stays_disabled_while_a_moved_call_runs() {
    for name in ["launch", "launch-disabled"] {
        // The check's result is in request 4.
        let run = replay(name, 4);
        let case = case(name);
        check(&run, &case);
        let mut want: Vec<&str> = case["expect"]["stdout"]["sequence"]
            .as_array()
            .unwrap()
            .iter()
            .map(|kind| kind.as_str().unwrap())
            .collect();
        want.retain(|kind| !MOVE_RECORDS.contains(kind));
        assert_eq!(run.kinds(), want, "{name}");
    }
}

/// A sub-agent's call is refused as a tool sub-agents do not have (the recording's `subagent`).
#[test]
fn a_sub_agents_call_of_mcp_task_check_is_refused_as_not_a_sub_agents_tool() {
    let run = replay("subagent", 1);
    check(&run, &case("subagent"));
}
