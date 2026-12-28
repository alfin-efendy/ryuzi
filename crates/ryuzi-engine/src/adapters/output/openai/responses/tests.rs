use super::super::valid_codex_version;
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::json;

use crate::application::{chat::Chat, tools::ToolSpec};
use crate::domain::{
    action::ToolResult,
    context::{Context, SystemBlock},
    session::Message,
    turn::Block,
};

const TIMEOUT: Duration = Duration::from_secs(5);
const TOKEN: &str = "fixture-chatgpt-token";

pub(super) struct RequestRecord {
    head: String,
    json: Value,
}

fn incoming(reader: &mut BufReader<TcpStream>) -> RequestRecord {
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut head).unwrap(), 0);
    }
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .unwrap()
        .parse()
        .unwrap();
    let mut incoming = vec![0; length];
    reader.read_exact(&mut incoming).unwrap();
    RequestRecord {
        head,
        json: serde_json::from_slice(&incoming).unwrap(),
    }
}

pub(super) fn mock(replies: Vec<(&str, String)>) -> (Endpoint, JoinHandle<Vec<RequestRecord>>) {
    let replies: Vec<_> = replies
        .into_iter()
        .map(|(head, body)| (head.to_owned(), body))
        .collect();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint =
        Endpoint::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    let worker = thread::spawn(move || {
        replies.into_iter().map(|(status, body)| {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut reader = BufReader::new(socket);
            let record = incoming(&mut reader);
            if status.is_empty() {
                return record; // Close before the response head.
            }
            let content_type = if status.starts_with("200 OK") { "text/event-stream" } else { "application/json" };
            write!(reader.get_mut(),
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nX-Request-Id: fixture-id\r\nX-Should-Retry: true\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ).unwrap();
            record
        }).collect()
    });
    (endpoint, worker)
}

fn request() -> Request {
    Request {
        model: "fixture-model".into(),
        messages: vec![Message::User("Inspect the files.".into())],
        tools: vec![ToolSpec {
            name: "Read",
            description: "Read a file.",
            schema: r#"{"type":"object","properties":{"file_path":{"type":"string"}},"required":["file_path"]}"#,
        }],
        context: Context {
            compacting: false,
            compaction_attempts: 0,
            system: vec![SystemBlock {
                text: "Local instructions.".into(),
                cached: false,
            }],
            reminders: vec!["A reminder.".into()],
            environment: Some("Environment facts.".into()),
        }
        .into(),
    }
}

#[test]
fn a_compacted_history_opens_with_the_summary_and_keeps_the_environment_after_the_prompt() {
    // The summary is the first user item; the reminders belong to the next prompt, and
    // the environment follows that prompt as system (Zen) or developer (Codex).
    let mut request = request();
    request.messages = vec![
        Message::Summary("Earlier turns were condensed.".into()),
        Message::Assistant("Reply two.".into()),
        Message::User("Next prompt.".into()),
    ];
    let credential = Credential::api_key(TOKEN);
    for (access, environment_role, codex) in [
        (Access::Zen, "system", false),
        (Access::Codex(&credential, None), "developer", true),
    ] {
        let body: Value =
            serde_json::from_str(&input::body(&request, None, true, access, None).unwrap())
                .unwrap();
        let items = body["input"].as_array().unwrap();
        if codex {
            assert_eq!(items.len(), 5, "{body}");
            assert_eq!(items[0]["role"], "developer", "{body}");
            assert_eq!(
                items[0]["content"][0]["text"], "Local instructions.",
                "{body}"
            );
            let items = &items[1..];
            assert_eq!(
                items[0]["content"][0]["text"],
                "Earlier turns were condensed."
            );
            assert_eq!(items[1]["content"][0]["text"], "Reply two.");
            assert_eq!(items[1]["content"][0]["type"], "output_text");
            assert_eq!(
                items[2]["content"][0]["text"],
                "A reminder.\n\nNext prompt."
            );
            assert_eq!(items[3]["role"], environment_role);
            assert_eq!(items[3]["content"][0]["text"], "Environment facts.");
        } else {
            assert_eq!(items.len(), 4, "{body}");
            assert_eq!(items[0]["role"], "user", "{body}");
            assert_eq!(
                items[0]["content"], "Earlier turns were condensed.",
                "{body}"
            );
            assert_eq!(items[1]["role"], "assistant", "{body}");
            assert_eq!(items[1]["content"], "Reply two.", "{body}");
            assert_eq!(items[2]["role"], "user", "{body}");
            assert_eq!(items[2]["content"], "A reminder.\n\nNext prompt.", "{body}");
            assert_eq!(items[3]["role"], environment_role, "{body}");
            assert_eq!(items[3]["content"], "Environment facts.", "{body}");
        }
    }
}

fn sse(events: &[Value]) -> (&'static str, String) {
    (
        "200 OK",
        events
            .iter()
            .map(|event| format!("data: {event}\n\n"))
            .collect(),
    )
}

fn final_text(text: &str) -> Value {
    json!({"type":"response.completed","response":{
        "id":"resp_test","model":"actual-model",
        "output":[{"type":"message","content":[{"type":"output_text","text":text}]}]
    }})
}

#[test]
fn zen_streams_parallel_calls_and_sends_results_with_their_call_ids() {
    let (endpoint, worker) = mock(vec![
        sse(&[
            json!({"type":"response.created","response":{"id":"resp_test","model":"actual-model"}}),
            json!({"type":"response.reasoning_summary_text.delta","output_index":0,"summary_index":0,"delta":"Think."}),
            json!({"type":"response.output_text.delta","output_index":1,"content_index":0,"delta":"Reading."}),
            json!({"type":"response.output_text.done","output_index":1,"content_index":0,"text":"Reading."}),
            json!({"type":"response.output_item.added","output_index":2,"item":{"type":"function_call","id":"fc_a","call_id":"call_a","name":"Read","arguments":""}}),
            json!({"type":"response.output_item.added","output_index":3,"item":{"type":"function_call","id":"fc_b","call_id":"call_b","name":"Read","arguments":""}}),
            json!({"type":"response.function_call_arguments.delta","output_index":2,"item_id":"fc_a","delta":"{\"file_path\":"}),
            json!({"type":"response.function_call_arguments.delta","output_index":3,"item_id":"fc_b","delta":"{\"file_path\":\"b\"}"}),
            json!({"type":"response.function_call_arguments.delta","output_index":2,"item_id":"fc_a","delta":"\"a\"}"}),
            json!({"type":"response.output_item.done","output_index":3,"item":{"type":"function_call","id":"fc_b","call_id":"call_b","name":"Read","arguments":"{\"file_path\":\"b\"}"}}),
            json!({"type":"response.function_call_arguments.done","output_index":2,"item_id":"fc_a","arguments":"{\"file_path\":\"a\"}"}),
            json!({"type":"response.completed","response":{"usage":{"input_tokens":20,"output_tokens":9,"input_tokens_details":{"cached_tokens":5},"output_tokens_details":{"reasoning_tokens":2}}}}),
        ]),
        sse(&[final_text("Done.")]),
    ]);
    let target = Target {
        endpoint: &endpoint,
        access: Access::Zen,
    };
    let mut request = request();
    let mut deltas = Vec::new();
    let mut events = Vec::new();
    let interrupt = Interrupt::default();
    let reply = send_to(
        target,
        &request,
        &mut |d| deltas.push(d),
        &mut |e| events.push(e),
        &interrupt,
    )
    .unwrap();
    assert_eq!(reply.model, request.model);
    assert_eq!(reply.text, "Reading.");
    assert_eq!(reply.stop_reason.as_deref(), Some("tool_use"));
    assert_eq!(
        (
            reply.usage.input_tokens,
            reply.usage.cache_read_input_tokens,
            reply.usage.output_tokens,
            reply.usage.thinking_tokens
        ),
        (15, 5, 9, 2)
    );
    assert_eq!(reply.requests, 1);
    let calls: Vec<_> = reply
        .content
        .iter()
        .filter_map(|block| match block {
            Content::ToolUse(call) => Some((call.id.as_str(), call.text("file_path").unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(calls, [("call_a", "a"), ("call_b", "b")]);
    assert!(deltas.contains(&Delta::Text("Reading.".into())));
    assert!(deltas.contains(&Delta::ToolInput("\"a\"}".into())));
    assert_eq!(
        deltas
            .iter()
            .filter(|d| matches!(d, Delta::ToolUse(_)))
            .count(),
        2
    );
    assert!(events.iter().any(|e| matches!(e, Event::Block(part)
        if part.request_id.as_deref() == Some("fixture-id") && part.model == "actual-model"
        && matches!(&part.block, Block::Thinking { thinking, .. } if thinking == "Think."))));

    request
        .messages
        .push(Message::AssistantBlocks(reply.content));
    request.messages.push(Message::UserBlocks(vec![
        Content::ToolResult(ToolResult::ran("call_a", "first output", None)),
        Content::ToolResult(ToolResult::ran("call_b", "second output", None)),
    ]));
    let next = send_to(target, &request, &mut |_| {}, &mut |_| {}, &interrupt).unwrap();
    assert_eq!(next.text, "Done.");
    let requests = worker.join().unwrap();
    assert!(requests[0]
        .head
        .starts_with("POST /v1/responses HTTP/1.1\r\n"));
    assert!(requests[0]
        .head
        .contains("Authorization: Bearer public\r\n"));
    assert!(requests[0]
        .head
        .contains("User-Agent: opencode/latest/2.0.26/cli\r\n"));
    assert!(requests[0].head.contains("x-opencode-session: ses_"));
    assert_eq!(requests[0].json["tools"][0]["name"], "Read");
    assert_eq!(requests[0].json["instructions"], "Local instructions.");
    assert_eq!(requests[1].json["store"], false);
    let items = requests[1].json["input"].as_array().unwrap();
    assert!(items
        .iter()
        .any(|item| item["type"] == "function_call" && item["call_id"] == "call_a"));
    assert!(items
        .iter()
        .any(|item| item["type"] == "function_call_output"
            && item["call_id"] == "call_b"
            && item["output"] == "second output"));
    assert!(!requests[1].json.to_string().contains("fc_a"));
}

#[test]
fn opencode_free_429_explicit_refusal_overrides_the_retry_header() {
    let (endpoint, worker) = mock(vec![(
        "429 Too Many Requests",
        json!({"name":"FreeUsageLimitError","error":{"message":"Service overloaded."}}).to_string(),
    )]);
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Zen,
        },
        &request(),
        &mut |_| {},
        &mut |event| assert!(!matches!(event, Event::Retry(_)), "unexpected retry"),
        &Interrupt::default(),
    );
    let Err(TurnError::Answered(answer)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
    assert_eq!(answer.should_retry.as_deref(), Some("false"));
    assert_eq!(answer.request_id.as_deref(), Some("fixture-id"));
    assert_eq!(worker.join().unwrap().len(), 1);
}

/// The free lane refuses `stream: false`, so even the retry engine's unstreamed
/// last resort goes out streamed on Zen.
#[test]
fn zen_unstreamed_exchange_still_streams() {
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let target = Target {
        endpoint: &endpoint,
        access: Access::Zen,
    };
    let interrupt = Interrupt::default();
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let reply = exchange(
        target,
        &request(),
        None,
        Streaming::Off,
        &mut sinks,
        &interrupt,
        &mut retry::Policy::Standard,
    )
    .unwrap();
    assert_eq!(reply.text, "OK");
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].json["stream"], true);
}

#[test]
fn registered_codex_stream_uses_native_tools_and_codex_identity() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
    key.authorization = Some(std::sync::Arc::new(
        serde_json::json!({"chatgpt_account_id": "acct-9"}),
    ));
    let access = Access::Codex(&key, Some("medium"));
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let endpoint = Endpoint::parse(&format!(
        "http://{}/backend-api/codex",
        endpoint.host_header()
    ))
    .unwrap();
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access,
        },
        &request(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    )
    .unwrap();
    assert_eq!(reply.text, "OK");
    let req = worker.join().unwrap().pop().unwrap();
    assert_eq!(access.base_url(), "https://chatgpt.com/backend-api/codex");
    assert!(req
        .head
        .starts_with("POST /backend-api/codex/responses HTTP/1.1"));
    assert!(req
        .head
        .contains("Authorization: Bearer synthetic-plan\r\n"));
    assert!(req.head.contains("User-Agent: codex_cli_rs/0.177.4 ("));
    assert!(req.head.contains("originator: codex_cli_rs\r\n"));
    assert!(!req.head.contains("OpenAI-Beta:"));
    assert!(req
        .head
        .contains("x-codex-exclude: tools,usage.attribution\r\n"));
    assert!(req.head.contains("x-codex-exclude-stream-fields: delta.sequence_number,reasoning.added.encrypted_content\r\n"));
    let ua = req
        .head
        .lines()
        .find(|s| s.starts_with("User-Agent: "))
        .unwrap();
    assert!(ua.contains(&format!(" {}; ", super::super::os_version())));
    assert!(!ua.split_once(") ").unwrap().1.is_empty());
    assert!(req.head.contains("version: 0.177.4\r\n"));
    assert!(req.head.contains("chatgpt-account-id: acct-9\r\n"));
    assert!(!req.head.contains("session_id: "));
    assert!(req.head.contains("session-id: "));
    assert!(req.head.contains("thread-id: "));
    assert!(req.head.contains("x-client-request-id: "));
    assert!(req.head.contains("x-codex-installation-id: "));
    assert!(req.head.contains("x-codex-window-id: "));
    assert!(req.head.contains("x-codex-turn-metadata: "));
    assert!(!req.head.contains("local-only"));
    assert_eq!(req.json["tools"][0]["name"], "Read");
    assert_eq!(req.json["input"][0]["role"], "developer");
    assert_eq!(
        req.json["input"][0]["content"][0]["text"],
        "Local instructions."
    );
    assert_eq!(req.json["input"][1]["role"], "user");
    assert_eq!(req.json["input"][1]["type"], "message");
    assert_eq!(req.json["input"][1]["content"][0]["type"], "input_text");
    assert_eq!(req.json["reasoning"]["effort"], "medium");
    assert_eq!(req.json["reasoning"]["summary"], "auto");
    assert_eq!(req.json["instructions"], "You are a ChatGPT agent.");
    assert!(req.json["prompt_cache_key"].as_str().is_some());
    assert!(req.json["client_metadata"]["x-codex-installation-id"]
        .as_str()
        .is_some());
    assert!(req.json["client_metadata"]["session_id"].as_str().is_some());
    assert_eq!(req.json["store"], false);
    assert_eq!(req.json["stream"], true);
}

#[test]
fn a_started_stream_without_completion_keeps_tool_calls_unpublished() {
    let request = request();
    let mut stream = Stream::new(Instant::now(), &request, None, Access::Zen);
    let mut deltas = Vec::new();
    let mut sinks = Sinks {
        delta: &mut |d| deltas.push(d),
        event: &mut |_| {},
    };
    let item = json!({"type":"response.output_item.done","output_index":0,"item":{
        "type":"function_call","id":"fc_demo","call_id":"call_demo","name":"Read","arguments":"{}"
    }});
    assert!(!stream.apply(&item.to_string(), &mut sinks).unwrap());
    assert!(stream.apply("[DONE]", &mut sinks).unwrap());
    assert!(matches!(
        stream.finish(&mut sinks),
        Err(TurnError::Dropped { .. })
    ));
    assert!(!deltas.iter().any(|d| matches!(d, Delta::ToolUse(_))));
}

