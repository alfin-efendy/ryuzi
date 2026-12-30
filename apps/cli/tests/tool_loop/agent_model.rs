//! A sub-agent's Model and effort in print mode, against
//! fixtures/background/subagent-model-print.json: the call's `model` and `effort`, the `--agents`
//! definition's, and the sub-agent variables, which the recording sets under the comparator's
//! `CLAUDE_CODE_SUBAGENT_` names and Ryuzi reads under its `RYUZI_SUBAGENT_` names (ADR 0004).
//! A Model family a source names goes out as its newest Model, where the recording's sub-agent
//! request names the comparator's (spec f12-background-and-delegated-work R12, ADR 0099). Which
//! source wins is the recording's.
use super::*;
use common::mock::text_script;
use serde_json::{json, Value};

/// What the sub-agent's first message carries in every case of the recording.
const TASK: &str = "Do CHILD_TASK_04.";

#[test]
fn subagent_defaults_from_layered_settings_reach_both_dispatch_paths() {
    const MAIN: &str = "Start both dispatches.";
    const DIRECT: &str = "DIRECT_SETTINGS_AGENT";
    const WORKFLOW: &str = "WORKFLOW_SETTINGS_AGENT";
    let model_key = if cfg!(windows) {
        "ryuzi_subagent_model"
    } else {
        "RYUZI_SUBAGENT_MODEL"
    };
    let setup = Setup {
        trusted: true,
        settings: vec![
            (
                "user",
                json!({"env": {"RYUZI_SUBAGENT_EFFORT": "low"}}).to_string(),
            ),
            (
                "project",
                json!({"env": {
                    (model_key): "sonnet",
                    "RYUZI_WORKFLOW_SUBAGENT_MODEL": "haiku",
                    "RYUZI_SUBAGENT_EFFORT": "high\0"
                }})
                .to_string(),
            ),
            (
                "local",
                json!({
                    "permissions": {"allow": "Bash(pwd)"},
                    "env": {"RYUZI_SUBAGENT_MODEL": "opus", "RYUZI_SUBAGENT_EFFORT": "high"}
                })
                .to_string(),
            ),
        ],
        env: vec![("RYUZI_SUBAGENT_EFFORT", "medium".to_owned())],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &["--yolo", "-p", MAIN, "--model", "claude-opus-5-5"],
        &setup,
        |_| {
            let direct = json!({
                "description": "Direct settings agent",
                "prompt": DIRECT,
                "run_in_background": false
            });
            let workflow = json!({
                "script": format!("export const meta = {{ name: 'settings-probe', description: 'Settings probe' }};
                    return await agent('{WORKFLOW}');")
            });
            vec![
                format!(
                    "@match {MAIN}\n\n{}",
                    tool_use_script("msg_direct", "toolu_direct", "Agent", &direct.to_string())
                ),
                format!(
                    "@match {MAIN}\n\n{}",
                    tool_use_script(
                        "msg_workflow",
                        "toolu_workflow",
                        "Workflow",
                        &workflow.to_string()
                    )
                ),
            ]
        },
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let requests = bodies(&run);
    let sent = [MAIN, DIRECT, WORKFLOW].map(|prompt| {
        let body = requests
            .iter()
            .find(|body| {
                let messages = body["messages"].to_string();
                messages.contains(prompt) && (prompt == MAIN || !messages.contains(MAIN))
            })
            .unwrap_or_else(|| panic!("missing request for {prompt}"));
        (
            body["model"].as_str().unwrap(),
            body["output_config"]["effort"].as_str().unwrap(),
        )
    });
    assert_eq!(
        sent,
        [
            ("claude-opus-5-5", "medium"),
            ("claude-sonnet-5-6", "low"),
            ("claude-haiku-5-5", "low"),
        ]
    );
}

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

/// The Model the recording's sub-agent request names, a family's as Ryuzi has it.
fn recorded_model(case: &Value) -> &str {
    common::family_model(recorded_sub_agent(case)["model"].as_str().unwrap())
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
        let expected = recorded_model(&case);
        let run = run(&case, &[]);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let sent = sub_agent(&run)["model"].as_str().unwrap().to_owned();
        if sent != expected {
            failures.push(format!("{name}: {sent}, {expected} recorded"));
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

/// `case` with the main conversation on `main` in place of the recorded Model.
fn on_main(case: &str, main: &str) -> Value {
    let mut case = self::case(case);
    let argv = case["argv"].as_array_mut().unwrap();
    let at = argv.iter().position(|arg| arg == "--model").unwrap();
    argv[at + 1] = main.into();
    case
}

/// Dogfood finding 2026-12-23 02:01: on claude-haiku-5-5, a background general-purpose call that
/// names `sonnet` sent the family's name to the Anthropic API as the Model's, which it refused
/// with 404. The sub-agent asks for the family's newest Model (ADR 0099).
#[test]
fn a_background_call_naming_a_family_sends_its_newest_model_id() {
    let mut case = on_main("x-bg-c", "claude-haiku-5-5");
    let input = &mut case["queue"][0]["queuedToolUse"]["input"];
    input["subagent_type"] = "general-purpose".into();
    assert_eq!(input["model"], "sonnet");
    assert_eq!(input["run_in_background"], true);
    let run = run(&case, &[]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(bodies(&run)[0]["model"], "claude-haiku-5-5");
    assert_eq!(sub_agent(&run)["model"], "claude-sonnet-5-6");
    assert_eq!(sub_agent(&run)["output_config"]["effort"], "medium");
    assert_eq!(sub_agent(&run)["max_tokens"], 128_000);
}

/// A call naming the family of the main conversation's Model runs on that Model, not on the
/// family's ID, as the comparator chooses it (chunk-apeq4vjx.js: `sHo` takes the parent's Model
/// when `awa` finds the family's word in its name).
#[test]
fn a_call_naming_the_main_models_family_keeps_the_main_model() {
    let case = on_main("m-c", "claude-sonnet-4-6");
    assert_eq!(
        case["queue"][0]["queuedToolUse"]["input"]["model"],
        "sonnet"
    );
    let run = run(&case, &[]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(sub_agent(&run)["model"], "claude-sonnet-4-6");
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

/// An OpenAI reply that calls Agent with `input` (the form of `common::web_search::openai_call`).
fn openai_agent_call(input: &Value) -> String {
    let call = serde_json::json!({"index": 0, "id": "toolu_agent", "type": "function",
        "function": {"name": "Agent", "arguments": input.to_string()}});
    let chunk = |delta: Value, reason: Value| {
        let event = serde_json::json!({"id": "chatcmpl-agent", "object": "chat.completion.chunk",
            "created": 1, "model": "gpt-mock",
            "choices": [{"index": 0, "delta": delta, "finish_reason": reason}]});
        format!("data: {event}\n\n")
    };
    chunk(
        serde_json::json!({"role": "assistant", "tool_calls": [call]}),
        Value::Null,
    ) + &chunk(serde_json::json!({}), serde_json::json!("tool_calls"))
        + "data: [DONE]\n\n"
}

/// A Session on OpenAI whose Model calls Agent with `model` in the call, a definition of
/// `--agents` with `definition`, and `variable` as RYUZI_SUBAGENT_MODEL.
fn on_openai(model: Option<&str>, definition: Option<&str>, variable: Option<&str>) -> ToolRun {
    let mut setup = Setup::default();
    setup
        .env
        .push(("OPENAI_API_KEY", "dummy-openai-key".into()));
    if let Some(variable) = variable {
        setup.env.push(("RYUZI_SUBAGENT_MODEL", variable.into()));
    }
    let agents = definition.map(|model| {
        serde_json::json!({"worker": {"description": "WORKER_DESC_04",
            "prompt": "WORKER_PROMPT_04", "model": model}})
        .to_string()
    });
    let mut argv = vec!["-p", "Do the work.", "--model", "openai::gpt-mock"];
    if let Some(agents) = &agents {
        argv.extend(["--agents", agents.as_str()]);
    }
    let kind = if agents.is_some() {
        "worker"
    } else {
        "general-purpose"
    };
    let mut input = serde_json::json!({"description": "Do it", "prompt": TASK,
        "subagent_type": kind, "run_in_background": false});
    if let Some(model) = model {
        input["model"] = model.into();
    }
    ToolRun::new(&argv, &setup, |_| vec![openai_agent_call(&input)])
}

/// The owner's smoke test of 2026-12-23: a Session on a Provider without Claude Models ran a
/// workflow whose agents asked for `opus`, and each was refused, since the family resolved as an
/// ID that only the Anthropic Provider takes. A family the Session's Provider lists no Model of
/// keeps the Session's Model, from each source that names one (ADR 0001, amendment of
/// 2026-12-24).
#[test]
fn a_family_the_sessions_provider_lacks_keeps_the_sessions_model() {
    for (name, run) in [
        ("the call", on_openai(Some("opus"), None, None)),
        ("the definition", on_openai(None, Some("fable"), None)),
        ("the variable", on_openai(None, None, Some("sonnet"))),
    ] {
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let bodies = bodies(&run);
        assert_eq!(bodies.len(), 3, "{name}: no sub-agent request");
        for body in &bodies {
            assert_eq!(body["model"], "gpt-mock", "{name}");
        }
        assert!(bodies[1]["messages"].to_string().contains(TASK), "{name}");
        let result = bodies[2]["messages"].as_array().unwrap().last().unwrap();
        assert_eq!(result["role"], "tool", "{name}");
        let text = result["content"].to_string();
        assert!(!text.contains("needs your confirmation"), "{name}: {text}");
    }
}

/// A Model of another Provider named by its qualified ID (the call takes only a family, so the
/// sub-agent variable names it) still needs the consent no print run can
/// give, from a Session on OpenAI as from one on Anthropic.
#[test]
fn a_qualified_model_of_another_provider_still_needs_consent() {
    let run = on_openai(None, None, Some("anthropic::claude-opus-5-5"));
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let bodies = bodies(&run);
    assert_eq!(bodies.len(), 2, "a sub-agent request went out");
    let result = bodies[1]["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(result["role"], "tool");
    let text = result["content"].to_string();
    assert!(
        text.contains(
            "Sending this conversation to Anthropic (anthropic::claude-opus-5-5) needs your \
             confirmation, which a non-interactive run cannot give. Nothing was sent."
        ),
        "{text}"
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
        assert_eq!(sub_agent(&run)["model"], recorded_model(&case), "{name}");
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
    let expected = recorded_model(&case);
    let recorded = case["expect"]["resolvedModel"].as_array().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded_sub_agent(&case)["model"], recorded[0]);
    let run = run(&case, &[]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(sub_agent(&run)["model"], expected);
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

/// The metadata of the sub-agents a run kept, and how many conversations stand beside them.
fn kept(run: &ToolRun) -> (Vec<Value>, usize) {
    let (mut metadata, mut conversations) = (Vec::new(), 0);
    let mut folders = vec![run.dirs.dir("config").join("projects")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.starts_with("agent-") && name.ends_with(".meta.json") {
                metadata.push(serde_json::from_slice(&fs::read(path).unwrap()).unwrap());
            } else if name.starts_with("agent-") {
                conversations += 1;
            }
        }
    }
    (metadata, conversations)
}

/// Print mode keeps each sub-agent beside the Session's transcript as the shell does: the Model
/// as its call named it, or marked the one it ran on, and the effort its requests carried
/// (subagent-scope-print.json and subagent-error-print.json, entriesAfterExit.metadata; the ID
/// beside a family and the effort of one that asked for none are Ryuzi's own, ADR 0096). Without a persistent Session
/// nothing is kept.
#[test]
fn print_mode_keeps_what_a_sub_agent_ran_on() {
    let named = json!({"model": "haiku", "effort": "low", "run_in_background": false});
    let runs = [
        (
            named,
            json!({"requestShape": "foreground", "model": "haiku",
                   "resolvedModel": "claude-haiku-5-5", "effort": "low"}),
        ),
        (
            json!({"run_in_background": false}),
            json!({"requestShape": "foreground", "model": "claude-opus-5-5",
                   "modelNotNamed": true, "effort": "medium"}),
        ),
        (
            json!({}),
            json!({"requestShape": "background", "model": "claude-opus-5-5",
                   "modelNotNamed": true, "launchedWithDefaults": true, "effort": "medium"}),
        ),
    ];
    for (members, told) in runs {
        for persist in [true, false] {
            let mut input = json!({"description": "Do it", "prompt": TASK});
            for (member, value) in members.as_object().unwrap() {
                input[member] = value.clone();
            }
            let mut argv = vec!["-p", "Do the work.", "--model", "claude-opus-5-5"];
            argv.extend((!persist).then_some("--no-session-persistence"));
            let run = ToolRun::new(&argv, &Setup::default(), |_| {
                vec![tool_use_script(
                    "msg_a",
                    "toolu_a",
                    "Agent",
                    &input.to_string(),
                )]
            });
            assert_eq!(run.output.status.code(), Some(0), "{}", run.stderr());
            let sent = sub_agent(&run);
            assert_eq!(sent["output_config"]["effort"], told["effort"]);
            let (metadata, conversations) = kept(&run);
            if !persist {
                assert_eq!((metadata.len(), conversations), (0, 0));
                continue;
            }
            let mut want = json!({"agentType": "general-purpose", "isBuiltIn": true,
                "description": "Do it", "toolUseId": "toolu_a", "spawnDepth": 1,
                "requestNonInteractive": true, "pickedEffortModel": "claude-opus-5-5",
                "finished": true});
            for (member, value) in told.as_object().unwrap() {
                want[member] = value.clone();
            }
            assert_eq!((metadata, conversations), (vec![want], 1));
        }
    }
}

/// A family the Session's Provider lists no Model of runs on the Session's Model, and the
/// metadata names that Model, marked as one the call did not name (ADR 0099).
#[test]
fn the_metadata_names_the_model_that_ran_for_a_family_the_provider_lacks() {
    let run = on_openai(Some("opus"), None, None);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let sent = &bodies(&run)[1];
    let (metadata, _) = kept(&run);
    assert_eq!(sent["model"], "gpt-mock");
    assert_eq!(metadata[0]["model"], sent["model"], "{}", metadata[0]);
    assert_eq!(metadata[0]["modelNotNamed"], true, "{}", metadata[0]);
}
