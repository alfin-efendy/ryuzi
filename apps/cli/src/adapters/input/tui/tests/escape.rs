//! The same Escape with and without a backlog of worker events.
use super::*;
use crate::domain::action::Outcome;
use Case::*;
use First::*;
use Next::*;
use When::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    Write,
    Read,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    Bash,
    Search,
    Ask,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    During,
    Between,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    BeforeDispatch,
    BashBetween,
    PendingQuestion,
    DirectoryWaiting,
    BeforeToolUse,
    BeforeRunning,
    InBash,
    Recorded,
    PreKey,
    Polled,
    Waiting,
    EarlierKey,
    ActualPoll,
    SoleFile,
    FinalFile,
    AskSearch,
    RuleSearch,
    BashReturned,
    WebReturned,
    DirectoryAgain,
    BehindCommand,
    Move,
    Exited,
    Directory,
    Refusal,
    Batch(First, Next, When),
}

const FILE: &str = r"D:\p\ws\a.txt";
const CREATED: &str = r"D:\p\ws\b.txt";

impl Case {
    fn calls(self) -> Vec<Content> {
        match self {
            Batch(first, second, _) => vec![
                match first {
                    Write => write_call("a", CREATED, "after"),
                    Read => read_call("a", FILE),
                },
                match second {
                    Bash => bash_call("b", "echo b", "Print b"),
                    Search => bird_search(),
                    Ask => bash_call("b", "mkdir marker", "Create marker"),
                },
            ],
            BashBetween => vec![
                bash_call("a", "echo a", "Print a"),
                bash_call("b", "echo b", "Print b"),
            ],
            PendingQuestion => vec![
                write_call("a", CREATED, "after"),
                bash_call("b", "mkdir marker", "Create marker"),
            ],
            SoleFile | ActualPoll => vec![write_call("a", CREATED, "after")],
            FinalFile => vec![read_call("a", FILE), write_call("b", CREATED, "after")],
            AskSearch | RuleSearch => vec![write_call("a", CREATED, "after"), bird_search()],
            WebReturned => vec![bird_search()],
            Directory | DirectoryAgain | DirectoryWaiting => {
                vec![bash_call("a", "mkdir -p ../x", "Create x")]
            }
            Refusal => vec![bash_call("a", "mkdir marker", "Create marker")],
            Move => vec![bash_call("a", "echo a", "Print a"), bird_search()],
            _ => vec![bash_call("a", "echo a", "Print a")],
        }
    }

    fn policy(self) -> Policy {
        let launch = permission::Launch {
            allow: ["Bash(echo a)", "Bash(echo b)", "Write", "WebSearch"]
                .into_iter()
                .filter(|rule| self != AskSearch || *rule != "WebSearch")
                .map(|rule| Rule::parse(rule).unwrap())
                .collect(),
            ..Default::default()
        };
        Policy::new(&launch, &[], true)
    }

