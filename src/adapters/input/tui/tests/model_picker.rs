//! Recorded picker input through the shell, with catalog IDs and Provider names (ADR 0001).
use super::*;
use crate::adapters::output::catalog::Effort;
use serde_json::{json, Value};

const IDS: [&str; 5] = ["example-model-primary", "two", "three", "four", "five"];

fn picker(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>, Saved) {
    picker_with_output(boot, 0)
}

fn picker_with_output(boot: &mut Boot, tokens: u64) -> (Shell<'_>, Arc<Recording>, Saved) {
    let mut provider = Recording::new("anthropic", "Anthropic", &IDS, Some(IDS[0]));
    provider.output_tokens = tokens;
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let (conversation, saves) = talk(chat);
    let mut config = json!({});
    for id in IDS {
        config["modelSettings"][format!("anthropic::{id}")] = json!({
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        });
    }
    let mut conversation = conversation.with_effort(Effort::from_settings(&config));
    if tokens > 0 {
        let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(|_| None, false));
        let actions = Actions::new(Policy::default(), read_places(), effects);
        conversation = conversation.with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    }
    (shell(boot, conversation), provider, saves)
}

fn fixture(name: &str) -> Value {
    let path = format!("fixtures/selection/model-picker-{name}-120x40.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

// The first ID has the recorded widest label's width. The Provider fits on one
// line, so the heading is one row lower and the effort and footer stay put.
fn check(shell: &Shell, active: usize, focus: usize, level: usize, expanded: bool) {
    let empty = &fixture("empty")["steps"][1]["rows"];
    let effort = &fixture("effort")["effortLevels"][level];
    let mut rows = vec![
        empty["26"]
            .as_str()
            .unwrap()
            .replace("{overlineFullWidth}", &"▔".repeat(WIDTH)),
        empty["27"].as_str().unwrap().into(),
        empty["28"].as_str().unwrap().into(),
        String::new(),
    ];
    let column = if active == 1 { 32 } else { 30 };
    for (i, id) in IDS.iter().enumerate() {
        let n = i + 1;
        let mark = if focus == n { "❯" } else { " " };
        let tick = if active == n { " ✔" } else { "" };
        let label = format!("  {mark} {n}. {id}{tick}");
        rows.push(format!("{label:column$}Anthropic"));
    }
    rows.push(String::new());
    rows.push(effort["row"].as_str().unwrap().into());
    if expanded {
        rows.push(effort["extraRow"].as_str().unwrap_or_default().into());
    }
    rows.push(String::new());
    rows.push(
        empty["39"]
            .as_str()
            .unwrap()
            .replace("s to use this session only · ", ""),
    );
    assert_eq!(shell.rows(HEIGHT - rows.len(), HEIGHT - 1), rows);
}

fn open(shell: &mut Shell) {
    let count = shell.transcript.len();
    let effects = shell.enter("/model");
    assert!(shell.conversation.modal());
    // As with typed commands, consecutive identical lines share a history entry.
    if matches!(shell.transcript.last(), Some(Entry::Submitted { line, .. }) if line == "/model") {
        assert!(effects.is_empty());
    } else {
        assert_eq!(effects, [Effect::History("/model".into())]);
    }
    assert_eq!(shell.transcript.len(), count);
    assert!(shell.composer.draft().is_empty());
}

#[test]
fn esc_returns_to_composer_after_help_model_and_effort() {
    let mut boot = Boot::default();
    let (mut shell, _, _) = picker(&mut boot);
    check_panel_footers(&mut shell, DEFAULT_FOOTER);
}

pub(super) fn check_panel_footers(shell: &mut Shell, composer_footer: &str) {
    // effort-command-120x40.json shows the level on the slider. Only Max has
    // the session-only Enter hint used for all levels here.
    let effort: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/selection/effort-command-120x40.json"
    ))
    .unwrap();
    for (command, title, footer) in [
        ("/help", "Help  General", "  ←/→ to switch · Esc to close"),
        (
            "/model",
            "Select model",
            "  ↑/↓ to navigate · Enter to save · Esc to cancel",
        ),
        (
            "/effort",
            effort["panel"]["rows"]["32"].as_str().unwrap(),
            effort["panel"]["atMax"]["39"].as_str().unwrap(),
        ),
    ] {
        shell.enter(command);
        let screen = shell.screen();
        assert!(shell.conversation.modal());
        assert!(screen.iter().any(|row| row.contains(title)), "{command}");
        assert_eq!(screen[39], footer, "{command}");
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
        assert_eq!(shell.screen()[39], composer_footer, "{command}");
        assert!(shell.composer.draft().is_empty());
        assert_eq!(shell.inverse(), [(37, 2)]);
    }
}

