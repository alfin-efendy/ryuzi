//! The engine's launcher of background sub-agents (spec f12-background-and-delegated-work D13):
//! each sub-agent a Turn of the main conversation queued runs on a thread of its own, with
//! Actions and a cancellation handle of its own, beside the main conversation and the other
//! sub-agents. It asks its Client through the permission channel its caller hands it, and judges
//! its calls against the Session's live policy. Once it has ended, the main conversation's Actions
//! take up its end, as the notification of a Turn of its own, and the caller gets its completion:
//! its usage and how it ended. What a Client shows of it stays with the Client.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, TryLockError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use super::{lock, spend, Event, SessionState, SharedActions, SharedRecorder, TurnHooks, TurnLog};
use crate::application::chat::elsewhere::Denial;
use crate::application::chat::{AutoCompact, Delta, Outgoing};
use crate::application::pricing::Usd;
use crate::application::retry::Interrupt;
use crate::application::session::Recorder;
use crate::application::tools::agent::observers::{Deliver, Observing, Pairing};
use crate::application::tools::agent::{
    summarize, tokens, Clock, Condenses, Final, LabelRequest, Pace, Progress, Summaries, Template,
    Watch, Watched, Writer, BOUNDS, TIMEOUT,
};
use crate::application::tools::workflow::agents::{
    Attempt, Began, End, Isolate, Replied, Requested, Resolved, Spawned, Spawner, Start, Waiting,
};
use crate::application::tools::workflow::stagger::Entered;
use crate::application::tools::{
    Actions, Answer, Arrived, Background, Cancel, Effects, Inquiry, RecordDetail,
};
use crate::domain::action::ToolUse;
use crate::domain::model::ModelRef;
use crate::domain::release::Picked;
use crate::domain::session::Message;
use crate::domain::turn::counting::Following;
use crate::domain::turn::{Block, Event as Streamed, Reply, TurnError, Usage};

/// How often a sub-agent that waits for its Client's answer looks whether it was stopped.
const ANSWER_STEP: Duration = Duration::from_millis(50);

/// What a background sub-agent sends its Client while it runs, with the sub-agent's ID: a call
/// that needs approval ([`Event::Ask`]), AskUserQuestion's questions ([`Event::Collect`]) or a
/// plan ([`Event::Plan`]), whose answer goes back on the event's own sender, or what a tool hook
/// reported ([`Event::Notice`]).
pub type Asked = (String, Event);

/// What a Client keeps of a background sub-agent's run, on the sub-agent's own thread.
pub trait Transcript: Send {
    /// Readies the record before the sub-agent's first request: a failure fails each of its
    /// requests with this reason.
    fn open(&mut self) -> Result<(), String>;
    /// Records a message of the sub-agent's conversation, as the Turn loop gives it.
    fn record(&mut self, message: &Message, detail: Option<RecordDetail<'_>>)
        -> Result<(), String>;
    /// The sub-agent ended, `stopped` by its cancellation handle or not, before the main
    /// conversation takes up its end.
    fn ended(&mut self, stopped: bool);
}

/// A background sub-agent ready to launch: its task as the main conversation lists it, the
/// Actions it runs with, the tool hooks of its calls and what its Client keeps of it.
pub struct ChildRequest<E: Effects> {
    pub task: Background,
    worker: Actions<E>,
    parent_arrival: Sender<Arrived>,
    hooks: Option<TurnHooks>,
    transcript: Option<Box<dyn Transcript>>,
    nesting: Option<Nesting<E>>,
    /// How long a request of the sub-agent may show no progress
    /// (RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS).
    stall: Option<Duration>,
    /// What a sub-agent that is no task of the Agent tool leaves besides its completion
    /// ([`ChildRequest::seeing`]).
    seen: Option<Arc<Mutex<Seen>>>,
    /// The part of a workflow agent's attempt in its prompt prefix ([`ChildRequest::warming`]).
    warming: Option<Entered>,
    /// Told the tokens of the sub-agent's own replies ([`ChildRequest::replying`]).
    replying: Option<Replied>,
    /// Counts the sub-agent's own replies while they stream ([`ChildRequest::followed`]).
    follows: Option<Follows>,
}

/// Gives the count of a sub-agent's replies that a Client shows to what goes on with it.
pub type Follows = Box<dyn Fn(&mut dyn FnMut(&mut Following)) + Send>;

/// What a workflow's agent leaves besides its completion: the usage the last block of its own
/// replies reported as it completed, the tool uses among those blocks, and the calls it was
/// denied.
#[derive(Debug, Default)]
pub struct Seen {
    pub block: Option<Usage>,
    pub tool_uses: usize,
    /// The name of every tool use among the blocks, in order.
    pub tools: Vec<String>,
    /// The Provider refused its last request for a rate limit.
    pub limited: bool,
    pub denials: Vec<ToolUse>,
}

/// What a background sub-agent's calls launch sub-agents of their own with (spec
/// f12-background-and-delegated-work R6): the Effects each one's Actions run on; where their ends
/// go, the main conversation's Actions, which take each over at its launch (print mode,
/// subagent-limits-print.json, nested-bg), or, without, the launching sub-agent's own (the shell,
/// nested-agents-120x40.json); where the shell takes the runs that their messages start; what the
/// Client keeps of each; where each asks its Client, and by which sub-agent's ID, the one the
/// Client lists: the launching one's, or the one that it asks by itself.
pub struct Nesting<E: Effects> {
    pub effects: Arc<dyn Fn() -> E + Send + Sync>,
    pub main: Option<(Sender<Arrived>, fn())>,
    pub resumed: Option<Resuming<E>>,
    pub keep: Option<Keep>,
    pub ask: Option<Sender<Asked>>,
    pub asker: Option<String>,
}

/// Where the runs that the messages of the shell's sub-agents start go
/// ([`super::Handle::hand_over_agents_at_launch`]): to the main conversation's Actions, which
/// hold each as one of theirs, and to the Client, which launches it.
pub struct Resuming<E: Effects> {
    pub(super) main: Sender<Arrived>,
    pub(super) to: Sender<Handed<E>>,
}

impl<E: Effects> Clone for Resuming<E> {
    fn clone(&self) -> Self {
        Resuming {
            main: self.main.clone(),
            to: self.to.clone(),
        }
    }
}

/// What a Client keeps of a sub-agent's run, made for its task and what its requests go out on,
/// if it keeps anything.
pub type Keep = Arc<dyn Fn(&Background, &Outgoing) -> Option<Box<dyn Transcript>> + Send + Sync>;

impl<E: Effects> Clone for Nesting<E> {
    fn clone(&self) -> Self {
        Nesting {
            effects: self.effects.clone(),
            main: self.main.clone(),
            resumed: self.resumed.clone(),
            keep: self.keep.clone(),
            ask: self.ask.clone(),
            asker: self.asker.clone(),
        }
    }
}

impl<E: Effects> ChildRequest<E> {
    /// The next background sub-agent `parent`'s Turns queued, as a child request with Actions
    /// of its own on `effects`, and the handle that stops it: `parent` now lists its task as
    /// running, and stopping it there stops the sub-agent through this handle.
    pub fn next(parent: &mut Actions<E>, effects: impl FnOnce() -> E) -> Option<(Self, Cancel)> {
        let (worker, cancel) = parent.next_agent(effects)?;
        let task = parent.agents.active().last().expect("the task").clone();
        let child = Self {
            task,
            worker,
            parent_arrival: parent.arrival(),
            hooks: None,
            transcript: None,
            nesting: None,
            stall: parent.agents.stall(),
            seen: None,
            warming: None,
            replying: None,
            follows: None,
        };
        Some((child, cancel))
    }

