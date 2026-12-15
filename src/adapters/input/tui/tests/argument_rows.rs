//! The `/effort` argument rows follow the Active Model's levels.
use super::*;
use crate::adapters::output::catalog::Effort;
use serde_json::json;

fn model_shell<'a>(boot: &'a mut Boot, levels: &[&str], logged_in: bool) -> Shell<'a> {
    let mut chat = chat(&[anthropic().shared()]);
    if logged_in {
        chat.login("anthropic").unwrap();
    }
    let conversation = talk(chat).0;
    let conversation = match logged_in {
        true => {
            let config = json!({"modelSettings": {
                "anthropic::anthropic-default": {"effortLevels": levels}
            }});
            conversation.with_effort(Effort::from_settings(&config))
        }
        false => conversation,
    };
    shell(boot, conversation)
}

fn type_keys(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

fn labels(shell: &Shell) -> Option<Vec<String>> {
    match shell.composer.menu()? {
        Menu::Commands {
            items, selected, ..
        } => {
            assert_eq!(selected, None);
            Some(items.into_iter().map(|item| item.label).collect())
        }
        other => panic!("unexpected menu: {other:?}"),
    }
}

#[test]
fn effort_argument_rows_show_the_active_models_recorded_levels() {
    let mut boot = Boot::default();
    let mut shell = model_shell(&mut boot, &["max", "xhigh", "high", "medium", "low"], true);
    type_keys(&mut shell, "/effort ");
    assert_eq!(
        labels(&shell),
        Some(
            ["low", "medium", "high", "xhigh"]
                .map(String::from)
                .to_vec()
        )
    );
}

#[test]
fn effort_argument_rows_omit_a_level_the_active_model_lacks() {
    let mut boot = Boot::default();
    let mut shell = model_shell(&mut boot, &["max", "high", "medium", "low"], true);
    type_keys(&mut shell, "/effort ");
    assert_eq!(
        labels(&shell),
        Some(["low", "medium", "high"].map(String::from).to_vec())
    );
    type_keys(&mut shell, "x");
    assert_eq!(labels(&shell), None);
}

#[test]
fn effort_argument_rows_are_absent_without_levels_or_a_model() {
    let mut boot = Boot::default();
    let mut shell = model_shell(&mut boot, &[], true);
    type_keys(&mut shell, "/effort ");
    assert_eq!(labels(&shell), None);

    let mut boot = Boot::default();
    let mut shell = model_shell(&mut boot, &[], false);
    type_keys(&mut shell, "/effort ");
    assert_eq!(labels(&shell), None);
}

/// Draws the fullscreen frame through the shell's own draw path.
fn drawn(shell: &mut Shell, width: usize, height: usize) -> Vec<String> {
    let backend = TestBackend::new(width as u16, height as u16);
    let mut drawing = Drawing {
        screen: Screen::Fullscreen(Box::new(Terminal::new(backend).unwrap())),
        message: None,
        shown: None,
        printed: 0,
    };
    let size = (width, height);
    shell
        .draw_with(&mut drawing, || Ok(size), |_, _, _| Ok(()))
        .unwrap();
    let Screen::Fullscreen(terminal) = &drawing.screen else {
        unreachable!()
    };
    let buffer = terminal.backend().buffer();
    (0..height as u16)
        .map(|y| {
            (0..width as u16)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_owned()
        })
        .collect()
}

/// Draws the classic renderer's frame through the shell's own draw path.
fn classic_drawn(shell: &mut Shell, width: usize, height: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut drawing: Drawing<TestBackend> = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
        printed: 0,
    };
    let size = (width, height);
    shell
        .draw_with(
            &mut drawing,
            || Ok(size),
            |_, _, rewritten| {
                rows = rewritten.to_vec();
                Ok(())
            },
        )
        .unwrap();
    rows
}

/// Draws either renderer's frame through the shell's own draw path or classic frame.
fn frame_rows(shell: &mut Shell, classic: bool) -> Vec<String> {
    if classic {
        shell.sync_effort_levels();
        let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
        view::classic_frame(WIDTH, HEIGHT, &frame)
    } else {
        drawn(shell, WIDTH, HEIGHT)
    }
}

fn shared_model_shell<'a>(boot: &'a mut Boot, levels: &[&str]) -> (Shell<'a>, Effort) {
    let mut chat = chat(&[anthropic().shared()]);
    chat.login("anthropic").unwrap();
    let config = json!({"modelSettings": {
        "anthropic::anthropic-default": {"effortLevels": levels}
    }});
    let effort = Effort::from_settings(&config);
    let conversation = talk(chat).0.with_effort(effort.clone());
    (shell(boot, conversation), effort)
}

