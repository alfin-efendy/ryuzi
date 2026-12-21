//! The background task switches in print mode (F12 R34), with the packaged binary against the
//! mock Provider and a real shell, replayed against the comparator's recordings:
//! fixtures/background/bg-switch-disable-print.json, bg-switch-auto-print.json,
//! bg-switch-report-running-print.json and bg-switch-quiet-wait-print.json. A recording sets the
//! comparator's `CLAUDE_CODE_*` or `CLAUDE_*` name; a run here sets its `RYUZI_*` name (ADR 0004).

use super::monitor::{provider, workspace};
use super::{feed, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn fixture(name: &str) -> Value {
    let text = match name {
        "disable" => {
            include_str!("../../../../tests/fixtures/background/bg-switch-disable-print.json")
        }
        "auto" => include_str!("../../../../tests/fixtures/background/bg-switch-auto-print.json"),
        "report" => include_str!(
            "../../../../tests/fixtures/background/bg-switch-report-running-print.json"
        ),
        "quiet" => {
            include_str!("../../../../tests/fixtures/background/bg-switch-quiet-wait-print.json")
        }
        other => panic!("no fixture {other}"),
    };
    serde_json::from_str(text).unwrap()
}

/// The recorded case `name` of `fixture`.
fn case<'a>(fixture: &'a Value, name: &str) -> &'a Value {
    let cases = fixture["cases"].as_array().unwrap();
    cases.iter().find(|case| case["name"] == name).unwrap()
}

/// The Ryuzi name of a comparator variable a recording sets (ADR 0004).
fn ryuzi_name(name: &str) -> String {
    let rest = name
        .strip_prefix("CLAUDE_CODE_")
        .or_else(|| name.strip_prefix("CLAUDE_"));
    format!("RYUZI_{}", rest.unwrap())
}

/// One finished run: its stdout records, the bodies of its requests, when the mock logged each
/// of them, and how long the run took.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    times: Vec<i64>,
    took: Duration,
    dirs: FreshDirs,
}

impl Run {
    fn kinds(&self) -> Vec<String> {
        let kind = |record: &Value| match record.get("subtype") {
            Some(subtype) => format!(
                "{}/{}",
                record["type"].as_str().unwrap(),
                subtype.as_str().unwrap()
            ),
            None => record["type"].as_str().unwrap().to_owned(),
        };
        self.records.iter().map(kind).collect()
    }

    /// The offered tool `name` of request `index`.
    fn tool(&self, index: usize, name: &str) -> &Value {
        let tools = self.bodies[index]["tools"].as_array().unwrap();
        tools.iter().find(|tool| tool["name"] == name).unwrap()
    }

