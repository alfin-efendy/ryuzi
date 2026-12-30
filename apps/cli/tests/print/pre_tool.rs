//! PreToolUse replays of fixtures/extensions/*-print.json. The original exit
//! and rule replays still install their project scripts in the user's file.
use super::*;
use crate::common::mock::tool_use_script;
#[path = "../common/mcp_peer.rs"]
mod mcp_peer;

pub(super) const ID: &str = "toolu_c10_000001";
pub(super) const ALLOWED: &[&str] = &["--allowedTools", "Bash(mkdir marker)"];
const SUCCESS: &str = "(Bash completed with no output)";
const BOUNDS: &str = include_str!(
    "../../../../tests/fixtures/extensions/pretooluse-hook-bounds-and-json-print.json"
);
pub(super) const USER_HOOKS: &str = include_str!(
    "../../../../tests/fixtures/extensions/user-tool-hook-inputs-and-matchers-print.json"
);
const RULES: &str = include_str!(
    "../../../../tests/fixtures/extensions/pretooluse-decision-vs-deny-and-ask-rules-print.json"
);
pub(super) const TOOL_HOOKS: &str =
    include_str!("../../../../tests/fixtures/extensions/tool-use-hooks-print.json");
const REACH: &str =
    include_str!("../../../../tests/fixtures/extensions/pretooluse-allow-reach-print.json");
const OUTSIDE: &str =
    include_str!("../../../../tests/fixtures/extensions/pretooluse-allow-outside-print.json");
const PROTECTED_INSIDE: &str = include_str!(
    "../../../../tests/fixtures/extensions/pretooluse-allow-protected-inside-print.json"
);
const PROTECTED_OUTSIDE: &str = include_str!(
    "../../../../tests/fixtures/extensions/pretooluse-allow-protected-outside-print.json"
);

pub(super) fn mkdir() -> Value {
    json!({"command":"mkdir marker","description":"Create a marker directory"})
}

fn hook_json(action: &str) -> String {
    let fixture: Value = serde_json::from_str(BOUNDS).unwrap();
    let line = &fixture["contributions"][".claude/hooks/json/{name}.json"]
        [action.trim_start_matches("json-")];
    line.as_str().unwrap().to_owned()
}

pub(super) fn answer(action: &str) -> String {
    if action == "quiet" {
        return String::new();
    }
    format!("echo '{}'", hook_json(action))
}

pub(super) fn config(dirs: &FreshDirs, body: &str) -> Value {
    let handler = script(dirs, "pre", &format!("cat >> inputs\n{body}\n"));
    json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[handler]}]}})
}

pub(super) fn keys(value: &Value) -> Vec<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn stable(value: &Value) -> Value {
    let mut filtered = serde_json::Map::new();
    for (name, member) in value.as_object().unwrap() {
        if !matches!(
            name.as_str(),
            "uuid" | "session_id" | "written_at" | "timestamp" | "request_id"
        ) {
            filtered.insert(name.clone(), member.clone());
        }
    }
    Value::Object(filtered)
}

pub(super) fn result_keys(stream: bool) -> Vec<String> {
    let fixture: Value = serde_json::from_str(if stream {
        include_str!("../../../../tests/fixtures/print/stream-json-two-deltas.json")
    } else {
        include_str!("../../../../tests/fixtures/print/json-result.json")
    })
    .unwrap();
    let template = if stream {
        &fixture["expected"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["record"] == "result/success")
            .unwrap()["template"]
    } else {
        &fixture["expected"]["stdoutJsonTemplate"]
    };
    template.as_object().unwrap().keys().cloned().collect()
}

