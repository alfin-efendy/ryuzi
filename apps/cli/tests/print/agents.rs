//! A sub-agent launched in the background in print mode, with the packaged binary against the
//! mock Provider: the stream-json records of its launch and its end, the two results and where
//! they stand (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent),
//! and json and text output beside them. What the launch and the notification tell the model is
//! tests/tool_loop/agent.rs's.

use super::mock_session::{bodies, provider, workspace};
use super::{feed, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::process::Output;

const MODEL: &str = "claude-opus-5-5";
const STREAM: [&str; 3] = ["--output-format", "stream-json", "--verbose"];
const CALL: &str = "toolu_agent_1";
/// The records of a run whose first Turn launches one sub-agent and whose second Turn its
/// notification starts: the first Turn's result stands with the second's, at the end.
const SEQUENCE: [&str; 13] = [
    "system/init",
    "assistant",
    "system/background_tasks_changed",
    "system/task_started",
    "user",
    "assistant",
    "system/task_updated",
    "system/task_notification",
    "system/background_tasks_changed",
    "system/init",
    "assistant",
    "result/success",
    "result/success",
];
/// The members every record has besides its own.
const COMMON: [&str; 3] = ["uuid", "session_id", "written_at"];

/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";
/// `script` for a request of the main conversation (tools/mock-provider/README.md, `@unless`).
fn main_reply(script: String) -> String {
    format!("@unless {CHILD}\n\n{script}")
}

/// Release the child only once the main conversation waits for its end.
fn child_reply(script: String) -> String {
    format!("@match {CHILD}\n@hold {{gates}}/waiting\n\n{script}")
}

/// The sub-agent's request answered with an API error of `status`, after the launching Turn.
fn child_refused(status: u16) -> String {
    format!("@match {CHILD}\n@hold {{gates}}/waiting\n@status {status}\n")
}

/// The mock script of an Agent call without the run_in_background member.
fn agent() -> String {
    let input = json!({"description": "Say SUB_ALPHA", "prompt": "Say the word SUB_ALPHA."});
    tool_use_script("msg_agent_1", CALL, "Agent", &input.to_string())
}

/// The mock script of the queue's entry `n`: the reply `text`.
fn text(n: usize, text: &str) -> String {
    text_script(&format!("msg_agent_{n}"), text)
}

/// One finished run: its output, the bodies of the requests it sent, and its folders.
struct Run {
    output: Output,
    bodies: Vec<Value>,
    dirs: FreshDirs,
}

impl Run {
    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    /// The stream-json records of a run that succeeded with nothing on stderr.
    fn records(&self) -> Vec<Value> {
        self.succeeded();
        self.any_records()
    }

    fn any_records(&self) -> Vec<Value> {
        let lines = self.stdout().lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn succeeded(&self) {
        assert_eq!(String::from_utf8_lossy(&self.output.stderr), "");
        assert_eq!(self.output.status.code(), Some(0));
    }

    /// The text of the last user message of request `index`, counted from 0.
    fn last_prompt(&self, index: usize) -> &str {
        let messages = self.bodies[index]["messages"].as_array().unwrap();
        let last = messages.last().unwrap();
        assert_eq!(last["role"], "user");
        last["content"][0]["text"].as_str().unwrap()
    }
}

/// One run of `-p` with the output options `rest` in `dirs`, against a mock of its own started
/// with `mock` that answers with `queue` in order.
fn launch_in(dirs: FreshDirs, rest: &[&str], mock: &[&str], queue: &[String]) -> Run {
    let mut argv = vec!["-p", "Run the sub-agent.", "--model", MODEL];
    argv.extend(rest);
    fed(dirs, &argv, "", mock, queue)
}

/// One run of `argv` with `stdin` in `dirs`, against a mock of its own started with `mock` that
/// answers with `queue` in order.
fn fed(dirs: FreshDirs, argv: &[&str], stdin: &str, mock: &[&str], queue: &[String]) -> Run {
    let mut queue = queue.to_vec();
    let gates = super::agent_gates::Gates::prepare(dirs.harness(), &mut queue);
    let mock = provider(&dirs, mock, &queue);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let output = gates.run(&mut command, |command| feed(command, stdin));
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    Run {
        output,
        bodies: bodies(mock),
        dirs,
    }
}

/// One run of `-p` that reads `records`, user records with these prompts, as stream-json input
/// and writes stream-json, against a mock of its own that answers with `queue` in order.
fn read_records(records: &[&str], queue: &[String]) -> Run {
    let mut argv = vec!["-p", "--model", MODEL, "--input-format", "stream-json"];
    argv.extend(STREAM);
    let record = |prompt: &&str| {
        let record = json!({"type": "user", "message": {"role": "user", "content": prompt}});
        format!("{record}\n")
    };
    let stdin: String = records.iter().map(record).collect();
    fed(FreshDirs::new(), &argv, &stdin, &[], queue)
}

fn launch(rest: &[&str], mock: &[&str], queue: &[String]) -> Run {
    launch_in(FreshDirs::new(), rest, mock, queue)
}

/// The run of the comparator's measurement: the Agent call, the main conversation's MAIN_SAYS,
/// the sub-agent's CHILD_SAYS once the launching Turn has ended and, for the notification,
/// NOTIFIED.
fn measured(rest: &[&str]) -> Run {
    launch(rest, &[], &measured_queue())
}

fn measured_queue() -> [String; 4] {
    [
        agent(),
        main_reply(text(2, "MAIN_SAYS")),
        child_reply(text(3, "CHILD_SAYS")),
        main_reply(text(4, "NOTIFIED")),
    ]
}

fn kinds(records: &[Value]) -> Vec<String> {
    let kind = |record: &Value| {
        let kind = record["type"].as_str().unwrap();
        match record["subtype"].as_str() {
            Some(subtype) => format!("{kind}/{subtype}"),
            None => kind.to_owned(),
        }
    };
    records.iter().map(kind).collect()
}

/// The names of `object`'s members in the order written, without those every record has.
fn names(object: &Value) -> Vec<&str> {
    let names = object.as_object().unwrap().keys().map(String::as_str);
    names.filter(|name| !COMMON.contains(name)).collect()
}

fn results(records: &[Value]) -> Vec<&Value> {
    let results = records.iter().filter(|record| record["type"] == "result");
    results.collect()
}

/// The input tokens of the run's usage by Model, in `member` of `result`.
fn run_input(result: &Value, member: &str) -> Value {
    result[member][MODEL]["inputTokens"].clone()
}

/// The sub-agent's ID and its output file, from the task_started record and the launch's
/// result, whose members are the comparator's in its order.
fn launched(records: &[Value]) -> (String, String) {
    let started = &records[3];
    let id = started["task_id"].as_str().unwrap();
    assert!(
        id.len() == 17 && id.starts_with('a') && id[1..].bytes().all(|b| b.is_ascii_hexdigit()),
        "{id}"
    );
    let used = &records[4]["tool_use_result"];
    let file = used["outputFile"].as_str().unwrap();
    assert!(file.ends_with(&format!("\\tasks\\{id}.output")), "{file}");
    assert_eq!(
        used.to_string(),
        json!({
            "isAsync": true,
            "status": "async_launched",
            "agentId": id,
            "description": "Say SUB_ALPHA",
            "resolvedModel": MODEL,
            "prompt": "Say the word SUB_ALPHA.",
            "outputFile": file,
            "canReadOutputFile": true,
            "canContinueAgent": true,
        })
        .to_string()
    );
    (id.to_owned(), file.to_owned())
}

/// The launch's records, as the comparator writes a background sub-agent's: the list of running
/// tasks, the task's start and the call's user record; the run ID they name.
fn assert_launch(records: &[Value], id: &str) -> String {
    let started = &records[3];
    assert_eq!(
        names(started),
        [
            "type",
            "subtype",
            "task_id",
            "run_id",
            "tool_use_id",
            "description",
            "subagent_type",
            "is_backgrounded",
            "spawn_depth",
            "task_type",
            "prompt"
        ]
    );
    let run_id = started["run_id"].as_str().unwrap();
    assert!(!run_id.is_empty());
    assert_eq!(started["tool_use_id"], CALL);
    assert_eq!(started["description"], "Say SUB_ALPHA");
    assert_eq!(started["subagent_type"], "general-purpose");
    assert_eq!(started["is_backgrounded"], true);
    assert_eq!(started["spawn_depth"], 1);
    assert_eq!(started["task_type"], "local_agent");
    assert_eq!(started["prompt"], "Say the word SUB_ALPHA.");
    let tasks = records[2]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(
        names(&tasks[0]),
        [
            "task_id",
            "run_id",
            "task_type",
            "subagent_type",
            "description",
            "start_time"
        ]
    );
    assert_eq!(tasks[0]["task_id"], id);
    assert_eq!(tasks[0]["run_id"], run_id);
    assert_eq!(tasks[0]["task_type"], "local_agent");
    assert_eq!(tasks[0]["subagent_type"], "general-purpose");
    assert_eq!(tasks[0]["description"], "Say SUB_ALPHA");
    assert!(tasks[0]["start_time"].is_u64());
    let result = &records[4]["message"]["content"][0];
    assert_eq!(result["tool_use_id"], CALL);
    assert!(result.get("is_error").is_none());
    let opening = format!("Async agent launched successfully.\nagentId: {id}\n");
    assert!(result["content"].as_str().unwrap().starts_with(&opening));
    assert_eq!(records[8]["tasks"], json!([]));
    run_id.to_owned()
}

/// A completed sub-agent's records, between the first Turn's last reply and the next Turn's
/// init: its final message is the notification's summary, as a report, with its usage. The two
/// results come last. The first is the first Turn's, with that Turn's own usage and with the
/// run's usage by Model, the sub-agent's included, as it is when the result is written; the
/// second is the notification Turn's, with the task's run as its origin.
#[test]
fn a_background_sub_agent_is_told_with_the_comparators_records_in_their_order() {
    let run = measured(&STREAM);
    let records = run.records();
    assert_eq!(run.bodies.len(), 4);
    assert_eq!(kinds(&records), SEQUENCE);
    let (id, file) = launched(&records);
    let run_id = assert_launch(&records, &id);

    let updated = &records[6];
    assert_eq!(
        names(updated),
        ["type", "subtype", "task_id", "run_id", "patch"]
    );
    assert_eq!(
        (&updated["task_id"], &updated["run_id"]),
        (&json!(id), &json!(run_id))
    );
    assert_eq!(names(&updated["patch"]), ["status", "end_time"]);
    assert_eq!(updated["patch"]["status"], "completed");
    let notification = &records[7];
    assert_eq!(
        names(notification),
        [
            "type",
            "subtype",
            "task_id",
            "run_id",
            "tool_use_id",
            "status",
            "output_file",
            "summary",
            "summary_is_report",
            "usage"
        ]
    );
    assert_eq!(notification["task_id"], id.as_str());
    assert_eq!(notification["run_id"], run_id.as_str());
    assert_eq!(notification["tool_use_id"], CALL);
    assert_eq!(notification["status"], "completed");
    assert_eq!(notification["output_file"], file.as_str());
    assert_eq!(notification["summary"], "CHILD_SAYS");
    assert_eq!(notification["summary_is_report"], true);
    let usage = &notification["usage"];
    assert_eq!(names(usage), ["total_tokens", "tool_uses", "duration_ms"]);
    assert_eq!(
        (&usage["total_tokens"], &usage["tool_uses"]),
        (&json!(17), &json!(0))
    );
    assert!(usage["duration_ms"].is_u64());

    let [first, second] = results(&records)[..] else {
        panic!("two results");
    };
    assert_eq!(
        (&first["result"], &first["result_index"]),
        (&json!("MAIN_SAYS"), &json!(0))
    );
    assert_eq!(first["num_turns"], 2);
    assert_eq!(first["usage"]["input_tokens"], 24);
    assert!(first.get("origin").is_none());
    assert_eq!(first["permission_denials"], json!([]));
    assert_eq!(run_input(first, "modelUsage"), 48);
    assert_eq!(
        first["model_usage_since_last_result"], first["modelUsage"],
        "everything since the run began"
    );
    let stats = &first["subagent_stats"];
    assert_eq!(stats["spawned"], 1);
    assert_eq!(
        stats["requested"],
        json!({"background": 0, "foreground": 0, "unset": 1})
    );
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(
        (&stats["completed"], &stats["failed"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(stats["by_type"], json!({"general-purpose": 1}));

    assert_eq!(
        (&second["result"], &second["result_index"]),
        (&json!("NOTIFIED"), &json!(1))
    );
    assert_eq!(second["num_turns"], 1);
    assert_eq!(second["usage"]["input_tokens"], 12);
    assert_eq!(
        second["origin"],
        json!({"kind": "task-notification", "producer": "session-task", "runId": run_id})
    );
    assert_eq!(second["modelUsage"], first["modelUsage"]);
    assert_eq!(second["model_usage_since_last_result"], json!({}));
    assert_eq!(second["total_cost_usd"], first["total_cost_usd"]);
    assert_eq!(second["subagent_stats"], first["subagent_stats"]);

    // The sub-agent's own rounds are in no record.
    for record in &records {
        if let Some(parent) = record.get("parent_tool_use_id") {
            assert!(parent.is_null(), "{record}");
        }
    }
    assert!(!run.stdout().contains("msg_agent_3"));
    let prompt = run.last_prompt(3);
    assert!(prompt.contains(&format!(
        "<task-id>{id}</task-id>\n<tool-use-id>{CALL}</tool-use-id>\n<output-file>{file}\
         </output-file>\n<status>completed</status>"
    )));
    assert!(prompt.contains("<result>CHILD_SAYS</result>"));
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// A sub-agent whose request the Provider refuses, which Ryuzi does not retry, has failed: the
/// reason is the error of its task's change and its notification's summary, the Provider's
/// error is its failure's message, and the notification has no report and no usage.
#[test]
fn a_failed_background_sub_agent_is_told_with_its_reason() {
    let queue = [
        agent(),
        main_reply(text(2, "MAIN_SAYS")),
        child_refused(400),
        main_reply(text(4, "NOTIFIED")),
    ];
    let run = launch(&STREAM, &[], &queue);
    let records = run.records();
    assert_eq!(run.bodies.len(), 4);
    assert_eq!(kinds(&records), SEQUENCE);
    let (id, file) = launched(&records);
    let run_id = assert_launch(&records, &id);

    let updated = &records[6];
    assert_eq!(names(&updated["patch"]), ["status", "end_time", "error"]);
    assert_eq!(updated["patch"]["status"], "failed");
    let reason = updated["patch"]["error"].as_str().unwrap();
    assert!(reason.contains("400"), "{reason}");
    // The comparator's task end for a failed request wraps the Provider's error, which is the
    // failure's message (failed-subagent-request.json, comparatorPrint.taskEnd).
    let recorded = &failed_request()["comparatorPrint"]["taskEnd"]["notification"];
    let (wrapper, _) = recorded["summary"]
        .as_str()
        .unwrap()
        .split_once("API Error:")
        .unwrap();
    let message = reason.strip_prefix(wrapper).expect("the comparator's text");
    assert!(message.starts_with("API Error: 400 "), "{reason}");
    let notification = &records[7];
    assert_eq!(
        names(notification),
        [
            "type",
            "subtype",
            "task_id",
            "run_id",
            "tool_use_id",
            "status",
            "output_file",
            "summary",
            "failure"
        ]
    );
    assert_eq!(notification["run_id"], run_id.as_str());
    assert_eq!(notification["status"], "failed");
    assert_eq!(notification["output_file"], file.as_str());
    assert_eq!(notification["summary"], reason);
    assert_eq!(notification["failure"], json!({ "message": message }));

    let [first, second] = results(&records)[..] else {
        panic!("two results");
    };
    assert_eq!(first["result"], "MAIN_SAYS");
    assert_eq!(second["result"], "NOTIFIED");
    for result in [first, second] {
        let stats = &result["subagent_stats"];
        assert_eq!(
            (&stats["completed"], &stats["failed"]),
            (&json!(0), &json!(1))
        );
        assert_eq!(stats["started_in_background"], 1);
        assert_eq!(run_input(result, "modelUsage"), 36);
    }
    let prompt = run.last_prompt(3);
    assert!(prompt.contains("<status>failed</status>\n<summary>Agent \"Say SUB_ALPHA\" failed: "));
    assert!(!prompt.contains("<result>") && !prompt.contains("<usage>"));
}

/// A call the sub-agent was denied is among the denials of the result written after its end
/// was told, here the notification Turn's (not measured), and is counted as one of the
/// sub-agent's tool uses. Its tool use writes a task_progress record before the end's records
/// (fixtures/background/task-records-print.json, bg-bash: task_progress before task_updated).
#[test]
fn a_background_sub_agents_denied_call_is_in_the_result_after_its_end() {
    let input = json!({"command": "mkdir probe-dir-9", "description": "Create probe-dir-9"});
    let bash = tool_use_script("msg_agent_3", "toolu_child", "Bash", &input.to_string());
    let queue = [
        agent(),
        main_reply(text(2, "MAIN_SAYS")),
        child_reply(bash),
        child_reply(text(4, "CHILD_SAYS")),
        main_reply(text(5, "NOTIFIED")),
    ];
    let run = launch(&STREAM, &[], &queue);
    let records = run.records();
    assert_eq!(run.bodies.len(), 5);
    let mut sequence = SEQUENCE.to_vec();
    sequence.insert(6, "system/task_progress");
    assert_eq!(kinds(&records), sequence);
    assert!(!run.dirs.workspace.join("probe-dir-9").exists());
    assert_eq!(records[6]["last_tool_name"], "Bash");
    assert_eq!(records[8]["usage"]["tool_uses"], 1);
    let [first, second] = results(&records)[..] else {
        panic!("two results");
    };
    assert_eq!(first["permission_denials"], json!([]));
    assert_eq!(
        second["permission_denials"],
        json!([{"tool_name": "Bash", "tool_use_id": "toolu_child", "tool_input": input}])
    );
    assert_eq!(first["usage"]["input_tokens"], 24);
    assert_eq!(run_input(first, "modelUsage"), 60);
    assert_eq!(run_input(first, "model_usage_since_last_result"), 60);
}

/// A background command's end starts a notification Turn too, but the result of the Turn that
/// started it is not held: it is written when that Turn ends, before the command's end is told.
#[test]
fn a_background_commands_first_result_is_not_held() {
    let input = json!({
        "command": "sleep 3; echo CMD_OUT",
        "description": "wait",
        "run_in_background": true,
    });
    let queue = [
        tool_use_script("msg_agent_1", CALL, "Bash", &input.to_string()),
        text(2, "MAIN_SAYS"),
        text(3, "NOTIFIED"),
    ];
    let dirs = workspace(json!({"allow": ["Bash"]}));
    let run = launch_in(dirs, &STREAM, &[], &queue);
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "assistant",
            "system/background_tasks_changed",
            "system/task_started",
            "user",
            "assistant",
            "result/success",
            "system/task_updated",
            "system/task_notification",
            "system/background_tasks_changed",
            "system/init",
            "assistant",
            "result/success",
        ]
    );
    let [first, second] = results(&records)[..] else {
        panic!("two results");
    };
    assert_eq!(run_input(first, "model_usage_since_last_result"), 24);
    assert_eq!(run_input(second, "model_usage_since_last_result"), 12);
    assert_eq!(run_input(second, "modelUsage"), 36);
}

/// A notification Turn the Provider refuses still has the held result of the first Turn
/// written before its own error result.
#[test]
fn a_refused_notification_turn_follows_the_held_result() {
    let queue = [
        agent(),
        main_reply(text(2, "MAIN_SAYS")),
        child_reply(text(3, "CHILD_SAYS")),
        format!("@unless {CHILD}\n@status 400\n"),
    ];
    let run = launch(&STREAM, &[], &queue);
    assert_eq!(run.bodies.len(), 4);
    assert_ne!(run.output.status.code(), Some(0));
    let records = run.any_records();
    let kinds = kinds(&records);
    assert_eq!(kinds[..10], SEQUENCE[..10]);
    let [.., held, failed] = &records[..] else {
        panic!("two results");
    };
    assert_eq!(results(&records).len(), 2);
    assert_eq!(
        (&held["type"], &held["subtype"]),
        (&json!("result"), &json!("success"))
    );
    assert_eq!(
        (&held["result"], &held["result_index"]),
        (&json!("MAIN_SAYS"), &json!(0))
    );
    assert_eq!(run_input(held, "modelUsage"), 36);
    assert_eq!(run_input(held, "model_usage_since_last_result"), 36);
    assert_eq!(failed["type"], "result");
    assert_eq!(
        (&failed["is_error"], &failed["result_index"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(failed["origin"]["kind"], "task-notification");
    assert_eq!(failed["model_usage_since_last_result"], json!({}));
}

/// With stream-json input a launched sub-agent's notification starts a Turn of its own as with
/// a prompt argument: the run does not end before that Turn ran, the model is told the
/// sub-agent's final message, and the launching Turn's result is held until then. The Turn of
/// the record queued behind the first comes before the notification Turn, and its result is
/// held too while the sub-agent runs (fixtures/background/print-concurrency-print.json,
/// input-held; there the queued record joins the launching Turn's next request, f01's).
#[test]
fn stream_json_input_runs_the_notification_turn_of_a_launched_sub_agent() {
    let run = read_records(&["Run the sub-agent."], &measured_queue());
    let records = run.records();
    assert_eq!(run.bodies.len(), 4);
    assert_eq!(kinds(&records), SEQUENCE);
    let (id, _) = launched(&records);
    let run_id = assert_launch(&records, &id);
    let prompt = run.last_prompt(3);
    assert!(prompt.contains(&format!("<task-id>{id}</task-id>")));
    assert!(prompt.contains("<result>CHILD_SAYS</result>"));
    let [first, second] = results(&records)[..] else {
        panic!("two results");
    };
    assert_eq!(
        (&first["result"], &first["result_index"]),
        (&json!("MAIN_SAYS"), &json!(0))
    );
    assert!(first.get("origin").is_none());
    assert_eq!(first["usage"]["input_tokens"], 24);
    assert_eq!(run_input(first, "modelUsage"), 48);
    assert_eq!(
        (&second["result"], &second["result_index"]),
        (&json!("NOTIFIED"), &json!(1))
    );
    assert_eq!(second["origin"]["runId"], run_id.as_str());
    assert_eq!(second["model_usage_since_last_result"], json!({}));

    let queue = [
        agent(),
        main_reply(text(2, "MAIN_SAYS")),
        child_reply(text(3, "CHILD_SAYS")),
        main_reply(text(4, "SECOND_SAYS")),
        main_reply(text(5, "NOTIFIED")),
    ];
    let run = read_records(&["Run the sub-agent.", "Then this."], &queue);
    let records = run.records();
    assert_eq!(run.bodies.len(), 5);
    let mut sequence = SEQUENCE[..6].to_vec();
    sequence.extend(["system/init", "assistant"]);
    sequence.extend(&SEQUENCE[6..11]);
    sequence.extend(["result/success"; 3]);
    assert_eq!(kinds(&records), sequence);
    assert!(run.last_prompt(4).contains("<result>CHILD_SAYS</result>"));
    let queued = run
        .bodies
        .iter()
        .find(|body| body["messages"].to_string().contains("Then this."))
        .unwrap();
    let messages = queued["messages"].as_array().unwrap();
    let [.., said, queued] = &messages[..] else {
        panic!("{messages:?}");
    };
    assert_eq!(said["content"][0]["text"], "MAIN_SAYS");
    assert!(queued.to_string().contains("Then this."), "{queued}");
    let texts: Vec<_> = results(&records)
        .iter()
        .map(|result| (result["result"].clone(), result["result_index"].clone()))
        .collect();
    assert_eq!(
        texts,
        [
            (json!("MAIN_SAYS"), json!(0)),
            (json!("SECOND_SAYS"), json!(1)),
            (json!("NOTIFIED"), json!(2))
        ]
    );
    assert!(results(&records)[1].get("origin").is_none());
    assert_eq!(results(&records)[2]["origin"]["kind"], "task-notification");
}

/// The launch's record names the Model the Turn's requests go to: after a fallback, the
/// fallback Model, not the one the run started with.
#[test]
fn a_launch_after_a_fallback_names_the_fallback_model() {
    let queue = measured_queue();
    let mut rest = STREAM.to_vec();
    rest.extend(["--fallback-model", "backup"]);
    let overloaded = ["--respond", "status:529"].repeat(3);
    let run = launch(&rest, &overloaded, &queue);
    let records = run.records();
    assert_eq!(run.bodies.len(), 7);
    assert_eq!(run.bodies[2]["model"], MODEL);
    assert_eq!(run.bodies[3]["model"], "backup");
    let launches: Vec<_> = records
        .iter()
        .filter(|record| record["tool_use_result"]["status"] == "async_launched")
        .collect();
    let [launch] = launches[..] else {
        panic!("one launch: {launches:?}");
    };
    assert_eq!(launch["tool_use_result"]["resolvedModel"], "backup");
    let called = records.iter().find(|record| {
        record["type"] == "assistant" && record["message"]["content"][0]["type"] == "tool_use"
    });
    assert_eq!(called.unwrap()["message"]["model"], "backup");
}

/// json output prints one line, the notification Turn's result, with the run's usage by Model;
/// text output prints the last Turn's text, as it does after a background command.
#[test]
fn json_and_text_output_answer_with_the_notification_turn() {
    let run = measured(&["--output-format", "json"]);
    run.succeeded();
    assert_eq!(run.bodies.len(), 4);
    let line = run.stdout().strip_suffix('\n').expect("a final LF");
    assert!(!line.contains('\n'), "one line");
    let result: Value = serde_json::from_str(line).unwrap();
    assert_eq!(
        (&result["result"], &result["result_index"]),
        (&json!("NOTIFIED"), &json!(1))
    );
    assert_eq!(result["num_turns"], 1);
    assert_eq!(result["usage"]["input_tokens"], 12);
    assert_eq!(run_input(&result, "modelUsage"), 48);
    assert_eq!(names(&result["origin"]), ["kind", "producer", "runId"]);
    assert_eq!(result["origin"]["kind"], "task-notification");
    let stats = &result["subagent_stats"];
    assert_eq!(
        (&stats["started_in_background"], &stats["completed"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);

    let run = measured(&[]);
    run.succeeded();
    assert_eq!(run.bodies.len(), 4);
    assert_eq!(run.stdout(), "NOTIFIED\n");
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// The recording of a failed sub-agent request in both programs and both clients.
fn failed_request() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/failed-subagent-request.json"
    ))
    .unwrap()
}

/// The comparator's foreground Agent returns an error tool_result while print mode's
/// main Turn succeeds (fixtures/background/failed-subagent-request.json).
#[test]
fn a_failed_foreground_sub_agent_request_continues_the_print_turn() {
    let fixture = failed_request();
    let agent = &fixture["agent"];
    let expected = &fixture["comparatorPrint"];
    let main_reply = fixture["mainReply"].as_str().unwrap();
    let status = fixture["provider"]["failure"]["status"].as_u64().unwrap();
    let main_plan = format!("reply:{main_reply}");
    let failed_plan = format!("status:{status}");
    let queue = [tool_use_script(
        "msg_agent54",
        agent["id"].as_str().unwrap(),
        agent["name"].as_str().unwrap(),
        &agent["input"].to_string(),
    )];
    let mut argv = vec![
        "-p",
        fixture["prompt"].as_str().unwrap(),
        "--model",
        fixture["provider"]["model"].as_str().unwrap(),
    ];
    argv.extend(STREAM);
    let run = fed(
        FreshDirs::new(),
        &argv,
        "",
        &[
            "--respond",
            "reply",
            "--respond",
            &failed_plan,
            "--respond",
            &main_plan,
        ],
        &queue,
    );
    let records = run.records();
    assert_eq!(run.bodies.len(), 3);
    let child_messages = run.bodies[1]["messages"].as_array().unwrap();
    assert!(child_messages.iter().any(|message| {
        message["role"] == "user"
            && message["content"]
                .as_array()
                .unwrap()
                .iter()
                .any(|block| block["type"] == "text" && block["text"] == agent["input"]["prompt"])
    }));
    let call_result = run.bodies[2]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == agent["id"])
        .unwrap();
    assert_eq!(call_result["tool_use_id"], agent["id"]);
    assert_eq!(call_result["is_error"], expected["agentResult"]["is_error"]);
    // The comparator's text wraps the Provider's error, which Ryuzi words as for any request.
    let recorded = expected["agentResult"]["content"].as_str().unwrap();
    let (wrapper, _) = recorded.split_once("API Error:").unwrap();
    let content = call_result["content"].as_str().unwrap();
    assert!(
        content.starts_with(&format!("{wrapper}API Error: {status} ")),
        "{content}"
    );
    let result = results(&records)[0];
    assert_eq!(result["subtype"], expected["result"]["subtype"]);
    assert_eq!(result["is_error"], expected["result"]["is_error"]);
    assert_eq!(result["result"], expected["result"]["result"]);
    assert_eq!(
        result["subagent_stats"]["failed"],
        expected["result"]["failed"]
    );
    // The sub-agent's prompt record comes first (comparatorPrint.stdoutRecords).
    let user = records
        .iter()
        .find(|record| record["type"] == "user" && record["parent_tool_use_id"].is_null())
        .unwrap();
    assert_eq!(
        user["message"]["content"][0]["is_error"],
        expected["agentResult"]["is_error"]
    );
    assert_eq!(user["message"]["content"][0]["content"], content);
    let marked = expected["toolUseResult"].as_str().unwrap();
    let (mark, _) = marked.split_once(wrapper).unwrap();
    assert_eq!(user["tool_use_result"], format!("{mark}{content}"));
    // The meta names the Provider's error as the remedy, without the comparator's details.
    let meta = &user["tool_result_meta"][0];
    assert_eq!(names(meta), ["id", "remedy", "permission_decision"]);
    let remedy = &expected["toolResultMetaRemedy"];
    assert_eq!(names(&meta["remedy"]), ["kind", "message"]);
    assert_eq!(meta["remedy"]["kind"], remedy["kind"]);
    assert_eq!(
        meta["remedy"]["message"],
        content.strip_prefix(wrapper).unwrap()
    );
}

/// The recording of a foreground sub-agent's records with and without --forward-subagent-text.
fn forwarding() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/print/forward-subagent-text.json"
    ))
    .unwrap()
}

/// The mock script of the sub-agent's reply: a thinking block, then a text block.
fn thinking_then_text() -> String {
    let events = [
        json!({"type": "message_start", "message": {"id": "msg_child_1", "type": "message",
            "role": "assistant", "model": "{{model}}", "content": [], "stop_reason": null,
            "stop_sequence": null, "usage": {"input_tokens": 12, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "thinking_delta", "thinking": "The parent wants SUB_ALPHA."}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "signature_delta", "signature": "c2lnbmF0dXJlLWMwNXcz"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1,
            "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 1,
            "delta": {"type": "text_delta", "text": "CHILD_SAYS"}}),
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn",
            "stop_sequence": null}, "usage": {"output_tokens": 20}}),
        json!({"type": "message_stop"}),
    ];
    let event = |data: &Value| {
        format!(
            "event: {}\ndata: {data}\n\n",
            data["type"].as_str().unwrap()
        )
    };
    events.iter().map(event).collect()
}

/// The assistant and user records of `records` in order: the type, and the parent call for a
/// sub-agent's record or `main`, as the fixture's sequence names them.
fn conversation(records: &[Value]) -> Vec<String> {
    let kind = |record: &Value| match record["parent_tool_use_id"].as_str() {
        Some(parent) => format!("{} parent {parent}", record["type"].as_str().unwrap()),
        None => format!("{} main", record["type"].as_str().unwrap()),
    };
    let records = records
        .iter()
        .filter(|r| r["type"] == "assistant" || r["type"] == "user");
    records.map(kind).collect()
}

/// A record's members in order, its message's, and each content block's type and members.
fn shape(record: &Value) -> Value {
    let keys =
        |object: &Value| -> Vec<String> { object.as_object().unwrap().keys().cloned().collect() };
    let blocks = record["message"]["content"].as_array().unwrap();
    let blocks: Vec<Value> = blocks
        .iter()
        .map(|block| json!([block["type"], keys(block)]))
        .collect();
    json!({"record": keys(record), "message": keys(&record["message"]), "blocks": blocks})
}

/// The recorded run `name` executed by Ryuzi: the Agent call with run_in_background false, the
/// sub-agent's Read call when the run has one, its thinking and text reply, the main reply.
fn forwarded_run(name: &str) {
    let fixture = forwarding();
    let runs = fixture["expected"]["runs"].as_array().unwrap();
    let expected = runs.iter().find(|run| run["name"] == name).unwrap();
    let dirs = FreshDirs::new();
    let note = dirs.workspace.join("note.txt");
    std::fs::write(&note, "NOTE_BODY\n").unwrap();
    let input = json!({"description": "Say SUB_ALPHA", "prompt": "Say the word SUB_ALPHA.",
        "run_in_background": false});
    let mut queue = vec![tool_use_script(
        "msg_toolu_agent_1",
        "toolu_agent_1",
        "Agent",
        &input.to_string(),
    )];
    if expected["subagentReadsFirst"] == true {
        let read = json!({"file_path": note.to_string_lossy()});
        queue.push(tool_use_script(
            "msg_toolu_child_read",
            "toolu_child_read",
            "Read",
            &read.to_string(),
        ));
    }
    queue.extend([thinking_then_text(), text_script("msg_main_2", "MAIN_SAYS")]);
    let argv = fixture["argv"].as_array().unwrap().iter();
    let added = expected["argvAdded"].as_array().unwrap().iter();
    let argv: Vec<&str> = argv.chain(added).map(|arg| arg.as_str().unwrap()).collect();
    let run = fed(dirs, &argv, "", &[], &queue);
    let records = run.records();
    assert_eq!(
        run.bodies.len() as u64,
        expected["requests"].as_u64().unwrap()
    );

    let recorded = expected["sequence"].as_array().unwrap().iter();
    let recorded: Vec<String> = recorded
        .map(|kind| kind.as_str().unwrap().to_owned())
        .filter(|kind| kind.starts_with("assistant ") || kind.starts_with("user "))
        .collect();
    assert_eq!(conversation(&records), recorded);
    let forwarded: Vec<Value> = records
        .iter()
        .filter(|record| !record["parent_tool_use_id"].is_null())
        .map(shape)
        .collect();
    let expected: Vec<Value> = expected["forwarded"]
        .as_array()
        .unwrap()
        .iter()
        .map(shape)
        .collect();
    assert_eq!(forwarded, expected);
}

/// With the option, a foreground sub-agent's thinking and text blocks are assistant records
/// with parent_tool_use_id, after the record of its prompt
/// (fixtures/print/forward-subagent-text.json, forwarded).
#[test]
fn forward_subagent_text_writes_the_sub_agents_thinking_and_text() {
    forwarded_run("forwarded");
}

/// Without it, only the record of the sub-agent's prompt has parent_tool_use_id (plain).
#[test]
fn without_forward_subagent_text_the_sub_agents_thinking_and_text_are_absent() {
    forwarded_run("plain");
}

/// A sub-agent's call and its result have parent_tool_use_id with the option and without it
/// (forwarded-tool, plain-tool).
#[test]
fn a_sub_agents_call_and_result_are_forwarded_with_and_without_the_option() {
    forwarded_run("forwarded-tool");
    forwarded_run("plain-tool");
}

#[test]
fn permission_decision_foreground_sub_agent_keeps_its_plain_denial() {
    let agent = json!({"description":"Create marker","prompt":"Create marker.",
        "run_in_background":false});
    let input = json!({"command":"mkdir marker","description":"Create a marker directory"});
    let queue = [
        tool_use_script("msg_agent", CALL, "Agent", &agent.to_string()),
        tool_use_script("msg_child", "toolu_child", "Bash", &input.to_string()),
        text(3, "CHILD_SAYS"),
        text(4, "MAIN_SAYS"),
    ];
    let run = launch(&STREAM, &[], &queue);
    let records = run.records();
    let result = records
        .iter()
        .find(|r| r["message"]["content"][0]["tool_use_id"] == "toolu_child")
        .unwrap();
    assert_eq!(result["parent_tool_use_id"], CALL);
    assert_eq!(
        result["tool_result_meta"],
        json!([{"id":"toolu_child","non_execution_kind":"permission-denied"}])
    );
    assert!(!records.iter().any(|r| r["subtype"] == "permission_denied"));
    assert!(!run.dirs.workspace.join("marker").exists());
}
