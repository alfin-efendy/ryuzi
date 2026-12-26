//! Named accounts and Combos through the packaged binary and loopback mock.
#![cfg(windows)]
mod common;
use common::{mock::MockProvider, FreshDirs};
use std::io::Write;
use std::process::Stdio;

#[test]
fn wiring_binary_has_no_retired_slash_commands() {
    let bytes = std::fs::read(env!("CARGO_BIN_EXE_ryuzi")).unwrap();
    let mut hits = Vec::new();
    for (i, _) in bytes.iter().enumerate().filter(|(_, b)| **b == b'/') {
        // `combo::` begins a Combo's Model ID, and the linker can put it right after a text that
        // ends in a slash, as git's `origin/`.
        if bytes[i..].starts_with(b"/combo::") {
            continue;
        }
        for name in ["/setup", "/account ", "/combo", "/test "] {
            if bytes[i..].starts_with(name.as_bytes()) {
                hits.push((name, i));
            }
        }
    }
    assert!(hits.is_empty(), "retired commands at byte offsets {hits:?}");
}

#[test]
fn wiring_script_errors_preserve_output_and_status() {
    let dirs = FreshDirs::new();
    for (args, expected) in [
        (["auth", "login"], "Specify a provider.\n"),
        (
            ["combo", "set"],
            "Usage: ryuzi combo list | set NAME STRATEGY [--continue-turn] PROVIDER:LABEL:MODEL[@WEIGHT] ... | delete NAME\n",
        ),
    ] {
        let out = dirs.command(&args).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, expected.as_bytes());
    }
}

#[test]
fn usage_replaces_both_auth_commands() {
    let dirs = FreshDirs::new();
    let run = |args: &[&str]| {
        dirs.command(args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .output()
            .unwrap()
    };
    for name in ["quota", "reset-credit", "unknown"] {
        let out = run(&["auth", name, "openai", "--account", "work"]);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"ryuzi: unsupported invocation\n");
    }
    for (args, expected) in [
        (&["usage"][..], "No signed-in subscription accounts.\n"),
        (&["usage", "--json"], "[]\n"),
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(out.stdout, expected.as_bytes());
        assert!(out.stderr.is_empty());
    }
    for (p, error) in [
        ("missing", "Unknown provider: missing"),
        ("openai", "Unknown account."),
    ] {
        let out = run(&["usage", p, "--account", "work"]);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), error);
    }
}

#[test]
fn usage_keeps_unreadable_accounts_in_provider_order_and_can_open_settings() {
    use serde_json::json;
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    // Only metadata is readable. No grant can be sent to a live service.
    let account = |label: &str| {
        json!({
            "accounts": [{"id": "internal", "method": "plan", "label": label}],
            "default": "internal"
        })
    };
    let data = json!({
        "antigravity": account("A"),
        "openai": account("Work.B"),
        "anthropic": account("Z")
    });
    std::fs::write(profile.join("credentials.json"), data.to_string()).unwrap();
    let run = |args: &[&str], status| {
        let out = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", profile)
            .env("RYUZI_NO_BROWSER", "1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status));
        assert!(out.stderr.is_empty());
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(
        run(&["usage"], 1),
        "anthropic subscription · Z\nunavailable\n\nopenai subscription · Work.B\nunavailable\n\nantigravity subscription · A\nunavailable\n"
    );
    let text = run(&["usage", "openai", "--account", "Work.B", "--json"], 1);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap(),
        json!([{"provider":"openai","label":"Work.B","active":true,"windows":[]}])
    );
    let opened = run(
        &[
            "usage",
            "reset-credit",
            "openai",
            "--account",
            "Work.B",
            "--open",
        ],
        0,
    );
    assert!(opened.starts_with("https://chatgpt.com/settings/usage\n"));
    assert!(opened.ends_with(
        "for Work.B. Review and confirm any available reset there. Ryuzi did not spend a credit.\n"
    ));
}

#[test]
fn account_precedence_and_combo_identity_survive_relaunch() {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "accepted");
    let run = |args: &[&str], input: &str, env: &str, success: bool| {
        let mut child = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("OPENAI_API_KEY", env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!log.contains("dummy-provider-"));
        assert_eq!(out.status.success(), success, "{args:?}: {log}");
        log
    };
    let work = "dummy-provider-work";
    let personal = "dummy-provider-personal";
    let env = "dummy-provider-env";
    run(
        &["auth", "setup"],
        &format!("openai\napi_key\nwork\n{work}\n"),
        "",
        true,
    );
    run(
        &["auth", "setup"],
        &format!("openai\n+\napi_key\npersonal\n{personal}\n"),
        "",
        true,
    );
    assert!(run(&["auth", "setup"], "openai\nwork\n", "", true).contains("* work"));
    let status = run(&["auth", "status"], "", "", true);
    let status: serde_json::Value = serde_json::from_str(&status).unwrap();
    let rows = &status["providers"][1]["accounts"];
    assert_eq!(rows[0]["default"], true);
    assert_eq!(rows[1]["label"], "personal");
    assert!(run(
        &[
            "auth",
            "login",
            "openai",
            "--method",
            "oauth",
            "--account",
            "../bad"
        ],
        "",
        "",
        false
    )
    .contains("label"));
    assert!(run(
        &["usage", "reset-credit", "openai", "--account", "work"],
        "",
        "",
        false
    )
    .contains("do not expose"));
    assert!(run(&["auth", "setup"], "opencode-free\n", "", true).contains("public access"));
    for args in [
        &["auth", "login", "antigravity"][..],
        &["auth", "login", "antigravity", "--method", "api_key"],
    ] {
        let error = run(args, "", "", false);
        assert!(error.contains("does not accept API keys"), "{error}");
    }
    let print = ["-p", "hello", "--model", "openai::example"];
    // A logout takes no revoke option; the runs below still use `work`.
    let refused = run(
        &["auth", "logout", "openai", "--account", "work", "--revoke"],
        "",
        "",
        false,
    );
    assert!(refused.contains("unsupported invocation"), "{refused}");
    assert!(!refused.contains("No account was changed"), "{refused}");
    run(&print, "", "", true);
    run(&print, "", env, true);
    run(
        &[
            "-p",
            "hello",
            "--model",
            "openai::example",
            "--account",
            "personal",
        ],
        "",
        env,
        true,
    );
    run(&["auth", "use", "openai", "personal"], "", "", true);
    run(&print, "", "", true);
    run(
        &[
            "combo",
            "set",
            "team",
            "priority",
            "openai:work:example",
            "openai:personal:example",
        ],
        "",
        "",
        true,
    );
    run(
        &["auth", "rename", "openai", "work", "office"],
        "",
        "",
        true,
    );
    let combo = ["-p", "hello", "--model", "combo::team"];
    assert!(run(&["combo", "list"], "", "", true).contains("openai:office:"));
    run(&combo, "", env, true);
    run(
        &["auth", "logout", "openai", "--account", "office"],
        "",
        "",
        true,
    );
    run(
        &["auth", "login", "openai", "--account", "office"],
        work,
        "",
        true,
    );
    assert!(run(&["combo", "list"], "", "", true).contains("[missing account]"));
    run(&combo, "", env, false);
    run(
        &[
            "-p",
            "hello",
            "--model",
            "openai::example",
            "--account",
            "missing",
        ],
        "",
        env,
        false,
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 5);
    for (request, key) in requests.iter().zip([work, env, personal, personal, work]) {
        assert!(request["headers"]
            .array()
            .iter()
            .any(|h| h[0].str().eq_ignore_ascii_case("authorization")
                && h[1].str() == format!("Bearer {key}")));
    }
}

