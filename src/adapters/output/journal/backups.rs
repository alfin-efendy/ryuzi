//! Interactive Session checkpoints (fixtures/sessions/rewind-backups-120x40.json).
//! Only the backup files hold the bytes. The journal links each version to a prompt.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ring::digest::{digest, SHA256};
use serde_json::{json, Value};

use super::{process, CredentialMask};
use crate::application::tools::Change;
use crate::domain::rewind::{self, next_version};

#[derive(Default)]
pub(super) struct Backups {
    pub(super) root: Option<PathBuf>,
    files: Vec<Tracked>,
    snapshots: Vec<Vec<usize>>,
    prompt: String,
}

struct Tracked {
    // ADR 0054 applies to the journal's paths. Keep using the original for I/O and hashing.
    mask: CredentialMask,
    path: PathBuf,
    version: usize,
    copies: Vec<Option<String>>,
    time: String,
}

fn timestamp() -> String {
    process::iso_time(process::now_ms())
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Tracked {
    fn key(&self, cwd: &str) -> String {
        self.path
            .strip_prefix(cwd)
            .unwrap_or(&self.path)
            .to_string_lossy()
            .into_owned()
    }

    fn record(&self) -> Value {
        json!({"backupFileName":self.copies.last(), "version":self.version, "backupTime":self.time,
            "realParentDir":self.path.parent().map(|p| self.mask.redact(&p.to_string_lossy()))})
    }

    fn keep(&mut self, root: &Path, bytes: Option<&[u8]>) -> io::Result<()> {
        let previous = self
            .copies
            .last()
            .and_then(Option::as_ref)
            .map(|name| fs::read(root.join(name)))
            .transpose()?;
        let mut version = next_version(self.version, previous.as_deref(), bytes);
        if version == self.version {
            return Ok(());
        }
        let name = if let Some(bytes) = bytes {
            fs::create_dir_all(root)?;
            let path = self.path.to_string_lossy().replace('/', "\\");
            let hash = digest(&SHA256, path.as_bytes());
            let prefix: String = hash.as_ref()[..8]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            loop {
                let name = format!("{prefix}@v{version}");
                match OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(root.join(&name))
                {
                    Ok(mut file) => {
                        file.write_all(bytes)?;
                        file.sync_data()?;
                        break Some(name);
                    }
                    // Never overwrite a backup left by an earlier launch.
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => version += 1,
                    Err(e) => return Err(e),
                }
            }
        } else {
            None
        };
        self.version = version;
        self.copies.push(name);
        self.time = timestamp();
        Ok(())
    }
}

impl Backups {
    pub(super) fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            ..Self::default()
        }
    }

    /// The tracked files and copies outlive their prompts (rewind-conversation-120x40.json).
    pub(super) fn rewind(&mut self, index: usize) {
        self.snapshots.truncate(index);
    }

    pub(super) fn entries(&self, cwd: &str) -> io::Result<Vec<rewind::Entry>> {
        let Some(root) = &self.root else {
            return Ok(Vec::new());
        };
        let files = self
            .files
            .iter()
            .map(|file| {
                let versions = file
                    .copies
                    .iter()
                    .map(|copy| {
                        copy.as_ref()
                            .map(|name| fs::read(root.join(name)))
                            .transpose()
                    })
                    .collect::<io::Result<_>>()?;
                Ok(rewind::File {
                    name: file.key(cwd),
                    versions,
                    current: read(&file.path)?,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(rewind::entries(&self.snapshots, &files))
    }

    /// The record of a prompt's snapshot, after a new version of each tracked file that
    /// changed. A file that cannot be read or copied now keeps its last version, so that a
    /// prompt is not refused for a backup (the comparator's handling is not measured).
    pub(super) fn snapshot(&mut self, cwd: &str, prompt: &str) -> Value {
        self.prompt = prompt.into();
        let mut files = json!({});
        if let Some(root) = &self.root {
            for file in &mut self.files {
                let _ = read(&file.path).and_then(|bytes| file.keep(root, bytes.as_deref()));
                files[file.mask.redact(&file.key(cwd))] = file.record();
            }
        }
        self.snapshots
            .push(self.files.iter().map(|f| f.copies.len()).collect());
        json!({"type":"file-history-snapshot", "messageId":prompt,
            "snapshot":{"messageId":prompt, "trackedFileBackups":files, "timestamp":timestamp()},
            "isSnapshotUpdate":false})
    }

    pub(super) fn delta(
        &mut self,
        cwd: &str,
        assistant: &str,
        change: &Change,
        mask: &CredentialMask,
    ) -> io::Result<Option<Value>> {
        let Some(root) = &self.root else {
            return Ok(None);
        };
        if change.before.as_ref() == Some(&change.after)
            || self.files.iter().any(|f| f.path == change.path)
        {
            return Ok(None);
        }
        let mut file = Tracked {
            mask: mask.clone(),
            path: change.path.clone(),
            version: 0,
            copies: Vec::new(),
            time: String::new(),
        };
        file.keep(root, change.before.as_deref())?;
        let record = json!({"type":"file-history-delta", "messageId":assistant, "trackingPath":mask.redact(&file.key(cwd)),
            "backup":file.record(), "snapshotMessageId":self.prompt, "timestamp":timestamp()});
        self.files.push(file);
        Ok(Some(record))
    }
}
