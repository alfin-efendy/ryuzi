//! The owner lock of a journal: the lock file `{sessionId}.lock` beside it, which names the
//! owner's process id, that process's start time and a random nonce, and is taken over only
//! once its owner is verified dead. [`Held`] is the same lock on the scheduled jobs of a
//! Workspace.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::process;
use crate::adapters::output::history;

/// What a writer that no longer holds the lock is told.
pub(super) const NOT_OWNER: &str = "this process no longer owns the Session";
/// How long a lock file may stay without a readable owner while its writer fills it in.
pub(super) const LOCK_FILLING: Duration = Duration::from_secs(2);

/// Why a journal cannot be opened for writing.
#[derive(Debug)]
pub enum OpenError {
    /// A live process owns it; holds that process's id.
    InUse(u32),
    Io(io::Error),
}

/// A lock's owner as its file names it.
pub(super) struct Owner {
    pid: u32,
    started: Option<u64>,
    pub(super) nonce: String,
}

impl Owner {
    /// Whether the owner still runs.
    fn alive(&self) -> bool {
        process::runs(self.pid, self.started)
    }
}

/// The owner the lock file at `lock` names, if it can be read.
pub(super) fn owner(lock: &Path) -> Option<Owner> {
    let text = fs::read_to_string(lock).ok()?;
    let Value::Object(owner) = serde_json::from_str(&text).ok()? else {
        return None;
    };
    Some(Owner {
        pid: u32::try_from(owner.get("pid")?.as_u64()?).ok()?,
        started: owner.get("started").and_then(Value::as_u64),
        nonce: owner.get("nonce")?.as_str()?.to_owned(),
    })
}

/// Whether a live process holds the journal at `journal` for writing.
pub fn held(journal: &Path) -> bool {
    owner(&journal.with_extension("lock")).is_some_and(|owner| owner.alive())
}