fn configure_combo(dirs: &FreshDirs, args: &[&str], input: &str) {
    let mut child = dirs
        .command(args)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn print_combo(dirs: &FreshDirs, replies: &[(&str, &str, u16, &str)], success: bool) -> String {
    run_combo(dirs, replies, success, false)
}

fn run_combo(
    dirs: &FreshDirs,
    replies: &[(&str, &str, u16, &str)],
    success: bool,
    history: bool,
) -> String {
    use std::io::{BufRead, BufReader, Read};
    use std::time::{Duration, Instant};

    struct Running(std::process::Child);
    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", server.local_addr().unwrap());
    let mut args = vec!["-p", "--model", "combo::team"];
    if history {
        args.extend([
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ]);
    } else {
        args.push("synthetic-prompt");
    }
    // The server must keep accepting while the child writes stream-json, even if the
    // output exceeds a pipe buffer. Capture both streams outside the observed folders.
    let stdout = dirs.harness().join("combo.stdout");
    let stderr = dirs.harness().join("combo.stderr");
    let child = dirs
        .command(&args)
        .stdin(Stdio::piped())
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("OPENAI_BASE_URL", url)
        .stdout(std::fs::File::create(&stdout).unwrap())
        .stderr(std::fs::File::create(&stderr).unwrap())
        .spawn()
        .unwrap();
    let mut running = Running(child);
    let child = &mut running.0;
    let mut input = child.stdin.take().unwrap();
    if history {
        for prompt in ["synthetic-prompt", "follow-up"] {
            writeln!(
                input,
                "{}",
                serde_json::json!({"type":"user","message":{"role":"user","content":prompt}})
            )
            .unwrap();
        }
    }
    drop(input);
    server.set_nonblocking(true).unwrap();
    let mut count = 0;
    let deadline = Instant::now() + Duration::from_secs(30);
    let exit = loop {
        assert!(
            Instant::now() < deadline,
            "combo print did not exit within 30s after {count} requests, script {replies:?}"
        );
        // Check the queue even after exit so a final connection cannot go unnoticed.
        let exited = child.try_wait().unwrap();
        let (mut socket, _) = match server.accept() {
            Ok(connection) => connection,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if let Some(status) = exited {
                    break status;
                }
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            Err(error) => panic!("{error}"),
        };
        socket.set_nonblocking(false).unwrap();
        let timeout = Some(Duration::from_secs(5));
        socket.set_read_timeout(timeout).unwrap();
        socket.set_write_timeout(timeout).unwrap();
        let mut reader = BufReader::new(&socket);
        let mut path = String::new();
        assert!(reader.read_line(&mut path).unwrap() > 0, "empty connection");
        let mut length = 0;
        let mut account = String::new();
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap();
                } else if name.eq_ignore_ascii_case("authorization") {
                    if let Some(label) = value.trim().strip_prefix("Bearer dummy-provider-") {
                        account = label.to_owned();
                    }
                }
            }
        }
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let request = serde_json::from_slice::<serde_json::Value>(&bytes);
        let Some(&(expected, model, status, headers)) = replies.get(count) else {
            let request = request.unwrap_or_default();
            let last = request["messages"].as_array().and_then(|m| m.last());
            panic!(
                "unexpected request {}: {} account {account:?}, model {}, last message {last:?}, \
                 script {replies:?}, saved limits file: {}",
                count + 1,
                path.trim(),
                request["model"],
                dirs.dir("config").join("combo-limits.json").exists()
            );
        };
        count += 1;
        assert_eq!(path, "POST /v1/chat/completions HTTP/1.1\r\n");
        let request = request.unwrap();
        assert_eq!(account, expected, "request {count}");
        assert_eq!(request["model"], model);
        assert!(request["messages"].to_string().contains("synthetic-prompt"));
        if history {
            let messages = request["messages"].as_array().unwrap();
            let follow_up = serde_json::json!({"role":"user","content":"follow-up"});
            assert_eq!(messages.contains(&follow_up), count == 3, "request {count}");
        }
        let body = match status {
            200 => "data: {\"id\":\"mock\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
            401 if history => r#"{"error":{"type":"authentication_error","message":"Rejected."}}"#,
            401 => r#"{"error":{"code":"token_revoked","message":"Sign-in revoked by owner."}}"#,
            403 => r#"{"error":{"message":"Permission denied."}}"#,
            _ => r#"{"error":{"message":"No quota."}}"#,
        };
        let retry = if status == 401 {
            ""
        } else {
            "X-Should-Retry: false\r\n"
        };
        write!(socket, "HTTP/1.1 {status} Reply\r\nContent-Type: text/event-stream\r\n{retry}{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    };
    let stderr = std::fs::read_to_string(stderr).unwrap();
    let stdout = std::fs::read_to_string(stdout).unwrap();
    assert_eq!(exit.success(), success, "{stderr}");
    assert_eq!(count, replies.len());
    if success && history {
        // No stream-json record holds a notice line.
        assert!(!stdout.contains("Continuing on"), "{stdout}");
    } else if success {
        assert_eq!(stdout.trim(), "hello");
    } else if replies.last().is_some_and(|reply| reply.2 == 401) {
        assert_eq!(stdout.trim(), "Invalid API key · Fix external API key");
    }
    stderr
}

#[test]
fn combo_print_reports_revocation_and_remembers_only_confirmed_limits() {
    let dirs = FreshDirs::new();
    for name in ["first", "second"] {
        configure_combo(
            &dirs,
            &["auth", "login", "openai", "--account", name],
            &format!("dummy-provider-{name}\n"),
        );
    }
    configure_combo(
        &dirs,
        &[
            "combo",
            "set",
            "team",
            "priority",
            "openai:first:alpha",
            "openai:second:beta",
        ],
        "",
    );
    let first = ("first", "alpha", 200, "");
    let second = ("second", "beta", 200, "");
    let stderr = print_combo(&dirs, &[("first", "alpha", 401, ""), second], true);
    assert_eq!(
        stderr
            .lines()
            .filter(|line| line.contains("OpenAI account first refused: Sign-in revoked by owner."))
            .count(),
        1,
        "{stderr}"
    );
    print_combo(&dirs, &[("first", "alpha", 403, "")], false);
    let stderr = print_combo(
        &dirs,
        &[("first", "alpha", 401, ""), ("second", "beta", 401, "")],
        false,
    );
    assert_eq!(stderr.matches("account first refused").count(), 1);
    assert!(!stderr.contains("account second refused"));
    let path = dirs.dir("config").join("combo-limits.json");
    for headers in ["", "Retry-After: 1.5\r\n", "Retry-After: 0\r\n"] {
        print_combo(&dirs, &[("first", "alpha", 429, headers), second], true);
        assert!(!path.exists());
    }
    let limited = ("first", "alpha", 429, "Retry-After: 300\r\n");
    print_combo(&dirs, &[limited, second], true);
    print_combo(&dirs, &[second], true);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("synthetic-prompt") && !saved.contains("dummy-provider"));
    let mut rows: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(rows.as_object().unwrap().len(), 1);
    for invalid in [
        serde_json::json!(1),
        serde_json::json!("invalid"),
        serde_json::json!(u64::MAX),
    ] {
        *rows.as_object_mut().unwrap().values_mut().next().unwrap() = invalid;
        std::fs::write(&path, rows.to_string()).unwrap();
        print_combo(&dirs, &[first], true);
    }
    std::fs::write(&path, "{").unwrap();
    print_combo(&dirs, &[first], true);
    print_combo(&dirs, &[limited, second], true);
    print_combo(&dirs, &[second], true);
    configure_combo(
        &dirs,
        &["auth", "login", "openai", "--account", "first", "--replace"],
        "dummy-provider-replacement\n",
    );
    print_combo(&dirs, &[("replacement", "alpha", 200, "")], true);
}

