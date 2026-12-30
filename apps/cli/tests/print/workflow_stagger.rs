//! When a workflow's agents of one prompt prefix send their first requests, in print mode with
//! the packaged binary against the mock Provider: the replay of
//! fixtures/background/workflow-stagger-print.json (F12 R66, ticket 52). The hold of 5000 ms and
//! RYUZI_WORKFLOW_PREFIX_STAGGER_MS, the comparator's CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS; the
//! release at the first reply; a warm prefix and one shared between two runs; the shared head in
//! the key, and the values sharedHeadLength refuses; what the run's snapshot tells of its agents.
//!
//! The mock holds the first agent's reply until the test lets it go, where the recording holds it
//! for a time: a test compares which requests came while it was held, and how far apart. A wait
//! that must end only at the reply has RYUZI_WORKFLOW_PREFIX_STAGGER_MS=600000, longer than any
//! test waits. DISABLE_PROMPT_CACHING (nocache) has no switch in Ryuzi yet (f07/R29), and the
//! comparator's split of the task at its shared head, with a cache mark on the head, is the
//! Provider's cache implementation, which this ticket leaves out.

use std::path::PathBuf;
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

use super::mock_session::{provider, workspace};
use super::DUMMY_KEY;
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::FreshDirs;
use serde_json::{json, Value};

/// How long a test waits for a request it expects.
const PATIENCE: Duration = Duration::from_secs(90);

/// How long a test watches for a request that must not come yet.
const STILL: Duration = Duration::from_millis(2_500);

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

