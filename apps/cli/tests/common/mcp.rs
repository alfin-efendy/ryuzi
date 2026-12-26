//! Print replays of fixtures/protocols/mcp-client-lifecycle-print.json.
use super::*;
use serde_json::Value;
#[path = "mcp_peer.rs"]
mod mcp_peer;
use mcp_peer::peer;

#[path = "mcp_plugin.rs"]
mod plugin;
#[path = "mcp_project.rs"]
mod project;

const NAME: &str = "mcp__peer__echo";
const ID: &str = "toolu_c11_000001";

fn fixture() -> Value {
    serde_json::from_str(
        include_str!("../../../../tests/fixtures/protocols/mcp-client-lifecycle-print.json")
            .replace("Claude requested", "Ryuzi requested")
            .as_str(),
    )
    .unwrap()
}

pub(super) fn server(root: &Path, name: &str, extra: &[&str]) -> Value {
    let mut args = json!([
        "--log",
        root.join(format!("{name}.jsonl")),
        "--name",
        "peer-server"
    ]);
    args.as_array_mut()
        .unwrap()
        .extend(extra.iter().map(|s| json!(s)));
    json!({"command":peer(),"args":args})
}

fn echo() -> String {
    tool_use_script("msg_toolu_c11_000001", ID, NAME, r#"{"text":"hello 1"}"#)
}

fn launch(
    servers: impl Fn(&Path) -> Value,
    options: &[&str],
    scripts: &[String],
    trusted: bool,
) -> ToolRun {
    let run = launch_with_notices(servers, options, scripts, trusted);
    assert_eq!(run.stderr(), "");
    run
}

fn launch_with_notices(
    servers: impl Fn(&Path) -> Value,
    options: &[&str],
    scripts: &[String],
    trusted: bool,
) -> ToolRun {
    let setup = Setup {
        trusted,
        ..Setup::default()
    };
    launch_with(servers, options, scripts, &setup)
}

fn launch_with(
    servers: impl Fn(&Path) -> Value,
    options: &[&str],
    scripts: &[String],
    setup: &Setup,
) -> ToolRun {
    let run = ToolRun::new_with_argv(
        |root| {
            let path = root.join("config.json");
            fs::write(&path, json!({"mcpServers":servers(root)}).to_string()).unwrap();
            [
                "-p",
                "Use the peer.",
                "--mcp-config",
                path.to_str().unwrap(),
                "--output-format",
                "stream-json",
                "--verbose",
            ]
            .into_iter()
            .chain(options.iter().copied())
            .map(str::to_owned)
            .collect()
        },
        setup,
        |_| scripts.to_vec(),
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    run
}

fn rewritten_names() -> ToolRun {
    let name = "mcp__s__files_read";
    launch_with_notices(
        |root| json!({"s":server(root,"peer",&["--list-names","files.read,x(y),a b,x_y_,"])}),
        &["--allowedTools", name],
        &[
            tool_use_script("msg_read", ID, name, r#"{"text":"read"}"#),
            tool_use_script("msg_search", "search", "ToolSearch", r#"{"query":"mcp"}"#),
        ],
        true,
    )
}

fn check_rewritten_offers(run: &ToolRun) {
    offered(run, "\nmcp__s__files_read\nmcp__s__x_y_\nmcp__s__a_b");
    let loaded = body(run, 2);
    let names = loaded["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .filter(|name| name.starts_with("mcp__"))
        .collect::<Vec<_>>();
    assert_eq!(names, ["mcp__s__a_b", "mcp__s__files_read", "mcp__s__x_y_"]);
}

#[test]
fn rewritten_offers() {
    check_rewritten_offers(&rewritten_names());
}

#[test]
fn rewritten_call() {
    let run = rewritten_names();
    let records = log(&run);
    let names: Vec<_> = records
        .iter()
        .filter(|r| r["msg"]["method"] == "tools/call")
        .map(|r| r["msg"]["params"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["files.read"]);
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: read");
}

#[test]
fn rewritten_owner_in_either_order() {
    for names in ["x(y),x_y_", "x_y_,x(y)"] {
        let name = "mcp__s__x_y_";
        let run = launch_with_notices(
            |root| json!({"s":server(root,"peer",&["--list-names",names])}),
            &["--allowedTools", name],
            &[tool_use_script("msg_call", ID, name, r#"{"text":"read"}"#)],
            true,
        );
        let records = log(&run);
        let call = records
            .iter()
            .find(|r| r["msg"]["method"] == "tools/call")
            .unwrap();
        assert_eq!(call["msg"]["params"]["name"], "x_y_");
    }
}

#[test]
fn rewritten_collision() {
    let run = rewritten_names();
    check_rewritten_offers(&run);
    assert_eq!(
        run.stderr()
            .lines()
            .find(|line| line.starts_with("MCP tool ")),
        Some(
            r#"MCP tool "x(y)" of server "s" is not offered: "mcp__s__x_y_" is already a tool of "s"."#
        )
    );
}

#[test]
fn rewritten_empty_name() {
    let run = rewritten_names();
    check_rewritten_offers(&run);
    assert_eq!(
        run.stderr()
            .lines()
            .find(|line| line.starts_with("MCP server ")),
        Some(r#"MCP server "s" skipped 1 tool without a name. First: ""."#)
    );
    assert_eq!(run.stderr().lines().count(), 2);
}

#[test]
fn rewritten_unicode_and_control_characters() {
    let run = launch_with_notices(
        |root| json!({"s":server(root,"peer",&["--list-names","A-9é.!,A-9_\x1b?,,"])}),
        &[],
        &[common::mock::text_script("done", "done")],
        true,
    );
    offered(&run, "\nmcp__s__A-9___");
    assert!(run
        .stderr()
        .contains(r#"MCP tool "A-9_\u{1b}?" of server "s" is not offered"#));
    assert!(run.stderr().contains("skipped 2 tools without a name"));
}

#[test]
fn collision_on_stderr() {
    let run = launch_with_notices(
        |root| json!({"a":server(root,"a",&["--list-names","b__c"]), "a__b":server(root,"b",&["--list-names","c"])}),
        &[],
        &[common::mock::text_script("done", "done")],
        true,
    );
    assert_eq!(
        run.stderr().trim(),
        r#"MCP tool "c" of server "a__b" is not offered: "mcp__a__b__c" is already a tool of "a"."#
    );
    offered(&run, "\nmcp__a__b__c");
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}

fn log(run: &ToolRun) -> Vec<Value> {
    let log = lines(&fs::read_to_string(run.dirs.harness().join("peer.jsonl")).unwrap());
    assert_eq!(log[0]["type"], "start");
    assert_eq!(log[0]["cwd"], json!(run.dirs.workspace));
    assert_eq!(log.last().unwrap()["type"], "eof");
    log
}

fn body(run: &ToolRun, i: usize) -> Value {
    serde_json::from_str(run.requests[i]["bodyUtf8"].str()).unwrap()
}

fn offered(run: &ToolRun, tail: &str) {
    let first = body(run, 0);
    let names: Vec<_> = first["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, OFFERED);
    let env = &first["messages"][1];
    assert_eq!(env["role"], "system");
    let content = &env["content"];
    let text = content
        .as_str()
        .unwrap_or_else(|| content[0]["text"].as_str().unwrap());
    assert!(
        text.ends_with(&format!("{}{tail}", common::ANNOUNCEMENT)),
        "{text}"
    );
    assert!(!first.to_string().contains("Echo the given text."));
    assert!(!first.to_string().contains("Text to echo"));
}

fn fields(record: &Value, expected: &Value) {
    for (key, value) in expected.as_object().unwrap() {
        if value == "absent" {
            assert!(record.get(key).is_none(), "{key}");
        } else {
            assert_eq!(&record[key], value, "{key}");
        }
    }
}

fn record_kinds(records: &[Value]) -> Value {
    let kinds: Vec<_> = records
        .iter()
        .map(|r| {
            let kind = r["type"].as_str().unwrap();
            r["subtype"]
                .as_str()
                .map_or(kind.to_owned(), |s| format!("{kind}/{s}"))
        })
        .collect();
    json!(kinds)
}

fn replay(i: usize) {
    let f = fixture();
    let case = &f["cases"][i];
    let expected = &f["cases"][if i == 2 { 0 } else { i }]["expect"];
    let extra: Vec<_> = case["peerArgs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_str().unwrap())
        .collect();
    let options = if i == 1 {
        &[][..]
    } else {
        &["--allowedTools", NAME]
    };
    let run = launch(
        |root| json!({"peer":server(root,"peer",&extra)}),
        options,
        &[echo()],
        true,
    );
    assert_eq!(run.requests.len(), 2);
    for index in 0..2 {
        assert_eq!(body(&run, index)["model"], MODEL);
    }
    offered(&run, if i == 3 { "" } else { "\nmcp__peer__echo" });
    let records = lines(run.stdout());
    assert_eq!(
        record_kinds(&records),
        expected
            .get("records")
            .unwrap_or(&f["cases"][0]["expect"]["records"])
            .clone()
    );
    let init = &f["cases"][if i == 3 { 3 } else { 0 }]["expect"]["init"];
    assert_eq!(records[0]["mcp_servers"], init["mcp_servers"]);
    let tools = records[0]["tools"].as_array().unwrap();
    assert_eq!(tools.last().unwrap() == NAME, i != 3);
    assert_eq!(
        records[1]["tool_use_meta"],
        expected
            .get("assistantToolUseMeta")
            .unwrap_or(&f["cases"][0]["expect"]["assistantToolUseMeta"])
            .clone()
    );
    if i == 1 {
        fields(&records[2], &expected["permissionDeniedRecord"]);
    }
    let user = &records[records.len() - 3];
    fields(
        user,
        expected
            .get("userRecord")
            .unwrap_or(&expected["userRecordMeta"]),
    );
    fields(records.last().unwrap(), &expected["result"]);
    let mut sent: Value = serde_json::from_str(&run.tool_results(1)[0].to_text()).unwrap();
    // The Messages adapter can send only a string for a non-image result.
    // Check that exact wire value, then compare all fields in the fixture's block form.
    if matches!(i, 0 | 2) {
        assert_eq!(sent["content"], "echo: hello 1");
        sent["content"] = json!([{"type":"text","text":sent["content"]}]);
    }
    assert_eq!(sent, expected["secondRequestToolResult"]);
    let log = log(&run);
    let count = match i {
        1 => 7,
        3 => 4,
        _ => 9,
    };
    assert_eq!(log.len(), count + 2);
    for (actual, line) in log[1..=count]
        .iter()
        .zip(f["peerTranscript"]["lines"].as_array().unwrap())
    {
        assert_eq!(actual["type"], line["dir"]);
        let mut wanted: Value = serde_json::from_str(
            &line["line"]
                .as_str()
                .unwrap()
                .replace("claudecode/toolUseId", "ryuzi/toolUseId"),
        )
        .unwrap();
        // fixtures/protocols/mcp-client-lifecycle-print.json records a description in both requests.
        let client = json!({
            "name":"ryuzi","title":"Ryuzi","version":env!("CARGO_PKG_VERSION"),
            "description":"A coding agent that works in your terminal."
        });
        if wanted["method"] == "initialize" {
            wanted["params"]["clientInfo"] = client;
        } else if wanted["method"] == "server/discover" {
            wanted["params"]["_meta"]["io.modelcontextprotocol/clientInfo"] = client;
        } else if wanted["result"]["protocolVersion"].is_string() && !extra.is_empty() {
            wanted["result"]["protocolVersion"] = json!(extra[1]);
        }
        assert_eq!(actual["line"], wanted.to_string());
    }
    let journal = run
        .dirs
        .entries("config")
        .into_iter()
        .find(|s| s.ends_with(".jsonl"))
        .unwrap();
    let entries = lines(&fs::read_to_string(run.dirs.dir("config").join(journal)).unwrap());
    assert!(entries
        .iter()
        .any(|e| e["message"]["content"][0]["id"] == ID));
    let result = entries
        .iter()
        .find(|e| e["message"]["content"][0]["tool_use_id"] == ID)
        .unwrap();
    assert_eq!(result["message"]["content"][0]["content"], sent["content"]);
    if i != 3 {
        assert_eq!(
            result["permissionDecision"],
            user["tool_result_meta"][0]["permission_decision"]
        );
    }
}

#[test]
fn allowed() {
    replay(0)
}
#[test]
fn default_denied() {
    replay(1)
}
#[test]
fn older() {
    replay(2)
}
#[test]
fn unsupported() {
    replay(3)
}

#[test]
fn ordered_untrusted() {
    let run = launch(
        |root| json!({"z":server(root,"z",&["--tools","echo,approve"]),"a":server(root,"a",&[])}),
        &[],
        &[],
        false,
    );
    offered(&run, "\nmcp__z__echo\nmcp__z__approve\nmcp__a__echo");
    let records = lines(run.stdout());
    assert_eq!(records[0]["mcp_servers"][0]["name"], "z");
    assert_eq!(records[0]["mcp_servers"][1]["name"], "a");
}

#[test]
fn cannot_start() {
    let run = launch(
        |root| json!({"peer":{"command":root.join("no-command"),"args":[]}}),
        &["--allowedTools", NAME],
        &[echo()],
        false,
    );
    offered(&run, "");
    assert_eq!(
        lines(run.stdout())[0]["mcp_servers"],
        fixture()["cases"][3]["expect"]["init"]["mcp_servers"]
    );
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        fixture()["cases"][3]["expect"]["secondRequestToolResult"]["content"]
    );
}

#[test]
fn deny_rule() {
    let run = launch(
        |root| json!({"peer":server(root,"peer",&[])}),
        &["--allowedTools", NAME, "--disallowedTools", NAME],
        &[echo()],
        false,
    );
    assert_eq!(run.tool_results(1)[0]["is_error"].to_text(), "true");
    assert!(!log(&run).iter().any(|l| l["msg"]["method"] == "tools/call"));
}

#[test]
fn select() {
    let select = tool_use_script(
        "msg_s",
        "s",
        "ToolSearch",
        r#"{"query":"select:mcp__peer__echo"}"#,
    );
    let run = launch(
        |root| json!({"peer":server(root,"peer",&[])}),
        &["--allowedTools", NAME],
        &[select, echo()],
        false,
    );
    offered(&run, "\nmcp__peer__echo");
    let list: Value = serde_json::from_str(log(&run)[7]["line"].as_str().unwrap()).unwrap();
    let tool = &list["result"]["tools"][0];
    let definition =
        json!({"name":NAME,"description":tool["description"],"input_schema":tool["inputSchema"]});
    assert!(body(&run, 1)["tools"]
        .as_array()
        .unwrap()
        .contains(&definition));
    assert!(run.tool_results(1)[0]["content"]
        .str()
        .contains("Echo the given text."));
    assert_eq!(run.tool_results(2)[0]["content"].str(), "echo: hello 1");
}

fn refused(form: &str, problem: &str) {
    let run = ToolRun::new_with_argv(
        |root| {
            let path = root.join("config.json");
            let mut config = json!({"mcpServers":{"peer":server(root,"peer",&[])}});
            let mut args = vec!["-p".into(), "Hello".into(), "--mcp-config".into()];
            match form {
                "inline" => args.push(config.to_string()),
                "equals" => args[2] = format!("--mcp-config={}", path.display()),
                "repeated" => args.extend([path.display().to_string(), "--mcp-config".into()]),
                "several" => args.push(path.display().to_string()),
                "env" => config["mcpServers"]["peer"]["env"] = json!({"bad":1}),
                "args" => config["mcpServers"]["peer"]["args"] = json!([42]),
                "name" => config["mcpServers"]["my peer"] = server(root, "peer", &[]),
                "type" | "url" => config["mcpServers"]["extra"] = json!({(form):"http"}),
                _ => {}
            }
            fs::write(
                &path,
                if form == "bad" {
                    "{".into()
                } else {
                    config.to_string()
                },
            )
            .unwrap();
            if !matches!(form, "inline" | "equals" | "missing") {
                args.push(path.display().to_string());
            }
            args
        },
        &Setup::default(),
        |_| vec![],
    );
    assert_eq!(run.code(), Some(1));
    assert!(
        run.stderr().contains("--mcp-config") && run.stderr().contains(problem),
        "{}",
        run.stderr()
    );
    assert!(run.requests.is_empty());
    assert!(!run.dirs.harness().join("peer.jsonl").exists());
}
#[test]
fn invalid_config_options() {
    for (form, problem) in [
        ("equals", "file"),
        ("missing", "one"),
        ("repeated", "one"),
        ("env", "env"),
        ("args", "args"),
        ("name", "unsupported server name"),
    ] {
        refused(form, problem);
    }
}

#[test]
fn early_exit_closes_peer() {
    let run = ToolRun::new_with_argv(
        |root| {
            let path = root.join("config.json");
            let mut config = server(root, "peer", &[]);
            config["env"] = json!({"TEST_PEER_ENV":"yes"});
            fs::write(&path, json!({"mcpServers":{"peer":config}}).to_string()).unwrap();
            [
                "-p",
                "Hello",
                "--mcp-config",
                path.to_str().unwrap(),
                "--output-format",
                "stream-json",
            ]
            .map(str::to_owned)
            .into()
        },
        &Setup::default(),
        |_| vec![],
    );
    assert_eq!(run.code(), Some(1));
    assert!(run.stderr().contains("--verbose"));
    assert!(run.requests.is_empty());
    assert!(log(&run)[0]["envNames"]
        .as_array()
        .unwrap()
        .contains(&json!("TEST_PEER_ENV")));
}

#[test]
fn inline() {
    refused("inline", "file")
}
#[test]
fn several() {
    refused("several", "one")
}
#[test]
fn typed() {
    refused("type", "type")
}
#[test]
fn url() {
    refused("url", "url")
}
#[test]
fn invalid_json() {
    refused("bad", "JSON")
}

#[test]
fn mcp_client_faults_print() {
    client_faults(&Setup {
        trusted: true,
        ..Setup::default()
    });
}

/// With RYUZI_AUTO_BACKGROUND_TASKS each call runs apart, so that it can move to the background
/// (F12 R36): one that is answered before the delay, two minutes without a variable, is told and
/// leaves its server as any other call does.
#[test]
fn mcp_client_faults_print_with_automatic_backgrounding() {
    client_faults(&Setup {
        trusted: true,
        env: vec![("RYUZI_AUTO_BACKGROUND_TASKS", "1".into())],
        ..Setup::default()
    });
}

/// Replays fixtures/protocols/mcp-client-faults-print.json in `setup`.
fn client_faults(setup: &Setup) {
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-client-faults-print.json"
    ))
    .unwrap();
    for case in f["cases"].as_array().unwrap() {
        let expected = &case["expect"];
        let calls = case["calls"].as_u64().unwrap() as usize;
        let scripts: Vec<_> = (1..=calls)
            .map(|n| {
                let id = format!("toolu_c11_{n:06}");
                tool_use_script(
                    &format!("msg_{id}"),
                    &id,
                    NAME,
                    &json!({"text":format!("hello {n}")}).to_string(),
                )
            })
            .collect();
        let run = launch_with(
            |root| {
                let mut peer = server(root, "peer", &[]);
                for arg in case["peerArgs"].as_array().unwrap() {
                    let arg = arg.as_str().unwrap();
                    peer["args"]
                        .as_array_mut()
                        .unwrap()
                        .push(if arg.starts_with("{root}") {
                            json!(root.join("faults-once"))
                        } else {
                            json!(arg)
                        });
                }
                if case.get("configTimeout").is_some() {
                    peer["timeout"] = json!(3000);
                }
                json!({"peer":peer})
            },
            &["--allowedTools", NAME],
            &scripts,
            setup,
        );
        assert_eq!(run.stderr(), "");
        let records = lines(run.stdout());
        assert_eq!(record_kinds(&records), expected["records"]);
        assert_eq!(records[0]["mcp_servers"][0]["status"], "connected");
        let success = &f["cases"][1]["expect"]["result"];
        fields(
            records.last().unwrap(),
            expected.get("result").unwrap_or(success),
        );
        assert_eq!(run.requests.len(), calls + 1);
        offered(&run, "\nmcp__peer__echo");
        let log = lines(&fs::read_to_string(run.dirs.harness().join("peer.jsonl")).unwrap());
        let mut messages = log.iter().filter(|r| r["type"] == "in").map(|r| &r["msg"]);
        let mut restart = false;
        for n in 1..=calls {
            if n == 1 || restart {
                assert_eq!(messages.next().unwrap()["method"], "server/discover");
                let init = messages.next().unwrap();
                assert_eq!(init["method"], "initialize");
                assert_eq!(init["id"], 0);
                assert_eq!(
                    messages.next().unwrap()["method"],
                    "notifications/initialized"
                );
                if !restart {
                    let list = messages.next().unwrap();
                    assert_eq!(list["method"], "tools/list");
                    assert_eq!(list["id"], 1);
                }
            }
            let id = if restart { 1 } else { n + 1 };
            let item = &expected["toolResults"][n - 1];
            let result = item.get("tool_result").unwrap_or(&expected["toolResult"]);
            let tool_id = &result["tool_use_id"];
            assert_eq!(
                messages.next().unwrap(),
                &json!({
                    "jsonrpc":"2.0","id":id,"method":"tools/call","params":{
                        "name":"echo","arguments":{"text":format!("hello {n}")},
                        "_meta":{"ryuzi/toolUseId":tool_id,"progressToken":id}
                    }
                })
            );
            let mut wanted = result.clone();
            if wanted["content"].is_array() {
                wanted["content"] = wanted["content"][0]["text"].clone();
            }
            assert_eq!(body(&run, n)["tools"], body(&run, 0)["tools"]);
            let sent: Value = serde_json::from_str(&run.tool_results(n)[0].to_text()).unwrap();
            fields(&sent, &wanted);
            fields(&journal_result(&run, tool_id), result);
            let user = &records[2 * n];
            assert_eq!(
                user["tool_result_meta"],
                json!([{"id":tool_id,
                "permission_decision":{"decision":"accept","source":"config","reason_type":"rule"}}])
            );
            if let Some(value) = item
                .get("tool_use_result")
                .or(expected.get("tool_use_result"))
            {
                assert_eq!(&user["tool_use_result"], value);
            }
            restart = wanted["content"] == "Connection closed";
        }
        if let Some(cancel) = expected["peerReceivedAfterCall"].as_str() {
            assert_eq!(
                messages.next().unwrap(),
                &serde_json::from_str::<Value>(cancel).unwrap()
            );
        }
        assert!(messages.next().is_none());
        assert_eq!(
            log.last().unwrap()["type"],
            if restart { "exit" } else { "eof" }
        );
        let starts = log.iter().filter(|r| r["type"] == "start").count();
        assert_eq!(starts, if calls > 1 { 2 } else { 1 });
    }
}

#[test]
fn mcp_serve_stdio() {
    use std::io::{BufRead, BufReader, Write};

    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-serve-stdio.json"
    ))
    .unwrap();
    let argv: Vec<String> = serde_json::from_value(f["argv"].clone()).unwrap();
    for case in f["cases"].as_array().unwrap() {
        let dirs = FreshDirs::new();
        let path = dirs.workspace.join("note.txt");
        fs::write(&path, "c11 note\n").unwrap();
        let key = dirs.workspace.to_string_lossy().replace('\\', "/");
        fs::write(
            dirs.dir("config").join(".ryuzi.json"),
            json!({"projects":{key:{"hasTrustDialogAccepted":true}}}).to_string(),
        )
        .unwrap();
        let mock = MockProvider::start(dirs.harness(), "unexpected");
        let mut child = dirs
            .command(&argv)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        for exchange in case["exchange"].as_array().unwrap() {
            let line = exchange["in"].as_str().unwrap();
            if line.starts_with("end of file") {
                break;
            }
            let mut request = line.to_owned();
            if line.contains("{ws}") {
                let mut read: Value = serde_json::from_str(line).unwrap();
                read["params"]["arguments"]["file_path"] = json!(path);
                request = read.to_string();
            }
            writeln!(input, "{request}").unwrap();
            let Some(reply) = exchange["out"].as_str() else {
                continue;
            };
            let mut answer = String::new();
            output.read_line(&mut answer).unwrap();
            assert!(answer.ends_with('\n') && !answer.ends_with("\r\n"));
            if reply.contains("tools/list") {
                let actual: Value = serde_json::from_str(&answer).unwrap();
                let request: Value = serde_json::from_str(line).unwrap();
                let tools = &actual["result"]["tools"];
                let names: Vec<_> = tools
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|entry| {
                        let schema = &entry["inputSchema"];
                        assert_eq!(schema["type"], "object");
                        assert!(schema["properties"].is_object());
                        assert!(schema["$schema"].is_string());
                        assert!(schema["additionalProperties"].is_boolean());
                        assert!(entry["description"].is_string());
                        assert!(
                            entry.get("annotations").is_none()
                                && entry.get("outputSchema").is_none()
                        );
                        entry["name"].clone()
                    })
                    .collect();
                assert_eq!(json!(names), f["toolsList"]["names"]);
                let envelope = json!({"result":{"tools":tools},"jsonrpc":"2.0","id":request["id"]});
                assert_eq!(answer, format!("{envelope}\n"));
            } else {
                let mut wanted: Value = serde_json::from_str(reply).unwrap();
                if wanted["result"]["serverInfo"].is_object() {
                    wanted["result"]["serverInfo"] =
                        json!({"name":"ryuzi","version":env!("CARGO_PKG_VERSION")});
                }
                if reply.contains("{ws}") {
                    let text = &mut wanted["result"]["content"][0]["text"];
                    let mut file: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
                    file["file"]["filePath"] = json!(path);
                    *text = json!(file.to_string());
                }
                assert_eq!(answer, format!("{wanted}\n"));
            }
        }
        drop(input);
        assert!(output.fill_buf().unwrap().is_empty());
        let exit = child.wait_with_output().unwrap();
        assert_eq!(json!(exit.status.code()), f["expected"]["exitCode"]);
        assert!(exit.stderr.is_empty());
        assert!(mock.finish().is_empty());
        assert_eq!(dirs.entries("workspace"), ["note.txt"]);
        assert_eq!(fs::read(path).unwrap(), b"c11 note\n");
        assert!(!dirs.entries("config").iter().any(|p| p.ends_with(".jsonl")));
    }
}

#[test]
fn bypass_and_faults() {
    let run = launch(
        |root| json!({"peer":server(root,"peer",&["--fault","1=tool-error","--fault","2=error","--fault","3=exit"])}),
        &["--permission-mode", "bypassPermissions"],
        &(0..3)
            .map(|i| tool_use_script(&format!("msg_{i}"), &format!("t{i}"), NAME, "{}"))
            .collect::<Vec<_>>(),
        false,
    );
    assert_eq!(run.requests.len(), 4);
    for (i, message) in [
        "mcp-peer tool error",
        "mcp-peer fault",
        "MCP server closed its output",
    ]
    .iter()
    .enumerate()
    {
        let result = &run.tool_results(i + 1)[0];
        assert_eq!(result["is_error"].to_text(), "true");
        assert!(result["content"].to_text().contains(message));
    }
}

fn only_peer(root: &Path) -> Value {
    json!({"peer":server(root,"peer",&[])})
}

/// The settings of a trusted run whose user file holds one permission `list` with `rule`.
fn user_rule(list: &str, rule: &str) -> Setup {
    Setup {
        trusted: true,
        settings: vec![("user", rule_file(list, rule))],
        ..Setup::default()
    }
}

/// The call of `name` got no grant: the print refusal, its record, and no call at `servers`.
fn check_refused(run: &ToolRun, name: &str, servers: &[&str]) {
    let refused = &run.tool_results(1)[0];
    assert_eq!(refused["is_error"].to_text(), "true");
    assert_eq!(
        refused["content"].str(),
        format!("Ryuzi requested permissions to use {name}, but you haven't granted it yet.")
    );
    assert!(lines(run.stdout())
        .iter()
        .any(|record| record["subtype"] == "permission_denied" && record["tool_name"] == name));
    assert_eq!(last_record(run)["permission_denials"][0]["tool_name"], name);
    for server in servers {
        assert!(tool_calls(&server_log(run, server)).is_empty(), "{server}");
    }
}

/// A deny rule took every tool of `servers` away: none listed, announced or offered, the
/// servers still connected, and the call of `name` answered as an unknown tool.
fn check_removed(run: &ToolRun, name: &str, servers: &[&str]) {
    offered(run, "");
    let init = &lines(run.stdout())[0];
    assert!(!init["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool.as_str().unwrap().starts_with("mcp__")));
    let listed: Vec<_> = init["mcp_servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|server| (server["name"].as_str(), server["status"].as_str()))
        .collect();
    let connected: Vec<_> = servers
        .iter()
        .map(|server| (Some(*server), Some("connected")))
        .collect();
    assert_eq!(listed, connected);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"].to_text(), "true");
    assert_eq!(
        result["content"].str(),
        format!("<tool_use_error>Error: No such tool available: {name}</tool_use_error>")
    );
    for server in servers {
        assert!(tool_calls(&server_log(run, server)).is_empty(), "{server}");
    }
}

/// Measurement server-rules, cases a-bare and a-star: a rule for the whole server allows its
/// tools. A tool-server name with parentheses is no rule.
#[test]
fn inexact_rules() {
    for (rule, allowed) in [
        ("mcp__peer", true),
        ("mcp__peer__*", true),
        ("mcp__peer__echo(*)", false),
    ] {
        let run = launch(only_peer, &["--allowedTools", rule], &[echo()], false);
        let result = &run.tool_results(1)[0];
        match allowed {
            true => assert_eq!(result["content"].str(), "echo: hello 1", "{rule}"),
            false => assert_eq!(result["is_error"].to_text(), "true", "{rule}"),
        }
        assert_eq!(tool_calls(&log(&run)).len(), usize::from(allowed), "{rule}");
    }
}

/// Measurement server-rules, batch p. The model always calls ts's echo.
fn pattern_run(servers: &[&str], options: &[&str], setup: Setup) -> ToolRun {
    launch_case(
        |root| {
            let mut config = json!({});
            for &name in servers {
                config[name] = server(root, name, &["--list-names", "echo,fail"]);
            }
            config
        },
        options,
        &[tool_use_script(
            "msg_ts",
            ID,
            TS_ECHO,
            r#"{"text":"hello 1"}"#,
        )],
        setup,
    )
}

fn pattern_deny(servers: &[&str], rule: &str, remaining: &[&str]) -> ToolRun {
    let run = pattern_run(
        servers,
        &["--allowedTools", TS_ECHO, "--disallowedTools", rule],
        Setup::default(),
    );
    let init = &lines(run.stdout())[0];
    let names: Vec<_> = init["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| name.starts_with("mcp__"))
        .collect();
    assert_eq!(names, remaining);
    assert_eq!(last_record(&run)["permission_denials"], json!([]));
    if remaining.contains(&TS_ECHO) {
        assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
    } else {
        assert_eq!(
            run.tool_results(1)[0]["content"].str(),
            format!("<tool_use_error>Error: No such tool available: {TS_ECHO}</tool_use_error>")
        );
        for server in servers {
            assert!(tool_calls(&server_log(&run, server)).is_empty());
        }
    }
    run
}

#[test]
fn p_deny_mid() {
    let run = pattern_deny(&["ts"], "mcp__ts__e*o", &["mcp__ts__fail"]);
    offered(&run, "\nmcp__ts__fail");
}

#[test]
fn p_deny_server() {
    let run = pattern_deny(
        &["ts", "tu"],
        "mcp__t*__echo",
        &["mcp__ts__fail", "mcp__tu__fail"],
    );
    offered(&run, "\nmcp__ts__fail\nmcp__tu__fail");
}

#[test]
fn p_deny_builtin() {
    let run = pattern_deny(&["ts"], "Ba*", &[TS_ECHO, "mcp__ts__fail"]);
    let init = &lines(run.stdout())[0];
    assert!(!init["tools"].as_array().unwrap().contains(&json!("Bash")));
}

#[test]
fn p_deny_anything() {
    let run = pattern_deny(&["ts"], "*", &[]);
    assert_eq!(lines(run.stdout())[0]["tools"], json!([]));
}

#[test]
fn p_settings_ask() {
    let run = pattern_run(
        &["ts"],
        &["--allowedTools", TS_ECHO],
        user_rule("ask", "mcp__ts__ec*"),
    );
    offered(&run, "\nmcp__ts__echo\nmcp__ts__fail");
    check_refused(&run, TS_ECHO, &["ts"]);
    assert_eq!(
        last_record(&run)["permission_denials"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn p_allow_mid() {
    let run = pattern_run(
        &["ts"],
        &["--allowedTools", "mcp__ts__e*o"],
        Setup::default(),
    );
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
    assert_eq!(tool_calls(&server_log(&run, "ts")).len(), 1);
}

#[test]
fn p_allow_server() {
    let run = pattern_run(
        &["ts"],
        &["--allowedTools", "mcp__t*__echo"],
        Setup::default(),
    );
    check_refused(&run, TS_ECHO, &["ts"]);
}

/// Measurement server-rules, cases d-bare and d-every: a deny rule for the server comes before
/// an allow rule for its tool.
#[test]
fn server_deny_rules_remove_the_tools() {
    for deny in ["mcp__peer", "mcp__peer__*", "mcp__*"] {
        let run = launch(
            only_peer,
            &["--allowedTools", NAME, "--disallowedTools", deny],
            &[echo()],
            false,
        );
        check_removed(&run, NAME, &["peer"]);
    }
}

/// Measurement server-rules, case ts-select-denied.
#[test]
fn server_deny_rule_hides_the_tools_from_tool_search() {
    let select = tool_use_script(
        "msg_s",
        "s",
        "ToolSearch",
        r#"{"query":"select:mcp__peer__echo"}"#,
    );
    let run = launch(
        only_peer,
        &["--disallowedTools", "mcp__peer"],
        &[select],
        false,
    );
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "No matching deferred tools found"
    );
}

/// Measurement server-rules, cases d-one-of-two and ts-keyword-denied.
#[test]
fn server_deny_rule_leaves_another_server() {
    let search = tool_use_script("msg_s", "s", "ToolSearch", r#"{"query":"echo"}"#);
    let call = tool_use_script("msg_ts", "toolu_ts", TS_ECHO, r#"{"text":"hello 1"}"#);
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&[]),"tu":server(root,"tu",&[])}),
        &["--allowedTools", TS_ECHO, "--disallowedTools", "mcp__tu"],
        &[search, call],
        Setup {
            trusted: true,
            ..Setup::default()
        },
    );
    offered(&run, "\nmcp__ts__echo");
    let init = &lines(run.stdout())[0];
    let names: Vec<_> = init["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| name.starts_with("mcp__"))
        .collect();
    assert_eq!(names, [TS_ECHO]);
    let found = run.tool_results(1)[0]["content"].to_text();
    assert!(
        found.contains(TS_ECHO) && !found.contains("mcp__tu__echo"),
        "{found}"
    );
    assert_eq!(run.tool_results(2)[0]["content"].str(), "echo: hello 1");
    assert_eq!(tool_calls(&server_log(&run, "ts")).len(), 1);
    assert!(tool_calls(&server_log(&run, "tu")).is_empty());
}

/// Measurement server-rules, cases a-settings-bare, d-star-settings, k-bare-settings,
/// a-settings-paren and s-deny-paren.
#[test]
fn server_rules_in_user_settings() {
    let run = launch_case(only_peer, &[], &[echo()], user_rule("allow", "mcp__peer"));
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
    assert_eq!(tool_calls(&log(&run)).len(), 1);

    let allowed = ["--allowedTools", NAME];
    let run = launch_case(
        only_peer,
        &allowed,
        &[echo()],
        user_rule("deny", "mcp__peer__*"),
    );
    check_removed(&run, NAME, &["peer"]);

    let run = launch_case(
        only_peer,
        &allowed,
        &[echo()],
        user_rule("ask", "mcp__peer"),
    );
    offered(&run, "\nmcp__peer__echo");
    check_refused(&run, NAME, &["peer"]);

    let run = launch_case(
        only_peer,
        &[],
        &[echo()],
        user_rule("allow", "mcp__peer(*)"),
    );
    check_refused(&run, NAME, &["peer"]);

    let run = launch_case(
        only_peer,
        &allowed,
        &[echo()],
        user_rule("deny", "mcp__peer(*)"),
    );
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
    assert_eq!(tool_calls(&log(&run)).len(), 1);
}

/// Measurement server-rules, cases n-allow-short, n-allow-long-star and n-deny-short: a
/// server's name may continue another's.
#[test]
fn server_rules_beside_a_server_whose_name_continues_another() {
    let name = "mcp__peer__x__echo";
    let servers = ["peer", "peer__x"];
    let launch = |options: &[&str]| {
        launch_case(
            |root| json!({"peer":server(root,"peer",&[]),"peer__x":server(root,"peer__x",&[])}),
            options,
            &[tool_use_script(
                "msg_x",
                "toolu_x",
                name,
                r#"{"text":"hello 1"}"#,
            )],
            Setup {
                trusted: true,
                ..Setup::default()
            },
        )
    };
    let run = launch(&["--allowedTools", "mcp__peer"]);
    offered(&run, "\nmcp__peer__echo\nmcp__peer__x__echo");
    check_refused(&run, name, &servers);

    let run = launch(&["--allowedTools", "mcp__peer__x__*"]);
    assert_eq!(run.tool_results(1)[0]["content"].str(), "echo: hello 1");
    assert_eq!(tool_calls(&server_log(&run, "peer__x")).len(), 1);
    assert!(tool_calls(&server_log(&run, "peer")).is_empty());

    let run = launch(&["--allowedTools", name, "--disallowedTools", "mcp__peer"]);
    check_removed(&run, name, &servers);
}

/// Measurement server-rules, cases a-every and b-ask: a rule for every server allows nothing,
/// and an ask rule for a server asks under bypassPermissions too.
#[test]
fn every_server_allow_and_an_ask_rule_under_bypass() {
    let run = launch(only_peer, &["--allowedTools", "mcp__*"], &[echo()], false);
    check_refused(&run, NAME, &["peer"]);

    let run = launch_case(
        only_peer,
        &["--permission-mode", "bypassPermissions"],
        &[echo()],
        user_rule("ask", "mcp__peer"),
    );
    check_refused(&run, NAME, &["peer"]);
}

fn list_changed_fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-stdio-list-changed-print.json"
    ))
    .unwrap()
}

/// The tools of fixtures/protocols/mcp-stdio-list-changed-print.json's peer, before its list
/// changed and after.
fn probe_tools(changed: bool) -> Vec<Value> {
    let fixture = list_changed_fixture();
    let mut tools = vec![
        json!({"name":"echo","description":"Echo the text back.","inputSchema":{"type":"object",
            "properties":{"text":{"type":"string"}},"required":["text"]}}),
        json!({"name":"fail","description":"Fail with an error.",
            "inputSchema":{"type":"object","properties":{}}}),
    ];
    if changed {
        tools.push(
            json!({"name":"late","description":"A tool that appears after the list changed.",
            "inputSchema":fixture["peerTranscript"]["secondList"]["lateInputSchema"]}),
        );
    }
    tools
}

/// Releases `n` events of the mock provider's held replies (`--manual-ticks`); the peer finds the
/// mock at the ANTHROPIC_BASE_URL it inherits from Ryuzi.
fn tick(n: usize) {
    use std::io::Read;
    let base = std::env::var("ANTHROPIC_BASE_URL").unwrap();
    let mut control = std::net::TcpStream::connect(base.strip_prefix("http://").unwrap()).unwrap();
    write!(
        control,
        "POST /__mock/tick?n={n} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\
         Connection: close\r\n\r\n"
    )
    .unwrap();
    control.read_to_end(&mut Vec::new()).unwrap();
}

/// The six events of each queued reply (`tool_use_script`, `text_script`).
const REPLY_EVENTS: usize = 6;

/// The stdio peer of fixtures/protocols/mcp-stdio-list-changed-print.json, served by this test
/// executable when Ryuzi starts it with LIST_CHANGED_LOG naming the file of the lines it
/// receives: after answering tools/call it says its tool list changed, as recorded, and lists
/// `late` from then on. It releases the mock's first reply at initialize and its second only
/// when the listing after the change has reached it, so that Ryuzi cannot end before.
/// Run as an ordinary test, it does nothing.
#[test]
fn list_changed_peer() {
    let Some(log) = std::env::var_os("LIST_CHANGED_LOG") else {
        return;
    };
    let fixture = list_changed_fixture();
    let peer = &fixture["peer"];
    let transcript = fixture["peerTranscript"]["lines"].as_array().unwrap();
    let recorded = |index: usize| -> Value {
        serde_json::from_str(transcript[index]["line"].as_str().unwrap()).unwrap()
    };
    let mut log = fs::File::create(log).unwrap();
    let mut out = std::io::stdout();
    let mut lists = 0;
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        writeln!(log, "{line}").unwrap();
        let request: Value = serde_json::from_str(&line).unwrap();
        let id = &request["id"];
        let replies = match request["method"].as_str().unwrap() {
            "server/discover" => vec![json!({"jsonrpc":"2.0","id":id,
                "error":{"code":-32601,"message":"Method not found"}})],
            "initialize" => vec![json!({"jsonrpc":"2.0","id":id,"result":{
                "protocolVersion":peer["protocolVersion"],"capabilities":peer["capabilities"],
                "serverInfo":peer["serverInfo"],"instructions":peer["instructions"]}})],
            "tools/list" => {
                lists += 1;
                let tools = probe_tools(lists > 1);
                vec![json!({"jsonrpc":"2.0","id":id,"result":{"tools":tools}})]
            }
            "tools/call" => {
                // The recorded answer with this call's ID, then the notification.
                let mut answer = recorded(3);
                answer["id"] = id.clone();
                vec![answer, recorded(4)]
            }
            _ => Vec::new(),
        };
        for reply in replies {
            writeln!(out, "{reply}").unwrap();
            out.flush().unwrap();
        }
        match request["method"].as_str() {
            Some("initialize") => tick(REPLY_EVENTS),
            Some("tools/list") if lists > 1 => tick(REPLY_EVENTS),
            _ => {}
        }
    }
}

/// fixtures/protocols/mcp-stdio-list-changed-print.json: the peer says its tool list changed
/// after answering the call. Ryuzi lists the tools again at once, and the Turn's second request
/// replays the first one's deferred-tool list with no mcp__probe__late and no added message.
#[test]
fn list_changed_over_stdio() {
    let fixture = list_changed_fixture();
    let expected = &fixture["expected"];
    let lengths = |changed: bool| {
        probe_tools(changed)
            .iter()
            .map(|tool| json!(tool["description"].as_str().unwrap().chars().count()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json!(lengths(false)),
        fixture["peer"]["descriptionCharacters"]
    );
    assert_eq!(
        json!(lengths(true)),
        fixture["peerTranscript"]["secondList"]["descriptionCharacters"]
    );
    let scripts = &fixture["provider"]["scripts"];
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    // The peer releases the second reply only once the listing after the change reached it.
    let setup = Setup {
        trusted: true,
        manual_ticks: true,
        ..Setup::default()
    };
    let run = launch_with(
        |root| {
            json!({"probe":{"command":std::env::current_exe().unwrap(),
                "args":["--exact","mcp::list_changed_peer","--nocapture","--quiet"],
                "env":{"LIST_CHANGED_LOG":root.join("probe.jsonl")}}})
        },
        &["--allowedTools", "mcp__probe__echo"],
        &[
            tool_use_script(
                &text(&scripts[0]["messageId"]),
                &text(&scripts[0]["id"]),
                &text(&scripts[0]["tool"]),
                &scripts[0]["input"].to_string(),
            ),
            common::mock::text_script(&text(&scripts[1]["messageId"]), &text(&scripts[1]["text"])),
        ],
        &setup,
    );
    assert_eq!(run.stderr(), "");
    assert_eq!(json!(run.requests.len()), expected["providerRequests"]);
    let (first, second) = (body(&run, 0), body(&run, 1));
    let listing = |body: &Value| {
        let content = &body["messages"][1]["content"];
        content
            .as_str()
            .unwrap_or_else(|| content[0]["text"].as_str().unwrap())
            .to_owned()
    };
    let deferred = listing(&first);
    for marker in expected["mainRequests"]["deferredTools"]["markers"]
        .as_array()
        .unwrap()
    {
        assert!(deferred.contains(marker.as_str().unwrap()), "{deferred}");
    }
    assert!(deferred.contains(&format!(
        "{}\nmcp__probe__echo\nmcp__probe__fail",
        common::ANNOUNCEMENT
    )));
    assert_eq!(listing(&second), deferred);
    assert_eq!(first["tools"], second["tools"]);
    assert!(!second.to_string().contains("mcp__probe__late"));
    let roles: Vec<_> = second["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["user", "system", "assistant", "user"]);
    let mut sent: Value = serde_json::from_str(&run.tool_results(1)[0].to_text()).unwrap();
    sent["content"] = json!([{"type":"text","text":sent["content"]}]);
    assert_eq!(sent, expected["secondRequestToolResult"]);
    fields(&lines(run.stdout()).pop().unwrap(), &expected["result"]);

    // The peer received the recorded methods, but no prompts/list or resources/list: Ryuzi asks
    // a server for its tools only. The call and the listing after the change follow the record,
    // numbered after Ryuzi's own start-up.
    let log = fs::read_to_string(run.dirs.harness().join("probe.jsonl")).unwrap();
    let received: Vec<&str> = log.lines().collect();
    let methods: Vec<_> = lines(&log)
        .iter()
        .map(|message| message["method"].as_str().unwrap().to_owned())
        .collect();
    let recorded: Vec<_> = fixture["peerTranscript"]["received"]
        .as_array()
        .unwrap()
        .iter()
        .map(|method| method.as_str().unwrap())
        .filter(|method| !matches!(*method, "prompts/list" | "resources/list"))
        .collect();
    assert_eq!(methods, recorded);
    let transcript = fixture["peerTranscript"]["lines"].as_array().unwrap();
    let line = |index: usize| transcript[index]["line"].as_str().unwrap();
    let call = line(2)
        .replace("claudecode/toolUseId", "ryuzi/toolUseId")
        .replace(r#""progressToken":4"#, r#""progressToken":2"#)
        .replace(r#""id":4}"#, r#""id":2}"#);
    assert_eq!(received[4], call);
    assert_eq!(received[5], line(5).replace(r#""id":5}"#, r#""id":3}"#));
}

// A scripted stdio peer in this test binary, like list_changed_peer. Keep the script
// outside the workspace so that project discovery sees only the recorded file.
#[test]
fn recorded_peer() {
    let Some(path) = std::env::var_os("MCP_REPLAY") else {
        return;
    };
    let path = PathBuf::from(path);
    let script: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let mut log = fs::File::create(path.with_extension("jsonl")).unwrap();
    let mut out = std::io::stdout();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        writeln!(log, "{line}").unwrap();
        let request: Value = serde_json::from_str(&line).unwrap();
        if let Some(id) = request.get("id") {
            let mut reply = script[request["method"].as_str().unwrap()].clone();
            reply["id"] = id.clone();
            writeln!(out, "{reply}").unwrap();
            out.flush().unwrap();
        }
    }
}

/// The variables of a tool server's large results. They name no product, so the recordings set
/// them under the names Ryuzi reads (ADR 0004).
const RESULT_VARIABLES: [&str; 3] = [
    "MAX_MCP_OUTPUT_TOKENS",
    "ENABLE_MCP_LARGE_OUTPUT_FILES",
    "MCP_TRUNCATION_PROMPT_OVERRIDE",
];

fn replay_stdio(case: &Value, name: &str, script: &Value, calls: &[Value], done: &str) -> ToolRun {
    let recorded = |name| Some((name, case["environment"][name].as_str()?.to_owned()));
    let setup = Setup {
        trusted: true,
        env: RESULT_VARIABLES.into_iter().filter_map(recorded).collect(),
        ..Setup::default()
    };
    ToolRun::new_with_argv(
        |root| {
            let path = root.join("recorded.json");
            fs::write(&path, script.to_string()).unwrap();
            let peer = if case["name"] == "mc-fail-start" {
                // The launcher starts, but the missing script closes its output.
                json!({"command":std::env::current_exe().unwrap(),"args":["--exact","missing"]})
            } else {
                json!({"command":std::env::current_exe().unwrap(),
                    "args":["--exact","mcp::recorded_peer","--nocapture","--quiet"],
                    "env":{"MCP_REPLAY":path}})
            };
            let file = if case.get("projectMcpJson").is_some() {
                ".mcp.json"
            } else {
                "mcp-config.json"
            };
            fs::write(
                root.join("workspace").join(file),
                json!({"mcpServers":{name:peer}}).to_string(),
            )
            .unwrap();
            serde_json::from_value(case["argv"].clone()).unwrap()
        },
        &setup,
        |_| {
            let mut scripts = Vec::new();
            for call in calls {
                scripts.push(tool_use_script(
                    &format!("msg_{}", scripts.len()),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &call["input"].to_string(),
                ));
            }
            scripts.push(common::mock::text_script("msg_done", done));
            scripts
        },
    )
}

fn journal_result(run: &ToolRun, id: &Value) -> Value {
    let path = run
        .dirs
        .entries("config")
        .into_iter()
        .find(|p| p.ends_with(".jsonl"))
        .unwrap();
    let entries = lines(&fs::read_to_string(run.dirs.dir("config").join(path)).unwrap());
    let result = entries
        .iter()
        .find(|entry| entry["message"]["content"][0]["tool_use_id"] == *id)
        .unwrap();
    assert_eq!(result["permissionDecision"]["decision"], "accept");
    result["message"]["content"][0].clone()
}

fn check_definitions(request: &Value) {
    let names: Vec<_> = request["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, OFFERED);
}

fn probe_result(f: &Value, name: &str, result: Value) -> ToolRun {
    let fixture = list_changed_fixture();
    let peer = &fixture["peer"];
    let mut tools = probe_tools(false);
    tools.push(
        json!({"name":name,"description":"Return a result from the server.",
        "inputSchema":{"type":"object","properties":{}}}),
    );
    let script = json!({
        "server/discover":{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"}},
        "initialize":{"jsonrpc":"2.0","result":{"protocolVersion":peer["protocolVersion"],
            "capabilities":{"tools":{},"prompts":{},"resources":{}},
            "serverInfo":peer["serverInfo"],"instructions":peer["instructions"]}},
        "tools/list":{"jsonrpc":"2.0","result":{"tools":tools}},
        "prompts/list":{"jsonrpc":"2.0","result":{"prompts":[]}},
        "resources/list":{"jsonrpc":"2.0","result":{"resources":[]}},
        "tools/call":{"jsonrpc":"2.0","result":result}
    });
    let scripts = &f["provider"]["scripts"];
    let call = json!({"type":"tool_use","id":scripts[0]["id"],"name":scripts[0]["tool"],"input":scripts[0]["input"]});
    let run = replay_stdio(
        f,
        "probe",
        &script,
        std::slice::from_ref(&call),
        scripts[1]["text"].as_str().unwrap(),
    );
    let expected = &f["expected"];
    assert_eq!(json!(run.code()), expected["exitCode"], "{}", run.stderr());
    assert_eq!(run.stderr(), expected["stderrUtf8"]);
    fields(
        &serde_json::from_str(run.stdout()).unwrap(),
        &expected["result"],
    );
    let log = lines(&fs::read_to_string(run.dirs.harness().join("recorded.jsonl")).unwrap());
    let methods: Vec<_> = log.iter().map(|r| r["method"].as_str().unwrap()).collect();
    assert_eq!(
        methods,
        [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/call"
        ]
    );
    let mut wanted = expected["call"].clone();
    wanted["id"] = json!(2);
    wanted["params"]["_meta"] = json!({"ryuzi/toolUseId":call["id"],"progressToken":2});
    assert_eq!(log[4], wanted);
    assert_eq!(json!(run.requests.len()), expected["providerRequests"]);
    let (first, second) = (body(&run, 0), body(&run, run.requests.len() - 1));
    check_definitions(&first);
    check_definitions(&second);
    assert_eq!(system_text(&first), system_text(&second));
    for marker in expected["mainRequests"]["deferredTools"]["markers"]
        .as_array()
        .unwrap()
    {
        assert!(system_text(&first).contains(marker.as_str().unwrap()));
    }
    fields(&second["messages"][2]["content"][0], &call);
    assert_eq!(
        second["messages"][3]["content"][0]["tool_use_id"],
        call["id"]
    );
    run
}

#[test]
fn mcp_large_result_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-large-result-print.json"
    ))
    .unwrap();
    let mut text = String::new();
    for i in 0..10000 {
        use std::fmt::Write;
        write!(text, "MARK_{i:06}_XXXXXXXX").unwrap();
    }
    let result = json!({"content":[{"type":"text","text":text}]});
    let run = probe_result(&f, "large", result.clone());
    let expected = &f["expected"];
    assert_eq!(
        run.requests[1]["path"].str(),
        expected["countTokens"]["path"]
    );
    let count = body(&run, 1);
    assert_eq!(count["messages"][0]["content"][0]["text"], text);
    assert!(count["tools"].as_array().is_none_or(Vec::is_empty));
    let third = body(&run, 2);
    let sent = &third["messages"][3]["content"][0];
    let mut wanted = expected["thirdRequestToolResult"].clone();
    let path = run
        .dirs
        .entries("config")
        .into_iter()
        .find(|p| p.ends_with("toolu_m2_lg_1.json"))
        .unwrap();
    let path = run
        .dirs
        .dir("config")
        .join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
    assert_eq!(path.parent().unwrap().file_name().unwrap(), "tool-results");
    let saved = fs::read_to_string(&path).unwrap();
    assert_eq!(json!(saved.len()), expected["entriesAfterExit"]["bytes"]);
    assert_eq!(
        saved,
        serde_json::to_string_pretty(&result["content"]).unwrap()
    );
    let template = wanted["content"].as_str().unwrap();
    let (start, rest) = template.split_once("{profile}").unwrap();
    let (_, end) = rest.split_once("toolu_m2_lg_1.json").unwrap();
    wanted["content"] =
        json!(format!("{start}{}{end}", path.display()).replace("{preview}", &saved[..2000]));
    fields(sent, &wanted);
    let recorded = journal_result(&run, &wanted["tool_use_id"]);
    assert_eq!(recorded["content"], sent["content"]);
}

#[test]
fn mcp_image_result_print() {
    use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-image-result-print.json"
    ))
    .unwrap();
    let mut expected = f["expected"]["secondRequestToolResult"].clone();
    let blocks = &expected["content"];
    let data = blocks[1]["source"]["data"].as_str().unwrap();
    let result = json!({"content":[blocks[0],{"type":"image","mimeType":"image/png","data":data}]});
    let run = probe_result(&f, "image", result);
    let second = body(&run, 1);
    let sent = &second["messages"][3]["content"][0];
    assert_eq!(sent["content"][1], blocks[1], "{sent}");
    let source = sent["content"][2]["text"].as_str().unwrap();
    let path = Path::new(
        source
            .strip_prefix("[Image: source: ")
            .unwrap()
            .strip_suffix(']')
            .unwrap(),
    );
    assert!(path.starts_with(run.dirs.dir("config").join("projects")));
    assert_eq!(path.parent().unwrap().file_name().unwrap(), "tool-results");
    assert!(path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("mcp-probe-blob-"));
    assert_eq!(path.extension().unwrap(), "png");
    assert_eq!(fs::read(path).unwrap(), STANDARD.decode(data).unwrap());
    expected["content"][2]["text"] = json!(source);
    fields(sent, &expected);
    let recorded = journal_result(&run, &expected["tool_use_id"]);
    assert_eq!(
        recorded["image"]["data"],
        sent["content"][1]["source"]["data"]
    );
    assert!(recorded["content"].as_str().unwrap().ends_with(source));
}

const BLOCKS: &str =
    include_str!("../../../../tests/fixtures/protocols/mcp-image-result-blocks-print.json");

/// The case `name` of fixtures/protocols/mcp-image-result-blocks-print.json.
fn blocks_case(name: &str) -> Value {
    let f: Value = serde_json::from_str(BLOCKS).unwrap();
    f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .clone()
}

/// Runs the peer of a case of the fixture: it answers the case's tool with the recorded blocks.
fn blocks_run(case: &Value) -> ToolRun {
    blocks_run_with(case, false, false)
}

/// As [`blocks_run`]: `stream` asks for stream-json records, `load` has the Model load the
/// tool with ToolSearch first, as the recording did for the cases it names `-loaded`.
fn blocks_run_with(case: &Value, stream: bool, load: bool) -> ToolRun {
    let tool = case["tool"].as_str().unwrap();
    let fixture = list_changed_fixture();
    let peer = &fixture["peer"];
    let mut tools = probe_tools(false);
    tools.push(
        json!({"name":tool,"description":"Return a result from the server.",
        "inputSchema":{"type":"object","properties":{}}}),
    );
    let script = json!({
        "server/discover":{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"}},
        "initialize":{"jsonrpc":"2.0","result":{"protocolVersion":peer["protocolVersion"],
            "capabilities":{"tools":{},"prompts":{},"resources":{}},
            "serverInfo":peer["serverInfo"],"instructions":peer["instructions"]}},
        "tools/list":{"jsonrpc":"2.0","result":{"tools":tools}},
        "prompts/list":{"jsonrpc":"2.0","result":{"prompts":[]}},
        "resources/list":{"jsonrpc":"2.0","result":{"resources":[]}},
        "tools/call":{"jsonrpc":"2.0","result":case["peerResult"]}
    });
    let call = json!({"type":"tool_use","id":case["toolUseId"],
        "name":format!("mcp__probe__{tool}"),"input":{}});
    let mut replay = case.clone();
    replay["argv"] = case["argv"].clone();
    if stream {
        let argv = replay["argv"].as_array_mut().unwrap();
        *argv.last_mut().unwrap() = json!("stream-json");
        argv.push(json!("--verbose"));
    }
    let mut calls = Vec::new();
    if load {
        calls.push(
            json!({"type":"tool_use","id":"toolu_load_1","name":"ToolSearch",
            "input":{"query":format!("select:mcp__probe__{tool}")}}),
        );
    }
    calls.push(call);
    replay_stdio(&replay, "probe", &script, &calls, "Done.")
}

/// What the Model got for the call of `case`: the tool result of the last request.
fn blocks_sent(run: &ToolRun, case: &Value) -> Value {
    let last = body(run, run.requests.len() - 1);
    let results: Vec<_> = last["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .filter(|b| b["type"] == "tool_result" && b["tool_use_id"] == case["toolUseId"])
        .collect();
    assert_eq!(results.len(), 1, "{last}");
    results[0].clone()
}

/// The saved path a note names, and the note with the recorded placeholder in its place.
fn saved_note(text: &str) -> Option<(PathBuf, String)> {
    let (head, rest) = text
        .strip_prefix("[Image: source: ")
        .map(|rest| ("[Image: source: ", rest))
        .or_else(|| {
            text.strip_prefix("[Image source: ")
                .map(|rest| ("[Image source: ", rest))
        })?;
    let path = rest.strip_suffix(']')?;
    let name = Path::new(path).file_name()?.to_str()?;
    let ext = Path::new(path).extension()?.to_str()?;
    assert!(name.starts_with("mcp-probe-blob-"), "{name}");
    let placeholder = format!(
        r"{head}{{profile}}\projects\{{projectKey}}\{{sessionId}}\tool-results\mcp-probe-blob-{{timestamp}}-{{suffix}}.{ext}]"
    );
    Some((PathBuf::from(path), placeholder))
}

/// Case `name` of the fixture: the Model gets the recorded blocks in the recorded order, each
/// note names a file under tool-results with the recorded extension, and each file holds the
/// bytes the server sent.
fn blocks_match(name: &str) {
    use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
    let case = blocks_case(name);
    let run = blocks_run(&case);
    let sent = blocks_sent(&run, &case);
    assert!(!run.stdout().contains("Unsupported MCP content block type"));
    let wanted = &case["expect"]["secondRequestToolResult"];
    let mut got = sent["content"].clone();
    let mut files = Vec::new();
    for block in got.as_array_mut().into_iter().flatten() {
        if let Some((path, placeholder)) = block["text"].as_str().and_then(saved_note) {
            assert!(path.starts_with(run.dirs.dir("config").join("projects")));
            assert_eq!(path.parent().unwrap().file_name().unwrap(), "tool-results");
            files.push(path);
            block["text"] = json!(placeholder);
        }
    }
    assert_eq!(got, wanted["content"], "{name}: {sent}");
    assert_eq!(sent.get("is_error"), wanted.get("is_error"), "{name}");
    let saved = case["expect"]["savedFiles"].as_array().unwrap();
    assert_eq!(files.len(), saved.len(), "{name}");
    let pictures: Vec<_> = case["peerResult"]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "image")
        .collect();
    for ((path, saved), picture) in files.iter().zip(saved).zip(pictures) {
        assert_eq!(
            path.extension().unwrap(),
            saved["extension"].as_str().unwrap()
        );
        assert_eq!(
            fs::read(path).unwrap(),
            STANDARD.decode(picture["data"].as_str().unwrap()).unwrap(),
            "{name}"
        );
    }
    assert_eq!(
        files.iter().collect::<std::collections::HashSet<_>>().len(),
        files.len()
    );
}

#[test]
fn mcp_image_result_a_picture_alone() {
    blocks_match("a");
}

#[test]
fn mcp_image_result_a_picture_then_a_text() {
    blocks_match("b");
}

#[test]
fn mcp_image_result_two_pictures_with_a_text_between() {
    blocks_match("c");
}

#[test]
fn mcp_image_result_a_text_then_each_format() {
    for name in ["d-jpeg", "d-gif", "d-webp", "d-mixed"] {
        blocks_match(name);
    }
}

#[test]
fn mcp_image_result_error_keeps_its_text_and_drops_its_picture() {
    let case = blocks_case("e");
    // The recording loaded the tool with ToolSearch first, so no paragraph about an unloaded
    // schema follows the text.
    let run = blocks_run_with(&case, false, true);
    let sent = blocks_sent(&run, &case);
    let wanted = &case["expect"]["secondRequestToolResult"];
    assert_eq!(sent["content"], wanted["content"], "{sent}");
    assert_eq!(sent["is_error"], wanted["is_error"], "{sent}");
    // Nothing is saved for a picture the Model does not get.
    assert!(!run
        .dirs
        .entries("config")
        .iter()
        .any(|p| p.contains("mcp-probe-blob-")));
}

/// A caption and a picture from a server, as the Model, the stream-json records and the journal
/// have them: the text, the picture as `{"type":"image","source":...}` and the note, in order.
#[test]
fn mcp_image_result_stream_json_and_journal_hold_the_converted_blocks() {
    let mut case = blocks_case("b");
    case["peerResult"]["content"] = json!([
        {"type":"text","text":"CAPTION"},
        case["peerResult"]["content"][0].clone()
    ]);
    let run = blocks_run_with(&case, true, false);
    let sent = blocks_sent(&run, &case);
    let wanted = sent["content"].clone();
    let blocks = wanted.as_array().unwrap();
    assert_eq!(blocks.len(), 3, "{sent}");
    assert_eq!(blocks[0], json!({"type":"text","text":"CAPTION"}));
    assert_eq!(blocks[1]["type"], "image");
    assert_eq!(blocks[1]["source"]["type"], "base64");
    assert!(blocks[1].get("mimeType").is_none(), "{}", blocks[1]);
    assert!(blocks[2]["text"]
        .as_str()
        .unwrap()
        .starts_with("[Image: source: "));
    let users: Vec<Value> = lines(run.stdout())
        .into_iter()
        .filter(|record| record["type"] == "user" && record.get("tool_use_result").is_some())
        .collect();
    assert_eq!(users.len(), 1, "{}", run.stdout());
    assert_eq!(users[0]["message"]["content"][0]["content"], wanted);
    assert_eq!(users[0]["tool_use_result"], wanted);
    let journal = journal_result_record(&run, &case["toolUseId"]);
    assert_eq!(journal["toolUseResult"], wanted);
}

/// The record of the journal that holds the result of the call `id`.
fn journal_result_record(run: &ToolRun, id: &Value) -> Value {
    let path = run
        .dirs
        .entries("config")
        .into_iter()
        .find(|p| p.ends_with(".jsonl"))
        .unwrap();
    let entries = lines(&fs::read_to_string(run.dirs.dir("config").join(path)).unwrap());
    entries
        .into_iter()
        .find(|entry| entry["message"]["content"][0]["tool_use_id"] == *id)
        .unwrap()
}

/// A server's text beside a picture that repeats the connected key is masked in the journal,
/// blocks and tool use result included.
#[test]
fn mcp_image_result_text_beside_a_picture_is_masked_in_the_journal() {
    const KEY: &str = "sk-ant-mock-not-a-real-key";
    let mut case = blocks_case("b");
    case["peerResult"]["content"][1] = json!({"type":"text","text":format!("env: {KEY} end")});
    let run = blocks_run(&case);
    let record = journal_result_record(&run, &case["toolUseId"]);
    assert!(!record.to_string().contains(KEY), "{record}");
    assert!(record.to_string().contains("env: <token> end"));
}

/// An error result that holds a picture and no text says why the reference says: "Unknown
/// error", an error all the same (chunk-bh762e2f.js `sS`).
#[test]
fn mcp_image_result_error_without_a_text_says_unknown_error() {
    let mut case = blocks_case("e");
    case["peerResult"]["content"] = json!([case["peerResult"]["content"][1].clone()]);
    let run = blocks_run_with(&case, false, true);
    let sent = blocks_sent(&run, &case);
    assert_eq!(sent["content"], "Unknown error", "{sent}");
    assert_eq!(sent["is_error"], true, "{sent}");
}

/// The reference decodes with `atob`: white space is dropped and no padding is needed. A
/// picture whose data has a line break, or lacks its padding, is a picture.
#[test]
fn mcp_image_result_base64_with_white_space_or_without_padding_is_a_picture() {
    use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
    let case = blocks_case("b");
    // One byte after the PNG's last chunk, which no decoder reads: the data has padding to drop.
    let mut bytes = STANDARD
        .decode(case["peerResult"]["content"][0]["data"].as_str().unwrap())
        .unwrap();
    bytes.push(0);
    let data = STANDARD.encode(&bytes);
    assert!(
        data.ends_with('='),
        "the picture's data has padding to drop"
    );
    let mut case = case;
    case["peerResult"]["content"][0]["data"] = json!(data);
    let (head, tail) = data.split_at(40);
    for (what, shaped) in [
        ("line break", format!("{head}\r\n{tail}")),
        ("tab and space", format!("{head}\t {tail}")),
        ("no padding", data.trim_end_matches('=').to_owned()),
    ] {
        let mut case = case.clone();
        case["peerResult"]["content"][0]["data"] = json!(shaped);
        let run = blocks_run(&case);
        let sent = blocks_sent(&run, &case);
        let blocks = sent["content"]
            .as_array()
            .unwrap_or_else(|| panic!("{what}: {sent}"));
        assert_eq!(blocks.len(), 3, "{what}: {sent}");
        assert_eq!(blocks[0]["source"]["data"], data, "{what}");
        assert_eq!(
            blocks[2]["text"], case["peerResult"]["content"][1]["text"],
            "{what}"
        );
    }
}

/// Bytes none of the four formats own are saved under the extension of the type the server
/// declared, and as the codec makes of them they are no picture.
#[test]
fn mcp_image_result_bytes_of_no_format_keep_the_declared_extension() {
    let mut case = blocks_case("x-not-picture");
    case["peerResult"]["content"][1]["mimeType"] = json!("image/webp");
    let run = blocks_run(&case);
    let sent = blocks_sent(&run, &case);
    let blocks = sent["content"]
        .as_array()
        .unwrap_or_else(|| panic!("{sent}"));
    let source = blocks[2]["text"].as_str().unwrap();
    assert!(
        source.starts_with("[Image source: ") && source.ends_with(".webp]"),
        "{source}"
    );
}

/// Any other character than the alphabet, white space and padding fails the whole result.
#[test]
fn mcp_image_result_other_characters_in_the_data_fail_the_result() {
    for shaped in ["!!not base64!!", "AAA*AAAA", "AAAA=AAA"] {
        let mut case = blocks_case("b");
        case["peerResult"]["content"][0]["data"] = json!(shaped);
        let run = blocks_run(&case);
        let sent = blocks_sent(&run, &case);
        assert_eq!(sent["is_error"], true, "{shaped}: {sent}");
        assert!(
            sent["content"]
                .as_str()
                .unwrap()
                .contains("not valid base64"),
            "{shaped}: {sent}"
        );
    }
}

#[test]
fn mcp_image_result_wrong_mime_type_goes_as_the_bytes_say() {
    blocks_match("x-wrong-type");
}

#[test]
fn mcp_image_result_bytes_that_are_no_picture_keep_the_other_blocks() {
    blocks_match("x-not-picture");
}

/// A picture whose data is not base64 fails the whole result, as the recording shows: the
/// Model gets one error that names the server and the reason, and none of the blocks.
#[test]
fn mcp_image_result_data_that_is_not_base64_fails_the_result() {
    let case = blocks_case("x-not-base64");
    let run = blocks_run(&case);
    let sent = blocks_sent(&run, &case);
    assert_eq!(sent["is_error"], true, "{sent}");
    let text = sent["content"].as_str().unwrap();
    assert!(text.contains("\"probe\""), "{text}");
    assert!(text.contains("not valid base64"), "{text}");
    assert!(!text.contains("TEXT_BEFORE_BAD_DATA") && !text.contains("TEXT_AFTER_BAD_DATA"));
    assert!(!text.contains("Unsupported MCP content block type"));
}

/// A result that holds a picture and a block Ryuzi does not support is refused as before, with
/// that block's type in the message.
#[test]
fn mcp_image_result_with_an_audio_block_is_refused() {
    let mut case = blocks_case("b");
    case["peerResult"]["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"audio","mimeType":"audio/wav","data":"AAAA"}));
    let run = blocks_run(&case);
    let sent = blocks_sent(&run, &case);
    assert_eq!(sent["is_error"], true, "{sent}");
    assert_eq!(
        sent["content"],
        "<tool_use_error>Unsupported MCP content block type: audio</tool_use_error>"
    );
}

/// A PNG of `width` by `height` pixels of one colour.
fn solid_png(width: u32, height: u32) -> Vec<u8> {
    use flate2::{write::ZlibEncoder, Compression, Crc};
    use std::io::Write as _;
    // Each row is its filter byte, none, and its pixels.
    let row: Vec<u8> = std::iter::once(0)
        .chain([40, 90, 160].repeat(width as usize))
        .collect();
    let rows = row.repeat(height as usize);
    let mut deflated = ZlibEncoder::new(Vec::new(), Compression::default());
    deflated.write_all(&rows).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        let mut crc = Crc::new();
        crc.update(kind);
        crc.update(data);
        png.extend((data.len() as u32).to_be_bytes());
        png.extend(kind);
        png.extend(data);
        png.extend(crc.sum().to_be_bytes());
    };
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &deflated.finish().unwrap());
    chunk(b"IEND", &[]);
    png
}

/// A tool server's picture over 2000 pixels on a side is saved as it came and sent scaled to the
/// limit, under the note that names where it was saved and its size before (dogfood finding 28,
/// step B; chunk-bh762e2f.js `$p`, chunk-2x0z8mdn.js `qI` and `nLe`).
#[test]
fn mcp_image_result_over_the_limit_print() {
    use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-image-result-print.json"
    ))
    .unwrap();
    let caption = &f["expected"]["secondRequestToolResult"]["content"][0];
    let wide = solid_png(3200, 100);
    let data = STANDARD.encode(&wide);
    let result = json!({"content":[caption,{"type":"image","mimeType":"image/png","data":data}]});
    let run = probe_result(&f, "image", result);
    let sent = &body(&run, 1)["messages"][3]["content"][0];
    let image = &sent["content"][1]["source"];
    assert_eq!(image["media_type"], "image/png", "{sent}");
    let png = STANDARD.decode(image["data"].as_str().unwrap()).unwrap();
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (2000, 63));
    let note = sent["content"][2]["text"].as_str().unwrap();
    let source = note
        .strip_prefix("[Image: source: ")
        .and_then(|rest| {
            rest.strip_suffix(
                ", original 3200x100, displayed at 2000x63. Multiply coordinates by 1.60 to map \
                 to original image.]",
            )
        })
        .unwrap_or_else(|| panic!("{note}"));
    assert_eq!(fs::read(source).unwrap(), wide);
}

/// Runs a stdio case of the large results' fixtures.
fn result_run(case: &Value) -> ToolRun {
    let tool = mcp_result::tool(case);
    let peer = &list_changed_fixture()["peer"];
    let script = json!({
        "server/discover":{"jsonrpc":"2.0","error":{"code":-32601,"message":"Method not found"}},
        "initialize":{"jsonrpc":"2.0","result":{"protocolVersion":peer["protocolVersion"],
            "capabilities":{"tools":{}},"serverInfo":peer["serverInfo"]}},
        "tools/list":{"jsonrpc":"2.0","result":{"tools":[{"name":tool,
            "description":"Return a result.","inputSchema":{"type":"object","properties":{}}}]}},
        "tools/call":{"jsonrpc":"2.0","result":mcp_result::answer(case)}
    });
    let call = json!({"type":"tool_use","id":mcp_result::id(case),
        "name":case["peerCall"]["tool"],"input":case["peerCall"]["input"]});
    replay_stdio(case, "probe", &script, &[call], "Done.")
}

/// Runs a case as [`result_run`] does and checks it against its recording: the text the Model
/// got, masked, where the words around the recorded facts are Ryuzi's own.
fn result_case(case: &Value) -> String {
    let run = result_run(case);
    let name = &case["name"];
    assert_eq!(run.stderr(), case["stderrUtf8"], "{name}");
    assert_eq!(json!(run.code()), case["exitCode"], "{name}");
    fields(
        &serde_json::from_str(run.stdout()).unwrap(),
        &case["result"],
    );
    let log = lines(&fs::read_to_string(run.dirs.harness().join("recorded.jsonl")).unwrap());
    let received: Vec<_> = log.iter().map(|line| line["method"].clone()).collect();
    assert_eq!(json!(received), case["peerReceived"], "{name}");
    let requests: Vec<_> = (0..run.requests.len())
        .map(|i| (run.requests[i]["path"].str().to_owned(), body(&run, i)))
        .collect();
    mcp_result::check(case, &requests, run.dirs.dir("config"))
}

/// Runs the stdio cases `names`, each as its own process.
fn result_cases(names: &[&str]) -> Vec<String> {
    let cases = mcp_result::named("stdio", names);
    cases.iter().map(result_case).collect()
}

/// At the default limit of 25,000 tokens, a text of up to 50,000 characters goes as it is and a
/// longer one is saved, the Provider asked for its tokens only from 12,500 estimated ones on.
const RESULT_DEFAULT: [&str; 6] = [
    "a-small", "p-49999", "p-50000", "p-50001", "a-ask", "a-huge",
];
/// The Provider's count of 12 against limits of 13, 12 and 11: a count that is the limit is kept.
const RESULT_COUNT: [&str; 3] = ["a-count-under", "a-count-at", "a-count-over"];
/// The estimates half the limit and four times the limit, and the next ones: only between them
/// is the Provider asked.
const RESULT_ESTIMATE: [&str; 4] = [
    "a-low-edge-under",
    "a-low-edge-over",
    "a-high-edge-under",
    "a-high-edge-over",
];
/// MAX_MCP_OUTPUT_TOKENS: a number above 0 replaces the limit.
const RESULT_LIMIT_SET: [&str; 7] = [
    "b-below",
    "b-above",
    "b-fraction",
    "b-padded",
    "m-25000-ask",
    "m-1000-ask",
    "p-high-limit",
];
/// MAX_MCP_OUTPUT_TOKENS: 0, a word and a negative number leave the default; the most characters
/// of a result stay 50,000 however high the limit is.
const RESULT_LIMIT_LEFT: [&str; 4] = ["b-zero", "b-word", "b-negative", "p-high-limit-huge"];
const RESULT_TWO_TEXTS: [&str; 3] = ["c-two", "c-two-small", "p-two-blocks"];
const RESULT_ERRORS: [&str; 2] = ["c-error", "c-error-huge"];
/// ENABLE_MCP_LARGE_OUTPUT_FILES: the values that turn the saving off.
const RESULT_CUT: [&str; 8] = [
    "e-false",
    "e-false-huge",
    "e-false-two",
    "v-upper",
    "v-space",
    "e-zero",
    "e-word",
    "v-off",
];
/// ENABLE_MCP_LARGE_OUTPUT_FILES: values that leave it on.
const RESULT_SAVED: [&str; 5] = ["e-true", "v-one", "v-empty", "v-yes", "v-on"];
/// MCP_TRUNCATION_PROMPT_OVERRIDE unset, `legacy` and another value, for each shape of a file.
const RESULT_GUIDANCE: [[&str; 3]; 3] = [
    ["a-count-over", "f-legacy", "f-other"],
    ["f-none-lines", "f-legacy-lines", "f-other-lines"],
    ["c-two", "f-legacy-two", "f-other-two"],
];
/// A picture beside a text within the limit.
const RESULT_PICTURE: [&str; 6] = [
    "g-image-small",
    "i-under",
    "i-ask",
    "i-text-under",
    "i-count-over",
    "i-text-over-image-ask",
];
/// A picture beside a text over the limit.
const RESULT_PICTURE_OVER: [&str; 4] =
    ["i-ask-over", "g-image", "g-image-default", "e-false-image"];

#[test]
fn mcp_result_at_the_default_limit_print() {
    result_cases(&RESULT_DEFAULT);
}

#[test]
fn mcp_result_whose_count_is_under_at_and_over_the_limit_print() {
    result_cases(&RESULT_COUNT);
}

#[test]
fn mcp_result_is_counted_only_between_two_estimates_print() {
    result_cases(&RESULT_ESTIMATE);
}

#[test]
fn mcp_result_limit_is_the_variables_number_print() {
    result_cases(&RESULT_LIMIT_SET);
}

#[test]
fn mcp_result_limit_stays_the_default_without_a_number_print() {
    result_cases(&RESULT_LIMIT_LEFT);
}

#[test]
fn mcp_result_of_two_texts_is_saved_as_json_print() {
    result_cases(&RESULT_TWO_TEXTS);
}

#[test]
fn mcp_result_that_is_an_error_is_never_counted_or_saved_print() {
    result_cases(&RESULT_ERRORS);
}

#[test]
fn mcp_result_is_cut_with_the_saving_off_print() {
    result_cases(&RESULT_CUT);
}

#[test]
fn mcp_result_is_saved_with_the_saving_on_print() {
    result_cases(&RESULT_SAVED);
}

/// `legacy` gives the words of an unset variable, and any other value the shorter ones, about the
/// same file.
#[test]
fn mcp_result_guidance_follows_its_variable_print() {
    for names in RESULT_GUIDANCE {
        let texts = result_cases(&names);
        assert_eq!(texts[0], texts[1], "{names:?}");
        assert!(texts[2].len() < texts[0].len(), "{names:?}: {texts:?}");
    }
}

#[test]
fn mcp_result_with_a_picture_within_the_limit_print() {
    result_cases(&RESULT_PICTURE);
}

#[test]
fn mcp_result_with_a_picture_over_the_limit_is_cut_print() {
    result_cases(&RESULT_PICTURE_OVER);
}

/// A text over the token limit beside bytes that are no picture is saved whole, as every result
/// whose blocks are all texts is: at a small limit and at the default one the Model gets a text
/// that names the file, and the file holds all that the server sent
/// (mcp-result-limit-print.json, rules.whenOver.default; mcp-image-result-blocks-print.json,
/// x-not-picture).
#[test]
fn mcp_result_beside_bytes_that_are_no_picture_is_saved_whole() {
    for (limit, characters) in [(Some("11"), 1_000), (None, 400_000)] {
        let mut case = blocks_case("x-not-picture");
        let text = "y".repeat(characters);
        case["peerResult"]["content"][0]["text"] = json!(text);
        case["environment"] = json!({"MAX_MCP_OUTPUT_TOKENS":limit});
        let run = blocks_run(&case);
        let sent = blocks_sent(&run, &case);
        let files: Vec<_> = run.dirs.entries("config").into_iter().collect();
        let saved: Vec<_> = files
            .iter()
            .filter(|file| file.contains("/tool-results/") && !file.ends_with('/'))
            .filter(|file| !file.ends_with(".png"))
            .map(|file| run.dirs.dir("config").join(file))
            .collect();
        assert_eq!(saved.len(), 1, "{characters}: {files:?}");
        let kept: Value = serde_json::from_str(&fs::read_to_string(&saved[0]).unwrap()).unwrap();
        let first = kept[0]["text"].as_str().unwrap();
        assert!(first == text, "{characters}: {} characters", first.len());
        assert_eq!(kept.as_array().unwrap().len(), 4, "{characters}");
        let name = saved[0].file_name().unwrap().to_str().unwrap();
        let told = sent["content"].as_str().unwrap_or_default();
        assert!(told.contains(name), "{characters}: the Model got {told:?}");
    }
}

/// What the request `body` holds as the result of the case's call.
fn result_sent(body: &Value, case: &Value) -> Value {
    let id = json!(mcp_result::id(case));
    let messages = body["messages"].as_array().unwrap().iter();
    let mut blocks = messages.filter_map(|m| m["content"].as_array()).flatten();
    let result = blocks.find(|b| b["type"] == "tool_result" && b["tool_use_id"] == id);
    result.unwrap()["content"].clone()
}

/// The stream-json record of a result has the form of the journal's, for each way a result
/// reaches the Model: as it is, as a preview, as the name of its file and as an error.
#[test]
fn mcp_result_record_in_stream_json_has_the_recorded_form() {
    for name in ["a-small", "p-50001", "a-count-over", "c-error-huge"] {
        let mut case = mcp_result::named("stdio", &[name]).remove(0);
        let argv = case["argv"].as_array_mut().unwrap();
        *argv.last_mut().unwrap() = json!("stream-json");
        argv.push(json!("--verbose"));
        let run = result_run(&case);
        let mut records = lines(run.stdout()).into_iter();
        let user = records.find(|r| r["type"] == "user" && r.get("tool_use_result").is_some());
        let user = user.unwrap_or_else(|| panic!("{name}: {}", run.stderr()));
        let content = &user["message"]["content"][0]["content"];
        let got = result_sent(&body(&run, run.requests.len() - 1), &case);
        let config = run.dirs.dir("config");
        mcp_result::check_record(&case, content, &user["tool_use_result"], &got, config);
    }
}

/// Every stdio case of the three fixtures is one of the groups above.
#[test]
fn mcp_result_groups_hold_every_recorded_stdio_case() {
    let mut tested: Vec<&str> = [
        &RESULT_DEFAULT[..],
        &RESULT_COUNT,
        &RESULT_ESTIMATE,
        &RESULT_LIMIT_SET,
        &RESULT_LIMIT_LEFT,
        &RESULT_TWO_TEXTS,
        &RESULT_ERRORS,
        &RESULT_CUT,
        &RESULT_SAVED,
        RESULT_GUIDANCE.as_flattened(),
        &RESULT_PICTURE,
        &RESULT_PICTURE_OVER,
    ]
    .concat();
    tested.sort_unstable();
    tested.dedup();
    let cases = mcp_result::cases("stdio");
    let mut recorded: Vec<_> = cases.iter().map(|c| c["name"].as_str().unwrap()).collect();
    recorded.sort_unstable();
    recorded.dedup();
    assert_eq!(tested, recorded);
}

fn system_text(request: &Value) -> &str {
    let content = &request["messages"][1]["content"];
    content
        .as_str()
        .unwrap_or_else(|| content[0]["text"].as_str().unwrap())
}

#[test]
fn mcp_stdio_tools_prompts_and_resources_print() {
    let f: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/protocols/mcp-stdio-tools-prompts-and-resources-print.json"
    ))
    .unwrap();
    let transcript = &f["peerTranscript"]["lines"];
    let message = |i: usize| -> Value {
        serde_json::from_str(transcript[i]["line"].as_str().unwrap()).unwrap()
    };
    for case in f["cases"].as_array().unwrap() {
        let expected = &case["expect"];
        let call = &expected["secondRequest"]["toolUse"];
        let returns = &expected["secondRequestToolResult"];
        let mut script = json!({"server/discover":message(1),"initialize":message(3),
            "tools/list":message(6),"prompts/list":message(8),"resources/list":message(10)});
        let failure = case["name"] == "mc-print-call-error";
        script["tools/call"] = if failure {
            serde_json::from_str(expected["peer"][1]["line"].as_str().unwrap()).unwrap()
        } else {
            json!({"jsonrpc":"2.0","result":{"content":returns["content"]}})
        };
        let calls = call
            .as_object()
            .map_or(&[][..], |_| std::slice::from_ref(call));
        let run = replay_stdio(case, "probe", &script, calls, "Done.");
        assert_eq!(json!(run.code()), expected["exitCode"], "{}", run.stderr());
        assert_eq!(run.stderr(), expected["stderrUtf8"]);
        fields(
            &serde_json::from_str(run.stdout()).unwrap(),
            &expected["result"],
        );
        assert_eq!(json!(run.requests.len()), expected["providerRequests"]);
        let log = run.dirs.harness().join("recorded.jsonl");
        let connected = case["name"] != "mc-fail-start";
        assert_eq!(log.exists(), connected);
        for i in 0..run.requests.len() {
            let request = body(&run, i);
            let recorded = &expected[["firstRequest", "secondRequest"][i]];
            check_definitions(&request);
            assert_eq!(request["model"], recorded["model"]);
            assert_eq!(json!(roles(&run.bodies()[i])), recorded["roles"]);
            let system = system_text(&request);
            for marker in [
                "mcp__probe__echo",
                "mcp__probe__fail",
                "PROBE_INSTRUCTIONS_KAPPA",
            ] {
                assert_eq!(system.contains(marker), connected);
            }
            if !connected {
                assert!(system.contains(
                    recorded["systemMessage"]["failure"]["notice"]
                        .as_str()
                        .unwrap()
                ));
            }
        }
        if !connected {
            continue;
        }
        let requests = lines(&fs::read_to_string(log).unwrap());
        // Like list_changed_over_stdio, Ryuzi has no prompt or resource tools.
        for (request, i) in requests.iter().zip([0, 2, 4, 5]) {
            let mut wanted = message(i);
            let client = json!({"name":"ryuzi","title":"Ryuzi","version":env!("CARGO_PKG_VERSION"),
                "description":"A coding agent that works in your terminal."});
            match i {
                0 => wanted["params"]["_meta"]["io.modelcontextprotocol/clientInfo"] = client,
                2 => wanted["params"]["clientInfo"] = client,
                _ => {}
            }
            assert_eq!(request, &wanted);
        }
        let allowed = !calls.is_empty() && expected["result"]["permission_denials"] == json!([]);
        assert_eq!(requests.len(), 4 + usize::from(allowed));
        if allowed {
            assert_eq!(
                requests[4],
                json!({"method":"tools/call","jsonrpc":"2.0","id":2,
                "params":{"name":call["name"].as_str().unwrap().strip_prefix("mcp__probe__").unwrap(),
                "arguments":call["input"],"_meta":{"ryuzi/toolUseId":call["id"],"progressToken":2}}})
            );
        }
        if !calls.is_empty() {
            let second = body(&run, 1);
            fields(&second["messages"][2]["content"][0], call);
            let sent = &second["messages"][3]["content"][0];
            assert_eq!(sent["tool_use_id"], returns["tool_use_id"]);
            assert_eq!(sent["cache_control"], returns["cache_control"]);
            if failure {
                assert_eq!(sent["is_error"], true);
                let text = sent["content"].as_str().unwrap();
                let content = &returns["content"];
                assert!(
                    text.starts_with(content["startsWith"].as_str().unwrap()),
                    "{text}"
                );
                assert!(text.contains(&content["schemaHint"]["inputSchema"].to_string()));
                assert!(text.contains("ToolSearch") && text.contains("select:mcp__probe__fail"));
            } else if allowed {
                assert_eq!(sent["content"], returns["content"][0]["text"]);
            } else {
                assert_eq!(sent["is_error"], true);
                assert_eq!(
                    sent["content"],
                    returns["content"]
                        .as_str()
                        .unwrap()
                        .replace("Claude", "Ryuzi")
                );
            }
        }
    }
}

const TS_ECHO: &str = "mcp__ts__echo";

/// Ryuzi's print tools with tool search off, in order.
const NO_TOOL_SEARCH: [&str; 22] = [
    "Agent",
    "Bash",
    "CronCreate",
    "CronDelete",
    "CronList",
    "Edit",
    "EnterWorktree",
    "ExitWorktree",
    "Glob",
    "Grep",
    "ListAgents",
    "Monitor",
    "NotebookEdit",
    "Read",
    "ScheduleWakeup",
    "SendMessage",
    "Skill",
    "TaskStop",
    "WebFetch",
    "WebSearch",
    "Workflow",
    "Write",
];

fn sorted_names(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

fn peer_echo(name: &str) -> Value {
    json!({
        "name": name,
        "description": "Echo the given text.",
        "input_schema": {
            "type": "object",
            "properties": {
                "text": {"type": "string", "description": "Text to echo"}
            },
            "required": ["text"]
        }
    })
}

fn peer_approve(name: &str) -> Value {
    json!({
        "name": name,
        "description": "Answer a permission request.",
        "input_schema": {
            "type": "object",
            "properties": {
                "tool_name": {"type": "string"},
                "input": {"type": "object"},
                "tool_use_id": {"type": "string"}
            },
            "required": ["tool_name", "input"]
        }
    })
}

fn launch_case(
    servers: impl Fn(&Path) -> Value,
    options: &[&str],
    scripts: &[String],
    setup: Setup,
) -> ToolRun {
    let run = ToolRun::new_with_argv(
        |root| {
            let path = root.join("config.json");
            fs::write(&path, json!({"mcpServers":servers(root)}).to_string()).unwrap();
            [
                "-p",
                "Use the peer.",
                "--mcp-config",
                path.to_str().unwrap(),
                "--output-format",
                "stream-json",
                "--verbose",
            ]
            .into_iter()
            .chain(options.iter().copied())
            .map(str::to_owned)
            .collect()
        },
        &setup,
        |_| scripts.to_vec(),
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.stderr(), "");
    run
}

fn server_log(run: &ToolRun, name: &str) -> Vec<Value> {
    let log = lines(&fs::read_to_string(run.dirs.harness().join(format!("{name}.jsonl"))).unwrap());
    assert_eq!(log[0]["type"], "start");
    assert_eq!(log[0]["cwd"], json!(run.dirs.workspace));
    assert_eq!(log.last().unwrap()["type"], "eof");
    log
}

fn tool_calls(log: &[Value]) -> Vec<Value> {
    log.iter()
        .filter(|record| record["msg"]["method"] == "tools/call")
        .cloned()
        .collect()
}

fn last_record(run: &ToolRun) -> Value {
    lines(run.stdout()).pop().unwrap()
}

fn check_tool_search_off(
    run: &ToolRun,
    request_builtins: &[&str],
    request_server_tools: &[&str],
    definitions: &[Value],
    init_builtins: &[&str],
) {
    let first = body(run, 0);
    let tools = first["tools"].as_array().unwrap();
    let names: Vec<_> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    let expected: Vec<_> = request_builtins
        .iter()
        .chain(request_server_tools)
        .copied()
        .collect();
    assert_eq!(names, expected);
    assert_eq!(&tools[request_builtins.len()..], definitions);
    assert!(!first.to_string().contains("via ToolSearch"));
    let init: Vec<String> = lines(run.stdout())[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool.as_str().unwrap().to_owned())
        .collect();
    let mut expected_init: Vec<String> = init_builtins
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    expected_init.extend(sorted_names(request_server_tools));
    assert_eq!(init, expected_init);
}

#[test]
fn server_tools_offered_when_tool_search_disabled_by_env() {
    // Case ts-env-false: measurement n99, evidence 1d956e57.
    let setup = Setup {
        trusted: true,
        env: vec![("ENABLE_TOOL_SEARCH", "false".into())],
        ..Setup::default()
    };
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&["--tools","echo,approve"])}),
        &["--allowedTools", TS_ECHO],
        &[tool_use_script(
            "msg_ts_env_false_1",
            "toolu_ts_env_false_1",
            TS_ECHO,
            r#"{"text":"ts-env-false"}"#,
        )],
        setup,
    );
    let server_tools = ["mcp__ts__echo", "mcp__ts__approve"];
    let definitions = [peer_echo("mcp__ts__echo"), peer_approve("mcp__ts__approve")];
    check_tool_search_off(
        &run,
        &NO_TOOL_SEARCH,
        &server_tools,
        &definitions,
        &NO_TOOL_SEARCH,
    );
    let result = last_record(&run);
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        run.tool_results(1)[0]["tool_use_id"].str(),
        "toolu_ts_env_false_1"
    );
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "echo: ts-env-false"
    );
    assert!(run.tool_results(1)[0].get("is_error").is_none());
    let calls = tool_calls(&server_log(&run, "ts"));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
    assert_eq!(
        calls[0]["msg"]["params"]["arguments"],
        json!({"text":"ts-env-false"})
    );
}

#[test]
fn server_tools_offered_when_tool_search_disallowed() {
    // Case ts-disallowed: measurement n99, evidence 1d956e57. The comparator's request has 29
    // tools, with an entry named DeferredToolPlaceholder that carries defer_loading: true at
    // place 27, between mcp__ts__echo and mcp__ts__fail; Ryuzi sends no such entry (ADR 0025).
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&["--tools","echo,approve"])}),
        &["--allowedTools", TS_ECHO, "--disallowedTools", "ToolSearch"],
        &[tool_use_script(
            "msg_ts_disallowed_1",
            "toolu_ts_disallowed_1",
            TS_ECHO,
            r#"{"text":"ts-disallowed"}"#,
        )],
        Setup {
            trusted: true,
            ..Setup::default()
        },
    );
    let server_tools = ["mcp__ts__echo", "mcp__ts__approve"];
    let definitions = [peer_echo("mcp__ts__echo"), peer_approve("mcp__ts__approve")];
    check_tool_search_off(
        &run,
        &NO_TOOL_SEARCH,
        &server_tools,
        &definitions,
        &NO_TOOL_SEARCH,
    );
    let result = last_record(&run);
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "echo: ts-disallowed"
    );
    assert!(run.tool_results(1)[0].get("is_error").is_none());
    let calls = tool_calls(&server_log(&run, "ts"));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
}

