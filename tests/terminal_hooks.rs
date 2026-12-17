//! A PreToolUse hook's refusal in the interactive shell, on a Windows pseudo console, replayed
//! from fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json (launch hk-tty).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.
#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    assert_rows, exit_by_ctrl_c_twice, keys, text, wait_for, Probe, PRODUCT, VERSION,
};

/// The fixture's hook is a helper script that writes its last argument to stderr and exits 2;
/// this command does the same.
const HOOK: &str = "echo PRE_BLOCK_GAMMA >&2; exit 2";

fn reply(words: &str) -> String {
    [
        r#"{"type":"message_start","message":{"id":"msg_done","content":[],"usage":{"input_tokens":12}}}"#.to_owned(),
        format!(
            r#"{{"type":"content_block_start","index":0,"content_block":{{"type":"text","text":"{words}"}}}}"#
        ),
        r#"{"type":"content_block_stop","index":0}"#.to_owned(),
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":4}}"#.to_owned(),
        r#"{"type":"message_stop"}"#.to_owned(),
    ]
    .into_iter()
    .map(|data| format!("event: {}\ndata: {data}\n\n", Json::parse(&data)["type"].str()))
    .collect()
}

/// Rows 6 to 13 of the launch's second step: the prompt, the four rows of the refused call with
/// the hook's words and without its command, a blank row, and the reply the Turn goes on to. The
/// Provider is sent the whole refusal, command included.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_blocking_pre_tool_hook_refuses_the_call_and_the_reply_follows() {
    let fixture = common::fixture("extensions/pretooluse-refusal-and-hooks-panel-120x40.json");
    let model = fixture["argv"][3].str();
    let step = &fixture["launches"][0]["steps"][1];
    let prompt = step["input"]["text"].str();
    let row = |at: usize| step["rows"][at.to_string().as_str()].str().to_owned();

    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    let root = probe.dir("mock");
    probe.seed_profile(&[&ws]);
    let settings = serde_json::json!({"hooks":{"PreToolUse":[
        {"matcher":"Bash","hooks":[{"type":"command","command":HOOK}]}
    ]}});
    fs::write(
        probe.dir("profile").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let project = ws.join(".ryuzi");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("settings.local.json"),
        fixture["contributions"]["workspace"][".claude/settings.local.json"].str(),
    )
    .unwrap();

    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    let call = serde_json::json!({"command":"echo one","description":"Echo one"}).to_string();
    for (at, script) in [
        tool_use_script("msg_first", "toolu_bash_1", "Bash", &call),
        reply(row(13).trim_start_matches("● ")),
    ]
    .into_iter()
    .enumerate()
    {
        let file = root.join(format!("queued-{at}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", prompt),
        keys("submit", &["Enter"]),
        wait_for("reply", &row(13)),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.to_owned()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let rows: Vec<_> = [6, 8, 9, 10, 11, 13]
        .into_iter()
        .map(|at| (at, row(at)))
        .chain([(7, String::new()), (12, String::new())])
        .collect();
    assert_rows(capture.screen("reply"), &rows, "hk-tty");
    let requests = mock.finish();
    let last = requests.last().unwrap()["bodyUtf8"].str().to_owned();
    assert!(
        last.contains(&format!(
            "PreToolUse:Bash hook error: [{HOOK}]: PRE_BLOCK_GAMMA"
        )),
        "{last}"
    );
}
