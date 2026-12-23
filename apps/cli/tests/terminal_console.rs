//! What a program a command starts writes straight to its console, on a 120x40 pseudo console: in
//! the interactive shell the Bash tool's command, a background command, a background agent's
//! command and a command of the composer's shell mode each run with a hidden console of their
//! own, so none of it reaches the shell's screen, while the command's own output arrives as
//! before. The comparator starts its shell detached from the terminal's console (chunk-apeq4vjx.js:
//! the Bash tool's spawn takes `detached` and `windowsHide`), so nothing written there reaches its
//! screen either.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.
#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, sleep, text, wait_for, wait_gone, Capture, Probe, Step,
    PRODUCT, VERSION,
};
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);

/// What a program writes to its console in each test. The command builds it as it runs, so the
/// command's own text, which the call's row shows, does not hold it.
const MARKER: &str = "RYUZI-CONSOLE-LEAK";

/// Writes [`MARKER`] straight to the console, as a program that attaches to its parent's console
/// does (an Electron app such as VS Code writes its log there), then `PIPED-SEEN` to standard
/// output.
const COMMAND: &str = r#"m=LEAK; cmd //c "echo RYUZI-CONSOLE-$m> CON"; echo PIPED-SEEN"#;

/// The reply that ends each test's last Turn.
const DONE: &str = "CONSOLE-DONE";

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// The mock, answering the streamed requests with `scripts` in turn.
fn scripted(probe: &Probe, scripts: &[String]) -> MockProvider {
    let dir = probe.dir("mock");
    let mut args = Vec::new();
    for (at, script) in scripts.iter().enumerate() {
        let file = dir.join(format!("{at}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    MockProvider::start_with(&dir, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// A trusted workspace in the probe's home.
fn workspace(probe: &Probe) -> std::path::PathBuf {
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    ws
}

/// Runs the shell in `ws` with the Bash tool allowed: the prompt, then `then`, then the exit.
/// `gate` is created once the step labelled `release` has run.
fn run(
    probe: &Probe,
    ws: &Path,
    mock: &MockProvider,
    then: Vec<Step>,
    gate: Option<&Path>,
) -> Capture {
    let mut steps = vec![
        composer(),
        text("prompt", "Check the console."),
        keys("submit", &["Enter"]),
    ];
    steps.extend(then);
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch_observed(
        &["--model", "claude-opus-5-5", "--allowedTools", "Bash"],
        ws,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
        |record| {
            if let Some(gate) = gate.filter(|_| record["label"].str() == "release") {
                fs::write(gate, "").unwrap();
            }
        },
    )
}

/// Fails if the shell's console sent [`MARKER`], or any screen taken shows it.
fn assert_never_shown(capture: &Capture) {
    assert_eq!(
        capture.raw_count(MARKER.as_bytes()),
        0,
        "a program's console output reached the shell's screen"
    );
    for screen in capture.screens() {
        let rows = screen["rows"].strings().join("\n");
        assert!(!rows.contains(MARKER), "{rows}");
    }
}

/// The text of the result of call `id` in the last request that carries it.
fn tool_result(requests: &[Json], id: &str) -> String {
    for request in requests.iter().rev() {
        let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
        let blocks = body["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|message| message["content"].as_array())
            .flatten();
        for block in blocks {
            if block["type"] == "tool_result" && block["tool_use_id"] == id {
                return match &block["content"] {
                    Value::String(text) => text.clone(),
                    blocks => (blocks.as_array().into_iter().flatten())
                        .filter_map(|block| block["text"].as_str())
                        .collect(),
                };
            }
        }
    }
    panic!("no result of {id}");
}

/// The Bash tool's command in a Turn of the shell: its program's console output stays off the
/// screen, and its standard output is the call's result.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_bash_call_whose_program_writes_to_its_console_leaves_the_screen_alone() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let call = json!({"command": COMMAND, "description": "Check the console"}).to_string();
    let mock = scripted(
        &probe,
        &[
            tool_use_script("msg_call", "toolu_console", "Bash", &call),
            text_script("msg_done", DONE),
        ],
    );
    let capture = run(&probe, &ws, &mock, vec![wait_for("reply", DONE)], None);
    assert_eq!(capture.exit_code(), 0);
    assert_never_shown(&capture);
    let requests = mock.finish();
    assert_eq!(tool_result(&requests, "toolu_console"), "PIPED-SEEN");
}

/// A background command started by the Bash tool: its program's console output stays off the
/// screen, and the command completes. It waits for the launching Turn to end, so that its end is
/// told in a Turn of its own.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_command_whose_program_writes_to_its_console_leaves_the_screen_alone() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let gate = ws.join("release");
    let command = format!("until test -f release; do sleep 0.1; done; {COMMAND}");
    let call = json!({
        "command": command,
        "description": "Check the console",
        "run_in_background": true
    })
    .to_string();
    let mock = scripted(
        &probe,
        &[
            tool_use_script("msg_call", "toolu_console", "Bash", &call),
            text_script("msg_started", "Started."),
            text_script("msg_done", DONE),
        ],
    );
    let steps = vec![
        wait_for("started", "Started."),
        wait_gone("idle", "esc to interrupt"),
        sleep("release", 50),
        wait_for("reply", DONE),
    ];
    let capture = run(&probe, &ws, &mock, steps, Some(&gate));
    assert_eq!(capture.exit_code(), 0);
    assert_never_shown(&capture);
    let requests = mock.finish();
    assert!(
        requests.iter().any(|request| {
            let body = request["bodyUtf8"].str();
            body.contains(r"<tool-use-id>toolu_console</tool-use-id>")
                && body.contains(r"<status>completed</status>")
        }),
        "no request told the command's end"
    );
}

/// The Bash tool's command in a background agent: its program's console output stays off the
/// screen, and its standard output is the call's result. The agent's call waits for the launching
/// Turn to end, so that the agent's end is told in a Turn of its own.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_agents_bash_call_whose_program_writes_to_its_console_leaves_the_screen_alone() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let gate = ws.join("release");
    let agent = json!({"description": "Check the console", "prompt": "Check the console."});
    let call = json!({"command": COMMAND, "description": "Check the console"}).to_string();
    // What only an agent's requests hold.
    let child = "You are a sub-agent:";
    let mock = scripted(
        &probe,
        &[
            format!(
                "@unless {child}\n\n{}",
                tool_use_script("msg_agent", "toolu_agent", "Agent", &agent.to_string())
            ),
            format!(
                "@unless {child}\n\n{}",
                text_script("msg_started", "Started.")
            ),
            format!(
                "@match {child}\n@hold {}\n\n{}",
                gate.display(),
                tool_use_script("msg_child", "toolu_child", "Bash", &call)
            ),
            format!(
                "@match {child}\n\n{}",
                text_script("msg_child_done", "CHILD-DONE")
            ),
            text_script("msg_done", DONE),
        ],
    );
    let steps = vec![
        wait_for("started", "Started."),
        wait_gone("idle", "esc to interrupt"),
        sleep("release", 50),
        wait_for("reply", DONE),
    ];
    let capture = run(&probe, &ws, &mock, steps, Some(&gate));
    assert_eq!(capture.exit_code(), 0);
    assert_never_shown(&capture);
    let requests = mock.finish();
    assert_eq!(tool_result(&requests, "toolu_child"), "PIPED-SEEN");
}

/// A command of the composer's shell mode: its program's console output stays off the screen,
/// and its standard output is drawn as the command's result. No Provider answers: the refusal
/// follows the result.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_shell_mode_command_whose_program_writes_to_its_console_leaves_the_screen_alone() {
    let probe = Probe::new();
    let ws = workspace(&probe);
    let mut steps = vec![
        composer(),
        text("command", &format!("!{COMMAND}")),
        keys("submit", &["Enter"]),
        wait_for("result", "Not logged in to provider: nowhere"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--model", "nowhere::some-model"], &ws, SIZE, &steps, &[]);
    assert_eq!(capture.exit_code(), 0);
    assert_never_shown(&capture);
    let screen = capture.screen("result");
    assert!(
        (0..SIZE.1).any(|at| row(screen, at) == "  ⎿ \u{a0}PIPED-SEEN"),
        "{}",
        screen["rows"].strings().join("\n")
    );
}
