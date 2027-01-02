//! Print mode against the loopback MCP peer and mock provider.
mod common;
#[path = "common/mcp_peer.rs"]
mod mcp_peer;
#[path = "common/mcp_result.rs"]
mod mcp_result;

use common::mock::{tool_use_script, MockProvider};
use common::FreshDirs;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, ToSocketAddrs};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const NAME: &str = "mcp__peer__echo";
const LIFECYCLE: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-http-client-lifecycle-print.json");
const HEADERS: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-http-headers-and-helper-print.json");
const FAULTS: &str = include_str!("../../../tests/fixtures/protocols/mcp-http-faults-print.json");
const AUTH: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-http-auth-discovery-print.json");
const LIST_CHANGED: &str = include_str!(
    "../../../tests/fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json"
);
const FORBIDDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/protocols/mcp-http-server-403-print.json"
);
const SIGN_IN: &str = "These MCP servers need a sign-in before their tools can be used:\npeer\n\n\
    This Session is not interactive, so the sign-in cannot run here. If the user's request depends \
    on one of these servers, or they ask about it, tell them that the server needs a sign-in and \
    that its tools are unavailable until then. Otherwise carry on with the request and do not \
    mention these servers. Never ask the user for authorization codes, tokens or callback addresses.";

struct Peer(Child);

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Run {
    requests: Vec<Value>,
    /// Every record of the peer's log.
    log: Vec<Value>,
    records: Vec<Value>,
    bodies: Vec<Value>,
    port: String,
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn launch(case: &Value, allowed: bool) -> Run {
    let dirs = FreshDirs::new();
    let root = dirs.harness();
    let log = root.join("peer.jsonl");
    let args = case["peerArgs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().unwrap());
    let mut peer = Peer(
        Command::new(mcp_peer::peer())
            .args(["--listen", "127.0.0.1:0", "--log"])
            .arg(&log)
            .args(["--name", "peer-server"])
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut banner = String::new();
    BufReader::new(peer.0.stdout.take().unwrap())
        .read_line(&mut banner)
        .unwrap();
    let port = banner
        .trim()
        .strip_prefix("listening http://127.0.0.1:")
        .unwrap()
        .to_owned();
    let mut run = print(&dirs, case, allowed, port);
    drop(peer);
    run.log = lines(&fs::read_to_string(log).unwrap());
    run.requests = run
        .log
        .iter()
        .filter(|r| r["type"] == "request")
        .cloned()
        .collect();
    assert!(!run.requests.iter().any(|r| r["method"] == "DELETE"));
    run
}

fn print(dirs: &FreshDirs, case: &Value, allowed: bool, port: String) -> Run {
    let root = dirs.harness();
    let config = case.get("config").cloned().unwrap_or_else(|| {
        json!({
            "mcpServers":{"peer":{"type":"http","url":"http://127.0.0.1:{peerPort}/mcp"}}
        })
    });
    let path = root.join("config.json");
    fs::write(&path, format!("{config:#}\n").replace("{peerPort}", &port)).unwrap();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    fs::write(
        dirs.dir("config").join(".ryuzi.json"),
        json!({"projects":{key:{"hasTrustDialogAccepted":true}}}).to_string(),
    )
    .unwrap();

    let mut queue = Vec::new();
    let calls = case["toolUses"].as_u64().unwrap_or(1);
    for n in 1..=calls {
        let file = root.join(format!("queue-{n}.sse"));
        let id = format!("toolu_c11_{n:06}");
        fs::write(
            &file,
            tool_use_script(
                &format!("msg_{id}"),
                &id,
                NAME,
                &json!({"text":format!("hello {n}")}).to_string(),
            ),
        )
        .unwrap();
        queue.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(root, &queue.iter().map(String::as_str).collect::<Vec<_>>());
    let mut command = dirs.command(&[
        "-p",
        "Use the peer.",
        "--mcp-config",
        path.to_str().unwrap(),
        "--output-format",
        "stream-json",
        "--verbose",
    ]);
    match case["rules"].as_array() {
        Some(rules) => command.args(rules.iter().map(|rule| rule.as_str().unwrap())),
        None if allowed => command.args(["--allowedTools", NAME]),
        None => &mut command,
    };
    if let Some(settings) = case.get("settings") {
        fs::write(
            dirs.dir("config").join("settings.json"),
            settings.to_string(),
        )
        .unwrap();
    }
    let output = command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
        .env("C11_PEER_PORT", &port)
        .env("C11_HEADER", "from-env-1")
        .stdin(common::stdin_for(b""))
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for value in [
        "mcp-peer-token",
        "from-env-1",
        "static-1",
        "fallback-1",
        "failure-marker",
    ] {
        assert!(!stdout.contains(value) && !stderr.contains(value));
    }
    assert_eq!(stderr, "");
    assert!(output.status.success());
    let records = lines(&stdout);
    assert_eq!(records[0]["type"], "system");
    assert_eq!(records[0]["subtype"], "init");
    assert_eq!(records.last().unwrap()["subtype"], "success");
    assert_eq!(records.last().unwrap()["is_error"], false);
    assert_eq!(records[2]["subtype"] == "permission_denied", !allowed);
    let bodies: Vec<Value> = mock
        .finish()
        .iter()
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect();
    assert_eq!(bodies.len(), calls as usize + 1);
    assert!(!bodies
        .iter()
        .any(|b| b.to_string().contains("failure-marker")));
    Run {
        requests: Vec::new(),
        log: Vec::new(),
        records,
        bodies,
        port,
    }
}

fn recorded_body(exchange: &Value) -> String {
    exchange["body"].as_str().unwrap_or_default()
        .replace(r#""name":"claude-code","title":"Claude Code","version":"2.1.337","description":"{productDescription}","websiteUrl":"{productUrl}""#,
            concat!(r#""name":"ryuzi","title":"Ryuzi","version":""#, env!("CARGO_PKG_VERSION"), r#"","description":"A coding agent that works in your terminal.""#))
        .replace("claudecode/toolUseId", "ryuzi/toolUseId")
}

impl Run {
    fn result(&self, n: usize) -> &Value {
        &self.bodies[n]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|m| m["content"][0]["type"] == "tool_result")
            .unwrap()["content"][0]
    }

    fn reconnect_notice(&self, faults: &Value) {
        let notice = faults["cases"][1]["expect"]["providerRequests"]
            .as_str()
            .unwrap()
            .split_once(": '")
            .unwrap()
            .1
            .strip_suffix('\'')
            .unwrap()
            .replace("\\n", "\n");
        assert_eq!(self.bodies.len(), 3);
        assert!(!self.bodies[0].to_string().contains("still connecting"));
        for body in &self.bodies[1..] {
            let messages = body["messages"].as_array().unwrap();
            let first = messages
                .iter()
                .position(|m| m["content"][0]["tool_use_id"] == "toolu_c11_000001")
                .unwrap();
            assert_eq!(messages[first]["content"][0], *self.result(1));
            let update = &messages[first + 1];
            assert_eq!(update["role"], "system");
            let content = &update["content"];
            assert_eq!(
                content.as_str().or_else(|| content[0]["text"].as_str()),
                Some(notice.as_str())
            );
            assert_eq!(body.to_string().matches("still connecting").count(), 1);
        }
    }

    fn requests_through(&self, count: usize) {
        let methods = [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "",
            "tools/list",
            "tools/call",
        ];
        assert_eq!(self.requests.len(), count);
        for (request, method) in self.requests.iter().zip(&methods[..count]) {
            assert_eq!(request["target"], "/mcp");
            assert_eq!(
                request["method"],
                if method.is_empty() { "GET" } else { "POST" }
            );
            assert_eq!(
                request["msg"]["method"].as_str().unwrap_or_default(),
                *method
            );
        }
    }

    fn connected(&self) {
        assert!(!self.bodies[0].to_string().contains("need a sign-in"));
        let init = &self.records[0];
        assert_eq!(
            init["mcp_servers"],
            json!([{"name":"peer","status":"connected","source":"dynamic"}])
        );
        assert_eq!(init["tools"].as_array().unwrap().last().unwrap(), NAME);
        let first = &self.bodies[0];
        let content = &first["messages"][1]["content"];
        assert_eq!(first["messages"][1]["role"], "system");
        let text = content
            .as_str()
            .or_else(|| content[0]["text"].as_str())
            .unwrap();
        assert!(text.ends_with(&format!("{}\n{NAME}", common::ANNOUNCEMENT)));
        assert!(!first["tools"].to_string().contains(NAME));
    }

    fn lifecycle_requests(&self, requests: &[Value], stateless: bool, extra: &[Value]) {
        let fixture: Value = serde_json::from_str(LIFECYCLE).unwrap();
        let wire = fixture["wire"]["exchanges"].as_array().unwrap();
        for (r, expected) in requests.iter().zip(&wire[..requests.len()]) {
            assert_eq!(
                r["conn"],
                if stateless {
                    json!(1)
                } else {
                    expected["conn"].clone()
                }
            );
            assert_eq!(
                format!(
                    "{} {}",
                    r["method"].as_str().unwrap(),
                    r["target"].as_str().unwrap()
                ),
                expected["request"]
            );
            let body = recorded_body(expected);
            assert_eq!(r["bodyUtf8"], body);
            let mut headers = Vec::new();
            for line in expected["headers"].as_array().unwrap().iter().chain(extra) {
                let (name, value) = line.as_str().unwrap().split_once(": ").unwrap();
                let value = match name {
                    "mcp-session-id" if stateless => continue,
                    "User-Agent" => format!("ryuzi/{}", env!("CARGO_PKG_VERSION")),
                    "Content-Length" => body.len().to_string(),
                    _ => value.replace("{peerPort}", &self.port),
                };
                headers.push((name, value));
            }
            // Only merge configured headers. Keep the recording's exact order otherwise.
            if !extra.is_empty() {
                headers.sort_by_key(|(name, _)| match *name {
                    "Connection" => (1, ""),
                    "Host" => (2, ""),
                    "Content-Length" => (3, ""),
                    _ => (0, *name),
                });
            }
            assert!(
                r["headers"] == json!(headers),
                "request {} headers",
                r["seq"]
            );
        }
    }

    fn lifecycle(&self, stateless: bool, extra: &[Value]) {
        self.connected();
        let fixture: Value = serde_json::from_str(LIFECYCLE).unwrap();
        let denied = self.records[2]["subtype"] == "permission_denied";
        assert_eq!(self.requests.len(), if denied { 5 } else { 6 });
        self.lifecycle_requests(&self.requests, stateless, extra);
        if denied {
            assert_eq!(self.records[2]["tool_name"], NAME);
            assert_eq!(self.records[2]["tool_use_id"], "toolu_c11_000001");
            assert_eq!(self.result(1)["is_error"], true);
            assert!(self.result(1)["content"]
                .as_str()
                .unwrap()
                .contains("Ryuzi requested permissions"));
        } else {
            assert_eq!(
                self.records[1]["tool_use_meta"],
                fixture["cases"][0]["expect"]["assistantToolUseMeta"]
            );
            assert_eq!(
                self.records[2]["tool_result_meta"],
                fixture["cases"][0]["expect"]["userRecord"]["tool_result_meta"]
            );
            assert_eq!(self.result(1)["content"], "echo: hello 1");
            assert_eq!(
                self.records[2]["tool_use_result"],
                fixture["cases"][0]["expect"]["userRecord"]["tool_use_result"]
            );
        }
    }
}

#[test]
fn allowed() {
    launch(&json!({}), true).lifecycle(false, &[]);
}

#[test]
fn no_rule() {
    let run = launch(&json!({}), false);
    run.lifecycle(false, &[]);
    assert_eq!(run.records[2]["subtype"], "permission_denied");
}

/// Measurement server-rules, case a-bare: a rule for the whole server allows as the exact
/// name does.
#[test]
fn server_allow_rule() {
    launch(&json!({"rules":["--allowedTools","mcp__peer"]}), true).lifecycle(false, &[]);
}

/// Measurement server-rules, case d-bare: a deny rule for the server comes before an allow
/// rule for its tool, and the tool is unknown.
#[test]
fn server_deny_rule() {
    let rules = ["--allowedTools", NAME, "--disallowedTools", "mcp__peer__*"];
    let run = launch(&json!({"rules":rules}), true);
    assert!(!run.records[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool.as_str().unwrap().starts_with("mcp__peer__")));
    assert_eq!(run.result(1)["is_error"], true);
    assert_eq!(
        run.result(1)["content"],
        format!("<tool_use_error>Error: No such tool available: {NAME}</tool_use_error>")
    );
    run.requests_through(5);
}

/// Measurement server-rules, case k-bare-settings: an ask rule for the server comes before an
/// allow rule for its tool.
#[test]
fn server_ask_rule() {
    let run = launch(
        &json!({
            "rules":["--allowedTools",NAME],
            "settings":{"permissions":{"ask":["mcp__peer"]}}
        }),
        false,
    );
    run.lifecycle(false, &[]);
    assert_eq!(
        run.result(1)["content"],
        format!("Ryuzi requested permissions to use {NAME}, but you haven't granted it yet.")
    );
}

#[test]
fn stateless() {
    launch(
        &json!({"peerArgs":["--no-session","--no-get-stream"]}),
        true,
    )
    .lifecycle(true, &[]);
}

#[test]
fn mcp_sse_legacy_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/protocols/mcp-sse-legacy-print.json"
    ))
    .unwrap();
    let run = launch(&f["peer"], true);
    run.connected();
    let kinds: Vec<_> = run
        .records
        .iter()
        .map(|record| {
            let kind = record["type"].as_str().unwrap();
            record["subtype"]
                .as_str()
                .map_or_else(|| kind.to_owned(), |subtype| format!("{kind}/{subtype}"))
        })
        .collect();
    assert_eq!(json!(kinds), f["expected"]["records"]);
    assert_eq!(run.bodies.len(), 2);
    assert_eq!(roles(&run.bodies[0]), ["user", "system"]);
    assert_eq!(
        roles(&run.bodies[1]),
        ["user", "system", "assistant", "user"]
    );
    assert_eq!(run.bodies[0]["tools"], run.bodies[1]["tools"]);
    let expected = &f["expected"];
    assert_eq!(run.result(1)["content"], expected["toolResult"][0]["text"]);
    assert_eq!(run.records[2]["tool_use_result"], expected["toolResult"]);
    for (key, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&run.records.last().unwrap()[key], value);
    }
    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    let wire = f["wire"]["exchanges"].as_array().unwrap();
    assert_eq!(run.requests.len(), wire.len());
    for (i, (actual, exchange)) in run.requests.iter().zip(wire).enumerate() {
        let body = if i == 1 {
            recorded_body(&lifecycle["wire"]["exchanges"][1])
        } else {
            recorded_body(exchange)
        };
        assert_eq!(actual["conn"], exchange["conn"]);
        assert_eq!(actual["bodyUtf8"], body);
        let (method, path) = exchange["request"]
            .as_str()
            .unwrap()
            .split_once(' ')
            .unwrap();
        assert_eq!(actual["method"], method);
        assert_eq!(actual["target"], path);
        let mut headers = Vec::new();
        for line in wire[i.min(2)]["headers"].as_array().unwrap() {
            let (key, value) = line.as_str().unwrap().split_once(": ").unwrap();
            let value = match key {
                "User-Agent" => format!("ryuzi/{}", env!("CARGO_PKG_VERSION")),
                "Content-Length" => body.len().to_string(),
                _ => value.replace("{peerPort}", &run.port),
            };
            headers.push((key, value));
        }
        assert_eq!(actual["headers"], json!(headers));
    }
}

fn recorded_print(f: &Value, port: u16) -> Vec<Value> {
    let (requests, _) = recorded_run(f, port);
    requests.into_iter().map(|(_, body)| body).collect()
}

/// As [`recorded_print`], each request with its path, and with the run's folders kept for the
/// test to read what the run saved.
fn recorded_run(f: &Value, port: u16) -> (Vec<(String, Value)>, FreshDirs) {
    let dirs = FreshDirs::new();
    let root = dirs.harness();
    let config = f["peer"]["config"]
        .to_string()
        .replace("{peerPort}", &port.to_string());
    fs::write(dirs.workspace.join("mcp-config.json"), config).unwrap();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    fs::write(
        dirs.dir("config").join(".ryuzi.json"),
        json!({"projects":{key:{"hasTrustDialogAccepted":true}}}).to_string(),
    )
    .unwrap();
    let mut queue = Vec::new();
    for item in f["provider"]["scripts"].as_array().unwrap() {
        let file = root.join(format!("queue-{}.sse", queue.len()));
        let id = item["messageId"].as_str().unwrap();
        let script = match item["tool"].as_str() {
            Some(tool) => tool_use_script(
                id,
                item["id"].as_str().unwrap(),
                tool,
                &item["input"].to_string(),
            ),
            None => common::mock::text_script(id, item["text"].as_str().unwrap()),
        };
        fs::write(&file, script).unwrap();
        queue.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(root, &queue.iter().map(String::as_str).collect::<Vec<_>>());
    let argv: Vec<String> = serde_json::from_value(f["argv"].clone()).unwrap();
    let output = dirs
        .command(&argv)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .envs(
            f["environment"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, value)| (name, value.as_str().unwrap())),
        )
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let expected = &f["expected"];
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        expected["stderrUtf8"]
    );
    assert_eq!(json!(output.status.code()), expected["exitCode"]);
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    for (key, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&result[key], value, "{key}");
    }
    let requests = mock.finish();
    assert_eq!(json!(requests.len()), expected["providerRequests"]);
    let requests = requests
        .iter()
        .map(|r| {
            let body = serde_json::from_str(r["bodyUtf8"].str()).unwrap();
            (r["path"].str().to_owned(), body)
        })
        .collect();
    (requests, dirs)
}

