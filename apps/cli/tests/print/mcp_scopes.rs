//! Tool servers of the user scope and the local scope at a print launch: replays of
//! fixtures/protocols/mcp-scopes-print.json and of the four fixtures/protocols/ms-*-print.json
//! recordings. The test server of tools/mcp-peer stands in for the recordings' probe: one log
//! per declaration tells whether that declaration was started and which one answered a call.
use super::{
    feed, forward, settings_file, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY,
};
use crate::common::json::Json;
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Output, Stdio};

// The hook replays of this suite load the same file for themselves.
#[allow(clippy::duplicate_mod)]
#[path = "../common/mcp_peer.rs"]
mod mcp_peer;
use mcp_peer::peer;

const SCOPES: &str = include_str!("../../../../tests/fixtures/protocols/mcp-scopes-print.json");
const SEEDED: [&str; 4] = [
    include_str!("../../../../tests/fixtures/protocols/ms-user-print.json"),
    include_str!("../../../../tests/fixtures/protocols/ms-local-print.json"),
    include_str!("../../../../tests/fixtures/protocols/ms-user-untrusted-print.json"),
    include_str!("../../../../tests/fixtures/protocols/ms-local-untrusted-print.json"),
];
const RESULT: [&str; 5] = [
    "subtype",
    "is_error",
    "result",
    "num_turns",
    "permission_denials",
];

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn lines(text: &str) -> Vec<Value> {
    text.lines().map(parse).collect()
}

fn strings(values: &Value) -> Vec<String> {
    let values = values.as_array().unwrap().iter();
    values.map(|v| v.as_str().unwrap().to_owned()).collect()
}

/// The last component of a recorded Windows path.
fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap()
}

/// A declaration of the test server that logs to the file `log` in the harness folder.
fn logging(dirs: &FreshDirs, log: &str) -> Value {
    json!({"command": peer(), "args": ["--log", dirs.harness().join(log), "--name", log]})
}

/// A declaration of the test server that logs to `<name>.jsonl`.
fn server(dirs: &FreshDirs, name: &str) -> Value {
    logging(dirs, &format!("{name}.jsonl"))
}

/// A recorded declaration with the test server in the probe's place. The log keeps the
/// recorded file name and the server takes the recorded marker as its name.
fn stand_in(dirs: &FreshDirs, recorded: &Value) -> Value {
    let [.., log, marker] = recorded["args"].as_array().unwrap().as_slice() else {
        panic!("a probe takes a log and a marker: {recorded}")
    };
    let mut entry = logging(dirs, file_name(log.as_str().unwrap()));
    entry["args"][3] = marker.clone();
    for (member, value) in recorded.as_object().unwrap() {
        if !matches!(member.as_str(), "command" | "args") {
            entry[member] = value.clone();
        }
    }
    entry
}

/// Writes the state file: the trust record when `trusted`, `user` as the user scope and `local`
/// as the Workspace's local scope.
fn seed(dirs: &FreshDirs, trusted: bool, user: Value, local: Value) {
    let key = forward(&dirs.workspace);
    let mut state = if trusted {
        parse(&trust_record(dirs))
    } else {
        json!({"projects": {&key: {}}})
    };
    state["mcpServers"] = user;
    state["projects"][&key]["mcpServers"] = local;
    fs::write(state_file(dirs), format!("{state:#}\n")).unwrap();
}

fn write_project(dirs: &FreshDirs, servers: Value) {
    let file = dirs.workspace.join(".mcp.json");
    fs::write(file, json!({"mcpServers": servers}).to_string()).unwrap();
}

/// Writes a command-line file and returns the options that name it.
fn dynamic(dirs: &FreshDirs, servers: Value) -> [String; 2] {
    let file = dirs.harness().join("config.json");
    fs::write(&file, json!({"mcpServers": servers}).to_string()).unwrap();
    ["--mcp-config".to_owned(), file.display().to_string()]
}

/// The mock's queued replies of a recording's `scripts`.
fn scripts(recorded: &Value) -> Vec<String> {
    let reply = |script: &Value| {
        let message = script["messageId"].as_str().unwrap();
        match script["tool"].as_str() {
            Some(tool) => {
                let id = script["id"].as_str().unwrap();
                tool_use_script(message, id, tool, &script["input"].to_string())
            }
            None => text_script(message, script["text"].as_str().unwrap()),
        }
    };
    recorded.as_array().unwrap().iter().map(reply).collect()
}

