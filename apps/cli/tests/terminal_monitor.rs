//! Monitor in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seams AS2 and AS3): the replay of
//! fixtures/background/bg-monitor-tty-120x40.json (a watched command's call row, one event row
//! per line and the end row, delivered together in one notification Turn) and of
//! fixtures/background/bg-monitor-persistent-120x40.json (`persistent` true is no member of the
//! shell's schema and is dropped: the watch ends at its timeout of 1 s, and the line its command
//! prints later is never delivered).
//!
//! Check the Git Bash process itself at a harness checkpoint, before the Session can clean it
//! up, and again after exit. The harness's job contains the command even on a failed assertion.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    checkpoint, exit_by_ctrl_c_twice, forward, keys, keys_apart, post, row, sleep, text, tree,
    wait_exit, wait_for, wait_for_within, Probe, Step, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::process;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-haiku-5-5";
/// The events of one queued script ([`tool_use_script`], [`text_script`]).
const EVENTS: usize = 6;

/// How the watch should end, and where its process must already be gone.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Natural,
    Timeout,
    TaskStop,
    Interrupt,
    Session,
}

fn watch_pid(ws: &Path) -> Option<u32> {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if let Some(pid) = fs::read_to_string(ws.join(".ryuzi/watch.pid"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            return Some(pid);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

fn stopped(pid: u32) -> bool {
    let until = Instant::now() + Duration::from_secs(5);
    while !process::gone(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    process::gone(pid)
}

/// A recorded case: its fixture, the Provider's scripts in queue order, and the workspace.
struct Case {
    fixture: Json,
    probe: Probe,
    ws: std::path::PathBuf,
    mock: MockProvider,
}

impl Case {
    /// The recording `name` under fixtures/background/, its workspace trusted and its local
    /// settings written under `.ryuzi` (ADR 0005), the mock holding every reply of the Model
    /// until a step releases it, the Monitor call's input changed by `input` and the queue's
    /// entries `replaced` by their index.
    fn new(name: &str, input: impl Fn(&mut Value), replaced: &[(usize, String)]) -> Case {
        let fixture = common::fixture(&format!("background/{name}"));
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
        let local = fixture["seededFiles"]["{ws}\\.claude\\settings.local.json"].str();
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(ws.join(".ryuzi").join("settings.local.json"), local).unwrap();
        let root = probe.dir("mock");
        let mut args = vec![
            "--manual-ticks".to_owned(),
            "--target-model".to_owned(),
            MODEL.to_owned(),
        ];
        let scripts = fixture["launches"][0]["provider"]["scripts"].array();
        for (index, script) in scripts.iter().enumerate() {
            let message = script["id"].str();
            let queued = match script.get("toolUse") {
                _ if replaced.iter().any(|(at, _)| *at == index) => {
                    let (_, script) = replaced.iter().find(|(at, _)| *at == index).unwrap();
                    script.clone()
                }
                Some(call) => {
                    let mut given: Value = serde_json::from_str(&call["input"].to_text()).unwrap();
                    if call["name"].str() == "Monitor" {
                        input(&mut given);
                    }
                    let name = call["name"].str();
                    tool_use_script(message, call["id"].str(), name, &given.to_string())
                }
                None => text_script(message, script["text"].str()),
            };
            let path = root.join(format!("queue-{}.sse", index + 1));
            fs::write(&path, queued).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        Case {
            fixture,
            probe,
            ws,
            mock,
        }
    }

    /// Releases `scripts` held replies.
    fn tick(&self, label: &str, scripts: usize) -> Step {
        let url = format!(
            "{}/__mock/tick?n={}",
            self.mock.base_url(),
            scripts * EVENTS
        );
        post(label, &url)
    }

    /// Launches the shell with the recorded argv: the prompt `prompt`, the search and the
    /// Monitor call released, then `rest`, which ends with the exit.
    fn run(&self, prompt: &str, end: End, rest: Vec<Step>) -> common::shell::Capture {
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("start-idle", 1000),
            text("type", prompt),
            keys("submit", &["Enter"]),
            self.tick("search and call", 2),
            checkpoint(wait_for("started", "Monitor started · task ")),
        ];
        steps.extend(rest);
        let argv: Vec<&str> = self.fixture["argv"].array().iter().map(Json::str).collect();
        // Git Bash's native Windows PID, without changing the recorded Monitor command.
        let init = self.probe.dir("harness").join("watch.sh");
        fs::write(
            &init,
            r#"if [[ $BASH_EXECUTION_STRING == "eval "* ]]; then
    printf '%s\n' "$(</proc/$$/winpid)" > .ryuzi/watch.pid
fi
"#,
        )
        .unwrap();
        let extra = [
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("BASH_ENV", forward(&init)),
        ];
        let mut pid = None;
        let mut alive = false;
        let mut gone = None;
        let capture =
            self.probe.launch_observed(
                &argv,
                &self.ws,
                SIZE,
                &steps,
                &extra,
                |record| match record["label"].str() {
                    "started" => {
                        pid = watch_pid(&self.ws);
                        alive = pid.is_some_and(|p| !process::gone(p));
                    }
                    "interrupted" | "stopped" | "acked" | "held-command" => {
                        gone = pid.map(stopped);
                        if matches!(end, End::TaskStop | End::Timeout) {
                            fs::write(self.ws.join("release"), "").unwrap();
                        }
                    }
                    _ => {}
                },
            );
        let pid = pid.expect("watch recorded the native PID");
        if matches!(end, End::Interrupt | End::Session | End::TaskStop) {
            assert!(alive, "watch {pid} already gone at start");
        }
        if end != End::Session {
            assert_eq!(
                gone,
                Some(true),
                "watch {pid} still running before Session exit"
            );
        }
        assert!(process::gone(pid), "watch {pid} survived the Session");
        capture
    }

    /// The step `label`'s recorded rows, `{taskId}` written as `task`, without the completion
    /// rows, whose elapsed time and verb are observations.
    fn rows(&self, label: &str, task: &str) -> Vec<(usize, String)> {
        let steps = self.fixture["launches"][0]["steps"].array();
        let step = steps.iter().find(|step| step["label"].str() == label);
        let Json::Object(rows) = &step.unwrap()["rows"] else {
            panic!("no rows in {label}")
        };
        rows.iter()
            .map(|(at, text)| (at.parse().unwrap(), text.str().replace("{taskId}", task)))
            .filter(|(at, text)| (6..36).contains(at) && !text.starts_with("✻ "))
            .collect()
    }
}

/// The bodies of the requests the Model got.
fn model_requests(mock: MockProvider) -> Vec<Value> {
    mock.finish()
        .iter()
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL)
        .collect()
}

/// The task ID the call row of `screen` names after `Monitor started · task `.
fn task_of(screen: &Json) -> String {
    let rows = screen["rows"].strings();
    let line = rows
        .iter()
        .find_map(|line| line.split_once("Monitor started · task "))
        .unwrap_or_else(|| panic!("no start row: {rows:#?}"))
        .1;
    let id = line.split(' ').next().unwrap().to_owned();
    let form = id.len() == 9
        && id.starts_with('b')
        && id[1..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    assert!(form, "{id} is not of the form ^b[a-z0-9]{{8}}$");
    id
}

/// The text blocks of the last message of `body`, a user's.
fn last_texts(body: &Value) -> Vec<String> {
    let last = body["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "user");
    let blocks = last["content"].as_array().unwrap();
    blocks
        .iter()
        .map(|block| block["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The result the request `body` carries for the call `id`.
fn tool_result(body: &Value, id: &str) -> String {
    let messages = body["messages"].as_array().unwrap();
    let block = messages
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result for {id}"));
    assert_ne!(block["is_error"], true, "{block}");
    block["content"].as_str().unwrap().to_owned()
}

/// The task prefix is functional (also used by FILL). Check guidance by fact: the deadline,
/// source exit, one expiry notice, rearming, delivery without polling and how to stop early.
fn check_start(result: &str, task: &str, deadline: &str) {
    assert!(
        result.starts_with(&format!("Monitor started (task {task}, ")),
        "{result}"
    );
    for fact in [
        deadline,
        "exit",
        "one notice",
        "expiry",
        "again",
        "event",
        "poll",
        "sleep",
        "TaskStop",
    ] {
        assert!(result.contains(fact), "{fact} in {result}");
    }
}

/// What `text` holds between the tags `name`.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = format!("<{name}>");
    let rest = &text[text.find(&start)? + start.len()..];
    Some(&rest[..rest.find(&format!("</{name}>"))?])
}

/// The tags of the task notification `text` holds, by name, as the recordings list them.
fn notification(text: &str) -> Value {
    let mut fields = serde_json::Map::new();
    for name in [
        "task-id",
        "tool-use-id",
        "output-file",
        "status",
        "summary",
        "event",
    ] {
        if let Some(value) = tag(text, name) {
            fields.insert(name.to_owned(), json!(value));
        }
    }
    Value::Object(fields)
}

/// The `toolUseResult` the Session's journal under `profile` keeps for the call `id`.
fn journaled(profile: &Path, id: &str) -> Value {
    let root = profile.join("projects");
    let path = tree(&root)
        .into_iter()
        .find(|path| path.ends_with(".jsonl"))
        .expect("a journal");
    let records: Vec<Value> = fs::read_to_string(root.join(path))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let result = records.iter().find(|record| {
        record["message"]["content"][0]["tool_use_id"] == id
            && record.get("toolUseResult").is_some()
    });
    result.unwrap_or_else(|| panic!("no result record for {id}"))["toolUseResult"].clone()
}

/// The recorded value `value`, `{taskId}` written as `task`.
fn with_task(value: &Json, task: &str) -> Value {
    serde_json::from_str(&value.to_text().replace("{taskId}", task)).unwrap()
}

/// fixtures/background/bg-monitor-tty-120x40.json, steps MON_T1 to MON_END: the Monitor call of
/// the recorded queue runs the three-second command in the shell; its row and the start row with
/// the task and the timeout come at once, and once the reply held 7000 ms has ended, the three
/// events and the end arrive in one notification Turn of four blocks, each with its row. The
/// prose of the notices is Ryuzi's own (ADR 0025); the task, the status, the summaries and the
/// events are compared as recorded.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_shows_a_monitors_lines_as_event_rows_and_its_end() {
    let case = Case::new("bg-monitor-tty-120x40.json", |_| {}, &[]);
    let capture = case.run(
        "MON_PROBE",
        End::Natural,
        vec![
            checkpoint(sleep("held-command", 7000)),
            case.tick("watching and the notification turn", 5),
            wait_for_within("MON_END", "● Ack 1.", 20_000),
            sleep("MON_END-idle", 1500),
        ]
        .into_iter()
        .chain(exit_by_ctrl_c_twice())
        .collect(),
    );
    assert_eq!(capture.exit_code(), 0);
    let screen = capture.screen("MON_END-idle");
    let task = task_of(screen);
    // The two call rows are already visible before the held reply is released.
    for (at, recorded) in case
        .rows("MON_T1", &task)
        .into_iter()
        .filter(|(at, _)| matches!(at, 8 | 9))
    {
        assert_eq!(
            row(capture.screen("started"), at),
            recorded,
            "MON_T1 row {at}"
        );
    }
    for (at, recorded) in case.rows("MON_END", &task) {
        assert_eq!(row(screen, at), recorded, "MON_END row {at}");
    }

    let expected = &case.fixture["expected"];
    let call = case.fixture["launches"][0]["provider"]["scripts"][1]["toolUse"]["id"].str();
    assert_eq!(
        journaled(&case.probe.profile, call),
        with_task(&expected["journal"]["toolUseResults"][1]["value"], &task)
    );
    let bodies = model_requests(case.mock);
    assert_eq!(
        bodies.len(),
        expected["providerRequests"].integer() as usize
    );
    let result = tool_result(&bodies[2], call);
    check_start(&result, &task, "10s");
    let blocks = last_texts(&bodies[3]);
    let mut told: Vec<Value> = blocks.iter().map(|text| notification(text)).collect();
    // Check the actual output path before replacing its run-dependent components.
    let file = &mut told.last_mut().unwrap()["output-file"];
    let relative = Path::new(file.as_str().unwrap())
        .strip_prefix(case.probe.temp.join("ryuzi"))
        .unwrap();
    let parts: Vec<_> = relative.iter().map(|p| p.to_str().unwrap()).collect();
    assert_eq!(parts.len(), 4);
    assert!(regex::Regex::new("^[0-9a-f]{16}$")
        .unwrap()
        .is_match(parts[0]));
    assert!(regex::Regex::new("^[0-9a-f-]{36}$")
        .unwrap()
        .is_match(parts[1]));
    *file = json!(format!(
        r"{{temp}}\claude\{{hex16}}\{{sessionId}}\{}\{}",
        parts[2], parts[3]
    ));
    let recorded: Vec<Value> = expected["notifications"]
        .array()
        .iter()
        .map(|notice| with_task(&notice["taskNotification"], &task))
        .collect();
    assert_eq!(told, recorded);
    assert!(tree(&case.ws).iter().all(|path| path.starts_with(".ryuzi")));
}

/// fixtures/background/bg-monitor-persistent-120x40.json: the shell's Monitor schema is the
/// bounded one, with no `persistent` member and the shell's cap in the timeout's description, so
/// a call with `persistent` true and `timeout_ms` 1000 starts a watch of 1 s. Its start result
/// reports `timeoutMs` 1000 and `persistent` false (fixtures/background/bg-monitor-tty-120x40.json
/// is the control with the member left out), the watch expires after 1 s with one notice, whose
/// row is cut at the screen's edge, and the line its command prints three seconds after it
/// started is never delivered. Gate that write until the acknowledgement so scheduling cannot
/// race the keeper. The PID must already be gone before the gate opens.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_drops_persistent_and_stops_the_watch_at_its_timeout() {
    let case = Case::new(
        "bg-monitor-persistent-120x40.json",
        |input| {
            input["command"] = json!("sleep 3; until test -f release; do sleep .1; done; echo MON_LATE; echo late > late.txt; sleep 4")
        },
        &[],
    );
    let capture = case.run(
        "PER_PROBE",
        End::Timeout,
        vec![
            sleep("held", 5000),
            case.tick("watching and the notification turn", 5),
            checkpoint(wait_for_within("acked", "● Ack 1.", 20_000)),
            sleep("PER_END", 4000),
        ]
        .into_iter()
        .chain(exit_by_ctrl_c_twice())
        .collect(),
    );
    assert_eq!(capture.exit_code(), 0);
    let screen = capture.screen("PER_END");
    let task = task_of(screen);
    for (at, recorded) in case.rows("PER_END", &task) {
        assert_eq!(row(screen, at), recorded, "PER_END row {at}");
    }
    assert!(
        !case.ws.join("late.txt").exists(),
        "the command outlived its timeout"
    );

    let expected = &case.fixture["expected"];
    let call = case.fixture["launches"][0]["provider"]["scripts"][1]["toolUse"]["id"].str();
    assert_eq!(
        journaled(&case.probe.profile, call),
        with_task(&expected["journal"]["toolUseResults"][1]["value"], &task)
    );
    let control = common::fixture("background/bg-monitor-tty-120x40.json");
    assert_eq!(
        control["expected"]["journal"]["toolUseResults"][1]["value"]["persistent"].bool(),
        journaled(&case.probe.profile, call)["persistent"]
            .as_bool()
            .unwrap()
    );
    let bodies = model_requests(case.mock);
    assert_eq!(
        bodies.len(),
        expected["providerRequests"].integer() as usize
    );
    for body in &bodies {
        assert!(
            !body.to_string().contains("MON_LATE\\n")
                && !body.to_string().contains("<event>MON_LATE")
        );
    }
    let definition = bodies[1]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "Monitor")
        .expect("Monitor is offered once loaded");
    let recorded = &expected["definitions"]["Monitor"];
    // Command source, delivery, lifetime and stopping are the description's required facts.
    let description = definition["description"].as_str().unwrap();
    for fact in ["command", "event", "notification", "timeout_ms", "TaskStop"] {
        assert!(description.contains(fact), "{fact} in {description}");
    }
    let properties: Vec<&String> = definition["input_schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(
        properties,
        recorded["properties"].strings().iter().collect::<Vec<_>>()
    );
    assert_eq!(
        definition["input_schema"]["required"],
        with_task(&recorded["required"], &task)
    );
    // The facts of the timeout's description: its default and the shell's cap.
    let timeout = definition["input_schema"]["properties"]["timeout_ms"]["description"]
        .as_str()
        .unwrap();
    assert!(
        timeout.contains("300000") && timeout.contains("1800000"),
        "{timeout}"
    );
    let result = tool_result(&bodies[2], call);
    check_start(&result, &task, "1s");
    let blocks = last_texts(&bodies[3]);
    assert_eq!(blocks.len(), 1);
    let mut told = notification(&blocks[0]);
    let mut recorded = with_task(&expected["notifications"][0]["taskNotification"], &task);
    // Only the screen uses the recorded sentence. Both notices report expiry, no events,
    // rearming the watch and widening the filter.
    for notice in [&mut told, &mut recorded] {
        let event = notice.as_object_mut().unwrap().remove("event").unwrap();
        let event = event.as_str().unwrap().to_lowercase();
        for fact in ["expired", "1s", "no events", "watch", "filter"] {
            assert!(event.contains(fact), "{fact} in {event}");
        }
    }
    assert_eq!(told, recorded);
}

/// A PreToolUse hook that puts the ID of the last monitor the transcript names into a TaskStop
/// call's `task_id`, which the mock cannot know when its queue is written
/// (apps/cli/tests/print/monitor.rs, `FILL`).
const FILL: &str = r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o 'Monitor started (task b[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*task //')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

/// TaskStop with the ID the Monitor result gave ends a shell's watch as print mode's (ADR 0070,
/// ADR 0092; not measured: the comparator's queue cannot name the generated ID): its result is
/// the stop's object as text. Hold the command at a gate until the stop is acknowledged, even
/// if the Provider or hook takes several seconds. The stopped process cannot print another line.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn task_stop_ends_a_shells_watch_and_nothing_follows() {
    let command = "until test -f release; do sleep .1; done; echo late > late.txt; echo LATE";
    // The recorded queue loads TaskStop too, and its third reply becomes the TaskStop call.
    let search = json!({"query": "select:Monitor,TaskStop"}).to_string();
    let stop = json!({"task_id": "filled by the hook"}).to_string();
    let replaced = [
        (
            0,
            tool_use_script("msg_stop_1", "toolu_search", "ToolSearch", &search),
        ),
        (
            2,
            tool_use_script("msg_stop_3", "toolu_stop", "TaskStop", &stop),
        ),
    ];
    let case = Case::new(
        "bg-monitor-tty-120x40.json",
        |input| {
            input["command"] = json!(command);
            input["timeout_ms"] = json!(180_000);
        },
        &replaced,
    );
    let hook = case.probe.dir("harness").join("fill.sh");
    fs::write(&hook, FILL).unwrap();
    let hook = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
    let settings = json!({"theme": "auto", "disableAutoMode": "disable",
        "hooks": {"PreToolUse": [{"matcher": "TaskStop", "hooks": [hook]}]}});
    case.probe.write_settings(&settings.to_string());
    let capture = case.run(
        "STOP_PROBE",
        End::TaskStop,
        vec![
            // Reproduce a Provider that takes longer than the old command's three-second wait.
            sleep("slow provider", 3500),
            case.tick("the stop, the reply and any later Turn", 4),
            // The hook starts eight processes before the call runs.
            checkpoint(wait_for("stopped", "● Ack 1.")),
            sleep("STOP_END", 6000),
        ]
        .into_iter()
        .chain(exit_by_ctrl_c_twice())
        .collect(),
    );
    assert_eq!(capture.exit_code(), 0);
    let task = task_of(capture.screen("STOP_END"));
    let bodies = model_requests(case.mock);
    let result = tool_result(&bodies[3], "toolu_stop");
    assert_eq!(
        bodies.len(),
        4,
        "no notification Turn after the stop: {result}"
    );
    let stopped: Value = serde_json::from_str(&result).unwrap();
    let message = format!("Successfully stopped task: {task} ({command})");
    assert_eq!(
        stopped,
        json!({"message": message, "task_id": task, "task_type": "local_bash", "command": command})
    );
    for body in &bodies {
        assert!(
            !body.to_string().contains("<event>"),
            "an event after the stop"
        );
    }
    assert!(
        !case.ws.join("late.txt").exists(),
        "the command outlived TaskStop"
    );
}

fn held_watch() -> Case {
    Case::new(
        "bg-monitor-tty-120x40.json",
        |input| {
            input["command"] = json!("sleep 120");
            input["timeout_ms"] = json!(180_000);
        },
        &[],
    )
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn interrupting_the_launching_turn_stops_its_monitor() {
    let case = held_watch();
    let steps = [
        keys("interrupt", &["Esc"]),
        checkpoint(wait_for(
            "interrupted",
            "Interrupted · What should Ryuzi do instead?",
        )),
    ];
    let capture = case.run(
        "INTERRUPT_PROBE",
        End::Interrupt,
        steps.into_iter().chain(exit_by_ctrl_c_twice()).collect(),
    );
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ending_the_session_stops_a_running_monitor() {
    let case = held_watch();
    let steps = vec![
        case.tick("reply", 1),
        wait_for("idle", "● Watching."),
        keys_apart("quit", &["Ctrl+C", "Ctrl+C"], 100),
        wait_for("dialog", "Exit and stop tasks"),
        keys("confirm", &["Enter"]),
        wait_exit("exit"),
    ];
    let capture = case.run("EXIT_PROBE", End::Session, steps);
    assert_eq!(capture.exit_code(), 0);
}
