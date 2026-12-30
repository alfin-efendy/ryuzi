//! SessionStart and UserPromptSubmit print cases from fixtures/extensions.
use super::{feed, forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use serde_json::{json, Value};
use std::fs;

#[cfg(windows)]
#[path = "bash_diff.rs"]
mod bash_diff;
#[path = "post_tool.rs"]
mod post_tool;
#[path = "pre_tool.rs"]
mod pre_tool;
#[path = "stop.rs"]
mod stop;

const PROMPT: &str = "Reply with one line.";

fn script(dirs: &FreshDirs, name: &str, body: &str) -> Value {
    let path = dirs.harness().join(format!("{name}.sh"));
    fs::write(&path, body).unwrap();
    json!({"type":"command","command":format!("bash '{}'",forward(&path))})
}

fn settings(handlers: Value) -> Value {
    json!({"hooks":{"UserPromptSubmit":[{"hooks":handlers}]}})
}

fn user(dirs: &FreshDirs, settings: &Value) {
    fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
}

fn print(dirs: &FreshDirs, mock: &MockProvider, args: &[&str]) -> String {
    print_input(dirs, mock, args, "")
}

fn command(dirs: &FreshDirs, mock: &MockProvider, args: &[&str]) -> std::process::Command {
    let mut cmd = dirs.command(args);
    cmd.env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("C10_HOOK_LOG", dirs.harness())
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    cmd
}

fn print_input(dirs: &FreshDirs, mock: &MockProvider, args: &[&str], input: &str) -> String {
    let output = feed(&mut command(dirs, mock, args), input);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn requests(mock: MockProvider, count: usize) -> Vec<Value> {
    let requests = mock.finish();
    assert_eq!(requests.len(), count);
    requests
        .iter()
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect()
}

fn check(body: &Value, prompt: &str, suffix: &str) {
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["role"], "user");
    let user = messages[0]["content"].as_array().unwrap();
    assert_eq!(user.len(), 2);
    assert_eq!(user[0]["type"], "text");
    assert_eq!(user[1]["text"], prompt);
    assert_eq!(messages[1]["role"], "system");
    let content = messages[1]["content"].as_array().unwrap();
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["cache_control"]["type"], "ephemeral");
    let text = content[0]["text"].as_str().unwrap();
    assert!(text.ends_with(suffix), "{text:?}");
    assert_eq!(
        body.to_string().matches("UserPromptSubmit hook").count(),
        suffix.matches("UserPromptSubmit hook").count()
    );
}

fn replay(dirs: &FreshDirs) -> Value {
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    assert_eq!(print(dirs, &mock, &["-p", PROMPT]), "Mock reply.\n");
    requests(mock, 1).remove(0)
}

#[test]
fn settings_option_is_unsupported_and_starts_no_hook() {
    let dirs = FreshDirs::new();
    let path = dirs.harness().join("c10-settings.json");
    fs::write(
        &path,
        settings(json!([script(
            &dirs,
            "settings-option",
            "echo ran > settings-hook-ran"
        )]))
        .to_string(),
    )
    .unwrap();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let mut cmd = dirs.command(&["-p", "--settings", path.to_str().unwrap(), "hello"]);
    cmd.env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut cmd, "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "ryuzi: unsupported invocation\n"
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!dirs.workspace.join("settings-hook-ran").exists());
    requests(mock, 0);
}

#[test]
fn print_hook_plain_stdin_environment_and_resume() {
    // session-start-and-prompt-submit-hooks-print.json, expected.hookRuns[1].
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let handler = script(
        &dirs,
        "plain",
        r#"cat > "$C10_HOOK_LOG/input"
printf '%s\n' "$RYUZI" "$RYUZI_ENTRYPOINT" "$RYUZI_PROJECT_DIR" "$ANTHROPIC_API_KEY" "$RYUZI_ENV_FILE" > env.log
echo 'c10 UserPromptSubmit stdout line'
echo 'c10 UserPromptSubmit stderr line' >&2
"#,
    );
    user(&dirs, &settings(json!([handler])));
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    assert_eq!(print(&dirs, &mock, &["-p", PROMPT]), "Mock reply.\n");
    let raw = fs::read_to_string(dirs.harness().join("input")).expect("hook stdin");
    let input: Value = serde_json::from_str(&raw).unwrap();
    let session = input["session_id"].as_str().unwrap();
    let prompt = input["prompt_id"].as_str().unwrap();
    assert_eq!(prompt.len(), 36);
    let journal = dirs.dir("config").join(
        dirs.entries("config")
            .into_iter()
            .find(|s| s.ends_with(".jsonl"))
            .unwrap(),
    );
    // entries() lists relative paths with '/' on every platform.
    let journal: std::path::PathBuf = journal.components().collect();
    assert_eq!(journal.file_stem().unwrap(), session);
    let expected = json!({"session_id":session,"transcript_path":journal,"cwd":dirs.workspace,
        "prompt_id":prompt,"permission_mode":"default","hook_event_name":"UserPromptSubmit","prompt":PROMPT});
    assert_eq!(raw, format!("{expected}\n"));
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("env.log")).unwrap(),
        format!("1\nsdk-cli\n{}\n{DUMMY_KEY}\n\n", forward(&dirs.workspace))
    );
    user(&dirs, &json!({}));
    print(&dirs, &mock, &["-p", "Next.", "--resume", session]);
    let bodies = requests(mock, 2);
    check(
        &bodies[0],
        PROMPT,
        "\n\nUserPromptSubmit hook success: c10 UserPromptSubmit stdout line",
    );
    assert_eq!(
        bodies[1]["messages"][1]["content"],
        bodies[0]["messages"][1]["content"][0]["text"]
    );
    for body in bodies {
        assert!(!body.to_string().contains("stderr line"));
        assert_eq!(body.to_string().matches("stdout line").count(), 1);
    }
}

#[test]
fn print_hook_user_untrusted_two_requests() {
    // user-and-flag-hooks-untrusted-120x40-and-print.json, print.cases user.
    let dirs = FreshDirs::new();
    both(&dirs, "User-");
    let queue = dirs.harness().join("tool.sse");
    fs::write(
        &queue,
        super::common::mock::tool_use_script(
            "msg_c10_000001",
            "toolu_c10_000001",
            "Bash",
            r#"{"command":"mkdir marker","description":"Create a marker directory"}"#,
        ),
    )
    .unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
    let output = print(
        &dirs,
        &mock,
        &[
            "-p",
            "Create the marker directory.",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-hook-events",
        ],
    );
    let records = lines(&output);
    successful_pair(&records, "SessionStart", "User-");
    successful_pair(&records[2..], "UserPromptSubmit", "User-");
    assert_eq!(records[4]["subtype"], "init");
    assert_eq!(records[5]["type"], "assistant");
    assert_eq!(records.last().unwrap()["subtype"], "success");
    let bodies = requests(mock, 2);
    assert_start(&bodies[0], "c10 User-SessionStart stdout line");
    check(
        &bodies[0],
        "Create the marker directory.",
        "\n\nUserPromptSubmit hook success: c10 User-UserPromptSubmit stdout line",
    );
    assert_eq!(
        bodies[1]["messages"][1]["content"],
        bodies[0]["messages"][1]["content"][0]["text"]
    );
    assert!(!dirs.workspace.join("marker").exists());
    assert!(!bodies
        .iter()
        .any(|body| body.to_string().contains("stderr line")));
}

