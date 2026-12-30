use std::io;
use std::sync::mpsc::Receiver;
use std::thread;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::recording::Recording;
use crate::application::assembly::Journal;
use crate::application::chat::{Chat, Credential, Provider};
use crate::application::client::ClientCapabilities;
use crate::application::hooks::{Blocked, Context, Responses};
use crate::application::session::Opened;
use crate::application::tools::agent::{Fork, Switches};
use crate::application::tools::search::{FileHits, FileQuery, Found, LineQuery, SearchResult};
use crate::application::tools::{web_fetch, ShellCommand, ShellRun};
use crate::domain::action::ResultBlock;
use crate::domain::journal::Reopened;
use crate::domain::permission::Places;
use crate::domain::permission::Policy;
use crate::domain::permission::{Launch, Rule};
use crate::domain::session::Entrypoint;
use crate::domain::worktree;

/// The longest a test waits for what it expects: it only ends one that hangs.
const WAIT: Duration = Duration::from_secs(60);

/// Effects that run every command and fetch one page, and keep the commands they ran. A command
/// waits, without looking at its Cancel, until the test opens the gate when one is set.
/// A background command ends at the first poll.
#[derive(Clone, Default)]
struct Ran(
    Arc<Mutex<Vec<String>>>,
    Arc<Mutex<Option<Receiver<()>>>>,
    Option<String>,
    bool, // The workspace is a repository.
);