/// The print argv of fixtures/protocols/ms-user-print.json, which names the Model, and `more`.
fn argv(more: &[&str]) -> Vec<String> {
    let mut argv = strings(&parse(SEEDED[0])["argv"]);
    argv.extend(more.iter().map(|arg| arg.to_string()));
    argv
}

/// The one reply of the launches that call no tool.
fn one_line() -> Vec<String> {
    scripts(&parse(SEEDED[0])["provider"]["scripts"])
}

/// ADR 0052's notice for one withheld `.mcp.json` server.
fn withheld(dirs: &FreshDirs) -> String {
    format!(
        "Ignoring 1 MCP server from .mcp.json: this workspace has not been trusted. \
         Run Ryuzi interactively here once and accept the trust dialog, or set \
         projects[\"{}\"].hasTrustDialogAccepted: true in {}.\n",
        forward(&dirs.workspace),
        state_file(dirs).display()
    )
}

struct Launch {
    dirs: FreshDirs,
    output: Output,
    /// The records of the stdout stream.
    records: Vec<Value>,
    /// The bodies of the Provider requests.
    requests: Vec<Value>,
}

/// Runs a print launch in `dirs` against a mock that answers with `scripts` in order. The
/// profile is the run's own folder, and the launch must leave the state file byte for byte.
fn launch(dirs: FreshDirs, argv: &[String], scripts: &[String]) -> Launch {
    let mut queue = Vec::new();
    for (index, script) in scripts.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", index + 1));
        fs::write(&file, script).unwrap();
        queue.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let queue: Vec<_> = queue.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &queue);
    let state = fs::read(state_file(&dirs)).ok();
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let output = feed(&mut command, "");
    assert_eq!(fs::read(state_file(&dirs)).ok(), state, "the state file");
    let body = |request: &Json| parse(request["bodyUtf8"].str());
    let requests = mock.finish().iter().map(body).collect();
    let records = lines(std::str::from_utf8(&output.stdout).unwrap());
    Launch {
        dirs,
        output,
        records,
        requests,
    }
}

impl Launch {
    fn stderr(&self) -> String {
        String::from_utf8(self.output.stderr.clone()).unwrap()
    }

    /// The launch ended well after `requests` Provider requests.
    fn ended(&self, requests: usize) {
        assert_eq!(self.output.status.code(), Some(0), "{}", self.stderr());
        assert_eq!(self.requests.len(), requests);
        assert_eq!(self.records[0]["subtype"], "init");
        assert_eq!(self.records.last().unwrap()["subtype"], "success");
    }

    /// `system/init`'s `mcp_servers` as text: the order of the servers and of their members
    /// counts.
    fn servers(&self) -> String {
        self.records[0]["mcp_servers"].to_string()
    }

    /// The `mcp__` entries of `system/init`'s `tools`.
    fn tools(&self) -> Vec<&str> {
        let tools = self.records[0]["tools"].as_array().unwrap().iter();
        tools
            .map(|tool| tool.as_str().unwrap())
            .filter(|tool| tool.starts_with("mcp__"))
            .collect()
    }

