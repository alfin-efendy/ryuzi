//! McpTaskCheck in the shell (F12 R36), replayed against the comparator's recording
//! fixtures/background/bg-mcp-check-120x40.json: the comparator enables the tool only under a
//! vendor flag that defaults off, so its shell refuses a call of it and shows the refusal under no
//! tool row.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use crate::domain::action::Outcome;
#[cfg(windows)]
use ratatui::buffer::Buffer;
#[cfg(windows)]
use ratatui::layout::Rect;
#[cfg(windows)]
use ratatui::style::Color;
#[cfg(windows)]
use ratatui::widgets::Widget;
#[cfg(windows)]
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

/// The refusal's '⎿' has the secondary colour, as every result's has.
#[test]
#[cfg(windows)]
fn the_refusals_result_mark_has_the_secondary_colour() {
    let check = tool_call(
        "check",
        "McpTaskCheck",
        serde_json::json!({"task_id": "kzzzzzzzz"}),
    );
    let mut boot = Boot::default();
    let turns = vec![vec![check], text("Done.")];
    let (mut shell, _) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
    );
    shell.conversation = shell.conversation.with_theme(theme::Theme::true_colour());
    shell.prompt("Check the task.");

    let screen = shell.screen();
    let row = screen
        .iter()
        .position(|row| row.starts_with("  ⎿"))
        .unwrap();
    let (_, frame) = shell.frame(None, 120, 40);
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    assert_eq!(buf[(2, row as u16)].symbol(), "⎿");
    assert_eq!(buf[(2, row as u16)].fg, Color::Rgb(0x99, 0x99, 0x99));
}
