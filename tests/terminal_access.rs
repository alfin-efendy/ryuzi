//! Provider access on a Windows pseudo console, driven through `tools/conpty-capture` (seam S2,
//! with the loopback mock as the Provider): a key entered at `/login` is saved with DPAPI and
//! used after a relaunch together with the saved Model (ADR 0002); an environment key is asked
//! about once per key, and the answer is kept without any part of the key
//! (fixtures/access/api-key-approval-relaunch-120x40.json, ADR 0010); and bare `/login` lists the
//! Providers and Esc interrupts it (fixtures/access/login-menu-cancel-120x40.json, ADR 0014).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    assert_rows, assert_screen, keys, paste, row, sleep, text, tree, wait_exit, wait_for, Capture,
    Probe, Step, LOGO, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const KEY: &str = "sk-ant-api03-p07-saved-key-0000-NOT-REAL-abcdefghijklmnopqrstuvwxyz0123456789";
const KEY_A: &str = "sk-ant-api03-p07-first-env-key-NOT-REAL-ABCDEFGHIJKLMNOPQRSTUVWXYZ01234567";
const KEY_B: &str = "sk-ant-api03-p07-second-env-key-NOT-REAL-zyxwvutsrqponmlkjihgfedcba98765";
const MODEL: &str = "claude-sonnet-4-6";

fn rule() -> String {
    "─".repeat(SIZE.0)
}

/// The parts of `key` a file or a screen must never hold: the whole, its first and last 20
/// characters and its last 8.
fn parts(key: &str) -> [&str; 4] {
    let n = key.len();
    [key, &key[..20], &key[n - 20..], &key[n - 8..]]
}

/// Fails if any file under `dir` holds a part of `key`.
fn assert_no_key_in(dir: &Path, key: &str) {
    for entry in tree(dir) {
        let path = dir.join(&entry);
        if path.is_dir() {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for part in parts(key) {
            assert!(!text.contains(part), "{entry} holds a part of the key");
        }
    }
}

/// Fails if any screen of `capture` shows a part of `key`.
fn assert_no_key_on_screen(capture: &Capture, key: &str) {
    for screen in capture.screens() {
        for line in screen["rows"].array() {
            for part in parts(key) {
                assert!(
                    !line.str().contains(part),
                    "a screen shows a part of the key"
                );
            }
        }
    }
}

fn composer_steps(prompt: Option<&str>) -> Vec<Step> {
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 400),
    ];
    if let Some(prompt) = prompt {
        steps.extend([
            text("prompt", prompt),
            keys("send", &["Enter"]),
            sleep("sent", 1500),
        ]);
    }
    steps.extend([
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ]);
    steps
}

/// Fails unless a row of `screen` holds `text`.
fn assert_shows(screen: &Json, text: &str) {
    let rows = screen["rows"].array();
    assert!(
        rows.iter().any(|line| line.str().contains(text)),
        "{text:?} is not shown: {rows:#?}"
    );
}

/// The `x-api-key` header of each request the mock received.
fn api_keys(requests: &[Json]) -> Vec<String> {
    requests
        .iter()
        .map(|request| {
            request["headers"]
                .array()
                .iter()
                .find(|pair| pair[0].str().eq_ignore_ascii_case("x-api-key"))
                .map(|pair| pair[1].str().to_owned())
                .unwrap_or_default()
        })
        .collect()
}

