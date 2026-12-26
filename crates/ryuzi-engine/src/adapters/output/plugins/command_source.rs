//! Running the command that installs a plugin and reading the folder it names
//! (`domain::plugin::command_source` holds the rules and the words;
//! fixtures/extensions/plugin-install-options-print.json, command-*).

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use ring::digest::{Context, SHA256};

use super::copying::{Folder, Link};
use super::{within, Refusal};
use crate::adapters::output::git::unattended::{run_capped, Unfinished};
use crate::adapters::output::profile;
use crate::application::retry::Interrupt;
use crate::domain::plugin::command_source::{
    excerpt, holds_the_work, no_folder, printed_path, CommandSource, Ended, NoFolder, Trouble,
    CONTENT, STDOUT_LIMIT,
};

/// The most entries and bytes a produced folder may have.
const MOST_ENTRIES: usize = 20_000;
const MOST_BYTES: u64 = 256 * 1024 * 1024;

/// What an entry's command made.
pub(super) struct Produced {
    /// The plugin's folder, with every link in its path followed.
    pub folder: PathBuf,
    /// What the command said on stderr, if anything.
    pub said: Option<String>,
}

/// Runs the command of `source` in the user's home folder, with nothing to read and nobody to ask,
/// and finds the plugin folder it prints, which may not hold `workspace`
/// (fixtures/extensions/plugin-install-edges-print.json, command-parent* and command-workspace).
pub(super) fn produce(
    source: &CommandSource,
    workspace: &Path,
    stop: &Interrupt,
) -> Result<Produced, Refusal> {
    let limit = Duration::from_secs(source.timeout);
    let ran = run_capped(shell(&source.command), limit, STDOUT_LIMIT, &|| {
        stop.is_set()
    });
    let (ended, stdout, stderr) = match ran {
        Ok(output) => {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            let ended = match output.status.code() {
                Some(code) => Ended::Exited(code),
                None => Ended::Killed(signal(&output.status)),
            };
            (ended, text(&output.stdout), text(&output.stderr))
        }
        Err(Unfinished::Stopped) => return Err(Refusal::Interrupted),
        Err(Unfinished::TimedOut(said)) => (Ended::TimedOut, String::new(), said),
        Err(Unfinished::Overflowed) => (Ended::Overflowed, String::new(), String::new()),
        Err(Unfinished::Failed(error)) => {
            let ended = Ended::NotStarted(error.to_string());
            (ended, String::new(), String::new())
        }
    };
    let printed = printed_path(source, &ended, (&stdout, &stderr), is_absolute, is_network)
        .map_err(Refusal::Command)?;
    let folder = resolved(Path::new(&printed))
        .map_err(|why| Refusal::Command(no_folder(source, &printed, &why)))?;
    let work = local(workspace).ok().flatten();
    if within(workspace, &folder) || work.is_some_and(|work| within(&work, &folder)) {
        let folder = folder.display().to_string();
        return Err(Refusal::Command(holds_the_work(&folder)));
    }
    let said = Some(excerpt(&stderr)).filter(|said| !said.is_empty());
    Ok(Produced { folder, said })
}

/// `command` as the system's shell runs it, in the user's home folder.
fn shell(command: &str) -> Command {
    #[cfg(windows)]
    let mut shell = {
        use std::os::windows::process::CommandExt;
        let program = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
        let mut shell = Command::new(program);
        shell.raw_arg(format!("/d /s /c \"{command}\""));
        shell
    };
    #[cfg(not(windows))]
    let mut shell = {
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", command]);
        shell
    };
    if let Some(home) = profile::home_dir() {
        shell.current_dir(home);
    }
    shell
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    shell
}

/// The name of the signal that ended a command.
#[cfg(unix)]
fn signal(status: &std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match status.signal() {
        Some(libc::SIGHUP) => "SIGHUP".into(),
        Some(libc::SIGINT) => "SIGINT".into(),
        Some(libc::SIGQUIT) => "SIGQUIT".into(),
        Some(libc::SIGABRT) => "SIGABRT".into(),
        Some(libc::SIGKILL) => "SIGKILL".into(),
        Some(libc::SIGSEGV) => "SIGSEGV".into(),
        Some(libc::SIGTERM) => "SIGTERM".into(),
        Some(other) => format!("signal {other}"),
        None => "a signal".into(),
    }
}

#[cfg(not(unix))]
fn signal(_status: &std::process::ExitStatus) -> String {
    "a signal".into()
}

/// Whether `path` starts at a root. On Windows a path from the current drive's root counts, as it
/// does for the comparator's runtime.
fn is_absolute(path: &str) -> bool {
    let slash = |c: Option<char>| matches!(c, Some('/' | '\\'));
    if cfg!(not(windows)) {
        return path.starts_with('/');
    }
    let mut chars = path.chars();
    let first = chars.next();
    slash(first)
        || first.is_some_and(|c| c.is_ascii_alphabetic())
            && chars.next() == Some(':')
            && slash(chars.next())
}

/// Whether `path` starts with two slashes, as the address of another computer does.
pub(super) fn is_network(path: &str) -> bool {
    let mut chars = path.chars();
    let slash = |c: Option<char>| c == Some('/') || cfg!(windows) && c == Some('\\');
    slash(chars.next()) && slash(chars.next())
}

/// `path` with every link in it followed, or `None` when that is on another computer.
pub(super) fn local(path: &Path) -> io::Result<Option<PathBuf>> {
    let real = fs::canonicalize(path)?;
    let shown = real.to_string_lossy().into_owned();
    Ok(match shown.strip_prefix(r"\\?\") {
        Some(rest) if rest.starts_with("UNC\\") => None,
        Some(rest) => Some(PathBuf::from(rest)),
        None => (!is_network(&shown)).then_some(real),
    })
}