    fn hold(self, shell: &mut Shell<'_>, steps: &Steps, stale: bool) -> Sender<()> {
        let paint = |shell: &mut Shell<'_>| {
            shell.tick(Instant::now());
            shell.screen();
            shell.conversation.drawn();
        };
        let ready = at_step(steps, ToolStep::Ready);
        if stale && self == BeforeRunning {
            paint(shell);
        }
        if self == BeforeDispatch {
            if !stale {
                paint(shell);
            }
            return ready;
        }
        ready.send(()).unwrap();
        if matches!(
            self,
            Directory | DirectoryAgain | DirectoryWaiting | Refusal
        ) {
            let resume = at_step(steps, ToolStep::Question);
            paint(shell);
            if self == Refusal {
                return resume;
            }
            shell.key(Key::Char('2'));
            resume.send(()).unwrap();
        }
        if self == FinalFile {
            for step in [ToolStep::Running, ToolStep::Recorded, ToolStep::Answered] {
                at_step(steps, step).send(()).unwrap();
            }
        }
        let running = at_step(steps, ToolStep::Running);
        if !stale || matches!(self, Move | Exited | Polled | EarlierKey | PreKey | Waiting) {
            paint(shell);
        }
        if matches!(self, BeforeToolUse | BeforeRunning) {
            return running;
        }
        running.send(()).unwrap();
        match self {
            InBash => return at_step(steps, ToolStep::Bash),
            Move | Exited => {
                let step = if self == Move {
                    ToolStep::Bash
                } else {
                    ToolStep::Returned
                };
                let resume = at_step(steps, step);
                assert!(shell.conversation.move_drawn());
                shell.key(Key::CtrlB);
                if self == Exited && !stale {
                    return resume;
                }
                resume.send(()).unwrap();
            }
            SoleFile | FinalFile if stale => return at_step(steps, ToolStep::Returned),
            AskSearch | RuleSearch | BashReturned | WebReturned | Batch(_, _, During) => {
                // File effects have run and the mutation guard is still held.
                return at_step(steps, ToolStep::Returned);
            }
            _ => {}
        }
        let recorded = at_step(steps, ToolStep::Recorded);
        if matches!(
            self,
            Recorded | BehindCommand | Directory | DirectoryAgain | Exited
        ) || (!stale && matches!(self, Batch(..) | PreKey | Polled))
        {
            return recorded;
        }
        recorded.send(()).unwrap();
        let answered = at_step(steps, ToolStep::Answered);
        match self {
            SoleFile | FinalFile | Waiting | DirectoryWaiting if !stale => {
                paint(shell);
                return answered;
            }
            ActualPoll => {
                // The console polls Answered before dispatching the key.
                assert!(shell.poll(Instant::now(), true));
                return answered;
            }
            BashBetween | Batch(_, _, Between) | DirectoryWaiting => return answered,
            Polled => {
                shell.poll(Instant::now(), true);
            }
            _ => {}
        }
        answered.send(()).unwrap();
        match self {
            Move => {
                let running = at_step(steps, ToolStep::Running);
                if !stale {
                    paint(shell);
                }
                running
            }
            PendingQuestion => {
                let question = at_step(steps, ToolStep::Question);
                if !stale {
                    shell.poll(Instant::now(), true);
                }
                question
            }
            Waiting | PreKey | Polled | EarlierKey => {
                let handoff = at_step(steps, ToolStep::Handoff);
                if self == EarlierKey && stale {
                    shell.input_step(Instant::now(), |shell| shell.key(Key::CtrlEnd));
                    assert!(shell.has_prompts());
                }
                shell.poll(Instant::now(), true);
                handoff
            }
            _ => unreachable!(),
        }
    }

    fn replacement(self) -> bool {
        matches!(self, Waiting | EarlierKey | DirectoryWaiting)
    }

    fn outcome(self, rows: &[String], messages: &[Message], records: &[Record]) {
        assert_eq!(
            rows.iter().filter(|s| s.contains("Interrupted")).count(),
            1,
            "{self:?} {rows:?}"
        );
        let calls = self.calls();
        let Message::UserBlocks(blocks) = &messages[2] else {
            panic!("{messages:?}")
        };
        let kept = match self {
            BeforeDispatch | BeforeToolUse | BeforeRunning | InBash | Refusal => 0,
            FinalFile => 2,
            _ => 1,
        };
        assert_eq!(blocks.len(), calls.len() + usize::from(!self.replacement()));
        for (i, call) in calls.iter().enumerate() {
            let Content::ToolUse(call) = call else {
                unreachable!()
            };
            if i < kept {
                let Content::ToolResult(result) = &blocks[i] else {
                    panic!("{blocks:?}")
                };
                assert_eq!(result.tool_use_id, call.id);
                assert!(matches!(result.outcome, Outcome::Ran(_)));
                if call.name == "Bash" {
                    assert_eq!(result.content, "(Bash completed with no output)");
                }
            } else {
                assert_eq!(
                    blocks[i],
                    Content::ToolResult(ToolResult::not_run(&call.id, REJECTION))
                );
            }
        }
        assert_eq!(records.contains(&Record::QueuedRefusal), self == Refusal);
        let mut expected = journal::history(records);
        if self.replacement() {
            // fixtures/sessions/waiting-prompts-120x40.json, q-escape
            assert_eq!(
                messages.last(),
                Some(&crate::application::chat::replacement(
                    &["next".into()],
                    true
                ))
            );
        } else {
            let Message::UserBlocks(saved) = &mut expected[2] else {
                unreachable!()
            };
            assert_eq!(
                saved.pop(),
                Some(Content::Text(journal::INTERRUPTED.into()))
            );
            saved.push(Content::Text(format!("{}\n", journal::INTERRUPTED)));
            expected.push(user("next"));
        }
        if matches!(self, Directory | DirectoryAgain | DirectoryWaiting) {
            assert!(
                matches!(&messages[3], Message::System(update) if update.contains("Additional working directories added"))
            );
        }
        assert_eq!(messages, expected);
    }

    fn run(self, stale: bool, detailed: bool) -> (Vec<String>, Vec<Message>, Vec<Record>) {
        let mut boot = Boot::default();
        let (provider, release) = anthropic()
            .turns(vec![self.calls()])
            .scripted(vec![Delta::Text("Done.".into())], None);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            self.policy(),
            None,
            read_places(),
            vec![(FILE.into(), b"before".to_vec())],
            true,
        );
        let journal = WaitingJournal::default();
        shell.conversation.open_journal(
            Recorder::new(Box::new(journal.clone())),
            &Reopened::default(),
        );
        let steps = shell.conversation.hold_steps();
        shell.enter("A");
        if matches!(self, BehindCommand | Refusal) {
            shell.enter("/effort");
        }
        let waiting = self.replacement() || matches!(self, BehindCommand | Refusal);
        if waiting {
            shell.enter("next");
        }
        if detailed {
            shell.key(Key::CtrlO);
        }
        let resume = self.hold(&mut shell, &steps, stale);
        let resume = if self == DirectoryAgain {
            // Esc leaves the detailed transcript first, which the composer stands in again.
            escape_from(&mut shell, detailed);
            resume.send(()).unwrap();
            at_step(&steps, ToolStep::Answered).send(()).unwrap();
            let end = at_step(&steps, ToolStep::End);
            shell.enter("next");
            if detailed {
                shell.key(Key::CtrlO);
            }
            if !stale {
                shell.tick(Instant::now());
            }
            end
        } else {
            resume
        };
        drop(steps);
        let (control, _) = shell.conversation.turn_control();
        escape_from(&mut shell, detailed);
        let stopping = control.stopped();
        resume.send(()).unwrap();
        if matches!(self, RuleSearch | AskSearch) {
            assert!(
                stopping,
                "Escape during Write must stop the Turn before checking B"
            );
        }
        let release = self.replacement().then_some(release);
        if self.replacement() {
            // Snapshot the replacement before the first delta.
            assert!(shell.queue.is_empty());
            let until = Instant::now() + Duration::from_secs(10);
            while record.provider.requests().len() < 2 {
                assert!(Instant::now() < until);
                thread::yield_now();
            }
            shell.conversation.freeze_turn_clock();
        } else {
            finish_turn(&mut shell);
            assert_eq!(
                record.provider.requests().len(),
                1,
                "follow-up {self:?} {stale}"
            );
        }
        if shell.conversation.detailed() {
            shell.key(Key::CtrlO);
        }
        if matches!(self, Batch(..) | BeforeDispatch | PendingQuestion) {
            assert!(record.ran().is_empty(), "unexpected dispatch");
        }
        if self
            .calls()
            .iter()
            .any(|c| matches!(c, Content::ToolUse(t) if t.name == "Write"))
        {
            assert_eq!(record.file(CREATED).as_deref(), Some("after"));
        }
        let records = journal.records.lock().unwrap().clone();
        let queue = std::mem::take(&mut shell.queue);
        let rows = shell.screen();
        shell.enter("/cost");
        assert!(
            shell
                .screen()
                .iter()
                .any(|s| s.contains("anthropic-default:")),
            "usage"
        );
        shell.conversation.drawn();
        shell.key(Key::Esc);
        drop(release);
        if !self.replacement() {
            if waiting || self == DirectoryAgain {
                shell.queue = queue;
                shell.drain_queue(Instant::now());
            } else {
                shell.enter("next");
            }
        }
        finish_turn(&mut shell);
        let messages = record.provider.requests()[1].messages.clone();
        self.outcome(&rows, &messages, &records);
        if matches!(self, Waiting | EarlierKey) {
            let reopened = journal::reopen(journal.records.lock().unwrap().clone());
            let mut boot = Boot::default();
            let (mut replay, next) =
                tool_shell(&mut boot, vec![text("Done.")], self.policy(), None);
            let recorder = Recorder::reopened(Box::new(WaitingJournal::default()), &reopened);
            replay.transcript = replay.conversation.open_journal(recorder, &reopened);
            assert_eq!(shell.transcript, replay.transcript);
            shell.enter("after");
            replay.enter("after");
            finish_turn(&mut shell);
            finish_turn(&mut replay);
            // HEAD stores a text-only reply in blocks on reopen.
            let mut live = record.provider.requests()[2].messages.clone();
            assert_eq!(live[4], Message::Assistant("Done.".into()));
            live[4] = Message::AssistantBlocks(text("Done."));
            assert_eq!(live, next.provider.requests()[0].messages);
        } else if matches!(
            self,
            Batch(..) | Move | Exited | Recorded | PreKey | Polled | BehindCommand | Directory
        ) {
            let reopened = journal::reopen(records.clone());
            let mut boot = Boot::default();
            let (mut replay, next) = tool_shell_with(
                &mut boot,
                anthropic().turns(vec![text("Done.")]).shared(),
                self.policy(),
                None,
                read_places(),
                vec![],
                true,
            );
            let saved = WaitingJournal {
                checkpoints: vec![0],
                changes: journal.changes.clone(),
                ..Default::default()
            };
            replay.transcript = replay
                .conversation
                .open_journal(Recorder::reopened(Box::new(saved), &reopened), &reopened);
            let restored = replay.screen();
            replay.enter("next");
            finish_turn(&mut replay);
            let request = next.provider.requests()[0].messages.clone();
            // HEAD replays a rejected WebSearch with the generic title, and
            // does not display the standalone marker after a successful move.
            let mut expected = rows.clone();
            if matches!(self, Batch(_, Search, _) | Move) {
                let title = expected
                    .iter_mut()
                    .find(|r| r.starts_with("● Web Search"))
                    .unwrap();
                *title = "  No result recorded for 1 call".into();
            }
            if matches!(
                self,
                Exited | Recorded | PreKey | Polled | BehindCommand | Directory
            ) {
                expected
                    .iter_mut()
                    .find(|r| r.starts_with("∷ Interrupted"))
                    .unwrap()
                    .clear();
            }
            assert_eq!(restored, expected, "replay rows");
            // fixtures/sessions/esc-interrupt-resume-120x40.json
            let mut saved = messages.clone();
            let Message::UserBlocks(results) = &mut saved[2] else {
                unreachable!()
            };
            *results.last_mut().unwrap() = Content::Text(journal::INTERRUPTED.into());
            saved.insert(saved.len() - 1, Message::AssistantBlocks(text(NO_RESPONSE)));
            assert_eq!(request, saved, "replay request");
        }
        (rows, messages, records)
    }
}

