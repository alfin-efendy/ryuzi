//! A tool server's long call in print mode (F12 R36), with the packaged binary against the mock
//! Provider and tools/mcp-peer, replayed against the comparator's recording
//! fixtures/background/bg-mcp-task-print.json. The recording's peer answers `slow done: <text>`
//! six seconds after the call; tools/mcp-peer lists its echo tool as `slow` and answers
//! `echo: <text>` as late, with `--fault 1=slow:6000`, and offers Tasks with `--declare-tasks`
//! where the recording's peer did. A recording sets the comparator's `CLAUDE_*` names; a run here
//! sets their `RYUZI_*` names (ADR 0004).

use super::monitor::{provider, workspace};
use super::{feed, forward, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;

#[allow(clippy::duplicate_mod)]
#[path = "../common/mcp_peer.rs"]
mod mcp_peer;
use mcp_peer::peer;

/// What a moved call's end says before its task: Ryuzi's own words.
const NOTICE: &str = "A tool server's call that ran in the background ended. Ryuzi sent this \
                      notice on its own: no user wrote it, and it neither answers a question nor \
                      approves anything.";

/// A PreToolUse hook that puts the ID of the last task a moved call's result named into a
/// TaskStop call's `task_id`, which the mock cannot know when its queue is written.
const FILL: &str = r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o 'background as task k[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*task //')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/bg-mcp-task-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let fixture = fixture();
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

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().unwrap().iter();
    items
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

/// One finished run: its stdout records, the bodies of its requests, when the mock logged each,
/// the peer's log and the test directories.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    times: Vec<i64>,
    peer: Vec<Value>,
    _dirs: FreshDirs,
}

impl Run {
    fn kinds(&self) -> Vec<String> {
        let kind = |record: &Value| match record.get("subtype") {
            Some(subtype) => format!(
                "{}/{}",
                record["type"].as_str().unwrap(),
                subtype.as_str().unwrap()
            ),
            None => record["type"].as_str().unwrap().to_owned(),
        };
        self.records.iter().map(kind).collect()
    }

    fn system(&self, subtype: &str) -> Vec<&Value> {
        let records = self.records.iter();
        records
            .filter(|record| record["subtype"] == subtype)
            .collect()
    }

    fn user_record(&self, id: &str) -> &Value {
        let mut users = self.records.iter().filter(|record| {
            record["type"] == "user" && record["message"]["content"][0]["tool_use_id"] == id
        });
        users
            .next()
            .unwrap_or_else(|| panic!("no user record for {id}"))
    }

    fn results(&self) -> Vec<&Value> {
        let records = self.records.iter();
        records
            .filter(|record| record["type"] == "result")
            .collect()
    }

