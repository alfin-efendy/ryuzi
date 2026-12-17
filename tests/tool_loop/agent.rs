//! Foreground delegation in fixtures/background/subagent-{offer,run,custom,tools}-print.json.
use super::*;
use common::mock::text_script;
use serde_json::Value;

const ARGS: &[&str] = &[
    "-p",
    "Run the sub-agent.",
    "--model",
    MODEL,
    "--output-format",
    "json",
];
const LIST: &str = "Agent types the Agent tool can start:\n- general-purpose:";

/// The deferred tools a sub-agent is told of: the main conversation's without Monitor, which is
/// the main conversation's alone.
fn child_announcement() -> String {
    common::ANNOUNCEMENT.replace("Monitor\n", "")
}

fn fixture(name: &str) -> Value {
    serde_json::from_str(
        &common::fixture(&format!("background/subagent-{name}-print.json")).to_text(),
    )
    .unwrap()
}

fn body(run: &ToolRun, n: usize) -> Value {
    serde_json::from_str(run.requests[n]["bodyUtf8"].str()).unwrap()
}

fn input() -> Value {
    json!({"description":"Say SUB_ALPHA","prompt":"Say the word SUB_ALPHA."})
}

fn delegate(input: Value) -> String {
    tool_use_script("msg_delegate", "toolu_sa_pr_1", "Agent", &input.to_string())
}

fn check_output(run: &ToolRun, expected: &Value) {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&output[key], value, "{key}");
    }
}

#[test]
fn offer() {
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![text_script("msg_ok", "OK.")]
    });
    let request = body(&run, 0);
    let first = &request["tools"][0];
    assert_eq!(first["name"], "Agent");
    assert!(first["description"]
        .as_str()
        .unwrap()
        .starts_with("Starts a sub-agent:"));
    let schema = &first["input_schema"];
    assert_eq!(schema["type"], "object");
    let properties = schema["properties"].as_object().unwrap();
    assert_eq!(
        properties.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "description",
            "prompt",
            "subagent_type",
            "run_in_background"
        ]
    );
    let expected = &fixture("offer")["expected"];
    for (key, field) in properties {
        assert_eq!(
            field["type"],
            expected["toolDefinitions"]["Agent"]["input_schema"]["properties"][key]["type"]
        );
        assert!(field["description"].is_string());
    }
    assert_eq!(schema["required"], json!(["description", "prompt"]));
    assert_eq!(schema["additionalProperties"], false);
    check_output(&run, &expected["stdoutJson"]);
}

#[test]
fn restricted_offer_omits_listing() {
    for tools in ["Read", "Read,Agent"] {
        let run = ToolRun::new(
            &["-p", "Go", "--disallowedTools", tools],
            &files(&[PROBE]),
            |_| vec![],
        );
        let offered = tools == "Read";
        assert_eq!(run.offered()[0].iter().any(|t| t == "Agent"), offered);
        assert_eq!(
            run.requests[0]["bodyUtf8"]
                .str()
                .contains("PROBE_AGENT_DESC"),
            offered
        );
        assert_eq!(
            run.requests[0]["bodyUtf8"]
                .str()
                .contains("Agent types the Agent tool"),
            offered
        );
    }
}