#[test]
fn waiting_escape_keeps_returned_bash() {
    waiting_escape_keeps_result(
        BashReturned,
        ToolResult::ran("a", "(Bash completed with no output)", Some(false)),
    );
}

#[test]
fn waiting_escape_keeps_returned_web_search() {
    waiting_escape_keeps_result(
        WebReturned,
        ToolResult::ran("toolu_search", "WebSearch is unavailable.", Some(true)),
    );
}

fn waiting_escape_keeps_result(case: Case, expected: ToolResult) {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![case.calls(), text("Done.")],
        case.policy(),
        None,
    );
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    let steps = shell.conversation.hold_steps();
    shell.enter("A");
    let running = at_step(&steps, ToolStep::Running);
    drop(steps);
    shell.enter("next");
    // Hold the returned result before its append. If replacement must wait
    // for the append, close_results releases the worker on contention.
    let (entered, paused) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    shell.conversation.pause_file(
        release.clone(),
        crate::application::tools::FilePause {
            inside: true,
            entered,
            resume,
        },
    );
    running.send(()).unwrap();
    paused.recv_timeout(Duration::from_secs(10)).unwrap();
    shell.key(Key::Esc);
    let _ = release.send(());
    finish_turn(&mut shell);
    assert!(shell.queue.is_empty());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let messages = &requests[1].messages;
    assert_eq!(messages.len(), 4);
    assert_eq!(
        messages[2],
        Message::UserBlocks(vec![Content::ToolResult(expected)])
    );
    // fixtures/sessions/waiting-prompts-120x40.json, q-escape
    assert_eq!(
        messages[3],
        Message::UserBlocks(vec![
            Content::Text("[Request interrupted by user]\n".into()),
            Content::Text("next".into()),
        ])
    );
    assert_eq!(
        journal::history(&journal.records.lock().unwrap())[..4],
        *messages
    );
}

#[test]
fn escape_pairs() {
    let mut cases = vec![
        BeforeDispatch,
        BashBetween,
        PendingQuestion,
        DirectoryWaiting,
        EarlierKey,
        ActualPoll,
        SoleFile,
        FinalFile,
        AskSearch,
        RuleSearch,
        BashReturned,
        WebReturned,
        DirectoryAgain,
        BeforeToolUse,
        BeforeRunning,
        InBash,
        Recorded,
        PreKey,
        Polled,
        Waiting,
        BehindCommand,
        Move,
        Exited,
        Directory,
        Refusal,
    ];
    for first in [Write, Read] {
        for next in [Bash, Search, Ask] {
            for when in [During, Between] {
                cases.push(Batch(first, next, when));
            }
        }
    }
    for case in cases {
        for detailed in [false, true] {
            let stale = case.run(true, detailed);
            let current = case.run(false, detailed);
            assert_eq!(current, stale, "{case:?}, detailed={detailed}");
        }
    }
}
