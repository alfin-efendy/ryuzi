//! The built peer serving loopback HTTP. Each test starts its own listener on
//! a free loopback port; the log goes to stderr and no file is written.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

struct Listener {
    child: Child,
    port: u16,
}

impl Listener {
    fn start(args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-peer"))
            .args(["--listen", "127.0.0.1:0"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the peer starts");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line
            .trim()
            .strip_prefix("listening http://127.0.0.1:")
            .unwrap_or_else(|| panic!("unexpected first line {line:?}"))
            .parse()
            .unwrap();
        Self { child, port }
    }

    /// Ends the server and returns its log records.
    fn log(mut self) -> Vec<Value> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let mut text = String::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        // The kill may cut the last record short; every earlier one is whole.
        let lines: Vec<&str> = text.lines().collect();
        let last = lines.len().saturating_sub(1);
        lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| match serde_json::from_str(l) {
                Ok(record) => Some(record),
                Err(_) if i == last => None,
                Err(error) => panic!("log line {i} is not JSON: {error}: {l}"),
            })
            .collect()
    }

    fn post(&self, headers: &[(&str, &str)], body: &str) -> Response {
        exchange(self.port, "POST", "/mcp", headers, body)
    }

    fn initialize(&self) -> String {
        let reply = self.post(&[], INIT);
        assert_eq!(reply.status, 200);
        reply.header("mcp-session-id").unwrap().to_owned()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    elapsed: Duration,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).expect("a JSON body")
    }
}

const INIT: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

fn call(id: u64) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"echo","arguments":{{"text":"hi"}}}}}}"#
    )
}

fn request_text(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> String {
    let mut text =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    text
}

/// One request on its own connection, read to the end.
fn exchange(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Response {
    let started = Instant::now();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(request_text(port, method, path, headers, body).as_bytes())
        .unwrap();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    parse(&raw, started.elapsed())
}

fn parse(raw: &[u8], elapsed: Duration) -> Response {
    let text = String::from_utf8_lossy(raw).into_owned();
    let (head, rest) = text.split_once("\r\n\r\n").expect("a response head");
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let chunked = headers
        .iter()
        .any(|(n, v)| n.eq_ignore_ascii_case("transfer-encoding") && v == "chunked");
    let body = if chunked {
        dechunk(rest)
    } else {
        rest.to_owned()
    };
    Response {
        status,
        headers,
        body,
        elapsed,
    }
}

fn dechunk(mut rest: &str) -> String {
    let mut body = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        body.push_str(&after[..size]);
        rest = &after[size + 2..];
    }
    body
}

/// A stream left open: requests are written, and text is read as it comes.
struct Open {
    stream: TcpStream,
    seen: String,
}

impl Open {
    fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let mut text = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/event-stream\r\n"
        );
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str("\r\n");
        let mut open = Self {
            stream,
            seen: String::new(),
        };
        open.stream.write_all(text.as_bytes()).unwrap();
        open
    }

    fn wait_for(&mut self, needle: &str) -> &str {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut buf = [0u8; 4096];
        while !self.seen.contains(needle) {
            assert!(
                Instant::now() < deadline,
                "no {needle:?} in {:?}",
                self.seen
            );
            if let Ok(n) = self.stream.read(&mut buf) {
                self.seen.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        }
        &self.seen
    }
}

#[test]
fn a_session_answers_posts_and_ends_with_delete() {
    let peer = Listener::start(&[]);
    let first = peer.post(&[], INIT);
    assert_eq!(first.status, 200);
    assert_eq!(first.header("content-type"), Some("application/json"));
    assert_eq!(first.header("mcp-session-id"), Some("mcp-peer-session-1"));
    assert_eq!(first.json()["result"]["protocolVersion"], "2025-11-25");
    let session = [("Mcp-Session-Id", "mcp-peer-session-1")];
    let note = peer.post(&session, INITIALIZED);
    assert_eq!((note.status, note.body.as_str()), (202, ""));
    let list = peer.post(&session, LIST);
    assert_eq!(list.json()["result"]["tools"][0]["name"], "echo");
    let unknown = peer.post(&[("Mcp-Session-Id", "nope")], LIST);
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.json()["error"]["code"], -32001);
    let missing = exchange(peer.port, "DELETE", "/mcp", &[], "");
    assert_eq!(missing.status, 400);
    let delete = exchange(peer.port, "DELETE", "/mcp", &session, "");
    assert_eq!(delete.status, 200);
    assert_eq!(peer.post(&session, LIST).status, 404);
    assert_eq!(
        exchange(peer.port, "GET", "/elsewhere", &[], "").status,
        404
    );
    assert_eq!(peer.post(&[], "{not json").status, 400);

    let log = peer.log();
    let kinds: Vec<&str> = log.iter().map(|r| r["type"].as_str().unwrap()).collect();
    assert_eq!(&kinds[..3], ["start", "listening", "connect"]);
    let first_request = log.iter().find(|r| r["type"] == "request").unwrap();
    assert_eq!(first_request["method"], "POST");
    assert_eq!(first_request["target"], "/mcp");
    assert_eq!(first_request["msg"]["method"], "initialize");
    let names: Vec<&str> = first_request["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h[0].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Host", "Connection", "Content-Length"]);
    let responses = log.iter().filter(|r| r["type"] == "response").count();
    let requests = log.iter().filter(|r| r["type"] == "request").count();
    assert_eq!(responses, requests);
}

