//! The background task switches in print mode (F12 R34), with the packaged binary against the
//! mock Provider and a real shell, replayed against the comparator's recordings:
//! fixtures/background/bg-switch-disable-print.json, bg-switch-auto-print.json,
//! bg-switch-long-output-print.json, bg-switch-report-running-print.json and
//! bg-switch-quiet-wait-print.json, and agent-switches-print.json for sub-agents. A recording sets
//! the comparator's `CLAUDE_CODE_*` or `CLAUDE_*` name; a run here sets its `RYUZI_*` name (ADR
//! 0004).

use super::concurrency::{Case, Ran, CHILD, MODEL};
use super::mock_session::{provider, workspace};
use super::{feed, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn fixture(name: &str) -> Value {
    let text = match name {
        "disable" => {
            include_str!("../../../../tests/fixtures/background/bg-switch-disable-print.json")
        }
        "auto" => include_str!("../../../../tests/fixtures/background/bg-switch-auto-print.json"),
        "long" => {
            include_str!("../../../../tests/fixtures/background/bg-switch-long-output-print.json")
        }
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
/// of them, and the test directories.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
    times: Vec<i64>,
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
        let mut blocks = messages
            .iter()
            .filter_map(|message| message["content"].as_array())
            .flatten();
        let mut found = blocks
            .rfind(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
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
        .arg("--debug-file")
        .arg(dirs.harness().join("engine.log"))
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
    let output = feed(&mut command, "");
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
        // F08 R46 owns the sandbox input that this build does not offer.
        let mut expected = recorded(disabled, tool);
        expected.retain(|key| key != "dangerouslyDisableSandbox");
        assert_eq!(
            keys(&offered["input_schema"]["properties"]),
            expected,
            "{tool}"
        );
        assert_eq!(
            offered["input_schema"]["required"],
            disabled["expect"]["offer"][tool]["required"]
        );
        expected.sort();
        kept.sort();
        assert_eq!(expected, kept, "{tool}");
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

/// Source edge, not recorded: disabling background tasks also rules out the move at a
/// foreground command's timeout (chunk-4yrv3zrs.js vy and chunk-apeq4vjx.js shouldAutoBackground).
#[test]
fn the_disable_switch_ends_a_foreground_command_at_its_timeout() {
    let fixture = fixture("auto");
    let long = case(&fixture, "auto-long");
    let run = replay(
        long,
        &[("RYUZI_DISABLE_BACKGROUND_TASKS", "1")],
        true,
        &|input| {
            input
                .replace("sleep 160", "sleep 5")
                .replace("150000", "1000")
        },
    );
    let call = long["queue"][0]["queuedToolUse"]["id"].as_str().unwrap();
    let result = run.result(1, call);
    assert_eq!(
        result["content"],
        "Exit code 143\nCommand timed out after 1s\nAUTO_START"
    );
    assert_eq!(result["is_error"], true);
    assert!(run.system("task_started").is_empty());
    assert_eq!(run.bodies.len(), 2);
}

/// Source edge (chunk-apeq4vjx.js Q9i guard): the long-sleep refusal tells the Model to
/// use run_in_background. When that option is disabled the sleep gets its normal timeout.
#[test]
fn the_disable_switch_allows_a_long_sleep_to_reach_its_timeout() {
    let fixture = fixture("auto");
    let long = case(&fixture, "auto-long");
    let run = replay(
        long,
        &[("RYUZI_DISABLE_BACKGROUND_TASKS", "1")],
        true,
        &|input| {
            input
                .replace("echo AUTO_START; sleep 160", "sleep 25")
                .replace("150000", "1000")
        },
    );
    let call = long["queue"][0]["queuedToolUse"]["id"].as_str().unwrap();
    let result = run.result(1, call);
    let text = result["content"].as_str().unwrap();
    assert!(
        text.starts_with("Exit code 143\nCommand timed out after 1s"),
        "{text}"
    );
    assert_eq!(result["is_error"], true);
    assert!(run.system("task_started").is_empty());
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

/// Keep the command running until print mode starts waiting after its last Turn. The upper
/// bound also lets a broken run finish if the command was never moved.
fn wait_for_turn(seconds: u32) -> String {
    format!(
        "until grep -qF '[engine] waiting for background tasks' ../engine.log; do \
         (( SECONDS < {seconds} )) || exit 1; sleep 0.1; done"
    )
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
#[test]
#[ignore = "live lane: waits for the recorded 120 s foreground timeout"]
fn a_foreground_command_moves_to_the_background_at_its_timeout() {
    replay_move(true);
}

/// The same move and completion without the switch, with a shorter default for offline runs.
#[test]
fn a_foreground_command_moves_without_the_auto_switch() {
    replay_move(false);
}

fn replay_move(live: bool) {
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
    let (script, timeout, env): (_, i64, &[(&str, &str)]) = if live {
        (auto, 120_000, &[])
    } else {
        (base, 3000, &[("BASH_DEFAULT_TIMEOUT_MS", "3000")])
    };
    let expect = &script["expect"];
    let run = replay(script, env, false, &|input| {
        input.replace("sleep 135", &wait_for_turn(if live { 180 } else { 30 }))
    });

    assert_eq!(
        run.bodies.len() as u64,
        expect["providerRequests"].as_u64().unwrap()
    );
    let moved_after = run.times[1] - run.times[0];
    assert!(
        (timeout..timeout + 5000).contains(&moved_after),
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
        .replace("120s", &format!("{}s", timeout / 1000))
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
    assert_eq!(recorded["timedOutAfterMs"], 120_000);
    assert_eq!(used["timedOutAfterMs"], timeout);
    assert_eq!(used["backgroundTaskId"], json!(task));
    assert_eq!(used["backgroundOutputPath"], json!(file));
    assert_eq!(run.kinds(), sequence(auto));
    assert_eq!(run.system("task_started")[0]["is_backgrounded"], false);
    assert_eq!(
        run.system("task_updated")[0]["patch"],
        json!({"is_backgrounded":true})
    );
    assert_background(&run, expect, call);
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
            .replace("sleep 160", &wait_for_turn(30))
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
    assert_background(&run, &recorded["expect"], call);
}

/// bg-switch-long-output-print.json, long-lines: a command that printed 100,000 characters
/// before its timeout moved it. Its result and its record keep the recorded end of that output,
/// after the line that names the output file.
#[test]
fn a_moved_commands_long_output_is_cut_in_its_result_and_its_record() {
    let fixture = fixture("long");
    let recorded = case(&fixture, "long-lines");
    let expect = &recorded["expect"];
    let run = replay(recorded, &[], false, &|input| {
        input.replace("sleep 12", &wait_for_turn(30))
    });
    let call = expect["toolResults"][0]["tool_use_id"].as_str().unwrap();
    let used = &run.user_record(call)["tool_use_result"];
    let file = used["backgroundOutputPath"].as_str().unwrap();
    let printed = expect["moveResult"]["outputBefore"]
        .as_str()
        .unwrap()
        .replace(
            r"{temp}\claude\{hex16}\{sessionId}\tasks\{taskId}.output",
            file,
        );
    let result = run.result(1, call);
    assert_eq!(result["is_error"], false);
    let content = result["content"].as_str().unwrap();
    let (before, _) = content
        .split_once("\nCommand did not complete within its 3s timeout")
        .unwrap();
    // The lengths alone: a failure must not print the whole output.
    let kept = used["stdout"].as_str().unwrap();
    assert!(
        before == printed && kept == printed,
        "{} bytes in the result and {} in the record, for {}",
        before.len(),
        kept.len(),
        printed.len()
    );
    assert_background(&run, expect, call);
}

/// bg-switch-long-output-print.json, long-stop: the record of a command ended at its timeout,
/// its first word being `sleep`, is the cut text of its result after `Error: `.
#[test]
fn a_stopped_commands_record_is_its_cut_result() {
    let fixture = fixture("long");
    let recorded = case(&fixture, "long-stop");
    let user = &recorded["expect"]["stdout"]["userRecords"][0];
    let run = replay(recorded, &[], false, &|input| input);
    let call = user["tool_use_id"].as_str().unwrap();
    let result = run.result(1, call);
    assert_eq!(result["is_error"], true);
    let content = result["content"].as_str().unwrap();
    let cut = recorded["expect"]["toolResults"][0]["content"]
        .as_str()
        .unwrap();
    assert!(
        content == cut,
        "{} characters ending {:?}, not {}",
        content.len(),
        &content[content.len().saturating_sub(60)..],
        cut.len()
    );
    let used = &run.user_record(call)["tool_use_result"];
    let prefix = user["tool_use_result"]["prefix"].as_str().unwrap();
    assert!(
        *used == json!(format!("{prefix}{content}")),
        "{} bytes in the record",
        used.to_string().len()
    );
}

/// The start, running list, end and notification Turn must all refer to the same Task.
fn assert_background(run: &Run, expect: &Value, call: &str) {
    let used = &run.user_record(call)["tool_use_result"];
    let task = used["backgroundTaskId"].as_str().unwrap();
    let file = used["backgroundOutputPath"].as_str().unwrap();
    assert!(file.ends_with(&format!(r"\tasks\{task}.output")));
    let start = run.system("task_started");
    assert_eq!(start.len(), 1);
    assert_eq!(start[0]["tool_use_id"], call);
    assert_eq!(start[0]["task_id"], task);
    let changed = run.system("background_tasks_changed");
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[0]["tasks"][0]["task_id"], task);
    assert_eq!(changed[1]["tasks"], json!([]));
    let end = run.system("task_notification");
    assert_eq!(end.len(), 1);
    assert_eq!(end[0]["task_id"], task);
    assert_eq!(end[0]["output_file"], file);
    assert_eq!(end[0]["run_id"], start[0]["run_id"]);
    let expected = &expect["notificationTurn"];
    let notification = expected["taskNotification"]
        .as_str()
        .unwrap()
        .replace(
            r"{temp}\claude\{hex16}\{sessionId}\tasks\{taskId}.output",
            file,
        )
        .replace("{taskId}", task);
    let message = run.bodies[2]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(message["role"], expected["role"]);
    let text = message["content"][0]["text"].as_str().unwrap();
    assert!(text.contains(&notification), "{text}");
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
            input.replace("sleep 3", &wait_for_turn(30))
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
        assert_background(&run, expect, call);
        assert_eq!(run.system("task_started")[0]["is_backgrounded"], true);
        assert_eq!(started["is_error"], false);
        let content = started["content"].as_str().unwrap();
        let used = &run.user_record(call)["tool_use_result"];
        assert!(content.contains(used["backgroundTaskId"].as_str().unwrap()));
        assert!(content.contains(used["backgroundOutputPath"].as_str().unwrap()));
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

/// The recorded case `name` of agent-switches-print.json.
fn agent_case(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/agent-switches-print.json"
    ))
    .unwrap();
    let mut cases = fixture["launches"].as_array().unwrap().iter();
    let case = cases.find(|case| case["case"] == name);
    case.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// Replays the recorded case with its switches: the main conversation's queue and the
/// sub-agent's, whose second and third replies wait for the gates `child` and `agent`. Its call
/// has waited for the two minutes once the gate `move` is open, and `during` opens the gates.
fn replay_agent(recorded: &Value, during: impl FnOnce(&Case)) -> (Ran, Vec<Value>) {
    let dirs = workspace(json!({"allow":["Bash"]}));
    let script = |rules: String, id: String, entry: &Value| {
        let script = match entry.get("queuedToolUse") {
            Some(call) => {
                let [id_of_call, name] = ["id", "name"].map(|key| call[key].as_str().unwrap());
                tool_use_script(&id, id_of_call, name, &call["input"].to_string())
            }
            None => text_script(&id, entry["text"].as_str().unwrap()),
        };
        format!("{rules}\n\n{script}")
    };
    let mut queue = Vec::new();
    for (n, entry) in recorded["queue"].as_array().unwrap().iter().enumerate() {
        queue.push(script(
            format!("@unless {CHILD}"),
            format!("msg_main_{n}"),
            entry,
        ));
    }
    let replies = recorded["childQueue"].as_array().unwrap();
    let gates = ["child", "agent"].map(|name| Case::gate(&dirs, name));
    let held = replies.len() - gates.len().min(replies.len() - 1);
    for (n, entry) in replies.iter().enumerate() {
        let hold = (n.checked_sub(held)).map_or(String::new(), |gate| {
            format!("\n@hold {}", gates[gate].display())
        });
        let rules = format!("@match {CHILD}{hold}");
        queue.push(script(rules, format!("msg_child_{n}"), entry));
    }
    let case = Case::new(dirs, &queue);
    let prompt = ["-p", "Delegate it.", "--model", MODEL];
    let output = ["--output-format", "stream-json", "--verbose"];
    let run = case.run_with(
        &[&prompt[..], &output].concat(),
        "",
        true,
        None,
        |command| {
            for (name, value) in recorded["env"].as_object().unwrap() {
                command.env(ryuzi_name(name), value.as_str().unwrap());
            }
            command.env("RYUZI_TEST_AGENT_MOVE_GATE", Case::gate(&case.dirs, "move"));
        },
    );
    during(&case);
    let ran = run.finish();
    assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
    let bodies = case.log().into_iter().filter(|r| r["type"] == "request");
    let bodies = bodies.map(|r| serde_json::from_str(r["bodyUtf8"].as_str().unwrap()).unwrap());
    (ran, bodies.collect())
}

/// Waits until the sub-agent sent its request number `n`, from 1.
fn child_asked(case: &Case, n: usize) {
    case.until("the sub-agent's request", |case| {
        case.requests(&[CHILD]).len() >= n
    });
}

/// What the records tell of the main conversation and the sub-agent's task, each by its kind and
/// what a client follows the task by. The comparator's heartbeats are left out, which Ryuzi does
/// not write, and so are the records of a background sub-agent's own conversation (R3's gap). The
/// task_progress records come first: the comparator writes one just before the reply that asks for
/// the call, Ryuzi just after it.
fn told(records: &[Value]) -> Vec<Value> {
    let mut moved = false;
    let mut told = Vec::new();
    let mut progress = Vec::new();
    for record in records {
        let kind = match (record["kind"].as_str(), record["subtype"].as_str()) {
            (Some(kind), _) => kind.to_owned(),
            (None, Some(subtype)) => format!("{}/{subtype}", record["type"].as_str().unwrap()),
            (None, None) => record["type"].as_str().unwrap().to_owned(),
        };
        let child = !record["parent_tool_use_id"].is_null();
        if ["tool_progress", "system/init"].contains(&kind.as_str()) || (child && moved) {
            continue;
        }
        moved |= record["patch"]["is_backgrounded"] == true;
        let mut one = json!({"kind": kind});
        let members = [
            "tool_use_id",
            "description",
            "subagent_type",
            "is_backgrounded",
            "spawn_depth",
            "task_type",
            "status",
            "summary",
            "last_tool_name",
            "parent_tool_use_id",
            "task_description",
            "result",
            "num_turns",
            "is_error",
        ];
        for member in members.into_iter().filter(|name| !record[*name].is_null()) {
            one[member] = record[member].clone();
        }
        if let Some(tasks) = record["tasks"].as_array() {
            one["tasks"] = json!(tasks.len());
        }
        let patch = &record["patch"];
        for member in ["is_backgrounded", "status"] {
            if !patch[member].is_null() {
                one["patch"] = json!({member: patch[member]});
            }
        }
        for count in ["input_tokens", "output_tokens", "tool_uses"] {
            if !record["usage"][count].is_null() {
                one[count] = record["usage"][count].clone();
            }
        }
        match kind.as_str() {
            "system/task_progress" => progress.push(one),
            _ => told.push(one),
        }
    }
    progress.extend(told);
    progress
}

/// The sub-agent's requests, and those of the main conversation, among `bodies`.
fn apart(bodies: &[Value]) -> (Vec<&Value>, Vec<&Value>) {
    bodies
        .iter()
        .partition(|body| body.to_string().contains(CHILD))
}

/// agent-switches-print.json, p-auto: with RYUZI_AUTO_BACKGROUND_TASKS a foreground sub-agent goes
/// on in the background once its call has waited for two minutes. Its start and its steps until
/// then are recorded as a foreground sub-agent's, then the move, and the call is answered as a
/// launch is. The rest is a background sub-agent's: its end is told once, in a Turn of its own,
/// and what it used is no usage of the Turn it was started in.
#[test]
fn a_foreground_sub_agent_goes_on_in_the_background_after_two_minutes() {
    let recorded = agent_case("p-auto");
    let call = "toolu_t79_agent";
    let (ran, bodies) = replay_agent(&recorded, |case| {
        child_asked(case, 2);
        case.open("move");
        case.until("the call's answer", |case| {
            let launched = case.requests(&["Async agent launched successfully."]);
            launched
                .iter()
                .any(|seq| case.at("response", *seq).is_some())
        });
        case.open("child");
        child_asked(case, 3);
        case.open("agent");
    });
    assert_eq!(
        told(&ran.records),
        told(recorded["stdout"].as_array().unwrap())
    );
    let (children, main) = apart(&bodies);
    assert_eq!((children.len(), main.len()), (3, 3));
    let last = |body: &Value| {
        body["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string()
    };
    let first_words = recorded["results"][1]["firstWords"].as_str().unwrap();
    assert!(last(main[1]).contains(first_words), "{}", last(main[1]));
    let mark = format!("<tool-use-id>{call}</tool-use-id>");
    let told = main.iter().filter(|body| last(body).contains(&mark));
    assert_eq!(told.count(), 1);
    let notice = last(main[2]);
    assert!(recorded["notices"][0]["text"]
        .as_str()
        .unwrap()
        .contains(&mark));
    assert!(notice.contains("<result>CHILD_REPORT</result>"), "{notice}");
}

/// agent-switches-print.json, p-short, p-base and p-both: a sub-agent that ends before the two
/// minutes are over runs within its call as without the switch, and so does a longer one without
/// the switch or with both switches: the call hands its report back, no move is recorded, and no
/// notification follows. The run's usage by Model is the recorded one. The result's own usage is
/// left out: Ryuzi counts what any foreground sub-agent used into it, with or without a switch,
/// and the recording does not.
#[test]
fn a_foreground_sub_agent_stays_within_its_call_before_the_two_minutes_or_without_the_switch() {
    for name in ["p-short", "p-base", "p-both"] {
        let recorded = agent_case(name);
        let (ran, bodies) = replay_agent(&recorded, |case| {
            if name != "p-short" {
                case.open("move");
            }
            case.open("child");
            case.open("agent");
        });
        let within = |records: &[Value]| {
            let mut told = told(records);
            let result = told.last_mut().unwrap().as_object_mut().unwrap();
            assert_eq!(result["kind"], "result/success");
            result.retain(|member, _| !member.ends_with("_tokens"));
            let models = records.last().unwrap()["modelUsage"].as_object().unwrap();
            let used = ["inputTokens", "outputTokens"].map(|count| {
                models
                    .values()
                    .map(|m| m[count].as_u64().unwrap())
                    .sum::<u64>()
            });
            (told, used)
        };
        assert_eq!(
            within(&ran.records),
            within(recorded["stdout"].as_array().unwrap()),
            "{name}"
        );
        let (children, main) = apart(&bodies);
        let replies = recorded["childQueue"].as_array().unwrap().len();
        assert_eq!((children.len(), main.len()), (replies, 2), "{name}");
        let answer = main[1]["messages"].as_array().unwrap().last().unwrap();
        assert!(answer.to_string().contains("CHILD_REPORT"), "{answer}");
    }
}

/// Runs a Turn whose Agent call, with `more` input, waits for its sub-agent, with and without
/// the automatic switch, and gives the requests of each run. `prepare` readies the workspace, and
/// `replies` are the sub-agent's.
fn beside_and_within(
    more: Value,
    prepare: impl Fn(&Path),
    replies: impl Fn(&Path) -> Vec<String>,
) -> [Vec<Value>; 2] {
    [Some("1"), None].map(|auto| {
        let dirs = workspace(json!({}));
        prepare(&dirs.workspace);
        let mut input = json!({"description": "Probe", "prompt": "Look around.",
            "subagent_type": "general-purpose", "run_in_background": false});
        for (name, value) in more.as_object().unwrap() {
            input[name] = value.clone();
        }
        let call = tool_use_script("msg_call", "toolu_agent", "Agent", &input.to_string());
        let main = [call, text_script("msg_done", "CALL_DONE")];
        let rules = |rule: &str, script: &String| format!("@{rule} {CHILD}\n\n{script}");
        let mut queue: Vec<String> = main.iter().map(|script| rules("unless", script)).collect();
        let replies = replies(&dirs.workspace);
        queue.extend(replies.iter().map(|script| rules("match", script)));
        let case = Case::new(dirs, &queue);
        let argv = ["-p", "Delegate it.", "--model", MODEL];
        let output = ["--output-format", "stream-json", "--verbose"];
        let argv = [&argv[..], &output].concat();
        let run = case.run_with(&argv, "", true, None, |command| {
            command.envs(auto.map(|on| ("RYUZI_AUTO_BACKGROUND_TASKS", on)));
        });
        let ran = run.finish();
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
        let bodies = case.log().into_iter().filter(|r| r["type"] == "request");
        let body = |r: Value| serde_json::from_str(r["bodyUtf8"].as_str().unwrap()).unwrap();
        bodies.map(body).collect()
    })
}

/// F12 R34: a file that a sub-agent reads brings it the instructions of the file's folder while
/// its call waits for it, also on the thread of its own that the automatic switch gives it.
#[test]
fn a_waiting_sub_agent_reads_with_the_instructions_of_the_folder() {
    let prepare = |workspace: &Path| {
        fs::create_dir(workspace.join("sub")).unwrap();
        fs::write(workspace.join("sub/AGENTS.md"), "FOLDER_RULE").unwrap();
        fs::write(workspace.join("sub/note.txt"), "A note.").unwrap();
    };
    let runs = beside_and_within(json!({}), prepare, |workspace| {
        let input = json!({"file_path": workspace.join("sub/note.txt")}).to_string();
        let read = tool_use_script("msg_read", "toolu_read", "Read", &input);
        vec![read, text_script("msg_report", "CHILD_REPORT")]
    });
    for bodies in runs {
        assert_eq!(bodies.len(), 4);
        let told = bodies[2]["messages"].to_string();
        assert!(told.contains("A note."), "{told}");
        assert!(told.contains("FOLDER_RULE"), "{told}");
    }
}

/// F12 R34: the user's hooks run for the calls of a sub-agent whose call waits for it, also on
/// the thread of its own that the automatic switch gives it.
#[test]
fn a_waiting_sub_agents_calls_run_the_hooks() {
    let prepare = |workspace: &Path| {
        fs::write(workspace.join("note.txt"), "A note.").unwrap();
        let hook = json!({"type": "command", "command": "echo HOOK_SAID_NO >&2; exit 2"});
        let hooks = json!({"PreToolUse": [{"matcher": "Read", "hooks": [hook]}]});
        let settings = json!({"hooks": hooks}).to_string();
        fs::write(workspace.join(".ryuzi/settings.local.json"), settings).unwrap();
    };
    let runs = beside_and_within(json!({}), prepare, |workspace| {
        let input = json!({"file_path": workspace.join("note.txt")}).to_string();
        let read = tool_use_script("msg_read", "toolu_read", "Read", &input);
        vec![read, text_script("msg_report", "CHILD_REPORT")]
    });
    for bodies in runs {
        assert_eq!(bodies.len(), 4);
        let told = bodies[2]["messages"].to_string();
        assert!(told.contains("HOOK_SAID_NO"), "{told}");
        assert!(!told.contains("A note."), "{told}");
    }
}

/// F12 R34: a sub-agent whose worktree cannot be made, here for want of a repository in `.git`,
/// is not started, and its call says so in the same words with the automatic switch.
#[test]
fn a_waiting_sub_agent_without_its_worktree_is_not_started() {
    let prepare = |workspace: &Path| fs::create_dir(workspace.join(".git")).unwrap();
    let more = json!({"isolation": "worktree"});
    let answers = beside_and_within(more, prepare, |_| Vec::new()).map(|bodies| {
        assert_eq!(bodies.len(), 2);
        let last = bodies[1]["messages"].as_array().unwrap().last().unwrap();
        last["content"][0].clone()
    });
    assert_eq!(answers[0], answers[1]);
    let said = answers[0]["content"].as_str().unwrap();
    assert!(
        said.starts_with("The sub-agent was not started: "),
        "{said}"
    );
    assert_eq!(answers[0]["is_error"], true);
}