#[test]
fn trusted_settings_merge() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/settings/settings-merge-print.json"
    ))
    .unwrap();
    let case = &fixture["cases"][1];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    user(&dirs, &case["userSettings"]);
    let project = dirs.workspace.join(".ryuzi");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("settings.json"),
        case["projectSettings"].to_string(),
    )
    .unwrap();
    fs::write(
        project.join("settings.local.json"),
        case["localSettings"].to_string(),
    )
    .unwrap();
    replay(&dirs);
    for marker in ["c09-hook-user", "c09-hook-project", "c09-hook-local"] {
        assert!(dirs.workspace.join(marker).is_dir(), "{marker}");
    }
}

#[test]
fn trusted_project_start_and_prompt() {
    // session-start-and-prompt-submit-hooks-print.json and the project false
    // override in enabled-plugins-and-disable-all-hooks-print.json case 4.
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/session-start-and-prompt-submit-hooks-print.json"
    ))
    .unwrap();
    let workspace = &fixture["contributions"]["workspace"];
    for override_user in [false, true] {
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let project = dirs.workspace.join(".ryuzi");
        fs::create_dir_all(project.join("hooks")).unwrap();
        fs::write(
            project.join("hooks/c10-hook.sh"),
            workspace[".claude/hooks/c10-hook.sh"].as_str().unwrap(),
        )
        .unwrap();
        let mut settings: Value = serde_json::from_str(
            &workspace[".claude/settings.json"]
                .as_str()
                .unwrap()
                .replace(".claude/", ".ryuzi/"),
        )
        .unwrap();
        if override_user {
            user(&dirs, &json!({"disableAllHooks":true}));
            settings["disableAllHooks"] = json!(false);
        }
        fs::write(project.join("settings.json"), settings.to_string()).unwrap();
        let body = replay(&dirs);
        assert_start(&body, "c10 SessionStart stdout line");
        check(
            &body,
            PROMPT,
            "\n\nUserPromptSubmit hook success: c10 UserPromptSubmit stdout line",
        );
    }
}

/// enabled-plugins-and-disable-all-hooks-print.json, cases 0 to 4: when `disableAllHooks` turns
/// the hooks off (cases 0 to 3), one system/ui_invalidate with event ui.render comes just before
/// system/init and no hook record is written; with a project `false` over a user `true` (case 4)
/// the hooks run and none is written. The recording gives the record as text only, so its type,
/// subtype, event and place are compared.
#[test]
fn disable_all_hooks_writes_ui_invalidate_as_recorded() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json"
    ))
    .unwrap();
    let start: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/session-start-and-prompt-submit-hooks-print.json"
    ))
    .unwrap();
    let hook = start["contributions"]["workspace"][".claude/hooks/c10-hook.sh"]
        .as_str()
        .unwrap();
    let (hooks, _) = fixture["contributions"]["hooks"]
        .as_str()
        .unwrap()
        .split_once(", used as")
        .unwrap();
    let hooks = hooks.replace(".claude/", ".ryuzi/");
    let argv: Vec<&str> = fixture["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    for case in &fixture["cases"].as_array().unwrap()[..5] {
        let name = case["name"].as_str().unwrap();
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let project = dirs.workspace.join(".ryuzi");
        fs::create_dir_all(project.join("hooks")).unwrap();
        fs::write(project.join("hooks/c10-hook.sh"), hook).unwrap();
        let settings = |member: &str| {
            (case.get(member)).map(|text| text.as_str().unwrap().replace("{hooks}", &hooks))
        };
        if let Some(text) = settings("userSettings") {
            fs::write(dirs.dir("config").join("settings.json"), text).unwrap();
        }
        if let Some(text) = settings("projectSettings") {
            fs::write(project.join("settings.json"), text).unwrap();
        }
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let records = lines(&print(&dirs, &mock, &argv));
        requests(mock, 1);
        let at = |subtype: &str| -> Vec<usize> {
            (records.iter().enumerate())
                .filter(|(_, record)| record["subtype"] == subtype)
                .map(|(index, _)| index)
                .collect()
        };
        let init = at("init");
        assert_eq!(init.len(), 1, "{name}");
        let hook_records = (records.iter())
            .filter(|record| {
                record["subtype"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("hook_"))
            })
            .count();
        let invalidated = at("ui_invalidate");
        if case["expect"]["hooksRun"] == "none" {
            assert_eq!(invalidated.len(), 1, "{name}");
            assert_eq!(invalidated[0] + 1, init[0], "{name}");
            let record = &records[invalidated[0]];
            assert_eq!(record["type"], "system", "{name}");
            assert_eq!(record["event"], "ui.render", "{name}");
            assert_eq!(hook_records, 0, "{name}");
        } else {
            assert_eq!(invalidated, Vec::<usize>::new(), "{name}");
            assert_ne!(hook_records, 0, "{name}");
        }
    }
}

fn typed(disable: bool) {
    // prompt-submit-context-and-disable-all-hooks-print.json, h2-prompt-context and h2-disable.
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let handler = script(
        &dirs,
        "typed",
        r#"echo ran >> ran
echo '{"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":"CONTEXT_THREE"}}'
"#,
    );
    let mut config = settings(json!([handler]));
    let mock = MockProvider::start(dirs.harness(), "Hello.");
    let args = ["-p", "Say hello.", "--output-format", "json"];
    if disable {
        config["disableAllHooks"] = json!(true);
        user(&dirs, &config);
        print(&dirs, &mock, &args);
        assert!(!dirs.workspace.join("ran").exists());
    }
    config["disableAllHooks"] = json!(false);
    user(&dirs, &config);
    let result: Value = serde_json::from_str(&print(&dirs, &mock, &args)).unwrap();
    assert_eq!(result["result"], "Hello.");
    assert_eq!(result["num_turns"], 1);
    let bodies = requests(mock, if disable { 2 } else { 1 });
    if disable {
        check(&bodies[0], "Say hello.", "");
        assert!(!bodies[0].to_string().contains("CONTEXT_THREE"));
    }
    check(
        bodies.last().unwrap(),
        "Say hello.",
        "\n\nUserPromptSubmit hook additional context: CONTEXT_THREE",
    );
}

#[test]
fn print_hook_h2_prompt_context() {
    typed(false);
}

#[test]
fn print_hook_h2_disable() {
    typed(true);
}

