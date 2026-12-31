//! The Turn driver (ADR 0063): runs one Turn of a Session and sends its events to the client on
//! one channel. Within the Turn it runs the UserPromptSubmit hooks and records the prompt, then
//! sends the requests, runs the tool rounds, asks the client about each call that needs an
//! answer, with the reply channel the question carries, runs the tool hooks and the Stop hooks,
//! and ends the Turn with an end event. It routes the conversation's requests, a sub-agent's
//! isolated requests and the WebFetch helper's requests through the Turn's `Outgoing`, pinned at
//! submit on the client's thread. The Turn's worker log ([`TurnLog`]) is shared with the client,
//! which reads it while the Turn runs and when it stops one. The Session's hooks
//! ([`SessionHooks`]) run its SessionStart hooks on the client's thread, through one Session call
//! ([`SessionHooks::session_start`]). Opening a Session's driver ([`Handle::new`]) starts its owner
//! thread, which starts every Turn of the Session, one after another; the client submits Turns,
//! reads their events and interrupts the running Turn through the [`Handle`]. An interrupted
//! Turn finishes on a thread of its own, and the next Turn starts at once (D53).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use super::chat::{
    AgentTurn, AutoCompact, CompactionMetadata, CredentialMask, Delta, Outgoing, USER_INTERRUPT,
};
use super::hooks::{self, Hook, Input, Meta, Progress, PromptHooks};
use super::pricing::{self, Spending, Usd};
use super::retry::{Interrupt, Retrying};
use super::session::{CompactionBoundary, MessageDetail, Recorder, ToolRecord};
use super::tools::workflow::records::{Keeping, Records};
use super::tools::{
    self, plan, question, structured_output, Actions, Answer, Background, Cancel, Effects,
    Notification, Question, Report, RunningShell, SharedJudgement, Step, TurnRequest,
    WaitingPrompt,
};
use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::context::Attachment;
use crate::domain::journal::{self, Record};
use crate::domain::model::ModelRef;
use crate::domain::orchestration::Switches;
use crate::domain::permission::Mode;
use crate::domain::session::{ContextAnchor, Entrypoint, Message};
use crate::domain::turn::{self, Event as Part, Reply, TurnError, Unfinished, Usage};

/// The Session's journal, shared between the client's thread and the thread a Turn runs on.
pub type SharedRecorder = Arc<Mutex<Recorder>>;

/// The Session's Actions behind their one lock, which a Turn holds while it runs.
pub type SharedActions<E> = Arc<Mutex<Actions<E>>>;

/// Where the prompts waiting in the client's queue are handed to the Turn, or why they are not.
pub type Handoff = Sender<Result<Vec<WaitingPrompt>, String>>;

/// Why a Turn's prompt was not sent: a UserPromptSubmit hook blocked it, with its reason, or the
/// journal could not record it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptFailure {
    Blocked(String),
    Journal(String),
}

/// What a Turn sends its client, in the order it happens.
pub enum Event {
    /// A request of the Turn's conversation is about to go out; before the compaction that goes
    /// first, when one does, and then not again for that request.
    Requesting,
    CompactionStarted,
    CompactionFinished(Result<CompactionBoundary, String>),
    /// A piece of the streamed reply, a retry, or a refused account.
    Delta(Delta),
    /// A reply of the Turn's conversation is complete: the output tokens its Provider reported,
    /// 0 where it reported none.
    Replied(u64),
    /// Print mode writes this notice on its thread before the next target can log anything.
    /// The client acknowledges the write on the sender.
    AccountRefused(String, Sender<()>),
    /// A sub-agent's reply of the Turn: its text and its blocks.
    AgentReply(String, Vec<Content>),
    /// This message of a sub-agent joined the Turn, as the Model is sent it.
    AgentMessage(String),
    /// A foreground sub-agent's conversation starts with its prompt; what its stream reports
    /// and its answered calls follow, until the Agent call's own Answered, for print mode's
    /// records (fixtures/print/forward-subagent-text.json).
    AgentStarted(tools::agent::Subagent),
    /// What the running foreground sub-agent's stream reported as it arrived.
    AgentPart(Part),
    /// A call of the running foreground sub-agent was answered, as [`Event::Answered`]'s
    /// `called` holds it.
    AgentAnswered(Box<Called>, Report),
    /// A call needs approval; the answer goes back on the sender.
    Ask(ToolUse, Question, Sender<Answer>),
    /// AskUserQuestion's questions; the answer goes back on the sender.
    Collect(Vec<question::Item>, Sender<Answer>),
    /// A plan waits for approval; the answer goes back on the sender.
    Plan(plan::Approval, Sender<Answer>),
    /// The call with this ID is about to run.
    Running(String),
    /// The result and report belong to the same tool-use block, even for a refusal; `hook`
    /// says that a PreToolUse hook blocked the call. `called` holds the call as it ran, its whole
    /// result and how it was decided, as print mode's records write them.
    Answered {
        id: String,
        report: Report,
        failed: bool,
        hook: bool,
        called: Box<Called>,
    },
    /// What keeps a configured hook from running, told once, and what a Stop hook blocked with.
    Notice(String),
    /// A request of the conversation was refused for a picture and went again without it: the
    /// notice a person reads, after the reply.
    PicturesRemoved(String),
    /// The read that ran attached these files, named relative to the working directory.
    Loaded(String, Vec<String>),
    /// The Turn's next request carries this report of an observer.
    Reported(tools::agent::observers::Report),
    /// A TaskStop call ended this background command; with the background commands still
    /// running.
    Stopped(Background),
    /// Under print mode's entrypoint: a Bash or Monitor call of the main conversation started
    /// this background command, or its Agent call launched this sub-agent in the background.
    /// The call's own Answered follows.
    Began(Background),
    /// Under print mode's entrypoint: the Turn took up this end of a background command, a
    /// monitor's stop or a background sub-agent's end, while a request streamed, after a call or
    /// before the Stop hooks.
    Ended(Notification),
    /// Under print mode's entrypoint: a foreground Agent call's sub-agent started, without an end
    /// in its `launched`, or ended, with it.
    Delegated(Background),
    /// Under print mode's entrypoint: a sub-agent's reply asked for this tool use.
    Progress(tools::agent::Progress),
    /// The Turn takes the prompts waiting in the client's queue, through the handoff.
    TakePrompts(Handoff),
    /// The prompt was blocked or could not be recorded, and nothing was sent.
    Unrecorded(PromptFailure),
    /// What the conversation's stream reported as it arrived, for print mode's records: a
    /// completed block, an interrupted one, a retry's wait, thinking.
    Part(Part),
    /// The Turn's first request failed before any content, as an overloaded Model fails, and
    /// goes once more to the Turn's fallback Model, which this names.
    Fallback(String),
    /// A Stop hook blocked: the feedback the Turn goes on with.
    StopBlock(String),
    /// Stop hooks blocked too many times in a row: the warning, and the Turn ends.
    StopCapped(String),
    /// A Stop hook blocked or failed in a Stop run that no block of the Turn started, after the
    /// feedback of its blocks.
    StopHookError,
    /// The Turn ended with text before its structured output, and goes on with this reminder as
    /// the user's message.
    Reminded(String),
    /// A reply of the Model with this ID stopped before it was finished, and the Turn goes on
    /// with the note about it as the user's message.
    GoingOn(Unfinished, String),
    /// What a hook reported as it ran, as print mode writes it in stream-json.
    Hook(HookProgress),
    /// The helper Model's summary of the batch of calls with these IDs, told after the reply
    /// that followed the batch (fixtures/print/stream-json-tool-use-summary.json).
    ToolUseSummary {
        summary: String,
        ids: Vec<String>,
        model: ModelRef,
        usage: Box<Usage>,
    },
    /// The Turn ended: with the Session's Actions, the Turn and the messages it added; the
    /// Turn's `Outgoing` when it launched sub-agents to run after it; whether the request
    /// itself failed; what it spent besides its reply's usage, and how it ended; and the Model
    /// that answered its last request, which a Combo or a fallback makes another than the one
    /// the Turn was submitted to.
    End {
        launch: Option<Arc<Outgoing>>,
        result: Result<Option<tools::Turn>, TurnError>,
        request_failed: bool,
        spent: Box<Spent>,
        model: ModelRef,
    },
}

/// An answered call as print mode's records write it: the call as it ran, after a hook changed
/// its input, its whole result, and how the hooks and the checks decided it.
#[derive(Clone)]
pub struct Called {
    pub call: ToolUse,
    pub result: ToolResult,
    pub meta: Meta,
}

/// The limits a client gives a Turn at submit, all optional: a budget in US dollars, which the
/// Session's running total counts against, a turn limit, the most requests of the conversation
/// the Turn sends, and a fallback Model, which the Turn's first request goes to once when the
/// Model is overloaded before any content (ADR 0034). A Turn without them runs without limits.
/// `destination` is what the debug request hook names as each request's
/// destination ([`Environment::request`]); without it, the Model the Turn's request names as
/// the Turn starts.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub budget: Option<Usd>,
    pub max_turns: Option<usize>,
    pub fallback: Option<String>,
    pub destination: Option<ModelRef>,
    /// Leave background ends for the tool loop or the wait after the Turn when the client
    /// writes no records during a request (print mode's text and json output).
    pub defer_background_ends: bool,
    /// After each batch of tool calls of the conversation, ask the helper Model for a summary
    /// of the batch before the next request, and tell its answer once that request's reply has
    /// streamed ([`Event::ToolUseSummary`]).
    pub tool_use_summaries: bool,
}

/// What a Session's Turns share besides their Actions: the pricing and the running total, and
/// what the background sub-agents print mode starts at their calls run with, as the Turn that
/// runs last left it.
#[derive(Default)]
struct SessionState {
    spending: Mutex<Spending>,
    launching: Mutex<Option<launcher::Launching>>,
    /// The Providers the conversation had in its last Turn ([`Outgoing::begins_elsewhere`]).
    had: Mutex<Option<Arc<[String]>>>,
    workers: Mutex<launcher::Workers>,
    /// The workflow switches of the Session ([`Handle::orchestrate`]).
    orchestration: OnceLock<Switches>,
    /// Another process goes on with the Session ([`Handle::handed_over`]).
    handed_over: AtomicBool,
}

/// A hook's progress as print mode writes it in stream-json: the hook's event, its name (the
/// event with a SessionStart hook's source or a tool hook's tool), the tool call a PreToolUse
/// hook belongs to, and what it reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookProgress {
    pub event: &'static str,
    pub name: String,
    pub tool_id: String,
    pub progress: Reported,
}

impl HookProgress {
    /// The progress of `hook`, named as print mode names it.
    pub fn of(hook: Hook<'_>, progress: &Progress<'_>) -> Self {
        let (name, event, tool_id) = match hook {
            Hook::SessionStart | Hook::SessionResume | Hook::SessionClear => (
                format!("SessionStart:{}", hook.session_source().unwrap_or_default()),
                "SessionStart",
                String::new(),
            ),
            Hook::UserPromptSubmit { .. } => {
                ("UserPromptSubmit".into(), "UserPromptSubmit", String::new())
            }
            Hook::PreToolUse { call, .. } => (
                format!("PreToolUse:{}", call.name),
                "PreToolUse",
                call.id.clone(),
            ),
            Hook::Stop { .. } => ("Stop".into(), "Stop", String::new()),
        };
        Self {
            event,
            name,
            tool_id,
            progress: Reported::from(progress),
        }
    }

    /// The progress of a call's PostToolUse or PostToolUseFailure hooks, `event`.
    fn after(event: &'static str, call: &str, progress: &Progress<'_>) -> Self {
        Self {
            event,
            name: format!("{event}:{call}"),
            tool_id: String::new(),
            progress: Reported::from(progress),
        }
    }
}

/// A hook's [`Progress`], kept to be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reported {
    NoShell,
    InvalidMatcher(&'static str, String),
    Notice(String),
    TimedOut,
    Output {
        stdout: String,
        stderr: String,
    },
    Heartbeat(u64),
    Started,
    Finished {
        stdout: String,
        stderr: String,
        exit_code: i32,
        outcome: hooks::Outcome,
    },
}

impl From<&Progress<'_>> for Reported {
    fn from(progress: &Progress<'_>) -> Self {
        match *progress {
            Progress::NoShell => Reported::NoShell,
            Progress::InvalidMatcher(event, matcher) => {
                Reported::InvalidMatcher(event, matcher.to_owned())
            }
            Progress::Notice(message) => Reported::Notice(message.to_owned()),
            Progress::TimedOut => Reported::TimedOut,
            Progress::Output { stdout, stderr } => Reported::Output {
                stdout: stdout.to_owned(),
                stderr: stderr.to_owned(),
            },
            Progress::Heartbeat(seconds) => Reported::Heartbeat(seconds),
            Progress::Started => Reported::Started,
            Progress::Finished {
                stdout,
                stderr,
                exit_code,
                outcome,
            } => Reported::Finished {
                stdout: stdout.to_owned(),
                stderr: stderr.to_owned(),
                exit_code,
                outcome,
            },
        }
    }
}