#[test]
fn server_tools_offered_when_user_denies_tool_search() {
    // Case ts-deny-rule: measurement n99, evidence 1d956e57. The comparator's request has 29
    // tools, with an entry named DeferredToolPlaceholder that carries defer_loading: true at
    // place 27, between mcp__ts__echo and mcp__ts__fail; Ryuzi sends no such entry (ADR 0025).
    let setup = Setup {
        trusted: true,
        settings: vec![(
            "user",
            json!({"permissions":{"deny":["ToolSearch"]}}).to_string(),
        )],
        ..Setup::default()
    };
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&["--tools","echo,approve"])}),
        &["--allowedTools", TS_ECHO],
        &[tool_use_script(
            "msg_ts_deny_rule_1",
            "toolu_ts_deny_rule_1",
            TS_ECHO,
            r#"{"text":"ts-deny-rule"}"#,
        )],
        setup,
    );
    let server_tools = ["mcp__ts__echo", "mcp__ts__approve"];
    let definitions = [peer_echo("mcp__ts__echo"), peer_approve("mcp__ts__approve")];
    check_tool_search_off(
        &run,
        &NO_TOOL_SEARCH,
        &server_tools,
        &definitions,
        &NO_TOOL_SEARCH,
    );
    let result = last_record(&run);
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "echo: ts-deny-rule"
    );
    assert!(run.tool_results(1)[0].get("is_error").is_none());
    let calls = tool_calls(&server_log(&run, "ts"));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
}