fn accept_peer(listener: &TcpListener) -> BufReader<std::net::TcpStream> {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                return BufReader::new(stream);
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock && start.elapsed().as_secs() < 15 =>
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("accept: {e}"),
        }
    }
}

fn read_request(peer: &mut impl BufRead) -> (Vec<String>, String) {
    let head: Vec<_> = peer
        .lines()
        .map(Result::unwrap)
        .take_while(|s| !s.is_empty())
        .collect();
    let len = head
        .iter()
        .find_map(|s| s.strip_prefix("Content-Length: "))
        .unwrap_or("0");
    let mut body = vec![0; len.parse().unwrap()];
    peer.read_exact(&mut body).unwrap();
    (head, String::from_utf8(body).unwrap())
}

#[test]
fn mcp_http_stateless_tool_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/protocols/mcp-http-stateless-tool-print.json"
    ))
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let wire: Value = serde_json::from_str(LIFECYCLE).unwrap();
        let mut peer = accept_peer(&listener);
        for (i, exchange) in wire["wire"]["exchanges"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let (head, body) = read_request(&mut peer);
            let wanted = recorded_body(exchange)
                .replace("toolu_c11_000001", "toolu_m2_ht_1")
                .replace("hello 1", "hi")
                .replace("\"echo\"", "\"hecho\"");
            assert_eq!(body, wanted);
            let mut headers = vec![format!(
                "{} HTTP/1.1",
                exchange["request"].as_str().unwrap()
            )];
            for line in exchange["headers"].as_array().unwrap() {
                let line = line.as_str().unwrap();
                headers.push(match line.split_once(':').unwrap().0 {
                    "mcp-session-id" => continue,
                    "Content-Length" => format!("Content-Length: {}", wanted.len()),
                    "User-Agent" => format!("User-Agent: ryuzi/{}", env!("CARGO_PKG_VERSION")),
                    _ => line.replace("{peerPort}", &port.to_string()),
                });
            }
            assert_eq!(head, headers);
            let (status, reply) = match i {
                0 | 1 => {
                    let response = exchange["response"].as_str().unwrap();
                    ("200 OK", &response[response.find('{').unwrap()..])
                }
                2 => ("202 Accepted", ""),
                3 => ("405 Method Not Allowed", ""),
                4 => (
                    "200 OK",
                    r#"{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"hecho","description":"Echo given text","inputSchema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}}]}}"#,
                ),
                5 => (
                    "200 OK",
                    r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"HECHO:hi"}]}}"#,
                ),
                _ => unreachable!(),
            };
            write!(peer.get_mut(), "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}", reply.len()).unwrap();
        }
    });
    let requests = recorded_print(&f, port);
    server.join().unwrap();
    let system = message_text(&requests[0]["messages"][1]);
    assert!(system.ends_with("mcp__hprobe__hecho"));
    assert_eq!(requests[1]["messages"][1]["content"], system);
    assert_eq!(roles(&requests[1]), ["user", "system", "assistant", "user"]);
    let messages = &requests[1]["messages"];
    let call = &f["provider"]["scripts"][0];
    assert_eq!(messages[2]["content"][0]["name"], call["tool"]);
    assert_eq!(messages[2]["content"][0]["input"], call["input"]);
    let result = &messages[3]["content"][0];
    let recorded = &f["expected"]["secondRequestToolResult"];
    assert_eq!(result["type"], recorded["type"]);
    assert_eq!(result["tool_use_id"], recorded["tool_use_id"]);
    assert_eq!(result["content"], recorded["content"][0]["text"]);
}

