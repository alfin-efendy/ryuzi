//! The loopback recording stand-in for the Anthropic Messages API and the OpenAI Chat Completions
//! API, `tools/mock-provider`, as the print fixtures were measured against it (seam S3).

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use serde_json::{json, Value};

use super::json::{quote, Json};

/// A running mock that logs every request it receives.
pub struct MockProvider {
    child: Child,
    port: u16,
    log: PathBuf,
}

impl MockProvider {
    /// Starts the mock on a free loopback port. It answers every Messages request with `reply`,
    /// streamed when the request asks for a stream, and logs to `mock.jsonl` in `dir`.
    pub fn start(dir: &Path, reply: &str) -> MockProvider {
        MockProvider::start_with(dir, &["--reply", reply])
    }

    /// Starts the mock with `args`, its options other than `--log` (README), logging to
    /// `mock.jsonl` in `dir`.
    pub fn start_with(dir: &Path, args: &[&str]) -> MockProvider {
        let log = dir.join("mock.jsonl");
        let mut child = Command::new(binary())
            .arg("--log")
            .arg(&log)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start the mock provider");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .expect("read the mock's address");
        let port = line
            .trim_end()
            .strip_prefix("listening http://127.0.0.1:")
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("unexpected mock banner: {line:?}"));
        MockProvider { child, port, log }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// A live process the test owns, for seeding a Session registration.
    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    /// The base URL a client points at the mock.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// As HTTPS_PROXY the mock refuses CONNECT with 404, so the public
    /// catalog finishes without waiting for the discovery timeout.
    pub fn assert_opencode_tunnels(self, expected: usize) {
        let requests = self.finish();
        assert_eq!(requests.len(), expected);
        for request in requests {
            assert_eq!(request["method"].str(), "CONNECT");
            assert_eq!(request["target"].str(), "opencode.ai:443");
        }
    }

    /// The base URL an OpenAI client points at the mock: OpenAI base URLs include `/v1`.
    pub fn openai_base_url(&self) -> String {
        format!("{}/v1", self.base_url())
    }

    /// Every record the mock has logged so far: requests, events, ticks and responses.
    pub fn log(&self) -> Vec<Json> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(Json::parse)
            .collect()
    }

    /// Releases `n` held stream events (`--manual-ticks`).
    pub fn tick(&self, n: usize) {
        self.control(&format!("/__mock/tick?n={n}"));
    }

    fn control(&self, target: &str) {
        if let Ok(mut control) = TcpStream::connect(("127.0.0.1", self.port)) {
            let request = format!(
                "POST {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\
                 Connection: close\r\n\r\n"
            );
            let _ = control.write_all(request.as_bytes());
            let _ = control.read_to_end(&mut Vec::new());
        }
    }

    /// Sends a streamed request of the conversation `messages` on a connection of its own and
    /// leaves its reply unread: for a test that sends requests in an order of its own, such as the
    /// losing one of a race, and reads the replies after ([`Asked::answer`]).
    pub fn send(&self, messages: Value) -> Asked {
        let body = json!({"model":"claude-opus-5-5","max_tokens":64,"stream":true,
            "messages":messages})
        .to_string();
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        write!(
            stream,
            "POST /v1/messages HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\n\
             content-length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        Asked(stream)
    }

    /// [`send`](MockProvider::send) and [`Asked::answer`] in one.
    pub fn ask(&self, messages: Value) -> (u16, String) {
        self.send(messages).answer()
    }

    /// Stops the mock and returns the requests it logged, in the order they arrived.
    pub fn finish(self) -> Vec<Json> {
        self.finish_log()
            .into_iter()
            .filter(|record| record["type"].str() == "request")
            .collect()
    }

    /// Stops the mock and returns every record it logged, in order.
    pub fn finish_log(mut self) -> Vec<Json> {
        self.control("/__mock/shutdown");
        let _ = self.child.wait();
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(Json::parse)
            .collect()
    }
}

/// A request sent to the mock whose reply is still to be read.
pub struct Asked(TcpStream);