#[test]
fn print_hook_hk_prompt_block() {
    // user-prompt-submit-block-and-startup-print.json, hk-prompt-block.
    let dirs = FreshDirs::new();
    let handler = script(
        &dirs,
        "block",
        "printf 'BLOCK_REASON_BETA\\r\\n' >&2\nexit 2\n",
    );
    user(&dirs, &settings(json!([handler])));
    let mock = MockProvider::start(dirs.harness(), "Hello.");
    let result: Value = serde_json::from_str(&print(
        &dirs,
        &mock,
        &["-p", "Say hello.", "--output-format", "json"],
    ))
    .unwrap();
    requests(mock, 0);
    let fixture =
        super::common::fixture("extensions/user-prompt-submit-block-and-startup-print.json");
    let expected = &fixture["cases"][1]["expect"];
    assert_eq!(
        result
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        expected["stdoutKeys"].strings()
    );
    assert_eq!(result["num_turns"], 0);
    assert_eq!(result["stop_reason"], Value::Null);
    assert_eq!(result["is_error"], false);
    assert_eq!(result["subtype"], "success");
    let command = handler["command"].as_str().unwrap();
    assert_eq!(
        result["result"],
        format!("UserPromptSubmit operation blocked by hook:\n[{command}]: BLOCK_REASON_BETA\r\n\n\nOriginal prompt: Say hello.")
    );
}

fn silent(body: &str) {
    let dirs = FreshDirs::new();
    user(
        &dirs,
        &settings(json!([
            script(&dirs, "failure", body),
            script(&dirs, "next", "echo next")
        ])),
    );
    let request = replay(&dirs);
    check(&request, PROMPT, "\n\nUserPromptSubmit hook success: next");
    assert!(!request.to_string().contains("discard"));
    assert!(dirs.workspace.join("attempted").exists());
}

#[test]
fn print_hook_exit_one() {
    silent("echo attempted > attempted\necho discard\necho discard >&2\nexit 1");
}

#[test]
fn print_hook_only_the_relevant_stream_needs_text() {
    let dirs = FreshDirs::new();
    let handler = script(&dirs, "success", "echo context\nprintf '\\377' >&2");
    user(&dirs, &settings(json!([handler])));
    check(
        &replay(&dirs),
        PROMPT,
        "\n\nUserPromptSubmit hook success: context",
    );
}

#[test]
fn print_hook_missing_command() {
    silent("echo attempted > attempted\nc10-no-such-command");
}

#[test]
fn print_hook_bad_output() {
    silent("echo attempted > attempted\necho '{discard'");
}

#[test]
fn print_hook_order_transient_and_permission_mode() {
    let dirs = FreshDirs::new();
    let first = script(
        &dirs,
        "first",
        "cat > prompt\nsleep 0.2\necho first > order\necho first",
    );
    let second = script(&dirs, "second", "cat order\necho second");
    user(
        &dirs,
        &json!({"hooks":{"UserPromptSubmit":[{"hooks":[first]},{"hooks":[second]}]}}),
    );
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    print(
        &dirs,
        &mock,
        &[
            "-p",
            PROMPT,
            "--no-session-persistence",
            "--permission-mode",
            "plan",
        ],
    );
    let input: Value =
        serde_json::from_slice(&fs::read(dirs.workspace.join("prompt")).unwrap()).unwrap();
    assert_eq!(input["permission_mode"], "plan");
    let key: String = dirs
        .workspace
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let path = dirs
        .dir("config")
        .join("projects")
        .join(key)
        .join(format!("{}.jsonl", input["session_id"].as_str().unwrap()));
    assert_eq!(input["transcript_path"], json!(path));
    assert!(!path.exists());
    let body = requests(mock, 1).remove(0);
    let expected =
        "\n\nUserPromptSubmit hook success: first\n\nUserPromptSubmit hook success: first\nsecond";
    assert!(body["messages"][1]["content"][0]["text"]
        .as_str()
        .unwrap()
        .ends_with(expected));
}

#[test]
#[ignore = "real-time replay of the ten-minute default hook timeout"]
fn print_hook_default_timeout() {
    // pretooluse-hook-bounds-and-json-print.json, no timeout key and sleep 660.
    let dirs = FreshDirs::new();
    let handler = script(
        &dirs,
        "default",
        "echo started > started\nsleep 660\necho discard",
    );
    user(&dirs, &settings(json!([handler])));
    let start = std::time::Instant::now();
    let body = replay(&dirs);
    assert!(dirs.workspace.join("started").exists());
    assert!((600.0..660.0).contains(&start.elapsed().as_secs_f64()));
    check(&body, PROMPT, "");
    assert!(!body.to_string().contains("discard"));
}

#[test]
fn print_hook_timeout_ends_sleeping_child() {
    // pretooluse-hook-bounds-and-json-print.json with a timeout of 6, not 2: a loaded
    // computer starts the shell late. The child writes for a minute unless it is ended.
    let dirs = FreshDirs::new();
    let mut handler = script(
        &dirs,
        "sleep",
        r#"(for n in $(seq 300); do echo beat >> child; sleep 0.2; done) &
echo discard
sleep 60
echo done > parent
"#,
    );
    handler["timeout"] = json!(6);
    user(&dirs, &settings(json!([handler])));
    let start = std::time::Instant::now();
    let body = replay(&dirs);
    assert!(dirs.workspace.join("child").exists());
    assert!((6.0..50.0).contains(&start.elapsed().as_secs_f64()));
    assert!(!body.to_string().contains("discard"));
    let beats = || {
        std::fs::metadata(dirs.workspace.join("child"))
            .unwrap()
            .len()
    };
    let written = beats();
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(beats(), written, "the child writes on");
    assert!(!dirs.workspace.join("parent").exists());
}

const STREAM: &[&str] = &["-p", PROMPT, "--output-format", "stream-json", "--verbose"];
const INCLUDE: &str = "--include-hook-events";