/// Serves one tool of a Streamable HTTP server, which answers its call with `result`, through
/// the recorded handshake of the lifecycle fixture, as mcp_http_stateless_tool_print does: the
/// server's port and its thread.
fn tool_server(tool: &str, result: Value) -> (u16, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let tool = tool.to_owned();
    let server = std::thread::spawn(move || {
        let wire: Value = serde_json::from_str(LIFECYCLE).unwrap();
        let mut peer = accept_peer(&listener);
        for (i, exchange) in wire["wire"]["exchanges"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let (head, body) = read_request(&mut peer);
            let mut headers = vec![format!(
                "{} HTTP/1.1",
                exchange["request"].as_str().unwrap()
            )];
            for line in exchange["headers"].as_array().unwrap() {
                let line = line.as_str().unwrap();
                headers.push(match line.split_once(':').unwrap().0 {
                    "mcp-session-id" => continue,
                    "Content-Length" => format!("Content-Length: {}", body.len()),
                    "User-Agent" => format!("User-Agent: ryuzi/{}", env!("CARGO_PKG_VERSION")),
                    _ => line.replace("{peerPort}", &port.to_string()),
                });
            }
            assert_eq!(head, headers);
            let reply = |value: Value| value.to_string();
            let (status, reply) = match i {
                0 | 1 => {
                    let response = exchange["response"].as_str().unwrap();
                    ("200 OK", response[response.find('{').unwrap()..].to_owned())
                }
                2 => ("202 Accepted", String::new()),
                3 => ("405 Method Not Allowed", String::new()),
                4 => (
                    "200 OK",
                    reply(json!({"jsonrpc":"2.0","id":1,"result":{"tools":[
                    {"name":tool,"description":"Return a result.",
                     "inputSchema":{"type":"object","properties":{}}}]}})),
                ),
                5 => {
                    let call: Value = serde_json::from_str(&body).unwrap();
                    assert_eq!(call["params"]["name"], tool);
                    (
                        "200 OK",
                        reply(json!({"jsonrpc":"2.0","id":2,"result":result})),
                    )
                }
                _ => unreachable!(),
            };
            write!(peer.get_mut(), "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}", reply.len()).unwrap();
        }
    });
    (port, server)
}

/// A run whose Model calls the tool of a [`tool_server`] once, as `case` records it.
fn tool_run(case: &Value, tool: &str, id: &str, input: &Value, requests: usize) -> Value {
    json!({
        "peer": {"config": {"mcpServers": {"probe": {"type": "http", "url": "http://127.0.0.1:{peerPort}/mcp"}}}},
        "provider": {"scripts": [
            {"messageId": "msg_http_1", "tool": format!("mcp__probe__{tool}"), "id": id, "input": input},
            {"messageId": "msg_http_2", "text": "Done."}]},
        "argv": case["argv"],
        "environment": case["environment"],
        "expected": {"stderrUtf8": "", "exitCode": 0, "providerRequests": requests,
            "result": {"subtype": "success", "is_error": false, "result": "Done."}}
    })
}

/// The large results of a Streamable HTTP server reach the Model as a stdio server's do
/// (fixtures/protocols/mcp-result-limit-print.json, mcp-result-forms-print.json and
/// mcp-result-image-print.json, every case whose transport is http; `common/mcp.rs` runs the
/// stdio ones): `names` are those of one group.
fn http_results(names: &[&str]) {
    for case in mcp_result::named("http", names) {
        let (tool, id) = (mcp_result::tool(&case), mcp_result::id(&case));
        let (port, server) = tool_server(tool, mcp_result::answer(&case));
        let requests = case["requestsInOrder"].as_array().unwrap().len();
        let fixture = tool_run(&case, tool, &id, &case["peerCall"]["input"], requests);
        let (requests, dirs) = recorded_run(&fixture, port);
        server.join().unwrap();
        mcp_result::check(&case, &requests, dirs.dir("config"));
    }
}

const HTTP_LIMIT: [&str; 5] = ["d-small", "d-ask", "d-huge", "d-count-at", "d-count-over"];
const HTTP_FORMS: [&str; 2] = ["d-two", "d-error"];
const HTTP_PICTURE: [&str; 2] = ["i-http-default", "g-image-http"];

#[test]
fn mcp_http_result_at_the_limit_print() {
    http_results(&HTTP_LIMIT);
}

#[test]
fn mcp_http_result_of_two_texts_and_an_error_print() {
    http_results(&HTTP_FORMS);
}

#[test]
fn mcp_http_result_with_a_picture_and_the_limit_print() {
    http_results(&HTTP_PICTURE);
}

/// Every case of the three fixtures from a Streamable HTTP server is one of the groups above.
#[test]
fn mcp_http_result_groups_hold_every_recorded_case() {
    let cases = mcp_result::cases("http");
    let mut recorded: Vec<_> = cases.iter().map(|c| c["name"].as_str().unwrap()).collect();
    recorded.sort_unstable();
    let mut tested = [&HTTP_LIMIT[..], &HTTP_FORMS, &HTTP_PICTURE].concat();
    tested.sort_unstable();
    assert_eq!(tested, recorded);
}

/// fixtures/protocols/mcp-image-result-blocks-print.json, case f: the result of case b from a
/// Streamable HTTP server reaches the Model as it does from a stdio one: the picture, the note
/// that names its saved file, the text, in the server's order.
#[test]
fn mcp_http_image_result_print() {
    use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
    let all: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/protocols/mcp-image-result-blocks-print.json"
    ))
    .unwrap();
    let case = all["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "f")
        .unwrap()
        .clone();
    let (tool, id) = (
        case["tool"].as_str().unwrap(),
        case["toolUseId"].as_str().unwrap(),
    );
    let (port, server) = tool_server(tool, case["peerResult"].clone());
    let (requests, _dirs) = recorded_run(&tool_run(&case, tool, id, &json!({}), 2), port);
    server.join().unwrap();
    let sent = requests[1].1["messages"][3]["content"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["tool_use_id"] == id)
        .unwrap();
    let blocks = sent["content"]
        .as_array()
        .unwrap_or_else(|| panic!("{sent}"));
    let recorded = case["expect"]["secondRequestToolResult"]["content"]
        .as_array()
        .unwrap();
    assert_eq!(blocks.len(), recorded.len(), "{sent}");
    assert_eq!(blocks[0], recorded[0]);
    assert_eq!(blocks[2], recorded[2]);
    let note = blocks[1]["text"].as_str().unwrap();
    let path = note
        .strip_prefix("[Image: source: ")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap();
    assert!(
        path.contains("mcp-probe-blob-") && path.ends_with(".png"),
        "{note}"
    );
    // The saved file holds the bytes the server sent.
    assert_eq!(
        fs::read(path).unwrap(),
        STANDARD
            .decode(case["peerResult"]["content"][0]["data"].as_str().unwrap())
            .unwrap()
    );
    // The picture sent is the one the server sent, which is small enough to go as it is.
    assert_eq!(
        blocks[0]["source"]["data"],
        case["peerResult"]["content"][0]["data"]
    );
    assert!(STANDARD
        .decode(blocks[0]["source"]["data"].as_str().unwrap())
        .is_ok());
}

fn headers(index: usize) {
    let cases: Value = serde_json::from_str(HEADERS).unwrap();
    let case = &cases["cases"][index];
    launch(case, true).lifecycle(
        false,
        case["expect"]["headersOnEveryRequest"].as_array().unwrap(),
    );
}

fn retry_count(dirs: &FreshDirs) -> usize {
    dirs.entries("temp")
        .iter()
        .filter(|p| p.ends_with(".log"))
        .filter(|p| {
            fs::read_to_string(dirs.dir("temp").join(p))
                .unwrap_or_default()
                .contains("Retry attempt")
        })
        .count()
}

fn retry_print(
    f: &Value,
    config: &Value,
    scripts: &[Value],
    proxy: u16,
    expected_counts: &[usize],
) -> Run {
    let dirs = FreshDirs::new();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    fs::write(
        dirs.dir("config").join(".ryuzi.json"),
        json!({"projects":{key:{"hasTrustDialogAccepted":true}}}).to_string(),
    )
    .unwrap();
    fs::write(dirs.workspace.join("mcp.json"), config.to_string()).unwrap();
    let host = if f["comparatorEnvironment"]["NO_PROXY"] == "localhost" {
        "localhost"
    } else {
        "127.0.0.1"
    };
    let listener = TcpListener::bind((host, 0)).unwrap();
    let mut argv: Vec<String> = serde_json::from_value(f["argv"].clone()).unwrap();
    argv[3] = "./mcp.json".into();
    // The comparator's debug-file option isn't available here.
    if let Some(i) = argv.iter().position(|arg| arg == "--debug-file") {
        argv.drain(i..i + 2);
    }
    let mut command = dirs.command(&argv);
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY"] {
        if let Some(value) = f["comparatorEnvironment"][key].as_str() {
            command.env(key, value.replace("{proxyPort}", &proxy.to_string()));
        }
    }
    let mut child = Peer(
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env(
                "ANTHROPIC_BASE_URL",
                format!("http://{host}:{}", listener.local_addr().unwrap().port()),
            )
            .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut bodies = Vec::new();
    let mut counts = Vec::new();
    for item in scripts {
        let mut socket = accept_peer(&listener);
        let (head, body) = read_request(&mut socket);
        // Ryuzi's Messages endpoint omits the comparator's beta query.
        assert_eq!(head[0], "POST /v1/messages HTTP/1.1");
        bodies.push(serde_json::from_str(&body).unwrap());
        counts.push(retry_count(&dirs));
        let id = item["id"].as_str().unwrap();
        let call = &item["tool_use"];
        let script = if let Some(name) = call["name"].as_str() {
            tool_use_script(
                id,
                call["id"].as_str().unwrap(),
                name,
                &call["input"].to_string(),
            )
        } else {
            common::mock::text_script(id, item["text"].as_str().unwrap())
        };
        let script = script.replace("{{model}}", "claude-opus-5-5");
        // Synchronize with the observed event, not a machine-specific delay.
        if let Some(ms) = item["hold"].as_u64() {
            std::thread::sleep(Duration::from_millis(ms));
        }
        let target = match item["delayMs"].as_u64() {
            Some(2000) => 2,
            Some(1251) => 1,
            Some(_) => 3,
            None => 0,
        };
        let start = Instant::now();
        while retry_count(&dirs) < target && start.elapsed().as_secs() < 25 {
            std::thread::sleep(Duration::from_millis(20));
        }
        write!(socket.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{script}", script.len()).unwrap();
    }
    let mut stdout = String::new();
    child
        .0
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut stdout)
        .unwrap();
    assert_eq!(child.0.wait().unwrap().code(), Some(0));
    assert_eq!(child.0.stderr.take().unwrap().read(&mut [0]).unwrap(), 0);
    let records = lines(&stdout);
    let journal = dirs
        .entries("config")
        .into_iter()
        .find(|p| p.ends_with(".jsonl"))
        .unwrap();
    let log = lines(&fs::read_to_string(dirs.dir("config").join(journal)).unwrap());
    counts.push(retry_count(&dirs));
    assert_eq!(counts, expected_counts);
    for file in dirs.entries("config") {
        assert!(
            !file.ends_with(".credentials.json") && !file.ends_with("mcp-needs-auth-cache.json")
        );
    }
    Run {
        bodies,
        records,
        log,
        requests: vec![],
        port: proxy.to_string(),
    }
}

