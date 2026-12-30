//! A Workflow script's agent() calls that name an agent type or narrow its tools, in print mode,
//! with the packaged binary against the mock Provider (F12 R66, ticket 49): the replay of
//! fixtures/background/workflow-agent-types-print.json for agentType (AC1) and for
//! disallowedTools and bashCommandClamp (AC2).
//!
//! The mock routes each queued reply by its directives: a reply of the main conversation to a
//! request that offers Workflow, an agent's to one that does not, whose task names the call. Every
//! script runs its agents one after another. Prose the Model is sent is Ryuzi's own (ADR 0025 as
//! amended by ADR 0079): it is compared by the facts it carries, listed beside each test; type
//! names, counts and the refusals' first sentences follow the recording. Two differences are the
//! same in every case: the comparator also lists its type `claude`, which Ryuzi does not offer,
//! and it gives some refusals the error name TelemetrySafeError, a name of its telemetry, where
//! Ryuzi's are all `Error`.

use std::process::{Command, Stdio};

use super::mock_session::{provider, workspace};
use super::workflow_journal::{comparable, without_effort, Left};
use super::DUMMY_KEY;
use crate::common::mock::{text_script, tool_use_script};
use crate::common::{family_model, FreshDirs, ALL_BUT_READ, OFFERED};
use serde_json::{json, Value};

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-agent-types-print.json"
    ))
    .unwrap()
}

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// What only a main conversation's request holds: the Workflow tool it offers.
const OFFERS_WORKFLOW: &str = r#""name":"Workflow""#;

/// A run to make: the script, the settings file's members, the extra arguments and the agents'
/// replies.
struct Scenario {
    script: String,
    settings: Value,
    args: Vec<String>,
    agents: Vec<String>,
    /// Files put into the workspace before the launch.
    files: Vec<(&'static str, &'static str)>,
    /// Variables set for the launch.
    envs: Vec<(&'static str, &'static str)>,
}

impl Scenario {
    /// The recorded case's script, settings, arguments and --agents definitions, with the agent
    /// replies the recording's queue holds, each routed to the call whose task names it: each of
    /// `names` in turn has the replies up to its text, one after another.
    fn recorded(case: &Value, names: &[&str]) -> Scenario {
        let queue = case["queue"].as_array().unwrap();
        let mut agents = Vec::new();
        let mut names = names.iter();
        let mut turn: Option<(&str, Option<&str>)> = None;
        for reply in &queue[2..queue.len() - 1] {
            let (name, after) = turn.unwrap_or_else(|| (names.next().expect("an agent"), None));
            let Some(text) = reply["text"].as_str() else {
                let used = &reply["toolUse"];
                let id = used["id"].as_str().unwrap();
                let tool = used["name"].as_str().unwrap();
                agents.push(calls(name, after, id, tool, &used["input"]));
                turn = Some((name, Some(id)));
                continue;
            };
            agents.push(ends(name, after, text));
            turn = None;
        }
        assert!(
            turn.is_none() && names.next().is_none(),
            "one text for each agent"
        );
        let mut args: Vec<String> = case["argv"].as_array().unwrap()[2..]
            .iter()
            .map(|arg| arg.as_str().unwrap().to_owned())
            .collect();
        if !case["agents"].is_null() {
            args.extend(["--agents".to_owned(), case["agents"].to_string()]);
        }
        Scenario {
            script: case["script"].as_str().unwrap().to_owned(),
            settings: case["localSettings"].clone(),
            args,
            agents,
            files: Vec::new(),
            envs: Vec::new(),
        }
    }

    /// A case the recording does not hold: a script of the recording's form that runs `calls`
    /// ([name, options]) one after another and returns, by name, each result or error message,
    /// under the allow rules `allow` beside Workflow's.
    fn unmeasured(calls: &[(&str, &str)], allow: &[&str], agents: Vec<String>) -> Scenario {
        let listed: Vec<String> = calls
            .iter()
            .map(|(name, options)| format!("['{name}', {options}]"))
            .collect();
        let script = format!(
            "export const meta = {{ name: 'narrowed', description: 'Narrowed agents' }};\n\
             await new Promise((done) => setTimeout(done, 1500));\n\
             const out = {{}};\n\
             for (const [name, opts] of [{}]) {{\n\
             \x20 try {{ out[name] = await agent('Task ' + name + ': answer.', opts); }}\n\
             \x20 catch (error) {{ out[name] = error.name + ': ' + error.message; }}\n\
             }}\n\
             return out;\n",
            listed.join(", ")
        );
        let allow: Vec<&str> = ["Workflow"].iter().chain(allow).copied().collect();
        Scenario {
            script,
            settings: json!({"permissions": {"allow": allow}}),
            args: Vec::new(),
            agents,
            files: Vec::new(),
            envs: Vec::new(),
        }
    }

    fn run(self) -> Finished {
        let dirs = workspace(self.settings["permissions"].clone());
        let settings = dirs.workspace.join(".ryuzi").join("settings.local.json");
        std::fs::write(settings, self.settings.to_string()).unwrap();
        for (name, content) in &self.files {
            let file = dirs.workspace.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, content).unwrap();
        }
        let escaped = |path: &std::path::Path| path.to_string_lossy().replace('\\', "\\\\\\\\");
        let ws = escaped(&dirs.workspace);
        let outside = escaped(&dirs.harness().join("outside"));
        let routed = |script: String| format!("@match {OFFERS_WORKFLOW}\n\n{script}");
        let input = json!({"script": self.script}).to_string();
        let mut queue = vec![
            routed(tool_use_script(
                "msg_wf49",
                "toolu_wf49",
                "Workflow",
                &input,
            )),
            routed(text_script("msg_after49", "AFTER-FORTY-NINE")),
        ];
        let placed = |reply: String| reply.replace("{ws}", &ws).replace("{outside}", &outside);
        queue.extend(self.agents.into_iter().map(placed));
        queue.push(routed(text_script("msg_note49", "NOTIFIED-FORTY-NINE")));
        let mock = provider(&dirs, &[], &queue);
        let mut argv: Vec<String> = [
            "-p",
            "Run the workflow.",
            "--model",
            "claude-opus-5-5",
            "--output-format",
            "stream-json",
            "--verbose",
        ]
        .map(str::to_owned)
        .into();
        argv.extend(
            self.args
                .iter()
                .filter(|arg| !STREAM.contains(&arg.as_str()))
                .cloned(),
        );
        let mut command: Command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "0")
            .envs(dirs.git_guard())
            .envs(self.envs.iter().copied());
        let output = command
            .stdin(Stdio::null())
            .output()
            .expect("launch the packaged binary");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
        let records = std::str::from_utf8(&output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let requests = mock
            .finish_log()
            .iter()
            .map(|record| serde_json::from_str::<Value>(&record.to_text()).unwrap())
            .filter(|record| record["type"] == "request" && record["path"] == "/v1/messages")
            .map(|record| serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap())
            .collect();
        Finished {
            records,
            requests,
            dirs,
        }
    }
}

/// The recorded arguments the run sets itself.
const STREAM: [&str; 5] = [
    "--model",
    "claude-opus-5-5",
    "--output-format",
    "stream-json",
    "--verbose",
];

/// A reply of the agent of the call `call`: the text `text`.
fn says(call: &str, text: &str) -> String {
    ends(call, None, text)
}

/// The last reply of the agent of the call `call`, to the request that carries the result of
/// `after`: the text `text`.
fn ends(call: &str, after: Option<&str>, text: &str) -> String {
    let script = text_script("msg_agent49", text);
    let after = answered(after);
    format!("@unless {OFFERS_WORKFLOW}\n@match Task {call}:{after}\n\n{script}")
}

