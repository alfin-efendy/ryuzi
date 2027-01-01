//! The engine's launcher of background sub-agents (f12-background-and-delegated-work/38): two
//! sub-agents a shell Turn queued run on threads of their own, across a request of the main
//! conversation, each with its own Actions and cancellation handle.

use std::collections::HashMap;

use super::*;
use crate::application::chat::{Catalog, Request};
use crate::application::driver::launcher::{
    Asked, ChildRequest, Completion, Follows, Handed, Launcher, Nesting, Outcome, Resuming,
    Transcript,
};
use crate::application::tools::messaging::{Inbox, Status};
use crate::application::tools::team::Team;
use crate::application::tools::RecordDetail;
use crate::domain::permission::{Kind, Source};
use crate::domain::turn::{self, Timeline};

/// A reply's blocks and its usage.
type Replied = (Vec<Content>, Usage);

#[test]
fn launching_keeps_the_answering_context_for_a_fork() {
    let provider = priced_provider(vec![]);
    let mut chat = signed_in(&provider);
    let mut outgoing = chat.submit("Launch.").unwrap();
    Arc::make_mut(&mut outgoing.request.context)
        .reminders
        .push("parent".into());
    let child = outgoing.launching().unwrap();
    assert_eq!(
        child.request.context.reminders,
        outgoing.request.context.reminders
    );
}

#[test]
fn closing_print_mode_ends_a_held_request_even_with_actions_still_shared() {
    held_print_request(Stop::Exit);
}

#[test]
fn task_stop_cancels_a_running_print_agent_without_a_late_notification() {
    held_print_request(Stop::Task);
}

#[test]
fn interrupting_print_mode_ends_the_main_and_child_requests() {
    held_print_request(Stop::Interrupt);
}

#[test]
fn stopping_a_print_agent_stops_its_adopted_descendants() {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let outer = provider.conversation("Outer.");
    let inner = provider.conversation("Inner.");
    let _leaf = provider.conversation("Leaf.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = print_actions(&ran);
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    main.send((vec![agent("outer", "Outer", "Outer.")], Usage::default()))
        .unwrap();
    main.send((vec![text("Done.")], Usage::default())).unwrap();
    for (sender, name) in [(&outer, "Inner"), (&inner, "Leaf")] {
        let launch = call(
            name,
            "Agent",
            serde_json::json!({
                "description": name, "prompt": format!("{name}."), "run_in_background": true
            }),
        );
        sender.send((vec![launch], Usage::default())).unwrap();
    }
    let (_, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "Launch.",
        actions.clone(),
        Options::default(),
    );
    result.unwrap();
    let held = ["Outer.", "Inner.", "Leaf."]
        .map(|name| provider.conversations.lock().unwrap()[name].clone());
    until(|| {
        provider.sent("Outer.") == 2
            && provider.sent("Inner.") == 2
            && held.iter().all(|gate| gate.try_lock().is_err())
    });
    {
        let mut actions = actions.lock().unwrap();
        assert!(actions.notification().is_none());
        let tasks: Vec<_> = actions.agents.active().cloned().collect();
        assert_eq!(tasks.len(), 3);
        for (i, task) in tasks.iter().enumerate() {
            let launched = task.launched.as_ref().unwrap();
            assert_eq!(launched.depth, i + 1);
            assert_eq!(
                launched.parent.as_ref(),
                i.checked_sub(1).map(|p| &tasks[p].task.id)
            );
        }
        actions.agents.stop(&tasks[0].task.id).unwrap();
        assert!(
            !actions.running(),
            "descendants of a stopped agent are still active"
        );
    }
    until(|| held.iter().all(|gate| gate.try_lock().is_ok()));
    drop(handle);
    let mut actions = actions.lock().unwrap();
    assert!(actions.notification().is_none());
    assert!(!actions.running());
}

#[test]
fn closing_the_shell_joins_its_held_sub_agent() {
    let provider = Arc::new(Loopback::default());
    let _held = provider.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let ((_, done, _), _asked) = launch_one(&provider, &mut handle, &actions, &ran);
    let gate = provider.conversations.lock().unwrap()["Say C."].clone();
    until(|| gate.try_lock().is_err());
    drop(handle);
    assert!(gate.try_lock().is_ok(), "request still pending at shutdown");
    assert_eq!(done.try_recv().unwrap().outcome, Outcome::Stopped);
    assert!(!actions.lock().unwrap().running());
}

/// Looks at a sub-agent every millisecond.
struct Often;

impl tools::agent::Pace for Often {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wait(&self, _: Duration, ended: &Receiver<()>) -> bool {
        ended.recv_timeout(Duration::from_millis(1)) == Err(RecvTimeoutError::Timeout)
    }
}

/// F12 R22: closing the shell ends a progress summary's request with its sub-agent, and none goes
/// out after it.
#[test]
fn closing_the_shell_ends_a_summary_request_in_flight() {
    const NOTES: &str = "<task>
Say C.
</task>";
    let provider = Arc::new(Loopback::default());
    let c = provider.conversation("Say C.");
    let _held = provider.conversation(NOTES);
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let summaries = tools::agent::Summaries::in_shell(|_| None).unwrap();
    let summaries = summaries.paced(Arc::new(Often));
    actions
        .lock()
        .unwrap()
        .set_progress_summaries(Some(summaries));
    let ((_, done, _), _asked) = launch_one(&provider, &mut handle, &actions, &ran);
    let search = serde_json::json!({"query": "select:TaskStop"});
    let round = vec![text("I look."), call("find", "ToolSearch", search)];
    c.send((round, Usage::default())).unwrap();
    let gate = provider.conversations.lock().unwrap()[NOTES].clone();
    until(|| provider.sent("Say C.") == 2 && gate.try_lock().is_err());
    let closing = Instant::now();
    drop(handle);
    assert!(
        closing.elapsed() < WAIT / 2,
        "shutdown waited for the summary"
    );
    assert!(gate.try_lock().is_ok(), "summary still pending at shutdown");
    assert_eq!(done.try_recv().unwrap().outcome, Outcome::Stopped);
    assert_eq!(provider.sent(NOTES), 1);
    assert!(!actions.lock().unwrap().running());
}

#[test]
fn closing_the_shell_joins_a_worker_while_the_main_turn_holds_actions() {
    let provider = Arc::new(Loopback::default());
    let _held = provider.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let ((_, done, _), _asked) = launch_one(&provider, &mut handle, &actions, &ran);
    let gate = provider.conversations.lock().unwrap()["Say C."].clone();
    until(|| gate.try_lock().is_err());

    // A Turn keeps this lock even while waiting for a reply from the Provider.
    let turn = actions.lock().unwrap();
    let (closed, closing) = mpsc::channel();
    let exit = thread::spawn(move || {
        drop(handle);
        closed.send(()).unwrap();
    });
    let joined = closing.recv_timeout(WAIT);
    drop(turn);
    exit.join().unwrap();
    joined.expect("shell shutdown waited for the main Turn to release Actions");
    assert!(gate.try_lock().is_ok());
    assert_eq!(done.try_recv().unwrap().outcome, Outcome::Stopped);
    let mut actions = actions.lock().unwrap();
    assert!(actions.notification().is_none());
    assert!(!actions.running());
}

#[test]
fn closing_the_shell_joins_the_other_worker_before_propagating_a_panic() {
    let first = Arc::new(Loopback::default());
    let second = Arc::new(Loopback::default());
    let replies = first.conversation("Say C.");
    let _held = second.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    handle.actions = Some(actions.clone());
    actions
        .lock()
        .unwrap()
        .set_subagent_limits(tools::agent::Limits {
            concurrent: 2,
            ..Default::default()
        });
    let ((_, failed, _), _) = launch_one(&first, &mut handle, &actions, &ran);
    let ((_, done, _), _) = launch_one(&second, &mut handle, &actions, &ran);
    let gate = second.conversations.lock().unwrap()["Say C."].clone();
    until(|| first.sent("Say C.") == 1 && gate.try_lock().is_err());

    // Disconnect the first Provider's reply channel. Its worker unwinds while
    // the other worker still holds its request and its place.
    drop(replies);
    assert_eq!(
        failed.recv_timeout(WAIT).unwrap_err(),
        RecvTimeoutError::Disconnected
    );
    {
        let mut actions = actions.lock().unwrap();
        actions.queue_subtask("Reuse", &[], "model").unwrap();
        assert!(actions.queue_subtask("Third", &[], "model").is_err());
    }
    let closed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(handle)));
    assert!(closed.is_err());
    assert!(
        !actions.lock().unwrap().running(),
        "shutdown left tasks active"
    );
    assert_eq!(done.try_recv().unwrap().outcome, Outcome::Stopped);
    assert!(gate.try_lock().is_ok());
    let mut actions = actions.lock().unwrap();
    actions.queue_subtask("First", &[], "model").unwrap();
    actions.queue_subtask("Second", &[], "model").unwrap();
    assert!(actions.queue_subtask("Third", &[], "model").is_err());
}