fn check_failed(
    run: &Run,
    scripts: &[Value],
    result: &Value,
    notice: &str,
    failure: Option<&Value>,
) {
    let faults: Value = serde_json::from_str(FAULTS).unwrap();
    let expected = &faults["cases"][0]["expect"];
    assert_eq!(
        run.records[0]["mcp_servers"],
        expected["init"]["mcp_servers"]
    );
    assert!(!run.records[0]["tools"].to_string().contains(NAME));
    let kinds: Vec<_> = run
        .records
        .iter()
        .map(|r| {
            let kind = r["type"].as_str().unwrap();
            r["subtype"]
                .as_str()
                .map_or(kind.to_owned(), |s| format!("{kind}/{s}"))
        })
        .collect();
    let wanted = if scripts.len() == 1 {
        json!(["system/init", "assistant", "result/success"])
    } else {
        expected["records"].clone()
    };
    assert_eq!(json!(kinds), wanted);
    for (key, value) in result.as_object().unwrap() {
        assert_eq!(&run.records.last().unwrap()[key], value);
    }
    assert_eq!(roles(&run.bodies[0]), ["user", "system"]);
    for body in &run.bodies {
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["tools"], run.bodies[0]["tools"]);
        assert!(!body["tools"].to_string().contains(NAME));
        let env = message_text(&body["messages"][1]);
        assert!(env.contains(notice));
        assert!(!env.contains(NAME));
    }
    if scripts.len() == 2 {
        let call = &scripts[0]["tool_use"];
        let messages = &run.bodies[1]["messages"];
        assert_eq!(
            roles(&run.bodies[1]),
            ["user", "system", "assistant", "user"]
        );
        for key in ["name", "id", "input"] {
            assert_eq!(messages[2]["content"][0][key], call[key]);
            assert_eq!(run.records[1]["message"]["content"][0][key], call[key]);
        }
        let failure = failure.unwrap_or(expected);
        let mut block = failure["toolResult"].clone();
        block["content"] = json!(block["content"]
            .as_str()
            .unwrap()
            .replace("Claude Code", "Ryuzi"));
        block["tool_use_id"] = call["id"].clone();
        assert_eq!(run.records[2]["message"]["content"][0], block);
        assert_eq!(
            run.records[2]["tool_use_result"],
            failure["tool_use_result"]
                .as_str()
                .unwrap()
                .replace("Claude Code", "Ryuzi")
        );
        assert!(run.records[2].get("tool_result_meta").is_none());
        let journal = run
            .log
            .iter()
            .map(|r| &r["message"]["content"][0])
            .find(|b| b["tool_use_id"] == call["id"])
            .unwrap();
        assert_eq!(journal["outcome"], "not-run");
        for key in ["type", "content"] {
            assert_eq!(journal[key], block[key]);
        }
        block["cache_control"] = json!({"type":"ephemeral"});
        assert_eq!(run.result(1), &block);
    }
}

#[test]
fn mcp_http_refused_retries_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/protocols/mcp-http-refused-retries-print.json"
    ))
    .unwrap();
    let replay = |case: &Value| {
        let (port, _client, _server) = common::refused_port::held();
        let config = f["cases"][0]["config"]
            .to_string()
            .replace("{refusedPort}", &port.to_string());
        let scripts = f["provider"]["scripts"][case["name"].as_str().unwrap()]
            .as_array()
            .unwrap();
        let counts: &[_] = match case["name"].as_str().unwrap() {
            "refused-no-tool" => &[0, 3],
            "refused-tool-early" => &[0, 1, 3],
            _ => &[0, 2, 3],
        };
        let run = retry_print(
            &f,
            &serde_json::from_str(&config).unwrap(),
            scripts,
            port,
            counts,
        );
        check_failed(
            &run,
            scripts,
            &case["expect"]["result"],
            r#"peer (ECONNREFUSED): "ECONNREFUSED: Unable to connect. Is the computer able to access the url?""#,
            None,
        );
        assert!(
            common::refused_port::refused(port),
            "port {port} after the run"
        );
        for body in &run.bodies {
            assert!(body["messages"][0].to_string().contains("MCP_RETRY_PROMPT"));
        }
    };
    std::thread::scope(|scope| {
        for case in f["cases"].as_array().unwrap() {
            scope.spawn(|| replay(case));
        }
    });
}

type Exchange = (Vec<String>, String);

fn with_proxy<T>(response: &'static str, run: impl FnOnce(u16) -> T) -> (T, Vec<Exchange>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let (stop, done) = std::sync::mpsc::channel::<()>();
    let log = std::thread::spawn(move || {
        let mut log = Vec::new();
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let mut peer = BufReader::new(stream);
                    log.push(read_request(&mut peer));
                    peer.get_mut().write_all(response.as_bytes()).unwrap();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if done.recv_timeout(Duration::from_millis(5))
                        != Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    {
                        return log;
                    }
                }
                Err(e) => panic!("{e}"),
            }
        }
    });
    let result = run(port);
    drop(stop);
    (result, log.join().unwrap())
}

