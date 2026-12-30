//! The workflow switches, the size guideline and the ultracode setting in print mode, with the
//! packaged binary against the mock Provider: the replay of
//! fixtures/background/workflow-switches-print.json and ultracode-print.json (F12 R67, R68, R70;
//! ticket 31). CLAUDE_CODE_ variables are set under their RYUZI_ names (ADR 0004).
//!
//! The texts the Model is sent are Ryuzi's own (ADR 0025 as amended by ADR 0079) and compared by
//! these facts alone:
//! - the guideline, in the Workflow description: whether it is the default or configured, the
//!   size's name and its agent count;
//! - the standing instruction, in a system-role message: full ("Ultracode is on", names the
//!   Workflow tool and any effort level), short ("Ultracode remains on", names the tool) or ended
//!   ("Ultracode is now off").
//!
//! Ryuzi's print mode refuses `--settings`, so the case that sets ultracode by that flag is not
//! replayed; the resume case that ends it sets it in the user settings file and removes it.

use std::fs;

use super::mock_session::{provider, workspace};
use super::DUMMY_KEY;
use crate::common::json::Json;
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::FreshDirs;
use serde_json::{json, Value};

fn switches() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-switches-print.json"
    ))
    .unwrap()
}

fn ultracode() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/ultracode-print.json"
    ))
    .unwrap()
}

/// A trusted workspace with the recorded settings of `case`.
fn prepared(case: &Value) -> FreshDirs {
    let dirs = workspace(json!({"allow": ["Workflow"]}));
    if let Some(user) = case.get("userSettings") {
        user_settings(&dirs, user);
    }
    if let Some(local) = case.get("localSettings") {
        let file = dirs.workspace.join(".ryuzi/settings.local.json");
        fs::write(file, local.to_string()).unwrap();
    }
    dirs
}

fn user_settings(dirs: &FreshDirs, settings: &Value) {
    fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
}

/// Runs `argv` with the recorded variables of `case` against the mock with `queue`: the bodies of
/// its requests and its stdout.
fn run(
    dirs: &FreshDirs,
    case: &Value,
    argv: &[String],
    stdin: &str,
    queue: &[String],
) -> (Vec<Value>, String) {
    let mock = provider(dirs, &[], queue);
    let stdout = launch(dirs, case, argv, stdin, &mock);
    (main_bodies(mock.finish_log()), stdout)
}

/// One launch of `argv` against `mock`, which a Session's launches share: its recipient is bound
/// to the address it sent to. Its stdout.
fn launch(
    dirs: &FreshDirs,
    case: &Value,
    argv: &[String],
    stdin: &str,
    mock: &MockProvider,
) -> String {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    for (name, value) in case["env"].as_object().into_iter().flatten() {
        let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
        command.env(name, value.as_str().unwrap());
    }
    let output = super::feed(&mut command, stdin);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{case}");
    assert_eq!(output.status.code(), Some(0), "{case}");
    String::from_utf8(output.stdout).unwrap()
}

/// The bodies of the main conversation's requests among the mock's `records`.
fn main_bodies(records: Vec<Json>) -> Vec<Value> {
    (records.iter())
        .map(|record| serde_json::from_str::<Value>(&record.to_text()).unwrap())
        .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
        .map(|request| serde_json::from_str(request["bodyUtf8"].as_str().unwrap()).unwrap())
        .filter(|body: &Value| body["tools"].is_array())
        .collect()
}

/// Runs each launch of the recorded `case` in one workspace, with `between` after each, and
/// compares what each one's request carries.
fn resume(case: &Value, dirs: &FreshDirs, between: impl Fn(&FreshDirs)) {
    let mock = provider(dirs, &[], &[]);
    let mut session = String::new();
    let mut sent = 0;
    let expected = case["expect"]["requests"].as_array().unwrap();
    for (turn, expected) in case["turns"].as_array().unwrap().iter().zip(expected) {
        let stdout = launch(dirs, case, &argv(turn, &session), "", &mock);
        let bodies = main_bodies(mock.log());
        assert_eq!(
            json!(kinds(&bodies[sent])),
            *expected,
            "{}",
            turn["argv"][1]
        );
        sent = bodies.len();
        session = session_id(&stdout);
        between(dirs);
    }
}

fn one_prompt(case: &Value) -> Vec<Value> {
    let argv = ["-p", "Say ok.", "--model", "claude-opus-5-5"].map(str::to_owned);
    run(&prepared(case), case, &argv, "", &[]).0
}

