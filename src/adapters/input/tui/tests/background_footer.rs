use super::*;
use serde_json::Value;

const ONE: &str = include_str!("../../../../../fixtures/background/shell-turn-footer-120x40.json");
const TWO: &str = include_str!("../../../../../fixtures/background/two-shells-120x40.json");
const CONTROL: &str =
    include_str!("../../../../../fixtures/authorization/bash-process-control-120x40.json");

fn started(boot: &mut Boot, count: usize) -> (Shell<'_>, ToolRecord, Sender<()>) {
    let replies = vec![background_calls(count), text("Started.")];
    let (provider, release) = anthropic().turns(replies).gated(&["Done."]);
    let (mut shell, record) = tool_shell_with(
        boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    assert_eq!(record.ran().len(), count);
    (shell, record, release)
}

// Down cannot focus tasks and Enter cannot open them. Omit just those hints and
// the timed agents cell, keeping the rest of the recorded composer row intact.
fn footer(fixture: &str, step: usize) -> String {
    let case: Value = serde_json::from_str(fixture).unwrap();
    let steps = case.get("steps").unwrap_or(&case["launches"][0]["steps"]);
    steps[step]["rows"]["39"]
        .as_str()
        .unwrap()
        .replace(" · ← for agents", "")
        .trim_end_matches(" · ↓ to manage")
        .trim_end_matches(" · enter to view tasks")
        .to_owned()
}

#[test]
fn one_idle() {
    let mut boot = Boot::default();
    let (shell, _, _) = started(&mut boot, 1);
    assert_eq!(shell.screen()[39], footer(ONE, 0));
}

#[test]
fn one_shell_after_help_model_and_effort() {
    use crate::adapters::output::catalog::Effort;
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    let config = serde_json::json!({"modelSettings": {"anthropic::anthropic-default": {
        "effortLevels": ["low", "medium", "high"], "defaultEffort": "medium"
    }}});
    let effort = Effort::from_settings(&config);
    shell.conversation = shell.conversation.with_effort(effort);
    let row = footer(ONE, 0);
    assert_eq!(shell.screen()[39], row);
    model_picker::check_panel_footers(&mut shell, &row);
}

#[test]
fn running_turn() {
    let mut boot = Boot::default();
    let (mut shell, record, _release) = started(&mut boot, 1);
    shell.enter("Wait for second turn.");
    shell.wait(|_| record.provider.requests().len() == 3);
    assert!(shell.conversation.turn_running());
    assert_eq!(shell.screen()[39], footer(ONE, 1));
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    assert_eq!(shell.composer.draft().text(), "Wait for second turn.");
    assert_eq!(shell.screen()[39], footer(ONE, 2));
}

#[test]
fn idle_draft() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, 1);
    for c in "abc".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(shell.screen()[39], footer(ONE, 2));
}

#[test]
fn running_draft() {
    // shell-turn-footer coverage leaves this combination unmeasured.
    let mut boot = Boot::default();
    let (mut shell, _, _release) = started(&mut boot, 1);
    shell.enter("Wait for second turn.");
    shell.key(Key::Char('a'));
    assert!(shell.conversation.turn_running());
    assert_eq!(shell.screen()[39], "  ⏸ manual mode on");
}

#[test]
fn two_idle() {
    let mut boot = Boot::default();
    let (shell, _, _) = started(&mut boot, 2);
    assert_eq!(shell.screen()[39], footer(TWO, 0));
}

fn after_keys(count: usize, keys: &[Key]) -> String {
    let mut boot = Boot::default();
    let (mut shell, _, _) = started(&mut boot, count);
    for &key in keys {
        shell.key(key);
    }
    assert!(!shell.conversation.modal());
    let row = shell.screen()[39].clone();
    shell.key(Key::Char('x'));
    assert_eq!(shell.composer.draft().text(), "x");
    row
}

#[test]
fn one_down() {
    assert_eq!(after_keys(1, &[Key::Down]), footer(CONTROL, 2));
}

#[test]
fn two_down() {
    assert_eq!(after_keys(2, &[Key::Down]), footer(TWO, 1));
}

// CONTROL step 3 and TWO's open-list are unreachable. The composer stays visible.
#[test]
fn one_enter() {
    assert_eq!(after_keys(1, &[Key::Down, Key::Enter]), footer(ONE, 0));
}

#[test]
fn two_enter() {
    assert_eq!(after_keys(2, &[Key::Down, Key::Enter]), footer(TWO, 0));
}

#[test]
fn one_escape() {
    assert_eq!(
        after_keys(1, &[Key::Down, Key::Enter, Key::Esc]),
        footer(CONTROL, 4)
    );
}

#[test]
fn two_escape() {
    assert_eq!(
        after_keys(2, &[Key::Down, Key::Enter, Key::Esc]),
        footer(TWO, 6)
    );
}

#[test]
fn completed() {
    // background/shell-completion and shell-output both point to this step.
    let cycle =
        include_str!("../../../../../fixtures/authorization/mode-cycle-no-auto-120x40.json");
    let mut boot = Boot::default();
    let (mut shell, record, _) = started(&mut boot, 1);
    record.end_task(TASK, 0);
    shell.tick(Instant::now());
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[39], footer(cycle, 7));
}
