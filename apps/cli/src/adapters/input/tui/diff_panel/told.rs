//! What /diff was told, which the boxed panel and the changes beside the transcript show alike:
//! the uncommitted changes, read by git on a thread of their own, and the files each Turn changed.

use std::path::{Path, PathBuf};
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
            rested: None,
            started: Instant::now(),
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
        self.started = Instant::now();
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
    /// Changes that were read stay when the same repository cannot be read again: they are read
    /// with the next change (chunk-q4t4fb4p.js, `ki`).
    pub fn arrived(&mut self, denied: impl Fn(&Path) -> bool) -> Option<WorkingDiff> {
        let mut diff = match self.reading.as_ref()?.try_recv() {
            Ok(diff) => diff,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => WorkingDiff::Unavailable(None),
        };
        self.reading = None;
        let now = Instant::now();
        self.rested = Some(now + (now - self.started).clamp(PAUSE, LONGEST_PAUSE));
        if let (
            Some(WorkingDiff::Read(before)),
            WorkingDiff::Merging(root) | WorkingDiff::Unavailable(Some(root)),
        ) = (&self.read, &diff)
        {
            if before.root == *root {
                return None;
            }
        }
        self.denied.clear();
        if let WorkingDiff::Read(changes) = &mut diff {
            self.denied = withheld(changes, denied);
        }
        Some(diff)
    }

    /// The Read rules are others. The files that `denied` says they hide go at once, and those they
    /// no longer hide come with the next reading.
    pub fn judge(&mut self, denied: impl Fn(&Path) -> bool) {
        if let Some(WorkingDiff::Read(changes)) = &mut self.read {
            self.denied.extend(withheld(changes, denied));
        }
        self.changed();
    }

    /// Reads again what changed since the last reading, with `read`.
    pub fn read_again(&mut self, read: impl FnOnce(Stopped<'_>) -> WorkingDiff + Send + 'static) {
        let rested = self.rested.is_none_or(|rested| rested <= Instant::now());
        if self.reading.is_none() && self.stale && rested {
            self.start(read);
        }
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
        match (self.turn(source), &self.read) {
            (Some(turn), _) => &turn.files,
            (None, Some(WorkingDiff::Read(changes))) => &changes.listed,
            _ => &[],
        }
    }

    /// How many of the files of `source` a Read rule hides.
    pub fn hidden(&self, source: Source) -> usize {
        self.turn(source)
            .map_or(self.denied.len(), |turn| turn.hidden)
    }

    /// `[ ask ]` of `file`, one of the uncommitted ones.
    pub fn ask(&self, file: &ChangedFile) -> Pressed {
        match (&self.read, &file.body) {
            (Some(WorkingDiff::Read(changes)), Body::Lines { hunks, cut }) => Pressed::Ask(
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

/// Takes the files out of `changes` that `denied` says a Read rule hides.
fn withheld(changes: &mut Changes, denied: impl Fn(&Path) -> bool) -> Vec<ChangedFile> {
    let hides = |file: &ChangedFile| names(&changes.root, file).any(|name| denied(&name));
    let (hidden, listed) = std::mem::take(&mut changes.listed)
        .into_iter()
        .partition(hides);
    changes.listed = listed;
    hidden
}

/// Where `file` stands under `root`, and stood before it was renamed: its lines are of both.
pub(super) fn names<'a>(
    root: &'a Path,
    file: &'a ChangedFile,
) -> impl Iterator<Item = PathBuf> + 'a {
    let names = [Some(&file.path), file.before.as_ref()];
    names.into_iter().flatten().map(|name| root.join(name))
}
