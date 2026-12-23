//! The Cron tools in print mode, with the packaged binary against the mock Provider (seam AS3):
//! the replay of fixtures/background/cron-print.json (F12 R73). The deferred-tool announcement and
//! the definitions' members, recurring, one-shot and spaced creations, the list empty and with
//! jobs, the refusals, the 51st job, a durable job's file and the disable switch, through the
//! requests, the tool results and the stream records. Tool descriptions and a creation's
//! guidance are Ryuzi's own (ADR 0025, ADR 0079): they are compared by the facts listed beside
//! each comparison; names, members and types, the job ID, the schedule a person reads, the list
//! and the errors follow the recording word for word.

use super::{feed, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::ANNOUNCEMENT;
use ryuzi_engine::application::tools::TOOLS;
use ryuzi_engine::domain::cron;
use serde_json::{json, Value};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

const MODEL: &str = "claude-opus-5-5";
const STREAM: [&str; 3] = ["--output-format", "stream-json", "--verbose"];
const NONE_FOUND: &str = "No matching deferred tools found";

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/cron-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    cases.into_iter().find(|case| case["name"] == name).unwrap()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// One reply holding the tool uses `calls` in order, as the recording scripted fifty creations.
fn calls_script(message: &str, calls: &[Value]) -> String {
    let event = |data: Value| {
        format!(
            "event: {}\ndata: {data}\n\n",
            data["type"].as_str().unwrap()
        )
    };
    let mut text = event(
        json!({"type":"message_start","message":{"id":message,"type":"message",
        "role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}),
    );
    for (index, call) in calls.iter().enumerate() {
        text.push_str(&event(json!({"type":"content_block_start","index":index,
            "content_block":{"type":"tool_use","id":call["id"],"name":call["name"],"input":{}}})));
        text.push_str(&event(json!({"type":"content_block_delta","index":index,
            "delta":{"type":"input_json_delta","partial_json":call["input"].to_string()}})));
        text.push_str(&event(json!({"type":"content_block_stop","index":index})));
    }
    text.push_str(&event(
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use",
        "stop_sequence":null},"usage":{"output_tokens":5}}),
    ));
    text.push_str(&event(json!({"type":"message_stop"})));
    text
}

/// The case's scripted replies as the mock's queue.
fn queue(case: &Value) -> Vec<String> {
    let replies = case["scriptedReplies"].as_array().unwrap();
    let scripts = replies.iter().enumerate();
    scripts
        .map(|(n, reply)| {
            let message = format!("msg_cron_{n}");
            match (reply.get("toolUse"), reply.get("toolUses")) {
                (Some(call), _) => tool_use_script(
                    &message,
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
                ),
                (_, Some(calls)) => calls_script(&message, calls.as_array().unwrap()),
                _ => text_script(&message, reply["text"].as_str().unwrap()),
            }
        })
        .collect()
}

/// One finished run of a recorded case: its stream records, the bodies of the main Model's
/// requests, its folders, and the times it started and ended.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    dirs: FreshDirs,
    started: i64,
    ended: i64,
}

impl Run {
    /// Runs the recorded case `name` with its prompt, stream-json output and the extra
    /// environment `env`.
    fn of(name: &str, env: &[(&str, &str)]) -> Run {
        let case = case(name);
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (n, script) in queue(&case).iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            fs::write(&file, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(file.display().to_string());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &args);
        let mut argv = vec![case["argv"][1].as_str().unwrap().to_owned()];
        argv.insert(0, "-p".into());
        argv.extend(STREAM.iter().map(|arg| arg.to_string()));
        argv.extend(["--model".to_owned(), MODEL.to_owned()]);
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        for (key, value) in env {
            command.env(key, value);
        }
        let started = now();
        let output = feed(&mut command, "");
        let ended = now();
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
        let stdout = String::from_utf8(output.stdout).unwrap();
        let records = stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let requests = mock.finish();
        let bodies = requests
            .iter()
            .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
            .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
            .collect();
        Run {
            records,
            bodies,
            dirs,
            started,
            ended,
        }
    }

    /// The user records that answer a call, in order.
    fn answers(&self) -> Vec<&Value> {
        let records = self.records.iter();
        records
            .filter(|record| record["type"] == "user" && record.get("tool_use_result").is_some())
            .collect()
    }

