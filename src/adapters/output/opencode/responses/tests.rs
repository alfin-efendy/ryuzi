use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::json;

use crate::application::tools::ToolSpec;
use crate::domain::{
    action::ToolResult,
    context::{Context, SystemBlock},
    session::Message,
    turn::Block,
};

const TIMEOUT: Duration = Duration::from_secs(5);
const TOKEN: &str = "fixture-chatgpt-token";

struct RequestRecord {
    head: String,
    json: Value,
}

fn mock(replies: Vec<(&'static str, String)>) -> (Endpoint, JoinHandle<Vec<RequestRecord>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint =
        Endpoint::parse(&format!("http://{}/v1", listener.local_addr().unwrap())).unwrap();
    let worker = thread::spawn(move || {
        replies.into_iter().map(|(status, body)| {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut reader = BufReader::new(socket);
            let mut head = String::new();
            loop {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                if head.ends_with("\r\n\r\n") { break; }
            }
            let length = head.lines().find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap().parse().unwrap();
            let mut incoming = vec![0; length];
            reader.read_exact(&mut incoming).unwrap();
            let content_type = if status == "200 OK" { "text/event-stream" } else { "application/json" };
            write!(reader.get_mut(),
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nX-Request-Id: fixture-id\r\nX-Should-Retry: true\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ).unwrap();
            RequestRecord { head, json: serde_json::from_slice(&incoming).unwrap() }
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
        .contains(&format!("User-Agent: {USER_AGENT}\r\n")));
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
fn registered_codex_stream_uses_native_tools_and_ryuzi_identity() {
    let mut key = Credential::api_key("synthetic-plan");
    key.account_id = Some("local-only".into());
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
    assert!(req.head.contains(&format!("User-Agent: {USER_AGENT}\r\n")));
    assert!(!req.head.contains("local-only"));
    assert_eq!(req.json["tools"][0]["name"], "Read");
    assert_eq!(req.json["input"][0]["role"], "user");
    assert_eq!(req.json["reasoning"]["effort"], "medium");
    assert_eq!(req.json["instructions"], "Local instructions.");
    assert_eq!(req.json["store"], false);
    assert_eq!(req.json["stream"], true);
}

#[test]
fn chatgpt_uses_preview_payload_and_its_own_bearer_token() {
    let credential = Credential::api_key(TOKEN);
    let access = Access::ChatGpt(&credential, Some("high"));
    assert_eq!(access.base_url(), "https://api.openai.com/v1");
    let (endpoint, worker) = mock(vec![sse(&[final_text("OK")])]);
    let mut request = request();
    request
        .messages
        .insert(0, Message::System("An earlier instruction.".into()));
    let reply = send_to(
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
    assert_eq!(reply.text, "OK");
    let record = &worker.join().unwrap()[0];
    assert!(record.head.starts_with("POST /v1/responses HTTP/1.1\r\n"));
    assert!(record
        .head
        .contains(&format!("Authorization: Bearer {TOKEN}\r\n")));
    assert!(record.head.contains("Accept: text/event-stream\r\n"));
    assert_eq!(record.json["store"], false);
    assert_eq!(record.json["stream"], true);
    assert_eq!(record.json["instructions"], "Local instructions.");
    assert_eq!(record.json["reasoning"]["effort"], "high");
    let input = record.json["input"].as_array().unwrap();
    assert_eq!(input[0]["type"], "additional_tools");
    assert_eq!(input[0]["role"], "developer");
    assert_eq!(input[0]["tools"][0]["name"], "Read");
    assert!(input.iter().all(|item| item["role"] != "system"));
    assert!(input
        .iter()
        .any(|item| item["role"] == "developer" && item["content"] == "Environment facts."));
    let keys: Vec<_> = record
        .json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "model",
            "stream",
            "store",
            "reasoning",
            "instructions",
            "input"
        ]
    );
    assert!(!record.json.to_string().contains(TOKEN));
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
fn explicit_service_refusals_and_chatgpt_authentication_failures_stop() {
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
    for (access, status) in [
        (Access::Zen, 429),
        (Access::ChatGpt(&credential, None), 401),
    ] {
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
fn the_public_chatgpt_entry_rejects_header_injection_before_dispatch() {
    let result = super::super::responses(
        &request(),
        &Credential::api_key("token\r\nInjected: value"),
        None,
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(
        matches!(result, Err(TurnError::Invalid(message)) if message == "Invalid ChatGPT access token.")
    );
}

#[test]
fn a_chatgpt_incomplete_event_is_not_success() {
    let request = request();
    let mut stream = Stream::new(
        Instant::now(),
        &request,
        None,
        Access::ChatGpt(&Credential::api_key(TOKEN), None),
    );
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let event = json!({"type":"response.incomplete","response":{"status":"incomplete"}});
    assert!(stream.apply(&event.to_string(), &mut sinks).is_err());
    assert!(stream.json_reply(&event["response"], &mut sinks).is_err());
}
