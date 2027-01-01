use super::*;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, Write};

// Re-enter the test executable with its stdin and stdout connected to the real MCP client.
fn probe() -> mcp::StdioConfig {
    let test = concat!(module_path!(), "::recorded_peer");
    mcp::StdioConfig {
        command: std::env::current_exe().unwrap().display().to_string(),
        args: vec![
            "--exact".into(),
            test.split_once("::").unwrap().1.into(),
            "--nocapture".into(),
            "--quiet".into(),
        ],
        env: [("RYUZI_TEST_PEER".into(), "probe".into())].into(),
    }
}

#[test]
fn recorded_peer() {
    let Ok(name) = std::env::var("RYUZI_TEST_PEER") else {
        return;
    };
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{name}.jsonl"))
        .unwrap();
    for line in std::io::stdin().lock().lines() {
        let msg: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let record = json!({"pid":std::process::id(),"msg":msg});
        writeln!(log, "{record}").unwrap();
        let id = &msg["id"];
        let mut result = match msg["method"].as_str().unwrap() {
            "server/discover" => {
                println!(
                    "{}",
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found: server/discover"}})
                );
                continue;
            }
            "initialize" => json!({
                "protocolVersion":"2025-11-25","serverInfo":{"name":"probe","version":"1.0.0"},
                "instructions":"PROBE_INSTRUCTIONS_KAPPA",
                "capabilities":{"tools":{},"prompts":{},"resources":{}}
            }),
            "notifications/initialized" => continue,
            "tools/list" => json!({"tools":[
                {"name":"echo","description":"Echo the text back.","inputSchema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}},
                {"name":"fail","description":"Fail with an error.","inputSchema":{"type":"object","properties":{}}}
            ]}),
            "prompts/list" if name == "approved" => json!({"prompts":[{"name":"hello",
                "description":"Greet by name.","arguments":[{"name":"name","required":true}]}]}),
            "resources/list" if name == "approved" => json!({"resources":[{"uri":"probe://note",
                "name":"note","mimeType":"text/plain"}]}),
            "prompts/list" => json!({"prompts":[]}),
            "resources/list" => json!({"resources":[]}),
            "tools/call" if msg["params"]["name"] == "slow" => {
                let id = id.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs(20));
                    println!(
                        "{}",
                        json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"SLOW_DONE_AFTER_20S"}]}})
                    );
                });
                continue;
            }
            "notifications/cancelled" => continue,
            _ => panic!("{msg}"),
        };
        if name.starts_with("from-") {
            if msg["method"] == "initialize" {
                result = json!({"protocolVersion":"2025-11-25","serverInfo":{"name":name,"version":"1.0.0"},"capabilities":{"tools":{}}});
            } else if msg["method"] == "tools/list" {
                result["tools"].as_array_mut().unwrap().truncate(1);
            }
        }
        if msg["method"] == "tools/list" && std::env::var("MCP_PROBE_MODE").is_ok() {
            result["tools"].as_array_mut().unwrap().push(json!({
                "name":"slow","description":"Wait twenty seconds to reply",
                "inputSchema":{"type":"object","properties":{}}
            }));
        }
        println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
    }
}

