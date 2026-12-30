//! `--agents`, `--agent` and the `agent` setting in print mode, against
//! fixtures/background/agent-options-print.json. The comparator's own type `claude` and its
//! DeferredToolPlaceholder are not built: every recorded list is compared without them. The
//! recording's `.claude/` files are `.ryuzi/` files here (ADR 0005). The frame that follows a
//! definition's prompt in a sub-agent's instructions is Ryuzi's own (ADR 0025, ADR 0079): it is
//! compared by its place after the prompt, as the file agents' frame is.
use super::*;
use common::mock::text_script;
use serde_json::Value;

const HEADING: &str = "Agent types the Agent tool can start:";
/// The comparator's names this build does not have.
const NOT_BUILT: [&str; 2] = ["claude", "DeferredToolPlaceholder"];

fn recording() -> Value {
    serde_json::from_str(&common::fixture("background/agent-options-print.json").to_text()).unwrap()
}

fn case(name: &str) -> Value {
    let recording = recording();
    let cases = recording["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// Request `seq` of a case, as recorded.
fn recorded(case: &Value, seq: usize) -> &Value {
    &case["expect"]["requests"][seq - 1]
}

fn body(run: &ToolRun, n: usize) -> Value {
    serde_json::from_str(run.requests[n]["bodyUtf8"].str()).unwrap()
}

/// The case's settings and workspace files under Ryuzi's folder (ADR 0005).
fn setup(case: &Value) -> Setup {
    let mut setup = Setup::default();
    if let Some(agent) = case["userSettings"].get("agent") {
        setup
            .settings
            .push(("user", json!({ "agent": agent }).to_string()));
    }
    for (file, text) in case["files"].as_object().into_iter().flatten() {
        let text = text.as_str().unwrap();
        match file.as_str() {
            ".claude/settings.json" => setup.settings.push(("project", text.to_owned())),
            file => setup.contents.push((
                format!("ws/{}", file.replace(".claude/", ".ryuzi/")),
                text.as_bytes().to_vec(),
            )),
        }
    }
    setup
}

/// Runs a case's argv against the mock, whose queue the recorded queue gives.
fn run(case: &Value) -> ToolRun {
    run_with(case, setup(case))
}

fn run_with(case: &Value, setup: Setup) -> ToolRun {
    run_routed(case, setup, &[])
}

/// As [`run_with`], each queued reply opening with the directives `routes` gives at its index,
/// if any (tools/mock-provider/README.md), and each call naming the run's workspace for `{ws}`.
fn run_routed(case: &Value, setup: Setup, routes: &[&str]) -> ToolRun {
    let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let queue = case["queue"].as_array().cloned().unwrap_or_default();
    ToolRun::new(&argv, &setup, |workspace| {
        let scripts = queue.iter().enumerate().map(|(index, reply)| {
            let call = &reply["queuedToolUse"];
            let script = match call.is_null() {
                true => text_script(&format!("msg_{index}"), reply["text"].as_str().unwrap()),
                false => tool_use_script(
                    &format!("msg_{index}"),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &with_workspace(&call["input"], workspace).to_string(),
                ),
            };
            match routes.get(index) {
                Some(route) if !route.is_empty() => format!("{route}\n\n{script}"),
                _ => script,
            }
        });
        scripts.collect()
    })
}

/// The environment message's text, sent as a string or as one text block.
fn environment(request: &Value) -> &str {
    let content = &request["messages"][1]["content"];
    content
        .as_str()
        .unwrap_or_else(|| content[0]["text"].as_str().unwrap())
}

/// The lines of the environment's list of agent types, none without a list.
fn listed(request: &Value) -> Option<Vec<String>> {
    let environment = environment(request);
    let at = environment.find(HEADING)?;
    let lines = environment[at..].lines().skip(1);
    Some(
        lines
            .take_while(|line| line.starts_with("- "))
            .map(str::to_owned)
            .collect(),
    )
}

fn names(lines: &[String]) -> Vec<String> {
    let names = lines
        .iter()
        .map(|line| line[2..].split_once(':').unwrap().0);
    names.map(str::to_owned).collect()
}

/// A recorded list of names without the names this build does not have.
fn built(names: &Value) -> Vec<String> {
    let names = names.as_array().unwrap().iter();
    names
        .map(|name| name.as_str().unwrap().to_owned())
        .filter(|name| !NOT_BUILT.contains(&name.as_str()))
        .collect()
}

/// The names of the tools a request offers. The comparator sends an empty list where Ryuzi's
/// adapter leaves the member out (main-zero): both offer no tool.
fn tools_of(request: &Value) -> Vec<String> {
    let tools = request["tools"].as_array().cloned().unwrap_or_default();
    tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

fn instructions(request: &Value) -> &str {
    request["system"][2]["text"].as_str().unwrap()
}

/// The stream-json records on stdout.
fn records(run: &ToolRun) -> Vec<Value> {
    let lines = run.stdout().lines();
    lines
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn init(run: &ToolRun) -> Value {
    let records = records(run);
    let init = records.iter().find(|record| record["subtype"] == "init");
    init.expect("an init record").clone()
}

fn result(run: &ToolRun) -> Value {
    let records = records(run);
    let result = records.iter().find(|record| record["type"] == "result");
    result.expect("a result record").clone()
}

/// The tool result that a request's last message of the user has: what tool servers say of their
/// tools may follow that message.
fn last_answer(request: &Value) -> &Value {
    let mut messages = request["messages"].as_array().unwrap().iter();
    let user = messages.rfind(|message| message["role"] == "user");
    let mut blocks = user.unwrap()["content"].as_array().unwrap().iter();
    let answer = blocks.find(|block| block["type"] == "tool_result");
    answer.unwrap()
}

/// The text of the tool result that `request` carries last.
fn last_result(request: &Value) -> String {
    match &last_answer(request)["content"] {
        Value::String(text) => text.clone(),
        blocks => (blocks.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str())
            .collect(),
    }
}

/// A recorded text with the run's workspace in the place of `{ws}`.
fn in_workspace(text: &str, run: &ToolRun) -> String {
    text.replace('\\', std::path::MAIN_SEPARATOR_STR)
        .replace("{ws}", &run.dirs.workspace.to_string_lossy())
}

/// A recorded value whose texts name `workspace` in the place of `{ws}`.
fn with_workspace(value: &Value, workspace: &Path) -> Value {
    let workspace = json!(workspace.to_string_lossy()).to_string();
    let text = value.to_string();
    let text = if cfg!(windows) {
        text
    } else {
        text.replace(r"{ws}\\", "{ws}/")
    };
    let text = text.replace("{ws}", workspace.trim_matches('"'));
    serde_json::from_str(&text).unwrap()
}

/// AC1: a definition given as JSON is listed with its description and tools, its sub-agent gets
/// its prompt at the start of its instructions and only the tools that `tools` and
/// `disallowedTools` leave, and the stream's init and result name its type.
#[test]
fn a_json_definition_is_listed_and_runs_with_its_prompt_and_tools() {
    let case = case("def-json");
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 3);
    let (first, recorded_first) = (body(&run, 0), recorded(&case, 1));
    let listed = listed(&first).unwrap();
    assert_eq!(names(&listed), built(&recorded_first["agentTypes"]));
    for entry in recorded_first["agentEntries"].as_array().unwrap() {
        assert!(
            listed.contains(&entry.as_str().unwrap().to_owned()),
            "{entry}"
        );
    }
    let (child, recorded_child) = (body(&run, 1), recorded(&case, 2));
    assert_eq!(tools_of(&child), built(&recorded_child["toolsOffered"]));
    let definition: Value = serde_json::from_str(case["argv"][5].as_str().unwrap()).unwrap();
    let prompt = definition["reviewer"]["prompt"].as_str().unwrap();
    assert!(recorded_child["instructionOpens"]
        .as_str()
        .unwrap()
        .starts_with(prompt));
    assert!(instructions(&child).starts_with(&format!("{prompt}\n\n")));
    assert_eq!(
        child["messages"][0]["content"],
        recorded_child["firstMessage"]["string"]
    );
    let hand_back = last_result(&body(&run, 2));
    let recorded_back = &recorded(&case, 3)["toolResults"][0]["handBack"]["afterMarker"];
    assert!(hand_back.contains(&format!("\n{}", recorded_back[0].as_str().unwrap())));
    assert!(
        hand_back.contains("\nagentId: a"),
        "a definition's sub-agent has its ID"
    );
    // The init record's agents list is empty in every print launch of this build (F01's init
    // record); the recorded one names the definition among the types.
    let stream = &case["expect"]["stream"];
    assert!(built(&stream["init"]["agents"]).contains(&"reviewer".to_owned()));
    let stats = &result(&run)["subagent_stats"];
    for key in ["spawned", "requested", "started_in_background", "by_type"] {
        assert_eq!(stats[key], stream["result"]["subagent_stats"][key], "{key}");
    }
    assert_eq!(result(&run)["result"], stream["result"]["result"]);
}

/// AC2: the path of a file that holds the same JSON gives the same requests.
#[test]
fn a_definitions_file_gives_what_its_json_gives() {
    let json = case("def-json")["argv"][5].clone();
    let case = case("def-file");
    let file = case["files"]["agents.json"].as_str().unwrap();
    assert_eq!(
        file,
        json.as_str().unwrap(),
        "the file holds def-json's object"
    );
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 3);
    let first = body(&run, 0);
    let listed = listed(&first).unwrap();
    assert!(listed.contains(&"- reviewer: REVIEWER_DESC (Tools: Read, Grep)".to_owned()));
    let child = body(&run, 1);
    assert_eq!(tools_of(&child), ["Read", "Grep"]);
    assert!(instructions(&child)
        .starts_with("REVIEWER_PROMPT line one.\nREVIEWER_PROMPT line two.\n\n"));
}

/// AC2: a path that cannot be read, JSON that cannot be parsed, in the argument or in a file, and
/// a definition without a prompt end the launch with status 1, nothing on stdout, no request and
/// the recorded stderr.
#[test]
fn an_unreadable_or_invalid_definition_ends_the_launch_as_recorded() {
    for name in ["file-missing", "schema-bad", "json-bad", "file-bad"] {
        let case = case(name);
        let run = run(&case);
        let expect = &case["expect"];
        assert_eq!(run.code(), Some(1), "{name}");
        assert_eq!(run.stdout(), "", "{name}");
        assert!(run.requests.is_empty(), "{name}");
        let expected = in_workspace(expect["stderrUtf8"].as_str().unwrap(), &run);
        let stderr = run.stderr().replace("\r\n", "\n");
        assert_eq!(stderr, expected, "{name}");
    }
}

/// The main request of a conversation that runs as the agent of `case`: the prompt alone as its
/// instructions, only the agent's tools, the prompt as a plain string and no list of types.
fn assert_runs_as_recorded_agent(case: &Value, run: &ToolRun) {
    let name = case["name"].as_str().unwrap();
    assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
    assert_eq!(run.requests.len(), 1, "{name}");
    let (first, recorded) = (body(run, 0), recorded(case, 1));
    assert_eq!(
        instructions(&first),
        recorded["instructions"].as_str().unwrap(),
        "{name}"
    );
    assert_eq!(tools_of(&first), built(&recorded["toolsOffered"]), "{name}");
    assert_eq!(
        first["messages"][0]["content"], recorded["firstMessage"]["string"],
        "{name}"
    );
    assert_eq!(listed(&first), None, "{name}");
    let stream = &case["expect"]["stream"];
    assert_eq!(init(run)["tools"], stream["init"]["tools"], "{name}");
}

/// AC5: `--agent` runs the main conversation as the definition: its prompt whole is the
/// instructions, and only the tools its `tools` and `disallowedTools` leave are offered.
#[test]
fn the_agent_option_runs_the_main_conversation_as_the_definition() {
    let case = case("main-agent");
    let run = run(&case);
    assert_runs_as_recorded_agent(&case, &run);
    assert_eq!(body(&run, 0)["model"], recorded(&case, 1)["model"]);
}

/// AC6: the `agent` setting of the user's or the project's settings does what `--agent` does,
/// and `--agent` overrides it.
#[test]
fn the_agent_setting_selects_the_main_agent_and_the_option_overrides_it() {
    for name in ["set-user", "set-project", "set-override"] {
        let case = case(name);
        let run = run(&case);
        assert_runs_as_recorded_agent(&case, &run);
    }
}

/// AC6: an unknown `--agent` ends the launch as recorded, with the types this build lists; an
/// unknown setting is ignored.
#[test]
fn an_unknown_agent_option_ends_the_launch_and_an_unknown_setting_is_ignored() {
    let case_ = case("agent-unknown");
    let unknown = run(&case_);
    let run = unknown;
    assert_eq!(run.code(), Some(1));
    assert_eq!(run.stdout(), "");
    assert!(run.requests.is_empty());
    let expected = case_["expect"]["stderrUtf8"].as_str().unwrap();
    let expected = expected.replace("Available agents: claude, ", "Available agents: ");
    assert_eq!(run.stderr().replace("\r\n", "\n"), expected);
    let case_ = case("set-unknown");
    let run = self::run(&case_);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let (first, recorded) = (body(&run, 0), recorded(&case_, 1));
    assert_eq!(
        names(&listed(&first).unwrap()),
        built(&recorded["agentTypes"])
    );
    assert!(
        !instructions(&first).contains("REVIEWER_PROMPT"),
        "the Session's own instructions"
    );
}

/// Edge: a definition whose tools leave none runs the main conversation without tools, with no
/// refusal.
#[test]
fn a_main_agent_without_tools_runs_with_none() {
    let case = case("main-zero");
    let run = run(&case);
    assert_runs_as_recorded_agent(&case, &run);
    assert!(tools_of(&body(&run, 0)).is_empty());
}

/// AC8: a definition's model selects the main Model over the environment's, the family haiku as
/// the comparator's Model of it; its effort leaves the main request's effort as it is.
#[test]
fn a_definitions_model_selects_the_main_model() {
    let case = case("main-model");
    let definition: Value = serde_json::from_str(case["argv"][3].as_str().unwrap()).unwrap();
    let selected = definition["reviewer"]["model"].as_str().unwrap();
    assert_eq!(
        (selected, recorded(&case, 1)["model"].as_str().unwrap()),
        ("haiku", "claude-haiku-5-5")
    );
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let (first, recorded) = (body(&run, 0), recorded(&case, 1));
    assert_eq!(first["model"], recorded["model"]);
    assert_ne!(first["model"], MODEL, "the environment's Model is not used");
    assert_eq!(
        init(&run)["model"],
        case["expect"]["stream"]["init"]["model"]
    );
    let named = recorded["model"].as_str().unwrap();
    let option = ToolRun::new(
        &["-p", "Do the work.", "--model", named],
        &Setup::default(),
        |_| Vec::new(),
    );
    assert_eq!(first["model"], body(&option, 0)["model"]);
    assert_eq!(first["output_config"], body(&option, 0)["output_config"]);
    assert_eq!(
        instructions(&first),
        recorded["instructions"].as_str().unwrap()
    );
    // The same definition on the mock's Model, whose requests carry an effort: medium, as
    // recorded, not the definition's low.
    let mut on_target = definition.clone();
    on_target["reviewer"]["model"] = json!(MODEL);
    let on_target = on_target.to_string();
    let argv = [
        "-p",
        "Do the work.",
        "--agents",
        &on_target,
        "--agent",
        "reviewer",
    ];
    let main = ToolRun::new(&argv, &Setup::default(), |_| Vec::new());
    assert_eq!(body(&main, 0)["model"], MODEL);
    assert_eq!(
        body(&main, 0)["output_config"]["effort"],
        recorded["effort"],
        "effort low leaves the main request's effort"
    );
}

/// The text of an append option follows the agent's own instructions, whichever of `--agent` and
/// the `agent` setting names the agent (fixtures/background/bg-launch-values-piped.json,
/// agent-append, records that both reach the request; chunk-apeq4vjx.js, `dKs`, read from source,
/// has the order).
#[test]
fn an_appended_text_follows_the_main_agents_instructions() {
    let agents = json!({"reviewer": {"description": "D", "prompt": "REVIEWER_PROMPT"}});
    let agents = agents.to_string();
    let setting = Setup {
        settings: vec![("user", json!({"agent": "reviewer"}).to_string())],
        ..Setup::default()
    };
    let option = ["--agent", "reviewer"];
    for (named, setup) in [(&option[..], Setup::default()), (&[], setting)] {
        let argv = ["-p", "Do the work.", "--agents", &agents];
        let append = ["--append-system-prompt", "APPENDED_TEXT"];
        let argv = [&argv[..], named, &append].concat();
        let main = ToolRun::new(&argv, &setup, |_| Vec::new());
        assert_eq!(main.requests.len(), 1, "{named:?}: {}", main.stderr());
        assert_eq!(
            instructions(&body(&main, 0)),
            "REVIEWER_PROMPT\n\nAPPENDED_TEXT",
            "{named:?}"
        );
    }
}

/// In print mode a text that replaces the main prompt stands over the instructions of the main
/// agent as well, and an agent without instructions of its own leaves the main prompt; what the
/// append options give follows in each case, the file's text first (chunk-jweyq8hm.js, `GK`;
/// chunk-apeq4vjx.js, `dKs`; read from source, not measured).
#[test]
fn a_text_that_replaces_the_main_prompt_stands_over_the_main_agents_in_print_mode() {
    let setup = Setup {
        contents: vec![
            (
                "ws/.ryuzi/agents/reviewer.md".into(),
                "---\nname: reviewer\ndescription: D\n---\nREVIEWER_PROMPT\n".into(),
            ),
            (
                "ws/.ryuzi/agents/blank.md".into(),
                "---\nname: blank\ndescription: D\n---\n".into(),
            ),
            ("ws/append.txt".into(), "APPENDED_FILE\n".into()),
        ],
        ..Setup::default()
    };
    let sent = |agent: &[&str], more: &[&str]| {
        let append = ["--append-system-prompt-file", "append.txt"];
        let argv = [&["-p", "Do the work."][..], agent, more, &append].concat();
        let main = ToolRun::new(&argv, &setup, |_| Vec::new());
        assert_eq!(main.requests.len(), 1, "{argv:?}: {}", main.stderr());
        instructions(&body(&main, 0)).to_owned()
    };
    let reviewer = ["--agent", "reviewer"];
    let text = ["--append-system-prompt", "APPENDED_TEXT"];
    assert_eq!(
        sent(&reviewer, &text),
        "REVIEWER_PROMPT\n\nAPPENDED_FILE\n\nAPPENDED_TEXT"
    );
    let replaced = sent(&reviewer, &["--system-prompt", "REPLACED"]);
    assert_eq!(replaced, "REPLACED\n\nAPPENDED_FILE\n");
    let blank = ["--agent", "blank"];
    assert_eq!(sent(&blank, &[]), sent(&[], &[]));
    let replaced = sent(&blank, &["--system-prompt", "REPLACED"]);
    assert_eq!(replaced, "REPLACED\n\nAPPENDED_FILE\n");
}

/// Edge: a definition replaces a built-in type and a file agent of its name, in the list and in
/// a call.
#[test]
fn a_definition_replaces_a_built_in_type_and_a_file_agent_of_its_name() {
    for (name, kind) in [("clash-builtin", "Explore"), ("clash-file", "probe-agent")] {
        let case = case(name);
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let listed = listed(&body(&run, 0)).unwrap();
        let entry = format!("- {kind}: REVIEWER_DESC (Tools: Read, Grep)");
        assert_eq!(
            recorded(&case, 1)["agentEntries"][0].as_str().unwrap(),
            entry
        );
        assert!(listed.contains(&entry), "{name}");
        assert_eq!(
            listed
                .iter()
                .filter(|line| line.starts_with(&format!("- {kind}:")))
                .count(),
            1
        );
        let child = body(&run, 1);
        assert_eq!(
            tools_of(&child),
            built(&recorded(&case, 2)["toolsOffered"]),
            "{name}"
        );
        assert!(
            instructions(&child).starts_with("REVIEWER_PROMPT line one."),
            "{name}"
        );
    }
}

/// AC4: a definition's isolation and background members act as the call's: worktree isolation
/// outside a git repository refuses the call, and background launches the sub-agent in the
/// background although the call asks for the foreground.
#[test]
fn a_definitions_isolation_and_background_act_as_the_calls() {
    let case_ = case("m-isolation");
    let isolated = run(&case_);
    let run = isolated;
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 2, "no sub-agent request");
    let refusal = last_result(&body(&run, 1));
    assert!(refusal.contains("isolation \"worktree\""), "{refusal}");
    let case_ = case("m-background");
    // The main follow-up and the sub-agent's request go out together, in either order. Each
    // takes the reply the recording gave it (CHILD_DONE_05 the follow-up, MAIN_DONE_05 the
    // sub-agent) by what it holds, and the sub-agent's waits until the main Turn has ended, as
    // recorded: its end is told in a request of its own.
    const LAUNCHED: &str = "Async agent launched successfully.";
    let routes = [
        String::new(),
        format!("@match {LAUNCHED}"),
        format!("@unless {LAUNCHED}\n@hold {{gates}}/waiting"),
    ];
    let routes: Vec<&str> = routes.iter().map(String::as_str).collect();
    let run = run_routed(&case_, setup(&case_), &routes[..]);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 4);
    let follow_up = (1..run.requests.len())
        .find(|at| run.requests[*at]["bodyUtf8"].str().contains(LAUNCHED))
        .unwrap();
    let launched = last_result(&body(&run, follow_up));
    assert!(
        launched.starts_with("Async agent launched successfully."),
        "{launched}"
    );
    let stats = &result(&run)["subagent_stats"];
    let recorded = &case_["expect"]["stream"]["result"]["subagent_stats"];
    for key in ["requested", "started_in_background"] {
        assert_eq!(stats[key], recorded[key], "{key}");
    }
}

