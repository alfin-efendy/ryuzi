//! The Model and effort of a Workflow script's agent() calls in print mode, with the packaged
//! binary against the mock Provider: the replay of fixtures/background/workflow-model-print.json
//! (F12 R66, ticket 48). The call's `model` and `effort`, the sub-agent variables and
//! RYUZI_WORKFLOW_SUBAGENT_MODEL, the comparator's CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL (ADR
//! 0004), alone and paired (AC1, AC2).
//!
//! Ryuzi has no aliases of its own (ADR 0001): where the recording names the comparator's Model ID
//! of an alias a source names, Ryuzi's request names what `--model` with that alias sends (ADR
//! 0036). Which source wins, and the effort, are the recording's, but for one Ryuzi difference: a
//! name Ryuzi knows no effort levels of, an alias among them (F04), asks for no effort, as
//! `--model` with that name does not.
//!
//! The guidance of agent() options is compared by its facts alone, in Ryuzi's words (ADR 0025 as
//! amended by ADR 0079). The comparator carries it in its workflow-authoring skill, which Ryuzi
//! has not, so Ryuzi's Workflow description carries it. The debug line about an ignored option is
//! not compared with the recording.

use std::collections::BTreeMap;
use std::fs;

use super::mock_session::{provider, workspace};
use super::DUMMY_KEY;
use crate::common::mock::{text_script, tool_use_script};
use crate::common::{family_model, FreshDirs};
use serde_json::{json, Value};

/// The main conversation's Model in every case.
const MAIN: &str = "claude-opus-5-5";

/// The comparator's Model IDs of the aliases the calls and variables name.
const ALIASES: [(&str, &str); 3] = [
    ("sonnet", "claude-sonnet-5-5"),
    ("opus", "claude-opus-5-5"),
    ("haiku", "claude-haiku-5-5"),
];

/// The probe whose call's model is the number 5, which starts no agent unless it is ignored.
const NOT_A_NAME: u64 = 10;

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-model-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// One finished run: the bodies of its requests, its last result record and its debug log.
struct Ran {
    bodies: Vec<Value>,
    result: Value,
    debug: String,
}

/// Runs `argv` with the variables `env` in a workspace with the rules `permissions`, against the
/// mock with `queue`, and expects success with nothing on stderr.
fn run(permissions: Value, argv: &[String], env: &[(String, String)], queue: &[String]) -> Ran {
    let dirs: FreshDirs = workspace(permissions);
    let mock = provider(&dirs, &[], queue);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard())
        .envs(env.iter().map(|(name, value)| (name, value)));
    let output = command.output().expect("launch the packaged binary");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    let bodies = (mock.finish_log().iter())
        .map(|record| serde_json::from_str::<Value>(&record.to_text()).unwrap())
        .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
        .map(|request| serde_json::from_str(request["bodyUtf8"].as_str().unwrap()).unwrap())
        .collect();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut records = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let result = records.rfind(|record| record["type"] == "result");
    let debug = fs::read_to_string(dirs.workspace.join("debug.log")).unwrap_or_default();
    Ran {
        bodies,
        result: result.unwrap_or_default(),
        debug,
    }
}

/// The recorded variables of `case` under Ryuzi's names (ADR 0004).
fn variables(case: &Value) -> Vec<(String, String)> {
    let env = case["env"].as_object().unwrap().iter();
    env.map(|(name, value)| {
        let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
        (name, value.as_str().unwrap().to_owned())
    })
    .collect()
}

fn argv(case: &Value) -> Vec<String> {
    let argv = case["argv"].as_array().unwrap().iter();
    argv.map(|arg| arg.as_str().unwrap().to_owned()).collect()
}

/// Replays a case that runs the recorded script: the main conversation calls Workflow and ends
/// its Turn, and every agent gets the text `ok`.
fn replay(case: &Value) -> Ran {
    let script = recorded()["script"].clone();
    let routed = |script: String| format!("@match {OFFERS_WORKFLOW}\n\n{script}");
    let mut queue = vec![
        routed(tool_use_script(
            "msg_wf48",
            "toolu_wf48",
            "Workflow",
            &json!({ "script": script }).to_string(),
        )),
        routed(text_script("msg_after48", "AFTER-FORTY-EIGHT")),
    ];
    let calls = recorded()["options"].as_array().unwrap().len();
    queue.extend((0..calls).map(|_| {
        format!(
            "@unless {OFFERS_WORKFLOW}\n\n{}",
            text_script("msg_agent48", "ok")
        )
    }));
    queue.push(routed(text_script("msg_note48", "NOTIFIED-FORTY-EIGHT")));
    let permissions = case["localSettings"]["permissions"].clone();
    run(permissions, &argv(case), &variables(case), &queue)
}

