//! A sub-agent's Model and effort in print mode, against
//! fixtures/background/subagent-model-print.json: the call's `model` and `effort`, the `--agents`
//! definition's, and the sub-agent variables, which the recording sets under the comparator's
//! `CLAUDE_CODE_SUBAGENT_` names and Ryuzi reads under its `RYUZI_SUBAGENT_` names (ADR 0004).
//! Ryuzi has no aliases of its own (ADR 0001): a chosen alias goes through the Session's Model
//! resolver as `--model` does (ADR 0036), so where the recording names the comparator's Model ID
//! of an alias, Ryuzi's request names the request `--model` with that alias gives. Which source
//! wins is the recording's.
use super::*;
use common::mock::text_script;
use serde_json::Value;

/// The comparator's Model IDs of the call's aliases (the recording's summary).
const ALIASES: [(&str, &str); 4] = [
    ("sonnet", "claude-sonnet-5-5"),
    ("opus", "claude-opus-5-5"),
    ("haiku", "claude-haiku-5-5"),
    ("fable", "claude-fable-5-2"),
];
/// What the sub-agent's first message carries in every case of the recording.
const TASK: &str = "Do CHILD_TASK_04.";

fn recording() -> Value {
    serde_json::from_str(&common::fixture("background/subagent-model-print.json").to_text())
        .unwrap()
}

