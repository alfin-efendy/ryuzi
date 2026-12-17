//! The effort notice posted on the composer's first frame of an interactive launch.
use super::*;

use crate::adapters::output::catalog::Effort;

const NOTICE_MEDIUM: &str = "◐ medium · /effort";
const NOTICE_HIGH: &str = "● high · /effort";
const NOTICE_XHIGH: &str = "◉ xhigh · /effort";

/// The tests' mock model listing: the recorded Models get the effort levels and default
/// their recordings show.
fn mock_listing() -> Effort {
    let settings = serde_json::json!({"modelSettings": {
        // fixtures/discovery/slash-menu-120x40.json: Opus 5.5 defaults to medium.
        "anthropic::claude-opus-5-5": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        },
        // fixtures/terminal/model-origin-display.json, project wins: Opus 4.6 defaults to high.
        "anthropic::claude-opus-4-6": {
            "effortLevels": ["low", "medium", "high", "max"],
            "defaultEffort": "high"
        },
        // fixtures/selection/model-picker-effort-nondefault-120x40.json: Sonnet 5.5 saved xhigh.
        "anthropic::claude-sonnet-5-5": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "effortLevel": "xhigh"
        },
        // No recording: a Model with effort levels but no default.
        "anthropic::claude-opus-4-5": {
            "effortLevels": ["low", "medium", "high"]
        }
        // fixtures/terminal/model-origin-display.json, local wins: Haiku 4.5 has no effort
        // levels and is deliberately absent.
    }});
    Effort::from_settings(&settings)
}

fn launch<'a>(boot: &'a mut Boot, model: Option<&str>) -> Shell<'a> {
    let provider = Recording::new(
        "anthropic",
        "Anthropic",
        &[
            "claude-opus-5-5",
            "claude-opus-4-6",
            "claude-sonnet-5-5",
            "claude-opus-4-5",
            "claude-haiku-4-5",
        ],
        Some("claude-opus-5-5"),
    )
    .shared();
    let mut chat = chat(&[provider]);
    chat.login("anthropic").unwrap();
    if let Some(model) = model {
        chat.choose(model).unwrap();
    }
    shell(boot, talk(chat).0.with_effort(mock_listing()))
}

fn draw(shell: &mut Shell) {
    let mut drawing = Drawing {
        screen: Screen::Fullscreen(Box::new(
            Terminal::new(TestBackend::new(WIDTH as u16, HEIGHT as u16)).unwrap(),
        )),
        message: None,
        shown: None,
        printed: 0,
    };
    shell.draw(&mut drawing).unwrap();
    shell.conversation.drawn();
}

#[test]
fn first_composer_frame_shows_the_models_own_level() {
    for (model, notice) in [
        ("claude-opus-5-5", NOTICE_MEDIUM),
        ("claude-opus-4-6", NOTICE_HIGH),
        ("claude-sonnet-5-5", NOTICE_XHIGH),
    ] {
        let mut boot = Boot::default();
        let mut shell = launch(&mut boot, Some(model));
        assert_eq!(shell.composer.deadline(), None, "{model}");
        draw(&mut shell);
        assert_eq!(shell.screen()[35], format!("{notice:>118}"), "{model}");
    }
}

#[test]
fn model_without_effort_levels_shows_no_notice() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, Some("claude-haiku-4-5"));
    draw(&mut shell);
    assert_eq!(shell.screen()[35], "");
    assert_eq!(shell.composer.deadline(), None);
}

#[test]
fn model_with_effort_levels_but_no_default_shows_no_notice() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, Some("claude-opus-4-5"));
    draw(&mut shell);
    assert_eq!(shell.screen()[35], "");
    assert_eq!(shell.composer.deadline(), None);
}

#[test]
fn notice_is_gone_after_ten_seconds() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, None);
    let start = Instant::now();
    draw(&mut shell);
    assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
    shell.composer.expire(start + Duration::from_millis(9900));
    assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
    shell
        .composer
        .expire(Instant::now() + Duration::from_secs(10));
    draw(&mut shell);
    assert_eq!(shell.screen()[35], "");
}

#[test]
fn slash_menu_covers_the_notice_and_closing_it_restores_it() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, None);
    draw(&mut shell);
    let deadline = shell.composer.deadline();
    shell.key(Key::Char('/'));
    assert!(!shell.screen()[35].is_empty());
    assert!(!shell.screen()[35].contains(NOTICE_MEDIUM));
    shell.key(Key::Esc);
    assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
    assert_eq!(shell.composer.deadline(), deadline);
}

#[test]
fn command_panel_ends_the_notice_for_good() {
    for command in ["/help", "/usage"] {
        let mut boot = Boot::default();
        let mut shell = launch(&mut boot, None);
        draw(&mut shell);
        assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
        shell.enter(command);
        assert!(shell.conversation.modal());
        draw(&mut shell);
        shell.key(Key::Esc);
        draw(&mut shell);
        assert!(!shell.conversation.modal());
        assert_eq!(shell.screen()[35], "", "{command}");
        assert_eq!(shell.composer.deadline(), None, "{command}");
    }
}

#[test]
fn detailed_transcript_ends_the_notice_for_good() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, None);
    draw(&mut shell);
    assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
    shell.key(Key::CtrlO);
    assert!(shell.conversation.detailed());
    draw(&mut shell);
    shell.key(Key::CtrlO);
    draw(&mut shell);
    assert!(!shell.conversation.detailed());
    assert_eq!(shell.screen()[35], "");
    assert_eq!(shell.composer.deadline(), None);
}

#[test]
fn a_dialog_before_the_composer_does_not_use_up_the_time() {
    let mut boot = Boot::default();
    let mut shell = launch(&mut boot, None);
    shell.enter("/help");
    draw(&mut shell);
    assert_eq!(shell.composer.deadline(), None);
    shell.key(Key::Esc);
    draw(&mut shell);
    assert!(shell.screen()[35].ends_with(NOTICE_MEDIUM));
    let deadline = shell
        .composer
        .deadline()
        .expect("the notice starts its window");
    assert!(deadline >= Instant::now() + Duration::from_secs(9));
}