/// A color changes neither the recorded child request nor its foreground launch.
#[test]
fn color_leaves_the_child_request_unchanged() {
    let plain = case("def-json");
    let colored = case("m-color");
    for key in ["toolsOffered", "firstMessage", "instructionOpens"] {
        assert_eq!(recorded(&colored, 2)[key], recorded(&plain, 2)[key]);
    }
    let run = run(&colored);
    assert_eq!(run.requests.len(), 3);
    assert_eq!(child_request(&run), child_request(&self::run(&plain)));
    assert_eq!(
        result(&run)["subagent_stats"]["started_in_background"],
        colored["expect"]["stream"]["result"]["subagent_stats"]["started_in_background"]
    );
}

/// def-json's case with `members` added to its definition and `extra` after its argv.
fn def_json_with(members: Value, extra: &[&str]) -> Value {
    let mut case = case("def-json");
    let mut definition: Value = serde_json::from_str(case["argv"][5].as_str().unwrap()).unwrap();
    for (member, value) in members.as_object().unwrap() {
        definition["reviewer"][member] = value.clone();
    }
    case["argv"][5] = Value::String(definition.to_string());
    let argv = case["argv"].as_array_mut().unwrap();
    argv.extend(extra.iter().map(|arg| Value::String((*arg).to_owned())));
    case
}

