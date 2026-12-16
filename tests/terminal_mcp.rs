//! The two 120x40 MCP permission recordings, using the print suite's stdio peer.
#![cfg(windows)]

mod common;
#[path = "common/mcp_peer.rs"]
mod mcp_peer;

use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, keys_apart, row, sleep, text, wait_exit, wait_for,
    wait_for_within, Capture, Probe, Step, PRODUCT, VERSION,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "mcp__probe__echo";
const MODEL: &str = "claude-opus-5-5";
const ARGS: &[&str] = &[
    "--permission-mode",
    "default",
    "--mcp-config",
    "mcp-config.json",
    "--model",
    MODEL,
];
const BAD: &str = "\x1b[777m\u{9b}888m";

fn workspace(probe: &Probe, extra: &[&str]) -> PathBuf {
    let ws = probe.dir(r"home\ws");
    let mut args = vec![
        "--log",
        "peer.jsonl",
        "--echo-description",
        "Echo the text back.",
    ];
    args.extend_from_slice(extra);
    let server = json!({"command":mcp_peer::peer(), "args":args});
    fs::write(
        ws.join("mcp-config.json"),
        json!({"mcpServers":{"probe":server}}).to_string(),
    )
    .unwrap();
    // The recordings configure only --mcp-config; a project server in .mcp.json would be
    // asked about before the composer opens.
    ws
}

fn stopped(ws: &Path) -> Vec<Value> {
    stopped_peer(ws, "peer.jsonl")
}

fn stopped_peer(ws: &Path, file: &str) -> Vec<Value> {
    let log: Vec<Value> = fs::read_to_string(ws.join(file))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(log.iter().filter(|r| r["type"] == "start").count(), 1);
    assert_stopped(log[0]["pid"].as_u64().unwrap() as u32);
    log
}

fn assert_stopped(pid: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
        fn CloseHandle(handle: isize) -> i32;
    }
    // SAFETY: request SYNCHRONIZE for the recorded PID and close the returned handle once.
    unsafe {
        let handle = OpenProcess(0x100000, 0, pid);
        if handle == 0 {
            assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(87));
        } else {
            let status = WaitForSingleObject(handle, 0);
            CloseHandle(handle);
            assert_eq!(status, 0, "peer {pid} still running");
        }
    }
}

fn composer() -> String {
    format!("{PRODUCT} v{VERSION}")
}

