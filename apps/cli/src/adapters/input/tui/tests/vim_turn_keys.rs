//! Esc with Vim on while a Turn runs (F02 R50, fixtures/terminal/vim-turn-keys-120x40.json):
//! INSERT, VISUAL and VISUAL LINE take Esc before the Turn can stop (chunk-7efwbsvy.js `NCe`,
//! `isEscapeTaken` with `isVimEditing`, and `pvo`, `pass` before `stop-turn`); NORMAL stops it.
use super::*;

/// A shell with Vim on whose first prompt, `Alpha`, is held at the Provider until `release`.
fn running(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>, Sender<()>) {
    let (provider, release) = anthropic().gated(&["FIRST-DONE"]);
    let provider = provider.shared();
    let mut shell = shell(boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.login_recording("anthropic");
    shell.composer.set_vim(&serde_json::Map::new());
    shell.enter("Alpha");
    shell.wait(|_| provider.requests().len() == 1);
    assert!(shell.conversation.turn_running());
    (shell, provider, release)
}

fn typed(shell: &mut Shell<'_>, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

fn interrupted(shell: &Shell<'_>) -> bool {
    shell
        .screen()
        .iter()
        .any(|row| row.contains("Interrupted · What should Ryuzi do instead?"))
}

/// Presses Esc and checks the mode right after it, the Turn still running and nothing sent.
fn esc_keeps_the_turn(shell: &mut Shell<'_>, provider: &Recording, mode: &str, context: &str) {
    shell.key(Key::Esc);
    assert_eq!(shell.composer.vim_mode(), Some(mode), "{context}: mode");
    assert!(shell.conversation.turn_running(), "{context}: the Turn");
    assert!(!interrupted(shell), "{context}: interruption");
    assert_eq!(provider.requests().len(), 1, "{context}: requests");
}

/// esc-insert, esc-visual, esc-vline and esc-vpending: Esc leaves INSERT, VISUAL and VISUAL LINE
/// for NORMAL and ends a pending visual command in VISUAL, with the draft kept and the Turn
/// running; esc-normal: NORMAL's Esc then interrupts it and keeps the draft.
#[test]
fn esc_belongs_to_vim_outside_normal_while_a_turn_runs() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) = running(&mut boot);
    typed(&mut shell, "draft words");
    esc_keeps_the_turn(&mut shell, &provider, "NORMAL", "INSERT");
    assert_eq!(shell.composer.draft().cursor(), 10, "INSERT: cursor");
    for (keys, mode, context) in [
        (&['v', 'h'][..], "NORMAL", "VISUAL"),
        (&['V'][..], "NORMAL", "VISUAL LINE"),
        (
            &['v', 'h', 'i'][..],
            "VISUAL",
            "VISUAL with a pending object",
        ),
    ] {
        for key in keys {
            shell.key(Key::Char(*key));
        }
        esc_keeps_the_turn(&mut shell, &provider, mode, context);
    }
    shell.key(Key::Esc);
    assert_eq!(shell.composer.vim_mode(), Some("NORMAL"));
    assert!(shell.conversation.turn_running());
    shell.key(Key::Esc);
    assert!(!shell.conversation.turn_running(), "NORMAL: the Turn");
    assert_eq!(shell.composer.vim_mode(), Some("NORMAL"));
    assert_eq!(shell.composer.draft().text(), "draft words");
    assert!(interrupted(&shell));
    drop(release);
}

/// esc-insert-q-empty and esc-normal-q-empty: with a prompt queued, INSERT's Esc keeps the
/// queue and the Turn; NORMAL's Esc interrupts it and sends the queued prompt at once
/// (queued-prompt-120x40.json, `expected.esc`).
#[test]
fn a_queued_prompt_waits_for_normal_esc() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) = running(&mut boot);
    shell.enter("Queued text");
    assert_eq!(waiting_prompts(&shell.queue).len(), 1);
    esc_keeps_the_turn(&mut shell, &provider, "NORMAL", "INSERT with a queue");
    assert_eq!(waiting_prompts(&shell.queue).len(), 1, "the queue");
    shell.key(Key::Esc);
    shell.wait(|_| provider.requests().len() == 2);
    let sent = format!("{:?}", provider.requests()[1].messages.last());
    assert!(sent.contains("[Request interrupted by user]"), "{sent}");
    assert!(sent.contains("Queued text"), "{sent}");
    assert!(interrupted(&shell));
    drop(release);
}

/// The footer's `esc to interrupt` shows only where Esc stops the Turn: not in INSERT, VISUAL or
/// VISUAL LINE (explore and esc-insert-q-empty, `escapeStopsTurn`), and in NORMAL.
#[test]
fn the_interrupt_hint_shows_only_where_esc_stops_the_turn() {
    let mut boot = Boot::default();
    let (mut shell, _provider, release) = running(&mut boot);
    let footer = |shell: &Shell<'_>| shell.screen().last().cloned().unwrap();
    assert_eq!(footer(&shell), "  -- INSERT -- ⏸ manual mode on");
    shell.key(Key::Esc);
    assert_eq!(footer(&shell), "  ⏸ manual mode on · esc to interrupt");
    shell.key(Key::Char('v'));
    assert_eq!(footer(&shell), "  -- VISUAL -- ⏸ manual mode on");
    drop(release);
}

/// Ctrl+C is not Esc to Vim: in INSERT it still stops the Turn (chunk-7efwbsvy.js `pvo`, whose
/// `pass` takes only an Escape press; not recorded with Vim on).
#[test]
fn ctrl_c_stops_the_turn_in_insert() {
    let mut boot = Boot::default();
    let (mut shell, _provider, release) = running(&mut boot);
    shell.key(Key::CtrlC);
    assert!(!shell.conversation.turn_running());
    assert_eq!(shell.composer.vim_mode(), Some("INSERT"));
    drop(release);
}

/// esc-npending: NORMAL's Esc stops the Turn and never reaches Vim, so a waiting `d` still waits:
/// the next `l` deletes the character under the cursor.
#[test]
fn normal_esc_stops_the_turn_and_leaves_a_waiting_operator() {
    let mut boot = Boot::default();
    let (mut shell, _provider, release) = running(&mut boot);
    typed(&mut shell, "draft words");
    shell.key(Key::Esc);
    shell.key(Key::Char('d'));
    shell.key(Key::Esc);
    assert!(!shell.conversation.turn_running());
    assert!(interrupted(&shell));
    shell.key(Key::Char('l'));
    assert_eq!(shell.composer.draft().text(), "draft word");
    drop(release);
}