/// The probe number an agent's request names in its task, `None` for a main request.
fn probe(body: &Value) -> Option<u64> {
    let first = body["messages"][0].to_string();
    let after = first.split_once("PROBE-")?.1;
    let offers_workflow =
        (body["tools"].as_array().unwrap().iter()).any(|t| t["name"] == "Workflow");
    (!offers_workflow).then(|| after[..2].parse().unwrap())
}

/// Each agent's Model and effort, by probe.
fn agents(ran: &Ran) -> BTreeMap<u64, (String, Value)> {
    let found = ran.bodies.iter().filter_map(|body| {
        let model = body["model"].as_str().unwrap().to_owned();
        Some((
            probe(body)?,
            (model, body["output_config"]["effort"].clone()),
        ))
    });
    found.collect()
}

/// The names a sub-agent's call resolves to a Model of its family.
const FAMILIES: [&str; 4] = ["sonnet", "opus", "haiku", "fable"];

/// What `--model` with each name sends: the Model, and whether it asks for an effort.
#[derive(Default)]
struct Selections(BTreeMap<String, (String, bool)>);

impl Selections {
    fn of(&mut self, selected: &str) -> (String, bool) {
        let sent = self.0.entry(selected.to_owned()).or_insert_with(|| {
            let argv = ["-p", "Do the work.", "--model", selected].map(str::to_owned);
            let ran = run(json!({}), &argv, &[], &[]);
            let model = ran.bodies[0]["model"].as_str().unwrap().to_owned();
            (model, ran.bodies[0]["output_config"]["effort"].is_string())
        });
        sent.clone()
    }
}