/// Entries 1 and 7: `/login anthropic` without a key asks for one, masked; Enter saves it with
/// DPAPI and logs in. `/model` saves the Model. After a relaunch with no key in the environment,
/// the header shows the saved Model and a prompt is sent with the saved key; `auth status`
/// reports the managed key. No profile file and no screen holds any part of the key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_key_saved_at_login_and_the_saved_model_are_used_after_a_relaunch() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
    let extra = [
        ("ANTHROPIC_API_KEY", String::new()),
        ("ANTHROPIC_BASE_URL", mock.base_url()),
    ];
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("login", "/login anthropic"),
        sleep("typed", 300),
        keys("login-enter", &["Enter"]),
        wait_for("asked", "Paste your Anthropic API key"),
        paste("key", KEY),
        sleep("pasted", 300),
        keys("save", &["Enter"]),
        wait_for("saved", "Logged in to Anthropic"),
        text("model", &format!("/model {MODEL}")),
        sleep("model-typed", 300),
        keys("model-enter", &["Enter"]),
        wait_for("model-set", "Set model to"),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    assert_rows(
        capture.screen("asked"),
        &[
            (32, "▔".repeat(SIZE.0)),
            (33, "  Log in to Anthropic".into()),
            (
                35,
                "  Paste your Anthropic API key and press Enter. It is saved for this Windows \
                 account only."
                    .into(),
            ),
            (37, "  ❯".into()),
            (39, "  Enter to save · Esc to cancel".into()),
        ],
        "key entry",
    );
    assert_rows(
        capture.screen("pasted"),
        &[(37, format!("  ❯ {}", "•".repeat(KEY.len())))],
        "masked key",
    );
    assert_rows(
        capture.screen("saved"),
        &[
            (6, "❯ /login anthropic".into()),
            (
                7,
                "  ⎿ \u{a0}Logged in to Anthropic · Run /model to choose a model".into(),
            ),
            (
                8,
                "     Your Anthropic key is saved for this Windows account".into(),
            ),
        ],
        "saved",
    );
    assert_no_key_on_screen(&capture, KEY);
    assert!(probe.profile.join("credentials.json").exists());
    for dir in [&probe.profile, &probe.home, &probe.temp, &workspace] {
        assert_no_key_in(dir, KEY);
    }
    assert_eq!(probe.settings()["model"].str(), MODEL);
    let settings = fs::read(probe.profile.join("settings.json")).unwrap();

    let status = probe.run_piped_with(&["auth", "status", "--text"], &workspace, &extra);
    assert_eq!(
        String::from_utf8_lossy(&status.stdout),
        "Anthropic API key: /login managed key\n"
    );
    assert_eq!(status.status.code(), Some(0));

    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &composer_steps(Some("Reply with one line.")),
        &extra,
    );
    assert_eq!(capture.exit_code(), 0);
    assert_rows(
        capture.screen("idle"),
        &[(2, format!("{} {MODEL} · API Usage Billing", LOGO[1]))],
        "relaunch header",
    );
    assert_shows(capture.screen("sent"), "Mock reply.");
    let requests = mock.finish();
    assert_eq!(api_keys(&requests), [KEY]);
    assert!(requests[0]["bodyUtf8"].str().contains(MODEL));
    assert_eq!(
        fs::read(probe.profile.join("settings.json")).unwrap(),
        settings
    );
    probe.assert_no_provider_request();
}