#[test]
fn a_malformed_tool_call_prevents_publication_of_the_entire_batch() {
    let request = request();
    let mut stream = Stream::new(Instant::now(), &request, None, Access::Zen);
    let mut deltas = Vec::new();
    let mut sinks = Sinks {
        delta: &mut |d| deltas.push(d),
        event: &mut |_| {},
    };
    let event = json!({"type":"response.completed","response":{"output":[
        {"type":"function_call","id":"fc_a","call_id":"call_a","name":"Read","arguments":"{}"},
        {"type":"function_call","id":"fc_b","call_id":"call_b","name":"Read","arguments":"[]"}
    ]}});
    assert!(stream.apply(&event.to_string(), &mut sinks).unwrap());
    assert!(
        matches!(stream.finish(&mut sinks), Err(TurnError::Failed(reason)) if reason.contains("JSON object"))
    );
    assert!(!deltas.iter().any(|d| matches!(d, Delta::ToolUse(_))));
}

#[test]
fn codex_lite_moves_tools_and_instructions_into_the_input_prefix() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
    let mut request = request();
    request.model = "gpt-6.2-sol".into();
    let identity = CodexIdentity::for_request(&request, &RequestTurn::new("one".into()), &key);
    assert!(identity.lite);
    let body: Value = serde_json::from_str(
        &input::body(
            &request,
            None,
            true,
            Access::Codex(&key, None),
            Some(&identity),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(body["instructions"], "");
    assert!(body["tools"].is_null());
    assert_eq!(body["parallel_tool_calls"], false);
    assert_eq!(body["tool_choice"], "auto");
    assert_eq!(body["reasoning"]["effort"], "medium");
    assert_eq!(body["reasoning"]["context"], "all_turns");
    assert!(body["reasoning"].get("summary").is_none());
    let input = body["input"].as_array().unwrap();
    assert_eq!(input[0]["type"], "additional_tools");
    assert_eq!(input[0]["role"], "developer");
    assert_eq!(input[0]["tools"][0]["name"], "Read");
    assert_eq!(input[1]["type"], "message");
    assert_eq!(input[1]["role"], "developer");
    assert_eq!(input[1]["content"][0]["text"], "Local instructions.");
    assert_eq!(body["prompt_cache_key"], identity.session_id);
    assert_eq!(
        body["client_metadata"]["x-codex-installation-id"],
        identity.installation_id
    );
}

#[test]
fn codex_lite_sends_the_lite_header_and_identity_headers() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
    key.authorization = Some(std::sync::Arc::new(
        serde_json::json!({"chatgpt_account_id": "acct-9"}),
    ));
    let mut request = request();
    request.model = "gpt-6.2-sol".into();
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let endpoint = Endpoint::parse(&format!(
        "http://{}/backend-api/codex",
        endpoint.host_header()
    ))
    .unwrap();
    send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, Some("none")),
        },
        &request,
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    )
    .unwrap();
    let req = worker.join().unwrap().pop().unwrap();
    assert!(req
        .head
        .contains("x-openai-internal-codex-responses-lite: true\r\n"));
    assert!(!req.head.contains("OpenAI-Beta:"));
    assert!(req.head.contains("session-id: "));
    assert!(req.head.contains("x-codex-installation-id: "));
    assert!(req.head.contains("thread-id: "));
    assert!(req.head.contains("x-codex-window-id: "));
    assert_eq!(req.json["reasoning"]["effort"], "low");
    assert_eq!(req.json["include"], json!(["reasoning.encrypted_content"]));
}

#[test]
fn codex_installation_scope() {
    use crate::adapters::output::profile::tests::Scratch;
    let root = Scratch::new("codex-installation");
    let other = Scratch::new("codex-other-installation");
    let profile = root.0.join("new-profile");
    let id = stored_installation_id(profile.clone()).unwrap();
    assert_eq!(stored_installation_id(profile).unwrap(), id);
    assert_ne!(stored_installation_id(other.0.clone()).unwrap(), id);
}

#[test]
fn codex_session_and_turn_scope() {
    let key = Credential::api_key(TOKEN);
    let mut request = request();
    let turn = RequestTurn::new("one".into());
    let first = CodexIdentity::for_request(&request, &turn, &key);
    let second = CodexIdentity::for_request(&request, &RequestTurn::new("two".into()), &key);
    assert_eq!(first.installation_id, second.installation_id);
    assert_ne!(first.session_id, second.session_id);
    request.messages = vec![Message::Summary("Condensed".into())];
    let resumed = CodexIdentity::for_request(&request, &RequestTurn::new("one".into()), &key);
    assert_eq!(first.session_id, resumed.session_id);
    assert_eq!(first.thread_id, resumed.thread_id);
    assert_ne!(first.turn_id, resumed.turn_id);
}

#[test]
fn codex_transient_stream_errors_are_retryable_only_before_output() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
    let access = Access::Codex(&key, None);
    let overloaded = json!({"type": "response.failed", "response": {"error": {
        "code": "server_is_overloaded", "message": "busy"
    }}})
    .to_string();
    let error = transient_codex_error(&overloaded, access, false).unwrap();
    assert!(matches!(&error, TurnError::Answered(answer)
        if answer.status == 503
            && answer.should_retry.as_deref() == Some("true")));
    assert!(transient_codex_error(&overloaded, access, true).is_none());

    let rate = json!({"type": "error", "error": {
        "type": "rate_limit_error", "message": "slow down"
    }})
    .to_string();
    assert!(matches!(
        transient_codex_error(&rate, access, false),
        Some(TurnError::Answered(answer)) if answer.status == 429
    ));
    let terminal = json!({"type": "response.failed", "response": {"error": {
        "code": "invalid_request_error", "message": "bad"
    }}})
    .to_string();
    assert!(transient_codex_error(&terminal, access, false).is_none());
}

#[test]
fn codex_silent_stream_closes_on_idle_or_interrupt() {
    for cancel in [false, true] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let endpoint =
            Endpoint::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
        let stop = Interrupt::default().for_turn(Some(Arc::new(RequestTurn::new("fake".into()))));
        let signal = stop.clone();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            // Bound a missing idle timeout without racing the client's one-second limit.
            socket
                .set_read_timeout(Some(Duration::from_secs(30)))
                .unwrap();
            let mut reader = BufReader::new(socket);
            incoming(&mut reader);
            reader
                .get_mut()
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n")
                .unwrap();
            if cancel {
                signal.set();
            }
            // Winsock may report a reset when the pending read is cancelled.
            match reader.read(&mut [0]) {
                Ok(0) => {}
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
                _ => panic!("expected the client to close the silent stream"),
            }
        });
        let key = Credential::api_key(TOKEN);
        let start = Instant::now();
        let mut policy = retry::Policy::Standard;
        let result = exchange(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            None,
            Streaming::On,
            &mut Sinks {
                delta: &mut |_| {},
                event: &mut |_| {},
            },
            &stop,
            &mut policy,
        );
        if cancel {
            assert!(matches!(result, Err(TurnError::Interrupted)));
        } else {
            assert!(matches!(
                result,
                Err(TurnError::StreamStopped {
                    idle: Some(CODEX_STREAM_IDLE),
                    partial: None
                })
            ));
            assert!(start.elapsed() >= CODEX_STREAM_IDLE);
        }
        server.join().unwrap();
    }
}

#[test]
fn codex_bytes_within_an_event_restart_the_idle_wait() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint =
        Endpoint::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    let server = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(socket);
        incoming(&mut reader);
        let socket = reader.get_mut();
        socket.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        let gap = CODEX_STREAM_IDLE * 3 / 5;
        thread::sleep(gap);
        socket.write_all(b"data: ").unwrap();
        thread::sleep(gap);
        write!(socket, "{}\n\n", final_text("OK")).unwrap();
    });
    let key = Credential::api_key(TOKEN);
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |event| assert!(!matches!(event, Event::Retry(_))),
        &Interrupt::default(),
    );
    assert!(matches!(result, Ok(reply) if reply.text == "OK"));
    server.join().unwrap();
}

#[test]
fn codex_interrupt_ends_a_server_wait_before_resend() {
    let (endpoint, worker) = mock(vec![("503 Busy\r\nRetry-After: 60", "{}".into())]);
    let key = Credential::api_key(TOKEN);
    let stop = Interrupt::default();
    let start = Instant::now();
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |event| {
            if let Event::Retry(wait) = event {
                assert_eq!((wait.attempt, wait.max_retries), (1, 4));
                assert!(wait.delay >= Duration::from_secs(60));
                let signal = stop.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(30));
                    signal.set();
                });
            }
        },
        &stop,
    );
    assert!(matches!(result, Err(TurnError::Interrupted)));
    // Allow scheduling delays but still finish well before the 60-second retry.
    assert!(start.elapsed() < Duration::from_secs(30));
    assert_eq!(worker.join().unwrap().len(), 1);
}

#[test]
fn codex_stopped_stream_after_recovery_retries_only_before_output() {
    let key = Credential::api_key(TOKEN);
    let partial = json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"hi"});
    let (endpoint, worker) = mock(vec![
        ("401 Unauthorized", "{}".into()),
        sse(&[]),
        sse(&[partial]),
    ]);
    let mut waits = Vec::new();
    let result = send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        Sinks {
            delta: &mut |_| {},
            event: &mut |event| {
                if let Event::Retry(wait) = event {
                    waits.push((wait.attempt, wait.max_retries));
                }
            },
        },
        &Interrupt::default(),
        Some(Box::new(|| Ok(Credential::api_key("synthetic-renewed")))),
    );
    assert!(matches!(
        result,
        Err(TurnError::StreamStopped {
            partial: Some(_),
            ..
        })
    ));
    assert_eq!(waits, [(1, 5)]);
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[1..].iter().all(|request| request
        .head
        .contains("Authorization: Bearer synthetic-renewed\r\n")));
}

#[test]
fn codex_stops_after_five_requests_or_six_empty_streams() {
    for (reply, max) in [(("", String::new()), 4), (sse(&[]), 5)] {
        let (endpoint, worker) = mock(vec![reply; max + 1]);
        let key = Credential::api_key(TOKEN);
        let stop = Interrupt::default().for_turn(Some(Arc::new(RequestTurn::new("fake".into()))));
        let mut waits = Vec::new();
        let mut deadlines = Vec::new();
        let result = attempts(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            None,
            &mut Sinks {
                delta: &mut |_| {},
                event: &mut |event| {
                    if let Event::Retry(wait) = event {
                        waits.push((wait.attempt, wait.max_retries));
                    }
                },
            },
            &stop,
            |due, _| {
                deadlines.push(due);
                false
            },
        );
        if max == 4 {
            assert!(matches!(result, Err(TurnError::Unreachable(_))));
        } else {
            assert!(matches!(
                result,
                Err(TurnError::StreamStopped {
                    idle: None,
                    partial: None
                })
            ));
        }
        assert_eq!(deadlines.len(), max);
        let expected: Vec<_> = (1..=max as u32).map(|n| (n, max as u32)).collect();
        assert_eq!(waits, expected);
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), max + 1);
        assert!(requests.iter().all(|r| r.json["stream"] == true));
    }
}

#[test]
fn codex_partial_output_is_never_replayed_or_published_as_a_call() {
    for part in [
        json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"hi"}),
        json!({"type":"response.reasoning_summary_text.delta","output_index":0,"summary_index":0,"delta":"hi"}),
        json!({"type":"response.output_item.done","output_index":0,"item":{"type":"reasoning","encrypted_content":"fake"}}),
        json!({"type":"response.output_item.added","output_index":0,"item":{"type":"function_call"}}),
        json!({"type":"response.function_call_arguments.delta","output_index":0,"delta":"{"}),
    ] {
        let (endpoint, worker) = mock(vec![sse(&[part])]);
        let key = Credential::api_key(TOKEN);
        let result = send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            &mut |delta| {
                assert!(!matches!(
                    delta,
                    Delta::Resent | Delta::Retry(_) | Delta::ToolUse(_)
                ))
            },
            &mut |event| assert!(!matches!(event, Event::Retry(_))),
            &Interrupt::default(),
        );
        assert!(matches!(
            result,
            Err(TurnError::StreamStopped {
                idle: None,
                partial: Some(_)
            })
        ));
        assert_eq!(worker.join().unwrap().len(), 1);
    }
}

#[test]
fn codex_retries_metadata_and_a_sentinel_until_completion() {
    let (endpoint, worker) = mock(vec![
        sse(&[json!({"type":"response.created","response":{}})]),
        ("200 OK", "data: [DONE]\n\n".into()),
        sse(&[final_text("OK")]),
    ]);
    let key = Credential::api_key(TOKEN);
    let mut notices = Vec::new();
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |event| {
            if let Event::Retry(wait) = event {
                notices.push((wait.attempt, wait.max_retries));
            }
        },
        &Interrupt::default(),
    );
    assert!(matches!(reply, Ok(reply) if reply.text == "OK"));
    assert_eq!(notices, [(1, 5), (2, 5)]);
    assert_eq!(worker.join().unwrap().len(), 3);
}

#[test]
fn codex_transient_sse_error_retries_before_output() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
    let error = json!({"type": "response.failed", "response": {"error": {
        "code": "server_is_overloaded", "message": "busy"
    }}});
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: retry", sse(&[error]).1),
        sse(&[final_text("OK")]),
    ]);
    let mut retries = 0;
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |event| {
            if matches!(event, Event::Retry(_)) {
                retries += 1;
            }
        },
        &Interrupt::default(),
    )
    .unwrap();
    assert_eq!(reply.text, "OK");
    assert_eq!(retries, 1);
    let records = worker.join().unwrap();
    assert_eq!(records[0].state(), None);
    assert_eq!(records[1].state(), Some("retry"));
    assert_eq!(records[0].json, records[1].json);
}

#[test]
fn codex_version_override_is_a_safe_dotted_triple() {
    assert!(valid_codex_version("0.177.4"));
    assert!(valid_codex_version("1.0.0"));
    assert!(!valid_codex_version("0.177"));
    assert!(!valid_codex_version("0.177.4-rc1"));
    assert!(!valid_codex_version(" 0.177.4"));
    assert!(!valid_codex_version("9999999999.0.0"));
}

#[test]
fn codex_helpers_get_fresh_sessions() {
    let key = Credential::api_key(TOKEN);
    let (endpoint, worker) = mock(vec![sse(&[final_text("ok")]), sse(&[final_text("ok")])]);
    let interrupt = Interrupt::default();
    for _ in 0..2 {
        send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            &mut |_| {},
            &mut |_| {},
            &interrupt,
        )
        .unwrap();
    }
    let records = worker.join().unwrap();
    assert_ne!(
        records[0].json["prompt_cache_key"],
        records[1].json["prompt_cache_key"]
    );
}

