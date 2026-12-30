//! Observer agents in the shell (F12 R64): their rows among the sub-agents' under the composer, the
//! view of one, and the row of a report (fixtures/background/observer-120x40.json).

use super::background::Agents;
use super::subagent_view::{Said, Watched};
use super::workflows::KEPT;
use super::*;
use crate::application::driver::launcher::{Asked, ShowObservers, Transcript};
use crate::application::tools::agent::observers::{reported, Observing, Shown};
use std::collections::HashMap;
use std::path::Path;

/// What each observer with a row was sent, said and did so far, by agent ID, kept from its own
/// thread.
type Kept = Arc<Mutex<HashMap<String, Arc<Mutex<Said>>>>>;

/// An observer with a row.
pub(super) struct Watcher {
    /// As the footer lists a sub-agent, started when its row came.
    pub(super) task: tools::Background,
    state: Shown,
    /// When the row goes by itself, once nothing runs.
    until: Option<Instant>,
}

impl Watcher {
    pub(super) fn runs(&self) -> bool {
        self.state == Shown::Running
    }

    /// The time on its row, which stands still from its last end on and goes on from there with
    /// the next digest (main-silent), and the word before the time.
    pub(super) fn time(&self) -> (Duration, &'static str) {
        let (at, word) = match self.state {
            Shown::Running => (Instant::now(), ""),
            Shown::Rests(at) => (at, ""),
            Shown::Failed(at) => (at, "failed · "),
            Shown::Stopped(at) => (at, "stopped · "),
        };
        let started = self.task.shell.started;
        (at.saturating_duration_since(started), word)
    }
}

/// The Session's observers as the shell last saw them.
#[derive(Default)]
pub(super) struct Observers {
    observing: Option<Observing>,
    pub(super) rows: Vec<Watcher>,
    said: Kept,
}

impl Observers {
    fn new(observing: Option<Observing>, said: Kept) -> Self {
        Self {
            observing,
            rows: Vec::new(),
            said,
        }
    }

    /// Reads the observers again: whether what the screen shows of them changed. The row of one
    /// at rest goes [`KEPT`] after its end (row-keeps), but not while its view, `viewed`, is open,
    /// and one that comes back counts its time anew.
    fn refresh(&mut self, now: Instant, viewed: Option<&str>) -> bool {
        let Some(observing) = &self.observing else {
            return false;
        };
        // Held from before the rows are read: a delivery has its row before what it keeps.
        let mut said = self.said.lock().unwrap_or_else(|p| p.into_inner());
        let mut rows = Vec::new();
        for mut row in observing.rows() {
            let id = &row.task.task.id;
            let before = self.rows.iter().find(|before| before.task.task.id == *id);
            let ended = match row.state {
                Shown::Running => None,
                Shown::Rests(at) | Shown::Failed(at) | Shown::Stopped(at) => Some(at),
            };
            let until = ended.map(|at| {
                let from = if viewed == Some(id) { at.max(now) } else { at };
                let earlier = before.and_then(|before| before.until);
                earlier.map_or(from + KEPT, |earlier| earlier.max(from + KEPT))
            });
            if until.is_some_and(|until| until <= now) {
                continue;
            }
            if let Some(before) = before {
                row.task.shell.started = before.task.shell.started;
            }
            rows.push(Watcher {
                task: row.task,
                state: row.state,
                until,
            });
        }
        let same =
            |(old, new): (&Watcher, &Watcher)| old.state == new.state && old.task == new.task;
        let changed = rows.len() != self.rows.len() || !self.rows.iter().zip(&rows).all(same);
        self.rows = rows;
        said.retain(|id, _| self.rows.iter().any(|row| row.task.task.id == *id));
        changed
    }

    pub(super) fn row(&self, id: &str) -> Option<&Watcher> {
        self.rows.iter().find(|row| row.task.task.id == id)
    }

    /// Whether the observer `id` works.
    pub(super) fn runs(&self, id: &str) -> bool {
        self.row(id).is_some_and(Watcher::runs)
    }

    /// Whether the observer `id` has a row and nothing to do.
    pub(super) fn rests(&self, id: &str) -> bool {
        self.row(id).is_some_and(|row| !row.runs())
    }

    /// How long the row of the stopped observer `id` says it had run.
    pub(super) fn stopped_at(&self, id: &str) -> Option<Duration> {
        let row = self.row(id)?;
        matches!(row.state, Shown::Stopped(_)).then(|| row.time().0)
    }

    /// Whether any works.
    pub(super) fn working(&self) -> bool {
        self.rows.iter().any(Watcher::runs)
    }

    /// How many worked as the last Turn ended, which its completion row waits for.
    pub(super) fn at_turn_end(&self) -> usize {
        (self.observing.as_ref()).map_or(0, Observing::at_turn_end)
    }

    /// How many reports wait for the sub-agent `id` (sub-fg).
    pub(super) fn queued(&self, id: &str) -> usize {
        (self.observing.as_ref()).map_or(0, |observing| observing.queued(id))
    }

