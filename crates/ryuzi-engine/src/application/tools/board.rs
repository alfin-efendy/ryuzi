//! The background tasks that run now, for a Client that asks while a Turn holds the Actions: the
//! shell's question at exit lists a command also while the Turn that started it goes on, and a
//! sub-agent's own beside the sub-agent
//! (fixtures/background/exit-dialog-kinds-120x40.json, busy-own and agent-shell).

use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Instant;

use super::Cancel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Monitor,
    /// A call to a tool server.
    Call,
}

/// A background task as a [`Board`] lists it, for as long as the Actions that run it hold this.
#[derive(Debug)]
pub struct Posted {
    pub kind: Kind,
    /// The ID of its task.
    pub id: String,
    pub description: String,
    pub started: Instant,
}

/// A posted task, and what stops the Actions that posted it.
type Entry = (Weak<Posted>, Cancel);

/// The background tasks of a Session's Actions and of its sub-agents', which every clone shares.
#[derive(Clone, Default)]
pub struct Board {
    tasks: Arc<Mutex<Vec<Entry>>>,
    /// What stops the Actions that post here.
    cancel: Cancel,
}

impl Board {
    /// The board as the Actions of the sub-agent that `cancel` stops post on it.
    pub(super) fn of(&self, cancel: &Cancel) -> Board {
        Board {
            tasks: self.tasks.clone(),
            cancel: cancel.clone(),
        }
    }

    pub(super) fn post(
        &self,
        kind: Kind,
        id: &str,
        description: &str,
        started: Instant,
    ) -> Arc<Posted> {
        let posted = Arc::new(Posted {
            kind,
            id: id.to_owned(),
            description: description.to_owned(),
            started,
        });
        let mut tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        tasks.retain(|(task, _)| task.strong_count() > 0);
        tasks.push((Arc::downgrade(&posted), self.cancel.clone()));
        posted
    }

    /// The tasks that run, in the order they were posted. A stopped sub-agent's are ending.
    pub fn tasks(&self) -> Vec<Arc<Posted>> {
        let tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        let running = tasks.iter().filter(|(_, cancel)| !cancel.is_cancelled());
        running.filter_map(|(task, _)| task.upgrade()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_listed_until_it_ends_or_its_sub_agent_is_stopped() {
        let board = Board::default();
        let cancel = Cancel::default();
        let agent = board.of(&cancel);
        let now = Instant::now();
        let listed = || -> Vec<String> {
            let tasks = board.tasks();
            tasks.iter().map(|task| task.description.clone()).collect()
        };
        let first = board.post(Kind::Command, "b1", "first", now);
        let _own = agent.post(Kind::Command, "b2", "own", now);
        let _call = board.post(Kind::Call, "m1", "call", now);
        assert_eq!(listed(), ["first", "own", "call"]);
        drop(first);
        assert_eq!(listed(), ["own", "call"]);
        cancel.stop();
        assert_eq!(listed(), ["call"]);
    }
}