/// The error flag of the tool result that `request` carries last.
fn last_result_flag(request: &Value) -> bool {
    last_answer(request)["is_error"] == true
}

/// Ruling 05 (AC4): a definition that has a hook (m-hooks) is not started until Ryuzi runs hooks:
/// the Agent call is refused and no sub-agent request is sent. The refusal is Ryuzi's own
/// wording, compared by the facts it carries: the type, the member, that it is not supported yet,
/// and that the member can be taken out of the definition. The mode and the skills a definition
/// sets beside its hook, which Ryuzi applies, change nothing in it.
#[test]
fn a_definition_with_a_hook_is_refused_whatever_else_it_sets() {
    let hooks = case("m-hooks");
    let definition: Value = serde_json::from_str(hooks["argv"][5].as_str().unwrap()).unwrap();
    let mut all = def_json_with(
        json!({
            "hooks": definition["reviewer"]["hooks"],
            "permissionMode": "acceptEdits",
            "skills": ["probe-skill"],
        }),
        &[],
    );
    all["files"] = case("m2-skills")["files"].clone();
    let mut refusals = Vec::new();
    for (name, case) in [("m-hooks", hooks), ("all three members", all)] {
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 2, "{name}: no sub-agent request");
        let main = body(&run, 1);
        let refusal = last_result(&main);
        assert!(last_result_flag(&main), "{name}: {refusal}");
        let first = refusal.split(". ").next().unwrap();
        assert!(first.contains("'reviewer'"), "{name}: {refusal}");
        assert!(first.contains("sets hooks"), "{name}: {refusal}");
        assert!(first.contains("not supported yet"), "{name}: {refusal}");
        assert!(
            refusal.contains("Take hooks out of the definition"),
            "{name}: {refusal}"
        );
        assert_eq!(result(&run)["subagent_stats"]["spawned"], 0, "{name}");
        refusals.push(refusal);
    }
    assert_eq!(refusals[0], refusals[1]);
}

/// The m2 case `name` with the queue its recording leaves out: def-json's Agent call, the calls
/// `calls` of the sub-agent, its final message and the main conversation's.
fn queued(name: &str, calls: &[Value]) -> Value {
    let mut queue = case("def-json")["queue"].as_array().unwrap().clone();
    let calls = calls.iter().map(|call| json!({ "queuedToolUse": call }));
    queue.splice(1..1, calls);
    let mut case = case(name);
    case["queue"] = Value::Array(queue);
    case
}

/// The Write call of the m2 cases, as the denial of m2-write-base names it.
fn recorded_write() -> Value {
    let base = case("m2-write-base");
    let denied = &base["expect"]["stream"]["result"]["permission_denials"][0];
    json!({
        "id": denied["tool_use_id"],
        "name": denied["tool_name"],
        "input": denied["tool_input"],
    })
}

/// The kinds of the stream's records as the recording names them.
fn kinds(run: &ToolRun) -> Vec<String> {
    let records = records(run);
    let kinds = records.iter().map(|record| {
        let kind = record["type"].as_str().unwrap();
        match (record["subtype"].as_str(), &record["parent_tool_use_id"]) {
            (Some(subtype), _) => format!("{kind}/{subtype}"),
            (None, Value::String(_)) => format!("{kind} (sub-agent)"),
            (None, _) => kind.to_owned(),
        }
    });
    kinds.collect()
}

/// Ticket 76 (AC1): the sub-agent of a definition runs in the permission mode it names. With
/// acceptEdits its Write runs (m2-permissionMode); without the member, in the Session's default
/// mode, the same Write is refused (m2-write-base).
#[test]
fn a_definitions_mode_decides_whether_its_sub_agent_writes() {
    for name in ["m2-write-base", "m2-permissionMode"] {
        let case = queued(name, &[recorded_write()]);
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 4, "{name}");
        assert_eq!(
            body(&run, 1)["messages"][0]["content"],
            recorded(&case, 2)["firstMessage"]["string"],
            "{name}"
        );
        let after = body(&run, 2);
        let recorded = &recorded(&case, 3)["toolResults"][0];
        let text = in_workspace(recorded["text"].as_str().unwrap(), &run);
        assert_eq!(
            last_result(&after),
            text.replace("Claude requested", "Ryuzi requested"),
            "{name}"
        );
        let refused = recorded["is_error"].as_bool().unwrap();
        assert_eq!(last_result_flag(&after), refused, "{name}");
        let written = std::fs::read_to_string(run.dirs.workspace.join("w.txt")).ok();
        assert_eq!(written.as_deref(), (!refused).then_some("W05\n"), "{name}");
        let stream = &case["expect"]["stream"];
        let denials = &stream["result"]["permission_denials"];
        assert_eq!(
            result(&run)["permission_denials"],
            with_workspace(denials, &run.dirs.workspace),
            "{name}"
        );
        let stats = &result(&run)["subagent_stats"];
        for (key, value) in stream["result"]["subagent_stats"].as_object().unwrap() {
            assert_eq!(&stats[key], value, "{name}: {key}");
        }
    }
}

