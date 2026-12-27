//! Go inference captured after discovery on the same loopback server.
#[cfg(windows)]
mod account;
mod gemini;

use super::*;
use crate::adapters::output::{
    catalog::tests::{serve, WireRequest},
    credentials::Memory,
    recording::Recording,
};
use crate::application::chat::{AgentTurn, Chat};
use crate::application::tools::TOOLS;
use crate::domain::{
    action::ToolResult,
    context::Context,
    session::{Choice, Denied},
};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread::JoinHandle;

const KEY: &str = "test-go-key-0001";
const CHAT: &str = r#"data: {"choices":[{"delta":{"thought":"plan"}}]}

data: {"choices":[{"delta":{"content":"Go"}}]}

data: {"choices":[{"delta":{"content":"!"},"finish_reason":"stop"}]}

data: {"choices":[],"usage":{"prompt_tokens":17,"completion_tokens":3}}

data: [DONE]

"#;
const RESPONSES: &str = r#"data: {"type":"response.output_text.delta","output_index":1,"content_index":0,"delta":"Go"}

data: {"type":"response.output_text.delta","output_index":1,"content_index":0,"delta":"!"}

data: {"type":"response.completed","response":{"output":[{"type":"reasoning","encrypted_content":"opaque"}],"usage":{"input_tokens":17,"output_tokens":3}}}

"#;
const MESSAGES: &str = r#"data: {"type":"message_start","message":{"usage":{"input_tokens":17}}}

data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}

data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Go"}}

data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"!"}}

data: {"type":"content_block_stop","index":0}

data: {"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"call-2","name":"Read","input":{}}}

data: {"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"file_path\":\"demo\"}"}}

data: {"type":"content_block_stop","index":1}

data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":3}}

data: {"type":"message_stop"}

"#;

type Fixture = (&'static str, &'static str, String);
fn sse(body: &str) -> Fixture {
    ("200 OK", "text/event-stream", body.into())
}

fn provider(data: Value, replies: Vec<Fixture>) -> (OpenCodeGo, JoinHandle<Vec<WireRequest>>) {
    let models = json!({"object":"list","data":data});
    let mut responses = vec![("200 OK", "application/json", models.to_string())];
    responses.extend(replies);
    let (server, worker) = serve(responses);
    let effort = catalog::Effort::default();
    effort.go_loopback(
        server
            .host_header()
            .split_once(':')
            .unwrap()
            .1
            .parse()
            .unwrap(),
    );
    (OpenCodeGo::for_print(effort, &key()).unwrap(), worker)
}

fn request(id: &str) -> Request {
    Request {
        model: id.into(),
        messages: vec![
            Message::User("Check".into()),
            Message::AssistantBlocks(vec![
                Content::Thinking {
                    thinking: "prior".into(),
                    signature: "previous".into(),
                    origin: None,
                    took: None,
                },
                Content::ToolUse(ToolUse {
                    id: "call-1".into(),
                    name: "Read".into(),
                    input: Default::default(),
                }),
            ]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "call-1", "done", None,
            ))]),
        ],
        tools: vec![TOOLS.into_iter().find(|t| t.name == "Read").unwrap()],
        context: Context {
            system: vec![SystemBlock {
                text: "Ryuzi instructions".into(),
                cached: false,
            }],
            ..Default::default()
        }
        .into(),
    }
}

