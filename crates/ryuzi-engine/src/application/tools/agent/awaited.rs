//! An Agent call that waits for a sub-agent on a thread of its own, which with
//! RYUZI_AUTO_BACKGROUND_TASKS goes on in the background once the call has waited for the delay
//! (F12 R34; fixtures/background/agent-switches-print.json and agent-switches-120x40.json). A
//! sub-agent that ends before is one that ran within its call: what it does is told as it
//! happens, its usage and denied calls are the Turn's, and the call hands its report back. After
//! the move it is a background sub-agent like any other, and its end starts a Turn.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::super::messaging::Status;
use super::super::{
    Actions, Background, Cancel, Effects, Meta, Notification, Report, Step, ToolResult,
};
use super::progress::Steady;
use super::resume::WINDING_DOWN;
use super::{launch, worktree_lines, Child, Pace, Progress};
use crate::application::retry::Interrupt;
use crate::domain::action::{Content, ToolUse};
use crate::domain::journal::INTERRUPTED;
use crate::domain::session::Entrypoint;
use crate::domain::turn::{Event as Part, TurnError, Usage};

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
    /// A request of it, or of a sub-agent within its calls, goes out, or is answered.
    Asking(bool),
    /// A request of it, or of what runs within its calls, used this.
    Spent(Usage),
    /// It ended, with no notification when it was stopped.
    Ended(Option<Box<Notification>>),
}

/// Who takes up the sub-agent's end.
#[derive(Debug)]
enum State {
    /// Its call, which waits for it.
    Waiting,
    /// Its call, which this answers: nothing when the sub-agent was stopped.
    Ended(Option<ToolResult>),
    /// Its call, which it answered.
    Answered,
    /// Its call, which the person's stop of the sub-agent alone answers.
    Stopped,
    /// The main conversation: it goes on in the background.
    Moved,
}

