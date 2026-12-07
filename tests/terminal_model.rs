//! The Active Model's display on a Windows pseudo console, driven through
//! `tools/conpty-capture` (seam S2): fixtures/terminal/model-origin-display.json,
//! fixtures/selection/env-model-120x40.json and launch-model-flag-120x40.json after Ryuzi's
//! substitutions (ADR 0001, ADR 0005, ADR 0018). Header row 2 shows the Active Model's ID and the
//! billing label of its credential; the notice under the header names the project settings file
//! only when that file supplied the Model, and Ctrl+O shows it in the detailed transcript. The
//! comparator's auto-mode notice, effort row and mode footer are other entries' (ADR 0018), so the
//! origin notice is the only one and takes row 5, as on the comparator when it is the only one
//! (evidence 9073b279-a8ab-44a8-8a15-b92411b8c6d4, a-project-haiku). No launch sends a request.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::shell::{
    assert_screen, composer_header, keys, sleep, text, wait_exit, wait_for, Probe, Step, LOGO,
    PRODUCT, VERSION,
};

const COLUMNS: usize = 120;
const ROWS: usize = 40;
const BILLING: &str = "API Usage Billing";
const DETAILED_FOOTER: &str = "  Showing detailed transcript · ctrl+o to toggle";

fn rule() -> String {
    "─".repeat(COLUMNS)
}

/// Writes `.ryuzi/<name>` in `workspace`.
fn project_file(workspace: &Path, name: &str, text: &str) {
    fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
    fs::write(workspace.join(".ryuzi").join(name), text).unwrap();
}

/// The launch's steps: the composer, Ctrl+O and Ctrl+O again, then Ctrl+C twice.
fn steps() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 600),
        keys("ctrl-o", &["Ctrl+O"]),
        sleep("expanded", 600),
        keys("ctrl-o-2", &["Ctrl+O"]),
        sleep("collapsed", 600),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ]
}

/// The composer's rows with `model` on header row 2 and `notice` under the header.
fn composer(workspace: &str, model: &str, notice: Option<&str>) -> Vec<(usize, String)> {
    let mut rows = composer_header(1, COLUMNS, workspace);
    rows[1].1 = format!("{} {model} · {BILLING}", LOGO[1]);
    if let Some(notice) = notice {
        rows.push((5, format!("▎ {notice}")));
    }
    rows.extend([(36, rule()), (37, "❯\u{a0}".to_owned()), (38, rule())]);
    rows
}

/// The detailed transcript: the rows above the composer, the lower rule and its footer.
fn detailed(workspace: &str, model: &str, notice: Option<&str>) -> Vec<(usize, String)> {
    let mut rows: Vec<_> = composer(workspace, model, notice)
        .into_iter()
        .filter(|(row, _)| *row < 36)
        .collect();
    rows.extend([(38, rule()), (39, DETAILED_FOOTER.to_owned())]);
    rows
}

