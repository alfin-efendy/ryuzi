//! `resumeFromRunId` in print mode, with the packaged binary against the mock Provider: the
//! replay of fixtures/background/workflow-resume-print.json (F12 R66, ticket 54). Which agents
//! run again, what the run returns, its journal, snapshot and log line, its notification and the
//! refusals.
//!
//! As in the recording, one queue answers the requests in order, each script waits before its
//! first agent() call, and a PreToolUse hook puts the generated run ID into the calls that resume,
//! which no queued reply can name. The mock routes each queued reply: a reply of the main
//! conversation to a request that offers Workflow, an agent's to one that does not and whose task
//! is its call's, so that neither the wait nor the timers of parallel() decide which request takes
//! which reply. Ryuzi's hook also could name TaskStop's Task ID, which the recording could not:
//! the replay leaves it as recorded, and the stop-then-resume test is Ryuzi's own, read from the
//! source (chunk-8d7sd4x9.js `X`) and not measured.
//!
//! Names, numbers, status words, the result, the log line and the schema's refusal follow the
//! recording word for word. Prose the Model is sent is Ryuzi's own (ADR 0025 as amended by ADR
//! 0079): it is compared by the facts it carries, listed beside each test.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::mock_session::{provider, workspace};
use super::worktree::{git, git_environment, path_with_git};
use super::{forward, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::FreshDirs;

/// How long a test waits for what it expects.
const PATIENCE: Duration = Duration::from_secs(120);

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

fn case(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-resume-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["case"] == name);
    let mut case = found.unwrap_or_else(|| panic!("no case {name}")).clone();
    case["agents"] = json!(agent_replies(name));
    case
}

/// The queued replies of the recorded case `name` that an agent's request takes, numbered from 0,
/// each with the task of the call it is for: the recording's one queue holds them among the main
/// conversation's, in the order its requests arrived. The three replies before the last one of
/// `replay`, which no agent asks for, are left to the main conversation.
fn agent_replies(name: &str) -> &'static [(usize, &'static str)] {
    match name {
        "refusals" => &[],
        "replay" => &[
            (2, "ONE"),
            (3, "TWO"),
            (4, "THREE"),
            (11, "TWO-EDITED"),
            (12, "THREE"),
            (15, "ONE-EDITED"),
            (16, "TWO-EDITED"),
            (17, "THREE"),
        ],
        "failed" | "failed-once" => &[
            (2, "ONE"),
            (3, "TWO"),
            (4, "THREE"),
            (7, "TWO"),
            (8, "THREE"),
        ],
        "slots-direct" => &[
            (2, "LEFT"),
            (3, "MIDDLE"),
            (4, "RIGHT"),
            (7, "MIDDLE-EDITED"),
            (8, "RIGHT"),
        ],
        "slots" => &[
            (2, "LEFT"),
            (3, "MIDDLE"),
            (4, "RIGHT"),
            (5, "LAST"),
            (8, "MIDDLE-EDITED"),
            (9, "RIGHT"),
            (10, "LAST"),
        ],
        // The resumes are refused: AFTER of the first run takes the first reply the recording
        // holds for AFTER, which it gave the resumed run, and the second stays.
        "stopped" => &[(4, "HELD"), (5, "QUICK"), (8, "AFTER"), (9, "AFTER")],
        "by-path" => &[(2, "ONE"), (3, "TWO"), (4, "THREE"), (7, "THREE-EDITED")],
        "sessions" => &[(2, "ONE"), (3, "TWO"), (4, "THREE")],
        "ceiling" => &[(2, "HELD"), (3, "QUICK"), (6, "HELD"), (7, "AFTER")],
        other => panic!("no agent replies listed for {other}"),
    }
}

/// A PreToolUse hook that gives a call the input its template holds, when there is one for its
/// ID: `__RUN__` is the run ID of this Session's first launch, `__OTHER__` that of another
/// Session of the project, and `__PATH__` the first launch's saved script, which the hook edits
/// first.
const HOOK: &str = r#"input=$(cat)
id=$(printf '%s' "$input" | grep -o '"tool_use_id": *"[^"]*' | head -n 1 | sed 's/.*"//')
template="$(dirname "$0")/$id.input"
[ -f "$template" ] || exit 0
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
own=$(cygpath -u "$transcript")
first() { grep -o "\"$1\":\"[^\"]*" "$2" | head -n 1 | sed 's/^[^:]*:"//'; }
run=$(first runId "$own")
script=$(first scriptPath "$own")
if grep -q __PATH__ "$template"; then
  sed -i "s/'THREE'/'THREE-EDITED'/" "$(cygpath -u "$(printf '%s' "$script" | sed 's/\\\\/\\/g')")"