fn stream(go: &OpenCodeGo, id: &str) -> (Reply, Vec<Delta>) {
    let mut deltas = vec![];
    let mut blocks = vec![];
    let reply = go
        .stream(
            &request(id),
            &Credential::api_key(KEY),
            &mut |d| deltas.push(d),
            &mut |e| {
                if let Event::Block(part) = e {
                    blocks.push(part.block)
                }
            },
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(reply.model, id);
    assert_eq!(reply.requests, 1);
    assert_eq!(
        (reply.usage.input_tokens, reply.usage.output_tokens),
        (17, 3)
    );
    assert_eq!(reply.text, "Go!");
    assert!(blocks.contains(&Block::Text("Go!".into())));
    assert!(deltas
        .windows(2)
        .any(|d| d == [Delta::Text("Go".into()), Delta::Text("!".into())]));
    (reply, deltas)
}

fn access_headers(wire: &WireRequest) -> Vec<&str> {
    wire.head
        .lines()
        .filter(|line| {
            let name = line.split_once(':').unwrap().0.to_ascii_lowercase();
            matches!(
                name.as_str(),
                "authorization" | "x-api-key" | "x-goog-api-key" | "x-org-id" | "x-opencode-org-id"
            )
        })
        .collect()
}

fn check_post(wire: &WireRequest, path: &str, id: &str, auth: &str) {
    assert_eq!(wire.line, format!("POST /inference/go/{path} HTTP/1.1\r\n"));
    assert_eq!(access_headers(wire), [format!("{auth}{KEY}")]);
    assert!(wire.head.contains("Content-Encoding: gzip\r\n"));
    assert!(wire.head.contains("Content-Type: application/json\r\n"));
    assert_eq!(wire.body["model"], id);
    assert_eq!(wire.body["stream"], true);
    let body = wire.body.to_string();
    for forbidden in [
        KEY,
        "ReadFile",
        "EditFile",
        "<env>",
        "placeholder",
        "ChatGPT agent",
    ] {
        assert!(!body.contains(forbidden), "{forbidden}");
    }
    assert!(body.contains("Ryuzi instructions"));
    assert!(body.contains("done"));
}

#[test]
fn chat_stream_uses_the_selected_compatibility_and_final_usage() {
    let id = "M/x::1";
    let (go, worker) = provider(
        json!([{"id":id,"limit":{"output":3072},"capabilities":{"reasoning":{"effort":["high"]}},
        "api":{"chat-completions":{"compatibility":{"max_tokens_field":"max_tokens","reasoning_field":"thought"}}}}]),
        vec![sse(CHAT)],
    );
    go.effort.select(OpenCodeGo::ID, id, "high").unwrap();
    let (_, deltas) = stream(&go, id);
    assert!(deltas.contains(&Delta::Thinking("plan".into())));
    let wire = &worker.join().unwrap()[1];
    check_post(
        wire,
        "openai/v1/chat/completions",
        id,
        "Authorization: Bearer ",
    );
    let body = &wire.body;
    assert_eq!(body["max_tokens"], 3072);
    assert_eq!(body["reasoning_effort"], "high");
    assert!(body.get("max_completion_tokens").is_none());
    assert_eq!(body["stream_options"], json!({"include_usage":true}));
    assert_eq!(body["messages"][2]["thought"], "prior");
    assert_eq!(
        body["messages"][2]["tool_calls"][0]["function"]["name"],
        "Read"
    );
    assert_eq!(body["messages"][3]["tool_call_id"], "call-1");
    assert_eq!(body["tools"].as_array().unwrap().len(), 1);
    assert_eq!(body["tools"][0]["function"]["name"], "Read");
}

/// Iceman Contributor Free declares the structured list, which text must never replace.
#[test]
fn chat_reads_structured_reasoning_and_never_replays_it_as_text() {
    let id = "iceman-contributor-free";
    let events = [
        json!({"choices":[{"delta":{"reasoning_details":[
            {"type":"reasoning.text","text":"pl","index":0},
            {"type":"reasoning.summary","summary":"an","index":1},
            {"type":"reasoning.encrypted","data":"opaque","index":2}]}}]}),
        json!({"choices":[{"delta":{"content":"Go!"},"finish_reason":"stop"}]}),
    ]
    .map(|event| {
        format!(
            "data: {event}

"
        )
    })
    .concat();
    let (go, worker) = provider(
        json!([{"id":id,"cost":{"text":{"input":{"price":0},"output":{"price":0}}},
        "api":{"chat-completions":{"compatibility":{"reasoning_field":"reasoning_details"}}}}]),
        vec![sse(&format!(
            "{events}data: [DONE]

"
        ))],
    );
    let mut request = request(id);
    request.messages.push(Message::Assistant("Earlier".into()));
    request.messages.push(Message::User("Next".into()));
    let mut thinking = String::new();
    go.stream(
        &request,
        &Credential::api_key(KEY),
        &mut |delta| {
            if let Delta::Thinking(text) = delta {
                thinking.push_str(&text)
            }
        },
        &mut |_| {},
        &Interrupt::default(),
    )
    .unwrap();
    let body = &worker.join().unwrap()[1].body;
    let replayed: Vec<_> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|message| message["role"] == "assistant")
        .collect();
    assert_eq!(replayed.len(), 2);
    for message in replayed {
        for field in ["reasoning_details", "reasoning_content"] {
            assert!(message.get(field).is_none(), "{message}");
        }
    }
    assert_eq!(thinking, "plan");
}

#[test]
fn chat_defaults_to_completion_tokens_and_honours_disabled_capabilities() {
    let (go, worker) = provider(
        json!([{"id":"m","limit":{"output":500},"capabilities":{"tools":{"supported":false}},
        "api":{"chat-completions":{"capabilities":{"stream_usage":false}}}}]),
        vec![sse(CHAT)],
    );
    stream(&go, "m");
    let wire = &worker.join().unwrap()[1];
    assert_eq!(wire.body["max_completion_tokens"], 500);
    for field in ["max_tokens", "tools", "stream_options", "reasoning_effort"] {
        assert!(wire.body.get(field).is_none(), "{field}");
    }
}

#[test]
fn chat_refuses_a_reasoning_field_that_names_a_message_member_before_sending() {
    for field in ["role", "content", "refusal", "tool_calls"] {
        let (go, worker) = provider(
            json!([{"id":"m","api":{"chat-completions":{"compatibility":{"reasoning_field":field}}}}]),
            vec![],
        );
        worker.join().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        go.effort.go_loopback(listener.local_addr().unwrap().port());
        let result = go.stream(
            &request("m"),
            &key(),
            &mut |_| panic!("unexpected delta for {field}"),
            &mut |_| {},
            &Interrupt::default(),
        );
        assert_eq!(
            result.unwrap_err(),
            TurnError::Invalid("Invalid OpenCode Go reasoning field.".into()),
            "{field}"
        );
        no_connection(&listener);
    }
}

