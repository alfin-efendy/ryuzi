use super::*;
use serde_json::{from_value, Value};

// The selection stays visible above the question dialog, which hides the copy notice.
#[test]
fn ctrl_c_clears_the_selection_behind_a_question() {
    use selection::Cell;

    for automatic in [false, true] {
        let mut boot = Boot::default();
        let mut shell = question_shell(&mut boot);
        shell.conversation.drawn();
        // Recreate the selection carried into the dialog in terminal_selection.
        let view = selection::View {
            skipped: 0,
            shown: 35,
        };
        shell.selection.start(
            Cell { row: 8, column: 8 },
            view,
            Instant::now(),
            (WIDTH, HEIGHT),
            (0, WIDTH),
            Default::default(),
        );
        shell
            .selection
            .motion(Cell { row: 8, column: 12 }, view, Default::default());
        assert!(shell.selection.release(view));
        shell.selection.copied = automatic.then(|| "bravo".into());

        assert!(shell.key(Key::CtrlC).is_empty());
        assert!(!shell.selection.shown());
        assert!(shell.conversation.modal());
        if automatic {
            assert_eq!(
                shell.composer.notice().as_deref(),
                Some("copied 5 chars to clipboard")
            );
        }
    }
}

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/shortcuts-panel-120x40.json"
    ))
    .unwrap()
}

fn send(shell: &mut Shell, keys: &str) {
    let mut parser = keys::Parser::default();
    let mut inputs = parser.push(keys);
    inputs.extend(parser.flush());
    let mut inputs = inputs.into_iter().peekable();
    while let Some(input) = inputs.next() {
        let typing = matches!(inputs.peek(), Some(Input::Key(Key::Char(_))));
        let effects = shell.take_console_input(None, typing, input, Instant::now(), WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{effects:?}");
    }
}

fn encoded_key(sequence: &str) -> Key {
    let [Input::Key(key)] = keys::Parser::default().push(sequence)[..] else {
        panic!("{sequence:?}")
    };
    key
}

#[test]
fn windows_terminal_backspace_edits_the_draft() {
    for (key, expected) in [
        ("\x1b[127;2u", "one two-thre"),
        ("\x1b[127;5u", "one two-"),
        ("\x1b[127;6u", "one two-"),
        ("\x1b[127;3u", "one two-"),
        ("\x1b[127;66u", "one two-thre"),
        ("\x1b[127;133u", "one two-"),
    ] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        send(&mut shell, "one two-three");
        send(&mut shell, key);
        assert_eq!(shell.composer.draft().text(), expected, "{key:?}");
    }
}

#[cfg(windows)]
#[test]
fn windows_terminal_legacy_control_backspace_deletes_a_word() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one two\x08");
    assert_eq!(shell.composer.draft().text(), "one ");
}

#[test]
fn windows_terminal_control_backspace_deletes_one_word() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one two three\x1b[127;5u");
    assert_eq!(shell.composer.draft().text(), "one two ");
    send(&mut shell, "\x1b[127;6u");
    assert_eq!(shell.composer.draft().text(), "one ");
}

#[test]
fn windows_terminal_word_delete_stops_after_punctuation() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one two-three!\x1b[127;3u");
    assert_eq!(shell.composer.draft().text(), "one two-");
}

#[test]
fn windows_terminal_backspace_keeps_graphemes_whole() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one e\u{301}\x1b[127;2u");
    assert_eq!(shell.composer.draft().text(), "one ");
}

#[test]
fn windows_terminal_shift_escape_arms_the_draft_clear() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one\x1b[27;2u");
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("esc again to clear")));
    assert_eq!(
        shell.key(encoded_key("\x1b[27;2u")),
        [Effect::History("one".into())]
    );
    assert!(shell.composer.draft().is_empty());
}

#[test]
fn windows_terminal_modified_return_replaces_a_trailing_backslash() {
    for key in ["\x1b[13;2u", "\x1b[13;3u"] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        send(&mut shell, "one\\");
        assert_eq!(shell.key(encoded_key(key)), [Effect::BackslashReturn]);
        assert_eq!(shell.composer.draft().text(), "one\n", "{key:?}");
    }
}

#[test]
fn windows_terminal_unbound_control_shift_return_keeps_the_draft() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "one\x1b[13;2utwo\x1b[13;3uthree\x1b[13;6u");
    assert_eq!(shell.composer.draft().text(), "one\ntwo\nthree");
}