fi
other=
for file in "$(dirname "$own")"/*.jsonl; do
  if [ "$file" != "$own" ]; then
    found=$(first runId "$file")
    [ -n "$found" ] && other=$found
  fi
done
updated=$(sed -e "s/__RUN__/$run/" -e "s/__OTHER__/$other/" \
  -e "s|__PATH__|$(printf '%s' "$script" | sed 's/\\/\\\\/g')|" "$template")
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":%s}}' "$updated"
"#;

/// The file whose creation lets go the replies held at `name`.
fn gate(dirs: &FreshDirs, name: &str) -> PathBuf {
    dirs.harness().join(name)
}

/// The directives that send the queued reply `n` of `case` to the requests it is for: the main
/// conversation's to a request that offers Workflow, an agent's to one that does not and, where
/// the case names the call, whose task is that call's. The Turn's requests hold every prompt in
/// the script of a Workflow call, so an agent's reply says what the Turn's lacks; its task ends the
/// frame's text, so that its closing quote tells MIDDLE from MIDDLE-EDITED.
fn routes(case: &Value, n: usize) -> Vec<String> {
    let agents = case["agents"].as_array().unwrap();
    let Some(agent) = agents.iter().find(|agent| agent[0] == n) else {
        return vec![format!("@match {OFFERS_WORKFLOW}")];
    };
    let mut routes = vec![format!("@unless {OFFERS_WORKFLOW}")];
    if let Some(task) = agent[1].as_str() {
        routes.push(format!(r#"@match The task:\n  {task}""#));
    }
    routes
}

/// The queued reply `entry` as the mock takes it, for the requests `head` names. A reply the
/// recording held for the rest of the run waits at the gate `held`.
fn script(dirs: &FreshDirs, n: usize, entry: &Value, mut head: Vec<String>) -> String {
    let message = format!("msg_resume{n}");
    let body = if let Some(text) = entry["text"].as_str() {
        text_script(&message, text)
    } else if let Some(call) = entry.get("toolUse") {
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        tool_use_script(&message, id, name, &call["input"].to_string())
    } else {
        head.push(format!("@status {}", entry["status"].as_u64().unwrap()));
        return format!(
            "{}\n\n{}",
            head.join("\n"),
            text_script(&message, "refused")
        );
    };
    match entry["heldMs"].as_u64() {
        Some(ms) if ms >= 30_000 => {
            head.push(format!("@hold {}", gate(dirs, "held").to_string_lossy()))
        }
        Some(ms) => head.push(format!("@delay {ms}")),
        None => {}
    }
    format!("{}\n\n{body}", head.join("\n"))
}

/// The case's queued replies as the mock takes them, those of its `agents` routed to the requests
/// of their calls and the others to the main conversation's. The Turn's request after a launch
/// and the first agent's one leave within a script's wait of each other, and the agents of
/// parallel() start 400 to 800 ms apart by their timers, so which request reaches the mock first
/// is not known.
fn scripts(dirs: &FreshDirs, case: &Value) -> Vec<String> {
    let queue = case["queue"].as_array().unwrap();
    (queue.iter().enumerate())
        .map(|(n, entry)| script(dirs, n, entry, routes(case, n)))
        .collect()
}

/// Writes the hook and, for each call that resumes, the input it gets; gives the settings that
/// configure the hook.
fn hook(dirs: &FreshDirs, queue: &[Value]) -> Value {
    let hook = dirs.harness().join("fill.sh");
    fs::write(&hook, HOOK).unwrap();
    for call in queue.iter().filter_map(|entry| entry.get("toolUse")) {
        let mut input = call["input"].clone();
        let Some(mode) = input["description"].as_str().map(str::to_owned) else {
            continue;
        };
        input["resumeFromRunId"] = match mode.as_str() {
            "resume-other" => json!("__OTHER__"),
            _ => json!("__RUN__"),
        };
        if mode == "resume-path" {
            input.as_object_mut().unwrap().remove("script");
            input["scriptPath"] = json!("__PATH__");
        }
        let template = dirs
            .harness()
            .join(format!("{}.input", call["id"].as_str().unwrap()));
        fs::write(template, input.to_string()).unwrap();
    }
    let command = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
    json!({"hooks": {"PreToolUse": [{"matcher": "Workflow|TaskStop", "hooks": [command]}]}})
}

/// A recorded case ready to launch: its directories, its mock and its environment.
struct Stage {
    case: Value,
    dirs: FreshDirs,
    mock: MockProvider,
    /// Variables of the launches besides the case's.
    envs: Vec<(&'static str, String)>,
}

/// The variable of print mode's wait ceiling.
const CEILING: &str = "RYUZI_PRINT_BG_WAIT_CEILING_MS";

/// The running binary, killed should the test fail.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One finished launch: its stream-json records.
type Records = Vec<Value>;

impl Stage {
    fn new(case: Value) -> Stage {
        let dirs = workspace(case["localSettings"]["permissions"].clone());
        let queue = case["queue"].as_array().unwrap().clone();
        let settings = hook(&dirs, &queue);
        fs::write(
            dirs.dir("config").join("settings.json"),
            settings.to_string(),
        )
        .unwrap();
        let mock = provider(&dirs, &[], &scripts(&dirs, &case));
        let envs = Vec::new();
        Stage {
            case,
            dirs,
            mock,
            envs,
        }
    }

    /// Starts the recorded launch `n`, `{sid}` naming the Session `session`.
    fn start(&self, n: usize, session: &str) -> Running {
        let argv: Vec<String> = (self.case["launches"][n]["argv"].as_array().unwrap().iter())
            .map(|arg| arg.as_str().unwrap().replace("{sid}", session))
            .collect();
        let mut command: Command = self.dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", self.mock.base_url())
            .envs(self.dirs.git_guard())
            .envs(self.envs.iter().cloned());
        // The comparator's variables under Ryuzi's names (ADR 0004).
        for (name, value) in self.case["env"].as_object().unwrap() {
            let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
            // The recorded wait ceiling is short to stop the first launch. A later one has to end by
            // itself, which can take longer than that on a loaded machine.
            if n == 0 || name != CEILING {
                command.env(name, value.as_str().unwrap());
            }
        }
        let output = |name: &str| fs::File::create(self.dirs.harness().join(name)).unwrap();
        command
            .stdin(Stdio::null())
            .stdout(output("stdout"))
            .stderr(output("stderr"));
        Running(command.spawn().expect("launch the packaged binary"))
    }

    /// Waits for `running` to succeed: its records and what it wrote on stderr.
    fn finish(&self, mut running: Running) -> (Records, String) {
        let status = self.awaited("the launch's end", || running.0.try_wait().unwrap());
        let read = |name: &str| fs::read_to_string(self.dirs.harness().join(name)).unwrap();
        assert_eq!(status.code(), Some(0), "{}", read("stderr"));
        let records = (read("stdout").lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (records, read("stderr"))
    }

    fn awaited<T>(&self, what: &str, mut found: impl FnMut() -> Option<T>) -> T {
        let started = Instant::now();
        loop {
            if let Some(found) = found() {
                return found;
            }
            assert!(started.elapsed() < PATIENCE, "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The bodies of the requests so far, in order.
    fn bodies(&self) -> Vec<Value> {
        (self.mock.log().iter())
            .map(|record| serde_json::from_str::<Value>(&record.to_text()).unwrap())
            .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
            .map(|record| serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap())
            .collect()
    }

    /// Runs every recorded launch, each after the one before ended.
    fn play(self) -> Played {
        let mut launches = Vec::new();
        let mut session = String::new();
        for n in 0..self.case["launches"].as_array().unwrap().len() {
            let running = self.start(n, &session);
            let (records, stderr) = self.finish(running);
            // Only the launch that print mode's wait ceiling ends writes there.
            if self.case["case"] != "ceiling" || n > 0 {
                assert_eq!(stderr, "", "launch {n}");
            }
            if n == 0 {
                session = records[0]["session_id"].as_str().unwrap().to_owned();
            }
            launches.push(records);
        }
        Played {
            bodies: self.bodies(),
            case: self.case,
            launches,
            _dirs: self.dirs,
            _mock: self.mock,
        }
    }
}

/// A case that ran.
struct Played {
    case: Value,
    launches: Vec<Records>,
    bodies: Vec<Value>,
    _dirs: FreshDirs,
    _mock: MockProvider,
}

/// What one Workflow or TaskStop call of a run came to.
#[derive(Default, Debug)]
struct Call {
    id: String,
    /// The tasks of the agent requests after it and before the next such call.
    tasks: Vec<String>,
    is_error: bool,
    result: String,
    /// The texts of its run's notification.
    note: Option<String>,
}

/// The text of a message's or a block's content.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => (blocks.iter())
            .filter_map(|block| block["text"].as_str())
            .collect(),
        _ => String::new(),
    }
}

/// The content of `tag` in the notification `note`.
fn tag<'a>(note: &'a str, tag: &str) -> Option<&'a str> {
    let (_, rest) = note.split_once(&format!("<{tag}>"))?;
    Some(rest.split_once(&format!("</{tag}>"))?.0)
}

impl Played {
    fn calls(&self) -> Vec<Call> {
        let mut calls: Vec<Call> = Vec::new();
        let mut answered: BTreeMap<String, ()> = BTreeMap::new();
        for body in &self.bodies {
            let messages = body["messages"].as_array().unwrap();
            if !body.to_string().contains(OFFERS_WORKFLOW) {
                let content = &messages[0]["content"];
                let framed = match content {
                    Value::Array(blocks) => text_of(&blocks.last().unwrap()["text"]),
                    content => text_of(content),
                };
                let task = framed.rsplit('\n').next().unwrap().trim().to_owned();
                if let Some(call) = calls.last_mut() {
                    call.tasks.push(task);
                }
                continue;
            }
            for message in messages {
                let blocks = match &message["content"] {
                    Value::Array(blocks) => blocks.clone(),
                    content => vec![json!({"type": "text", "text": content})],
                };
                for block in &blocks {
                    let named = block["name"] == "Workflow" || block["name"] == "TaskStop";
                    let id = block["id"].as_str().unwrap_or_default();
                    if block["type"] == "tool_use" && named && !calls.iter().any(|c| c.id == id) {
                        calls.push(Call {
                            id: id.to_owned(),
                            ..Call::default()
                        });
                    }
                    if block["type"] == "tool_result" {
                        let id = block["tool_use_id"].as_str().unwrap();
                        let call = calls.iter_mut().find(|call| call.id == id);
                        if let Some(call) = call.filter(|_| !answered.contains_key(id)) {
                            answered.insert(id.to_owned(), ());
                            call.is_error = block["is_error"] == true;
                            call.result = text_of(&block["content"]);
                        }
                    }
                    let text = block["text"].as_str().unwrap_or_default();
                    for note in text.split("<task-notification>").skip(1) {
                        let note = note.split("</task-notification>").next().unwrap();
                        let call = calls
                            .iter_mut()
                            .find(|call| tag(note, "tool-use-id") == Some(call.id.as_str()));
                        if let Some(call) = call {
                            call.note.get_or_insert_with(|| note.to_owned());
                        }
                    }
                }
            }
        }
        calls
    }

    /// The `tool_use_result` of each launch, in order.
    fn launched(&self) -> Vec<&Value> {
        (self.launches.iter().flatten())
            .filter_map(|record| record.get("tool_use_result"))
            .filter(|used| used["runId"].is_string())
            .collect()
    }

    /// The folder of the Session that launched first.
    fn session(&self) -> PathBuf {
        let folder = PathBuf::from(self.launched()[0]["transcriptDir"].as_str().unwrap());
        folder.ancestors().nth(3).unwrap().to_owned()
    }

    fn run(&self) -> &str {
        self.launched()[0]["runId"].as_str().unwrap()
    }

    fn journal(&self) -> Vec<Value> {
        let file = (self.session().join("subagents").join("workflows"))
            .join(self.run())
            .join("journal.jsonl");
        (fs::read_to_string(file).unwrap().lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn snapshot(&self) -> Value {
        let file = (self.session().join("workflows")).join(format!("{}.json", self.run()));
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    /// Each call asked the agents the recording asked, gave its result's error mark, and each
    /// run's notification told the recorded status, summary, result and counts. Calls of one
    /// step may run at once, so their tasks are compared as a set.
    fn assert_calls(&self) -> Vec<Call> {
        let calls = self.calls();
        let recorded = self.case["expect"]["calls"].as_array().unwrap();
        assert_eq!(calls.len(), recorded.len(), "{calls:?}");
        for (call, recorded) in calls.iter().zip(recorded) {
            let id = &call.id;
            assert_eq!(*id, recorded["id"].as_str().unwrap());
            let mut tasks = call.tasks.clone();
            let mut expected: Vec<String> = (recorded["agentTasks"].as_array().unwrap().iter())
                .map(|task| task.as_str().unwrap().to_owned())
                .collect();
            tasks.sort();
            expected.sort();
            assert_eq!(tasks, expected, "{id}: {}", call.result);
            if recorded["tool"] != "TaskStop" {
                assert_eq!(
                    call.is_error,
                    recorded["isError"] == true,
                    "{id}: {}",
                    call.result
                );
            }
            let Some(told) = recorded.get("notification") else {
                assert_eq!(call.note, None, "{id}");
                continue;
            };
            let note = call
                .note
                .as_deref()
                .unwrap_or_else(|| panic!("{id}: no note"));
            for name in ["status", "summary", "result"] {
                let told = told[name].as_str();
                let told = told.map(|told| told.replace("{runId}", self.run()));
                assert_eq!(tag(note, name), told.as_deref(), "{id} {name}");
            }
            // The notice of a run that did not finish counts nothing.
            let Some(usage) = told["usage"].as_str() else {
                assert_eq!(tag(note, "usage"), None, "{id}");
                continue;
            };
            for name in [
                "agent_count",
                "agents_done",
                "agents_error",
                "agents_empty_result",
                "subagent_tokens",
                "tool_uses",
            ] {
                assert_eq!(tag(note, name), tag(usage, name), "{id} {name}");
            }
        }
        calls
    }

    /// The journal holds the recorded lines: for each replay key, the label of the call that
    /// started under it and its lines' types and results in order. Calls that run at once
    /// answer in either order, so the keys are compared as a set; the keys and agent IDs are
    /// this run's.
    fn assert_journal(&self) {
        let journal = self.journal();
        let recorded = self.case["expect"]["journal"].as_array().unwrap();
        let shape = |entries: &[Value]| -> Vec<String> {
            let mut keys: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
            for entry in entries {
                let lines = keys.entry(entry["key"].as_str().unwrap_or_default());
                let lines = lines.or_default();
                lines.push(json!([
                    entry["type"],
                    entry.get("label"),
                    entry.get("result")
                ]));
            }
            let mut keys: Vec<String> = (keys.into_values())
                .map(|lines| json!(lines).to_string())
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(shape(&journal), shape(recorded));
    }

    /// The last run's snapshot holds the recorded log lines and progress entries: the members
    /// of each in the recorded order but for the effort that Ryuzi alone keeps (ADR 0098), and what
    /// they say but the times and the agents' IDs.
    fn assert_snapshot(&self) {
        let snapshot = self.snapshot();
        let recorded = &self.case["expect"]["snapshot"];
        for name in ["status", "agentCount", "totalTokens", "logs"] {
            assert_eq!(snapshot[name], recorded[name], "{name}");
        }
        let entries = snapshot["workflowProgress"].as_array().unwrap();
        let expected = recorded["workflowProgress"].as_array().unwrap();
        assert_eq!(entries.len(), expected.len());
        for (entry, expected) in entries.iter().zip(expected) {
            let members = |entry: &Value| -> Vec<String> {
                let members = entry.as_object().unwrap().keys();
                members
                    .filter(|name| !name.starts_with("lastTool") && *name != "effort")
                    .cloned()
                    .collect()
            };
            assert_eq!(members(entry), members(expected));
            for name in ["type", "index", "label", "state", "cached", "resultPreview"] {
                assert_eq!(entry[name], expected[name], "{name}: {entry}");
            }
        }
    }

    /// Every launch names the one run, its transcripts and its script, each by a Task of its own.
    fn assert_one_run(&self) {
        let launched = self.launched();
        let recorded = self.case["expect"]["launches"].as_array().unwrap();
        assert_eq!(launched.len(), recorded.len());
        for used in &launched {
            for name in ["runId", "scriptPath", "transcriptDir", "workflowName"] {
                assert_eq!(used[name], launched[0][name], "{name}");
            }
        }
        let mut tasks: Vec<&str> = (launched.iter())
            .map(|used| used["taskId"].as_str().unwrap())
            .collect();
        tasks.sort();
        tasks.dedup();
        assert_eq!(tasks.len(), launched.len(), "a Task for each launch");
    }
}

fn played(name: &str) -> Played {
    let played = Stage::new(case(name)).play();
    played.assert_calls();
    played.assert_one_run();
    played.assert_journal();
    played.assert_snapshot();
    played
}

/// The Turn's request after a launch and the run's first agent's one reach the mock in either
/// order: the script waits before its first agent() call, but a Turn that stalls longer lets the
/// agent's request in first. Each takes the replies of its own conversation, the agent's the one
/// the recording gave its agent. The mock handed its replies out by arrival: the agent took the
/// Turn's reply after the launch, and the Turn the agent's (gate flake: mock replies by arrival
/// while sub-agents run).
#[test]
fn a_resume_mock_answers_each_request_whichever_arrives_first() {
    let case = case("replay");
    let dirs = workspace(case["localSettings"]["permissions"].clone());
    let scripts = scripts(&dirs, &case);
    // The Turn's first request took the Workflow call.
    let mock = provider(&dirs, &[], &scripts[1..]);
    let call = json!({"type": "tool_use", "id": "toolu_01", "name": "Workflow", "input": {}});
    let result = json!({"type": "tool_result", "tool_use_id": "toolu_01", "content": "Launched"});
    let launch = json!([
        {"role": "user", "content": "Run it."},
        {"role": "assistant", "content": [call]},
        {"role": "user", "content": [result]},
    ]);
    // The agent's first request reaches the mock before the Turn's.
    let agent = mock.send(asked("ONE"));
    let turn = mock.ask(launch);
    assert_eq!(
        [turn, agent.answer()],
        [(200, "LAUNCHED".to_owned()), (200, "a1".to_owned())]
    );
}

/// What the mock answers the agents of the recorded case `name` when their requests reach it in
/// the order `order`, one at a time, the held reply's gate open: the first text of each answer,
/// told apart by a space.
fn answers(name: &str, order: &[&str]) -> String {
    let case = case(name);
    let dirs = workspace(case["localSettings"]["permissions"].clone());
    fs::write(gate(&dirs, "held"), "").unwrap();
    let mock = provider(&dirs, &[], &scripts(&dirs, &case));
    let texts: Vec<String> = (order.iter()).map(|task| mock.ask(asked(task)).1).collect();
    texts.join(" ")
}

/// The first request of an agent whose task is `task`: the task ends its frame's text.
fn asked(task: &str) -> Value {
    let framed = format!("[Workflow task] A script computed it. The task:\n  {task}");
    json!([{"role": "user", "content": framed}])
}

/// Agents that run at once start 400 to 800 ms apart by the script's timers, and a stall changes
/// who asks first. Each takes the reply the recording gave its own call, in whichever order the
/// requests reach the mock: LEFT, MIDDLE and RIGHT of parallel(), and the held HELD beside the
/// quick QUICK. The mock handed its replies out by arrival: the last asked LEFT took the first
/// reply, and QUICK took the reply held for HELD (gate flake: mock replies by arrival while
/// sub-agents run).
#[test]
fn a_resume_mock_answers_each_agent_its_own_reply_whichever_asks_first() {
    let slots = answers("slots", &["RIGHT", "MIDDLE", "LEFT", "LAST"]);
    // MIDDLE is part of MIDDLE-EDITED, whose reply is another one.
    let edited = answers("slots", &["MIDDLE-EDITED", "MIDDLE"]);
    let held = answers("ceiling", &["QUICK", "HELD"]);
    assert_eq!(
        [slots, edited, held],
        ["a3 a2 a1 a4", "b1 a2", "quick held"]
    );
}

/// A run resumed unchanged, then after a comment and its description changed, asks no agent; after
/// its second prompt changed, the second and third; after its first, all three; and back at its
/// first script none again, as the journal still holds those results. A resumed run's note tells
/// how many saved results it was given, and from which call on the calls ran anew.
#[test]
fn a_resumed_run_takes_saved_results_up_to_the_first_changed_prompt() {
    let played = played("replay");
    let calls = played.calls();
    let notes: Vec<&str> = (calls.iter())
        .map(|call| tag(call.note.as_deref().unwrap(), "diagnostics").unwrap())
        .collect();
    let run = played.run();
    let journal = (played.session().join("subagents").join("workflows"))
        .join(run)
        .join("journal.jsonl");
    let script = played.launched()[0]["scriptPath"].as_str().unwrap();
    // Facts of each note: the journal, and the call that runs it again from the saved script.
    for note in &notes {
        for fact in [&*journal.to_string_lossy(), script, "resumeFromRunId", run] {
            assert!(note.contains(fact), "{fact}: {note}");
        }
    }
    // Facts of the launch's result: the same call, when it serves, and that a saved result may
    // be empty.
    for fact in [
        &*format!("Workflow({{scriptPath: \"{script}\", resumeFromRunId: \"{run}\"}})"),
        "args",
        "failed",
        "changed",
        "never started",
        "empty",
        "journal.jsonl",
    ] {
        assert!(
            calls[0].result.contains(fact),
            "{fact}: {}",
            calls[0].result
        );
    }
    // Facts of the count, from the recorded note of each resume: how many results were given
    // of those saved, and the first call that ran anew.
    assert!(!notes[0].contains("Resumed run"), "{}", notes[0]);
    let recorded = played.case["expect"]["calls"].as_array().unwrap();
    for (note, recorded) in notes.iter().zip(recorded).skip(1) {
        let line = recorded["notification"]["diagnostics"].as_str().unwrap();
        let line = line.lines().next().unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        let at = words.iter().position(|word| *word == "of").unwrap();
        let count = format!("{} of the {} saved results", words[at - 1], words[at + 3]);
        assert!(note.contains(&count), "{count}: {note}");
        match line.split_once(" Call ") {
            Some((_, miss)) => {
                let call = format!("Call {} ", miss.split_whitespace().next().unwrap());
                assert!(note.contains(&call), "{call}: {note}");
            }
            None => assert!(!note.contains("every call after it"), "{note}"),
        }
    }
}

/// A call that failed runs again with every call after it; its result and theirs are what the
/// next resume gives.
#[test]
fn a_failed_call_and_the_calls_after_it_run_again() {
    played("failed");
}

/// The log line of a resume says that the call it went on from failed.
#[test]
fn a_resume_logs_that_a_failed_call_left_no_result() {
    played("failed-once");
}

/// A changed slot of parallel() runs again with every call after it, also the slot after it whose
/// own prompt is unchanged.
#[test]
fn a_changed_parallel_slot_and_the_calls_after_it_run_again() {
    played("slots");
    played("slots-direct");
}

/// An edit of the saved script, run by its scriptPath, runs only the changed call again.
#[test]
fn an_edited_saved_script_is_resumed_by_its_path() {
    let played = played("by-path");
    let script = played.launched()[0]["scriptPath"].as_str().unwrap();
    assert!(fs::read_to_string(script)
        .unwrap()
        .contains("'THREE-EDITED'"));
}

/// A run stopped while a call's agent had not answered: the call runs again alone, the finished
/// call after it comes from the journal, and the call that never started runs.
#[test]
fn a_started_call_runs_again_without_ending_the_reuse() {
    played("ceiling");
}

/// The Session whose process ended before its run did tells the Model of that run once: before the
/// prompt it is reopened with, in no request of its own, and not again when it is reopened once
/// more (ticket 99 AC3; the recording has the first reopening). The note is Ryuzi's own
/// words; its recorded facts: the call that resumes the run and which results it takes over.
#[test]
fn a_reopened_session_tells_once_of_a_run_that_did_not_finish() {
    let mut case = case("ceiling");
    let queue = case["queue"].as_array_mut().unwrap();
    queue.truncate(4);
    for text in ["TOLD", "AGAIN"] {
        queue.push(json!({ "text": text }));
    }
    let launches = case["launches"].as_array_mut().unwrap();
    launches.push(launches[1].clone());
    let played = Stage::new(case).play();
    let bodies: Vec<&Value> = (played.bodies.iter())
        .filter(|body| body.to_string().contains(OFFERS_WORKFLOW))
        .collect();
    assert_eq!(bodies.len(), 4, "the launch's two and one for each prompt");
    let notices = |body: &Value| -> Vec<String> {
        let messages = body["messages"].as_array().unwrap().iter();
        let texts = messages.flat_map(|message| match &message["content"] {
            Value::Array(blocks) => blocks.clone(),
            content => vec![json!({"type": "text", "text": content})],
        });
        texts
            .filter_map(|block| block["text"].as_str().map(str::to_owned))
            .filter(|text| text.contains("<task-notification>") || text == "Resume the run.")
            .collect()
    };
    assert_eq!(notices(bodies[1]), [""; 0]);
    let told = notices(bodies[2]);
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[1], "Resume the run.");
    let note = &told[0];
    let used = played.launched()[0];
    assert_eq!(tag(note, "task-id"), used["taskId"].as_str());
    assert_eq!(tag(note, "tool-use-id"), Some("toolu_01"));
    assert_eq!(tag(note, "status"), Some("stopped"));
    let guidance = tag(note, "note").unwrap();
    let script = used["scriptPath"].as_str().unwrap();
    for fact in [
        script,
        played.run(),
        "resumeFromRunId",
        "same args",
        "saved",
    ] {
        assert!(guidance.contains(fact), "{fact}: {guidance}");
    }
    let mut later = told.clone();
    later.push("Resume the run.".to_owned());
    assert_eq!(notices(bodies[3]), later, "nothing new but the prompt");
}

/// A Session reopened with --resume may resume its run; another Session of the project may not.
/// Facts of the refusal: the run, no journal in this session, nothing to resume.
#[test]
fn only_the_runs_own_session_resumes_it() {
    let stage = Stage::new(case("sessions"));
    let played = stage.play();
    let calls = played.assert_calls();
    let refusal = &calls[2].result;
    for fact in [played.run(), "journal", "session", "nothing to resume"] {
        assert!(refusal.contains(fact), "{fact}: {refusal}");
    }
    assert_eq!(played.launched().len(), 2);
}

/// A malformed ID fails the schema in the recorded words; a well-formed ID no run of the Session
/// has is refused. Facts of that refusal: the run, no journal in this session, nothing to
/// resume, and where its agents' transcripts would be.
#[test]
fn a_malformed_or_unknown_run_is_refused_without_a_launch() {
    let played = Stage::new(case("refusals")).play();
    let calls = played.assert_calls();
    let recorded = played.case["expect"]["calls"].as_array().unwrap();
    for n in [0, 1, 2, 4] {
        assert_eq!(calls[n].result, recorded[n]["result"].as_str().unwrap());
    }
    for n in [3, 5] {
        let refusal = &calls[n].result;
        for fact in [
            "wf_zzzzzzzz-zzz",
            "journal",
            "session",
            "nothing to resume",
            "agent-<id>.jsonl",
        ] {
            assert!(refusal.contains(fact), "{fact}: {refusal}");
        }
    }
    assert!(played.launched().is_empty());
}

/// A running run is refused, and goes on to its end. Facts of the refusal: the run, its Task,
/// that it has not ended, TaskStop with that ID, and that the resume comes after.
#[test]
fn a_running_run_is_refused_naming_task_stop_and_its_task() {
    let stage = Stage::new(case("stopped"));
    let running = stage.start(0, "");
    // The held agent answers once both resumes of the recording were refused.
    stage.awaited("both refusals", || {
        let bodies = stage.bodies();
        let second = |body: &Value| {
            let text = body.to_string();
            text.contains(OFFERS_WORKFLOW) && text.contains(r#""tool_use_id":"toolu_06""#)
        };
        bodies.iter().any(second).then_some(())
    });
    fs::write(gate(&stage.dirs, "held"), "").unwrap();
    let (records, stderr) = stage.finish(running);
    assert_eq!(stderr, "");
    let played = Played {
        bodies: stage.bodies(),
        case: stage.case,
        launches: vec![records],
        _dirs: stage.dirs,
        _mock: stage.mock,
    };
    let calls = played.calls();
    let task = played.launched()[0]["taskId"].as_str().unwrap();
    for n in [1, 3] {
        let refusal = &calls[n].result;
        assert!(calls[n].is_error, "{refusal}");
        for fact in [
            played.run(),
            task,
            "running",
            &format!("TaskStop with task_id \"{task}\""),
            "resume",
        ] {
            assert!(refusal.contains(fact), "{fact}: {refusal}");
        }
    }
    assert_eq!(played.launched().len(), 1);
    let note = calls[0].note.as_deref().expect("the run's end");
    let recorded = &played.case["expect"]["calls"][0]["notification"];
    assert_eq!(tag(note, "result"), recorded["result"].as_str());
}

/// TaskStop, then resume: the stopped run is resumed under its ID once it exited. The call that
/// was held runs again, the finished one comes from the journal.
#[test]
fn a_run_stopped_by_task_stop_is_resumed() {
    let script = "export const meta = { name: 'held', description: 'Held run' };\n\
                  await new Promise((done) => setTimeout(done, 1500));\n\
                  const later = (p) => new Promise((done) => setTimeout(done, 700))\
                  .then(() => agent(p));\n\
                  return await parallel([() => agent('HELD'), () => later('QUICK')]);\n";
    let call = |id: &str, name: &str, input: Value| json!({"toolUse": {"id": id, "name": name, "input": input}});
    let mut stop = call("toolu_stop", "TaskStop", json!({"task_id": "fill"}));
    stop["heldMs"] = json!(5000);
    // The pause lets the stopped run's thread end before the resume.
    let mut again = call(
        "toolu_again",
        "Workflow",
        json!({"script": script, "description": "resume"}),
    );
    again["heldMs"] = json!(1000);
    let queue = json!([
        call("toolu_run", "Workflow", json!({"script": script})),
        call("toolu_search", "ToolSearch", json!({"query": "select:TaskStop"})),
        stop,
        {"heldMs": 60000, "text": "never"},
        {"text": "quick"},
        again,
        {"text": "RESUMED"},
        {"text": "b-held"},
        {"text": "END"},
    ]);
    let stage = Stage::new(json!({
        "case": "task-stop",
        "launches": case("replay")["launches"],
        "env": case("replay")["env"],
        "localSettings": {"permissions": {"allow": ["Workflow", "TaskStop"]}},
        "queue": queue,
        "agents": [[3, "HELD"], [4, "QUICK"], [7, "HELD"]],
    }));
    // TaskStop's ID, which this hook can name.
    let fill = r#"{"task_id":"__TASK__"}"#;
    fs::write(stage.dirs.harness().join("toolu_stop.input"), fill).unwrap();
    let hook = stage.dirs.harness().join("fill.sh");
    let task = "task=$(first taskId \"$own\")\nupdated=$(sed -e \"s/__TASK__/$task/\" ";
    let with_task = HOOK.replace("updated=$(sed ", task);
    fs::write(hook, with_task).unwrap();

    let played = stage.play();
    let calls = played.calls();
    assert!(!calls[1].is_error, "{}", calls[1].result);
    assert!(!calls[2].is_error, "{}", calls[2].result);
    let launched = played.launched();
    assert_eq!(launched.len(), 2);
    assert_eq!(launched[1]["runId"], launched[0]["runId"]);
    assert_ne!(launched[1]["taskId"], launched[0]["taskId"]);
    assert_eq!(calls[2].tasks, ["HELD"]);
    let note = calls[2].note.as_deref().expect("the resumed run's end");
    assert_eq!(tag(note, "result"), Some(r#"["b-held","quick"]"#));
}

/// A run told within a Turn and resumed in that same Turn still has its agent counted in the
/// Session's usage: every request the mock got is counted once.
#[test]
fn a_run_resumed_in_the_turn_that_was_told_of_its_end_keeps_its_usage_counted() {
    let script = "export const meta = { name: 'once', description: 'Once' };\n\
                  await new Promise((done) => setTimeout(done, 1500));\n\
                  return await agent('ONE');\n";
    let call = |id: &str, name: &str, input: Value| json!({"toolUse": {"id": id, "name": name, "input": input}});
    // The run ends while this reply is held, so the next request tells it within the Turn.
    let mut wait = call(
        "toolu_wait",
        "ToolSearch",
        json!({"query": "select:TaskStop"}),
    );
    wait["heldMs"] = json!(5000);
    let queue = json!([
        call("toolu_run", "Workflow", json!({"script": script})),
        wait,
        {"text": "a1"},
        call("toolu_again", "Workflow", json!({"script": script, "description": "resume"})),
        {"text": "RESUMED"},
        {"text": "END"},
    ]);
    let played = Stage::new(json!({
        "case": "within",
        "launches": case("replay")["launches"],
        "env": case("replay")["env"],
        "localSettings": {"permissions": {"allow": ["Workflow"]}},
        "queue": queue,
        "agents": [[2, "ONE"]],
    }))
    .play();
    let calls = played.calls();
    assert!(
        calls[0].note.is_some() && calls[1].note.is_some(),
        "{calls:?}"
    );
    let result = (played.launches[0].iter())
        .rfind(|record| record["type"] == "result")
        .expect("a result");
    let counted: u64 = (result["modelUsage"].as_object().unwrap().values())
        .map(|usage| usage["outputTokens"].as_u64().unwrap())
        .sum();
    assert_eq!(counted, 5 * played.bodies.len() as u64, "{result}");
}

/// A call that runs anew in a resumed run asks for its effort again, and the metadata of its new
/// agent tells it as the first one's does (ADR 0097).
#[test]
fn a_call_that_runs_anew_asks_for_its_effort_again() {
    let script = |prompt: &str| {
        format!(
            "export const meta = {{ name: 'levels', description: 'Levels' }};
             await new Promise((done) => setTimeout(done, 1500));
             await agent('ONE', {{ effort: 'low' }});
             return await agent('{prompt}', {{ effort: 'low' }});
"
        )
    };
    let call =
        |id: &str, input: Value| json!({"toolUse": {"id": id, "name": "Workflow", "input": input}});
    let queue = json!([
        call("toolu_run", json!({"script": script("TWO")})),
        {"text": "LAUNCHED"},
        {"text": "a1"},
        {"text": "a2"},
        call(
            "toolu_again",
            json!({"script": script("TWO-EDITED"), "description": "resume"}),
        ),
        {"text": "RESUMED"},
        {"text": "b2"},
        {"text": "END"},
    ]);
    let played = Stage::new(json!({
        "case": "levels",
        "launches": case("replay")["launches"],
        "env": case("replay")["env"],
        "localSettings": {"permissions": {"allow": ["Workflow"]}},
        "queue": queue,
        "agents": [[2, "ONE"], [3, "TWO"], [6, "TWO-EDITED"]],
    }))
    .play();
    let calls = played.calls();
    assert_eq!(calls[1].tasks, ["TWO-EDITED"], "{calls:?}");
    let sent: Vec<&Value> = (played.bodies.iter())
        .filter(|body| !body.to_string().contains(OFFERS_WORKFLOW))
        .map(|body| &body["output_config"]["effort"])
        .collect();
    assert_eq!(sent, ["low"; 3]);
    let launched = played.launched();
    let folder = launched[0]["transcriptDir"].as_str().unwrap();
    let told: Vec<Value> = (fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".meta.json"))
        .map(|path| serde_json::from_str::<Value>(&fs::read_to_string(path).unwrap()).unwrap())
        .map(|meta| meta["effort"].clone())
        .collect();
    assert_eq!(told, ["low"; 3]);
}

/// A run that failed after its call is resumed with the script fixed: the call comes from the
/// journal. Facts of the failed run's recovery note: the call that resumes it from its saved
/// script, with its args, and where its agents' transcripts are.
#[test]
fn a_failed_runs_note_names_the_call_that_resumes_it() {
    let script = |after: &str| {
        format!(
            "export const meta = {{ name: 'mend', description: 'Mend' }};\n\
             await new Promise((done) => setTimeout(done, 1500));\n\
             const a = await agent('ONE');\n{after};\n"
        )
    };
    let call =
        |id: &str, input: Value| json!({"toolUse": {"id": id, "name": "Workflow", "input": input}});
    let queue = json!([
        call(
            "toolu_run",
            json!({"script": script("throw new Error('boom')"), "args": {"n": 1}}),
        ),
        {"text": "LAUNCHED"},
        {"text": "a1"},
        call(
            "toolu_again",
            json!({"script": script("return a"), "args": {"n": 1}, "description": "resume"}),
        ),
        {"text": "RESUMED"},
        {"text": "END"},
    ]);
    let played = Stage::new(json!({
        "case": "mend",
        "launches": case("replay")["launches"],
        "env": case("replay")["env"],
        "localSettings": {"permissions": {"allow": ["Workflow"]}},
        "queue": queue,
        "agents": [[2, "ONE"]],
    }))
    .play();
    let calls = played.calls();
    let launched = played.launched();
    let file = launched[0]["scriptPath"].as_str().unwrap();
    let folder = launched[0]["transcriptDir"].as_str().unwrap();
    let run = played.run();
    let resume =
        format!("Workflow({{scriptPath: '{file}', resumeFromRunId: '{run}', args: {{\"n\":1}}}})");
    let note = calls[0].note.as_deref().expect("the failed run's end");
    let recovery = tag(note, "recovery").expect("a recovery note");
    for fact in [&*resume, folder] {
        assert!(recovery.contains(fact), "{fact}: {recovery}");
    }
    assert_eq!(calls[1].tasks, Vec::<String>::new());
    let note = calls[1].note.as_deref().expect("the resumed run's end");
    assert_eq!(tag(note, "result"), Some("\"a1\""));
    let diagnostics = tag(note, "diagnostics").expect("diagnostics");
    for fact in [&*resume, "1 of the 1 saved result"] {
        assert!(diagnostics.contains(fact), "{fact}: {diagnostics}");
    }
}

/// An isolated call whose agent left its worktree kept runs again after an edit: it enters that
/// worktree again, where the earlier attempt's file still is (read from the source,
/// chunk-dy1shxyf.js `ie?.isolation` and the worktree's `existed`; not measured).
#[test]
fn a_resumed_isolated_call_enters_its_kept_worktree() {
    let script = |prompt: &str| {
        format!(
            "export const meta = {{ name: 'iso', description: 'Isolated' }};\n\
             await new Promise((done) => setTimeout(done, 1500));\n\
             return await agent('{prompt}', {{ isolation: 'worktree' }});\n"
        )
    };
    let call = |id: &str, name: &str, input: Value| json!({"toolUse": {"id": id, "name": name, "input": input}});
    let write =
        |id: &str, file: &str| call(id, "Write", json!({"file_path": file, "content": "kept\n"}));
    let queue = json!([
        call("toolu_run", "Workflow", json!({"script": script("WRITE")})),
        {"text": "LAUNCHED"},
        write("toolu_one", "one.txt"),
        {"text": "a1"},
        call(
            "toolu_again",
            "Workflow",
            json!({"script": script("WRITE-AGAIN"), "description": "resume"}),
        ),
        {"text": "RESUMED"},
        write("toolu_two", "two.txt"),
        {"text": "b1"},
        {"text": "END"},
    ]);
    let mut stage = Stage::new(json!({
        "case": "isolated",
        "launches": case("replay")["launches"],
        "env": case("replay")["env"],
        "localSettings": {"permissions": {"allow": ["Workflow", "Write"]}},
        "queue": queue,
        "agents": [[2, null], [3, null], [6, null], [7, null]],
    }));
    stage.envs = git_environment(&stage.dirs);
    stage.envs.push(("PATH", path_with_git()));
    let workspace = stage.dirs.workspace.clone();
    git(&stage.dirs, &workspace, &["init", "-q", "-b", "main"]);
    git(&stage.dirs, &workspace, &["add", "-A"]);
    git(&stage.dirs, &workspace, &["commit", "-q", "-m", "first"]);

    let played = stage.play();
    let calls = played.calls();
    let note = calls[1].note.as_deref().expect("the resumed run's end");
    assert_eq!(tag(note, "result"), Some("\"b1\""), "{note}");
    let worktree = (workspace.join(".ryuzi").join("worktrees")).join(format!("{}-1", played.run()));
    for file in ["one.txt", "two.txt"] {
        assert!(worktree.join(file).is_file(), "{file}");
    }
}

/// An isolated agent that print mode's wait ceiling stopped leaves its worktree locked for the
/// process that ended. The run resumed in the reopened Session enters that worktree again, so
/// the call that only started runs to its end (read from the source, chunk-nxp9v23a.js: an
/// existing worktree is entered, and a lock whose process ended is taken over; not measured).
#[test]
fn an_isolated_call_the_ceiling_stopped_runs_again_in_its_worktree() {
    let script = "export const meta = { name: 'iso', description: 'Isolated' };\n\
                  await new Promise((done) => setTimeout(done, 1500));\n\
                  return await agent('WRITE', { isolation: 'worktree' });\n";
    let call = |id: &str, name: &str, input: Value| json!({"toolUse": {"id": id, "name": name, "input": input}});
    let queue = json!([
        call("toolu_run", "Workflow", json!({"script": script})),
        {"text": "LAUNCHED"},
        {"heldMs": 60000, "text": "never"},
        call(
            "toolu_again",
            "Workflow",
            json!({"script": script, "description": "resume"}),
        ),
        {"text": "RESUMED"},
        call("toolu_two", "Write", json!({"file_path": "two.txt", "content": "kept\n"})),
        {"text": "b1"},
        {"text": "END"},
    ]);
    let recorded = case("ceiling");
    let mut stage = Stage::new(json!({
        "case": "ceiling",
        "launches": recorded["launches"],
        "env": recorded["env"],
        "localSettings": {"permissions": {"allow": ["Workflow", "Write"]}},
        "queue": queue,
        "agents": [[2, null], [5, null], [6, null]],
    }));
    stage.envs = git_environment(&stage.dirs);
    stage.envs.push(("PATH", path_with_git()));
    let workspace = stage.dirs.workspace.clone();
    git(&stage.dirs, &workspace, &["init", "-q", "-b", "main"]);
    git(&stage.dirs, &workspace, &["add", "-A"]);
    git(&stage.dirs, &workspace, &["commit", "-q", "-m", "first"]);

    let played = stage.play();
    let calls = played.calls();
    let note = calls[1].note.as_deref().expect("the resumed run's end");
    assert_eq!(tag(note, "result"), Some("\"b1\""), "{note}");
    let worktree = (workspace.join(".ryuzi").join("worktrees")).join(format!("{}-1", played.run()));
    assert!(worktree.join("two.txt").is_file());
}
