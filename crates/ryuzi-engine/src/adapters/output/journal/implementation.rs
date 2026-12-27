//! The Journal implementation for the Writer, including rewind and file restoration.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use super::decode::{decode_through, Decoded};
use super::owner_lock::NOT_OWNER;
use super::record::record_from;
use super::writer::{metadata, Writer};
use super::Entrypoint;
use crate::application::chat::CredentialMask;
use crate::application::session::{Journal, MessageDetail, ToolRecord};
use crate::application::tools::Change;
use crate::domain::journal::{self, Record, Reopened};
use crate::domain::permission::Mode;
use crate::domain::retry::Retrying;
use crate::domain::session::Message;
use crate::domain::worktree::resuming::Stay;

impl Writer {
    /// The file at `path`, from the folder the Session worked in at checkpoint `index`.
    fn resolved(&self, index: usize, path: &Path) -> PathBuf {
        let root = self
            .checkpoint_dirs
            .get(index)
            .cloned()
            .unwrap_or_else(|| self.cwd.clone().into());
        let places = crate::domain::permission::Places {
            working: vec![root],
            home: None,
        };
        places.resolve(path)
    }
}

impl Journal for Writer {
    /// rewind-conversation-120x40.json: the old branch stays in the journal.
    fn rewind(&mut self, index: usize) -> Option<Reopened> {
        let parent = self.prompt_parents.get(index)?.clone();
        let bytes = fs::read(&self.journal).ok()?;
        // A mode key after rewind compares against the retained branch.
        let mut parent_mode = None;
        let mut context_anchor = crate::domain::session::ContextAnchor::default();
        let Decoded {
            mut records,
            results,
            leaf,
            ..
        } = decode_through(
            &bytes,
            self.leaf.as_deref(),
            |row, last_mode, anchor| {
                if row["uuid"].as_str() == parent.as_deref() {
                    parent_mode = last_mode;
                    context_anchor = anchor;
                }
            },
            record_from,
            Some((&self.session, Path::new(&self.cwd))),
        );
        if leaf != self.leaf {
            return None;
        }
        let end = match &parent {
            Some(id) => self.ids.iter().position(|p| p == id)? + 1,
            None => 0,
        };
        // Up to placed summaries *before* the retained Turn even though they
        // were appended later. Carry them onto the branch at the next save.
        let prefixes: Vec<_> = records
            .get(end..)?
            .iter()
            .filter_map(|row| match row {
                Record::RewindSummary(b)
                    if b.before && b.cut.is_some_and(|at| at <= self.checkpoints[index]) =>
                {
                    Some(b.clone())
                }
                _ => None,
            })
            .collect();
        records.truncate(end);
        self.ids.truncate(end);
        self.checkpoints.truncate(index);
        self.attached = false;
        self.leaf = parent;
        self.last_mode = parent_mode;
        self.rewound = true;
        self.prompt_parents.truncate(index);
        self.checkpoint_dirs.truncate(index);
        self.backups.rewind(index);
        let mut reopened = if prefixes.is_empty() {
            let mut reopened = journal::reopen(records);
            reopened.context_anchor = context_anchor;
            reopened
        } else {
            // Restored prefixes are appended as summary records on the retained
            // chain. Reopening that chain clears the old reply's usage anchor.
            journal::restore_prefixes(records, prefixes)
        };
        reopened.results = results;
        Some(reopened)
    }

    fn checkpoints(&self) -> &[usize] {
        &self.checkpoints
    }

    fn file_before(&self, index: usize, path: &Path) -> Option<(PathBuf, Option<Vec<u8>>)> {
        let path = self.resolved(index, path);
        let before = self.backups.before(index, &path)?;
        Some((path, before))
    }

    fn file_now(&self, index: usize, path: &Path) -> Option<(PathBuf, Option<Vec<u8>>)> {
        let path = self.resolved(index, path);
        let now = std::fs::read(&path).ok();
        Some((path, now))
    }

    fn restore_files(&mut self, index: usize) -> Result<Vec<Change>, usize> {
        self.backups.restore(&self.cwd, index)
    }