#[test]
fn windows_terminal_theme_accepts_only_plain_return() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/theme");
    assert!(shell.conversation.modal());
    for key in [
        "\x1b[27;2u",
        "\x1b[13;2u",
        "\x1b[13;3u",
        "\x1b[13;5u",
        "\x1b[13;6u",
    ] {
        send(&mut shell, key);
        assert!(shell.conversation.modal(), "{key:?}");
    }
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
}

#[test]
fn windows_terminal_modified_return_does_not_confirm_trust() {
    let dialog = Dialog::Trust {
        workspace: Path::new("ws"),
        root: &TrustRoot::Folder,
        sets_environment: false,
    };
    let mut console = terminal::scripted("");
    let mut focus = 1;
    for sequence in [
        "\x1b[27;2u",
        "\x1b[13;2u",
        "\x1b[13;3u",
        "\x1b[13;5u",
        "\x1b[13;6u",
    ] {
        let key = encoded_key(sequence);
        assert!(
            dialog_key(&dialog, key, &mut focus, &mut console).is_none(),
            "{sequence:?}"
        );
    }
    let key = encoded_key("\x1b[13;193u");
    assert!(matches!(
        dialog_key(&dialog, key, &mut focus, &mut console),
        Some(super::super::Answer::Proceed)
    ));
}

#[test]
fn dialog_cancellation_window_uses_read_time() {
    // A read at 800 ms is late whether or not the expiry ran before it was handled.
    for (gap, tick, dismissed) in [
        (799, false, true),
        (799, true, true),
        (800, false, false),
        (800, true, false),
        (801, false, false),
    ] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.conversation.show_theme();
        shell.key(Key::Down);
        let before = shell.screen();
        let start = Instant::now();
        let key = Input::Key(Key::CtrlC);
        assert!(shell.input(key.clone(), start, WIDTH, HEIGHT).is_empty());
        let armed = shell.screen();
        assert_eq!(&armed[..39], &before[..39]);
        assert_eq!(armed[39], "  Press Ctrl-C again to cancel");
        if tick {
            shell.tick(start + Duration::from_millis(799));
            assert_eq!(shell.screen(), armed);
            shell.tick(start + Duration::from_millis(800));
            assert_eq!(shell.screen(), before);
        }
        let read = start + Duration::from_millis(gap);
        shell.composer.key_read = Some(read);
        assert!(shell
            .input(key, read + Duration::from_secs(1), WIDTH, HEIGHT)
            .is_empty());
        assert_eq!(
            shell.conversation.modal(),
            !dismissed,
            "{gap} ms, tick {tick}"
        );
        if !dismissed {
            assert_eq!(shell.screen(), armed);
        }
    }
}

#[test]
fn dialog_cancellation_is_local_across_esc_reopen_and_a_draft() {
    for (interrupt, escape) in [("\x03", "\x1b"), ("\x1b[99;5u", "\x1b[27u")] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        send(&mut shell, "kept");
        for _ in 0..2 {
            shell.conversation.show_theme();
            send(&mut shell, interrupt);
            assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
            send(&mut shell, escape);
            assert!(!shell.conversation.modal());
            assert_eq!(shell.composer.draft().text(), "kept");
        }
        send(&mut shell, interrupt);
        assert!(shell.composer.draft().is_empty());
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
        shell.conversation.show_theme();
        send(&mut shell, interrupt);
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
        send(&mut shell, escape);
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    }
}

#[test]
fn dialog_cancellation_keeps_custom_inputs_local() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    for (command, path, guide) in [
        ("/export", vec![Key::Down, Key::Enter], "Enter to save"),
        (
            "/permissions",
            vec![Key::Down, Key::Enter],
            "Enter to continue",
        ),
        (
            "/theme",
            [vec![Key::Down; 7], vec![Key::Enter]].concat(),
            "New custom theme",
        ),
    ] {
        shell.enter(command);
        for key in path {
            shell.key(key);
        }
        let screen = shell.screen();
        assert!(screen.iter().any(|row| row.contains(guide)), "{command}");
        shell.key(Key::CtrlC);
        assert_eq!(shell.screen(), screen, "{command}");
        shell.key(Key::Esc);
        shell.key(Key::Esc);
    }
}

