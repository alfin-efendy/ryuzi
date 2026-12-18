use std::io;
use std::sync::mpsc::Receiver;
use std::thread;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::recording::Recording;
use crate::application::chat::{Chat, Credential, Provider};
use crate::application::client::ClientCapabilities;
use crate::application::hooks::{Blocked, Context, Responses};
use crate::application::tools::search::{FileHits, FileQuery, Found, LineQuery, SearchResult};
use crate::application::tools::{web_fetch, ShellCommand, ShellRun};
use crate::domain::permission::Places;
use crate::domain::permission::Policy;
use crate::domain::session::Entrypoint;

const WAIT: Duration = Duration::from_secs(10);

/// Effects that run every command and fetch one page, and keep the commands they ran. A command
/// waits, without looking at its Cancel, until the test opens the gate when one is set.
#[derive(Clone, Default)]
struct Ran(Arc<Mutex<Vec<String>>>, Arc<Mutex<Option<Receiver<()>>>>);

impl Effects for Ran {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, command: &ShellCommand<'_>, _: &Cancel) -> Result<ShellRun, String> {
        self.0.lock().unwrap().push(command.command.to_owned());
        let gate = self.1.lock().unwrap().take();
        if let Some(gate) = gate {
            let _ = gate.recv();
        }
        Ok(ShellRun {
            moved: None,
            output: "installed".into(),
            code: Some(0),
            interrupted: false,
            timed_out: false,
        })
    }
    fn read(&mut self, _: &Path) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn open_read(&mut self, _: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn write(&mut self, _: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
    fn is_dir(&self, _: &Path) -> bool {
        false
    }
    fn resolved(&self, _: &Path) -> Option<PathBuf> {
        None
    }
    fn bash_path(&self, path: &Path, _: bool) -> Option<PathBuf> {
        Some(path.to_owned())
    }
    fn find_files(&mut self, _: &FileQuery) -> Result<SearchResult<Found>, String> {
        Err("no files here".into())
    }
    fn search(&mut self, _: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        Err("no files here".into())
    }
    fn fetch(
        &mut self,
        _: &web_fetch::Fetch<'_>,
        _: Option<&Path>,
        _: &Cancel,
    ) -> web_fetch::Fetched {
        web_fetch::Fetched::Page(web_fetch::Page {
            text: "The page says hello.".into(),
            saved: String::new(),
            receipt: web_fetch::Receipt {
                bytes: 20,
                status: "200 OK".into(),
            },
        })
    }
}

/// A journal that keeps its records in memory.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<Record>>>);

impl super::super::session::Journal for Kept {
    fn append(&mut self, record: &Record) -> Result<(), String> {
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

/// Hooks that keep what each run was given: its event, the Session ID, the transcript path and
/// the working folder. SessionStart reports a hook it could not run and gives additional
/// context; UserPromptSubmit blocks when `block` is set.
/// A hook run: its event, the Session ID, the transcript path and the working folder.
type Run = (String, String, PathBuf, PathBuf);

#[derive(Clone, Default)]
struct Seen {
    runs: Arc<Mutex<Vec<Run>>>,
    block: bool,
}

impl PromptHooks for Seen {
    fn run(
        &mut self,
        input: &Input<'_>,
        _: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        let event = match input.hook {
            Hook::UserPromptSubmit { .. } => "UserPromptSubmit".to_owned(),
            Hook::PreToolUse { .. } => "PreToolUse".to_owned(),
            Hook::Stop { .. } => "Stop".to_owned(),
            hook => format!("SessionStart:{}", hook.session_source().unwrap_or("?")),
        };
        self.runs.lock().unwrap().push((
            event,
            input.session_id.to_owned(),
            input.transcript_path.to_owned(),
            input.cwd.to_owned(),
        ));
        match input.hook {
            Hook::SessionStart => {
                report(Progress::InvalidMatcher("SessionStart", "(?=x)"));
                Ok(Responses {
                    contexts: vec![Context::Additional("Remember the marker.".into())],
                    ..Responses::default()
                })
            }
            Hook::UserPromptSubmit { .. } if self.block => Err(Blocked {
                command: "guard".into(),
                stderr: "no prompts today\n".into(),
            }),
            _ => Ok(Responses::default()),
        }
    }
}

fn environment() -> Environment {
    Environment {
        auto_compact: |_| AutoCompact::default(),
        stop_block_cap: || hooks::STOP_BLOCK_CAP,
        turn_start: || 1,
        turn_end: |_| {},
    }
}

fn provider(turns: Vec<Vec<Content>>) -> Arc<Recording> {
    Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(turns)
    .shared()
}

fn signed_in(provider: &Arc<Recording>) -> Chat {
    let store = Memory::default().with("anthropic", Credential::api_key("synthetic"));
    let mut chat = Chat::new(vec![provider.clone() as Arc<dyn Provider>], Box::new(store))
        .with_anthropic_fetch_model(Some("helper-model".into()));
    chat.login("anthropic").unwrap();
    chat
}

fn shell_actions(ran: &Ran) -> SharedActions<Ran> {
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: Some(PathBuf::from(r"D:\p")),
    };
    let mut actions = Actions::new(Policy::default(), places, ran.clone())
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    Arc::new(Mutex::new(actions))
}

fn call(id: &str, name: &str, input: serde_json::Value) -> Content {
    let serde_json::Value::Object(input) = input else {
        panic!("an object")
    };
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    })
}

