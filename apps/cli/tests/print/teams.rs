//! Agent teams in print mode (F12 R62; fixtures/background/team-in-process-print.json), with the
//! packaged binary against the mock Provider (seam AS3). Print mode has no team:
//! RYUZI_EXPERIMENTAL_AGENT_TEAMS, the comparator's CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS (ADR
//! 0004), changes the Agent tool's offer and nothing a named call does. The teammates themselves
//! are the interactive shell's (terminal_teams). With no team, print mode asks nobody to shut down
//! and waits for no teammate (fixtures/background/team-shutdown-print.json): teams change what its
//! SendMessage takes alone.

use super::{state_file, trust_record, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
const VARIABLE: &str = "RYUZI_EXPERIMENTAL_AGENT_TEAMS";
/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";
const BOUND: Duration = Duration::from_secs(60);

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/team-in-process-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let recording = recording();
    let cases = recording["cases"].as_array().unwrap();
    cases.iter().find(|c| c["name"] == name).unwrap().clone()
}

/// The property names of the Agent tool's schema as the recorded case's first request offered it.
fn recorded_properties(name: &str) -> Vec<String> {
    let case = case(name);
    let offered = &case["expect"]["requests"][0]["offered"]["Agent"]["properties"];
    offered.as_object().unwrap().keys().cloned().collect()
}