#[test]
fn combo_print_history_stops_after_refusal_or_saved_limit() {
    // Without `continueTurn` a headless run refuses a transfer at a Turn's first request. With
    // it (owner decision 2026-12-17) the Turn goes to the Combo's target, and stderr shows the
    // change-over's line.
    for (strategy, status, headers, carry) in [
        ("priority", 401, "", false),
        ("round-robin", 429, "Retry-After: 300\r\n", false),
        ("priority", 401, "", true),
        ("round-robin", 429, "Retry-After: 300\r\n", true),
    ] {
        let dirs = FreshDirs::new();
        for name in ["first", "second", "third"] {
            configure_combo(
                &dirs,
                &["auth", "login", "openai", "--account", name],
                &format!("dummy-provider-{name}\n"),
            );
        }
        let mut args = vec!["combo", "set", "team", strategy];
        if carry {
            args.push("--continue-turn");
        }
        args.extend([
            "openai:first:alpha",
            "openai:second:beta",
            "openai:third:gamma",
        ]);
        configure_combo(&dirs, &args, "");
        // Priority returns to first. Round robin advances past second when first is limited.
        let next = if strategy == "priority" {
            ("first", "alpha", 200, "")
        } else {
            ("third", "gamma", 200, "")
        };
        let mut replies = vec![
            ("first", "alpha", status, headers),
            ("second", "beta", 200, ""),
        ];
        if carry {
            replies.push(next);
        }
        let stderr = run_combo(&dirs, &replies, carry, true);
        let line = format!(
            "Continuing on OpenAI account {}: First in the Combo's order for this Turn.",
            next.0
        );
        if carry {
            assert_eq!(stderr.lines().filter(|l| *l == line).count(), 1, "{stderr}");
            assert!(!stderr.contains("Not sent to"), "{stderr}");
        } else {
            assert!(stderr.contains("Not sent to openai"), "{stderr}");
            assert!(!stderr.contains("Continuing on"), "{stderr}");
        }
        assert_eq!(
            dirs.dir("config").join("combo-limits.json").exists(),
            status == 429
        );
    }
}

/// A print run of combo::team whose first request is answered with a Read call, and each
/// request after it as `replies` say, in order. Returns stdout, stderr and the request bodies.
fn print_tool_round(
    dirs: &FreshDirs,
    replies: &[(&str, &str, u16, &str)],
    success: bool,
) -> (String, String, Vec<serde_json::Value>) {
    let replies: Vec<Round> = replies
        .iter()
        .enumerate()
        .map(|(i, &(account, model, status, headers))| {
            let body = if i == 0 && status == 200 { TOOL } else { "" };
            (account, model, status, headers, body)
        })
        .collect();
    let args = ["--output-format", "json", "synthetic-prompt"];
    print_rounds(dirs, &args, &replies, success)
}

/// One answer of the loopback server: the account whose key the request must carry, the Model
/// it must name, the status, more headers, and the body: [`TOOL`] for a Read call, empty for the
/// status's usual body.
type Round<'a> = (&'a str, &'a str, u16, &'a str, &'a str);

/// The body of a 200 that calls Read, in the format of the Provider asked.
const TOOL: &str = "tool";

/// A print run of combo::team with `args` against one loopback server for OpenAI and Anthropic
/// that answers each request as `replies` say, in order. Returns stdout, stderr and the request
/// bodies.
fn print_rounds(
    dirs: &FreshDirs,
    args: &[&str],
    replies: &[Round],
    success: bool,
) -> (String, String, Vec<serde_json::Value>) {
    use std::io::{BufRead, BufReader, Read};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let mut all = vec!["-p", "--model", "combo::team"];
    all.extend(args);
    let mut child = dirs
        .command(&all)
        .stdin(Stdio::null())
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("OPENAI_BASE_URL", format!("{base}/v1"))
        .env("ANTHROPIC_BASE_URL", &base)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    server.set_nonblocking(true).unwrap();
    let mut requests = Vec::new();
    while child.try_wait().unwrap().is_none() {
        let (mut socket, _) = match server.accept() {
            Ok(connection) => connection,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }
            Err(error) => panic!("{error}"),
        };
        socket.set_nonblocking(false).unwrap();
        assert!(requests.len() < replies.len(), "unexpected request");
        let (account, model, status, headers, body) = replies[requests.len()];
        let mut reader = BufReader::new(&socket);
        let mut length = 0;
        let mut matched = false;
        let mut anthropic = false;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            anthropic |= line.starts_with("POST /v1/messages");
            if let Some(len) = line.to_lowercase().strip_prefix("content-length: ") {
                length = len.trim().parse().unwrap();
            }
            matched |= line.contains(&format!("Bearer dummy-provider-{account}"))
                || line.trim_end() == format!("x-api-key: dummy-provider-{account}");
        }
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let request: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(
            matched,
            "expected {account} on request {}",
            requests.len() + 1
        );
        assert_eq!(request["model"], model);
        let body = match (status, body, anthropic) {
            (200, TOOL, false) => "data: {\"id\":\"mock\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_carried\",\"type\":\"function\",\"function\":{\"name\":\"Read\",\"arguments\":\"{\\\"file_path\\\":\\\"absent.txt\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n",
            (200, TOOL, true) => concat!(
                "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_carried\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"alpha\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}}\n\n",
                "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_carried\",\"name\":\"Read\",\"input\":{}}}\n\n",
                "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"file_path\\\":\\\"absent.txt\\\"}\"}}\n\n",
                "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
                "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":1}}\n\n",
                "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
            ),
            (200, "", false) => "data: {\"id\":\"mock\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
            (401, "", _) => r#"{"error":{"code":"token_revoked","message":"Sign-in revoked by owner."}}"#,
            (_, "", _) => r#"{"error":{"message":"No quota."}}"#,
            (_, body, _) => body,
        };
        let retry = if status == 401 {
            ""
        } else {
            "X-Should-Retry: false\r\n"
        };
        write!(socket, "HTTP/1.1 {status} Reply\r\nContent-Type: text/event-stream\r\n{retry}{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        requests.push(request);
    }
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.success(), success, "{stderr}");
    assert_eq!(requests.len(), replies.len(), "{stderr}");
    (String::from_utf8(output.stdout).unwrap(), stderr, requests)
}

