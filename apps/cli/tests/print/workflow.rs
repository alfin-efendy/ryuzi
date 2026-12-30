//! The Workflow tool with an inline script in print mode, with the packaged binary against the
//! mock Provider: the replay of fixtures/background/workflow-inline-print.json. The offer and its
//! schema (AC1), the launch as a background Task and the Turn its end starts (AC2), the refusals
//! of the permission rules (AC3) and those of the checks before any launch (AC4). Prose the Model
//! is sent is Ryuzi's own (ADR 0025 as amended by ADR 0079): it is compared by the facts it
//! carries, listed beside each test; names, types, short functional texts and the error marks
//! follow the recording.

use super::mock_session::{bodies, provider, workspace};
use super::{feed, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::OFFERED;
use serde_json::{json, Value};
use std::process::Output;

/// The stream records Ryuzi does not write yet: the task records of F01's shapes (named in R66's
/// gap).
const TASK_RECORDS: [&str; 5] = [
    "system/background_tasks_changed",
    "system/task_started",
    "system/task_updated",
    "system/task_notification",
    "system/task_progress",
];

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-inline-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// One finished run: its output and the bodies of the requests it sent.
struct Run {
    output: Output,
    bodies: Vec<Value>,
}

impl Run {
    fn records(&self) -> Vec<Value> {
        assert_eq!(String::from_utf8_lossy(&self.output.stderr), "");
        assert_eq!(self.output.status.code(), Some(0));
        let stdout = std::str::from_utf8(&self.output.stdout).unwrap();
        stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The last tool result request `index` carries.
    fn tool_result(&self, index: usize) -> &Value {
        let messages = self.bodies[index]["messages"].as_array().unwrap();
        let blocks = messages.iter().filter_map(|m| m["content"].as_array());
        let mut results = blocks.flatten().filter(|b| b["type"] == "tool_result");
        results.next_back().expect("a tool result")
    }

    /// The text of the last user message of request `index`.
    fn last_prompt(&self, index: usize) -> &str {
        let messages = self.bodies[index]["messages"].as_array().unwrap();
        let last = messages.last().unwrap();
        assert_eq!(last["role"], "user");
        let blocks = last["content"].as_array().unwrap();
        blocks.last().unwrap()["text"].as_str().unwrap()
    }
}

/// The recorded case `name` run by Ryuzi: its argv, its local permission rules and its queue
/// (the Workflow call, the reply after it and, when the case has one, the notification's).
fn replay(name: &str) -> Run {
    run_case(case(name))
}

fn run_case(case: Value) -> Run {
    run_with(case, &[], "")
}

/// `case` run by Ryuzi with the variables `envs` set and `stdin` fed.
fn run_with(case: Value, envs: &[(&str, &str)], stdin: &str) -> Run {
    let call = &case["queuedToolUse"];
    let mut queue = vec![tool_use_script(
        "msg_wf43",
        call["id"].as_str().unwrap(),
        "Workflow",
        &call["input"].to_string(),
    )];
    for (n, text) in case["queuedTexts"].as_array().unwrap().iter().enumerate() {
        queue.push(text_script(
            &format!("msg_wf43_{n}"),
            text.as_str().unwrap(),
        ));
    }
    run_queued(case, queue, envs, stdin)
}

/// `case` run by Ryuzi against the mock replies `queue`.
fn run_queue(case: Value, queue: Vec<String>) -> Run {
    run_queued(case, queue, &[], "")
}

fn run_queued(case: Value, queue: Vec<String>, envs: &[(&str, &str)], stdin: &str) -> Run {
    let permissions = match &case["localSettings"] {
        Value::Null => json!({}),
        settings => settings["permissions"].clone(),
    };
    let dirs = workspace(permissions);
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
        .envs(dirs.git_guard())
        .envs(envs.iter().copied());
    let output = feed(&mut command, stdin);
    Run {
        output,
        bodies: bodies(mock),
    }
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

/// The recorded stdout sequence without the task records Ryuzi does not write yet.
fn sequence(case: &Value) -> Vec<String> {
    let recorded = case["expect"]["stdoutSequence"].as_array().unwrap();
    let kinds = recorded.iter().map(|kind| kind.as_str().unwrap());
    kinds
        .filter(|kind| !TASK_RECORDS.contains(kind))
        .map(str::to_owned)
        .collect()
}

/// The result records' members the recording compares.
fn results(records: &[Value]) -> Vec<Value> {
    let results = records.iter().filter(|record| record["type"] == "result");
    results
        .map(|result| {
            let mut kept = json!({});
            for member in [
                "subtype",
                "is_error",
                "result",
                "num_turns",
                "stop_reason",
                "terminal_reason",
                "permission_denials",
                "result_index",
            ] {
                kept[member] = result[member].clone();
            }
            if let Some(origin) = result.get("origin") {
                let mut origin = origin.clone();
                origin["runId"] = json!("{recordRunId}");
                kept["origin"] = origin;
            }
            kept
        })
        .collect()
}

/// The recorded result records, with the members [`results`] keeps.
fn recorded_results(case: &Value) -> Vec<Value> {
    let recorded = case["expect"]["resultRecords"].as_array().unwrap();
    recorded
        .iter()
        .map(|result| {
            let mut kept = result.clone();
            kept.as_object_mut().unwrap().remove("origin");
            if let Some(origin) = result.get("origin") {
                kept["origin"] = origin.clone();
            }
            kept
        })
        .collect()
}

/// The text between `<name>` and `</name>` in `text`.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{name}>"))?;
    rest.split_once(&format!("</{name}>"))
        .map(|(inner, _)| inner)
}

/// A Task ID of the recorded form: w and eight characters of a-z and 0-9.
fn task_id_form(id: &str) -> bool {
    id.len() == 9
        && id.starts_with('w')
        && id[1..]
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// A run ID of the recorded form: wf_, eight hexadecimal digits, '-' and three more.
fn run_id_form(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("wf_") else {
        return false;
    };
    let hex = |part: &str, n: usize| {
        part.len() == n
            && part
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    matches!(rest.split_once('-'), Some((head, tail)) if hex(head, 8) && hex(tail, 3))
}

// AC1: the offer.

/// Print mode offers Workflow eagerly, between ToolSearch and Write, with the recorded input
/// schema: its seven optional members in the recorded order, their types and limits, `args`
/// untyped, and no other member. The descriptions are Ryuzi's own; the tool's carries the facts
/// the recorded one does: it runs a script in the background, answers at once with a Task ID
/// and notifies when the run ends; a script begins with a literal `meta` with a name and a
/// description, in plain JavaScript, sent inline; `name` runs a saved workflow; `args` reaches
/// the script as its global, as given; `scriptPath` names a saved script file to run again; a
/// run resumes from its run ID; it is for a user who asked for a workflow.
#[test]
fn workflow_is_offered_between_toolsearch_and_write_with_the_recorded_schema() {
    let case = case("wf-quick");
    let run = replay("wf-quick");
    let tools = run.bodies[0]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, OFFERED);
    let recorded = &case["expect"]["workflowDefinition"]["input_schema"];
    let workflow = tools.iter().find(|t| t["name"] == "Workflow").unwrap();
    let schema = &workflow["input_schema"];
    let without_descriptions = |schema: &Value| {
        let mut schema = schema.clone();
        for property in schema["properties"].as_object_mut().unwrap().values_mut() {
            property.as_object_mut().unwrap().remove("description");
        }
        schema.to_string()
    };
    assert_eq!(without_descriptions(schema), without_descriptions(recorded));
    let order = |schema: &Value| -> Vec<String> {
        let properties = schema["properties"].as_object().unwrap();
        properties.keys().cloned().collect()
    };
    assert_eq!(order(schema), order(recorded));
    for (name, property) in schema["properties"].as_object().unwrap() {
        let text = property["description"].as_str().unwrap();
        assert_ne!(text, recorded["properties"][name]["description"]);
    }
    let description = workflow["description"].as_str().unwrap();
    for fact in [
        "background",
        "task ID",
        "notification",
        "export const meta",
        "name",
        "description",
        "plain JavaScript",
        "`script`",
        "`name`",
        "`args`",
        "`scriptPath`",
        "`resumeFromRunId`",
        "asked",
    ] {
        assert!(description.contains(fact), "{fact:?} in {description}");
    }
}

// AC2: the launch and its end.

/// The facts of a launch's call result and of its notification Turn, against the recorded case
/// `name`: the result answers at once with the Task ID, the summary and the transcript folder,
/// not as an error; the stream's tool_use_result holds the recorded members, a Task ID and a run
/// ID of the recorded forms and the Session's `subagents/workflows/<runId>` folder; the end is the
/// prompt of a Turn of its own, the third request, whose <task-notification> names the task, the
/// call, its output file in the Session's tasks folder, its status and its summary as recorded;
/// the first Turn's result is held until the notification Turn's, which names its origin.
/// Returns the notification's text.
fn launched(name: &str) -> String {
    let case = case(name);
    let run = replay(name);
    assert_eq!(
        run.bodies.len(),
        3,
        "the call, the reply after it, the notification"
    );
    let records = run.records();
    assert_eq!(kinds(&records), sequence(&case));
    let user = records.iter().find(|r| r["type"] == "user").unwrap();
    let used = &user["tool_use_result"];
    let recorded = &case["expect"]["toolUseResults"][0]["tool_use_result"];
    let members: Vec<&String> = used.as_object().unwrap().keys().collect();
    let expected: Vec<&String> = recorded.as_object().unwrap().keys().collect();
    assert_eq!(members, expected);
    for member in ["status", "taskType", "workflowName", "summary"] {
        assert_eq!(used[member], recorded[member], "{member}");
    }
    let task = used["taskId"].as_str().unwrap();
    let run_id = used["runId"].as_str().unwrap();
    assert!(task_id_form(task), "{task}");
    assert!(run_id_form(run_id), "{run_id}");
    let session = records[0]["session_id"].as_str().unwrap();
    let folder = used["transcriptDir"].as_str().unwrap();
    assert!(
        std::path::Path::new(folder).ends_with(
            std::path::Path::new(session)
                .join("subagents/workflows")
                .join(run_id)
        ),
        "{folder}"
    );
    // The recorded result ends by naming /workflows, which print mode has not (ticket 99).
    let result = run.tool_result(1);
    let result = result["content"].as_str().unwrap();
    let ends = "A notification arrives when the run has ended.";
    assert!(result.ends_with(ends), "{result}");
    assert!(
        !result
            .replace(folder, "")
            .replace(used["scriptPath"].as_str().unwrap(), "")
            .contains("/workflows"),
        "{result}"
    );
    // The script is saved under the slug of the workflow's name and the run's ID (ticket 46).
    let script = used["scriptPath"].as_str().unwrap();
    let saved = recorded["scriptPath"].as_str().unwrap();
    let file = saved
        .rsplit('\\')
        .next()
        .unwrap()
        .replace("{runId}", run_id);
    assert!(
        std::path::Path::new(script).ends_with(
            std::path::Path::new(session)
                .join("workflows/scripts")
                .join(&file)
        ),
        "{script}"
    );
    let result = run.tool_result(1);
    assert_eq!(result["tool_use_id"], "toolu_wf43");
    assert_eq!(result["is_error"], false);
    let text = result["content"].as_str().unwrap();
    for fact in [task, used["summary"].as_str().unwrap(), folder, script] {
        assert!(text.contains(fact), "{fact:?} in {text}");
    }
    let note = run.last_prompt(2);
    let recorded_note = &case["expect"]["requests"][2]["notification"]["taskNotification"];
    assert!(note.starts_with("<system-reminder>\n"), "{note}");
    assert!(
        note.ends_with("</task-notification>\n</system-reminder>"),
        "{note}"
    );
    assert_eq!(tag(note, "task-id"), Some(task));
    assert_eq!(tag(note, "tool-use-id"), Some("toolu_wf43"));
    let file = tag(note, "output-file").unwrap();
    assert!(
        std::path::Path::new(file).ends_with(
            std::path::Path::new(session)
                .join("tasks")
                .join(format!("{task}.output"))
        ),
        "{file}"
    );
    assert_eq!(tag(note, "status"), recorded_note["status"].as_str());
    let usage = tag(note, "usage").unwrap();
    let recorded_usage = recorded_note["usage"].as_str().unwrap();
    let (fixed, _) = recorded_usage.split_once("<duration_ms>").unwrap();
    assert!(usage.starts_with(fixed), "{usage}");
    assert!(usage.ends_with("</duration_ms>"), "{usage}");
    assert_eq!(results(&records), recorded_results(&case));
    note.to_owned()
}

/// Returning nested args after a timer: the notification holds the run's value as JSON, as
/// recorded, after the run's summary.
#[test]
fn an_inline_script_runs_in_the_background_and_its_end_is_a_turn_of_its_own() {
    let note = launched("wf-args");
    let recorded = &case("wf-args")["expect"]["requests"][2]["notification"]["taskNotification"];
    assert_eq!(tag(&note, "summary"), recorded["summary"].as_str());
    assert_eq!(tag(&note, "result"), recorded["result"].as_str());
}

/// Logging, a phase, a console line and the budget: the run completes with its string value as
/// JSON, as recorded.
#[test]
fn a_run_that_logs_and_reads_the_budget_completes_with_its_value() {
    let note = launched("wf-log");
    let recorded = &case("wf-log")["expect"]["requests"][2]["notification"]["taskNotification"];
    assert_eq!(tag(&note, "summary"), recorded["summary"].as_str());
    assert_eq!(tag(&note, "result"), recorded["result"].as_str());
}

/// A script that throws after a timer: the task fails, its summary names the run and what it
/// threw, escaped, as recorded up to the engine's own stack lines (ADR 0088), with no result;
/// the recovery names the transcript folder.
#[test]
fn a_script_that_throws_fails_its_task() {
    let note = launched("wf-throw");
    let recorded = &case("wf-throw")["expect"]["requests"][2]["notification"]["taskNotification"];
    let summary = tag(&note, "summary").unwrap();
    let recorded_summary = recorded["summary"].as_str().unwrap();
    let (first, _) = recorded_summary.split_once('\n').unwrap();
    assert!(summary.starts_with(first), "{summary}");
    assert!(summary.contains("workflow.js"), "{summary}");
    assert_eq!(tag(&note, "result"), None);
    let recovery = tag(&note, "recovery").unwrap();
    assert!(
        recovery
            .replace('\\', "/")
            .contains("/subagents/workflows/wf_"),
        "{recovery}"
    );
}

/// A script that returns at once, with the legacy title and description inputs beside it: they
/// are ignored, and the run's summary is its meta's description.
#[test]
fn the_legacy_title_and_description_inputs_are_ignored() {
    let note = launched("v-legacy");
    let recorded = &case("v-legacy")["expect"]["requests"][2]["notification"]["taskNotification"];
    assert_eq!(tag(&note, "summary"), recorded["summary"].as_str());
    assert_eq!(tag(&note, "result"), recorded["result"].as_str());
}

// AC3: the permission rules.

/// The case `name` refused before any run: two requests, the recorded result text and error
/// mark, the recorded denials, and no Task: nothing in the stream says one started.
fn refused(name: &str) -> Run {
    let case = case(name);
    let run = replay(name);
    assert_eq!(run.bodies.len(), 2, "no notification Turn");
    let recorded = &case["expect"]["requests"][1]["toolResult"];
    let result = run.tool_result(1);
    assert_eq!(result["is_error"], recorded["is_error"]);
    let records = run.records();
    assert_eq!(kinds(&records), sequence(&case));
    assert_eq!(results(&records), recorded_results(&case));
    let user = records.iter().find(|r| r["type"] == "user").unwrap();
    assert!(user["tool_use_result"].get("taskId").is_none());
    run
}

/// With no rule, an ask rule or an allow rule for a named workflow only, nobody can be asked in
/// print mode: the recorded refusal, a denial listed and no run.
#[test]
fn without_an_allow_rule_for_the_whole_tool_an_inline_script_is_refused() {
    for name in ["p-none", "p-ask", "p-named-allow"] {
        let run = refused(name);
        let recorded = &case(name)["expect"]["requests"][1]["toolResult"];
        assert_eq!(run.tool_result(1)["content"], recorded["content"], "{name}");
    }
}

/// A deny rule for the whole tool takes Workflow out of the tools offered: a call is refused as
/// recorded, and no denial is listed.
#[test]
fn a_deny_rule_takes_workflow_away() {
    let run = refused("p-deny");
    let recorded = &case("p-deny")["expect"]["requests"][1]["toolResult"];
    assert_eq!(run.tool_result(1)["content"], recorded["content"]);
    let tools = run.bodies[0]["tools"].as_array().unwrap();
    assert!(tools.iter().all(|tool| tool["name"] != "Workflow"));
}

/// Source-only modes (chunk-8d7sd4x9.js checkPermissions and chunk-apeq4vjx.js RVt).
/// An ordinary inline review is bypassed or refused according to the mode.
#[test]
fn the_mode_decides_an_inline_review_without_a_rule() {
    for (mode, launched) in [("bypassPermissions", true), ("dontAsk", false)] {
        let mut input = case("wf-quick");
        input["localSettings"] = Value::Null;
        input["argv"]
            .as_array_mut()
            .unwrap()
            .extend([json!("--permission-mode"), json!(mode)]);
        let run = run_case(input);
        assert_eq!(run.bodies.len(), if launched { 3 } else { 2 }, "{mode}");
        let records = run.records();
        let result = run.tool_result(1);
        assert_eq!(result["is_error"], !launched);
        if launched {
            assert_eq!(tag(run.last_prompt(2), "result"), Some("7"));
        } else {
            // The mode's first sentence, as in authorization/dont-ask-and-bypass-print.json.
            assert!(result["content"].as_str().unwrap().starts_with(
                "Permission to use Workflow has been denied because Ryuzi is running in don't ask mode. "
            ));
            assert!(!records
                .iter()
                .any(|r| r["tool_use_result"].get("taskId").is_some()));
        }
    }
}

/// No workflow has the child's name, so the script catches workflow()'s Error and chooses its own
/// result. An agent() call runs its agent (ticket 44): the requests are the launch, its reply, the
/// agent's and the notification's.
#[test]
fn an_unavailable_child_workflow_fails_and_the_script_can_recover() {
    let mut input = case("wf-quick");
    input["queuedToolUse"]["input"]["script"] = json!(
        "export const meta = {name:'catch', description:'Catch errors'};\n\
         let caught = 0;\n\
         const answer = await agent('x');\n\
         try { await workflow('y'); } catch (e) { if (e instanceof Error) caught++; }\n\
         return [answer, caught];"
    );
    // The agent's request does not offer Workflow, the main conversation's do.
    let only_main = r#"@match "name":"Workflow""#;
    let queue = vec![
        format!(
            "{only_main}\n\n{}",
            tool_use_script(
                "msg_wf43",
                "toolu_wf43",
                "Workflow",
                &input["queuedToolUse"]["input"].to_string()
            )
        ),
        format!(
            "{only_main}\n\n{}",
            text_script("msg_wf43_0", "AFTER-FORTY-THREE")
        ),
        format!(
            "@unless \"name\":\"Workflow\"\n\n{}",
            text_script("msg_wf43_agent", "AGENT-X")
        ),
        format!(
            "{only_main}\n\n{}",
            text_script("msg_wf43_1", "NOTIFIED-FORTY-THREE")
        ),
    ];
    let mut run = run_queue(input, queue);
    assert_eq!(run.bodies.len(), 4);
    // The agent's request may come before the main conversation's second one: keep the main
    // conversation's, in order.
    let offers = |body: &Value| body["tools"].to_string().contains(r#""name":"Workflow""#);
    run.bodies.retain(offers);
    assert_eq!(run.bodies.len(), 3);
    assert_eq!(run.tool_result(1)["is_error"], false);
    let notice = run.last_prompt(2);
    assert_eq!(tag(notice, "status"), Some("completed"));
    assert_eq!(tag(notice, "result"), Some(r#"["AGENT-X",1]"#));
    assert_eq!(results(&run.records()).len(), 2);
}

// AC4: the checks before any launch.

/// The schema's refusals: the recorded InputValidationError, word for word.
#[test]
fn the_schema_refuses_a_call_without_a_script_and_a_script_with_a_control() {
    for name in ["v-none", "v-control"] {
        let run = refused(name);
        let recorded = &case(name)["expect"]["requests"][1]["toolResult"];
        assert_eq!(run.tool_result(1)["content"], recorded["content"], "{name}");
    }
}

/// The validation stage's refusals: the error mark and the short functional prefix as recorded,
/// then the rule and its place by their facts in Ryuzi's words (the recorded line, counted from
/// 1 here; a fact the text names).
#[test]
fn validation_refuses_meta_syntax_and_clock_reads_before_any_launch() {
    for (name, prefix, facts) in [
        ("v-meta-name", "Invalid workflow script: ", &["name"][..]),
        (
            "v-with",
            "Invalid workflow script: ",
            &["line 2", "with"][..],
        ),
        (
            "v-syntax",
            "Invalid workflow script: ",
            &["line 2", "column 8"][..],
        ),
        (
            "v-random",
            "Workflow scripts must be deterministic: ",
            &["Math.random()"][..],
        ),
        (
            "v-clock",
            "Workflow scripts must be deterministic: ",
            &["Date.now()"][..],
        ),
        (
            "v-date0",
            "Workflow scripts must be deterministic: ",
            &["new Date()"][..],
        ),
    ] {
        let run = refused(name);
        let recorded = case(name)["expect"]["requests"][1]["toolResult"]["content"].clone();
        let recorded = recorded.as_str().unwrap();
        let mark = format!("<tool_use_error>{prefix}");
        assert!(recorded.starts_with(&mark), "{recorded}");
        let text = run.tool_result(1)["content"].as_str().unwrap().to_owned();
        assert!(text.starts_with(&mark), "{name}: {text}");
        assert!(text.ends_with("</tool_use_error>"), "{name}: {text}");
        for fact in facts {
            assert!(text.contains(fact), "{name}: {fact:?} in {text}");
        }
    }
}

/// The compilation stage's refusals: the recorded first line, not an error wrapped as a tool
/// error, then the construct by its facts; the stream's result names the run that was not
/// launched, with the recorded members and its error.
#[test]
fn compilation_refuses_reserved_names_imports_and_await_using_without_a_launch() {
    let first = "Workflow script has a syntax error and was not launched:\nSyntaxError: ";
    for (name, fact) in [
        ("v-reserved", "__wRg$x"),
        ("v-import", "import()"),
        ("v-await-using", "await using"),
    ] {
        let case = case(name);
        let run = replay(name);
        assert_eq!(run.bodies.len(), 2, "{name}: no notification Turn");
        let recorded = case["expect"]["requests"][1]["toolResult"]["content"].clone();
        assert!(recorded.as_str().unwrap().starts_with(first));
        let result = run.tool_result(1);
        assert_eq!(result["is_error"], true);
        let text = result["content"].as_str().unwrap();
        assert!(text.starts_with(first), "{name}: {text}");
        assert!(text.contains(fact), "{name}: {fact:?} in {text}");
        let records = run.records();
        assert_eq!(kinds(&records), sequence(&case));
        let used = &records.iter().find(|r| r["type"] == "user").unwrap()["tool_use_result"];
        let recorded = &case["expect"]["toolUseResults"][0]["tool_use_result"];
        let members: Vec<&String> = used.as_object().unwrap().keys().collect();
        let expected: Vec<&String> = recorded.as_object().unwrap().keys().collect();
        assert_eq!(members, expected, "{name}");
        assert_eq!(used["status"], "async_launched");
        assert!(task_id_form(used["taskId"].as_str().unwrap()));
        assert!(run_id_form(used["runId"].as_str().unwrap()));
        let error = used["error"].as_str().unwrap();
        assert!(text.ends_with(error), "{name}: {error}");
    }
}

// The run's waits after the last Turn.

/// wf-quick with the script `script` and the replies `texts`.
fn quick_with(script: &str, texts: Value) -> Value {
    let mut case = case("wf-quick");
    case["queuedToolUse"]["input"] = json!({ "script": script });
    case["queuedTexts"] = texts;
    case
}

/// Print mode's wait ceiling stops a workflow still running once the last Turn has ended, as it
/// stops a monitor or a sub-agent, and lists it as `workflow` with its summary on stderr; the
/// run then ends with the launching Turn's result, and no notification Turn. Settled from the
/// reference's source, not recorded: chunk-jweyq8hm.js `Hv.park` sweeps every running task but
/// a script's (`jwe`, `oWe`, `vD`), and `Nv` names a task by `I$a` (`local_workflow`:
/// `workflow`). The script's timer of 15 s ends a run that the ceiling never reaches.
#[test]
fn the_print_wait_ceiling_stops_a_running_workflow() {
    let script = "export const meta = { name: 'held', description: 'Held run' };
                  await new Promise(done => setTimeout(done, 15000));
return 1;
";
    let case = quick_with(script, json!(["LAUNCHED-FORTY-THREE"]));
    let run = run_with(case, &[("RYUZI_PRINT_BG_WAIT_CEILING_MS", "500")], "");
    let stderr = String::from_utf8_lossy(&run.output.stderr);
    assert!(
        stderr.contains(r#"after the last turn (workflow "Held run"); stopping them."#),
        "{stderr}"
    );
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(run.bodies.len(), 2, "no notification Turn");
    let stdout = std::str::from_utf8(&run.output.stdout).unwrap();
    let records: Vec<Value> = (stdout.lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let results: Vec<&Value> = (records.iter())
        .filter(|record| record["type"] == "result")
        .collect();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "LAUNCHED-FORTY-THREE");
}

/// With stream-json input, the run waits for a workflow once stdin has ended, as for a
/// sub-agent: the end starts a Turn of its own, and the launching Turn's result is held until
/// that Turn's, as with a prompt argument (wf-quick; stream-json input not recorded).
#[test]
fn stream_json_input_waits_for_a_workflow_and_holds_the_launching_result() {
    let mut case = case("wf-quick");
    case["argv"] = json!([
        "-p",
        "--model",
        "claude-opus-5-5",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose"
    ]);
    let record =
        json!({"type": "user", "message": {"role": "user", "content": "Run the workflow."}});
    let run = run_with(
        case,
        &[],
        &format!(
            "{record}
"
        ),
    );
    assert_eq!(
        run.bodies.len(),
        3,
        "the call, the reply after it, the notification"
    );
    let note = run.last_prompt(2);
    assert_eq!(tag(note, "tool-use-id"), Some("toolu_wf43"));
    let records = run.records();
    let kinds = kinds(&records);
    let first = kinds
        .iter()
        .position(|kind| kind == "result/success")
        .unwrap();
    let last_init = kinds
        .iter()
        .rposition(|kind| kind == "system/init")
        .unwrap();
    assert!(first > last_init, "the first result is held: {kinds:?}");
    let said: Vec<&Value> = (records.iter())
        .filter(|record| record["type"] == "result")
        .map(|record| &record["result"])
        .collect();
    assert_eq!(said, ["AFTER-FORTY-THREE", "NOTIFIED-FORTY-THREE"]);
}
