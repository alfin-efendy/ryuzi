//! TaskStop on a running workflow in print mode, with the packaged binary against the mock
//! Provider (F12 R66, ticket 59). Not recorded: the comparator's queue cannot name the Task ID it
//! generates, so the behaviour is read from its source (chunk-706v46py.js, `Z$o` and `task_type`;
//! chunk-j66yfj5v.js `g$r`). A PreToolUse hook puts the launch's `taskId` into the TaskStop call.
//! The mock holds replies at gates, so that the stop comes while one agent holds the run's only
//! slot and another waits, and the run goes on until the test saw what the stop did.

use std::fs;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::monitor::{provider, workspace};
use super::{forward, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::FreshDirs;

/// How long the test waits for what it expects.
const PATIENCE: Duration = Duration::from_secs(90);

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

/// Under a limit of one, the first agent holds the slot and the second waits for it.
const SCRIPT: &str = "export const meta = { name: 'held', description: 'Held run' };\n\
                      await parallel([() => agent('HOLD one'), () => agent('WAIT two')]);\n\
                      return 'NEVER';\n";

/// A PreToolUse hook that puts the `taskId` of the workflow's launch, which the transcript keeps,
/// into a TaskStop call's `task_id`.
const FILL: &str = r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o '"taskId":"w[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*"//')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

/// The running binary, killed should the test fail.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits for what `found` gives.
fn awaited<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(started.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The mock's log so far.
fn log(mock: &MockProvider) -> Vec<Value> {
    (mock.log().iter())
        .map(|record| serde_json::from_str(&record.to_text()).unwrap())
        .collect()
}

/// The sequence numbers and bodies of the requests the main conversation, or with `agents` the
/// workflow's agents, sent.
fn requests(log: &[Value], agents: bool) -> Vec<(u64, Value)> {
    (log.iter())
        .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
        .filter_map(|record| {
            let body = record["bodyUtf8"].as_str().unwrap();
            (body.contains(OFFERS_WORKFLOW) != agents).then(|| {
                let seq = record["seq"].as_u64().unwrap();
                (seq, serde_json::from_str(body).unwrap())
            })
        })
        .collect()
}

/// The tool result of call `id` in the request `body`.
fn tool_result<'a>(body: &'a Value, id: &str) -> &'a Value {
    let messages = body["messages"].as_array().unwrap();
    let blocks = messages.iter().filter_map(|m| m["content"].as_array());
    (blocks.flatten())
        .find(|block| block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result of {id}"))
}

fn call(id: &str, name: &str, input: Value) -> String {
    tool_use_script(&format!("msg_{id}"), id, name, &input.to_string())
}

/// The mock's queue: the launch, TaskStop loaded, the TaskStop call once `stop` exists and the
/// Turn's last reply once `end` exists; the first agent's reply, held at `never`, and the second
/// agent's.
fn queue(dirs: &FreshDirs) -> (Vec<String>, [String; 3]) {
    let gate = |name: &str| dirs.harness().join(name).to_string_lossy().into_owned();
    let [stop, end, never] = [gate("stop"), gate("end"), gate("never")];
    let main = |hold: Option<&str>, script: String| match hold {
        Some(gate) => format!("@match {OFFERS_WORKFLOW}\n@hold {gate}\n\n{script}"),
        None => format!("@match {OFFERS_WORKFLOW}\n\n{script}"),
    };
    let agent = |words: &str, more: &str, text: &str| {
        let script = text_script("msg_agent59", text);
        format!("@unless {OFFERS_WORKFLOW}\n@match {words}{more}\n\n{script}")
    };
    let queue = vec![
        main(
            None,
            call("toolu_wf59", "Workflow", json!({"script": SCRIPT})),
        ),
        main(
            None,
            call(
                "toolu_search59",
                "ToolSearch",
                json!({"query": "select:TaskStop"}),
            ),
        ),
        main(
            Some(&stop),
            call(
                "toolu_stop59",
                "TaskStop",
                json!({"task_id": "filled by the hook"}),
            ),
        ),
        main(Some(&end), text_script("msg_end59", "STOPPED-FIFTY-NINE")),
        agent("HOLD one", &format!("\n@hold {never}"), "LATE-FIFTY-NINE"),
        agent("WAIT two", "", "NEVER-ASKED"),
    ];
    (queue, [stop, end, never])
}