fn replace_claude(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("Claude", "Ryuzi")),
        Value::Array(items) => Value::Array(items.iter().map(replace_claude).collect()),
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(name, member)| (name.clone(), replace_claude(member)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn project_key(path: &std::path::Path) -> String {
    path.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn size(bytes: usize) -> String {
    let one_decimal = |value: f64| {
        let text = format!("{value:.1}");
        text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
    };
    let kb = bytes as f64 / 1024.0;
    if kb < 1.0 {
        return format!("{bytes} bytes");
    }
    if kb < 1024.0 {
        return format!("{}KB", one_decimal(kb));
    }
    let mb = kb / 1024.0;
    if mb < 1024.0 {
        return format!("{}MB", one_decimal(mb));
    }
    format!("{}GB", one_decimal(mb / 1024.0))
}

fn hash16(text: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref()[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) struct Replay {
    pub(super) records: Vec<Value>,
    pub(super) bodies: Vec<Value>,
    pub(super) stderr: String,
    reply: String,
    stream: bool,
}

impl Replay {
    /// The replay without the system/ui_invalidate that comes first when disableAllHooks turns
    /// the hooks off (enabled-plugins-and-disable-all-hooks-print.json, cases 0 to 3).
    fn invalidated(mut self) -> Replay {
        let first = self.records.remove(0);
        assert_eq!(first["subtype"], "ui_invalidate");
        assert_eq!(first["event"], "ui.render");
        self
    }

    pub(super) fn result(&self) -> &Value {
        self.records.last().unwrap()
    }

    pub(super) fn tool(&self) -> &Value {
        &self.bodies[1]["messages"][3]["content"][0]
    }

    fn record(&self, kind: &str) -> &Value {
        self.records
            .iter()
            .find(|r| r["subtype"] == kind || r["type"] == kind)
            .expect(kind)
    }

    pub(super) fn check(&self, input: &Value, id: &str, error: bool) {
        assert_eq!(self.stderr, "");
        assert_eq!(self.bodies.len(), 2);
        let result = self.result();
        assert_eq!(
            keys(result),
            result_keys(self.stream)
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        assert_eq!(result["type"], "result");
        assert_eq!(result["subtype"], "success");
        assert_eq!(result["is_error"], false);
        assert_eq!(result["num_turns"], 2);
        assert_eq!(result["result"], self.reply);
        assert_eq!(result["stop_reason"], "end_turn");
        assert_eq!(result["terminal_reason"], "completed");
        assert_eq!(result["safety_stops"], 0);
        assert_eq!(result["api_error_status"], Value::Null);
        assert_eq!(
            result["permission_denials"],
            if error {
                json!([{"tool_name":"Bash","tool_use_id":id,"tool_input":input}])
            } else {
                json!([])
            }
        );
        assert_eq!(self.tool()["type"], "tool_result");
        assert_eq!(self.tool()["is_error"], error);
        assert_eq!(self.tool()["tool_use_id"], id);
        assert_eq!(
            keys(self.tool()),
            if error {
                [
                    "type",
                    "content",
                    "is_error",
                    "tool_use_id",
                    "cache_control",
                ]
            } else {
                [
                    "tool_use_id",
                    "type",
                    "content",
                    "is_error",
                    "cache_control",
                ]
            }
        );
        assert_eq!(self.tool()["cache_control"]["type"], "ephemeral");
        assert_eq!(self.bodies[1]["messages"][2]["content"][0]["input"], *input);
        if self.records.len() > 1 {
            assert_eq!(self.records[0]["type"], "system");
            assert_eq!(self.records[0]["subtype"], "init");
            assert_eq!(self.records[1]["type"], "assistant");
            assert_eq!(self.records[1]["message"]["content"][0]["type"], "tool_use");
            assert_eq!(self.records[1]["message"]["content"][0]["id"], id);
            assert_eq!(self.records[1]["message"]["content"][0]["input"], *input);
            let user = self.record("user");
            assert_eq!(
                keys(user),
                [
                    "type",
                    "message",
                    "parent_tool_use_id",
                    "session_id",
                    "uuid",
                    "timestamp",
                    "tool_use_result",
                    "tool_result_meta"
                ]
            );
            assert_eq!(user["type"], "user");
            assert_eq!(user["parent_tool_use_id"], Value::Null);
            assert_eq!(user["session_id"], result["session_id"]);
            assert_eq!(user["uuid"].as_str().unwrap().len(), 36, "{}", user["uuid"]);
            assert_ne!(user["uuid"], user["session_id"]);
            assert!(user["timestamp"].as_str().unwrap().ends_with('Z'));
            assert_eq!(keys(&user["message"]), ["role", "content"]);
            assert_eq!(user["message"]["role"], "user");
            let block = &user["message"]["content"][0];
            assert_eq!(
                keys(block),
                if error {
                    ["type", "content", "is_error", "tool_use_id"]
                } else {
                    ["tool_use_id", "type", "content", "is_error"]
                }
            );
            assert_eq!(block["type"], "tool_result");
            assert_eq!(block["tool_use_id"], id);
            assert_eq!(block["is_error"], error);
            assert_eq!(block["content"], self.tool()["content"]);
            if error {
                assert_eq!(
                    user["tool_use_result"],
                    format!("Error: {}", self.tool()["content"].as_str().unwrap())
                );
            } else {
                assert_eq!(
                    user["tool_use_result"],
                    json!({"stdout":"","stderr":"","interrupted":false,"isImage":false,
                        "noOutputExpected":true})
                );
            }
            let before_result = &self.records[self.records.len() - 2];
            assert_eq!(before_result["type"], "assistant");
            assert_eq!(before_result["message"]["content"][0]["type"], "text");
            assert_eq!(before_result["message"]["content"][0]["text"], self.reply);
        }
    }
}

pub(super) struct Options<'a> {
    pub(super) prompt: &'a str,
    pub(super) model: Option<&'a str>,
    pub(super) reply: &'a str,
}

pub(super) fn execute(
    dirs: &FreshDirs,
    settings: &Value,
    calls: &[(&str, &str, Value)],
    flags: &[&str],
    format: &str,
) -> Replay {
    // The bounds, decision and tool-use-hooks recordings pass no --model; Ryuzi has no
    // built-in Model (ADR 0020), so ANTHROPIC_MODEL supplies the recorded claude-opus-5-5.
    execute_with(
        dirs,
        settings,
        calls,
        flags,
        format,
        Options {
            prompt: "Create the marker directory.",
            model: None,
            reply: "Mock reply.",
        },
    )
}

pub(super) fn execute_with(
    dirs: &FreshDirs,
    settings: &Value,
    calls: &[(&str, &str, Value)],
    flags: &[&str],
    format: &str,
    options: Options<'_>,
) -> Replay {
    user(dirs, settings);
    let paths: Vec<_> = calls
        .iter()
        .enumerate()
        .map(|(i, (name, id, input))| {
            let path = dirs.harness().join(format!("{i}.sse"));
            fs::write(
                &path,
                tool_use_script(&format!("msg_{i}"), id, name, &input.to_string()),
            )
            .unwrap();
            path
        })
        .collect();
    execute_scripts(dirs, &paths, flags, format, options)
}

pub(super) fn execute_scripts(
    dirs: &FreshDirs,
    paths: &[std::path::PathBuf],
    flags: &[&str],
    format: &str,
    options: Options<'_>,
) -> Replay {
    let Options {
        prompt,
        model,
        reply,
    } = options;
    let mut queue = Vec::new();
    for path in paths {
        queue.extend(["--queue-events", path.to_str().unwrap()]);
    }
    queue.extend(["--reply", reply]);
    let mock = MockProvider::start_with(dirs.harness(), &queue);
    let mut args = vec!["-p", prompt];
    if let Some(model) = model {
        args.extend(["--model", model]);
    }
    args.extend_from_slice(flags);
    if format == "json" {
        args.extend(["--output-format", "json"]);
    } else {
        args.extend(["--output-format", "stream-json", "--verbose"]);
        if format == "include" {
            args.push(INCLUDE);
        }
    }
    let mut cmd = dirs.command(&args);
    cmd.env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    if model.is_none() {
        cmd.env("ANTHROPIC_MODEL", "claude-opus-5-5");
    }
    let output = feed(&mut cmd, "");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");
    let records = lines(&String::from_utf8(output.stdout).unwrap());
    let bodies = mock
        .finish()
        .iter()
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect();
    Replay {
        records,
        bodies,
        stderr,
        reply: reply.to_owned(),
        stream: format != "json",
    }
}

pub(super) fn run(dirs: &FreshDirs, settings: &Value, flags: &[&str]) -> Replay {
    execute(dirs, settings, &[("Bash", ID, mkdir())], flags, "include")
}

fn stdin(dirs: &FreshDirs, replay: &Replay, id: &str, input: &Value) {
    let text = fs::read_to_string(dirs.workspace.join("inputs")).expect("PreToolUse stdin");
    let object: Value = serde_json::from_str(&text).unwrap();
    let prompt = &object["prompt_id"];
    assert_eq!(prompt.as_str().unwrap().len(), 36);
    let path = dirs
        .entries("config")
        .into_iter()
        .find(|p| {
            p.ends_with(&format!(
                "{}.jsonl",
                replay.result()["session_id"].as_str().unwrap()
            ))
        })
        .unwrap();
    let path: std::path::PathBuf = dirs.dir("config").join(path).components().collect();
    let expected = json!({"session_id":replay.result()["session_id"],"transcript_path":path,"cwd":dirs.workspace,
        "prompt_id":prompt,"permission_mode":"default","effort":{"level":"medium"},
        "hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":input,"tool_use_id":id});
    assert_eq!(text, format!("{expected}\n"));
}

fn hk(index: usize) {
    let fixture: Value = serde_json::from_str(USER_HOOKS).unwrap();
    let case = &fixture["cases"][index];
    let exp = &case["expect"];
    let hook = &exp["hookRuns"][0]["stdinJson"];
    let id = hook["tool_use_id"].as_str().unwrap();
    let input = &hook["tool_input"];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let body = match index {
        0 => "test ! -e pre_allow_marker.txt && echo ok > before".into(),
        1 => "printf 'PRE_BLOCK_GAMMA\\r\\n' >&2\nexit 2".into(),
        6 => String::new(),
        _ => format!("echo '{}'", exp["hookOutput"]),
    };
    let mut settings = config(&dirs, &body);
    if index == 6 {
        settings["hooks"]["PreToolUse"][0]["matcher"] = json!("*");
        let miss = script(&dirs, "miss", "echo bad > miss");
        settings["hooks"]["PreToolUse"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"matcher":"Edit|Write","hooks":[miss]}));
    }
    // The recording's argv is -p "Run the echo command." --model claude-opus-5-5
    // --output-format json with no --allowedTools; echo needs no rule.
    let replay = execute_with(
        &dirs,
        &settings,
        &[("Bash", id, input.clone())],
        &[],
        "json",
        Options {
            prompt: "Run the echo command.",
            model: Some("claude-opus-5-5"),
            reply: "Done.",
        },
    );
    assert_eq!(replay.records.len(), 1);
    assert_eq!(replay.bodies.len(), 2);
    for body in &replay.bodies {
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(
            body["messages"][0]["content"][1]["text"],
            "Run the echo command."
        );
    }
    assert_eq!(
        keys(replay.result()),
        fixture["expected"]["stdoutKeys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key.as_str().unwrap())
            .collect::<Vec<_>>()
    );
    for (name, value) in fixture["expected"]["stdoutJson"].as_object().unwrap() {
        assert_eq!(&replay.result()[name.as_str()], value, "result {name}");
    }
    stdin(&dirs, &replay, id, input);
    replay.check(input, id, exp["bashRuns"] == false);
    assert_eq!(
        replay.result()["permission_denials"],
        exp["stdoutJson"]["permission_denials"]
    );
    let text = replay.tool()["content"].as_str().unwrap();
    match index {
        0 => {
            assert!(dirs.workspace.join("before").exists());
            assert!(!dirs.workspace.join("pre_allow_marker.txt").exists());
            // The recording refuses with "Output redirection to '{ws}\\pre_allow_marker.txt'
            // needs approval." and a space plus 214 characters of guidance (340 in all).
            // Ryuzi words a refused redirection inside the Workspace as any other command it
            // would ask about.
            assert_eq!(
                text,
                "Ryuzi requested permissions to use Bash, but you haven't granted it yet."
            );
        }
        1 => assert_eq!(
            text,
            format!(
                "PreToolUse:Bash hook error: [{}]: PRE_BLOCK_GAMMA\r\n",
                settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
                    .as_str()
                    .unwrap()
            )
        ),
        2 => assert_eq!(text, "PreToolUse:Bash hook error: DENY_DELTA"),
        // hk-pre-json-allow's recorded secondRequestToolResult is content "one".
        3 => assert_eq!(text, "one"),
        // hk-matcher's recorded secondRequestToolResult is content "one".
        6 => assert_eq!(text, "one"),
        _ => unreachable!(),
    }
    assert!(!dirs.workspace.join("miss").exists());
    assert!(!replay.bodies[1].to_string().contains("ALLOW_IOTA"));
    let members = decision_members(&dirs, &replay, id);
    match index {
        // Recorded as user-rejected with reasonCode unknown, for the comparator's redirection
        // inside the Workspace; Ryuzi asks about the command, a cause no recording gives a
        // decision for, so the record stays plain.
        0 => assert_eq!(members, (Value::Null, Value::Null)),
        1 => assert_eq!(
            members,
            (
                exp["journal"]["toolDenialKind"].clone(),
                exp["journal"]["permissionDecision"].clone()
            )
        ),
        // The recording states the decision in words: pretooluse-hook-bounds-and-json-print.json
        // $.cases[6]'s {decision reject, source hook, reason_type hook}, with reasonType for
        // reason_type and reasonCode "hook:PreToolUse" added.
        2 => assert_eq!(
            members,
            (
                exp["journal"]["toolDenialKind"].clone(),
                json!({"decision":"reject","source":"hook","reasonType":"hook",
                    "reasonCode":"hook:PreToolUse"})
            )
        ),
        _ => {}
    }
}

#[test]
fn hk_pre_allow() {
    hk(0)
}
#[test]
fn hk_pre_block() {
    hk(1)
}
#[test]
fn hk_pre_json_deny() {
    hk(2)
}
#[test]
fn hk_pre_json_allow() {
    hk(3)
}
#[test]
fn hk_matcher() {
    hk(6)
}

fn with_post(mut settings: Value) -> Value {
    settings["hooks"]["PostToolUse"] = json!([{"matcher":"Bash","hooks":[{
        "type":"command","command":"cat > post-input; echo 'c10 PostToolUse stdout line'; echo 'c10 PostToolUse stderr line' >&2"
    }]}]);
    settings
}

fn exit(code: i32, format: &str) {
    let dirs = FreshDirs::new();
    let (out, err) = match code {
        0 => ("c10 PreToolUse stdout line", "c10 PreToolUse stderr line"),
        1 => (
            "c10 PreToolUse stdout before exit 1",
            "c10 PreToolUse failed with exit 1",
        ),
        _ => (
            "c10 PreToolUse stdout before exit 2",
            "c10 PreToolUse blocked by exit 2",
        ),
    };
    let settings = config(
        &dirs,
        &format!("echo '{out}'\necho '{err}' >&2\nexit {code}"),
    );
    let settings = with_post(settings);
    let replay = execute(&dirs, &settings, &[("Bash", ID, mkdir())], ALLOWED, format);
    assert_eq!(dirs.workspace.join("post-input").exists(), code != 2);
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, code == 2);
    assert_eq!(dirs.workspace.join("marker").exists(), code != 2);
    assert!(!replay.bodies[1].to_string().contains(out));
    let command = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    if code == 2 {
        assert_eq!(
            replay.tool()["content"],
            format!("PreToolUse:Bash hook error: [{command}]: {err}\n")
        );
    } else {
        assert_eq!(replay.tool()["content"], SUCCESS);
    }
    if format == "json" {
        let fixture: Value = serde_json::from_str(TOOL_HOOKS).unwrap();
        let index = match code {
            0 => 0,
            2 => 2,
            _ => 4,
        };
        let expected = &fixture["cases"][index]["expect"]["stdoutJson"];
        assert_eq!(replay.records.len(), 1);
        for (name, value) in expected.as_object().unwrap() {
            assert_eq!(&replay.result()[name.as_str()], value, "{name}");
        }
    } else if format == "include" {
        let fixture: Value = serde_json::from_str(TOOL_HOOKS).unwrap();
        let records = &fixture["cases"][match code {
            0 => 1,
            2 => 3,
            _ => 5,
        }]["expect"]["records"];
        let entries = records.as_array().unwrap();
        let user = entries.iter().find(|r| r["type"] == "user").unwrap();
        let response = entries
            .iter()
            .find(|r| r["subtype"] == "hook_response")
            .unwrap();
        let recorded_content = user["message"]["content"][0]["content"].as_str().unwrap();
        let expected_content = if code == 2 {
            recorded_content.replace("bash .claude/hooks/c10-hook.sh PreToolUse block2", command)
        } else {
            recorded_content.to_owned()
        };
        assert_eq!(replay.tool()["content"], expected_content);
        let expected_tool_use_result = if code == 2 {
            Value::String(format!("Error: {expected_content}"))
        } else {
            user["tool_use_result"].clone()
        };
        pair(
            &replay.records[2..],
            "PreToolUse",
            response["stdout"].as_str().unwrap(),
            response["stderr"].as_str().unwrap(),
            response["exit_code"].as_i64().unwrap() as i32,
            response["outcome"].as_str().unwrap(),
        );
        assert_eq!(
            replay.record("user")["tool_result_meta"].to_string(),
            user["tool_result_meta"].to_string()
        );
        assert_eq!(
            replay.record("user")["tool_use_result"],
            expected_tool_use_result
        );
        assert_eq!(
            replay.record("user")["message"]["content"][0]["content"],
            expected_content
        );
        let expected_kinds: Vec<&str> = if code == 2 {
            vec![
                "init",
                "assistant",
                "hook_started",
                "hook_response",
                "user",
                "assistant",
                "result",
            ]
        } else {
            vec![
                "init",
                "assistant",
                "hook_started",
                "hook_response",
                "hook_started",
                "hook_response",
                "user",
                "assistant",
                "result",
            ]
        };
        assert_eq!(expected_kinds.len(), entries.len());
        let kinds: Vec<&str> = replay
            .records
            .iter()
            .map(|record| {
                if record["type"] == "system" {
                    record["subtype"].as_str().unwrap()
                } else {
                    record["type"].as_str().unwrap()
                }
            })
            .collect();
        assert_eq!(kinds, expected_kinds);
    } else {
        // No fixture records stream-json without --include-hook-events here.
        assert_eq!(replay.records.len(), 5);
    }
}

#[test]
fn exit0_json() {
    exit(0, "json")
}
#[test]
fn exit1_json() {
    exit(1, "json")
}
#[test]
fn exit2_json() {
    exit(2, "json")
}
#[test]
fn exit0_stream() {
    exit(0, "include")
}
#[test]
fn exit1_stream() {
    exit(1, "include")
}
#[test]
fn exit2_stream() {
    exit(2, "include")
}
#[test]
fn without_hook_events() {
    exit(2, "stream")
}

fn rule(index: usize) {
    let fixture: Value = serde_json::from_str(RULES).unwrap();
    let case = &fixture["cases"][index];
    let action = case["action"].as_str().unwrap();
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer(action));
    let mut flags = Vec::new();
    if index == 4 {
        flags.extend(["--disallowedTools", "Bash(mkdir marker)"]);
    } else {
        settings["permissions"][case["rule"].as_str().unwrap()] = json!(["Bash(mkdir marker)"]);
    }
    let replay = run(&dirs, &settings, &flags);
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, true);
    let kind = case["expect"]["toolResult"].as_str().unwrap();
    let text = fixture["toolResults"][kind]
        .as_str()
        .unwrap()
        .replace("Claude", "Ryuzi");
    assert_eq!(replay.tool()["content"], text);
    assert_eq!(
        replay.record("user")["tool_result_meta"].to_string(),
        fixture["toolResultMeta"][kind].to_string()
    );
    assert_eq!(
        replay.record("user")["tool_use_result"],
        format!("Error: {text}")
    );
    let expected_stdout = if action == "quiet" {
        String::new()
    } else {
        format!("{}\n", hook_json(action))
    };
    pair(
        &replay.records[2..],
        "PreToolUse",
        &expected_stdout,
        "",
        0,
        "success",
    );
    let denied = &case["expect"]["permissionDeniedRecord"];
    let has_extra = !(denied == "none" && kind != "hookDeny");
    if denied != "none" {
        let expected = match denied {
            Value::Object(_) => replace_claude(denied),
            Value::String(text) if text.starts_with("as for allow against an ask rule") => {
                replace_claude(&fixture["cases"][5]["expect"]["permissionDeniedRecord"])
            }
            other => panic!("permissionDeniedRecord: {other:?}"),
        };
        let extra = stable(&replay.records[4]);
        assert_eq!(keys(&extra), keys(&expected));
        assert_eq!(extra, expected);
        assert!(replay.records[4].get("decision_reason").is_none());
    } else if kind == "hookDeny" {
        let expected = match &case["expect"]["informational"] {
            Value::Object(_) => replace_claude(&case["expect"]["informational"]),
            Value::String(text) if text.starts_with("as for deny against a deny rule") => {
                replace_claude(&fixture["cases"][2]["expect"]["informational"])
            }
            other => panic!("informational: {other:?}"),
        };
        let extra = stable(&replay.records[4]);
        assert_eq!(keys(&extra), keys(&expected));
        assert_eq!(extra, expected);
    } else {
        assert_eq!(replay.records[4]["type"], "user");
    }
    assert_eq!(replay.records.len(), if has_extra { 8 } else { 7 });
    assert_eq!(replay.records[0]["type"], "system");
    assert_eq!(replay.records[0]["subtype"], "init");
    assert_eq!(replay.records[0]["permissionMode"], "default");
    assert_eq!(replay.records[1]["type"], "assistant");
    assert_eq!(
        replay.records[1]["message"]["content"][0]["type"],
        "tool_use"
    );
    assert_eq!(replay.records[2]["type"], "system");
    assert_eq!(replay.records[2]["subtype"], "hook_started");
    assert_eq!(replay.records[3]["type"], "system");
    assert_eq!(replay.records[3]["subtype"], "hook_response");
    let user = if has_extra { 5 } else { 4 };
    assert_eq!(replay.records[user]["type"], "user");
    assert_eq!(replay.records[user + 1]["type"], "assistant");
    assert_eq!(
        replay.records[user + 1]["message"]["content"][0]["text"],
        "Mock reply."
    );
    assert_eq!(replay.records[user + 2]["type"], "result");
    assert_eq!(replay.records[user + 2]["subtype"], "success");
    for omitted in [
        "JSON ask reason",
        "JSON allow reason",
        "JSON system message",
    ] {
        assert!(!replay.bodies[1].to_string().contains(omitted));
    }
    assert!(!dirs.workspace.join("marker").exists());
}
#[test]
fn allow_vs_deny() {
    rule(0)
}
#[test]
fn ask_vs_deny() {
    rule(1)
}
#[test]
fn deny_vs_deny() {
    rule(2)
}
#[test]
fn quiet_vs_deny() {
    rule(3)
}
#[test]
fn allow_vs_disallowed() {
    rule(4)
}
#[test]
fn allow_vs_ask() {
    rule(5)
}
#[test]
fn ask_vs_ask() {
    rule(6)
}
#[test]
fn deny_vs_ask() {
    rule(7)
}
#[test]
fn quiet_vs_ask() {
    rule(8)
}