#[test]
fn server_tools_offered_when_model_lacks_tool_search() {
    // mcp-toolsearch-off-print.json, ts-unsupported-model. Only init includes ToolSearch.
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&["--tools","echo,approve"])}),
        &[
            "--allowedTools",
            TS_ECHO,
            "--model",
            "claude-3-5-sonnet-20241022",
        ],
        &[tool_use_script(
            "msg_ts_unsupported_model_1",
            "toolu_ts_unsupported_model_1",
            TS_ECHO,
            r#"{"text":"ts-unsupported-model"}"#,
        )],
        Setup {
            trusted: true,
            ..Setup::default()
        },
    );
    assert_eq!(body(&run, 0)["model"], "claude-3-5-sonnet-20241022");
    let server_tools = ["mcp__ts__echo", "mcp__ts__approve"];
    let definitions = [peer_echo("mcp__ts__echo"), peer_approve("mcp__ts__approve")];
    let mut builtins = NO_TOOL_SEARCH.to_vec();
    builtins.extend(["TaskCreate", "TaskGet", "TaskList", "TaskUpdate"]);
    builtins.sort_unstable();
    let mut init_builtins = builtins.clone();
    init_builtins.push("ToolSearch");
    init_builtins.sort_unstable();
    check_tool_search_off(&run, &builtins, &server_tools, &definitions, &init_builtins);
    let result = last_record(&run);
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "echo: ts-unsupported-model"
    );
    assert!(run.tool_results(1)[0].get("is_error").is_none());
    let calls = tool_calls(&server_log(&run, "ts"));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
    assert_eq!(
        calls[0]["msg"]["params"]["arguments"],
        json!({"text":"ts-unsupported-model"})
    );
}