/// Simulates a late listing arriving in the shared Effort state.
fn list_levels(effort: &Effort, levels: &[&str]) {
    let mut listing = effort.levels("anthropic", "anthropic-default");
    listing.choices = levels.iter().map(|level| (*level).to_owned()).collect();
    effort.refresh(
        "anthropic",
        std::iter::once(("anthropic-default".to_owned(), listing)).collect(),
    );
}

fn has_effort_rows(rows: &[String]) -> bool {
    [
        "Quick, straightforward",
        "Balanced approach",
        "Comprehensive implementation",
        "Deeper reasoning",
    ]
    .iter()
    .any(|description| rows.iter().any(|row| row.contains(description)))
}

fn level_description(level: &str) -> &'static str {
    match level {
        "low" => "Quick, straightforward",
        "medium" => "Balanced approach",
        "high" => "Comprehensive implementation",
        "xhigh" => "Deeper reasoning",
        other => panic!("unexpected effort level {other}"),
    }
}

#[test]
fn a_partial_color_argument_esc_matches_an_ordinary_draft_after_its_list_closes() {
    // fixtures/discovery/esc-in-filtered-menu.json: Esc closes the list, and a further Esc acts
    // on the draft and shows "esc again to clear". The list returns when the draft changes.
    let mut narrowed_boot = Boot::default();
    let mut narrowed_shell = model_shell(&mut narrowed_boot, &[], false);
    type_keys(&mut narrowed_shell, "/color p");
    narrowed_shell.key(Key::Esc);
    let closed = narrowed_shell.screen();
    assert_eq!(narrowed_shell.composer.draft().text(), "/color p");
    assert!(!closed
        .iter()
        .any(|row| row.contains("purple") || row.contains("pink")));
    assert!(!closed[35].contains("esc again to clear"));
    narrowed_shell.key(Key::Esc);
    let narrowed = narrowed_shell.screen();
    let narrowed_classic = {
        let (_, frame) = narrowed_shell.frame(None, WIDTH, HEIGHT);
        view::classic_frame(WIDTH, HEIGHT, &frame)
    };
    let mut ordinary_boot = Boot::default();
    let mut ordinary_shell = model_shell(&mut ordinary_boot, &[], false);
    type_keys(&mut ordinary_shell, "hello");
    ordinary_shell.key(Key::Esc);
    let ordinary = ordinary_shell.screen();
    let ordinary_classic = {
        let (_, frame) = ordinary_shell.frame(None, WIDTH, HEIGHT);
        view::classic_frame(WIDTH, HEIGHT, &frame)
    };
    assert_eq!(narrowed[..36], ordinary[..36]);
    assert_eq!(
        narrowed[35],
        format!("{}esc again to clear", " ".repeat(100))
    );
    assert_eq!(narrowed_classic.len(), ordinary_classic.len());
    assert_eq!(narrowed_classic.last(), ordinary_classic.last());
    assert_eq!(
        narrowed_classic.last().unwrap().as_str(),
        format!("  ⏸ manual mode on{}esc again to clear", " ".repeat(82))
    );
    narrowed_shell
        .composer
        .expire(Instant::now() + Duration::from_secs(1));
    let after = narrowed_shell.screen();
    assert!(!after
        .iter()
        .any(|row| row.contains("purple") || row.contains("pink")));
}

#[test]
fn effort_rows_follow_a_queued_model_switch_before_the_next_frame() {
    let (provider, release) = anthropic().gated(&["Hi."]);
    let provider = provider.shared();
    let mut chat = chat(&[provider]);
    chat.login("anthropic").unwrap();
    let config = json!({"modelSettings": {
        "anthropic::anthropic-default": {"effortLevels": ["max", "xhigh", "high", "medium", "low"]},
        "anthropic::anthropic-other": {"effortLevels": ["max", "high", "medium", "low"]}
    }});
    let conversation = talk(chat).0.with_effort(Effort::from_settings(&config));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("First prompt.");
    assert!(shell.conversation.busy());
    type_keys(&mut shell, "/effort x");
    assert_eq!(labels(&shell), Some(vec!["xhigh".into()]));
    let before = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(before.iter().any(|row| row.contains("xhigh")));

    shell.queue.push_back(Effect::Model {
        selector: "anthropic::anthropic-other".into(),
        line: "/model anthropic::anthropic-other".into(),
    });
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    let until = Instant::now() + Duration::from_secs(5);
    while shell.conversation.busy() || !shell.queue.is_empty() {
        assert!(Instant::now() < until, "timed out");
        shell.tick(Instant::now());
        thread::sleep(Duration::from_millis(1));
    }
    let screen = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(
        screen.iter().any(|row| row.contains("anthropic-other")),
        "{screen:#?}"
    );
    assert!(
        !screen.iter().any(|row| row.contains("xhigh")),
        "{screen:#?}"
    );
    assert_eq!(labels(&shell), None);
}

