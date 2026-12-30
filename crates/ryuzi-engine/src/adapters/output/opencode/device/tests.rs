use super::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};
use std::thread;

#[cfg(windows)]
mod refresh;

#[derive(Default)]
struct Time {
    seconds: AtomicU64,
    waits: Mutex<Vec<u64>>,
}

impl Clock for Time {
    fn now(&self) -> Duration {
        Duration::from_secs(self.seconds.load(Ordering::Relaxed))
    }
    fn wait(&self, delay: Duration, _: &Interrupt) {
        self.waits.lock().unwrap().push(delay.as_secs());
        self.seconds.fetch_add(delay.as_secs(), Ordering::Relaxed);
    }
}

struct Request {
    head: String,
    body: Value,
}

struct Run {
    result: Result<Login, String>,
    challenge: Option<(String, String)>,
    requests: Vec<Request>,
    waits: Vec<u64>,
}

fn code() -> Value {
    json!({"device_code":"test-private-device", "user_code":"test-user-code",
           "verification_uri_complete":"activate?code=test-user-code","expires_in":60,"interval":2})
}

fn token() -> Value {
    json!({"access_token":"test-go-access","refresh_token":"test-go-refresh","expires_in":3600})
}

fn user() -> Value {
    json!({"id":"test-member","email":"private@example.invalid"})
}

fn config() -> Value {
    json!({"providers":{"opencode-go":{"models":{
        "alias":{"modelID":"m2"},"m1":{},"m3":{"modelID":"M3"},"hidden-free":{}
    },"settings":{"baseURL":"https://wrong.invalid"}}}, "instructions":["never import"]})
}

fn catalog() -> Value {
    json!({"object":"list","data":[{"id":"m2"},{"id":"alias"},{"id":"m3"},{"id":"m1"},{"id":"hidden-free","status":"deprecated"}]})
}

fn run(replies: Vec<(u16, Value)>) -> Run {
    simulate(replies, |_, _, _| {})
}

// Serve only while the client is running. Extra requests and early returns are observable.
fn simulate(replies: Vec<(u16, Value)>, before_reply: impl Fn(usize, &Time, &Interrupt)) -> Run {
    let clock = Time::default();
    let stop = Interrupt::default();
    let mut challenge = None;
    let (result, requests) = serve_console(
        replies,
        |i| before_reply(i, &clock, &stop),
        |effort| {
            authorize(effort, &stop, &clock, |url, code| {
                challenge = Some((url, code))
            })
        },
    );
    Run {
        result,
        requests,
        challenge,
        waits: clock.waits.into_inner().unwrap(),
    }
}

fn serve_console<T: Send>(
    replies: Vec<(u16, Value)>,
    before_reply: impl Fn(usize),
    run: impl FnOnce(&catalog::Effort) -> T + Send,
) -> (T, Vec<Request>) {
    serve_with_usage(200, replies, before_reply, run)
}

fn serve_with_usage<T: Send>(
    usage_status: u16,
    replies: Vec<(u16, Value)>,
    before_reply: impl Fn(usize),
    run: impl FnOnce(&catalog::Effort) -> T + Send,
) -> (T, Vec<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let effort = catalog::Effort::default();
    effort.go_loopback(listener.local_addr().unwrap().port());
    let mut requests = vec![];
    let result = thread::scope(|scope| {
        let task = scope.spawn(|| run(&effort));
        let mut replies = replies.into_iter();
        while !task.is_finished() {
            let (mut socket, _) = match listener.accept() {
                Ok(stream) => stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1));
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
            let size = head
                .lines()
                .find_map(|h| h.strip_prefix("Content-Length: "))
                .map_or(0, |s| s.parse().unwrap());
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).unwrap();
            let body = if size == 0 {
                Value::Null
            } else if head.contains("Content-Encoding: gzip") {
                serde_json::from_reader(flate2::read::GzDecoder::new(&bytes[..])).unwrap()
            } else {
                serde_json::from_slice(&bytes).unwrap()
            };
            let usage = head.starts_with("GET /zen/go/v1/usage ");
            requests.push(Request { head, body });
            before_reply(requests.len());
            let (status, response) = if usage {
                (usage_status, Value::Null)
            } else {
                replies.next().unwrap_or((500, Value::Null))
            };
            let location = if status == 307 {
                "Location: /console/other\r\n"
            } else {
                ""
            };
            let body = response.to_string();
            let _ = write!(socket, "HTTP/1.1 {status} response\r\n{location}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        }
        task.join().unwrap()
    });
    (result, requests)
}