#[test]
fn responses_stream_keeps_encrypted_reasoning_and_function_outputs_stateless() {
    let id = "Qwen/with::responses";
    let (go, worker) = provider(
        json!([{"id":id,"recommended_api":"responses","limit":{"output":101},"capabilities":{"reasoning":{"effort":["low"]}}}]),
        vec![sse(RESPONSES)],
    );
    go.effort.select(OpenCodeGo::ID, id, "low").unwrap();
    let (reply, _) = stream(&go, id);
    assert!(matches!(&reply.content[0], Content::Thinking {signature,..} if signature=="opaque"));
    let wire = &worker.join().unwrap()[1];
    check_post(wire, "openai/v1/responses", id, "Authorization: Bearer ");
    let body = &wire.body;
    assert_eq!(body["store"], false);
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(body["max_output_tokens"], 101);
    assert_eq!(body["reasoning"]["effort"], "low");
    assert!(body.get("messages").is_none());
    assert_eq!(body["tools"][0]["name"], "Read");
    let input = body["input"].as_array().unwrap();
    assert_eq!(input[0]["role"], "developer");
    assert!(input
        .iter()
        .any(|item| item["encrypted_content"] == "previous"));
    assert!(input
        .iter()
        .any(|item| item["type"] == "function_call_output" && item["call_id"] == "call-1"));
}

/// A short helper request's own bounds take the place of the Model's limit and level.
#[test]
fn a_bounded_request_keeps_to_its_bounds() {
    use crate::application::retry::{Bounds, RequestTurn};
    let id = "m";
    let (go, worker) = provider(
        json!([{"id":id,"recommended_api":"responses","limit":{"output":500},
            "capabilities":{"reasoning":{"effort":["low","high"]}}}]),
        vec![sse(RESPONSES)],
    );
    go.effort.select(OpenCodeGo::ID, id, "high").unwrap();
    let bounds = Bounds {
        effort: "low",
        max_output: 2108,
        attempts: 2,
    };
    let turn = RequestTurn::child("s", "agent-summary").bounded(bounds);
    let interrupt = Interrupt::default().for_turn(Some(Arc::new(turn)));
    go.stream(&request(id), &key(), &mut |_| {}, &mut |_| {}, &interrupt)
        .unwrap();
    let body = &worker.join().unwrap()[1].body;
    assert_eq!(body["max_output_tokens"], 2108);
    assert_eq!(body["reasoning"]["effort"], "low");
}

/// A sub-agent's own level goes out in the place of the Model's level in force on each route
/// whose reply `stream` reads here (F12 R12, R66): a level the Model lacks leaves the one in
/// force, and one that asks for none sends none.
#[test]
fn a_sub_agents_request_carries_the_level_it_asks_for() {
    use crate::application::{chat::NO_EFFORT, retry::RequestTurn};
    let routes = [
        ("chat-completions", CHAT, "/reasoning_effort"),
        ("responses", RESPONSES, "/reasoning/effort"),
        ("messages", MESSAGES, "/output_config/effort"),
    ];
    let asked = [
        (None, Some("high")),
        (Some("low"), Some("low")),
        (Some("max"), Some("high")),
        (Some(NO_EFFORT), None),
    ];
    let rows: Vec<Value> = (routes.iter())
        .map(|(id, ..)| {
            json!({"id":id,"api":{(*id):{}},
                "capabilities":{"reasoning":{"effort":["low","high"]}}})
        })
        .collect();
    let replies = (routes.iter())
        .flat_map(|(_, reply, _)| asked.map(|_| sse(reply)))
        .collect();
    let (go, worker) = provider(json!(rows), replies);
    for (id, ..) in routes {
        go.effort.select(OpenCodeGo::ID, id, "high").unwrap();
        for (level, expected) in asked {
            let told = go.effort_sent(id, &key(), level);
            assert_eq!(told.as_deref(), expected, "{id}, {level:?}");
            let turn = RequestTurn::child("s", "agent:a1").asking(level.map(str::to_owned));
            let interrupt = Interrupt::default().for_turn(Some(Arc::new(turn)));
            go.stream(&request(id), &key(), &mut |_| {}, &mut |_| {}, &interrupt)
                .unwrap();
        }
    }
    let sent = worker.join().unwrap();
    let mut sent = sent.iter().skip(1);
    for (id, _, member) in routes {
        for (level, expected) in asked {
            let body = &sent.next().expect("a request").body;
            let carried = body.pointer(member).and_then(Value::as_str);
            assert_eq!(carried, expected, "{id}, {level:?}");
        }
    }
}

#[test]
fn messages_stream_defaults_and_override_preserve_tool_turns() {
    let (go, worker) = provider(
        json!([{"id":"Claude-mini"},{"id":"qwen-1","limit":{"output":456}},
        {"id":"other","api":{"messages":{}}}]),
        vec![sse(MESSAGES); 3],
    );
    let cases = [("Claude-mini", 32000), ("qwen-1", 456), ("other", 32000)];
    for (id, _) in cases {
        let (reply, deltas) = stream(&go, id);
        assert_eq!(reply.stop_reason.as_deref(), Some("tool_use"));
        assert!(deltas.iter().any(|d| matches!(d,Delta::ToolUse(call) if call.name=="Read" && call.file_path()==Some("demo"))));
    }
    let requests = worker.join().unwrap();
    for ((id, max), wire) in cases.into_iter().zip(&requests[1..]) {
        check_post(wire, "anthropic/v1/messages", id, "x-api-key: ");
        assert!(wire.head.contains(
            "anthropic-version: 2023-06-01\r\nanthropic-beta: interleaved-thinking-2025-05-14\r\n"
        ));
        assert_eq!(wire.body["max_tokens"], max);
        assert_eq!(wire.body["tools"][0]["name"], "Read");
        assert_eq!(wire.body["messages"][1]["content"][1]["name"], "Read");
        assert_eq!(
            wire.body["messages"][2]["content"][0]["tool_use_id"],
            "call-1"
        );
    }
}

fn key() -> Credential {
    Credential::api_key(KEY)
}

