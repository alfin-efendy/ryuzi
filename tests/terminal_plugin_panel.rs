//! /plugin at 120x40 with empty and populated profiles.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::plugin::write_market;
use common::shell::{
    assert_screen, keys, row, substitute, text, tree, wait_exit, wait_for, Probe, LOGO, PRODUCT,
    VERSION,
};

const SYSTEM_PATH: &str = r"C:\Windows\System32;C:\Windows";

/// plugin-panel-offline-120x40.json inherits plugin-dir's header. The only
/// substitutions to the two fixtures are listed below, by zero-based row.
fn expected(step: usize, header: &Json, panel: &Json) -> Vec<(usize, String)> {
    let mut rows: Vec<_> = (0..40)
        .map(|i| {
            let source = if i <= 8 { header } else { panel };
            let raw = source.get(&i.to_string()).map_or("", Json::str);
            substitute(raw, 120, "").replace("{overlineFullWidth}", &"▔".repeat(120))
        })
        .collect();

    // ADR 0003 identity. This launch has no model or billing label.
    rows[1] = rows[1]
        .replace(" ▐▛███▛█  ", LOGO[0])
        .replace("Claude Code v2.1.337", &format!("{PRODUCT} v{VERSION}"));
    rows[2] = rows[2]
        .replace("▝▜██████▀ ", LOGO[1])
        .replace(" Opus 5.5 · API Usage Billing", "");
    rows[3] = rows[3].replace(" ▝▝   ▝▝  ", LOGO[2]);
    // No auto-mode notice or timed auto-mode footer (ADR 0025).
    for i in [5, 6, 7, 8] {
        rows[i].clear();
    }
    match step {
        0 => {
            // The menu lacks /plugin-authoring and /doctor. Its two remaining
            // entries end at row 35 and descriptions start in column 23.
            rows[39] = common::shell::DRAFT_FOOTER.into();
            for i in [32, 34, 35] {
                rows[i].clear();
            }
            rows[34] = std::mem::take(&mut rows[31]).replace(
                "           Manage Claude Code",
                &format!("  Manage {PRODUCT}"),
            );
            rows[35] =
                std::mem::take(&mut rows[33]).replace("             Activate", "    Activate");
        }
        1 | 6 => {
            // ADR 0046 omits the hosted directory warning.
            rows[33].clear();
            rows[34].clear();
            rows[37] = rows[37].replace("Claude Code", PRODUCT);
        }
        2 => {
            // No bundled catalog. Only tab switching and close work.
            rows[37].clear();
            rows[39] = rows[39]
                .replace("↑ to navigate · ", "")
                .replace("/ to search · Enter to select · ", "");
        }
        3 => {
            // ADR 0046 and the orchestrator's empty catalog decision. Replace
            // search with one message, remove just the headings and entries.
            rows[17] = "  Ryuzi has no built-in plugins.".into();
            for i in [19, 20, 21, 22, 23, 24, 26, 27, 28, 30, 31, 33, 34, 36, 37] {
                rows[i].clear();
            }
            rows[39] = rows[39].replace("↑/↓ to navigate · ", "").replace(
                "Space to toggle · f to favorite · / to search · Enter to select · ",
                "",
            );
        }
        4 => {
            // ADR 0046 omits the hosted warning and marketplace entry.
            for i in [32, 33, 36, 37] {
                rows[i].clear();
            }
            rows[39] = rows[39]
                .replace("↑/↓ to navigate · ", "")
                .replace("Enter to select · ", "");
        }
        5 => {
            // No hosted error, detail, guidance or resolution action.
            for i in [33, 35, 37] {
                rows[i].clear();
            }
            rows[39] = rows[39].replace(" · Enter to resolve", "");
        }
        7 | 8 => {
            // The echo moves up by the missing notice. The empty composer
            // retains its non-breaking spacer, distinct from ASCII padding.
            rows[6] = std::mem::take(&mut rows[10]);
            rows[37].push('\u{a0}');
            rows[39] = common::shell::DEFAULT_FOOTER.into();
        }
        _ => unreachable!(),
    }
    rows.into_iter().enumerate().collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plugin_panel_offline() {
    let fixture = common::fixture("extensions/plugin-panel-offline-120x40.json");
    let inherited = common::fixture("extensions/plugin-dir-120x40.json");
    let header = &inherited["headerRows"]["rows"];
    let recorded = fixture["launches"][0]["steps"].array();
    let probe = Probe::new();
    let workspace = probe.dir(r"home\ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"theme":"auto"}"#);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for (i, step) in recorded.iter().enumerate() {
        let label = i.to_string();
        let input = &step["input"];
        steps.push(match input.get("text") {
            Some(line) => text(&label, line.str()),
            None => keys(&label, &[input["keys"][0].str()]),
        });
    }
    steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[("PATH", SYSTEM_PATH.into())],
    );
    for (i, step) in recorded.iter().enumerate() {
        let label = i.to_string();
        let screen = capture.screen(&label);
        assert_eq!(screen["rows"].array().len(), 40, "{label}");
        assert_screen(screen, &expected(i, header, &step["rows"]), &label);
        assert_eq!(
            screen["modes"]["cursorVisible"], step["cursorVisible"],
            "{i}"
        );
        let inverse: Vec<_> = screen["styles"]
            .array()
            .iter()
            .filter(|run| run[3].str().split(',').any(|attr| attr == "inverse"))
            .map(|run| Json::Array(run.array()[..3].to_vec()))
            .collect();
        assert_eq!(inverse, step["inverse"].array(), "step {i}");
    }
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
    // entriesAfterExit lists history.jsonl and the Session's /plugin line.
    let history = probe.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0]["display"].str(), "/plugin");
    assert!(!probe.profile.join("plugins").exists());
    assert!(tree(&workspace).is_empty());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plugin_panel_with_git_and_local_marketplace() {
    let probe = Probe::new();
    let workspace = probe.dir(r"home\ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"theme":"auto"}"#);
    write_market(&workspace);
    for args in [
        &["plugin", "marketplace", "add", "./c10-market"][..],
        &["plugin", "install", "c10-plugin@c10-market"],
    ] {
        let output = probe.run_piped_with(args, &workspace, &[]);
        assert!(output.status.success(), "{output:?}");
    }
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .find(|dir| dir.join("git.exe").is_file())
        .expect("git on PATH");
    let path = format!("{SYSTEM_PATH};{}", git.display());
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("command", "/plugin"),
        keys("discover", &["Enter"]),
        keys("installed", &["Tab"]),
        keys("markets", &["Tab", "Tab"]),
        keys("close", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &[("PATH", path)]);
    for label in ["installed", "markets", "discover"] {
        let screen = capture.screen(label);
        assert_eq!(screen["rows"].array().len(), 40);
        let rows: Vec<_> = (0..40).map(|i| row(screen, i)).collect();
        assert!(rows.iter().any(|r| r.starts_with("  Plugins ")));
        match label {
            "discover" => assert!(!rows
                .iter()
                .any(|r| r.contains("Git is required") || r.contains("Install git"))),
            "installed" => assert!(rows.iter().any(|r| r == "  c10-plugin")),
            _ => assert!(rows.iter().any(|r| r == "  c10-market")),
        }
    }
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}
