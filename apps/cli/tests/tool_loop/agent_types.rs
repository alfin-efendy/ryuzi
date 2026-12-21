//! The built-in agent types, the switches that remove them and the fork type in print mode,
//! against fixtures/background/subagent-types-print.json (and the list of
//! fixtures/background/subagent-offer-print.json). The comparator's own type `claude` is not
//! built: every recorded list is compared without it. A recording's `CLAUDE_CODE_*` and
//! `CLAUDE_*` variables are set under their `RYUZI_` names (ADR 0004). The instructions and
//! descriptions are Ryuzi's own words (ADR 0025, ADR 0079): each test compares them by the facts
//! the recording found, with the Ryuzi phrase that carries each fact listed beside it.
use super::*;
use common::mock::text_script;
use serde_json::Value;

const HEADING: &str = "Agent types the Agent tool can start:";
/// The comparator's type that this ticket does not build.
const CLAUDE: &str = "claude";

fn recording() -> Value {
    serde_json::from_str(&common::fixture("background/subagent-types-print.json").to_text())
        .unwrap()
}

fn case(name: &str) -> Value {
    let recording = recording();
    let cases = recording["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["name"] == name)
        .unwrap()
        .clone()
}

/// Request `seq` of a case, as recorded.
fn recorded(case: &Value, seq: usize) -> &Value {
    &case["expect"]["requests"][seq - 1]
}

fn body(run: &ToolRun, n: usize) -> Value {
    serde_json::from_str(run.requests[n]["bodyUtf8"].str()).unwrap()
}

fn argv(case: &Value) -> Vec<String> {
    let argv = case["argv"].as_array().unwrap();
    argv.iter()
        .map(|arg| arg.as_str().unwrap().into())
        .collect()
}

/// The case's variables under Ryuzi's names (ADR 0004).
fn variables(case: &Value) -> Vec<(&'static str, String)> {
    let env = case["env"].as_object().unwrap();
    env.iter()
        .map(|(name, value)| {
            let name = match name.as_str() {
                "CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS" => "RYUZI_DISABLE_EXPLORE_PLAN_AGENTS",
                "CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS" => {
                    "RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS"
                }
                "CLAUDE_CODE_FORK_SUBAGENT" => "RYUZI_FORK_SUBAGENT",
                other => panic!("unmapped variable {other}"),
            };
            (name, value.as_str().unwrap().to_owned())
        })
        .collect()
}

/// What only a notification's request holds.
const TOLD: &str = "<task-notification>";
/// What only an Explore sub-agent's requests hold: its instructions' first sentence.
const EXPLORE_REQUEST: &str = "You search a codebase for another conversation";
/// What only a fork's request holds: its directive's frame.
const FORK_REQUEST: &str = "You are a fork of the conversation above";

/// The queue of a case whose first call launches one sub-agent in the background, whose
/// requests alone hold `child`: the call, then `main` for the main conversation's follow-up,
/// `sub` for the sub-agent, held until the main Turn has ended, and `told` for the request that
/// tells its end. The sub-agent's request and the follow-up are sent together, in either order,
/// so each reply goes to its request by what the request holds (tools/mock-provider/README.md,
/// `@match`, `@unless`, `@hold`), and the hold forces the recorded order: the follow-up carries
/// no notice, a request of its own does.
fn launched(case: &Value, child: &str, [main, sub, told]: [String; 3]) -> Vec<String> {
    vec![
        call(case, 0),
        format!("@unless {child}\n@unless {TOLD}\n\n{main}"),
        format!("@match {child}\n@hold {{gates}}/waiting\n\n{sub}"),
        format!("@match {TOLD}\n\n{told}"),
    ]
}

/// The index of the sub-agent's request (`of_child`) or of the main follow-up of a [`launched`]
/// run, which arrive in either order.
fn launched_at(run: &ToolRun, child: &str, of_child: bool) -> usize {
    let holds = |at: &usize| run.requests[*at]["bodyUtf8"].str().contains(child) == of_child;
    (1..3).find(holds).unwrap()
}

/// Runs a case's argv and variables against the mock, whose queue `scripts` gives.
fn run(case: &Value, setup: Setup, scripts: Vec<String>) -> ToolRun {
    let setup = Setup {
        env: variables(case),
        ..setup
    };
    let argv = argv(case);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    ToolRun::new(&argv, &setup, |_| scripts.clone())
}

/// The recorded call `index` of a case's queue, as a reply that makes it.
fn call(case: &Value, index: usize) -> String {
    let call = &case["queue"][index]["queuedToolUse"];
    tool_use_script(
        &format!("msg_call_{index}"),
        call["id"].as_str().unwrap(),
        "Agent",
        &call["input"].to_string(),
    )
}

/// The environment message's text, sent as a string or as one text block.
fn environment(request: &Value) -> &str {
    let content = &request["messages"][1]["content"];
    content
        .as_str()
        .unwrap_or_else(|| content[0]["text"].as_str().unwrap())
}

/// The names the environment's list of agent types gives, none without a list.
fn listed(request: &Value) -> Option<Vec<String>> {
    let environment = environment(request);
    let at = environment.find(HEADING)?;
    let lines = environment[at..].lines().skip(1);
    let names = lines.take_while(|line| line.starts_with("- "));
    Some(
        names
            .map(|line| line[2..].split_once(':').unwrap().0.to_owned())
            .collect(),
    )
}

/// A recorded list of names without the comparator's `claude`.
fn without_claude(names: &Value) -> Vec<String> {
    let names = names.as_array().unwrap().iter();
    names
        .map(|name| name.as_str().unwrap().to_owned())
        .filter(|name| name != CLAUDE)
        .collect()
}

/// The deferred tools the environment announces.
fn deferred(request: &Value) -> Vec<String> {
    let environment = environment(request);
    let Some(at) = environment.find("available via ToolSearch") else {
        return Vec::new();
    };
    let lines = environment[at..].lines().skip(1);
    lines
        .take_while(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn tools_of(request: &Value) -> Vec<String> {
    let tools = request["tools"].as_array().unwrap();
    tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    let values = value.as_array().unwrap();
    values
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

/// `names` without `left_out`, in their order.
fn minus(names: &[String], left_out: &[String]) -> Vec<String> {
    let names = names.iter().filter(|name| !left_out.contains(name));
    names.cloned().collect()
}

/// What `of` lists that `from` does not.
fn missing(from: &[String], of: &[String]) -> Vec<String> {
    minus(of, from)
}

fn result_text(run: &ToolRun, index: usize) -> (String, bool) {
    let result = &run.tool_results(index)[0];
    let text = match &result["content"] {
        Json::String(text) => text.clone(),
        content => content.array()[0]["text"].str().to_owned(),
    };
    (
        text,
        matches!(result.get("is_error"), Some(Json::Bool(true))),
    )
}

fn stats(run: &ToolRun) -> Value {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    output["subagent_stats"].clone()
}

/// The recorded facts of each type's instructions (instructionFacts), each with the Ryuzi
/// phrase of the sub-agent's instructions that carries it.
fn facts(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "Explore" => &[
            ("file search specialist", "You search a codebase"),
            ("READ-ONLY", "You only look: you change nothing."),
            ("STRICTLY PROHIBITED", "You may not create"),
            (
                "Creating new files",
                "create, change, delete, move or copy any file",
            ),
            (
                "Modifying existing files",
                "create, change, delete, move or copy any file",
            ),
            (
                "Deleting files",
                "create, change, delete, move or copy any file",
            ),
            (
                "Moving or copying files",
                "create, change, delete, move or copy any file",
            ),
            ("Creating temporary files", "not even a temporary one"),
            (
                "redirect operators",
                "no redirection or heredoc that writes a file",
            ),
            ("Glob", "Glob finds files by name pattern"),
            (
                "Grep",
                "Grep searches the contents of files with regular expressions",
            ),
            ("Read", "Read reads a file whose path you know"),
            (
                "Bash ONLY for read-only operations",
                "Bash runs read-only commands only",
            ),
            ("thoroughness level", "as thoroughly as the task asks"),
            (
                "final report directly as a regular message",
                "in your final message, as an ordinary message, never in a file",
            ),
            (
                "parallel tool calls",
                "start several searches and reads at once",
            ),
            ("absolute", "absolute file paths"),
        ],
        "Plan" => &[
            (
                "software architect and planning specialist",
                "You design how to carry out a task",
            ),
            ("READ-ONLY", "You only look: you change nothing."),
            ("STRICTLY PROHIBITED", "You may not create"),
            ("requirements", "The task gives the requirements"),
            ("perspective", "a perspective to design from"),
            ("Glob, Grep, and Read", "with Glob, Grep and Read"),
            (
                "Bash ONLY for read-only operations",
                "Bash runs read-only commands only",
            ),
            ("trade-offs", "weigh its trade-offs"),
            (
                "step-by-step implementation strategy",
                "Write the plan as steps",
            ),
            (
                "dependencies and sequencing",
                "in the order they depend on each other",
            ),
            (
                "Critical Files for Implementation",
                "Critical files for implementation",
            ),
            ("3-5 files", "the 3 to 5 files"),
            ("absolute", "absolute file paths"),
        ],
        "statusline-setup" => &[
            (
                "status line setup agent",
                "You set up or change the status line",
            ),
            ("statusLine command", "the statusLine setting"),
            ("PS1", "shell prompt (PS1)"),
            ("~/.zshrc", "~/.zshrc"),
            ("~/.bashrc", "~/.bashrc"),
            ("printf", "write them with printf"),
            (
                "trailing \"$\" or \">\"",
                "Leave out a $ or > at the end of the prompt",
            ),
            ("JSON input via stdin", "reads one JSON object on stdin"),
            ("session_id", "session_id"),
            ("transcript_path", "transcript_path"),
            ("cwd", "cwd"),
            ("model", "model (id, display_name)"),
            (
                "workspace",
                "workspace (current_dir, project_dir, added_dirs)",
            ),
            ("version", "version"),
            ("context_window", "context_window"),
            ("settings.json", "settings.json"),
            ("symlink", "symbolic link"),
            ("Preserve existing settings", "Keep every other setting"),
            ("name of the script file", "with the name of the script"),
            (
                "statusline-setup\" agent must be used for further status line changes",
                "use the statusline-setup agent for any later change to the status line",
            ),
            ("forward slashes", "forward slashes"),
        ],
        other => panic!("no facts for {other}"),
    }
}

/// The instructions `request` carries hold a Ryuzi phrase for each fact the recording found.
fn check_facts(request: &Value, recorded: &Value) {
    let kind = recorded["subagentType"].as_str().unwrap();
    let instructions = request["system"][2]["text"].as_str().unwrap();
    let pairs = facts(kind);
    let found = strings(&recorded["instructionFacts"]);
    let keys: Vec<String> = pairs.iter().map(|(fact, _)| (*fact).to_owned()).collect();
    assert_eq!(
        keys, found,
        "{kind}: the facts listed here are the recorded ones"
    );
    for (fact, phrase) in pairs {
        assert!(instructions.contains(phrase), "{kind}: {fact}: {phrase}");
    }
}

/// AC1: the environment of print mode lists Explore, general-purpose, Plan and
/// statusline-setup, in this order.
#[test]
fn the_built_in_types_are_listed_in_print_mode() {
    let offer: Value =
        serde_json::from_str(&common::fixture("background/subagent-offer-print.json").to_text())
            .unwrap();
    let expected =
        without_claude(&offer["expected"]["requests"][0]["messages"][1]["blocks"][0]["agentTypes"]);
    assert_eq!(
        expected,
        ["Explore", "general-purpose", "Plan", "statusline-setup"]
    );
    let gp = case("gp-fg");
    assert_eq!(without_claude(&recorded(&gp, 1)["agentTypes"]), expected);
    let run = ToolRun::new(
        &[
            "-p",
            "Reply with ok.",
            "--model",
            MODEL,
            "--output-format",
            "json",
        ],
        &Setup::default(),
        |_| vec![text_script("msg_ok", "OK.")],
    );
    assert_eq!(listed(&body(&run, 0)), Some(expected));
}

/// AC2: each of Explore, Plan and statusline-setup, called in the foreground in turn, gets the
/// recorded tools and the facts of its instructions, and its call the recorded result.
#[test]
fn each_built_in_type_runs_with_its_recorded_offer() {
    let types = case("types-fg");
    let gp = case("gp-fg");
    // Ryuzi's general-purpose sub-agent beside the recorded one, to take the recorded
    // differences of each type from.
    let general = run(
        &gp,
        Setup::default(),
        vec![
            call(&gp, 0),
            text_script("msg_sub", "GP_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ],
    );
    let general_child = body(&general, 1);
    let recorded_general = recorded(&gp, 2);
    let run = run(
        &types,
        Setup::default(),
        vec![
            call(&types, 0),
            text_script("msg_e", "EXPLORE_OK done"),
            call(&types, 2),
            text_script("msg_p", "PLAN_OK done"),
            call(&types, 4),
            text_script("msg_s", "STATUS_OK done"),
            text_script("msg_m", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.requests.len(), 7);
    for (seq, prompt) in [
        (2, "Say EXPLORE_OK."),
        (4, "Say PLAN_OK."),
        (6, "Say STATUS_OK."),
    ] {
        let expected_child = recorded(&types, seq);
        let child = body(&run, seq - 1);
        let kind = expected_child["subagentType"].as_str().unwrap();
        // The offer: what the recording's sub-agent of this type leaves out of the
        // general-purpose sub-agent's tools, Ryuzi's leaves out of its own.
        let left_out = missing(
            &strings(&expected_child["toolsOffered"]),
            &strings(&recorded_general["toolsOffered"]),
        );
        let added = missing(
            &strings(&recorded_general["toolsOffered"]),
            &strings(&expected_child["toolsOffered"]),
        );
        assert_eq!(added, Vec::<String>::new(), "{kind}");
        let expected = match kind {
            // Read and Edit, in the order the type declares them.
            "statusline-setup" => strings(&expected_child["toolsOffered"]),
            _ => minus(&tools_of(&general_child), &left_out),
        };
        assert_eq!(tools_of(&child), expected, "{kind}");
        let left_out = missing(
            &strings(&expected_child["deferredTools"]),
            &strings(&recorded_general["deferredTools"]),
        );
        assert_eq!(
            deferred(&child),
            minus(&deferred(&general_child), &left_out),
            "{kind}"
        );
        assert_eq!(listed(&child), None, "{kind}");
        check_facts(&child, expected_child);
        // The attribution reminder goes with Bash.
        let first = &child["messages"][0]["content"];
        let reminded = first.is_array();
        assert_eq!(
            reminded,
            expected_child["attributionReminder"] == true,
            "{kind}"
        );
        let prompt_sent = match reminded {
            true => first[1]["text"].as_str().unwrap(),
            false => first.as_str().unwrap(),
        };
        assert_eq!(prompt_sent, prompt);
        assert_eq!(expected_child["prompt"], prompt);
        // The call's result: the hand-back, with the ID and usage lines where the recording
        // has them.
        let main = recorded(&types, seq + 1);
        let hand_back = &main["toolResults"].as_array().unwrap().last().unwrap()["handBack"];
        let (text, error) = result_text(&run, seq);
        assert!(!error);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines.len() as u64,
            hand_back["lines"].as_u64().unwrap(),
            "{kind}"
        );
        assert!(lines[0].starts_with("[Subagent hand-back]"));
        assert_eq!(
            lines[1],
            format!("  {}_OK done", &prompt[4..prompt.len() - 4])
        );
        if lines.len() > 2 {
            assert!(lines[2].starts_with("agentId: a"));
            assert_eq!(lines[3], "<usage>subagent_tokens: 17");
        }
    }
    let stats = stats(&run);
    let recorded_stats = &types["expect"]["stdoutJson"]["subagent_stats"];
    for key in ["spawned", "requested", "completed", "failed", "by_type"] {
        assert_eq!(stats[key], recorded_stats[key], "{key}");
    }
}

/// AC2: a built-in type launched in the background answers its call as general-purpose does.
#[test]
fn a_built_in_type_launches_in_the_background_as_general_purpose() {
    let recorded_case = case("explore-bg");
    let launch = &recorded(&recorded_case, 2)["toolResults"][0]["launch"];
    // Recorded: TEXT_A answers the main follow-up, TEXT_B the sub-agent, TEXT_C the
    // notification's own request.
    let scripts = launched(
        &recorded_case,
        EXPLORE_REQUEST,
        [
            text_script("msg_a", "TEXT_A"),
            text_script("msg_b", "TEXT_B"),
            text_script("msg_c", "TEXT_C"),
        ],
    );
    let run = run(&recorded_case, Setup::default(), scripts);
    assert_eq!(run.requests.len(), 4);
    let (text, error) = result_text(&run, launched_at(&run, EXPLORE_REQUEST, false));
    assert!(!error);
    let mut lines = text.lines();
    assert_eq!(lines.next().unwrap(), launch["firstSentence"]);
    assert!(lines.next().unwrap().starts_with("agentId: a"));
    assert!(text.contains("\noutput_file: "));
    let child = body(&run, launched_at(&run, EXPLORE_REQUEST, true));
    assert_eq!(
        child["messages"][0]["content"][1]["text"],
        "Say EXPLORE_OK."
    );
    let recorded_stats = &recorded_case["expect"]["stdoutJson"]["subagent_stats"];
    let stats = stats(&run);
    for key in ["spawned", "requested", "started_in_background", "by_type"] {
        assert_eq!(stats[key], recorded_stats[key], "{key}");
    }
}

/// Edge: a file agent named Explore replaces the built-in type, in the list and in a call.
#[test]
fn a_file_agent_named_explore_replaces_the_built_in_type() {
    let recorded_case = case("explore-file");
    let file =
        "---\nname: Explore\ndescription: FILE_EXPLORE_DESC\ntools: Read\n---\nFILE_EXPLORE_BODY\n";
    let setup = Setup {
        contents: vec![("ws/.ryuzi/agents/Explore.md".into(), file.into())],
        ..Setup::default()
    };
    let run = run(
        &recorded_case,
        setup,
        vec![
            call(&recorded_case, 0),
            text_script("msg_sub", "EXPLORE_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ],
    );
    let first = body(&run, 0);
    assert_eq!(
        listed(&first).unwrap(),
        without_claude(&recorded(&recorded_case, 1)["agentTypes"])
    );
    assert!(environment(&first).contains("\n- Explore: FILE_EXPLORE_DESC (Tools: Read)\n"));
    let child = body(&run, 1);
    let recorded_child = recorded(&recorded_case, 2);
    assert_eq!(tools_of(&child), strings(&recorded_child["toolsOffered"]));
    let instructions = child["system"][2]["text"].as_str().unwrap();
    assert!(instructions.starts_with(recorded_child["instructionOpens"].as_str().unwrap()));
    assert_eq!(child["messages"][0]["content"], "Say EXPLORE_OK.");
    let (text, _) = result_text(&run, 2);
    let hand_back = &recorded(&recorded_case, 3)["toolResults"][0]["handBack"];
    assert_eq!(
        text.lines().count(),
        hand_back["lines"].as_u64().unwrap() as usize,
        "a type named Explore hands back its final message alone: {text}"
    );
    assert!(text.ends_with(&format!(
        "\n{}",
        hand_back["afterMarker"][0].as_str().unwrap()
    )));
}

/// AC3: RYUZI_DISABLE_EXPLORE_PLAN_AGENTS takes Explore and Plan out of the list, and refuses a
/// call of either as an unknown type.
#[test]
fn the_explore_plan_switch_removes_both_types() {
    let recorded_case = case("disable-ep");
    let run = run(
        &recorded_case,
        Setup::default(),
        vec![
            call(&recorded_case, 0),
            call(&recorded_case, 1),
            text_script("msg_m", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.requests.len(), 3);
    assert_eq!(
        listed(&body(&run, 0)).unwrap(),
        without_claude(&recorded(&recorded_case, 1)["agentTypes"])
    );
    for seq in [2, 3] {
        let results = recorded(&recorded_case, seq)["toolResults"]
            .as_array()
            .unwrap();
        let expected = results.last().unwrap();
        assert_eq!(expected["is_error"], true);
        let expected = expected["text"].as_str().unwrap().replace("claude, ", "");
        assert_eq!(result_text(&run, seq - 1), (expected, true));
    }
    assert_eq!(stats(&run)["spawned"], 0);
}

/// AC4: RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS leaves print mode without a built-in type: no
/// list, a description that asks for subagent_type, and the recorded refusals.
#[test]
fn the_built_in_switch_removes_every_built_in_type_in_print_mode() {
    for name in ["disable-builtin-gp", "disable-builtin-default"] {
        let recorded_case = case(name);
        let run = run(
            &recorded_case,
            Setup::default(),
            vec![call(&recorded_case, 0), text_script("msg_m", "MAIN_DONE")],
        );
        assert_eq!(run.requests.len(), 2, "{name}");
        let first = body(&run, 0);
        let recorded_first = recorded(&recorded_case, 1);
        assert!(recorded_first["agentTypes"].is_null());
        assert_eq!(listed(&first), None, "{name}");
        assert!(!environment(&first).contains(HEADING));
        let agent = &first["tools"][0];
        assert_eq!(agent["name"], "Agent");
        let description = agent["description"].as_str().unwrap();
        let recorded_agent = &recorded_first["agentTool"];
        assert_eq!(recorded_agent["saysTypeRequired"], true);
        assert!(
            description.contains("subagent_type is required"),
            "{description}"
        );
        assert_eq!(recorded_agent["namesFork"], true);
        assert!(
            description.contains("subagent_type \"fork\""),
            "{description}"
        );
        let results = recorded(&recorded_case, 2)["toolResults"]
            .as_array()
            .unwrap();
        let expected = results.last().unwrap();
        let expected = (expected["text"].as_str().unwrap().to_owned(), true);
        assert_eq!(result_text(&run, 1), expected, "{name}");
        assert_eq!(stats(&run)["spawned"], 0);
    }
}

/// AC5, the variable unset: the fork type is offered and named in the description; a fork call
/// runs in the foreground on the conversation's own request, Model and effort.
#[test]
fn a_fork_carries_the_conversation_on_its_model_and_effort() {
    let offer: Value =
        serde_json::from_str(&common::fixture("background/subagent-offer-print.json").to_text())
            .unwrap();
    let markers = &offer["expected"]["toolDefinitions"]["Agent"]["markers"];
    assert!(markers.as_array().unwrap().contains(&Value::from("fork")));
    let recorded_case = case("fork-unset");
    let run = run(
        &recorded_case,
        Setup::default(),
        vec![
            call(&recorded_case, 0),
            text_script("msg_sub", "FORK_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ],
    );
    assert_eq!(run.requests.len(), 3);
    let first = body(&run, 0);
    let description = first["tools"][0]["description"].as_str().unwrap();
    assert_eq!(recorded(&recorded_case, 1)["agentTool"]["namesFork"], true);
    assert!(
        description.contains("subagent_type \"fork\""),
        "{description}"
    );
    assert!(description.contains("With run_in_background false"));
    check_fork(&recorded_case, &first, &body(&run, 1), 2);
    let (text, error) = result_text(&run, 2);
    assert!(!error);
    let lines: Vec<&str> = text.lines().collect();
    let recorded_lines = &recorded(&recorded_case, 3)["toolResults"][0]["handBack"]["lines"];
    assert_eq!(lines.len() as u64, recorded_lines.as_u64().unwrap());
    assert_eq!(lines[1], "  FORK_OK done");
    let recorded_stats = &recorded_case["expect"]["stdoutJson"]["subagent_stats"];
    let stats = stats(&run);
    for key in ["spawned", "requested", "completed", "by_type"] {
        assert_eq!(stats[key], recorded_stats[key], "{key}");
    }
}

#[test]
fn a_fork_keeps_the_parent_offer_on_a_model_without_tool_search() {
    let recorded_case = case("fork-unset");
    let run = ToolRun::new(
        &[
            "-p",
            "Fork the work.",
            "--model",
            "claude-3-5-sonnet-20241022",
        ],
        &Setup::default(),
        |_| {
            vec![
                call(&recorded_case, 0),
                text_script("msg_sub", "FORK_OK done"),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.requests.len(), 3);
    let parent = body(&run, 0);
    let fork = body(&run, 1);
    assert!(!tools_of(&parent).iter().any(|name| name == "ToolSearch"));
    assert_eq!(tools_of(&fork), tools_of(&parent));
    assert_eq!(fork["tools"], parent["tools"]);
}

/// The fork's first request `child` against the conversation's first request `first`, as
/// request `seq` of the recording shows it.
fn check_fork(recorded_case: &Value, first: &Value, child: &Value, seq: usize) {
    let fork = &recorded(recorded_case, seq)["fork"];
    for key in [
        "inheritsParentSystem",
        "inheritsParentTools",
        "inheritsParentMessages",
    ] {
        assert_eq!(fork[key], true, "{key}");
    }
    assert_eq!(child["system"], first["system"]);
    assert_eq!(child["tools"], first["tools"]);
    assert_eq!(child["messages"][0], first["messages"][0]);
    assert_eq!(environment(child), environment(first));
    // Model and effort are the conversation's (high, from --effort), not the call's haiku and
    // low (subagent-types-print.json, fork-unset: model and effort).
    assert_eq!(recorded(recorded_case, seq)["model"], MODEL);
    assert_eq!(recorded(recorded_case, seq)["effort"], "high");
    assert_eq!(child["model"], first["model"]);
    assert_eq!(child.get("output_config"), first.get("output_config"));
    assert_eq!(child.get("thinking"), first.get("thinking"));
    let roles: Vec<&str> = (child["messages"].as_array().unwrap().iter())
        .map(|message| message["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, strings(&recorded(recorded_case, seq)["roles"]));
    let call = &fork["callMessage"]["toolUse"];
    let sent = &child["messages"][2]["content"][0];
    assert_eq!(sent["type"], "tool_use");
    assert_eq!(sent["id"], call["id"]);
    assert_eq!(sent["input"], call["input"]);
    let last = child["messages"][3]["content"].as_array().unwrap();
    assert_eq!(last.len(), 2);
    assert_eq!(last[0]["type"], "tool_result");
    assert_eq!(last[0]["tool_use_id"], call["id"]);
    let directive = last[1]["text"].as_str().unwrap();
    let prompt = call["input"]["prompt"].as_str().unwrap();
    assert!(fork["directiveEnds"].as_str().unwrap().ends_with(prompt));
    assert!(
        directive.ends_with(&format!("\n\nDirective: {prompt}")),
        "{directive}"
    );
    // The directive's facts (directiveMarkers), each with the Ryuzi phrase that carries it.
    let pairs = [
        ("worker fork", "You are a fork of the conversation above"),
        ("parent's history", "handed its history for reference"),
        ("NOT a continuation", "you do not continue its work"),
        ("ONE directive", "the one directive"),
        ("Do NOT spawn subagents", "Start no sub-agent"),
        ("One shot", "Answer once"),
        ("Stay in scope", "Keep to the directive"),
        ("restating your task", "restates your task"),
        ("commit hashes", "commit hashes"),
    ];
    let keys: Vec<String> = pairs.iter().map(|(fact, _)| (*fact).to_owned()).collect();
    assert_eq!(keys, strings(&fork["directiveMarkers"]));
    for (fact, phrase) in pairs {
        assert!(directive.contains(phrase), "{fact}: {phrase}");
    }
}

/// AC5, the variable set: run_in_background leaves the offer, every call launches in the
/// background, and the fork, started at its call, carries the conversation up to its call.
#[test]
fn with_the_fork_variable_set_every_sub_agent_runs_in_the_background() {
    for name in ["fork-set", "fork-set-bg"] {
        let recorded_case = case(name);
        // Recorded: the fork's request comes second and its end is told in a request of its
        // own, after the main follow-up.
        let scripts = launched(
            &recorded_case,
            FORK_REQUEST,
            [
                text_script("msg_main", "MAIN_DONE"),
                text_script("msg_sub", "FORK_OK done"),
                text_script("msg_told", "TOLD"),
            ],
        );
        let run = run(&recorded_case, Setup::default(), scripts);
        assert_eq!(run.requests.len(), 4, "{name}");
        let first = body(&run, 0);
        let agent = &first["tools"][0];
        let recorded_agent = &recorded(&recorded_case, 1)["agentTool"];
        let properties: Vec<String> = (agent["input_schema"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned())
        .collect();
        assert_eq!(properties, strings(&recorded_agent["properties"]), "{name}");
        let description = agent["description"].as_str().unwrap();
        assert_eq!(recorded_agent["saysForkRunsInBackground"], true);
        assert!(description.contains("Every sub-agent runs in the background"));
        assert_eq!(recorded_agent["offersRunInBackgroundFalse"], false);
        assert!(!description.contains("run_in_background false"));
        let launch = &recorded(&recorded_case, 3)["toolResults"][0]["launch"];
        let (text, error) = result_text(&run, launched_at(&run, FORK_REQUEST, false));
        assert!(!error);
        assert_eq!(text.lines().next().unwrap(), launch["firstSentence"]);
        let fork = body(&run, launched_at(&run, FORK_REQUEST, true));
        check_fork(&recorded_case, &first, &fork, 2);
        let told = body(&run, 3)["messages"].to_string();
        assert!(
            told.contains(TOLD) && told.contains("FORK_OK done"),
            "{name}"
        );
        let recorded_stats = &recorded_case["expect"]["stdoutJson"]["subagent_stats"];
        let stats = stats(&run);
        for key in ["spawned", "requested", "started_in_background", "by_type"] {
            assert_eq!(stats[key], recorded_stats[key], "{name} {key}");
        }
    }
}

/// AC5: with the variable false, fork is an unknown type and the description does not name it.
#[test]
fn with_the_fork_variable_false_fork_is_unknown() {
    let recorded_case = case("fork-off");
    let run = run(
        &recorded_case,
        Setup::default(),
        vec![call(&recorded_case, 0), text_script("msg_m", "MAIN_DONE")],
    );
    assert_eq!(run.requests.len(), 2);
    let description = body(&run, 0)["tools"][0]["description"].clone();
    assert_eq!(recorded(&recorded_case, 1)["agentTool"]["namesFork"], false);
    assert!(!description.as_str().unwrap().contains("fork"));
    let results = recorded(&recorded_case, 2)["toolResults"]
        .as_array()
        .unwrap();
    let expected = results.last().unwrap()["text"].as_str().unwrap();
    let expected = (expected.replace("claude, ", ""), true);
    assert_eq!(result_text(&run, 1), expected);
}

/// Edge: a fork with isolation remote is refused with the recorded first sentence.
#[test]
fn a_remote_fork_is_refused() {
    let recorded_case = case("fork-remote");
    let run = run(
        &recorded_case,
        Setup::default(),
        vec![call(&recorded_case, 0), text_script("msg_m", "MAIN_DONE")],
    );
    assert_eq!(run.requests.len(), 2);
    let results = recorded(&recorded_case, 2)["toolResults"]
        .as_array()
        .unwrap();
    let recorded_text = results.last().unwrap()["text"].as_str().unwrap();
    let sentence = &recorded_text[..recorded_text.find("context.").unwrap() + "context.".len()];
    let (text, error) = result_text(&run, 1);
    assert!(error);
    assert!(text.starts_with(sentence), "{text}");
    assert_eq!(stats(&run)["spawned"], 0);
}
