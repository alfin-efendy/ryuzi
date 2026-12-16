//! `ryuzi doctor`: the fixed report, its problems and exit status, and that it prints and writes
//! nothing that identifies the user or the machine.

mod common;

use std::env;
use std::fs;
use std::io;
use std::net::TcpListener;
use std::process::{Command, Stdio};

use common::FreshDirs;

const SECRET: &str = "sk-test-DOCTOR-SECRET-123";
const UNSUPPORTED: &str = "ryuzi: unsupported invocation\n";

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8 output")
}

#[allow(clippy::too_many_arguments)]
fn expected(
    profile: &str,
    user: &str,
    project: &str,
    local: &str,
    store: &str,
    anthropic: &str,
    openai: &str,
    antigravity: &str,
    terminal: &str,
    result: &str,
) -> String {
    let lines = [
        format!("Ryuzi {}", env!("CARGO_PKG_VERSION")),
        format!("Profile folder: {profile}"),
        format!("User settings: {user}"),
        format!("Project settings: {project}"),
        format!("Local project settings: {local}"),
        format!("Credential store: {store}"),
        format!("Anthropic: {anthropic}"),
        format!("OpenAI: {openai}"),
        format!("Antigravity: {antigravity}"),
        "OpenCode Free: public access".to_owned(),
        format!("Terminal: {terminal}"),
        format!("Result: {result}"),
    ];
    let mut report = lines.join("\n");
    report.push('\n');
    report
}

fn command(dirs: &FreshDirs, argv: &[&str]) -> Command {
    let mut command = dirs.command(argv);
    command.env("RYUZI_CONFIG_DIR", dirs.dir("config"));
    command
}

fn snapshot(dirs: &FreshDirs) -> Vec<(&'static str, Vec<String>)> {
    common::OBSERVED
        .map(|name| (name, dirs.entries(name)))
        .to_vec()
}

#[test]
fn a_fresh_profile_reports_missing_settings_and_signed_out_providers() {
    let dirs = FreshDirs::new();
    let argv = ["doctor"];
    let output = command(&dirs, &argv)
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        expected(
            "found",
            "missing",
            "skipped (workspace not trusted)",
            "skipped (workspace not trusted)",
            "empty",
            "not signed in",
            "not signed in",
            "not signed in",
            "not a terminal",
            "no problems found",
        )
    );
    assert_eq!(text(&output.stderr), "");
    dirs.assert_untouched();
}

#[test]
fn invalid_user_settings_are_a_problem_and_nothing_identifying_is_printed() {
    let dirs = FreshDirs::new();
    let profile = dirs.dir("config");
    let invalid = format!("{{\"token\": \"{SECRET}\"");
    fs::write(profile.join("settings.json"), invalid).unwrap();
    let before = snapshot(&dirs);
    let argv = ["doctor"];
    let output = command(&dirs, &argv)
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stdout),
        expected(
            "found",
            "invalid",
            "skipped (workspace not trusted)",
            "skipped (workspace not trusted)",
            "empty",
            "not signed in",
            "not signed in",
            "not signed in",
            "not a terminal",
            "1 problems found",
        )
    );
    assert_eq!(text(&output.stderr), "");
    let stdout = text(&output.stdout);
    let stderr = text(&output.stderr);
    let profile_path = profile.to_string_lossy().into_owned();
    let home_path = dirs.dir("home").to_string_lossy().into_owned();
    let workspace_path = dirs.workspace.to_string_lossy().into_owned();
    let user = env::var("USERNAME")
        .ok()
        .or_else(|| env::var("USER").ok())
        .filter(|user| !user.is_empty());
    for printed in [&stdout, &stderr] {
        assert!(!printed.contains(SECRET));
        assert!(!printed.contains(&profile_path));
        assert!(!printed.contains(&home_path));
        assert!(!printed.contains(&workspace_path));
        if let Some(user) = &user {
            assert!(!printed.contains(user));
        }
    }
    assert_eq!(snapshot(&dirs), before);
}

#[test]
fn an_untrusted_workspace_skips_project_settings() {
    let dirs = FreshDirs::new();
    let project = dirs.workspace.join(".ryuzi");
    fs::create_dir_all(&project).unwrap();
    let invalid = format!("{{\"token\": \"{SECRET}\"");
    fs::write(project.join("settings.json"), invalid).unwrap();
    fs::write(project.join("settings.local.json"), "{\"model\": \"m\"}\n").unwrap();
    let before = snapshot(&dirs);
    let argv = ["doctor"];
    let output = command(&dirs, &argv)
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        expected(
            "found",
            "missing",
            "skipped (workspace not trusted)",
            "skipped (workspace not trusted)",
            "empty",
            "not signed in",
            "not signed in",
            "not signed in",
            "not a terminal",
            "no problems found",
        )
    );
    assert_eq!(text(&output.stderr), "");
    assert!(!text(&output.stdout).contains(SECRET));
    assert_eq!(snapshot(&dirs), before);
}

#[test]
fn doctor_with_any_argument_is_unsupported() {
    for argv in [&["doctor", "extra"][..], &["doctor", "--help"]] {
        let output = common::run_in_fresh_pipe(argv);
        assert_eq!(output.status.code(), Some(1), "{argv:?}");
        assert_eq!(text(&output.stdout), "", "{argv:?}");
        assert_eq!(text(&output.stderr), UNSUPPORTED, "{argv:?}");
    }
}

#[test]
fn root_help_is_unchanged() {
    let fixture = common::fixture("cli/root-help.json");
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());
    assert_eq!(
        output.status.code().map(i64::from),
        Some(fixture.find("exitCode").integer())
    );
    assert_eq!(text(&output.stderr), fixture.find("stderrUtf8").str());
    let expected: String =
        common::help::with_ryuzi_identity(&fixture.find("stdoutUtf8Lines").strings(), 80)
            .into_iter()
            .map(|line| line + "\n")
            .collect();
    assert_eq!(text(&output.stdout), expected);
}

#[test]
fn doctor_makes_no_request_and_names_environment_keys() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let dirs = FreshDirs::new();
    let argv = ["doctor"];
    let output = command(&dirs, &argv)
        .env("ANTHROPIC_BASE_URL", &base)
        .env("OPENAI_BASE_URL", format!("{base}/v1"))
        .env("ANTHROPIC_API_KEY", "sk-test-doctor-anthropic")
        .env("OPENAI_API_KEY", "sk-test-doctor-openai")
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        expected(
            "found",
            "missing",
            "skipped (workspace not trusted)",
            "skipped (workspace not trusted)",
            "empty",
            "key from the environment",
            "key from the environment",
            "not signed in",
            "not a terminal",
            "no problems found",
        )
    );
    assert_eq!(text(&output.stderr), "");
    assert!(matches!(
        listener.accept(),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock
    ));
    dirs.assert_untouched();
}