/// TaskStop, loaded by ToolSearch, stops the running workflow by the `taskId` of its launch: its
/// result names that ID and the type local_workflow, in the shape every stop's has. The stop
/// cancels the agent that holds the only slot, whose request is closed while the run of Ryuzi
/// still goes on, and lets the waiting agent never ask. The run is killed: its Turn ends without
/// a wait for it, and no notice of an end follows, also once the held reply is let go.
#[test]
fn task_stop_stops_a_held_workflow_by_its_launch_id_and_no_notice_follows() {
    let dirs = workspace(json!({"allow": ["Workflow", "TaskStop"]}));
    let hook = dirs.harness().join("fill.sh");
    fs::write(&hook, FILL).unwrap();
    let hook = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
    let settings = json!({"hooks": {"PreToolUse": [{"matcher": "TaskStop", "hooks": [hook]}]}});
    fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let (queue, [stop, end, never]) = queue(&dirs);
    let mock = provider(&dirs, &[], &queue);
    let (stdout, stderr) = (dirs.harness().join("stdout"), dirs.harness().join("stderr"));
    let argv = [
        "-p",
        "Run the workflow, then stop it.",
        "--model",
        "claude-opus-5-5",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let mut command: Command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS", "1")
        .envs(dirs.git_guard())
        .stdin(Stdio::null())
        .stdout(fs::File::create(&stdout).unwrap())
        .stderr(fs::File::create(&stderr).unwrap());
    let mut running = Running(command.spawn().expect("launch the packaged binary"));

    let held = awaited("the first agent's request", || {
        requests(&log(&mock), true).first().map(|(seq, _)| *seq)
    });
    fs::write(&stop, "").unwrap();
    let after = awaited("the request with TaskStop's result", || {
        requests(&log(&mock), false).get(3).map(|(_, b)| b.clone())
    });
    let result = tool_result(&after, "toolu_stop59");
    assert!(result["is_error"] != true, "{result}");
    let answered: Value = serde_json::from_str(result["content"].as_str().unwrap())
        .unwrap_or_else(|_| panic!("{result}"));
    awaited("the held agent's request closed", || {
        let closed = |r: &Value| r["type"] == "closed" && r["seq"] == held;
        log(&mock).iter().any(closed).then_some(())
    });
    assert!(running.0.try_wait().unwrap().is_none(), "Ryuzi still runs");
    fs::write(&never, "").unwrap();
    fs::write(&end, "").unwrap();

    let status = awaited("the run's end", || running.0.try_wait().unwrap());
    assert_eq!(fs::read_to_string(&stderr).unwrap(), "");
    assert_eq!(status.code(), Some(0));
    let records: Vec<Value> = (fs::read_to_string(&stdout).unwrap().lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let launch = (records.iter())
        .find_map(|record| record["tool_use_result"]["taskId"].as_str())
        .expect("the launch's taskId");
    let message = format!("Successfully stopped task: {launch} (Held run)");
    let expected = json!({"message": message, "task_id": launch,
        "task_type": "local_workflow", "command": "Held run"});
    assert_eq!(answered.to_string(), expected.to_string());
    let results: Vec<&Value> = (records.iter())
        .filter(|record| record["type"] == "result")
        .collect();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "STOPPED-FIFTY-NINE");
    assert_eq!(results[0]["permission_denials"], json!([]));
    let inits = (records.iter()).filter(|record| record["subtype"] == "init");
    assert_eq!(inits.count(), 1, "no notification Turn");

    let log: Vec<Value> = (mock.finish_log().iter())
        .map(|record| serde_json::from_str(&record.to_text()).unwrap())
        .collect();
    let main = requests(&log, false);
    assert_eq!(main.len(), 4);
    for (_, body) in &main {
        assert!(!body.to_string().contains("<task-notification>"));
    }
    assert_eq!(
        requests(&log, true).len(),
        1,
        "the waiting agent never asks"
    );
}