#[test]
fn codex_ordinary_429_retries() {
    let (endpoint, worker) = mock(vec![
        (
            "429 Too Many Requests",
            json!({"error":{"type":"rate_limit_error"}}).to_string(),
        ),
        sse(&[final_text("ok")]),
    ]);
    let key = Credential::api_key(TOKEN);
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    )
    .unwrap();
    assert_eq!(reply.text, "ok");
    let records = worker.join().unwrap();
    assert_eq!(records[0].json, records[1].json);
}

/// The body's tags only give the reason: a 401 that remains after the one refresh refuses the
/// account, and the retry loop never resends a 401 (the mock says X-Should-Retry: true).
#[test]
fn a_codex_401_after_its_refresh_refuses_the_account_whatever_the_body() {
    for body in [
        json!({"error":"invalid_token"}),
        json!({"detail":"Unauthorized"}),
    ] {
        let unauthorized = ("401 Unauthorized", body.to_string());
        let key = Credential::api_key(TOKEN);
        let stop = Interrupt::default();
        let mut retries = 0;
        let recovered = std::cell::Cell::new(0);
        let mut send = |endpoint: &Endpoint, recover: bool| {
            type Recover<'a> = Box<dyn FnOnce() -> Result<Credential, TurnError> + 'a>;
            let renewed = || {
                recovered.set(recovered.get() + 1);
                Ok(Credential::api_key("synthetic-renewed"))
            };
            send_with_recovery(
                Target {
                    endpoint,
                    access: Access::Codex(&key, None),
                },
                &request(),
                Sinks {
                    delta: &mut |part| {
                        if matches!(part, Delta::Retry(_)) {
                            retries += 1;
                            stop.set();
                        }
                    },
                    event: &mut |_| {},
                },
                &stop,
                recover.then(|| Box::new(renewed) as Recover<'_>),
            )
        };
        let (endpoint, worker) = mock(vec![unauthorized.clone()]);
        let first = send(&endpoint, false);
        assert!(
            matches!(first, Err(TurnError::Answered(a)) if a.status == 401 && !a.account_refused)
        );
        assert_eq!(worker.join().unwrap().len(), 1);
        assert_eq!(recovered.get(), 0);
        let (endpoint, worker) = mock(vec![unauthorized.clone(), unauthorized]);
        let second = send(&endpoint, true);
        assert_eq!(recovered.get(), 1);
        assert!(
            matches!(second, Err(TurnError::Answered(a)) if a.status == 401 && a.account_refused && a.should_retry.as_deref() == Some("false"))
        );
        let records = worker.join().unwrap();
        assert_eq!(records.len(), 2);
        assert!(records[1]
            .head
            .contains("Authorization: Bearer synthetic-renewed\r\n"));
        assert_eq!(retries, 0);
    }
}

/// The resend with a renewed token counts among the sends a short helper request may have.
#[test]
fn a_bounded_codex_request_is_resent_after_a_renewal_only_within_its_attempts() {
    use crate::application::retry::{Bounds, RequestTurn};
    let key = Credential::api_key(TOKEN);
    let refused = |status| (status, json!({"error":"invalid_token"}).to_string());
    let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
        effort: "low",
        max_output: 2108,
        attempts: 2,
    });
    let recovered = std::cell::Cell::new(false);
    let (endpoint, worker) = mock(vec![
        refused("503 Service Unavailable"),
        refused("401 Unauthorized"),
    ]);
    let result = send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, Some("low")),
        },
        &request(),
        Sinks {
            delta: &mut |_| {},
            event: &mut |_| {},
        },
        &Interrupt::default().for_turn(Some(std::sync::Arc::new(turn))),
        Some(Box::new(|| {
            recovered.set(true);
            Ok(Credential::api_key("synthetic-renewed"))
        })),
    );
    assert!(!recovered.get(), "{result:?}");
    assert!(matches!(result, Err(TurnError::Answered(answer)) if answer.status == 401));
    assert_eq!(worker.join().unwrap().len(), 2);
}

/// A 401 that is a service restriction is final after one request, with no refresh and no
/// resend, and it does not refuse the account.
#[test]
fn a_codex_401_service_restriction_gets_no_recovery() {
    let key = Credential::api_key(TOKEN);
    let bodies = [
        json!({"error":{"code":"FreeUsageLimitError","message":"limit"}}),
        // A type that alone refuses the account still names no refused account here.
        json!({"error":{"type":"authentication_error","code":"FreeUsageLimitError","message":"limit"}}),
    ];
    for body in bodies {
        let restricted = ("401 Unauthorized", body.to_string());
        let recovered = std::cell::Cell::new(0);
        let mut resends = 0;
        let (endpoint, worker) = mock(vec![restricted.clone()]);
        let result = send_with_recovery(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            Sinks {
                delta: &mut |part| resends += usize::from(matches!(part, Delta::Resent)),
                event: &mut |_| {},
            },
            &Interrupt::default(),
            Some(Box::new(|| {
                recovered.set(recovered.get() + 1);
                Ok(Credential::api_key("synthetic-renewed"))
            })),
        );
        let Err(TurnError::Answered(answer)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(answer.status, 401);
        assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
        assert!(answer.is_service_restriction());
        assert!(!answer.account_refused);
        assert_eq!(recovered.get(), 0);
        assert_eq!(resends, 0);
        assert_eq!(worker.join().unwrap().len(), 1);
    }
}

#[test]
fn codex_interrupt_discards_state_during_recovery_and_before_dispatch() {
    use crate::application::chat::Provider;

    let grant = json!({"plan_provider":"openai","access_token":TOKEN});
    let key = Credential::oauth(grant, None)
        .unwrap()
        .with_access_token(TOKEN.into());
    for before_dispatch in [false, true] {
        let turn = Arc::new(RequestTurn::new("one".into()));
        let stop = Interrupt::default().for_turn(Some(turn.clone()));
        let first = CodexIdentity::for_request(&request(), &turn, &key);
        turn.remember_state(&first.turn_id, "previous");
        let result = if before_dispatch {
            stop.set();
            super::super::OpenAi::new(|_| None).stream(
                &request(),
                &key,
                &mut |_| {},
                &mut |_| {},
                &stop,
            )
        } else {
            let (endpoint, worker) = mock(vec![("401 Unauthorized", "{}".into())]);
            let result = send_with_recovery(
                Target {
                    endpoint: &endpoint,
                    access: Access::Codex(&key, None),
                },
                &request(),
                Sinks {
                    delta: &mut |_| panic!("unexpected resend"),
                    event: &mut |_| {},
                },
                &stop,
                Some(Box::new(|| Err(TurnError::Interrupted))),
            );
            assert_eq!(worker.join().unwrap().len(), 1);
            result
        };
        assert!(matches!(result, Err(TurnError::Interrupted)));
        let next = CodexIdentity::for_request(&request(), &turn, &key);
        assert_ne!(first.turn_id, next.turn_id);
        assert!(next.turn_state.is_none());
    }
}

#[cfg(windows)]
fn codex_store(
    name: &str,
    expiry: u64,
) -> (
    crate::adapters::output::profile::tests::Scratch,
    crate::adapters::output::credentials::Protected,
    Credential,
) {
    use crate::adapters::output::{
        credentials::{Change, Dpapi, Protected},
        profile::tests::Scratch,
    };
    let scratch = Scratch::new(name);
    let mut store = Protected::at(Some(scratch.0.join("synthetic.json")), Dpapi);
    let grant = json!({
        "plan_provider":"openai","chatgpt_account_id":"acct-1",
        "client_id":"app_EMoamEEZ73f0CkXaXp7hrann","scope":"openid profile email offline_access",
        "access_token":TOKEN,"refresh_token":"synthetic-refresh","expires_at":expiry
    });
    let original = Credential::oauth(grant, None).unwrap();
    store
        .change("openai", Change::Add("one", &original, false))
        .unwrap();
    let saved = store.named("openai", "one").unwrap();
    (scratch, store, saved)
}

#[cfg(windows)]
#[test]
fn codex_escape_while_waiting_for_the_refresh_lock() {
    let (scratch, store, saved) = codex_store("codex-locked", u64::MAX);
    let stop = Interrupt::default();
    let key = store.subscription_key("openai", &saved, &stop).unwrap();
    let id = key.account_id.as_deref().unwrap();
    let guard = std::fs::File::create(scratch.0.join(format!("refresh-{id}.lock"))).unwrap();
    guard.lock().unwrap();
    let escape = stop.clone();
    let (done, wait) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        let result = super::super::recover_codex(&store, &key, &stop, |_| panic!("locked"));
        done.send(result).unwrap();
    });
    assert!(matches!(
        wait.recv_timeout(Duration::from_millis(100)),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    ));
    escape.set();
    let result = wait.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(result, Err(TurnError::Interrupted)));
    drop(guard);
    worker.join().unwrap();
}

#[cfg(windows)]
#[test]
fn codex_recovery_compares_only_the_refused_access_token() {
    for change in [
        None,
        Some("expires_at"),
        Some("refresh_token"),
        Some("access_token"),
    ] {
        let (_scratch, store, saved) = codex_store("codex-refused-token", u64::MAX);
        let stop = Interrupt::default();
        let key = store.subscription_key("openai", &saved, &stop).unwrap();
        if let Some(field) = change {
            store
                .update_authorization("openai", &saved, |grant| {
                    grant.insert(field.into(), json!("changed"));
                })
                .unwrap();
        }
        let result = super::super::recover_codex(&store, &key, &stop, |grant| {
            assert_ne!(change, Some("access_token"));
            let mut rotated = grant.clone();
            rotated["access_token"] = json!("rotated");
            Ok(rotated)
        })
        .unwrap();
        let expected = if change == Some("access_token") {
            "changed"
        } else {
            "rotated"
        };
        assert_eq!(result.secret(), expected);
        assert_eq!(result.account_id, saved.account_id);
        assert_eq!(result.revision, saved.revision);
        assert_eq!(result.account_label, saved.account_label);
    }
}

#[cfg(windows)]
#[test]
fn codex_session_reports_a_deleted_account_in_context() {
    use crate::adapters::output::credentials::Change;

    let (_scratch, mut store, mut saved) = codex_store("codex-deleted", u64::MAX);
    store.change("openai", Change::Delete("one")).unwrap();
    let session = "The saved openai account changed or was removed. Select the account again.";
    let combo = "Missing account for openai. Edit the Combo to select a saved account.";
    for (combo, message) in [(false, session), (true, combo)] {
        saved.combo = combo;
        let error = store
            .subscription_key("openai", &saved, &Interrupt::default())
            .unwrap_err();
        assert_eq!(error.told(), TurnError::Invalid(message.into()));
    }
}

#[cfg(windows)]
#[test]
fn codex_session_cannot_follow_a_different_account_under_the_same_label() {
    use crate::adapters::output::credentials::Change;

    let (_scratch, mut store, saved) = codex_store("codex-other-account", u64::MAX);
    let mut grant = saved.authorization.as_deref().unwrap().clone();
    grant["chatgpt_account_id"] = json!("acct-2");
    grant["access_token"] = json!("other-access");
    let replacement = Credential::oauth(grant, None).unwrap();
    store
        .change("openai", Change::Add("one", &replacement, true))
        .unwrap();
    let current = store.named("openai", "one").unwrap();
    assert_ne!(current.revision, saved.revision);
    let error = store
        .subscription_key("openai", &saved, &Interrupt::default())
        .unwrap_err();
    assert_eq!(
        error.told(),
        TurnError::Invalid("The subscription account changed. Select it again.".into())
    );
    assert_eq!(store.named("openai", "one").unwrap(), current);
}

#[cfg(windows)]
#[test]
fn codex_escape_after_a_successful_refresh_keeps_the_rotation_for_the_next_request() {
    use crate::adapters::output::{credentials::grant_failure, enrollment::tests::codex_proactive};

    let (_scratch, store, saved) = codex_store("codex-escape-rotation", 1);
    let stop = Interrupt::default();
    let result = store
        .oauth_key_with("openai", &saved, None, &stop, |grant| {
            let rotated = codex_proactive(grant)?;
            stop.set();
            Ok(rotated)
        })
        .map_err(|error| grant_failure(false, error));
    assert!(matches!(result, Err(TurnError::Interrupted)));
    let current = store.named("openai", "one").unwrap();
    let grant = current.authorization.as_deref().unwrap();
    assert_eq!(grant["refresh_token"], "first-rotation");
    assert_eq!(grant["access_token"], "synthetic-first");

    let next = Interrupt::default();
    let key = store
        .oauth_key_with("openai", &saved, None, &next, |_| panic!("second refresh"))
        .unwrap();
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |_| {},
        &next,
    )
    .unwrap();
    assert_eq!(reply.text, "OK");
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0]
        .head
        .contains("Authorization: Bearer synthetic-first\r\n"));
}

#[cfg(windows)]
#[test]
fn codex_recovery_uses_the_new_revision_of_the_same_account() {
    use crate::adapters::output::credentials::Change;

    let (_scratch, mut store, saved) = codex_store("codex-replaced", u64::MAX);
    let stop = Interrupt::default();
    let mut key = store.subscription_key("openai", &saved, &stop).unwrap();
    key.combo = true;
    let turn = RequestTurn::new("one".into());
    let first = CodexIdentity::for_request(&request(), &turn, &key);
    turn.remember_state(&first.turn_id, "old");
    let mut grant = saved.authorization.as_deref().unwrap().clone();
    grant["access_token"] = json!("signed-in-again");
    let replacement = Credential::oauth(grant, None).unwrap();
    store
        .change("openai", Change::Add("one", &replacement, true))
        .unwrap();
    let current = store.named("openai", "one").unwrap();
    let rejected = super::super::recover_codex(&store, &key, &stop, |_| panic!("new token"));
    let fresh = rejected.unwrap();
    assert_eq!(fresh.secret(), "signed-in-again");
    assert!(fresh.combo);
    assert_eq!(fresh.account_id, current.account_id);
    assert_eq!(fresh.account_label, current.account_label);
    assert_ne!(fresh.revision, saved.revision);
    assert_eq!(fresh.revision, current.revision);
    let next = CodexIdentity::for_request(&request(), &turn, &fresh);
    assert_ne!(first.turn_id, next.turn_id);
    assert!(next.turn_state.is_none());
}

#[cfg(windows)]
#[test]
fn codex_proactive_refresh_then_one_recovery_and_one_resend() {
    use crate::adapters::output::enrollment::tests::{codex_proactive, codex_rotation};

    let (_scratch, store, saved) = codex_store("codex-twice", 1);
    let stop = Interrupt::default();
    let key = store
        .oauth_key_with("openai", &saved, None, &stop, codex_proactive)
        .unwrap();
    let unauthorized = ("401 Unauthorized", "{}".to_owned());
    let (endpoint, worker) = mock(vec![unauthorized.clone(), unauthorized]);
    let mut resends = 0;
    let result = send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        Sinks {
            delta: &mut |part| resends += usize::from(matches!(part, Delta::Resent)),
            event: &mut |_| {},
        },
        &stop,
        Some(Box::new(|| {
            super::super::recover_codex(&store, &key, &stop, |grant| {
                assert_eq!(grant["refresh_token"], "first-rotation");
                codex_rotation(grant, || {})
            })
        })),
    );
    assert!(matches!(result, Err(TurnError::Answered(a)) if a.status == 401 && a.account_refused));
    assert_eq!(resends, 1);
    let records = worker.join().unwrap();
    assert_eq!(records.len(), 2);
    assert!(records[0]
        .head
        .contains("Authorization: Bearer synthetic-first\r\n"));
    assert!(records[1]
        .head
        .contains("Authorization: Bearer synthetic-renewed\r\n"));
}

