//! What a workflow run leaves in its Session's folder, in print mode with the packaged binary
//! against the mock Provider: the replay of fixtures/background/workflow-journal-print.json
//! (F12 R66, ticket 47). The journal of its agent() calls with their replay keys, each agent's
//! metadata and transcript, the completion snapshot, and the notification that names the
//! journal; then the journal read back as a later run would read it.
//!
//! The replies are routed as in workflow_agents.rs, and the scripts are the recorded ones,
//! unchanged. A replay key is compared as recorded: it depends on the key before it, the prompt
//! and the options alone. Differences left out of the comparison: the `lastToolSummary` of a
//! progress entry, and the engine's own stack lines below an error's first line (ADR 0088).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ryuzi_engine::application::workflow::journal::Replay;
use serde_json::{json, Value};

use super::workflow_agents::{agent_reply, agent_text, gate, tag, Finished, Running};
use super::DUMMY_KEY;
use crate::common::mock::tool_use_script;
use crate::common::FreshDirs;

fn case(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-journal-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The recorded case's queued reply `entry`'s member `name`, as text.
fn queued(case: &Value, entry: usize, name: &str) -> String {
    let reply = &case["queue"][entry - 1][name];
    reply
        .as_str()
        .unwrap_or_else(|| panic!("{entry} {name}"))
        .to_owned()
}

/// What a finished run left in its Session's folder.
pub(super) struct Left {
    session: PathBuf,
    session_id: String,
    run: String,
    task: String,
    /// The journal's lines.
    pub(super) journal: Vec<String>,
}

impl Left {
    fn of(run: &Finished) -> Left {
        Left::from(run.records())
    }

    /// What the run whose stream is `records` left.
    pub(super) fn from(records: Vec<Value>) -> Left {
        let used = records
            .iter()
            .find_map(|record| record.get("tool_use_result"))
            .expect("the launch's result");
        let folder = PathBuf::from(used["transcriptDir"].as_str().unwrap());
        let session = folder.ancestors().nth(3).unwrap().to_owned();
        let journal = std::fs::read_to_string(folder.join("journal.jsonl")).unwrap();
        assert!(journal.ends_with('\n'), "{journal}");
        Left {
            session,
            session_id: records[0]["session_id"].as_str().unwrap().to_owned(),
            run: used["runId"].as_str().unwrap().to_owned(),
            task: used["taskId"].as_str().unwrap().to_owned(),
            journal: journal.lines().map(str::to_owned).collect(),
        }
    }

    pub(super) fn folder(&self) -> PathBuf {
        self.session
            .join("subagents")
            .join("workflows")
            .join(&self.run)
    }

    fn entries(&self) -> Vec<Value> {
        (self.journal.iter())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The agents' IDs in the order the journal first names them.
    pub(super) fn agents(&self) -> Vec<String> {
        let mut agents: Vec<String> = Vec::new();
        for entry in self.entries() {
            if let Some(agent) = entry["agentId"].as_str() {
                if !agent.is_empty() && !agents.iter().any(|seen| seen == agent) {
                    agents.push(agent.to_owned());
                }
            }
        }
        agents
    }

    /// `text` with this run's IDs under the recording's names.
    pub(super) fn named(&self, text: &str) -> String {
        // The project's folder, as the snapshot's JSON writes it.
        let project = self
            .session
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let project = json!(project).to_string();
        let mut text = text
            .replace(
                project.trim_matches('"'),
                r"{profile}\\projects\\{projectKey}",
            )
            .replace(&self.session_id, "{sessionId}")
            .replace(&self.run, "{runId}")
            .replace(&self.task, "{taskId}");
        for (n, agent) in self.agents().iter().enumerate() {
            text = text.replace(agent, &format!("{{agent{}}}", n + 1));
        }
        text
    }

    /// The files under the Session's subagents/ and workflows/ folders, under the recording's
    /// names.
    fn files(&self) -> Vec<String> {
        fn walk(root: &Path, folder: &Path, files: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, files);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    files.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut files = Vec::new();
        for folder in ["subagents", "workflows"] {
            walk(&self.session, &self.session.join(folder), &mut files);
        }
        let mut files: Vec<String> = files.iter().map(|file| self.named(file)).collect();
        files.sort();
        files
    }

    pub(super) fn snapshot(&self) -> Value {
        let file = self
            .session
            .join("workflows")
            .join(format!("{}.json", self.run));
        let text = std::fs::read_to_string(file).unwrap();
        assert!(!text.contains('\n'), "one line, no final LF");
        serde_json::from_str(&text).unwrap()
    }

    fn meta(&self, agent: &str) -> String {
        let file = self.folder().join(format!("agent-{agent}.meta.json"));
        std::fs::read_to_string(file).unwrap()
    }

    /// The metadata of `agent` as the comparator writes it ([`without_effort`]).
    fn recorded_meta(&self, agent: &str, effort: &str) -> String {
        let meta = without_effort(&self.meta(agent), effort);
        // Nor does it record the ID beside a family the call named (ADR 0096).
        let mut meta: Value = serde_json::from_str(&meta).unwrap();
        meta.as_object_mut().unwrap().shift_remove("resolvedModel");
        meta.to_string()
    }

    fn transcript(&self, agent: &str) -> String {
        let file = self.folder().join(format!("agent-{agent}.jsonl"));
        std::fs::read_to_string(file).unwrap()
    }

    /// What a later run gets for each of the recorded case's keys, asked in the order of the
    /// recorded journal, from this run's journal.
    fn replayed(&self, case: &Value) -> Vec<Value> {
        let mut replay = Replay::read(&self.journal.join("\n"));
        let mut keys: Vec<&str> = Vec::new();
        for entry in case["expect"]["journal"].as_array().unwrap() {
            if let Some(key) = entry["key"].as_str() {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        keys.into_iter()
            .map(|key| replay.hit(key).cloned().unwrap_or(Value::Null))
            .collect()
    }
}

/// The metadata `text` of an agent whose requests carry `effort`, without the member that tells
/// it: the comparator records none, also for a call that names one (`keys`, k4; ADR 0097).
pub(super) fn without_effort(text: &str, effort: &str) -> String {
    let mut meta: Value = serde_json::from_str(text).unwrap();
    let told = meta.as_object_mut().unwrap().shift_remove("effort");
    assert_eq!(told, Some(json!(effort)), "{text}");
    meta.to_string()
}

/// The recorded journal's lines.
fn recorded_journal(case: &Value) -> Vec<String> {
    let entries = case["expect"]["journal"].as_array().unwrap();
    entries.iter().map(Value::to_string).collect()
}

/// The recorded files, in the order of their recorded names.
fn recorded_files(case: &Value) -> Vec<String> {
    let files = case["expect"]["sessionFiles"].as_array().unwrap();
    let mut files: Vec<String> = (files.iter())
        .map(|file| file.as_str().unwrap().to_owned())
        .collect();
    files.sort();
    files
}

/// A snapshot with its run's times named as the recording names them, its error cut after its
/// first line, and without what Ryuzi does not write, nor the effort that Ryuzi alone keeps of an
/// agent (ADR 0098).
pub(super) fn comparable(snapshot: &Value) -> Value {
    fn walk(value: &mut Value) {
        match value {
            Value::Object(members) => {
                members.shift_remove("lastToolSummary");
                if members.get("type").is_some_and(|t| t == "workflow_agent") {
                    members.shift_remove("effort");
                }
                for (name, member) in members.iter_mut() {
                    let number = member.is_u64();
                    match name.as_str() {
                        "scriptPath" if member.is_string() => {
                            *member = json!(member.as_str().unwrap().replace('\\', "/"));
                        }
                        "startTime" | "startedAt" | "queuedAt" | "lastProgressAt" if number => {
                            *member = json!("{epochMs}");
                        }
                        "durationMs" if number => *member = json!("{durationMs}"),
                        "timestamp" if is_iso_time(member) => *member = json!("{isoTime}"),
                        "error" => {
                            let first = member.as_str().unwrap().lines().next().unwrap();
                            *member = json!(first);
                        }
                        _ => walk(member),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            _ => {}
        }
    }
    let mut snapshot = snapshot.clone();
    walk(&mut snapshot);
    snapshot
}

/// Whether `value` is a UTC time such as 2026-12-22T02:18:36.828Z.
fn is_iso_time(value: &Value) -> bool {
    let text = value.as_str().unwrap_or_default();
    text.len() == 24 && text.ends_with('Z') && text.as_bytes()[10] == b'T'
}

/// The recorded seconds of a stalled attempt in `written`, a stall's log line, in place of its
/// own, which a loaded machine makes longer: they are the attempt's, so no less than its call's
/// `stall` and no more than the run took, both in milliseconds.
fn with_recorded_seconds(written: &str, recorded: &str, stall: u64, run: u64) -> String {
    let apart = |line: &str| {
        let (stalled, rest) = line.split_once(" after ").expect("a stall");
        let (seconds, retrying) = rest.split_once("s ").expect("its seconds");
        let seconds: u64 = seconds.parse().expect("whole seconds");
        (stalled.to_owned(), seconds, retrying.to_owned())
    };
    let (stalled, seconds, retrying) = apart(written);
    // The seconds are rounded.
    let took = seconds * 1000;
    assert!(
        took + 500 >= stall && took <= run + 500,
        "{written}: the call may stall for {stall} ms, the run took {run} ms"
    );
    format!("{stalled} after {}s {retrying}", apart(recorded).1)
}

/// The run's snapshot holds the recorded members, in their order, with the recorded values.
fn assert_snapshot(left: &Left, case: &Value) {
    assert_written(left, left.snapshot(), case);
}

/// As [`assert_snapshot`], for the run's snapshot as `written`.
fn assert_written(left: &Left, written: Value, case: &Value) {
    let written: Value = serde_json::from_str(&left.named(&written.to_string())).unwrap();
    assert_eq!(
        comparable(&written).to_string(),
        comparable(&case["expect"]["snapshot"]).to_string()
    );
}

/// The run's journal and files are the recorded ones.
fn assert_journal(left: &Left, case: &Value) {
    let journal: Vec<String> = left.journal.iter().map(|line| left.named(line)).collect();
    assert_eq!(journal, recorded_journal(case));
    assert_eq!(left.files(), recorded_files(case));
}

/// Each agent's metadata is the recorded one, and its transcript holds its own task and reply.
fn assert_agents(left: &Left, case: &Value) {
    let recorded = case["expect"]["transcripts"].as_array().unwrap();
    let agents = left.agents();
    assert_eq!(agents.len(), recorded.len());
    for (agent, recorded) in agents.iter().zip(recorded) {
        assert_eq!(
            left.recorded_meta(agent, "medium"),
            recorded["meta"].to_string()
        );
        let task = recorded["task"].as_str().unwrap();
        let transcript = left.transcript(agent);
        assert!(transcript.contains(task), "{task}: {transcript}");
        for other in recorded_tasks(case) {
            if other != task {
                assert!(!transcript.contains(&other), "{other}: {transcript}");
            }
        }
        // The reply its journal entry saved is the one its transcript holds.
        for entry in left.entries() {
            if entry["agentId"] == agent.as_str() && entry["type"] == "result" {
                let result = entry["result"].as_str().unwrap();
                assert!(transcript.contains(result), "{result}: {transcript}");
            }
        }
    }
}

fn recorded_tasks(case: &Value) -> Vec<String> {
    let recorded = case["expect"]["transcripts"].as_array().unwrap();
    (recorded.iter())
        .map(|agent| agent["task"].as_str().unwrap().to_owned())
        .collect()
}

/// The notification of a completed run names the journal after its result. Ryuzi's own words
/// carry the recorded facts: where the journal is; it holds a `result` line for each agent that
/// completed, with its full value; an empty or unexpected result is to be read there before it
/// is explained.
fn assert_diagnostics(run: &Finished, left: &Left) {
    let note = run.notification();
    let diagnostics = tag(note, "diagnostics").expect("diagnostics");
    let journal = left.folder().join("journal.jsonl");
    for fact in [
        &*journal.to_string_lossy(),
        r#""type":"result""#,
        "each agent that completed",
        "whole return value",
        "empty",
        "before",
    ] {
        assert!(diagnostics.contains(fact), "{fact}: {diagnostics}");
    }
    let result = note.find("<result>").expect("a result");
    let named = note.find("<diagnostics>").unwrap();
    let usage = note.find("<usage>").unwrap();
    assert!(result < named && named < usage, "{note}");
}

/// Two agents, one after the other, the second reading a file first.
#[test]
fn two_agents_leave_the_recorded_journal_snapshot_and_transcripts() {
    let case = case("ok");
    let read = &case["queue"][3]["toolUse"];
    let running = Running::start(
        &case,
        vec![
            agent_text("MARKER-ONE", "", &queued(&case, 3, "text")),
            agent_reply(
                "MARKER-TWO",
                "@unless tool_result",
                tool_use_script(
                    "msg_read47",
                    "toolu_read47",
                    "Read",
                    &read["input"].to_string(),
                ),
            ),
            agent_text(
                "MARKER-TWO",
                "@match tool_result",
                &queued(&case, 5, "text"),
            ),
        ],
        &[],
    );
    // The script waits 1.5 s before its first agent.
    std::fs::write(running.workspace().join("note.txt"), "NOTE-FORTY-SEVEN\n").unwrap();
    let run = running.finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    assert_agents(&left, &case);
    assert_snapshot(&left, &case);
    assert_diagnostics(&run, &left);
    assert_eq!(
        left.replayed(&case),
        [json!("ALPHA-FORTY-SEVEN"), json!("BETA-FORTY-SEVEN")]
    );
}

/// A script that throws after one result fails its run: the journal keeps the result.
#[test]
fn a_failed_run_keeps_its_results_and_snapshots_the_error() {
    let case = case("throw");
    let agents = vec![agent_text("MARKER-BRAVO", "", &queued(&case, 3, "text"))];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    assert_agents(&left, &case);
    assert_snapshot(&left, &case);
    assert!(left.snapshot()["error"]
        .as_str()
        .unwrap()
        .contains("workflow.js:"));
    assert_eq!(tag(run.notification(), "diagnostics"), None);
    assert_eq!(tag(run.notification(), "failures"), None);
    assert_eq!(left.replayed(&case), [json!("BRAVO-FORTY-SEVEN")]);
}

/// The notification lists the failures of the run as recorded, after what it says of the journal.
fn assert_failures(run: &Finished, case: &Value) {
    let note = run.notification();
    let recorded = case["expect"]["notification"]["failures"].as_str();
    assert_eq!(tag(note, "failures"), Some(recorded.unwrap()));
    let named = note.find("</diagnostics>\n<failures>");
    assert!(
        named.is_some() && note.contains("</failures>\n<usage>"),
        "{note}"
    );
}

/// An agent whose request the Provider refuses is journaled as failed, logged and listed among
/// the failures; a later run would run both calls again.
#[test]
fn failed_agents_are_journaled_as_failed_logged_and_listed() {
    // The mock words its own error for a 400, where the recording holds the scripted body's.
    let recorded = case("fail").to_string();
    let recorded = recorded.replace("BAD-FORTY-SEVEN", "mock-provider: invalid request");
    let case: Value = serde_json::from_str(&recorded).unwrap();
    let body = case["queue"][2]["body"].to_string();
    let refusal = |words: &str| agent_reply(words, "@status 400", body.clone());
    let agents = vec![refusal("MARKER-CHARLIE"), refusal("MARKER-DELTA")];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    assert_agents(&left, &case);
    assert_snapshot(&left, &case);
    assert_diagnostics(&run, &left);
    assert_failures(&run, &case);
    assert_eq!(left.replayed(&case), [Value::Null, Value::Null]);
}

/// A call the Provider refuses for a rate limit (HTTP 429) stays started until a later call
/// answers, and is journaled as failed right before that answer; the last one, with no answer
/// after it, stays started. A later run would run it anew alone.
#[test]
fn a_call_refused_for_a_rate_limit_is_journaled_as_failed_once_a_later_one_answers() {
    // The mock words its own error, and its header stands for the recorded run's setting that
    // sends no request again.
    let recorded = case("limit").to_string();
    let recorded = recorded.replace("LIMITED-FORTY-SEVEN", "mock-provider: rate limited");
    let case: Value = serde_json::from_str(&recorded).unwrap();
    let refusal = |words: &str| {
        let status = "@status 429;x-should-retry=false";
        agent_reply(words, status, "event: unused".to_owned())
    };
    let agents = vec![
        refusal("MARKER-LIMA"),
        agent_text("MARKER-MIKE", "", &queued(&case, 4, "text")),
        refusal("MARKER-NOVEMBER"),
        agent_text("MARKER-OSCAR", "@delay 1000", &queued(&case, 6, "text")),
        refusal("MARKER-PAPA"),
    ];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    assert_agents(&left, &case);
    assert_snapshot(&left, &case);
    assert_failures(&run, &case);
    // Each call failed or unfinished ends or leaves the reuse as the journal tells it: the first
    // one failed, so nothing after it is given again.
    assert_eq!(left.replayed(&case), vec![Value::Null; 5]);
    // From the last answer on, the call that only started does not end the reuse.
    let last = |entry: &Value| entry["key"].as_str().unwrap().to_owned();
    let entries = left.entries();
    let (unfinished, answered) = (last(&entries[9]), last(&entries[8]));
    let mut replay = Replay::read(&left.journal.join("\n"));
    assert_eq!(replay.hit(&unfinished), None);
    assert_eq!(replay.hit(&answered), Some(&json!("OSCAR-FORTY-SEVEN")));
}

/// parallel() of three with replies in another order than their calls: a result is journaled as
/// its agent answers, under its own call's key, and each agent's transcript holds its own task.
/// The order in which concurrent agents start is not fixed. Each of the three replies waits for a
/// gate: the first is opened once the journal has the three starts, the others once it has the
/// result before theirs.
#[test]
fn parallel_agents_are_journaled_as_they_answer() {
    let case = case("par");
    let gates = FreshDirs::new();
    let [quick, middle, slow] = ["quick", "middle", "slow"].map(|name| gate(gates.harness(), name));
    let hold = |gate: &str| format!("@hold {gate}");
    let agents = vec![
        agent_text("MARKER-ZERO", &hold(&middle), "REPLY-MIDDLE"),
        agent_text("MARKER-ONE", &hold(&slow), "REPLY-SLOW"),
        agent_text("MARKER-TWO", &hold(&quick), "REPLY-QUICK"),
        agent_text("MARKER-AFTER", "", "REPLY-AFTER"),
    ];
    let running = Running::start(&case, agents, &[]);
    running.journal_until(|lines| {
        let started = |line: &&&str| line.contains(r#""type":"started""#);
        lines.iter().filter(started).count() == 3
    });
    running.release(&quick);
    for (told, next) in [("REPLY-QUICK", &middle), ("REPLY-MIDDLE", &slow)] {
        running.journal_until(|lines| lines.iter().any(|line| line.contains(told)));
        running.release(next);
    }
    let run = running.finish();
    let left = Left::of(&run);
    // Each entry by its type, key, label and result, without the agent's ID.
    let without_agent = |line: &String| {
        let mut entry: Value = serde_json::from_str(line).unwrap();
        let members = entry.as_object_mut().unwrap();
        members.shift_remove("agentId");
        members.shift_remove("sessionId");
        entry.to_string()
    };
    let written: Vec<String> = left.journal.iter().map(without_agent).collect();
    let recorded: Vec<String> = recorded_journal(&case).iter().map(without_agent).collect();
    let started = |lines: &[String]| {
        let mut started = lines[1..4].to_vec();
        started.sort();
        started
    };
    assert_eq!(written[0], recorded[0]);
    assert_eq!(started(&written), started(&recorded));
    assert_eq!(written[4..], recorded[4..]);
    // Each call's entries name one agent, and no two calls the same.
    let mut agents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in left.entries().iter().skip(1) {
        let key = entry["key"].as_str().unwrap().to_owned();
        let agent = entry["agentId"].as_str().unwrap().to_owned();
        agents.entry(key).or_default().push(agent);
    }
    let mut distinct: Vec<&String> = Vec::new();
    for ids in agents.values() {
        assert_eq!((ids.len(), &ids[0]), (2, &ids[1]));
        assert!(!distinct.contains(&&ids[0]));
        distinct.push(&ids[0]);
    }
    assert_eq!(distinct.len(), 4);
    for entry in left.entries() {
        if entry["type"] == "started" {
            let agent = entry["agentId"].as_str().unwrap();
            let task = entry["label"].as_str().unwrap();
            assert!(left.transcript(agent).contains(task), "{agent} {task}");
        }
    }
    let snapshot = left.snapshot();
    assert_eq!(snapshot["agentCount"], 4);
    assert_eq!(
        snapshot["totalTokens"],
        case["expect"]["snapshot"]["totalTokens"]
    );
    assert_eq!(snapshot["result"], case["expect"]["snapshot"]["result"]);
    assert_eq!(
        left.replayed(&case),
        [
            json!("REPLY-MIDDLE"),
            json!("REPLY-SLOW"),
            json!("REPLY-QUICK"),
            json!("REPLY-AFTER")
        ]
    );
}

/// The keys of the recorded pipeline() with a parallel() stage, whatever order its agents start
/// and answer in.
#[test]
fn a_pipeline_with_a_parallel_stage_journals_the_recorded_keys() {
    let case = case("chain");
    let tasks = recorded_tasks(&case);
    let agents = (tasks.iter())
        .map(|task| agent_text(task, "", "ok"))
        .collect();
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    let keys = |lines: &[Value]| {
        let mut keys: Vec<String> = (lines.iter())
            .filter(|entry| entry["type"] == "result")
            .map(|entry| entry["key"].as_str().unwrap().to_owned())
            .collect();
        keys.sort();
        keys
    };
    let recorded = case["expect"]["journal"].as_array().unwrap();
    assert_eq!(keys(&left.entries()), keys(recorded));
    assert_eq!(left.journal.len(), recorded.len());
}

/// A child workflow run twice in a row and in two slots at once: its calls are journaled in the
/// chain each workflow() was called in, so every run of it has keys and a phase of its own, and a
/// later run takes the result of every call. The order in which concurrent agents start, and which
/// of the two children at once is counted first, is not fixed.
#[test]
fn a_childs_calls_are_journaled_in_the_chain_it_was_called_in() {
    let case = case("child");
    let agents = (recorded_tasks(&case).iter())
        .map(|task| agent_text(task, "", "ok"))
        .collect();
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    let recorded = case["expect"]["journal"].as_array().unwrap();
    // Each entry of `kind` by its key, with its member `name`.
    let entries = |lines: &[Value], kind: &str, name: &str| -> BTreeMap<String, String> {
        (lines.iter())
            .filter(|entry| entry["type"] == kind)
            .map(|entry| {
                let value = entry[name].as_str().unwrap_or_default();
                (entry["key"].as_str().unwrap().to_owned(), value.to_owned())
            })
            .collect()
    };
    let written = left.entries();
    assert_eq!(written.len(), recorded.len());
    for (kind, name) in [("started", "label"), ("result", "result")] {
        assert_eq!(
            entries(&written, kind, name),
            entries(recorded, kind, name),
            "{kind} {name}"
        );
    }
    let recorded_phases = entries(recorded, "started", "phase");
    let phases = entries(&written, "started", "phase");
    let swapped = |phase: &String| match phase.as_str() {
        "▸ journal-inner #3" => "▸ journal-inner #4".to_owned(),
        "▸ journal-inner #4" => "▸ journal-inner #3".to_owned(),
        other => other.to_owned(),
    };
    let other = (recorded_phases.iter())
        .map(|(key, phase)| (key.clone(), swapped(phase)))
        .collect();
    assert!(phases == recorded_phases || phases == other, "{phases:?}");
    assert_eq!(left.files(), recorded_files(&case));
    let snapshot = left.snapshot();
    let expected = &case["expect"]["snapshot"];
    for member in ["status", "result", "agentCount", "totalTokens"] {
        assert_eq!(snapshot[member], expected[member], "{member}");
    }
    // The two children at once each log their start and their end.
    let logs = |snapshot: &Value| {
        let mut logs: Vec<Value> = snapshot["logs"].as_array().unwrap().clone();
        logs[4..].sort_by_key(Value::to_string);
        logs
    };
    assert_eq!(logs(&snapshot), logs(expected));
    let child_phases = |snapshot: &Value| {
        let entries = snapshot["workflowProgress"].as_array().unwrap();
        let mut phases: Vec<(String, String)> = (entries.iter())
            .filter(|entry| entry["type"] == "workflow_phase")
            .map(|entry| (entry["title"].to_string(), entry["kind"].to_string()))
            .collect();
        phases.sort();
        phases
    };
    assert_eq!(child_phases(&snapshot), child_phases(expected));
    assert_eq!(left.replayed(&case), vec![json!("ok"); 16]);
}

/// A stalled attempt and its retry are two started entries of one key; only the retry answers.
#[test]
fn a_stalled_attempt_and_its_retry_start_under_one_key() {
    let case = case("stall");
    let probe = FreshDirs::new();
    let never = gate(probe.harness(), "never");
    let agents = vec![
        agent_text("MARKER-ECHO", &format!("@hold {never}"), "ECHO-LATE"),
        agent_text("MARKER-ECHO", "", "ECHO-ON-TIME"),
    ];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    let mut written = left.snapshot();
    let took = written["durationMs"].as_u64().unwrap();
    let line = written["logs"][0].as_str().unwrap();
    let recorded = case["expect"]["snapshot"]["logs"][0].as_str().unwrap();
    // The script's stallMs.
    written["logs"][0] = with_recorded_seconds(line, recorded, 2_000, took).into();
    assert_written(&left, written, &case);
    for agent in left.agents() {
        assert!(left.transcript(&agent).contains("MARKER-ECHO"));
    }
    assert_eq!(left.replayed(&case), [json!("ECHO-ON-TIME")]);
}

/// A call that stalls on every attempt is journaled as failed once, for its last agent.
#[test]
fn a_call_that_stalls_on_every_attempt_fails_once() {
    let case = case("stall-out");
    let probe = FreshDirs::new();
    let never = gate(probe.harness(), "never");
    let held = agent_text("MARKER-ECHO", &format!("@hold {never}"), "ECHO-LATE");
    let run = Running::start(&case, vec![held; 6], &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    let snapshot = left.snapshot();
    let recorded = &case["expect"]["snapshot"];
    // The comparator tells each attempt's seconds as it took them, rounded.
    let retries = |snapshot: &Value| {
        let logs = snapshot["logs"].as_array().unwrap();
        (logs.iter())
            .map(|line| {
                let line = line.as_str().unwrap();
                let (stalled, rest) = line.split_once(" after ").expect("a stall");
                let (_, retrying) = rest.split_once("s ").expect("its seconds");
                format!("{stalled} {retrying}")
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(retries(&snapshot), retries(recorded));
    let agent = &snapshot["workflowProgress"][0];
    let expected = &recorded["workflowProgress"][0];
    for member in [
        "label",
        "state",
        "attempt",
        "lastAttemptReason",
        "error",
        "tokens",
    ] {
        assert_eq!(agent[member], expected[member], "{member}");
    }
    assert_eq!(snapshot["status"], recorded["status"]);
    let error = snapshot["error"].as_str().unwrap();
    assert!(error.contains("all 6 attempts"), "{error}");
    assert_eq!(left.replayed(&case), [Value::Null]);
}

/// A run print mode's wait ceiling stops leaves its call started, with no result and no
/// failure, and a snapshot of a killed run. A later run would run that call again.
#[test]
fn a_stopped_run_keeps_its_started_call_and_snapshots_as_killed() {
    let case = case("killed");
    let probe = FreshDirs::new();
    let never = gate(probe.harness(), "never");
    let held = agent_text("MARKER-FOXTROT", &format!("@hold {never}"), "FOXTROT-LATE");
    let run = Running::start(&case, vec![held], &[]).finish();
    // The ceiling says so on stderr, as the comparator does under its name.
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&run.output.stderr),
        "Background tasks still running 4s after the last turn (workflow \"Stopped while an \
         agent runs\"); stopping them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait \
         indefinitely.\n"
    );
    let stdout = std::str::from_utf8(&run.output.stdout).unwrap();
    let records = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap());
    let left = Left::from(records.collect());
    assert_journal(&left, &case);
    assert_snapshot(&left, &case);
    assert_eq!(left.replayed(&case), [Value::Null]);
}

/// Without Session persistence the journal, the snapshot and the metadata are written and no
/// transcript.
#[test]
fn without_persistence_the_journal_is_kept_and_no_transcript() {
    let case = case("no-persist");
    let agents = vec![agent_text("MARKER-BRAVO", "", &queued(&case, 3, "text"))];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    assert_journal(&left, &case);
    assert_snapshot(&left, &case);
    let agent = &left.agents()[0];
    assert_eq!(
        left.recorded_meta(agent, "medium"),
        case["expect"]["transcripts"][0]["meta"].to_string()
    );
    assert!(!left.folder().join(format!("agent-{agent}.jsonl")).exists());
}

/// No record holds the API key, whatever an agent answers: not the journal, the snapshot, the
/// metadata or a transcript.
#[test]
fn no_record_of_a_run_holds_a_credential() {
    let case = case("throw");
    let reply = format!("the key is {DUMMY_KEY}");
    let agents = vec![agent_text("MARKER-BRAVO", "", &reply)];
    let run = Running::start(&case, agents, &[]).finish();
    let left = Left::of(&run);
    let agent = &left.agents()[0];
    let journal = left.journal.join("\n");
    let snapshot = left.snapshot().to_string();
    for record in [&journal, &snapshot, &left.transcript(agent)] {
        assert!(!record.contains(DUMMY_KEY), "{record}");
        assert!(record.contains("the key is <token>"), "{record}");
    }
    assert!(!left.meta(agent).contains(DUMMY_KEY));
}

/// A line a process tore while it wrote, after the run, leaves the entries before it readable.
#[test]
fn a_torn_line_leaves_the_earlier_results_readable() {
    let case = case("throw");
    let agents = vec![agent_text("MARKER-BRAVO", "", &queued(&case, 3, "text"))];
    let run = Running::start(&case, agents, &[]).finish();
    let mut left = Left::of(&run);
    left.journal
        .push(r#"{"type":"result","key":"v2:"#.to_owned());
    assert_eq!(left.replayed(&case), [json!("BRAVO-FORTY-SEVEN")]);
}

/// The first `calls` calls of the recorded `keys` script, run with the variables `envs` besides
/// the recorded ones, each answered. `only` stands for all of the script's calls when given.
fn keys_run(calls: usize, only: Option<&str>, envs: &[(&str, &str)]) -> (Value, Finished) {
    let mut case = case("keys");
    let mut taken = 0;
    let script: Vec<String> = (case["script"].as_str().unwrap().lines())
        .filter_map(|line| {
            if !line.starts_with("await run(") {
                return Some(line.to_owned());
            }
            taken += 1;
            match only {
                Some(call) => (taken == 1).then(|| call.to_owned()),
                None => (taken <= calls).then(|| line.to_owned()),
            }
        })
        .collect();
    case["script"] = json!(script.join("\n"));
    let agents = (0..calls)
        .map(|_| agent_text("KEY-PROBE", "", "ok"))
        .collect();
    let run = Running::start(&case, agents, envs).finish();
    (case, run)
}

/// The keys of the journal's `started` lines, in order.
fn started_keys(entries: &[Value]) -> Vec<String> {
    (entries.iter())
        .filter(|entry| entry["type"] == "started")
        .map(|entry| entry["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The Models the records of `agent`'s transcript name.
fn transcript_models(left: &Left, agent: &str) -> Vec<String> {
    fn walk(value: &Value, models: &mut Vec<String>) {
        match value {
            Value::Object(members) => {
                for (name, member) in members {
                    match member.as_str() {
                        Some(model) if name == "model" => models.push(model.to_owned()),
                        _ => walk(member, models),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, models)),
            _ => {}
        }
    }
    let mut models = Vec::new();
    for line in left.transcript(agent).lines() {
        walk(&serde_json::from_str(line).unwrap(), &mut models);
    }
    models.sort();
    models.dedup();
    models
}

/// The Model each agent's request named, and the Models the snapshot tells for the calls.
fn told_models(run: &Finished, left: &Left) -> (Vec<String>, Vec<String>) {
    let progress = left.snapshot()["workflowProgress"].clone();
    let snapshot = (progress.as_array().unwrap().iter())
        .filter(|entry| entry["type"] == "workflow_agent")
        .map(|entry| entry["model"].as_str().unwrap().to_owned())
        .collect();
    (run.agent_models(), snapshot)
}

/// An agent whose call names its Model has that Model in its metadata, as the call gave it and
/// beside the Session's as the picked one, in its transcript and in the snapshot, and the option
/// is part of its replay key (the recorded `keys` case's first three calls, the third with model
/// `haiku`). The family name resolves as the comparator's does for a sub-agent (R12,
/// `ModelRef::family_member`), so the request and the snapshot hold the ID it resolved to.
#[test]
fn a_calls_own_model_is_in_its_agents_records_and_its_key() {
    let (case, run) = keys_run(3, None, &[]);
    let left = Left::of(&run);
    let recorded = case["expect"]["journal"].as_array().unwrap();
    assert_eq!(
        started_keys(&left.entries()),
        started_keys(recorded)[..3].to_vec()
    );
    let transcripts = case["expect"]["transcripts"].as_array().unwrap();
    for (agent, recorded) in left.agents().iter().zip(transcripts) {
        assert_eq!(
            left.recorded_meta(agent, "medium"),
            recorded["meta"].to_string()
        );
    }
    let resolved: Vec<Value> = (left.agents().iter())
        .map(|agent| serde_json::from_str::<Value>(&left.meta(agent)).unwrap())
        .map(|meta| meta["resolvedModel"].clone())
        .collect();
    assert_eq!(
        resolved,
        [json!(null), json!(null), json!("claude-haiku-5-5")]
    );
    let turn = "claude-opus-5-5";
    let models: Vec<Vec<String>> = (left.agents().iter())
        .map(|agent| transcript_models(&left, agent))
        .collect();
    assert_eq!(
        models,
        [
            [format!("anthropic::{turn}")],
            [format!("anthropic::{turn}")],
            ["anthropic::claude-haiku-5-5".to_owned()]
        ]
    );
    let expected = [turn, turn, "claude-haiku-5-5"].map(str::to_owned).to_vec();
    assert_eq!(told_models(&run, &left), (expected.clone(), expected));
}

/// An agent whose Model a variable gives has it in its records as one its call did not name, and
/// the call's `model` option, which the variable overrides, is no part of its replay key: the key
/// is the recorded one of the same call without options. Read from source and unmeasured
/// (chunk-dy1shxyf.js, `Me.model=void 0` before the key; chunk-4zpg8dzx.js, `modelNotNamed`).
#[test]
fn a_model_a_variable_gives_is_in_the_records_and_not_in_the_key() {
    let turn = "claude-opus-5-5";
    for (variable, value, model, effort) in [
        (
            "RYUZI_WORKFLOW_SUBAGENT_MODEL",
            "claude-probe-wf",
            "claude-probe-wf",
            "high",
        ),
        ("RYUZI_SUBAGENT_MODEL_FORCE", "1", turn, "medium"),
    ] {
        let named = "await run(() => agent(P, { model: 'haiku' }));";
        let (case, run) = keys_run(1, Some(named), &[(variable, value)]);
        let left = Left::of(&run);
        let recorded = case["expect"]["journal"].as_array().unwrap();
        assert_eq!(
            started_keys(&left.entries()),
            started_keys(recorded)[..1].to_vec(),
            "{variable}"
        );
        let mut meta = case["expect"]["transcripts"][0]["meta"].clone();
        meta["model"] = json!(model);
        let agent = &left.agents()[0];
        assert_eq!(
            left.recorded_meta(agent, effort),
            meta.to_string(),
            "{variable}"
        );
        assert_eq!(
            transcript_models(&left, agent),
            [format!("anthropic::{model}")],
            "{variable}"
        );
        let expected = vec![model.to_owned()];
        assert_eq!(
            told_models(&run, &left),
            (expected.clone(), expected),
            "{variable}"
        );
    }
}
