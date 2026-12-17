//! Loopback MCP receiver shared by the print and interactive WebSearch checks.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

pub const ENDPOINT: &str = "RYUZI_EXA_URL";
pub const BIRD: &str = "Title: Heron\nURL: https://example.org/birds\nPublished: 2026-12-01\nAuthor: N/A\nHighlights:\nA garden visitor.";
pub const ANSWER: &str = concat!(
    "Web search results for query: \"garden birds\"\n\n",
    "Links: [{\"title\":\"Heron\",\"url\":\"https://example.org/birds\"}]\n\n",
    "Heron\nhttps://example.org/birds\n2026-12-01\nA garden visitor.\n\n\n",
    "REMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
);

pub fn openai_call() -> String {
    let call = json!({"index":0,"id":"toolu_search","type":"function","function":{
        "name":"WebSearch","arguments":r#"{"query":"garden birds"}"#
    }});
    let chunk = |delta: Value, reason: Value| {
        let event = json!({"id":"chatcmpl-search","object":"chat.completion.chunk","created":1,
            "model":"gpt-mock","choices":[{"index":0,"delta":delta,"finish_reason":reason}]});
        format!("data: {event}\n\n")
    };
    chunk(json!({"role":"assistant","tool_calls":[call]}), Value::Null)
        + &chunk(json!({}), json!("tool_calls"))
        + "data: [DONE]\n\n"
}

pub struct Service {
    pub url: String,
    stop: mpsc::Sender<()>,
    worker: thread::JoinHandle<Vec<(String, Value)>>,
}

impl Service {
    pub fn new(text: &str) -> Self {
        Self::with_result(json!({"content":[{"type":"text","text":text}]}))
    }

    pub fn with_result(result: Value) -> Self {
        let answer = json!({"jsonrpc":"2.0","id":1,"result":result});
        let body = format!("event: message\ndata: {answer}\n\n");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let (stop, done) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut requests = Vec::new();
            loop {
                let socket = match listener.accept() {
                    Ok((socket, _)) => socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if matches!(
                            done.recv_timeout(Duration::from_millis(10)),
                            Err(mpsc::RecvTimeoutError::Timeout)
                        ) {
                            continue;
                        }
                        return requests;
                    }
                    Err(error) => panic!("{error}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                if head.starts_with("POST /mcp/assert-idle HTTP/1.1\r\n") {
                    assert!(requests.is_empty(), "search sent before approval");
                    reader
                        .get_mut()
                        .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
                        .unwrap();
                    continue;
                }
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "))
                    .unwrap();
                let mut bytes = vec![0; length.parse().unwrap()];
                reader.read_exact(&mut bytes).unwrap();
                requests.push((head, serde_json::from_slice(&bytes).unwrap()));
                write!(reader.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        Self { url, stop, worker }
    }

    pub fn check(self, allowed: bool, key: Option<&str>, domains: Option<&str>) {
        self.stop.send(()).unwrap();
        let requests = self.worker.join().unwrap();
        assert_eq!(requests.len(), usize::from(allowed));
        if !allowed {
            return;
        }
        let (head, body) = &requests[0];
        let mut args = json!({"query":"garden birds","numResults":8});
        let (path, name) = if let Some(filter) = domains {
            args[filter] = json!(["example.org"]);
            (
                "/mcp?tools=web_search_advanced_exa",
                "web_search_advanced_exa",
            )
        } else {
            ("/mcp", "web_search_exa")
        };
        assert_eq!(
            head.lines().next().unwrap(),
            format!("POST {path} HTTP/1.1")
        );
        assert!(head.contains("Content-Type: application/json\r\n"));
        assert!(head.contains("Accept: application/json, text/event-stream\r\n"));
        assert!(head.contains(concat!(
            "User-Agent: ryuzi/",
            env!("CARGO_PKG_VERSION"),
            "\r\n"
        )));
        assert_eq!(
            head.lines()
                .find_map(|line| line.strip_prefix("x-api-key: ")),
            key
        );
        assert_eq!(head.lines().count(), 7 + usize::from(key.is_some()));
        assert_eq!(
            *body,
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})
        );
    }
}
