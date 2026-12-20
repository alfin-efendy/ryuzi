use super::*;
use common::shell::{exit_by_ctrl_c_twice, wait_gone, Capture};
use serde_json::json;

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
    for (_, value) in recorded.iter().skip_while(|(_, v)| v.str() != "❯ /focus") {
        let expected = value
            .str()
            .replace("Claude Code", PRODUCT)
            .replace("CLAUDE_CODE_", "RYUZI_");
        assert!(
            rows.lines().any(|r| r == expected),
            "{name}: {expected:?} in {rows}"
        );
    }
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

fn writes(probe: &Probe, mixed: bool, mut steps: Vec<Step>) -> Capture {
    let ws = probe.dir("ws");
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    let write = |n: usize, content: &str| {
        tool_use_script(
            &format!("msg_write{n}"),
            &format!("toolu_write{n}"),
            "Write",
            &json!({"file_path":ws.join(format!("out{n}.txt")),"content":content}).to_string(),
        )
    };
    let mut scripts = if mixed {
        vec![write(1,"first"),write(2,"second"),text_script("msg_one","DONE-1"),tool_use_script("msg_edit","toolu_edit","Edit",&json!({"file_path":ws.join("out1.txt"),"old_string":"first","new_string":"updated"}).to_string())]
    } else {
        vec![
            write(1, "secret row\n"),
            text_script("msg_one", "DONE-1"),
            write(2, "secret row\n"),
        ]
    };
    scripts.push(text_script("msg_two", "DONE-2"));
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
        &ws,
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