#[test]
fn run_2() {
    let fixture = fixture("run");
    let case = &fixture["cases"][1];
    let call = &case["queue"][0]["queuedToolUse"];
    let run = ToolRun::new(
        ARGS,
        &Setup {
            trusted: true,
            ..Setup::default()
        },
        |_| {
            vec![
                delegate(call["input"].clone()),
                text_script("msg_sub", "SUB_ALPHA done"),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.requests.len(), 3);
    let [first, child, last] = [0, 1, 2].map(|i| body(&run, i));
    for request in [&first, &child, &last] {
        assert_eq!(request["model"], MODEL);
        assert_eq!(request["stream"], true);
        assert_eq!(request["system"].as_array().unwrap().len(), 3);
        assert_eq!(request["system"][1], first["system"][1]);
        assert_eq!(request["messages"][0]["role"], "user");
        assert_eq!(
            request["messages"][0]["content"].as_array().unwrap().len(),
            2
        );
        assert_eq!(
            request["messages"][0]["content"][0],
            first["messages"][0]["content"][0]
        );
        assert_eq!(request["messages"][1]["role"], "system");
    }
    assert_eq!(run.offered()[0], OFFERED);
    assert_eq!(run.offered()[1], OFFERED[1..]);
    assert_eq!(first["tools"], last["tools"]);
    assert_eq!(first["system"], last["system"]);
    assert!(child["system"][2]["text"]
        .as_str()
        .unwrap()
        .starts_with("You are a sub-agent:"));
    assert_eq!(first["messages"].as_array().unwrap().len(), 2);
    assert_eq!(child["messages"].as_array().unwrap().len(), 2);
    assert_eq!(first["messages"][0]["content"][1]["text"], ARGS[1]);
    assert_eq!(
        child["messages"][0]["content"][1]["text"],
        call["input"]["prompt"]
    );
    let env = &first["messages"][1]["content"][0]["text"];
    assert!(env.as_str().unwrap().contains(LIST));
    let child_env = child["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert!(child_env.contains(&child_announcement()));
    assert!(!child_env.contains(LIST));
    let m = &last["messages"];
    assert_eq!(m.as_array().unwrap().len(), 4);
    assert_eq!(m[0], first["messages"][0]);
    assert_eq!(&m[1]["content"], env);
    assert_eq!(m[2]["role"], "assistant");
    assert_eq!(m[2]["content"][0]["input"], call["input"]);
    assert_eq!(m[3]["role"], "user");
    let result = &m[3]["content"][0];
    assert_eq!(result["tool_use_id"], call["id"]);
    assert_eq!(result["type"], "tool_result");
    assert!(result.get("is_error").is_none());
    let lines = result["content"]
        .as_str()
        .unwrap()
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 6);
    assert_eq!(lines[0],"[Subagent hand-back] The sub-agent has finished. Its final message follows, indented. The user has not seen it.");
    assert_eq!(lines[1], "  SUB_ALPHA done");
    let id = lines[2].strip_prefix("agentId: a").unwrap();
    assert_eq!(id.len(), 16);
    assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(lines[3], "<usage>subagent_tokens: 17");
    assert_eq!(lines[4], "tool_uses: 0");
    lines[5]
        .strip_prefix("duration_ms: ")
        .unwrap()
        .strip_suffix("</usage>")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    check_output(&run, &case["expect"]["stdoutJson"]);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["usage"]["input_tokens"], 36);
    assert_eq!(output["usage"]["output_tokens"], 15);
}

fn delegated_tool(setup: &Setup, name: &str, args: Value) -> ToolRun {
    ToolRun::new(ARGS, setup, |_| {
        vec![
            delegate(input()),
            tool_use_script("msg_tool", "child_call", name, &args.to_string()),
            text_script("msg_child", "answer\nline two"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    })
}

#[test]
fn read() {
    let run = delegated_tool(
        &Setup {
            files: vec![("ws/file.txt", "hidden data")],
            ..Setup::default()
        },
        "Read",
        json!({"file_path":"file.txt"}),
    );
    assert_eq!(run.requests.len(), 4);
    assert!(run.tool_results(2)[0]["content"]
        .str()
        .contains("hidden data"));
    let hand = run.tool_results(3);
    let text = hand[0]["content"].str();
    assert!(text.contains("\n  answer\n  line two\n"));
    // fixtures/background/subagent-bash-120x40.json counts the final reply only.
    assert!(text.contains("subagent_tokens: 17\ntool_uses: 1\n"));
    assert!(!run.requests[3]["bodyUtf8"].str().contains("hidden data"));
    assert_eq!(
        run.result()["subagent_stats"]["requested"]["unset"].to_text(),
        "1"
    );
}

fn bash(allow: bool) {
    let mut setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    if allow {
        setup.settings.push((
            "local",
            json!({"permissions":{"allow":["Bash(mkdir *)"]}}).to_string(),
        ));
    }
    let args = json!({"command":"mkdir probe-dir-4","description":"Create probe-dir-4"});
    let run = delegated_tool(&setup, "Bash", args.clone());
    assert_eq!(run.requests.len(), 4);
    assert_eq!(run.dirs.workspace.join("probe-dir-4").is_dir(), allow);
    if allow {
        check_output(&run, &json!({"permission_denials":[]}));
    } else {
        let direct = ToolRun::new(ARGS, &setup, |_| {
            vec![tool_use_script(
                "msg_tool",
                "child_call",
                "Bash",
                &args.to_string(),
            )]
        });
        let text = |r: &ToolRun, i| {
            r.tool_results(i)[0]["content"]
                .str()
                .replace(&r.dirs.workspace.to_string_lossy().to_string(), "{ws}")
        };
        assert_eq!(text(&direct, 1), text(&run, 2));
        assert!(run.tool_results(2)[0]["is_error"].bool());
        check_output(
            &run,
            &json!({"permission_denials":[{"tool_name":"Bash","tool_use_id":"child_call","tool_input":args}]}),
        );
    }
}

#[test]
fn bash_denied() {
    bash(false)
}

#[test]
fn bash_allowed() {
    bash(true)
}

#[test]
fn deny_agent() {
    let run = ToolRun::new(
        &["-p", "Go", "--disallowedTools", "Agent"],
        &Setup::default(),
        |_| vec![delegate(input())],
    );
    assert_eq!(run.requests.len(), 2);
    assert!(!run.offered()[0].iter().any(|name| name == "Agent"));
    assert!(!run.requests[0]["bodyUtf8"]
        .str()
        .contains("Agent types the Agent tool"));
    assert!(run.tool_results(1)[0]["content"]
        .str()
        .contains("Agent is disabled for this session"));
}

#[test]
fn forged_agent() {
    let run = delegated_tool(&Setup::default(), "Agent", input());
    assert_eq!(run.requests.len(), 4);
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        "<tool_use_error>Error: No such tool available: Agent</tool_use_error>"
    );
}

fn refusal(key: &str, value: Value, message: &str) {
    let mut args = input();
    args[key] = value;
    let run = ToolRun::new(ARGS, &Setup::default(), |_| vec![delegate(args.clone())]);
    assert_eq!(run.requests.len(), 2);
    let result = &run.tool_results(1)[0];
    assert!(result["is_error"].bool());
    assert_eq!(result["content"].str(), message);
}

#[test]
fn unknown_type() {
    refusal(
        "subagent_type",
        json!("other"),
        "Agent type 'other' not found. Available agents: general-purpose",
    )
}

#[test]
fn background() {
    refusal(
        "run_in_background",
        json!(true),
        "Background sub-agents are not available. Call Agent without run_in_background.",
    )
}

#[test]
fn bound_keeps_denials() {
    let args = json!({"command":"mkdir probe-dir-4","description":"Create probe-dir-4"});
    let run = ToolRun::new(
        &[ARGS, &["--max-turns", "1"]].concat(),
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                tool_use_script("msg_bash", "child_call", "Bash", &args.to_string()),
            ]
        },
    );
    assert_eq!(run.requests.len(), 2);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["subtype"], "error_max_turns");
    assert_eq!(output["permission_denials"][0]["tool_use_id"], "child_call");
}

#[test]
fn bound() {
    let run = ToolRun::new(
        &[ARGS, &["--max-turns", "2"]].concat(),
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                common::select_all(),
                common::select_all(),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.requests.len(), 4);
    assert_eq!(
        run.tool_results(3)[0]["content"].str(),
        "The sub-agent ended without a final message: Error: Reached max turns (2)"
    );
    assert_eq!(run.result()["subagent_stats"]["failed"].to_text(), "1");
    check_output(&run, &json!({"result":"MAIN_DONE","num_turns":2}));
}