/// The outer agent's Agent tool runs a foreground sub-agent. Hold its request until
/// another, later background request has actually stalled.
#[test]
fn the_watchdog_defers_while_a_foreground_agent_tool_runs() {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let outer = provider.conversation("Outer.");
    let inner = provider.conversation("Inner.");
    let _held = provider.conversation("Held.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = print_actions(&ran);
    actions
        .lock()
        .unwrap()
        .set_subagent_limits(tools::agent::Limits {
            stall: Some(Duration::from_millis(500)),
            ..Default::default()
        });
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    main.send((vec![agent("outer", "Outer", "Outer.")], Usage::default()))
        .unwrap();
    outer
        .send((vec![agent("inner", "Inner", "Inner.")], Usage::default()))
        .unwrap();
    let submitted = handle.submit(turn(
        &mut chat,
        "Launch.",
        Some((actions.clone(), None)),
        &Kept::default(),
    ));
    until(|| provider.sent("Inner.") == 1);
    main.send((vec![agent("held", "Held", "Held.")], Usage::default()))
        .unwrap();
    main.send((vec![text("Done.")], Usage::default())).unwrap();
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    result.unwrap();
    let mut notices = Vec::new();
    until(|| {
        notices.extend(actions.lock().unwrap().notification_batch());
        notices
            .iter()
            .any(|n| n.ended.call == "held" && n.summary.contains("Agent stalled"))
    });
    let gate = provider.conversations.lock().unwrap()["Inner."].clone();
    assert!(
        gate.try_lock().is_err(),
        "the foreground tool was interrupted"
    );
    inner
        .send((vec![text("Inner done.")], Usage::default()))
        .unwrap();
    outer
        .send((vec![text("Outer done.")], Usage::default()))
        .unwrap();
    until(|| {
        notices.extend(actions.lock().unwrap().notification_batch());
        notices.len() == 2
    });
    assert!(notices[1].notice.contains("<result>Outer done.</result>"));
    assert_eq!(counted(&actions), (2, 2, 1));
}

/// The watchdog is a background sub-agent's: one on a thread of its own that its call waits for
/// may be silent for longer.
#[test]
fn the_watchdog_leaves_a_sub_agent_that_its_call_waits_for() {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let waits = provider.conversation("Waits.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = print_actions(&ran);
    {
        let mut actions = actions.lock().unwrap();
        let switches = tools::agent::Switches {
            auto_background: true,
            ..Default::default()
        };
        actions.enable_agents_with(&Default::default(), Vec::new(), None, switches);
        actions.set_subagent_limits(tools::agent::Limits {
            stall: Some(Duration::from_millis(100)),
            ..Default::default()
        });
    }
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    let input = serde_json::json!({"description": "Waits", "prompt": "Waits.",
        "run_in_background": false});
    main.send((vec![call("waits", "Agent", input)], Usage::default()))
        .unwrap();
    main.send((vec![text("Done.")], Usage::default())).unwrap();
    let submitted = handle.submit(turn(
        &mut chat,
        "Launch.",
        Some((actions, None)),
        &Kept::default(),
    ));
    until(|| provider.sent("Waits.") == 1);
    std::thread::sleep(Duration::from_millis(500));
    waits
        .send((vec![text("Waited.")], Usage::default()))
        .unwrap();
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    let messages = format!("{:?}", result.unwrap().unwrap().messages);
    assert!(messages.contains("Waited."), "{messages}");
}

#[test]
fn interrupting_print_mode_releases_the_isolated_workers_lock_once() {
    held_print_request(Stop::IsolatedInterrupt);
}

enum Stop {
    Exit,
    Task,
    Interrupt,
    IsolatedInterrupt,
}

fn held_print_request(stop: Stop) {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let _held = provider.conversation("Say A.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let isolated = matches!(stop, Stop::IsolatedInterrupt);
    let interrupted = matches!(stop, Stop::Interrupt | Stop::IsolatedInterrupt);
    let ran = Ran {
        3: isolated,
        ..Ran::default()
    };
    let log = ran.0.clone();
    let actions = print_actions(&ran);
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    let mut launch = agent("a", "A", "Say A.");
    if let Content::ToolUse(call) = &mut launch {
        if isolated {
            call.input.insert("isolation".into(), "worktree".into());
        }
    }
    main.send((vec![launch], Usage::default())).unwrap();
    let interrupt = Interrupt::default();
    let mut launch = turn(
        &mut chat,
        "Launch.",
        Some((actions.clone(), None)),
        &Kept::default(),
    );
    launch.input.interrupt = Some(interrupt.clone());
    let submitted = handle.submit(launch);
    let waiting = provider.conversations.lock().unwrap()["Say A."].clone();
    until(|| provider.sent("Launch.") == 2 && waiting.try_lock().is_err());
    if interrupted {
        interrupt.set();
    } else {
        main.send((vec![text("Done.")], Usage::default())).unwrap();
    }
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    if interrupted {
        assert!(matches!(result, Err(TurnError::Interrupted)));
    } else {
        result.unwrap();
    }
    if matches!(stop, Stop::Task) {
        chat.fail();
        let id = actions
            .lock()
            .unwrap()
            .agents
            .active()
            .next()
            .unwrap()
            .task
            .id
            .clone();
        let stop = call("stop", "TaskStop", serde_json::json!({"task_id":id}));
        let replies = provider.conversation("Stop.");
        replies.send((vec![stop], Usage::default())).unwrap();
        replies
            .send((vec![text("Stopped.")], Usage::default()))
            .unwrap();
        let (events, result, _, _) = limited(
            &mut handle,
            &mut chat,
            "Stop.",
            actions.clone(),
            Options::default(),
        );
        result.unwrap();
        assert_eq!(
            events.iter().filter(|event| *event == "Stopped").count(),
            1,
            "{events:?}"
        );
        until(|| waiting.try_lock().is_ok());
        assert!(!actions.lock().unwrap().running());
    }
    drop(handle);
    // A running request still holds its conversation's receiver.
    assert!(
        waiting.try_lock().is_ok(),
        "request still pending at shutdown"
    );
    assert!(
        !actions.lock().unwrap().running(),
        "task still active at shutdown"
    );
    assert!(actions.lock().unwrap().notification().is_none());
    assert_eq!(
        actions.lock().unwrap().listed_agents()[0].status,
        Status::Killed
    );
    if isolated {
        let log = log.lock().unwrap();
        let name = log[0].strip_prefix("locked ").unwrap();
        assert!(name.starts_with("agent-"));
        assert_eq!(&log[1..], &[format!("unlocked {name}")]);
    }
}

/// A conversation's replies, as the test hands them over.
type Replies = Sender<Replied>;

/// A conversation's replies, as its requests wait for them.
type Waiting = Arc<Mutex<Receiver<Replied>>>;

/// A Provider whose conversations wait for the replies the test hands them: a request belongs to
/// the conversation of its last prompt, the only prompt of a sub-agent's conversation, and takes
/// that conversation's next reply, with its usage, once the test sends it, unless the request is
/// interrupted first. A request's conversation is that of its last prompt, or of the words a
/// resumed sub-agent's prompt or a progress summary's notes hold, the longest of them.
#[derive(Default)]
struct Loopback {
    conversations: Mutex<HashMap<String, Waiting>>,
    requests: Mutex<Vec<String>>,
    /// The messages of each conversation's last request.
    last: Mutex<HashMap<String, Vec<Message>>>,
}

impl Loopback {
    /// Where the replies of the conversation of `prompt` come from.
    fn conversation(&self, prompt: &str) -> Replies {
        let (replies, waiting) = mpsc::channel();
        let waiting = Arc::new(Mutex::new(waiting));
        self.conversations
            .lock()
            .unwrap()
            .insert(prompt.into(), waiting);
        replies
    }

    /// How many requests of the conversation of `prompt` were sent.
    fn sent(&self, prompt: &str) -> usize {
        let requests = self.requests.lock().unwrap();
        requests.iter().filter(|sent| *sent == prompt).count()
    }
}

impl Provider for Loopback {
    fn id(&self) -> &str {
        "anthropic"
    }

    fn name(&self) -> &str {
        "Anthropic"
    }

    fn connect(&self, _: &Credential) -> Result<Catalog, String> {
        Ok(Catalog {
            models: Some(vec!["main-model".into()]),
            default: Some("main-model".into()),
        })
    }

    fn stream(
        &self,
        request: &Request,
        _: &Credential,
        _: &mut dyn FnMut(Delta),
        _: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sent = Instant::now();
        let prompt = (request.messages.iter().rev())
            .find_map(|message| match message {
                Message::User(prompt) => Some(prompt.clone()),
                _ => None,
            })
            .expect("a prompt");
        let conversations = self.conversations.lock().unwrap();
        let prompt = match conversations.get(&prompt) {
            Some(_) => prompt,
            None => (conversations.keys())
                .filter(|words| prompt.contains(words.as_str()))
                .max_by_key(|words| words.len())
                .expect("a conversation")
                .clone(),
        };
        let replies = conversations[&prompt].clone();
        drop(conversations);
        let messages = request.messages.clone();
        (self.last.lock().unwrap()).insert(prompt.clone(), messages);
        // Counted last: a test waits for the count and then reads the messages.
        self.requests.lock().unwrap().push(prompt.clone());
        let replies = replies.lock().unwrap();
        let (content, usage) = loop {
            if interrupt.is_set() {
                return Err(TurnError::Interrupted);
            }
            match replies.recv_timeout(Duration::from_millis(10)) {
                Ok(reply) => break reply,
                Err(RecvTimeoutError::Timeout) if sent.elapsed() >= WAIT => {
                    return Err(TurnError::Failed(format!("no reply for {prompt}")));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => panic!("no reply for {prompt}"),
            }
        };
        let text = (content.iter())
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let tool_use = (content.iter()).any(|block| matches!(block, Content::ToolUse(_)));
        let now = Instant::now();
        Ok(Reply {
            model: request.model.clone(),
            text,
            stop_reason: Some(if tool_use { "tool_use" } else { "end_turn" }.into()),
            refused: false,
            usage,
            timeline: Timeline {
                sent,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call: false,
            content,
        })
    }
}

/// An Agent call that launches a sub-agent described as `description` with `prompt`.
fn agent(id: &str, description: &str, prompt: &str) -> Content {
    call(
        id,
        "Agent",
        serde_json::json!({"description": description, "prompt": prompt}),
    )
}

/// A Bash call of `command`.
fn bash(id: &str, command: &str) -> Content {
    call(
        id,
        "Bash",
        serde_json::json!({"command": command, "description": "Run it"}),
    )
}

/// A reply's usage: `input` input and `output` output tokens.
fn used(input: u64, output: u64) -> Usage {
    Usage {
        input_tokens: input,
        output_tokens: output,
        ..Usage::default()
    }
}

/// The shell's Actions on `ran`, whose Agent calls launch background sub-agents.
fn launching(ran: &Ran) -> SharedActions<Ran> {
    shell_actions(ran)
}

/// Runs a Turn of `prompt` on `chat` with the shell's `actions` through `handle` to its end,
/// answering every question with yes: the `Outgoing` it hands on to the sub-agents it queued.
fn queue<E: Effects + Send + 'static>(
    handle: &mut Handle<E>,
    chat: &mut Chat,
    prompt: &str,
    actions: &SharedActions<E>,
) -> Arc<Outgoing> {
    let journal = Arc::new(Mutex::new(Recorder::new(Box::new(Kept::default()))));
    let submitted = handle.submit(turn_of(
        chat,
        prompt,
        Some((actions.clone(), None)),
        Some(journal),
    ));
    loop {
        match submitted.events.recv_timeout(WAIT).expect("an event") {
            Event::End { launch, result, .. } => {
                result.unwrap();
                chat.fail();
                return launch.expect("queued sub-agents");
            }
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::Ask(_, _, reply) | Event::Plan(_, reply) | Event::Collect(_, reply) => {
                reply.send(Answer::Yes).unwrap();
            }
            _ => {}
        }
    }
}

/// A launched sub-agent: its ID, its completion and its cancellation handle.
type Launched = (String, Receiver<Completion>, Cancel);

/// Launches every sub-agent `actions` hold queued with `launcher`, each on Effects that share
/// `ran`'s commands, asking on `ask`.
fn launch_all<E: Effects + Clone + Send + 'static>(
    launcher: &Launcher<E>,
    actions: &SharedActions<E>,
    ran: &E,
    ask: &Sender<Asked>,
) -> Vec<Launched> {
    let mut launched = Vec::new();
    loop {
        let next = ChildRequest::next(&mut actions.lock().unwrap(), || ran.clone());
        let Some((child, cancel)) = next else {
            return launched;
        };
        let task = child.task.task.id.clone();
        let (id, completion) = launcher.launch(child, ask.clone(), cancel.clone());
        assert_eq!(id, task);
        launched.push((id, completion, cancel));
    }
}

/// Waits until `done` holds.
fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

/// AC1: two sub-agents a shell Turn queued hold their requests while a request of the main
/// conversation runs to its end. One is cancelled; the other asks its Client on the permission
/// channel, gets its answer, runs a call that a rule added to the Session's live policy since its
/// launch allows without a question, and ends. Each gives one completion, and the main
/// conversation's Actions hold the notification of the one that ended and none of the cancelled.
#[test]
fn two_held_sub_agents_run_across_a_main_request_and_each_ends_once() {
    let provider = Arc::new(Loopback::default());
    let first = provider.conversation("Launch both.");
    let main = provider.conversation("Meanwhile.");
    // A gets no reply: its request stays held until it is cancelled.
    let _held = provider.conversation("Say A.");
    let b = provider.conversation("Say B.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let calls = vec![
        agent("call-a", "A", "Say A."),
        agent("call-b", "B", "Say B."),
    ];
    first.send((calls, Usage::default())).unwrap();
    first
        .send((vec![text("Launched.")], Usage::default()))
        .unwrap();
    let outgoing = queue(&mut handle, &mut chat, "Launch both.", &actions);
    let launcher = handle.launcher(&actions, outgoing);
    let (ask, asked) = mpsc::channel();
    let launched = launch_all(&launcher, &actions, &ran, &ask);
    let [(a_id, a_done, a_cancel), (b_id, b_done, _)] = &launched[..] else {
        panic!("two sub-agents launched: {}", launched.len());
    };
    assert_ne!(a_id, b_id);
    until(|| provider.sent("Say A.") == 1 && provider.sent("Say B.") == 1);
    let running: Vec<String> = (actions.lock().unwrap().agents.active())
        .map(|task| task.task.id.clone())
        .collect();
    assert_eq!(running, [a_id.clone(), b_id.clone()]);

    // Both requests stay held while the main conversation's request runs to its end.
    main.send((vec![text("Main reply.")], Usage::default()))
        .unwrap();
    let (seen, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "Meanwhile.",
        actions.clone(),
        Options::default(),
    );
    assert_eq!(
        result.unwrap().unwrap().reply.text,
        "Main reply.",
        "{seen:?}"
    );
    assert!(a_done.try_recv().is_err() && b_done.try_recv().is_err());

    a_cancel.stop();
    b.send((vec![bash("install", "npm install")], Usage::default()))
        .unwrap();
    b.send((vec![bash("test", "npm test")], Usage::default()))
        .unwrap();
    b.send((vec![text("B done.")], Usage::default())).unwrap();
    let (asking, event) = asked.recv_timeout(WAIT).expect("B's question");
    assert_eq!(&asking, b_id);
    let Event::Ask(call, question, reply) = event else {
        panic!("a permission question");
    };
    assert_eq!(call.id, "install");
    assert!(
        matches!(&question.ask,
        crate::domain::permission::Ask::Command(command) if command == "npm install"),
        "{:?}",
        question.ask
    );
    tools::judged(&actions.lock().unwrap().judgement())
        .policy
        .add(
            Kind::Allow,
            Rule::parse("Bash(npm test)").unwrap(),
            Source::Session,
        );
    reply.send(Answer::Yes).unwrap();

    let a_end = a_done.recv_timeout(WAIT).expect("A's completion");
    assert_eq!(a_end.outcome, Outcome::Stopped);
    let b_end = b_done.recv_timeout(WAIT).expect("B's completion");
    let Outcome::Completed(report) = &b_end.outcome else {
        panic!("{:?}", b_end.outcome);
    };
    assert_eq!(report.text, "B done.");
    assert_eq!(report.tool_uses, 2);
    // One terminal outcome each: the launcher sends nothing after it.
    assert!(a_done.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(b_done.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(asked.try_recv().is_err(), "the live rule allowed npm test");
    assert_eq!(*ran.0.lock().unwrap(), ["npm install", "npm test"]);
    assert_eq!(provider.sent("Say A."), 1);
    assert_eq!(provider.sent("Say B."), 3);

    let mut actions = actions.lock().unwrap();
    assert_eq!(actions.agents.active().count(), 0);
    let listed = actions.listed_agents();
    assert_eq!(listed[0].status, Status::Killed);
    assert_eq!(listed[1].status, Status::Completed);
    let told = actions.notification_batch();
    let ids: Vec<&str> = told.iter().map(|n| n.ended.task.id.as_str()).collect();
    assert_eq!(ids, [b_id.as_str()]);
    assert_eq!(told[0].summary, "Agent \"B\" finished");
}

/// f12-background-and-delegated-work/57 AC2: whichever comes first, a message while a
/// sub-agent's last reply is out or its end, the sub-agent is resumed with it once, and each of
/// its two runs gives one completion and one notification.
#[test]
fn a_message_and_a_sub_agents_end_in_either_order_resume_it_once() {
    for message_first in [true, false] {
        let provider = Arc::new(Loopback::default());
        let first = provider.conversation("Launch one.");
        let main = provider.conversation("Send.");
        let child = provider.conversation("Say C.");
        let resumed = provider.conversation("MARKER-57");
        let mut chat = signed_in_to(provider.clone());
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = launching(&ran);
        let input = serde_json::json!({"name": "c", "description": "C", "prompt": "Say C."});
        first
            .send((vec![call("call-c", "Agent", input)], Usage::default()))
            .unwrap();
        first
            .send((vec![text("Launched.")], Usage::default()))
            .unwrap();
        let outgoing = queue(&mut handle, &mut chat, "Launch one.", &actions);
        let launcher = handle.launcher(&actions, outgoing);
        let (ask, _asked) = mpsc::channel();
        let launched = launch_all(&launcher, &actions, &ran, &ask);
        let done = &launched[0].1;
        until(|| provider.sent("Say C.") == 1);
        let end = || {
            child
                .send((vec![text("C done.")], Usage::default()))
                .unwrap();
            done.recv_timeout(WAIT).expect("the first completion");
        };
        if !message_first {
            end();
        }
        let search = serde_json::json!({"query": "select:SendMessage"});
        let sent = serde_json::json!({"to": "c", "message": "MARKER-57"});
        for reply in [
            vec![call("find", "ToolSearch", search)],
            vec![call("send", "SendMessage", sent)],
            vec![text("Sent.")],
        ] {
            main.send((reply, Usage::default())).unwrap();
        }
        let (_, result, _, _) = limited(
            &mut handle,
            &mut chat,
            "Send.",
            actions.clone(),
            Options::default(),
        );
        result.unwrap();
        if message_first {
            end();
        }
        resumed
            .send((vec![text("C again.")], Usage::default()))
            .unwrap();
        let again = launch_all(&launcher, &actions, &ran, &ask);
        assert_eq!(again.len(), 1, "message first: {message_first}");
        assert_eq!(again[0].0, launched[0].0);
        let completion = again[0].1.recv_timeout(WAIT).expect("the next completion");
        let Outcome::Completed(report) = completion.outcome else {
            panic!("{:?}", completion.outcome);
        };
        assert_eq!(report.text, "C again.");
        assert!(launch_all(&launcher, &actions, &ran, &ask).is_empty());
        assert_eq!(provider.sent("Say C."), 1);
        assert_eq!(provider.sent("MARKER-57"), 1);
        assert_eq!(counted(&actions), (1, 1, 0));
        let told = actions.lock().unwrap().notification_batch();
        assert_eq!(told.len(), 2, "message first: {message_first}");
        assert!(told[0].notice.contains("<tool-use-id>call-c</tool-use-id>"));
        // A run that went on by itself names no call; one a later send resumed names the send.
        assert_eq!(
            told[1].notice.contains("<tool-use-id>"),
            !message_first,
            "{}",
            told[1].notice
        );
    }
}

/// f12-background-and-delegated-work/94 AC5 (sub-agent-messages-print.json, p-exchange and
/// p-bound; sub-agent-messages-120x40.json, t-userstop): two sub-agents that answer each other
/// are not bounded, as the comparator bounds them only behind a switch of its vendor's that is
/// off, 50 messages between one pair (chunk-debmregp.js `vRn`). The person's stop of one ends the
/// exchange: the other's next message starts nothing, and its end is all that is left to tell.
#[test]
fn two_sub_agents_that_answer_each_other_go_on_until_one_is_stopped() {
    const MESSAGES: usize = 60;
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let names = [("alpha", "Say A.", "beta"), ("beta", "Say B.", "alpha")];
    let sending = |from: &str, to: &str, n: usize| {
        let input = serde_json::json!({"to": to, "message": format!("{from} {n}")});
        call(&format!("{from}-{n}"), "SendMessage", input)
    };
    let replies = names.map(|(name, prompt, _)| {
        let input = serde_json::json!({"name": name, "description": name, "prompt": prompt});
        main.send((vec![call(name, "Agent", input)], Usage::default()))
            .unwrap();
        let replies = provider.conversation(prompt);
        let search = serde_json::json!({"query": "select:SendMessage"});
        let search = call("find", "ToolSearch", search);
        replies.send((vec![search], Usage::default())).unwrap();
        replies
    });
    main.send((vec![text("Done.")], Usage::default())).unwrap();
    // After the replies, so that it waits for the sub-agents' threads before those are dropped.
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = print_actions(&ran);
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    let (_, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "Launch.",
        actions.clone(),
        Options::default(),
    );
    result.unwrap();
    // Only now, for alpha runs before beta is launched.
    for ((name, _, to), replies) in names.iter().zip(&replies) {
        for n in 1..=MESSAGES {
            let sent = (vec![sending(name, to, n)], Usage::default());
            replies.send(sent).unwrap();
        }
    }
    // Each waits for its next reply once it has sent its last message.
    until(|| (names.iter()).all(|(_, prompt, _)| provider.sent(prompt) == MESSAGES + 2));
    let answered = |prompt: &str, call: &str| {
        let last = provider.last.lock().unwrap()[prompt].clone();
        let mut results = last.iter().flat_map(|message| match message {
            Message::UserBlocks(blocks) => blocks.clone(),
            _ => Vec::new(),
        });
        results.find_map(|block| match block {
            Content::ToolResult(result) if result.tool_use_id == call => Some(result.content),
            _ => None,
        })
    };
    for (name, prompt, _) in names {
        for n in 1..=MESSAGES {
            let answer = answered(prompt, &format!("{name}-{n}")).unwrap();
            assert!(answer.contains(r#""success":true"#), "{name} {n}: {answer}");
        }
    }
    {
        let mut actions = actions.lock().unwrap();
        assert_eq!(actions.notification_batch(), []);
        let listed = actions.listed_agents();
        let alpha = listed.iter().find(|a| a.name.as_deref() == Some("alpha"));
        let id = alpha.unwrap().id.clone();
        actions.agents.stop_by_person(&id).unwrap();
    }
    let [_, beta] = &replies;
    let one_more = sending("beta", "alpha", MESSAGES + 1);
    beta.send((vec![one_more], Usage::default())).unwrap();
    beta.send((vec![text("B done.")], Usage::default()))
        .unwrap();
    let mut told = Vec::new();
    until(|| {
        let mut actions = actions.lock().unwrap();
        told.extend(actions.notification_batch());
        !actions.running()
    });
    let refused = answered("Say B.", &format!("beta-{}", MESSAGES + 1)).unwrap();
    assert!(
        refused.contains("was stopped and was not resumed."),
        "{refused}"
    );
    let summaries: Vec<&str> = told.iter().map(|told| told.summary.as_str()).collect();
    assert_eq!(summaries, ["Agent \"beta\" finished"]);
    assert_eq!(provider.sent("Say A."), MESSAGES + 2);
}

/// f12-background-and-delegated-work/94 AC3 (sub-agent-senders-print.json, p-sender-stopped and
/// p-sender-stopped-child): a run that a sub-agent's message started is the main conversation's.
/// TaskStop of the sender leaves it running, and its end is told there, also when the sender
/// launched the recipient itself.
#[test]
fn a_run_that_a_message_started_outlives_its_sender() {
    for own_child in [false, true] {
        let provider = Arc::new(Loopback::default());
        let main = provider.conversation("Launch.");
        let alpha = provider.conversation("Say A.");
        let beta = provider.conversation("Say B.");
        let again = provider.conversation("MARKER-94");
        let launch = |name: &str, prompt: &str| {
            let input = serde_json::json!({"name": name, "description": name, "prompt": prompt,
                "run_in_background": true});
            call(&format!("call-{name}"), "Agent", input)
        };
        let mut launches = vec![launch("alpha", "Say A.")];
        match own_child {
            true => alpha.send((vec![launch("beta", "Say B.")], Usage::default())),
            false => {
                launches.push(launch("beta", "Say B."));
                Ok(())
            }
        }
        .unwrap();
        main.send((launches, Usage::default())).unwrap();
        main.send((vec![text("Done.")], Usage::default())).unwrap();
        let mut chat = signed_in_to(provider.clone());
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = print_actions(&ran);
        handle.actions = Some(actions.clone());
        handle.start_agents_at_launch(move || ran.clone(), || {});
        let (_, result, _, _) = limited(
            &mut handle,
            &mut chat,
            "Launch.",
            actions.clone(),
            Options::default(),
        );
        result.unwrap();
        // Only now: an end that comes while the Turn runs goes with the Turn's next request, and
        // is not told again after it.
        beta.send((vec![text("B done.")], Usage::default()))
            .unwrap();
        let mut told = Vec::new();
        let mut ends = |count: usize| {
            until(|| {
                told.extend(actions.lock().unwrap().notification_batch());
                told.len() >= count
            });
            (told.iter())
                .map(|told| (told.summary.clone(), told.ended.call.clone()))
                .collect::<Vec<_>>()
        };
        let first = ("Agent \"beta\" finished".to_owned(), "call-beta".to_owned());
        assert_eq!(ends(1), std::slice::from_ref(&first), "child: {own_child}");

        let search = serde_json::json!({"query": "select:SendMessage"});
        let sent = serde_json::json!({"to": "beta", "message": "MARKER-94"});
        for reply in [
            call("find", "ToolSearch", search),
            call("send", "SendMessage", sent),
        ] {
            alpha.send((vec![reply], Usage::default())).unwrap();
        }
        until(|| provider.sent("MARKER-94") == 1);
        let running = || -> Vec<Option<String>> {
            let mut actions = actions.lock().unwrap();
            let listed = actions.listed_agents();
            let running = listed.into_iter().filter(|a| a.status == Status::Running);
            running.map(|agent| agent.name).collect()
        };
        assert_eq!(running(), [Some("alpha".into()), Some("beta".into())]);
        {
            let mut actions = actions.lock().unwrap();
            let listed = actions.listed_agents();
            let alpha = listed.iter().find(|a| a.name.as_deref() == Some("alpha"));
            actions.agents.stop(&alpha.unwrap().id.clone()).unwrap();
        }
        assert_eq!(running(), [Some("beta".into())], "child: {own_child}");
        again
            .send((vec![text("B again.")], Usage::default()))
            .unwrap();
        let second = ("Agent \"beta\" finished".to_owned(), "send".to_owned());
        assert_eq!(ends(2), [first, second], "child: {own_child}");
        assert!(!actions.lock().unwrap().running());
    }
}

/// The shell's side of the Session's sub-agents: each is launched beside the Turn at its call, and
/// so is a run that the message of one of them starts.
struct Beside {
    handed: Receiver<Handed<Ran>>,
    resumed: Resuming<Ran>,
    ran: Ran,
    ask: Sender<Asked>,
    launched: Vec<(String, Inbox)>,
}

impl Beside {
    fn new(handle: &Handle<Ran>, ran: &Ran, ask: Sender<Asked>) -> Self {
        let (hand, handed) = mpsc::channel();
        let effects = ran.clone();
        let resumed = handle.hand_over_agents_at_launch(move || effects.clone(), hand);
        Beside {
            handed,
            resumed: resumed.expect("the Session's Actions"),
            ran: ran.clone(),
            ask,
            launched: Vec::new(),
        }
    }

    /// Launches what was handed over since.
    fn launch(&mut self, handle: &Handle<Ran>, actions: &SharedActions<Ran>) {
        for handed in self.handed.try_iter().collect::<Vec<_>>() {
            let task = &handed.child.task;
            let inbox = task.launched.as_ref().unwrap().inbox.clone();
            self.launched.push((task.shell.description.clone(), inbox));
            let ran = self.ran.clone();
            let child = handed.child.with_nesting(Nesting {
                effects: Arc::new(move || ran.clone()),
                main: None,
                resumed: Some(self.resumed.clone()),
                keep: None,
                ask: None,
                asker: None,
            });
            let launcher = handle.launcher(actions, handed.outgoing);
            launcher.launch(child, self.ask.clone(), handed.cancel);
        }
    }
}

/// f12-background-and-delegated-work/94 AC3 in the shell, where the main conversation's Turn
/// holds the Actions to its end: a sub-agent's message resumes a sibling that ended during that
/// Turn at once, and the sender hears of the end of the run it started in its next tool round, or
/// waits for it, all while the Turn goes on. The main conversation hears of the sibling's first
/// end and of the sender's.
#[test]
fn a_sub_agent_resumes_an_ended_sibling_beside_the_main_turn() {
    for waits in [false, true] {
        let provider = Arc::new(Loopback::default());
        let main = provider.conversation("Launch.");
        let alpha = provider.conversation("Say A.");
        let beta = provider.conversation("Say B.");
        let again = provider.conversation("MARKER-94");
        let told = provider.conversation("B again.");
        let launches = [("alpha", "Say A."), ("beta", "Say B.")].map(|(name, prompt)| {
            let input = serde_json::json!({"name": name, "description": name, "prompt": prompt});
            call(&format!("call-{name}"), "Agent", input)
        });
        main.send((launches.into(), Usage::default())).unwrap();
        let mut chat = signed_in_to(provider.clone());
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = shell_actions(&ran);
        handle.actions = Some(actions.clone());
        let (ask, _asked) = mpsc::channel();
        let mut beside = Beside::new(&handle, &ran, ask);
        let input = turn(
            &mut chat,
            "Launch.",
            Some((actions.clone(), None)),
            &Kept::default(),
        );
        let submitted = handle.submit(input);
        let mut until = |done: &dyn Fn(&Beside) -> bool| {
            until(|| {
                beside.launch(&handle, &actions);
                done(&beside)
            });
        };

        until(&|_| provider.sent("Say A.") == 1 && provider.sent("Say B.") == 1);
        beta.send((vec![text("B done.")], Usage::default()))
            .unwrap();
        until(&|beside| beside.launched.iter().any(|(_, inbox)| inbox.past()));
        let search = serde_json::json!({"query": "select:SendMessage"});
        let sent = serde_json::json!({"to": "beta", "message": "MARKER-94"});
        for reply in [
            call("find", "ToolSearch", search),
            call("send", "SendMessage", sent),
        ] {
            alpha.send((vec![reply], Usage::default())).unwrap();
        }
        until(&|_| provider.sent("MARKER-94") == 1);
        assert!(actions.try_lock().is_err(), "the Turn goes on");
        if waits {
            alpha
                .send((vec![text("A waits.")], Usage::default()))
                .unwrap();
            told.send((vec![text("A done.")], Usage::default()))
                .unwrap();
        }
        again
            .send((vec![text("B again.")], Usage::default()))
            .unwrap();
        if !waits {
            until(&|beside| beside.launched[2].1.past());
            for reply in [glob(), text("A done.")] {
                alpha.send((vec![reply], Usage::default())).unwrap();
            }
        }
        until(&|beside| {
            let alpha = beside.launched.iter().find(|(name, _)| name == "alpha");
            alpha.unwrap().1.past()
        });
        assert!(actions.try_lock().is_err(), "the Turn goes on");
        // Its last request, a Turn of its own where it waited.
        let last = provider.last.lock().unwrap()[if waits { "B again." } else { "Say A." }].clone();
        let end = match last.last() {
            Some(Message::User(end)) if waits => end,
            Some(Message::System(end)) if !waits => end,
            other => panic!("waits: {waits}: {other:?}"),
        };
        for said in ["B again.", "<tool-use-id>send</tool-use-id>"] {
            assert!(end.contains(said), "{said}: {end}");
        }

        main.send((vec![text("Done.")], Usage::default())).unwrap();
        loop {
            match submitted.events.recv_timeout(WAIT).expect("an event") {
                Event::End { result, .. } => break assert!(result.is_ok()),
                Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
                _ => {}
            }
        }
        until(&|_| actions.lock().unwrap().agents.active().count() == 0);
        let ends = actions.lock().unwrap().notification_batch();
        let ends: Vec<(&str, &str)> = (ends.iter())
            .map(|told| (told.summary.as_str(), told.ended.call.as_str()))
            .collect();
        let beta = ("Agent \"beta\" finished", "call-beta");
        let alpha = ("Agent \"alpha\" finished", "call-alpha");
        assert_eq!(ends.len(), 2, "waits: {waits}: {ends:?}");
        assert!(ends.contains(&beta) && ends.contains(&alpha), "{ends:?}");
        assert!(!actions.lock().unwrap().running(), "waits: {waits}");
        let listed = actions.lock().unwrap().listed_agents();
        let statuses: Vec<Status> = listed.iter().map(|agent| agent.status).collect();
        assert_eq!(statuses, [Status::Completed, Status::Completed]);
    }
}

/// The Session's sub-agent statistics in `actions`: launched, completed and failed.
fn counted(actions: &SharedActions<Ran>) -> (usize, usize, usize) {
    let stats = &actions.lock().unwrap().agents.stats;
    (stats.launched, stats.completed, stats.failed)
}

/// Launch C after two priced main replies, leaving its requests under the test's control.
fn launch_one(
    provider: &Arc<Loopback>,
    handle: &mut Handle<Ran>,
    actions: &SharedActions<Ran>,
    ran: &Ran,
) -> (Launched, Receiver<Asked>) {
    let first = provider.conversation("Launch one.");
    let mut chat = signed_in_to(provider.clone());
    handle.price_with(prices(false));
    first
        .send((vec![agent("call-c", "C", "Say C.")], used(12, 5)))
        .unwrap();
    first.send((vec![text("Launched.")], used(12, 5))).unwrap();
    let outgoing = queue(handle, &mut chat, "Launch one.", actions);
    let launcher = handle.launcher(actions, outgoing);
    let (ask, asked) = mpsc::channel();
    let mut launched = launch_all(&launcher, actions, ran, &ask);
    assert_eq!(launched.len(), 1);
    (launched.pop().unwrap(), asked)
}

/// TaskStop takes up the end of the child's background command before the child answers.
/// Its parent still gets the child's own completion, notification and count.
#[test]
fn a_sub_agents_command_ending_first_keeps_the_agents_own_completion() {
    let provider = Arc::new(Loopback::default());
    let c = provider.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let ((id, done, _), asked) = launch_one(&provider, &mut handle, &actions, &ran);
    let start = call(
        "start",
        "Bash",
        serde_json::json!({"command":"npm install","run_in_background":true}),
    );
    let search = call(
        "find",
        "ToolSearch",
        serde_json::json!({"query":"select:TaskStop"}),
    );
    let stop = call("stop", "TaskStop", serde_json::json!({"task_id":"b1"}));
    c.send((vec![start, search], used(25, 0))).unwrap();
    c.send((vec![stop], used(50, 10))).unwrap();
    c.send((vec![text("C done.")], used(12, 5))).unwrap();
    let (_, Event::Ask(_, _, reply)) = asked.recv_timeout(WAIT).expect("permission") else {
        panic!("a permission question");
    };
    reply.send(Answer::Yes).unwrap();
    let end = done.recv_timeout(WAIT).expect("completion");
    assert_eq!(*ran.0.lock().unwrap(), ["npm install"]);
    assert_eq!(end.usage, used(87, 15));
    assert_eq!(handle.total(), usd("0.000944"));
    let Outcome::Completed(report) = end.outcome else {
        panic!("expected the agent's completion, got {:?}", end.outcome);
    };
    assert_eq!(report.text, "C done.");
    assert_eq!(counted(&actions), (1, 1, 0));
    let told = actions.lock().unwrap().notification_batch();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].ended.task.id, id);
}

/// Two calls that each need a permission, and the reply that a sub-agent told of a refusal would get.
fn asks_twice(child: &Replies) {
    let calls = vec![bash("install", "npm install"), bash("test", "npm test")];
    child.send((calls, Usage::default())).unwrap();
    child
        .send((vec![text("WENT_ON")], Usage::default()))
        .unwrap();
}

/// A question that closes without the person's word ends the sub-agent that asked, as a stop does:
/// its Client drops the question, or is gone. Its calls do not run, it asks about no other and
/// sends no other request, which nobody would see and the user would pay for.
#[test]
fn a_question_that_nobody_answers_ends_the_sub_agent() {
    for gone in [false, true] {
        let provider = Arc::new(Loopback::default());
        let c = provider.conversation("Say C.");
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = launching(&ran);
        let ((_, done, _), asked) = launch_one(&provider, &mut handle, &actions, &ran);
        let asked = (!gone).then_some(asked);
        asks_twice(&c);
        if let Some(asked) = &asked {
            let (_, Event::Ask(_, _, reply)) = asked.recv_timeout(WAIT).expect("permission") else {
                panic!("a permission question");
            };
            drop(reply);
        }
        let end = done.recv_timeout(WAIT).expect("completion");
        assert_eq!(end.outcome, Outcome::Stopped, "gone: {gone}");
        assert_eq!(provider.sent("Say C."), 1, "gone: {gone}");
        assert!(ran.0.lock().unwrap().is_empty());
        assert!(asked.is_none_or(|asked| asked.try_recv().is_err()));
    }
}

/// The results of a sub-agent's calls as its transcript gets them, and whether each is kept as a
/// No that stopped it.
#[derive(Clone, Default)]
struct Results(Arc<Mutex<Vec<(String, bool)>>>);

impl Transcript for Results {
    fn open(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn record(
        &mut self,
        message: &Message,
        detail: Option<RecordDetail<'_>>,
    ) -> Result<(), String> {
        if let Message::UserBlocks(blocks) = message {
            if let Some(Content::ToolResult(result)) = blocks.first() {
                let rejected = matches!(detail, Some(RecordDetail::Tool(ToolRecord::Rejected)));
                let kept = (result.content.clone(), rejected);
                self.0.lock().unwrap().push(kept);
            }
        }
        Ok(())
    }

    fn ended(&mut self, _: bool) {}
}

/// The journal of a sub-agent keeps the call that the person refused as one that was denied, which
/// reads again as refused, and not as the No that stops a Turn.
#[test]
fn a_refused_call_of_a_sub_agent_is_kept_as_denied() {
    let provider = Arc::new(Loopback::default());
    let c = provider.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let mut chat = signed_in_to(provider.clone());
    let main = provider.conversation("Launch one.");
    for reply in [agent("call-c", "C", "Say C."), text("Launched.")] {
        main.send((vec![reply], Usage::default())).unwrap();
    }
    let outgoing = queue(&mut handle, &mut chat, "Launch one.", &actions);
    let (ask, asked) = mpsc::channel();
    let (child, cancel) =
        ChildRequest::next(&mut actions.lock().unwrap(), || ran.clone()).expect("a sub-agent");
    let kept = Results::default();
    let child = child.with_transcript(Box::new(kept.clone()));
    let (_, done) = handle
        .launcher(&actions, outgoing)
        .launch(child, ask, cancel);
    let call = vec![bash("install", "npm install")];
    c.send((call, Usage::default())).unwrap();
    c.send((vec![text("Done.")], Usage::default())).unwrap();
    let (_, Event::Ask(_, _, reply)) = asked.recv_timeout(WAIT).expect("permission") else {
        panic!("a permission question");
    };
    reply.send(Answer::No).unwrap();
    let end = done.recv_timeout(WAIT).expect("completion");
    assert!(matches!(end.outcome, Outcome::Completed(_)));
    let kept = kept.0.lock().unwrap();
    let [(content, rejected)] = &kept[..] else {
        panic!("one result: {kept:?}");
    };
    assert!(!rejected);
    assert_eq!(tools::refusal("Bash", content), Report::Denied);
    assert!(ran.0.lock().unwrap().is_empty());
}

/// As [`a_question_that_nobody_answers_ends_the_sub_agent`], of a sub-agent within its call, which
/// asks through the Turn that waits for it: that Turn stops with it.
#[test]
fn a_question_within_a_call_that_nobody_answers_ends_its_turn() {
    for gone in [false, true] {
        let provider = Arc::new(Loopback::default());
        let main = provider.conversation("Launch one.");
        let c = provider.conversation("Say C.");
        let mut chat = signed_in_to(provider.clone());
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = shell_actions(&ran);
        let switches = Switches {
            no_background: true,
            ..Switches::default()
        };
        (actions.lock().unwrap()).enable_agents_with(
            &Default::default(),
            Vec::new(),
            None,
            switches,
        );
        for reply in [agent("call-c", "C", "Say C."), text("WENT_ON")] {
            main.send((vec![reply], Usage::default())).unwrap();
        }
        asks_twice(&c);
        let journal = Arc::new(Mutex::new(Recorder::new(Box::new(Kept::default()))));
        let turn = turn_of(
            &mut chat,
            "Launch one.",
            Some((actions.clone(), None)),
            Some(journal),
        );
        let submitted = handle.submit(turn);
        let mut events = Some(submitted.events);
        while let Some(told) = &events {
            match told.recv_timeout(WAIT).expect("an event") {
                Event::Ask(call, _, reply) => {
                    assert_eq!(call.id, "install");
                    drop(reply);
                    if gone {
                        events = None;
                    }
                }
                Event::End { result, .. } => {
                    assert!(result.unwrap().unwrap().stopped);
                    break;
                }
                _ => {}
            }
        }
        drop(events);
        // Joins the Turn's thread, and with it the sub-agent.
        drop(handle);
        assert_eq!(provider.sent("Say C."), 1, "gone: {gone}");
        assert_eq!(provider.sent("Launch one."), 1, "gone: {gone}");
        assert!(ran.0.lock().unwrap().is_empty());
    }
}

/// As [`a_question_that_nobody_answers_ends_the_sub_agent`], of a teammate: its Turn ends, which
/// the lead is told, and it waits for mail.
#[test]
fn a_teammates_question_that_nobody_answers_ends_its_turn() {
    let run = Compacting::new(|_| AutoCompact::default());
    asks_twice(&run.mate);
    let (_, Event::Ask(_, _, reply)) = run.asked.recv_timeout(WAIT).expect("permission") else {
        panic!("a permission question");
    };
    drop(reply);
    until(|| run.team.members()[0].idle);
    assert!(run.asked.try_recv().is_err());
    assert_eq!(run.provider.sent("Report ready."), 1);
    run.team.stop("alpha");
}

/// AC3: two sub-agents with known usage of their own, A's reply 25 input tokens ($0.0001) and B's
/// 50 input and 10 output tokens ($0.0004), and the main conversation's replies 12 input and 5
/// output tokens each ($0.000148): whichever ends first, the Session's running total and its
/// sub-agent statistics count each completion once, and its completion carries its usage.
#[test]
fn each_sub_agents_usage_reaches_the_session_once_in_either_order() {
    for a_first in [true, false] {
        let provider = Arc::new(Loopback::default());
        let first = provider.conversation("Launch both.");
        let main = provider.conversation("Meanwhile.");
        let a = provider.conversation("Say A.");
        let b = provider.conversation("Say B.");
        let mut chat = signed_in_to(provider.clone());
        let mut handle = Handle::new(environment());
        handle.price_with(prices(false));
        let ran = Ran::default();
        let actions = launching(&ran);
        let calls = vec![
            agent("call-a", "A", "Say A."),
            agent("call-b", "B", "Say B."),
        ];
        first.send((calls, used(12, 5))).unwrap();
        first.send((vec![text("Launched.")], used(12, 5))).unwrap();
        let outgoing = queue(&mut handle, &mut chat, "Launch both.", &actions);
        assert_eq!(handle.total(), usd("0.000296"));
        let launcher = handle.launcher(&actions, outgoing);
        let (ask, _asked) = mpsc::channel();
        let launched = launch_all(&launcher, &actions, &ran, &ask);
        let [(_, a_done, _), (_, b_done, _)] = &launched[..] else {
            panic!("two sub-agents launched: {}", launched.len());
        };
        until(|| provider.sent("Say A.") == 1 && provider.sent("Say B.") == 1);
        main.send((vec![text("Main reply.")], used(12, 5))).unwrap();
        let (_, result, _, _) = limited(
            &mut handle,
            &mut chat,
            "Meanwhile.",
            actions.clone(),
            Options::default(),
        );
        result.unwrap();
        assert_eq!(handle.total(), usd("0.000444"));
        assert_eq!(counted(&actions), (2, 0, 0));

        // $0.000444 so far; A adds $0.0001 and B $0.0004.
        let (a_end, b_end) = ((&a, a_done, used(25, 0)), (&b, b_done, used(50, 10)));
        let order = match a_first {
            true => [
                (a_end, "A done.", "0.000544"),
                (b_end, "B done.", "0.000944"),
            ],
            false => [
                (b_end, "B done.", "0.000844"),
                (a_end, "A done.", "0.000944"),
            ],
        };
        for (n, ((replies, done, usage), said, total)) in order.into_iter().enumerate() {
            replies.send((vec![text(said)], usage.clone())).unwrap();
            let completion = done.recv_timeout(WAIT).expect("a completion");
            assert_eq!(completion.usage, usage, "{a_first}");
            assert!(
                matches!(&completion.outcome, Outcome::Completed(report) if report.text == said),
                "{:?}",
                completion.outcome
            );
            assert_eq!(handle.total(), usd(total), "{a_first}, after {said}");
            assert_eq!(counted(&actions), (2, n + 1, 0), "{a_first}, after {said}");
        }
    }
}

/// AC3: a sub-agent stopped after its first reply, 25 input tokens ($0.0001), was charged that
/// reply as it came; its stop changes neither the Session's running total nor its statistics,
/// and its completion still carries the usage.
#[test]
fn a_cancelled_sub_agents_reported_usage_stays_charged_once() {
    let provider = Arc::new(Loopback::default());
    let c = provider.conversation("Say C.");
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let ((_, done, cancel), _asked) = launch_one(&provider, &mut handle, &actions, &ran);
    assert_eq!(handle.total(), usd("0.000296"));
    c.send((vec![glob()], used(25, 0))).unwrap();
    // Its second request is held: the first reply has been taken up.
    until(|| provider.sent("Say C.") == 2);
    assert_eq!(handle.total(), usd("0.000396"));
    assert_eq!(counted(&actions), (1, 0, 0));
    cancel.stop();
    let completion = done.recv_timeout(WAIT).expect("a completion");
    assert_eq!(completion.outcome, Outcome::Stopped);
    assert_eq!(completion.usage, used(25, 0));
    assert_eq!(handle.total(), usd("0.000396"));
    assert_eq!(counted(&actions), (1, 0, 0));
}

/// A failure after a priced reply leaves the charge in place. Closing the Session while
/// the child awaits permission also keeps the charge, with no end to tell another Session.
#[test]
fn a_reported_reply_is_charged_once_on_failure_or_session_exit() {
    for leaving in [false, true] {
        let provider = Arc::new(Loopback::default());
        let c = provider.conversation("Say C.");
        let mut handle = Handle::new(environment());
        let ran = Ran::default();
        let actions = launching(&ran);
        actions
            .lock()
            .unwrap()
            .enable_agents(&Default::default(), Vec::new(), Some(1));
        let ((_, done, _), asked) = launch_one(&provider, &mut handle, &actions, &ran);
        c.send((vec![bash("install", "npm install")], used(25, 0)))
            .unwrap();
        let (_, Event::Ask(_, _, reply)) = asked.recv_timeout(WAIT).expect("permission") else {
            panic!("a permission question");
        };
        assert_eq!(handle.total(), usd("0.000396"));
        if leaving {
            actions.lock().unwrap().leave_session();
        } else {
            reply.send(Answer::Yes).unwrap();
        }
        let end = done.recv_timeout(WAIT).expect("completion");
        assert_eq!(end.usage, used(25, 0));
        assert_eq!(handle.total(), usd("0.000396"));
        let stats = counted(&actions);
        let mut actions = actions.lock().unwrap();
        assert_eq!(actions.agents.active().count(), 0);
        if leaving {
            assert!(actions.listed_agents().is_empty());
            assert_eq!(end.outcome, Outcome::Stopped);
            assert_eq!(stats, (1, 0, 0));
            assert!(actions.notification_batch().is_empty());
            assert!(ran.0.lock().unwrap().is_empty());
        } else {
            assert_eq!(actions.listed_agents()[0].status, Status::Failed);
            assert_eq!(
                end.outcome,
                Outcome::Failed("Error: Reached max turns (1)".into())
            );
            assert_eq!(stats, (1, 0, 1));
            assert_eq!(actions.notification_batch().len(), 1);
        }
    }
}

/// A transcript that cannot be opened, and keeps what it was asked to do.
#[derive(Clone, Default)]
struct Unopened(Arc<Mutex<Vec<String>>>);

impl Transcript for Unopened {
    fn open(&mut self) -> Result<(), String> {
        self.0.lock().unwrap().push("open".into());
        Err("The disk is full.".into())
    }

    fn record(&mut self, _: &Message, _: Option<RecordDetail<'_>>) -> Result<(), String> {
        self.0.lock().unwrap().push("record".into());
        Ok(())
    }

    fn ended(&mut self, stopped: bool) {
        self.0
            .lock()
            .unwrap()
            .push(format!("ended, stopped {stopped}"));
    }
}

/// A sub-agent whose Client cannot open its transcript sends no request and fails with the
/// Client's reason: its completion says so, the Session counts it failed, and its notification
/// tells the failure.
#[test]
fn a_sub_agent_whose_transcript_cannot_open_fails_with_its_reason() {
    let provider = Arc::new(Loopback::default());
    let first = provider.conversation("Launch one.");
    let _unsent = provider.conversation("Say C.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    first
        .send((vec![agent("call-c", "C", "Say C.")], Usage::default()))
        .unwrap();
    first
        .send((vec![text("Launched.")], Usage::default()))
        .unwrap();
    let outgoing = queue(&mut handle, &mut chat, "Launch one.", &actions);
    let launcher = handle.launcher(&actions, outgoing);
    let next = ChildRequest::next(&mut actions.lock().unwrap(), || ran.clone());
    let (child, cancel) = next.expect("a queued sub-agent");
    let kept = Unopened::default();
    let child = child.with_transcript(Box::new(kept.clone()));
    let (ask, _asked) = mpsc::channel();
    let (_, done) = launcher.launch(child, ask, cancel);
    let completion = done.recv_timeout(WAIT).expect("a completion");
    let failed = Outcome::Failed("The disk is full.".into());
    assert_eq!(
        completion,
        Completion {
            usage: Usage::default(),
            outcome: failed
        }
    );
    assert_eq!(provider.sent("Say C."), 0);
    let kept = kept.0.lock().unwrap();
    assert_eq!(kept.first().map(String::as_str), Some("open"));
    assert_eq!(
        kept.last().map(String::as_str),
        Some("ended, stopped false")
    );
    assert_eq!(counted(&actions), (1, 0, 1));
    let told = actions.lock().unwrap().notification_batch();
    let summaries: Vec<&str> = told.iter().map(|n| n.summary.as_str()).collect();
    assert_eq!(summaries, ["Agent \"C\" failed: The disk is full."]);
}

/// Interrupting a shell Turn stops the watch that Turn started, while a background sub-agent an
/// earlier Turn launched still runs on the launcher; the sub-agent runs on and ends once (ADR
/// 0092, f12-background-and-delegated-work/12). A shell Turn's own sub-agents start at its end,
/// so an interrupted Turn launches none.
#[test]
fn interrupting_a_shell_turn_stops_its_monitor_beside_a_running_sub_agent() {
    let provider = Arc::new(Loopback::default());
    let first = provider.conversation("Launch one.");
    let a = provider.conversation("Say A.");
    let watch = provider.conversation("Watch.");
    let mut chat = signed_in_to(provider.clone());
    let mut handle = Handle::new(environment());
    let tasks = Tasks::default();
    let actions = bash_actions(tasks.clone(), false);
    first
        .send((vec![agent("call-a", "A", "Say A.")], Usage::default()))
        .unwrap();
    first
        .send((vec![text("Launched.")], Usage::default()))
        .unwrap();
    let outgoing = queue(&mut handle, &mut chat, "Launch one.", &actions);
    let launcher = handle.launcher(&actions, outgoing);
    let (ask, _asked) = mpsc::channel();
    let launched = launch_all(&launcher, &actions, &tasks, &ask);
    let [(id, done, _)] = &launched[..] else {
        panic!("one sub-agent launched: {}", launched.len());
    };
    let held = provider.conversations.lock().unwrap()["Say A."].clone();
    until(|| provider.sent("Say A.") == 1 && held.try_lock().is_err());
    assert_eq!(provider.sent("Watch."), 0);

    let input =
        serde_json::json!({"command": "sleep 120", "description": "w", "timeout_ms": 180000});
    watch
        .send((vec![call("m1", "Monitor", input)], Usage::default()))
        .unwrap();
    let turn = turn_of(&mut chat, "Watch.", Some((actions.clone(), None)), None);
    let submitted = handle.submit(turn);
    let waiting = provider.conversations.lock().unwrap()["Watch."].clone();
    let mut seen = Vec::new();
    let deadline = Instant::now() + WAIT;
    while !(provider.sent("Watch.") == 2 && waiting.try_lock().is_err()) {
        assert!(Instant::now() < deadline, "no second request: {seen:?}");
        if let Ok(event) = submitted.events.recv_timeout(Duration::from_millis(5)) {
            seen.push(name(&event));
            match event {
                Event::Ask(_, _, reply) => reply.send(Answer::Yes).unwrap(),
                Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
                Event::End { result, .. } => panic!("ended early: {result:?} {seen:?}"),
                _ => {}
            }
        }
    }
    // The Turn holds the Session's Actions until it ends; the watch has started by now.
    assert!(seen.contains(&"Answered(m1)".to_owned()), "{seen:?}");
    assert!(tasks.stopped.lock().unwrap().is_empty());
    // As the shell's Esc does.
    handle.interrupt();
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    assert!(matches!(result, Err(TurnError::Interrupted)), "{result:?}");
    {
        let actions = actions.lock().unwrap();
        assert!(
            actions.monitor_ids().is_empty(),
            "the watch outlived the interruption"
        );
        assert_eq!(*tasks.stopped.lock().unwrap(), ["b1"]);
        let running: Vec<String> = (actions.agents.active())
            .map(|task| task.task.id.clone())
            .collect();
        assert_eq!(running, std::slice::from_ref(id));
    }

    a.send((vec![text("A.")], Usage::default())).unwrap();
    let completion = done.recv_timeout(WAIT).expect("a completion");
    assert!(
        matches!(completion.outcome, Outcome::Completed(_)),
        "{completion:?}"
    );
    let told = actions.lock().unwrap().notification_batch();
    let summaries: Vec<&str> = told.iter().map(|n| n.summary.as_str()).collect();
    assert_eq!(summaries, ["Agent \"A\" finished"]);
    assert!(!actions.lock().unwrap().running());
}

/// A Provider that refuses the replies whose text says so.
struct Refusing(Arc<Loopback>);

impl Provider for Refusing {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn name(&self) -> &str {
        self.0.name()
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.0.connect(key)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let mut reply = self.0.stream(request, key, delta, event, interrupt)?;
        if reply.text.contains("Refused") {
            reply.refused = true;
            reply.stop_reason = Some("refusal".into());
        }
        Ok(reply)
    }
}

/// A sub-agent that waited for its own sub-agent hears of its end in a new Turn, whose first
/// refusal it goes on from although the Turn before had one.
#[test]
fn a_parked_sub_agents_next_turn_starts_without_a_refusal() {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let outer = provider.conversation("Outer.");
    let inner = provider.conversation("Inner.");
    let mut chat = signed_in_to(Arc::new(Refusing(provider.clone())));
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = launching(&ran);
    let says = |sender: &Replies, reply| sender.send((reply, Usage::default())).unwrap();
    says(&main, vec![agent("outer", "Outer", "Outer.")]);
    says(&main, vec![text("Launched.")]);
    let outgoing = queue(&mut handle, &mut chat, "Launch.", &actions);
    let launcher = handle.launcher(&actions, outgoing);
    let (ask, _asked) = mpsc::channel();
    let (child, cancel) =
        ChildRequest::next(&mut actions.lock().unwrap(), || ran.clone()).expect("the outer one");
    let child = child.with_nesting(Nesting {
        effects: Arc::new(move || ran.clone()),
        main: None,
        resumed: None,
        keep: None,
        ask: None,
        asker: None,
    });
    let (_, done) = launcher.launch(child, ask, cancel);
    // The description, which the notice of its end repeats, names the conversation it goes to.
    let launch = call(
        "inner",
        "Agent",
        serde_json::json!({
            "description": "For Outer.", "prompt": "Inner.", "run_in_background": true
        }),
    );
    says(&outer, vec![launch]);
    says(&outer, vec![text("Refused once.")]);
    says(&outer, vec![text("Waiting.")]);
    until(|| provider.sent("Outer.") == 3);
    says(&inner, vec![text("Report.")]);
    says(&outer, vec![text("Refused again.")]);
    says(&outer, vec![text("Final.")]);
    let end = done.recv_timeout(WAIT).expect("the outer sub-agent's end");
    assert!(
        matches!(&end.outcome, Outcome::Completed(report) if report.text == "Final."),
        "{:?}",
        end.outcome
    );
    assert_eq!(provider.sent("Outer."), 5);
}

/// A Provider whose reply breaks off once its text came, when the text says so.
struct Breaking(Arc<Loopback>);

/// The words of the instruction that asks for a summary.
const CONDENSE: &str = "Condense the conversation";

impl Provider for Breaking {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn name(&self) -> &str {
        self.0.name()
    }

    fn connect(&self, key: &Credential) -> Result<Catalog, String> {
        self.0.connect(key)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let reply = self.0.stream(request, key, delta, event, interrupt)?;
        if reply.text.contains("REFUSED") {
            return Err(TurnError::Answered(Box::new(turn::Answer {
                status: 400,
                message: "REFUSED".into(),
                ..turn::Answer::default()
            })));
        }
        if !reply.text.contains("BREAKS_OFF") {
            return Ok(reply);
        }
        event(Part::Block(Box::new(turn::Part {
            message_id: "msg_broken".into(),
            model: reply.model.clone(),
            request_id: None,
            usage: reply.usage.clone(),
            started_usage: None,
            block: turn::Block::Text(reply.text),
        })));
        Err(TurnError::Dropped {
            usage: Box::new(reply.usage),
            gateway: "",
        })
    }
}

/// A transcript that keeps nothing.
struct Unkept;

impl Transcript for Unkept {
    fn open(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn record(&mut self, _: &Message, _: Option<RecordDetail<'_>>) -> Result<(), String> {
        Ok(())
    }

    fn ended(&mut self, _: bool) {}
}

/// A teammate `alpha` with a context window of 1000 tokens, whose conversation is that of
/// "Report ready." until a message starts another.
struct Compacting {
    provider: Arc<Loopback>,
    team: Team,
    mate: Replies,
    summary: Replies,
    asked: Receiver<Asked>,
    handle: Handle<Ran>,
    chat: Chat,
    actions: SharedActions<Ran>,
}

impl Compacting {
    fn new(auto_compact: fn(Option<&Path>) -> AutoCompact) -> Self {
        let provider = Arc::new(Loopback::default());
        let main = provider.conversation("Launch.");
        let mate = provider.conversation("Report ready.");
        let summary = provider.conversation(CONDENSE);
        let mut chat = signed_in_to(Arc::new(Breaking(provider.clone())));
        let mut handle = Handle::new(Environment {
            auto_compact,
            ..environment()
        });
        let ran = Ran::default();
        let actions = shell_actions(&ran);
        let switches = Switches {
            teams: true,
            ..Switches::default()
        };
        (actions.lock().unwrap()).enable_agents_with(
            &Default::default(),
            Vec::new(),
            None,
            switches,
        );
        let team = actions.lock().unwrap().agents.team.clone();
        let spawn = serde_json::json!({
            "description": "Worker Alpha", "prompt": "Report ready.", "name": "alpha"
        });
        for reply in [call("toolu_a", "Agent", spawn), text("Spawned.")] {
            main.send((vec![reply], Usage::default())).unwrap();
        }
        let journal = Arc::new(Mutex::new(Recorder::new(Box::new(Kept::default()))));
        let (ask, asked) = mpsc::channel();
        let turn = turn_of(
            &mut chat,
            "Launch.",
            Some((actions.clone(), None)),
            Some(journal),
        );
        handle.actions = Some(actions.clone());
        let keep = |_: &_, _: &_| -> (Box<dyn Transcript>, Follows) {
            (Box::new(Unkept), Box::new(|_| {}))
        };
        handle.start_teammates_at_launch(move || ran.clone(), Box::new(keep), ask);
        let submitted = handle.submit(turn);
        let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        result.unwrap();
        chat.fail();
        Self {
            provider,
            team,
            mate,
            summary,
            asked,
            handle,
            chat,
            actions,
        }
    }

    /// The notice to the lead that the teammate's Turn has ended.
    fn told(&self) -> String {
        let mut mail = None;
        until(|| {
            while let Ok((_, Event::Ask(_, _, reply))) = self.asked.try_recv() {
                reply.send(Answer::Yes).unwrap();
            }
            mail = mail.take().or_else(|| self.team.take_mail());
            mail.is_some()
        });
        mail.unwrap()
    }

    /// The person's line `prompt`, and where the replies of the Turn it starts come from.
    fn types(&self, prompt: &str) -> Replies {
        let replies = self.provider.conversation(prompt);
        let id = self.team.members()[0].id.clone();
        assert!(self.team.type_to(&id, prompt.into()));
        replies
    }

    /// The lead's Turn that sends the teammate, which left the team, `message`, and where the
    /// replies of the Turn it starts come from.
    fn starts_again(&mut self, message: &str) -> Replies {
        let replies = self.provider.conversation(message);
        let main = self.provider.conversation("Send.");
        let search = serde_json::json!({"query": "select:SendMessage"});
        let send = serde_json::json!({"to": "alpha", "message": message});
        for reply in [
            call("find", "ToolSearch", search),
            call("send", "SendMessage", send),
            text("Sent."),
        ] {
            main.send((vec![reply], Usage::default())).unwrap();
        }
        let actions = self.actions.clone();
        let options = Options::default();
        let turn = limited(&mut self.handle, &mut self.chat, "Send.", actions, options);
        turn.1.unwrap();
        self.chat.fail();
        replies
    }

    /// The messages of the last request of the conversation of `prompt`.
    fn sent(&self, prompt: &str) -> Vec<Message> {
        self.provider.last.lock().unwrap()[prompt].clone()
    }
}

/// `answer` with `tokens` of input before it.
fn sized(answer: &str, tokens: u64) -> (Vec<Content>, Usage) {
    let usage = Usage {
        input_tokens: tokens,
        ..Usage::default()
    };
    (vec![text(answer)], usage)
}

/// team-interrupt-120x40.json, t-compact, t-compact-escape and t-compact-off: before a Turn that
/// finds a teammate's history at the limit, that history is summarized; the Turn's request holds
/// the summary and its prompt alone. The size is what the last reply reported, and what turns the
/// main conversation's automatic compaction off does not count. Until the summary has come the
/// teammate rests, with nothing to interrupt.
#[test]
fn a_teammates_long_history_is_summarized_before_its_next_turn() {
    let run = Compacting::new(|_| AutoCompact {
        disabled: true,
        window: Some(1000),
        ..AutoCompact::default()
    });
    let says = |sender: &Replies, reply| sender.send(reply).unwrap();
    let usage = Usage::default;
    says(&run.mate, (vec![bash("toolu_b", "echo")], usage()));
    says(&run.mate, sized("ALPHA-ONE", 900));
    run.told();
    // Below the limit the history goes on.
    let short = run.types("GO_ON_SHORT");
    says(&short, sized("ALPHA-TWO", 1000));
    run.told();
    assert_eq!(run.provider.sent(CONDENSE), 0);
    let mut history = run.sent("GO_ON_SHORT");
    assert!(history.len() > 4, "{history:?}");
    history.push(Message::AssistantBlocks(vec![text("ALPHA-TWO")]));

    let long = run.types("GO_ON_LONG");
    until(|| run.provider.sent(CONDENSE) == 1);
    until(|| run.team.members()[0].idle);
    assert!(!run.team.interrupt(&run.team.members()[0].id));
    let mut asked = run.sent(CONDENSE);
    asked.pop();
    assert_eq!(format!("{asked:?}"), format!("{history:?}"));
    says(&run.summary, sized("<summary>SUMMED_UP</summary>", 1000));
    until(|| run.provider.sent("GO_ON_LONG") == 1);
    assert!(!run.team.members()[0].idle);
    let sent = run.sent("GO_ON_LONG");
    let [Message::Summary(summary), prompt] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert!(summary.contains("SUMMED_UP"), "{summary}");
    assert!(!summary.contains("verbatim"), "{summary}");
    assert_eq!(*prompt, Message::User("GO_ON_LONG".into()));
    says(&long, sized("ALPHA-THREE", 100));
    let told = run.told();
    assert!(told.contains(r#""result":"ALPHA-THREE""#), "{told}");

    // Its history starts at the summary, with the size of the reply since.
    let last = run.types("GO_ON_LAST");
    says(&last, sized("ALPHA-FOUR", 100));
    run.told();
    assert_eq!(run.provider.sent(CONDENSE), 1);
    assert_eq!(run.sent("GO_ON_LAST")[..2], sent[..]);
    run.team.stop("alpha");
}

/// t-compact-disabled: what turns every compaction off leaves the history as it is, and so does a
/// reply without a summary in it.
#[test]
fn a_teammates_long_history_stays_without_a_summary() {
    let never = Compacting::new(|_| AutoCompact {
        never: true,
        window: Some(1000),
        ..AutoCompact::default()
    });
    let unusable = Compacting::new(|_| AutoCompact {
        window: Some(1000),
        ..AutoCompact::default()
    });
    unusable.summary.send(sized("NO_SUMMARY", 1000)).unwrap();
    for (run, summaries) in [(never, 0), (unusable, 1)] {
        run.mate.send(sized("ALPHA-ONE", 1000)).unwrap();
        run.told();
        let next = run.types("GO_ON");
        next.send(sized("ALPHA-TWO", 1000)).unwrap();
        let told = run.told();
        assert!(told.contains(r#""result":"ALPHA-TWO""#), "{told}");
        assert_eq!(run.provider.sent(CONDENSE), summaries);
        let sent = run.sent("GO_ON");
        assert!(format!("{sent:?}").contains("ALPHA-ONE"), "{sent:?}");
        run.team.stop("alpha");
    }
}

/// t-compact-fail: a teammate whose history cannot be summarized leaves the team, and the lead is
/// told why. A message starts it again, unlike the comparator (t-compact-fail-again), from its
/// history, the line it did not answer included, which is summarized before that Turn too
/// (t-compact-again).
#[test]
fn a_teammate_without_its_summary_leaves_the_team() {
    let mut run = Compacting::new(|_| AutoCompact {
        window: Some(1000),
        ..AutoCompact::default()
    });
    run.mate.send(sized("ALPHA-ONE", 1000)).unwrap();
    run.told();
    run.summary.send(sized("REFUSED", 0)).unwrap();
    let _never = run.types("GO_ON");
    let told = run.told();
    assert!(told.contains(r#""idleReason":"failed""#), "{told}");
    assert!(told.contains(r#""completedStatus":"failed""#), "{told}");
    let reason = r#""failureReason":"API Error: 400 REFUSED""#;
    assert!(told.contains(reason), "{told}");
    assert!(run.team.members().is_empty());
    assert_eq!(run.provider.sent("GO_ON"), 0);

    run.summary
        .send(sized("<summary>SUMMED_UP</summary>", 1000))
        .unwrap();
    let again = run.starts_again("START_AGAIN");
    again.send(sized("ALPHA-TWO", 100)).unwrap();
    let told = run.told();
    assert!(told.contains(r#""result":"ALPHA-TWO""#), "{told}");
    assert_eq!(run.provider.sent(CONDENSE), 2);
    let asked = format!("{:?}", run.sent(CONDENSE));
    assert!(asked.contains("ALPHA-ONE"), "{asked}");
    assert!(asked.contains("GO_ON"), "{asked}");
    assert!(!asked.contains("START_AGAIN"), "{asked}");
    let sent = run.sent("START_AGAIN");
    let [Message::Summary(summary), Message::User(prompt)] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert!(summary.contains("SUMMED_UP"), "{summary}");
    assert!(prompt.contains("START_AGAIN"), "{prompt}");
    run.team.stop("alpha");
}

/// The notice of a teammate's Turn whose last reply breaks off carries the text of the finished
/// reply before it, and nothing of the broken one, although its text block had come
/// (fixtures/background/team-lifecycle-120x40.json, t-fail-cut).
#[test]
fn a_teammates_broken_off_reply_is_told_with_what_it_wrote_before() {
    let provider = Arc::new(Loopback::default());
    let main = provider.conversation("Launch.");
    let mate = provider.conversation("Report ready.");
    let mut chat = signed_in_to(Arc::new(Breaking(provider.clone())));
    let mut handle = Handle::new(environment());
    let ran = Ran::default();
    let actions = shell_actions(&ran);
    let switches = Switches {
        teams: true,
        ..Switches::default()
    };
    (actions.lock().unwrap()).enable_agents_with(&Default::default(), Vec::new(), None, switches);
    let team = actions.lock().unwrap().agents.team.clone();
    let says = |sender: &Replies, reply| sender.send((reply, Usage::default())).unwrap();
    let spawn = serde_json::json!({
        "description": "Worker Alpha", "prompt": "Report ready.", "name": "alpha"
    });
    says(&main, vec![call("toolu_a", "Agent", spawn)]);
    says(&main, vec![text("Spawned.")]);
    says(&mate, vec![text("TEXT_ONE"), bash("toolu_b", "echo")]);
    says(&mate, vec![text("TEXT_BREAKS_OFF")]);
    let journal = Arc::new(Mutex::new(Recorder::new(Box::new(Kept::default()))));
    let (ask, asked) = mpsc::channel();
    let turn = turn_of(
        &mut chat,
        "Launch.",
        Some((actions.clone(), None)),
        Some(journal),
    );
    handle.actions = Some(actions.clone());
    let keep =
        |_: &_, _: &_| -> (Box<dyn Transcript>, Follows) { (Box::new(Unkept), Box::new(|_| {})) };
    handle.start_teammates_at_launch(move || ran.clone(), Box::new(keep), ask);
    let submitted = handle.submit(turn);
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    result.unwrap();
    let mut mail = None;
    until(|| {
        while let Ok((_, Event::Ask(_, _, reply))) = asked.try_recv() {
            reply.send(Answer::Yes).unwrap();
        }
        mail = mail.take().or_else(|| team.take_mail());
        mail.is_some()
    });
    let mail = mail.unwrap();
    assert!(mail.contains(r#""idleReason":"failed""#), "{mail}");
    assert!(mail.contains(r#""result":"TEXT_ONE""#), "{mail}");
    assert!(!mail.contains("BREAKS_OFF"), "{mail}");
    team.stop("alpha");
}
