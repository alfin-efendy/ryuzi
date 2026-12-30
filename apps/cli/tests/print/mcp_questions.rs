//! A tool server that asks for input, and the tools that would show the question or resume a
//! stopped task's polling (F12 R36), with the packaged binary against the mock Provider and a
//! modern peer served by this test executable, replayed against the comparator's recordings
//! fixtures/background/bg-mcp-question-print.json and bg-mcp-resume-print.json. The comparator
//! offers McpTaskShowQuestion and McpTaskResumePolling to nobody who runs it on their own machine
//! (vendor switches in the vendor's cloud only), so Ryuzi offers neither and answers a call of
//! either as the recording does. A recording sets the comparator's `CLAUDE_*` names; a run here
//! sets their `RYUZI_*` names (ADR 0004).

use super::mcp_tasks::FILL;
use super::mock_session::{provider, workspace};
use super::{feed, forward, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SHOW: &str = "McpTaskShowQuestion";
const RESUME: &str = "McpTaskResumePolling";

fn fixture(name: &str) -> Value {
    let text = match name {
        "question" => {
            include_str!("../../../../tests/fixtures/background/bg-mcp-question-print.json")
        }
        "resume" => include_str!("../../../../tests/fixtures/background/bg-mcp-resume-print.json"),
        other => panic!("no fixture {other}"),
    };
    serde_json::from_str(text).unwrap()
}

/// The recorded case `name` of the fixture `file`.
fn case(file: &str, name: &str) -> Value {
    let fixture = fixture(file);
    let cases = fixture["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["name"] == name)
        .unwrap()
        .clone()
}

/// The recorded tool result of the call `id`: its text, or its error.
fn recorded<'a>(case: &'a Value, id: &str) -> &'a Value {
    let results = case["expect"]["toolResults"].as_array().unwrap().iter();
    let mut results = results.filter(|result| result["tool_use_id"] == id);
    results
        .next()
        .unwrap_or_else(|| panic!("no result of {id}"))
}

