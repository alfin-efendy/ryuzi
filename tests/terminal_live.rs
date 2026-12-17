//! The live lane in the interactive shell (seam S6, ADR 0017): one prompt in the fullscreen
//! shell on a Windows pseudo console, driven through `tools/conpty-capture` and streamed from the
//! local Ollama server, through `/v1/messages` with the Anthropic Provider and through
//! `/v1/chat/completions` with the OpenAI Provider. The reply, its length and the timings are the
//! model's and are not compared with anything.
//!
//! It needs that server (qwen3:0.6b at 127.0.0.1:11434) and the inbox Windows console host, so
//! it runs only when asked for: `cargo test --test terminal_live -- --ignored`.

#![cfg(windows)]

mod common;

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use common::shell::{
    exit_by_ctrl_c_twice, keys, paste, row, sleep, text, wait_exit, wait_for, wait_for_within,
    Capture, Probe, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const LIVE_MODEL: &str = "qwen3:0.6b";
const PROMPT: &str = "Reply with one line.";

/// The prompt is sent, the reply streams into the transcript as '● ' and its text, the Turn
/// ends with its completion row and no failure notice, and Ctrl+C twice exits with status 0.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn a_prompt_streams_from_the_local_ollama_server_at_120x40() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 1000),
        text("type", PROMPT),
        keys("enter", &["Enter"]),
        wait_for_within("done", "✻ Worked for", 120_000),
        sleep("settled", 1000),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let extra = [
        ("ANTHROPIC_BASE_URL", "http://127.0.0.1:11434".to_owned()),
        ("ANTHROPIC_MODEL", LIVE_MODEL.to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_streamed_reply(&capture);
}

/// The same prompt with the OpenAI Provider's Model `openai::qwen3:0.6b`, its key saved once
/// through `/login openai` and its base URL at the server's `/v1`: the reply streams into the
/// transcript, the Turn ends with its completion row and no failure, and Ctrl+C twice exits 0.
/// The Anthropic Provider's stand-in receives nothing.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn an_openai_prompt_streams_from_the_local_ollama_server_at_120x40() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let extra = [("OPENAI_BASE_URL", "http://127.0.0.1:11434/v1".to_owned())];
    probe.save_key(&workspace, "openai", "OpenAI", LIVE_KEY, &extra);
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 1000),
        text("type", PROMPT),
        keys("enter", &["Enter"]),
        wait_for_within("done", "✻ Worked for", 120_000),
        sleep("settled", 1000),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let selector = format!("openai::{LIVE_MODEL}");
    let capture = probe.launch_with(&["--model", &selector], &workspace, SIZE, &steps, &extra);
    let header = row(capture.screen("idle"), 2);
    assert!(
        header.ends_with(&format!("{LIVE_MODEL} · API Usage Billing")),
        "{header:?}"
    );
    assert_streamed_reply(&capture);
    for screen in capture.screens() {
        let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
        assert!(
            rows.iter().all(|text| !text.contains(LIVE_KEY)),
            "{rows:#?}"
        );
    }
    probe.assert_no_provider_request();
}

const OLLAMA: &str = "127.0.0.1:11434";
const P11_PROMPTS: [&str; 3] = [
    "Reply in one short sentence about a pebble.",
    "Reply in one short sentence about a leaf.",
    "Reply in one short sentence about a cloud.",
];

