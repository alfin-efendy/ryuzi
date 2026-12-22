//! A Workflow script's agent() calls that name an agent type or narrow its tools, in print mode,
//! with the packaged binary against the mock Provider (F12 R66, ticket 49): the replay of
//! fixtures/background/workflow-agent-types-print.json for agentType and the refusals (AC1, and
//! the malformed values of AC2), and, for what that recording does not hold, the behaviour read
//! from the comparator's source (AC2; marked "unmeasured" below).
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

use super::monitor::{provider, workspace};
use super::DUMMY_KEY;
use crate::common::mock::{text_script, tool_use_script};
use crate::common::{FreshDirs, OFFERED};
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
}

impl Scenario {
    /// The recorded case's script, settings, arguments and --agents definitions, with the agent
    /// replies the recording's queue holds, each routed to the call whose task names it.
    fn recorded(case: &Value, calls: &[&str]) -> Scenario {
        let queue = case["queue"].as_array().unwrap();
        let texts = queue[2..queue.len() - 1].iter();
        let texts: Vec<&str> = texts.map(|reply| reply["text"].as_str().unwrap()).collect();
        assert_eq!(texts.len(), calls.len(), "one reply for each agent");
        let agents = calls.iter().zip(texts);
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
            agents: agents.map(|(call, text)| says(call, text)).collect(),
            files: Vec::new(),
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
        }
    }

    fn run(self) -> Finished {
        let dirs = workspace(self.settings["permissions"].clone());
        let settings = dirs.workspace.join(".ryuzi").join("settings.local.json");
        std::fs::write(settings, self.settings.to_string()).unwrap();
        for (name, content) in &self.files {
            std::fs::write(dirs.workspace.join(name), content).unwrap();
        }
        let ws = dirs.workspace.to_string_lossy().replace('\\', "\\\\\\\\");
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
        queue.extend((self.agents.into_iter()).map(|reply| reply.replace("{ws}", &ws)));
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
            .envs(dirs.git_guard());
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
    let script = text_script("msg_agent49", text);
    format!("@unless {OFFERS_WORKFLOW}\n@match Task {call}:\n\n{script}")
}

/// A reply of the agent of the call `call`, to the request that carries no result of `id` yet:
/// one call of `tool` with `input`, whose ID is `id`.
fn calls(call: &str, after: Option<&str>, id: &str, tool: &str, input: Value) -> String {
    let script = tool_use_script("msg_tool49", id, tool, &input.to_string());
    let after = after.map_or(String::new(), |after| {
        format!("\n@match \"tool_use_id\":\"{after}\"")
    });
    format!(
        "@unless {OFFERS_WORKFLOW}\n@match Task {call}:{after}\n@unless \"tool_use_id\":\"{id}\"\n\n{script}"
    )
}

/// The replies of the agent of the call `call` that runs each of `commands` with Bash, one after
/// another, then ends with `DONE`.
fn runs(call: &str, commands: &[&str]) -> Vec<String> {
    let id = |n: usize| format!("toolu_{call}_{n:02}");
    let mut replies: Vec<String> = commands
        .iter()
        .enumerate()
        .map(|(n, command)| {
            let after = n.checked_sub(1).map(id);
            let input = json!({"command": command, "description": "Run it"});
            calls(call, after.as_deref(), &id(n), "Bash", input)
        })
        .collect();
    let last = id(commands.len() - 1);
    let done = text_script("msg_done49", "DONE");
    replies.push(format!(
        "@unless {OFFERS_WORKFLOW}\n@match Task {call}:\n@match \"tool_use_id\":\"{last}\"\n\n{done}"
    ));
    replies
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
}

