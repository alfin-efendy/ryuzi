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
fn codex_os_name_maps_known_systems_and_preserves_others() {
    assert_eq!(codex_os_name("windows"), "Windows");
    assert_eq!(codex_os_name("macos"), "macOS");
    assert_eq!(codex_os_name("linux"), "Linux");
    assert_eq!(codex_os_name("freebsd"), "freebsd");
}

#[test]
fn codex_arch_name_maps_known_architectures_and_preserves_others() {
    assert_eq!(codex_arch_name("x86_64"), "x64");
    assert_eq!(codex_arch_name("aarch64"), "arm64");
    assert_eq!(codex_arch_name("x86"), "x86");
    assert_eq!(codex_arch_name("riscv64"), "riscv64");
}

#[test]
fn sends_context_and_tools_and_reports_completed_blocks_with_request_id() {
    let (adapter, server) = mock(vec![("200 OK", "X-Request-Id: req-1\r\n", RESPONSE)]);
    let mut request = request();
    request.tools.push(TOOLS[0]);
    request.context = Context {
        compacting: false,
        compaction_attempts: 0,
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
fn a_compacted_history_sends_the_summary_as_the_first_user_message() {
    // The summary opens the conversation as a user message; the reminders and the
    // environment belong to the first real prompt after it, never to the summary.
    let (adapter, server) = mock(vec![("200 OK", "X-Request-Id: req-1\r\n", RESPONSE)]);
    let mut request = request();
    request.messages = vec![
        Message::Summary("Earlier turns were condensed.".into()),
        Message::Assistant("Reply two.".into()),
        Message::User("Next prompt.".into()),
    ];
    request.context = Context {
        compacting: false,
        compaction_attempts: 0,
        system: vec![SystemBlock {
            text: "System.".into(),
            cached: false,
        }],
        reminders: vec!["Reminder.".into()],
        environment: Some("Environment.".into()),
    }
    .into();
    adapter
        .stream(
            &request,
            &Credential::api_key(KEY),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
    let requests = server.join().unwrap();
    assert_eq!(
        requests[0]["messages"],
        json!([
            {"role":"system","content":"System."},
            {"role":"user","content":"Earlier turns were condensed."},
            {"role":"assistant","content":"Reply two."},
            {"role":"user","content":"Reminder.\n\nNext prompt."},
            {"role":"system","content":"Environment."},
        ])
    );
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

/// What the request goes out on ended as its empty reply came: nothing follows it up.
#[test]
fn an_empty_reply_is_not_followed_up_on_what_has_ended() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (adapter, server) = mock(vec![("200 OK", "", EMPTY), ("200 OK", "", RESPONSE)]);
    let ended = std::sync::Arc::new(AtomicBool::new(false));
    let asks = ended.clone();
    let interrupt = Interrupt::default().while_open(move || match asks.load(Ordering::SeqCst) {
        false => Ok(()),
        true => Err(failed("ENDED".into())),
    });
    let key = Credential::api_key(KEY);
    let ends = &mut |event| {
        ended.fetch_or(matches!(event, Event::FollowUp(_)), Ordering::SeqCst);
    };
    let result = adapter.stream(&request(), &key, &mut |_| {}, ends, &interrupt);
    assert_eq!(result.err(), Some(failed("ENDED".into())));
    assert_eq!(server.join().unwrap().len(), 1);
}

/// The interrupt of a short helper request sent at most twice, for low effort and 2,108 tokens.
fn bounded() -> Interrupt {
    use crate::application::retry::{Bounds, RequestTurn};
    let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
        effort: "low",
        max_output: 2108,
        attempts: 2,
    });
    Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)))
}

