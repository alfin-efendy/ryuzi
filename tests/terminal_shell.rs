//! The interactive shell with no arguments on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the C02 and C09 terminal fixtures after Ryuzi's
//! identity substitutions (seams S2 and S4): the trust dialog, declining it, trust across two
//! workspaces, the invalid project settings dialog and the composer's first frame.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::shell::{
    assert_restored, assert_rows, assert_screen, assert_shell_modes, fixture_rows, forward,
    header_row, keys, row, substitute, tree, wait_exit, wait_for, Probe, COMMAND, PRODUCT,
    TEMPORARY, VERSION,
};

const TRUST_HEADING: &str = "Accessing workspace:";
const SIZE: (usize, usize) = (120, 40);
const UNSUPPORTED: &str = "ryuzi: unsupported invocation";

/// Without a terminal the shell does not start, even in an onboarded profile.
#[test]
fn no_arguments_in_a_pipe_stay_unsupported() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let seeded = probe.seed_profile(&[]);
    let output = probe.run_piped(&workspace);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!("{UNSUPPORTED}\n")
    );
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), seeded);
    for dir in [&probe.home, &probe.temp, &workspace] {
        assert!(tree(dir).is_empty(), "{dir:?} gained entries");
    }
    probe.assert_no_provider_request();
}

