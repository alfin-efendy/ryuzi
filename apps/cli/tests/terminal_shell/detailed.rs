use super::*;
use common::shell::{exit_by_ctrl_c_twice, inverse_cells, wait_gone, Capture};
use serde_json::{json, Value};

const MODEL: &str = "claude-opus-5-5";
const DETAIL: &str = "Showing detailed transcript";

fn launch(settings: Value, global: Value, tool: &str, mut end: Vec<Step>) -> Capture {
    let (tool, command) = if tool == "long" {
        ("Bash", "seq 1 600")
    } else {
        (tool, "seq 1 12")
    };
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&settings.to_string());
    probe.edit_global_state(|state| {
        for (key, value) in global.as_object().unwrap() {
            state.push((key.clone(), Json::parse(&value.to_string())));
        }
    });
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    let mut queue = Vec::new();
    if !tool.is_empty() {
        let input = if tool == "Read" {
            let file = ws.join("sample.txt");
            fs::write(&file, "sample\n".repeat(12)).unwrap();
            json!({"file_path":file})
        } else {
            json!({"command":command,"description":"Print numbers"})
        };
        queue.push(tool_use_script(
            "msg_tool",
            "toolu_one",
            tool,
            &input.to_string(),
        ));
    }
    queue.extend([
        text_script("msg_one", "TS-ONE-DONE"),
        text_script("msg_two", "TS-TWO-DONE"),
    ]);
    for (i, script) in queue.iter().enumerate() {
        let path = root.join(format!("queue-{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text(
            "prompt",
            if tool.is_empty() {
                "Say hi."
            } else {
                "Read sample.txt."
            },
        ),
        keys("send", &["Enter"]),
        wait_for("first", "TS-ONE-DONE"),
        text("more", "Say more."),
        keys("send2", &["Enter"]),
        wait_for("main", "TS-TWO-DONE"),
    ];
    if !tool.is_empty() {
        steps.extend([
            text("draft", "test draft"),
            wait_for("typed", "test draft"),
            keys("left", &["Left"]),
        ]);
    }
    steps.extend([keys("open", &["Ctrl+O"]), wait_for("detail", DETAIL)]);
    steps.append(&mut end);
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    cap
}

fn rows(cap: &Capture, label: &str) -> Vec<String> {
    (0..40).map(|i| row(cap.screen(label), i)).collect()
}

