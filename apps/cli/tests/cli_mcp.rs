//! Offline MCP configuration. Each recorded step starts from the preceding recorded files.
mod common;

use std::fs;
use std::process::Output;

use common::FreshDirs;
use serde_json::{json, Value};

const HTTP: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-cli-add-list-get-remove.json");
const SCOPES: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-cli-add-stdio-scopes.json");
const STDIO: &str =
    include_str!("../../../tests/fixtures/protocols/mcp-cli-stdio-add-list-get-remove.json");

fn run(dirs: &FreshDirs, args: &[&str]) -> Output {
    dirs.command(args)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .output()
        .unwrap()
}

fn check(output: Output, stdout: &str, stderr: &str, status: i32) {
    assert_eq!(String::from_utf8(output.stderr).unwrap(), stderr);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), stdout);
    assert_eq!(output.status.code(), Some(status));
}

fn files(dirs: &FreshDirs, profile: &str, project: Option<&str>) {
    assert_eq!(dirs.entries("config"), [".ryuzi.json"]);
    assert_eq!(
        fs::read(dirs.dir("config").join(".ryuzi.json")).unwrap(),
        profile.as_bytes()
    );
    if let Some(text) = project {
        assert_eq!(dirs.entries("workspace"), [".mcp.json"]);
        assert_eq!(
            fs::read(dirs.workspace.join(".mcp.json")).unwrap(),
            text.as_bytes()
        );
    } else {
        assert!(dirs.entries("workspace").is_empty());
    }
    for name in ["home", "local", "roaming", "temp"] {
        assert!(dirs.entries(name).is_empty(), "{name} changed");
    }
}

fn recorded(fixture: &str, target: &str) {
    let dirs = FreshDirs::new();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    let state = dirs.dir("config").join(".ryuzi.json");
    let project = dirs.workspace.join(".mcp.json");
    let python = dirs.harness().join("python.exe");
    let expand = |text: &str| {
        text.replace(r"{profile}\.claude.json", &state.to_string_lossy())
            .replace(r"{ws}\.mcp.json", &project.to_string_lossy())
            .replace("{wsForward}", &key)
            .replace("{python}", &python.to_string_lossy())
            .replace("{peerA}", "31001")
            .replace("{peerB}", "31002")
            .replace("{refusedPort}", "31003")
            .replace("claude mcp add", "ryuzi mcp add")
    };
    let mut profile = json!({"projects": {&key: {"hasTrustDialogAccepted": true}}});
    let mut shared = None;
    let pretty = |value: &Value| format!("{value:#}\n");
    let recording: Value = serde_json::from_str(fixture).unwrap();
    for step in recording["steps"].as_array().unwrap() {
        let id = step["step"].as_str().unwrap();
        if id == target {
            fs::write(&state, pretty(&profile)).unwrap();
            if let Some(text) = &shared {
                fs::write(&project, text).unwrap();
            }
        }
        let args: Vec<_> = step["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| expand(arg.as_str().unwrap()))
            .collect();
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        if fixture == HTTP {
            if let Some(after) = step.get("profileClaudeJsonAfter") {
                let after: Value = serde_json::from_str(&expand(&after.to_string())).unwrap();
                profile["projects"][&key]["mcpServers"] =
                    after[format!("projects[{key}].mcpServers")].clone();
                if !after["mcpServers"].is_null() {
                    profile["mcpServers"] = after["mcpServers"].clone();
                }
            }
            if let Some(text) = step["workspaceMcpJsonAfter"].as_str() {
                shared = Some(expand(text));
            }
        } else {
            // The scoped stdio fixture specifies the fields in expected.scopes.
            match id {
                "add-stdio-local" => {
                    let mut peer = step["profileClaudeJsonAfter"]["probe2"].clone();
                    peer["command"] = json!(python);
                    profile["projects"][&key]["mcpServers"] = json!({"probe2": peer});
                }
                "add-stdio-user" | "add-stdio-project" => {
                    let peer = json!({"type":"stdio","command":python,"args":&args[7..],"env":{}});
                    if id == "add-stdio-user" {
                        profile["mcpServers"] = json!({"probe3": peer});
                    } else {
                        shared = Some(format!("{:#}", json!({"mcpServers":{"probe4":peer}})));
                    }
                }
                "remove-stdio" => profile["projects"][&key]["mcpServers"] = json!({}),
                _ => {}
            }
        }
        if id == target {
            // remove-stdio refers to the local removal text in the HTTP fixture.
            let stdout = step["stdoutUtf8"].as_str().unwrap_or(
                "Removed MCP server \"probe2\" from local config\nFile modified: {profile}\\.claude.json [project: {wsForward}]\n",
            );
            check(
                run(&dirs, &args),
                &expand(stdout),
                &expand(step["stderrUtf8"].as_str().unwrap()),
                step["exitCode"].as_i64().unwrap_or(0) as i32,
            );
            files(&dirs, &pretty(&profile), shared.as_deref());
            return;
        }
    }
    panic!("no step {target}");
}

macro_rules! steps {
    ($fixture:ident, $($name:ident),+) => {
        $(
            #[test]
            fn $name() {
                recorded($fixture, &stringify!($name).replace('_', "-"));
            }
        )+
    };
}

steps!(
    HTTP,
    add_http_local,
    add_sse_project,
    add_header_before_name,
    add_http_user_header,
    add_sse_user,
    add_http_down,
    add_duplicate,
    add_invalid_url,
    remove_http,
    remove_sse_project,
    remove_user,
    remove_sse_user,
    remove_down,
    remove_invalid,
    remove_missing
);
steps!(SCOPES, add_stdio_user, add_stdio_project);
steps!(STDIO, add_stdio_local, remove_stdio);

#[test]
fn add_beside_another_project_peer_preserves_keys_and_literal_headers() {
    let dirs = FreshDirs::new();
    let file = dirs.workspace.join(".mcp.json");
    let mut original = json!({"z":true,"mcpServers":{"first":{"unknown":1}},"a":[]});
    fs::write(&file, original.to_string()).unwrap();
    let headers = json!({"Z-Test":"${TOKEN}: value","X-Test":"two"});
    let args = [
        "mcp",
        "add",
        "--transport",
        "http",
        "--scope",
        "project",
        "second",
        "url",
        "--header",
        "Z-Test: ${TOKEN}: value",
        "X-Test: two",
    ];
    let stdout = format!(
        "Added HTTP MCP server second with URL: url to project config\nHeaders: {headers:#}\nFile modified: {}\n",
        file.display()
    );
    check(run(&dirs, &args), &stdout, "", 0);
    original["mcpServers"]["second"] = json!({"type":"http","url":"url","headers":headers});
    assert_eq!(fs::read_to_string(file).unwrap(), format!("{original:#}"));
    assert!(dirs.entries("config").is_empty());
}

#[test]
fn remove_ambiguous_name_keeps_all_scopes() {
    let dirs = FreshDirs::new();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    let peers = json!({"same":{"type":"http","url":"url"}});
    let profile = json!({"projects":{key:{"mcpServers":peers}},"mcpServers":peers}).to_string();
    let project = json!({"mcpServers":peers}).to_string();
    fs::write(dirs.dir("config").join(".ryuzi.json"), &profile).unwrap();
    fs::write(dirs.workspace.join(".mcp.json"), &project).unwrap();
    check(
        run(&dirs, &["mcp", "remove", "same"]),
        "",
        "MCP server \"same\" exists in multiple scopes: local, user, project\n",
        1,
    );
    files(&dirs, &profile, Some(&project));
}

#[test]
fn remove_missing_lists_existing_names() {
    let dirs = FreshDirs::new();
    let profile = r#"{"mcpServers":{"z":{},"a":{}}}"#;
    fs::write(dirs.dir("config").join(".ryuzi.json"), profile).unwrap();
    check(
        run(&dirs, &["mcp", "remove", "other"]),
        "",
        "No MCP server named \"other\". Configured servers: a, z\n",
        1,
    );
    files(&dirs, profile, None);
}

fn named_failure(output: Output, file: &std::path::Path) {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains(&*file.to_string_lossy()), "{error}");
}