#[test]
fn combo_print_continues_a_turn_after_a_tool_round_only_with_the_setting() {
    let tool = ("first", "alpha", 200, "");
    let limited = ("first", "alpha", 429, "Retry-After: 300\r\n");
    let refused = ("first", "alpha", 401, "");
    let second = ("second", "beta", 200, "");
    for (carry, replies) in [
        (false, vec![tool, limited]),
        (true, vec![tool, limited, second]),
        (true, vec![tool, refused, second]),
    ] {
        let dirs = FreshDirs::new();
        for name in ["first", "second"] {
            configure_combo(
                &dirs,
                &["auth", "login", "openai", "--account", name],
                &format!("dummy-provider-{name}\n"),
            );
        }
        let mut args = vec!["combo", "set", "team", "priority"];
        if carry {
            args.push("--continue-turn");
        }
        args.extend(["openai:first:alpha", "openai:second:beta"]);
        configure_combo(&dirs, &args, "");
        let (stdout, stderr, requests) = print_tool_round(&dirs, &replies, carry);
        let reason = if replies[1].2 == 429 {
            "No quota."
        } else {
            "Sign-in revoked by owner."
        };
        let notice = format!("Continuing on OpenAI account second: {reason}");
        assert_eq!(
            stderr.lines().filter(|line| *line == notice).count(),
            usize::from(carry),
            "{stderr}"
        );
        assert!(!stderr.contains("refused"), "{stderr}");
        let limits = dirs.dir("config").join("combo-limits.json");
        assert_eq!(limits.exists(), replies[1].2 == 429);
        // The tool follow-up carries the call and its result.
        let follow_up = requests[1]["messages"].to_string();
        assert!(follow_up.contains("call_carried") && follow_up.contains(r#""role":"tool""#));
        if !carry {
            continue;
        }
        assert_eq!(requests[2]["messages"], requests[1]["messages"]);
        let result: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert_eq!(result["type"], "result");
        assert_eq!(result["is_error"], false);
        assert_eq!(result["result"], "hello");
    }
}

/// combo::team with `continueTurn` over `targets`, each PROVIDER:LABEL:MODEL signed in with
/// the API key dummy-provider-LABEL.
fn carrying_team(dirs: &FreshDirs, targets: &[&str]) {
    for target in targets {
        let mut parts = target.split(':');
        let (provider, label) = (parts.next().unwrap(), parts.next().unwrap());
        configure_combo(
            dirs,
            &["auth", "login", provider, "--account", label],
            &format!("dummy-provider-{label}\n"),
        );
    }
    let mut args = vec!["combo", "set", "team", "priority", "--continue-turn"];
    args.extend(targets);
    configure_combo(dirs, &args, "");
}

fn anthropic_team(dirs: &FreshDirs, model: &str) {
    carrying_team(
        dirs,
        &[
            &format!("anthropic:first:{model}"),
            &format!("anthropic:second:{model}"),
        ],
    );
}

fn team_command(dirs: &FreshDirs, mock: &MockProvider) -> std::process::Command {
    let mut command = dirs.command(&["-p", "--model", "combo::team"]);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("OPENAI_BASE_URL", mock.openai_base_url());
    command
}

fn check_effort(request: &common::json::Json, account: &str, level: &str) {
    assert!(request["headers"].array().iter().any(|h| {
        h[0].str().eq_ignore_ascii_case("x-api-key")
            && h[1].str() == format!("dummy-provider-{account}")
    }));
    let body: serde_json::Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
    assert_eq!(body["output_config"]["effort"], level, "{account}");
}

#[test]
fn combo_print_effort_reaches_the_first_account() {
    let dirs = FreshDirs::new();
    // Medium is also Opus 5.5's built-in default. Make a dropped override visible.
    std::fs::write(
        dirs.dir("config").join("settings.json"),
        r#"{"modelSettings":{"anthropic::claude-opus-5-5":{"defaultEffort":"low"}}}"#,
    )
    .unwrap();
    anthropic_team(&dirs, "claude-opus-5-5");
    let mock = MockProvider::start(dirs.harness(), "accepted");
    let output = team_command(&dirs, &mock)
        .args([
            "hello",
            "--output-format",
            "stream-json",
            "--verbose",
            "--effort",
            "medium",
        ])
        .output()
        .unwrap();
    let requests = mock.finish();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{output:?}, {} requests",
        requests.len()
    );
    assert_eq!(requests.len(), 1);
    check_effort(&requests[0], "first", "medium");
}

const LIMIT: &str = "status:429;retry-after=300;x-should-retry=false";

#[test]
fn combo_print_effort_survives_a_limit_and_a_later_turn() {
    let dirs = FreshDirs::new();
    anthropic_team(&dirs, "claude-opus-5-5");
    let mock = MockProvider::start_with(dirs.harness(), &["--respond", LIMIT]);
    let mut child = team_command(&dirs, &mock)
        .args([
            "--effort",
            "xhigh",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for prompt in ["hello", "again"] {
        writeln!(
            input,
            "{}",
            serde_json::json!({"type":"user","message":{"role":"user","content":prompt}})
        )
        .unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
    check_effort(&requests[0], "first", "xhigh");
    check_effort(&requests[1], "second", "xhigh");
    check_effort(&requests[2], "second", "xhigh");
}

#[test]
fn combo_print_effort_moves_with_the_tool_follow_up() {
    let dirs = FreshDirs::new();
    anthropic_team(&dirs, "claude-opus-5-5");
    let script = dirs.harness().join("read.jsonl");
    std::fs::write(
        &script,
        common::mock::tool_use_script(
            "msg_read",
            "toolu_read",
            "Read",
            r#"{"file_path":"absent.txt"}"#,
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            script.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            LIMIT,
        ],
    );
    let output = team_command(&dirs, &mock)
        .args(["hello", "--effort", "high"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
    check_effort(&requests[0], "first", "high");
    check_effort(&requests[1], "first", "high");
    check_effort(&requests[2], "second", "high");
    assert!(requests[2]["bodyUtf8"].str().contains("tool_result"));
}

fn print_anthropic_effort(model: &str, level: &str) -> (String, common::json::Json) {
    let dirs = FreshDirs::new();
    anthropic_team(&dirs, model);
    let mock = MockProvider::start(dirs.harness(), "accepted");
    let output = team_command(&dirs, &mock)
        .args(["hello", "--effort", level])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let mut requests = mock.finish();
    assert_eq!(requests.len(), 1);
    (
        String::from_utf8(output.stderr).unwrap(),
        requests.pop().unwrap(),
    )
}

#[test]
fn combo_print_effort_warns_and_uses_the_default_for_an_unknown_level() {
    let (stderr, request) = print_anthropic_effort("claude-opus-5-5", "nope");
    let fixture = common::fixture("print/effort-levels.json");
    let unknown = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["argvSuffix"].strings().iter().any(|arg| arg == "nope"))
        .unwrap();
    assert!(stderr.contains(unknown["stderrUtf8"].str()), "{stderr}");
    check_effort(&request, "first", "medium");
}

#[test]
fn combo_print_effort_applies_the_models_cap() {
    let (stderr, request) = print_anthropic_effort("claude-sonnet-4-6", "xhigh");
    assert!(!stderr.contains("effort"), "{stderr}");
    check_effort(&request, "first", "high");
}

#[test]
fn combo_print_effort_preserves_consent_on_resume_and_continue() {
    let dirs = FreshDirs::new();
    anthropic_team(&dirs, "claude-opus-5-5");
    let mock = MockProvider::start(dirs.harness(), "accepted");
    let first = team_command(&dirs, &mock)
        .args(["hello", "--output-format", "json"])
        .output()
        .unwrap();
    assert!(first.status.success(), "{first:?}");
    let result: serde_json::Value = serde_json::from_slice(&first.stdout).unwrap();
    let id = result["session_id"].as_str().unwrap();
    for reopen in [vec!["--resume", id], vec!["--continue"]] {
        let output = team_command(&dirs, &mock)
            .args(["again", "--effort", "high"])
            .args(reopen)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("requires confirmation. Start a new Session. Nothing was sent."),
            "{stderr}"
        );
    }
    assert_eq!(mock.finish().len(), 1);
}

#[test]
fn combo_print_effort_keeps_the_free_lane_refused() {
    let dirs = FreshDirs::new();
    configure_combo(
        &dirs,
        &[
            "combo",
            "set",
            "team",
            "priority",
            "opencode-free:public:example",
        ],
        "",
    );
    for model in ["opencode-free::example", "combo::team"] {
        let output = dirs
            .command(&["-p", "hello", "--model", model, "--effort", "medium"])
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            output.stderr,
            b"Cannot apply --fallback-model or --effort to this route.\n"
        );
    }
}

#[test]
fn combo_print_effort_omits_the_level_for_haiku() {
    let (stderr, request) = print_anthropic_effort("claude-haiku-4-5", "xhigh");
    assert!(!stderr.contains("effort"), "{stderr}");
    let body: serde_json::Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
    assert!(body.get("output_config").is_none());
}

#[test]
fn combo_print_effort_refuses_an_unavailable_level() {
    let dirs = FreshDirs::new();
    std::fs::write(
        dirs.dir("config").join("settings.json"),
        r#"{"modelSettings":{"openai::alpha":{"effortLevels":["low","medium"]}}}"#,
    )
    .unwrap();
    carrying_team(&dirs, &["openai:first:alpha", "openai:second:alpha"]);
    let mock = MockProvider::start(dirs.harness(), "unexpected");
    let output = team_command(&dirs, &mock)
        .args(["hello", "--effort", "high"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("Unsupported effort for alpha. Choose low, medium."),
        "{stderr}"
    );
    assert!(mock.finish().is_empty());
}

#[test]
fn combo_print_effort_keeps_fallback_refused() {
    let dirs = FreshDirs::new();
    anthropic_team(&dirs, "claude-opus-5-5");
    let mock = MockProvider::start(dirs.harness(), "unexpected");
    let output = team_command(&dirs, &mock)
        .args(["hello", "--fallback-model", "backup"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        output.stderr,
        b"Cannot apply --fallback-model to this route.\n"
    );
    assert!(mock.finish().is_empty());
}

#[test]
fn combo_print_effort_requires_one_provider_and_model() {
    for second in ["openai:second:beta", "anthropic:second:alpha"] {
        let dirs = FreshDirs::new();
        carrying_team(&dirs, &["openai:first:alpha", second]);
        let mock = MockProvider::start(dirs.harness(), "unexpected");
        for option in [["--effort", "high"], ["--fallback-model", "backup"]] {
            let output = team_command(&dirs, &mock)
                .arg("hello")
                .args(option)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1));
            assert_eq!(
                output.stderr,
                b"Cannot apply --fallback-model or --effort to this route.\n"
            );
        }
        assert!(mock.finish().is_empty());
    }
}

#[test]
fn combo_print_notices_mask_the_keys_of_api_key_targets() {
    // The Anthropic adapter leaves an API key in an error's message; the body also echoes the
    // other target's key.
    let echo = format!(
        "Rejected dummy-provider-first\nfor dummy-provider-second. {}",
        "x".repeat(600)
    );
    let shown: String = "Rejected <token> for <token>. "
        .chars()
        .chain(std::iter::repeat('x'))
        .take(512)
        .collect();
    let error = |kind: &str| {
        serde_json::json!({"type":"error","error":{"type":kind,"message":echo}}).to_string()
    };
    let (refused, limited) = (error("authentication_error"), error("rate_limit_error"));
    for continuing in [false, true] {
        let dirs = FreshDirs::new();
        carrying_team(&dirs, &["anthropic:first:alpha", "openai:second:beta"]);
        let second = ("second", "beta", 200, "", "");
        let replies: Vec<Round> = if continuing {
            vec![
                ("first", "alpha", 200, "", TOOL),
                (
                    "first",
                    "alpha",
                    429,
                    "Retry-After: 300\r\n",
                    limited.as_str(),
                ),
                second,
            ]
        } else {
            vec![("first", "alpha", 401, "", refused.as_str()), second]
        };
        let args = ["--output-format", "json", "synthetic-prompt"];
        let (stdout, stderr, _) = print_rounds(&dirs, &args, &replies, true);
        let line = if continuing {
            format!("Continuing on OpenAI account second: {shown}")
        } else {
            format!("Anthropic account first refused: {shown}")
        };
        assert_eq!(stderr.lines().filter(|l| *l == line).count(), 1, "{stderr}");
        assert!(!stderr.contains("dummy-provider"), "{stderr}");
        assert!(!stdout.contains("dummy-provider"), "{stdout}");
    }
}

#[test]
fn combo_print_stream_json_keeps_the_change_over_notice_on_stderr() {
    let dirs = FreshDirs::new();
    carrying_team(&dirs, &["openai:first:alpha", "openai:second:beta"]);
    let replies = [
        ("first", "alpha", 200, "", TOOL),
        ("first", "alpha", 429, "Retry-After: 300\r\n", ""),
        ("second", "beta", 200, "", ""),
    ];
    let args = [
        "--output-format",
        "stream-json",
        "--verbose",
        "synthetic-prompt",
    ];
    let (stdout, stderr, requests) = print_rounds(&dirs, &args, &replies, true);
    let notice = "Continuing on OpenAI account second: No quota.";
    assert_eq!(
        stderr.lines().filter(|l| *l == notice).count(),
        1,
        "{stderr}"
    );
    // No record holds the notice: the records are the tool round and the new target's answer.
    assert!(!stdout.contains("Continuing on"), "{stdout}");
    let records: Vec<serde_json::Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let assistants: Vec<_> = records
        .iter()
        .filter(|record| record["type"] == "assistant")
        .collect();
    let first = &assistants[0]["message"];
    assert_eq!(first["content"][0]["type"], "tool_use", "{stdout}");
    assert_eq!(first["model"], "alpha", "{stdout}");
    let last = &assistants[assistants.len() - 1]["message"];
    assert_eq!(last["content"][0]["text"], "hello", "{stdout}");
    assert_eq!(last["model"], "beta", "{stdout}");
    let result = &records[records.len() - 1];
    assert_eq!(result["type"], "result");
    assert_eq!(result["is_error"], false);
    assert_eq!(result["result"], "hello");
    assert_eq!(requests[2]["messages"], requests[1]["messages"]);
}

#[test]
fn combo_model_window_only_skips_the_exhausted_model_on_relaunch() {
    let dirs = FreshDirs::new();
    configure_combo(
        &dirs,
        &["auth", "login", "openai", "--account", "work"],
        "dummy-provider-work\n",
    );
    configure_combo(
        &dirs,
        &[
            "combo",
            "set",
            "team",
            "priority",
            "openai:work:alpha",
            "openai:work:beta",
        ],
        "",
    );
    let headers = "X-RateLimit-Limit-Requests: 10\r\nX-RateLimit-Remaining-Requests: 0\r\nX-RateLimit-Reset-Requests: 5m\r\n";
    let beta = ("work", "beta", 200, "");
    print_combo(&dirs, &[("work", "alpha", 429, headers), beta], true);
    print_combo(&dirs, &[beta], true);
}

#[test]
fn quota_is_scoped_to_saved_account_revision_and_model_and_drives_combo() {
    use std::io::{BufRead, BufReader, Read};
    let dirs = FreshDirs::new();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", server.local_addr().unwrap());
    let run = |args: &[&str], input: &str| {
        let mut child = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("OPENAI_BASE_URL", &url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!text.contains("dummy-provider-"));
        assert!(out.status.success(), "{args:?}: {text}");
        text
    };
    let worker = std::thread::spawn(move || {
        for (name, left) in [("first", 0), ("second", 8)] {
            let (mut sock, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&sock);
            let mut length = 0;
            let mut matched = false;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(len) = line.to_lowercase().strip_prefix("content-length: ") {
                    length = len.trim().parse().unwrap();
                }
                matched |= line.contains(&format!("Bearer dummy-provider-{name}"));
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            let body = "data: {\"id\":\"mock\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
            write!(sock, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nX-Codex-Primary-Used-Percent: 100\r\nX-Codex-Primary-Window-Minutes: 300\r\nX-RateLimit-Limit-Requests: 10\r\nX-RateLimit-Remaining-Requests: {left}\r\nX-RateLimit-Reset-Requests: 1m30s\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            assert!(matched, "Expected request for {name}");
        }
    });
    for name in ["first", "second"] {
        run(
            &["auth", "login", "openai", "--account", name],
            &format!("dummy-provider-{name}\n"),
        );
    }
    run(
        &["-p", "hi", "--model", "openai::alpha", "--account", "first"],
        "",
    );
    // Subscription headers on an API-key reply cannot create a plan reading.
    assert!(!std::fs::read_dir(dirs.dir("config"))
        .unwrap()
        .any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("plan-")));
    let quota = ["usage", "openai", "--account", "first"];
    // A positive observation ages out, but confirmed exhaustion lasts until reset.
    let path = dirs.dir("config").join("rate-limits.json");
    let mut data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    for row in data.as_object_mut().unwrap().values_mut() {
        row["at"] = serde_json::json!(row["at"].as_u64().unwrap() - 600);
    }
    std::fs::write(path, data.to_string()).unwrap();
    let status = run(&quota, "");
    assert!(
        status.contains("alpha") && status.contains("0/10 requests") && status.contains("reset"),
        "{status}"
    );
    run(
        &[
            "combo",
            "set",
            "smart",
            "quota-weighted",
            "openai:first:alpha",
            "openai:second:alpha",
        ],
        "",
    );
    run(&["-p", "hi", "--model", "combo::smart"], "");
    worker.join().unwrap();
    assert!(run(&["usage", "openai", "--account", "second"], "").contains("8/10 requests"));
    run(
        &["auth", "login", "openai", "--account", "first", "--replace"],
        "dummy-provider-new\n",
    );
    assert!(!run(&quota, "").contains("0/10 requests"));
}

#[test]
fn print_effort_normalizes_aliases_and_warns_before_using_the_model_default() {
    for (value, expected, warning) in [
        (" MeD ", "medium", false),
        ("nope", "low", true),
        ("xhigh", "high", false),
    ] {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "accepted");
        let settings = r#"{"modelSettings":{"openai::alpha":{"effortLevels":["low","medium","high"],"defaultEffort":"low","effortCaps":{"xhigh":"high"}}}}"#;
        let path = dirs.dir("config").join("settings.json");
        std::fs::write(&path, settings).unwrap();
        let output = dirs
            .command(&["-p", "hi", "--model", "openai::alpha", "--effort", value])
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .env("OPENAI_API_KEY", "mock-openai")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr)
                .contains("Warning: Unknown --effort value 'nope'"),
            warning
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 1);
        let body: serde_json::Value = serde_json::from_str(requests[0]["bodyUtf8"].str()).unwrap();
        assert_eq!(body["reasoning_effort"], expected);
        assert_eq!(std::fs::read_to_string(path).unwrap(), settings);
    }
}

