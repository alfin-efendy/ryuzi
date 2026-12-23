//! McpTaskCheck in the shell (F12 R36), replayed against the comparator's recording
//! fixtures/background/bg-mcp-check-120x40.json: the comparator enables the tool only under a
//! vendor flag that defaults off, so its shell refuses a call of it and shows the refusal under no
//! tool row.

use super::*;
use crate::domain::action::Outcome;
use serde_json::Value;

#[test]
#[cfg(windows)]
fn the_shell_refuses_mcp_task_check_and_shows_the_recorded_rows() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/bg-mcp-check-120x40.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let turns = (case["queue"].as_array().unwrap().iter())
            .take(3)
            .map(|entry| match entry.get("queuedToolUse") {
                Some(call) => vec![tool_call(
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    call["input"].clone(),
                )],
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
        shell.prompt("Check the task.");

        let screen = shell.screen();
        let from = screen.iter().position(|row| row == "❯ Check the task.");
        let to = screen.iter().position(|row| row == "● Done.");
        let shown = &screen[from.unwrap()..=to.unwrap()];
        assert_eq!(serde_json::json!(shown), case["expect"]["rows"], "{name}");

        let requests = record.provider.requests();
        for request in &requests {
            assert!(!request.tools.iter().any(|tool| tool.name == "McpTaskCheck"));
        }
        // The recorded results of the search and of the check, word for word with their flags.
        let recorded = case["expect"]["requests"].as_array().unwrap().iter();
        let recorded = recorded.flat_map(|r| r["newToolResults"].as_array().unwrap());
        for want in recorded {
            let id = want["tool_use_id"].as_str().unwrap();
            let sent = requests
                .iter()
                .flat_map(|request| &request.messages)
                .find_map(|message| match message {
                    Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
                        Content::ToolResult(result) if result.tool_use_id == id => Some(result),
                        _ => None,
                    }),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: no result for {id}"));
            assert_eq!(sent.content, want["content"].as_str().unwrap(), "{name}");
            let flagged = want["is_error"].as_bool().unwrap_or(false);
            assert_eq!(sent.outcome == Outcome::NotRun, flagged, "{name} {id}");
        }
    }
}