/// Ticket 76 (AC1): the sub-agent of a definition that names plan runs in a Session in the
/// default mode, with the request it sends without the member (m-permissionMode).
#[test]
fn a_definition_in_plan_mode_sends_the_request_of_one_without_a_mode() {
    let planning = case("m-permissionMode");
    let run = run(&planning);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 3);
    let without = self::run(&case("def-json"));
    assert_eq!(child_request(&run), child_request(&without));
    assert!(last_result(&body(&run, 2)).contains("\n  CHILD_DONE_05"));
    let stream = &planning["expect"]["stream"];
    assert_eq!(json!(kinds(&run)), stream["records"]);
}

/// Ticket 76 (AC2): a deny rule of the Session holds in the mode a definition names, also when
/// that mode alone would let the call run.
#[test]
fn a_deny_rule_holds_in_a_definitions_mode() {
    let mut case = queued("m2-permissionMode", &[recorded_write()]);
    let rules = json!({"permissions": {"deny": ["Edit(w.txt)"]}});
    case["files"][".claude/settings.json"] = json!(rules.to_string());
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 4);
    let after = body(&run, 2);
    assert!(last_result_flag(&after), "{}", last_result(&after));
    assert!(!run.dirs.workspace.join("w.txt").exists());
    let denials = result(&run)["permission_denials"].clone();
    assert_eq!(denials.as_array().unwrap().len(), 1, "{denials}");
}

/// Ruling 05: a definition whose permissionMode is the mode the sub-agent runs in anyway runs.
#[test]
fn a_definition_whose_mode_is_the_mode_in_force_runs() {
    for (mode, extra) in [
        ("default", &[][..]),
        ("acceptEdits", &["--permission-mode", "acceptEdits"][..]),
    ] {
        let case = def_json_with(json!({ "permissionMode": mode }), extra);
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{mode}: {}", run.stderr());
        assert_eq!(
            run.requests.len(),
            3,
            "{mode}: the sub-agent's request is sent"
        );
        assert!(instructions(&body(&run, 1)).starts_with("REVIEWER_PROMPT line one."));
        let hand_back = last_result(&body(&run, 2));
        assert!(
            hand_back.contains("\n  CHILD_DONE_05"),
            "{mode}: {hand_back}"
        );
    }
}

/// The parts of a sub-agent's request that its definition shapes, with the run's folders named
/// alike.
fn child_request(run: &ToolRun) -> Value {
    let child = body(run, 1);
    let parts = json!({
        "system": child["system"],
        "messages": child["messages"],
        "tools": child["tools"],
    });
    let root = run.dirs.harness().to_string_lossy().replace('\\', "\\\\");
    serde_json::from_str(&parts.to_string().replace(&root, "{root}")).unwrap()
}

/// A name among a definition's mcpServers that is no server of the Session is left out without a
/// refusal, and so is one among its skills that is no skill, as recorded (m-mcpServers and
/// m-skills): the sub-agent's request is the one the definition without the member gives
/// (def-json).
#[test]
fn an_unknown_skill_and_tool_servers_leave_the_sub_agents_request_as_it_is_without_them() {
    let without = run(&case("def-json"));
    let expected = child_request(&without);
    for name in ["m-skills", "m-mcpServers"] {
        let run = run(&case(name));
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 3, "{name}");
        assert_eq!(child_request(&run), expected, "{name}");
    }
}

/// The texts of the blocks of the sub-agent's first message, or its one text.
fn first_blocks(run: &ToolRun) -> Vec<String> {
    match &body(run, 1)["messages"][0]["content"] {
        Value::String(text) => vec![text.clone()],
        blocks => (blocks.as_array().unwrap().iter())
            .map(|block| block["text"].as_str().unwrap().to_owned())
            .collect(),
    }
}

/// The recorded blocks of the sub-agent's first message in `run`, whose skills are in Ryuzi's
/// folder (ADR 0005).
fn recorded_blocks(case: &Value, run: &ToolRun) -> Vec<String> {
    let blocks = recorded(case, 2)["firstMessage"]["blocks"].as_array();
    let texts = blocks.unwrap().iter().map(|block| {
        let text = block["text"].as_str().unwrap();
        in_workspace(&text.replace(".claude", ".ryuzi"), run)
    });
    texts.collect()
}

/// Ticket 76 (AC3): the sub-agent of a definition with a skill gets the skill's tags and its body
/// after its prompt, in its first message (m2-skills).
#[test]
fn a_definitions_skill_follows_the_sub_agents_prompt() {
    let case = queued("m2-skills", &[]);
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 3);
    assert_eq!(first_blocks(&run), recorded_blocks(&case, &run));
    let (child, recorded) = (body(&run, 1), recorded(&case, 2));
    assert_eq!(tools_of(&child), built(&recorded["toolsOffered"]));
    let messages = child["messages"].as_array().unwrap();
    let roles: Vec<&Value> = messages.iter().map(|message| &message["role"]).collect();
    assert_eq!(json!(roles), recorded["roles"]);
    let stream = &case["expect"]["stream"];
    assert_eq!(json!(kinds(&run)), stream["records"]);
}

/// Ticket 76 (AC3): each skill comes once, in the order of the member, and a name whose skill the
/// Model cannot load is left out: no skill has it, only the person can start it (read from
/// source: chunk-4zpg8dzx.js, chunk-wgycgjk1.js), or a rule of the Session denies it.
#[test]
fn a_definitions_skills_come_once_each_and_only_those_the_model_can_load() {
    let mut case = queued("m2-skills", &[]);
    let files = &mut case["files"];
    for (name, front) in [
        ("second", ""),
        ("manual", "disable-model-invocation: true\n"),
        ("denied", ""),
    ] {
        let text = format!("---\nname: {name}\ndescription: DESC\n{front}---\n{name} BODY\n");
        files[format!(".claude/skills/{name}/SKILL.md")] = json!(text);
    }
    let rules = json!({"permissions": {"deny": ["Skill(denied)"]}});
    files[".claude/settings.json"] = json!(rules.to_string());
    let mut definition: Value =
        serde_json::from_str(files["agents.json"].as_str().unwrap()).unwrap();
    definition["reviewer"]["skills"] = json!([
        "second",
        "nosuch-skill",
        "manual",
        "denied",
        "second",
        "probe-skill"
    ]);
    files["agents.json"] = json!(definition.to_string());
    let run = run(&case);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 3);
    let recorded = recorded_blocks(&case, &run);
    let second = |text: &str| {
        let text = text.replace("PROBE_SKILL_BODY", "second BODY");
        text.replace("probe-skill", "second")
    };
    let expected = [
        recorded[0].clone(),
        second(&recorded[1]),
        format!("{}\n", second(&recorded[2])),
        recorded[1].clone(),
        recorded[2].clone(),
    ];
    assert_eq!(first_blocks(&run), expected);
}

/// A type named Explore that a definition gives hands back its final message alone, as the
/// built-in Explore does (clash-builtin: the hand-back has no agentId and no usage line), while
/// a definition of another name hands back its ID and usage (clash-file).
#[test]
fn a_definition_named_explore_hands_back_its_final_message_alone() {
    for name in ["clash-builtin", "clash-file"] {
        let case = case(name);
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let hand_back = last_result(&body(&run, 2));
        let recorded = &recorded(&case, 3)["toolResults"][0]["handBack"]["afterMarker"];
        let recorded = recorded.as_array().unwrap();
        assert_eq!(
            hand_back.lines().count(),
            1 + recorded.len(),
            "{name}: {hand_back}"
        );
        assert!(
            hand_back.ends_with(&format!("\n{}", recorded[0].as_str().unwrap()))
                || recorded.len() > 1,
            "{name}: {hand_back}"
        );
        assert_eq!(
            hand_back.contains("\nagentId: "),
            recorded.len() > 1,
            "{name}"
        );
    }
}

#[test]
fn empty_hooks_allow_a_child() {
    let allowed = run(&def_json_with(json!({"hooks": {}}), &[]));
    assert_eq!(allowed.requests.len(), 3);
    assert!(instructions(&body(&allowed, 1)).starts_with("REVIEWER_PROMPT"));
}

#[test]
fn neither_the_main_agent_nor_a_file_of_the_same_name_bypasses_a_guard() {
    let guarded = case("m-hooks");
    let definition: Value = serde_json::from_str(guarded["argv"][5].as_str().unwrap()).unwrap();
    for main in [false, true] {
        let mut members = json!({"hooks": definition["reviewer"]["hooks"]});
        let mut case = if main {
            members["tools"] = json!(["Agent", "Read"]);
            def_json_with(members, &["--agent", "reviewer"])
        } else {
            def_json_with(members, &[])
        };
        if !main {
            case["files"] = json!({
                ".claude/agents/reviewer.md": "---\nname: reviewer\ndescription: File\n---\nFile prompt\n"
            });
        }
        let run = run(&case);
        assert_eq!(run.requests.len(), 2, "main={main}");
        if main {
            assert!(tools_of(&body(&run, 0)).contains(&"Agent".to_owned()));
        }
        let reply = body(&run, 1);
        assert!(last_result_flag(&reply));
        let refusal = last_result(&reply);
        assert!(
            refusal.contains("'reviewer'") && refusal.contains("hooks"),
            "{refusal}"
        );
        assert_eq!(result(&run)["subagent_stats"]["spawned"], 0);
    }
}

