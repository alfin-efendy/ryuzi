//! Go refusals through the packaged clients, with one loopback Go destination.
#![cfg(windows)]
mod common;

use common::mock::MockProvider;
use common::shell::{exit_by_ctrl_c_twice, keys, text, tree, wait_for, wait_gone, Probe};
use ryuzi_engine::adapters::output::credentials::{Change, Dpapi, Protected};
use ryuzi_engine::application::chat::Credential;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

const GO: &str = "opencode-go";
const KEY: &str = "test-go-key-0001";
const ACCESS: &str = "test-go-access";
const REFRESH: &str = "test-go-refresh";
const REQUIRED: &str = "OpenCode Go subscription required.";
const PRINT: &[&str] = &["-p", "--model", "opencode-go::Qwen", "Say hello"];
const USAGE: &[&str] = &["usage", GO, "--account", "home"];

/// The JSON body of a request to the Go destination, which sends it gzip-compressed.
fn json_body(bytes: &[u8]) -> Value {
    serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap()
}

/// The title request a typed prompt sends beside its Turn: the Active Model, without tools.
/// Whether it reaches the destination before the Turn ends depends on the threads, so a
/// test lists the main requests and checks each title request it happens to see.
fn assert_title_request(body: &Value, prompt: &str) {
    assert_eq!(body["model"], "Qwen", "{body}");
    assert!(body.get("tools").is_none(), "{body}");
    assert!(body["input"].to_string().contains(prompt), "{body}");
}

fn safe(text: &str) {
    for private in [
        "go-key-0001",
        ACCESS,
        REFRESH,
        "test-token",
        "test-header",
        "Authorization:",
        "Bearer ",
        "Extra Usage",
        "Continuing on",
    ] {
        assert!(!text.contains(private), "{text}");
    }
}

// An empty argument list selects the interactive shell.
fn replay(args: &[&str], status: u16, headers: &str, body: Value) -> String {
    replay_as(args, status, headers, body, Credential::api_key(KEY))
}

