use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

fn key() -> Credential {
    let mut key = Credential::api_key("synthetic-access");
    key.account_id = Some("test-account".into());
    key.revision = Some("first".into());
    key
}

fn fake(provider: &str, replies: Vec<Value>) -> (Client, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let root = std::env::var_os("RYUZI_TEST_ROOT")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(format!("plan-{}", history::new_session_id()));
    fs::create_dir_all(&root).unwrap();
    let mut client = Client::new(provider, &key(), root).unwrap();
    client.endpoint =
        Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let user_agent = if provider == "openai" {
        "codex_cli_rs/0.177.4 (Windows; x64)"
    } else {
        "claude-cli/2.1.337 (external, cli)"
    };
    let server = thread::spawn(move || {
        let mut calls = Vec::new();
        for body in replies {
            let (mut socket, _) = listener.accept().unwrap();
            let mut input = BufReader::new(&socket);
            let mut request = String::new();
            while !request.ends_with("\r\n\r\n") {
                assert_ne!(input.read_line(&mut request).unwrap(), 0);
            }
            let len = request
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|v| v.parse().ok())
                })
                .unwrap_or(0);
            input.take(len).read_to_string(&mut request).unwrap();
            assert!(request.contains("Authorization: Bearer synthetic-access"));
            assert!(request.contains(&format!("User-Agent: {user_agent}")));
            calls.push(request);
            if !body.is_null() {
                let status = body["_status"].as_u64().unwrap_or(200);
                let data = body.to_string();
                write!(
                    socket,
                    "HTTP/1.1 {status} response\r\nContent-Length: {}\r\n\r\n{data}",
                    data.len()
                )
                .unwrap();
            }
        }
        calls
    });
    (client, server)
}

fn usage(used: u64) -> Value {
    json!({"plan_type":"plus","rate_limit":{"primary_window":{"used_percent":used,"reset_at":4102444800u64},
        "secondary_window":{"used_percent":50}},"code_review_rate_limit":{"limit_reached":true,"primary_window":{"used_percent":100}}})
}

fn credits() -> Value {
    json!({"available_count":2,"credits":[
        {"id":"private-one","status":"available","reset_type":"codex_rate_limits","granted_at":"2025-01-01T00:00:00Z"},
        {"id":"private-two","status":"available","reset_type":"codex_rate_limits","expires_at":"2100-01-01T00:00:00Z"}]})
}

fn second(report: &str) -> &str {
    report
        .lines()
        .filter_map(|line| line.strip_prefix("choice "))
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
}

#[test]
fn missing_antigravity_summary_keeps_exhaustion_until_a_new_reading() {
    use super::super::antigravity::AntigravityWindows;
    let mut windows = AntigravityWindows {
        session: Some((0.75, None)),
        weekly: Some((0.0, Some("2100-01-01T00:00:00Z".into()))),
    };
    let row = antigravity_snapshot(None, &windows);
    assert!(usage::fresh(&row));
    assert_eq!(row["session"]["used"], 25.0);
    assert_eq!(row["weekly"]["reset"], 4102444800u64);
    windows.weekly = None;
    let partial = antigravity_snapshot(Some(&row), &windows);
    assert!(!usage::fresh(&partial));
    assert_eq!(partial["exhausted"], true);
    assert!(usage::windows(&partial).contains("Antigravity weekly"));
    windows.weekly = Some((0.5, None));
    let recovered = antigravity_snapshot(Some(&partial), &windows);
    assert!(usage::fresh(&recovered));
    assert_eq!(recovered["exhausted"], false);
}

#[test]
fn claude_windows_are_scoped_and_reused_from_cache() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"five_hour":{"utilization":20,"resets_at":"2100-01-01T00:00:00Z"},
        "seven_day":{"utilization":37.5},"seven_day_sonnet":{"utilization":100}}),
        ],
    );
    let report = client.quota().unwrap();
    assert!(report.contains("80% remaining") && report.contains("sonnet"));
    let snapshot = read_snapshot(&client.path).unwrap();
    assert_eq!(snapshot.weekly.unwrap().remaining, Some(0.625));
    assert!(!snapshot.exhausted);
    assert_eq!(client.quota().unwrap(), report);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("GET /api/oauth/usage?cedar_ember=1 "));
}

#[test]
fn claude_usage_parses_scoped_limits_and_reset_credits() {
    let (client, server) = fake(
        "anthropic",
        vec![json!({
            "five_hour": {"utilization": 10},
            "seven_day": {"utilization": 20},
            "limits": [
                {"kind": "weekly_scoped", "percent": 33.5,
                 "scope": {"model": {"display_name": "Fable"}},
                 "resets_at": "2100-01-01T00:00:00Z"}
            ],
            "cedar_ember": {"eligible": true, "grants": [
                {"id": "grant-a", "resets_left": 2, "paused": false},
                {"id": "grant-b", "resets_left": 1, "paused": true}
            ]}
        })],
    );
    let report = client.quota().unwrap();
    assert!(report.contains("Claude 7 day fable") && report.contains("66.5% remaining"));
    assert!(report.contains("Reset credits available: 2"));
    server.join().unwrap();
}