// Block conpty-capture at a step, before its Session can clean up the job.
fn check_peers_at(
    probe: &Probe,
    ws: &Path,
    mut steps: Vec<Step>,
    after: impl IntoIterator<Item = Step>,
    check: impl FnOnce(),
) -> Capture {
    use std::io::{BufRead, BufReader, ErrorKind, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    steps.push(common::shell::post("checked", &url));
    steps.extend(after);
    thread::scope(|scope| {
        let launch = scope.spawn(|| probe.launch_with(ARGS, ws, (120, 40), &steps, &[]));
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == ErrorKind::WouldBlock && !launch.is_finished() => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("missing peer checkpoint: {e}"),
            }
        };
        let mut request = String::new();
        BufReader::new(&stream).read_line(&mut request).unwrap();
        assert!(request.starts_with("POST /check "));
        check();
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
            .unwrap();
        launch.join().unwrap()
    })
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_collision_in_transcript() {
    let probe = Probe::new();
    let ws = workspace(&probe, &[]);
    probe.seed_profile(&[&ws]);
    let server = |name| json!({"command":mcp_peer::peer(), "args":["--list-names",name]});
    fs::write(
        ws.join("mcp-config.json"),
        json!({"mcpServers":{
            "a":server("b__c"), "a__b":server("c")
        }})
        .to_string(),
    )
    .unwrap();
    let mut steps = vec![wait_for("ready", &composer()), sleep("settled", 500)];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(ARGS, &ws, (120, 40), &steps, &[]);
    let notice =
        r#"MCP tool "c" of server "a__b" is not offered: "mcp__a__b__c" is already a tool of "a"."#;
    assert!((0..40).any(|i| row(cap.screen("settled"), i).contains(notice)));
    // ConPTY merges stderr with terminal output. A raw diagnostic ends in a newline.
    assert!(cap.output_time_of(&format!("{notice}\r\n"), 0).is_none());
    assert!(cap.output_time_of(&format!("{notice}\n"), 0).is_none());
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_refused_trust_never_starts_peer() {
    // The trust dialog starts on No. Down would select Yes.
    for (choice, code) in [("Enter", 1), ("Esc", 0)] {
        let probe = Probe::new();
        let ws = workspace(&probe, &[]);
        probe.seed_profile(&[]);
        let cap = probe.launch_with(
            ARGS,
            &ws,
            (120, 40),
            &[
                wait_for("trust", "Accessing workspace:"),
                keys("refuse", &[choice]),
                wait_exit("exit"),
            ],
            &[],
        );
        assert!(cap.waited("trust"));
        assert_eq!(cap.exit_code(), code);
        assert!(!ws.join("peer.jsonl").exists());
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_stalled_lists_share_deadline() {
    let probe = Probe::new();
    let ws = workspace(&probe, &["--stall-list"]);
    probe.seed_profile(&[&ws]);
    add_peer(&ws, &["--stall-list"], false);
    let steps = vec![
        wait_for_within("ready", &composer(), 5_000),
        wait_for_within("timeout", "MCP server \"second\" failed", 35_000),
    ];
    let cap = check_peers_at(&probe, &ws, steps, exit_by_ctrl_c_twice(), || {
        for file in ["peer.jsonl", "second.jsonl"] {
            assert_eq!(
                stopped_peer(&ws, file).last().unwrap()["msg"]["method"],
                "tools/list"
            );
        }
    });
    assert_eq!(cap.exit_code(), 0);
    assert!((30_000..36_000).contains(&cap.snapshot_time("checked")));
    assert!(cap.result["exit"]["atMs"].integer() > cap.snapshot_time("checked"));
    assert!((0..40).any(|i| row(cap.screen("timeout"), i).contains("MCP server \"probe\" failed")));
}

fn add_peer(ws: &Path, extra: &[&str], descendants: bool) {
    let file = ws.join("mcp-config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let servers = &mut config["mcpServers"];
    servers["second"] = json!({"command":mcp_peer::peer(),"args":["--log","second.jsonl"]});
    servers["second"]["args"]
        .as_array_mut()
        .unwrap()
        .extend(extra.iter().map(|arg| json!(arg)));
    if descendants {
        for name in ["probe", "second"] {
            servers[name]["env"] = json!({"MCP_TEST_DESCENDANT_PID":format!("{name}.pid")});
        }
    }
    fs::write(file, config.to_string()).unwrap();
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_interrupt_start_ends_both_trees() {
    let probe = Probe::new();
    let ws = workspace(&probe, &["--stall-list"]);
    probe.seed_profile(&[&ws]);
    add_peer(&ws, &[], true);
    let mut steps = vec![sleep("started", 1500)];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = check_peers_at(&probe, &ws, steps, [], || {
        assert_eq!(stopped(&ws).last().unwrap()["msg"]["method"], "tools/list");
        assert!(stopped_peer(&ws, "second.jsonl")
            .iter()
            .any(|r| r["msg"]["method"] == "tools/list"));
        for name in ["probe", "second"] {
            assert_stopped(
                fs::read_to_string(ws.join(format!("{name}.pid")))
                    .unwrap()
                    .parse()
                    .unwrap(),
            );
        }
    });
    assert_eq!(cap.exit_code(), 0);
    assert!((0..40).any(|i| row(cap.screen("started"), i).contains(&composer())));
    assert!(cap.snapshot_time("exit") < 8000);
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_exit_closes_peer() {
    let probe = Probe::new();
    let ws = workspace(&probe, &[]);
    probe.seed_profile(&[&ws]);
    add_peer(&ws, &[], false);
    let cap = probe.launch_with(
        ARGS,
        &ws,
        (120, 40),
        &[
            wait_for("ready", &composer()),
            text("exit", "/exit"),
            keys("submit", &["Enter"]),
            wait_exit("closed"),
        ],
        &[],
    );
    assert_eq!(cap.exit_code(), 0);
    assert_eq!(stopped(&ws).last().unwrap()["type"], "eof");
    assert_eq!(
        stopped_peer(&ws, "second.jsonl").last().unwrap()["type"],
        "eof"
    );
}

fn echo(id: &str, value: &str) -> String {
    tool_use_script(
        &format!("msg_{id}"),
        id,
        NAME,
        &json!({"text":value}).to_string(),
    )
}

fn scripted_provider(root: &Path, scripts: &[String], manual: bool) -> MockProvider {
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    if manual {
        args.push("--manual-ticks".into());
    }
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    MockProvider::start_with(root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

fn model_requests(mock: MockProvider) -> Vec<Value> {
    mock.finish()
        .iter()
        .map(|r| serde_json::from_str::<Value>(r["bodyUtf8"].str()).unwrap())
        .filter(|r| r["model"] == MODEL)
        .collect()
}

fn replay(choice: &str) -> Capture {
    let probe = Probe::new();
    let unsafe_text = format!("unsafe{BAD}{}TAIL", "x".repeat(400));
    let ws = if choice == "unsafe" {
        workspace(
            &probe,
            &[
                "--echo-title",
                &unsafe_text,
                "--echo-description",
                &unsafe_text,
            ],
        )
    } else {
        workspace(&probe, &[])
    };
    probe.seed_profile(&[&ws]);
    let mut second = vec!["--list-names", "first,other"];
    if choice == "early" {
        second.push("--delay-list");
    }
    add_peer(&ws, &second, false);
    if choice == "ask" {
        probe.write_settings(&json!({"permissions":{"ask":[NAME]}}).to_string());
    }
    let (id, value) = match choice {
        "save" => ("toolu_m2_c2_1", "first"),
        "unsafe" => ("unsafe", unsafe_text.as_str()),
        _ => ("toolu_mc_tc_1", "one"),
    };
    let scripts = [
        echo(id, value),
        text_script(
            "msg_2",
            if choice == "save" {
                "ECHO1_DONE"
            } else {
                "ECHO_CALL_DONE"
            },
        ),
        echo("toolu_m2_c2_3", "second"),
        text_script("msg_4", "ECHO2_DONE"),
    ];
    let mock = scripted_provider(&probe.dir("mock"), &scripts, choice == "unsafe");
    let mut argv = ARGS.to_vec();
    let mut steps = vec![
        wait_for("ready", &composer()),
        text("prompt", "Call echo."),
        keys("submit", &["Enter"]),
    ];
    let tick = |label| common::shell::post(label, &format!("{}/__mock/tick?n=6", mock.base_url()));
    if choice == "unsafe" {
        steps.push(tick("call"));
    }
    if choice == "deny" {
        argv.extend(["--disallowedTools", NAME]);
    } else {
        steps.push(wait_for("question", "Do you want to proceed?"));
        if choice == "save" {
            steps.extend([keys("select", &["Down"]), sleep("selected", 300)]);
        }
        steps.push(keys(
            "decision",
            match choice {
                "no" => &["Down", "Down", "Enter"],
                "ask" => &["Down", "Enter"],
                "escape" => &["Esc"],
                _ => &["Enter"],
            },
        ));
    }
    let rejected = matches!(choice, "no" | "escape" | "ask");
    if choice == "unsafe" {
        steps.extend([wait_for("result", "Called probe"), tick("reply")]);
    }
    if rejected {
        steps.extend([
            wait_for("interrupted", "Interrupted · What should Ryuzi do instead?"),
            text("next", "Say after."),
            keys("enter", &["Enter"]),
        ]);
    }
    if choice == "save" {
        steps.extend([
            wait_for("first", "ECHO1_DONE"),
            text("next", "Call echo again."),
            keys("enter", &["Enter"]),
            wait_for("done", "ECHO2_DONE"),
        ]);
    } else {
        steps.push(wait_for("done", "ECHO_CALL_DONE"));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &argv,
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = model_requests(mock);
    let content = &requests[0]["messages"][1]["content"];
    let announcement = content
        .as_str()
        .unwrap_or_else(|| content[0]["text"].as_str().unwrap());
    let mut expected = vec![NAME, "mcp__second__first", "mcp__second__other"];
    if choice == "deny" {
        expected.remove(0);
    }
    assert_eq!(
        announcement
            .lines()
            .filter(|line| line.starts_with("mcp__"))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(!requests[0]["tools"].to_string().contains("mcp__"));
    assert_eq!(
        stopped_peer(&ws, "second.jsonl").last().unwrap()["type"],
        "eof"
    );
    let log = stopped(&ws);
    assert_eq!(log.last().unwrap()["type"], "eof");
    let calls: Vec<_> = log
        .iter()
        .filter(|r| r["msg"]["method"] == "tools/call")
        .collect();
    let saved = ws.join(".ryuzi/settings.local.json");
    assert_eq!(saved.exists(), choice == "save");
    assert_eq!(requests.len(), if choice == "save" { 4 } else { 2 });
    let result = &requests[1]["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(result["tool_use_id"], id);
    if rejected || choice == "deny" {
        assert!(calls.is_empty());
        assert_eq!(result["is_error"], true);
        if rejected {
            let fixture = common::fixture("authorization/grep-glob-default-mode-120x40.json");
            assert_eq!(result["content"], fixture["expected"]["rejection"].str());
        }
    } else {
        assert!(requests[0]["messages"].to_string().contains(NAME));
        assert!(!requests[0]["tools"].to_string().contains(NAME));
        assert_eq!(
            calls[0]["msg"]["params"]["arguments"],
            json!({"text":value})
        );
        assert_eq!(result["content"], format!("echo: {value}"));
        if choice == "once" {
            let projects = probe.profile.join("projects");
            let journal = common::shell::tree(&projects)
                .into_iter()
                .find(|file| file.ends_with(".jsonl"))
                .unwrap();
            let entries = fs::read_to_string(projects.join(journal)).unwrap();
            let entry = entries
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .find(|entry| entry["message"]["content"][0]["tool_use_id"] == id)
                .unwrap();
            assert_eq!(entry["permissionDecision"]["decision"], "accept");
            assert_eq!(
                entry["message"]["content"][0]["content"],
                json!([{"type":"text","text":"echo: one"}])
            );
        }
        if choice == "save" {
            let settings: Value = serde_json::from_slice(&fs::read(saved).unwrap()).unwrap();
            assert_eq!(settings, json!({"permissions":{"allow":[NAME]}}));
            assert_eq!(calls.len(), 2);
            assert_eq!(
                calls[1]["msg"]["params"]["arguments"],
                json!({"text":"second"})
            );
        }
    }
    cap
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_yes_once() {
    let cap = replay("once");
    let fixture = common::fixture("protocols/mcp-stdio-tool-permission-120x40.json");
    for (i, want) in fixture_rows(&fixture["steps"][1]["rows"], 120, "") {
        let actual = row(cap.screen("question"), i);
        assert_eq!(
            actual.replacen('●', " ", 1),
            want.replacen('●', " ", 1),
            "row {i}"
        );
    }
    assert_eq!(row(cap.screen("done"), 8), "  Called probe");
    assert_eq!(row(cap.screen("done"), 10), "● ECHO_CALL_DONE");
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_save_exact_rule() {
    let cap = replay("save");
    let fixture = common::fixture("protocols/mcp-echo-permission-120x40.json");
    for (i, label) in [(1, "question"), (2, "selected"), (3, "first"), (5, "done")] {
        for (at, want) in fixture_rows(&fixture["steps"][i]["rows"], 120, "") {
            let actual = row(cap.screen(label), at);
            if at == 8 && i <= 2 {
                assert_eq!(actual.replacen('●', " ", 1), want.replacen('●', " ", 1));
            } else {
                assert_eq!(actual, want, "{label} row {at}");
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_choice_three() {
    replay("no");
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_rewritten_rule_survives_restart() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let name = "mcp__s__x_y_";
    let question = "Do you want to proceed?";
    for session in ["save", "reload"] {
        let log = format!("{session}.jsonl");
        let names = if session == "save" {
            "files.read,x(y),a b,x_y_,"
        } else {
            "files.read,x_y_,a b,x(y),"
        };
        let server = json!({"command":mcp_peer::peer(),
            "args":["--log",log,"--list-names",names]});
        fs::write(
            ws.join("mcp-config.json"),
            json!({"mcpServers":{"s":server}}).to_string(),
        )
        .unwrap();
        let scripts = [
            tool_use_script("msg_call", session, name, r#"{"text":"hello"}"#),
            text_script("msg_done", "CALL_DONE"),
        ];
        let mock = scripted_provider(&probe.dir(session), &scripts, false);
        let mut steps = vec![
            wait_for("ready", &composer()),
            text("prompt", "Call the tool."),
            keys("submit", &["Enter"]),
        ];
        if session == "save" {
            steps.extend([
                wait_for("question", question),
                keys("save", &["Down", "Enter"]),
            ]);
        }
        steps.push(wait_for("done", "CALL_DONE"));
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            ARGS,
            &ws,
            (120, 40),
            &steps,
            &[("ANTHROPIC_BASE_URL", mock.base_url())],
        );
        assert_eq!(cap.exit_code(), 0);
        let requests = model_requests(mock);
        assert_eq!(requests.len(), 2);
        let offered = requests[0]["messages"].to_string();
        assert!(offered.contains(r"mcp__s__files_read\nmcp__s__x_y_\nmcp__s__a_b"));
        assert_eq!(offered.matches("mcp__s__").count(), 3);
        if session == "save" {
            let rows = (0..40)
                .map(|i| row(cap.screen("question"), i))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(rows.contains("s — X_y_ Tool: (MCP)"), "{rows}");
            assert!(rows.contains("About the s — X_y_ Tool:"), "{rows}");
            assert!(
                rows.contains("don't ask again for s — X_y_ commands"),
                "{rows}"
            );
            assert!(
                rows.contains(r#"MCP server "s" skipped 1 tool without a name."#),
                "{rows}"
            );
            assert!(
                rows.contains(r#"MCP tool "x(y)" of server "s" is not offered"#),
                "{rows}"
            );
            let settings: Value =
                serde_json::from_slice(&fs::read(ws.join(".ryuzi/settings.local.json")).unwrap())
                    .unwrap();
            assert_eq!(settings["permissions"]["allow"], json!([name]));
        } else {
            assert!(cap.output_time_of(question, 0).is_none());
        }
        let records = stopped_peer(&ws, &log);
        let call = records
            .iter()
            .find(|r| r["msg"]["method"] == "tools/call")
            .unwrap();
        assert_eq!(call["msg"]["params"]["name"], "x_y_");
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_resume_at_launch_restores_schema() {
    let probe = Probe::new();
    let ws = workspace(&probe, &[]);
    probe.seed_profile(&[&ws]);
    let search = tool_use_script(
        "msg_search",
        "search",
        "ToolSearch",
        &json!({"query":format!("select:{NAME}")}).to_string(),
    );
    let id = "179bbf31-c936-41f0-a44e-fae80a907d51";
    let scripts = [
        search,
        text_script("msg_loaded", "SEARCH_DONE"),
        text_script("msg_resumed", "RESUMED_DONE"),
    ];
    let mock = scripted_provider(&probe.dir("mock"), &scripts, false);
    for (flag, done) in [
        ("--session-id", "SEARCH_DONE"),
        ("--resume", "RESUMED_DONE"),
    ] {
        if flag == "--resume" {
            workspace(&probe, &["--delay-list"]);
        }
        let mut steps = vec![
            wait_for("ready", &composer()),
            text("prompt", "Use the tool."),
            keys("submit", &["Enter"]),
            wait_for("done", done),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let mut args = ARGS.to_vec();
        args.extend([flag, id]);
        let cap = probe.launch_with(
            &args,
            &ws,
            (120, 40),
            &steps,
            &[("ANTHROPIC_BASE_URL", mock.base_url())],
        );
        assert_eq!(cap.exit_code(), 0);
    }
    let requests = model_requests(mock);
    assert_eq!(requests.len(), 3);
    let schema = requests[1]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == NAME)
        .unwrap();
    assert!(requests[2]["tools"].as_array().unwrap().contains(schema));
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_early_prompt_waits_for_inventory() {
    let cap = replay("early");
    assert!(cap.snapshot_time("submit") < 3000);
    for i in 0..40 {
        let line = row(cap.screen("submit"), i);
        assert!(
            !line.contains("Queued") && !line.contains("queued messages"),
            "{line}"
        );
    }
    assert!(cap.snapshot_time("question") >= 3000);
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_ask_rule_cannot_save() {
    let cap = replay("ask");
    let rows = (0..40)
        .map(|i| row(cap.screen("question"), i))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rows.contains("1. Yes") && rows.contains("2. No"));
    assert!(!rows.contains("don't ask again"));
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_escape() {
    replay("escape");
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_deny() {
    replay("deny");
}

fn recorded_rows(fixture: &common::json::Json, step: usize) -> Vec<(usize, String)> {
    fixture_rows(&fixture["steps"][step]["rows"], 120, "")
}

fn assert_recorded(capture: &Capture, label: &str, rows: &[(usize, String)]) {
    let screen = capture.screen(label);
    for (index, want) in rows {
        assert_eq!(
            row(screen, *index),
            want.trim_end_matches(' '),
            "{label}: row {index}"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_panel_connected_replays_recording() {
    // fixtures/protocols/mcp-panel-connected-120x40.json, with the other list rows
    // and step 6's rows from fixtures/protocols/mcp-panel-authenticate-120x40.json
    // steps[2].rows, as the recording's notes say.
    let connected = common::fixture("protocols/mcp-panel-connected-120x40.json");
    let authenticate = common::fixture("protocols/mcp-panel-authenticate-120x40.json");
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    let server = json!({
        "command": mcp_peer::peer(),
        "args": ["--log", "peer.jsonl", "--list-names", "echo,fail"]
    });
    fs::write(
        ws.join("mcp-config.json"),
        json!({"mcpServers": {"probe": server}}).to_string(),
    )
    .unwrap();
    probe.seed_profile(&[&ws]);

    let steps = vec![
        wait_for("composer", "for shortcuts"),
        sleep("0", 1500),
        text("typed", "/mcp"),
        sleep("1", 1500),
        keys("2", &["Enter"]),
        keys("3", &["Enter"]),
        keys("4", &["Enter"]),
        keys("5", &["Esc"]),
        keys("6", &["Esc"]),
        keys("7", &["Esc"]),
        keys_apart("8", &["Ctrl+C", "Ctrl+C"], 300),
        wait_exit("exit"),
    ];
    let cap = probe.launch_with(ARGS, &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    probe.assert_no_provider_request();

    // Step 0, composer. Fixture normalizations: row 35's effort reminder and row 39's
    // " · ← for agents" suffix are timed observations.
    for (index, want) in recorded_rows(&connected, 0) {
        let actual = row(cap.screen("0"), index);
        match index {
            35 => assert!(
                actual == want.trim_end_matches(' ') || actual.is_empty(),
                "0: row 35: got {actual:?}, recorded {want:?}"
            ),
            39 => assert_eq!(
                actual,
                want.trim_end_matches(" · ← for agents"),
                "0: row 39"
            ),
            _ => assert_eq!(actual, want.trim_end_matches(' '), "0: row {index}"),
        }
    }

    // Step 1, the /mcp menu. Difference 5: these menu rows below /mcp depend on commands
    // Ryuzi does not have (a server's prompt as a command) and are not compared:
    //   32 "    /probe:hello (MCP)          Greet by name. (arguments: name)"
    //   33 "    /fewer-permission-prompts   Pre-approve safe read-only commands based on your usage"
    //   34 "    /doctor                     Health-check your setup and fix issues: installation, unused extensions, duplicated or"
    //   35 "                                bloated memory files, slow hooks, updates, permissions"
    // Comparator row 31 as recorded:
    //   "  ❯ /mcp                        Manage MCP servers"
    // Its 32-cell description column and rows 31-35 came from those rows; from Ryuzi's own
    // commands the description column is 23 (tests/terminal_discovery.rs), and the shorter
    // filtered menu is bottom-aligned, so compare the /mcp row where it falls.
    let want = format!("  ❯ /mcp{}Manage MCP servers", " ".repeat(23 - 4 - 4));
    let menu_row = (0..40).find(|&index| row(cap.screen("1"), index).starts_with("  ❯ /mcp"));
    assert_eq!(
        menu_row.map(|index| row(cap.screen("1"), index)),
        Some(want),
        "1: /mcp row"
    );
    let menu: Vec<_> = recorded_rows(&connected, 1)
        .into_iter()
        .filter(|(index, _)| *index >= 36)
        .collect();
    assert_recorded(&cap, "1", &menu);

    // Steps 2 and 6, the connected server list. The connected step 2 row 35 replaces the
    // needs-sign-in peer row of authenticate steps[2].rows.
    let mut list = recorded_rows(&authenticate, 2);
    for (index, want) in recorded_rows(&connected, 2) {
        match list.iter_mut().find(|(at, _)| *at == index) {
            Some(slot) => slot.1 = want,
            None => list.push((index, want)),
        }
    }
    list.sort_by_key(|(index, _)| *index);
    // Difference 1: comparator row 37 as recorded:
    //   "  Learn more: https://code.claude.com/docs/en/mcp"
    // Ryuzi has no documentation address, so the row is not drawn.
    list.retain(|(index, _)| *index != 37);
    for label in ["2", "6"] {
        assert_recorded(&cap, label, &list);
        assert_eq!(row(cap.screen(label), 37), "", "{label}: row 37");
    }

    // Steps 3 and 5, server details.
    let mut details = recorded_rows(&connected, 3);
    for (index, text) in &mut details {
        match *index {
            // Difference 2: comparator row 32 as recorded:
            //   "  Capabilities:     2 tools · 1 resource · 1 prompt"
            // Ryuzi's client reads tools only: the row names the tools and nothing else.
            32 => *text = "  Capabilities:     2 tools".into(),
            // Difference 3: comparator rows 35 to 37 as recorded:
            //   35 "    Reconnect"
            //   36 "    Disable in this project"
            //   37 "    Back"
            // Reconnect and Disable in this project are not built and are not drawn; the menu
            // is "View tools" and "Back", on the rows they then fall on.
            35 => *text = "    Back".into(),
            36 | 37 => text.clear(),
            _ => {}
        }
    }
    assert_recorded(&cap, "3", &details);
    assert_recorded(&cap, "5", &details);

    // Step 4, tools view.
    let mut tools = recorded_rows(&connected, 4);
    for (index, text) in &mut tools {
        if *index == 39 {
            // Difference 4: comparator row 39 as recorded:
            //   "  ↑/↓ to navigate · Enter to view · Esc to go back"
            // Ryuzi does not answer Enter there and does not draw that hint.
            *text = "  ↑/↓ to navigate · Esc to go back".into();
        }
    }
    assert_recorded(&cap, "4", &tools);

    // Step 7, Esc back to the composer.
    assert_recorded(&cap, "7", &recorded_rows(&connected, 7));

    assert!(
        probe.history().is_empty(),
        "browsing /mcp wrote the command history"
    );
    let peer = stopped(&ws);
    let methods: Vec<_> = peer
        .iter()
        .filter_map(|record| record["msg"]["method"].as_str())
        .collect();
    assert_eq!(
        methods,
        [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "tools/list"
        ],
        "the panel sent the server a message"
    );
}

fn project_workspace(probe: &Probe) -> PathBuf {
    let ws = probe.dir(r"home\ws");
    let server = json!({
        "command": mcp_peer::peer(),
        "args": ["--log", "peer.jsonl", "--echo-description", "Echo the text back."]
    });
    fs::write(
        ws.join(".mcp.json"),
        json!({"mcpServers": {"proj": server}}).to_string(),
    )
    .unwrap();
    ws
}

fn project_peer(log: &str) -> Value {
    json!({
        "command": mcp_peer::peer(),
        "args": ["--log", log, "--echo-description", "Echo the text back."]
    })
}

fn project_workspace_with(probe: &Probe, servers: Value) -> PathBuf {
    let ws = probe.dir(r"home\ws");
    fs::write(
        ws.join(".mcp.json"),
        json!({"mcpServers": servers}).to_string(),
    )
    .unwrap();
    ws
}

fn project_starts(ws: &Path) -> usize {
    starts_in(ws, "peer.jsonl")
}

fn starts_in(ws: &Path, log: &str) -> usize {
    fs::read_to_string(ws.join(log))
        .map(|text| {
            text.lines()
                .filter(|line| {
                    serde_json::from_str::<Value>(line)
                        .is_ok_and(|record| record["type"] == "start")
                })
                .count()
        })
        .unwrap_or(0)
}

fn project_local_settings(ws: &Path) -> String {
    fs::read_to_string(ws.join(".ryuzi/settings.local.json")).unwrap()
}

fn recorded_case<'a>(fixture: &'a common::json::Json, name: &str) -> &'a common::json::Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no recorded case {name}"))
}

fn assert_recorded_rows(capture: &Capture, label: &str, screen: &common::json::Json) {
    let rows: Vec<(usize, String)> = fixture_rows(&screen["rows"], 120, "")
        .into_iter()
        .map(|(index, text)| (index, text.replace("{boxRule}", &"─".repeat(120))))
        .collect();
    assert_recorded(capture, label, &rows);
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_trusted_replays_recording() {
    // Recording case tui-trusted. Hook runs are not built in this item and are not compared;
    // trust-dialog warning rows do not apply because the workspace is already trusted.
    let fixture = common::fixture("settings/hooks-and-mcp-before-trust-120x40-and-print.json");
    let case = recorded_case(&fixture, "tui-trusted");
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        wait_for("trust", "New MCP server found in this project: proj"),
        keys("reject", &["Esc"]),
        wait_for("composer", &composer()),
        sleep("settled", 300),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert_recorded_rows(&cap, "trust", &fixture["screens"]["trustedMcpDialog"]);
    assert_eq!(project_starts(&ws), case["mcpStarts"].integer() as usize);
    assert_eq!(project_local_settings(&ws), case["writes"]["local"].str());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_yes_continue_replays_recording() {
    // Recording case tui-yes-continue. Hook runs (and their timing) and the trust dialog's
    // project-hooks warning rows are not built in this item and are not compared.
    let fixture = common::fixture("settings/hooks-and-mcp-before-trust-120x40-and-print.json");
    let case = recorded_case(&fixture, "tui-yes-continue");
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[]);
    let mut steps = vec![
        wait_for("trust", "Accessing workspace:"),
        keys("trust-yes", &["Down", "Enter"]),
        wait_for("mcp", "New MCP server found in this project: proj"),
        keys("continue", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("settled", 300),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert_recorded_rows(&cap, "mcp", &fixture["screens"]["mcpDialog"]);
    assert_eq!(project_starts(&ws), case["mcpStarts"].integer() as usize);
    assert_eq!(project_local_settings(&ws), case["writes"]["local"].str());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_yes_use_replays_recording() {
    // Recording case tui-yes-use. Hook runs and the trust dialog's project-hooks warning rows
    // are not built in this item and are not compared.
    let fixture = common::fixture("settings/hooks-and-mcp-before-trust-120x40-and-print.json");
    let case = recorded_case(&fixture, "tui-yes-use");
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[]);
    let mut steps = vec![
        wait_for("trust", "Accessing workspace:"),
        keys("trust-yes", &["Down", "Enter"]),
        wait_for("mcp", "New MCP server found in this project: proj"),
        keys("u2", &["Up", "Up"]),
        keys("use", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("started", 1200),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert_recorded_rows(&cap, "mcp", &fixture["screens"]["mcpDialog"]);
    assert_recorded_rows(&cap, "u2", &fixture["screens"]["mcpUseFocused"]);
    assert_eq!(project_starts(&ws), case["mcpStarts"].integer() as usize);
    assert_eq!(project_local_settings(&ws), case["writes"]["local"].str());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_yes_use_all_replays_recording() {
    // Recording case tui-yes-use-all. Hook runs and the trust dialog's project-hooks warning
    // rows are not built in this item and are not compared. The intermediate first write of
    // the local file (timedEffects.pollIntermediate) is not compared; the final text is.
    let fixture = common::fixture("settings/hooks-and-mcp-before-trust-120x40-and-print.json");
    let case = recorded_case(&fixture, "tui-yes-use-all");
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[]);
    let mut steps = vec![
        wait_for("trust", "Accessing workspace:"),
        keys("trust-yes", &["Down", "Enter"]),
        wait_for("mcp", "New MCP server found in this project: proj"),
        keys("u1", &["Up"]),
        keys("use-all", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("started", 1200),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert_recorded_rows(&cap, "mcp", &fixture["screens"]["mcpDialog"]);
    assert_recorded_rows(&cap, "u1", &fixture["screens"]["mcpUseAllFocused"]);
    assert_eq!(project_starts(&ws), case["mcpStarts"].integer() as usize);
    assert_eq!(project_local_settings(&ws), case["writes"]["local"].str());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_answers_survive_relaunch() {
    // Recording: fixtures/discovery/mcp-prompts-and-resources-120x40.json, approved and
    // rejected relaunches. Hook runs, the trust warning and MCP prompts/resources are outside
    // this item and are not compared.
    for (answer, answer_keys, starts) in [
        ("Use", &["Up", "Up", "Enter"][..], 1usize),
        ("Continue", &["Enter"][..], 0usize),
    ] {
        let probe = Probe::new();
        let ws = project_workspace(&probe);
        probe.seed_profile(&[]);
        let mut steps = vec![
            wait_for("trust", "Accessing workspace:"),
            keys("trust-yes", &["Down", "Enter"]),
            wait_for("mcp", "New MCP server found in this project: proj"),
            keys("answer", answer_keys),
            wait_for("composer", &composer()),
            sleep("started", 1200),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let first = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
        assert_eq!(first.exit_code(), 0, "{answer} first launch");
        assert_eq!(project_starts(&ws), starts, "{answer} first launch starts");
        let _ = fs::remove_file(ws.join("peer.jsonl"));
        let mut relaunch = vec![wait_for("composer", &composer()), sleep("started", 1200)];
        relaunch.extend(exit_by_ctrl_c_twice());
        let second = probe.launch_with(&[], &ws, (120, 40), &relaunch, &[]);
        assert_eq!(second.exit_code(), 0, "{answer} relaunch");
        assert!(
            second
                .output_time_of("New MCP server found in this project", 0)
                .is_none(),
            "{answer} relaunch showed the dialog again"
        );
        assert_eq!(
            project_starts(&ws),
            starts,
            "{answer} relaunch starts the server again"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_shadowed_by_command_line_never_asks_or_starts() {
    // A command-line server shadows a project server of the same name, as in print mode: no
    // dialog, one start, and it is the command line's peer log.
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    let command = json!({"command": mcp_peer::peer(), "args": ["--log", "cli.jsonl"]});
    let project = json!({"command": mcp_peer::peer(), "args": ["--log", "project.jsonl"]});
    fs::write(
        ws.join("mcp-config.json"),
        json!({"mcpServers": {"proj": command}}).to_string(),
    )
    .unwrap();
    fs::write(
        ws.join(".mcp.json"),
        json!({"mcpServers": {"proj": project}}).to_string(),
    )
    .unwrap();
    probe.seed_profile(&[&ws]);
    let mut steps = vec![wait_for("ready", &composer()), sleep("started", 1200)];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(ARGS, &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert!(cap
        .output_time_of("New MCP server found in this project", 0)
        .is_none());
    assert_eq!(starts_in(&ws, "cli.jsonl"), 1);
    assert_eq!(starts_in(&ws, "project.jsonl"), 0);
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_use_all_covers_later_waiting_servers() {
    // "Use all" on the first waiting server starts the second without another dialog, and the
    // local file holds exactly the recorded tui-yes-use-all text.
    let fixture = common::fixture("settings/hooks-and-mcp-before-trust-120x40-and-print.json");
    let case = recorded_case(&fixture, "tui-yes-use-all");
    let probe = Probe::new();
    let ws = project_workspace_with(
        &probe,
        json!({
            "proj": project_peer("proj.jsonl"),
            "other": project_peer("other.jsonl")
        }),
    );
    probe.seed_profile(&[]);
    let mut steps = vec![
        wait_for("trust", "Accessing workspace:"),
        keys("trust-yes", &["Down", "Enter"]),
        wait_for("mcp", "New MCP server found in this project: proj"),
        keys("u1", &["Up"]),
        keys("use-all", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("started", 1200),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert!(cap
        .output_time_of("New MCP server found in this project: other", 0)
        .is_none());
    assert_eq!(starts_in(&ws, "proj.jsonl"), 1);
    assert_eq!(starts_in(&ws, "other.jsonl"), 1);
    assert_eq!(project_local_settings(&ws), case["writes"]["local"].str());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_trust_declined_never_asks_or_starts() {
    // Recording cases tui-no (Enter on No, exit 1) and tui-esc (Esc, exit 0).
    for (choice, code) in [("Enter", 1), ("Esc", 0)] {
        let probe = Probe::new();
        let ws = project_workspace(&probe);
        probe.seed_profile(&[]);
        let cap = probe.launch_with(
            &[],
            &ws,
            (120, 40),
            &[
                wait_for("trust", "Accessing workspace:"),
                keys("refuse", &[choice]),
                wait_exit("exit"),
            ],
            &[],
        );
        assert!(cap.waited("trust"));
        assert_eq!(cap.exit_code(), code, "{choice}");
        assert!(
            cap.output_time_of("New MCP server found in this project", 0)
                .is_none(),
            "{choice}"
        );
        assert_eq!(project_starts(&ws), 0, "{choice}");
        let rows = (0..40)
            .map(|i| row(cap.screen("exit"), i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            rows.contains("didn't start because this folder isn't trusted."),
            "{choice}: {rows}"
        );
        assert!(rows.contains("choose Yes"), "{choice}: {rows}");
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_unwritable_local_settings_shows_notice_and_starts_nothing() {
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[&ws]);
    // A directory where the local settings file should be cannot be written on Windows or Unix.
    fs::create_dir_all(ws.join(".ryuzi/settings.local.json")).unwrap();
    let mut steps = vec![
        wait_for("mcp", "New MCP server found in this project: proj"),
        keys("use", &["Up", "Up", "Enter"]),
        wait_for("composer", &composer()),
        sleep("settled", 500),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    let rows = (0..40)
        .map(|i| row(cap.screen("settled"), i))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rows.contains("Couldn't save this change to"), "{rows}");
    assert_eq!(project_starts(&ws), 0);
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_strict_config_skips_dialog_and_start() {
    let probe = Probe::new();
    let ws = project_workspace(&probe);
    probe.seed_profile(&[&ws]);
    let mut steps = vec![wait_for("composer", &composer()), sleep("settled", 1200)];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&["--strict-mcp-config"], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert!(cap
        .output_time_of("New MCP server found in this project", 0)
        .is_none());
    assert_eq!(project_starts(&ws), 0);
    assert!(!ws.join(".ryuzi/settings.local.json").exists());
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_two_servers_use_and_continue_in_order() {
    let probe = Probe::new();
    let ws = project_workspace_with(
        &probe,
        json!({
            "alpha": project_peer("alpha.jsonl"),
            "beta": project_peer("beta.jsonl")
        }),
    );
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        wait_for("alpha", "New MCP server found in this project: alpha"),
        keys("use-alpha", &["Up", "Up", "Enter"]),
        wait_for("beta", "New MCP server found in this project: beta"),
        keys("continue-beta", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("started", 1200),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert_eq!(starts_in(&ws, "alpha.jsonl"), 1);
    assert_eq!(starts_in(&ws, "beta.jsonl"), 0);
    assert_eq!(
        project_local_settings(&ws),
        "{\n  \"enabledMcpjsonServers\": [\n    \"alpha\"\n  ],\n  \
         \"disabledMcpjsonServers\": [\n    \"beta\"\n  ]\n}\n"
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn project_mcp_url_entry_is_skipped_without_dialog() {
    let probe = Probe::new();
    let ws = project_workspace_with(
        &probe,
        json!({
            "remote": {"type": "http", "url": "http://127.0.0.1:1/mcp"},
            "local": project_peer("peer.jsonl")
        }),
    );
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        wait_for("mcp", "New MCP server found in this project: local"),
        sleep("shown", 300),
        keys("reject", &["Enter"]),
        wait_for("composer", &composer()),
        sleep("settled", 300),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, (120, 40), &steps, &[]);
    assert_eq!(cap.exit_code(), 0);
    assert!(cap
        .output_time_of("New MCP server found in this project: remote", 0)
        .is_none());
    assert!(cap.screen("mcp")["rows"][2]
        .str()
        .contains("New MCP server found in this project: local"));
    assert_eq!(project_starts(&ws), 0);
}

#[test]
#[ignore = "pseudo-console lane"]
fn mcp_unsafe_title_description_input_and_result() {
    let cap = replay("unsafe");
    let question = (0..40)
        .map(|i| row(cap.screen("question"), i))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        question.contains(r"probe — unsafe\u{1b}[777m\u{9b}888m"),
        "{question}"
    );
    assert!(question.contains(r"│ unsafe\u{1b}[777m\u{9b}888m"));
    let result = (0..40)
        .map(|i| row(cap.screen("result"), i))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        result.contains(r"unsafe\u{1b}[777m\u{9b}888m") && result.contains("TAIL"),
        "{result}"
    );
    for label in [
        "submit", "call", "question", "decision", "result", "reply", "done",
    ] {
        let output = String::from_utf8_lossy(cap.raw_of(label));
        assert!(!output.contains("\x1b[777m") && !output.contains('\u{9b}'));
    }
}