impl Reported {
    /// The progress as the hooks reported it.
    pub fn progress(&self) -> Progress<'_> {
        match self {
            Reported::NoShell => Progress::NoShell,
            Reported::InvalidMatcher(event, matcher) => Progress::InvalidMatcher(event, matcher),
            Reported::Notice(message) => Progress::Notice(message),
            Reported::TimedOut => Progress::TimedOut,
            Reported::Output { stdout, stderr } => Progress::Output { stdout, stderr },
            Reported::Heartbeat(seconds) => Progress::Heartbeat(*seconds),
            Reported::Started => Progress::Started,
            Reported::Finished {
                stdout,
                stderr,
                exit_code,
                outcome,
            } => Progress::Finished {
                stdout,
                stderr,
                exit_code: *exit_code,
                outcome: *outcome,
            },
        }
    }
}

/// How a Turn ended, as a client with limits reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ending {
    /// The Turn ended by itself, with the number of skill bodies it recorded.
    Completed(usize),
    /// The Session's total reached the Turn's budget.
    Budget(Usd),
    /// The Turn sent as many requests as its limit allows.
    MaxTurns(usize),
    /// A call was refused or interrupted, which stopped the Turn.
    Interrupted,
    /// A StructuredOutput call was accepted, or the calls failed until the retries ran out
    /// ([`Spent::structured`]).
    StructuredOutput,
    /// The last reply stopped before it was finished and the Turn could not go on from it.
    Unfinished(Unfinished),
}

/// What a Turn spent besides the usage of its replies, and how it ended: the usage of its
/// foreground sub-agents and its compaction (`isolated`), which the Turn's usage counts, and the
/// usage of the sub-agents it launched in the background (`apart`), which only the Session's
/// totals count.
#[derive(Clone, Debug, PartialEq)]
pub struct Spent {
    pub ending: Ending,
    pub isolated: Usage,
    pub apart: Usage,
    /// How the structured output ended the Turn, when it did.
    pub structured: Option<structured_output::Outcome>,
}

impl Default for Spent {
    fn default() -> Self {
        Self {
            ending: Ending::Completed(0),
            isolated: Usage::default(),
            apart: Usage::default(),
            structured: None,
        }
    }
}

/// The usage of one completed reply: its Model, its tokens and how long it took.
pub struct ReplyUsage {
    pub model: String,
    pub tokens: turn::Usage,
    pub elapsed: Duration,
}

impl From<&Reply> for ReplyUsage {
    fn from(reply: &Reply) -> Self {
        Self {
            model: reply.model.clone(),
            tokens: reply.usage.clone(),
            elapsed: reply
                .timeline
                .finished
                .saturating_duration_since(reply.timeline.sent),
        }
    }
}

/// The Turn's worker log, which the Turn and its client share. The Turn holds this lock from
/// the fence check (`closed`) through the append and the update of the Turn's durable prefix.
/// Never hold it over Provider I/O.
#[derive(Default)]
pub struct TurnLog {
    pub closed: bool,
    /// A replacement won't receive End with the worker's accumulated usage.
    pub completed: Vec<ReplyUsage>,
    pub context_anchor: ContextAnchor,
    pub deferred_call: Option<String>,
    /// A prompt can replace the Turn before the worker records the grant.
    pub directories: Vec<PathBuf>,
    pub records: Vec<Record>,
    remaining: usize,
    pub reminders: Vec<Content>,
}

impl TurnLog {
    /// A new Turn starts from the context the Chat last measured.
    pub fn anchored(context_anchor: ContextAnchor) -> Self {
        Self {
            context_anchor,
            ..Self::default()
        }
    }

    /// Records `message` in `journal` as `detail` says, and keeps it among the Turn's records,
    /// unless the log is closed.
    pub fn append(
        &mut self,
        journal: Option<&SharedRecorder>,
        message: &Message,
        detail: Option<tools::RecordDetail<'_>>,
    ) -> Result<(), String> {
        if self.closed {
            return Err("Turn replaced".into());
        }
        // A Read can discover instructions before the next call runs.
        // Keep them behind the fence until the last real or synthetic result.
        let mut message = message.clone();
        match &mut message {
            Message::AssistantBlocks(blocks) => {
                self.remaining = blocks
                    .iter()
                    .filter(|b| matches!(b, Content::ToolUse(_)))
                    .count();
            }
            Message::UserBlocks(blocks) if self.remaining > 0 => {
                let count = blocks
                    .iter()
                    .filter(|b| matches!(b, Content::ToolResult(_)))
                    .count();
                if count == 0 {
                    self.reminders.append(blocks);
                    return Ok(());
                }
                self.remaining = self.remaining.saturating_sub(count);
                if self.remaining == 0 {
                    blocks.append(&mut self.reminders);
                }
            }
            _ => {}
        }
        let mut recorder = journal.map(|j| j.lock().unwrap_or_else(|p| p.into_inner()));
        let record = match detail {
            Some(tools::RecordDetail::Message(detail)) => {
                if let Some(journal) = &mut recorder {
                    journal.message_with(&message, detail)?;
                }
                match detail {
                    MessageDetail::Plain => {}
                    MessageDetail::Reply(usage) => self.context_anchor.observe(usage),
                    MessageDetail::AutomaticCompaction | MessageDetail::Compaction(_) => {
                        self.context_anchor = ContextAnchor::default()
                    }
                }
                Record::Message(message)
            }
            Some(tools::RecordDetail::Tool(detail)) => {
                if let Some(journal) = &mut recorder {
                    journal.tool(&message, detail)?;
                }
                Record::Message(message)
            }
            Some(tools::RecordDetail::Review(review)) => {
                if let Some(journal) = &mut recorder {
                    journal.reviewed(&message, review.clone())?;
                }
                Record::PlanResult { message, review }
            }
            Some(tools::RecordDetail::Exit(path, _)) => {
                // The shell recorded the transition when the user made it.
                // A reminder can arrive after a newer key or prompt.
                let record = Record::PlanExit { message, path };
                if let Some(journal) = &mut recorder {
                    journal.append(record.clone())?;
                }
                record
            }
            Some(tools::RecordDetail::Moved(stay)) => {
                if let Some(journal) = &mut recorder {
                    journal.worktree(stay.as_ref())?;
                    journal.message(&message)?;
                }
                Record::Message(message)
            }
            Some(tools::RecordDetail::PlanWrite(change, owner)) => {
                let record = Record::PlanWrite(message, owner);
                if let Some(journal) = &mut recorder {
                    journal.track(change)?;
                    journal.append(record.clone())?;
                }
                record
            }
            _ => {
                if let Some(journal) = &mut recorder {
                    if let Some(tools::RecordDetail::Report(Report::Ran {
                        change: Some(change),
                        ..
                    })) = detail
                    {
                        journal.track(change)?;
                    }
                    journal.message(&message)?;
                }
                Record::Message(message)
            }
        };
        self.records.push(record);
        Ok(())
    }

    /// Records in `journal` the Provider error a request is sent again after, unless the log is
    /// closed. It joins none of the Turn's records.
    fn provider_error(
        &self,
        journal: Option<&SharedRecorder>,
        retrying: &Retrying,
    ) -> Result<(), String> {
        if self.closed {
            return Err("Turn replaced".into());
        }
        match journal {
            Some(journal) => journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .provider_error(retrying),
            None => Ok(()),
        }
    }
}

/// The hooks a Session's Turns run, read at launch, and what their input names of the Session:
/// the profile folder, the Workspace folder and the Session's ID.
pub struct SessionHooks {
    commands: Arc<Mutex<dyn PromptHooks + Send>>,
    profile: PathBuf,
    workspace: PathBuf,
    /// Where the Session works, a git worktree or not; `workspace` without it.
    judgement: Option<SharedJudgement>,
    session: String,
    told: Arc<Mutex<Told>>,
}

/// What keeps a configured hook from running: every notice the hooks gave since the launch,
/// and those the Session under way has still to be told. The hooks give each once; a new
/// Session, whose transcript starts without them, is told again at its first tool call.
#[derive(Default)]
struct Told {
    known: Vec<String>,
    due: Vec<String>,
    /// The first accepted prompt carries the SessionStart output.
    context: Option<Message>,
    /// The context of the UserPromptSubmit hooks the client ran for its next prompt
    /// ([`SessionHooks::prompt_submit`]), which that prompt's Turn records after it.
    submitted: Option<Vec<Message>>,
}

/// What a Session's SessionStart hooks gave: their notices, in order, and the block of a hook
/// that blocked, with the reason it gives.
pub struct SessionStarted {
    pub notices: Vec<String>,
    pub blocked: Option<hooks::Blocked>,
}

/// What a prompt's UserPromptSubmit hooks gave on the client's thread: their notices, in order,
/// and the context the prompt carries, the SessionStart output first when the Session still
/// owes it, or the block of a hook that blocked.
pub struct PromptSubmitted {
    pub notices: Vec<String>,
    pub outcome: Result<Vec<Message>, hooks::Blocked>,
}

impl SessionHooks {
    pub fn new(
        commands: impl PromptHooks + Send + 'static,
        profile: PathBuf,
        workspace: PathBuf,
        session: &str,
    ) -> Self {
        Self {
            commands: Arc::new(Mutex::new(commands)),
            profile,
            workspace,
            judgement: None,
            session: session.to_owned(),
            told: Arc::default(),
        }
    }

    /// The hooks run where `judgement` says the Session works.
    pub fn following(mut self, judgement: SharedJudgement) -> Self {
        self.judgement = Some(judgement);
        self
    }

    /// The launch's folder is `workspace` from now on.
    pub fn set_workspace(&mut self, workspace: &Path) {
        self.workspace = workspace.to_path_buf();
    }

    /// Names the Session the next Turns belong to. Another Session than before is told again
    /// what keeps a configured hook from running.
    pub fn set_session(&mut self, id: &str) {
        if self.session != id {
            let mut told = self
                .told
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            told.due = told.known.clone();
        }
        self.session = id.to_owned();
    }

    pub fn profile(&self) -> &Path {
        &self.profile
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    /// The hooks of one Turn: every hook of the Turn gets `prompt_id`, the Session's
    /// `transcript`, and the `effort` level in force for the Turn's Model, `medium` when none
    /// is set.
    pub fn turn(
        &self,
        transcript: PathBuf,
        prompt_id: String,
        effort: Option<String>,
    ) -> TurnHooks {
        TurnHooks {
            events: None,
            commands: self.commands.clone(),
            told: self.told.clone(),
            transcript,
            profile: self.profile.clone(),
            workspace: self.workspace.clone(),
            judgement: self.judgement.clone(),
            session: self.session.clone(),
            prompt_id,
            effort: effort.unwrap_or_else(|| "medium".into()),
        }
    }

    /// Runs the Session's SessionStart hooks of `hook`'s source (startup, resume or clear), with
    /// the Session's `transcript`, on the caller's thread. Their notices come back, and their
    /// additional context goes with the next accepted prompt only.
    pub fn session_start(&self, transcript: PathBuf, hook: Hook<'_>) -> SessionStarted {
        self.session_start_with(transcript, hook, &Interrupt::default(), &mut |_| {})
    }

    /// Runs the SessionStart hooks of `hook`'s source as [`SessionHooks::session_start`] does,
    /// as print mode runs them: until `interrupt` stops them, with `progress` told what each
    /// reports as it runs.
    pub fn session_start_with(
        &self,
        transcript: PathBuf,
        hook: Hook<'_>,
        interrupt: &Interrupt,
        progress: &mut dyn FnMut(HookProgress),
    ) -> SessionStarted {
        let hooks = self.turn(transcript, String::new(), None);
        let mut notices = Vec::new();
        let ran = hooks.run_with(hook, interrupt, &mut |text| notices.push(text), progress);
        let (context, blocked) = match ran {
            Ok(response) => (hooks::context_message(response, hook), None),
            Err(blocked) => (None, Some(blocked)),
        };
        self.told.lock().unwrap_or_else(|p| p.into_inner()).context = context;
        SessionStarted { notices, blocked }
    }

    /// Runs the UserPromptSubmit hooks of `prompt` in `mode` on the caller's thread, before the
    /// client submits the prompt's Turn, as print mode runs them (D54): every hook gets
    /// `prompt_id` and the Session's `transcript`, until `interrupt` stops them, and `progress`
    /// gets what each reports as it runs. The context the prompt carries comes back, and the
    /// Session keeps it for the Turn submitted with [`Submission::prompt_hooks_ran`], which records it
    /// after the prompt.
    pub fn prompt_submit(
        &self,
        transcript: PathBuf,
        prompt_id: &str,
        (prompt, mode): (&str, Mode),
        interrupt: &Interrupt,
        progress: &mut dyn FnMut(HookProgress),
    ) -> PromptSubmitted {
        let turn = self.turn(transcript, prompt_id.to_owned(), None);
        let hook = Hook::UserPromptSubmit {
            prompt_id,
            mode,
            prompt,
        };
        let mut notices = Vec::new();
        let outcome = turn
            .run_with(hook, interrupt, &mut |text| notices.push(text), progress)
            .map(|response| {
                let mut told = self.told.lock().unwrap_or_else(|p| p.into_inner());
                let context: Vec<Message> = (told.context.take().into_iter())
                    .chain(hooks::context_message(response, hook))
                    .collect();
                told.submitted = Some(context.clone());
                context
            });
        PromptSubmitted { notices, outcome }
    }
}

/// The hooks of one Turn ([`SessionHooks::turn`]).
#[derive(Clone)]
pub struct TurnHooks {
    /// Where the Turn sends what its hooks report, once the driver runs it.
    events: Option<Sender<Event>>,
    commands: Arc<Mutex<dyn PromptHooks + Send>>,
    told: Arc<Mutex<Told>>,
    transcript: PathBuf,
    profile: PathBuf,
    workspace: PathBuf,
    judgement: Option<SharedJudgement>,
    session: String,
    prompt_id: String,
    effort: String,
}

impl TurnHooks {
    pub fn prompt_id(&self) -> &str {
        &self.prompt_id
    }