fn received(dir: &Path, name: &str) -> Vec<Value> {
    fs::read_to_string(dir.join(format!("{name}.jsonl")))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn check_rows(shell: &Shell, step: &Value) {
    let rows = shell.screen();
    for (index, want) in step["rows"].as_object().unwrap() {
        assert_eq!(
            rows[index.parse::<usize>().unwrap()],
            *want,
            "row {index}: {rows:?}"
        );
    }
}

/// Hold the first poll until the picker, rewind and clear have each changed the journal.
#[test]
fn pending_mcp_startup_follows_the_picked_rewound_and_cleared_session() {
    let scratch = Scratch::new("pending-mcp");
    let path = scratch.0.join("picked.jsonl");
    let mut boot = Boot::default();
    {
        let (mut shell, _) = journal_shell(
            &mut boot,
            vec![text("First."), text("Second.")],
            allow_bash(),
            None,
            &path,
        );
        shell.prompt("One");
        shell.prompt("Two");
    }
    let (writer, kept) = Writer::open(path, Path::new(r"D:\p\ws"), Entrypoint::Shell).unwrap();
    let reopened = journal::reopen(kept);
    let picked = Opened {
        id: "picked".into(),
        recorder: Recorder::reopened(Box::new(writer), &reopened),
        reopened,
    };
    let (startup, _shutdown) = mcp::Startup::begin(vec![("probe".into(), probe())], &scratch.0);
    let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.clone());
    shell.conversation.mcp_startup = Some((startup, vec![Record::Title("old".into())]));
    let pending = |shell: &Shell| shell.conversation.mcp_startup.as_ref().unwrap().1.clone();
    let expected = picked.reopened.records.clone();
    assert!(shell
        .resume_selected(Resume::Picker("/resume".into()), Some(picked), |_, _| {
            Ok(super::super::Answer::Proceed)
        })
        .unwrap());
    assert_eq!(pending(&shell), expected);

    shell.conversation.show_rewind();
    for key in [Key::Up, Key::Enter, Key::Char('1')] {
        shell.key(key);
    }
    let kept = journal::reopen(pending(&shell));
    assert!(kept.history.contains(&user("One")));
    assert!(!kept.history.contains(&user("Two")));
    assert!(shell.clear("/clear".into()));
    assert!(pending(&shell).is_empty());
    shell.wait(|s| s.conversation.mcp_startup.is_none());
}

#[test]
fn mcp_panel_reconnect_and_disable_120x40() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json"
    ))
    .unwrap();
    let scratch = Scratch::new("panel-reconnect");
    let state = scratch.0.join(".ryuzi.json");
    let key = profile::project_key(&scratch.0);
    let mut expected = json!({"projects":{&key:{"hasTrustDialogAccepted":true}}});
    fs::write(&state, expected.to_string()).unwrap();
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], Policy::default(), None);
    shell.workspace = scratch.0.clone();
    shell.conversation.mcp_state = Some(state.clone());
    shell.composer.set_mcp_configured(true);
    let (startup, _shutdown) = mcp::Startup::begin(vec![("probe".into(), probe())], &scratch.0);
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|s| s.conversation.mcp_startup.is_none());
    for (i, step) in fixture["steps"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .take(12)
        .skip(1)
    {
        if let Some(text) = step["input"]["text"].as_str() {
            for c in text.chars() {
                shell.key(Key::Char(c));
            }
            continue;
        }
        shell.key(match step["input"]["keys"][0].as_str().unwrap() {
            "Enter" => Key::Enter,
            "Down" => Key::Down,
            key => panic!("{key}"),
        });
        if i == 5 {
            shell.wait(|s| !s.conversation.panel_open());
        }
        check_rows(&shell, step);
    }
    let log = received(&scratch.0, "probe");
    let want = &fixture["expected"];
    assert_eq!(log.len(), 12);
    assert_ne!(log[0]["pid"], log[6]["pid"]);
    for process in log.as_chunks::<6>().0 {
        assert!(process.iter().all(|line| line["pid"] == process[0]["pid"]));
        let messages: Vec<_> = process.iter().map(|line| &line["msg"]).collect();
        let methods: Vec<_> = messages.iter().map(|m| &m["method"]).collect();
        assert_eq!(json!(methods), want["peerProcesses"][0]["received"]);
        let ids: Vec<_> = messages.iter().map(|m| &m["id"]).collect();
        assert_eq!(
            json!(ids),
            json!(["server-discover-probe-1", 0, null, 1, 2, 3])
        );
        let caps = &messages[0]["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"];
        assert_eq!(
            caps["extensions"]["io.modelcontextprotocol/tasks"],
            json!({})
        );
        assert!(messages[1]["params"]["capabilities"]
            .get("extensions")
            .is_none());
    }
    assert_eq!(record.provider.requests().len(), want["providerRequests"]);
    expected["projects"][&key]["disabledMcpServers"] =
        want["profileClaudeJsonAfter"]["projects[{wsForward}].disabledMcpServers"].clone();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(state).unwrap()).unwrap(),
        expected
    );
}