#[test]
fn empty_catalog_and_unlisted_effort_have_no_invented_values() {
    let mut boot = Boot::default();
    let (conversation, saves) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    open(&mut shell);
    assert!(shell.screen().contains(&"  No models listed.".into()));
    shell.key(Key::Enter);
    assert!(shell.conversation.modal());
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/model", "Kept no model selected"))
    );
    shell.enter("/login anthropic");
    open(&mut shell);
    let screen = shell.screen();
    assert!(!screen.iter().any(|line| line.contains("to adjust")));
    shell.key(Key::Right);
    assert_eq!(shell.screen(), screen);
    assert!(saved(&saves).is_empty());
}

#[test]
fn running_turn_keeps_the_existing_wait_receipt() {
    let (first, release) = anthropic().gated(&["Hi."]);
    let second = openai().shared();
    let mut chat = chat(&[first.shared(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("First prompt.");
    open(&mut shell);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model",
            "Kept model as anthropic-default · Run /model again once the reply ends"
        ))
    );
    assert!(saved(&saves).is_empty());
    assert!(second.requests().is_empty());
    drop(release);
    shell.wait(|shell| !shell.conversation.busy());
}

fn arrows(shell: &mut Shell, step: &Value) {
    for key in step["input"]["keys"].as_array().unwrap() {
        shell.key(match key.as_str().unwrap() {
            "Down" => Key::Down,
            "Up" => Key::Up,
            "Left" => Key::Left,
            "Right" => Key::Right,
            _ => unreachable!(),
        });
    }
}

#[test]
fn empty_wrap_cancel_choose_and_reopen() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker(&mut boot);
    let scratch = Scratch::new("model-picker");
    let path = scratch.0.join("session.jsonl");
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    open(&mut shell);
    check(&shell, 1, 1, 1, false);
    // The continuation in model-picker-empty, row 35, starts under the description.
    // Give our shorter description five cells to exercise the same break.
    let narrow = shell.screen_at(37, HEIGHT);
    assert!(narrow.windows(2).any(|pair| {
        pair[0] == "  ❯ 1. example-model-primary ✔  Anthr"
            && pair[1] == format!("{}opic", " ".repeat(32))
    }));
    for step in &fixture("empty")["steps"].as_array().unwrap()[2..8] {
        arrows(&mut shell, step);
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            1,
            false,
        );
    }
    assert!(!path.exists());
    shell.key(Key::Esc);
    let kept = "Kept model as example-model-primary";
    assert_eq!(shell.transcript, [result("/model", kept)]);
    assert!(saved(&saves).is_empty());
    open(&mut shell);
    arrows(&mut shell, &fixture("session-only")["steps"][1]);
    check(&shell, 1, 4, 1, false);
    for key in [
        Key::Char('s'),
        Key::Char('2'),
        Key::CtrlC,
        Key::Tab,
        Key::Home,
    ] {
        shell.key(key);
        check(&shell, 1, 4, 1, false);
    }
    shell.key(Key::Enter);
    let set = "Set model to four and saved as your default for new sessions";
    assert_eq!(shell.transcript.last(), Some(&result("/model", set)));
    assert_eq!(saved(&saves), ["anthropic::four"]);
    open(&mut shell);
    check(&shell, 4, 4, 1, false);
    assert!(provider.requests().is_empty());
    drop(shell);
    let (_, records) = Writer::open(path, &scratch.0, Entrypoint::Shell).unwrap();
    assert_eq!(
        records,
        [kept, set].map(|text| Record::Command {
            line: "/model".into(),
            result: vec![text.into()],
        })
    );
    assert!(journal::history(&records).is_empty());
}

#[test]
fn switch_digit_two_returns_to_the_active_model() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker_with_output(&mut boot, 5);
    shell.prompt("Reply with one line.");
    let before = shell.transcript.clone();
    open(&mut shell);
    switch_question(&mut shell);
    shell.key(Key::Char('2'));
    check(&shell, 1, 1, 1, false);
    assert_eq!(shell.transcript, before);
    assert!(saved(&saves).is_empty());
    assert_eq!(provider.requests().len(), 1);
}

