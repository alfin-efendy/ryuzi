//! ScheduleWakeup and `/loop` in print mode, with the packaged binary against the mock Provider
//! (seam AS3): the replay of fixtures/background/wakeup-print.json, loop-print.json and
//! loop-lifetime-print.json (F12 R74). The offer, the call forms with their results and records, a
//! permission rule and mode, the wait for a pending wake-up and what `/loop` sends. Tool
//! descriptions, the guidance of a result and the `/loop` instruction are Ryuzi's own (ADR 0025,
//! ADR 0079): they are compared by the facts listed beside each comparison; names, members and
//! types, the words of a result that say what was done, the errors and the records follow the
//! recording word for word.

use super::{state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::OFFERED;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
const STREAM: [&str; 3] = ["--output-format", "stream-json", "--verbose"];

fn fixture(name: &str) -> Value {
    let text = match name {
        "wakeup" => include_str!("../../../../tests/fixtures/background/wakeup-print.json"),
        "lifetime" => {
            include_str!("../../../../tests/fixtures/background/loop-lifetime-print.json")
        }
        _ => include_str!("../../../../tests/fixtures/background/loop-print.json"),
    };
    serde_json::from_str(text).unwrap()
}

/// The recorded case `name` of the fixture `file`.
fn case(file: &str, name: &str) -> Value {
    let cases = fixture(file)["cases"].as_array().unwrap().clone();
    cases.into_iter().find(|case| case["name"] == name).unwrap()
}

/// The bodies of the main Model's requests so far.
fn main_requests(mock: &MockProvider) -> Vec<Value> {
    let log = mock.log();
    log.iter()
        .filter(|record| record["type"].str() == "request")
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
        .collect()
}

/// When the wake-up of a run comes: after how many requests of the main Model it is all the run
/// waits for, once its output holds this too.
type Wakes<'a> = (usize, &'a str);

/// How long before its time a wake-up is checked not to have come. It may not come this late.
const MARGIN: Duration = Duration::from_secs(30);