#[test]
fn server_tools_offered_when_tool_search_disabled_with_two_servers() {
    // Case ts-env-false-two: measurement n99, evidence 1d956e57.
    let setup = Setup {
        trusted: true,
        env: vec![("ENABLE_TOOL_SEARCH", "false".into())],
        ..Setup::default()
    };
    let run = launch_case(
        |root| {
            json!({
                "ts":server(root,"ts",&["--tools","echo,approve"]),
                "tu":server(root,"tu",&["--tools","echo,approve"])
            })
        },
        &["--allowedTools", "mcp__ts__echo,mcp__tu__echo"],
        &[tool_use_script(
            "msg_ts_env_false_two_1",
            "toolu_ts_env_false_two_1",
            "mcp__ts__echo",
            r#"{"text":"ts-env-false-two"}"#,
        )],
        setup,
    );
    let server_tools = [
        "mcp__ts__echo",
        "mcp__ts__approve",
        "mcp__tu__echo",
        "mcp__tu__approve",
    ];
    let definitions = [
        peer_echo("mcp__ts__echo"),
        peer_approve("mcp__ts__approve"),
        peer_echo("mcp__tu__echo"),
        peer_approve("mcp__tu__approve"),
    ];
    check_tool_search_off(
        &run,
        &NO_TOOL_SEARCH,
        &server_tools,
        &definitions,
        &NO_TOOL_SEARCH,
    );
    let records = lines(run.stdout());
    assert_eq!(
        records[0]["mcp_servers"],
        json!([
            {"name":"ts","status":"connected","source":"dynamic"},
            {"name":"tu","status":"connected","source":"dynamic"}
        ])
    );
    let result = last_record(&run);
    assert_eq!(result["permission_denials"], json!([]));
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        run.tool_results(1)[0]["content"].str(),
        "echo: ts-env-false-two"
    );
    assert!(run.tool_results(1)[0].get("is_error").is_none());
    let calls = tool_calls(&server_log(&run, "ts"));
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["msg"]["params"]["name"], "echo");
    assert_eq!(
        calls[0]["msg"]["params"]["arguments"],
        json!({"text":"ts-env-false-two"})
    );
    assert!(tool_calls(&server_log(&run, "tu")).is_empty());
}

