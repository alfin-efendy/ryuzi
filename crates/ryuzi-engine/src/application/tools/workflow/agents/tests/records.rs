//! What a run records of its agents with controlled workers and a port that keeps the files in
//! memory (ticket 47): what the print tests of
//! fixtures/background/workflow-journal-print.json cannot reach, read from source
//! (chunk-dy1shxyf.js `br`, `Gt`, `Ho`, `Kt` and `zKa`; chunk-gwsjqgy4.js, the `_6l` call).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::adapters::output::workflow::QuickJs;
use crate::application::chat::CredentialMask;
use crate::application::session::{Journal, Unsaved};
use crate::application::tools::tests::call as tool_call;
use crate::application::tools::workflow::records::{
    conversation, folder, metadata, recorded, recorded_folder, Header, Keeping, Place, Records,
};
use crate::application::tools::workflow::{catalog, launch, Runs, SeenPhase, Standing};

/// The files a run wrote, by path.
#[derive(Default)]
pub(super) struct Memory(Mutex<BTreeMap<PathBuf, String>>);

impl Records for Memory {
    fn append(&self, path: &Path, line: &str) -> Result<(), String> {
        let mut files = self.0.lock().unwrap();
        let file = files.entry(path.to_owned()).or_default();
        file.push_str(line);
        file.push('\n');
        Ok(())
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        let mut files = self.0.lock().unwrap();
        files.insert(path.to_owned(), text.to_owned());
        Ok(())
    }

    fn read(&self, path: &Path) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(path).cloned())
    }

    fn conversation(&self, _: PathBuf, _: &Path) -> Box<dyn Journal> {
        Box::new(Unsaved)
    }

    fn time(&self, _: u64) -> String {
        "then".into()
    }
}

impl Memory {
    fn read(&self, path: &str) -> String {
        let files = self.0.lock().unwrap();
        let path = Path::new("session").join(path);
        files.get(&path).cloned().unwrap_or_default()
    }

    pub(super) fn journal(&self) -> Vec<Value> {
        let journal = self.read("subagents/workflows/wf_1/journal.jsonl");
        let lines = journal.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    pub(super) fn snapshot(&self) -> Value {
        serde_json::from_str(&self.read("workflows/wf_1.json")).unwrap()
    }
}

/// Agents at most one at once, with the token target `total`, whose attempts end as `ends` says
/// for their task's last line, and whose records go to a memory.
pub(super) fn recording(
    total: Option<u64>,
    header: Header,
    ends: fn(&str) -> Spawned,
) -> (Agents, Arc<Memory>) {
    let started = Arc::new(AtomicUsize::new(0));
    let start: Start = Arc::new(move |attempt: Attempt| {
        let n = started.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("a{n}");
        let recorder = (attempt.begin)(default_agent(&id));
        assert!(recorder.is_none(), "the Session is not saved");
        let task = attempt.prompt.rsplit("\n  ").next().unwrap().to_owned();
        Box::new(move || Spawned { id, ..ends(&task) })
    });
    let agents = Agents::new(start, 1, total, None);
    let memory = kept(&agents, header);
    (agents, memory)
}

/// Keeps the records of the run `wf_1` of `agents`, launched with `header`, in a memory.
pub(super) fn kept(agents: &Agents, header: Header) -> Arc<Memory> {
    let memory = keep(agents);
    agents.launched("wf_1", header);
    memory
}

/// Has `agents` keep the records of its run in a memory.
fn keep(agents: &Agents) -> Arc<Memory> {
    let memory = Arc::new(Memory::default());
    let keeping = Keeping {
        records: memory.clone(),
        mask: CredentialMask::default(),
        model: Arc::new(|| Some("model-0".into())),
    };
    let place = Place {
        folder: "session".into(),
        session: "s1".into(),
        cwd: "cwd".into(),
        persisted: false,
    };
    agents.keep_records(keeping, place);
    memory
}

/// The Model with this ID that an agent's requests go to.
fn sent(id: &str) -> &'static ModelRef {
    Box::leak(Box::new(ModelRef {
        provider: "mock".into(),
        id: id.into(),
    }))
}

/// The agent `id` of the default type.
pub(super) fn default_agent(id: &str) -> Began<'_> {
    Began {
        id,
        kind: NAME,
        built_in: true,
        sent: sent("model-1"),
        model: "model-1",
        turn: "model-1",
        effort: None,
    }
}