/// Stands in for the minute or two that a run which `began` then waits for its wake-up: moves the
/// run's `clock` to [`MARGIN`] before that, which brings no request, and then past it, which
/// brings one.
fn passes(
    mock: &MockProvider,
    (began, clock): (Instant, &Path),
    output: impl Fn() -> String,
    (before, told): Wakes<'_>,
) {
    let comes = |requests: usize, told: &str, within: Duration| {
        let since = Instant::now();
        while main_requests(mock).len() < requests || !output().contains(told) {
            assert!(
                since.elapsed() < within,
                "{} of {requests} requests: {}",
                main_requests(mock).len(),
                output()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    comes(before, told, Duration::from_secs(60));
    let last = main_requests(mock).last().unwrap()["messages"].to_string();
    let (_, result) = last.rsplit_once("Next wakeup scheduled for ").unwrap();
    let (_, wait) = result.split_once(" (in ").unwrap();
    let wait: u64 = wait.split_once("s)").unwrap().0.parse().unwrap();
    assert!(wait >= 60, "{wait}");
    // The call was made after the run began, so what has passed since cannot bring the time nearer
    // than the margin, however slow the machine is.
    let ahead = (Duration::from_secs(wait) - MARGIN).saturating_sub(began.elapsed());
    fs::write(clock, ahead.as_secs().to_string()).unwrap();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(main_requests(mock).len(), before, "the wake-up came early");
    fs::write(clock, (wait + 1).to_string()).unwrap();
    comes(before + 1, "", MARGIN - Duration::from_secs(5));
}

/// The running binary, killed should the test fail.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One finished run of a recorded case: its output, and the bodies of the main Model's requests.
struct Run {
    stdout: String,
    bodies: Vec<Value>,
}

impl Run {
    /// Runs the recorded case `case` with its prompt, the arguments `args` after it, its
    /// environment, its local settings and its loop.md files; stderr stays empty.
    fn of(case: &Value, args: &[&str]) -> Run {
        let (run, stderr) = Run::launch(case, args, None);
        assert_eq!(stderr, "");
        run
    }

    /// [`Run::of`] with what the run wrote to stderr, for a run that waits for a wake-up where
    /// `wakes` says so ([`passes`]).
    fn launch(case: &Value, args: &[&str], wakes: Option<Wakes<'_>>) -> (Run, String) {
        let dirs = FreshDirs::new();
        if case.get("trusted") != Some(&json!(false)) {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        if let Some(settings) = case.get("localSettings") {
            let folder = dirs.workspace.join(".ryuzi");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("settings.local.json"), settings.to_string()).unwrap();
        }
        for (file, text) in case["workspaceFiles"].as_object().into_iter().flatten() {
            // ADR 0005 and ADR 0004: the Workspace's folder and the profile are Ryuzi's.
            let path = match file.strip_prefix(r"{profile}\") {
                Some(name) => dirs.dir("config").join(name),
                None => {
                    let folder = dirs.workspace.join(".ryuzi");
                    fs::create_dir_all(&folder).unwrap();
                    folder.join(file.strip_prefix(r"{ws}\.claude\").unwrap())
                }
            };
            let text = text.as_str().unwrap();
            if case["links"][file].is_null() {
                fs::write(path, text).unwrap();
                continue;
            }
            // The file is a link out of the workspace.
            let outside = dirs.harness().join("notes.md");
            fs::write(&outside, text).unwrap();
            #[cfg(windows)]
            std::os::windows::fs::symlink_file(&outside, &path).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(&outside, &path).unwrap();
        }
        let mut mock_args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (n, reply) in case["scriptedReplies"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let message = format!("msg_wake_{n}");
            let script = match reply.get("toolUse") {
                Some(call) => tool_use_script(
                    &message,
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
                ),
                None => text_script(&message, reply["text"].as_str().unwrap()),
            };
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            fs::write(&file, script).unwrap();
            mock_args.push("--queue-events".to_owned());
            mock_args.push(file.display().to_string());
        }
        let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &mock_args);
        let mut argv = vec![
            "-p".to_owned(),
            case["argv"][1].as_str().unwrap().to_owned(),
        ];
        argv.extend(args.iter().map(|arg| arg.to_string()));
        argv.extend(["--model".to_owned(), MODEL.to_owned()]);
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        for (key, value) in case["environment"].as_object().unwrap() {
            // ADR 0004: the comparator's CLAUDE_CODE_* switches are RYUZI_* here.
            let key = key.replacen("CLAUDE_CODE_", "RYUZI_", 1);
            command.env(key, value.as_str().unwrap());
        }
        let [clock, stdout, stderr] =
            ["clock", "stdout", "stderr"].map(|name| dirs.harness().join(name));
        let began = Instant::now();
        let mut running = Running(
            command
                .env("RYUZI_TEST_CLOCK", &clock)
                .stdin(Stdio::piped())
                .stdout(fs::File::create(&stdout).unwrap())
                .stderr(fs::File::create(&stderr).unwrap())
                .spawn()
                .expect("launch the packaged binary"),
        );
        drop(running.0.stdin.take());
        let read = |file: &Path| String::from_utf8_lossy(&fs::read(file).unwrap()).into_owned();
        if let Some(wakes) = wakes {
            passes(
                &mock,
                (began, &clock),
                || read(&stdout) + &read(&stderr),
                wakes,
            );
        }
        let status = running.0.wait().unwrap();
        let (stdout, stderr) = (read(&stdout), read(&stderr));
        assert_eq!(status.code(), Some(0), "{stderr}");
        let bodies = mock
            .finish()
            .iter()
            .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
            .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
            .collect();
        (Run { stdout, bodies }, stderr)
    }

    fn stream(case: &Value) -> Run {
        Run::of(case, &STREAM)
    }

    fn records(&self) -> Vec<Value> {
        let lines = self.stdout.lines();
        lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn init(&self) -> Value {
        let records = self.records();
        let init = records
            .into_iter()
            .find(|record| record["type"] == "system" && record["subtype"] == "init");
        init.unwrap()
    }

    /// The user records that answer a call, in order.
    fn answers(&self) -> Vec<Value> {
        let records = self.records().into_iter();
        records
            .filter(|record| record["type"] == "user" && record.get("tool_use_result").is_some())
            .collect()
    }

    /// The names of the tools request `n`, counted from 1, offers.
    fn offered(&self, n: usize) -> Vec<String> {
        let tools = self.bodies[n - 1]["tools"].as_array().unwrap();
        let names = tools.iter().map(|tool| tool["name"].as_str().unwrap());
        names.map(str::to_owned).collect()
    }

    /// The text blocks of request `n`'s last user message, which the environment message may
    /// follow.
    fn last_texts(&self, n: usize) -> Vec<String> {
        let messages = self.bodies[n - 1]["messages"].as_array().unwrap();
        let user = messages
            .iter()
            .rev()
            .find(|message| message["role"] == "user");
        let content = &user.unwrap()["content"];
        match content.as_str() {
            Some(text) => vec![text.to_owned()],
            None => content
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|block| block["text"].as_str().map(str::to_owned))
                .filter(|text| !text.starts_with("<system-reminder>"))
                .collect(),
        }
    }
}

/// A result's text with its wake-up time and wait masked as the recording masks them.
fn masked(text: &str) -> String {
    let Some(rest) = text.strip_prefix("Next wakeup scheduled for ") else {
        return text.to_owned();
    };
    let (time, rest) = rest.split_once(" (in ").unwrap();
    let digits = time.split(':').collect::<Vec<_>>();
    assert!(
        digits.len() == 3 && digits.iter().all(|part| part.len() == 2),
        "{time}"
    );
    let (wait, rest) = rest.split_once("s)").unwrap();
    wait.parse::<u64>().unwrap();
    format!("Next wakeup scheduled for {{time}} (in {{wait}}s){rest}")
}

fn carries(text: &str, facts: &[(&str, &[&str])]) {
    for (fact, spellings) in facts {
        assert!(
            spellings.iter().any(|spelling| text.contains(spelling)),
            "{fact}: {text}"
        );
    }
}

/// Compares Ryuzi's result `ours` of a ScheduleWakeup call with the recorded `theirs`: the words
/// that say what was done and the errors word for word, the guidance by its facts.
fn compare_result(id: &str, ours: &str, theirs: &str) {
    let ours = masked(ours);
    if theirs.starts_with("Next wakeup scheduled") {
        // The time, the wait, and a clamp's note, then the guidance.
        let said = theirs.split_once(". ").unwrap().0;
        let (head, guidance) = ours.split_once(". ").unwrap();
        assert_eq!(head, said, "{id}");
        carries(
            guidance,
            &[
                ("a status update", &["update"]),
                ("end the turn", &["end your turn"]),
                ("the wake-up", &["wake-up fires"]),
                ("a notification", &["task notification"]),
            ],
        );
    } else if theirs.starts_with("Loop stopped") {
        let none = "there was no pending wakeup to cancel.";
        let one = "no further dynamic-loop wakeups scheduled.";
        let end = if theirs.contains(none) { none } else { one };
        let said = &theirs[..theirs.find(end).unwrap() + end.len()];
        assert!(ours.starts_with(said), "{id}: {ours}");
        let guidance = &ours[said.len()..];
        carries(
            guidance,
            &[
                ("monitor", &["TaskStop"]),
                ("the outcome", &["outcome"]),
                ("end the turn", &["end your turn"]),
            ],
        );
        assert_eq!(
            guidance.contains("CronDelete"),
            theirs.contains("CronDelete"),
            "{id}"
        );
    } else {
        assert_eq!(ours, theirs, "{id}");
    }
}

/// The recorded tool results of a case, in order of their calls: ID, content and is_error.
fn recorded_results(case: &Value) -> Vec<(String, String, Value)> {
    let requests = case["observed"]["requests"].as_array().unwrap();
    let mut results = Vec::new();
    for request in requests {
        for block in request["lastMessage"]["content"].as_array().unwrap() {
            if block["type"] == "tool_result" {
                results.push((
                    block["tool_use_id"].as_str().unwrap().to_owned(),
                    block["content"].as_str().unwrap_or_default().to_owned(),
                    block["is_error"].clone(),
                ));
            }
        }
    }
    results
}

/// The tool result of `id` in Ryuzi's requests.
fn result_of(run: &Run, id: &str) -> Value {
    let messages = run
        .bodies
        .iter()
        .flat_map(|body| body["messages"].as_array().unwrap().clone());
    let mut blocks =
        messages.flat_map(|message| message["content"].as_array().cloned().unwrap_or_default());
    blocks
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result of {id}"))
}

/// wakeup-print.json, calls (subagent-offer-print.json, toolDefinitions): every request of the
/// main conversation offers ScheduleWakeup with the recorded members and types and none required,
/// in the place its name sorts to; its description, Ryuzi's own, says what it is for, the bounds,
/// the input of the loop, how to stop and what noop marks.
#[test]
fn every_print_request_offers_schedule_wakeup() {
    let recorded = case("wakeup", "cron-off");
    let run = Run::stream(&recorded);
    let mut offered = OFFERED.to_vec();
    offered.sort_unstable();
    for n in 1..=run.bodies.len() {
        assert_eq!(run.offered(n), offered, "request {n}");
    }
    let at = offered
        .iter()
        .position(|name| *name == "ScheduleWakeup")
        .unwrap();
    assert_eq!((offered[at - 1], offered[at + 1]), ("Read", "Skill"));
    let init = run.init();
    let tools = init["tools"].as_array().unwrap();
    assert!(tools.contains(&json!("ScheduleWakeup")), "{tools:?}");
    let tool = run.bodies[0]["tools"].as_array().unwrap().iter();
    let tool = tool
        .clone()
        .find(|tool| tool["name"] == "ScheduleWakeup")
        .unwrap();
    let theirs = &case("wakeup", "calls")["observed"]["definitions"]["ScheduleWakeup"];
    let members = |schema: &Value| {
        let mut schema = schema.clone();
        for property in schema["properties"].as_object_mut().unwrap().values_mut() {
            property.as_object_mut().unwrap().remove("description");
        }
        schema
    };
    assert_eq!(
        members(&tool["input_schema"]),
        members(&theirs["input_schema"])
    );
    // subagent-offer-print.json lists each member as its name, type and description length.
    let offer: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/subagent-offer-print.json"
    ))
    .unwrap();
    let listed = &offer["expected"]["toolDefinitions"]["ScheduleWakeup"]["inputProperties"];
    let mut listed: Vec<String> = (listed.as_str().unwrap().split(", "))
        .map(|member| member.rsplit_once(' ').unwrap().0.to_owned())
        .collect();
    let mut ours: Vec<String> = (tool["input_schema"]["properties"]
        .as_object()
        .unwrap()
        .iter())
    .map(|(name, property)| format!("{name} {}", property["type"].as_str().unwrap()))
    .collect();
    listed.sort_unstable();
    ours.sort_unstable();
    assert_eq!(ours, listed);
    carries(
        tool["description"].as_str().unwrap(),
        &[
            ("the dynamic loop", &["/loop"]),
            ("no polling of own work", &["poll"]),
            ("the fallback wait", &["1200"]),
            ("external work", &["CI"]),
            ("the loop input", &["`prompt`"]),
            ("the autonomous sentinel", &["<<autonomous-loop-dynamic>>"]),
            ("stop", &["stop: true"]),
            ("an unchanged tick", &["noop: true"]),
            ("a changed tick", &["noop: false"]),
            ("collapsed ticks", &["collapse"]),
            ("cache", &["cache"]),
            ("the bounds", &["[60, 3600]"]),
            ("the reason", &["reason"]),
        ],
    );
}

/// wakeup-print.json, calls: every call form's result and record. Delays outside the bounds are
/// told as clamped, a call without what it needs fails, a wrong type or unknown member is refused,
/// stop ends the loop and says what it cancelled, and no call asks.
#[test]
fn every_call_form_answers_as_recorded() {
    let recorded = case("wakeup", "calls");
    let run = Run::stream(&recorded);
    for (id, content, is_error) in recorded_results(&recorded) {
        let ours = result_of(&run, &id);
        compare_result(&id, ours["content"].as_str().unwrap(), &content);
        assert_eq!(
            ours.get("is_error").cloned().unwrap_or(Value::Null),
            is_error,
            "{id}"
        );
    }
    let answers = run.answers();
    let theirs = recorded["observed"]["userRecords"].as_array().unwrap();
    assert_eq!(answers.len(), theirs.len());
    for (ours, theirs) in answers.iter().zip(theirs) {
        let id = theirs["tool_use_id"].as_str().unwrap();
        assert_eq!(ours["message"]["content"][0]["tool_use_id"], id);
        let mut record = ours["tool_use_result"].clone();
        if record["scheduledFor"].as_i64().is_some_and(|at| at > 0) {
            record["scheduledFor"] = json!("{scheduledFor}");
        }
        if theirs["tool_result_meta"][0]["input_invalid"] == json!(true) {
            continue;
        }
        assert_eq!(record, theirs["tool_use_result"], "{id}");
        assert_eq!(ours["tool_result_meta"], theirs["tool_result_meta"], "{id}");
    }
}

/// wakeup-print.json, ask-rule, deny-rule and dont-ask: a rule that asks refuses the call in print
/// mode, a deny rule takes the tool out of the offer, and no mode else asks.
#[test]
fn rules_and_modes_apply_to_schedule_wakeup() {
    let asked = Run::stream(&case("wakeup", "ask-rule"));
    for id in ["toolu_p_call", "toolu_p_stop"] {
        let result = result_of(&asked, id);
        let text = result["content"].as_str().unwrap();
        assert!(
            text.contains("requested permissions to use ScheduleWakeup"),
            "{text}"
        );
        assert_eq!(result["is_error"], true);
    }
    let denied = Run::stream(&case("wakeup", "deny-rule"));
    assert!(!denied.offered(1).contains(&"ScheduleWakeup".to_owned()));
    let text = result_of(&denied, "toolu_p_call")["content"].to_string();
    assert!(
        text.contains("No such tool available: ScheduleWakeup"),
        "{text}"
    );
    let recorded = case("wakeup", "dont-ask");
    let run = Run::of(
        &recorded,
        &[&["--permission-mode", "dontAsk"][..], &STREAM].concat(),
    );
    for (id, content, _) in recorded_results(&recorded) {
        let ours = result_of(&run, &id);
        compare_result(&id, ours["content"].as_str().unwrap(), &content);
    }
}

/// wakeup-print.json, cron-list: CronList shows the pending wake-up as a one-shot job of the
/// session, and stop cancels it.
#[test]
fn cron_list_shows_the_pending_wake_up() {
    let recorded = case("wakeup", "cron-list");
    let run = Run::stream(&recorded);
    let listed = result_of(&run, "toolu_c_list")["content"]
        .as_str()
        .unwrap()
        .to_owned();
    let (id, rest) = listed.split_once(" \u{2014} ").unwrap();
    assert_eq!(id.len(), 8, "{listed}");
    assert!(rest.starts_with("Every day at "), "{listed}");
    assert!(
        rest.contains(" (one-shot) [session-only], next run "),
        "{listed}"
    );
    assert!(rest.ends_with(": check the build"), "{listed}");
    let stopped = result_of(&run, "toolu_c_stop");
    compare_result(
        "toolu_c_stop",
        stopped["content"].as_str().unwrap(),
        &recorded_results(&recorded)[3].1,
    );
}

/// wakeup-print.json, print-fire: a run whose Turn ends with a wake-up pending waits for it, no
/// less than the wait it named, and runs its prompt as a new Turn, in text output as well, whose
/// answer it gives.
#[test]
fn a_print_run_waits_for_its_wake_up() {
    let recorded = case("wakeup", "print-fire");
    let ended = r#""result":"SCHEDULED-PRINT""#;
    let (run, stderr) = Run::launch(&recorded, &STREAM, Some((2, ended)));
    assert_eq!(stderr, "");
    assert_eq!(run.bodies.len(), 3);
    assert_eq!(run.last_texts(3), ["check the build"]);
    let results = (run.records().into_iter())
        .filter(|record| record["type"] == "result")
        .collect::<Vec<_>>();
    let theirs = recorded["observed"]["results"].as_array().unwrap();
    assert_eq!(results.len(), theirs.len());
    for (ours, theirs) in results.iter().zip(theirs) {
        for key in ["subtype", "is_error", "num_turns", "result"] {
            assert_eq!(ours[key], theirs[key], "{key}");
        }
        assert_eq!(ours.get("origin"), None);
    }
    let inits = run
        .records()
        .into_iter()
        .filter(|record| record["subtype"] == "init");
    assert_eq!(inits.count(), 2);
    let (text, stderr) = Run::launch(&recorded, &[], Some((2, "")));
    assert_eq!(stderr, "");
    assert_eq!(text.stdout, "FIRED-IN-PRINT\n");
}

/// The wait ceiling stops a loop's monitor, says so at once, and leaves the pending wake-up to
/// wait for (chunk-jweyq8hm.js `Hv.park`: `hasPendingSessionWakeup` holds the run whether or not
/// the ceiling passed; not recorded).
#[test]
#[cfg(windows)]
fn a_pending_wake_up_outlives_the_wait_ceiling() {
    let call = |id: &str, name: &str, input: Value| json!({"toolUse": {"id": id, "name": name, "input": input}});
    let watched = json!({
        "argv": ["-p", "Watch the build."],
        "environment": {"RYUZI_PRINT_BG_WAIT_CEILING_MS": "500"},
        "localSettings": {"permissions": {"allow": ["Bash(sleep:*)"]}},
        "scriptedReplies": [
            call("toolu_m_select", "ToolSearch", json!({"query": "select:Monitor"})),
            call("toolu_m_watch", "Monitor", json!({
                "command": "sleep 300", "description": "watch", "timeout_ms": 300000
            })),
            call("toolu_m_pace", "ScheduleWakeup", json!({
                "delaySeconds": 60, "reason": "Fallback.", "prompt": "check the build"
            })),
            {"text": "WATCHING"},
            {"text": "WOKEN"},
        ],
    });
    let (run, stderr) = Run::launch(&watched, &STREAM, Some((4, "stopping them.")));
    assert!(
        stderr.starts_with("Background tasks still running ")
            && stderr.contains("(monitor \"watch\"); stopping them."),
        "{stderr}"
    );
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert_eq!(run.bodies.len(), 5, "{}", run.stdout);
    assert_eq!(run.last_texts(5), ["check the build"]);
    let records = run.records();
    let place = |kind: &str, value: &str| {
        let at = records.iter().rposition(|record| record[kind] == value);
        at.unwrap_or_else(|| panic!("no {value}: {}", run.stdout))
    };
    assert!(
        place("subtype", "task_notification") < place("subtype", "init"),
        "{}",
        run.stdout
    );
    assert_eq!(records[place("type", "result")]["result"], "WOKEN");
}

/// With RYUZI_DISABLE_CRON a call answers as recorded (wakeup-print.json, cron-off), but the run
/// does not wait for its wake-up, which nothing runs (chunk-jweyq8hm.js `wn`, which asks
/// `isCronSchedulingEnabled`; not recorded).
#[test]
fn a_print_run_without_cron_does_not_wait_for_a_wake_up() {
    let mut off = case("wakeup", "print-fire");
    off["environment"] = json!({"CLAUDE_CODE_DISABLE_CRON": "1"});
    let run = Run::stream(&off);
    assert_eq!(run.bodies.len(), 2, "{}", run.stdout);
    let results = run.records().into_iter();
    let results = results.filter(|record| record["type"] == "result");
    assert_eq!(results.count(), 1);
}

/// The `/loop` request of `run`: the command's tags, then its instruction.
fn loop_prompt(run: &Run) -> (String, String) {
    let texts = run.last_texts(1);
    let [tags, instruction] = texts.as_slice() else {
        panic!("{texts:?}");
    };
    (tags.clone(), instruction.clone())
}

/// The recorded command tags of a case's first request that holds them.
fn recorded_tags(case: &Value) -> String {
    let requests = case["observed"]["requests"].as_array().unwrap();
    let mut texts = requests
        .iter()
        .flat_map(|request| {
            // Where the environment message follows the prompt, the prompt is kept beside it.
            let said = request
                .get("userMessage")
                .unwrap_or(&request["lastMessage"]);
            said["content"].as_array().unwrap().clone()
        })
        .filter_map(|block| block["text"].as_str().map(str::to_owned));
    texts
        .find(|text| text.starts_with("<command-message>"))
        .unwrap()
}

/// loop-print.json, dynamic, every and dynamic-keepalive: a task is sent as the command's tags and
/// one instruction that carries the task, how to read an interval and both ways to pace; the
/// keepalive switch changes nothing; init lists the command.
#[test]
fn loop_sends_the_task_with_how_to_pace_it() {
    let recorded = case("loop", "dynamic");
    let run = Run::stream(&recorded);
    let (tags, instruction) = loop_prompt(&run);
    assert_eq!(tags, recorded_tags(&recorded));
    assert!(
        instruction.ends_with("## Input\n\ncheck the build"),
        "{instruction}"
    );
    carries(
        &instruction,
        &[
            ("the leading interval", &["5m"]),
            ("the trailing clause", &["every 20m"]),
            ("fixed interval", &["CronCreate"]),
            ("dynamic pacing", &["ScheduleWakeup"]),
            ("the same input", &["`/loop `"]),
            ("how to stop", &["stop: true"]),
        ],
    );
    assert!(run.init()["slash_commands"]
        .as_array()
        .unwrap()
        .contains(&json!("loop")));
    let kept = Run::stream(&case("loop", "dynamic-keepalive"));
    assert_eq!(loop_prompt(&kept), (tags.clone(), instruction.clone()));
    let every = case("loop", "every");
    let run = Run::stream(&every);
    let (tags, clause) = loop_prompt(&run);
    assert_eq!(tags, recorded_tags(&every));
    assert_eq!(
        clause,
        instruction.replace("check the build", "check the build every 20 minutes")
    );
}

/// loop-print.json, interval: with an interval the Model is told to CronCreate the task as a
/// recurring job, and its creation answers as CronCreate does.
#[test]
fn loop_with_an_interval_schedules_a_recurring_job() {
    let recorded = case("loop", "interval");
    let run = Run::stream(&recorded);
    let (tags, instruction) = loop_prompt(&run);
    assert_eq!(tags, recorded_tags(&recorded));
    assert!(
        instruction.ends_with("## Input\n\n5m check the build"),
        "{instruction}"
    );
    carries(
        &instruction,
        &[
            ("the recurring job", &["CronCreate"]),
            ("that it recurs", &["recurring: true"]),
            ("how to stop it", &["CronDelete"]),
        ],
    );
    let created = result_of(&run, "toolu_i_create")["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        created.starts_with("Scheduled recurring job ")
            && created.contains("(Every 5 minutes)")
            && created.contains("CronDelete"),
        "{created}"
    );
}

/// loop-print.json, bare, bare-persistent, bare-keepalive and bare-interval: without a task the
/// autonomous check is inlined, paced with its sentinel; with an interval alone it is scheduled
/// as a Cron job; persistence changes the check alone.
#[test]
fn loop_without_a_task_runs_the_autonomous_check() {
    let bare = Run::stream(&case("loop", "bare"));
    let (tags, dynamic) = loop_prompt(&bare);
    assert_eq!(tags, recorded_tags(&case("loop", "bare")));
    assert!(dynamic.contains("<<autonomous-loop-dynamic>>"), "{dynamic}");
    let kept = Run::stream(&case("loop", "bare-keepalive"));
    assert_eq!(loop_prompt(&kept).1, dynamic);
    let persistent = Run::stream(&case("loop", "bare-persistent"));
    let persistent = loop_prompt(&persistent).1;
    assert!(persistent.contains("keep the loop alive"), "{persistent}");
    assert!(!dynamic.contains("keep the loop alive"), "{dynamic}");
    let recorded = case("loop", "bare-interval");
    let interval = Run::stream(&recorded);
    let (tags, fixed) = loop_prompt(&interval);
    assert_eq!(tags, recorded_tags(&recorded));
    assert!(
        fixed.contains("CronCreate") && fixed.contains("`<<autonomous-loop>>`"),
        "{fixed}"
    );
}

/// loop-print.json, bare-loop-md: with a loop.md in the Workspace's .ryuzi folder, /loop without a
/// task runs the file's tasks in place of the autonomous check, paced with the file's sentinel.
#[test]
fn loop_without_a_task_runs_the_tasks_of_loop_md() {
    let recorded = case("loop", "bare-loop-md");
    let run = Run::stream(&recorded);
    let (tags, instruction) = loop_prompt(&run);
    assert_eq!(tags, recorded_tags(&recorded));
    assert!(
        instruction.ends_with("\n\nLOOPMD-TASK: tidy the notes."),
        "{instruction}"
    );
    carries(
        &instruction,
        &[
            (
                "the file",
                &[if cfg!(windows) {
                    r"\.ryuzi\loop.md"
                } else {
                    "/.ryuzi/loop.md"
                }],
            ),
            ("its sentinel", &["`<<loop.md-dynamic>>`"]),
            ("dynamic pacing", &["ScheduleWakeup"]),
            ("an unchanged run", &["noop"]),
            ("how to stop", &["stop: true"]),
        ],
    );
    for left_out in ["utonomous", "CronCreate"] {
        assert!(!instruction.contains(left_out), "{left_out}: {instruction}");
    }
}

/// loop-lifetime-print.json, bare-profile, bare-both, bare-empty, bare-long, bare-interval,
/// task-with-file, untrusted and link-out: the Workspace's file comes before the profile's, a blank
/// one counts as none, a long one is cut after a whole line and says so, an interval schedules the
/// file's own sentinel, and a named task leaves the file aside. A print run also takes the file of
/// a Workspace that was never trusted, and one that links out of it.
#[test]
fn loop_takes_its_tasks_from_the_workspace_or_the_profile() {
    for name in [
        "bare-profile",
        "bare-both",
        "bare-empty",
        "bare-long",
        "bare-interval",
        "task-with-file",
        "untrusted",
        "link-out",
    ] {
        let recorded = case("lifetime", name);
        let run = Run::stream(&recorded);
        let (tags, instruction) = loop_prompt(&run);
        let messages = &recorded["observed"]["requests"][0]["newMessages"];
        let blocks = messages[0]["content"].as_array().unwrap();
        assert_eq!(tags, blocks[1]["text"], "{name}");
        let holds = &blocks[2]["holds"];

        let recorded_file = holds["file"][0].as_str();
        for (theirs, ours) in [
            (r"{ws}\.claude\loop.md", r"\.ryuzi\loop.md`"),
            (r"{profile}\loop.md", r"\config\loop.md`"),
        ] {
            let named = recorded_file == Some(theirs);
            assert_eq!(
                instruction.contains(&ours.replace('\\', std::path::MAIN_SEPARATOR_STR)),
                named,
                "{name}: {ours}"
            );
        }
        let lists = |key: &str, word: &str| {
            let listed = holds[key].as_array();
            listed.is_some_and(|words| words.iter().any(|listed| listed == word))
        };
        for task in [
            "WORKSPACE-TASK: tidy the notes.",
            "PROFILE-TASK: sort the photos.",
            "LINKED-TASK: read the outside notes.",
        ] {
            let word = task.split_once(':').unwrap().0;
            assert_eq!(
                instruction.contains(task),
                lists("tasks", word),
                "{name}: {task}"
            );
        }
        let lines = instruction.matches("- LONG-TASK ").count();
        assert_eq!(
            lines as u64,
            holds["longTasks"]["count"].as_u64().unwrap_or(0)
        );
        if let Some(last) = holds["longTasks"]["last"].as_str() {
            let cut = format!("- LONG-TASK {last}: read the next page.\n\n> loop.md is longer");
            assert!(instruction.contains(&cut), "{name}: {instruction}");
        }
        for sentinel in ["<<loop.md>>", "<<loop.md-dynamic>>"] {
            let named = lists("sentinels", sentinel);
            assert_eq!(instruction.contains(sentinel), named, "{name}: {sentinel}");
        }
        for (fact, words) in [
            ("autonomousCheck", "# Autonomous loop check"),
            ("CronCreate", "CronCreate"),
            ("ScheduleWakeup", "call ScheduleWakeup"),
        ] {
            assert_eq!(holds[fact], instruction.contains(words), "{name}: {fact}");
        }
    }
}

/// loop-print.json, loop-cron-off: with RYUZI_DISABLE_CRON there is no /loop command; the prompt
/// is sent as typed.
#[test]
fn loop_is_no_command_without_cron() {
    let recorded = case("loop", "loop-cron-off");
    let run = Run::stream(&recorded);
    assert_eq!(run.last_texts(1), ["/loop check the build"]);
    assert!(!run.init()["slash_commands"]
        .as_array()
        .unwrap()
        .contains(&json!("loop")));
}
