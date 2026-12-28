//! A reply that stopped before it was finished, in the shell: the Turn says that it goes on, and
//! one it cannot go on from ends it with the reason instead of a completed Turn. The requests are
//! compared with the recording in tests/print/unfinished_reply.rs.
use super::*;
use crate::application::chat::Catalog;
use crate::application::retry::Interrupt;
use crate::domain::turn::{Event as Part, Reply};
use std::sync::atomic::{AtomicBool, Ordering};

/// How a reply ends.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Finished,
    Refused,
    /// Refused while a Bash call was streaming.
    RefusedInCall,
    /// Refused while a text was streaming, which the reply then does not hold.
    RefusedInText,
    /// Refused while its thinking was streaming.
    RefusedInThinking,
    /// Withdrawn: it stopped for a tool call and holds none.
    NoCall,
    /// Withdrawn while its thinking was streaming.
    NoCallInThinking,
    /// Its text arrives, but not its end until the gate opens or the Turn is interrupted.
    Held,
    /// It answers the follow-up of a blank reply that stopped at the output limit.
    FollowedUp,
}

/// A Provider whose n-th reply ends as `ends[n]` says, and as a finished one past them.
struct Steered {
    provider: Arc<Recording>,
    ends: Vec<End>,
    open: Arc<AtomicBool>,
}

impl Provider for Steered {
    fn id(&self) -> &str {
        self.provider.id()
    }

    fn name(&self) -> &str {
        self.provider.name()
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.provider.connect(key)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        stop: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let n = self.provider.requests().len();
        let end = self.ends.get(n).copied().unwrap_or(End::Finished);
        let mut reply = self.provider.stream(request, key, delta, event, stop)?;
        match end {
            End::Finished => {}
            End::NoCall | End::NoCallInThinking => {
                if end == End::NoCallInThinking {
                    thinks(delta);
                }
                reply.stop_reason = Some("tool_use".into());
            }
            End::FollowedUp => {
                let blank = Reply {
                    text: String::new(),
                    content: Vec::new(),
                    stop_reason: Some("max_tokens".into()),
                    ..reply.clone()
                };
                let follow_up = blank.follow_up(false).unwrap();
                reply = blank.followed_up(follow_up, reply);
            }
            End::Held => {
                while !self.open.load(Ordering::SeqCst) {
                    if stop.is_set() {
                        return Err(TurnError::Interrupted);
                    }
                    thread::sleep(Duration::from_millis(2));
                }
            }
            End::Refused | End::RefusedInCall | End::RefusedInText | End::RefusedInThinking => {
                match end {
                    End::RefusedInCall => delta(Delta::ToolStart("Bash".into())),
                    End::RefusedInText => delta(Delta::Text("Open half".into())),
                    End::RefusedInThinking => thinks(delta),
                    _ => {}
                }
                reply.refused = true;
                reply.stop_reason = Some("refusal".into());
            }
        }
        Ok(reply)
    }
}

/// Streams a thinking block that does not end.
fn thinks(delta: &mut dyn FnMut(Delta)) {
    delta(Delta::BlockStart { thinking: true });
    delta(Delta::Thinking("Withheld.".into()));
}

/// A shell whose Provider's replies end as told, with what a test reads and steers of it.
struct Steering<'a> {
    shell: Shell<'a>,
    provider: Arc<Recording>,
    judgement: Arc<Mutex<crate::application::tools::Judgement>>,
    open: Arc<AtomicBool>,
    ran: Arc<Mutex<Vec<String>>>,
}

impl Steering<'_> {
    /// Waits until the screen shows `text`, and gives its rows, joined.
    fn sees(&mut self, text: &str) -> String {
        self.shell.wait(|shell| drawn(shell).contains(text));
        drawn(&self.shell)
    }

    /// Interrupts the Turn and gives the history the next prompt's request would carry, read
    /// back from `journal`.
    fn interrupted(&mut self, journal: &WaitingJournal) -> String {
        self.shell.key(Key::Esc);
        self.shell.wait(|shell| !shell.conversation.busy());
        let records = journal.records.lock().unwrap().clone();
        format!("{:?}", journal::reopen(records).history)
    }
}