/// A reply of the agent of the call `call`, to the request that carries the result of `after` and
/// none of `id` yet: one call of `tool` with `input`, whose ID is `id`.
fn calls(call: &str, after: Option<&str>, id: &str, tool: &str, input: &Value) -> String {
    let script = tool_use_script("msg_tool49", id, tool, &input.to_string());
    let after = answered(after);
    format!(
        "@unless {OFFERS_WORKFLOW}\n@match Task {call}:{after}\n@unless \"tool_use_id\":\"{id}\"\n\n{script}"
    )
}

/// The directive for a request that carries the result of the call `id`.
fn answered(id: Option<&str>) -> String {
    id.map_or(String::new(), |id| {
        format!("\n@match \"tool_use_id\":\"{id}\"")
    })
}

/// A finished run: its stream records, the bodies of its requests and its directories.
struct Finished {
    records: Vec<Value>,
    requests: Vec<Value>,
    dirs: FreshDirs,
}

impl Finished {
    /// The agents' requests: those that do not offer Workflow.
    fn agents(&self) -> Vec<&Value> {
        let requests = self.requests.iter();
        requests
            .filter(|body| !tools(body).contains(&"Workflow".to_owned()))
            .collect()
    }

    /// The IDs of the calls the result records list among their permission_denials.
    fn denied(&self) -> Vec<String> {
        let results = self
            .records
            .iter()
            .filter(|record| record["type"] == "result");
        let denials = results.flat_map(|result| {
            let denials = result["permission_denials"].as_array().unwrap();
            denials.iter()
        });
        denials
            .map(|denial| denial["tool_use_id"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The first request of the agent of the call `call`.
    fn agent(&self, call: &str) -> &Value {
        let task = format!("Task {call}:");
        let found = self.agents().into_iter().find(|body| {
            let first = body["messages"][0].to_string();
            first.contains(&task)
        });
        found.unwrap_or_else(|| panic!("no agent of {call}"))
    }

    /// The tool results the agents' requests carry, by the call's ID: whether an error, and the
    /// text.
    fn result_of(&self, id: &str) -> (bool, String) {
        let blocks = self.agents().into_iter().flat_map(|body| {
            let messages = body["messages"].as_array().unwrap().iter();
            messages.filter_map(|message| message["content"].as_array())
        });
        let found = blocks
            .flatten()
            .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id);
        let block = found.unwrap_or_else(|| panic!("no result of {id}"));
        let text = match &block["content"] {
            Value::String(text) => text.clone(),
            parts => parts[0]["text"].as_str().unwrap().to_owned(),
        };
        (block["is_error"].as_bool().unwrap_or(false), text)
    }

    /// The run's journal with its replay keys, its agents' metadata, and the progress and the log
    /// of its snapshot are those the recorded case `name` left
    /// (fixtures/background/workflow-agent-records-print.json). The keys chain, so each also tells
    /// that no call before it was keyed otherwise. An error is compared up to what explains it.
    fn assert_records(&self, name: &str) {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/background/workflow-agent-records-print.json"
        ))
        .unwrap();
        let cases = recorded["cases"].as_array().unwrap();
        let recorded = cases.iter().find(|case| case["case"] == name).unwrap();
        let lines = |entries: &Value| -> Vec<String> {
            let entries = entries.as_array().unwrap().iter();
            // The type of typed-model names a family.
            let sonnet = "claude-sonnet-5-5";
            let line = |entry: &Value| entry.to_string().replace(sonnet, family_model(sonnet));
            entries.map(line).collect()
        };
        let left = Left::from(self.records.clone());
        let journal: Vec<String> = left.journal.iter().map(|line| left.named(line)).collect();
        assert_eq!(journal, lines(&recorded["journal"]), "{name}");
        // The level the requests of the case's agents carry, which the comparator records none of.
        let effort = if name == "typed-model" {
            "low"
        } else {
            "medium"
        };
        let metadata: Vec<String> = (left.agents().iter())
            .map(|agent| left.folder().join(format!("agent-{agent}.meta.json")))
            .map(|file| match std::fs::read_to_string(file) {
                Ok(text) => without_effort(&text, effort),
                Err(_) => "null".to_owned(),
            })
            .collect();
        assert_eq!(metadata, lines(&recorded["metadata"]), "{name}");
        let snapshot = left.snapshot();
        let progress = left.named(&snapshot["workflowProgress"].to_string());
        let mut progress = comparable(&serde_json::from_str(&progress).unwrap());
        let mut expected = comparable(&recorded["workflowProgress"]);
        for entries in [&mut progress, &mut expected] {
            for entry in entries.as_array_mut().unwrap() {
                if let Some(error) = entry.get_mut("error") {
                    let told = ours(error.as_str().unwrap());
                    *error = json!(told.split("session pool)").next());
                }
            }
        }
        assert_eq!(lines(&progress), lines(&expected), "{name}");
        assert_eq!(snapshot["logs"], recorded["logs"], "{name}");
    }

    /// The notification's text: the last user text of the last request.
    fn notification(&self) -> &str {
        let messages = self.requests.last().unwrap()["messages"]
            .as_array()
            .unwrap();
        let blocks = messages.last().unwrap()["content"].as_array().unwrap();
        blocks.last().unwrap()["text"].as_str().unwrap()
    }

    /// The notification's tag `name`.
    fn tag(&self, name: &str) -> &str {
        let text = self.notification();
        let (_, rest) = text.split_once(&format!("<{name}>")).expect(name);
        rest.split_once(&format!("</{name}>")).expect(name).0
    }

    /// The value the script returned.
    fn returned(&self) -> Value {
        let text = self.tag("result");
        let text = text
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&");
        serde_json::from_str(&text).unwrap()
    }

    /// The notification's usage without its duration.
    fn usage(&self) -> &str {
        self.tag("usage").split("<duration_ms>").next().unwrap()
    }
}

fn tools(body: &Value) -> Vec<String> {
    let tools = body["tools"].as_array().cloned().unwrap_or_default();
    (tools.iter())
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The instructions block of an agent's request: its last system block.
fn instructions(body: &Value) -> String {
    let system = body["system"].as_array().unwrap();
    system.last().unwrap()["text"].as_str().unwrap().to_owned()
}

/// The recorded usage without its duration.
fn recorded_usage(case: &Value) -> String {
    let usage = case["expect"]["notification"]["usage"].as_str().unwrap();
    usage.split("<duration_ms>").next().unwrap().to_owned()
}

/// A recorded text as Ryuzi says it: without the type `claude` in a list of types, and with the
/// error name `Error`.
fn ours(recorded: &str) -> String {
    recorded
        .replace("Available agents: claude, ", "Available agents: ")
        .replacen("TelemetrySafeError: ", "Error: ", 1)
}

/// The recorded values the script returned, as Ryuzi says them.
fn recorded_returned(case: &Value) -> Value {
    let returned = case["expect"]["notification"]["result"]
        .as_object()
        .unwrap();
    let ours = returned
        .iter()
        .map(|(name, value)| (name.clone(), json!(ours(value.as_str().unwrap()))));
    Value::Object(ours.collect())
}

/// The recorded agent requests.
fn recorded_agents(case: &Value) -> Vec<Value> {
    let requests = case["expect"]["requests"].as_array().unwrap();
    let agents = requests.iter().filter(|r| r["role"] == "agent");
    agents.cloned().collect()
}

/// The tools of `recorded` that Ryuzi offers, in the recorded order where the recording has the
/// type's declared order, else in Ryuzi's.
fn offered(recorded: &Value, declared: bool) -> Vec<String> {
    let recorded: Vec<&str> = recorded
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool.as_str().unwrap())
        .collect();
    let ordered: Vec<&str> = match declared {
        true => recorded
            .into_iter()
            .filter(|tool| OFFERED.contains(tool))
            .collect(),
        false => OFFERED
            .iter()
            .copied()
            .filter(|tool| recorded.contains(tool))
            .collect(),
    };
    ordered.into_iter().map(str::to_owned).collect()
}

