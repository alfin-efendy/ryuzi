//! Project selections from fixtures/protocols/mcp-strict-and-project-servers-print.json.
use super::*;

fn notice(run: &ToolRun, count: usize) -> String {
    let noun = if count == 1 { "server" } else { "servers" };
    let key = run.dirs.workspace.to_string_lossy().replace('\\', "/");
    format!(
        "Ignoring {count} MCP {noun} from .mcp.json: this workspace has not been trusted. \
         Run Ryuzi interactively here once and accept the trust dialog, or set \
         projects[\"{key}\"].hasTrustDialogAccepted: true in {}.\n",
        state_file(&run.dirs).display()
    )
}

pub(super) fn started(run: &ToolRun, name: &str, expected: bool) {
    let path = run.dirs.harness().join(format!("{name}.jsonl"));
    if !expected {
        assert!(!path.exists(), "{name} started");
        return;
    }
    let log = lines(&fs::read_to_string(path).unwrap());
    assert_eq!(log[0]["type"], "start");
    assert_eq!(log.last().unwrap()["type"], "eof");
    let methods: Vec<_> = log
        .iter()
        .filter(|e| e["type"] == "in")
        .map(|e| e["msg"]["method"].as_str().unwrap())
        .collect();
    assert_eq!(
        methods,
        [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "tools/list"
        ]
    );
}

fn replay(i: usize, trusted: bool) {
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-strict-and-project-servers-print.json"
    ))
    .unwrap();
    let case = &f["cases"][i];
    let mut setup = Setup {
        trusted,
        ..Setup::default()
    };
    if let Some(settings) = case.get("settings") {
        setup.settings.push(("local", format!("{settings:#}\n")));
    }
    let run = ToolRun::new_with_argv(
        |root| {
            let mut proj = server(root, "proj", &[]);
            proj["args"][3] = json!("proj-server");
            write_project(root, json!({"proj":proj}));
            let file = root.join("config.json");
            fs::write(
                &file,
                json!({"mcpServers":{"peer":server(root,"peer",&[])}}).to_string(),
            )
            .unwrap();
            case["argv"]
                .as_array()
                .unwrap()
                .iter()
                .map(|arg| {
                    arg.as_str()
                        .unwrap()
                        .replace(r"{root}\mcp\config.json", file.to_str().unwrap())
                })
                .collect()
        },
        &setup,
        |_| vec![],
    );
    let common = &f["expected"];
    assert_eq!(json!(run.code()), common["exitCode"], "{}", run.stderr());
    assert_eq!(json!(run.requests.len()), common["providerRequests"]);
    // ADR 0052 withholds the entire project file, even with local enable/disable settings.
    let expected = if trusted {
        assert_eq!(run.stderr(), common["stderrUtf8"]);
        &case["expect"]
    } else {
        assert_eq!(run.stderr(), notice(&run, 1));
        if let Ok(state) = fs::read_to_string(state_file(&run.dirs)) {
            assert!(serde_json::from_str::<Value>(&state)
                .unwrap()
                .get("projects")
                .is_none());
        }
        &f["cases"][2]["expect"]
    };
    let records = lines(run.stdout());
    assert_eq!(record_kinds(&records), common["records"]);
    fields(&records[2], &common["result"]);
    assert_eq!(records[0]["mcp_servers"], expected["mcp_servers"]);
    let names: Vec<_> = records[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s.as_str().unwrap().starts_with("mcp__"))
        .collect();
    assert_eq!(json!(names), expected["mcpTools"]);
    let mut tail = String::new();
    for name in ["proj", "peer"] {
        let present = expected["started"]
            .as_array()
            .unwrap()
            .contains(&json!(name));
        started(&run, name, present);
        if present {
            tail.push_str(&format!("\nmcp__{name}__echo"));
        }
    }
    offered(&run, &tail);
}

#[test]
fn strict_with_config() {
    replay(0, true)
}
#[test]
fn both_files() {
    replay(1, true)
}
#[test]
fn strict_alone() {
    replay(2, true)
}
#[test]
fn trusted() {
    replay(3, true)
}
#[test]
fn untrusted() {
    replay(4, false)
}
#[test]
fn enabled() {
    replay(5, true)
}
#[test]
fn enabled_untrusted() {
    replay(5, false)
}
#[test]
fn disabled() {
    replay(6, true)
}
#[test]
fn disabled_untrusted() {
    replay(6, false)
}