    /// A sub-agent that is no task of the Agent tool (a workflow's agent, F12 R66): `worker`
    /// holds it, queued, `task` names it, and its requests may show no progress for `stall`.
    /// Its end goes to its completion alone ([`Launcher::detached`]).
    pub fn detached(worker: Actions<E>, task: Background, stall: Option<Duration>) -> Self {
        Self {
            task,
            worker,
            parent_arrival: mpsc::channel().0,
            hooks: None,
            transcript: None,
            nesting: None,
            stall,
            seen: None,
            warming: None,
            replying: None,
            follows: None,
        }
    }

    /// Counts the replies to the sub-agent's own requests with `follows` while they stream.
    pub fn followed(mut self, follows: Follows) -> Self {
        self.follows = Some(follows);
        self
    }

    /// Tells `entered`, the attempt's part in its prompt prefix, of each reply to a request of
    /// the sub-agent's own as it starts, and drops it once the sub-agent ended.
    pub fn warming(mut self, entered: Entered) -> Self {
        self.warming = Some(entered);
        self
    }

    /// Tells `replied` the tokens of a reply to a request of the sub-agent's own as each block of
    /// it completes.
    pub fn replying(mut self, replied: Replied) -> Self {
        self.replying = Some(replied);
        self
    }

    /// Keeps in `seen` the usage each block of the sub-agent's own replies reported as it
    /// completed, the last one's last, and once it ended the calls it was denied: a workflow
    /// counts an agent's tokens from the first and tells the second with the run's result
    /// (fixtures/background/workflow-agents-print.json, one: subagent_tokens 13; perm-ask:
    /// permission_denials).
    pub fn seeing(mut self, seen: Arc<Mutex<Seen>>) -> Self {
        self.seen = Some(seen);
        self
    }

    /// Lets the sub-agent's calls launch sub-agents of their own with `nesting`.
    pub fn with_nesting(mut self, nesting: Nesting<E>) -> Self {
        self.nesting = Some(nesting);
        self
    }

    /// Runs the sub-agent's calls with the PreToolUse hooks of `hooks`.
    pub fn with_hooks(mut self, hooks: Option<TurnHooks>) -> Self {
        self.hooks = hooks;
        self
    }

    /// Keeps the sub-agent's run in `transcript`.
    pub fn with_transcript(mut self, transcript: Box<dyn Transcript>) -> Self {
        self.transcript = Some(transcript);
        self
    }

    /// `writer` writes the progress summaries of the sub-agent and of what it launches, when
    /// they have them ([`crate::application::chat::Chat::label_writer`]).
    pub fn with_label_writer(mut self, writer: Writer) -> Self {
        self.worker.agents.write_labels_with(writer);
        self
    }
}

/// How a background sub-agent ended: with its final message, failed for this reason, or stopped
/// by its cancellation handle or an interrupt, with nothing for the main conversation to take up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Completed(Final),
    Failed(String),
    Stopped,
}

/// A background sub-agent's completion: the usage of every reply it got, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub usage: Usage,
    pub outcome: Outcome,
}

/// Launches the background sub-agents of a Session's main conversation, whose requests go out
/// on the `Outgoing` of the Turn that queued them.
pub struct Launcher<E: Effects> {
    parent: Parent<E>,
    outgoing: Arc<Outgoing>,
    session: Arc<SessionState>,
    budget: Option<Budget>,
}

/// The budget of a Turn, which its sub-agents spend from while their calls wait for them.
#[derive(Clone)]
pub(super) struct Budget {
    pub(super) limit: Usd,
    /// What stops the Turn.
    pub(super) turn: Interrupt,
    /// Whether a sub-agent reached it, or used something at a cost nobody knows, so that it
    /// cannot hold: nothing more is asked for.
    pub(super) over: Arc<AtomicBool>,
}

/// How a sub-agent's end reaches the main conversation's Actions: under their lock, once no Turn
/// holds them (the shell), or as an arrival they take up between their own steps, also while a
/// Turn runs (print mode, [`Actions::arrival`]).
enum Parent<E: Effects> {
    Locked(Weak<Mutex<Actions<E>>>),
    Arriving(Sender<Arrived>, fn()),
    /// No Actions take the end up: it goes to the completion alone (a workflow's agent).
    Detached,
}

