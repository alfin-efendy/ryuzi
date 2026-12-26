//! Read both keys on the console clock, then vary only when the shell gets to handle them.
use super::*;

fn dispatch(shell: &mut Shell<'_>, console: &mut Console, now: Instant) -> Vec<Effect> {
    let Some(Event::Input(input)) = console.next(None).unwrap() else {
        panic!("expected a key")
    };
    shell.console_input(console, input, now, 120, 40)
}

fn pair(shell: &mut Shell<'_>, keys: [&str; 2], gap: u64, wake: Option<u64>) -> Vec<Effect> {
    let mut console = console();
    let start = Instant::now() - Duration::from_secs(10);
    let at = |ms| start + Duration::from_millis(ms);
    send_at(&console, 0, keys[0], start);
    send_at(&console, 0, keys[1], at(gap));
    let first = if wake.is_some() { 50 } else { gap + 50 };
    assert!(dispatch(shell, &mut console, at(first)).is_empty());
    if let Some(ms) = wake {
        shell.tick(at(ms));
        shell.composer.expire(at(ms));
    }
    dispatch(shell, &mut console, at(wake.unwrap_or(first)))
}

#[test]
fn ctrl_d_exits_after_the_footer_expires() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    assert_eq!(
        pair(&mut shell, ["\x04"; 2], 300, Some(1200)),
        [Effect::Exit]
    );
}

#[test]
fn esc_clears_after_the_notice_expires() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    shell.composer.prefill("draft", Instant::now());
    pair(&mut shell, ["\x1b"; 2], 300, Some(1200));
    assert_eq!(shell.composer.draft().text(), "");
}

#[test]
fn ctrl_c_cancels_after_the_offer_hint_expires() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    shell.conversation.offer_fullscreen();
    pair(&mut shell, ["\x03"; 2], 300, Some(1200));
    assert!(!shell.conversation.modal());
}

#[test]
fn exit_window_uses_reads() {
    for gap in [800, 801, 799] {
        for key in ["\x03", "\x04"] {
            let mut boot = Boot::default();
            let (mut shell, _) = history_shell(&mut boot, false);
            let effects = pair(&mut shell, [key; 2], gap, None);
            assert_eq!(effects == [Effect::Exit], gap < 800, "{key:?} {gap}");
        }
    }
}

/// The console can be slow to hand a press over, and a frame's publication keeps the reader out
/// while the console is slow to answer it. The window runs between the presses, not between the
/// ends of those calls: two presses 309 ms apart exit though the second is handed over 600 ms
/// late, and two 800 ms apart do not though the first is.
#[test]
fn exit_window_leaves_out_what_held_a_read_back() {
    for (gap, held, exits) in [(309, [0, 600], true), (800, [600, 0], false)] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        let mut console = console();
        let start = Instant::now() - Duration::from_secs(10);
        for (press, held) in [(0, held[0]), (gap, held[1])] {
            let woke = start + Duration::from_millis(press);
            let mut read = Read::new(false, true);
            read.at = woke + Duration::from_millis(held);
            let read = read.since(woke);
            let text = Received::Text(0, "\x03".into(), read);
            console.wake.send(text).unwrap();
        }
        assert!(dispatch(&mut shell, &mut console, Instant::now()).is_empty());
        let effects = dispatch(&mut shell, &mut console, Instant::now());
        assert_eq!(effects == [Effect::Exit], exits, "{gap} ms, held {held:?}");
    }
}

/// The reader's own text says when the console woke it.
#[test]
fn a_read_counts_from_the_wake() {
    let mut console = console();
    let woke = Instant::now() - Duration::from_millis(600);
    let mut units = vec![3];
    assert!(reader::send_since(&mut units, &console.wake, 0, 0, woke));
    assert_eq!(
        console.next(None).unwrap(),
        Some(Event::Input(Input::Key(Key::CtrlC)))
    );
    assert_eq!(console.last_read, woke);
}

#[test]
fn offer_window_uses_reads() {
    for gap in [800, 801, 799] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        shell.conversation.offer_fullscreen();
        pair(&mut shell, ["\x03"; 2], gap, None);
        assert_eq!(shell.conversation.modal(), gap >= 800, "{gap}");
    }
}

#[test]
fn draft_window_uses_reads() {
    for gap in [801, 800, 799] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        shell.composer.prefill("draft", Instant::now());
        pair(&mut shell, ["\x1b"; 2], gap, None);
        assert_eq!(shell.composer.draft().is_empty(), gap < 800, "{gap}");
    }
}

#[test]
fn rewind_window_uses_reads() {
    for gap in [799, 800, 801] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        pair(&mut shell, ["\x1b"; 2], gap, (gap < 800).then_some(1200));
        assert_eq!(shell.conversation.rewind_open(), gap < 800, "{gap}");
    }
}

#[test]
fn vim_remap_window_uses_reads() {
    for gap in [999, 1000, 1001] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        let remaps = serde_json::json!({"jj": "<Esc>"});
        shell.composer.set_vim(remaps.as_object().unwrap());
        pair(&mut shell, ["j"; 2], gap, (gap < 1000).then_some(1200));
        assert_eq!(shell.composer.draft().is_empty(), gap < 1000, "{gap}");
    }
}

#[test]
fn chord_survives_a_timeout_before_dispatch() {
    for gap in [2999, 3000, 3001] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        pair(&mut shell, ["\x18", "\x0b"], gap, Some(3500));
        assert_eq!(
            shell.composer.notice().as_deref() == Some("No background agents running"),
            gap < 3000,
            "{gap}"
        );
    }
}

#[test]
fn queued_editor_chord_replaces_the_timeout() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    let effects = pair(&mut shell, ["\x18", "\x05"], 300, Some(3500));
    assert_eq!(effects, [Effect::EditDraft]);
    assert_eq!(shell.composer.notice(), None);
}

#[test]
fn resume_picker_exit_windows_use_reads() {
    use crate::adapters::input::tui::resume;
    for key in ["\x03", "\x04"] {
        for gap in [800, 801, 799] {
            let mut console = console();
            let at = Instant::now() - Duration::from_secs(2);
            send_at(&console, 1, key, at);
            send_at(&console, 1, key, at + Duration::from_millis(gap));
            send_at(&console, 1, "\x1b", Instant::now() - ESCAPE_HOLD);
            let mut hints = 0;
            resume::choose(
                &mut console,
                &Boot::default(),
                std::path::Path::new("."),
                None,
                None,
                |_| None,
                |rows, _| {
                    if rows.last().unwrap().contains("again to exit") {
                        hints += 1;
                    }
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(hints, if gap < 800 { 1 } else { 2 }, "{key:?} {gap}");
        }
    }
}