#[test]
fn dialog_cancellation_in_permissions_search_and_destination() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/permissions");
    send(&mut shell, "Bash");
    let query = shell.screen();
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    assert_ne!(shell.screen(), query);
    send(&mut shell, "Bash");
    shell.key(Key::CtrlC);
    assert!(shell
        .screen()
        .contains(&"  Press Ctrl-C again to close".into()));
    shell.key(Key::CtrlC);
    assert!(!shell.conversation.modal());
    shell.enter("/permissions");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.enter("Bash(ls:*)");
    shell.key(Key::CtrlC);
    assert!(shell
        .screen()
        .contains(&"  Press Ctrl-C again to cancel".into()));
    shell.key(Key::CtrlC);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Add a new rule")));
}

/// The cancel key of a dialog is the profile's: a keybindings.json read through the same
/// lookup as the shell's moves `confirm:no` from Esc to z.
#[test]
fn dialog_cancellation_follows_confirmation_bindings() {
    use crate::adapters::output::profile::tests::Scratch;
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    let dir = Scratch::new("confirmation-bindings");
    let path = dir.0.join("keybindings.json");
    std::fs::write(
        &path,
        r#"{"bindings":[{"context":"Confirmation","bindings":{"escape":null,"z":"confirm:no"}}]}"#,
    )
    .unwrap();
    shell.composer.keybindings = Some(keybindings::file::Profile::open(path));
    shell.conversation.show_theme();
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to cancel");
    shell.key(Key::Char('z'));
    assert!(!shell.conversation.modal());
    shell.key(Key::Char('z'));
    assert_eq!(shell.composer.draft().text(), "z");
}

#[test]
fn running_turn_keeps_the_prompt_with_a_draft() {
    for key in [Key::CtrlC, Key::Esc] {
        let mut boot = Boot::default();
        let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
        shell.enter("Say hi.");
        send(&mut shell, "keep me");
        shell.key(key);
        assert!(!shell.conversation.busy());
        assert_eq!(shell.composer.draft().text(), "keep me");
        assert_eq!(shell.screen()[6], "❯ Say hi.", "{key:?}");
        assert!(shell.screen()[8].contains("Interrupted"));
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    }
}

#[test]
fn running_turn_gives_escape_to_the_open_menu() {
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("Say hi.");
    send(&mut shell, "/he");
    assert!(shell.composer.list_open());
    shell.key(Key::Esc);
    assert!(shell.conversation.turn_running());
    assert!(!shell.composer.list_open());
    assert_eq!(shell.composer.draft().text(), "/he");
}

#[test]
fn waiting_chord_ends_when_a_turn_finishes() {
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::Text("Done.".into())], None);
    shell.enter("Say hi.");
    send(&mut shell, "\x18");
    drop(release);
    shell.wait(|s| !s.conversation.busy());
    shell.key(Key::CtrlC);
    assert_eq!(
        shell.composer.footer(),
        Some("  Press Ctrl-C again to exit")
    );
}

#[test]
fn waiting_chord_ends_when_a_question_opens() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    send(&mut shell, "\x18");
    shell.wait(|s| s.conversation.modal());
    shell.key(Key::CtrlC);
    assert!(shell.conversation.modal());
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
}

/// suggestion-queue-keys-120x40.json, queue-empty and queue-multiline: Ctrl+P takes the queued
/// prompts back as Up does, on the empty draft or with the cursor on the draft's first row,
/// before the history; the draft keeps its cursor under the prompts set before it. Ctrl+N and
/// Down leave the queue (chunk-7efwbsvy.js `q0`).
#[test]
fn running_turn_ctrl_p_takes_queued_prompts_back_as_up_does() {
    for (up, down) in [(Key::CtrlP, Key::CtrlN), (Key::Up, Key::Down)] {
        let mut boot = Boot::default();
        let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
        shell.enter("held prompt");
        shell.enter("queued one");
        shell.key(down);
        assert!(shell.has_prompts(), "{down:?}");
        assert_eq!(shell.composer.draft().text(), "", "{down:?}");
        shell.key(up);
        assert!(!shell.has_prompts(), "{up:?}");
        let draft = shell.composer.draft();
        assert_eq!((draft.text().as_str(), draft.cursor()), ("queued one", 10));
        shell.key(Key::Enter);
        assert!(shell.has_prompts(), "{up:?} queued again");
        for c in "top line".chars() {
            shell.key(Key::Char(c));
        }
        shell.key(Key::Newline);
        for c in "middle line".chars() {
            shell.key(Key::Char(c));
        }
        shell.key(up);
        assert!(shell.has_prompts(), "{up:?} on the last row");
        assert_eq!(shell.composer.draft().cursor(), 8, "{up:?}");
        shell.key(up);
        assert!(!shell.has_prompts(), "{up:?} on the first row");
        let draft = shell.composer.draft();
        assert_eq!(
            (draft.text().as_str(), draft.cursor()),
            ("queued one\ntop line\nmiddle line", 19),
            "{up:?}"
        );
    }
}