/// The result list the run's notification carries.
fn results(ran: &Ran) -> Vec<String> {
    let last = ran.bodies.last().unwrap()["messages"].to_string();
    let after = last.split_once("<result>").expect("a result").1;
    let result = after.split_once("</result>").unwrap().0;
    // The list is JSON inside the request's JSON string.
    let text: String = serde_json::from_str(&format!("\"{result}\"")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The count `tag` of the run's notification.
fn count(ran: &Ran, tag: &str) -> u64 {
    let last = ran.bodies.last().unwrap()["messages"].to_string();
    let after = last.split_once(&format!("<{tag}>")).expect("a count").1;
    after.split_once('<').unwrap().0.parse().unwrap()
}

/// The input and output tokens a result record's `usage` counts for each Model.
fn tokens(usage: &Value) -> BTreeMap<String, (u64, u64)> {
    let models = usage.as_object().expect("the usage by Model").iter();
    let count = |used: &Value, name: &str| used[name].as_u64().unwrap();
    models
        .map(|(model, used)| {
            let counts = (count(used, "inputTokens"), count(used, "outputTokens"));
            (model.clone(), counts)
        })
        .collect()
}

/// What each reply of the recording, and of this mock, counts: input and output tokens.
const REPLY: (u64, u64) = (12, 5);

/// The source a recorded Model came from: the workflow variable when it applies, else the call's
/// model when it applies, else the sub-agent variable, else the main Model. Gives the name of
/// that source.
fn source_of(case: &Value, probe: u64, recorded_model: &str) -> String {
    let env = &case["env"];
    let forced = env["CLAUDE_CODE_SUBAGENT_MODEL_FORCE"].is_string();
    let named = |value: Option<&str>| {
        let value = value.filter(|value| !value.is_empty())?;
        Some(match value.eq_ignore_ascii_case("inherit") {
            true => MAIN.to_owned(),
            false => value.to_owned(),
        })
    };
    let workflow = env["CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL"].as_str();
    let workflow = workflow.filter(|value| !value.eq_ignore_ascii_case("inherit") && !forced);
    let workflow = named(workflow);
    // The options are JavaScript source: `model: 'x'` names the call's model.
    let options = recorded()["options"][probe as usize]
        .as_str()
        .unwrap()
        .to_owned();
    let call = (options.split_once("model: '")).map(|(_, rest)| rest.split_once('\'').unwrap().0);
    let call = named(call).filter(|_| !forced && workflow.is_none());
    let variable = named(env["CLAUDE_CODE_SUBAGENT_MODEL"].as_str());
    let sources = [workflow, call, variable, Some(MAIN.to_owned())];
    let id = |model: &str| {
        let alias = ALIASES.iter().find(|(alias, _)| *alias == model);
        alias.map_or(model, |(_, id)| id).to_owned()
    };
    (sources.into_iter().flatten())
        .find(|model| id(model) == recorded_model)
        .unwrap_or_else(|| panic!("{}/{probe}: no source names {recorded_model}", case["case"]))
}

/// Replays each of `names` and compares every agent request's Model and effort, the usage the
/// last result counts for each Model, the script's result list and the notification's agent
/// counts with the recording.
fn compare(names: &[&str]) {
    let mut selections = Selections::default();
    let mut failures = Vec::new();
    for name in names {
        let case = case(name);
        let expect = &case["expect"];
        let ran = replay(&case);
        let sent = agents(&ran);
        let mut usage = tokens(&expect["modelUsage"]);
        let recorded: Vec<&Value> = (expect["requests"].as_array().unwrap().iter())
            .filter(|request| request["role"] == "agent")
            .collect();
        for request in &recorded {
            let probe = request["probe"].as_u64().unwrap();
            let model = request["model"].as_str().unwrap();
            let selected = source_of(&case, probe, model);
            // A family name goes out as a sub-agent's does (R12, `ModelRef::family_member`; ADR
            // 0099), not as `--model` sends it (ADR 0001 D1).
            let (model, effort) = match FAMILIES.iter().any(|f| selected.eq_ignore_ascii_case(f)) {
                true => (family_model(model).to_owned(), request["effort"].clone()),
                false => {
                    let (model, effortful) = selections.of(&selected);
                    let effort = match effortful {
                        true => request["effort"].clone(),
                        false => Value::Null,
                    };
                    (model, effort)
                }
            };
            // The recorded usage, a Model of another ID in Ryuzi under that ID.
            let counted = usage.get_mut(request["model"].as_str().unwrap()).unwrap();
            *counted = (counted.0 - REPLY.0, counted.1 - REPLY.1);
            let counted = usage.entry(model.clone()).or_default();
            *counted = (counted.0 + REPLY.0, counted.1 + REPLY.1);
            let expected = (model, effort);
            match sent.get(&probe) {
                Some(got) if *got == expected => {}
                got => failures.push(format!("{name}/{probe}: {got:?}, {expected:?} recorded")),
            }
        }
        assert_eq!(sent.len(), recorded.len(), "{name}: agents that asked");
        usage.retain(|_, counted| *counted != (0, 0));
        let counted = tokens(&ran.result["modelUsage"]);
        if counted != usage {
            failures.push(format!("{name}: usage {counted:?}, {usage:?} recorded"));
        }
        // A call the recording refuses throws into the script; its words are the reference
        // engine's own accident, so only that it threw is compared.
        let thrown = |results: &[String]| -> Vec<bool> {
            results.iter().map(|r| r.starts_with("ERROR ")).collect()
        };
        let recorded_results: Vec<String> =
            serde_json::from_value(expect["results"].clone()).unwrap();
        assert_eq!(thrown(&results(&ran)), thrown(&recorded_results), "{name}");
        for (tag, member) in [
            ("agent_count", "count"),
            ("agents_done", "done"),
            ("agents_error", "error"),
        ] {
            assert_eq!(count(&ran, tag), expect["agents"][member], "{name}: {tag}");
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AC1: each call's model and effort, alone and paired, over the sub-agent variables and the
/// main conversation's effort; an invalid alias goes out as named, an effort that names no level
/// is ignored, and a model that is no name throws into the script.
#[test]
fn a_workflow_agent_asks_for_the_model_and_effort_the_call_and_defaults_give() {
    compare(&[
        "base",
        "sub-model",
        "sub-effort",
        "eff-main",
        "eff-main-sub",
    ]);
    assert_eq!(case("base")["expect"]["agents"]["error"], 1);
    assert_eq!(recorded()["options"][NOT_A_NAME as usize], "{ model: 5 }");
}

/// AC2: RYUZI_WORKFLOW_SUBAGENT_MODEL, unless empty or inherit in any case, names every agent's
/// Model over the call's and the sub-agent variable; the effort stays the call's.
#[test]
fn the_workflow_model_variable_applies_unless_empty_or_inherit() {
    compare(&[
        "wf-empty",
        "wf-empty-sub",
        "wf-inherit",
        "wf-inherit-sub",
        "wf-set",
        "wf-set-sub",
    ]);
}

/// AC2: with RYUZI_SUBAGENT_MODEL_FORCE the call's model is ignored and the workflow variable,
/// which no managed setting holds, is not used: the sub-agent variable or the main Model.
#[test]
fn under_force_the_calls_model_and_an_unmanaged_workflow_model_are_ignored() {
    compare(&["f-alone", "f-sub", "f-wf", "f-wf-sub"]);
}

/// The lines Ryuzi's debug log holds about an ignored model option, from the message on.
fn ignored(debug: &str) -> Vec<String> {
    let lines = debug.lines();
    let mut found: Vec<String> = lines
        .filter_map(|line| Some(line[line.find("Workflow agent model")?..].to_owned()))
        .collect();
    found.sort();
    found
}

/// AC2: each call whose options hold a model that is ignored writes one line to the debug log,
/// naming the value and why; a call whose model applies writes none.
#[test]
fn an_ignored_model_option_is_written_to_the_debug_log() {
    // The values of the calls whose options hold `model`, the number and null among them.
    let values = [
        "sonnet",
        "haiku",
        "claude-probe-full",
        "bogus-alias",
        "inherit",
        "opus",
        "",
        "null",
        "5",
        "sonnet",
    ];
    for (name, reason) in [
        ("wf-set", "RYUZI_WORKFLOW_SUBAGENT_MODEL is set"),
        ("f-alone", "RYUZI_SUBAGENT_MODEL_FORCE is on"),
    ] {
        let mut expected: Vec<String> = (values.iter())
            .map(|value| format!("Workflow agent model \"{value}\" ignored: {reason}"))
            .collect();
        expected.sort();
        assert_eq!(ignored(&replay(&case(name)).debug), expected, "{name}");
    }
    assert_eq!(ignored(&replay(&case("base")).debug), Vec::<String>::new());
}

/// AC2: the guidance of agent() options permits a model choice unless FORCE or a workflow
/// variable that applies takes it away. It always tells of the effort option, and what an omitted
/// effort gives: the configured sub-agent default with RYUZI_SUBAGENT_EFFORT, else the
/// conversation's effort. Facts: `opts.model`, `opts.effort`, "configured sub-agent default",
/// "this conversation's effort".
#[test]
fn the_workflow_guidance_offers_a_model_choice_unless_it_is_forced() {
    for name in [
        "g-base",
        "g-sub-model",
        "g-sub-effort",
        "g-wf-empty",
        "g-wf-inherit",
        "g-wf-set",
        "g-force",
        "g-force-wf",
    ] {
        let case = case(name);
        let guidance = &case["expect"]["guidance"];
        let argv = ["-p", "Do the work.", "--model", MAIN].map(str::to_owned);
        let permissions = case["localSettings"]["permissions"].clone();
        let ran = run(permissions, &argv, &variables(&case), &[]);
        let tools = ran.bodies[0]["tools"].as_array().unwrap();
        let workflow = tools.iter().find(|tool| tool["name"] == "Workflow");
        let description = workflow.expect("Workflow")["description"].as_str().unwrap();
        assert_eq!(
            description.contains("opts.model"),
            guidance["modelOption"],
            "{name}: {description}"
        );
        assert!(description.contains("opts.effort"), "{name}: {description}");
        // Every variant still tells of isolation (ticket 50) and of what narrows an agent
        // (ticket 99).
        for option in [
            "isolation",
            "agentType",
            "disallowedTools",
            "bashCommandClamp",
        ] {
            let named = description.contains(&format!("`opts.{option}`"));
            assert!(named, "{name}: {option}: {description}");
        }
        let default = guidance["effortWhenOmitted"] == "subagentDefault";
        assert_eq!(
            description.contains("configured sub-agent default"),
            default,
            "{name}: {description}"
        );
        assert_eq!(
            description.contains("this conversation's effort"),
            !default,
            "{name}: {description}"
        );
    }
}
