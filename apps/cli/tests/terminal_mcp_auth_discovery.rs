#![cfg(windows)]

mod common;

use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{exit_by_ctrl_c_twice, keys, sleep, text, wait_for, Probe, PRODUCT, VERSION};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
const FIXTURE: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json");

// The fixture's discovery exchange, with the slow case gated by the first Model request.
fn peer(listener: TcpListener, first_request: Option<&Path>) {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    let socket = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "no MCP startup request");
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{error}"),
        }
    };
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let mut reader = BufReader::new(socket);
    for (method, target, body) in [
        ("POST", "/mcp", String::new()),
        (
            "GET",
            "/.well-known/oauth-protected-resource/mcp",
            json!({"resource":format!("{origin}/mcp"),"authorization_servers":[origin]})
                .to_string(),
        ),
        (
            "GET",
            "/.well-known/oauth-authorization-server",
            json!({"issuer":origin,"authorization_endpoint":format!("{origin}/authorize"),
                "token_endpoint":format!("{origin}/token"),
                "registration_endpoint":format!("{origin}/register")})
            .to_string(),
        ),
    ] {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim_end(), format!("{method} {target} HTTP/1.1"));
        let mut length = 0;
        loop {
            line.clear();
            reader.read_line(&mut line).unwrap();
            if line.trim_end().is_empty() {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                length = value.trim().parse().unwrap();
            }
        }
        reader.read_exact(&mut vec![0; length]).unwrap();
        if method == "POST" {
            if let Some(log) = first_request {
                while !fs::read_to_string(log).is_ok_and(|text| text.contains("First prompt.")) {
                    assert!(Instant::now() < deadline, "prompt waited for MCP startup");
                    thread::sleep(Duration::from_millis(10));
                }
            }
            write!(reader.get_mut(), "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Bearer error=\"invalid_token\", resource_metadata=\"{origin}/.well-known/oauth-protected-resource/mcp\"\r\nContent-Length: 0\r\n\r\n").unwrap();
        } else {
            write!(reader.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
    }
}