    /// Whether a UserPromptSubmit hook may still block the Turn's prompt; another Turn's running
    /// hook holds the answer back, which reads as yes.
    pub fn judges_prompts(&self) -> bool {
        (self.commands.try_lock()).map_or(true, |commands| commands.judges_prompts())
    }

    /// The hooks of the tool calls of a background sub-agent the Turn starts: the Turn's, which
    /// report to no Turn.
    fn for_sub_agents(&self) -> TurnHooks {
        TurnHooks {
            events: None,
            ..self.clone()
        }
    }

    /// Runs the UserPromptSubmit hooks of `prompt` in `mode`: the context the prompt carries,
    /// the SessionStart output first when the Session still owes it, or the reason a hook that
    /// blocked gives.
    pub fn submit(
        &self,
        prompt: &str,
        mode: Mode,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Result<Vec<Message>, String> {
        let hook = Hook::UserPromptSubmit {
            prompt_id: &self.prompt_id,
            mode,
            prompt,
        };
        let response = self.run(hook, interrupt, notice).map_err(|block| {
            let reason = block.stderr.trim();
            if reason.is_empty() {
                "UserPromptSubmit hook blocked the prompt.".into()
            } else {
                format!("UserPromptSubmit hook error: {reason}")
            }
        })?;
        let mut session = self.told.lock().unwrap_or_else(|p| p.into_inner());
        Ok(session
            .context
            .take()
            .into_iter()
            .chain(hooks::context_message(response, hook))
            .collect())
    }

    fn stop(
        &self,
        mode: Mode,
        active: bool,
        reply: &str,
        background: &[RunningShell],
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> (Vec<String>, bool) {
        let hook = Hook::Stop {
            prompt_id: &self.prompt_id,
            mode,
            effort: &self.effort,
            active,
            reply,
            background,
        };
        self.run(hook, interrupt, notice).map_or_else(
            |_| (Vec::new(), false),
            |response| (response.blocks, response.stop_failed),
        )
    }

    /// Runs the PreToolUse hooks of `call` and prepares the hooks for its end, until
    /// `interrupt` stops them. Nothing of a hook's progress is drawn; `notice` gets what keeps
    /// a configured hook from running, once per Session.
    pub fn before(
        &self,
        call: &ToolUse,
        mode: Mode,
        child: bool,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Option<hooks::ToolHooks> {
        let hook = Hook::PreToolUse {
            prompt_id: &self.prompt_id,
            mode,
            effort: &self.effort,
            call,
            child,
        };
        self.run(hook, interrupt, notice).ok()?.verdict
    }

    /// The context of the prompt hooks the client ran ([`SessionHooks::prompt_submit`]), once.
    fn submitted_context(&self) -> Vec<Message> {
        let mut told = self.told.lock().unwrap_or_else(|p| p.into_inner());
        told.submitted.take().unwrap_or_default()
    }

    /// The folder `hook` runs in: the Session's as it is now. The hooks of a resume run before the
    /// Session goes back to its worktree (measured on the pinned 2.1.337 on 2026-12-26).
    fn folder(&self, hook: Hook<'_>) -> PathBuf {
        let follow = !matches!(hook, Hook::SessionResume);
        let judgement = self.judgement.as_ref().filter(|_| follow);
        let works = judgement.and_then(|it| Some(tools::judged(it).places.root()?.to_path_buf()));
        works.unwrap_or_else(|| self.workspace.clone())
    }

    /// Runs `hook`, and sends what it reports to the Turn's client once the driver runs it.
    fn run(
        &self,
        hook: Hook<'_>,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
    ) -> Result<hooks::Responses, hooks::Blocked> {
        self.run_with(hook, interrupt, notice, &mut |progress| {
            if let Some(events) = &self.events {
                let _ = events.send(Event::Hook(progress));
            }
        })
    }

    /// Runs `hook` until `interrupt` stops it: `progress` gets what it reports as it runs, and
    /// `notice` what keeps a configured hook from running.
    fn run_with(
        &self,
        hook: Hook<'_>,
        interrupt: &Interrupt,
        notice: &mut dyn FnMut(String),
        progress: &mut dyn FnMut(HookProgress),
    ) -> Result<hooks::Responses, hooks::Blocked> {
        let folder = self.folder(hook);
        let input = Input {
            session_id: &self.session,
            transcript_path: &self.transcript,
            cwd: &folder,
            profile: &self.profile,
            hook,
        };
        let told = || {
            self.told
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        let due = std::mem::take(&mut told().due);
        due.into_iter().for_each(&mut *notice);
        let mut report = |reported: Progress<'_>| {
            progress(HookProgress::of(hook, &reported));
            if let Some(text) = reported.not_run() {
                told().known.push(text.clone());
                notice(text);
            }
        };
        let mut commands = self
            .commands
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        commands.run(&input, interrupt, &mut report)
    }
}

/// What the driver reaches outside the engine: a Workspace's automatic compaction settings, the
/// cap on consecutive Stop hook blocks, and the client's debug log, which numbers each Turn as
/// it starts and writes its end, and which `request` tells of each request of the conversation
/// before it goes, with its destination ([`Options::destination`]).
#[derive(Clone, Copy)]
pub struct Environment {
    pub auto_compact: fn(Option<&Path>) -> AutoCompact,
    pub stop_block_cap: fn() -> i64,
    pub turn_start: fn() -> usize,
    pub turn_end: fn(usize),
    pub request: fn(&ModelRef),
}

/// One Turn as the client submits it: the `Outgoing` pinned at submit, the prompt the
/// UserPromptSubmit hooks see (none for a background command's notification, which runs no
/// UserPromptSubmit or Stop hooks), the prompt as the journal records it with the Session's
/// mode and the files its mentions attached, the Turn's hooks, worker log and limits.
/// `prompt_hooks_ran` says that the client ran the prompt's UserPromptSubmit hooks itself
/// ([`SessionHooks::prompt_submit`]) and put their context into the Turn's request: the Turn
/// runs them no more and records that context after the prompt (D54). `interrupt` is the
/// client's own interrupt, as print mode passes its run-wide console interrupt into each Turn
/// (D57): the Turn's request, its tool work and its hooks stop by it, and its results stay open,
/// so that a call it stops still records its result. Without it the handle makes the Turn one of
/// its own, which the handle's interrupt sets ([`Handle::interrupt`]).
pub struct Submission {
    pub options: Options,
    pub outgoing: Outgoing,
    pub prompt: Option<String>,
    /// The user typed the prompt in the shell, so that the `ultracode` keyword in it counts.
    pub typed: bool,
    pub prompt_hooks_ran: bool,
    pub interrupt: Option<Interrupt>,
    pub recorded: Message,
    /// The context the journal holds after the prompt, when it holds the prompt already: a
    /// Session handed over in a Turn answers it. The prompt's hooks ran then and are not run
    /// again; the Turn ends with its Stop hooks as a user's does.
    pub recorded_before: Option<Vec<Message>>,
    pub mode: Mode,
    pub attached: Vec<Attachment>,
    pub hooks: Option<TurnHooks>,
    pub log: Arc<Mutex<TurnLog>>,
}

/// Capture the Session at submit. A later journal switch must not redirect a queued or
/// interrupted Turn's records.
struct Turn<E: Effects> {
    input: Submission,
    actions: Option<SharedActions<E>>,
    journal: Option<SharedRecorder>,
}

impl<E: Effects> Turn<E> {
    /// Whether the Turn confirms its prompt's record before it sends anything: with a journal,
    /// or with UserPromptSubmit hooks to run.
    fn confirms_record(&self) -> bool {
        self.journal.is_some() || self.submitted().is_some()
    }

    fn submitted(&self) -> Option<&str> {
        self.actions.as_ref()?;
        self.input.hooks.as_ref()?;
        self.input.prompt.as_deref()
    }
}

/// Runs `turn` until it ends, stopped by `interrupt` and `cancel`, and sends its events on
/// `events`. It first runs the UserPromptSubmit hooks and records the prompt, and says on
/// `ready` whether the prompt was recorded; a prompt that a hook blocks or that cannot be
/// recorded is not sent, and the Turn ends with [`Event::Unrecorded`]. Nothing is sent either
/// when `interrupt` was set meanwhile. With no Actions, the request goes with no tools and the
/// reply is recorded. With the Actions, held for the whole Turn, the Turn's tool loop runs: it
/// asks the client about each call that needs approval and waits for the answer, reports each
/// call as it runs and ends, with the Turn's tool hooks around each call, and runs the Stop
/// hooks when its last reply holds no call. The Turn's messages go to the journal as they come
/// (ADR 0010, part 4). Every priced reply adds to the Session's running total in `session`; with
/// a budget or a turn limit among the Turn's options, the Turn ends when one is reached, and its
/// fallback Model takes its first request once, as print mode ends and falls back. The Turn
/// records the prompt with the Turn's permission mode.
#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::cognitive_complexity,
    reason = "A Turn from its prompt hooks to its recorded end: the closures it hands the tool loop share the journal, budget and events."
)]
fn run<E: Effects>(
    turn: Turn<E>,
    interrupt: Interrupt,
    cancel: Cancel,
    environment: &Environment,
    events: Sender<Event>,
    ready: Sender<Result<(), PromptFailure>>,
    session: &SessionState,
    finished: &AtomicBool,
) {
    let ended = interrupt;
    let stop = cancel;
    let submitted = turn.submitted().map(str::to_owned);
    let by_user = turn.input.prompt.is_some();
    // A Turn that stops by the client's own interrupt (D57) stops its hooks by it too, and keeps
    // its results open: a call it stops records its result as any other.
    let client_interrupt = turn.input.interrupt.is_some();
    let hooks_stop = match client_interrupt {
        true => ended.clone(),
        false => stop.hooks().clone(),
    };
    let Submission {
        options,
        mut outgoing,
        prompt_hooks_ran,
        recorded,
        recorded_before,
        mode,
        attached,
        hooks,
        log: worker_log,
        typed,
        ..
    } = turn.input;
    let mut actions = turn.actions.map(|actions| (actions, hooks));
    let journal = turn.journal;
    // An interrupted Turn may finish while its replacement has a different budget.
    // Share the total, but apply this Turn's limit on every access.
    let spending = || {
        let mut spending = spend(&session.spending);
        spending.limit = options.budget;
        spending
    };
    let send = events;
    // What the debug log names as the destination of each request of the conversation.
    let destination = (options.destination.clone()).unwrap_or_else(|| outgoing.model());
    if let Some((_, Some(hooks))) = &mut actions {
        hooks.events = Some(send.clone());
    }
    let mut notice = |text| {
        let _ = send.send(Event::Notice(text));
    };
    // A typed line asks by its words; an expanded command's line starts with `/` and asks for
    // nothing. A Turn that answers a Session handed over added these already.
    let mut orchestration = match (session.orchestration.get(), &recorded_before) {
        (Some(switches), None) if actions.is_some() => {
            let request = &outgoing.request;
            let line = match &recorded {
                Message::User(text) => Some(text.as_str()),
                // The first of the prompts queued together (chunk-7efwbsvy.js, `ur`).
                Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
                    Content::Text(text) if text != USER_INTERRUPT => Some(text.as_str()),
                    _ => None,
                }),
                _ => None,
            };
            let environment = request.context.environment.as_deref();
            let line = line.filter(|_| typed);
            switches.notes(&request.messages, environment, line, &request.model)
        }
        _ => Vec::new(),
    };
    let resumed = recorded_before.is_some();
    // A `!` command of the user leaves the update to the next prompt
    // (fixtures/background/worktree-resume-120x40.json, kept).
    let command = matches!(&recorded, Message::UserBlocks(blocks) if matches!(blocks.first(),
        Some(Content::Text(text)) if text.starts_with("<bash-input>")));
    if !resumed && !command {
        orchestration.extend(outgoing.moved());
    }
    let prepare = || -> Result<_, PromptFailure> {
        if let Some(context) = recorded_before {
            return Ok(context);
        }
        let mut notes = Vec::new();
        if let (Some((_, Some(hooks))), Some(prompt)) = (&actions, &submitted) {
            notes = match prompt_hooks_ran {
                true => hooks.submitted_context(),
                false => (hooks.submit(prompt, mode, &ended, &mut notice))
                    .map_err(PromptFailure::Blocked)?,
            };
            let unjudged = !prompt_hooks_ran && ended.is_set() && hooks.judges_prompts();
            if unjudged && session.handed_over.load(Ordering::SeqCst) {
                return Err(PromptFailure::Blocked(
                    "The Session was handed over.".into(),
                ));
            }
        }
        if let Some(journal) = &journal {
            let mut journal = journal.lock().unwrap_or_else(|p| p.into_inner());
            journal
                .prompt_message(&attached, &recorded, &outgoing.model(), Some(mode))
                .map_err(PromptFailure::Journal)?;
            let told = outgoing.stopped_runs.iter();
            for note in told.chain(&notes).chain(&orchestration) {
                journal.message(note).map_err(PromptFailure::Journal)?;
            }
        }
        Ok(notes)
    };
    let mut notes = match prepare() {
        Ok(notes) => notes,
        Err(why) => {
            drop(journal);
            let _ = ready.send(Err(why.clone()));
            finished.store(true, Ordering::SeqCst);
            let _ = send.send(Event::Unrecorded(why));
            return;
        }
    };
    if !notes.is_empty() {
        if !prompt_hooks_ran {
            let request = &mut outgoing.request;
            request.messages.extend(notes.iter().cloned());
            if let Some(environment) = &mut Arc::make_mut(&mut request.context).environment {
                hooks::in_environment(&mut request.messages, environment);
            }
        }
        let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
        log.records
            .extend(notes.iter().cloned().map(Record::Message));
    }
    // The client put the context of the prompt hooks it ran into its request and its history.
    if prompt_hooks_ran {
        notes.clear();
    }
    if !orchestration.is_empty() {
        if !command {
            outgoing.told_of_the_move();
        }
        let added = orchestration.iter().cloned();
        let request = &mut outgoing.request;
        request.messages.extend(added.clone());
        if let Some(environment) = &mut Arc::make_mut(&mut request.context).environment {
            hooks::in_environment(&mut request.messages, environment);
        }
        let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
        log.records.extend(added.map(Record::Message));
        notes.extend(orchestration);
    }
    let _ = ready.send(Ok(()));
    // Let the executable tests lose the Turn's event sender after prompt confirmation.
    #[cfg(feature = "testing")]
    match std::env::var("RYUZI_TEST_TURN_WORKER").as_deref() {
        Ok("drop") => return,
        Ok("panic") => panic!("test Turn worker panic"),
        _ => {}
    }
    if ended.is_set() && !client_interrupt {
        finished.store(true, Ordering::SeqCst);
        return;
    }
    let summary_path = journal.as_ref().and_then(|journal| {
        journal
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .transcript_path()
    });
    let skill_bodies = Cell::new(0);
    // Notices of pictures a request went again without, until its reply is recorded.
    let pictures_removed = RefCell::new(Vec::new());
    // Print mode's journal records a plan's write and review as any other result, and a plan's
    // exit with the mode it leaves for, as print mode's own tool loop recorded them (D5).
    let print = actions.as_ref().is_some_and(|(actions, _)| {
        let actions = lock(actions);
        tools::judged(&actions.judgement()).entrypoint() == Entrypoint::Print
    });
    let mut record = |message: &Message, detail: Option<tools::RecordDetail<'_>>| {
        let (detail, exited) = match detail {
            Some(tools::RecordDetail::PlanWrite(..) | tools::RecordDetail::Review(_)) if print => {
                (None, None)
            }
            Some(tools::RecordDetail::Exit(path, mode)) if print => {
                (Some(tools::RecordDetail::Exit(path, mode)), Some(mode))
            }
            detail => (detail, None),
        };
        if matches!(detail, Some(tools::RecordDetail::Tool(ToolRecord::Body(_)))) {
            skill_bodies.set(skill_bodies.get() + 1);
        }
        let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
        // Keep the marker adjacent to its results in both histories.
        if !log.closed && matches!(detail, Some(tools::RecordDetail::Directories)) {
            if stop.stopped() {
                return Ok(());
            }
            log.directories.clear();
        }
        // Let poll group the stopped batch's tail with its marker if a prompt waits.
        if !client_interrupt && !log.closed && stop.is_cancelled() {
            if let Message::UserBlocks(blocks) = message {
                if let (
                    Some(tools::RecordDetail::Report(Report::Rejected)),
                    Some(Content::ToolResult(result)),
                ) = (&detail, blocks.first())
                {
                    log.deferred_call = Some(result.tool_use_id.clone());
                }
                if log.deferred_call.is_some() {
                    return Ok(());
                }
            }
        }
        log.append(journal.as_ref(), message, detail)?;
        // The notice follows the reply of the request that went again.
        if let (Message::AssistantBlocks(_), Some(journal)) = (message, &journal) {
            for notice in pictures_removed.borrow_mut().drain(..) {
                lock(journal).append(notice)?;
            }
        }
        match (exited, &journal) {
            (Some(mode), Some(journal)) => lock(journal).append(Record::PermissionMode {
                mode,
                origin: journal::ModeOrigin::Unmarked,
            }),
            _ => Ok(()),
        }
    };
    // Local journal and queue failures can also return TurnError::Failed.
    // Classify only errors from the conversation request itself.
    let mut request_failed = false;
    let mut sent_error = |error: &TurnError| {
        request_failed = !matches!(error, TurnError::Invalid(_) | TurnError::Interrupted);
    };
    let mut launch = None;
    let metered = metered(&outgoing, options.budget);
    let mut fallback = options.fallback;
    let parts = send.clone();
    let mut delta = |delta| match delta {
        Delta::AccountRefused(line) if print => {
            let (written, wait) = mpsc::channel();
            if parts.send(Event::AccountRefused(line, written)).is_ok() {
                let _ = wait.recv();
            }
        }
        other => {
            let _ = parts.send(Event::Delta(other));
        }
    };
    // Whether the compaction before a request already told the client of the request.
    let requested = AtomicBool::new(false);
    let mut conversation = |out: &mut Outgoing, wire: &[Message], ends: &mut tools::EndsNow<'_>| {
        if !requested.swap(false, Ordering::Relaxed) {
            let _ = send.send(Event::Requesting);
        }
        // Adapters announce an empty reply's follow-up before they expose the first
        // request's usage. A metered Turn stops there, with or without Actions.
        let mut unmetered = false;
        let mut announced = None;
        let mut recorded = Ok(());
        (environment.request)(&destination);
        let reply = dispatch(
            out,
            wire,
            fallback.take(),
            &mut delta,
            &mut |part| {
                // A retry's first announcement records its error; a long wait announces it again.
                announced = match &part {
                    Part::Retry(retrying) => {
                        if announced != Some(retrying.attempt) && recorded.is_ok() {
                            let log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
                            recorded = log.provider_error(journal.as_ref(), retrying);
                        }
                        Some(retrying.attempt)
                    }
                    _ => None,
                };
                // Report background commands that ended during the request before its next part.
                if !options.defer_background_ends {
                    for ended in ends() {
                        let _ = send.send(Event::Ended(ended));
                    }
                }
                if metered && matches!(part, Part::FollowUp(_)) {
                    unmetered = true;
                    ended.set();
                } else if let Part::PicturesRemoved(removal) = part {
                    let notice = turn::failure::pictures_removed(!print).to_owned();
                    pictures_removed.borrow_mut().push(Record::PicturesRemoved {
                        notice: notice.clone(),
                        removal,
                    });
                    let _ = send.send(Event::PicturesRemoved(notice));
                } else {
                    let _ = send.send(Event::Part(part));
                }
            },
            &mut |model| {
                let _ = send.send(Event::Fallback(model.to_owned()));
            },
            &ended,
        )
        .inspect_err(&mut sent_error);
        recorded.map_err(TurnError::Failed)?;
        if unmetered {
            return Err(TurnError::Invalid(pricing::UNMETERED_FOLLOW_UP.into()));
        }
        if let Ok(reply) = &reply {
            let _ = send.send(Event::Replied(reply.usage.reported_output()));
        }
        reply
    };
    let mut spent = Spent::default();
    // The Turn's start and end go to the client's debug log.
    let turn = (environment.turn_start)();
    let answered: ModelRef;
    let outcome = match actions {
        _ if client_interrupt && ended.is_set() => {
            answered = outgoing.model();
            spent.ending = Ending::Interrupted;
            Err(TurnError::Interrupted)
        }
        None => {
            if let Some(reminder) = spending().reminder() {
                Arc::make_mut(&mut outgoing.request.context)
                    .reminders
                    .push(reminder);
            }
            let wire = outgoing.messages().to_vec();
            let outcome = conversation(&mut outgoing, &wire, &mut Vec::new).and_then(|reply| {
                if let Some(limit) =
                    spending().charge(outgoing.answering(), &reply.model, &reply.usage)?
                {
                    spent.ending = Ending::Budget(limit);
                }
                if !reply.content.is_empty() {
                    record(
                        &Message::AssistantBlocks(reply.content.clone()),
                        Some(tools::RecordDetail::Message(MessageDetail::Reply(
                            reply.usage.context(),
                        ))),
                    )
                    .map_err(|why| {
                        TurnError::Failed(format!("the Session could not be recorded: {why}"))
                    })?;
                }
                Ok(None)
            });
            answered = outgoing.answered_by();
            outcome
        }
        Some((actions, hooks)) => {
            let mut actions = actions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            #[cfg(any(test, feature = "testing"))]
            let stop = {
                let mut control = stop.clone();
                control.steps.clone_from(&actions.steps);
                control
            };
            // What the background sub-agents this Turn starts at their calls run with: they send
            // on the Model that answers the Turn then, a fallback's after a fallback.
            let starts = actions.starts_agents()
                || actions.starts_workflow_agents()
                || actions.starts_teammates();
            let sub_hooks = hooks.as_ref().map(TurnHooks::for_sub_agents);
            let over = Arc::new(AtomicBool::new(false));
            let launching = |outgoing: &Outgoing| {
                if starts {
                    *lock(&session.launching) =
                        outgoing.launching().map(|outgoing| launcher::Launching {
                            outgoing: Arc::new(outgoing),
                            hooks: sub_hooks.clone(),
                            budget: options.budget.map(|limit| launcher::Budget {
                                limit,
                                turn: ended.clone(),
                                over: over.clone(),
                            }),
                        });
                }
            };
            // What the conversation's observers were told goes to another Provider only by a
            // person's yes, which an emptied one is not asked for (ADR 0100).
            if outgoing.begins_elsewhere(&mut lock(&session.had)) {
                actions.observe_anew();
            }
            launching(&outgoing);
            // A tool server's result is counted on the account that answers the Turn then.
            let counter = actions.result_counter();
            *lock(&counter) = outgoing.result_counter();
            // The main conversation's observers, if it runs as an agent that declares any.
            actions.observed_turn_begins(&recorded, by_user);
            let mut messages = outgoing.messages().to_vec();
            let (asks, steps) = (send.clone(), send.clone());
            let compact_settings = (environment.auto_compact)(actions.places().root());
            let mut sent_main = false;
            // What the Turn's limits need: the requests of the conversation it sent, the replies
            // of its tool rounds while a limit can stop it, and the end a limit reached, with the
            // reply, messages and denials the Turn keeps then.
            // A Session that offers StructuredOutput ends the Turn once a call is accepted or the
            // retries ran out, before the next request, as a limit does.
            let structured = actions.structured_turn();
            let bounded =
                options.max_turns.is_some() || options.budget.is_some() || structured.is_some();
            let rounds = Cell::new(0);
            let partial = RefCell::new(None::<Reply>);
            // The usage of the tool rounds before the last, which a Turn whose structured output
            // ran out of retries reports (fixtures/print/json-schema-structured-output.json,
            // facts.exhausted).
            let before_last = RefCell::new(Usage::default());
            let mut reached: Option<Reached> = None;
            let mut helper_error: Option<String> = None;
            // What the sub-agents that calls waited for used on threads of their own.
            let waited = RefCell::new(Usage::default());
            // The calls of the batch whose summary was asked for last.
            let mut summarized = None;
            let reminders = outgoing.request.context.reminders.len();
            let limits = Limits {
                max_turns: options.max_turns,
                bounded,
                rounds: &rounds,
                partial: &partial,
                structured: structured.as_ref(),
            };
            // A shell Turn can be interrupted while its next Provider request is out.
            // Keep watches from earlier Turns, even across Stop hook continuations.
            let prior = (!print).then(|| actions.monitor_ids());
            let outcome = tool_rounds(
                &mut actions,
                &mut messages,
                &mut |request| {
                    match request {
                        TurnRequest::Conversation(wire, denials, ends, added, save_compaction) => {
                            // A background reply can exhaust the Session budget between
                            // Turns. The notification still gets its result, with zero
                            // usage and one prevented round (budget-after).
                            if print && !sent_main {
                                if let Some(limit) =
                                    options.budget.filter(|limit| spending().total >= *limit)
                                {
                                    let now = Instant::now();
                                    let reply = Reply {
                                        model: outgoing.model().id,
                                        text: String::new(),
                                        stop_reason: None,
                                        refused: false,
                                        usage: Usage::default(),
                                        timeline: turn::Timeline {
                                            sent: now,
                                            first_event: now,
                                            first_text: None,
                                            finished: now,
                                        },
                                        requests: 1,
                                        after: None,
                                        cut_call: false,
                                        content: Vec::new(),
                                    };
                                    reached = Some((
                                        reply,
                                        added.to_vec(),
                                        denials.to_vec(),
                                        Ending::Budget(limit),
                                    ));
                                    return Err(TurnError::Invalid(exceeded(limit)));
                                }
                            }
                            let used = waited.take();
                            if used != Usage::default() {
                                spent.isolated = std::mem::take(&mut spent.isolated) + used;
                                let limit = options.budget;
                                let limit = limit.filter(|limit| {
                                    spending().total >= *limit || over.load(Ordering::SeqCst)
                                });
                                helper_error = helper_error.take().or(limit.map(exceeded));
                            }
                            if let Some(error) = helper_error.take() {
                                reached = partial.take().map(|mut reply| {
                                    reply.content.clear();
                                    let limit = options.budget.expect("budget failure");
                                    (
                                        reply,
                                        added.to_vec(),
                                        denials.to_vec(),
                                        Ending::Budget(limit),
                                    )
                                });
                                return Err(TurnError::Invalid(error));
                            }
                            if options.max_turns == Some(rounds.get()) {
                                // The tool loop has appended its completed exchanges to the
                                // original messages. Keep those exchanges in the Session even
                                // though sending stops.
                                let count = rounds.get();
                                reached = partial.take().map(|reply| {
                                    (
                                        reply,
                                        added.to_vec(),
                                        denials.to_vec(),
                                        Ending::MaxTurns(count),
                                    )
                                });
                                return Err(TurnError::Invalid(format!(
                                    "Error: Reached max turns ({count})"
                                )));
                            }
                            if structured
                                .as_ref()
                                .is_some_and(|turn| turn.outcome().is_some())
                            {
                                reached = partial.take().map(|reply| {
                                    (
                                        reply,
                                        added.to_vec(),
                                        denials.to_vec(),
                                        Ending::StructuredOutput,
                                    )
                                });
                                return Err(TurnError::Invalid("structured output".into()));
                            }
                            if let Some(reminder) = spending().reminder() {
                                let context = Arc::make_mut(&mut outgoing.request.context);
                                context.reminders.truncate(reminders);
                                context.reminders.push(reminder);
                            }
                            let mut compacted_wire = None;
                            let mut boundary = None;
                            if sent_main {
                                let reported = worker_log
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .context_anchor;
                                let started = Instant::now();
                                let compaction = outgoing.round_compaction(
                                    &compact_settings,
                                    wire,
                                    reported,
                                    summary_path.as_deref(),
                                    &ended,
                                    || {
                                        if !requested.swap(true, Ordering::Relaxed) {
                                            let _ = send.send(Event::Requesting);
                                        }
                                        let _ = send.send(Event::CompactionStarted);
                                    },
                                );
                                if let Some(Err(error)) = &compaction {
                                    let _ = send.send(Event::CompactionFinished(Err(
                                        crate::domain::turn::failure::reason(error).into_owned(),
                                    )));
                                }
                                if let Some(Ok((summary, reply))) = compaction {
                                    let exhausted = spending().charge(
                                        outgoing.recipient(),
                                        &reply.model,
                                        &reply.usage,
                                    )?;
                                    spent.isolated =
                                        std::mem::take(&mut spent.isolated) + reply.usage;
                                    if let Some(limit) = exhausted {
                                        reached = partial.take().map(|mut previous| {
                                            previous.content.clear();
                                            (
                                                previous,
                                                added.to_vec(),
                                                denials.to_vec(),
                                                Ending::Budget(limit),
                                            )
                                        });
                                        return Err(TurnError::Invalid(exceeded(limit)));
                                    }
                                    if let Some(summary) = summary {
                                        let metadata = CompactionMetadata::new(
                                            wire,
                                            reported,
                                            &summary,
                                            true,
                                            started.elapsed(),
                                            0,
                                        );
                                        save_compaction(summary.clone(), metadata)?;
                                        let mut record = journal.as_ref().map_or_else(
                                            || CompactionBoundary::new(metadata, None),
                                            |journal| lock(journal).compaction_boundary(metadata),
                                        );
                                        record.summary = Some(summary.clone());
                                        record.reply = journal::shown_reply(wire).cloned();
                                        let _ = send.send(Event::CompactionFinished(Ok(record)));
                                        outgoing.reset_after_compaction();
                                        let mut next = wire.to_vec();
                                        journal::compact(&mut next, summary.clone());
                                        compacted_wire = Some(next);
                                        boundary = Some(Message::Summary(summary));
                                    } else {
                                        let _ = send.send(Event::CompactionFinished(Err(
                                            "No usable summary returned.".into(),
                                        )));
                                    }
                                }
                            }
                            // The comparator asks for the batch's summary right after the
                            // batch, before the next request, and a failed or empty answer
                            // tells nothing (chunk-7pst6nva.js, emitToolUseSummaries).
                            let batch = options
                                .tool_use_summaries
                                .then(|| summary::last_batch(added))
                                .flatten();
                            // The first request after a Stop hook's block has no batch yet.
                            let place = batch.as_ref().map(|batch| (batch.at, batch.ids.clone()));
                            let told = std::mem::replace(&mut summarized, place);
                            let summary = batch.filter(|_| summarized != told).and_then(|batch| {
                                let helper =
                                    outgoing.helper_for("tool-use-summary", &batch.prompt)?;
                                let reply = helper.send(&ended).ok()?;
                                let _ = spending().charge(
                                    helper.recipient(),
                                    &reply.model,
                                    &reply.usage,
                                );
                                let summary = reply.text.trim();
                                (!summary.is_empty()).then(|| Event::ToolUseSummary {
                                    summary: summary.to_owned(),
                                    ids: batch.ids,
                                    model: ModelRef {
                                        provider: helper.recipient().to_owned(),
                                        id: reply.model,
                                    },
                                    usage: Box::new(reply.usage),
                                })
                            });
                            sent_main = true;
                            let reply = conversation(
                                &mut outgoing,
                                compacted_wire.as_deref().unwrap_or(wire),
                                ends,
                            )
                            .inspect(|reply| {
                                let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
                                if !log.closed && goes_on(reply) {
                                    log.completed.push(ReplyUsage::from(reply));
                                }
                            });
                            let reply = reply?;
                            launching(&outgoing);
                            *lock(&counter) = outgoing.result_counter();
                            if let Some(event) = summary {
                                let _ = send.send(event);
                            }
                            rounds.set(rounds.get() + 1);
                            let charged = spending().charge(
                                outgoing.answering(),
                                &reply.model,
                                &reply.usage,
                            )?;
                            if let Some(limit) = charged {
                                // Keep the reply's blocks, but never run or record a tool result
                                // for an exhausted round (fixtures/print/max-budget-usd.json).
                                let mut reply = reply;
                                if let Some(why) = reply.unfinished() {
                                    reply.content = why.kept(reply.content);
                                }
                                let reply = match partial.take() {
                                    Some(previous) => previous.followed_by(reply),
                                    None => reply,
                                };
                                let kept = added.iter().cloned().chain(boundary).collect();
                                reached =
                                    Some((reply, kept, denials.to_vec(), Ending::Budget(limit)));
                                return Err(TurnError::Invalid(exceeded(limit)));
                            }
                            // Keep the usage and timing of the tool rounds only while a limit can
                            // stop the Turn.
                            if bounded && goes_on(&reply) {
                                let mut partial = partial.borrow_mut();
                                *partial = Some(match partial.take() {
                                    Some(previous) => {
                                        before_last.replace(previous.usage.clone());
                                        previous.followed_by(reply.clone())
                                    }
                                    None => reply.clone(),
                                });
                            }
                            Ok(reply)
                        }
                        TurnRequest::Isolated(request, agent, apart) => {
                            if let Some(error) = &helper_error {
                                return Err(TurnError::Invalid(error.clone()));
                            }
                            let own = agent.is_some_and(AgentTurn::converses);
                            let reply = outgoing.isolated(
                                request,
                                agent,
                                &mut |part| {
                                    if metered && matches!(part, Part::FollowUp(_)) {
                                        helper_error = Some(pricing::UNMETERED_FOLLOW_UP.into());
                                        ended.set();
                                    } else if own && !apart {
                                        let _ = send.send(Event::AgentPart(part));
                                    }
                                },
                                &ended,
                            );
                            // A sub-agent launched in the background spends for the Session,
                            // not for the Turn that launched it
                            // (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the
                            // plugin's agent: 24 input tokens in the Turn's usage, 48 in the
                            // run's).
                            let used = match apart {
                                true => &mut spent.apart,
                                false => &mut spent.isolated,
                            };
                            let reply = match reply {
                                Ok(reply) => reply,
                                Err(error) => {
                                    if let TurnError::Dropped { usage, .. }
                                    | TurnError::Stalled { usage, .. }
                                    | TurnError::StreamStopped {
                                        partial: Some(usage),
                                        ..
                                    } = &error
                                    {
                                        *used = std::mem::take(used) + usage.as_ref().clone();
                                    }
                                    return Err(error);
                                }
                            };
                            *used = std::mem::take(used) + reply.usage.clone();
                            if own && !apart {
                                let _ = send.send(Event::AgentReply(
                                    reply.text.clone(),
                                    reply.content.clone(),
                                ));
                            }
                            let answering = outgoing.answering_for(agent);
                            let charged = spending().charge(&answering, &reply.model, &reply.usage);
                            let error = match charged {
                                Ok(None) => return Ok(reply),
                                Ok(Some(limit)) => exceeded(limit),
                                Err(error) => turn::failure::reason(&error).into_owned(),
                            };
                            helper_error = Some(error.clone());
                            Err(TurnError::Invalid(error))
                        }
                        TurnRequest::WebFetch(prompt) => {
                            let helper = outgoing.helper(prompt).ok_or_else(|| {
                                TurnError::Invalid("No active Model for the web tool.".into())
                            })?;
                            if let Some(error) = &helper_error {
                                return Err(TurnError::Invalid(error.to_owned()));
                            }
                            let unpriced = {
                                let spending = spending();
                                spending.limit.is_some()
                                    && spending
                                        .cost(helper.recipient(), &helper.model, &Usage::default())
                                        .is_none()
                            };
                            if unpriced {
                                return Err(TurnError::Invalid(pricing::UNPRICED_HELPER.into()));
                            }
                            let reply = helper.send(&ended)?;
                            let charged =
                                spending().charge(helper.recipient(), &reply.model, &reply.usage);
                            match charged {
                                Ok(Some(limit)) => helper_error = Some(exceeded(limit)),
                                Ok(None) => {}
                                Err(TurnError::Invalid(error)) => helper_error = Some(error),
                                Err(error) => return Err(error),
                            }
                            Ok(reply)
                        }
                    }
                },
                &mut |call, question| {
                    let (reply, answer) = mpsc::channel();
                    let event = match question {
                        tools::Inquiry::Permission(q) => Event::Ask(call.clone(), q.clone(), reply),
                        tools::Inquiry::Collect(items) => Event::Collect(items.to_vec(), reply),
                        tools::Inquiry::Plan(approval) => Event::Plan(approval.clone(), reply),
                    };
                    match asks.send(event) {
                        Ok(()) => {
                            #[cfg(any(test, feature = "testing"))]
                            stop.pause_step(tools::ToolStep::Question);
                            client_reply(answer, &stop).unwrap_or(Answer::Closed)
                        }
                        Err(_) => Answer::Closed,
                    }
                },
                &mut |step, meta| {
                    let _ = steps.send(match step {
                        Step::Running(id) => Event::Running(id.to_owned()),
                        Step::Answered(call, result, report) => Event::Answered {
                            id: result.tool_use_id.clone(),
                            hook: matches!(meta, Meta::Blocked),
                            report: report.clone(),
                            failed: result.outcome == Outcome::Ran(Some(true)),
                            called: Box::new(Called {
                                call: call.clone(),
                                result: result.clone(),
                                meta,
                            }),
                        },
                        Step::Loaded(id, files) => Event::Loaded(id.to_owned(), files.to_vec()),
                        Step::Reported(report) => Event::Reported(report.clone()),
                        Step::AgentStarted(started) => Event::AgentStarted(started.clone()),
                        Step::AgentAnswered(call, result, report) => Event::AgentAnswered(
                            Box::new(Called {
                                call: call.clone(),
                                result: result.clone(),
                                meta,
                            }),
                            report.clone(),
                        ),
                        Step::Stopped(stopped) => Event::Stopped(stopped.clone()),
                        // Only under print mode's entrypoint: the shell takes up no end within a
                        // Turn and tells no start.
                        Step::Began(began) => Event::Began(began.clone()),
                        Step::Ended(ended) => Event::Ended(ended.clone()),
                        Step::Delegated(task) => Event::Delegated(task.clone()),
                        Step::Progress(progress) => Event::Progress(progress.clone()),
                        Step::AgentPart(part) => Event::AgentPart(part.clone()),
                        Step::AgentReply(text, content) => {
                            Event::AgentReply(text.to_owned(), content.to_vec())
                        }
                        Step::Messaged(text) => Event::AgentMessage(text.to_owned()),
                        Step::AgentSpent(used) => {
                            waited.replace_with(|before| std::mem::take(before) + used.clone());
                            return;
                        }
                        Step::GoingOn(why, model) => Event::GoingOn(why, model.to_owned()),
                        Step::TakePrompts(prompts) => {
                            let (reply, waiting) = mpsc::channel();
                            if steps.send(Event::TakePrompts(reply)).is_ok() {
                                #[cfg(any(test, feature = "testing"))]
                                stop.pause_step(tools::ToolStep::Handoff);
                                *prompts = client_reply(waiting, &stop)
                                    .unwrap_or_else(|| Err("Turn replaced".into()));
                            } else {
                                *prompts = Err("Turn replaced".into());
                            }
                            return;
                        }
                    });
                },
                &stop,
                &mut record,
                hooks.as_ref(),
                submitted.is_some() || resumed,
                (environment.stop_block_cap)(),
                &mut notice,
                &limits,
                (&send, &hooks_stop),
            );
            spent.isolated = std::mem::take(&mut spent.isolated) + waited.take();
            if let Some(prior) = prior.filter(|_| stop.is_cancelled() || stop.stopped()) {
                for id in actions.monitor_ids() {
                    if !prior.contains(&id) {
                        actions.stop_shell(&id);
                    }
                }
            }
            let turn = match outcome {
                Ok((turn, end)) => {
                    let end = end.unwrap_or(match turn.stopped {
                        true => Ending::Interrupted,
                        false => Ending::Completed(skill_bodies.get()),
                    });
                    // A budget that ran out in a sub-agent or a helper ends the Turn as one that
                    // ran out in the Turn does.
                    let exhausted = options
                        .budget
                        .filter(|&limit| helper_error.as_deref() == Some(&exceeded(limit)));
                    spent.ending = match exhausted {
                        Some(limit) if end != Ending::Interrupted => Ending::Budget(limit),
                        _ => end,
                    };
                    Ok(turn)
                }
                Err((error, earlier)) => match reached.take() {
                    None => Err(error),
                    Some((reply, added, denials, end)) => {
                        let mut kept = earlier;
                        kept.extend(added);
                        let blocks = Message::AssistantBlocks(reply.content.clone());
                        let recorded = match end {
                            Ending::Budget(_) if !reply.content.is_empty() => record(
                                &blocks,
                                Some(tools::RecordDetail::Message(MessageDetail::Reply(
                                    reply.usage.context(),
                                ))),
                            )
                            .map(|()| kept.push(blocks)),
                            _ => Ok(()),
                        };
                        spent.ending = end;
                        if end == Ending::StructuredOutput {
                            spent.structured = structured.as_ref().and_then(|turn| {
                                turn.outcome()
                                    .map(|outcome| outcome.reporting(before_last.take()))
                            });
                        }
                        recorded
                            .map_err(|why| {
                                TurnError::Failed(format!(
                                    "the Session could not be recorded: {why}"
                                ))
                            })
                            .map(|()| tools::Turn {
                                reply,
                                messages: kept,
                                denials,
                                stopped: false,
                                plan_rejected: false,
                                unfinished: None,
                            })
                    }
                },
            };
            let turn = turn.map(|mut turn| {
                if !notes.is_empty() {
                    notes.append(&mut turn.messages);
                    turn.messages = notes;
                }
                Some(turn)
            });
            answered = outgoing.answered_by();
            actions.observed_turn_ends(match (&spent.ending, &turn) {
                (_, Ok(Some(turn))) if turn.stopped => "aborted_tools",
                _ if stop.is_cancelled() || stop.stopped() => "aborted_streaming",
                (Ending::MaxTurns(_), _) => "max_turns",
                (Ending::Unfinished(_), _) => "model_error",
                (_, Ok(_)) => "completed",
                (_, Err(_)) => "model_error",
            });
            if turn
                .as_ref()
                .is_ok_and(|t| t.as_ref().is_some_and(|t| !t.stopped))
                && actions.agents.has_launches()
            {
                launch = Some(Arc::new(outgoing));
            }
            #[cfg(any(test, feature = "testing"))]
            stop.pause_step(tools::ToolStep::End);
            turn
        }
    };
    (environment.turn_end)(turn);
    stop.finished();
    drop(journal);
    finished.store(true, Ordering::SeqCst);
    let _ = send.send(Event::End {
        launch,
        result: outcome,
        request_failed,
        spent: Box::new(spent),
        model: answered,
    });
}

