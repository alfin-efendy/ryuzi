//! A Workflow script's agent() calls with isolation "worktree" or "remote" in print mode, with
//! the packaged binary against the mock Provider and a real git: the replay of
//! fixtures/background/workflow-isolation-print.json (F12 R66, ticket 50). Each case compares the
//! requests, the tool results, the notification, the stream records and the repository the run
//! left. The comparator's spellings become Ryuzi's by ADR 0087 as amended for agents (the folder
//! `.ryuzi/worktrees`, the lock reasons and the base file) and ADR 0005.
//!
//! The mock routes each queued reply: a reply of the main conversation to a request that offers
//! Workflow, an agent's to one that does not. The scripts are the recorded ones. Prose the Model
//! is sent is Ryuzi's own (ADR 0025 as amended by ADR 0079): it is compared by the facts it
//! carries, listed beside each test; paths, branches, lock reasons, error names and counts follow
//! the recording.

use std::fs;
use std::path::Path;
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

use super::workflow_agents::NOT_WRITTEN;
use super::workflow_journal::without_effort;
use super::worktree::{git, git_environment, ours, path_with_git};
use super::worktree_tools::repository;
use super::{forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};

#[path = "workflow_isolation/interrupt.rs"]
mod interrupt;

/// How long a test waits for what it expects of a run.
const PATIENCE: Duration = Duration::from_secs(90);

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

