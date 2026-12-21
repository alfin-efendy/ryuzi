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
/// if any (tools/mock-provider/README.md).
fn run_routed(case: &Value, setup: Setup, routes: &[&str]) -> ToolRun {
    let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let queue = case["queue"].as_array().cloned().unwrap_or_default();
    ToolRun::new(&argv, &setup, |_| {
        let scripts = queue.iter().enumerate().map(|(index, reply)| {
            let call = &reply["queuedToolUse"];
            let script = match call.is_null() {
                true => text_script(&format!("msg_{index}"), reply["text"].as_str().unwrap()),
                false => tool_use_script(
                    &format!("msg_{index}"),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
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

/// The text of the tool result request `n` (counted from 0) carries last.
fn last_result(request: &Value) -> String {
    let messages = request["messages"].as_array().unwrap();
    let content = &messages.last().unwrap()["content"];
    let block = (content.as_array().unwrap().iter())
        .find(|block| block["type"] == "tool_result")
        .unwrap();
    match &block["content"] {
        Value::String(text) => text.clone(),
        blocks => (blocks.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str())
            .collect(),
    }
}

/// A recorded text with the run's workspace in the place of `{ws}`.
fn in_workspace(text: &str, run: &ToolRun) -> String {
    text.replace("{ws}", &run.dirs.workspace.to_string_lossy())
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

/// AC8: a definition's model selects the main Model as `--model` with that value selects it,
/// over the environment's Model; its effort leaves the main request's effort as it is. The
/// comparator resolves the alias haiku to claude-haiku-5-5, which Ryuzi's Model selection does
/// not do for `--model haiku` either (the ledger row's gap).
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
    assert_ne!(first["model"], MODEL, "the environment's Model is not used");
    let option = ToolRun::new(
        &["-p", "Do the work.", "--model", selected],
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

/// The tool result request `n` carries last, with its error flag.
fn last_result_flag(request: &Value) -> bool {
    let messages = request["messages"].as_array().unwrap();
    let content = &messages.last().unwrap()["content"];
    let block = (content.as_array().unwrap().iter())
        .find(|block| block["type"] == "tool_result")
        .unwrap();
    block["is_error"] == true
}

/// Ruling 05 (AC4): a definition whose permissionMode differs from the mode the sub-agent would
/// run in (m-permissionMode: plan, in the default mode), or that has a hook (m-hooks), is not
/// started until Ryuzi applies these members: the Agent call is refused and no sub-agent request
/// is sent. The refusal is Ryuzi's own wording, compared by the facts it carries: the type, the
/// member, that it is not supported yet, and that the member can be taken out of the definition.
#[test]
fn a_definition_with_a_mode_in_force_it_differs_from_or_a_hook_is_refused() {
    for (name, member) in [("m-permissionMode", "permissionMode"), ("m-hooks", "hooks")] {
        let case = case(name);
        let run = run(&case);
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 2, "{name}: no sub-agent request");
        let main = body(&run, 1);
        let refusal = last_result(&main);
        assert!(last_result_flag(&main), "{name}: {refusal}");
        let first = refusal.split(". ").next().unwrap();
        assert!(first.contains("'reviewer'"), "{name}: {refusal}");
        assert!(first.contains(member), "{name}: {refusal}");
        assert!(first.contains("not supported yet"), "{name}: {refusal}");
        assert!(
            refusal.contains(&format!("Take {member} out of the definition")),
            "{name}: {refusal}"
        );
        assert_eq!(result(&run)["subagent_stats"]["spawned"], 0, "{name}");
    }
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

/// Ruling 05: skills and mcpServers are left out without a refusal: the sub-agent's request is
/// the one the definition without them gives (m-skills, m-mcpServers against def-json). What
/// the recording shows them do is the follow-up ticket's measure, not replayed here.
#[test]
fn skills_and_tool_servers_leave_the_sub_agents_request_as_it_is_without_them() {
    let without = run(&case("def-json"));
    let expected = child_request(&without);
    for name in ["m-skills", "m-mcpServers"] {
        let run = run(&case(name));
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), 3, "{name}");
        assert_eq!(child_request(&run), expected, "{name}");
    }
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
fn empty_hooks_allow_a_child_but_unrecognized_modes_do_not() {
    let allowed = run(&def_json_with(json!({"hooks": {}}), &[]));
    assert_eq!(allowed.requests.len(), 3);
    assert!(instructions(&body(&allowed, 1)).starts_with("REVIEWER_PROMPT"));
    for mode in ["Default", "unknown"] {
        let run = run(&def_json_with(json!({"permissionMode": mode}), &[]));
        assert_eq!(run.requests.len(), 2, "{mode}");
        let main = body(&run, 1);
        assert!(last_result_flag(&main));
        assert!(last_result(&main).contains("permissionMode"));
    }
}

#[test]
fn neither_the_main_agent_nor_a_file_of_the_same_name_bypasses_a_guard() {
    for (name, member) in [("m-permissionMode", "permissionMode"), ("m-hooks", "hooks")] {
        let guarded = case(name);
        let definition: Value = serde_json::from_str(guarded["argv"][5].as_str().unwrap()).unwrap();
        for main in [false, true] {
            let mut members = json!({(member): definition["reviewer"][member]});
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
            assert_eq!(run.requests.len(), 2, "{name}, main={main}");
            if main {
                assert!(tools_of(&body(&run, 0)).contains(&"Agent".to_owned()));
            }
            let reply = body(&run, 1);
            assert!(last_result_flag(&reply));
            let refusal = last_result(&reply);
            assert!(
                refusal.contains("'reviewer'") && refusal.contains(member),
                "{refusal}"
            );
            assert_eq!(result(&run)["subagent_stats"]["spawned"], 0);
        }
    }
}
