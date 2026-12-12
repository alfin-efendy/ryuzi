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

use common::shell::{
    keys, row, sleep, text, wait_exit, wait_for, wait_for_within, Capture, Probe, PRODUCT, VERSION,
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

/// The dummy key of the OpenAI live run, distinctive so that its absence means something.
const LIVE_KEY: &str = "ryuzi-p09-live-tty-dummy-key-4a7c93";

/// The prompt's row, then a reply row with text under it, then a completion row, with no failure
/// notice, and exit status 0.
fn assert_streamed_reply(capture: &Capture) {
    let screen = capture.screen("settled");
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let prompt = rows
        .iter()
        .position(|text| text.ends_with(PROMPT))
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
    assert_eq!(capture.exit_code(), 0);
}