/// An agent's metadata names the effort its requests carry, after its Model and before the
/// Session's, and leaves the member out where they carry none (ADR 0097).
#[test]
fn an_agents_metadata_names_the_effort_its_requests_carry() {
    let start: Start = Arc::new(|attempt: Attempt| {
        let task = attempt.prompt.rsplit("\n  ").next().unwrap().to_owned();
        let effort = (task == "careful").then_some("xhigh");
        let _ = (attempt.begin)(Began {
            effort,
            ..default_agent(&task)
        });
        Box::new(move || Spawned {
            id: task,
            ..completed("done", 5, 1)
        })
    });
    let agents = Agents::new(start, 1, None, None);
    let memory = kept(&agents, Header::default());
    let answers = ["careful", "plain"].map(|task| call(&agents, task, None, None));
    settled(&agents, 2);
    drop(answers);
    agents.stop();
    let told = |id: &str| memory.read(&format!("subagents/workflows/wf_1/agent-{id}.meta.json"));
    assert!(
        told("careful").contains(
            r#""model":"model-1","modelNotNamed":true,"effort":"xhigh","pickedEffortModel":"model-1""#
        ),
        "{}",
        told("careful")
    );
    assert!(!told("plain").contains("effort\":"), "{}", told("plain"));
}

/// The metadata of a workflow's agent says of its Model what the Agent tool's says: the family its
/// call named with the ID that was sent while the agent runs on one of that family, else that ID,
/// marked (ADR 0096, ADR 0099).
#[test]
fn an_agents_metadata_names_a_family_only_where_it_ran() {
    for (id, told) in [
        (
            "claude-opus-5-6",
            r#""model":"opus","resolvedModel":"claude-opus-5-6","pickedEffortModel""#,
        ),
        (
            "gpt-mock",
            r#""model":"gpt-mock","modelNotNamed":true,"pickedEffortModel""#,
        ),
    ] {
        let start: Start = Arc::new(move |attempt: Attempt| {
            let _ = (attempt.begin)(Began {
                sent: sent(id),
                model: id,
                ..default_agent("a1")
            });
            Box::new(move || Spawned {
                id: "a1".into(),
                ..completed("done", 5, 1)
            })
        });
        let agents = Agents::new(start, 1, None, None);
        let memory = kept(&agents, Header::default());
        let answer = call(&agents, "task", Some(json!({"model": "opus"})), None);
        settled(&agents, 1);
        drop(answer);
        agents.stop();
        let meta = memory.read("subagents/workflows/wf_1/agent-a1.meta.json");
        assert!(meta.contains(told), "{meta}");
    }
}