fn case(name: &str) -> Value {
    let recording = recording();
    let cases = recording["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The recording's variable under Ryuzi's name (ADR 0004).
fn ryuzi_name(name: &str) -> &'static str {
    match name {
        "CLAUDE_CODE_SUBAGENT_MODEL" => "RYUZI_SUBAGENT_MODEL",
        "CLAUDE_CODE_SUBAGENT_MODEL_FORCE" => "RYUZI_SUBAGENT_MODEL_FORCE",
        "CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS" => "RYUZI_SUBAGENT_NO_SMALL_MODELS",
        "CLAUDE_CODE_SUBAGENT_EFFORT" => "RYUZI_SUBAGENT_EFFORT",
        "CLAUDE_CODE_SUBAGENT_HISTORY" => "RYUZI_SUBAGENT_HISTORY",
        other => panic!("not a sub-agent variable: {other}"),
    }
}

fn argv(case: &Value) -> Vec<String> {
    let argv = case["argv"].as_array().unwrap().iter();
    argv.map(|arg| arg.as_str().unwrap().to_owned()).collect()
}

/// Runs a case against the mock with its recorded queue and its variables under Ryuzi's names,
/// and `env` besides.
fn run(case: &Value, env: &[(&'static str, &str)]) -> ToolRun {
    let mut setup = Setup::default();
    for (name, value) in case["env"].as_object().unwrap() {
        (setup.env).push((ryuzi_name(name), value.as_str().unwrap().to_owned()));
    }
    for (name, value) in env {
        setup.env.push((name, (*value).to_owned()));
    }
    let queue = case["queue"].as_array().unwrap().clone();
    let argv = argv(case);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    ToolRun::new(&argv, &setup, |_| {
        let scripts = queue.iter().enumerate().map(|(index, reply)| {
            let call = &reply["queuedToolUse"];
            match call.is_null() {
                true => text_script(&format!("msg_{index}"), reply["text"].as_str().unwrap()),
                false => tool_use_script(
                    &format!("msg_{index}"),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
                ),
            }
        });
        scripts.collect()
    })
}

fn bodies(run: &ToolRun) -> Vec<Value> {
    let requests = run.requests.iter();
    requests
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect()
}

/// The sub-agent's request: the one whose first message carries the call's task.
fn sub_agent(run: &ToolRun) -> Value {
    let found = bodies(run)
        .into_iter()
        .find(|body| body["messages"][0].to_string().contains(TASK));
    found.unwrap_or_else(|| panic!("no sub-agent request: {}", run.stderr()))
}

fn recorded_sub_agent(case: &Value) -> &Value {
    let requests = case["expect"]["requests"].as_array().unwrap();
    let found = requests.iter().find(|r| r["conversation"] == "sub-agent");
    found.unwrap_or_else(|| panic!("{}: no recorded sub-agent", case["name"]))
}

/// The Agent tool request 1 offers.
fn agent_tool(run: &ToolRun) -> Value {
    let tools = bodies(run)[0]["tools"].as_array().unwrap().clone();
    let agent = tools.into_iter().find(|tool| tool["name"] == "Agent");
    agent.expect("the Agent tool")
}

fn option(argv: &[String], name: &str) -> Option<String> {
    let at = argv.iter().position(|arg| arg == name)?;
    argv.get(at + 1).cloned()
}

/// The Model each source of a case names, in the recorded order (call, definition, variable,
/// the main Model), with what it is sent as in Ryuzi: as named, `inherit` as the main Model.
fn sources(case: &Value) -> Vec<(&'static str, String)> {
    let argv = argv(case);
    let main = option(&argv, "--model").unwrap();
    let definitions: Value = serde_json::from_str(&option(&argv, "--agents").unwrap()).unwrap();
    let call = case["queue"][0]["queuedToolUse"]["input"]["model"].as_str();
    let kind = case["queue"][0]["queuedToolUse"]["input"]["subagent_type"]
        .as_str()
        .unwrap();
    let defined = definitions[kind]["model"].as_str();
    let variable = case["env"]["CLAUDE_CODE_SUBAGENT_MODEL"].as_str();
    let named = [
        ("call", call),
        ("definition", defined),
        ("variable", variable),
    ];
    let mut sources: Vec<(&'static str, String)> = named
        .into_iter()
        .filter_map(|(source, model)| Some((source, model?.to_owned())))
        .map(|(source, model)| match model.as_str() {
            "inherit" => (source, main.clone()),
            _ => (source, model),
        })
        .collect();
    sources.push(("main", main));
    sources
}

/// The comparator's Model ID of what a source names.
fn comparator_id(model: &str) -> &str {
    let alias = ALIASES.iter().find(|(alias, _)| *alias == model);
    alias.map_or(model, |(_, id)| id)
}

/// The Model Ryuzi's sub-agent request names: that of the first source whose Model is the one
/// the recording's sub-agent request names.
fn expected_model(case: &Value) -> (&'static str, String) {
    let recorded = recorded_sub_agent(case)["model"].as_str().unwrap();
    let sources = sources(case);
    let found = sources
        .into_iter()
        .find(|(_, model)| comparator_id(model) == recorded);
    found.unwrap_or_else(|| panic!("{}: no source names {recorded}", case["name"]))
}

fn model_cases() -> Vec<String> {
    let recording = recording();
    let names = recording["cases"].as_array().unwrap().iter();
    let names = names.map(|case| case["name"].as_str().unwrap().to_owned());
    let extra = [
        "x-c-opus",
        "x-c-haiku",
        "x-c-fable",
        "x-v-alias",
        "x-d-full",
        "x-d-inherit",
        "x-v-inherit",
        "x-v-inherit-d",
        "x-v-inherit-only",
        "x-f-inherit",
        "x-f-alias",
        "x-force-only",
        "x-gp-v",
    ];
    names
        .filter(|name| {
            name.starts_with("m-") || name.starts_with("f-") || extra.contains(&name.as_str())
        })
        .collect()
}

/// AC1, AC3 (FORCE): the sub-agent runs on the Model of the source the recording shows winning,
/// alone and in each combination, with and without RYUZI_SUBAGENT_MODEL_FORCE; with FORCE the
/// Agent tool of request 1 has no model member. Guard (m-none): without a source the sub-agent
/// keeps the main Model.
#[test]
fn a_sub_agent_runs_on_the_model_the_recorded_order_gives() {
    let mut failures = Vec::new();
    for name in model_cases() {
        let case = case(&name);
        let (source, expected) = expected_model(&case);
        let run = run(&case, &[]);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let sent = sub_agent(&run)["model"].as_str().unwrap().to_owned();
        if sent != expected {
            failures.push(format!(
                "{name}: {sent}, the {source}'s {expected} expected"
            ));
        }
        let recorded = &case["expect"]["requests"][0]["agentTool"]["model"];
        let offered = &agent_tool(&run)["input_schema"]["properties"]["model"];
        match recorded.is_null() {
            true => assert!(offered.is_null(), "{name}: model offered under FORCE"),
            false => assert_eq!(offered["enum"], recorded["enum"], "{name}"),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AC1: an alias the call names goes out as `--model` with that alias sends it: the Session's
/// Model resolver, with no alias table of Ryuzi's own (ADR 0001, ADR 0036).
#[test]
fn a_called_alias_goes_out_as_the_model_option_sends_it() {
    let case = case("x-c-haiku");
    assert_eq!(recorded_sub_agent(&case)["model"], "claude-haiku-5-5");
    let run = run(&case, &[]);
    let option = ToolRun::new(
        &["-p", "Do the work.", "--model", "haiku"],
        &Setup::default(),
        |_| Vec::new(),
    );
    assert_eq!(option.code(), Some(0), "{}", option.stderr());
    assert_eq!(sub_agent(&run)["model"], bodies(&option)[0]["model"]);
}

/// Edge: a Model the Session's resolver cannot resolve gets, as the call's result, the refusal
/// `--model` gets for it, and no request goes out for the sub-agent.
#[test]
fn an_unresolvable_sub_agent_model_gets_the_model_options_refusal() {
    let selected = "nosuch::probe-model";
    let case = case("m-none");
    let run = run(&case, &[("RYUZI_SUBAGENT_MODEL", selected)]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let option = ToolRun::new(
        &["-p", "Do the work.", "--model", selected],
        &Setup::default(),
        |_| Vec::new(),
    );
    assert_ne!(option.code(), Some(0));
    let refusal = option.stderr();
    let refusal = refusal.trim().trim_start_matches("Error: ");
    assert!(!refusal.is_empty());
    assert_refusal(&run, refusal);
}

#[test]
fn another_providers_model_needs_consent_before_the_sub_agent_sends_anything() {
    let run = run(
        &case("m-none"),
        &[
            ("OPENAI_API_KEY", "dummy-openai-key"),
            ("RYUZI_SUBAGENT_MODEL", "openai::gpt-mock"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_refusal(
        &run,
        "Sending this conversation to OpenAI (openai::gpt-mock) needs your confirmation, which a \
         non-interactive run cannot give. Nothing was sent.",
    );
}

fn assert_refusal(run: &ToolRun, refusal: &str) {
    let bodies = bodies(run);
    assert_eq!(bodies.len(), 2, "no sub-agent request");
    let result = &bodies[1]["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(result["type"], "tool_result");
    assert_eq!(result["is_error"], true);
    let text = match &result["content"] {
        Value::String(text) => text.clone(),
        blocks => blocks[0]["text"].as_str().unwrap().to_owned(),
    };
    assert!(text.contains(refusal), "{text:?} lacks {refusal:?}");
}

/// AC2: the sub-agent asks for the effort the recording's sub-agent request carries: the call's,
/// the definition's or RYUZI_SUBAGENT_EFFORT's, alone and combined; `inherit` and a word that
/// names no level leave the Model's own.
#[test]
fn a_sub_agent_asks_for_the_effort_the_recorded_order_gives() {
    let recording = recording();
    let names = recording["cases"].as_array().unwrap().iter();
    let names = names.map(|case| case["name"].as_str().unwrap().to_owned());
    let names: Vec<String> = names
        .filter(|name| {
            name.starts_with("e-")
                || matches!(name.as_str(), "x-e-inherit" | "x-e-bad" | "x-e-c-lower")
        })
        .collect();
    assert_eq!(names.len(), 11);
    let mut failures = Vec::new();
    for name in names {
        let case = case(&name);
        let run = run(&case, &[]);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let sent = &sub_agent(&run)["output_config"]["effort"];
        let recorded = &recorded_sub_agent(&case)["effort"];
        if sent != recorded {
            failures.push(format!("{name}: {sent}, {recorded} recorded"));
        }
        let main = &bodies(&run)[0]["output_config"]["effort"];
        assert_eq!(main, &case["expect"]["requests"][0]["effort"], "{name}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AC3: RYUZI_SUBAGENT_NO_SMALL_MODELS changes neither the offered enum nor the Model of a call
/// naming sonnet or haiku, as recorded outside a launch a host manages (the n cases).
#[test]
fn no_small_models_alone_changes_neither_the_offer_nor_the_model() {
    for name in [
        "n-none",
        "n-c-sonnet",
        "n-c-haiku",
        "n-c-opus",
        "n-d-haiku",
        "n-v-haiku",
    ] {
        let case = case(name);
        assert_eq!(case["env"]["CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS"], "1");
        let run = run(&case, &[]);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let recorded = &case["expect"]["requests"][0]["agentTool"]["model"]["enum"];
        let offered = &agent_tool(&run)["input_schema"]["properties"]["model"]["enum"];
        assert_eq!(offered, recorded, "{name}");
        let (_, expected) = expected_model(&case);
        assert_eq!(sub_agent(&run)["model"], expected.as_str(), "{name}");
    }
}

/// R24: RYUZI_SUBAGENT_HISTORY=0 leaves the sub-agent's request as it is without the variable
/// (p-h0 and p-unset differ only by the run's folder).
#[test]
fn the_history_variable_leaves_the_sub_agents_request_unchanged() {
    let (off, unset) = (case("p-h0"), case("p-unset"));
    assert_eq!(
        recorded_sub_agent(&off)["messages"],
        recorded_sub_agent(&unset)["messages"]
    );
    let task = |run: &ToolRun| {
        let found = bodies(run)
            .into_iter()
            .find(|body| body["messages"][0].to_string().contains("Say SUB_H."));
        found.expect("the sub-agent's request")
    };
    let (off, unset) = (run(&off, &[]), run(&unset, &[]));
    let (off, unset) = (task(&off), task(&unset));
    assert_eq!(off["model"], unset["model"]);
    assert_eq!(off["output_config"], unset["output_config"]);
    assert_eq!(
        off["messages"].as_array().unwrap().len(),
        unset["messages"].as_array().unwrap().len()
    );
    assert_eq!(off["messages"][0], unset["messages"][0]);
}

/// AC1: a sub-agent launched in the background names its own Model as the launch's
/// resolvedModel in the stream (x-bg-c).
#[test]
fn a_background_launch_names_the_sub_agents_model() {
    let case = case("x-bg-c");
    let (_, expected) = expected_model(&case);
    let recorded = case["expect"]["resolvedModel"].as_array().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(comparator_id(&expected), recorded[0]);
    let run = run(&case, &[]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(sub_agent(&run)["model"], expected.as_str());
    let resolved: Vec<String> = (run.stdout().lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|record| {
            record["tool_use_result"]["resolvedModel"]
                .as_str()
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(resolved, [expected]);
}
