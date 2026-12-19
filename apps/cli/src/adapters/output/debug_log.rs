//! The debug log's destination: stderr, a file, or `<Session ID>.txt` in a folder once the
//! Session is known. Lines for a file are held until the run passed its input checks, so that an
//! input error leaves no file behind (ADR 0045); the file's folder is made with the first line
//! written, and a `latest` link beside it points at it. What the lines say and which are kept is
//! the debug options' ([`crate::adapters::input::debug`]).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};

use super::history;

/// Where the lines go.
pub enum Sink {
    Stderr,
    Path(PathBuf),
    /// `<folder>/<Session ID>.txt`, held until the Session is known.
    Session(PathBuf),
}

struct Log {
    sink: Sink,
    /// The Session whose file a [`Sink::Session`] writes, once it is known.
    session: Option<String>,
    held: Vec<String>,
    /// Whether the run passed its input checks. Until then the lines for a file are held.
    proceeding: bool,
    /// The open file, or `Err` once opening or writing it failed.
    file: Option<Result<File, ()>>,
}

impl Log {
    fn write(&mut self, line: String) {
        let path = match (&self.sink, &self.session) {
            (Sink::Stderr, _) => {
                let _ = std::io::stderr().write_all(line.as_bytes());
                return;
            }
            _ if !self.proceeding => {
                self.held.push(line);
                return;
            }
            (Sink::Path(path), _) => path.clone(),
            (Sink::Session(_), None) => {
                self.held.push(line);
                return;
            }
            (Sink::Session(dir), Some(id)) => dir.join(format!("{id}.txt")),
        };
        let Ok(file) = self.file.get_or_insert_with(|| open(&path)) else {
            return;
        };
        if file.write_all(line.as_bytes()).is_err() {
            self.file = Some(Err(()));
        }
    }

    /// Writes the held lines, when they can be.
    fn flush(&mut self) {
        if self.proceeding {
            for line in std::mem::take(&mut self.held) {
                self.write(line);
            }
        }
    }

    fn name(&mut self, session: &str) {
        if let (Sink::Session(_), id @ None) = (&self.sink, &mut self.session) {
            *id = Some(session.to_owned());
            self.flush();
        }
    }
}

/// Opens the log at `path` for appending, making its folder, and points `latest` beside it at
/// it. The comparator silently drops log file failures, including directory creation failures.
fn open(path: &Path) -> Result<File, ()> {
    let opened = match path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        Some(dir) => fs::create_dir_all(dir),
        None => Ok(()),
    }
    .and_then(|()| OpenOptions::new().create(true).append(true).open(path));
    match opened {
        Ok(file) => {
            link_latest(path);
            Ok(file)
        }
        Err(_) => Err(()),
    }
}

/// Points the link `latest` beside the log at the log's absolute path, as the comparator does
/// when its first line lands: a link already there is replaced, a log named `latest` gets none,
/// and a link that cannot be made (a symbolic link may need a right the process lacks) is left
/// out without a word.
fn link_latest(log: &Path) {
    let Ok(log) = std::path::absolute(log) else {
        return;
    };
    let (Some(dir), Some(name)) = (log.parent(), log.file_name()) else {
        return;
    };
    if name.eq_ignore_ascii_case("latest") {
        return;
    }
    let link = dir.join("latest");
    if fs::symlink_metadata(&link).is_ok_and(|meta| meta.file_type().is_symlink()) {
        let _ = fs::remove_file(&link);
    }
    #[cfg(windows)]
    let _ = std::os::windows::fs::symlink_file(&log, &link);
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(&log, &link);
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(|e| e.into_inner())
}

/// Opens the log on `sink`, holding the lines for a file until [`proceed`].
pub fn start(sink: Sink) {
    *lock() = Some(Log {
        sink,
        session: None,
        held: Vec::new(),
        proceeding: false,
        file: None,
    });
}

/// The run passed its input checks: the held lines and the next ones may go to their file.
pub fn proceed() {
    if let Some(log) = lock().as_mut() {
        log.proceeding = true;
        log.flush();
    }
}

/// Names the Session whose file the held lines and the next ones go to.
pub fn session(id: &str) {
    if let Some(log) = lock().as_mut() {
        log.name(id);
    }
}

/// Ends the log: lines still held for a Session that never opened go to a file of their own
/// when the run passed its input checks, and are dropped when it did not.
pub fn end() {
    let mut log = lock();
    if let Some(log) = log.as_mut() {
        if log.proceeding && !log.held.is_empty() {
            log.name(&history::new_session_id());
        }
    }
    *log = None;
}

/// Writes `line` when the log is open.
pub fn write(line: String) {
    if let Some(log) = lock().as_mut() {
        log.write(line);
    }
}

/// Like [`write`], without waiting for the log: a panic hook may run on the thread that holds
/// it, so the line is dropped when the log is busy.
pub fn try_write(line: String) {
    let mut log = match LOG.try_lock() {
        Ok(log) => log,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    if let Some(log) = log.as_mut() {
        log.write(line);
    }
}
