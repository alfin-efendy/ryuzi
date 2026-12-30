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
    assert_rows, assert_screen, exit_by_ctrl_c_twice, forward, keys, paste, row, sleep, text, tree,
    wait_exit, wait_for, Capture, Probe, Step, LOGO, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const KEY: &str = "sk-ant-api03-p07-saved-key-0000-NOT-REAL-abcdefghijklmnopqrstuvwxyz0123456789";
const KEY_A: &str = "sk-ant-api03-p07-first-env-key-NOT-REAL-ABCDEFGHIJKLMNOPQRSTUVWXYZ01234567";
const KEY_B: &str = "sk-ant-api03-p07-second-env-key-NOT-REAL-zyxwvutsrqponmlkjihgfedcba98765";
const MODEL: &str = "claude-sonnet-4-6";

fn rule() -> String {
    "─".repeat(SIZE.0)
}

/// The approval dialog for `key` drawn from row 1, with Yes or No focused
/// (fixtures/access/api-key-approval-relaunch-120x40.json, case 'yes, changed key').
fn key_dialog(key: &str, yes: bool) -> Vec<(usize, String)> {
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
}

/// Fails if a screen of `capture` shows the approval dialog.
fn assert_no_key_dialog(capture: &Capture, context: &str) {
    for screen in capture.screens() {
        assert!(
            !screen["rows"]
                .strings()
                .iter()
                .any(|text| text.contains("Detected a custom API key")),
            "{context}: the key dialog was shown"
        );
    }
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

/// Entries 1 and 7. Choose the API key method and a label in `/login anthropic`.
/// Enter saves the masked key with DPAPI and signs in. `/model` saves the Model. After a relaunch with no key in the environment,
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
        wait_for("methods", "Sign in to Anthropic"),
        text("choose-key", "2"),
        wait_for("label", "Name this account"),
        text("account", "default"),
        keys("label-enter", &["Enter"]),
        wait_for("asked", "Anthropic key for default"),
        paste("key", KEY),
        sleep("pasted", 300),
        keys("save", &["Enter"]),
        wait_for("saved", "Select model"),
        keys("close-picker", &["Esc"]),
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
            (34, "▔".repeat(SIZE.0)),
            (35, "  Anthropic key for default".into()),
            (37, "  ❯".into()),
            (
                39,
                "  Enter save for this Windows user · Esc to go back".into(),
            ),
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
                "  ⎿ \u{a0}Saved anthropic account default. Using it for this Session.".into(),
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

/// Entry 2: a key that cannot be saved, here because a folder stands where the credentials file
/// goes, is reported in a result row that names the file. The row wraps five cells in, as the
/// comparator wraps a long result (fixtures/selection/effort-command-120x40.json rows 14-15), so
/// the full reason is visible at 120 and at 80 columns. Nothing is saved,
/// the folder is left as it was, and a prompt is refused without a request.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_key_that_cannot_be_saved_is_reported_whole() {
    for size in [SIZE, (80, 24)] {
        let context = format!("{}x{}", size.0, size.1);
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let file = probe.profile.join("credentials.json");
        fs::create_dir(&file).unwrap();
        let why = fs::read(&file).unwrap_err();
        let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
        let extra = [
            ("ANTHROPIC_API_KEY", String::new()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        // At 80x24 the four wrapped store warnings scroll the version off screen.
        let header = format!("{} {MODEL} · API Usage Billing", LOGO[1]);
        let steps = [
            wait_for("composer", &header),
            text("login", "/login anthropic"),
            sleep("typed", 300),
            keys("login-enter", &["Enter"]),
            wait_for("methods", "Sign in to Anthropic"),
            text("choose-key", "2"),
            wait_for("label", "Name this account"),
            text("account", "default"),
            keys("label-enter", &["Enter"]),
            wait_for("asked", "Anthropic key for default"),
            paste("key", KEY),
            sleep("pasted", 300),
            keys("save", &["Enter"]),
            wait_for("failed", "❯ /login anthropic"),
            text("prompt", "Reply with one line."),
            keys("send", &["Enter"]),
            wait_for("refused", "Please run /login"),
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ];
        let capture = probe.launch_with(&[], &workspace, size, &steps, &extra);
        assert_eq!(capture.exit_code(), 0, "{context}");

        let screen = capture.screen("failed");
        let rows: Vec<String> = (0..size.1).map(|index| row(screen, index)).collect();
        let echo = rows
            .iter()
            .position(|text| text == "❯ /login anthropic")
            .unwrap_or_else(|| panic!("{context}: no echo in {rows:#?}"));
        let result: Vec<&String> = rows[echo + 1..]
            .iter()
            .take_while(|text| !text.is_empty())
            .collect();
        assert!(!result.is_empty(), "{context}: {rows:#?}");
        if size.0 == 80 {
            assert!(result.len() > 1, "{context}: {rows:#?}");
        }
        let mut shown = String::new();
        for (index, text) in result.iter().enumerate() {
            let prefix = if index == 0 { "  ⎿ \u{a0}" } else { "     " };
            let body = text
                .strip_prefix(prefix)
                .unwrap_or_else(|| panic!("{context}: {text:?}"));
            assert!(!body.starts_with(' '), "{context}: {text:?}");
            shown.push_str(body);
        }
        let expected = format!("{}: {why}", file.display());
        // Every character is on screen; where the rows break depends on the probe's path.
        let unspaced = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(unspaced(&shown), unspaced(&expected), "{context}");
        if size == SIZE {
            assert_shows(capture.screen("composer"), &format!("{PRODUCT} v{VERSION}"));
            assert_rows(capture.screen("composer"), &[(2, header.clone())], &context);
            assert_rows(screen, &[(2, header)], &context);
        } else {
            // Check every notice before the login result scrolls the first one away.
            let rows = capture.screen("composer")["rows"].strings();
            assert!(rows.contains(&header), "{context}");
            let mut notices = Vec::new();
            let mut at = 0;
            while at < rows.len() {
                if let Some(body) = rows[at].strip_prefix("∷ ") {
                    let mut shown = body.to_owned();
                    at += 1;
                    while let Some(body) = rows.get(at).and_then(|text| text.strip_prefix("  ")) {
                        shown.push_str(body);
                        at += 1;
                    }
                    notices.push(shown);
                } else {
                    at += 1;
                }
            }
            let expected_notices: Vec<String> =
                ["Anthropic", "OpenAI", "Antigravity", "OpenCode Go"]
                    .iter()
                    .map(|name| {
                        format!(
                            "Couldn't read your saved {name} key: {}: {why}",
                            file.display()
                        )
                    })
                    .collect();
            assert_eq!(notices.len(), expected_notices.len(), "{context}");
            for (shown, expected) in notices.iter().zip(&expected_notices) {
                assert_eq!(unspaced(shown), unspaced(expected), "{context}");
            }
        }
        assert_shows(
            capture.screen("refused"),
            "Not logged in · Please run /login",
        );

        assert_no_key_on_screen(&capture, KEY);
        assert!(file.is_dir(), "{context}");
        assert_eq!(fs::read_dir(&file).unwrap().count(), 0, "{context}");
        for dir in [&probe.profile, &probe.home, &probe.temp, &workspace] {
            assert_no_key_in(dir, KEY);
        }
        assert_eq!(mock.finish().len(), 0, "{context}");
        probe.assert_no_provider_request();
    }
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
    assert_screen(capture.screen("shown"), &key_dialog(KEY_A, false), "dialog");
    assert_screen(
        capture.screen("focused"),
        &key_dialog(KEY_A, true),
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
        &key_dialog(KEY_B, false),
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

/// Entry 3, in an untrusted Workspace: the trust dialog comes first, and the key is asked about
/// only once the Workspace is trusted, as the comparator asks (evidence
/// e589b20d-e9ad-4c97-970f-7129ef15f93b). Declining trust ends the launch without asking about
/// the key or recording anything; accepting it asks, and Esc rejects the key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn trust_comes_before_the_environment_key() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let seeded = probe.seed_profile(&[]);
    let extra = [("ANTHROPIC_API_KEY", KEY_A.to_owned())];
    let trust = "Accessing workspace:";

    let declined = [
        wait_for("trust", trust),
        sleep("shown", 300),
        keys("decline", &["Enter"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &declined, &extra);
    assert_eq!(row(capture.screen("shown"), 2), format!(" {trust}"));
    assert_eq!(capture.exit_code(), 1);
    assert_no_key_dialog(&capture, "declined");
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), seeded);

    let accepted = [
        wait_for("trust", trust),
        keys("down", &["Down"]),
        keys("accept", &["Enter"]),
        wait_for("dialog", "Do you want to use this API key?"),
        sleep("shown", 300),
        keys("esc", &["Esc"]),
    ]
    .into_iter()
    .chain(composer_steps(None))
    .collect::<Vec<_>>();
    let capture = probe.launch_with(&[], &workspace, SIZE, &accepted, &extra);
    assert!(!row(capture.screen("trust"), 2).contains("Detected"));
    assert_screen(
        capture.screen("shown"),
        &key_dialog(KEY_A, false),
        "after trust",
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(probe.trusted_projects(), [forward(&workspace)]);
    let responses = &probe.global_state()["customApiKeyResponses"];
    assert_eq!(responses["approved"].array().len(), 1, "the seeded key");
    assert_eq!(responses["rejected"].array().len(), 1);
    assert_no_key_in(&probe.profile, KEY_A);
    probe.assert_no_provider_request();
}

/// Entry 3, with a project settings file that does not parse: the key is asked about before the
/// settings dialog, as the comparator asks (evidence e589b20d-e9ad-4c97-970f-7129ef15f93b).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_environment_key_is_asked_about_before_the_settings_dialog() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    fs::create_dir(workspace.join(".ryuzi")).unwrap();
    fs::write(
        workspace.join(r".ryuzi\settings.json"),
        "{\n  \"model\": \n}\n",
    )
    .unwrap();
    probe.seed_profile(&[&workspace]);
    let extra = [("ANTHROPIC_API_KEY", KEY_A.to_owned())];
    let steps = [
        wait_for("dialog", "Do you want to use this API key?"),
        sleep("shown", 300),
        keys("esc", &["Esc"]),
        wait_for("settings", "Settings Error"),
        keys("down", &["Down"]),
        keys("down-2", &["Down"]),
        keys("continue", &["Enter"]),
    ]
    .into_iter()
    .chain(composer_steps(None))
    .collect::<Vec<_>>();
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_screen(
        capture.screen("shown"),
        &key_dialog(KEY_A, false),
        "key dialog first",
    );
    assert_eq!(row(capture.screen("settings"), 2), "  Settings Error");
    assert_eq!(capture.exit_code(), 0);
    let responses = &probe.global_state()["customApiKeyResponses"];
    assert_eq!(responses["rejected"].array().len(), 1);
    probe.assert_no_provider_request();
}

/// Entry 3: Ctrl+C twice on the key dialog shows the comparator's hint, then ends the launch with
/// status 1, erasing the dialog and recording no answer (evidence
/// e589b20d-e9ad-4c97-970f-7129ef15f93b).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_twice_on_the_key_dialog_ends_the_launch_and_records_nothing() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let seeded = probe.seed_profile(&[&workspace]);
    let extra = [("ANTHROPIC_API_KEY", KEY_A.to_owned())];
    let steps = [
        wait_for("dialog", "Do you want to use this API key?"),
        sleep("shown", 300),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    let mut armed = key_dialog(KEY_A, false);
    armed[6].1 = "  Press Ctrl-C again to exit".into();
    assert_screen(capture.screen("ctrl-c-1"), &armed, "armed");
    assert_eq!(capture.exit_code(), 1);
    let after = capture.screen("after-exit");
    assert_screen(after, &[], "erased");
    assert_eq!(after["cursor"]["row"].integer(), 0);
    assert_eq!(after["cursor"]["col"].integer(), 0);
    assert!(after["cursor"]["visible"].bool());
    assert_eq!(fs::read(probe.global_state_path()).unwrap(), seeded);
    probe.assert_no_provider_request();
}

/// The row after the last row of `screen` that reads `echo`.
fn result_of(screen: &Json, echo: &str) -> String {
    let rows = screen["rows"].array().len();
    let at = (0..rows)
        .rev()
        .find(|&index| row(screen, index) == echo)
        .unwrap_or_else(|| panic!("{echo:?} is not shown: {:#?}", screen["rows"]));
    row(screen, at + 1)
}

/// ADR 0035 (fixtures/access/status-and-logout-interactive-120x40.json for the line): with a key
/// selected at `/login` or loaded as the default on relaunch, bare `/logout` disconnects the
/// active Provider and shows the comparator's line as its result. The transcript
/// stays, header row 2 loses the Model, the shell goes on and the next prompt sends nothing.
/// `/logout anthropic` gives the same line; afterwards `auth status` finds no key, and bare `auth
/// logout` keeps its measured bytes.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_bare_logout_disconnects_the_active_provider_and_keeps_the_session() {
    const LINE: &str = "Successfully logged out from your Anthropic account.";
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
    let extra = [
        ("ANTHROPIC_API_KEY", String::new()),
        ("ANTHROPIC_BASE_URL", mock.base_url()),
    ];
    for logout in [true, false] {
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("login", "/login anthropic"),
            sleep("typed", 300),
            keys("login-enter", &["Enter"]),
            wait_for("methods", "Sign in to Anthropic"),
            text("choose-key", "2"),
            wait_for("label", "Name this account"),
            text("account", "default"),
            keys("label-enter", &["Enter"]),
            wait_for("asked", "Anthropic key for default"),
            paste("key", KEY),
            sleep("pasted", 300),
            keys("save", &["Enter"]),
            wait_for("saved", "Select model"),
            keys("close-picker", &["Esc"]),
        ];
        if logout {
            steps.extend([
                text("logout", "/logout"),
                keys("logout-enter", &["Enter"]),
                wait_for("logged-out", LINE),
            ]);
        }
        steps.extend([
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ]);
        let signed_in = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        assert_eq!(signed_in.exit_code(), 0);
        assert_no_key_on_screen(&signed_in, KEY);
    }
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("model", &format!("/model {MODEL}")),
        sleep("model-typed", 300),
        keys("model-enter", &["Enter"]),
        wait_for("model-set", "Set model to"),
        text("prompt", "Reply with one line."),
        sleep("prompt-typed", 300),
        keys("send", &["Enter"]),
        wait_for("replied", "Mock reply."),
        text("logout", "/logout"),
        sleep("logout-typed", 300),
        keys("logout-enter", &["Enter"]),
        wait_for("logged-out", LINE),
        text("again", "Second prompt."),
        sleep("again-typed", 300),
        keys("again-enter", &["Enter"]),
        wait_for("refused", "No model selected"),
        text("named", "/logout anthropic"),
        sleep("named-typed", 300),
        keys("named-enter", &["Enter"]),
        wait_for("named-done", "❯ /logout anthropic"),
        sleep("named-settled", 500),
        keys("exit-1", &["Ctrl+C"]),
        keys("exit-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    let model_row = format!("{} {MODEL} · API Usage Billing", LOGO[1]);
    assert_rows(capture.screen("replied"), &[(2, model_row)], "before");
    let screen = capture.screen("logged-out");
    assert_eq!(result_of(screen, "❯ /logout"), format!("  ⎿ \u{a0}{LINE}"));
    assert_rows(screen, &[(2, LOGO[1].trim_end().into())], "header");
    for kept in [
        &format!("❯ /model {MODEL}"),
        "❯ Reply with one line.",
        "● Mock reply.",
    ] {
        assert_shows(screen, kept);
    }
    assert_eq!(
        result_of(capture.screen("refused"), "❯ Second prompt."),
        "  ⎿ \u{a0}No model selected · Run /model to choose one"
    );
    assert_eq!(
        result_of(capture.screen("named-settled"), "❯ /logout anthropic"),
        format!("  ⎿ \u{a0}{LINE}")
    );
    assert_no_key_on_screen(&capture, KEY);
    let requests = mock.finish();
    assert_eq!(api_keys(&requests), [KEY]);
    let saved = fs::read_to_string(probe.profile.join("credentials.json")).unwrap();
    assert_eq!(Json::parse(&saved), Json::parse("{}"));

    let status = probe.run_piped_with(&["auth", "status", "--text"], &workspace, &extra);
    assert_eq!(
        String::from_utf8_lossy(&status.stdout),
        "Not logged in. Run /login in ryuzi to authenticate.\n"
    );
    assert_eq!(status.status.code(), Some(1));
    let logout = probe.run_piped_with(&["auth", "logout"], &workspace, &extra);
    assert_eq!(String::from_utf8_lossy(&logout.stdout), format!("{LINE}\n"));
    assert_eq!(String::from_utf8_lossy(&logout.stderr), "");
    assert_eq!(logout.status.code(), Some(0));
    probe.assert_no_provider_request();
}

/// The two keys go only to the masked form. A loopback Turn on the existing
/// Model gives the journal and export real content to check (ADR 0054).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_keys_are_masked_reopened_and_removed_individually() {
    const HOME: &str = "test-go-key-personal-invented-home0001";
    const WORK: &str = "test-go-key-business-invented-work0002";
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Local test reply.");
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.into()),
        ("OPENCODE_API_KEY", "test-go-key-environment".into()),
        ("RYUZI_LIVE_OPENCODE_GO_KEY", "test-go-key-live-only".into()),
    ];
    let launch = |mut steps: Vec<Step>| {
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
        assert_eq!(capture.exit_code(), 0);
        for key in [HOME, WORK] {
            assert_no_key_on_screen(&capture, key);
            for part in parts(key) {
                assert!(!String::from_utf8_lossy(capture.output_after("command")).contains(part));
            }
            for dir in [&probe.profile, &probe.home, &probe.temp, &workspace] {
                assert_no_key_in(dir, key);
            }
        }
        capture
    };
    let accounts = || {
        let output = probe.run_piped_with(&["auth", "accounts", "opencode-go"], &workspace, &extra);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let rows = String::from_utf8(output.stdout).unwrap();
        assert_eq!(rows.lines().count(), 1);
        assert!(rows.starts_with("* home  opencode-go  api_key  "));
    };
    let first = launch(vec![
        wait_for("composer", MODEL),
        text("command", "/connect"),
        keys("open", &["Enter"]),
        wait_for("providers", "OpenCode Go · Not signed in · 0 saved"),
        text("go", "5"),
        wait_for("methods", "OpenCode account"),
        keys("personal", &["Down", "Enter"]),
        wait_for("label", "Name this account"),
        text("home", "home"),
        keys("enter", &["Enter"]),
        wait_for("key", "OpenCode Go key for home"),
        paste("paste", HOME),
        wait_for("masked", &"•".repeat(HOME.len())),
        keys("save", &["Enter"]),
        wait_for("picker", "OpenCode Go · home"),
        keys("close", &["Esc"]),
        text("list", "/login opencode-go"),
        keys("accounts", &["Enter"]),
        wait_for("default", "home · API key · ✔ In use here · User default"),
        keys("add", &["Up", "Enter"]),
        wait_for("add-methods", "OpenCode account"),
        keys("add-personal", &["Down", "Enter"]),
        wait_for("another", "Name this account"),
        text("work", "work"),
        keys("next", &["Enter"]),
        wait_for("second", "OpenCode Go key for work"),
        paste("paste-work", WORK),
        keys("save-work", &["Enter"]),
        wait_for("using-work", "OpenCode Go · work"),
        keys("close-picker", &["Esc"]),
        text("prompt", "Keep this history."),
        keys("send", &["Enter"]),
        wait_for("reply", "Local test reply."),
        text("export", "/export saved.txt"),
        keys("write", &["Enter"]),
        wait_for("exported", "Conversation exported to"),
    ]);
    assert_shows(
        first.screen("providers"),
        "OpenCode Free · Public catalog · 0 saved",
    );
    assert_eq!(mock.finish().len(), 1);
    assert!(fs::read_to_string(workspace.join("saved.txt"))
        .unwrap()
        .contains("Local test reply."));
    assert!(tree(&probe.profile.join("projects"))
        .iter()
        .any(|path| path.ends_with(".jsonl")));
    let status = probe.run_piped_with(&["auth", "status", "--text"], &workspace, &extra);
    assert!(status.stderr.is_empty());
    let status = String::from_utf8(status.stdout).unwrap();
    assert!(status.contains("OpenCode Go API key: /login managed key"));
    for key in [HOME, WORK] {
        assert!(parts(key).iter().all(|part| !status.contains(part)));
    }
    launch(vec![
        wait_for("composer", MODEL),
        text("command", "/login opencode-go"),
        keys("open", &["Enter"]),
        wait_for("reopened", "home · API key · ✔ In use here · User default"),
        keys("work", &["Down"]),
        text("delete", "d"),
        wait_for("confirm", "Remove saved sign-in for work?"),
        keys("remove", &["Down", "Enter"]),
        wait_for("removed", "Removed saved sign-in for work."),
        keys("back", &["Esc", "Esc"]),
    ]);
    accounts();
    launch(vec![
        wait_for("composer", MODEL),
        text("command", "/login opencode-go work"),
        keys("open", &["Enter"]),
        wait_for("key", "Paste your OpenCode Go (work) API key"),
        paste("paste", WORK),
        keys("save", &["Enter"]),
        wait_for("picker", "OpenCode Go · work"),
        keys("close", &["Esc"]),
        text("logout", "/logout opencode-go work"),
        keys("disconnect", &["Enter"]),
        wait_for("deleted", "Disconnected opencode-go account work locally."),
        text("check", "/login opencode-go"),
        keys("list", &["Enter"]),
        wait_for("remaining", "home · API key · User default"),
        keys("back", &["Esc", "Esc"]),
    ]);
    accounts();
    probe.assert_no_provider_request();
}