#[test]
fn bare_logout_cannot_disconnect_an_unrelated_account_for_a_public_or_combo_model() {
    for model in ["opencode-free::public", "combo::daily"] {
        let dirs = FreshDirs::new();
        let command = |args: &[&str]| {
            let mut command = dirs.command(args);
            command
                .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                .env("ANTHROPIC_MODEL", model);
            command
        };
        let mut child = command(&["auth", "login", "openai", "--account", "keep"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"dummy-provider-key\n")
            .unwrap();
        assert!(child.wait().unwrap().success());
        assert!(!command(&["auth", "logout"])
            .output()
            .unwrap()
            .status
            .success());
        let out = command(&["auth", "accounts", "openai"]).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("keep"));
    }
}

#[test]
fn subscription_login_opens_first_party_oauth_and_respects_denial() {
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpStream;
    use std::time::Duration;
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    let mock = MockProvider::start(dirs.harness(), "unused");
    for (provider, method, prefix, client, suffix) in [
        (
            "anthropic",
            "oauth",
            "https://claude.com/cai/oauth/authorize?",
            "9d1c250a-e61b-44d9-88ed-5944d1962f5e",
            "/callback",
        ),
        (
            "openai",
            "codex",
            "https://auth.openai.com/oauth/authorize?",
            "app_EMoamEEZ73f0CkXaXp7hrann",
            "/auth/callback",
        ),
        (
            "antigravity",
            "oauth",
            "https://accounts.google.com/o/oauth2/v2/auth?",
            "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com",
            "/",
        ),
    ] {
        // Claude's --no-browser sign-in pastes the code instead (see below);
        // its loopback callback is reached with the browser printed instead.
        let mut args = vec![
            "auth",
            "login",
            provider,
            "--account",
            "test",
            "--method",
            method,
        ];
        if provider != "anthropic" {
            args.push("--no-browser");
        }
        let mut child = dirs
            .command(&args)
            .env("RYUZI_NO_BROWSER", "1")
            .env("RYUZI_CONFIG_DIR", profile)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let query = line
            .trim()
            .strip_prefix(prefix)
            .unwrap_or_else(|| panic!("expected a {provider} sign-in URL, got: {line}"));
        let fields: std::collections::HashMap<_, _> =
            form_urlencoded::parse(query.as_bytes()).collect();
        assert_eq!(fields["client_id"], client);
        assert_eq!(fields["code_challenge_method"], "S256");
        assert!(!fields.contains_key("code_verifier"));
        if provider == "antigravity" {
            assert_eq!(fields["prompt"], "consent");
            assert_eq!(fields["access_type"], "offline");
            assert!(fields["scope"].contains("cloud-platform"));
        } else if provider == "anthropic" {
            assert_eq!(fields["prompt"], "login");
            assert_eq!(fields["code"], "true");
            assert!(fields["scope"].contains("user:inference"));
        } else {
            assert_eq!(fields["prompt"], "login");
            assert_eq!(fields["originator"], "codex_cli_rs");
            assert_eq!(fields["codex_cli_simplified_flow"], "true");
        }
        let addr = fields["redirect_uri"]
            .strip_prefix("http://")
            .unwrap()
            .strip_suffix(suffix)
            .unwrap();
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "GET {suffix}?state={}&error=access_denied HTTP/1.1\r\nHost: {addr}\r\n\r\n",
            fields["state"]
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
        let out = child.wait_with_output().unwrap();
        assert!(!out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("cancelled or refused"));
        assert!(!profile.join("credentials.json").exists());
    }
    let out = dirs
        .command(&[
            "usage",
            "reset-credit",
            "openai",
            "--account",
            "missing",
            "--confirm",
            "invalid",
        ])
        .env("RYUZI_CONFIG_DIR", profile)
        .env("OPENAI_BASE_URL", mock.openai_base_url())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(mock.finish().is_empty());
}