/// What a limit that the Turn reached keeps: the reply so far, the messages and denials the
/// Turn added, and the end.
type Reached = (Reply, Vec<Message>, Vec<ToolUse>, Ending);

/// What a request answers that reached the Turn's budget `limit`.
fn exceeded(limit: Usd) -> String {
    format!("Error: Exceeded USD budget ({limit})")
}

/// Whether the requests on `outgoing` spend from a `budget`: an automatic follow-up of theirs,
/// which reports no usage, is then refused.
fn metered(outgoing: &Outgoing, budget: Option<Usd>) -> bool {
    budget.is_some() && (outgoing.is_combo() || outgoing.recipient() != "opencode-free")
}

/// Whether a Turn can send another request after `reply`: its calls' results, or the note about
/// a reply that stopped before it was finished.
fn goes_on(reply: &Reply) -> bool {
    reply.stop_reason.as_deref() == Some("tool_use") || reply.unfinished().is_some()
}

/// The Session's running total and the Turn's budget, behind their lock for one charge.
fn spend(spending: &Mutex<Spending>) -> MutexGuard<'_, Spending> {
    spending.lock().unwrap_or_else(|p| p.into_inner())
}

/// Sends `messages` on `outgoing` as the Turn driver sends print mode's first request, with
/// the `fallback` Model.
#[cfg(feature = "testing")]
pub fn dispatch_for_test(
    outgoing: &mut Outgoing,
    messages: &[Message],
    fallback: Option<&str>,
    event: &mut dyn FnMut(Part),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let fallback = fallback.map(str::to_owned);
    dispatch(
        outgoing,
        messages,
        fallback,
        &mut |_| {},
        event,
        &mut |_| {},
        interrupt,
    )
}