impl<E: Effects + Send + 'static> Launcher<E> {
    pub(super) fn new(
        parent: &SharedActions<E>,
        outgoing: Arc<Outgoing>,
        session: Arc<SessionState>,
    ) -> Self {
        Self {
            parent: Parent::Locked(Arc::downgrade(parent)),
            outgoing,
            session,
            budget: None,
        }
    }

    /// A launcher whose sub-agents' ends arrive on `arrival` ([`Actions::arrival`]), in a Turn
    /// with the `budget`.
    pub(super) fn arriving(
        arrival: Sender<Arrived>,
        arrived: fn(),
        outgoing: Arc<Outgoing>,
        session: Arc<SessionState>,
        budget: Option<Budget>,
    ) -> Self {
        Self {
            parent: Parent::Arriving(arrival, arrived),
            outgoing,
            session,
            budget,
        }
    }

    /// A launcher whose sub-agents' ends go to their completions alone, for no main
    /// conversation to take up: a workflow's agents (F12 R66). They run on `outgoing` as it is.
    pub(super) fn detached(outgoing: Arc<Outgoing>, session: Arc<SessionState>) -> Self {
        Self {
            parent: Parent::Detached,
            outgoing,
            session,
            budget: None,
        }
    }

    /// Runs `child` on a thread of its own until it ends, stopped by `cancel`. Each question it
    /// has for its Client goes on `ask`, and it waits for the answer until `cancel` stops it.
    /// Gives the child's ID and its completion, which comes once the main conversation's Actions
    /// have taken up its end.
    pub fn launch(
        &self,
        child: ChildRequest<E>,
        ask: Sender<Asked>,
        cancel: Cancel,
    ) -> (String, Receiver<Completion>) {
        let mut workers = lock(&self.session.workers);
        if workers.closed {
            drop(workers);
            cancel.stop();
            let id = child.task.task.id;
            let (done, completion) = mpsc::channel();
            let _ = done.send(Completion {
                usage: Usage::default(),
                outcome: Outcome::Stopped,
            });
            return (id, completion);
        }
        workers.active.retain(|(_, thread)| !thread.is_finished());
        let (id, completion, worker) = self.spawn(child, ask, cancel.clone());
        workers.active.push((cancel, worker));
        (id, completion)
    }

    fn spawn(
        &self,
        child: ChildRequest<E>,
        ask: Sender<Asked>,
        cancel: Cancel,
    ) -> (String, Receiver<Completion>, thread::JoinHandle<()>) {
        let ChildRequest {
            task,
            mut worker,
            parent_arrival,
            hooks,
            mut transcript,
            nesting,
            stall,
            seen,
            warming,
            replying,
            follows,
        } = child;
        // What it goes out on, its helpers' requests and what it starts included. A run that an
        // agent in the background starts keeps to the account of that one (ADR 0101).
        let launched = task.launched.as_ref();
        let settled = matches!(self.parent, Parent::Detached) || cancel.is_by_background();
        let starting = match settled {
            true => self.outgoing.clone(),
            false => self.outgoing.starting(),
        };
        worker.agents.started_on(&starting);
        let outgoing =
            launched.map_or_else(|| starting.clone(), |agent| starting.for_agent(&agent.turn));
        let asker = (nesting.as_ref()).and_then(|nesting| nesting.asker.clone());
        let asker = asker.unwrap_or_else(|| task.task.id.clone());
        if let Some(mut nesting) = nesting {
            nesting.asker = Some(asker.clone());
            let (arrival, arrived, adopt) = match &nesting.main {
                Some((main, arrived)) => (main.clone(), *arrived, true),
                None => (worker.arrival(), quiet as fn(), false),
            };
            let launching = Launching {
                outgoing: outgoing.clone(),
                hooks: hooks.clone(),
                budget: self.budget.clone(),
            };
            let starting = Starting {
                session: self.session.clone(),
                arrival,
                arrived,
                launching: Some(launching),
                adopt,
                nesting,
            };
            worker.start_agents_with(start::<E>, Box::new(starting));
        }
        let summaries = worker
            .agents
            .summaries()
            .map(|on| Summarizing::new(on, &task));
        let id = task.task.id;
        let (done, completion) = mpsc::channel();
        let parent = match &self.parent {
            Parent::Locked(parent) => Parent::Locked(parent.clone()),
            Parent::Arriving(arrival, arrived) => Parent::Arriving(arrival.clone(), *arrived),
            Parent::Detached => Parent::Detached,
        };
        let session = self.session.clone();
        let child = id.clone();
        let awaited = (task.launched.as_ref()).and_then(|launched| launched.awaited.clone());
        let budget = self.budget.clone();
        let worker = thread::spawn(move || {
            let id = child;
            // What is kept of its run opens where it works.
            worker.isolate_agent(&cancel);
            let opened = transcript.as_mut().map_or(Ok(()), |kept| kept.open());
            let mut usage = Usage::default();
            let summarizing =
                summaries.map(|s| s.start(outgoing.clone(), session.clone(), cancel.clone()));
            let end = worker.run_agent(
                &cancel,
                &mut |request, agent, interrupt| {
                    let interrupt = &interrupt.of_agent();
                    if let Err(why) = &opened {
                        return Err(TurnError::Failed(why.clone()));
                    }
                    // A tool's helper request and a foreground Agent call run on this same
                    // thread. Only the background agent's own requests have a watchdog, once
                    // no call waits for it, and only they are what its progress summaries
                    // describe and what a workflow counts its agent's blocks from.
                    // A teammate's request for the summary of its conversation is no part of it.
                    let own = agent.filter(|turn| {
                        turn.id == id && turn.converses() && !request.context.compacting
                    });
                    let seeing_own = seen.as_ref().filter(|_| own.is_some());
                    let waiting = awaited.as_ref().filter(|_| own.is_some());
                    let watched_now = own.is_some() && waiting.is_none_or(|call| call.moved());
                    let timeout = stall.filter(|_| watched_now);
                    // While its call waits for it, it spends within the budget of the Turn.
                    let budget = || {
                        let waiting = awaited.as_ref().is_some_and(|call| !call.moved());
                        budget.as_ref().filter(|_| waiting)
                    };
                    if let Some(budget) = budget().filter(|b| b.over.load(Ordering::SeqCst)) {
                        return Err(TurnError::Invalid(super::exceeded(budget.limit)));
                    }
                    let watch = summarizing
                        .as_ref()
                        .zip(own)
                        .map(|(s, own)| (&s.watch, own));
                    if let Some((watch, own)) = watch {
                        lock(watch).sending(own, &request);
                    }
                    // Told once for each request of the sub-agent's own, at the first thing
                    // its reply reports (chunk-dy1shxyf.js, `responded`).
                    let mut unanswered = warming.as_ref().filter(|_| own.is_some());
                    let asking = awaited.as_ref().filter(|_| agent.is_some());
                    if let Some(call) = asking {
                        call.asking(true);
                    }
                    let follow = |on: &mut dyn FnMut(&mut Following)| {
                        if let Some(follows) = follows.as_ref().filter(|_| own.is_some()) {
                            follows(on);
                        }
                    };
                    let reply = watched(timeout, interrupt, |interrupt, event| {
                        let mut seeing = |streamed: Streamed| {
                            // A request that is sent again got no reply yet.
                            if !matches!(streamed, Streamed::Retry(_)) {
                                if let Some(warming) = unanswered.take() {
                                    warming.replied();
                                }
                            }
                            if let Some((watch, _)) = watch {
                                lock(watch).responding(Instant::now());
                            }
                            if let (Some(replied), Some(_), Streamed::Block(part)) =
                                (&replying, own, &streamed)
                            {
                                replied(tokens(&part.usage));
                            }
                            if let (Streamed::FollowUp(_), Some(budget)) = (&streamed, budget()) {
                                if super::metered(&outgoing, Some(budget.limit)) {
                                    budget.turn.set();
                                    cancel.stop();
                                    return;
                                }
                            }
                            if let Some(call) = waiting {
                                call.part(&streamed);
                            }
                            if let (Some(seen), Streamed::Block(part)) = (seeing_own, &streamed) {
                                let mut seen = lock(seen);
                                seen.block = Some(part.usage.clone());
                                if let Block::ToolUse(tool) = &part.block {
                                    seen.tool_uses += 1;
                                    seen.tools.push(tool.name.clone());
                                }
                            }
                            follow(&mut |count| count.take(&streamed, Instant::now()));
                            event(streamed);
                        };
                        let mut writing = |delta: Delta| {
                            follow(&mut |count| {
                                let now = Instant::now();
                                match &delta {
                                    Delta::BlockStart { thinking } => count.block(*thinking, now),
                                    Delta::ToolStart(_) => count.block(false, now),
                                    Delta::Text(text) | Delta::ToolInput(text) => {
                                        count.wrote(text, now);
                                    }
                                    _ => {}
                                }
                            });
                        };
                        outgoing.isolated_streaming(
                            request,
                            agent,
                            &mut writing,
                            &mut seeing,
                            interrupt,
                        )
                    });
                    if let Some(call) = asking.filter(|_| reply.is_ok()) {
                        call.asking(false);
                    }
                    if let Ok(reply) = &reply {
                        follow(&mut |count| count.replied(reply, Instant::now()));
                    }
                    // A reply that reported nothing while it came is one all the same.
                    if let (Some(warming), Ok(_)) = (unanswered, &reply) {
                        warming.replied();
                    }
                    if let Some(seen) = seeing_own {
                        lock(seen).limited = matches!(&reply,
                            Err(TurnError::Answered(answer)) if answer.status == 429);
                    }
                    if let Some((watch, _)) = watch {
                        lock(watch).replied(&reply, Instant::now());
                    }
                    let mut charged = Ok(None);
                    let replied = match &reply {
                        Ok(reply) => {
                            // The Session's running total counts each reply as it comes, as it
                            // counts a Turn's. In the background there is no budget of a Turn to
                            // reach.
                            let mut spending = spend(&session.spending);
                            let within = budget();
                            spending.limit = within.map(|budget| budget.limit);
                            let answering = outgoing.answering_for(agent);
                            charged = spending.charge(&answering, &reply.model, &reply.usage);
                            if let (Err(_) | Ok(Some(_)), Some(budget)) = (&charged, within) {
                                budget.over.store(true, Ordering::SeqCst);
                            }
                            Some(&reply.usage)
                        }
                        Err(
                            TurnError::Dropped { usage, .. }
                            | TurnError::Stalled { usage, .. }
                            | TurnError::StreamStopped {
                                partial: Some(usage),
                                ..
                            },
                        ) => Some(usage.as_ref()),
                        Err(_) => None,
                    };
                    if let Some(replied) = replied {
                        usage = std::mem::take(&mut usage) + replied.clone();
                        if let Some(call) = &awaited {
                            call.spent(replied);
                        }
                    }
                    if let (Some(call), Ok(reply)) = (waiting, &reply) {
                        call.reply(&reply.text, &reply.content);
                    }
                    match charged? {
                        None => reply,
                        Some(limit) => Err(TurnError::Invalid(super::exceeded(limit))),
                    }
                },
                &mut |message, detail| match &mut transcript {
                    Some(kept) => kept.record(message, detail),
                    None => Ok(()),
                },
                &mut |call, question| ask_client(&ask, &asker, &cancel.of_turn(), call, question),
                &mut |call, mode, child| {
                    let stop = cancel.of_turn();
                    hooks
                        .as_ref()?
                        .before(call, mode, child, stop.hooks(), &mut |text| {
                            let _ = ask.send((id.clone(), Event::Notice(text)));
                        })
                },
            );
            if let Some(running) = summarizing {
                usage = std::mem::take(&mut usage) + running.end();
            }
            // Its record is closed before its end is told, so that the run a message resumes
            // it with can open it.
            if let Some(mut kept) = transcript.take() {
                kept.ended(cancel.is_cancelled());
            }
            drop(worker);
            // Those who wait for a reply this one never got go on.
            drop(warming);
            let mut end = end;
            if let Some(launched) = end.as_mut().and_then(|end| end.ended.launched.as_mut()) {
                launched.usage = usage.clone();
            }
            // A call that waited for it to its end takes that up in its own Turn.
            if let Some(call) = awaited {
                let end = end.as_ref().filter(|_| !cancel.is_cancelled());
                if call.done(end) {
                    return;
                }
            }
            if let Some(end) = end.as_mut().filter(|_| !cancel.is_cancelled()) {
                end.settle();
            }
            // A stopped sub-agent ends with no notification, as when its stop removed it: also
            // when it was stopped while the main conversation's Turn held the Actions.
            let outcome = |end: &Option<crate::application::tools::Notification>| {
                let end = end
                    .as_ref()
                    .and_then(|told| told.ended.launched.as_ref()?.end.clone());
                match end {
                    Some(Ok(report)) => Outcome::Completed(report),
                    Some(Err(reason)) => Outcome::Failed(reason),
                    None => Outcome::Stopped,
                }
            };
            match parent {
                Parent::Locked(parent) => {
                    let end = match parent.upgrade() {
                        Some(parent) => loop {
                            // A Turn may hold Actions while the shell closes and joins us.
                            // In that case leave the stop for the next poll instead of
                            // waiting for a Turn that may itself need the shell.
                            let mut parent = match parent.try_lock() {
                                Ok(parent) => parent,
                                Err(TryLockError::Poisoned(p)) => p.into_inner(),
                                Err(TryLockError::WouldBlock) => {
                                    if lock(&session.workers).closed {
                                        let stopped = Arrived::ended(id, None, Box::new(quiet));
                                        let _ = parent_arrival.send(stopped.of(cancel.clone()));
                                        break None;
                                    }
                                    thread::park_timeout(ANSWER_STEP);
                                    continue;
                                }
                            };
                            let end = end.filter(|_| !cancel.is_cancelled());
                            // A run that a message started is held there from its hand-over on.
                            parent.take_arrivals();
                            parent.finish_run(&id, end.clone(), &cancel);
                            break end;
                        },
                        None => end.filter(|_| !cancel.is_cancelled()),
                    };
                    let outcome = outcome(&end);
                    let _ = done.send(Completion { usage, outcome });
                }
                Parent::Arriving(arrival, arrived) => {
                    let end = end.filter(|_| !cancel.is_cancelled());
                    let outcome = outcome(&end);
                    let then = Box::new(move || {
                        let _ = done.send(Completion { usage, outcome });
                    });
                    // Actions that are gone take up nothing.
                    let arrived_end = Arrived::ended(id, end, then).of(cancel.clone());
                    if arrival.send(arrived_end).is_ok() {
                        arrived();
                    }
                }
                Parent::Detached => {
                    let launched = end.as_ref().and_then(|end| end.ended.launched.as_ref());
                    if let (Some(seen), Some(launched)) = (&seen, launched) {
                        lock(seen).denials.clone_from(&launched.denials);
                    }
                    let end = end.filter(|_| !cancel.is_cancelled());
                    let _ = done.send(Completion {
                        usage,
                        outcome: outcome(&end),
                    });
                }
            }
        });
        (id, completion, worker)
    }
}

