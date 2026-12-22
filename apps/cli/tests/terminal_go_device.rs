//! Device authorization in the Login panel and its grant in print mode, with an isolated Windows
//! user profile.
#![cfg(windows)]
mod common;

use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, keys, post, text, tree, wait_for, wait_gone, Capture, Probe,
};
use ryuzi_engine::adapters::output::credentials::{Change, Dpapi, Protected};
use ryuzi_engine::application::chat::Credential;
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const GO: &str = "opencode-go";
const CURRENT: &str = "claude-sonnet-4-6";
const PRIVATE: [&str; 6] = [
    "test-device-private",
    "test-access-private",
    "test-refresh-private",
    "test-person@example.invalid",
    "test-org-private",
    "test-user-private",
];

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn screen(capture: &Capture, label: &str) -> String {
    capture.screen(label)["rows"].strings().join("\n")
}

fn workspace(probe: &Probe, suppressed: bool) -> PathBuf {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    if suppressed {
        fs::write(
            probe.profile.join("settings.json"),
            r#"{"skipOpenCodeGoUsageWarning":true}"#,
        )
        .unwrap();
    }
    workspace
}

/// Answers the synthetic Console and catalog until `task` ends, and returns the paths asked for.
fn console<T>(listener: &TcpListener, task: &thread::ScopedJoinHandle<'_, T>) -> Vec<String> {
    console_with(listener, task, |_, _| None)
}

fn console_with<T>(
    listener: &TcpListener,
    task: &thread::ScopedJoinHandle<'_, T>,
    respond: impl FnMut(&str, &[u8]) -> Option<(u16, serde_json::Value)>,
) -> Vec<String> {
    console_split(listener, task, respond).0
}

const CHAT: &str = "/inference/go/openai/v1/chat/completions";
const TOKEN: &str = "/console/auth/device/token";
const USAGE: &str = "/zen/go/v1/usage";
const CONFIG: &str = "/console/api/v2/config";
const MODELS: &str = "/inference/go/v1/models";
const SECOND: &str = "/second-prompt";

/// The body of a title request, which a typed prompt sends beside its Turn: the Active Model,
/// without tools. `None` for any other request.
fn title_request(path: &str, bytes: &[u8]) -> Option<serde_json::Value> {
    if path != CHAT {
        return None;
    }
    let body: serde_json::Value =
        serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap();
    body.get("tools").is_none().then_some(body)
}

/// What a title request the Console was given must be: for `model`, with the prompt's text.
fn assert_title_request(body: &serde_json::Value, model: &str, prompt: &str) {
    assert_eq!(body["model"], model, "{body}");
    assert!(body["messages"].to_string().contains(prompt), "{body}");
}

