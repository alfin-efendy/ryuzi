//! OpenCode Go personal-key usage through the packaged CLI and Usage tab.
#![cfg(windows)]

mod common;

use common::shell::{exit_by_ctrl_c_twice, keys, post, text, wait_for, Probe};
use ryuzi_engine::adapters::output::credentials::{Change, Dpapi, Protected};
use ryuzi_engine::application::chat::Credential;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

const GO: &str = "opencode-go";
const HOME: &str = "test-go-key-0001";
const WORK: &str = "test-go-key-0002";
const FILTER: &[&str] = &["usage", GO, "--account", "home"];
const JSON: &[&str] = &["usage", GO, "--account", "home", "--json"];

fn profile() -> (Probe, Protected) {
    let probe = Probe::new();
    probe.seed_profile(&[&probe.dir("ws")]);
    let mut store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    store
        .change(GO, Change::Add("home", &Credential::api_key(HOME), false))
        .unwrap();
    (probe, store)
}

fn meters() -> Value {
    json!({"usage":{
        "monthly":{"percent":100,"status":"rate-limited","resetsAt":"2030-02-01T00:00:00Z"},
        "weekly":{"percent":37.876,"status":"rate-limited","resetsAt":"2030-01-07T09:00:00+02:00"},
        "rolling":{"percent":0,"status":"ok","resetsAt":"2030-01-01T05:00:00.000Z"}
    }, "private": HOME})
}