/// Entry 3: an environment key is asked about once. Yes uses it, at this launch and the next,
/// without asking again; a changed key is asked about again, and No leaves the launch without
/// access, so a prompt is refused and nothing is sent. The answers are kept in the global state
/// file as digests that hold no part of either key, and no key is saved.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_environment_key_is_asked_about_once_and_never_saved() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
    let with = |key: &str| {
        [
            ("ANTHROPIC_API_KEY", key.to_owned()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ]
    };
    let dialog = |key: &str, yes: bool| -> Vec<(usize, String)> {
        vec![
            (1, rule()),
            (2, "  Detected a custom API key in your environment".into()),
            (
                4,
                format!("  ANTHROPIC_API_KEY: sk-ant-...{}", &key[key.len() - 20..]),
            ),
            (6, "  Do you want to use this API key?".into()),
            (8, format!("  {}Yes", if yes { "❯ " } else { "  " })),
            (
                9,
                format!("  {}No (recommended)", if yes { "  " } else { "❯ " }),
            ),
            (11, "  Enter to confirm · Esc to cancel".into()),
        ]
    };
    let answer = |keys_pressed: &[&str], prompt: &str| {
        let mut steps = vec![
            wait_for("dialog", "Do you want to use this API key?"),
            sleep("shown", 300),
        ];
        if keys_pressed.len() > 1 {
            steps.push(keys("up", &keys_pressed[..1]));
            steps.push(sleep("focused", 300));
        }
        steps.push(keys("answer", &keys_pressed[keys_pressed.len() - 1..]));
        steps.extend(composer_steps(Some(prompt)));
        steps
    };
    let responses = |name: &str| -> usize {
        probe.global_state()["customApiKeyResponses"][name]
            .array()
            .len()
    };

    // Launch 1: Up, Enter is Yes.
    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &answer(&["Up", "Enter"], "Reply with one line."),
        &with(KEY_A),
    );
    assert_screen(capture.screen("shown"), &dialog(KEY_A, false), "dialog");
    assert_screen(
        capture.screen("focused"),
        &dialog(KEY_A, true),
        "Yes focused",
    );
    assert_shows(capture.screen("sent"), "Mock reply.");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!((responses("approved"), responses("rejected")), (2, 0));

    // Launch 2: the same key is not asked about again.
    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &composer_steps(Some("Reply with one line.")),
        &with(KEY_A),
    );
    assert!(capture
        .screens()
        .all(|screen| !row(screen, 2).contains("Detected")));
    assert_eq!(capture.exit_code(), 0);

    // Launch 3: a changed key is asked about again; Enter on the focused No declines it.
    let capture = probe.launch_with(
        &[],
        &workspace,
        SIZE,
        &answer(&["Enter"], "Reply with one line."),
        &with(KEY_B),
    );
    assert_screen(
        capture.screen("shown"),
        &dialog(KEY_B, false),
        "changed key",
    );
    assert_rows(
        capture.screen("sent"),
        &[(7, "  ⎿ \u{a0}Not logged in · Please run /login".into())],
        "declined",
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!((responses("approved"), responses("rejected")), (2, 1));

    assert_eq!(api_keys(&mock.finish()), [KEY_A, KEY_A]);
    for key in [KEY_A, KEY_B] {
        for dir in [&probe.profile, &probe.home, &probe.temp, &workspace] {
            assert_no_key_in(dir, key);
        }
    }
    assert!(!probe.profile.join("credentials.json").exists());
    probe.assert_no_provider_request();
}

/// Entry 5: bare `/login` lists the Providers in the pattern of the comparator's method menu,
/// replacing the composer and its footer; Esc closes it with 'Login interrupted'. Nothing is
/// saved or sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_login_lists_the_providers_and_esc_interrupts_it() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let state = fs::read(probe.global_state_path()).unwrap();
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("login", "/login"),
        sleep("typed", 300),
        keys("enter", &["Enter"]),
        wait_for("menu", "Select a provider:"),
        keys("down", &["Down"]),
        sleep("wrapped", 300),
        keys("esc", &["Esc"]),
        wait_for("interrupted", "Login interrupted"),
        sleep("idle", 300),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch(&workspace, SIZE, &steps);
    let menu = vec![
        (30, "▔".repeat(SIZE.0)),
        (31, "  Login".into()),
        (
            33,
            "  Ryuzi adds access to one provider at a time. A key you enter is saved for this \
             Windows account only."
                .into(),
        ),
        (35, "  Select a provider:".into()),
        (37, "  ❯ 1. Anthropic · API key".into()),
        (39, "  Esc to cancel".into()),
    ];
    assert_rows(capture.screen("menu"), &menu, "menu");
    assert_rows(capture.screen("wrapped"), &menu, "Down wraps on one option");
    // The command menu stays closed after Esc (evidence 18f1a5d8, login-menu-cancel).
    let mut interrupted = vec![
        (5, String::new()),
        (6, "❯ /login".into()),
        (7, "  ⎿ \u{a0}Login interrupted".into()),
    ];
    interrupted.extend((8..36).map(|row| (row, String::new())));
    interrupted.extend([(36, rule()), (37, "❯\u{a0}".into()), (38, rule())]);
    assert_rows(capture.screen("idle"), &interrupted, "interrupted");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), state);
    assert!(!probe.profile.join("credentials.json").exists());
    assert!(!probe.profile.join("settings.json").exists());
    probe.assert_no_provider_request();
}