/// As [`console_with`], but the title requests of the shell's Turns are kept apart. Whether one
/// reaches the Console before its Turn ends depends on the threads, so a test lists the main
/// requests exactly and checks the title requests it is given. `respond` never sees a title
/// request: it gets the default reply, which carries no title and so refuses nothing.
fn console_split<T>(
    listener: &TcpListener,
    task: &thread::ScopedJoinHandle<'_, T>,
    mut respond: impl FnMut(&str, &[u8]) -> Option<(u16, serde_json::Value)>,
) -> (Vec<String>, Vec<serde_json::Value>) {
    let mut paths = vec![];
    let mut titles = vec![];
    while !task.is_finished() {
        let (mut socket, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => panic!("{e}"),
        };
        socket.set_nonblocking(false).unwrap();
        let mut reader = BufReader::new(&socket);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut head).unwrap(), 0);
        }
        let length = head
            .lines()
            .find_map(|s| s.strip_prefix("Content-Length: "))
            .map_or(0, |n| n.parse().unwrap());
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let path = head.split_whitespace().nth(1).unwrap();
        match title_request(path, &bytes) {
            Some(body) => titles.push(body),
            None => {
                paths.push(path.to_string());
                if let Some((status, reply)) = respond(path, &bytes) {
                    let reply = reply.to_string();
                    // One write: a step's POST stops reading after the status line.
                    let response = format!("HTTP/1.1 {status} reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len());
                    socket.write_all(response.as_bytes()).unwrap();
                    continue;
                }
            }
        }
        if path == "/inference/go/openai/v1/chat/completions" {
            assert!(head.contains(&format!("Authorization: Bearer {}\r\n", PRIVATE[1])));
            assert!(!head.contains(PRIVATE[2]));
            let reply = "data: {\"choices\":[{\"delta\":{\"content\":\"Hello from Go\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).unwrap();
            continue;
        }
        let reply = match path {
            "/console/auth/device/code" => json!({"device_code":PRIVATE[0],"user_code":"TEST-CODE","verification_uri_complete":"activate","expires_in":120,"interval":2}),
            "/console/auth/device/token" => json!({"access_token":PRIVATE[1],"refresh_token":PRIVATE[2],"expires_in":3600,"org_id":PRIVATE[4]}),
            "/console/api/user" => json!({"id":PRIVATE[5],"email":PRIVATE[3]}),
            "/console/api/orgs" => json!([{"id":PRIVATE[4],"name":"Workspace"}]),
            "/zen/go/v1/usage" => json!({}),
            "/console/api/v2/config" => json!({"providers":{"opencode-go":{"models":{"alias":{"disabled":true}}}}}),
            "/inference/go/v1/models" => json!({"object":"list","data":[{"id":"alias","name":"Wrong model"},{"id":"m1","name":"Allowed model"}]}),
            _ => panic!("unexpected request"),
        }.to_string();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).unwrap();
    }
    (paths, titles)
}

