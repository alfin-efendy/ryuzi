//! Monitor in print mode, with the packaged binary against the mock Provider and a real shell:
//! the replay of fixtures/background/bg-monitor-print.json, and what that recording does not
//! cover: standard error, the timeout, a stop, an event within a Turn, the wait after a Turn,
//! refusals, the permission decisions, json output and a reopened Session. What a watched
//! command's file holds is the output adapter's test, since a run removes its task files when it
//! ends.

use super::{feed, forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Held while a run lasts, so that the runs of this file, whose commands are timed, never
/// overlap.
static RUNS: Mutex<()> = Mutex::new(());

const STREAM: [&str; 3] = ["--output-format", "stream-json", "--verbose"];
const JSON: [&str; 2] = ["--output-format", "json"];

/// What a monitor's event says before its task, and what a background command's end says.
const EVENT: &str = "A monitor sent an event. Ryuzi sent this notice on its own: no user wrote \
                     it, and it neither answers a question nor approves anything.";
const ENDED: &str = "A background command ended. Ryuzi sent this notice on its own: no user \
                     wrote it, and it neither answers a question nor approves anything.";

/// A PreToolUse hook that puts the ID of the last monitor the transcript names into a TaskStop
/// call's `task_id`, which the mock cannot know when its queue is written.
const FILL: &str = r#"input=$(cat)
transcript=$(printf '%s' "$input" | sed -e 's/.*"transcript_path": *"//' -e 's/".*//' -e 's/\\\\/\\/g')
id=$(grep -o 'Monitor started (task b[a-z0-9]*' "$(cygpath -u "$transcript")" | tail -n 1 | sed 's/.*task //')
printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"task_id":"%s"}}}' "$id"
"#;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/bg-monitor-print.json"
    ))
    .unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().unwrap().iter();
    items
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

/// The recorded argv's prompt and Model, then `rest`.
fn argv(rest: &[&str]) -> Vec<String> {
    let mut argv = strings(&recorded()["argv"]);
    argv.truncate(4);
    argv.extend(rest.iter().map(|arg| arg.to_string()));
    argv
}

/// The call ID of the queue's entry `n`, counted from 1.
fn id(n: usize) -> String {
    format!("toolu_monitor_{n}")
}

/// The mock script of the queue's entry `n`: a call of `name` with `input`.
fn call(n: usize, name: &str, input: Value) -> String {
    let message = format!("msg_monitor_{n}");
    tool_use_script(&message, &id(n), name, &input.to_string())
}

/// The mock script of the queue's entry `n`: the reply `text`.
fn text(n: usize, text: &str) -> String {
    text_script(&format!("msg_monitor_{n}"), text)
}

/// A Monitor input for `command`, described as `m`.
fn monitor(command: &str, timeout_ms: u64) -> Value {
    json!({"command": command, "description": "m", "timeout_ms": timeout_ms})
}

/// The queue that loads Monitor and TaskStop, calls Monitor with `input` as entry 2 and answers
/// `Watching.`; every later request gets the mock's own reply.
fn watching(input: Value) -> Vec<String> {
    vec![
        call(1, "ToolSearch", json!({"query": "select:Monitor,TaskStop"})),
        call(2, "Monitor", input),
        text(3, "Watching."),
    ]
}

/// A trusted workspace whose local settings hold `permissions`.
pub(super) fn workspace(permissions: Value) -> FreshDirs {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let folder = dirs.workspace.join(".ryuzi");
    fs::create_dir_all(&folder).unwrap();
    let settings = json!({ "permissions": permissions });
    fs::write(folder.join("settings.local.json"), settings.to_string()).unwrap();
    dirs
}

/// One finished run: its stdout, the bodies of the requests it sent, and how long it took.
struct Run {
    stdout: String,
    bodies: Vec<Value>,
    took: Duration,
}