/// Launches with `args` and `extra` variables in a trusted workspace whose files `set_up`
/// writes, and checks the composer, the detailed transcript and the composer again.
fn check(
    context: &str,
    args: &[&str],
    extra: &[(&'static str, String)],
    set_up: impl FnOnce(&Probe, &Path),
    model: &str,
    notice: Option<&str>,
) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    set_up(&probe, &workspace);
    let shown = workspace.to_string_lossy().into_owned();
    let capture = probe.launch_with(args, &workspace, (COLUMNS, ROWS), &steps(), extra);
    let composer = composer(&shown, model, notice);
    assert_screen(capture.screen("idle"), &composer, context);
    assert_screen(
        capture.screen("expanded"),
        &detailed(&shown, model, notice),
        context,
    );
    assert_screen(capture.screen("collapsed"), &composer, context);
    assert_eq!(capture.exit_code(), 0, "{context}");
    probe.assert_no_provider_request();
}

/// The user and project files of the fixture's cases.
fn user_and_project(probe: &Probe, workspace: &Path) {
    probe.write_settings("{\"theme\": \"auto\", \"model\": \"claude-sonnet-4-6\"}\n");
    project_file(
        workspace,
        "settings.json",
        "{\"model\": \"claude-opus-4-6\"}\n",
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_project_file_names_the_model_under_the_header_and_in_the_detailed_transcript() {
    check(
        "project wins",
        &[],
        &[],
        user_and_project,
        "claude-opus-4-6",
        Some("Using claude-opus-4-6 (from .ryuzi\\settings.json) · /model"),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_local_file_user_file_option_and_variable_show_no_origin() {
    check(
        "local wins",
        &[],
        &[],
        |probe, workspace| {
            user_and_project(probe, workspace);
            project_file(
                workspace,
                "settings.local.json",
                "{\"model\": \"claude-haiku-4-5\"}\n",
            );
        },
        "claude-haiku-4-5",
        None,
    );
    check(
        "user only",
        &[],
        &[],
        |probe, _| probe.write_settings("{\"theme\": \"auto\", \"model\": \"claude-haiku-4-5\"}\n"),
        "claude-haiku-4-5",
        None,
    );
    check(
        "--model over the project file",
        &["--model", "claude-haiku-4-5"],
        &[],
        user_and_project,
        "claude-haiku-4-5",
        None,
    );
    check(
        "ANTHROPIC_MODEL over the project file",
        &[],
        &[("ANTHROPIC_MODEL", "claude-haiku-4-5".to_owned())],
        user_and_project,
        "claude-haiku-4-5",
        None,
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_model_option_on_an_unknown_provider_ends_the_launch_before_the_shell() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let capture = probe.launch_with(
        &["--model", "nowhere::some-model"],
        &workspace,
        (COLUMNS, ROWS),
        &[wait_exit("exit")],
        &[],
    );
    assert_eq!(capture.exit_code(), 1);
    let text = capture.transcript().join("\n");
    assert!(
        text.contains("error: Not logged in to provider: nowhere"),
        "{text}"
    );
    assert!(!text.contains(&format!("{PRODUCT} v{VERSION}")), "{text}");
    probe.assert_no_provider_request();
}

/// Without access to a Provider, a launch still opens the shell with the Model its configuration
/// names, as the comparator does (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key,
/// x-model-https-url and x-origin-project-no-key): header row 2 shows it with the billing label,
/// the project file's origin notice shows under the header, and Ctrl+C twice exits 0. A key with
/// an https base URL gives access, but this build cannot reach that URL yet. Nothing is sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_configured_model_without_provider_access_opens_the_shell_with_that_model() {
    let no_key = ("ANTHROPIC_API_KEY", String::new());
    check(
        "--model with no key",
        &["--model", "claude-haiku-4-5"],
        std::slice::from_ref(&no_key),
        |_, _| {},
        "claude-haiku-4-5",
        None,
    );
    check(
        "--model with an https base URL",
        &["--model", "claude-haiku-4-5"],
        &[("ANTHROPIC_BASE_URL", "https://127.0.0.1:9/".to_owned())],
        |_, _| {},
        "claude-haiku-4-5",
        None,
    );
    check(
        "the project file with no key",
        &[],
        &[no_key],
        |_, workspace| {
            project_file(
                workspace,
                "settings.json",
                "{\"model\": \"claude-haiku-4-5\"}\n",
            )
        },
        "claude-haiku-4-5",
        Some("Using claude-haiku-4-5 (from .ryuzi\\settings.json) · /model"),
    );
}

/// A prompt to a configured Model without Provider access is echoed and refused in the words of
/// the comparator's message for a request without a credential (static reading), and nothing is
/// sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_prompt_to_a_configured_model_without_provider_access_sends_nothing() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let capture = probe.launch_with(
        &["--model", "claude-haiku-4-5"],
        &workspace,
        (COLUMNS, ROWS),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("type", "Hello."),
            keys("submit", &["Enter"]),
            sleep("refused", 600),
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
        &[("ANTHROPIC_API_KEY", String::new())],
    );
    let shown = workspace.to_string_lossy().into_owned();
    let mut rows = composer(&shown, "claude-haiku-4-5", None);
    rows.extend([
        (6, "❯ Hello.".to_owned()),
        (7, "  ⎿ \u{a0}Not logged in · Please run /login".to_owned()),
    ]);
    assert_screen(capture.screen("refused"), &rows, "refused");
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}