/// Sends `messages` on `outgoing`, as a Turn's request of the conversation goes. Only the first
/// request can change Models, and only before any response content (ADR 0034): with `fallback`, a
/// request that fails as an overloaded Model fails before any content, and that `interrupt` did
/// not stop, goes once more, to the same Provider with the same account and the `fallback`
/// Model, which `fell_back` is told. Its deltas and parts reach the client as usual.
fn dispatch(
    outgoing: &mut Outgoing,
    messages: &[Message],
    fallback: Option<String>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Part),
    fell_back: &mut dyn FnMut(&str),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let Some(model) = fallback else {
        return outgoing.continue_with(messages, delta, event, interrupt);
    };
    let started = Cell::new(false);
    let result = outgoing.continue_with(
        messages,
        &mut |part| {
            // A refusal notice names an account the Combo passed over, not arrived content.
            if !matches!(
                part,
                Delta::Retry(_) | Delta::Resent | Delta::AccountRefused(_)
            ) {
                started.set(true);
            }
            delta(part);
        },
        &mut |part| {
            if !matches!(part, Part::Retry(_)) {
                started.set(true);
            }
            event(part);
        },
        interrupt,
    );
    if !started.get() && !interrupt.is_set() && matches!(result, Err(TurnError::Overloaded(_))) {
        fell_back(&model);
        outgoing.request.model = model;
        return outgoing.continue_with(messages, delta, event, interrupt);
    }
    result
}

