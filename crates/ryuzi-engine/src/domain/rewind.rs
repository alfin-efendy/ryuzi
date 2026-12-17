//! Decisions for interactive Session checkpoints and conversation restores.

use super::session::Message;

/// Version one can represent absence (rewind-backups-120x40.json).
pub fn snapshot_version(
    version: usize,
    previous: Option<&[u8]>,
    now: Option<&[u8]>,
    restored: bool,
) -> usize {
    version + usize::from(version == 0 || restored || previous != now)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    Backup,
    Baseline,
}

/// Ok(None) records a file that did not exist. Err means we lack evidence.
pub type Version<T = Vec<u8>> = Result<Option<T>, Missing>;

pub struct File {
    pub name: String,
    pub versions: Vec<Version>,
    pub current: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Entry {
    pub turn: Changes,
    pub restore: Changes,
}

#[derive(Default)]
pub struct Changes {
    names: Vec<String>,
    added: usize,
    removed: usize,
    unchecked: bool,
}

impl Changes {
    pub fn summary(&self) -> String {
        let name = match self.names.as_slice() {
            [] if self.unchecked => return "Code changes unknown".into(),
            [] => return "No code changes".into(),
            [name] => name.clone(),
            many => format!("{} files changed", many.len()),
        };
        let suffix = if self.unchecked {
            ", other files not checked"
        } else {
            ""
        };
        format!("{name}{}{suffix}", self.counts())
    }

    pub fn changed(&self) -> bool {
        !self.names.is_empty()
    }

    /// The inverse diff against disk, including later turns (rewind-confirmation-120x40.json).
    pub fn preview(&self) -> String {
        format!(
            "The code will be restored{} in {}.",
            self.counts(),
            self.names.join(" and ")
        )
    }

    fn counts(&self) -> String {
        let mut counts = String::new();
        if self.added > 0 {
            counts.push_str(&format!(" +{}", self.added));
        }
        if self.removed > 0 {
            counts.push_str(&format!(" -{}", self.removed));
        }
        counts
    }
}

/// Compare each prompt with its successor, or disk for the last one. A file first
/// tracked later has its delta's original version until then (rewind-backups-120x40.json).
pub fn entries(snapshots: &[Vec<usize>], files: &[File]) -> Vec<Entry> {
    (0..snapshots.len())
        .map(|i| Entry {
            turn: compare(snapshots, files, i, i + 1),
            restore: compare(snapshots, files, snapshots.len(), i),
        })
        .collect()
}

fn compare(snapshots: &[Vec<usize>], files: &[File], from: usize, to: usize) -> Changes {
    let mut changes = Changes::default();
    for (index, file) in files.iter().enumerate() {
        // rewind-edges-120x40.json, nobackup. Different recorded versions prove
        // a change even when the copies needed to count lines are gone.
        let (before, after) = match snapshots.get(from) {
            None => match version(&snapshots[to], index, file) {
                Err(Missing::Baseline) => continue,
                target => (file.current.as_deref(), target.unwrap_or_default()),
            },
            Some(snapshot) => {
                let before = version(snapshot, index, file);
                let after = snapshots
                    .get(to)
                    .map_or(Ok(file.current.as_deref()), |s| version(s, index, file));
                match (before, after) {
                    (Ok(a), Ok(b)) => (a, b),
                    // A removed branch held the delta (rewind-reopen-120x40.json).
                    (Err(Missing::Baseline), Err(Missing::Baseline)) => continue,
                    (Err(Missing::Baseline), _) | (_, Err(Missing::Baseline)) => {
                        changes.unchecked = true;
                        continue;
                    }
                    _ => {
                        if let Some(next) = snapshots.get(to) {
                            if number(snapshot, index) != number(next, index) {
                                changes.names.push(file.name.clone());
                            }
                        } else {
                            changes.unchecked = true;
                        }
                        continue;
                    }
                }
            }
        };
        if before != after {
            changes.names.push(file.name.clone());
            let hunks = super::patch::hunks(
                &String::from_utf8_lossy(before.unwrap_or_default()),
                &String::from_utf8_lossy(after.unwrap_or_default()),
            );
            let (added, removed) = super::patch::counts(&hunks);
            changes.added += added;
            changes.removed += removed;
        }
    }
    changes
}

/// Retain precisely the messages before submission, including all tool results
/// of earlier turns (rewind-conversation-120x40.json).
pub fn cut(history: &[Message], at: usize) -> Vec<Message> {
    history[..at.min(history.len())].to_vec()
}

/// Whole-file replacements for rewind-files-120x40.json. None deletes a later creation.
pub fn replacements<'a>(snapshot: &[usize], files: &'a [File]) -> Vec<(usize, Version<&'a [u8]>)> {
    files
        .iter()
        .enumerate()
        .filter_map(|(index, file)| {
            let target = version(snapshot, index, file);
            (target != Err(Missing::Baseline) && target != Ok(file.current.as_deref()))
                .then_some((index, target))
        })
        .collect()
}

