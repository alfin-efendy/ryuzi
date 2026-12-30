//! The effort a Workflow script's agents ask for, in print mode with the packaged binary against
//! the mock Provider (F12 R12, R66): the level that goes out in each request's body, and the one
//! its `agent-<id>.meta.json` tells (ADR 0097).
//!
//! The order is the one fixtures/background/workflow-model-print.json records and
//! `workflow_model.rs` replays: the call's effort, else its type's, else RYUZI_SUBAGENT_EFFORT,
//! else the level in force for the Model the agent runs on. The Session's own level counts for
//! the Session's Model alone (`eff-main`, probes 0 and 1).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::mock_session::{bodies, provider, workspace};
use super::DUMMY_KEY;
use crate::common::mock::{text_script, tool_use_script};
use crate::common::FreshDirs;

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

/// A Provider a run goes to: its launch options and its replies in its own wire format.
struct Route {
    argv: &'static [&'static str],
    tool_use: fn(&str) -> String,
    text: fn(&str) -> String,
}

const ANTHROPIC: Route = Route {
    argv: &["--model", "claude-opus-5-5"],
    tool_use: |input| tool_use_script("msg_wf97", "toolu_wf97", "Workflow", input),
    text: |text| text_script("msg_text97", text),
};

const OPENAI: Route = Route {
    argv: &["--model", "openai::gpt-mock"],
    tool_use: |input| {
        let function = json!({"name": "Workflow", "arguments": input});
        let calls = json!([{"index": 0, "id": "call_wf97", "function": function}]);
        chat(json!({ "tool_calls": calls }), "tool_calls")
    },
    text: |text| chat(json!({ "content": text }), "stop"),
};

/// One Chat Completions reply of `delta`, ended for `reason`.
fn chat(delta: Value, reason: &str) -> String {
    let choices = json!([{"index": 0, "delta": delta, "finish_reason": reason}]);
    let chunk = json!({"id": "chatcmpl-97", "model": "gpt-mock", "choices": choices});
    format!("data: {chunk}\n\ndata: [DONE]\n\n")
}

/// The level a request's body asks for. OpenAI's body says `none` where it asks for none.
fn asked_for(body: &Value) -> Option<String> {
    let level = (body["output_config"]["effort"].as_str()).or(body["reasoning_effort"].as_str());
    level.filter(|level| *level != "none").map(str::to_owned)
}

/// The agents' metadata files anywhere below `folder`, by the label of their call.
fn metadata(folder: &Path, found: &mut BTreeMap<String, Value>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            metadata(&path, found);
        } else if path.to_string_lossy().ends_with(".meta.json") {
            let meta: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            let label = meta["description"].as_str().unwrap().to_owned();
            found.insert(label, meta);
        }
    }
}

/// What the agents of a run did: for each call, the Model and the level each of its requests
/// asked for, and its metadata.
struct Ran {
    requests: Vec<Vec<(String, Option<String>)>>,
    metadata: Vec<Value>,
}

