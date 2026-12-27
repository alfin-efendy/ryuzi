//! A synthetic device grant in an isolated DPAPI store. Only Console sees a refresh token.
use super::*;
use crate::adapters::output::{
    credentials::{Change, Dpapi, Protected, FILE},
    history,
    profile::tests::Scratch,
};

const GO: &str = OpenCodeGo::ID;

fn json_reply(value: Value) -> Fixture {
    ("200 OK", "application/json", value.to_string())
}

fn listing() -> Fixture {
    json_reply(json!({"object":"list","data":[
        {"id":"m"}, {"id":"responses","recommended_api":"responses"},
        {"id":"claude"}, {"id":"gemini","recommended_api":"generate-content"}
    ]}))
}

fn account(
    expires: u64,
    config: Value,
    replies: Vec<Fixture>,
) -> (
    Scratch,
    OpenCodeGo,
    Credential,
    JoinHandle<Vec<WireRequest>>,
) {
    let dir = Scratch::new(&format!("go-stream-{}", history::new_session_id()));
    let mut go = OpenCodeGo::new(catalog::Effort::default());
    go.store = Protected::at(Some(dir.0.join(FILE)), Dpapi);
    let mut grant = signed_in();
    Arc::make_mut(grant.authorization.as_mut().unwrap())["expires_at"] = json!(expires);
    go.store
        .change(GO, Change::Add("work", &grant, false))
        .unwrap();
    let key = go.store.named(GO, "work").unwrap();
    let mut fixtures = vec![json_reply(json!({})), json_reply(config), listing()];
    fixtures.extend(replies);
    let (server, worker) = serve(fixtures);
    go.effort.go_loopback(
        server
            .host_header()
            .split_once(':')
            .unwrap()
            .1
            .parse()
            .unwrap(),
    );
    // Load the same grant's catalog before the renewal window, without moving the system clock.
    let mut initial = key.clone();
    initial.account_label = None;
    let rows = go
        .effort
        .discover_go_for(&initial, &Interrupt::default())
        .unwrap();
    go.effort.refresh_go_for(&key, rows);
    (dir, go, key, worker)
}

fn send(go: &OpenCodeGo, key: &Credential, id: &str) -> Result<Reply, TurnError> {
    send_with(go, key, id, &Interrupt::default())
}

fn send_with(
    go: &OpenCodeGo,
    key: &Credential,
    id: &str,
    stop: &Interrupt,
) -> Result<Reply, TurnError> {
    let mut req = request(id);
    req.messages.truncate(1);
    go.stream(&req, key, &mut |_| {}, &mut |_| {}, stop)
}

fn check_access(wire: &WireRequest, path: &str, auth: &str) {
    assert_eq!(wire.line, format!("POST /inference/go/{path} HTTP/1.1\r\n"));
    assert_eq!(access_headers(wire), [auth]);
    assert!(!wire.head.contains("refresh"));
    assert!(!wire.body.to_string().contains("test-go-"));
}

#[test]
fn account_streams_all_four_routes_with_only_the_access_token() {
    let (_dir, go, key, worker) = account(
        u64::MAX,
        json!({}),
        vec![
            sse(CHAT),
            sse(RESPONSES),
            sse(MESSAGES),
            sse(gemini::GEMINI),
        ],
    );
    for id in ["m", "responses", "claude", "gemini"] {
        assert_eq!(send(&go, &key, id).unwrap().text, "Go!");
    }
    let wires = worker.join().unwrap();
    for (wire, path) in wires[3..6].iter().zip([
        "openai/v1/chat/completions",
        "openai/v1/responses",
        "anthropic/v1/messages",
    ]) {
        check_access(wire, path, "Authorization: Bearer test-go-access");
    }
    check_access(
        &wires[6],
        "google/v1beta/models/gemini:streamGenerateContent?alt=sse",
        "x-goog-api-key: test-go-access",
    );
}

/// The Models are listed for one account at a time. One that takes over at a limit has its own
/// list read before its first request, and only then (ADR 0101).
#[test]
fn an_account_that_takes_over_has_its_models_listed_first() {
    let (_dir, go, _, worker) = account(u64::MAX, json!({}), vec![listing(), sse(CHAT), sse(CHAT)]);
    let personal = super::key();
    assert!(send(&go, &personal, "m").is_err());
    for _ in 0..2 {
        go.takes_over(&personal, &Interrupt::default()).unwrap();
        assert_eq!(send(&go, &personal, "m").unwrap().text, "Go!");
    }
    let lines: Vec<String> = (worker.join().unwrap()[3..].iter())
        .map(|wire| wire.line.clone())
        .collect();
    assert!(
        lines[0].starts_with("GET /inference/go/v1/models "),
        "{lines:?}"
    );
    assert_eq!(lines.len(), 3);
}