/// A print run of `queue` with `teams`: each request it sent, in arrival order, with the time of
/// its arrival and of its reply, and the exit code. A script holding `@hold {gate}` is released
/// once `release` of the log says so, and one holding `@hold {lead_gate}` once the mock holds the
/// sub-agent's request.
struct Ran {
    requests: Vec<Value>,
    log: Vec<Value>,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(queue: &[String], teams: bool, release: impl Fn(&[Value]) -> bool) -> Ran {
    run_with(queue, teams, release, &[], &[])
}

/// [`run`] with the `options` after the Model and the variables `env`.
fn run_with(
    queue: &[String],
    teams: bool,
    release: impl Fn(&[Value]) -> bool,
    options: &[&str],
    env: &[(&str, &str)],
) -> Ran {
    let dirs = FreshDirs::new();
    let gate = dirs.harness().join("child.gate");
    let lead_gate = dirs.harness().join("lead.gate");
    let mut args = Vec::new();
    for (n, script) in queue.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        let script = script
            .replace("{gate}", &gate.display().to_string())
            .replace("{lead_gate}", &lead_gate.display().to_string());
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    fs::write(dirs.workspace.join("note.txt"), "NOTE_CONTENT_27\n").unwrap();
    let argv = ["-p", "Run the team probe.", "--model", MODEL];
    let argv: Vec<&str> = argv.iter().chain(options).copied().collect();
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard())
        .envs(env.iter().copied());
    if teams {
        command.env(VARIABLE, "1");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let drain = |mut stream: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = drain(Box::new(child.stdout.take().unwrap()));
    let err = drain(Box::new(child.stderr.take().unwrap()));
    let read_log = || -> Vec<Value> {
        let log = fs::read_to_string(dirs.harness().join("mock.jsonl")).unwrap_or_default();
        log.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    };
    let started = Instant::now();
    let mut released = false;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if !released && release(&read_log()) {
            fs::write(&gate, "").unwrap();
            released = true;
        }
        if !lead_gate.exists() && child_held(&read_log()).is_some() {
            fs::write(&lead_gate, "").unwrap();
        }
        if started.elapsed() > BOUND {
            let _ = fs::write(&gate, "");
            let _ = child.kill();
            let _ = child.wait();
            panic!("the run did not end");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = out.join().unwrap();
    let log = read_log();
    let requests = log
        .iter()
        .filter(|r| r["type"] == "request" && r["path"] == "/v1/messages")
        .map(|r| {
            let mut body: Value = serde_json::from_str(r["bodyUtf8"].as_str().unwrap()).unwrap();
            body["seq"] = r["seq"].clone();
            body
        })
        .collect();
    Ran {
        requests,
        log,
        code: status.code(),
        stdout,
        stderr: err.join().unwrap(),
    }
}

/// The mock's `held` entry of the sub-agent's request, once it holds that request.
fn child_held(log: &[Value]) -> Option<&Value> {
    let child = log.iter().find(|r| {
        r["type"] == "request" && r["bodyUtf8"].as_str().is_some_and(|b| b.contains(CHILD))
    })?;
    log.iter()
        .find(|r| r["type"] == "held" && r["seq"] == child["seq"])
}

fn properties(request: &Value) -> Vec<String> {
    agent_tool(request)["input_schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

fn agent_tool(request: &Value) -> &Value {
    let tools = request["tools"].as_array().unwrap();
    tools.iter().find(|t| t["name"] == "Agent").unwrap()
}

/// The content and error flag of the result of the call `id` among the requests.
fn result(requests: &[Value], id: &str) -> (String, bool) {
    let found = requests
        .iter()
        .flat_map(|r| r["messages"].as_array().unwrap())
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result of {id}"));
    let content = match &found["content"] {
        Value::String(text) => text.clone(),
        blocks => blocks[0]["text"].as_str().unwrap().to_owned(),
    };
    (content, found["is_error"] == true)
}

#[test]
fn teams_add_name_team_name_and_mode_to_the_agent_schema() {
    for (teams, recorded) in [(true, "on"), (false, "off")] {
        let ran = run(&[text_script("msg_27_ok", "OK")], teams, |_| false);
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
        let first = &ran.requests[0];
        assert_eq!(
            properties(first),
            recorded_properties(recorded),
            "{recorded}"
        );
        if !teams {
            continue;
        }
        let schema = &agent_tool(first)["input_schema"]["properties"];
        let offered = &case("on")["expect"]["requests"][0]["offered"]["Agent"]["properties"];
        assert_eq!(schema["name"]["type"], "string");
        assert_eq!(schema["name"]["pattern"], offered["name"]["pattern"]);
        assert_eq!(schema["team_name"]["type"], "string");
        assert_eq!(schema["mode"]["enum"], offered["mode"]["enum"]);
    }
}

#[test]
fn with_teams_a_named_call_is_an_ordinary_sub_agent_and_the_lead_goes_on_while_it_is_held() {
    let input = json!({"description": "Worker Alpha", "prompt": "MATE_ALPHA: report ready.",
        "subagent_type": "general-purpose", "name": "alpha", "team_name": "ignored-team",
        "run_in_background": true});
    let queue = [
        format!(
            "@unless {CHILD}\n\n{}",
            tool_use_script("msg_27_a", "toolu_27_a", "Agent", &input.to_string())
        ),
        format!(
            "@unless {CHILD}\n@hold {{lead_gate}}\n\n{}",
            tool_use_script("msg_27_l", "toolu_27_list", "ListAgents", "{}")
        ),
        format!(
            "@match {CHILD}\n@hold {{gate}}\n\n{}",
            text_script("msg_27_c", "ALPHA-ONE")
        ),
        format!(
            "@unless {CHILD}\n\n{}",
            text_script("msg_27_m", "MAIN-DONE")
        ),
        format!("@unless {CHILD}\n\n{}", text_script("msg_27_n", "NOTED")),
    ];
    for teams in [true, false] {
        // The two conversations' requests have no order of their own, so the lead's ListAgents
        // call waits until the child's request is held. The child's reply is released once the
        // lead's last request of its Turn was answered: the request that carries the listing.
        let ran = run(&queue, teams, |log| {
            let listed = log.iter().find(|r| {
                r["type"] == "request"
                    && r["bodyUtf8"]
                        .as_str()
                        .is_some_and(|b| b.contains("Subagents (1):"))
            });
            listed.is_some_and(|listed| {
                log.iter()
                    .any(|r| r["type"] == "response" && r["seq"] == listed["seq"])
            })
        });
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""), "{teams}");
        let (launched, error) = result(&ran.requests, "toolu_27_a");
        assert!(
            launched.starts_with("Async agent launched successfully."),
            "{teams}: {launched}"
        );
        assert!(!error);
        let (listing, _) = result(&ran.requests, "toolu_27_list");
        assert!(listing.contains("Subagents (1):\n  alpha ["), "{listing}");
        assert!(listing.contains("\u{b7}  general-purpose  \u{b7}  running"));
        assert!(!listing.contains("Teammates"), "{listing}");
        // The child was held until the lead's request with the listing had its reply.
        let held = child_held(&ran.log).unwrap();
        let released = ran
            .log
            .iter()
            .find(|r| r["type"] == "released" && r["seq"] == held["seq"])
            .unwrap();
        let listed = ran
            .requests
            .iter()
            .find(|r| r.to_string().contains("Subagents (1):"))
            .unwrap();
        let answered = ran
            .log
            .iter()
            .find(|r| r["type"] == "response" && r["seq"] == listed["seq"])
            .unwrap();
        assert!(held["tMs"].as_u64() < answered["tMs"].as_u64(), "{teams}");
        assert!(
            answered["tMs"].as_u64() <= released["tMs"].as_u64(),
            "{teams}"
        );
    }
}

/// The comparator refuses these names whether or not teams are on (names-on and names-off). The
/// messages are Ryuzi's words (ADR 0025); their facts: the reserved names, in any letter case,
/// and the shapes of an agent ID and a session ID; or what a name is made of and how long it may
/// be.
#[test]
fn a_reserved_or_misshapen_name_is_refused_before_anything_starts() {
    let names = [
        ("toolu_f27_c", "team-lead"),
        ("toolu_f27_d", "Bad Name"),
        ("toolu_f27_e", "Main"),
    ];
    let mut queue: Vec<String> = names
        .iter()
        .map(|(id, name)| {
            let input = json!({"description": "Worker", "prompt": "MATE: report ready.",
                "subagent_type": "general-purpose", "name": name});
            tool_use_script("msg_27_n", id, "Agent", &input.to_string())
        })
        .collect();
    queue.push(text_script("msg_27_m", "MAIN-DONE"));
    for (teams, recorded) in [(true, "names-on"), (false, "names-off")] {
        let ran = run(&queue, teams, |_| false);
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""), "{recorded}");
        assert_eq!(ran.requests.len(), 4, "{recorded}: no sub-agent started");
        let comparator = case(recorded);
        for (id, name) in names {
            let (ours, error) = result(&ran.requests, id);
            assert!(error, "{recorded} {name}: {ours}");
            let theirs = comparator["expect"]["requests"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|r| r["newMessages"].as_array().unwrap())
                .flat_map(|m| m["blocks"].as_array().unwrap())
                .find(|b| b["type"] == "tool_result" && b["tool_use_id"] == id)
                .unwrap()["content"]
                .as_str()
                .unwrap()
                .to_owned();
            let issues = |text: &str| -> Vec<Value> {
                let text = text
                    .strip_prefix("<tool_use_error>InputValidationError: ")
                    .unwrap_or_else(|| panic!("{text}"))
                    .strip_suffix("</tool_use_error>")
                    .unwrap();
                serde_json::from_str(text).unwrap()
            };
            let (ours, theirs) = (issues(&ours), issues(&theirs));
            for member in ["origin", "code", "format", "pattern", "path"] {
                assert_eq!(ours[0][member], theirs[0][member], "{name} {member}");
            }
            let message = ours[0]["message"].as_str().unwrap();
            let facts: &[&str] = match name {
                "Bad Name" => &["letter", "digit", "underscore", "hyphen", "64"],
                _ => &[
                    "main",
                    "team-lead",
                    "user",
                    "system",
                    "agent ID",
                    "session ID",
                ],
            };
            for fact in facts {
                assert!(message.contains(fact), "{name}: {fact} in {message}");
            }
        }
    }
}