fn replay(case: &str) -> Vec<Value> {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let names = fixture["expected"]["deferredSignInTools"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    let probe = Probe::new();
    let ws = probe.dir("home/ws");
    probe.seed_profile(&[&ws]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    fs::write(
        ws.join("mcp-config.json"),
        json!({"mcpServers":{"peer":{"type":"http",
        "url":format!("http://{}/mcp",listener.local_addr().unwrap())}}})
        .to_string(),
    )
    .unwrap();
    let mock_dir = probe.dir("mock");
    let slow = case == "slow-start";
    let search = case == "search";
    let mut scripts = Vec::new();
    if search {
        scripts.push(tool_use_script(
            "msg_search",
            "search",
            "ToolSearch",
            &json!({"query":format!("select:{}",names.join(","))}).to_string(),
        ));
    }
    scripts.push(text_script("msg_first", "FIRST_DONE"));
    if !search {
        scripts.push(text_script("msg_second", "SECOND_DONE"));
        if slow {
            scripts.push(text_script("msg_third", "THIRD_DONE"));
        }
    }
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (i, script) in scripts.iter().enumerate() {
        let path = mock_dir.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock = MockProvider::start_with(
        &mock_dir,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let worker = thread::spawn(move || {
        let log = mock_dir.join("mock.jsonl");
        peer(listener, slow.then_some(log.as_path()));
    });
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    if !slow {
        steps.push(sleep("startup", 2000));
    }
    steps.extend([
        text("first", "First prompt."),
        keys("submit", &["Enter"]),
        wait_for("first_done", "FIRST_DONE"),
    ]);
    if !search {
        steps.extend([
            sleep("settled", 2000),
            text("second", "Second prompt."),
            keys("submit_second", &["Enter"]),
            wait_for("second_done", "SECOND_DONE"),
        ]);
        if slow {
            steps.extend([
                text("third", "Third prompt."),
                keys("submit_third", &["Enter"]),
                wait_for("third_done", "THIRD_DONE"),
            ]);
        }
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--mcp-config", "mcp-config.json", "--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(
        cap.exit_code(),
        0,
        "shell must accept the fixture's HTTP declaration"
    );
    worker.join().unwrap();
    mock.finish()
        .iter()
        .map(|r| serde_json::from_str::<Value>(r["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL)
        .collect()
}

fn message_text(message: &Value) -> String {
    message["content"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            message["content"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
}

fn check_common(requests: &[Value], stable_tools: bool) {
    for body in requests {
        assert_eq!(body["system"], requests[0]["system"]);
        if stable_tools {
            assert_eq!(body["tools"], requests[0]["tools"]);
        }
        let text = body.to_string();
        assert!(!text.contains("These MCP servers need a sign-in"));
        assert!(!text.contains("require authentication before their tools can be used"));
        assert!(!text.contains("This Session is not interactive"));
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn fast_start() {
    let requests = replay("fast-start");
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let expected = &fixture["expected"]["requests"]["fast-start"];
    assert_eq!(requests.len(), expected.as_array().unwrap().len());
    let names = expected[0]["deferredTools"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|name| name.starts_with("mcp__"))
        .collect::<Vec<_>>()
        .join("\n");
    let context = &requests[0]["messages"][1];
    assert_eq!(context["role"], "system");
    assert!(message_text(context).ends_with(&names));
    assert!(!message_text(context).contains("still connecting"));
    assert_eq!(
        message_text(context),
        message_text(&requests[1]["messages"][1])
    );
    assert!(!requests[0]["tools"].to_string().contains("mcp__peer__"));
    check_common(&requests, true);
}

#[test]
#[ignore = "pseudo-console lane"]
fn slow_start() {
    let requests = replay("slow-start");
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let expected = &fixture["expected"]["requests"]["slow-start"];
    assert_eq!(requests.len(), expected.as_array().unwrap().len());
    let context = &requests[0]["messages"][1];
    assert_eq!(context["role"], "system");
    assert!(message_text(context).contains("still connecting"));
    assert!(message_text(context).contains("peer"));
    assert!(!message_text(context).contains("mcp__peer__authenticate"));
    let second = requests[1]["messages"].as_array().unwrap();
    assert_eq!(second[1]["role"], "system");
    assert_eq!(message_text(&second[1]), message_text(context));
    assert_eq!(second[second.len() - 2]["role"], "user");
    assert!(message_text(&second[second.len() - 2]).contains("Second prompt."));
    assert_eq!(second.last().unwrap()["role"], "system");
    let names = expected[1]["addedSystemMessage"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|name| name.starts_with("mcp__"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(message_text(second.last().unwrap()).ends_with(&names));
    let third = requests[2]["messages"].as_array().unwrap();
    for (before, after) in second.iter().zip(third) {
        assert_eq!(before["role"], after["role"]);
        assert_eq!(message_text(before), message_text(after));
    }
    assert_eq!(third.len(), second.len() + 2);
    check_common(&requests, true);
}

#[test]
#[ignore = "pseudo-console lane"]
fn search() {
    let requests = replay("search");
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let expected = fixture["expected"]["deferredSignInTools"]["tools"]
        .as_array()
        .unwrap();
    assert_eq!(requests.len(), 2);
    assert!(!requests[0]["tools"].to_string().contains("mcp__peer__"));
    for definition in expected {
        let tool = requests[1]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == definition["name"])
            .expect("ToolSearch loads the sign-in tool");
        assert_eq!(tool["input_schema"], definition["input_schema"]);
        // ADR 0058 loads deferred tools as ordinary definitions on every Provider.
        assert!(tool.get("defer_loading").is_none());
    }
    let result = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["role"] == "user")
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == "search")
        .expect("ToolSearch result before the follow-up");
    let result_text = message_text(result);
    let loaded: Vec<Value> = result_text
        .lines()
        .filter_map(|line| {
            let definition = line
                .strip_prefix("<function>")?
                .strip_suffix("</function>")?;
            Some(serde_json::from_str(definition).unwrap())
        })
        .collect();
    assert_eq!(loaded.len(), expected.len());
    for (loaded, expected) in loaded.iter().zip(expected) {
        assert_eq!(loaded["name"], expected["name"]);
        assert_eq!(loaded["parameters"], expected["input_schema"]);
    }
    check_common(&requests, false);
}