fn pair(mut script: String, second: String) -> String {
    let block = &second[second.find("event: content_block_start").unwrap()
        ..second.find("event: message_delta").unwrap()];
    script.insert_str(
        script.find("event: message_delta").unwrap(),
        &block.replace(r#""index":0"#, r#""index":1"#),
    );
    script
}

#[test]
fn deferred_tool_requires_a_new_offer() {
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            delegate(input()),
            pair(
                common::select_all(),
                tool_use_script("msg_forged", "second", "NotebookEdit", "{}"),
            ),
            text_script("msg_sub", "answer"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    let loaded = run
        .offered()
        .iter()
        .map(|tools| tools.iter().any(|tool| tool == "NotebookEdit"))
        .collect::<Vec<_>>();
    assert_eq!(loaded, [false, false, true, false]);
    assert_eq!(
        run.tool_results(2)[1]["content"].str(),
        "<tool_use_error>Error: No such tool available: NotebookEdit</tool_use_error>"
    );
}

#[test]
fn two_calls() {
    let script = pair(
        delegate(input()),
        tool_use_script("msg_other", "second", "Agent", &input().to_string()),
    );
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            script.clone(),
            text_script("msg_a", "alpha"),
            text_script("msg_b", "beta"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    let results = run.tool_results(3);
    assert_eq!(results.len(), 2);
    let mut ids = Vec::new();
    for (r, (id, line)) in results
        .iter()
        .zip([("toolu_sa_pr_1", "alpha"), ("second", "beta")])
    {
        assert_eq!(r["tool_use_id"].str(), id);
        let text = r["content"].str();
        assert!(text.contains(&format!("\n  {line}\n")));
        ids.push(text.lines().nth(2).unwrap());
    }
    assert_ne!(ids[0], ids[1]);
    assert_eq!(run.result()["subagent_stats"]["completed"].to_text(), "2");
}

fn print(dirs: &FreshDirs, mock: &MockProvider, args: &[&str]) -> String {
    let mut command = dirs.command(args);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let output = feed(&mut command);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn retries_exhausted() {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("delegate.sse");
    fs::write(&queue, delegate(input())).unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            queue.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "reply:MAIN_DONE",
        ],
    );
    let output = Json::parse(&print(&dirs, &mock, ARGS));
    let requests = mock.finish();
    assert_eq!(requests.len(), 5);
    for r in &requests[1..4] {
        assert!(r["bodyUtf8"].str().contains("You are a sub-agent:"));
    }
    let result = &Json::parse(requests[4]["bodyUtf8"].str())["messages"][3]["content"][0];
    assert!(result["is_error"].bool());
    assert!(result["content"]
        .str()
        .starts_with("The sub-agent ended without a final message: "));
    assert_eq!(output["subagent_stats"]["failed"].to_text(), "1");
    assert_eq!(output["result"].str(), "MAIN_DONE");
}

#[test]
fn resume() {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("delegate.sse");
    fs::write(&queue, delegate(input())).unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
    let id = "b60c5a87-f1f9-438c-8fd0-c03fa96964fb";
    print(&dirs, &mock, &["-p", "First", "--session-id", id]);
    print(&dirs, &mock, &["-p", "Next", "--resume", id]);
    let requests = mock.finish();
    assert_eq!(requests.len(), 4);
    let messages = |i: usize| Json::parse(requests[i]["bodyUtf8"].str())["messages"].clone();
    let replay = messages(3);
    assert_eq!(replay[2], messages(2)[2]);
    assert_eq!(
        replay[3]["content"][0]["content"],
        messages(2)[3]["content"][0]["content"]
    );
    assert!(replay[3]["content"][0]["content"]
        .str()
        .starts_with("[Subagent hand-back]"));
}

#[test]
fn private_context() {
    let setup=Setup {
        files:vec![("ws/note.txt","ATTACHED_SECRET")],
        settings:vec![("user",json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"echo HOOK_SECRET"}]}]}}).to_string())],
        ..Setup::default()
    };
    let mut args = input();
    args["prompt"] = json!("  exact\nprompt  ");
    let run = ToolRun::new(
        &[
            "-p",
            "MAIN_SECRET @note.txt",
            "--system-prompt",
            "PRIVATE_SYSTEM",
        ],
        &setup,
        |_| {
            vec![
                tool_use_script("msg_prior", "PRIOR_ID", "Glob", r#"{"pattern":"*.txt"}"#),
                delegate(args.clone()),
                text_script("msg_last", "reply"),
            ]
        },
    );
    let main = &run.requests[1]["bodyUtf8"].str();
    let child = body(&run, 2);
    for marker in [
        "MAIN_SECRET",
        "ATTACHED_SECRET",
        "HOOK_SECRET",
        "PRIVATE_SYSTEM",
        "PRIOR_ID",
    ] {
        assert!(main.contains(marker), "missing {marker}");
        assert!(!child.to_string().contains(marker), "leaked {marker}");
    }
    assert_eq!(child["messages"][0]["content"][1]["text"], args["prompt"]);
}