/// Longer than any test waits.
const ONLY_A_REPLY: (&str, &str) = ("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "600000");

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-stagger-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// One request the mock got: whether an agent sent it, its body, when it arrived and when each
/// event of its reply was written.
struct Request {
    agent: bool,
    body: Value,
    at: u64,
    events: Vec<u64>,
}

impl Request {
    /// The texts of the first user message.
    fn first_texts(&self) -> Vec<String> {
        match &self.body["messages"][0]["content"] {
            Value::String(text) => vec![text.clone()],
            Value::Array(blocks) => (blocks.iter())
                .filter_map(|block| block["text"].as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// An agent's task: the lines after its frame, each without its two-space indent.
    fn task(&self) -> String {
        let framed = self.first_texts().pop().unwrap();
        let (_, task) = framed.split_once(":\n").expect("a framed task");
        let lines: Vec<&str> = task.split('\n').map(|line| &line[2..]).collect();
        lines.join("\n")
    }
}

fn requests(mock: &MockProvider) -> Vec<Request> {
    let log: Vec<Value> = (mock.log().iter())
        .map(|record| serde_json::from_str(&record.to_text()).unwrap())
        .collect();
    requests_of(&log)
}

fn requests_of(log: &[Value]) -> Vec<Request> {
    let requests = log.iter().filter(|record| {
        record["type"] == "request" && record["path"].as_str() == Some("/v1/messages")
    });
    requests
        .map(|request| {
            let body: Value = serde_json::from_str(request["bodyUtf8"].as_str().unwrap()).unwrap();
            let tools = body["tools"].as_array().cloned().unwrap_or_default();
            let agent = !tools.iter().any(|tool| tool["name"] == "Workflow");
            let events = log
                .iter()
                .filter(|record| record["type"] == "event" && record["seq"] == request["seq"]);
            Request {
                agent,
                body,
                at: request["tMs"].as_u64().unwrap(),
                events: events.map(|event| event["tMs"].as_u64().unwrap()).collect(),
            }
        })
        .collect()
}

/// A print run of a recorded case. The reply to the first agent request waits for
/// [`Running::release`].
struct Running {
    mock: Option<MockProvider>,
    child: Option<Child>,
    gate: PathBuf,
    started: Instant,
    _dirs: FreshDirs,
}

impl Running {
    /// Starts `case` with its variables under Ryuzi's names (ADR 0004), then `envs`, and the
    /// mock's arguments `args`.
    fn start(case: &Value, envs: &[(&str, &str)], args: &[&str]) -> Running {
        let dirs = workspace(case["localSettings"]["permissions"].clone());
        let gate = dirs.harness().join("first-reply");
        let queue = queue(case, &gate);
        let mock = provider(&dirs, args, &queue);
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
            .envs(dirs.git_guard());
        for (name, value) in case["env"].as_object().unwrap() {
            if name.starts_with("CLAUDE_CODE_") {
                let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
                command.env(name, value.as_str().unwrap());
            }
        }
        command.envs(envs.iter().copied());
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the packaged binary");
        Running {
            mock: Some(mock),
            child: Some(child),
            gate,
            started: Instant::now(),
            _dirs: dirs,
        }
    }

    fn agents(&self) -> Vec<Request> {
        let requests = requests(self.mock.as_ref().unwrap());
        requests.into_iter().filter(|r| r.agent).collect()
    }

    /// Waits until the mock got `n` agent requests, and gives them.
    fn await_agents(&self, n: usize) -> Vec<Request> {
        loop {
            let agents = self.agents();
            if agents.len() >= n {
                return agents;
            }
            assert!(
                self.started.elapsed() < PATIENCE,
                "{} of {n} agent requests came",
                agents.len()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Watches for a while that the mock got `n` agent requests and no more.
    fn stays_at(&self, n: usize) {
        self.await_agents(n);
        std::thread::sleep(STILL);
        assert_eq!(self.agents().len(), n, "an agent did not wait");
    }

    fn release(&self) {
        std::fs::write(&self.gate, "").unwrap();
    }

    /// Lets the held reply go, waits for the run to end and gives its output and the requests.
    fn finish(self) -> (Output, Vec<Request>) {
        let (output, requests, _) = self.finish_with_agents();
        (output, requests)
    }

    /// [`Running::finish`] with the entry of each agent in the snapshot of the one run.
    fn finish_with_agents(mut self) -> (Output, Vec<Request>, Vec<Value>) {
        self.release();
        let output = self.child.take().unwrap().wait_with_output().unwrap();
        let log: Vec<Value> = (self.mock.take().unwrap().finish_log().iter())
            .map(|record| serde_json::from_str(&record.to_text()).unwrap())
            .collect();
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
        let agents = agents_told(&output);
        (output, requests_of(&log), agents)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The recorded queue as mock scripts: the main conversation's replies go to a request that
/// offers Workflow, the agents' to one that does not, the first of them held until `gate`
/// exists where the recording holds it.
fn queue(case: &Value, gate: &std::path::Path) -> Vec<String> {
    let entries = case["queue"].as_array().unwrap();
    let main = |script: String| format!("@match {OFFERS_WORKFLOW}\n\n{script}");
    let mut held = false;
    (entries.iter())
        .enumerate()
        .map(|(n, entry)| {
            let script = match entry["toolUses"].as_array() {
                Some(calls) => calls_script(calls),
                None => text_script("msg_st52", entry["text"].as_str().unwrap()),
            };
            let text = entry["text"].as_str().unwrap_or_default();
            if n < 2 || text.starts_with("NOTIFIED") {
                return main(script);
            }
            let hold = if entry["heldMs"].is_u64() && !held {
                held = true;
                format!("\n@hold {}", gate.display())
            } else {
                String::new()
            };
            format!("@unless {OFFERS_WORKFLOW}{hold}\n\n{script}")
        })
        .collect()
}

/// One reply that makes the recorded tool `calls`.
fn calls_script(calls: &[Value]) -> String {
    let one = |call: &Value| {
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        tool_use_script("msg_st52", id, name, &call["input"].to_string())
    };
    let [first, rest @ ..] = calls else {
        panic!("no call");
    };
    let mut blocks: Vec<String> = one(first)
        .split_inclusive("\n\n")
        .map(str::to_owned)
        .collect();
    let end = blocks.split_off(blocks.len() - 2);
    for (index, call) in rest.iter().enumerate() {
        let index = format!(r#""index":{}"#, index + 1);
        let script = one(call);
        let own = script.split_inclusive("\n\n");
        let own = own.filter(|block| block.starts_with("event: content_block"));
        blocks.extend(own.map(|block| block.replace(r#""index":0"#, &index)));
    }
    blocks.extend(end);
    blocks.concat()
}

fn records(output: &Output) -> Vec<Value> {
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    (stdout.lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The entry of each agent, in the order of their calls, in the snapshot of the first run the
/// stream `output` launched (`workflows/<runId>.json` in the Session's folder).
fn agents_told(output: &Output) -> Vec<Value> {
    let records = records(output);
    let launched = (records.iter())
        .find_map(|record| record.get("tool_use_result"))
        .expect("the launch's result");
    let folder = PathBuf::from(launched["transcriptDir"].as_str().unwrap());
    let run = format!("{}.json", launched["runId"].as_str().unwrap());
    let session = folder.ancestors().nth(3).unwrap();
    let snapshot = std::fs::read_to_string(session.join("workflows").join(run)).unwrap();
    let snapshot: Value = serde_json::from_str(&snapshot).unwrap();
    let entries = snapshot["workflowProgress"].as_array().unwrap();
    let agents = entries
        .iter()
        .filter(|entry| entry["type"] == "workflow_agent");
    agents.cloned().collect()
}

/// Each agent's entry has the recorded label, preview and state.
fn agents_as_recorded(case: &Value, agents: &[Value]) {
    let told = |entry: &Value| {
        ["label", "promptPreview", "state"].map(|member| entry[member].as_str().map(str::to_owned))
    };
    let recorded = case["expect"]["agents"].as_array().unwrap();
    assert_eq!(
        agents.iter().map(told).collect::<Vec<_>>(),
        recorded.iter().map(told).collect::<Vec<_>>(),
        "{}",
        case["case"]
    );
}

/// The text of each `<tag>` of the notifications the requests carried, each told once.
fn notified(requests: &[Request], tag: &str) -> Vec<String> {
    let mut told: Vec<String> = Vec::new();
    let messages = requests
        .iter()
        .filter(|request| !request.agent)
        .flat_map(|request| request.body["messages"].as_array().unwrap().clone());
    for message in messages {
        let texts = match &message["content"] {
            Value::String(text) => vec![text.clone()],
            Value::Array(blocks) => (blocks.iter())
                .filter_map(|block| block["text"].as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        };
        for text in texts {
            for note in text.split("<task-notification>").skip(1) {
                let inner = note
                    .split_once(&format!("<{tag}>"))
                    .and_then(|(_, rest)| rest.split_once(&format!("</{tag}>")));
                if let Some((inner, _)) = inner {
                    if !told.iter().any(|known| known == inner) {
                        told.push(inner.to_owned());
                    }
                }
            }
        }
    }
    told
}

/// A run's result, a list's values in any order: the replies of concurrent agents are
/// interchangeable.
fn as_set(result: &str) -> String {
    match serde_json::from_str::<Value>(result) {
        Ok(Value::Array(mut values)) => {
            values.sort_by_key(Value::to_string);
            Value::Array(values).to_string()
        }
        _ => result.to_owned(),
    }
}

/// The run ended as recorded: the agents' requests, the notifications' results and the agents
/// each counts. How many notification requests two runs' ends take is not compared: ends that
/// wait together share one (ticket 43).
fn ends_as_recorded(case: &Value, output: &Output, requests: &[Request]) {
    let name = &case["case"];
    let asked = case["expect"]["requests"].as_array().unwrap();
    assert_eq!(
        requests.iter().filter(|request| request.agent).count(),
        asked.iter().filter(|r| r["role"] == "agent").count(),
        "{name}"
    );
    let recorded = case["expect"]["notifications"].as_array().unwrap();
    let mut results: Vec<String> = (recorded.iter())
        .map(|note| as_set(note["result"].as_str().unwrap()))
        .collect();
    let mut told: Vec<String> = (notified(requests, "result").iter())
        .map(|result| as_set(result))
        .collect();
    results.sort();
    told.sort();
    assert_eq!(told, results, "{name}");
    let counted = |usage: &str| usage.split("<duration_ms>").next().unwrap().to_owned();
    let mut usages: Vec<String> = (recorded.iter())
        .map(|note| counted(note["usage"].as_str().unwrap()))
        .collect();
    let mut told: Vec<String> = (notified(requests, "usage").iter())
        .map(|usage| counted(usage))
        .collect();
    usages.sort();
    usages.dedup();
    told.sort();
    told.dedup();
    assert_eq!(told, usages, "{name}");
    let stdout = records(output);
    assert!(stdout.iter().any(|record| record["type"] == "result"));
}

/// What the wait is for: the agents' requests have the Model, the tools and the system blocks in
/// common, up to a block the Provider is asked to cache.
fn share_a_cached_prefix(requests: &[Request]) {
    let agents: Vec<&Request> = requests.iter().filter(|request| request.agent).collect();
    for member in ["model", "tools", "system"] {
        let bodies = agents.iter().map(|agent| &agent.body[member]);
        let mut texts: Vec<String> = bodies.map(Value::to_string).collect();
        texts.dedup();
        assert_eq!(texts.len(), 1, "{member}");
    }
    let last = agents[0].body["system"].as_array().unwrap().last().unwrap();
    assert_eq!(last["cache_control"]["type"], "ephemeral");
}

/// How long the agent that waited for its sibling was held, in ms, as the run's own clock has it:
/// an entry's duration leaves the hold out. When the two requests reach the mock says less, as
/// either can be late.
fn held(agents: &[Value]) -> u64 {
    let ms = |entry: &Value, name: &str| entry[name].as_u64().unwrap();
    let waited = agents.iter().map(|entry| {
        ms(entry, "lastProgressAt") - ms(entry, "startedAt") - ms(entry, "durationMs")
    });
    waited.max().unwrap()
}

/// With no variable, and with one the comparator does not read as a number of at least 0, the
/// second agent of a prefix sends its request 5000 ms after the first, with no reply yet
/// (default, invalid-word, invalid-minus: 5020, 4993 and 4991 ms).
#[test]
fn a_sibling_without_a_reply_to_wait_for_starts_after_five_seconds() {
    std::thread::scope(|scope| {
        for name in ["default", "invalid-word", "invalid-minus"] {
            scope.spawn(move || {
                let case = case(name);
                let run = Running::start(&case, &[], &[]);
                run.await_agents(2);
                let (output, requests, agents) = run.finish_with_agents();
                let after = held(&agents);
                assert!(after >= 4_000, "{name}: after {after} ms");
                ends_as_recorded(&case, &output, &requests);
            });
        }
    });
}

/// The variable shortens the hold: 1000 and 1500ms, read by its leading digits (short, suffix:
/// 978 and 1515 ms).
#[test]
fn the_variable_sets_how_long_a_sibling_waits() {
    std::thread::scope(|scope| {
        for (name, least) in [("short", 700), ("suffix", 1_100)] {
            scope.spawn(move || {
                let case = case(name);
                let run = Running::start(&case, &[], &[]);
                run.await_agents(2);
                let (output, requests, agents) = run.finish_with_agents();
                let after = held(&agents);
                assert!((least..4_500).contains(&after), "{name}: after {after} ms");
                ends_as_recorded(&case, &output, &requests);
            });
        }
    });
}

/// With the variable at 0 both agents send at once (zero: 7 ms).
#[test]
fn a_hold_of_zero_starts_the_siblings_together() {
    let case = case("zero");
    let run = Running::start(&case, &[], &[]);
    run.await_agents(2);
    let (output, requests, agents) = run.finish_with_agents();
    let after = held(&agents);
    assert!(after < 4_000, "after {after} ms");
    ends_as_recorded(&case, &output, &requests);
}

/// The second agent waits while the first has no reply, and sends once it came (response: 166 ms
/// after the reply's first event). Its entry in the run's snapshot starts before the wait, 21 ms
/// after its call, and its duration, 176 ms, leaves the wait out.
#[test]
fn a_waiting_sibling_starts_once_the_first_agent_is_answered() {
    let case = case("response");
    let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
    run.stays_at(1);
    run.release();
    run.await_agents(2);
    let (output, requests, agents) = run.finish_with_agents();
    ends_as_recorded(&case, &output, &requests);
    agents_as_recorded(&case, &agents);
    share_a_cached_prefix(&requests);
    let waited = held(&agents);
    assert!(waited >= 2_000, "waited {waited} ms: {agents:?}");
}

/// The reply's first event releases the waiting agent, not its end (gap: 71 ms after
/// message_start, 4 s before the other events). The mock writes each event 800 ms after the one
/// before.
#[test]
fn the_replys_first_event_releases_the_waiting_sibling() {
    let case = case("gap");
    let run = Running::start(&case, &[ONLY_A_REPLY], &["--tick-ms", "800"]);
    let (_, requests) = run.finish();
    let agents: Vec<&Request> = requests.iter().filter(|r| r.agent).collect();
    let [first, second] = agents[..] else {
        panic!("{} agent requests", agents.len());
    };
    let started = first.events[0];
    let ended = *first.events.last().unwrap();
    assert!(second.at >= started, "{} before {started}", second.at);
    assert!(second.at + 2_000 < ended, "{} near {ended}", second.at);
}

/// A reply keeps its prefix warm: the two agents that come after it send together, the first
/// of them still unanswered (warm: 7 ms apart).
#[test]
fn a_warm_prefix_holds_no_agent() {
    let case = case("warm");
    let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
    run.await_agents(3);
    let (output, requests) = run.finish();
    ends_as_recorded(&case, &output, &requests);
}

/// The agent type is part of the prefix: an agent of another type sends while the first one has no
/// reply (agent-type).
#[test]
fn an_agent_of_another_type_does_not_wait() {
    let case = case("agent-type");
    let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
    run.await_agents(2);
    let (output, requests, agents) = run.finish_with_agents();
    ends_as_recorded(&case, &output, &requests);
    agents_as_recorded(&case, &agents);
}

/// What a call takes from its agent is no part of the prefix: a sibling with fewer tools waits all
/// the same (read from source: chunk-dy1shxyf.js `mi` names the pool, `Mt`, and not what
/// disallowedTools leaves of it).
#[test]
fn a_sibling_with_fewer_tools_waits_too() {
    let mut case = case("response");
    let script = &mut case["queue"][0]["toolUses"][0]["input"]["script"];
    let call = "agent('Sibling ONE: answer with one word.'";
    let narrowed = format!("{call}, {{ disallowedTools: ['Write'] }}");
    let changed = script.as_str().unwrap().replace(call, &narrowed);
    assert!(changed.contains("disallowedTools"));
    *script = json!(changed);
    let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
    run.stays_at(1);
    run.release();
    run.await_agents(2);
    let (output, requests) = run.finish();
    ends_as_recorded(&case, &output, &requests);
}

/// Two runs of one Session share the warm prefixes: the second run's agent waits for the first
/// run's (two-runs: it sent 5000 ms after its own call, 5499 ms after the first request).
#[test]
fn an_agent_waits_for_another_runs_agent_of_the_same_prefix() {
    let case = case("two-runs");
    let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
    run.stays_at(1);
    run.release();
    run.await_agents(2);
    let (output, requests) = run.finish();
    ends_as_recorded(&case, &output, &requests);
}

/// The recorded tasks of the agents, each block of a split task joined.
fn recorded_tasks(case: &Value) -> Vec<String> {
    let requests = case["expect"]["requests"].as_array().unwrap();
    (requests.iter())
        .filter(|request| request["role"] == "agent")
        .map(|request| {
            let blocks = request["taskBlocks"].as_array().unwrap();
            let tasks = blocks.iter().map(|block| block["task"].as_str().unwrap());
            tasks.collect()
        })
        .collect()
}

fn tasks(requests: &[Request]) -> Vec<String> {
    let agents = requests.iter().filter(|request| request.agent);
    agents.map(Request::task).collect()
}

/// The shared head is part of the prefix: two calls that name the same head share it (head-same),
/// calls whose heads differ (head-differ) or of which one names none (head-mixed) do not wait for
/// each other. Each agent gets its whole prompt as one task, and the snapshot tells it by what
/// comes after the head.
#[test]
fn calls_share_a_prefix_only_with_the_same_shared_head() {
    let same = case("head-same");
    let run = Running::start(&same, &[ONLY_A_REPLY], &[]);
    run.stays_at(1);
    run.release();
    run.await_agents(2);
    let (output, requests, agents) = run.finish_with_agents();
    ends_as_recorded(&same, &output, &requests);
    agents_as_recorded(&same, &agents);
    // Which of the two siblings asks first is a race between their threads; the hold lets only
    // one ask before the reply, and the tasks are the recorded ones.
    let mut told = tasks(&requests);
    let mut recorded = recorded_tasks(&same);
    told.sort();
    recorded.sort();
    assert_eq!(told, recorded);
    std::thread::scope(|scope| {
        for name in ["head-differ", "head-mixed"] {
            scope.spawn(move || {
                let case = case(name);
                let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
                run.await_agents(2);
                let (output, requests, agents) = run.finish_with_agents();
                ends_as_recorded(&case, &output, &requests);
                agents_as_recorded(&case, &agents);
                let mut told = tasks(&requests);
                let mut recorded = recorded_tasks(&case);
                told.sort();
                recorded.sort();
                assert_eq!(told, recorded, "{name}");
            });
        }
    });
}

/// The Model and the effort a call chooses are part of its prefix: a call that names another
/// Model (model: 7 ms apart) or another effort (effort: 3 ms) than its sibling does not wait for
/// it. The comparator's harness answered the other Model's request `ok`, not from its queue.
#[test]
fn calls_that_choose_another_model_or_effort_do_not_wait_for_each_other() {
    std::thread::scope(|scope| {
        for (name, later, member, chosen) in [
            ("model", "ok", "/model", "claude-sonnet-4-5"),
            ("effort", "REPLY-LATER", "/output_config/effort", "low"),
        ] {
            scope.spawn(move || {
                let mut case = case(name);
                case["queue"][3]["text"] = later.into();
                let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
                run.await_agents(2);
                let (output, requests) = run.finish();
                ends_as_recorded(&case, &output, &requests);
                let named = |request: &&Request| {
                    request.agent && request.body.pointer(member) == Some(&json!(chosen))
                };
                assert_eq!(requests.iter().filter(named).count(), 1, "{name}");
            });
        }
    });
}

/// The schema a call names is part of its prefix: two calls with one schema wait, calls with two
/// schemas do not (schema-same, schema-differ). Each agent answers with the recorded
/// StructuredOutput call.
#[test]
fn calls_share_a_prefix_only_with_the_same_schema() {
    for name in ["schema-same", "schema-differ"] {
        let case = case(name);
        let run = Running::start(&case, &[ONLY_A_REPLY], &[]);
        if name == "schema-same" {
            run.stays_at(1);
            run.release();
        }
        run.await_agents(2);
        let (output, requests, agents) = run.finish_with_agents();
        ends_as_recorded(&case, &output, &requests);
        agents_as_recorded(&case, &agents);
    }
}

/// -1, 1.5, a string, null, 2^53, Infinity, NaN and true are refused before an agent starts
/// (v-invalid: no agent request, agent_count 0). The refusal is Ryuzi's own words; it carries:
/// the option's name; a whole number of characters of 0 or more; head.length as the example;
/// that the option may be left out.
#[test]
fn a_shared_head_length_that_is_no_whole_number_of_0_or_more_is_refused() {
    let case = case("v-invalid");
    let run = Running::start(&case, &[], &[]);
    let (_, requests) = run.finish();
    assert_eq!(
        json!(requests.len()),
        case["expect"]["providerRequests"],
        "no agent asked"
    );
    let result = &notified(&requests, "result")[0];
    let messages: Vec<String> = serde_json::from_str(result).unwrap_or_else(|_| panic!("{result}"));
    let recorded = case["expect"]["notifications"][0]["result"]
        .as_str()
        .unwrap();
    let recorded: Vec<String> = serde_json::from_str(recorded).unwrap();
    assert_eq!(messages.len(), recorded.len());
    for message in &messages {
        assert_eq!(message, &messages[0]);
        assert_ne!(message, &recorded[0], "Ryuzi's own words");
        for fact in [
            "sharedHeadLength",
            "whole number of characters",
            "0 or more",
            "head.length",
            "leave the option out",
        ] {
            assert!(message.contains(fact), "{fact}: {message}");
        }
    }
    let usage = &notified(&requests, "usage")[0];
    assert!(usage.starts_with("<agent_count>0</agent_count>"), "{usage}");
}

/// The lengths at the edges start their agents, each with its whole prompt (v-edges: 0, past the
/// end, a cut surrogate pair, a blank head, a blank tail and two lengths that split). The label
/// and the preview of each are the recorded ones.
#[test]
fn every_whole_shared_head_length_starts_its_agent() {
    let case = case("v-edges");
    let run = Running::start(&case, &[], &[]);
    let (output, requests, agents) = run.finish_with_agents();
    ends_as_recorded(&case, &output, &requests);
    agents_as_recorded(&case, &agents);
    assert_eq!(tasks(&requests), recorded_tasks(&case));
}
