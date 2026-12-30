//! Directory plugin servers in fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json.
use super::project::{dynamic, started, stream, write_project};
use super::*;

const TOOL: &str = "mcp__plugin_c10-plugin_c10-peer__echo";
const SERVER: &str = "plugin:c10-plugin:c10-peer";

fn plugin(root: &Path, name: &str, servers: Value) -> PathBuf {
    let dir = root.join("workspace").join(name);
    fs::create_dir_all(dir.join(".ryuzi-plugin")).unwrap();
    fs::write(
        dir.join(".ryuzi-plugin/plugin.json"),
        json!({"name":name}).to_string(),
    )
    .unwrap();
    fs::write(
        dir.join(".mcp.json"),
        json!({"mcpServers":servers}).to_string(),
    )
    .unwrap();
    dir
}

fn recorded(rule: Option<&str>, missing: bool) -> ToolRun {
    let run = ToolRun::new_with_argv(
        |root| {
            let binary = if missing {
                "c10-no-such-server"
            } else {
                "mcp-peer"
            };
            let dir = plugin(
                root,
                "c10-plugin",
                json!({"c10-peer":{
                    "command":format!("${{RYUZI_PLUGIN_ROOT}}/bin/{binary}{}", std::env::consts::EXE_SUFFIX),
                    "args":["--name","c10-peer","--log","${RYUZI_PLUGIN_ROOT}/../c10-peer.jsonl"]
                }}),
            );
            if !missing {
                fs::create_dir(dir.join("bin")).unwrap();
                fs::copy(peer(), dir.join("bin").join(peer().file_name().unwrap())).unwrap();
            }
            let mut args = vec![
                "-p",
                "Use the peer.",
                "--plugin-dir",
                "./c10-plugin",
                "--output-format",
                "stream-json",
                "--verbose",
            ];
            if let Some(rule) = rule {
                args.extend(["--allowedTools", rule]);
            }
            args.into_iter().map(str::to_owned).collect()
        },
        &Setup {
            trusted: true,
            ..Setup::default()
        },
        |_| {
            rule.map(|_| {
                tool_use_script(
                    "msg_c10",
                    "toolu_c10_000001",
                    TOOL,
                    r#"{"text":"c10 echo"}"#,
                )
            })
            .into_iter()
            .collect()
        },
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.stderr(), "");
    run
}

fn transcript(run: &ToolRun) -> Vec<Value> {
    let log = lines(&fs::read_to_string(run.dirs.workspace.join("c10-peer.jsonl")).unwrap());
    assert_eq!(log.last().unwrap()["type"], "eof");
    log
}

#[test]
fn registration() {
    let run = recorded(None, false);
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json"
    ))
    .unwrap();
    let expected = &fixture["cases"][0]["expect"];
    let init = &lines(run.stdout())[0];
    assert_eq!(init["mcp_servers"], expected["init"]["mcp_servers"]);
    assert_eq!(init["tools"].as_array().unwrap().last().unwrap(), TOOL);
    offered(&run, &format!("\n{TOOL}"));
    let log = transcript(&run);
    let ws = &run.dirs.workspace;
    assert_eq!(log[0]["cwd"], json!(ws));
    let args = expected["mcpServerProcess"]["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| {
            arg.as_str()
                .unwrap()
                .replace("{wsFwd}", &ws.to_string_lossy().replace('\\', "/"))
        })
        .collect::<Vec<_>>();
    assert_eq!(log[0]["args"], json!(args));
    for name in [
        "RYUZI",
        "RYUZI_ENTRYPOINT",
        "RYUZI_PROJECT_DIR",
        "RYUZI_PLUGIN_ROOT",
        "RYUZI_PLUGIN_DATA",
    ] {
        assert!(
            log[0]["envNames"]
                .as_array()
                .unwrap()
                .contains(&json!(name)),
            "{name}"
        );
    }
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