impl Effects for Ran {
    fn start_task(&mut self, command: &ShellCommand<'_>, _: &str) -> Result<tools::Task, String> {
        self.0.lock().unwrap().push(command.command.to_owned());
        self.2 = Some("b1".into());
        Ok(tools::Task {
            id: "b1".into(),
            file: PathBuf::from(r"D:\p\tasks\b1.output"),
        })
    }
    fn ended_task(&mut self, _: Option<Duration>) -> Option<(String, i32)> {
        self.2.take().map(|id| (id, 0))
    }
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
            output: "installed".into(),
            code: Some(0),
            ..ShellRun::default()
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
    fn exists(&self, path: &Path) -> bool {
        self.3 && path.ends_with(".git")
    }
    fn make_agent_worktree(
        &mut self,
        root: &Path,
        name: &str,
        _: &Cancel,
    ) -> Result<tools::agent::Checkout, worktree::Unmade> {
        let made = worktree::Made {
            path: root.join(".ryuzi/worktrees").join(name),
            repository: root.to_owned(),
            branch: format!("worktree-{name}"),
            base: "base".into(),
            lock: worktree::agent_lock_reason(name, 7),
        };
        self.0.lock().unwrap().push(format!("locked {name}"));
        Ok(tools::agent::Checkout {
            session: made.entered(root.to_owned()),
            verify: Box::new(|_| true),
        })
    }
    fn unlock_worktree(&mut self, made: &worktree::Session) -> Result<(), String> {
        let name = made.path.file_name().unwrap().to_string_lossy();
        self.0.lock().unwrap().push(format!("unlocked {name}"));
        Ok(())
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
    fn agent_output(&mut self, id: &str, _: &Path, _: &str) -> Result<PathBuf, String> {
        Ok(PathBuf::from(r"D:\p\tasks").join(format!("{id}.output")))
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, _: &[u8]) -> io::Result<PathBuf> {
        Ok(folder.join(format!("{id}.json")))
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
    stop_notice: bool,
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
            Hook::Stop { .. } if self.stop_notice => {
                report(Progress::InvalidMatcher("Stop", "(?=x)"));
                Ok(Responses::default())
            }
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
        request: |_| {},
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

/// `actions` without the fork type: only then does a call of the shell wait for its sub-agent
/// (agent-shell-offer-120x40.json, foreground-unset and foreground-false-running).
fn waiting<E: Effects>(actions: SharedActions<E>) -> SharedActions<E> {
    let switches = Switches {
        fork: Fork::Off,
        ..Switches::default()
    };
    (actions.lock().unwrap()).enable_agents_with(&Default::default(), Vec::new(), None, switches);
    actions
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
    turn_of(
        chat,
        prompt,
        actions,
        Some(Arc::new(Mutex::new(Recorder::new(Box::new(kept.clone()))))),
    )
}

/// Runs `turn` on a thread of its own: its events and whether its prompt was recorded.
fn start(turn: Turn<Ran>) -> (Receiver<Event>, Receiver<Result<(), PromptFailure>>) {
    let (send, events) = mpsc::channel();
    let (ready, recorded) = mpsc::channel();
    let interrupt = Interrupt::default();
    let cancel = Cancel::with_interrupt(interrupt.clone());
    thread::spawn(move || {
        let session = SessionState::default();
        run(
            turn,
            interrupt,
            cancel,
            &environment(),
            send,
            ready,
            &session,
            &AtomicBool::new(false),
        )
    });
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
        Event::Requesting => "Requesting".into(),
        Event::CompactionStarted => "CompactionStarted".into(),
        Event::CompactionFinished(_) => "CompactionFinished".into(),
        Event::Delta(_) => "Delta".into(),
        Event::Replied(output) => format!("Replied({output})"),
        Event::AccountRefused(..) => "AccountRefused".into(),
        Event::AgentReply(text, _) => format!("AgentReply({text})"),
        Event::AgentMessage(text) => {
            let (from, _) = crate::domain::agent_message::unframed(text).expect("a frame");
            format!("AgentMessage({from})")
        }
        Event::AgentStarted(started) => format!("AgentStarted({})", started.call),
        Event::AgentPart(_) => "AgentPart".into(),
        Event::AgentAnswered(called, _) => format!("AgentAnswered({})", called.call.id),
        Event::Ask(call, ..) => format!("Ask({})", call.name),
        Event::Collect(..) => "Collect".into(),
        Event::Plan(..) => "Plan".into(),
        Event::Running(id) => format!("Running({id})"),
        Event::Answered { id, .. } => format!("Answered({id})"),
        Event::Notice(text) => format!("Notice({text})"),
        Event::PicturesRemoved(text) => format!("PicturesRemoved({text})"),
        Event::Loaded(..) => "Loaded".into(),
        Event::Reported(report) => format!("Reported({})", report.from),
        Event::Stopped(_) => "Stopped".into(),
        Event::Began(began) => format!("Began({})", began.task.id),
        Event::Ended(ended) => format!("Ended({})", ended.ended.task.id),
        Event::Delegated(task) => format!("Delegated({})", task.task.id),
        Event::Progress(progress) => {
            let told = progress.tool.as_ref().map(|tool| &tool.id);
            format!("Progress({})", told.or(progress.summary.as_ref()).unwrap())
        }
        Event::TakePrompts(_) => "TakePrompts".into(),
        Event::Unrecorded(_) => "Unrecorded".into(),
        Event::Part(_) => "Part".into(),
        Event::Fallback(model) => format!("Fallback({model})"),
        Event::StopBlock(text) => format!("StopBlock({text})"),
        Event::StopCapped(text) => format!("StopCapped({text})"),
        Event::StopHookError => "StopHookError".into(),
        Event::Reminded(text) => format!("Reminded({text})"),
        Event::GoingOn(why, model) => format!("GoingOn({why:?}, {model})"),
        Event::Hook(hook) => format!("Hook({})", hook.name),
        Event::ToolUseSummary { summary, .. } => format!("ToolUseSummary({summary})"),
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
fn an_agent_call_with_an_unknown_alias_returns_the_resolvers_refusal_without_sending() {
    let agent = call(
        "agent",
        "Agent",
        serde_json::json!({"description": "Check", "prompt": "Check the marker",
            "model": "haiku", "subagent_type": "general-purpose", "run_in_background": false}),
    );
    let provider = provider(vec![vec![agent], vec![text("Went on.")]]);
    let mut chat = signed_in(&provider);
    // This Provider lists only main-model. The same alias resolves on an open catalog.
    let expected = chat.resolve("haiku").unwrap_err();
    assert_eq!(
        expected,
        crate::domain::model::Unresolved::Unknown("haiku".into())
    );
    let resolve = chat.resolver();
    let actions = print_actions(&Ran::default());
    actions
        .lock()
        .unwrap()
        .resolve_subagent_models(Arc::new(move |selected| {
            resolve(selected)
                .map(|model| model.id.into())
                .map_err(|why| {
                    assert_eq!(why, expected);
                    "alias refused by resolver".into()
                })
        }));
    let mut handle = Handle::new(environment());
    let (_, result, _, _) = limited(&mut handle, &mut chat, "check", actions, Options::default());
    let turn = result.unwrap().unwrap();
    assert!(format!("{:?}", turn.messages).contains("alias refused by resolver"));
    assert_eq!(provider.requests().len(), 2);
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
        Some((waiting(shell_actions(&Ran::default())), None)),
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
fn the_shell_runs_stop_before_handing_the_queued_sub_agent_to_the_client() {
    let provider = provider(vec![
        vec![call(
            "agent",
            "Agent",
            serde_json::json!({"description": "Check", "prompt": "Check the marker",
                "subagent_type": "general-purpose", "run_in_background": true}),
        )],
        vec![text("Queued.")],
    ]);
    let mut chat = signed_in(&provider);
    let actions = shell_actions(&Ran::default());
    let seen = Seen {
        stop_notice: true,
        ..Seen::default()
    };
    let hooks = hooks(&seen).turn(PathBuf::from("t.jsonl"), "prompt-1".into(), None);
    let turn = turn(
        &mut chat,
        "check",
        Some((actions.clone(), Some(hooks))),
        &Kept::default(),
    );
    let (events, _) = start(turn);
    let mut notices = Vec::new();
    loop {
        match events.recv_timeout(WAIT).expect("an event") {
            Event::Notice(text) => notices.push(text),
            Event::Ask(_, _, reply) => reply.send(Answer::Yes).unwrap(),
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::End { launch, result, .. } => {
                assert_eq!(result.unwrap().unwrap().reply.text, "Queued.");
                assert!(launch.is_some());
                break;
            }
            _ => {}
        }
    }
    assert_eq!(
        notices,
        [Progress::InvalidMatcher("Stop", "(?=x)").not_run().unwrap()]
    );
    assert_eq!(provider.requests().len(), 2);
    assert!(actions.lock().unwrap().agents.has_launches());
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
    let (release, gate) = mpsc::channel();
    let journal = Recorder::new(Box::new(Gated(Mutex::new(Some(gate)))));
    let turn = turn_of::<Ran>(
        &mut chat,
        "hello",
        None,
        Some(Arc::new(Mutex::new(journal))),
    );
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
fn waiting_for_the_record_preserves_the_failure_for_an_interrupt() {
    let provider = provider(Vec::new());
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    let hooks = hooks(&Seen {
        block: true,
        ..Seen::default()
    })
    .turn(PathBuf::from("t.jsonl"), "prompt".into(), None);
    let _submitted = handle.submit(turn(
        &mut chat,
        "blocked",
        Some((shell_actions(&Ran::default()), Some(hooks))),
        &Kept::default(),
    ));
    let failure = handle.recorded().unwrap_err();
    assert!(matches!(failure, PromptFailure::Blocked(_)));
    assert_eq!(handle.interrupt(), Interrupted::Failed(failure));
}

#[test]
fn queued_turns_keep_the_journal_bound_at_submit() {
    let mut held = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    );
    let release = held.hold_prompt("first");
    let provider = held.shared();
    let mut chat = signed_in(&provider);
    let mut handle = Handle::<Ran>::new(environment());
    let first = Prompts::default();
    let second = Prompts::default();
    let mut submit = |chat: &mut Chat, prompt, journal| {
        let turn = recorded_in(chat, prompt, journal);
        handle.journal = turn.journal;
        handle.submit_prompt(turn.input)
    };
    let running = submit(&mut chat, "first", &first);
    eventually(|| provider.requests().len() == 1);
    chat.fail();
    let queued = submit(&mut chat, "second", &second);
    chat.fail();
    let last = submit(&mut chat, "third", &first);
    release.send(vec![text("done")]).unwrap();
    for submitted in [running, queued, last] {
        until_end(&submitted.events, &mut |_| None).1.unwrap();
    }
    assert_eq!(*first.0.lock().unwrap(), [Some(Mode::Default); 2]);
    assert_eq!(*second.0.lock().unwrap(), [Some(Mode::Default)]);
}

#[test]
fn an_interrupt_stops_the_running_turn_even_with_another_queued() {
    let mut held = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    );
    let _first = held.hold_prompt("first");
    let provider = held.shared();
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut handle = Handle::new(environment());
    let running = handle.submit(turn(&mut chat, "first", None, &kept));
    eventually(|| provider.requests().len() == 1);
    chat.fail();
    let queued = handle.submit(turn(&mut chat, "second", None, &kept));
    assert_eq!(
        handle.interrupt_token().interrupt(),
        Interrupted::Saved(vec![])
    );
    assert!(running.interrupt.is_set());
    assert!(!queued.interrupt.is_set());
    until_end(&queued.events, &mut |_| None).1.unwrap();
    assert_eq!(provider.requests().len(), 2);
}

#[test]
fn an_interrupt_ends_the_wait_for_queued_prompts() {
    let provider = provider(vec![vec![glob()]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn(
        &mut chat,
        "list",
        Some((shell_actions(&Ran::default()), None)),
        &Kept::default(),
    ));
    let _handoff = loop {
        match submitted.events.recv_timeout(WAIT).unwrap() {
            Event::Ask(_, _, reply) => reply.send(Answer::Yes).unwrap(),
            Event::TakePrompts(reply) => break reply,
            _ => {}
        }
    };
    assert!(matches!(handle.interrupt(), Interrupted::Saved(_)));
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(matches!(result, Err(TurnError::Failed(why)) if why == "Turn replaced"));
    assert_eq!(provider.requests().len(), 1);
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

/// The user's prices of the main Model and the helper Model: 12 input tokens at $4/M and 5
/// output tokens at $20/M cost $0.000148, as print mode's budget tests price a reply.
fn prices(helper: bool) -> serde_json::Value {
    let rates = serde_json::json!({"inputUsdPerMillion": 4, "outputUsdPerMillion": 20});
    let mut prices = serde_json::json!({"anthropic::main-model": rates.clone()});
    if helper {
        prices["anthropic::helper-model"] = rates;
    }
    prices
}

/// A Provider whose replies are `turns`, each reporting 12 input and 5 output tokens.
fn priced_provider(turns: Vec<Vec<Content>>) -> Arc<Recording> {
    let mut recording = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(turns);
    recording.input_tokens = 12;
    recording.output_tokens = 5;
    recording.shared()
}

fn usd(value: &str) -> Usd {
    Usd::budget(value).unwrap()
}

/// The Actions print mode runs a Turn with: no answer capabilities, print mode's entrypoint.
fn print_actions(ran: &Ran) -> SharedActions<Ran> {
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: Some(PathBuf::from(r"D:\p")),
    };
    let mut actions = Actions::new(Policy::default(), places, ran.clone())
        .for_client(ClientCapabilities::none(), Entrypoint::Print);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    Arc::new(Mutex::new(actions))
}

/// What a Turn read to its end gives: its events, its result, what it spent and its journal.
type Limited = (
    Vec<String>,
    Result<Option<tools::Turn>, TurnError>,
    Spent,
    Kept,
);

/// Submits a Turn of `prompt` with `actions` and `options` through `handle` and reads it to its
/// end, answering every question with yes.
fn limited(
    handle: &mut Handle<Ran>,
    chat: &mut Chat,
    prompt: &str,
    actions: SharedActions<Ran>,
    options: Options,
) -> Limited {
    let kept = Kept::default();
    let mut turn = turn(chat, prompt, Some((actions, None)), &kept);
    turn.input.options = options;
    let submitted = handle.submit(turn);
    let mut seen = Vec::new();
    loop {
        let event = submitted.events.recv_timeout(WAIT).expect("an event");
        seen.push(name(&event));
        match event {
            Event::End { result, spent, .. } => return (seen, result, *spent, kept),
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::Ask(_, _, reply) | Event::Plan(_, reply) | Event::Collect(_, reply) => {
                reply.send(Answer::Yes).unwrap();
            }
            _ => {}
        }
    }
}

fn budget(value: &str) -> Options {
    Options {
        budget: Some(usd(value)),
        ..Options::default()
    }
}

fn glob() -> Content {
    call("glob", "Glob", serde_json::json!({"pattern": "*.txt"}))
}

fn foreground_agent() -> Content {
    call(
        "agent",
        "Agent",
        serde_json::json!({"description": "Check", "prompt": "Check the marker.",
            "run_in_background": false, "subagent_type": "general-purpose"}),
    )
}

fn web_fetch() -> Content {
    call(
        "fetch",
        "WebFetch",
        serde_json::json!({"url": "https://example.org/", "prompt": "Read it."}),
    )
}

/// print_budget_reports_the_answering_models_cost_and_stops_at_equality: a reply that costs the
/// whole budget ends the Turn with the budget's end, and the request carried the budget.
#[test]
fn a_reply_that_reaches_the_budget_ends_the_turn_with_the_budget() {
    let provider = priced_provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let actions = print_actions(&Ran::default());
    let (seen, result, spent, _) =
        limited(&mut handle, &mut chat, "hello", actions, budget("0.000148"));
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::Budget(usd("0.000148")), "{seen:?}");
    assert_eq!(turn.reply.text, "Hello.");
    assert_eq!(handle.total().to_string(), "0.000148");
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0]
        .context
        .reminders
        .iter()
        .any(|r| r.contains("USD budget: $0/$0.000148; $0.000148 remaining")));
}

/// A turn limit of 1 with a reply that holds a tool call: the call runs and its result is
/// recorded, and the Turn ends before a second request with the turn limit's end.
#[test]
fn a_turn_limit_of_one_ends_the_turn_after_one_round() {
    let provider = priced_provider(vec![vec![glob()], vec![text("Never sent.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    let options = Options {
        max_turns: Some(1),
        ..Options::default()
    };
    let (seen, result, spent, kept) = limited(
        &mut handle,
        &mut chat,
        "list",
        print_actions(&Ran::default()),
        options,
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::MaxTurns(1), "{seen:?}");
    assert_eq!(provider.requests().len(), 1);
    assert!(
        matches!(turn.messages.as_slice(),
            [Message::AssistantBlocks(_), Message::UserBlocks(results)]
                if matches!(results.as_slice(), [Content::ToolResult(r)] if r.tool_use_id == "glob")),
        "{:?}",
        turn.messages
    );
    assert!(kept.0.lock().unwrap().iter().any(|record| matches!(record,
        Record::Message(Message::UserBlocks(blocks))
            if matches!(blocks.as_slice(), [Content::ToolResult(_), ..]))));
}

/// A turn limit of 1 with a reply that stopped for a tool call and holds none: the Turn ends
/// with the limit's end before it asks again, not with a failed request.
#[test]
fn a_turn_limit_also_stops_a_turn_that_would_ask_again() {
    let mut provider = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(vec![
        vec![text("Now the report.")],
        vec![text("Never sent.")],
    ]);
    provider.first_stop_reason = Some("tool_use".into());
    let provider = provider.shared();
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    let options = Options {
        max_turns: Some(1),
        ..Options::default()
    };
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "report",
        print_actions(&Ran::default()),
        options,
    );
    result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::MaxTurns(1), "{seen:?}");
    assert_eq!(provider.requests().len(), 1);
}

/// print_budget_charges_a_foreground_sub_agents_reply (tests/tool_loop/budget.rs): the
/// sub-agent's reply is charged, and the Turn ends before another conversation request with
/// the budget's end, $0.000296 spent.
#[test]
fn a_foreground_sub_agents_reply_is_charged_to_the_budget() {
    let provider = priced_provider(vec![vec![foreground_agent()], vec![text("Fine.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "check",
        print_actions(&Ran::default()),
        budget("0.0002"),
    );
    result.unwrap();
    assert_eq!(spent.ending, Ending::Budget(usd("0.0002")), "{seen:?}");
    assert_eq!(usd("0.0002").to_string(), "0.0002");
    assert_eq!(provider.requests().len(), 2);
    assert_eq!(handle.total().to_string(), "0.000296");
    assert_eq!(spent.isolated.input_tokens, 12);
}

/// print_budget_charges_the_web_fetch_helpers_reply: the helper's reply is charged, the call
/// answers, and the Turn ends before another conversation request with the budget's end.
#[test]
fn a_web_fetch_helpers_reply_is_charged_to_the_budget() {
    let provider = priced_provider(vec![vec![web_fetch()], vec![text("Read.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(true));
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "fetch",
        shell_actions(&Ran::default()),
        budget("0.0002"),
    );
    result.unwrap();
    assert_eq!(spent.ending, Ending::Budget(usd("0.0002")), "{seen:?}");
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].model, "helper-model");
    assert_eq!(handle.total().to_string(), "0.000296");
}

/// print_budget_refuses_an_unpriced_web_fetch_helper: nothing goes to a helper Model without
/// verified pricing; the call fails as a helper that could not answer, and the Turn goes on.
#[test]
fn an_unpriced_web_fetch_helper_is_refused_under_a_budget() {
    let provider = priced_provider(vec![vec![web_fetch()], vec![text("Done.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "fetch",
        shell_actions(&Ran::default()),
        budget("0.01"),
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::Completed(0), "{seen:?}");
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|request| request.model == "main-model"));
    assert!(
        format!("{:?}", turn.messages).contains("The helper Model could not summarize the page."),
        "{:?}",
        turn.messages
    );
    assert_eq!(handle.total().to_string(), "0.000296");
}

/// print_budget_refuses_an_automatic_follow_up_without_a_usage_checkpoint: a metered reply with
/// no visible output is not followed up, and the Turn fails with the budget's refusal.
#[test]
fn a_metered_follow_up_without_usage_fails_the_turn() {
    let mut recording = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(vec![vec![]]);
    recording.follow_up = true;
    let provider = recording.shared();
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (_, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "hello",
        print_actions(&Ran::default()),
        budget("0.000001"),
    );
    assert!(
        matches!(&result, Err(TurnError::Invalid(why))
            if why == "Cannot enforce --max-budget-usd before an automatic follow-up without usage."),
        "{:?}",
        result.err()
    );
    assert_eq!(provider.requests().len(), 1);
}

/// print_budget_refuses_a_sub_agents_automatic_follow_up: a metered sub-agent reply with no
/// visible output interrupts the Turn, which ends as an interrupted one does.
#[test]
fn a_metered_sub_agents_follow_up_interrupts_the_turn() {
    let mut recording = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(vec![vec![foreground_agent()], vec![]]);
    recording.follow_up = true;
    let provider = recording.shared();
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (_, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "check",
        print_actions(&Ran::default()),
        budget("0.01"),
    );
    assert!(
        matches!(result, Err(TurnError::Interrupted)),
        "{:?}",
        result.err()
    );
    assert_eq!(provider.requests().len(), 2);
}

/// A sub-agent follow-up on the free Provider outside a Combo is not metered, so it is not
/// refused.
#[test]
fn a_free_sub_agents_follow_up_is_not_refused() {
    let mut recording = Recording::new(
        "opencode-free",
        "OpenCode Free",
        &["main-model"],
        Some("main-model"),
    )
    .turns(vec![vec![foreground_agent()], vec![], vec![text("Done.")]]);
    recording.follow_up = true;
    let provider = recording.shared();
    let store = Memory::default().with("opencode-free", Credential::api_key("synthetic"));
    let mut chat = Chat::new(vec![provider.clone() as Arc<dyn Provider>], Box::new(store));
    chat.login("opencode-free").unwrap();
    let mut handle = Handle::new(environment());
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "check",
        print_actions(&Ran::default()),
        budget("0.01"),
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::Completed(0), "{seen:?}");
    assert_eq!(turn.reply.text, "Done.");
    assert_eq!(provider.requests().len(), 3);
}

/// a_sub_agent_ending_within_its_turn_is_told_there_and_in_a_turn_of_its_own: a sub-agent the
/// Turn launches in the background runs from its call on, beside the Turn (ADR 0091), and spends
/// apart from it: 24 input tokens in the Turn's usage, its own 12 charged to the Session's total
/// and counted with its end once the main conversation took it up.
#[test]
fn a_background_sub_agents_usage_comes_apart_from_the_turns() {
    let launch = call(
        "agent",
        "Agent",
        serde_json::json!({"description": "Say SUB_ALPHA", "prompt": "Say the word SUB_ALPHA."}),
    );
    let provider = priced_provider(vec![vec![launch], vec![text("SAID")], vec![text("SAID")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let ran = Ran::default();
    let actions = print_actions(&ran);
    handle.actions = Some(actions.clone());
    handle.start_agents_at_launch(move || ran.clone(), || {});
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "Run the sub-agent.",
        actions.clone(),
        Options::default(),
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(turn.reply.text, "SAID", "{seen:?}");
    assert_eq!(turn.reply.usage.input_tokens, 24);
    assert_eq!(spent.apart.input_tokens, 0);
    assert_eq!(spent.isolated.input_tokens, 0);
    let started = std::time::Instant::now();
    while actions.lock().unwrap().agents.stats.completed == 0 {
        assert!(started.elapsed() < WAIT, "the sub-agent's end");
        actions.lock().unwrap().take_up_ends();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(provider.requests().len(), 3);
    assert_eq!(handle.total(), usd("0.000444"));
    let stats = &actions.lock().unwrap().agents.stats;
    assert_eq!((stats.launched, stats.completed, stats.failed), (1, 1, 0));
    assert_eq!(stats.usage.input_tokens, 12);
}

/// print_budget_stops_before_tool_results_and_updates_the_remaining_amount: the second request
/// carries the budget with the first reply's cost, in place of the first request's.
#[test]
fn the_budget_reminder_of_a_tool_round_replaces_the_previous_one() {
    let provider = priced_provider(vec![vec![glob()], vec![text("Listed.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "List files.",
        print_actions(&Ran::default()),
        budget("0.00025"),
    );
    result.unwrap();
    assert_eq!(spent.ending, Ending::Budget(usd("0.00025")), "{seen:?}");
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let budgets = |index: usize| -> Vec<String> {
        let reminders = &requests[index].context.reminders;
        reminders
            .iter()
            .filter(|r| r.contains("USD budget"))
            .cloned()
            .collect()
    };
    assert_eq!(budgets(0).len(), 1);
    assert!(budgets(0)[0].contains("USD budget: $0/$0.00025; $0.00025 remaining"));
    assert_eq!(budgets(1).len(), 1);
    assert!(budgets(1)[0].contains("USD budget: $0.000148/$0.00025; $0.000102 remaining"));
    assert_eq!(handle.total().to_string(), "0.000296");
}

/// print_budget_is_shared_across_queued_turns_and_prices_only_the_fallback_that_answered, its
/// budget: the second Turn's check counts the first Turn's cost.
#[test]
fn the_budget_counts_the_earlier_turns_of_the_session() {
    let provider = priced_provider(vec![vec![text("First.")], vec![text("Second.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let actions = print_actions(&Ran::default());
    let (_, first, spent, _) = limited(
        &mut handle,
        &mut chat,
        "first",
        actions.clone(),
        budget("0.00017"),
    );
    first.unwrap();
    assert_eq!(spent.ending, Ending::Completed(0));
    assert_eq!(handle.total().to_string(), "0.000148");
    chat.fail();
    let (_, second, spent, _) =
        limited(&mut handle, &mut chat, "second", actions, budget("0.00017"));
    second.unwrap();
    assert_eq!(spent.ending, Ending::Budget(usd("0.00017")));
    assert_eq!(handle.total().to_string(), "0.000296");
}

/// print_limits_reject_invalid_numbers_and_unpriced_budgets_before_dispatch: a budget refuses a
/// Model without verified pricing before anything is sent, and accepts a priced one.
#[test]
fn the_pricing_check_refuses_an_unpriced_model_under_a_budget() {
    use crate::application::combo::Target;
    let model = |id: &str| crate::domain::model::ModelRef {
        provider: "anthropic".into(),
        id: id.into(),
    };
    let priced = prices(false);
    let none = serde_json::Value::Null;
    let limit = Some(usd("0.01"));
    let refused = Err(pricing::UNPRICED);
    assert_eq!(
        pricing::UNPRICED,
        "Cannot enforce --max-budget-usd without verified model pricing. No request was sent."
    );
    let main = model("main-model");
    assert_eq!(
        pricing::check(&none, limit, "env", &main, None, &[]),
        refused
    );
    assert_eq!(
        pricing::check(&priced, limit, "env", &main, None, &[]),
        Ok(())
    );
    let backup = Some("backup");
    assert_eq!(
        pricing::check(&priced, limit, "env", &main, backup, &[]),
        refused
    );
    assert_eq!(pricing::check(&none, None, "env", &main, None, &[]), Ok(()));
    let target = |model: &str| Target {
        provider: "anthropic".into(),
        model: model.into(),
        account: None,
        weight: 1,
    };
    let targets = [target("main-model")];
    assert_eq!(
        pricing::check(&priced, limit, "combo", &main, None, &targets),
        Ok(())
    );
    assert_eq!(
        pricing::check(&priced, limit, "combo", &main, None, &[]),
        refused
    );
}

#[test]
fn a_turn_without_actions_still_enforces_its_budget() {
    let provider = priced_provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let mut turn = turn(&mut chat, "hello", None, &Kept::default());
    turn.input.options = budget("0.0001");
    let submitted = handle.submit(turn);
    loop {
        if let Event::End { result, spent, .. } = submitted.events.recv_timeout(WAIT).unwrap() {
            assert!(result.unwrap().is_none());
            assert_eq!(spent.ending, Ending::Budget(usd("0.0001")));
            break;
        }
    }
    assert_eq!(handle.total().to_string(), "0.000148");
    assert!(provider.requests()[0]
        .context
        .reminders
        .iter()
        .any(|r| r.contains("USD budget: $0/$0.0001; $0.0001 remaining")));
}

#[test]
fn a_turn_without_actions_refuses_an_unmetered_follow_up() {
    let mut recording = Recording::new(
        "anthropic",
        "Anthropic",
        &["main-model"],
        Some("main-model"),
    )
    .turns(vec![vec![]]);
    recording.follow_up = true;
    let mut chat = signed_in(&recording.shared());
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let mut turn = turn(&mut chat, "hello", None, &Kept::default());
    turn.input.options = budget("0.01");
    let submitted = handle.submit(turn);
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(matches!(result, Err(TurnError::Invalid(why)) if why == pricing::UNMETERED_FOLLOW_UP));
}

/// Without a budget the Session's total still adds every priced reply, and the cost of a usage
/// is what print mode's records report for it.
#[test]
fn a_turn_without_a_budget_still_adds_to_the_sessions_total() {
    let provider = priced_provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let (_, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "hello",
        print_actions(&Ran::default()),
        Options::default(),
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(spent.ending, Ending::Completed(0));
    assert_eq!(handle.total().to_string(), "0.000148");
    let cost = handle.cost("anthropic", "main-model", &turn.reply.usage);
    assert_eq!(
        cost.map(|cost| cost.to_string()).as_deref(),
        Some("0.000148")
    );
    assert_eq!(
        handle.cost("anthropic", "unpriced", &turn.reply.usage),
        None
    );
}

/// A Provider whose main Model fails as an overloaded Model fails once its retries are spent,
/// before any content; any other Model answers as `inner` does. It keeps the Models it refused.
struct Overloaded {
    inner: Arc<Recording>,
    refused: Mutex<Vec<String>>,
}

impl Provider for Overloaded {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn counts_tokens(&self, key: &Credential) -> bool {
        self.inner.counts_tokens(key)
    }

    fn count_tokens(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[tools::ToolSpec],
        key: &Credential,
        stop: &Interrupt,
        limit: Option<Duration>,
    ) -> Result<Option<u64>, TurnError> {
        self.inner
            .count_tokens(model, messages, tools, key, stop, limit)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if request.model == "main-model" {
            self.refused.lock().unwrap().push(request.model.clone());
            return Err(TurnError::Overloaded(Box::new(
                crate::domain::turn::Answer {
                    status: 529,
                    message: "Overloaded.".into(),
                    ..Default::default()
                },
            )));
        }
        self.inner
            .stream(request, credential, delta, event, interrupt)
    }
}

/// A Provider that announces, before `inner` answers, a first retry three times, as a long wait
/// does, and a second retry once.
struct Retried(Arc<Recording>);

impl Provider for Retried {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn name(&self) -> &str {
        self.0.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.0.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        for (attempt, seconds) in [(1, 90), (1, 60), (1, 30), (2, 1)] {
            event(Part::Retry(Retrying {
                attempt,
                max_retries: 10,
                delay: Duration::from_secs(seconds),
                error: TurnError::Answered(Box::new(crate::domain::turn::Answer {
                    status: 529,
                    ..Default::default()
                })),
            }));
        }
        self.0.stream(request, credential, delta, event, interrupt)
    }
}

/// A journal that keeps the attempt and wait of each Provider error it records.
#[derive(Clone, Default)]
struct Errors(Arc<Mutex<Vec<(u32, u64)>>>);

impl super::super::session::Journal for Errors {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        Ok(())
    }

    fn provider_error(&mut self, retrying: &Retrying) -> Result<(), String> {
        let wait = retrying.delay.as_secs();
        self.0.lock().unwrap().push((retrying.attempt, wait));
        Ok(())
    }
}

/// Each retry records its error once, when it is first announced: a long wait's later
/// announcements of the time left record nothing (fixtures/print/retry-after-http-date-529-500.json).
#[test]
fn each_retry_records_its_provider_error_once() {
    let inner = provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in_to(Arc::new(Retried(inner)));
    let errors = Errors::default();
    let mut turn = turn(&mut chat, "hello", None, &Kept::default());
    turn.journal = Some(Arc::new(Mutex::new(Recorder::new(Box::new(
        errors.clone(),
    )))));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(result.unwrap().is_none());
    assert_eq!(*errors.0.lock().unwrap(), [(1, 90), (2, 1)]);
}

/// A Chat signed in to `provider` alone, as `anthropic`.
fn signed_in_to(provider: Arc<dyn Provider>) -> Chat {
    let store = Memory::default().with("anthropic", Credential::api_key("synthetic"));
    let mut chat = Chat::new(vec![provider], Box::new(store));
    chat.login("anthropic").unwrap();
    chat
}

/// print_fallback_switches_only_after_three_overloads_to_a_different_model: the Turn's first
/// request, overloaded before any content, goes once more to the fallback Model, and the client
/// is told.
#[test]
fn an_overloaded_first_request_goes_once_to_the_fallback_model() {
    let inner = provider(vec![vec![text("From the backup.")]]);
    let overloaded = Arc::new(Overloaded {
        inner: inner.clone(),
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(overloaded.clone());
    let mut handle = Handle::new(environment());
    let options = Options {
        fallback: Some("backup".into()),
        ..Options::default()
    };
    let (seen, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "hello",
        print_actions(&Ran::default()),
        options,
    );
    let turn = result.unwrap().expect("a Turn with Actions");
    assert_eq!(turn.reply.text, "From the backup.");
    assert_eq!(turn.reply.model, "backup");
    assert!(seen.contains(&"Fallback(backup)".to_owned()), "{seen:?}");
    assert_eq!(*overloaded.refused.lock().unwrap(), ["main-model"]);
    let sent = inner.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].model, "backup");
}

#[test]
fn a_turn_without_actions_can_fall_back_after_an_overload() {
    let inner = provider(vec![vec![text("From the backup.")]]);
    let overloaded = Arc::new(Overloaded {
        inner: inner.clone(),
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(overloaded.clone());
    let mut handle = Handle::new(environment());
    let mut turn = turn(&mut chat, "hello", None, &Kept::default());
    turn.input.options.fallback = Some("backup".into());
    let submitted = handle.submit(turn);
    let (seen, result) = until_end(&submitted.events, &mut |_| None);
    assert!(result.unwrap().is_none());
    assert!(seen.contains(&"Fallback(backup)".to_owned()), "{seen:?}");
    assert_eq!(*overloaded.refused.lock().unwrap(), ["main-model"]);
    assert_eq!(inner.requests().len(), 1);
    assert_eq!(inner.requests()[0].model, "backup");
}

/// Without a fallback Model the overloaded request fails the Turn, and nothing goes elsewhere.
#[test]
fn without_a_fallback_model_an_overloaded_request_fails_the_turn() {
    let inner = provider(vec![vec![text("Never.")]]);
    let overloaded = Arc::new(Overloaded {
        inner: inner.clone(),
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(overloaded.clone());
    let mut handle = Handle::new(environment());
    let (seen, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "hello",
        print_actions(&Ran::default()),
        Options::default(),
    );
    assert!(
        matches!(result, Err(TurnError::Overloaded(_))),
        "{:?}",
        result.err()
    );
    assert!(
        !seen.iter().any(|event| event.starts_with("Fallback")),
        "{seen:?}"
    );
    assert!(inner.requests().is_empty());
}

/// Hooks whose PreToolUse prepares a PostToolUse hook that reports its start and its end, and
/// whose Stop blocks every time with the same reason when `stop` is set.
struct Progressing {
    stop: bool,
}

impl PromptHooks for Progressing {
    fn run(
        &mut self,
        input: &Input<'_>,
        _: &Interrupt,
        _: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        match input.hook {
            Hook::PreToolUse { .. } => Ok(Responses {
                verdict: Some(hooks::ToolHooks {
                    before: None,
                    after: Some(Box::new(|_, _, _, mut progress| {
                        progress("PostToolUse", Progress::Started);
                        progress(
                            "PostToolUse",
                            Progress::Finished {
                                stdout: "checked\n",
                                stderr: "",
                                exit_code: 0,
                                outcome: hooks::Outcome::Success,
                            },
                        );
                        Vec::new()
                    })),
                    post_progress: None,
                }),
                ..Responses::default()
            }),
            Hook::Stop { .. } if self.stop => Ok(Responses {
                blocks: vec!["keep going".into()],
                ..Responses::default()
            }),
            _ => Ok(Responses::default()),
        }
    }
}

/// The hooks of a Turn of the Session `hooks` gives.
fn turn_hooks(hooks: impl PromptHooks + Send + 'static) -> TurnHooks {
    let session = SessionHooks::new(
        hooks,
        PathBuf::from(r"D:\p\profile"),
        PathBuf::from(r"D:\p\ws"),
        "session-one",
    );
    session.turn(PathBuf::from(r"D:\p\t.jsonl"), "prompt-one".into(), None)
}

/// A PostToolUse hook's progress comes as hook events, with the names print mode writes in
/// stream-json: `PostToolUse` and `PostToolUse:<tool>`, no tool call ID, and what it reported.
#[test]
fn a_post_tool_use_hooks_progress_comes_as_hook_events() {
    let provider = provider(vec![
        vec![call(
            "install",
            "Bash",
            serde_json::json!({"command": "npm install", "description": "Install"}),
        )],
        vec![text("Installed.")],
    ]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let hooks = turn_hooks(Progressing { stop: false });
    let turn = turn(
        &mut chat,
        "install it",
        Some((shell_actions(&Ran::default()), Some(hooks))),
        &kept,
    );
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let mut progress = Vec::new();
    loop {
        match submitted.events.recv_timeout(WAIT).expect("an event") {
            Event::Ask(_, _, reply) => reply.send(Answer::Yes).unwrap(),
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::Hook(hook) if hook.event == "PostToolUse" => progress.push(hook),
            Event::End { result, .. } => {
                result.unwrap();
                break;
            }
            _ => {}
        }
    }
    let after = |progress: Reported| HookProgress {
        event: "PostToolUse",
        name: "PostToolUse:Bash".into(),
        tool_id: String::new(),
        progress,
    };
    let finished = Reported::Finished {
        stdout: "checked\n".into(),
        stderr: String::new(),
        exit_code: 0,
        outcome: hooks::Outcome::Success,
    };
    assert_eq!(progress, [after(Reported::Started), after(finished)]);
}

/// A Stop hook that blocks: the client is told each block's feedback, the reminder goes with the
/// next request, and after the cap's consecutive blocks the Turn ends with its warning, as print
/// mode caps it.
#[test]
fn a_blocking_stop_hook_is_told_and_capped() {
    let provider = provider(Vec::new());
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let hooks = turn_hooks(Progressing { stop: true });
    let turn = turn(
        &mut chat,
        "hello",
        Some((shell_actions(&Ran::default()), Some(hooks))),
        &kept,
    );
    let mut handle = Handle::new(Environment {
        stop_block_cap: || 2,
        ..environment()
    });
    let submitted = handle.submit(turn);
    let (seen, result) = until_end(&submitted.events, &mut |_| None);
    result.unwrap();
    let feedback = format!("StopBlock({})", hooks::stop_feedback("keep going"));
    assert_eq!(
        seen.iter().filter(|event| **event == feedback).count(),
        3,
        "{seen:?}"
    );
    let capped = format!("StopCapped({})", hooks::stop_cap_warning(3));
    assert_eq!(seen.iter().filter(|event| **event == capped).count(), 1);
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[1].messages.last(),
        Some(&hooks::stop_reminder(&["keep going".into()]))
    );
}

/// A stdio tool server that answers with one text of so many characters.
struct LongResult(tools::mcp::Server, usize);

impl tools::mcp::Mcp for LongResult {
    fn servers(&self) -> &[tools::mcp::Server] {
        std::slice::from_ref(&self.0)
    }

    fn is_stdio(&self, _: &str) -> bool {
        true
    }

    fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<tools::mcp::CallResult, String> {
        Ok(tools::mcp::CallResult {
            content: vec![serde_json::json!({"type": "text", "text": "x".repeat(self.1)})],
            is_error: false,
            plain_error: false,
            reconnected_server: None,
        })
    }
}

/// Actions of the shell or of print mode that may call the tool of a [`LongResult`].
fn long_result(characters: usize, shell: bool) -> Actions<Ran> {
    use crate::domain::permission::{Rule, Source};

    let mut policy = Policy::default();
    policy.allow(Rule::parse("mcp__peer__read").unwrap(), Source::CliArg);
    let places = Places {
        working: vec![PathBuf::from("workspace")],
        home: None,
    };
    let actions = Actions::new(policy, places, Ran::default());
    let mut actions = match shell {
        true => actions.for_client(ClientCapabilities::all(), Entrypoint::Shell),
        false => actions.for_client(ClientCapabilities::none(), Entrypoint::Print),
    };
    actions.set_session("one", PathBuf::from("one/tool-results"));
    let server = tools::mcp::Server {
        name: "peer".into(),
        source: "dynamic",
        display_name: Some("Peer".into()),
        instructions: None,
        tools: vec![tools::mcp::Tool {
            name: "read".into(),
            title: None,
            description: None,
            input_schema: serde_json::json!({"type": "object"}),
            read_only: false,
        }],
    };
    actions.set_mcp(LongResult(server, characters));
    actions
}

/// The turns of a Model that calls the tool of a [`LongResult`] as `long`.
fn long_result_turns() -> Vec<Vec<Content>> {
    vec![
        vec![call("long", "mcp__peer__read", serde_json::json!({}))],
        vec![text("Read.")],
    ]
}

/// Whether the Model was told, in its second request, of the file the result was saved in.
fn told_of_the_file(provider: &Recording) -> bool {
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    requests[1].messages.iter().any(|message| {
        matches!(message, Message::UserBlocks(blocks) if blocks.iter().any(|block| {
            matches!(block, Content::ToolResult(result) if result.content.contains("long.json"))
        }))
    })
}

/// The driver gives a Turn's Actions what counts a result on the account that answers it: a text
/// of 90,000 characters is asked about once, kept by its estimate and saved for its length. On a
/// route without a count request nothing is asked, and a text is saved from 200,000 characters on.
#[test]
fn the_handle_follows_both_inputs_when_a_turn_saves_a_tool_server_result() {
    let cases = [
        (false, 90_000, true),
        (true, 199_999, false),
        (true, 200_000, true),
    ];
    let cases = cases.into_iter().flat_map(|c| [(false, c), (true, c)]);
    for (shell, (uncounted, size, saved)) in cases {
        let provider = {
            let models = ["main-model"];
            let mut provider = Recording::new("anthropic", "Anthropic", &models, Some(models[0]));
            provider.uncounted = uncounted;
            provider.turns(long_result_turns()).shared()
        };
        let mut chat = signed_in(&provider);
        let prompts = Prompts::default();
        let mut handle = Handle::new(environment());
        let mut turn = recorded_in(&mut chat, "read", &prompts);
        turn.actions = Some(Arc::new(Mutex::new(long_result(size, shell))));
        let submitted = handle.submit(turn);
        until_end(&submitted.events, &mut |_| Some(Answer::Yes))
            .1
            .unwrap();
        assert_eq!(told_of_the_file(&provider), saved, "{size}");
        assert_eq!(*prompts.0.lock().unwrap(), [Some(Mode::Default)]);
        let counted = provider.counted();
        assert_eq!(counted.len(), usize::from(!uncounted), "{size}");
        assert!(counted.iter().all(|text| *text == "x".repeat(size)));
    }
}

/// A Provider that answers as `inner` does under another Model's name, as a gateway may, and that
/// counts tokens as `answers` says, in order. A count past them waits for its interrupt.
struct Counting {
    inner: Arc<Recording>,
    answers: Mutex<std::collections::VecDeque<u64>>,
    /// The Model of each count, told when it is asked.
    asked: Mutex<Sender<String>>,
    /// Whether its interrupt ended each count that waited.
    interrupted: Mutex<Vec<bool>>,
}

impl Counting {
    fn new(answers: &[u64]) -> (Arc<Counting>, Receiver<String>) {
        let (asked, heard) = mpsc::channel();
        let counting = Counting {
            inner: provider(long_result_turns()),
            answers: Mutex::new(answers.iter().copied().collect()),
            asked: Mutex::new(asked),
            interrupted: Mutex::default(),
        };
        (Arc::new(counting), heard)
    }
}

impl Provider for Counting {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn counts_tokens(&self, _: &Credential) -> bool {
        true
    }

    fn count_tokens(
        &self,
        model: &str,
        _: &[Message],
        _: &[tools::ToolSpec],
        _: &Credential,
        stop: &Interrupt,
        _: Option<Duration>,
    ) -> Result<Option<u64>, TurnError> {
        self.asked.lock().unwrap().send(model.to_owned()).unwrap();
        if let Some(tokens) = self.answers.lock().unwrap().pop_front() {
            return Ok(Some(tokens));
        }
        let interrupted = stop.sleep_until(Instant::now() + Duration::from_secs(4));
        self.interrupted.lock().unwrap().push(interrupted);
        Err(TurnError::Failed("no count".into()))
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        if interrupt.is_set() {
            return Err(TurnError::Interrupted);
        }
        let reply = self
            .inner
            .stream(request, credential, delta, event, interrupt)?;
        Ok(Reply {
            model: "served-model".into(),
            ..reply
        })
    }
}

/// The variables with the saving of a larger result off.
fn saving_off(name: &str) -> Option<String> {
    (name == "ENABLE_MCP_LARGE_OUTPUT_FILES").then(|| "false".into())
}

/// Esc in the shell, a Turn the shell replaces and the interrupt of print mode end the Turn while
/// a result's tokens are counted: the first count, and the second one, which a result that is cut
/// asks for. Nothing is asked after it.
#[test]
fn an_interrupt_ends_the_turn_while_a_result_is_counted() {
    // The first count waits, or it says 30,000 tokens and the second waits.
    for (answers, counts) in [(&[][..], 1), (&[30_000][..], 2)] {
        for way in ["escape", "replace", "print"] {
            let (counting, asked) = Counting::new(answers);
            let mut chat = signed_in_to(counting.clone());
            // Over the limit by its estimate too, so that a second count would be asked for.
            let actions = long_result(150_000, way != "print")
                .with_result_limits(tools::mcp_result::Limits::read(saving_off));
            let mut turn = turn(&mut chat, "read", None, &Kept::default());
            turn.actions = Some(Arc::new(Mutex::new(actions)));
            let interrupt = Interrupt::default();
            turn.input.interrupt = (way == "print").then(|| interrupt.clone());
            let mut handle = Handle::new(environment());
            let submitted = handle.submit(turn);
            for _ in 0..counts {
                asked.recv_timeout(WAIT).expect("a count");
            }
            match way {
                // As conversation/key_handling.rs handles the key.
                "escape" => assert!(submitted.cancel.escape(false, false)),
                "replace" => {
                    handle.interrupt();
                }
                _ => interrupt.set(),
            }
            let (_, ended) = until_end(&submitted.events, &mut |_| None);
            let case = format!("count {counts}, {way}");
            assert_eq!(*counting.interrupted.lock().unwrap(), [true], "{case}");
            assert!(asked.try_recv().is_err(), "{case}: asked again");
            assert_eq!(counting.inner.requests().len(), 1, "{case}");
            match (way, ended) {
                // The call ran, so its result is kept, as after any tool.
                ("escape", Ok(Some(turn))) => {
                    assert!(turn.stopped, "{case}");
                    let ran = turn.messages.iter().any(|message| {
                        matches!(message, Message::UserBlocks(blocks) if blocks.iter().any(|b| {
                            matches!(b, Content::ToolResult(r) if r.outcome == Outcome::Ran(None))
                        }))
                    });
                    assert!(ran, "{case}: {:?}", turn.messages.len());
                }
                ("replace", Err(TurnError::Failed(why))) => assert_eq!(why, "Turn replaced"),
                ("print", Err(TurnError::Interrupted)) => {}
                (_, ended) => panic!("{case}: {:?}", ended.map(|turn| turn.is_some())),
            }
        }
    }
}

/// The count names the Model the request asked for, whatever name the reply gives, as a gateway
/// that serves an alias knows no other.
#[test]
fn a_result_is_counted_on_the_model_the_request_named() {
    let (counting, asked) = Counting::new(&[12]);
    let mut chat = signed_in_to(counting.clone());
    let mut turn = turn(&mut chat, "read", None, &Kept::default());
    turn.actions = Some(Arc::new(Mutex::new(long_result(90_000, false))));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    assert!(told_of_the_file(&counting.inner));
    assert_eq!(asked.try_iter().collect::<Vec<_>>(), ["main-model"]);
}

/// After a fallback the Model that answered is asked, not the one the Turn began with.
#[test]
fn a_result_is_counted_on_the_fallback_model_that_answered() {
    let overloaded = Arc::new(Overloaded {
        inner: provider(long_result_turns()),
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(overloaded.clone());
    let mut turn = turn(&mut chat, "read", None, &Kept::default());
    turn.input.options.fallback = Some("backup".into());
    turn.actions = Some(Arc::new(Mutex::new(long_result(90_000, false))));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    assert_eq!(counted_models(&overloaded.inner), ["backup"]);
}

/// The Model each token count named.
fn counted_models(provider: &Recording) -> Vec<String> {
    provider
        .counts()
        .into_iter()
        .map(|(model, _)| model)
        .collect()
}

/// A result over the token limit that no file can hold is cut, so that the Model still gets its
/// start: a chosen difference from the comparator, which sends an error without the result
/// (chunk-bh762e2f.js, `persist_failed`).
#[test]
fn a_result_no_file_can_hold_is_cut() {
    let provider = provider(long_result_turns());
    let mut chat = signed_in(&provider);
    let limit = |name: &str| (name == "MAX_MCP_OUTPUT_TOKENS").then(|| "11".to_owned());
    // `Ran` saves no text ([`Effects::save_mcp_text`]).
    let actions =
        long_result(1_000, false).with_result_limits(tools::mcp_result::Limits::read(limit));
    let mut turn = turn(&mut chat, "read", None, &Kept::default());
    turn.actions = Some(Arc::new(Mutex::new(actions)));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    let requests = provider.requests();
    let results = requests[1]
        .messages
        .iter()
        .filter_map(|message| match message {
            Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
                Content::ToolResult(result) => Some(result),
                _ => None,
            }),
            _ => None,
        });
    let results: Vec<_> = results.collect();
    let [result] = results[..] else {
        panic!("{} results", results.len())
    };
    let [ResultBlock::Text(start), ResultBlock::Text(notice)] = &result.blocks[..] else {
        panic!("not cut: {:?}", result.blocks)
    };
    assert_eq!(*start, "x".repeat(44));
    assert!(notice.contains("[OUTPUT TRUNCATED - exceeded 11 token limit]"));
    assert_eq!(result.outcome, Outcome::Ran(None));
}

/// A Combo's Turn counts a result on the target that answered, which no one knew when the Turn
/// began.
#[test]
fn a_combos_tool_server_result_is_counted_on_the_target_that_answered() {
    let (mut chat, second) = refusing_combo_to(long_result_turns());
    let mut turn = turn(&mut chat, "read", None, &Kept::default());
    turn.actions = Some(Arc::new(Mutex::new(long_result(90_000, false))));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    assert!(told_of_the_file(&second));
    assert_eq!(counted_models(&second), ["two"]);
}

/// A journal that keeps the mode each prompt's record carries.
#[derive(Clone, Default)]
struct Prompts(Arc<Mutex<Vec<Option<Mode>>>>);

impl super::super::session::Journal for Prompts {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        Ok(())
    }

    fn append_prompt(&mut self, _: &Record, mode: Option<Mode>) -> Result<(), String> {
        self.0.lock().unwrap().push(mode);
        Ok(())
    }
}

/// A Turn of `prompt` recorded in `prompts`.
fn recorded_in(chat: &mut Chat, prompt: &str, prompts: &Prompts) -> Turn<Ran> {
    turn_of(
        chat,
        prompt,
        None,
        Some(Arc::new(Mutex::new(Recorder::new(Box::new(
            prompts.clone(),
        ))))),
    )
}

/// The prompt's record carries the Session's mode for both clients.
#[test]
fn the_prompt_record_carries_the_mode_only_when_the_session_records_it() {
    let provider = provider(Vec::new());
    let mut chat = signed_in(&provider);
    let prompts = Prompts::default();
    let mut handle = Handle::new(environment());
    for mode in [Mode::Default, Mode::AcceptEdits] {
        let mut turn = recorded_in(&mut chat, "hello", &prompts);
        turn.input.mode = mode;
        let submitted = handle.submit(turn);
        until_end(&submitted.events, &mut |_| None).1.unwrap();
        chat.fail();
    }
    assert_eq!(
        *prompts.0.lock().unwrap(),
        [Some(Mode::Default), Some(Mode::AcceptEdits)]
    );
}

/// A Session's successive Turns record the mode.
#[test]
fn a_shell_sessions_turns_record_the_mode() {
    let provider = provider(Vec::new());
    let mut chat = signed_in(&provider);
    let prompts = Prompts::default();
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(recorded_in(&mut chat, "before", &prompts));
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    chat.fail();
    let submitted = handle.submit(recorded_in(&mut chat, "after", &prompts));
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    assert_eq!(*prompts.0.lock().unwrap(), [Some(Mode::Default); 2]);
}

/// Effects that start every background command as task `b1`, which ends with exit code 0 once
/// the test sets `ended`, and that stop it on a TaskStop, keeping each stop in `stopped`; a
/// watched command starts as any other; otherwise they act as [`Ran`].
#[derive(Clone, Default)]
struct Tasks {
    ran: Ran,
    ended: Arc<AtomicBool>,
    stopped: Arc<Mutex<Vec<String>>>,
}

impl Effects for Tasks {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        self.ran.bash(command, cancel)
    }
    fn start_task(&mut self, _: &ShellCommand<'_>, _: &str) -> Result<tools::Task, String> {
        Ok(tools::Task {
            id: "b1".into(),
            file: PathBuf::from(r"D:\p\tasks\b1.output"),
        })
    }
    fn ended_task(&mut self, _: Option<Duration>) -> Option<(String, i32)> {
        (self.ended.swap(false, Ordering::SeqCst)).then(|| ("b1".to_owned(), 0))
    }
    fn start_monitor(
        &mut self,
        command: &ShellCommand<'_>,
        session: &str,
        _: &tools::monitor::Shared,
    ) -> Result<tools::Task, String> {
        self.start_task(command, session)
    }
    fn stop_task(&mut self, id: &str) -> bool {
        self.stopped.lock().unwrap().push(id.to_owned());
        id == "b1"
    }
    fn agent_output(&mut self, id: &str, cwd: &Path, session: &str) -> Result<PathBuf, String> {
        self.ran.agent_output(id, cwd, session)
    }
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        self.ran.read(path)
    }
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        self.ran.open_read(path)
    }
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        self.ran.write(path, content)
    }
    fn exists(&self, path: &Path) -> bool {
        self.ran.exists(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.ran.is_dir(path)
    }
    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        self.ran.resolved(path)
    }
    fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
        self.ran.bash_path(path, directory)
    }
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        self.ran.find_files(query)
    }
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        self.ran.search(query)
    }
}

/// A Provider that answers as `inner` and ends the background task of `ended` while its
/// `at`-th request is out: `before` its stream reports anything, which then reports one part
/// first, or after its reply is complete.
struct EndsWhileOut {
    inner: Arc<Recording>,
    ended: Arc<AtomicBool>,
    at: usize,
    before: bool,
}

impl Provider for EndsWhileOut {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let at = self.inner.requests().len() + 1 == self.at;
        if at && self.before {
            self.ended.store(true, Ordering::SeqCst);
            event(Part::FollowUp("Continue."));
        }
        let reply = self
            .inner
            .stream(request, credential, delta, event, interrupt);
        if at && !self.before {
            self.ended.store(true, Ordering::SeqCst);
        }
        reply
    }
}

/// A Bash call that starts `sleep 5` in the background as "Wait".
fn background(id: &str) -> Content {
    call(
        id,
        "Bash",
        serde_json::json!({"command": "sleep 5", "description": "Wait", "run_in_background": true}),
    )
}

/// Actions on `effects` that allow Bash, for print mode's entrypoint, or else the shell's.
fn bash_actions<E: Effects>(effects: E, print: bool) -> SharedActions<E> {
    let launch = Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..Launch::default()
    };
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: Some(PathBuf::from(r"D:\p")),
    };
    let (capabilities, entrypoint) = match print {
        true => (ClientCapabilities::none(), Entrypoint::Print),
        false => (ClientCapabilities::all(), Entrypoint::Shell),
    };
    let mut actions = Actions::new(Policy::new(&launch, &[], true), places, effects)
        .for_client(capabilities, entrypoint);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    Arc::new(Mutex::new(actions))
}

/// A Turn of `prompt` on `chat` with `actions` and `journal`.
fn turn_of<E: Effects>(
    chat: &mut Chat,
    prompt: &str,
    actions: Option<(SharedActions<E>, Option<TurnHooks>)>,
    journal: Option<SharedRecorder>,
) -> Turn<E> {
    let outgoing = chat.submit(prompt).unwrap();
    let (actions, hooks) = match actions {
        Some((actions, hooks)) => (Some(actions), hooks),
        None => (None, None),
    };
    Turn {
        input: Submission {
            recorded_before: None,
            options: Options::default(),
            log: Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor))),
            outgoing,
            prompt: Some(prompt.into()),
            typed: false,
            prompt_hooks_ran: false,
            interrupt: None,
            recorded: Message::User(prompt.into()),
            mode: Mode::Default,
            attached: Vec::new(),
            hooks,
        },
        actions,
        journal,
    }
}

/// Under print mode's entrypoint the client is told of each background task a Turn starts, with
/// its task, its call and its description, before the call's result; of each end the Turn takes
/// up, with its notification: while a request streams, before what the request reports next,
/// and before the Stop hooks; and of a TaskStop's stop, with its task. The shell is told of
/// none of these starts and ends.
#[test]
fn print_mode_is_told_of_the_background_tasks_a_turn_starts_stops_and_takes_up() {
    let cases = [
        ("streaming", true),
        ("before stop", true),
        ("task stop", true),
        ("streaming", false),
    ];
    for (case, print) in cases {
        let tasks = Tasks::default();
        let mut turns = vec![vec![background("bg")]];
        if case == "task stop" {
            let stop = call("halt", "TaskStop", serde_json::json!({"task_id": "b1"}));
            turns.push(vec![stop]);
        }
        turns.push(vec![text("Waited.")]);
        let inner = provider(turns);
        let provider = Arc::new(EndsWhileOut {
            inner,
            ended: tasks.ended.clone(),
            at: if case == "task stop" { 0 } else { 2 },
            before: case == "streaming",
        });
        let mut chat = signed_in_to(provider);
        let hooked = Seen {
            stop_notice: true,
            ..Seen::default()
        };
        let hooks = hooks(&hooked).turn(PathBuf::from("t.jsonl"), "prompt-1".into(), None);
        let actions = Some((bash_actions(tasks, print), Some(hooks)));
        let mut handle = Handle::new(environment());
        let submitted = handle.submit(turn_of(&mut chat, "wait", actions, None));
        let (mut seen, mut began, mut ended, mut stopped) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        loop {
            let event = submitted.events.recv_timeout(WAIT).expect("an event");
            seen.push(name(&event));
            match event {
                Event::Began(task) => began.push(task),
                Event::Ended(notification) => ended.push(notification),
                Event::Stopped(task) => stopped.push(task),
                Event::Ask(_, _, reply) => reply.send(Answer::Yes).unwrap(),
                Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
                Event::End { result, .. } => {
                    result.unwrap();
                    break;
                }
                _ => {}
            }
        }
        if !print {
            assert!(began.is_empty() && ended.is_empty(), "{seen:?}");
            continue;
        }
        let position = |name: &str| {
            (seen.iter().position(|seen| seen == name))
                .unwrap_or_else(|| panic!("{name}: {seen:?}"))
        };
        assert!(position("Began(b1)") < position("Answered(bg)"), "{seen:?}");
        let started = &began[0];
        assert_eq!(started.call, "bg");
        assert_eq!(started.shell.description, "Wait");
        assert_eq!(started.running.len(), 1);
        match case {
            "streaming" => assert_eq!(seen[position("Ended(b1)") + 1], "Part", "{seen:?}"),
            "before stop" => assert!(position("Ended(b1)") < position("Hook(Stop)"), "{seen:?}"),
            _ => {
                assert!(ended.is_empty(), "{seen:?}");
                assert!(position("Stopped") < position("Answered(halt)"), "{seen:?}");
                assert_eq!(
                    (stopped[0].task.id.as_str(), stopped[0].call.as_str()),
                    ("b1", "bg")
                );
                continue;
            }
        }
        assert_eq!(ended.len(), 1, "{seen:?}");
        let notification = &ended[0];
        assert_eq!(notification.ended.call, "bg");
        assert_eq!(
            (notification.told, notification.code),
            (tools::Told::Ended, 0)
        );
        assert!(
            notification.summary.contains("Wait"),
            "{}",
            notification.summary
        );
    }
}

/// What the debug request hook [`told_dispatch`] and the Provider [`Dispatched`] saw, in order,
/// for the one test that reads them.
static DISPATCHED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn told_dispatch(destination: &ModelRef) {
    let told = format!("told {}/{}", destination.provider, destination.id);
    DISPATCHED.lock().unwrap().push(told);
}

/// A Provider that answers as its Recording and keeps the Model of each request it is sent in
/// [`DISPATCHED`].
struct Dispatched(Arc<Recording>);

impl Provider for Dispatched {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn name(&self) -> &str {
        self.0.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.0.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sent = format!("sent {}", request.model);
        DISPATCHED.lock().unwrap().push(sent);
        self.0.stream(request, credential, delta, event, interrupt)
    }
}

/// The debug request hook is told the destination of each request of the conversation before it
/// goes: the Model the Turn's request names, or the one the Turn's options name; a sub-agent's
/// request is not told.
#[test]
fn the_debug_request_hook_is_told_each_conversation_requests_destination_before_it_goes() {
    let inner = provider(vec![
        vec![foreground_agent()],
        vec![text("Checked.")],
        vec![text("Done.")],
        vec![text("Again.")],
    ]);
    let mut chat = signed_in_to(Arc::new(Dispatched(inner)));
    let mut handle = Handle::new(Environment {
        request: told_dispatch,
        ..environment()
    });
    let actions = print_actions(&Ran::default());
    let (seen, result, _, _) = limited(
        &mut handle,
        &mut chat,
        "check",
        actions.clone(),
        Options::default(),
    );
    result.unwrap();
    chat.fail();
    let options = Options {
        destination: Some(ModelRef {
            provider: "anthropic".into(),
            id: "backup".into(),
        }),
        ..Options::default()
    };
    limited(&mut handle, &mut chat, "again", actions, options)
        .1
        .unwrap();
    assert_eq!(
        *DISPATCHED.lock().unwrap(),
        [
            "told anthropic/main-model",
            "sent main-model",
            "sent main-model",
            "told anthropic/main-model",
            "sent main-model",
            "told anthropic/backup",
            "sent main-model",
        ],
        "{seen:?}"
    );
}

/// The Model the end event of the Turn `submitted` names, once the Turn ended well.
fn ended_on(submitted: &Submitted) -> ModelRef {
    loop {
        match submitted.events.recv_timeout(WAIT).expect("an event") {
            Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
            Event::End { result, model, .. } => {
                result.unwrap();
                return model;
            }
            _ => {}
        }
    }
}

/// The end event names the Model that answered: the one the Turn went to, its fallback Model
/// after an overloaded first request, and the target that answered after a Combo moved on.
#[test]
fn the_end_names_the_model_that_answered_after_a_fallback_or_a_combo() {
    let model = |provider: &str, id: &str| ModelRef {
        provider: provider.into(),
        id: id.into(),
    };
    let mut handle = Handle::new(environment());
    let plain = provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in(&plain);
    let actions = || Some((print_actions(&Ran::default()), None));
    let submitted = handle.submit(turn(&mut chat, "hello", actions(), &Kept::default()));
    assert_eq!(ended_on(&submitted), model("anthropic", "main-model"));

    let overloaded = Arc::new(Overloaded {
        inner: provider(vec![vec![text("From the backup.")]]),
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(overloaded);
    let mut fallback = turn(&mut chat, "hello", actions(), &Kept::default());
    fallback.input.options.fallback = Some("backup".into());
    let submitted = handle.submit(fallback);
    assert_eq!(ended_on(&submitted), model("anthropic", "backup"));

    let (mut chat, second) = refusing_combo();
    let submitted = handle.submit(turn(&mut chat, "hello", actions(), &Kept::default()));
    assert_eq!(ended_on(&submitted), model("anthropic", "two"));
    assert_eq!(second.requests().len(), 1);
}

fn refusing_combo() -> (Chat, Arc<Recording>) {
    refusing_combo_to(vec![vec![text("From the second.")]])
}

/// A Combo whose first target refuses the account, and whose second answers with `turns`.
fn refusing_combo_to(turns: Vec<Vec<Content>>) -> (Chat, Arc<Recording>) {
    let refused = TurnError::Answered(Box::new(crate::domain::turn::Answer {
        status: 403,
        account_refused: true,
        message: "Verify your account to continue.".into(),
        ..Default::default()
    }));
    let (first, gate) =
        Recording::new("openai", "OpenAI", &["one"], Some("one")).scripted(vec![], Some(refused));
    drop(gate);
    let second = Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
        .turns(turns)
        .shared();
    let providers: Vec<Arc<dyn Provider>> = vec![first.shared(), second.clone()];
    let mut chat = Chat::new(providers, Box::new(Memory::default()));
    let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
        {"provider":"openai","account":"a","model":"one"},
        {"provider":"anthropic","account":"b","model":"two"}
    ]}}});
    let combo = crate::application::combo::parse_combos(&settings)
        .unwrap()
        .remove("team")
        .unwrap();
    let keys = vec![Credential::api_key("a"), Credential::api_key("b")];
    chat.select_combo(combo, keys).unwrap();
    (chat, second)
}

/// A request the client sent itself, charged through the Session before its prompt's Turn, is in
/// the running total at once; the Turn's budget counts it, and what the Turn spent besides its
/// replies does not hold it. A charge that reaches the budget says so.
#[test]
fn a_clients_own_request_charged_to_the_session_counts_against_the_next_turns_budget() {
    let provider = priced_provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in(&provider);
    let mut handle = Handle::new(environment());
    handle.price_with(prices(false));
    let compaction = Usage {
        input_tokens: 12,
        output_tokens: 5,
        ..Usage::default()
    };
    let charged = handle.charge("anthropic", "main-model", &compaction, Some(usd("0.0002")));
    assert!(matches!(charged, Ok(None)), "{charged:?}");
    assert_eq!(handle.total().to_string(), "0.000148");
    let (seen, result, spent, _) = limited(
        &mut handle,
        &mut chat,
        "hello",
        print_actions(&Ran::default()),
        budget("0.0002"),
    );
    result.unwrap();
    assert_eq!(spent.ending, Ending::Budget(usd("0.0002")), "{seen:?}");
    assert_eq!(spent.isolated.input_tokens, 0);
    assert_eq!(handle.total().to_string(), "0.000296");
    let reminders = &provider.requests()[0].context.reminders;
    assert!(
        reminders
            .iter()
            .any(|r| r.contains("USD budget: $0.000148/$0.0002; $0.000052 remaining")),
        "{reminders:?}"
    );
    let charged = handle.charge("anthropic", "main-model", &compaction, Some(usd("0.0004")));
    assert!(
        matches!(charged, Ok(Some(limit)) if limit == usd("0.0004")),
        "{charged:?}"
    );
    assert_eq!(handle.total().to_string(), "0.000444");
}

/// The journal a Session's assembly holds shares its Recorder between the client and the
/// driver: what the client records outside a Turn and what the driver records within it go to
/// the same journal, in order. A Session without a journal still drives its Turns.
#[test]
fn the_client_and_the_driver_record_in_one_shared_journal() {
    let provider = provider(vec![vec![text("Hello.")], vec![text("Unrecorded.")]]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let journal = Journal::from(Opened {
        id: "session-one".into(),
        reopened: Reopened::default(),
        recorder: Recorder::new(Box::new(kept.clone())),
    });
    let note = |text: &str| Message::System(text.into());
    let client = |text: &str| journal.recorder.lock().unwrap().message(&note(text));
    client("before").unwrap();
    let mut handle = Handle::new(environment());
    let actions = || Some((print_actions(&Ran::default()), None));
    let shared = Some(journal.recorder.clone());
    let submitted = handle.submit(turn_of(&mut chat, "hello", actions(), shared));
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    client("after").unwrap();
    let records = kept.0.lock().unwrap().clone();
    let at = |wanted: &dyn Fn(&Record) -> bool| {
        (records.iter().position(wanted)).unwrap_or_else(|| panic!("{records:?}"))
    };
    let before = at(&|r| r == &Record::Message(note("before")));
    let prompt = at(&|r| matches!(r, Record::Prompt { .. }));
    let reply = at(
        &|r| matches!(r, Record::Message(Message::AssistantBlocks(blocks)) if blocks == &[text("Hello.")]),
    );
    let after = at(&|r| r == &Record::Message(note("after")));
    assert!(
        before < prompt && prompt < reply && reply < after,
        "{records:?}"
    );
    chat.fail();
    let submitted = handle.submit(turn_of(&mut chat, "again", actions(), None));
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert_eq!(result.unwrap().expect("a Turn").reply.text, "Unrecorded.");
}

/// Hooks whose UserPromptSubmit reports its start and its end and gives additional context, or
/// blocks when `block` is set; the event of each run is kept.
#[derive(Clone, Default)]
struct Prompted {
    runs: Arc<Mutex<Vec<&'static str>>>,
    block: bool,
}

impl PromptHooks for Prompted {
    fn run(
        &mut self,
        input: &Input<'_>,
        _: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        let event = match input.hook {
            Hook::UserPromptSubmit { .. } => "UserPromptSubmit",
            Hook::PreToolUse { .. } => "PreToolUse",
            Hook::Stop { .. } => "Stop",
            _ => "SessionStart",
        };
        self.runs.lock().unwrap().push(event);
        match input.hook {
            Hook::UserPromptSubmit { .. } if self.block => Err(Blocked {
                command: "guard".into(),
                stderr: "no prompts today\n".into(),
            }),
            Hook::UserPromptSubmit { .. } => {
                report(Progress::Started);
                report(Progress::Finished {
                    stdout: "noted\n",
                    stderr: "",
                    exit_code: 0,
                    outcome: hooks::Outcome::Success,
                });
                Ok(Responses {
                    contexts: vec![Context::Additional("Mind the marker.".into())],
                    ..Responses::default()
                })
            }
            _ => Ok(Responses::default()),
        }
    }
}

fn prompted(hooks: &Prompted) -> SessionHooks {
    SessionHooks::new(
        hooks.clone(),
        PathBuf::from(r"D:\p\profile"),
        PathBuf::from(r"D:\p\ws"),
        "session-one",
    )
}

/// The UserPromptSubmit hooks the client runs through the Session before it submits the Turn:
/// their progress and context reach the client, which puts the context into the request; the
/// Turn submitted as one whose prompt hooks ran runs them no more and records the context right
/// after the prompt. A block comes back to the client, and nothing is sent. Without the flag the
/// Turn runs the hooks itself, as the shell's does.
#[test]
fn user_prompt_submit_run_before_the_turn_runs_once_and_its_context_follows_the_prompt() {
    let transcript = PathBuf::from(r"D:\p\t.jsonl");
    let mentions = |text: String| text.matches("Mind the marker.").count();
    let provider = provider(vec![vec![text("Hello.")], vec![text("Again.")]]);
    let mut chat = signed_in(&provider);
    let hooks = Prompted::default();
    let session = prompted(&hooks);
    let mut progress = Vec::new();
    let submitted = session.prompt_submit(
        transcript.clone(),
        "prompt-1",
        ("hello", Mode::Default),
        &Interrupt::default(),
        &mut |reported| progress.push(reported),
    );
    let notes = submitted.outcome.expect("no block");
    assert_eq!(notes.len(), 1);
    assert_eq!(mentions(format!("{notes:?}")), 1);
    let reported = |progress: Reported| HookProgress {
        event: "UserPromptSubmit",
        name: "UserPromptSubmit".into(),
        tool_id: String::new(),
        progress,
    };
    let finished = Reported::Finished {
        stdout: "noted\n".into(),
        stderr: String::new(),
        exit_code: 0,
        outcome: hooks::Outcome::Success,
    };
    assert_eq!(progress, [reported(Reported::Started), reported(finished)]);
    for note in &notes {
        chat.note_prompt_context(note.clone());
    }
    let kept = Kept::default();
    let turn_hooks = session.turn(transcript.clone(), "prompt-1".into(), None);
    let actions = Some((print_actions(&Ran::default()), Some(turn_hooks)));
    let mut flagged = turn(&mut chat, "hello", actions, &kept);
    flagged.input.prompt_hooks_ran = true;
    let mut handle = Handle::new(environment());
    let ran = handle.submit(flagged);
    let (seen, result) = until_end(&ran.events, &mut |_| None);
    result.unwrap();
    assert_eq!(
        *hooks.runs.lock().unwrap(),
        ["UserPromptSubmit", "Stop"],
        "{seen:?}"
    );
    assert_eq!(mentions(format!("{:?}", provider.requests()[0])), 1);
    let records = kept.0.lock().unwrap().clone();
    let prompt = (records
        .iter()
        .position(|r| matches!(r, Record::Prompt { .. })))
    .expect("the prompt's record");
    assert!(
        matches!(&records[prompt + 1], Record::Message(Message::System(note))
            if note.contains("Mind the marker.")),
        "{records:?}"
    );
    assert_eq!(mentions(format!("{records:?}")), 1);

    // Without the flag the Turn runs the prompt's hooks.
    chat.fail();
    let turn_hooks = session.turn(transcript.clone(), "prompt-2".into(), None);
    let actions = Some((print_actions(&Ran::default()), Some(turn_hooks)));
    let unflagged = handle.submit(turn(&mut chat, "again", actions, &Kept::default()));
    let (seen, result) = until_end(&unflagged.events, &mut |_| None);
    result.unwrap();
    assert!(
        seen.contains(&"Hook(UserPromptSubmit)".to_owned()),
        "{seen:?}"
    );
    let runs = hooks.runs.lock().unwrap().clone();
    assert_eq!(
        runs,
        ["UserPromptSubmit", "Stop", "UserPromptSubmit", "Stop"]
    );

    // A block comes back to the client.
    let blocking = Prompted {
        block: true,
        ..Prompted::default()
    };
    let submitted = prompted(&blocking).prompt_submit(
        transcript,
        "prompt-3",
        ("hello", Mode::Default),
        &Interrupt::default(),
        &mut |_| {},
    );
    let blocked = submitted.outcome.expect_err("a block");
    assert_eq!(
        (blocked.command.as_str(), blocked.stderr.as_str()),
        ("guard", "no prompts today\n")
    );
    assert_eq!(*blocking.runs.lock().unwrap(), ["UserPromptSubmit"]);
    assert_eq!(provider.requests().len(), 2);
}

#[test]
fn a_notification_turn_runs_tool_hooks_without_prompt_or_stop_hooks() {
    let provider = provider(vec![
        vec![call("check", "Bash", serde_json::json!({"command": "pwd"}))],
        vec![text("Checked.")],
    ]);
    let mut chat = signed_in(&provider);
    let hooks = Prompted::default();
    let ran = Ran::default();
    let actions = (
        bash_actions(ran.clone(), true),
        Some(turn_hooks(hooks.clone())),
    );
    let mut notification = turn_of(&mut chat, "Task ended.", Some(actions), None);
    notification.input.prompt = None;
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(notification);
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert_eq!(result.unwrap().unwrap().reply.text, "Checked.");
    assert_eq!(*ran.0.lock().unwrap(), ["pwd"]);
    assert_eq!(*hooks.runs.lock().unwrap(), ["PreToolUse"]);
}

/// A Provider that answers as `inner`, except the request of the sub-agent
/// [`foreground_agent`] launches: that fails as an overloaded Model fails, or, with `held`, tells
/// the test that it is out and waits until the Turn is interrupted.
struct RefusesSubAgents {
    inner: Arc<Recording>,
    held: Option<Mutex<Sender<()>>>,
}

impl Provider for RefusesSubAgents {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let sub_agent = matches!(request.messages.as_slice(),
            [Message::User(prompt)] if prompt == "Check the marker.");
        if !sub_agent {
            return self
                .inner
                .stream(request, credential, delta, event, interrupt);
        }
        let Some(held) = &self.held else {
            return Err(TurnError::Overloaded(Box::new(
                crate::domain::turn::Answer {
                    status: 529,
                    message: "Overloaded.".into(),
                    ..Default::default()
                },
            )));
        };
        let _ = held.lock().unwrap().send(());
        while !interrupt.is_set() {
            thread::sleep(Duration::from_millis(5));
        }
        Err(TurnError::Interrupted)
    }
}

/// Both clients fail the Agent call with the comparator's text and continue the Turn after a
/// failed sub-agent request, as measured in fixtures/background/failed-subagent-request.json.
/// An interrupt ends the Turn.
#[test]
fn a_failed_sub_agent_request_fails_its_call_or_the_turn_as_the_session_says() {
    for actions_for_client in [print_actions, shell_actions] {
        let inner = provider(vec![vec![foreground_agent()], vec![text("Went on.")]]);
        let mut chat = signed_in_to(Arc::new(RefusesSubAgents {
            inner: inner.clone(),
            held: None,
        }));
        let mut handle = Handle::new(environment());
        let actions = waiting(actions_for_client(&Ran::default()));
        let (seen, result, _, _) =
            limited(&mut handle, &mut chat, "check", actions, Options::default());
        let turn = result.unwrap().expect("a Turn with Actions");
        assert_eq!(turn.reply.text, "Went on.", "{seen:?}");
        // The comparator's text for the call: comparatorPrint and comparatorForegroundShell.
        let failed = "Agent terminated early due to an API error: API Error: Repeated 529";
        assert!(format!("{:?}", turn.messages).contains(failed), "{seen:?}");
        assert_eq!(inner.requests().len(), 2);
    }
    for actions_for_client in [print_actions, shell_actions] {
        let inner = provider(vec![vec![foreground_agent()], vec![text("Never.")]]);
        let (out, sent) = mpsc::channel();
        let mut chat = signed_in_to(Arc::new(RefusesSubAgents {
            inner: inner.clone(),
            held: Some(Mutex::new(out)),
        }));
        let mut handle = Handle::new(environment());
        let actions = Some((waiting(actions_for_client(&Ran::default())), None));
        let submitted = handle.submit(turn(&mut chat, "check", actions, &Kept::default()));
        sent.recv_timeout(WAIT).expect("the sub-agent's request");
        handle.interrupt();
        let (seen, result) = until_end(&submitted.events, &mut |_| None);
        assert!(
            matches!(result, Err(TurnError::Interrupted)),
            "{seen:?} {:?}",
            result.map(|_| ())
        );
        assert_eq!(inner.requests().len(), 1);
    }
}

/// A PNG's first bytes: its signature and an IHDR chunk that says `width` by `height`.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

/// A whole PNG of `width` by `height` pixels of one colour, as the image codec writes it.
fn whole_png(width: u32, height: u32) -> Vec<u8> {
    use image::codecs::png::PngEncoder;
    let pixels = image::RgbImage::from_pixel(width, height, image::Rgb([40, 90, 160]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgb8(pixels)
        .write_with_encoder(PngEncoder::new(&mut bytes))
        .unwrap();
    bytes
}

/// Effects as [`Ran`]'s that read a picture 3200 pixels wide from `wide.png` and one 100 pixels
/// wide from `small.png`: the first bytes of each, which no codec decodes, or with `fitting` the
/// whole wide picture and the image codec that fits it to the limits.
#[derive(Clone, Default)]
struct Pictures(Ran, bool);

impl Effects for Pictures {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        self.0.bash(command, cancel)
    }
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        match path.file_name().and_then(|name| name.to_str()) {
            Some("wide.png") if self.1 => Ok(whole_png(3200, 100)),
            Some("wide.png") => Ok(png(3200, 100)),
            Some("small.png") => Ok(png(100, 100)),
            Some("other.png") => Ok(png(200, 200)),
            Some("third.png") => Ok(png(300, 300)),
            _ => self.0.read(path),
        }
    }
    fn pictures(&self) -> crate::domain::image::Fit {
        match self.1 {
            true => crate::adapters::output::picture::fit,
            false => crate::domain::image::as_it_is,
        }
    }
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        self.0.open_read(path)
    }
    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.write(path, bytes)
    }
    fn exists(&self, path: &Path) -> bool {
        self.0.exists(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.0.is_dir(path)
    }
    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        self.0.resolved(path)
    }
    fn bash_path(&self, path: &Path, windows: bool) -> Option<PathBuf> {
        self.0.bash_path(path, windows)
    }
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        self.0.find_files(query)
    }
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        self.0.search(query)
    }
    fn agent_output(&mut self, id: &str, folder: &Path, kind: &str) -> Result<PathBuf, String> {
        self.0.agent_output(id, folder, kind)
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        self.0.save_mcp_json(folder, id, bytes)
    }
    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        folder: Option<&Path>,
        cancel: &Cancel,
    ) -> web_fetch::Fetched {
        self.0.fetch(fetch, folder, cancel)
    }
}