/// A list that cannot be read for now does not rule the account out, and a refused one does (ADR
/// 0101).
#[test]
fn only_a_refused_account_cannot_take_over() {
    for (status, refuses) in [
        ("500 Server Error", false),
        ("429 Too Many Requests", false),
        ("403 Forbidden", true),
    ] {
        let answer = (status, "application/json", "{}".into());
        let (_dir, go, mut key, worker) = account(u64::MAX, json!({}), vec![answer]);
        go.effort.forget_go(&key);
        // As in [`account`]: a labelled one is read from the user's own store.
        key.account_label = None;
        let ended = go.takes_over(&key, &Interrupt::default()).unwrap_err();
        let TurnError::SignIn { refused, error } = ended else {
            panic!("{ended:?}")
        };
        assert_eq!(refused, refuses, "{status}: {error:?}");
        assert!(matches!(*error, TurnError::Invalid(_)));
        worker.join().unwrap();
    }
}

fn rotation() -> Fixture {
    json_reply(
        json!({"access_token":"test-go-new","refresh_token":"test-go-new-refresh","expires_in":3600}),
    )
}

fn due() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 120
}

#[test]
fn account_renews_then_rechecks_access_before_streaming() {
    let (_dir, go, key, worker) = account(
        due(),
        json!({}),
        vec![
            rotation(),
            json_reply(json!({})),
            json_reply(json!({})),
            listing(),
            sse(MESSAGES),
        ],
    );
    assert_eq!(send(&go, &key, "claude").unwrap().text, "Go!");
    let wires = worker.join().unwrap();
    assert_eq!(
        wires[3].line,
        "POST /console/auth/device/token HTTP/1.1\r\n"
    );
    assert_eq!(wires[3].body["refresh_token"], "test-go-refresh");
    assert!(wires[4].line.starts_with("GET /zen/go/v1/usage "));
    assert!(wires[5].line.starts_with("GET /console/api/v2/config "));
    for wire in &wires[4..6] {
        assert!(wire.head.contains("Authorization: Bearer test-go-new\r\n"));
        assert!(!wire.head.contains("refresh"));
    }
    assert!(wires[6].line.starts_with("GET /inference/go/v1/models "));
    assert!(!wires[6].head.contains("test-go-"));
    check_access(
        &wires[7],
        "anthropic/v1/messages",
        "Authorization: Bearer test-go-new",
    );
}

#[test]
fn renewed_grant_rechecks_workspace_even_when_access_token_is_unchanged() {
    let pair = json!({"access_token":"test-go-access","refresh_token":"test-go-new-refresh","expires_in":3600});
    let (_dir, go, key, worker) = account(
        due(),
        json!({}),
        vec![
            json_reply(pair),
            ("403 Forbidden", "application/json", "{}".into()),
        ],
    );
    let result = send(&go, &key, "m");
    let wires = worker.join().unwrap();
    assert_eq!(wires[4].line, "GET /zen/go/v1/usage HTTP/1.1\r\n");
    assert_eq!(
        result.unwrap_err().told(),
        TurnError::Invalid(device::NO_GO.into())
    );
    assert!(go.connect(&key).unwrap().models.unwrap().is_empty());
}

#[test]
fn account_interrupted_during_the_access_recheck_is_an_interrupted_turn() {
    use std::io::{BufRead, BufReader, Write};
    let (_dir, go, key, worker) = account(u64::MAX, json!({}), vec![]);
    worker.join().unwrap();
    // A listing restored from the disk cache names no checked grant, so the Turn rechecks access.
    let mut rows = vec![go.effort.go_model_for(&key, "m").unwrap()];
    rows[0].grant_tag = None;
    go.effort.refresh_go_for(&key, rows);
    let console = TcpListener::bind("127.0.0.1:0").unwrap();
    go.effort.go_loopback(console.local_addr().unwrap().port());
    let stop = Interrupt::default();
    let result = std::thread::scope(|scope| {
        let user = stop.clone();
        let listener = &console;
        scope.spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with("GET /zen/go/v1/usage "), "{line}");
            while line != "\r\n" {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            }
            // The user presses Esc while Console checks the workspace.
            user.set();
            let _ = write!(
                &socket,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}"
            );
        });
        send_with(&go, &key, "m", &stop)
    });
    assert_eq!(result.unwrap_err(), TurnError::Interrupted);
    no_connection(&console);
}