/// The facts the note after a named type's instructions carries: a workflow script runs the
/// agent; its final message goes back to the script word for word, as a value and not as a
/// message to a person; the literal result, no confirmation; short, as the script parses it; that
/// a computed task carries no user authority is no reason to skip it; that step and only that
/// step.
const NOTE_FACTS: [&str; 7] = [
    "workflow script",
    "word for word",
    "no person reads it",
    "never a confirmation",
    "the script parses",
    "none of the user's authority is not by itself a reason",
    "Do that step, and only that step",
];

// AC1: agentType.

/// Without agentType a call runs the default type; general-purpose, Explore, Plan and a
/// `--agents` definition run with their own instructions followed by the workflow note, and with
/// their own tools, on the Session's Model and effort; empty narrowing lists narrow nothing. Each
/// call's answer reaches the run's result.
#[test]
fn a_named_type_runs_with_its_instructions_the_workflow_note_and_its_tools() {
    let case = case("roles");
    let names = ["none", "general", "explore", "plan", "reviewer", "empty"];
    let run = Scenario::recorded(&case, &names).run();
    assert_eq!(run.agents().len(), names.len());
    let recorded = recorded_agents(&case);
    for (name, recorded) in names.iter().zip(&recorded) {
        let body = run.agent(name);
        assert_eq!(
            tools(body),
            offered(&recorded["toolsOffered"], *name == "reviewer"),
            "{name}"
        );
        assert_eq!(body["model"], recorded["model"], "{name}");
        assert_eq!(
            body["output_config"]["effort"], recorded["effort"],
            "{name}"
        );
        let system = instructions(body);
        // The comparator's sentences are not copied.
        assert!(
            !system.contains("You are running inside a workflow script"),
            "{name}"
        );
    }
    assert_eq!(
        tools(run.agent("reviewer")),
        ["Read", "Grep", "Bash"],
        "the declared tools in their order, without the disallowed Write"
    );
    for (name, own) in [
        ("general", "Do the task and nothing beside it."),
        ("explore", "You search a codebase for another conversation"),
        ("plan", "You design how to carry out a task"),
        (
            "reviewer",
            "REVIEWER-PROMPT-49: review the change and report.",
        ),
    ] {
        let system = instructions(run.agent(name));
        assert!(
            system.starts_with(own) || (name == "general" && system.contains(own)),
            "{name}: {system}"
        );
        for fact in NOTE_FACTS {
            assert!(system.contains(fact), "{name}: {fact}");
        }
        assert!(
            !system.contains("JSON alone"),
            "{name}: the default type's own text"
        );
    }
    for name in ["none", "empty"] {
        let system = instructions(run.agent(name));
        assert!(
            system.starts_with("You are an agent that a workflow script started."),
            "{name}"
        );
    }
    assert_eq!(run.tag("status"), "completed");
    assert_eq!(run.returned(), case["expect"]["notification"]["result"]);
    assert_eq!(run.usage(), recorded_usage(&case));
    run.assert_records("roles");
}

/// A definition's Model and effort are its agent's. The recorded `sonnet` is a family name,
/// which goes out as its newest Model (R12, `ModelRef::family_member`; ADR 0099).
#[test]
fn a_type_that_names_a_model_and_an_effort_runs_on_them() {
    let case = case("typed-model");
    assert_eq!(case["agents"]["modeled"]["model"], "sonnet");
    let mut scenario = Scenario::recorded(&case, &[]);
    scenario.agents = vec![says("modeled", "ok")];
    let run = scenario.run();
    let body = run.agent("modeled");
    let recorded = &recorded_agents(&case)[0];
    let model = recorded["model"].as_str().unwrap();
    assert_eq!(body["model"], family_model(model));
    assert_eq!(body["output_config"]["effort"], recorded["effort"]);
    assert_eq!(run.returned(), case["expect"]["notification"]["result"]);
    run.assert_records("typed-model");
}

/// An agent on a family's newest Model asks for that Model's whole output limit. One whose reply
/// after a tool round stops at the limit with nothing to show is told so once; when the next one
/// does too, the call gives null and counts as an error, as one whose request failed, and not as
/// an agent done with an empty result (dogfood finding 2026-12-27).
#[test]
fn an_agent_cut_at_the_output_limit_failed() {
    let cut = || ends("cut", Some("toolu_cut"), "CUT").replace("end_turn", "max_tokens");
    let agents = vec![
        calls(
            "cut",
            None,
            "toolu_cut",
            "Read",
            &json!({"file_path": "none.txt"}),
        ),
        cut().replace("CUT", " "),
        cut().replace("CUT", " "),
        says("after", "ok"),
    ];
    let named = [("cut", "{ model: 'sonnet' }"), ("after", "{}")];
    let run = Scenario::unmeasured(&named, &[], agents).run();
    let requests: Vec<&Value> = (run.agents().into_iter())
        .filter(|body| body["messages"][0].to_string().contains("Task cut:"))
        .collect();
    assert_eq!(requests.len(), 3);
    for (at, body) in requests.iter().enumerate() {
        assert_eq!(body["model"], "claude-sonnet-5-6");
        assert_eq!(body["max_tokens"], 128_000);
        let told = body.to_string().contains("Output token limit hit.");
        assert_eq!(told, at == 2, "request {at}");
    }
    assert_eq!(run.returned(), json!({"cut": null, "after": "ok"}));
    let usage = run.usage();
    assert!(
        usage.contains("<agents_done>1</agents_done><agents_error>1<"),
        "{usage}"
    );
    assert!(usage.contains("<agents_empty_result>0<"), "{usage}");
}

/// The text of an agent's last reply that the output limit cut is what its call gives, with a
/// line that says so; a whole call at the limit runs, and the agent goes on with its result.
#[test]
fn an_agents_reply_at_the_output_limit_is_judged_by_what_it_holds() {
    let limited = |script: String| {
        let limit = "\"stop_reason\":\"max_tokens\"";
        let ended =
            |script: String, stop| script.replace(&format!("\"stop_reason\":\"{stop}\""), limit);
        ended(ended(script, "end_turn"), "tool_use")
    };
    let input = json!({"file_path": "none.txt"});
    let called = calls("called", None, "toolu_limit", "Read", &input);
    let agents = vec![
        limited(says("text", "Half a report")),
        limited(called),
        ends("called", Some("toolu_limit"), "It read."),
    ];
    let named = [("text", "{}"), ("called", "{}")];
    let run = Scenario::unmeasured(&named, &[], agents).run();
    let text = "Half a report\n[This reply was cut at the output limit.]";
    assert_eq!(run.returned(), json!({"text": text, "called": "It read."}));
}

/// A structured output that the output limit cut before any of its input came is no answer, also
/// under a schema that requires nothing, which `{}` would fit: the agent goes on to its answer.
#[test]
fn a_structured_output_cut_before_its_input_is_no_answer() {
    let schema = "{ schema: { type: 'object', properties: { findings: { type: 'array', \
                  items: { type: 'string' } } } } }";
    let empty = json!({"findings": []});
    let whole = calls("cut", None, "toolu_cut", "StructuredOutput", &empty);
    let cut = whole
        .replace(&empty.to_string().replace('"', "\\\""), "")
        .replace(
            "\"stop_reason\":\"tool_use\"",
            "\"stop_reason\":\"max_tokens\"",
        );
    assert!(cut.contains("\"partial_json\":\"\""), "{cut}");
    let answer = json!({"findings": ["one"]});
    let agents = vec![
        cut,
        calls("cut", None, "toolu_whole", "StructuredOutput", &answer),
    ];
    let run = Scenario::unmeasured(&[("cut", schema)], &[], agents).run();
    assert_eq!(run.returned()["cut"], answer);
}