#[test]
fn taking_back_a_queued_prompt_leaves_the_sent_prompt_newest() {
    for (up, down) in [(Key::CtrlP, Key::CtrlN), (Key::Up, Key::Down)] {
        for queued in [
            &["queued one"][..],
            &["queued one", "queued two"],
            &["held prompt"],
        ] {
            let mut boot = Boot::default();
            let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
            shell.enter("held prompt");
            for prompt in queued {
                shell.enter(prompt);
            }
            shell.key(up);
            assert_eq!(shell.composer.draft().text(), queued.join("\n"));
            for _ in queued {
                shell.key(up);
            }
            assert_eq!(shell.composer.draft().text(), "held prompt", "{up:?}");
            assert_eq!(
                shell.composer.history_label().as_deref(),
                Some("History 1/1")
            );
            shell.key(down);
            assert_eq!(shell.composer.draft().text(), queued.join("\n"));
            assert_eq!(shell.composer.draft().cursor(), 0);
        }
    }
}

#[test]
fn taking_back_a_queued_prompt_clears_the_old_drafts_no_match_row() {
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("held prompt");
    shell.enter("queued one");
    for c in "/zzzq".chars() {
        shell.key(Key::Char(c));
    }
    assert!(shell.composer.menu().is_some());
    shell.key(Key::CtrlP);
    assert_eq!(shell.composer.draft().text(), "queued one\n/zzzq");
    assert_eq!(shell.composer.menu(), None);
}

#[test]
fn taking_back_a_queued_prompt_restores_prompt_mode() {
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("held prompt");
    shell.enter("queued one");
    for c in "!draft".chars() {
        shell.key(Key::Char(c));
    }
    assert!(shell.composer.shell_mode());
    shell.key(Key::CtrlP);
    assert_eq!(shell.composer.draft().text(), "queued one\ndraft");
    assert!(!shell.composer.shell_mode());
}

#[test]
fn running_turn_sends_the_queued_prompt_on_control_enter() {
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("First.");
    shell.enter("Next.");
    assert!(shell.has_prompts());
    send(&mut shell, "\x1b[13;5u");
    assert!(!shell.has_prompts());
    assert!(shell.screen().iter().any(|row| row.contains("Next.")));
}

#[test]
fn running_turn_dialogs_get_control_c_first() {
    for make in [permission_shell, plan_dialog_shell] {
        let mut boot = Boot::default();
        let mut shell = make(&mut boot);
        shell.conversation.drawn();
        assert!(shell.conversation.turn_running());
        let before = shell.screen();
        send(&mut shell, "\x1b[99;5u");
        assert_eq!(shell.screen(), before);
        assert!(shell.conversation.turn_running());
        assert!(!shell.composer.exit_armed(Instant::now()));
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
    }
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("Say hi.");
    shell.enter("/status");
    assert!(shell.conversation.modal());
    send(&mut shell, "\x1b[99;5u");
    assert!(shell
        .screen()
        .contains(&"  Press Ctrl-C again to close".into()));
    assert!(shell.conversation.turn_running());
    send(&mut shell, "\x1b[99;5u");
    assert!(!shell.conversation.modal());
    assert!(shell.conversation.turn_running());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(!shell.conversation.turn_running());
}

#[test]
fn waiting_chord_ends_before_the_next_cancel_key() {
    for key in [Key::Esc, Key::CtrlC] {
        for end in ["\x1b[27u", "\x1b[99;5u", "\x1b[200~abc\x1b[201~", ""] {
            let mut boot = Boot::default();
            let mut shell = shell(&mut boot, talk(chat(&[])).0);
            send(&mut shell, "draft\x18");
            let mut at = Instant::now();
            if end.is_empty() {
                at += Duration::from_secs(3);
            } else {
                send(&mut shell, end);
            }
            let draft = shell.composer.draft().text();
            assert_eq!(
                draft,
                if end.contains("abc") {
                    "draftabc"
                } else {
                    "draft"
                }
            );
            shell.input(Input::Key(key), at, WIDTH, HEIGHT);
            if key == Key::Esc {
                shell.input(
                    Input::Key(key),
                    at + Duration::from_millis(100),
                    WIDTH,
                    HEIGHT,
                );
            }
            assert!(shell.composer.draft().is_empty(), "{end:?} {key:?}");
        }
    }
}