/// The Anthropic API's answer to a request with many images when one of them is over 3000
/// pixels on a side, as the owner's run showed it (dogfood finding 28).
const MANY_IMAGES: &str = "messages.3.content.0.image.source.base64.data: At least one of the \
                           image dimensions exceed max allowed size for many-image requests: \
                           3000 pixels";

/// What a picture over the limit is replaced with (chunk-apeq4vjx.js `Xxe`, by way of `Q2`).
const WIDE_REMOVED: &str = "[Image removed: the API could not process this image (At least one \
                            of the image dimensions exceed max allowed size for many-image \
                            requests: 3000 pixels). The file may be unsupported or corrupt; do \
                            not retry reading it. If you need to inspect it, use a shell command \
                            instead.]";

/// Whether `messages` carry a picture whose bytes in base64 are `data`.
fn carries(messages: &[Message], data: &str) -> bool {
    messages.iter().any(|message| {
        let Message::UserBlocks(blocks) = message else {
            return false;
        };
        blocks.iter().any(|block| match block {
            Content::Image(image) => image.data == data,
            Content::ToolResult(result) => result.image.as_ref().is_some_and(|i| i.data == data),
            _ => false,
        })
    })
}

/// A Provider that answers as `inner`, except a request that carries the picture of
/// `wide.png`, or with `always` any request that carries the result of the call `wide`, picture
/// or not: it fails with [`MANY_IMAGES`], as the Anthropic API fails it, without taking a reply
/// of `inner`.
struct RefusesWideImages {
    inner: Arc<Recording>,
    always: bool,
    refused: Mutex<usize>,
}

