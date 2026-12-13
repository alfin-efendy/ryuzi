use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::application::tools::TOOLS;
use crate::domain::context::{Context, SystemBlock};

const KEY: &str = "example-key-for-loopback";
const RESPONSE: &str = "data: {\"id\":\"chatcmpl-1\",\"model\":\"served\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Reply.\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
const EMPTY: &str = "data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":8,\"completion_tokens\":0}}\n\ndata: [DONE]\n\n";
const PARTIAL: &str = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Partial\"}}]}\n\n";

fn request() -> Request {
    Request {
        model: "requested".into(),
        messages: vec![Message::User("Prompt.".into())],
        tools: Vec::new(),
        context: Context::default().into(),
    }
}

fn mock(
    responses: Vec<(&'static str, &'static str, &'static str)>,
) -> (OpenAi, thread::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let adapter = OpenAi::new(|name| (name == BASE_URL).then(|| base.clone()));
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, headers, body) in responses {
            let limit = Instant::now() + Duration::from_secs(3);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() >= limit {
                            return requests;
                        }
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "POST /v1/chat/completions HTTP/1.1");
            let mut length = 0;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("Content-Length") {
                        length = value.trim().parse().unwrap();
                    }
                }
            }
            let mut request = vec![0; length];
            reader.read_exact(&mut request).unwrap();
            requests.push(serde_json::from_slice(&request).unwrap());
            let _ = write!(
                socket,
                "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len(),
            );
        }
        requests
    });
    (adapter, server)
}

#[test]
fn sends_context_and_tools_and_reports_completed_blocks_with_request_id() {
    let (adapter, server) = mock(vec![("200 OK", "X-Request-Id: req-1\r\n", RESPONSE)]);
    let mut request = request();
    request.tools.push(TOOLS[0]);
    request.context = Context {
        compacting: false,
        system: vec![SystemBlock {
            text: "System.".into(),
            cached: false,
        }],
        reminders: vec!["Reminder.".into()],
        environment: Some("Environment.".into()),
    }
    .into();
    let mut events = Vec::new();
    let result = adapter
        .stream(
            &request,
            &Credential::api_key(KEY),
            &mut |_| {},
            &mut |event| events.push(event),
            &Interrupt::default(),
        )
        .unwrap();
    let requests = server.join().unwrap();
    assert_eq!(
        requests[0]["messages"],
        json!([
            {"role":"system","content":"System."},
            {"role":"user","content":"Reminder.\n\nPrompt."},
            {"role":"system","content":"Environment."},
        ])
    );
    assert_eq!(requests[0]["tools"][0]["function"]["name"], TOOLS[0].name);
    assert_eq!(result.model, "requested");
    let [Event::BlockStart, Event::Block(part)] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(part.message_id, "chatcmpl-1");
    assert_eq!(part.model, "served");
    assert_eq!(part.request_id.as_deref(), Some("req-1"));
}

#[test]
fn follows_up_an_empty_reply_once_and_combines_usage() {
    let (adapter, server) = mock(vec![("200 OK", "", EMPTY), ("200 OK", "", EMPTY)]);
    let mut events = Vec::new();
    let reply = adapter
        .stream(
            &request(),
            &Credential::api_key(KEY),
            &mut |_| {},
            &mut |event| events.push(event),
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(reply.requests, 2);
    assert_eq!(reply.usage.input_tokens, 16);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    let follow_up = events
        .iter()
        .find_map(|event| match event {
            Event::FollowUp(text) => Some(*text),
            _ => None,
        })
        .unwrap();
    assert_eq!(requests[1]["messages"][0], requests[0]["messages"][0]);
    assert_eq!(requests[1]["messages"][1]["role"], "user");
    assert!(requests[1]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains(follow_up));
}

#[test]
fn retries_a_rejected_request_then_stops_on_a_cut_after_content() {
    let (adapter, server) = mock(vec![
        (
            "429 Too Many Requests",
            "Retry-After: 0\r\nX-Request-Id: req-fail\r\n",
            r#"{"error":{"message":"Try again","type":"rate_limit_error"}}"#,
        ),
        ("200 OK", "", PARTIAL),
    ]);
    let mut deltas = Vec::new();
    let mut events = Vec::new();
    let result = adapter.stream(
        &request(),
        &Credential::api_key(KEY),
        &mut |delta| deltas.push(delta),
        &mut |event| events.push(event),
        &Interrupt::default(),
    );
    assert!(
        matches!(
            result,
            Err(TurnError::Dropped {
                gateway: BASE_URL,
                ..
            })
        ),
        "{result:?}"
    );
    let Event::Retry(retrying) = &events[0] else {
        panic!("{events:?}")
    };
    let TurnError::Answered(answer) = &retrying.error else {
        panic!("{retrying:?}")
    };
    assert_eq!(answer.request_id.as_deref(), Some("req-fail"));
    assert_eq!(answer.retry_after.as_deref(), Some("0"));
    assert_eq!(answer.kind.as_deref(), Some("rate_limit_error"));
    assert!(matches!(deltas[0], Delta::Retry(_)));
    assert_eq!(deltas[1], Delta::Resent);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0], requests[1]);
}

