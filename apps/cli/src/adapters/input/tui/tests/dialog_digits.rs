use super::background_footer::started;
use super::*;
use serde_json::Value;

/// The rows of the offer's two options, in the screen's order.
fn offer_options(shell: &mut Shell) -> Vec<String> {
    shell
        .screen()
        .into_iter()
        .filter(|row| row.ends_with("1. Yes, try it") || row.ends_with("2. Not now"))
        .collect()
}

/// fullscreen-offer-digits-120x40.json: 1 answers `Yes, try it` and 2 `Not now` wherever the
/// focus is; 0 and a number above the last option change nothing.
#[test]
fn digits_choose_in_the_fullscreen_offer() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/fullscreen-offer-digits-120x40.json"
    ))
    .unwrap();
    let launches = fixture["expected"]["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 7);
    for launch in launches {
        let case = launch["case"].as_str().unwrap();
        let mut boot = Boot::default();
        let (conversation, _) = talk(chat(&[anthropic().shared()]));
        let mut shell = shell(&mut boot, conversation);
        shell.conversation.offer_fullscreen();
        let mut effects = Vec::new();
        for key in launch["keys"].as_array().unwrap() {
            let key = match key.as_str().unwrap() {
                "Down" => Key::Down,
                digit => Key::Char(digit.parse().unwrap()),
            };
            effects.extend(shell.key(key));
        }
        // The recorded answer: the trial draws the composer below the offer, `Not now` counts
        // the offer as seen for good, and anything else leaves the offer as it was.
        let frames = launch["frames"].as_array().unwrap();
        let rows = &frames.last().unwrap()["rows"];
        if rows.get("22").is_some() {
            assert_eq!(effects, [Effect::TryFullscreen], "{case}");
            assert!(!shell.conversation.modal(), "{case}");
        } else if launch["globalStateAfterExit"]["fullscreenUpsellSeenCount"] == 3 {
            assert!(effects.is_empty(), "{case}: {effects:?}");
            assert!(!shell.conversation.modal(), "{case}");
        } else {
            assert!(effects.is_empty(), "{case}: {effects:?}");
            assert!(shell.conversation.modal(), "{case}");
            assert_eq!(
                offer_options(&mut shell),
                [rows["12"].as_str().unwrap(), rows["13"].as_str().unwrap()],
                "{case}"
            );
        }
    }
}

/// exit-dialog-digits-120x40.json: a digit takes the option with its number wherever the focus
/// is, and 0 and a number above the last option change nothing. Nothing keeps this Session, so it
/// cannot be moved: `Stay` is option 2 and 3 is above the last one (exit_kinds.rs has all three).
#[test]
fn digits_choose_in_the_exit_dialog() {
    enum Then {
        Exits,
        Stays,
        Waits,
    }
    use Then::{Exits, Stays, Waits};
    for (focus, digit, then) in [
        (1, '1', Exits),
        (2, '1', Exits),
        (1, '2', Stays),
        (2, '2', Stays),
        (1, '3', Waits),
        (2, '3', Waits),
        (1, '0', Waits),
        (2, '0', Waits),
        (1, '4', Waits),
        (1, '9', Waits),
    ] {
        let context = format!("{digit} with the focus on {focus}");
        let mut boot = Boot::default();
        let (mut shell, _, _release) = started(&mut boot, 1);
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.key(Key::CtrlC).is_empty());
        if focus == 2 {
            assert!(shell.key(Key::Down).is_empty());
        }
        let before = shell.screen();
        assert!(shell.conversation.background_exit_open(), "{context}");
        let effects = shell.key(Key::Char(digit));
        match then {
            Exits => assert_eq!(effects, [Effect::Exit], "{context}"),
            Stays => {
                assert!(effects.is_empty(), "{context}: {effects:?}");
                assert!(!shell.conversation.background_exit_open(), "{context}");
                assert!(shell.screen()[39].contains("1 shell"), "{context}");
            }
            Waits => {
                assert!(effects.is_empty(), "{context}: {effects:?}");
                assert!(shell.conversation.background_exit_open(), "{context}");
                assert_eq!(shell.screen(), before, "{context}");
            }
        }
    }
}

/// `Nq` (chunk-wpg1dt0m.js) makes U+FF10 to U+FF19 the ASCII digits before a numbered list
/// reads them, the exit dialog's and the fullscreen offer's among them. Built from the source,
/// not recorded.
#[test]
fn full_width_digits_choose_in_the_exit_dialog_and_the_offer() {
    for (digit, reader) in [('１', false), ('２', false), ('１', true)] {
        let mut boot = Boot::default();
        let (mut shell, _, _release) = started(&mut boot, 1);
        if reader {
            shell.reader = Some(shell::Reader::new(
                reader::Settings::read(true, |_| None).unwrap(),
            ));
        }
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.key(Key::CtrlC).is_empty());
        let mut effects = shell.key(Key::Char(digit));
        if reader {
            assert!(effects.is_empty(), "{effects:?}");
            effects = shell.key(Key::Enter);
        }
        if digit == '１' {
            assert_eq!(effects, [Effect::Exit], "{reader}");
        } else {
            assert!(effects.is_empty(), "{effects:?}");
            assert!(!shell.conversation.background_exit_open());
        }
    }
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    shell.conversation.offer_fullscreen();
    assert_eq!(shell.key(Key::Char('１')), [Effect::TryFullscreen]);
}

/// The screen-reader mode reads the exit dialog as a numbered prompt with an answer line, as the
/// reference's list does there (chunk-yvcsrpsf.js `L$e`; no recording): a digit answers nothing
/// until Enter, and Enter alone does nothing.
#[test]
fn screen_reader_digits_in_the_exit_dialog_wait_for_enter() {
    for (digit, answered) in [('1', true), ('2', true), ('3', false), ('0', false)] {
        let mut boot = Boot::default();
        let (mut shell, _, _release) = started(&mut boot, 1);
        shell.reader = Some(shell::Reader::new(
            reader::Settings::read(true, |_| None).unwrap(),
        ));
        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(shell.key(Key::CtrlC).is_empty());
        for key in [
            Key::Char(digit),
            Key::Backspace,
            Key::Enter,
            Key::Char(digit),
        ] {
            assert!(shell.key(key).is_empty(), "{digit}: {key:?}");
            assert!(
                shell.conversation.background_exit_open(),
                "{digit}: {key:?}"
            );
        }
        let effects = shell.key(Key::Enter);
        if digit == '1' {
            assert_eq!(effects, [Effect::Exit]);
        } else {
            assert!(effects.is_empty(), "{digit}: {effects:?}");
            assert_eq!(
                shell.conversation.background_exit_open(),
                !answered,
                "{digit}"
            );
        }
    }
}