/// Entry 5: bare `/login` lists the Providers in the pattern of the comparator's method menu,
/// one numbered row per Provider of the build with its state, replacing the composer and its
/// footer; Down moves the focus; Esc closes it with 'Login interrupted'. Nothing is saved or
/// sent.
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
    // The comparator's login menu (fixtures/access/login-menu-cancel-120x40.json) lists three
    // account methods. ADRs 0061 and 0084 give five Providers, still anchored at row 39.
    let menu = |focus: usize| {
        let option = |index: usize, name: &str, state: &str| {
            let marker = if index == focus { '❯' } else { ' ' };
            format!("  {marker} {}. {name} · {state} · 0 saved", index + 1)
        };
        vec![
            (26, "▔".repeat(SIZE.0)),
            (27, "  Login".into()),
            (28, String::new()),
            (
                29,
                "  Ryuzi adds access to one provider at a time. A key you enter is saved for this \
                 Windows account only."
                    .into(),
            ),
            (30, String::new()),
            (31, "  Select a provider:".into()),
            (32, String::new()),
            // Probe supplies an approved environment key, as in login-menu-cancel.
            (33, option(0, "Anthropic", "Environment key · API key")),
            (34, option(1, "OpenAI", "Not signed in")),
            (35, option(2, "Antigravity", "Not signed in")),
            (36, option(3, "OpenCode Free", "Public catalog")),
            (37, option(4, "OpenCode Go", "Not signed in")),
            (38, String::new()),
            (39, "  Esc to cancel".into()),
        ]
    };
    assert_rows(capture.screen("menu"), &menu(0), "menu");
    assert_rows(capture.screen("wrapped"), &menu(1), "Down moves to OpenAI");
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
