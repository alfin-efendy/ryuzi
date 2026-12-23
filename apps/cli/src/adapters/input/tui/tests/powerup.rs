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

/// The comparator's order of the information notices (chunk-95501bc6.js, `nM` and `KO`): the
/// company announcement, the Model's origin, the tmux session, then the offer of the lessons. The
/// ones without a place are counted, and the detailed transcript shows them in that order.
#[test]
fn tmux_notice_ranks_between_the_models_origin_and_the_powerup_banner() {
    const TMUX: &str = "tmux session: c12tmux · detach with C-b d";
    let launch = || {
        let mut chat = chat(&[listing_haiku_and_sonnet().shared()]);
        chat.login("anthropic").unwrap();
        chat.choose("claude-haiku-4-5").unwrap();
        talk(chat).0.with_powerup_banner(true).with_tmux(|name| {
            let value = match name {
                "RYUZI_TMUX_SESSION" => "c12tmux",
                "RYUZI_TMUX_PREFIX" => "C-b",
                _ => return None,
            };
            Some(value.to_owned())
        })
    };
    let mut boot = Boot::default();
    let screen = shell(&mut boot, launch()).screen();
    assert_eq!(screen[5], format!("▎ {TMUX}"));
    assert_eq!(screen[6], "  1 more notice hidden (ctrl+o to expand)");
    let announcement = "Ship on Friday.".to_owned();
    for (behind, holder) in [
        (
            launch().with_announcement(&[announcement]),
            "▎ Ship on Friday.",
        ),
        (
            launch().with_origin("settings.json"),
            "▎ Using claude-haiku-4-5 (from settings.json) · /model",
        ),
    ] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, behind);
        let folded = shell.screen();
        assert_eq!(folded[5], holder);
        assert_eq!(folded[6], "  2 more notices hidden (ctrl+o to expand)");
        shell.key(Key::CtrlO);
        let detailed = shell.screen();
        assert_eq!(detailed[6..8], ["".to_owned(), format!("  {TMUX}")]);
        assert_eq!(detailed[8], "");
        assert!(detailed[9].starts_with("  New here? Type /powerup"));
    }
}

/// The profile of list-bindings-120x40.json named `name`, as the shell reads it.
fn bound_shell<'a>(boot: &'a mut Boot, name: &str) -> (Shell<'a>, Scratch) {
    let fx: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/list-bindings-120x40.json"
    ))
    .unwrap();
    let dir = Scratch::new(&format!("powerup-bindings-{name}"));
    let path = dir.0.join("keybindings.json");
    std::fs::write(&path, fx["profiles"][name].to_string()).unwrap();
    let (conversation, _) = talk(chat(&[]));
    let mut shell = shell(boot, conversation);
    shell.composer.keybindings = Some(keybindings::file::Profile::open(path));
    (shell, dir)
}

/// The panel's row that holds `words`.
fn panel_row(shell: &Shell, words: &str) -> String {
    let rows = shell.conversation.panel(WIDTH).unwrap();
    rows.into_iter().find(|row| row.contains(words)).unwrap()
}

/// list-bindings-120x40.json, offer-select and powerup: the select profile's keys move, a chord
/// views and the hint names them; the unbound Down does nothing.
#[test]
fn powerup_list_reads_the_select_profile() {
    let mut boot = Boot::default();
    let (mut shell, _dir) = bound_shell(&mut boot, "select");
    shell.enter("/powerup");
    assert_eq!(
        panel_row(&shell, "to navigate"),
        "  ctrl+n/p to navigate · ctrl+k ctrl+e to view · Esc to close"
    );
    shell.key(Key::Down);
    assert!(panel_row(&shell, "❯").contains("Talk"));
    shell.key(Key::CtrlP);
    assert!(panel_row(&shell, "❯").contains("Steer"));
    shell.key(Key::CtrlN);
    assert!(panel_row(&shell, "❯").contains("Talk"));
    // The last key at the three-second deadline no longer completes select:accept.
    let start = Instant::now();
    let press = |shell: &mut Shell, key, ms| {
        shell.input(
            Input::Key(key),
            start + Duration::from_millis(ms),
            WIDTH,
            HEIGHT,
        )
    };
    press(&mut shell, Key::CtrlK, 0);
    press(&mut shell, Key::CtrlE, 3000);
    assert!(panel_row(&shell, "❯").contains("Talk"));
    press(&mut shell, Key::CtrlK, 3001);
    assert!(panel_row(&shell, "❯").contains("Talk"));
    // The shell polls between the chord's keys: the open panel keeps it waiting.
    shell.tick(start + Duration::from_millis(6000));
    press(&mut shell, Key::CtrlE, 6000);
    assert_eq!(
        panel_row(&shell, "to go back"),
        "  Enter to mark done · Esc to go back"
    );
    press(&mut shell, Key::Esc, 6001);
    press(&mut shell, Key::Esc, 6002);
    assert!(shell.conversation.panel(WIDTH).is_none());
}

/// list-bindings-120x40.json, powerup-confirm: Esc is the dialog's confirm:no, unbound here; Ctrl+U
/// closes and goes back, and a chord marks a lesson done.
#[test]
fn powerup_list_reads_the_confirmation_profile() {
    let mut boot = Boot::default();
    let (mut shell, _dir) = bound_shell(&mut boot, "confirm");
    shell.enter("/powerup");
    assert_eq!(
        panel_row(&shell, "to navigate"),
        "  ↑/↓ to navigate · Enter to view · ctrl+u to close"
    );
    shell.key(Key::Esc);
    shell.key(Key::CtrlE);
    shell.key(Key::Enter);
    assert_eq!(
        panel_row(&shell, "to go back"),
        "  ctrl+k ctrl+e to mark done · ctrl+u to go back"
    );
    shell.key(Key::Esc);
    shell.key(Key::CtrlU);
    assert!(panel_row(&shell, "❯").contains("Talk"));
    shell.key(Key::CtrlU);
    assert!(shell.conversation.panel(WIDTH).is_none());
}