    /// The `mcp__` lines that end request 1's deferred-tools text, sorted: their order across
    /// servers is not this file's subject. No request offers such a tool as a member of `tools`.
    fn deferred(&self) -> Vec<&str> {
        for request in &self.requests {
            let tools = request["tools"].as_array().unwrap().iter();
            let names = tools.map(|tool| tool["name"].as_str().unwrap());
            assert_eq!(names.filter(|name| name.starts_with("mcp__")).count(), 0);
        }
        let environment = &self.requests[0]["messages"][1];
        assert_eq!(environment["role"], "system");
        let content = &environment["content"];
        let text = content
            .as_str()
            .unwrap_or_else(|| content[0]["text"].as_str().unwrap());
        let mut names: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("mcp__"))
            .collect();
        if let Some(last) = names.last() {
            assert!(text.ends_with(&format!("\n{last}")), "{text}");
        }
        names.sort_unstable();
        names
    }

    /// The methods the declaration that logs to the file `log` received, when it was started:
    /// in the Workspace, and with end of input when the run ended.
    fn methods(&self, log: &str) -> Option<Vec<String>> {
        let records = lines(&fs::read_to_string(self.dirs.harness().join(log)).ok()?);
        assert_eq!(records[0]["type"], "start", "{log}");
        assert_eq!(records[0]["cwd"], json!(self.dirs.workspace), "{log}");
        assert_eq!(records.last().unwrap()["type"], "eof", "{log}");
        let received = records.iter().filter(|record| record["type"] == "in");
        let methods = received.filter_map(|record| record["msg"]["method"].as_str());
        Some(methods.map(str::to_owned).collect())
    }

    /// When the declaration that logs to the file `log` was started and when its tool list was
    /// asked for, in milliseconds of the test server's clock.
    fn handshake(&self, log: &str) -> (u64, u64) {
        let records = lines(&fs::read_to_string(self.dirs.harness().join(log)).unwrap());
        let start = records[0]["epochMs"].as_u64().unwrap();
        let listed = |record: &&Value| record["msg"]["method"] == "tools/list";
        let listed = records.iter().find(listed).unwrap();
        (start, start + listed["tMs"].as_u64().unwrap())
    }

    /// Whether the declaration of [`server`] with `name` was started.
    fn started(&self, name: &str) -> bool {
        self.methods(&format!("{name}.jsonl")).is_some()
    }

    /// The text of the tool result that request 2 carries for the tool use `id`.
    fn tool_result(&self, id: &str) -> String {
        let messages = self.requests[1]["messages"].as_array().unwrap().iter();
        let block = messages
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .unwrap();
        match &block["content"] {
            Value::String(text) => text.clone(),
            blocks => {
                let blocks = blocks.as_array().unwrap().iter();
                blocks.filter_map(|block| block["text"].as_str()).collect()
            }
        }
    }
}

#[test]
fn seeded_user_and_local_servers_start_trusted_or_not() {
    for recording in SEEDED {
        let recording = parse(recording);
        let name = recording["case"].as_str().unwrap();
        let (seeded, expected) = (&recording["seeded"], &recording["expected"]);
        let dirs = FreshDirs::new();
        let entries = |scope: &str| {
            let mut entries = seeded[scope].clone();
            for entry in entries.as_object_mut().unwrap().values_mut() {
                *entry = stand_in(&dirs, entry);
            }
            entries
        };
        let trusted = seeded["removed"].as_array().unwrap().is_empty();
        seed(&dirs, trusted, entries("user"), entries("local"));
        let run = launch(
            dirs,
            &strings(&recording["argv"]),
            &scripts(&recording["provider"]["scripts"]),
        );
        assert_eq!(run.stderr(), expected["stderrUtf8"], "{name}");
        assert_eq!(json!(run.output.status.code()), expected["exitCode"]);
        assert_eq!(json!(run.requests.len()), expected["providerRequests"]);
        let init = &expected["init"];
        assert_eq!(run.servers(), init["mcp_servers"].to_string(), "{name}");
        assert_eq!(json!(run.tools()), init["mcpTools"], "{name}");
        let markers = &expected["mainRequests"]["deferredTools"]["markers"];
        assert_eq!(&json!(run.deferred()), markers, "{name}");
        for server in expected["servers"].as_array().unwrap() {
            let log = file_name(server["log"].as_str().unwrap());
            assert_eq!(json!(run.methods(log)), server["methods"], "{name}");
        }
        let result = run.records.last().unwrap();
        for member in RESULT {
            assert_eq!(
                result[member], expected["result"][member],
                "{name} {member}"
            );
        }
        assert!(run.dirs.entries("workspace").is_empty(), "{name}");
    }
}

