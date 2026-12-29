//! An ordered walk through the packaged shell. Set RYUZI_WALKTHROUGH_REPORT for the screens.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{again, keys, observe_text, post, quick, raw, row, wait_exit, Probe, Step};
use std::env;
use std::fs::{self, File};
use std::io::Write;

const MODEL: &str = "claude-opus-5-5";
const PROMPT: &str = "❯\u{a0}";
const USAGE: &str = "Estimated cost:";
const QUESTION: &str = "Do you want to proceed?";
const BYPASS: &str = "bypass permissions on";
const ANSWER: &str = "● walk-ok";
const EXIT_HINT: &str = "Press Ctrl-C again to exit";
const INTERRUPTED: &str = "∷ Interrupted · What should Ryuzi do instead?";

fn provider(probe: &Probe, bypass: bool) -> MockProvider {
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), MODEL.into()];
    let mut scripts = Vec::new();
    if !bypass {
        args.push("--manual-ticks".into());
        let reply = (1..=120)
            .map(|n| format!("Line {n:03}"))
            .collect::<Vec<_>>()
            .join("\n");
        scripts.push(text_script("msg_long", &reply));
        scripts.push(text_script("msg_held", "Alpha\nBravo."));
    }
    scripts.push(tool_use_script(
        "msg_bash",
        "toolu_walk",
        "Bash",
        r#"{"command":"echo walk-ok","description":"Run it"}"#,
    ));
    scripts.push(text_script("msg_result", "walk-ok"));
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

// A scripted answer alone cannot prove that Bash ran. Check the result Ryuzi sent back.
fn bash_ran(mock: &MockProvider) -> bool {
    let last = mock
        .log()
        .into_iter()
        .rev()
        .filter(|entry| entry["type"].str() == "request")
        .filter_map(|entry| serde_json::from_str::<serde_json::Value>(entry["bodyUtf8"].str()).ok())
        .find(|body| body["model"] == MODEL);
    let Some(last) = last else {
        return false;
    };
    let Some(message) = last["messages"].as_array().and_then(|m| m.last()) else {
        return false;
    };
    let result = &message["content"][0];
    result["tool_use_id"] == "toolu_walk"
        && result["is_error"] == false
        && result["content"]
            .as_str()
            .is_some_and(|s| s.trim() == "walk-ok")
}

// Wait labels describe the input since the previous screen. Optional waits keep the rest of
// the walk running after a mismatch. The report checks both the wait and the settled screen.
fn see(input: &str, expected: &str) -> Step {
    observe_text(input, expected, 60_000)
}

fn panel(command: &str, title: &str) -> Vec<Step> {
    let mut steps = vec![
        quick(raw("open", &format!("{command}\r"))),
        see(&format!("{command}, Enter"), title),
    ];
    if command == "/status" {
        // settings/status-config-and-cost-120x40.json: Status -> Config -> Usage.
        steps.push(quick(keys("tabs", &["Tab", "Tab"])));
        steps.push(see("Tab, Tab", USAGE));
    }
    if command == "/model" {
        // /model loads the catalogs as it opens, the public one through the proxy of `run`,
        // which refuses the tunnel: the picker is closed once that load has ended.
        steps.push(see("the catalogs load", "Catalog unavailable"));
    }
    steps.push(quick(keys("close", &["Esc"])));
    steps.push(if command == "/model" {
        see("Esc", &format!("Kept model as {MODEL}"))
    } else {
        see("Esc", PROMPT)
    });
    steps
}