fn lines(output: &str) -> Vec<Value> {
    assert!(output.ends_with('\n'));
    output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn stream(dirs: &FreshDirs, mock: &MockProvider, include: bool) -> Vec<Value> {
    let mut args = STREAM.to_vec();
    if include {
        args.push(INCLUDE);
    }
    lines(&print(dirs, mock, &args))
}

fn pair(records: &[Value], event: &str, stdout: &str, stderr: &str, code: i32, outcome: &str) {
    // session-start-and-prompt-submit-hooks-print.json, cases[2].expect.records.
    let name = if event == "SessionStart" {
        "SessionStart:startup"
    } else if event == "PostToolUse" {
        "PostToolUse:Bash"
    } else if event == "PreToolUse" {
        "PreToolUse:Bash"
    } else {
        event
    };
    let hook = &records[0]["hook_id"];
    assert!(!hook.as_str().unwrap().is_empty());
    let session = &records.last().unwrap()["session_id"];
    assert_eq!(session.as_str().unwrap().len(), 36);
    for (i, subtype) in ["hook_started", "hook_response"].iter().enumerate() {
        let record = &records[i];
        let mut expected = json!({"type":"system","subtype":subtype,"hook_id":hook,
            "hook_name":name,"hook_event":event});
        if i == 1 {
            expected["output"] = json!(format!("{stdout}{stderr}"));
            expected["stdout"] = json!(stdout);
            expected["stderr"] = json!(stderr);
            expected["exit_code"] = json!(code);
            expected["outcome"] = json!(outcome);
        }
        assert_eq!(record["uuid"].as_str().unwrap().len(), 36);
        assert!(record["written_at"].as_str().unwrap().ends_with('Z'));
        expected["uuid"] = record["uuid"].clone();
        expected["session_id"] = session.clone();
        expected["written_at"] = record["written_at"].clone();
        // Compare serialized objects so member order counts too.
        assert_eq!(record.to_string(), expected.to_string());
    }
    assert_ne!(records[0]["uuid"], records[1]["uuid"]);
}

fn successful_pair(records: &[Value], event: &str, tag: &str) {
    pair(
        records,
        event,
        &format!("c10 {tag}{event} stdout line\n"),
        &format!("c10 {tag}{event} stderr line\n"),
        0,
        "success",
    );
}

/// The records after the system/ui_invalidate that comes first when disableAllHooks turns the
/// hooks off (enabled-plugins-and-disable-all-hooks-print.json, cases 0 to 3).
fn invalidated(records: &[Value]) -> &[Value] {
    assert_eq!(records[0]["subtype"], "ui_invalidate");
    assert_eq!(records[0]["event"], "ui.render");
    &records[1..]
}

fn reply(records: &[Value], text: &str) {
    assert_eq!(records.len(), 3);
    assert_eq!(records[0]["type"], "system");
    assert_eq!(records[0]["subtype"], "init");
    assert_eq!(records[1]["type"], "assistant");
    assert_eq!(records[1]["message"]["content"][0]["text"], text);
    assert_eq!(records[2]["type"], "result");
    assert_eq!(records[2]["subtype"], "success");
    assert_eq!(records[2]["num_turns"], 1);
    assert_eq!(records[2]["result"], text);
}

fn startup(handlers: Value) -> Value {
    json!({"hooks":{"SessionStart":[{"hooks":handlers}]}})
}

fn exec_bash() -> &'static str {
    [
        r"C:\Program Files\Git\bin\bash.exe",
        r"C:\Program Files (x86)\Git\bin\bash.exe",
        "/bin/bash",
        "/usr/bin/bash",
    ]
    .into_iter()
    .find(|path| std::path::Path::new(path).is_file())
    .unwrap()
}

