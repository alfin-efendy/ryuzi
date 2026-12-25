//! An Agent call that waits for a sub-agent on a thread of its own, which with
//! RYUZI_AUTO_BACKGROUND_TASKS goes on in the background once the call has waited for the delay
//! (F12 R34; fixtures/background/agent-switches-print.json and agent-switches-120x40.json). A
//! sub-agent that ends before is one that ran within its call: what it does is told as it
//! happens, its usage and denied calls are the Turn's, and the call hands its report back. After
//! the move it is a background sub-agent like any other, and its end starts a Turn.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::super::messaging::{Listed, Status};
use super::super::{
    Actions, Background, Cancel, Effects, Meta, Notification, Report, Step, ToolResult,
};
use super::progress::Steady;
use super::{launch, Child, Pace, Progress};
use crate::domain::action::{Content, ToolUse};
use crate::domain::session::Entrypoint;
use crate::domain::turn::{Event as Part, Usage};

/// The comparator's delay (agent-switches-print.json, p-auto; chunk-jxetey4p.js, `XBr`).
const DELAY: Duration = Duration::from_secs(120);

/// How often a waiting call looks whether it was stopped or the delay has passed.
const STEP: Duration = Duration::from_millis(20);

/// The time a call waits by: the machine's.
pub(super) fn pace() -> Arc<dyn Pace> {
    #[cfg(feature = "testing")]
    if let Some(gate) = std::env::var_os("RYUZI_TEST_AGENT_MOVE_GATE") {
        return Arc::new(Gated(gate.into(), Instant::now()));
    }
    Arc::new(Steady)
}

/// A time that stands still until this file is there, by when the delay has passed: a test of the
/// program says so when its sub-agent is where it wants it.
#[cfg(feature = "testing")]
struct Gated(std::path::PathBuf, Instant);

#[cfg(feature = "testing")]
impl Pace for Gated {
    fn now(&self) -> Instant {
        self.1 + DELAY * u32::from(self.0.exists())
    }

    fn wait(&self, wait: Duration, ended: &Receiver<()>) -> bool {
        ended.recv_timeout(wait) == Err(RecvTimeoutError::Timeout)
    }
}

/// What the sub-agent's thread tells the call that waits for it.
enum Told {
    Part(Part),
    Reply(String, Vec<Content>),
    Progress(Progress),
    Answered(Box<(ToolUse, ToolResult, Report)>, Meta),
    /// It ended, with no notification when it was stopped, having used this in all.
    Ended(Option<Box<Notification>>, Usage),
}

/// Who takes up the sub-agent's end.
#[derive(Debug)]
enum State {
    /// Its call, which waits for it.
    Waiting,
    /// Its call, which this answers: nothing when the sub-agent was stopped.
    Ended(Option<ToolResult>),
    /// The main conversation: it goes on in the background.
    Moved,
}

/// The wait of a call for its sub-agent, which the call, the sub-agent's thread and the Client
/// share. Every clone is the same wait.
#[derive(Clone)]
pub struct Awaited(Arc<Mutex<State>>, Sender<Told>);

impl std::fmt::Debug for Awaited {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.state().fmt(formatter)
    }
}

impl PartialEq for Awaited {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Awaited {}

impl Awaited {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the sub-agent went on in the background.
    pub fn moved(&self) -> bool {
        matches!(*self.state(), State::Moved)
    }

    /// Whether the sub-agent ended within its call, which tells its end.
    pub fn ended_within(&self) -> bool {
        matches!(*self.state(), State::Ended(_))
    }

    /// Tells the call `told` while the end is its own. Whether it was told.
    fn tell(&self, told: Told) -> bool {
        // Held while it is sent: nothing told before the move comes after it.
        let state = self.state();
        !matches!(*state, State::Moved) && self.1.send(told).is_ok()
    }

    /// Tells the call what the sub-agent's stream reported.
    pub(in crate::application) fn part(&self, part: &Part) {
        self.tell(Told::Part(part.clone()));
    }

    /// Tells the call a reply of the sub-agent: its text and its blocks.
    pub(in crate::application) fn reply(&self, text: &str, content: &[Content]) {
        self.tell(Told::Reply(text.to_owned(), content.to_vec()));
    }

    /// Tells the call a tool use the sub-agent asks for. Whether it was told.
    pub(super) fn progress(&self, progress: &Progress) -> bool {
        self.tell(Told::Progress(progress.clone()))
    }

    /// Tells the call that a call of the sub-agent was answered.
    pub(super) fn answered(&self, tool: &ToolUse, result: &ToolResult, to: &Report, meta: Meta) {
        let answered = Box::new((tool.clone(), result.clone(), to.clone()));
        self.tell(Told::Answered(answered, meta));
    }

    /// The sub-agent ended, with `result` for its call unless it was stopped. Whether the call
    /// takes the end up.
    pub(super) fn end(&self, result: Option<ToolResult>) -> bool {
        let mut state = self.state();
        if let State::Waiting = *state {
            *state = State::Ended(result);
        }
        !matches!(*state, State::Moved)
    }

    /// The sub-agent's thread is done with it: tells the call, if it takes the end up, the
    /// notification `end` and what the sub-agent `used`. Whether it does.
    pub(in crate::application) fn done(&self, end: Option<&Notification>, used: &Usage) -> bool {
        // A run that did not come to its end was stopped.
        self.end(None) && {
            self.tell(Told::Ended(end.cloned().map(Box::new), used.clone()));
            true
        }
    }