fn tool_names(body: &Value) -> Vec<String> {
    let tools = body["tools"].as_array().unwrap().iter();
    tools
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn any_of_the_four_switches_takes_the_workflow_tool_away() {
    let cases = switches()["switches"].as_array().unwrap().clone();
    let on = tool_names(&one_prompt(&json!({}))[0]);
    assert!(on.contains(&"Workflow".to_owned()));
    let off: Vec<_> = on.iter().filter(|name| *name != "Workflow").collect();
    for case in &cases {
        let offered = case["expect"]["workflowOffered"].as_bool().unwrap();
        let names = tool_names(&one_prompt(case)[0]);
        let names: Vec<_> = names.iter().collect();
        match offered {
            true => assert_eq!(names, on.iter().collect::<Vec<_>>(), "{}", case["case"]),
            false => assert_eq!(names, off, "{}", case["case"]),
        }
    }
}

/// The facts of the guideline sentence of the Workflow description, if it has one.
fn guideline(body: &Value) -> Value {
    let tools = body["tools"].as_array().unwrap();
    let tool = tools
        .iter()
        .find(|tool| tool["name"] == "Workflow")
        .unwrap();
    let description = tool["description"].as_str().unwrap();
    let Some((before, after)) = description.split_once(": keep a workflow under ") else {
        assert!(!description.contains("size guideline"), "{description}");
        return Value::Null;
    };
    let (source, size) = before.rsplit_once(", ").unwrap();
    let source = source.rsplit("\n\n").next().unwrap();
    assert!(source.contains("size guideline"), "{source}");
    json!({
        "size": size,
        "agents": after.split(' ').next().unwrap().parse::<u64>().unwrap(),
        "default": source.contains("default"),
        "place": "Workflow description",
    })
}

#[test]
fn the_size_guideline_is_in_the_workflow_description() {
    for case in switches()["sizes"].as_array().unwrap() {
        let bodies = one_prompt(case);
        assert_eq!(
            guideline(&bodies[0]),
            case["expect"]["guideline"],
            "{}",
            case["case"]
        );
        // Nothing else of the request carries it.
        let messages = bodies[0]["messages"].to_string() + &bodies[0]["system"].to_string();
        assert!(!messages.contains("size guideline"), "{}", case["case"]);
    }
}

#[test]
fn print_mode_shows_no_size_warning() {
    let case = switches()["warning"].clone();
    let dirs = prepared(&case);
    let argv = [
        "-p",
        "Run the workflow.",
        "--model",
        "claude-opus-5-5",
        "--output-format",
        "stream-json",
        "--verbose",
    ]
    .map(str::to_owned);
    let script = json!({"script": case["script"]}).to_string();
    let mut queue = vec![tool_use_script("msg_31", "toolu_31", "Workflow", &script)];
    queue.extend((0..5).map(|n| text_script(&format!("msg_31_{n}"), "ok")));
    let (bodies, stdout) = run(&dirs, &case, &argv, "", &queue);
    assert!(bodies.len() >= 3, "the run's agents sent requests");
    let sent: String = bodies.iter().map(Value::to_string).collect();
    for text in [stdout, sent] {
        assert!(!text.to_lowercase().contains("large workflow"));
    }
}

/// The orchestration texts of the system-role messages of `body`, in order, by kind.
fn kinds(body: &Value) -> Vec<Value> {
    let messages = body["messages"].as_array().unwrap().iter();
    let mut found = Vec::new();
    for message in messages {
        let role = message["role"].as_str().unwrap();
        let text = match message["content"].as_str() {
            Some(text) => text.to_owned(),
            None => (message["content"].as_array().unwrap().iter())
                .filter_map(|block| block["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        };
        for line in text.lines() {
            let kind = if line.starts_with("Ultracode is on") {
                assert!(line.contains("Workflow tool") && line.contains("any effort level"));
                "full"
            } else if line.starts_with("Ultracode remains on") {
                assert!(line.contains("Workflow tool"));
                "sparse"
            } else if line.starts_with("Ultracode is now off") {
                "off"
            } else if line.contains("\"ultracode\"") && line.contains("Workflow tool") {
                "keyword"
            } else {
                continue;
            };
            found.push(json!({"kind": kind, "role": role}));
        }
    }
    found
}

/// The recorded argv without `--settings`, with the Session `resume` names.
fn argv(turn: &Value, resume: &str) -> Vec<String> {
    let argv = turn["argv"].as_array().unwrap().iter();
    let mut words: Vec<String> = argv
        .map(|word| word.as_str().unwrap().replace("{sid}", resume))
        .collect();
    if let Some(at) = words.iter().position(|word| word == "--settings") {
        words.drain(at..at + 2);
    }
    words
}

fn session_id(stdout: &str) -> String {
    let first: Value = serde_json::from_str(stdout.lines().next().unwrap()).unwrap();
    first["session_id"].as_str().unwrap().to_owned()
}

/// A case of one launch: its requests' texts are the recorded ones.
fn replay(case: &Value) {
    let dirs = prepared(case);
    let mut queue = Vec::new();
    if case["case"] == "uc-tool-turn" {
        let input = json!({"file_path": dirs.workspace.join("none.txt")}).to_string();
        queue.push(tool_use_script("msg_31_t", "toolu_31_r", "Read", &input));
    }
    let (words, stdin) = match case.get("turns") {
        Some(turns) => (argv(&turns[0], ""), turns[0]["stdin"].as_str()),
        None => (argv(case, ""), None),
    };
    let (bodies, _) = run(&dirs, case, &words, stdin.unwrap_or_default(), &queue);
    let sent: Vec<_> = bodies.iter().map(kinds).collect();
    assert_eq!(json!(sent), case["expect"]["requests"], "{}", case["case"]);
}

fn ultracode_case(name: &str) -> Value {
    let cases = ultracode()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

#[test]
fn the_keyword_adds_nothing_in_print_mode() {
    let cases = ultracode()["cases"].as_array().unwrap().clone();
    let keyword = cases
        .iter()
        .filter(|case| case["case"].as_str().unwrap().starts_with("kw"));
    for case in keyword {
        replay(case);
    }
}

#[test]
fn the_ultracode_setting_stands_in_every_request() {
    for name in [
        "uc-user",
        "uc-false",
        "uc-off",
        "uc-keyword",
        "uc-trigger-false",
        "uc-effort-low",
        "uc-tool-turn",
    ] {
        replay(&ultracode_case(name));
    }
}

/// The first prompt's instruction joins the environment message, which follows the prompt, on that
/// request and after a resume.
#[test]
fn the_standing_instruction_joins_the_environment_message() {
    let recorded = ultracode()["placement"].clone();
    let case = ultracode_case("uc-resume");
    let dirs = prepared(&case);
    let mock = provider(&dirs, &[], &[]);
    let mut session = String::new();
    for turn in &case["turns"].as_array().unwrap()[..2] {
        session = session_id(&launch(&dirs, &case, &argv(turn, &session), "", &mock));
    }
    let bodies = main_bodies(mock.finish_log());
    assert_eq!(bodies.len(), 2);
    for body in &bodies {
        let messages = body["messages"].as_array().unwrap();
        let first = &messages[..recorded["roles"].as_array().unwrap().len()];
        let roles: Vec<_> = first.iter().map(|m| m["role"].clone()).collect();
        assert_eq!(json!(roles), recorded["roles"]);
        let at = recorded["message"].as_u64().unwrap() as usize;
        let text = messages[at]["content"].to_string();
        let find = |start: &str| {
            text.find(start)
                .unwrap_or_else(|| panic!("{start}: {text}"))
        };
        assert!(find("# Environment") < find("Ultracode is on"));
        // The reply follows, if any: no other system message.
        let next = messages.get(first.len()).map(|m| &m["role"]);
        assert!(next.is_none_or(|role| role == "assistant"), "{next:?}");
    }
}

#[test]
fn a_resumed_session_repeats_the_instruction_in_short_after_ten_prompts() {
    let case = ultracode_case("uc-resume");
    resume(&case, &prepared(&case), |_| {});
}

#[test]
fn a_session_resumed_without_the_setting_is_told_once_that_it_ended() {
    let case = ultracode_case("uc-resume-off");
    let dirs = prepared(&case);
    user_settings(&dirs, &json!({"ultracode": true}));
    resume(&case, &dirs, |dirs| user_settings(dirs, &json!({})));
}

/// R70's gap: the standing instruction is for the Model the recordings use.
#[test]
fn another_model_gets_no_standing_instruction() {
    let case = json!({"userSettings": {"ultracode": true}});
    let argv = ["-p", "Say ok.", "--model", "claude-haiku-5-5"].map(str::to_owned);
    let (bodies, _) = run(&prepared(&case), &case, &argv, "", &[]);
    assert!(kinds(&bodies[0]).is_empty());
}