/// A shell with a journal whose Provider gives the replies `turns`, ended as `ends` says.
fn steered<'a>(
    boot: &'a mut Boot,
    journal: &WaitingJournal,
    ends: &[End],
    turns: Vec<Vec<Content>>,
) -> Steering<'a> {
    let provider = anthropic().turns(turns).shared();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let open: Arc<AtomicBool> = Arc::default();
    let steered = Steered {
        provider: provider.clone(),
        ends: ends.to_vec(),
        open: open.clone(),
    };
    let mut chat = Chat::new(vec![Arc::new(steered)], Box::new(store));
    chat.login("anthropic").unwrap();
    let ran: Arc<Mutex<Vec<String>>> = Arc::default();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held: None,
        files: Arc::default(),
        ended: Arc::default(),
    });
    let actions = Actions::new(allow_bash(), read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let judgement = actions.judgement();
    let conversation = talk(chat)
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.transcript.clear();
    Steering {
        shell,
        provider,
        judgement,
        open,
        ran,
    }
}

/// The rows of `shell`'s screen, joined.
fn drawn(shell: &Shell<'_>) -> String {
    let rows = shell.screen();
    let rows: Vec<_> = rows.iter().map(|row| row.trim()).collect();
    rows.join(" ")
}

#[test]
fn a_refused_reply_says_that_the_turn_goes_on() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Half a repo"), text("The whole report.")];
    let mut steering = steered(&mut boot, &journal, &[End::Refused], turns);
    steering.shell.prompt("Report.");
    let screen = drawn(&steering.shell);
    let notice = "safeguards stopped the response above · continuing once with that noted";
    let (above, below) = screen.split_once(notice).expect(&screen);
    assert!(above.contains("Half a repo"), "{screen}");
    assert!(below.contains("The whole report."), "{screen}");
    assert_eq!(steering.provider.requests().len(), 2);
    // The next prompt's request holds what the Turn left, live and reopened.
    let reopened = journal::reopen(journal.records.lock().unwrap().clone());
    assert!(reopened.repairs.is_empty());
    steering.shell.prompt("Next.");
    let sent = steering.provider.requests()[2].messages.clone();
    assert_eq!(sent[..sent.len() - 1], reopened.history);
}

/// The text that followed a blank reply up after a tool round is part of what the next request
/// and a resumed Session send, behind the results, and of no transcript.
#[test]
fn a_follow_up_after_a_tool_round_stays_in_the_history_and_out_of_the_transcript() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let call = bash_call("t1", "echo a", "Print a marker");
    let turns = vec![vec![call], text("The report."), text("After.")];
    let ends = [End::Finished, End::FollowedUp];
    let mut steering = steered(&mut boot, &journal, &ends, turns);
    steering.shell.prompt("Report.");
    assert!(!drawn(&steering.shell).contains("Output token limit"));
    let reopened = journal::reopen(journal.records.lock().unwrap().clone());
    assert!(reopened.repairs.is_empty());
    let told = "<system-reminder>\nOutput token limit hit.";
    assert!(
        matches!(&reopened.history[2], Message::UserBlocks(blocks)
            if matches!(blocks.as_slice(), [Content::ToolResult(_), Content::Text(text)]
                if text.starts_with(told))),
        "{:?}",
        reopened.history
    );
    steering.shell.prompt("Next.");
    let sent = steering.provider.requests()[2].messages.clone();
    assert_eq!(sent[..sent.len() - 1], reopened.history);

    let mut resumed = Boot::default();
    let mut resumed = steered(&mut resumed, &WaitingJournal::default(), &[], vec![]);
    let recorder = Recorder::reopened(Box::new(WaitingJournal::default()), &reopened);
    let shell = &mut resumed.shell;
    shell.transcript = shell.conversation.open_journal(recorder, &reopened);
    let screen = drawn(shell);
    assert!(screen.contains("The report."), "{screen}");
    assert!(!screen.contains("Output token limit"), "{screen}");
}

