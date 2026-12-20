use super::*;
use common::shell::{exit_by_ctrl_c_twice, wait_gone, Capture};
use serde_json::json;
use std::path::Path;

fn setup(name: &str) -> (Probe, Json) {
    let case = common::fixture("terminal/focus-view-120x40.json")["cases"][name].clone();
    let probe = Probe::new();
    probe.seed_profile(&[&probe.dir("ws")]);
    probe.write_settings(&case["settings"].to_text());
    if case["initialBriefTranscript"] == Json::Bool(true) {
        probe.edit_global_state(|state| state.push(("briefTranscript".into(), Json::Bool(true))));
    }
    (probe, case)
}

fn toggle(label: &str, expected: &str) -> Vec<Step> {
    vec![
        text(&format!("type-{label}"), "/focus"),
        keys(&format!("enter-{label}"), &["Enter"]),
        wait_for(label, expected),
    ]
}

fn screen(cap: &Capture, label: &str) -> String {
    (0..40)
        .map(|i| row(cap.screen(label), i))
        .collect::<Vec<_>>()
        .join("\n")
}

fn classic(name: &str) {
    let (probe, case) = setup(name);
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(toggle("toggle", "RYUZI_NO_FLICKER=1"));
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch(&probe.dir("ws"), SIZE, &steps);
    let rows = screen(&cap, "toggle");
    let Json::Object(recorded) = &case["launches"][0][2]["rows"] else {
        unreachable!()
    };
    // The comparator draws one message wrapped at the width (chunk-apeq4vjx.js, `focus`), so
    // the identity substitutions are made in the message before it is wrapped again.
    let message = recorded
        .iter()
        .map(|(_, value)| value.str())
        .skip_while(|row| *row != "❯ /focus")
        .skip(1)
        .map(|row| row[row.find(|c: char| c.is_alphabetic()).unwrap()..].to_owned())
        .collect::<Vec<_>>()
        .join(" ")
        .replace("Claude Code", PRODUCT)
        .replace("CLAUDE_CODE_", "RYUZI_");
    let mut expected = vec!["❯ /focus".to_owned()];
    for word in message.split(' ') {
        let first = expected.len() == 1;
        match expected.last_mut() {
            Some(last) if !first && last.chars().count() + 1 + word.chars().count() <= SIZE.0 => {
                last.push(' ');
                last.push_str(word);
            }
            _ => expected.push(format!(
                "{}{word}",
                if first { "  ⎿ \u{a0}" } else { "     " }
            )),
        }
    }
    let rows: Vec<&str> = rows.lines().collect();
    let at = rows.iter().position(|row| *row == "❯ /focus").unwrap();
    assert_eq!(rows[at..at + expected.len()], expected, "{name}: {rows:#?}");
    assert_eq!(
        probe
            .global_state()
            .get("briefTranscript")
            .unwrap_or(&Json::Null),
        &case["briefTranscript"]
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_refuses() {
    classic("classic");
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_clears_saved_focus() {
    classic("classic-saved");
}

#[test]
#[ignore = "pseudo-console lane"]
fn classic_settings_advice() {
    classic("classic-focus");
    classic("both");
}

fn writes(probe: &Probe, mixed: bool, steps: Vec<Step>) -> Capture {
    let ws = probe.dir("ws");
    let write = |n: usize, content: &str| {
        tool_use_script(
            &format!("msg_write{n}"),
            &format!("toolu_write{n}"),
            "Write",
            &json!({"file_path": ws.join(format!("out{n}.txt")), "content": content}).to_string(),
        )
    };
    let mut scripts = if mixed {
        let edit = json!({
            "file_path": ws.join("out1.txt"),
            "old_string": "first",
            "new_string": "updated",
        });
        vec![
            write(1, "first"),
            write(2, "second"),
            text_script("msg_one", "DONE-1"),
            tool_use_script("msg_edit", "toolu_edit", "Edit", &edit.to_string()),
        ]
    } else {
        vec![
            write(1, "secret row\n"),
            text_script("msg_one", "DONE-1"),
            write(2, "secret row\n"),
        ]
    };
    scripts.push(text_script("msg_two", "DONE-2"));
    scripted(probe, &scripts, steps)
}

/// Launches in the workspace with the mock Provider answering each request with the next script.
fn scripted(probe: &Probe, scripts: &[String], mut steps: Vec<Step>) -> Capture {
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("queue-{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch_with(
        &[],
        &probe.dir("ws"),
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.into()),
        ],
    )
}

fn turn(n: usize) -> Vec<Step> {
    vec![
        text(&format!("prompt{n}"), &format!("Write file {n}")),
        keys(&format!("send{n}"), &["Enter"]),
        wait_for(&format!("turn{n}"), &format!("DONE-{n}")),
    ]
}

fn first() -> Vec<Step> {
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(turn(1));
    steps
}

#[test]
#[ignore = "pseudo-console lane"]
fn write_round_trip() {
    let (probe, _) = setup("round");
    let mut steps = first();
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(turn(2));
    steps.extend([
        keys("open", &["Ctrl+O"]),
        wait_for("detail", "Showing detailed transcript"),
        keys("close", &["Ctrl+O"]),
        wait_gone("back", "Showing detailed transcript"),
    ]);
    steps.extend(toggle("off", "Focus view disabled"));
    let cap = writes(&probe, false, steps);
    assert!(screen(&cap, "turn1").contains("● Write(out1.txt)"));
    for label in ["on", "turn2", "back"] {
        let rows = screen(&cap, label);
        let count = if label == "on" { 1 } else { 2 };
        assert_eq!(rows.matches("  Edited 1 file +2").count(), count, "{rows}");
        assert_eq!(
            rows.matches("1 message hidden (/focus to show)").count(),
            count,
            "{rows}"
        );
        assert!(!rows.contains("secret row"));
        for n in 1..=count {
            assert!(rows.contains(&format!("❯ Write file {n}")));
            assert!(rows.contains(&format!("● DONE-{n}")));
        }
    }
    for label in ["detail", "off"] {
        let rows = screen(&cap, label);
        assert_eq!(rows.matches("secret row").count(), 2, "{rows}");
        assert!(!rows.contains("message hidden"));
    }
    assert!(screen(&cap, "detail").contains(&format!(
        "● Write({})",
        probe.dir("ws").join("out1.txt").display()
    )));
    assert!(probe.global_state().get("briefTranscript").is_none());
}

#[test]
#[ignore = "pseudo-console lane"]
fn mixed_changes() {
    let (probe, _) = setup("mixed");
    let mut steps = first();
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(turn(2));
    let cap = writes(&probe, true, steps);
    let rows = screen(&cap, "turn2");
    for expected in [
        "Edited 2 files +2",
        "3 messages hidden (/focus to show)",
        "Edited 1 file +1 -1",
    ] {
        assert!(rows.contains(expected), "{rows}");
    }
}

fn disable(probe: &Probe) {
    let mut steps = first();
    steps.extend(toggle("off", "Focus view disabled"));
    let cap = writes(probe, false, steps);
    assert!(screen(&cap, "turn1").contains("Edited 1 file +2"));
    assert!(screen(&cap, "off").contains("● Write(out1.txt)"));
    assert!(probe.global_state().get("briefTranscript").is_none());
}

#[test]
#[ignore = "pseudo-console lane"]
fn configured_focus() {
    let (probe, _) = setup("setting");
    disable(&probe);
}

#[test]
#[ignore = "pseudo-console lane"]
fn saved_focus() {
    let (probe, _) = setup("write");
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(toggle("on", "Focus view enabled"));
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch(&probe.dir("ws"), SIZE, &steps);
    assert_eq!(
        probe.global_state().get("briefTranscript"),
        Some(&Json::Bool(true))
    );
    disable(&probe);
}

/// Read and Bash keep their summary rows in focus view and hide no message: `case` starts in
/// focus view and /focus turns it off (configured), or starts without it and /focus turns it on
/// (bash). `input` makes the call's input in the workspace.
fn keeps_summary(case: &str, tool: &str, input: impl Fn(&Path) -> Json, summary: &str) {
    let (probe, recorded) = setup(case);
    let scripts = [
        tool_use_script(
            "msg_tool",
            "toolu_tool",
            tool,
            &input(&probe.dir("ws")).to_text(),
        ),
        text_script("msg_one", "DONE-1"),
    ];
    let result = recorded["launches"][0][2]["rows"]["19"].str().to_owned();
    let mut steps = first();
    steps.extend(toggle("toggle", result.trim_start_matches("  ⎿ \u{a0}")));
    let cap = scripted(&probe, &scripts, steps);
    for label in ["turn1", "toggle"] {
        let rows = screen(&cap, label);
        assert!(rows.contains(&format!("\n  {summary}\n")), "{rows}");
        assert!(rows.contains("● DONE-1"), "{rows}");
        assert!(!rows.contains("hidden"), "{rows}");
    }
    assert!(screen(&cap, "toggle").contains(&result), "{result}");
    assert_eq!(
        probe
            .global_state()
            .get("briefTranscript")
            .unwrap_or(&Json::Null),
        &recorded["briefTranscript"]
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn reads_keep_their_summary() {
    let read = |ws: &Path| {
        let file = ws.join("sample.txt");
        fs::write(&file, "hidden result\n").unwrap();
        Json::parse(&json!({"file_path": file}).to_string())
    };
    keeps_summary("configured", "Read", read, "Read 1 file");
}

#[test]
#[ignore = "pseudo-console lane"]
fn shell_commands_keep_their_summary() {
    let bash = |_: &Path| Json::parse(r#"{"command":"seq 1 12","description":"Print numbers"}"#);
    keeps_summary("bash", "Bash", bash, "Ran 1 shell command");
}