fn recorded_case(recording: &Value, name: &str) -> Value {
    let cases = recording["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == name);
    case.unwrap().clone()
}

/// Seeds a case of the scopes recording: its `mcp add` steps run through Ryuzi itself from the
/// Workspace, with a log path relative to it, and its `.mcp.json` and `--mcp-config` files.
fn seed_case(dirs: &FreshDirs, case: &Value) {
    for step in case["mcpAdd"].as_array().unwrap() {
        let recorded = strings(&step["argv"]);
        let command = recorded.iter().position(|arg| arg == "--").unwrap() + 1;
        let [.., log, marker] = recorded.as_slice() else {
            panic!("a probe takes a log and a marker: {recorded:?}")
        };
        let log = format!("../{}", file_name(log));
        let mut args: Vec<&str> = recorded[..command].iter().map(String::as_str).collect();
        args.extend([
            peer().to_str().unwrap(),
            "--log",
            log.as_str(),
            "--name",
            marker.as_str(),
        ]);
        let output = dirs
            .command(&args)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
        assert_eq!(json!(output.status.code()), step["exitCode"], "{args:?}");
    }
    for (file, config) in case["configs"].as_object().into_iter().flatten() {
        let mut config = config.clone();
        for entry in config["mcpServers"].as_object_mut().unwrap().values_mut() {
            *entry = stand_in(dirs, entry);
        }
        fs::write(dirs.workspace.join(file_name(file)), config.to_string()).unwrap();
    }
}

/// The logs of the recording's probes that exist after the run.
fn probe_logs(run: &Launch) -> usize {
    let harness = fs::read_dir(run.dirs.harness()).unwrap();
    harness
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("mcp_") && name.ends_with(".log"))
        .count()
}

fn replay(name: &str) {
    let recording = parse(SCOPES);
    let case = recorded_case(&recording, name);
    let expected = &recording["expected"];
    let script = &recording["provider"]["scripts"][name];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    seed_case(&dirs, &case);
    let seeded = dirs.entries("workspace");
    let run = launch(dirs, &strings(&case["argv"]), &scripts(script));
    let expect = &case["expect"];
    assert_eq!(run.stderr(), expected["stderrUtf8"]);
    assert_eq!(json!(run.output.status.code()), expected["exitCode"]);
    assert_eq!(json!(run.requests.len()), expected["providerRequests"]);
    assert_eq!(run.servers(), expect["mcp_servers"].to_string());
    assert_eq!(json!(run.tools()), expect["mcpTools"]);
    let deferred = &expect["mainRequests"]["deferredTools"];
    assert_eq!(json!(run.deferred()), deferred["markers"]);
    let logs = &expect["logs"];
    for started in logs["started"].as_array().unwrap() {
        let log = started["log"].as_str().unwrap();
        assert_eq!(json!(run.methods(log)), started["methods"], "{log}");
    }
    for absent in logs["notStarted"].as_array().unwrap() {
        let log = absent["log"].as_str().unwrap();
        assert_eq!(run.methods(log), None, "{log}");
    }
    assert_eq!(json!(probe_logs(&run)), logs["startedProcesses"]);
    // The recorded order of the logs' first lines is the order of the starts: a server is
    // started only after the one before it was started and was asked for its tools.
    let order = strings(&logs["firstLineOrder"]);
    assert_eq!(json!(order.len()), logs["startedProcesses"]);
    let mut before: Option<(u64, u64)> = None;
    for place in &order {
        let (scope, server) = place.split_once('/').unwrap();
        let mut started = logs["started"].as_array().unwrap().iter();
        let started = started.find(|log| log["scope"] == scope && log["name"] == server);
        let (start, listed) = run.handshake(started.unwrap()["log"].as_str().unwrap());
        if let Some((earlier, asked)) = before {
            assert!(
                start > earlier && start >= asked,
                "{place} started too early"
            );
        }
        before = Some((start, listed));
    }
    let kinds: Vec<_> = run.records.iter().map(|r| r["type"].clone()).collect();
    assert_eq!(
        json!(kinds),
        json!(["system", "assistant", "user", "assistant", "result"])
    );
    let result = run.records.last().unwrap();
    for (member, value) in expected["result"].as_object().unwrap() {
        assert_eq!(&result[member], value, "{member}");
    }
    let id = script[0]["id"].as_str().unwrap();
    assert_eq!(run.tool_result(id), format!("echo: {name}"));
    assert_eq!(run.dirs.entries("workspace"), seeded);
}