fn login(probe: &Probe, suppressed: bool) -> Capture {
    let workspace = workspace(probe, suppressed);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let extra = [
        (
            "RYUZI_TEST_GO_PORT",
            listener.local_addr().unwrap().port().to_string(),
        ),
        ("ANTHROPIC_MODEL", CURRENT.into()),
    ];
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("command", "/connect"),
        keys("open", &["Enter"]),
        wait_for("providers", "OpenCode Go · Not signed in"),
        text("go", "5"),
        wait_for("methods", "OpenCode account"),
        keys("device", &["Enter"]),
        wait_for("name", "Name this account"),
        text("label", "work"),
        keys("begin", &["Enter"]),
        wait_for("pending", "TEST-CODE"),
        wait_for("models", "Allowed model"),
        keys("close", &["Esc"]),
        wait_for("using", "Using it for this Session."),
        text("accounts", "/login opencode-go"),
        keys("reopen", &["Enter"]),
        wait_for("selected", "work · OpenCode account · ✔ In use here"),
        keys("back", &["Esc", "Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = thread::scope(|scope| {
        let task = scope.spawn(|| probe.launch_with(&[], &workspace, (120, 40), &steps, &extra));
        let paths = console(&listener, &task);
        let capture = task.join().unwrap();
        assert_eq!(
            paths,
            [
                "/console/auth/device/code",
                "/console/auth/device/token",
                "/console/api/user",
                "/console/api/orgs",
                "/zen/go/v1/usage",
                "/console/api/v2/config",
                "/inference/go/v1/models"
            ]
        );
        capture
    });
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
    capture
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_device_login_limits_picker_and_protects_the_grant() {
    let probe = Probe::new();
    let start = now();
    let capture = login(&probe, false);
    let methods = screen(&capture, "methods");
    assert!(
        methods.find("❯ OpenCode account").unwrap() < methods.find("OpenCode Go API key").unwrap()
    );
    let pending = screen(&capture, "pending");
    assert!(
        pending.contains("https://opencode.ai/console/activate")
            && pending.contains("Enter code: TEST-CODE")
    );
    assert!(pending.contains("Extra Usage") && pending.contains("restrict"));
    let picker = screen(&capture, "models");
    assert!(picker.contains("OpenCode Go · work") && !picker.contains("Wrong model"));
    let using = screen(&capture, "using");
    assert!(using.contains(CURRENT));
    assert_eq!(using.matches("Extra Usage").count(), 1);
    for label in ["models", "using", "selected"] {
        let shown = screen(&capture, label);
        assert!(!shown.contains("TEST-CODE") && !shown.contains("console/activate"));
    }
    for frame in capture.screens() {
        let rows = frame["rows"].strings().join("\n");
        assert!(PRIVATE.iter().all(|value| !rows.contains(value)));
    }
    let store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    let stored = store.named(GO, "work").unwrap();
    assert!(stored.revision.is_some() && stored.account_id.is_some());
    let grant = stored.authorization.unwrap();
    assert_eq!(grant["access_token"], PRIVATE[1]);
    assert_eq!(grant["refresh_token"], PRIVATE[2]);
    assert_eq!(grant["server"], "https://opencode.ai/console");
    assert_eq!(grant["user_id"], PRIVATE[5]);
    assert_eq!(grant["org_id"], PRIVATE[4]);
    assert_eq!(grant["org_name"], "Workspace");
    assert!((start + 3600..=now() + 3600).contains(&grant["expires_at"].as_u64().unwrap()));
    assert!(grant.get("email").is_none());
    for file in tree(&probe.profile) {
        let path = probe.profile.join(file);
        if path.is_file() {
            let bytes = fs::read(path).unwrap();
            let data = String::from_utf8_lossy(&bytes);
            assert!(PRIVATE.iter().all(|value| !data.contains(value)));
            assert!(!data.contains("TEST-CODE") && !data.contains("console/activate"));
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_device_warning_can_be_disabled_in_user_settings() {
    let probe = Probe::new();
    let capture = login(&probe, true);
    assert!(capture
        .screens()
        .all(|frame| !frame["rows"].strings().join("\n").contains("Extra Usage")));
}

fn save_account(probe: &Probe, expires: u64) {
    let grant = json!({
        "plan_provider":GO, "client_id":"opencode-cli", "access_token":PRIVATE[1],
        "refresh_token":PRIVATE[2], "expires_at":expires,
        "server":"https://opencode.ai/console", "user_id":PRIVATE[5],
        "org_id":PRIVATE[4], "org_name":"Workspace"
    });
    Protected::at(Some(probe.profile.join("credentials.json")), Dpapi)
        .change(
            GO,
            Change::Add("work", &Credential::oauth(grant, None).unwrap(), false),
        )
        .unwrap();
}

const RECONNECT: &str = "Reconnect OpenCode Console to continue. Use /connect.";
const PRINT_GO: &[&str] = &["-p", "--model", "opencode-go::m1", "Say hello"];

fn signed_out_status(refresh: bool) {
    let probe = Probe::new();
    let workspace = workspace(&probe, true);
    save_account(&probe, if refresh { 1 } else { now() + 3600 });
    let mut store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    let key = Credential::api_key("test-go-key-0001");
    store
        .change(GO, Change::Add("personal", &key, false))
        .unwrap();
    let personal = store.named(GO, "personal").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let extra = [
        ("RYUZI_TEST_GO_PORT", port.clone()),
        ("RYUZI_TEST_GO_USAGE_PORT", port),
        ("ANTHROPIC_MODEL", CURRENT.into()),
    ];
    let (out, paths) = thread::scope(|scope| {
        let task = scope.spawn(|| probe.run_piped_with(PRINT_GO, &workspace, &extra));
        let paths = console_with(&listener, &task, |path, _| match path {
            "/console/auth/device/token" => Some((400, json!({"error":"invalid_grant"}))),
            "/console/api/v2/config" => Some((401, json!({"_tag":"Unauthorized"}))),
            _ => None,
        });
        (task.join().unwrap(), paths)
    });
    if refresh {
        assert_eq!(paths, ["/console/auth/device/token"]);
    } else {
        assert_eq!(paths, ["/zen/go/v1/usage", "/console/api/v2/config"]);
    }
    let first = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && first.contains(RECONNECT),
        "{first}"
    );

    let status = probe.run_piped_with(&["auth", "status"], &workspace, &extra);
    let state: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    let go = state["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == GO)
        .unwrap();
    assert_eq!(go["loggedIn"], false);
    assert_eq!(go["error"], RECONNECT);
    let text_status = probe.run_piped_with(&["auth", "status", "--text"], &workspace, &extra);
    assert!(String::from_utf8_lossy(&text_status.stdout).contains(RECONNECT));
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("status", "/status"),
        keys("open", &["Enter"]),
        wait_for("diagnostics", "System diagnostics"),
        keys("close", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &extra);
    let shown = screen(&capture, "diagnostics");
    assert!(shown.contains(RECONNECT), "{shown}");
    for args in [PRINT_GO, &["usage", GO, "--account", "work"]] {
        let task_paths = thread::scope(|scope| {
            let task = scope.spawn(|| probe.run_piped_with(args, &workspace, &extra));
            let paths = console(&listener, &task);
            assert!(!task.join().unwrap().status.success());
            paths
        });
        assert!(task_paths.is_empty(), "{task_paths:?}");
    }
    if refresh {
        reconnect_and_print(&probe, &workspace, &extra, &listener);
    } else {
        // Status still identifies the affected sign-in after an explicit default change.
        store.change(GO, Change::Use("personal")).unwrap();
        let status = probe.run_piped_with(&["auth", "status"], &workspace, &extra);
        let state: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
        let go = state["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == GO)
            .unwrap();
        assert_eq!(go["loggedIn"], true);
        assert!(go.get("error").is_none());
        let accounts = go["accounts"].as_array().unwrap();
        let row = |name: &str| accounts.iter().find(|a| a["label"] == name).unwrap();
        assert_eq!(row("work")["error"], RECONNECT);
        assert!(row("personal").get("error").is_none());
        let text_status = probe.run_piped_with(&["auth", "status", "--text"], &workspace, &extra);
        assert!(String::from_utf8_lossy(&text_status.stdout)
            .lines()
            .any(|s| s.contains("work") && s.contains(RECONNECT)));
    }
    assert_eq!(store.named(GO, "personal").unwrap(), personal);
    probe.assert_no_provider_request();
}

fn reconnect_and_print(
    probe: &Probe,
    workspace: &std::path::Path,
    extra: &[(&'static str, String)],
    listener: &TcpListener,
) {
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("logout", "/logout opencode-go"),
        keys("remove", &["Enter"]),
        wait_for("removed", LOGGED_OUT),
        text("command", "/connect"),
        keys("open", &["Enter"]),
        wait_for("providers", "OpenCode Go ·"),
        text("go", "5"),
        wait_for("remaining", "personal · API key"),
        keys("add", &["Up", "Enter"]),
        wait_for("methods", "OpenCode account"),
        keys("device", &["Enter"]),
        wait_for("name", "Name this account"),
        text("label", "work"),
        keys("begin", &["Enter"]),
        wait_for("pending", "TEST-CODE"),
        wait_for("models", "Allowed model"),
        keys("close", &["Esc"]),
        wait_for("using", "Using it for this Session."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    thread::scope(|scope| {
        let task = scope.spawn(|| probe.launch_with(&[], workspace, (120, 40), &steps, extra));
        let paths = console(listener, &task);
        assert_eq!(task.join().unwrap().exit_code(), 0);
        assert_eq!(
            paths,
            [
                "/console/auth/device/code",
                "/console/auth/device/token",
                "/console/api/user",
                "/console/api/orgs",
                "/zen/go/v1/usage",
                "/console/api/v2/config",
                "/inference/go/v1/models"
            ]
        );
        let task = scope.spawn(|| probe.run_piped_with(PRINT_GO, workspace, extra));
        let paths = console(listener, &task);
        let reply = task.join().unwrap();
        assert!(reply.status.success());
        assert_eq!(
            paths,
            [
                "/zen/go/v1/usage",
                "/console/api/v2/config",
                "/inference/go/v1/models",
                "/inference/go/openai/v1/chat/completions"
            ]
        );
        assert_eq!(
            String::from_utf8_lossy(&reply.stdout).trim(),
            "Hello from Go"
        );
    });
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_signed_out_refresh_survives_restart() {
    signed_out_status(true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_signed_out_config_survives_restart() {
    signed_out_status(false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_signed_out_during_catalog_reload_shows_reconnect() {
    check_catalog_challenge(401, json!({"_tag":"Unauthorized"}), RECONNECT);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_sso_during_catalog_reload_requests_sso() {
    check_catalog_challenge(
        403,
        json!({"_tag":"SsoRequired","orgId":PRIVATE[4],"connectionId":"test-private"}),
        "Sign in with SSO again",
    );
}

fn check_catalog_challenge(status: u16, body: serde_json::Value, message: &str) {
    let probe = Probe::new();
    let workspace = workspace(&probe, true);
    save_account(&probe, now() + 3600);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("HTTPS_PROXY", proxy.base_url()),
        (
            "RYUZI_TEST_GO_PORT",
            listener.local_addr().unwrap().port().to_string(),
        ),
        ("ANTHROPIC_MODEL", CURRENT.into()),
    ];
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("list", "/model"),
        keys("open", &["Enter"]),
        wait_for("picker", "OpenCode Go"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("close", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = thread::scope(|scope| {
        let task = scope.spawn(|| probe.launch_with(&[], &workspace, (120, 40), &steps, &extra));
        let paths = console_with(&listener, &task, |path, _| {
            (path == "/console/api/v2/config").then(|| (status, body.clone()))
        });
        assert_eq!(paths, ["/zen/go/v1/usage", "/console/api/v2/config"]);
        task.join().unwrap()
    });
    let shown = screen(&capture, "loaded");
    assert!(shown.contains(message), "{shown}");
    proxy.assert_opencode_tunnels(1);
    assert_eq!(mock.finish().len(), 1);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_signed_out_challenge_unsets_the_model_and_keeps_local_logout() {
    let probe = Probe::new();
    let workspace = workspace(&probe, true);
    save_account(&probe, now() + 3600);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("HTTPS_PROXY", proxy.base_url()),
        (
            "RYUZI_TEST_GO_PORT",
            listener.local_addr().unwrap().port().to_string(),
        ),
        ("ANTHROPIC_MODEL", CURRENT.into()),
    ];
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("list", "/model"),
        keys("open", &["Enter"]),
        wait_for("catalog", "Allowed model"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("close", &["Esc"]),
        text("model", "/model opencode-go::m1"),
        keys("select", &["Enter"]),
        wait_for("active", "Set model to m1"),
        text("prompt", "First synthetic prompt"),
        keys("send", &["Enter"]),
        wait_for("failed", "OpenCode Go HTTP 403"),
        text("status", "/status"),
        keys("show", &["Enter"]),
        wait_for("diagnostics", "System diagnostics"),
        keys("back", &["Esc"]),
        text("logout", "/logout opencode-go"),
        keys("confirm", &["Enter"]),
        wait_for("removed", LOGGED_OUT),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let (paths, titles, capture) = thread::scope(|scope| {
        let task = scope.spawn(|| probe.launch_with(&[], &workspace, (120, 40), &steps, &extra));
        let mut challenged = false;
        let (paths, titles) = console_split(&listener, &task, |path, _| match path {
            CHAT => {
                challenged = true;
                Some((403, json!({})))
            }
            "/console/api/v2/config" if challenged => Some((401, json!({"_tag":"Unauthorized"}))),
            _ => None,
        });
        (paths, titles, task.join().unwrap())
    });
    assert_eq!(
        paths,
        [
            "/zen/go/v1/usage",
            "/console/api/v2/config",
            "/inference/go/v1/models",
            CHAT,
            "/console/api/v2/config"
        ]
    );
    // The Turn can end on the refusal before the title thread sends its request.
    for title in &titles {
        assert_title_request(title, "m1", "First synthetic prompt");
    }
    assert!(screen(&capture, "failed").contains(RECONNECT));
    let status = screen(&capture, "diagnostics");
    assert!(
        status.contains(RECONNECT) && status.contains("No model selected"),
        "{status}"
    );
    assert!(screen(&capture, "removed").contains("First synthetic prompt"));
    proxy.assert_opencode_tunnels(1);
    assert_eq!(mock.finish().len(), 1);
    probe.assert_no_provider_request();
}

// A print run is a Session of its own, so a saved OpenCode account warns there as well.
#[test]
fn go_device_print_session_warns_once_unless_disabled() {
    for suppressed in [false, true] {
        let probe = Probe::new();
        let workspace = workspace(&probe, suppressed);
        save_account(&probe, now() + 3600);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let extra = [(
            "RYUZI_TEST_GO_PORT",
            listener.local_addr().unwrap().port().to_string(),
        )];
        let output = thread::scope(|scope| {
            let task = scope.spawn(|| {
                probe.run_piped_with(
                    &["-p", "--model", "opencode-go::m1", "Say hello"],
                    &workspace,
                    &extra,
                )
            });
            let paths = console(&listener, &task);
            assert_eq!(
                paths,
                [
                    "/zen/go/v1/usage",
                    "/console/api/v2/config",
                    "/inference/go/v1/models",
                    "/inference/go/openai/v1/chat/completions"
                ]
            );
            task.join().unwrap()
        });
        probe.assert_no_provider_request();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.matches("Extra Usage").count(),
            usize::from(!suppressed),
            "{stderr}"
        );
        assert!(output.status.success(), "{stdout} {stderr}");
        assert_eq!(stdout.trim(), "Hello from Go");
        for shown in [&stdout, &stderr] {
            assert!(PRIVATE.iter().all(|value| !shown.contains(value)));
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_renewal_failure_keeps_history_until_a_new_prompt() {
    let probe = Probe::new();
    let workspace = workspace(&probe, true);
    save_account(&probe, now() + 120);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("HTTPS_PROXY", proxy.base_url()),
        ("RYUZI_TEST_GO_PORT", port.to_string()),
        ("ANTHROPIC_MODEL", CURRENT.into()),
    ];
    // Each prompt starts a title request beside its Turn, and the two threads renew the same
    // grant. The Console cannot tell their renewals apart, so it fails every renewal up to this
    // marker, which a step sends once the first prompt's failure shows.
    let second = format!("http://127.0.0.1:{port}{SECOND}");
    let mut steps = vec![
        wait_for("composer", CURRENT),
        text("list", "/model"),
        keys("open", &["Enter"]),
        wait_for("catalog", "Allowed model"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("close", &["Esc"]),
        text("model", "/model opencode-go::m1"),
        keys("select", &["Enter"]),
        wait_for("active", "Set model to m1"),
        text("first", "First synthetic prompt"),
        keys("send", &["Enter"]),
        wait_for("failed", "Could not renew OpenCode Go access"),
        post("renewable", &second),
        text("second", "Next synthetic prompt"),
        keys("retry", &["Enter"]),
        wait_for("reply", "Hello from Go"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let mut refreshes = 0;
    let mut refused = 0;
    let mut renewable = false;
    let mut prompts = Vec::new();
    let (paths, titles, capture) = thread::scope(|scope| {
        let task = scope.spawn(|| probe.launch_with(&[], &workspace, (120, 40), &steps, &extra));
        let (paths, titles) = console_split(&listener, &task, |path, bytes| {
            match path {
                TOKEN => {
                    refreshes += 1;
                    // Discovery gets a short-lived grant. Renewal at the first prompt fails.
                    if refreshes == 1 {
                        return Some((
                            200,
                            json!({"access_token":"test-go-short","refresh_token":PRIVATE[2],"expires_in":120}),
                        ));
                    }
                    if !renewable {
                        refused += 1;
                        return Some((503, json!({"error":PRIVATE[2]})));
                    }
                }
                SECOND => {
                    renewable = true;
                    return Some((200, json!({})));
                }
                CHAT => {
                    let body: serde_json::Value =
                        serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap();
                    prompts.push(body["messages"].to_string());
                }
                _ => {}
            }
            None
        });
        (paths, titles, task.join())
    });
    // After the launch's discovery, the first prompt's Turn fails to renew, and so may its title
    // thread: one or two refused renewals.
    assert!((1..=2).contains(&refused), "{paths:?}");
    assert!(paths.len() > 5 + refused, "{paths:?}");
    let launch = [TOKEN, USAGE, CONFIG, MODELS];
    assert_eq!(paths[..4], launch, "{paths:?}");
    assert_eq!(paths[4..4 + refused], vec![TOKEN; refused], "{paths:?}");
    assert_eq!(paths[4 + refused], SECOND, "{paths:?}");
    // The second prompt renews once, whichever thread asks first. Its Turn and its title thread
    // may each discover the catalog again for the new grant, and their requests interleave.
    let mut renewed = paths[5 + refused..].to_vec();
    assert_eq!(renewed.remove(0), TOKEN, "{paths:?}");
    let discoveries = renewed.iter().filter(|path| **path == USAGE).count();
    assert!((1..=2).contains(&discoveries), "{paths:?}");
    renewed.sort();
    let mut expected = [
        vec![CHAT],
        vec![USAGE; discoveries],
        vec![CONFIG; discoveries],
        vec![MODELS; discoveries],
    ]
    .concat();
    expected.sort();
    assert_eq!(renewed, expected, "{paths:?}");
    // The first prompt's title thread never gets a renewed grant.
    for title in &titles {
        assert_title_request(title, "m1", "Next synthetic prompt");
    }
    let capture = capture.unwrap();
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(prompts.len(), 1);
    for prompt in ["First synthetic prompt", "Next synthetic prompt"] {
        assert_eq!(prompts[0].matches(prompt).count(), 1, "{prompts:?}");
    }
    assert!(!screen(&capture, "failed").contains(PRIVATE[2]));
    proxy.assert_opencode_tunnels(1);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["path"].str(), "/v1/models");
    probe.assert_no_provider_request();
}

fn two_accounts(probe: &Probe) -> Protected {
    let mut store = Protected::at(Some(probe.profile.join("credentials.json")), Dpapi);
    for label in ["work", "home"] {
        let grant = json!({
            "plan_provider": GO, "client_id": "opencode-cli",
            "access_token": format!("test-{label}-access"),
            "refresh_token": format!("test-{label}-refresh"), "expires_at": now() + 3600,
            "server": "https://opencode.ai/console", "user_id": format!("test-{label}"),
            "org_id": PRIVATE[4], "org_name": "Workspace"
        });
        let key = Credential::oauth(grant, None).unwrap();
        store.change(GO, Change::Add(label, &key, false)).unwrap();
    }
    store
}

const LOGGED_OUT: &str = "Successfully logged out from your OpenCode Go account.";

#[test]
fn go_logout_cli_removes_only_the_default_offline() {
    let probe = Probe::new();
    let workspace = workspace(&probe, true);
    let store = two_accounts(&probe);
    let home = store.named(GO, "home").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let extra = [(
        "RYUZI_TEST_GO_PORT",
        listener.local_addr().unwrap().port().to_string(),
    )];
    let output = probe.run_piped_with(&["auth", "logout", GO], &workspace, &extra);
    assert!(output.status.success() && output.stderr.is_empty());
    assert_eq!(output.stdout, format!("{LOGGED_OUT}\n").as_bytes());
    let rows = store.accounts(GO).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].label, "home");
    assert!(!rows[0].default);
    assert_eq!(store.named(GO, "home").unwrap(), home);
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_logout_bare_and_panel_remove_the_session_grant_without_fallback() {
    for panel in [false, true] {
        let probe = Probe::new();
        let workspace = workspace(&probe, true);
        let store = two_accounts(&probe);
        let work = store.named(GO, "work").unwrap();
        // /model also discovers the other connected catalogs before logout.
        let mock = MockProvider::start(&probe.dir("mock"), "unused");
        let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("HTTPS_PROXY", proxy.base_url()),
            (
                "RYUZI_TEST_GO_PORT",
                listener.local_addr().unwrap().port().to_string(),
            ),
            ("ANTHROPIC_MODEL", CURRENT.into()),
        ];
        let mut steps = vec![
            wait_for("composer", CURRENT),
            text("accounts", "/login opencode-go"),
            keys("open", &["Enter"]),
            wait_for(
                "default",
                "work · OpenCode account · ✔ In use here · User default",
            ),
            keys("home", &["Down"]),
            text("use", "s"),
            wait_for("using", "Using opencode-go account home for this Session."),
            text("list", "/model"),
            keys("models", &["Enter"]),
            wait_for("catalog", "Allowed model"),
            wait_gone("loaded", "Reloading catalogs"),
            keys("close", &["Esc"]),
            text("model", "/model opencode-go::m1"),
            keys("select", &["Enter"]),
            wait_for("active", "Set model to m1"),
        ];
        if panel {
            steps.extend([
                text("panel", "/login opencode-go"),
                keys("show", &["Enter"]),
                wait_for("current", "home · OpenCode account · ✔ In use here"),
                keys("focus", &["Down"]),
                text("delete", "d"),
                wait_for("confirm", "Remove saved sign-in for home?"),
                keys("remove", &["Down", "Enter"]),
                wait_for("done", "No account in use for OpenCode Go in this Session."),
            ]);
        } else {
            steps.extend([
                text("logout", "/logout"),
                keys("submit", &["Enter"]),
                wait_for("done", LOGGED_OUT),
                text("check", "/login opencode-go"),
                keys("show", &["Enter"]),
            ]);
        }
        steps.extend([
            wait_for("remaining", "work · OpenCode account · User default"),
            keys("back", &["Esc", "Esc"]),
            text("prompt", "Do not dispatch."),
            keys("send", &["Enter"]),
            wait_for("refused", "No model selected"),
        ]);
        steps.extend(exit_by_ctrl_c_twice());
        let capture = thread::scope(|scope| {
            let task =
                scope.spawn(|| probe.launch_with(&[], &workspace, (120, 40), &steps, &extra));
            let paths = console(&listener, &task);
            // Reload checks the workspace subscription before config. Logout stays offline.
            assert_eq!(
                paths,
                [
                    "/zen/go/v1/usage",
                    "/console/api/v2/config",
                    "/inference/go/v1/models"
                ]
            );
            task.join().unwrap()
        });
        assert_eq!(capture.exit_code(), 0);
        assert_eq!(store.accounts(GO).unwrap().len(), 1);
        assert_eq!(store.named(GO, "work").unwrap(), work);
        proxy.assert_opencode_tunnels(1);
        let requests = mock.finish();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0]["path"].str(), "/v1/models");
        probe.assert_no_provider_request();
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn go_logout_offline_keeps_history_and_the_other_grant_on_resume() {
    for active in [true, false] {
        let probe = Probe::new();
        let workspace = workspace(&probe, true);
        let store = two_accounts(&probe);
        let (command, success, kept, row) = if active {
            (
                "/logout opencode-go",
                LOGGED_OUT,
                "home",
                "home · OpenCode account",
            )
        } else {
            (
                "/logout opencode-go home",
                "Disconnected opencode-go account home locally.",
                "work",
                "work · OpenCode account · ✔ In use here · User default",
            )
        };
        let sibling = store.named(GO, kept).unwrap();
        // Seed a real Turn on another Provider. Console never answers any request.
        let mock = MockProvider::start(&probe.dir("mock"), "Earlier reply.");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", CURRENT.into()),
            (
                "RYUZI_TEST_GO_PORT",
                listener.local_addr().unwrap().port().to_string(),
            ),
        ];
        let mut first = vec![
            wait_for("composer", CURRENT),
            text("prompt", "Keep this Turn."),
            keys("send", &["Enter"]),
            wait_for("reply", "Earlier reply."),
            text("logout", command),
            keys("submit", &["Enter"]),
            wait_for("done", success),
        ];
        first.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[], &workspace, (120, 40), &first, &extra);
        assert_eq!(capture.exit_code(), 0);
        assert!(screen(&capture, "done").contains("Earlier reply."));
        assert_eq!(mock.finish().len(), 1);
        let mut again = vec![
            wait_for("restored", "Earlier reply."),
            text("accounts", "/login opencode-go"),
            keys("open", &["Enter"]),
            wait_for("saved", row),
            keys("back", &["Esc", "Esc"]),
        ];
        again.extend(exit_by_ctrl_c_twice());
        let resumed = probe.launch_with(&["--continue"], &workspace, (120, 40), &again, &extra);
        assert_eq!(resumed.exit_code(), 0);
        assert_eq!(screen(&resumed, "saved").contains("✔ In use here"), !active);
        let rows = store.accounts(GO).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].default, !active);
        assert_eq!(store.named(GO, kept).unwrap(), sibling);
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        probe.assert_no_provider_request();
    }
}