impl Provider for RefusesWideImages {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        use base64::Engine as _;
        let wide = base64::engine::general_purpose::STANDARD.encode(png(3200, 100));
        let always = self.always && result_of(&request.messages, "wide").is_some();
        if !always && !carries(&request.messages, &wide) {
            return self
                .inner
                .stream(request, credential, delta, event, interrupt);
        }
        *self.refused.lock().unwrap() += 1;
        Err(TurnError::Answered(Box::new(crate::domain::turn::Answer {
            status: 400,
            message: MANY_IMAGES.into(),
            ..Default::default()
        })))
    }
}

fn read(id: &str, file: &str) -> Content {
    call(
        id,
        "Read",
        serde_json::json!({"file_path": format!(r"D:\p\ws\{file}")}),
    )
}

/// The result of the call `id` among `messages`.
fn result_of<'a>(messages: &'a [Message], id: &str) -> Option<&'a ToolResult> {
    messages.iter().find_map(|message| match message {
        Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::ToolResult(result) if result.tool_use_id == id => Some(result),
            _ => None,
        }),
        _ => None,
    })
}

/// A sub-agent whose Read brought in a picture over the many-image limit (dogfood finding 28):
/// the Provider refuses the request that carries it with the Anthropic API's 400, and that
/// request goes once more with the picture replaced by a text that names the refusal, while the
/// picture within the limit stays; so the sub-agent goes on, and its later request carries the
/// text too and is not refused again (chunk-apeq4vjx.js, `xar` and `Q2`). In both clients.
#[test]
fn a_picture_over_the_many_image_limit_is_replaced_and_the_sub_agents_request_sent_again() {
    use base64::Engine as _;
    let small = base64::engine::general_purpose::STANDARD.encode(png(100, 100));
    for print in [true, false] {
        let inner = provider(vec![
            vec![foreground_agent()],
            vec![read("wide", "wide.png"), read("small", "small.png")],
            vec![glob()],
            vec![text("Seen.")],
            vec![text("Went on.")],
        ]);
        let refusing = Arc::new(RefusesWideImages {
            inner: inner.clone(),
            always: false,
            refused: Mutex::default(),
        });
        let mut chat = signed_in_to(refusing.clone());
        let actions = Some((waiting(bash_actions(Pictures::default(), print)), None));
        let turn = turn_of(&mut chat, "check", actions, None);
        let mut handle = Handle::new(environment());
        let submitted = handle.submit(turn);
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        let turn = result.unwrap().expect("a Turn with Actions");
        let agent = result_of(&turn.messages, "agent").expect("the Agent call's result");
        assert!(
            agent.content.contains("Seen."),
            "{print} {seen:?} {agent:?}"
        );
        assert_eq!(turn.reply.text, "Went on.", "{seen:?}");
        assert_eq!(*refusing.refused.lock().unwrap(), 1);
        // The sub-agent's picture: the main conversation is told nothing.
        let told = seen.iter().any(|e| e.starts_with("PicturesRemoved"));
        assert!(!told, "{seen:?}");
        let requests = inner.requests();
        assert_eq!(requests.len(), 5);
        for sent in &requests[2..4] {
            let wide = result_of(&sent.messages, "wide").expect("the wide picture's result");
            assert_eq!(
                (wide.image.as_ref(), wide.content.as_str()),
                (None, WIDE_REMOVED)
            );
            assert!(carries(&sent.messages, &small), "{:?}", sent.messages);
        }
    }
}

