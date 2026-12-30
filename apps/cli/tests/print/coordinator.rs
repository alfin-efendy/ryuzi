//! Coordinator mode in print mode (F12 R65), with the packaged binary against the mock
//! Provider, replayed against fixtures/background/coordinator-print.json. A recording sets the
//! comparator's `CLAUDE_CODE_*` or `CLAUDE_*` name and keeps `.claude` folders; a run here sets
//! the `RYUZI_*` name and uses `.ryuzi` (ADR 0004, ADR 0005). The comparator's prose is compared
//! by the facts the recording lists, in Ryuzi's words (ADR 0025, ADR 0079).

use super::mock_session::{bodies, provider, workspace};
use super::worktree::{git, git_environment, path_with_git};
use super::{feed, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::OFFERED;
use serde_json::{json, Value};
use std::fs;

// The hook replays of this suite load the same file for themselves.
#[allow(clippy::duplicate_mod)]
#[path = "../common/mcp_peer.rs"]
mod mcp_peer;

/// What only a sub-agent's requests hold in their system prompt, typed or general-purpose.
const CHILD: &str = "another conversation started you";
/// The heading of the reminder that tells the coordinator what a worker can use.
const WORKERS: &str = "# workerToolsContext";
/// The tools of the recorded worker list that Ryuzi has not, and Monitor, which is the main
/// conversation's alone in Ryuzi (ADR 0092).
const NOT_A_WORKERS: [&str; 5] = ["LSP", "Monitor", "PowerShell", "REPL", "TodoWrite"];

fn fixture() -> Value {
    let text = include_str!("../../../../tests/fixtures/background/coordinator-print.json");
    serde_json::from_str(text).unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let fixture = fixture();
    let cases = fixture["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The recorded request `index` of the `conversation`, "main" or "sub-agent", counted from 0.
fn recorded<'a>(case: &'a Value, conversation: &str, index: usize) -> &'a Value {
    let requests = case["expect"]["requests"].as_array().unwrap();
    let mut of = requests
        .iter()
        .filter(|request| request["conversation"] == conversation);
    of.nth(index)
        .unwrap_or_else(|| panic!("no {conversation} request {index}"))
}

fn strings(value: &Value) -> Vec<String> {
    let items = value
        .as_array()
        .unwrap_or_else(|| panic!("no list: {value}"));
    items
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

/// The Ryuzi name of a comparator variable a recording sets (ADR 0004).
fn ryuzi_name(name: &str) -> String {
    let rest = name
        .strip_prefix("CLAUDE_CODE_")
        .or_else(|| name.strip_prefix("CLAUDE_"));
    format!("RYUZI_{}", rest.unwrap_or_else(|| panic!("{name}")))
}

/// The mock script of the recorded queue entry `entry`, number `n`.
fn script(n: usize, entry: &Value) -> String {
    let message = format!("msg_coordinator_{n}");
    match entry.get("queuedToolUse") {
        Some(call) => tool_use_script(
            &message,
            call["id"].as_str().unwrap(),
            call["name"].as_str().unwrap(),
            &call["input"].to_string(),
        ),
        None => text_script(&message, entry["text"].as_str().unwrap()),
    }
}

/// The queue of a case that launches one worker: its recorded Agent call, then the main
/// conversation's text, the worker's text once the main conversation waits, and the text of the
/// notification Turn. The comparator's one FIFO is split by conversation, so that the order of
/// the two requests after the launch does not matter.
fn launch_queue(case: &Value) -> Vec<String> {
    let main = |script: String| format!("@unless {CHILD}\n\n{script}");
    let child = text_script("msg_child", "CHILD-DONE-29");
    vec![
        script(1, &case["queue"][0]),
        main(text_script("msg_main", "MAIN-DONE-29")),
        format!("@match {CHILD}\n@hold {{gates}}/waiting\n\n{child}"),
        main(text_script("msg_note", "NOTIFIED-29")),
    ]
}

/// The recorded queue, in order, for a case that sends the main conversation's requests alone.
fn main_queue(case: &Value) -> Vec<String> {
    let entries = case["queue"].as_array().unwrap();
    let scripts = entries.iter().enumerate();
    scripts.map(|(n, entry)| script(n, entry)).collect()
}

/// The workspace of the recorded case: its permission rules and its files.
fn seeded(case: &Value) -> FreshDirs {
    let files = case["seeded"].as_object().unwrap();
    let settings: Value =
        serde_json::from_str(files[".claude/settings.local.json"].as_str().unwrap()).unwrap();
    let dirs = workspace(settings["permissions"].clone());
    for (path, text) in files {
        if path.ends_with("settings.local.json") || path == "mcp.json" || path == "more.txt" {
            continue;
        }
        let path = dirs.workspace.join(path.replace(".claude/", ".ryuzi/"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text.as_str().unwrap()).unwrap();
    }
    dirs
}

struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    dirs: FreshDirs,
}

impl Run {
    /// The requests of the `conversation`, "main" or "sub-agent", in arrival order.
    fn of(&self, conversation: &str) -> Vec<&Value> {
        let child = conversation == "sub-agent";
        let bodies = self.bodies.iter();
        bodies
            .filter(|body| body["system"].to_string().contains(CHILD) == child)
            .collect()
    }

    fn request(&self, conversation: &str, index: usize) -> &Value {
        let requests = self.of(conversation);
        requests
            .get(index)
            .unwrap_or_else(|| panic!("no {conversation} request {index}"))
    }

    /// The first main request.
    fn first(&self) -> &Value {
        self.request("main", 0)
    }

    fn record(&self, subtype: &str) -> &Value {
        let mut records = self.records.iter();
        records
            .find(|record| record["subtype"] == subtype)
            .unwrap_or_else(|| panic!("no {subtype} record"))
    }
}

/// Runs `argv` in `dirs` with the variables `env` against a mock that answers with `queue`.
fn run(dirs: FreshDirs, argv: &[String], env: &[(String, String)], queue: &[String]) -> Run {
    let mut queue = queue.to_vec();
    let gates = super::agent_gates::Gates::prepare(dirs.harness(), &mut queue);
    let mock = provider(&dirs, &[], &queue);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(env.iter().cloned())
        .envs(dirs.git_guard());
    let output = gates.run(&mut command, |command| feed(command, ""));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{stdout}");
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let records = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    Run {
        records,
        bodies: bodies(mock),
        dirs,
    }
}

/// The variables of the recorded case under their Ryuzi names, `<run>` being the harness folder.
fn variables(case: &Value, dirs: &FreshDirs) -> Vec<(String, String)> {
    let env = case["env"].as_object().unwrap();
    env.iter()
        .map(|(name, value)| {
            let value = value.as_str().unwrap();
            // A JSON value holds its paths with escaped backslashes.
            let path = |path: &std::path::Path| {
                let path = path.to_string_lossy().into_owned();
                match value.starts_with('{') {
                    true => path.replace('\\', "\\\\"),
                    false => path,
                }
            };
            let value = value
                .replace("<run>\\\\ws", &path(&dirs.workspace))
                .replace("<run>", &path(dirs.harness()));
            (ryuzi_name(name), value)
        })
        .collect()
}

/// `value` with `<run>`, the recorded run's folder, as `folder` in each of its strings.
fn localize(value: &mut Value, folder: &str) {
    match value {
        Value::String(text) => *text = text.replace("<run>", folder),
        Value::Array(items) => items.iter_mut().for_each(|item| localize(item, folder)),
        Value::Object(members) => members.values_mut().for_each(|item| localize(item, folder)),
        _ => {}
    }
}

/// Replays the recorded case with the queue `queue` gives. A type whose file names a Model is
/// given with `--agents` instead: Ryuzi ignores an agent file's Model (ADR 0066).
fn replay_with(name: &str, queue: fn(&Value) -> Vec<String>) -> Run {
    let mut case = case(name);
    let dirs = seeded(&case);
    localize(&mut case["queue"], &dirs.harness().to_string_lossy());
    let env = variables(&case, &dirs);
    let mut argv = strings(&case["argv"]);
    if case["seeded"][".claude/agents/fast29.md"].is_string() {
        fs::remove_file(dirs.workspace.join(".ryuzi/agents/fast29.md")).unwrap();
        let fast = json!({"fast29": {
            "description": "Use for quick note checks.",
            "prompt": "Check the note and answer in one line.",
            "model": "haiku",
        }});
        argv.extend(["--agents".to_owned(), fast.to_string()]);
    }
    run(dirs, &argv, &env, &queue(&case))
}

fn replay(name: &str) -> Run {
    replay_with(name, main_queue)
}

fn launched(name: &str) -> Run {
    replay_with(name, launch_queue)
}

fn tool_names(body: &Value) -> Vec<String> {
    let tools = body["tools"].as_array().unwrap();
    tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

fn tool<'a>(body: &'a Value, name: &str) -> &'a Value {
    let tools = body["tools"].as_array().unwrap();
    let found = tools.iter().find(|tool| tool["name"] == name);
    found.unwrap_or_else(|| panic!("{name} is not offered"))
}

/// The texts of the message's content.
fn texts(message: &Value) -> Vec<String> {
    match message["content"].as_str() {
        Some(text) => vec![text.to_owned()],
        None => (message["content"].as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str().map(str::to_owned))
            .collect(),
    }
}

/// What each text of the request's first message is.
fn first_message(body: &Value) -> Vec<&'static str> {
    let kind = |text: &String| match text {
        text if text.contains(WORKERS) => "workerToolsContext",
        text if text.contains("The repository as it was when this conversation started") => {
            "gitStatus"
        }
        text if text.contains("Commit and pull request attribution") => "attribution",
        text if text.starts_with("<command-") => "command tags",
        text if text.starts_with("/batch can be started by the user alone") => "delegation",
        _ => "prompt",
    };
    texts(&body["messages"][0]).iter().map(kind).collect()
}