/// Waits until the `n` calls of `agents` ended.
fn settled(agents: &Agents, n: usize) {
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        let counts = agents.counts();
        if counts.done + counts.errors == n {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{counts:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Asserts that a Client reads the snapshot of the ended run (/workflows, ticket 32) as it saw
/// the run itself, and gives the run's phases.
fn kept_as_seen(agents: &Agents, memory: &Memory) -> Vec<SeenPhase> {
    let kept = recorded(&memory.snapshot().to_string()).unwrap();
    let (phases, calls) = agents.progress_seen(true);
    assert_eq!(kept.agents, calls);
    assert_eq!(kept.phases, phases);
    phases
}

fn answer_long_or_fail(task: &str) -> Spawned {
    if task == "one" {
        let mut spawned = completed(&format!("  {}  ", "x".repeat(401)), 7, 5);
        spawned.tools = ["Read", "Read", "Nope", "Grep", "Read"]
            .map(str::to_owned)
            .to_vec();
        spawned
    } else {
        let reason = format!("{TERMINATED}API Error: 500 down");
        ended(End::Failed(reason), 0, 0)
    }
}

/// A call's result lists each known tool it used once, in the order of its first use; the
/// snapshot holds the launch's title, args and phases, the `meta` phases first in the progress,
/// each later phase as it is first named, the script's log lines, failed slots and failed agents,
/// and a preview of a result cut after 400 UTF-16 code units.
#[test]
fn the_snapshot_tells_phases_logs_and_previews_and_the_journal_the_tools() {
    let header = Header {
        task: "w1".into(),
        script: "the script".into(),
        script_path: None,
        args: Some(json!({"a": 1})),
        name: "name".into(),
        description: "what it does".into(),
        title: Some("Title".into()),
        phases: vec![
            json!({"title": "Plan"}),
            json!({"title": "Check", "detail": "d"}),
        ],
    };
    let (agents, memory) = recording(None, header, answer_long_or_fail);
    agents.progress(Progress::Phase("Check".into()));
    agents.progress(Progress::Log("said".into()));
    agents.progress(Progress::SlotFailed {
        helper: Helper::Parallel,
        index: 1,
        error: "boom".into(),
    });
    let one = call(&agents, "one", None, Some("Check"));
    let options = json!({"phase": "Late", "agentType": "Explore"});
    let two = call(&agents, "two", Some(options), Some("Check"));
    settled(&agents, 2);
    drop((one, two));
    agents.stop();
    agents.ended("completed", Some(json!(1)), None, Duration::from_millis(5));

    let phases = kept_as_seen(&agents, &memory);
    let phases: Vec<(&str, bool)> = (phases.iter())
        .map(|phase| (phase.title.as_str(), phase.declared))
        .collect();
    assert_eq!(phases, [("Plan", true), ("Check", true), ("Late", false)]);
    let journal = memory.journal();
    let kinds: Vec<&str> = journal
        .iter()
        .map(|e| e["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["launched", "started", "result", "started", "failed"]
    );
    assert_eq!(journal[2]["toolsUsed"], json!(["Read", "Grep"]));
    assert_eq!(journal[2]["sessionId"], "s1");
    assert_eq!(journal[3]["phase"], "Late");
    let meta = memory.read("subagents/workflows/wf_1/agent-a1.meta.json");
    let meta: Value = serde_json::from_str(&meta).unwrap();
    assert_eq!(meta["workflowPhase"], "Check");
    assert_eq!(meta["model"], "model-1");

    let snapshot = memory.snapshot();
    assert_eq!(snapshot["args"], json!({"a": 1}));
    assert_eq!(snapshot["title"], "Title");
    assert_eq!(
        snapshot["phases"][1],
        json!({"title": "Check", "detail": "d"})
    );
    assert_eq!(snapshot["defaultModel"], "model-0");
    assert_eq!(snapshot["timestamp"], "then");
    assert_eq!(
        snapshot["logs"],
        json!([
            "said",
            "parallel[1] failed: boom",
            "[two] failed: API Error: 500 down"
        ])
    );
    let progress: Vec<String> = (snapshot["workflowProgress"].as_array().unwrap().iter())
        .map(|entry| match entry["title"].as_str() {
            Some(title) => format!("{} {title}", entry["index"]),
            None => format!("call {} in {}", entry["index"], entry["phaseTitle"]),
        })
        .collect();
    assert_eq!(
        progress,
        [
            "1 Plan",
            "2 Check",
            "call 1 in \"Check\"",
            "3 Late",
            "call 2 in \"Late\""
        ]
    );
    let first = &snapshot["workflowProgress"][2];
    assert_eq!(first["phaseIndex"], 2);
    assert_eq!(first["lastToolName"], "Read");
    assert_eq!(first["resultPreview"], format!("{}…", "x".repeat(400)));
    let second = &snapshot["workflowProgress"][4];
    assert_eq!(second["agentType"], "Explore");
    assert_eq!(second["error"], "API Error: 500 down");
}

/// How a call with `schema` is recorded (chunk-dy1shxyf.js `Kt`, `dt`, `Mt` and `Dt`; source
/// only, unmeasured): the accepted object is journaled as the call's result and shown as JSON.
/// A call that throws is journaled as failed: one whose agent never had a call accepted stands
/// as done, one whose retries ran out or whose schema was refused as an error with the words it
/// throws, the latter without an agent.
#[test]
fn a_schema_call_is_journaled_with_its_object_or_as_failed() {
    let start: Start = Arc::new(|attempt: Attempt| {
        let task = attempt
            .prompt
            .rsplit(
                "
  ",
            )
            .next()
            .unwrap()
            .to_owned();
        let _ = (attempt.begin)(default_agent(&format!("a-{task}")));
        let tool = attempt.structured.expect("the call has a schema");
        let inputs = match task.as_str() {
            "good" => vec![json!({"count": 3})],
            "never" => Vec::new(),
            _ => vec![json!({"count": "x"}); 5],
        };
        for input in inputs {
            tool.run(&ToolUse {
                id: "toolu_so".into(),
                name: "StructuredOutput".into(),
                input: input.as_object().unwrap().clone(),
            });
        }
        let id = format!("a-{task}");
        Box::new(move || Spawned {
            id,
            ..completed("", 5, 1)
        })
    });
    let agents = Agents::new(start, 1, None, None);
    let memory = kept(&agents, Header::default());
    let answers: Vec<_> = ["good", "never", "wrong"]
        .iter()
        .map(|task| call(&agents, task, Some(schema()), None))
        .collect();
    settled(&agents, 3);
    let refused = json!({"schema": {"type": "string"}});
    let refused = thrown(call(&agents, "refused", Some(refused), None).answer());
    drop(answers);
    agents.stop();
    agents.ended("completed", Some(json!(1)), None, Duration::ZERO);

    assert_eq!(
        told(&memory),
        [
            "launched ",
            "started a-good",
            "result a-good",
            "started a-never",
            "failed a-never",
            "started a-wrong",
            "failed a-wrong",
            "failed "
        ]
    );
    assert_eq!(memory.journal()[2]["result"], json!({"count": 3}));
    let snapshot = memory.snapshot();
    let progress = snapshot["workflowProgress"].as_array().unwrap();
    let states: Vec<&Value> = progress.iter().map(|entry| &entry["state"]).collect();
    assert_eq!(states, ["done", "done", "error", "error"]);
    kept_as_seen(&agents, &memory);
    // The refused call got no agent: it has no time and no tokens to tell.
    let last = &agents.progress_seen(true).1[3];
    assert_eq!((last.time, last.tokens), (None, None));
    assert_eq!(progress[0]["resultPreview"], r#"{"count":3}"#);
    assert_eq!(progress[1].get("resultPreview"), None);
    assert_eq!(progress[1].get("error"), None);
    let error = progress[2]["error"].as_str().unwrap();
    assert!(error.contains("StructuredOutput retry cap"), "{error}");
    assert_eq!(progress[3]["error"], refused);
    // A script may catch what a call throws: it is no failure of the run.
    assert_eq!(snapshot["logs"], json!([]));
}

fn spend_five(_: &str) -> Spawned {
    let mut spawned = completed("done", 5, 0);
    spawned.usage.output_tokens = 5;
    spawned
}

/// A call that waited while the run spent its token target gets no agent: it is journaled as
/// failed for no agent.
#[test]
fn a_call_refused_for_the_budget_is_journaled_as_failed_without_an_agent() {
    let (agents, memory) = recording(Some(1), Header::default(), spend_five);
    let gate = agents.0.gate.clone();
    let (hold, held) = mpsc::channel::<()>();
    assert!(gate.submit(Box::new(move || {
        let _ = held.recv_timeout(WAIT);
    })));
    let one = call(&agents, "one", None, None);
    let two = call(&agents, "two", None, None);
    hold.send(()).unwrap();
    settled(&agents, 2);
    drop((one, two));
    agents.stop();
    agents.ended(
        "failed",
        Some(Value::Null),
        Some("spent".into()),
        Duration::ZERO,
    );

    let journal = memory.journal();
    let kinds: Vec<&str> = journal
        .iter()
        .map(|e| e["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["launched", "started", "result", "failed"]);
    assert_eq!(journal[3]["agentId"], "");
    let refused = &memory.snapshot()["workflowProgress"][1];
    assert_eq!(refused["state"], "error");
    assert_eq!(refused.get("agentId"), None);
}

/// A call with isolation "remote" takes its number and names its phase, but starts no agent and
/// has no row and no journal line (workflow-isolation-print.json, remote; for the number and the
/// phase of a later call, chunk-dy1shxyf.js, `je=++x` and `Ho(Ge)` before `fe?.isolation`). So
/// the next call is the run's second, and its records are its own.
#[test]
fn a_call_after_a_remote_one_keeps_its_records_under_its_own_number() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let remote = Some(json!({"isolation": "remote", "phase": "Away"}));
    let refused = call(&agents, "away", remote, None);
    let here = call(&agents, "here", None, Some("Here"));
    settled(&agents, 1);
    drop((refused, here));
    agents.stop();
    agents.ended("completed", Some(json!(1)), None, Duration::ZERO);

    let kinds = ["launched ", "started a1", "result a1"];
    assert_eq!(told(&memory), kinds);
    assert_eq!(memory.journal()[1]["phase"], "Here");
    let meta = memory.read("subagents/workflows/wf_1/agent-a1.meta.json");
    let meta: Value = serde_json::from_str(&meta).unwrap();
    assert_eq!(meta["workflowPhase"], "Here");
    assert_eq!(meta.get("worktreePath"), None);
    let snapshot = memory.snapshot();
    assert_eq!(snapshot["agentCount"], 2);
    let progress: Vec<String> = (snapshot["workflowProgress"].as_array().unwrap().iter())
        .map(|entry| match entry["title"].as_str() {
            Some(title) => format!("{} {title}", entry["index"]),
            None => format!(
                "call {} {} {}",
                entry["index"], entry["state"], entry["agentId"]
            ),
        })
        .collect();
    assert_eq!(progress, ["1 Away", "2 Here", r#"call 2 "done" "a1""#]);
    let row = &snapshot["workflowProgress"][2];
    assert_eq!(row["label"], "here");
    assert_eq!(row.get("isolation"), None);
}

/// A call whose schema is refused never gets as far as its worktree, so its row names none
/// (source only, chunk-dy1shxyf.js: `Pn` throws for the schema before an agent or a worktree,
/// and the row `Mt` then writes has no `isolation`).
#[test]
fn a_refused_schema_call_with_isolation_names_no_worktree_in_its_row() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let options = json!({"isolation": "worktree", "schema": {"type": "string"}});
    let refused = thrown(call(&agents, "p", Some(options), None).answer());
    agents.stop();
    agents.ended("completed", Some(json!(1)), None, Duration::ZERO);

    assert!(refused.contains("agent({schema})"), "{refused}");
    assert_eq!(told(&memory), ["launched ", "failed "]);
    let row = &memory.snapshot()["workflowProgress"][0];
    assert_eq!(row["state"], "error");
    assert_eq!(row.get("isolation"), None);
}

/// The journal's lines, each as its type and the agent it names.
fn told(memory: &Memory) -> Vec<String> {
    (memory.journal().iter())
        .map(|entry| {
            let agent = entry["agentId"].as_str().unwrap_or_default();
            format!("{} {agent}", entry["type"].as_str().unwrap())
        })
        .collect()
}

fn limit_or_answer(task: &str) -> Spawned {
    if task.starts_with("limited") {
        ended(End::Limited(format!("{TERMINATED}API Error: 429")), 0, 0)
    } else {
        completed("done", 5, 0)
    }
}

/// A call a rate limit refused stays started: only an answer to a call made after its refusal
/// journals it as failed, before that answer (workflow-journal-print.json, limit; for a call made
/// before the refusal, chunk-dy1shxyf.js `Kt` and `Se`). So a later run that reads the journal
/// starts such a call again and still takes the answers after it.
#[test]
fn a_call_a_rate_limit_refused_is_failed_once_a_later_call_answers() {
    let (agents, memory) = recording(None, Header::default(), limit_or_answer);
    // Both calls are made before the first one is refused.
    let gate = agents.0.gate.clone();
    let (hold, held) = mpsc::channel::<()>();
    assert!(gate.submit(Box::new(move || {
        let _ = held.recv_timeout(WAIT);
    })));
    let first = keyed(&agents, "limited one", "k1");
    let beside = keyed(&agents, "beside", "k2");
    hold.send(()).unwrap();
    settled(&agents, 2);
    let mut expected = vec!["launched ", "started a1", "started a2", "result a2"];
    assert_eq!(told(&memory), expected);
    let after = keyed(&agents, "after", "k3");
    settled(&agents, 3);
    expected.extend(["started a3", "failed a1", "result a3"]);
    assert_eq!(told(&memory), expected);
    assert_eq!(memory.journal()[5]["key"], "k1");
    // It is told as failed once, and the last refused call not at all.
    let again = keyed(&agents, "again", "k4");
    let last = keyed(&agents, "limited last", "k5");
    settled(&agents, 5);
    expected.extend(["started a4", "result a4", "started a5"]);
    assert_eq!(told(&memory), expected);
    drop((first, beside, after, again, last));
    agents.stop();
}

/// A call of `prompt` under the replay key `key`.
fn keyed(agents: &Agents, prompt: &str, key: &str) -> crate::application::workflow::Call {
    let (kept, answer) = Call::new(0);
    let call = AgentCall {
        prompt: prompt.into(),
        options: None,
        phase: None,
        key: key.into(),
    };
    agents.agent(call, answer);
    kept
}

/// An agent that fails while its run is being stopped leaves its call started, as one the stop
/// ended does (chunk-dy1shxyf.js `dt`): a later run starts it again.
#[test]
fn an_agent_that_fails_as_its_run_stops_is_not_journaled_as_failed() {
    let (began, begun) = mpsc::channel();
    let start: Start = Arc::new(move |attempt: Attempt| {
        assert!((attempt.begin)(default_agent("a1")).is_none());
        began.send(()).unwrap();
        Box::new(move || {
            let deadline = std::time::Instant::now() + WAIT;
            while !attempt.cancel.is_cancelled() && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            Spawned {
                id: "a1".into(),
                ..ended(End::Failed("cut".into()), 0, 0)
            }
        })
    });
    let agents = Agents::new(start, 1, None, None);
    let memory = kept(&agents, Header::default());
    let one = keyed(&agents, "one", "k1");
    begun.recv_timeout(WAIT).unwrap();
    agents.stop();
    drop(one);
    assert_eq!(told(&memory), ["launched ", "started a1"]);
}

/// The run's log keeps its first 1000 lines, a longer line its first and last 5,000 characters
/// (chunk-48dbct1s.js `Mb`), so that a script that logs without end holds no more of the host.
#[test]
fn the_run_keeps_its_first_thousand_lines_and_cuts_a_long_one() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let long = format!("{}{}", "a".repeat(6000), "b".repeat(6000));
    agents.progress(Progress::Log(long));
    for n in 1..1001 {
        agents.progress(Progress::Log(n.to_string()));
    }
    agents.ended("completed", None, None, Duration::ZERO);
    let logs = memory.snapshot()["logs"].take();
    let logs = logs.as_array().unwrap();
    assert_eq!((logs.len(), &logs[999]), (1000, &json!("999")));
    let cut = format!(
        "{}\n\n... [2000 characters truncated] ...\n\n{}",
        "a".repeat(5000),
        "b".repeat(5000)
    );
    assert_eq!(logs[0], json!(cut));
}

/// Past 1000 phases, one that phase() names takes the place of the last such one unless a call
/// ran in it (chunk-dy1shxyf.js `ni`, `Cn` and `ya`), so that a script that names phases without
/// end holds no more of the host, and each call still names its phase and the phase's number.
#[test]
fn past_a_thousand_phases_a_new_one_replaces_the_last_no_call_ran_in() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    for n in 1..=1002 {
        agents.progress(Progress::Phase(n.to_string()));
    }
    let one = call(&agents, "one", None, Some("1002"));
    settled(&agents, 1);
    agents.progress(Progress::Phase("next".into()));
    agents.progress(Progress::Phase("last".into()));
    drop(one);
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);
    let progress = memory.snapshot()["workflowProgress"].take();
    let progress = progress.as_array().unwrap();
    let entry = |at: usize| {
        let entry = &progress[at];
        let title = entry.get("title").unwrap_or(&entry["phaseTitle"]);
        let index = entry.get("phaseIndex").unwrap_or(&entry["index"]);
        (title.as_str().unwrap().to_owned(), index.as_u64().unwrap())
    };
    assert_eq!(progress.len(), 1003);
    assert_eq!(entry(999), ("1000".to_owned(), 1000));
    assert_eq!(entry(1000), ("1002".to_owned(), 1001));
    assert_eq!(entry(1001), ("1002".to_owned(), 1001));
    assert_eq!(entry(1002), ("last".to_owned(), 1002));
}

/// A child workflow leaves lines in the run's log, and its phase in the progress once an agent of
/// it runs there (workflow-journal-print.json, child); a phase no agent ran in keeps its number
/// (chunk-dy1shxyf.js `reservePhase`), and a child that failed is one of the run's failures and
/// its reason a line of the log (`As`).
#[test]
fn a_child_workflow_leaves_its_phase_and_its_log_lines() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let child = |label: &str, done: bool| {
        let (label, name) = (label.to_owned(), "inner".to_owned());
        agents.progress(Progress::ChildStarted {
            label: label.clone(),
            name: name.clone(),
        });
        if done {
            agents.progress(Progress::ChildDone { label, name });
        }
    };
    child("▸ inner", true);
    child("▸ inner #2", false);
    let options = json!({"phase": "▸ inner #2"});
    let one = call(&agents, "one", Some(options), None);
    settled(&agents, 1);
    drop(one);
    agents.progress(Progress::ChildFailed {
        label: "▸ inner #2".into(),
        name: "inner".into(),
        error: "TypeError: no input".into(),
    });
    agents.progress(Progress::Phase("Own".into()));
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);
    let snapshot = memory.snapshot();
    assert_eq!(
        snapshot["logs"],
        json!([
            "▸ running dynamic workflow inner",
            "▸ inner done",
            "▸ running dynamic workflow inner",
            "▸ inner failed: TypeError: no input"
        ])
    );
    let progress = &snapshot["workflowProgress"];
    assert_eq!(
        progress[0].to_string(),
        r#"{"type":"workflow_phase","index":2,"title":"▸ inner #2","kind":"child"}"#
    );
    assert_eq!(progress[1]["phaseIndex"], 2);
    assert_eq!(
        progress[2],
        json!({"type": "workflow_phase", "index": 3, "title": "Own"})
    );
    let failures = agents.failures();
    assert_eq!(failures.as_deref(), Some("▸ inner #2: TypeError: no input"));
}

/// The failures the notification lists: each failed slot and each agent that answered null for a
/// failure, in the order they failed, not the script's own log lines. Past 40,000 characters
/// (chunk-j66yfj5v.js `te`) the rest are counted (Ryuzi's words).
#[test]
fn the_failures_of_a_run_are_its_failed_slots_and_agents() {
    let (agents, _) = recording(None, Header::default(), answer_long_or_fail);
    assert_eq!(agents.failures(), None);
    agents.progress(Progress::Log("said".into()));
    let slot = |index, error: String| Progress::SlotFailed {
        helper: Helper::Pipeline,
        index,
        error,
    };
    agents.progress(slot(3, "boom".into()));
    let two = call(&agents, "two", None, None);
    settled(&agents, 1);
    drop(two);
    let first = "pipeline[3] failed: boom\n[two] failed: API Error: 500 down";
    assert_eq!(agents.failures().as_deref(), Some(first));
    for index in 0..5 {
        agents.progress(slot(index, "x".repeat(9_000)));
    }
    agents.stop();
    let failures = agents.failures().unwrap();
    let line = |index: usize| format!("pipeline[{index}] failed: {}", "x".repeat(9_000));
    let kept: Vec<String> = (0..4).map(line).collect();
    assert_eq!(
        failures,
        format!(
            "{first}\n{}\n… (1 more failure is not shown)",
            kept.join("\n")
        )
    );
}

/// The snapshot of a run launched by name holds the script of its definition, which is the one
/// that ran, also beside an inline script (chunk-8d7sd4x9.js, the `script` its launch passes on).
#[test]
fn a_named_runs_snapshot_holds_the_script_that_ran() {
    let script = "export const meta = { name: 'marker', description: 'A marker' };
return 47;
";
    let other = "export const meta = { name: 'other', description: 'Another' };
return 1;
";
    for input in [
        json!({"name": "marker"}),
        json!({"name": "marker", "script": other}),
        json!({ "script": script }),
    ] {
        let definition = Definition {
            source: Source::Project,
            name: "marker".into(),
            description: "A marker".into(),
            script: script.into(),
            file: None,
        };
        let found = Found {
            user: Vec::new(),
            projects: vec![vec![definition]],
        };
        let start: Start = Arc::new(|_: Attempt| panic!("the script calls no agent"));
        let agents = Agents::new(start, 1, None, None);
        let memory = keep(&agents);
        let mut runs = Runs::default();
        launch(
            &tool_call("toolu_wf47", "Workflow", &input.to_string()),
            Arc::new(QuickJs::default()),
            &mut runs,
            None,
            Some(agents),
            |_| Ok("output".into()),
            catalog(found, Vec::new(), &QuickJs::default()),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + WAIT;
        while runs.next_end().is_none() {
            assert!(std::time::Instant::now() < deadline, "the run did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
        let files = memory.0.lock().unwrap();
        let snapshot = files
            .iter()
            .find(|(path, _)| path.starts_with("session/workflows"))
            .expect("a snapshot");
        let snapshot: Value = serde_json::from_str(snapshot.1).unwrap();
        assert_eq!(snapshot["result"], 47, "{input}");
        assert_eq!(snapshot["script"], script, "{input}");
    }
}

/// A call whose `model` option is refused starts no agent: it is journaled as failed for no
/// agent, and the snapshot tells it as an error under the Session's Model, as a call refused
/// before its agent started is (workflow-journal-print.json, keys: a `failed` line with an empty
/// `agentId`).
#[test]
fn a_call_with_a_refused_model_is_journaled_as_failed_without_an_agent() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let (kept, answer) = Call::new(0);
    let call = AgentCall {
        prompt: "one".into(),
        options: Some(json!({"model": 5})),
        phase: None,
        key: "k1".into(),
    };
    agents.agent(call, answer);
    drop(kept);
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);

    assert_eq!(told(&memory), ["launched ", "failed "]);
    assert_eq!(memory.journal()[1]["key"], "k1");
    let refused = &memory.snapshot()["workflowProgress"][0];
    assert_eq!(refused["state"], "error");
    assert_eq!(refused["model"], "model-0");
    assert!(
        refused["error"].as_str().unwrap().contains("model option"),
        "{refused}"
    );
    assert_eq!(refused.get("agentId"), None);
}

/// A refused `model` leaves an isolated call without a worktree, so its row names none, as the
/// row of a refused `schema` does.
#[test]
fn an_isolated_call_with_a_refused_model_names_no_worktree() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let refused = json!({"model": 5, "isolation": "worktree"});
    let pending = call(&agents, "one", Some(refused), None);
    drop(pending);
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);

    let row = &memory.snapshot()["workflowProgress"][0];
    assert_eq!(row["state"], "error");
    assert_eq!(row.get("isolation"), None, "{row}");
}

/// A call that never started an agent is told under the Model its own option names, and one that
/// names none under the Session's (chunk-dy1shxyf.js `jo`, the `model` of a queued entry).
#[test]
fn a_call_that_never_started_is_told_under_the_model_it_chose() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    let gate = agents.0.gate.clone();
    let (hold, held) = mpsc::channel::<()>();
    assert!(gate.submit(Box::new(move || {
        let _ = held.recv_timeout(WAIT);
    })));
    let named = call(&agents, "one", Some(json!({"model": "probe-model"})), None);
    let unnamed = call(&agents, "two", None, None);
    agents.cancel();
    hold.send(()).unwrap();
    drop((named, unnamed));
    agents.stop();
    agents.ended("killed", None, None, Duration::ZERO);

    let progress = memory.snapshot()["workflowProgress"].clone();
    assert_eq!(progress[0]["state"], "start");
    assert_eq!(progress[0]["model"], "probe-model");
    assert_eq!(progress[1]["model"], "model-0");
}