/// A case of fixtures/background/agent-mcp-servers-print.json: the MCP servers a sub-agent is
/// given. Its servers serve `echo` and `second`, as those of [`with_servers`] do.
fn server_case(name: &str) -> Value {
    let file = common::fixture("background/agent-mcp-servers-print.json").to_text();
    let recording: Value = serde_json::from_str(&file).unwrap();
    let mut cases = recording["cases"].as_array().unwrap().iter();
    let found = cases.find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The markers of a case's servers that serve.
const MARKERS: [&str; 4] = ["PROBE", "SESSION", "SLOW", "OTHER"];

/// A recorded value with the test suite's server in the place of each `{server MARKER mode}`. Its
/// instructions are the recorded INSTRUCTIONS_MARKER, its log is `<marker>.jsonl` in the Workspace.
fn with_servers(value: &Value, root: &Path) -> Value {
    match value {
        Value::String(text) if text.starts_with("{server ") => {
            let mut words = text["{server ".len()..text.len() - 1].split(' ');
            let marker = words.next().unwrap();
            let says = format!("INSTRUCTIONS_{marker}");
            let mut options = vec!["--list-names", "echo,second"];
            match words.next() {
                None => options.extend(["--instructions", &says]),
                Some("slow") => options.extend(["--delay-list", "--instructions", &says]),
                Some("silent") => {}
                Some("readonly") => options.extend(["--read-only", "--instructions", &says]),
                // An option the server does not know ends it at once.
                Some("exit") => options.push("--exit"),
                Some(mode) => panic!("no mode {mode}"),
            }
            mcp::server(&root.join("workspace"), marker, &options)
        }
        Value::Object(members) => {
            let mut whole = serde_json::Map::new();
            for (name, member) in members {
                match (name.as_str(), with_servers(member, root)) {
                    ("server", Value::Object(server)) => whole.extend(server),
                    (_, member) => drop(whole.insert(name.clone(), member)),
                }
            }
            Value::Object(whole)
        }
        Value::Array(items) => items.iter().map(|item| with_servers(item, root)).collect(),
        other => other.clone(),
    }
}

/// The prompt of a run of [`serve`]: the main conversation's requests alone hold it.
const TASK: &str = "Do the work.";
/// What the requests of the sub-agent of an [`agent_call`] hold.
const CHILD_TASK: &str = "Review CHILD_TASK.";

/// The Agent call of the recording's main conversation.
fn agent_call(id: &str, agent: &str, background: bool) -> String {
    let input = json!({
        "description": "Review it",
        "prompt": CHILD_TASK,
        "subagent_type": agent,
        "run_in_background": background,
    });
    tool_use_script(&format!("msg_{id}"), id, "Agent", &input.to_string())
}

fn call(id: &str, tool: &str, input: Value) -> String {
    tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string())
}

/// `script` for a request of the sub-agent whose `prompt` it holds, or for one of the main
/// conversation: two of them can arrive in either order.
fn of_agent(prompt: &str, script: &str) -> String {
    format!("@unless {TASK}\n@match {prompt}\n\n{script}")
}

fn of_main(script: &str) -> String {
    format!("@match {TASK}\n\n{script}")
}

/// The calls that gave the results a case records of its sub-agent.
fn recorded_calls(case: &Value) -> Vec<String> {
    let results = case["sub-agent"]["results"]
        .as_array()
        .into_iter()
        .flatten();
    let calls = results.enumerate().map(|(index, result)| {
        let tool = result["tool"].as_str().unwrap();
        let input = match tool {
            "ToolSearch" => json!({"query": "select:mcp__probe__echo"}),
            _ => json!({"text": "hello"}),
        };
        call(&format!("toolu_child_{index}"), tool, input)
    });
    calls.collect()
}

/// Runs a case in the Session it gives, against `scripts`.
fn serve(case: &Value, trusted: bool, scripts: &[String]) -> ToolRun {
    let given = &case["given"];
    let mut settings = given["localSettings"].clone();
    if let Some(rules) = given.get("permissions") {
        settings["permissions"] = rules.clone();
    }
    let mut setup = Setup {
        // The user's servers are in the file that holds the trust, written with it below.
        trusted: trusted && given.get("userServers").is_none(),
        ..Setup::default()
    };
    if !settings.is_null() {
        setup.settings.push(("local", settings.to_string()));
    }
    ToolRun::new_with_argv(
        |root| {
            let agents = with_servers(&given["agents"], root).to_string();
            let mut argv = ["-p", TASK, "--model", MODEL, "--agents", &agents]
                .map(str::to_owned)
                .to_vec();
            argv.extend(["--output-format", "stream-json", "--verbose"].map(str::to_owned));
            let servers = |servers: &Value| {
                let servers = with_servers(servers, root);
                json!({ "mcpServers": servers }).to_string()
            };
            if let Some(file) = given.get("projectFile") {
                fs::write(root.join("workspace/.mcp.json"), servers(file)).unwrap();
            }
            if let Some(user) = given.get("userServers") {
                let workspace = root.join("workspace").display().to_string();
                let trust = json!({ "hasTrustDialogAccepted": trusted });
                let state = json!({
                    "projects": { workspace.replace('\\', "/"): trust },
                    "mcpServers": with_servers(user, root),
                });
                fs::write(root.join("config/.ryuzi.json"), state.to_string()).unwrap();
            }
            if let Some(config) = given.get("mcpConfig") {
                let path = root.join("mcp-config.json");
                fs::write(&path, servers(config)).unwrap();
                argv.extend(["--mcp-config".to_owned(), path.display().to_string()]);
            }
            let more = given["argv"].as_array().into_iter().flatten();
            argv.extend(more.map(|arg| arg.as_str().unwrap().to_owned()));
            argv
        },
        &setup,
        |_| scripts.to_vec(),
    )
}

/// The tools a request offers as the recording gives them: all of a few, else the servers',
/// ToolSearch and WebFetch alone.
fn offers(request: &Value) -> Value {
    let mut offered = tools_of(request);
    if offered.len() > 6 {
        let shown =
            |tool: &str| tool.starts_with("mcp__") || ["ToolSearch", "WebFetch"].contains(&tool);
        offered.retain(|tool| shown(tool));
    }
    let mut offers = json!({ "offered": offered });
    let environment = environment(request);
    if let Some(at) = environment.find("deferred tools are") {
        let names = environment[at..].lines();
        let names: Vec<&str> = names.filter(|line| line.starts_with("mcp__")).collect();
        if !names.is_empty() {
            offers["deferred"] = json!(names);
        }
    }
    offers
}

/// A recorded request's offer without the tools this build does not have.
fn recorded_offer(recorded: &Value) -> Value {
    let mut offer = recorded.clone();
    offer["offered"] = json!(built(&recorded["offered"]));
    offer
}

/// What a refusal in dontAsk mode says before the advice to the Model, which is Ryuzi's own
/// (ADR 0025).
const DONT_ASK: &str = "because Ryuzi is running in don't ask mode.";

/// A recorded result in Ryuzi's name, answered by the test suite's server.
fn recorded_result(result: &Value) -> String {
    let text = result["text"].as_str().unwrap();
    let text = match text.strip_prefix("ANSWER:") {
        Some(answer) => format!("echo: {}", answer.rsplit(':').next().unwrap()),
        None => text.to_owned(),
    };
    let text = text
        .replace("Claude Code", "Ryuzi")
        .replace("Claude", "Ryuzi");
    without_advice(&text).to_owned()
}

fn without_advice(result: &str) -> &str {
    let end = result.find(DONT_ASK).map(|at| at + DONT_ASK.len());
    &result[..end.unwrap_or(result.len())]
}