/// Nothing to tell when a nested sub-agent's end arrives: the sub-agent that waits for it looks.
fn quiet() {}

/// Sends a progress line's request about `agent`, whichever form it has. Nothing needs its reply, so
/// it goes on with another account at a limit and never waits for one.
fn describe(
    outgoing: &Outgoing,
    asked: LabelRequest,
    agent: &crate::application::chat::AgentTurn,
    event: &mut dyn FnMut(Streamed),
    stop: &Interrupt,
) -> Result<Reply, TurnError> {
    let stop = &stop.unneeded();
    match asked {
        LabelRequest::Fork(request) => outgoing.isolated(request, Some(agent), event, stop),
        LabelRequest::Short(request, model) => limited(TIMEOUT, stop, || {
            outgoing.brief(request, model.as_deref(), agent, BOUNDS, event, stop)
        }),
    }
}

/// The progress summaries of a background sub-agent about to start (spec
/// f12-background-and-delegated-work R22): what they are, and the task they are of.
struct Summarizing {
    summaries: Summaries,
    task: String,
    call: String,
    kind: String,
    prompt: String,
    started: Instant,
}

/// The progress summaries of a running background sub-agent, on a thread of their own: what
/// they watch, what tells them the sub-agent ended, and the thread, which gives back the usage of
/// their requests.
struct Summarized {
    watch: Watched,
    stop: Interrupt,
    alive: Sender<()>,
    thread: thread::JoinHandle<Usage>,
}

/// The time of a sub-agent's looks: waits end at once when the sub-agent ended.
struct Ticking {
    pace: Arc<dyn Pace>,
    alive: Receiver<()>,
    stop: Interrupt,
    cancel: Cancel,
}

impl Clock for Ticking {
    fn now(&self) -> Instant {
        self.pace.now()
    }

    fn wait(&mut self, wait: Duration) -> bool {
        // The sender is dropped when the sub-agent ended.
        self.pace.wait(wait, &self.alive) && !self.ended()
    }

    fn ended(&self) -> bool {
        self.stop.is_set() || self.cancel.is_cancelled()
    }
}

impl Summarizing {
    fn new(summaries: Summaries, task: &Background) -> Self {
        let launched = task.launched.as_ref();
        let kind = launched.map(|launched| launched.kind.clone());
        // What it was asked to do, or else what its launch calls it (`pa`, `task`).
        let prompt = launched
            .map(|launched| launched.prompt.clone())
            .filter(|prompt| !prompt.is_empty());
        Summarizing {
            summaries,
            task: task.task.id.clone(),
            call: task.call.clone(),
            kind: kind.unwrap_or_default(),
            prompt: prompt.unwrap_or_else(|| task.shell.description.clone()),
            started: task.shell.started,
        }
    }