fn replay_as(
    args: &[&str],
    status: u16,
    headers: &str,
    body: Value,
    credential: Credential,
) -> String {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let account = credential.is_plan();
    if account {
        fs::write(
            probe.profile.join("settings.json"),
            r#"{"skipOpenCodeGoUsageWarning":true}"#,
        )
        .unwrap();
    }
    let mut store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    store
        .change(GO, Change::Add("home", &credential, false))
        .unwrap();
    let saved = store.named(GO, "home").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let mut env = vec![
        ("RYUZI_TEST_GO_PORT", port.clone()),
        ("RYUZI_TEST_GO_USAGE_PORT", port),
        ("RYUZI_TEST_PLAN_NOW", "1893456000".into()), // 2030-01-01 00:00 UTC
        ("ANTHROPIC_MODEL", "claude-sonnet-4-6".into()),
    ];
    let mut paths = vec![];
    let mut titles = vec![];
    let output = thread::scope(|scope| {
        let task = scope.spawn(|| {
            if args.is_empty() {
                let mock = MockProvider::start(&probe.dir("mock"), "unused");
                let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
                env.extend([
                    ("ANTHROPIC_BASE_URL", mock.base_url()),
                    ("HTTPS_PROXY", proxy.base_url()),
                ]);
                let mut steps = vec![
                    wait_for("composer", "claude-sonnet-4-6"),
                    text("models", "/model"),
                    keys("open", &["Enter"]),
                    wait_for("catalog", "Go test model"),
                    wait_gone("loaded", "Reloading catalogs"),
                    keys("close", &["Esc"]),
                    text("model", "/model opencode-go::Qwen"),
                    keys("select", &["Enter"]),
                    wait_for("active", "Set model to Qwen"),
                    text("prompt", "Say hello"),
                    keys("send", &["Enter"]),
                    wait_for("refused", &format!("OpenCode Go HTTP {status}")),
                ];
                steps.extend(exit_by_ctrl_c_twice());
                let capture = probe.launch_with(&[], &workspace, (160, 40), &steps, &env);
                assert_eq!(capture.exit_code(), 0);
                proxy.assert_opencode_tunnels(1);
                let requests = mock.finish();
                assert_eq!(requests.len(), 1);
                assert_eq!(requests[0]["path"].str(), "/v1/models");
                for frame in capture.screens() {
                    safe(&frame["rows"].strings().join("\n"));
                }
                capture.screen("refused")["rows"].strings().join("\n")
            } else {
                let out = probe.run_piped_with(args, &workspace, &env);
                safe(&String::from_utf8_lossy(&out.stderr));
                assert_eq!(out.status.code(), Some(1), "{out:?}");
                String::from_utf8(out.stdout).unwrap()
            }
        });
        while !task.is_finished() {
            let (mut socket, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(e) => panic!("{e}"),
            };
            socket.set_nonblocking(false).unwrap();
            let mut reader = BufReader::new(&socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            }
            let length = head
                .lines()
                .find_map(|s| s.strip_prefix("Content-Length: "))
                .map_or(0, |s| s.parse().unwrap());
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).unwrap();
            let path = head.lines().next().unwrap().trim_end_matches(" HTTP/1.1");
            let title = (path == "POST /inference/go/openai/v1/responses")
                .then(|| json_body(&bytes))
                .filter(|body| body.get("tools").is_none());
            if title.is_none() {
                paths.push(path.to_string());
            }
            let (code, reply) = if let Some(body) = title {
                // A title request is no part of the refusal: it gets a reply without a title,
                // and so no sign-in check of its own.
                let bearer = if account { ACCESS } else { KEY };
                assert!(head.contains(&format!("Authorization: Bearer {bearer}\r\n")));
                titles.push(body);
                (200, json!({}))
            } else if account
                && matches!(path, "GET /zen/go/v1/usage" | "GET /console/api/v2/config")
            {
                assert!(head.contains(&format!("Authorization: Bearer {ACCESS}\r\n")));
                (200, json!({}))
            } else if path == "GET /inference/go/v1/models" {
                (
                    200,
                    json!({"object":"list","data":[{"id":"Qwen","name":"Go test model","recommended_api":"responses"}]}),
                )
            } else {
                let bearer = if account { ACCESS } else { KEY };
                assert!(head.contains(&format!("Authorization: Bearer {bearer}\r\n")));
                (status, body.clone())
            };
            let reply = reply.to_string();
            let retry = if account && code == 401 && paths.len() == 4 {
                ""
            } else {
                "x-should-retry: false\r\n"
            };
            write!(socket, "HTTP/1.1 {code} reply\r\nContent-Type: application/json\r\n{retry}x-request-id: test-header\r\n{headers}Content-Length: {}\r\n\r\n{reply}", reply.len()).unwrap();
        }
        task.join().unwrap()
    });
    safe(&output);
    if args == USAGE {
        assert_eq!(paths, ["GET /inference/go/v1/usage"]);
    } else {
        // Print mode sends no title request; the shell may, if its thread is quick enough.
        assert!(args.is_empty() || titles.is_empty(), "{titles:?}");
        for title in &titles {
            assert_title_request(title, "Say hello");
        }
        let mut expected = vec![];
        if account {
            expected.extend(["GET /zen/go/v1/usage", "GET /console/api/v2/config"]);
        }
        expected.extend([
            "GET /inference/go/v1/models",
            "POST /inference/go/openai/v1/responses",
        ]);
        if account && matches!(status, 401 | 403) {
            expected.push("GET /console/api/v2/config");
        }
        assert_eq!(paths, expected, "{output}");
        let journal = tree(&probe.profile)
            .into_iter()
            .find(|p| p.starts_with("projects/") && p.ends_with(".jsonl"))
            .unwrap();
        let records = fs::read_to_string(probe.profile.join(journal)).unwrap();
        safe(&records);
        if args.is_empty() {
            assert!(
                records.contains("turn-error")
                    && records.contains(&format!("OpenCode Go HTTP {status}")),
                "{records}"
            );
        }
    }
    probe.assert_no_provider_request();
    let after = store.named(GO, "home").unwrap();
    assert_eq!(after, saved);
    output
}