// Record every request, even when a client unexpectedly skips or repeats one.
fn serve<T: Send>(
    status: u16,
    body: &str,
    expected: &[&str],
    delayed: bool,
    run: impl FnOnce(&[(&'static str, String)], &str) -> T + Send,
) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let env = [
        ("RYUZI_TEST_GO_USAGE_PORT", addr.port().to_string()),
        ("RYUZI_TEST_PLAN_NOW", "1893456000".into()), // 2030-01-01 00:00 UTC
    ];
    thread::scope(|scope| {
        let task = scope.spawn(|| run(&env, &format!("http://{addr}/release")));
        let mut requests = Vec::new();
        let mut pending = None;
        let mut released = !delayed;
        while !task.is_finished() {
            let (mut socket, _) = match listener.accept() {
                Ok(connection) => connection,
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
            if head.starts_with("POST /release ") {
                released = true;
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
            } else {
                requests.push(head);
                pending = Some(socket);
            }
            if released {
                if let Some(mut socket) = pending.take() {
                    let wait = if status == 429 {
                        "retry-after-ms: 1500\r\nRetry-After: 99\r\n"
                    } else {
                        ""
                    };
                    write!(
                        socket,
                        "HTTP/1.1 {status} reply\r\n{wait}Content-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                }
            }
        }
        let result = task.join().unwrap();
        assert_eq!(requests.len(), expected.len(), "Go usage GET count");
        for (request, key) in requests.iter().zip(expected) {
            assert_eq!(request, &format!(
                "GET /inference/go/v1/usage HTTP/1.1\r\nAccept: application/json\r\nAuthorization: Bearer {key}\r\nUser-Agent: ryuzi/{}\r\nHost: {addr}\r\nConnection: close\r\n\r\n",
                env!("CARGO_PKG_VERSION")
            ));
        }
        result
    })
}

fn read(probe: &Probe, args: &[&str], status: u16, body: &str, keys: &[&str]) -> (i32, String) {
    let out = serve(status, body, keys, false, |env, _| {
        probe.run_piped_with(args, &probe.dir("ws"), env)
    });
    assert!(
        out.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("test-go-key"));
    (out.status.code().unwrap(), text)
}

#[test]
fn go_usage_requests_only_selected_keys_once() {
    let (probe, mut store) = profile();
    store
        .change(
            "openai",
            Change::Add("other", &Credential::api_key("test-other-key"), false),
        )
        .unwrap();
    store
        .change(GO, Change::Add("work", &Credential::api_key(WORK), false))
        .unwrap();
    let body = meters().to_string();
    read(&probe, &["usage"], 200, &body, &[HOME, WORK]);
    read(&probe, FILTER, 200, &body, &[HOME]);
    probe.assert_no_provider_request();
}

fn text_block(probe: &Probe) -> String {
    let (code, block) = read(probe, FILTER, 200, &meters().to_string(), &[HOME]);
    let lines: Vec<_> = block.lines().collect();
    assert_eq!(code, 0, "{block}");
    assert_eq!(lines.len(), 6, "{block}");
    assert_eq!(lines[0], "OpenCode Go subscription · home");
    assert!(lines[1].starts_with("OpenCode Go 5 hour · 0% used · resets 20"));
    assert!(lines[2].starts_with("OpenCode Go weekly · 37% used · resets 2030-01-0"));
    assert_eq!(lines[3], "Limit reached.");
    assert!(lines[4].starts_with("OpenCode Go monthly · 100% used · resets 2030-0"));
    assert_eq!(lines[5], "Limit reached.");
    block
}

#[test]
fn go_usage_text_orders_and_marks_each_limited_window() {
    text_block(&profile().0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_usage_tab_shows_saved_windows_until_refresh_and_clears_on_refusal() {
    let (probe, _) = profile();
    let saved = text_block(&probe);
    let capture = serve(401, "invalid", &[HOME], true, |env, release| {
        let mut steps = vec![
            wait_for("composer", "Ryuzi v"),
            text("usage", "/usage"),
            keys("open", &["Enter"]),
            wait_for("saved", "OpenCode Go monthly"),
            post("release", release),
            wait_for("cleared", "HTTP 401"),
            keys("close", &["Esc"]),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        probe.launch_with(&[], &probe.dir("ws"), (120, 40), &steps, env)
    });
    assert_eq!(capture.exit_code(), 0);
    let rows = |label| {
        capture.screen(label)["rows"]
            .strings()
            .iter()
            .map(|s| s.trim())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let shown = rows("saved");
    assert!(shown.contains(saved.trim()), "{shown}");
    assert!(!shown.contains("redeem") && !shown.contains("Reset credits"));
    let cleared = rows("cleared");
    assert!(
        cleared.contains("OpenCode Go subscription · home\nunavailable"),
        "{cleared}"
    );
    assert!(!cleared.contains("% used"));
}

#[test]
fn go_usage_json_filters_by_label_revision_and_expiry() {
    let (probe, mut store) = profile();
    store
        .change(GO, Change::Add("work", &Credential::api_key(WORK), false))
        .unwrap();
    let check = |status, body: &str, expected_status, expected: Value| {
        let (code, text) = read(&probe, JSON, status, body, &[HOME]);
        assert_eq!(code, expected_status);
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!([expected])
        );
    };
    let mut expected = json!({"provider":GO, "label":"home", "active":true,"windows":[
        {"name":"OpenCode Go 5 hour","usedPercent":0.0,"remainingPercent":100.0,"resetsAt":"2030-01-01T05:00:00Z"},
        {"name":"OpenCode Go weekly","usedPercent":37.88,"remainingPercent":62.12,"resetsAt":"2030-01-07T07:00:00Z"},
        {"name":"OpenCode Go monthly","usedPercent":100.0,"remainingPercent":0.0,"resetsAt":"2030-02-01T00:00:00Z"}
    ]});
    check(200, &meters().to_string(), 0, expected.clone());
    store.change(GO, Change::Use("work")).unwrap();
    expected["active"] = json!(false);
    let mut expired = meters();
    expired["usage"]["rolling"]["resetsAt"] = json!("2030-01-01T00:00:00Z");
    expected["windows"].as_array_mut().unwrap().remove(0);
    check(200, &expired.to_string(), 0, expected.clone());
    expected["windows"] = json!([]);
    check(500, "private", 1, expected);
}

#[test]
fn go_usage_bad_meter_keeps_only_the_same_revision_stale() {
    let (probe, mut store) = profile();
    let unavailable = (
        1,
        "OpenCode Go subscription · home\nunavailable\n".to_string(),
    );
    let attempt = |data: Value| read(&probe, FILTER, 200, &data.to_string(), &[HOME]);
    assert_eq!(attempt(json!({})), unavailable);
    let saved = text_block(&probe);
    let stale = (1, saved.replacen('\n', "\nLast usage (stale)\n", 1));
    for (field, bad) in [
        ("resetsAt", json!("2030-02-30T00:00:00Z")),
        ("resetsAt", json!("1893456000")),
        ("percent", json!(-0.01)),
        ("percent", json!(100.01)),
        ("percent", Value::Null),
        ("status", json!("unknown")),
    ] {
        let mut data = meters();
        data["usage"]["rolling"]["percent"] = json!(19);
        data["usage"]["monthly"][field] = bad;
        assert_eq!(attempt(data), stale);
    }
    store
        .change(GO, Change::Add("home", &Credential::api_key(WORK), true))
        .unwrap();
    assert_eq!(read(&probe, FILTER, 503, "busy", &[WORK]), unavailable);
    store.change(GO, Change::Delete("home")).unwrap();
    assert_eq!(
        read(&probe, &["usage"], 200, "{}", &[]).1,
        "No signed-in subscription accounts.\n"
    );
}

#[test]
fn go_usage_refusals_show_only_safe_details() {
    let (probe, _) = profile();
    let (code, text) = read(&probe, FILTER, 403, HOME, &[HOME]);
    assert_eq!(code, 1);
    assert!(
        text.contains("HTTP 403") && !text.contains("subscription required"),
        "{text}"
    );
    text_block(&probe);
    let limit = json!({"error":{"type":"GoUsageLimitError","limitName":"weekly","message":HOME}});
    let (code, text) = read(&probe, FILTER, 429, &limit.to_string(), &[HOME]);
    assert_eq!(code, 1);
    for part in [
        "Last usage (stale)",
        "HTTP 429",
        "GoUsageLimitError (weekly)",
        "1500 ms",
    ] {
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn go_usage_refusals_forget_reading_and_keep_key() {
    let (probe, _) = profile();
    for (status, reason) in [
        (401, "invalid"),
        (
            403,
            r#"{"error":{"type":"EntitlementError","message":"OpenCode Go subscription required."}}"#,
        ),
    ] {
        text_block(&probe);
        let (code, text) = read(&probe, FILTER, status, reason, &[HOME]);
        assert_eq!(code, 1);
        assert!(
            text.contains("unavailable") && !text.contains("% used"),
            "{text}"
        );
        assert!(text.contains(&format!("HTTP {status}")), "{text}");
        assert!(text.contains(if status == 401 {
            "/connect"
        } else {
            "OpenCode Go subscription required."
        }));
        assert_eq!(
            read(&probe, FILTER, 500, "busy", &[HOME]),
            (
                1,
                "OpenCode Go subscription · home\nunavailable\n".to_string()
            )
        );
    }
}
