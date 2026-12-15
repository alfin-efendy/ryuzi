//! User-file replays of fixtures/extensions/*-print.json. The exit and rule
//! captures used project hooks, so install their scripts in the user's file here.
use super::*;
use crate::common::mock::tool_use_script;

const ID: &str = "toolu_c10_000001";
const ALLOWED: &[&str] = &["--allowedTools", "Bash(mkdir marker)"];
const SUCCESS: &str = "(Bash completed with no output)";
const BOUNDS: &str =
    include_str!("../../fixtures/extensions/pretooluse-hook-bounds-and-json-print.json");

fn mkdir() -> Value {
    json!({"command":"mkdir marker","description":"Create a marker directory"})
}

fn answer(action: &str) -> String {
    if action == "quiet" {
        return String::new();
    }
    let fixture: Value = serde_json::from_str(BOUNDS).unwrap();
    let line = &fixture["contributions"][".claude/hooks/json/{name}.json"]
        [action.trim_start_matches("json-")];
    format!("echo '{}'", line.as_str().unwrap())
}

fn config(dirs: &FreshDirs, body: &str) -> Value {
    let handler = script(dirs, "pre", &format!("cat >> inputs\n{body}\n"));
    json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[handler]}]}})
}

struct Replay {
    records: Vec<Value>,
    bodies: Vec<Value>,
    stderr: String,
}

impl Replay {
    fn result(&self) -> &Value {
        self.records.last().unwrap()
    }

    fn tool(&self) -> &Value {
        &self.bodies[1]["messages"][3]["content"][0]
    }

    fn record(&self, kind: &str) -> &Value {
        self.records
            .iter()
            .find(|r| r["subtype"] == kind || r["type"] == kind)
            .expect(kind)
    }

    fn check(&self, input: &Value, id: &str, error: bool) {
        assert_eq!(self.stderr, "");
        assert_eq!(self.bodies.len(), 2);
        let result = self.result();
        assert_eq!(result["subtype"], "success");
        assert_eq!(result["num_turns"], 2);
        assert_eq!(
            result["permission_denials"],
            if error {
                json!([{"tool_name":"Bash","tool_use_id":id,"tool_input":input}])
            } else {
                json!([])
            }
        );
        assert_eq!(self.tool()["is_error"], error);
        assert_eq!(self.tool()["tool_use_id"], id);
        assert_eq!(self.tool()["cache_control"]["type"], "ephemeral");
        assert_eq!(self.bodies[1]["messages"][2]["content"][0]["input"], *input);
        if self.records.len() > 1 {
            assert_eq!(self.records[0]["subtype"], "init");
            assert_eq!(self.records[1]["message"]["content"][0]["input"], *input);
            let user = self.record("user");
            assert_eq!(
                user["message"]["content"][0]["content"],
                self.tool()["content"]
            );
            if error {
                assert_eq!(
                    user["tool_use_result"],
                    format!("Error: {}", self.tool()["content"].as_str().unwrap())
                );
            }
        }
    }
}

fn execute(
    dirs: &FreshDirs,
    settings: &Value,
    calls: &[(&str, &str, Value)],
    flags: &[&str],
    format: &str,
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
    let mut queue = Vec::new();
    for path in &paths {
        queue.extend(["--queue-events", path.to_str().unwrap()]);
    }
    let mock = MockProvider::start_with(dirs.harness(), &queue);
    let mut args = vec!["-p", "Create the marker directory."];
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
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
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
    }
}

