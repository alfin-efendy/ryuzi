//! The background tasks that run now, for a Client that asks while a Turn holds the Actions: the
//! shell's question at exit lists a command also while the Turn that started it goes on, and a
//! sub-agent's own beside the sub-agent
//! (fixtures/background/exit-dialog-kinds-120x40.json, busy-own and agent-shell). Its footer
//! counts the conversation's own there (busy-own, esc).

use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Instant;

use super::{Cancel, RunningShell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Monitor,
    /// A call to a tool server.
    Call,
}

/// Whether a command ended, before the Actions that run it take its end up.
pub struct Over(pub Arc<dyn Fn() -> bool + Send + Sync>);

impl std::fmt::Debug for Over {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Over").field(&(self.0)()).finish()
    }
}

/// A background task as a [`Board`] lists it, for as long as the Actions that run it hold this.
#[derive(Debug)]
pub struct Posted {
    pub kind: Kind,
    /// The ID of its task.
    pub id: String,
    pub description: String,
    /// What it runs, empty for a call to a tool server.
    pub command: String,
    pub started: Instant,
    /// Whether a sub-agent's Actions run it.
    of_agent: bool,
    over: Option<Over>,
}

/// A posted task, and what stops the Actions that posted it.
type Entry = (Weak<Posted>, Cancel);

/// The background tasks of a Session's Actions and of its sub-agents', which every clone shares.
#[derive(Clone, Default)]
pub struct Board {
    tasks: Arc<Mutex<Vec<Entry>>>,
    /// What stops the Actions that post here.
    cancel: Cancel,
    /// Whether a sub-agent's Actions post here.
    of_agent: bool,
}

impl Board {
    /// The board as the Actions of the sub-agent that `cancel` stops post on it.
    pub(super) fn of(&self, cancel: &Cancel) -> Board {
        Board {
            tasks: self.tasks.clone(),
            cancel: cancel.clone(),
            of_agent: true,
        }
    }

    pub(super) fn post(
        &self,
        kind: Kind,
        id: &str,
        description: &str,
        command: &str,
        started: Instant,
        over: Option<Over>,
    ) -> Arc<Posted> {
        let posted = Arc::new(Posted {
            kind,
            id: id.to_owned(),
            description: description.to_owned(),
            command: command.to_owned(),
            started,
            of_agent: self.of_agent,
            over,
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

    /// The conversation's own commands and Monitors that run, in the order they were posted, none
    /// that ended with its end not taken up yet.
    pub fn commands(&self) -> Vec<RunningShell> {
        let tasks = self.tasks();
        let own = tasks.iter().filter(|task| {
            let over = task.over.as_ref().is_some_and(|over| (over.0)());
            !task.of_agent && task.kind != Kind::Call && !over
        });
        own.map(|task| RunningShell {
            id: task.id.clone(),
            description: task.description.clone(),
            command: task.command.clone(),
            started: task.started,
            moved_at_timeout: None,
            monitor: task.kind == Kind::Monitor,
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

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
        let ended = Arc::new(AtomicBool::new(false));
        let flag = ended.clone();
        let over = Some(Over(Arc::new(move || flag.load(Ordering::Relaxed))));
        let first = board.post(Kind::Command, "b1", "first", "sleep 1", now, over);
        let _own = agent.post(Kind::Command, "b2", "own", "sleep 2", now, None);
        let _call = board.post(Kind::Call, "m1", "call", "", now, None);
        assert_eq!(listed(), ["first", "own", "call"]);
        // Neither a sub-agent's nor a call is a command of the conversation.
        let commands = board.commands();
        let commands: Vec<_> = commands.iter().map(|task| task.command.as_str()).collect();
        assert_eq!(commands, ["sleep 1"]);
        // Its end is known before the Actions take it up.
        ended.store(true, Ordering::Relaxed);
        assert_eq!(board.commands(), []);
        assert_eq!(listed(), ["first", "own", "call"]);
        drop(first);
        assert_eq!(listed(), ["own", "call"]);
        cancel.stop();
        assert_eq!(listed(), ["call"]);
    }
}