    fn changes(&self) -> Vec<crate::domain::rewind::Entry> {
        self.backups.entries(&self.cwd).unwrap_or_default()
    }

    fn track(
        &mut self,
        change: &crate::application::tools::Change,
        mask: &CredentialMask,
    ) -> Result<(), String> {
        if self.entrypoint == Entrypoint::Shell {
            self.own_new().map_err(|e| e.to_string())?;
            if let Some(delta) = self
                .backups
                .delta(&self.cwd, &self.assistant, change, mask)
                .map_err(|e| e.to_string())?
            {
                let mut bytes = Vec::new();
                metadata(&mut bytes, delta);
                self.append_bytes(&bytes).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn worktree(&mut self, stay: Option<&Stay>) -> Result<(), String> {
        self.write_stay(stay)
            .map_err(|error| failure(&self.journal, error))
    }

    fn bind_recipient(&mut self, recipient: Option<&str>) {
        Writer::bind_recipient(self, recipient);
    }

    fn mark_resumed(&mut self) {
        self.resumed = true;
    }

    fn transcript_path(&self) -> Option<PathBuf> {
        Some(self.journal.clone())
    }

    fn last_record_ids(&self) -> Option<(String, Option<String>)> {
        Some((self.leaf.clone()?, self.last_parent.clone()))
    }

    fn compaction_preserved_uuids(&self) -> Vec<String> {
        let Some(parent) = self.last_parent.as_deref() else {
            return Vec::new();
        };
        let Ok(bytes) = fs::read(&self.journal) else {
            return Vec::new();
        };
        let mut ids = Vec::new();
        let decoded = decode_through(
            &bytes,
            Some(parent),
            |row, _, _| {
                if record_from(&row).is_some() {
                    if let Some(uuid) = row["uuid"].as_str() {
                        ids.push(uuid.to_owned());
                    }
                }
            },
            record_from,
            None,
        );
        let records = decoded.records;
        let history = journal::history(&records);
        let paired = journal::paired_tool_tail(&history).is_some();
        if !paired
            && !matches!(
                history.last(),
                Some(Message::Assistant(_) | Message::AssistantBlocks(_))
            )
        {
            return Vec::new();
        }
        let Some(start) = records.iter().rposition(|record| match record {
            Record::Message(Message::AssistantBlocks(blocks)) => !blocks.is_empty(),
            Record::Message(Message::Assistant(_)) | Record::NoResponse => true,
            _ => false,
        }) else {
            return Vec::new();
        };
        if !paired {
            return ids.get(start).cloned().into_iter().collect();
        }
        records
            .iter()
            .zip(ids)
            .skip(start)
            .filter_map(|(record, id)| {
                matches!(
                    record,
                    Record::Message(
                        Message::Assistant(_)
                            | Message::AssistantBlocks(_)
                            | Message::UserBlocks(_)
                            | Message::System(_)
                    ) | Record::PlanWrite(..)
                        | Record::PlanInterruption(_)
                        | Record::PlanResult { .. }
                        | Record::PlanExit { .. }
                        | Record::InvalidResultFlags { .. }
                        | Record::QueuedRefusal
                )
                .then_some(id)
            })
            .collect()
    }

    fn tool_results(&self) -> Option<PathBuf> {
        Some(super::projects::results_of(&self.journal))
    }

    fn publish(&mut self) -> Result<(), String> {
        self.publish_copy()
            .map_err(|error| failure(&self.journal, error))
    }

    fn keep_tasks(&mut self, tasks: &[serde_json::Value]) -> Result<(), String> {
        self.copy_tasks(tasks)
            .map_err(|error| failure(&self.journal, error))
    }

    fn forget_unanswered(&mut self) {
        self.forget_unanswered_calls();
    }

    fn append_checkpoint(&mut self, record: &Record) -> Result<(), String> {
        self.write(record, true, None, None, None)
            .map_err(|e| e.to_string())
    }

    fn append_tool(&mut self, record: &Record, detail: ToolRecord<'_>) -> Result<(), String> {
        self.write(record, false, None, Some(detail), None)
            .map_err(|e| e.to_string())
    }

    fn append_message(&mut self, record: &Record, detail: MessageDetail) -> Result<(), String> {
        let summary = matches!(record, Record::Message(Message::Summary(_)));
        self.write(record, summary, None, None, Some(detail))
            .map_err(|error| failure(&self.journal, error))
    }

    fn append(&mut self, record: &Record) -> Result<(), String> {
        self.append_prompt(record, None)
    }

    fn provider_error(&mut self, retrying: &Retrying) -> Result<(), String> {
        self.write_api_error(retrying)
            .map_err(|error| failure(&self.journal, error))
    }

    fn append_prompt(&mut self, record: &Record, mode: Option<Mode>) -> Result<(), String> {
        // A summary is the first record of a successful compaction, before
        // the command row (rewind-edges-120x40.json).
        self.write(
            record,
            matches!(record, Record::Message(Message::Summary(_))),
            mode,
            None,
            None,
        )
        .map_err(|error| failure(&self.journal, error))
    }
}

/// Why a message could not be appended, naming the journal unless another process owns it.
fn failure(journal: &Path, error: std::io::Error) -> String {
    match error.to_string() {
        reason if reason == NOT_OWNER => reason,
        reason => format!("{}: {reason}", journal.display()),
    }
}

impl Drop for Writer {
    /// A writer that still owns the journal gives it up: its lock goes.
    fn drop(&mut self) {
        if self.owned && self.holds() {
            // Preserve the ordering for --continue without inventing a Turn
            // or copying the comparator's private exit records (ADR 0010).
            if self.resumed {
                let _ = OpenOptions::new()
                    .write(true)
                    .open(&self.journal)
                    .and_then(|file| file.set_modified(std::time::SystemTime::now()));
            }
            let _ = fs::remove_file(&self.lock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{decode::checked_object, path, projects::backups_of, tests::records};
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::action::{Content, ToolUse};
    use serde_json::{json, Map, Value};

    /// A reply's usage or an automatic boundary changes the record, not how a failed write reads.
    #[test]
    fn a_failed_message_write_names_the_journal_whatever_its_detail() {
        let scratch = Scratch::new("detail-failure");
        let journal = scratch.0.join("taken.jsonl");
        fs::write(&journal, "").unwrap();
        let reply = Record::Message(Message::AssistantBlocks(vec![Content::Text(
            "Reply.".into(),
        )]));
        for detail in [
            MessageDetail::Plain,
            MessageDetail::Reply(Default::default()),
            MessageDetail::AutomaticCompaction,
        ] {
            let mut writer = Writer::create(journal.clone(), &scratch.0, Entrypoint::Print);
            assert_eq!(
                writer.append_message(&reply, detail),
                Err(format!("{}: Session already exists", journal.display()))
            );
        }
    }

    #[test]
    fn rewind_recovers_context_before_compaction() {
        rewind_recovers_context(1, 100);
    }

    #[test]
    fn rewind_recovers_context_after_compaction() {
        rewind_recovers_context(4, 300);
    }

    fn rewind_recovers_context(index: usize, expected: u64) {
        use crate::domain::turn::ContextUsage;
        {
            let scratch = Scratch::new(&format!("rewind-context-{index}"));
            let ws = &scratch.0;
            let mut writer = Writer::create(path(ws, ws, "s1"), ws, Entrypoint::Shell);
            for (n, tokens) in [100, 200, 300, 400].into_iter().enumerate() {
                if n == 2 {
                    writer
                        .append(&Record::Message(Message::Summary("Summary.".into())))
                        .unwrap();
                }
                writer
                    .append(&Record::Prompt {
                        message: Message::User(format!("Prompt {n}")),
                        model: "test".into(),
                    })
                    .unwrap();
                writer
                    .append_message(
                        &Record::Message(Message::AssistantBlocks(vec![Content::Text(format!(
                            "Reply {n}"
                        ))])),
                        MessageDetail::Reply(ContextUsage {
                            input_tokens: tokens,
                            output_tokens: 5,
                            ..Default::default()
                        }),
                    )
                    .unwrap();
            }
            let reopened = writer.rewind(index).unwrap();
            assert_eq!(
                reopened.context_anchor.split(&reopened.history).0,
                expected + 5
            );
        }
    }
    /// rewind-files-120x40.json and rewind-both-120x40.json, next prompt's snapshot.
    #[test]
    fn rewind_files_next_snapshot_versions_the_replacements() {
        let scratch = Scratch::new("rewind-next");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |writer: &mut Writer, text: &str| {
            writer
                .append(&Record::Prompt {
                    message: Message::User(text.into()),
                    model: "test".into(),
                })
                .unwrap()
        };
        let notes = ws.join("notes.txt");
        let new = ws.join("new.txt");
        submit(&mut writer, "Edit");
        fs::write(&notes, "edited").unwrap();
        writer
            .track(
                &Change {
                    path: notes.clone(),
                    before: Some(b"old".to_vec()),
                    after: b"edited".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        submit(&mut writer, "Write");
        fs::write(&new, "created").unwrap();
        writer
            .track(
                &Change {
                    path: new,
                    before: None,
                    after: b"created".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        submit(&mut writer, "Next");
        let before = fs::read(&journal).unwrap();
        assert_eq!(
            writer.restore_files(0),
            Ok(vec![Change {
                path: notes,
                before: Some(b"edited".to_vec()),
                after: b"old".to_vec(),
                cell: None,
            }])
        );
        assert_eq!(before, fs::read(&journal).unwrap());
        submit(&mut writer, "After");
        let raw = fs::read_to_string(&journal).unwrap();
        let last = raw
            .lines()
            .rfind(|line| line.contains("file-history-snapshot"))
            .unwrap();
        let row = Value::Object(checked_object(last.as_bytes()).unwrap());
        let files = &row["snapshot"]["trackedFileBackups"];
        assert_eq!(files["notes.txt"]["version"], 3);
        assert_eq!(files["new.txt"]["version"], 3);
        assert!(files["new.txt"]["backupFileName"].is_null());
        let copy = files["notes.txt"]["backupFileName"].as_str().unwrap();
        assert!(copy.ends_with("@v3"));
        assert_eq!(
            fs::read(ws.join("file-history/s1").join(copy)).unwrap(),
            b"old"
        );
    }

    /// rewind-reopen-120x40.json. Surviving deltas supply baselines and a new
    /// prompt reuses the final snapshot without copying unchanged files.
    #[test]
    fn rewind_reopen_rebuilds_parents_snapshots_and_deltas() {
        let scratch = Scratch::new("rewind-rebuild");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&submit("First")).unwrap();
        let parent = writer.leaf.clone();
        writer.append(&submit("Edit")).unwrap();
        let notes = ws.join("notes.txt");
        fs::write(&notes, "edited").unwrap();
        writer
            .track(
                &crate::application::tools::Change {
                    path: notes,
                    before: Some(b"old".to_vec()),
                    after: b"edited".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        writer.append(&submit("Discard")).unwrap();
        writer.rewind(2);
        writer.append(&submit("After")).unwrap();
        drop(writer);
        let (mut writer, _) = Writer::open(journal.clone(), ws, Entrypoint::Shell).unwrap();
        assert_eq!(writer.prompt_parents.len(), 3);
        assert_eq!(writer.changes()[1].turn.summary(), "notes.txt +1 -1");
        writer.append(&submit("Resume")).unwrap();
        assert_eq!(fs::read_dir(ws.join("file-history/s1")).unwrap().count(), 2);
        let raw = fs::read_to_string(&journal).unwrap();
        let snapshot = raw
            .lines()
            .rfind(|l| l.contains("file-history-snapshot"))
            .unwrap();
        let value = Value::Object(checked_object(snapshot.as_bytes()).unwrap());
        assert_eq!(
            value["snapshot"]["trackedFileBackups"]["notes.txt"]["version"],
            2
        );
        writer.rewind(1);
        assert_eq!(writer.leaf, parent);
    }

    /// rewind-edges-120x40.json, clearrestore. The replacement starts a new chain
    /// when the command had no parent (ADR 0027).
    #[test]
    fn rewind_to_the_root_does_not_revive_the_old_branch() {
        let scratch = Scratch::new("rewind-root");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&submit("First")).unwrap();
        writer.rewind(0);
        writer.append(&submit("After")).unwrap();
        drop(writer);
        let (_, records) = Writer::open(journal, ws, Entrypoint::Shell).unwrap();
        assert_eq!(records, [submit("After")]);
    }

    /// sessions/rewind-backups-120x40.json, all five prompts and both first changes.
    #[test]
    fn rewind_backups_and_records() {
        use crate::application::tools::Change;
        let scratch = Scratch::new("rewind");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let journal = path(&scratch.0, &ws, "s1");
        let mut writer = Writer::create(journal.clone(), &ws, Entrypoint::Shell);
        let dir = scratch.0.join("file-history/s1");
        let notes = ws.join("notes.txt");
        let new = ws.join("new.txt");
        let original = "line one\nline two\nline three\n";
        let twice = "line one\nline 2 edited\nline 3 edited\n";
        let third = "line 1 edited\nline 2 edited\nline 3 edited\n";
        let created = "new file line 1\nnew file line 2\n";
        fs::write(&notes, original).unwrap();
        let mut ids = Vec::new();
        let mut calls = Vec::new();
        let mut turn = |text: &str, changes: &[(&Path, &str)]| {
            writer
                .append(&Record::Prompt {
                    message: Message::User(text.into()),
                    model: "test".into(),
                })
                .unwrap();
            ids.push(writer.leaf.clone().unwrap());
            for &(path, text) in changes {
                let tool = if path == notes { "Edit" } else { "Write" };
                writer
                    .append(&Record::Message(Message::AssistantBlocks(vec![
                        Content::ToolUse(ToolUse {
                            name: tool.into(),
                            id: tool.into(),
                            input: Map::new(),
                        }),
                    ])))
                    .unwrap();
                calls.push(writer.leaf.clone().unwrap());
                let change = Change {
                    path: path.into(),
                    before: fs::read(path).ok(),
                    after: text.as_bytes().into(),
                    cell: None,
                };
                fs::write(path, text).unwrap();
                writer.track(&change, &CredentialMask::default()).unwrap();
            }
        };
        turn("Alpha topic.", &[]);
        assert!(!dir.exists());
        turn(
            "Edit the notes twice.",
            &[
                (&notes, "line one\nline 2 edited\nline three\n"),
                (&notes, twice),
            ],
        );
        turn("Edit and write.", &[(&notes, third), (&new, created)]);
        turn("Write it again.", &[(&new, "second content\n")]);
        turn("Echo topic.", &[]);

        let raw = fs::read_to_string(journal).unwrap();
        let entries: Vec<_> = raw
            .lines()
            .map(|line| Value::Object(checked_object(line.as_bytes()).unwrap()))
            .filter(|row| row["type"].as_str().unwrap().starts_with("file-history-"))
            .collect();
        assert_eq!(entries.len(), 7, "{raw}");
        let hash = |p: &Path| {
            let path = p.to_string_lossy().replace('/', "\\");
            let digest = ring::digest::digest(&ring::digest::SHA256, path.as_bytes());
            format!(
                "{:016x}",
                u64::from_be_bytes(digest.as_ref()[..8].try_into().unwrap())
            )
        };
        let (n, f) = (hash(&notes), hash(&new));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
        for (name, bytes) in [
            (format!("{n}@v1"), original),
            (format!("{n}@v2"), twice),
            (format!("{n}@v3"), third),
            (format!("{f}@v2"), created),
            (format!("{f}@v3"), "second content\n"),
        ] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), bytes);
        }
        let timestamp = |v: &Value| {
            let s = v.as_str().unwrap();
            assert_eq!(s.len(), 24);
            assert!(s.ends_with('Z'));
            s.to_owned()
        };
        let backup = |name: Option<&String>, version: usize, v: &Value| {
            json!({
                "backupFileName": name.map(|h| format!("{h}@v{version}")), "version":version,
                "backupTime": timestamp(&v["backupTime"]), "realParentDir":ws
            })
        };
        for (i, call, prompt, file, hash) in
            [(2, 0, 1, "notes.txt", Some(&n)), (4, 3, 2, "new.txt", None)]
        {
            let row = &entries[i];
            assert_eq!(
                *row,
                json!({"type":"file-history-delta","messageId":calls[call],
                "trackingPath":file,"backup":backup(hash,1,&row["backup"]),
                "snapshotMessageId":ids[prompt],"timestamp":timestamp(&row["timestamp"])})
            );
        }
        for (prompt, i) in [0, 1, 3, 5, 6].into_iter().enumerate() {
            let snap = &entries[i]["snapshot"];
            let files = &snap["trackedFileBackups"];
            let mut expected = json!({});
            if prompt >= 2 {
                expected["notes.txt"] = backup(Some(&n), prompt.min(3), &files["notes.txt"]);
            }
            if prompt >= 3 {
                expected["new.txt"] = backup(Some(&f), prompt - 1, &files["new.txt"]);
            }
            assert_eq!(
                entries[i],
                json!({"type":"file-history-snapshot","messageId":ids[prompt],
                "snapshot":{"messageId":ids[prompt],"trackedFileBackups":expected,
                    "timestamp":timestamp(&snap["timestamp"])},"isSnapshotUpdate":false})
            );
        }
        let notes_at = |i: usize| &entries[i]["snapshot"]["trackedFileBackups"]["notes.txt"];
        assert_eq!(notes_at(5), notes_at(6));
    }

    /// The backups stand beside `projects/` in the journal's data directory, and a tracked
    /// file that cannot be read keeps its last version without the prompt being refused.
    #[test]
    fn rewind_snapshot_keeps_the_last_version_of_a_file_it_cannot_read() {
        use crate::application::tools::Change;
        let scratch = Scratch::new("rewind-unreadable");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let journal = path(&scratch.0, &ws, "s1");
        let mut writer = Writer::create(journal.clone(), &ws, Entrypoint::Shell);
        let prompt = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&prompt("First.")).unwrap();
        let notes = ws.join("notes.txt");
        let change = Change {
            path: notes.clone(),
            before: Some(b"old".to_vec()),
            after: b"new".to_vec(),
            cell: None,
        };
        writer.track(&change, &CredentialMask::default()).unwrap();
        let copies = scratch.0.join("file-history").join("s1");
        assert_eq!(fs::read_dir(&copies).unwrap().count(), 1);
        // A folder in the file's place cannot be read as a file.
        fs::create_dir_all(&notes).unwrap();
        writer.append(&prompt("Second.")).unwrap();
        let raw = fs::read_to_string(&journal).unwrap();
        let last = raw
            .lines()
            .rfind(|line| line.contains("file-history-snapshot"))
            .unwrap();
        let row = Value::Object(checked_object(last.as_bytes()).unwrap());
        assert_eq!(
            row["snapshot"]["trackedFileBackups"]["notes.txt"]["version"],
            1
        );
        assert_eq!(fs::read_dir(&copies).unwrap().count(), 1);
        let elsewhere = scratch.0.join("s2.jsonl");
        assert_eq!(backups_of(&elsewhere), None);
    }

    /// rewind-conversation-120x40.json: the turns a restore removed stay in the file, and a
    /// reopened Session does not read them.
    #[test]
    fn reopening_reads_only_the_records_that_lead_to_the_last_one() {
        let scratch = Scratch::new("rewind-chain");
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        let mut writer = Writer::create(journal, Path::new(r"D:\w\ws"), Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::example".into(),
        };
        let reply = |text: &str| {
            Record::Message(Message::AssistantBlocks(vec![Content::Text(text.into())]))
        };
        for record in [
            submit("Alpha."),
            reply("One."),
            submit("Bravo."),
            reply("Two."),
        ] {
            writer.append(&record).unwrap();
        }
        writer.rewind(1);
        for record in [submit("Charlie."), reply("Three.")] {
            writer.append(&record).unwrap();
        }
        drop(writer);
        assert_eq!(
            records(&scratch),
            [
                submit("Alpha."),
                reply("One."),
                submit("Charlie."),
                reply("Three.")
            ]
        );
    }
}
