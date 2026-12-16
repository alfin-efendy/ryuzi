//! Paired tool hooks, h2-post-context and the two user PostToolUse recordings.
use super::pre_tool::*;
use super::*;
use crate::common::{mock::tool_use_script, OFFERED};

const CONTEXT: &str =
    include_str!("../../fixtures/extensions/posttooluse-additional-context-print.json");

fn logged(dirs: &FreshDirs) -> Vec<Value> {
    fs::read_to_string(dirs.workspace.join("logged"))
        .expect("hook stdin")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn compare_inputs(dirs: &FreshDirs, replay: &Replay, expected: &[Value]) {
    let actual = logged(dirs);
    assert_eq!(actual.len(), expected.len());
    let prompt = &actual[0]["prompt_id"];
    assert_eq!(prompt.as_str().unwrap().len(), 36);
    let session = &replay.result()["session_id"];
    let path = dirs.dir("config").join(
        dirs.entries("config")
            .into_iter()
            .find(|p| p.ends_with(&format!("{}.jsonl", session.as_str().unwrap())))
            .unwrap(),
    );
    let path: std::path::PathBuf = path.components().collect();
    for (input, mut expected) in actual.iter().zip(expected.iter().cloned()) {
        expected["prompt_id"] = prompt.clone();
        expected["session_id"] = session.clone();
        expected["cwd"] = json!(dirs.workspace);
        expected["transcript_path"] = json!(path);
        if expected["duration_ms"] == "{durationMs}" {
            assert!(input["duration_ms"].is_u64());
            expected["duration_ms"] = input["duration_ms"].clone();
        }
        assert_eq!(input.to_string(), expected.to_string());
    }
}

fn compare_requests(
    replay: &Replay,
    prompt: &str,
    call: &Value,
    result: &Value,
    note: Option<&Value>,
) {
    assert_eq!(replay.bodies.len(), 2);
    let first = &replay.bodies[0];
    let second = &replay.bodies[1];
    check(first, prompt, "");
    for body in &replay.bodies {
        assert_eq!(body["model"], "claude-opus-5-5");
        // The supported tool set is the same subset as tests/tool_loop.rs.
        let names: Vec<_> = body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, OFFERED);
    }
    assert_eq!(first["tools"], second["tools"]);
    assert_eq!(first["system"], second["system"]);
    let mut result = result.clone();
    if note.is_none() {
        result["cache_control"] = json!({"type":"ephemeral"});
    }
    let mut messages = vec![
        first["messages"][0].clone(),
        json!({"role":"system","content":first["messages"][1]["content"][0]["text"]}),
        json!({"role":"assistant","content":[{"type":"tool_use","id":call["tool_use_id"],"name":"Bash","input":call["tool_input"]}]}),
        json!({"role":"user","content":[result]}),
    ];
    messages.extend(note.cloned());
    assert_eq!(second["messages"].to_string(), json!(messages).to_string());
}