impl Run {
    /// The stream-json records.
    fn records(&self) -> Vec<Value> {
        let lines = self.stdout.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The result of json output: its one line.
    fn result(&self) -> Value {
        let line = self.stdout.strip_suffix('\n').expect("a final LF");
        serde_json::from_str(line).unwrap()
    }
}

/// Starts the mock with the options `mock`, answering with `queue` in order.
pub(super) fn provider(dirs: &FreshDirs, mock: &[&str], queue: &[String]) -> MockProvider {
    let mut args: Vec<String> = mock.iter().map(|arg| arg.to_string()).collect();
    for (n, script) in queue.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(dirs.harness(), &args)
}

/// Runs `argv` in `dirs` with stdin at EOF against `mock` and expects the run to succeed with
/// nothing on stderr: its stdout, and how long it took. `shown` gets each line as it comes.
fn print(
    dirs: &FreshDirs,
    argv: &[String],
    mock: &MockProvider,
    shown: &Mutex<String>,
) -> (String, Duration) {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let (output, took) = {
        let _turn = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
        let started = Instant::now();
        (feed_shown(&mut command, shown), started.elapsed())
    };
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    (stdout, took)
}

/// [`feed`] with no input, whose stdout is added to `shown` line by line while it runs.
fn feed_shown(command: &mut Command, shown: &Mutex<String>) -> Output {
    let piped = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = piped.stdin(Stdio::null()).spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    std::thread::scope(|scope| {
        let read = scope.spawn(|| {
            let mut stdout = BufReader::new(stdout);
            let mut all = Vec::new();
            loop {
                let start = all.len();
                if stdout.read_until(b'\n', &mut all).unwrap() == 0 {
                    return all;
                }
                let line = String::from_utf8_lossy(&all[start..]);
                shown.lock().unwrap().push_str(&line);
            }
        });
        let mut output = child.wait_with_output().unwrap();
        output.stdout = read.join().unwrap();
        output
    })
}

/// Stops `mock`: the bodies of the requests it got, in order.
pub(super) fn bodies(mock: MockProvider) -> Vec<Value> {
    let requests = mock.finish();
    let bodies = requests.iter();
    bodies
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect()
}

/// One run of `argv` in `dirs` against a mock of its own, started with `mock` and answering
/// with `queue` in order.
fn launch(dirs: &FreshDirs, argv: &[String], mock: &[&str], queue: &[String]) -> Run {
    let mock = provider(dirs, mock, queue);
    let (stdout, took) = print(dirs, argv, &mock, &Mutex::default());
    Run {
        stdout,
        bodies: bodies(mock),
        took,
    }
}

/// One run of `argv` in `dirs` against a mock of its own that answers with `queue` in order and
/// holds every streamed event (`--manual-ticks`). The events are released one at a time until a
/// request arrives whose body holds `marker`; `held` then gets that request's body while its
/// reply is held, at most one event of it released, with the stdout so far and the mock, and after
/// it everything is released.
fn launch_held<T>(
    dirs: &FreshDirs,
    argv: &[String],
    queue: &[String],
    marker: &str,
    held: impl FnOnce(&Value, &Mutex<String>, &MockProvider) -> T,
) -> (Run, T) {
    let mock = provider(dirs, &["--manual-ticks"], queue);
    let shown = Mutex::default();
    let ((stdout, took), seen) = std::thread::scope(|scope| {
        let run = scope.spawn(|| print(dirs, argv, &mock, &shown));
        let waited = Instant::now();
        let mut granted = 0;
        let body = loop {
            assert!(
                !run.is_finished(),
                "the run ended before {marker:?} was sent"
            );
            assert!(waited.elapsed() < Duration::from_secs(120), "{marker:?}");
            let log = mock.log();
            let of = |kind: &'static str| {
                log.iter()
                    .filter(move |record| record["type"].str() == kind)
            };
            let sent = of("request").find(|request| request["bodyUtf8"].str().contains(marker));
            if let Some(request) = sent {
                break serde_json::from_str(request["bodyUtf8"].str()).unwrap();
            }
            // One event at a time, so that the reply to the awaited request stays held.
            if of("event").count() == granted {
                mock.tick(1);
                granted += 1;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let seen = held(&body, &shown, &mock);
        mock.tick(100_000);
        (run.join().expect("the run"), seen)
    });
    let run = Run {
        stdout,
        bodies: bodies(mock),
        took,
    };
    (run, seen)
}

/// The one text block of the last message of the request `body`.
fn last_text(body: &Value) -> &str {
    let message = body["messages"].as_array().unwrap().last().unwrap();
    let blocks = message["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    blocks[0]["text"].as_str().unwrap()
}

/// [`launch`] in a new [`workspace`] whose permissions are `rules`.
fn run_in(rules: Value, argv: &[String], mock: &[&str], queue: &[String]) -> (Run, FreshDirs) {
    let dirs = workspace(rules);
    (launch(&dirs, argv, mock, queue), dirs)
}

/// The tool_result for the call `id` that request `index` (from 0) sends.
fn sent_result(run: &Run, index: usize, id: &str) -> Value {
    let messages = run.bodies[index]["messages"].as_array().unwrap();
    let mut blocks = messages
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten();
    blocks
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result for {id} in request {index}"))
        .clone()
}

/// The monitor the call `id` started, by the result request 3 sends: the recorded text with the
/// timeout as `expires` and a task ID of the recorded form, which is returned.
fn task(run: &Run, id: &str, expires: &str) -> String {
    let result = sent_result(run, 2, id);
    assert!(result.get("is_error").is_none(), "{result}");
    let content = result["content"].as_str().unwrap();
    let rest = content.strip_prefix("Monitor started (task ");
    let (task, _) = rest.and_then(|rest| rest.split_once(',')).expect(content);
    let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    assert!(
        task.len() == 9 && task.starts_with('b') && task.bytes().all(plain),
        "{task}"
    );
    assert_eq!(
        content,
        format!(
            "Monitor started (task {task}, expires in {expires} unless the source ends first; \
             you get one notice at expiry — re-arm if you still need the watch). You will be \
             notified on each event. Keep working — do not poll or sleep. Events may arrive \
             while you are waiting for the user — an event is not their reply."
        )
    );
    task.to_owned()
}

/// The notice of the event `event` of the monitor `task`.
fn event_notice(task: &str, event: &str) -> String {
    format!(
        "{EVENT}\n\n<task-notification>\n<task-id>{task}</task-id>\n<summary>Monitor event: \
         \"m\"</summary>\n<event>{event}</event>\n</task-notification>"
    )
}

/// A notice as the prompt of a Turn of its own.
fn reminder(notice: &str) -> String {
    format!("<system-reminder>\n{notice}\n</system-reminder>")
}

/// The prompt of the notification Turn that request `index` (from 0) starts: the one text block
/// of its last user message.
fn prompt(run: &Run, index: usize) -> &str {
    let messages = run.bodies[index]["messages"].as_array().unwrap();
    let message = messages.last().unwrap();
    assert_eq!(message["role"], "user");
    let blocks = message["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    blocks[0]["text"].as_str().unwrap()
}

/// What `text` holds between the tags `name`.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{name}>"))?;
    let (inner, _) = rest.split_once(&format!("</{name}>"))?;
    Some(inner)
}

/// The one system record of `subtype`.
fn system<'a>(records: &'a [Value], subtype: &str) -> &'a Value {
    let mut found = records
        .iter()
        .filter(|record| record["type"] == "system" && record["subtype"] == subtype);
    let record = found.next().unwrap_or_else(|| panic!("no {subtype}"));
    assert!(found.next().is_none(), "more than one {subtype}");
    record
}

/// Where the user record of the call `id`'s result is among `records`.
fn user_record(records: &[Value], id: &str) -> usize {
    let of_call = |record: &Value| {
        record["type"] == "user" && record["message"]["content"][0]["tool_use_id"] == id
    };
    let found = records.iter().position(of_call);
    found.unwrap_or_else(|| panic!("no user record for {id}"))
}

fn results(records: &[Value]) -> Vec<&Value> {
    let results = records.iter();
    results
        .filter(|record| record["type"] == "result")
        .collect()
}

/// The toolUseResult the Session's journal keeps for the call `id`.
pub(super) fn journaled(dirs: &FreshDirs, id: &str) -> Value {
    let mut entries = dirs.entries("config").into_iter();
    let journal = entries.find(|entry| entry.ends_with(".jsonl"));
    let text = fs::read_to_string(dirs.dir("config").join(journal.expect("a journal"))).unwrap();
    let mut records = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap());
    let record = records.find(|record| record["message"]["content"][0]["tool_use_id"] == id);
    record.expect("the call's result")["toolUseResult"].clone()
}