#[cfg(windows)]
#[test]
fn codex_401_recovery() {
    use crate::adapters::output::enrollment::{tests::codex_rotation, GrantError};

    let (_scratch, store, saved) = codex_store("codex-recovery", u64::MAX);
    let stop = Interrupt::default();
    let key = store.plan_key("openai", &saved, &stop).unwrap();
    let unauthorized = ("401 Unauthorized", "{}".to_owned());
    let (endpoint, worker) = mock(vec![unauthorized.clone()]);
    let refused = send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        Sinks {
            delta: &mut |_| panic!("unexpected resend"),
            event: &mut |_| {},
        },
        &stop,
        Some(Box::new(|| {
            super::super::recover_codex(&store, &key, &stop, |_| Err("invalid_grant".into()))
        })),
    );
    let refused = refused.map_err(TurnError::told);
    assert!(matches!(refused, Err(TurnError::Invalid(reason)) if reason == "invalid_grant"));
    assert_eq!(worker.join().unwrap().len(), 1);
    // In a Combo, a refresh the service refuses for the account moves the Combo on.
    let mut pinned = key.clone();
    pinned.combo = true;
    for (refusal, moves) in [
        (GrantError::Refused(400, "invalid_grant".into()), true),
        (GrantError::Invalid("temporary".into()), false),
    ] {
        let result = super::super::recover_codex(&store, &pinned, &stop, |_| Err(refusal));
        let Err(error) = result else {
            panic!("refused refresh recovered")
        };
        assert_eq!(
            matches!(&error, TurnError::Answered(a) if a.account_refused && a.status == 400),
            moves,
            "{error:?}"
        );
    }
    // First recover by refresh. Then race another process using the original key.
    for (rotated, rejected) in [(false, false), (true, false), (true, true)] {
        let second = if rejected {
            unauthorized.clone()
        } else {
            sse(&[final_text("OK")])
        };
        let (endpoint, worker) = mock(vec![unauthorized.clone(), second]);
        let recover = || {
            super::super::recover_codex(&store, &key, &stop, |grant| {
                assert!(!rotated, "must reuse the saved rotation");
                codex_rotation(grant, || {})
            })
        };
        let mut resends = 0;
        let result = send_with_recovery(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            Sinks {
                delta: &mut |part| resends += usize::from(matches!(part, Delta::Resent)),
                event: &mut |_| {},
            },
            &stop,
            Some(Box::new(recover)),
        );
        assert_eq!(resends, 1);
        if rejected {
            assert!(matches!(result, Err(TurnError::Answered(answer)) if answer.status == 401));
        } else {
            assert_eq!(result.unwrap().text, "OK");
        }
        let records = worker.join().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].json, records[1].json);
        assert!(records[0]
            .head
            .contains(&format!("Authorization: Bearer {TOKEN}\r\n")));
        assert!(records[1]
            .head
            .contains("Authorization: Bearer synthetic-renewed\r\n"));
    }
    let saved = store.named("openai", "one").unwrap();
    store
        .update_authorization("openai", &saved, |grant| {
            grant.insert("chatgpt_account_id".into(), json!("acct-2"));
        })
        .unwrap();
    assert!(
        super::super::recover_codex(&store, &key, &stop, |_| panic!("switched account")).is_err()
    );
}

#[test]
fn codex_replies_feed_account_quota_and_combo() {
    use crate::adapters::output::{credentials::Memory, profile::tests::Scratch};
    use crate::application::{
        chat::CredentialStore,
        combo::{parse_combos, SelectionState, TargetStatus},
    };
    use std::time::SystemTime;

    const CHILD: &str = "RYUZI_TEST_CODEX_QUOTA";
    // The test's own name: a thread's name is `main` when tests run on one thread.
    const NAME: &str =
        "adapters::output::openai::responses::tests::codex_replies_feed_account_quota_and_combo";
    if std::env::var_os(CHILD).is_none() {
        let root = Scratch::new("codex-quota");
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME])
            .env("RYUZI_CONFIG_DIR", &root.0)
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        // A child that ran no test passes nothing.
        assert!(
            stdout
                .lines()
                .any(|line| line.trim_end() == "running 1 test")
                && stdout.contains("test result: ok. 1 passed; 0 failed;"),
            "{stdout}"
        );
        return;
    }

    let [one, two] = ["one", "two"].map(|id| {
        let mut key = Credential::api_key(TOKEN);
        key.account_id = Some(id.into());
        key.revision = Some("same-revision".into());
        key.authorization = Some(json!({"plan_provider":"openai"}).into());
        key
    });
    let store = Memory::default();
    let quota = |key: &Credential| store.quota("openai", key, "fixture-model");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let reset = now + 3600;
    let ok = sse(&[final_text("OK")]);
    let (endpoint, worker) = mock(vec![
        (
            &format!(
                "200 OK\r\nX-Codex-Active-Limit: CODEX_OTHER\r\nX-Codex-Other-Limit-Name: Other\r\n\
                 X-Codex-Other-Primary-Used-Percent: 77\r\nX-Codex-Other-Primary-Window-Minutes: 60\r\n\
                 X-Codex-Primary-Used-Percent: 8.5\r\nX-Codex-Primary-Window-Minutes: 300\r\n\
                 X-Codex-Primary-Reset-At: {reset}\r\nX-Codex-Secondary-Used-Percent: 20\r\n\
                 X-Codex-Secondary-Window-Minutes: 10080\r\nX-Codex-Secondary-Reset-At: {}",
                reset + 7200
            ),
            ok.1.clone(),
        ),
        ok.clone(),
        // Another metered limit named as active is not the account's default limit: its
        // windows are not stored in the default limit's place.
        (
            "200 OK\r\nX-Codex-Active-Limit: codex_other\r\n\
             X-Codex-Other-Primary-Used-Percent: 50\r\nX-Codex-Primary-Used-Percent: NaN",
            ok.1.clone(),
        ),
        (
            &format!(
                "200 OK\r\nX-Codex-Primary-Used-Percent: 100\r\nX-Codex-Primary-Reset-At: {}",
                now - 1
            ),
            ok.1.clone(),
        ),
        (
            &format!(
                "429 Too Many Requests\r\nX-Codex-Primary-Used-Percent: 100\r\n\
                 X-Codex-Primary-Window-Minutes: 300\r\nX-Codex-Primary-Reset-At: {reset}"
            ),
            json!({"error":{"type":"usage_limit_reached"}}).to_string(),
        ),
        (
            &format!(
                "200 OK\r\nX-Codex-Primary-Used-Percent: 30\r\n\
                 X-Codex-Primary-Window-Minutes: 300\r\nX-Codex-Primary-Reset-At: {reset}"
            ),
            ok.1.clone(),
        ),
        ok,
    ]);
    let send = |key: &Credential| {
        send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(key, None),
            },
            &request(),
            &mut |_| {},
            &mut |event| assert!(!matches!(event, Event::Retry(_))),
            &Interrupt::default(),
        )
    };
    send(&one).unwrap();
    let first = quota(&one).unwrap();
    assert!(!first.stale);
    assert_eq!(first.session.unwrap().remaining, Some(0.915));
    assert_eq!(first.weekly.unwrap().remaining, Some(0.8));
    assert_eq!(
        first.weekly.unwrap().reset_at,
        Some(UNIX_EPOCH + Duration::from_secs(reset + 7200))
    );
    send(&one).unwrap();
    assert_eq!(quota(&one).unwrap().session.unwrap().remaining, Some(0.915));
    let root = std::env::var_os("RYUZI_CONFIG_DIR").unwrap();
    let path = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("plan-")
        })
        .unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains(TOKEN) && !saved.contains("Other"));
    let mut row: Value = serde_json::from_str(&saved).unwrap();
    assert!(row["at"].as_u64().unwrap() >= now);
    assert_eq!(row["session"]["minutes"], 300);
    assert_eq!(row["weekly"]["minutes"], 10080);
    row["session"]["reset"] = json!(now - 1);
    std::fs::write(path, row.to_string()).unwrap();
    assert!(quota(&one).unwrap().session.is_none());
    assert_eq!(quota(&one).unwrap().weekly.unwrap().remaining, Some(0.8));

    send(&two).unwrap();
    assert!(quota(&two).is_none());
    send(&two).unwrap();
    assert!(quota(&two).is_none());

    let Err(TurnError::Answered(answer)) = send(&two) else {
        panic!("expected usage refusal")
    };
    assert_eq!(answer.limit.unwrap().reset, Some(reset));
    assert_eq!(answer.should_retry.as_deref(), Some("false"));
    let refused = quota(&two).unwrap();
    assert!(refused.exhausted);
    assert_eq!(refused.session.unwrap().remaining, Some(0.0));
    assert_eq!(quota(&one).unwrap().weekly.unwrap().remaining, Some(0.8));

    let combo = parse_combos(
        &json!({"combos":{"team":{"strategy":"reset-aware","targets":[
            {"provider":"openai","model":"fixture-model","account":"two"},
            {"provider":"openai","model":"fixture-model","account":"one"}
        ]}}}),
    )
    .unwrap()
    .remove("team")
    .unwrap();
    let selected = SelectionState::default().select(
        &combo,
        SystemTime::now(),
        |target| {
            let key = if target.account == one.account_id {
                &one
            } else {
                &two
            };
            Some(TargetStatus {
                quota: quota(key),
                in_flight: 0,
            })
        },
        || unreachable!(),
    );
    assert_eq!(selected.order, [1]);

    // A reply carrying only the primary window keeps the saved secondary one.
    send(&one).unwrap();
    let partial = quota(&one).unwrap();
    assert_eq!(partial.session.unwrap().remaining, Some(0.7));
    assert_eq!(partial.weekly.unwrap().remaining, Some(0.8));
    // A successful reply without windows clears the claimed exhaustion.
    send(&two).unwrap();
    let answered = quota(&two).unwrap();
    assert!(!answered.exhausted && answered.session.is_none());
    assert_eq!(worker.join().unwrap().len(), 7);
}

#[test]
fn codex_usage_limit_stops() {
    let reset = time::OffsetDateTime::now_utc().unix_timestamp() as u64 + 3600;
    let body = json!({"error":{"type":"usage_limit_reached","code":"other",
        "plan_type":"plus","resets_at":reset,"limit_window_minutes":300}});
    let (endpoint, worker) = mock(vec![("429 Too Many Requests", body.to_string())]);
    let key = Credential::api_key(TOKEN);
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        &mut |_| {},
        &mut |event| assert!(!matches!(event, Event::Retry(_))),
        &Interrupt::default(),
    );
    let Err(TurnError::Answered(answer)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(answer.kind.as_deref(), Some("usage_limit_reached"));
    let reached = answer.reached.unwrap();
    assert_eq!(
        (reached.window, reached.reset),
        (Some("five-hour"), Some(reset))
    );
    assert_eq!(answer.limit.unwrap().reset, Some(reset));
    assert!((1..=3600).contains(&answer.retry_after.unwrap().parse::<u64>().unwrap()));
    assert_eq!(
        answer.message,
        format!(
            "{HIT_LIMIT}. Upgrade to Pro (https://chatgpt.com/explore/pro), visit \
             https://chatgpt.com/settings/usage to purchase more credits or try again at {}.",
            limits::reset_time(reset)
        )
    );
    assert_eq!(worker.join().unwrap().len(), 1);
}

const HIT_LIMIT: &str = "You’ve hit your usage limit";
const LIMITED: &str = "429 Too Many Requests";
const PLUS_LATER: &str = "You’ve hit your usage limit. Upgrade to Pro \
    (https://chatgpt.com/explore/pro), visit https://chatgpt.com/settings/usage to purchase more \
    credits or try again later.";
const PRO_LATER: &str = "You’ve hit your usage limit. Visit https://chatgpt.com/settings/usage \
    to purchase more credits or try again later.";
const WORKSPACE_TEXTS: [(&str, &str); 4] = [
    (
        "workspace_owner_credits_depleted",
        "Your workspace is out of credits. Add credits to continue.",
    ),
    (
        "workspace_member_credits_depleted",
        "Your workspace is out of credits. Ask your workspace owner to refill in order to \
         continue.",
    ),
    (
        "workspace_owner_usage_limit_reached",
        "You hit your spend cap set in your workspace. Increase your spend cap to continue.",
    ),
    (
        "workspace_member_usage_limit_reached",
        "You hit your spend cap set by the owner of your workspace. Ask an owner to increase \
         your spend cap to continue.",
    ),
];

/// The answer to one request on the ChatGPT subscription whose only reply is a refusal: the
/// mock's advice to retry is outranked, and nothing is sent again.
fn codex_refusal(head: &str, error: Value) -> Box<Answer> {
    codex_final(
        head,
        &json!({ "error": error }).to_string(),
        &Credential::api_key(TOKEN),
        &request(),
    )
}

/// The same for a whole body, an account and a request of the caller's choice.
fn codex_final(head: &str, body: &str, key: &Credential, request: &Request) -> Box<Answer> {
    let (endpoint, worker) = mock(vec![(head, body.to_owned())]);
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(key, None),
        },
        request,
        &mut |_| {},
        &mut |event| assert!(!matches!(event, Event::Retry(_)), "{head} {body}"),
        &Interrupt::default(),
    );
    let Err(TurnError::Answered(answer)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(answer.should_retry.as_deref(), Some("false"), "{body}");
    assert_eq!(worker.join().unwrap().len(), 1, "{body}");
    answer
}

fn seconds_ahead(seconds: u64) -> u64 {
    time::OffsetDateTime::now_utc().unix_timestamp() as u64 + seconds
}

#[test]
fn codex_usage_limit_tells_the_plans_next_step() {
    let workspace = "You’ve hit your usage limit. To get more access now, send a request to \
                     your admin or try again later.";
    let free = "You’ve hit your usage limit. Upgrade to Plus to continue using the Codex \
                subscription (https://chatgpt.com/explore/plus), or try again later.";
    let plain = "You’ve hit your usage limit. Try again later.";
    for (plan, text) in [
        (json!("plus"), PLUS_LATER),
        (json!("team"), workspace),
        (json!("business"), workspace),
        (json!("self_serve_business_prolite"), workspace),
        (json!("self_serve_business_usage_based"), workspace),
        (json!("ent26"), workspace),
        (json!("hc_consumption"), workspace),
        (json!("law"), workspace),
        (json!("finserv"), workspace),
        (json!("enterprise_cbp_automation"), workspace),
        (json!("enterprise_cbp_usage_based"), workspace),
        (json!("sci"), workspace),
        (json!("sci_plus"), workspace),
        (json!("free"), free),
        (json!("go"), free),
        (json!("pro"), PRO_LATER),
        (json!("prolite"), PRO_LATER),
        (json!("promax"), PRO_LATER),
        (json!("enterprise"), plain),
        (json!("edu"), plain),
        (json!("Plus"), plain),
        (json!("unknown-plan"), plain),
        (Value::Null, plain),
        (json!(7), plain),
    ] {
        let mut error = json!({"type":"usage_limit_reached"});
        if !plan.is_null() {
            error["plan_type"] = plan.clone();
        }
        let answer = codex_refusal(LIMITED, error);
        assert_eq!(answer.message, text, "{plan}");
        assert_eq!(answer.kind.as_deref(), Some("usage_limit_reached"));
    }
}