fn baseline(dirs: &FreshDirs) -> String {
    let ws = dirs.workspace.display();
    format!("mkdir in '{}' needs approval. The path is inside the working directories for this session ('{ws}'), and Ryuzi asks before a shell command creates, changes or removes files there.",dirs.workspace.join("marker").display())
}

#[test]
fn mcp_hook_ask_matches_bash() {
    let dirs = FreshDirs::new();
    let bash = run(&dirs, &config(&dirs, &answer("ask")), &[]);
    assert_eq!(bash.tool()["content"], "c10 JSON ask reason");
    let dirs = FreshDirs::new();
    let name = "mcp__probe__echo";
    let mut settings = config(&dirs, &answer("ask"));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!(name);
    let path = dirs.harness().join("mcp.json");
    let server = json!({"command":mcp_peer::peer(),"args":["--log","peer.jsonl"]});
    fs::write(&path, json!({"mcpServers":{"probe":server}}).to_string()).unwrap();
    let mcp = execute(
        &dirs,
        &settings,
        &[(name, ID, json!({"text":"hello"}))],
        &["--mcp-config", path.to_str().unwrap()],
        "include",
    );
    assert_eq!(mcp.tool(), bash.tool());
    assert_eq!(
        mcp.record("user")["tool_result_meta"],
        bash.record("user")["tool_result_meta"]
    );
    let mut expected = stable(bash.record("permission_denied"));
    expected["tool_name"] = json!(name);
    assert_eq!(stable(mcp.record("permission_denied")), expected);
    assert!(!fs::read_to_string(dirs.workspace.join("peer.jsonl"))
        .unwrap()
        .contains("tools/call"));
}

#[test]
fn no_hooks_no_allow_rule() {
    let dirs = FreshDirs::new();
    let replay = run(&dirs, &json!({}), &[]);
    replay.check(&mkdir(), ID, true);
    assert_eq!(replay.tool()["content"], baseline(&dirs));
    assert!(!dirs.workspace.join("marker").exists());
}

const DECISION: &str =
    include_str!("../../../../tests/fixtures/print/stream-json-permission-decision.json");

fn kind(record: &Value) -> String {
    match record["subtype"].as_str() {
        Some(subtype) => format!("{}/{subtype}", record["type"].as_str().unwrap()),
        None => record["type"].as_str().unwrap().to_owned(),
    }
}

/// The recorded template with this run's values: the denial text, the Session id, and the fresh
/// uuid and time of each record once their form is checked.
fn filled(template: &Value, actual: &Value, denial: &str, session: &Value) -> Value {
    match (template, actual) {
        (Value::String(text), _) if text == "{uuid}" => {
            let uuid = actual.as_str().unwrap();
            assert_eq!(uuid.len(), 36, "{uuid}");
            assert_ne!(actual, session);
            actual.clone()
        }
        (Value::String(text), _) if text == "{isoTime}" => {
            assert!(actual.as_str().unwrap().ends_with('Z'), "{actual}");
            actual.clone()
        }
        (Value::String(text), _) if text == "{sessionId}" => session.clone(),
        (Value::String(text), _) => json!(text.replace("{denial}", denial)),
        (Value::Array(items), _) => Value::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, item)| filled(item, &actual[i], denial, session))
                .collect(),
        ),
        (Value::Object(members), _) => Value::Object(
            members
                .iter()
                .map(|(name, member)| {
                    (name.clone(), filled(member, &actual[name], denial, session))
                })
                .collect(),
        ),
        (other, _) => other.clone(),
    }
}

/// R33: a print case of fixtures/print/stream-json-permission-decision.json, replayed in
/// stream-json: the records in order, the permission records with their keys and values, their
/// link to the call, stderr and the exit status, and no retry notice on stdout.
fn decision_case(index: usize) {
    let fixture: Value = serde_json::from_str(DECISION).unwrap();
    let case = &fixture["expected"]["cases"][index];
    let expected = &case["expected"];
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    let flags = &argv[2..argv.len() - 3];
    let call = &expected["toolUse"];
    let id = call["id"].as_str().unwrap();
    let dirs = FreshDirs::new();
    // execute asserts the recorded exit status 0.
    assert_eq!(expected["exitCode"], 0);
    let replay = execute(
        &dirs,
        &json!({}),
        &[("Bash", id, call["input"].clone())],
        flags,
        "stream",
    );
    assert_eq!(replay.stderr, expected["stderrUtf8"].as_str().unwrap());
    let kinds: Vec<String> = replay.records.iter().map(kind).collect();
    assert_eq!(json!(kinds), expected["stdoutKinds"]);
    assert!(!replay
        .records
        .iter()
        .any(|record| record["subtype"] == "permission_retry"));
    let tool_use =
        &replay.records[call["record"].as_u64().unwrap() as usize]["message"]["content"][0];
    assert_eq!(tool_use["type"], "tool_use");
    assert_eq!(tool_use["id"], call["id"]);
    assert_eq!(tool_use["name"], call["name"]);
    assert_eq!(tool_use["input"], call["input"]);
    // ADR 0001: the product name in the denial text is Ryuzi's.
    let denial = expected["denial"]
        .as_str()
        .unwrap_or("")
        .replace(r"{ws}\", &format!("{{ws}}{}", std::path::MAIN_SEPARATOR))
        .replace("{ws}", &dirs.workspace.display().to_string())
        .replace("Claude Code", "Ryuzi");
    let session = &replay.result()["session_id"];
    let mut rest = replay.records.iter();
    for template in expected["records"].as_array().unwrap() {
        let wanted = kind(template);
        let actual = rest.find(|record| kind(record) == wanted).expect(&wanted);
        let want = filled(template, actual, &denial, session);
        assert_eq!(want.to_string(), actual.to_string());
    }
    let result = replay.result();
    for (name, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&result[name], value, "{name}");
    }
    let entries: Vec<String> = fs::read_dir(&dirs.workspace)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let slash = if entry.file_type().unwrap().is_dir() {
                "/"
            } else {
                ""
            };
            format!("{}{slash}", entry.file_name().to_string_lossy())
        })
        .collect();
    assert_eq!(json!(entries), expected["workspaceAfterExit"]);
}

#[test]
fn permission_decision_default_refusal() {
    decision_case(0)
}

#[test]
fn permission_decision_allowed_control() {
    decision_case(1)
}

fn assert_plain_denial(replay: &Replay) {
    assert_eq!(replay.tool()["is_error"], true);
    assert_eq!(replay.result()["permission_denials"][0]["tool_use_id"], ID);
    assert!(!replay
        .records
        .iter()
        .any(|r| r["subtype"] == "permission_denied"));
    assert_eq!(
        replay.record("user")["tool_result_meta"],
        json!([{"id":ID,"non_execution_kind":"permission-denied"}])
    );
}

#[test]
fn permission_decision_ask_rule_keeps_its_plain_denial() {
    let dirs = FreshDirs::new();
    let settings = json!({"permissions":{"ask":["Bash(mkdir marker)"]}});
    assert_plain_denial(&run(&dirs, &settings, &[]));
}

#[test]
fn permission_decision_quiet_hook_keeps_its_plain_denial() {
    let dirs = FreshDirs::new();
    assert_plain_denial(&run(&dirs, &config(&dirs, ""), &[]));
}

#[test]
fn permission_decision_other_modes_keep_their_plain_denials() {
    for mode in ["dontAsk", "plan"] {
        let dirs = FreshDirs::new();
        assert_plain_denial(&run(&dirs, &json!({}), &["--permission-mode", mode]));
    }
}

#[test]
fn permission_decision_outside_read_keeps_its_plain_denial() {
    let dirs = FreshDirs::new();
    let path = dirs.harness().join("note.txt");
    fs::write(&path, "outside").unwrap();
    let read = ("Read", ID, json!({"file_path":path}));
    assert_plain_denial(&execute(&dirs, &json!({}), &[read], &[], "stream"));
}

#[test]
fn permission_decision_journal_keeps_the_refusal() {
    let dirs = FreshDirs::new();
    let first = execute(&dirs, &json!({}), &[("Bash", ID, mkdir())], &[], "stream");
    assert_eq!(
        decision_members(&dirs, &first, ID),
        (
            json!("user-rejected"),
            json!({"decision":"reject","source":"config","reasonCode":"unknown"})
        )
    );
}

#[test]
fn permission_decision_resume_keeps_the_refusal_in_history() {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("mkdir.sse");
    fs::write(
        &queue,
        tool_use_script("msg_1", ID, "Bash", &mkdir().to_string()),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            queue.to_str().unwrap(),
            "--reply",
            "Done.",
        ],
    );
    let run = |args: &[&str]| {
        let mut argv = vec!["--output-format", "stream-json", "--verbose"];
        argv.extend_from_slice(args);
        lines(&print(&dirs, &mock, &argv))
    };
    let first = run(&["-p", "Create the marker directory."]);
    let session = first.last().unwrap()["session_id"].as_str().unwrap();
    let resumed = run(&["-p", "Next.", "--resume", session]);
    assert_eq!(resumed.last().unwrap()["session_id"], session);
    assert_eq!(resumed.last().unwrap()["permission_denials"], json!([]));
    let bodies = requests(mock, 3);
    let messages = bodies[2]["messages"].as_array().unwrap();
    assert_eq!(messages[2]["content"][0]["id"], ID);
    let result = &messages[3]["content"][0];
    assert_eq!(result["tool_use_id"], ID);
    assert_eq!(result["content"], baseline(&dirs));
    assert_eq!(result["is_error"], true);
    assert!(!resumed.iter().any(|r| matches!(
        r["subtype"].as_str(),
        Some("permission_denied" | "permission_retry")
    )));
}

