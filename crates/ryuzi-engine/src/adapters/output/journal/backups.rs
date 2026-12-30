//! Interactive Session checkpoints (fixtures/sessions/rewind-backups-120x40.json).
//! Only the backup files hold the bytes. The journal links each version to a prompt.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ring::digest::{digest, SHA256};
use serde_json::{json, Value};

use super::{process, CredentialMask};
use crate::application::tools::Change;
use crate::domain::rewind::{self, snapshot_version};

#[derive(Default)]
pub(super) struct Backups {
    root: Option<PathBuf>,
    files: Vec<Tracked>,
    snapshots: Vec<Vec<usize>>,
    prompt: String,
}

struct Tracked {
    // ADR 0054 applies to the journal's paths. Keep using the original for I/O and hashing.
    mask: CredentialMask,
    path: PathBuf,
    version: usize,
    restored: bool,
    has_delta: bool,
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

fn writable(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            meta.is_file()
                && !meta.permissions().readonly()
                && OpenOptions::new().write(true).open(path).is_ok()
        }
        Err(error) => {
            error.kind() == io::ErrorKind::NotFound && path.parent().is_some_and(Path::is_dir)
        }
    }
}

fn replace(path: &Path, target: Option<&[u8]>) -> io::Result<()> {
    match target {
        Some(bytes) => fs::write(path, bytes),
        None => fs::remove_file(path),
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
        let mut version = snapshot_version(self.version, previous.as_deref(), bytes, self.restored);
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
        self.restored = false;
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

    /// Replay only metadata attached to surviving prompts (rewind-reopen-120x40.json).
    /// A snapshot can introduce a file whose delta was on the discarded branch.
    pub(super) fn rebuild(&mut self, bytes: &[u8], prompts: &[(String, String)]) {
        use std::collections::HashMap;
        let mut snapshots = HashMap::new();
        let mut deltas = HashMap::new();
        for object in bytes
            .split(|b| *b == b'\n')
            .filter_map(super::decode::checked_object)
        {
            let row = Value::Object(object);
            match row["type"].as_str() {
                Some("file-history-snapshot") => {
                    if let Some(id) = row["messageId"].as_str() {
                        snapshots.insert(id.to_owned(), row);
                    }
                }
                Some("file-history-delta") => {
                    if let Some(id) = row["snapshotMessageId"].as_str() {
                        deltas
                            .entry(id.to_owned())
                            .or_insert_with(Vec::new)
                            .push(row);
                    }
                }
                _ => {}
            }
        }
        for (id, cwd) in prompts {
            self.prompt.clone_from(id);
            if let Some(row) = snapshots.get(id) {
                if let Some(files) = row["snapshot"]["trackedFileBackups"].as_object() {
                    for (name, backup) in files {
                        self.remember(cwd, name, backup, false);
                    }
                }
            }
            self.snapshots
                .push(self.files.iter().map(|f| f.copies.len()).collect());
            for row in deltas.get(id).into_iter().flatten() {
                if let Some(name) = row["trackingPath"].as_str() {
                    self.remember(cwd, name, &row["backup"], true);
                }
            }
        }
    }

    fn remember(&mut self, cwd: &str, key: &str, backup: &Value, delta: bool) {
        let path = Path::new(cwd).join(key);
        let Some(version) = backup["version"]
            .as_u64()
            .and_then(|v| usize::try_from(v).ok())
        else {
            return;
        };
        if version == 0
            || key.contains("<token>")
            || !path.is_absolute()
            || path.parent() != backup["realParentDir"].as_str().map(Path::new)
            || path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return;
        }
        let copy = match &backup["backupFileName"] {
            Value::Null => None,
            Value::String(name) if Path::new(name).file_name() == Some(name.as_ref()) => {
                Some(name.clone())
            }
            _ => return,
        };
        let position = self
            .files
            .iter()
            .position(|f| f.path == path)
            .unwrap_or_else(|| {
                self.files.push(Tracked {
                    mask: CredentialMask::default(),
                    path,
                    version: 0,
                    restored: false,
                    has_delta: delta,
                    copies: if delta { Vec::new() } else { vec![None] },
                    time: String::new(),
                });
                self.files.len() - 1
            });
        let file = &mut self.files[position];
        if file.version != version {
            file.version = version;
            file.copies.push(copy);
            file.time = backup["backupTime"].as_str().unwrap_or_default().to_owned();
        }
    }

    /// The copy immediately before a tool call's turn (rewind-reopen-120x40.json).
    pub(super) fn before(&self, index: usize, path: &Path) -> Option<Option<Vec<u8>>> {
        let root = self.root.as_ref()?;
        let i = self.files.iter().position(|file| file.path == path)?;
        let file = &self.files[i];
        let version = self.snapshots.get(index)?.get(i).copied().unwrap_or(1);
        if version == 1 && !file.has_delta {
            return None;
        }
        file.copies
            .get(version - 1)?
            .as_ref()
            .map(|name| fs::read(root.join(name)))
            .transpose()
            .ok()
    }

    /// The tracked files and copies outlive their prompts (rewind-conversation-120x40.json).
    pub(super) fn rewind(&mut self, index: usize) {
        self.snapshots.truncate(index);
    }

    fn files(&self, cwd: &str) -> io::Result<Vec<rewind::File>> {
        let Some(root) = &self.root else {
            return Ok(Vec::new());
        };
        self.files
            .iter()
            .map(|file| {
                let versions = file
                    .copies
                    .iter()
                    .enumerate()
                    .map(|(i, copy)| {
                        if i == 0 && !file.has_delta {
                            return Err(rewind::Missing::Baseline);
                        }
                        copy.as_ref()
                            .map(|name| fs::read(root.join(name)))
                            .transpose()
                            .map_err(|_| rewind::Missing::Backup)
                    })
                    .collect();
                Ok(rewind::File {
                    name: file.key(cwd),
                    versions,
                    current: read(&file.path)?,
                })
            })
            .collect()
    }

    pub(super) fn entries(&self, cwd: &str) -> io::Result<Vec<rewind::Entry>> {
        Ok(rewind::entries(&self.snapshots, &self.files(cwd)?))
    }

    /// rewind-files-120x40.json. Only rewritten files get a disk-change note.
    pub(super) fn restore(&mut self, cwd: &str, index: usize) -> Result<Vec<Change>, usize> {
        let snapshot = self.snapshots.get(index).ok_or(1usize)?;
        let files = self.files(cwd).map_err(|_| 1usize)?;
        let plan = rewind::replacements(snapshot, &files);
        rewind::check_restore(
            plan.iter()
                .map(|(i, target)| target.is_ok() && writable(&self.files[*i].path)),
        )?;
        // rewind-edges-120x40.json. Preflight every path before changing any.
        // If an I/O error still occurs, put back the bytes read for this attempt.
        for (at, &(i, target)) in plan.iter().enumerate() {
            if replace(&self.files[i].path, target.expect("checked backup")).is_err() {
                for &(j, _) in plan[..=at].iter().rev() {
                    let _ = replace(&self.files[j].path, files[j].current.as_deref());
                }
                return Err(1);
            }
        }
        let mut written = Vec::new();
        for (i, target) in plan {
            let path = &self.files[i].path;
            if let Ok(Some(after)) = target {
                written.push(Change {
                    path: path.clone(),
                    before: files[i].current.clone(),
                    after: after.to_vec(),
                    cell: None,
                });
            }
            self.files[i].restored = true;
        }
        Ok(written)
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
            restored: false,
            has_delta: true,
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
