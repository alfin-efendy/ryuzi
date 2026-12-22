//! What a run records of its agents with controlled workers and a port that keeps the files in
//! memory (ticket 47): what the print tests of
//! fixtures/background/workflow-journal-print.json cannot reach, read from source
//! (chunk-dy1shxyf.js `br`, `Gt`, `Ho` and `zKa`; chunk-gwsjqgy4.js, the `_6l` call).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::application::chat::CredentialMask;
use crate::application::session::{Journal, Unsaved};
use crate::application::tools::workflow::records::{Header, Keeping, Place, Records};

/// The files a run wrote, by path.
#[derive(Default)]
struct Memory(Mutex<BTreeMap<PathBuf, String>>);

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

    fn journal(&self) -> Vec<Value> {
        let journal = self.read("subagents/workflows/wf_1/journal.jsonl");
        let lines = journal.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn snapshot(&self) -> Value {
        serde_json::from_str(&self.read("workflows/wf_1.json")).unwrap()
    }
}

/// Agents at most one at once, with the token target `total`, whose attempts end as `ends` says
/// for their task's last line, and whose records go to a memory.
fn recording(
    total: Option<u64>,
    header: Header,
    ends: fn(&str) -> Spawned,
) -> (Agents, Arc<Memory>) {
    let started = Arc::new(AtomicUsize::new(0));
    let start: Start = Arc::new(move |attempt: Attempt| {
        let n = started.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("a{n}");
        let recorder = (attempt.begin)(&id, "model-1");
        assert!(recorder.is_none(), "the Session is not saved");
        let task = attempt.prompt.rsplit("\n  ").next().unwrap().to_owned();
        Box::new(move || Spawned { id, ..ends(&task) })
    });
    let agents = Agents::new(start, 1, total, None);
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
    agents.launched("wf_1", header);
    (agents, memory)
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

/// The run's log keeps its first 1000 lines, and its progress its first 1000 phases, so that a
/// script that names without end holds no more of the host.
#[test]
fn the_run_keeps_its_first_thousand_lines_and_phases() {
    let (agents, memory) = recording(None, Header::default(), spend_five);
    for n in 0..1001 {
        agents.progress(Progress::Log(n.to_string()));
        agents.progress(Progress::Phase(n.to_string()));
    }
    agents.ended("completed", None, None, Duration::ZERO);
    let snapshot = memory.snapshot();
    for (member, last) in [("logs", json!("999")), ("workflowProgress", json!(1000))] {
        let kept = snapshot[member].as_array().unwrap();
        assert_eq!(kept.len(), 1000, "{member}");
        let found = kept[999].get("index").unwrap_or(&kept[999]);
        assert_eq!(found, &last, "{member}");
    }
}