fn go_chat(go: OpenCodeGo) -> Chat {
    let mut chat = Chat::new(
        vec![Arc::new(go)],
        Box::new(Memory::default().with(OpenCodeGo::ID, key())),
    );
    chat.login(OpenCodeGo::ID).unwrap();
    chat
}

#[test]
fn encrypted_reasoning_returns_only_to_the_producing_go_model() {
    let (go, worker) = provider(
        json!([{"id":"one","recommended_api":"responses"},
               {"id":"two","recommended_api":"responses"},{"id":"claude-mini"}]),
        vec![
            sse(RESPONSES),
            sse(RESPONSES),
            sse(RESPONSES),
            sse(MESSAGES),
        ],
    );
    let mut chat = go_chat(go);
    for model in ["one", "one", "two", "claude-mini"] {
        chat.choose_headless(&format!("opencode-go::{model}"))
            .unwrap();
        let reply = chat
            .submit("next")
            .unwrap()
            .run(&mut |_| {}, &Interrupt::default())
            .unwrap();
        chat.finish_with(vec![Message::AssistantBlocks(reply.content)]);
    }
    let requests = worker.join().unwrap();
    assert!(requests[2].body["input"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["encrypted_content"] == "opaque"));
    let input = &requests[3].body["input"];
    let messages = &requests[4].body["messages"];
    assert!(input.to_string().contains("Go!"));
    assert!(messages.to_string().contains("Go!"));
    assert!(
        !input.to_string().contains("opaque") && !messages.to_string().contains("thinking"),
        "Responses {input}, Messages {messages}"
    );
}

#[test]
fn context_counts_go_reasoning_only_for_its_model() {
    let (go, worker) = provider(
        json!([{"id":"kimi","api":{"chat-completions":{"compatibility":{"reasoning_field":"thought"}}}},
               {"id":"claude-mini"}]),
        vec![sse(CHAT)],
    );
    let mut chat = go_chat(go);
    let stop = Interrupt::default();
    chat.choose_headless("opencode-go::kimi").unwrap();
    let reply = chat
        .submit("first")
        .unwrap()
        .run(&mut |_| {}, &stop)
        .unwrap();
    worker.join().unwrap();
    chat.finish_with(vec![Message::AssistantBlocks(reply.content)]);
    let count = |chat: &Chat| {
        chat.inspection()
            .unwrap()
            .count(vec![], &stop)
            .unwrap()
            .messages
    };
    let own = count(&chat);
    chat.choose_headless("opencode-go::claude-mini").unwrap();
    assert_eq!(count(&chat), own - 1); // "plan" adds one estimated token.
}

#[test]
fn legacy_go_reasoning_stays_out_of_resumed_requests() {
    use crate::domain::journal::{reopen, Record};
    let (go, worker) = provider(json!([{"id":"claude-mini"}]), vec![sse(MESSAGES)]);
    let mut chat = go_chat(go);
    chat.choose_headless("opencode-go::claude-mini").unwrap();
    chat.reopen_headless(&reopen(vec![
        Record::Prompt {
            message: Message::User("first".into()),
            model: "opencode-go::claude-mini".into(),
        },
        Record::Message(Message::AssistantBlocks(vec![
            Content::Thinking {
                thinking: "legacy".into(),
                signature: String::new(),
                origin: Some([OpenCodeGo::ID.into(), String::new()]),
                took: None,
            },
            Content::Text("visible".into()),
        ])),
    ]))
    .unwrap();
    chat.submit("next")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    let messages = &worker.join().unwrap()[1].body["messages"];
    assert!(messages.to_string().contains("visible"));
    assert!(!messages.to_string().contains("thinking"), "{messages}");
}

#[test]
fn parent_and_child_share_affinity_but_only_the_child_names_a_parent() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![sse(CHAT); 2]);
    parent_and_child(go, key());
    check_affinity(&worker.join().unwrap()[1..], KEY, "");
}

fn parent_and_child(go: OpenCodeGo, credential: Credential) {
    let mut chat = Chat::new(
        vec![Arc::new(go)],
        Box::new(Memory::default().with(OpenCodeGo::ID, credential)),
    );
    chat.set_session_id("s-01");
    chat.login(OpenCodeGo::ID).unwrap();
    chat.choose_headless("opencode-go::m").unwrap();
    let outgoing = chat.submit("parent").unwrap();
    let stop = Interrupt::default();
    outgoing.run(&mut |_| {}, &stop).unwrap();
    outgoing
        .isolated(
            request("m"),
            Some(&AgentTurn::new("c-02".into())),
            &mut |_| {},
            &stop,
        )
        .unwrap();
}

fn check_affinity(requests: &[WireRequest], token: &str, org_headers: &str) {
    assert_eq!(requests.len(), 2);
    let project = crate::adapters::output::profile::project_key(&std::env::current_dir().unwrap());
    let project = crate::adapters::output::digest::sha256_hex(project.as_bytes());
    let agent = crate::identity::USER_AGENT;
    let host = requests[0]
        .head
        .lines()
        .find(|l| l.starts_with("Host: "))
        .unwrap();
    for (wire, session, parent) in [
        (&requests[0], "s-01", ""),
        (
            &requests[1],
            "s-01:agent:c-02",
            "x-opencode-parent-session-id: s-01\r\nx-parent-session-id: s-01\r\n",
        ),
    ] {
        let (headers, length) = wire.head.split_once("Content-Length: ").unwrap();
        assert!(length.trim().parse::<usize>().unwrap() > 0);
        assert_eq!(headers,format!(
            "Accept: text/event-stream\r\nContent-Type: application/json\r\nContent-Encoding: gzip\r\n\
             Authorization: Bearer {token}\r\n{org_headers}User-Agent: {agent}\r\nx-opencode-client: ryuzi\r\n\
             x-opencode-project: {project}\r\nx-opencode-session-id: {session}\r\n{parent}\
             x-session-affinity: s-01\r\nX-Session-Id: s-01\r\nx-opencode-session: s-01\r\n{host}\r\n"
        ));
    }
}