/// An agent tells the effort level its requests carry from its start on, and the snapshot keeps it
/// as `effort`; a call that waits, one whose agent's level is not known and a snapshot of before
/// that member tell none (ADR 0098).
#[test]
fn an_agents_effort_is_told_once_it_starts_and_kept_in_the_snapshot() {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (go, held) = mpsc::channel::<()>();
        lock(&asked).send(go).unwrap();
        let _ = held.recv_timeout(WAIT);
        let known = attempt.label == "known";
        let id = attempt.label.clone();
        (attempt.begin)(Began {
            effort: known.then_some("high"),
            ..default_agent(&id)
        });
        Box::new(move || Spawned {
            id,
            ..completed("Done.", 5, 0)
        })
    });
    let agents = Agents::new(start, 1, None, None);
    let memory = kept(&agents, Header::default());
    let efforts = |ended| -> Vec<Option<String>> {
        let (_, calls) = agents.progress_seen(ended);
        calls.into_iter().map(|call| call.effort).collect()
    };
    let known = call(&agents, "known", None, None);
    let unknown = call(&agents, "unknown", None, None);
    let go = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(efforts(false), [None, None], "no agent started");
    go.send(()).unwrap();
    known.answer();
    attempts.recv_timeout(WAIT).unwrap().send(()).unwrap();
    unknown.answer();
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);

    assert_eq!(efforts(true), [Some("high".to_owned()), None]);
    kept_as_seen(&agents, &memory);
    let mut snapshot = memory.snapshot();
    let progress = snapshot["workflowProgress"].as_array_mut().unwrap();
    assert_eq!(progress[0]["effort"], "high");
    assert_eq!(progress[1].get("effort"), None);
    progress[0].as_object_mut().unwrap().remove("effort");
    let older = recorded(&snapshot.to_string()).unwrap();
    assert_eq!(older.agents[0].effort, None);
    assert_eq!(older.agents[0].label, "known");
}