#[test]
fn only_an_empty_draft_opens() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "a?");
    assert_eq!(shell.screen()[37], "❯\u{a0}a?");
    send(&mut shell, "\x7f\x7f ?");
    assert_eq!(shell.composer.draft().text(), " ?");
    send(&mut shell, "\x7f\x7f?");
    assert!(shell.composer.draft().is_empty());
    assert!(shell.screen()[35].contains("/ for commands"));
    send(&mut shell, "a\x7f");
    assert_eq!(shell.screen()[37], "❯\u{a0}");
}

#[test]
fn no_room_inserts_a_literal_question_mark() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.key_at(Key::Char('?'), WIDTH, 9);
    assert_eq!(shell.composer.draft().text(), "?");
    assert!(!shell.composer.shortcuts);
    assert_eq!(shell.screen_at(WIDTH, 9)[7], "❯\u{a0}?");
}

#[test]
fn both_frames_show_only_the_shortcut_rows_that_fit() {
    for height in [10, 11] {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.key_at(Key::Char('?'), 60, height);
        assert!(shell.composer.shortcuts);
        assert!(shell.composer.draft().is_empty());
        let full = shell.screen_at(60, 20);
        let expected = &full[12..12 + height - 4];
        assert!(expected[0].contains("/ for commands"));
        let screen = shell.screen_at(60, height);
        assert_eq!(screen[3], "─".repeat(60));
        assert_eq!(&screen[4..], expected);
        let (_, frame) = shell.frame(None, 60, height);
        assert_eq!(&view::classic_frame(60, height, &frame)[3..], expected);
    }
}

#[test]
fn resize_redraws_an_open_panel() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    let open = shell.screen();
    assert!(open[35].contains("/ for commands"));
    shell.conversation.renderer_changed();
    assert!(shell.screen_at(60, 20)[19].contains("enter for newline"));
    shell.conversation.renderer_changed();
    assert_eq!(shell.screen_at(WIDTH, 9)[8], "─".repeat(WIDTH));
    let (_, frame) = shell.frame(None, WIDTH, 9);
    assert_eq!(view::classic_frame(WIDTH, 9, &frame).len(), 3);
    shell.conversation.renderer_changed();
    assert_eq!(shell.screen(), open);
    shell.conversation.renderer_changed();
    shell.key_at(Key::Char('?'), WIDTH, 9);
    assert_eq!(shell.composer.draft().text(), "?");
    assert!(!shell.composer.shortcuts);
}

#[test]
fn history_stays_above_the_raised_composer() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("HIST-DONE")], Policy::default(), None);
    shell.prompt("Say hi.");
    let before = shell.screen();
    assert_eq!(before[8], "● HIST-DONE");
    send(&mut shell, "?");
    let open = shell.screen();
    assert_eq!(open[6..=10], before[6..=10]);
    assert_eq!(open[32..=34], before[36..=38]);
    assert_eq!(shell.inverse(), [(33, 2)]);
    send(&mut shell, "\x1b");
    assert_eq!(shell.screen(), before);
}

#[test]
fn measured_rows_at_all_three_sizes() {
    let data = fixture();
    let columns: [Vec<String>; 3] = from_value(data["expected"]["columns"].clone()).unwrap();
    let omitted: Vec<String> = from_value(data["difference"]["leftOut"].clone()).unwrap();
    for layout in data["expected"]["layouts"].as_array().unwrap() {
        let [width, height] = from_value(layout["size"].clone()).unwrap();
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(&[])).0);
        shell.key_at(Key::Char('?'), width, height);
        let render = |omit: &[String]| {
            let entries = columns.each_ref().map(|column| {
                column
                    .iter()
                    .filter(|entry| !omit.contains(entry))
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            });
            let (_, mut frame) = shell.frame(None, width, height);
            frame.shortcuts = Some(entries.each_ref().map(Vec::as_slice));
            let (rows, _) = view::tests::drawn(&frame, width as u16, height as u16);
            let rule = "─".repeat(width);
            let lower = rows.iter().rposition(|row| *row == rule).unwrap();
            rows[lower + 1..].to_vec()
        };
        // Check wrapping and positions against the entire measurement before
        // applying the fixture's sole difference to the shell comparison.
        assert_eq!(layout["rows"], serde_json::json!(render(&[])), "{width}");
        let rows = render(&omitted);
        let screen = shell.screen_at(width, height);
        let first = height - rows.len();
        assert_eq!(screen[first..], rows, "{width}");
        assert_eq!(screen[first - 1], "─".repeat(width));
    }
}