fn paired(index: usize) {
    let fixture: Value = serde_json::from_str(TOOL_HOOKS).unwrap();
    let case = &fixture["cases"][index];
    let expect = &case["expect"];
    let action = case["preToolUseAction"].as_str().unwrap();
    let code = match action {
        "ok" => "0",
        "fail1" => "1",
        "block2" => "2",
        _ => unreachable!(),
    };
    let outcome = &fixture["expected"]["byExitStatus"][code];
    let runs = &fixture["expected"]["hookRuns"];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let source = fixture["contributions"]["workspace"][".claude/settings.json"]
        .as_str()
        .unwrap();
    let settings = &source[source.find("{\n").unwrap()..];
    let settings: Value = serde_json::from_str(
        &settings
            .replace(".claude/", ".ryuzi/")
            .replace("{preToolUseAction}", action),
    )
    .unwrap();
    workspace_settings(&dirs, PROJECT, &settings);
    fs::create_dir_all(dirs.workspace.join(".ryuzi/hooks")).unwrap();
    let base: Value = serde_json::from_str(include_str!(
        "../../fixtures/extensions/session-start-and-prompt-submit-hooks-print.json"
    ))
    .unwrap();
    let script = base["contributions"]["workspace"][".claude/hooks/c10-hook.sh"]
        .as_str()
        .unwrap();
    let script = format!(
        r#"ev="$1"; act="$2"
cat >> logged
printf '%s\n' "$RYUZI" "$RYUZI_ENTRYPOINT" "$RYUZI_PROJECT_DIR" "$RYUZI_EFFORT" "$RYUZI_ENV_FILE" >> environment
if test -d marker; then echo "$ev" >> after; fi
case "$act" in{}"#,
        script
            .split_once("case \"$act\" in")
            .unwrap()
            .1
            .split_once("echo \"endMs=")
            .unwrap()
            .0
    );
    fs::write(
        dirs.workspace.join(".ryuzi/hooks/c10-hook.sh"),
        format!("{script}\nexit \"$rc\"\n"),
    )
    .unwrap();
    let stream = expect["records"].is_array();
    let replay = execute(
        &dirs,
        &json!({}),
        &[("Bash", ID, mkdir())],
        ALLOWED,
        if stream { "include" } else { "json" },
    );
    replay.check(&mkdir(), ID, code == "2");
    let ran = outcome["postToolUseRuns"].as_bool().unwrap();
    let mut inputs = vec![runs[0]["stdinJson"].clone()];
    if ran {
        inputs.push(runs[1]["stdinJson"].clone());
        assert_eq!(
            fs::read_to_string(dirs.workspace.join("after")).unwrap(),
            "PostToolUse\n"
        );
    }
    compare_inputs(&dirs, &replay, &inputs);
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("environment")).unwrap(),
        format!("1\nsdk-cli\n{}\nmedium\n\n", forward(&dirs.workspace)).repeat(inputs.len())
    );
    assert_eq!(dirs.workspace.join("marker").is_dir(), ran);
    let result: Value = serde_json::from_str(
        &outcome["secondRequestToolResult"]
            .to_string()
            .replace(".claude/", ".ryuzi/"),
    )
    .unwrap();
    compare_requests(
        &replay,
        case["argv"][1].as_str().unwrap(),
        &inputs[0],
        &result,
        None,
    );
    for (i, body) in replay.bodies.iter().enumerate() {
        let text = body.to_string();
        assert!(!text.contains("c10 PostToolUse") && !text.contains("c10 PreToolUse stdout"));
        assert_eq!(
            text.matches("c10 PreToolUse").count(),
            usize::from(code == "2" && i == 1)
        );
    }
    if stream {
        let records = expect["records"].as_array().unwrap();
        assert_eq!(replay.records.len(), records.len());
        for (i, input) in inputs.iter().enumerate() {
            let offset = 2 + i * 2;
            let response = &records[offset + 1];
            pair(
                &replay.records[offset..],
                input["hook_event_name"].as_str().unwrap(),
                response["stdout"].as_str().unwrap(),
                response["stderr"].as_str().unwrap(),
                response["exit_code"].as_i64().unwrap() as i32,
                response["outcome"].as_str().unwrap(),
            );
        }
        let user = 2 + inputs.len() * 2;
        assert_eq!(replay.records[user]["type"], "user");
        for key in ["message", "tool_result_meta", "tool_use_result"] {
            assert_eq!(
                replay.records[user][key].to_string(),
                records[user][key]
                    .to_string()
                    .replace(".claude/", ".ryuzi/")
            );
        }
    } else {
        assert_eq!(replay.records.len(), 1);
        assert!(!replay.result().to_string().contains("c10 PostToolUse"));
        for (key, value) in expect["stdoutJson"].as_object().unwrap() {
            assert_eq!(&replay.result()[key], value);
        }
    }
}

#[test]
fn exit0_json() {
    paired(0)
}
#[test]
fn exit0_stream() {
    paired(1)
}
#[test]
fn exit2_json() {
    paired(2)
}
#[test]
fn exit2_stream() {
    paired(3)
}
#[test]
fn exit1_json() {
    paired(4)
}
#[test]
fn exit1_stream() {
    paired(5)
}

