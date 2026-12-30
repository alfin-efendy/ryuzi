//! Nested sub-agents and the limits on sub-agents (spec f12-background-and-delegated-work R6 and
//! R23): a sub-agent below the spawn depth limit is offered the Agent tool and launches sub-agents
//! of its own; at most a set number of sub-agents run at once, the nested ones included; a
//! background sub-agent with no progress for the stall timeout is ended
//! (fixtures/background/subagent-limits-print.json, nested-agents-120x40.json and
//! nested-agents-held-120x40.json).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::super::messaging::{Inbox, Listed, Spelling};
use super::super::{Actions, Arrived, Cancel, Effects, Judgement, Notification};
use super::{Child, Runner, Stats, SPEC};
use crate::application::chat::Outgoing;
use crate::domain::action::{Content, ToolUse};
use crate::domain::cross_session::same_name;
use crate::domain::session::{Entrypoint, Message};
use crate::domain::turn::Usage;

/// How often a sub-agent that waits for the ends of its own sub-agents looks whether it was
/// stopped.
const WAIT_STEP: Duration = Duration::from_millis(50);

/// The limits on sub-agents: RYUZI_MAX_SUBAGENT_SPAWN_DEPTH, RYUZI_MAX_CONCURRENT_SUBAGENTS and
/// RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS, the comparator's CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH,
/// CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS and CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS (ADR 0004).
/// Without them a sub-agent may launch sub-agents down to the third level (chunk-g98jnj7w.js,
/// `WL`), twenty run at once (chunk-apeq4vjx.js, `Zon`), and no stall timeout applies: the
/// comparator's default derives from a stream idle timeout Ryuzi does not have yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A sub-agent at this depth or deeper is offered no Agent tool; the main conversation's
    /// sub-agents are at depth 1.
    pub depth: usize,
    pub concurrent: usize,
    pub stall: Option<Duration>,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            depth: 3,
            concurrent: 20,
            stall: None,
        }
    }
}

impl Limits {
    /// The limits the variables `var` give: a value of digits alone, at least 1 (the stall
    /// timeout at most 2147483647); any other value leaves the default (chunk-gw03y702.js,
    /// `U.int({min:1,digitsOnly:!0})`).
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str, max: u64| {
            let value = var(name)?;
            let value = value.trim();
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            value.parse::<u64>().ok().filter(|n| (1..=max).contains(n))
        };
        let defaults = Limits::default();
        let count = |name| number(name, u64::MAX).map(|n| usize::try_from(n).unwrap_or(usize::MAX));
        Limits {
            depth: count("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH").unwrap_or(defaults.depth),
            concurrent: count("RYUZI_MAX_CONCURRENT_SUBAGENTS").unwrap_or(defaults.concurrent),
            stall: number("RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS", 2_147_483_647)
                .map(Duration::from_millis),
        }
    }
}

/// The sub-agents of a Session that were launched and have not ended, at any depth: the main
/// conversation's Actions and each sub-agent's share it.
#[derive(Debug, Default, Clone)]
pub(super) struct Running(Arc<AtomicUsize>);

impl Running {
    #[cfg(test)]
    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }

    /// A place among them, whatever their number.
    fn taken(&self) -> Slot {
        self.0.fetch_add(1, Ordering::SeqCst);
        Slot(self.0.clone())
    }

    fn slot(&self, limit: usize) -> Option<Slot> {
        // Different workers can prepare launches together. Check and reserve in one update.
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < limit).then(|| n + 1)
            })
            .ok()
            .map(|_| Slot(self.0.clone()))
    }
}

/// A sub-agent's place among those running, given up when it ends.
#[derive(Debug)]
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Each sub-agent and teammate the conversation started, at any depth and after its end too, in
/// the order they were started: the main conversation's Actions, each sub-agent's and each
/// teammate's share them, so that a message one sends reaches any other, and one to a name of
/// theirs goes to no other Session (chunk-xs97k5af.js `me`, `agentNameRegistry`).
#[derive(Debug, Default, Clone)]
pub(in super::super) struct Known(Arc<Mutex<Vec<Listed>>>);

