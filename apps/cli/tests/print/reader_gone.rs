//! Comparator 2.1.337, pipe cases tool, resume, between, eof and bash. Closing the
//! reader is distinct from interrupting the Turn, including its tool rounds.

use super::mock_session::{provider, workspace};
use super::{
    journal_summaries, log_requests, print_command, wait_for_mock_request, FreshDirs, MockProvider,
};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::stdin_for;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};

fn launch(dirs: &FreshDirs, mock: &MockProvider, args: &[&str]) -> Child {
    let argv = ["-p", "--output-format", "stream-json", "--verbose"]
        .into_iter()
        .chain(args.iter().copied())
        .map(String::from)
        .collect::<Vec<_>>();
    print_command(dirs, &argv, mock)
        .envs(dirs.git_guard())
        .stdin(match args.contains(&"--input-format") {
            true => Stdio::piped(),
            false => stdin_for(b""),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn finish(child: Child) {
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn search() -> String {
    tool_use_script(
        "msg_search",
        "toolu_search",
        "ToolSearch",
        r#"{"query":"select:Read"}"#,
    )
}

#[test]
fn reader_gone_keeps_the_tool_round_and_the_resumed_turn() {
    let dirs = FreshDirs::new();
    // Keep the same Provider address across --resume (ADR 0075).
    let queue = [
        search(),
        text_script("msg_one", "ONE-END"),
        text_script("msg_two", "TWO-END"),
    ];
    let mock = provider(&dirs, &["--manual-ticks"], &queue);
    let mut child = launch(&dirs, &mock, &["Search for Read."]);
    wait_for_mock_request(&mock, 1, "tool");
    let mut init = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut init)
        .unwrap();
    let init: Value = serde_json::from_str(&init).unwrap();
    assert_eq!(init["subtype"], "init");
    assert!(child.try_wait().unwrap().is_none());
    mock.tick(12); // Six events each for the tool call and its follow-up.
    finish(child);
    assert_eq!(log_requests(&mock.log()), 2);
    assert_eq!(
        journal_summaries(&dirs).last().unwrap(),
        "assistant: ONE-END"
    );

    let id = init["session_id"].as_str().unwrap();
    let mut child = launch(&dirs, &mock, &["Continue.", "--resume", id]);
    wait_for_mock_request(&mock, 3, "resume");
    drop(child.stdout.take());
    mock.tick(30);
    finish(child);
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
    assert!(requests[1]["bodyUtf8"]
        .str()
        .contains(r#""tool_use_id":"toolu_search""#));
    assert!(requests[2]["bodyUtf8"].str().contains("ONE-END"));
    assert_eq!(
        journal_summaries(&dirs).last().unwrap(),
        "assistant: TWO-END"
    );
}

fn submit(child: &mut Child, text: &str) {
    let user = json!({"type":"user","message":{"role":"user","content":text}});
    writeln!(child.stdin.as_mut().unwrap(), "{user}").unwrap();
}

#[test]
fn reader_gone_between_turns_still_accepts_the_next_user_record() {
    let dirs = FreshDirs::new();
    let queue = [
        search(),
        text_script("msg_one", "ONE-END"),
        text_script("msg_two", "TWO-END"),
    ];
    let mock = provider(&dirs, &[], &queue);
    let mut child = launch(&dirs, &mock, &["--input-format", "stream-json"]);
    submit(&mut child, "Search for Read.");
    let reader = BufReader::new(child.stdout.take().unwrap());
    assert!(reader.lines().any(|line| {
        let record: Value = serde_json::from_str(&line.unwrap()).unwrap();
        record["type"] == "result" && record["result"] == "ONE-END"
    }));
    submit(&mut child, "Continue.");
    drop(child.stdin.take());
    finish(child);
    assert_eq!(mock.finish().len(), 3);
    assert_eq!(
        journal_summaries(&dirs).last().unwrap(),
        "assistant: TWO-END"
    );
}

#[test]
fn stdin_eof_during_a_held_turn_still_delivers_the_result() {
    let dirs = FreshDirs::new();
    let mock = provider(&dirs, &["--manual-ticks", "--reply", "ONE-END"], &[]);
    let mut child = launch(&dirs, &mock, &["--input-format", "stream-json"]);
    submit(&mut child, "Reply once.");
    wait_for_mock_request(&mock, 1, "stdin EOF");
    drop(child.stdin.take());
    mock.tick(30);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let result: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(result["result"], "ONE-END");
    assert_eq!(mock.finish().len(), 1);
}

#[test]
fn reader_gone_still_waits_for_background_bash_and_records_its_notification() {
    let dirs = workspace(json!({"allow":["Bash"]}));
    let input = json!({
        "command":"sleep 9; echo finished > marker",
        "description":"Sleep briefly",
        "run_in_background":true
    });
    let queue = [
        tool_use_script("msg_bg", "toolu_bg", "Bash", &input.to_string()),
        text_script("msg_one", "ONE-END"),
        text_script("msg_notify", "NOTIFIED"),
    ];
    let mock = provider(&dirs, &["--manual-ticks"], &queue);
    let mut child = launch(&dirs, &mock, &["Run a background command."]);
    mock.tick(6);
    wait_for_mock_request(&mock, 2, "background Bash");
    drop(child.stdout.take());
    mock.tick(30);
    finish(child);
    assert!(dirs.workspace.join("marker").exists());
    assert_eq!(mock.finish().len(), 3);
    assert_eq!(
        journal_summaries(&dirs).last().unwrap(),
        "assistant: NOTIFIED"
    );
}