/// A definition's Model and effort are its agent's. Ryuzi has no aliases of its own (ADR 0001),
/// so the definition names the Model ID the recorded `sonnet` stands for.
#[test]
fn a_type_that_names_a_model_and_an_effort_runs_on_them() {
    let mut case = case("typed-model");
    assert_eq!(case["agents"]["modeled"]["model"], "sonnet");
    case["agents"]["modeled"]["model"] = json!("claude-sonnet-5-5");
    let mut scenario = Scenario::recorded(&case, &[]);
    scenario.agents = vec![says("modeled", "ok")];
    let run = scenario.run();
    let body = run.agent("modeled");
    let recorded = &recorded_agents(&case)[0];
    assert_eq!(body["model"], recorded["model"]);
    assert_eq!(body["output_config"]["effort"], recorded["effort"]);
    assert_eq!(run.returned(), case["expect"]["notification"]["result"]);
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
    assert_eq!(run.agents().len(), 0);
    assert_eq!(run.returned(), recorded_returned(&case));
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// Unmeasured, read from the source (chunk-apeq4vjx.js `pmt` and `xon`): a built-in type with a
/// tools list all of whose tools are denied is refused as unavailable and is not listed.
#[test]
fn a_built_in_type_whose_listed_tools_are_all_denied_is_unavailable() {
    let calls = [
        ("statusline", "{ agentType: 'statusline-setup' }"),
        ("missing", "{ agentType: 'no-such-type' }"),
    ];
    let mut scenario = Scenario::unmeasured(&calls, &[], Vec::new());
    scenario.settings["permissions"]["deny"] = json!(["Read", "Edit"]);
    let run = scenario.run();
    assert_eq!(
        run.returned(),
        json!({
            "statusline": "Error: agent({agentType}): Agent type 'statusline-setup' is unavailable \
                           because every tool it may use is denied by the current permission \
                           settings.",
            "missing": "Error: agent({agentType}): agent type 'no-such-type' not found. Available \
                        agents: Explore, general-purpose, Plan",
        })
    );
}

/// A type whose definition sets another permission mode or a hook, which Ryuzi applies to no
/// sub-agent yet (ticket 05), starts no workflow agent either: selecting a definition never
/// runs one outside the Session's rules.
#[test]
fn a_type_whose_definition_sets_what_ryuzi_cannot_apply_is_refused() {
    let calls = [
        ("moded", "{ agentType: 'moded' }"),
        ("hooked", "{ agentType: 'hooked' }"),
    ];
    let mut scenario = Scenario::unmeasured(&calls, &[], Vec::new());
    let agents = json!({
        "moded": {"description": "Another mode", "prompt": "MODED",
                  "permissionMode": "bypassPermissions"},
        "hooked": {"description": "A hook", "prompt": "HOOKED", "hooks": {"PreToolUse": []}},
    });
    scenario.args = vec!["--agents".to_owned(), agents.to_string()];
    let run = scenario.run();
    assert_eq!(run.agents().len(), 0);
    let returned = run.returned();
    for (name, member) in [("moded", "permissionMode"), ("hooked", "hooks")] {
        let said = returned[name].as_str().unwrap();
        let head = format!("Error: Agent type '{name}' was not started");
        assert!(said.starts_with(&head) && said.contains(member), "{said}");
    }
}

// AC2: disallowedTools and bashCommandClamp.

/// Where the recorded first sentence of a refusal of the narrowing options ends; what follows it
/// is the comparator's own explanation.
const EXPLAINED: [&str; 3] = [". Refusing", ". Write the options", ". A clamp on"];

/// Malformed disallowedTools and bashCommandClamp values are refused at the call, each with the
/// recorded first sentence and Ryuzi's own explanation after it, without an agent and without
/// counting one; a clamp with no Bash to restrict is refused when the agent would start, and
/// counts as an agent that failed. The valid call after them runs.
#[test]
fn a_malformed_narrowing_option_starts_no_agent() {
    let case = case("options-bad");
    let run = Scenario::recorded(&case, &["valid"]).run();
    assert_eq!(run.agents().len(), 1);
    let returned = run.returned();
    let recorded = case["expect"]["notification"]["result"]
        .as_object()
        .unwrap();
    assert_eq!(returned.as_object().unwrap().len(), recorded.len());
    for (name, message) in recorded {
        let message = ours(message.as_str().unwrap());
        let said = returned[name].as_str().unwrap_or_default();
        match EXPLAINED.iter().find_map(|end| message.split_once(end)) {
            None => assert_eq!(said, message, "{name}"),
            Some((first, theirs)) => {
                let own = said.strip_prefix(&format!("{first}. "));
                let own = own.unwrap_or_else(|| panic!("{name}: {said}"));
                assert!(!own.is_empty() && !theirs.ends_with(own), "{name}: {own}");
            }
        }
    }
    assert_eq!(run.usage(), recorded_usage(&case));
}

/// Unmeasured, read from the source (chunk-4zpg8dzx.js `WBt` and `sW`): disallowedTools takes
/// the named tools from the agent, a rule with content its whole tool; a name no tool has changes
/// nothing; a call of a taken tool is refused and an offered one runs. The call's list adds to
/// the type's own.
#[test]
fn disallowed_tools_leave_the_agents_offer_and_are_refused_when_called() {
    let option_names = "{ disallowedTools: ['Read', 'Write', 'Grep', 'NoSuchTool'] }";
    let option_content = "{ disallowedTools: ['Bash(touch:*)', 'Edit(x)'] }";
    let option_typed = "{ agentType: 'reviewer', disallowedTools: ['Grep'] }";
    let read = json!({"file_path": "{ws}\\note.txt"});
    let mut agents = vec![
        calls("names", None, "toolu_read", "Read", read),
        calls(
            "names",
            Some("toolu_read"),
            "toolu_touch",
            "Bash",
            json!({"command": "touch allowed.txt", "description": "Run it"}),
        ),
    ];
    agents.push(format!(
        "@unless {OFFERS_WORKFLOW}\n@match Task names:\n@match \"tool_use_id\":\"toolu_touch\"\n\n{}",
        text_script("msg_done49", "DONE")
    ));
    agents.push(says("content", "CONTENT"));
    agents.push(says("typed", "TYPED"));
    let calls_made = [
        ("names", option_names),
        ("content", option_content),
        ("typed", option_typed),
    ];
    let mut scenario = Scenario::unmeasured(&calls_made, &["Bash(touch:*)"], agents);
    scenario.files = vec![("note.txt", "NOTE-49\n")];
    scenario.args = vec!["--agents".to_owned(), case("roles")["agents"].to_string()];
    let run = scenario.run();
    let main = tools(&run.requests[0]);
    let without = |left: &[&str]| -> Vec<String> {
        let kept = main.iter().filter(|tool| {
            !left.contains(&tool.as_str()) && !["Agent", "Workflow"].contains(&tool.as_str())
        });
        kept.cloned().collect()
    };
    assert_eq!(
        tools(run.agent("names")),
        without(&["Read", "Write", "Grep"])
    );
    assert_eq!(tools(run.agent("content")), without(&["Bash", "Edit"]));
    assert_eq!(tools(run.agent("typed")), ["Read", "Bash"]);
    let (error, text) = run.result_of("toolu_read");
    assert!(
        error && text.contains("No such tool available: Read."),
        "{text}"
    );
    assert!(!text.contains("NOTE-49"), "{text}");
    assert!(!run.result_of("toolu_touch").0);
    assert!(run.dirs.workspace.join("allowed.txt").is_file());
}

/// The clamp's refusal of `command`: the call was denied, and the text names the command and why.
fn clamped(run: &Finished, id: &str, command: &str) -> String {
    let (error, text) = run.result_of(id);
    assert!(error, "{command}: {text}");
    let head = format!("Permission to use Bash with command {command} has been denied");
    assert!(text.starts_with(&head), "{command}: {text}");
    assert!(text.contains("bashCommandClamp"), "{command}: {text}");
    text
}

/// Unmeasured, read from the source (chunk-dy1shxyf.js `Pn`): an entry of disallowedTools that
/// can take no tool away as it is written starts no agent, which would otherwise keep the tool:
/// a tool's name in another case, a name no tool can have, a wildcard outside a server's name,
/// and a server's name that is empty or a pattern. Each counts as an agent that failed. A name no
/// tool has, an older name of a tool and the forms for tool servers stand.
#[test]
fn a_disallowed_name_that_can_take_no_tool_away_starts_no_agent() {
    let refused = [
        (
            "case",
            "bash",
            "'bash' does not match any tool, but 'Bash' exists \u{2014} tool names are \
             case-sensitive. ",
        ),
        (
            "rule",
            "write(x)",
            "'write(x)' (parsed tool name 'write') does not match any tool, but 'Write' exists \
             \u{2014} tool names are case-sensitive. ",
        ),
        (
            "blank",
            "Bash (ls)",
            "'Bash (ls)' parses to tool name 'Bash ', which can never match a tool. ",
        ),
        (
            "open",
            "Bash(ls",
            "'Bash(ls' parses to tool name 'Bash(ls', which can never match a tool. ",
        ),
        (
            "star",
            "B*",
            "'B*' cannot match any tool \u{2014} '*' is not a deny wildcard outside mcp__ server \
             specs. ",
        ),
        (
            "nameless",
            "mcp__",
            "'mcp__' cannot match any tool \u{2014} its server segment is empty, so it names no \
             server. ",
        ),
        (
            "servers",
            "mcp__git*",
            "'mcp__git*' cannot match any tool \u{2014} server names take no wildcard. ",
        ),
        (
            "tools",
            "mcp__github__get_*",
            "'mcp__github__get_*' cannot match any tool \u{2014} tool names take no wildcard. ",
        ),
    ];
    let options: Vec<String> = refused
        .iter()
        .map(|(_, entry, _)| format!("{{ disallowedTools: ['Write', '{entry}'] }}"))
        .collect();
    let mut calls: Vec<(&str, &str)> = refused
        .iter()
        .zip(&options)
        .map(|((name, ..), options)| (*name, options.as_str()))
        .collect();
    calls.push(("known", "{ disallowedTools: ['Write'] }"));
    calls.push((
        "standing",
        "{ disallowedTools: ['NoSuchTool', 'KillShell', 'Skill', 'Workflow', 'mcp__*', \
         'mcp__github', 'mcp__github__*', 'mcp__github__get_me'] }",
    ));
    let agents = vec![says("known", "KNOWN"), says("standing", "STANDING")];
    let run = Scenario::unmeasured(&calls, &[], agents).run();
    let returned = run.returned();
    for (name, _, message) in refused {
        let said = returned[name].as_str().unwrap();
        let head = format!("Error: agent() opts.disallowedTools entry {message}");
        assert!(
            said.starts_with(&head) && said.len() > head.len(),
            "{name}: {said}"
        );
    }
    assert_eq!(returned["standing"], "STANDING");
    assert_eq!(run.agents().len(), 2);
    assert!(!tools(run.agent("standing")).contains(&"Skill".to_owned()));
    // An agent's first request names the deferred tools it can search for.
    let names_stop = |call: &str| run.agent(call).to_string().contains("TaskStop");
    assert!(names_stop("known") && !names_stop("standing"));
    assert!(run.usage().contains(
        "<agent_count>10</agent_count><agents_done>2</agents_done><agents_error>8</agents_error>"
    ));
}

/// Unmeasured, read from the source (chunk-apeq4vjx.js `kjr` and `yUr`): every part of a clamped
/// agent's command must match a clamp rule, else the call is denied and nothing runs; a command
/// whose structure cannot be checked is denied. The clamp grants nothing: what it admits is
/// judged by the Session's rules and mode as without it. The agent's offer keeps Bash.
#[test]
fn a_clamped_agent_runs_only_commands_its_clamp_admits() {
    let commands = [
        "touch inside.txt",
        "mkdir outside",
        "touch first.txt && mkdir second",
        "touch $(mkdir third)",
        "mkdir fourth # touch",
    ];
    let options = "{ bashCommandClamp: ['Bash(touch:*)', 'Bash(touch:*)', 'Bash(echo:*)'] }";
    let allow = ["Bash(touch:*)", "Bash(mkdir:*)"];
    let run =
        Scenario::unmeasured(&[("clamped", options)], &allow, runs("clamped", &commands)).run();
    assert!(tools(run.agent("clamped")).contains(&"Bash".to_owned()));
    let id = |n: usize| format!("toolu_clamped_{n:02}");
    let (error, _) = run.result_of(&id(0));
    assert!(!error);
    let ws = &run.dirs.workspace;
    assert!(ws.join("inside.txt").is_file());
    // Outside the clamp: the part and the allowed forms, each rule once.
    let forms = "Allowed forms: Bash(echo:*), Bash(touch:*)";
    for (n, part) in [
        (1, "mkdir outside"),
        (2, "mkdir second"),
        (4, "mkdir fourth"),
    ] {
        let text = clamped(&run, &id(n), commands[n]);
        assert!(text.contains(&format!("\"{part}")), "{text}");
        assert!(text.ends_with(forms), "{text}");
    }
    let text = clamped(&run, &id(3), commands[3]);
    assert!(text.contains("cannot check"), "{text}");
    for made in ["outside", "first.txt", "second", "third", "fourth"] {
        assert!(!ws.join(made).exists(), "{made}");
    }
    // Each refusal is a denied permission, as an agent's denied Write is.
    assert_eq!(run.denied(), [id(1), id(2), id(3), id(4)]);
    assert_eq!(run.returned(), json!({"clamped": "DONE"}));
}

/// Unmeasured, read from the source (chunk-apeq4vjx.js `kjr`): inside the clamp the Session's deny
/// and ask rules hold as without it, and without an allow rule a change is not granted; outside
/// it the clamp's own refusal comes before a deny rule.
#[test]
fn the_sessions_rules_hold_beside_the_clamp() {
    let commands = [
        "echo DENIED x",
        "echo ASKED x",
        "touch unallowed.txt",
        "mkdir outside",
    ];
    let options = "{ bashCommandClamp: ['Bash(echo:*)', 'Bash(touch:*)'] }";
    let mut scenario = Scenario::unmeasured(&[("ruled", options)], &[], runs("ruled", &commands));
    scenario.settings["permissions"]["deny"] = json!(["Bash(echo DENIED:*)", "Bash(mkdir:*)"]);
    scenario.settings["permissions"]["ask"] = json!(["Bash(echo ASKED:*)"]);
    let run = scenario.run();
    let id = |n: usize| format!("toolu_ruled_{n:02}");
    assert_eq!(
        run.result_of(&id(0)),
        (
            true,
            "Permission to use Bash with command echo DENIED x has been denied.".to_owned()
        )
    );
    for n in [1, 2] {
        let (error, text) = run.result_of(&id(n));
        assert!(error && !text.contains("bashCommandClamp"), "{text}");
    }
    clamped(&run, &id(3), commands[3]);
    assert!(!run.dirs.workspace.join("unallowed.txt").exists());
}

/// Unmeasured, read from the source: bypassPermissions and a PreToolUse hook that allows the
/// call do not lift the clamp.
#[test]
fn neither_bypass_permissions_nor_an_allowing_hook_lifts_the_clamp() {
    // Without the clamp the hook's allow would let `mkdir` run.
    let commands = ["mkdir outside", "touch inside.txt"];
    let options = "{ bashCommandClamp: ['Bash(touch:*)'] }";
    let hook = r#"echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}'"#;
    for way in ["bypass", "hook"] {
        // A hook's allow grants no `touch` by itself, so a rule does.
        let allow = ["Bash(touch:*)"];
        let mut scenario =
            Scenario::unmeasured(&[("lifted", options)], &allow, runs("lifted", &commands));
        match way {
            "bypass" => {
                scenario.args = ["--permission-mode", "bypassPermissions"]
                    .map(str::to_owned)
                    .into();
            }
            _ => {
                scenario.settings["hooks"] = json!({"PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "command", "command": hook}]}
                ]});
            }
        }
        let run = scenario.run();
        clamped(&run, "toolu_lifted_00", commands[0]);
        let (error, text) = run.result_of("toolu_lifted_01");
        assert!(!error, "{way}: {text}");
        assert!(run.dirs.workspace.join("inside.txt").is_file(), "{way}");
        assert!(!run.dirs.workspace.join("outside").exists(), "{way}");
    }
}