#[test]
fn esc_closes_an_effort_list_and_a_second_esc_arms_clearing_in_both_renderers() {
    for classic in [false, true] {
        for draft in ["/effort ", "/effort h"] {
            let mut boot = Boot::default();
            let mut shell =
                model_shell(&mut boot, &["max", "xhigh", "high", "medium", "low"], true);
            type_keys(&mut shell, draft);
            let open = frame_rows(&mut shell, classic);
            assert!(has_effort_rows(&open), "{classic} {draft}: {open:#?}");

            shell.key(Key::Esc);
            let closed = frame_rows(&mut shell, classic);
            assert_eq!(shell.composer.draft().text(), draft, "{classic}");
            assert!(!has_effort_rows(&closed), "{classic} {draft}: {closed:#?}");
            assert!(
                closed.iter().any(|row| row.contains("/effort")),
                "{classic} {draft}: {closed:#?}"
            );
            assert!(
                !closed.iter().any(|row| row.contains("esc again to clear")),
                "{classic} {draft}: {closed:#?}"
            );

            shell.key(Key::Esc);
            let armed = frame_rows(&mut shell, classic);
            assert_eq!(shell.composer.draft().text(), draft, "{classic}");
            assert!(
                armed.iter().any(|row| row.contains("esc again to clear")),
                "{classic} {draft}: {armed:#?}"
            );
        }
    }
}

#[test]
fn effort_rows_draw_through_the_classic_shell_draw_path() {
    let mut boot = Boot::default();
    let mut shell = model_shell(&mut boot, &["max", "xhigh", "high", "medium", "low"], true);
    type_keys(&mut shell, "/effort ");
    let open = classic_drawn(&mut shell, WIDTH, HEIGHT);
    assert!(has_effort_rows(&open), "{open:#?}");

    shell.key(Key::Esc);
    let closed = classic_drawn(&mut shell, WIDTH, HEIGHT);
    assert!(!has_effort_rows(&closed), "{closed:#?}");

    shell.key(Key::Esc);
    let armed = classic_drawn(&mut shell, WIDTH, HEIGHT);
    assert!(
        armed.iter().any(|row| row.contains("esc again to clear")),
        "{armed:#?}"
    );
}

#[test]
fn a_redrawn_argument_list_ends_armed_clearing_and_esc_arms_it_again() {
    for classic in [false, true] {
        let mut boot = Boot::default();
        let mut shell = model_shell(&mut boot, &[], false);
        type_keys(&mut shell, "/color purple");
        shell.key(Key::Esc);
        let armed = frame_rows(&mut shell, classic);
        assert!(
            armed.iter().any(|row| row.contains("esc again to clear")),
            "{classic}: {armed:#?}"
        );

        shell.key(Key::Backspace);
        assert_eq!(shell.composer.draft().text(), "/color purpl");
        let redrawn = frame_rows(&mut shell, classic);
        assert!(
            redrawn.iter().any(|row| row.contains("purple")),
            "{classic}: {redrawn:#?}"
        );
        assert!(
            !redrawn.iter().any(|row| row.contains("esc again to clear")),
            "{classic}: {redrawn:#?}"
        );
        assert_eq!(shell.composer.notice(), None, "{classic}");

        shell.key(Key::Esc);
        let closed = frame_rows(&mut shell, classic);
        assert_eq!(shell.composer.draft().text(), "/color purpl");
        assert!(
            !closed.iter().any(|row| row.contains("purple")),
            "{classic}: {closed:#?}"
        );
        assert!(
            closed.iter().any(|row| row.contains("esc again to clear")),
            "{classic}: {closed:#?}"
        );

        shell.key(Key::Esc);
        assert_eq!(shell.composer.draft().text(), "", "{classic}");
        let cleared = frame_rows(&mut shell, classic);
        assert!(
            !cleared.iter().any(|row| row.contains("esc again to clear")),
            "{classic}: {cleared:#?}"
        );
    }
}

