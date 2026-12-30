//! Footer links, variables and background work on conhost.
#![cfg(windows)]
mod common;

use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    checkpoint, exit_by_ctrl_c_twice, keys, raw, resize, row, text, wait_for, wait_gone, Capture,
    Probe,
};
use serde_json::{json, Value};
use std::fs;
use std::time::{Duration, Instant};

const SIZE: (usize, usize) = (120, 40);

fn check(cap: &Capture, label: &str, expected: &Value) {
    let screen = cap.screen(label);
    let recorded = expected["row"].as_u64().unwrap() as usize;
    // Classic scrolls with the transcript. Locate the row below the last rule.
    let y = if recorded < 23 {
        let rule = "─".repeat(screen["size"]["columns"].integer() as usize);
        screen["rows"]
            .array()
            .iter()
            .rposition(|line| line.str() == rule)
            .unwrap()
            + 1
    } else {
        recorded
    };
    // The timed agents hint is independent of the links.
    let stable = |s: &str| {
        s.split(" · ← for agents")
            .next()
            .unwrap()
            .split("   ◐")
            .next()
            .unwrap()
            .trim_end()
            .to_owned()
    };
    assert_eq!(
        stable(&row(screen, y)),
        stable(expected["text"].as_str().unwrap()),
        "{label}"
    );
    if let Some(draft) = expected["composer"].as_str() {
        assert_eq!(
            row(screen, y - 2).trim_end().replace('\u{a0}', " "),
            draft.replace('\u{a0}', " "),
            "{label}"
        );
    }
    let styles: Value = serde_json::from_str(&screen["styles"].to_text()).unwrap();
    let relevant = |v: &Value, y: usize| {
        v.as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s[0] == y && s[1].as_u64().unwrap() < 28 || s[0] == y - 2 && s[3] == "inverse"
            })
            .map(|s| json!([y - s[0].as_u64().unwrap() as usize, s[1], s[2], s[3]]))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        relevant(&styles, y),
        relevant(&expected["styles"], recorded),
        "{label}"
    );
}