#[test]
fn go_device_challenge_and_cumulative_polling() {
    let run = run(vec![
        (200, code()),
        (400, json!({"error":"authorization_pending"})),
        (400, json!({"error":"slow_down"})),
        (200, json!({"error":"slow_down"})),
        (
            400,
            json!({"error":"access_denied","error_description":"test-private-device"}),
        ),
    ]);
    assert_eq!(run.waits, [2, 2, 7, 12]);
    assert_eq!(run.requests.len(), 5);
    assert_eq!(
        run.challenge,
        Some((
            "https://opencode.ai/console/activate?code=test-user-code".into(),
            "test-user-code".into()
        ))
    );
    for (i, request) in run.requests.iter().enumerate() {
        let (path, body) = if i == 0 {
            (
                "code",
                json!({"client_id":"opencode-cli","supports_org_scope":true}),
            )
        } else {
            (
                "token",
                json!({"client_id":"opencode-cli","device_code":"test-private-device","grant_type":"urn:ietf:params:oauth:grant-type:device_code"}),
            )
        };
        assert!(request
            .head
            .starts_with(&format!("POST /console/auth/device/{path} HTTP/1.1\r\n")));
        assert!(request.head.contains("Content-Type: application/json\r\n"));
        assert!(!request.head.contains("Authorization:") && !request.head.contains("x-org-id:"));
        assert_eq!(request.body, body);
    }
    let error = run.result.unwrap_err();
    assert!(error.contains("denied") && !error.contains("test-"));
}

#[test]
fn go_device_rejects_bad_challenges_before_display_or_poll() {
    for (field, bad) in [
        ("device_code", json!(" ")),
        ("user_code", Value::Null),
        ("user_code", json!("test\ncode")),
        ("expires_in", json!(0)),
        ("interval", json!(-1)),
        ("interval", json!(0)),
        (
            "verification_uri_complete",
            json!("http://opencode.ai/console/activate"),
        ),
        (
            "verification_uri_complete",
            json!("//other.invalid/activate"),
        ),
        (
            "verification_uri_complete",
            json!("https://user@opencode.ai/console/activate"),
        ),
        (
            "verification_uri_complete",
            json!("https://opencode.ai:444/activate"),
        ),
        ("verification_uri_complete", json!("javascript:alert(0)")),
        (
            "verification_uri_complete",
            json!("blob:https://opencode.ai/not-https"),
        ),
        ("verification_uri_complete", json!("")),
        (
            "verification_uri_complete",
            json!("activate?private=test-private-device"),
        ),
    ] {
        let mut reply = code();
        reply[field] = bad;
        let r = run(vec![(200, reply)]);
        assert_eq!(r.requests.len(), 1);
        assert!(r.challenge.is_none() && r.waits.is_empty());
        assert!(!r.result.unwrap_err().contains("test-"));
    }
}

#[test]
fn go_device_expiry_cancel_and_late_success_stop_before_identity() {
    let mut expiring = code();
    expiring["expires_in"] = json!(2);
    let r = run(vec![(200, expiring)]);
    assert_eq!(r.requests.len(), 1);
    assert!(r.result.unwrap_err().contains("expired"));
    for cancel in [true, false] {
        let r = simulate(vec![(200, code()), (200, token())], |n, clock, stop| {
            if n == 2 {
                if cancel {
                    stop.set();
                } else {
                    clock.seconds.store(60, Ordering::Relaxed);
                }
            }
        });
        assert_eq!(r.requests.len(), 2);
        assert!(r.result.is_err());
    }
}

#[test]
fn go_device_expiry_during_discovery_stops_the_next_request() {
    for expired_at in 3..=7 {
        let r = simulate(
            vec![
                (200, code()),
                (200, token()),
                (200, user()),
                (200, memberships()),
                (200, config()),
                (200, catalog()),
            ],
            |n, clock, _| {
                if n == expired_at {
                    clock.seconds.store(60, Ordering::Relaxed);
                }
            },
        );
        assert_eq!(r.requests.len(), expired_at);
        assert!(r.result.unwrap_err().contains("expired"));
    }
}

