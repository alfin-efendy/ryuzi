//! What /diff was told, which the boxed panel and the changes beside the transcript show alike:
//! the uncommitted changes, read by git on a thread of their own, and the files each Turn changed.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Attached, Pressed, Turn};
use crate::domain::working_diff::{Body, ChangedFile, Changes, WorkingDiff};

/// How often the shell looks whether the changes were read.
const LOOK: Duration = Duration::from_millis(30);
/// How long the changes stand before they are read again, which a Turn at work asks for with each
/// of its steps: as long as the last reading took, within these bounds.
pub(super) const PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

/// How long they stand after a reading that took `took`.
pub(super) fn pause(took: Duration) -> Duration {
    took.clamp(PAUSE, LONGEST_PAUSE)
}

/// Whether what waits for the changes is gone.
pub(super) type Stopped<'a> = &'a (dyn Fn() -> bool + Sync);

/// Which changes are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Current,
    Turn(usize),
}

#[derive(Debug)]
pub(super) struct Told {
    pub read: Option<WorkingDiff>,
    /// When the changes may be read again, and when the last reading started.
    rested: Option<Instant>,
    started: Instant,
    /// The reader at work, and whether something changed since it started.
    reading: Option<Reading>,
    stale: bool,
    /// The Turns that changed files, the oldest first.
    pub turns: Vec<Turn>,
}

/// A reader at work, which ends early once this is gone.
#[derive(Debug)]
struct Reading {
    answer: Receiver<WorkingDiff>,
    _awaited: Arc<()>,
}

impl Told {
    /// Starts to read the changes with `read`, called on a thread of its own.
    pub fn new(read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) -> Self {
        let mut told = Self {
            read: None,
            rested: None,
            started: Instant::now(),
            reading: None,
            stale: false,
            turns: Vec::new(),
        };
        told.start(read);
        told
    }

    /// Reads the changes with `read`, once they are [`Self::due`].
    pub fn start(&mut self, read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) {
        let (sender, answer) = channel();
        self.stale = false;
        self.started = Instant::now();
        let awaited = Arc::new(());
        let still = Arc::downgrade(&awaited);
        self.reading = Some(Reading {
            answer,
            _awaited: awaited,
        });
        let gone = move || still.strong_count() == 0;
        std::thread::spawn(move || {
            sender.send(read(&gone)).ok();
        });
    }

    /// Files may have changed: they are read again.
    pub fn changed(&mut self) {
        self.stale = true;
    }

    /// What was read since the last look. Changes that were read stay when the same repository
    /// cannot be read again: they are read with the next change (chunk-q4t4fb4p.js, `ki`).
    pub fn arrived(&mut self) -> Option<WorkingDiff> {
        let diff = match self.reading.as_ref()?.answer.try_recv() {
            Ok(diff) => diff,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => WorkingDiff::Unavailable(None),
        };
        self.reading = None;
        let now = Instant::now();
        self.rested = Some(now + pause(now - self.started));
        if let (
            Some(WorkingDiff::Read(before)),
            WorkingDiff::Merging(root) | WorkingDiff::Unavailable(Some(root)),
        ) = (&self.read, &diff)
        {
            if before.root == *root {
                return None;
            }
        }
        Some(diff)
    }

    /// Whether `diff` is of another repository than what was told last, as after a `git init`: a
    /// file of the same path is another one there.
    pub fn is_elsewhere(&self, diff: &WorkingDiff) -> bool {
        match (&self.read, diff) {
            (Some(WorkingDiff::Read(told)), WorkingDiff::Read(diff)) => told.root != diff.root,
            _ => false,
        }
    }