fn launch(case: &str) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/footer-badges-120x40.json"
    ))
    .unwrap();
    let expected = &fixture["cases"][case];
    let probe = Probe::new();
    let ws = probe.dir("home/ws");
    probe.seed_profile(&[&ws]);
    let mut settings = json!({"footerLinksRegexes":fixture["footerLinksRegexes"],"permissions":{"allow":["Read"]}});
    if case == "invalid" {
        let mut bad = settings["footerLinksRegexes"][0].clone();
        bad["pattern"] = json!("[");
        settings["footerLinksRegexes"]
            .as_array_mut()
            .unwrap()
            .insert(0, bad);
    }
    let workspace = matches!(case, "workspace" | "workspaceLocal");
    if workspace {
        let dir = ws.join(".ryuzi");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(if case == "workspace" {
                "settings.json"
            } else {
                "settings.local.json"
            }),
            settings.to_string(),
        )
        .unwrap();
    } else {
        if case == "classic" {
            settings["tui"] = json!("default");
        }
        probe.write_settings(&settings.to_string());
    }
    let count = if case == "many" { 6 } else { 1 };
    let mut scripts = Vec::new();
    let mut steps = vec![wait_for("ready", "? for shortcuts")];
    for i in 1..=count {
        let url = format!("https://example.test/issue/{i}");
        let reply = if case == "tool" {
            let file = ws.join("issue.txt");
            fs::write(&file, "https://example.test/issue/7").unwrap();
            scripts.push(tool_use_script(
                "msg_read",
                "toolu_read",
                "Read",
                &json!({"file_path":file}).to_string(),
            ));
            "Finished reading."
        } else {
            &url
        };
        scripts.push(text_script(&format!("msg_{i}"), reply));
        steps.extend([
            text(&format!("type{i}"), &format!("Go {i}")),
            keys(&format!("send{i}"), &["Enter"]),
            wait_for(&format!("answer{i}"), reply),
            wait_gone(&format!("reply{i}"), "esc to interrupt"),
        ]);
    }
    let mock = scripted(&probe, &scripts);
    let colour = matches!(case, "alt" | "select");
    if colour {
        if case == "alt" {
            steps.extend([raw("next", "\x0e"), raw("up", "\x10"), raw("down", "\x0e")]);
        } else {
            steps.extend([
                keys("down", &["Down"]),
                keys("right", &["Right"]),
                keys("down2", &["Down"]),
            ]);
        }
        steps.extend([
            text("close", "x"),
            text("literal", "?"),
            keys("erase", &["Backspace", "Backspace"]),
            text("open", "?"),
            wait_for("panel", "/ for commands"),
            keys("dismiss", &["Esc"]),
        ]);
    } else if case != "tool" {
        steps.extend([
            keys("down", &["Down"]),
            resize("small", 80, 24),
            keys("esc", &["Esc"]),
            text("command", "/clear"),
            keys("submit", &["Enter"]),
            wait_for("clear", "? for shortcuts"),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let cap = if colour {
        probe.launch_coloured(&[], &ws, SIZE, &steps, &env)
    } else {
        probe.launch_with(&[], &ws, SIZE, &steps, &env)
    };
    for i in 1..=count {
        let label = format!("reply{i}");
        check(&cap, &label, &expected[&label]);
    }
    if colour {
        for label in if case == "alt" {
            ["next", "up", "down", "close"]
        } else {
            ["down", "right", "down2", "close"]
        } {
            check(&cap, label, &expected[label]);
        }
        assert!(row(cap.screen("literal"), 37).ends_with("x?"));
        let panel: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/terminal/shortcuts-panel-120x40.json"
        ))
        .unwrap();
        // Apply the fixture's leftOut rule, including the wrapped second column.
        let omitted = panel["difference"]["leftOut"].as_array().unwrap();
        for (col, start) in [2, 26, 61].into_iter().enumerate() {
            let end = [26, 61, 120][col];
            let actual = (35..40)
                .map(|y| {
                    row(cap.screen("panel"), y)
                        .chars()
                        .skip(start)
                        .take(end - start)
                        .collect::<String>()
                        .trim()
                        .to_owned()
                })
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            let entries = panel["expected"]["columns"][col]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| !omitted.contains(s))
                .map(|s| s.as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(actual.join(" "), entries.join(" "));
        }
    } else if case != "tool" {
        for label in ["small", "clear"] {
            check(&cap, label, &expected[label]);
        }
    }
    if !workspace {
        let id = if case == "tool" { 7 } else { count };
        let out = String::from_utf8_lossy(cap.output_after("send1"));
        // Conhost can attach an id to the opening OSC 8.
        let target = format!("https://example.test/issue/{id}");
        let uris = out
            .split("\x1b]8;")
            .skip(1)
            .filter_map(|seq| {
                seq.split_once(';')?
                    .1
                    .split_once("\x1b\\")
                    .map(|(uri, _)| uri)
            })
            .collect::<Vec<_>>();
        assert!(
            uris.windows(2).any(|pair| pair == [target.as_str(), ""]),
            "missing OSC 8 pair for {id}: {uris:?}"
        );
    }
}

#[test]
#[ignore]
fn footer_six_and_clear() {
    launch("many");
}
#[test]
#[ignore]
fn footer_invalid() {
    launch("invalid");
}
#[test]
#[ignore]
fn footer_project() {
    launch("workspace");
}
#[test]
#[ignore]
fn footer_local() {
    launch("workspaceLocal");
}
#[test]
#[ignore]
fn footer_tool() {
    launch("tool");
}
#[test]
#[ignore]
fn footer_classic() {
    launch("classic");
}
#[test]
#[ignore]
fn footer_arrows() {
    launch("select");
}
#[test]
#[ignore]
fn footer_history() {
    launch("alt");
}

