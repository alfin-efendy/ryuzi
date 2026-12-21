//! Nested sub-agents and the limits on sub-agents in print mode
//! (fixtures/background/subagent-limits-print.json), with the packaged binary against the mock
//! Provider (seam AS3). Each reply goes to the request of the conversation it is for, picked by
//! what only that conversation's request holds (`@match` and `@unless`), and a reply a case holds
//! waits for its gate file (`@hold`, tools/mock-provider/README.md), opened once the requests the
//! recording ordered before it have arrived.

use super::{state_file, trust_record, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";
/// The longest a case waits for what it holds a reply for, and for its run to end.
const BOUND: Duration = Duration::from_secs(90);
/// The tools the recording offers that this build does not have.
const NOT_BUILT: [&str; 3] = [
    "DeferredToolPlaceholder",
    "ReportFindings",
    "ScheduleWakeup",
];
/// The tools Ryuzi offers only the main conversation, though the recording offers them a
/// foreground sub-agent too (depth-fg 2 and 3, nested-fg 2 to 4); a background one is offered
/// neither (depth-bg 3, nested-bg 3 to 5; list-agents-command-120x40.json,
/// expected.requests.subagentTools).
const MAIN_ONLY: [&str; 1] = ["ListAgents"];
const PROMPT: [&str; 7] = [
    "-p",
    "Run the sub-agent.",
    "--model",
    MODEL,
    "--output-format",
    "stream-json",
    "--verbose",
];
const OUTER: &str = "Spawn a nested agent.";
const INNER: &str = "Say NESTED_DONE.";

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/subagent-limits-print.json"
    ))
    .unwrap()
}

/// The expectations of recording case `name`.
fn recorded(name: &str) -> Value {
    let recording = recording();
    let cases = recording["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("case {name}"))["expect"].clone()
}

/// The recorded result's subagent_stats of case `name`.
fn recorded_stats(name: &str) -> Value {
    let expect = recorded(name);
    let picked = expect["stdoutPicked"].as_array().unwrap();
    let result = picked.iter().find(|p| p["record"] == "result/success");
    result.unwrap()["subagent_stats"].clone()
}

/// The tools recorded request `seq` of case `name` offers, less those this build lacks or offers
/// only the main conversation.
fn recorded_tools(name: &str, seq: u64) -> Vec<String> {
    let expect = recorded(name);
    let requests = expect["requests"].as_array().unwrap();
    let request = requests.iter().find(|r| r["seq"] == seq).unwrap();
    let main = request["conversation"] == "main";
    (request["tools"].as_array().unwrap().iter())
        .map(|tool| tool.as_str().unwrap().to_owned())
        .filter(|tool| !NOT_BUILT.contains(&tool.as_str()))
        .filter(|tool| main || !MAIN_ONLY.contains(&tool.as_str()))
        .collect()
}

/// `script` for the requests whose bodies hold each of `matches` and none of `unless`, held until
/// the gate file `hold` exists when given.
fn routed(matches: &[&str], unless: &[&str], hold: Option<&Path>, script: String) -> String {
    let mut rules: Vec<String> = matches.iter().map(|m| format!("@match {m}")).collect();
    rules.extend(unless.iter().map(|u| format!("@unless {u}")));
    rules.extend(hold.map(|gate| format!("@hold {}", gate.display())));
    format!("{}\n\n{script}", rules.join("\n"))
}

fn agent_input(description: &str, prompt: &str, background: Option<bool>) -> Value {
    let mut input = json!({"description": description, "prompt": prompt,
        "subagent_type": "general-purpose"});
    if let Some(background) = background {
        input["run_in_background"] = json!(background);
    }
    input
}

fn agent(id: &str, input: Value) -> String {
    tool_use_script(&format!("msg_{id}"), id, "Agent", &input.to_string())
}

/// One reply with an Agent call for each of `calls`, in order.
fn agents(calls: &[(String, Value)]) -> String {
    let mut events = vec![
        json!({"type":"message_start","message":{"id":"msg_f02_many",
        "type":"message","role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}),
    ];
    for (index, (id, input)) in calls.iter().enumerate() {
        events.extend([
            json!({"type":"content_block_start","index":index,"content_block":{"type":"tool_use",
                "id":id,"name":"Agent","input":{}}}),
            json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta",
                "partial_json":input.to_string()}}),
            json!({"type":"content_block_stop","index":index}),
        ]);
    }
    events.extend([
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},
            "usage":{"output_tokens":5}}),
        json!({"type":"message_stop"}),
    ]);
    let sse = |event: &Value| {
        let kind = event["type"].as_str().unwrap();
        format!("event: {kind}\ndata: {event}\n\n")
    };
    events.iter().map(sse).collect()
}

