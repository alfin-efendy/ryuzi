//! The files a Workflow call's `scriptPath` names and the scripts launches save (F12 R66; ticket
//! 46; chunk-b9n4x7ks.js `oen`, chunk-xs8qwraz.js `gcs`).
//!
//! A script is read from one opened file: the rules are asked about the place that file is in
//! once it is open, with every link followed, and nothing is read unless the file at that place
//! is the one that was opened. A file that changed places meanwhile is refused.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::canonical_path;
use crate::application::workflow::scripts::{ScriptFiles, Unread};
use crate::application::workflow::SCRIPT_BYTES;

/// The script files of the machine's file system.
pub(super) struct Files;

impl ScriptFiles for Files {
    fn read(&self, path: &Path, allowed: &dyn Fn(&Path) -> bool) -> Result<String, Unread> {
        let file = open(path, true).map_err(|error| unopened(&error))?;
        let meta = file.metadata().map_err(|_| Unread::Failed)?;
        let opened = identity(&file, &meta).ok_or(Unread::Refused)?;
        if opened.links > 1 {
            return Err(Unread::Refused);
        }
        let real = canonical_path(&verbatim(path)).ok_or(Unread::Failed)?;
        let there = open(&real, false).map_err(|_| Unread::Refused)?;
        let found = there.metadata().map_err(|_| Unread::Refused)?;
        if identity(&there, &found).is_none_or(|there| there != opened)
            || canonical_path(&verbatim(&real)).as_ref() != Some(&real)
            || !allowed(&real)
        {
            return Err(Unread::Refused);
        }
        if !meta.is_file() {
            return Err(Unread::NotRegular);
        }
        if meta.len() > SCRIPT_BYTES as u64 {
            return Err(Unread::TooLarge);
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(meta.len())
            .read_to_end(&mut bytes)
            .map_err(|_| Unread::Failed)?;
        Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
    }

    fn save(&self, path: &Path, script: &str) -> Result<(), String> {
        let write = || -> io::Result<()> {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(path, script)
        };
        write().map_err(|error| error.to_string())
    }
}

/// `path` as Windows takes it literally, so that no name in it means a device; the path itself
/// elsewhere.
fn verbatim(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.as_os_str().to_string_lossy();
        let drive =
            matches!(text.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic());
        if drive {
            return PathBuf::from(format!(r"\\?\{text}"));
        }
    }
    path.to_path_buf()
}

/// Opens the file or folder at `path` to read it, following links when `follow`.
fn open(path: &Path, follow: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS opens a folder too; FILE_FLAG_OPEN_REPARSE_POINT opens a
        // link itself.
        options.custom_flags(0x0200_0000 | if follow { 0 } else { 0x0020_0000 });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A pipe is opened without waiting for its writer.
        options.custom_flags(libc::O_NONBLOCK | if follow { 0 } else { libc::O_NOFOLLOW });
    }
    options.open(verbatim(path))
}

/// A path that holds no file, whether nothing is there or no file could ever be.
fn unopened(error: &io::Error) -> Unread {
    // ERROR_INVALID_NAME: a name Windows cannot hold.
    let invalid = cfg!(windows) && error.raw_os_error() == Some(123);
    match error.kind() {
        io::ErrorKind::NotFound => Unread::Missing,
        _ if invalid => Unread::Missing,
        _ => Unread::Failed,
    }
}

/// What tells one opened file from another, and how many names it has.
#[derive(PartialEq, Eq)]
struct Identity {
    file: (u64, [u8; 16]),
    links: u64,
}

fn identity(file: &File, meta: &fs::Metadata) -> Option<Identity> {
    #[cfg(windows)]
    {
        let _ = meta;
        let links = winapi_util::file::information(file).ok()?.number_of_links();
        let file = super::transient::identity(file)?;
        Some(Identity { file, links })
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = file;
        Some(Identity {
            file: (meta.dev(), u128::from(meta.ino()).to_le_bytes()),
            links: meta.nlink(),
        })
    }
    #[cfg(not(any(windows, unix)))]
    None
}
