//! A `--plugin-dir` plugin's commands and skills in the command menu on a Windows pseudo console
//! (P28, seam S2), driven through `tools/conpty-capture` and checked against
//! fixtures/extensions/plugin-dir-120x40.json after Ryuzi's identity substitutions (ADR 0046:
//! `.ryuzi-plugin/` for `.claude-plugin/`).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::shell::{assert_rows, keys, text, wait_exit, wait_for, Probe, Step, PRODUCT, VERSION};

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// A menu entry's row: the marker, the label padded to `column`, the description.
fn entry(selected: bool, label: &str, description: &str, column: usize) -> String {
    let marker = if selected { "  ❯ " } else { "    " };
    let pad = column - 4 - label.chars().count();
    format!("{marker}{label}{}{description}", " ".repeat(pad))
}

/// Writes the plugin of plugin-dir-print.json's `contributions` into `dir`, under Ryuzi's names.
fn write_plugin(dir: &Path, invalid: bool) {
    let fixture = common::fixture("extensions/plugin-dir-print.json");
    let Json::Object(files) = &fixture["contributions"]["valid"] else {
        panic!("no valid contributions")
    };
    for (name, content) in files {
        let relative = name
            .strip_prefix("c10-plugin/")
            .unwrap()
            .replace(".claude-plugin", ".ryuzi-plugin");
        let content = match relative.as_str() {
            "hooks/c10-hook.sh" => "#!/bin/sh\n".to_owned(),
            ".ryuzi-plugin/plugin.json" if invalid => fixture["contributions"]["invalidManifest"]
                ["c10-plugin/.claude-plugin/plugin.json"]
                .str()
                .to_owned(),
            _ => content
                .str()
                .replace("CLAUDE_PLUGIN_ROOT", "RYUZI_PLUGIN_ROOT"),
        };
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// The rows a launch's step shows, from the fixture, for the menu rows only: the composer, its
/// footer and the timed row 35 under a panel are Ryuzi's own (ADR 0025's footer).
fn menu_rows(step: &Json, rows: &[usize]) -> Vec<(usize, String)> {
    rows.iter()
        .map(|row| {
            (
                *row,
                step["rows"][row.to_string().as_str()].str().to_owned(),
            )
        })
        .collect()
}

/// fixtures/extensions/plugin-dir-120x40.json (evidence 9375433b-0a6a-4064-828c-7fec6197e08a,
/// re-measured in ed9ad429-e7b5-4c3a-80ab-1296b7811a1e), the menu steps of both launches: the
/// plugin's command and skill under '/c10', described '(c10-plugin) …', the skill's long label
/// cut from the left; Down moves to the skill; '/' still opens on the built-ins, at the column the
/// plugin's longest name sets. With an invalid manifest nothing of the plugin is listed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plugin_dir_commands_and_skills_in_the_menu() {
    let fixture = common::fixture("extensions/plugin-dir-120x40.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    write_plugin(&workspace.join("c10-plugin"), false);
    let steps = [
        composer(),
        text("c10", "/c10"),
        keys("down", &["Down"]),
        keys("esc", &["Esc"]),
        keys("cleared", &["Backspace"; 4]),
        text("slash", "/"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let args = ["--plugin-dir", "./c10-plugin"];
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &[]);
    let valid = &fixture["launches"][0]["steps"];
    assert_rows(
        capture.screen("c10"),
        &menu_rows(&valid[0], &[34, 35]),
        "/c10",
    );
    assert_rows(
        capture.screen("down"),
        &menu_rows(&valid[1], &[34, 35]),
        "down",
    );
    assert_rows(
        capture.screen("slash"),
        &menu_rows(&valid[3], &[31, 32, 33, 34, 35]),
        "/",
    );
    assert_eq!(capture.exit_code(), 0);

    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    write_plugin(&workspace.join("c10-plugin"), true);
    let steps = [
        composer(),
        text("slash", "/"),
        keys("cleared", &["Backspace"]),
        text("c10", "/c10"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &[]);
    let invalid = &fixture["launches"][1]["steps"];
    // Ryuzi's own longest built-in name sets the column (23), not the comparator's 25-cell one.
    assert_rows(
        capture.screen("slash"),
        &[(31, entry(true, "/add-dir", "Add a working directory", 23))],
        "/ after an invalid manifest",
    );
    assert_rows(
        capture.screen("c10"),
        &menu_rows(&invalid[1], &[35]),
        "/c10 after an invalid manifest",
    );
    assert_eq!(capture.exit_code(), 0);
}