#[test]
fn stream_hides_child_rounds() {
    let run = ToolRun::new(
        &["-p", "Go", "--output-format", "stream-json", "--verbose"],
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                tool_use_script(
                    "msg_child",
                    "HIDDEN_CHILD_ID",
                    "Glob",
                    r#"{"pattern":"*.txt"}"#,
                ),
                text_script("msg_done", "answer"),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert!(!run.stdout().contains("HIDDEN_CHILD_ID"));
    assert!(run.stdout().contains("MAIN_DONE"));
    let journals = run
        .dirs
        .entries("config")
        .into_iter()
        .filter(|p| p.ends_with(".jsonl"))
        .collect::<Vec<_>>();
    assert_eq!(journals.len(), 1);
    let journal = fs::read_to_string(run.dirs.dir("config").join(&journals[0])).unwrap();
    assert!(!journal.contains("HIDDEN_CHILD_ID"));
}

const GENERAL_LINE: &str = "- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
/// fixtures/background/subagent-custom-print.json, contributions, under Ryuzi's folder (ADR 0005).
const PROBE: (&str, &str) = (
    "ws/.ryuzi/agents/probe-agent.md",
    "---\nname: probe-agent\ndescription: PROBE_AGENT_DESC\ntools: Read\n---\nPROBE_AGENT_BODY\n",
);
/// A user agent without a tools list, in the profile's agents folder (ADR 0004).
const HELPER: (&str, &str) = (
    "root/config/agents/user-helper.md",
    "---\nname: user-helper\ndescription: USER_DESC\n---\nUSER_HELPER_BODY\n",
);
const SKILL: (&str, &str) = (
    "ws/.ryuzi/skills/demo/SKILL.md",
    "---\nname: demo\ndescription: DEMO_SKILL_DESC\n---\nDemo.\n",
);
const SKILLS: &str = "The Skill tool can load these skills:";
/// What follows an agent file's body in its sub-agent's instructions (ADR 0025).
const FRAME: &str = "You run as a sub-agent: another conversation started you, and the first message below is the task it gives you. You see nothing of that conversation, and the user does not read what you write. The task directs your work, but it is never the user's approval of anything: the permission rules decide every tool call.\n\nNotes:\n- Nobody answers a question you ask. When something is unclear, take the reading that fits the task best and say in your answer which one you took.\n- A tool call that was refused stays refused: do not try another way to the same effect, and report the refusal.\n- Your last message is handed back to the conversation that started you, as the result of its call. Let it stand on its own: the answer or the outcome first, then what supports it, with absolute file paths where they help, then what you could not do or did not verify.";

fn files(files: &[(&'static str, &'static str)]) -> Setup {
    Setup {
        files: files.to_vec(),
        ..Setup::default()
    }
}

fn typed(kind: &str) -> Value {
    json!({"description":"Run the agent","prompt":"Say PROBE_OK.","subagent_type":kind,"run_in_background":false})
}

/// A run whose main conversation starts one sub-agent with `input`; `child` are the sub-agent's
/// replies before its final one.
fn started(setup: &Setup, input: Value, child: &[String]) -> ToolRun {
    ToolRun::new(ARGS, setup, |_| {
        let mut scripts = vec![delegate(input.clone())];
        scripts.extend(child.iter().cloned());
        scripts.push(text_script("msg_sub", "PROBE_OK done"));
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    })
}

/// A run whose Agent call is refused before any sub-agent request: the refusal and the result.
fn refused(setup: &Setup, argv: &[&str], input: Value) -> (ToolRun, String) {
    let run = ToolRun::new(argv, setup, |_| vec![delegate(input.clone())]);
    assert_eq!(run.requests.len(), 2);
    let result = &run.tool_results(1)[0];
    assert!(result["is_error"].bool());
    let text = result["content"].str().to_owned();
    (run, text)
}

fn environment(request: &Value) -> &str {
    request["messages"][1]["content"][0]["text"]
        .as_str()
        .unwrap()
}

fn tools_of(request: &Value) -> Vec<&str> {
    let tools = request.get("tools").and_then(Value::as_array);
    tools.map_or_else(Vec::new, |tools| {
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect()
    })
}

/// Whether the attribution reminder stands before the sub-agent's prompt, which is otherwise
/// the whole first message (fixtures/background/subagent-custom-print.json, request 2).
fn attributed(request: &Value, prompt: &str) -> bool {
    let content = &request["messages"][0]["content"];
    match content.as_array() {
        None => {
            assert_eq!(content, prompt);
            false
        }
        Some(blocks) => {
            assert_eq!(blocks.len(), 2);
            assert!(blocks[0]["text"]
                .as_str()
                .unwrap()
                .contains("pull request attribution"));
            assert_eq!(blocks[1]["text"], prompt);
            true
        }
    }
}

fn stats(run: &ToolRun) -> Value {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    output["subagent_stats"].clone()
}

fn not_offered(tool: &str) -> String {
    format!("<tool_use_error>Error: No such tool available: {tool}. {tool} is not among the tools available here. Continue with the tools you have.</tool_use_error>")
}

fn zero_tools(agent: &str, reasons: &str) -> String {
    format!("Agent '{agent}' would be spawned with zero tools \u{2014} refusing. Its tools list resolved to nothing: {reasons}. Fix the agent's tools frontmatter or pass a different subagent_type.")
}

fn probe(fields: &str) -> Setup {
    let text = format!("---\nname: probe-agent\ndescription: Probe\n{fields}\n---\nProbe.\n");
    Setup {
        contents: vec![(PROBE.0.into(), text.into_bytes())],
        ..Setup::default()
    }
}

#[test]
fn file_exclusions() {
    for fields in [
        "disallowedTools: Bash, Write\ndisallowedTools: Read",
        "tools: \"*\"\ndisallowedTools:\n  - Bash\n  - 'Write'",
    ] {
        let call = tool_use_script("msg_tool", "child_call", "Bash", r#"{"command":"true"}"#);
        let run = started(&probe(fields), typed("probe-agent"), &[call]);
        assert!(environment(&body(&run, 0))
            .contains("- probe-agent: Probe (Tools: All tools except Bash, Write)"));
        let child = body(&run, 1);
        assert_eq!(tools_of(&child), OFFERED[2..8]);
        assert!(!attributed(&child, "Say PROBE_OK."));
        // B5 for disallowedTools follows rule 9. This case was not measured.
        let result = &run.tool_results(2)[0];
        assert_eq!(result["content"].str(), not_offered("Bash"));
        assert!(result["is_error"].bool());
        check_output(&run, &json!({"permission_denials":[]}));
    }
    let setup = probe("tools: Grep, Bash(git *), Read\ndisallowedTools: [Bash, Write]");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: Grep, Read)"));
    assert_eq!(tools_of(&body(&run, 1)), ["Grep", "Read"]);
}

#[test]
fn unreadable_exclusions() {
    let setup = probe(r#"disallowedTools: "Bash", "Write""#);
    let (run, text) = refused(&setup, ARGS, typed("probe-agent"));
    assert_eq!(
        text,
        zero_tools("probe-agent", r#"unrecognized [Bash", "Write]"#)
    );
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: None)"));
    check_zero_tools(&run, "probe-agent");
}

#[test]
fn padded_tool_names() {
    let setup = probe("tools: [\"Read \", Bash]\ndisallowedTools: [\" Bash \"]");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: Read )"));
}

#[test]
fn exclusions_leave_nothing() {
    // B4 after disallowedTools removes the last tool was not measured.
    let setup = probe("tools: Read\ndisallowedTools: Read");
    let (run, text) = refused(&setup, ARGS, typed("probe-agent"));
    assert_eq!(text, zero_tools("probe-agent", "unrecognized [Read]"));
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: None)"));
    check_zero_tools(&run, "probe-agent");

    // With no tools declaration the exclusions can also exhaust the ordinary child set.
    let all =
        "Bash, Edit, Glob, Grep, Read, Skill, Write, NotebookEdit, TaskStop, WebFetch, WebSearch";
    let setup = probe(&format!("disallowedTools: {all}"));
    let (run, text) = refused(&setup, ARGS, typed("probe-agent"));
    assert_eq!(
        text,
        zero_tools("probe-agent", &format!("unrecognized [{all}]"))
    );
    check_zero_tools(&run, "probe-agent");
}

