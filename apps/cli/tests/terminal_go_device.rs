//! Device authorization in the Login panel and its grant in print mode, with an isolated Windows
//! user profile.
#![cfg(windows)]
mod common;

use common::shell::{exit_by_ctrl_c_twice, keys, text, tree, wait_for, Capture, Probe};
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
    let mut paths = vec![];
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
        reader.read_exact(&mut vec![0; length]).unwrap();
        let path = head.split_whitespace().nth(1).unwrap();
        paths.push(path.to_string());
        let reply = match path {
            "/console/auth/device/code" => json!({"device_code":PRIVATE[0],"user_code":"TEST-CODE","verification_uri_complete":"activate","expires_in":120,"interval":2}),
            "/console/auth/device/token" => json!({"access_token":PRIVATE[1],"refresh_token":PRIVATE[2],"expires_in":3600,"org_id":PRIVATE[4]}),
            "/console/api/user" => json!({"id":PRIVATE[5],"email":PRIVATE[3]}),
            "/console/api/orgs" => json!([{"id":PRIVATE[4],"name":"Workspace"}]),
            "/zen/go/v1/usage" => json!({}),
            "/console/api/v2/config" => json!({"providers":{"opencode-go":{"models":{"alias":{"modelID":"m1"}}}}}),
            "/inference/go/v1/models" => json!({"object":"list","data":[{"id":"alias","name":"Wrong model"},{"id":"m1","name":"Allowed model"}]}),
            _ => panic!("unexpected request"),
        }.to_string();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).unwrap();
    }
    paths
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

// A print run is a Session of its own, so a saved OpenCode account warns there as well.
#[test]
fn go_device_print_session_warns_once_unless_disabled() {
    for suppressed in [false, true] {
        let probe = Probe::new();
        let workspace = workspace(&probe, suppressed);
        let grant = json!({
            "plan_provider":GO, "client_id":"opencode-cli", "access_token":PRIVATE[1],
            "refresh_token":PRIVATE[2], "expires_at":now() + 3600,
            "server":"https://opencode.ai/console", "user_id":PRIVATE[5],
            "org_id":PRIVATE[4], "org_name":"Workspace"
        });
        Protected::at(Some(probe.profile.join("credentials.json")), Dpapi)
            .change(
                GO,
                Change::Add("work", &Credential::oauth(grant, None).unwrap(), false),
            )
            .unwrap();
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
                    "/inference/go/v1/models"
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
        assert!(
            stdout.contains("OpenCode Go inference is unavailable"),
            "{stdout}"
        );
        assert!(stdout.contains("ticket 44"), "{stdout}");
        for shown in [&stdout, &stderr] {
            assert!(PRIVATE.iter().all(|value| !shown.contains(value)));
        }
    }
}