/// Takes the lock at `lock` for this process with `nonce`: creates it, or, when it exists, takes
/// it over once its owner is verified dead. A live owner keeps it. What stands in the way for a
/// moment is waited for as long as `patience`; with none, a lock being filled in stays.
pub(super) fn acquire(lock: &Path, nonce: &str, patience: Duration) -> Result<(), OpenError> {
    let started = Instant::now();
    loop {
        match OpenOptions::new().write(true).create_new(true).open(lock) {
            Ok(mut file) => {
                let pid = std::process::id();
                let owner = json!({"pid": pid, "started": process::started(pid), "nonce": nonce});
                return file
                    .write_all(owner.to_string().as_bytes())
                    .and_then(|()| file.sync_all())
                    .map_err(OpenError::Io);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
                ) =>
            {
                let filling = || {
                    fs::metadata(lock)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|at| at.elapsed().ok())
                        .is_some_and(|age| age < LOCK_FILLING)
                };
                let waits = started.elapsed() < patience;
                let in_the_way = match owner(lock) {
                    Some(owner) if owner.alive() => return Err(OpenError::InUse(owner.pid)),
                    // Being filled in by the writer that just made it.
                    None if filling() && (waits || patience.is_zero()) => Some(error),
                    // A dead owner's lock goes. Another process that reads it at that moment, or
                    // removes it first, keeps Windows from removing it for a moment.
                    _ => match fs::remove_file(lock) {
                        Err(kept) if kept.kind() == io::ErrorKind::PermissionDenied => Some(kept),
                        Err(kept) if kept.kind() != io::ErrorKind::NotFound => {
                            return Err(OpenError::Io(kept))
                        }
                        // No lock is there and none can be made: Windows still removes the last
                        // one, or the folder takes no new file.
                        Err(_) if error.kind() == io::ErrorKind::PermissionDenied => Some(error),
                        _ => None,
                    },
                };
                if let Some(error) = in_the_way {
                    if !waits {
                        return Err(OpenError::Io(error));
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
            Err(error) => return Err(OpenError::Io(error)),
        }
    }
}

/// A lock file that this process took, given up when it is dropped.
pub struct Held {
    lock: PathBuf,
    nonce: String,
}

impl Held {
    /// The lock file at `lock`, unless a process that runs holds it or it cannot be written now.
    pub fn take(lock: &Path) -> Option<Held> {
        let nonce = history::new_session_id();
        acquire(lock, &nonce, Duration::ZERO).ok()?;
        Some(Held {
            lock: lock.to_path_buf(),
            nonce,
        })
    }

    /// Whether this is the lock file at `lock` and it is still this one's.
    pub fn holds(&self, lock: &Path) -> bool {
        self.lock == lock && owner(lock).is_some_and(|owner| owner.nonce == self.nonce)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.holds(&self.lock) {
            let _ = fs::remove_file(&self.lock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{prompt, writer},
        Entrypoint, Writer,
    };
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Journal;

    /// ADR 0010's fence: once the lock names another writer, as a handoff or a takeover leaves
    /// it, this writer cannot append and the journal stays as it was.
    #[test]
    fn a_stale_writer_cannot_append_after_a_handoff() {
        let scratch = Scratch::new("journal-stale");
        let mut writer = writer(&scratch);
        writer.append(&prompt("First prompt.")).unwrap();
        let journal = scratch.0.join("projects/ws/s1.jsonl");
        let lock = scratch.0.join("projects/ws/s1.lock");
        let before = fs::read(&journal).unwrap();
        let pid = std::process::id();
        let handed = json!({"pid": pid, "started": process::started(pid), "nonce": "other"});
        fs::write(&lock, handed.to_string()).unwrap();
        assert_eq!(
            writer.append(&prompt("Second prompt.")),
            Err(NOT_OWNER.to_owned())
        );
        assert_eq!(fs::read(&journal).unwrap(), before);
        drop(writer);
        assert!(lock.exists(), "a stale writer leaves the new owner's lock");
    }

    /// A live owner keeps its journal; a lock whose process is gone, or whose process id now names
    /// a process started at another time, is taken over.
    #[test]
    fn a_live_owner_keeps_the_session_and_a_dead_ones_lock_is_taken_over() {
        let scratch = Scratch::new("journal-owner");
        let mut first = writer(&scratch);
        first.append(&prompt("First prompt.")).unwrap();
        let journal = scratch.0.join("projects/ws/s1.jsonl");
        let lock = scratch.0.join("projects/ws/s1.lock");
        match Writer::open(journal.clone(), Path::new("ws"), Entrypoint::Print) {
            Err(OpenError::InUse(pid)) => assert_eq!(pid, std::process::id()),
            other => panic!("not refused: {:?}", other.map(|(_, records)| records)),
        }
        drop(first);
        assert!(!lock.exists());
        // A process that has exited.
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let gone = child.id();
        child.wait().unwrap();
        // Windows gives the ID to another process once every handle of this one is closed.
        std::mem::forget(child);
        fs::write(
            &lock,
            json!({"pid": gone, "started": 1, "nonce": "dead"}).to_string(),
        )
        .unwrap();
        let (taken, kept) =
            Writer::open(journal.clone(), Path::new("ws"), Entrypoint::Print).unwrap();
        assert_eq!(kept, [prompt("First prompt.")]);
        assert!(taken.holds());
        drop(taken);
        assert!(!lock.exists());
        // This process's id with another start time: the id was reused.
        let pid = std::process::id();
        fs::write(
            &lock,
            json!({"pid": pid, "started": process::started(pid).unwrap() + 1, "nonce": "old"})
                .to_string(),
        )
        .unwrap();
        let (taken, _) = Writer::open(journal, Path::new("ws"), Entrypoint::Print).unwrap();
        assert!(taken.holds());
    }

    /// Makes `folder` take no new file.
    #[cfg(windows)]
    fn close(folder: &Path) {
        let mut icacls = std::process::Command::new("icacls");
        icacls.arg(folder).args(["/deny", "*S-1-1-0:(WD)"]);
        let done = icacls.stdout(std::process::Stdio::null()).status();
        assert!(done.unwrap().success());
    }

    #[cfg(unix)]
    fn close(folder: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    }

    /// The scheduled jobs are looked at again within a second. A lock that another shell fills in
    /// at that moment, one with a folder in its place and one whose folder takes no new file are
    /// not waited for, and what is there stays.
    #[test]
    fn a_held_lock_that_cannot_be_taken_now_is_not_waited_for() {
        let scratch = Scratch::new("lock-not-now");
        let filling = scratch.0.join("filling.lock");
        fs::write(&filling, "").unwrap();
        let folder = scratch.0.join("folder.lock");
        fs::create_dir(&folder).unwrap();
        let closed = scratch.0.join("closed");
        fs::create_dir(&closed).unwrap();
        close(&closed);
        let locks = [filling, folder, closed.join("any.lock")];
        let taken = locks.each_ref().map(|lock| {
            let (send, taken) = std::sync::mpsc::channel();
            let lock = lock.clone();
            thread::spawn(move || send.send(Held::take(&lock).is_some()));
            taken.recv_timeout(LOCK_FILLING / 2)
        });
        assert_eq!(taken, [Ok(false); 3]);
        assert_eq!(locks.map(|lock| lock.exists()), [true, true, false]);
        // A journal's writer waits too, and then says why it has no lock.
        let refused = acquire(&closed.join("any.lock"), "n", Duration::from_millis(20));
        let refused = refused.map_err(|error| match error {
            OpenError::Io(error) => error.kind(),
            OpenError::InUse(pid) => panic!("in use by {pid}"),
        });
        assert_eq!(refused, Err(io::ErrorKind::PermissionDenied));
    }
}