#[test]
fn account_parent_and_child_copy_only_matching_workspace_headers() {
    for (provider, model, expected) in [
        (
            json!({"X-OpenCode-Org-Id":"test-org","Authorization":"test-other","x-ignore":"bad"}),
            json!({"x-org-id":"test-org","x-api-key":"test-other"}),
            "x-opencode-org-id: test-org\r\nx-org-id: test-org\r\n",
        ),
        (
            json!({}),
            json!({"X-Org-Id":"test-org"}),
            "x-org-id: test-org\r\n",
        ),
        (
            json!({"x-opencode-org-id":"test-org"}),
            json!({}),
            "x-opencode-org-id: test-org\r\n",
        ),
        // Model headers overlay provider headers by name, ignoring case.
        (
            json!({"x-org-id":"test-other"}),
            json!({"X-Org-Id":"test-org"}),
            "x-org-id: test-org\r\n",
        ),
    ] {
        let config = json!({"providers":{"opencode-go":{
            "headers":provider, "models":{"m":{"headers":model}}
        }}});
        let (_dir, go, key, worker) = account(u64::MAX, config, vec![sse(CHAT); 2]);
        parent_and_child(go, key);
        check_affinity(&worker.join().unwrap()[3..], "test-go-access", expected);
    }
}

#[test]
fn account_parent_and_child_omit_unadvertised_workspace_headers() {
    let config = json!({"providers":{"opencode-go":{"models":{
        "claude":{"headers":{"x-org-id":"test-org"}}
    }}}});
    let (_dir, go, key, worker) = account(u64::MAX, config, vec![sse(CHAT); 2]);
    parent_and_child(go, key);
    check_affinity(&worker.join().unwrap()[3..], "test-go-access", "");
}

#[test]
fn account_rejects_mismatched_workspace_before_parent_or_child_dispatch() {
    for (provider, model) in [
        (json!({"x-org-id":"test-other"}), json!({})),
        (
            json!({"x-org-id":"test-org"}),
            json!({"X-OpenCode-Org-Id":"test-other"}),
        ),
        (json!({}), json!({"x-org-id":null})),
    ] {
        let config = json!({"providers":{"opencode-go":{
            "headers":provider, "models":{"m":{"headers":model}}
        }}});
        let bad = ("400 Bad Request", "application/json", "{}".into());
        let (_dir, go, key, worker) = account(u64::MAX, config, vec![bad]);
        let effort = go.effort.clone();
        let mut chat = Chat::new(
            vec![Arc::new(go)],
            Box::new(Memory::default().with(GO, key)),
        );
        chat.login(GO).unwrap();
        chat.choose_headless("opencode-go::m").unwrap();
        let out = chat.submit("parent").unwrap();
        let stop = Interrupt::default();
        let rejected = |result: Result<Reply, TurnError>| {
            assert!(
                matches!(&result, Err(TurnError::Invalid(reason)) if reason.contains("organization") && !reason.contains("test-")),
                "{result:?}"
            );
        };
        rejected(out.run(&mut |_| {}, &stop));
        rejected(out.isolated(
            request("m"),
            Some(&AgentTurn::new("child".into())),
            &mut |_| {},
            &stop,
        ));
        // The next request on the listener must still be the public catalog probe.
        assert!(effort.discover_go(&stop).is_err());
        assert!(worker.join().unwrap()[3]
            .line
            .starts_with("GET /inference/go/v1/models "));
    }
}

#[test]
fn account_redirect_never_receives_the_prompt_or_grant() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect = format!(
        "307 Temporary Redirect\r\nLocation: http://{}/other",
        target.local_addr().unwrap()
    );
    let (_dir, go, key, worker) = account(
        u64::MAX,
        json!({}),
        vec![(redirect.leak(), "application/json", "{}".into())],
    );
    assert!(
        matches!(send(&go, &key, "m"), Err(TurnError::Failed(reason)) if reason.contains("307"))
    );
    assert_eq!(worker.join().unwrap().len(), 4);
    no_connection(&target);
}