/// What a snapshot or a journal holds is joined to a path only when it is a plain name: an ID with
/// anything but letters, digits, `-` and `_` has no folder, no conversation and no metadata.
#[test]
fn a_record_names_no_run_or_agent_by_a_path() {
    let session = Path::new("session");
    let run = "wf_0a1b2c3d-4e5";
    let runs = folder(session, run);
    assert_eq!(recorded_folder(session, run), Some(runs.clone()));
    let file = |name: &str| Some(runs.join(name));
    assert_eq!(conversation(&runs, "a1-B_2"), file("agent-a1-B_2.jsonl"));
    assert_eq!(metadata(&runs, "a1-B_2"), file("agent-a1-B_2.meta.json"));
    for id in [
        "",
        ".",
        "..",
        "a/b",
        r"a\b",
        "../a",
        "/a",
        "C:a",
        r"\\host\share",
        "a.b",
        "a b",
    ] {
        assert_eq!(recorded_folder(session, id), None, "{id:?}");
        assert_eq!(conversation(&runs, id), None, "{id:?}");
        assert_eq!(metadata(&runs, id), None, "{id:?}");
    }
}

/// What a Client needs to open an agent: its ID, under which the run's folder keeps its
/// conversation and metadata, the type its call named, and the previews of its task and of what
/// came of it.
#[test]
fn an_agent_tells_where_its_conversation_is_and_what_came_of_it() {
    let (agents, memory) = recording(None, Header::default(), answer_long_or_fail);
    let one = call(&agents, "one", None, None);
    let options = json!({"agentType": "Explore"});
    let two = call(&agents, "two", Some(options), None);
    settled(&agents, 2);
    drop((one, two));
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);

    kept_as_seen(&agents, &memory);
    let folder = agents.folder().unwrap();
    assert_eq!(folder, Path::new("session/subagents/workflows/wf_1"));
    let [one, two] = agents.progress_seen(true).1.try_into().unwrap();
    assert_eq!((one.id.as_deref(), one.kind), (Some("a1"), None));
    assert_eq!(one.task.as_deref(), Some("one"));
    assert_eq!(one.result, Some(format!("{}…", "x".repeat(400))));
    assert_eq!((one.error, one.cached), (None, false));
    assert_eq!(two.kind.as_deref(), Some("Explore"));
    assert_eq!(two.error.as_deref(), Some("API Error: 500 down"));
    let meta = metadata(&folder, "a1").unwrap();
    assert!(memory.0.lock().unwrap().contains_key(&meta), "{meta:?}");
    assert_eq!(
        conversation(&folder, "a1"),
        Some(meta.with_file_name("agent-a1.jsonl"))
    );
}