/// A profile that has not completed onboarding is outside this cycle: the shell exits before
/// it sets a mode or writes a file.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_profile_without_onboarding_stays_unsupported() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let capture = probe.launch(&workspace, SIZE, &[wait_exit("exit")]);
    assert_eq!(capture.exit_code(), 1);
    assert_eq!(capture.transcript(), [UNSUPPORTED]);
    let after = capture.screen("after-exit");
    let modes = &after["modes"];
    assert!(!modes["bracketedPaste"].bool() && !modes["alternateScreen"].bool());
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[]"));
    for dir in [&probe.profile, &probe.home, &probe.temp, &workspace] {
        assert!(tree(dir).is_empty(), "{dir:?} gained entries");
    }
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_opens_after_trust_and_ctrl_c_twice_exits_at_120x40() {
    let fixture = common::fixture("terminal/first-run-120x40.json");
    let steps = fixture["launches"][0]["steps"].array();
    let [composer, first_press, second_press] = [&steps[8], &steps[9], &steps[10]];
    assert_eq!(composer["expect"]["buffer"].str(), "alternate");
    assert_eq!(first_press["input"].str(), "Ctrl+C");
    assert_eq!(second_press["input"].str(), "Ctrl+C");

    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let shown = workspace.to_string_lossy().into_owned();
    probe.seed_profile(&[]);
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("down", &["Down"]),
            keys("enter", &["Enter"]),
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );

    // The composer's first frame: the header rows that carry no model label, and the prompt
    // between its rules with the drawn inverse cell.
    let frame = capture.screen("composer");
    let rows = &composer["expect"]["rows"];
    let mut expected: Vec<(usize, String)> = [1, 3]
        .map(|index| {
            let text = rows[index.to_string().as_str()].str();
            (index, header_row(index, text, SIZE.0, &shown))
        })
        .into();
    for index in [36, 37, 38] {
        let text = rows[index.to_string().as_str()].str();
        expected.push((index, substitute(text, SIZE.0, &shown)));
    }
    assert_rows(frame, &expected, "composer");
    assert_eq!(frame["buffer"].str(), "alternate");
    let drawn = &composer["expect"]["drawnCursor"];
    let cell = format!(
        "[[{row}, {column}, {next}, \"inverse\"]]",
        row = drawn["row"].integer(),
        column = drawn["column"].integer(),
        next = drawn["column"].integer() + 1
    );
    assert_eq!(frame["styles"], Json::parse(&cell), "drawn cursor");
    assert_shell_modes(frame, true, "composer");
    assert_eq!(frame["title"].str(), format!("✳ {PRODUCT}"));

    let hint = first_press["expect"]["rows"]["39"].str();
    assert_eq!(row(capture.screen("ctrl-c-1"), 39), hint);
    assert_eq!(capture.screen("ctrl-c-1")["buffer"].str(), "alternate");

    let exit = &second_press["expect"];
    assert_eq!(capture.exit_code(), exit["exitCode"].integer());
    let after = capture.screen("after-exit");
    assert_restored(after, "after exit");
    assert_screen(after, &[], "main screen after exit");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    assert_eq!(after["cursor"]["col"].integer(), 0);

    // Trust is the only profile effect, and the temporary directory gains only Ryuzi's own
    // directory (fixtures/terminal/first-run-120x40.json: 'added claude/').
    assert_eq!(probe.trusted_projects(), [forward(&workspace)]);
    assert_eq!(tree(&probe.profile), [".ryuzi.json"]);
    assert_eq!(tree(&probe.temp), TEMPORARY);
    for dir in [&probe.home, &workspace] {
        assert!(tree(dir).is_empty(), "{dir:?} gained entries");
    }
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn trust_dialog_at_120x40_trusts_this_workspace_only() {
    let fixture = common::fixture("terminal/trust-two-workspaces.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let other = probe.dir("ws-other");
    let shown = workspace.to_string_lossy().into_owned();
    let seeded = probe.seed_profile(&[]);
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("down", &["Down"]),
            keys("up", &["Up"]),
            keys("up-wrap", &["Up"]),
            keys("down-wrap", &["Down"]),
            keys("down-again", &["Down"]),
            wait_for("before-enter", "❯ Yes, I trust this folder"),
            keys("enter", &["Enter"]),
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );

    let dialog_rows = fixture_rows(&fixture["trustDialogRows"], SIZE.0, &shown);
    let dialog = capture.screen("dialog");
    assert_screen(dialog, &dialog_rows, "trust dialog");
    assert_eq!(dialog["buffer"].str(), "main");
    assert_shell_modes(dialog, false, "trust dialog");
    assert_eq!(dialog["title"].str(), COMMAND);

    let focused_yes = [
        (13, "   No, exit".to_string()),
        (14, " ❯ Yes, I trust this folder".to_string()),
    ];
    assert_rows(capture.screen("down"), &focused_yes, "after Down");
    assert_screen(capture.screen("up"), &dialog_rows, "after Up");
    // Focus wraps from either end to the other, as this cycle's differential measured on the
    // comparator (evidence 56d6b076-c47e-488b-bb18-b3d9cb3ee4e3).
    assert_rows(
        capture.screen("up-wrap"),
        &focused_yes,
        "after Up on 'No, exit'",
    );
    assert_screen(
        capture.screen("down-wrap"),
        &dialog_rows,
        "after Down on 'Yes, I trust this folder'",
    );
    assert_rows(
        capture.screen("down-again"),
        &focused_yes,
        "after Down again",
    );

    let composer = capture.screen("composer");
    assert_eq!(composer["buffer"].str(), "alternate");
    assert_eq!(capture.exit_code(), 0);
    assert_restored(capture.screen("after-exit"), "after exit");

    // Trust is recorded for this workspace only, and the rest of the file is kept.
    assert_ne!(fs::read(probe.global_state_path()).unwrap(), seeded);
    assert_eq!(probe.trusted_projects(), [forward(&workspace)]);
    assert_eq!(
        probe.global_state()["hasCompletedOnboarding"],
        Json::Bool(true)
    );
    assert!(tree(&workspace).is_empty() && tree(&other).is_empty());
    assert_eq!(tree(&probe.temp), TEMPORARY);
    probe.assert_no_provider_request();

    // A project file that sets environment variables is named in the dialog (ADR 0005).
    let with_env = probe.dir("ws-env");
    fs::create_dir(with_env.join(".ryuzi")).unwrap();
    let settings = with_env.join(r".ryuzi\settings.json");
    fs::write(&settings, "{\"env\": {\"RYUZI_P02_PROBE\": \"1\"}}\n").unwrap();
    let before = fs::read(probe.global_state_path()).unwrap();
    let capture = probe.launch(
        &with_env,
        SIZE,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("esc", &["Esc"]),
            wait_exit("exit"),
        ],
    );
    let interactive = common::fixture("settings/untrusted-project-values.json");
    let shown = with_env.to_string_lossy().into_owned();
    let rows: Vec<(usize, String)> = fixture_rows(
        &interactive["interactive"]["trustDialogRows"],
        SIZE.0,
        &shown,
    )
    .into_iter()
    .map(|(row, text)| {
        (
            row,
            text.replace(".claude/settings.json", ".ryuzi/settings.json"),
        )
    })
    .collect();
    assert_screen(
        capture.screen("dialog"),
        &rows,
        "trust dialog with project env",
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), before);
    assert_eq!(tree(&with_env), [".ryuzi", ".ryuzi/settings.json"]);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn trust_dialog_at_80x24_breaks_a_long_path_by_character() {
    let fixture = common::fixture("terminal/first-run-80x24.json");
    let expected = &fixture["expected"];
    let size = (80, 24);
    let probe = Probe::new();
    let workspace = probe.dir_of_length(102);
    let shown = workspace.to_string_lossy().into_owned();
    let (first, rest) = shown.split_at(78);
    probe.seed_profile(&[]);
    let capture = probe.launch(
        &workspace,
        size,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("down", &["Down"]),
            keys("enter", &["Enter"]),
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );

    let rows: Vec<(usize, String)> = fixture_rows(&expected["trustDialog"]["rows"], size.0, &shown)
        .into_iter()
        .map(|(row, text)| {
            let text = text
                .replace("{workspace, first 78 characters}", first)
                .replace("{workspace, remaining 24 characters}", rest);
            (row, text)
        })
        .collect();
    let dialog = capture.screen("dialog");
    assert_screen(dialog, &rows, "trust dialog at 80x24");
    assert_eq!(dialog["buffer"].str(), "main");
    assert!(!dialog["cursor"]["visible"].bool());
    assert_eq!(row(dialog, 4).chars().count(), 79, "the path row");
    for (index, width) in [(7, 79), (8, 77), (9, 53)] {
        assert_eq!(row(dialog, index).chars().count(), width, "row {index}");
    }

    let composer = capture.screen("composer");
    assert_eq!(composer["buffer"].str(), "alternate");
    let composer_rows: Vec<(usize, String)> =
        fixture_rows(&expected["composer"]["rows"], size.0, &shown)
            .into_iter()
            .filter(|(row, _)| (20..=22).contains(row))
            .collect();
    assert_eq!(composer_rows.len(), 3);
    assert_rows(composer, &composer_rows, "composer at 80x24");
    assert_eq!(
        composer["styles"],
        Json::parse("[[21, 2, 3, \"inverse\"]]"),
        "drawn cursor"
    );

    let exit = &expected["exit"]["afterSecondCtrlC"];
    assert_eq!(capture.exit_code(), exit["exitCode"].integer());
    let after = capture.screen("after-exit");
    assert_restored(after, "after exit");
    assert_screen(after, &[], "main screen after exit");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    assert_eq!(tree(&probe.temp), TEMPORARY);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn trust_decline_under_cmd_keeps_scrollback_and_persists_nothing() {
    let fixture = common::fixture("terminal/trust-decline.json");
    let launches = fixture["launches"].array();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let shown = workspace.to_string_lossy().into_owned();
    let seeded = probe.seed_profile(&[]);

    // The dialog and the message after the shell lines, as the first launch recorded them.
    let after_shell: Vec<String> = launches[0]["expect"]["rowsFromTop"].strings()[2..]
        .iter()
        .map(|text| substitute(text, SIZE.0, &shown))
        .collect();
    let footer = " Enter to confirm · Esc to cancel";
    let hint = " Press Ctrl-C again to exit";
    assert!(launches[2]["expect"]["afterFirstCtrlC"]
        .str()
        .contains(hint));

    let decisions: [&[&str]; 4] = [&["Enter"], &["Esc"], &["Ctrl+C", "Ctrl+C"], &["Esc"]];
    for (launch, decision) in launches.iter().zip(decisions) {
        let name = launch["name"].str();
        assert_eq!(launch["keys"].strings(), decision, "{name}");
        let mut steps = vec![wait_for("dialog", TRUST_HEADING)];
        let mut expected_tail = after_shell.clone();
        if decision.len() == 2 {
            steps.push(keys("ctrl-c-1", &["Ctrl+C"]));
            steps.push(keys("ctrl-c-2", &["Ctrl+C"]));
            for line in &mut expected_tail {
                if line == footer {
                    *line = hint.to_string();
                }
            }
        } else {
            steps.push(keys("decide", decision));
        }
        steps.push(wait_exit("exit"));
        let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);

        assert_eq!(
            capture.exit_code(),
            launch["expect"]["exitCode"].integer(),
            "{name}"
        );
        if decision.len() == 2 {
            let pressed = capture.screen("ctrl-c-1");
            assert!(
                pressed["rows"]
                    .strings()
                    .iter()
                    .any(|r| r.trim_end() == hint),
                "{name}: the first Ctrl+C shows the hint"
            );
        }

        // Scrollback keeps every shell line once, the dialog stays as drawn, and the message
        // follows a blank row.
        let mut expected: Vec<String> = (1..=45).map(|n| format!("shell-line-{n}")).collect();
        expected.extend(expected_tail);
        assert_eq!(capture.transcript(), expected, "{name}: main transcript");
        let after = capture.screen("after-exit");
        assert_restored(after, name);
        let rows = after["rows"].strings();
        let message = rows
            .iter()
            .rposition(|text| text.trim_end() == expected.last().unwrap())
            .expect("the message is on screen");
        assert_eq!(
            after["cursor"]["row"].integer() as usize,
            message + 1,
            "{name}"
        );
        assert_eq!(after["cursor"]["col"].integer(), 0, "{name}");
        // Declining with exit status 1 leaves one blank row below the cursor, so at the bottom
        // of the screen the output scrolls one row further; Esc does not (this cycle's
        // differential against the comparator).
        let spare_rows = if launch["expect"]["exitCode"].integer() == 1 {
            1
        } else {
            0
        };
        assert_eq!(rows.len() - 1 - (message + 1), spare_rows, "{name}");
        assert!(
            capture
                .screens()
                .all(|screen| screen["buffer"].str() == "main"),
            "{name}: the alternate screen was entered"
        );

        // Nothing is persisted, so the next launch shows the dialog again. The temporary
        // directory holds Ryuzi's own empty directory, as the fixture's 'an empty claude
        // directory'.
        assert_eq!(
            fs::read(probe.global_state_path()).unwrap(),
            seeded,
            "{name}"
        );
        assert_eq!(tree(&probe.profile), [".ryuzi.json"], "{name}");
        assert_eq!(tree(&probe.temp), TEMPORARY, "{name}");
        for dir in [&probe.home, &workspace] {
            assert!(tree(dir).is_empty(), "{name}: {dir:?} gained entries");
        }
    }
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn trust_in_a_workspace_grants_nothing_to_its_sibling() {
    let fixture = common::fixture("terminal/trust-two-workspaces.json");
    let decline = common::fixture("terminal/trust-decline.json");
    let message = decline["launches"][0]["expect"]["rowsFromTop"].strings();
    let probe = Probe::new();
    // The home directory is the workspaces' parent, so the header shows ~\A.
    let a = probe.home.join("A");
    let b = probe.home.join("B");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    probe.seed_profile(&[]);
    let dialog_rows =
        |workspace: &str| fixture_rows(&fixture["trustDialogRows"], SIZE.0, workspace);
    let composer_header = |workspace: &str| -> Vec<(usize, String)> {
        let template = common::fixture("terminal/first-run-120x40.json");
        let rows = &template["launches"][0]["steps"][8]["expect"]["rows"];
        [1, 3]
            .map(|index| {
                let text = rows[index.to_string().as_str()].str();
                (index, header_row(index, text, SIZE.0, workspace))
            })
            .into()
    };
    let launches = fixture["launches"].array();

    // A: accept.
    let a_shown = a.to_string_lossy().into_owned();
    let capture = probe.launch(
        &a,
        SIZE,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("down", &["Down"]),
            keys("enter", &["Enter"]),
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );
    assert_screen(
        capture.screen("dialog"),
        &dialog_rows(&a_shown),
        "dialog in A",
    );
    let composer = capture.screen("composer");
    assert_eq!(composer["buffer"].str(), "alternate");
    assert_rows(composer, &composer_header(r"~\A"), "composer in A");
    assert_eq!(
        capture.exit_code(),
        launches[0]["expect"]["exitCode"].integer()
    );
    let after = capture.screen("after-exit");
    assert_restored(after, "after A");
    assert_screen(after, &[], "main screen after A");
    assert_eq!(probe.trusted_projects(), [forward(&a)]);

    // B: the sibling is not trusted; decline with Esc.
    let b_shown = b.to_string_lossy().into_owned();
    let capture = probe.launch(
        &b,
        SIZE,
        &[
            wait_for("dialog", TRUST_HEADING),
            keys("esc", &["Esc"]),
            wait_exit("exit"),
        ],
    );
    assert_screen(
        capture.screen("dialog"),
        &dialog_rows(&b_shown),
        "dialog in B",
    );
    assert_eq!(
        capture.exit_code(),
        launches[1]["expect"]["exitCode"].integer()
    );
    let after = capture.screen("after-exit");
    assert_restored(after, "after B");
    let mut rows = dialog_rows(&b_shown);
    rows.push((
        18,
        substitute(&message[message.len() - 2], SIZE.0, &b_shown),
    ));
    rows.push((
        19,
        substitute(&message[message.len() - 1], SIZE.0, &b_shown),
    ));
    assert_screen(after, &rows, "main screen after B");
    assert_eq!(after["cursor"]["row"].integer(), 20);
    assert_eq!(after["cursor"]["col"].integer(), 0);

    // A again: the composer directly, with no dialog.
    let capture = probe.launch(
        &a,
        SIZE,
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );
    let composer = capture.screen("composer");
    assert_eq!(composer["buffer"].str(), "alternate");
    assert_rows(composer, &composer_header(r"~\A"), "composer in A again");
    assert!(capture.screens().all(|screen| !screen["rows"]
        .strings()
        .iter()
        .any(|text| text.contains(TRUST_HEADING))));
    assert!(
        capture.transcript().is_empty(),
        "the main screen was drawn on"
    );
    assert_eq!(
        capture.exit_code(),
        launches[2]["expect"]["exitCode"].integer()
    );
    assert_restored(capture.screen("after-exit"), "after A again");

    // Exactly one trusted project, and no record of the decline.
    let state = probe.global_state();
    let Json::Object(projects) = &state["projects"] else {
        panic!("projects is not an object")
    };
    assert_eq!(projects.len(), 1);
    assert_eq!(probe.trusted_projects(), [forward(&a)]);
    assert!(tree(&a).is_empty() && tree(&b).is_empty());
    assert_eq!(tree(&probe.temp), TEMPORARY);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn invalid_project_settings_dialog_exit_escape_and_continue() {
    let fixture = common::fixture("terminal/invalid-project-settings-dialog.json");
    let dialog = &fixture["dialog"];
    let launches = fixture["launches"].array();
    let probe = Probe::new();
    // A settings path of 136 characters takes two dialog rows, as the fixture's rows assume.
    let workspace = probe.dir_of_length(136 - r"\.ryuzi\settings.json".len());
    fs::create_dir(workspace.join(".ryuzi")).unwrap();
    let settings = workspace.join(r".ryuzi\settings.json");
    let invalid = b"{\"model\": \"claude-opus-4-6\",\n";
    fs::write(&settings, invalid).unwrap();
    let path = settings.to_string_lossy().into_owned();
    assert_eq!(path.chars().count(), 136);
    let user_settings = probe.profile.join("settings.json");
    fs::write(&user_settings, "{\"theme\": \"auto\"}\n").unwrap();
    let seeded = probe.seed_profile(&[&workspace]);

    let (first, rest) = path.split_at(116);
    let rows: Vec<(usize, String)> = fixture_rows(&dialog["rows"], SIZE.0, "")
        .into_iter()
        .map(|(row, text)| {
            let text = text
                .replace("{projectSettingsPath, first 116 characters}", first)
                .replace("{projectSettingsPath, from character 117}", rest);
            (row, text)
        })
        .collect();
    let option = |focused: usize| -> Vec<(usize, String)> {
        rows.iter()
            .map(|(row, text)| match row {
                10..=12 => {
                    let label = text.trim_start_matches([' ', '❯']);
                    let marker = if *row == 9 + focused {
                        "  ❯ "
                    } else {
                        "    "
                    };
                    (*row, format!("{marker}{label}"))
                }
                _ => (*row, text.clone()),
            })
            .collect()
    };
    assert_eq!(option(1), rows);

    let unchanged = |context: &str| {
        assert_eq!(fs::read(&settings).unwrap(), invalid, "{context}");
        assert_eq!(
            fs::read(probe.global_state_path()).unwrap(),
            seeded,
            "{context}"
        );
        assert_eq!(
            fs::read_to_string(&user_settings).unwrap(),
            "{\"theme\": \"auto\"}\n"
        );
        assert_eq!(
            tree(&workspace),
            [".ryuzi", ".ryuzi/settings.json"],
            "{context}"
        );
        assert_eq!(
            tree(&probe.profile),
            [".ryuzi.json", "settings.json"],
            "{context}"
        );
        assert!(tree(&probe.home).is_empty(), "{context}");
        // The fixture's first launch: 'temporary directory': ['added claude/'].
        assert_eq!(tree(&probe.temp), TEMPORARY, "{context}");
    };

    // Exit and fix manually.
    assert_eq!(launches[0]["keys"].strings(), ["Down", "Enter"]);
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", "Settings Error"),
            keys("down", &["Down"]),
            keys("enter", &["Enter"]),
            wait_exit("exit"),
        ],
    );
    let first_frame = capture.screen("dialog");
    assert_screen(first_frame, &rows, "settings dialog");
    assert_eq!(first_frame["buffer"].str(), "main");
    assert_shell_modes(first_frame, false, "settings dialog");
    assert_screen(capture.screen("down"), &option(2), "after Down");
    assert_eq!(
        capture.exit_code(),
        launches[0]["expect"]["exitCode"].integer()
    );
    let after = capture.screen("after-exit");
    assert_restored(after, "after exit");
    assert_screen(after, &option(2), "dialog after exit");
    assert_eq!(after["cursor"]["row"].integer(), 15);
    assert_eq!(after["cursor"]["col"].integer(), 0);
    unchanged("exit");

    // Continue without these settings.
    assert_eq!(launches[1]["keys"].strings(), ["Down", "Down", "Enter"]);
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", "Settings Error"),
            keys("down", &["Down"]),
            keys("down-2", &["Down"]),
            keys("enter", &["Enter"]),
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );
    assert_screen(capture.screen("down-2"), &option(3), "after Down Down");
    let composer = capture.screen("composer");
    assert_eq!(composer["buffer"].str(), "alternate");
    assert!(
        !composer["rows"]
            .strings()
            .iter()
            .any(|text| text.contains("claude-opus-4-6")),
        "the skipped file's model is shown"
    );
    assert_eq!(
        capture.exit_code(),
        launches[1]["expect"]["exitCode"].integer()
    );
    let after = capture.screen("after-exit");
    assert_restored(after, "after continue");
    assert_screen(after, &[], "main screen after continue");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    unchanged("continue");

    // Escape.
    assert_eq!(launches[2]["keys"].strings(), ["Esc"]);
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", "Settings Error"),
            keys("esc", &["Esc"]),
            wait_exit("exit"),
        ],
    );
    assert_eq!(
        capture.exit_code(),
        launches[2]["expect"]["exitCode"].integer()
    );
    let after = capture.screen("after-exit");
    assert_restored(after, "after escape");
    assert_screen(after, &option(1), "dialog after escape");
    assert_eq!(after["cursor"]["row"].integer(), 15);
    unchanged("escape");

    // Focus wraps from either end to the other, and Ctrl+C twice erases the dialog and exits 1.
    // The fixture records neither; this cycle's differential measured both on the comparator
    // (evidence 56d6b076-c47e-488b-bb18-b3d9cb3ee4e3).
    let capture = probe.launch(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", "Settings Error"),
            keys("up", &["Up"]),
            keys("down", &["Down"]),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );
    assert_screen(capture.screen("up"), &option(3), "after Up on option 1");
    assert_screen(capture.screen("down"), &option(1), "after Down on option 3");
    let armed: Vec<(usize, String)> = option(1)
        .into_iter()
        .map(|(row, text)| match row {
            14 => (row, "  Press Ctrl-C again to exit".to_string()),
            _ => (row, text),
        })
        .collect();
    assert_screen(capture.screen("ctrl-c-1"), &armed, "after the first Ctrl+C");
    assert_eq!(capture.exit_code(), 1);
    let after = capture.screen("after-exit");
    assert_restored(after, "after Ctrl+C twice");
    assert_screen(after, &[], "main screen after Ctrl+C twice");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    assert_eq!(after["cursor"]["col"].integer(), 0);
    assert!(
        capture.transcript().is_empty(),
        "the dialog stayed in the transcript"
    );
    unchanged("ctrl-c");

    // Below earlier output, Ctrl+C twice erases only the dialog (cmd.exe after 45 shell lines,
    // evidence e80112a8-9148-49fe-986d-415a1d29a895).
    let capture = probe.launch_under_cmd(
        &workspace,
        SIZE,
        &[
            wait_for("dialog", "Settings Error"),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
    );
    assert_eq!(capture.exit_code(), 1);
    let shell: Vec<String> = (1..=45).map(|n| format!("shell-line-{n}")).collect();
    assert_eq!(capture.transcript(), shell, "main transcript under cmd");
    let after = capture.screen("after-exit");
    assert_restored(after, "after Ctrl+C twice under cmd");
    let rows = after["rows"].strings();
    let last = rows
        .iter()
        .position(|text| text.trim_end() == "shell-line-45")
        .expect("the shell lines stay on screen");
    assert_eq!(after["cursor"]["row"].integer() as usize, last + 1);
    assert_eq!(after["cursor"]["col"].integer(), 0);
    assert!(rows[last + 1..].iter().all(|text| text.trim().is_empty()));
    unchanged("ctrl-c under cmd");
    probe.assert_no_provider_request();
}