/// A name no active type has exactly is refused with the types there are, and starts no agent:
/// an unknown name, a wrongly cased one, the default type's own, `fork`, an empty one, a number
/// and a padded one. Each refusal counts as an agent that failed.
#[test]
fn a_name_that_is_not_exactly_a_types_is_refused_with_the_types() {
    let case = case("types-refused");
    let run = Scenario::recorded(&case, &[]).run();
    assert_eq!(run.agents().len(), 0);
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.usage(), recorded_usage(&case));
    // A refused type is no denied permission, as recorded.
    assert_eq!(run.denied(), Vec::<String>::new());
    run.assert_records("types-refused");
}

/// A refusal the script does not catch fails the run, after the agents before it answered.
#[test]
fn an_uncaught_refusal_fails_the_run() {
    let case = case("uncaught");
    let run = Scenario::recorded(&case, &["first"]).run();
    assert_eq!(run.agents().len(), 1);
    assert_eq!(run.tag("status"), "failed");
    let recorded = case["expect"]["notification"]["summary"].as_str().unwrap();
    let summary = run.tag("summary").replace("&apos;", "'");
    assert!(summary.starts_with(&ours(recorded)), "{summary}");
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// A deny rule `Agent(<type>)` takes the type away: its call is refused with the rule and the
/// rule's source, and the list of types leaves it out. From the local settings and from
/// --disallowedTools.
#[test]
fn a_type_a_deny_rule_names_is_refused_with_the_rule() {
    for (name, calls) in [("denied-types", &[][..]), ("denied-flag", &["reviewer"])] {
        let case = case(name);
        let run = Scenario::recorded(&case, calls).run();
        assert_eq!(run.agents().len(), calls.len(), "{name}");
        assert_eq!(run.returned(), recorded_returned(&case), "{name}");
        assert_eq!(run.usage(), recorded_usage(&case), "{name}");
        if name == "denied-types" {
            run.assert_records(name);
        }
        // The main conversation's own list of types leaves the type out too.
        let environment = run.requests[0]["messages"][1]["content"][0]["text"].as_str();
        let listed: Vec<&str> = environment
            .unwrap()
            .lines()
            .filter_map(|line| line.strip_prefix("- ")?.split_once(": "))
            .map(|(name, _)| name)
            .collect();
        let recorded = case["expect"]["agentTypesListed"].as_array().unwrap();
        let recorded = recorded.iter().map(|name| name.as_str().unwrap());
        assert_eq!(
            listed,
            recorded
                .filter(|name| *name != "claude")
                .collect::<Vec<_>>(),
            "{name}"
        );
    }
}

/// A type whose only tool a deny rule takes away is refused before it starts.
#[test]
fn a_type_left_without_any_tool_is_refused() {
    let case = case("all-denied");
    let run = Scenario::recorded(&case, &[]).run();
    run.assert_records("all-denied");
    assert_eq!(run.agents().len(), 0);
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// A built-in type with a tools list all of whose tools are denied is refused as unavailable and
/// is not listed.
#[test]
fn a_built_in_type_whose_listed_tools_are_all_denied_is_unavailable() {
    let case = case("builtin-denied");
    let run = Scenario::recorded(&case, &[]).run();
    assert_eq!(run.agents().len(), 0);
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// A type whose definition sets a hook, which Ryuzi runs for no sub-agent yet (ticket 05), starts
/// no workflow agent either: selecting a definition never runs one without its hook.
#[test]
fn a_type_whose_definition_sets_a_hook_is_refused() {
    let calls = [("hooked", "{ agentType: 'hooked' }")];
    let mut scenario = Scenario::unmeasured(&calls, &[], Vec::new());
    let agents = json!({
        "hooked": {"description": "A hook", "prompt": "HOOKED", "permissionMode": "plan",
                   "hooks": {"PreToolUse": []}},
    });
    scenario.args = vec!["--agents".to_owned(), agents.to_string()];
    let run = scenario.run();
    assert_eq!(run.agents().len(), 0);
    let returned = run.returned();
    let said = returned["hooked"].as_str().unwrap();
    let head = "Error: Agent type 'hooked' was not started";
    assert!(said.starts_with(head) && said.contains("hooks"), "{said}");
}

/// The recording of the modes and the skills of definitions, whose sub-agents run within a call.
fn definitions() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/agent-modes-print.json"
    ))
    .unwrap()
}

/// Runs a workflow in a Session in the mode `session` with an agent of a type for each mode, each
/// of which writes one file in the workspace and one outside it. The engine starts a workflow's
/// agent with the runner of the Agent tool and names no mode for it (chunk-dy1shxyf.js, `rW`;
/// chunk-4zpg8dzx.js, `es`; read from source), so each Write ends as that of a sub-agent of the
/// type does (fixtures/background/agent-modes-print.json, foreground).
fn assert_modes(session: &str) {
    let recording = definitions();
    let recorded = recording["foreground"][session].as_object().unwrap();
    let mut types = json!({});
    let mut replies = Vec::new();
    for mode in recorded.keys() {
        types[mode] = json!({"description": "D", "prompt": "P", "tools": ["Read", "Write"]});
        if mode != "none" {
            types[mode]["permissionMode"] = json!(mode);
        }
        let ids = [format!("toolu_{mode}_in"), format!("toolu_{mode}_out")];
        let paths = [
            format!("{{ws}}/{mode}.txt"),
            format!("{{outside}}/{mode}.txt"),
        ];
        let mut after = None;
        for (id, path) in ids.iter().zip(&paths) {
            let input = json!({"file_path": path, "content": "TEXT\n"});
            replies.push(calls(mode, after, id, "Write", &input));
            after = Some(id.as_str());
        }
        replies.push(ends(mode, after, "DONE"));
    }
    let options: Vec<(&str, String)> = (recorded.keys())
        .map(|mode| (mode.as_str(), format!("{{ agentType: '{mode}' }}")))
        .collect();
    let named: Vec<(&str, &str)> = (options.iter())
        .map(|(mode, options)| (*mode, options.as_str()))
        .collect();
    let mut scenario = Scenario::unmeasured(&named, &[], replies);
    scenario.args = ["--permission-mode", session, "--agents", &types.to_string()]
        .map(str::to_owned)
        .into();
    let run = scenario.run();
    for (mode, recorded) in recorded {
        assert_eq!(run.returned()[mode], "DONE", "{session}, {mode}");
        let files = [
            run.dirs.workspace.join(format!("{mode}.txt")),
            (run.dirs.harness().join("outside")).join(format!("{mode}.txt")),
        ];
        let recorded = recorded.as_array().unwrap();
        for ((file, place), name) in files.iter().zip(["in", "out"]).zip(recorded) {
            let id = format!("toolu_{mode}_{place}");
            let (error, text) = run.result_of(&id);
            let what = format!("{session}, {id}: {text}");
            let written = name == "written";
            assert_eq!((file.exists(), error), (written, !written), "{what}");
            assert_eq!(run.denied().contains(&id), !written, "{what}");
            // What tells the refusals apart, up to the path and to Ryuzi's own guidance.
            let expected = recording["texts"][name.as_str().unwrap()].as_str().unwrap();
            let expected = expected
                .split_once(" IMPORTANT: ")
                .map_or(expected, |it| it.0);
            let expected = expected
                .replace("Claude Code", "Ryuzi")
                .replace("Claude requested", "Ryuzi requested");
            let (head, tail) = expected.split_once("{path}").unwrap_or((&expected, ""));
            assert!(text.starts_with(head) && text.contains(tail), "{what}");
        }
    }
}