// model-switch-confirmation-keys-120x40.json, cases[1]. Ryuzi's catalog IDs
// replace the labels and its default permission mode has no startup notice.
fn switch_question(shell: &mut Shell) {
    for key in [Key::Down, Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/selection/model-switch-confirmation-keys-120x40.json"
    ))
    .unwrap();
    let rows = shell.screen();
    for i in 30..40 {
        let expected = fixture["confirmationRows"][i.to_string()]
            .as_str()
            .unwrap_or_default()
            .replace("{overlineFullWidth}", &"▔".repeat(WIDTH))
            .replace("Sonnet 5.5", IDS[3]);
        assert_eq!(rows[i], expected);
    }
}

#[test]
fn switch_digit_one_applies_immediately() {
    let mut boot = Boot::default();
    let (mut shell, provider, saves) = picker_with_output(&mut boot, 5);
    shell.prompt("Reply with one line.");
    open(&mut shell);
    for cancel in [Key::Char('2'), Key::Enter, Key::Esc] {
        switch_question(&mut shell);
        if cancel == Key::Enter {
            shell.key(Key::Down);
        }
        shell.key(cancel);
        check(&shell, 1, 1, 1, false);
        assert!(saved(&saves).is_empty());
    }
    switch_question(&mut shell);
    shell.key(Key::Char('1'));
    let rows = shell.screen();
    assert_eq!(rows[2], model_row("four · API Usage Billing"));
    assert_eq!(rows[12], "❯ /model");
    assert_eq!(
        rows[13],
        "  ⎿ \u{a0}Set model to four and saved as your default for new sessions"
    );
    assert_eq!(rows[37], "❯\u{a0}");
    assert_eq!(rows[39], DEFAULT_FOOTER);
    assert_eq!(saved(&saves), ["anthropic::four"]);
    assert_eq!(provider.requests().len(), 1);
    shell.prompt("Second prompt.");
    assert_eq!(provider.requests()[1].model, "four");
}

#[test]
fn switch_digits_answer_provider_consent_without_sending() {
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.prompt("Original.");
    for digit in ['2', '1'] {
        open(&mut shell);
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(shell.screen()[36], "  ❯ 1. Yes, switch to openai-default");
        if digit == '1' {
            shell.key(Key::Down);
        }
        shell.key(Key::Char(digit));
        assert!(!shell.conversation.modal());
        assert!(second.requests().is_empty());
        if digit == '2' {
            assert_eq!(
                shell.transcript.last(),
                Some(&result("/model", "Kept model as anthropic-default"))
            );
            assert!(saved(&saves).is_empty());
        }
    }
    assert_eq!(saved(&saves), ["openai::openai-default"]);
    shell.prompt("Follow up.");
    assert_eq!(second.requests()[0].messages.len(), 3);
}

#[test]
fn populated_cancel_and_cold_choice() {
    let mut boot = Boot::default();
    let (mut shell, provider, _) = picker(&mut boot);
    shell.prompt("Reply with one line.");
    open(&mut shell);
    assert!(shell
        .screen()
        .contains(&"❯ Reply with one line.".to_owned()));
    check(&shell, 1, 1, 1, false);
    for step in &fixture("populated")["steps"].as_array().unwrap()[2..4] {
        arrows(&mut shell, step);
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            1,
            false,
        );
    }
    shell.key(Key::Esc);
    open(&mut shell);
    arrows(&mut shell, &fixture("cold-cache")["cases"][0]["steps"][3]);
    check(&shell, 1, 4, 1, false);
    shell.key(Key::Enter);
    assert_eq!(provider.requests().len(), 1);
    shell.prompt("Second prompt.");
    assert_eq!(provider.requests()[1].model, "four");
    assert_eq!(provider.requests()[1].messages.len(), 3);
}