pub(super) fn write_project(root: &Path, servers: Value) {
    fs::write(
        root.join("workspace/.mcp.json"),
        json!({"mcpServers":servers}).to_string(),
    )
    .unwrap();
}

pub(super) fn stream(setup: Setup, files: impl Fn(&Path) -> Vec<String>) -> ToolRun {
    let run = ToolRun::new_with_argv(
        |root| {
            let mut args = [
                "-p",
                "Use the peer.",
                "--output-format",
                "stream-json",
                "--verbose",
            ]
            .map(str::to_owned)
            .to_vec();
            args.extend(files(root));
            args
        },
        &setup,
        |_| vec![],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 1);
    assert_eq!(lines(run.stdout())[2]["result"], "Mock reply.");
    run
}

pub(super) fn dynamic(root: &Path, servers: Value) -> Vec<String> {
    let file = root.join("config.json");
    fs::write(&file, json!({"mcpServers":servers}).to_string()).unwrap();
    vec!["--mcp-config".into(), file.display().to_string()]
}

#[test]
fn two_withheld_even_with_settings_and_explicit_config() {
    let run = stream(
        Setup {
            settings: vec![(
                "local",
                json!({"disabledMcpjsonServers":["proj"]}).to_string(),
            )],
            ..Setup::default()
        },
        |root| {
            write_project(
                root,
                json!({"proj":server(root,"proj",&[]),"other":server(root,"other",&[])}),
            );
            dynamic(root, json!({"peer":server(root,"peer",&[])}))
        },
    );
    assert_eq!(run.stderr(), notice(&run, 2));
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([{"name":"peer","source":"dynamic","status":"connected"}])
    );
    started(&run, "proj", false);
    started(&run, "other", false);
    started(&run, "peer", true);
    offered(&run, "\nmcp__peer__echo");
}

#[test]
fn strict_untrusted() {
    let run = stream(Setup::default(), |root| {
        write_project(root, json!({"proj":server(root,"proj",&[])}));
        vec!["--strict-mcp-config".into()]
    });
    assert_eq!(run.stderr(), "");
    started(&run, "proj", false);
    assert_eq!(lines(run.stdout())[0]["mcp_servers"], json!([]));
    offered(&run, "");
}

#[test]
fn unsupported_entries_do_not_hide_stdio() {
    let run = stream(
        Setup {
            trusted: true,
            ..Setup::default()
        },
        |root| {
            let mut http = server(root, "http", &[]);
            http["type"] = json!("http");
            http["url"] = json!("http://127.0.0.1/");
            let mut unknown = server(root, "unknown", &[]);
            unknown["extra"] = json!(true);
            let mut stdio = server(root, "stdio", &[]);
            stdio["type"] = json!("stdio");
            write_project(root, json!({"http":http,"stdio":stdio,"unknown":unknown}));
            vec![]
        },
    );
    assert_eq!(run.stderr(), "");
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([
            {"name":"http","source":"project","status":"failed"},
            {"name":"stdio","source":"project","status":"connected"},
            {"name":"unknown","source":"project","status":"failed"}
        ])
    );
    started(&run, "http", false);
    started(&run, "unknown", false);
    started(&run, "stdio", true);
    offered(&run, "\nmcp__stdio__echo");
}

fn malformed(text: &str, problem: &str) {
    let run = stream(
        Setup {
            trusted: true,
            ..Setup::default()
        },
        |root| {
            fs::write(root.join("workspace/.mcp.json"), text).unwrap();
            vec![]
        },
    );
    assert_eq!(run.stderr().lines().count(), 1);
    assert!(run.stderr().contains(".mcp.json") && run.stderr().contains(problem));
    assert_eq!(lines(run.stdout())[0]["mcp_servers"], json!([]));
    offered(&run, "");
}

#[test]
fn invalid_json() {
    malformed("{", "JSON")
}