#[test]
fn claude_no_browser_sign_in_uses_the_code_page_and_reads_code_and_state() {
    use std::io::{BufRead, BufReader, Read};
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    let mut child = dirs
        .command(&[
            "auth",
            "login",
            "anthropic",
            "--account",
            "test",
            "--method",
            "oauth",
            "--no-browser",
        ])
        .env("RYUZI_CONFIG_DIR", profile)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    stdout.read_line(&mut line).unwrap();
    let query = line
        .trim()
        .strip_prefix("https://claude.com/cai/oauth/authorize?")
        .unwrap_or_else(|| panic!("expected a Claude sign-in URL, got: {line}"));
    let fields: std::collections::HashMap<_, _> =
        form_urlencoded::parse(query.as_bytes()).collect();
    assert_eq!(
        fields["redirect_uri"],
        "https://platform.claude.com/oauth/code/callback"
    );
    // A pasted code whose state is not this flow's ends the sign-in before
    // any token request, and nothing pasted is written back.
    const PASTED: &str = "pasted-code#not-this-state";
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{PASTED}\n").as_bytes())
        .unwrap();
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("code#state"), "{stderr}");
    for written in [line.as_str(), rest.as_str(), &*stderr] {
        assert!(!written.contains("pasted-code"), "{written}");
        assert!(!written.contains("not-this-state"), "{written}");
    }
    assert!(!profile.join("credentials.json").exists());
}

/// Seeds saved plan accounts of one Provider, each a label, an ID and a
/// grant, into an isolated profile, protecting every grant with DPAPI under
/// the store's own entropy binding. The first account is the default.
fn seed_plan_accounts(
    profile: &std::path::Path,
    provider: &str,
    accounts: &[(&str, &str, serde_json::Value)],
) {
    use std::ptr;
    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut std::ffi::c_void,
            prompt: *const std::ffi::c_void,
            flags: u32,
            data_out: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    let rows: Vec<_> = accounts
        .iter()
        .enumerate()
        .map(|(at, (label, id, grant))| {
            let bytes = serde_json::to_vec(grant).unwrap();
            let binding = format!("ryuzi credential: {provider}:{id}:plan");
            let input = Blob {
                size: bytes.len() as u32,
                data: bytes.as_ptr().cast_mut(),
            };
            let entropy = Blob {
                size: binding.len() as u32,
                data: binding.as_ptr().cast_mut(),
            };
            let mut output = Blob {
                size: 0,
                data: ptr::null_mut(),
            };
            let done = unsafe {
                CryptProtectData(
                    &input,
                    ptr::null(),
                    &entropy,
                    ptr::null_mut(),
                    ptr::null(),
                    0x1,
                    &mut output,
                )
            };
            assert_ne!(done, 0, "CryptProtectData failed");
            let blob =
                unsafe { std::slice::from_raw_parts(output.data, output.size as usize) }.to_vec();
            unsafe { LocalFree(output.data.cast()) };
            let hex: String = blob.iter().map(|byte| format!("{byte:02x}")).collect();
            serde_json::json!({
                "id": id,
                "label": label,
                "method": "plan",
                "dpapi": hex,
                "revision": format!("rev-seeded-{}", at + 1),
            })
        })
        .collect();
    std::fs::create_dir_all(profile).unwrap();
    let mut file = serde_json::Map::new();
    file.insert(
        provider.to_owned(),
        serde_json::json!({"default": accounts[0].1, "accounts": rows}),
    );
    std::fs::write(
        profile.join("credentials.json"),
        serde_json::to_string(&file).unwrap(),
    )
    .unwrap();
}

fn mock_claude(profile: &std::path::Path, mock: &MockProvider) {
    use ryuzi_engine::adapters::output::anthropic::Anthropic;
    seed_plan_accounts(
        profile,
        "anthropic",
        &[(
            "work",
            "11111111-2222-4333-8444-555555555555",
            Anthropic::mock_grant(mock.port()),
        )],
    );
}