/// In the default mode a type's own mode counts, but for bypassPermissions and an auto that is
/// not available: one that accepts edits writes in the workspace alone, one that plans nowhere.
#[test]
fn a_types_mode_counts_for_a_workflows_agent_in_the_default_mode() {
    assert_modes("default");
}

#[test]
fn a_types_mode_counts_for_a_workflows_agent_in_a_session_that_asks_nobody() {
    assert_modes("dontAsk");
}

/// No type's mode frees a workflow's agent from a Session that plans.
#[test]
fn a_session_in_plan_mode_holds_over_the_mode_of_a_workflows_type() {
    assert_modes("plan");
}

#[test]
fn a_session_that_accepts_edits_holds_over_the_mode_of_a_workflows_type() {
    assert_modes("acceptEdits");
}

#[test]
fn a_session_that_bypasses_permissions_holds_over_the_mode_of_a_workflows_type() {
    assert_modes("bypassPermissions");
}

/// The skills a type names follow the agent's task in its first message, once each, and only
/// those the Model can load, as for a sub-agent (agent-modes-print.json, skills; one runner
/// starts both, read from source). One that a rule denies is left out, as there.
#[test]
fn a_types_skills_follow_the_task_of_a_workflows_agent() {
    let types = json!({
        "skilled": {"description": "D", "prompt": "P",
                    "skills": ["second", "nosuch", "manual", "denied", "second", "probe-skill"]},
        "bare": {"description": "D", "prompt": "P"},
    });
    let named = [
        ("skilled", "{ agentType: 'skilled' }"),
        ("bare", "{ agentType: 'bare' }"),
    ];
    let replies = vec![says("skilled", "ONE"), says("bare", "TWO")];
    let mut scenario = Scenario::unmeasured(&named, &[], replies);
    scenario.args = vec!["--agents".to_owned(), types.to_string()];
    scenario.files = vec![
        (
            ".ryuzi/skills/second/SKILL.md",
            "---\nname: second\ndescription: D\n---\nSECOND_BODY\n",
        ),
        (
            ".ryuzi/skills/manual/SKILL.md",
            "---\nname: manual\ndescription: D\ndisable-model-invocation: true\n---\nMANUAL_BODY\n",
        ),
        (
            ".ryuzi/skills/denied/SKILL.md",
            "---\nname: denied\ndescription: D\n---\nDENIED_BODY\n",
        ),
        (
            ".ryuzi/skills/probe-skill/SKILL.md",
            "---\nname: probe-skill\ndescription: D\n---\nPROBE_SKILL_BODY\n",
        ),
    ];
    scenario.settings["permissions"]["deny"] = json!(["Skill(denied)"]);
    let run = scenario.run();
    assert_eq!(run.returned(), json!({"skilled": "ONE", "bare": "TWO"}));
    let blocks = run.agent("skilled")["messages"][0]["content"].clone();
    let blocks: Vec<&str> = (blocks.as_array().unwrap().iter())
        .map(|block| block["text"].as_str().unwrap())
        .filter(|text| !text.starts_with("<system-reminder>"))
        .collect();
    let marks = [
        "Task skilled:",
        "<command-name>second</command-name>",
        "SECOND_BODY",
        "<command-name>probe-skill</command-name>",
        "PROBE_SKILL_BODY",
    ];
    assert_eq!(blocks.len(), marks.len(), "{blocks:?}");
    for (block, mark) in blocks.iter().zip(marks) {
        assert!(block.contains(mark), "{mark}: {block}");
    }
    let bare = run.agent("bare")["messages"][0].to_string();
    assert!(!bare.contains("<command-name>"), "{bare}");
}

// AC2: disallowedTools and bashCommandClamp.

/// Where the recorded first sentence of a refusal of the narrowing options ends; what follows it
/// is the comparator's own explanation.
const EXPLAINED: [&str; 6] = [
    ". Refusing",
    ". Write the options",
    ". A clamp on",
    ". Use ",
    ". Enumerate",
    " \u{2014} check for",
];

/// The script of `run` returned what the recorded one did, by name: an agent's text, or a refusal
/// with the recorded first sentence and Ryuzi's own explanation after it.
fn returned_as_recorded(run: &Finished, case: &Value) {
    let returned = run.returned();
    let recorded = case["expect"]["notification"]["result"]
        .as_object()
        .unwrap();
    assert_eq!(returned.as_object().unwrap().len(), recorded.len());
    for (name, message) in recorded {
        let message = ours(message.as_str().unwrap());
        let said = returned[name].as_str().unwrap_or_default();
        let sentences = EXPLAINED.iter().filter_map(|end| message.split_once(end));
        match sentences.min_by_key(|(first, _)| first.len()) {
            None => assert_eq!(said, message, "{name}"),
            Some((first, theirs)) => {
                let own = said.strip_prefix(&format!("{first}. "));
                let own = own.unwrap_or_else(|| panic!("{name}: {said}"));
                assert!(!own.is_empty() && !theirs.ends_with(own), "{name}: {own}");
            }
        }
    }
}