    /// Starts the looks at the sub-agent: each summary request goes out on `outgoing`, on the
    /// Provider and account that answer the sub-agent's own requests, and is counted in the
    /// Session's running total.
    fn start(
        self,
        outgoing: Arc<Outgoing>,
        session: Arc<SessionState>,
        cancel: Cancel,
    ) -> Summarized {
        let watch: Watched = Arc::new(Mutex::new(Watch::of(self.prompt.clone())));
        let stop = Interrupt::default();
        let (alive, waiting) = mpsc::channel();
        let mut clock = Ticking {
            pace: self.summaries.pace(),
            alive: waiting,
            stop: stop.clone(),
            cancel,
        };
        let (watched, interrupt) = (watch.clone(), stop.clone());
        let thread = thread::spawn(move || {
            let mut spent = Usage::default();
            summarize(
                &self.summaries,
                &watched,
                &mut clock,
                &mut |asked, agent| {
                    // A tool call ends just this summary at the start of the block. Only
                    // the usage already reported counts (agent-progress-print, tool-reply).
                    let attempt = Interrupt::default();
                    let stop = attempt.clone();
                    interrupt.on_set(Box::new(move || stop.set()));
                    let mut called = None;
                    let mut event = |event| {
                        if let Streamed::Streamed(part) = event {
                            if let Some(start) = part.tool_start {
                                called = Some(start);
                                attempt.set();
                            }
                        }
                    };
                    let reply = describe(&outgoing, asked, agent, &mut event, &attempt);
                    interrupt.clear_close();
                    let completed = reply.as_ref().ok().map(|r| (&r.model, &r.usage));
                    if let Some((model, usage)) =
                        called.as_deref().map(|(m, u)| (m, u)).or(completed)
                    {
                        let mut spending = spend(&session.spending);
                        spending.limit = None;
                        let _ = spending.charge(outgoing.answering(), model, usage);
                        spent = std::mem::take(&mut spent) + usage.clone();
                    }
                    reply
                },
                &mut |label| {
                    let (task, call, kind) = (&self.task, &self.call, &self.kind);
                    self.summaries
                        .tell(Progress::summary(task, call, kind, self.started, label));
                },
            );
            spent
        });
        Summarized {
            watch,
            stop,
            alive,
            thread,
        }
    }
}

impl Summarized {
    /// The sub-agent ended: stops the looks and a summary request in flight, and gives back
    /// what their requests spent.
    fn end(self) -> Usage {
        self.stop.set();
        drop(self.alive);
        self.thread.join().unwrap_or_default()
    }
}

/// What starts the agents of a Session's workflow runs on the shared child runner (F12 R66;
/// ticket 44): each attempt runs on Actions of its own on the Effects `effects` gives, readied
/// from its run's template, on the Provider, account and Model that answered the Session's last
/// Turn, with that Turn's tool hooks. Its end goes to its run alone. Its questions go on `ask`;
/// without one nobody answers them, as in print mode. A request that showed no progress for the
/// attempt's stall time ends it as stalled, and the run counts the tokens of its last reply as that
/// reply's last block reported them (fixtures/background/workflow-agents-print.json, stall and one).
pub(super) fn workflow_spawner<E: Effects + Send + 'static>(
    session: Arc<SessionState>,
    effects: Arc<dyn Fn() -> E + Send + Sync>,
    ask: Option<Sender<Asked>>,
) -> Spawner {
    Arc::new(move |template: Template| -> (Start, Isolate) {
        let (session, effects) = (session.clone(), effects.clone());
        let ask = ask.clone();
        let isolate = template.isolator(effects.clone());
        let template = Mutex::new(template);
        // What the run begins on: the agents it starts later keep to that subscription.
        let began = (lock(&session.launching).as_ref()).map(|turn| turn.outgoing.starting());
        let start: Start = Arc::new(move |attempt: Attempt| -> Waiting {
            let launching = lock(&session.launching)
                .as_ref()
                .map(|launching| (launching.outgoing.clone(), launching.hooks.clone()));
            let Some((outgoing, hooks)) = launching else {
                return Box::new(|| Spawned {
                    id: String::new(),
                    tools: Vec::new(),
                    usage: Usage::default(),
                    tokens: 0,
                    tool_uses: 0,
                    end: End::Failed("no Provider answers the Session yet".into()),
                    denials: Vec::new(),
                    retyped: None,
                });
            };
            let outgoing = outgoing.keeping_to(began.as_deref());
            let folder = attempt.folder.as_deref();
            let prompt = attempt.prompt.clone();
            let asked = Requested {
                narrowing: attempt.narrowing,
                model: attempt.model,
                effort: attempt.effort,
                pinned: attempt.pinned,
                structured: attempt.structured,
            };
            let (worker, task) = match lock(&template).worker(
                effects(),
                attempt.prompt,
                &attempt.label,
                &asked,
                folder,
            ) {
                Ok(worker) => worker,
                Err(refusal) => {
                    return Box::new(move || Spawned {
                        id: refusal.agent.unwrap_or_default(),
                        tools: Vec::new(),
                        usage: Usage::default(),
                        tokens: 0,
                        tool_uses: 0,
                        end: End::Refused {
                            why: refusal.why,
                            model: refusal.model,
                        },
                        denials: Vec::new(),
                        retyped: None,
                    })
                }
            };
            let id = task.task.id.clone();
            let launched = task
                .launched
                .as_ref()
                .expect("a workflow's agent is launched");
            // One whose Model is another Provider's waits here, in its run's slot, for a person's
            // answer (ADR 0100). The template is free while it waits.
            let releasing = lock(&template).releasing();
            let released = releasing.release(&task, &attempt.cancel);
            if let Err(denial) = released {
                let end = match denial {
                    Denial::Refused(why) => End::Refused { why, model: None },
                    Denial::Stopped => End::Stopped,
                };
                return Box::new(move || Spawned {
                    id: String::new(),
                    tools: Vec::new(),
                    usage: Usage::default(),
                    tokens: 0,
                    tool_uses: 0,
                    end,
                    denials: Vec::new(),
                    retyped: None,
                });
            }
            let turn = outgoing.model();
            // The Model the agent's requests name: the one its call, type or the variables chose,
            // else the Turn's.
            let model = outgoing.agent_route(&launched.turn).model;
            let asked_for = asked.model.as_ref().map(Picked::name);
            let retyped = (launched.model != asked_for).then(|| launched.model.clone());
            // The effort the call or a variable chose, else the level in force for the Turn:
            // what a type sets of its own goes with its name.
            let effort = (asked.effort)
                .or_else(|| hooks.as_ref().map(|hooks| hooks.effort.clone()))
                .unwrap_or_default();
            let tools = lock(&template).names();
            // The agent may wait here, in its run's slot, for a sibling's first reply: it
            // starts, and is recorded, once the wait ended.
            let entered = (attempt.hold)(&Resolved {
                model: format!("{}/{}", model.provider, model.id),
                effort,
                agent_type: launched.kind.clone(),
                tools: tools.into_iter().map(str::to_owned).collect(),
                cwd: (worker.places().root())
                    .map_or_else(Default::default, |root| root.to_path_buf()),
            });
            if attempt.cancel.is_cancelled() {
                return Box::new(move || Spawned {
                    id: String::new(),
                    tools: Vec::new(),
                    usage: Usage::default(),
                    tokens: 0,
                    tool_uses: 0,
                    end: End::Stopped,
                    denials: Vec::new(),
                    retyped: None,
                });
            }
            let route = outgoing.start_agent(&launched.turn);
            let recorder = (attempt.begin)(Began {
                id: &id,
                kind: &launched.kind,
                built_in: launched.built_in,
                sent: &route.model,
                model: &outgoing.told(&route),
                turn: &turn.id,
                effort: route.effort.as_deref(),
            });
            let seen = Arc::new(Mutex::new(Seen::default()));
            let mut child = ChildRequest::detached(worker, task, attempt.stall)
                .with_hooks(hooks)
                .seeing(seen.clone())
                .replying(attempt.replied)
                .warming(entered);
            if let Some(recorder) = recorder {
                child = child.with_transcript(Box::new(Conversation {
                    recorder: Some(recorder),
                    journal: None,
                    prompt,
                    model,
                    log: TurnLog::default(),
                }));
            }
            let launcher = Launcher::detached(outgoing, session.clone());
            let ask = ask.clone().unwrap_or_else(|| mpsc::channel().0);
            let (_, completion) = launcher.launch(child, ask, attempt.cancel);
            let stall = attempt.stall;
            Box::new(move || {
                let Ok(done) = completion.recv() else {
                    return Spawned {
                        id,
                        tools: Vec::new(),
                        usage: Usage::default(),
                        tokens: 0,
                        tool_uses: 0,
                        end: End::Stopped,
                        denials: Vec::new(),
                        retyped,
                    };
                };
                let seen = std::mem::take(&mut *lock(&seen));
                // An attempt that did not complete counts what its blocks reported so far
                // (chunk-dy1shxyf.js `dn`: the last metered reply's tokens and the tool uses).
                let mut counted = seen.block.as_ref().map_or(0, tokens);
                let mut tool_uses = seen.tool_uses;
                let end = match done.outcome {
                    Outcome::Completed(report) => {
                        counted = seen.block.as_ref().map_or(report.tokens, tokens);
                        tool_uses = report.tool_uses;
                        End::Completed(report.text)
                    }
                    Outcome::Failed(reason)
                        if stall.is_some_and(|stall| reason == stalled_reason(stall)) =>
                    {
                        End::Stalled
                    }
                    Outcome::Failed(reason) if seen.limited => End::Limited(reason),
                    Outcome::Failed(reason) => End::Failed(reason),
                    Outcome::Stopped => End::Stopped,
                };
                Spawned {
                    id,
                    tools: seen.tools,
                    usage: done.usage,
                    tokens: counted,
                    tool_uses,
                    end,
                    denials: seen.denials,
                    retyped,
                }
            })
        });
        (start, isolate)
    })
}