/// A sub-agent's Read of a picture 3200 pixels wide brings it in scaled to the reference's limits
/// before it enters the history (dogfood finding 28, step B; chunk-2x0z8mdn.js `sln` and `nLe`):
/// the request the Provider records after the Read carries a PNG 2000 by 63 pixels, with the note
/// that gives the Model its size before, and nothing is refused. In both clients.
#[test]
fn a_picture_a_sub_agent_reads_reaches_the_provider_scaled_to_the_limit() {
    use base64::Engine as _;
    let note = "[Image: original 3200x100, displayed at 2000x63. Multiply coordinates by 1.60 to \
                map to original image.]";
    for print in [true, false] {
        let inner = provider(vec![
            vec![foreground_agent()],
            vec![read("wide", "wide.png")],
            vec![text("Seen.")],
            vec![text("Went on.")],
        ]);
        let refusing = Arc::new(RefusesWideImages {
            inner: inner.clone(),
            always: false,
            refused: Mutex::default(),
        });
        let mut chat = signed_in_to(refusing.clone());
        let effects = Pictures(Ran::default(), true);
        let actions = Some((waiting(bash_actions(effects, print)), None));
        let turn = turn_of(&mut chat, "check", actions, None);
        let mut handle = Handle::new(environment());
        let submitted = handle.submit(turn);
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        let turn = result.unwrap().expect("a Turn with Actions");
        assert_eq!(turn.reply.text, "Went on.", "{print} {seen:?}");
        assert_eq!(*refusing.refused.lock().unwrap(), 0);
        let requests = inner.requests();
        assert_eq!(requests.len(), 4);
        let sent = &requests[2].messages;
        let wide = result_of(sent, "wide").expect("the wide picture's result");
        let image = wide.image.as_ref().expect("the picture");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&image.data)
            .unwrap();
        let size = crate::domain::image::size(&bytes).expect("a PNG");
        assert!(size.width <= 2000, "{print} {size:?}");
        assert_eq!(
            (image.media_type.as_str(), size.width, size.height),
            ("image/png", 2000, 63)
        );
        let Some(Message::UserBlocks(last)) = sent.last() else {
            panic!("{sent:?}")
        };
        assert!(
            last.contains(&Content::Text(note.into())),
            "{print} {last:?}"
        );
    }
}