#[test]
fn esc_closes_a_narrowed_color_list_and_backspace_draws_the_whole_list() {
    for classic in [false, true] {
        let mut boot = Boot::default();
        let mut shell = model_shell(&mut boot, &[], false);
        type_keys(&mut shell, "/color p");
        let narrowed = frame_rows(&mut shell, classic);
        assert!(narrowed.iter().any(|row| row.contains("purple")));
        assert!(narrowed.iter().any(|row| row.contains("pink")));

        shell.key(Key::Esc);
        let closed = frame_rows(&mut shell, classic);
        assert_eq!(shell.composer.draft().text(), "/color p", "{classic}");
        assert!(
            !closed
                .iter()
                .any(|row| row.contains("purple") || row.contains("pink")),
            "{classic}: {closed:#?}"
        );

        shell.key(Key::Backspace);
        assert_eq!(shell.composer.draft().text(), "/color ", "{classic}");
        let whole = frame_rows(&mut shell, classic);
        for color in ["red", "blue", "green", "yellow", "purple"] {
            assert!(
                whole.iter().any(|row| row == &format!("    {color}")),
                "{classic} {color}: {whole:#?}"
            );
        }
        if classic {
            for color in ["orange", "pink", "cyan", "default"] {
                assert!(
                    whole.iter().any(|row| row == &format!("    {color}")),
                    "{color}: {whole:#?}"
                );
            }
        }

        shell.key(Key::Down);
        let selected = frame_rows(&mut shell, classic);
        assert!(
            selected
                .iter()
                .any(|row| row.trim_start().starts_with("❯ red")),
            "{classic}: {selected:#?}"
        );
    }
}

#[test]
fn a_levels_change_keeps_the_selected_effort_value() {
    let mut boot = Boot::default();
    let (mut shell, effort) =
        shared_model_shell(&mut boot, &["max", "xhigh", "high", "medium", "low"]);
    type_keys(&mut shell, "/effort ");
    for _ in 0..3 {
        shell.key(Key::Down);
    }
    let before = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(
        before.iter().any(|row| row.contains("❯ high")),
        "{before:#?}"
    );

    // The removed level, low, stands before high: keeping the index would select xhigh.
    list_levels(&effort, &["max", "xhigh", "high", "medium"]);
    let after = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(after.iter().any(|row| row.contains("❯ high")), "{after:#?}");
    assert!(
        !after
            .iter()
            .any(|row| row.contains(level_description("low"))),
        "{after:#?}"
    );
}

#[test]
fn a_closed_effort_list_is_not_opened_by_a_levels_change() {
    for (initial, changed) in [
        (vec!["low", "high"], vec!["medium", "high"]),
        (vec![], vec!["low", "high"]),
    ] {
        let mut boot = Boot::default();
        let (mut shell, effort) = shared_model_shell(&mut boot, &initial);
        type_keys(&mut shell, "/effort ");
        shell.key(Key::Esc);
        let closed = drawn(&mut shell, WIDTH, HEIGHT);
        assert!(!has_effort_rows(&closed), "{initial:?}: {closed:#?}");

        list_levels(&effort, &changed);
        let after = drawn(&mut shell, WIDTH, HEIGHT);
        assert_eq!(shell.composer.draft().text(), "/effort ");
        assert!(
            !has_effort_rows(&after),
            "{initial:?} -> {changed:?}: {after:#?}"
        );

        shell.key(Key::Backspace);
        shell.key(Key::Char(' '));
        let reopened = drawn(&mut shell, WIDTH, HEIGHT);
        assert_eq!(shell.composer.draft().text(), "/effort ");
        for level in ["low", "medium", "high", "xhigh"] {
            let present = reopened
                .iter()
                .any(|row| row.contains(level_description(level)));
            assert_eq!(
                present,
                changed.contains(&level),
                "{initial:?} -> {changed:?}, {level}: {reopened:#?}"
            );
        }
    }
}

#[test]
fn a_late_model_listing_updates_the_drawn_effort_rows() {
    // No helper in these tests drives a listing through the operation that
    // Conversation::poll_operation finishes; list_levels writes Effort's shared state directly,
    // so this does not cover the operation path.
    let mut boot = Boot::default();
    let (mut shell, effort) = shared_model_shell(&mut boot, &["low", "high"]);
    type_keys(&mut shell, "/effort ");
    let before = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(
        before
            .iter()
            .any(|row| row.contains("Quick, straightforward")),
        "{before:#?}"
    );

    list_levels(&effort, &["medium", "high", "xhigh"]);
    let after = drawn(&mut shell, WIDTH, HEIGHT);
    assert!(
        !after
            .iter()
            .any(|row| row.contains("Quick, straightforward")),
        "{after:#?}"
    );
    for description in [
        "Balanced approach",
        "Comprehensive implementation",
        "Deeper reasoning",
    ] {
        assert!(
            after.iter().any(|row| row.contains(description)),
            "{description}: {after:#?}"
        );
    }
}