    pub(super) fn said_by(&self, id: &str) -> Option<Arc<Mutex<Said>>> {
        let said = self.said.lock().unwrap_or_else(|p| p.into_inner());
        said.get(id).cloned()
    }

    /// When the next row goes by itself.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.rows.iter().filter_map(|row| row.until).min()
    }
}

impl Agents {
    /// Reads the observers again, with the pointer kept on its row, or on `main` once that went:
    /// whether the screen changes.
    pub(super) fn refresh_observers(&mut self, now: Instant) -> bool {
        let on = self.pointed();
        let changed = self.observers.refresh(now, self.view.as_deref());
        if changed {
            self.point_or_main(on);
        }
        changed
    }

    /// Ends the observer `id` for good: one at work, whose row then says that it was stopped, or
    /// one at rest, whose row goes.
    pub(super) fn end_observer(&mut self, id: &str) {
        if let Some(observing) = &self.observers.observing {
            observing.end(id);
        }
        self.refresh_observers(Instant::now());
    }

    /// Stops the observers at work, `for_good` or until their next digest: whether any was.
    pub(super) fn stop_observers(&mut self, for_good: bool) -> bool {
        self.refresh_observers(Instant::now());
        let running: Vec<String> = (self.observers.rows.iter())
            .filter(|row| row.runs())
            .map(|row| row.task.task.id.clone())
            .collect();
        if let Some(observing) = self
            .observers
            .observing
            .as_ref()
            .filter(|_| !running.is_empty())
        {
            match for_good {
                true => running.iter().for_each(|id| observing.end(id)),
                false => observing.interrupt(),
            }
        }
        self.refresh_observers(Instant::now());
        !running.is_empty()
    }
}

impl Conversation {
    /// Runs the observers the Session's agent types declare on `effects`, when the launch turned
    /// them on: what each is sent, says and does is kept for its view, and `ask` brings its
    /// questions to the shell.
    pub(super) fn start_observers(
        &mut self,
        effects: impl Fn() -> Box<dyn Effects + Send> + Send + Sync + 'static,
        ask: Sender<Asked>,
    ) {
        let kept = Kept::default();
        let preferences = self.preferences.clone();
        let root = self.places.as_ref().and_then(Places::root);
        let root = root.map(Path::to_owned);
        let all = kept.clone();
        let keep = move |task: &tools::Background, outgoing: &Outgoing| {
            let mut all = all.lock().unwrap_or_else(|p| p.into_inner());
            let said = all.entry(task.task.id.clone()).or_insert_with(|| {
                let since = task.shell.started;
                let said = Said::new(task, outgoing, &preferences, root.as_deref(), since);
                // An observer goes on as long as its Session, as a teammate does.
                Arc::new(Mutex::new(said.of_a_teammate()))
            });
            let said = said.clone();
            drop(all);
            if let Some(agent) = &task.launched {
                let mut said = said.lock().unwrap_or_else(|p| p.into_inner());
                said.goes_on(agent, outgoing);
                said.is_sent(agent.resumed.as_deref().unwrap_or_default());
            }
            let follows = subagent_view::follows(&said);
            let watched: Box<dyn Transcript> = Box::new(Watched { said, kept: None });
            (watched, follows)
        };
        let shows = ShowObservers {
            keep: Box::new(keep),
            ask,
        };
        self.turns.start_observers(effects, Some(shows));
        let observing = self.actions.as_ref().and_then(|(actions, _)| {
            let actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            actions.observers()
        });
        self.agents.observers = Observers::new(observing, kept);
    }

    /// The Actions, for a test to hold as a Turn's thread does.
    #[cfg(test)]
    pub(in super::super) fn shared_actions(&self) -> super::SharedActions {
        self.actions.as_ref().expect("the Actions").0.clone()
    }

    /// Whether an observer works.
    #[cfg(test)]
    pub(in super::super) fn observers_working(&self) -> bool {
        self.agents.observers.working()
    }
}

/// The row of the report an observer that sends as `from` made, `text` being what the detailed
/// transcript shows of it.
pub(super) fn report_entry(from: &str, text: &str) -> Entry {
    let shown = |text: &str| web_permission_text(text, true).into_owned();
    Entry::ObserverReport {
        from: shown(from),
        text: shown(text),
    }
}

/// The row of the report `text` told, one that came `during` a Turn or that starts one, live and
/// in a reopened Session (observer-review-120x40.json, reopened).
pub(super) fn replayed(text: &str, during: bool) -> Option<Entry> {
    reported(text, during).map(|report| report_entry(&report.from, &report.shown))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::tools::agent::observers::advice;

    /// A reopened Session shows the row of the report that started a Turn, not its prompt.
    #[test]
    fn a_reopened_session_shows_a_reports_row() {
        let message = "<agent-message from=\"observer:w1\">\nLOOK\n</agent-message>";
        let prompt = advice("observer:w1", message, false);
        let Some(Entry::ObserverReport { from, text }) = background::told_row(&prompt) else {
            panic!("no row of a report");
        };
        assert_eq!((from.as_str(), text), ("observer:w1", prompt));
        assert!(background::told_row("Look at the note.").is_none());
    }
}