#[test]
fn only_working_entries_fill_each_column() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    assert_eq!(
        shell.rows(35, 39),
        [
            "  / for commands          esc esc to clear input",
            "  @ for file paths        shift+tab to cycle modes",
            "                          ctrl+o to see full transcript",
            "                          backslash (\\) then enter for",
            "                          newline",
        ]
    );
}

#[test]
fn measured_keys() {
    for case in fixture()["expected"]["keys"].as_array().unwrap() {
        let key = match case["key"].as_str().unwrap() {
            "Escape" => "\x1b",
            "Backspace" => "\x7f",
            "Enter" => "\r",
            "Space" => " ",
            "Down" => "\x1b[B",
            "Ctrl+C" => "\x03",
            c => c,
        };
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell(&mut boot, Vec::new(), Policy::default(), None);
        let before = shell.screen();
        send(&mut shell, "?");
        let open = shell.screen();
        send(&mut shell, key);
        assert_eq!(case["draft"], shell.composer.draft().text(), "{case}");
        assert!(record.provider.requests().is_empty());
        assert!(!shell.conversation.busy() && shell.queue.is_empty());
        let after = shell.screen();
        if case["open"] == true {
            assert_eq!(after, open);
        } else if let Some(hint) = case["hint"].as_str() {
            assert_eq!(after[39], hint);
            shell
                .composer
                .expire(Instant::now() + Duration::from_secs(2));
            assert_eq!(shell.screen(), before);
        } else if case["draft"] == "" {
            assert_eq!(after, before);
        } else {
            assert_eq!(shell.inverse(), [(37, 3)]);
        }
    }
}

#[test]
fn other_keys_keep_their_handlers_and_detailed_view_owns_its_keys() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?\x0f");
    assert!(shell.conversation.detailed());
    send(&mut shell, "?\x0f");
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    send(&mut shell, "?\x1b[Z");
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
    send(&mut shell, "?\x1b[200~?\x1b[201~");
    assert_eq!(shell.composer.draft().text(), "?");
}

/// The detailed view's Transcript context takes Esc from Chat: while a Turn runs, Esc leaves the
/// view and the Turn runs on, as the reference's cancel keys are inactive on its transcript
/// screen (chunk-7efwbsvy.js, `ge!=="transcript"`).
#[test]
fn escape_leaves_the_detailed_view_while_a_turn_runs() {
    let mut boot = Boot::default();
    let (mut shell, _hold) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("Say hi.");
    send(&mut shell, "\x0f");
    assert!(shell.conversation.detailed());
    shell.key(Key::Esc);
    assert!(!shell.conversation.detailed());
    assert!(shell.conversation.turn_running());
    assert!(!shell.screen().iter().any(|row| row.contains("Interrupted")));
}

/// `agents:find` is Ctrl+F only in the agents view, which the shell does not have: in the
/// composer Ctrl+F leaves the draft and the screen as they are.
#[test]
fn ctrl_f_without_the_agents_view_changes_nothing() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "find me");
    let before = shell.screen();
    send(&mut shell, "\x06");
    assert_eq!(shell.composer.draft().text(), "find me");
    assert_eq!(shell.screen(), before);
}

#[test]
fn stays_open_through_the_reply() {
    let (provider, release) = anthropic().gated(&["TURN-DONE"]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[provider.shared()])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Hello.");
    send(&mut shell, "?\x1b");
    assert!(shell.conversation.turn_running());
    assert!(shell.composer.draft().is_empty());
    send(&mut shell, "?");
    let during = shell.rows(35, 39);
    assert!(during[0].contains("/ for commands"));
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[8], "● TURN-DONE");
    assert_eq!(shell.rows(35, 39), during);
}

#[test]
fn identical_in_all_three_modes() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    send(&mut shell, "?");
    let panel = shell.rows(35, 39);
    for footer in [ACCEPT_EDITS_FOOTER, PLAN_FOOTER] {
        send(&mut shell, "?\x1b[Z");
        assert_eq!(shell.screen()[39], footer);
        send(&mut shell, "?");
        assert_eq!(shell.rows(35, 39), panel);
    }
}