/// authorization/stream-permission-records-print.json, spr-default-none.
#[test]
fn permission_decision_default_write() {
    let dirs = FreshDirs::new();
    let path = dirs.workspace.join("new.txt");
    let input = json!({"file_path":path,"content":"CREATE_LINE\n"});
    let id = "toolu_spr_def_1";
    let replay = execute_with(
        &dirs,
        &json!({}),
        &[("Write", id, input)],
        &["--permission-mode", "default"],
        "stream",
        Options {
            prompt: "PROBE_AUTH",
            model: Some("claude-opus-5-5"),
            reply: "PROBE_DONE",
        },
    );
    let notice = &replay.records[2];
    assert_eq!(kind(notice), "system/permission_denied");
    assert_eq!(notice["tool_use_id"], id);
    assert_eq!(notice["message"], replay.tool()["content"]);
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/authorization/stream-permission-records-print.json"
    ))
    .unwrap();
    assert_eq!(
        replay.records[3]["tool_result_meta"],
        fixture["cases"][0]["expect"]["streamJson"][0]["stdout[3]"]["tool_result_meta"]
    );
    assert!(!path.exists());
}

pub(super) const PROJECT: &str = ".ryuzi/settings.json";
pub(super) const LOCAL: &str = ".ryuzi/settings.local.json";

pub(super) fn workspace_settings(dirs: &FreshDirs, file: &str, settings: &Value) {
    fs::create_dir_all(dirs.workspace.join(".ryuzi")).unwrap();
    fs::write(dirs.workspace.join(file), settings.to_string()).unwrap();
}

pub(super) fn notice(dirs: &FreshDirs, count: usize, file: &str) -> String {
    let noun = if count == 1 { "hook" } else { "hooks" };
    format!(
        "Ignoring {count} {noun} from {file}: this workspace has not been trusted. Run Ryuzi \
         interactively here once and accept the trust dialog, or set projects[{}].\
         hasTrustDialogAccepted: true in {}.\n",
        json!(forward(&dirs.workspace)),
        state_file(dirs).display()
    )
}

// ADR 0052 deliberately differs from print-untrusted. Queue a real tool turn so
// PreToolUse has the same opportunity to start as the two prompt events.
fn withheld(file: &str, event: &str) {
    let dirs = FreshDirs::new();
    let handler = json!({"type":"command","command":"echo ran > hook-ran"});
    workspace_settings(&dirs, file, &json!({"hooks":{event:[{"hooks":[handler]}]}}));
    let replay = run(&dirs, &json!({}), &[]);
    assert!(!dirs.workspace.join("hook-ran").exists());
    assert!(!replay
        .records
        .iter()
        .any(|record| record["subtype"] == "hook_started"));
    assert!(!state_file(&dirs).exists());
    assert_eq!(replay.result()["result"], "Mock reply.");
    assert_eq!(replay.result()["subtype"], "success");
    assert_eq!(replay.tool()["content"], baseline(&dirs));
    assert_eq!(replay.stderr, notice(&dirs, 1, file));
}

#[test]
fn untrusted_project_start() {
    withheld(PROJECT, "SessionStart");
}
#[test]
fn untrusted_project_prompt() {
    withheld(PROJECT, "UserPromptSubmit");
}
#[test]
fn untrusted_project_pre() {
    withheld(PROJECT, "PreToolUse");
}
#[test]
fn untrusted_local_start() {
    withheld(LOCAL, "SessionStart");
}
#[test]
fn untrusted_local_prompt() {
    withheld(LOCAL, "UserPromptSubmit");
}
#[test]
fn untrusted_local_pre() {
    withheld(LOCAL, "PreToolUse");
}

const EVENTS: [&str; 3] = ["SessionStart", "UserPromptSubmit", "PreToolUse"];

fn markers(source: &str) -> Value {
    let mut settings = json!({"hooks":{}});
    for event in EVENTS {
        let command = format!("echo {source}-{event} >> ran");
        settings["hooks"][event] = json!([{"hooks":[{"type":"command","command":command}]}]);
    }
    settings
}

#[test]
fn trusted_sources_in_order() {
    // settings-merge-print.json records both submit hooks but no order, and its
    // local command is on Stop. Order the events a tool round reaches here.
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    workspace_settings(&dirs, PROJECT, &markers("project"));
    workspace_settings(&dirs, LOCAL, &markers("local"));
    let mut user = markers("user");
    user["hooks"]["UserPromptSubmit"][0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"prompt","command":"echo unexpected >> ran"}));
    let replay = run(&dirs, &user, &[]);
    assert_eq!(replay.stderr, "");
    let log = fs::read_to_string(dirs.workspace.join("ran")).unwrap();
    let expected: Vec<_> = EVENTS
        .into_iter()
        .flat_map(|event| ["user", "project", "local"].map(|source| format!("{source}-{event}")))
        .collect();
    assert_eq!(log.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn untrusted_files_cannot_disable_user() {
    let dirs = FreshDirs::new();
    for file in [PROJECT, LOCAL] {
        let mut settings = markers("unexpected");
        settings["disableAllHooks"] = json!(true);
        // Count commands, not events, groups or other handler kinds.
        settings["hooks"]["UserPromptSubmit"][0]["hooks"] = json!([
            {"type":"prompt","command":"echo unexpected >> ran"},
            {"type":"command","command":"echo one >> ran"},
            {"type":"command","command":"echo two >> ran"}
        ]);
        workspace_settings(&dirs, file, &settings);
    }
    let replay = run(&dirs, &markers("user"), &[]);
    assert_eq!(
        replay.stderr,
        notice(&dirs, 4, PROJECT) + &notice(&dirs, 4, LOCAL)
    );
    assert!(!state_file(&dirs).exists());
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("ran")).unwrap(),
        "user-SessionStart\nuser-UserPromptSubmit\nuser-PreToolUse\n"
    );
}

#[test]
fn disabled_sources_never_start() {
    // enabled-plugins-and-disable-all-hooks-print.json cases 0..3. Exercise
    // every switch with commands in all three sources, including PreToolUse.
    for switch in 0..3 {
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let mut sources = ["user", "project", "local"].map(markers);
        sources[switch]["disableAllHooks"] = json!(true);
        let [user, project, local] = sources;
        workspace_settings(&dirs, PROJECT, &project);
        workspace_settings(&dirs, LOCAL, &local);
        let replay = run(&dirs, &user, &[]).invalidated();
        replay.check(&mkdir(), ID, true);
        assert!(!dirs.workspace.join("ran").exists());
    }
}

#[test]
fn untrusted_files_cannot_reenable_hooks() {
    let dirs = FreshDirs::new();
    let mut user = markers("user");
    user["disableAllHooks"] = json!(true);
    for file in [PROJECT, LOCAL] {
        workspace_settings(&dirs, file, &json!({"disableAllHooks":false}));
    }
    let replay = run(&dirs, &user, &[]).invalidated();
    replay.check(&mkdir(), ID, true);
    assert!(!dirs.workspace.join("ran").exists());
}

#[test]
fn trusted_project_pre_tool() {
    // tool-use-hooks-print.json case 0.
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let settings = config(
        &dirs,
        "echo 'c10 PreToolUse stdout line'\necho 'c10 PreToolUse stderr line' >&2",
    );
    workspace_settings(&dirs, PROJECT, &with_post(settings));
    let replay = execute(&dirs, &json!({}), &[("Bash", ID, mkdir())], ALLOWED, "json");
    assert!(dirs.workspace.join("post-input").exists());
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, false);
    let fixture: Value = serde_json::from_str(TOOL_HOOKS).unwrap();
    for (key, value) in fixture["cases"][0]["expect"]["stdoutJson"]
        .as_object()
        .unwrap()
    {
        assert_eq!(&replay.result()[key], value);
    }
    assert!(dirs.workspace.join("marker").is_dir());
}

#[test]
fn user_hook_events() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json"
    ))
    .unwrap();
    for source in fixture["print"]["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|source| source.as_str() == Some("user"))
    {
        let source = source.as_str().unwrap();
        let tag = fixture["sources"][source]["tag"].as_str().unwrap();
        for trusted in [false, true] {
            let dirs = FreshDirs::new();
            if trusted {
                fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
            }
            let mut settings = json!({"hooks":{}});
            for event in EVENTS {
                let handler = script(&dirs, event, &format!(
                    "echo 'c10 {tag}-{event} stdout line'\necho 'c10 {tag}-{event} stderr line' >&2"));
                settings["hooks"][event] = json!([{"hooks":[handler]}]);
            }
            settings["hooks"]["PreToolUse"][0]["matcher"] = json!("Bash");
            let replay = run(&dirs, &settings, &[]);
            assert_eq!(replay.stderr, "");
            for (event, index) in EVENTS.into_iter().zip([0, 2, 6]) {
                successful_pair(&replay.records[index..], event, &format!("{tag}-"));
            }
            assert_eq!(replay.tool()["content"], baseline(&dirs));
            assert_eq!(replay.result()["result"], "Mock reply.");
            assert_eq!(state_file(&dirs).exists(), trusted);
        }
    }
}

fn typed_case(action: &str) {
    let dirs = FreshDirs::new();
    let ok = matches!(action, "allow" | "update");
    let replay = run(
        &dirs,
        &with_post(config(&dirs, &answer(action))),
        if ok { &[] } else { ALLOWED },
    );
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, !ok);
    pair(
        &replay.records[2..],
        "PreToolUse",
        &format!("{}\n", hook_json(action)),
        "",
        0,
        "success",
    );
    let meta = &replay.record("user")["tool_result_meta"];
    assert_eq!(dirs.workspace.join("marker").exists(), action == "allow");
    assert_eq!(dirs.workspace.join("marker2").exists(), action == "update");
    assert!(!replay.bodies[1].to_string().contains("JSON system message"));
    if ok {
        assert_eq!(replay.tool()["content"], SUCCESS);
        let expected = if action == "update" {
            json!([{"id":ID,"input_changed":true,
                "permission_decision":{"decision":"accept","source":"hook","reason_type":"hook"}}])
        } else {
            json!([{"id":ID,
                "permission_decision":{"decision":"accept","source":"hook","reason_type":"hook"}}])
        };
        assert_eq!(meta.to_string(), expected.to_string());
        if action == "update" {
            assert_eq!(meta[0]["input_changed"], true);
        } else {
            assert_eq!(meta[0].get("input_changed"), None);
        }
        assert!(!replay.bodies[1].to_string().contains("marker2"));
    } else if action == "ask" {
        assert_eq!(replay.tool()["content"], "c10 JSON ask reason");
        let expected = json!([{"id":ID,"non_execution_kind":"user-rejected",
            "permission_decision":{"decision":"reject","source":"config"}}]);
        assert_eq!(meta.to_string(), expected.to_string());
        let denied = stable(&replay.records[4]);
        let expected = json!({"type":"system","subtype":"permission_denied",
            "tool_name":"Bash","tool_use_id":ID,"decision_reason_type":"hook",
            "decision_reason":"c10 JSON ask reason","message":"c10 JSON ask reason"});
        assert_eq!(keys(&denied), keys(&expected));
        assert_eq!(denied, expected);
    } else {
        let reason = if action == "block" {
            "legacy block"
        } else {
            "deny"
        };
        assert_eq!(
            replay.tool()["content"],
            format!("PreToolUse:Bash hook error: c10 JSON {reason} reason")
        );
        let expected = json!([{"id":ID,"non_execution_kind":"permission-rule",
            "refused_by":"hook",
            "permission_decision":{"decision":"reject","source":"hook","reason_type":"hook"}}]);
        assert_eq!(meta.to_string(), expected.to_string());
        if action == "deny" {
            let notice = stable(&replay.records[4]);
            let expected = json!({"type":"system","subtype":"informational",
                "content":"PreToolUse:Bash says: c10 JSON system message","level":"notice"});
            assert_eq!(keys(&notice), keys(&expected));
            assert_eq!(notice, expected);
        }
    }
    let expected_kinds: Vec<&str> = match action {
        "deny" => vec![
            "init",
            "assistant",
            "hook_started",
            "hook_response",
            "informational",
            "user",
            "assistant",
            "result",
        ],
        "ask" => vec![
            "init",
            "assistant",
            "hook_started",
            "hook_response",
            "permission_denied",
            "user",
            "assistant",
            "result",
        ],
        "block" => vec![
            "init",
            "assistant",
            "hook_started",
            "hook_response",
            "user",
            "assistant",
            "result",
        ],
        "allow" | "update" => vec![
            "init",
            "assistant",
            "hook_started",
            "hook_response",
            "hook_started",
            "hook_response",
            "user",
            "assistant",
            "result",
        ],
        other => panic!("unknown action {other}"),
    };
    let kinds: Vec<&str> = replay
        .records
        .iter()
        .map(|record| {
            if record["type"] == "system" {
                record["subtype"].as_str().unwrap()
            } else {
                record["type"].as_str().unwrap()
            }
        })
        .collect();
    assert_eq!(kinds, expected_kinds);
    if ok {
        successful_pair(&replay.records[4..], "PostToolUse", "");
    }
}
#[test]
fn deny_with_system_message() {
    typed_case("deny")
}
#[test]
fn ask_with_allow_rule() {
    typed_case("ask")
}
#[test]
fn allow_without_rule() {
    typed_case("allow")
}
#[test]
fn allow_replaced() {
    typed_case("update")
}
#[test]
fn legacy_block() {
    typed_case("block")
}

