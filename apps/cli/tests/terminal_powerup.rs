//! /powerup in the fullscreen renderer, with the visible lessons of D18.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::shell::{
    exit_by_ctrl_c_twice, keys, row, substitute, text, wait_for, wait_gone, Probe, Step, PRODUCT,
    VERSION,
};

fn open() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("type", "/powerup"),
        keys("submit", &["Enter"]),
        wait_for("powerup", "Enter to view"),
    ]
}

fn close(steps: &mut Vec<Step>) {
    steps.push(keys("esc", &["Esc"]));
    steps.push(wait_for("closed", "Power-ups closed"));
    steps.extend(exit_by_ctrl_c_twice());
}

fn list(screen: &Json, step: &str) {
    let fx = common::fixture("terminal/powerup-120x40.json");
    let recorded = &fx["launches"][0]["steps"]
        .array()
        .iter()
        .find(|s| s["step"].str() == step)
        .unwrap()["rows"];
    let mut i = 23;
    for n in 22..40 {
        if n == 36 {
            continue;
        } // cross-device
        let text = recorded.get(&n.to_string()).map_or("", Json::str);
        let mut want = substitute(text, 120, "")
            .replace("{upperRuleFullWidth}", &"▔".repeat(120))
            .replace("{instructionFile}", "AGENTS.md")
            .replace("10/10", "9/9")
            .replace("/10 done", "/9 done");
        // The hints start three cells after the widest title (chunk-3vk0yzws.js It). The widest
        // visible titles take 22 cells with Ryuzi's name, one less than the recorded 23.
        let chars: Vec<char> = want.chars().collect();
        if matches!(chars.get(4), Some('◯' | '✔')) {
            let head: String = chars[..6].iter().collect();
            let rest: String = chars[6..].iter().collect();
            let (title, hint) = rest.split_once("   ").unwrap();
            want = format!("{head}{title:<25}{}", hint.trim_start());
        }
        assert_eq!(row(screen, i), want, "{step} row {i}");
        i += 1;
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn powerup_list_and_visible_lessons() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = open();
    steps.push(keys("interrupt", &["Ctrl+C"]));
    steps.push(keys("up-first", &["Up"]));
    steps.push(wait_for("last", "❯ ◯ Dial"));
    steps.push(keys("down-again", &["Down"]));
    steps.push(wait_for("first", "❯ ◯ Talk"));
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 10] {
        steps.push(keys(&format!("open-{n}"), &["Enter"]));
        steps.push(wait_for(&format!("lesson-{n}"), "Enter to mark done"));
        if n == 1 {
            steps.push(keys("up", &["Up"]));
            steps.push(keys("lesson-interrupt", &["Ctrl+C"]));
            steps.push(keys("back", &["Esc"]));
            steps.push(wait_for("back-list", "Enter to view"));
            steps.push(keys("again", &["Enter"]));
            steps.push(wait_for("demo", "◐ demo"));
        }
        steps.push(keys(&format!("mark-{n}"), &["Enter"]));
        steps.push(wait_for(&format!("l{n:02}-done"), "Enter to view"));
        steps.push(keys(&format!("down-{n}"), &["Down"]));
        steps.push(wait_gone(
            &format!("moved-{n}"),
            if n == 10 { "❯ ✔ Dial" } else { "❯ ✔" },
        ));
    }
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    for label in ["powerup", "interrupt", "first", "back-list"] {
        list(cap.screen(label), "powerup");
    }
    assert!(row(cap.screen("last"), 37).starts_with("  ❯ ◯ Dial"));
    for label in ["up", "lesson-interrupt"] {
        assert_eq!(row(cap.screen(label), 24), "  Talk to your codebase");
    }
    for n in [1, 2, 3, 4, 5, 6, 7, 8, 10] {
        let label = format!("l{n:02}-done");
        list(cap.screen(&label), &label);
        let lesson = cap.screen(&format!("lesson-{n}"))["rows"]
            .strings()
            .join("\n");
        assert!(!lesson.contains("Claude") && !lesson.contains("CLAUDE.md"));
        match n {
            3 => assert!(lesson.contains("/clear") && !lesson.contains("/branch")),
            5 => assert!(
                lesson.contains("Drop an AGENTS.md")
                    && lesson.contains("/memory")
                    && !lesson.contains("/init")
            ),
            6 => assert!(lesson.contains("ryuzi mcp add")),
            7 => assert!(
                lesson.contains(".ryuzi/skills/deploy/SKILL.md")
                    && !lesson.contains("/install-github-app")
            ),
            8 => assert!(
                lesson.contains("Subagents run in isolated context.")
                    && !lesson.contains("--worktree")
            ),
            10 => assert!(lesson.contains("Run /model to switch models.")),
            _ => {}
        }
    }
    list(cap.screen("moved-10"), "l10-down");
    let closed = cap.screen("closed")["rows"].strings().join("\n");
    assert!(closed.contains("❯ /powerup") && closed.contains("⎿  Power-ups closed"));
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        [
            "at-mentions",
            "modes",
            "undo",
            "background",
            "memory",
            "mcp",
            "automate",
            "subagents",
            "model-dial"
        ]
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane"]
fn powerup_practice_and_restart() {
    let fx = common::fixture("terminal/powerup-frames-120x40.json");
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = open();
    steps.extend([
        keys("next", &["Down"]),
        keys("view", &["Enter"]),
        wait_for("try", "◆ try it"),
    ]);
    for (i, mode) in [
        "accept edits on",
        "plan mode on",
        "auto mode on",
        "  default",
        "accept edits on",
    ]
    .iter()
    .enumerate()
    {
        steps.push(keys(&format!("practice-{i}"), &["Shift+Tab"]));
        steps.push(wait_for(&format!("shift-{}", i + 1), mode));
    }
    steps.extend([keys("mark", &["Enter"]), wait_for("marked", "❯ ✔ Steer")]);
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    for event in fx["practice"].array() {
        let label = event["step"].str();
        if label == "try" || label.starts_with("shift-") {
            for (i, want) in event["rows"].strings()[..5].iter().enumerate() {
                assert_eq!(row(cap.screen(label), 25 + i), *want, "{label}");
            }
        }
    }
    assert_eq!(
        probe.global_state()["powerupsUnlocked"],
        fx["partialPowerupsUnlocked"]
    );
    // Existing ids for hidden lessons neither inflate the total nor get discarded.
    probe.edit_global_state(|state| {
        let (_, ids) = state
            .iter_mut()
            .find(|(key, _)| key == "powerupsUnlocked")
            .unwrap();
        *ids = Json::parse(r#"["modes","cross-device"]"#);
    });
    let mut steps = open();
    steps.extend([
        keys("first", &["Enter"]),
        wait_for("demo", "◐ demo"),
        keys("mark", &["Enter"]),
        wait_for("marked", "2/9 done"),
    ]);
    close(&mut steps);
    let cap = probe.launch(&ws, (120, 40), &steps);
    assert_eq!(row(cap.screen("powerup"), 25), "  1/9 done");
    assert!(row(cap.screen("powerup"), 29).starts_with("  ❯ ◯ Talk"));
    assert!(row(cap.screen("powerup"), 30).starts_with("    ✔ Steer"));
    assert_eq!(
        probe.global_state()["powerupsUnlocked"].strings(),
        ["modes", "cross-device", "at-mentions"]
    );
    probe.assert_no_provider_request();
}
