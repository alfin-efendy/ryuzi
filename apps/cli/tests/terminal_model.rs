//! The Active Model's display on a Windows pseudo console, driven through
//! `tools/conpty-capture` (seam S2): fixtures/terminal/model-origin-display.json,
//! fixtures/selection/env-model-120x40.json and launch-model-flag-120x40.json after Ryuzi's
//! substitutions (ADR 0001, ADR 0005, ADR 0018). Header row 2 shows the Active Model's ID and the
//! billing label of its credential; the notice under the header names the project settings file
//! only when that file supplied the Model, and Ctrl+O shows it in the detailed transcript. The
//! comparator's auto-mode notice and effort row are other entries' (ADR 0018), so the
//! origin notice is the only one and takes row 5, as on the comparator when it is the only one
//! (evidence 9073b279-a8ab-44a8-8a15-b92411b8c6d4, a-project-haiku).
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
    assert_rows, assert_screen, composer_header, keys, paste, sleep, text, wait_exit, wait_for,
    wait_gone, Probe, Step, LOGO, PRODUCT, VERSION,
};

const COLUMNS: usize = 120;
const ROWS: usize = 40;
const BILLING: &str = "API Usage Billing";
const DETAILED_FOOTER: &str = "  Showing detailed transcript · ctrl+o to toggle";