#[test]
fn codex_usage_limit_tells_the_bodys_reset_as_a_local_time() {
    let soon = seconds_ahead(3600);
    let limited = |plan: &str, reset: u64| json!({"type":"usage_limit_reached","plan_type":plan,"resets_at":reset});
    let answer = codex_refusal(LIMITED, limited("team", soon));
    assert_eq!(
        answer.message,
        format!(
            "{HIT_LIMIT}. To get more access now, send a request to your admin or try again at \
             {}.",
            limits::reset_time(soon)
        )
    );
    assert_eq!(answer.limit.unwrap().reset, Some(soon));
    let answer = codex_refusal(LIMITED, limited("enterprise", soon));
    assert_eq!(
        answer.message,
        format!("{HIT_LIMIT}. Try again at {}.", limits::reset_time(soon))
    );
    let days = seconds_ahead(3 * 86400);
    let time = limits::reset_time(days);
    assert!(time.contains(", 20"), "{time}");
    let answer = codex_refusal(LIMITED, limited("pro", days));
    assert!(
        answer
            .message
            .ends_with(&format!(" more credits or try again at {time}.")),
        "{}",
        answer.message
    );
    assert_eq!(answer.limit.unwrap().reset, Some(days));

    // A window's reset feeds the remembered limit and the wait, never the text.
    let reset = seconds_ahead(3600);
    let answer = codex_refusal(
        &format!(
            "{LIMITED}\r\nX-Codex-Primary-Used-Percent: 100\r\n\
             X-Codex-Primary-Window-Minutes: 300\r\nX-Codex-Primary-Reset-At: {reset}"
        ),
        json!({"type":"usage_limit_reached"}),
    );
    assert_eq!(answer.message, format!("{HIT_LIMIT}. Try again later."));
    assert_eq!(answer.limit.unwrap().reset, Some(reset));
    assert!(answer.retry_after.is_some());
}

#[test]
fn codex_usage_limit_names_another_limit_and_a_workspaces_state_before_the_plan() {
    let active = format!("{LIMITED}\r\nX-Codex-Active-Limit: CODEX_OTHER");
    let named = |name: &str| format!("{active}\r\nX-Codex-Other-Limit-Name: {name}");
    let other = "You’ve hit your usage limit for codex_other. Switch to another model now, or \
                 try again later.";
    let pro = json!({"type":"usage_limit_reached","plan_type":"pro"});
    assert_eq!(
        codex_refusal(&named("codex_other"), pro.clone()).message,
        other
    );
    for head in [
        named("codex"),
        named("Codex"),
        named("GPT-Reserve"),
        named(""),
        active.clone(),
    ] {
        assert_eq!(
            codex_refusal(&head, pro.clone()).message,
            PRO_LATER,
            "{head}"
        );
    }

    // The name is the server's text: no token, no control character, 160 characters at most.
    for (name, told) in [
        (
            format!("Deep {TOKEN} Research"),
            "Deep [redacted] Research".to_owned(),
        ),
        (
            "Deep\u{1}Re\u{7f}search".to_owned(),
            "DeepResearch".to_owned(),
        ),
        ("n".repeat(300), "n".repeat(160)),
    ] {
        assert_eq!(
            codex_refusal(&named(&name), pro.clone()).message,
            format!("{HIT_LIMIT} for {told}. Switch to another model now, or try again later.")
        );
    }

    let reached = |kind: &str| format!("X-Codex-Rate-Limit-Reached-Type: {kind}");
    let plus = json!({"type":"usage_limit_reached","plan_type":"plus"});
    for (kind, text) in WORKSPACE_TEXTS {
        let head = format!("{LIMITED}\r\n{}", reached(kind));
        assert_eq!(codex_refusal(&head, plus.clone()).message, text);
        let timed = json!({"type":"usage_limit_reached","plan_type":"plus",
            "resets_at":seconds_ahead(3600)});
        assert_eq!(codex_refusal(&head, timed).message, text);
    }
    for kind in ["rate_limit_reached", "future_rate_limit_reached_type"] {
        let head = format!("{LIMITED}\r\n{}", reached(kind));
        assert_eq!(
            codex_refusal(&head, plus.clone()).message,
            PLUS_LATER,
            "{kind}"
        );
    }
    let head = format!(
        "{}\r\n{}",
        named("codex_other"),
        reached("workspace_owner_credits_depleted")
    );
    assert_eq!(codex_refusal(&head, plus).message, other);
}

#[test]
fn codex_usage_limit_tells_a_bounded_promotion() {
    let promoted = |text: &str| format!("{LIMITED}\r\nX-Codex-Promo-Message: {text}");
    let reset = seconds_ahead(3600);
    let plus = json!({"type":"usage_limit_reached","plan_type":"plus","resets_at":reset});
    assert_eq!(
        codex_refusal(&promoted("Start a trial today"), plus.clone()).message,
        format!(
            "{HIT_LIMIT}. Start a trial today, or try again at {}.",
            limits::reset_time(reset)
        )
    );
    let (kind, text) = WORKSPACE_TEXTS[3];
    let head = format!(
        "{}\r\nX-Codex-Rate-Limit-Reached-Type: {kind}",
        promoted("Start a trial today")
    );
    assert_eq!(codex_refusal(&head, plus).message, text);

    let later = json!({"type":"usage_limit_reached","plan_type":"plus"});
    let answer = codex_refusal(&promoted(&format!("Use {TOKEN} today")), later.clone());
    assert_eq!(
        answer.message,
        format!("{HIT_LIMIT}. Use [redacted] today, or try again later.")
    );
    let answer = codex_refusal(&promoted(&"x".repeat(300)), later);
    assert_eq!(
        answer.message,
        format!("{HIT_LIMIT}. {}, or try again later.", "x".repeat(160))
    );
}

#[test]
fn codex_spend_limit_tells_the_servers_guidance() {
    let fixed = "You've reached your spend limit. Contact your administrator for more access.";
    let guidance = "Request access at https://example.com/budget";
    let spend = |message: Option<&str>| {
        let mut error = json!({"type":"usage_limit_reached","code":"spend_limit_reached",
            "resets_at":"end of month"});
        if let Some(message) = message {
            error["message"] = message.into();
        }
        error
    };
    let owner = format!(
        "{LIMITED}\r\nX-Codex-Rate-Limit-Reached-Type: workspace_owner_usage_limit_reached"
    );
    for (head, message, text) in [
        (LIMITED, Some(guidance), guidance),
        (LIMITED, None, fixed),
        (LIMITED, Some("  \n"), fixed),
        (owner.as_str(), Some(guidance), guidance),
    ] {
        let answer = codex_refusal(head, spend(message));
        assert_eq!(answer.message, text);
        assert_eq!(answer.kind.as_deref(), Some("usage_limit_reached"));
        assert!(answer.limit.is_some());
    }
    let leaking = format!("Ask {TOKEN}\u{1}for a budget");
    assert_eq!(
        codex_refusal(LIMITED, spend(Some(&leaking))).message,
        "Ask [redacted] for a budget"
    );
}

#[test]
fn codex_refusal_longer_than_the_cut_body_is_final() {
    let long = "m".repeat(100_000);
    for (error, text) in [
        (
            json!({"type":"usage_limit_reached","plan_type":"team","message":long}),
            "You’ve hit your usage limit. To get more access now, send a request to your admin \
             or try again later.",
        ),
        (
            json!({"type":"usage_not_included","message":long}),
            "To use the Codex subscription with your ChatGPT plan, upgrade to Plus: \
             https://chatgpt.com/explore/plus.",
        ),
        (
            json!({"code":"credit_balance_exhausted","message":long}),
            "Quota exceeded. Check your plan and billing details.",
        ),
    ] {
        assert_eq!(codex_refusal(LIMITED, error).message, text);
    }

    // Another reply of that length keeps the cut body and its retry.
    let body = json!({"error":{"type":"rate_limit_error","message":long}});
    let (endpoint, worker) = mock(vec![(LIMITED, body.to_string())]);
    let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
    let key = Credential::api_key(TOKEN);
    let TurnError::Answered(answer) =
        answered(reply, None, Access::Codex(&key, None), "fixture-model")
    else {
        panic!()
    };
    assert_eq!(answer.message, "The provider request failed.");
    assert_eq!(answer.should_retry.as_deref(), Some("true"));
    worker.join().unwrap();
}

#[test]
fn codex_usage_outside_the_plan_and_an_exhausted_quota_are_final() {
    let not_included = "To use the Codex subscription with your ChatGPT plan, upgrade to Plus: \
                        https://chatgpt.com/explore/plus.";
    let quota = "Quota exceeded. Check your plan and billing details.";
    for (error, kind, text) in [
        (
            json!({"type":"usage_not_included"}),
            "usage_not_included",
            not_included,
        ),
        (
            json!({"type":"usage_not_included","code":"credit_balance_exhausted"}),
            "usage_not_included",
            not_included,
        ),
        (
            json!({"type":"insufficient_quota"}),
            "insufficient_quota",
            quota,
        ),
        (
            json!({"code":"insufficient_quota"}),
            "insufficient_quota",
            quota,
        ),
        (
            json!({"code":"credit_balance_exhausted"}),
            "insufficient_quota",
            quota,
        ),
        (
            json!({"code":"organization_usage_limit_exceeded"}),
            "insufficient_quota",
            quota,
        ),
        (
            json!({"type":"insufficient_quota","code":"spend_limit_reached"}),
            "insufficient_quota",
            quota,
        ),
        (
            json!({"type":"other","code":"insufficient_quota","message":"upstream detail"}),
            "insufficient_quota",
            quota,
        ),
    ] {
        let answer = codex_refusal(&format!("{LIMITED}\r\nRetry-After: 1"), error.clone());
        assert_eq!(answer.status, 429);
        assert_eq!(answer.message, text, "{error}");
        assert_eq!(answer.kind.as_deref(), Some(kind), "{error}");
        assert_eq!(answer.limit, None, "{error}");
        // No reset gives back usage that the plan does not include.
        let exhausted = kind == "insufficient_quota";
        assert_eq!(answer.reached.is_some(), exhausted, "{error}");
        assert!(!answer.account_refused, "{error}");
        assert_eq!(answer.retry_after.as_deref(), Some("1"), "{error}");
    }
    let both = json!({"type":"usage_limit_reached","code":"insufficient_quota"});
    assert_eq!(
        codex_refusal(LIMITED, both).message,
        format!("{HIT_LIMIT}. Try again later.")
    );
}

#[test]
fn codex_refusal_kinds_count_only_in_the_error_of_a_429() {
    let key = Credential::api_key(TOKEN);
    let codex = Access::Codex(&key, None);
    for (head, body, access, message) in [
        (
            LIMITED,
            json!({"error":"usage_limit_reached"}),
            codex,
            "usage_limit_reached",
        ),
        (
            LIMITED,
            json!({"type":"usage_not_included"}),
            codex,
            "usage_not_included",
        ),
        (
            LIMITED,
            json!({"error":{"type":"rate_limit_error","code":"rate_limit_exceeded"}}),
            codex,
            "rate_limit_exceeded",
        ),
        (
            "400 Bad Request",
            json!({"error":{"type":"usage_not_included"}}),
            codex,
            "usage_not_included",
        ),
        (
            "400 Bad Request",
            json!({"error":{"type":"insufficient_quota"}}),
            codex,
            "insufficient_quota",
        ),
        (
            LIMITED,
            json!({"error":{"type":"usage_limit_reached","plan_type":"plus"}}),
            Access::Zen,
            "usage_limit_reached",
        ),
    ] {
        let (endpoint, worker) = mock(vec![(head, body.to_string())]);
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
        let TurnError::Answered(answer) = answered(reply, None, access, "fixture-model") else {
            panic!("{body}")
        };
        assert_eq!(answer.message, message, "{body}");
        assert_eq!(answer.should_retry.as_deref(), Some("true"), "{body}");
        assert_eq!(answer.limit, None, "{body}");
        worker.join().unwrap();
    }
}

const FORBIDDEN: &str = "403 Forbidden";
const NO_SUCH: &str = "404 Not Found";
const PLAIN_FAILURE: &str = "The provider request failed.";
const DENIED_WORKSPACE: &str = "This Codex subscription account is not allowed to use Codex in \
    its ChatGPT workspace. Ask the workspace's administrator for access, or sign in again and \
    choose another workspace.";
const STRONGER_SESSION: &str = "This Codex subscription account needs a stronger sign-in. Sign \
    in again with a passkey or SSO, then retry.";
const UNAVAILABLE_MODEL: &str = "This Codex subscription account cannot use the selected model \
    (fixture-model). It may not exist or the account may not have access to it. Choose another \
    model.";
/// The header whose value is the base64 of `{"error":{"code":"invalid_workspace_selected"}}`.
const WORKSPACE_HEADER: &str =
    "X-Error-Json: eyJlcnJvciI6eyJjb2RlIjoiaW52YWxpZF93b3Jrc3BhY2Vfc2VsZWN0ZWQifX0=";

/// The final answer to the fixture request of an account without a label.
fn codex_denial(head: &str, body: &str) -> Box<Answer> {
    codex_final(head, body, &Credential::api_key(TOKEN), &request())
}

/// What one reply becomes, read without the retry engine, which may send its request again.
fn codex_answer(head: &str, body: &str, access: Access<'_>) -> TurnError {
    let (endpoint, worker) = mock(vec![(head, body.to_owned())]);
    let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
    let error = answered(reply, None, access, "fixture-model");
    worker.join().unwrap();
    error
}

#[test]
fn codex_workspace_denial_is_typed_from_the_body() {
    for body in [
        json!({"detail":{"code":"invalid_workspace_selected"}}),
        json!({"detail":{"code":"codex_workspace_access_denied"}}),
        json!({"error":{"code":"invalid_workspace_selected"}}),
        json!({"error":{
            "code":"codex_workspace_access_denied",
            "message":format!("upstream detail {TOKEN}")
        }}),
    ] {
        let answer = codex_denial(FORBIDDEN, &body.to_string());
        assert_eq!(answer.status, 403, "{body}");
        assert_eq!(
            answer.kind.as_deref(),
            Some("workspace_access_denied"),
            "{body}"
        );
        assert_eq!(answer.message, DENIED_WORKSPACE, "{body}");
        assert!(!answer.account_refused, "{body}");
        assert_eq!(answer.limit, None, "{body}");
        assert!(!answer.message.contains("upstream detail"), "{body}");
        assert!(!answer.message.contains(TOKEN), "{body}");
    }
}