/// Runs a recorded case and compares every request of its sub-agent: the tools it offers, those
/// it names as deferred, what its servers say of their tools, and the results of its calls. The
/// Agent call of `agent` waits for it, except in the cases named background.
fn assert_served(name: &str, agent: &str) -> ToolRun {
    let case = server_case(name);
    let background = name.contains("background");
    let mut scripts = vec![of_main(&agent_call("toolu_main", agent, background))];
    let own = recorded_calls(&case).into_iter();
    let own = own.chain([text_script("msg_child", "CHILD_DONE")]);
    scripts.extend(own.map(|script| of_agent(CHILD_TASK, &script)));
    scripts.push(of_main(&text_script("msg_done", "MAIN_DONE")));
    let run = serve(&case, true, &scripts);
    assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
    assert_eq!(run.stderr(), "", "{name}");
    let requests = (0..run.requests.len()).map(|n| body(&run, n));
    let requests: Vec<Value> = requests
        .filter(|request| !request.to_string().contains(TASK))
        .collect();
    let child = &case["sub-agent"];
    let results = child["results"].as_array().unwrap();
    assert_eq!(requests.len(), results.len() + 1, "{name}");
    assert_eq!(
        offers(&requests[0]),
        recorded_offer(&child["first"]),
        "{name}"
    );
    if let Some(last) = child.get("last") {
        let request = requests.last().unwrap();
        assert_eq!(offers(request), recorded_offer(last), "{name}");
    }
    for (result, request) in results.iter().zip(&requests[1..]) {
        if result.get("text").is_some() {
            let given = last_result(request);
            assert_eq!(without_advice(&given), recorded_result(result), "{name}");
        }
        assert_eq!(
            last_result_flag(request),
            result["isError"] == true,
            "{name}"
        );
    }
    for marker in MARKERS {
        let says = format!("INSTRUCTIONS_{marker}");
        let told = &child["instructions"];
        let since = told.get(marker).and(told["request"].as_u64());
        for (request, number) in requests.iter().zip(1..) {
            let times = request.to_string().matches(&says).count();
            let recorded = since.is_some_and(|since| since <= number);
            assert_eq!(times, usize::from(recorded), "{name} {says} {number}");
        }
    }
    let denied: Vec<Value> = (records(&run).last().unwrap()["permission_denials"].as_array())
        .into_iter()
        .flatten()
        .map(|denial| denial["tool_name"].clone())
        .collect();
    let recorded = case.get("denials").cloned().unwrap_or(json!([]));
    assert_eq!(json!(denied), recorded, "{name}");
    assert_received(&case, &run);
    run
}

/// The processes of a case's servers were as many as recorded and were sent the same requests.
/// Those that end at once keep no log.
fn assert_received(case: &Value, run: &ToolRun) {
    let processes = case["processes"].as_array().unwrap();
    for marker in MARKERS {
        let recorded: Vec<&Value> = (processes.iter())
            .filter(|process| process["marker"] == marker && process["received"] != json!([]))
            .map(|process| &process["received"])
            .collect();
        let received = received(run, marker).unwrap_or_default();
        assert_eq!(
            json!(received),
            json!(recorded),
            "{} {marker}",
            case["name"]
        );
    }
}

/// The methods the server `marker` was sent, each process of it a list; None where it never ran.
fn received(run: &ToolRun, marker: &str) -> Option<Vec<Vec<String>>> {
    let log = fs::read_to_string(run.dirs.workspace.join(format!("{marker}.jsonl"))).ok()?;
    let mut processes: Vec<Vec<String>> = Vec::new();
    for line in log.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        match entry["type"].as_str().unwrap() {
            "start" => processes.push(Vec::new()),
            "in" => {
                let method = entry["msg"]["method"].as_str().unwrap().to_owned();
                processes.last_mut().unwrap().push(method);
            }
            _ => {}
        }
    }
    Some(processes)
}