/// A short helper request's own bounds take the place of the Model's level, and nothing follows
/// its reply up; any other request goes out as before.
#[test]
fn a_bounded_request_keeps_to_its_bounds() {
    let (adapter, server) = mock(vec![("200 OK", "", RESPONSE), ("200 OK", "", EMPTY)]);
    let mut levels = super::super::catalog::Levels::default();
    levels.choices = vec!["low".into(), "high".into()];
    let listed = [("requested".to_owned(), levels)].into();
    adapter.effort.refresh("openai", listed);
    adapter
        .effort
        .select("openai", "requested", "high")
        .unwrap();
    let send = |interrupt: &Interrupt| {
        let key = Credential::api_key(KEY);
        adapter.stream(&request(), &key, &mut |_| {}, &mut |_| {}, interrupt)
    };
    send(&Interrupt::default()).unwrap();
    assert_eq!(send(&bounded()).unwrap().requests, 1);
    let requests = server.join().unwrap();
    assert_eq!(requests[0]["reasoning_effort"], "high");
    assert!(requests[0].get("max_completion_tokens").is_none());
    assert_eq!(requests[1]["reasoning_effort"], "low");
    assert_eq!(requests[1]["max_completion_tokens"], 2108);
}

/// The interrupt of a sub-agent's requests, which ask for `effort`.
fn asking(effort: Option<&str>) -> Interrupt {
    use crate::application::retry::RequestTurn;
    let turn = RequestTurn::child("s", "agent:a1").asking(effort.map(str::to_owned));
    Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)))
}

/// A sub-agent's own level goes out in the place of the Model's level in force (F12 R12, R66): a
/// level the Model lacks leaves the one in force, and one that asks for none sends none.
#[test]
fn a_sub_agents_request_carries_the_level_it_asks_for() {
    let cases = [
        (None, "high"),
        (Some("low"), "low"),
        (Some("max"), "high"),
        (Some(crate::application::chat::NO_EFFORT), "none"),
    ];
    let (adapter, server) = mock(vec![("200 OK", "", RESPONSE); cases.len()]);
    let mut levels = super::super::catalog::Levels::default();
    levels.choices = vec!["low".into(), "high".into()];
    let listed = [("requested".to_owned(), levels)].into();
    adapter.effort.refresh("openai", listed);
    adapter
        .effort
        .select("openai", "requested", "high")
        .unwrap();
    let key = Credential::api_key(KEY);
    for (asked, _) in cases {
        let interrupt = asking(asked);
        adapter
            .stream(&request(), &key, &mut |_| {}, &mut |_| {}, &interrupt)
            .unwrap();
    }
    let sent = server.join().unwrap();
    assert_eq!(sent.len(), cases.len());
    for ((asked, level), body) in cases.into_iter().zip(sent) {
        assert_eq!(body["reasoning_effort"], level, "{asked:?}");
        // The body's word where it asks for none.
        let told = adapter.effort_sent("requested", &key, asked);
        assert_eq!(told.as_deref().unwrap_or("none"), level, "{asked:?}");
    }
}

/// Before a launch reads the listing of a ChatGPT account, the last one saved tells which levels
/// its Models take, so a sub-agent's own level is not lost to the one in force; the listing this
/// launch read goes before it. What is told is what the body names.
#[test]
fn a_codex_sub_agent_asks_for_a_level_of_the_saved_listing_until_one_is_read() {
    use super::super::catalog::{cache::Listing, Effort, Levels};
    use crate::application::chat::NO_EFFORT;
    let account = "effort-saved-listing";
    let key = Credential::oauth(
        json!({"plan_provider":"openai","access_token":"synthetic"}),
        Some(account.into()),
    )
    .unwrap();
    let levels = |choices: &[&str]| {
        let mut levels = Levels::default();
        levels.choices = choices.iter().map(|level| (*level).to_owned()).collect();
        [("shared".to_owned(), levels)].into()
    };
    let options = vec!["openai::shared".to_owned()];
    let listing = Listing {
        options: options.clone(),
        effort: levels(&["low", "medium", "high"]),
        codex_account: Some(account.into()),
        ..Listing::default()
    };
    let cache = super::super::credentials::Protected::open().catalog_cache();
    cache.unwrap().save("openai", &listing, &Default::default());

    let mut adapter = OpenAi::new(|_| None);
    adapter.effort = Effort::from_settings(&json!({"modelSettings":{
        "openai::shared":{"effortLevel":"medium"}
    }}));
    let told = |asked| adapter.effort_sent("shared", &key, asked);
    assert_eq!(told(None).as_deref(), Some("medium"));
    assert_eq!(told(Some("high")).as_deref(), Some("high"));
    assert_eq!(told(Some("max")).as_deref(), Some("medium"));
    // A Codex body names a level in every case: its own first one where none is asked for.
    assert_eq!(told(Some(NO_EFFORT)).as_deref(), Some("low"));
    (adapter.effort).refresh_codex(account.into(), options, levels(&["low", "medium"]));
    assert_eq!(told(Some("high")).as_deref(), Some("medium"));
    assert_eq!(told(Some("low")).as_deref(), Some("low"));
}