/// The wait of a call for its sub-agent, which the call, the sub-agent's thread and the Client
/// share, with the interrupt of the call's Turn. Every clone is the same wait.
#[derive(Clone)]
pub struct Awaited(Arc<Mutex<State>>, Sender<Told>, Interrupt);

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

    /// The interrupt of the Turn whose call waits, while it does.
    pub(super) fn waits(&self) -> Option<Interrupt> {
        matches!(*self.state(), State::Waiting).then(|| self.2.clone())
    }

    /// Whether the sub-agent went on in the background.
    pub fn moved(&self) -> bool {
        matches!(*self.state(), State::Moved)
    }

    /// Whether the sub-agent ended within its call, which tells its end.
    pub fn ended_within(&self) -> bool {
        matches!(
            *self.state(),
            State::Ended(_) | State::Answered | State::Stopped
        )
    }

    /// Whether the sub-agent was stopped while its call waited for it, by the person alone or
    /// with the Turn.
    pub fn stopped(&self) -> bool {
        matches!(*self.state(), State::Ended(None) | State::Stopped)
    }

    /// The person stops the sub-agent, and not the Turn whose call waits for it. Whether that
    /// call tells of it: not once the sub-agent went on in the background.
    pub fn stop_by_person(&self) -> bool {
        let mut state = self.state();
        if let State::Waiting = *state {
            *state = State::Stopped;
        }
        !matches!(*state, State::Moved)
    }

    /// Whether the person stopped the sub-agent alone while its call waited for it.
    pub fn stopped_by_person(&self) -> bool {
        matches!(*self.state(), State::Stopped)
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

    /// Tells the call that a request goes `out`, or that it is answered.
    pub(in crate::application) fn asking(&self, out: bool) {
        self.tell(Told::Asking(out));
    }

    /// Tells the call what a request used. The Turn counts it once the sub-agent ended within
    /// the call, however it ended.
    pub(in crate::application) fn spent(&self, used: &Usage) {
        self.tell(Told::Spent(used.clone()));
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
    /// notification `end`. Whether it does.
    pub(in crate::application) fn done(&self, end: Option<&Notification>) -> bool {
        // A run that did not come to its end was stopped.
        self.end(None) && {
            self.tell(Told::Ended(end.cloned().map(Box::new)));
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

/// What a sub-agent that ended within its call told that call: its notification, unless it was
/// stopped, whether a request of it was out, what it used, and the calls it was denied.
#[derive(Default)]
struct Within {
    end: Option<Box<Notification>>,
    asking: bool,
    used: Usage,
    denied: Vec<ToolUse>,
}

impl Within {
    /// Takes up what was `told`, telling `observe` what the sub-agent does. Whether it ended.
    fn take_up(&mut self, told: Told, observe: &mut dyn FnMut(Step<'_>, Meta)) -> bool {
        match told {
            Told::Part(part) => observe(Step::AgentPart(&part), Meta::Ordinary),
            Told::Reply(text, content) => {
                observe(Step::AgentReply(&text, &content), Meta::Ordinary);
            }
            Told::Progress(progress) => observe(Step::Progress(&progress), Meta::Ordinary),
            Told::Answered(answered, meta) => {
                let (tool, result, report) = &*answered;
                if matches!(report, Report::Denied | Report::RedirectionDenied(_)) {
                    self.denied.push(tool.clone());
                }
                observe(Step::AgentAnswered(tool, result, report), meta);
            }
            Told::Asking(out) => self.asking = out,
            Told::Spent(used) => self.used = std::mem::take(&mut self.used) + used,
            Told::Ended(end) => {
                self.end = end;
                return true;
            }
        }
        false
    }
}

/// What a call that waited for its sub-agent came to.
pub(super) enum Answered {
    Result(ToolResult),
    /// The Turn was stopped: the lines that name the worktree the sub-agent left.
    Stopped(String),
}

/// Runs `child`, which the Agent call `call` started in the foreground, on a thread of its own,
/// and waits for its end, or, when it moves, until the delay has passed by `pace`, after which it
/// goes on in the background, where the listings show it. What answers the call, or why it could
/// not be launched. In print mode a stop while a request of the sub-agent is out interrupts the
/// Turn, as it does one that asks within the Turn.
/// The person's stop of the sub-agent alone answers the call, and the Turn goes on
/// (fixtures/background/agent-switch-rows-120x40.json, row-x and view-esc). A stop of either kind
/// names the worktree that the sub-agent left, whose end is waited for (ADR 0096).
#[allow(clippy::too_many_arguments)]
pub(super) fn run<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    mut child: Child,
    pace: Option<&dyn Pace>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    observe: &mut dyn FnMut(Step<'_>, Meta),
) -> Result<Answered, TurnError> {
    let (tell, told) = mpsc::channel();
    let waits = cancel.interrupt.clone();
    let awaited = Awaited(Arc::new(Mutex::new(State::Waiting)), tell, waits);
    child.awaited = Some(awaited.clone());
    let (inbox, worktree) = (child.inbox.clone(), child.choices.worktree.clone());
    let started = child.subagent();
    let id = started.id.clone();
    let since = pace.map(|pace| (pace, pace.now()));
    let launched =
        launch(actions, &call.id, &started.description, child).map_err(TurnError::Invalid)?;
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
    let Some(within) = waited else {
        actions.agents.stats.launched += 1;
        inbox.show();
        return Ok(Answered::Result(ToolResult::ran(&call.id, launched, None)));
    };
    observe(Step::AgentSpent(&within.used), Meta::Ordinary);
    let (result, alone) = {
        let mut state = awaited.state();
        let result = match &mut *state {
            State::Ended(result) => result.take(),
            _ => None,
        };
        if result.is_some() {
            *state = State::Answered;
        }
        (result, matches!(*state, State::Stopped))
    };
    let ended = within.end.map(|end| end.ended);
    let (Some(ended), Some(result)) = (ended, result) else {
        actions.agents.stop(&id);
        denials.extend(within.denied);
        if print && within.asking && cancel.is_cancelled() {
            return Err(TurnError::Interrupted);
        }
        // A Turn the person left records no result anymore, and frees the Actions at once.
        let told = alone || cancel.begin_result().is_ok();
        let left = told.then(|| worktree.left(WINDING_DOWN)).flatten();
        let left = worktree_lines(left.as_ref());
        return Ok(match alone {
            true => {
                let text = format!("{INTERRUPTED}{left}");
                Answered::Result(ToolResult::ran(&call.id, text, Some(true)))
            }
            false => Answered::Stopped(left),
        });
    };
    if let Some(Ok(end)) = ended.launched.as_ref().and_then(|agent| agent.end.as_ref()) {
        actions.agents.totals = Some(end.totals());
    }
    let status = tell_end(&ended, print, observe);
    if let Some(at) = actions.agents.newest(&id) {
        actions.agents.finish(at, status);
    }
    let stats = &mut actions.agents.stats;
    match status {
        Status::Completed => stats.completed += 1,
        _ => stats.failed += 1,
    }
    if let Some(launched) = ended.launched {
        denials.extend(launched.denials);
        stats.absorb(&launched.stats);
    }
    // One that left nothing to go on from, as one that was not started, is not known any more.
    if !inbox.keeps() {
        actions.agents.known.remove(&id);
    }
    Ok(Answered::Result(result))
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
) -> Option<Within> {
    let mut within = Within::default();
    let mut late = false;
    loop {
        // Once it moved, what was told before still counts as the call's.
        let next = match late {
            true => told.try_recv().map_err(|_| RecvTimeoutError::Disconnected),
            false => told.recv_timeout(STEP),
        };
        match next {
            Ok(told) => {
                if within.take_up(told, observe) {
                    return Some(within);
                }
            }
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
                // What it used and was denied until now is the Turn's all the same.
                while let Ok(told) = told.try_recv() {
                    within.take_up(told, observe);
                }
                return Some(within);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn awaited() -> (Awaited, Receiver<Told>) {
        let (tell, told) = mpsc::channel();
        let waits = Interrupt::default();
        (
            Awaited(Arc::new(Mutex::new(State::Waiting)), tell, waits),
            told,
        )
    }

    fn used(input_tokens: u64) -> Usage {
        Usage {
            input_tokens,
            ..Usage::default()
        }
    }

    /// A Turn that is stopped while its call waits counts what the sub-agent used and was denied
    /// until then, as when the sub-agent ran within the Turn, and stops it.
    #[test]
    fn a_stopped_turn_counts_what_its_sub_agent_used_and_was_denied() {
        let (awaited, told) = awaited();
        let (cancel, run) = (Cancel::default(), Cancel::default());
        awaited.spent(&used(12));
        let denied = ToolUse {
            id: "denied".into(),
            name: "Bash".into(),
            input: serde_json::Map::new(),
        };
        let result = ToolResult::not_run(&denied.id, "No.");
        awaited.answered(&denied, &result, &Report::Denied, Meta::Ordinary);
        awaited.spent(&used(5));
        cancel.cancel();
        let within = wait(&told, &awaited, None, (&cancel, &run), &mut |_, _| {}).unwrap();
        assert_eq!(within.used, used(17));
        assert_eq!(within.denied, [denied]);
        assert!(within.end.is_none() && run.is_cancelled() && !awaited.stopped_by_person());
    }

    /// The person's stop and the move come in one order: the first of them holds, so that the
    /// stop is told by the call or by a notification, and never by both or neither.
    #[test]
    fn the_stop_and_the_move_of_a_sub_agent_hold_in_the_order_they_came() {
        let (first, _told) = awaited();
        assert!(first.stop_by_person());
        assert!(!first.move_on() && first.ended_within() && !first.moved());
        let (second, _told) = awaited();
        assert!(second.move_on());
        assert!(!second.stop_by_person() && !second.end(None) && second.moved());
        // One that ended before is told by its report.
        let (third, _told) = awaited();
        assert!(third.end(Some(ToolResult::ran("call", "Report.", None))));
        assert!(third.stop_by_person() && !third.stopped_by_person() && !third.move_on());
    }
}