fn text(text: &str) -> Content {
    Content::Text(text.into())
}

fn hooks(seen: &Seen) -> SessionHooks {
    SessionHooks::new(
        seen.clone(),
        PathBuf::from(r"D:\p\profile"),
        PathBuf::from(r"D:\p\ws"),
        "session-one",
    )
}

/// A Turn of `prompt` on `chat`, with the shell's Actions and hooks when given, and the
/// journal `kept`.
fn turn(
    chat: &mut Chat,
    prompt: &str,
    actions: Option<(SharedActions<Ran>, Option<TurnHooks>)>,
    kept: &Kept,
) -> Turn<Ran> {
    let outgoing = chat.submit(prompt).unwrap();
    let log = Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor)));
    Turn {
        outgoing,
        prompt: Some(prompt.into()),
        recorded: Message::User(prompt.into()),
        mode: Mode::Default,
        attached: Vec::new(),
        actions,
        journal: Some(Arc::new(Mutex::new(Recorder::new(Box::new(kept.clone()))))),
        log,
    }
}

/// Runs `turn` on a thread of its own: its events and whether its prompt was recorded.
fn start(turn: Turn<Ran>) -> (Receiver<Event>, Receiver<Result<(), PromptFailure>>) {
    let (send, events) = mpsc::channel();
    let (ready, recorded) = mpsc::channel();
    let interrupt = Interrupt::default();
    let cancel = Cancel::with_interrupt(interrupt.clone());
    thread::spawn(move || run(turn, interrupt, cancel, &environment(), send, ready));
    (events, recorded)
}

/// The events until the end event, answering each question with `answer`.
fn until_end(
    events: &Receiver<Event>,
    answer: &mut dyn FnMut(&Event) -> Option<Answer>,
) -> (Vec<String>, Result<Option<tools::Turn>, TurnError>) {
    let mut seen = Vec::new();
    loop {
        let event = events.recv_timeout(WAIT).expect("an event");
        seen.push(name(&event));
        match event {
            Event::End { result, .. } => return (seen, result),
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::Ask(_, _, ref reply)
            | Event::Plan(_, ref reply)
            | Event::Collect(_, ref reply) => {
                let reply = reply.clone();
                reply.send(answer(&event).expect("an answer")).unwrap();
            }
            _ => {}
        }
    }
}

fn name(event: &Event) -> String {
    match event {
        Event::Delta(_) => "Delta".into(),
        Event::AgentReply(text, _) => format!("AgentReply({text})"),
        Event::Ask(call, ..) => format!("Ask({})", call.name),
        Event::Collect(..) => "Collect".into(),
        Event::Plan(..) => "Plan".into(),
        Event::Running(id) => format!("Running({id})"),
        Event::Answered { id, .. } => format!("Answered({id})"),
        Event::Notice(text) => format!("Notice({text})"),
        Event::Loaded(..) => "Loaded".into(),
        Event::Stopped(_) => "Stopped".into(),
        Event::TakePrompts(_) => "TakePrompts".into(),
        Event::Unrecorded(_) => "Unrecorded".into(),
        Event::End { .. } => "End".into(),
    }
}