/// The main conversation's request refused for a picture over the many-image limit goes again
/// with it replaced, and the Session's next Turn sends it replaced from the start, refused no
/// more, as the reference keeps it replaced (chunk-apeq4vjx.js, `Q2` on the stored messages).
#[test]
fn a_picture_over_the_many_image_limit_stays_replaced_in_the_main_conversations_next_turn() {
    for print in [true, false] {
        let inner = provider(vec![
            vec![read("wide", "wide.png")],
            vec![text("Seen.")],
            vec![text("Still seen.")],
        ]);
        let refusing = Arc::new(RefusesWideImages {
            inner: inner.clone(),
            always: false,
            refused: Mutex::default(),
        });
        let mut chat = signed_in_to(refusing.clone());
        let actions = bash_actions(Pictures::default(), print);
        let mut handle = Handle::new(environment());
        let first = turn_of(&mut chat, "look", Some((actions.clone(), None)), None);
        let submitted = handle.submit(first);
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        let turn = result.unwrap().expect("a Turn with Actions");
        assert_eq!(turn.reply.text, "Seen.", "{print} {seen:?}");
        chat.finish_with(turn.messages);
        let second = turn_of(&mut chat, "again", Some((actions, None)), None);
        let submitted = handle.submit(second);
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        let turn = result.unwrap().expect("a Turn with Actions");
        assert_eq!(turn.reply.text, "Still seen.", "{print} {seen:?}");
        assert_eq!(*refusing.refused.lock().unwrap(), 1);
        let requests = inner.requests();
        assert_eq!(requests.len(), 3);
        for sent in &requests[1..] {
            let wide = result_of(&sent.messages, "wide").expect("the wide picture's result");
            assert_eq!(
                (wide.image.as_ref(), wide.content.as_str()),
                (None, WIDE_REMOVED)
            );
        }
    }
}