impl Known {
    fn all(&self) -> MutexGuard<'_, Vec<Listed>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn add(&self, agent: Listed) {
        self.all().push(agent);
    }

    /// The sub-agent `id` was not started after all.
    pub(super) fn remove(&self, id: &str) {
        self.all().retain(|agent| agent.id != id);
    }

    /// Whether `to` is the agent ID or the name of one.
    pub(in super::super) fn hold(&self, to: &str) -> bool {
        self.all().iter().any(|agent| agent.called(to, same_name))
    }

    /// Whether `to` is the agent ID or the name of a sub-agent, the teammates apart, compared by
    /// `is`.
    pub(in super::super) fn hold_sub_agent(&self, to: &str, is: Spelling) -> bool {
        let all = self.all();
        let mut sub_agents = all.iter().filter(|agent| !agent.teammate);
        sub_agents.any(|agent| agent.called(to, is))
    }

    /// The sub-agents, the teammates apart, as each stands now.
    pub(in super::super) fn sub_agents(&self) -> Vec<Listed> {
        let all = self.all();
        let sub_agents = all.iter().filter(|agent| !agent.teammate);
        sub_agents.map(Listed::now).collect()
    }
}

/// Where a sub-agent stands: its depth, the sub-agent that launched it, if one did, and its
/// place among the sub-agents running.
#[derive(Debug)]
pub(super) struct Place {
    pub(super) depth: usize,
    pub(super) parent: Option<String>,
    /// Held until the sub-agent ends: dropping it gives the place up. A workflow's agent holds
    /// none: its run's own gate limits it, and neither does an observer
    /// ([`Place::outside_the_count`]).
    _slot: Option<Slot>,
}

impl Place {
    /// The place of a workflow's agent (F12 R66; ticket 44), an observer (R64) or a teammate
    /// (R62): the main conversation's sub-agent, outside the Agent tool's count of sub-agents
    /// running.
    pub(super) fn outside_the_count() -> Place {
        Place {
            depth: 1,
            parent: None,
            _slot: None,
        }
    }

    /// Gives up its place among the sub-agents running.
    pub(super) fn release(&mut self) {
        self._slot = None;
    }
}

impl Runner {
    /// The place of a resumed sub-agent: one of the main conversation's, counted among those
    /// running, and past the limit on launches (agent-resume-print.json, p-limit).
    pub(super) fn resumed_place(&self) -> Place {
        Place {
            depth: 1,
            parent: None,
            _slot: Some(self.running.taken()),
        }
    }

    /// The runner of a background sub-agent's own Actions: the agent types, the variables and
    /// the limits of this one, and the same count of running sub-agents, so that the sub-agent
    /// launches sub-agents of its own as these Actions do.
    pub(super) fn for_worker(&self) -> Runner {
        Runner {
            peers: self.peers.clone(),
            known: self.known.clone(),
            to_main: self.to_main.clone(),
            context: self.context.clone(),
            file_agents: self.file_agents.clone(),
            built_ins: self.built_ins.clone(),
            fork: self.fork,
            apart: self.apart,
            foreground: self.foreground,
            max_turns: self.max_turns,
            defaults: self.defaults.clone(),
            models: self.models.clone(),
            own_models: self.own_models.clone(),
            elsewhere: self.elsewhere.clone(),
            home: self.home.clone(),
            limits: self.limits,
            running: self.running.clone(),
            worktree_root: self.worktree_root.clone(),
            team: self.team.clone(),
            alone: self.alone.clone(),
            observers_on: self.observers_on,
            observing: self.observing.clone(),
            own_servers: self.own_servers.clone(),
            summaries: self.summaries.as_ref().map(super::Summaries::for_worker),
            keep: self.keep.clone(),
            ..Runner::default()
        }
    }