#[test]
fn missing_object() {
    malformed(r#"{"mcpServers":[]}"#, "mcpServers")
}

#[test]
fn explicit_wins_and_each_group_keeps_file_order() {
    let run = stream(
        Setup {
            trusted: true,
            ..Setup::default()
        },
        |root| {
            write_project(
                root,
                json!({"z":server(root,"z",&[]),"a":server(root,"shadow",&[]),"b":server(root,"b",&[])}),
            );
            dynamic(
                root,
                json!({"y":server(root,"y",&[]),"a":server(root,"a",&[])}),
            )
        },
    );
    assert_eq!(run.stderr(), "");
    started(&run, "shadow", false);
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([
            {"name":"z","source":"project","status":"connected"},
            {"name":"b","source":"project","status":"connected"},
            {"name":"y","source":"dynamic","status":"connected"},
            {"name":"a","source":"dynamic","status":"connected"}
        ])
    );
    offered(
        &run,
        "\nmcp__z__echo\nmcp__b__echo\nmcp__y__echo\nmcp__a__echo",
    );
}

/// Measurement server-rules, cases a-bare, a-star and x-other-server: a rule for the tool's
/// server allows the tool as its exact name does, a rule for another server does not.
#[test]
fn project_tool_needs_a_rule_for_it_or_its_server() {
    for (rule, allowed) in [
        (NAME, true),
        ("mcp__peer", true),
        ("mcp__peer__*", true),
        ("mcp__other", false),
    ] {
        let run = ToolRun::new_with_argv(
            |root| {
                write_project(root, json!({"peer":server(root,"peer",&[])}));
                ["-p", "Use the peer.", "--allowedTools", rule]
                    .map(str::to_owned)
                    .into()
            },
            &Setup {
                trusted: true,
                ..Setup::default()
            },
            |_| vec![echo()],
        );
        assert_eq!(run.code(), Some(0), "{}", run.stderr());
        offered(&run, "\nmcp__peer__echo");
        assert_eq!(
            log(&run).iter().any(|e| e["msg"]["method"] == "tools/call"),
            allowed,
            "{rule}"
        );
        if allowed {
            assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
        } else {
            assert_eq!(run.tool_results(1)[0]["is_error"].to_text(), "true");
        }
    }
}

#[test]
fn disabled_names_from_each_settings_file_only_filter_project_entries() {
    let run = stream(
        Setup {
            trusted: true,
            settings: ["user", "project", "local"]
                .map(|source| {
                    (
                        source,
                        json!({"disabledMcpjsonServers":[source,"peer"]}).to_string(),
                    )
                })
                .into(),
            ..Setup::default()
        },
        |root| {
            write_project(
                root,
                json!({
                    "user":server(root,"user",&[]), "project":server(root,"project",&[]),
                    "local":server(root,"local",&[]), "other":server(root,"other",&[])
                }),
            );
            dynamic(root, json!({"peer":server(root,"peer",&[])}))
        },
    );
    assert_eq!(run.stderr(), "");
    for name in ["user", "project", "local"] {
        started(&run, name, false);
    }
    offered(&run, "\nmcp__other__echo\nmcp__peer__echo");
}

#[test]
fn strict_deferred_tools() {
    // mcp-strict-deferred-tools-print.json. The test peer's second tool is approve.
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-strict-deferred-tools-print.json"
    ))
    .unwrap();
    let run = ToolRun::new_with_argv(
        |root| {
            write_project(root, json!({"probe":server(root,"probe",&[])}));
            let mut second = server(root, "second", &["--tools", "echo,approve"]);
            second["args"][3] = json!("probe");
            fs::write(
                root.join("workspace/mcp-config.json"),
                json!({"mcpServers":{"second":second}}).to_string(),
            )
            .unwrap();
            f["argv"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect()
        },
        &Setup {
            trusted: true,
            ..Setup::default()
        },
        |_| vec![common::mock::text_script("msg_m2_st_1", "Done.")],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.stderr(), "");
    assert_eq!(run.requests.len(), 1);
    fields(
        &serde_json::from_str(run.stdout()).unwrap(),
        &f["expected"]["result"],
    );
    started(&run, "probe", false);
    started(&run, "second", true);
    offered(&run, "\nmcp__second__echo\nmcp__second__approve");
    assert!(!body(&run, 0).to_string().contains("mcp__probe__"));
}