#[test]
fn a_call_that_needs_approval_is_asked_on_its_reply_channel_and_runs_after_a_yes() {
    let provider = provider(vec![
        vec![call(
            "install",
            "Bash",
            serde_json::json!({"command": "npm install", "description": "Install"}),
        )],
        vec![text("Installed.")],
    ]);
    let mut chat = signed_in(&provider);
    let ran = Ran::default();
    let kept = Kept::default();
    let turn = turn(
        &mut chat,
        "install it",
        Some((shell_actions(&ran), None)),
        &kept,
    );
    let (events, _) = start(turn);
    let mut asked = 0;
    let (seen, result) = until_end(&events, &mut |event| {
        let Event::Ask(call, question, _) = event else {
            return None;
        };
        asked += 1;
        assert_eq!(call.id, "install");
        assert!(matches!(&question.ask,
            crate::domain::permission::Ask::Command(command) if command == "npm install"));
        // The Turn waits for the answer before it runs the call.
        assert!(ran.0.lock().unwrap().is_empty());
        Some(Answer::Yes)
    });
    assert_eq!(asked, 1, "{seen:?}");
    assert_eq!(*ran.0.lock().unwrap(), ["npm install"]);
    let ask = seen.iter().position(|e| e == "Ask(Bash)").unwrap();
    let running = seen.iter().position(|e| e == "Running(install)").unwrap();
    let answered = seen.iter().position(|e| e == "Answered(install)").unwrap();
    assert!(ask < running && running < answered, "{seen:?}");
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(turn.reply.text, "Installed.");
    assert!(!turn.stopped);
    assert_eq!(provider.requests().len(), 2);
}

#[test]
fn a_prompt_a_user_prompt_submit_hook_blocks_is_not_sent() {
    let provider = provider(vec![vec![text("never")]]);
    let mut chat = signed_in(&provider);
    let seen = Seen {
        block: true,
        ..Seen::default()
    };
    let hooks = hooks(&seen).turn(PathBuf::from("t.jsonl"), "prompt-1".into(), None);
    let kept = Kept::default();
    let actions = Some((shell_actions(&Ran::default()), Some(hooks)));
    let (events, recorded) = start(turn(&mut chat, "hello", actions, &kept));
    let Event::Unrecorded(why) = events.recv_timeout(WAIT).unwrap() else {
        panic!("the unrecorded prompt")
    };
    assert_eq!(
        why,
        PromptFailure::Blocked("UserPromptSubmit hook error: no prompts today".into())
    );
    assert_eq!(recorded.recv_timeout(WAIT).unwrap(), Err(why));
    // The Turn ended there: no other event, no request, no record.
    assert!(events.recv_timeout(WAIT).is_err());
    assert!(provider.requests().is_empty());
    assert!(kept.0.lock().unwrap().is_empty());
}

