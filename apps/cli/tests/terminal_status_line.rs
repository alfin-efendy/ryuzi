//! AS2 and AS4 for fixtures/terminal/status-line-120x40.json. The agents hint belongs to the footer ticket.
#![cfg(windows)]
mod common;

use common::mock::MockProvider;
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, keys, observe_text, row, sleep, text, wait_exit, wait_for,
    Capture, Probe, Step, VERSION,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/terminal/status-line-120x40.json"
    ))
    .unwrap()
}

fn launch(name: &str, body: &str, mut steps: Vec<Step>) -> (Capture, Vec<Value>) {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut settings = recorded()["expected"]["cases"][name]["settings"].clone();
    settings["statusLine"]["command"] = json!("bash line.sh");
    let script = format!(
        r#"input=$(cat)
printf '%s\n' "$input" >> calls
n=$(wc -l < calls)
{body}
"#
    );
    fs::write(ws.join("line.sh"), script).unwrap();
    if name == "four" {
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(ws.join(".ryuzi/settings.json"), settings.to_string()).unwrap();
    } else {
        probe.write_settings(&settings.to_string());
    }
    let mock = MockProvider::start(&probe.dir("mock"), "TURN-DONE");
    steps.extend(exit_by_ctrl_c_twice());
    let args = ["--model", "claude-opus-5-5"];
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let cap = if name.ends_with("-ansi") {
        probe.launch_coloured(&args, &ws, (120, 40), &steps, &env)
    } else {
        probe.launch_with(&args, &ws, (120, 40), &steps, &env)
    };
    let calls: Vec<Value> = fs::read_to_string(ws.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert!(!calls.is_empty(), "{name} did not run the command");
    assert_eq!(Path::new(calls[0]["cwd"].as_str().unwrap()), ws);
    assert!(!ws.join("stale").exists());
    (cap, calls)
}

const LINE: &str = r#"echo "LINE-$n off -""#;

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_session_turn_permission_and_model() {
    let (cap, calls) = launch(
        "one",
        r#"
test "$RYUZI" = 1 && test -n "$RYUZI_SESSION_ID" && test -n "$RYUZI_PROJECT_DIR" && test -n "$RYUZI_ENTRYPOINT" || exit 1
case "$input" in
  *claude-sonnet-5-5*) echo MODEL-CHANGED;;
  *prompt_cache*) echo TOKENS-RECEIVED;;
  *) echo "LINE-$n off -";;