#[test]
fn mcp_slow_call_escape_120x40() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/protocols/mcp-slow-call-escape-120x40.json"
    ))
    .unwrap();
    let scratch = Scratch::new("mcp-slow");
    let steps = &fixture["steps"];
    let scripts = &fixture["provider"]["scripts"];
    let script = &scripts[0];
    let id = script["id"].as_str().unwrap();
    let call = Content::ToolUse(ToolUse {
        id: id.into(),
        name: script["tool"].as_str().unwrap().into(),
        input: script["input"].as_object().unwrap().clone(),
    });
    let launch = permission::Launch {
        allow: vec![Rule::parse(
            fixture["localSettings"]["permissions"]["allow"][0]
                .as_str()
                .unwrap(),
        )
        .unwrap()],
        ..Default::default()
    };
    let mut boot = Boot::default();
    let turns = vec![
        vec![call.clone()],
        text(scripts[1]["text"].as_str().unwrap()),
    ];
    let provider = anthropic().turns(turns).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.set_context(crate::domain::context::Context {
        environment: Some("Workspace".into()),
        ..Default::default()
    });
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Actions::new(Policy::new(&launch, &[], true), read_places(), effects);
    let actions = Arc::new(Mutex::new(
        actions.for_client(ClientCapabilities::all(), Entrypoint::Shell),
    ));
    let conversation = talk(chat).0.with_actions(actions, Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    let mut config = probe();
    config.env.insert("MCP_PROBE_MODE".into(), "slow".into());
    let (startup, _shutdown) = mcp::Startup::begin(vec![("probe".into(), config)], &scratch.0);
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|s| s.conversation.mcp_startup.is_none());
    shell.enter(steps[1]["input"]["text"].as_str().unwrap());
    let seen = |method: &str| {
        fs::read_to_string(scratch.0.join("probe.jsonl")).is_ok_and(|log| {
            log.lines()
                .any(|line| line.ends_with('}') && line.contains(method))
        })
    };
    shell.wait(|s| s.screen()[8].contains("Calling probe"));
    shell.wait(|_| seen("tools/call"));
    assert_eq!(shell.screen()[6], steps[1]["rows"]["6"]);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    shell.wait(|_| seen("notifications/cancelled"));
    check_rows(&shell, &steps[3]);
    assert_eq!(shell.screen()[8], "  No result recorded for 1 call");
    assert_eq!(
        shell.screen()[10],
        "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?"
    );
    let log = received(&scratch.0, "probe");
    let expected = &fixture["expected"];
    let call_json = expected["call"]
        .to_string()
        .replace("claudecode/toolUseId", "ryuzi/toolUseId");
    assert_eq!(
        log[6]["msg"],
        serde_json::from_str::<Value>(&call_json).unwrap()
    );
    assert_eq!(
        log[7]["msg"],
        serde_json::from_str::<Value>(expected["peerReceivedAfterCall"].as_str().unwrap()).unwrap()
    );
    assert_eq!(log.len(), 8);
    let next = steps[4]["input"]["text"].as_str().unwrap();
    shell.prompt(next);
    check_rows(&shell, &steps[4]);
    let requests = provider.requests();
    assert_eq!(
        requests.len(),
        expected["mainRequests"]["requests"]
            .as_array()
            .unwrap()
            .len()
    );
    for request in &requests {
        let environment = request.context.environment.as_deref().unwrap();
        for marker in expected["mainRequests"]["deferredTools"]["markers"]
            .as_array()
            .unwrap()
        {
            assert!(environment.contains(marker.as_str().unwrap()), "{marker}");
        }
        assert!(!request.tools.iter().any(|t| t.name.starts_with("mcp__")));
    }
    assert_eq!(
        requests[1].messages[1],
        Message::AssistantBlocks(vec![call])
    );
    assert_eq!(
        requests[1].messages[2],
        Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run(id, REJECTION)),
            Content::Text("[Request interrupted by user for tool use]\n".into()),
        ])
    );
    assert_eq!(requests[1].messages.last(), Some(&user(next)));
}