/// What the Stop hooks' loop needs of the Turn's limits: the turn limit, whether any limit can
/// stop the Turn, the requests of the conversation sent so far, and the reply of the tool rounds
/// so far while a limit can stop the Turn.
struct Limits<'a> {
    max_turns: Option<usize>,
    bounded: bool,
    rounds: &'a Cell<usize>,
    partial: &'a RefCell<Option<Reply>>,
    /// The attempts of the Turn's structured output, when the Session offers StructuredOutput.
    structured: Option<&'a structured_output::Turn>,
}

/// How often a Turn waiting for an answer looks whether it was interrupted.
const ANSWER_POLL: Duration = Duration::from_millis(50);

/// A client may keep the answer channel open after interrupting the Turn.
fn client_reply<T>(answer: Receiver<T>, stop: &Cancel) -> Option<T> {
    loop {
        match answer.recv_timeout(ANSWER_POLL) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Timeout) if !stop.is_cancelled() => {}
            Err(_) => return None,
        }
    }
}

/// The Turn's tool rounds and its Stop hooks. Only a user Turn runs Stop. As in print mode, a
/// block adds the reminder to the journal and continues with the same prompt ID and accumulated
/// usage, until `cap` consecutive blocks, or until the turn limit of `limits` is reached, which
/// ends the Turn with that end. A failure comes with the messages the blocks added before it. The
/// tool hooks and the Stop hooks run until `hooks_stop` stops them.
#[allow(clippy::too_many_arguments)]
fn tool_rounds<E: Effects>(
    actions: &mut Actions<E>,
    messages: &mut Vec<Message>,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, tools::Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    cancel: &Cancel,
    record: &mut tools::RecordMessage<'_>,
    hooks: Option<&TurnHooks>,
    submitted: bool,
    cap: i64,
    notice: &mut dyn FnMut(String),
    limits: &Limits<'_>,
    (events, hooks_stop): (&Sender<Event>, &Interrupt),
) -> Result<(tools::Turn, Option<Ending>), (TurnError, Vec<Message>)> {
    let prompted = messages.len();
    let mut blocked = hooks::StopBlocks::default();
    let mut total: Option<Reply> = None;
    let mut denials = Vec::new();
    // Drop launches from an unfinished Turn only once, before any Stop continuations.
    actions.agents.discard_launches();
    let mut ending = None;
    let mut refused = 0;
    loop {
        let mut gone_on = 0;
        let turn = tools::run_with_hooks(
            actions,
            messages,
            send,
            ask,
            &mut |step, meta| {
                gone_on += u64::from(matches!(step, Step::GoingOn(..)));
                observe(step, meta);
            },
            cancel,
            record,
            &mut |call, mode, child| {
                let mut verdict = hooks?.before(call, mode, child, hooks_stop, notice)?;
                if verdict.after.is_some() {
                    let (events, tool) = (events.clone(), call.name.clone());
                    verdict.post_progress = Some(Box::new(move |event, progress| {
                        let progress = HookProgress::after(event, &tool, &progress);
                        let _ = events.send(Event::Hook(progress));
                    }));
                }
                Some(verdict)
            },
            &mut refused,
        );
        let mut turn = match turn {
            Ok(turn) => turn,
            Err(error) => return Err((error, messages.split_off(prompted))),
        };
        // A reply the Turn went on from is no tool round: it leaves the blocks consecutive
        // (fixtures/print/unfinished-reply.json, stop-text-tooluse).
        let tool_round = turn.reply.requests > 1 + gone_on;
        if let Some(previous) = total.take() {
            turn.reply = previous.followed_by(turn.reply);
        }
        // As after a failed request, no reminder and no Stop hook follows.
        if let Some(why) = turn.unfinished {
            messages.extend(turn.messages);
            turn.messages = messages.split_off(prompted);
            denials.append(&mut turn.denials);
            turn.denials = denials;
            return Ok((turn, Some(Ending::Unfinished(why))));
        }
        // A Turn that ends with text before its structured output is reminded once to give it,
        // and goes on (fixtures/print/json-schema-structured-output.json, facts.textReply).
        let remind = !turn.stopped
            && !cancel.stopped()
            && limits
                .structured
                .is_some_and(structured_output::Turn::remind);
        if remind {
            let _ = events.send(Event::Reminded(structured_output::REMINDER.into()));
            let reminder =
                Message::UserBlocks(vec![Content::Text(structured_output::REMINDER.into())]);
            if let Err(why) = record(&reminder, None) {
                let why = TurnError::Failed(format!("the Session could not be recorded: {why}"));
                return Err((why, messages.split_off(prompted)));
            }
            turn.messages.push(reminder);
            if limits.max_turns != Some(limits.rounds.get()) {
                *limits.partial.borrow_mut() = Some(turn.reply.clone());
                messages.extend(turn.messages);
                denials.extend(turn.denials);
                total = Some(turn.reply);
                continue;
            }
            ending = Some(Ending::MaxTurns(limits.rounds.get()));
            messages.extend(turn.messages);
            turn.messages = messages.split_off(prompted);
            denials.append(&mut turn.denials);
            turn.denials = denials;
            return Ok((turn, ending));
        }
        let active = blocked.active();
        let (blocks, failed) = match hooks {
            Some(hooks) if submitted && !turn.stopped && !cancel.stopped() => {
                // No request is out: an end that came since the last one is taken up here, so
                // that the hooks are told only of what still runs.
                actions.take_up_ends();
                for ended in actions.ended_now() {
                    let _ = events.send(Event::Ended(ended));
                }
                hooks.stop(
                    actions.mode(),
                    active,
                    &turn.reply.text,
                    &actions.shells().cloned().collect::<Vec<_>>(),
                    hooks_stop,
                    notice,
                )
            }
            _ => (Vec::new(), false),
        };
        for block in &blocks {
            let _ = events.send(Event::StopBlock(hooks::stop_feedback(block)));
        }
        // Told only of a Stop run that no block of the Turn started (chunk-7pst6nva.js, S_).
        if failed && !active {
            let _ = events.send(Event::StopHookError);
        }
        if !blocks.is_empty() {
            let reminder = hooks::stop_reminder(&blocks);
            if let Err(why) = record(&reminder, None) {
                let why = TurnError::Failed(format!("the Session could not be recorded: {why}"));
                return Err((why, messages.split_off(prompted)));
            }
            turn.messages.push(reminder);
            if limits.max_turns == Some(limits.rounds.get()) {
                ending = Some(Ending::MaxTurns(limits.rounds.get()));
            } else if let Some(warning) = blocked.blocked(tool_round, cap) {
                let _ = events.send(Event::StopCapped(warning));
            } else {
                if limits.bounded {
                    *limits.partial.borrow_mut() = Some(turn.reply.clone());
                }
                messages.extend(turn.messages);
                denials.extend(turn.denials);
                total = Some(turn.reply);
                continue;
            }
        }
        if blocked.active() || ending.is_some() {
            messages.extend(turn.messages);
            turn.messages = messages.split_off(prompted);
            denials.append(&mut turn.denials);
            turn.denials = denials;
        }
        return Ok((turn, ending));
    }
}