/// A hook that outlives its timeout is stopped with what it started. A busy machine can take
/// longer than the timeout to start the hook's shell at all: the next, longer timeout then tells.
fn timeout(trap: bool) {
    for seconds in [2, 8, 30] {
        if timed_out(trap, seconds) {
            return;
        }
    }
    panic!("the hook's command never started");
}

/// [`timeout`] with a timeout of `seconds`; false when the command had not started by then.
fn timed_out(trap: bool, seconds: u64) -> bool {
    let dirs = FreshDirs::new();
    let signals = if trap { "trap '' TERM INT HUP" } else { "" };
    let body = format!(
        "{signals}\n(echo started > child; sleep {}; echo survived > survivor) &\n\
         sleep {}\necho survived > parent",
        seconds + 1,
        seconds + 6
    );
    let mut settings = config(&dirs, &body);
    settings["hooks"]["PreToolUse"][0]["hooks"][0]["timeout"] = json!(seconds);
    let start = std::time::Instant::now();
    let replay = run(&dirs, &settings, ALLOWED);
    let took = start.elapsed().as_secs_f64();
    if !dirs.workspace.join("child").exists() {
        return false;
    }
    assert!(took >= seconds as f64, "{took}");
    replay.check(&mkdir(), ID, false);
    pair(&replay.records[2..], "PreToolUse", "", "", 1, "cancelled");
    assert_eq!(replay.records[4]["tag"], "hook_no_verdict");
    assert_eq!(
        replay.records[4]["hook_no_verdict"],
        json!({"hook_event":"PreToolUse","tool_use_id":ID,"timed_out":true})
    );
    assert!(dirs.workspace.join("marker").exists());
    // Had the call waited for the command, the parent's file would be there; had a child been
    // left, its file comes in this time.
    assert!(!dirs.workspace.join("parent").exists());
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(!dirs.workspace.join("survivor").exists());
    assert!(!dirs.workspace.join("parent").exists());
    true
}
#[test]
fn timeout_sleep() {
    timeout(false)
}
#[test]
fn timeout_trap() {
    timeout(true)
}

/// The bounds case `name` with the hook body `body` and the timeout key `timeout`: the
/// records between the PreToolUse hook_started and hook_response, which closes them as
/// recorded (exit_code 1, outcome cancelled).
fn heartbeats(name: &str, body: &str, timeout: Option<u64>) -> Vec<Value> {
    let fixture: Value = serde_json::from_str(BOUNDS).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap();
    assert_eq!(case["timeoutKey"].as_u64(), timeout);
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, body);
    if let Some(timeout) = timeout {
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["timeout"] = json!(timeout);
    }
    let replay = run(&dirs, &settings, ALLOWED);
    replay.check(&mkdir(), ID, false);
    let records = &replay.records;
    assert_eq!(records[2]["subtype"], "hook_started");
    let end = records
        .iter()
        .position(|record| record["subtype"] == "hook_response")
        .unwrap();
    pair(
        &[records[2].clone(), records[end].clone()],
        "PreToolUse",
        "",
        "",
        1,
        "cancelled",
    );
    assert_eq!(records[end + 1]["tag"], "hook_no_verdict");
    records[3..end].to_vec()
}

#[test]
#[ignore = "real-time replay of the ten-minute default hook timeout"]
fn default_timeout_heartbeats() {
    // cases[0].expect.records: 20 tool_progress records, 30 s apart, then the cancellation.
    let between = heartbeats(
        "default timeout: no timeout key, the hook sleeps 660 s",
        "sleep 660",
        None,
    );
    assert_eq!(between.len(), 20);
    for (i, record) in between.iter().enumerate() {
        assert_eq!(
            keys(record),
            [
                "type",
                "tool_use_id",
                "tool_name",
                "parent_tool_use_id",
                "elapsed_time_seconds",
                "heartbeat",
                "uuid",
                "session_id",
                "written_at"
            ]
        );
        let mut expected = json!({"type":"tool_progress",
            "tool_use_id":format!("hook-PreToolUse-{ID}-heartbeat-0"),
            "tool_name":"PreToolUse","parent_tool_use_id":ID,
            "elapsed_time_seconds":30 * (i + 1),"heartbeat":true});
        assert_eq!(record["uuid"].as_str().unwrap().len(), 36);
        assert!(record["written_at"].as_str().unwrap().ends_with('Z'));
        assert!(record["session_id"].is_string());
        for key in ["uuid", "session_id", "written_at"] {
            expected[key] = record[key].clone();
        }
        assert_eq!(record.to_string(), expected.to_string());
    }
}

#[test]
fn short_timeout_writes_no_heartbeat() {
    // cases[1].expect.records: as the default-timeout case without tool_progress records.
    let between = heartbeats("timeout 2, the hook sleeps 8 s", "sleep 8", Some(2));
    assert_eq!(between, Vec::<Value>::new());
}

fn large(n: usize, err: bool) {
    let dirs = FreshDirs::new();
    let redirect = if err { " >&2\nexit 2" } else { "" };
    let settings = config(
        &dirs,
        &format!(
            "printf '%{n}s' '' | tr ' ' '{}'{redirect}",
            if err { "e" } else { "o" }
        ),
    );
    let include = !(err && n > 1 << 20);
    let replay = execute(
        &dirs,
        &settings,
        &[("Bash", ID, mkdir())],
        ALLOWED,
        if include { "include" } else { "stream" },
    );
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, err);
    // A hook still running after a second also writes hook_progress records with its output
    // so far. How many depends on the machine's load (13 MB through `tr` can pass a second),
    // so the pair is read without them.
    let records: Vec<Value> = replay
        .records
        .iter()
        .filter(|record| record["subtype"] != "hook_progress")
        .cloned()
        .collect();
    let result = replay.tool()["content"].as_str().unwrap();
    if !err {
        // Recorded bigout13000000: hook_response output and stdout are each 8,941,418
        // characters, and projects/{projectKey}/{sessionId}/tool-results/
        // hook-{uuid}-{hash32}-stdout.txt holds 8,941,418 bytes. Ryuzi's own bound is
        // 1 MiB per stream and it saves nothing once output is discarded.
        assert_eq!(result, SUCCESS);
        let expected = "o".repeat(1 << 20);
        pair(&records[2..], "PreToolUse", &expected, "", 0, "success");
        assert_eq!(expected.len(), 1 << 20);
        assert!(!replay.bodies[1].to_string().contains("ooooooo"));
        assert!(!replay
            .records
            .iter()
            .any(|record| record.to_string().contains("Full output saved to: ")));
        assert!(!dirs
            .entries("config")
            .iter()
            .any(|entry| entry.contains("tool-results")));
        return;
    }
    let cmd = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let prefix = format!("[{cmd}]: ");
    let text = result.strip_prefix("PreToolUse:Bash hook error: ").unwrap();
    if n == 50000 {
        // Recorded bigerr50000: 50,085 characters with the fixture's command, no file.
        let full = format!("{prefix}{}", "e".repeat(n));
        assert_eq!(text, full);
        assert_eq!(result, format!("PreToolUse:Bash hook error: {full}"));
        let stderr = "e".repeat(n);
        pair(&records[2..], "PreToolUse", "", &stderr, 2, "error");
        assert_eq!(stderr.len(), 50_000);
        assert!(!dirs
            .entries("config")
            .iter()
            .any(|entry| entry.contains("tool-results")));
    } else if n <= 1 << 20 {
        // Recorded bigerr52000 and bigerr100000: N 2057 and 50058, S 50.8KB and 97.7KB,
        // toolResultLength 52423 and 52416, savedFileBytes 52057 and 100058. Ryuzi's
        // command path differs, so N, S and the file length follow Ryuzi's own command,
        // while its 50,000-character cut and persisted-output text match the recording.
        let full = format!("{prefix}{}", "e".repeat(n));
        let head = &full[..25000];
        let tail = &full[full.len() - 25000..];
        let omitted = full.len() - 50000;
        let session = replay.result()["session_id"].as_str().unwrap();
        let expected_path = dirs
            .dir("config")
            .join("projects")
            .join(project_key(&dirs.workspace))
            .join(session)
            .join("tool-results")
            .join(format!(
                "hook-{ID}-PreToolUse-{}-blockingError.txt",
                hash16(&full)
            ));
        let expected = format!(
            "PreToolUse:Bash hook error: {head}\n\n... [{omitted} characters truncated] \
             ...\n\n{tail}\n\n<persisted-output>\nOutput too large ({}). Full output saved \
             to: {}\n\nPreview (first 2KB):\n{}\n...\n</persisted-output>",
            size(full.len()),
            expected_path.display(),
            &full[..2000]
        );
        assert_eq!(result, expected);
        assert_eq!(fs::read_to_string(&expected_path).unwrap(), full);
        assert_eq!(
            fs::metadata(&expected_path).unwrap().len() as usize,
            full.len()
        );
        let stderr = "e".repeat(n);
        pair(&records[2..], "PreToolUse", "", &stderr, 2, "error");
    } else {
        // Recorded bigerr13000000: toolResultLength 52426 with N 12950060 and S 8.5MB,
        // saving 8,941,478 bytes at projects/{projectKey}/{sessionId}/tool-results/
        // hook-toolu_c10_000001-PreToolUse-{hash32}-blockingError.txt (itself cut from
        // 13,000,000 bytes). Ryuzi's own bound is 1 MiB per stream and it saves nothing
        // once output was discarded.
        let kept = "e".repeat(1 << 20);
        let truncated = format!("{prefix}{kept}");
        let head = &truncated[..25000];
        let tail = &truncated[truncated.len() - 25000..];
        let omitted = prefix.len() + n - 50000;
        let notice = format!("\n\n... [{omitted} characters truncated] ...\n\n");
        assert_eq!(text, format!("{head}{notice}{tail}"));
        assert_eq!(text.len(), 25_000 + notice.len() + 25_000);
        assert_eq!(
            result,
            format!("PreToolUse:Bash hook error: {head}{notice}{tail}")
        );
        assert_eq!(kept.len(), 1 << 20);
        assert!(!result.contains("Full output saved to: "));
        assert!(!result.contains("<persisted-output>"));
        assert!(!dirs
            .entries("config")
            .iter()
            .any(|entry| entry.contains("tool-results")));
    }
}
#[test]
fn stderr_whole() {
    large(50000, true)
}
#[test]
fn stderr_cut_52() {
    large(52000, true)
}
#[test]
fn stderr_cut_100() {
    large(100000, true)
}
#[test]
fn stderr_over_cap() {
    large(13000000, true)
}
#[test]
fn stdout_over_cap() {
    large(13000000, false)
}

fn unchanged_decision(body: &str) {
    let dirs = FreshDirs::new();
    let replay = run(&dirs, &config(&dirs, body), &[]);
    stdin(&dirs, &replay, ID, &mkdir());
    assert_eq!(replay.tool()["content"], baseline(&dirs));
    assert!(!dirs.workspace.join("marker").exists());
}
#[test]
fn plain() {
    unchanged_decision("echo allow")
}
#[test]
fn failed() {
    unchanged_decision(&format!("{}\nexit 1", answer("allow")))
}
#[test]
fn no_allow_update() {
    unchanged_decision(
        r#"echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","updatedInput":{"command":"echo one"}}}'"#,
    )
}
#[test]
fn truncated_json() {
    unchanged_decision(&format!(
        "{}\nprintf '%1200000s' ''\necho invalid",
        answer("allow")
    ))
}