/// What the recorded placeholders stand for in a run: the monitor's task, and its run and output
/// file once a record has named them.
struct Known<'a> {
    task: &'a str,
    run: Option<String>,
    file: Option<String>,
}

impl Known<'_> {
    /// Checks `actual` against `recorded`: the same members in the same order, but for the
    /// volatile ones, and the same values, a placeholder standing for what the run gave.
    fn check(&mut self, actual: &Value, recorded: &Value, context: &str) {
        const VOLATILE: [&str; 3] = ["uuid", "session_id", "written_at"];
        match recorded {
            Value::Object(members) => {
                let names = actual.as_object().expect(context).keys();
                let names: Vec<&String> = names
                    .filter(|name| !VOLATILE.contains(&name.as_str()))
                    .collect();
                assert_eq!(names, members.keys().collect::<Vec<_>>(), "{context}");
                for (name, value) in members {
                    self.check(&actual[name], value, &format!("{context}: {name}"));
                }
            }
            Value::Array(items) => {
                let actual = actual.as_array().expect(context);
                assert_eq!(actual.len(), items.len(), "{context}");
                for (actual, item) in actual.iter().zip(items) {
                    self.check(actual, item, context);
                }
            }
            Value::String(text) if text == "{taskId}" => assert_eq!(actual, self.task, "{context}"),
            Value::String(text) if text == "{epochMs}" => {
                assert!(actual.as_u64().is_some_and(|ms| ms > 0), "{context}")
            }
            Value::String(text) if text == "{runId}" => {
                let run = actual.as_str().expect(context);
                assert_eq!(self.run.get_or_insert_with(|| run.to_owned()), run);
            }
            Value::String(text) if text.ends_with("{taskId}.output") => {
                let file = actual.as_str().expect(context);
                assert!(file.ends_with(&format!("{}.output", self.task)), "{file}");
                self.file = Some(file.to_owned());
            }
            Value::Number(_) if context.ends_with(": duration_ms") => {
                assert!(actual.is_u64(), "{context}")
            }
            _ => assert_eq!(actual, recorded, "{context}"),
        }
    }
}

/// The reply `text` as [`text_script`], each letter an event of its own.
fn by_letter(message: &str, text: &str) -> String {
    let whole = text_script(message, text);
    let events: Vec<&str> = whole.split_inclusive("\n\n").collect();
    let delta = (events.iter()).position(|event| event.contains("text_delta"));
    let (before, rest) = events.split_at(delta.expect("the text's event"));
    let quoted = |text: &str| json!(text).to_string();
    let letters = text
        .chars()
        .map(|letter| rest[0].replace(&quoted(text), &quoted(&letter.to_string())));
    before.concat() + &letters.collect::<String>() + &rest[1..].concat()
}

/// Whether a file below `folder` holds `text`.
fn printed(folder: &Path, text: &str) -> bool {
    fs::read_dir(folder).into_iter().flatten().any(|entry| {
        let path = entry.expect("an entry").path();
        match path.is_dir() {
            true => printed(&path, text),
            false => fs::read_to_string(path).is_ok_and(|content| content.contains(text)),
        }
    })
}