#[test]
fn a_second_refused_reply_shows_why_the_turn_failed() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Half a repo"), text("Half again"), text("Here.")];
    let mut steering = steered(&mut boot, &journal, &[End::Refused; 2], turns);
    steering.shell.prompt("Report.");
    let screen = drawn(&steering.shell);
    assert!(
        screen.contains("safeguards flagged this message"),
        "{screen}"
    );
    assert!(
        screen.contains("Try rephrasing the request in a new session"),
        "{screen}"
    );
    assert_eq!(steering.provider.requests().len(), 2);
    let records = journal.records.lock().unwrap().clone();
    assert!(
        matches!(records.last(), Some(Record::TurnError { text, .. })
            if text.contains("safeguards flagged this message")),
        "{records:#?}"
    );
    let reopened = journal::reopen(records);
    assert!(reopened.repairs.is_empty());
    steering.shell.prompt("Next.");
    let sent = steering.provider.requests()[2].messages.clone();
    assert_eq!(sent[..sent.len() - 1], reopened.history);
}

/// Esc after a withdrawn reply: its text was on the screen, but it is not taken for text of the
/// reply interrupted.
#[test]
fn an_interruption_does_not_bring_a_withdrawn_reply_back() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Now the report."), text("Half of it")];
    let mut steering = steered(&mut boot, &journal, &[End::NoCall, End::Held], turns);
    steering.shell.enter("Report.");
    let screen = steering.sees("Half of it");
    assert!(screen.contains("asking for the call again"), "{screen}");
    assert!(screen.contains("Now the report."), "{screen}");
    let history = steering.interrupted(&journal);
    assert!(history.contains("Half of it"), "{history}");
    assert!(!history.contains("Now the report."), "{history}");
}

/// Esc after a reply refused in the middle of a text: the next request did not hold that text
/// (main-refusal-open-text-1), and neither does the reply interrupted.
#[test]
fn an_interruption_does_not_bring_a_cut_text_back() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![text("Whole."), text("Gamma")];
    let ends = [End::RefusedInText, End::Held];
    let mut steering = steered(&mut boot, &journal, &ends, turns);
    steering.shell.enter("Report.");
    let screen = steering.sees("Gamma");
    assert!(screen.contains("Open half"), "{screen}");
    let sent = format!("{:?}", steering.provider.requests()[1].messages);
    assert!(sent.contains("Whole.") && !sent.contains("Open half"));
    let history = steering.interrupted(&journal);
    assert_eq!(history.matches("Whole.").count(), 1, "{history}");
    assert!(history.contains("Gamma"), "{history}");
    assert!(!history.contains("Open half"), "{history}");
}

/// The notice stands below the calls that ran before the reply it is about, also when that reply
/// left nothing on the screen.
#[test]
fn the_notice_stands_below_the_calls_before_it() {
    for end in [End::Refused, End::NoCall] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let call = bash_call("t1", "echo a", "Print a marker");
        let turns = vec![
            vec![Content::Text("Alpha.".into()), call],
            vec![],
            text("The report."),
        ];
        let mut steering = steered(&mut boot, &journal, &[End::Finished, end], turns);
        steering.shell.prompt("Report.");
        let screen = drawn(&steering.shell);
        let at = |text: &str| {
            screen
                .find(text)
                .unwrap_or_else(|| panic!("{text}: {screen}"))
        };
        assert!(at("Alpha.") < at("Ran 1 shell command"), "{screen}");
        assert!(at("Ran 1 shell command") < at("response above"), "{screen}");
        assert!(at("response above") < at("The report."), "{screen}");
    }
}

/// A reply that stopped in the middle of its thinking leaves the rows of the next one in their
/// order: the end of that one's text is not taken for the end of the thinking.
#[test]
fn a_cut_thinking_block_leaves_the_next_reply_in_order() {
    for end in [End::RefusedInThinking, End::NoCallInThinking] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let call = bash_call("t1", "echo a", "Print a marker");
        let turns = vec![
            vec![],
            vec![Content::Text("Alpha.".into()), call],
            text("The report."),
        ];
        let mut steering = steered(&mut boot, &journal, &[end], turns);
        steering.shell.prompt("Report.");
        let screen = drawn(&steering.shell);
        let at = |text: &str| {
            screen
                .find(text)
                .unwrap_or_else(|| panic!("{text}: {screen}"))
        };
        assert!(at("response above") < at("Alpha."), "{screen}");
        assert!(at("Alpha.") < at("Ran 1 shell command"), "{screen}");
        assert!(at("Ran 1 shell command") < at("The report."), "{screen}");
    }
}