#[test]
fn mcp_prompt_submit_and_resource_name_120x40() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/mcp-prompt-submit-and-resource-name-120x40.json"
    ))
    .unwrap();
    let shared: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json"
    ))
    .unwrap();
    let approval = &fixture["launches"][0];
    let scratch = Scratch::new("mcp-approval");
    let mut config = probe();
    config
        .env
        .insert("RYUZI_TEST_PEER".into(), "approved".into());
    let server = json!({"command":config.command,"args":config.args,"env":config.env});
    fs::write(
        scratch.0.join(".mcp.json"),
        json!({"mcpServers":{"probe":server}}).to_string(),
    )
    .unwrap();
    let project = mcp::project_configs(mcp::project_servers(&scratch.0).unwrap());
    let dialog = Dialog::ProjectMcp(&project[0].0);
    let mut console = terminal::scripted("");
    let mut focus = dialog.first_focus();
    for i in 0..=1 {
        if i == 1 {
            for key in approval["steps"][1]["input"]["keys"].as_array().unwrap() {
                assert_eq!(key, "Up");
                assert!(dialog_key(&dialog, Key::Up, &mut focus, &mut console).is_none());
            }
        }
        let rows = dialog.rows(WIDTH, focus, false);
        for (key, want) in shared["launches"][0]["steps"][i]["rows"]
            .as_object()
            .unwrap()
        {
            if let Ok(index) = key.parse::<usize>() {
                assert_eq!(
                    rows[index],
                    want.as_str()
                        .unwrap()
                        .replace("{ruleFullWidth}", &"─".repeat(WIDTH))
                );
            }
        }
    }
    assert!(!scratch.0.join("approved.jsonl").exists());
    let Some(super::super::Answer::Mcp(choice @ settings::McpChoice::Use)) =
        dialog_key(&dialog, Key::Enter, &mut focus, &mut console)
    else {
        panic!("approval")
    };
    let file = scratch.0.join(".ryuzi/settings.local.json");
    settings::record_mcp_choice(&file, "probe", choice).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap()["enabledMcpjsonServers"],
        json!(["probe"])
    );
    let servers = mcp::Startup::servers(Default::default(), project, Default::default(), vec![]);
    let (startup, _shutdown) = mcp::Startup::begin(servers, &scratch.0);
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], Policy::default(), None);
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|s| s.conversation.mcp_startup.is_none());
    let log = received(&scratch.0, "approved");
    let methods: Vec<_> = log.iter().map(|line| &line["msg"]["method"]).collect();
    assert_eq!(json!(methods), approval["serverMethods"]);
    assert_eq!(
        log[1]["msg"]["params"]["capabilities"],
        fixture["serverInitialize"]["initialize"]["capabilities"]
    );
    assert_eq!(
        record.provider.requests().len(),
        approval["mockRequests"].as_array().unwrap().len()
    );
}

/// The shell with the servers that the user scope, `.mcp.json` and the local scope declare, once
/// their startup has ended.
fn launched<'a>(boot: &'a mut Boot, dir: &Path, scopes: [Value; 3]) -> (Shell<'a>, mcp::Shutdown) {
    let [user, project, local] = scopes.map(|scope| scope.as_object().unwrap().clone());
    let project = mcp::project_configs(project);
    let servers = mcp::Startup::shell_servers(user, project, local, vec![]);
    let (startup, shutdown) = mcp::Startup::begin(servers, dir);
    let (mut shell, _) = tool_shell(boot, vec![], Policy::default(), None);
    shell.workspace = dir.to_owned();
    shell.composer.set_mcp_configured(true);
    shell.conversation.mcp_state = Some(dir.join("profile").join(".ryuzi.json"));
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|s| s.conversation.mcp_startup.is_none());
    (shell, shutdown)
}

/// A Streamable HTTP server starts in the shell from each file that declares one, as it does in
/// print mode.
#[test]
fn http_servers_of_every_scope_start_in_the_shell() {
    let scratch = Scratch::new("http-scopes");
    let entry = || json!({"type":"http","url":mcp_move::listening_peer(&scratch.0)});
    let scopes = [
        json!({"mine":entry()}),
        json!({"shared":entry()}),
        json!({"here":entry()}),
    ];
    let mut boot = Boot::default();
    let (mut shell, _shutdown) = launched(&mut boot, &scratch.0, scopes);
    shell.enter("/mcp");
    let rows = shell.screen();
    for (heading, name) in [
        ("Project MCPs", "shared"),
        ("Local MCPs", "here"),
        ("User MCPs", "mine"),
    ] {
        let at = rows.iter().position(|row| row.contains(heading));
        let listed = &rows[at.unwrap_or_else(|| panic!("no {heading}: {rows:#?}")) + 1];
        assert!(listed.contains(&format!("✔ {name}")), "{listed}");
        assert!(listed.ends_with("3 tools"), "{listed}");
    }
}