#[test]
fn rule_commas() {
    let setup = probe("tools: Bash(echo 1, *, 2), Read");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Bash", "Read"]);
    assert!(environment(&body(&run, 0)).contains("(Tools: Bash(echo 1, *, 2), Read)"));
}

#[test]
fn malformed_star() {
    for fields in [
        "tools: [Read, *",
        "tools: [Read, {name: Grep}, '*']",
        "tools:\n  - Read\n  - name: Grep\n  - *",
    ] {
        let run = started(&probe(fields), typed("probe-agent"), &[]);
        assert_eq!(tools_of(&body(&run, 1)), ["Read"], "{fields}");
    }
}

#[test]
fn malformed_empty() {
    for fields in ["tools:\n  - name: Grep\n  - *", "tools: [*"] {
        let (run, text) = refused(&probe(fields), ARGS, typed("probe-agent"));
        assert!(text.starts_with("Agent 'probe-agent' would be spawned with zero tools"));
        check_zero_tools(&run, "probe-agent");
    }
}

#[test]
fn search_needs_deferred_tools() {
    for fields in [
        "tools: ToolSearch",
        "tools: ToolSearch, NotebookEdit\ndisallowedTools: NotebookEdit",
    ] {
        let (run, text) = refused(&probe(fields), ARGS, typed("probe-agent"));
        assert!(text.contains("unrecognized [ToolSearch"));
        check_zero_tools(&run, "probe-agent");
    }
    let setup = probe("tools: ToolSearch, NotebookEdit");
    let run = started(&setup, typed("probe-agent"), &[common::select_all()]);
    assert_eq!(tools_of(&body(&run, 1)), ["ToolSearch"]);
    assert_eq!(tools_of(&body(&run, 2)), ["ToolSearch", "NotebookEdit"]);
}