fn no_connection(listener: &TcpListener) {
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn redirect_does_not_receive_a_key_or_a_prompt() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect = format!(
        "307 Temporary Redirect\r\nLocation: http://{}/other",
        target.local_addr().unwrap()
    );
    let (go, worker) = provider(
        json!([{"id":"claude"}]),
        vec![(redirect.leak(), "application/json", "{}".into())],
    );
    let result = go.stream(
        &request("claude"),
        &key(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(matches!(result,Err(TurnError::Failed(ref reason)) if reason.contains("307")));
    assert_eq!(worker.join().unwrap().len(), 2);
    no_connection(&target);
}

#[test]
fn missing_or_invalid_key_never_starts_inference() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![]);
    worker.join().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    go.effort.go_loopback(listener.local_addr().unwrap().port());
    for bad in ["", "  ", "bad\r\nx-second: another"] {
        let result = go.stream(
            &request("m"),
            &Credential::api_key(bad),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        );
        assert!(
            matches!(result,Err(TurnError::Invalid(ref reason)) if reason.contains("/connect"))
        );
    }
    no_connection(&listener);
}

#[test]
fn interrupted_turn_sends_nothing() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![]);
    worker.join().unwrap();
    let stop = Interrupt::default();
    stop.set();
    assert_eq!(
        go.stream(&request("m"), &key(), &mut |_| {}, &mut |_| {}, &stop)
            .unwrap_err(),
        TurnError::Interrupted
    );
}

/// A signed-in OpenCode account that the profile has never saved.
fn signed_in() -> Credential {
    let mut account = Credential::oauth(
        json!({
            "plan_provider":OpenCodeGo::ID,"client_id":"opencode-cli","access_token":"test-go-access",
            "refresh_token":"test-go-refresh","expires_at":u64::MAX,
            "server":"https://opencode.ai/console","org_id":"test-org"
        }),
        Some("test-go-account".into()),
    )
    .unwrap();
    account.revision = Some("test-revision".into());
    account
}

#[test]
fn a_personal_key_never_streams_on_a_signed_in_accounts_listing() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![sse(CHAT)]);
    let rows = vec![go.effort.go_model("m").unwrap()];
    go.effort.refresh_go_for(&signed_in(), rows.clone());
    let result = go.stream(
        &request("m"),
        &key(),
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    );
    assert_eq!(
        result.map(|reply| reply.text),
        Err(TurnError::Invalid(
            "OpenCode Go model unavailable. Reload /model.".into()
        ))
    );
    go.effort.refresh_go_for(&key(), rows);
    stream(&go, "m");
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 2);
    check_post(
        &requests[1],
        "openai/v1/chat/completions",
        "m",
        "Authorization: Bearer ",
    );
}

#[test]
fn an_unsaved_account_cannot_stream_and_loses_its_listing() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![]);
    worker.join().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    go.effort.go_loopback(listener.local_addr().unwrap().port());
    let account = signed_in();
    go.effort
        .refresh_go_for(&account, vec![go.effort.go_model("m").unwrap()]);
    let result = go.stream(
        &request("m"),
        &account,
        &mut |_| {},
        &mut |_| {},
        &Interrupt::default(),
    );
    assert_eq!(
        result.map(|reply| reply.text).map_err(TurnError::told),
        Err(TurnError::Invalid(
            "Could not renew OpenCode Go access. Try again.".into()
        ))
    );
    assert!(go.connect(&account).unwrap().models.unwrap().is_empty());
    no_connection(&listener);
}