    /// The stall timeout of the background sub-agents these Actions launch.
    pub fn stall(&self) -> Option<Duration> {
        self.limits.stall
    }

    /// The progress summaries of the background sub-agents these Actions launch, if on.
    pub fn summaries(&self) -> Option<super::Summaries> {
        self.summaries.clone()
    }

    /// The history of the teammate this worker runs is summarized before a Turn when `condenses`
    /// says so.
    pub(in crate::application) fn condense_when(&mut self, condenses: super::Condenses) {
        self.condenses = Some(condenses);
    }

    /// `outgoing` answers the conversation as this worker's sub-agent starts. What a sub-agent
    /// starts itself keeps what answered as that one did.
    pub(in crate::application) fn started_on(&mut self, outgoing: &Arc<Outgoing>) {
        self.home.get_or_insert_with(|| outgoing.clone());
    }

    /// `writer` writes the progress summaries of this worker and of what it launches.
    pub(in crate::application) fn write_labels_with(&mut self, writer: super::Writer) {
        if let Some(summaries) = &mut self.summaries {
            summaries.written_by(writer);
        }
    }
}

impl Stats {
    /// Adds the launches and ends a background sub-agent's own Actions counted.
    pub(super) fn absorb(&mut self, other: &Stats) {
        self.background += other.background;
        self.foreground += other.foreground;
        self.unset += other.unset;
        self.launched += other.launched;
        self.completed += other.completed;
        self.failed += other.failed;
        self.stopped_by_system += other.stopped_by_system;
        self.max_depth = self.max_depth.max(other.max_depth);
        self.by_subagents += other.by_subagents;
        self.refused_concurrency += other.refused_concurrency;
        for (name, launches) in &other.by_type {
            match self.by_type.iter_mut().find(|(known, _)| known == name) {
                Some((_, known)) => *known += launches,
                None => self.by_type.push((name.clone(), *launches)),
            }
        }
        self.spent(None, &other.usage);
        for (model, usage) in &other.models {
            self.spent(Some(model), usage);
        }
    }

    /// Adds the `usage` of agents on the Model ID `model`, `None` for the main Model.
    pub(in crate::application::tools) fn spent(&mut self, model: Option<&str>, usage: &Usage) {
        let total = match model {
            None => &mut self.usage,
            Some(model) => {
                let known = self.models.iter().position(|(known, _)| known == model);
                let at = known.unwrap_or_else(|| {
                    self.models.push((model.to_owned(), Usage::default()));
                    self.models.len() - 1
                });
                &mut self.models[at].1
            }
        };
        *total = std::mem::take(total) + usage.clone();
    }

    /// Counts a launch at `depth`.
    pub(super) fn launched_at(&mut self, depth: usize) {
        self.max_depth = self.max_depth.max(depth);
        if depth > 1 {
            self.by_subagents += 1;
        }
    }
}

/// The refusal of a launch while as many sub-agents as the limit allows run already, counted
/// under the refused launches; the call counts nothing else (subagent-limits-print.json,
/// concurrency). The first sentences are the comparator's (chunk-g998fret.js, `Ro`); the
/// guidance after them is Ryuzi's own (ADR 0025, ADR 0079).
fn refused(limit: usize) -> String {
    format!(
        "Concurrent subagent limit reached. You can run {limit} subagents at once. Leave this \
         launch: calling Agent again now is refused the same way, so finish the work with your \
         own tools or wait for a running sub-agent to end. The user can raise \
         RYUZI_MAX_CONCURRENT_SUBAGENTS to allow more at once."
    )
}