#[test]
fn session_start_runs_once_and_its_context_goes_with_the_first_accepted_prompt_only() {
    let provider = provider(vec![vec![text("one")], vec![text("two")]]);
    let mut chat = signed_in(&provider);
    let seen = Seen::default();
    let session = hooks(&seen);
    let transcript = PathBuf::from(r"D:\p\profile\projects\ws\session-one.jsonl");
    let started = session.session_start(transcript.clone(), Hook::SessionStart);
    assert!(started.blocked.is_none());
    assert_eq!(
        started.notices,
        [Progress::InvalidMatcher("SessionStart", "(?=x)")
            .not_run()
            .unwrap()]
    );
    let actions = shell_actions(&Ran::default());
    let kept = Kept::default();
    for prompt in ["first", "second"] {
        let hooks = session.turn(transcript.clone(), format!("{prompt}-id"), None);
        let turn = turn(
            &mut chat,
            prompt,
            Some((actions.clone(), Some(hooks))),
            &kept,
        );
        let (events, _) = start(turn);
        until_end(&events, &mut |_| None).1.unwrap();
        // The client drops the Turn from the history, so that the next request shows only what
        // the next Turn adds.
        chat.fail();
    }
    let runs = seen.runs.lock().unwrap().clone();
    let events: Vec<&str> = runs.iter().map(|(event, ..)| event.as_str()).collect();
    assert_eq!(
        events,
        [
            "SessionStart:startup",
            "UserPromptSubmit",
            "Stop",
            "UserPromptSubmit",
            "Stop"
        ]
    );
    let (_, session_id, path, cwd) = &runs[0];
    assert_eq!(session_id, "session-one");
    assert_eq!(path, &transcript);
    assert_eq!(cwd, &PathBuf::from(r"D:\p\ws"));
    let context = |messages: &[Message]| {
        messages.iter().any(|message| {
            matches!(message, Message::System(text)
                if text == "SessionStart hook additional context: Remember the marker.")
        })
    };
    let requests = provider.requests();
    assert!(context(&requests[0].messages), "{:?}", requests[0].messages);
    assert!(
        !context(&requests[1].messages),
        "{:?}",
        requests[1].messages
    );
}

#[test]
fn a_sub_agent_goes_out_isolated_and_a_web_fetch_prompt_goes_to_the_helper_model() {
    let provider = provider(vec![
        vec![
            call(
                "agent",
                "Agent",
                serde_json::json!({"description": "Check", "prompt": "Check the marker", "run_in_background": false,
                    "subagent_type": "general-purpose"}),
            ),
            call(
                "fetch",
                "WebFetch",
                serde_json::json!({"url": "https://example.org/", "prompt": "What does it say?"}),
            ),
        ],
        vec![text("The marker is fine.")],
        vec![text("It says hello.")],
        vec![text("Both done.")],
    ]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let turn = turn(
        &mut chat,
        "check",
        Some((shell_actions(&Ran::default()), None)),
        &kept,
    );
    let (events, _) = start(turn);
    let (seen, result) = until_end(&events, &mut |event| match event {
        Event::Ask(..) => Some(Answer::Yes),
        _ => None,
    });
    result.unwrap();
    assert!(
        seen.contains(&"AgentReply(The marker is fine.)".to_owned()),
        "{seen:?}"
    );
    let requests = provider.requests();
    assert_eq!(requests.len(), 4, "{seen:?}");
    // The sub-agent's request is a conversation of its own, with its prompt only.
    assert_eq!(requests[1].model, "main-model");
    assert!(matches!(requests[1].messages.as_slice(),
        [Message::User(prompt)] if prompt == "Check the marker"));
    // The WebFetch prompt goes to the helper Model, with the page.
    assert_eq!(requests[2].model, "helper-model");
    assert!(
        format!("{:?}", requests[2].messages).contains("The page says hello."),
        "{:?}",
        requests[2].messages
    );
    assert_eq!(requests[3].model, "main-model");
}

#[test]
fn a_turn_with_no_actions_sends_no_tools_and_records_the_reply() {
    let provider = provider(vec![vec![text("Hello there.")]]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let (events, recorded) = start(turn(&mut chat, "hello", None, &kept));
    let (_, result) = until_end(&events, &mut |_| None);
    assert_eq!(recorded.recv_timeout(WAIT).unwrap(), Ok(()));
    assert!(matches!(result, Ok(None)));
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].tools.is_empty());
    let records = kept.0.lock().unwrap().clone();
    assert!(
        records.iter().any(|record| matches!(record,
            Record::Message(Message::AssistantBlocks(blocks))
                if blocks == &[text("Hello there.")])),
        "{records:?}"
    );
}

/// A journal whose first record waits until the test releases it.
struct Gated(Mutex<Option<Receiver<()>>>);

impl super::super::session::Journal for Gated {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        if let Some(gate) = self.0.lock().unwrap().take() {
            let _ = gate.recv();
        }
        Ok(())
    }
}

/// Waits until `done` holds, for at most [`WAIT`].
fn eventually(mut done: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + WAIT;
    while !done() {
        assert!(std::time::Instant::now() < until, "never happened");
        thread::sleep(Duration::from_millis(5));
    }
}

