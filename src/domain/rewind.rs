//! Decisions for interactive Session checkpoints and conversation restores.

use super::session::Message;

/// Version one can represent absence (rewind-backups-120x40.json).
pub fn next_version(version: usize, previous: Option<&[u8]>, now: Option<&[u8]>) -> usize {
    version + usize::from(version == 0 || previous != now)
}

pub struct File {
    pub name: String,
    pub versions: Vec<Option<Vec<u8>>>,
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
}

impl Changes {
    pub fn summary(&self) -> String {
        let name = match self.names.as_slice() {
            [] => return "No code changes".into(),
            [name] => name.clone(),
            many => format!("{} files changed", many.len()),
        };
        format!("{name}{}", self.counts())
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
        let state = |at: usize| match snapshots.get(at) {
            None => file.current.as_deref(),
            Some(snapshot) => {
                let version = snapshot.get(index).copied().unwrap_or(1);
                file.versions[version - 1].as_deref()
            }
        };
        let (before, after) = (state(from), state(to));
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

#[cfg(test)]
mod tests {
    use super::*;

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
                ],
                current: Some(b"A\nB\nC\n".to_vec()),
            },
            File {
                name: "new.txt".into(),
                versions: vec![
                    None,
                    Some(b"one\ntwo\n".to_vec()),
                    Some(b"three\n".to_vec()),
                ],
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
        assert_eq!(next_version(0, None, None), 1);
        assert_eq!(next_version(0, None, Some(b"old")), 1);
        assert_eq!(next_version(1, None, Some(b"new")), 2);
        assert_eq!(next_version(2, Some(b"new"), Some(b"new")), 2);
        assert_eq!(next_version(2, Some(b"new"), None), 3);
        assert_eq!(next_version(3, None, None), 3);
    }
}