/// Where a sub-agent the call that runs on `actions` launches stands: one level below the
/// sub-agent whose call it is, if any, and among the sub-agents running.
pub(super) fn place<E: Effects>(actions: &mut Actions<E>) -> Result<Place, String> {
    let limit = actions.agents.limits.concurrent;
    let Some(slot) = actions.agents.running.slot(limit) else {
        actions.agents.stats.refused_concurrency += 1;
        return Err(refused(limit));
    };
    let owner = actions.agent_owner.as_ref();
    Ok(Place {
        depth: owner.map_or(1, |owner| owner.depth + 1),
        parent: owner.map(|owner| owner.id.clone()),
        _slot: Some(slot),
    })
}

/// Keeps the Agent tool from `child`, the judgement of a sub-agent at `depth`, once that depth
/// reaches the limit: it is not offered, and a call of it is refused as a tool that is not
/// among the tools available here (subagent-limits-print.json, depth-fg and depth-bg).
pub(super) fn limit_depth(child: &mut Judgement, depth: usize, limits: &Limits) {
    if depth >= limits.depth && !child.agent_exclusions.contains(&SPEC.name) {
        child.agent_exclusions.push(SPEC.name);
    }
}

/// Whether the Agent `call` that runs on `actions` is a print mode sub-agent's: it launches its
/// sub-agent in the background only when the call or the type's definition asks for it, and
/// runs it within the call otherwise (subagent-limits-print.json, nested-fg and nested-bg;
/// chunk-g998fret.js, `dr` with `callerIsHeadlessSubagent`).
pub(super) fn headless<E: Effects>(
    actions: &Actions<E>,
    call: &ToolUse,
    child: &Child,
) -> Option<bool> {
    if actions.agent_owner.is_none() || actions.judged().entrypoint != Entrypoint::Print {
        return None;
    }
    let asked = matches!(call.input.get("run_in_background"), Some(value) if value == true);
    Some(asked || child.background)
}

/// Whether a background sub-agent waits for its own sub-agents once its Turn has ended: the
/// shell's does, and hears of each end in a Turn of its own (nested-agents-held-120x40.json);
/// print mode's ends at once, its sub-agents' ends going to the main conversation
/// (subagent-limits-print.json, nested-bg).
pub(super) fn waits<E: Effects>(actions: &Actions<E>) -> bool {
    actions.judged().entrypoint == Entrypoint::Shell
}