/// Nor does such a block take the text of the replies after it out of the history at Esc.
#[test]
fn an_interruption_keeps_the_text_after_a_cut_thinking_block() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![vec![], text("Whole."), text("Gamma")];
    let ends = [End::NoCallInThinking, End::Refused, End::Held];
    let mut steering = steered(&mut boot, &journal, &ends, turns);
    steering.shell.enter("Report.");
    steering.sees("continuing once");
    // The third reply arrives; with its text taken for a thinking block's, the screen has no Gamma.
    let provider = steering.provider.clone();
    steering.shell.wait(|_| provider.requests().len() == 3);
    for _ in 0..20 {
        steering.shell.tick(Instant::now());
        thread::sleep(Duration::from_millis(5));
    }
    let history = steering.interrupted(&journal);
    for text in ["Whole.", "Gamma"] {
        assert_eq!(history.matches(text).count(), 1, "{history}");
    }
}

/// Esc in a later reply of a Turn with a withdrawn one keeps the text that had arrived, as it does
/// without one.
#[test]
fn an_interruption_keeps_the_text_after_a_withdrawn_reply() {
    for withdrawn in [false, true] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let says = |words: &str, id: &str| {
            let call = bash_call(id, &format!("echo {id}"), "Print a marker");
            vec![Content::Text(words.into()), call]
        };
        let mut turns = vec![says("Alpha.", "a"), says("Beta.", "b"), text("Gamma")];
        let mut ends = vec![End::Finished, End::Finished, End::Held];
        if withdrawn {
            turns.insert(1, text("Withdrawn."));
            ends.insert(1, End::NoCall);
        }
        let mut steering = steered(&mut boot, &journal, &ends, turns);
        steering.shell.enter("Report.");
        steering.sees("Gamma");
        let history = steering.interrupted(&journal);
        assert!(history.contains("Gamma"), "{withdrawn}: {history}");
        assert!(!history.contains("Withdrawn."), "{history}");
    }
}

/// A call of a refused reply does not run, whole or cut, and no row says that it does while the
/// next request is out: a whole one leaves the rows of a call that did not run, a cut one none.
#[test]
fn a_refused_replys_call_leaves_no_running_row() {
    let whole = vec![
        Content::Text("Now.".into()),
        bash_call("t1", "echo secret", "Print a marker"),
    ];
    for (end, reply) in [(End::Refused, whole), (End::RefusedInCall, text("Now."))] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let turns = vec![reply, text("The report.")];
        let mut steering = steered(&mut boot, &journal, &[end, End::Held], turns);
        steering.shell.enter("Report.");
        let screen = steering.sees("The report.");
        assert!(!screen.contains("Running"), "{screen}");
        let not_run = screen.contains("Did not run 1 call");
        assert_eq!(not_run, end == End::Refused, "{screen}");
        steering.open.store(true, Ordering::SeqCst);
        steering.shell.wait(|shell| !shell.conversation.busy());
        assert!(steering.ran.lock().unwrap().is_empty());
        assert_eq!(steering.provider.requests().len(), 2);
    }
}

/// A tick of a dynamic /loop that failed this way keeps its loop, as one whose request failed.
#[test]
fn a_loop_goes_on_after_a_tick_refused_twice() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let input = serde_json::json!({
        "delaySeconds": 60, "reason": "Watching.", "prompt": "check the build"
    });
    let wake = Content::ToolUse(ToolUse {
        id: "wake".into(),
        name: "ScheduleWakeup".into(),
        input: input.as_object().unwrap().clone(),
    });
    let turns = vec![
        vec![wake],
        text("Scheduled."),
        text("Half"),
        text("Half again"),
    ];
    let ends = [End::Finished, End::Finished, End::Refused, End::Refused];
    let mut steering = steered(&mut boot, &journal, &ends, turns);
    steering.shell.prompt("Watch the build.");
    crate::application::tools::judged(&steering.judgement).due_wake_ups();
    steering.shell.tick(Instant::now());
    let provider = steering.provider.clone();
    steering
        .shell
        .wait(|shell| provider.requests().len() == 4 && !shell.conversation.busy());
    let left = crate::application::tools::judged(&steering.judgement).cancel_wake_ups();
    assert_eq!(left, 1);
}