    /// The IDs of the jobs the run made, in order.
    fn ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        for answer in self.answers() {
            let result = &answer["tool_use_result"];
            if let (Some(id), Some(_)) = (result["id"].as_str(), result.get("humanSchedule")) {
                ids.push(id.to_owned());
            }
        }
        ids
    }

    /// The tool results of request `n`'s newest user message that holds any, counted from 1.
    fn results(&self, n: usize) -> Vec<Value> {
        let messages = self.bodies[n - 1]["messages"].as_array().unwrap();
        let mut newest = messages.iter().rev().map(|message| {
            let blocks = message["content"].as_array().cloned().unwrap_or_default();
            blocks
                .into_iter()
                .filter(|block| block["type"] == "tool_result")
                .collect::<Vec<_>>()
        });
        newest.find(|blocks| !blocks.is_empty()).unwrap_or_default()
    }

    /// The text of request `n`'s environment message.
    fn environment(&self, n: usize) -> String {
        let message = &self.bodies[n - 1]["messages"][1];
        assert_eq!(message["role"], "system");
        let content = &message["content"];
        content
            .as_str()
            .unwrap_or_else(|| content[0]["text"].as_str().unwrap())
            .to_owned()
    }

    fn workspace_file(&self) -> std::path::PathBuf {
        self.dirs
            .workspace
            .join(".ryuzi")
            .join("scheduled_tasks.json")
    }
}

