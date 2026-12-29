//! What /diff was told, which the boxed panel and the changes beside the transcript show alike:
//! the uncommitted changes, read by git on a thread of their own, and the files each Turn changed.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Turn;
use crate::domain::working_diff::{ChangedFile, Changes, WorkingDiff};

/// How often the shell looks whether the changes were read.
const LOOK: Duration = Duration::from_millis(30);
/// How long the changes stand before they are read again, which a Turn at work asks for with each
/// of its steps.
pub(super) const PAUSE: Duration = Duration::from_secs(1);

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
    /// When that was.
    read_at: Option<Instant>,
    /// Its files that a Read rule hides.
    pub denied: Vec<ChangedFile>,
    /// The reader at work, and whether something changed since it started. It ends early once
    /// this, and `open_yet` with it, is gone.
    reading: Option<Receiver<WorkingDiff>>,
    stale: bool,
    open_yet: Arc<()>,
    /// The Turns that changed files, the oldest first.
    pub turns: Vec<Turn>,
}

impl Told {
    /// Starts to read the changes with `read`, called on a thread of its own.
    pub fn new(read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) -> Self {
        let mut told = Self {
            read: None,
            read_at: None,
            denied: Vec::new(),
            reading: None,
            stale: false,
            open_yet: Arc::new(()),
            turns: Vec::new(),
        };
        told.start(read);
        told
    }

    fn start(&mut self, read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) {
        let (sender, receiver) = channel();
        self.stale = false;
        self.reading = Some(receiver);
        let open_yet = Arc::downgrade(&self.open_yet);
        let closed = move || open_yet.strong_count() == 0;
        std::thread::spawn(move || sender.send(read(&closed)));
    }

    /// Files may have changed: they are read again.
    pub fn changed(&mut self) {
        self.stale = true;
    }

    /// What was read since the last look, without the files that `denied` says a Read rule hides.
    pub fn arrived(&mut self, denied: impl Fn(&Path) -> bool) -> Option<WorkingDiff> {
        let mut diff = match self.reading.as_ref()?.try_recv() {
            Ok(diff) => diff,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => WorkingDiff::Unavailable,
        };
        self.reading = None;
        self.read_at = Some(Instant::now());
        self.denied.clear();
        if let WorkingDiff::Read(changes) = &mut diff {
            let root = &changes.root;
            // The lines of a renamed file are its old name's too.
            let hides = |file: &ChangedFile| {
                let mut names = [Some(&file.path), file.before.as_ref()].into_iter();
                names.any(|name| name.is_some_and(|name| denied(&root.join(name))))
            };
            let listed = std::mem::take(&mut changes.listed);
            (self.denied, changes.listed) = listed.into_iter().partition(hides);
        }
        Some(diff)
    }

    /// Reads again what changed since the last reading, with `read`.
    pub fn read_again(&mut self, read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) {
        if self.reading.is_none() && self.stale && self.rested() <= Instant::now() {
            self.start(read);
        }
    }

    /// Whether git is at work.
    #[cfg(test)]
    pub fn waits(&self) -> bool {
        self.reading.is_some()
    }

    /// When the changes may be read again.
    fn rested(&self) -> Instant {
        self.read_at.map_or_else(Instant::now, |at| at + PAUSE)
    }

    /// When the last reading will be `ago` old; `ago` from now while there is none.
    pub fn again_at(&self, now: Instant, ago: Duration) -> Instant {
        let read = self.read_at.filter(|_| self.reading.is_none());
        read.unwrap_or(now) + ago
    }

    /// When the shell must look again.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        match self.reading {
            Some(_) => Some(now + LOOK),
            None => self.stale.then(|| self.rested()),
        }
    }

    pub fn turn(&self, source: Source) -> Option<&Turn> {
        match source {
            Source::Current => None,
            Source::Turn(number) => self.turns.iter().find(|turn| turn.number == number),
        }
    }

    pub fn files(&self, source: Source) -> &[ChangedFile] {
        match (self.turn(source), &self.read) {
            (Some(turn), _) => &turn.files,
            (None, Some(WorkingDiff::Read(changes))) => &changes.listed,
            _ => &[],
        }
    }

    /// The sources in the order they are offered: the newest Turn first.
    pub fn options(&self) -> Vec<Source> {
        let turns = self.turns.iter().rev();
        let turns = turns.map(|turn| Source::Turn(turn.number));
        [Source::Current].into_iter().chain(turns).collect()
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
        match &self.read {
            Some(WorkingDiff::Read(Changes {
                files,
                added,
                removed,
                ..
            })) => Some((*files, *added, *removed)),
            _ => None,
        }
    }
}
