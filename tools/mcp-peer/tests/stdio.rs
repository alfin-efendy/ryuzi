//! The built peer over real pipes. The log goes to stderr; only the
//! faults-once test writes a file, under RYUZI_TEST_ROOT.

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-peer"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the peer starts");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn records(stderr: &[u8]) -> Vec<Value> {
    lines(stderr)
        .iter()
        .map(|l| serde_json::from_str(l).expect("a JSON log record"))
        .collect()
}

const INIT: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;

#[test]
fn a_session_is_answered_and_logged_until_end_of_input() {
    let input = format!(
        "{INIT}\n{}\n{}\r\n{}\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"text":"hi"}}}"#,
    );
    let output = run(&[], &input);
    assert_eq!(output.status.code(), Some(0));
    let out = lines(&output.stdout);
    assert_eq!(out.len(), 3);
    assert!(
        out[0].starts_with(r#"{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":"2025-11-25""#)
    );
    assert!(out[1].contains(r#""name":"echo""#));
    assert_eq!(
        out[2],
        r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"echo: hi"}]}}"#
    );
    let log = records(&output.stderr);
    let kinds: Vec<&str> = log.iter().map(|r| r["type"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        ["start", "in", "out", "in", "in", "out", "in", "out", "eof"]
    );
    assert_eq!(log[1]["line"], INIT);
    assert_eq!(log[1]["msg"]["method"], "initialize");
    assert_eq!(log[4]["crlf"], true);
    assert_eq!(log[1]["crlf"], false);
    assert!(log[0]["envNames"].as_array().is_some());
}

#[test]
fn the_exit_fault_ends_the_process_without_an_answer() {
    let input = format!(
        "{INIT}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"echo","arguments":{"text":"a"}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"text":"b"}}}"#,
    );
    let output = run(&["--fault", "1=exit"], &input);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(lines(&output.stdout).len(), 1);
    let log = records(&output.stderr);
    assert_eq!(log.last().unwrap()["type"], "exit");
    assert_eq!(log.last().unwrap()["code"], 3);
}

#[test]
fn a_line_that_is_not_json_is_logged_and_skipped() {
    let input = format!("{{oops\n{INIT}\n");
    let output = run(&[], &input);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(lines(&output.stdout).len(), 1);
    let log = records(&output.stderr);
    assert_eq!(log[1]["line"], "{oops");
    assert!(log[1]["parseError"].is_string());
    assert!(log[1].get("msg").is_none());
}

/// A new directory under RYUZI_TEST_ROOT. Fails rather than fall back to a
/// drive root or a directory under the account's home directory.
fn test_dir(name: &str) -> PathBuf {
    let root = PathBuf::from(
        env::var_os("RYUZI_TEST_ROOT").expect("RYUZI_TEST_ROOT must name the test directory"),
    );
    assert!(root.is_absolute(), "RYUZI_TEST_ROOT must be absolute");
    assert!(
        root.parent().is_some(),
        "RYUZI_TEST_ROOT must not be a drive root"
    );
    for home in ["USERPROFILE", "HOME"].iter().filter_map(env::var_os) {
        assert!(
            !root.starts_with(&home),
            "RYUZI_TEST_ROOT must not be under the home directory"
        );
    }
    let dir = root.join(format!("mcp-peer-{name}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn faults_once_applies_faults_in_the_first_process_only() {
    let dir = test_dir("faults-once");
    let marker = dir.join("marker");
    let marker = marker.to_str().unwrap();
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"echo","arguments":{"text":"a"}}}"#;
    let input = format!("{INIT}\n{call}\n");
    let args = ["--fault", "1=exit", "--faults-once", marker];
    let first = run(&args, &input);
    assert_eq!(first.status.code(), Some(3));
    assert_eq!(records(&first.stderr)[0]["faultsActive"], true);
    let second = run(&args, &input);
    assert_eq!(second.status.code(), Some(0));
    assert_eq!(records(&second.stderr)[0]["faultsActive"], false);
    assert!(lines(&second.stdout)[1].contains("echo: a"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bad_arguments_exit_2_with_usage() {
    let output = run(&["--fault", "1=crash"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage: mcp-peer"));
}
