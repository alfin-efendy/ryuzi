//! Recorded /effort keys through the shell, with the Active Model's own levels.
use super::*;
use crate::adapters::output::catalog::Effort;
use serde_json::{json, Value};

const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn panel<'a>(boot: &'a mut Boot, levels: &[&str], default: &str) -> Shell<'a> {
    let mut chat = chat(&[anthropic().shared()]);
    chat.login("anthropic").unwrap();
    let config = json!({"modelSettings": {"anthropic::anthropic-default": {
        "effortLevels": levels, "defaultEffort": default
    }}});
    shell(
        boot,
        talk(chat).0.with_effort(Effort::from_settings(&config)),
    )
}

fn fixture(name: &str) -> Value {
    let path = format!("../../tests/fixtures/selection/effort-{name}-120x40.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn check(shell: &Shell, level: &str) {
    let panel = &fixture("command")["panel"];
    let (rows, first, marker) = if level == "max" {
        (&panel["atMax"], 30, 34)
    } else {
        (&panel["rows"], 31, 35)
    };
    let screen = shell.screen();
    for i in first..40 {
        let row = if i == marker {
            &panel["sliderRows"][level]
        } else {
            &rows[i.to_string()]
        };
        assert_eq!(
            screen[i],
            row.as_str()
                .unwrap()
                .replace("{overlineFullWidth}", &"▔".repeat(WIDTH))
        );
    }
}

fn keys(shell: &mut Shell, step: &Value) {
    let input = &step["input"];
    if let Some(text) = input["text"].as_str() {
        for c in text.chars() {
            shell.key(Key::Char(c));
        }
    }
    let sequence = input["keys"]
        .as_array()
        .or_else(|| input["then"].as_array());
    for key in sequence.into_iter().flatten() {
        shell.key(match key.as_str().unwrap() {
            "Right" => Key::Right,
            "Left" => Key::Left,
            "Tab" => Key::Tab,
            "s" => Key::Char('s'),
            "Enter" => Key::Enter,
            "Esc" => Key::Esc,
            other => panic!("unexpected key {other}"),
        });
    }
}

fn cancelled(shell: &Shell, rows: &Value, first: usize) {
    assert!(!shell.conversation.modal());
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/effort", "Cancelled"))
    );
    let screen = shell.screen();
    for i in first..=first + 1 {
        let row = rows[i.to_string()].as_str().unwrap();
        assert!(
            screen.iter().any(|s| s.replace('\u{a0}', " ") == row),
            "{row}"
        );
    }
    assert_eq!(screen[35], "");
}

#[test]
fn arrows_clamp_max_shrinks_and_escape_discards() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &LEVELS, "medium");
    let steps = &fixture("command")["cases"][0]["steps"];
    for (i, level) in [1, 2, 3, 4, 4, 3, 2, 1, 0, 0].into_iter().enumerate() {
        keys(&mut shell, &steps[i]);
        check(&shell, LEVELS[level]);
    }
    keys(&mut shell, &steps[10]);
    cancelled(&shell, &steps[10]["rows"], 10);
    keys(&mut shell, &steps[11]);
    check(&shell, "medium");
}

#[test]
fn enter_applies_high_and_auto_restores_the_default() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &LEVELS, "medium");
    let steps = &fixture("command")["cases"][0]["steps"];
    keys(&mut shell, &steps[11]);
    keys(&mut shell, &steps[12]);
    check(&shell, "high");
    keys(&mut shell, &steps[13]);
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/effort",
            "Set effort level to high (saved as your default for new sessions): Comprehensive implementation with extensive testing and documentation"
        ))
    );
    assert_eq!(shell.screen()[35], format!("{:>118}", "● high · /effort"));
    for (i, level) in [(15, "high"), (16, "medium"), (17, "low")] {
        keys(&mut shell, &steps[i]);
        check(&shell, level);
    }
    keys(&mut shell, &steps[18]);
    assert!(!shell.conversation.modal());
    assert!(shell
        .screen()
        .iter()
        .any(|s| s.contains("low (this session only)")));
    for i in 19..=22 {
        keys(&mut shell, &steps[i]);
    }
    check(&shell, "medium");
    keys(&mut shell, &steps[23]);
    cancelled(&shell, &steps[23]["rows"], 33);
}

