//! Polls the existing skill and command directories (ADR 0046). Discovery of a new directory
//! is separate from polling, and follows user input.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::{files, folders};

const ACTIVE: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(30);
const IDLE_AFTER: Duration = Duration::from_secs(60);
const SETTLE: Duration = Duration::from_secs(1);
const STABILITY_POLL: Duration = Duration::from_millis(500);
const DEBOUNCE: Duration = Duration::from_millis(300);

type Snapshot = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

pub struct Watch {
    roots: Vec<PathBuf>,
    observed: Snapshot,
    next_poll: Instant,
    last_input: Instant,
    last_discovery: Instant,
    settling: Option<Instant>,
    reload: Option<Instant>,
}

impl Watch {
    pub fn new(workspace: &Path, data_dir: Option<&Path>, now: Instant) -> Self {
        let roots: Vec<_> = candidates(workspace, data_dir)
            .filter(|root| root.is_dir())
            .collect();
        let observed = snapshot(&roots);
        Self {
            roots,
            observed,
            next_poll: now + ACTIVE,
            last_input: now,
            last_discovery: now,
            settling: None,
            reload: None,
        }
    }

    pub fn watches(&self, folder: &Path) -> bool {
        self.roots.iter().any(|root| root == folder)
    }

    pub fn deadline(&self) -> Option<Instant> {
        [
            (!self.roots.is_empty()).then_some(self.next_poll),
            self.reload,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Discovers a newly created, populated root only when the user interacts.
    pub fn input(&mut self, workspace: &Path, data_dir: Option<&Path>, now: Instant) -> bool {
        if !self.roots.is_empty()
            && now.duration_since(self.last_input) >= IDLE_AFTER
            && self.settling.is_none()
        {
            // Poll first: any observed write still needs to settle before reconciliation.
            self.next_poll = now;
            self.reload = Some(now + DEBOUNCE);
        }
        self.last_input = now;
        if now.duration_since(self.last_discovery) < ACTIVE {
            return false;
        }
        self.last_discovery = now;
        self.discover(workspace, data_dir, now) && self.settling.is_none()
    }

    /// A manual reload can discover populated directories before the input poll is due.
    pub fn discover(&mut self, workspace: &Path, data_dir: Option<&Path>, now: Instant) -> bool {
        let new: Vec<_> = candidates(workspace, data_dir)
            .filter(|root| !self.watches(root))
            .filter(|root| {
                fs::read_dir(root).is_ok_and(|mut entries| entries.any(|entry| entry.is_ok()))
            })
            .collect();
        if new.is_empty() {
            return false;
        }
        self.observed.extend(snapshot(&new));
        self.roots.extend(new);
        self.next_poll = self.next_poll.max(now);
        true
    }

    pub fn poll(&mut self, now: Instant) -> bool {
        if !self.roots.is_empty() && now >= self.next_poll {
            let found = snapshot(&self.roots);
            if found != self.observed {
                let writing = found
                    .iter()
                    .any(|(path, stamp)| self.observed.get(path) != Some(stamp));
                self.observed = found;
                if writing {
                    self.settling = Some(now + SETTLE);
                    self.reload = None;
                } else if self.settling.is_none() {
                    self.reload = Some(now + DEBOUNCE);
                }
            }
            if self.settling.is_some_and(|at| now >= at) {
                self.settling = None;
                self.reload = Some(now + DEBOUNCE);
            }
            let interval = if self.settling.is_some() {
                STABILITY_POLL
            } else if now.duration_since(self.last_input) >= IDLE_AFTER {
                IDLE
            } else {
                ACTIVE
            };
            self.next_poll = now + interval;
        }
        if self.reload.is_some_and(|at| now >= at) {
            self.reload = None;
            return true;
        }
        false
    }
}

fn candidates<'a>(
    workspace: &'a Path,
    data_dir: Option<&'a Path>,
) -> impl Iterator<Item = PathBuf> + 'a {
    ["skills", "commands"]
        .into_iter()
        .flat_map(move |kind| folders(workspace, data_dir, kind).map(|(path, _)| path))
}

fn snapshot(roots: &[PathBuf]) -> Snapshot {
    roots
        .iter()
        // Discovery is recursive, while the live watcher looks two directories down.
        .flat_map(|root| files::markdown_to_depth(root, 2))
        .filter(|(parts, _)| !parts.iter().any(|part| part == ".git"))
        .filter_map(|(_, path)| {
            let metadata = fs::metadata(&path).ok()?;
            Some((path, (metadata.modified().ok(), metadata.len())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watcher_tracks_a_shared_profile_and_project_folder_once() {
        let scratch = super::super::super::profile::tests::Scratch::new("skill-watch-shared");
        let data_dir = scratch.0.join(".ryuzi");
        let folder = data_dir.join("skills");
        fs::create_dir_all(&folder).unwrap();
        let start = Instant::now();
        let mut watch = Watch::new(&scratch.0, Some(&data_dir), start);
        assert_eq!(watch.roots, vec![folder.clone()]);

        let commands = data_dir.join("commands");
        fs::create_dir_all(&commands).unwrap();
        fs::write(commands.join("probe.md"), "Probe command.").unwrap();
        assert!(watch.discover(&scratch.0, Some(&data_dir), start));
        assert_eq!(watch.roots, vec![folder, commands]);
    }

    #[test]
    fn returning_from_idle_preserves_an_in_progress_settle() {
        let scratch = super::super::super::profile::tests::Scratch::new("skill-settle");
        let start = Instant::now();
        let mut watch = Watch {
            roots: vec![scratch.0.clone()],
            observed: Snapshot::new(),
            next_poll: start,
            last_input: start - IDLE_AFTER,
            last_discovery: start,
            settling: None,
            reload: None,
        };
        let prompt = scratch.0.join("sample.md");
        fs::write(prompt, "First write.").unwrap();
        assert!(!watch.poll(start));
        assert!(!watch.input(&scratch.0, None, start + STABILITY_POLL));
        assert!(!watch.poll(start + STABILITY_POLL));
        assert!(!watch.poll(start + STABILITY_POLL + DEBOUNCE));
        assert!(!watch.poll(start + SETTLE));
        assert!(watch.poll(start + SETTLE + DEBOUNCE));
    }
}