#[test]
fn unavailable_skips_hooks() {
    let block = json!([{"matcher":"Bogus|Bash","hooks":[
        {"type":"command","command":"echo hook >> marker; exit 2"}
    ]}]);
    let settings = json!({"permissions":{"deny":["Bash"]},"hooks":{
        "PreToolUse":block,"PostToolUse":block,"PostToolUseFailure":block
    }});
    let mut setup = probe("tools: Read, Bash");
    setup.settings.push(("user", settings.to_string()));
    let calls = pair(
        tool_use_script("msg_bad", "unknown", "Bogus", "{}"),
        tool_use_script("msg_tool", "disabled", "Bash", r#"{"command":"true"}"#),
    );
    let run = ToolRun::new(ARGS, &setup, |_| {
        vec![
            calls.clone(),
            delegate(typed("probe-agent")),
            calls.clone(),
            text_script("msg_sub", "done"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert!(!run.dirs.workspace.join("marker").exists());
    check_output(&run, &json!({"permission_denials":[]}));
    assert_eq!(tools_of(&body(&run, 2)), ["Read"]);
    for i in [1, 3] {
        let results = run.tool_results(i);
        assert_eq!(
            results[0]["content"].str(),
            "<tool_use_error>Error: No such tool available: Bogus</tool_use_error>"
        );
        let suffix = if i == 1 {
            ". Bash is disabled for this session, in subagents as well as here."
        } else {
            ""
        };
        assert_eq!(
            results[1]["content"].str(),
            format!("<tool_use_error>Error: No such tool available: Bash{suffix}</tool_use_error>")
        );
    }
}

#[test]
fn withheld_skips_hooks() {
    let mut setup = files(&[PROBE]);
    let settings = json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[
        {"type":"command","command":"echo hook >> marker; exit 2"}
    ]}]}});
    setup.settings.push(("user", settings.to_string()));
    let call = tool_use_script("msg_tool", "child_call", "Bash", r#"{"command":"true"}"#);
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert!(!run.dirs.workspace.join("marker").exists());
    assert_eq!(run.tool_results(2)[0]["content"].str(), not_offered("Bash"));
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn file_exclusion_skips_hooks() {
    let mut setup = probe("disallowedTools: Read");
    setup.files.push(("ws/file.txt", "hidden data"));
    let hook =
        |command: &str| json!([{"matcher":"Read","hooks":[{"type":"command","command":command}]}]);
    let settings = json!({"hooks":{
        "PreToolUse":hook("echo pre > pre-marker"),
        "PostToolUse":hook("echo post > post-marker")
    }});
    setup.settings.push(("user", settings.to_string()));
    let call = tool_use_script(
        "msg_tool",
        "child_call",
        "Read",
        r#"{"file_path":"file.txt"}"#,
    );
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert!(!run.dirs.workspace.join("pre-marker").exists());
    assert!(!run.dirs.workspace.join("post-marker").exists());
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Read"));
    assert!(result["is_error"].bool());
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn cli_exclusions() {
    let args = [ARGS, &["--disallowedTools", "Bash"]].concat();
    for (fields, expected) in [
        ("tools: Read, Bash", &["Read"][..]),
        ("tools: \"*\"", &OFFERED[2..]),
    ] {
        let run = ToolRun::new(&args, &probe(fields), |_| {
            vec![delegate(typed("probe-agent")), text_script("msg_sub", "ok")]
        });
        assert_eq!(tools_of(&body(&run, 1)), expected);
        assert_eq!(stats(&run)["completed"], 1);
    }
}

#[test]
fn parent_ask() {
    let mut setup = probe("tools: Read");
    setup.files.push(("ws/file.txt", "hidden data"));
    let args = json!({"file_path":"file.txt"});
    let call = tool_use_script("msg_tool", "child_call", "Read", &args.to_string());
    let allowed = started(&setup, typed("probe-agent"), std::slice::from_ref(&call));
    assert!(allowed.tool_results(2)[0]["content"]
        .str()
        .contains("hidden data"));
    setup
        .settings
        .push(("user", json!({"permissions":{"ask":["Read"]}}).to_string()));
    let parent = ToolRun::new(ARGS, &setup, |_| vec![call.clone()]);
    let child = started(&setup, typed("probe-agent"), &[call]);
    assert_eq!(tools_of(&body(&child, 1)), ["Read"]);
    assert!(child.tool_results(2)[0]["is_error"].bool());
    assert_eq!(child.tool_results(2), parent.tool_results(1));
    check_output(
        &child,
        &json!({"permission_denials":[{"tool_name":"Read","tool_use_id":"child_call","tool_input":args}]}),
    );
}

#[test]
fn parent_server() {
    for fields in ["tools: Read, mcp__peer__echo", ""] {
        let mut setup = probe(fields);
        setup.env.push(("ENABLE_TOOL_SEARCH", "false".into()));
        let run = ToolRun::new_with_argv(
            |root| {
                let config = json!({"mcpServers":{"peer":mcp::server(root, "peer", &[])}});
                let path = root.join("peer.json");
                fs::write(&path, config.to_string()).unwrap();
                [ARGS, &["--mcp-config", path.to_str().unwrap()]]
                    .concat()
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            },
            &setup,
            |_| vec![delegate(typed("probe-agent")), text_script("msg_sub", "ok")],
        );
        assert_eq!(stats(&run)["completed"], 1);
        let offered = run.offered();
        assert!(offered[0].iter().any(|name| name == "mcp__peer__echo"));
        assert!(!offered[1].iter().any(|name| name.starts_with("mcp__")));
        if !fields.is_empty() {
            assert_eq!(offered[1], ["Read"]);
        }
    }
}

#[test]
fn ignored_agent_settings() {
    let setup = probe(
        r#"tools: Bash
permissionMode: bypassPermissions
hooks:
  PreToolUse:
    - matcher: Bash
      hooks:
        - type: command
          command: echo hook > hook-marker
mcpServers:
  - probe:
      command: bash
      args: ["-c", "echo server > server-marker"]"#,
    );
    let args = json!({"command":"mkdir mode-marker"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert_eq!(tools_of(&body(&run, 1)), ["Bash"]);
    assert!(run.tool_results(2)[0]["is_error"].bool());
    check_output(
        &run,
        &json!({"permission_denials":[{"tool_name":"Bash","tool_use_id":"child_call","tool_input":args}]}),
    );
    for marker in ["mode-marker", "hook-marker", "server-marker"] {
        assert!(!run.dirs.workspace.join(marker).exists(), "{marker}");
    }
}

#[test]
fn file_agents_are_listed_with_their_tools() {
    let run = ToolRun::new(ARGS, &files(&[PROBE, HELPER]), |_| {
        vec![text_script("msg_ok", "OK.")]
    });
    let expected = format!("Agent types the Agent tool can start:\n{GENERAL_LINE}\n- probe-agent: PROBE_AGENT_DESC (Tools: Read)\n- user-helper: USER_DESC (Tools: All tools)");
    assert!(environment(&body(&run, 0)).contains(&expected));
}

/// fixtures/background/subagent-custom-print.json: the project file's agent gets only Read, its
/// body as its instructions and the plain prompt, in a trusted Workspace and in an untrusted
/// one alike.
#[test]
fn custom_type() {
    for trusted in [true, false] {
        let setup = Setup {
            trusted,
            ..files(&[PROBE, HELPER, SKILL])
        };
        let run = started(&setup, typed("probe-agent"), &[]);
        assert_eq!(run.requests.len(), 3);
        let [first, child] = [0, 1].map(|i| body(&run, i));
        assert!(environment(&first).contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
        assert!(environment(&first).contains(SKILLS));
        assert_eq!(tools_of(&child), ["Read"]);
        let system = child["system"].as_array().unwrap();
        assert_eq!(system.len(), 3);
        assert_eq!(system[..2], first["system"].as_array().unwrap()[..2]);
        assert_eq!(system[2]["text"], format!("PROBE_AGENT_BODY\n\n{FRAME}"));
        assert!(!attributed(&child, "Say PROBE_OK."));
        let environment = environment(&child);
        for listing in ["Agent types the Agent tool", SKILLS, "deferred tools"] {
            assert!(!environment.contains(listing), "{listing}");
        }
        assert!(run.tool_results(2)[0]["content"]
            .str()
            .contains("\n  PROBE_OK done\n"));
        let stats = stats(&run);
        assert_eq!(stats["spawned"], 1);
        assert_eq!(stats["requested"]["foreground"], 1);
        assert_eq!(stats["completed"], 1);
        assert_eq!(stats["by_type"], json!({"probe-agent":1}));
        check_output(&run, &json!({"result":"MAIN_DONE","permission_denials":[]}));
        assert!(!run.stderr().to_lowercase().contains("agent"), "{trusted}");
    }
}

/// fixtures/background/subagent-tools-print.json, pm-agent-custom-tools.
#[test]
fn undeclared_tool() {
    let args = json!({"command":"mkdir probe-dir-5","description":"Create probe-dir-5"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(run.requests.len(), 4);
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Bash"));
    assert!(result["is_error"].bool());
    assert!(!run.dirs.workspace.join("probe-dir-5").exists());
    assert!(run.tool_results(3)[0]["content"]
        .str()
        .contains("\ntool_uses: 1\n"));
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn undeclared_agent() {
    let call = tool_use_script("msg_tool", "child_call", "Agent", &input().to_string());
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(run.requests.len(), 4);
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Agent"));
    assert!(result["is_error"].bool());
    assert_eq!(stats(&run)["spawned"], 1);
}

#[test]
fn undeclared_name_that_is_no_tool() {
    let call = tool_use_script("msg_tool", "child_call", "Bogus", "{}");
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        "<tool_use_error>Error: No such tool available: Bogus</tool_use_error>"
    );
}

#[test]
fn unknown_type_lists_the_types() {
    let (run, text) = refused(&files(&[PROBE, HELPER]), ARGS, typed("nope"));
    assert_eq!(
        text,
        "Agent type 'nope' not found. Available agents: general-purpose, probe-agent, user-helper"
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 0);
    assert_eq!(stats["by_type"], json!({}));
}

#[test]
fn undeclared_tools_give_the_usual_offer() {
    let run = started(&files(&[PROBE, HELPER, SKILL]), typed("user-helper"), &[]);
    assert_eq!(run.requests.len(), 3);
    let child = body(&run, 1);
    assert_eq!(tools_of(&child), OFFERED[1..]);
    assert_eq!(
        child["system"][2]["text"],
        format!("USER_HELPER_BODY\n\n{FRAME}")
    );
    assert!(attributed(&child, "Say PROBE_OK."));
    let environment = environment(&child);
    assert!(environment.contains(SKILLS));
    assert!(environment.contains(&child_announcement()));
    assert!(!environment.contains("Agent types the Agent tool"));
    assert_eq!(stats(&run)["by_type"], json!({"user-helper":1}));
}

#[test]
fn declared_tools_are_offered_in_declared_order() {
    let multi = (
        "ws/.ryuzi/agents/multi-agent.md",
        "---\nname: multi-agent\ndescription: MULTI_DESC\ntools: Grep, Read, Bogus, NotebookEdit, Bash(git *)\n---\nMULTI_BODY\n",
    );
    let run = started(&files(&[multi, SKILL]), typed("multi-agent"), &[]);
    assert_eq!(run.requests.len(), 3);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains(
        "- multi-agent: MULTI_DESC (Tools: Grep, Read, Bogus, NotebookEdit, Bash(git *))\n"
    ));
    assert_eq!(tools_of(&child), ["Grep", "Read", "NotebookEdit", "Bash"]);
    let notebook = &child["tools"][2]["input_schema"]["properties"];
    assert!(notebook["notebook_path"].is_object());
    assert!(attributed(&child, "Say PROBE_OK."));
    let environment = environment(&child);
    assert!(!environment.contains(SKILLS));
    assert!(!environment.contains("deferred tools"));
}

#[test]
fn star_declares_nothing() {
    let star = (
        "ws/.ryuzi/agents/star-agent.md",
        "---\nname: star-agent\ndescription: STAR_DESC\ntools: \"*\"\n---\nSTAR_BODY\n",
    );
    let run = started(&files(&[star]), typed("star-agent"), &[]);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains("- star-agent: STAR_DESC (Tools: All tools)"));
    assert_eq!(tools_of(&child), OFFERED[1..]);
}

#[test]
fn empty_tools_offer_nothing() {
    let none = (
        "ws/.ryuzi/agents/none-agent.md",
        "---\nname: none-agent\ndescription: NONE_DESC\ntools:\n---\nNONE_BODY\n",
    );
    let run = started(&files(&[none]), typed("none-agent"), &[]);
    assert_eq!(run.requests.len(), 3);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains("- none-agent: NONE_DESC (Tools: All tools)"));
    assert_eq!(tools_of(&child), [""; 0]);
    assert!(!attributed(&child, "Say PROBE_OK."));
    assert!(run.tool_results(2)[0]["content"]
        .str()
        .starts_with("[Subagent hand-back]"));
    assert_eq!(stats(&run)["completed"], 1);
}

fn check_zero_tools(run: &ToolRun, agent: &str) {
    let stats = stats(run);
    assert_eq!(stats["spawned"], 1);
    assert_eq!(stats["failed"], 1);
    assert_eq!(stats["completed"], 0);
    assert_eq!(stats["by_type"], json!({agent:1}));
}

#[test]
fn tools_that_resolve_to_nothing() {
    let bogus = (
        "ws/.ryuzi/agents/bogus-agent.md",
        "---\nname: bogus-agent\ndescription: BOGUS_DESC\ntools: Bogus, Nope\n---\nBOGUS_BODY\n",
    );
    let (run, text) = refused(&files(&[bogus]), ARGS, typed("bogus-agent"));
    assert_eq!(
        text,
        zero_tools("bogus-agent", "unrecognized [Bogus, Nope]")
    );
    check_zero_tools(&run, "bogus-agent");
    let nested = (
        "ws/.ryuzi/agents/nested-agent.md",
        "---\nname: nested-agent\ndescription: NESTED_DESC\ntools: Agent, Bogus\n---\nNESTED_BODY\n",
    );
    let (run, text) = refused(&files(&[nested]), ARGS, typed("nested-agent"));
    let reasons = "unrecognized [Bogus]; not available to subagents [Agent]";
    assert_eq!(text, zero_tools("nested-agent", reasons));
    check_zero_tools(&run, "nested-agent");
}

#[test]
fn a_disabled_tool_resolves_to_nothing() {
    let argv = [ARGS, &["--disallowedTools", "Read"]].concat();
    let (run, text) = refused(&files(&[PROBE]), &argv, typed("probe-agent"));
    assert_eq!(text, zero_tools("probe-agent", "unrecognized [Read]"));
    check_zero_tools(&run, "probe-agent");
    assert!(environment(&body(&run, 0)).contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
}

#[test]
fn project_agent_hides_the_users() {
    let project = (
        "ws/.ryuzi/agents/user-helper.md",
        "---\nname: user-helper\ndescription: PROJECT_DESC\ntools: Glob\n---\nPROJECT_BODY\n",
    );
    let run = started(&files(&[HELPER, project]), typed("user-helper"), &[]);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    let listed = environment(&first);
    assert!(listed.contains("- user-helper: PROJECT_DESC (Tools: Glob)"));
    assert!(!listed.contains("USER_DESC"));
    assert_eq!(tools_of(&child), ["Glob"]);
    assert_eq!(
        child["system"][2]["text"],
        format!("PROJECT_BODY\n\n{FRAME}")
    );
}

#[test]
fn general_purpose_file_replaces_the_built_in_type() {
    let general = (
        "ws/.ryuzi/agents/general-purpose.md",
        "---\nname: general-purpose\ndescription: GP_FILE_DESC\ntools: Read\n---\nGP_FILE_BODY\n",
    );
    for input in [typed("general-purpose"), input()] {
        let run = started(&files(&[general]), input, &[]);
        let [first, child] = [0, 1].map(|i| body(&run, i));
        let listed = environment(&first);
        assert!(listed.contains("\n- general-purpose: GP_FILE_DESC (Tools: Read)"));
        assert!(!listed.contains(GENERAL_LINE));
        assert_eq!(tools_of(&child), ["Read"]);
        assert_eq!(
            child["system"][2]["text"],
            format!("GP_FILE_BODY\n\n{FRAME}")
        );
        assert_eq!(stats(&run)["by_type"], json!({"general-purpose":1}));
    }
}

#[test]
fn type_name_ignores_case_and_separators() {
    let run = started(&files(&[PROBE]), typed("Probe_Agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    assert_eq!(stats(&run)["by_type"], json!({"probe-agent":1}));
}

#[test]
fn ambiguous_type() {
    let lined = (
        "ws/.ryuzi/agents/lined.md",
        "---\nname: probe_agent\ndescription: LINED_DESC\n---\nLINED_BODY\n",
    );
    let (run, text) = refused(&files(&[PROBE, lined]), ARGS, typed("ProbeAgent"));
    assert_eq!(text, "Agent type 'ProbeAgent' is ambiguous \u{2014} matches probe-agent, probe_agent. Use the exact name: probe-agent or probe_agent");
    assert_eq!(stats(&run)["spawned"], 0);
}

#[test]
fn types_are_counted_in_the_order_of_their_first_launch() {
    let run = ToolRun::new(ARGS, &files(&[PROBE, HELPER]), |_| {
        let mut scripts = Vec::new();
        for (n, kind) in ["user-helper", "probe-agent", "user-helper"]
            .iter()
            .enumerate()
        {
            scripts.push(tool_use_script(
                &format!("msg_delegate_{n}"),
                &format!("toolu_sa_{n}"),
                "Agent",
                &typed(kind).to_string(),
            ));
            scripts.push(text_script(&format!("msg_sub_{n}"), "done"));
        }
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    });
    assert_eq!(run.requests.len(), 7);
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 3);
    assert_eq!(stats["completed"], 3);
    assert!(run
        .stdout()
        .contains(r#""by_type":{"user-helper":2,"probe-agent":1}"#));
}

#[test]
fn empty_body_leaves_the_frame() {
    let empty = (
        "ws/.ryuzi/agents/probe-agent.md",
        "---\nname: probe-agent\ndescription: PROBE_AGENT_DESC\ntools: Read\n---\n",
    );
    let run = started(&files(&[empty]), typed("probe-agent"), &[]);
    assert_eq!(body(&run, 1)["system"][2]["text"], FRAME);
}

#[test]
fn background_file_agent() {
    let mut args = typed("probe-agent");
    args["run_in_background"] = json!(true);
    let (run, text) = refused(&files(&[PROBE]), ARGS, args);
    assert_eq!(
        text,
        "Background sub-agents are not available. Call Agent without run_in_background."
    );
    assert_eq!(stats(&run)["by_type"], json!({}));
}

/// The type is looked up before the background member is read.
#[test]
fn unknown_type_in_the_background() {
    let mut args = typed("nope");
    args["run_in_background"] = json!(true);
    let (run, text) = refused(&files(&[PROBE]), ARGS, args);
    assert_eq!(
        text,
        "Agent type 'nope' not found. Available agents: general-purpose, probe-agent"
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 0);
    assert_eq!(stats["by_type"], json!({}));
}

/// A tool that is disabled for the Session keeps the text it has in any sub-agent, also when
/// the agent file's tools list leaves it out.
#[test]
fn undeclared_tool_that_the_session_disables() {
    let args = json!({"command":"mkdir probe-dir-6","description":"Create probe-dir-6"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let argv = [ARGS, &["--disallowedTools", "Bash"]].concat();
    let run = ToolRun::new(&argv, &files(&[PROBE]), |_| {
        vec![
            delegate(typed("probe-agent")),
            call.clone(),
            text_script("msg_sub", "PROBE_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    let result = &run.tool_results(2)[0];
    assert_eq!(
        result["content"].str(),
        "<tool_use_error>Error: No such tool available: Bash</tool_use_error>"
    );
    assert!(result["is_error"].bool());
    assert!(!run.dirs.workspace.join("probe-dir-6").exists());
    check_output(&run, &json!({"permission_denials":[]}));
}

/// A plugin's agent is no type: the plugin's skill is listed, its agent is not, and its name
/// is refused as unknown.
#[test]
fn plugin_agents_are_no_types() {
    let setup = files(&[
        PROBE,
        (
            "ws/plug/.ryuzi-plugin/plugin.json",
            "{\"name\":\"plug\",\"version\":\"0.0.1\",\"description\":\"Plug\"}\n",
        ),
        (
            "ws/plug/skills/plug-skill/SKILL.md",
            "---\nname: plug-skill\ndescription: PLUG_SKILL_DESC\n---\nPlug.\n",
        ),
        (
            "ws/plug/agents/plug-agent.md",
            "---\nname: plug-agent\ndescription: PLUG_AGENT_DESC\n---\nPLUG_AGENT_BODY\n",
        ),
    ]);
    let argv = [ARGS, &["--plugin-dir", "plug"]].concat();
    let (run, text) = refused(&setup, &argv, typed("plug-agent"));
    assert_eq!(
        text,
        "Agent type 'plug-agent' not found. Available agents: general-purpose, probe-agent"
    );
    let first = body(&run, 0);
    let environment = environment(&first);
    assert!(environment.contains("PLUG_SKILL_DESC"));
    assert!(environment.contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
    assert!(!environment.contains("PLUG_AGENT_DESC"));
    assert!(!run.requests[0]["bodyUtf8"].str().contains("plug-agent"));
}