fn authentication(args: &[&str]) {
    let mut differences = Vec::new();
    for (status, kind, message, reason) in [
        (
            401,
            "AuthenticationError",
            "Authorization: Bearer test-token",
            "Invalid key. Use /connect.",
        ),
        (403, "EntitlementError", REQUIRED, REQUIRED),
        (
            403,
            "EntitlementError",
            "Other restriction",
            "Access refused.",
        ),
        (403, "AccessDeniedError", REQUIRED, "Access refused."),
    ] {
        let body = json!({"type":"error","error":{"type":kind,"message":message},"debug":KEY});
        let output = replay(args, status, "", body);
        let expected = format!("OpenCode Go HTTP {status}. {reason}");
        if !output.contains(&expected) || output.contains(REQUIRED) != (reason == REQUIRED) {
            differences.push((expected, output));
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn print_go_authentication_and_entitlement() {
    authentication(PRINT);
}

#[test]
fn usage_go_authentication_and_entitlement() {
    authentication(USAGE);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_go_authentication_and_entitlement() {
    authentication(&[]);
}

fn account_authentication(args: &[&str]) {
    let account = Credential::oauth(json!({
        "plan_provider": GO, "client_id": "opencode-cli", "server": "https://opencode.ai/console",
        "access_token": ACCESS, "refresh_token": REFRESH, "expires_at": u64::MAX,
        "user_id": "test-member", "org_id": "test-org", "org_name": "Work"
    }), None).unwrap();
    let body = json!({"error":{"type":"AuthenticationError","message":ACCESS},"debug":REFRESH});
    let output = replay_as(args, 401, "", body, account);
    assert!(
        output.contains("OpenCode Go HTTP 401. Authentication refused. Use /connect."),
        "{output}"
    );
    assert!(!output.contains("Invalid key"));
}

#[test]
fn print_go_account_authentication_refused_once() {
    account_authentication(PRINT);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_go_account_authentication_refused_once() {
    account_authentication(&[]);
}

fn limited() -> Value {
    json!({"error":{"type":"GoUsageLimitError","message":"Authorization: Bearer test-token"},
        "metadata":{"limitName":"weekly","resetsAt":"2030-01-02T01:00:00+01:00","workspace":KEY}})
}

#[test]
fn print_go_wait_uses_valid_headers_in_order() {
    let mut observed = Vec::new();
    let mut expected = Vec::new();
    for (headers, suffix) in [
        (
            "retry-after-ms: 1500\r\nRetry-After: 99\r\n",
            " Retry after 1500 ms.",
        ),
        (
            "retry-after-ms: invalid\r\nRetry-After: 7\r\n",
            " Retry after 7000 ms.",
        ),
        (
            "Retry-After: Tue, 01 Jan 2030 00:00:12 GMT\r\n",
            " Retry after 12000 ms.",
        ),
        (
            "retry-after-ms: 1500.5\r\nRetry-After: 99\r\n",
            " Retry after 1501 ms.",
        ),
        ("Retry-After: 1.5\r\n", " Retry after 1500 ms."),
        // As in the reference's executor, a negative wait is no wait rather than invalid.
        (
            "retry-after-ms: -1\r\nRetry-After: 7\r\n",
            " Retry after 0 ms.",
        ),
        (
            "retry-after-ms: invalid\r\nRetry-After: test-header\r\n",
            "",
        ),
        ("", ""),
    ] {
        let out = replay(
            PRINT,
            429,
            headers,
            json!({"error":{"type":"RateLimitError"}}),
        );
        observed.push(out.trim().to_string());
        expected.push(format!("OpenCode Go HTTP 429. Rate limit reached.{suffix}"));
    }
    assert_eq!(observed, expected);
}

#[test]
fn go_usage_limit_reports_only_known_windows_and_safe_resets() {
    let mut differences = Vec::new();
    for args in [PRINT, USAGE] {
        let out = replay(args, 429, "retry-after-ms: 1500\r\n", limited());
        if !out.contains("OpenCode Go HTTP 429. Usage limit reached. GoUsageLimitError (weekly). Resets at 2030-01-02T00:00:00Z. Retry after 1500 ms.") {
            differences.push(out);
        }
        let body = json!({"error":{"type":"GoUsageLimitError","limitName":"test-token","message":KEY, "reset":1893542400}});
        let out = replay(args, 429, "", body);
        if !out.contains("GoUsageLimitError. Resets at 2030-01-02T00:00:00Z.")
            || out.contains("Retry after")
        {
            differences.push(out);
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_go_limit_keeps_wait_and_reset() {
    let out = replay(&[], 429, "Retry-After: 7\r\n", limited());
    assert!(out.contains("OpenCode Go HTTP 429. Usage limit reached. GoUsageLimitError (weekly). Resets at 2030-01-02T00:00:00Z. Retry after 7000 ms."), "{out}");
}

#[test]
fn go_refusal_keeps_the_saved_key_and_never_echoes_secrets_or_switches_provider() {
    let body = json!({"error":{"type":"test-token","message":"Authorization: Bearer go-key-0001","limitName":KEY}});
    replay(PRINT, 403, "Retry-After: test-token\r\n", body);
}