#[test]
fn cancelling_at_first_text_stops_before_the_next_delta() {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![sse(CHAT)]);
    let stop = Interrupt::default();
    let mut text = String::new();
    let result = go.stream(
        &request("m"),
        &key(),
        &mut |delta| {
            if let Delta::Text(piece) = delta {
                text += &piece;
                stop.set();
            }
        },
        &mut |_| {},
        &stop,
    );
    assert_eq!(result.unwrap_err(), TurnError::Interrupted);
    assert_eq!(text, "Go");
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn untrusted_error_fields_are_not_copied_into_a_refusal() {
    let body = json!({"error":{"type":KEY,"message":KEY,"limitName":KEY}});
    let (go, worker) = provider(
        json!([{"id":"m"}]),
        vec![(
            "429 Limited",
            "application/json\r\nretry-after-ms: test-go-key-0001\r\nx-should-retry: false",
            body.to_string(),
        )],
    );
    let error = go
        .stream(
            &request("m"),
            &key(),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap_err();
    assert!(!format!("{error:?}").contains(KEY));
    let TurnError::Answered(answer) = error else {
        panic!("{error:?}")
    };
    assert_eq!(answer.status, 429);
    assert_eq!(answer.kind, None);
    assert_eq!(answer.limit, None);
    assert_eq!(answer.retry_after, None);
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn free_history_reaches_go_only_with_a_new_prompt_after_consent() {
    let (go, worker) = provider(json!([{"id":"same"}]), vec![sse(CHAT)]);
    let free = Arc::new(Recording::new(
        OpenCode::ID,
        "Free",
        &["same"],
        Some("same"),
    ));
    let store = Memory::default()
        .with(OpenCode::ID, Credential::api_key("test-free"))
        .with(OpenCodeGo::ID, key());
    let mut chat = Chat::new(vec![free.clone(), Arc::new(go)], Box::new(store));
    chat.login(OpenCode::ID).unwrap();
    let reply = chat
        .submit("first")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    chat.finish(&reply.text);
    chat.login(OpenCodeGo::ID).unwrap();
    let target = "opencode-go::same";
    assert!(chat.choose_headless(target).is_err());
    assert!(matches!(chat.choose(target), Ok(Choice::Confirm(_))));
    assert_eq!(chat.cancel().unwrap().provider, OpenCodeGo::ID);
    assert_eq!(chat.active().unwrap().provider, OpenCode::ID);
    assert!(matches!(chat.choose(target), Ok(Choice::Confirm(_))));
    assert_eq!(chat.confirm().unwrap().provider, OpenCodeGo::ID);
    assert_eq!(chat.compaction("").unwrap_err(), Denied::AwaitingPrompt);
    assert!(!worker.is_finished());
    assert_eq!(free.requests().len(), 1);
    let reply = chat
        .submit("second")
        .unwrap()
        .run(&mut |_| {}, &Interrupt::default())
        .unwrap();
    assert_eq!(reply.text, "Go!");
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].line.starts_with("GET "));
    assert_eq!(
        requests[1].body["messages"],
        json!([
        {"role":"user","content":"first"},{"role":"assistant","content":"Free reply 1."},
        {"role":"user","content":"second"}])
    );
    assert_eq!(free.requests().len(), 1);
}

fn run_combo(mut chat: Chat) -> (Reply, Vec<String>) {
    let mut notices = Vec::new();
    let reply = chat
        .submit("prompt")
        .unwrap()
        .run(
            &mut |part| match part {
                Delta::AccountRefused(line) => notices.push(line),
                Delta::Retry(_) | Delta::Resent => panic!("retried the first Go account"),
                _ => {}
            },
            &Interrupt::default(),
        )
        .unwrap();
    (reply, notices)
}

#[test]
fn explicit_go_usage_limit_moves_a_combo_to_free_with_notice() {
    use crate::application::combo::parse_combos;
    let refusal = json!({"error":{"type":"GoUsageLimitError","limitName":"rolling"}});
    let (go, worker) = provider(
        json!([{"id":"paid"}]),
        vec![("429 Limited", "application/json", refusal.to_string())],
    );
    let free = Recording::new(OpenCode::ID, "Free", &["free"], Some("free")).shared();
    let mut chat = Chat::new(
        vec![Arc::new(go), free.clone()],
        Box::new(Memory::default()),
    );
    let settings = json!({"combos":{"pair":{"strategy":"priority","targets":[
        {"provider":OpenCodeGo::ID,"model":"paid","account":"work"},
        {"provider":OpenCode::ID,"model":"free"}
    ]}}});
    let combo = parse_combos(&settings).unwrap().remove("pair").unwrap();
    chat.select_combo(combo, vec![key(), Credential::api_key("test-free")])
        .unwrap();
    let (reply, notices) = run_combo(chat);
    assert_eq!(reply.text, "Free reply 1.");
    assert_eq!(free.requests().len(), 1);
    assert_eq!(notices, ["Continuing on Free account public: HTTP 429"]);
    assert_eq!(worker.join().unwrap().len(), 2);
}

fn check_go_combo_move(kind: &str) {
    use crate::application::combo::parse_combos;
    let refusal = json!({"error":{"type":kind,"limitName":"rolling"}});
    let (go, worker) = provider(
        json!([{"id":"paid"}]),
        vec![
            ("429 Limited", "application/json", refusal.to_string()),
            sse(CHAT),
        ],
    );
    let mut chat = Chat::new(vec![Arc::new(go)], Box::new(Memory::default()));
    let settings = json!({"combos":{"pair":{"strategy":"priority","targets":[
        {"provider":OpenCodeGo::ID,"model":"paid","account":"work"},
        {"provider":OpenCodeGo::ID,"model":"paid","account":"home"}
    ]}}});
    let combo = parse_combos(&settings).unwrap().remove("pair").unwrap();
    let mut home = Credential::api_key("test-go-key-0002");
    home.account_id = Some("home".into());
    chat.select_combo(combo, vec![key(), home]).unwrap();
    let (reply, notices) = run_combo(chat);
    assert_eq!(reply.text, "Go!");
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests[1]
        .head
        .contains(&format!("Authorization: Bearer {KEY}\r\n")));
    assert!(requests[2]
        .head
        .contains("Authorization: Bearer test-go-key-0002\r\n"));
    assert_eq!(
        notices,
        ["Continuing on OpenCode Go account home: HTTP 429"]
    );
}

#[test]
fn rate_limit_moves_a_combo_to_the_next_go_account_with_notice() {
    check_go_combo_move("RateLimitError");
}

#[test]
fn usage_limit_moves_a_combo_to_the_next_go_account_with_notice() {
    check_go_combo_move("GoUsageLimitError");
}