/// Malformed disallowedTools and bashCommandClamp values are refused at the call, each with the
/// recorded first sentence and Ryuzi's own explanation after it, without an agent and without
/// counting one; a clamp with no Bash to restrict is refused when the agent would start, and
/// counts as an agent that failed. The valid call after them runs.
#[test]
fn a_malformed_narrowing_option_starts_no_agent() {
    let case = case("options-bad");
    let run = Scenario::recorded(&case, &["valid"]).run();
    assert_eq!(run.agents().len(), 1);
    run.assert_records("options-bad");
    returned_as_recorded(&run, &case);
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// disallowedTools takes the named tools from the agent, a rule with content its whole tool; a
/// name no tool has changes nothing; a call of a taken tool is refused and an offered one runs.
/// The call's list adds to the type's own.
#[test]
fn disallowed_tools_leave_the_agents_offer_and_are_refused_when_called() {
    let case = case("narrow");
    let names = ["names", "content", "typed"];
    let run = Scenario::recorded(&case, &names).run();
    let recorded = recorded_agents(&case);
    for name in names {
        let task = format!("Task {name}:");
        let mut recorded = recorded.iter();
        let first = recorded.find(|request| request["task"].as_str().unwrap().contains(&task));
        let expected = offered(&first.unwrap()["toolsOffered"], name == "typed");
        assert_eq!(tools(run.agent(name)), expected, "{name}");
    }
    for (id, error, text) in results(&case) {
        assert_eq!(run.result_of(&id), (error, text), "{id}");
    }
    assert_eq!(run.returned(), case["expect"]["notification"]["result"]);
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// A call's disallowedTools, or the type's own, may take a type's last tool: its agent runs
/// without any. A type whose tools list names no tool is refused (ADR 0094).
#[test]
fn a_call_or_a_definition_that_takes_a_types_last_tool_runs_its_agent_without_tools() {
    let case = case("tools-left");
    let mut scenario = Scenario::recorded(&case, &["called", "defined", "listed"]);
    scenario.agents.truncate(2);
    let run = scenario.run();
    run.assert_records("tools-left");
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.agents().len(), 2);
    for (name, recorded) in ["called", "defined"].iter().zip(recorded_agents(&case)) {
        assert_eq!(recorded["toolsOffered"], json!([]), "{name}");
        assert_eq!(tools(run.agent(name)), Vec::<String>::new(), "{name}");
    }
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// Without a tools list, a type whose own disallowedTools take every tool runs without any. A
/// list that also names what no tool is is refused, naming that entry and not the taken one,
/// whether the type's own list or the call's takes the other (ADR 0094).
#[test]
fn a_type_left_without_a_tool_is_refused_only_for_an_entry_its_denials_do_not_take() {
    let case = case("left-workflow");
    let mut scenario = Scenario::recorded(&case, &["emptied", "mixed", "pair"]);
    scenario.agents.truncate(1);
    // The recording holds its Session to Workflow and Read with --tools, which Ryuzi has not:
    // denying the other tools leaves the same.
    let held = scenario
        .args
        .iter()
        .position(|arg| arg == "--tools")
        .unwrap();
    let others = ["--disallowedTools", ALL_BUT_READ].map(str::to_owned);
    scenario.args.splice(held..held + 2, others);
    let run = scenario.run();
    run.assert_records("left-workflow");
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.agents().len(), 1);
    assert_eq!(recorded_agents(&case)[0]["toolsOffered"], json!([]));
    assert_eq!(tools(run.agent("emptied")), Vec::<String>::new());
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// A rule with content takes its whole tool, but does not answer for the entry of a tools list:
/// the type is refused as left without a tool (unmeasured; chunk-4zpg8dzx.js `WBt` and `sW`,
/// the set of bare denials; ADR 0094).
#[test]
fn a_rule_with_content_that_takes_a_types_last_tool_refuses_the_type() {
    let calls = [
        (
            "called",
            "{ agentType: 'reader', disallowedTools: ['Read(src/**)'] }",
        ),
        ("defined", "{ agentType: 'ruled' }"),
    ];
    let mut scenario = Scenario::unmeasured(&calls, &[], Vec::new());
    let agents = json!({
        "reader": {"description": "Reads", "prompt": "READER", "tools": ["Read"]},
        "ruled": {"description": "Ruled", "prompt": "RULED", "tools": ["Read"],
                  "disallowedTools": ["Read(src/**)"]},
    });
    scenario.args = vec!["--agents".to_owned(), agents.to_string()];
    let run = scenario.run();
    assert_eq!(run.agents().len(), 0);
    let refusal = |name: &str| {
        format!(
            "Error: Agent '{name}' would be spawned with zero tools — refusing. Its tools \
             list resolved to nothing: not available to subagents [Read]. Fix the agent's tools \
             frontmatter or pass a different subagent_type."
        )
    };
    let expected = json!({"called": refusal("reader"), "defined": refusal("ruled")});
    assert_eq!(run.returned(), expected);
}

/// The progress of an agent left without a tool names the Model its type names: the agent started
/// on it (read from source: chunk-dy1shxyf.js `gi`, whose `Dt` tells `Jt`). The recorded types of
/// such agents name no Model.
#[test]
fn an_agent_left_without_a_tool_is_told_with_its_types_model() {
    let calls = [("listed", "{ agentType: 'lost' }")];
    let mut scenario = Scenario::unmeasured(&calls, &[], Vec::new());
    let agents = json!({
        "lost": {"description": "Lost", "prompt": "LOST", "tools": ["NoSuchTool"],
                 "model": "claude-sonnet-5-5"},
    });
    scenario.args = vec!["--agents".to_owned(), agents.to_string()];
    let run = scenario.run();
    assert_eq!(run.agents().len(), 0);
    let told = &Left::from(run.records.clone()).snapshot()["workflowProgress"][0];
    assert_eq!(told["state"], "error");
    assert_eq!(told["attempt"], 1, "it started: {told}");
    assert_eq!(told["model"], "claude-sonnet-5-5");
}

/// An entry of disallowedTools that can take no tool away as it is written starts no agent,
/// which would otherwise keep the tool: a tool's name in another case, a name no tool can have, a
/// wildcard outside a server's name, and a server's name that is empty or a pattern. Each counts
/// as an agent that failed. A name no tool has, an older name of a tool and the forms for tool
/// servers stand.
#[test]
fn a_disallowed_name_that_can_take_no_tool_away_starts_no_agent() {
    let case = case("tools-names");
    let returned = case["expect"]["notification"]["result"]
        .as_object()
        .unwrap();
    let names = returned.iter().filter(|(_, value)| *value == "RAN-49");
    let names: Vec<&str> = names.map(|(name, _)| name.as_str()).collect();
    let mut scenario = Scenario::recorded(&case, &vec!["any"; TOOL_NAMES]);
    scenario.agents = names.iter().map(|name| says(name, "RAN-49")).collect();
    let run = scenario.run();
    returned_as_recorded(&run, &case);
    assert_eq!(run.agents().len(), names.len());
    assert_eq!(run.usage(), recorded_usage(&case));
    // An agent's first request names the deferred tools it can search for: the older name takes
    // the tool of now.
    let names_stop = |call: &str| run.agent(call).to_string().contains("TaskStop");
    assert!(names_stop("31 NoSuchTool") && !names_stop("27 KillShell"));
}

/// How many entries the recorded case tools-names tries, each with a reply ready.
const TOOL_NAMES: usize = 46;

/// The recorded results of the agents' calls: the call's ID, whether an error, and the text.
fn results(case: &Value) -> Vec<(String, bool, String)> {
    let agents = recorded_agents(case);
    let results = (agents.iter()).filter_map(|request| request["toolResults"].as_array());
    results
        .flatten()
        .map(|result| {
            (
                result["tool_use_id"].as_str().unwrap().to_owned(),
                result["is_error"] == true,
                result["content"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Replays the one agent `clamped` of the recorded case `name` and compares each of its commands
/// with the recording. One the clamp refuses is refused with the same part or for its structure,
/// and with the same allowed forms, in Ryuzi's own words. Every other one is judged by the
/// Session's rules and mode, not by the clamp; `differs` are those Ryuzi's rules answer otherwise,
/// with or without a clamp.
fn clamp_as_recorded(name: &str, differs: &[&str]) -> Finished {
    let case = case(name);
    let run = Scenario::recorded(&case, &["clamped"]).run();
    let queue = case["queue"].as_array().unwrap();
    let command = |id: &str| {
        let used = queue.iter().find(|reply| reply["toolUse"]["id"] == id);
        let input = &used.unwrap()["toolUse"]["input"];
        input["command"].as_str().unwrap()
    };
    let results = results(&case);
    assert_eq!(results.len(), queue.len() - 4, "{name}");
    let mut denied = Vec::new();
    let mut otherwise = Vec::new();
    for (id, error, recorded) in results {
        let command = command(&id);
        let (refused, text) = run.result_of(&id);
        assert_eq!(
            text.contains("bashCommandClamp"),
            recorded.contains("bashCommandClamp"),
            "{name}: {command}: {text}"
        );
        if recorded.contains("bashCommandClamp") {
            let command = command.trim();
            let head = format!("Permission to use Bash with command {command} has been denied");
            assert!(recorded.starts_with(&head), "{recorded}");
            assert!(refused && text.starts_with(&head), "{text}");
            match recorded.split_once(" and the span ") {
                Some((_, outside)) => {
                    let (part, forms) = outside.split_once(" matches none of them. ").unwrap();
                    assert!(text.contains(&format!("the part {part} matches")), "{text}");
                    assert!(text.ends_with(forms), "{text}");
                }
                None => assert!(text.contains("cannot check"), "{text}"),
            }
        } else if refused != error {
            otherwise.push(command);
        } else if !error && !recorded.contains('{') {
            assert_eq!(text, recorded, "{name}: {command}");
        }
        if refused && !text.starts_with("Exit code") {
            denied.push(id);
        }
    }
    assert_eq!(otherwise, differs, "{name}");
    // Each refusal is a denied permission.
    assert_eq!(run.denied(), denied, "{name}");
    assert_eq!(run.returned(), case["expect"]["notification"]["result"]);
    run
}

/// Every part of a clamped agent's command must match a clamp rule, else the call is denied and
/// nothing runs; a command whose structure cannot be checked is denied. The clamp grants nothing:
/// what it admits is judged by the Session's rules and mode as without it. The agent's offer
/// keeps Bash. More commands are in workflow-agent-clamp-print.json (domain/permission/clamp.rs).
#[test]
fn a_clamped_agent_runs_only_commands_its_clamp_admits() {
    let run = clamp_as_recorded("clamp", &[]);
    assert!(tools(run.agent("clamped")).contains(&"Bash".to_owned()));
    for made in ["made.txt", "out.txt"] {
        assert!(!run.dirs.workspace.join(made).exists(), "{made}");
    }
    // Without a clamp too, Ryuzi asks about the first three without a rule, and not about the last.
    let differs = [
        "printf WILD",
        "timeout 5 echo WRAPPED",
        "LANG=C echo ENV",
        "echo bg &",
    ];
    clamp_as_recorded("clamp-forms", &differs);
}

/// Inside the clamp the Session's deny, ask and allow rules hold as without it; outside it the
/// clamp's own refusal comes before a deny rule.
#[test]
fn the_sessions_rules_hold_beside_the_clamp() {
    let run = clamp_as_recorded("clamp-rules", &[]);
    assert_eq!(
        run.result_of("toolu_bash49_01").1,
        "Permission to use Bash with command echo DENIED x has been denied."
    );
    assert!(run.dirs.workspace.join("made.txt").is_file());
}

/// bypassPermissions and a PreToolUse hook that allows the call do not lift the clamp.
#[test]
fn neither_bypass_permissions_nor_an_allowing_hook_lifts_the_clamp() {
    clamp_as_recorded("clamp-bypass", &[]);
    clamp_as_recorded("clamp-hook", &[]);
}

/// The Workflow tool tells the Model of the three options in Ryuzi's words, with the facts the
/// engine checks, and a script written with the forms it gives runs as it says (ticket 99 AC1).
/// The comparator tells of them in a skill Ryuzi has not.
#[test]
fn the_workflow_tool_tells_the_model_of_the_options_that_narrow_an_agent() {
    let taken = "['Write', 'Edit']";
    let clamp = "['Bash(git diff *)']";
    let options =
        format!("{{ agentType: 'reviewer', disallowedTools: {taken}, bashCommandClamp: {clamp} }}");
    let bash = |command: &str| json!({"command": command, "description": "Run"});
    let same = "git diff --no-index one.txt one.txt";
    let mut scenario = Scenario::unmeasured(
        &[
            ("told", &options),
            ("misspelt", "{ agentType: 'Reviewer' }"),
        ],
        &["Bash"],
        vec![
            calls("told", None, "toolu_in99", "Bash", &bash(same)),
            calls(
                "told",
                Some("toolu_in99"),
                "toolu_out99",
                "Bash",
                &bash("echo OUTSIDE"),
            ),
            ends("told", Some("toolu_out99"), "TOLD-NINETY-NINE"),
        ],
    );
    scenario.args = reviewer(json!({}));
    scenario.files = vec![("one.txt", "one\n")];
    let run = scenario.run();

    let offers = run.requests[0]["tools"].as_array().unwrap();
    let workflow = offers.iter().find(|tool| tool["name"] == "Workflow");
    let description = workflow.unwrap()["description"].as_str().unwrap();
    for fact in [
        "`opts.agentType`",
        "exact name",
        "`opts.disallowedTools`",
        taken,
        "`opts.bashCommandClamp`",
        clamp,
        "every part",
        "allows nothing",
        "starts no agent",
    ] {
        assert!(description.contains(fact), "{fact:?} in {description}");
    }

    let agent = run.agent("told");
    assert!(instructions(agent).contains("REVIEWER-PROMPT"));
    let offered = tools(agent);
    assert!(offered.contains(&"Bash".to_owned()), "{offered:?}");
    for name in ["Write", "Edit"] {
        assert!(!offered.contains(&name.to_owned()), "{offered:?}");
    }
    let (error, text) = run.result_of("toolu_in99");
    assert!(!error, "{text}");
    let (refused, text) = run.result_of("toolu_out99");
    assert!(refused && text.contains("bashCommandClamp"), "{text}");
    assert_eq!(run.returned()["told"], "TOLD-NINETY-NINE");
    let misspelt = run.returned()["misspelt"].to_string();
    assert!(misspelt.contains("Reviewer"), "{misspelt}");
    assert_eq!(run.agents().len(), 3, "one agent's requests");
}

// agentType beside the other options of agent(): schema, model, effort and isolation. No case
// records them together; they follow the reference's source (chunk-dy1shxyf.js, where the type
// is built for the call, and chunk-apeq4vjx.js `Gjt` for the Model).

/// The arguments that define the type `reviewer` with `members` beside its prompt.
fn reviewer(members: Value) -> Vec<String> {
    let mut definition = json!({"description": "Reviews.", "prompt": "REVIEWER-PROMPT: review."});
    for (name, value) in members.as_object().unwrap() {
        definition[name] = value.clone();
    }
    vec![
        "--agents".to_owned(),
        json!({"reviewer": definition}).to_string(),
    ]
}

/// A named type of a call with schema keeps its instructions, is told in the place of the plain
/// note to answer through StructuredOutput, and has that tool although its tools list does not
/// name it (`Ka` added to the type's list, `ga` after its prompt). A call that takes
/// StructuredOutput away leaves its agent without it, and one that spells it otherwise starts no
/// agent.
#[test]
fn a_named_type_with_a_schema_keeps_its_instructions_and_has_structured_output() {
    let schema =
        "schema: { type: 'object', properties: { count: { type: 'number' } }, required: ['count'] }";
    let typed = format!("{{ agentType: 'reviewer', {schema} }}");
    let taken =
        format!("{{ agentType: 'reviewer', disallowedTools: ['StructuredOutput'], {schema} }}");
    let spelled =
        format!("{{ agentType: 'reviewer', disallowedTools: ['structuredoutput'], {schema} }}");
    let calls_of = [
        ("typed", typed.as_str()),
        ("taken", taken.as_str()),
        ("spelled", spelled.as_str()),
    ];
    let answer = json!({"count": 3});
    let agents = vec![
        calls("typed", None, "toolu_so49", "StructuredOutput", &answer),
        says("taken", "no tool"),
    ];
    let mut scenario = Scenario::unmeasured(&calls_of, &[], agents);
    scenario.args = reviewer(json!({"tools": ["Read"]}));
    let run = scenario.run();
    let body = run.agent("typed");
    assert_eq!(tools(body), ["Read", "StructuredOutput"]);
    let system = instructions(body);
    assert!(system.starts_with("REVIEWER-PROMPT"), "{system}");
    assert!(
        system.contains("through the StructuredOutput tool"),
        "{system}"
    );
    assert!(!system.contains("no person reads it"), "{system}");
    assert_eq!(tools(run.agent("taken")), ["Read"]);
    let returned = run.returned();
    assert_eq!(returned["typed"], answer);
    let taken = returned["taken"].as_str().unwrap();
    assert!(taken.contains("StructuredOutput"), "{taken}");
    let spelled = returned["spelled"].as_str().unwrap();
    let refusal = "Error: agent() opts.disallowedTools entry 'structuredoutput' does not match \
                   any tool, but 'StructuredOutput' exists";
    assert!(spelled.starts_with(refusal), "{spelled}");
    // One request each: a call of StructuredOutput that fits ends its agent.
    assert_eq!(run.agents().len(), 2);
}

/// A type's Model and effort stand under what the call names and over the sub-agent variables,
/// and the replies of a type's Model count under it. A type's Model also stands under the
/// workflow's variable and under FORCE.
#[test]
fn a_types_model_and_effort_stand_between_the_calls_and_the_variables() {
    let definition = json!({"model": "claude-sonnet-5-5", "effort": "low"});
    let run = |calls_of: &[(&str, &str)], envs: &[(&'static str, &'static str)]| {
        let agents = calls_of.iter().map(|(name, _)| says(name, "ok")).collect();
        let mut scenario = Scenario::unmeasured(calls_of, &[], agents);
        scenario.args = reviewer(definition.clone());
        scenario.envs = envs.to_vec();
        scenario.run()
    };
    let asked = |run: &Finished, call: &str| {
        let body = run.agent(call);
        let effort = body["output_config"]["effort"].as_str();
        (
            body["model"].as_str().unwrap().to_owned(),
            effort.map(str::to_owned),
        )
    };
    let on = |model: &str, effort: &str| (model.to_owned(), Some(effort.to_owned()));
    let typed = "{ agentType: 'reviewer' }";
    let called = "{ agentType: 'reviewer', model: 'claude-opus-5-5', effort: 'high' }";
    let calls_of = [
        ("own", typed),
        ("called", called),
        ("inherits", "{ agentType: 'reviewer', model: 'inherit' }"),
        ("plain", "{}"),
        ("general", "{ agentType: 'general-purpose' }"),
    ];
    let first = run(
        &calls_of,
        &[
            ("RYUZI_SUBAGENT_MODEL", "claude-haiku-5-5"),
            ("RYUZI_SUBAGENT_EFFORT", "max"),
        ],
    );
    assert_eq!(asked(&first, "own"), on("claude-sonnet-5-5", "low"));
    assert_eq!(asked(&first, "called"), on("claude-opus-5-5", "high"));
    assert_eq!(asked(&first, "inherits"), on("claude-opus-5-5", "low"));
    assert_eq!(asked(&first, "plain").0, "claude-haiku-5-5");
    assert_eq!(asked(&first, "general").0, "claude-haiku-5-5");
    let result = (first.records.iter().rev()).find(|record| record["type"] == "result");
    let usage = &result.unwrap()["modelUsage"];
    assert!(
        usage["claude-sonnet-5-5"]["outputTokens"].as_u64() > Some(0),
        "{usage}"
    );
    let workflow = [("RYUZI_WORKFLOW_SUBAGENT_MODEL", "claude-haiku-5-5")];
    let force = [
        ("RYUZI_SUBAGENT_MODEL", "claude-haiku-5-5"),
        ("RYUZI_SUBAGENT_MODEL_FORCE", "1"),
    ];
    for pinned in [&workflow[..], &force[..]] {
        let run = run(&[("own", typed)], pinned);
        assert_eq!(asked(&run, "own").0, "claude-haiku-5-5", "{pinned:?}");
    }
}

/// The snapshot keeps the effort level each agent's requests carried (ADR 0098), whichever source
/// chose it: the call, the agent's type or the level in force. An agent whose requests carry
/// none, as with a number for `effort` or on a Model without levels, tells none.
#[test]
fn the_snapshot_keeps_the_effort_each_agents_requests_carry() {
    let calls_of = [
        ("plain", "{}"),
        ("called", "{ effort: 'high' }"),
        ("typed", "{ agentType: 'reviewer' }"),
        ("both", "{ agentType: 'reviewer', effort: 'max' }"),
        ("number", "{ effort: 3 }"),
        ("levelless", "{ model: 'no-such-model' }"),
    ];
    let agents = calls_of.iter().map(|(name, _)| says(name, "ok")).collect();
    let mut scenario = Scenario::unmeasured(&calls_of, &[], agents);
    scenario.args = reviewer(json!({"effort": "low"}));
    let run = scenario.run();
    let snapshot = Left::from(run.records.clone()).snapshot();
    let rows = snapshot["workflowProgress"].as_array().unwrap();
    assert_eq!(rows.len(), calls_of.len());
    let expected = [
        Some("medium"),
        Some("high"),
        Some("low"),
        Some("max"),
        None,
        None,
    ];
    for ((row, (name, _)), expected) in rows.iter().zip(calls_of).zip(expected) {
        let carried = &run.agent(name)["output_config"]["effort"];
        assert_eq!(carried.as_str(), expected, "{name}: the request");
        assert_eq!(row["effort"].as_str(), expected, "{name}: {row}");
        assert_eq!(row.get("effort").is_some(), expected.is_some(), "{name}");
    }
}

/// A call whose narrowing is refused makes no worktree: the refusal is the narrowing's, also
/// outside a git repository, and its row names no worktree. A call after one that was refused
/// its isolation keeps its own phase in its records.
#[test]
fn a_refused_type_makes_no_worktree_and_a_refused_remote_call_moves_no_phase() {
    let calls_of = [
        ("nobody", "{ agentType: 'nobody', isolation: 'worktree' }"),
        // Refused only for the StructuredOutput its schema would give it.
        (
            "spelled",
            "{ schema: { type: 'object' }, disallowedTools: ['structuredoutput'],              isolation: 'worktree' }",
        ),
        ("far", "{ isolation: 'remote' }"),
        ("phased", "{ phase: 'Later' }"),
    ];
    let run = Scenario::unmeasured(&calls_of, &[], vec![says("phased", "ok")]).run();
    let returned = run.returned();
    let nobody = returned["nobody"].as_str().unwrap();
    assert!(
        nobody.starts_with("Error: agent({agentType}): agent type 'nobody' not found."),
        "{nobody}"
    );
    let spelled = returned["spelled"].as_str().unwrap();
    assert!(
        spelled.starts_with("Error: agent() opts.disallowedTools entry 'structuredoutput'"),
        "{spelled}"
    );
    let left = Left::from(run.records.clone());
    let snapshot = left.snapshot();
    let rows = snapshot["workflowProgress"].as_array().unwrap();
    let row = (rows.iter()).find(|row| row["type"] == "workflow_agent" && row["index"] == 1);
    let row = row.expect("the refused call's row");
    assert_eq!(row.get("isolation"), None, "{row}");
    let agents = left.agents();
    assert_eq!(agents.len(), 1);
    let file = left.folder().join(format!("agent-{}.meta.json", agents[0]));
    let meta: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(meta["workflowPhase"], "Later", "{meta}");
}

/// The check before a call's worktree refuses nothing the call's agent would not be refused: a
/// type's Model that names no Provider is not asked for while the workflow variable gives the
/// Model, so the isolated call gets as far as its worktree.
#[test]
fn a_types_model_that_is_pinned_over_does_not_refuse_an_isolated_call() {
    let calls_of = [("far", "{ agentType: 'reviewer', isolation: 'worktree' }")];
    let mut scenario = Scenario::unmeasured(&calls_of, &[], Vec::new());
    scenario.args = reviewer(json!({"model": "nowhere::m"}));
    scenario.envs = vec![("RYUZI_WORKFLOW_SUBAGENT_MODEL", "claude-haiku-5-5")];
    let returned = scenario.run().returned();
    let far = returned["far"].as_str().unwrap();
    assert!(far.starts_with("WorktreeIsolationError: "), "{far}");
}
