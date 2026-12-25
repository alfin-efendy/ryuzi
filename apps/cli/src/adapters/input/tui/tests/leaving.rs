//! Left on an empty composer, which leaves the Session for the agent view, where it does not or
//! not yet (fixtures/background/agent-view-actions-120x40.json; the refusals by static reading of
//! chunk-7efwbsvy.js). What it opens is checked in tests/terminal_agents.rs and tests/background.

use super::*;
use crate::adapters::output::daemon;
use crate::domain::background::Launch;

/// Stands in for the background service: it refuses the Session and says which it was asked for.
fn refused(_: &Path, launch: &Launch) -> Result<daemon::Accepted, String> {
    Err(launch.to_json().to_string())
}

/// The Session that the service is asked for once the shell is left, which it refuses.
fn asked_for(shell: &mut Shell) -> Launch {
    let until = Instant::now() + Duration::from_secs(10);
    while shell.conversation.modal() {
        assert!(Instant::now() < until, "no answer: {:#?}", shell.screen());
        assert_eq!(shell.conversation.handed_off(&mut shell.transcript), None);
        thread::sleep(Duration::from_millis(2));
    }
    let why = (shell.transcript.iter().rev()).find_map(|entry| match entry {
        Entry::Notice(why) => why.strip_prefix("Couldn't open the agent view: "),
        _ => None,
    });
    let launch = serde_json::from_str(why.expect("the service's reason")).unwrap();
    Launch::from_json(&launch).unwrap()
}

/// What names the job of `launch`, and the last reply it says.
fn named(launch: &Launch) -> (&str, Option<&str>) {
    let handed = launch.handed.as_ref().unwrap();
    (&handed.intent, handed.reply.as_deref())
}

/// `shell-empty`, `draft-left` and `draft-typed`: within a draft the key moves the cursor.
#[test]
fn left_moves_the_cursor_in_a_draft() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    for key in [Key::Char('a'), Key::Char('b'), Key::Char('c'), Key::Left] {
        shell.key(key);
    }
    shell.key(Key::Char('X'));
    assert_eq!(shell.composer.draft().text(), "abXc");
    assert!(!shell.conversation.modal());
    assert_eq!(shell.transcript, []);
}

/// While a tool call runs the key only says that the Session leaves once the call has ended
/// (`shell-tool`), once however often it is pressed. A draft begun since keeps the Session here.
#[cfg(windows)]
#[test]
fn left_waits_for_the_running_tool_call() {
    let scratch = Scratch::new("left-tool");
    let mut boot = Boot::default();
    let (mut shell, _folder) = foreground_shell(&mut boot, &scratch.0);
    shell.key(Key::Left);
    shell.key(Key::Left);
    let waits = "∷ Backgrounding after the current tool finishes…";
    let said = |shell: &Shell| shell.screen().iter().filter(|row| *row == waits).count();
    assert_eq!(said(&shell), 1, "{:#?}", shell.screen());
    assert!(!shell.conversation.leaves_now());
    assert!(!shell.conversation.modal());
    std::fs::write(scratch.0.join("release"), "").unwrap();
    shell.take_until(|shell| shell.conversation.leaves_now());
    // The Turn waits where it is: no request follows the call's result here.
    assert!(shell.conversation.turn_running());
    shell.key(Key::Char('x'));
    shell.leave_for_agents();
    assert!(!shell.conversation.modal());
    let kept = "Cannot open agents — you have unsent text in the input. Send it or clear it first (double-tap esc clears).";
    assert_eq!(shell.transcript.last(), Some(&Entry::Notice(kept.into())));
    shell.wait(|shell| !shell.conversation.busy());
}

/// Prompts that wait for the running Turn would not go with the Session.
#[cfg(windows)]
#[test]
fn left_keeps_a_session_with_queued_prompts() {
    let scratch = Scratch::new("left-queue");
    let mut boot = Boot::default();
    let (mut shell, _folder) = foreground_shell(&mut boot, &scratch.0);
    shell.enter("Later.");
    assert_eq!(shell.queue.len(), 1);
    shell.key(Key::Left);
    assert!(!shell.conversation.modal());
    let kept = "Cannot open agents — 1 queued command would be lost. Run or clear it first.";
    assert_eq!(shell.transcript.last(), Some(&Entry::Notice(kept.into())));
    std::fs::write(scratch.0.join("release"), "").unwrap();
    shell.wait(|shell| !shell.conversation.busy());
}

/// `named` and `shell-only`: the job is named after the conversation's last prompt. A conversation
/// without a prompt goes along unnamed, and one that Ryuzi's commands alone fill does not.
#[test]
fn the_job_is_named_after_the_last_prompt() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &["FIRST_REPLY", "SECOND_REPLY"]);
    shell.conversation.service = refused;
    shell.enter("/status");
    shell.key(Key::Esc);
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert_eq!((launch.resumed, launch.handed), (None, None));
    for prompt in ["FIRST_PROMPT", "SECOND_PROMPT"] {
        shell.prompt(prompt);
    }
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(launch.resumed.is_some());
    assert_eq!(named(&launch), ("SECOND_PROMPT", Some("SECOND_REPLY")));

    let mut boot = Boot::default();
    let turns = vec![text("BANG_REPLY")];
    let (mut shell, _record) = tool_shell(&mut boot, turns, allow_bash(), None);
    shell.conversation.service = refused;
    shell.prompt("!echo BANG_RAN");
    shell.wait(|shell| !shell.conversation.busy());
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(launch.resumed.is_some());
    assert_eq!(named(&launch), ("(backgrounded)", Some("BANG_REPLY")));
}