/// A terminal probe can start Git Bash before any FreshDirs exists.
#[cfg(windows)]
#[test]
fn probe_bash_with_missing_temp() {
    let probe = crate::common::shell::Probe::new();
    let missing = probe.temp.join("missing");
    let output = std::process::Command::new(exec_bash())
        .args(["-c", "cygpath -aw /tmp; test -d /tmp && test -w /tmp"])
        .current_dir(&probe.home)
        .env_clear()
        .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
        .env("HOME", &probe.home)
        .env("TEMP", &missing)
        .env("TMP", &missing)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn install(dirs: &FreshDirs, scope: &str) {
    for args in [
        &["plugin", "marketplace", "add", "./c10-market"][..],
        &[
            "plugin",
            "install",
            "c10-plugin@c10-market",
            "--scope",
            scope,
        ],
    ] {
        let output = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .envs(dirs.git_guard())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}

/// The startup probe's exec handler, using the test shell in the scrubbed environment.
fn plugin_start(scope: &str, trusted: bool, stream: bool) {
    let dirs = FreshDirs::new();
    if trusted {
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    }
    super::common::plugin::write_market(&dirs.workspace);
    let root = "./c10-market/plugins/c10-plugin";
    let hooks = dirs.workspace.join(root).join("hooks");
    let config = json!({"hooks":{"SessionStart":[{"matcher":"startup|clear|compact","hooks":[
        {"type":"command","command":exec_bash(),"args":["${CLAUDE_PLUGIN_ROOT}/hooks/start.sh"],"timeout":5}
    ]}]}});
    fs::write(hooks.join("hooks.json"), config.to_string()).unwrap();
    let output = r#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"MARKET_CONTEXT"}}"#;
    fs::write(hooks.join("start.sh"), format!("echo '{output}'\n")).unwrap();
    let mut args = STREAM.to_vec();
    args.push(INCLUDE);
    let suffix = if scope == "inline" {
        args.extend(["--plugin-dir", root]);
        "inline"
    } else {
        install(&dirs, scope);
        "c10-market"
    };
    let input = if stream {
        args.remove(1);
        args.extend(["--input-format", "stream-json"]);
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Hello\"}}\n"
    } else {
        ""
    };
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let records = lines(&print_input(&dirs, &mock, &args, input));
    let body = requests(mock, 1).remove(0);
    let init = records.iter().find(|r| r["subtype"] == "init").unwrap();
    assert_eq!(init["plugins"][0]["source"], format!("c10-plugin@{suffix}"));
    let context = body["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        (
            records[0]["subtype"].as_str(),
            context.starts_with("SessionStart hook additional context: MARKET_CONTEXT\n")
        ),
        (Some("hook_started"), true)
    );
    pair(
        &records,
        "SessionStart",
        &format!("{output}\n"),
        "",
        0,
        "success",
    );
    assert_eq!(records[2]["subtype"], "init");
    assert!(dirs
        .dir("config")
        .join(format!("plugins/data/c10-plugin-{suffix}"))
        .is_dir());
}

#[test]
fn plugin_hook_inline_control() {
    plugin_start("inline", false, false);
}

#[test]
fn plugin_hook_user_before_trust() {
    plugin_start("user", false, false);
}

#[test]
fn plugin_hook_user_with_stream_input() {
    plugin_start("user", true, true);
}

#[test]
fn plugin_hook_trusted_project() {
    plugin_start("project", true, false);
}

#[test]
fn plugin_hook_installed_turn_events() {
    let dirs = FreshDirs::new();
    super::common::plugin::write_market(&dirs.workspace);
    let events = ["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];
    let mut config = json!({"hooks":{}});
    for event in events {
        config["hooks"][event] = json!([{"hooks":[{"type":"command","command":"cat >> events"}]}]);
    }
    fs::write(
        dirs.workspace
            .join("c10-market/plugins/c10-plugin/hooks/hooks.json"),
        config.to_string(),
    )
    .unwrap();
    install(&dirs, "user");
    let settings = fs::read_to_string(dirs.dir("config").join("settings.json")).unwrap();
    let replay = pre_tool::run(
        &dirs,
        &serde_json::from_str(&settings).unwrap(),
        &["--allowedTools", "Bash(mkdir marker)"],
    );
    assert_eq!(replay.stderr, "");
    assert!(dirs.workspace.join("marker").is_dir());
    let inputs = fs::read_to_string(dirs.workspace.join("events")).unwrap_or_default();
    let inputs = inputs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .map(|input| input["hook_event_name"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(inputs, events);
}

#[test]
fn exec_plugin_events() {
    let dirs = FreshDirs::new();
    let root = dirs.workspace.join("plugin $folder");
    super::common::plugin::write_plugin(&root, "valid");
    let literal = "one \"arg\" with '$HOME' `tick`; * ~";
    let handler = json!({"type":"command","command":exec_bash(),"timeout":5,"args":[
        "${CLAUDE_PLUGIN_ROOT}/hooks/session-start.sh", literal, "",
        "${RYUZI_PLUGIN_ROOT}", "${CLAUDE_PLUGIN_DATA}:${RYUZI_PLUGIN_DATA}", "${RYUZI_PROJECT_DIR}"
    ]});
    let config = json!({"hooks":{
        "SessionStart":[{"matcher":"startup|clear|compact","hooks":[handler]}],
        "UserPromptSubmit":[{"hooks":[handler]}],
        "PreToolUse":[{"matcher":"Bash","hooks":[handler]}],
        "PostToolUse":[{"matcher":"Bash","hooks":[handler]}]
    }});
    fs::write(root.join("hooks/hooks.json"), config.to_string()).unwrap();
    fs::write(
        root.join("hooks/session-start.sh"),
        r#"set -e
test "$#" = 5
test "$3" = "$CLAUDE_PLUGIN_ROOT"
test "$4" = "$RYUZI_PLUGIN_DATA:$CLAUDE_PLUGIN_DATA"
test "$5" = "$RYUZI_PROJECT_DIR"
printf '%s\n' "$@" > args
read -r input
echo "$input" >> events
if test -n "$RYUZI_ENV_FILE"; then echo EXEC_CONTEXT; fi
"#,
    )
    .unwrap();
    let replay = pre_tool::run(
        &dirs,
        &json!({}),
        &[
            "--plugin-dir",
            "./plugin $folder",
            "--allowedTools",
            "Bash(mkdir marker)",
        ],
    );
    assert_start(&replay.bodies[0], "EXEC_CONTEXT");
    let data = forward(&dirs.dir("config").join("plugins/data/c10-plugin-inline"));
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("args")).unwrap(),
        format!(
            "{literal}\n\n{}\n{data}:{data}\n{}\n",
            forward(&root),
            forward(&dirs.workspace)
        )
    );
    let events = lines(&fs::read_to_string(dirs.workspace.join("events")).unwrap());
    assert_eq!(
        events
            .iter()
            .map(|input| &input["hook_event_name"])
            .collect::<Vec<_>>(),
        [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PostToolUse"
        ]
    );
}

#[test]
fn exec_settings_and_invalid_args() {
    let dirs = FreshDirs::new();
    let mut handlers = Vec::new();
    for args in [json!(null), json!("text"), json!(["valid", false])] {
        handlers.push(json!({"type":"command","command":"echo invalid > ran","args":args}));
    }
    handlers.push(json!({"type":"command","command":"printf",
        "args":["%s", "${CLAUDE_PLUGIN_ROOT} ${HOME} $HOME ~"]}));
    user(&dirs, &settings(json!(handlers)));
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let mut cmd = dirs.command(STREAM);
    #[cfg(windows)]
    let bin = std::path::Path::new(exec_bash())
        .ancestors()
        .nth(2)
        .unwrap()
        .join("usr/bin");
    #[cfg(not(windows))]
    let bin = "/usr/bin:/bin";
    cmd.arg(INCLUDE)
        .env("PATH", bin)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut cmd, "");
    assert!(output.status.success(), "{output:?}");
    let records = lines(&String::from_utf8(output.stdout).unwrap());
    pair(
        &records,
        "UserPromptSubmit",
        "${CLAUDE_PLUGIN_ROOT} ${HOME} $HOME ~",
        "",
        0,
        "success",
    );
    reply(&records[2..], "Mock reply.");
    check(
        &requests(mock, 1)[0],
        PROMPT,
        "\n\nUserPromptSubmit hook success: ${CLAUDE_PLUGIN_ROOT} ${HOME} $HOME ~",
    );
    assert!(!dirs.workspace.join("ran").exists());
}

#[test]
fn exec_missing() {
    let dirs = FreshDirs::new();
    user(
        &dirs,
        &settings(json!([{"type":"command","command":"c10-no-such-command","args":[]}])),
    );
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let records = stream(&dirs, &mock, true);
    pair(
        &records,
        "UserPromptSubmit",
        "",
        "c10-no-such-command: command not found\n",
        127,
        "error",
    );
    reply(&records[2..], "Mock reply.");
    check(&requests(mock, 1)[0], PROMPT, "");
}

/// plugin-dir-agents-hooks-mcp-print.json (registration, stream-json) and
/// plugin-dir-hook-data-print.json (hook-data-timing).
fn inline_start(dirs: &FreshDirs, extra: &[&str]) -> (Vec<Value>, Value) {
    let root = dirs.workspace.join("plugin folder");
    super::common::plugin::write_plugin(&root, "valid");
    let handler =
        json!({"type":"command","command":r#"bash "${CLAUDE_PLUGIN_ROOT}/hooks/start.sh""#});
    fs::write(
        root.join("hooks/hooks.json"),
        startup(json!([handler])).to_string(),
    )
    .unwrap();
    fs::write(
        root.join("hooks/start.sh"),
        r#"cat >> start.stdin
test -d "$RYUZI_PLUGIN_DATA" || exit 1
test "$CLAUDE_PLUGIN_ROOT" = "$RYUZI_PLUGIN_ROOT" || exit 1
test "$CLAUDE_PLUGIN_DATA" = "$RYUZI_PLUGIN_DATA" || exit 1
printf '%s\n' "$RYUZI" "$RYUZI_ENTRYPOINT" "$RYUZI_PROJECT_DIR" "$RYUZI_PLUGIN_ROOT" "$RYUZI_PLUGIN_DATA" "$RYUZI_ENV_FILE" >> start.env
echo 'c10 PluginSessionStart stdout line'
echo 'c10 PluginSessionStart stderr line' >&2
"#,
    )
    .unwrap();
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let mut args = STREAM.to_vec();
    args.extend(["--plugin-dir", "./plugin folder"]);
    args.extend_from_slice(extra);
    let records = lines(&print(dirs, &mock, &args));
    (records, requests(mock, 1).remove(0))
}

#[test]
fn inline_session_start_precedes_init() {
    let dirs = FreshDirs::new();
    let (records, body) = inline_start(&dirs, &[]);
    successful_pair(&records, "SessionStart", "Plugin");
    reply(&records[2..], "Mock reply.");
    assert_start(&body, "c10 PluginSessionStart stdout line");
    assert!(!body.to_string().contains("stderr line"));
    let session = records[2]["session_id"].as_str().unwrap();
    let input = fs::read_to_string(dirs.workspace.join("start.stdin")).unwrap();
    let stdin: Value = serde_json::from_str(&input).unwrap();
    let transcript = stdin["transcript_path"].as_str().unwrap();
    assert!(transcript.ends_with(&format!("{session}.jsonl")));
    let expected = json!({"session_id":session, "transcript_path":transcript,
        "cwd":dirs.workspace, "hook_event_name":"SessionStart", "source":"startup"});
    assert_eq!(input, format!("{expected}\n"));
    let config = dirs.dir("config");
    let file = config
        .join("session-env")
        .join(session)
        .join("sessionstart-hook-0.sh");
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("start.env")).unwrap(),
        format!(
            "1\nsdk-cli\n{}\n{}\n{}\n{}\n",
            forward(&dirs.workspace),
            forward(&dirs.workspace.join("plugin folder")),
            forward(&config.join("plugins/data/c10-plugin-inline")),
            file.display()
        )
    );
}

/// Repeated flags have not been measured against the comparator.
#[test]
fn repeated_inline_directory_runs_once() {
    let dirs = FreshDirs::new();
    let (records, body) = inline_start(&dirs, &["--plugin-dir", "plugin folder"]);
    successful_pair(&records, "SessionStart", "Plugin");
    reply(&records[2..], "Mock reply.");
    assert_eq!(records[2]["plugins"].as_array().unwrap().len(), 1);
    assert_start(&body, "c10 PluginSessionStart stdout line");
}

/// session-start-json-context-and-exit2-print.json, hs-json-context.
#[test]
fn session_start_json_context_opens_request_one() {
    for inline in [false, true] {
        let dirs = FreshDirs::new();
        let handler = script(
            &dirs,
            "context",
            r#"echo '{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"HS_JSON_CONTEXT"}}'"#,
        );
        let settings = startup(json!([handler]));
        let mut args = vec!["-p", PROMPT];
        if inline {
            let hooks = dirs.workspace.join("p/hooks");
            fs::create_dir_all(&hooks).unwrap();
            fs::write(hooks.join("hooks.json"), settings.to_string()).unwrap();
            args.extend(["--plugin-dir", "p"]);
        } else {
            user(&dirs, &settings);
        }
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        print(&dirs, &mock, &args);
        let body = requests(mock, 1).remove(0);
        let system = &body["messages"][1];
        assert_eq!(system["role"], "system");
        let text = system["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with(
            "SessionStart hook additional context: HS_JSON_CONTEXT\n\n# Environment\n"
        ));
        assert_eq!(body.to_string().matches("HS_JSON_CONTEXT").count(), 1);
    }
}

