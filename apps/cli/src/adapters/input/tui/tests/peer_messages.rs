//! Messages of the machine's other Sessions on the shell's own screen, read from the reference's
//! source and not measured (chunk-507xrg0c.js `RVe` and `dMe`, chunk-9z2md7fs.js `Vl`).
use super::*;
#[cfg(windows)]
use crate::adapters::output::daemon::{self, Inbox, InboxHandle, LocalPeers};
#[cfg(windows)]
use crate::adapters::output::profile::tests::Scratch;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;

fn painted(shell: &Shell) -> Buffer {
    let (_, frame) = shell.frame(None, 120, 40);
    let area = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(area);
    (&frame).render(area, &mut buf);
    buf
}

/// The row is dim; in the detailed transcript the sender has the colour of a sub-agent's name
/// and the body is Markdown.
#[test]
fn a_received_message_is_dim_and_markdown_in_the_detailed_transcript() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &[]);
    shell.conversation = shell.conversation.with_theme(theme::Theme::true_colour());
    shell.transcript = vec![Entry::PeerMessage {
        name: "beta".into(),
        summary: None,
        body: "Some **bold** text\n\nMore".into(),
    }]
    .into();
    let row = |shell: &Shell, text: &str| {
        let at = shell.screen().iter().position(|row| row == text);
        let at = at.unwrap_or_else(|| panic!("no {text:?} on {:#?}", shell.screen()));
        painted(shell)[(4, at as u16)].clone()
    };
    let shown = row(
        &shell,
        "› Message from @beta: Some **bold** text (ctrl+o to expand)",
    );
    assert!(shown.modifier.contains(Modifier::DIM));
    shell.key(Key::CtrlO);
    assert_eq!(row(&shell, "@ beta❯").fg, Color::Rgb(8, 145, 178));
    let body = row(&shell, "  Some bold text");
    assert!(!body.modifier.contains(Modifier::DIM));
    row(&shell, "  More");
}

#[cfg(windows)]
const REVIEW: &str = " Held message from another session";

/// A shell that shows the review of a held message, and the inbox the message came to.
#[cfg(windows)]
fn reviewing<'a>(boot: &'a mut Boot, scratch: &Scratch) -> (Shell<'a>, Inbox) {
    let sessions = scratch.0.join("sessions");
    let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
    let mut shell = answering(boot, &[]);
    let handle = InboxHandle::clone(&inbox);
    shell
        .conversation
        .join_peers(LocalPeers::default(), Some(handle), || {}, &scratch.0);
    let frame = serde_json::json!({"type": "user", "message": {"content":
        "<cross-session-message from-mode=\"bypass\">\nHi\n</cross-session-message>"}});
    daemon::send(&sessions, inbox.path(), &frame).unwrap();
    shell.wait(|shell| shell.screen().iter().any(|row| row == REVIEW));
    (shell, inbox)
}

/// An Enter read before the review was drawn answers nothing, and neither does the next one of
/// the same go: the message is still there to be read.
#[cfg(windows)]
#[test]
fn an_enter_in_one_go_with_an_early_one_answers_no_review() {
    let scratch = Scratch::new("peer-review-early-enter");
    let mut boot = Boot::default();
    let (mut shell, _inbox) = reviewing(&mut boot, &scratch);
    let start = Instant::now();
    for (frame, after, open) in [(Some(0), 0, true), (None, 600, true), (None, 2200, false)] {
        let at = start + Duration::from_millis(after);
        shell.read_input(frame, Input::Key(Key::Enter), at, WIDTH, HEIGHT);
        let shown = shell.screen().iter().any(|row| row == REVIEW);
        assert_eq!(shown, open, "{after} ms");
    }
}

/// The review has no row of hints: Ctrl-C's stands at the end of the title, not on an answer.
#[cfg(windows)]
#[test]
fn the_interrupt_hint_leaves_the_answers_of_a_review_on_the_screen() {
    let scratch = Scratch::new("peer-review-hint");
    let mut boot = Boot::default();
    let (mut shell, _inbox) = reviewing(&mut boot, &scratch);
    shell.key(Key::CtrlC);
    let screen = shell.screen();
    let hint = "Press Ctrl-C again to cancel";
    let padded = format!("{REVIEW}{hint:>width$}", width = 119 - REVIEW.len());
    assert!(screen.contains(&padded), "{screen:#?}");
    assert!(
        screen.contains(&"   Deliver this message to Ryuzi".into()),
        "{screen:#?}"
    );
}

/// The Turn another Session's message starts is one no one typed, as a notification's is: with
/// no run left to tell, the detailed transcript then shows a waiting row as its Turn's
/// completion row.
#[cfg(windows)]
#[test]
fn a_peers_turn_settles_a_waiting_row_with_no_run_left() {
    let scratch = Scratch::new("peer-settles-waiting");
    let sessions = scratch.0.join("sessions");
    let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &["PEER-ANSWERED"]);
    let handle = InboxHandle::clone(&inbox);
    shell
        .conversation
        .join_peers(LocalPeers::default(), Some(handle), || {}, &scratch.0);
    shell.transcript = vec![Entry::Waiting {
        row: "✻ Waiting for 1 dynamic workflow to finish".into(),
        worked: "✻ Worked for 7s".into(),
        settled: false,
    }]
    .into();
    let frame = serde_json::json!({"type": "user", "message": {"content":
        "<cross-session-message from-mode=\"prompting\">\nHi\n</cross-session-message>"}});
    daemon::send(&sessions, inbox.path(), &frame).unwrap();
    shell.wait(|shell| {
        shell
            .screen()
            .iter()
            .any(|row| row.contains("PEER-ANSWERED"))
    });
    shell.key(Key::CtrlO);
    let screen = shell.screen();
    assert!(screen.contains(&"✻ Worked for 7s".into()), "{screen:#?}");
}