/// A saved HTTP server that cannot be reached is told of, not left out without a word.
#[test]
fn a_saved_http_server_that_refuses_the_connection_leaves_a_notice() {
    let scratch = Scratch::new("http-refused");
    // The server's port of an open connection: nothing listens on it, and no other test gets it.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let _client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    drop(listener);
    let url = format!("http://{}/mcp", server.local_addr().unwrap());
    let scopes = [
        json!({"gone":{"type":"http","url":url}}),
        json!({}),
        json!({}),
    ];
    let mut boot = Boot::default();
    let (shell, _shutdown) = launched(&mut boot, &scratch.0, scopes);
    let rows = shell.screen();
    assert!(
        rows.iter()
            .any(|row| row.contains("MCP server \"gone\" failed")),
        "{rows:#?}"
    );
}

fn scope_replay(raw: &str) {
    let fixture: Value = serde_json::from_str(raw).unwrap();
    let scratch = Scratch::new(fixture["case"].as_str().unwrap());
    let steps = &fixture["steps"];
    let seeded = &fixture["seeded"];
    let trusted = seeded["removed"].as_array().unwrap().is_empty();
    if !trusted {
        let dialog = Dialog::Trust {
            workspace: &scratch.0,
            root: &TrustRoot::Folder,
            sets_environment: false,
        };
        let mut console = terminal::scripted("");
        let mut focus = dialog.first_focus();
        assert!(dialog_key(&dialog, Key::Down, &mut focus, &mut console).is_none());
        let rows = dialog.rows(WIDTH, focus, false);
        assert_eq!(rows[13], steps[1]["rows"]["13"]);
        assert_eq!(rows[14], steps[1]["rows"]["14"]);
        assert!(matches!(
            dialog_key(&dialog, Key::Enter, &mut focus, &mut console),
            Some(super::super::Answer::Proceed)
        ));
    }
    let stand_in = |marker: &str| {
        let mut config = probe();
        config.env.insert("RYUZI_TEST_PEER".into(), marker.into());
        config.args.extend(["--skip".into(), marker.into()]);
        config
    };
    let scope = |scope: &str| {
        seeded[scope]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, entry)| {
                let config = stand_in(entry["args"][3].as_str().unwrap());
                (
                    name.clone(),
                    json!({"command":config.command,"args":config.args,"env":config.env}),
                )
            })
            .collect()
    };
    let project = mcp::project_configs(scope("project"));
    for (name, _) in &project {
        assert_eq!(
            fixture["localSettings"]["enabledMcpjsonServers"],
            json!([name])
        );
    }
    let servers = mcp::Startup::servers(scope("user"), project, scope("local"), vec![]);
    let (startup, _shutdown) = mcp::Startup::begin(servers, &scratch.0);
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![], Policy::default(), None);
    shell.workspace = scratch.0.clone();
    shell.composer.set_mcp_configured(true);
    let state = scratch.0.join("profile").join(".ryuzi.json");
    shell.conversation.mcp_state = Some(state.clone());
    shell.conversation.mcp_startup = Some((startup, Vec::new()));
    shell.wait(|s| s.conversation.mcp_startup.is_none());
    let expected = &fixture["expected"];
    for server in expected["servers"].as_array().unwrap() {
        let marker = format!("from-{}", server["scope"].as_str().unwrap());
        if server["started"] == false {
            assert!(!scratch.0.join(format!("{marker}.jsonl")).exists());
        } else {
            let log = received(&scratch.0, &marker);
            let methods: Vec<_> = log.iter().map(|line| &line["msg"]["method"]).collect();
            assert_eq!(json!(methods), server["methods"]);
        }
    }
    let list = if trusted { 2 } else { 7 };
    shell.enter("/mcp");
    let rows = shell.screen();
    let path = state.display().to_string();
    let project = format!("[project: {}]", profile::project_key(&scratch.0));
    for (key, want) in steps[list]["rows"].as_object().unwrap() {
        let index: usize = key.parse().unwrap();
        if seeded["local"]["dup"].is_object() && index < 34 {
            continue;
        }
        let row = want.as_str().unwrap();
        let text = if row.contains("Local MCPs") {
            format!("    Local MCPs ({path} {project})")
        } else if row.contains("User MCPs") {
            format!("    User MCPs ({path})")
        } else if row.contains("Project MCPs") {
            format!(
                "    Project MCPs ({})",
                scratch.0.join(".mcp.json").display()
            )
        } else {
            row.to_owned()
        };
        assert_eq!(rows[index], view::cut(&text, WIDTH - 2), "row {key}");
    }
    if seeded["local"]["dup"].is_object() {
        assert!(rows.iter().any(|r| r == &steps[list]["rows"]["15"]));
        assert!(rows.iter().any(|r| r == &steps[list]["rows"]["19"]));
        assert!(rows.iter().any(|r| r == &steps[list]["rows"]["20"]));
        assert!(rows.iter().any(|r| r.contains("from-user")));
        assert!(rows.iter().any(|r| r.contains("from-local")));
    }
    if steps[list + 1]["input"]["keys"][0] == "Enter" {
        shell.key(Key::Enter);
        let details = shell.screen();
        let local = !seeded["local"].as_object().unwrap().is_empty();
        let at = if local { 30 } else { 31 };
        assert_eq!(details[at], format!("  Config location:  {path}"));
        if local {
            assert_eq!(details[31], format!("                    {project}"));
        }
        assert_eq!(details[32], steps[list + 1]["rows"]["32"]);
        assert!(details[at - 1].ends_with(if local { "from-local" } else { "from-user" }));
        shell.key(Key::Esc);
        assert_eq!(shell.screen(), rows);
    }
    shell.key(Key::Esc);
    assert!(!shell.conversation.panel_open());
    assert_eq!(
        record.provider.requests().len(),
        expected["providerRequests"]
    );
}