/// What a Client that shows the observers is given of them: what it keeps of each delivery, as
/// of a teammate's run, and where an observer asks it.
pub struct ShowObservers {
    pub keep: Box<KeepMate>,
    pub ask: Sender<Asked>,
}

/// What runs the deliveries of a Session's observers (F12 R64): each observer with something
/// waiting on a thread of its own, one delivery after another, on the shared child runner as a
/// sub-agent of its own type, on the Effects `effects` gives, each on the Provider, account and
/// Model that answered the Session's last Turn by then, a sub-agent's on no Provider that came
/// since ([`Pairing::outgoing`]), with that Turn's tool hooks. Without a Client that
/// `shows` them nobody answers their questions, as in print mode. An observer's end goes to
/// nobody: what it reports it says itself.
pub(super) fn observer_delivery<E: Effects + Send + 'static>(
    session: Arc<SessionState>,
    effects: Arc<dyn Fn() -> E + Send + Sync>,
    stall: Option<Duration>,
    shows: Option<Arc<ShowObservers>>,
) -> Deliver {
    // None between the start of a Combo's Turn and its first answer.
    let answers = |session: &SessionState, observer: &Pairing| {
        let launching = lock(&session.launching);
        let launching = launching.as_ref()?;
        Some((
            observer.outgoing(launching.outgoing.clone()),
            launching.hooks.clone(),
        ))
    };
    Arc::new(move |observing: Observing, observer: Arc<Pairing>| {
        let Some((mut outgoing, mut hooks)) = answers(&session, &observer) else {
            observer.abandon(&observing);
            return;
        };
        let (held, effects, shows) = (session.clone(), effects.clone(), shows.clone());
        let thread = thread::spawn(move || {
            while let Some((worker, task, cancel)) = observer.next(&observing, effects(), || {
                // The conversation can have moved while the last delivery was under way.
                if let Some(now) = answers(&held, &observer) {
                    (outgoing, hooks) = now;
                }
                outgoing.answered_by()
            }) {
                let kept = (shows.as_ref()).map(|shows| (shows.keep)(&task, &outgoing));
                let mut child =
                    ChildRequest::detached(worker, task, stall).with_hooks(hooks.clone());
                if let Some((transcript, follows)) = kept {
                    child = child.with_transcript(transcript).followed(follows);
                }
                let ask = shows.as_ref().map(|shows| shows.ask.clone());
                let ask = ask.unwrap_or_else(|| mpsc::channel().0);
                let launcher = Launcher::detached(outgoing.starting(), held.clone());
                let (_, completion) = launcher.launch(child, ask, cancel);
                let (usage, failed) = match completion.recv() {
                    Ok(done) => (done.usage, matches!(done.outcome, Outcome::Failed(_))),
                    Err(_) => (Usage::default(), true),
                };
                observer.ran(&observing, usage, failed);
            }
        });
        // Joined when the Session ends, which stops what it launched.
        lock(&session.workers)
            .active
            .push((Cancel::default(), thread));
    })
}

/// What is recorded of a workflow's agent: its conversation, from its task on, in the journal its
/// run gave.
struct Conversation {
    recorder: Option<Recorder>,
    journal: Option<SharedRecorder>,
    prompt: String,
    model: ModelRef,
    log: TurnLog,
}

impl Transcript for Conversation {
    fn open(&mut self) -> Result<(), String> {
        let Some(mut recorder) = self.recorder.take() else {
            return Ok(());
        };
        let prompt = Message::User(std::mem::take(&mut self.prompt));
        recorder.prompt_message(&[], &prompt, &self.model, None)?;
        self.journal = Some(Arc::new(Mutex::new(recorder)));
        Ok(())
    }

    fn record(
        &mut self,
        message: &Message,
        detail: Option<RecordDetail<'_>>,
    ) -> Result<(), String> {
        self.log.append(self.journal.as_ref(), message, detail)
    }

    fn ended(&mut self, _stopped: bool) {}
}

/// Sends with `send` a request that `interrupt` stops once it has taken `longest`.
fn limited<T>(longest: Duration, interrupt: &Interrupt, send: impl FnOnce() -> T) -> T {
    thread::scope(|scope| {
        let (done, waiting) = mpsc::channel::<()>();
        scope.spawn(move || {
            if waiting.recv_timeout(longest) == Err(RecvTimeoutError::Timeout) {
                interrupt.set();
            }
        });
        let sent = send();
        drop(done);
        sent
    })
}