#[test]
fn streams_reasoning_and_interleaved_tool_arguments_and_replays_paired_history() {
    const TOOLS_REPLY: &str = concat!(
        "data: {\"id\":\"cmpl-tools\",\"choices\":[{\"index\":0,\"delta\":{\"reasoning\":\"Check first.\"}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call-1\",\"function\":{\"name\":\"One\",\"arguments\":\"{\\\"value\\\":\"}},{\"index\":0,\"id\":\"call-0\",\"function\":{\"name\":\"Zero\",\"arguments\":\"{\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"value\\\":0}\"}},{\"index\":1,\"function\":{\"arguments\":\"1}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":5,\"prompt_tokens_details\":{\"cached_tokens\":2},\"completion_tokens_details\":{\"reasoning_tokens\":3}}}\n\n",
        "data: [DONE]\n\n",
    );
    let (adapter, server) = mock(vec![("200 OK", "", TOOLS_REPLY), ("200 OK", "", RESPONSE)]);
    let mut request = request();
    let mut deltas = Vec::new();
    let mut events = Vec::new();
    let credential = Credential::api_key(KEY);
    let interrupt = Interrupt::default();
    let reply = adapter
        .stream(
            &request,
            &credential,
            &mut |delta| deltas.push(delta),
            &mut |event| events.push(event),
            &interrupt,
        )
        .unwrap();
    let [Content::Thinking { thinking, .. }, Content::ToolUse(zero), Content::ToolUse(one)] =
        reply.content.as_slice()
    else {
        panic!("{:?}", reply.content)
    };
    assert_eq!(thinking, "Check first.");
    assert_eq!((&*zero.id, &*one.id), ("call-0", "call-1"));
    assert_eq!(zero.input["value"], 0);
    assert_eq!(one.input["value"], 1);
    assert_eq!(reply.stop_reason.as_deref(), Some("tool_use"));
    assert_eq!(reply.requests, 1);
    assert_eq!(reply.usage.input_tokens, 10);
    assert_eq!(reply.usage.cache_read_input_tokens, 2);
    assert_eq!(reply.usage.output_tokens, 5);
    assert_eq!(reply.usage.thinking_tokens, 3);
    assert!(deltas.contains(&Delta::Thinking(thinking.clone())));
    assert!(deltas.contains(&Delta::ToolInput("1}".into())));
    assert!(events
        .iter()
        .any(|event| matches!(event, Event::Thinking { text, .. } if text == thinking)));
    assert!(events.iter().any(
        |event| matches!(event, Event::Block(part) if part.block == Block::ToolUse(one.clone()))
    ));

    use crate::domain::action::{Image, ToolResult};
    let mut image = ToolResult::ran(&zero.id, "", None);
    image.image = Some(Image {
        media_type: "image/png".into(),
        data: "eA==".into(),
    });
    let result = ToolResult::not_run(&one.id, "User denied the action.");
    request
        .messages
        .push(Message::AssistantBlocks(reply.content));
    request
        .messages
        .push(Message::UserBlocks(vec![Content::ToolResult(image)]));
    request
        .messages
        .push(Message::UserBlocks(vec![Content::ToolResult(result)]));
    adapter
        .stream(&request, &credential, &mut |_| {}, &mut |_| {}, &interrupt)
        .unwrap();
    let requests = server.join().unwrap();
    let history = requests[1]["messages"].as_array().unwrap();
    assert_eq!(
        history[1],
        json!({"role":"assistant","content":null,"tool_calls":[
            {"id":"call-0","type":"function","function":{"name":"Zero","arguments":"{\"value\":0}"}},
            {"id":"call-1","type":"function","function":{"name":"One","arguments":"{\"value\":1}"}},
        ]})
    );
    assert_eq!(
        history[2],
        json!({"role":"tool","tool_call_id":"call-0","content":""})
    );
    assert_eq!(
        history[3],
        json!({"role":"tool","tool_call_id":"call-1","content":"User denied the action."})
    );
    assert_eq!(
        history[4]["content"][1]["image_url"]["url"],
        "data:image/png;base64,eA=="
    );
}