/// A case: its folders and the mock with its replies, each for the first request its rules
/// accept.
struct Case {
    dirs: FreshDirs,
    mock: MockProvider,
}

/// A run of the packaged binary. Dropped before it ended, it opens every gate of its case and
/// ends the process.
struct Running<'a> {
    case: &'a Case,
    child: Option<Child>,
}

/// What a run wrote and how it ended, and the bodies of the requests the mock logged.
struct Ran {
    records: Vec<Value>,
    stderr: String,
    code: Option<i32>,
    bodies: Vec<(u64, Value)>,
}

impl Case {
    fn new(dirs: FreshDirs, queue: &[String]) -> Case {
        let mut args = Vec::new();
        for (n, script) in queue.iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            fs::write(&file, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(file.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &args);
        Case { dirs, mock }
    }

    fn gate(dirs: &FreshDirs, name: &str) -> PathBuf {
        dirs.harness().join(format!("{name}.gate"))
    }

    fn open(&self, name: &str) {
        fs::write(Case::gate(&self.dirs, name), "").unwrap();
    }

    /// The mock's log records so far.
    fn log(&self) -> Vec<Value> {
        let log = fs::read_to_string(self.dirs.harness().join("mock.jsonl")).unwrap_or_default();
        log.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    /// How many requests whose bodies hold every one of `marks` have arrived.
    fn arrived(&self, marks: &[&str]) -> usize {
        let holds = |record: &&Value| {
            let body = record["bodyUtf8"].as_str().unwrap_or_default();
            record["type"] == "request" && marks.iter().all(|mark| body.contains(mark))
        };
        self.log().iter().filter(holds).count()
    }

    /// Waits until `count` requests holding `marks` have arrived, at most [`BOUND`].
    fn until_arrived(&self, marks: &[&str], count: usize) {
        let started = Instant::now();
        while self.arrived(marks) < count {
            assert!(
                started.elapsed() < BOUND,
                "never {count} requests with {marks:?}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Wait for the mock to confirm it is holding the requested replies at their gates.
    fn until_held(&self, count: usize) {
        let started = Instant::now();
        while self.log().iter().filter(|r| r["type"] == "held").count() < count {
            assert!(started.elapsed() < BOUND, "never held {count} replies");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Starts the binary with `argv` and the variables `vars`.
    fn run(&self, argv: &[&str], vars: &[(&str, &str)]) -> Running<'_> {
        fs::write(state_file(&self.dirs), trust_record(&self.dirs)).unwrap();
        let mut command = self.dirs.command(argv);
        command
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", self.mock.base_url())
            .envs(vars.iter().copied())
            .envs(self.dirs.git_guard())
            .stdin(Stdio::null())
            .stdout(fs::File::create(self.dirs.harness().join("stdout.txt")).unwrap())
            .stderr(fs::File::create(self.dirs.harness().join("stderr.txt")).unwrap());
        let child = command.spawn().expect("launch the packaged binary");
        Running {
            case: self,
            child: Some(child),
        }
    }
}

impl Running<'_> {
    /// Waits for the run's end, at most [`BOUND`], and reads what it wrote.
    fn finish(mut self) -> Ran {
        let mut child = self.child.take().unwrap();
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
        let harness = self.case.dirs.harness();
        let stdout = fs::read_to_string(harness.join("stdout.txt")).unwrap();
        let bodies = (self.case.log().iter())
            .filter(|record| record["type"] == "request")
            .map(|record| {
                let body = serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap();
                (record["seq"].as_u64().unwrap(), body)
            })
            .collect();
        Ran {
            records: stdout
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect(),
            stderr: fs::read_to_string(harness.join("stderr.txt")).unwrap(),
            code: status.code(),
            bodies,
        }
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            for name in ["children", "inner", "child"] {
                self.case.open(name);
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Ran {
    fn succeeded(&self) {
        assert_eq!(self.stderr, "");
        assert_eq!(self.code, Some(0));
    }

    /// The last result's subagent_stats: the run's.
    fn stats(&self) -> &Value {
        let result = self.records.iter().rfind(|r| r["type"] == "result");
        &result.expect("a result")["subagent_stats"]
    }

    /// The tool_use_id of each task_started record, in order.
    fn started(&self) -> Vec<&str> {
        let started = (self.records.iter()).filter(|r| r["subtype"] == "task_started");
        started
            .map(|r| r["tool_use_id"].as_str().unwrap())
            .collect()
    }

    /// The requests of the conversation whose first message holds `prompt`, in arrival order.
    fn of(&self, prompt: &str) -> Vec<&Value> {
        let first = |body: &Value| text_of(&body["messages"][0]);
        (self.bodies.iter())
            .filter(|(_, body)| first(body).contains(prompt))
            .map(|(_, body)| body)
            .collect()
    }

    /// The main conversation's requests: those that are no sub-agent's.
    fn main(&self) -> Vec<&Value> {
        let main = self.bodies.iter().filter(|(_, body)| !is_child(body));
        main.map(|(_, body)| body).collect()
    }
}

fn is_child(body: &Value) -> bool {
    body.to_string().contains(CHILD)
}

fn tools(body: &Value) -> Vec<String> {
    let tools = body["tools"].as_array().unwrap().iter();
    tools
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The text of `message`, its blocks and their results joined.
fn text_of(message: &Value) -> String {
    match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .map(|block| {
                (block["text"].as_str())
                    .or(block["content"].as_str())
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The result block of the call `call` request `body` carries.
fn result_of<'a>(body: &'a Value, call: &str) -> &'a Value {
    let messages = body["messages"].as_array().unwrap().iter();
    let mut blocks = messages.filter_map(|m| m["content"].as_array()).flatten();
    let found = blocks.rfind(|b| b["type"] == "tool_result" && b["tool_use_id"] == call);
    found.unwrap_or_else(|| panic!("no result of {call}"))
}

/// The text of what request `body` adds after the last reply it carries.
fn added_text(body: &Value) -> String {
    let messages = body["messages"].as_array().unwrap();
    let replied = messages.iter().rposition(|m| m["role"] == "assistant");
    let added = &messages[replied.map_or(0, |at| at + 1)..];
    added.iter().map(text_of).collect::<Vec<_>>().join("\n")
}

/// The recorded refusal of an Agent call by a sub-agent at the spawn depth limit (depth-fg and
/// depth-bg, as recorded): it is not among the tools available here.
fn not_available(name: &str) -> String {
    let expect = recorded(name);
    let requests = expect["requests"].as_array().unwrap();
    let refused = requests.iter().find_map(|request| {
        let blocks = request["lastMessage"]["blocks"].as_array()?;
        let block = blocks
            .iter()
            .find(|b| b["tool_use_id"] == "toolu_f02_inner")?;
        Some(block["text"].as_str()?.to_owned())
    });
    refused.expect("the recorded refusal")
}

/// AC4 and the edge case of a foreground sub-agent under a limit of one (subagent-limits-print,
/// depth-fg): with RYUZI_MAX_SUBAGENT_SPAWN_DEPTH 1 the sub-agent is offered no Agent tool, its
/// Agent call is refused as a tool not available here, nothing is launched and no task record
/// written for it, and the result's statistics are the recording's, refused.depth_limit 0.
#[test]
fn a_foreground_sub_agent_at_the_depth_limit_launches_none() {
    let dirs = FreshDirs::new();
    let queue = [
        routed(&[], &[CHILD, "toolu_f02_outer"], None, {
            agent(
                "toolu_f02_outer",
                agent_input("Outer agent", OUTER, Some(false)),
            )
        }),
        routed(&[CHILD, OUTER], &["toolu_f02_inner"], None, {
            agent(
                "toolu_f02_inner",
                agent_input("Inner agent", INNER, Some(false)),
            )
        }),
        routed(
            &[CHILD, "toolu_f02_inner"],
            &[],
            None,
            text_script("msg_f02_outer", "OUTER-DONE"),
        ),
        routed(
            &["toolu_f02_outer"],
            &[CHILD],
            None,
            text_script("msg_f02_main", "MAIN-DONE"),
        ),
    ];
    let case = Case::new(dirs, &queue);
    let vars = [("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH", "1")];
    let ran = case.run(&PROMPT, &vars).finish();
    ran.succeeded();
    assert_eq!(ran.bodies.len(), 4, "no nested sub-agent's request");
    let outer = ran.of(OUTER);
    assert_eq!(outer.len(), 2);
    assert_eq!(tools(outer[0]), recorded_tools("depth-fg", 2));
    assert!(!tools(outer[0]).contains(&"Agent".to_owned()));
    assert!(tools(ran.main()[0]).contains(&"Agent".to_owned()));
    let refused = result_of(outer[1], "toolu_f02_inner");
    assert_eq!(refused["is_error"], true);
    assert_eq!(refused["content"], not_available("depth-fg"));
    assert_eq!(ran.started(), ["toolu_f02_outer"]);
    assert_eq!(ran.stats(), &recorded_stats("depth-fg"));
}

/// AC4 with the outer sub-agent in the background (subagent-limits-print, depth-bg): the same
/// offer and refusal, and the recording's statistics.
#[test]
fn a_background_sub_agent_at_the_depth_limit_launches_none() {
    let dirs = FreshDirs::new();
    let queue = [
        routed(&[], &[CHILD, "toolu_f02_outer"], None, {
            agent(
                "toolu_f02_outer",
                agent_input("Outer agent", OUTER, Some(true)),
            )
        }),
        routed(
            &["toolu_f02_outer"],
            &[CHILD, "NOTIFIED", "MAIN-DONE"],
            None,
            text_script("msg_f02_main", "MAIN-DONE"),
        ),
        routed(&[CHILD, OUTER], &["toolu_f02_inner"], None, {
            agent(
                "toolu_f02_inner",
                agent_input("Inner agent", INNER, Some(false)),
            )
        }),
        routed(
            &[CHILD, "toolu_f02_inner"],
            &[],
            None,
            text_script("msg_f02_outer", "OUTER-DONE"),
        ),
        routed(
            &["MAIN-DONE"],
            &[CHILD],
            None,
            text_script("msg_f02_note", "NOTIFIED"),
        ),
    ];
    let case = Case::new(dirs, &queue);
    let vars = [("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH", "1")];
    let ran = case.run(&PROMPT, &vars).finish();
    ran.succeeded();
    assert_eq!(ran.bodies.len(), 5, "no nested sub-agent's request");
    let outer = ran.of(OUTER);
    assert_eq!(outer.len(), 2);
    assert_eq!(tools(outer[0]), recorded_tools("depth-bg", 3));
    let refused = result_of(outer[1], "toolu_f02_inner");
    assert_eq!(refused["is_error"], true);
    assert_eq!(refused["content"], not_available("depth-bg"));
    assert_eq!(ran.started(), ["toolu_f02_outer"]);
    assert_eq!(ran.stats(), &recorded_stats("depth-bg"));
}

/// A fork carries the parent's tool list, subject to the same spawn depth as every Agent.
#[test]
fn a_fork_at_the_depth_limit_is_offered_no_agent_tool() {
    let dirs = FreshDirs::new();
    let mut input = agent_input("Fork", OUTER, Some(false));
    input["subagent_type"] = json!("fork");
    let queue = [
        agent("toolu_f02_fork", input),
        text_script("msg_fork", "FORK-DONE"),
        text_script("msg_main", "MAIN-DONE"),
    ];
    let case = Case::new(dirs, &queue);
    let ran = case
        .run(&PROMPT, &[("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH", "1")])
        .finish();
    ran.succeeded();
    assert_eq!(ran.bodies.len(), 3);
    let mut expected = tools(&ran.bodies[0].1);
    assert!(expected.contains(&"Agent".to_owned()));
    expected.retain(|tool| tool != "Agent");
    assert_eq!(tools(&ran.bodies[1].1), expected);
}

/// With RYUZI_MAX_SUBAGENT_SPAWN_DEPTH unset a sub-agent at depth 1 or 2 is offered the Agent
/// tool and one at depth 3 is not (the default 3, chunk-g98jnj7w.js, `WL`): a chain of
/// foreground sub-agents, each launching the next within its call.
#[test]
fn without_the_variable_the_third_level_is_offered_no_agent_tool() {
    let dirs = FreshDirs::new();
    let [one, two, three] = ["Level one.", "Level two.", "Level three."];
    let queue = vec![
        routed(&[], &[CHILD, "toolu_f02_l1"], None, {
            agent("toolu_f02_l1", agent_input("Level one", one, Some(false)))
        }),
        routed(&[CHILD, one], &["toolu_f02_l2"], None, {
            agent("toolu_f02_l2", agent_input("Level two", two, None))
        }),
        routed(&[CHILD, two], &[one, "toolu_f02_l3"], None, {
            agent("toolu_f02_l3", agent_input("Level three", three, None))
        }),
        routed(
            &[CHILD, three],
            &[two],
            None,
            text_script("msg_l3", "LEVEL-3-DONE"),
        ),
        routed(
            &[CHILD, two, "toolu_f02_l3"],
            &[one],
            None,
            text_script("msg_l2", "LEVEL-2-DONE"),
        ),
        routed(
            &[CHILD, one, "toolu_f02_l2"],
            &[],
            None,
            text_script("msg_l1", "LEVEL-1-DONE"),
        ),
        routed(
            &["toolu_f02_l1"],
            &[CHILD],
            None,
            text_script("msg_main", "MAIN-DONE"),
        ),
    ];
    let levels = [one, two, three];
    let case = Case::new(dirs, &queue);
    let ran = case.run(&PROMPT, &[]).finish();
    ran.succeeded();
    let offers = |prompt: &str| tools(ran.of(prompt)[0]).contains(&"Agent".to_owned());
    assert!(offers(levels[0]), "depth 1");
    assert!(offers(levels[1]), "depth 2");
    assert!(!offers(levels[2]), "depth 3");
    let stats = ran.stats();
    assert_eq!(stats["spawned"], 3);
    assert_eq!(stats["max_depth"], 3);
    assert_eq!(stats["spawned_by_subagents"], 2);
}

/// R6 in print mode (subagent-limits-print, nested-fg): a foreground sub-agent's Agent call
/// without run_in_background runs its sub-agent within the call, which hands its final message
/// back; the result counts both sub-agents, at depth 2 and one launched by a sub-agent.
#[test]
fn a_sub_agents_call_runs_its_sub_agent_within_the_call() {
    let dirs = FreshDirs::new();
    let queue = [
        routed(&[], &[CHILD, "toolu_f02_outer"], None, {
            agent(
                "toolu_f02_outer",
                agent_input("Outer agent", OUTER, Some(false)),
            )
        }),
        routed(&[CHILD, OUTER], &["toolu_f02_inner"], None, {
            agent("toolu_f02_inner", agent_input("Inner agent", INNER, None))
        }),
        routed(
            &[CHILD, INNER],
            &[OUTER],
            None,
            text_script("msg_f02_r3", "NEST-R3"),
        ),
        routed(
            &[CHILD, OUTER, "toolu_f02_inner"],
            &[],
            None,
            text_script("msg_f02_r4", "NEST-R4"),
        ),
        routed(
            &["toolu_f02_outer"],
            &[CHILD],
            None,
            text_script("msg_f02_r5", "NEST-R5"),
        ),
    ];
    let case = Case::new(dirs, &queue);
    let ran = case.run(&PROMPT, &[]).finish();
    ran.succeeded();
    let expect = recorded("nested-fg");
    assert_eq!(ran.bodies.len(), 5);
    let conversations: Vec<&str> = (ran.bodies.iter())
        .map(|(_, body)| match text_of(&body["messages"][0]) {
            first if first.contains(OUTER) => "outer",
            first if first.contains(INNER) => "inner",
            _ => "main",
        })
        .collect();
    let order: Vec<&str> = (expect["requests"].as_array().unwrap().iter())
        .map(|r| r["conversation"].as_str().unwrap())
        .collect();
    assert_eq!(conversations, order);
    for (n, (_, body)) in ran.bodies.iter().enumerate() {
        let seq = expect["requests"][n]["seq"].as_u64().unwrap();
        assert_eq!(
            tools(body),
            recorded_tools("nested-fg", seq),
            "request {seq}"
        );
    }
    let outer = ran.of(OUTER);
    let handed = result_of(outer[1], "toolu_f02_inner")["content"]
        .as_str()
        .unwrap();
    assert!(handed.contains("\n  NEST-R3\n"), "{handed}");
    assert!(!handed.starts_with("Async agent launched successfully."));
    let main = ran.main();
    let handed = result_of(main[1], "toolu_f02_outer")["content"]
        .as_str()
        .unwrap();
    assert!(handed.contains("\n  NEST-R4\n"), "{handed}");
    assert_eq!(ran.stats(), &recorded_stats("nested-fg"));
}

/// R6 in print mode (subagent-limits-print, nested-bg): a background sub-agent's call with
/// run_in_background true launches its sub-agent in the background; the sub-agent ends with its
/// Turn while that one runs, and the nested sub-agent's end is told to the main conversation,
/// with its call's ID, after the outer one's.
#[test]
fn a_background_sub_agents_own_background_sub_agent_is_told_to_the_main_conversation() {
    let dirs = FreshDirs::new();
    let inner_gate = Case::gate(&dirs, "inner");
    let queue = [
        routed(&[], &[CHILD, "toolu_f02_outer"], None, {
            agent(
                "toolu_f02_outer",
                agent_input("Outer agent", OUTER, Some(true)),
            )
        }),
        routed(
            &["toolu_f02_outer"],
            &[CHILD, "NEST-LAUNCHED"],
            None,
            text_script("msg_f02_main", "NEST-LAUNCHED"),
        ),
        routed(&[CHILD, OUTER], &["toolu_f02_inner"], None, {
            agent(
                "toolu_f02_inner",
                agent_input("Inner agent", INNER, Some(true)),
            )
        }),
        routed(
            &[CHILD, OUTER, "toolu_f02_inner"],
            &[],
            None,
            text_script("msg_f02_r4", "NEST-R4"),
        ),
        routed(
            &[CHILD, INNER],
            &[OUTER],
            Some(&inner_gate),
            text_script("msg_f02_r5", "NEST-R5"),
        ),
        routed(
            &["Outer agent"],
            &[CHILD, "NEST-R6"],
            None,
            text_script("msg_f02_r6", "NEST-R6"),
        ),
        routed(
            &["NEST-R6"],
            &[CHILD],
            None,
            text_script("msg_f02_r7", "NEST-R7"),
        ),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, &[]);
    // The inner sub-agent's reply waits for the outer one's notification Turn, as its 3 s hold
    // did in the recording.
    case.until_arrived(&["Outer agent", "NEST-LAUNCHED"], 1);
    case.open("inner");
    let ran = running.finish();
    ran.succeeded();
    let main = ran.main();
    assert_eq!(main.len(), 4);
    let launch = result_of(main[1], "toolu_f02_outer")["content"]
        .as_str()
        .unwrap();
    assert!(launch.starts_with("Async agent launched successfully."));
    let outer = ran.of(OUTER);
    let launch = result_of(outer[1], "toolu_f02_inner")["content"]
        .as_str()
        .unwrap();
    assert!(launch.starts_with("Async agent launched successfully."));
    for (body, call, said) in [
        (main[2], "toolu_f02_outer", "NEST-R4"),
        (main[3], "toolu_f02_inner", "NEST-R5"),
    ] {
        let told = added_text(body);
        for fact in [
            format!("<tool-use-id>{call}</tool-use-id>"),
            "<status>completed</status>".to_owned(),
            format!("<result>{said}</result>"),
        ] {
            assert!(told.contains(&fact), "{fact} in {told}");
        }
    }
    assert_eq!(
        outer.len(),
        2,
        "the outer sub-agent has no Turn after its own"
    );
    assert_eq!(ran.stats(), &recorded_stats("nested-bg"));
}

/// The reply of the main conversation for its request that carries `calls`' results.
fn follow_up(calls: &[&str], script: String) -> String {
    routed(calls, &[CHILD], None, script)
}

/// AC5 (subagent-limits-print, concurrency): with RYUZI_MAX_CONCURRENT_SUBAGENTS 2 and one reply
/// with three Agent calls, the first two start and the third gets the error result whose first
/// sentences are the recording's; the guidance after them is Ryuzi's own (ADR 0025, ADR 0079)
/// and tells not to launch again and that RYUZI_MAX_CONCURRENT_SUBAGENTS raises the limit. The
/// refused call has no task record and counts only under refused.concurrency_limit. Both
/// sub-agents' replies are held until the main conversation's follow-up, which carries the three
/// results, has arrived.
#[test]
fn a_launch_beyond_the_concurrent_limit_is_refused() {
    let dirs = FreshDirs::new();
    let gate = Case::gate(&dirs, "children");
    let words = ["ALPHA", "BRAVO", "CHARLIE"];
    let calls: Vec<(String, Value)> = (words.iter())
        .map(|word| {
            let id = format!("toolu_f02_{}", word[..1].to_lowercase());
            let input = json!({"description": format!("Say {word}"),
                "prompt": format!("Say the word {word}.")});
            (id, input)
        })
        .collect();
    let mut queue = vec![routed(&[], &[CHILD, "toolu_f02_a"], None, agents(&calls))];
    queue.push(follow_up(
        &["toolu_f02_c"],
        text_script("msg_f02_h1", "DONE-02"),
    ));
    for word in &words[..2] {
        let prompt = format!("Say the word {word}.");
        queue.push(routed(
            &[CHILD, &prompt],
            &[],
            Some(&gate),
            text_script("msg_f02_child", "DONE-02"),
        ));
    }
    queue.push(follow_up(
        &["DONE-02"],
        text_script("msg_f02_note", "NOTIFIED-1"),
    ));
    let case = Case::new(dirs, &queue);
    let vars = [("RYUZI_MAX_CONCURRENT_SUBAGENTS", "2")];
    let running = case.run(&PROMPT, &vars);
    case.until_arrived(&["toolu_f02_c"], 1);
    case.until_held(2);
    case.open("children");
    let ran = running.finish();
    ran.succeeded();
    let main = ran.main();
    let refused = result_of(main[1], "toolu_f02_c");
    assert_eq!(refused["is_error"], true);
    let text = refused["content"].as_str().unwrap();
    let expect = recorded("concurrency");
    let recorded_text = expect["requests"][1]["lastMessage"]["blocks"][2]["text"]
        .as_str()
        .unwrap();
    let opening = "Concurrent subagent limit reached. You can run 2 subagents at once.";
    assert!(recorded_text.starts_with(opening));
    assert!(text.starts_with(opening), "{text}");
    for fact in ["again", "RYUZI_MAX_CONCURRENT_SUBAGENTS"] {
        assert!(text.contains(fact), "{fact} in {text}");
    }
    assert!(!text.contains("CLAUDE_"));
    for call in ["toolu_f02_a", "toolu_f02_b"] {
        let launch = result_of(main[1], call)["content"].as_str().unwrap();
        assert!(launch.starts_with("Async agent launched successfully."));
    }
    assert_eq!(ran.started(), ["toolu_f02_a", "toolu_f02_b"]);
    assert_eq!(ran.of("Say the word CHARLIE.").len(), 0);
    assert_eq!(ran.stats(), &recorded_stats("concurrency"));
}

/// AC5's default: with RYUZI_MAX_CONCURRENT_SUBAGENTS unset twenty sub-agents run at once
/// (chunk-apeq4vjx.js, `Zon`): of twenty-one Agent calls in one reply the last is refused.
#[test]
fn without_the_variable_twenty_sub_agents_run_at_once() {
    let dirs = FreshDirs::new();
    let gate = Case::gate(&dirs, "children");
    let calls: Vec<(String, Value)> = (1..=21)
        .map(|n| {
            let input = json!({"description": format!("Say N{n}"),
                "prompt": format!("Say the word N{n}X.")});
            (format!("toolu_f02_n{n}"), input)
        })
        .collect();
    let mut queue = vec![routed(&[], &[CHILD, "toolu_f02_n1"], None, agents(&calls))];
    queue.push(follow_up(
        &["toolu_f02_n21"],
        text_script("msg_f02_main", "MAIN-DONE"),
    ));
    for n in 1..=20 {
        let prompt = format!("Say the word N{n}X.");
        queue.push(routed(
            &[CHILD, &prompt],
            &[],
            Some(&gate),
            text_script("msg_f02_child", "CHILD-DONE"),
        ));
    }
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, &[]);
    case.until_arrived(&["toolu_f02_n21"], 1);
    case.until_held(20);
    case.open("children");
    let ran = running.finish();
    assert_eq!(ran.code, Some(0), "{}", ran.stderr);
    let main = ran.main();
    let refused = result_of(main[1], "toolu_f02_n21");
    assert_eq!(refused["is_error"], true);
    let text = refused["content"].as_str().unwrap();
    assert!(
        text.starts_with("Concurrent subagent limit reached. You can run 20 subagents at once.")
    );
    for n in 1..=20 {
        let launch = result_of(main[1], &format!("toolu_f02_n{n}"))["content"].as_str();
        assert!(launch
            .unwrap()
            .starts_with("Async agent launched successfully."));
    }
    let stats = ran.stats();
    assert_eq!(stats["spawned"], 20);
    assert_eq!(stats["refused"]["concurrency_limit"], 1);
}

/// AC6 (subagent-limits-print, stall): with RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS 3000 a background
/// sub-agent whose reply is held longer is ended at the timeout, as failed, and the main
/// conversation's notification is the recording's: status failed, and the summary with the
/// reason 'Agent stalled: no progress for 3s (stream watchdog did not recover)'. The held reply
/// is never released while the run lasts.
#[test]
fn a_background_sub_agent_with_no_progress_is_ended_at_the_stall_timeout() {
    let dirs = FreshDirs::new();
    let gate = Case::gate(&dirs, "child");
    let queue = [
        routed(&[], &[CHILD, "toolu_f02_stall"], None, {
            agent(
                "toolu_f02_stall",
                agent_input("Say ALPHA", "Say the word ALPHA.", Some(true)),
            )
        }),
        follow_up(
            &["toolu_f02_stall"],
            text_script("msg_f02_main", "MAIN-DONE"),
        )
        .replace("@unless", "@unless MAIN-DONE\n@unless"),
        routed(
            &[CHILD, "Say the word ALPHA."],
            &[],
            Some(&gate),
            text_script("msg_f02_child", "CHILD-DONE"),
        ),
        follow_up(&["MAIN-DONE"], text_script("msg_f02_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let vars = [("RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS", "3000")];
    let running = case.run(&PROMPT, &vars);
    case.until_held(1);
    let ran = running.finish();
    ran.succeeded();
    let expect = recorded("stall");
    let told = &expect["requests"][3]["lastMessage"]["blocks"][0]["taskNotification"];
    let main = ran.main();
    assert_eq!(main.len(), 3);
    let notice = added_text(main[2]);
    for fact in [
        "<tool-use-id>toolu_f02_stall</tool-use-id>".to_owned(),
        format!("<status>{}</status>", told["status"].as_str().unwrap()),
        format!("<summary>{}</summary>", told["summary"].as_str().unwrap()),
    ] {
        assert!(notice.contains(&fact), "{fact} in {notice}");
    }
    assert!(!notice.contains("<result>"));
    let picked = expect["stdoutPicked"].as_array().unwrap();
    let recorded_end = (picked.iter())
        .find(|p| p["record"] == "system/task_notification")
        .unwrap();
    let ended = (ran.records.iter())
        .find(|r| r["subtype"] == "task_notification")
        .expect("the task's notification record");
    assert_eq!(ended["status"], recorded_end["status"]);
    assert_eq!(ended["summary"], recorded_end["summary"]);
    // Ended at the timeout: the held request was given up, never answered.
    let log = case.log();
    let child = (log.iter())
        .find(|r| r["type"] == "request" && r["bodyUtf8"].as_str().unwrap().contains(CHILD))
        .unwrap();
    let seq = &child["seq"];
    assert!(log.iter().any(|r| r["type"] == "held" && &r["seq"] == seq));
    let answered = log
        .iter()
        .any(|r| r["type"] == "released" && &r["seq"] == seq);
    assert!(!answered, "the sub-agent's reply was never released");
    let notified = (log.iter())
        .filter(|r| r["type"] == "request")
        .find(|r| r["bodyUtf8"].as_str().unwrap().contains("MAIN-DONE"))
        .unwrap();
    let waited = notified["tMs"].as_u64().unwrap() - child["tMs"].as_u64().unwrap();
    assert!(waited < 20_000, "{waited} ms");
    let stats = ran.stats();
    assert_eq!(stats, &recorded_stats("stall"));
}