#[test]
fn claude_429_cools_down_and_falls_back_to_legacy() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"_status": 429, "error": "rate limited"}),
            json!({"_status": 403, "message": "private"}),
            json!({"_status": 403, "message": "private"}),
        ],
    );
    assert!(client.quota().is_err());
    assert!(client.quota().is_err());
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].starts_with("GET /api/oauth/usage?cedar_ember=1 "));
    assert!(requests[1].starts_with("GET /v1/settings "));
    assert!(requests[2].starts_with("GET /v1/settings "));
    assert!(!requests[2].contains("/api/oauth/usage"));
}

#[test]
fn claude_legacy_usage_reads_the_organization_endpoint() {
    let (client, server) = fake(
        "anthropic",
        vec![
            json!({"_status": 429, "error": "rate limited"}),
            json!({"organization_id": "org-1", "plan": "max"}),
            json!({"five_hour": {"utilization": 40}, "seven_day": {"utilization": 20}}),
        ],
    );
    let report = client.quota().unwrap();
    assert!(report.contains("plan max") && report.contains("60% remaining"));
    let requests = server.join().unwrap();
    assert!(requests[2].starts_with("GET /v1/organizations/org-1/usage "));
}

#[test]
fn exact_credit_once_then_refresh_for_each_outcome() {
    for (result, expected) in [
        (json!({"code":"reset","windows_reset":2}), "applied"),
        (json!({"code":"already_redeemed"}), "already redeemed"),
        (
            json!({"code":"no_credit","_status":409}),
            "No reset credits",
        ),
        (json!({"code":"nothing_to_reset"}), "Nothing to reset"),
        (Value::Null, "uncertain"),
        (json!({"_status":401,"message":"private"}), "uncertain"),
    ] {
        let (client, server) = fake(
            "openai",
            vec![
                usage(100),
                credits(),
                credits(),
                result,
                usage(10),
                json!({"available_count":0,"credits":[]}),
            ],
        );
        let report = client.quota().unwrap();
        assert!(
            report.contains("plus")
                && report.contains("Code review")
                && !report.contains("private")
        );
        assert!(client.redeem("").is_err());
        let token = second(&report);
        let results = thread::scope(|s| {
            let first = s.spawn(|| client.redeem(token));
            let other = client.redeem(token);
            [first.join().unwrap(), other]
        });
        assert!(
            results
                .iter()
                .any(|r| r.as_ref().unwrap_or_else(|e| e).contains(expected)),
            "{results:?}"
        );
        assert!(client.redeem(token).is_err());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 6);
        assert!(requests[0].starts_with("GET /backend-api/wham/usage "));
        assert!(requests[2].starts_with("GET /backend-api/wham/rate-limit-reset-credits "));
        assert!(requests[3].starts_with("POST /backend-api/wham/rate-limit-reset-credits/consume "));
        let payload: Value =
            serde_json::from_str(requests[3].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(payload["credit_id"], "private-two");
        assert!(!payload["redeem_request_id"].as_str().unwrap().is_empty());
        assert_eq!(
            read_snapshot(&client.path)
                .unwrap()
                .session
                .unwrap()
                .remaining,
            Some(0.9)
        );
        let cache = fs::read_to_string(&client.path).unwrap();
        assert!(!cache.contains("private") && !cache.contains("synthetic-access"));
    }
}

#[test]
fn changed_credit_never_falls_back_to_another() {
    let mut changed = credits();
    changed["credits"][1]["id"] = json!("replacement");
    let (client, server) = fake("openai", vec![usage(50), credits(), changed]);
    let report = client.quota().unwrap();
    assert!(client.redeem(second(&report)).is_err());
    assert!(server.join().unwrap().iter().all(|r| r.starts_with("GET ")));
}

#[test]
fn unavailable_zero_and_unsupported_credits_never_offer_a_reset() {
    let mut unsupported = credits();
    unsupported["credits"][0]["reset_type"] = json!("unknown");
    unsupported["credits"][1]["expires_at"] = json!("2001-01-01T00:00:00Z");
    for (details, expected) in [
        (json!({"_status":404}), "unavailable"),
        (json!({"available_count":0,"credits":[]}), "available: 0"),
        (unsupported, "Unknown reset type"),
    ] {
        let (client, server) = fake(
            "openai",
            vec![json!({"rate_limit":{"primary_window":{}}}), details],
        );
        let report = client.quota().unwrap();
        assert!(report.contains(expected) && !report.contains("choice "));
        assert!(read_snapshot(&client.path).unwrap().session.is_none());
        assert_eq!(server.join().unwrap().len(), 2);
    }
}

#[test]
fn changing_account_or_revision_invalidates_the_offer() {
    let (client, server) = fake("openai", vec![usage(100), credits()]);
    let report = client.quota().unwrap();
    server.join().unwrap();
    for change_revision in [true, false] {
        let mut other = key();
        if change_revision {
            other.revision = Some("second".into());
        } else {
            other.account_id = Some("another".into());
        }
        let changed =
            Client::new("openai", &other, client.path.parent().unwrap().to_owned()).unwrap();
        assert_ne!(client.path, changed.path);
        assert!(read_snapshot(&changed.path).is_none());
        assert_ne!(
            client.token("nonce", &credits()["credits"][1]),
            changed.token("nonce", &credits()["credits"][1])
        );
        assert!(!second(&report).is_empty());
    }
}