fn case(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-isolation-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// A recorded text as Ryuzi spells it (ADR 0087, ADR 0005).
fn ryuzi(recorded: &str) -> String {
    ours(recorded).replace("claude agent ", "ryuzi agent ")
}

/// A recorded value with each of its texts and member names as Ryuzi spells them.
fn ryuzi_value(recorded: &Value) -> Value {
    match recorded {
        Value::String(text) => Value::String(ryuzi(text)),
        Value::Array(items) => items.iter().map(ryuzi_value).collect(),
        Value::Object(members) => Value::Object(
            (members.iter())
                .map(|(name, value)| (ryuzi(name), ryuzi_value(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The recorded replies as the mock's scripts, in order: the Workflow call, the end of its Turn,
/// the agents' replies and the notification Turn's two, held as long as recorded.
fn replies(case: &Value) -> Vec<String> {
    let entries = case["queue"].as_array().unwrap();
    let script = |(index, entry): (usize, &Value)| {
        let message = format!("msg_50_{index}");
        let script = match entry.get("toolUse") {
            Some(call) => tool_use_script(
                &message,
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&message, entry["text"].as_str().unwrap()),
        };
        let route = match index < 2 || index >= entries.len() - 2 {
            true => "@match",
            false => "@unless",
        };
        let delay =
            (entry["heldMs"].as_u64()).map_or_else(String::new, |ms| format!("\n@delay {ms}"));
        format!("{route} {OFFERS_WORKFLOW}{delay}\n\n{script}")
    };
    entries.iter().enumerate().map(script).collect()
}

/// A run under way: its directories, the repository's commit, its mock and the binary.
struct Running {
    dirs: FreshDirs,
    head: Option<String>,
    mock: Option<MockProvider>,
    child: Option<Child>,
    pid: u32,
    started: Instant,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Running {
    /// Starts the recorded `case` with the mock's scripts `queue` and the variables `envs`
    /// besides the recorded ones, in a repository when the case prepares one. A reply held on
    /// `{gate}` waits until [`Running::release`].
    fn start(case: &Value, queue: &[String], envs: &[(&str, &str)]) -> Running {
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let empty = case["prepare"]
            .as_str()
            .unwrap()
            .contains("in no git repository");
        let head = (!empty).then(|| repository(&dirs, &[])["head"].clone());
        let mut mock_args = Vec::new();
        for (n, script) in queue.iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            let gate = dirs.harness().join("gate").display().to_string();
            fs::write(&file, script.replace("{gate}", &gate)).unwrap();
            mock_args.push("--queue-events".to_owned());
            mock_args.push(file.to_string_lossy().into_owned());
        }
        let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &mock_args);
        let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
            .map(|arg| arg.as_str().unwrap())
            .collect();
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("PATH", path_with_git())
            .envs(git_environment(&dirs));
        // The comparator's variables under Ryuzi's names (ADR 0004).
        for (name, value) in case["env"].as_object().unwrap() {
            let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
            command.env(name, value.as_str().unwrap());
        }
        command.envs(envs.iter().copied());
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the packaged binary");
        Running {
            pid: child.id(),
            dirs,
            head,
            mock: Some(mock),
            child: Some(child),
            started: Instant::now(),
        }
    }

    /// Releases the replies held on `{gate}`.
    fn release(&self) {
        fs::write(self.dirs.harness().join("gate"), "").unwrap();
    }

    /// Waits until the mock got `n` requests of agents, and gives their bodies.
    fn agents(&self, n: usize) -> Vec<Value> {
        loop {
            let log = self.mock.as_ref().unwrap().log();
            let log: Vec<Value> = (log.iter())
                .map(|record| serde_json::from_str(&record.to_text()).unwrap())
                .collect();
            let agents: Vec<Value> = bodies(&log).into_iter().filter(agent).collect();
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

    fn finish(mut self) -> Finished {
        let output = self.child.take().unwrap().wait_with_output().unwrap();
        let log: Vec<Value> = (self.mock.take().unwrap().finish_log().iter())
            .map(|record| serde_json::from_str(&record.to_text()).unwrap())
            .collect();
        assert_eq!(self.dirs.ssh_log(), "", "git tried ssh");
        Finished {
            output,
            bodies: bodies(&log),
            run: self,
        }
    }

    /// `text` with the run's paths, commit, process id, run ID and agent IDs written as the
    /// recording's placeholders.
    fn norm(&self, text: &str) -> String {
        let ws = self.dirs.workspace.to_string_lossy().into_owned();
        let slash = forward(&self.dirs.workspace);
        let posix = format!("/{}{}", slash[..1].to_ascii_lowercase(), &slash[2..]);
        let mut text = text
            .replace(&ws, "{ws}")
            .replace(&slash, "{wsSlash}")
            .replace(&posix, "{wsPosix}")
            .replace(&self.dirs.workspace_in_bash_tmp(), "{wsPosix}")
            .replace(&format!("(pid {})", self.pid), "(pid {pid})");
        if let Some(head) = &self.head {
            text = text.replace(head, "{head}").replace(&head[..7], "{head7}");
        }
        let run = regex::Regex::new(r"wf_[0-9a-f]{8}-[0-9a-f]{3}").unwrap();
        let text = run.replace_all(&text, "{runId}").into_owned();
        let agent = regex::Regex::new(r"\ba[0-9a-f]{16}\b").unwrap();
        agent.replace_all(&text, "{agentId}").into_owned()
    }

    /// What git says about the workspace now, in the recording's form, or nothing without a
    /// repository.
    fn repository(&self) -> Value {
        let (dirs, ws) = (&self.dirs, &self.dirs.workspace);
        if self.head.is_none() {
            assert!(!ws.join(".ryuzi/worktrees").exists(), "a worktree");
            return Value::Null;
        }
        let lines = |dir: &Path, args: &[&str]| -> Vec<String> {
            let out = git(dirs, dir, args);
            out.lines().map(|line| self.norm(line)).collect()
        };
        let listed = git(dirs, ws, &["worktree", "list", "--porcelain"]);
        let listed: Vec<Vec<String>> = (listed.trim_end().split("\n\n"))
            .map(|block| block.lines().map(|line| self.norm(line)).collect())
            .collect();
        let status = ["status", "--porcelain", "--untracked-files=all"];
        let mut kept = serde_json::Map::new();
        let folders = ws.join(".ryuzi/worktrees");
        for entry in fs::read_dir(&folders).into_iter().flatten() {
            let folder = entry.unwrap().path();
            let name = folder.file_name().unwrap().to_string_lossy().into_owned();
            let mut files: Vec<String> = fs::read_dir(&folder)
                .unwrap()
                .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|file| file != ".git")
                .collect();
            files.sort();
            let mut found = json!({"files": files, "status": lines(&folder, &status)});
            let admin = ws.join(".git/worktrees").join(&name);
            for file in ["locked", "RYUZI_BASE"] {
                if let Ok(text) = fs::read_to_string(admin.join(file)) {
                    found[file] = json!(self.norm(&text));
                }
            }
            if let Ok(text) = fs::read_to_string(folder.join("note.txt")) {
                found["note.txt"] = json!(text);
            }
            kept.insert(self.norm(&name), found);
        }
        json!({
            "worktrees": listed,
            "branches": lines(ws, &["branch", "--list", "--format=%(refname:short)"]),
            "status": lines(ws, &status),
            "kept": kept,
        })
    }
}

struct Finished {
    output: Output,
    bodies: Vec<Value>,
    run: Running,
}

/// The bodies of the Model requests in the mock's log, in the order they came.
fn bodies(log: &[Value]) -> Vec<Value> {
    (log.iter())
        .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
        .map(|record| serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap())
        .collect()
}

/// Whether an agent sent the request: an agent's request does not offer Workflow.
fn agent(body: &Value) -> bool {
    let tools = body["tools"].as_array().into_iter().flatten();
    !tools.into_iter().any(|tool| tool["name"] == "Workflow")
}

/// The texts of a request's messages, in order.
fn texts(body: &Value) -> Vec<String> {
    let mut texts = Vec::new();
    for message in body["messages"].as_array().unwrap() {
        match &message["content"] {
            Value::String(text) => texts.push(text.clone()),
            content => texts.extend(
                (content.as_array().into_iter().flatten())
                    .filter_map(|block| block["text"].as_str().map(str::to_owned)),
            ),
        }
    }
    texts
}

/// An agent's framed task and what follows it, split at the line of three dashes: the task's
/// lines without their two-space indent, and the rest.
fn task(body: &Value) -> (String, Option<String>) {
    let framed = (texts(body).into_iter())
        .find(|text| text.starts_with("[Workflow task]"))
        .expect("a framed task");
    let (_, task) = framed.split_once(":\n").unwrap();
    let (task, note) = match task.split_once("\n\n---\n") {
        Some((task, note)) => (task, Some(note.to_owned())),
        None => (task, None),
    };
    let lines: Vec<&str> = task.split('\n').map(|line| &line[2..]).collect();
    (lines.join("\n"), note)
}

/// The text of the tool result a request's messages end with.
fn tool_result(body: &Value) -> (String, String) {
    let messages = body["messages"].as_array().unwrap();
    let blocks = messages.iter().filter_map(|m| m["content"].as_array());
    let result = (blocks.flatten())
        .rfind(|block| block["type"] == "tool_result")
        .expect("a tool result");
    let text = match &result["content"] {
        Value::String(text) => text.clone(),
        content => (content.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    };
    (result["tool_use_id"].as_str().unwrap().to_owned(), text)
}

/// The text between `<name>` and `</name>` in `text`.
fn tag<'a>(text: &'a str, name: &str) -> &'a str {
    let rest = text.split_once(&format!("<{name}>")).map(|(_, rest)| rest);
    let inner = rest.and_then(|rest| rest.split_once(&format!("</{name}>")));
    inner.unwrap_or_else(|| panic!("no {name} in {text}")).0
}

/// A notification's usage without its duration.
fn counts(usage: &str) -> &str {
    usage.split("<duration_ms>").next().unwrap()
}

/// The recorded requests of the agents, or of the main conversation.
fn recorded_requests<'a>(case: &'a Value, role: &str) -> Vec<&'a Value> {
    (case["expect"]["requests"].as_array().unwrap().iter())
        .filter(|request| request["role"] == role)
        .collect()
}

/// The run's notification, as its Turn's first request ends with it: the last request of the
/// main conversation that carries one.
fn notification(finished: &Finished) -> String {
    (finished.bodies.iter().filter(|body| !agent(body)))
        .filter_map(|body| texts(body).pop())
        .find(|text| text.contains("<task-notification>"))
        .expect("a notification")
}

/// The run wrote the recorded record kinds, but for those Ryuzi does not write yet.
fn check_records(case: &Value, finished: &Finished) {
    let stdout = std::str::from_utf8(&finished.output.stdout).unwrap();
    let kinds: Vec<String> = (stdout.lines())
        .map(|line| {
            let record: Value = serde_json::from_str(line).unwrap();
            let kind = record["type"].as_str().unwrap();
            match record["subtype"].as_str() {
                Some(subtype) => format!("{kind}/{subtype}"),
                None => kind.to_owned(),
            }
        })
        .collect();
    let recorded: Vec<&str> = (case["expect"]["stdoutSequence"].as_array().unwrap().iter())
        .map(|kind| kind.as_str().unwrap())
        .filter(|kind| !NOT_WRITTEN.contains(kind))
        .collect();
    assert_eq!(kinds, recorded, "{}", case["case"]);
}

/// Each text of `value` changed by `change`.
fn each_text(value: &Value, change: &dyn Fn(&str) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(change(text)),
        Value::Array(items) => items.iter().map(|item| each_text(item, change)).collect(),
        Value::Object(members) => Value::Object(
            (members.iter())
                .map(|(name, value)| (name.clone(), each_text(value, change)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn read_json(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

/// What the run left about its workflow's agents in the Session's folder, in the form of the
/// recording's `records`: the journal, each agent's metadata and the working directories its
/// transcript rows name, and the snapshot's progress rows. Agents are named in the order of
/// their worktrees, those of one worktree as the journal started them.
fn session_records(finished: &Finished) -> Value {
    let stdout = std::str::from_utf8(&finished.output.stdout).unwrap();
    let launch = (stdout.lines())
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find_map(|record| record.get("tool_use_result").cloned())
        .expect("the launch's result");
    let folder = Path::new(launch["transcriptDir"].as_str().unwrap());
    let session = folder.ancestors().nth(3).unwrap();
    let session_id = session.file_name().unwrap().to_string_lossy();
    let run = launch["runId"].as_str().unwrap();
    let journal = fs::read_to_string(folder.join("journal.jsonl")).unwrap();
    let journal: Vec<Value> = (journal.lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut agents: Vec<(String, Value)> = (journal.iter())
        .filter(|entry| entry["type"] == "started")
        .map(|entry| {
            let id = entry["agentId"].as_str().unwrap().to_owned();
            let meta = fs::read_to_string(folder.join(format!("agent-{id}.meta.json")));
            let meta = without_effort(&meta.expect("the agent's metadata"), "medium");
            (id, serde_json::from_str(&meta).unwrap())
        })
        .collect();
    agents.sort_by_key(|(_, meta)| meta["worktreePath"].to_string());
    let named = |text: &str| {
        let mut text = text.replace(&*session_id, "{sessionId}");
        for (n, (id, _)) in agents.iter().enumerate() {
            text = text.replace(id, &format!("{{agent{}}}", n + 1));
        }
        finished.run.norm(&text)
    };
    let written: Vec<Value> = (agents.iter())
        .map(|(id, meta)| {
            let transcript = fs::read_to_string(folder.join(format!("agent-{id}.jsonl")));
            let mut cwds: Vec<Value> = Vec::new();
            for row in transcript.expect("a transcript").lines() {
                let row: Value = serde_json::from_str(row).unwrap();
                if let Some(cwd) = row.get("cwd") {
                    if !cwds.contains(cwd) {
                        cwds.push(cwd.clone());
                    }
                }
            }
            json!({"agentId": id, "meta": meta, "transcriptCwd": cwds})
        })
        .collect();
    let snapshot = read_json(&session.join("workflows").join(format!("{run}.json")));
    let mut rows = snapshot["workflowProgress"].clone();
    for row in rows.as_array_mut().unwrap() {
        let row = row.as_object_mut().unwrap();
        for (name, member) in row.iter_mut().filter(|(_, member)| member.is_u64()) {
            match name.as_str() {
                "queuedAt" | "startedAt" | "lastProgressAt" => *member = json!("{epochMs}"),
                "durationMs" => *member = json!("{durationMs}"),
                _ => {}
            }
        }
        // Ryuzi alone keeps an agent's effort (ADR 0098).
        row.shift_remove("effort");
        // Ryuzi's rows have no summary of the last tool call (ticket 47).
        assert!(!row.contains_key("lastToolSummary"));
    }
    let records = json!({"journal": journal, "agents": written, "progress": rows});
    each_text(&records, &named)
}

/// What a row tells of an agent's replies. Ryuzi's snapshot takes them when an attempt ends, so
/// the row of an agent that was stopped after a reply lacks them, isolated or not (ticket 47).
const OF_REPLIES: [&str; 4] = ["state", "lastToolName", "tokens", "toolCalls"];

/// The run's Session folder is the recorded one: the journal with its keys, each agent's
/// metadata, member for member, with the worktree it worked in, its transcript's working
/// directory, and the progress rows. A row's error is Ryuzi's own words, checked by the facts
/// of [`outside_a_repository_worktree_isolation_is_refused_before_an_agent_starts`]; a row of
/// an agent stopped after a reply is compared without what [`OF_REPLIES`] names.
fn check_session(case: &Value, finished: &Finished) {
    let name = case["case"].as_str().unwrap();
    let Some(recorded) = case["expect"].get("records") else {
        return;
    };
    let mut recorded = ryuzi_value(recorded);
    let mut got = session_records(finished);
    for records in [&mut recorded, &mut got] {
        for row in records["progress"].as_array_mut().unwrap() {
            if row.get("error").is_some() {
                row["error"] = json!("{error}");
            }
            if ["iso-ceiling-write", "iso-abandon-write"].contains(&name) {
                for member in OF_REPLIES {
                    row.as_object_mut().unwrap().remove(member);
                }
            }
        }
        // Which of two agents that run at once ends first is not ordered.
        if name == "iso-two" {
            let kinds = ["launched", "started", "result"];
            records["journal"]
                .as_array_mut()
                .unwrap()
                .sort_by_key(|entry| {
                    let kind = kinds.iter().position(|kind| entry["type"] == *kind);
                    (kind, entry["agentId"].to_string())
                });
        }
    }
    assert_eq!(got["journal"], recorded["journal"], "{name}: the journal");
    let pretty = |value: &Value| serde_json::to_string_pretty(value).unwrap();
    assert_eq!(
        pretty(&got["agents"]),
        pretty(&recorded["agents"]),
        "{name}: the agents"
    );
    assert_eq!(
        got["progress"], recorded["progress"],
        "{name}: the progress"
    );
}

/// The run ended well, sent as many requests as recorded, agents' and main conversation's, wrote
/// the recorded record kinds, told the recorded result and counts, and left the recorded
/// repository and Session folder.
fn check(case: &Value, finished: &Finished) {
    let name = case["case"].as_str().unwrap();
    let stderr = String::from_utf8_lossy(&finished.output.stderr);
    assert_eq!(finished.output.status.code(), Some(0), "{name}: {stderr}");
    assert_eq!(stderr, "", "{name}");
    let agents = finished.bodies.iter().filter(|body| agent(body)).count();
    assert_eq!(agents, recorded_requests(case, "agent").len(), "{name}");
    let requests = finished.bodies.len() as u64;
    assert_eq!(requests, case["expect"]["providerRequests"], "{name}");

    check_records(case, finished);

    let note = notification(finished);
    let main = recorded_requests(case, "main");
    let recorded = (main.iter().rev())
        .find_map(|request| request.get("notification"))
        .unwrap();
    let recorded = &recorded["taskNotification"];
    assert_eq!(
        counts(tag(&note, "usage")),
        counts(recorded["usage"].as_str().unwrap()),
        "{name}"
    );
    assert_eq!(tag(&note, "status"), recorded["status"], "{name}");

    // The notification's Turn looks at the main checkout: the Session never moved.
    let last = finished.bodies.last().unwrap();
    let (id, result) = tool_result(last);
    let recorded = &main.last().unwrap()["lastToolResult"];
    assert_eq!(id, recorded["tool_use_id"], "{name}");
    assert_eq!(
        finished.run.norm(&result),
        ryuzi(recorded["content"].as_str().unwrap()),
        "{name}: the main checkout"
    );
    assert_eq!(
        finished.run.repository(),
        ryuzi_value(&case["expect"]["repository"]),
        "{name}: the repository"
    );
    check_session(case, finished);
}

/// The result the script returned, as the notification holds it.
fn returned(finished: &Finished) -> Value {
    let note = notification(finished);
    let text = tag(&note, "result")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    serde_json::from_str(&text).unwrap()
}

/// The recorded result of the script.
fn recorded_return(case: &Value) -> Value {
    let main = recorded_requests(case, "main");
    let note = (main.iter().rev()).find_map(|request| request.get("notification"));
    let text = note.unwrap()["taskNotification"]["result"]
        .as_str()
        .unwrap();
    serde_json::from_str(text).unwrap()
}

/// An isolated agent's first request names its worktree, as recorded: the primary and the one
/// additional working directory and the git reminder's branch. After the framed task and a line
/// of three dashes it says, in Ryuzi's words, the recorded facts: the agent works in an isolated
/// git worktree at that path, a separate copy of the repository; its changes do not reach the
/// main working directory, named, or other agents; an unchanged worktree is removed, and a
/// changed one is kept for review.
fn check_first_request(run: &Running, body: &Value, recorded: &Value) {
    let (given, note) = task(body);
    assert_eq!(given, recorded["task"].as_str().unwrap());
    let note = run.norm(&note.expect("a note after the task"));
    let recorded_note = ryuzi(recorded["afterTask"].as_str().unwrap());
    assert_ne!(note, recorded_note);
    let folder = recorded_note.split('`').nth(1).unwrap();
    assert!(
        folder.starts_with(r"{ws}\.ryuzi\worktrees\{runId}-"),
        "{folder}"
    );
    for fact in [
        "git worktree",
        &format!("`{folder}`"),
        "separate checkout",
        "does not touch the main working directory (`{ws}`)",
        "any other agent",
        "changed nothing in is deleted",
        "kept for review",
    ] {
        assert!(note.contains(fact), "{fact:?} in {note:?}");
    }
    let texts: Vec<String> = texts(body).iter().map(|text| run.norm(text)).collect();
    let system: Vec<String> = (body["system"].as_array().unwrap().iter())
        .filter_map(|block| block["text"].as_str().map(|text| run.norm(text)))
        .collect();
    let environment = (texts.iter().chain(&system))
        .find(|text| text.contains(" - Primary working directory: "))
        .expect("an environment");
    let recorded_environment: Vec<String> = (recorded["environment"].as_array().unwrap().iter())
        .map(|line| ryuzi(line.as_str().unwrap()))
        .collect();
    let primary = format!("{}\n", recorded_environment[0]);
    assert!(environment.contains(&primary), "{environment}");
    let tail = recorded_environment
        .iter()
        .position(|line| line == " - Is a git repository: true")
        .unwrap();
    let tail = recorded_environment[tail..].join("\n");
    assert!(environment.contains(&tail), "{tail:?} in {environment}");
    for fact in ["git worktree", "Run every command here", "stash stack"] {
        assert!(environment.contains(fact), "{fact:?} in {environment}");
    }
    let branch = recorded["gitReminder"].as_str().unwrap();
    let branch = ryuzi(branch.split_once('\n').unwrap().0);
    assert!(
        texts
            .iter()
            .any(|text| text.contains(&format!("{branch}\n"))),
        "no {branch:?}"
    );
}

/// The first agent request of the run is the recorded one of an isolated agent.
fn check_ran_isolated(case: &Value, finished: &Finished) {
    let first = finished.bodies.iter().find(|body| agent(body)).unwrap();
    check_first_request(&finished.run, first, recorded_requests(case, "agent")[0]);
}

/// Each recorded tool result of an agent, in order, as the run's agent requests carried it.
/// Ryuzi's Write names the file it resolved, where the comparator repeats the relative path it
/// was given: a difference of the Write tool, also of a sub-agent's
/// (subagent-worktree-print.json, fg-write), which here shows where the file went.
fn check_agent_results(run: &Running, bodies: &[Value], case: &Value) {
    let requests = bodies.iter().filter(|body| agent(body));
    for (body, recorded) in requests.zip(recorded_requests(case, "agent")) {
        let Some(want) = recorded.get("lastToolResult") else {
            continue;
        };
        let (id, result) = tool_result(body);
        assert_eq!(id, want["tool_use_id"]);
        let want = ryuzi(want["content"].as_str().unwrap()).replace(
            "created successfully at: note.txt",
            r"created successfully at: {ws}\.ryuzi\worktrees\{runId}-1\note.txt",
        );
        assert_eq!(run.norm(&result), want);
    }
}

/// Replays the recorded `name` and compares everything it recorded.
fn replay(name: &str) -> (Value, Finished) {
    let case = case(name);
    let finished = Running::start(&case, &replies(&case), &[]).finish();
    check(&case, &finished);
    let firsts = (finished.bodies.iter())
        .filter(|body| agent(body) && body["messages"][0]["role"] == "user")
        .filter(|body| !body.to_string().contains("tool_result"));
    let recorded = recorded_requests(&case, "agent");
    let recorded = recorded
        .iter()
        .filter(|request| request.get("task").is_some());
    for (body, recorded) in firsts.zip(recorded) {
        check_first_request(&finished.run, body, recorded);
    }
    check_agent_results(&finished.run, &finished.bodies, &case);
    (case, finished)
}

// AC1: a private worktree, the script's result, and what is left of it.

/// An isolated agent runs in `.ryuzi/worktrees/<runId>-1` on branch `worktree-<runId>-1`, which
/// git holds locked for this process while it runs; it changes nothing, so afterwards the
/// worktree and its branch are gone. The call gives the agent's final message alone.
#[test]
fn an_unchanged_isolated_agent_works_in_its_own_worktree_which_is_removed() {
    let (case, finished) = replay("iso-noop");
    assert_eq!(returned(&finished), recorded_return(&case));
}

/// The agent's relative Write lands in its worktree, which stays with its branch and its base
/// commit, unlocked; the main checkout does not get the file, and neither the result nor the
/// notification names the worktree.
#[test]
fn an_isolated_agents_relative_write_keeps_its_worktree_and_branch() {
    let (case, finished) = replay("iso-write");
    assert_eq!(returned(&finished), recorded_return(&case));
    assert!(!finished.run.dirs.workspace.join("note.txt").exists());
    let note = notification(&finished);
    assert!(!note.contains("worktree"), "{note}");
}

/// Outside a git repository agent() throws an Error named WorktreeIsolationError before any
/// agent starts, and the run counts the call as failed. Its message says, in Ryuzi's words: no
/// worktree, as the working directory is in no git repository.
#[test]
fn outside_a_repository_worktree_isolation_is_refused_before_an_agent_starts() {
    let case = case("iso-norepo");
    let finished = Running::start(&case, &replies(&case), &[]).finish();
    check(&case, &finished);
    let got = returned(&finished);
    let recorded = recorded_return(&case);
    assert_eq!(got["name"], recorded["name"], "{got}");
    let message = got["caught"].as_str().unwrap();
    assert_ne!(message, recorded["caught"].as_str().unwrap());
    for fact in ["worktree", "not in a git repository"] {
        assert!(message.contains(fact), "{fact:?} in {message:?}");
    }
}

/// The Workflow tool tells the Model of the option, in Ryuzi's words, with the facts of the
/// comparator's workflow guidance (chunk-tczzfxcc.js, `opts.isolation`): 'worktree' gives an
/// agent a git worktree of its own; each costs time and disk space; it is for agents that change
/// files at the same time and would conflict; an unchanged one is removed. It offers no 'remote'.
#[test]
fn the_workflow_tool_tells_the_model_of_worktree_isolation() {
    let case = case("iso-norepo");
    let finished = Running::start(&case, &replies(&case), &[]).finish();
    let tools = finished.bodies[0]["tools"].as_array().unwrap();
    let workflow = tools.iter().find(|tool| tool["name"] == "Workflow");
    let description = workflow.unwrap()["description"].as_str().unwrap();
    for fact in [
        "agent(prompt, opts)",
        "`opts.isolation`",
        "'worktree'",
        "git worktree of its own",
        "time and disk space",
        "at the same time",
        "conflict",
        "changed nothing in is removed",
    ] {
        assert!(description.contains(fact), "{fact:?} in {description}");
    }
    assert!(!description.contains("'remote'"), "{description}");
}

// AC2: concurrent children, and a child the run stops.

/// Two isolated agents run at once, each in a worktree and on a branch of its own, both locked
/// while they are held; the main checkout stays where it is, and both unchanged worktrees are
/// removed once their agents ended. Which of the two asks first is not ordered, so their
/// requests are compared as a set.
#[test]
fn concurrent_isolated_agents_work_apart_and_leave_the_sessions_directory() {
    let case = case("iso-two");
    let queue: Vec<String> = (replies(&case).iter())
        .map(|script| script.replace("@delay 1500", "@hold {gate}"))
        .collect();
    let running = Running::start(&case, &queue, &[]);
    let held = running.agents(2);
    let during = running.repository();
    let kept = during["kept"].as_object().unwrap();
    assert_eq!(kept.len(), 2, "{during}");
    for (folder, worktree) in kept {
        let locked = format!("ryuzi agent {folder} (pid {{pid}})");
        assert_eq!(worktree["locked"].as_str().unwrap().trim_end(), locked);
        let branches = during["branches"].as_array().unwrap();
        assert!(
            branches.contains(&json!(format!("worktree-{folder}"))),
            "{during}"
        );
    }
    let firsts: Vec<(String, &Value)> = held.iter().map(|body| (task(body).0, body)).collect();
    running.release();
    let finished = running.finish();
    check(&case, &finished);
    let recorded = recorded_requests(&case, "agent");
    for (given, body) in &firsts {
        let want = recorded.iter().find(|r| r["task"] == json!(given)).unwrap();
        check_first_request(&finished.run, body, want);
    }
    // Each agent's pwd and branch are its own worktree's.
    let mut results: Vec<String> = (finished.bodies.iter())
        .filter(|body| agent(body) && body.to_string().contains("tool_result"))
        .map(|body| finished.run.norm(&tool_result(body).1))
        .collect();
    results.sort();
    let mut want: Vec<String> = (recorded.iter())
        .filter_map(|request| request.get("lastToolResult"))
        .map(|result| ryuzi(result["content"].as_str().unwrap()))
        .collect();
    want.sort();
    assert_eq!(results, want);
    assert_eq!(returned(&finished), recorded_return(&case));
}

/// An isolated agent's prompt prefix names its worktree as the working directory, so it shares
/// its prefix with no sibling (chunk-dy1shxyf.js `mi`, `To??Ys()`): with a hold longer than the
/// test waits, both agents still ask before either has a reply (ticket 52). Not recorded.
#[test]
fn isolated_siblings_do_not_wait_for_each_others_first_reply() {
    let case = case("iso-two");
    let queue: Vec<String> = (replies(&case).iter())
        .map(|script| script.replace("@delay 1500", "@hold {gate}"))
        .collect();
    let hold = [("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "600000")];
    let running = Running::start(&case, &queue, &hold);
    running.agents(2);
    running.release();
    let finished = running.finish();
    check(&case, &finished);
}

/// An isolated agent and one without isolation share no prefix either, though both have the same
/// task: neither waits for the other's first reply (chunk-dy1shxyf.js `mi`, `To??Ys()`). Not
/// recorded. Two without isolation do wait (workflow_stagger.rs).
#[test]
fn an_isolated_agent_and_one_without_isolation_do_not_wait_for_each_other() {
    let mut case = case("iso-two");
    let script = &mut case["queue"][0]["toolUse"]["input"]["script"];
    let recorded = script.as_str().unwrap();
    let mixed =
        recorded
            .replace("Thunk ZERO", "Thunk ONE")
            .replacen(", { isolation: 'worktree' }", "", 1);
    assert_eq!(mixed.matches("isolation: 'worktree'").count(), 1, "{mixed}");
    *script = json!(mixed);
    let queue: Vec<String> = (replies(&case).iter())
        .map(|script| script.replace("@delay 1500", "@hold {gate}"))
        .collect();
    let hold = [("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "600000")];
    let running = Running::start(&case, &queue, &hold);
    let held = running.agents(2);
    assert_eq!(task(&held[0]).0, task(&held[1]).0, "one task");
    let kept = running.repository()["kept"].as_object().unwrap().len();
    assert_eq!(kept, 1, "one of the two works in a worktree");
    running.release();
    let finished = running.finish();
    assert_eq!(finished.output.status.code(), Some(0));
    assert_eq!(returned(&finished), recorded_return(&case));
}

/// Two isolated agents held at once each write a file of their own: each worktree holds its
/// agent's file alone, on a branch of its own, and the main checkout holds neither.
#[test]
fn concurrent_isolated_agents_keep_their_own_files_and_branches() {
    let case = case("iso-two");
    let routed = |words: &str, script: String, hold: bool| {
        let hold = if hold { "\n@hold {gate}" } else { "" };
        format!("@unless {OFFERS_WORKFLOW}\n@match {words}{hold}\n\n{script}")
    };
    let mut queue = replies(&case);
    let after = queue.split_off(queue.len() - 2);
    queue.truncate(2);
    for (words, file) in [("Thunk ZERO", "zero.txt"), ("Thunk ONE", "one.txt")] {
        let input = json!({"file_path": file, "content": words}).to_string();
        let write = tool_use_script(&format!("msg_{file}"), "toolu_w50", "Write", &input);
        queue.push(routed(words, write, true));
        let done = text_script(&format!("msg_done_{file}"), words);
        queue.push(routed(words, done, false));
    }
    queue.extend(after);
    let running = Running::start(&case, &queue, &[]);
    running.agents(2);
    running.release();
    let finished = running.finish();
    assert_eq!(finished.output.status.code(), Some(0));
    assert_eq!(returned(&finished), json!(["Thunk ZERO", "Thunk ONE"]));
    let after = finished.run.repository();
    let kept = after["kept"].as_object().unwrap();
    for (folder, file) in [("{runId}-1", "zero.txt"), ("{runId}-2", "one.txt")] {
        assert_eq!(kept[folder]["files"], json!(["README.md", file]), "{after}");
        assert_eq!(kept[folder]["status"], json!([format!("?? {file}")]));
        assert!(kept[folder].get("locked").is_none(), "{after}");
        assert!(!finished.run.dirs.workspace.join(file).exists(), "{file}");
    }
    let branches = json!(["main", "worktree-{runId}-1", "worktree-{runId}-2"]);
    assert_eq!(after["branches"], branches);
}

/// A stalled isolated agent starts again in the worktree of its call: both attempts are told the
/// same folder and branch, and the unchanged worktree is removed once the call ends.
#[test]
fn a_stalled_isolated_agent_starts_again_in_the_same_worktree() {
    let (case, finished) = replay("iso-stall");
    assert_eq!(returned(&finished), recorded_return(&case));
}

/// Replays the recorded `name` with `run`, which ends the agent's run after the milliseconds it is
/// given: the 3 s of the recording first, then twice as long each time, until the isolated agent
/// asked as often as recorded before that end. A try that ended earlier, on a loaded machine, shows
/// nothing. The agent's last reply is held 30 s, so no try outlasts it.
fn replay_ended(name: &str, run: impl Fn(&Value, u64) -> Finished) -> (Value, Finished) {
    let case = case(name);
    let recorded = recorded_requests(&case, "agent").len();
    let finished = [3_000, 6_000, 12_000, 24_000]
        .into_iter()
        .map(|ms| run(&case, ms))
        .find(|finished| finished.bodies.iter().filter(|body| agent(body)).count() >= recorded);
    let finished = finished.unwrap_or_else(|| panic!("{name}: the agent asked too rarely in 24 s"));
    (case, finished)
}

/// When the script returns while its isolated agent waits for a reply, the run's end stops the
/// agent and settles its worktree before the run is told: an unchanged one is removed with its
/// branch, a changed one stays, unlocked. The stopped agent counts as failed.
#[test]
fn the_runs_end_stops_an_isolated_agent_and_settles_its_worktree() {
    for name in ["iso-abandon", "iso-abandon-write"] {
        let (case, finished) = replay_ended(name, |case, ms| {
            let mut case = case.clone();
            let script = &mut case["queue"][0]["toolUse"]["input"]["script"];
            let recorded = script.as_str().unwrap();
            assert!(recorded.contains("done, 3000"), "{recorded}");
            *script = json!(recorded.replace("done, 3000", &format!("done, {ms}")));
            Running::start(&case, &replies(&case), &[]).finish()
        });
        check(&case, &finished);
        check_ran_isolated(&case, &finished);
        assert_eq!(returned(&finished), recorded_return(&case), "{name}");
    }
}

/// The print wait ceiling stops the run while its isolated agent waits, and the agent's
/// worktree stays with its branch, locked, unchanged or changed, as recorded: the comparator's
/// process ends before it cleans up.
#[test]
fn the_print_wait_ceiling_leaves_an_isolated_agents_worktree_locked() {
    for name in ["iso-ceiling", "iso-ceiling-write"] {
        let (case, finished) = replay_ended(name, |case, ms| {
            let ms = ms.to_string();
            let ceiling = [("RYUZI_PRINT_BG_WAIT_CEILING_MS", ms.as_str())];
            Running::start(case, &replies(case), &ceiling).finish()
        });
        let stderr = String::from_utf8_lossy(&finished.output.stderr);
        assert_eq!(finished.output.status.code(), Some(0), "{name}: {stderr}");
        assert!(stderr.contains("); stopping them."), "{name}: {stderr}");
        let requests = finished.bodies.len() as u64;
        assert_eq!(requests, case["expect"]["providerRequests"], "{name}");
        check_records(&case, &finished);
        check_ran_isolated(&case, &finished);
        assert_eq!(
            finished.run.repository(),
            ryuzi_value(&case["expect"]["repository"]),
            "{name}: the repository"
        );
        check_session(&case, &finished);
    }
}

/// A command an isolated agent leaves running ends with the agent, before its worktree is
/// settled: the unchanged worktree, the command's working directory, can be removed. Not
/// recorded.
#[test]
fn a_command_an_isolated_agent_leaves_running_ends_before_its_worktree_is_settled() {
    let mut case = case("iso-noop");
    case["queue"][2]["toolUse"]["input"] = json!({
        "command": "sleep 60", "description": "Wait", "run_in_background": true
    });
    let finished = Running::start(&case, &replies(&case), &[]).finish();
    assert_eq!(finished.output.status.code(), Some(0));
    let asked: Vec<&Value> = finished.bodies.iter().filter(|body| agent(body)).collect();
    let (_, started) = tool_result(asked[1]);
    assert!(started.contains("background"), "{started}");
    check_ran_isolated(&case, &finished);
    let after = finished.run.repository();
    assert_eq!(after["kept"], json!({}), "{after}");
    assert_eq!(after["branches"], json!(["main"]), "{after}");
}

// AC3: remote isolation is not available.

/// isolation "remote" throws before any agent starts and makes no worktree: the script catches
/// an Error, and the run counts the call among its agents, neither done nor failed. Its message
/// says, in Ryuzi's words: remote isolation is not available in this build.
#[test]
fn remote_isolation_is_refused_before_an_agent_or_a_worktree() {
    let case = case("remote");
    let finished = Running::start(&case, &replies(&case), &[]).finish();
    check(&case, &finished);
    let got = returned(&finished);
    let recorded = recorded_return(&case);
    assert_eq!(got["name"], recorded["name"], "{got}");
    let message = got["caught"].as_str().unwrap();
    assert_ne!(message, recorded["caught"].as_str().unwrap());
    for fact in ["'remote'", "not available in this build"] {
        assert!(message.contains(fact), "{fact:?} in {message:?}");
    }
    assert!(!finished
        .run
        .dirs
        .workspace
        .join(".ryuzi/worktrees")
        .exists());
}

/// A call with both options gets both (not recorded together: each follows its own recording,
/// and the reference makes the two apart, chunk-dy1shxyf.js `Pn`): the agent is told of its
/// worktree and offered StructuredOutput with the instructions that ask for that call, and the
/// script reads its object. The worktree, unchanged, is removed.
#[test]
fn an_isolated_agent_with_a_schema_returns_its_object_from_its_worktree() {
    let case = case("iso-noop");
    let mut queue = replies(&case);
    let script = case["queue"][0]["toolUse"]["input"]["script"]
        .as_str()
        .unwrap();
    let schema = "schema: { type: 'object', properties: { count: { type: 'number' } } }";
    let both = script.replace(
        "isolation: 'worktree'",
        &format!("isolation: 'worktree', {schema}"),
    );
    assert_ne!(both, script);
    let input = json!({"script": both}).to_string();
    let call = tool_use_script("msg_50_0", "toolu_wf50", "Workflow", &input);
    queue[0] = format!("@match {OFFERS_WORKFLOW}\n\n{call}");
    let answer = tool_use_script("msg_so", "toolu_so50", "StructuredOutput", r#"{"count":3}"#);
    queue.splice(2..4, [format!("@unless {OFFERS_WORKFLOW}\n\n{answer}")]);
    let finished = Running::start(&case, &queue, &[]).finish();
    assert_eq!(finished.output.status.code(), Some(0));
    assert_eq!(returned(&finished), json!({"answer": {"count": 3}}));
    check_ran_isolated(&case, &finished);
    let agents: Vec<&Value> = finished.bodies.iter().filter(|body| agent(body)).collect();
    assert_eq!(agents.len(), 1);
    let tools = agents[0]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "StructuredOutput"));
    let system = agents[0]["system"].to_string();
    assert!(system.contains("StructuredOutput tool"), "{system}");
    assert_eq!(
        finished.run.repository(),
        ryuzi_value(&case["expect"]["repository"])
    );
}
