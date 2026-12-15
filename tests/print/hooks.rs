//! UserPromptSubmit print cases from fixtures/extensions.
use super::{feed, forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use serde_json::{json, Value};
use std::fs;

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
    let mut cmd = dirs.command(args);
    cmd.env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("C10_HOOK_LOG", dirs.harness())
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut cmd, "");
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
    let handler = script(
        &dirs,
        "user",
        "echo 'c10 User-UserPromptSubmit stdout line'\necho 'stderr line' >&2\n",
    );
    user(&dirs, &settings(json!([handler])));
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
    print(
        &dirs,
        &mock,
        &[
            "-p",
            "Create the marker directory.",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
    );
    let bodies = requests(mock, 2);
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
fn print_hook_project_and_local_never_run() {
    for trusted in [false, true] {
        let dirs = FreshDirs::new();
        if trusted {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        let project = dirs.workspace.join(".ryuzi");
        fs::create_dir(&project).unwrap();
        let other = script(&dirs, "other", "echo unexpected >> ran");
        let mut settings = settings(json!([other]));
        for file in ["settings.json", "settings.local.json"] {
            fs::write(project.join(file), settings.to_string()).unwrap();
        }
        settings["hooks"]["SessionStart"] = settings["hooks"]["UserPromptSubmit"].clone();
        settings["hooks"]["UserPromptSubmit"][0]["hooks"] = json!([
            {"type":"prompt","command":other["command"]},script(&dirs,"own","echo user >> ran")]);
        user(&dirs, &settings);
        replay(&dirs);
        assert_eq!(
            fs::read_to_string(dirs.workspace.join("ran")).unwrap(),
            "user\n"
        );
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
    // pretooluse-hook-bounds-and-json-print.json, timeout 2, sleep 8.
    let dirs = FreshDirs::new();
    let mut handler = script(
        &dirs,
        "sleep",
        r#"(echo started > child; sleep 3; echo survived > survivor) &
echo discard
sleep 8
echo done > parent
"#,
    );
    handler["timeout"] = json!(2);
    user(&dirs, &settings(json!([handler])));
    let start = std::time::Instant::now();
    let body = replay(&dirs);
    assert!(dirs.workspace.join("child").exists());
    assert!((2.0..7.0).contains(&start.elapsed().as_secs_f64()));
    assert!(!body.to_string().contains("discard"));
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(!dirs.workspace.join("survivor").exists());
    assert!(!dirs.workspace.join("parent").exists());
}
