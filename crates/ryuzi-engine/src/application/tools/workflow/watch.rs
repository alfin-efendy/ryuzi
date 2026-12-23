//! What a Client shows of a run it launched (F12 R66; ticket 53), read without the Session's
//! Actions, which a Turn may hold.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::{Agents, State};

/// Follows one run: its Task, how it stands and what its agents came to.
#[derive(Debug, Clone)]
pub struct Watch {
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

    /// How many of the run's agents started.
    pub fn started(&self) -> usize {
        let rows = self.agents.as_ref().map(Agents::rows).unwrap_or_default();
        let waits = |row: &&super::agents::Row| row.state != super::agents::State::Queued;
        rows.iter().filter(waits).count()
    }

    /// Whether the agent `id` is one of the run's.
    pub fn owns(&self, id: &str) -> bool {
        self.agents.as_ref().is_some_and(|agents| agents.ran(id))
    }
}