impl Asked {
    /// The status of the reply and the text of the first text delta of its stream: no text when
    /// the reply is an error, stops without one, or does not come within 30 s, as a reply the mock
    /// holds does not.
    pub fn answer(self) -> (u16, String) {
        let mut lines = BufReader::new(self.0).lines().map_while(Result::ok);
        let status = lines.next().unwrap_or_default();
        let status: u16 = status
            .split(' ')
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        if status != 200 {
            return (status, String::new());
        }
        for line in lines {
            let Some(data) = line.strip_prefix("data: ") else {
                continue;
            };
            let event: Value = serde_json::from_str(data).unwrap();
            if event["delta"]["type"] == "text_delta" {
                return (status, event["delta"]["text"].as_str().unwrap().to_owned());
            }
            if event["type"] == "message_stop" {
                break;
            }
        }
        (status, String::new())
    }
}

impl Drop for MockProvider {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A queued mock script (`--queue-events`) of six events: one tool_use block of `name` with
/// `input` (JSON text), then `tool_use` as the stop reason (the shape of
/// fixtures/authorization/bash-default-deny-print.json).
pub fn tool_use_script(message: &str, id: &str, name: &str, input: &str) -> String {
    let events = [
        format!(
            r#"{{"type":"message_start","message":{{"id":"{message}","type":"message","role":"assistant","model":"{{{{model}}}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{{"input_tokens":12,"output_tokens":1}}}}}}"#
        ),
        format!(
            r#"{{"type":"content_block_start","index":0,"content_block":{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}}}"#
        ),
        format!(
            r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"input_json_delta","partial_json":{}}}}}"#,
            quote(input)
        ),
        r#"{"type":"content_block_stop","index":0}"#.to_owned(),
        r#"{"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":5}}"#.to_owned(),
        r#"{"type":"message_stop"}"#.to_owned(),
    ];
    script(&events)
}

/// A queued mock script (`--queue-events`) of one reply holding a tool_use block for each
/// (id, name, input) of `calls`, then `tool_use` as the stop reason: 3 + 3 * `calls` events.
pub fn tool_uses_script(message: &str, calls: &[(&str, &str, &str)]) -> String {
    let mut events = vec![format!(
        r#"{{"type":"message_start","message":{{"id":"{message}","type":"message","role":"assistant","model":"{{{{model}}}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{{"input_tokens":12,"output_tokens":1}}}}}}"#
    )];
    for (index, (id, name, input)) in calls.iter().enumerate() {
        events.extend([
            format!(
                r#"{{"type":"content_block_start","index":{index},"content_block":{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}}}"#
            ),
            format!(
                r#"{{"type":"content_block_delta","index":{index},"delta":{{"type":"input_json_delta","partial_json":{}}}}}"#,
                quote(input)
            ),
            format!(r#"{{"type":"content_block_stop","index":{index}}}"#),
        ]);
    }
    events.extend([
        r#"{"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":5}}"#.to_owned(),
        r#"{"type":"message_stop"}"#.to_owned(),
    ]);
    script(&events)
}

/// A queued mock script (`--queue-events`) of one text block, `text`, ending the turn: the
/// default stream's shape with the text in one delta.
pub fn text_script(message: &str, text: &str) -> String {
    let events = [
        format!(
            r#"{{"type":"message_start","message":{{"id":"{message}","type":"message","role":"assistant","model":"{{{{model}}}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{{"input_tokens":12,"output_tokens":1}}}}}}"#
        ),
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#
            .to_owned(),
        format!(
            r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":{}}}}}"#,
            quote(text)
        ),
        r#"{"type":"content_block_stop","index":0}"#.to_owned(),
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":5}}"#.to_owned(),
        r#"{"type":"message_stop"}"#.to_owned(),
    ];
    script(&events)
}

/// The SSE text of `events`, each named by its type.
fn script(events: &[String]) -> String {
    events
        .iter()
        .map(|data| {
            let kind = Json::parse(&data.replace("{{model}}", "m"))["type"]
                .str()
                .to_owned();
            format!("event: {kind}\ndata: {data}\n\n")
        })
        .collect()
}

/// Builds `tools/mock-provider` into its own target directory once per test run.
fn binary() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/mock-provider");
        let target = package.join("target");
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args([
                "build",
                "--release",
                "--locked",
                "--quiet",
                "--manifest-path",
            ])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .expect("run cargo to build the mock provider");
        assert!(
            status.success(),
            "building the mock provider failed: {status}"
        );
        target
            .join("release")
            .join(format!("mock-provider{}", env::consts::EXE_SUFFIX))
    })
}