#[test]
fn posts_can_answer_as_event_streams() {
    let peer = Listener::start(&["--post-response", "sse"]);
    let reply = peer.post(&[], INIT);
    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("content-type"), Some("text/event-stream"));
    assert_eq!(reply.header("mcp-session-id"), Some("mcp-peer-session-1"));
    let data = reply
        .body
        .strip_prefix("event: message\ndata: ")
        .and_then(|rest| rest.strip_suffix("\n\n"))
        .expect("one message event");
    let message: Value = serde_json::from_str(data).unwrap();
    assert_eq!(message["id"], 0);
}

#[test]
fn the_get_stream_carries_list_changed_at_the_named_call() {
    let peer = Listener::start(&[
        "--declare-list-changed",
        "--list-changed-at",
        "1",
        "--tools-after-change",
        "echo,approve",
    ]);
    let session = peer.initialize();
    let headers = [("Mcp-Session-Id", session.as_str())];
    let mut stream = Open::get(peer.port, "/mcp", &headers);
    stream.wait_for("text/event-stream");
    assert_eq!(
        peer.post(&headers, &call(2)).json()["result"]["content"][0]["text"],
        "echo: hi"
    );
    stream.wait_for("notifications/tools/list_changed");
    let tools = peer.post(&headers, LIST).json()["result"]["tools"].clone();
    assert_eq!(tools.as_array().unwrap().len(), 2);
    let delete = exchange(peer.port, "DELETE", "/mcp", &headers, "");
    assert_eq!(delete.status, 200);
    stream.wait_for("0\r\n\r\n");
    let log = peer.log();
    assert!(log
        .iter()
        .any(|r| r["type"] == "streamEnd" && r["by"] == "server"));
}

#[test]
fn without_a_get_stream_get_is_405() {
    let peer = Listener::start(&["--no-get-stream", "--no-session"]);
    let reply = peer.post(&[], INIT);
    assert_eq!(reply.header("mcp-session-id"), None);
    let get = exchange(peer.port, "GET", "/mcp", &[], "");
    assert_eq!(get.status, 405);
    assert_eq!(get.header("allow"), Some("POST, DELETE"));
}