/// enabled-plugins-and-disable-all-hooks-print.json, both --plugin-dir cases.
#[test]
fn inline_session_start_respects_settings() {
    let off = json!({"enabledPlugins":{"c10-plugin@inline":false}});
    let on = json!({"enabledPlugins":{"c10-plugin@inline":true}});
    let disabled = json!({"disableAllHooks":true});
    // A trusted project's true overrides the user's false. The first row below
    // repeats the same settings without trust.
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    user(&dirs, &off);
    fs::create_dir_all(dirs.workspace.join(".ryuzi")).unwrap();
    fs::write(dirs.workspace.join(".ryuzi/settings.json"), on.to_string()).unwrap();
    let (records, body) = inline_start(&dirs, &[]);
    successful_pair(&records, "SessionStart", "Plugin");
    reply(&records[2..], "Mock reply.");
    assert_start(&body, "c10 PluginSessionStart stdout line");

    for (personal, project, local, trusted, loaded) in [
        (Some(&off), Some(&on), None, false, false),
        (Some(&off), None, Some(&on), false, false),
        (None, Some(&off), Some(&on), false, false),
        (Some(&disabled), None, None, false, true),
        (Some(&off), None, None, false, false),
        (None, Some(&off), None, false, false),
        (None, None, Some(&off), false, false),
        (None, Some(&disabled), None, true, true),
        (None, None, Some(&disabled), true, true),
    ] {
        let dirs = FreshDirs::new();
        if trusted {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        if let Some(settings) = personal {
            user(&dirs, settings);
        }
        for (file, settings) in [("settings.json", project), ("settings.local.json", local)] {
            if let Some(settings) = settings {
                let folder = dirs.workspace.join(".ryuzi");
                fs::create_dir_all(&folder).unwrap();
                fs::write(folder.join(file), settings.to_string()).unwrap();
            }
        }
        let (records, body) = inline_start(&dirs, &[]);
        let records = if [personal, project, local].contains(&Some(&disabled)) {
            invalidated(&records)
        } else {
            &records
        };
        reply(records, "Mock reply.");
        assert_eq!(
            records[0]["plugins"].as_array().unwrap().len(),
            usize::from(loaded)
        );
        assert_eq!(body.to_string().contains("c10-plugin:hello:"), loaded);
        let skill = "c10-plugin:c10-plugin-skill";
        // The bundled deep-research workflow comes before the plugin's entries.
        assert_eq!(
            records[0]["skills"],
            if loaded {
                json!(["deep-research", skill])
            } else {
                json!(["deep-research"])
            }
        );
        // The bundled /loop follows the plugin's commands (fixtures/background/loop-print.json).
        assert_eq!(
            records[0]["slash_commands"],
            if loaded {
                json!(["deep-research", "c10-plugin:hello", skill, "loop"])
            } else {
                json!(["deep-research", "loop"])
            }
        );
        assert!(!body.to_string().contains("PluginSessionStart"));
        assert!(!dirs.workspace.join("start.stdin").exists());
        assert!(!dirs.dir("config").join("plugins/data").exists());
    }
}

fn both(dirs: &FreshDirs, tag: &str) {
    let mut config = json!({"hooks":{}});
    for event in ["SessionStart", "UserPromptSubmit"] {
        let handler = script(
            dirs,
            event,
            &format!(
                r#"cat > "$C10_HOOK_LOG/{event}.stdin"
printf '%s\n' "$RYUZI" "$RYUZI_ENTRYPOINT" "$RYUZI_PROJECT_DIR" "$ANTHROPIC_API_KEY" "$RYUZI_ENV_FILE" "$RYUZI_PLUGIN_ROOT" "$RYUZI_PLUGIN_DATA" > "$C10_HOOK_LOG/{event}.env"
echo 'c10 {tag}{event} stdout line'
echo 'c10 {tag}{event} stderr line' >&2
echo {event} >> "$C10_HOOK_LOG/order"
"#
            ),
        );
        config["hooks"][event] = json!([{"hooks":[handler]}]);
    }
    user(dirs, &config);
}

fn assert_start(body: &Value, line: &str) {
    let text = body["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with(&format!(
            "SessionStart:startup hook success: {line}\n\n# Environment\n"
        )),
        "{text}"
    );
    assert_eq!(
        body.to_string()
            .matches("SessionStart:startup hook")
            .count(),
        1
    );
}