#[test]
fn codex_workspace_denial_is_typed_from_the_header_when_the_body_has_no_code() {
    let head = format!("{FORBIDDEN}\r\n{WORKSPACE_HEADER}");
    for body in ["", r#"{"detail":"Forbidden"}"#] {
        let answer = codex_denial(&head, body);
        assert_eq!(
            answer.kind.as_deref(),
            Some("workspace_access_denied"),
            "{body}"
        );
        assert_eq!(answer.message, DENIED_WORKSPACE, "{body}");
    }
    // A code of the body outranks the header's, also when it is none of the typed ones.
    let other = codex_denial(&head, r#"{"detail":{"code":"route_rate_limited"}}"#);
    assert_eq!(other.status, 403);
    assert_eq!(other.kind, None);
    assert_eq!(other.message, PLAIN_FAILURE);
}

#[test]
fn codex_error_header_without_a_readable_code_types_nothing() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let padded = |pad: usize| {
        let json = json!({"error":{"code":"invalid_workspace_selected"},"pad":"p".repeat(pad)});
        STANDARD.encode(json.to_string())
    };
    let (within, beyond) = (padded(2000), padded(4000));
    assert!(within.len() <= 4096 && beyond.len() > 4096);
    for value in [
        "bm90IGpzb24=",                 // not json
        "eyJlcnJvciI6eyJjb2RlIjo3fX0=", // {"error":{"code":7}}
        "%%%",
        &beyond,
    ] {
        let answer = codex_denial(&format!("{FORBIDDEN}\r\nX-Error-Json: {value}"), "");
        assert_eq!(answer.kind, None, "{value}");
        assert_eq!(answer.message, PLAIN_FAILURE, "{value}");
    }
    let answer = codex_denial(&format!("{FORBIDDEN}\r\nX-Error-Json: {within}"), "");
    assert_eq!(answer.message, DENIED_WORKSPACE);
}

#[test]
fn codex_bare_restriction_text_leaves_the_header_its_denial() {
    // A body that is only the text of a restriction's name is none as the catalog reads one.
    let body = r#""FreeUsageLimitError""#;
    let answer = codex_denial(&format!("{FORBIDDEN}\r\n{WORKSPACE_HEADER}"), body);
    assert_eq!(answer.kind.as_deref(), Some("workspace_access_denied"));
    assert_eq!(answer.message, DENIED_WORKSPACE);
    assert!(!answer.account_refused);
    let plain = codex_denial(FORBIDDEN, body);
    assert_eq!(plain.kind.as_deref(), Some("FreeUsageLimitError"));
    assert_eq!(plain.message, "FreeUsageLimitError");
    assert!(!plain.account_refused);
}

/// A head whose `x-error-json` value is the base64 of an `error.code`.
fn error_header(status: &str, code: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let value = STANDARD.encode(json!({"error":{"code":code}}).to_string());
    format!("{status}\r\nX-Error-Json: {value}")
}

/// The text of the typed denial a reply became, read without the retry engine.
fn codex_typed(head: &str, body: &str) -> Option<String> {
    let key = Credential::api_key(TOKEN);
    let TurnError::Answered(answer) = codex_answer(head, body, Access::Codex(&key, None)) else {
        panic!("{head} {body}")
    };
    let typed =
        [DENIED_WORKSPACE, STRONGER_SESSION, UNAVAILABLE_MODEL].contains(&answer.message.as_str());
    let kind = matches!(
        answer.kind.as_deref(),
        Some("workspace_access_denied" | "strong_session_required" | "model_not_found")
    );
    assert_eq!(typed, kind, "{head} {body}");
    if typed {
        assert_eq!(answer.should_retry.as_deref(), Some("false"), "{body}");
    }
    typed.then(|| answer.message.clone())
}

#[test]
fn codex_denial_codes_are_compared_exactly() {
    for code in [
        "INVALID_WORKSPACE_SELECTED",
        " invalid_workspace_selected ",
        "Codex_Workspace_Access_Denied",
        "codex_workspace_access_denied\n",
        "Daybreak_Red_Strong_Session_Required",
        " daybreak_red_strong_session_required",
    ] {
        for body in [
            json!({"detail":{"code":code}}),
            json!({"error":{"code":code}}),
        ] {
            assert_eq!(codex_typed(FORBIDDEN, &body.to_string()), None, "{body}");
        }
        let head = error_header(FORBIDDEN, code);
        assert_eq!(codex_typed(&head, ""), None, "{code}");
    }
    for code in ["MODEL_NOT_FOUND", " model_not_found", "model_not_found "] {
        let body = json!({"error":{"code":code}}).to_string();
        for head in ["400 Bad Request", FORBIDDEN, NO_SUCH] {
            assert_eq!(codex_typed(head, &body), None, "{head} {body}");
        }
    }
}

#[test]
fn codex_denial_reads_the_detail_code_before_the_error_code() {
    const OTHER: &str = "route_rate_limited";
    const WORKSPACE: &str = "invalid_workspace_selected";
    const SESSION: &str = "daybreak_red_strong_session_required";
    let both = |detail: Value, error: Value| {
        json!({"detail":{"code":detail},"error":{"code":error}}).to_string()
    };
    let workspace = Some(DENIED_WORKSPACE.to_owned());
    let session = Some(STRONGER_SESSION.to_owned());
    // The first code that is a string is the code, also when it is none of the typed ones.
    for typed in [WORKSPACE, "codex_workspace_access_denied", SESSION] {
        let body = both(json!(OTHER), json!(typed));
        assert_eq!(codex_typed(FORBIDDEN, &body), None, "{body}");
        assert_eq!(codex_denial(FORBIDDEN, &body).message, typed, "{body}");
    }
    let body = both(json!(WORKSPACE), json!(OTHER));
    assert_eq!(codex_typed(FORBIDDEN, &body), workspace);
    let body = both(json!(WORKSPACE), json!(SESSION));
    assert_eq!(codex_typed(FORBIDDEN, &body), workspace);
    let body = both(json!(SESSION), json!(WORKSPACE));
    assert_eq!(codex_typed(FORBIDDEN, &body), session);
    // A detail code that is no string is passed over for the error's.
    for detail in [json!(7), json!(null), json!([WORKSPACE])] {
        let body = both(detail, json!(SESSION));
        assert_eq!(codex_typed(FORBIDDEN, &body), session, "{body}");
    }
    // The header counts only when neither code of the body is a string.
    let head = format!("{FORBIDDEN}\r\n{WORKSPACE_HEADER}");
    assert_eq!(codex_typed(&head, &both(json!(7), json!(8))), workspace);
    assert_eq!(codex_typed(&head, &both(json!(7), json!(OTHER))), None);
    assert_eq!(codex_typed(&head, &both(json!(7), json!(SESSION))), session);
}

#[test]
fn codex_unavailable_model_outranks_a_workspace_or_session_code() {
    let model = Some(UNAVAILABLE_MODEL.to_owned());
    for code in [
        "invalid_workspace_selected",
        "codex_workspace_access_denied",
        "daybreak_red_strong_session_required",
    ] {
        let body = json!({"detail":{"code":code},"error":{"code":"model_not_found"}});
        assert_eq!(codex_typed(FORBIDDEN, &body.to_string()), model, "{body}");
        let head = error_header(FORBIDDEN, code);
        let body = r#"{"error":{"code":"model_not_found"}}"#;
        assert_eq!(codex_typed(&head, body), model, "{code}");
    }
}

#[test]
fn codex_error_header_types_no_model_and_nothing_outside_a_403() {
    for status in ["400 Bad Request", FORBIDDEN, NO_SUCH] {
        let head = error_header(status, "model_not_found");
        for body in ["", r#"{"detail":"Not found"}"#] {
            assert_eq!(codex_typed(&head, body), None, "{status} {body}");
        }
    }
    for status in ["400 Bad Request", NO_SUCH] {
        for code in [
            "invalid_workspace_selected",
            "codex_workspace_access_denied",
            "daybreak_red_strong_session_required",
        ] {
            let head = error_header(status, code);
            assert_eq!(codex_typed(&head, ""), None, "{status} {code}");
        }
    }
}

#[test]
fn codex_error_header_is_decoded_up_to_4096_characters() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let text = |pad: usize| {
        json!({"error":{"code":"invalid_workspace_selected"},"pad":"p".repeat(pad)}).to_string()
    };
    let sized = |bytes: usize| STANDARD.encode(text(bytes - text(0).len()));
    // A padded value's length is a multiple of four: 4100 is the first one past the bound.
    let (longest, longer) = (sized(3072), sized(3073));
    assert_eq!((longest.len(), longer.len()), (4096, 4100));
    let head = |value: &str| format!("{FORBIDDEN}\r\nX-Error-Json: {value}");
    assert_eq!(
        codex_typed(&head(&longest), ""),
        Some(DENIED_WORKSPACE.to_owned())
    );
    assert_eq!(codex_typed(&head(&longer), ""), None);
}

#[test]
fn codex_error_header_is_padded_base64_of_the_standard_alphabet() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let head = |value: &str| format!("{FORBIDDEN}\r\nX-Error-Json: {value}");
    let padded = WORKSPACE_HEADER.rsplit(' ').next().unwrap();
    assert!(padded.ends_with('='));
    assert_eq!(codex_typed(&head(padded.trim_end_matches('=')), ""), None);
    // Four `?` in a row always give a `/` in the standard alphabet.
    let json = json!({"error":{"code":"invalid_workspace_selected"},"pad":"????"});
    let standard = STANDARD.encode(json.to_string());
    assert!(standard.contains('/'), "{standard}");
    assert_eq!(
        codex_typed(&head(&standard), ""),
        Some(DENIED_WORKSPACE.to_owned())
    );
    let url_safe = standard.replace('+', "-").replace('/', "_");
    assert_eq!(codex_typed(&head(&url_safe), ""), None);
}

#[test]
fn codex_demand_for_a_stronger_session_is_typed_and_final() {
    const CODE: &str = "daybreak_red_strong_session_required";
    let waiting = format!("{FORBIDDEN}\r\nRetry-After: 300");
    // The base64 of `{"error":{"code":"daybreak_red_strong_session_required"}}`.
    let header = format!(
        "{FORBIDDEN}\r\nX-Error-Json: \
         eyJlcnJvciI6eyJjb2RlIjoiZGF5YnJlYWtfcmVkX3N0cm9uZ19zZXNzaW9uX3JlcXVpcmVkIn19"
    );
    for (head, body, retry_after) in [
        (
            &waiting,
            json!({"error":{"code":CODE}}).to_string(),
            Some("300"),
        ),
        (
            &waiting,
            json!({"error":{
                "message":"Sign in again with SSO.",
                "type":"invalid_request_error",
                "code":CODE
            }})
            .to_string(),
            Some("300"),
        ),
        (
            &waiting,
            json!({"detail":{"code":CODE}}).to_string(),
            Some("300"),
        ),
        (&header, String::new(), None),
    ] {
        let answer = codex_denial(head, &body);
        assert_eq!(answer.status, 403, "{body}");
        assert_eq!(
            answer.kind.as_deref(),
            Some("strong_session_required"),
            "{body}"
        );
        assert_eq!(answer.message, STRONGER_SESSION, "{body}");
        assert!(!answer.account_refused, "{body}");
        assert_eq!(answer.retry_after.as_deref(), retry_after, "{body}");
        assert!(!answer.message.contains("SSO."), "{body}");
    }
}

#[test]
fn codex_unavailable_model_is_typed_under_each_of_its_statuses() {
    for (head, status) in [("400 Bad Request", 400), (FORBIDDEN, 403), (NO_SUCH, 404)] {
        for error in [
            json!({"code":"model_not_found"}),
            json!({
                "message":"The model does not exist or you do not have access to it.",
                "type":"invalid_request_error",
                "code":"model_not_found"
            }),
            json!({
                "code":"model_not_found",
                "message":"model_not_in_accessible_catalog",
                "subreason":"model_not_in_accessible_catalog"
            }),
        ] {
            let answer = codex_refusal(head, error.clone());
            assert_eq!(answer.status, status, "{error}");
            assert_eq!(answer.kind.as_deref(), Some("model_not_found"), "{error}");
            assert_eq!(answer.message, UNAVAILABLE_MODEL, "{head} {error}");
            assert!(!answer.account_refused, "{error}");
        }
    }
}

#[test]
fn codex_denials_name_the_account_by_its_label() {
    let workspace = json!({"detail":{"code":"invalid_workspace_selected"}}).to_string();
    let mut key = Credential::api_key(TOKEN);
    key.account_label = Some("work".into());
    for (head, body, text) in [
        (
            FORBIDDEN,
            workspace.clone(),
            "Codex subscription account work is not allowed to use Codex in its ChatGPT \
             workspace. Ask the workspace's administrator for access, or sign in again and \
             choose another workspace.",
        ),
        (
            FORBIDDEN,
            json!({"error":{"code":"daybreak_red_strong_session_required"}}).to_string(),
            "Codex subscription account work needs a stronger sign-in. Sign in again with a \
             passkey or SSO, then retry.",
        ),
        (
            NO_SUCH,
            json!({"error":{"code":"model_not_found"}}).to_string(),
            "Codex subscription account work cannot use the selected model (fixture-model). It \
             may not exist or the account may not have access to it. Choose another model.",
        ),
    ] {
        let answer = codex_final(head, &body, &key, &request());
        assert_eq!(answer.message, text);
    }
    key.account_label = Some("  ".into());
    let unnamed = codex_final(FORBIDDEN, &workspace, &key, &request());
    assert_eq!(unnamed.message, DENIED_WORKSPACE);
    // A label is bounded as the Model ID is.
    key.account_label = Some(format!("w\u{1b}-{TOKEN}-{}", "k".repeat(300)));
    let bounded = codex_final(FORBIDDEN, &workspace, &key, &request());
    let named = format!(
        "Codex subscription account w-[redacted]-{} is not allowed",
        "k".repeat(160 - "w-fixture-chatgpt-token-".len())
    );
    assert!(bounded.message.starts_with(&named), "{}", bounded.message);
}

#[test]
fn codex_unavailable_model_text_bounds_the_model_id() {
    let key = Credential::api_key(TOKEN);
    for (model, shown) in [
        (format!("m-{TOKEN}"), "(m-[redacted])".to_owned()),
        ("a".repeat(300), format!("({})", "a".repeat(160))),
        ("a\u{1b}[31mb".to_owned(), "(a[31mb)".to_owned()),
    ] {
        let mut request = request();
        request.model = model;
        let body = r#"{"error":{"code":"model_not_found"}}"#;
        let answer = codex_final(NO_SUCH, body, &key, &request);
        assert!(answer.message.contains(&shown), "{}", answer.message);
        assert!(!answer.message.contains(TOKEN), "{}", answer.message);
    }
}

#[test]
fn codex_typed_denial_beside_a_revoked_token_refuses_no_account() {
    for (head, error, kind, text) in [
        (
            FORBIDDEN,
            json!({"type":"session_revoked","code":"codex_workspace_access_denied"}),
            "workspace_access_denied",
            DENIED_WORKSPACE,
        ),
        (
            FORBIDDEN,
            json!({"type":"token_revoked","code":"daybreak_red_strong_session_required"}),
            "strong_session_required",
            STRONGER_SESSION,
        ),
        (
            "400 Bad Request",
            json!({"type":"token_revoked","code":"model_not_found"}),
            "model_not_found",
            UNAVAILABLE_MODEL,
        ),
    ] {
        let answer = codex_refusal(head, error.clone());
        assert!(!answer.account_refused, "{error}");
        assert_eq!(answer.kind.as_deref(), Some(kind), "{error}");
        assert_eq!(answer.message, text, "{error}");
    }
    assert!(codex_refusal(FORBIDDEN, json!({"code":"session_revoked"})).account_refused);
}

