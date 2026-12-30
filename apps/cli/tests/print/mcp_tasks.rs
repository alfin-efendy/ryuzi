//! A tool server's long call in print mode (F12 R36), with the packaged binary against the mock
//! Provider and tools/mcp-peer, replayed against the comparator's recordings
//! fixtures/background/bg-mcp-task-print.json and, for servers over HTTP and for calls that go
//! beside a moved one, mcp-move-servers-print.json and, where one of them fails,
//! mcp-move-trouble-print.json. The recordings' peer answers
//! `slow done: <text>` six seconds after the call; tools/mcp-peer lists its echo tool as `slow`
//! and answers `echo: <text>`, for a call that stays in the foreground as late
//! (`--fault 1=slow:6000`), and for one that moves once the results of the recorded calls have
//! reached the mock Provider (`--hold`). It offers Tasks with `--declare-tasks` where the
//! recording's peer did. A recording sets the comparator's `CLAUDE_*` names; a run here sets
//! their `RYUZI_*` names (ADR 0004).

use super::mcp_scopes::Listening;
use super::mock_session::{provider, workspace};
use super::{feed, forward, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;
use std::time::{Duration, Instant};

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
pub(super) const FILL: &str = r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o 'background as task k[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*task //')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

/// The recorded case `name`, of any of the recordings.
fn case(name: &str) -> Value {
    let recordings = [
        include_str!("../../../../tests/fixtures/background/bg-mcp-task-print.json"),
        include_str!("../../../../tests/fixtures/background/mcp-move-servers-print.json"),
        include_str!("../../../../tests/fixtures/background/mcp-move-trouble-print.json"),
    ];
    let found = recordings.iter().find_map(|recording| {
        let recording: Value = serde_json::from_str(recording).unwrap();
        let mut cases = recording["cases"].as_array().unwrap().iter();
        cases.find(|case| case["name"] == name).cloned()
    });
    found.unwrap()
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
/// the peer's log, how long the run went on after its last request and the test directories.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    times: Vec<i64>,
    peer: Vec<Value>,
    after_last: Duration,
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
        let received = |entry: &&Value| entry["type"] == "in" || entry["type"] == "request";
        let log = self.peer.iter().filter(received);
        log.map(|entry| &entry["msg"])
            .filter(|message| message.is_object())
            .collect()
    }

    /// Whether the peer was told that its one tools/call is cancelled.
    fn cancelled(&self) -> bool {
        let received = self.received();
        let sent = |method: &str| received.iter().find(|message| message["method"] == method);
        let call = sent("tools/call").expect("a tools/call");
        sent("notifications/cancelled")
            .is_some_and(|told| told["params"]["requestId"] == call["id"])
    }

    /// The milliseconds from the first request to request `index`.
    fn at(&self, index: usize) -> i64 {
        self.times[index] - self.times[0]
    }
}

/// Replays the recorded case `name` as [`launch`] runs it, without a word on stderr.
fn replay(
    name: &str,
    peer_args: &[&str],
    queue: Option<Vec<String>>,
    allow: Value,
    settings: Option<Value>,
) -> Run {
    let (run, stderr) = launch(name, peer_args, queue, allow, settings, &[]);
    assert_eq!(stderr, "");
    run
}