fn cache_print(dirs: &FreshDirs) -> std::process::Command {
    let mut command = dirs.command(&[
        "-p",
        "hello",
        "--model",
        "anthropic::claude-opus-5-5",
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    command.env("RYUZI_CONFIG_DIR", dirs.dir("config"));
    command
}

fn check_cache(request: &common::json::Json, system_hour: bool, message_hour: bool) {
    let beta = request["headers"]
        .array()
        .iter()
        .find(|h| h[0].str().eq_ignore_ascii_case("anthropic-beta"))
        .map(|h| h[1].str())
        .unwrap_or_default();
    let body: serde_json::Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
    let mut marks = Vec::new();
    for list in [&body["system"], &body["tools"]].into_iter().chain(
        body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| &m["content"]),
    ) {
        marks.extend(
            list.as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| b.get("cache_control").cloned()),
        );
    }
    let mark = |hour| {
        if hour {
            serde_json::json!({"type":"ephemeral","ttl":"1h"})
        } else {
            serde_json::json!({"type":"ephemeral"})
        }
    };
    assert_eq!(
        marks,
        [mark(system_hour), mark(system_hour), mark(message_hour)],
        "{beta}"
    );
    assert_eq!(beta.contains("extended-cache-ttl"), system_hour, "{beta}");
    if system_hour {
        assert!(
            beta.ends_with(
                "effort-2025-11-24,extended-cache-ttl-2025-04-11,cache-diagnosis-2026-04-07"
            ),
            "{beta}"
        );
    }
}

#[test]
fn print_subscription_cache_ttl() {
    check_print_subscription_cache(false);
}

#[test]
fn print_subscription_cache_ttl_ignores_base_url() {
    check_print_subscription_cache(true);
}

fn check_print_subscription_cache(custom_base: bool) {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "hello");
    mock_claude(dirs.dir("config"), &mock);
    let mut command = cache_print(&dirs);
    if custom_base {
        command.env("ANTHROPIC_BASE_URL", "http://127.0.0.1:1");
    }
    let output = command.output().unwrap();
    let requests = mock.finish();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    check_cache(&requests[0], true, true);
}

#[test]
fn combo_subscription_cache_ttl_after_a_limit() {
    use ryuzi_engine::adapters::output::anthropic::Anthropic;
    let dirs = FreshDirs::new();
    let first = MockProvider::start_with(
        dirs.harness(),
        &[
            "--respond",
            "status:429;anthropic-ratelimit-unified-overage-status=rejected",
        ],
    );
    let second = MockProvider::start(dirs.dir("temp"), "reply");
    seed_plan_accounts(
        dirs.dir("config"),
        "anthropic",
        &[
            (
                "first",
                "11111111-2222-4333-8444-555555555555",
                Anthropic::mock_grant(first.port()),
            ),
            (
                "second",
                "22222222-2222-4333-8444-555555555555",
                Anthropic::mock_grant(second.port()),
            ),
        ],
    );
    configure_combo(
        &dirs,
        &[
            "combo",
            "set",
            "team",
            "priority",
            "anthropic:first:claude-opus-5-5",
            "anthropic:second:claude-opus-5-5",
        ],
        "",
    );
    let output = dirs
        .command(&["-p", "hello", "--model", "combo::team"])
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (first, second) = (first.finish(), second.finish());
    assert_eq!((first.len(), second.len()), (1, 1));
    check_cache(&first[0], true, true);
    check_cache(&second[0], true, true);
}

#[test]
fn continued_session_cache_ttl() {
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "first-reply");
    mock_claude(dirs.dir("config"), &mock);
    assert!(cache_print(&dirs).output().unwrap().status.success());
    assert!(cache_print(&dirs)
        .arg("--continue")
        .output()
        .unwrap()
        .status
        .success());
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    assert!(requests[1]["bodyUtf8"].str().contains("first-reply"));
    check_cache(&requests[1], true, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_subscription_cache_ttl() {
    use common::shell::{keys, sleep, text, wait_exit, wait_for, Probe, PRODUCT, VERSION};
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "CACHE_REPLY");
    mock_claude(&probe.dir("profile"), &mock);
    let capture = probe.launch_unsetting(
        &["--model", "anthropic::claude-opus-5-5"],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("idle", 400),
            text("prompt", "hello"),
            keys("submit", &["Enter"]),
            wait_for("answered", "CACHE_REPLY"),
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
        (&[], &["ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL"]),
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    check_cache(requests.last().unwrap(), true, true);
}

#[test]
fn subscription_cache_ttl_overrides() {
    for (settings, env, system, message) in [
        (
            r#"{"promptCacheTtl":"1h"}"#,
            &[
                ("FORCE_PROMPT_CACHING_5M", "1"),
                ("RYUZI_PROMPT_CACHE_TTL", "1h"),
            ][..],
            false,
            false,
        ),
        (
            r#"{"promptCacheTtl":"5m"}"#,
            &[("ENABLE_PROMPT_CACHING_1H", "1")],
            false,
            false,
        ),
        (
            r#"{"promptCacheTtl":"1h"}"#,
            &[("RYUZI_MESSAGES_PROMPT_CACHE_TTL", "5m")],
            true,
            false,
        ),
        (
            r#"{"promptCacheTtl":"1h"}"#,
            &[("RYUZI_PROMPT_CACHE_TTL", "5m")],
            false,
            false,
        ),
    ] {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "reply");
        std::fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
        mock_claude(dirs.dir("config"), &mock);
        let output = cache_print(&dirs)
            .envs(env.iter().copied())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        check_cache(&mock.finish()[0], system, message);
    }
}

fn api_key_cache_body(dirs: &FreshDirs, env: &[(&str, &str)]) -> String {
    let mock = MockProvider::start(dirs.harness(), "reply");
    let output = cache_print(dirs)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_API_KEY", "dummy-key")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    mock.finish()[0]["bodyUtf8"].str().to_owned()
}