/// The recorded case's queue of replies.
fn queue(case: &Value) -> Vec<String> {
    let entries = case["queue"].as_array().unwrap().iter().enumerate();
    entries
        .map(|(n, entry)| {
            let message = format!("msg_mcp_question_{n}");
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
}

/// The result the recording's peer gave the request `id` of the question case.
fn peer_result(id: Value) -> Value {
    let case = case("question", "question");
    let transcript = case["expect"]["peer"]["transcript"].as_array().unwrap();
    let mut sent = transcript
        .iter()
        .filter(|line| line["dir"] == "out")
        .map(|line| serde_json::from_str::<Value>(line["line"].as_str().unwrap()).unwrap());
    sent.find(|message| message["id"] == id).unwrap()["result"].take()
}

/// The recording's peer (f12_61_peer.py, protocol modern), served by this test executable as the
/// server `peer`: its discovery, its list, `ask` asking for a color until the retry answers it,
/// and `slow` answering once the test's release file is there. It logs every line it receives.
#[test]
fn question_peer() {
    let (Ok(log), Ok(release)) = (
        std::env::var("MCP_QUESTION_LOG"),
        std::env::var("MCP_QUESTION_RELEASE"),
    ) else {
        return;
    };
    let mut log = fs::File::create(log).unwrap();
    let answer = |id: &Value, result: Value| {
        println!("{}", json!({"jsonrpc": "2.0", "id": id, "result": result}));
    };
    let complete = |text: String| json!({"content": [{"type": "text", "text": text}], "resultType": "complete"});
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        writeln!(log, "{line}").unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        let params = &message["params"];
        match message["method"].as_str().unwrap() {
            "server/discover" => answer(&id, peer_result(json!("server-discover-probe-1"))),
            "tools/list" => answer(&id, peer_result(json!(0))),
            "tools/call" if params["name"] == "slow" => {
                let release = PathBuf::from(&release);
                let done = complete(format!(
                    "slow done: {}",
                    params["arguments"]["text"].as_str().unwrap()
                ));
                std::thread::spawn(move || {
                    let limit = Instant::now() + Duration::from_secs(60);
                    while !release.exists() && Instant::now() < limit {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    println!("{}", json!({"jsonrpc": "2.0", "id": id, "result": done}));
                });
            }
            "tools/call" => match params.get("inputResponses") {
                None => answer(&id, peer_result(json!(1))),
                Some(responses) => {
                    answer(&id, complete(format!("asked done: {}", responses["color"])))
                }
            },
            other => panic!("{other}"),
        }
    }
}

/// One finished run: its stdout records, the bodies of its requests and the messages the peer
/// received.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    received: Vec<Value>,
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

    /// The first tool_result block a request carries for the call `id`.
    fn result(&self, id: &str) -> &Value {
        self.bodies
            .iter()
            .flat_map(|body| body["messages"].as_array().unwrap())
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .unwrap_or_else(|| panic!("no result of {id}"))
    }

    /// That result's text and whether it is an error.
    fn text(&self, id: &str) -> (String, bool) {
        let block = self.result(id);
        let text = match &block["content"] {
            Value::String(text) => text.clone(),
            blocks => blocks[0]["text"].as_str().unwrap().to_owned(),
        };
        (text, block["is_error"] == true)
    }

    /// The result of the call `id` as the recording has it.
    fn assert_recorded(&self, case: &Value, id: &str) {
        let recorded = recorded(case, id);
        let (text, is_error) = self.text(id);
        assert_eq!(json!(text), recorded["content"], "{id}");
        assert_eq!(json!(is_error), recorded["is_error"], "{id}");
    }

    fn methods(&self) -> Vec<&str> {
        let received = self.received.iter();
        received
            .map(|message| message["method"].as_str().unwrap())
            .collect()
    }

    fn calls(&self) -> Vec<&Value> {
        let received = self.received.iter();
        received
            .filter(|message| message["method"] == "tools/call")
            .collect()
    }

    /// Neither tool is offered, listed or named to the Model before it calls one.
    fn assert_neither_tool_offered(&self) {
        let init = &self.records[0];
        assert_eq!(init["subtype"], "init");
        let tools = init["tools"].as_array().unwrap();
        for name in [SHOW, RESUME] {
            assert!(!tools.iter().any(|tool| tool == name), "{name}");
            for body in &self.bodies {
                let offered = body["tools"].as_array().unwrap();
                assert!(!offered.iter().any(|tool| tool["name"] == name), "{name}");
            }
            let first =
                self.bodies[0]["messages"].to_string() + &self.bodies[0]["system"].to_string();
            assert!(!first.contains(name), "{name}");
        }
    }
}

/// Runs the recorded case `case` with its argv and variables under their Ryuzi names, the
/// permissions `allow`, the user settings `settings` and the replies `queue`, against this
/// executable's peer. The peer's `slow` answers once the Provider has received `release`
/// requests. The run succeeds without a word on stderr.
fn launch(case: &Value, queue: &[String], settings: Option<Value>, release: usize) -> Run {
    let dirs = workspace(json!({}));
    let log = dirs.harness().join("peer.jsonl");
    let released = dirs.harness().join("release");
    let server = json!({
        "command": std::env::current_exe().unwrap(),
        "args": ["--exact", "mcp_questions::question_peer", "--nocapture", "--quiet"],
        "env": {"MCP_QUESTION_LOG": log, "MCP_QUESTION_RELEASE": released},
        "timeout": 60000,
    });
    let config = json!({"mcpServers": {"peer": server}});
    fs::write(dirs.workspace.join("mcp.json"), config.to_string()).unwrap();
    if let Some(settings) = settings {
        let file = dirs.dir("config").join("settings.json");
        fs::write(file, settings.to_string()).unwrap();
    }
    let mock = provider(&dirs, &[], queue);
    let argv: Vec<String> = serde_json::from_value(case["argv"].clone()).unwrap();
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        // The recording's requests went to the built-in default Model, which Ryuzi does not
        // have (ADR 0020).
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .envs(dirs.git_guard());
    for (name, value) in case["env"].as_object().unwrap() {
        let rest = name
            .strip_prefix("CLAUDE_CODE_")
            .or_else(|| name.strip_prefix("CLAUDE_"))
            .unwrap();
        command.env(format!("RYUZI_{rest}"), value.as_str().unwrap());
    }
    let output = std::thread::scope(|scope| {
        let run = scope.spawn(|| feed(&mut command, ""));
        while !run.is_finished() {
            let requests = mock.log();
            let requests = requests
                .iter()
                .filter(|record| record["type"].str() == "request");
            if requests.count() >= release {
                fs::write(&released, "").unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        run.join().unwrap()
    });
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert_eq!(stderr, "");
    let requests = mock.finish();
    let lines = |text: &str| -> Vec<Value> {
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };
    Run {
        records: lines(&stdout),
        bodies: requests
            .iter()
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect(),
        received: lines(&fs::read_to_string(&log).unwrap()),
        _dirs: dirs,
    }
}

/// Replays the recorded case `name` of the fixture `file` as recorded.
fn replay(file: &str, name: &str, release: usize) -> (Run, Value) {
    let case = case(file, name);
    let run = launch(&case, &queue(&case), None, release);
    assert_eq!(
        json!(run.bodies.len()),
        case["expect"]["providerRequests"],
        "{name}"
    );
    let results = run
        .records
        .iter()
        .filter(|record| record["type"] == "result");
    let recorded = case["expect"]["stdout"]["resultRecords"]
        .as_array()
        .unwrap();
    let results: Vec<&Value> = results.collect();
    assert_eq!(results.len(), recorded.len(), "{name}");
    for (result, recorded) in results.iter().zip(recorded) {
        for member in [
            "subtype",
            "is_error",
            "num_turns",
            "result",
            "permission_denials",
        ] {
            assert_eq!(result[member], recorded[member], "{name}: {member}");
        }
    }
    (run, case)
}

/// The recorded order of stream records without F01's task records, which Ryuzi does not write
/// for a moved call yet (R36's gap).
fn sequence(case: &Value) -> Vec<String> {
    let recorded = case["expect"]["stdout"]["sequence"].as_array().unwrap();
    let kinds = recorded
        .iter()
        .map(|kind| kind.as_str().unwrap().to_owned());
    let task = [
        "system/background_tasks_changed",
        "system/task_started",
        "system/task_updated",
        "system/task_notification",
    ];
    kinds
        .filter(|kind| !task.contains(&kind.as_str()))
        .collect()
}

/// AC1, question: the server asks while print mode calls it. With nobody to ask, the call is
/// retried as recorded: a new ID and progress token, the same tool use, the question cancelled
/// and the server's state given back; the second answer is the tool's result. A call of
/// McpTaskShowQuestion answers that it is disabled.
#[test]
fn a_servers_question_is_cancelled_where_nobody_can_answer() {
    let (run, case) = replay("question", "question", 0);
    run.assert_recorded(&case, "toolu_q_1");
    run.assert_recorded(&case, "toolu_q_2");
    assert_eq!(run.kinds(), sequence(&case));
    run.assert_neither_tool_offered();
    assert_eq!(
        json!(run.methods()),
        case["expect"]["peer"]["methodsReceived"]
    );

    let transcript = case["expect"]["peer"]["transcript"].as_array().unwrap();
    let recorded: Vec<Value> = transcript
        .iter()
        .filter(|line| line["dir"] == "in")
        .map(|line| serde_json::from_str(line["line"].as_str().unwrap()).unwrap())
        .filter(|message: &Value| message["method"] == "tools/call")
        .collect();
    let calls = run.calls();
    assert_eq!(calls.len(), recorded.len());
    let keys = |call: &Value| -> Vec<String> {
        let params = call["params"].as_object().unwrap();
        params.keys().cloned().collect()
    };
    for (call, recorded) in calls.iter().zip(&recorded) {
        assert_eq!(keys(call), keys(recorded));
        for member in ["name", "arguments", "inputResponses", "requestState"] {
            assert_eq!(
                call["params"][member], recorded["params"][member],
                "{member}"
            );
        }
        let meta = &call["params"]["_meta"];
        assert_eq!(meta["ryuzi/toolUseId"], "toolu_q_1");
        assert_eq!(meta["progressToken"], call["id"]);
        assert!(meta["io.modelcontextprotocol/clientCapabilities"]
            .get("extensions")
            .is_none());
    }
    assert_ne!(calls[0]["id"], calls[1]["id"]);
}

/// AC1 and AC2, offer: neither tool is offered, ToolSearch finds neither, and a call of either
/// with a missing ID answers that it is disabled; the server is never called.
#[test]
fn neither_mcp_question_tool_is_offered_and_a_call_of_either_is_refused() {
    for file in ["question", "resume"] {
        let (run, case) = replay(file, "offer", 0);
        for id in ["toolu_of_1", "toolu_of_2", "toolu_of_3"] {
            run.assert_recorded(&case, id);
        }
        assert_eq!(run.kinds(), sequence(&case));
        run.assert_neither_tool_offered();
        assert_eq!(
            json!(run.methods()),
            case["expect"]["peer"]["methodsReceived"]
        );
    }
}

/// child: a sub-agent's call of either tool answers that it is not available inside subagents,
/// with Ryuzi's words for what to do instead.
#[test]
fn a_sub_agents_call_of_an_mcp_question_tool_is_refused() {
    let (run, case) = replay("question", "child", 0);
    for id in ["toolu_ch_2", "toolu_ch_3"] {
        let recorded = recorded(&case, id);
        let (text, is_error) = run.text(id);
        assert!(is_error, "{text}");
        let first = recorded["firstSentences"].as_str().unwrap();
        let rest = text.strip_prefix(first).unwrap_or_else(|| panic!("{text}"));
        let rest = rest.strip_suffix("</tool_use_error>").unwrap();
        for fact in ["the tools you have", "findings"] {
            assert!(rest.contains(fact), "{fact}: {rest}");
        }
    }
    run.assert_neither_tool_offered();
}

/// AC2, resume-running and resume-finished: a resume of a moved call is refused while the call
/// still runs and in the notification Turn after it ended; nothing reaches the server for it, the
/// call completes and its end is told once.
#[test]
fn a_resume_of_a_moved_call_is_refused_and_the_call_completes() {
    // The request after which the peer answers: the one that carries the refusal, so the call is
    // still running when it is refused; or the one that carries the move's result.
    for (name, move_call, resume_call, release) in [
        ("resume-running", "toolu_rr_1", "toolu_rr_2", 3),
        ("resume-finished", "toolu_rf_1", "toolu_rf_3", 2),
    ] {
        let (run, case) = replay("resume", name, release);
        run.assert_recorded(&case, resume_call);
        assert_eq!(run.kinds(), sequence(&case), "{name}");
        run.assert_neither_tool_offered();
        assert_eq!(
            json!(run.methods()),
            case["expect"]["peer"]["methodsReceived"],
            "{name}"
        );

        let (moved, _) = run.text(move_call);
        let (_, rest) = moved.split_once("background as task ").unwrap();
        let task: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let turn = case["expect"]["notificationTurn"]["request"]
            .as_u64()
            .unwrap() as usize;
        let element = case["expect"]["notificationTurn"]["taskNotification"]
            .as_str()
            .unwrap()
            .replace("{taskId}", &task);
        let told: Vec<bool> = run
            .bodies
            .iter()
            .map(|body| {
                let last = body["messages"].as_array().unwrap().last().unwrap();
                let content = &last["content"];
                let text = content.as_str().or_else(|| content[0]["text"].as_str());
                text.is_some_and(|text| text.contains(&element))
            })
            .collect();
        let expected: Vec<bool> = (1..=run.bodies.len()).map(|n| n == turn).collect();
        assert_eq!(told, expected, "{name}");
    }
}

/// AC2, TaskStop and then a resume, while the server still works and after it finished (read from
/// the source: the recording cannot give a later call a generated ID). The stop is the one that
/// tells the server the call is cancelled; the resume is refused, sends the server nothing and
/// brings no notification.
#[test]
fn a_resume_after_a_stop_resumes_nothing() {
    let call = |n: usize, id: &str, name: &str, input: Value| {
        tool_use_script(&format!("msg_stop_{n}"), id, name, &input.to_string())
    };
    let later = json!({"task_id": "filled by the hook"});
    let search = call(
        1,
        "toolu_s_1",
        "ToolSearch",
        json!({"query": "select:TaskStop"}),
    );
    let slow = call(2, "toolu_s_2", "mcp__peer__slow", json!({"text": "one"}));
    let stop = call(3, "toolu_s_3", "TaskStop", later.clone());
    let resume = call(4, "toolu_s_4", RESUME, later);
    let offer = case("resume", "offer");
    let refusal = recorded(&offer, "toolu_of_3")["content"].clone();
    // The recorded run's variables, with TaskStop allowed besides.
    let mut case = case("resume", "resume-running");
    case["argv"] = json!([
        "-p",
        "Stop it.",
        "--mcp-config",
        "mcp.json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--allowedTools",
        "mcp__peer__slow,TaskStop"
    ]);
    for finished in [false, true] {
        let mut queue = vec![search.clone(), slow.clone()];
        if finished {
            queue.push(text_script("msg_stop_started", "Started."));
        }
        queue.extend([stop.clone(), resume.clone()]);
        queue.push(text_script("msg_stop_done", "Stopped."));

        let dirs = FreshDirs::new();
        let hook = dirs.harness().join("fill.sh");
        fs::write(&hook, FILL).unwrap();
        let hook = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
        let matcher = "TaskStop|McpTaskResumePolling";
        let settings = json!({"hooks": {"PreToolUse": [{"matcher": matcher, "hooks": [hook]}]}});
        // A finished peer answers at once after the move; a running one never does.
        let release = if finished { 3 } else { usize::MAX };
        let run = launch(&case, &queue, Some(settings), release);

        let (stopped, is_error) = run.text("toolu_s_3");
        let cancelled = run
            .received
            .iter()
            .filter(|message| message["method"] == "notifications/cancelled")
            .count();
        if finished {
            assert!(is_error, "{stopped}");
            assert_eq!(cancelled, 0, "{stopped}");
        } else {
            assert!(!is_error, "{stopped}");
            let stopped: Value = serde_json::from_str(&stopped).unwrap();
            assert_eq!(stopped["task_type"], "mcp_task");
            assert_eq!(cancelled, 1);
        }
        let (refused, is_error) = run.text("toolu_s_4");
        assert!(is_error);
        assert_eq!(json!(refused), refusal);
        let mut methods = vec!["server/discover", "tools/list", "tools/call"];
        methods.extend((!finished).then_some("notifications/cancelled"));
        assert_eq!(run.methods(), methods, "finished: {finished}");
        let results = run
            .records
            .iter()
            .filter(|record| record["type"] == "result");
        assert_eq!(results.count(), if finished { 2 } else { 1 });
    }
}