/// bg-monitor-print.json: the recorded queue, argv and allow rules. The command's three lines
/// come 0.4 s apart instead of 1 s and the mock holds the reply to the request after its start
/// until the command has printed them, then sends it letter by letter until the command's end is
/// on stdout: a run tells an end with the next part of a reply. Stdout
/// has the recorded records in the recorded order, the start's result is the recorded text and
/// its object the recorded one, in the user record and in the journal, each line is an event
/// whose notice starts a Turn of its own after the Turn, the end's notification comes last,
/// and only its result names the task's run.
#[test]
fn print_replays_the_recorded_monitor() {
    let recorded = recorded();
    let expected = &recorded["expected"];
    let seeded = recorded["seededFiles"].as_object().unwrap().values().next();
    let seeded: Value = serde_json::from_str(seeded.unwrap().as_str().unwrap()).unwrap();
    let entries = recorded["provider"]["queueEvents"].as_array().unwrap();
    let scripts = entries.iter().enumerate().map(|(n, entry)| {
        let message = format!("msg_monitor_{}", n + 1);
        match entry.get("queuedToolUse") {
            Some(call) => {
                let input = call["input"].to_string().replace("sleep 1", "sleep 0.4");
                let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
                tool_use_script(&message, id, name, &input)
            }
            None if n == 2 => by_letter(&message, entry["text"].as_str().unwrap()),
            None => text_script(&message, entry["text"].as_str().unwrap()),
        }
    });
    let queue: Vec<String> = scripts.collect();
    let call = entries[1]["queuedToolUse"]["id"].as_str().unwrap();
    let dirs = workspace(seeded["permissions"].clone());
    let ended = |_: &Value, shown: &Mutex<String>, mock: &MockProvider| {
        let waited = Instant::now();
        let until = |met: &dyn Fn() -> bool, limit: u64| {
            let from = Instant::now();
            while !met() && from.elapsed() < Duration::from_secs(limit) {
                assert!(waited.elapsed() < Duration::from_secs(60), "{shown:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        until(&|| printed(dirs.dir("temp"), "MON_3"), 60);
        // The start and the end each change the background tasks.
        let changed = r#""subtype":"background_tasks_changed""#;
        let told = || shown.lock().unwrap().matches(changed).count() == 2;
        while !told() {
            mock.tick(1);
            until(&told, 1);
        }
    };
    let argv = strings(&recorded["argv"]);
    let (run, ()) = launch_held(&dirs, &argv, &queue, "Monitor started (task", ended);

    assert_eq!(run.bodies.len() as u64, expected["providerRequests"]);
    let records = run.records();
    let kinds: Vec<String> = records
        .iter()
        .map(|record| match record["subtype"].as_str() {
            Some(subtype) => format!("{}/{subtype}", record["type"].as_str().unwrap()),
            None => record["type"].as_str().unwrap().to_owned(),
        })
        .collect();
    assert_eq!(kinds, strings(&expected["stdoutSequence"]));

    let task = task(&run, call, "10s");
    let mut known = Known {
        task: &task,
        run: None,
        file: None,
    };
    let told: Vec<&Value> = records
        .iter()
        .filter(|record| record["type"] == "system" && record["subtype"] != "init")
        .collect();
    let task_records = expected["taskRecords"].as_array().unwrap();
    assert_eq!(told.len(), task_records.len());
    for (at, (told, recorded)) in told.iter().zip(task_records).enumerate() {
        known.check(told, recorded, &format!("task record {at}"));
    }
    let (run_id, file) = (known.run.unwrap(), known.file.unwrap());

    let started = &records[user_record(&records, call)];
    let object = json!({"taskId": task, "timeoutMs": 10000, "persistent": false});
    assert_eq!(started["tool_use_result"].to_string(), object.to_string());
    assert_eq!(journaled(&dirs, call).to_string(), object.to_string());
    assert_eq!(
        started["tool_result_meta"][0]["permission_decision"],
        json!({"decision": "accept", "source": "user_permanent", "reason_type": "rule"})
    );

    for (index, line) in [(3, "MON_1"), (4, "MON_2"), (5, "MON_3")] {
        assert_eq!(prompt(&run, index), reminder(&event_notice(&task, line)));
    }
    let end = format!(
        "{ENDED}\n\n<task-notification>\n<task-id>{task}</task-id>\n<tool-use-id>{call}\
         </tool-use-id>\n<output-file>{file}</output-file>\n<status>completed</status>\n\
         <summary>Monitor \"m\" stream ended</summary>\n</task-notification>"
    );
    assert_eq!(prompt(&run, 6), reminder(&end));

    let results = results(&records);
    let recorded = expected["resultRecords"].as_array().unwrap();
    assert_eq!(results.len(), recorded.len());
    for (at, (result, recorded)) in results.iter().zip(recorded).enumerate() {
        for (name, value) in recorded.as_object().unwrap() {
            if name != "origin" {
                assert_eq!(&result[name], value, "result {at}: {name}");
            }
        }
        let origin = recorded.get("origin").map(|origin| {
            let mut origin = origin.clone();
            if origin.get("runId").is_some() {
                origin["runId"] = json!(run_id);
            }
            origin.to_string()
        });
        let actual = result.get("origin").map(Value::to_string);
        assert_eq!(actual, origin, "result {at}");
    }
    assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
}

/// What a monitor's command writes to standard error is no event and reaches no request: the
/// line on standard output is the one event, and the end follows it.
#[test]
fn print_sends_no_event_for_standard_error() {
    let command = "echo E1 >&2; echo O1; sleep 1; echo E2 >&2";
    let queue = watching(monitor(command, 10000));
    let (run, _dirs) = run_in(json!({"allow": ["Monitor"]}), &argv(&STREAM), &[], &queue);
    assert_eq!(run.bodies.len(), 5);
    let task = task(&run, &id(2), "10s");
    assert_eq!(prompt(&run, 3), reminder(&event_notice(&task, "O1")));
    let end = prompt(&run, 4);
    assert_eq!(tag(end, "status"), Some("completed"));
    assert_eq!(tag(end, "summary"), Some("Monitor \"m\" stream ended"));
    assert_eq!(tag(end, "event"), None);
    for body in &run.bodies {
        assert!(!body.to_string().contains("[stderr]"));
    }
}

/// A monitor whose command still runs at its timeout is stopped then, long before the command's
/// sixty seconds: after its event comes one more, the notice of the expiry, stdout tells the
/// task killed and its notification stopped with its description, as for a stop, and neither
/// notification Turn's result names a run.
#[test]
fn print_stops_a_monitor_at_its_timeout() {
    let queue = watching(monitor("echo EX_1; sleep 60", 3000));
    let (run, dirs) = run_in(json!({"allow": ["Monitor"]}), &argv(&STREAM), &[], &queue);
    assert!(run.took < Duration::from_secs(40), "{:?}", run.took);
    assert_eq!(run.bodies.len(), 5);
    let task = task(&run, &id(2), "3s");
    assert_eq!(prompt(&run, 3), reminder(&event_notice(&task, "EX_1")));
    let expired = "[Monitor expired after 3s with 1 event delivered. Re-arm it if you still need \
                   the watch.]";
    assert_eq!(prompt(&run, 4), reminder(&event_notice(&task, expired)));
    let records = run.records();
    assert_eq!(
        system(&records, "task_updated")["patch"]["status"],
        "killed"
    );
    let notified = system(&records, "task_notification");
    assert_eq!(notified["status"], "stopped");
    assert_eq!(notified["summary"], "m");
    let results = results(&records);
    assert_eq!(results.len(), 3);
    assert!(results[0].get("origin").is_none());
    let origin = json!({"kind": "task-notification", "producer": "session-task"});
    for result in &results[1..] {
        assert_eq!(result["origin"].to_string(), origin.to_string());
    }
    assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
}

/// TaskStop with the ID the Monitor result gave ends the monitor as it ends a background
/// command: the result is the stop's object as text, stdout tells the task killed and its
/// notification stopped before the call's user record, and the run ends with the Turn, long
/// before the command's sixty seconds, with no notification Turn.
#[test]
fn print_task_stop_ends_a_monitor_and_no_notification_follows() {
    let command = "echo S1; sleep 60";
    let queue = [
        call(1, "ToolSearch", json!({"query": "select:Monitor,TaskStop"})),
        call(2, "Monitor", monitor(command, 10000)),
        call(3, "TaskStop", json!({"task_id": "filled by the hook"})),
        text(4, "Stopped."),
    ];
    let dirs = workspace(json!({"allow": ["Monitor", "TaskStop"]}));
    let hook = dirs.harness().join("fill.sh");
    fs::write(&hook, FILL).unwrap();
    let hook = json!({"type": "command", "command": format!("bash '{}'", forward(&hook))});
    let settings = json!({"hooks": {"PreToolUse": [{"matcher": "TaskStop", "hooks": [hook]}]}});
    fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let run = launch(&dirs, &argv(&STREAM), &[], &queue);

    assert!(run.took < Duration::from_secs(40), "{:?}", run.took);
    assert_eq!(run.bodies.len(), 4);
    let task = task(&run, &id(2), "10s");
    let result = sent_result(&run, 3, &id(3));
    assert!(result.get("is_error").is_none(), "{result}");
    let stopped: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    let message = format!("Successfully stopped task: {task} ({command})");
    assert_eq!(
        stopped.to_string(),
        json!({"message": message, "task_id": task, "task_type": "local_bash",
            "command": command})
        .to_string()
    );
    let records = run.records();
    let stop = user_record(&records, &id(3));
    let updated = system(&records, "task_updated");
    assert_eq!(updated["patch"]["status"], "killed");
    let notified = system(&records, "task_notification");
    assert_eq!(notified["status"], "stopped");
    assert_eq!(notified["summary"], "m");
    for record in [updated, notified] {
        let at = records.iter().position(|other| other == record).unwrap();
        assert!(at < stop, "{record}");
    }
    let results = results(&records);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "Stopped.");
    assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
}

/// An event that comes while its Turn still runs is carried by the Turn's next request, as a
/// system message after the Bash call's result, and starts no Turn of its own; the line the
/// command wrote just before it ended is in the end's notification, which starts the one
/// notification Turn. The mock holds each event 300 ms, so that the first line comes while the
/// request after the monitor's start is out.
#[test]
fn print_carries_an_event_within_the_turn_and_the_last_line_with_the_end() {
    let queue = [
        call(1, "ToolSearch", json!({"query": "select:Monitor"})),
        call(2, "Monitor", monitor("echo M1; sleep 3; echo M2", 10000)),
        call(
            3,
            "Bash",
            json!({"command": "echo NEXT", "description": "Next"}),
        ),
        text(4, "Done."),
    ];
    let allow = json!({"allow": ["Bash", "Monitor"]});
    let (run, _dirs) = run_in(allow, &argv(&STREAM), &["--tick-ms", "300"], &queue);
    assert_eq!(run.bodies.len(), 5);
    let task = task(&run, &id(2), "10s");
    let last = run.bodies[3]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(last["role"], "system");
    let carried = match &last["content"] {
        Value::Array(blocks) => blocks
            .iter()
            .map(|block| block["text"].as_str().unwrap())
            .collect(),
        content => content.as_str().unwrap().to_owned(),
    };
    assert_eq!(carried, event_notice(&task, "M1"));
    let end = prompt(&run, 4);
    assert_eq!(tag(end, "summary"), Some("Monitor \"m\" stream ended"));
    assert_eq!(tag(end, "event"), Some("M2"));
    let sent = run.bodies[4].to_string();
    assert_eq!(sent.matches("<event>M1</event>").count(), 1);
    assert_eq!(results(&run.records()).len(), 2);
}

/// One json run in a new [`workspace`] whose monitor runs `command`, for `timeout_ms` at most,
/// once the run has logged that its Turn ended and it waits for its tasks.
fn run_after_the_turn(command: &str, timeout_ms: u64) -> Run {
    let dirs = workspace(json!({"allow": ["Monitor"]}));
    let log = forward(&dirs.harness().join("engine.log"));
    // The awaited words are cut in two, so that the command's own text in the log does not hold
    // them.
    let command = format!(
        "until grep -qs 'waiting for back''ground tasks' '{log}'; do sleep 0.1; done; {command}"
    );
    let argv = argv(&[&JSON[..], &["--debug-file", &log]].concat());
    launch(&dirs, &argv, &[], &watching(monitor(&command, timeout_ms)))
}

/// Print mode waits for a monitor that still runs when its Turn has ended, and json output
/// prints the last Turn's result: after a monitor's end its origin names the task's run, after
/// an expiry it names none.
#[test]
fn print_waits_for_a_monitor_and_json_output_names_the_run_of_an_end_only() {
    // A line without its end is told with the command's end, however late that comes.
    let run = run_after_the_turn("printf W1", 60000);
    assert_eq!(run.bodies.len(), 4);
    task(&run, &id(2), "1m");
    assert_eq!(tag(prompt(&run, 3), "event"), Some("W1"));
    let result = run.result();
    assert_eq!(result["result"], "Mock reply.");
    let origin = result["origin"].as_object().unwrap();
    assert_eq!(
        origin.keys().collect::<Vec<_>>(),
        ["kind", "producer", "runId"]
    );
    assert_eq!(origin["kind"], "task-notification");
    assert_eq!(origin["producer"], "session-task");
    assert!(origin["runId"].is_string());

    let run = run_after_the_turn("echo EX_1; sleep 60", 10000);
    assert_eq!(run.bodies.len(), 5);
    let result = run.result();
    assert_eq!(result["result"], "Mock reply.");
    let origin = json!({"kind": "task-notification", "producer": "session-task"});
    assert_eq!(result["origin"].to_string(), origin.to_string());
}

/// A call no rule allows is refused where print mode cannot ask: an allow rule for the whole
/// Bash tool does not let a monitor run, its result is the question's text as an error, no task
/// starts, and the denial lists the input in the schema's order. A deny rule for the whole Bash
/// tool takes Monitor away: no request offers it and a call is answered as one for a tool that
/// is not there.
#[test]
fn print_refuses_a_monitor_no_rule_allows_and_one_under_a_denied_bash() {
    let offers = |run: &Run, index: usize| {
        let tools = run.bodies[index]["tools"].as_array().unwrap().iter();
        tools.filter(|tool| tool["name"] == "Monitor").count() == 1
    };
    let command = "bash -c \"echo ASKED\"";
    let queue = watching(monitor(command, 10000));
    let (run, _dirs) = run_in(json!({"allow": ["Bash"]}), &argv(&STREAM), &[], &queue);
    assert_eq!(run.bodies.len(), 3);
    assert!(!offers(&run, 0) && offers(&run, 1) && offers(&run, 2));
    let result = sent_result(&run, 2, &id(2));
    assert_eq!(result["content"], "This command requires approval");
    assert_eq!(result["is_error"], true);
    let records = run.records();
    let started = |record: &Value| record["subtype"] == "task_started";
    assert!(!records.iter().any(started));
    let results = results(&records);
    let denials = results[0]["permission_denials"].as_array().unwrap();
    assert_eq!(denials.len(), 1);
    assert_eq!(denials[0]["tool_name"], "Monitor");
    assert_eq!(denials[0]["tool_use_id"], id(2));
    assert_eq!(
        denials[0]["tool_input"].to_string(),
        r#"{"description":"m","timeout_ms":10000,"command":"bash -c \"echo ASKED\""}"#
    );

    let rules = json!({"allow": ["Monitor"], "deny": ["Bash"]});
    let (run, _dirs) = run_in(rules, &argv(&STREAM), &[], &queue);
    assert_eq!(run.bodies.len(), 3);
    assert!(!(0..3).any(|index| offers(&run, index)));
    let result = sent_result(&run, 2, &id(2));
    assert_eq!(
        result["content"],
        "<tool_use_error>Error: No such tool available: Monitor. Monitor is not among the tools \
         available here. Continue with the tools you have.</tool_use_error>"
    );
    assert_eq!(result["is_error"], true);
}

/// How a Monitor call that ran was allowed, in its user record: a command the Bash decision
/// lets run without a rule reports the configuration and the command's own check, the bypass
/// mode the configuration's mode. An allow rule from a settings file is the replay's.
#[test]
fn print_reports_how_a_monitor_call_was_allowed() {
    for (rest, command, reason) in [
        (&[][..], "echo READONLY", "subcommandResults"),
        (
            &["--permission-mode", "bypassPermissions"][..],
            "bash -c \"echo ASKED\"",
            "mode",
        ),
    ] {
        let argv = argv(&[&STREAM[..], rest].concat());
        let queue = watching(monitor(command, 10000));
        let (run, _dirs) = run_in(json!({}), &argv, &[], &queue);
        assert_eq!(run.bodies.len(), 4, "{reason}");
        task(&run, &id(2), "10s");
        let records = run.records();
        let started = &records[user_record(&records, &id(2))];
        assert_eq!(
            started["tool_result_meta"][0]["permission_decision"],
            json!({"decision": "accept", "source": "config", "reason_type": reason})
        );
    }
}

/// A Session whose Monitor call started a monitor, its journal keeping the start's object
/// beside the result text, reopens with `--resume`, and the next request sends the call's
/// result text as the first run sent it. Both runs have one mock, so that the Session's
/// recipient stays the same.
#[test]
fn print_reopens_a_session_whose_monitor_call_started_a_monitor() {
    let dirs = workspace(json!({"allow": ["Monitor"]}));
    let mock = provider(&dirs, &[], &watching(monitor("echo W1", 10000)));
    let (first, _) = print(&dirs, &argv(&STREAM), &mock, &Mutex::default());
    let last: Value = serde_json::from_str(first.lines().last().unwrap()).unwrap();
    let session = last["session_id"].as_str().unwrap();
    let mut again = vec!["--resume".to_owned(), session.to_owned()];
    again.extend(argv(&JSON));
    let (stdout, took) = print(&dirs, &again, &mock, &Mutex::default());
    let run = Run {
        stdout,
        bodies: bodies(mock),
        took,
    };

    assert_eq!(run.bodies.len(), 5);
    let task = task(&run, &id(2), "10s");
    assert_eq!(journaled(&dirs, &id(2))["taskId"], task);
    let result = run.result();
    assert_eq!(result["session_id"], session);
    assert_eq!(result["result"], "Mock reply.");
    let sent = sent_result(&run, 2, &id(2));
    assert_eq!(sent_result(&run, 4, &id(2))["content"], sent["content"]);
}

/// A monitor's timeout is not held back by a request that is out: the reply to the request after
/// the monitor's start is held for nine seconds, the monitor expires after three, and its
/// command, which would have made a file after six, is stopped before it does. Once the reply
/// comes, the event and the notice of the expiry are told as after any expiry, the task is
/// told killed and stopped, and nothing the command would have written later is sent.
#[test]
fn print_stops_a_monitor_at_its_timeout_while_a_reply_is_held() {
    // The late line is written in two halves, so that the command's own text does not hold it.
    let command = "echo EX_1; sleep 6; touch late.txt; echo LA''TE; sleep 30";
    let queue = watching(monitor(command, 3000));
    let dirs = workspace(json!({"allow": ["Monitor"]}));
    let hold = |_: &Value, _: &Mutex<String>, _: &MockProvider| {
        std::thread::sleep(Duration::from_secs(9));
    };
    let (run, ()) = launch_held(&dirs, &argv(&STREAM), &queue, "Monitor started (task", hold);

    assert!(!dirs.workspace.join("late.txt").exists());
    assert!(run.took < Duration::from_secs(30), "{:?}", run.took);
    assert_eq!(run.bodies.len(), 5);
    let task = task(&run, &id(2), "3s");
    assert_eq!(prompt(&run, 3), reminder(&event_notice(&task, "EX_1")));
    let expired = "[Monitor expired after 3s with 1 event delivered. Re-arm it if you still need \
                   the watch.]";
    assert_eq!(prompt(&run, 4), reminder(&event_notice(&task, expired)));
    for body in &run.bodies {
        assert!(!body.to_string().contains("LATE"));
    }
    let records = run.records();
    assert_eq!(
        system(&records, "task_updated")["patch"]["status"],
        "killed"
    );
    let notified = system(&records, "task_notification");
    assert_eq!(notified["status"], "stopped");
    assert_eq!(notified["summary"], "m");
    assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
}

/// The file of the recorded monitor's command, read while the reply to its last notification
/// is held, since the run removes it when it ends: the three lines as written, then the end
/// (fixtures/background/bg-monitor-print.json, expected.files). The notification names the file,
/// and the run leaves nothing behind in the temporary folder.
#[test]
fn print_keeps_a_monitors_output_in_its_file_until_the_run_ends() {
    let command = "for i in 1 2 3; do echo MON_$i; sleep 0.4; done";
    let queue = watching(monitor(command, 10000));
    let dirs = workspace(json!({"allow": ["Monitor"]}));
    let read = |body: &Value, _: &Mutex<String>, _: &MockProvider| {
        let file = tag(last_text(body), "output-file").expect("the file's path");
        (file.to_owned(), fs::read_to_string(file).expect("the file"))
    };
    let (run, (file, content)) = launch_held(&dirs, &argv(&STREAM), &queue, "stream ended", read);

    assert_eq!(content, "MON_1\nMON_2\nMON_3\n\n[exited with code 0]\n");
    let task = task(&run, &id(2), "10s");
    assert!(file.ends_with(&format!("{task}.output")), "{file}");
    assert!(!std::path::Path::new(&file).exists());
    let last = run.bodies.last().unwrap().to_string();
    for line in ["MON_1", "MON_2", "MON_3"] {
        let event = format!("<event>{line}</event>");
        assert_eq!(last.matches(&event).count(), 1, "{line}");
    }
    assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
}

/// A rule that asks before the whole Bash tool runs hides no deny rule that matches a monitor's
/// command: the call is refused with the Bash tool's denial. Without such a deny rule the same
/// command, which no rule matches, gets the text of the rule that asks.
#[test]
fn print_refuses_a_monitor_by_a_deny_rule_beside_a_rule_that_asks_before_bash() {
    let command = "bash -c \"echo ASKED\"";
    let queue = watching(monitor(command, 10000));
    for (rules, text) in [
        (
            json!({"ask": ["Bash"], "deny": ["Bash(bash -c *)"]}),
            "Permission to use Bash with command bash -c \"echo ASKED\" has been denied.",
        ),
        (
            json!({"ask": ["Bash"]}),
            "Monitor runs code as Bash does, and a rule asks before Bash runs.",
        ),
    ] {
        let (run, _dirs) = run_in(rules, &argv(&STREAM), &[], &queue);
        assert_eq!(run.bodies.len(), 3, "{text}");
        let result = sent_result(&run, 2, &id(2));
        assert_eq!(result["content"], text);
        assert_eq!(result["is_error"], true);
        let records = run.records();
        let started = |record: &Value| record["subtype"] == "task_started";
        assert!(!records.iter().any(started), "{text}");
        let denials = results(&records)[0]["permission_denials"]
            .as_array()
            .unwrap();
        assert_eq!(denials.len(), 1, "{text}");
        assert_eq!(denials[0]["tool_name"], "Monitor");
    }
}

/// The comparator waits for Bash and Monitor, but only Bash's own deadline sends
/// a notification Turn. The print wait ceiling stops a Monitor without another request.
#[test]
fn print_background_bash_deadline() {
    compare_wait(&["bash", "timeout", "bashWithCeiling"]);
}

#[test]
fn print_background_monitor_ceiling() {
    compare_wait(&["monitor", "ceiling"]);
}

/// One run of the case `case` of the wait fixture, `expected`, whose background command sleeps
/// `seconds`. In the case `foreground` the command runs in the Turn, so that nothing is waited for.
fn waited(case: &str, expected: &Value, flags: &[&str], seconds: u64) -> (Output, Run, FreshDirs) {
    let dirs = workspace(json!({"allow":["Bash(sleep:*)"]}));
    let sleep = format!("sleep {seconds}");
    let mut queue = match case {
        "monitor" | "ceiling" => vec![
            call(1, "ToolSearch", json!({"query":"select:Monitor"})),
            call(
                2,
                "Monitor",
                json!({
                    "command":sleep,
                    "description":"watch",
                    "timeout_ms":expected["timeoutMs"].as_u64().unwrap_or(10000)
                }),
            ),
        ],
        _ => {
            let mut input = json!({"command":sleep,"run_in_background":case != "foreground"});
            if case == "timeout" {
                input["timeout"] = expected["timeoutMs"].clone();
            }
            vec![call(1, "Bash", input)]
        }
    };
    queue.extend([text(3, "Done."), text(4, "Extra.")]);
    let mock = provider(&dirs, &[], &queue);
    let mut command = dirs.command(&argv(flags));
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    if !expected["ceilingMs"].is_null() {
        command.env(
            "RYUZI_PRINT_BG_WAIT_CEILING_MS",
            expected["ceilingMs"].to_string(),
        );
    }
    let _turn = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
    let start = Instant::now();
    let output = feed(&mut command, "");
    let run = Run {
        took: start.elapsed(),
        stdout: String::from_utf8(output.stdout.clone()).unwrap(),
        bodies: bodies(mock),
    };
    (output, run, dirs)
}

fn compare_wait(cases: &[&str]) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/bg-wait-ceiling-print.json"
    ))
    .unwrap();
    for &case in cases {
        let expected = &fixture[case];
        for (format, flags) in [("stream", &STREAM[..]), ("json", &JSON[..])] {
            if expected[format].is_null() {
                continue;
            }
            let seconds = expected["seconds"].as_u64().unwrap();
            let (output, run, dirs) = waited(case, expected, flags, seconds);
            assert_eq!(
                output.status.code(),
                Some(fixture["exit"].as_i64().unwrap() as i32)
            );
            assert_eq!(
                String::from_utf8_lossy(&output.stderr),
                expected["warning"].as_str().unwrap_or("")
            );
            let wait = if expected["status"] == "stopped" {
                3
            } else {
                seconds
            };
            assert!(run.took.as_secs() >= wait, "{case} {:?}", run.took);
            if run.took.as_secs() >= wait + 7 {
                // Too long, or a busy machine: what a run takes that has nothing to wait for is
                // no part of the wait.
                let (
                    plain,
                    Run {
                        took: idle, bodies, ..
                    },
                    _,
                ) = waited("foreground", expected, flags, 0);
                assert!(plain.status.success() && bodies.len() == 2, "{plain:?}");
                assert!(
                    run.took.saturating_sub(idle).as_secs() < wait + 7,
                    "{case} {:?}, {idle:?} without a wait",
                    run.took
                );
            }
            assert_eq!(
                run.bodies.len(),
                expected["requests"].as_u64().unwrap() as usize
            );
            if case != "ceiling" {
                let last = last_text(run.bodies.last().unwrap());
                assert!(last.contains("<task-notification>"));
                if case == "timeout" {
                    assert!(last.contains("<status>killed</status>"));
                }
            }
            let records = run.records();
            let results: Vec<_> = records
                .iter()
                .filter(|r| r["type"] == "result")
                .map(|r| &r["result"])
                .collect();
            assert_eq!(json!(results), expected[format]);
            let init = records.iter().filter(|r| r["subtype"] == "init").count();
            assert_eq!(init, if format == "stream" { results.len() } else { 0 });
            if format == "stream" {
                let first = records.iter().position(|r| r["type"] == "result").unwrap();
                let end = records
                    .iter()
                    .position(|r| r["subtype"] == "task_notification")
                    .unwrap();
                assert!(first < end);
                let notice = system(&records, "task_notification");
                assert_eq!(notice["status"], expected["status"]);
                if case == "ceiling" || case == "timeout" {
                    assert_eq!(notice["summary"], expected["summary"]);
                    assert_eq!(
                        system(&records, "task_updated")["patch"]["status"],
                        "killed"
                    );
                }
            }
            assert_eq!(dirs.entries("temp"), ["ryuzi/"]);
        }
    }
}