fn number(snapshot: &[usize], index: usize) -> usize {
    snapshot.get(index).copied().unwrap_or(1)
}

fn version<'a>(snapshot: &[usize], index: usize, file: &'a File) -> Version<&'a [u8]> {
    file.versions[number(snapshot, index) - 1]
        .as_ref()
        .map(Option::as_deref)
        .map_err(|e| *e)
}

pub fn check_restore(available: impl IntoIterator<Item = bool>) -> Result<(), usize> {
    match available.into_iter().filter(|ok| !ok).count() {
        0 => Ok(()),
        failed => Err(failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewind_files_selects_the_snapshot_or_the_first_delta() {
        let files = [
            File {
                name: "edited".into(),
                versions: vec![Ok(Some(vec![1])), Ok(Some(vec![2]))],
                current: Some(vec![3]),
            },
            File {
                name: "created".into(),
                versions: vec![Ok(None)],
                current: Some(vec![4]),
            },
        ];
        assert_eq!(
            replacements(&[], &files),
            [(0, Ok(Some(&[1][..]))), (1, Ok(None))]
        );
        assert_eq!(
            replacements(&[2], &files),
            [(0, Ok(Some(&[2][..]))), (1, Ok(None))]
        );
    }

    /// rewind-both-120x40.json. A later creation deleted before the next snapshot is v2.
    #[test]
    fn rewind_both_records_the_deletion_even_if_the_last_copy_was_absent() {
        assert_eq!(snapshot_version(1, None, None, true), 2);
        assert_eq!(snapshot_version(1, None, None, false), 1);
    }

    /// rewind-edges-120x40.json. A failed write or missing copy vetoes deletions too.
    #[test]
    fn rewind_edge_requires_every_replacement_to_be_possible() {
        assert_eq!(check_restore([true, false]), Err(1));
        assert_eq!(check_restore([false, false]), Err(2));
        assert_eq!(check_restore([true, true]), Ok(()));
    }

    /// rewind-conversation-120x40.json. Boundaries count messages, not pairs of rows.
    #[test]
    fn rewind_cut_preserves_the_complete_previous_turn() {
        let history = [
            Message::User("Edit the notes.".into()),
            Message::AssistantBlocks(vec![]),
            Message::UserBlocks(vec![]),
            Message::Assistant("Bravo reply.".into()),
            Message::User("Write a new file.".into()),
            Message::Assistant("Charlie reply.".into()),
        ];
        assert_eq!(cut(&history, 4), history[..4]);
        assert!(cut(&history, 0).is_empty());
    }

    /// rewind-backups-120x40.json. A delta supplies the baseline even for earlier prompts.
    #[test]
    fn rewind_entries_compare_adjacent_snapshots_then_disk() {
        let snapshots = [vec![], vec![], vec![2], vec![3, 2], vec![3, 3]];
        let files = [
            File {
                name: "notes.txt".into(),
                versions: vec![
                    Some(b"a\nb\nc\n".to_vec()),
                    Some(b"a\nB\nC\n".to_vec()),
                    Some(b"A\nB\nC\n".to_vec()),
                ]
                .into_iter()
                .map(Ok)
                .collect(),
                current: Some(b"A\nB\nC\n".to_vec()),
            },
            File {
                name: "new.txt".into(),
                versions: vec![
                    None,
                    Some(b"one\ntwo\n".to_vec()),
                    Some(b"three\n".to_vec()),
                ]
                .into_iter()
                .map(Ok)
                .collect(),
                current: Some(b"three\n".to_vec()),
            },
        ];
        let summaries = |snapshots: &[Vec<usize>]| {
            entries(snapshots, &files)
                .iter()
                .map(|entry| entry.turn.summary())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            summaries(&snapshots),
            [
                "No code changes",
                "notes.txt +2 -2",
                "2 files changed +3 -1",
                "new.txt +1 -2",
                "No code changes"
            ]
        );
        assert_eq!(summaries(&snapshots[..4])[3], "new.txt +1 -2");
    }

    /// rewind-backups-120x40.json, including the absent first version of new.txt.
    #[test]
    fn rewind_versions_advance_only_when_the_bytes_change() {
        let next_version = |v, before, now| snapshot_version(v, before, now, false);
        assert_eq!(next_version(0, None, None), 1);
        assert_eq!(next_version(0, None, Some(b"old")), 1);
        assert_eq!(next_version(1, None, Some(b"new")), 2);
        assert_eq!(next_version(2, Some(b"new"), Some(b"new")), 2);
        assert_eq!(next_version(2, Some(b"new"), None), 3);
        assert_eq!(next_version(3, None, None), 3);
    }
}