#[test]
fn go_device_incomplete_pairs_and_redirects_never_continue() {
    for (field, bad) in [
        ("access_token", Value::Null),
        ("access_token", json!("test\nvalue")),
        ("refresh_token", json!(" ")),
        ("expires_in", json!(0)),
        ("org_id", json!(2)),
    ] {
        let mut pair = token();
        pair[field] = bad;
        let r = run(vec![(200, code()), (200, pair)]);
        assert_eq!(r.requests.len(), 2);
        assert!(!r.result.unwrap_err().contains("test-"));
    }
    let r = run(vec![(200, code()), (200, token()), (307, user())]);
    assert_eq!(r.requests.len(), 3);
    assert!(r.result.is_err());
}

fn memberships() -> Value {
    json!([{"id":"test-z","name":"Zed"},{"id":"test-b","name":"A"},{"id":"test-a","name":"A"}])
}

#[test]
fn go_device_scopes_usage_and_config_and_ignores_model_id_overrides() {
    for (org, expected, name) in [
        (Some(json!("test-z")), "test-z", "Zed"),
        (Some(Value::Null), "test-a", "A"),
        (None, "test-a", "A"),
    ] {
        let mut pair = token();
        if let Some(org) = org {
            pair["org_id"] = org;
        }
        let r = run(vec![
            (200, code()),
            (200, pair),
            (200, user()),
            (200, memberships()),
            (200, config()),
            (200, catalog()),
        ]);
        let (key, rows) = r.result.unwrap();
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["m2", "alias", "m3", "m1"]
        );
        assert_eq!(key.method(), "plan");
        let data = key.authorization.unwrap();
        assert_eq!(data["org_id"], expected);
        assert_eq!(data["org_name"], name);
        assert_eq!(data["user_id"], "test-member");
        assert_eq!(data["server"], "https://opencode.ai/console");
        assert_eq!(data["access_token"], "test-go-access");
        assert_eq!(data["refresh_token"], "test-go-refresh");
        for private in [
            "test-private-device",
            "test-user-code",
            "private@example.invalid",
            "wrong.invalid",
            "never import",
        ] {
            assert!(!data.to_string().contains(private));
        }
        assert_eq!(r.requests.len(), 7);
        for (i, req) in r.requests.iter().enumerate() {
            assert!(req.head.contains("Accept: application/json\r\n"));
            assert!(req
                .head
                .contains(&format!("User-Agent: {}\r\n", crate::identity::USER_AGENT)));
            assert_eq!(
                req.head
                    .contains("Authorization: Bearer test-go-access\r\n"),
                (2..=5).contains(&i)
            );
            assert_eq!(req.head.contains("x-opencode-org-id:"), i == 4);
            assert_eq!(req.head.contains("x-org-id:"), i == 5);
            if i >= 2 {
                let path = [
                    "/console/api/user",
                    "/console/api/orgs",
                    "/zen/go/v1/usage",
                    "/console/api/v2/config",
                    "/inference/go/v1/models",
                ][i - 2];
                assert!(req.head.starts_with(&format!("GET {path} HTTP/1.1\r\n")));
                assert!(req.body.is_null());
            }
        }
        assert!(r.requests[4]
            .head
            .contains(&format!("x-opencode-org-id: {expected}\r\n")));
        assert!(r.requests[5]
            .head
            .contains(&format!("x-org-id: {expected}\r\n")));
    }
}

#[test]
fn go_device_requires_membership_and_a_usable_grant() {
    for (org, orgs) in [(json!("TEST-z"), memberships()), (Value::Null, json!([]))] {
        let mut pair = token();
        pair["org_id"] = org;
        let r = run(vec![(200, code()), (200, pair), (200, user()), (200, orgs)]);
        assert_eq!(r.requests.len(), 4);
        let error = r.result.unwrap_err();
        assert!(error.contains("organization") && !error.contains("TEST-z"));
    }
}

fn go_config(models: Value) -> Value {
    json!({"providers":{"opencode-go":{"models":models}}})
}

#[test]
fn go_device_all_models_disabled_means_no_go() {
    let config = go_config(json!({
        "m2":{"disabled":true}, "alias":{"disabled":true},
        "m3":{"disabled":true}, "m1":{"disabled":true}
    }));
    let r = run(vec![
        (200, code()),
        (200, token()),
        (200, user()),
        (200, memberships()),
        (200, config),
        (200, catalog()),
    ]);
    assert_eq!(r.result.unwrap_err(), NO_GO);
    assert_eq!(r.requests.len(), 7);
}

fn login_ids(config: (u16, Value)) -> Vec<String> {
    let r = run(vec![
        (200, code()),
        (200, token()),
        (200, user()),
        (200, memberships()),
        config,
        (200, catalog()),
    ]);
    r.result.unwrap().1.into_iter().map(|row| row.id).collect()
}

