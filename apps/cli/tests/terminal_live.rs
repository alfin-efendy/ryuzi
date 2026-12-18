//! S6 on the inbox Windows console host, through the keyless OpenCode Free Provider
//! (ADR 0081). Run with `cargo test --test terminal_live -- --ignored`.

#![cfg(windows)]

mod common;

use serde_json::Value;

use common::live::FreeModels;
use common::shell::{
    exit_by_ctrl_c_twice, keys, quick, row, text, tree, wait_for, wait_for_within, Capture, Probe,
    Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const PROMPT: &str = "Reply with one line.";

/// Prefer Anthropic Messages. If none are free, exercise the first available format.
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn a_prompt_streams_from_opencode_free_at_120x40() {
    let models = FreeModels::fetch();
    let model = models.pick("messages", None);
    run(&[(PROMPT, model)]);
}

/// Prefer OpenAI Chat Completions. If none are free, exercise the first available format.
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn an_openai_prompt_streams_from_opencode_free_at_120x40() {
    let models = FreeModels::fetch();
    let model = models.pick("chat", None);
    run(&[(PROMPT, model)]);
}

/// Switching Models within OpenCode Free needs no transfer consent.
/// The offline terminal scenario covers consent across Providers.
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn p11_three_live_prompts_switch_providers_after_consent() {
    let models = FreeModels::fetch();
    let first = models.pick("messages", None);
    let next = models.pick("chat", Some(first));
    run(&[
        ("Reply in one short sentence about a pebble.", first),
        ("Reply in one short sentence about a leaf.", first),
        ("Reply in one short sentence about a cloud.", next),
    ]);
}

fn run(turns: &[(&str, &str)]) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps: Vec<Step> = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    let mut active = turns[0].1;
    for (i, &(prompt, model)) in turns.iter().enumerate() {
        if model != active {
            steps.extend([
                text("switch", &format!("/model opencode-free::{model}")),
                keys("select", &["Enter"]),
                wait_for("selected", &format!("Set model to {model}")),
            ]);
            active = model;
        }
        // Earlier completion rows stay visible. Wait for this Turn's busy and idle footers.
        steps.extend([
            text(&format!("prompt-{i}"), prompt),
            quick(keys(&format!("send-{i}"), &["Enter"])),
            wait_for(&format!("busy-{i}"), "esc to interrupt"),
            wait_for_within(&format!("done-{i}"), "? for shortcuts", 120_000),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());

    let selector = format!("opencode-free::{}", turns[0].1);
    let extra = [
        ("ANTHROPIC_API_KEY", String::new()),
        ("NO_PROXY", "127.0.0.1,localhost,opencode.ai".into()),
    ];
    let capture = probe.launch_with(&["--model", &selector], &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
    for (i, &(prompt, _)) in turns.iter().enumerate() {
        assert_reply_for(&capture, &format!("done-{i}"), prompt);
    }
    assert_session(&probe, turns);
}

/// The HTTPS request goes directly to OpenCode Free. Check the Model recorded
/// for each submitted prompt in the single Session instead of relaying traffic.
fn assert_session(probe: &Probe, turns: &[(&str, &str)]) {
    let projects = probe.profile.join("projects");
    let journals: Vec<_> = tree(&projects)
        .into_iter()
        .filter(|entry| entry.ends_with(".jsonl"))
        .collect();
    assert_eq!(journals.len(), 1, "{journals:?}");
    let journal = std::fs::read_to_string(projects.join(&journals[0])).unwrap();
    let prompts: Vec<Value> = journal
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|record| record["type"] == "user" && record.get("model").is_some())
        .collect();
    assert_eq!(prompts.len(), turns.len());
    for (record, &(prompt, model)) in prompts.iter().zip(turns) {
        assert_eq!(record["message"]["content"], prompt);
        assert_eq!(record["model"], format!("opencode-free::{model}"));
    }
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