/// This test runs one Session and observes each chat request at the loopback relay.
/// The relay forwards the live SSE responses from Ollama without replacing their content.
#[test]
#[ignore = "P11: needs conpty-capture and local Ollama at 127.0.0.1:11434 with qwen3:0.6b"]
fn p11_three_live_prompts_switch_providers_after_consent() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);

    let relay = TcpListener::bind("127.0.0.1:0").unwrap();
    relay.set_nonblocking(true).unwrap();
    let base = format!("http://{}", relay.local_addr().unwrap());
    let extra = [
        ("ANTHROPIC_BASE_URL", base.clone()),
        ("ANTHROPIC_MODEL", LIVE_MODEL.to_owned()),
        ("OPENAI_BASE_URL", format!("{base}/v1")),
    ];

    let selector = format!("/model openai::{LIVE_MODEL}");
    let consent = "OpenAI receives this conversation with your next prompt";
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", P11_PROMPTS[0]),
        keys("send-first", &["Enter"]),
        wait_for_within("first-completed", "✻ Worked for", 120_000),
        text("openai-login", "/login openai default"),
        keys("enter-login", &["Enter"]),
        wait_for("openai-key", "Paste your OpenAI (default) API key"),
        paste("key", LIVE_KEY),
        keys("save", &["Enter"]),
        wait_for(
            "consent",
            "Send conversation history to openai account default?",
        ),
        keys("activate", &["Up", "Enter"]),
        wait_for("connected", "Select model"),
        keys("close-picker", &["Esc"]),
        text("second", P11_PROMPTS[1]),
        keys("send-second", &["Enter"]),
        // Prior completion rows remain visible, so wait before inspecting later Turns.
        sleep("second-completed", 25_000),
        text("model-to-cancel", &selector),
        keys("enter-model-to-cancel", &["Enter"]),
        wait_for("consent-to-cancel", consent),
        keys("cancel", &["Esc"]),
        wait_for("kept-anthropic", "Kept model as"),
        text("model-to-confirm", &selector),
        keys("enter-model-to-confirm", &["Enter"]),
        wait_for("consent-to-confirm", consent),
        keys("confirm", &["Enter"]),
        wait_for("selected-openai", "Set model to"),
        text("third", P11_PROMPTS[2]),
        keys("send-third", &["Enter"]),
        sleep("third-completed", 25_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());

    let (capture, requests) = thread::scope(|scope| {
        let terminal = scope.spawn(|| probe.launch_with(&[], &workspace, SIZE, &steps, &extra));
        let mut requests = Vec::new();
        while !terminal.is_finished() {
            match relay.accept() {
                Ok((stream, _)) => {
                    if let Some(request) = forward_to_ollama(stream).expect("relay Ollama request")
                    {
                        requests.push(request);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("accept loopback connection: {error}"),
            }
        }
        (terminal.join().unwrap(), requests)
    });

    let paths: Vec<_> = requests
        .iter()
        .map(|request| request.path.as_str())
        .collect();
    assert_eq!(
        paths,
        ["/v1/messages", "/v1/messages", "/v1/chat/completions"]
    );
    for (index, request) in requests.iter().enumerate() {
        assert_eq!(request.status, 200, "{}", request.path);
        assert!(request.sse, "{} did not stream SSE", request.path);
        assert_history(&request.body, &P11_PROMPTS[..=index]);
    }
    for (prompt, label) in
        P11_PROMPTS
            .into_iter()
            .zip(["first-completed", "second-completed", "third-completed"])
    {
        assert_reply_for(&capture, label, prompt);
    }
    assert!(capture
        .screens()
        .all(|screen| { (0..SIZE.1).all(|index| !row(screen, index).contains(LIVE_KEY)) }));
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
    eprintln!("P11 observed three HTTP 200 SSE replies through {paths:?}; history matched");
}

struct RecordedChat {
    path: String,
    body: Value,
    status: u16,
    sse: bool,
}

fn forward_to_ollama(mut client: TcpStream) -> io::Result<Option<RecordedChat>> {
    client.set_nonblocking(false)?;
    let timeout = Some(Duration::from_secs(120));
    client.set_read_timeout(timeout)?;
    let mut inbound = BufReader::new(&mut client);
    let (request, headers) = read_head(&mut inbound)?;
    let mut parts = request.split_whitespace();
    let (method, path) = parts
        .next()
        .zip(parts.next())
        .ok_or_else(|| io::Error::other("missing request method or path"))?;
    let mut request_body = Vec::new();
    let mut upstream = TcpStream::connect(OLLAMA)?;
    upstream.set_read_timeout(timeout)?;
    upstream.write_all(request.as_bytes())?;
    for header in &headers {
        let Some((name, value)) = header.split_once(':') else {
            return Err(io::Error::other("invalid request header"));
        };
        if name.eq_ignore_ascii_case("content-length") {
            let size = value.trim().parse().map_err(io::Error::other)?;
            request_body.resize(size, 0);
            inbound.read_exact(&mut request_body)?;
        }
        if !name.eq_ignore_ascii_case("connection") {
            upstream.write_all(header.as_bytes())?;
        }
    }
    // Ollama closes the upstream socket after sending the complete response.
    upstream.write_all(b"Connection: close\r\n\r\n")?;
    upstream.write_all(&request_body)?;

    let mut upstream = BufReader::new(upstream);
    let (status_line, response_headers) = read_head(&mut upstream)?;
    client.write_all(status_line.as_bytes())?;
    for header in &response_headers {
        client.write_all(header.as_bytes())?;
    }
    client.write_all(b"\r\n")?;
    io::copy(&mut upstream, &mut client)?;

    if method != "POST" {
        return Ok(None);
    }
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| io::Error::other("missing Ollama response status"))?;
    let sse = response_headers.iter().any(|header| {
        header.split_once(':').is_some_and(|(name, value)| {
            name.eq_ignore_ascii_case("content-type")
                && value.trim().starts_with("text/event-stream")
        })
    });
    let body = serde_json::from_slice(&request_body)?;
    Ok(Some(RecordedChat {
        path: path.into(),
        body,
        status,
        sse,
    }))
}