#[test]
fn exact_rule_calls_the_tool() {
    let run = recorded(Some(TOOL), false);
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: c10 echo");
    let log = transcript(&run);
    let call = log
        .iter()
        .find(|e| e["msg"]["method"] == "tools/call")
        .unwrap();
    assert_eq!(
        call["msg"]["params"],
        json!({
            "name":"echo","arguments":{"text":"c10 echo"},
            "_meta":{"ryuzi/toolUseId":"toolu_c10_000001","progressToken":2}
        })
    );
    let records = lines(run.stdout());
    assert_eq!(
        records[2]["tool_result_meta"][0]["permission_decision"],
        json!({"decision":"accept","source":"config","reason_type":"rule"})
    );
    assert_eq!(records.last().unwrap()["num_turns"], 2);
}

/// Measurement server-rules, cases a-star and a-bare: a rule for the whole server allows the
/// tool, with the decision record of a rule from the command line.
#[test]
fn server_rule_calls_the_tool() {
    for rule in [
        "mcp__plugin_c10-plugin_c10-peer__*",
        "mcp__plugin_c10-plugin_c10-peer",
    ] {
        let run = recorded(Some(rule), false);
        offered(&run, &format!("\n{TOOL}"));
        assert_eq!(
            run.tool_results(1)[0]["content"].str(),
            "echo: c10 echo",
            "{rule}"
        );
        assert!(transcript(&run)
            .iter()
            .any(|e| e["msg"]["method"] == "tools/call"));
        assert_eq!(
            lines(run.stdout())[2]["tool_result_meta"][0]["permission_decision"],
            json!({"decision":"accept","source":"config","reason_type":"rule"})
        );
    }
}

#[test]
fn missing_command() {
    let run = recorded(None, true);
    let records = lines(run.stdout());
    assert_eq!(
        records[0]["mcp_servers"],
        json!([{"name":SERVER,"source":"plugin","status":"failed"}])
    );
    assert!(!records[0]["tools"]
        .as_array()
        .unwrap()
        .contains(&json!(TOOL)));
    offered(&run, "");
    assert_eq!(records.last().unwrap()["result"], "Mock reply.");
}

fn inline(root: &Path) -> Vec<String> {
    plugin(root, "direct", json!({"peer":server(root,"direct",&[])}));
    vec!["--plugin-dir".into(), "./direct".into()]
}

#[test]
fn strict_omits_the_same_inline_server_that_runs_untrusted() {
    for strict in [true, false] {
        let run = stream(Setup::default(), |root| {
            let mut args = inline(root);
            if strict {
                args.push("--strict-mcp-config".into());
            }
            args
        });
        assert_eq!(run.stderr(), "");
        started(&run, "direct", !strict);
        offered(
            &run,
            if strict {
                ""
            } else {
                "\nmcp__plugin_direct_peer__echo"
            },
        );
        if strict {
            assert_eq!(lines(run.stdout())[0]["mcp_servers"], json!([]));
        }
    }
}

fn installed(source: &'static str) {
    let run = stream(
        Setup {
            trusted: source == "user",
            settings: vec![(
                source,
                json!({"enabledPlugins":{"extra@market":true}}).to_string(),
            )],
            ..Setup::default()
        },
        |root| {
            let dir = plugin(root, "extra", json!({"peer":server(root,"extra",&[])}));
            fs::create_dir_all(root.join("config/plugins")).unwrap();
            fs::write(
                root.join("config/plugins/installed_plugins.json"),
                json!({"version":2,"plugins":{"extra@market":[{"scope":"user","installPath":dir}]}})
                    .to_string(),
            )
            .unwrap();
            inline(root)
        },
    );
    let init = &lines(run.stdout())[0];
    assert_eq!(init["plugins"][1]["source"], "extra@market");
    if source == "project" {
        assert_eq!(run.stderr().lines().count(), 1);
        assert!(run
            .stderr()
            .contains("Ignoring 1 MCP server from plugin extra@market"));
    } else {
        assert_eq!(run.stderr(), "");
    }
    started(&run, "extra", false);
    started(&run, "direct", true);
    assert_eq!(
        init["mcp_servers"],
        json!([{"name":"plugin:direct:peer","source":"plugin","status":"connected"}])
    );
}

#[test]
fn installed_enabled_is_skipped_beside_inline() {
    installed("user");
}

