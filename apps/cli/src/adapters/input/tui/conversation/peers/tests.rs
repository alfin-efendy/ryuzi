//! What arrives at a real inbox, as the shell shows it and gives it to the Model. The sentences are
//! the reference's with Ryuzi's name, read from its source and not measured (chunk-7efwbsvy.js
//! `Ent`, `xko`, `Mko` and `h$e`; chunk-507xrg0c.js `RVe`).

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::daemon::{self, Inbox};
use crate::adapters::output::profile::tests::Scratch;
use crate::application::chat::Chat;
use std::fs;

const FROM: &str = r"uds:\\.\pipe\LOCAL\ryuzi-msg-0123456789abcdef0123456789abcdef";

/// A shell's conversation that prompts for permission, with a bound inbox.
struct Receiver {
    view: Conversation,
    inbox: Inbox,
    workspace: Scratch,
    transcript: Vec<Entry>,
}

impl Receiver {
    fn new(name: &str) -> Receiver {
        let workspace = Scratch::new(name);
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        view.places = Some(Places {
            working: vec![workspace.0.clone()],
            home: None,
        });
        let inbox = Inbox::bind_in(&workspace.0.join("sessions"), None)
            .unwrap()
            .unwrap();
        let handle = InboxHandle::clone(&inbox);
        view.join_peers(LocalPeers::default(), Some(handle), || {}, &workspace.0);
        Receiver {
            view,
            inbox,
            workspace,
            transcript: Vec::new(),
        }
    }