/// The case `name` of the shutdown recording.
fn shutdown_case(name: &str) -> Value {
    let recording: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/team-shutdown-print.json"
    ))
    .unwrap();
    let cases = recording["cases"].as_array().unwrap();
    cases.iter().find(|c| c["name"] == name).unwrap().clone()
}

/// The recorded content of the result of the call `id` of the shutdown case `case`.
fn recorded_result(case: &str, id: &str) -> String {
    let results = shutdown_case(case)["expect"]["results"].clone();
    results[id]["content"].as_str().unwrap().to_owned()
}

/// p-forms and p-forms-off: with teams on, the lead's request is answered as sent, its approval is
/// an error and a plain string that reads as a protocol frame is refused; without teams the object
/// is no input, in the recorded words, and the frame is refused all the same. A refusal's record
/// says it after `Error: ` and nothing else.
#[test]
fn print_mode_takes_the_shutdown_forms_with_teams_on() {
    let send = |id: &str, to: &str, message: Value| {
        let input = json!({"to": to, "summary": "next task", "message": message});
        tool_use_script("msg_69", id, "SendMessage", &input.to_string())
    };
    let approval = json!({"type": "shutdown_response", "request_id": "shutdown-1@alpha",
        "approve": true});
    let queue = [
        tool_use_script(
            "msg_69",
            "toolu_69_load",
            "ToolSearch",
            r#"{"query":"select:SendMessage"}"#,
        ),
        send(
            "toolu_69_ask",
            "ghost",
            json!({"type": "shutdown_request", "reason": "DONE_69"}),
        ),
        send("toolu_69_approve", "team-lead", approval),
        send(
            "toolu_69_frame",
            "ghost",
            r#"{"type":"shutdown_request"}"#.into(),
        ),
        text_script("msg_69_m", "MAIN-DONE"),
    ];
    let options = ["--output-format", "stream-json", "--verbose"];
    for (teams, recorded) in [(true, "p-forms"), (false, "p-forms-off")] {
        let ran = run_with(&queue, teams, |_| false, &options, &[]);
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""), "{recorded}");
        let (loaded, _) = result(&ran.requests, "toolu_69_load");
        assert_eq!(loaded.contains("shutdown_response"), teams, "{loaded}");

        if teams {
            // The two shutdown forms are offered as recorded; the plan approval's is not.
            let tools = ran.requests[1]["tools"].as_array().unwrap();
            let send = tools.iter().find(|t| t["name"] == "SendMessage").unwrap();
            let ours = &send["input_schema"]["properties"]["message"]["anyOf"][1]["anyOf"];
            let case = shutdown_case(recorded);
            let offered = &case["expect"]["requests"][1]["offered"]["SendMessage"];
            let theirs = &offered["message"]["anyOf"][1]["anyOf"];
            assert_eq!(
                ours.as_array().unwrap()[..],
                theirs.as_array().unwrap()[..2]
            );
        }

        let (frame, error) = result(&ran.requests, "toolu_69_frame");
        let theirs = recorded_result(recorded, "toolu_f69_frame");
        let first = theirs.split(" \u{2014} ").next().unwrap();
        assert!(error && frame.starts_with(first), "{recorded}: {frame}");
        let record = |id: &str| {
            let lines = ran.stdout.lines();
            lines
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .find(|line| line["message"]["content"][0]["tool_use_id"] == id)
                .expect("the result's record")
        };
        let kept = record("toolu_69_frame");
        let text = frame.strip_prefix("<tool_use_error>").unwrap();
        let text = text.strip_suffix("</tool_use_error>").unwrap();
        assert_eq!(kept["tool_use_result"], format!("Error: {text}"));
        assert_eq!(kept.get("tool_result_meta"), None, "{kept}");

        let (asked, error) = result(&ran.requests, "toolu_69_ask");
        let (approved, approval_error) = result(&ran.requests, "toolu_69_approve");
        if !teams {
            let theirs = recorded_result(recorded, "toolu_f69_ghost");
            assert!(error && approval_error);
            assert_eq!([&asked, &approved], [&theirs, &theirs]);
            continue;
        }
        assert!(!error, "{asked}");
        let ours: Value = serde_json::from_str(&asked).unwrap();
        let request = ours["request_id"].as_str().unwrap();
        assert!(request.ends_with("@ghost"), "{request}");
        let theirs = recorded_result(recorded, "toolu_f69_ghost");
        let theirs: Value = serde_json::from_str(&theirs).unwrap();
        let theirs = theirs
            .to_string()
            .replace(theirs["request_id"].as_str().unwrap(), request);
        assert_eq!(asked, theirs);

        let theirs = recorded_result(recorded, "toolu_f69_lead_approve");
        let first = theirs.split(" To shut down").next().unwrap();
        assert!(approval_error && approved.starts_with(first), "{approved}");
        // The records keep the error as one, and the Model got it as a plain string.
        let kept = record("toolu_69_approve");
        assert_eq!(kept["tool_use_result"], format!("Error: {approved}"));
        assert!(kept["message"]["content"][0]["content"].is_string());
    }
}