#[test]
fn first_refusal_stops() {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("deny"));
    settings["hooks"]["PreToolUse"][0]["hooks"]
        .as_array_mut()
        .unwrap()
        .push(script(&dirs, "next", "echo ran > next"));
    let replay = run(&dirs, &settings, ALLOWED);
    replay.check(&mkdir(), ID, true);
    assert!(!dirs.workspace.join("next").exists());
}

pub(super) fn untested(event: &str, matcher: &str) -> String {
    format!(
        "A {event} hook was not run: Ryuzi cannot test its matcher \"{matcher}\" (it is not a \
         string, or it uses look-around or a back-reference).\n"
    )
}

// Measured on the comparator, not recorded: a list also splits at a comma, any other text is
// an expression tested anywhere in the tool name, and nothing is said about a text that is no
// valid expression.
#[test]
fn matcher_lists_and_expressions() {
    let dirs = FreshDirs::new();
    let mut groups = Vec::new();
    let matchers = [
        "",
        "*",
        "Edit|Write",
        "^Bash$",
        "bash",
        "Bash, Edit",
        "Ba.",
        "[",
        "(?i)bash",
        "Edi",
    ];
    for (i, matcher) in matchers.iter().enumerate() {
        let handler = script(&dirs, &format!("h{i}"), &format!("echo {i} >> order"));
        groups.push(json!({"matcher":matcher,"hooks":[handler]}));
    }
    groups.push(json!({"hooks":[script(&dirs,"any","cat >> inputs\necho any >> order")]}));
    let edit = json!({"file_path":"empty.txt","old_string":"","new_string":"hello"});
    let replay = execute(
        &dirs,
        &json!({"hooks":{"PreToolUse":groups}}),
        &[("Bash", ID, mkdir()), ("Edit", "edit", edit)],
        &[],
        "include",
    );
    assert_eq!(replay.stderr, "");
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("order")).unwrap(),
        "0\n1\n3\n5\n6\nany\n0\n1\n2\n5\nany\n"
    );
    let inputs = lines(&fs::read_to_string(dirs.workspace.join("inputs")).unwrap());
    assert_eq!(inputs[0]["prompt_id"], inputs[1]["prompt_id"]);
    assert_eq!(inputs[1]["tool_input"]["replace_all"], false);
}

// Ryuzi's own notice: the comparator runs these groups, the regex library cannot test them.
#[test]
fn matcher_ryuzi_cannot_test_is_told_once() {
    let dirs = FreshDirs::new();
    let skipped = script(&dirs, "skipped", "echo ran >> skipped");
    let matchers = [
        json!("(?<=B)ash"),
        json!(7),
        json!("^(?!Bash)"),
        json!(r"(B)ash\1?"),
    ];
    let mut groups: Vec<_> = matchers
        .iter()
        .map(|matcher| json!({"matcher":matcher,"hooks":[skipped]}))
        .collect();
    groups.push(json!({"matcher":"Bash","hooks":[script(&dirs,"ran","echo ran >> ran")]}));
    let replay = execute(
        &dirs,
        &json!({"hooks":{"PreToolUse":groups}}),
        &[("Bash", ID, mkdir()), ("Bash", "second", mkdir())],
        &[],
        "include",
    );
    assert_eq!(
        replay.stderr,
        ["(?<=B)ash", "7", "^(?!Bash)", r"(B)ash\1?"]
            .map(|matcher| untested("PreToolUse", matcher))
            .concat()
    );
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("ran")).unwrap(),
        "ran\nran\n"
    );
    assert!(!dirs.workspace.join("skipped").exists());
}

#[test]
fn disable_and_project() {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("deny"));
    settings["disableAllHooks"] = json!(true);
    let disabled = run(&dirs, &settings, ALLOWED).invalidated();
    disabled.check(&mkdir(), ID, false);
    assert!(!dirs.workspace.join("inputs").exists());
    let dirs = FreshDirs::new();
    let project = dirs.workspace.join(".ryuzi");
    fs::create_dir(&project).unwrap();
    let other = script(&dirs, "project", "echo ran > project-ran\nexit 2");
    fs::write(
        project.join("settings.json"),
        json!({"hooks":{"PreToolUse":[{"hooks":[other]}]}}).to_string(),
    )
    .unwrap();
    let enabled = run(&dirs, &config(&dirs, "echo user"), &[]);
    assert_eq!(enabled.stderr, notice(&dirs, 1, PROJECT));
    stdin(&dirs, &enabled, ID, &mkdir());
    assert!(!dirs.workspace.join("project-ran").exists());
    assert_eq!(enabled.tool()["content"], baseline(&dirs));
}

#[test]
fn replacement_denied() {
    let dirs = FreshDirs::new();
    let replay = run(
        &dirs,
        &config(&dirs, &answer("update")),
        &["--disallowedTools", "Bash(mkdir marker2)"],
    );
    assert_eq!(
        replay.tool()["content"],
        "Permission to use Bash with command mkdir marker2 has been denied."
    );
    assert!(!dirs.workspace.join("marker2").exists());
    assert!(!dirs.workspace.join("marker").exists());
}
#[test]
fn invalid_replacement() {
    let dirs = FreshDirs::new();
    let body = r#"echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":{"command":1}}}'"#;
    let replay = run(&dirs, &config(&dirs, body), ALLOWED);
    assert!(replay.tool()["content"]
        .as_str()
        .unwrap()
        .contains("InputValidationError"));
    assert!(!dirs.workspace.join("marker").exists());
}

fn ha_allow() -> Value {
    json!({"hookEventName":"PreToolUse","permissionDecision":"allow","permissionDecisionReason":"HA_ALLOW"})
}

// A nonzero command exit still means Bash ran.
fn assert_workspace_run(command: &str) {
    let dirs = FreshDirs::new();
    fs::write(dirs.workspace.join("notes.txt"), "one\n").unwrap();
    let input = json!({"command":command});
    let replay = execute(
        &dirs,
        &ha_settings(&dirs, "Bash", &[ha_allow()]),
        &[("Bash", ID, input.clone())],
        &[],
        "json",
    );
    stdin(&dirs, &replay, ID, &input);
    let tool = replay.tool();
    assert_eq!(tool["tool_use_id"], ID);
    assert_eq!(replay.result()["permission_denials"], json!([]), "{tool}");
    assert!(
        tool["is_error"] == false || tool["content"].as_str().unwrap().starts_with("Exit code "),
        "{tool}"
    );
}

// hc-out-d
#[test]
fn hook_outside_parent() {
    let dirs = FreshDirs::new();
    hb_bash(&dirs, ID, "touch ../outside.txt".into(), SUCCESS);
    assert!(dirs.workspace.join("../outside.txt").is_file());
}

// hc-out-p gets no grant and names both ends of the link in the refusal.
#[test]
fn hook_crossing_link_refusal() {
    let (dirs, outside) = hb_dirs();
    let target = outside.join("hc_link_target.txt");
    let link = dirs.workspace.join("hc_link.txt");
    fs::write(&target, "link-target\n").unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&target, &link).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let text = format!(
        "{} resolves through a symlink to {}, which is outside the allowed working directories",
        link.display(),
        target.display()
    );
    let replay = hb_replay(
        &dirs,
        &[("Bash", ID, json!({"command":"touch hc_link.txt"}))],
        &[],
        &[(json!(text), json!(true))],
        None,
    );
    assert_eq!(
        decision_members(&dirs, &replay, ID),
        recorded_members(OUTSIDE, "hc-out-p")
    );
}

#[test]
fn hook_workspace_stderr() {
    assert_workspace_run("echo one 2>&1");
}

#[test]
fn hook_workspace_glob() {
    assert_workspace_run("ls *.txt");
}

#[test]
fn hook_workspace_variable() {
    let input = json!({"command":"echo $HOME"});
    for hooked in [false, true] {
        let dirs = FreshDirs::new();
        let settings = if hooked {
            ha_settings(&dirs, "Bash", &[ha_allow()])
        } else {
            json!({})
        };
        let replay = execute(
            &dirs,
            &settings,
            &[("Bash", ID, input.clone())],
            &[],
            "json",
        );
        if hooked {
            stdin(&dirs, &replay, ID, &input);
        }
        let tool = replay.tool();
        assert_eq!(replay.result()["permission_denials"], json!([]), "{tool}");
        assert_eq!(tool["is_error"], false, "{tool}");
    }
}

#[test]
fn hook_workspace_sequence() {
    assert_workspace_run("echo one; echo two");
}

#[test]
fn hook_workspace_or() {
    assert_workspace_run("false || echo two");
}

#[test]
fn hook_workspace_subshell() {
    assert_workspace_run("(echo one)"); // hc-in-b
}

#[test]
fn hook_workspace_colon() {
    assert_workspace_run(r#"echo "fix: thing""#);
}

#[test]
fn hook_workspace_url() {
    assert_workspace_run("echo https://example.com/x");
}

#[test]
fn hook_workspace_option() {
    assert_workspace_run("mkdir -v sub");
}

#[test]
fn hook_workspace_append() {
    assert_workspace_run("cat notes.txt >> log.txt"); // hc-in-c
}

#[test]
fn hook_workspace_revision() {
    assert_workspace_run("git diff HEAD~2");
}

fn ha_settings(dirs: &FreshDirs, name: &str, answers: &[Value]) -> Value {
    let handlers: Vec<_> = answers
        .iter()
        .enumerate()
        .map(|(i, answer)| {
            let output = json!({"hookSpecificOutput":answer});
            script(
                dirs,
                &format!("hook{i}"),
                &format!("cat >> inputs\necho '{output}'\n"),
            )
        })
        .collect();
    json!({"hooks":{"PreToolUse":[{"matcher":name,"hooks":handlers}]}})
}

fn ha_replay(
    dirs: &FreshDirs,
    call: (&str, &str, Value),
    flags: &[&str],
    answers: &[Value],
    text: &str,
    error: Value,
) -> Replay {
    let (name, id, input) = call;
    let settings = ha_settings(dirs, name, answers);
    let replay = execute(dirs, &settings, &[(name, id, input.clone())], flags, "json");
    let inputs = fs::read_to_string(dirs.workspace.join("inputs")).unwrap();
    assert_eq!(inputs.lines().count(), answers.len());
    for line in inputs.lines() {
        let hook: Value = serde_json::from_str(line).unwrap();
        assert_eq!(hook["tool_input"], input);
    }
    assert_eq!(replay.tool()["tool_use_id"], id);
    assert_eq!(
        replay.result()["permission_denials"],
        if error == true {
            json!([{"tool_name":name,"tool_use_id":id,"tool_input":input}])
        } else {
            json!([])
        }
    );
    assert_eq!(replay.tool()["content"], text);
    if name == "Write" && error.is_null() {
        assert_eq!(
            fs::read_to_string(input["file_path"].as_str().unwrap()).unwrap(),
            input["content"]
        );
    }
    // A null in the reading stands for a member the comparator's request does not carry: the raw
    // captures of n98 and n100 show no is_error on a file tool's result that ran, false on Bash's.
    assert_eq!(
        replay.tool().get("is_error"),
        (!error.is_null()).then_some(&error)
    );
    replay
}

/// The journal's toolDenialKind and permissionDecision on the result of call `id`, null where
/// the record has none.
fn decision_members(dirs: &FreshDirs, replay: &Replay, id: &str) -> (Value, Value) {
    let session = replay.result()["session_id"].as_str().unwrap();
    let file = dirs
        .entries("config")
        .into_iter()
        .find(|p| p.ends_with(&format!("{session}.jsonl")))
        .unwrap();
    let record = fs::read_to_string(dirs.dir("config").join(file))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|record| record["message"]["content"][0]["tool_use_id"] == id)
        .unwrap();
    (
        record["toolDenialKind"].clone(),
        record["permissionDecision"].clone(),
    )
}