fn run(dirs: &FreshDirs, settings: &Value, flags: &[&str]) -> Replay {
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
    let fixture: Value = serde_json::from_str(include_str!(
        "../../fixtures/extensions/user-tool-hook-inputs-and-matchers-print.json"
    ))
    .unwrap();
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
    let flags: &[&str] = if index == 3 {
        &[]
    } else {
        &["--allowedTools", "Bash(echo *)"]
    };
    let replay = execute(
        &dirs,
        &settings,
        &[("Bash", id, input.clone())],
        flags,
        "json",
    );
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
            // The recording refuses with "Output redirection to '{path}' needs approval."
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
        _ => assert_eq!(text, "one"),
    }
    assert!(!dirs.workspace.join("miss").exists());
    assert!(!replay.bodies[1].to_string().contains("ALLOW_IOTA"));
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
    let replay = execute(&dirs, &settings, &[("Bash", ID, mkdir())], ALLOWED, format);
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, code == 2);
    assert_eq!(dirs.workspace.join("marker").exists(), code != 2);
    assert!(!replay.bodies[1].to_string().contains(out));
    if code == 2 {
        let command = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(
            replay.tool()["content"],
            format!("PreToolUse:Bash hook error: [{command}]: {err}\n")
        );
    } else {
        assert_eq!(replay.tool()["content"], SUCCESS);
    }
    if format == "include" {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../fixtures/extensions/tool-use-hooks-print.json"
        ))
        .unwrap();
        let records = &fixture["cases"][match code {
            0 => 1,
            2 => 3,
            _ => 5,
        }]["expect"]["records"];
        let user = records
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["type"] == "user")
            .unwrap();
        pair(
            &replay.records[2..],
            "PreToolUse",
            &format!("{out}\n"),
            &format!("{err}\n"),
            code,
            if code == 0 { "success" } else { "error" },
        );
        assert_eq!(
            replay.record("user")["tool_result_meta"],
            user["tool_result_meta"]
        );
        if code != 2 {
            assert_eq!(
                replay.record("user")["tool_use_result"],
                user["tool_use_result"]
            );
        }
    } else {
        assert_eq!(replay.records.len(), if format == "json" { 1 } else { 5 });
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
    let fixture: Value = serde_json::from_str(include_str!(
        "../../fixtures/extensions/pretooluse-decision-vs-deny-and-ask-rules-print.json"
    ))
    .unwrap();
    let case = &fixture["cases"][index];
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer(case["action"].as_str().unwrap()));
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
        replay.record("user")["tool_result_meta"],
        fixture["toolResultMeta"][kind]
    );
    let extra = &replay.records[4];
    if case["expect"]["permissionDeniedRecord"] != "none" {
        assert_eq!(extra["subtype"], "permission_denied");
        assert_eq!(extra["decision_reason_type"], "rule");
        assert_eq!(extra["message"], text);
    } else if kind == "hookDeny" {
        assert_eq!(extra["subtype"], "informational");
        assert_eq!(
            extra["content"],
            "PreToolUse:Bash says: c10 JSON system message"
        );
    } else {
        assert_eq!(extra["type"], "user");
    }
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
fn no_hooks_no_allow_rule() {
    let dirs = FreshDirs::new();
    let replay = run(&dirs, &json!({}), &[]);
    replay.check(&mkdir(), ID, true);
    assert_eq!(replay.tool()["content"], baseline(&dirs));
    assert!(!dirs.workspace.join("marker").exists());
}