#[test]
fn withheld_is_skipped_beside_untrusted_inline() {
    installed("project");
}

#[test]
fn plugin_and_file_order_after_project_and_dynamic() {
    let run = stream(
        Setup {
            trusted: true,
            ..Setup::default()
        },
        |root| {
            write_project(root, json!({"project":server(root,"project",&[])}));
            let mut args = dynamic(root, json!({"dynamic":server(root,"dynamic",&[])}));
            for name in ["z", "a"] {
                plugin(
                    root,
                    name,
                    json!({
                        "y":server(root,&format!("{name}y"),&[]),
                        "b":server(root,&format!("{name}b"),&[])
                    }),
                );
                args.extend(["--plugin-dir".into(), name.into()]);
            }
            args
        },
    );
    let names = [
        "project",
        "dynamic",
        "plugin:z:y",
        "plugin:z:b",
        "plugin:a:y",
        "plugin:a:b",
    ];
    let init = &lines(run.stdout())[0];
    assert_eq!(
        init["mcp_servers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        names
    );
    let mut tail = String::new();
    for name in names {
        tail.push_str(&format!("\nmcp__{}__echo", name.replace(':', "_")));
    }
    offered(&run, &tail);
    for name in ["project", "dynamic", "zy", "zb", "ay", "ab"] {
        started(&run, name, true);
    }
}

#[test]
fn prefix_collision() {
    let run = colliding_servers(
        |root| dynamic(root, json!({"plugin_x_y":server(root,"peer",&[])})),
        "echo",
    );
    assert_eq!(
        run.stderr(),
        "MCP server \"plugin:x:y\" was not started: its tool names would be the same as those of \"plugin_x_y\".\n"
    );
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([
            {"name":"plugin_x_y","source":"dynamic","status":"connected"},
            {"name":"plugin:x:y","source":"plugin","status":"failed"}
        ])
    );
}

#[test]
fn failed_server_still_blocks_a_prefix_collision() {
    let run = stream(Setup::default(), |root| {
        let mut args = dynamic(
            root,
            json!({"plugin_x_y":{"command":root.join("no-command"),"args":[]}}),
        );
        plugin(root, "x", json!({"y":server(root,"later",&[])}));
        args.extend(["--plugin-dir".into(), "./x".into()]);
        args
    });
    started(&run, "later", false);
    offered(&run, "");
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([
            {"name":"plugin_x_y","source":"dynamic","status":"failed"},
            {"name":"plugin:x:y","source":"plugin","status":"failed"}
        ])
    );
}

#[test]
fn plugin_name_collision() {
    let run = colliding_servers(
        |root| {
            let dir = plugin(root, "x", json!({"y":server(root,"peer",&[])}));
            fs::rename(&dir, dir.with_file_name("first")).unwrap();
            vec!["--plugin-dir".into(), "./first".into()]
        },
        "approve",
    );
    assert_eq!(
        run.stderr(),
        "MCP server \"plugin:x:y\" was not started: another server already has that name.\n"
    );
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([{"name":"plugin:x:y","source":"plugin","status":"connected"}])
    );
}