#[test]
fn effort_clamps_discards_and_applies() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    open(&mut shell);
    let steps = &fixture("effort")["steps"];
    for (i, level) in [2, 3, 4, 4, 4, 3, 2, 1, 0, 0, 0].into_iter().enumerate() {
        arrows(&mut shell, &steps[i + 1]);
        check(&shell, 1, 1, level, i >= 2);
    }
    shell.key(Key::Esc);
    assert!(saved(&saves).is_empty());
    open(&mut shell);
    check(&shell, 1, 1, 1, false);
    arrows(&mut shell, &steps[14]);
    check(&shell, 1, 1, 2, false);
    shell.key(Key::Enter);
    assert!(shell.screen()[2].contains("with high effort"));
    open(&mut shell);
    check(&shell, 1, 1, 2, false);
    arrows(&mut shell, &fixture("session-only-effort")["steps"][4]);
    check(&shell, 1, 4, 2, false);
    arrows(&mut shell, &fixture("session-only-effort")["steps"][5]);
    check(&shell, 1, 4, 3, false);
    shell.key(Key::Char('s'));
    check(&shell, 1, 4, 3, false);
    shell.key(Key::Esc);
    assert_eq!(saved(&saves), ["anthropic::example-model-primary"]);
    assert!(shell.screen()[2].contains("with high effort"));
}

#[test]
fn effort_nondefault_follows_focus_and_reopens() {
    let mut boot = Boot::default();
    let (mut shell, _, saves) = picker(&mut boot);
    open(&mut shell);
    let steps = &fixture("effort-nondefault")["steps"];
    for (i, level) in [1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 3].into_iter().enumerate() {
        if i == 7 {
            for (key, focus) in steps[8]["input"]["keys"]
                .as_array()
                .unwrap()
                .iter()
                .zip([3, 2, 1, 2, 3, 4, 5, 4])
            {
                shell.key(if key == "Down" { Key::Down } else { Key::Up });
                check(&shell, 1, focus, 3, false);
            }
            continue;
        }
        let step = &steps[i + 1];
        arrows(&mut shell, step);
        check(
            &shell,
            1,
            step["focus"].as_u64().unwrap() as usize,
            level,
            i >= 8,
        );
    }
    shell.key(Key::Enter);
    assert_eq!(saved(&saves), ["anthropic::four"]);
    assert!(shell.screen()[2].contains("four with xhigh effort"));
    open(&mut shell);
    check(&shell, 4, 4, 3, false);
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/model", "Kept model as four"))
    );
}

#[test]
fn startup_notice_save_or_close() {
    let cases = fixture("save-during-startup-notice");
    for case in cases["cases"].as_array().unwrap() {
        let save = case["name"] == "save";
        let mut boot = Boot::default();
        let (mut shell, _, _) = picker(&mut boot);
        shell
            .composer
            .after_picker(shell.conversation.effort_notice());
        assert!(shell.screen()[35].ends_with("◐ medium · /effort"));
        open(&mut shell);
        shell.key(Key::Right);
        check(&shell, 1, 1, 2, false);
        shell.key(if save { Key::Enter } else { Key::Esc });
        if save {
            assert_eq!(shell.screen()[35], format!("{:>118}", "● high · /effort"));
            shell
                .composer
                .expire(Instant::now() + Duration::from_secs(11));
        }
        // Only save has settled rows. The close timeline records row 35 blank immediately.
        assert_eq!(shell.screen()[35], "");
    }
}

#[test]
fn consent_no_keeps_model_and_effort() {
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    chat.login("anthropic").unwrap();
    chat.login("openai").unwrap();
    let effort = Effort::from_settings(&json!({"modelSettings":{
        "openai::openai-default":{"effortLevels":["low","high"],"defaultEffort":"low"}
    }}));
    let (conversation, saves) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation.with_effort(effort.clone()));
    shell.prompt("Original.");
    for answer in [false, true] {
        open(&mut shell);
        for key in [Key::Down, Key::Down, Key::Right, Key::Enter] {
            shell.key(key);
        }
        let screen = shell.screen();
        assert!(screen.contains(&"  Switch model?".into()));
        assert_eq!(screen[36], "  ❯ 1. Yes, switch to openai-default");
        assert_eq!(screen[37], "    2. No, go back");
        assert!(saved(&saves).is_empty());
        assert_eq!(effort.selected("openai", "openai-default"), None);
        if !answer {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        assert!(second.requests().is_empty());
        if !answer {
            assert_eq!(
                shell.transcript.last(),
                Some(&result("/model", "Kept model as anthropic-default"))
            );
            assert!(saved(&saves).is_empty());
            assert_eq!(effort.selected("openai", "openai-default"), None);
            shell.prompt("Still here.");
            assert_eq!(first.requests().len(), 2);
        }
    }
    assert_eq!(saved(&saves), ["openai::openai-default"]);
    assert_eq!(
        effort.selected("openai", "openai-default").as_deref(),
        Some("high")
    );
}