#[test]
fn codex_typed_denial_gets_no_recovery_and_no_resend() {
    let key = Credential::api_key(TOKEN);
    for (head, body) in [
        (
            FORBIDDEN,
            json!({"detail":{"code":"invalid_workspace_selected"}}),
        ),
        (
            FORBIDDEN,
            json!({"error":{"code":"daybreak_red_strong_session_required"}}),
        ),
        (NO_SUCH, json!({"error":{"code":"model_not_found"}})),
    ] {
        let recovered = std::cell::Cell::new(0);
        let mut resends = 0;
        let (endpoint, worker) = mock(vec![(head, body.to_string())]);
        let result = send_with_recovery(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request(),
            Sinks {
                delta: &mut |part| resends += usize::from(matches!(part, Delta::Resent)),
                event: &mut |_| {},
            },
            &Interrupt::default(),
            Some(Box::new(|| {
                recovered.set(recovered.get() + 1);
                Ok(Credential::api_key("synthetic-renewed"))
            })),
        );
        assert!(matches!(result, Err(TurnError::Answered(_))), "{body}");
        assert_eq!((recovered.get(), resends), (0, 0), "{body}");
        assert_eq!(worker.join().unwrap().len(), 1, "{body}");
    }
}

#[test]
fn codex_service_restriction_comes_before_a_typed_denial() {
    let limited = json!({"type":"FreeUsageLimitError","code":"model_not_found"});
    let answer = codex_refusal(FORBIDDEN, limited);
    assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
    assert_ne!(answer.message, UNAVAILABLE_MODEL);
    assert!(!answer.account_refused);
    let key = Credential::api_key(TOKEN);
    let failed = codex_answer(
        FORBIDDEN,
        r#"{"error":{"name":"FreeTierError","code":"invalid_workspace_selected"}}"#,
        Access::Codex(&key, None),
    );
    assert!(matches!(failed, TurnError::Failed(_)), "{failed:?}");
}

#[test]
fn codex_replies_outside_the_typed_denials_keep_their_path() {
    const UNAVAILABLE: &str = "503 Service Unavailable";
    const NAMED: &str = r#"{"error":{"code":"model_not_found","message":"No such model"}}"#;
    let key = Credential::api_key(TOKEN);
    let codex = Access::Codex(&key, None);
    for (head, body, access, message, retry) in [
        (
            "401 Unauthorized",
            r#"{"detail":{"code":"invalid_workspace_selected"}}"#,
            codex,
            Some(PLAIN_FAILURE),
            "false",
        ),
        (
            UNAVAILABLE,
            r#"{"detail":{"code":"codex_workspace_access_denied"}}"#,
            codex,
            Some(PLAIN_FAILURE),
            "true",
        ),
        (
            UNAVAILABLE,
            r#"{"error":{"code":"daybreak_red_strong_session_required"}}"#,
            codex,
            Some("daybreak_red_strong_session_required"),
            "true",
        ),
        (
            FORBIDDEN,
            "invalid_workspace_selected",
            codex,
            Some(PLAIN_FAILURE),
            "false",
        ),
        (FORBIDDEN, "", codex, Some(PLAIN_FAILURE), "false"),
        (
            FORBIDDEN,
            r#"{"error":{"code":"access_program_not_enabled"}}"#,
            codex,
            Some("access_program_not_enabled"),
            "false",
        ),
        (
            FORBIDDEN,
            r#"{"error":{"code":"inference_hook_denied","message":"blocked"}}"#,
            codex,
            Some("inference_hook_denied: blocked"),
            "false",
        ),
        (
            "422 Unprocessable Entity",
            NAMED,
            codex,
            Some("model_not_found: No such model"),
            "true",
        ),
        (
            "500 Internal Server Error",
            NAMED,
            codex,
            Some("model_not_found: No such model"),
            "true",
        ),
        (
            NO_SUCH,
            r#"{"error":{"type":"model_not_found"}}"#,
            codex,
            Some("model_not_found"),
            "true",
        ),
        (
            NO_SUCH,
            r#"{"detail":{"code":"model_not_found"}}"#,
            codex,
            None,
            "true",
        ),
        (
            NO_SUCH,
            r#"{"error":"model_not_found"}"#,
            codex,
            None,
            "true",
        ),
        (
            FORBIDDEN,
            r#"{"detail":{"code":"invalid_workspace_selected"}}"#,
            Access::Zen,
            None,
            "false",
        ),
        (
            NO_SUCH,
            r#"{"error":{"code":"model_not_found"}}"#,
            Access::Zen,
            None,
            "true",
        ),
    ] {
        let TurnError::Answered(answer) = codex_answer(head, body, access) else {
            panic!("{head} {body}")
        };
        if let Some(message) = message {
            assert_eq!(answer.message, message, "{head} {body}");
        }
        assert!(
            ![DENIED_WORKSPACE, STRONGER_SESSION, UNAVAILABLE_MODEL]
                .contains(&answer.message.as_str()),
            "{head} {body}"
        );
        assert!(
            !matches!(
                answer.kind.as_deref(),
                Some("workspace_access_denied" | "strong_session_required")
            ),
            "{head} {body}"
        );
        assert_eq!(answer.should_retry.as_deref(), Some(retry), "{head} {body}");
    }
}

#[test]
fn codex_interruption_discards_state_before_the_turn_is_dropped() {
    let key = Credential::api_key(TOKEN);
    let part = json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"partial"});
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: interrupted", sse(&[part]).1),
        sse(&[final_text("OK")]),
    ]);
    let target = Target {
        endpoint: &endpoint,
        access: Access::Codex(&key, None),
    };
    let turn = Arc::new(RequestTurn::new("one".into()));
    let stop = Interrupt::default().for_turn(Some(turn.clone()));
    let result = send_to(
        target,
        &request(),
        &mut |delta| {
            if matches!(delta, Delta::Text(_)) {
                stop.set();
            }
        },
        &mut |_| {},
        &stop,
    );
    assert!(matches!(result, Err(TurnError::Interrupted)));
    // Even a retained handle cannot replay a cancelled stream's state.
    send_to(
        target,
        &request(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default().for_turn(Some(turn)),
    )
    .unwrap();
    let records = worker.join().unwrap();
    assert_eq!(records[1].state(), None);
    assert_eq!(records[0].session(), records[1].session());
    assert_ne!(
        records[0].json["client_metadata"]["turn_id"],
        records[1].json["client_metadata"]["turn_id"]
    );
}

#[test]
fn codex_model_changes_discard_turn_state() {
    let key = Credential::api_key(TOKEN);
    let ok = sse(&[final_text("OK")]);
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: initial", ok.1.clone()),
        ("200 OK\r\nx-codex-turn-state: switched", ok.1.clone()),
        ok.clone(),
        ok,
    ]);
    let id = "00000000-0000-4000-8000-000000000001";
    let turn = Interrupt::default().for_turn(Some(Arc::new(RequestTurn::new(id.into()))));
    for model in ["fixture-a", "fixture-b", "fixture-b", "fixture-a"] {
        let mut request = request();
        request.model = model.into();
        send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, None),
            },
            &request,
            &mut |_| {},
            &mut |_| {},
            &turn,
        )
        .unwrap();
    }
    let records = worker.join().unwrap();
    assert_eq!(records[1].state(), None);
    assert_eq!(records[2].state(), Some("switched"));
    assert_eq!(records[3].state(), None);
    for record in records {
        assert_eq!(record.session(), id);
    }
}

#[test]
fn codex_state_only_within_turn() {
    let mut key = Credential::api_key(TOKEN);
    key.account_id = Some("first".into());
    let ok = sse(&[final_text("OK")]);
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: s1", ok.1.clone()),
        ("200 OK\r\nx-codex-turn-state: s2", ok.1.clone()),
        ok.clone(),
        ("200 OK\r\nx-codex-turn-state: s3", ok.1.clone()),
        ok.clone(),
        ok.clone(),
        ok,
    ]);
    let turn = Interrupt::default().for_turn(Some(Arc::new(RequestTurn::new("one".into()))));
    let next = turn.for_turn(Some(Arc::new(RequestTurn::new("one".into()))));
    let mut other = key.clone();
    other.account_id = Some("other".into());
    for (interrupt, account) in [
        (&turn, &key),
        (&turn, &key),
        (&turn, &key),
        (&turn, &other),
        (&turn, &other),
        (&next, &key),
        (&next, &other),
    ] {
        send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(account, None),
            },
            &request(),
            &mut |_| {},
            &mut |_| {},
            interrupt,
        )
        .unwrap();
    }
    let records = worker.join().unwrap();
    for (index, record) in records.iter().enumerate() {
        let state = [None, Some("s1"), Some("s1"), None, Some("s3"), None, None];
        assert_eq!(record.state(), state[index]);
        assert_eq!(record.session(), records[0].session());
    }
    let turn_id = |i: usize| &records[i].json["client_metadata"]["turn_id"];
    assert_eq!(turn_id(0), turn_id(2));
    assert_ne!(turn_id(0), turn_id(3));
    assert_ne!(turn_id(0), turn_id(5));
}

impl RequestRecord {
    fn state(&self) -> Option<&str> {
        self.head
            .lines()
            .find_map(|line| line.strip_prefix("x-codex-turn-state: "))
    }

    fn session(&self) -> &str {
        let id = self.json["prompt_cache_key"].as_str().unwrap();
        assert!(crate::application::session::is_uuid(id));
        let metadata = &self.json["client_metadata"];
        assert_eq!(metadata["session_id"], id);
        assert_eq!(metadata["thread_id"], id);
        let turn: Value =
            serde_json::from_str(metadata["x-codex-turn-metadata"].as_str().unwrap()).unwrap();
        assert_eq!(turn["session_id"], id);
        assert_eq!(turn["thread_id"], id);
        assert_eq!(turn["turn_id"], metadata["turn_id"]);
        let fields = || self.head.lines().filter_map(|line| line.split_once(": "));
        for header in ["session-id", "thread-id", "x-client-request-id"] {
            let mut values = fields()
                .filter(|(name, _)| name.eq_ignore_ascii_case(header))
                .map(|(_, value)| value);
            assert_eq!(values.next(), Some(id));
            assert!(values.next().is_none());
        }
        assert!(!fields().any(|(name, _)| matches!(name, "session_id" | "thread_id")));
        assert!(self
            .head
            .contains(&format!("x-codex-window-id: {id}:0\r\n")));
        id
    }
}

fn loopback_chat(endpoint: Endpoint) -> Chat {
    use crate::adapters::output::credentials::Memory;
    use crate::application::chat::{Catalog, Provider};

    struct Loopback(Endpoint);
    impl Provider for Loopback {
        fn id(&self) -> &str {
            "openai"
        }
        fn name(&self) -> &str {
            "OpenAI"
        }
        fn connect(&self, _: &Credential) -> Result<Catalog, String> {
            Ok(Catalog::default())
        }
        fn stream(
            &self,
            request: &Request,
            key: &Credential,
            delta: &mut dyn FnMut(Delta),
            event: &mut dyn FnMut(Event),
            interrupt: &Interrupt,
        ) -> Result<Reply, TurnError> {
            send_to(
                Target {
                    endpoint: &self.0,
                    access: Access::Codex(key, None),
                },
                request,
                delta,
                event,
                interrupt,
            )
        }
    }

    Chat::new(vec![Arc::new(Loopback(endpoint))], Box::<Memory>::default())
}

#[test]
fn codex_session_survives_tools_compaction_model_switch_and_resume() {
    use crate::domain::journal::Reopened;

    let open = |endpoint, id: &str| {
        let mut chat = loopback_chat(endpoint);
        chat.set_session_id(id);
        chat.use_environment("openai", "FIXTURE", Credential::api_key(TOKEN));
        chat.login("openai").unwrap();
        chat.choose_headless("openai::fixture-model").unwrap();
        chat
    };
    let id = "00000000-0000-4000-8000-000000000001";
    let other = "00000000-0000-4000-8000-000000000002";
    let ok = sse(&[final_text("OK")]);
    let call = json!({"type":"response.completed","response":{"output":[
        {"type":"function_call","id":"fc_a","call_id":"call_a","name":"Read","arguments":"{}"}
    ]}});
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: main", sse(&[call]).1),
        ("200 OK\r\nx-codex-turn-state: title", ok.1.clone()),
        ok.clone(),
        ok.clone(),
        ok.clone(),
        ok.clone(),
        ok.clone(),
        ok.clone(),
    ]);
    let mut chat = open(endpoint, id);
    let stop = Interrupt::default();
    let first = chat.submit("same opening").unwrap();
    let reply = first.run(&mut |_| {}, &stop).unwrap();
    // Titles are local today. Exercise the provider helper without adding a title call.
    for prompt in ["title", "revised title"] {
        first
            .helper_for("title", prompt)
            .unwrap()
            .send(&stop)
            .unwrap();
    }
    let mut messages = first.messages().to_vec();
    messages.push(Message::AssistantBlocks(reply.content));
    messages.push(Message::UserBlocks(vec![Content::ToolResult(ToolResult {
        tool_use_id: "call_a".into(),
        content: "done".into(),
        text_block: false,
        image: None,
        blocks: Vec::new(),
        outcome: crate::domain::action::Outcome::Ran(Some(true)),
    })]));
    first
        .continue_with(&messages, &mut |_| {}, &mut |_| {}, &stop)
        .unwrap();
    chat.finish("OK");
    chat.submit("second")
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    chat.finish("OK");
    chat.summarize("", None)
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    chat.compaction("")
        .unwrap()
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    chat.compact("short".into());
    chat.choose_headless("openai::another-model").unwrap();
    chat.submit("third")
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    chat.finish("OK");
    let records = worker.join().unwrap();
    let turn = |i: usize| &records[i].json["client_metadata"]["turn_id"];
    for i in [0, 3, 4, 7] {
        assert_eq!(records[i].session(), id);
    }
    assert_eq!(turn(0), turn(3));
    assert_ne!(turn(0), turn(4));
    assert_ne!(turn(4), turn(7));
    assert_eq!(records[7].json["model"], "another-model");
    assert_eq!(records[3].state(), Some("main"));
    assert!(records[3].json["input"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["type"] == "function_call_output" && item["call_id"] == "call_a"));
    for i in [0, 1, 2, 4, 5, 6, 7] {
        assert_eq!(records[i].state(), None);
    }
    assert_eq!(records[1].session(), records[2].session());
    assert_ne!(turn(1), turn(2));
    let scopes: std::collections::HashSet<_> = [0, 1, 5, 6]
        .map(|i| records[i].session())
        .into_iter()
        .collect();
    assert_eq!(scopes.len(), 4);

    let saved = Reopened {
        id: Some(id.into()),
        history: chat.history().to_vec(),
        ..Default::default()
    };
    let (endpoint, worker) = mock(vec![ok.clone()]);
    let mut resumed = open(endpoint, saved.id.as_deref().unwrap());
    resumed.reopen_headless(&saved).unwrap();
    resumed
        .submit("again")
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    let resumed = worker.join().unwrap();
    assert_eq!(resumed[0].session(), id);
    assert_eq!(resumed[0].state(), None);
    assert_ne!(&resumed[0].json["client_metadata"]["turn_id"], turn(7));

    let (endpoint, worker) = mock(vec![ok]);
    open(endpoint, other)
        .submit("same opening")
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    let separate = worker.join().unwrap();
    assert_eq!(separate[0].session(), other);
    assert_eq!(separate[0].state(), None);
}