#[test]
fn ms_three_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-three-120x40.json"
    ));
}

#[test]
fn ms_user_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-user-120x40.json"
    ));
}

#[test]
fn ms_local_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-local-120x40.json"
    ));
}

#[test]
fn ms_same_name_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-same-name-120x40.json"
    ));
}

#[test]
fn ms_untrusted_user_yes_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-untrusted-user-yes-120x40.json"
    ));
}

#[test]
fn ms_untrusted_local_yes_120x40() {
    scope_replay(include_str!(
        "../../../../../../../tests/fixtures/protocols/ms-untrusted-local-yes-120x40.json"
    ));
}

/// fixtures/background/bg-mcp-question-120x40.json, tty-offer: the shell offers neither
/// McpTaskShowQuestion nor McpTaskResumePolling; a call of either draws its refusal under the
/// prompt without a row of its own, and the Model gets the recorded results.
#[test]
fn mcp_question_tools_are_refused_120x40() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/bg-mcp-question-120x40.json"
    ))
    .unwrap();
    let case = &fixture["cases"][0];
    assert_eq!(case["name"], "tty-offer");
    let queued = case["queue"].as_array().unwrap().iter();
    let turns = queued
        .map(|entry| match entry.get("queuedToolUse") {
            Some(call) => vec![Content::ToolUse(ToolUse {
                id: call["id"].as_str().unwrap().into(),
                name: call["name"].as_str().unwrap().into(),
                input: call["input"].as_object().unwrap().clone(),
            })],
            None => text(entry["text"].as_str().unwrap()),
        })
        .collect();
    let mut boot = Boot::default();
    let provider = anthropic().turns(turns).shared();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider,
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    let recorded = case["expect"]["screensFromThePrompt"]["look"]
        .as_array()
        .unwrap();
    let prompt = recorded[0].as_str().unwrap();
    shell.prompt(prompt.strip_prefix("❯ ").unwrap());
    let screen = shell.screen();
    let top = screen.iter().position(|row| row == prompt).unwrap();
    // Up to the reply: below it the two programs differ in what a finished Turn shows.
    let rows = 1 + recorded.iter().position(|row| row == "● Looked.").unwrap();
    assert_eq!(screen[top..top + rows], recorded[..rows], "{screen:#?}");
    let requests = record.provider.requests();
    let results: Vec<(&str, &str)> = requests
        .iter()
        .filter_map(|request| match request.messages.last() {
            Some(Message::UserBlocks(blocks)) => match &blocks[..] {
                [Content::ToolResult(result)] => {
                    Some((result.tool_use_id.as_str(), result.content.as_str()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    let recorded: Vec<(&str, &str)> = case["expect"]["toolResults"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| {
            let id = result["tool_use_id"].as_str().unwrap();
            (id, result["content"].as_str().unwrap())
        })
        .collect();
    assert_eq!(results, recorded);
}