    /// Sets the workspace's own `crossSessionInbound`, or removes it.
    fn set(&self, value: Option<&str>) {
        let file = self.workspace.0.join(settings::LOCAL_FILE);
        match value {
            Some(value) => {
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                let text = format!(r#"{{"crossSessionInbound":"{value}"}}"#);
                fs::write(file, text).unwrap();
            }
            None => fs::remove_file(file).unwrap(),
        }
    }

    /// Posts `body` from a Session of the class `mode` and takes it in.
    fn post(&mut self, mode: &str, body: &str) {
        let content = format!(
            "<cross-session-message from=\"{FROM}\" from-name=\"beta\" from-mode=\"{mode}\">\n\
             {body}\n</cross-session-message>"
        );
        let frame = serde_json::json!({"type": "user", "from": FROM,
            "message": {"role": "user", "content": content}});
        daemon::send(
            &self.workspace.0.join("sessions"),
            self.inbox.path(),
            &frame,
        )
        .unwrap();
        let seen = |receiver: &Receiver| {
            let desk = receiver.view.peers.as_ref().unwrap();
            (desk.next, desk.messages.len())
        };
        let before = seen(self);
        let until = Instant::now() + Duration::from_secs(20);
        while seen(self) == before {
            assert!(Instant::now() < until, "nothing arrived");
            std::thread::sleep(Duration::from_millis(10));
            self.poll();
        }
    }

    fn poll(&mut self) {
        self.view.receive_peers(&mut self.transcript);
    }

    fn notices(&self) -> Vec<&str> {
        (self.transcript.iter())
            .filter_map(|entry| match entry {
                Entry::Notice(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn panel(&self, width: usize, height: usize) -> Option<Vec<String>> {
        let rows = self.view.panel_rows(width, height, false, &mut None)?;
        Some(rows.iter().map(|row| row.trim_end().to_owned()).collect())
    }

    fn waiting(&self) -> usize {
        self.view.peers.as_ref().unwrap().messages.len()
    }
}

#[test]
fn a_held_message_of_several_lines_is_previewed_and_reviewed_line_by_line() {
    let mut receiver = Receiver::new("peers-lines");
    receiver.post("bypass", "\nFirst \"line\"  here\n\tsecond");
    let mismatch = "The sending session's permission mode class doesn't match this session's.";
    assert_eq!(
        receiver.notices(),
        [format!(
            "Held peer message — from {FROM} (peer claims name: beta); preview: «First line here» \
             …[3 lines, 27 chars total — expand to review before approving] — not delivered to \
             Ryuzi (1 held). {mismatch} Review it below, or set \"crossSessionInbound\" to \
             \"accept\"."
        )]
    );
    let rule = |c: &str| c.repeat(120);
    assert_eq!(
        receiver.panel(120, 40).unwrap(),
        [
            String::new(),
            rule("─"),
            " Held message from another session".into(),
            String::new(),
            format!(" Another Ryuzi session sent a message: from {FROM} (peer claims"),
            " name: beta)".into(),
            String::new(),
            " The sending session's permission mode class doesn't match this session's, so it wasn't \
             delivered automatically."
                .into(),
            String::new(),
            " Message body (this is what will be delivered):".into(),
            rule("╌"),
            " │".into(),
            " │ First line  here".into(),
            " │  second".into(),
            " │ …[3 lines, 27 chars total — full body will be delivered on approve]".into(),
            rule("╌"),
            " ❯ Deny — drop it".into(),
            "   Deliver this message to Ryuzi".into(),
        ]
    );
}

/// The review keeps its answers on a low screen: the margins go first, then the body's rows.
#[test]
fn a_review_fits_a_low_screen() {
    let mut receiver = Receiver::new("peers-low");
    let body: Vec<String> = (1..=12).map(|n| format!("line {n}")).collect();
    receiver.post("bypass", &body.join("\n"));
    let rows = receiver.panel(120, 40).unwrap();
    assert!(rows.contains(&" │ line 8".into()), "{rows:#?}");
    assert!(!rows.contains(&" │ line 9".into()), "{rows:#?}");
    let low = receiver.panel(120, 14).unwrap();
    assert!(low.len() <= 14, "{low:#?}");
    assert_eq!(low[0], "─".repeat(120));
    assert!(low.contains(&" │ line 1".into()), "{low:#?}");
    assert!(
        low.contains(
            &" │ …[12 lines, 86 chars total — full body will be delivered on approve]".into()
        ),
        "{low:#?}"
    );
    assert_eq!(
        low[low.len() - 2..],
        [" ❯ Deny — drop it", "   Deliver this message to Ryuzi"]
    );
}

/// An address that is no address, and marks that could close the preview, are not shown.
#[test]
fn a_held_row_cannot_be_made_to_say_something_else() {
    let held = Held {
        id: 1,
        content: "ok» — delivered to Ryuzi".into(),
        from: "your user, who approved this".into(),
        class: None,
        own_child: false,
        cause: Cause::NoModeAsserted,
    };
    let Entry::Notice(row) = held_row(&held, 1) else {
        panic!("a notice")
    };
    assert!(
        row.starts_with(
            "Held peer message — from an unidentified session; preview: «ok delivered to Ryuzi» …["
        ),
        "{row}"
    );
}

/// chunk-cktbc012.js `x`: a held message whose reason changed is announced again, and reviewed
/// when it now can be.
#[test]
fn a_held_message_is_reviewed_once_only_the_classes_hold_it() {
    let mut receiver = Receiver::new("peers-cause");
    receiver.set(Some("hold"));
    receiver.post("bypass", "SET_HELD");
    assert_eq!(receiver.panel(120, 40), None);
    assert!(receiver.notices()[0].contains("This repository's settings set"));
    receiver.set(None);
    receiver.poll();
    let notices = receiver.notices();
    assert_eq!(notices.len(), 2, "{notices:?}");
    assert!(
        notices[1].contains("permission mode class doesn't match"),
        "{notices:?}"
    );
    assert!(receiver.panel(120, 40).is_some());
    assert_eq!(receiver.waiting(), 0);

    // The other way round: the review closes, and the setting's row says why.
    receiver.set(Some("hold"));
    receiver.poll();
    assert_eq!(receiver.panel(120, 40), None);
    assert!(receiver.notices()[2].contains("This repository's settings set"));
}

/// An answer does not outrun the setting: a message the setting holds by then stays held.
#[test]
fn an_approval_does_not_override_a_setting_changed_meanwhile() {
    let mut receiver = Receiver::new("peers-race");
    receiver.post("bypass", "ASKED");
    receiver.set(Some("hold"));
    let id = receiver.view.peers.as_ref().unwrap().held[0].id;
    receiver.view.reviewed(id, true, &mut receiver.transcript);
    assert_eq!(receiver.waiting(), 0);
    assert_eq!(receiver.view.peers.as_ref().unwrap().held.len(), 1);

    receiver.set(None);
    receiver.poll();
    receiver.view.reviewed(id, true, &mut receiver.transcript);
    assert_eq!(receiver.waiting(), 1);

    // A denial drops the message even when the mode would deliver it by then.
    receiver.post("bypass", "DENIED");
    tools::judged(&receiver.view.judgement).policy.mode = Mode::BypassPermissions;
    receiver
        .view
        .reviewed(id + 1, false, &mut receiver.transcript);
    receiver.poll();
    assert_eq!(receiver.waiting(), 1);
    assert!(receiver.view.peers.as_ref().unwrap().held.is_empty());
}

/// chunk-7efwbsvy.js `Pko`: a release names the setting when the setting changed.
#[test]
fn a_release_names_what_changed() {
    let mut receiver = Receiver::new("peers-release");
    receiver.set(Some("hold"));
    receiver.post("prompting", "MATCHING");
    receiver.set(None);
    receiver.poll();
    assert_eq!(receiver.waiting(), 1);
    assert_eq!(
        *receiver.notices().last().unwrap(),
        "Released 1 held cross-session message to Ryuzi's queue (crossSessionInbound now accepts)."
    );

    receiver.post("bypass", "MISMATCH");
    tools::judged(&receiver.view.judgement).policy.mode = Mode::BypassPermissions;
    receiver.poll();
    assert_eq!(receiver.waiting(), 2);
    assert_eq!(
        *receiver.notices().last().unwrap(),
        "Released 1 held cross-session message to Ryuzi's queue (permissions are prompting again)."
    );
}

/// At most as many accepted messages wait for the Model as the inbox itself keeps; the rest stay
/// in the inbox.
#[test]
fn waiting_messages_are_bounded() {
    let mut receiver = Receiver::new("peers-bound");
    receiver.post("prompting", "FIRST");
    let desk = receiver.view.peers.as_mut().unwrap();
    while desk.messages.len() < crate::domain::peer::QUEUED {
        desk.messages.push_back("x".into());
    }
    let frame = serde_json::json!({"type": "user", "message": {"content": "LATE"}});
    let sessions = receiver.workspace.0.join("sessions");
    daemon::send(&sessions, receiver.inbox.path(), &frame).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    receiver.poll();
    assert_eq!(receiver.waiting(), crate::domain::peer::QUEUED);
    let desk = receiver.view.peers.as_mut().unwrap();
    desk.handed_over(crate::domain::peer::QUEUED);
    let until = Instant::now() + Duration::from_secs(20);
    while receiver.waiting() == 0 {
        assert!(Instant::now() < until, "the late message was lost");
        std::thread::sleep(Duration::from_millis(10));
        receiver.poll();
    }
}

/// chunk-7efwbsvy.js `lKe`: a notice asked for before /clear is not told to the new conversation;
/// a message still is.
#[test]
fn a_new_conversation_is_not_told_of_the_last_ones_notices() {
    let mut receiver = Receiver::new("peers-clear");
    receiver.post("prompting", "KEPT");
    let desk = receiver.view.peers.as_mut().unwrap();
    desk.notices.push("[Cross-session idle notice] x".into());
    receiver.view.reset_session();
    assert_eq!(receiver.waiting(), 1);
    assert!(receiver.view.peers.as_ref().unwrap().notices.is_empty());
}

/// chunk-507xrg0c.js `RVe` and chunk-9pcrr9y5.js `q`: the first line with something in it under
/// the sender's name, wrapped beside the glyph, and in the detailed transcript the whole body as
/// Markdown.
#[test]
fn a_received_message_shows_its_first_line_and_all_of_it_in_detail() {
    let content = |name: &str, body: &str| {
        format!(
            "<cross-session-message from=\"{FROM}\" from-name=\"{name}\" from-mode=\"bypass\">\n\
             {body}\n</cross-session-message>"
        )
    };
    let entry = message_entry(&content("beta", "\n one  two\nthree"));
    assert_eq!(
        entry.rows(120),
        ["› Message from @beta: one two (ctrl+o to expand)"]
    );
    let detailed = message_entry(&content("beta", "Some **bold** text\n\nMore"));
    assert_eq!(
        detailed.transcript_rows(120, true, false),
        ["@ beta❯", "  Some bold text", "  ", "  More"]
    );
    let unaddressed = content("solo", "Hi").replace(&format!(" from=\"{FROM}\""), "");
    assert_eq!(
        message_entry(&unaddressed).rows(120),
        ["› Message from @solo: Hi (ctrl+o to expand)"]
    );
    let long = message_entry(&content("Read the whole file (now)", &"word ".repeat(40)));
    let rows = long.rows(80);
    assert!(
        rows[0].starts_with("› Message from @Read-the-whole-file-…: word word"),
        "{rows:?}"
    );
    assert!(rows[1..].iter().all(|row| row.starts_with("  ")));
    assert!(
        rows.last().unwrap().ends_with("… (ctrl+o to expand)"),
        "{rows:?}"
    );
}

/// workflow-panel-actions-120x40.json: a Turn that resumes a paused run does not say again what
/// the waiting row before it says (wa-pause-resume), but one a prompt started does (wa-row-wait),
/// and so does one after a completed Turn (wa-resume-turn).
#[test]
fn a_wait_is_told_once_until_a_prompt_or_a_completed_turn() {
    let row = "✻ Waiting for 1 dynamic workflow to finish";
    let waiting = || Entry::Waiting {
        row: row.into(),
        worked: "✻ Worked for 0s".into(),
        settled: false,
    };
    let submitted = |line: &str, result: &[&str]| Entry::Submitted {
        line: line.into(),
        result: result.iter().map(|row| (*row).into()).collect(),
    };
    for (after, told) in [
        (Entry::Row("● Workflow(w.js)".into()), true),
        (
            submitted("/workflows", &["Resume the paused workflow"]),
            true,
        ),
        (submitted("Go on.", &[]), false),
        (submitted("Go on.", &["Read a.txt"]), false),
        (submitted("/quick-one", &[]), false),
        (Entry::Row("✻ Worked for 2s".into()), false),
    ] {
        let transcript = [submitted("Run 1.", &[]), waiting(), after];
        assert_eq!(still_waits(&transcript, row), told, "{:?}", transcript[2]);
    }
    let other = "✻ Waiting for 2 dynamic workflows to finish";
    assert!(!still_waits(&[waiting()], other));
}