#[test]
fn add_and_remove_refuse_damaged_files() {
    for scope in ["user", "project"] {
        let dirs = FreshDirs::new();
        let state = dirs.dir("config").join(".ryuzi.json");
        let project = dirs.workspace.join(".mcp.json");
        let (bad, other) = if scope == "user" {
            (&state, &project)
        } else {
            (&project, &state)
        };
        let good = r#"{"mcpServers":{"keep":{}}}"#;
        fs::write(other, good).unwrap();
        for damaged in ["{", "[]", r#"{"mcpServers":false}"#] {
            fs::write(bad, damaged).unwrap();
            for args in [
                &["mcp", "add", "-s", scope, "peer", "--", "cmd"][..],
                &["mcp", "remove", "keep"],
            ] {
                named_failure(run(&dirs, args), bad);
                assert_eq!(fs::read_to_string(bad).unwrap(), damaged);
                assert_eq!(fs::read_to_string(other).unwrap(), good);
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn add_failed_replacement_leaves_the_original_and_no_temporary_file() {
    for scope in ["user", "project"] {
        let dirs = FreshDirs::new();
        let file = if scope == "user" {
            dirs.dir("config").join(".ryuzi.json")
        } else {
            dirs.workspace.join(".mcp.json")
        };
        fs::write(&file, "{}").unwrap();
        let original = fs::metadata(&file).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&file, readonly).unwrap();
        let output = run(&dirs, &["mcp", "add", "-s", scope, "peer", "--", "cmd"]);
        fs::set_permissions(&file, original).unwrap();
        named_failure(output, &file);
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
        assert_eq!(
            dirs.entries("workspace").len() + dirs.entries("config").len(),
            1
        );
    }
}

#[test]
fn unsupported_forms_leave_the_peer_for_plain_removal() {
    let dirs = FreshDirs::new();
    let profile = r#"{"mcpServers":{"p":{"type":"http","url":"url"}}}"#;
    let file = dirs.dir("config").join(".ryuzi.json");
    fs::write(&file, profile).unwrap();
    for args in [
        &["mcp", "list"][..],
        &["mcp", "get", "p"],
        &["mcp", "serve"],
        &["mcp", "add-json", "p", "{}"],
        &["mcp", "add-from-claude-desktop"],
        &["mcp", "remove", "--scope", "user", "p"],
        &["mcp", "remove", "p", "-s", "user"],
    ] {
        check(run(&dirs, args), "", "ryuzi: unsupported invocation\n", 1);
        files(&dirs, profile, None);
    }
    check(
        run(&dirs, &["mcp", "remove", "p"]),
        &format!(
            "Removed MCP server \"p\" from user config\nFile modified: {}\n",
            file.display()
        ),
        "",
        0,
    );
    files(&dirs, "{\n  \"mcpServers\": {}\n}\n", None);
}