/// Runs the recorded case `name` with tools/mcp-peer given `peer_args` as the recording's
/// peer, over its transport, `{release}` in them being a file made once the results of the
/// recorded calls have reached the Provider, its queue unless `queue` replaces it, its argv and
/// its variables under their Ryuzi names, the permissions `allow`, the user settings `settings`
/// and the variables `env` besides: the run and its stderr. A wake-up still pending seven seconds
/// after the last request comes due then.
fn launch(
    name: &str,
    peer_args: &[&str],
    queue: Option<Vec<String>>,
    allow: Value,
    settings: Option<Value>,
    env: &[(&str, &str)],
) -> (Run, String) {
    let case = case(name);
    let dirs = workspace(json!({ "allow": allow }));
    let log = dirs.harness().join("peer.jsonl");
    let release = dirs.harness().join("release");
    let clock = dirs.harness().join("clock");
    let mut args = vec![
        json!("--log"),
        json!(log),
        json!("--name"),
        json!("peer-server"),
    ];
    args.extend(["--list-names", "slow"].iter().map(|arg| json!(arg)));
    args.extend(peer_args.iter().map(|arg| match *arg {
        "{release}" => json!(release),
        arg => json!(arg),
    }));
    let over = case["server"].as_str().unwrap_or("stdio");
    if over.contains("event-stream") {
        args.extend(["--post-response", "sse"].map(|arg| json!(arg)));
    }
    let mut _listening = None;
    let server = if over == "stdio" {
        // A call that is never answered fails after a minute rather than holding the run.
        json!({"command": peer(), "args": args, "timeout": 60000})
    } else {
        let (listening, address) = Listening::start(&strings(&json!(args)));
        _listening = Some(listening);
        match over {
            "sse" => json!({"type": "sse", "url": format!("{address}/sse")}),
            _ => json!({"type": "http", "url": format!("{address}/mcp")}),
        }
    };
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
    let mut calls = case["queue"].as_array().unwrap().clone();
    calls.retain(|entry| entry.get("queuedToolUse").is_some());
    let mock = provider(&dirs, &[], &queue);
    let mut command = dirs.command(&strings(&case["argv"]));
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        // The recording's requests went to the built-in default Model, which Ryuzi does not
        // have (ADR 0020).
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("RYUZI_TEST_CLOCK", &clock)
        .envs(dirs.git_guard())
        .envs(env.iter().copied());
    for (name, value) in case["env"].as_object().unwrap() {
        command.env(ryuzi_name(name), value.as_str().unwrap());
    }
    let mut last = (0, Instant::now());
    let output = std::thread::scope(|scope| {
        let run = scope.spawn(|| feed(&mut command, ""));
        while !run.is_finished() {
            let log = mock.log();
            let requests = log
                .iter()
                .filter(|record| record["type"].str() == "request")
                .count();
            if requests > calls.len() {
                fs::write(&release, "").unwrap();
            }
            if requests != last.0 {
                last = (requests, Instant::now());
            }
            if last.1.elapsed() >= Duration::from_secs(7) {
                // A minute's wait ends with a minute of the clock.
                fs::write(&clock, "120").unwrap();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        run.join().unwrap()
    });
    let requests = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .count();
    // A last request that the loop did not see came just before the end.
    let after_last = match requests == last.0 {
        true => last.1.elapsed(),
        false => Duration::ZERO,
    };
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let requests = mock.finish();
    let peer = fs::read_to_string(&log).unwrap();
    let run = Run {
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
        after_last,
        _dirs: dirs,
    };
    (run, stderr)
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
    assert_eq!(run.kinds(), sequence(case));
    for kind in TASK_RECORDS {
        let subtype = kind.strip_prefix("system/").unwrap();
        assert!(run.system(subtype).is_empty(), "{kind}");
    }
    let task = check_move(run, case, 0);

    // The notification Turn's prompt: Ryuzi's notice, then the recorded element.
    let last = run.bodies.len() - 1;
    let told = expect["requests"][last]["notifications"][0]["elements"][0].as_str();
    let element = expect["notificationTurn"]["taskNotification"]
        .as_str()
        .or(told)
        .unwrap()
        .replace("{taskId}", &task)
        .replace("slow done: one", answer)
        .replace("Task failed: slow failed: one", answer);
    assert!(
        element.contains(&format!("<status>{status}</status>")),
        "{element}"
    );
    assert_eq!(run.last(last)["role"], "user");
    assert_eq!(texts(run.last(last)), [notice(&element)]);

    let results = run.results();
    let recorded = expect["stdout"]["resultRecords"].as_array().unwrap();
    assert_eq!(results.len(), recorded.len());
    for (result, recorded) in results.iter().zip(recorded) {
        for (member, value) in recorded.as_object().unwrap() {
            if member != "origin" {
                assert_eq!(&result[member], value, "{member}");
            }
        }
    }
    assert!(results[0].get("origin").is_none());
    let mut origin = recorded[1]["origin"].clone();
    origin["runId"] = results[1]["origin"]["runId"].clone();
    assert!(origin["runId"].is_string());
    assert_eq!(results[1]["origin"].to_string(), origin.to_string());
    task
}

/// The texts of `message`, one for each of its text blocks.
fn texts(message: &Value) -> Vec<String> {
    match &message["content"] {
        Value::String(text) => vec![text.clone()],
        blocks => (blocks.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str())
            .map(str::to_owned)
            .collect(),
    }
}

/// What tells the Model a moved call's end: Ryuzi's notice, then the recorded `element`.
fn notice(element: &str) -> String {
    format!("<system-reminder>\n{NOTICE}\n\n{element}\n</system-reminder>")
}

/// Checks that the recorded call `index` of `case`, whose result is in the request after its own,
/// moved after two seconds, and that its result holds the move's facts. Gives the task's ID.
fn check_move(run: &Run, case: &Value, index: usize) -> String {
    let expect = &case["expect"];
    let ms = run.at(index + 1) - run.at(index);
    // The move no sooner than the recorded two seconds (2044 ms recorded).
    assert!(ms >= 2000, "{ms}");

    // The call's result: one text block, the move's facts in Ryuzi's words, kept as the stream's
    // tool_use_result (userRecords).
    let recorded = &expect["stdout"]["userRecords"][index];
    let call = recorded["tool_use_id"].as_str().unwrap();
    let user = run.user_record(call);
    let block = &user["message"]["content"][0];
    assert!(block.get("is_error").is_none(), "{block}");
    assert_eq!(user["tool_use_result"], block["content"]);
    assert_eq!(user["tool_result_meta"], recorded["tool_result_meta"]);
    assert_eq!(block["content"].as_array().unwrap().len(), 1);
    let text = block["content"][0]["text"].as_str().unwrap();
    let task = named_task(text);
    assert!(is_task_id(&task), "{task}");
    let queued = case["queue"][index]["queuedToolUse"]["name"].as_str();
    let tool = queued.unwrap().strip_prefix("mcp__peer__").unwrap();
    for fact in [
        format!("\"peer/{tool}\""),
        format!("TaskStop with task_id \"{task}\""),
        "notification".to_owned(),
        "this session".to_owned(),
    ] {
        assert!(text.contains(&fact), "{fact}: {text}");
    }
    // The whole seconds it ran: two as recorded, or what a busy machine added to them.
    let (_, ran) = text.split_once("had run for ").unwrap();
    let ran: i64 = ran.split_once("s ").unwrap().0.parse().unwrap();
    assert!((2..=ms / 1000 + 1).contains(&ran), "{text}");
    let sent = run.last(index + 1);
    assert_eq!(sent["content"][0]["tool_use_id"], call);
    assert_eq!(sent["content"][0]["content"], text);
    task
}

/// Checks that the call `id` was answered with `text` in request `index`.
fn check_answered(run: &Run, index: usize, id: &str, text: &str) {
    let result = &run.last(index)["content"][0];
    assert_eq!(result["tool_use_id"], id, "{result}");
    assert!(result.get("is_error").is_none(), "{result}");
    assert_eq!(result["content"], text);
}

/// The <task-notification> elements the last request holds, sorted.
fn told(run: &Run) -> Vec<String> {
    let messages = run.bodies.last().unwrap()["messages"].as_array().unwrap();
    let element = |text: String| {
        let (_, rest) = text.split_once("<task-notification>")?;
        let (inner, _) = rest.split_once("</task-notification>")?;
        Some(format!("<task-notification>{inner}</task-notification>"))
    };
    let texts = messages.iter().flat_map(texts);
    let mut told: Vec<String> = texts.filter_map(element).collect();
    told.sort();
    told
}

/// The recorded `elements` of the moved calls `first` and `second`, answered by the peer, sorted.
fn ends(elements: [&Value; 2], first: &str, second: &str) -> Vec<String> {
    let mut ends = elements.map(|element| {
        let element = element.as_str().unwrap();
        let element = element.replace("{taskId}", first);
        (element.replace("{taskId2}", second)).replace("slow done", "echo")
    });
    ends.sort();
    ends.to_vec()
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

/// A peer that offers Tasks and answers six seconds after the call.
const OFFERING: [&str; 3] = ["--declare-tasks", "--fault", "1=slow:6000"];
/// Peers that answer once the call moved, with and without the offer of Tasks.
const OFFERING_HELD: [&str; 3] = ["--declare-tasks", "--hold", "{release}"];
const HELD: [&str; 2] = ["--hold", "{release}"];
/// The tools of the recorded server, each of them the peer's echo.
const NAMED: [&str; 2] = ["--list-names", "slow,quick,hold,quit"];

/// AC1, move-tasks and move-ordinary (a peer that offers Tasks and one that offers them but
/// answers as usual): a peer that offers Tasks for tools/call gets no Task request; with the
/// automatic switch and a delay of 2000 ms, the call still running after two seconds moves to
/// the background as a local task, whose end starts the notification Turn.
#[test]
fn a_slow_call_moves_to_the_background_and_its_answer_starts_a_turn() {
    for name in ["move-tasks", "move-ordinary"] {
        let run = replay(name, &OFFERING_HELD, None, json!([]), None);
        check_moved(&run, &case(name), "completed", "echo: one");
        check_no_task_asked(&run);
        let answered = run.peer.iter().find(|entry| {
            entry["type"] == "out" && entry["line"].as_str().unwrap().contains("echo: one")
        });
        assert!(answered.is_some(), "the peer answered the moved call");
    }
}

/// AC1, move-none: a peer without Tasks gives the same move.
#[test]
fn a_slow_call_to_a_peer_without_tasks_moves_alike() {
    let run = replay("move-none", &HELD, None, json!([]), None);
    check_moved(&run, &case("move-none"), "completed", "echo: one");
    check_no_task_asked(&run);
}

/// move-fail: a tool error after the move ends the task as failed, its result `Task failed: `
/// and the tool's text.
#[test]
fn a_moved_call_that_fails_is_told_as_failed() {
    let args = ["--fault", "1=tool-error", "--hold", "{release}"];
    let run = replay("move-fail", &args, None, json!([]), None);
    check_moved(
        &run,
        &case("move-fail"),
        "failed",
        "Task failed: mcp-peer tool error",
    );
}

/// http, http-events and sse of mcp-move-servers-print.json: a slow call to an HTTP server that
/// answers with JSON or with an event stream, or over the legacy SSE transport, moves as a stdio
/// server's does, and its answer starts the notification Turn.
#[test]
fn an_http_servers_slow_call_moves_and_its_answer_starts_a_turn() {
    for name in ["http", "http-events", "sse"] {
        let run = replay(name, &HELD, None, json!([]), None);
        check_moved(&run, &case(name), "completed", "echo: one");
        check_no_task_asked(&run);
    }
}

/// http-beside and sse-beside: a call to the same HTTP server goes beside the moved one and has
/// its answer first.
#[test]
fn a_call_to_an_http_server_goes_beside_a_moved_one() {
    let mut peer = NAMED.to_vec();
    peer.extend(HELD);
    peer.extend(["--fault", "2=free"]);
    for name in ["http-beside", "sse-beside"] {
        let run = replay(name, &peer, None, json!([]), None);
        let case = case(name);
        check_moved(&run, &case, "completed", "echo: one");
        let quick = case["queue"][1]["queuedToolUse"]["id"].as_str().unwrap();
        check_answered(&run, 2, quick, "echo: two");
    }
}

/// sse-refused: a call whose POST the legacy server refuses fails alone. The stream stays, so the
/// next call is answered on it, and so is the moved one.
#[test]
fn a_refused_legacy_call_fails_beside_a_moved_one() {
    let mut peer = vec!["--list-names", "slow,refuse,quick"];
    peer.extend(HELD);
    peer.extend(["--fault", "2=status:500", "--fault", "3=free"]);
    let run = replay("sse-refused", &peer, None, json!([]), None);
    let case = case("sse-refused");
    check_moved(&run, &case, "completed", "echo: one");
    let recorded = &case["expect"]["stdout"]["userRecords"][1];
    let refused = &run.user_record("toolu_ra_2")["message"]["content"][0];
    assert_eq!(refused["is_error"], recorded["is_error"]);
    let why = recorded["content"].as_str().unwrap();
    assert_eq!(
        refused["content"],
        why.replace("refused", "mcp-peer status 500")
    );
    check_answered(&run, 3, "toolu_ra_3", "echo: three");
}

/// stdio-beside: a call to the same stdio server is sent at once and answered while the moved one
/// is never answered.
#[test]
fn a_call_is_answered_beside_a_moved_one_that_never_is() {
    let case = case("stdio-beside");
    let mut peer = NAMED.to_vec();
    peer.extend(["--fault", "1=hang"]);
    let (run, stderr) = launch("stdio-beside", &peer, None, json!([]), None, &[]);
    assert_eq!(run.bodies.len(), 3);
    assert_eq!(run.kinds(), sequence(&case));
    check_move(&run, &case, 0);
    check_answered(&run, 2, "toolu_pq_2", "echo: two");
    let recorded = case["expect"]["run"]["stderrUtf8"].as_str().unwrap();
    assert_eq!(stderr, recorded.replace("CLAUDE_CODE_", "RYUZI_"));
}

/// stdio-reverse: two calls to one server both move, and the second's answer comes first. Each
/// goes to its own task. The recorded peer answers them two seconds apart, this one at once, so
/// that their ends may be told together.
#[test]
fn two_moved_calls_are_answered_in_reverse() {
    let case = case("stdio-reverse");
    let mut peer = HELD.to_vec();
    peer.extend(["--fault", "1=after"]);
    let run = replay("stdio-reverse", &peer, None, json!([]), None);
    let first = check_move(&run, &case, 0);
    let second = check_move(&run, &case, 1);
    let requests = &case["expect"]["requests"];
    let element = |request: usize| &requests[request]["notifications"][0]["elements"][0];
    let recorded = ends([element(3), element(4)], &first, &second);
    assert_eq!(told(&run), recorded);
}

/// stdio-quit: a server that ends fails the call it ended at and every moved call that waits.
#[test]
fn a_server_that_ends_fails_every_moved_call() {
    let case = case("stdio-quit");
    let mut peer = NAMED.to_vec();
    for fault in ["1=hang", "2=hang", "3=exit"] {
        peer.extend(["--fault", fault]);
    }
    let run = replay("stdio-quit", &peer, None, json!([]), None);
    let first = check_move(&run, &case, 0);
    let second = check_move(&run, &case, 1);
    let recorded = &case["expect"]["requests"][3];
    let ended = &recorded["newToolResults"][0];
    let result = &run.user_record("toolu_px_3")["message"]["content"][0];
    for member in ["is_error", "content"] {
        assert_eq!(result[member], ended[member], "{member}");
    }
    let elements = &recorded["notifications"][0]["elements"];
    let recorded = ends([&elements[0], &elements[1]], &first, &second);
    assert_eq!(told(&run), recorded);
}

/// AC2, disable-tasks: RYUZI_DISABLE_MCP_TASKS changes nothing in print mode.
#[test]
fn the_tasks_switch_changes_nothing_in_print_mode() {
    let run = replay("disable-tasks", &OFFERING_HELD, None, json!([]), None);
    check_moved(&run, &case("disable-tasks"), "completed", "echo: one");
    check_no_task_asked(&run);
}

/// AC2, disable-task-bg: RYUZI_DISABLE_MCP_TASK_BACKGROUND changes nothing in print mode.
#[test]
fn the_task_background_switch_changes_nothing_in_print_mode() {
    let run = replay("disable-task-bg", &OFFERING_HELD, None, json!([]), None);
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

/// http-no-auto, http-default, http-ms-zero and http-disable-bg: an HTTP server's call stays in
/// the foreground under the same switches.
#[test]
fn an_http_servers_call_stays_in_the_foreground_alike() {
    let names = [
        "http-no-auto",
        "http-default",
        "http-ms-zero",
        "http-disable-bg",
    ];
    std::thread::scope(|scope| {
        for name in names {
            scope.spawn(move || {
                let run = replay(name, &["--fault", "1=slow:6000"], None, json!([]), None);
                check_foreground(&run, &case(name));
            });
        }
    });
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
    assert!(run.cancelled(), "the server is told the call is cancelled");
}

/// stdio-late and stdio-late-ceiling of mcp-move-trouble-print.json: a moved call that alone still
/// runs is stopped five seconds after the last Turn, whatever wait ceiling is set above that:
/// nothing on stderr, no notification Turn, and the status and the result of the Turn that ended.
#[test]
fn a_moved_call_that_alone_runs_is_stopped_after_five_seconds() {
    for name in ["stdio-late", "stdio-late-ceiling"] {
        let case = case(name);
        let began = Instant::now();
        let run = replay(name, &["--fault", "1=slow:12000"], None, json!([]), None);
        let ran = began.elapsed();
        // Two seconds until the move, then the five.
        assert!(ran >= Duration::from_secs(7), "{name}: {ran:?}");
        assert_eq!(run.bodies.len(), 2, "{name}");
        assert_eq!(run.kinds(), sequence(&case), "{name}");
        check_move(&run, &case, 0);
        assert_eq!(run.results()[0]["result"], "Started.", "{name}");
    }
}

/// A background command holds the end of the run as it does alone, and with it the moved call
/// beside it: the call has its five seconds once the command's end was told
/// (chunk-jweyq8hm.js `vD`: a running command clears the deadline; not recorded).
#[test]
fn a_moved_call_waits_with_a_background_command() {
    let call = |n: usize, name: &str, input: Value| {
        let id = format!("toolu_{n}");
        tool_use_script(&format!("msg_{n}"), &id, name, &input.to_string())
    };
    let command = json!({"command": "sleep 7", "run_in_background": true});
    let queue = vec![
        call(1, "mcp__peer__slow", json!({"text": "one"})),
        call(2, "Bash", command),
        text_script("msg_3", "Started."),
        text_script("msg_4", "Noted."),
    ];
    let hang = ["--fault", "1=hang"];
    let run = replay("move-none", &hang, Some(queue), json!(["Bash"]), None);
    assert_eq!(run.bodies.len(), 4);
    let told = told(&run);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("<status>completed</status>"), "{told:?}");
    assert!(told[0].contains("toolu_2"), "{told:?}");
    let results = run.results();
    let results: Vec<_> = results.iter().map(|result| &result["result"]).collect();
    assert_eq!(results, ["Started.", "Noted."]);
    assert!(run.cancelled(), "the server is told the call is cancelled");
}

/// A pending wake-up holds the run, but gives a moved call no more time than its five seconds:
/// a wait ceiling that comes later neither names nor stops the call, and once the wake-up's Turn
/// ended the run ends without a further wait (chunk-jweyq8hm.js `vD`, `bD` and `Hv.park`: the
/// deadline runs beside the wake-up and outlives its Turn; not recorded). The same goes for a
/// wake-up that its Turn sets again and one that is cancelled. The first comes due seven seconds
/// after the Turn, once the call's five and the ceiling are over.
#[test]
fn a_pending_wake_up_gives_a_moved_call_no_more_time() {
    let call = |n: usize, name: &str, input: Value| {
        let id = format!("toolu_{n}");
        tool_use_script(&format!("msg_{n}"), &id, name, &input.to_string())
    };
    let pace = json!({"delaySeconds": 60, "reason": "Watching.", "prompt": "check the build"});
    let started = [
        call(1, "mcp__peer__slow", json!({"text": "one"})),
        call(2, "ScheduleWakeup", pace.clone()),
        text_script("msg_3", "Started."),
    ];
    let under = |ceiling, woken: &[String], told: &[&str]| {
        let env = [("RYUZI_PRINT_BG_WAIT_CEILING_MS", ceiling)];
        let hang = ["--fault", "1=hang"];
        let queue = [&started, woken].concat();
        let requests = queue.len();
        let (run, stderr) = launch("move-none", &hang, Some(queue), json!([]), None, &env);
        assert_eq!(run.bodies.len(), requests);
        assert_eq!(texts(run.last(3)), ["check the build"]);
        let results = run.results();
        let results: Vec<_> = results.iter().map(|result| &result["result"]).collect();
        assert_eq!(results, told);
        assert!(run.cancelled(), "the server is told the call is cancelled");
        (stderr, run.after_last)
    };
    let once = [text_script("msg_4", "Woken.")];
    let again = [
        call(4, "ScheduleWakeup", pace),
        text_script("msg_5", "Again."),
        call(6, "ScheduleWakeup", json!({"stop": true})),
        text_script("msg_7", "Stopped."),
    ];
    let (once, again) = std::thread::scope(|scope| {
        let once = scope.spawn(|| under("6000", &once, &["Started.", "Woken."]));
        let again = scope.spawn(|| under("600000", &again, &["Started.", "Again.", "Stopped."]));
        (once.join().unwrap(), again.join().unwrap())
    });
    let ends = |(stderr, waited): &(String, Duration)| {
        stderr.is_empty() && *waited < Duration::from_secs(5)
    };
    assert!(ends(&once) && ends(&again), "{once:?}, {again:?}");
}

/// A moved call whose server never answers does not hold the run: print mode's wait ceiling stops
/// it as it stops the other background work without a deadline (chunk-jweyq8hm.js `Hv.park` and
/// `Nv`, chunk-mtjk75ex.js `I$a`, and the recorded stdio-beside), a ceiling below the call's five
/// seconds once those are over. stderr names the call and no notification Turn follows. The
/// server is told that the call is cancelled, where the recorded one sees only the end of its
/// input (R36's gap).
#[test]
fn the_wait_ceiling_ends_a_moved_call_that_is_never_answered() {
    let env = [("RYUZI_PRINT_BG_WAIT_CEILING_MS", "1000")];
    let hang = ["--fault", "1=hang"];
    let began = Instant::now();
    let (run, stderr) = launch("move-none", &hang, None, json!([]), None, &env);
    let ran = began.elapsed();
    assert!(ran >= Duration::from_secs(7), "{ran:?}");
    assert_eq!(run.bodies.len(), 2);
    assert_eq!(
        stderr.trim_end(),
        "Background tasks still running 1s after the last turn (MCP task \"peer/slow\"); stopping \
         them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely."
    );
    let results = run.results();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "Started.");
    assert!(run.cancelled(), "the server is told the call is cancelled");
    assert_eq!(run.peer.last().unwrap()["type"], "eof");
}