/// While an agent runs, each block of its replies is heard: its row tells the tokens of its last
/// reply, after those of its stalled attempts, and its silence starts again (chunk-dy1shxyf.js
/// `Dt("progress",{tokens:gt+Rt,...})`, whose `lastProgressAt` is the time of the block).
#[test]
fn a_running_agent_is_heard_at_each_block_of_its_replies() {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (end, over) = mpsc::channel();
        (attempt.begin)(default_agent("a1"));
        lock(&asked).send((attempt.replied, end)).unwrap();
        Box::new(move || over.recv().unwrap_or_else(|_| ended(End::Stopped, 0, 0)))
    });
    let agents = Agents::new(start, 1, None, None);
    let pending = call(&agents, "Work.", None, None);
    let seen = || agents.progress_seen(false).1.remove(0);
    let hour = Duration::from_secs(3_600);

    let (replied, end) = attempts.recv_timeout(WAIT).unwrap();
    lock(&agents.0.tally).progressed.of(1).unwrap().changed = 0;
    assert_eq!((seen().standing, seen().tokens), (Standing::Running, None));
    assert!(seen().idle > hour);
    replied(7);
    assert_eq!(seen().tokens, Some(7));
    assert!(seen().idle < hour, "{:?}", seen().idle);
    end.send(ended(End::Stalled, 7, 1)).unwrap();

    let (replied, end) = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(seen().tokens, Some(7));
    replied(5);
    replied(13);
    assert_eq!(seen().tokens, Some(20));
    end.send(completed("Done.", 13, 0)).unwrap();
    pending.answer();
    assert_eq!((seen().standing, seen().tokens), (Standing::Done, Some(20)));
}