fn post(dirs: &FreshDirs, body: &str) -> Value {
    let handler = script(dirs, "post", &format!("cat >> logged\n{body}\n"));
    json!({"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[handler]}]}})
}

fn echo(dirs: &FreshDirs, settings: &Value, call: &Value, expect: &Value) -> Replay {
    fs::write(state_file(dirs), trust_record(dirs)).unwrap();
    let replay = execute_with(
        dirs,
        settings,
        &[(
            "Bash",
            call["tool_use_id"].as_str().unwrap(),
            call["tool_input"].clone(),
        )],
        &[],
        "json",
        Options {
            prompt: "Run the echo command.",
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.stderr, "");
    assert_eq!(replay.records.len(), 1);
    assert_eq!(keys(replay.result()), result_keys(false));
    for (key, value) in expect["stdoutJson"].as_object().unwrap() {
        assert_eq!(&replay.result()[key], value);
    }
    compare_inputs(dirs, &replay, std::slice::from_ref(call));
    replay
}

#[test]
fn h2_post_context() {
    let fixture: Value = serde_json::from_str(CONTEXT).unwrap();
    let case = &fixture["cases"][0];
    let expect = &case["expect"];
    let dirs = FreshDirs::new();
    let local: Value = serde_json::from_str(
        fixture["contributions"]["workspace"][".claude/settings.local.json"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    workspace_settings(&dirs, LOCAL, &local);
    let output = json!({"hookSpecificOutput":case["hookSpecificOutput"]});
    let mut settings = post(&dirs, &format!("echo '{output}'"));
    settings["disableAutoMode"] = json!("disable");
    let base: Value = serde_json::from_str(TOOL_HOOKS).unwrap();
    let mut input = base["expected"]["hookRuns"][1]["stdinJson"].clone();
    input["tool_use_id"] = json!("toolu_h2_echo_1");
    input["tool_input"] = json!({"command":"echo one","description":"Echo one"});
    input["tool_response"]["stdout"] = json!("one");
    input["tool_response"]["noOutputExpected"] = json!(false);
    let replay = echo(&dirs, &settings, &input, expect);
    let reference: Value = serde_json::from_str(include_str!(
        "../../fixtures/extensions/pretooluse-two-hooks-and-timeout-print.json"
    ))
    .unwrap();
    compare_requests(
        &replay,
        "Run the echo command.",
        &input,
        &reference["expected"]["secondRequestToolResult"],
        Some(&expect["secondRequest"]["messages[4]"]),
    );
    assert!(!replay.bodies[0].to_string().contains("CONTEXT_FOUR"));
    assert_eq!(
        replay.bodies[1].to_string().matches("CONTEXT_FOUR").count(),
        1
    );
}

fn user_post(index: usize, body: &str) {
    let fixture: Value = serde_json::from_str(USER_HOOKS).unwrap();
    let expect = &fixture["cases"][index]["expect"];
    let input = &expect["hookRuns"][0]["stdinJson"];
    let dirs = FreshDirs::new();
    let mut settings = post(&dirs, body);
    settings["disableAutoMode"] = json!("disable");
    let replay = echo(&dirs, &settings, input, &fixture["expected"]);
    assert_eq!(
        replay.result()["permission_denials"],
        expect["stdoutJson"]["permission_denials"]
    );
    let command = settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let note = expect.get("secondRequestSystem").map(|note| {
        let mut note = note.clone();
        let original = expect["hookRuns"][0]["command"].as_str().unwrap();
        note["content"][0]["text"] = json!(note["content"][0]["text"]
            .as_str()
            .unwrap()
            .replace(original, command));
        note
    });
    compare_requests(
        &replay,
        "Run the echo command.",
        input,
        &expect["secondRequestToolResult"],
        note.as_ref(),
    );
    assert!(!json!(replay.bodies)
        .to_string()
        .contains("POST_OUT_EPSILON"));
}

#[test]
fn hk_post() {
    user_post(4, "printf 'POST_OUT_EPSILON\\r\\n'")
}
#[test]
fn hk_post_block() {
    user_post(5, "printf 'POST_BLOCK_ZETA\\r\\n' >&2\nexit 2")
}

#[test]
fn untrusted_project() {
    let dirs = FreshDirs::new();
    workspace_settings(
        &dirs,
        PROJECT,
        &json!({"hooks":{"PostToolUse":[{"hooks":[{"type":"command","command":"echo ran > project"}]}]}}),
    );
    let replay = run(&dirs, &post(&dirs, "echo ran > user"), ALLOWED);
    assert_eq!(replay.stderr, notice(&dirs, 1, PROJECT));
    assert!(dirs.workspace.join("user").exists());
    assert!(!dirs.workspace.join("project").exists());
}

#[test]
fn disable_all_hooks() {
    let dirs = FreshDirs::new();
    let settings = post(&dirs, "");
    let active = run(&dirs, &settings, ALLOWED);
    assert_eq!(active.tool()["is_error"], false);
    assert_eq!(logged(&dirs).len(), 1);
    let dirs = FreshDirs::new();
    let mut settings = post(&dirs, "");
    settings["disableAllHooks"] = json!(true);
    let disabled = run(&dirs, &settings, ALLOWED);
    assert_eq!(disabled.tool()["is_error"], false);
    assert!(!dirs.workspace.join("logged").exists());
}

#[test]
fn refused_and_denied() {
    let dirs = FreshDirs::new();
    let mut settings = post(&dirs, "");
    settings["hooks"]["PreToolUse"] = config(&dirs, &answer("deny"))["hooks"]["PreToolUse"].clone();
    let refused = run(&dirs, &settings, ALLOWED);
    assert!(refused.tool()["content"]
        .as_str()
        .unwrap()
        .starts_with("PreToolUse:Bash hook error:"));
    assert!(!dirs.workspace.join("logged").exists());
    let dirs = FreshDirs::new();
    let invalid = execute(
        &dirs,
        &post(&dirs, ""),
        &[("Bash", ID, json!({}))],
        ALLOWED,
        "json",
    );
    assert_eq!(invalid.tool()["is_error"], true);
    assert!(!dirs.workspace.join("logged").exists());
    let dirs = FreshDirs::new();
    let settings = post(&dirs, "");
    assert_eq!(run(&dirs, &settings, &[]).tool()["is_error"], true);
    assert!(!dirs.workspace.join("logged").exists());
    let dirs = FreshDirs::new();
    let settings = post(&dirs, "");
    assert_eq!(run(&dirs, &settings, ALLOWED).tool()["is_error"], false);
    assert_eq!(logged(&dirs).len(), 1);
}

#[test]
fn ignored_outputs_and_timeout_preserve_result_and_order() {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let handler = |matcher: &str, name: &str, body: &str| {
        let handler = script(
            &dirs,
            name,
            &format!("cat > /dev/null\necho {name} >> order\n{body}"),
        );
        json!({"matcher":matcher,"hooks":[handler]})
    };
    let context = r#"echo '{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"NEVER_SEND"}}'"#;
    let settings = json!({"hooks":{"PostToolUse":[
        handler("Write|Edit", "miss", context),
        handler("Read|Bash", "failed", &format!("{context}\nexit 1")),
        handler("*", "wrong", &context.replace("PostToolUse", "PreToolUse"))
    ]}});
    let mut timeout = handler("Bash", "timeout", &format!("{context}\nsleep 8"));
    timeout["hooks"][0]["timeout"] = json!(2);
    workspace_settings(&dirs, PROJECT, &json!({"hooks":{"PostToolUse":[timeout]}}));
    let local = handler("", "local", "echo '{NEVER_SEND'");
    workspace_settings(&dirs, LOCAL, &json!({"hooks":{"PostToolUse":[local]}}));
    let replay = execute(
        &dirs,
        &settings,
        &[("Bash", ID, mkdir())],
        ALLOWED,
        "stream",
    );
    replay.check(&mkdir(), ID, false);
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("order")).unwrap(),
        "failed\nwrong\ntimeout\nlocal\n"
    );
    assert_eq!(replay.records.len(), 5);
    assert_eq!(replay.bodies[1]["messages"].as_array().unwrap().len(), 4);
    assert!(!json!(replay.bodies).to_string().contains("NEVER_SEND"));
}

#[test]
fn two_calls_in_one_reply() {
    let dirs = FreshDirs::new();
    user(&dirs, &post(&dirs, ""));
    let mut events = tool_use_script("msg", "first", "Bash", r#"{"command":"echo one"}"#);
    let start = events.find("event: content_block_start").unwrap();
    let end = events.find("event: message_delta").unwrap();
    let next = events[start..end]
        .replace("\"index\":0", "\"index\":1")
        .replace("first", "second")
        .replace("echo one", "echo two");
    events.insert_str(end, &next);
    let path = dirs.harness().join("both.sse");
    fs::write(&path, events).unwrap();
    let replay = execute_scripts(
        &dirs,
        &[path],
        &[],
        "include",
        Options {
            prompt: "Run both.",
            model: None,
            reply: "Done.",
        },
    );
    assert_eq!(replay.bodies.len(), 2);
    let results = replay.bodies[1]["messages"][3]["content"]
        .as_array()
        .unwrap();
    let inputs = logged(&dirs);
    assert_eq!(results.len(), 2);
    assert_eq!(inputs.len(), 2);
    let events: Vec<_> = replay
        .records
        .iter()
        .filter(|r| r["type"] == "user" || r["hook_event"] == "PostToolUse")
        .collect();
    assert_eq!(events.len(), 6);
    for (i, (id, text)) in [("first", "one"), ("second", "two")]
        .into_iter()
        .enumerate()
    {
        assert_eq!(results[i]["tool_use_id"], id);
        assert_eq!(inputs[i]["tool_use_id"], id);
        assert_eq!(inputs[i]["tool_response"]["stdout"], text);
        assert_eq!(results[i]["content"], text);
        let group = &events[3 * i..3 * i + 3];
        assert_eq!(group[0]["subtype"], "hook_started");
        assert_eq!(group[1]["subtype"], "hook_response");
        assert_eq!(group[0]["hook_id"], group[1]["hook_id"]);
        assert_eq!(group[2]["message"]["content"][0]["tool_use_id"], id);
    }
}