fn colliding_servers(first: impl Fn(&Path) -> Vec<String>, later_tool: &str) -> ToolRun {
    const ECHO: &str = "mcp__plugin_x_y__echo";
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
            args.extend(first(root));
            plugin(
                root,
                "x",
                json!({"y":server(root,"later",&["--tools",later_tool])}),
            );
            args.extend(["--plugin-dir", "./x", "--allowedTools", ECHO].map(str::to_owned));
            args
        },
        &Setup::default(),
        |_| vec![tool_use_script("msg_echo", ID, ECHO, r#"{"text":"hello"}"#)],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    started(&run, "later", false);
    offered(&run, &format!("\n{ECHO}"));
    let records = lines(run.stdout());
    let tools: Vec<_> = records[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| name.starts_with("mcp__"))
        .collect();
    assert_eq!(tools, [ECHO]);
    assert_eq!(
        records[2]["tool_result_meta"][0]["permission_decision"],
        json!({"decision":"accept","source":"config","reason_type":"rule"})
    );
    let log = log(&run);
    let calls: Vec<_> = log
        .iter()
        .filter(|e| e["msg"]["method"] == "tools/call")
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello");
    run
}

#[test]
fn invalid_names_and_entries_fail_without_launching() {
    let run = stream(Setup::default(), |root| {
        plugin(root, "odd.name", json!({"peer":server(root,"odd",&[])}));
        let mut entries = json!({});
        for name in ["bad.name", "http", "unknown", "unset"] {
            entries[name] = server(root, name, &[]);
        }
        entries["http"]["type"] = json!("http");
        entries["unknown"]["extra"] = json!(true);
        entries["unset"]["env"] = json!({"VALUE":"${RYUZI_MCP_TEST_UNSET}"});
        plugin(root, "valid", entries);
        ["--plugin-dir", "odd.name", "--plugin-dir", "valid"]
            .map(str::to_owned)
            .into()
    });
    assert_eq!(run.stderr(), "");
    for name in ["odd", "bad.name", "http", "unknown", "unset"] {
        started(&run, name, false);
    }
    let expected: Vec<_> = [
        "odd.name:peer",
        "valid:bad.name",
        "valid:http",
        "valid:unknown",
        "valid:unset",
    ]
    .map(|name| json!({"name":format!("plugin:{name}"),"source":"plugin","status":"failed"}))
    .into();
    assert_eq!(lines(run.stdout())[0]["mcp_servers"], json!(expected));
    offered(&run, "");
}

/// The comparator's root variable is accepted after Ryuzi's own (ADR 0046, amended).
#[test]
fn comparator_root_variable_starts_the_server() {
    let run = stream(Setup::default(), |root| {
        let mut entry = server(root, "legacy", &[]);
        entry["env"] = json!({"VALUE":"${CLAUDE_PLUGIN_ROOT}"});
        plugin(root, "valid", json!({"legacy":entry}));
        ["--plugin-dir", "valid"].map(str::to_owned).into()
    });
    assert_eq!(run.stderr(), "");
    started(&run, "legacy", true);
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        json!([{"name":"plugin:valid:legacy","source":"plugin","status":"connected"}])
    );
}

#[test]
fn malformed_plugin_files_each_get_one_notice() {
    let run = stream(Setup::default(), |root| {
        let mut args = Vec::new();
        for (name, contents) in [("broken", "{"), ("wrong", "{}"), ("unreadable", "")] {
            let dir = root.join("workspace").join(name);
            fs::create_dir(&dir).unwrap();
            if contents.is_empty() {
                fs::create_dir(dir.join(".mcp.json")).unwrap();
            } else {
                fs::write(dir.join(".mcp.json"), contents).unwrap();
            }
            args.extend(["--plugin-dir".into(), name.into()]);
        }
        args
    });
    let stderr = run.stderr();
    assert_eq!(stderr.lines().count(), 3);
    for (line, (name, problem)) in stderr.lines().zip([
        ("broken", "JSON"),
        ("wrong", "mcpServers"),
        ("unreadable", "read"),
    ]) {
        assert!(
            line.contains(name) && line.contains(problem) && line.contains(".mcp.json"),
            "{line}"
        );
    }
    assert_eq!(lines(run.stdout())[0]["mcp_servers"], json!([]));
}

#[test]
fn both_directories_expand_alongside_process_variables() {
    let run = stream(Setup::default(), |root| {
        let mut entry = server(root, "peer", &[]);
        entry["args"][3] = json!("${RYUZI_PLUGIN_DATA}/${UNSET_MCP_TEST:-fallback}");
        entry["env"] = json!({"TEST":"${RYUZI_PLUGIN_ROOT}:${RYUZI_PLUGIN_DATA}"});
        plugin(root, "probe", json!({"peer":entry}));
        vec!["--plugin-dir".into(), "probe".into()]
    });
    let data = run.dirs.dir("config").join("plugins/data/probe-inline");
    assert_eq!(
        log(&run)[0]["args"][3],
        format!("{}/fallback", data.to_string_lossy().replace('\\', "/"))
    );
    assert!(!data.exists());
}