/// The ends of the sub-agents that `actions`, a background sub-agent's, launched, of the runs its
/// messages started (sub-agent-messages-120x40.json, t-ended), which the main conversation holds,
/// and of its commands that a message moved to the background
/// (send-message-delivery-120x40.json, t-ping): those that arrived, or else, while one still runs,
/// the next ones to arrive. None once none runs or `cancel` stopped the sub-agent. No lock is held
/// while it waits.
pub(super) fn ends<E: Effects>(
    actions: &mut Actions<E>,
    cancel: &Cancel,
) -> Option<Vec<Notification>> {
    loop {
        actions.take_arrivals();
        if !actions.agents.forwarded.is_empty() {
            actions.take_up_ends();
        }
        let forwarded = &actions.agents.forwarded;
        let (ends, rest): (Vec<Notification>, Vec<Notification>) = (actions.taken.drain(..))
            .partition(|told| {
                told.ended.launched.is_some() || forwarded.contains(&told.ended.task.id)
            });
        actions.taken.extend(rest);
        let mut own = actions.own_ends();
        own.extend(ends);
        let ends = own;
        if !ends.is_empty() {
            let forwarded = &mut actions.agents.forwarded;
            forwarded.retain(|id| !ends.iter().any(|told| &told.ended.task.id == id));
            return Some(ends);
        }
        let agents = &actions.agents;
        let waits =
            !(agents.active.is_empty() && agents.owed.is_empty() && agents.forwarded.is_empty());
        if !waits || cancel.is_cancelled() {
            return None;
        }
        match actions.arrivals.1.recv_timeout(WAIT_STEP) {
            Ok(arrived) => actions.take_arrival(arrived),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}

/// The prompt of the Turn that the ends `told` start: one end's prompt, or the prompts of
/// several, each a block of one message, as the main conversation's.
pub(super) fn told(told: &[Notification]) -> Message {
    match told {
        [one] => Message::User(one.prompt.clone()),
        many => Message::UserBlocks(
            many.iter()
                .map(|told| Content::Text(told.prompt.clone()))
                .collect(),
        ),
    }
}

impl<E: Effects> Actions<E> {
    /// Hands the background sub-agent these Actions, a print mode sub-agent's, launched last over
    /// to the main conversation's Actions, through their arrivals `to`: they hold it as running,
    /// take up its end, and stop it as they stop their own (subagent-limits-print.json,
    /// nested-bg). Whether it reached them.
    pub fn hand_over_agent(&mut self, to: &Sender<Arrived>) -> bool {
        let Some(active) = self.agents.active.pop() else {
            return false;
        };
        to.send(Arrived::adopting(active)).is_ok()
    }

    /// Hands the run that a message of the shell's sub-agent whose Turn these Actions run started
    /// last over to the main conversation's Actions, through their arrivals `to`: it goes on
    /// without its sender (sub-agent-senders-120x40.json, t-sender-panel), which waits for its end
    /// once its own Turn is over (sub-agent-messages-120x40.json, t-ended), unless a call waits for
    /// the sender itself.
    pub(in crate::application) fn hand_over_resumed(&mut self, to: &Sender<Arrived>) {
        let waits = (self.agent_owner.as_ref()).is_some_and(|own| !own.foreground);
        if let Some(active) = self.agents.active.last().filter(|_| waits) {
            let send = active.task.call.clone();
            let run = active.cancel.clone();
            self.agents.owed.extend(run.map(|run| (send, run)));
        }
        self.hand_over_agent(to);
    }

    /// The ends that came of the runs which messages of the sub-agent whose Turn these Actions run
    /// started: it waits for them no more, nor for those of runs that were stopped, which nobody
    /// tells it.
    pub(in super::super) fn own_ends(&mut self) -> Vec<Notification> {
        let ends = self.inbox().map(Inbox::take_ends).unwrap_or_default();
        self.agents.owed.retain(|(send, run)| {
            !run.is_cancelled() && !ends.iter().any(|told| told.ended.call == *send)
        });
        ends
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::tools::tests::{call, places, reply, Memory};
    use crate::application::tools::{run_turn, Answer};

    /// Both workers saw the last place free. The second reservation must still fail.
    #[test]
    fn two_workers_cannot_take_the_same_last_place() {
        let mut a = Memory::default();
        let mut b = Memory::default();
        let mut first = Actions::new(Default::default(), places(), &mut a);
        let mut second = Actions::new(Default::default(), places(), &mut b);
        first.agents.limits.concurrent = 1;
        second.agents = first.agents.for_worker();
        assert_eq!(first.agents.running.count(), 0);
        assert_eq!(second.agents.running.count(), 0);
        let winner = place(&mut first).unwrap();
        let loser = place(&mut second);
        assert_eq!(second.agents.running.count(), 1);
        assert_eq!(second.agents.stats.refused_concurrency, 1);
        assert!(loser.is_err());
        drop(winner);
        assert_eq!(second.agents.running.count(), 0);
    }

    /// A launch its isolation refuses is refused before it takes a place: with every place
    /// taken it still gets the isolation's refusal, and neither the count of running sub-agents
    /// nor the concurrency refusals change.
    #[test]
    fn a_launch_refused_for_its_isolation_takes_no_place() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Default::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.agents.limits.concurrent = 1;
        let call = ToolUse {
            id: "call".into(),
            name: "Agent".into(),
            input: serde_json::from_str(
                r#"{"description":"D","prompt":"P.","isolation":"worktree"}"#,
            )
            .unwrap(),
        };
        for held in [0, 1] {
            let _held = (held == 1).then(|| place(&mut actions).unwrap());
            let refused = super::super::prepare(&mut actions, &call, &[], "model", false).err();
            assert_eq!(refused.as_deref(), Some(super::super::NO_REPOSITORY));
            assert_eq!(actions.agents.running.count(), held);
            assert_eq!(actions.agents.stats.refused_concurrency, 0);
        }
    }

    /// The calls denied to a sub-agent are listed with those of the one whose call it runs
    /// within, in the order they were made (fixtures/background/agent-modes-print.json, resumers,
    /// no background).
    #[test]
    fn a_turn_lists_the_calls_denied_to_a_nested_sub_agent() {
        let uses = |id: &str, name: &str, input: &str| {
            reply(vec![Content::ToolUse(call(id, name, input))], "tool_use")
        };
        let write = |id: &str| uses(id, "Write", r#"{"file_path":"a.txt","content":"x"}"#);
        let agent = |id: &str| {
            let input = r#"{"description":"Work","prompt":"Look.","run_in_background":false}"#;
            uses(id, "Agent", input)
        };
        let done = || reply(vec![Content::Text("Done.".into())], "end_turn");
        let replies = [
            agent("outer"),
            write("first"),
            agent("inner"),
            write("second"),
            done(),
            write("third"),
            done(),
            done(),
        ];
        let mut replies = replies.into_iter();
        let mut memory = Memory::default();
        let mut actions = Actions::new(Default::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let turn = run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        let denied: Vec<&str> = turn.denials.iter().map(|call| call.id.as_str()).collect();
        assert_eq!(denied, ["first", "second", "third"]);
    }

    #[test]
    fn a_queued_subtask_counts_until_it_is_discarded() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Default::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.agents.limits.concurrent = 1;
        actions.queue_subtask("First", &[], "model").unwrap();
        assert_eq!(actions.agents.running.count(), 1);
        assert!(actions.queue_subtask("Second", &[], "model").is_err());
        actions.agents.discard_launches();
        assert_eq!(actions.agents.running.count(), 0);
        actions.queue_subtask("Third", &[], "model").unwrap();
        actions.leave_session();
        assert_eq!(actions.agents.running.count(), 0);
    }

    #[test]
    fn the_limits_are_read_under_ryuzi_names_with_the_comparators_defaults() {
        assert_eq!(Limits::from_env(|_| None), Limits::default());
        assert_eq!(
            Limits::default(),
            Limits {
                depth: 3,
                concurrent: 20,
                stall: None
            }
        );
        let limits = Limits::from_env(|name| match name {
            "RYUZI_MAX_SUBAGENT_SPAWN_DEPTH" => Some("1".into()),
            "RYUZI_MAX_CONCURRENT_SUBAGENTS" => Some(" 2 ".into()),
            "RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS" => Some("3000".into()),
            _ => None,
        });
        assert_eq!(
            limits,
            Limits {
                depth: 1,
                concurrent: 2,
                stall: Some(Duration::from_millis(3000))
            }
        );
        // The comparator's names, zero, signs and other text leave the defaults.
        for value in ["0", "-1", "+2", "two", "2.5", ""] {
            let limits = Limits::from_env(|name| match name {
                "CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH"
                | "RYUZI_MAX_SUBAGENT_SPAWN_DEPTH"
                | "RYUZI_MAX_CONCURRENT_SUBAGENTS" => Some(value.into()),
                _ => None,
            });
            assert_eq!(limits, Limits::default(), "{value:?}");
        }
        let long = Limits::from_env(|name| {
            (name == "RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS").then(|| "2147483648".into())
        });
        assert_eq!(long.stall, None);
    }

    #[test]
    fn a_slot_counts_until_it_is_given_up() {
        let running = Running::default();
        let first = running.slot(2).unwrap();
        let second = running.clone().slot(2).unwrap();
        assert_eq!(running.count(), 2);
        drop(first);
        assert_eq!(running.count(), 1);
        drop(second);
        assert_eq!(running.count(), 0);
    }
}
