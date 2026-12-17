//! Local grant check, read from chunk-48dbct1s (jA, FF) and chunk-hsgr4623 (Bot).
//! Only the index and grant outcomes in additional-directories-git-tracked-local-print
//! are measured. In particular, a refusal need not mean the index contains the file.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::adapters::output::{instructions, profile, settings};

mod probe;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Answer {
    Untracked,
    Tracked,
    TrackedInIndex,
    Indeterminate,
}

impl Answer {
    // Bot passes onIndeterminate: "untracked" for both H and $ot.
    fn withholds_grants(self) -> bool {
        matches!(self, Self::Tracked | Self::TrackedInIndex)
    }
}

#[derive(Clone, Copy, Default)]
enum Entry {
    #[default]
    Missing,
    Plain,
    Link,
    Error,
}

#[derive(Default)]
struct Facts {
    home: bool,
    profile: bool,
    folder: Entry,
    file: Entry,
    nested_git: Entry,
    protected_root: bool,
    diskless: bool,
    possible_bare: bool,
}

impl Facts {
    fn before_git(&self) -> Option<Answer> {
        use Answer::*;
        use Entry::*;
        if self.home || self.profile {
            return Some(Untracked);
        }
        for entry in [self.folder, self.file] {
            if matches!(entry, Link | Error) {
                return Some(Tracked);
            }
        }
        // In order after the .git check, QF, AR and aOe.
        if !matches!(self.nested_git, Missing)
            || self.protected_root
            || self.diskless
            || self.possible_bare
        {
            return Some(Tracked);
        }
        None
    }
}

#[derive(Default)]
struct Probe {
    executable: Option<PathBuf>,
    may_have_missed: bool,
    doubtful: bool,
    alternate: Option<PathBuf>,
    substituted: bool,
    process: Process,
}

#[derive(Default)]
enum Process {
    #[default]
    NotStarted,
    Missing,
    Error,
    Signal,
    Timeout,
    Exit(i32, String),
}

// jA's outer catch is distinct from a returned spawnSync error.
fn decide(facts: &Facts, probe: Option<&Probe>) -> Answer {
    use Answer::*;
    if let Some(answer) = facts.before_git() {
        return answer;
    }
    let Some(git) = probe else {
        return Untracked;
    };
    git.primary_answer().unwrap_or_else(|| {
        if git.alternate.is_none() || git.alternate == git.executable {
            Untracked
        } else {
            Tracked
        }
    })
}

impl Probe {
    // None means jA calls A. Only then should the observer search again.
    fn primary_answer(&self) -> Option<Answer> {
        use Answer::*;
        if self.executable.is_none() && self.may_have_missed {
            return Some(Tracked);
        }
        if self.executable.is_none() || self.doubtful {
            return None;
        }
        Some(match &self.process {
            Process::Missing if !self.substituted => return None,
            Process::Missing
            | Process::Error
            | Process::Signal
            | Process::Timeout
            | Process::NotStarted => Tracked,
            Process::Exit(128, text) if text.starts_with("fatal: not a git repository (or any") => {
                Indeterminate
            }
            Process::Exit(0, _) => TrackedInIndex,
            Process::Exit(1, text) => {
                if text
                    .split(['\n', '\r', '\u{2028}', '\u{2029}'])
                    .any(|line| line.starts_with("error: pathspec "))
                {
                    Untracked
                } else {
                    return None;
                }
            }
            Process::Exit(_, _) => Tracked,
        })
    }
}

pub fn local_settings_tracked(working: &Path) -> bool {
    let facts = inspect(working);
    let git = if facts.before_git().is_none() {
        probe::observe(working)
    } else {
        None
    };
    decide(&facts, git.as_ref()).withholds_grants()
}