esac"#,
        vec![
            wait_for("initial", "LINE-1 off -"),
            keys("permission", &["Shift+Tab"]),
            wait_for("changed", "LINE-2 off -"),
            text("type", "Say done."),
            keys("submit", &["Enter"]),
            wait_for("turn", "TURN-DONE"),
            wait_for("tokens", "TOKENS-RECEIVED"),
            text("model", "/model claude-sonnet-5-5"),
            keys("switch", &["Enter"]),
            keys("confirm", &["Enter"]),
            wait_for("new", "MODEL-CHANGED"),
        ],
    );
    assert_eq!(row(cap.screen("initial"), 38), "  LINE-1 off -");
    assert_eq!(row(cap.screen("initial"), 39), "  ⏸ manual mode on");
    let first = &calls[0];
    let fixture = recorded();
    let reference = &fixture["expected"]["cases"]["one"]["calls"][0]["stdin"];
    let fields = |v: &Value| {
        v.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(fields(first), fields(reference));
    assert_eq!(first["version"], VERSION);
    assert_eq!(
        first["model"],
        json!({"id":"claude-opus-5-5","display_name":"claude-opus-5-5"})
    );
    assert!(first["transcript_path"]
        .as_str()
        .unwrap()
        .ends_with(&format!("{}.jsonl", first["session_id"].as_str().unwrap())));
    assert_eq!(
        first["workspace"],
        json!({"project_dir":first["cwd"],"current_dir":first["cwd"],"added_dirs":[]})
    );
    for k in [
        "effort",
        "output_style",
        "thinking",
        "exceeds_200k_tokens",
        "fast_mode",
        "context_window",
    ] {
        assert_eq!(first[k], reference[k], "{k}");
    }
    assert_eq!(fields(&first["cost"]), fields(&reference["cost"]));
    assert!(first["cost"]["total_duration_ms"].is_number());
    assert!(calls[1].get("permission_mode").is_none());
    let reply = calls
        .iter()
        .find(|v| v.get("prompt_cache").is_some())
        .unwrap();
    assert!(reply["prompt_id"].is_string());
    assert_eq!(reply["prompt_cache"]["requests"], 1);
    assert_eq!(
        fields(&reply["prompt_cache"]),
        fields(&fixture["expected"]["cases"]["one"]["calls"][2]["stdin"]["prompt_cache"])
    );
    let ctx = &reply["context_window"];
    assert!(ctx["total_input_tokens"].as_u64().unwrap() > 0);
    assert_eq!(
        ctx["current_usage"]["input_tokens"],
        ctx["total_input_tokens"]
    );
    assert_eq!(
        ctx["current_usage"]["output_tokens"],
        ctx["total_output_tokens"]
    );
    assert_eq!(calls.last().unwrap()["model"]["id"], "claude-sonnet-5-5");
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_padding_lines_and_truncation() {
    let fixture = recorded();
    for name in [
        "zero",
        "four",
        "two",
        "color",
        "classic",
        "color-ansi",
        "classic-ansi",
    ] {
        let body = match name {
            "zero" | "four" => LINE,
            "two" => "echo LINE-$n off -; echo SECOND ROW",
            _ => {
                r#"echo LINE-$n off -; printf '\033[31mSCARLET\033[0m '; printf 'abcdefghij%.0s' {1..13}"#
            }
        };
        let (cap, _) = launch(name, body, vec![wait_for("ready", "LINE-1 off -")]);
        let screen = cap.screen("ready");
        let case = &fixture["expected"]["cases"][name];
        for (i, s) in case["snapshots"][0]["rows"].as_object().unwrap() {
            let i = i.parse::<usize>().unwrap();
            if s.as_str().unwrap().contains("mode on") {
                continue;
            }
            assert_eq!(row(screen, i), s.as_str().unwrap(), "{name} row {i}");
            if s.as_str().unwrap().contains("SCARLET") {
                let styles = cell_styles(screen, i);
                assert_eq!(styles[6], if name.ends_with("-ansi") { "fg=1" } else { "" });
                assert_eq!(
                    styles[14],
                    if name.ends_with("-ansi") {
                        "fg=#999999"
                    } else {
                        ""
                    }
                );
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_vim_indicator_and_stdin() {
    for name in ["hidden", "vim", "shown"] {
        let (cap, calls) = launch(
            name,
            r#"echo "MODE-$n""#,
            vec![
                wait_for("insert", "MODE-1"),
                text("draft", "abc"),
                keys("esc", &["Escape"]),
                wait_for("normal", "MODE-2"),
                keys("v", &["v"]),
                wait_for("visual", "MODE-3"),
                keys("V", &["V"]),
                wait_for("lines", "MODE-4"),
            ],
        );
        for (i, (step, mode)) in [
            ("insert", "INSERT"),
            ("normal", "NORMAL"),
            ("visual", "VISUAL"),
            ("lines", "VISUAL LINE"),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(calls[i]["vim"], json!({"mode":mode}));
            let indicator = if name == "hidden" || *mode == "NORMAL" {
                String::new()
            } else {
                format!("-- {mode} -- ")
            };
            assert_eq!(
                row(cap.screen(step), 39),
                format!("  {indicator}⏸ manual mode on")
            );
        }
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_refresh_interval() {
    let (cap, _) = launch(
        "refresh",
        LINE,
        vec![
            wait_for("one", "LINE-1"),
            wait_for("two", "LINE-2"),
            wait_for("three", "LINE-3"),
        ],
    );
    let delta = cap.snapshot_time("three") - cap.snapshot_time("two");
    assert!((700..=1600).contains(&delta), "{delta} ms");
    let (_, calls) = launch(
        "invalid",
        LINE,
        vec![
            wait_for("ready", "LINE-1"),
            observe_text("second", "LINE-2", 1800),
        ],
    );
    assert_eq!(calls.len(), 1);
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_aborts_slow_command() {
    let (cap, calls) = launch(
        "cancel",
        r#"if test "$n" = 1; then sleep 5; touch stale; fi; echo LINE-$n off -"#,
        vec![
            wait_for("start", "manual mode on"),
            sleep("running", 1500),
            keys("change", &["Shift+Tab"]),
            wait_for("new", "LINE-2 off -"),
            sleep("end", 5000),
        ],
    );
    assert_eq!(calls.len(), 2);
    assert_eq!(row(cap.screen("end"), 38), "  LINE-2 off -");
}

#[test]
#[ignore = "pseudo-console lane"]
fn status_line_requires_trust_and_enabled_hooks() {
    for trusted in [true, false] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&if trusted { vec![ws.as_path()] } else { vec![] });
        probe.write_settings(&json!({"disableAllHooks":trusted,"statusLine":{"type":"command","command":"touch ran; echo RAN-MARKER"}}).to_string());
        let mut steps = vec![
            wait_for(
                "ready",
                if trusted {
                    "manual mode on"
                } else {
                    "Accessing workspace:"
                },
            ),
            observe_text("ran", "RAN-MARKER", 1500),
        ];
        if trusted {
            steps.extend(exit_by_ctrl_c_twice())
        } else {
            steps.extend([keys("reject", &["Esc"]), wait_exit("exit")])
        }
        probe.launch(&ws, (120, 40), &steps);
        assert!(!ws.join("ran").exists());
    }
}

/// Soi (chunk-apeq4vjx.js) trims each output line and drops the blank ones.
#[test]
fn status_line_output_lines_are_trimmed() {
    use ryuzi_engine::adapters::output::hooks;
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let output = hooks::status_line(
        r"printf '\n  first  \n\n   \n\tsecond\n\n'",
        &probe.dir("ws"),
        json!({}),
        None,
        (120, 40),
        &Interrupt::default(),
    );
    assert_eq!(output.as_deref(), Some("first\nsecond"));
}

#[test]
fn status_line_usage_windows_are_independent() {
    use ryuzi_engine::adapters::output::{hooks, plan::AccountUsage};
    use ryuzi_engine::application::retry::Interrupt;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    for (session, weekly) in [(false, false), (true, false), (false, true), (true, true)] {
        let account = AccountUsage::new("anthropic", "Home", true).with_row(&json!({
            "session":session.then(||json!({"used":14.86,"reset":4102444800_u64})),
            "weekly":weekly.then(||json!({"used":70.2,"reset":4102531200_u64})),
            "extra_usage":true
        }));
        let output = hooks::status_line(
            "cat",
            &ws,
            json!({}),
            Some(&account),
            (120, 40),
            &Interrupt::default(),
        )
        .unwrap();
        let input: Value = serde_json::from_str(&output).unwrap();
        let mut expected = json!({});
        if session {
            expected["rate_limits"]["five_hour"] =
                json!({"used_percentage":14.9,"resets_at":4102444800_u64});
        }
        if weekly {
            expected["rate_limits"]["seven_day"] =
                json!({"used_percentage":70.2,"resets_at":4102531200_u64});
        }
        assert_eq!(input, expected);
    }
}
