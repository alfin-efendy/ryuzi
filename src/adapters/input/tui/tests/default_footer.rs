use super::*;
use serde_json::Value;

fn idle() -> String {
    let mut boot = Boot::default();
    let shell = shell(&mut boot, talk(chat(&[])).0);
    shell.screen()[39].clone()
}

#[test]
fn after_the_cycle() {
    let cycle: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/mode-cycle-no-auto-120x40.json"
    ))
    .unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    for step in [1, 2, 7] {
        shell.key(Key::BackTab);
        let row = cycle["steps"][step]["rows"]["39"].as_str().unwrap();
        assert_eq!(shell.screen()[39], row.trim_end_matches("{agentsSuffix}"));
    }
}

#[test]
fn user_default() {
    let settings: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/settings/permission-default-mode-and-bypass-120x40.json"
    ))
    .unwrap();
    let row = settings["screens"]["userDefault"]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row.trim_end_matches("{agentsSuffix}"), idle());
}

#[test]
fn local_model() {
    let model: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/terminal/model-origin-display.json"
    ))
    .unwrap();
    let row = model["cases"][0]["composer"]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row.trim_end_matches(" · ← for agents"), idle());
}

fn turn_keys() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/turn-keys-120x40.json"
    ))
    .unwrap()
}

#[test]
fn with_text() {
    let ask: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/settings/webfetch-read-ask-prompt-120x40.json"
    ))
    .unwrap();
    // k-early-1 after cancellation records the literal row described by composerFooter.
    let keys = turn_keys();
    let row = keys["cases"][6]["steps"][1]["rows"]["39"].as_str().unwrap();
    assert!(ask["expected"]["composerFooter"]
        .as_str()
        .unwrap()
        .contains(&format!("'{row}' while the draft holds text")));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.key(Key::Char('1'));
    assert_eq!(shell.screen()[39], row);
}

#[test]
fn typed_resume_id_stays_in_the_draft() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell
        .composer
        .post_effort(Some("◐ medium · /effort".into()));
    let line = "/resume 3b9c2f4e-5619-4000-8000-123456789abc";
    // Only bare /resume dispatches the picker. With an ID the draft stays put.
    assert!(shell.enter(line).is_empty());
    assert_eq!(shell.composer.draft().text(), line);
    let keys = turn_keys();
    let draft = &keys["cases"][6]["held"]["39"];
    assert_eq!(draft, &shell.screen()[39]);
    assert!(shell.screen()[35].ends_with("◐ medium · /effort"));
    shell
        .composer
        .expire(Instant::now() + Duration::from_secs(10));
    assert_eq!(shell.screen()[35], "");
    assert_eq!(draft, &shell.screen()[39]);
}

#[test]
fn during_turn() {
    let keys = turn_keys();
    let (provider, _release) = anthropic().gated(&["Done."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[provider.shared()])).0);
    shell.login_recording("anthropic");
    shell.enter("Do it.");
    assert!(shell.conversation.turn_running());
    let empty = keys["cases"][7]["held"]["39"].as_str().unwrap();
    assert_eq!(
        shell.screen()[39],
        empty.trim_end_matches(" · ← for agents")
    );
    shell.key(Key::Char('1'));
    assert_eq!(keys["cases"][6]["held"]["39"], shell.screen()[39]);
}

#[test]
fn narrow() {
    let wrap: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/authorization/prompt-choice-wrap-120x40-80x24.json"
    ))
    .unwrap();
    let row = &wrap["cases"][9]["rows"]["after Esc"]["23"];
    let mut boot = Boot::default();
    let shell = shell(&mut boot, talk(chat(&[])).0);
    assert_eq!(row, &shell.screen_at(80, 24)[23]);
    // Not measured at 60x20 or below. Use the usual footer clipping.
    assert_eq!(row, &shell.screen_at(60, 20)[19]);
    assert_eq!(shell.screen_at(17, 20)[19], "  ⏸ manual mode o");
    let (_, frame) = shell.frame(None, 17, 20);
    assert_eq!(
        view::classic_frame(17, 20, &frame).last().unwrap(),
        "  ⏸ manual mode o"
    );
}