fn combined(include: Option<bool>) {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    both(&dirs, "");
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    if let Some(include) = include {
        let records = stream(&dirs, &mock, include);
        successful_pair(&records, "SessionStart", "");
        if include {
            successful_pair(&records[2..], "UserPromptSubmit", "");
            assert_ne!(records[0]["hook_id"], records[2]["hook_id"]);
        }
        reply(&records[if include { 4 } else { 2 }..], "Mock reply.");
    } else {
        assert_eq!(print(&dirs, &mock, &["-p", PROMPT]), "Mock reply.\n");
    }
    let body = requests(mock, 1).remove(0);
    check(
        &body,
        PROMPT,
        "\n\nUserPromptSubmit hook success: c10 UserPromptSubmit stdout line",
    );
    assert_start(&body, "c10 SessionStart stdout line");
    assert!(!body.to_string().contains("stderr line"));
    let log = |name: &str| fs::read_to_string(dirs.harness().join(name)).unwrap();
    assert_eq!(log("order"), "SessionStart\nUserPromptSubmit\n");
    let prompt: Value = serde_json::from_str(&log("UserPromptSubmit.stdin")).unwrap();
    let session = prompt["session_id"].as_str().unwrap();
    let expected = json!({"session_id":session, "transcript_path":prompt["transcript_path"],
        "cwd":dirs.workspace, "hook_event_name":"SessionStart", "source":"startup"});
    assert_eq!(log("SessionStart.stdin"), format!("{expected}\n"));
    let env = format!("1\nsdk-cli\n{}\n{DUMMY_KEY}\n", forward(&dirs.workspace));
    let file = dirs
        .dir("config")
        .join("session-env")
        .join(session)
        .join("sessionstart-hook-0.sh");
    assert_eq!(
        log("SessionStart.env"),
        format!("{env}{}\n\n\n", file.display())
    );
    assert_eq!(log("UserPromptSubmit.env"), format!("{env}\n\n\n"));
    let entries: Vec<_> = dirs
        .entries("config")
        .into_iter()
        .filter(|s| s.starts_with("session-env"))
        .collect();
    assert_eq!(
        entries,
        ["session-env/".to_owned(), format!("session-env/{session}/")]
    );
}

#[test]
fn print_hook_combined_text() {
    combined(None);
}

#[test]
fn print_hook_combined_stream() {
    combined(Some(false));
}

#[test]
fn print_hook_combined_stream_include() {
    combined(Some(true));
}

#[test]
fn print_hook_hk_session_start() {
    // user-prompt-submit-block-and-startup-print.json, hk-session-start.
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    user(
        &dirs,
        &startup(json!([script(
            &dirs,
            "theta",
            "printf 'START_THETA\\r\\n'"
        )])),
    );
    let mock = MockProvider::start(dirs.harness(), "Hello.");
    let result: Value = serde_json::from_str(&print(
        &dirs,
        &mock,
        &[
            "-p",
            "Say hello.",
            "--model",
            "claude-opus-5-5",
            "--output-format",
            "json",
        ],
    ))
    .unwrap();
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/user-prompt-submit-block-and-startup-print.json"
    ))
    .unwrap();
    let expected = &fixture["cases"][2]["expect"];
    assert_eq!(
        json!(result.as_object().unwrap().keys().collect::<Vec<_>>()),
        expected["stdoutKeys"]
    );
    for (key, value) in expected["stdoutJson"].as_object().unwrap() {
        assert_eq!(result[key], *value);
    }
    let body = requests(mock, 1).remove(0);
    check(&body, "Say hello.", "");
    assert_start(&body, "START_THETA");
    let path = dirs
        .entries("config")
        .into_iter()
        .find(|s| s.ends_with(".jsonl"))
        .unwrap();
    let journal = fs::read_to_string(dirs.dir("config").join(path)).unwrap();
    let notes: Vec<_> = lines(&journal)
        .into_iter()
        .filter(|v| v["type"] == "system" && v["subtype"] == "message")
        .collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0]["content"],
        "SessionStart:startup hook success: START_THETA"
    );
}

#[test]
fn print_hook_marker_with_and_without_option() {
    // plugin-dir-hook-data-print.json, hook_response, replayed from the user's file.
    let dirs = FreshDirs::new();
    user(
        &dirs,
        &settings(json!([script(&dirs, "marker", "echo DATA_HOOK_MARKER")])),
    );
    let mock = MockProvider::start(dirs.harness(), "C10_REPLY");
    let mut args = vec![
        "-p",
        "C10_PROMPT",
        "--verbose",
        "--output-format",
        "stream-json",
    ];
    reply(&lines(&print(&dirs, &mock, &args)), "C10_REPLY");
    args.push(INCLUDE);
    let records = lines(&print(&dirs, &mock, &args));
    pair(
        &records,
        "UserPromptSubmit",
        "DATA_HOOK_MARKER\n",
        "",
        0,
        "success",
    );
    reply(&records[2..], "C10_REPLY");
    for body in requests(mock, 2) {
        check(
            &body,
            "C10_PROMPT",
            "\n\nUserPromptSubmit hook success: DATA_HOOK_MARKER",
        );
    }
}

#[test]
fn print_hook_block_records() {
    let dirs = FreshDirs::new();
    user(
        &dirs,
        &settings(json!([script(
            &dirs,
            "block2",
            "echo before\necho reason >&2\nexit 2"
        )])),
    );
    let mock = MockProvider::start(dirs.harness(), "unused");
    let records = stream(&dirs, &mock, true);
    requests(mock, 0);
    pair(
        &records,
        "UserPromptSubmit",
        "before\n",
        "reason\n",
        2,
        "error",
    );
    assert_eq!(records.len(), 3);
    assert_eq!(records[2]["type"], "result");
    assert_eq!(records[2]["num_turns"], 0);
    assert!(records[2]["result"].as_str().unwrap().contains("reason\n"));
}

// hook-timeout-and-missing-command-print.json. Text and JSON also accept the flag silently.
fn failure(timeout: bool, format: &str) {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let handler = if timeout {
        let mut handler = script(&dirs, "slow", "cat > attempted\nsleep 5\necho discard");
        handler["timeout"] = json!(1);
        handler
    } else {
        json!({"type":"command","command":"c10-no-such-command"})
    };
    user(&dirs, &settings(json!([handler])));
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    match format {
        "stream-json" => {
            let records = stream(&dirs, &mock, true);
            if timeout {
                pair(&records, "UserPromptSubmit", "", "", 1, "cancelled");
            } else {
                let stderr = records[1]["stderr"].as_str().unwrap();
                assert!(
                    stderr.ends_with("bash: line 1: c10-no-such-command: command not found\n")
                        || stderr.ends_with("bash: c10-no-such-command: command not found\n"),
                    "{stderr}"
                );
                pair(&records, "UserPromptSubmit", "", stderr, 127, "error");
            }
            reply(&records[2..], "Mock reply.");
        }
        "text" => {
            assert_eq!(print(&dirs, &mock, &["-p", PROMPT]), "Mock reply.\n");
            assert_eq!(
                print(&dirs, &mock, &["-p", PROMPT, INCLUDE]),
                "Mock reply.\n"
            );
        }
        _ => {
            let output = print(
                &dirs,
                &mock,
                &["-p", PROMPT, "--output-format", "json", INCLUDE],
            );
            let result: Value = serde_json::from_str(&output).unwrap();
            assert_eq!(result["result"], "Mock reply.");
            assert_eq!(result["num_turns"], 1);
            assert!(!output.contains("hook"));
        }
    }
    for body in requests(mock, if format == "text" { 2 } else { 1 }) {
        check(&body, PROMPT, "");
        let text = body["messages"][1]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("# Environment\n"));
        assert!(!text.contains("discard") && !text.contains("c10-no-such-command"));
    }
    assert_eq!(dirs.workspace.join("attempted").exists(), timeout);
}

