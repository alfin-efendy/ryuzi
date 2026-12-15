//! Print replays of fixtures/protocols/mcp-client-lifecycle-print.json.
use super::*;
use serde_json::Value;
use std::sync::OnceLock;

#[path = "mcp_plugin.rs"]
mod plugin;
#[path = "mcp_project.rs"]
mod project;

const NAME: &str = "mcp__peer__echo";
const ID: &str = "toolu_c11_000001";

fn peer() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/mcp-peer");
        let target = package.join("target");
        let mut build = Command::new(env!("CARGO"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            build.creation_flags(0x08000000);
        }
        assert!(build
            .args([
                "build",
                "--release",
                "--locked",
                "--quiet",
                "--manifest-path"
            ])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .unwrap()
            .success());
        target
            .join("release")
            .join(format!("mcp-peer{}", std::env::consts::EXE_SUFFIX))
    })
}

fn fixture() -> Value {
    serde_json::from_str(
        include_str!("../../fixtures/protocols/mcp-client-lifecycle-print.json")
            .replace("Claude requested", "Ryuzi requested")
            .as_str(),
    )
    .unwrap()
}

fn server(root: &Path, name: &str, extra: &[&str]) -> Value {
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
        &Setup {
            trusted,
            ..Setup::default()
        },
        |_| scripts.to_vec(),
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.stderr(), "");
    run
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

#[test]
fn inexact_rules() {
    let run = launch(
        |root| json!({"peer":server(root,"peer",&[])}),
        &[
            "--allowedTools",
            "mcp__peer",
            "mcp__peer__*",
            "mcp__peer__echo(*)",
        ],
        &[echo()],
        false,
    );
    assert_eq!(run.tool_results(1)[0]["is_error"].to_text(), "true");
    assert!(!log(&run).iter().any(|l| l["msg"]["method"] == "tools/call"));
}