type Stage = (&'static str, Vec<Step>);

fn manual(mock: &MockProvider) -> Vec<Stage> {
    let tick = |n| {
        quick(post(
            "release",
            &format!("{}/__mock/tick?n={n}", mock.base_url()),
        ))
    };
    vec![
        (
            "Start in a trusted workspace",
            vec![see("Launch ryuzi", PROMPT)],
        ),
        ("Open and close /usage", panel("/usage", USAGE)),
        (
            "Open /status, switch to Usage and close it",
            panel("/status", "System diagnostics"),
        ),
        (
            "Cancel /model without changing models",
            panel("/model", "Select model"),
        ),
        (
            "Open and close the /connect provider list",
            panel("/connect", "1. Anthropic ·"),
        ),
        ("Open and close /help", panel("/help", "Help  General")),
        (
            "Scroll a 120-line answer with the wheel and keyboard",
            vec![
                quick(raw("long", "Show the release notes.\r")),
                tick(6),
                see("“Show the release notes.”, Enter", "Line 120"),
                // SGR mouse reports, one per notch, in one write: the first notch moves 3 rows
                // and the two read with it 1 each (terminal/wheel-scroll-120x40.json, s5). The
                // 35-row transcript pages by 17 (terminal/reply-rendering-120x40.json). Row 0
                // pins the prompt above bottom.
                quick(raw("up", &"\x1b[<64;12;8M".repeat(3))),
                see("Wheel up × 3", "Line 084"),
                quick(raw("down", &"\x1b[<65;12;8M".repeat(3))),
                see("Wheel down × 3", "Line 120"),
                quick(keys("page", &["PageUp"])),
                see("PageUp", "Line 072"),
                quick(keys("end", &["Ctrl+End"])),
                see("Ctrl+End", "Line 120"),
            ],
        ),
        (
            "Interrupt a held reply and return to the prompt",
            vec![
                quick(raw("slow", "First prompt.\r")),
                // Release only message_start, block_start and the first text delta.
                tick(3),
                see("“First prompt.”, Enter", "esc to interrupt"),
                quick(keys("interrupt", &["Esc"])),
                see("Esc", INTERRUPTED),
            ],
        ),
        (
            "Approve one Bash call to echo walk-ok",
            vec![
                quick(raw("ask", "Run it.\r")),
                tick(100),
                see("“Run it.”, Enter", QUESTION),
                quick(keys("approve", &["Enter"])),
                see("Enter on Yes", ANSWER),
            ],
        ),
    ]
}

fn bypass() -> Vec<Stage> {
    vec![
        (
            "Accept bypass permissions and run echo walk-ok without a question",
            vec![
                see("Launch ryuzi --yolo", "Yes, I accept"),
                quick(keys("choose", &["Down"])),
                see("Down", "❯ Yes, I accept"),
                quick(keys("accept", &["Enter"])),
                see("Enter", BYPASS),
                quick(raw("ask", "Run it.\r")),
                see("“Run it.”, Enter", ANSWER),
            ],
        ),
        (
            "Press Ctrl+C twice at the empty prompt",
            vec![
                quick(keys("arm", &["Ctrl+C"])),
                // The hint shows and the exit stays armed for 800 ms: a shell that takes a key up
                // later gets it again.
                again(quick(see("Ctrl+C", EXIT_HINT)), r#""keys": ["Ctrl+C"]"#, 1),
                quick(keys("quit", &["Ctrl+C"])),
                wait_exit("Ctrl+C again"),
            ],
        ),
    ]
}

fn check_screen(frame: &Json, visible: &str, mock: &MockProvider) -> Vec<String> {
    let screen = &frame["screen"];
    let input = frame["label"].str();
    let matched = frame["outcome"]["matched"].bool();
    let mut errors = Vec::new();
    let mut expect = |ok: bool, what: &str| {
        if !ok {
            errors.push(what.to_owned());
        }
    };
    let Some(want) = frame["action"].get("waitFor") else {
        let code = frame["process"].get("exitCode");
        expect(matched && code == Some(&Json::Number(0.0)), "exit code 0");
        return errors;
    };
    let want = want.str();
    expect(matched && visible.contains(want), want);
    if input == "Esc" || matches!(want, PROMPT | ANSWER | EXIT_HINT | BYPASS) {
        expect(row(screen, 37) == PROMPT, "empty prompt on row 37");
    }
    if input == "Esc" && want != INTERRUPTED {
        for panel in [
            USAGE,
            "System diagnostics",
            "Select model",
            "1. Anthropic ·",
            "Help  General",
        ] {
            expect(!visible.contains(panel), &format!("no {panel}"));
        }
    }
    match want {
        BYPASS | EXIT_HINT => expect(row(screen, 39).contains(want), "hint in the footer"),
        INTERRUPTED => expect(visible.contains("● Alpha"), "partial reply ● Alpha"),
        QUESTION => {
            expect(visible.contains("echo walk-ok"), "echo walk-ok");
            expect(visible.contains("❯ 1. Yes"), "❯ 1. Yes");
        }
        ANSWER => {
            expect(!visible.contains(QUESTION), "no permission question");
            expect(bash_ran(mock), "successful Bash result walk-ok");
        }
        "Line 084" | "Line 072" | "Line 120" => {
            let shift = match input {
                "Wheel up × 3" => 5,
                "PageUp" => 17,
                _ => 0,
            };
            // At bottom the last line is on row 32, before a blank and the completion row.
            let line = format!("Line {:03}", 120 - shift);
            expect(row(screen, 32).trim() == line, &format!("{line} on row 32"));
            expect(
                visible.contains("Line 120") == (shift == 0),
                "newest line only at bottom",
            );
        }
        _ => {}
    }
    errors
}

struct Report {
    file: Option<File>,
    failed: Vec<usize>,
    number: usize,
}

impl Report {
    fn new() -> Self {
        let file = env::var_os("RYUZI_WALKTHROUGH_REPORT")
            .filter(|path| !path.is_empty())
            .map(|path| {
                let probe = Probe::new();
                let version = probe.run_piped_with(&["--version"], &probe.dir("ws"), &[]);
                assert!(version.status.success());
                let mut file = File::create(path).unwrap();
                writeln!(
                    file,
                    "{}",
                    String::from_utf8(version.stdout).unwrap().trim()
                )
                .unwrap();
                file
            });
        Self {
            file,
            failed: Vec::new(),
            number: 0,
        }
    }

    fn write(&mut self, title: &str, frames: &[Json], mock: &MockProvider) {
        self.number += 1;
        let n = self.number;
        let mut passed = true;
        let mut body = String::new();
        for frame in frames {
            let mut rows = frame["screen"]["rows"].strings();
            rows.truncate(45);
            while rows.last().is_some_and(|line| line.trim().is_empty()) {
                rows.pop();
            }
            let visible = rows.join("\n");
            let input = frame["label"].str();
            let errors = check_screen(frame, &visible, mock);
            body.push_str(&format!("\nKeys: {input}\n"));
            if !errors.is_empty() {
                passed = false;
                if let Some(text) = frame["action"].get("waitFor") {
                    body.push_str(&format!("\nWaited for: {}\n", text.str()));
                }
                body.push_str(&format!("\nExpected: {}\n", errors.join(", ")));
            }
            body.push_str(&format!("\n```text\n{visible}\n```\n"));
        }
        let result = if passed { "passed" } else { "FAILED" };
        let section = format!("\n## {n}. {title}\n\nResult: {result}\n{body}");
        if !passed {
            self.failed.push(n);
            eprintln!("{section}");
        }
        if let Some(file) = &mut self.file {
            file.write_all(section.as_bytes()).unwrap();
            file.flush().unwrap();
        }
    }
}

fn run(report: &mut Report, yolo: bool) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = provider(&probe, yolo);
    // The public catalog that /model loads goes through this proxy and ends at its refusal.
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let (args, stages) = if yolo {
        (&["--yolo"][..], bypass())
    } else {
        // A literal echo is normally allowed. Ask once in this profile only.
        probe.write_settings(r#"{"permissions":{"ask":["Bash(echo walk-ok)"]}}"#);
        (&["--permission-mode", "default"][..], manual(&mock))
    };
    let mut steps = Vec::new();
    let mut ends = Vec::new();
    for (title, actions) in stages {
        steps.extend(actions);
        ends.push((steps.last().unwrap().label(), title));
    }
    if !yolo {
        // A broken Ctrl+C must not prevent us reaching its own check in the new shell.
        steps.push(quick(raw("leave", "/exit\r")));
        steps.push(wait_exit("left manual mode"));
    }
    let mut frames = Vec::new();
    let mut ends = ends.into_iter().peekable();
    probe.launch_observed(
        args,
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("HTTPS_PROXY", proxy.base_url()),
        ],
        |record| {
            // An exit wait of the harness's own (`exit_waits`) is no step of the walk.
            let own = record["action"].get("waitExit").is_some()
                && record["action"].get("required").is_none();
            if record["outcome"].get("matched").is_some() && !own {
                frames.push(record.clone());
            }
            if let Some((end, title)) = ends.peek() {
                if record["label"].str() == end {
                    report.write(title, &frames, &mock);
                    frames.clear();
                    ends.next();
                }
            }
        },
    );
    assert!(ends.next().is_none());
    // Only the manual walk opens /model.
    proxy.assert_opencode_tunnels(usize::from(!yolo));
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn terminal_walkthrough() {
    let mut report = Report::new();
    run(&mut report, false);
    run(&mut report, true);
    assert!(
        report.failed.is_empty(),
        "failed steps: {:?}",
        report.failed
    );
}
