//! Draft word motion through conhost, with Win32 input records and raw VT writes.
#![cfg(windows)]

mod common;

use common::shell::{exit_after_first_ctrl_c, inverse_runs, keys, raw, row, text, wait_for, Probe};

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn modified_arrows_move_by_word_in_both_renderers() {
    let fixture = common::fixture("terminal/composer-word-keys-120x40.json");
    let mut differences = Vec::new();
    for launch in fixture["launches"].array() {
        let renderer = launch["renderer"].str();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        if renderer == "classic" {
            probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
        }
        let mut steps = vec![
            wait_for("composer", "for shortcuts"),
            text("draft", fixture["draft"].str()),
        ];
        let mut expected = Vec::new();
        for step in launch["steps"].array() {
            let start = step["start"].str();
            let key = step["key"].str();
            let bytes = step.get("raw");
            let form = if bytes.is_some() { "vt" } else { "record" };
            for (i, column) in step["columns"].array().iter().enumerate() {
                let label = format!("{form}-{key}-{start}-{i}");
                steps.push(if i == 0 {
                    keys(&label, &[start])
                } else if let Some(bytes) = bytes {
                    raw(&label, bytes.str())
                } else {
                    keys(&label, &[key])
                });
                expected.push((label, column.integer() as usize));
            }
        }
        steps.push(keys("exit", &["Ctrl+C"]));
        steps.extend(exit_after_first_ctrl_c("exit"));
        let capture = probe.launch(&workspace, (120, 40), &steps);
        let y = launch["row"].integer() as usize;
        for (label, x) in expected {
            let screen = capture.screen(&label);
            assert_eq!(row(screen, y), launch["text"].str(), "{renderer} {label}");
            let cursor = inverse_runs(screen);
            if cursor != [(y, x, x + 1)] {
                differences.push(format!(
                    "{renderer} {label}: expected {y},{x}, got {cursor:?}"
                ));
            }
        }
        assert_eq!(capture.exit_code(), 0);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_chat_binding_takes_ctrl_left_before_word_motion() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    std::fs::write(
        probe.profile.join("keybindings.json"),
        r#"{"bindings":[{"context":"Chat","bindings":{"ctrl+left":"chat:stash"}}]}"#,
    )
    .unwrap();
    let mut steps = vec![
        wait_for("composer", "for shortcuts"),
        text("draft", "alpha beta"),
        keys("stash", &["Ctrl+Left"]),
        keys("restore", &["Ctrl+Left"]),
        keys("alt", &["Alt+Left"]),
        keys("exit", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_eq!(row(capture.screen("stash"), 37).trim_end(), "❯");
    assert_eq!(row(capture.screen("restore"), 37), "❯\u{a0}alpha beta");
    assert_eq!(inverse_runs(capture.screen("alt")), [(37, 8, 9)]);
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn word_motion_and_deletion_with_modifiers() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let draft = "alpha beta gamma delta";
    let cases = [
        ("End", "Ctrl+Shift+Left", draft, 19),
        ("End", "Alt+Shift+Left", draft, 19),
        ("Home", "Ctrl+Shift+Right", draft, 7),
        ("Home", "Alt+Shift+Right", draft, 7),
        ("End", "Alt+b", draft, 19),
        ("Home", "Alt+f", draft, 7),
        ("Home", "Ctrl+Delete", "lpha beta gamma delta", 2),
        ("Home", "Alt+Delete", "", 2),
        ("Home", "Alt+d", " beta gamma delta", 2),
        ("End", "Ctrl+Backspace", "alpha beta gamma", 19),
        ("End", "Alt+Backspace", "alpha beta gamma", 19),
    ];
    let mut steps = vec![wait_for("composer", "for shortcuts"), text("draft", draft)];
    for (start, key, after, _) in cases {
        steps.push(keys(&format!("before-{key}"), &[start]));
        steps.push(keys(key, &[key]));
        if after != draft {
            steps.push(keys(&format!("clear-{key}"), &["Ctrl+C"]));
            steps.push(text(&format!("type-{key}"), draft));
        }
    }
    steps.push(keys("exit", &["Ctrl+C"]));
    steps.extend(exit_after_first_ctrl_c("exit"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    let mut differences = Vec::new();
    for (_, key, after, x) in cases {
        let screen = capture.screen(key);
        let shown = row(screen, 37);
        let cursor = inverse_runs(screen);
        if shown != format!("❯\u{a0}{after}") || cursor != [(37, x, x + 1)] {
            differences.push(format!(
                "{key}: {shown:?} at {cursor:?}, expected {after:?} at {x}"
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert_eq!(capture.exit_code(), 0);
}