    /// The Read rules are others, or the Session has `moved` to another folder, whose changes these
    /// are not. The files that `denied` says the rules hide go at once, and those they no longer
    /// hide come with the next reading.
    pub fn judge(&mut self, moved: bool, denied: impl Fn(&Path) -> bool) {
        // It is judged by the rules of before, and perhaps reads the folder the Session left.
        self.reading = None;
        self.rested = None;
        match &mut self.read {
            _ if moved => self.read = None,
            // There can be too many to judge each of them here, where frames wait.
            Some(WorkingDiff::Read(changes)) if !changes.unlisted.is_empty() => self.read = None,
            Some(WorkingDiff::Read(changes)) => changes.withhold(denied),
            _ => {}
        }
        self.changed();
    }

    /// Whether something changed since the last reading, and that is long enough ago.
    pub fn due(&self) -> bool {
        let rested = self.rested.is_none_or(|rested| rested <= Instant::now());
        self.reading.is_none() && self.stale && rested
    }

    /// Whether git is at work.
    #[cfg(test)]
    pub fn waits(&self) -> bool {
        self.reading.is_some()
    }

    /// When the shell must look again.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        match self.reading {
            Some(_) => Some(now + LOOK),
            None => self.stale.then(|| self.rested.unwrap_or(now)),
        }
    }

    /// Takes the Turns that changed files, the oldest first. `open`, the marked one of the open
    /// list of sources, stays on its Turn when a new one comes before it. Whether they are others.
    pub fn tell(&mut self, turns: Vec<Turn>, open: &mut Option<usize>) -> bool {
        if self.turns == turns {
            return false;
        }
        let marked = open.map(|open| self.options()[open]);
        self.turns = turns;
        *open = marked.map(|marked| self.place(marked));
        true
    }

    pub fn turn(&self, source: Source) -> Option<&Turn> {
        match source {
            Source::Current => None,
            Source::Turn(number) => self.turns.iter().find(|turn| turn.number == number),
        }
    }

    pub fn files(&self, source: Source) -> &[ChangedFile] {
        match (self.turn(source), self.changes()) {
            (Some(turn), _) => &turn.files,
            (None, Some(changes)) => &changes.listed,
            _ => &[],
        }
    }

    /// The uncommitted changes that were read.
    pub fn changes(&self) -> Option<&Changes> {
        match &self.read {
            Some(WorkingDiff::Read(changes)) => Some(changes),
            _ => None,
        }
    }

    /// The uncommitted files that a Read rule hides.
    pub fn denied(&self) -> &[ChangedFile] {
        self.changes().map_or(&[], |changes| &changes.denied)
    }

    /// How many of the files of `source` a Read rule hides.
    pub fn hidden(&self, source: Source) -> usize {
        self.turn(source)
            .map_or(self.denied().len(), |turn| turn.hidden)
    }

    /// `[ ask ]` of `file`, one of the uncommitted ones.
    pub fn ask(&self, file: &ChangedFile) -> Pressed {
        match (self.changes(), &file.body) {
            (Some(changes), Body::Lines { hunks, cut }) => Pressed::Ask(
                file.path.clone(),
                Attached::new(file, &changes.root, hunks, *cut),
            ),
            _ => Pressed::Taken,
        }
    }

    /// The sources in the order they are offered: the newest Turn first.
    pub fn options(&self) -> Vec<Source> {
        let turns = self.turns.iter().rev();
        let turns = turns.map(|turn| Source::Turn(turn.number));
        [Source::Current].into_iter().chain(turns).collect()
    }

    /// The place of `source` among them, or of the first when it is gone.
    pub fn place(&self, source: Source) -> usize {
        let options = self.options();
        let at = options.iter().position(|option| *option == source);
        at.unwrap_or(0)
    }

    /// The files and lines `source` changes.
    pub fn counted(&self, source: Source) -> Option<(usize, usize, usize)> {
        if let Some(turn) = self.turn(source) {
            let sum = |count: fn(&ChangedFile) -> usize| turn.files.iter().map(count).sum();
            return Some((
                turn.files.len(),
                sum(|file| file.added),
                sum(|file| file.removed),
            ));
        }
        let changes = self.changes()?;
        Some((changes.files, changes.added, changes.removed))
    }
}