/// The probe of an unknown Model counts among the sends a short helper request may have.
#[test]
fn a_bounded_request_probes_an_unknown_model_only_within_its_attempts() {
    const UNKNOWN: &str = r#"{"error":{"message":"No such model","type":"invalid_request_error","code":"model_not_found"}}"#;
    let refused = ("404 Not Found", "", UNKNOWN);
    for replies in [
        vec![("200 OK", "", ""), refused, refused],
        vec![refused, refused, refused],
    ] {
        let (adapter, server) = mock(replies);
        let key = Credential::api_key(KEY);
        let result = adapter.stream(&request(), &key, &mut |_| {}, &mut |_| {}, &bounded());
        assert!(matches!(result, Err(TurnError::Answered(answer)) if answer.status == 404));
        assert_eq!(server.join().unwrap().len(), 2);
    }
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
fn api_key_401_is_final_and_redacts_an_echoed_key() {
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
            &mut |part| assert!(!matches!(part, Delta::Resent)),
            &mut |event| assert!(!matches!(event, Event::Retry(_))),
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

const FREE_SESSION: &str = "ses_0123456789ababcdefghijklmn";
const OVERLOADED: &str = "{\"error\":{\"type\":\"FreeUsageLimitError\",\"message\":\"The inference service is overloaded. Please try again later.\"}}";
const USAGE_LIMIT: &str =
    "{\"error\":{\"type\":\"FreeUsageLimitError\",\"message\":\"Free usage limit reached.\"}}";

/// A loopback server that also records each request head, for the free lane's headers.
fn mock_head(
    responses: Vec<(&'static str, &'static str, &'static str)>,
) -> (OpenAi, thread::JoinHandle<Vec<(String, Value)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let adapter = OpenAi::new(|name| (name == BASE_URL).then(|| base.clone()));
    listener.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, headers, body) in responses {
            let limit = Instant::now() + Duration::from_secs(10);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < limit, "no request arrived");
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut head = String::new();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            head.push_str(&line);
            let mut length = 0;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                head.push_str(&line);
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
            requests.push((head, serde_json::from_slice(&request).unwrap()));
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
fn opencode_free_stream_uses_opencode_identity_headers() {
    let (adapter, server) = mock_head(vec![("200 OK", "", RESPONSE)]);
    let result = adapter
        .opencode_free(FREE_SESSION.to_owned())
        .stream(
            &request(),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(result.text, "Reply.");
    let requests = server.join().unwrap();
    let head = &requests[0].0;
    assert!(
        head.starts_with("POST /v1/chat/completions HTTP/1.1"),
        "{head}"
    );
    // The subscription TLS transport writes header names lowercase.
    let head = head.to_ascii_lowercase();
    assert!(head.contains("authorization: bearer public\r\n"), "{head}");
    assert!(
        head.contains("user-agent: opencode/latest/2.0.26/cli\r\n"),
        "{head}"
    );
    for name in [
        "x-opencode-client: cli",
        "x-opencode-project: global",
        "x-opencode-session",
        "x-opencode-session-id",
        "x-session-affinity",
        "x-session-id",
    ] {
        assert!(head.contains(name), "{name} missing in {head}");
    }
    assert!(head.contains(FREE_SESSION), "{head}");
}

#[test]
fn opencode_free_429_preserves_the_refusal_and_wait_even_when_overloaded() {
    for (body, expected_kind) in [
        (OVERLOADED, "FreeUsageLimitError"),
        (
            r#"{"error":{"code":"FreeUsageLimitError","type":"error","message":"Limit reached."}}"#,
            "FreeUsageLimitError",
        ),
        (
            r#"{"name":"FreeTierError","message":"Unavailable."}"#,
            "FreeTierError",
        ),
        (
            r#"{"error":{"type":"overloaded_error","message":"Overloaded."}}"#,
            "overloaded_error",
        ),
    ] {
        let (adapter, server) = mock(vec![(
            "429 Too Many Requests",
            "Retry-After: 3600\r\nX-Request-Id: req-wait\r\n",
            body,
        )]);
        let result = adapter.opencode_free(FREE_SESSION.to_owned()).stream(
            &request(),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |event| assert!(!matches!(event, Event::Retry(_)), "unexpected retry"),
            &Interrupt::default(),
        );
        let Err(TurnError::Answered(answer)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(answer.kind.as_deref(), Some(expected_kind));
        assert_eq!(answer.retry_after.as_deref(), Some("3600"));
        assert_eq!(answer.request_id.as_deref(), Some("req-wait"));
        assert_eq!(server.join().unwrap().len(), 1);
    }
}

#[test]
fn opencode_free_429_honors_an_http_date_beyond_the_wait_limit() {
    let (adapter, server) = mock(vec![(
        "429 Too Many Requests",
        concat!(
            "Date: Wed, 21 Oct 2015 07:28:00 GMT\r\n",
            "Retry-After: Wed, 21 Oct 2015 07:29:01 GMT\r\n",
        ),
        r#"{"error":{"message":"Slow down."}}"#,
    )]);
    let result = adapter.opencode_free(FREE_SESSION.to_owned()).stream(
        &request(),
        &Credential::api_key("public"),
        &mut |_| {},
        &mut |event| assert!(!matches!(event, Event::Retry(_)), "unexpected retry"),
        &Interrupt::default(),
    );
    let Err(TurnError::Answered(answer)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(answer.retry_after.as_deref(), Some("61"));
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn opencode_free_429_respects_the_provider_wait_and_retry_veto() {
    for (headers, retry) in [
        ("Retry-After: 2\r\n", true),
        ("Retry-After: 2\r\nX-Should-Retry: false\r\n", false),
    ] {
        let (adapter, server) = mock(vec![(
            "429 Too Many Requests",
            headers,
            r#"{"error":{"type":"rate_limit_error","message":"Slow down."}}"#,
        )]);
        let interrupt = Interrupt::default();
        let mut waits = vec![];
        let result = adapter.opencode_free(FREE_SESSION.to_owned()).stream(
            &request(),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |event| {
                if let Event::Retry(wait) = event {
                    waits.push(wait.delay);
                    interrupt.set();
                }
            },
            &interrupt,
        );
        if retry {
            assert!(matches!(result, Err(TurnError::Interrupted)));
            assert_eq!(waits.len(), 1);
            assert!(waits[0] >= Duration::from_secs(2));
        } else {
            assert!(matches!(result, Err(TurnError::Answered(_))));
            assert!(waits.is_empty());
        }
        assert_eq!(server.join().unwrap().len(), 1);
    }
}

#[test]
fn opencode_free_usage_limit_429_is_not_retried() {
    let (adapter, server) = mock_head(vec![(
        "429 Too Many Requests",
        "Retry-After: 3600\r\n",
        USAGE_LIMIT,
    )]);
    let error = adapter
        .opencode_free(FREE_SESSION.to_owned())
        .stream(
            &request(),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap_err();
    let TurnError::Answered(answer) = &error else {
        panic!("{error:?}")
    };
    assert_eq!(answer.status, 429);
    assert_eq!(answer.kind.as_deref(), Some("FreeUsageLimitError"));
    assert_eq!(server.join().unwrap().len(), 1);
}

/// The free lane refuses `stream: false` outright, so the unknown-model probe's
/// unstreamed retry must still go out streamed (and be parsed as a stream).
#[test]
fn opencode_free_unstreamed_fallback_still_streams() {
    const UNKNOWN: &str = r#"{"error":{"message":"No such model","type":"invalid_request_error","code":"model_not_found"}}"#;
    let (adapter, server) = mock_head(vec![
        ("404 Not Found", "", UNKNOWN),
        ("200 OK", "", RESPONSE),
    ]);
    let result = adapter
        .opencode_free(FREE_SESSION.to_owned())
        .stream(
            &request(),
            &Credential::api_key("public"),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(result.text, "Reply.");
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].1["stream"], true);
}
