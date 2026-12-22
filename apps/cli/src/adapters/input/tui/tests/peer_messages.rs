//! Messages of the machine's other Sessions on the shell's own screen, read from the reference's
//! source and not measured (chunk-507xrg0c.js `RVe` and `dMe`, chunk-9z2md7fs.js `Vl`).
use super::*;
use crate::adapters::output::daemon::{self, Inbox, InboxHandle, LocalPeers};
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
        body: "Some **bold** text\n\nMore".into(),
    }];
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

/// The review has no row of hints: Ctrl-C's stands at the end of the title, not on an answer.
#[cfg(windows)]
#[test]
fn the_interrupt_hint_leaves_the_answers_of_a_review_on_the_screen() {
    let scratch = Scratch::new("peer-review-hint");
    let sessions = scratch.0.join("sessions");
    let inbox = Inbox::bind_in(&sessions, None).unwrap().unwrap();
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &[]);
    let handle = InboxHandle::clone(&inbox);
    shell
        .conversation
        .join_peers(LocalPeers::default(), Some(handle), || {}, &scratch.0);
    let frame = serde_json::json!({"type": "user", "message": {"content":
        "<cross-session-message from-mode=\"bypass\">\nHi\n</cross-session-message>"}});
    daemon::send(&sessions, inbox.path(), &frame).unwrap();
    let title = " Held message from another session";
    shell.wait(|shell| shell.screen().iter().any(|row| row == title));
    shell.key(Key::CtrlC);
    let screen = shell.screen();
    let hint = "Press Ctrl-C again to cancel";
    let padded = format!("{title}{hint:>width$}", width = 119 - title.len());
    assert!(screen.contains(&padded), "{screen:#?}");
    assert!(
        screen.contains(&"   Deliver this message to Ryuzi".into()),
        "{screen:#?}"
    );
}