#[test]
fn mcp_http_proxy_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/protocols/mcp-http-proxy-print.json"
    ))
    .unwrap();
    let cases = f["cases"].as_array().unwrap();
    for (i, case) in cases.iter().enumerate() {
        let dirs = FreshDirs::new();
        let root = dirs.harness();
        let log = root.join("proxy-peer.jsonl");
        let key = dirs.workspace.to_string_lossy().replace('\\', "/");
        fs::write(
            dirs.dir("config").join(".ryuzi.json"),
            json!({"projects":{key:{"hasTrustDialogAccepted":true}}}).to_string(),
        )
        .unwrap();
        let mut peer = Peer(
            Command::new(mcp_peer::peer())
                .args(["--listen", "127.0.0.1:0", "--log"])
                .arg(&log)
                .args(["--name", "peer-server"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut banner = String::new();
        BufReader::new(peer.0.stdout.take().unwrap())
            .read_line(&mut banner)
            .unwrap();
        let url = banner.trim().strip_prefix("listening ").unwrap();
        let port = url.rsplit_once(':').unwrap().1;
        let sse = case["server"] == "type sse";
        let server = if sse {
            json!({"type":"sse","url":format!("{url}/sse")})
        } else {
            json!({"type":"http","url":format!("{url}/mcp")})
        };
        let config = root.join("config.json");
        fs::write(&config, json!({"mcpServers":{"peer":server}}).to_string()).unwrap();
        let queue = root.join("call.sse");
        fs::write(
            &queue,
            tool_use_script(
                "msg_toolu_c11_000001",
                "toolu_c11_000001",
                NAME,
                r#"{"text":"hello 1"}"#,
            ),
        )
        .unwrap();
        let base = case["environment"]["ANTHROPIC_BASE_URL"].as_str().unwrap();
        // A client tries the first address of "localhost" first, often ::1. There the port of a
        // mock on 127.0.0.1 is free for another test, which would get this run's requests.
        let host = if base.contains("localhost") {
            "localhost"
        } else {
            "127.0.0.1"
        };
        let address = (host, 0).to_socket_addrs().unwrap().next().unwrap();
        let mock = MockProvider::start_with(
            root,
            &[
                "--addr",
                &address.to_string(),
                "--queue-events",
                queue.to_str().unwrap(),
            ],
        );
        let base = base.replace("{mockPort}", &mock.port().to_string());
        let mut argv: Vec<String> = serde_json::from_value(f["argv"].clone()).unwrap();
        argv[3] = config.display().to_string();
        let mut command = dirs.command(&argv);
        let bypass = case["environment"]["NO_PROXY"].as_str().unwrap();
        if bypass != "(unset)" {
            command.env("NO_PROXY", bypass);
        }
        let (output, mut requests) = with_proxy(
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            |p| {
                let proxy = format!("http://127.0.0.1:{p}");
                command
                    .env("HTTP_PROXY", &proxy)
                    .env("HTTPS_PROXY", &proxy)
                    .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                    .env("ANTHROPIC_BASE_URL", &base)
                    .env("ANTHROPIC_MODEL", "claude-opus-5-5")
                    .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
                    .stdin(Stdio::null())
                    .output()
                    .unwrap()
            },
        );
        drop(peer);
        let expected = &case["expect"];
        assert_eq!(
            json!(output.status.code()),
            expected["exitCode"],
            "case {i}, {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        let records = lines(std::str::from_utf8(&output.stdout).unwrap());
        let bodies = mock
            .finish()
            .iter()
            .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
            .collect();
        let direct = lines(&fs::read_to_string(log).unwrap_or_default())
            .into_iter()
            .filter(|r| r["type"] == "request")
            .collect();
        let run = Run {
            requests: direct,
            records,
            bodies,
            log: vec![],
            port: port.into(),
        };
        if i == 0 {
            assert!(requests.is_empty());
            run.lifecycle(false, &[]);
            assert_eq!(run.records[2]["tool_use_result"], expected["toolResult"]);
            continue;
        }
        assert!(run.requests.is_empty());
        assert_eq!(
            run.records[0]["mcp_servers"],
            expected["init"]["mcp_servers"]
        );
        assert!(!run.records[0]["tools"].to_string().contains(NAME));
        if i >= 3 {
            assert!(run.bodies.is_empty());
            let (head, body) = requests.pop().unwrap();
            assert_eq!(head[0], format!("POST {base}/v1/messages HTTP/1.1"));
            assert!(head
                .iter()
                .any(|h| h.eq_ignore_ascii_case("x-api-key: sk-ant-mock-not-a-real-key")));
            assert!(body.contains(SIGN_IN.lines().next().unwrap()));
            let assistant = &cases[3]["expect"]["assistant"];
            assert_eq!(run.records[1]["error"], assistant["error"]);
            assert_eq!(run.records[1]["message"]["content"], assistant["content"]);
            assert_eq!(run.records[1]["message"]["model"], assistant["model"]);
        } else {
            assert_eq!(run.bodies.len(), 2);
            assert!(message_text(&run.bodies[0]["messages"][1]).contains(SIGN_IN));
            let mut result = cases[1]["expect"]["toolResult"].clone();
            result["content"] = json!(result["content"]
                .as_str()
                .unwrap()
                .replace("Claude Code", "Ryuzi"));
            assert_eq!(run.records[2]["message"]["content"][0], result);
            assert_eq!(run.result(1)["content"], result["content"]);
        }
        let outcome = &cases[if i >= 3 { 3 } else { 1 }]["expect"];
        for (key, value) in outcome["result"].as_object().unwrap() {
            assert_eq!(&run.records.last().unwrap()[key], value, "{key}");
        }
        let width = if sse { 1 } else { 2 };
        assert_eq!(requests.len(), width * if i >= 3 { 1 } else { 3 });
        proxy_requests(&requests, port, width);
    }
}

fn proxy_requests(requests: &[Exchange], port: &str, width: usize) {
    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    let url = format!("http://127.0.0.1:{port}");
    for (j, (head, body)) in requests.iter().enumerate() {
        let sse = width == 1 || j % width == 2;
        let path = if width == 1 { "sse" } else { "mcp" };
        let wire = &lifecycle["wire"]["exchanges"][j % width];
        let mut wanted = vec![
            if sse {
                format!("GET {url}/{path} HTTP/1.1")
            } else {
                format!("POST {url}/mcp HTTP/1.1")
            },
            "Proxy-Connection: Keep-Alive".into(),
        ];
        if sse {
            assert!(body.is_empty());
            wanted.extend([
                "Accept: text/event-stream".into(),
                "Accept-Encoding: identity".into(),
                format!("User-Agent: ryuzi/{}", env!("CARGO_PKG_VERSION")),
                "Connection: keep-alive".into(),
                format!("Host: 127.0.0.1:{port}"),
            ]);
        } else {
            assert_eq!(body, &recorded_body(wire));
            for line in wire["headers"].as_array().unwrap() {
                let line = line.as_str().unwrap();
                wanted.push(if line.starts_with("User-Agent:") {
                    format!("User-Agent: ryuzi/{}", env!("CARGO_PKG_VERSION"))
                } else if line.starts_with("Content-Length:") {
                    format!("Content-Length: {}", body.len())
                } else {
                    line.replace("{peerPort}", port)
                });
            }
        }
        assert_eq!(head, &wanted);
    }
}

fn proxy_fixture(mut f: Value) -> Value {
    f["comparatorEnvironment"] = json!({
        "HTTP_PROXY":"http://127.0.0.1:{proxyPort}",
        "HTTPS_PROXY":"http://127.0.0.1:{proxyPort}",
        "NO_PROXY":"localhost"
    });
    f
}

fn tunnel_requests(requests: &[Exchange], port: &str, count: usize) {
    assert_eq!(requests.len(), count);
    for (head, body) in requests {
        assert!(body.is_empty());
        assert!(
            head == &[
                format!("CONNECT 127.0.0.1:{port} HTTP/1.1"),
                format!("Host: 127.0.0.1:{port}"),
                "Proxy-Connection: Keep-Alive".into(),
            ]
        );
    }
}

fn proxy_scripts(call: bool, late: bool) -> Vec<Value> {
    let mut scripts = Vec::new();
    if call {
        scripts.push(json!({"id":"msg_toolu_c11_000001","tool_use":{
            "id":"toolu_c11_000001","name":NAME,"input":{"text":"hello 1"}
        }}));
        if late {
            scripts[0]["delayMs"] = json!(2000);
        }
    }
    scripts.push(json!({"id":"msg_done","text":"Mock reply."}));
    scripts
}

#[test]
fn mcp_http_proxy_407_print() {
    let f = proxy_fixture(
        serde_json::from_str(include_str!(
            "../../../tests/fixtures/protocols/mcp-http-proxy-407-print.json"
        ))
        .unwrap(),
    );
    let replay = |i: usize| {
        let case = &f["cases"][i];
        let kind = [0, 1, 2, 0, 1, 1, 2][i];
        let call = case["toolUses"] == 1;
        let mut scripts = proxy_scripts(call, i == 5);
        let counts: &[_] = match (kind, call) {
            (1, false) => {
                scripts[0]["delayMs"] = json!(12000);
                &[0, 3]
            }
            (1, true) if i == 5 => &[0, 3, 3],
            (1, true) => &[0, 1, 1],
            (_, true) => &[0, 0, 0],
            (_, false) => {
                scripts[0]["hold"] = json!(7000);
                &[0, 0]
            }
        };
        let peer = TcpListener::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let port = peer.local_addr().unwrap().port().to_string();
        let config = f["cases"][kind]["config"]
            .to_string()
            .replace("{peerPort}", &port);
        let config = serde_json::from_str(&config).unwrap();
        let (run, requests) = with_proxy("HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"c11-probe\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", |proxy| {
            retry_print(&f, &config, &scripts, proxy, counts)
        });
        assert_eq!(
            peer.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        let notice = match kind {
            0 => r#"peer (407): "Error POSTing to endpoint:""#,
            1 => {
                r#"peer (ERR_PROXY_TUNNEL): "Proxy refused to open a tunnel: 407 Proxy Authentication Required""#
            }
            _ => r#"peer (407): "SSE error: Non-200 status code (407)""#,
        };
        check_failed(
            &run,
            &scripts,
            &case["expect"]["result"],
            notice,
            Some(&f["cases"][usize::from(kind == 1)]["expect"]),
        );
        if kind == 1 {
            tunnel_requests(&requests, &port, if i == 1 { 4 } else { 8 });
        } else {
            let width = if kind == 0 { 3 } else { 1 };
            assert_eq!(requests.len(), width * scripts.len());
            proxy_requests(&requests, &port, width);
        }
    };
    std::thread::scope(|scope| {
        for i in 0..7 {
            scope.spawn(move || replay(i));
        }
    });
}

#[test]
fn mcp_https_connect_403_print() {
    let f = proxy_fixture(
        serde_json::from_str(include_str!(
            "../../../tests/fixtures/protocols/mcp-https-connect-403-print.json"
        ))
        .unwrap(),
    );
    let replay = |i: usize| {
        let case = &f["cases"][i];
        let sse = matches!(i, 1 | 3 | 4);
        let mut scripts = proxy_scripts(case["toolUses"] == 1, i == 4);
        let counts: &[_] = match i {
            0 | 1 => &[0, 1, 1],
            2 => {
                scripts[0]["hold"] = json!(7000);
                &[0, 1]
            }
            3 => {
                scripts[0]["delayMs"] = json!(12000);
                &[0, 3]
            }
            _ => &[0, 3, 3],
        };
        let peer = TcpListener::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let port = peer.local_addr().unwrap().port().to_string();
        let config = f["cases"][usize::from(sse)]["config"]
            .to_string()
            .replace("{peerPort}", &port);
        let config = serde_json::from_str(&config).unwrap();
        let (run, requests) = with_proxy(
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            |proxy| retry_print(&f, &config, &scripts, proxy, counts),
        );
        assert_eq!(
            peer.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        let notice = if sse {
            r#"peer: "SSE error: Proxy refused to open a tunnel: 403 Forbidden""#
        } else {
            r#"peer (ERR_PROXY_TUNNEL): "Proxy refused to open a tunnel: 403 Forbidden""#
        };
        check_failed(&run, &scripts, &case["expect"]["result"], notice, None);
        tunnel_requests(&requests, &port, if i >= 3 { 4 } else { 2 });
    };
    std::thread::scope(|scope| {
        for i in 0..5 {
            scope.spawn(move || replay(i));
        }
    });
}

#[test]
fn expansion() {
    headers(0);
}

#[test]
fn fixed_authorization() {
    headers(1);
}

#[test]
fn post_event_stream() {
    launch(&json!({"peerArgs":["--post-response","sse"]}), true).lifecycle(false, &[]);
}

fn fault(index: usize) -> Run {
    let cases: Value = serde_json::from_str(FAULTS).unwrap();
    let run = launch(&cases["cases"][index], true);
    run.connected();
    if index == 4 {
        run.reconnect_notice(&cases);
    } else {
        assert!(run
            .bodies
            .iter()
            .all(|body| !body.to_string().contains("still connecting")));
    }
    let expected = &cases["cases"][index]["expect"]["toolResults"][0];
    for body in &run.bodies[1..] {
        let result = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["content"][0]["tool_use_id"] == expected["tool_use_id"])
            .unwrap();
        let mut block = result["content"][0].clone();
        // The provider marks the last block of a request for prompt caching.
        block.as_object_mut().unwrap().remove("cache_control");
        assert_eq!(&block, expected);
    }
    // A fault of the connection is no result of the tool: its record says so in one text.
    if let Some(recorded) = cases["cases"][index]["expect"].get("tool_use_result") {
        let user = run.records.iter().find(|record| record["type"] == "user");
        assert_eq!(&user.unwrap()["tool_use_result"], recorded);
    }
    assert_eq!(run.result(2)["content"], "echo: hello 2");
    let calls: Vec<_> = run
        .requests
        .iter()
        .filter(|r| r["msg"]["method"] == "tools/call")
        .collect();
    assert_eq!(calls.len(), 2);
    for (i, call) in calls.iter().enumerate() {
        let params = &call["msg"]["params"];
        assert_eq!(params["arguments"]["text"], format!("hello {}", i + 1));
        assert_eq!(params["_meta"]["progressToken"], call["msg"]["id"]);
        // The legacy transport names its session in the endpoint.
        if index == 3 {
            assert_eq!(call["target"], "/messages?sessionId=legacy-1");
            continue;
        }
        let session = if i == 1 && index == 4 { 2 } else { 1 };
        assert!(call["headers"].as_array().unwrap().contains(&json!([
            "mcp-session-id",
            format!("mcp-peer-session-{session}")
        ])));
    }
    assert_eq!(calls[0]["msg"]["id"], 2);
    assert_eq!(calls[1]["msg"]["id"], if index == 4 { 1 } else { 3 });
    run
}

#[test]
fn status_500() {
    let run = fault(2);
    assert_eq!(run.requests.len(), 7);
    assert_eq!(run.requests[6]["conn"], 2);
}

/// Over the legacy transport the refused call fails alone: the next one is posted to the same
/// endpoint and answered on the same stream (the recording's peer).
#[test]
fn status_500_over_the_legacy_transport() {
    let run = fault(3);
    let streams = run.requests.iter().filter(|r| r["method"] == "GET");
    assert_eq!(streams.count(), 1);
}

#[test]
fn dropped() {
    let run = fault(7);
    assert_eq!(run.requests.len(), 7);
    assert_eq!(run.requests[6]["conn"], 3);
}

#[test]
fn malformed() {
    let run = fault(4);
    assert_eq!(run.requests.len(), 12);
    for (i, method) in ["server/discover", "initialize", "notifications/initialized"]
        .iter()
        .enumerate()
    {
        assert_eq!(run.requests[6 + i]["msg"]["method"], *method);
    }
    assert_eq!(run.requests[9]["method"], "GET");
    assert_eq!(run.requests[10]["msg"]["method"], "tools/call");
    assert_eq!(
        run.requests[11]["msg"],
        json!({"method":"tools/list","jsonrpc":"2.0","id":2})
    );
}

#[test]
fn expired_session_replays_the_refused_call_once() {
    let faults: Value = serde_json::from_str(FAULTS).unwrap();
    let case = &faults["cases"][1];
    let run = launch(case, true);
    run.connected();
    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    let wire = &lifecycle["wire"]["exchanges"];
    // Session 2 repeats startup without tools/list, then carries both calls.
    let order = [0, 1, 2, 3, 4, 5, 0, 1, 2, 3, 5, 5];
    assert_eq!(run.requests.len(), order.len());
    for (i, (request, step)) in run.requests.iter().zip(order).enumerate() {
        let expected = &wire[step];
        assert_eq!(request["target"], "/mcp");
        assert_eq!(request["method"], if step == 3 { "GET" } else { "POST" });
        let session = request["headers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h[0] == "mcp-session-id")
            .map(|h| h[1].as_str().unwrap());
        assert_eq!(
            session,
            match i {
                0 | 1 | 6 | 7 => None,
                2..=5 => Some("mcp-peer-session-1"),
                _ => Some("mcp-peer-session-2"),
            }
        );
        let mut body = recorded_body(expected);
        if i == 10 {
            let mut retry: Value = serde_json::from_str(&body).unwrap();
            retry["id"] = json!(1);
            retry["params"]["_meta"]["progressToken"] = json!(1);
            body = retry.to_string();
        } else if i == 11 {
            body = body
                .replace("hello 1", "hello 2")
                .replace("toolu_c11_000001", "toolu_c11_000002");
        }
        assert_eq!(request["bodyUtf8"], body);
    }

    let expect = &case["expect"];
    assert_eq!(run.records[2]["tool_use_result"], expect["toolResults"][0]);
    assert_eq!(run.records[4]["tool_use_result"], expect["toolResults"][1]);
    run.reconnect_notice(&faults);
    assert_eq!(run.result(1)["type"], "tool_result");
    assert!(run.result(1).get("is_error").is_none());
    assert_eq!(
        run.result(1)["content"],
        expect["toolResults"][0][0]["text"]
    );
    assert_eq!(
        run.result(2)["content"],
        expect["toolResults"][1][0]["text"]
    );
    assert_eq!(run.result(2)["tool_use_id"], "toolu_c11_000002");
    assert!(run.result(2).get("is_error").is_none());
}

#[test]
fn expired_session_stops_after_a_second_404() {
    let run = launch(
        &json!({"peerArgs":["--fault","1=expire","--fault","2=expire"]}),
        true,
    );
    assert_eq!(run.result(1)["is_error"], true);
    assert!(run.result(1)["content"]
        .as_str()
        .unwrap()
        .contains("HTTP 404"));
    let calls: Vec<_> = run
        .requests
        .iter()
        .filter(|r| r["msg"]["method"] == "tools/call")
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1]["msg"]["id"], 1);
}

#[test]
fn other_404s_do_not_repeat_the_call() {
    for args in [
        json!(["--fault", "1=status:404"]),
        json!(["--no-session", "--no-get-stream", "--fault", "1=expire"]),
    ] {
        let run = launch(&json!({"peerArgs":args}), true);
        assert_eq!(run.result(1)["is_error"], true);
        assert_eq!(
            run.requests
                .iter()
                .filter(|r| r["msg"]["method"] == "tools/call")
                .count(),
            1
        );
    }
}

#[test]
fn slow_within_timeout() {
    let f: Value = serde_json::from_str(FAULTS).unwrap();
    launch(&f["cases"][5], true).lifecycle(false, &[]);
}

#[test]
fn timeout_cancels_in_the_same_session() {
    let run = fault(6);
    assert_eq!(run.requests.len(), 8);
    let cancel = &run.requests[6];
    assert_eq!(cancel["conn"], 3);
    assert_eq!(run.requests[7]["conn"], 3);
    assert_eq!(
        cancel["msg"],
        json!({"jsonrpc":"2.0","method":"notifications/cancelled",
        "params":{"requestId":2,"reason":"SdkError: Request timed out"}})
    );
    assert!(cancel["headers"]
        .as_array()
        .unwrap()
        .contains(&json!(["mcp-session-id", "mcp-peer-session-1"])));
}

#[test]
fn sign_in_discovery() {
    let run = launch(&json!({"peerArgs":["--auth"]}), true);
    let fixture: Value = serde_json::from_str(AUTH).unwrap();
    let expected = &fixture["expected"];
    let wire = expected["peerExchange"].as_array().unwrap();
    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    assert_eq!(run.requests.len(), wire.len());
    for (request, exchange) in run.requests.iter().zip(wire) {
        assert_eq!(request["conn"], 1);
        let (method, path) = exchange["request"]
            .as_str()
            .unwrap()
            .split_once(' ')
            .unwrap();
        assert_eq!(request["method"], method);
        assert_eq!(request["target"], path);
        let mut headers: Vec<_> = exchange["headers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| {
                let (name, value) = line.as_str().unwrap().split_once(": ").unwrap();
                let value = if name == "User-Agent" {
                    format!("ryuzi/{}", env!("CARGO_PKG_VERSION"))
                } else {
                    value.replace("{peerPort}", &run.port)
                };
                (name, value)
            })
            .collect();
        if method == "POST" {
            let body = recorded_body(&lifecycle["wire"]["exchanges"][0]);
            assert_eq!(request["bodyUtf8"], body);
            headers.push(("Content-Length", body.len().to_string()));
        } else {
            assert_eq!(request["bodyUtf8"], "");
        }
        assert_eq!(request["headers"], json!(headers));
    }
    assert_eq!(
        run.records[0]["mcp_servers"],
        expected["init"]["mcp_servers"]
    );
    assert!(!run.records[0]["tools"].to_string().contains("mcp__peer__"));
    for body in &run.bodies {
        assert!(!body["tools"].to_string().contains("mcp__peer__"));
        let system = &body["messages"][1];
        assert_eq!(system["role"], "system");
        let content = &system["content"];
        let text = content
            .as_str()
            .or_else(|| content[0]["text"].as_str())
            .unwrap();
        assert!(text.ends_with(&format!("{}\n\n{SIGN_IN}", common::ANNOUNCEMENT)));
        assert_eq!(text.matches(SIGN_IN).count(), 1);
    }
    let types: Vec<_> = run
        .records
        .iter()
        .map(|r| r["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        types,
        ["system", "assistant", "user", "assistant", "result"]
    );
    assert_eq!(
        run.records[2]["message"]["content"][0],
        expected["toolResult"]
    );
    assert_eq!(run.records[2]["tool_use_result"], expected["toolUseResult"]);
    let mut result = run.result(1).clone();
    result.as_object_mut().unwrap().remove("cache_control");
    assert_eq!(result, expected["toolResult"]);
    for (key, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&run.records[4][key], value, "{key}");
    }
}

fn refused_headers() -> Value {
    json!({"peerArgs":["--auth"],"config":{"mcpServers":{"peer":{
        "type":"http","url":"http://127.0.0.1:{peerPort}/mcp",
        "headers":{"Authorization":"Bearer failure-marker","X-Test":"failure-marker"}
    }}}})
}

#[test]
fn refused_headers_are_only_sent_on_the_probe() {
    let run = launch(&refused_headers(), true);
    assert_eq!(run.records[0]["mcp_servers"][0]["status"], "needs-auth");
    assert_eq!(run.requests.len(), 3);
    assert!(run.requests[0]["headers"]
        .to_string()
        .contains("failure-marker"));
    for request in &run.requests[1..] {
        assert!(!request.to_string().contains("failure-marker"));
    }
}

#[test]
fn sign_in_lists_only_challenged_names_in_configuration_order() {
    let entry = json!({"type":"http","url":"http://127.0.0.1:{peerPort}/mcp"});
    let run = launch(
        &json!({"peerArgs":["--auth"],"config":{"mcpServers":{
            "peer":entry, "failed":{"type":"http","url":"invalid"}, "another":entry
        }}}),
        true,
    );
    let content = &run.bodies[0]["messages"][1]["content"];
    let text = content
        .as_str()
        .or_else(|| content[0]["text"].as_str())
        .unwrap();
    assert!(text.ends_with(&SIGN_IN.replace("\npeer\n", "\npeer\nanother\n")));
    assert_eq!(run.requests.len(), 6);
}

#[test]
fn discovery_stops_at_foreign_origins_and_invalid_metadata() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    other.set_nonblocking(true).unwrap();
    let foreign = format!("http://{}", other.local_addr().unwrap());
    let ok = |body: &str| {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    for metadata in [
        None,
        Some(ok("not json")),
        Some(ok("{}")),
        Some(ok(&json!({"authorization_servers":[foreign]}).to_string())),
        Some(format!(
            "HTTP/1.1 302 Found\r\nLocation: {foreign}/other\r\nContent-Length: 0\r\n\r\n"
        )),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let url = if metadata.is_some() {
            format!("http://{address}/resource")
        } else {
            format!("{foreign}/resource")
        };
        let server = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket);
            let mut responses = vec![format!(
                "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Bearer error=\"invalid_token\", \
                 resource_metadata=\"{url}\"\r\nContent-Length: 0\r\n\r\n"
            )];
            responses.extend(metadata);
            for (index, response) in responses.iter().enumerate() {
                let mut lines = reader.by_ref().lines().map(Result::unwrap);
                let request = lines.next().unwrap();
                assert_eq!(
                    request,
                    if index == 0 {
                        "POST /mcp HTTP/1.1"
                    } else {
                        "GET /resource HTTP/1.1"
                    }
                );
                let mut length = 0;
                for line in lines.take_while(|s| !s.is_empty()) {
                    assert!(index == 0 || !line.contains("failure-marker"));
                    if let Some(size) = line.strip_prefix("Content-Length: ") {
                        length = size.parse().unwrap();
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                reader.get_mut().write_all(response.as_bytes()).unwrap();
            }
            assert_eq!(reader.read(&mut [0]).unwrap(), 0);
        });
        let run = print(
            &FreshDirs::new(),
            &refused_headers(),
            true,
            address.port().to_string(),
        );
        server.join().unwrap();
        assert_eq!(run.records[0]["mcp_servers"][0]["status"], "needs-auth");
        assert_eq!(
            other.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

const SCOPE_START: &str = "403 on initialize with insufficient_scope";

fn forbidden_case(name: &str) -> Value {
    let fixture: Value = serde_json::from_slice(&fs::read(FORBIDDEN).unwrap()).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let find = |name: &str| cases.iter().find(|c| c["name"] == name).unwrap();
    let mut case = find(name).clone();
    let expected = &mut case["expect"];
    for key in ["toolResult", "firstRequest"] {
        if expected[key] == "as in '403 on initialize'" {
            expected[key] = find("403 on initialize")["expect"][key].clone();
        }
    }
    if expected["init"].is_null() {
        expected["init"] = find("403 on the call")["expect"]["init"].clone();
    }
    if expected["toolResult"].is_object() {
        assert!(fixture["identity"]["undecided"]["messages"]
            .as_str()
            .unwrap()
            .contains("tool_use_error"));
        expected["toolResult"]["content"] = json!(expected["toolResult"]["content"]
            .as_str()
            .unwrap()
            .replace("Claude Code", "Ryuzi"));
    }
    case
}

// The recording gives counts in prose. Fail if its description changes.
fn recorded_count(word: &str) -> usize {
    match word.to_ascii_lowercase().as_str() {
        "one" => 1,
        "three" => 3,
        "four" => 4,
        "six" => 6,
        "nine" => 9,
        _ => panic!("unknown count {word}"),
    }
}

fn forbidden_messages(run: &Run, expected: &Value) {
    let mut announcement = common::ANNOUNCEMENT.to_owned();
    if let Some(summary) = expected["providerRequests"].as_str() {
        let count = summary
            .strip_suffix(", with no added MCP system-role message")
            .unwrap();
        assert_eq!(run.bodies.len(), recorded_count(count));
        announcement.push_str(&format!("\n{NAME}"));
    } else {
        let first = expected["firstRequest"].as_str().unwrap();
        assert!(first.starts_with("the system-role message after the deferred-tool list adds "));
        if let Some(second) = expected["secondRequest"].as_str() {
            // Open: the initial failed-server announcement and its repetition
            // with a second diagnostic after the result depend on registration.
            assert!(first.contains("failed to connect"));
            assert!(second.contains("adds after the tool_result a system-role message"));
        } else {
            // Ryuzi has its own non-interactive sign-in wording. The final
            // 403-specific advice to reconnect by name or ToolSearch is open.
            let (intro, instructions) = first.split_once("' and '").unwrap();
            let server = intro.split_once("\\n").unwrap().1;
            assert!(intro.contains("require authentication before their tools can be used"));
            assert!(instructions.ends_with("'; the second request repeats it"));
            let (common, open) = instructions
                .split_once("Otherwise ")
                .unwrap()
                .1
                .split_once(". Do not ask")
                .unwrap();
            assert!(open.contains("ToolSearch"));
            let sign_in = SIGN_IN.replace("\npeer\n", &format!("\n{server}\n"));
            assert!(sign_in.contains(&format!("Otherwise {common}.")));
            announcement.push_str(&format!("\n\n{sign_in}"));
        }
    }
    for body in &run.bodies {
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.iter().filter(|m| m["role"] == "system").count(), 1);
        assert_eq!(messages[1]["role"], "system");
        let content = &messages[1]["content"];
        let text = content
            .as_str()
            .or_else(|| content[0]["text"].as_str())
            .unwrap();
        assert!(text.ends_with(&announcement));
    }
}

fn forbidden(name: &str) -> (Run, Value) {
    let mut case = forbidden_case(name);
    // Open: execution and re-run of headersHelper. Use its recorded output.
    if case["config"]["mcpServers"]["peer"]["headersHelper"].is_string() {
        let output = case["preconditions"]
            .as_str()
            .unwrap()
            .split_once("prints ")
            .unwrap()
            .1;
        let headers = serde_json::from_str(output).unwrap();
        let peer = &mut case["config"]["mcpServers"]["peer"];
        peer.as_object_mut().unwrap().remove("headersHelper");
        peer["headers"] = headers;
    }
    let run = launch(&case, true);
    let expected = &case["expect"];
    let shapes: Vec<_> = run
        .records
        .iter()
        .map(|record| {
            let kind = record["type"].as_str().unwrap();
            match record["subtype"].as_str() {
                Some(subtype) => format!("{kind}/{subtype}"),
                None => kind.to_owned(),
            }
        })
        .collect();
    assert_eq!(json!(shapes), expected["records"]);
    assert_eq!(
        run.records[0]["mcp_servers"],
        expected["init"]["mcp_servers"]
    );
    for (key, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&run.records.last().unwrap()[key], value, "{key}");
    }
    forbidden_messages(&run, expected);
    (run, case["expect"].take())
}

fn forbidden_error(run: &Run, expected: &Value) {
    assert_eq!(&run.records[2]["message"]["content"][0], expected);
    let mut result = run.result(1).clone();
    result.as_object_mut().unwrap().remove("cache_control");
    assert_eq!(&result, expected);
}

fn scope_discovery(run: &Run, requests: &[Value], conn: &Value) {
    let case = forbidden_case(SCOPE_START);
    let peer = case["expect"]["peer"].as_array().unwrap();
    let mut requests = requests.iter();
    for line in peer {
        let Some((paths, headers)) = line.as_str().unwrap().split_once(", each with headers ")
        else {
            continue;
        };
        let headers: Vec<_> = headers
            .split(", ")
            .map(|line| {
                let (key, value) = line.split_once(": ").unwrap();
                let value = if key == "User-Agent" {
                    format!("ryuzi/{}", env!("CARGO_PKG_VERSION"))
                } else {
                    value.replace("{peerPort}", &run.port)
                };
                (key, value)
            })
            .collect();
        for get in paths.split("GET ").skip(1) {
            let path = get.split_whitespace().next().unwrap();
            let request = requests.next().unwrap();
            assert_eq!(request["method"], "GET");
            assert_eq!(request["target"], path);
            assert_eq!(&request["conn"], conn);
            assert_eq!(request["headers"], json!(headers));
            assert_eq!(request["bodyUtf8"], "");
        }
    }
    // Open in both insufficient_scope cases: POST /register and its 404.
    assert!(requests.next().is_none());
}

fn forbidden_start(name: &str) {
    let (run, expected) = forbidden(name);
    assert!(!run.records[0]["tools"].to_string().contains(NAME));
    let peer = &expected["peer"];
    let summary = peer
        .as_str()
        .unwrap_or_else(|| peer.as_array().unwrap().last().unwrap().as_str().unwrap());
    let (before, after) = summary.split_once(" requests in all, on ").unwrap();
    let total = recorded_count(before.split_whitespace().last().unwrap());
    assert_eq!(recorded_count(after.split_whitespace().next().unwrap()), 1);
    let registration = peer.as_array().and_then(|lines| {
        lines
            .iter()
            .position(|line| line.as_str().unwrap().starts_with("POST /register"))
    });
    assert_eq!(
        run.requests.len() + usize::from(registration.is_some()),
        total
    );

    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    let wire = lifecycle["wire"]["exchanges"].as_array().unwrap();
    let handshake = wire
        .iter()
        .position(|step| recorded_body(step).contains("\"method\":\"initialize\""))
        .unwrap()
        + 1;
    let (start, rest) = run.requests.split_at(handshake);
    run.lifecycle_requests(start, false, &[]);
    let retries = if registration.is_some() {
        assert!(summary.contains("one more server/discover and initialize"));
        let (gets, retry) = rest.split_at(rest.len() - handshake);
        scope_discovery(&run, gets, &start[0]["conn"]);
        retry
    } else {
        rest
    };
    for attempt in retries.chunks(handshake) {
        assert_eq!(attempt.len(), handshake);
        run.lifecycle_requests(attempt, false, &[]);
    }
    forbidden_error(&run, &expected["toolResult"]);
}

#[test]
fn forbidden_retry_wait_suppresses_an_immediate_second_call() {
    for name in [SCOPE_START, "403 on initialize"] {
        let mut case = forbidden_case(name);
        let first = launch(&case, true);
        case["toolUses"] = json!(2);
        let run = launch(&case, true);
        assert_eq!(
            run.result(2)["content"],
            case["expect"]["toolResult"]["content"]
        );
        assert_eq!(run.requests.len(), first.requests.len());
    }
}

#[test]
fn forbidden_probe_keeps_configured_headers_on_initialize() {
    let mut case = refused_headers();
    case["peerArgs"] = json!(["--method-status", "server/discover=403"]);
    let run = launch(&case, true);
    run.connected();
    assert_eq!(run.requests[1]["msg"]["method"], "initialize");
    assert!(run.requests[1]["headers"]
        .as_array()
        .unwrap()
        .contains(&json!(["Authorization", "Bearer failure-marker"])));
}

#[test]
fn forbidden_initialize() {
    forbidden_start("403 on initialize");
}

#[test]
fn forbidden_probe() {
    forbidden_start("403 on server/discover and initialize");
}

#[test]
fn forbidden_initialize_scope() {
    forbidden_start(SCOPE_START);
}

fn forbidden_calls(name: &str) {
    let (run, expected) = forbidden(name);
    let plain = forbidden_case("403 on the call");
    let plain = &plain["expect"];
    let mut extra = Vec::new();
    let mut error = expected["toolResults"][0].clone();
    let mut detail = expected["tool_use_result"].clone();
    let peer = if let Some(lines) = expected["peer"].as_array() {
        // Open: the helper's session-2 reconnect and successful retry. With
        // static output the first call instead follows the plain 403 case.
        let header = lines
            .iter()
            .find_map(|line| {
                line.as_str()
                    .unwrap()
                    .strip_prefix("every request carries ")
            })
            .unwrap()
            .split_once(',')
            .unwrap()
            .0;
        extra.push(json!(header));
        error = plain["toolResults"][0].clone();
        detail = plain["tool_use_result"].clone();
        plain["peer"].as_str().unwrap()
    } else {
        expected["peer"].as_str().unwrap()
    };
    let lifecycle: Value = serde_json::from_str(LIFECYCLE).unwrap();
    let wire = lifecycle["wire"]["exchanges"].as_array().unwrap();
    let (start, rest) = run.requests.split_at(wire.len());
    run.lifecycle_requests(start, false, &extra);
    let first = start.last().unwrap();
    let (second, between) = rest.split_last().unwrap();
    if let Some((prefix, _)) = peer.split_once(" well-known GETs and POST /register") {
        assert_eq!(
            between.len(),
            recorded_count(prefix.split_whitespace().last().unwrap())
        );
        scope_discovery(&run, between, &first["conn"]);
        // Open: registration's 404 would replace this scope diagnostic,
        // which the start-up case records in the second provider request.
        let scope = forbidden_case(SCOPE_START);
        let diagnostic = scope["expect"]["secondRequest"]
            .as_str()
            .unwrap()
            .split_once("peer: \"")
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0;
        error["content"] = json!(diagnostic);
        detail = json!(format!("Error: {diagnostic}"));
    } else {
        assert!(between.is_empty());
    }
    forbidden_error(&run, &error);
    assert_eq!(run.records[2]["tool_use_result"], detail);

    let (id, text) = peer
        .rsplit_once("tools/call id ")
        .unwrap()
        .1
        .split_once(" (")
        .unwrap();
    let id = id.parse::<u64>().unwrap();
    let text = text.split_once(')').unwrap().0;
    for field in ["conn", "method", "target", "headers"] {
        assert_eq!(second[field], first[field], "{field}");
    }
    let mut call = first["msg"].clone();
    call["id"] = json!(id);
    call["params"]["_meta"]["progressToken"] = json!(id);
    call["params"]["_meta"]["ryuzi/toolUseId"] =
        run.records[3]["message"]["content"][0]["id"].clone();
    call["params"]["arguments"]["text"] = json!(text);
    assert_eq!(second["msg"], call);
    let result = &expected["toolResults"][1];
    assert_eq!(&run.records[4]["message"]["content"][0]["content"], result);
    assert_eq!(run.result(2)["content"], result[0]["text"]);
}

#[test]
fn forbidden_call() {
    forbidden_calls("403 on the call");
}

#[test]
fn forbidden_call_scope() {
    forbidden_calls("403 on the call with insufficient_scope");
}

#[test]
fn forbidden_call_helper_prefix() {
    forbidden_calls("403 on the call with a headersHelper");
}

#[test]
fn access_denied_fails_without_discovery() {
    let args = json!(["--method-status", "server/discover=401"]);
    let run = launch(
        &json!({"peerArgs":args,"config":{"mcpServers":{"peer":{
            "type":"http","url":"http://127.0.0.1:{peerPort}/mcp","headers":{"X-Test":"failure-marker"}
        }}}}),
        true,
    );
    assert_eq!(
        run.records[0]["mcp_servers"],
        json!([{"name":"peer","status":"failed","source":"dynamic"}])
    );
    run.requests_through(1);
    assert_eq!(run.result(1)["is_error"], true);
    assert_eq!(
        run.result(1)["content"],
        format!("<tool_use_error>Error: No such tool available: {NAME}</tool_use_error>")
    );
}

#[test]
fn access_denied_during_call_marks_peer_failed() {
    let status = 401;
    let run = launch(
        &json!({"peerArgs":["--fault",format!("1=status:{status}")],"toolUses":2,
            "config":{"mcpServers":{"peer":{"type":"http","url":"http://127.0.0.1:{peerPort}/mcp",
                "headers":{"X-Test":"failure-marker"}}}}}),
        true,
    );
    run.connected();
    run.requests_through(6);
    assert_eq!(run.result(1)["is_error"], true);
    assert_eq!(
        run.result(1)["content"],
        format!("<tool_use_error>MCP server \"peer\" failed with HTTP {status}</tool_use_error>")
    );
    assert_eq!(run.result(2)["is_error"], true);
    assert_eq!(
        run.result(2)["content"],
        "<tool_use_error>MCP server \"peer\" failed</tool_use_error>"
    );
}

const LIST_CHANGED_NOTE: &str = r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#;

fn message_text(message: &Value) -> &str {
    let content = &message["content"];
    content
        .as_str()
        .or_else(|| content[0]["text"].as_str())
        .unwrap()
}

fn roles(body: &Value) -> Vec<&str> {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["role"].as_str().unwrap())
        .collect()
}