#[test]
fn retries_a_pre_stream_cut_and_probes_an_unknown_model_once_without_streaming() {
    const UNKNOWN: &str = r#"{"error":{"message":"No such model","type":"invalid_request_error","code":"model_not_found"}}"#;
    const FULL: &str = r#"{"id":"cmpl-full","model":"served","choices":[{"index":0,"message":{"content":"Full reply."},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":5}}"#;
    let (adapter, server) = mock(vec![
        ("200 OK", "", ""),
        ("404 Not Found", "", UNKNOWN),
        ("200 OK", "X-Request-Id: req-full\r\n", FULL),
    ]);
    let mut events = Vec::new();
    let reply = adapter
        .stream(
            &request(),
            &Credential::api_key(KEY),
            &mut |_| {},
            &mut |event| events.push(event),
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(reply.text, "Full reply.");
    assert_eq!(reply.usage.output_tokens, 5);
    assert!(matches!(&events[0], Event::Retry(retrying) if retrying.error == TurnError::Cut));
    assert!(
        matches!(&events[2], Event::Block(part) if part.request_id.as_deref() == Some("req-full"))
    );
    let requests = server.join().unwrap();
    assert_eq!(requests[0], requests[1]);
    assert_eq!(requests[2]["stream"], false);
    assert!(requests[2].get("stream_options").is_none());
}

#[test]
fn cancellation_stops_during_retry_wait_and_during_the_follow_up() {
    let (adapter, server) = mock(vec![(
        "500 Internal Server Error",
        "Retry-After: 20\r\n",
        "",
    )]);
    let interrupt = Interrupt::default();
    let result = adapter.stream(
        &request(),
        &Credential::api_key(KEY),
        &mut |delta| {
            if matches!(delta, Delta::Retry(_)) {
                interrupt.set();
            }
        },
        &mut |_| {},
        &interrupt,
    );
    assert!(matches!(result, Err(TurnError::Interrupted)));
    assert_eq!(server.join().unwrap().len(), 1);

    let (adapter, server) = mock(vec![("200 OK", "", EMPTY), ("200 OK", "", RESPONSE)]);
    let interrupt = Interrupt::default();
    let result = adapter.stream(
        &request(),
        &Credential::api_key(KEY),
        &mut |delta| {
            if matches!(delta, Delta::Text(_)) {
                interrupt.set();
            }
        },
        &mut |_| {},
        &interrupt,
    );
    assert!(matches!(result, Err(TurnError::Interrupted)));
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn keeps_terminal_error_metadata_and_redacts_an_echoed_key() {
    const DENIED: &str = r#"{"error":{"message":"Rejected example-key-for-loopback","type":"invalid_request_error"}}"#;
    let (adapter, server) = mock(vec![(
        "401 Unauthorized",
        "X-Should-Retry: false\r\nX-Request-Id: req-denied\r\n",
        DENIED,
    )]);
    let error = adapter
        .stream(
            &request(),
            &Credential::api_key(KEY),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap_err();
    let TurnError::Answered(answer) = error else {
        panic!("{error:?}")
    };
    assert_eq!(answer.status, 401);
    assert_eq!(answer.message, "Rejected [redacted]");
    assert_eq!(answer.request_id.as_deref(), Some("req-denied"));
    assert_eq!(answer.should_retry.as_deref(), Some("false"));
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn rejects_invalid_tool_arguments_without_emitting_a_completed_call() {
    const BROKEN: &str = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"bad\",\"function\":{\"name\":\"Test\",\"arguments\":\"{\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let (adapter, server) = mock(vec![("200 OK", "", BROKEN)]);
    let mut deltas = Vec::new();
    let result = adapter.stream(
        &request(),
        &Credential::api_key(KEY),
        &mut |delta| deltas.push(delta),
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(
        matches!(result, Err(TurnError::Failed(message)) if message.starts_with("unreadable tool arguments"))
    );
    assert!(deltas
        .iter()
        .all(|delta| !matches!(delta, Delta::ToolUse(_))));
    assert_eq!(server.join().unwrap().len(), 1);
}