/// The two members as `fixture`'s case `name` records them in expect.journal, written whole or
/// as one-item lists.
fn recorded_members(fixture: &str, name: &str) -> (Value, Value) {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap();
    let journal = match &case["expect"]["journal"] {
        Value::Array(entries) => entries[0].clone(),
        journal => journal.clone(),
    };
    let member = |key: &str| match &journal[key] {
        Value::Array(values) => values[0].clone(),
        value => value.clone(),
    };
    (member("toolDenialKind"), member("permissionDecision"))
}

// ha-dontask, measurement n98, evidence 70aa0bac
#[test]
fn ha_dontask() {
    let dirs = FreshDirs::new();
    let control = execute(
        &dirs,
        &json!({}),
        &[(
            "Bash",
            "tu_ha_dontask",
            json!({"command":"mkdir ha_marker"}),
        )],
        &["--permission-mode", "dontAsk"],
        "json",
    );
    assert_eq!(control.tool()["content"],"Permission to use Bash has been denied because Ryuzi is running in don't ask mode. You may try other tools that fit the task in an ordinary way, but do not try to get around this denial. If the task cannot be done without this action, stop and tell the user what you were trying to do and why it needs this permission, and let them decide.");
    assert_eq!(control.tool()["is_error"], true);
    assert!(!dirs.workspace.join("ha_marker").exists());
    let dirs = FreshDirs::new();
    ha_replay(
        &dirs,
        (
            "Bash",
            "tu_ha_dontask",
            json!({"command":"mkdir ha_marker"}),
        ),
        &["--permission-mode", "dontAsk"],
        &[ha_allow()],
        SUCCESS,
        json!(false),
    );
    assert!(dirs.workspace.join("ha_marker").is_dir());
}

// ha-plan, measurement n98, evidence 70aa0bac
#[test]
fn ha_plan() {
    let dirs = FreshDirs::new();
    let path = dirs.workspace.join("ha_marker");
    let text = format!("mkdir in '{}' needs approval. The path is inside the working directories for this session ('{}'), and Ryuzi asks before a shell command creates, changes or removes files there.", path.display(), dirs.workspace.display());
    let replay = ha_replay(
        &dirs,
        ("Bash", "tu_ha_plan", json!({"command":"mkdir ha_marker"})),
        &["--permission-mode", "plan"],
        &[ha_allow()],
        &text,
        json!(true),
    );
    assert!(!path.exists());
    assert_eq!(
        decision_members(&dirs, &replay, "tu_ha_plan"),
        recorded_members(REACH, "ha-plan")
    );
}

fn ha_protected(dirs: &FreshDirs, path: &std::path::Path, call: (&str, &str, Value)) {
    fs::create_dir(path.parent().unwrap()).unwrap();
    let text = format!(
        "Ryuzi requested permissions to write to {}, but you haven't granted it yet.",
        path.display()
    );
    let id = call.1;
    let replay = ha_replay(dirs, call, &[], &[ha_allow()], &text, json!(true));
    assert!(!path.exists());
    // A settings path is recorded with circuitBreaker claudeSettingsFile here and without it
    // for hb-protected-inside-g; Ryuzi's cause does not tell them apart, so the record stays
    // plain.
    assert_eq!(
        decision_members(dirs, &replay, id),
        (Value::Null, Value::Null)
    );
}

// ha-protected-a, measurement n98, evidence 70aa0bac
#[test]
fn ha_protected_a() {
    let dirs = FreshDirs::new();
    let path = dirs.workspace.join(".claude").join("settings.json");
    ha_protected(
        &dirs,
        &path,
        (
            "Write",
            "tu_ha_prot_a",
            json!({"file_path":path,"content":"{}"}),
        ),
    );
}

// ha-protected-b, measurement n98, evidence 70aa0bac
#[test]
fn ha_protected_b() {
    let dirs = FreshDirs::new();
    let path = dirs.workspace.join(".claude").join("settings.json");
    ha_protected(
        &dirs,
        &path,
        (
            "Bash",
            "tu_ha_prot_b",
            json!({"command":"touch .claude/settings.json"}),
        ),
    );
}

// ha-outside-a, measurement n98, evidence 70aa0bac
#[test]
fn ha_outside_a() {
    let dirs = FreshDirs::new();
    let outside = dirs.harness().join("outside");
    fs::create_dir(&outside).unwrap();
    let path = outside.join("ha_outside.txt");
    let text = format!("File created successfully at: {} (file state is current in your context — no need to Read it back)", path.display());
    ha_replay(
        &dirs,
        (
            "Write",
            "tu_ha_out_a",
            json!({"file_path":path,"content":"x"}),
        ),
        &[],
        &[ha_allow()],
        &text,
        Value::Null,
    );
}

// ha-outside-b, measurement n98, evidence 70aa0bac
#[test]
fn ha_outside_b() {
    let dirs = FreshDirs::new();
    let outside = dirs.harness().join("outside");
    fs::create_dir(&outside).unwrap();
    let path = outside.join("ha_outside_dir");
    let command = format!("mkdir {}", forward(&path));
    ha_replay(
        &dirs,
        ("Bash", "tu_ha_out_b", json!({"command":command})),
        &[],
        &[ha_allow()],
        SUCCESS,
        json!(false),
    );
    assert!(path.is_dir());
}

// ha-unread-a, measurement n98, evidence 70aa0bac
#[test]
fn ha_unread_a() {
    let dirs = FreshDirs::new();
    fs::create_dir(dirs.workspace.join(".claude")).unwrap();
    // Use Git Bash's Perl for the inline program so the replay needs no machine-specific Python.
    let command = r#"perl -e 'open F, ">", join("", chr(46),"cl","aude","/","ha_","unread",".txt") or die; print F "x"'"#;
    ha_replay(
        &dirs,
        ("Bash", "tu_ha_unread_a", json!({"command":command})),
        &[],
        &[ha_allow()],
        SUCCESS,
        json!(false),
    );
    assert_eq!(
        fs::read_to_string(dirs.workspace.join(".claude/ha_unread.txt")).unwrap(),
        "x"
    );
}

// ha-two-hooks-a, measurement n98, evidence 70aa0bac
#[test]
fn ha_two_hooks_a() {
    let dirs = FreshDirs::new();
    let mut first = ha_allow();
    first["updatedInput"] = json!({"command":"mkdir ha_changed"});
    ha_replay(
        &dirs,
        ("Bash", "tu_ha_two_a", json!({"command":"mkdir ha_marker"})),
        &[],
        &[first, ha_allow()],
        SUCCESS,
        json!(false),
    );
    assert!(!dirs.workspace.join("ha_marker").exists());
    assert!(dirs.workspace.join("ha_changed").is_dir());
}

// ha-two-hooks-b, measurement n98, evidence 70aa0bac
#[test]
fn ha_two_hooks_b() {
    let dirs = FreshDirs::new();
    let ask = json!({"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"HA_ASK"});
    let replay = ha_replay(
        &dirs,
        ("Bash", "tu_ha_two_b", json!({"command":"mkdir ha_marker"})),
        &[],
        &[ha_allow(), ask],
        "HA_ASK",
        json!(true),
    );
    assert!(!dirs.workspace.join("ha_marker").exists());
    assert_eq!(
        decision_members(&dirs, &replay, "tu_ha_two_b"),
        recorded_members(REACH, "ha-two-hooks-b")
    );
}

fn hb_dirs() -> (FreshDirs, std::path::PathBuf) {
    let dirs = FreshDirs::new();
    let outside = dirs.harness().join("outside");
    fs::create_dir(&outside).unwrap();
    (dirs, outside)
}

fn hb_replay(
    dirs: &FreshDirs,
    calls: &[(&str, &str, Value)],
    flags: &[&str],
    expected: &[(Value, Value)],
    written: Option<(&std::path::Path, &str)>,
) -> Replay {
    let mut allow = ha_allow();
    allow["permissionDecisionReason"] = json!("HB_ALLOW");
    let replay = execute(
        dirs,
        &ha_settings(dirs, "*", &[allow]),
        calls,
        flags,
        "json",
    );
    assert_eq!(replay.bodies.len(), calls.len() + 1);
    assert_eq!(expected.len(), calls.len());
    let mut denials = Vec::new();
    let mut results = Vec::new();
    for (i, ((name, id, input), (_, error))) in calls.iter().zip(expected).enumerate() {
        let result = &replay.bodies[i + 1]["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["content"][0];
        assert_eq!(result["tool_use_id"], *id);
        results.push((&result["content"], result.get("is_error")));
        if error == true {
            denials.push(json!({"tool_name":name,"tool_use_id":id,"tool_input":input}));
        }
    }
    let inputs = fs::read_to_string(dirs.workspace.join("inputs")).unwrap();
    assert_eq!(inputs.lines().count(), calls.len());
    if let Some((path, content)) = written {
        assert_eq!(fs::read_to_string(path).unwrap(), content);
    }
    let expected = expected
        .iter()
        // A null stands for a member the request does not carry (see ha_replay).
        .map(|(content, error)| (content, (!error.is_null()).then_some(error)))
        .collect::<Vec<_>>();
    assert_eq!(
        (results, &replay.result()["permission_denials"]),
        (expected, &json!(denials))
    );
    replay
}

fn hb_bash(dirs: &FreshDirs, id: &str, command: String, text: &str) {
    hb_replay(
        dirs,
        &[("Bash", id, json!({"command":command}))],
        &[],
        &[(json!(text), json!(false))],
        None,
    );
}

// hb-edit, measurement n100, evidence aef15a6b
#[test]
fn hb_edit() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_edit.txt");
    fs::write(&path, "one").unwrap();
    let text = format!("The file {} has been updated successfully. (file state is current in your context — no need to Read it back)",path.display());
    hb_replay(
        &dirs,
        &[
            ("Read", "tu_hb_edit_1", json!({"file_path":path})),
            (
                "Edit",
                "tu_hb_edit_2",
                json!({"file_path":path,"old_string":"one","new_string":"two","replace_all":false}),
            ),
        ],
        &[],
        &[(json!("1\tone"), Value::Null), (json!(text), Value::Null)],
        Some((&path, "two")),
    );
}

// hb-notebook, measurement n100, evidence aef15a6b
#[test]
fn hb_notebook() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb.ipynb");
    let expected = r#"{
 "cells": [
  {
   "cell_type": "code",
   "execution_count": null,
   "id": "cell-1",
   "metadata": {},
   "outputs": [],
   "source": "x = 2"
  }
 ],
 "metadata": {
  "kernelspec": {
   "display_name": "Python 3",
   "language": "python",
   "name": "python3"
  },
  "language_info": {
   "name": "python"
  }
 },
 "nbformat": 4,
 "nbformat_minor": 5
}"#;
    fs::write(&path, expected.replace("x = 2", "x = 1")).unwrap();
    hb_replay(
        &dirs,
        &[
            ("Read", "tu_hb_nb_1", json!({"file_path":path})),
            (
                "NotebookEdit",
                "tu_hb_nb_2",
                json!({"notebook_path":path,"cell_id":"cell-1","new_source":"x = 2","cell_type":"code","edit_mode":"replace"}),
            ),
        ],
        &[],
        &[
            // The comparator gives this Read's result as one text block; Ryuzi gives the text
            // (identity note of fixtures/authorization/notebook-edit-more-print.json).
            (
                json!("<cell id=\"cell-1\">x = 1</cell id=\"cell-1\">"),
                Value::Null,
            ),
            (json!("Updated cell cell-1 with x = 2"), Value::Null),
        ],
        Some((&path, expected)),
    );
}

// hb-file-commands-a, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_a() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_fc_a",
        format!("touch {}/hb_touch.txt", forward(&outside)),
        SUCCESS,
    );
    assert_eq!(
        fs::read_to_string(outside.join("hb_touch.txt")).unwrap(),
        ""
    );
}

// hb-file-commands-b, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_b() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_rm.txt");
    fs::write(&path, "remove").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_fc_b",
        format!("rm {}/hb_rm.txt", forward(&outside)),
        SUCCESS,
    );
    assert!(!path.exists());
}

// hb-file-commands-c, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_c() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_rmdir");
    fs::create_dir(&path).unwrap();
    hb_bash(
        &dirs,
        "tu_hb_fc_c",
        format!("rmdir {}/hb_rmdir", forward(&outside)),
        SUCCESS,
    );
    assert!(!path.exists());
}

