//! Foreground delegation in fixtures/background/subagent-{offer,run}-print.json.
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
            &Setup::default(),
            |_| vec![],
        );
        let offered = tools == "Read";
        assert_eq!(run.offered()[0].iter().any(|t| t == "Agent"), offered);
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
    assert!(child_env.contains(common::ANNOUNCEMENT));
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
        "Agent type 'other' is not available. Available agent types: general-purpose",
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