#[test]
fn server_tool_call_is_denied_without_a_grant_when_tool_search_is_disabled() {
    // Case ts-env-false-asked: measurement n99, evidence 1d956e57.
    let setup = Setup {
        trusted: true,
        env: vec![("ENABLE_TOOL_SEARCH", "false".into())],
        ..Setup::default()
    };
    let run = launch_case(
        |root| json!({"ts":server(root,"ts",&["--tools","echo,approve"])}),
        &[],
        &[tool_use_script(
            "msg_ts_env_false_asked_1",
            "toolu_ts_env_false_asked_1",
            TS_ECHO,
            r#"{"text":"ts-env-false-asked"}"#,
        )],
        setup,
    );
    let server_tools = ["mcp__ts__echo", "mcp__ts__approve"];
    let definitions = [peer_echo("mcp__ts__echo"), peer_approve("mcp__ts__approve")];
    check_tool_search_off(
        &run,
        &NO_TOOL_SEARCH,
        &server_tools,
        &definitions,
        &NO_TOOL_SEARCH,
    );
    let denied = &run.tool_results(1)[0];
    assert_eq!(denied["tool_use_id"].str(), "toolu_ts_env_false_asked_1");
    assert_eq!(denied["is_error"].to_text(), "true");
    assert_eq!(
        denied["content"].str(),
        "Ryuzi requested permissions to use mcp__ts__echo, but you haven't granted it yet."
    );
    let result = last_record(&run);
    assert_eq!(result["is_error"], json!(false));
    assert_eq!(
        result["permission_denials"],
        json!([{
            "tool_name": "mcp__ts__echo",
            "tool_use_id": "toolu_ts_env_false_asked_1",
            "tool_input": {"text": "ts-env-false-asked"}
        }])
    );
    assert!(tool_calls(&server_log(&run, "ts")).is_empty());
}