    /// The last message of request `index`.
    fn last(&self, index: usize) -> &Value {
        self.bodies[index]["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
    }

    /// The messages the peer received, in order.
    fn received(&self) -> Vec<&Value> {
        let log = self.peer.iter().filter(|entry| entry["type"] == "in");
        log.map(|entry| &entry["msg"]).collect()
    }

    /// The milliseconds from the first request to request `index`.
    fn at(&self, index: usize) -> i64 {
        self.times[index] - self.times[0]
    }
}

/// Replays the recorded case `name` with tools/mcp-peer given `peer_args` as the recording's
/// peer, its queue unless `queue` replaces it, its argv and its variables under their Ryuzi names,
/// the permissions `allow` and the user settings `settings`.
fn replay(
    name: &str,
    peer_args: &[&str],
    queue: Option<Vec<String>>,
    allow: Value,
    settings: Option<Value>,
) -> Run {
    let case = case(name);
    let dirs = workspace(json!({ "allow": allow }));
    let log = dirs.harness().join("peer.jsonl");
    let mut args = vec![
        json!("--log"),
        json!(log),
        json!("--name"),
        json!("peer-server"),
    ];
    args.extend(["--list-names", "slow"].iter().map(|arg| json!(arg)));
    args.extend(peer_args.iter().map(|arg| json!(arg)));
    let mut server = json!({"command": peer(), "args": args});
    // A call that is never answered fails after twenty seconds rather than holding the run.
    if peer_args.contains(&"1=hang") {
        server["timeout"] = json!(20000);
    }
    let config = json!({"mcpServers": {"peer": server}});
    fs::write(dirs.workspace.join("mcp.json"), config.to_string()).unwrap();
    if let Some(settings) = settings {
        let file = dirs.dir("config").join("settings.json");
        fs::write(file, settings.to_string()).unwrap();
    }
    let queue = queue.unwrap_or_else(|| {
        let entries = case["queue"].as_array().unwrap().iter().enumerate();
        entries
            .map(|(n, entry)| {
                let message = format!("msg_mcp_task_{n}");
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
            .collect()
    });
    let mock = provider(&dirs, &[], &queue);
    let mut command = dirs.command(&strings(&case["argv"]));
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        // The recording's requests went to the built-in default Model, which Ryuzi does not
        // have (ADR 0020).
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .envs(dirs.git_guard());
    for (name, value) in case["env"].as_object().unwrap() {
        command.env(ryuzi_name(name), value.as_str().unwrap());
    }
    let output = feed(&mut command, "");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert_eq!(stderr, "");
    let requests = mock.finish();
    let peer = fs::read_to_string(&log).unwrap();
    Run {
        records: stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        bodies: requests
            .iter()
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect(),
        times: requests
            .iter()
            .map(|request| request["tMs"].integer())
            .collect(),
        peer: peer
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        _dirs: dirs,
    }
}

/// The task records the recording's stream holds, which are F01's shapes (f01/R32) that Ryuzi
/// does not write for a moved call yet (R36's gap).
const TASK_RECORDS: [&str; 4] = [
    "system/background_tasks_changed",
    "system/task_started",
    "system/task_updated",
    "system/task_notification",
];

/// The recorded stream order of `case` without the task records.
fn sequence(case: &Value) -> Vec<String> {
    let mut sequence = strings(&case["expect"]["stdout"]["sequence"]);
    sequence.retain(|kind| !TASK_RECORDS.contains(&kind.as_str()));
    sequence
}

/// Whether `id` is a moved call's task ID: `k` and 8 characters of a-z and 0-9
/// (bg-mcp-task-print.json, taskIds).
fn is_task_id(id: &str) -> bool {
    id.len() == 9
        && id.starts_with('k')
        && id[1..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// The task a moved call's result `text` names.
fn named_task(text: &str) -> String {
    let (_, rest) = text.split_once("background as task ").unwrap();
    rest.chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

/// Checks a run of a case whose call moved: the request times, the stream's records in the
/// recorded order but for the task records, the call's result with the move's facts, and the
/// notification Turn with the recorded <task-notification>, whose result is the peer's own answer
/// `answer` and whose status is `status`, told once. Gives the task's ID.
fn check_moved(run: &Run, case: &Value, status: &str, answer: &str) -> String {
    let expect = &case["expect"];
    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap()
    );
    // The move at the recorded two seconds, the answer at six (2044 and 6058 ms recorded).
    assert!((2000..4500).contains(&run.at(1)), "{}", run.at(1));
    assert!((6000..9500).contains(&run.at(2)), "{}", run.at(2));
    assert_eq!(run.kinds(), sequence(case));
    for kind in TASK_RECORDS {
        let subtype = kind.strip_prefix("system/").unwrap();
        assert!(run.system(subtype).is_empty(), "{kind}");
    }

    // The call's result: one text block, the move's facts in Ryuzi's words, kept as the stream's
    // tool_use_result (userRecords[0]).
    let call = expect["stdout"]["userRecords"][0]["tool_use_id"]
        .as_str()
        .unwrap();
    let user = run.user_record(call);
    let block = &user["message"]["content"][0];
    assert!(block.get("is_error").is_none(), "{block}");
    assert_eq!(user["tool_use_result"], block["content"]);
    assert_eq!(block["content"].as_array().unwrap().len(), 1);
    let text = block["content"][0]["text"].as_str().unwrap();
    let task = named_task(text);
    assert!(is_task_id(&task), "{task}");
    for fact in [
        "\"peer/slow\"".to_owned(),
        " 2s ".to_owned(),
        format!("TaskStop with task_id \"{task}\""),
        "notification".to_owned(),
        "this session".to_owned(),
    ] {
        assert!(text.contains(&fact), "{fact}: {text}");
    }
    let sent = run.last(1);
    assert_eq!(sent["content"][0]["tool_use_id"], call);
    assert_eq!(sent["content"][0]["content"], text);

    // The notification Turn's prompt: Ryuzi's notice, then the recorded element.
    let last = run.last(2);
    assert_eq!(last["role"], "user");
    let prompt = match &last["content"] {
        Value::String(text) => text.clone(),
        blocks => blocks[0]["text"].as_str().unwrap().to_owned(),
    };
    let element = expect["notificationTurn"]["taskNotification"]
        .as_str()
        .unwrap()
        .replace("{taskId}", &task)
        .replace("slow done: one", answer)
        .replace("Task failed: slow failed: one", answer);
    assert!(
        element.contains(&format!("<status>{status}</status>")),
        "{element}"
    );
    assert_eq!(
        prompt,
        format!(
            "<system-reminder>
{NOTICE}

{element}
</system-reminder>"
        )
    );

    let results = run.results();
    let recorded = expect["stdout"]["resultRecords"].as_array().unwrap();
    assert_eq!(results.len(), recorded.len());
    for (result, recorded) in results.iter().zip(recorded) {
        for member in ["subtype", "is_error", "num_turns", "result", "stop_reason"] {
            assert_eq!(result[member], recorded[member], "{member}");
        }
    }
    assert!(results[0].get("origin").is_none());
    assert_eq!(results[1]["origin"]["kind"], "task-notification");
    task
}

/// Checks that no Task was asked for: `initialize` declares no tasks capability, `tools/call`
/// carries no task member, and no Task method reaches the peer (bg-mcp-task-print.json, summary;
/// expect.peer.toolsCallCarriesTask of every case).
fn check_no_task_asked(run: &Run) {
    let received = run.received();
    let methods: Vec<&str> = received
        .iter()
        .filter_map(|message| message["method"].as_str())
        .collect();
    assert!(
        !methods.iter().any(|method| method.starts_with("tasks/")),
        "{methods:?}"
    );
    let initialize = received
        .iter()
        .find(|message| message["method"] == "initialize")
        .unwrap();
    assert!(initialize["params"]["capabilities"].get("tasks").is_none());
    let calls: Vec<_> = received
        .iter()
        .filter(|message| message["method"] == "tools/call")
        .collect();
    assert_eq!(calls.len(), 1);
    assert!(calls[0]["params"].get("task").is_none(), "{}", calls[0]);
}

/// Checks a run of a case whose call stayed in the foreground: two requests, the second once
/// the answer came, the recorded stream order, no task, and the answer as the call's result.
fn check_foreground(run: &Run, case: &Value) {
    let expect = &case["expect"];
    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap()
    );
    assert!(run.at(1) >= 6000, "{}", run.at(1));
    assert_eq!(run.kinds(), strings(&expect["stdout"]["sequence"]));
    let call = expect["stdout"]["userRecords"][0]["tool_use_id"]
        .as_str()
        .unwrap();
    let block = &run.user_record(call)["message"]["content"][0];
    assert_eq!(
        block["content"],
        json!([{"type": "text", "text": "echo: one"}])
    );
    check_no_task_asked(run);
}

const SLOW: [&str; 2] = ["--fault", "1=slow:6000"];
const OFFERING: [&str; 3] = ["--declare-tasks", "--fault", "1=slow:6000"];

/// AC1, move-tasks: a peer that offers Tasks for tools/call gets no Task request; with the
/// automatic switch and a delay of 2000 ms, the call still running after two seconds moves to
/// the background as a local task, whose end at six seconds starts the notification Turn.
#[test]
fn a_slow_call_moves_to_the_background_and_its_answer_starts_a_turn() {
    let case = case("move-tasks");
    let run = replay("move-tasks", &OFFERING, None, json!([]), None);
    check_moved(&run, &case, "completed", "echo: one");
    check_no_task_asked(&run);
    let answered = run.peer.iter().find(|entry| {
        entry["type"] == "out" && entry["line"].as_str().unwrap().contains("echo: one")
    });
    assert!(answered.is_some(), "the peer answered the moved call");
}

/// AC1, move-none: a peer without Tasks gives the same move.
#[test]
fn a_slow_call_to_a_peer_without_tasks_moves_alike() {
    let run = replay("move-none", &SLOW, None, json!([]), None);
    check_moved(&run, &case("move-none"), "completed", "echo: one");
    check_no_task_asked(&run);
}

/// move-fail: a tool error at six seconds ends the task as failed, its result `Task failed: `
/// and the tool's text.
#[test]
fn a_moved_call_that_fails_is_told_as_failed() {
    let args = ["--fault", "1=slow-tool-error:6000"];
    let run = replay("move-fail", &args, None, json!([]), None);
    check_moved(
        &run,
        &case("move-fail"),
        "failed",
        "Task failed: mcp-peer tool error",
    );
}

/// AC2, disable-tasks: RYUZI_DISABLE_MCP_TASKS changes nothing in print mode.
#[test]
fn the_tasks_switch_changes_nothing_in_print_mode() {
    let run = replay("disable-tasks", &OFFERING, None, json!([]), None);
    check_moved(&run, &case("disable-tasks"), "completed", "echo: one");
    check_no_task_asked(&run);
}

/// AC2, disable-task-bg: RYUZI_DISABLE_MCP_TASK_BACKGROUND changes nothing in print mode.
#[test]
fn the_task_background_switch_changes_nothing_in_print_mode() {
    let run = replay("disable-task-bg", &OFFERING, None, json!([]), None);
    check_moved(&run, &case("disable-task-bg"), "completed", "echo: one");
    check_no_task_asked(&run);
}

/// AC2, no-auto: without RYUZI_AUTO_BACKGROUND_TASKS the call stays in the foreground.
#[test]
fn without_the_automatic_switch_the_call_stays_in_the_foreground() {
    let run = replay("no-auto", &OFFERING, None, json!([]), None);
    check_foreground(&run, &case("no-auto"));
}

/// auto-default: the switch alone moves a call after two minutes, so a six-second call stays.
#[test]
fn the_default_delay_keeps_a_six_second_call_in_the_foreground() {
    let run = replay("auto-default", &OFFERING, None, json!([]), None);
    check_foreground(&run, &case("auto-default"));
}

/// ms-zero: a delay of 0 never moves a call.
#[test]
fn a_zero_delay_keeps_the_call_in_the_foreground() {
    let run = replay("ms-zero", &OFFERING, None, json!([]), None);
    check_foreground(&run, &case("ms-zero"));
}

/// disable-bg-tasks: RYUZI_DISABLE_BACKGROUND_TASKS keeps the call in the foreground.
#[test]
fn the_background_switch_keeps_the_call_in_the_foreground() {
    let run = replay("disable-bg-tasks", &OFFERING, None, json!([]), None);
    check_foreground(&run, &case("disable-bg-tasks"));
}

/// AC3, after the move: TaskStop with the moved call's ID stops it (read from the source,
/// chunk-g4xd0wj3.js `Z$o`; not recorded): the result is the stop's object with the call as its
/// command and `mcp_task` as its type, the server is told the call is cancelled, and no
/// notification Turn follows: the call's answer is never told.
#[test]
fn task_stop_ends_a_moved_call_and_no_notification_follows() {
    let queue = vec![
        tool_use_script(
            "msg_stop_1",
            "toolu_stop_1",
            "ToolSearch",
            &json!({"query": "select:TaskStop"}).to_string(),
        ),
        tool_use_script(
            "msg_stop_2",
            "toolu_stop_2",
            "mcp__peer__slow",
            &json!({"text": "one"}).to_string(),
        ),
        tool_use_script(
            "msg_stop_3",
            "toolu_stop_3",
            "TaskStop",
            &json!({"task_id": "filled by the hook"}).to_string(),
        ),
        text_script("msg_stop_4", "Stopped."),
    ];
    let dirs = FreshDirs::new();
    let hook = dirs.harness().join("fill.sh");
    fs::write(&hook, FILL).unwrap();
    let hook = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
    let settings = json!({"hooks": {"PreToolUse": [{"matcher": "TaskStop", "hooks": [hook]}]}});
    let run = replay(
        "move-none",
        &["--fault", "1=hang"],
        Some(queue),
        json!(["TaskStop"]),
        Some(settings),
    );
    assert_eq!(run.bodies.len(), 4);
    let moved = &run.user_record("toolu_stop_2")["message"]["content"][0]["content"];
    let task = named_task(moved[0]["text"].as_str().unwrap());
    assert!(is_task_id(&task), "{task}");
    let result = run.user_record("toolu_stop_3")["message"]["content"][0].clone();
    assert!(result.get("is_error").is_none(), "{result}");
    let stopped: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        stopped.to_string(),
        json!({"message": format!("Successfully stopped task: {task} (peer/slow)"),
            "task_id": task, "task_type": "mcp_task", "command": "peer/slow"})
        .to_string()
    );
    // The stop's task records are F01's shapes (R36's gap): none is written.
    for kind in TASK_RECORDS {
        let subtype = kind.strip_prefix("system/").unwrap();
        assert!(run.system(subtype).is_empty(), "{kind}");
    }
    let results = run.results();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "Stopped.");
    let received = run.received();
    let call = received
        .iter()
        .find(|message| message["method"] == "tools/call")
        .unwrap();
    let cancelled = received
        .iter()
        .find(|message| message["method"] == "notifications/cancelled")
        .expect("the server is told the call is cancelled");
    assert_eq!(cancelled["params"]["requestId"], call["id"]);
}