/// A Session's Turn driver: the owner thread that starts every Turn of the Session, one after
/// another, and what the client reaches of the Turn that runs. The client submits a Turn with its
/// pinned `Outgoing` and reads that Turn's events from the channel [`Handle::submit_prompt`] gives;
/// each question carries its own reply channel. The client interrupts the running Turn through
/// the handle or through an [`InterruptToken`] taken from it. A Turn the client interrupts
/// finishes on a thread of its own: the owner thread's role passes to a new thread, which starts
/// the next Turn at once (D53). Dropping the handle ends the owner thread once the running Turn
/// stops; no Turn queued behind it runs.
pub struct Handle<E: Effects> {
    pub(super) actions: Option<SharedActions<E>>,
    pub(super) journal: Option<SharedRecorder>,
    turns: Option<Sender<Queued<E>>>,
    owner: Arc<Owner<E>>,
    shared: Arc<Mutex<Shared>>,
}

/// What every owner thread of a Session shares: the queue of submitted Turns, which only the
/// owner thread of the moment reads, what the Turns reach outside the engine, and whether the
/// client dropped its handle.
struct Owner<E: Effects> {
    queue: Mutex<Receiver<Queued<E>>>,
    environment: Environment,
    closed: AtomicBool,
    session: Arc<SessionState>,
}

/// Where a submitted Turn is: waiting in the queue, started on the owner thread, interrupted by
/// the client, or ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Queued,
    Running,
    Interrupted,
    Ended,
}

/// A Turn waiting for the owner thread, with what it stops by and where it reports.
struct Queued<E: Effects> {
    turn: Turn<E>,
    interrupt: Interrupt,
    cancel: Cancel,
    events: Sender<Event>,
    ready: Sender<Result<(), PromptFailure>>,
    phase: Arc<Mutex<Phase>>,
    ended: Arc<AtomicBool>,
}

thread_local! {
    static IN_TURN: Cell<bool> = const { Cell::new(false) };
}

/// Whether the caller is running a Turn whose failure the client sees on its event channel.
pub fn on_turn_worker() -> bool {
    IN_TURN.get()
}

impl<E: Effects> Queued<E> {
    /// Runs the Turn on the calling thread until it ends, in `session`.
    fn run(self, environment: &Environment, session: &SessionState) {
        let Queued {
            turn,
            interrupt,
            cancel,
            events,
            ready,
            ended,
            ..
        } = self;
        IN_TURN.set(true);
        run(
            turn,
            interrupt,
            cancel,
            environment,
            events,
            ready,
            session,
            &ended,
        );
        IN_TURN.set(false);
    }
}

/// The owner thread of the moment: it takes each submitted Turn in order and runs it, until the
/// client drops its handle or interrupts the Turn it runs. Then the interrupted Turn finishes
/// here, and the thread the interrupt started takes the next Turn.
fn own<E: Effects + Send + 'static>(owner: Arc<Owner<E>>) {
    loop {
        let queued = {
            let queue = owner.queue.lock().unwrap_or_else(|p| p.into_inner());
            match queue.recv() {
                Ok(queued) => queued,
                Err(_) => return,
            }
        };
        if owner.closed.load(Ordering::SeqCst) {
            return;
        }
        let phase = queued.phase.clone();
        {
            let mut phase = lock(&phase);
            if *phase == Phase::Interrupted {
                // Withdrawn before it started: it finishes apart, as any interrupted Turn.
                drop(phase);
                let (environment, session) = (owner.environment, owner.session.clone());
                std::thread::spawn(move || queued.run(&environment, &session));
                continue;
            }
            *phase = Phase::Running;
        }
        queued.run(&owner.environment, &owner.session);
        let mut phase = lock(&phase);
        let interrupted = *phase == Phase::Interrupted;
        *phase = Phase::Ended;
        if interrupted {
            return;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|p| p.into_inner())
}

/// The client's controls follow the same order as the owner thread's queue.
#[derive(Default)]
struct Shared {
    turns: VecDeque<Current>,
    interrupted: Vec<Arc<AtomicBool>>,
}

impl Shared {
    /// Keep the final Turn available until the client submits another. A pending interrupt
    /// still needs its own prompt confirmation even if the Turn has already ended.
    fn current(&mut self) -> Option<&mut Current> {
        while self.turns.len() > 1 {
            let first = &self.turns[0];
            if first.signalled || !first.ended.load(Ordering::SeqCst) {
                break;
            }
            self.turns.pop_front();
        }
        self.turns.front_mut()
    }
}

/// Waiting on the client's thread must leave the same answer for an interrupt token.
enum Confirmation {
    Waiting(Receiver<Result<(), PromptFailure>>),
    Received(Result<(), PromptFailure>),
}

impl Confirmation {
    fn result(&mut self, wait: bool) -> Option<Result<(), PromptFailure>> {
        let answer = match self {
            Self::Received(answer) => return Some(answer.clone()),
            Self::Waiting(first) if wait => first.recv().ok(),
            Self::Waiting(first) => match first.try_recv() {
                Ok(answer) => Some(answer),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => None,
            },
        }
        .unwrap_or_else(|| Err(PromptFailure::Journal("Turn ended before recording".into())));
        *self = Self::Received(answer.clone());
        Some(answer)
    }
}

/// A submitted Turn: what stops it, its worker log, the confirmation of its
/// prompt's record while it is awaited, whether hooks may still block the prompt before that,
/// whether it was signalled, where it is, whether it has ended, and how a new owner thread takes
/// the Session's next Turns once it is interrupted.
struct Current {
    interrupt: Interrupt,
    cancel: Cancel,
    log: Arc<Mutex<TurnLog>>,
    first: Option<Arc<Mutex<Confirmation>>>,
    hooked: bool,
    signalled: bool,
    phase: Arc<Mutex<Phase>>,
    ended: Arc<AtomicBool>,
    take_over: Arc<dyn Fn() + Send + Sync>,
}

/// A submitted Turn as the client sees it: its events, in order, and what stops it, which the
/// client may hand to its tool rows.
pub struct Submitted {
    pub events: Receiver<Event>,
    pub interrupt: Interrupt,
    pub cancel: Cancel,
}

/// What an interrupt gives back.
#[derive(Debug, PartialEq, Eq)]
pub enum Interrupted {
    /// No Turn was running.
    Idle,
    /// The prompt's record is not confirmed yet: the Turn is still stopping, and the client asks
    /// again.
    Stopping,
    /// The prompt was blocked or could not be recorded.
    Failed(PromptFailure),
    /// The Turn stopped: the messages it saved, which the client records as the interruption.
    Saved(Vec<Message>),
}