#[test]
fn api_key_cache_ttl_defaults_to_five_minutes() {
    let dirs = FreshDirs::new();
    let body = api_key_cache_body(&dirs, &[]);
    assert_eq!(
        body.matches(r#""cache_control":{"type":"ephemeral"}"#)
            .count(),
        3
    );
    let forced = api_key_cache_body(&dirs, &[("FORCE_PROMPT_CACHING_5M", "1")]);
    assert!(body == forced);
}

#[test]
fn api_key_cache_ttl_enable_hour() {
    let dirs = FreshDirs::new();
    let body = api_key_cache_body(&dirs, &[("ENABLE_PROMPT_CACHING_1H", "1")]);
    assert_eq!(
        body.matches(r#""cache_control":{"type":"ephemeral","ttl":"1h"}"#)
            .count(),
        3
    );
}

#[test]
fn api_key_cache_ttl_setting() {
    let dirs = FreshDirs::new();
    std::fs::write(
        dirs.dir("config").join("settings.json"),
        r#"{"promptCacheTtl":"1h"}"#,
    )
    .unwrap();
    let body = api_key_cache_body(&dirs, &[]);
    assert_eq!(
        body.matches(r#""cache_control":{"type":"ephemeral","ttl":"1h"}"#)
            .count(),
        3
    );
}

fn check_agent_cache(settings: &str, env: &[(&str, &str)], child: bool) {
    let dirs = FreshDirs::new();
    let script = dirs.harness().join("agent.sse");
    std::fs::write(
        &script,
        common::mock::tool_use_script(
            "msg_agent",
            "toolu_1",
            "Agent",
            r#"{"description":"Say hello","prompt":"Say hello.","run_in_background":false}"#,
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            script.to_str().unwrap(),
            "--reply",
            "hello",
        ],
    );
    mock_claude(dirs.dir("config"), &mock);
    std::fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
    let output = cache_print(&dirs)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let requests = mock.finish();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(requests.len(), 3);
    check_cache(&requests[1], child, child);
    check_cache(&requests[2], true, true);
}

#[test]
fn subagent_cache_ttl() {
    check_agent_cache("{}", &[], false);
}

#[test]
fn subagent_cache_ttl_setting() {
    check_agent_cache(r#"{"subagentPromptCacheTtl":"1h"}"#, &[], true);
    check_agent_cache(
        r#"{"subagentPromptCacheTtl":"5m"}"#,
        &[("ENABLE_PROMPT_CACHING_1H", "1")],
        false,
    );
}

#[test]
fn subagent_cache_ttl_env_overrides_short_setting() {
    check_agent_cache(
        r#"{"subagentPromptCacheTtl":"5m"}"#,
        &[("RYUZI_SUBAGENT_PROMPT_CACHE_TTL", "1h")],
        true,
    );
}

#[test]
fn subagent_cache_ttl_env() {
    check_agent_cache("{}", &[("ENABLE_PROMPT_CACHING_1H", "1")], true);
    check_agent_cache(
        r#"{"subagentPromptCacheTtl":"1h"}"#,
        &[
            ("RYUZI_PROMPT_CACHE_TTL", "1h"),
            ("RYUZI_SUBAGENT_PROMPT_CACHE_TTL", "5m"),
        ],
        false,
    );
}

#[test]
fn antigravity_setup_reuses_saved_accounts_and_combo_accepts_it() {
    use std::io::BufRead;
    use std::time::{Duration, Instant};
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    let grant = serde_json::json!({
        "client_id": "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com",
        "plan_provider": "antigravity",
        "scope": "https://www.googleapis.com/auth/cloud-platform",
        "expires_at": u64::MAX,
        "access_token": "synthetic-access-token",
        "refresh_token": "synthetic-refresh-token",
        "project_id": "seeded-project",
        "email": "seeded@example.com",
    });
    seed_plan_accounts(
        profile,
        "antigravity",
        &[("existing", "11111111-2222-4333-8444-555555555555", grant)],
    );
    let run = |args: &[&str], input: &str, success: bool| {
        let mut child = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.success(), success, "{args:?}: {log}");
        log
    };
    // Repeat setup lists the saved account and selects it without signing in.
    let out = run(&["auth", "setup"], "antigravity\nexisting\n", true);
    assert!(out.contains("* existing"), "{out}");
    assert!(
        !out.contains("outside the official Antigravity runtime"),
        "{out}"
    );
    // Adding with a label that already exists fails before any sign-in.
    let out = run(&["auth", "setup"], "antigravity\n+\nexisting\n", false);
    assert!(out.contains("Account already exists"), "{out}");
    assert!(
        !out.contains("outside the official Antigravity runtime"),
        "{out}"
    );
    // Adding with a fresh label reaches the sign-in (its warning is printed
    // before the browser launch); stop the waiting login there.
    {
        let mut child = dirs
            .command(&["auth", "setup"])
            .env("RYUZI_CONFIG_DIR", profile)
            .env("RYUZI_NO_BROWSER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"antigravity\n+\nsecond\n")
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let reader = std::io::BufReader::new(stderr);
            for line in reader.lines() {
                let _ = tx.send(line.unwrap_or_default());
            }
        });
        let mut saw_warning = false;
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until && !saw_warning {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => {
                    saw_warning = line.contains("outside the official Antigravity runtime");
                }
                Err(_) => {
                    if child.try_wait().unwrap().is_some() {
                        break;
                    }
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        assert!(saw_warning, "setup add-account did not reach sign-in");
    }
    // Antigravity is an accepted Combo target under the routing strategies.
    run(
        &[
            "combo",
            "set",
            "agpriority",
            "priority",
            "antigravity:existing:gemini-3.1-flash-lite",
        ],
        "",
        true,
    );
    run(
        &[
            "combo",
            "set",
            "agweighted",
            "weighted",
            "antigravity:existing:gemini-3.1-flash-lite@2",
        ],
        "",
        true,
    );
    let out = run(&["combo", "list"], "", true);
    assert!(
        out.contains("antigravity:existing:gemini-3.1-flash-lite"),
        "{out}"
    );
}

/// Logging a ChatGPT subscription account out asks the sign-in service to
/// revoke its grant before the account leaves this computer. The service is
/// reached here through a loopback proxy that refuses every tunnel, so each
/// revoke fails: a warning, and the account is removed all the same. Only the
/// account being removed is asked about; an API-key account asks nothing and
/// stays usable.
#[test]
fn chatgpt_logout_asks_the_sign_in_service_for_the_removed_account_only() {
    use std::io::{BufRead, BufReader};
    use std::sync::{Arc, Mutex};
    const WARNING: &str = "Could not reach the subscription sign-in service. The account is removed from this computer.\n";
    const TUNNEL: &str = "CONNECT auth.openai.com:443 HTTP/1.1";
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    let grant = |name: &str| {
        serde_json::json!({
            "plan_provider": "openai",
            "client_id": "app_EMoamEEZ73f0CkXaXp7hrann",
            "scope": "openid profile email offline_access",
            "expires_at": u64::MAX,
            "access_token": format!("made-up-access-{name}"),
            "refresh_token": format!("made-up-refresh-{name}"),
        })
    };
    seed_plan_accounts(
        profile,
        "openai",
        &[
            (
                "work",
                "11111111-2222-4333-8444-555555555555",
                grant("work"),
            ),
            (
                "home",
                "66666666-7777-4888-8999-000000000000",
                grant("home"),
            ),
        ],
    );
    // The proxy keeps the first line of each connection and refuses it.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let proxy = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut reader = BufReader::new(socket.unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            seen.lock().unwrap().push(first.trim_end().to_owned());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                line.clear();
            }
            let _ = reader.get_mut().write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    let mock = MockProvider::start(dirs.harness(), "accepted");
    // The first-party client's overrides of the address and the client are
    // not taken over: every run holds them, and none of them changes a thing.
    let elsewhere = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let other = format!(
        "http://127.0.0.1:{}",
        elsewhere.local_addr().unwrap().port()
    );
    let run = |args: &[&str], input: &str| {
        let mut child = dirs
            .command(args)
            .env("RYUZI_CONFIG_DIR", profile)
            .env("HTTPS_PROXY", &proxy)
            .env(
                "CODEX_REVOKE_TOKEN_URL_OVERRIDE",
                format!("{other}/elsewhere/revoke"),
            )
            .env(
                "CODEX_REFRESH_TOKEN_URL_OVERRIDE",
                format!("{other}/elsewhere/token"),
            )
            .env("CODEX_APP_SERVER_LOGIN_CLIENT_ID", "another-client")
            .env("OPENAI_BASE_URL", mock.openai_base_url())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        for written in [&stdout, &stderr] {
            assert!(!written.contains("made-up-"), "{args:?}: {written}");
        }
        assert_eq!(out.status.code(), Some(0), "{args:?}: {stdout}{stderr}");
        (stdout, stderr)
    };
    run(
        &["auth", "login", "openai", "--account", "key"],
        "dummy-provider-key\n",
    );
    run(&["auth", "use", "openai", "work"], "");
    assert!(asked.lock().unwrap().is_empty());
    // `auth logout openai` removes the default account, `work`.
    let (stdout, stderr) = run(&["auth", "logout", "openai"], "");
    assert_eq!(
        stdout,
        "Successfully logged out from your OpenAI account.\n"
    );
    assert_eq!(stderr, WARNING);
    assert_eq!(*asked.lock().unwrap(), [TUNNEL]);
    let (stdout, stderr) = run(&["auth", "logout", "openai", "--account", "home"], "");
    assert_eq!(stderr, WARNING);
    let listed: Vec<_> = stdout.lines().collect();
    assert_eq!(listed.len(), 1, "{stdout}");
    assert!(
        listed[0].starts_with("  key  openai  api_key  "),
        "{stdout}"
    );
    assert_eq!(*asked.lock().unwrap(), [TUNNEL, TUNNEL]);
    // The API-key account still answers a prompt.
    run(
        &[
            "-p",
            "hello",
            "--model",
            "openai::example",
            "--account",
            "key",
        ],
        "",
    );
    let before = asked.lock().unwrap().len();
    let (stdout, stderr) = run(&["auth", "logout", "openai", "--account", "key"], "");
    assert_eq!(stdout, "openai: no saved accounts.\n");
    assert_eq!(stderr, "");
    assert_eq!(asked.lock().unwrap().len(), before);
    elsewhere.set_nonblocking(true).unwrap();
    let overridden = elsewhere.accept().map(|_| ()).map_err(|error| error.kind());
    assert_eq!(overridden, Err(std::io::ErrorKind::WouldBlock));
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    assert!(requests[0]["headers"]
        .array()
        .iter()
        .any(|h| h[0].str().eq_ignore_ascii_case("authorization")
            && h[1].str() == "Bearer dummy-provider-key"));
}