#[test]
fn codex_combo_changeover_and_three_agent_rounds() {
    use crate::application::{chat::AgentTurn, combo::parse_combos};

    let ok = sse(&[final_text("OK")]);
    let (endpoint, worker) = mock(vec![
        ("200 OK\r\nx-codex-turn-state: original", ok.1.clone()),
        (
            "429 Too Many Requests",
            json!({"error":{"type":"usage_limit_reached"}}).to_string(),
        ),
        ("200 OK\r\nx-codex-turn-state: parent", ok.1.clone()),
        ("200 OK\r\nx-codex-turn-state: child", ok.1.clone()),
        ok.clone(),
        ok.clone(),
        ok.clone(),
        ok,
    ]);
    let mut chat = loopback_chat(endpoint);
    chat.set_session_id("parent");
    let combo = parse_combos(
        &json!({"combos":{"team":{"strategy":"priority","continueTurn":true,"targets":[
            {"provider":"openai","model":"fixture-model","account":"one"},
            {"provider":"openai","model":"fixture-model","account":"two"}
        ]}}}),
    )
    .unwrap()
    .remove("team")
    .unwrap();
    let keys = ["one", "two"].map(|id| {
        let mut key = Credential::api_key(TOKEN);
        key.account_id = Some(id.into());
        key
    });
    chat.select_combo(combo, keys.into()).unwrap();
    let outgoing = chat.submit("prompt").unwrap();
    let stop = Interrupt::default();
    outgoing.run(&mut |_| {}, &stop).unwrap();
    outgoing.run(&mut |_| {}, &stop).unwrap();
    let child = AgentTurn::new("first".into());
    let sibling = AgentTurn::new("second".into());
    for agent in [&child, &child, &child, &sibling] {
        outgoing
            .isolated(request(), Some(agent), &mut |_| {}, &stop)
            .unwrap();
    }
    outgoing.run(&mut |_| {}, &stop).unwrap();
    let records = worker.join().unwrap();
    let turn = |i: usize| &records[i].json["client_metadata"]["turn_id"];
    assert_eq!(records[0].state(), None);
    assert_eq!(records[1].state(), Some("original"));
    assert_eq!(records[0].session(), records[1].session());
    assert_eq!(turn(0), turn(1));
    assert_eq!(records[1].session(), records[2].session());
    assert_ne!(turn(1), turn(2));
    assert_eq!(records[2].state(), None);
    assert_ne!(records[2].session(), records[3].session());
    assert_eq!(records[3].state(), None);
    for i in [4, 5] {
        assert_eq!(records[i].session(), records[3].session());
        assert_eq!(turn(i), turn(3));
        assert_eq!(records[i].state(), Some("child"));
    }
    assert_ne!(records[6].session(), records[3].session());
    assert_eq!(records[6].state(), None);
    assert_eq!(records[7].state(), Some("parent"));
    assert_eq!(turn(7), turn(2));
}

#[test]
fn codex_schema_patterns_the_backend_rejects_are_dropped() {
    let mut schema = json!({"type":"object","properties":{
        "name":{"type":"string","pattern":"^(?=a)\\p{L}+$"},
        "plain":{"type":"string","pattern":"^[a-z]+$"}}});
    super::input::strip_unsupported_patterns(&mut schema);
    assert!(schema["properties"]["name"].get("pattern").is_none());
    assert_eq!(schema["properties"]["plain"]["pattern"], "^[a-z]+$");
}

#[test]
fn codex_stream_keeps_encrypted_reasoning_for_replay() {
    let request = request();
    let credential = Credential::api_key(TOKEN);
    let mut stream = Stream::new(
        Instant::now(),
        &request,
        None,
        Access::Codex(&credential, None),
    );
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let reasoning = json!({"type":"reasoning","id":"rs_1","summary":[{"type":"summary_text","text":"plan"}],"encrypted_content":"enc-999"});
    for event in [
        json!({"type":"response.reasoning_summary_text.delta","output_index":0,"summary_index":0,"delta":"plan"}),
        json!({"type":"response.output_item.done","output_index":0,"item":reasoning}),
        json!({"type":"response.completed","response":{"output":[reasoning,{"type":"message","content":[{"type":"output_text","text":"OK"}]}]}}),
    ] {
        stream.apply(&event.to_string(), &mut sinks).unwrap();
    }
    let reply = stream.finish(&mut sinks).unwrap();
    assert!(
        reply.content.iter().any(|block| matches!(
            block,
            Content::Thinking { thinking, signature, .. } if thinking == "plan" && signature == "enc-999"
        )),
        "{:?}",
        reply.content
    );
}

#[test]
fn codex_replays_each_reasoning_item_once_even_without_summary_text() {
    let credential = Credential::api_key(TOKEN);
    let access = Access::Codex(&credential, None);
    let mut request = request();
    let mut stream = Stream::new(Instant::now(), &request, None, access);
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let items = json!([
        {"type":"reasoning","encrypted_content":"one","summary":[]},
        {"type":"reasoning","encrypted_content":"two","summary":[
            {"type":"summary_text","text":"first"},
            {"type":"summary_text","text":"second"}
        ]}
    ]);
    stream
        .json_reply(&json!({"status":"completed","output":items}), &mut sinks)
        .unwrap();
    let reply = stream.finish(&mut sinks).unwrap();
    request.messages = vec![Message::AssistantBlocks(reply.content)];
    let body: Value =
        serde_json::from_str(&input::body(&request, None, true, access, None).unwrap()).unwrap();
    let input: &[Value] = body["input"].as_array().unwrap();
    assert_eq!(&input[1..], items.as_array().unwrap().as_slice());
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
}

#[test]
fn codex_replays_encrypted_reasoning_before_the_call_it_produced() {
    let credential = Credential::api_key("synthetic-plan");
    let access = Access::Codex(&credential, None);
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let mut request = request();
    request.messages = vec![
        Message::User("hi".into()),
        Message::AssistantBlocks(vec![
            Content::Thinking {
                thinking: "plan".into(),
                origin: None,
                signature: "enc-123".into(),
                took: None,
            },
            Content::ToolUse(crate::domain::action::ToolUse {
                id: "call_a".into(),
                name: "Read".into(),
                input: json!({"file_path": "a"}).as_object().unwrap().clone(),
            }),
        ]),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult {
            tool_use_id: "call_a".into(),
            content: "done".into(),
            text_block: false,
            image: None,
            blocks: Vec::new(),
            outcome: crate::domain::action::Outcome::Ran(Some(true)),
        })]),
    ];
    send_to(
        Target {
            endpoint: &endpoint,
            access,
        },
        &request,
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    )
    .unwrap();
    let record = &worker.join().unwrap()[0];
    let input = record.json["input"].as_array().unwrap();
    let reasoning = input
        .iter()
        .find(|item| item["type"] == "reasoning")
        .expect("a replayed reasoning item");
    assert_eq!(reasoning["encrypted_content"], "enc-123");
    assert_eq!(reasoning["summary"][0]["text"], "plan");
    let reasoning_at = input
        .iter()
        .position(|item| item["type"] == "reasoning")
        .unwrap();
    let call_at = input
        .iter()
        .position(|item| item["type"] == "function_call")
        .unwrap();
    assert!(reasoning_at < call_at);
}

#[test]
fn explicit_service_refusals_and_codex_authentication_failures_stop() {
    let (endpoint, worker) = mock(vec![
        (
            "429 Too Many Requests",
            json!({"error":{"type":"FreeUsageLimitError","message":"Limit reached."}}).to_string(),
        ),
        (
            "401 Unauthorized",
            json!({"error":{"message":format!("Invalid token {TOKEN}")}}).to_string(),
        ),
    ]);
    let request = request();
    let credential = Credential::api_key(TOKEN);
    for (access, status) in [(Access::Zen, 429), (Access::Codex(&credential, None), 401)] {
        let result = send_to(
            Target {
                endpoint: &endpoint,
                access,
            },
            &request,
            &mut |_| {},
            &mut |event| assert!(!matches!(event, Event::Retry(_))),
            &Interrupt::default(),
        );
        let Err(TurnError::Answered(answer)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(answer.status, status);
        if status == 429 {
            assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
        } else {
            assert!(!answer.message.contains(TOKEN));
            assert!(answer.message.contains("[redacted]"));
        }
    }
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn codex_does_not_recover_after_content() {
    let key = Credential::api_key(TOKEN);
    let (endpoint, worker) = mock(vec![
        sse(&[final_text(" ")]),
        ("401 Unauthorized", "{}".into()),
    ]);
    let result = send_with_recovery(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, None),
        },
        &request(),
        Sinks {
            delta: &mut |_| {},
            event: &mut |_| {},
        },
        &Interrupt::default(),
        Some(Box::new(|| panic!("replayed after content"))),
    );
    assert!(matches!(result, Err(TurnError::Answered(a)) if a.status == 401));
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn a_completed_empty_reply_gets_one_streaming_follow_up() {
    let empty =
        json!({"type":"response.completed","response":{"output":[],"usage":{"input_tokens":2}}});
    let (endpoint, worker) = mock(vec![sse(&[empty]), sse(&[final_text("Visible.")])]);
    let mut follow_ups = 0;
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Zen,
        },
        &request(),
        &mut |_| {},
        &mut |event| {
            if matches!(event, Event::FollowUp(_)) {
                follow_ups += 1;
            }
        },
        &Interrupt::default(),
    )
    .unwrap();
    assert_eq!(reply.text, "Visible.");
    assert_eq!(reply.usage.input_tokens, 2);
    assert_eq!(reply.requests, 2);
    assert_eq!(follow_ups, 1);
    let records = worker.join().unwrap();
    assert!(records.iter().all(|record| record.json["stream"] == true));
    assert!(
        records[1].json["input"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("no visible output")
    );
}

/// The body of a Codex request names the level [`codex_effort`] tells, for each effort and on
/// both kinds of Model.
#[test]
fn a_codex_body_names_the_level_that_is_told() {
    let done = final_text("OK");
    let key = Credential::api_key(TOKEN);
    for (model, lite, effort, level) in [
        ("fixture-model", false, None, "low"),
        ("fixture-model", false, Some("none"), "none"),
        ("fixture-model", false, Some("high"), "high"),
        ("gpt-6-sol", true, None, "medium"),
        ("gpt-6-sol", true, Some("none"), "low"),
        ("gpt-6-sol", true, Some("xhigh"), "xhigh"),
    ] {
        let (endpoint, worker) = mock(vec![sse(std::slice::from_ref(&done))]);
        let mut request = request();
        request.model = model.into();
        send_to(
            Target {
                endpoint: &endpoint,
                access: Access::Codex(&key, effort),
            },
            &request,
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
        let sent = &worker.join().unwrap()[0].json;
        assert_eq!(sent["reasoning"]["effort"], level, "{model}, {effort:?}");
        assert_eq!(codex_effort(model, lite, effort), level, "{model}");
    }
}

/// A short helper request on Codex, whose backend takes no output limit: nothing follows its
/// reply up.
#[test]
fn a_bounded_codex_request_gets_no_follow_up() {
    use crate::application::retry::{Bounds, RequestTurn};
    let empty =
        json!({"type":"response.completed","response":{"output":[],"usage":{"input_tokens":2}}});
    let (endpoint, worker) = mock(vec![sse(&[empty])]);
    let key = Credential::api_key(TOKEN);
    let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
        effort: "low",
        max_output: 2108,
        attempts: 2,
    });
    let reply = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&key, Some("low")),
        },
        &request(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default().for_turn(Some(std::sync::Arc::new(turn))),
    )
    .unwrap();
    assert_eq!(reply.requests, 1);
    let sent = &worker.join().unwrap()[0].json;
    assert_eq!(sent["reasoning"]["effort"], "low");
    assert!(sent.get("max_output_tokens").is_none());
}

#[test]
fn cancellation_during_text_stops_the_turn() {
    let part = json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"partial"});
    let (endpoint, worker) = mock(vec![sse(&[part])]);
    let interrupt = Interrupt::default();
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Zen,
        },
        &request(),
        &mut |delta| {
            if matches!(delta, Delta::Text(_)) {
                interrupt.set();
            }
        },
        &mut |_| {},
        &interrupt,
    );
    assert!(matches!(result, Err(TurnError::Interrupted)));
    assert_eq!(worker.join().unwrap().len(), 1);
}

#[test]
fn the_codex_entry_rejects_header_injection_before_dispatch() {
    let (endpoint, worker) = mock(vec![]);
    let bad = Credential::api_key("token\r\nInjected: value");
    let result = send_to(
        Target {
            endpoint: &endpoint,
            access: Access::Codex(&bad, None),
        },
        &request(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(
        matches!(result, Err(TurnError::Invalid(message)) if message == "Invalid Codex access token.")
    );
    assert!(worker.join().unwrap().is_empty());
}

#[test]
fn a_codex_incomplete_event_is_not_success() {
    let request = request();
    let mut stream = Stream::new(
        Instant::now(),
        &request,
        None,
        Access::Codex(&Credential::api_key(TOKEN), None),
    );
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let event = json!({"type":"response.incomplete","response":{"status":"incomplete"}});
    assert!(stream.apply(&event.to_string(), &mut sinks).is_err());
    assert!(stream.json_reply(&event["response"], &mut sinks).is_err());
}

/// What is told of a request on a ChatGPT account whose Models' levels are not known is what its
/// body names: the adapter's own level, whatever was asked for.
#[test]
fn a_codex_body_names_the_level_that_is_told_without_a_listing() {
    use crate::adapters::output::openai::OpenAi;
    use crate::application::chat::{Provider, NO_EFFORT};
    let grant = json!({"plan_provider":"openai","access_token":"synthetic"});
    let key = Credential::oauth(grant, Some("told-without-listing".into()))
        .unwrap()
        .with_access_token("synthetic".into());
    assert!(key.is_plan());
    let adapter = OpenAi::new(|_| None);
    for model in ["gpt-6.2-sol", "gpt-5.5-codex"] {
        for asked in [None, Some("high"), Some(NO_EFFORT)] {
            let told = adapter.effort_sent(model, &key, asked);
            // What `stream` hands to the Codex request.
            let level = adapter.effort.openai_level(model, &key, asked).unwrap();
            let mut request = request();
            request.model = model.into();
            let turn = RequestTurn::new("one".into());
            let identity = CodexIdentity::for_request(&request, &turn, &key);
            let access = Access::Codex(&key, level.as_deref());
            let body = input::body(&request, None, true, access, Some(&identity)).unwrap();
            let body: Value = serde_json::from_str(&body).unwrap();
            let sent = body["reasoning"]["effort"].as_str();
            assert!(sent.is_some(), "{model}, {asked:?}");
            assert_eq!(told.as_deref(), sent, "{model}, {asked:?}");
        }
    }
}