/// Print mode ends promptly while the server holds the GET stream open: a stuck listing or a
/// stream that kept the process would take at least the 30 s start-up limit.
fn launch_timed(case: &Value) -> Run {
    // The first test that needs the peer builds it, and that time is not the launch's.
    mcp_peer::peer();
    let started = Instant::now();
    let run = launch(case, true);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "{:?}",
        started.elapsed()
    );
    run
}

/// fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json case `index`: the GET
/// stream carries notifications/tools/list_changed while tools/call id 2 waits 1000 ms.
fn list_changed(index: usize) -> Run {
    let fixture: Value = serde_json::from_str(LIST_CHANGED).unwrap();
    let case = &fixture["cases"][index];
    let run = launch_timed(case);
    let expect = &case["expect"];
    let kinds: Vec<_> = run
        .records
        .iter()
        .map(|record| {
            let kind = record["type"].as_str().unwrap();
            match record["subtype"].as_str() {
                Some(subtype) => format!("{kind}/{subtype}"),
                None => kind.to_owned(),
            }
        })
        .collect();
    assert_eq!(json!(kinds), expect["records"]);
    assert_eq!(run.result(1)["content"], expect["toolResult"][0]["text"]);
    assert!(run
        .log
        .iter()
        .any(|record| record["type"] == "event" && record["data"] == LIST_CHANGED_NOTE));
    // The init record and the first request's deferred-tool list end with mcp__peer__echo.
    run.connected();
    let (first, second) = (&run.bodies[0], &run.bodies[1]);
    assert_eq!(first["tools"], second["tools"]);
    assert_eq!(
        message_text(&second["messages"][1]),
        message_text(&first["messages"][1])
    );
    // The start-up of mcp-http-client-lifecycle-print, then tools/call id 2 on conn 2.
    run.lifecycle_requests(&run.requests[..6], false, &[]);
    run
}