/// Runs a workflow on `route` whose script makes the agent() calls `calls`, one after another,
/// with the user's `settings`, the variables `env` and the options `argv`. The agents' first
/// requests get the queued `replies`, by their directives, and every later one a text.
fn run(
    route: &Route,
    settings: Value,
    env: &[(&str, &str)],
    argv: &[&str],
    replies: &[String],
    calls: &[&str],
) -> Ran {
    let dirs: FreshDirs = workspace(json!({"allow": ["Workflow"]}));
    fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let agents: String = (calls.iter().enumerate())
        .map(|(n, options)| {
            format!("await agent('CALL-{n:02}-END', {{ label: 'call {n}', ...{options} }});\n")
        })
        .collect();
    let script = format!(
        "export const meta = {{ name: 'efforts', description: 'Efforts' }};\n\
         await new Promise((done) => setTimeout(done, 1500));\n{agents}return 'done';\n"
    );
    let main = |reply: String| format!("@match {OFFERS_WORKFLOW}\n\n{reply}");
    let agent = |reply: &str| format!("@unless {OFFERS_WORKFLOW}\n{reply}");
    let mut queue = vec![
        main((route.tool_use)(&json!({ "script": script }).to_string())),
        main((route.text)("LAUNCHED")),
    ];
    queue.extend(replies.iter().map(|reply| agent(reply)));
    let answered = format!("\n{}", (route.text)("ok"));
    queue.extend(calls.iter().map(|_| agent(&answered)));
    queue.push(main((route.text)("NOTIFIED")));
    let mock = provider(&dirs, &[], &queue);
    let mut options = vec!["-p", "Run the workflow."];
    options.extend(route.argv);
    options.extend(argv);
    let mut command = dirs.command(&options);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("OPENAI_API_KEY", DUMMY_KEY)
        .env("OPENAI_BASE_URL", mock.openai_base_url())
        .env("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "0")
        .envs(env.iter().copied())
        .envs(dirs.git_guard());
    let output = command.output().expect("launch the packaged binary");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    let bodies = bodies(mock);
    let mut told = BTreeMap::new();
    metadata(dirs.dir("config"), &mut told);
    let requests = (0..calls.len()).map(|n| {
        let task = format!("CALL-{n:02}-END");
        let own = bodies.iter().filter(|body| {
            let text = body.to_string();
            !text.contains(OFFERS_WORKFLOW) && text.contains(&task)
        });
        own.map(|body| (body["model"].as_str().unwrap().to_owned(), asked_for(body)))
            .collect()
    });
    let told = (0..calls.len()).map(|n| told[&format!("call {n}")].clone());
    Ran {
        requests: requests.collect(),
        metadata: told.collect(),
    }
}

/// Runs the calls of `cases` on `route` and compares, for each, the Model and the level of its
/// one request, and that its metadata tells that same level.
fn compare(
    route: &Route,
    settings: Value,
    env: &[(&str, &str)],
    argv: &[&str],
    cases: &[(&str, &str, Option<&str>)],
) {
    let calls: Vec<&str> = cases.iter().map(|(options, ..)| *options).collect();
    let ran = run(route, settings, env, argv, &[], &calls);
    let mut wrong = Vec::new();
    for ((options, model, level), (sent, meta)) in
        (cases.iter()).zip(ran.requests.iter().zip(&ran.metadata))
    {
        let expected = ((*model).to_owned(), level.map(str::to_owned));
        if *sent != [expected.clone()] {
            wrong.push(format!("{options}: sent {sent:?}, not {expected:?}"));
        }
        if meta.get("effort") != level.map(|level| json!(level)).as_ref() {
            wrong.push(format!("{options}: its metadata is {meta}, not {level:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const OPUS: &str = "claude-opus-5-5";

/// An agent type with an effort of its own, as `--agents` takes it.
const TYPES: &str = r#"{"careful":{"description":"Careful","prompt":"Take care.","effort":"low"}}"#;

/// The call's effort, else its type's, else the level in force: the Session's `--effort` on the
/// Session's Model, the level the settings hold for another Model, or that Model's own default.
/// A level a Model lacks is replaced as the Model's own rule says; a Model without effort gets
/// none, and neither does a call that gives a number.
#[test]
fn an_agent_asks_for_the_level_its_call_its_type_or_its_model_gives() {
    compare(
        &ANTHROPIC,
        json!({"modelSettings": {"claude-sonnet-5-5": {"effortLevel": "low"}}}),
        &[],
        &["--effort", "high", "--agents", TYPES],
        &[
            ("{}", OPUS, Some("high")),
            ("{ effort: 'xhigh' }", OPUS, Some("xhigh")),
            ("{ effort: 'bogus' }", OPUS, Some("high")),
            ("{ effort: 3 }", OPUS, None),
            ("{ agentType: 'careful' }", OPUS, Some("low")),
            ("{ agentType: 'careful', effort: 'max' }", OPUS, Some("max")),
            (
                "{ model: 'claude-sonnet-5-5' }",
                "claude-sonnet-5-5",
                Some("low"),
            ),
            (
                "{ model: 'claude-haiku-5-5' }",
                "claude-haiku-5-5",
                Some("medium"),
            ),
            (
                "{ model: 'claude-opus-4-6', effort: 'xhigh' }",
                "claude-opus-4-6",
                Some("high"),
            ),
            (
                "{ model: 'claude-haiku-4-5', effort: 'high' }",
                "claude-haiku-4-5",
                None,
            ),
        ],
    );
}

/// RYUZI_SUBAGENT_EFFORT stands over the level in force and under a call's and a type's own.
#[test]
fn the_effort_variable_stands_under_the_calls_and_the_types_effort() {
    let types = TYPES.replace("\"low\"", "\"max\"");
    compare(
        &ANTHROPIC,
        json!({}),
        &[("RYUZI_SUBAGENT_EFFORT", "low")],
        &["--agents", &types],
        &[
            ("{}", OPUS, Some("low")),
            ("{ effort: 'medium' }", OPUS, Some("medium")),
            ("{ agentType: 'careful' }", OPUS, Some("max")),
            (
                "{ model: 'claude-haiku-5-5' }",
                "claude-haiku-5-5",
                Some("low"),
            ),
            ("{ model: 'claude-haiku-4-5' }", "claude-haiku-4-5", None),
        ],
    );
}

/// The same order holds on another Provider, whose Models take the levels the settings name.
#[test]
fn an_openai_agent_asks_for_the_level_its_call_its_type_or_its_model_gives() {
    let settings = json!({"modelSettings": {
        "openai::gpt-mock":
            {"effortLevels": ["low", "medium", "high"], "defaultEffort": "medium"},
        "openai::gpt-other": {"effortLevels": ["low", "high"], "effortLevel": "high"},
    }});
    compare(
        &OPENAI,
        settings.clone(),
        &[("RYUZI_SUBAGENT_EFFORT", "low")],
        &[],
        &[
            ("{}", "gpt-mock", Some("low")),
            ("{ effort: 'high' }", "gpt-mock", Some("high")),
        ],
    );
    compare(
        &OPENAI,
        settings,
        &[],
        &["--agents", TYPES],
        &[
            ("{}", "gpt-mock", Some("medium")),
            ("{ effort: 'high' }", "gpt-mock", Some("high")),
            ("{ effort: 'max' }", "gpt-mock", Some("medium")),
            ("{ effort: 3 }", "gpt-mock", None),
            ("{ agentType: 'careful' }", "gpt-mock", Some("low")),
            ("{ model: 'openai::gpt-other' }", "gpt-other", Some("high")),
            (
                "{ model: 'openai::gpt-other', effort: 'low' }",
                "gpt-other",
                Some("low"),
            ),
        ],
    );
}

/// A request sent again after an error, and an agent started again after a stall, ask for the
/// level of the first one, and the metadata tells it.
#[test]
fn an_agent_sent_or_started_again_keeps_its_level() {
    let probe = FreshDirs::new();
    let never = probe.harness().join("never");
    let never = never.to_string_lossy();
    let late = text_script("msg_late97", "late");
    let ran = run(
        &ANTHROPIC,
        json!({}),
        &[],
        &[],
        &[
            format!("@match CALL-00\n@status 500\n\n{late}"),
            format!("@match CALL-01\n@hold {never}\n\n{late}"),
        ],
        &["{ effort: 'low' }", "{ effort: 'low', stallMs: 2000 }"],
    );
    let low = (OPUS.to_owned(), Some("low".to_owned()));
    assert_eq!(
        ran.requests,
        [[low.clone(), low.clone()], [low.clone(), low]]
    );
    for meta in &ran.metadata {
        assert_eq!(meta["effort"], "low", "{meta}");
    }
}