impl<E: Effects + Send + 'static> Handle<E> {
    /// Starts the owner thread of a Session, whose Turns reach outside the engine through
    /// `environment`.
    pub fn new(environment: Environment) -> Self {
        let (turns, queue) = mpsc::channel::<Queued<E>>();
        let owner = Arc::new(Owner {
            queue: Mutex::new(queue),
            environment,
            closed: AtomicBool::new(false),
            session: Arc::default(),
        });
        let first = owner.clone();
        std::thread::spawn(move || own(first));
        Self {
            actions: None,
            journal: None,
            turns: Some(turns),
            owner,
            shared: Arc::default(),
        }
    }

    /// A test client can build a conversation without going through Session assembly.
    #[cfg(feature = "testing")]
    pub fn set_test_actions(&mut self, actions: SharedActions<E>) {
        self.actions = Some(actions);
    }

    /// Queue a prompt or notification with the Session's current Actions and journal. The owner
    /// starts it once the previous Turn ends or is interrupted. The returned channel carries its
    /// events. A client can supply its own interrupt through [`Submission::interrupt`].
    pub fn submit_prompt(&mut self, input: Submission) -> Submitted {
        self.submit(Turn {
            input,
            actions: self.actions.clone(),
            journal: self.journal.clone(),
        })
    }

    fn submit(&mut self, turn: Turn<E>) -> Submitted {
        let (events, received) = mpsc::channel();
        let (ready, first) = mpsc::channel();
        let interrupt = turn.input.interrupt.clone().unwrap_or_default();
        let cancel = Cancel::with_interrupt(interrupt.clone());
        let phase = Arc::new(Mutex::new(Phase::Queued));
        let ended = Arc::new(AtomicBool::new(false));
        let owner = self.owner.clone();
        let current = Current {
            interrupt: interrupt.clone(),
            cancel: cancel.clone(),
            log: turn.input.log.clone(),
            first: turn
                .confirms_record()
                .then(|| Arc::new(Mutex::new(Confirmation::Waiting(first)))),
            hooked: turn.submitted().is_some()
                && !turn.input.prompt_hooks_ran
                && (turn.input.hooks.as_ref()).is_some_and(TurnHooks::judges_prompts),
            signalled: false,
            phase: phase.clone(),
            ended: ended.clone(),
            take_over: Arc::new(move || {
                let owner = owner.clone();
                std::thread::spawn(move || own(owner));
            }),
        };
        {
            let mut shared = self.lock();
            shared.turns.push_back(current);
            shared.current();
        }
        let queued = Queued {
            turn,
            interrupt: interrupt.clone(),
            cancel: cancel.clone(),
            events,
            ready,
            phase,
            ended,
        };
        if let Some(turns) = &self.turns {
            let _ = turns.send(queued);
        }
        Submitted {
            events: received,
            interrupt,
            cancel,
        }
    }

    /// The worker log of the current Turn, while it is not interrupted.
    pub fn log(&self) -> Option<Arc<Mutex<TurnLog>>> {
        self.lock().current().map(|turn| turn.log.clone())
    }

    /// Waits until the current prompt is recorded, or says why it was not.
    pub fn recorded(&mut self) -> Result<(), PromptFailure> {
        let first = self.lock().current().and_then(|turn| turn.first.clone());
        match first {
            Some(first) => lock(&first).result(true).expect("waited for the record"),
            None => Ok(()),
        }
    }

    /// Whether the current prompt's hooks still look at it, so that it is neither recorded nor
    /// refused.
    pub fn prompt_in_hooks(&self) -> bool {
        let mut shared = self.lock();
        let first = shared
            .current()
            .filter(|turn| turn.hooked)
            .and_then(|turn| turn.first.as_ref());
        first.is_some_and(|first| lock(first).result(false).is_none())
    }

    /// Another process goes on with the Session: a prompt whose hooks an interrupt stops from now
    /// on is not recorded, as that process would send it with nothing having judged it.
    pub fn handed_over(&self) {
        self.owner.session.handed_over.store(true, Ordering::SeqCst);
    }

    /// Adds to each Turn what `switches` ask of the Model: the `ultracode` setting's standing
    /// instruction and what the keyword in a prompt the user typed asks for.
    pub fn orchestrate(&self, switches: Switches) {
        let _ = self.owner.session.orchestration.set(switches);
    }

    /// Prices the Session's replies with the user's `modelPricing` table, `prices`, which the
    /// client reads from the user's settings; the running total stays.
    pub fn price_with(&self, prices: serde_json::Value) {
        let mut spending = spend(&self.owner.session.spending);
        let total = spending.total;
        *spending = Spending::new(prices, None);
        spending.total = total;
    }

    /// Charges a request the client sent itself, such as print mode's automatic compaction
    /// before its prompt, to the Session's running total: `usage` of `model` on `provider`,
    /// under `budget`. Gives the budget when the total has reached it, as a Turn's charge does.
    pub fn charge(
        &self,
        provider: &str,
        model: &str,
        usage: &Usage,
        budget: Option<Usd>,
    ) -> Result<Option<Usd>, TurnError> {
        let mut spending = spend(&self.owner.session.spending);
        spending.limit = budget;
        spending.charge(provider, model, usage)
    }

    /// Starts each background sub-agent of the Session's main conversation at the Agent call
    /// that launches it, beside the Turn and the other sub-agents, on Actions of its own on
    /// `effects` (print mode): it sends on the Provider, account and Model that answer the Turn
    /// then, and its end arrives for the Session's Actions to take up between their own steps,
    /// while a Turn runs or while the client waits ([`Actions::notification`]).
    pub fn start_agents_at_launch(
        &self,
        effects: impl Fn() -> E + Send + Sync + 'static,
        arrived: fn(),
    ) {
        let Some(actions) = &self.actions else {
            return;
        };
        let mut actions = lock(actions);
        let arrival = actions.arrival();
        // A sub-agent's own background sub-agents start the same way, and the main
        // conversation's Actions take each over (subagent-limits-print.json, nested-bg).
        let nesting = launcher::Nesting {
            effects: Arc::new(effects),
            main: Some((arrival.clone(), arrived)),
            resumed: None,
            keep: None,
            ask: None,
            asker: None,
        };
        let starting = launcher::Starting {
            session: self.owner.session.clone(),
            arrival,
            arrived,
            launching: None,
            adopt: false,
            nesting,
        };
        actions.start_agents_with(launcher::start::<E>, Box::new(starting));
    }

    /// Keeps the run of each sub-agent of the Session as `keep` makes it, for its task and what
    /// answers the Turn when it starts (print mode, whose sub-agents its Client does not launch).
    pub fn keep_agents(&self, keep: launcher::Keep) {
        let Some(actions) = &self.actions else {
            return;
        };
        let session = self.owner.session.clone();
        lock(actions).keep_agents(Arc::new(move |task| {
            let outgoing = lock(&session.launching).as_ref()?.outgoing.clone();
            keep(task, &outgoing)
        }));
    }

    /// Runs the observers of the Session's conversations, when its launch turned them on (F12
    /// R64), each delivery on Actions of its own on `effects`, on the Provider, account and Model
    /// that answered the Session's last Turn. A request of theirs that shows no progress for the
    /// sub-agents' stall time is given up, as theirs are. A Client that `shows` them keeps what
    /// each says and is asked its questions.
    pub fn start_observers(
        &self,
        effects: impl Fn() -> E + Send + Sync + 'static,
        shows: Option<launcher::ShowObservers>,
    ) {
        let Some(actions) = &self.actions else {
            return;
        };
        let mut actions = lock(actions);
        let deliver = launcher::observer_delivery(
            self.owner.session.clone(),
            Arc::new(effects),
            actions.agents.stall(),
            shows.map(Arc::new),
        );
        actions.observe_with(deliver);
    }

    /// Hands each background sub-agent of the Session's main conversation over on `to` at the
    /// Agent call that launches it, on Actions of its own on `effects`, with the `Outgoing` of the
    /// Provider, account and Model that answer the Turn then (the shell): its Client launches it
    /// at once, beside the Turn ([`Handle::launcher`]), and its end reaches the Actions under
    /// their lock once no Turn holds them. A launch while no Turn has run yet stays queued. Gives
    /// what a sub-agent's own launches need ([`launcher::Nesting`]) to hand over the runs that its
    /// messages start the same way.
    pub fn hand_over_agents_at_launch(
        &self,
        effects: impl Fn() -> E + Send + Sync + 'static,
        to: Sender<launcher::Handed<E>>,
    ) -> Option<launcher::Resuming<E>> {
        let mut actions = lock(self.actions.as_ref()?);
        let resuming = launcher::Resuming {
            main: actions.arrival(),
            to: to.clone(),
        };
        let handing = launcher::HandingOver {
            session: self.owner.session.clone(),
            effects: Arc::new(effects),
            to,
        };
        actions.start_agents_with(launcher::hand_over::<E>, Box::new(handing));
        Some(resuming)
    }

    /// Starts the agents of each workflow run of the Session's main conversation on the shared
    /// child runner, beside the main conversation, at most `limit` of a run's agents at once
    /// (F12 R66, tickets 44 and 53): each attempt runs on Actions of its own on `effects`,
    /// on the Provider, account and Model that answered the Session's last Turn. Each run's
    /// journal, agents' conversations and snapshot are written with `records`, without the
    /// credentials `mask` knows (ticket 47). Their questions go on `ask`; without one nobody
    /// answers them.
    pub fn start_workflow_agents(
        &self,
        effects: impl Fn() -> E + Send + Sync + 'static,
        limit: usize,
        records: Arc<dyn Records>,
        mask: CredentialMask,
        ask: Option<mpsc::Sender<launcher::Asked>>,
    ) {
        let Some(actions) = &self.actions else {
            return;
        };
        let session = self.owner.session.clone();
        let spawner = launcher::workflow_spawner(session, Arc::new(effects), ask);
        let session = self.owner.session.clone();
        let model = move || {
            let launching = lock(&session.launching);
            launching.as_ref().map(|turn| turn.outgoing.model().id)
        };
        let mut actions = lock(actions);
        actions.start_workflow_agents_with(spawner, limit);
        actions.keep_workflow_records(Keeping {
            records,
            mask,
            model: Arc::new(model),
        });
    }

    /// Starts each teammate the Session's main conversation spawns at its Agent call, on a
    /// thread of its own with Actions of its own on `effects`, on the Provider, account and Model
    /// that answer the running Turn (the shell; ADR 0093). Each question a teammate has goes on
    /// `ask`, and `keep` gives what the Client keeps of each one's conversation.
    pub fn start_teammates_at_launch(
        &self,
        effects: impl Fn() -> E + Send + Sync + 'static,
        keep: Box<launcher::KeepMate>,
        ask: mpsc::Sender<launcher::Asked>,
    ) {
        let Some(actions) = &self.actions else {
            return;
        };
        let mating = launcher::Mating {
            session: self.owner.session.clone(),
            effects: Arc::new(effects),
            auto_compact: self.owner.environment.auto_compact,
            keep,
            ask,
        };
        lock(actions).start_teammates_with(launcher::start_teammates::<E>, Box::new(mating));
    }

    /// The launcher of the background sub-agents a Turn of this Session queued in `parent`, the
    /// Session's Actions, whose requests go out on that Turn's `outgoing` ([`Event::End`]).
    pub fn launcher(
        &self,
        parent: &SharedActions<E>,
        outgoing: Arc<Outgoing>,
    ) -> launcher::Launcher<E> {
        launcher::Launcher::new(parent, outgoing, self.owner.session.clone())
    }

    /// The Session's running total: every priced reply of its Turns so far.
    pub fn total(&self) -> Usd {
        spend(&self.owner.session.spending).total
    }

    /// What `usage` on `provider`'s `model` costs with the Session's pricing, when it can be
    /// priced.
    pub fn cost(&self, provider: &str, model: &str, usage: &Usage) -> Option<Usd> {
        spend(&self.owner.session.spending).cost(provider, model, usage)
    }

    /// Interrupts the current Turn ([`InterruptToken::interrupt`]).
    pub fn interrupt(&self) -> Interrupted {
        interrupt(&self.shared)
    }

    /// A token with the effect of [`Handle::interrupt`], for another thread.
    pub fn interrupt_token(&self) -> InterruptToken {
        InterruptToken(self.shared.clone())
    }

    /// Whether every Turn the client interrupted has ended.
    pub fn interrupted_ended(&self) -> bool {
        let mut shared = self.lock();
        shared
            .interrupted
            .retain(|ended| !ended.load(Ordering::SeqCst));
        shared.interrupted.is_empty()
    }

    /// Lets the interrupt release the current Turn when a paused result holds its results
    /// open, as a test's file pause asks.
    #[cfg(any(test, feature = "testing"))]
    pub fn release_on_contention(&self, release: Sender<()>) {
        if let Some(turn) = self.lock().current() {
            turn.cancel.release_on_contention = Some(release);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }
}

impl<E: Effects> Drop for Handle<E> {
    fn drop(&mut self) {
        self.owner.closed.store(true, Ordering::SeqCst);
        self.turns = None;
        let joined = launcher::shutdown(&self.owner.session);
        // Print workers have now sent their last arrivals. Don't wait on a Turn that
        // still owns Actions when its Client goes away.
        if let Some(actions) = &self.actions {
            if let Ok(mut actions) = actions.try_lock() {
                actions.discard_agents();
            }
        }
        if let Err(panic) = joined {
            if !std::thread::panicking() {
                std::panic::resume_unwind(panic);
            }
        }
    }
}

/// Interrupts a Session's running Turn from any thread, as [`Handle::interrupt`] does.
#[derive(Clone)]
pub struct InterruptToken(Arc<Mutex<Shared>>);

impl InterruptToken {
    /// Closes the Turn's tool results and its worker log, signals its request and cancels its
    /// tool work, once; the Turn then finishes on a thread of its own, and the Session's next
    /// Turn starts at once. While the prompt's record is not confirmed the Turn is still
    /// stopping. Otherwise it gives the recording failure or the messages the Turn saved.
    pub fn interrupt(&self) -> Interrupted {
        interrupt(&self.0)
    }
}

fn interrupt(shared: &Mutex<Shared>) -> Interrupted {
    let mut shared = lock(shared);
    let Some(turn) = shared.current() else {
        return Interrupted::Idle;
    };
    turn.cancel.close_results();
    let saved = {
        let mut log = lock(&turn.log);
        log.closed = true;
        journal::history(&log.records)
    };
    if !turn.signalled {
        turn.signalled = true;
        turn.interrupt.set();
        turn.cancel.cancel();
        let mut phase = lock(&turn.phase);
        match *phase {
            Phase::Queued => *phase = Phase::Interrupted,
            Phase::Running => {
                // The owner thread finishes this Turn; a new one takes the next.
                *phase = Phase::Interrupted;
                (turn.take_over)();
            }
            Phase::Interrupted | Phase::Ended => {}
        }
    }
    let result = match &turn.first {
        Some(first) => {
            let mut first = match first.try_lock() {
                Ok(first) => first,
                Err(std::sync::TryLockError::WouldBlock) => return Interrupted::Stopping,
                Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
            };
            let Some(answer) = first.result(false) else {
                return Interrupted::Stopping;
            };
            answer
        }
        None => Ok(()),
    };
    let turn = shared.turns.pop_front().expect("the current Turn");
    if let Err(why) = result {
        // The prompt was not recorded: the Turn ended there.
        return Interrupted::Failed(why);
    }
    shared
        .interrupted
        .retain(|ended| !ended.load(Ordering::SeqCst));
    shared.interrupted.push(turn.ended);
    Interrupted::Saved(saved)
}

pub mod launcher;
mod summary;
#[cfg(test)]
mod tests;
