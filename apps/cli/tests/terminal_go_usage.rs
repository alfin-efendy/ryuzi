//! OpenCode Go usage through the packaged CLI and Usage tab.
#![cfg(windows)]

mod common;

use common::shell::{exit_by_ctrl_c_twice, keys, post, text, wait_for, Probe};
use ryuzi_engine::adapters::output::credentials::{Change, Dpapi, Protected};
use ryuzi_engine::application::chat::Credential;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

const GO: &str = "opencode-go";
const HOME: &str = "test-go-key-0001";
const WORK: &str = "test-go-key-0002";
const FILTER: &[&str] = &["usage", GO, "--account", "home"];
const JSON: &[&str] = &["usage", GO, "--account", "home", "--json"];
const ACCESS: &str = "test-go-access";
const ORG: &str = "test-go-org";
const RENEWED: &str = "test-go-renewed";
const RECONNECT: &str = "Reconnect OpenCode Console to continue. Use /connect.";

#[derive(Clone, Copy)]
enum Request {
    Key(&'static str),
    Account(&'static str, &'static str),
    Refresh,
}
use Request::{Account, Key, Refresh};

fn grant(access: &str, org: &str, expires: u64) -> Credential {
    Credential::oauth(
        json!({
            "plan_provider":GO, "client_id":"opencode-cli", "server":"https://opencode.ai/console",
            "access_token":access, "refresh_token":"test-go-refresh", "expires_at":expires,
            "user_id":"test-go-user", "org_id":org, "org_name":"Workspace"
        }),
        None,
    )
    .unwrap()
}

fn profile() -> (Probe, Protected) {
    profile_with(Credential::api_key(HOME))
}

fn profile_with(home: Credential) -> (Probe, Protected) {
    let probe = Probe::new();
    probe.seed_profile(&[&probe.dir("ws")]);
    let mut store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    store.change(GO, Change::Add("home", &home, false)).unwrap();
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
    expected: &[Request],
    delayed: bool,
    run: impl FnOnce(&[(&'static str, String)], &str) -> T + Send,
) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let env = [
        ("RYUZI_TEST_GO_PORT", addr.port().to_string()),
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
            if head.starts_with("POST /console/auth/device/token ") {
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "))
                    .unwrap();
                let mut data = vec![0; length.parse().unwrap()];
                reader.read_exact(&mut data).unwrap();
                assert_eq!(
                    serde_json::from_slice::<Value>(&data).unwrap(),
                    json!({
                        "grant_type":"refresh_token", "client_id":"opencode-cli", "refresh_token":"test-go-refresh"
                    })
                );
                if status == 200 {
                    requests.push(head);
                    let pair = json!({"access_token":RENEWED,"refresh_token":"test-go-rotated","expires_in":3600}).to_string();
                    write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{pair}",
                        pair.len()
                    )
                    .unwrap();
                    continue;
                }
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
        assert_eq!(requests.len(), expected.len(), "Go request count");
        let agent = format!("ryuzi/{}", env!("CARGO_PKG_VERSION"));
        for (request, expected) in requests.iter().zip(expected) {
            let (path, headers) = match expected {
                Refresh => {
                    assert!(request.starts_with("POST /console/auth/device/token "));
                    continue;
                }
                Key(key) => (
                    "/inference/go/v1/usage",
                    format!("Authorization: Bearer {key}\r\nUser-Agent: {agent}"),
                ),
                Account(access, org) => (
                    "/zen/go/v1/usage",
                    format!("User-Agent: {agent}\r\nAuthorization: Bearer {access}\r\nx-opencode-org-id: {org}"),
                ),
            };
            assert_eq!(request, &format!(
                "GET {path} HTTP/1.1\r\nAccept: application/json\r\n{headers}\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
            ));
        }
        result
    })
}

fn read(
    probe: &Probe,
    args: &[&str],
    status: u16,
    body: &str,
    expected: &[Request],
) -> (i32, String) {
    let out = serve(status, body, expected, false, |env, _| {
        probe.run_piped_with(args, &probe.dir("ws"), env)
    });
    assert!(
        out.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("test-go-"));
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
    read(&probe, &["usage"], 200, &body, &[Key(HOME), Key(WORK)]);
    read(&probe, FILTER, 200, &body, &[Key(HOME)]);
    probe.assert_no_provider_request();
}

#[test]
fn go_usage_renews_and_requests_each_selected_organization_once() {
    let (probe, mut store) = profile_with(grant(ACCESS, ORG, 1));
    let other = grant("test-go-other", "test-go-studio", u64::MAX);
    store
        .change(GO, Change::Add("studio", &other, false))
        .unwrap();
    store
        .change(GO, Change::Add("work", &Credential::api_key(WORK), false))
        .unwrap();
    let body = meters().to_string();
    let home = Account(RENEWED, ORG);
    read(&probe, FILTER, 200, &body, &[Refresh, home]);
    read(
        &probe,
        &["usage"],
        200,
        &body,
        &[home, Account("test-go-other", "test-go-studio"), Key(WORK)],
    );
    probe.assert_no_provider_request();
}

#[test]
fn go_usage_signed_out_has_no_reading_or_requests() {
    let (probe, store) = profile_with(grant(ACCESS, ORG, 1));
    let saved = store.named(GO, "home").unwrap();
    store
        .update_authorization(GO, &saved, |grant| {
            grant.insert("reconnect_required".into(), json!(true));
        })
        .unwrap();
    let (code, text) = read(&probe, FILTER, 200, &meters().to_string(), &[]);
    assert_eq!(code, 1);
    assert!(
        text.contains("unavailable") && !text.contains("% used"),
        "{text}"
    );
    let (code, data) = read(&probe, JSON, 200, &meters().to_string(), &[]);
    assert_eq!(code, 1);
    assert_eq!(
        serde_json::from_str::<Value>(&data).unwrap()[0]["windows"],
        json!([])
    );
    assert!(text.contains(RECONNECT), "{text}");
}

fn text_block(probe: &Probe, request: Request) -> String {
    let (code, block) = read(probe, FILTER, 200, &meters().to_string(), &[request]);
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
    text_block(&profile().0, Key(HOME));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_usage_tab_shows_saved_windows_until_refresh_and_clears_on_refusal() {
    let (probe, _) = profile();
    let saved = text_block(&probe, Key(HOME));
    check_tab(&probe, &saved, Key(HOME), 401, "invalid", "HTTP 401");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_usage_signed_in_tab_matches_cli_and_clears_on_403() {
    let (probe, _) = profile_with(grant(ACCESS, ORG, u64::MAX));
    let home = Account(ACCESS, ORG);
    let saved = text_block(&probe, home);
    check_tab(&probe, &saved, home, 403, "invalid", "HTTP 403");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_usage_tab_drops_saved_windows_when_refresh_signs_out() {
    let (probe, store) = profile_with(grant(ACCESS, ORG, u64::MAX));
    let saved = text_block(&probe, Account(ACCESS, ORG));
    let key = store.named(GO, "home").unwrap();
    store
        .update_authorization(GO, &key, |grant| {
            grant.insert("expires_at".into(), json!(1));
        })
        .unwrap();
    check_tab(
        &probe,
        &saved,
        Refresh,
        400,
        r#"{"error":"invalid_grant"}"#,
        RECONNECT,
    );
    let (code, text) = read(&probe, FILTER, 200, &meters().to_string(), &[]);
    assert_eq!(code, 1);
    assert!(
        text.contains(RECONNECT) && !text.contains("% used"),
        "{text}"
    );
}

fn check_tab(probe: &Probe, saved: &str, request: Request, status: u16, body: &str, reason: &str) {
    let capture = serve(status, body, &[request], true, |env, release| {
        let mut steps = vec![
            wait_for("composer", "Ryuzi v"),
            text("usage", "/usage"),
            keys("open", &["Enter"]),
            wait_for("saved", "OpenCode Go monthly"),
            post("release", release),
            wait_for("cleared", reason),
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
    assert!(cleared.contains(reason), "{cleared}");
    assert!(
        cleared.contains("OpenCode Go subscription · home\nunavailable"),
        "{cleared}"
    );
    assert!(!cleared.contains("% used"));
}

#[test]
fn go_usage_json_filters_by_label_revision_and_expiry() {
    check_json(profile(), Key(HOME));
}

#[test]
fn go_usage_signed_in_json_filters_by_label_revision_and_expiry() {
    check_json(
        profile_with(grant(ACCESS, ORG, u64::MAX)),
        Account(ACCESS, ORG),
    );
}

fn check_json((probe, mut store): (Probe, Protected), request: Request) {
    store
        .change(GO, Change::Add("work", &Credential::api_key(WORK), false))
        .unwrap();
    let check = |status, body: &str, expected_status, expected: Value| {
        let (code, text) = read(&probe, JSON, status, body, &[request]);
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
    check_bad_meter(profile(), Key(HOME));
}

#[test]
fn go_usage_signed_in_bad_meter_keeps_only_the_same_revision_stale() {
    check_bad_meter(
        profile_with(grant(ACCESS, ORG, u64::MAX)),
        Account(ACCESS, ORG),
    );
}

fn check_bad_meter((probe, mut store): (Probe, Protected), request: Request) {
    let unavailable = (
        1,
        "OpenCode Go subscription · home\nunavailable\n".to_string(),
    );
    let attempt = |data: Value| read(&probe, FILTER, 200, &data.to_string(), &[request]);
    assert_eq!(attempt(json!({})), unavailable);
    let saved = text_block(&probe, request);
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
    assert_eq!(read(&probe, FILTER, 503, "busy", &[Key(WORK)]), unavailable);
    store.change(GO, Change::Delete("home")).unwrap();
    assert_eq!(
        read(&probe, &["usage"], 200, "{}", &[]).1,
        "No signed-in subscription accounts.\n"
    );
}

#[test]
fn go_usage_signed_in_refusal_clears_only_that_revision() {
    let (probe, mut store) = profile_with(grant(ACCESS, ORG, u64::MAX));
    store
        .change(GO, Change::Add("work", &Credential::api_key(WORK), false))
        .unwrap();
    let home = Account(ACCESS, ORG);
    let work = &["usage", GO, "--account", "work"];
    read(&probe, work, 200, &meters().to_string(), &[Key(WORK)]);
    store.change(GO, Change::Use("work")).unwrap();
    let unavailable = (
        1,
        "OpenCode Go subscription · home\nunavailable\n".to_string(),
    );
    let required = "OpenCode Go subscription required.";
    for (kind, reason) in [
        ("AccessDeniedError", "Access refused."),
        ("EntitlementError", required),
    ] {
        text_block(&probe, home);
        let body = json!({"error":{"type":kind, "message":required}, "private":ACCESS});
        assert_eq!(
            read(&probe, FILTER, 403, &body.to_string(), &[home]),
            (
                1,
                format!("{}OpenCode Go HTTP 403. {reason}\n", unavailable.1)
            )
        );
        assert_eq!(read(&probe, FILTER, 503, "busy", &[home]), unavailable);
    }
    text_block(&probe, home);
    store.change(GO, Change::Delete("home")).unwrap();
    let replacement = grant("test-go-next", "test-go-next-org", u64::MAX);
    store
        .change(GO, Change::Add("home", &replacement, false))
        .unwrap();
    assert_eq!(
        read(
            &probe,
            FILTER,
            503,
            "busy",
            &[Account("test-go-next", "test-go-next-org")]
        ),
        unavailable
    );
    let (_, other) = read(&probe, work, 503, "busy", &[Key(WORK)]);
    assert!(
        other.contains("Last usage (stale)") && other.contains("OpenCode Go weekly"),
        "{other}"
    );
}

#[test]
fn go_usage_signed_in_401_refuses_authentication_without_key_advice() {
    let (probe, _) = profile_with(grant(ACCESS, ORG, u64::MAX));
    let (code, text) = read(&probe, FILTER, 401, ACCESS, &[Account(ACCESS, ORG)]);
    assert_eq!(code, 1);
    assert!(
        text.contains("OpenCode Go HTTP 401. Authentication refused. Use /connect."),
        "{text}"
    );
}

#[test]
fn go_usage_refusals_show_only_safe_details() {
    check_safe_details(&profile().0, Key(HOME), HOME);
}

#[test]
fn go_usage_signed_in_refusals_show_only_safe_details() {
    let signed_in = profile_with(grant(ACCESS, ORG, u64::MAX));
    check_safe_details(&signed_in.0, Account(ACCESS, ORG), ACCESS);
}

// The secret the account sends comes back in each refusal body.
fn check_safe_details(probe: &Probe, request: Request, secret: &str) {
    let (code, text) = read(probe, FILTER, 403, secret, &[request]);
    assert_eq!(code, 1);
    assert!(
        text.contains("HTTP 403") && !text.contains("subscription required"),
        "{text}"
    );
    text_block(probe, request);
    let limit = json!({"error":{"type":"GoUsageLimitError","limitName":"weekly","message":secret}});
    let (code, text) = read(probe, FILTER, 429, &limit.to_string(), &[request]);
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
    check_forget(&profile().0, Key(HOME));
}

#[test]
fn go_usage_signed_in_refusals_forget_reading_and_keep_grant() {
    let signed_in = profile_with(grant(ACCESS, ORG, u64::MAX));
    check_forget(&signed_in.0, Account(ACCESS, ORG));
}

fn check_forget(probe: &Probe, request: Request) {
    for (status, reason) in [
        (401, "invalid"),
        (
            403,
            r#"{"error":{"type":"EntitlementError","message":"OpenCode Go subscription required."}}"#,
        ),
    ] {
        text_block(probe, request);
        let (code, text) = read(probe, FILTER, status, reason, &[request]);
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
            read(probe, FILTER, 500, "busy", &[request]),
            (
                1,
                "OpenCode Go subscription · home\nunavailable\n".to_string()
            )
        );
    }
}