/// The reminder of what a worker can use, if the request has one.
fn worker_reminder(body: &Value) -> Option<String> {
    texts(&body["messages"][0])
        .into_iter()
        .find(|text| text.contains(WORKERS))
}

/// The tool names the worker reminder lists, in order.
fn worker_tools(reminder: &str) -> Vec<String> {
    let lines = reminder.lines().filter_map(|line| line.strip_prefix("- "));
    lines
        .map(|line| line.split(':').next().unwrap().to_owned())
        .collect()
}

/// The tools the worker reminder of the `recorded` request lists, but for those Ryuzi's workers
/// have not.
fn recorded_workers_tools(recorded: &Value) -> Vec<String> {
    let tools = strings(&recorded["workerToolsContext"]["tools"]);
    tools
        .into_iter()
        .filter(|name| !NOT_A_WORKERS.contains(&name.as_str()))
        .collect()
}

/// Every system-role and user text of the request.
fn all_texts(body: &Value) -> String {
    let messages = body["messages"].as_array().unwrap();
    messages
        .iter()
        .flat_map(texts)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The agent types the request lists.
fn agent_types(body: &Value) -> Vec<String> {
    let text = all_texts(body);
    let Some((_, list)) = text.split_once("Agent types the Agent tool can start:\n") else {
        return Vec::new();
    };
    let list = list.split("\n\n").next().unwrap();
    let names = list.lines().filter_map(|line| line.strip_prefix("- "));
    names
        .map(|line| line.split(':').next().unwrap().to_owned())
        .collect()
}

/// The deferred tools the request announces.
fn deferred(body: &Value) -> Vec<String> {
    let text = all_texts(body);
    let Some((_, list)) = text.split_once("to load tool schemas before calling them:\n") else {
        return Vec::new();
    };
    let list = list.split("\n\n").next().unwrap();
    list.lines().map(str::to_owned).collect()
}

/// The tool_result block for `id` in the last request of the main conversation that holds one.
fn result(run: &Run, id: &str) -> (String, bool) {
    let requests = run.of("main");
    let block = requests
        .iter()
        .rev()
        .flat_map(|body| body["messages"].as_array().unwrap().iter())
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result for {id}"));
    let content = match block["content"].as_str() {
        Some(text) => text.to_owned(),
        None => block["content"][0]["text"].as_str().unwrap().to_owned(),
    };
    (content, block["is_error"] == true)
}

/// The Agent tool of `body` says what the recorded one says of types, fork and the model
/// member, and has its members.
fn assert_agent_tool(body: &Value, recorded: &Value) {
    let spec = tool(body, "Agent");
    let expected = &recorded["agentTool"];
    let properties: Vec<String> = spec["input_schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(properties, strings(&expected["properties"]));
    assert_eq!(spec["input_schema"]["required"], expected["required"]);
    let description = spec["description"].as_str().unwrap();
    assert_eq!(
        description.contains("subagent_type is required"),
        expected["typeRequired"] == true,
        "{description}"
    );
    assert_eq!(
        description.contains("\"fork\""),
        expected["namesFork"] == true,
        "{description}"
    );
    let model = spec["input_schema"]["properties"]["model"]["description"]
        .as_str()
        .unwrap_or_default();
    match expected["modelMember"].as_str() {
        Some("set only when the user asks for a Model") => {
            assert!(model.contains("only when the user asks"), "{model}")
        }
        Some("ignored: do not set it") => {
            assert!(
                model.contains("ignored") && model.contains("do not set it"),
                "{model}"
            )
        }
        Some("plain") => {
            assert!(!model.contains("only when the user asks"), "{model}");
            assert!(!model.contains("ignored"), "{model}");
        }
        other => panic!("{other:?}"),
    }
}

/// The facts of the recorded coordinator's Agent description, which every recorded variant has:
/// how to write a worker's prompt, and neither advice to do the work oneself nor to wait for a
/// worker within the call.
fn assert_agent_guidance(body: &Value) {
    let description = tool(body, "Agent")["description"].as_str().unwrap();
    for fact in [
        "colleague",
        "why",
        "ruled out",
        "short answer",
        "exact command",
        "give the question",
        "shallow",
        "not your conclusion",
    ] {
        assert!(description.contains(fact), "{fact}: {description}");
    }
    for absent in ["Do the work yourself", "run_in_background", "waits"] {
        assert!(!description.contains(absent), "{absent}: {description}");
    }
}

/// Whether the Skill tool says what the recorded one says of the coordinator's own call: that it
/// only reads, and that the work goes to a worker, or to the workers the skill's steps ask for.
fn skill_reads_only(body: &Value) -> bool {
    let description = tool(body, "Skill")["description"].as_str().unwrap();
    let facts = ["only reads", "to a worker", "divides the work among agents"];
    let said = facts.map(|fact| description.contains(fact));
    assert!(said.iter().all(|has| *has == said[0]), "{description}");
    said[0]
}

/// coordinator-print.json, base, coord and coord-off-values: the variable set to 1 offers the
/// coordinator's tools, with nothing deferred, beside the same system prompt; set to 0 it
/// changes nothing. The Agent and Skill tools say what the recorded ones say.
#[test]
fn the_coordinator_is_offered_its_tools_beside_the_same_system_prompt() {
    let base = replay("base");
    let off = replay("coord-off-values");
    let coord = replay("coord");
    for run in [&base, &off] {
        assert_eq!(tool_names(run.first()), OFFERED);
        assert_eq!(worker_reminder(run.first()), None);
        assert!(!skill_reads_only(run.first()));
    }
    let case = case("coord");
    let expected = recorded(&case, "main", 0);
    let first = coord.first();
    assert_eq!(tool_names(first), strings(&expected["toolsOffered"]));
    assert_eq!(first["system"], base.first()["system"]);
    assert_eq!(deferred(first), strings(&expected["deferredTools"]));
    assert_eq!(agent_types(first), strings(&expected["agentTypes"]));
    assert_agent_tool(first, expected);
    assert_agent_guidance(first);
    assert_eq!(
        skill_reads_only(first),
        expected["skillToolSaysReadOnly"] == true
    );
    let init = coord.record("init");
    // The comparator's init record names Agent by its old name, Task.
    let mut tools: Vec<String> = strings(&case["expect"]["records"]["initTools"])
        .into_iter()
        .map(|name| match name.as_str() {
            "Task" => "Agent".to_owned(),
            _ => name,
        })
        .collect();
    tools.sort();
    assert_eq!(strings(&init["tools"]), tools);
}

/// coordinator-print.json, coord: the first message carries what a worker can use, in the
/// recorded order, and no attribution reminder, as the coordinator has no Bash.
#[test]
fn the_first_message_tells_what_a_worker_can_use() {
    let coord = replay("coord");
    let case = case("coord");
    let expected = recorded(&case, "main", 0);
    let first = coord.first();
    assert_eq!(first_message(first), strings(&expected["firstMessage"]));
    let reminder = worker_reminder(first).expect("a worker reminder");
    assert_eq!(worker_tools(&reminder), recorded_workers_tools(expected));
    assert!(!reminder.contains("MCP"), "{reminder}");
    assert!(!reminder.contains("Use the /<name> skill"), "{reminder}");

    // Where a worker may start no sub-agent the list leaves Agent out (not recorded;
    // chunk-qtedghmz.js, `MMc`, `WL()>1`).
    let dirs = seeded(&case);
    let mut env = variables(&case, &dirs);
    env.push(("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH".to_owned(), "1".to_owned()));
    let shallow = run(dirs, &strings(&case["argv"]), &env, &main_queue(&case));
    let reminder = worker_reminder(shallow.first()).expect("a worker reminder");
    let mut tools = recorded_workers_tools(expected);
    tools.retain(|name| name != "Agent");
    assert_eq!(worker_tools(&reminder), tools);
}

/// coordinator-print.json, coord-skill, coord-noskill, coord-skill-off and coord-skill-noskill:
/// the guidance variable adds its facts to the worker reminder while the coordinator has Skill.
/// The list of a worker's tools is the same in each, also where Skill is disallowed.
#[test]
fn the_skill_guidance_variable_adds_its_facts() {
    for name in [
        "coord-skill",
        "coord-noskill",
        "coord-skill-off",
        "coord-skill-noskill",
    ] {
        let run = replay(name);
        let case = case(name);
        let expected = recorded(&case, "main", 0);
        assert_eq!(
            tool_names(run.first()),
            strings(&expected["toolsOffered"]),
            "{name}"
        );
        let reminder = worker_reminder(run.first()).expect("a worker reminder");
        assert_eq!(
            worker_tools(&reminder),
            recorded_workers_tools(expected),
            "{name}"
        );
        let guided = expected["workerToolsContext"]["skillGuidance"] == true;
        assert_eq!(guided, name == "coord-skill");
        for fact in [
            "load the skill with your Skill tool",
            "runs nothing",
            "only workers carry a skill out",
            "\"Use the /<name> skill\"",
        ] {
            assert_eq!(
                reminder.contains(fact),
                guided,
                "{name}: {fact}\n{reminder}"
            );
        }
    }
}

/// coordinator-print.json, coord-launch: the worker runs as a background sub-agent with the
/// worker's instructions, and its result reaches the coordinator as a task notification that the
/// coordinator's later request carries.
#[test]
fn a_worker_runs_in_the_background_and_its_result_reaches_the_coordinator() {
    let run = launched("coord-launch");
    let case = case("coord-launch");
    let worker = run.request("sub-agent", 0);
    let expected = recorded(&case, "sub-agent", 0);
    assert_eq!(worker["model"], expected["model"]);
    assert_eq!(tool_names(worker), strings(&expected["toolsOffered"]));
    let announced: Vec<String> = strings(&expected["deferredTools"])
        .into_iter()
        .filter(|name| name != "Monitor")
        .collect();
    assert_eq!(deferred(worker), announced);
    assert_eq!(first_message(worker), strings(&expected["firstMessage"]));
    assert_eq!(agent_types(worker), Vec::<String>::new());
    assert_agent_tool(worker, expected);
    assert_agent_guidance(worker);
    assert_eq!(
        skill_reads_only(worker),
        expected["skillToolSaysReadOnly"] == true
    );
    // The facts of the recorded worker instructions, in Ryuzi's words.
    let instructions = worker["system"][2]["text"].as_str().unwrap();
    for fact in [
        "You are a worker",
        "coordinator",
        "Other workers may be changing",
        "Do exactly what you were asked",
        "commit",
        "only the files you changed",
        "git add -A",
        "most likely meaning",
        "what you assumed",
        // A coordinator can resume a worker that ended (the comparator's chunk-p83jqspa.js):
        // it keeps what it knows, reads again only what may have changed, takes a short
        // instruction as meant, and tries a refused call again once the approval arrives.
        "more to do after you finish",
        "keep what you learned",
        "only when it may have changed",
        "short on purpose",
        "try the call again",
    ] {
        assert!(instructions.contains(fact), "{fact}: {instructions}");
    }

    let (ack, error) = result(&run, "toolu_agent29");
    assert!(!error);
    assert!(
        ack.starts_with("Async agent launched successfully."),
        "{ack}"
    );
    let told = all_texts(run.request("main", 2));
    for part in [
        "<task-notification>",
        "<status>completed</status>",
        "<result>CHILD-DONE-29</result>",
        "<tool-use-id>toolu_agent29</tool-use-id>",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
    let started = run.record("task_started");
    let recorded_start = &case["expect"]["records"]["taskStarted"][0];
    assert_eq!(started["subagent_type"], recorded_start["subagent_type"]);
    assert_eq!(started["task_type"], recorded_start["task_type"]);
    assert_eq!(run.record("task_notification")["status"], "completed");
}

/// coordinator-print.json, coord-foreground: an Agent call with run_in_background false still
/// launches in the background.
#[test]
fn a_worker_asked_for_in_the_foreground_runs_in_the_background() {
    let run = launched("coord-foreground");
    let (ack, error) = result(&run, "toolu_agent29");
    assert!(!error, "{ack}");
    assert!(
        ack.starts_with("Async agent launched successfully."),
        "{ack}"
    );
    assert_eq!(run.record("task_notification")["status"], "completed");
}

/// coordinator-print.json, coord-nested: a worker's own Agent call with run_in_background false
/// launches in the background too.
#[test]
fn a_workers_own_launch_is_a_background_launch() {
    let queue = |case: &Value| {
        let child = |script: String| format!("@match {CHILD}\n\n{script}");
        let main = |script: String| format!("@unless {CHILD}\n\n{script}");
        vec![
            script(1, &case["queue"][0]),
            main(text_script("msg_main", "MAIN-DONE-29")),
            child(script(2, &case["queue"][2])),
            child(text_script("msg_worker", "WORKER-DONE-29")),
            child(text_script("msg_inner", "WORKER-DONE-29")),
            main(text_script("msg_note", "NOTIFIED-29")),
            main(text_script("msg_more", "MORE-29")),
        ]
    };
    let run = replay_with("coord-nested", queue);
    let workers = run.of("sub-agent");
    let launched = workers.iter().map(|body| all_texts(body)).chain(
        workers
            .iter()
            .flat_map(|body| body["messages"].as_array().unwrap())
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .filter(|block| block["tool_use_id"] == "toolu_inner29")
            .map(|block| block["content"].to_string()),
    );
    let launched: Vec<String> = launched.collect();
    assert!(
        launched
            .iter()
            .any(|text| text.contains("Async agent launched successfully.")),
        "{launched:?}"
    );
}

/// coordinator-print.json, coord-no-background: with background tasks disabled the worker runs
/// within its call, and the Agent tool has no run_in_background member.
#[test]
fn with_background_tasks_disabled_a_worker_runs_within_its_call() {
    let queue = |case: &Value| {
        vec![
            script(1, &case["queue"][0]),
            text_script("msg_child", "CHILD-DONE-29"),
            text_script("msg_main", "MAIN-DONE-29"),
        ]
    };
    let run = replay_with("coord-no-background", queue);
    let case = case("coord-no-background");
    assert_agent_tool(run.first(), recorded(&case, "main", 0));
    assert_agent_guidance(run.first());
    let (handed, error) = result(&run, "toolu_agent29");
    assert!(!error, "{handed}");
    assert!(handed.contains("CHILD-DONE-29"), "{handed}");
}

/// coordinator-print.json, coord-notype, coord-general, coord-explore and coord-fork: worker is
/// the one built-in type, and every other call is refused with the recorded words.
#[test]
fn the_one_built_in_type_is_worker() {
    for name in [
        "coord-notype",
        "coord-general",
        "coord-explore",
        "coord-fork",
    ] {
        let run = replay(name);
        let case = case(name);
        let expected = &recorded(&case, "main", 1)["toolResults"][0];
        let (text, error) = result(&run, "toolu_agent29");
        assert!(error, "{name}: {text}");
        assert_eq!(text, expected["text"].as_str().unwrap(), "{name}");
        assert_eq!(run.of("sub-agent").len(), 0, "{name}");
    }
}

/// coordinator-print.json, coord-type and coord-nobuiltin: the files' agent types stand beside
/// worker, and switching the built-in types off takes worker away too.
#[test]
fn the_type_list_holds_the_files_types_and_worker() {
    let file = replay_with("coord-type", launch_queue);
    let case_file = case("coord-type");
    let expected = recorded(&case_file, "main", 0);
    assert_eq!(agent_types(file.first()), strings(&expected["agentTypes"]));
    let line = all_texts(file.first());
    assert!(line.contains("- worker: "), "{line}");
    assert!(line.contains("(Tools: *)"), "{line}");

    let none = replay("coord-nobuiltin");
    let case_none = case("coord-nobuiltin");
    let expected = recorded(&case_none, "main", 0);
    assert_eq!(tool_names(none.first()), strings(&expected["toolsOffered"]));
    assert_eq!(agent_types(none.first()), strings(&expected["agentTypes"]));
}

/// The Model family of a Model ID.
fn family(model: &Value) -> &str {
    let model = model.as_str().unwrap();
    ["opus", "sonnet", "haiku"]
        .into_iter()
        .find(|family| model.contains(family))
        .unwrap_or_else(|| panic!("{model}"))
}

/// coordinator-print.json, the model cases: RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL drops
/// the call's model in coordinator mode, and leaves the agent type's model and the sub-agent
/// Model variable; without coordinator mode it does nothing. Without the switch the worker's
/// Model follows the recorded order of R12.
#[test]
fn the_inherit_switch_drops_the_calls_model_alone() {
    for name in [
        "coord-model",
        "coord-model-force",
        "coord-type",
        "coord-type-force",
        "coord-force-type-call",
        "coord-default",
        "coord-force-default",
        "plain-model-force",
    ] {
        let run = launched(name);
        let case = case(name);
        let worker = run.request("sub-agent", 0);
        let expected = recorded(&case, "sub-agent", 0);
        assert_eq!(
            family(&worker["model"]),
            family(&expected["model"]),
            "{name}"
        );
        assert_eq!(run.first()["model"], "claude-opus-5-5", "{name}");
        assert_agent_tool(run.first(), recorded(&case, "main", 0));
    }
}

/// coordinator-print.json, coord-extra, plain-extra and coord-extra-search: the extra tools are
/// offered besides, their names trimmed; ToolSearch among them defers the rest again; without
/// coordinator mode the variable does nothing.
#[test]
fn extra_tools_join_the_coordinators() {
    let extra = replay("coord-extra");
    let case_extra = case("coord-extra");
    let expected = recorded(&case_extra, "main", 0);
    assert_eq!(
        tool_names(extra.first()),
        strings(&expected["toolsOffered"])
    );
    assert_eq!(
        first_message(extra.first()),
        strings(&expected["firstMessage"])
    );

    let plain = replay("plain-extra");
    assert_eq!(tool_names(plain.first()), OFFERED);

    let search = replay("coord-extra-search");
    let case_search = case("coord-extra-search");
    let expected = recorded(&case_search, "main", 0);
    assert_eq!(
        tool_names(search.first()),
        strings(&expected["toolsOffered"])
    );
    assert_eq!(
        deferred(search.first()),
        strings(&expected["deferredTools"])
    );
}

/// coordinator-print.json, coord-mcp and coord-mcp-extra: a server's tools are not the
/// coordinator's unless an extra tool names them. Ryuzi's sub-agents are offered no server
/// tool, so the worker reminder names no server.
#[test]
fn a_server_tool_is_the_coordinators_only_when_named() {
    for (name, offered) in [("coord-mcp", false), ("coord-mcp-extra", true)] {
        let case = case(name);
        let dirs = seeded(&case);
        let config = dirs.workspace.join("mcp.json");
        let log = dirs.harness().join("notes29.jsonl");
        let server = json!({
            "command": mcp_peer::peer(),
            "args": ["--log", log, "--name", "notes29"],
        });
        fs::write(
            &config,
            json!({"mcpServers": {"notes29": server}}).to_string(),
        )
        .unwrap();
        let mut env = variables(&case, &dirs);
        for (variable, value) in &mut env {
            if variable == "RYUZI_COORDINATOR_EXTRA_TOOLS" {
                *value = value.replace("lookup", "echo");
            }
        }
        let mut queue = main_queue(&case);
        if !offered {
            let input = r#"{"text":"n"}"#;
            let call = tool_use_script("msg_s", "toolu_s", "mcp__notes29__echo", input);
            queue.insert(0, call);
        }
        let run = run(dirs, &strings(&case["argv"]), &env, &queue);
        let tools = tool_names(run.first());
        assert_eq!(
            tools.contains(&"mcp__notes29__echo".to_owned()),
            offered,
            "{name}: {tools:?}"
        );
        let reminder = worker_reminder(run.first()).expect("a worker reminder");
        assert!(!reminder.contains("notes29"), "{reminder}");
        if !offered {
            assert_eq!(result(&run, "toolu_s"), not_here("mcp__notes29__echo"));
        }
    }
}

/// The refusal of a call of `tool`, which this conversation is not offered and hands to nobody.
fn not_here(tool: &str) -> (String, bool) {
    let text = format!(
        "<tool_use_error>Error: No such tool available: {tool}. {tool} is not among the tools \
         available here. Continue with the tools you have.</tool_use_error>"
    );
    (text, true)
}

/// coordinator-print.json, coord-direct and coord-direct-more: a tool that is a worker's is
/// refused to the coordinator, and nothing runs; a tool disabled for the Session and an unknown
/// name are refused as without coordinator mode.
#[test]
fn the_coordinator_does_no_work_itself() {
    for name in ["coord-direct", "coord-direct-more"] {
        let run = replay(name);
        let case = case(name);
        let requests = case["expect"]["requests"].as_array().unwrap();
        let results = requests
            .iter()
            .filter_map(|request| request["toolResults"].as_array())
            .flatten();
        for expected in results {
            let id = expected["tool_use_id"].as_str().unwrap();
            let tool = expected["noSuchTool"].as_str().unwrap();
            let (text, error) = result(&run, id);
            assert!(error, "{text}");
            let opening = format!("<tool_use_error>Error: No such tool available: {tool}");
            assert!(text.starts_with(&opening), "{text}");
            let rest = &text[opening.len()..];
            match expected["reason"].as_str().unwrap() {
                "coordinator hands it to a worker" => {
                    assert!(rest.contains("coordinator"), "{text}");
                    assert!(
                        rest.contains("worker") && rest.contains("Agent tool"),
                        "{text}"
                    );
                }
                "disabled for the session" => {
                    assert!(rest.contains("is disabled for this session"), "{text}")
                }
                _ => assert_eq!(rest, "</tool_use_error>"),
            }
        }
        assert!(!run.dirs.workspace.join("made.txt").exists());
    }
}

/// The coordinator is sent to a worker only for a tool the worker reminder names, and only while
/// it can start a worker: Monitor is no worker's in Ryuzi (ADR 0092), and a coordinator without
/// Agent can hand nothing over (not recorded; chunk-apeq4vjx.js, the refusal's `XA(ye,WHn)` and
/// `Vt(o,yt)`).
#[test]
fn the_coordinator_is_sent_to_a_worker_only_for_what_one_can_do() {
    let case = case("coord");
    for (disallowed, tool, input) in [
        ("", "Monitor", r#"{"command":"echo n","description":"d"}"#),
        ("Agent", "Read", r#"{"file_path":"note.txt"}"#),
    ] {
        let dirs = seeded(&case);
        let env = variables(&case, &dirs);
        let mut argv = strings(&case["argv"]);
        if !disallowed.is_empty() {
            argv.extend(["--disallowedTools", disallowed].map(str::to_owned));
        }
        let queue = [
            tool_use_script("msg_c", "toolu_c", tool, input),
            text_script("msg_done", "DONE-29"),
        ];
        let run = run(dirs, &argv, &env, &queue);
        assert_eq!(result(&run, "toolu_c"), not_here(tool));
    }
}

/// coordinator-print.json, coord-skill-call, coord-skill-fork and plain-skill-call: the
/// coordinator's own Skill call only reads: it asks no permission, names no command as run and
/// sends the instructions without their shell commands. Without coordinator mode the same skill
/// needs permission.
#[test]
fn the_coordinators_skill_call_only_reads() {
    for name in ["coord-skill-call", "coord-skill-fork"] {
        let run = replay(name);
        let case = case(name);
        let expected = recorded(&case, "main", 1);
        let skill = expected["toolResults"][0]["readOnlyLoad"].as_str().unwrap();
        let (text, error) = result(&run, "toolu_s");
        assert!(!error, "{name}: {text}");
        for fact in [skill, "to read only", "Nothing was run", "worker"] {
            assert!(text.contains(fact), "{fact}: {text}");
        }
        let sent = all_texts(run.request("main", 1));
        let recorded_text = &expected["skillText"];
        for kept in strings(&recorded_text["keeps"]) {
            assert!(sent.contains(&kept), "{kept}: {sent}");
        }
        assert_eq!(
            sent.contains("echo PREAMBLE-RAN-29"),
            recorded_text["commandTextKept"] == true,
            "{sent}"
        );
        assert_eq!(
            sent.contains("[command not run:"),
            recorded_text["shellCommandReplaced"] == true,
            "{sent}"
        );
        assert_eq!(run.record("success")["permission_denials"], json!([]));
    }
    let plain = replay("plain-skill-call");
    let (text, error) = result(&plain, "toolu_s");
    assert!(error, "{text}");
    assert!(text.starts_with("Execute skill: notes29."), "{text}");
}

/// The coordinator's Skill call under an ask or a deny rule: only a load no such rule names goes
/// unasked. In print mode nobody can be asked, so each call is refused and listed as denied (not
/// recorded; chunk-zd8df33b.js, `checkPermissions`, and chunk-apeq4vjx.js, `uzo` and `szo`: the
/// rules come before the allowance of the read-only load. The comparator reads an ask rule that
/// names a skill only behind a feature switch; Ryuzi holds one for every Skill call).
#[test]
fn a_rule_about_skills_holds_for_the_coordinator() {
    let unanswered = "Ryuzi requested permissions to use Skill, but you haven't granted it yet.";
    let denied = "Skill execution blocked by permission rules";
    for (kind, rule, opening) in [
        ("ask", "Skill", unanswered),
        ("ask", "Skill(notes29)", unanswered),
        ("deny", "Skill(notes29)", denied),
    ] {
        let mut case = case("coord-skill-call");
        let settings = json!({"permissions": {"allow": ["Read"], kind: [rule]}});
        case["seeded"][".claude/settings.local.json"] = json!(settings.to_string());
        let dirs = seeded(&case);
        let env = variables(&case, &dirs);
        let run = run(dirs, &strings(&case["argv"]), &env, &main_queue(&case));
        let (text, error) = result(&run, "toolu_s");
        assert!(error && text.starts_with(opening), "{kind} {rule}: {text}");
        let sent = all_texts(run.request("main", 1));
        assert!(!sent.contains("PREAMBLE-BEGIN"), "{kind} {rule}: {sent}");
        let denials = run.record("success")["permission_denials"].clone();
        assert_eq!(denials[0]["tool_use_id"], "toolu_s", "{kind} {rule}");
    }
}

/// A worker's own Skill call is no read-only load: the skill that declares tools needs
/// permission as without coordinator mode, and is not loaded without it.
#[test]
fn a_workers_skill_call_still_needs_permission() {
    let queue = |case: &Value| {
        let child = |script: String| format!("@match {CHILD}\n\n{script}");
        let main = |script: String| format!("@unless {CHILD}\n\n{script}");
        let launch =
            r#"{"description":"Load it","prompt":"Load notes29.","subagent_type":"worker"}"#;
        vec![
            tool_use_script("msg_agent", "toolu_agent29", "Agent", launch),
            main(text_script("msg_main", "MAIN-DONE-29")),
            child(script(2, &case["queue"][0])),
            child(text_script("msg_worker", "WORKER-DONE-29")),
            main(text_script("msg_note", "NOTIFIED-29")),
        ]
    };
    let run = replay_with("coord-skill-call", queue);
    let sent = run.request("sub-agent", 1)["messages"].to_string();
    assert!(sent.contains("Execute skill: notes29"), "{sent}");
    assert!(!sent.contains("PREAMBLE-BEGIN"), "{sent}");
}

/// coordinator-print.json, coord-batch-slash: /batch, which only the user starts, cannot run in
/// coordinator mode; its instructions are not sent.
#[test]
fn batch_cannot_run_in_coordinator_mode() {
    let run = replay("coord-batch-slash");
    let case = case("coord-batch-slash");
    let expected = recorded(&case, "main", 0);
    assert_eq!(expected["slashDelegation"]["userInvocableOnly"], true);
    assert_eq!(
        first_message(run.first()),
        ["workerToolsContext", "command tags", "delegation"]
    );
    let sent = all_texts(run.first());
    for fact in [
        "/batch can be started by the user alone",
        "cannot run in coordinator mode",
        "Skill tool",
        "Tell the user",
        "do not promise",
    ] {
        assert!(sent.contains(fact), "{fact}: {sent}");
    }
    assert!(!sent.contains("Work in three stages"), "{sent}");
}

/// The coordinator keeps the StructuredOutput tool of a `--json-schema` run, as the comparator's
/// kept set does (chunk-w4nt9t9s.js, `Lts`); not recorded.
#[test]
fn the_coordinator_keeps_the_structured_output_tool() {
    let case = case("coord");
    let dirs = seeded(&case);
    let env = variables(&case, &dirs);
    let mut argv = strings(&case["argv"]);
    let schema = json!({"type": "object", "properties": {"note": {"type": "string"}}});
    argv.extend(["--json-schema".to_owned(), schema.to_string()]);
    let queue = [
        tool_use_script(
            "msg_out",
            "toolu_out",
            "StructuredOutput",
            r#"{"note":"n"}"#,
        ),
        text_script("msg_done", "DONE-29"),
    ];
    let run = run(dirs, &argv, &env, &queue);
    assert!(tool_names(run.first()).contains(&"StructuredOutput".to_owned()));
    // An accepted call ends the run, its input as the structured output.
    let result = run.record("success");
    assert_eq!(
        result["structured_output"],
        json!({"note": "n"}),
        "{result}"
    );
}

/// The bodies of the main conversation's and the worker's first requests, without what differs
/// between two runs: the folders, the request metadata and the agent's ID.
fn comparable(run: &Run) -> Vec<String> {
    let folders = [
        run.dirs.workspace.to_string_lossy().into_owned(),
        run.dirs.harness().to_string_lossy().into_owned(),
    ];
    [run.first(), run.request("sub-agent", 0)]
        .into_iter()
        .map(|body| {
            let mut body = body.clone();
            body.as_object_mut().unwrap().remove("metadata");
            let mut text = body.to_string();
            for folder in &folders {
                let escaped = folder.replace('\\', "\\\\");
                text = text.replace(&escaped, "<folder>");
            }
            text
        })
        .collect()
}

/// A git workspace on a branch with a branch `base29` behind it, as the recorded one.
fn repository(name: &str) -> (Value, FreshDirs) {
    let case = case(name);
    let dirs = seeded(&case);
    let ws = &dirs.workspace;
    git(&dirs, ws, &["init", "-q", "-b", "main"]);
    git(&dirs, ws, &["add", "note.txt"]);
    git(&dirs, ws, &["commit", "-q", "-m", "base commit"]);
    git(&dirs, ws, &["branch", "base29"]);
    git(&dirs, ws, &["checkout", "-q", "-b", "work29"]);
    fs::write(ws.join("more.txt"), "MORE-TWENTYNINE\n").unwrap();
    git(&dirs, ws, &["add", "more.txt"]);
    git(&dirs, ws, &["commit", "-q", "-m", "work commit"]);
    (case, dirs)
}

/// The run of the recorded case in its repository, with git on PATH: without it Ryuzi would
/// tell nothing of the repository, whatever the variables name.
fn in_repository(name: &str) -> Run {
    let (case, dirs) = repository(name);
    let mut env = variables(&case, &dirs);
    let git = git_environment(&dirs).into_iter();
    env.extend(git.map(|(name, value)| (name.to_owned(), value)));
    env.push(("PATH".to_owned(), path_with_git()));
    run(dirs, &strings(&case["argv"]), &env, &launch_queue(&case))
}

/// The recorded case `name` sets one variable and differs from repo-base in no request and no
/// file: so does Ryuzi's run of it. A commit's ID holds its time, so the log lines' IDs are
/// left out of the comparison.
fn assert_no_effect(name: &str) {
    let base = in_repository("repo-base");
    let set = in_repository(name);
    let case = case(name);
    assert_eq!(case["env"].as_object().unwrap().len(), 2, "{name}");
    assert_eq!(
        first_message(set.first()),
        strings(&recorded(&case, "main", 0)["firstMessage"])
    );
    assert_eq!(
        tool_names(set.first()),
        strings(&recorded(&case, "main", 0)["toolsOffered"])
    );
    let scrubbed = |run: &Run| -> Vec<String> {
        comparable(run)
            .into_iter()
            .map(|body| without_commits(&body))
            .collect()
    };
    assert_eq!(scrubbed(&set), scrubbed(&base), "{name}");
    let listing = |run: &Run| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&run.dirs.workspace)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(listing(&set), listing(&base), "{name}");
}

/// `text`, a request body as JSON, with each commit's short ID left out of its log line.
fn without_commits(text: &str) -> String {
    let mut text = text.to_owned();
    for subject in ["base commit", "work commit"] {
        while let Some(end) = text.find(&format!(" {subject}")) {
            let start = text[..end].rfind("\\n").map_or(0, |at| at + 2);
            text.replace_range(
                start..end + 1 + subject.len(),
                subject.split(' ').next().unwrap(),
            );
        }
    }
    text
}

#[test]
fn base_ref_has_no_effect_in_coordinator_mode() {
    assert_no_effect("repo-base-ref");
}

#[test]
fn base_refs_has_no_effect_in_coordinator_mode() {
    assert_no_effect("repo-base-refs");
}

#[test]
fn repo_checkouts_has_no_effect_in_coordinator_mode() {
    assert_no_effect("repo-checkouts");
}

#[test]
fn stage_file_root_has_no_effect_in_coordinator_mode() {
    assert_no_effect("repo-stage-root");
}