/// Sends a background sub-agent's request with `send`, on an interrupt of its own that the
/// sub-agent's `interrupt` sets too. With a stall timeout, a request that shows no progress, no
/// event of its reply, for that long is given up, and the sub-agent fails with the comparator's
/// reason (fixtures/background/subagent-limits-print.json, stall; chunk-4zpg8dzx.js, `Qt`).
fn watched(
    stall: Option<Duration>,
    interrupt: &Interrupt,
    send: impl FnOnce(&Interrupt, &mut dyn FnMut(Streamed)) -> Result<Reply, TurnError>,
) -> Result<Reply, TurnError> {
    let Some(stall) = stall else {
        return send(interrupt, &mut |_| {});
    };
    let request = interrupt.apart();
    let stop = request.clone();
    interrupt.on_set(Box::new(move || stop.set()));
    let stalled = Arc::new(AtomicBool::new(false));
    let (progress, seen) = mpsc::channel::<()>();
    let watch = {
        let (request, stalled) = (request.clone(), stalled.clone());
        thread::spawn(move || loop {
            match seen.recv_timeout(stall) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => {
                    stalled.store(true, Ordering::SeqCst);
                    request.set();
                    break;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        })
    };
    // A request that waits for an account to be usable again is not silent.
    let progress = Arc::new(progress);
    let waits = Arc::downgrade(&progress);
    let request = request.watched_by(move || {
        if let Some(progress) = waits.upgrade() {
            let _ = progress.send(());
        }
    });
    let reply = send(&request, &mut |_| {
        let _ = progress.send(());
    });
    drop(progress);
    let _ = watch.join();
    interrupt.clear_close();
    match reply {
        Err(_) if stalled.load(Ordering::SeqCst) => Err(TurnError::Failed(stalled_reason(stall))),
        reply => reply,
    }
}

/// Why a sub-agent with no progress for `stall` failed: the comparator's reason, the seconds
/// rounded (subagent-limits-print.json, stall).
fn stalled_reason(stall: Duration) -> String {
    let seconds = (stall.as_millis() as f64 / 1000.0).round();
    format!("Agent stalled: no progress for {seconds}s (stream watchdog did not recover)")
}

/// Asks the Client on `ask`, as the sub-agent `id`, what a `question` about `call` needs, and waits
/// for the answer until `cancel` stops the sub-agent. Without an answer, or a Client that can give
/// one, the question is closed.
fn ask_client(
    ask: &Sender<Asked>,
    id: &str,
    cancel: &Cancel,
    call: &ToolUse,
    question: Inquiry<'_>,
) -> Answer {
    let (reply, answer) = mpsc::channel();
    let event = match question {
        Inquiry::Permission(question) => Event::Ask(call.clone(), question.clone(), reply),
        Inquiry::Collect(items) => Event::Collect(items.to_vec(), reply),
        Inquiry::Plan(plan) => Event::Plan(plan.clone(), reply),
    };
    if ask.send((id.to_owned(), event)).is_err() {
        return Answer::Closed;
    }
    while !cancel.is_cancelled() {
        match answer.recv_timeout(ANSWER_STEP) {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    Answer::Closed
}

/// What print mode's sub-agents, started at their calls, run with: the `Outgoing` of the
/// Provider, account and Model that answer the Turn that runs, the hooks of its tool calls, and
/// its budget.
pub(super) struct Launching {
    pub(super) outgoing: Arc<Outgoing>,
    pub(super) hooks: Option<TurnHooks>,
    pub(super) budget: Option<Budget>,
}

/// What starts background sub-agents at their calls ([`start`]): the Session, where their ends
/// arrive, what they run with, the running Turn's (print mode's main conversation, `None`) or a
/// launching sub-agent's, whether the main conversation's Actions take each over at its launch,
/// and what their own sub-agents launch with.
pub(super) struct Starting<E: Effects> {
    pub(super) session: Arc<SessionState>,
    pub(super) arrival: Sender<Arrived>,
    pub(super) arrived: fn(),
    pub(super) launching: Option<Launching>,
    pub(super) adopt: bool,
    pub(super) nesting: Nesting<E>,
}

/// Starts each background sub-agent queued in `parent`, at the call that launched it, on Actions
/// of its own on the Effects of `with` ([`Starting`]), with what the Session's running Turn
/// launches with ([`SessionState::launching`]). Its end arrives for the main conversation's
/// Actions to take up between their own steps. Nobody answers its questions: print mode asks
/// none. In the shell a run that the sub-agent's message started is no part of its own: it goes
/// where the main conversation's do ([`Resuming`]).
pub(super) fn start<E: Effects + Send + 'static>(
    parent: &mut Actions<E>,
    with: &mut (dyn std::any::Any + Send),
) {
    let Some(starting) = with.downcast_mut::<Starting<E>>() else {
        return;
    };
    let (outgoing, hooks, budget) = {
        let running = lock(&starting.session.launching);
        match starting.launching.as_ref().or(running.as_ref()) {
            Some(with) => {
                let budget = with.budget.clone();
                (with.outgoing.clone(), with.hooks.clone(), budget)
            }
            None => return,
        }
    };
    let session = starting.session.clone();
    let launcher = Launcher::arriving(
        starting.arrival.clone(),
        starting.arrived,
        outgoing.clone(),
        session,
        budget,
    );
    let effects = starting.nesting.effects.clone();
    while let Some((mut child, cancel)) = ChildRequest::next(parent, || effects()) {
        let launched = child.task.launched.as_ref();
        let sent = launched.is_some_and(|run| run.resumer.is_some());
        if let Some(resumed) = starting.nesting.resumed.as_ref().filter(|_| sent) {
            child.parent_arrival = resumed.main.clone();
            parent.hand_over_resumed(&resumed.main);
            Handed::hand(child, cancel, launcher.outgoing.clone(), &resumed.to);
            continue;
        }
        // Before it starts, so that its end cannot come before it is held as running there.
        if starting.adopt && parent.hand_over_agent(&starting.arrival) {
            (starting.arrived)();
        }
        let ask = (starting.nesting.ask.clone()).unwrap_or_else(|| mpsc::channel().0);
        let nesting = starting.nesting.clone();
        let mut child = child.with_hooks(hooks.clone()).with_nesting(nesting);
        let turn = child.task.launched.as_ref().map(|agent| &agent.turn);
        // The Model that writes these summaries is no other Provider's.
        if turn.is_some_and(|turn| outgoing.answering_for(Some(turn)) != outgoing.answering()) {
            child = child.with_label_writer(Writer::Short(None));
        }
        let kept = match &starting.nesting.keep {
            Some(keep) => keep(&child.task, &outgoing),
            None => parent.kept(&child.task),
        };
        if let Some(kept) = kept {
            child = child.with_transcript(kept);
        }
        launcher.launch(child, ask, cancel);
    }
}

/// What a Client keeps of a teammate's run, made for its task and the `Outgoing` its requests go
/// out on.
pub type KeepMate = dyn Fn(&Background, &Outgoing) -> (Box<dyn Transcript>, Follows) + Send + Sync;

/// What the shell's teammates start with ([`start_teammates`]): the Session, the Effects each
/// one's Actions run on, what the Client keeps of each, and where each asks its Client.
pub(super) struct Mating<E: Effects> {
    pub(super) session: Arc<SessionState>,
    pub(super) effects: Arc<dyn Fn() -> E + Send + Sync>,
    /// The settings of compaction in a workspace.
    pub(super) auto_compact: fn(Option<&Path>) -> AutoCompact,
    pub(super) keep: Box<KeepMate>,
    pub(super) ask: Sender<Asked>,
}

/// Starts each teammate queued in `parent` on a thread of its own, with what the Session's
/// running Turn launches with. Its roster tells the Session's clients how it goes, so its
/// completion is nobody's.
pub(super) fn start_teammates<E: Effects + Send + 'static>(
    parent: &mut Actions<E>,
    with: &mut (dyn std::any::Any + Send),
) {
    let Some(mating) = with.downcast_mut::<Mating<E>>() else {
        return;
    };
    let (outgoing, hooks) = match &*lock(&mating.session.launching) {
        Some(launching) => (launching.outgoing.clone(), launching.hooks.clone()),
        None => return,
    };
    let launcher = Launcher::detached(outgoing.starting(), mating.session.clone());
    let stall = parent.agents.stall();
    let effects = mating.effects.clone();
    let auto_compact = mating.auto_compact;
    let root = parent.places().root().map(Path::to_path_buf);
    let on = launcher.outgoing.clone();
    let condenses: Condenses = Arc::new(move |agent, messages, reported| {
        on.condenses(&auto_compact(root.as_deref()), agent, messages, reported)
    });
    while let Some((mut worker, task, cancel)) = parent.next_teammate(|| effects()) {
        worker.agents.condense_when(condenses.clone());
        let (kept, follows) = (mating.keep)(&task, &launcher.outgoing);
        let child = ChildRequest::detached(worker, task, stall)
            .with_hooks(hooks.clone())
            .with_transcript(kept)
            .followed(follows);
        launcher.launch(child, mating.ask.clone(), cancel);
    }
}

/// A background sub-agent handed over at the call that launched or resumed it, for its Client to
/// launch at once ([`Launcher::launch`]): the child, the handle that stops it, and the `Outgoing`
/// of the Provider, account and Model that answer the Turn then ([`Outgoing::launching`]).
pub struct Handed<E: Effects> {
    pub child: ChildRequest<E>,
    pub cancel: Cancel,
    pub outgoing: Arc<Outgoing>,
}

impl<E: Effects> Handed<E> {
    /// Hands `child`, stopped by `cancel`, over on `to`.
    fn hand(child: ChildRequest<E>, cancel: Cancel, outgoing: Arc<Outgoing>, to: &Sender<Self>) {
        let handed = Handed {
            child,
            cancel,
            outgoing,
        };
        if let Err(mpsc::SendError(gone)) = to.send(handed) {
            // No Client takes it up: it never runs.
            gone.cancel.stop();
        }
    }
}

/// What hands the shell's background sub-agents over at their calls ([`hand_over`]): the
/// Session, the Effects of each one's Actions, and where its Client takes it.
pub(super) struct HandingOver<E: Effects> {
    pub(super) session: Arc<SessionState>,
    pub(super) effects: Arc<dyn Fn() -> E + Send + Sync>,
    pub(super) to: Sender<Handed<E>>,
}

/// Hands each background sub-agent queued in `parent` over to its Client at the call that
/// launched it, on Actions of its own on the Effects of `with` ([`HandingOver`]), with what the
/// Session's running Turn launches with ([`SessionState::launching`]): the shell launches it at
/// once, beside the Turn, as the comparator does. Before the Session's first Turn a launch stays
/// queued for its Client.
pub(super) fn hand_over<E: Effects + Send + 'static>(
    parent: &mut Actions<E>,
    with: &mut (dyn std::any::Any + Send),
) {
    let Some(handing) = with.downcast_mut::<HandingOver<E>>() else {
        return;
    };
    let Some(outgoing) =
        (lock(&handing.session.launching).as_ref()).map(|launching| launching.outgoing.clone())
    else {
        return;
    };
    let effects = handing.effects.clone();
    while let Some((child, cancel)) = ChildRequest::next(parent, || effects()) {
        Handed::hand(child, cancel, outgoing.clone(), &handing.to);
    }
}