/// `text` with the job IDs `ids` written {id1}, {id2}, ... and each run time {nextRun}, as the
/// recording masks them.
fn masked(text: &str, ids: &[String]) -> String {
    let mut text = text.to_owned();
    for (n, id) in ids.iter().enumerate() {
        text = text.replace(id, &format!("{{id{}}}", n + 1));
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    loop {
        let next = [("Next run: ", "."), (", next run ", ": ")]
            .into_iter()
            .filter_map(|(lead, end)| rest.find(lead).map(|at| (at, lead, end)))
            .min_by_key(|(at, ..)| *at);
        let Some((at, lead, end)) = next else {
            out.push_str(rest);
            return out;
        };
        let after = &rest[at + lead.len()..];
        // A run time ends with am or pm before its end mark: 'Dec 22 5:24am'.
        let close = ["am", "pm"]
            .into_iter()
            .filter_map(|half| after.find(&format!("{half}{end}")).map(|at| at + 2))
            .min()
            .unwrap();
        out.push_str(&rest[..at + lead.len()]);
        out.push_str("{nextRun}");
        rest = &after[close..];
    }
}

/// A record's value with its IDs and run times masked as the recording masks them.
fn masked_value(value: &Value, ids: &[String]) -> Value {
    let mut value: Value = serde_json::from_str(&masked(&value.to_string(), ids)).unwrap();
    fn walk(value: &mut Value) {
        match value {
            Value::Object(members) => {
                for (key, member) in members.iter_mut() {
                    match key.as_str() {
                        "nextFireAt" => *member = json!("{nextFireAt}"),
                        _ => walk(member),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut value);
    value
}

/// The recorded case's tool results of request `n`, counted from 1.
fn recorded_results(case: &Value, n: usize) -> Value {
    case["observed"]["requests"][n - 1]["newToolResults"].clone()
}

/// The schema of a definition without its descriptions: members, types and what is required.
fn members(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if let Some(properties) = schema["properties"].as_object_mut() {
        for property in properties.values_mut() {
            property.as_object_mut().unwrap().remove("description");
        }
    }
    schema
}

/// Asserts that `text` carries each fact of `facts`, each found by one of its spellings.
fn carries(text: &str, facts: &[(&str, &[&str])]) {
    for (fact, spellings) in facts {
        assert!(
            spellings.iter().any(|spelling| text.contains(spelling)),
            "{fact}: {text}"
        );
    }
}

/// cron-print.json, main, request 1: the three tools stand once each in the environment's
/// deferred-tool list, before EnterWorktree and Monitor; with the recording's list restricted to
/// the tools Ryuzi offers, it is Ryuzi's. Request 2, after select:: the three definitions are
/// loaded with the recorded members and types, and the ToolSearch result gives them in the
/// order asked.
#[test]
fn the_cron_tools_are_announced_and_loaded() {
    let recorded = case("main");
    let run = Run::of("main", &[]);
    let announced = recorded["observed"]["announcements"][0].as_str().unwrap();
    let (head, names) = announced.split_once(":\n").unwrap();
    let restricted = names
        .lines()
        .filter(|name| TOOLS.iter().any(|tool| tool.name == *name))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(format!("{head}:\n{restricted}"), ANNOUNCEMENT);
    for n in [1, 2] {
        let environment = run.environment(n);
        assert_eq!(environment.matches(ANNOUNCEMENT).count(), 1, "request {n}");
        assert_eq!(environment.matches("available via ToolSearch").count(), 1);
    }
    let names = |body: &Value| {
        let tools = body["tools"].as_array().unwrap().iter();
        tools
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let first = names(&run.bodies[0]);
    assert!(
        !first.iter().any(|name| name.starts_with("Cron")),
        "{first:?}"
    );
    let second = run.bodies[1]["tools"].as_array().unwrap();
    for name in ["CronCreate", "CronDelete", "CronList"] {
        let tool = second.iter().find(|tool| tool["name"] == name).unwrap();
        let expected = &recorded["observed"]["definitions"][name]["input_schema"];
        assert_eq!(members(&tool["input_schema"]), members(expected), "{name}");
        // The descriptions are Ryuzi's own; their facts:
        let description = tool["description"].as_str().unwrap();
        match name {
            // scheduling: a five-field expression in local time, recurring or once; lifetime:
            // 30 days; persistence: session alone or the file; list and cancellation: the ID
            // CronDelete takes; jobs run only while idle; Monitor for live output.
            "CronCreate" => carries(
                description,
                &[
                    ("five fields", &["five-field", "5-field"]),
                    ("local time", &["local time"]),
                    ("recurring by default", &["Recurring is the default"]),
                    ("one run", &["recurring false"]),
                    ("expiry", &["30 days"]),
                    ("idle only", &["idle"]),
                    ("durable file", &[".ryuzi/scheduled_tasks.json"]),
                    ("cancellation", &["CronDelete"]),
                    ("live output", &["Monitor"]),
                ],
            ),
            "CronDelete" => carries(
                description,
                &[
                    ("by ID", &["ID"]),
                    ("the creating tool", &["CronCreate"]),
                    (
                        "the session and the file",
                        &["session", ".ryuzi/scheduled_tasks.json"],
                    ),
                ],
            ),
            _ => carries(
                description,
                &[
                    ("the creating tool", &["CronCreate"]),
                    ("both stores", &[".ryuzi/scheduled_tasks.json"]),
                    ("session jobs", &["session"]),
                ],
            ),
        }
    }
    let found = &run.results(2)[0];
    assert_eq!(found["tool_use_id"], "toolu_c_select");
    let lines = found["content"]
        .as_str()
        .unwrap()
        .lines()
        .collect::<Vec<_>>();
    let loaded = lines[1..lines.len() - 1].iter().map(|line| {
        let definition: Value = serde_json::from_str(
            line.strip_prefix("<function>")
                .and_then(|line| line.strip_suffix("</function>"))
                .unwrap(),
        )
        .unwrap();
        definition["name"].as_str().unwrap().to_owned()
    });
    assert_eq!(
        loaded.collect::<Vec<_>>(),
        ["CronCreate", "CronDelete", "CronList"]
    );
}

/// cron-print.json, main: the list empty, two recurring jobs (recurring left out and true) of
/// the same prompt with two IDs, a one-shot job, a job whose fields are set apart by extra
/// spaces, the invalid field count, a date with no match within a year, the list of the four
/// jobs and an unknown ID; each answered without a question; no file is written.
#[test]
fn jobs_are_made_listed_and_refused_as_recorded() {
    let recorded = case("main");
    let run = Run::of("main", &[]);
    let ids = run.ids();
    assert_eq!(ids.len(), 4, "{ids:?}");
    for id in &ids {
        assert!(
            id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            "{id}"
        );
    }
    // The same prompt twice gets two IDs.
    assert_ne!(ids[0], ids[1]);
    assert_eq!(run.bodies.len(), 11);
    for n in [3, 8, 9, 10, 11] {
        let results = run.results(n);
        let shown = results
            .iter()
            .map(|result| {
                let mut result = result.clone();
                let object = result.as_object_mut().unwrap();
                object.remove("cache_control");
                assert_eq!(object.remove("type"), Some(json!("tool_result")));
                if !object.contains_key("is_error") {
                    object.insert("is_error".into(), json!("no is_error member"));
                }
                result["content"] = json!(masked(result["content"].as_str().unwrap(), &ids));
                result
            })
            .collect::<Vec<_>>();
        assert_eq!(json!(shown), recorded_results(&recorded, n), "request {n}");
    }
    // A creation's result: its first sentences as recorded, then Ryuzi's guidance by fact.
    for (n, one_shot) in [(4, false), (5, false), (6, true), (7, false)] {
        let result = &run.results(n)[0];
        assert!(result.get("is_error").is_none());
        let text = masked(result["content"].as_str().unwrap(), &ids);
        let expected = recorded_results(&recorded, n)[0]["content"].clone();
        let expected = expected.as_str().unwrap();
        let lead = &expected[..expected.find("{nextRun}.").unwrap() + "{nextRun}.".len()];
        assert!(text.starts_with(lead), "{text}");
        let scope: (&str, &[&str]) = ("session only", &["Session-only"]);
        let disk: (&str, &[&str]) = ("nothing on disk", &["nothing is written to disk"]);
        let exit: (&str, &[&str]) = ("ends at exit", &["ends when Ryuzi exits"]);
        match one_shot {
            true => carries(
                &text,
                &[
                    scope,
                    disk,
                    exit,
                    ("runs once", &["runs once"]),
                    ("removes itself", &["removes itself"]),
                ],
            ),
            false => carries(
                &text,
                &[
                    scope,
                    disk,
                    exit,
                    ("expiry", &["30 days"]),
                    ("cancellation", &["CronDelete cancels it"]),
                ],
            ),
        }
    }
    // The stream's records: each result's object and meta as recorded.
    let answers = run
        .answers()
        .into_iter()
        .filter(|answer| answer["message"]["content"][0]["tool_use_id"] != "toolu_c_select")
        .collect::<Vec<_>>();
    let expected = recorded["observed"]["userRecords"].as_array().unwrap();
    let expected = expected
        .iter()
        .filter(|record| record["tool_use_id"] != "toolu_c_select")
        .collect::<Vec<_>>();
    assert_eq!(answers.len(), expected.len());
    for (answer, expected) in answers.iter().zip(expected) {
        let id = &answer["message"]["content"][0]["tool_use_id"];
        assert_eq!(id, &expected["tool_use_id"]);
        assert_eq!(
            masked_value(&answer["tool_use_result"], &ids),
            expected["tool_use_result"],
            "{id}"
        );
        let meta = answer
            .get("tool_result_meta")
            .cloned()
            .unwrap_or_else(|| json!("no tool_result_meta member"));
        assert_eq!(meta, expected["tool_result_meta"], "{id}");
    }
    // The next runs: an */5 job 285 s after it was made, each shown to the minute.
    let first = &run.answers()[2]["tool_use_result"];
    let at = first["nextFireAt"].as_f64().unwrap();
    assert!(
        (run.started + 285_000) as f64 <= at && at <= (run.ended + 285_000) as f64,
        "{at}"
    );
    let shown = cron::shown(
        at,
        &ryuzi_engine::adapters::output::process::local_offset_ms,
    );
    let text = run.results(4)[0]["content"].as_str().unwrap().to_owned();
    assert!(text.contains(&format!("Next run: {shown}.")), "{text}");
    let result = run.records.last().unwrap();
    assert_eq!(result["type"], "result");
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["result"], recorded["observed"]["result"]["result"]);
    assert!(!run.workspace_file().exists());
}

/// cron-print.json, fifty-one: fifty jobs from one reply, the 51st refused in the recorded words,
/// and the list of the fifty.
#[test]
fn a_51st_job_is_refused() {
    let recorded = case("fifty-one");
    let run = Run::of("fifty-one", &[]);
    let made = run.results(3);
    assert_eq!(made.len(), 50);
    assert!(made.iter().all(|result| result.get("is_error").is_none()));
    let refused = &run.results(4)[0];
    let expected = &recorded_results(&recorded, 4)[0];
    assert_eq!(refused["content"], expected["content"]);
    assert_eq!(refused["is_error"], json!(true));
    let list = run.results(5)[0]["content"].as_str().unwrap().to_owned();
    assert_eq!(list.lines().count(), 50);
    let ids = run.ids();
    assert_eq!(ids.len(), 50);
    let first = masked(list.lines().next().unwrap(), &ids);
    assert_eq!(
        first,
        "{id1} \u{2014} Every 5 minutes (recurring) [session-only], next run {nextRun}: Job 1."
    );
}

/// cron-print.json, durable: durable true saves the job in the workspace's
/// .ryuzi/scheduled_tasks.json (the recording's .claude, ADR 0005) with the recorded members, and
/// the result says so; a job with durable false is not saved, and the list gives the saved jobs
/// first.
#[test]
fn a_durable_job_is_saved_in_the_workspace() {
    let recorded = case("durable");
    let run = Run::of("durable", &[]);
    let ids = run.ids();
    let saved = fs::read(run.workspace_file()).unwrap();
    let text = String::from_utf8(saved).unwrap();
    assert!(text.ends_with("}\n") && !text.contains('\r'));
    assert!(
        text.starts_with("{\n  \"tasks\": [\n    {\n      \"id\": "),
        "{text}"
    );
    let file: Value = serde_json::from_str(&text).unwrap();
    let files = recorded["observed"]["workspaceFiles"].as_object().unwrap();
    let expected = &files.values().next().unwrap()["json"];
    let tasks = file["tasks"].as_array().unwrap();
    let expected = expected["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), expected.len());
    let session = run.records[0]["session_id"].as_str().unwrap();
    for (task, expected) in tasks.iter().zip(expected) {
        let keys = |task: &Value| {
            task.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(task), keys(expected));
        for key in [
            "cron",
            "prompt",
            "recurring",
            "createdUnderSignIn",
            "maxAgeMs",
        ] {
            assert_eq!(task.get(key), expected.get(key), "{key}");
        }
        assert_eq!(masked_value(&task["id"], &ids), expected["id"]);
        let made = task["createdAt"].as_i64().unwrap();
        assert!(run.started <= made && made <= run.ended);
        assert_eq!(task["createdBySessionId"], session);
        assert!(task["createdByPid"].as_u64().is_some());
        let started = task["createdByProcStart"].as_str().unwrap();
        assert!(!started.is_empty() && started.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(
            task["createdInProject"],
            run.dirs.workspace.display().to_string()
        );
    }
    // The results: saved ones name the file, the session one does not.
    for (n, saved) in [(3, true), (4, true), (5, false)] {
        let text = run.results(n)[0]["content"].as_str().unwrap().to_owned();
        assert_eq!(
            text.contains(".ryuzi/scheduled_tasks.json"),
            saved,
            "{text}"
        );
        assert_eq!(text.contains("Session-only"), !saved, "{text}");
    }
    let list = masked(run.results(6)[0]["content"].as_str().unwrap(), &ids);
    assert_eq!(json!(list), recorded_results(&recorded, 6)[0]["content"]);
    let answers = run.answers();
    for (answer, expected) in answers
        .iter()
        .zip(recorded["observed"]["userRecords"].as_array().unwrap())
        .skip(1)
    {
        assert_eq!(
            masked_value(&answer["tool_use_result"], &ids),
            expected["tool_use_result"]
        );
    }
}

/// cron-print.json, disabled: with RYUZI_DISABLE_CRON (the recording's
/// CLAUDE_CODE_DISABLE_CRON, ADR 0004) the environment announces none of the three, and neither
/// select: nor the query cron finds them.
#[test]
fn the_switch_turns_the_cron_tools_off() {
    let recorded = case("disabled");
    let run = Run::of("disabled", &[("RYUZI_DISABLE_CRON", "1")]);
    let without = ANNOUNCEMENT.replace("CronCreate\nCronDelete\nCronList\n", "");
    let environment = run.environment(1);
    assert_eq!(environment.matches(&without).count(), 1);
    assert!(!environment.contains("Cron"));
    for n in [2, 3] {
        let result = &run.results(n)[0];
        assert_eq!(result["content"], NONE_FOUND);
        assert_eq!(
            result["content"],
            recorded_results(&recorded, n)[0]["content"]
        );
        let tools = run.bodies[n - 1]["tools"].as_array().unwrap();
        assert!(!tools
            .iter()
            .any(|tool| tool["name"].as_str().unwrap().starts_with("Cron")));
    }
    let init = &run.records[0];
    let listed = init["tools"].as_array().unwrap();
    assert!(!listed
        .iter()
        .any(|tool| tool.as_str().unwrap().starts_with("Cron")));
}