fn read_head(reader: &mut impl BufRead) -> io::Result<(String, Vec<String>)> {
    let mut first = String::new();
    if reader.read_line(&mut first)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "empty HTTP head",
        ));
    }
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete HTTP head",
            ));
        }
        if line == "\r\n" {
            return Ok((first, headers));
        }
        headers.push(line);
    }
}

fn assert_history(body: &Value, prompts: &[&str]) {
    assert_eq!(body["model"], LIVE_MODEL);
    assert_eq!(body["stream"], true);
    let messages: Vec<_> = body["messages"]
        .as_array()
        .expect("request messages")
        .iter()
        .filter(|message| message["role"] != "system")
        .collect();
    assert_eq!(messages.len(), 2 * prompts.len() - 1);
    for (index, prompt) in prompts.iter().enumerate() {
        let user = &messages[2 * index];
        assert_eq!(user["role"], "user");
        assert!(message_text(&user["content"]).ends_with(prompt));
        if index + 1 < prompts.len() {
            let assistant = &messages[2 * index + 1];
            assert_eq!(assistant["role"], "assistant");
            assert!(!message_text(&assistant["content"]).trim().is_empty());
        }
    }
    let payload = body.to_string();
    assert!(!payload.contains(LIVE_KEY));
    assert!(!payload.contains("/login openai"));
    assert!(!payload.contains("/model openai::"));
}

fn message_text(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    content
        .as_array()
        .expect("text or content blocks")
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect()
}

/// The dummy key of the OpenAI live run, distinctive so that its absence means something.
const LIVE_KEY: &str = "ryuzi-p09-live-tty-dummy-key-4a7c93";

/// The prompt's row, then a reply row with text under it, then a completion row, with no failure
/// notice, and exit status 0.
fn assert_streamed_reply(capture: &Capture) {
    assert_reply_for(capture, "settled", PROMPT);
    assert_eq!(capture.exit_code(), 0);
}

fn assert_reply_for(capture: &Capture, label: &str, prompt: &str) {
    let screen = capture.screen(label);
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let prompt = rows
        .iter()
        .position(|text| text.ends_with(prompt))
        .unwrap_or_else(|| panic!("no prompt row: {rows:#?}"));
    let reply = rows[prompt..]
        .iter()
        .position(|text| {
            text.strip_prefix("● ")
                .is_some_and(|text| !text.trim().is_empty())
        })
        .map(|offset| prompt + offset)
        .unwrap_or_else(|| panic!("no reply row with text: {rows:#?}"));
    assert!(
        rows[reply + 1..]
            .iter()
            .any(|text| text.starts_with("✻ Worked for ")),
        "no completion row under the reply: {rows:#?}"
    );
    assert!(
        rows.iter().all(|text| !text.contains("API Error")),
        "{rows:#?}"
    );
}