#[test]
fn go_device_config_404_keeps_the_public_catalog() {
    assert_eq!(login_ids((404, config())), ["m2", "alias", "m3", "m1"]);
}

#[test]
fn go_device_absent_go_provider_keeps_the_public_catalog() {
    assert_eq!(
        login_ids((200, json!({"providers":{}}))),
        ["m2", "alias", "m3", "m1"]
    );
}

#[test]
fn go_device_unlisted_models_stay_in_the_catalog() {
    let config = go_config(json!({"m1":{}}));
    assert_eq!(login_ids((200, config)), ["m2", "alias", "m3", "m1"]);
}

#[test]
fn go_device_unknown_model_ids_keep_the_catalog() {
    let config = go_config(json!({"M2":{"disabled":true},"hidden-free":{}}));
    assert_eq!(login_ids((200, config)), ["m2", "alias", "m3", "m1"]);
}

#[test]
fn go_device_empty_or_non_object_models_keep_the_catalog() {
    for models in [json!({}), json!([])] {
        assert_eq!(
            login_ids((200, go_config(models))),
            ["m2", "alias", "m3", "m1"]
        );
    }
}

#[test]
fn go_device_only_explicitly_disabled_models_are_removed() {
    let config = go_config(json!({"m2":{"disabled":true},"m1":{"disabled":false}}));
    assert_eq!(login_ids((200, config)), ["alias", "m3", "m1"]);
}

#[test]
fn go_device_usage_failure_stops_before_config_or_catalog() {
    for (status, message) in [
        (
            403,
            r#"No OpenCode Go subscription in the "Zed" workspace. Approve the sign-in for the workspace that has Go, or connect with a key."#,
        ),
        (503, UNAVAILABLE),
        (401, INVALID),
    ] {
        let mut pair = token();
        pair["org_id"] = json!("test-z");
        let (result, requests) = serve_with_usage(
            status,
            vec![
                (200, code()),
                (200, pair),
                (200, user()),
                (200, memberships()),
                (200, config()),
                (200, catalog()),
            ],
            |_| {},
            |effort| authorize(effort, &Interrupt::default(), &Time::default(), |_, _| {}),
        );
        assert_eq!(result.unwrap_err(), message);
        assert_eq!(requests.len(), 5);
        assert!(requests[4].head.starts_with("GET /zen/go/v1/usage "));
    }
}

// OpenCode sorts with `localeCompare`: punctuation before digits before letters, and accents and
// then letter case only between otherwise equal names, unaccented and lowercase first.
#[test]
fn go_device_unscoped_memberships_sort_names_and_ids_ignoring_case() {
    for (orgs, expected) in [
        (
            json!([{"id":"test-c","name":"Beta"},{"id":"test-b","name":"Alpha"},{"id":"test-a","name":"alpha"}]),
            "test-a",
        ),
        (
            json!([{"id":"test-B","name":"Same"},{"id":"test-a","name":"Same"}]),
            "test-a",
        ),
        (
            json!([{"id":"test-f","name":"Fred"},{"id":"test-e","name":"Émile"}]),
            "test-e",
        ),
        (
            json!([{"id":"test-x","name":"Résumé"},{"id":"test-y","name":"Resume"}]),
            "test-y",
        ),
        (
            json!([{"id":"test-1","name":"1st"},{"id":"test-u","name":"_ops"}]),
            "test-u",
        ),
    ] {
        let r = run(vec![
            (200, code()),
            (200, token()),
            (200, user()),
            (200, orgs),
            (200, config()),
            (200, catalog()),
        ]);
        let (key, _) = r.result.unwrap();
        assert_eq!(key.authorization.unwrap()["org_id"], expected);
        assert!(r.requests[5]
            .head
            .contains(&format!("x-org-id: {expected}\r\n")));
    }
}

#[test]
fn go_device_reports_a_failed_catalog_as_the_catalog() {
    for (status, body) in [(503, json!({})), (200, json!({"object":"wrong"}))] {
        let r = run(vec![
            (200, code()),
            (200, token()),
            (200, user()),
            (200, memberships()),
            (200, config()),
            (status, body),
        ]);
        assert_eq!(r.requests.len(), 7);
        let error = r.result.unwrap_err();
        assert!(
            error.contains("OpenCode Go catalog") && !error.contains("grant"),
            "{error}"
        );
    }
}