/// The Session owns every worker even after TaskStop removes its task from Actions.
#[derive(Default)]
pub(super) struct Workers {
    closed: bool,
    active: Vec<(Cancel, thread::JoinHandle<()>)>,
}

/// Prevent new launches before cancelling all remaining work. No Session or
/// Actions lock is held while a worker finishes its request and drops its Effects.
pub(super) fn shutdown(session: &SessionState) -> thread::Result<()> {
    let active = {
        let mut workers = lock(&session.workers);
        workers.closed = true;
        std::mem::take(&mut workers.active)
    };
    for (cancel, _) in &active {
        cancel.stop();
    }
    // Keep the first panic but always join the remaining workers.
    let mut result = Ok(());
    for (_, worker) in active {
        result = result.and(worker.join());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A progress line goes on with the next account at a limit, as a fork and as a short request,
    /// and ends when all are used up: nothing needs it (ADR 0101).
    #[test]
    fn a_progress_line_moves_and_never_waits() {
        use crate::adapters::output::credentials::Memory;
        use crate::adapters::output::recording::{Recording, Wallet};
        use crate::application::chat::{AgentTurn, Chat};
        use crate::domain::account_limit::Reached;
        use crate::domain::turn::Answer;
        let limit = || {
            TurnError::Answered(Box::new(Answer {
                status: 429,
                reached: Some(Reached::default()),
                ..Answer::default()
            }))
        };
        let request = || crate::application::chat::Request {
            model: String::new(),
            messages: vec![crate::domain::session::Message::User("LOOK".into())],
            tools: Vec::new(),
            context: Arc::default(),
        };
        for asked in [LabelRequest::Fork as fn(_) -> _, |request| {
            LabelRequest::Short(request, None)
        }] {
            let home = Recording::new("home", "Home", &["main"], Some("main")).shared();
            let store = (Memory::default().with("home", Wallet::account("work")))
                .beside(Some(Wallet::new("home", &["work", "spare"])));
            let mut chat = Chat::new(vec![home.clone()], Box::new(store));
            chat.login("home").unwrap();
            chat.accounts().wait_at_limits();
            let outgoing = Arc::new(chat.submit("One").unwrap());
            let sends = || {
                let (send, reply) = mpsc::channel();
                let (outgoing, asked) = (outgoing.clone(), asked(request()));
                thread::spawn(move || {
                    let agent = AgentTurn::new("a1".into());
                    let stop = Interrupt::default();
                    let _ = send.send(describe(&outgoing, asked, &agent, &mut |_| {}, &stop));
                });
                reply.recv_timeout(Duration::from_secs(10)).unwrap()
            };
            home.refuse("work", Some(limit()));
            assert!(sends().is_ok());
            assert_eq!(home.keys(), ["secret-work", "secret-spare"]);
            home.refuse("spare", Some(limit()));
            assert_eq!(sends().unwrap_err(), limit());
            assert_eq!(chat.accounts().pause(None), None);
        }
    }

    /// A background sub-agent that waits for an account to be usable again is not given up as
    /// silent, however long it waits. One whose request is silent is (ADR 0101).
    #[test]
    fn a_wait_for_an_account_is_no_stall() {
        let stall = Duration::from_millis(200);
        for waits in [true, false] {
            let result = watched(Some(stall), &Interrupt::default(), |interrupt, _| {
                for _ in 0..30 {
                    if waits {
                        interrupt.for_turn(None).alive();
                    }
                    if interrupt.sleep_until(Instant::now() + Duration::from_millis(20)) {
                        return Err(TurnError::Interrupted);
                    }
                }
                Err(TurnError::Cut)
            });
            let stalled = TurnError::Failed(stalled_reason(stall));
            assert_eq!(
                result.unwrap_err(),
                if waits { TurnError::Cut } else { stalled }
            );
        }
    }

    /// A progress summary's short request may take 20 s in all.
    #[test]
    fn a_limited_request_is_stopped_only_once_its_time_is_up() {
        let sleep = |interrupt: &Interrupt, time| interrupt.sleep_until(Instant::now() + time);
        let (short, long) = (Duration::from_millis(20), Duration::from_secs(10));
        let interrupt = Interrupt::default();
        assert!(limited(short, &interrupt, || sleep(&interrupt, long)));
        let interrupt = Interrupt::default();
        assert!(!limited(long, &interrupt, || sleep(&interrupt, short)));
        assert!(!interrupt.is_set());
    }
}