fn rule() -> String {
    "─".repeat(COLUMNS)
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn model_picker_offers_opencode_free_before_connect() {
    use common::shell::{exit_by_ctrl_c_twice, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        raw("open", "/model\r"),
        wait_for("picker", "Select model"),
        wait_for("unavailable", "Catalog unavailable"),
        keys("cancel", &["Esc"]),
        raw("status", "/status\r"),
        wait_for("empty", "No model selected"),
        keys("close", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_unsetting(
        &[],
        &ws,
        (COLUMNS, ROWS),
        &steps,
        (&[("HTTPS_PROXY", proxy.base_url())], &["ANTHROPIC_API_KEY"]),
    );
    assert_eq!(capture.exit_code(), 0);
    proxy.assert_opencode_tunnels(1);
    probe.assert_no_provider_request();
    let picker = capture.screen("picker")["rows"].strings().join("\n");
    assert!(picker.contains("OpenCode Free · Public"), "{picker}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn model_picker_routes_only_the_two_submitted_prompts() {
    use common::shell::{exit_by_ctrl_c_twice, raw};

    for renderer in ["fullscreen", "default"] {
        let probe = Probe::new();
        let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(&format!(
            r#"{{"theme":"auto","tui":"{renderer}","model":"anthropic::other"}}"#
        ));
        let mock = MockProvider::start_with(
            &probe.dir("mock"),
            &[
                "--respond",
                "reply:First reply.",
                "--respond",
                "reply:Second reply.",
            ],
        );
        let mut steps = vec![
            wait_for("ready", "original"),
            raw("open", "/model\r"),
            wait_for("picker", "Catalog unavailable"),
            wait_gone("loaded", "Reloading catalogs"),
            keys("cancel", &["Down", "Esc"]),
            wait_for("kept", "Kept model as original"),
            raw("first", "First prompt.\r"),
            wait_for("answered", "First reply."),
            raw("again", "/model\r"),
            wait_for("populated", "Select model"),
            keys("choose", &["Down", "Enter"]),
            // A reply ended less than five minutes ago, so the switch asks first
            // (fixtures/selection/model-picker-populated-120x40.json).
            wait_for("asked", "Switch model?"),
            keys("confirm", &["Enter"]),
            wait_for("set", "Set model to other"),
            raw("second", "Second prompt.\r"),
            wait_for("done", "Second reply."),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(
            &["--model", "anthropic::original"],
            &ws,
            (COLUMNS, ROWS),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("HTTPS_PROXY", proxy.base_url()),
            ],
        );
        proxy.assert_opencode_tunnels(1);
        assert_eq!(capture.exit_code(), 0);
        // classic-renderer-panels-80x24.json records /model at 80x24. Here we
        // check the same plain rule at 120x40 alongside model-picker-empty-120x40.
        let top = if renderer == "fullscreen" {
            "▔".repeat(COLUMNS)
        } else {
            rule()
        };
        for label in ["picker", "populated"] {
            let rows = capture.screen(label)["rows"].strings();
            assert!(
                rows.windows(2)
                    .any(|pair| pair[0] == top && pair[1].trim_end() == "  Select model"),
                "{renderer} {label}: /model picker rule"
            );
        }
        let mut requests = mock.finish();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests.remove(0)["path"].str(), "/v1/models");
        let models: Vec<_> = requests
            .iter()
            .map(|r| Json::parse(r["bodyUtf8"].str())["model"].str().to_owned())
            .collect();
        assert_eq!(models, ["original", "other"], "{renderer}");
        assert!(!requests[1]["bodyUtf8"].str().contains("/model"));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn effort_panel_applies_on_enter_and_keeps_the_previous_level_on_escape() {
    use common::shell::{exit_by_ctrl_c_twice, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(
        r#"{"theme":"auto","tui":"fullscreen","modelSettings":{"anthropic::original":{
            "effortLevels":["low","medium","high","xhigh","max"],"defaultEffort":"medium"
        }}}"#,
    );
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:First reply.",
            "--respond",
            "reply:Second reply.",
        ],
    );
    let mut steps = vec![
        wait_for("ready", "original"),
        raw("open", "/effort\r"),
        wait_for("panel", "Effort"),
        keys("apply", &["Right", "Enter"]),
        wait_for(
            "chosen",
            "Set effort level to high (saved as your default for new sessions)",
        ),
        raw("first", "First prompt.\r"),
        wait_for("answered", "First reply."),
        raw("reopen", "/effort\r"),
        wait_for("again", "Effort"),
        keys("cancel", &["Right", "Esc"]),
        wait_for("kept", "Cancelled"),
        raw("second", "Second prompt.\r"),
        wait_for("done", "Second reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", "anthropic::original"],
        &ws,
        (COLUMNS, ROWS),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    for request in requests {
        let body = Json::parse(request["bodyUtf8"].str());
        assert_eq!(body["output_config"]["effort"].str(), "high");
    }
    for label in ["panel", "again"] {
        assert_rows(capture.screen(label), &[(32, "  Effort".into())], label);
    }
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
    rows.push((39, common::shell::DEFAULT_FOOTER.into()));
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
    // fixtures/terminal/model-origin-display.json, project wins: the launch shows the
    // recorded high effort, and Ctrl+O ends it.
    let mut idle = composer.clone();
    if context == "project wins" {
        idle.push((35, format!("{:>118}", "● high · /effort")));
    }
    assert_screen(capture.screen("idle"), &idle, context);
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

/// ADR 0036: a `--model` that names no Model still opens the shell, as the comparator opens its own
/// (evidence cf36ea9b-91af-4e49-8525-f345a1740034, x-model-unknown-provider), with no Model on
/// header row 2; a prompt is refused in Ryuzi's own words and nothing is sent, where the comparator
/// sends it (ADR 0001's '<provider-id>::<model-id>' form).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_model_option_on_an_unknown_provider_opens_the_shell_and_refuses_a_prompt() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let capture = probe.launch_with(
        &["--model", "nowhere::some-model"],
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
        &[],
    );
    let shown = workspace.to_string_lossy().into_owned();
    let mut rows = composer_header(1, COLUMNS, &shown);
    rows.extend([
        (6, "❯ Hello.".to_owned()),
        (7, "  ⎿ \u{a0}Not logged in to provider: nowhere".to_owned()),
        (36, rule()),
        (37, "❯\u{a0}".to_owned()),
        (38, rule()),
        (39, common::shell::DEFAULT_FOOTER.into()),
    ]);
    assert_screen(capture.screen("refused"), &rows, "refused");
    assert_eq!(capture.exit_code(), 0);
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

/// A prompt to a configured Model without Provider access is echoed and refused in the
/// comparator's words, which both targets showed on rows 6 and 7 (evidence
/// b3e62910-7893-4e11-94e4-2ef709f620f0 and cf36ea9b-91af-4e49-8525-f345a1740034, x-no-key-prompt),
/// and nothing is sent.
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

/// ADR 0036 keeps the launch-configured Model when sign-in connects the Provider
/// that serves it. Saving the key opens the picker with header row 2 unchanged.
/// The next prompt goes to the loopback mock with the configured ID.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_login_keeps_a_configured_model_the_provider_serves() {
    const KEY: &str = "sk-ant-api03-p06-login-rule-key-NOT-REAL-abcdefghijklmnopqrstuvwxyz0123";
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
    let capture = probe.launch_with(
        &["--model", "claude-haiku-4-5"],
        &workspace,
        (COLUMNS, ROWS),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("idle", 400),
            text("login", "/login anthropic default"),
            sleep("typed", 300),
            keys("login-enter", &["Enter"]),
            wait_for("asked", "Paste your Anthropic (default) API key"),
            paste("key", KEY),
            sleep("pasted", 300),
            keys("save", &["Enter"]),
            wait_for("saved", "Select model"),
            keys("close-picker", &["Esc"]),
            text("prompt", "Reply with one line."),
            keys("send", &["Enter"]),
            wait_for("answered", "Mock reply."),
            sleep("settled", 600),
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ],
        &[
            ("ANTHROPIC_API_KEY", String::new()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let header = format!("{} claude-haiku-4-5 · {BILLING}", LOGO[1]);
    assert_rows(
        capture.screen("idle"),
        &[(2, header.clone())],
        "before the login",
    );
    assert_rows(
        capture.screen("saved"),
        &[
            (2, header.clone()),
            (6, "❯ /login anthropic default".into()),
            (
                7,
                "  ⎿ \u{a0}Saved anthropic account default. Using it for this Session.".into(),
            ),
        ],
        "after the login",
    );
    assert_rows(
        capture.screen("settled"),
        &[(2, header)],
        "after the prompt",
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 1, "{requests:?}");
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    assert_eq!(body["model"].str(), "claude-haiku-4-5");
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn catalog_on_open_reaches_the_loopback_provider() {
    use common::shell::{exit_by_ctrl_c_twice, raw};
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let mut steps = vec![
        wait_for("ready", "for shortcuts"),
        raw("open", "/model\r"),
        wait_for("picker", "Select model"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("dismiss", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("HTTPS_PROXY", proxy.base_url()),
        ],
    );
    proxy.assert_opencode_tunnels(1);
    let requests = mock.finish();
    assert_eq!(
        requests.len(),
        1,
        "{:?}",
        capture.screen("picker")["rows"].strings()
    );
    assert_eq!(requests[0]["path"].str(), "/v1/models");
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn catalog_on_open_restores_effort_before_the_loopback_reply() {
    use common::shell::{exit_by_ctrl_c_twice, raw};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    fn reply(server: &TcpListener, id: &str) {
        use std::time::{Duration, Instant};
        let until = Instant::now() + Duration::from_secs(5);
        let mut socket = loop {
            if let Ok((socket, _)) = server.accept() {
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                break BufReader::new(socket);
            }
            assert!(Instant::now() < until, "missing catalog GET");
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut line = String::new();
        socket.read_line(&mut line).unwrap();
        assert!(line.starts_with("GET /v1/models "));
        while line != "\r\n" {
            line.clear();
            assert_ne!(socket.read_line(&mut line).unwrap(), 0);
        }
        let body = serde_json::json!({"data":[{
            "id":id, "effortLevels":["low","high"], "defaultEffort":"high", "betas":["unused"]
        }]})
        .to_string();
        write!(socket.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    }

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let extra = [
        (
            "ANTHROPIC_BASE_URL",
            format!("http://{}", server.local_addr().unwrap()),
        ),
        ("HTTPS_PROXY", proxy.base_url()),
    ];
    for id in ["previous", "replacement"] {
        let mut steps = vec![
            wait_for("ready", "for shortcuts"),
            raw("open", "/model\r"),
            wait_for("picker", "Select model"),
            wait_for("loaded", id),
            wait_gone("settled", "Reloading catalogs"),
            keys("dismiss", &["Esc"]),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_observed(&[], &ws, (120, 40), &steps, &extra, |record| {
            if record["label"].str() == "picker" {
                reply(&server, id);
            }
        });
        let before = capture.screen("picker")["rows"].strings().join("\n");
        assert!(before.contains("Reloading"), "{before}");
        if id == "replacement" {
            assert!(
                before.contains(". previous") && before.contains("High effort (default)"),
                "{before}"
            );
            assert!(!capture.screen("loaded")["rows"]
                .strings()
                .join("\n")
                .contains(". previous"));
        }
        assert!(server.accept().is_err());
        let cache = fs::read_to_string(probe.profile.join("model-catalogs.json")).unwrap();
        assert!(!cache.contains("unused"));
        assert!(
            serde_json::from_str::<serde_json::Value>(&cache).unwrap()["anthropic"]["fetchedAt"]
                .as_u64()
                .unwrap()
                > 0
        );
    }
    proxy.assert_opencode_tunnels(2);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn configured_and_typed_models_do_not_request_a_catalog() {
    use common::shell::{exit_by_ctrl_c_twice, raw};
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"model":"anthropic::configured"}"#);
    let mut steps = vec![
        wait_for("ready", "configured"),
        raw("choose", "/model anthropic::typed\r"),
        wait_for("selected", "Set model to typed"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    probe.launch(&ws, (120, 40), &steps);
    probe.assert_no_provider_request();
}

/// Answers every `GET /v1/models` on a loopback port with the Models `ids`.
fn serve_catalog(ids: Vec<String>) -> String {
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let data: Vec<_> = (ids.iter())
        .map(|id| serde_json::json!({"id": id, "effortLevels": ["low", "high"], "defaultEffort": "high"}))
        .collect();
    let body = serde_json::json!({ "data": data }).to_string();
    std::thread::spawn(move || {
        for socket in server.incoming() {
            let mut socket = BufReader::new(socket.unwrap());
            let mut line = String::new();
            while line != "\r\n" {
                line.clear();
                if socket.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
            }
            let _ = write!(socket.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    url
}

/// f02-terminal-interaction R22, fixtures/terminal/dialog-option-clicks-120x40.json: the cases
/// `ml-more`, `ml-up`, `ml-moredrag`, `ml-first`, `ml-last` and `ml-d`, over Ryuzi's own Models.
/// The list ends one row higher than the recorded one, for Ryuzi's second hint row, and its last
/// page holds Ryuzi's rows for OpenCode Free and the Combos under the Models.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_on_a_more_row_pages_a_long_model_list() {
    use common::shell::{exit_by_ctrl_c_twice, raw, row};

    let fixture = common::fixture("terminal/dialog-option-clicks-120x40.json");
    let column = |name: &str| {
        let case = fixture["cases"].array().iter();
        let case = case.clone().find(|case| case["name"].str() == name);
        case.unwrap_or_else(|| panic!("no case {name}"))["cell"][1].integer()
    };
    let report = |button: i64, at: i64, column: i64, end: char| {
        format!("\x1b[<{button};{};{}{end}", column + 1, at + 1)
    };
    let click = |name: &str, at: i64| {
        report(0, at, column(name), 'M') + &report(0, at, column(name), 'm')
    };

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"theme":"auto","model":"anthropic::row-01"}"#);
    let url = serve_catalog((1..=20).map(|n| format!("row-{n:02}")).collect());
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");

    let mut steps = vec![wait_for("ready", "for shortcuts")];
    // Opens the picker and waits out the time in which it takes no click.
    let open = |steps: &mut Vec<Step>, label: &str| {
        steps.extend([
            raw(&format!("{label}-open"), "/model\r"),
            wait_for(&format!("{label}-shown"), "Select model"),
            wait_gone(&format!("{label}-loaded"), "Reloading catalogs"),
            sleep(&format!("{label}-settled"), 500),
        ]);
    };
    let downs = ["Down"; 10];

    open(&mut steps, "first");
    // ml-moredrag: a drag along the row selects and pages nothing.
    let drag = report(0, 34, column("ml-moredrag"), 'M')
        + &report(32, 34, 20, 'M')
        + &report(0, 34, 20, 'm');
    steps.extend([
        raw("drag", &drag),
        sleep("dragged", 600),
        raw("more", &click("ml-more", 34)),
        wait_for("paged", "↑ 10 more"),
        keys("close", &["Esc"]),
    ]);
    open(&mut steps, "up");
    steps.extend([
        keys("to-eleven", &downs),
        wait_for("middle", "↑ 1 more"),
        raw("back", &click("ml-up", 23)),
        wait_for("paged-back", "❯ 10. row-10"),
        keys("close-back", &["Esc"]),
    ]);
    open(&mut steps, "one");
    steps.extend([
        keys("down-one", &downs),
        wait_for("at-first", "↑ 1 more"),
        raw("first", &click("ml-first", 24)),
        wait_for("chose-first", "Set model to row-02"),
    ]);
    open(&mut steps, "two");
    steps.extend([
        keys("down-two", &downs[1..]),
        wait_for("at-last", "❯ 11. row-11"),
        raw("last", &click("ml-last", 33)),
        wait_for("chose-last", "Set model to row-11"),
    ]);
    open(&mut steps, "three");
    steps.extend([
        keys("up", &["Up"]),
        wait_for("at-ten", "❯ 10. row-10"),
        raw("d", &click("ml-d", 28)),
        wait_for("chose-d", "Set model to row-06"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (COLUMNS, ROWS),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", url),
            ("HTTPS_PROXY", proxy.base_url()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    proxy.finish();

    let at = |label: &str, index: usize| row(capture.screen(label), index).trim_end().to_owned();
    assert_eq!(at("first-settled", 34), "    ↓ 10 more");
    assert!(at("first-settled", 24).starts_with("  ❯ 1. row-01"));
    assert!(at("first-settled", 33).starts_with("    10. row-10"));
    assert_eq!(at("dragged", 34), "    ↓ 10 more");
    assert!(at("dragged", 24).starts_with("  ❯ 1. row-01"));
    assert_eq!(at("paged", 19), "    ↑ 10 more");
    assert!(at("paged", 20).starts_with("  ❯ 11. row-11"));
    assert!(at("paged", 29).starts_with("    20. row-20"));
    assert_eq!(at("middle", 23), "    ↑ 1 more");
    assert_eq!(at("middle", 34), "    ↓ 9 more");
    assert!(at("middle", 24).starts_with("    2. row-02"));
    assert!(at("middle", 33).starts_with("  ❯ 11. row-11"));
    assert_eq!(at("paged-back", 34), "    ↓ 10 more");
    assert!(at("paged-back", 33).starts_with("  ❯ 10. row-10"));
    assert!(at("at-ten", 28).starts_with("    6. row-06"));
    // Paging saved nothing: the three clicks on a Model did.
    assert_eq!(probe.settings()["model"].str(), "anthropic::row-06");
}
