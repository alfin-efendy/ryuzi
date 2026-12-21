//! The engine's launcher of background sub-agents (spec f12-background-and-delegated-work D13):
//! each sub-agent a Turn of the main conversation queued runs on a thread of its own, with
//! Actions and a cancellation handle of its own, beside the main conversation and the other
//! sub-agents. It asks its Client through the permission channel its caller hands it, and judges
//! its calls against the Session's live policy. Once it has ended, the main conversation's Actions
//! take up its end, as the notification of a Turn of its own, and the caller gets its completion:
//! its usage and how it ended. What a Client shows of it stays with the Client.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;

use super::{lock, spend, Event, SessionState, SharedActions, TurnHooks};
use crate::application::chat::Outgoing;
use crate::application::tools::agent::Final;
use crate::application::tools::{
    Actions, Answer, Background, Cancel, Effects, Inquiry, RecordDetail,
};
use crate::domain::action::ToolUse;
use crate::domain::session::Message;
use crate::domain::turn::{TurnError, Usage};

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
    hooks: Option<TurnHooks>,
    transcript: Option<Box<dyn Transcript>>,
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
            hooks: None,
            transcript: None,
        };
        Some((child, cancel))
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
}

/// How a background sub-agent ended: with its final message, failed for this reason, or stopped
/// by its cancellation handle, an interrupt or a refused call, with nothing for the main
/// conversation to take up.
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
    parent: Weak<Mutex<Actions<E>>>,
    outgoing: Arc<Outgoing>,
    session: Arc<SessionState>,
}

impl<E: Effects + Send + 'static> Launcher<E> {
    pub(super) fn new(
        parent: &SharedActions<E>,
        outgoing: Arc<Outgoing>,
        session: Arc<SessionState>,
    ) -> Self {
        Self {
            parent: Arc::downgrade(parent),
            outgoing,
            session,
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
        let ChildRequest {
            task,
            mut worker,
            hooks,
            mut transcript,
        } = child;
        let id = task.task.id;
        let (done, completion) = mpsc::channel();
        let (parent, outgoing) = (self.parent.clone(), self.outgoing.clone());
        let session = self.session.clone();
        let child = id.clone();
        thread::spawn(move || {
            let id = child;
            let opened = transcript.as_mut().map_or(Ok(()), |kept| kept.open());
            let mut usage = Usage::default();
            let end = worker.run_agent(
                &cancel,
                &mut |request, agent, interrupt| {
                    if let Err(why) = &opened {
                        return Err(TurnError::Failed(why.clone()));
                    }
                    let reply = outgoing.isolated(request, agent, &mut |_| {}, interrupt);
                    let replied = match &reply {
                        Ok(reply) => {
                            // The Session's running total counts each reply as it comes, as it
                            // counts a Turn's, with no budget of a Turn to reach.
                            let mut spending = spend(&session.spending);
                            spending.limit = None;
                            let _ =
                                spending.charge(outgoing.answering(), &reply.model, &reply.usage);
                            Some(&reply.usage)
                        }
                        Err(
                            TurnError::Dropped { usage, .. }
                            | TurnError::StreamStopped {
                                partial: Some(usage),
                                ..
                            },
                        ) => Some(usage.as_ref()),
                        Err(_) => None,
                    };
                    if let Some(replied) = replied {
                        usage = std::mem::take(&mut usage) + replied.clone();
                    }
                    reply
                },
                &mut |message, detail| match &mut transcript {
                    Some(kept) => kept.record(message, detail),
                    None => Ok(()),
                },
                &mut |call, question| ask_client(&ask, &id, &cancel, call, question),
                &mut |call, mode, child| {
                    hooks
                        .as_ref()?
                        .before(call, mode, child, cancel.hooks(), &mut |text| {
                            let _ = ask.send((id.clone(), Event::Notice(text)));
                        })
                },
            );
            if let Some(kept) = &mut transcript {
                kept.ended(cancel.is_cancelled());
            }
            drop(worker);
            // A stopped sub-agent ends with no notification, as when its stop removed it: also
            // when it was stopped while the main conversation's Turn held the Actions.
            let end = match parent.upgrade() {
                Some(parent) => {
                    let mut parent = lock(&parent);
                    let end = end.filter(|_| !cancel.is_cancelled());
                    parent.finish_agent(&id, end.clone());
                    end
                }
                None => end.filter(|_| !cancel.is_cancelled()),
            };
            let outcome = match end.and_then(|told| told.ended.launched?.end) {
                Some(Ok(report)) => Outcome::Completed(report),
                Some(Err(reason)) => Outcome::Failed(reason),
                None => Outcome::Stopped,
            };
            let _ = done.send(Completion { usage, outcome });
        });
        (id, completion)
    }
}

/// Asks the Client on `ask` what sub-agent `id`'s `question` about `call` needs, and waits for
/// the answer until `cancel` stops the sub-agent. No answer, or a Client that cannot answer, is
/// a no.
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
        return Answer::No;
    }
    while !cancel.is_cancelled() {
        match answer.recv_timeout(ANSWER_STEP) {
            Ok(answer) => return answer,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    Answer::No
}