#[test]
fn list_change_of_an_undeclared_server_gets_no_reaction() {
    let run = list_changed(0);
    run.lifecycle(false, &[]);
    assert_eq!(
        roles(&run.bodies[1]),
        ["user", "system", "assistant", "user"]
    );
}

fn declared_list_change(index: usize) {
    let fixture: Value = serde_json::from_str(LIST_CHANGED).unwrap();
    let run = list_changed(index);
    let expect = &fixture["cases"][1]["expect"];
    assert_eq!(run.requests.len(), 7);
    let (call, relist) = (&run.requests[5], &run.requests[6]);
    assert_eq!(
        relist["msg"],
        json!({"method":"tools/list","jsonrpc":"2.0","id":3})
    );
    assert_eq!(relist["conn"], 3);
    assert_eq!(relist["headers"], run.requests[4]["headers"]);
    let at = |found: &dyn Fn(&Value) -> bool| run.log.iter().position(found).unwrap();
    let notified = at(&|r| r["type"] == "event" && r["data"] == LIST_CHANGED_NOTE);
    let listed = at(&|r| r["type"] == "request" && r["seq"] == relist["seq"]);
    let answered = at(&|r| r["type"] == "response" && r["seq"] == call["seq"]);
    assert!(notified < listed && listed < answered);

    let announcement = expect["providerRequests"]
        .as_str()
        .unwrap()
        .split_once("whose only text is '")
        .unwrap()
        .1
        .split_once("'. It names")
        .unwrap()
        .0
        .replace("\\n", "\n");
    let second = &run.bodies[1];
    assert_eq!(
        roles(second),
        ["user", "system", "assistant", "user", "system"]
    );
    assert_eq!(second["messages"][3]["content"][0]["type"], "tool_result");
    assert_eq!(message_text(&second["messages"][4]), announcement);
    assert!(!message_text(&second["messages"][1]).contains("mcp__peer__approve"));
    for (key, value) in expect["result"].as_object().unwrap() {
        assert_eq!(&run.records.last().unwrap()[key], value, "{key}");
    }
}

#[test]
fn declared_list_change_lists_again_during_the_call() {
    declared_list_change(1);
}

#[test]
fn declared_list_change_with_event_stream_answers() {
    declared_list_change(2);
}

/// A server that declares tools.listChanged but never says its list changed gets the requests of
/// the lifecycle replay and no other.
#[test]
fn declared_server_without_a_change_gets_no_new_request() {
    let run = launch_timed(&json!({"peerArgs":["--declare-list-changed"]}));
    run.lifecycle(false, &[]);
    assert_eq!(
        roles(&run.bodies[1]),
        ["user", "system", "assistant", "user"]
    );
}