/// A refusal for many images that no replacement cures: the request went again with the
/// picture over the limit replaced, then with the latest pictures replaced (chunk-apeq4vjx.js,
/// `EZt`), and with nothing left to replace the sub-agent's call fails with the comparator's
/// message, which names `/compact` in the shell and a new Session in print mode
/// (chunk-apeq4vjx.js, `Ijs`); the Turn goes on.
#[test]
fn a_refusal_with_no_picture_left_to_replace_fails_the_sub_agents_call_with_the_way_out() {
    for print in [true, false] {
        let inner = provider(vec![
            vec![foreground_agent()],
            vec![read("wide", "wide.png"), read("small", "small.png")],
            vec![text("Went on.")],
        ]);
        let refusing = Arc::new(RefusesWideImages {
            inner: inner.clone(),
            always: true,
            refused: Mutex::default(),
        });
        let mut chat = signed_in_to(refusing.clone());
        let actions = Some((waiting(bash_actions(Pictures::default(), print)), None));
        let turn = turn_of(&mut chat, "check", actions, None);
        let mut handle = Handle::new(environment());
        let submitted = handle.submit(turn);
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        let turn = result.unwrap().expect("a Turn with Actions");
        let agent = result_of(&turn.messages, "agent").expect("the Agent call's result");
        let way_out = match print {
            true => "Start a new session with fewer images.",
            false => "Run /compact to remove old images from context, or start a new session.",
        };
        assert_eq!(
            agent.content,
            format!(
                "Agent terminated early due to an API error: An image in the conversation \
                 exceeds the dimension limit for many-image requests (3000px). {way_out}"
            ),
            "{seen:?}"
        );
        assert_eq!(turn.reply.text, "Went on.", "{seen:?}");
        assert_eq!(*refusing.refused.lock().unwrap(), 3);
    }
}

/// A Provider that answers as `inner`, except a request that carries a picture of `bad`: it
/// fails with [`MANY_IMAGES`] and points at the first of `bad` the request carries, by the
/// error's `paths` when `listed`, else by the path its message names, as the Anthropic adapter
/// reads them from the request it sent.
struct RefusesPointed {
    inner: Arc<Recording>,
    bad: Vec<String>,
    listed: bool,
    refused: Mutex<usize>,
}

impl Provider for RefusesPointed {
    fn id(&self) -> &str {
        self.inner.id()
    }

    fn name(&self) -> &str {
        self.inner.name()
    }

    fn connect(
        &self,
        credential: &Credential,
    ) -> Result<crate::application::chat::Catalog, String> {
        self.inner.connect(credential)
    }

    fn stream(
        &self,
        request: &crate::application::chat::Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Part),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        use crate::domain::image::{Key, Listed, Pointed};
        let Some(bad) = self.bad.iter().find(|bad| carries(&request.messages, bad)) else {
            return self
                .inner
                .stream(request, credential, delta, event, interrupt);
        };
        *self.refused.lock().unwrap() += 1;
        let key = Key::of(bad);
        let pictures = match self.listed {
            true => Pointed {
                listed: Some(Listed {
                    pictures: vec![key],
                    max_side: 3000,
                }),
                named: None,
            },
            false => Pointed {
                listed: None,
                named: Some(key),
            },
        };
        Err(TurnError::Answered(Box::new(crate::domain::turn::Answer {
            status: 400,
            message: MANY_IMAGES.into(),
            pictures,
            ..Default::default()
        })))
    }
}

/// The base64 bytes of the picture [`Pictures`] reads as `png(width, height)`.
fn encoded(width: u32, height: u32) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(png(width, height))
}

/// What a picture the error's `paths` list is replaced with: the text of any refused picture,
/// with the side the error allows.
const LISTED_REMOVED: &str = "[Image removed: the API could not process this image (a side of \
                              it is over 3000 pixels). The file may be unsupported or corrupt; do \
                              not retry reading it. If you need to inspect it, use a shell \
                              command instead.]";

/// A main Turn whose first reply reads `files` and whose Provider refuses each request that
/// carries a picture of `bad`, pointing as `listed` says: the refusals, the requests that
/// reached the Model and how the Turn ended.
fn refused_turn(
    files: &[&str],
    bad: Vec<String>,
    listed: bool,
    print: bool,
) -> (
    usize,
    Vec<crate::application::chat::Request>,
    Result<String, TurnError>,
) {
    let reads = files.iter().map(|file| read(file, &format!("{file}.png")));
    let inner = provider(vec![reads.collect(), vec![text("Seen.")]]);
    let refusing = Arc::new(RefusesPointed {
        inner: inner.clone(),
        bad,
        listed,
        refused: Mutex::default(),
    });
    let mut chat = signed_in_to(refusing.clone());
    let actions = Some((bash_actions(Pictures::default(), print), None));
    let turn = turn_of(&mut chat, "look", actions, None);
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    let refused = *refusing.refused.lock().unwrap();
    let reply = result.map(|turn| turn.expect("a Turn with Actions").reply.text);
    (refused, inner.requests(), reply)
}

/// The pictures the error's `paths` list are replaced before the rule by the header's size, so a
/// picture over the limit that the error does not list stays (chunk-apeq4vjx.js, `xar`: `AZt`
/// before `Q2`).
#[test]
fn a_picture_the_errors_paths_list_is_replaced_before_one_over_the_limit() {
    for print in [true, false] {
        let (refused, requests, reply) =
            refused_turn(&["wide", "small"], vec![encoded(100, 100)], true, print);
        assert_eq!(reply.as_deref(), Ok("Seen."));
        assert_eq!(refused, 1);
        let sent = &requests.last().unwrap().messages;
        let small = result_of(sent, "small").expect("the small picture's result");
        assert_eq!(small.content, LISTED_REMOVED);
        assert!(carries(sent, &encoded(3200, 100)), "{sent:?}");
    }
}

/// The picture at the path the error's message names is replaced after those over the limit and
/// before the latest message's pictures, so another picture of that message stays
/// (chunk-apeq4vjx.js, `xar`: `Q2`, then `bZt`, then `EZt`).
#[test]
fn a_picture_at_the_named_path_is_replaced_before_the_latest_pictures() {
    for print in [true, false] {
        let files = ["wide", "small", "other"];
        let (refused, requests, reply) =
            refused_turn(&files, vec![encoded(100, 100)], false, print);
        assert_eq!(reply.as_deref(), Ok("Seen."));
        assert_eq!(refused, 2);
        let sent = &requests.last().unwrap().messages;
        assert!(!carries(sent, &encoded(3200, 100)), "{sent:?}");
        let small = result_of(sent, "small").expect("the small picture's result");
        assert_eq!(small.content, WIDE_REMOVED);
        assert!(carries(sent, &encoded(200, 200)), "{sent:?}");
    }
}

/// A request goes again twice with the pictures the error's `paths` list; after that only the
/// rule by the header's size is left, and with nothing over the limit the request fails rather
/// than lose the latest pictures (chunk-apeq4vjx.js, `jir` and `xar`'s `if(Ci)return`).
#[test]
fn listed_pictures_are_replaced_twice_and_never_the_latest_ones() {
    let files = ["wide", "small", "other", "third"];
    let bad = vec![encoded(100, 100), encoded(200, 200), encoded(300, 300)];
    let (refused, requests, reply) = refused_turn(&files, bad, true, true);
    assert_eq!(refused, 4, "{reply:?}");
    assert_eq!(requests.len(), 1);
    assert!(
        matches!(&reply, Err(TurnError::Answered(answer)) if answer.status == 400),
        "{reply:?}"
    );
}

/// Once a request of the conversation went again without a picture, the client is told with the
/// reference's notice, worded for it: the shell names the key that edits the message
/// (chunk-apeq4vjx.js, `lue` and `Vxe`). It comes after the reply, once; a later request that
/// nothing is refused in tells nothing, and neither does one that still fails.
#[test]
fn a_request_sent_again_without_a_picture_tells_the_client_once() {
    let told = |seen: &[String]| -> Vec<String> {
        let notices = seen.iter().filter(|e| e.starts_with("PicturesRemoved"));
        notices.cloned().collect()
    };
    for print in [true, false] {
        for always in [false, true] {
            let inner = provider(vec![
                vec![read("wide", "wide.png")],
                vec![text("Seen.")],
                vec![text("Still seen.")],
            ]);
            let refusing = Arc::new(RefusesWideImages {
                inner: inner.clone(),
                always,
                refused: Mutex::default(),
            });
            let mut chat = signed_in_to(refusing.clone());
            let actions = bash_actions(Pictures::default(), print);
            let mut handle = Handle::new(environment());
            let first = turn_of(&mut chat, "look", Some((actions.clone(), None)), None);
            let submitted = handle.submit(first);
            let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
            if always {
                assert!(result.is_err());
                assert_eq!(told(&seen), [""; 0], "{seen:?}");
                continue;
            }
            let way = match print {
                true => "Re-read the file with a different approach if you still need it.",
                false => {
                    "Double press esc to edit your message, or re-read the file if you still \
                     need it."
                }
            };
            let notice = format!(
                "PicturesRemoved(API Error: an image in the conversation could not be processed \
                 and was removed. {way})"
            );
            assert_eq!(told(&seen), std::slice::from_ref(&notice), "{seen:?}");
            let reply = seen.iter().rposition(|e| e == "Delta").unwrap();
            assert_eq!(seen.iter().position(|e| *e == notice), Some(reply + 1));
            chat.finish_with(result.unwrap().expect("a Turn with Actions").messages);
            let second = turn_of(&mut chat, "again", Some((actions, None)), None);
            let submitted = handle.submit(second);
            let (seen, _) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
            assert_eq!(told(&seen), [""; 0], "{seen:?}");
        }
    }
}

/// The journal keeps the notice after the reply it came with, and a Session reopened from it
/// replaces the same pictures again, so its first request is not refused once more
/// (chunk-apeq4vjx.js, `Q2` on the stored notice). Whichever rule replaced a picture.
#[test]
fn a_reopened_session_replaces_the_same_pictures_from_its_journal() {
    for print in [true, false] {
        for listed in [true, false] {
            let inner = provider(vec![
                vec![read("wide", "wide.png"), read("small", "small.png")],
                vec![text("Seen.")],
                vec![text("Still seen.")],
            ]);
            let refusing = Arc::new(RefusesPointed {
                inner: inner.clone(),
                bad: vec![encoded(100, 100)],
                listed,
                refused: Mutex::default(),
            });
            let kept = Kept::default();
            let journal = Recorder::new(Box::new(kept.clone()));
            let mut chat = signed_in_to(refusing.clone());
            let actions = bash_actions(Pictures::default(), print);
            let mut handle = Handle::new(environment());
            let first = turn_of(
                &mut chat,
                "look",
                Some((actions.clone(), None)),
                Some(Arc::new(Mutex::new(journal))),
            );
            let submitted = handle.submit(first);
            let (_, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
            result.unwrap();
            let refusals = *refusing.refused.lock().unwrap();
            let records = kept.0.lock().unwrap().clone();
            let kinds: Vec<String> = records.iter().map(|r| format!("{r:?}")).collect();
            let notice = kinds.iter().position(|r| r.starts_with("PicturesRemoved"));
            let reply = kinds.iter().rposition(|r| r.contains("Seen."));
            assert_eq!(notice, reply.map(|at| at + 1), "{kinds:?}");

            let reopened = crate::domain::journal::reopen(records);
            let mut chat = signed_in_to(refusing.clone());
            chat.restore_journal(&reopened);
            let second = turn_of(&mut chat, "again", Some((actions, None)), None);
            let submitted = handle.submit(second);
            let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
            let turn = result.unwrap().expect("a Turn with Actions");
            assert_eq!(turn.reply.text, "Still seen.");
            assert_eq!(*refusing.refused.lock().unwrap(), refusals, "{seen:?}");
            let sent = &inner.requests().pop().unwrap().messages;
            let small = result_of(sent, "small").expect("the small picture's result");
            let replaced = match listed {
                true => LISTED_REMOVED,
                false => WIDE_REMOVED,
            };
            assert_eq!(small.content, replaced);
        }
    }
}

/// Effects whose command waits as [`Ran`]'s does and then ends as interrupted when its Cancel was
/// cancelled meanwhile, as Ryuzi's Bash stops a command.
#[derive(Clone, Default)]
struct Stoppable(Ran);

impl Effects for Stoppable {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        let mut run = self.0.bash(command, cancel)?;
        run.interrupted = cancel.is_cancelled();
        Ok(run)
    }
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        self.0.open_read(path)
    }
    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.write(path, bytes)
    }
    fn exists(&self, path: &Path) -> bool {
        self.0.exists(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.0.is_dir(path)
    }
    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        self.0.resolved(path)
    }
    fn bash_path(&self, path: &Path, windows: bool) -> Option<PathBuf> {
        self.0.bash_path(path, windows)
    }
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        self.0.find_files(query)
    }
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        self.0.search(query)
    }
    fn agent_output(&mut self, id: &str, folder: &Path, kind: &str) -> Result<PathBuf, String> {
        self.0.agent_output(id, folder, kind)
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        self.0.save_mcp_json(folder, id, bytes)
    }
    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        folder: Option<&Path>,
        cancel: &Cancel,
    ) -> web_fetch::Fetched {
        self.0.fetch(fetch, folder, cancel)
    }
}

fn install() -> Content {
    call(
        "install",
        "Bash",
        serde_json::json!({"command": "npm install", "description": "Install"}),
    )
}

/// A Turn submitted with the client's own interrupt, as print mode submits each Turn with its
/// run-wide console interrupt (D57): setting it while a call runs cancels the call's work, the
/// call's result is still recorded, and the Turn ends as interrupted from its own flow, as print
/// mode's Ctrl+C during a tool ends; the Turn's interrupt is the client's.
#[test]
fn a_turn_stopped_by_the_clients_own_interrupt_keeps_its_results_open() {
    let provider = provider(vec![vec![install()], vec![text("Installed.")]]);
    let mut chat = signed_in(&provider);
    let effects = Stoppable::default();
    let (gate, held) = mpsc::channel();
    *effects.0 .1.lock().unwrap() = Some(held);
    let kept = Kept::default();
    let journal = Arc::new(Mutex::new(Recorder::new(Box::new(kept.clone()))));
    let actions = Some((bash_actions(effects, true), None));
    let mut turn = turn_of(&mut chat, "install it", actions, Some(journal));
    let client = Interrupt::default();
    turn.input.interrupt = Some(client.clone());
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let mut seen = Vec::new();
    let (result, spent) = loop {
        let event = submitted.events.recv_timeout(WAIT).expect("an event");
        seen.push(name(&event));
        match event {
            Event::Running(_) => {
                client.set();
                gate.send(()).unwrap();
            }
            Event::End { result, spent, .. } => break (result, spent),
            _ => {}
        }
    };
    assert!(submitted.interrupt.is_set(), "{seen:?}");
    let turn = result.expect("the Turn's own end").expect("a Turn");
    assert!(turn.stopped, "{seen:?}");
    assert_eq!(spent.ending, Ending::Interrupted);
    assert!(seen.contains(&"Answered(install)".to_owned()), "{seen:?}");
    assert_eq!(provider.requests().len(), 1);
    let records = kept.0.lock().unwrap().clone();
    let result_recorded = records.iter().any(|record| {
        matches!(record, Record::Message(Message::UserBlocks(blocks))
            if matches!(blocks.first(), Some(Content::ToolResult(r)) if r.tool_use_id == "install"))
    });
    assert!(result_recorded, "{records:?}");
}