#[test]
fn a_user_server_takes_a_call() {
    replay("sc-user");
}

#[test]
fn a_local_server_takes_a_call() {
    replay("sc-local");
}

#[test]
fn the_scopes_stand_in_the_order_user_project_local_command_line() {
    replay("sc-order");
}

#[test]
fn local_wins_over_user() {
    replay("sc-same-user-local");
}

#[test]
fn local_wins_over_project() {
    replay("sc-same-local-project");
}

#[test]
fn project_wins_over_user() {
    replay("sc-same-user-project");
}

#[test]
fn the_command_line_wins_over_project() {
    replay("sc-same-config-project");
}

#[test]
fn the_command_line_wins_over_user() {
    replay("sc-same-config-user");
}

#[test]
fn strict_starts_the_command_lines_servers_only() {
    replay("sc-strict");
}

#[test]
fn an_untrusted_workspace_starts_user_and_local_servers_and_withholds_the_projects() {
    // The recording's start of xproject is record-only (ADR 0052).
    let recording = parse(SCOPES);
    let case = recorded_case(&recording, "sc-untrusted");
    let script = &recording["provider"]["scripts"]["sc-untrusted"];
    let dirs = FreshDirs::new();
    seed_case(&dirs, &case);
    let run = launch(dirs, &strings(&case["argv"]), &scripts(script));
    assert_eq!(run.stderr(), withheld(&run.dirs));
    run.ended(2);
    assert_eq!(
        run.servers(),
        json!([
            {"name": "zuser", "status": "connected", "source": "user"},
            {"name": "ylocal", "status": "connected", "source": "local"}
        ])
        .to_string()
    );
    assert_eq!(run.tools(), ["mcp__ylocal__echo", "mcp__zuser__echo"]);
    assert_eq!(run.deferred(), ["mcp__ylocal__echo", "mcp__zuser__echo"]);
    assert_eq!(run.methods("mcp_project_xproject.log"), None);
    let called = run.methods("mcp_user_zuser.log").unwrap();
    assert_eq!(called.last().unwrap(), "tools/call");
    let listed = run.methods("mcp_local_ylocal.log").unwrap();
    assert_eq!(listed.last().unwrap(), "tools/list");
    let id = script[0]["id"].as_str().unwrap();
    assert_eq!(run.tool_result(id), "echo: sc-untrusted");
    let state = fs::read_to_string(state_file(&run.dirs)).unwrap();
    assert!(!state.contains("hasTrustDialogAccepted"), "{state}");
}

#[test]
fn a_withheld_project_server_leaves_its_name_to_the_user_scope() {
    let dirs = FreshDirs::new();
    write_project(&dirs, json!({"dup": server(&dirs, "project")}));
    seed(
        &dirs,
        false,
        json!({"dup": server(&dirs, "user")}),
        json!({}),
    );
    let run = launch(dirs, &argv(&[]), &one_line());
    assert_eq!(run.stderr(), withheld(&run.dirs));
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([{"name": "dup", "status": "connected", "source": "user"}]).to_string()
    );
    assert!(run.started("user") && !run.started("project"));
}