/// The threads Turns ran on, for the one test that reads them.
static OWNERS: Mutex<Vec<thread::ThreadId>> = Mutex::new(Vec::new());

#[test]
fn two_prompts_run_on_the_sessions_one_owner_thread() {
    let provider = provider(vec![vec![text("one")], vec![text("two")]]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(Environment {
        turn_start: || {
            OWNERS.lock().unwrap().push(thread::current().id());
            1
        },
        ..environment()
    });
    for prompt in ["first", "second"] {
        let submitted = handle.submit(turn(&mut chat, prompt, None, &kept));
        until_end(&submitted.events, &mut |_| None).1.unwrap();
        chat.fail();
    }
    let owners = OWNERS.lock().unwrap().clone();
    assert_eq!(owners.len(), 2);
    assert_eq!(owners[0], owners[1]);
    assert_ne!(owners[0], thread::current().id());
}

#[test]
fn an_interrupt_ends_the_wait_for_a_permission_answer_and_gives_the_saved_messages() {
    let provider = provider(vec![vec![call(
        "install",
        "Bash",
        serde_json::json!({"command": "npm install", "description": "Install"}),
    )]]);
    let mut chat = signed_in(&provider);
    let ran = Ran::default();
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let turn = turn(
        &mut chat,
        "install it",
        Some((shell_actions(&ran), None)),
        &kept,
    );
    let submitted = handle.submit(turn);
    // The question's reply channel stays open: nobody answers.
    let _reply = loop {
        if let Event::Ask(_, _, reply) = submitted.events.recv_timeout(WAIT).unwrap() {
            break reply;
        }
    };
    let Interrupted::Saved(saved) = handle.interrupt() else {
        panic!("the saved messages")
    };
    assert!(
        matches!(saved.as_slice(), [Message::AssistantBlocks(blocks)]
            if matches!(blocks.as_slice(), [Content::ToolUse(call)] if call.id == "install")),
        "{saved:?}"
    );
    assert!(submitted.cancel.is_cancelled());
    // The Turn ends without running the call: what it would record after the interrupt is
    // refused, as the closed log says.
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(
        matches!(&result, Err(TurnError::Failed(why)) if why == "Turn replaced"),
        "{:?}",
        result.err()
    );
    assert!(ran.0.lock().unwrap().is_empty());
}

#[test]
fn an_interrupt_before_the_prompt_is_recorded_is_still_stopping_until_it_is() {
    let provider = provider(vec![vec![text("never")]]);
    let mut chat = signed_in(&provider);
    let outgoing = chat.submit("hello").unwrap();
    let (release, gate) = mpsc::channel();
    let journal = Recorder::new(Box::new(Gated(Mutex::new(Some(gate)))));
    let turn = Turn::<Ran> {
        log: Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor))),
        outgoing,
        prompt: Some("hello".into()),
        recorded: Message::User("hello".into()),
        mode: Mode::Default,
        attached: Vec::new(),
        actions: None,
        journal: Some(Arc::new(Mutex::new(journal))),
    };
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    assert_eq!(handle.interrupt(), Interrupted::Stopping);
    assert_eq!(handle.interrupt(), Interrupted::Stopping);
    release.send(()).unwrap();
    let mut answer = Interrupted::Stopping;
    eventually(|| {
        answer = handle.interrupt();
        answer != Interrupted::Stopping
    });
    assert_eq!(answer, Interrupted::Saved(Vec::new()));
    // The Turn was interrupted before it sent anything.
    assert!(submitted.events.recv_timeout(WAIT).is_err());
    assert!(provider.requests().is_empty());
}