#[test]
fn print_hook_timeout_text() {
    failure(true, "text");
}
#[test]
fn print_hook_missing_text() {
    failure(false, "text");
}
#[test]
fn print_hook_timeout_json() {
    failure(true, "json");
}
#[test]
fn print_hook_missing_json() {
    failure(false, "json");
}
#[test]
fn print_hook_timeout_stream() {
    failure(true, "stream-json");
}
#[test]
fn print_hook_missing_stream() {
    failure(false, "stream-json");
}

#[test]
fn print_hook_startup_matchers_and_disable() {
    let dirs = FreshDirs::new();
    let mut groups = vec![json!({"hooks":[script(&dirs,"absent","echo absent >> ran")]})];
    for (i, matcher) in json!([
        "",
        "*",
        "startup",
        "resume",
        "^startup$",
        "Startup",
        " startup",
        null,
        1,
        "startup|clear|compact",
        "resume|clear|compact",
        "start.*",
        "start"
    ])
    .as_array()
    .unwrap()
    .iter()
    .enumerate()
    {
        let h = script(&dirs, &format!("case{i}"), &format!("echo {i} >> ran"));
        groups.push(json!({"matcher":matcher,"hooks":[h]}));
    }
    let mut config = json!({"hooks":{"SessionStart":groups}, "disableAllHooks":true});
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    user(&dirs, &config);
    reply(invalidated(&stream(&dirs, &mock, false)), "Mock reply.");
    assert!(!dirs.workspace.join("ran").exists());
    assert!(!dirs.dir("config").join("session-env").exists());
    config["disableAllHooks"] = json!(false);
    user(&dirs, &config);
    print(&dirs, &mock, &["-p", PROMPT]);
    requests(mock, 2);
    assert_eq!(
        fs::read_to_string(dirs.workspace.join("ran")).unwrap(),
        "absent\n0\n1\n2\n4\n9\n11\n"
    );
}

#[test]
fn print_hook_continue_without_history_starts_a_new_session() {
    // Like print_continues_the_working_directorys_newest_session in tests/sessions.rs.
    let dirs = FreshDirs::new();
    both(&dirs, "");
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    print(&dirs, &mock, &["-p", PROMPT, "--continue"]);
    assert_start(&requests(mock, 1)[0], "c10 SessionStart stdout line");
}

#[test]
fn print_hook_startup_resume_and_continue() {
    let dirs = FreshDirs::new();
    both(&dirs, "");
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    print(&dirs, &mock, &["-p", PROMPT]);
    let input: Value =
        serde_json::from_slice(&fs::read(dirs.harness().join("UserPromptSubmit.stdin")).unwrap())
            .unwrap();
    let session = input["session_id"].as_str().unwrap();
    print(&dirs, &mock, &["-p", "Next.", "--resume", session]);
    print(&dirs, &mock, &["-p", "Last.", "--continue"]);
    let bodies = requests(mock, 3);
    assert_eq!(
        fs::read_to_string(dirs.harness().join("order")).unwrap(),
        "SessionStart\nUserPromptSubmit\nUserPromptSubmit\nUserPromptSubmit\n"
    );
    assert_start(&bodies[0], "c10 SessionStart stdout line");
    for body in &bodies[1..] {
        assert_eq!(
            body["messages"][1]["content"],
            bodies[0]["messages"][1]["content"][0]["text"]
        );
        assert_eq!(
            body.to_string()
                .matches("SessionStart:startup hook")
                .count(),
            1
        );
    }
}

#[test]
fn print_hook_startup_once_for_stream_input() {
    let dirs = FreshDirs::new();
    both(&dirs, "");
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let record = "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Hello\"}}\n";
    let records = lines(&print_input(
        &dirs,
        &mock,
        &[
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            INCLUDE,
        ],
        &record.repeat(2),
    ));
    successful_pair(&records, "SessionStart", "");
    successful_pair(&records[2..], "UserPromptSubmit", "");
    reply(&records[4..7], "Mock reply.");
    successful_pair(&records[7..], "UserPromptSubmit", "");
    reply(&records[9..], "Mock reply.");
    for body in requests(mock, 2) {
        assert_eq!(
            body.to_string()
                .matches("SessionStart:startup hook")
                .count(),
            1
        );
    }
}

#[test]
fn print_hook_startup_ignores_wrong_event_invalid_json_and_failures() {
    let dirs = FreshDirs::new();
    let handlers = [
        script(
            &dirs,
            "json",
            r#"echo ' {"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":"discard"}}'"#,
        ),
        script(&dirs, "array", "echo '[discard'"),
        script(&dirs, "one", "echo discard\necho bad >&2\nexit 1"),
        script(&dirs, "two", "echo discard\necho bad >&2\nexit 2"),
        script(&dirs, "plain", "echo kept"),
    ];
    user(&dirs, &startup(json!(handlers)));
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let records = stream(&dirs, &mock, false);
    assert_eq!(records.len(), 13);
    pair(
        &records[4..],
        "SessionStart",
        "discard\n",
        "bad\n",
        1,
        "error",
    );
    pair(
        &records[6..],
        "SessionStart",
        "discard\n",
        "bad\n",
        2,
        "error",
    );
    reply(&records[10..], "Mock reply.");
    let body = requests(mock, 1).remove(0);
    assert_start(&body, "kept");
    assert!(!body.to_string().contains("discard"));
}

#[test]
fn print_hook_startup_timeout_ends_sleeping_child() {
    startup_timeout(false);
}

#[test]
fn exec_timeout_ends_sleeping_child() {
    startup_timeout(true);
}

fn startup_timeout(exec: bool) {
    let dirs = FreshDirs::new();
    let mut handler = script(
        &dirs,
        "start-sleep",
        "(echo started > child; sleep 3; echo survived > survivor) &\nsleep 8\necho done > parent",
    );
    if exec {
        handler["command"] = json!(exec_bash());
        handler["args"] = json!([forward(&dirs.harness().join("start-sleep.sh"))]);
    }
    handler["timeout"] = json!(2);
    user(&dirs, &startup(json!([handler])));
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let start = std::time::Instant::now();
    let records = stream(&dirs, &mock, false);
    assert!(dirs.workspace.join("child").exists());
    assert!((2.0..7.0).contains(&start.elapsed().as_secs_f64()));
    pair(&records, "SessionStart", "", "", 1, "cancelled");
    reply(&records[2..], "Mock reply.");
    let body = requests(mock, 1).remove(0);
    assert!(!body.to_string().contains("SessionStart"));
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(!dirs.workspace.join("survivor").exists());
    assert!(!dirs.workspace.join("parent").exists());
}