#[test]
fn max_reopens_with_warning_and_tab_explains_workflow_availability() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &LEVELS, "medium");
    let steps = &fixture("command")["cases"][1]["steps"];
    keys(&mut shell, &steps[0]);
    keys(&mut shell, &steps[1]);
    check(&shell, "max");
    keys(&mut shell, &steps[2]);
    assert_eq!(shell.screen()[35], format!("{:>118}", "◈ max · /effort"));
    for i in 3..=5 {
        keys(&mut shell, &steps[i]);
        if i == 4 {
            assert!(shell
                .screen()
                .iter()
                .any(|s| s.contains("dynamic workflows")));
        } else {
            check(&shell, "max");
        }
    }
    keys(&mut shell, &steps[6]);
    cancelled(&shell, &steps[6]["rows"], 14);
}

#[test]
fn ultracode_is_unavailable_and_s_accepts_max() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &LEVELS, "medium");
    let steps = &fixture("levels-and-ultracode")["cases"][1]["steps"];
    for i in 0..=2 {
        keys(&mut shell, &steps[i]);
        if i == 1 {
            assert!(shell
                .screen()
                .iter()
                .any(|s| s.contains("dynamic workflows")));
        } else {
            check(&shell, "medium");
        }
    }
    for key in [Key::Up, Key::Down, Key::Char('a')] {
        shell.key(key);
        check(&shell, "medium");
    }
    keys(&mut shell, &steps[3]);
    cancelled(&shell, &steps[3]["rows"], 10);
    keys(&mut shell, &steps[4]);
    check(&shell, "max");
    keys(&mut shell, &steps[5]);
    assert!(!shell.conversation.modal());
    assert!(shell.screen()[2].contains("with max effort"));
    shell.enter("/effort ultracode on");
    assert!(shell
        .screen()
        .iter()
        .any(|s| s.contains("dynamic workflows")));
}

#[test]
fn dialog_cancellation_keeps_effort_until_the_second_press() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &LEVELS, "medium");
    let steps = &fixture("levels-and-ultracode")["cases"][1]["steps"];
    keys(&mut shell, &steps[0]);
    check(&shell, "medium");
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
    shell.key(Key::CtrlC);
    assert!(!shell
        .screen()
        .iter()
        .any(|row| row.trim_end() == "  Effort"));
    assert!(shell.screen().iter().any(|row| row.contains("Cancelled")));
}
#[test]
fn unsupported_xhigh_is_absent_and_high_stays_selected() {
    let mut boot = Boot::default();
    let mut shell = panel(&mut boot, &["low", "medium", "high", "max"], "high");
    let steps = &fixture("save-unsupported-level")["cases"][1]["steps"];
    keys(&mut shell, &steps[1]);
    keys(&mut shell, &steps[2]);
    let screen = shell.screen();
    assert_eq!(screen[33], steps[2]["rows"]["33"].as_str().unwrap());
    assert_eq!(
        screen[35],
        steps[2]["rows"]["35"]
            .as_str()
            .unwrap()
            .replace("{pad39}", &" ".repeat(39))
    );
    assert_eq!(
        screen[37].split_whitespace().collect::<Vec<_>>(),
        ["low", "medium", "high", "max"]
    );
    assert_eq!(
        screen[36].chars().position(|c| c == '▲'),
        Some(screen[37].find("high").unwrap() + 1)
    );
    keys(&mut shell, &steps[3]);
    cancelled(&shell, &steps[3]["rows"], 14);
}