#[test]
fn a_dropped_handle_ends_its_owner_thread_after_the_running_turn() {
    let mut held = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    );
    let first = held.hold_prompt("first");
    let provider = held.shared();
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let running = handle.submit(turn(&mut chat, "first", None, &kept));
    eventually(|| provider.requests().len() == 1);
    chat.fail();
    let queued = handle.submit(turn(&mut chat, "second", None, &kept));
    drop(handle);
    first.send(vec![text("one")]).unwrap();
    until_end(&running.events, &mut |_| None).1.unwrap();
    // The owner thread ended: the queued Turn was dropped without an event.
    assert!(matches!(
        queued.events.recv_timeout(WAIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    assert_eq!(provider.requests().len(), 1);
}

#[test]
fn the_handle_tells_when_an_interrupted_turn_has_ended() {
    let (gated, release) = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .gated(&["slow"]);
    let provider = gated.shared();
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    assert!(handle.interrupted_ended());
    let submitted = handle.submit(turn(&mut chat, "hello", None, &kept));
    eventually(|| provider.requests().len() == 1);
    assert!(matches!(handle.interrupt(), Interrupted::Saved(_)));
    // The request ignores the interrupt until its gate opens.
    assert!(!handle.interrupted_ended());
    // The gate opens for every step of the reply.
    drop(release);
    let _ = until_end(&submitted.events, &mut |_| None);
    eventually(|| handle.interrupted_ended());
}

#[test]
fn a_handle_with_no_actions_sends_no_tools_and_records_the_reply() {
    let provider = provider(vec![vec![text("Hello there.")]]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn(&mut chat, "hello", None, &kept));
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(matches!(result, Ok(None)));
    assert_eq!(handle.recorded(), Ok(()));
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].tools.is_empty());
    assert!(kept.0.lock().unwrap().iter().any(|record| matches!(record,
        Record::Message(Message::AssistantBlocks(blocks)) if blocks == &[text("Hello there.")])));
}

#[test]
fn an_interrupt_token_stops_the_turn_from_another_thread() {
    let mut held = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    );
    let _never = held.hold_prompt("hello");
    let provider = held.shared();
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let token = handle.interrupt_token();
    let submitted = handle.submit(turn(&mut chat, "hello", None, &kept));
    eventually(|| provider.requests().len() == 1);
    let other = thread::spawn(move || {
        let _ = token.interrupt();
    });
    // The client's thread waits on the event channel meanwhile.
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    other.join().unwrap();
    assert!(
        matches!(result, Err(TurnError::Interrupted)),
        "{:?}",
        result.err()
    );
    assert!(submitted.interrupt.is_set());
    assert!(submitted.cancel.is_cancelled());
}

#[test]
fn the_next_turn_starts_at_once_while_an_interrupted_turn_still_ends() {
    let provider = provider(vec![
        vec![call(
            "install",
            "Bash",
            serde_json::json!({"command": "npm install", "description": "Install"}),
        )],
        vec![text("two")],
    ]);
    let mut chat = signed_in(&provider);
    let ran = Ran::default();
    let (release, gate) = mpsc::channel();
    *ran.1.lock().unwrap() = Some(gate);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let first = handle.submit(turn(
        &mut chat,
        "install it",
        Some((shell_actions(&ran), None)),
        &kept,
    ));
    loop {
        if let Event::Ask(_, _, reply) = first.events.recv_timeout(WAIT).unwrap() {
            reply.send(Answer::Yes).unwrap();
            break;
        }
    }
    // The command runs and ignores the interrupt until the gate opens.
    eventually(|| !ran.0.lock().unwrap().is_empty());
    assert!(matches!(handle.interrupt(), Interrupted::Saved(_)));
    chat.fail();
    let second = handle.submit(turn(&mut chat, "second", None, &kept));
    let (_, result) = until_end(&second.events, &mut |_| None);
    assert!(matches!(result, Ok(None)), "{:?}", result.err());
    assert!(!handle.interrupted_ended());
    release.send(()).unwrap();
    let (_, result) = until_end(&first.events, &mut |_| None);
    assert!(result.is_err());
    eventually(|| handle.interrupted_ended());
    // The interrupted Turn's late result was fenced: the journal never took it.
    let records = kept.0.lock().unwrap();
    assert!(
        !records.iter().any(|record| matches!(record,
            Record::Message(Message::UserBlocks(blocks))
                if blocks.iter().any(|b| matches!(b, Content::ToolResult(_))))),
        "{records:?}"
    );
    assert!(records.iter().any(|record| matches!(record,
        Record::Message(Message::AssistantBlocks(blocks)) if blocks == &[text("two")])));
}