/// The plugin folder at `path`, with every link in its path followed.
fn resolved(path: &Path) -> Result<PathBuf, NoFolder> {
    let folder = local(path)
        .map_err(|error| NoFolder::Unresolved(code(&error)))?
        .ok_or(NoFolder::Network)?;
    if fs::metadata(&folder).is_ok_and(|found| !found.is_dir()) {
        return Err(NoFolder::NotFolder);
    }
    let entries = fs::read_dir(&folder).map_err(|error| NoFolder::Unreadable(code(&error)))?;
    let mut names = entries.filter_map(|entry| Some(entry.ok()?.file_name()));
    match names.any(|name| CONTENT.iter().any(|content| *content == name)) {
        true => Ok(folder),
        false => Err(NoFolder::Empty),
    }
}

/// The system's code for `error`, as the comparator's runtime names it.
fn code(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::NotFound => "ENOENT",
        io::ErrorKind::PermissionDenied => "EACCES",
        io::ErrorKind::NotADirectory => "ENOTDIR",
        _ => "unknown error",
    }
}

/// The files and links that the copy of a folder has: each file's path and size, and each link's
/// path and the one it leads by.
#[derive(Default)]
struct Listing {
    files: Vec<(PathBuf, u64)>,
    links: Vec<(PathBuf, PathBuf)>,
    entries: usize,
    bytes: u64,
}

impl Listing {
    fn read(&mut self, copied: &Folder, folder: &Path) -> Result<(), Refusal> {
        for entry in fs::read_dir(folder).map_err(super::refusal)? {
            let entry = entry.map_err(super::refusal)?;
            self.entries += 1;
            if self.entries > MOST_ENTRIES {
                return Err(too_much(format!("has more than {MOST_ENTRIES} entries")));
            }
            if copied.leaves_out(folder, &entry.file_name()) {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type().map_err(super::refusal)?;
            if kind.is_symlink() {
                if let Link::Within(target) = copied.link(&path) {
                    self.links.push((path, target));
                }
            } else if kind.is_dir() {
                self.read(copied, &path)?;
            } else if kind.is_file() {
                let size = entry.metadata().map_err(super::refusal)?.len();
                self.bytes += size;
                if self.bytes > MOST_BYTES {
                    let most = MOST_BYTES / (1024 * 1024);
                    return Err(too_much(format!("is larger than {most} MB")));
                }
                self.files.push((path, size));
            }
        }
        Ok(())
    }
}

fn too_much(what: String) -> Refusal {
    Refusal::Command(Trouble::after(format!(
        "Plugin directory {what}; refusing to install it as a plugin."
    )))
}

/// The first 12 hex digits of a SHA-256 of what the copy of `copied` holds: each file's path, size
/// and bytes, and each link's path and target.
pub(super) fn digest(copied: &Folder) -> Result<String, Refusal> {
    let folder = copied.root();
    let mut listing = Listing::default();
    listing.read(copied, folder)?;
    let spelled = |path: &Path| -> Vec<u16> { path.to_string_lossy().encode_utf16().collect() };
    listing.files.sort_by_cached_key(|(path, _)| spelled(path));
    listing.links.sort_by_cached_key(|(path, _)| spelled(path));
    let relative = |path: &Path| {
        let path = path.strip_prefix(folder).unwrap_or(path).to_string_lossy();
        match cfg!(windows) {
            true => path.replace('\\', "/"),
            false => path.into_owned(),
        }
    };
    let mut hash = Context::new(&SHA256);
    for (path, size) in &listing.files {
        hash.update(format!("f {}\0{size}\0", relative(path)).as_bytes());
        // Of a file that changes meanwhile, as many bytes as it had.
        let mut file = File::open(path).map_err(super::refusal)?.take(*size);
        let mut bytes = vec![0; 64 * 1024];
        let mut left = *size;
        loop {
            let read = file.read(&mut bytes).map_err(super::refusal)?;
            if read == 0 {
                break;
            }
            hash.update(&bytes[..read]);
            left -= read as u64;
        }
        hash.update(&vec![0; left as usize]);
    }
    for (path, target) in &listing.links {
        let target = target.to_string_lossy();
        hash.update(format!("l {}\0{}\0{target}", relative(path), target.len()).as_bytes());
    }
    let hash = hash.finish();
    Ok(hash.as_ref()[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn a_path_is_absolute_or_of_the_network_by_its_start() {
        for path in [r"C:\x", "c:/x", r"\x", "/x"] {
            assert!(is_absolute(path) && !is_network(path), "{path}");
        }
        for path in ["C:", "C:x", "x", ""] {
            assert!(!is_absolute(path), "{path}");
        }
        for path in [r"\\host\share", "//host/share", r"/\host"] {
            assert!(is_absolute(path) && is_network(path), "{path}");
        }
    }

    #[test]
    fn the_digest_names_every_file_but_not_the_repository() {
        let scratch = profile::tests::Scratch::new("command-digest");
        let folder = &scratch.0;
        fs::create_dir_all(folder.join("commands")).unwrap();
        fs::write(folder.join("commands/hello.md"), "Hello.\n").unwrap();
        let digest = |folder: &Path| digest(&Folder::new(folder, folder, folder).unwrap());
        let one = digest(folder).unwrap();
        assert_eq!(one.len(), 12);
        fs::create_dir(folder.join(".git")).unwrap();
        fs::write(folder.join(".git/HEAD"), "x").unwrap();
        assert_eq!(digest(folder).unwrap(), one);
        fs::write(folder.join("commands/empty.md"), "").unwrap();
        assert_ne!(digest(folder).unwrap(), one);
    }
}