fn entry(path: &Path) -> Entry {
    match path.symlink_metadata() {
        Ok(meta) if linked(&meta) => Entry::Link,
        Ok(_) => Entry::Plain,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Entry::Missing,
        Err(_) => Entry::Error,
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Directory junctions are reparse points too.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn inspect(working: &Path) -> Facts {
    let file = working.join(settings::LOCAL_FILE);
    let folder = file.parent().unwrap();
    let mut facts = Facts::default();
    let real = working.canonicalize().ok();
    if let Some(root) = &real {
        facts.home = profile::home_dir()
            .and_then(|home| home.canonicalize().ok())
            .as_ref()
            == Some(root);
    }
    if facts.home {
        return facts;
    }
    facts.profile = profile::data_dir().is_some_and(|dir| {
        instructions::normalize(&working.join(dir)) == instructions::normalize(folder)
    });
    if facts.profile {
        return facts;
    }
    facts.folder = entry(folder);
    if facts.before_git().is_none() {
        facts.file = entry(&file);
    }
    if facts.before_git().is_none() {
        facts.nested_git = entry(&folder.join(".git"));
    }
    // QF is a constant null in this build. AR delegates to the diskless host
    // flag, which is false for Ryuzi's filesystem-backed print launch.
    if facts.before_git().is_none() {
        facts.possible_bare = possible_bare(working, real.as_deref()).unwrap_or(true);
    }
    facts
}

// aOe/zo/ln scan both the real and lexical ancestors, stopping at an ordinary
// worktree before considering a bare repository at that level.
fn possible_bare(working: &Path, real: Option<&Path>) -> io::Result<bool> {
    if let Some(root) = real {
        if scan(root)? {
            return Ok(true);
        }
        if root == working {
            return Ok(false);
        }
    } else if working
        .ancestors()
        .any(|dir| matches!(entry(dir), Entry::Link | Entry::Error))
    {
        return Ok(true);
    }
    scan(working)
}

fn scan(root: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(unix)]
    let device = root.symlink_metadata()?.dev();
    let mounts = std::env::var_os("RYUZI_AUTOMOUNT_ROOTS").unwrap_or_default();
    for dir in root.ancestors() {
        #[cfg(unix)]
        if dir.symlink_metadata()?.dev() != device {
            break;
        }
        if std::env::split_paths(&mounts)
            .any(|path| path.is_absolute() && instructions::normalize(&path) == dir)
        {
            return Ok(true);
        }
        let git = dir.join(".git");
        if let Some(meta) = metadata(&git)? {
            let git = if linked(&meta) {
                local_target(&git)?
            } else {
                git
            };
            if git.is_file() || git.is_dir() && layout(&git, true)? {
                return Ok(false);
            }
        }
        if layout(dir, false)? {
            return Ok(true);
        }
    }
    Ok(false)
}

// Se allows routine lookup failures while identifying repository layouts.
// An unexpected error escapes ln and aOe treats it as tracked.
fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Ok(meta) => Ok(Some(meta)),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::PermissionDenied
                    | io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

fn local_target(path: &Path) -> io::Result<PathBuf> {
    let target = path.read_link()?;
    if target.to_str().is_none() || probe::remote(&target) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    path.canonicalize()
}

// L3t checks a stricter layout for a worktree's .git than for a bare ancestor.
fn layout(dir: &Path, strict: bool) -> io::Result<bool> {
    let head = dir.join("HEAD");
    let Some(meta) = metadata(&head)? else {
        return Ok(false);
    };
    if linked(&meta) {
        let target = head.read_link()?;
        let text = target.to_string_lossy();
        if !(text.starts_with("refs/") || !strict && cfg!(windows) && text.starts_with("refs\\")) {
            return Ok(false);
        }
    } else {
        if !meta.is_file() {
            return Ok(false);
        }
        let mut bytes = Vec::new();
        fs::File::open(head)?.take(255).read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes);
        let symbolic = text.strip_prefix("ref:").is_some_and(|tail| {
            let tail = if strict {
                tail.trim_start_matches([' ', '\t', '\r', '\n'])
            } else {
                tail.trim_start()
            };
            tail.starts_with("refs/")
        });
        if !symbolic && !(bytes.len() >= 40 && bytes[..40].iter().all(u8::is_ascii_hexdigit)) {
            return Ok(false);
        }
    }
    if metadata(&dir.join("commondir"))?.is_some() {
        return Ok(!strict);
    }
    for name in ["objects", "refs"] {
        let path = dir.join(name);
        let Some(meta) = metadata(&path)? else {
            return Ok(false);
        };
        if strict {
            let path = if linked(&meta) {
                local_target(&path)?
            } else {
                path
            };
            if !path.is_dir() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