fn variable(case: &str, key: &'static str) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/footer-links-120x40.json"
    ))
    .unwrap();
    let probe = Probe::new();
    let ws = probe.dir("home/ws");
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        wait_for("start", "? for shortcuts"),
        keys("down", &["Down"]),
        resize("small", 80, 24),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, SIZE, &steps, &[(key, "1".into())]);
    for label in ["start", "small"] {
        check(&cap, label, &fixture["cases"][case][label]);
    }
}
#[test]
#[ignore]
fn footer_indicator() {
    variable("indicator", "RYUZI_FOOTER_INDICATOR");
}
#[test]
#[ignore]
fn footer_hide() {
    variable("hide", "RYUZI_HIDE_SETTINGS_HINT");
}

fn scripted(probe: &Probe, scripts: &[String]) -> MockProvider {
    let dir = probe.dir("queue");
    let mut args = Vec::new();
    for (i, script) in scripts.iter().enumerate() {
        let file = dir.join(format!("{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    MockProvider::start_with(
        &probe.dir("mock"),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Work {
    Bash,
    Agent,
    Bang,
    Subtask,
    ChildBash,
}

// Keep the same Task running across permission changes and a resize. Only the
// screen observation opens the file gate for the command or the mock reply.
fn background_footer(classic: bool, work: Work) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    if classic {
        probe.write_settings(r#"{"tui":"default"}"#);
    }
    let gate = ws.join("release");
    let command = "until test -f release; do sleep 0.1; done";
    let bash = || {
        tool_use_script(
            "msg_bash",
            "toolu_bash",
            "Bash",
            &json!({"command":command,"description":"Wait for release","run_in_background":true})
                .to_string(),
        )
    };
    let mut scripts = Vec::new();
    let mut steps = vec![wait_for("ready", "? for shortcuts")];
    let agent = matches!(work, Work::Agent | Work::ChildBash | Work::Subtask);
    match work {
        Work::Bang => steps.extend([
            text("bang", "!"),
            wait_for("shell", "! for shell mode"),
            text("command", command),
            keys("send", &["Enter"]),
            wait_for("running", "ctrl+b to run in background"),
            keys("move", &["Ctrl+B"]),
            wait_for("manual", "1 shell · ↓ to manage"),
        ]),
        Work::Subtask => steps.extend([
            text("fork", "/subtask Say FIRST_RESULT."),
            keys("send", &["Enter"]),
            checkpoint(wait_for("manual", "◯ say-firstresult")),
        ]),
        _ => {
            scripts.push(if agent {
                tool_use_script(
                    "msg_agent",
                    "toolu_agent",
                    "Agent",
                    r#"{"description":"Say ALPHA","prompt":"Say the word ALPHA."}"#,
                )
            } else {
                bash()
            });
            scripts.push(format!(
                "@unless You are a sub-agent:\n\n{}",
                text_script("msg_main", "Started.")
            ));
            steps.extend([
                text("prompt", "Start work."),
                keys("send", &["Enter"]),
                wait_for("answer", "Started."),
                checkpoint(wait_gone("manual", "esc to interrupt")),
            ]);
        }
    }
    if work == Work::ChildBash {
        scripts.push(format!("@match You are a sub-agent:\n\n{}", bash()));
    }
    if agent {
        let route = if work == Work::Subtask {
            "Say FIRST_RESULT."
        } else {
            "You are a sub-agent:"
        };
        scripts.push(format!(
            "@match {route}\n@hold {}\n\n{}",
            gate.display(),
            text_script("msg_child", "ALPHA")
        ));
    }
    scripts.push(text_script("msg_end", "Notified."));
    let mock = scripted(&probe, &scripts);
    steps.extend([
        keys("cycle", &["Shift+Tab"]),
        wait_for("accept", "accept edits on"),
        resize("narrow", 80, 24),
        keys("cycle-again", &["Shift+Tab"]),
        wait_for("plan", "plan mode on"),
        keys("down", &["Down"]),
    ]);
    if agent {
        steps.push(wait_for("focus", "❯ ● main"));
    } else {
        steps.extend([
            wait_for("focus", "enter to view tasks"),
            keys("view", &["Enter"]),
            wait_for("detail", "Status:   running"),
        ]);
    }
    steps.extend([
        keys("release", &["Esc"]),
        wait_for("notification", "Notified."),
        wait_gone("idle", "esc to interrupt"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let mock_log = probe.dir("mock").join("mock.jsonl");
    let cap = probe.launch_observed(
        &["--model", "claude-opus-5-5", "--allowedTools", "Bash"],
        &ws,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
        |record| {
            if agent && record["label"].str() == "manual" {
                // Wait for the child's request, including its Bash result when
                // present, before the harness changes the permission mode.
                let start = Instant::now();
                while !fs::read_to_string(&mock_log)
                    .unwrap_or_default()
                    .contains(r#""type":"held""#)
                {
                    assert!(start.elapsed() < Duration::from_secs(20), "no held reply");
                    std::thread::sleep(Duration::from_millis(20));
                }
            } else if record["label"].str() == "release" {
                fs::write(&gate, "").unwrap();
            }
        },
    );
    let log = mock.finish_log();
    assert_eq!(cap.exit_code(), 0);
    if work == Work::ChildBash {
        assert!(log.iter().any(|r| r["type"].str() == "request"
            && r["bodyUtf8"]
                .str()
                .contains("Command running in background with ID")));
    }
    if matches!(work, Work::Agent | Work::ChildBash) {
        let launch = cap.screen("manual")["rows"].strings().join("\n");
        // Classic can print the call before the launching Turn ends and adds
        // the management hint. Check the live management hint below the rule.
        if classic {
            assert!(
                launch.contains("Backgrounded agent (") && launch.contains("ctrl+o to expand)"),
                "{launch}"
            );
        } else {
            assert!(
                launch.contains("Backgrounded agent (↓ to manage · ctrl+o to expand)"),
                "{launch}"
            );
        }
        assert!(
            launch.contains("Waiting for 1 background agent to finish"),
            "{launch}"
        );
    }
    if work == Work::Bash {
        // The completion row counts the shell while it runs, in the classic renderer too, which
        // draws the row again without it (fixtures/background/exit-dialog-kinds-120x40.json,
        // classic-idle).
        let completions = |label| {
            let rows = cap.screen(label)["rows"].strings();
            let rows = rows.into_iter().filter(|r| r.starts_with("✻ Worked for "));
            rows.map(|r| r.trim_end().ends_with(" · 1 shell still running"))
                .collect::<Vec<_>>()
        };
        assert_eq!(completions("manual"), [true]);
        assert_eq!(completions("idle"), [false, false]);
    }
    for label in ["manual", "accept", "plan", "focus"] {
        let screen = cap.screen(label);
        let rows = screen["rows"].strings();
        let rule = "─".repeat(screen["size"]["columns"].integer() as usize);
        let lower = rows.iter().rposition(|r| r == &rule).unwrap();
        let footer = rows[lower + 1..].join("\n");
        if agent {
            let child = if work == Work::Subtask {
                "◯ say-firstresult  Say FIRST_RESULT."
            } else {
                "◯ general-purpose  Say ALPHA"
            };
            assert!(
                footer.contains("● main") && footer.contains(child),
                "{label}: {footer}"
            );
            if label == "focus" {
                assert!(footer.contains("❯ ● main"), "{footer}");
            } else {
                assert!(footer.contains("↓ to manage"), "{label}: {footer}");
            }
        } else {
            let expected = if label == "focus" {
                "1 shell · enter to view tasks"
            } else {
                "1 shell · ↓ to manage"
            };
            assert!(footer.contains(expected), "{label}: {footer}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_shell_fullscreen() {
    background_footer(false, Work::Bash);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_shell_classic() {
    background_footer(true, Work::Bash);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_agent_fullscreen() {
    background_footer(false, Work::Agent);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_agent_classic() {
    background_footer(true, Work::Agent);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_bang() {
    background_footer(false, Work::Bang);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_subtask() {
    background_footer(false, Work::Subtask);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_agent_running_bash() {
    background_footer(false, Work::ChildBash);
}