#[test]
fn legacy_sse_sends_the_endpoint_and_answers_on_the_stream() {
    let peer = Listener::start(&[]);
    let mut stream = Open::get(peer.port, "/sse", &[]);
    stream.wait_for("event: endpoint\ndata: /messages?sessionId=legacy-1\n\n");
    let post = exchange(peer.port, "POST", "/messages?sessionId=legacy-1", &[], INIT);
    assert_eq!((post.status, post.body.as_str()), (202, "Accepted"));
    stream.wait_for(r#"event: message"#);
    stream.wait_for(r#""id":0,"result""#);
    let note = exchange(
        peer.port,
        "POST",
        "/messages?sessionId=legacy-1",
        &[],
        INITIALIZED,
    );
    assert_eq!(note.status, 202);
    let unknown = exchange(peer.port, "POST", "/messages?sessionId=legacy-9", &[], LIST);
    assert_eq!(unknown.status, 404);
}

#[test]
fn a_slow_legacy_answer_leaves_later_posts_free() {
    let peer = Listener::start(&["--fault", "1=slow:800"]);
    let mut stream = Open::get(peer.port, "/sse", &[]);
    stream.wait_for("sessionId=legacy-1");
    let target = "/messages?sessionId=legacy-1";
    let slow = exchange(peer.port, "POST", target, &[], &call(2));
    assert_eq!(slow.status, 202);
    assert!(slow.elapsed < Duration::from_millis(500));
    let list = exchange(peer.port, "POST", target, &[], &LIST.replace(":1,", ":9,"));
    assert!(list.elapsed < Duration::from_millis(500));
    let seen = stream.wait_for(r#""id":2,"result""#).to_owned();
    let list_at = seen.find(r#""id":9,"result""#).expect("the list answer");
    assert!(list_at < seen.find(r#""id":2,"result""#).unwrap());
}

#[test]
fn auth_mode_challenges_and_serves_discovery_metadata() {
    let peer = Listener::start(&["--auth"]);
    let base = format!("http://127.0.0.1:{}", peer.port);
    let challenge = peer.post(&[], INIT);
    assert_eq!(challenge.status, 401);
    assert_eq!(
        challenge.header("www-authenticate").unwrap(),
        format!(
            r#"Bearer error="invalid_token", resource_metadata="{base}/.well-known/oauth-protected-resource/mcp""#
        )
    );
    assert_eq!(exchange(peer.port, "GET", "/sse", &[], "").status, 401);
    let resource = exchange(
        peer.port,
        "GET",
        "/.well-known/oauth-protected-resource/mcp",
        &[],
        "",
    );
    assert_eq!(resource.json()["authorization_servers"][0], base);
    let server = exchange(
        peer.port,
        "GET",
        "/.well-known/oauth-authorization-server",
        &[],
        "",
    );
    assert_eq!(
        server.json()["registration_endpoint"],
        format!("{base}/register")
    );
    let other = exchange(
        peer.port,
        "GET",
        "/.well-known/openid-configuration",
        &[],
        "",
    );
    assert_eq!(other.status, 404);
    let client = exchange(
        peer.port,
        "POST",
        "/register",
        &[],
        r#"{"redirect_uris":["http://localhost/cb"]}"#,
    );
    assert_eq!(client.status, 201);
    assert_eq!(client.json()["client_id"], "mcp-peer-client");
    assert_eq!(client.json()["redirect_uris"][0], "http://localhost/cb");
    assert_eq!(
        exchange(peer.port, "POST", "/token", &[], "grant_type=x").status,
        400
    );
    let allowed = peer.post(&[("Authorization", "Bearer mcp-peer-token")], INIT);
    assert_eq!(allowed.status, 200);
}

#[test]
fn without_auth_discovery_is_not_found() {
    let peer = Listener::start(&[]);
    let resource = exchange(
        peer.port,
        "GET",
        "/.well-known/oauth-protected-resource",
        &[],
        "",
    );
    assert_eq!(resource.status, 404);
    assert_eq!(
        exchange(peer.port, "POST", "/register", &[], "{}").status,
        404
    );
}

#[test]
fn http_faults_answer_their_call() {
    let peer = Listener::start(&[
        "--fault",
        "1=status:500",
        "--fault",
        "2=expire",
        "--fault",
        "3=malformed",
        "--fault",
        "4=slow:300",
    ]);
    let session = peer.initialize();
    let headers = [("Mcp-Session-Id", session.as_str())];
    let failed = peer.post(&headers, &call(2));
    assert_eq!(
        (failed.status, failed.body.as_str()),
        (500, "mcp-peer status 500")
    );
    let expired = peer.post(&headers, &call(3));
    assert_eq!(expired.status, 404);
    assert_eq!(peer.post(&headers, LIST).status, 404);
    let session = peer.initialize();
    assert_eq!(session, "mcp-peer-session-2");
    let headers = [("Mcp-Session-Id", session.as_str())];
    let malformed = peer.post(&headers, &call(4));
    assert_eq!(malformed.status, 200);
    assert!(serde_json::from_str::<Value>(&malformed.body).is_err());
    let slow = peer.post(&headers, &call(5));
    assert!(slow.elapsed >= Duration::from_millis(300));
    assert_eq!(slow.json()["result"]["content"][0]["text"], "echo: hi");
}

#[test]
fn a_named_method_gets_its_status_with_the_status_headers() {
    let challenge = r#"Bearer error="insufficient_scope", scope="mcp:write""#;
    let header = format!("WWW-Authenticate: {challenge}");
    let peer = Listener::start(&[
        "--method-status",
        "initialize=403",
        "--status-header",
        &header,
        "--fault",
        "1=status:403",
    ]);
    let refused = peer.post(&[], INIT);
    assert_eq!(
        (refused.status, refused.body.as_str()),
        (403, "mcp-peer status 403")
    );
    assert_eq!(refused.header("www-authenticate"), Some(challenge));
    assert_eq!(refused.header("mcp-session-id"), None);
    // The refused method never reaches the peer, so its calls are not counted:
    // the first tools/call still meets fault 1, with the same header.
    let failed = peer.post(&[], &call(2));
    assert_eq!(failed.status, 403);
    assert_eq!(failed.header("www-authenticate"), Some(challenge));
    assert_eq!(
        peer.post(&[], &call(3)).json()["result"]["content"][0]["text"],
        "echo: hi"
    );
    let mut stream = Open::get(peer.port, "/sse", &[]);
    stream.wait_for("sessionId=legacy-1");
    let legacy = exchange(peer.port, "POST", "/messages?sessionId=legacy-1", &[], INIT);
    assert_eq!(legacy.status, 403);
    assert_eq!(legacy.header("www-authenticate"), Some(challenge));
    let log = peer.log();
    let statuses: Vec<u64> = log
        .iter()
        .filter(|r| r["type"] == "response")
        .filter_map(|r| r["status"].as_u64())
        .collect();
    assert_eq!(statuses, [403, 403, 200, 200, 403]);
}

#[test]
fn a_drop_fault_closes_the_connection_without_an_answer() {
    let peer = Listener::start(&["--fault", "1=drop"]);
    let session = peer.initialize();
    let mut stream = TcpStream::connect(("127.0.0.1", peer.port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let text = request_text(
        peer.port,
        "POST",
        "/mcp",
        &[("Mcp-Session-Id", &session)],
        &call(2),
    );
    stream.write_all(text.as_bytes()).unwrap();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    assert!(raw.is_empty());
    let log = peer.log();
    assert!(log.iter().any(|r| r["type"] == "dropped"));
}

#[test]
fn a_listener_outside_loopback_is_refused() {
    let output = Command::new(env!("CARGO_BIN_EXE_mcp-peer"))
        .args(["--listen", "0.0.0.0:0"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("loopback"));
}