fn check_go_retry(first: Fixture) -> crate::application::retry::Retrying {
    let (go, worker) = provider(json!([{"id":"m"}]), vec![first, sse(CHAT)]);
    let mut deltas = Vec::new();
    let mut retries = Vec::new();
    let reply = go
        .stream(
            &request("m"),
            &key(),
            &mut |delta| deltas.push(delta),
            &mut |event| {
                if let Event::Retry(retry) = event {
                    retries.push(retry);
                }
            },
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(reply.text, "Go!");
    assert_eq!(retries.len(), 1);
    assert_eq!(retries[0].attempt, 1);
    assert_eq!(
        deltas[..2],
        [Delta::Retry(retries[0].clone()), Delta::Resent]
    );
    let requests = worker.join().unwrap();
    assert_eq!(requests.len(), 3);
    for wire in &requests[1..] {
        check_post(
            wire,
            "openai/v1/chat/completions",
            "m",
            "Authorization: Bearer ",
        );
    }
    assert_eq!(requests[1].body, requests[2].body);
    retries.pop().unwrap()
}

#[test]
fn go_retries_a_503_before_content() {
    let retry = check_go_retry((
        "503 Unavailable\r\nx-should-retry: test-go-key-0001",
        "application/json",
        "{}".into(),
    ));
    assert!(!format!("{retry:?}").contains(KEY));
}

#[test]
fn go_retries_a_key_401_without_a_retry_hint() {
    check_go_retry((
        "401 Unauthorized",
        "application/json",
        json!({"error":{"type":"AuthenticationError"}}).to_string(),
    ));
}

#[test]
fn go_never_retries_after_streaming_text() {
    let (go, worker) = provider(
        json!([{"id":"m"}]),
        vec![sse(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Go\"}}]}\n\n",
        )],
    );
    let mut text = String::new();
    let result = go.stream(
        &request("m"),
        &key(),
        &mut |delta| match delta {
            Delta::Text(piece) => text += &piece,
            Delta::Retry(_) | Delta::Resent => panic!("retried after content"),
            _ => {}
        },
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(matches!(result, Err(TurnError::Dropped { .. })));
    assert_eq!(text, "Go");
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn go_retries_a_connection_reset_before_the_response() {
    let retry = check_go_retry(("reset", "", String::new()));
    assert_eq!(
        retry.error,
        TurnError::Unreachable(crate::domain::turn::Connection::Dropped)
    );
}

#[test]
fn go_retries_a_rate_limit_after_the_requested_wait() {
    let retry = check_go_retry((
        "429 Limited\r\nRetry-After: 1",
        "application/json",
        json!({"error":{"type":"RateLimitError"}}).to_string(),
    ));
    assert!((1000..=1250).contains(&retry.delay.as_millis()));
}

#[test]
fn go_honours_a_positive_retry_hint_on_an_otherwise_final_status() {
    check_go_retry((
        "400 Bad Request\r\nx-should-retry: true",
        "application/json",
        "{}".into(),
    ));
}

#[test]
fn go_does_not_retry_a_503_with_a_negative_retry_hint() {
    let (go, worker) = provider(
        json!([{"id":"m"}]),
        vec![(
            "503 Unavailable\r\nx-should-retry: false",
            "application/json",
            "{}".into(),
        )],
    );
    let result = go.stream(
        &request("m"),
        &key(),
        &mut |_| panic!("unexpected delta"),
        &mut |_| {},
        &Interrupt::default(),
    );
    assert!(matches!(result, Err(TurnError::Answered(a)) if a.status == 503));
    assert_eq!(worker.join().unwrap().len(), 2);
}

#[test]
fn refusal_is_final_and_retains_only_safe_status_reason_and_wait() {
    for (status, kind, wait) in [
        ("403 Forbidden", "EntitlementError", None),
        (
            "429 Limited\r\nRetry-After: Wed, 21 Oct 2015 07:28:00 GMT",
            "GoUsageLimitError",
            Some("0"),
        ),
        (
            "429 Limited\r\nretry-after-ms: 1500\r\nRetry-After: 30",
            "GoUsageLimitError",
            Some("1.5"),
        ),
        (
            "429 Limited\r\nRetry-After: 31",
            "GoUsageLimitError",
            Some("31"),
        ),
        (
            "401 Unauthorized\r\nRetry-After: test-go-key-0001\r\nx-should-retry: false",
            "AuthenticationError",
            None,
        ),
    ] {
        let body = json!({"error":{"type":kind,"message":KEY,"limitName":"weekly"}});
        let (go, worker) = provider(
            json!([{"id":"Qwen","recommended_api":"responses"}]),
            vec![(
                status,
                if kind == "AuthenticationError" {
                    "application/json\r\nx-request-id: test-go-key-0001"
                } else {
                    "application/json\r\nx-request-id: test-go-key-0001\r\nx-should-retry: true"
                },
                body.to_string(),
            )],
        );
        let error = go
            .stream(
                &request("Qwen"),
                &key(),
                &mut |_| panic!("unexpected delta for {kind}"),
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap_err();
        assert!(!format!("{error:?}").contains(KEY));
        let TurnError::Answered(answer) = error else {
            panic!("{error:?}")
        };
        assert_eq!(answer.status.to_string(), &status[..3]);
        assert_eq!(answer.kind.as_deref(), Some(kind));
        assert_eq!(answer.retry_after.as_deref(), wait);
        assert_eq!(answer.should_retry.as_deref(), Some("false"));
        assert!(!answer.account_refused);
        assert!(answer.body.is_empty());
        if answer.status == 429 {
            assert_eq!(answer.limit.unwrap().claim, "weekly");
        }
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[1]
            .line
            .starts_with("POST /inference/go/openai/v1/responses "));
    }
}

/// OpenCode Console names the refusing Go limit and its reset in the envelope's top-level metadata
/// (OpenCode 2.5.1 `packages/schema/src/go-refusal.ts`, `packages/tui/src/util/usage-limits.ts`).
#[test]
fn usage_limit_keeps_the_window_and_reset_of_the_console_envelope() {
    use crate::domain::turn::Limit;
    // 2026-11-01T00:00:00Z.
    let reset = 1_793_491_200;
    for (name, resets_at, expected) in [
        ("5 hour", "2026-11-01T00:00:00.000Z", Some(reset)),
        ("weekly", "2026-11-01T00:00:00Z", Some(reset)),
        ("monthly", "soon", None),
    ] {
        let body = json!({"type":"error",
            "error":{"type":"GoUsageLimitError","message":"Go usage limit exceeded"},
            "metadata":{"workspace":"wrk_go_limit","limitName":name,"resetsAt":resets_at}});
        let (go, worker) = provider(
            json!([{"id":"m"}]),
            vec![("429 Limited", "application/json", body.to_string())],
        );
        let error = go
            .stream(
                &request("m"),
                &key(),
                &mut |_| panic!("unexpected delta for {name}"),
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap_err();
        let TurnError::Answered(answer) = error else {
            panic!("{error:?}")
        };
        assert_eq!(answer.kind.as_deref(), Some("GoUsageLimitError"));
        let reached = answer.reached.clone().unwrap();
        let window = crate::domain::account_limit::window(name);
        assert_eq!((reached.window, reached.reset), (window, expected));
        assert!(window.is_some());
        assert_eq!(
            answer.limit,
            Some(Limit {
                claim: name.into(),
                reset: expected,
            }),
            "{name}"
        );
        assert_eq!(worker.join().unwrap().len(), 2);
    }
}

#[test]
fn a_reply_without_visible_output_is_followed_up_once_on_each_route() {
    const EMPTY_CHAT: &str =
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
    const EMPTY_RESPONSES: &str =
        "data: {\"type\":\"response.completed\",\"response\":{\"output\":[]}}\n\n";
    const EMPTY_MESSAGES: &str = "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":2}}}\n\n\
        data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":0}}\n\n\
        data: {\"type\":\"message_stop\"}\n\n";
    for (entry, empty, full, path) in [
        (
            json!({"id":"m"}),
            EMPTY_CHAT,
            CHAT,
            "openai/v1/chat/completions",
        ),
        (
            json!({"id":"r","recommended_api":"responses"}),
            EMPTY_RESPONSES,
            RESPONSES,
            "openai/v1/responses",
        ),
        (
            json!({"id":"claude"}),
            EMPTY_MESSAGES,
            MESSAGES,
            "anthropic/v1/messages",
        ),
        (
            json!({"id":"g","recommended_api":"generate-content"}),
            "data: {\"candidates\":[{\"finishReason\":\"STOP\"}]}\n\n",
            gemini::GEMINI,
            "google/v1beta/models/g:streamGenerateContent?alt=sse",
        ),
    ] {
        let id = entry["id"].as_str().unwrap().to_owned();
        let (go, worker) = provider(json!([entry]), vec![sse(empty), sse(full)]);
        let mut follow_ups = Vec::new();
        let reply = go
            .stream(
                &Request {
                    messages: vec![Message::User("Hi".into())],
                    ..request(&id)
                },
                &key(),
                &mut |_| {},
                &mut |event| {
                    if let Event::FollowUp(text) = event {
                        follow_ups.push(text)
                    }
                },
                &Interrupt::default(),
            )
            .unwrap();
        assert_eq!((reply.text.as_str(), reply.requests), ("Go!", 2), "{path}");
        assert_eq!(follow_ups.len(), 1, "{path}");
        let sent = serde_json::to_string(&crate::domain::turn::reminder(follow_ups[0])).unwrap();
        let sent = &sent[1..sent.len() - 1];
        let requests = worker.join().unwrap();
        assert_eq!(requests.len(), 3, "{path}");
        for (wire, follows) in [(&requests[1], false), (&requests[2], true)] {
            assert_eq!(wire.line, format!("POST /inference/go/{path} HTTP/1.1\r\n"));
            assert_eq!(wire.body.to_string().contains(sent), follows, "{path}");
        }
    }
}

#[test]
fn responses_cut_at_the_output_cap_keeps_the_text_and_its_stop_reason() {
    let incomplete = r#"data: {"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"Go"}

data: {"type":"response.incomplete","response":{"incomplete_details":{"reason":"max_output_tokens"},"output":[],"usage":{"input_tokens":17,"output_tokens":3}}}

"#;
    let (go, worker) = provider(
        json!([{"id":"r","recommended_api":"responses"}]),
        vec![sse(incomplete)],
    );
    let reply = go
        .stream(
            &request("r"),
            &key(),
            &mut |_| {},
            &mut |_| {},
            &Interrupt::default(),
        )
        .unwrap();
    assert_eq!(reply.text, "Go");
    assert_eq!(reply.stop_reason.as_deref(), Some("max_tokens"));
    assert_eq!(reply.requests, 1);
    assert_eq!(worker.join().unwrap().len(), 2);
}