fn typed_case(action: &str) {
    let dirs = FreshDirs::new();
    let ok = matches!(action, "allow" | "update");
    let replay = run(
        &dirs,
        &config(&dirs, &answer(action)),
        if ok { &[] } else { ALLOWED },
    );
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, !ok);
    let meta = &replay.record("user")["tool_result_meta"][0];
    assert_eq!(dirs.workspace.join("marker").exists(), action == "allow");
    assert_eq!(dirs.workspace.join("marker2").exists(), action == "update");
    assert!(!replay.bodies[1].to_string().contains("JSON system message"));
    if ok {
        assert_eq!(replay.tool()["content"], SUCCESS);
        assert_eq!(
            meta["permission_decision"],
            json!({"decision":"accept","source":"hook","reason_type":"hook"})
        );
        assert_eq!(meta.get("input_changed").is_some(), action == "update");
        assert!(!replay.bodies[1].to_string().contains("marker2"));
    } else if action == "ask" {
        assert_eq!(replay.tool()["content"], "c10 JSON ask reason");
        assert_eq!(meta["non_execution_kind"], "user-rejected");
        assert_eq!(
            replay.record("permission_denied")["decision_reason_type"],
            "hook"
        );
        assert_eq!(
            replay.record("permission_denied")["decision_reason"],
            "c10 JSON ask reason"
        );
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
        assert_eq!(meta["refused_by"], "hook");
        if action == "deny" {
            assert_eq!(
                replay.records[4]["content"],
                "PreToolUse:Bash says: c10 JSON system message"
            );
            assert_eq!(replay.records[4]["level"], "notice");
        }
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

fn timeout(trap: bool) {
    let dirs = FreshDirs::new();
    let signals = if trap { "trap '' TERM INT HUP" } else { "" };
    let body = format!(
        "{signals}\n(echo started > child; sleep 3; echo survived > survivor) &\n\
         sleep 8\necho survived > parent"
    );
    let mut settings = config(&dirs, &body);
    settings["hooks"]["PreToolUse"][0]["hooks"][0]["timeout"] = json!(2);
    let start = std::time::Instant::now();
    let replay = run(&dirs, &settings, ALLOWED);
    assert!(dirs.workspace.join("child").exists());
    assert!((2.0..7.0).contains(&start.elapsed().as_secs_f64()));
    replay.check(&mkdir(), ID, false);
    pair(&replay.records[2..], "PreToolUse", "", "", 1, "cancelled");
    assert_eq!(replay.records[4]["tag"], "hook_no_verdict");
    assert_eq!(
        replay.records[4]["hook_no_verdict"],
        json!({"hook_event":"PreToolUse","tool_use_id":ID,"timed_out":true})
    );
    assert!(dirs.workspace.join("marker").exists());
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(!dirs.workspace.join("survivor").exists());
    assert!(!dirs.workspace.join("parent").exists());
}
#[test]
fn timeout_sleep() {
    timeout(false)
}
#[test]
fn timeout_trap() {
    timeout(true)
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
    let replay = execute(
        &dirs,
        &settings,
        &[("Bash", ID, mkdir())],
        ALLOWED,
        if err && n > 1 << 20 {
            "stream"
        } else {
            "include"
        },
    );
    stdin(&dirs, &replay, ID, &mkdir());
    replay.check(&mkdir(), ID, err);
    let result = replay.tool()["content"].as_str().unwrap();
    if !err {
        assert_eq!(result, SUCCESS);
        assert_eq!(
            replay.record("hook_response")["stdout"]
                .as_str()
                .unwrap()
                .len(),
            1 << 20
        );
        assert!(!replay.bodies[1].to_string().contains("ooooooo"));
        return;
    }
    let cmd = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let prefix = format!("[{cmd}]: ");
    let text = result.strip_prefix("PreToolUse:Bash hook error: ").unwrap();
    if n == 50000 {
        assert_eq!(text, format!("{prefix}{}", "e".repeat(n)));
        assert_eq!(
            replay.record("hook_response")["stderr"]
                .as_str()
                .unwrap()
                .len(),
            n
        );
    } else {
        let omitted = prefix.len() + n - 50000;
        let full = format!("{prefix}{}", "e".repeat(n.min(1 << 20)));
        assert!(text.starts_with(&format!(
            "{}\n\n... [{omitted} characters truncated] ...\n\n{}",
            &full[..25000],
            "e".repeat(25000)
        )));
        if n <= 1 << 20 {
            let path = text
                .split_once("Full output saved to: ")
                .unwrap()
                .1
                .lines()
                .next()
                .unwrap();
            assert!(
                path.contains("hook-toolu_c10_000001-PreToolUse-")
                    && path.ends_with("-blockingError.txt")
            );
            assert_eq!(fs::read_to_string(path).unwrap(), full);
            assert!(text.ends_with(&format!(
                "Preview (first 2KB):\n{}\n...\n</persisted-output>",
                &full[..2000]
            )));
        } else {
            assert!(!text.contains("Full output saved"));
        }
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

#[test]
fn matcher_list_and_warning_once() {
    let dirs = FreshDirs::new();
    let mut groups = Vec::new();
    for (i, matcher) in ["", "*", "Edit|Write", "^Bash$", "bash"].iter().enumerate() {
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
    assert_eq!(replay.stderr,"A PreToolUse hook was not run: its matcher \"^Bash$\" is not a tool name or a list of tool names.\n");
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("order")).unwrap(),
        "0\n1\nany\n0\n1\n2\nany\n"
    );
    let inputs = lines(&fs::read_to_string(dirs.workspace.join("inputs")).unwrap());
    assert_eq!(inputs[0]["prompt_id"], inputs[1]["prompt_id"]);
    assert_eq!(inputs[1]["tool_input"]["replace_all"], false);
}

#[test]
fn disable_and_project() {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("deny"));
    settings["disableAllHooks"] = json!(true);
    let disabled = run(&dirs, &settings, ALLOWED);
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

fn restricted(name: &str, input: Value, flags: &[&str]) {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer("allow"));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!(name);
    let replay = execute(&dirs, &settings, &[(name, ID, input)], flags, "include");
    assert!(dirs.workspace.join("inputs").exists());
    assert_eq!(replay.tool()["is_error"], true);
    assert!(!dirs.workspace.join("marker").exists());
    assert!(!dirs.workspace.join(".ryuzi/settings.json").exists());
    assert!(!dirs
        .workspace
        .parent()
        .unwrap()
        .join("outside-marker")
        .exists());
}
#[test]
fn workspace() {
    restricted("Bash", json!({"command":"mkdir ../outside-marker"}), &[])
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
    restricted("Bash", json!({"command":"echo one > marker"}), &[])
}

fn agent(matcher: &str, action: &str) {
    let dirs = FreshDirs::new();
    let mut settings = config(&dirs, &answer(action));
    settings["hooks"]["PreToolUse"][0]["matcher"] = json!(matcher);
    let delegate = (
        "Agent",
        "agent",
        json!({"description":"Make a marker","prompt":"Create the marker directory."}),
    );
    let mut calls = vec![delegate];
    if matcher == "Bash" {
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
    let index = if matcher == "Agent" { 1 } else { 2 };
    assert_eq!(replay.bodies.len(), index * 2);
    let result = &replay.bodies[index]["messages"][3]["content"][0];
    assert_eq!(result["is_error"], true);
    if action == "deny" {
        assert_eq!(
            result["content"],
            format!("PreToolUse:{matcher} hook error: c10 JSON deny reason")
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