/// The record of a send whose tool a rule takes away says so after one `Error: `, as any tool's
/// (fixtures/background/workflow-inline-print.json, the disabled Workflow call).
#[test]
fn a_send_without_its_tool_is_recorded_as_one_error() {
    let input = json!({"to": "ghost", "summary": "note", "message": "HELLO_69"});
    let queue = [
        tool_use_script("msg_69", "toolu_69_send", "SendMessage", &input.to_string()),
        text_script("msg_69_m", "MAIN-DONE"),
    ];
    let options = [
        "--output-format",
        "stream-json",
        "--verbose",
        "--disallowedTools",
        "SendMessage",
    ];
    let ran = run_with(&queue, true, |_| false, &options, &[]);
    assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
    let kept = ran
        .stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["message"]["content"][0]["tool_use_id"] == "toolu_69_send")
        .expect("the result's record");
    let used = kept["tool_use_result"].as_str().unwrap();
    let first = "Error: No such tool available: SendMessage. SendMessage is ";
    assert!(used.starts_with(first), "{used}");
    assert!(!used.contains("tool_use_error"), "{used}");
}

/// p-held and p-held-1000: print mode has no team, so it sends its lead no shutdown prompt and
/// bounds no teardown. A named sub-agent that is still held when the Turn ends is waited for, also
/// past RYUZI_TEAM_TEARDOWN_PARK_TIMEOUT_MS, and the run ends as usual.
#[test]
fn a_held_named_sub_agent_is_waited_for_past_the_teardown_park_time() {
    let input = json!({"description": "Worker Alpha", "prompt": "MATE_ALPHA: report ready.",
        "subagent_type": "general-purpose", "name": "alpha", "run_in_background": true});
    let queue = [
        format!(
            "@unless {CHILD}\n\n{}",
            tool_use_script("msg_69_a", "toolu_69_a", "Agent", &input.to_string())
        ),
        format!(
            "@match {CHILD}\n@hold {{gate}}\n\n{}",
            text_script("msg_69_c", "ALPHA-ONE")
        ),
        format!(
            "@unless {CHILD}\n\n{}",
            text_script("msg_69_m", "MAIN-DONE")
        ),
        format!("@unless {CHILD}\n\n{}", text_script("msg_69_n", "NOTED")),
    ];
    for name in ["p-held", "p-held-1000"] {
        let park = shutdown_case(name)["env"]["CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS"].clone();
        let env: Vec<(&str, &str)> = park
            .as_str()
            .map(|ms| ("RYUZI_TEAM_TEARDOWN_PARK_TIMEOUT_MS", ms))
            .into_iter()
            .collect();
        // Released well past the shortest park time once the lead's Turn had its last reply.
        let answered = std::cell::Cell::new(None::<Instant>);
        let held = |log: &[Value]| {
            let done = log.iter().filter(|r| r["type"] == "response").count();
            if done >= 2 && answered.get().is_none() {
                answered.set(Some(Instant::now()));
            }
            answered
                .get()
                .is_some_and(|at| at.elapsed() > Duration::from_millis(2_500))
        };
        let ran = run_with(&queue, true, held, &[], &env);
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""), "{name}");
        let child = child_held(&ran.log).expect("the held sub-agent");
        let released = ran
            .log
            .iter()
            .any(|r| r["type"] == "released" && r["seq"] == child["seq"]);
        assert!(released, "{name}: the run ended before the sub-agent did");
        // The lead's two requests, the sub-agent's and the notification's Turn.
        assert_eq!(ran.requests.len(), 4, "{name}");
        for request in &ran.requests {
            let messages = request["messages"].to_string();
            assert!(!messages.contains("shutdown"), "{name}: {messages}");
        }
        assert!(ran.requests[3]["messages"]
            .to_string()
            .contains("ALPHA-ONE"));
    }
}