#[test]
fn the_settings_that_disable_project_servers_do_not_concern_the_user_scope() {
    let dirs = FreshDirs::new();
    let settings = settings_file(&dirs, "local");
    fs::create_dir(settings.parent().unwrap()).unwrap();
    fs::write(settings, r#"{"disabledMcpjsonServers":["dup","solo"]}"#).unwrap();
    write_project(&dirs, json!({"dup": server(&dirs, "project")}));
    let user = json!({"dup": server(&dirs, "user"), "solo": server(&dirs, "solo")});
    seed(&dirs, true, user, json!({}));
    let run = launch(dirs, &argv(&[]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([
            {"name": "dup", "status": "connected", "source": "user"},
            {"name": "solo", "status": "connected", "source": "user"}
        ])
        .to_string()
    );
    assert!(run.started("user") && run.started("solo") && !run.started("project"));
}

#[test]
fn the_setting_that_enables_project_servers_does_not_concern_the_two_scopes() {
    // Whether the list holds a name or not, a user or local server starts.
    let dirs = FreshDirs::new();
    let settings = settings_file(&dirs, "local");
    fs::create_dir(settings.parent().unwrap()).unwrap();
    fs::write(settings, r#"{"enabledMcpjsonServers":["named","held"]}"#).unwrap();
    let user = json!({"named": server(&dirs, "named"), "solo": server(&dirs, "solo")});
    let local = json!({"held": server(&dirs, "held"), "free": server(&dirs, "free")});
    seed(&dirs, true, user, local);
    let run = launch(dirs, &argv(&[]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([
            {"name": "named", "status": "connected", "source": "user"},
            {"name": "solo", "status": "connected", "source": "user"},
            {"name": "held", "status": "connected", "source": "local"},
            {"name": "free", "status": "connected", "source": "local"}
        ])
        .to_string()
    );
    for name in ["named", "solo", "held", "free"] {
        assert!(run.started(name), "{name}");
    }
}

#[test]
fn print_starts_servers_before_refusing_a_missing_resume() {
    let id = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    refused_after_start(
        &["--resume", id],
        &format!("No conversation found with session ID: {id}"),
    );
}

#[test]
fn print_starts_servers_before_refusing_a_missing_account() {
    refused_after_start(
        &["--model", "anthropic::primary", "--account", "missing"],
        "No saved account named missing for anthropic.",
    );
}

fn refused_after_start(options: &[&str], message: &str) {
    let dirs = FreshDirs::new();
    let [option, file] = dynamic(&dirs, json!({"probe": server(&dirs, "probe")}));
    let mut args = vec!["-p", "hello", "-d2e", &option, &file];
    args.extend_from_slice(options);
    let output = feed(&mut dirs.command(&args), "");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.ends_with(&format!("{message}\n")), "{stderr}");
    let log = dirs.harness().join("probe.jsonl");
    assert!(log.exists(), "server never started before {message}");
    let records = lines(&fs::read_to_string(log).unwrap());
    assert!(records
        .iter()
        .any(|row| row["msg"]["method"] == "tools/list"));
    assert!(stderr.contains("[STARTUP] Settings, plugins and context loaded"));
}

#[test]
fn the_command_line_wins_over_local() {
    // Not recorded: no case of the scopes recording declares this pair.
    let dirs = FreshDirs::new();
    seed(
        &dirs,
        true,
        json!({}),
        json!({"dup": server(&dirs, "local")}),
    );
    let [option, file] = dynamic(&dirs, json!({"dup": server(&dirs, "option")}));
    let run = launch(dirs, &argv(&[&option, &file]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([{"name": "dup", "status": "connected", "source": "dynamic"}]).to_string()
    );
    assert!(run.started("option") && !run.started("local"));
}

#[test]
fn one_name_in_every_place_starts_the_command_lines_server_alone() {
    let dirs = FreshDirs::new();
    write_project(&dirs, json!({"dup": server(&dirs, "project")}));
    seed(
        &dirs,
        true,
        json!({"dup": server(&dirs, "user")}),
        json!({"dup": server(&dirs, "local")}),
    );
    let [option, file] = dynamic(&dirs, json!({"dup": server(&dirs, "option")}));
    let run = launch(dirs, &argv(&[&option, &file]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([{"name": "dup", "status": "connected", "source": "dynamic"}]).to_string()
    );
    assert_eq!(run.tools(), ["mcp__dup__echo"]);
    let logs = ["user", "project", "local", "option"];
    let started: Vec<_> = logs.into_iter().filter(|log| run.started(log)).collect();
    assert_eq!(started, ["option"]);
}

#[test]
fn strict_without_a_command_line_file_starts_no_saved_server() {
    let dirs = FreshDirs::new();
    seed(
        &dirs,
        true,
        json!({"zuser": server(&dirs, "user")}),
        json!({"ylocal": server(&dirs, "local")}),
    );
    let run = launch(dirs, &argv(&["--strict-mcp-config"]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(run.servers(), "[]");
    assert!(run.tools().is_empty() && run.deferred().is_empty());
    assert!(!run.started("user") && !run.started("local"));
}

#[test]
fn another_workspaces_local_server_does_not_start() {
    let dirs = FreshDirs::new();
    let other = format!("{}/other", forward(&dirs.workspace));
    let mut state = parse(&trust_record(&dirs));
    state["projects"][other] = json!({"mcpServers": {"x": server(&dirs, "x")}});
    fs::write(state_file(&dirs), state.to_string()).unwrap();
    let run = launch(dirs, &argv(&[]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(run.servers(), "[]");
    assert!(!run.started("x"));
}

#[test]
fn a_broken_scope_gives_no_server_and_no_notice() {
    // Not recorded: read from the comparator's code, which drops what a scope fails on.
    for (broken, connected) in [("user", "local"), ("local", "user"), ("file", "")] {
        let dirs = FreshDirs::new();
        let entry = json!({"kept": server(&dirs, "kept")});
        match broken {
            "user" => seed(&dirs, true, json!([]), entry),
            "local" => seed(&dirs, true, entry, json!("text")),
            _ => fs::write(state_file(&dirs), "{\"mcpServers\": ").unwrap(),
        }
        let run = launch(dirs, &argv(&[]), &one_line());
        assert_eq!(run.stderr(), "", "{broken}");
        run.ended(1);
        assert_eq!(run.records.last().unwrap()["result"], "One line.");
        let expected = match connected {
            "" => json!([]),
            source => json!([{"name": "kept", "status": "connected", "source": source}]),
        };
        assert_eq!(run.servers(), expected.to_string(), "{broken}");
        assert_eq!(run.started("kept"), !connected.is_empty(), "{broken}");
    }
}

#[test]
fn an_entry_print_cannot_start_is_listed_as_failed_with_its_scope() {
    let dirs = FreshDirs::new();
    let user = json!({
        "bad": {"type": "sse", "url": "http://127.0.0.1:9/sse"},
        "nocmd": {"type": "stdio", "args": []},
        "ok": server(&dirs, "ok")
    });
    seed(&dirs, true, user, json!({}));
    let run = launch(dirs, &argv(&[]), &one_line());
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([
            {"name": "bad", "status": "failed", "source": "user"},
            {"name": "nocmd", "status": "failed", "source": "user"},
            {"name": "ok", "status": "connected", "source": "user"}
        ])
        .to_string()
    );
    assert_eq!(run.tools(), ["mcp__ok__echo"]);
    assert_eq!(run.deferred(), ["mcp__ok__echo"]);
}

/// A test server that listens on loopback, stopped when dropped.
pub(super) struct Listening(Child);

impl Listening {
    /// Starts the peer with `args` on a free loopback port: it and its address.
    pub(super) fn start(args: &[String]) -> (Self, String) {
        let mut listening = Self(
            Command::new(peer())
                .args(["--listen", "127.0.0.1:0"])
                .args(args)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut banner = String::new();
        BufReader::new(listening.0.stdout.take().unwrap())
            .read_line(&mut banner)
            .unwrap();
        let address = banner.trim().strip_prefix("listening ").unwrap();
        assert!(address.starts_with("http://127.0.0.1:"), "{banner}");
        (listening, address.to_owned())
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn an_http_server_saved_in_the_user_scope_starts() {
    let dirs = FreshDirs::new();
    let log = dirs.harness().join("hpeer.jsonl");
    let args = ["--log", log.to_str().unwrap(), "--name", "hpeer-server"];
    let (listening, address) = Listening::start(&args.map(str::to_owned));
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let url = format!("{address}/mcp");
    let add = ["mcp", "add", "--transport", "http", "-s", "user", "hpeer"];
    let added = dirs
        .command(&add)
        .arg(&url)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .output()
        .unwrap();
    assert!(added.status.success(), "{added:?}");
    let run = launch(dirs, &argv(&[]), &one_line());
    drop(listening);
    assert_eq!(run.stderr(), "");
    run.ended(1);
    assert_eq!(
        run.servers(),
        json!([{"name": "hpeer", "status": "connected", "source": "user"}]).to_string()
    );
    assert_eq!(run.tools(), ["mcp__hpeer__echo"]);
    let requests = lines(&fs::read_to_string(log).unwrap());
    let initialize = |r: &Value| r["type"] == "request" && r["msg"]["method"] == "initialize";
    assert!(requests.iter().any(initialize));
}
