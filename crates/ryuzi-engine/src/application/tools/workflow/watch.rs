//! What a Client shows of a run it launched (F12 R66; ticket 53), read without the Session's
//! Actions, which a Turn may hold.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::{Agents, State};

/// Follows one run: its Task, how it stands and what its agents came to.
#[derive(Debug, Clone)]
pub struct Watch {
    /// The run's ID.
    pub(super) id: String,
    /// What its meta says it does.
    pub(super) description: String,
    /// The Task that runs it.
    pub task: String,
    /// Its meta's name.
    pub name: String,
    pub(super) started: Instant,
    /// How and when the run ended, once it did: the run sets it.
    pub(super) ended: Arc<OnceLock<(State, Instant)>>,
    pub(super) agents: Option<Agents>,
}

/// A watch is the run it follows.
impl PartialEq for Watch {
    fn eq(&self, other: &Self) -> bool {
        self.task == other.task
    }
}

impl Eq for Watch {}

impl Watch {
    /// The watch of a run without agents that stands as `state` says.
    #[cfg(any(test, feature = "testing"))]
    pub fn standing(task: &str, name: &str, state: State) -> Watch {
        let now = Instant::now();
        let ended = OnceLock::new();
        if state != State::Running {
            let _ = ended.set((state, now));
        }
        Watch {
            id: task.to_owned(),
            description: String::new(),
            task: task.to_owned(),
            name: name.to_owned(),
            started: now,
            ended: Arc::new(ended),
            agents: None,
        }
    }

    pub fn state(&self) -> State {
        self.ended.get().map_or(State::Running, |(state, _)| *state)
    }

    /// When the run ended.
    pub fn ended_at(&self) -> Option<Instant> {
        self.ended.get().map(|(_, at)| *at)
    }

    /// How long the run has run, or ran.
    pub fn took(&self) -> Duration {
        let now = self.ended_at().unwrap_or_else(Instant::now);
        now.saturating_duration_since(self.started)
    }

    /// How many agent() calls of the run completed, how many it made, and the tokens of their
    /// attempts.
    pub fn counts(&self) -> (usize, usize, u64) {
        let counts = self.agents.as_ref().map(Agents::counts).unwrap_or_default();
        (counts.done, counts.agents, counts.tokens)
    }

    /// The run as it stands now.
    pub fn seen(&self) -> Seen {
        let state = self.state();
        let counts = self.agents.as_ref().map(Agents::counts).unwrap_or_default();
        let ended = state != State::Running;
        let (phases, agents) = (self.agents.as_ref())
            .map(|agents| agents.progress_seen(ended))
            .unwrap_or_default();
        Seen {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            state,
            took: self.took(),
            done: counts.done,
            total: counts.agents,
            tokens: counts.tokens,
            phases,
            agents,
        }
    }

    /// Whether the agent `id` is one of the run's.
    pub fn owns(&self, id: &str) -> bool {
        self.agents.as_ref().is_some_and(|agents| agents.ran(id))
    }
}

/// A workflow run as a Client shows it: a run of this process, or one its Session kept a
/// snapshot of ([`super::records::recorded`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub id: String,
    /// Its meta's name.
    pub name: String,
    pub description: String,
    pub state: State,
    /// How long it has run, or ran.
    pub took: Duration,
    /// How many of its agent() calls completed, how many it made, and their tokens.
    pub done: usize,
    pub total: usize,
    pub tokens: u64,
    /// Its phases, in the order of their numbers: those its meta names are the first.
    pub phases: Vec<SeenPhase>,
    /// Its agents, in the order of their calls.
    pub agents: Vec<SeenAgent>,
}

/// A phase of a [`Seen`] run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPhase {
    pub title: String,
    /// The run's meta names it.
    pub declared: bool,
}

/// An agent of a [`Seen`] run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenAgent {
    pub label: String,
    pub phase: Option<String>,
    pub standing: Standing,
    /// The Model its requests name, once it has one.
    pub model: Option<String>,
    /// It works in a worktree of its own.
    pub isolated: bool,
    /// Its tokens once it ended, and how long it has run, or ran. A call that got no agent of
    /// its own has neither.
    pub tokens: Option<u64>,
    pub time: Option<Duration>,
    /// How long a running agent has given no sign.
    pub idle: Duration,
}

/// Where an agent of a [`Seen`] run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Waiting for a slot.
    Queued,
    Running,
    Done,
    Failed,
    /// Its run ended before it did.
    Stopped,
}
