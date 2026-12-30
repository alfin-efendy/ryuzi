use super::*;
use serde_json::Value;

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/settings/hooks-and-mcp-before-trust-120x40-and-print.json"
    ))
    .unwrap()
}

fn expected_rows(screen: &Value) -> Vec<(usize, String)> {
    screen["rows"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(row, text)| {
            (
                row.parse().unwrap(),
                text.as_str()
                    .unwrap()
                    .replace("{boxRule}", &"─".repeat(WIDTH)),
            )
        })
        .collect()
}

fn assert_rows(dialog: &Dialog, focus: usize, screen: &Value) {
    let rows = dialog.rows(WIDTH, focus, false);
    for (index, want) in expected_rows(screen) {
        assert_eq!(rows[index], want, "row {index}");
    }
}

#[test]
fn the_project_mcp_dialog_starts_on_continue_and_draws_the_recorded_rows() {
    let fixture = recording();
    let dialog = Dialog::ProjectMcp("proj");
    assert_eq!(dialog.first_focus(), 2);
    assert_eq!(dialog.choices(), 3);
    assert_rows(&dialog, 2, &fixture["screens"]["mcpDialog"]);
    assert_rows(&dialog, 0, &fixture["screens"]["mcpUseFocused"]);
    assert_rows(&dialog, 1, &fixture["screens"]["mcpUseAllFocused"]);
}

#[test]
fn the_project_mcp_dialog_wraps_with_arrows_and_enter_confirms_the_focus() {
    let dialog = Dialog::ProjectMcp("proj");
    let mut focus = dialog.first_focus();
    let mut console = super::super::terminal::scripted("");
    assert!(dialog_key(&dialog, Key::Up, &mut focus, &mut console).is_none());
    assert_eq!(focus, 1);
    assert!(dialog_key(&dialog, Key::Up, &mut focus, &mut console).is_none());
    assert_eq!(focus, 0);
    assert!(dialog_key(&dialog, Key::Up, &mut focus, &mut console).is_none());
    assert_eq!(focus, 2);
    assert!(dialog_key(&dialog, Key::Down, &mut focus, &mut console).is_none());
    assert_eq!(focus, 0);
    assert!(matches!(
        dialog_key(&dialog, Key::Enter, &mut focus, &mut console),
        Some(super::super::Answer::Mcp(settings::McpChoice::Use))
    ));
    focus = 1;
    assert!(matches!(
        dialog_key(&dialog, Key::Enter, &mut focus, &mut console),
        Some(super::super::Answer::Mcp(settings::McpChoice::UseAll))
    ));
    focus = 2;
    assert!(matches!(
        dialog_key(&dialog, Key::Enter, &mut focus, &mut console),
        Some(super::super::Answer::Mcp(settings::McpChoice::Continue))
    ));
    assert!(matches!(
        dialog_key(&dialog, Key::Esc, &mut focus, &mut console),
        Some(super::super::Answer::Mcp(settings::McpChoice::Continue))
    ));
    assert!(dialog_key(&dialog, Key::CtrlC, &mut focus, &mut console).is_none());
    assert!(matches!(
        dialog_key(&dialog, Key::CtrlC, &mut focus, &mut console),
        Some(super::super::Answer::Erase(_))
    ));
}