fn stamps(settings: Value, global: Value, expected: &Json) {
    let mut steps = vec![keys("close", &["Ctrl+O"]), wait_gone("afterClose", DETAIL)];
    let config = global.get("showMessageTimestamps").is_some();
    if config {
        steps.extend([
            text("command", "/config"),
            wait_for("menu", "Open settings"),
            keys("config", &["Enter"]),
        ]);
    }
    let cap = launch(settings, global, "", steps);
    if config {
        assert!(!rows(&cap, "config")
            .iter()
            .any(|r| r.contains("Show message timestamps")));
    }
    for name in ["main", "afterClose"] {
        let screen = rows(&cap, name);
        for (i, r) in screen.iter().enumerate() {
            if r.starts_with("● TS-") {
                assert!(screen[i - 1].is_empty(), "{name}: {screen:?}");
            }
        }
        assert_eq!(screen.iter().filter(|r| r.starts_with("● TS-")).count(), 2);
    }
    let detail = rows(&cap, "detail");
    let pattern = expected["stamp"]["pattern"]
        .str()
        .replace("{hh12}", "(0[1-9]|1[0-2])")
        .replace("{AMPM}", "(AM|PM)")
        .replace("{YYYY}", "[0-9]{4}");
    let pattern = regex::Regex::new(r"\{[a-zA-Z]+\}")
        .unwrap()
        .replace_all(&pattern, "[0-9]{2}");
    let stamp = regex::Regex::new(&format!("^{pattern} {MODEL}$")).unwrap();
    for (index, reply) in expected["stampRows"]
        .array()
        .iter()
        .zip(["TS-ONE-DONE", "TS-TWO-DONE"])
    {
        let prompt = detail.iter().position(|r| r == "❯ Say hi.").unwrap();
        let start = expected["stampRows"][0].integer() as usize - 2;
        let i = prompt + index.integer() as usize - start;

        assert!(stamp.is_match(detail[i].trim()), "{detail:?}");
        assert_eq!(detail[i + 1], format!("● {reply}"), "{detail:?}");
        assert_eq!(
            detail[i].len(),
            expected["stamp"]["rightEdgeColumn"].integer() as usize + 1
        );
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn reply_times() {
    let fixture = common::fixture("terminal/message-timestamps-120x40.json");
    for variant in fixture["variants"].array() {
        stamps(
            serde_json::from_str(&variant["userSettings"].to_text()).unwrap(),
            json!({}),
            &variant["detailedTranscript"],
        );
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn global_timestamps() {
    let fixture = common::fixture("terminal/message-timestamps-120x40.json");
    let recording = common::fixture("terminal/detailed-transcript-120x40.json");
    for variant in recording["matrix"]
        .array()
        .iter()
        .filter(|v| v["steps"].str() == "timestamp")
    {
        assert_eq!(
            variant["rows"]["filter"]["7"].str(),
            r#"  No settings match "timestamp""#
        );
        stamps(
            json!({"theme":"auto"}),
            serde_json::from_str(&variant["globalState"].to_text()).unwrap(),
            &fixture["variants"][0]["detailedTranscript"],
        );
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn tool_rows() {
    let fixture = common::fixture("terminal/detailed-transcript-120x40.json");
    for variant in fixture["matrix"].array() {
        let run = variant["run"].str();
        if variant["tool"].str().is_empty() {
            continue;
        }
        let mut settings: Value = serde_json::from_str(&variant["settings"].to_text()).unwrap();
        settings["permissions"] = json!({"allow":["Bash"]});
        let global = serde_json::from_str(&variant["globalState"].to_text()).unwrap();
        let cap = launch(
            settings,
            global,
            if run.contains("/long/") {
                "long"
            } else {
                variant["tool"].str()
            },
            vec![keys("esc", &["Escape"]), wait_for("back", "test draft")],
        );
        for label in ["main", "detail"] {
            let screen = rows(&cap, label);
            let Json::Object(expected) = &variant["rows"][label] else {
                panic!()
            };
            let result = |r: &str| {
                r.starts_with("● Read(")
                    || r.starts_with("● Bash(")
                    || r.starts_with("  Read ")
                    || r.starts_with("  Ran ")
                    || r.starts_with("  ⎿")
                    || r.starts_with("     …")
                    || r.trim().parse::<usize>().is_ok()
            };
            let normalize = |r: &str| {
                if r.starts_with("● Read(") && r.ends_with(r"\ws\sample.txt)") {
                    "● Read(<run>\\ws\\sample.txt)".to_owned()
                } else {
                    r.to_owned()
                }
            };
            let actual: Vec<_> = screen
                .iter()
                .filter(|r| result(r))
                .map(|r| normalize(r))
                .collect();
            let want: Vec<_> = expected
                .iter()
                .map(|(_, r)| r.str())
                .filter(|r| result(r))
                .collect();
            assert_eq!(actual, want, "{run} {label} {screen:?}");
        }
    }
}
#[test]
#[ignore = "pseudo-console lane"]
fn classic_toggle() {
    let mut steps = vec![keys("once", &["Ctrl+E"]), keys("twice", &["Ctrl+E"])];
    for (key, label) in [("Escape", "esc"), ("q", "quit"), ("Ctrl+C", "cancel")] {
        if key != "Escape" {
            steps.extend([
                keys(&format!("open-{label}"), &["Ctrl+O"]),
                wait_for(&format!("in-{label}"), DETAIL),
            ]);
        }
        steps.extend([keys(key, &[key]), wait_for(label, "test draft")]);
    }
    steps.push(sleep("exit-window", 1000));
    let cap = launch(
        json!({"theme":"auto","tui":"default","permissions":{"allow":["Bash"]}}),
        json!({}),
        "Bash",
        steps,
    );
    for label in ["esc", "quit", "cancel"] {
        let screen = cap.screen(label);
        assert_eq!(
            inverse_cells(screen)
                .iter()
                .map(|p| p.1)
                .collect::<Vec<_>>(),
            [11],
            "{label}"
        );
    }
    assert!(rows(&cap, "once")
        .iter()
        .any(|r| r.contains("ctrl+e to collapse")));
    assert_eq!(rows(&cap, "twice"), rows(&cap, "detail"));
}