    fn tool_names(&self, index: usize) -> Vec<String> {
        let tools = self.bodies[index]["tools"].as_array().unwrap();
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The tool_result block for `id` in request `index`, without its cache marker.
    fn result(&self, index: usize, id: &str) -> Value {
        let messages = self.bodies[index]["messages"].as_array().unwrap();
        let blocks = messages
            .iter()
            .filter_map(|message| message["content"].as_array())
            .flatten();
        let found = blocks
            .filter(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .next_back();
        let mut found = found
            .unwrap_or_else(|| panic!("no result for {id}"))
            .clone();
        found.as_object_mut().unwrap().remove("cache_control");
        found
    }

    fn system(&self, subtype: &str) -> Vec<&Value> {
        let records = self.records.iter();
        records
            .filter(|record| record["subtype"] == subtype)
            .collect()
    }

    fn user_record(&self, id: &str) -> &Value {
        let records = self.records.iter();
        let mut users = records.filter(|record| {
            record["type"] == "user" && record["message"]["content"][0]["tool_use_id"] == id
        });
        users
            .next()
            .unwrap_or_else(|| panic!("no user record for {id}"))
    }
}

/// The member names of `object`, in order.
fn keys(object: &Value) -> Vec<String> {
    object.as_object().unwrap().keys().cloned().collect()
}

fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().unwrap().iter();
    items
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

/// Replays the recorded case: its argv, its permissions and its queue, the tool inputs passed
/// through `edit`, with the case's variables under their Ryuzi names unless `without_env`, and
/// `env` besides.
fn replay(
    case: &Value,
    env: &[(&str, &str)],
    without_env: bool,
    edit: &dyn Fn(String) -> String,
) -> Run {
    let permissions = &case["seeded"]["{ws}\\.claude\\settings.local.json"]["permissions"];
    let dirs = workspace(permissions.clone());
    let queue: Vec<String> = case["queue"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            let message = format!("msg_switch_{n}");
            match entry.get("queuedToolUse") {
                Some(call) => {
                    let input = edit(call["input"].to_string());
                    tool_use_script(
                        &message,
                        call["id"].as_str().unwrap(),
                        call["name"].as_str().unwrap(),
                        &input,
                    )
                }
                None => text_script(&message, entry["text"].as_str().unwrap()),
            }
        })
        .collect();
    let mock = provider(&dirs, &[], &queue);
    let mut command = dirs.command(&strings(&case["argv"]));
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    if !without_env {
        for (name, value) in case["env"].as_object().unwrap() {
            command.env(ryuzi_name(name), value.as_str().unwrap());
        }
    }
    command.envs(env.iter().copied());
    let started = Instant::now();
    let output = feed(&mut command, "");
    let took = started.elapsed();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let records = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let requests = mock.finish();
    Run {
        records,
        bodies: requests
            .iter()
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect(),
        times: requests
            .iter()
            .map(|request| request["tMs"].integer())
            .collect(),
        took,
        dirs,
    }
}

/// bg-switch-disable-print.json, disable and disable-base: with RYUZI_DISABLE_BACKGROUND_TASKS
/// set, Bash and Agent are offered without run_in_background, and neither tool's description or
/// schema names it (the recording's descriptions lose their run_in_background guidance); every
/// other tool is offered as without the switch. A Bash call with run_in_background true is
/// refused before it runs with the recorded input error and starts no task, in the recorded two
/// requests and stream order.
#[test]
fn the_disable_switch_takes_run_in_background_out_of_bash_and_agent() {
    let fixture = fixture("disable");
    let (disabled, base) = (case(&fixture, "disable"), case(&fixture, "disable-base"));
    let recorded = |case: &Value, tool: &str| strings(&case["expect"]["offer"][tool]["properties"]);
    for tool in ["Bash", "Agent"] {
        let mut kept = recorded(base, tool);
        kept.retain(|name| name != "run_in_background");
        assert_eq!(recorded(disabled, tool), kept, "{tool}");
        let offer = &disabled["expect"]["offer"][tool];
        assert_eq!(offer["descriptionMentionsRunInBackground"], false, "{tool}");
    }
    assert_eq!(
        disabled["expect"]["offer"]["tools"],
        base["expect"]["offer"]["tools"]
    );

    let without = replay(disabled, &[], true, &|input| input);
    let run = replay(disabled, &[], false, &|input| input);
    assert_eq!(run.tool_names(0), without.tool_names(0));
    for tool in ["Bash", "Agent"] {
        let mut kept = keys(&without.tool(0, tool)["input_schema"]["properties"]);
        assert!(kept.contains(&"run_in_background".to_owned()), "{tool}");
        kept.retain(|name| name != "run_in_background");
        let offered = run.tool(0, tool);
        assert_eq!(keys(&offered["input_schema"]["properties"]), kept, "{tool}");
        assert!(
            !offered.to_string().contains("run_in_background"),
            "{tool}: {offered}"
        );
    }
    let expect = &disabled["expect"];
    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap()
    );
    let recorded = &expect["toolResults"][0];
    let call = recorded["tool_use_id"].as_str().unwrap();
    let result = run.result(1, call);
    assert_eq!(keys(&result), strings(&recorded["keys"]));
    assert_eq!(result["content"], recorded["content"]);
    assert_eq!(result["is_error"], recorded["is_error"]);
    assert_eq!(run.kinds(), strings(&expect["stdout"]["sequence"]));
    assert!(run.system("task_started").is_empty());
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// bg-switch-disable-print.json, disable-agent and disable-agent-bg: with the switch set an Agent
/// call runs in the foreground with run_in_background left out or true: its result in the next
/// request holds the sub-agent's final answer, its task record says it was not backgrounded,
/// and no notification Turn follows, in the recorded three requests.
#[test]
fn the_disable_switch_runs_every_sub_agent_in_the_foreground() {
    let fixture = fixture("disable");
    for name in ["disable-agent", "disable-agent-bg"] {
        let recorded = case(&fixture, name);
        let expect = &recorded["expect"];
        let run = replay(recorded, &[], false, &|input| input);
        assert_eq!(
            run.bodies.len() as u64,
            expect["providerRequests"].as_u64().unwrap(),
            "{name}"
        );
        let call = expect["toolResults"][0]["tool_use_id"].as_str().unwrap();
        let result = run.result(2, call).to_string();
        assert!(result.contains("Child done."), "{name}: {result}");
        assert!(!result.contains("Async agent launched"), "{name}: {result}");
        let started = run.system("task_started");
        assert_eq!(started.len(), 1, "{name}");
        assert_eq!(started[0]["is_backgrounded"], false, "{name}");
        assert!(
            !run.kinds()
                .contains(&"system/background_tasks_changed".to_owned()),
            "{name}"
        );
        let results = run
            .records
            .iter()
            .filter(|record| record["type"] == "result");
        assert_eq!(results.count(), 1, "{name}");
    }
}

/// bg-switch-auto-print.json: auto and auto-base move a foreground command at its timeout with
/// and without CLAUDE_AUTO_BACKGROUND_TASKS, and auto-long, with the switch, at its own 150 s
/// timeout, not at 120 s: the switch changes nothing for Bash, so Ryuzi's run sets it and moves
/// the command as the recording did. The command prints a line, then runs past its default
/// 120 s timeout: the next request comes 120 s after the call, its result is that line, a line
/// break and the move's functional sentences, then guidance in Ryuzi's own words carrying the
/// recorded facts (the end is notified; a command still running after 10 minutes in the
/// background is stopped and notified; it runs now and must not be started twice; TaskStop
/// stops it; Read reads its output file). The call's user record keeps what it printed and
/// the timeout; the command ends in the background and its end starts the notification Turn.
/// The recording's sleep of 135 s is cut to 124 s, which only shortens the wait after the move.
#[test]
fn a_foreground_command_moves_to_the_background_at_its_timeout() {
    let fixture = fixture("auto");
    let (auto, base, long) = (
        case(&fixture, "auto"),
        case(&fixture, "auto-base"),
        case(&fixture, "auto-long"),
    );
    // The comparator's heartbeats come every 30 s while the command runs in the foreground, so
    // auto-long has one more; Ryuzi writes none (F01's records).
    let sequence = |case: &Value| {
        let mut kinds = strings(&case["expect"]["stdout"]["sequence"]);
        kinds.retain(|kind| kind != "tool_progress");
        kinds
    };
    assert_eq!(sequence(base), sequence(auto));
    assert_eq!(sequence(long), sequence(auto));
    let move_at = |case: &Value| case["expect"]["requestTimesMs"][1].as_u64().unwrap();
    assert!((120_000..122_000).contains(&move_at(auto)));
    assert!((120_000..122_000).contains(&move_at(base)));
    assert!((150_000..152_000).contains(&move_at(long)));
    let expect = &auto["expect"];
    let run = replay(auto, &[], false, &|input| {
        input.replace("sleep 135", "sleep 124")
    });

    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap()
    );
    let moved_after = run.times[1] - run.times[0];
    assert!(
        (120_000..125_000).contains(&moved_after),
        "{moved_after} ms"
    );
    let call = expect["toolResults"][0]["tool_use_id"].as_str().unwrap();
    let result = run.result(1, call);
    assert_eq!(result["is_error"], false);
    let moved = &expect["moveResult"];
    let content = result["content"].as_str().unwrap();
    let (before, rest) = content.split_once('\n').unwrap();
    assert_eq!(before, moved["outputBefore"]);
    let task = rest
        .split_once("(ID: ")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(id, _)| id.to_owned())
        .unwrap();
    let file = rest
        .split_once("Output is being written to: ")
        .and_then(|(_, rest)| rest.split_once(".output."))
        .map(|(file, _)| format!("{file}.output"))
        .unwrap();
    let functional = moved["functional"]
        .as_str()
        .unwrap()
        .replace("{taskId}", &task)
        .replacen(
            &format!("{{temp}}\\claude\\{{hex16}}\\{{sessionId}}\\tasks\\{task}.output"),
            &file,
            1,
        );
    let guidance = rest
        .strip_prefix(&functional)
        .unwrap_or_else(|| panic!("{rest}"));
    for fact in [
        "notification",
        "10 minutes",
        "second copy",
        "TaskStop",
        "Read",
    ] {
        assert!(guidance.contains(fact), "{fact}: {guidance}");
    }
    let used = &run.user_record(call)["tool_use_result"];
    let recorded = &expect["stdout"]["userRecords"][0]["tool_use_result"];
    assert_eq!(keys(used), keys(recorded));
    assert_eq!(used["stdout"], recorded["stdout"]);
    assert_eq!(used["timedOutAfterMs"], recorded["timedOutAfterMs"]);
    assert_eq!(used["backgroundTaskId"], json!(task));
    assert_eq!(used["backgroundOutputPath"], json!(file));
    assert_eq!(run.kinds(), sequence(auto));
    let notified = run.system("task_notification");
    assert_eq!(notified.len(), 1);
    assert_eq!(notified[0]["status"], "completed");
    assert_eq!(
        notified[0]["summary"],
        "Background command \"AUTO_FG\" completed (exit code 0)"
    );
    let last = run.bodies.last().unwrap()["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .to_string();
    assert!(
        last.contains(&format!("<task-id>{task}</task-id>")),
        "{last}"
    );
    let results: Vec<&Value> = run
        .records
        .iter()
        .filter(|record| record["type"] == "result")
        .collect();
    let recorded: Vec<&Value> = expect["stdout"]["resultRecords"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(results.len(), recorded.len());
    for (result, recorded) in results.iter().zip(recorded) {
        assert_eq!(result["result"], recorded["result"]);
        assert_eq!(result["num_turns"], recorded["num_turns"]);
    }
    assert!(run.took >= Duration::from_secs(124), "{:?}", run.took);
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// The move comes at the call's own timeout, as auto-long's 150 s show: a timeout of 3000 ms
/// moves the command after 3 s, with "within its 3s timeout", and its user record keeps 3000.
#[test]
fn a_foreground_command_moves_at_its_own_timeout() {
    let fixture = fixture("auto");
    let recorded = case(&fixture, "auto-long");
    let run = replay(recorded, &[], false, &|input| {
        input
            .replace("sleep 160", "sleep 6")
            .replace("150000", "3000")
    });
    let call = recorded["expect"]["toolResults"][0]["tool_use_id"]
        .as_str()
        .unwrap();
    let content = run.result(1, call)["content"].as_str().unwrap().to_owned();
    assert!(
        content.starts_with("AUTO_START\nCommand did not complete within its 3s timeout and was moved to the background (ID: "),
        "{content}"
    );
    assert_eq!(
        run.user_record(call)["tool_use_result"]["timedOutAfterMs"],
        3000
    );
    assert_eq!(run.bodies.len(), 3);
}

/// Replays a recorded case whose runs differ only by a switch: each run with the case's variable
/// gives the requests and records the recording gave, which are those of the run without it.
fn same_as_without(fixture: &str, cases: &[(&str, &[(&str, &str)])]) {
    let fixture = self::fixture(fixture);
    for (name, env) in cases {
        let recorded = case(&fixture, name);
        let expect = &recorded["expect"];
        if !env.is_empty() {
            assert!(expect["sameRequestsAs"].is_string(), "{name}");
            assert!(expect["sameRecordsAs"].is_string(), "{name}");
        }
        let run = replay(recorded, env, true, &|input| {
            input.replace("sleep 3;", "sleep 1;")
        });
        assert_eq!(
            run.bodies.len() as u64,
            expect["providerRequests"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(
            run.kinds(),
            strings(&expect["stdout"]["sequence"]),
            "{name}"
        );
        let call = expect["toolResults"][0]["tool_use_id"].as_str().unwrap();
        let started = run.result(1, call);
        let content = started["content"].as_str().unwrap();
        assert!(
            content.starts_with("Command running in background with ID: "),
            "{name}: {content}"
        );
        let notice = run.bodies[2]["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        assert!(notice.contains("<task-notification>"), "{name}: {notice}");
        assert!(notice.contains("<status>completed</status>"), "{name}");
        let results = run
            .records
            .iter()
            .filter(|record| record["type"] == "result");
        let results: Vec<&Value> = results.collect();
        let recorded = expect["stdout"]["resultRecords"].as_array().unwrap();
        assert_eq!(results.len(), recorded.len(), "{name}");
        for (result, recorded) in results.iter().zip(recorded) {
            assert_eq!(result["result"], recorded["result"], "{name}");
        }
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{name}");
    }
}

/// bg-switch-report-running-print.json: RYUZI_BG_TASKS_REPORT_RUNNING unset, 1 and 0 give the
/// recorded requests after a background start, the notification Turn and the records, the same
/// in all three runs, as recorded.
#[test]
fn the_report_running_switch_changes_nothing_in_print_mode() {
    same_as_without(
        "report",
        &[
            ("report-unset", &[]),
            ("report-1", &[("RYUZI_BG_TASKS_REPORT_RUNNING", "1")]),
            ("report-0", &[("RYUZI_BG_TASKS_REPORT_RUNNING", "0")]),
        ],
    );
}

/// bg-switch-quiet-wait-print.json: with RYUZI_DISABLE_QUIET_BACKGROUND_WAIT=1 a run that waits
/// for a background command after its last Turn gives the recorded requests, notification Turn
/// and records, which are those of the run without it.
#[test]
fn the_quiet_wait_switch_changes_nothing_in_print_mode() {
    same_as_without(
        "quiet",
        &[
            ("quiet-base", &[]),
            ("quiet", &[("RYUZI_DISABLE_QUIET_BACKGROUND_WAIT", "1")]),
        ],
    );
}