/// Ticket 77 (AC2): the tools of a definition's own server follow the tools of its list, not
/// deferred and unnamed there (m2-mcpServers of agent-options-print.json), and a call reaches the
/// server, which no request of the main conversation offers.
#[test]
fn a_definitions_own_server_follows_its_declared_tools_and_answers_a_call() {
    let recorded = recorded(&case("m2-mcpServers"), 2)["toolsOffered"].clone();
    let mut server = server_case("inline-call");
    server["given"]["agents"]["reviewer"]["tools"] = json!(["Read", "Write"]);
    let run = serve(
        &server,
        true,
        &[
            agent_call("toolu_main", "reviewer", false),
            call("toolu_e", "mcp__probe__echo", json!({"text": "hello"})),
            text_script("msg_child", "CHILD_DONE"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(
        tools_of(&body(&run, 1)),
        ["Read", "Write", "mcp__probe__echo", "mcp__probe__second"]
    );
    assert_eq!(
        built(&recorded),
        ["Read", "Write", "mcp__probe05__echo"],
        "as recorded, for a server with one tool"
    );
    assert_eq!(last_result(&body(&run, 2)), "echo: hello");
    let calls = received(&run, "PROBE").unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].last().unwrap(), "tools/call");
    for main in [0, 3] {
        let request = body(&run, main).to_string();
        assert!(!request.contains("mcp__probe__second"), "request {main}");
    }
    assert_eq!(init(&run)["mcp_servers"], json!([]));
}

/// Ticket 77 (AC2): the servers of one definition start together and are offered in its order, a
/// definition without a list finds them by ToolSearch, one whose list names no tool runs with
/// them alone, and a declaration may hold members Ryuzi does not know.
#[test]
fn a_definitions_own_servers_are_offered_as_recorded() {
    for name in [
        "inline-call",
        "inline-two",
        "inline-all",
        "inline-zero",
        "inline-strict",
        "schema-extra",
        "schema-name",
        "schema-empty-list",
        "schema-empty-entry",
        "schema-two-keys",
    ] {
        assert_served(name, "reviewer");
    }
}

/// Ticket 77 (AC3): a server of the project or of the user that a definition names is offered
/// after its declared tools and answers on the Session's own connection. A name gives nothing,
/// without a word, for a `--mcp-config` server, for a project server the settings disable, and
/// beside `--strict-mcp-config`, which starts none of the project's.
#[test]
fn a_server_a_definition_names_is_offered_on_the_sessions_connection() {
    for name in [
        "named-project",
        "named-user",
        "named-project-pending",
        "named-project-inline",
        "named-project-unapproved",
        "named-project-strict",
        "named-config",
        "named-config-strict",
    ] {
        assert_served(name, "reviewer");
    }
}

/// Ticket 77 (AC3): a sub-agent of a type without a tools list finds the tools of the Session's
/// servers by ToolSearch, whatever type it is; one whose list does not name them has none, and
/// `disallowedTools`, by the tool's or the server's name, and the Session's deny rules take them
/// away. Beside an own server of the same name it calls the Session's, or its own where its list
/// leaves the Session's out, and is told what its own says of the tools, if that says anything
/// (inline-same-name).
#[test]
fn a_sub_agent_without_a_list_has_the_sessions_servers() {
    for (name, agent) in [
        ("session-general", "general-purpose"),
        ("session-explore", "Explore"),
        ("session-all", "reviewer"),
        ("session-ask", "reviewer"),
        ("session-narrow", "reviewer"),
        ("session-disallowed", "reviewer"),
        ("session-disallowed-star", "reviewer"),
        ("session-deny", "reviewer"),
        ("inline-same-name", "reviewer"),
        ("inline-same-name-silent", "reviewer"),
        ("inline-same-name-listed", "reviewer"),
    ] {
        assert_served(name, agent);
    }
}

/// An entry of a type's tools list that names a server's tool gives that tool, and the server's
/// name or its star gives all of them, in the place of the entry and not deferred.
#[test]
fn a_tools_list_that_names_a_servers_tools_gives_them() {
    for name in [
        "session-listed",
        "session-listed-server",
        "session-listed-star",
    ] {
        assert_served(name, "reviewer");
    }
}

/// session-main-listed: `--agent` narrows the main conversation alone. A sub-agent it starts has
/// the Session's whole set, the servers' tools and Ryuzi's own.
#[test]
fn a_sub_agent_of_a_narrowed_main_conversation_has_the_sessions_tools() {
    let run = assert_served("session-main-listed", "general-purpose");
    assert_eq!(tools_of(&body(&run, 0)), ["Agent", "Read"]);
    let offered = tools_of(&body(&run, 1));
    for tool in ["Bash", "Edit", "Write"] {
        assert!(offered.iter().any(|name| name == tool), "{offered:?}");
    }
}

/// session-nested-disallowed: what a type's `disallowedTools` keeps from a sub-agent, one of
/// Ryuzi's own tools or a server, the sub-agent it starts has again.
#[test]
fn an_inner_sub_agent_has_what_the_outer_ones_definition_disallows() {
    let case = server_case("session-nested-disallowed");
    let load = json!({"query": "select:WebFetch,mcp__probe__echo"});
    let run = serve(
        &case,
        true,
        &[
            agent_call("toolu_main", "reviewer", false),
            agent_call("toolu_inner", "inner", false),
            call("toolu_load", "ToolSearch", load),
            call("toolu_e", "mcp__probe__echo", json!({"text": "inner"})),
            text_script("msg_inner", "INNER_DONE"),
            text_script("msg_child", "CHILD_DONE"),
            text_script("msg_done", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let inner = &case["inner"];
    for (request, recorded) in [
        (1, &case["sub-agent"]["first"]),
        (2, &inner["first"]),
        (4, &inner["last"]),
    ] {
        let offers = offers(&body(&run, request));
        assert_eq!(offers, recorded_offer(recorded), "request {request}");
    }
    let answer = recorded_result(&inner["results"][1]);
    assert_eq!(last_result(&body(&run, 4)), answer);
    assert_received(&case, &run);
}

/// The person's deny rules and `--disallowedTools` are no definition's list: each holds for every
/// sub-agent, whatever a definition left the conversation that starts it.
#[test]
fn the_persons_denials_hold_for_a_sub_agent_of_a_narrowed_conversation() {
    let denied = ["Write", "mcp__probe__second"];
    let listed = json!({"tools": ["Agent", "Read"]});
    let disallowed = json!({"disallowedTools": ["Write", "WebFetch", "mcp__probe"]});
    for (narrowed, nested) in [(&listed, false), (&disallowed, false), (&disallowed, true)] {
        for by in ["nothing", "a deny rule", "--disallowedTools"] {
            let what = format!("{narrowed} {nested} {by}");
            let mut case = server_case("session-nested-disallowed");
            let given = &mut case["given"];
            let mut reviewer = narrowed.clone();
            reviewer["description"] = json!("DESC_REVIEWER_PROMPT");
            reviewer["prompt"] = json!("REVIEWER_PROMPT");
            given["agents"]["reviewer"] = reviewer;
            let mut argv = match nested {
                true => vec![],
                false => vec!["--agent", "reviewer"],
            };
            match by {
                "a deny rule" => given["permissions"]["deny"] = json!(denied),
                "--disallowedTools" => {
                    argv.extend(["--disallowedTools", "Write,mcp__probe__second"])
                }
                _ => {}
            }
            given["argv"] = json!(argv);
            let mut scripts = vec![agent_call("toolu_inner", "inner", false)];
            if nested {
                scripts.insert(0, agent_call("toolu_main", "reviewer", false));
            }
            let inner = scripts.len();
            scripts.push(text_script("msg_inner", "INNER_DONE"));
            if nested {
                scripts.push(text_script("msg_child", "CHILD_DONE"));
            }
            scripts.push(text_script("msg_done", "MAIN_DONE"));
            let run = serve(&case, true, &scripts);
            assert_eq!(run.code(), Some(0), "{what}: {}", run.stderr());
            let request = body(&run, inner);
            let holds = by != "nothing";
            let offered = tools_of(&request);
            let has = |tool: &str| offered.iter().any(|name| name == tool);
            assert_eq!((has("Write"), has("Edit")), (!holds, true), "{what}");
            let servers = match holds {
                true => json!(["mcp__probe__echo"]),
                false => json!(["mcp__probe__echo", "mcp__probe__second"]),
            };
            assert_eq!(offers(&request)["deferred"], servers, "{what}");
        }
    }
}

/// Ticket 77 (session-loaded): a tool that the main conversation loaded with ToolSearch, a
/// server's or one of Ryuzi's own, is deferred again for the sub-agent, which loads it itself.
#[test]
fn a_sub_agent_loads_for_itself_what_the_main_conversation_has_loaded() {
    let case = server_case("session-loaded");
    let load = json!({"query": "select:WebFetch,mcp__probe__echo"});
    let mut scripts = vec![
        call("toolu_load", "ToolSearch", load),
        agent_call("toolu_main", "general-purpose", false),
    ];
    scripts.extend(recorded_calls(&case));
    scripts.extend(["CHILD_DONE", "MAIN_DONE"].map(|text| text_script("msg_done", text)));
    let run = serve(&case, true, &scripts);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let (main, child) = (&case["main"], &case["sub-agent"]);
    for (request, recorded) in [
        (1, &main["last"]),
        (2, &child["first"]),
        (4, &child["last"]),
    ] {
        let offers = offers(&body(&run, request));
        assert_eq!(offers, recorded_offer(recorded), "request {request}");
    }
    assert_received(&case, &run);
}

/// Ticket 77 (AC3): a definition's server that ends at once, or whose command is not there,
/// leaves its tools out without a word, and the others are offered.
#[test]
fn a_definitions_server_that_does_not_start_is_left_out() {
    for name in ["fail-exit", "fail-missing", "fail-and-good"] {
        assert_served(name, "reviewer");
    }
}

/// Ticket 77 (AC3): without a tool of its list and without a server the sub-agent does not run,
/// and its call and its task end with the refusal of a definition whose list names no tool.
#[test]
fn a_definition_left_without_a_tool_by_its_server_is_refused() {
    let case = server_case("fail-only");
    let replies = [
        agent_call("toolu_main", "reviewer", false),
        text_script("msg_done", "MAIN_DONE"),
    ];
    let run = serve(&case, true, &replies);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 2, "no request of a sub-agent");
    let main = body(&run, 1);
    assert_eq!(json!(last_result(&main)), case["agentRefused"]);
    assert!(last_result_flag(&main));
    let records = records(&run);
    let mut ends = records.iter();
    let end = ends.find(|record| record["subtype"] == "task_notification");
    let end = end.expect("the task's end");
    assert_eq!(
        (&end["status"], &end["summary"]),
        (&json!("failed"), &case["agentRefused"])
    );
    let stats = &result(&run)["subagent_stats"];
    assert_eq!(
        (&stats["spawned"], &stats["failed"]),
        (&json!(1), &json!(1))
    );
}

/// Ticket 77 (AC4): the rules and the mode of the Session decide a call to a definition's own
/// server. A deny rule for the tool or for its server leaves the tool in the offer, and the
/// server gets no call; `disallowedTools` takes the tool out of the offer.
#[test]
fn the_sessions_rules_decide_a_call_to_a_definitions_server() {
    for name in [
        "inline-deny",
        "inline-deny-server",
        "inline-ask",
        "inline-dontAsk",
        "inline-plan",
        "inline-bypass",
        "inline-disallowed",
    ] {
        assert_served(name, "reviewer");
    }
}

/// Plan mode refuses the main conversation's call of a server's tool with the words a sub-agent's
/// gets (inline-plan), also where a rule allows the tool. One the server says only reads is judged
/// by the rules as in the default mode: refused for want of a permission, or run by the rule.
#[test]
fn plan_mode_refuses_the_main_conversations_call_of_a_servers_tool_alike() {
    for name in [
        "session-plan",
        "session-plan-allowed",
        "session-plan-readonly",
        "session-plan-readonly-allowed",
    ] {
        let case = server_case(name);
        let load = json!({"query": "select:mcp__probe__echo"});
        let scripts = [
            call("toolu_load", "ToolSearch", load),
            call("toolu_e", "mcp__probe__echo", json!({"text": "hello"})),
            text_script("msg_done", "MAIN_DONE"),
        ];
        let run = serve(&case, true, &scripts);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let answered = body(&run, 2);
        let recorded = &case["main"]["results"][1];
        assert_eq!(last_result(&answered), recorded_result(recorded), "{name}");
        let refused = recorded["isError"] == true;
        assert_eq!(last_result_flag(&answered), refused, "{name}");
        assert_received(&case, &run);
    }
}

/// What holds for the main conversation in plan mode (session-plan-allowed and
/// session-plan-readonly-allowed) holds for a sub-agent, for a server of the Session as for its
/// definition's own, and whether the Session plans or the definition alone does.
#[test]
fn plan_mode_refuses_a_sub_agents_call_of_a_servers_tool_that_a_rule_allows() {
    let refusal = recorded_result(&server_case("inline-plan")["sub-agent"]["results"][0]);
    for (name, marker) in [("session-all", "SESSION"), ("inline-call", "PROBE")] {
        for (by_definition, reads) in [(false, false), (false, true), (true, false), (true, true)] {
            let what = format!("{name} {by_definition} {reads}");
            let mut case = server_case(name);
            let given = &mut case["given"];
            given["permissions"] = json!({"allow": ["mcp__probe__echo"]});
            match by_definition {
                true => given["agents"]["reviewer"]["permissionMode"] = json!("plan"),
                false => given["argv"] = json!(["--permission-mode", "plan"]),
            }
            if reads {
                let server = json!({"probe": format!("{{server {marker} readonly}}")});
                match marker {
                    "PROBE" => given["agents"]["reviewer"]["mcpServers"] = json!([server]),
                    _ => given["mcpConfig"] = server,
                }
            }
            let calls = recorded_calls(&case);
            let ended = calls.len();
            let mut scripts = vec![of_main(&agent_call("toolu_main", "reviewer", false))];
            let child = calls.into_iter();
            let child = child.chain([text_script("msg_child", "CHILD_DONE")]);
            scripts.extend(child.map(|script| of_agent(CHILD_TASK, &script)));
            scripts.push(of_main(&text_script("msg_done", "MAIN_DONE")));
            let run = serve(&case, true, &scripts);
            assert_eq!(run.code(), Some(0), "{what}: {}", run.stderr());
            let answered = body(&run, ended + 1);
            let expected = if reads { "echo: hello" } else { &refusal };
            assert_eq!(last_result(&answered), expected, "{what}");
            assert_eq!(last_result_flag(&answered), !reads, "{what}");
            let received = received(&run, marker).unwrap().concat();
            let calls = received.iter().filter(|method| *method == "tools/call");
            assert_eq!(calls.count(), usize::from(reads), "{what}");
        }
    }
}

/// The processes of the server `marker` that still run.
#[cfg(windows)]
fn left_running(run: &ToolRun, marker: &str) -> Vec<u32> {
    use std::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_OBJECT_0: u32 = 0;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    let log = run.dirs.workspace.join(format!("{marker}.jsonl"));
    let log = fs::read_to_string(log).unwrap();
    let entries = log.lines().map(|line| serde_json::from_str(line).unwrap());
    let started = entries.filter(|entry: &Value| entry["type"] == "start");
    let pids = started.map(|start| u32::try_from(start["pid"].as_u64().unwrap()).unwrap());
    pids.filter(|pid| {
        // SAFETY: the handle is closed once, and a zero wait only polls it.
        unsafe {
            let process = OpenProcess(SYNCHRONIZE, 0, *pid);
            if process.is_null() {
                return false;
            }
            let running = WaitForSingleObject(process, 0) != WAIT_OBJECT_0;
            CloseHandle(process);
            running
        }
    })
    .collect()
}

/// What the tool servers say of their tools reaches a sub-agent after its first calls, once and
/// also of a server whose tools it does not have (inline-call and session-narrow, instructions).
/// The main conversation is told nothing of a definition's own server.
#[test]
fn a_sub_agent_is_told_what_its_servers_say_after_its_first_calls() {
    let run = ToolRun::new_with_argv(
        |root| {
            let says = |name: &str, text: &str| mcp::server(root, name, &["--instructions", text]);
            let agents = json!({"reviewer": {
                "description": "DESC_REVIEWER_PROMPT",
                "prompt": "REVIEWER_PROMPT",
                "tools": ["Read"],
                "mcpServers": [{"probe": says("probe", "SAID_BY_PROBE")}],
            }});
            let given = json!({"mcpServers": {"given": says("given", "SAID_BY_GIVEN")}});
            let config = root.join("mcp-config.json").display().to_string();
            fs::write(&config, given.to_string()).unwrap();
            let argv = [
                "-p",
                "Do the work.",
                "--model",
                MODEL,
                "--agents",
                &agents.to_string(),
                "--mcp-config",
                &config,
                "--allowedTools",
                "mcp__probe",
            ];
            argv.map(str::to_owned).to_vec()
        },
        &Setup {
            trusted: true,
            ..Setup::default()
        },
        |_| {
            let echo = |id: &str| call(id, "mcp__probe__echo", json!({"text": "hello"}));
            vec![
                agent_call("toolu_main", "reviewer", false),
                echo("toolu_e"),
                echo("toolu_f"),
                text_script("msg_child", "CHILD_DONE"),
                text_script("msg_done", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 5);
    let said = |request: usize, text: &str| body(&run, request).to_string().matches(text).count();
    for (request, probe, given) in [(1, 0, 0), (2, 1, 1), (3, 1, 1)] {
        assert_eq!(said(request, "SAID_BY_PROBE"), probe, "request {request}");
        assert_eq!(said(request, "SAID_BY_GIVEN"), given, "request {request}");
    }
    let second = body(&run, 2);
    let last = second["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "system");
    assert!(last.to_string().contains("SAID_BY_PROBE"));
    for main in [0, 4] {
        assert_eq!(said(main, "SAID_BY_PROBE"), 0, "request {main}");
    }
}

/// Ticket 77 (AC4): the server of a definition ends with its sub-agent: when the main
/// conversation goes on, the server's log already holds the end of its input, and no process is
/// left when the program ends. A server the definition names is the Session's and goes on.
#[test]
fn a_definitions_server_ends_with_its_sub_agent() {
    let mut case = server_case("named-project-inline");
    case["given"]["permissions"] = json!({"allow": ["mcp__other__echo"]});
    let read = |id: &str, file: &str| call(id, "Read", json!({ "file_path": file }));
    let run = serve(
        &case,
        true,
        &[
            agent_call("toolu_main", "reviewer", false),
            call("toolu_e", "mcp__other__echo", json!({"text": "hello"})),
            text_script("msg_child", "CHILD_DONE"),
            read("toolu_own", "OTHER.jsonl"),
            read("toolu_session", "SESSION.jsonl"),
            text_script("msg_done", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(last_result(&body(&run, 2)), "echo: hello");
    let ended = |request: usize| last_result(&body(&run, request)).contains(r#""type":"eof""#);
    assert!(ended(4), "the definition's server goes on");
    assert!(!ended(5), "the Session's server ended");
    #[cfg(windows)]
    for marker in ["OTHER", "SESSION"] {
        assert_eq!(left_running(&run, marker), [0; 0], "{marker}");
    }
}

/// Ticket 77 (AC4): in a Workspace nobody trusted, a definition's own server starts as a
/// `--mcp-config` one does, for both are the command line's, and a project's server, which is
/// withheld there, is not offered for being named.
#[test]
fn a_definitions_server_needs_the_trust_of_a_given_one() {
    let replies = [
        agent_call("toolu_main", "reviewer", false),
        text_script("msg_child", "CHILD_DONE"),
        text_script("msg_done", "MAIN_DONE"),
    ];
    let mut own = server_case("inline-call");
    own["given"]["mcpConfig"] = json!({"given": "{server SESSION}"});
    let run = serve(&own, false, &replies);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(
        tools_of(&body(&run, 1)),
        ["Read", "mcp__probe__echo", "mcp__probe__second"]
    );
    for marker in ["SESSION", "PROBE"] {
        assert_eq!(received(&run, marker).map(|p| p.len()), Some(1), "{marker}");
    }
    let run = serve(&server_case("named-project"), false, &replies);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    assert_eq!(received(&run, "SESSION"), None);
    assert!(run
        .stderr()
        .contains("Ignoring 1 MCP server from .mcp.json"));
}

/// Ticket 77 (inline-nested): a sub-agent that one with a server of its own starts has that
/// server too, by the same process.
#[test]
fn an_inner_sub_agent_has_the_outer_ones_server() {
    let mut case = server_case("inline-nested");
    // A type that lists Agent among its tools is not offered it yet (R64), one without a list is.
    let outer = case["given"]["agents"]["reviewer"].as_object_mut().unwrap();
    outer.remove("tools");
    let echo = |id: &str| call(id, "mcp__probe__echo", json!({"text": "hello"}));
    let search = |id: &str| {
        let query = json!({"query": "select:mcp__probe__echo"});
        call(id, "ToolSearch", query)
    };
    let run = serve(
        &case,
        true,
        &[
            agent_call("toolu_main", "reviewer", false),
            agent_call("toolu_inner", "inner", false),
            search("toolu_is"),
            echo("toolu_ie"),
            text_script("msg_inner", "INNER_DONE"),
            search("toolu_os"),
            echo("toolu_oe"),
            text_script("msg_child", "CHILD_DONE"),
            text_script("msg_done", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let recorded = recorded_offer(&case["inner"]["first"]);
    for first in [1, 2] {
        assert_eq!(offers(&body(&run, first)), recorded, "request {first}");
    }
    for answered in [4, 7] {
        assert_eq!(last_result(&body(&run, answered)), "echo: hello");
    }
    assert_received(&case, &run);
}

/// Ticket 77 (inline-parallel): two sub-agents of a type that run at the same time share one
/// process of its server. Each calls it, and neither ends before both had their answer.
#[test]
fn sub_agents_of_a_type_at_the_same_time_share_its_server() {
    let case = server_case("inline-parallel");
    let agents = [("toolu_a", "Review one."), ("toolu_b", "Review two.")];
    let input = |prompt: &str| {
        json!({"description": "Review it", "prompt": prompt, "subagent_type": "reviewer",
            "run_in_background": true})
        .to_string()
    };
    let inputs = agents.map(|(id, prompt)| (id, input(prompt)));
    let launches: Vec<_> = (inputs.iter())
        .map(|(id, input)| (*id, "Agent", input.as_str()))
        .collect();
    let mut scripts = vec![of_main(&common::mock::tool_uses_script(
        "msg_main", &launches,
    ))];
    for (id, prompt) in agents {
        let echo = json!({"text": "hello"});
        let echo = call(&format!("{id}_echo"), "mcp__probe__echo", echo);
        let done = of_agent(prompt, &text_script("msg_child", "CHILD_DONE"));
        scripts.push(of_agent(prompt, &echo));
        scripts.push(format!("@hold {{gates}}/both\n{done}"));
    }
    scripts.push(of_main(&text_script("msg_done", "MAIN_DONE")));
    let run = serve(&case, true, &scripts);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_received(&case, &run);
}

/// Ticket 77 (the cases named background): a launch in the background answers at once, the
/// sub-agent's side starts its own servers and waits for them, or calls the Session's, and one
/// that is left without a tool ends as a failed task with the refusal.
#[test]
fn a_sub_agent_in_the_background_has_its_servers_too() {
    assert_served("inline-background", "reviewer");
    assert_served("inline-background-slow", "reviewer");
    assert_served("session-background", "general-purpose");

    let case = server_case("inline-background-zero");
    let run = serve(
        &case,
        true,
        &[
            agent_call("toolu_main", "reviewer", true),
            text_script("msg_done", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert!(last_result(&body(&run, 1)).contains("launched"));
    let ended: Vec<Value> = (records(&run).iter())
        .filter(|record| record["subtype"] == "task_notification")
        .map(|record| json!({"status": record["status"], "summary": record["summary"]}))
        .collect();
    assert_eq!(json!(ended), case["failed"]);
}

/// Ticket 77 (the cases named schema): another kind of `mcpServers`, or an entry that is neither
/// a name nor a declaration, ends the launch as recorded.
#[test]
fn an_invalid_server_of_a_definition_ends_the_launch_as_recorded() {
    for name in [
        "schema-object",
        "schema-string",
        "schema-null",
        "schema-number",
        "schema-no-command",
        "schema-args-text",
        "schema-type-unknown",
    ] {
        let case = server_case(name);
        let run = serve(&case, true, &[]);
        assert_eq!(run.code(), Some(1), "{name}");
        assert_eq!(run.stdout(), "", "{name}");
        assert!(run.requests.is_empty(), "{name}");
        // The recording's definitions were read from a file, these come as the option's value.
        let recorded = case["stderr"].as_str().unwrap();
        let recorded = recorded.split("\n(read from ").next().unwrap();
        assert_eq!(run.stderr().trim_end(), recorded.trim_end(), "{name}");
    }
}
