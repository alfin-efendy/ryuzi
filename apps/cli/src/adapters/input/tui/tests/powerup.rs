//! The recorded /powerup clock and the Active Model exception (D18).
use super::*;

#[test]
fn powerup_demo_cycles() {
    let fx: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/powerup-frames-120x40.json"
    ))
    .unwrap();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/powerup");
    assert!(shell.screen().contains(&"  Power-ups".into()));
    shell.key(Key::Enter);
    let tick = Duration::from_secs(3);
    let start = shell.conversation.deadline(Instant::now()).unwrap() - tick;
    // First observed tick in each lesson in cycles run 1. The clock continues on the list.
    for (demo, first) in fx["demos"]
        .as_array()
        .unwrap()
        .iter()
        .zip([2, 9, 15, 22, 29, 35, 42, 49, 56])
    {
        let lesson = demo["lesson"].as_str().unwrap();
        if lesson == "l09" {
            continue;
        }
        if lesson != "l01" {
            shell.key(Key::Down);
            if lesson == "l03" {
                shell.key(Key::Enter);
                let waiting = shell.conversation.panel(WIDTH).unwrap();
                shell.tick(start + tick * 9);
                assert_eq!(shell.conversation.panel(WIDTH).unwrap(), waiting);
                assert_eq!(shell.conversation.deadline(start + tick * 9), None);
                shell.key(Key::Esc);
                shell.key(Key::Down);
            }
            shell.key(Key::Enter);
        }
        for (i, frame) in demo["frames"].as_array().unwrap().iter().enumerate() {
            let at = start + tick * (first + i as u32);
            shell.tick(at);
            let rows = shell.conversation.panel(WIDTH).unwrap();
            let expected: Vec<_> = frame["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().replace("CLAUDE.md", "AGENTS.md"))
                .collect();
            assert!(
                rows.windows(5).any(|w| w == expected),
                "{lesson} frame {i}: {rows:?}"
            );
            assert_eq!(shell.conversation.deadline(at), Some(at + tick));
            shell.tick(at + tick - Duration::from_millis(1));
            assert_eq!(shell.conversation.panel(WIDTH).unwrap(), rows);
        }
        shell.key(Key::Esc);
    }
}

#[test]
fn powerup_names_only_models_from_the_provider_in_use() {
    for (provider, other) in [("anthropic", "openai"), ("openai", "anthropic")] {
        let mut boot = Boot::default();
        let mut chat = chat(&[anthropic().shared(), openai().shared()]);
        chat.login(provider).unwrap();
        let (conversation, _) = talk(chat);
        let mut shell = shell(&mut boot, conversation);
        shell.enter("/powerup");
        for _ in 0..8 {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        let screen = shell.screen().join("\n");
        assert!(screen.contains("Dial the model"), "{screen}");
        assert!(
            screen.contains(&format!("{provider}-default, {provider}-other")),
            "{screen}"
        );
        assert!(!screen.contains(&format!("{other}-other")));
        assert!(!screen.contains("Fable") && !screen.contains("/fast"));
    }
}

/// chunk-3vk0yzws.js `It`: the title column is as wide as the widest title, then a margin of
/// `Ro` = 3 cells. The widest visible titles ("Automate your workflow", "Teach Ryuzi your rules")
/// take 22 cells after the six cells of focus and mark, so each hint starts at column 31.
#[test]
fn powerup_hints_start_three_cells_after_the_widest_visible_title() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/powerup");
    let rows = shell.conversation.panel(WIDTH).unwrap();
    for hint in [
        "@ files, line refs",
        "AGENTS.md, /memory",
        "/model, /effort",
    ] {
        let row = rows.iter().find(|row| row.ends_with(hint)).unwrap();
        assert_eq!(row.chars().count() - hint.chars().count(), 31, "{row}");
    }
}

/// chunk-s7715qhf.js `_7n`: a lesson whose id is unlocked takes the subtitle "done".
#[test]
fn powerup_a_finished_lesson_shows_done_under_its_title() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/powerup");
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let open = shell.conversation.panel(WIDTH).unwrap();
    assert_eq!(open[1..3], ["  Undo anything", ""]);
    shell.key(Key::Enter);
    shell.key(Key::Enter);
    let again = shell.conversation.panel(WIDTH).unwrap();
    assert_eq!(again[1..4], ["  Undo anything", "  done", ""]);
}

/// powerup-120x40.json, b-banner: the offer is one hidden notice under the header, shown in the
/// detailed transcript after a blank row, and hidden again by the second Ctrl+O. Ryuzi has no
/// notice about an auto permission mode above it, so its rows are those of the recording less four.
#[test]
fn powerup_banner_is_a_hidden_notice_until_ctrl_o() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[]));
    let mut shell = shell(&mut boot, conversation.with_powerup_banner(true));
    let screen = shell.screen();
    assert_eq!(screen[4], "");
    assert_eq!(screen[5], "  1 more notice hidden (ctrl+o to expand)");
    assert!(screen[6..36].iter().all(String::is_empty), "{screen:?}");
    shell.key(Key::CtrlO);
    let detailed = shell.screen();
    assert_eq!(detailed[5], "");
    assert_eq!(
        detailed[6],
        "  New here? Type /powerup for a 5-minute tour — modes, undo, @-mentions, and how to teach Ryuzi your rules."
    );
    assert!(detailed[7..38].iter().all(String::is_empty), "{detailed:?}");
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen(), screen);
}