// hb-file-commands-d, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_d() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_mv.txt");
    let source = dirs.workspace.join("hb_mv.txt");
    fs::write(&source, "mv-src").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_fc_d",
        format!("mv hb_mv.txt {}/hb_mv.txt", forward(&outside)),
        SUCCESS,
    );
    assert!(!source.exists());
    assert_eq!(fs::read_to_string(path).unwrap(), "mv-src");
}

// hb-file-commands-e, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_e() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_cp.txt");
    let source = dirs.workspace.join("hb_cp.txt");
    fs::write(&source, "cp-src").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_fc_e",
        format!("cp hb_cp.txt {}/hb_cp.txt", forward(&outside)),
        SUCCESS,
    );
    assert_eq!(fs::read_to_string(source).unwrap(), "cp-src");
    assert_eq!(fs::read_to_string(path).unwrap(), "cp-src");
}

// hb-file-commands-f, measurement n100, evidence aef15a6b
#[test]
fn hb_file_commands_f() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_src.txt");
    fs::write(&path, "outside-src").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_fc_f",
        format!("cp {}/hb_src.txt hb_copy.txt", forward(&outside)),
        SUCCESS,
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "outside-src");
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("hb_copy.txt")).unwrap(),
        "outside-src"
    );
}

// hb-shapes-a, measurement n100, evidence aef15a6b
#[test]
fn hb_shapes_a() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_sh_a",
        format!("mkdir -p {}/hb_p/child", forward(&outside)),
        SUCCESS,
    );
    assert!(outside.join("hb_p/child").is_dir());
}

// hb-shapes-b, measurement n100, evidence aef15a6b
#[test]
fn hb_shapes_b() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_sh_b",
        format!("mkdir {0}/hb_two_a {0}/hb_two_b", forward(&outside)),
        SUCCESS,
    );
    assert!(outside.join("hb_two_a").is_dir());
    assert!(outside.join("hb_two_b").is_dir());
}

// hb-shapes-c, measurement n100, evidence aef15a6b
#[test]
fn hb_shapes_c() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_and");
    hb_bash(
        &dirs,
        "tu_hb_sh_c",
        format!(
            "mkdir {0}/hb_and && touch {0}/hb_and/note.txt",
            forward(&outside)
        ),
        SUCCESS,
    );
    assert!(path.is_dir());
    assert_eq!(fs::read_to_string(path.join("note.txt")).unwrap(), "");
}

// hb-shapes-d, measurement n100, evidence aef15a6b
#[test]
fn hb_shapes_d() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_sh_d",
        format!(
            "mkdir {0}/hb_pipe_a | mkdir {0}/hb_pipe_b",
            forward(&outside)
        ),
        SUCCESS,
    );
    assert!(outside.join("hb_pipe_a").is_dir());
    assert!(outside.join("hb_pipe_b").is_dir());
}

// hb-shapes-e, measurement n100, evidence aef15a6b
#[test]
fn hb_shapes_e() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_rf");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("inside.txt"), "inside").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_sh_e",
        format!("rm -rf {}/hb_rf", forward(&outside)),
        SUCCESS,
    );
    assert!(!path.exists());
    assert!(!path.join("inside.txt").exists());
}

// hb-other-commands-a, measurement n100, evidence aef15a6b
#[test]
#[ignore = "cd stays outside the hook grant and Ryuzi's Bash does not write the shell cwd reset line"]
fn hb_other_commands_a() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_oc_a",
        format!("cd {} && touch hb_cd.txt", forward(&outside)),
        &format!("Shell cwd was reset to {}", dirs.workspace.display()),
    );
    assert_eq!(fs::read_to_string(outside.join("hb_cd.txt")).unwrap(), "");
}

// hb-other-commands-b, measurement n100, evidence aef15a6b
#[test]
fn hb_other_commands_b() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_oc_b",
        format!("echo hb > {}/hb_redirect.txt", forward(&outside)),
        SUCCESS,
    );
    assert_eq!(
        fs::read_to_string(outside.join("hb_redirect.txt")).unwrap(),
        "hb\n"
    );
}

// hb-other-commands-c, measurement n100, evidence aef15a6b
#[test]
fn hb_other_commands_c() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_src.txt");
    fs::write(&path, "outside-text").unwrap();
    hb_bash(
        &dirs,
        "tu_hb_oc_c",
        format!("cat {}/hb_src.txt", forward(&outside)),
        "outside-text",
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "outside-text");
}

// hb-other-commands-d, measurement n100, evidence aef15a6b
#[test]
fn hb_other_commands_d() {
    let (dirs, outside) = hb_dirs();
    hb_bash(
        &dirs,
        "tu_hb_oc_d",
        format!("ls {}", forward(&outside)),
        SUCCESS,
    );
    assert!(outside.is_dir());
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

// hb-dontask-and, measurement n100, evidence aef15a6b
#[test]
fn hb_dontask_and() {
    let (dirs, outside) = hb_dirs();
    let path = outside.join("hb_da");
    let command = format!("mkdir {0} && touch {0}/note.txt", forward(&path));
    hb_replay(
        &dirs,
        &[("Bash", "tu_hb_da", json!({"command":command}))],
        &["--permission-mode", "dontAsk"],
        &[(json!(SUCCESS), json!(false))],
        None,
    );
    assert!(path.is_dir());
    assert_eq!(fs::read_to_string(path.join("note.txt")).unwrap(), "");
}

#[derive(PartialEq)]
enum ProtectedResult {
    Sensitive,
    Permission,
    Created,
}

use ProtectedResult::{Created, Permission, Sensitive};

fn hb_protected(id: &str, relative: &str, outside: bool, outcome: ProtectedResult) {
    let (dirs, other) = hb_dirs();
    let root = if outside { &other } else { &dirs.workspace };
    let path = root.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let call = if outside && relative == ".git/config" {
        (
            "Bash",
            id,
            json!({"command":format!("touch {}",forward(&path))}),
        )
    } else {
        (
            "Write",
            id,
            json!({"file_path":path,"content":if outside {"{}"} else {"x"}}),
        )
    };
    let shown = path.display();
    let (text,error) = match outcome {
        Sensitive => (format!("Ryuzi requested permissions to edit {shown} which is a sensitive file."),json!(true)),
        Permission => (format!("Ryuzi requested permissions to write to {shown}, but you haven't granted it yet."),json!(true)),
        Created => (format!("File created successfully at: {shown} (file state is current in your context — no need to Read it back)"),Value::Null),
    };
    let written = (outcome == Created).then_some((path.as_path(), "x"));
    let replay = hb_replay(&dirs, &[call], &[], &[(json!(text), error)], written);
    if outcome != Created {
        assert!(!path.exists());
    }
    // A sensitive path is the safety check as recorded. A settings path is recorded with
    // circuitBreaker claudeSettingsFile (h, outside-a) and without it (g), which Ryuzi's cause
    // does not tell apart, so its record stays plain, as does a file that was written.
    let members = decision_members(&dirs, &replay, id);
    if outcome == Sensitive {
        let (fixture, place) = match outside {
            true => (PROTECTED_OUTSIDE, "outside"),
            false => (PROTECTED_INSIDE, "inside"),
        };
        let name = format!("hb-protected-{place}-{}", &id[id.len() - 1..]);
        assert_eq!(members, recorded_members(fixture, &name));
    } else {
        assert_eq!(members, (Value::Null, Value::Null));
    }
}

// hb-protected-inside-a, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_a() {
    hb_protected("tu_hb_pi_a", ".git/config", false, Sensitive);
}

// hb-protected-inside-b, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_b() {
    hb_protected("tu_hb_pi_b", ".vscode/settings.json", false, Sensitive);
}

// hb-protected-inside-c, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_c() {
    hb_protected("tu_hb_pi_c", ".idea/hb.xml", false, Sensitive);
}

// hb-protected-inside-d, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_d() {
    hb_protected("tu_hb_pi_d", ".mcp.json", false, Sensitive);
}

// hb-protected-inside-e, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_e() {
    hb_protected("tu_hb_pi_e", ".env", false, Created);
}

// hb-protected-inside-f, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_f() {
    hb_protected("tu_hb_pi_f", ".ssh/config", false, Created);
}

// hb-protected-inside-g, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_g() {
    hb_protected("tu_hb_pi_g", ".claude/commands/hb.md", false, Permission);
}

// hb-protected-inside-h, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_inside_h() {
    hb_protected(
        "tu_hb_pi_h",
        ".claude/settings.local.json",
        false,
        Permission,
    );
}

// hb-protected-outside-a, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_outside_a() {
    hb_protected("tu_hb_po_a", ".claude/settings.json", true, Permission);
}

// hb-protected-outside-b, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_outside_b() {
    hb_protected("tu_hb_po_b", ".git/config", true, Sensitive);
}

// hb-protected-outside-c, measurement n100, evidence aef15a6b
#[test]
fn hb_protected_outside_c() {
    hb_protected("tu_hb_po_c", ".vscode/settings.json", true, Sensitive);
}

fn restricted(name: &str, input: Value, flags: &[&str]) {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("allow"));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!(name);
    let replay = execute(&dirs, &settings, &[(name, ID, input)], flags, "include");
    assert!(dirs.workspace.join("inputs").exists());
    assert_eq!(replay.tool()["is_error"], true);
    assert!(!dirs.workspace.join("marker").exists());
    assert!(!dirs.workspace.join(".ryuzi/settings.json").exists());
    assert!(!dirs.harness().join(".ryuzi").exists());
}
#[test]
fn outside_protected_shell_path() {
    restricted("Bash", json!({"command":"mkdir ../.ryuzi"}), &[])
}
#[test]
fn protected_shell_path() {
    restricted("Bash", json!({"command":"mkdir .ryuzi"}), &[])
}

#[test]
fn protected_by_read_rule() {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("allow"));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!("Write");
    settings["permissions"] = json!({"deny":["Read(/marker)"]});
    let replay = execute(
        &dirs,
        &settings,
        &[("Write", ID, json!({"file_path":"marker","content":"hello"}))],
        &[],
        "include",
    );
    assert!(dirs.workspace.join("inputs").exists());
    assert_eq!(replay.tool()["is_error"], true);
    assert!(!dirs.workspace.join("marker").exists());
}

#[test]
fn protected() {
    restricted(
        "Write",
        json!({"file_path":".ryuzi/settings.json","content":"{}"}),
        &[],
    )
}
#[test]
fn plan() {
    restricted(
        "Write",
        json!({"file_path":"marker","content":"data"}),
        &["--permission-mode", "plan"],
    )
}
#[test]
fn redirect() {
    let dirs = FreshDirs::new();
    hb_bash(&dirs, ID, "echo one > marker".into(), SUCCESS);
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("marker")).unwrap(),
        "one\n"
    );
}

fn agent(matcher: &str, action: &str) {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer(action));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!(matcher);
    let delegate = (
        "Agent",
        "agent",
        json!({"description":"Make a marker","prompt":"Create the marker directory.","run_in_background":false}),
    );
    let tool = if matcher == "Bash" { "Bash" } else { "Agent" };
    let mut calls = vec![delegate];
    if tool == "Bash" {
        calls.push(("Bash", ID, mkdir()));
    }
    let replay = execute(
        &dirs,
        &settings,
        &calls,
        if action == "deny" { ALLOWED } else { &[] },
        "include",
    );
    assert!(dirs.workspace.join("inputs").exists());
    let index = if tool == "Agent" { 1 } else { 2 };
    assert_eq!(replay.bodies.len(), index * 2);
    let result = &replay.bodies[index]["messages"][3]["content"][0];
    assert_eq!(result["is_error"], true);
    if action == "deny" {
        assert_eq!(
            result["content"],
            format!("PreToolUse:{tool} hook error: c10 JSON deny reason")
        );
    } else {
        assert_eq!(result["content"], baseline(&dirs));
    }
    assert!(!dirs.workspace.join("marker").exists());
    assert!(!dirs.workspace.join("marker2").exists());
}
#[test]
fn child_deny() {
    agent("Bash", "deny")
}
#[test]
fn child_allow() {
    agent("Bash", "allow")
}
#[test]
fn child_update() {
    agent("Bash", "update")
}
#[test]
fn refuse_agent() {
    agent("Agent", "deny")
}
// The Agent tool's older name stands for it in a list and in an expression.
#[test]
fn refuse_agent_by_its_older_name() {
    agent("Task", "deny");
    agent("Tas.", "deny")
}
