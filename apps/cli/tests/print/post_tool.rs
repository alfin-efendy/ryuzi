//! Paired tool hooks, h2-post-context and the two user PostToolUse recordings.
use super::pre_tool::*;
use super::*;
use crate::common::{mock::tool_use_script, OFFERED};

const CONTEXT: &str =
    include_str!("../../../../tests/fixtures/extensions/posttooluse-additional-context-print.json");

fn logged(dirs: &FreshDirs) -> Vec<Value> {
    fs::read_to_string(dirs.workspace.join("logged"))
        .expect("hook stdin")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn transcript(dirs: &FreshDirs, replay: &Replay) -> std::path::PathBuf {
    let session = &replay.result()["session_id"];
    let path = dirs.dir("config").join(
        dirs.entries("config")
            .into_iter()
            .find(|p| p.ends_with(&format!("{}.jsonl", session.as_str().unwrap())))
            .unwrap(),
    );
    path.components().collect()
}

fn journal_results(journal: &[Value]) -> Vec<&str> {
    journal
        .iter()
        .filter_map(|row| row["message"]["content"][0]["tool_use_id"].as_str())
        .collect()
}

fn compare_inputs(dirs: &FreshDirs, replay: &Replay, expected: &[Value]) {
    let actual = logged(dirs);
    assert_eq!(actual.len(), expected.len());
    let prompt = &actual[0]["prompt_id"];
    assert_eq!(prompt.as_str().unwrap().len(), 36);
    let session = &replay.result()["session_id"];
    let path = transcript(dirs, replay);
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
        "../../../../tests/fixtures/extensions/session-start-and-prompt-submit-hooks-print.json"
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
        "../../../../tests/fixtures/extensions/pretooluse-two-hooks-and-timeout-print.json"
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

/// `recorded` with the text each long one stands for, the beginning of `printed`, and `path` in
/// the saved file's place.
fn whole(recorded: &Value, printed: &str, path: &str) -> Value {
    match recorded {
        Value::String(text) => json!(text.replace(
            r"{profile}\projects\{projectKey}\{uuid}\tool-results\{id9}.txt",
            path
        )),
        Value::Object(members) if members.contains_key("startsWith") => {
            let text = &printed[..members["characters"].as_u64().unwrap() as usize];
            assert!(text.starts_with(members["startsWith"].as_str().unwrap()));
            assert!(text.ends_with(members["endsWith"].as_str().unwrap()));
            json!(text)
        }
        Value::Object(members) => members
            .iter()
            .map(|(key, value)| (key.clone(), whole(value, printed, path)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

/// Replays case `name` of bash-long-output-hook-print.json: a Bash call that printed 100,000
/// characters and ended by itself. Its result, its stream record and the hook's input are the
/// recorded ones, and the file they name, if any, holds everything.
fn long_output(name: &str) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/bash-long-output-hook-print.json"
    ))
    .unwrap();
    let mut cases = fixture["cases"].as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    let expect = &case["expect"];
    let call = &case["queue"][0]["queuedToolUse"];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let settings = case["userSettings"].to_string();
    let settings = settings.replace(r#"cat > \"$HOME/hook-input.json\""#, "cat > logged");
    let replay = execute_with(
        &dirs,
        &serde_json::from_str(&settings).unwrap(),
        &[("Bash", call["id"].as_str().unwrap(), call["input"].clone())],
        &["--allowedTools", "Bash"],
        "stream",
        Options {
            prompt: case["argv"][1].as_str().unwrap(),
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.stderr, "");
    let mut result = replay.tool().clone();
    result.as_object_mut().unwrap().remove("cache_control");
    let content = result["content"].as_str().unwrap();
    let path = content
        .split_once("Full output saved to: ")
        .map_or("", |(_, rest)| rest.lines().next().unwrap());
    let printed: String = (1..=4000)
        .map(|n| format!("LINE_{n:04}_abcdefghijklmn\n"))
        .collect();
    let same = |what: &str, actual: &Value, recorded: &Value| {
        let (actual, wanted) = (
            actual.to_string(),
            whole(recorded, &printed, path).to_string(),
        );
        let end = |text: &str| text[text.len().saturating_sub(330)..].to_owned();
        assert!(
            actual == wanted,
            "{name}, {what}: {} bytes ending {:?}, not {} ending {:?}",
            actual.len(),
            end(&actual),
            wanted.len(),
            end(&wanted)
        );
    };
    for key in ["tool_use_id", "is_error", "content"] {
        same(key, &result[key], &expect["toolResult"][key]);
    }
    let user = replay.records.iter().find(|r| r["type"] == "user").unwrap();
    same("record", &user["tool_use_result"], &expect["toolUseResult"]);
    let logged = logged(&dirs);
    assert_eq!(logged.len(), 1);
    for (key, recorded) in expect["hookInput"].as_object().unwrap() {
        same(key, &logged[0][key], recorded);
    }
    assert_eq!(path.is_empty(), expect["savedFile"].is_null());
    if !path.is_empty() {
        assert!(fs::read_to_string(path).unwrap() == printed, "{path}");
    }
}

#[test]
fn a_long_output_stops_at_the_limit_in_the_record_and_the_hooks_input() {
    long_output("hook-end");
}

#[test]
fn a_failed_commands_long_output_is_cut_alike_in_its_result_record_and_hook() {
    long_output("hook-fail");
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
    let journal = lines(&fs::read_to_string(transcript(&dirs, &replay)).unwrap());
    assert_eq!(journal_results(&journal), ["first", "second"]);
    assert!(journal
        .iter()
        .all(|row| row["attachment"]["hookName"].is_null()));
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

const SINGLE: &str =
    include_str!("../../../../tests/fixtures/extensions/posttooluse-other-tools-print.json");
const DOUBLE: &str =
    include_str!("../../../../tests/fixtures/extensions/posttooluse-two-tool-calls-print.json");

fn recorded(source: &str, name: &str) {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let fixture: Value = serde_json::from_str(source).unwrap();
    let local = &fixture["contributions"]["workspace"][".claude/settings.local.json"];
    let local = serde_json::from_str(local.as_str().unwrap()).unwrap();
    workspace_settings(&dirs, LOCAL, &local);
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    let workspace = &case["contributions"]["workspace"];
    for (file, source) in workspace.as_object().unwrap() {
        fs::write(dirs.workspace.join(file), source.as_str().unwrap()).unwrap();
    }
    let root = json!(dirs.workspace).to_string();
    let expect: Value = serde_json::from_str(
        &case["expect"]
            .to_string()
            .replace(r"{ws}\\", if cfg!(windows) { r"{ws}\\" } else { "{ws}/" })
            .replace("{ws}", &root[1..root.len() - 1]),
    )
    .unwrap();
    let profile = &case["contributions"]["profile"]["settings.json"];
    let mut settings: Value = serde_json::from_str(profile.as_str().unwrap()).unwrap();
    for (event, groups) in settings["hooks"].as_object_mut().unwrap() {
        let mut body = String::from("cat >> logged\n");
        if name == "pt-context" {
            let output = expect["hookRuns"][0]["stdout"].as_str().unwrap();
            body.push_str(&format!("printf '%s\\r\\n' '{}'\n", output.trim_end()));
        }
        groups[0]["hooks"][0] = script(&dirs, event, &body);
    }
    let mut inputs: Vec<_> = expect["hookRuns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| run["stdinJson"].clone())
        .collect();
    let mut calls = Vec::new();
    if name == "pt-fail-edit" {
        calls.push((
            "Edit",
            "tu_pt_fe_1",
            json!({"file_path":dirs.workspace.join("missing.txt"),"old_string":"a","new_string":"b"}),
        ));
    } else if name == "pt-matcher-miss" {
        calls.push(("Bash", "tu_pt_mm_1", json!({"command":"true"})));
    }
    for input in &inputs {
        let mut args = input["tool_input"].clone();
        args.as_object_mut().unwrap().remove("replace_all");
        calls.push((
            input["tool_name"].as_str().unwrap(),
            input["tool_use_id"].as_str().unwrap(),
            args,
        ));
    }
    let replay = execute_with(
        &dirs,
        &settings,
        &calls,
        &[],
        "include",
        Options {
            prompt: case["argv"][1].as_str().unwrap(),
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.stderr, "");
    assert_eq!(expect["providerRequests"], replay.bodies.len());
    let journal = lines(&fs::read_to_string(transcript(&dirs, &replay)).unwrap());
    let ids: Vec<_> = calls.iter().map(|(_, id, _)| *id).collect();
    assert_eq!(journal_results(&journal), ids);
    if inputs.is_empty() {
        assert!(!dirs.workspace.join("logged").exists());
    } else {
        if name == "pt-glob" {
            let ms = &logged(&dirs)[0]["tool_response"]["durationMs"];
            assert!(ms.is_u64());
            inputs[0]["tool_response"]["durationMs"] = ms.clone();
        }
        if name == "pt-notebook" {
            inputs[1]["tool_response"]["original_file"] = workspace["nb.ipynb"].clone();
        }
        compare_inputs(&dirs, &replay, &inputs);
    }
    check_stream(&replay, &expect);
    check_results(&replay, &expect, name);
    check_journal(&replay, &expect, &journal);
}

fn check_stream(replay: &Replay, expect: &Value) {
    let sequence: Vec<_> = replay
        .records
        .iter()
        .map(|row| match row["type"].as_str().unwrap() {
            kind @ ("system" | "result") => format!("{kind}/{}", row["subtype"].as_str().unwrap()),
            kind => kind.to_owned(),
        })
        .collect();
    assert_eq!(json!(sequence), expect["stdoutSequence"]);
    for pair in expect["stdoutHookRecords"].as_array().unwrap() {
        let at = pair["indexes"][0].as_u64().unwrap() as usize - 1;
        let start = &replay.records[at];
        let response = &replay.records[at + 1];
        let head = ["type", "subtype", "hook_id", "hook_name", "hook_event"];
        let tail = ["uuid", "session_id", "written_at"];
        let output = ["output", "stdout", "stderr", "exit_code", "outcome"];
        assert_eq!(keys(start), [&head[..], &tail].concat());
        assert_eq!(keys(response), [&head[..], &output, &tail].concat());
        assert!(start["hook_id"].is_string());
        assert_eq!(start["hook_id"], response["hook_id"]);
        for key in ["hook_name", "hook_event"] {
            assert_eq!(start[key], pair[key]);
        }
        for (key, value) in pair.as_object().unwrap() {
            if key != "indexes" {
                assert_eq!(&response[key], value);
            }
        }
    }
    for (key, value) in expect["resultRecord"].as_object().unwrap() {
        assert_eq!(&replay.result()[key], value);
    }
}

fn check_results(replay: &Replay, expect: &Value, name: &str) {
    for (i, request) in expect["toolResults"].as_array().unwrap().iter().enumerate() {
        let messages = &replay.bodies[i + 1]["messages"];
        for (j, result) in request["results"].as_array().unwrap().iter().enumerate() {
            let actual = &messages[3 + 2 * j]["content"][0];
            if result.is_string() {
                assert_eq!(actual["is_error"], false);
                assert_eq!(actual["content"], "(Bash completed with no output)");
            } else {
                assert_eq!(actual["tool_use_id"], result["tool_use_id"]);
                if result["is_error"] == true {
                    assert_eq!(actual["is_error"], true);
                } else {
                    assert!(actual.get("is_error").is_none());
                }
                // Keep Ryuzi's existing tool results, including the file-state
                // suffix and the single text result for a notebook Read.
                let expected = match (name, j) {
                    ("pt-notebook", 0) => json!("<cell id=\"cell-1\">x = 1</cell id=\"cell-1\">"),
                    ("pt-notebook", _) => json!("Updated cell cell-1 with x = 2"),
                    ("pt-write" | "pt-context", _) | ("pt-edit" | "pt-matcher-miss", 1) => {
                        let text = result["content"].as_str().unwrap();
                        json!(format!("{text} (file state is current in your context — no need to Read it back)"))
                    }
                    _ => result["content"].clone(),
                };
                assert_eq!(actual["content"], expected);
            }
        }
    }
}

// The recorded context case keeps two attachment records. Ryuzi keeps its one
// system message record for every tool; that difference is left open.
fn check_journal(replay: &Replay, expect: &Value, journal: &[Value]) {
    assert!(journal
        .iter()
        .all(|row| row["attachment"]["hookName"].is_null()));
    let notes: Vec<_> = journal
        .iter()
        .filter(|row| row["type"] == "system" && row["subtype"] == "message")
        .filter(|row| {
            row["content"]
                .as_str()
                .is_some_and(|text| text.contains(" hook additional context: "))
        })
        .collect();
    if expect.get("contextHit").is_none() {
        assert!(notes.is_empty());
        return;
    }
    let messages = &replay.bodies[1]["messages"];
    assert_eq!(messages[4]["role"], "system");
    assert_eq!(
        messages[4]["content"][0]["text"],
        expect["contextHit"]["text"]
    );
    assert_eq!(
        messages[4]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );
    assert!(messages[3]["content"][0].get("cache_control").is_none());
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["content"], expect["contextHit"]["text"]);
    let result = journal
        .iter()
        .find(|row| row["message"]["content"][0]["tool_use_id"] == "tu_pt_ctx_1")
        .unwrap();
    assert_eq!(notes[0]["parentUuid"], result["uuid"]);
}

// Every trusted source runs PostToolUse and PostToolUseFailure as PreToolUse runs.
#[test]
fn project_and_plugin_hooks_after_write_and_a_failed_bash() {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let log = |name: &str| script(&dirs, name, &format!("cat >> {name}\n"));
    let allow = json!({"permissions":{"allow":["Write","Bash"]}});
    workspace_settings(&dirs, LOCAL, &allow);
    let project = json!({"hooks":{
        "PostToolUse":[{"matcher":"Write","hooks":[log("project")]}],
        "PostToolUseFailure":[{"matcher":"Bash","hooks":[log("failure")]}]
    }});
    workspace_settings(&dirs, PROJECT, &project);
    let root = dirs.workspace.join("plugin folder");
    crate::common::plugin::write_plugin(&root, "valid");
    let body = dirs.harness().join("plugin.sh");
    fs::write(&body, "cat >> plugin\n").unwrap();
    let handler = json!({"type":"command","command":exec_bash(),"args":[forward(&body)]});
    let hooks = json!({"hooks":{"PostToolUse":[{"matcher":"Write","hooks":[handler]}]}});
    fs::write(root.join("hooks/hooks.json"), hooks.to_string()).unwrap();
    let file = dirs.workspace.join("new.txt");
    let replay = execute_with(
        &dirs,
        &json!({}),
        &[
            (
                "Write",
                "tu_write",
                json!({"file_path":file,"content":"x\n"}),
            ),
            ("Bash", "tu_false", json!({"command":"false"})),
        ],
        &["--plugin-dir", "./plugin folder"],
        "include",
        Options {
            prompt: "Write, then fail.",
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.stderr, "");
    assert_eq!(fs::read_to_string(&file).unwrap(), "x\n");
    let read = |name: &str| lines(&fs::read_to_string(dirs.workspace.join(name)).unwrap());
    for name in ["project", "plugin"] {
        let inputs = read(name);
        assert_eq!(inputs.len(), 1, "{name}");
        assert_eq!(inputs[0]["hook_event_name"], "PostToolUse");
        assert_eq!(inputs[0]["tool_use_id"], "tu_write");
        assert_eq!(inputs[0]["tool_response"]["type"], "create");
    }
    let failures = read("failure");
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0]["hook_event_name"], "PostToolUseFailure");
    assert_eq!(failures[0]["tool_use_id"], "tu_false");
    assert_eq!(failures[0]["is_interrupt"], false);
}

// Measured on the comparator, not recorded: PostToolUse and PostToolUseFailure choose their
// groups by the matcher rules of PreToolUse.
#[test]
fn matcher_lists_and_expressions_after_write_and_a_failed_bash() {
    let dirs = FreshDirs::new();
    let group = |matcher: &str, name: &str| {
        let handler = script(&dirs, name, &format!("cat >> {name}\n"));
        json!({"matcher":matcher,"hooks":[handler]})
    };
    let settings = json!({"permissions":{"allow":["Write","Bash"]},"hooks":{
        "PostToolUse":[
            group("^Wri", "expr"),
            group("Write, Read", "list"),
            group("[", "bad"),
            group("write", "case")
        ],
        "PostToolUseFailure":[
            group("B.sh", "fexpr"),
            group("Read, Bash", "flist"),
            group("^Read$", "fmiss")
        ]
    }});
    let file = dirs.workspace.join("new.txt");
    let replay = execute(
        &dirs,
        &settings,
        &[
            (
                "Write",
                "tu_write",
                json!({"file_path":file,"content":"x\n"}),
            ),
            ("Bash", "tu_false", json!({"command":"false"})),
        ],
        &[],
        "include",
    );
    assert_eq!(replay.stderr, "");
    let read = |name: &str| lines(&fs::read_to_string(dirs.workspace.join(name)).unwrap());
    for (names, event, id) in [
        (["expr", "list"], "PostToolUse", "tu_write"),
        (["fexpr", "flist"], "PostToolUseFailure", "tu_false"),
    ] {
        for name in names {
            let inputs = read(name);
            assert_eq!(inputs.len(), 1, "{name}");
            assert_eq!(inputs[0]["hook_event_name"], event, "{name}");
            assert_eq!(inputs[0]["tool_use_id"], id, "{name}");
        }
    }
    for name in ["bad", "case", "fmiss"] {
        assert!(!dirs.workspace.join(name).exists(), "{name}");
    }
}

#[test]
fn matcher_ryuzi_cannot_test_names_its_event() {
    let dirs = FreshDirs::new();
    let handler = script(&dirs, "skipped", "echo ran >> skipped");
    let groups = json!([{"matcher":"(?=x)","hooks":[handler]}]);
    let settings = json!({"hooks":{"PostToolUse":groups,"PostToolUseFailure":groups}});
    let file = dirs.workspace.join("new.txt");
    let replay = execute(
        &dirs,
        &settings,
        &[(
            "Write",
            "tu_write",
            json!({"file_path":file,"content":"x\n"}),
        )],
        &["--allowedTools", "Write"],
        "include",
    );
    assert_eq!(
        replay.stderr,
        untested("PostToolUse", "(?=x)") + &untested("PostToolUseFailure", "(?=x)")
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "x\n");
    assert!(!dirs.workspace.join("skipped").exists());
}

#[test]
fn plugin_hook_with_an_expression_matcher_after_write() {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let root = dirs.workspace.join("plugin folder");
    crate::common::plugin::write_plugin(&root, "valid");
    let body = dirs.harness().join("plugin.sh");
    fs::write(&body, "cat >> plugin\n").unwrap();
    let handler = json!({"type":"command","command":exec_bash(),"args":[forward(&body)]});
    let hooks = json!({"hooks":{"PostToolUse":[{"matcher":"Wri.e","hooks":[handler]}]}});
    fs::write(root.join("hooks/hooks.json"), hooks.to_string()).unwrap();
    let file = dirs.workspace.join("new.txt");
    let replay = execute(
        &dirs,
        &json!({}),
        &[(
            "Write",
            "tu_write",
            json!({"file_path":file,"content":"x\n"}),
        )],
        &["--plugin-dir", "./plugin folder", "--allowedTools", "Write"],
        "include",
    );
    assert_eq!(replay.stderr, "");
    let inputs = lines(&fs::read_to_string(dirs.workspace.join("plugin")).unwrap());
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0]["hook_event_name"], "PostToolUse");
    assert_eq!(inputs[0]["tool_use_id"], "tu_write");
}

#[test]
fn untrusted_project_post_hooks_withheld() {
    let dirs = FreshDirs::new();
    let handler = json!({"type":"command","command":"echo ran >> project"});
    let project = json!({"hooks":{
        "PostToolUse":[{"matcher":"Write","hooks":[handler]}],
        "PostToolUseFailure":[{"hooks":[handler]}]
    }});
    workspace_settings(&dirs, PROJECT, &project);
    let file = dirs.workspace.join("new.txt");
    let replay = execute(
        &dirs,
        &json!({}),
        &[(
            "Write",
            "tu_write",
            json!({"file_path":file,"content":"x\n"}),
        )],
        &["--allowedTools", "Write"],
        "include",
    );
    assert_eq!(replay.stderr, notice(&dirs, 2, PROJECT));
    assert_eq!(fs::read_to_string(&file).unwrap(), "x\n");
    assert!(!dirs.workspace.join("project").exists());
    assert!(!replay
        .records
        .iter()
        .any(|record| record["subtype"] == "hook_started"));
}

// Unrecorded forms: the recorded Grep members for content and count mode, and an
// image's type, path and size without its bytes.
#[test]
fn grep_modes_and_an_image_read_run_the_hook_once_each() {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\0\x01\0\0\x05\0\x01\r\n-\xb4\0\0\0\0IEND\xaeB`\x82";
    let dirs = FreshDirs::new();
    fs::create_dir(dirs.workspace.join("sub")).unwrap();
    fs::write(dirs.workspace.join("sub/a.txt"), "needle\n").unwrap();
    let image = dirs.workspace.join("dot.png");
    fs::write(&image, PNG).unwrap();
    let hook = script(&dirs, "post", "cat >> logged\n");
    let settings = json!({"hooks":{"PostToolUse":[{"matcher":"Grep|Read","hooks":[hook]}]}});
    let grep = |mode: &str| json!({"pattern":"needle","path":"sub","output_mode":mode});
    let replay = execute_with(
        &dirs,
        &settings,
        &[
            ("Grep", "tu_content", grep("content")),
            ("Grep", "tu_count", grep("count")),
            ("Read", "tu_image", json!({"file_path":image})),
        ],
        &[],
        "include",
        Options {
            prompt: "Search, then look.",
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.stderr, "");
    let inputs = logged(&dirs);
    let ids: Vec<_> = inputs
        .iter()
        .map(|input| input["tool_use_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["tu_content", "tu_count", "tu_image"]);
    for (input, mode) in inputs.iter().zip(["content", "count"]) {
        let response = &input["tool_response"];
        assert_eq!(
            keys(response),
            ["mode", "filenames", "numFiles", "totalFiles"]
        );
        assert_eq!(response["mode"], mode);
        assert_eq!(response["numFiles"], 1);
        assert_eq!(response["totalFiles"], 1);
        let name = response["filenames"][0].as_str().unwrap();
        assert!(name.ends_with("a.txt"), "{name}");
    }
    assert_eq!(
        inputs[2]["tool_response"],
        json!({"type":"image","file":{"type":"image/png","filePath":image,"originalSize":PNG.len()}})
    );
    let text = fs::read_to_string(dirs.workspace.join("logged")).unwrap();
    assert!(!text.contains("iVBOR"));
}

#[test]
fn pt_write() {
    recorded(SINGLE, "pt-write");
}

#[test]
fn pt_read() {
    recorded(SINGLE, "pt-read");
}

#[test]
fn pt_glob() {
    recorded(SINGLE, "pt-glob");
}

#[test]
fn pt_grep() {
    recorded(SINGLE, "pt-grep");
}

#[test]
fn pt_bash_true() {
    recorded(SINGLE, "pt-bash-true");
}

#[test]
fn pt_bash_mkdir() {
    recorded(SINGLE, "pt-bash-mkdir");
}

#[test]
fn pt_fail_edit() {
    recorded(SINGLE, "pt-fail-edit");
}

#[test]
fn pt_fail_bash() {
    recorded(SINGLE, "pt-fail-bash");
}

#[test]
fn pt_context() {
    recorded(SINGLE, "pt-context");
}

#[test]
fn pt_edit() {
    recorded(DOUBLE, "pt-edit");
}

#[test]
fn pt_notebook() {
    recorded(DOUBLE, "pt-notebook");
}

#[test]
fn pt_matcher_miss() {
    recorded(DOUBLE, "pt-matcher-miss");
}
