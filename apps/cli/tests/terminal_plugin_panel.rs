//! /plugin at 120x40 with empty and populated profiles.

#![cfg(windows)]

mod common;

use std::sync::OnceLock;

use common::json::Json;
use common::plugin::{write_market, write_plugin};
use common::shell::{
    assert_screen, keys, row, substitute, text, tree, wait_exit, wait_for, Capture, Probe, LOGO,
    PRODUCT, VERSION,
};

const SYSTEM_PATH: &str = r"C:\Windows\System32;C:\Windows";

/// plugin-panel-offline-120x40.json inherits plugin-dir's header. The only
/// substitutions to the two fixtures are listed below, by zero-based row.
fn fixture_rows(header: &Json, panel: &Json) -> Vec<String> {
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
    rows
}

fn expected(step: usize, header: &Json, panel: &Json) -> Vec<(usize, String)> {
    let mut rows = fixture_rows(header, panel);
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

fn assert_step(screen: &Json, step: &Json, rows: &[(usize, String)], label: &str) {
    assert_eq!(screen["rows"].array().len(), 40, "{label}");
    assert_screen(screen, rows, label);
    assert_eq!(
        screen["modes"]["cursorVisible"], step["cursorVisible"],
        "{label}"
    );
    let inverse: Vec<_> = screen["styles"]
        .array()
        .iter()
        .filter(|run| run[3].str().split(',').any(|attr| attr == "inverse"))
        .map(|run| Json::Array(run.array()[..3].to_vec()))
        .collect();
    assert_eq!(inverse, step["inverse"].array(), "step {label}");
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
        let rows = expected(i, header, &step["rows"]);
        assert_step(capture.screen(&label), step, &rows, &label);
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

// One replay, with a separate assertion for each snapshot so a difference
// on Discover cannot hide a difference on a later tab.
fn invalid_manifest_step(i: usize) {
    static REPLAY: OnceLock<(Capture, String)> = OnceLock::new();
    let fixture = common::fixture("extensions/plugin-dir-120x40.json");
    let launch = &fixture["launches"][1];
    let recorded = launch["steps"].array();
    let (capture, workspace) = REPLAY.get_or_init(|| {
        let probe = Probe::new();
        let workspace = probe.dir(r"home\ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(r#"{"theme":"auto"}"#);
        write_plugin(&workspace.join("c10-plugin"), launch["contributions"].str());
        let before = tree(&workspace);
        let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
        for (index, step) in recorded[..=7].iter().enumerate() {
            let input = &step["input"];
            let label = index.to_string();
            if input.get("afterDraft").is_some() {
                let count = recorded[index - 1]["input"]["text"].str().len();
                steps.push(keys(&format!("clear-{index}"), &vec!["Backspace"; count]));
            }
            if let Some(line) = input.get("text") {
                steps.push(text(&format!("type-{index}"), line.str()));
            }
            if let Some(seq) = input.get("keys").or_else(|| input.get("then")) {
                steps.push(keys(&label, &[seq[0].str()]));
            }
        }
        steps.extend([keys("exit", &["Ctrl+C", "Ctrl+C"]), wait_exit("exited")]);
        let args: Vec<_> = fixture["argv"].array().iter().map(Json::str).collect();
        let capture = probe.launch_with(
            &args,
            &workspace,
            (120, 40),
            &steps,
            &[("PATH", SYSTEM_PATH.into())],
        );
        assert_eq!(capture.exit_code(), 0);
        probe.assert_no_provider_request();
        assert!(!probe.profile.join("plugins").exists());
        assert_eq!(tree(&workspace), before);
        (capture, workspace.display().to_string())
    });
    let header = &fixture["headerRows"]["rows"];
    let panel = &recorded[i]["rows"];
    let rows = match i {
        // These tabs and Esc share the offline fixture's substitutions.
        2 | 4 | 5 => expected(i - 1, header, panel),
        7 => expected(7, header, panel),
        3 | 6 => {
            let mut rows = fixture_rows(header, panel);
            if i == 3 {
                rows[37].clear(); // No bundled catalog.
                rows[39] = rows[39].replace(
                    "Space to toggle · f to favorite · / to search · Enter to select · ",
                    "",
                );
            } else {
                // ADR 0046 omits the hosted error and its resolution.
                for index in [30, 31, 35, 37] {
                    rows[index].clear();
                }
                let prefix = rows[33].strip_suffix("{wsCut}").unwrap();
                let path: String = workspace.chars().take(117 - prefix.len()).collect();
                rows[33] = format!("{prefix}{path}…");
                rows[39] = rows[39].replace("Enter to resolve · ", "");
            }
            rows[39] = rows[39].replace("↑/↓ to navigate · ", "");
            rows.into_iter().enumerate().collect()
        }
        _ => unreachable!(),
    };
    let label = i.to_string();
    assert_step(capture.screen(&label), &recorded[i], &rows, &label);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn inventory_failures() {
    let probe = Probe::new();
    let workspace = probe.dir(r"home\ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(
        r#"{"theme":"auto","enabledPlugins":{"hidden@inline":false,"broken@local":true}}"#,
    );
    let installed = probe.profile.join("plugins");
    let root = installed.join("cache/local/broken/1");
    write_plugin(&root, "invalidManifest");
    let record = serde_json::json!({
        "plugins": {"broken@local": [{"scope": "user", "installPath": root}]}
    })
    .to_string();
    let file = installed.join("installed_plugins.json");
    std::fs::write(&file, &record).unwrap();
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("command", "/plugin"),
        keys("discover", &["Enter"]),
        keys("installed", &["Tab"]),
        keys("errors", &["Tab", "Tab", "Tab"]),
        keys("close", &["Esc"]),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &["--plugin-dir", "./hidden", "--plugin-dir", "./missing"],
        &workspace,
        (120, 40),
        &steps,
        &[("PATH", SYSTEM_PATH.into())],
    );
    let rows = |label| {
        (0..40)
            .map(|i| row(capture.screen(label), i))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let installed = rows("installed");
    assert!(installed.contains("Errors (2)"));
    assert!(installed.contains("inline[1]"));
    assert!(installed.contains("couldn't load · 1 error · local"));
    assert!(!installed.lines().any(|line| line.trim() == "broken"));
    let errors = rows("errors");
    assert!(!errors.contains("inline[0]"));
    assert!(errors.contains("inline[1]\n      Path not found: "));
    // The inventory's message names the cache folder, while its ID is the install key.
    assert!(errors.contains("broken@local\n      Failed to load plugin: Plugin 1 has a corrupt"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), record);
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_discover() {
    invalid_manifest_step(2);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_installed() {
    invalid_manifest_step(3);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_built_in() {
    invalid_manifest_step(4);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_marketplaces() {
    invalid_manifest_step(5);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_errors() {
    invalid_manifest_step(6);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_esc() {
    invalid_manifest_step(7);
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