/// Hooks that keep, for each SessionStart and PreToolUse run, its event and whether its interrupt
/// was set when it ended. A SessionStart hook reports a matcher it cannot test; a PreToolUse hook reports its start and
/// then runs until its interrupt stops it, for five seconds at most.
#[derive(Clone, Default)]
struct Stopping(Arc<Mutex<Vec<(&'static str, bool)>>>);

impl PromptHooks for Stopping {
    fn run(
        &mut self,
        input: &Input<'_>,
        interrupt: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        let event = match input.hook {
            Hook::PreToolUse { .. } => {
                report(Progress::Started);
                let begun = std::time::Instant::now();
                while !interrupt.is_set() && begun.elapsed() < Duration::from_secs(5) {
                    thread::sleep(Duration::from_millis(10));
                }
                "PreToolUse"
            }
            Hook::SessionStart => {
                report(Progress::InvalidMatcher("SessionStart", "(?=x)"));
                "SessionStart"
            }
            _ => return Ok(Responses::default()),
        };
        self.0.lock().unwrap().push((event, interrupt.is_set()));
        Ok(Responses::default())
    }
}

/// The client's own interrupt (D57) stops the hook the Turn runs, as print mode's Ctrl+C stops a
/// running PreToolUse hook.
#[test]
fn the_clients_own_interrupt_stops_the_turns_running_hook() {
    let provider = provider(vec![vec![install()], vec![text("Installed.")]]);
    let mut chat = signed_in(&provider);
    let stopping = Stopping::default();
    let hooks = turn_hooks(stopping.clone());
    let actions = Some((bash_actions(Ran::default(), true), Some(hooks)));
    let mut turn = turn_of(&mut chat, "install it", actions, None);
    let client = Interrupt::default();
    turn.input.interrupt = Some(client.clone());
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    loop {
        match submitted.events.recv_timeout(WAIT).expect("an event") {
            Event::Hook(hook) if hook.event == "PreToolUse" => client.set(),
            Event::End { .. } => break,
            _ => {}
        }
    }
    assert_eq!(*stopping.0.lock().unwrap(), [("PreToolUse", true)]);
}

/// The SessionStart call as print mode makes it: what the hooks report reaches the client as it
/// runs, named as print mode writes it, and the hooks run with the client's interrupt.
#[test]
fn session_start_tells_its_progress_and_runs_with_the_clients_interrupt() {
    let stopping = Stopping::default();
    let session = SessionHooks::new(
        stopping.clone(),
        PathBuf::from(r"D:\p\profile"),
        PathBuf::from(r"D:\p\ws"),
        "session-one",
    );
    let interrupt = Interrupt::default();
    interrupt.set();
    let mut progress = Vec::new();
    let started = session.session_start_with(
        PathBuf::from(r"D:\p\t.jsonl"),
        Hook::SessionStart,
        &interrupt,
        &mut |reported| progress.push(reported),
    );
    assert!(started.blocked.is_none());
    assert_eq!(
        progress,
        [HookProgress {
            event: "SessionStart",
            name: "SessionStart:startup".into(),
            tool_id: String::new(),
            progress: Reported::InvalidMatcher("SessionStart", "(?=x)".into()),
        }]
    );
    assert_eq!(*stopping.0.lock().unwrap(), [("SessionStart", true)]);
}

/// Hooks whose PreToolUse hook allows the call with another command.
struct Allowing;

impl PromptHooks for Allowing {
    fn run(
        &mut self,
        input: &Input<'_>,
        _: &Interrupt,
        _: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        let changed = serde_json::json!({"command": "npm ci", "description": "Install"});
        match input.hook {
            Hook::PreToolUse { .. } => Ok(Responses {
                verdict: Some(hooks::ToolHooks {
                    before: Some(hooks::Verdict::Allow(Some(changed))),
                    ..hooks::ToolHooks::default()
                }),
                ..Responses::default()
            }),
            _ => Ok(Responses::default()),
        }
    }
}

/// Each answered call comes with what print mode's records write of it: the call as it ran,
/// with the input a hook gave it, its whole result, and how it was decided.
#[test]
fn an_answered_call_comes_with_the_call_as_it_ran_its_result_and_its_decision() {
    let provider = provider(vec![vec![install()], vec![text("Installed.")]]);
    let mut chat = signed_in(&provider);
    let actions = Some((
        bash_actions(Ran::default(), true),
        Some(turn_hooks(Allowing)),
    ));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn_of(&mut chat, "install it", actions, None));
    let mut answered = Vec::new();
    loop {
        match submitted.events.recv_timeout(WAIT).expect("an event") {
            Event::Answered { called, .. } => answered.push(called),
            Event::End { result, .. } => {
                result.unwrap();
                break;
            }
            _ => {}
        }
    }
    let [called] = answered.as_slice() else {
        panic!("one answered call");
    };
    assert_eq!(
        (called.call.id.as_str(), called.call.name.as_str()),
        ("install", "Bash")
    );
    assert_eq!(called.call.input["command"], "npm ci");
    assert_eq!(called.result.tool_use_id, "install");
    assert!(
        called.result.content.contains("installed"),
        "{:?}",
        called.result
    );
    assert!(
        matches!(called.meta, Meta::Allowed { changed: true }),
        "the hook allowed it with another input"
    );
}

/// Effects whose plan file is still to be written, which a plan write creates, and which
/// otherwise act as [`Ran`]'s.
#[derive(Clone, Default)]
struct Planned(Ran);

impl Effects for Planned {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        self.0.bash(command, cancel)
    }
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        self.0.open_read(path)
    }
    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.write(path, bytes)
    }
    fn write_plan(
        &mut self,
        _: &Path,
        _: &[u8],
        _: Option<journal::PlanFileId>,
    ) -> io::Result<journal::PlanFileId> {
        Ok((0, [1; 16]))
    }
    fn plan_entry(&self, _: &Path) -> Option<tools::PlanEntry> {
        Some(tools::PlanEntry::Missing)
    }
    fn exists(&self, path: &Path) -> bool {
        self.0.exists(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.0.is_dir(path)
    }
    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        self.0.resolved(path)
    }
    fn bash_path(&self, path: &Path, windows: bool) -> Option<PathBuf> {
        self.0.bash_path(path, windows)
    }
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        self.0.find_files(query)
    }
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        self.0.search(query)
    }
    fn agent_output(&mut self, id: &str, folder: &Path, kind: &str) -> Result<PathBuf, String> {
        self.0.agent_output(id, folder, kind)
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        self.0.save_mcp_json(folder, id, bytes)
    }
    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        folder: Option<&Path>,
        cancel: &Cancel,
    ) -> web_fetch::Fetched {
        self.0.fetch(fetch, folder, cancel)
    }
}

/// Print mode's journal records the write of a plan file in plan mode as it records any other
/// result, as it did before its Turns ran in the driver (D5); the shell's records it as a plan's
/// write.
#[test]
fn print_mode_records_a_plan_write_as_any_result_and_the_shell_as_a_plans_write() {
    for print in [true, false] {
        let actions = bash_actions(Planned::default(), print);
        let path = {
            let mut actions = actions.lock().unwrap();
            actions.set_shell_mode(Mode::Plan);
            actions.plan_for_replay(Path::new(r"D:\p\profile"), false)
        };
        let write = call(
            "w",
            "Write",
            serde_json::json!({"file_path": path, "content": "The plan."}),
        );
        let provider = provider(vec![vec![write], vec![text("Planned.")]]);
        let mut chat = signed_in(&provider);
        let kept = Kept::default();
        let journal = Arc::new(Mutex::new(Recorder::new(Box::new(kept.clone()))));
        let actions = Some((actions, None));
        let mut handle = Handle::new(environment());
        let submitted = handle.submit(turn_of(&mut chat, "plan it", actions, Some(journal)));
        let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
        result.unwrap();
        let records = kept.0.lock().unwrap().clone();
        let result_of_w = |message: &Message| {
            matches!(message, Message::UserBlocks(blocks)
                if matches!(blocks.first(), Some(Content::ToolResult(r)) if r.tool_use_id == "w"))
        };
        let written = records.iter().find(|record| match record {
            Record::Message(message) | Record::PlanWrite(message, _) => result_of_w(message),
            _ => false,
        });
        match (print, written) {
            (true, Some(Record::Message(_))) | (false, Some(Record::PlanWrite(..))) => {}
            _ => panic!("print {print}: {written:?} {seen:?}"),
        }
    }
}

#[test]
fn print_logs_a_turn_even_when_interrupted_before_its_first_request() {
    static LOG: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut handle = Handle::new(Environment {
        turn_start: || {
            LOG.lock().unwrap().push("start");
            7
        },
        request: |_| LOG.lock().unwrap().push("request"),
        turn_end: |id| {
            assert_eq!(id, 7);
            LOG.lock().unwrap().push("end");
        },
        ..environment()
    });
    let provider = provider(vec![vec![text("Unused.")]]);
    let mut chat = signed_in(&provider);
    let actions = Some((print_actions(&Ran::default()), None));
    let mut turn = turn(&mut chat, "hello", actions, &Kept::default());
    let interrupt = Interrupt::default();
    interrupt.set();
    turn.input.interrupt = Some(interrupt);
    let submitted = handle.submit(turn);
    handle.recorded().unwrap();
    let end = submitted.events.recv_timeout(WAIT);
    assert_eq!(*LOG.lock().unwrap(), ["start", "end"]);
    assert!(matches!(
        end,
        Ok(Event::End {
            result: Err(TurnError::Interrupted),
            ..
        })
    ));
    assert!(provider.requests().is_empty());
}

#[test]
fn print_reports_a_refused_account_before_the_next_target_and_the_debug_end() {
    static LOG: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut handle = Handle::new(Environment {
        request: |_| LOG.lock().unwrap().push("request"),
        turn_end: |_| LOG.lock().unwrap().push("end"),
        ..environment()
    });
    let (mut chat, second) = refusing_combo();
    let actions = Some((print_actions(&Ran::default()), None));
    let mut turn = turn(&mut chat, "hello", actions, &Kept::default());
    turn.input.interrupt = Some(Interrupt::default());
    let submitted = handle.submit(turn);
    // A slow client can leave every unacknowledged event queued until the owner finishes.
    let mut queued = Vec::new();
    loop {
        match submitted.events.recv_timeout(WAIT).unwrap() {
            Event::Delta(Delta::AccountRefused(line)) => queued.push(line),
            Event::AccountRefused(line, written) => {
                assert!(line.contains("Verify your account"));
                assert!(second.requests().is_empty());
                LOG.lock().unwrap().push("refused");
                written.send(()).unwrap();
            }
            Event::End { result, .. } => {
                result.unwrap();
                break;
            }
            _ => {}
        }
    }
    for _ in queued {
        LOG.lock().unwrap().push("refused");
    }
    assert_eq!(*LOG.lock().unwrap(), ["request", "refused", "end"]);
    assert_eq!(second.requests().len(), 1);
}

#[test]
fn print_can_leave_background_ends_until_after_the_stream_for_text_and_json() {
    let tasks = Tasks::default();
    let inner = provider(vec![vec![background("bg")], vec![text("Done.")]]);
    let mut chat = signed_in_to(Arc::new(EndsWhileOut {
        inner: inner.clone(),
        ended: tasks.ended.clone(),
        at: 2,
        before: true,
    }));
    let actions = bash_actions(tasks, true);
    let kept = Kept::default();
    let journal = Arc::new(Mutex::new(Recorder::new(Box::new(kept.clone()))));
    let mut turn = turn_of(
        &mut chat,
        "wait",
        Some((actions.clone(), None)),
        Some(journal),
    );
    turn.input.options.defer_background_ends = true;
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let (seen, result) = until_end(&submitted.events, &mut |_| Some(Answer::Yes));
    let turn = result.unwrap().unwrap();
    assert_eq!(turn.reply.text, "Done.");
    assert_eq!(inner.requests().len(), 2);
    assert!(!seen.contains(&"Ended(b1)".to_owned()), "{seen:?}");
    let mut actions = actions.lock().unwrap();
    let notification = actions.notification().unwrap();
    assert_eq!(notification.ended.call, "bg");
    assert!(actions.notification().is_none());
    let records = kept.0.lock().unwrap();
    assert!(
        matches!(
            records.as_slice(),
            [
                Record::Prompt { .. },
                Record::Message(Message::AssistantBlocks(_)),
                Record::Message(Message::UserBlocks(_)),
                Record::Message(Message::AssistantBlocks(_)),
            ]
        ),
        "{records:?}"
    );
}

#[test]
fn print_records_a_plan_exit_then_the_unmarked_mode_as_the_recorder_does() {
    let actions = print_actions(&Ran::default());
    let judgement = actions.lock().unwrap().judgement();
    let mut judged = tools::judged(&judgement);
    judged.cycle_to(Mode::Plan);
    judged.cycle_by_key(Mode::Default);
    drop(judged);

    let provider = provider(vec![vec![text("Ready.")]]);
    let mut chat = signed_in(&provider);
    let kept = Kept::default();
    let mut turn = turn(&mut chat, "go", Some((actions, None)), &kept);
    turn.input
        .outgoing
        .request
        .messages
        .insert(0, Message::System("Plan mode is active.".into()));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    until_end(&submitted.events, &mut |_| None).1.unwrap();
    let records = kept.0.lock().unwrap();
    let [Record::Prompt { .. }, Record::PlanExit { message, path }, Record::PermissionMode {
        mode: Mode::Default,
        origin: journal::ModeOrigin::Unmarked,
    }, Record::Message(Message::AssistantBlocks(_))] = records.as_slice()
    else {
        panic!("unexpected plan exit records: {records:?}");
    };
    assert!(plan::is_exit(message));
    assert!(path.is_none());
}

#[test]
fn a_retry_journal_failure_reaches_the_client_even_when_later_writes_succeed() {
    struct Broken;
    impl super::super::session::Journal for Broken {
        fn append(&mut self, _: &Record) -> Result<(), String> {
            Ok(())
        }
        fn provider_error(&mut self, _: &Retrying) -> Result<(), String> {
            Err("cannot save retry".into())
        }
    }

    let inner = provider(vec![vec![text("Hello.")]]);
    let mut chat = signed_in_to(Arc::new(Retried(inner)));
    let mut turn = turn(&mut chat, "hello", None, &Kept::default());
    turn.journal = Some(Arc::new(Mutex::new(Recorder::new(Box::new(Broken)))));
    let mut handle = Handle::new(environment());
    let submitted = handle.submit(turn);
    let (_, result) = until_end(&submitted.events, &mut |_| None);
    assert!(matches!(result, Err(TurnError::Failed(why)) if why == "cannot save retry"));
}

mod launcher;
mod unfinished;