    /// The call waits no longer. Whether the sub-agent goes on in the background: not once it
    /// has ended.
    fn move_on(&self) -> bool {
        let mut state = self.state();
        if let State::Waiting = *state {
            *state = State::Moved;
        }
        matches!(*state, State::Moved)
    }
}

/// What the end of a sub-agent told the call that waited for it: its notification, unless it was
/// stopped, and what it used in all.
type Ended = (Option<Box<Notification>>, Usage);

/// Runs `child`, which the Agent call `call` started in the foreground, on a thread of its own,
/// and waits for its end, or, when it moves, until the delay has passed by `pace`, after which it
/// goes on in the background. The listings have it as `listed`. What answers the call, nothing when the Turn or
/// the sub-agent was stopped, or why it could not be launched.
#[allow(clippy::too_many_arguments)]
pub(super) fn run<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    mut child: Child,
    listed: Listed,
    pace: Option<&dyn Pace>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    observe: &mut dyn FnMut(Step<'_>, Meta),
) -> Result<Option<ToolResult>, String> {
    let (tell, told) = mpsc::channel();
    let awaited = Awaited(Arc::new(Mutex::new(State::Waiting)), tell);
    child.awaited = Some(awaited.clone());
    let started = child.subagent();
    let id = started.id.clone();
    let since = pace.map(|pace| (pace, pace.now()));
    let launched = launch(actions, &call.id, &started.description, child)?;
    let run = actions.agents.cancel_of(&id).cloned();
    let print = actions.judged().entrypoint == Entrypoint::Print;
    if let Some(task) = actions.agents.active().find(|task| task.task.id == id) {
        if print {
            observe(Step::Delegated(task), Meta::Ordinary);
        }
    }
    observe(Step::AgentStarted(&started), Meta::Ordinary);
    let waited = match &run {
        Some(run) => wait(&told, &awaited, since, (cancel, run), observe),
        // No Client started it: there is nothing to wait for.
        None => {
            awaited.move_on();
            None
        }
    };
    let Some((end, used)) = waited else {
        actions.agents.stats.launched += 1;
        actions.agents.listed.push(listed);
        return Ok(Some(ToolResult::ran(&call.id, launched, None)));
    };
    observe(Step::AgentSpent(&used), Meta::Ordinary);
    let result = match &mut *awaited.state() {
        State::Ended(result) => result.take(),
        _ => None,
    };
    let ended = end.map(|end| end.ended);
    let (Some(ended), Some(result)) = (ended, result) else {
        actions.agents.stop(&id);
        return Ok(None);
    };
    let status = tell_end(&ended, print, observe);
    actions.agents.finish(&id, status);
    let stats = &mut actions.agents.stats;
    match status {
        Status::Completed => stats.completed += 1,
        _ => stats.failed += 1,
    }
    if let Some(launched) = ended.launched {
        denials.extend(launched.denials);
        stats.absorb(&launched.stats);
    }
    actions.agents.listed.push(listed.ended_within(status));
    Ok(Some(result))
}

/// Waits for the end that `told` brings, telling `observe` what the sub-agent does until then,
/// while neither the Turn's `cancel` nor the sub-agent's own `run` stops it. Nothing once it went
/// on in the background, when the delay has passed since `since`, the time and what it is by.
fn wait(
    told: &Receiver<Told>,
    awaited: &Awaited,
    since: Option<(&dyn Pace, Instant)>,
    (cancel, run): (&Cancel, &Cancel),
    observe: &mut dyn FnMut(Step<'_>, Meta),
) -> Option<Ended> {
    let mut late = false;
    loop {
        // Once it moved, what was told before still counts as the call's.
        let next = match late {
            true => told.try_recv().map_err(|_| RecvTimeoutError::Disconnected),
            false => told.recv_timeout(STEP),
        };
        match next {
            Ok(Told::Part(part)) => observe(Step::AgentPart(&part), Meta::Ordinary),
            Ok(Told::Reply(text, content)) => {
                observe(Step::AgentReply(&text, &content), Meta::Ordinary);
            }
            Ok(Told::Progress(progress)) => observe(Step::Progress(&progress), Meta::Ordinary),
            Ok(Told::Answered(answered, meta)) => {
                let (tool, result, report) = &*answered;
                observe(Step::AgentAnswered(tool, result, report), meta);
            }
            Ok(Told::Ended(end, used)) => return Some((end, used)),
            Err(_) if late => return None,
            Err(_) => {}
        }
        if late {
            continue;
        }
        if cancel.is_cancelled() || run.is_cancelled() {
            // Its thread winds down by itself, and tells nobody.
            run.stop();
            if awaited.end(None) {
                return Some((None, Usage::default()));
            }
        }
        let passed = |(pace, since): (&dyn Pace, Instant)| {
            pace.now().saturating_duration_since(since) >= DELAY
        };
        late = since.is_some_and(passed) && awaited.move_on();
    }
}

/// Tells `observe` that the sub-agent of the task `ended` ended within its call: in print mode
/// as its records tell it, in the shell as its row shows it. How it ended.
fn tell_end(ended: &Background, print: bool, observe: &mut dyn FnMut(Step<'_>, Meta)) -> Status {
    let end = ended.launched.as_ref().and_then(|agent| agent.end.as_ref());
    if print {
        observe(Step::Delegated(ended), Meta::Ordinary);
    } else if let Some(Ok(end)) = end {
        let done = Progress::done(&ended.task.id, &ended.call, end);
        observe(Step::Progress(&done), Meta::Ordinary);
    }
    match end {
        Some(Ok(_)) => Status::Completed,
        _ => Status::Failed,
    }
}
