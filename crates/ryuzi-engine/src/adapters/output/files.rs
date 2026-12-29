//! The Workspace's files as the @ list offers them (fixtures/discovery/file-mention.json,
//! mention-list-80x24.json, mention-list-git-commits-120x40.json,
//! git-subfolder-and-worktree-120x40.json): the launch folder's own entries as the file system
//! lists them, and an index of paths for a query. In a git repository with git on PATH the
//! index is git's tracked files and its untracked files that are not ignored; otherwise a walk
//! of the Workspace, hidden files included and version-control folders left out.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR, MAIN_SEPARATOR_STR};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use super::instructions::normalize;
use crate::application::tools::{numbered, past_the_end};
use crate::domain::context::{self, Attachment, Count, Mentioned, Reading};
use crate::domain::isolation::Place;
use crate::domain::mention;

/// The most entries the bare @ reads, and the most files a walk collects.
const TOP_LEVEL_MOST: usize = 100;
const WALK_MOST: usize = 100_000;
/// The most links in a row that a path is followed through, more than Windows itself follows.
const LINKS: usize = 64;
/// Folders of version-control systems, never walked.
const VERSION_CONTROL: [&str; 6] = [".git", ".svn", ".hg", ".bzr", ".jj", ".sl"];

/// Publishes a complete staging file in the same directory without replacing a destination.
pub fn publish_new(stage: &Path, destination: &Path) -> std::io::Result<()> {
    publish_new_with(stage, destination, |from, to| fs::hard_link(from, to))
}

fn publish_new_with(
    stage: &Path,
    destination: &Path,
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::ErrorKind;

    match link(stage, destination) {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::Unsupported | ErrorKind::InvalidInput
            ) || cfg!(windows) && error.raw_os_error() == Some(1) =>
        {
            publish_without_link(stage, destination)
        }
        result => result,
    }
}

#[cfg(windows)]
fn publish_without_link(stage: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
    }

    // Both paths are on the same volume. A zero flag set disallows replacing the destination.
    let wide = |path: &Path| {
        let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
        if name.contains(&0) {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
        }
        name.push(0);
        Ok(name)
    };
    let from = wide(&stage.canonicalize()?)?;
    // Resolve the directory while keeping the destination itself subject to no replacement.
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = destination
        .file_name()
        .ok_or(std::io::ErrorKind::InvalidInput)?;
    let to = wide(&parent.canonicalize()?.join(name))?;
    // The nul-terminated buffers are valid for the duration of the call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn publish_without_link(stage: &Path, destination: &Path) -> std::io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, stage, CWD, destination, RenameFlags::NOREPLACE)?;
    Ok(())
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
)))]
fn publish_without_link(_: &Path, _: &Path) -> std::io::Result<()> {
    // Without a no-replace rename, copying to the final path can expose a partial file.
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
))]
#[test]
fn publish_new_on_a_volume_without_hard_links_never_replaces_existing_files() {
    use crate::adapters::output::profile::tests::Scratch;
    use std::io::ErrorKind;

    for kind in [ErrorKind::Unsupported, ErrorKind::InvalidInput] {
        let root = Scratch::new("publish-new");
        let stage = root.0.join("staged");
        let destination = root.0.join("destination");
        let no_links = |_: &Path, _: &Path| Err(kind.into());
        fs::write(&stage, b"complete content").unwrap();
        publish_new_with(&stage, &destination, no_links).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"complete content");
        fs::write(&stage, b"other content").unwrap();
        assert_eq!(
            publish_new_with(&stage, &destination, no_links)
                .unwrap_err()
                .kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&destination).unwrap(), b"complete content");
    }
}

/// The launch folder's entries in the order the file system returns them, a folder with a
/// trailing separator.
pub fn top_level(workspace: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(workspace) else {
        return Vec::new();
    };
    entries
        .flatten()
        .take(TOP_LEVEL_MOST)
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                true => format!("{name}{MAIN_SEPARATOR}"),
                false => name,
            }
        })
        .collect()
}

/// The root of the repository that holds `folder`: the nearest folder at or above it with a
/// `.git` folder or a `.git` file (a linked worktree's or a submodule's).
pub fn repository_root(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// The git directory that all checkouts of the repository around `folder` share, its links followed.
/// A folder can name any repository for its own, so a linked worktree's `.git` file counts for one
/// that knows the worktree at that place, and else stands for itself.
pub fn common_directory(folder: &Path) -> Option<PathBuf> {
    let root = repository_root(folder)?;
    let entry = fs::canonicalize(root.join(".git")).ok()?;
    if entry.is_dir() {
        return Some(entry);
    }
    let named = |file: PathBuf| {
        let text = fs::read_to_string(&file).ok()?;
        let path = text.strip_prefix("gitdir:").unwrap_or(&text).trim();
        fs::canonicalize(file.parent()?.join(path)).ok()
    };
    let shared = || {
        let own = named(root.join(".git"))?;
        let common = named(own.join("commondir"))?;
        let registered = own.parent() == Some(&common.join("worktrees"))
            && named(own.join("gitdir")).as_ref() == Some(&entry);
        registered.then_some(common)
    };
    Some(shared().unwrap_or(entry))
}

/// Where `path` lies among git checkouts: with its links followed as far as it exists, and the
/// nearest folder at or above it that is a checkout's root. A linked worktree's `.git` file
/// leads to a git directory that names the common one; a submodule's does not, so its files
/// belong to the checkout around it.
pub fn place(path: &Path) -> Place {
    let path = followed(path);
    let checkout = path.ancestors().find_map(|root| {
        let entry = root.join(".git");
        if entry.is_dir() {
            return Some((root.to_path_buf(), false));
        }
        let file = fs::read_to_string(entry).ok()?;
        let directory = root.join(file.strip_prefix("gitdir:")?.trim());
        (directory.join("commondir").is_file()).then(|| (root.to_path_buf(), true))
    });
    let (root, linked) = checkout.map_or((None, false), |(root, linked)| (Some(root), linked));
    Place { path, root, linked }
}

/// `path` with its links followed as far as it exists, and those that lead nowhere yet too: a
/// write to such a link makes the file it names, not one beside the link.
pub fn followed(path: &Path) -> PathBuf {
    let mut path = path.to_path_buf();
    for _ in 0..LINKS {
        let existing =
            (path.ancestors()).find_map(|at| Some((at, super::tools::canonical_path(at)?)));
        let Some((at, real)) = existing else {
            return path;
        };
        let rest = path.strip_prefix(at).unwrap_or(Path::new(""));
        let mut below = rest.components();
        let Some(missing) = below.next() else {
            return real;
        };
        match fs::read_link(real.join(missing)) {
            Ok(target) => path = real.join(target).join(below.as_path()),
            Err(_) => return real.join(rest),
        }
    }
    path
}

/// The `.ryuzi/<name>` folders of `workspace` and of each folder above it up to the repository
/// root, nearest first (ADR 0005); only the Workspace's own outside a repository.
pub fn project_folders(workspace: &Path, name: &str) -> Vec<PathBuf> {
    let root = repository_root(workspace);
    let mut folders = Vec::new();
    for folder in workspace.ancestors() {
        folders.push(folder.join(".ryuzi").join(name));
        if root.as_deref().is_none_or(|root| root == folder) {
            break;
        }
    }
    folders
}

/// Agent folders follow links except those back to an ancestor. Each path can name an agent.
pub fn markdown_files(folder: &Path) -> Vec<(Vec<String>, PathBuf)> {
    agent_markdown(folder, WALK_MOST)
}

fn agent_markdown(folder: &Path, limit: usize) -> Vec<(Vec<String>, PathBuf)> {
    MarkdownScan::Agents { remaining: limit }.collect(folder, usize::MAX)
}

/// Command files up to `depth` directories below `folder`.
pub(super) fn markdown_to_depth(folder: &Path, depth: usize) -> Vec<(Vec<String>, PathBuf)> {
    MarkdownScan::Commands {
        files: HashSet::new(),
    }
    .collect(folder, depth)
}

/// Choose the same path for each physical command before filtering by its invocation name.
/// Otherwise a hidden alias could still run when the composer validates a selection.
pub(super) fn matching_markdown(
    folder: &Path,
    depth: usize,
    name: Option<&str>,
) -> Vec<(Vec<String>, PathBuf)> {
    let mut found = markdown_to_depth(folder, depth);
    if let Some(name) = name {
        found.retain(|(parts, _)| parts.join(":") == name);
    }
    found
}

enum MarkdownScan {
    Agents { remaining: usize },
    Commands { files: HashSet<(u64, u64)> },
}

impl MarkdownScan {
    fn collect(mut self, folder: &Path, depth: usize) -> Vec<(Vec<String>, PathBuf)> {
        let mut found = Vec::new();
        if self
            .walk(
                folder,
                depth,
                &mut Vec::new(),
                &mut HashMap::new(),
                &mut found,
            )
            .is_none()
        {
            // An incomplete agent root would depend on filesystem enumeration order.
            found.clear();
        }
        found
    }

    /// Keep the greatest remaining depth for each command folder. A shorter path may
    /// reach new descendants, but sibling aliases cannot multiply the same work.
    fn walk(
        &mut self,
        folder: &Path,
        depth: usize,
        parts: &mut Vec<String>,
        folders: &mut HashMap<PathBuf, usize>,
        found: &mut Vec<(Vec<String>, PathBuf)>,
    ) -> Option<()> {
        let Ok(real) = fs::canonicalize(folder) else {
            return Some(());
        };
        if folders.get(&real).is_some_and(|seen| *seen >= depth) {
            return Some(());
        }
        let Ok(entries) = fs::read_dir(folder) else {
            return Some(());
        };
        folders.insert(real.clone(), depth);
        let mut candidates = Vec::new();
        for entry in entries {
            if let Self::Agents { remaining } = self {
                *remaining = remaining.checked_sub(1)?;
            }
            let Ok(entry) = entry else { continue };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let directory = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
            let name = entry.file_name();
            if (directory && depth > 0) || (!directory && name.as_encoded_bytes().ends_with(b".md"))
            {
                candidates.push((name, directory));
            }
        }
        if matches!(self, Self::Commands { .. }) {
            candidates.sort_unstable();
        }
        for (name, directory) in candidates {
            let path = folder.join(&name);
            let name = name.to_string_lossy();
            if directory {
                parts.push(name.into_owned());
                self.walk(&path, depth - 1, parts, folders, found)?;
                parts.pop();
            } else if let Some(stem) = name.strip_suffix(".md") {
                if let Self::Commands { files } = self {
                    if file_identity(&path).is_some_and(|id| !files.insert(id)) {
                        continue;
                    }
                }
                let mut named = parts.clone();
                named.push(stem.to_owned());
                found.push((named, path));
            }
        }
        if matches!(self, Self::Agents { .. }) {
            folders.remove(&real);
        }
        Some(())
    }
}

/// Compare file identities without reading prompt bodies or keeping handles open.
#[cfg(windows)]
pub(super) fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new().access_mode(0).open(path).ok()?;
    let info = winapi_util::file::information(&file).ok()?;
    (info.file_index() != 0).then(|| (info.volume_serial_number(), info.file_index()))
}

#[cfg(unix)]
pub(super) fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let info = fs::metadata(path).ok()?;
    Some((info.dev(), info.ino()))
}

#[cfg(not(any(windows, unix)))]
pub(super) fn file_identity(_: &Path) -> Option<(u64, u64)> {
    None
}

/// The index a query searches: the Workspace's paths, and the absolute paths of the `config`
/// files Ryuzi reads its commands and agents from, with the folders above each up to the drive
/// root (static reading of the comparator's file index, fixtures/discovery/
/// agent-mentions-120x40.json).
pub fn index(workspace: &Path, config: &[PathBuf]) -> mention::Index {
    let config: Vec<String> = config
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let paths = match git_paths(workspace) {
        Some((tracked, untracked)) if untracked.is_empty() => {
            let held = [tracked.as_slice(), &config].concat();
            [mention::folders(&held, MAIN_SEPARATOR), tracked, config].concat()
        }
        Some((tracked, untracked)) => {
            let held = [tracked.as_slice(), &config].concat();
            let untracked_folders = mention::folders(&untracked, MAIN_SEPARATOR);
            let folders = mention::folders(&held, MAIN_SEPARATOR);
            [tracked, config, folders, untracked, untracked_folders].concat()
        }
        None => {
            let files = walk(workspace);
            let held = [files.as_slice(), &config].concat();
            [mention::folders(&held, MAIN_SEPARATOR), files, config].concat()
        }
    };
    mention::Index::new(paths)
}

/// Git's tracked paths and its untracked ones that are not ignored, relative to `workspace` with
/// the platform's separators unless it is the repository root, where they keep git's '/'. In
/// the index, with untracked files, tracked files and their folders come first, then the
/// untracked ones and theirs; otherwise the folders lead.
fn git_paths(workspace: &Path) -> Option<(Vec<String>, Vec<String>)> {
    let root = repository_root(workspace)?;
    let git = find_on_path("git.exe")?;
    let list = |args: &[&str]| -> Option<Vec<String>> {
        let output = Command::new(&git)
            .args(["-c", "core.quotepath=false", "ls-files"])
            .args(args)
            .current_dir(&root)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        Some(
            text.lines()
                .filter(|line| !line.is_empty())
                .map(|line| relative(&root, workspace, line))
                .collect(),
        )
    };
    let tracked = list(&["--recurse-submodules"])?;
    let untracked = list(&["--others", "--exclude-standard"]).unwrap_or_default();
    Some((tracked, untracked))
}

/// A path git printed relative to `root`, as the launch folder `workspace` sees it.
fn relative(root: &Path, workspace: &Path, path: &str) -> String {
    if root == workspace {
        return path.to_owned();
    }
    let joined = root.join(path.replace('/', "\\"));
    let target: Vec<Component> = joined.components().collect();
    let from: Vec<Component> = workspace.components().collect();
    let shared = target.iter().zip(&from).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); from.len() - shared];
    parts.extend(
        target[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join(MAIN_SEPARATOR_STR)
}

/// The files below `workspace`, relative to it, hidden ones included and version-control
/// folders left out.
fn walk(workspace: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let Ok(entries) = fs::read_dir(workspace.join(&relative)) else {
            continue;
        };
        let mut folders = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let path = relative.join(&name);
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if !VERSION_CONTROL.iter().any(|vcs| OsStr::new(vcs) == name) {
                        folders.push(path);
                    }
                }
                Ok(_) => files.push(path.to_string_lossy().into_owned()),
                Err(_) => {}
            }
            if files.len() >= WALK_MOST {
                return files;
            }
        }
        pending.extend(folders.into_iter().rev());
    }
    files
}

/// The file `program` in the first PATH folder that holds it.
pub fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|folder| folder.join(program))
        .find(|candidate| candidate.is_file())
}

/// The most bytes a mentioned file may have to be attached: what the Read tool reads at once
/// (fixtures/context/file-mentions-print.json, the oversized case; the limit by static reading).
const ATTACH_MOST: u64 = 262_144;
/// Extensions of files that are not text, which a mention does not attach (the comparator's list
/// holds .bin, by static reading; the others are Ryuzi's, not measured).
const BINARY: [&str; 40] = [
    "bin", "exe", "dll", "so", "dylib", "o", "a", "lib", "obj", "class", "jar", "wasm", "pyc",
    "zip", "gz", "tgz", "tar", "7z", "rar", "bz2", "xz", "zst", "iso", "dmg", "png", "jpg", "jpeg",
    "gif", "bmp", "ico", "webp", "tiff", "mp3", "mp4", "wav", "mov", "ttf", "woff", "woff2",
    "sqlite",
];

/// What the mentions of `prompt` attach, resolved against `working`: each mention's file, as the
/// Read tool returns it or the lines the mention names; each folder, as its sorted entry names;
/// the notices for files too large to attach; and the shell's row for each, which names the path
/// as typed, a folder with a separator after it (fixtures/discovery/mention-submit-120x40.json,
/// mention-breadth-120x40.json and mention-file-kinds-120x40.json). A file that two mentions
/// spell differently, or name with other lines, is attached for each (measured in print mode
/// 2026-12-14; ticket 30). A missing path and a file that is not text are left out without
/// notice or row; a path outside `working` is attached like any other (ADR 0026).
pub fn attachments(prompt: &str, working: &Path) -> Mentioned {
    attachments_unless(prompt, working, &|_, _| false)
}

/// The files a run's earlier prompts attached whole, each with the time it was last modified
/// then. A later prompt's mention of one that has not changed since attaches nothing, with or
/// without lines; a file attached only by its lines, and a folder, are attached again (measured
/// in print mode with two stream-json user records 2026-12-14; ticket 30).
#[derive(Default)]
pub struct Seen(RefCell<HashMap<PathBuf, Option<SystemTime>>>);

impl Seen {
    /// [`attachments`] without the files attached whole before and unchanged since.
    pub fn attachments(&self, prompt: &str, working: &Path) -> Mentioned {
        let modified = |metadata: &fs::Metadata| metadata.modified().ok();
        let mentioned = attachments_unless(prompt, working, &|path, metadata| {
            self.0.borrow().get(path) == Some(&modified(metadata))
        });
        for file in &mentioned.attached {
            if file.reading == Reading::Whole {
                let metadata = fs::metadata(&file.path).ok();
                self.0
                    .borrow_mut()
                    .insert(file.path.clone(), metadata.as_ref().and_then(modified));
            }
        }
        mentioned
    }
}

/// [`attachments`] without the files that `skip` names by path and metadata.
fn attachments_unless(
    prompt: &str,
    working: &Path,
    skip: &dyn Fn(&Path, &fs::Metadata) -> bool,
) -> Mentioned {
    let mut mentioned = Mentioned::default();
    for mention in context::mentions(prompt) {
        let path = normalize(&working.join(&mention.path));
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            let Ok(entries) = fs::read_dir(&path) else {
                continue;
            };
            let mut names: Vec<String> = entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            let separator = match mention.path.ends_with(['/', '\\']) {
                true => String::new(),
                false => MAIN_SEPARATOR.to_string(),
            };
            mentioned
                .rows
                .push(format!("Listed directory {}{separator}", mention.path));
            mentioned.attached.push(Attachment {
                path,
                reading: Reading::Folder,
                numbered: names.join("\n"),
            });
            continue;
        }
        if skip(&path, &metadata) {
            continue;
        }
        let binary = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| BINARY.contains(&extension.to_lowercase().as_str()));
        if binary {
            continue;
        }
        if metadata.len() > ATTACH_MOST {
            mentioned
                .notices
                .push(context::oversized_notice(&path, metadata.len()));
            mentioned.rows.push(format!(
                "Referenced {} (not read: too large, {})",
                mention.path,
                context::size_text(metadata.len())
            ));
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        // The row counts the file's lines read, without the empty one after a final line end.
        let (reading, numbered, count) = match mention.lines {
            // The comparator's Read starts at the first line named and takes the lines up to the
            // last, or all of them when either number is 0; its input names the two only for a
            // limit above 0, and a limit below 1 reads no line (measured 2026-12-14; ticket 30).
            // The row leaves out a last, empty line at the file's end (static reading).
            Some((first, last)) => {
                let limit = (first != 0.0 && last != 0.0).then_some(last - first + 1.0);
                let total = text.split('\n').count();
                let start = first.max(1.0);
                let end = match limit {
                    None => total as f64,
                    Some(limit) if limit > 0.0 => (start - 1.0 + limit).min(total as f64),
                    Some(_) => 0.0,
                };
                let reading = match limit {
                    Some(limit) if limit > 0.0 => Reading::Lines {
                        offset: Count(first),
                        limit: Count(limit),
                    },
                    _ => Reading::Whole,
                };
                if end >= start {
                    let read = end as usize + 1 - start as usize;
                    let open = read > 1 && end as usize == total && text.ends_with('\n');
                    (
                        reading,
                        numbered(&text, Some(start as u64), limit.map(|limit| limit as u64)),
                        read - usize::from(open),
                    )
                } else {
                    (reading, past_the_end(Count(start), total), 0)
                }
            }
            None => (
                Reading::Whole,
                numbered(&text, None, None),
                text.lines().count().max(1),
            ),
        };
        let unit = if count == 1 { "line" } else { "lines" };
        mentioned
            .rows
            .push(format!("Read {} ({count} {unit})", mention.path));
        mentioned.attached.push(Attachment {
            path,
            reading,
            numbered,
        });
    }
    mentioned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn mentions_attach_files_lines_and_folders_with_their_rows() {
        let scratch = super::super::profile::tests::Scratch::new("mention-attachments");
        let working = scratch.0.join("ws");
        fs::create_dir_all(working.join(r"src\app")).unwrap();
        fs::write(working.join(r"src\lib.rs"), "pub fn probe() {}\n").unwrap();
        let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
        fs::write(working.join("notes.txt"), notes).unwrap();
        fs::write(working.join("my notes.txt"), "one\ntwo\n").unwrap();
        fs::write(working.join("empty.txt"), "").unwrap();
        fs::write(working.join("blob.bin"), "text in a binary name").unwrap();
        fs::write(working.join("big.txt"), "x".repeat(300_000)).unwrap();
        // The quoted path comes first, a mention written twice counts once, and the same file
        // spelled another way is attached again (measured in print mode 2026-12-14; ticket 30).
        let mentioned = attachments(
            "@src\\ @notes.txt#L2-4, @\"my notes.txt\" @empty.txt @blob.bin @big.txt @nosuch \
             @notes.txt#L2-4 @.\\empty.txt",
            &working,
        );
        assert_eq!(
            mentioned.rows,
            [
                "Read my notes.txt (2 lines)",
                "Listed directory src\\",
                "Read notes.txt (3 lines)",
                "Read empty.txt (1 line)",
                "Referenced big.txt (not read: too large, 293KB)",
                "Read .\\empty.txt (1 line)",
            ]
        );
        let attached: Vec<(PathBuf, Reading, &str)> = mentioned
            .attached
            .iter()
            .map(|file| (file.path.clone(), file.reading, file.numbered.as_str()))
            .collect();
        assert_eq!(
            attached,
            [
                (
                    working.join("my notes.txt"),
                    Reading::Whole,
                    "1\tone\n2\ttwo\n3\t"
                ),
                (working.join("src"), Reading::Folder, "app\nlib.rs"),
                (
                    working.join("notes.txt"),
                    Reading::Lines {
                        offset: 2.into(),
                        limit: 3.into()
                    },
                    "2\tnote line 2\n3\tnote line 3\n4\tnote line 4"
                ),
                (
                    working.join("empty.txt"),
                    Reading::Whole,
                    crate::application::tools::numbered("", None, None).as_str()
                ),
                (
                    working.join("empty.txt"),
                    Reading::Whole,
                    crate::application::tools::numbered("", None, None).as_str()
                ),
            ]
        );
        assert_eq!(mentioned.notices.len(), 1);
        assert!(mentioned.notices[0].contains("(293KB)"));
    }

    /// What the comparator reads for each line range (the comment of 2026-12-14 under ticket 30):
    /// the rest of the Read input after the path, the result and the row's count.
    #[test]
    fn a_mention_reads_the_lines_the_comparator_reads_for_each_range() {
        let scratch = super::super::profile::tests::Scratch::new("mention-line-ranges");
        let working = scratch.0.join("ws");
        fs::create_dir_all(&working).unwrap();
        let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
        fs::write(working.join("notes.txt"), notes).unwrap();
        let read = |suffix: &str| {
            let mut mentioned = attachments(&format!("@notes.txt{suffix}"), &working);
            let file = mentioned.attached.remove(0);
            let call = file.call();
            let input = call.split_once("notes.txt\"").unwrap().1;
            let input = input.split_once('\n').unwrap().0.to_owned();
            let row = mentioned.rows.remove(0);
            let count = row.strip_prefix("Read notes.txt ").unwrap().to_owned();
            (input, file.numbered, count)
        };
        let from = |first: usize| -> String {
            let lines: Vec<String> = (first..=6).map(|n| format!("{n}\tnote line {n}")).collect();
            format!("{}\n7\t", lines.join("\n"))
        };
        let short = |offset: &str| {
            format!(
                "<system-reminder>Warning: the file exists but is shorter than the provided \
                 offset ({offset}). The file has 7 lines.</system-reminder>"
            )
        };
        let digits = "9".repeat(400);
        let cases = [
            // A first line of 0 gives no limit, and the whole file is read.
            ("#L0-18446744073709551615", "}", from(1), "(6 lines)"),
            ("#L0", "}", from(1), "(6 lines)"),
            // A last line before the first gives a limit below 1: no line is read, and the
            // input names neither number.
            ("#L5-2", "}", short("5"), "(0 lines)"),
            ("#L5-4", "}", short("5"), "(0 lines)"),
            // A last line of 0 gives no limit either: the file is read from the first line on.
            ("#L5-0", "}", from(5), "(2 lines)"),
            (
                "#L3-3",
                r#","offset":3,"limit":1}"#,
                "3\tnote line 3".to_owned(),
                "(1 line)",
            ),
            // A last line beyond the end keeps its limit and reads to the end.
            (
                "#L2-100",
                r#","offset":2,"limit":99}"#,
                from(2),
                "(5 lines)",
            ),
            ("#L9", r#","offset":9,"limit":1}"#, short("9"), "(0 lines)"),
            // The numbers are doubles: beyond 2^53 they are rounded, from 1e21 they are written
            // with an exponent, and one too large for a double is infinite and written as null.
            (
                "#L1-18446744073709551615",
                r#","offset":1,"limit":18446744073709552000}"#,
                from(1),
                "(6 lines)",
            ),
            (
                "#L1-999999999999999999999",
                r#","offset":1,"limit":1e+21}"#,
                from(1),
                "(6 lines)",
            ),
            (
                "#L999999999999999999999",
                r#","offset":1e+21,"limit":1}"#,
                short("1e+21"),
                "(0 lines)",
            ),
            (
                "#L123456789012345678901234-123456789012345678901235",
                r#","offset":1.2345678901234569e+23,"limit":1}"#,
                short("1.2345678901234569e+23"),
                "(0 lines)",
            ),
            (
                &format!("#L1-{digits}"),
                r#","offset":1,"limit":null}"#,
                from(1),
                "(6 lines)",
            ),
            (&format!("#L{digits}"), "}", short("Infinity"), "(0 lines)"),
        ];
        for (suffix, input, numbered, count) in cases {
            assert_eq!(
                read(suffix),
                (input.to_owned(), numbered, count.to_owned()),
                "{suffix}"
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn a_subfolder_sees_git_paths_relative_to_it() {
        let root = Path::new(r"D:\o\repo");
        let sub = Path::new(r"D:\o\repo\sub");
        assert_eq!(relative(root, sub, "README.md"), r"..\README.md");
        assert_eq!(relative(root, sub, "sub/deep/leaf.rs"), r"deep\leaf.rs");
        assert_eq!(
            relative(root, sub, "src/app/main.rs"),
            r"..\src\app\main.rs"
        );
        assert_eq!(relative(root, root, "src/app/main.rs"), "src/app/main.rs");
    }

    /// Links `link` to the folder `target` as a junction, which needs no privilege.
    #[cfg(windows)]
    fn junction(link: &Path, target: &Path) {
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J {link:?} {target:?}");
    }

    #[test]
    fn markdown_lookup_and_discovery_keep_distinct_commands_with_the_same_text() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-lookup");
        for sub in ["first", "second"] {
            let folder = scratch.0.join(sub);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("deploy.md"), "Probe command.").unwrap();
        }
        let discovered = markdown_to_depth(&scratch.0, 64);
        assert_eq!(discovered.len(), 2);
        for entry in discovered {
            let target = entry.0.join(":");
            assert_eq!(matching_markdown(&scratch.0, 64, Some(&target)), [entry]);
        }
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn hard_linked_commands_have_only_one_invocable_name() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-hard-links");
        let later = scratch.0.join("second.md");
        let first = scratch.0.join("first.md");
        fs::write(&later, "Probe command.").unwrap();
        fs::hard_link(&later, &first).unwrap();
        let discovered = markdown_to_depth(&scratch.0, 64);
        assert_eq!(discovered, [(vec!["first".to_owned()], first)]);
        assert_eq!(matching_markdown(&scratch.0, 64, Some("first")), discovered);
        assert!(matching_markdown(&scratch.0, 64, Some("second")).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn linked_command_folders_are_visited_once_before_filtering_by_name() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-command-links");
        let commands = scratch.0.join("commands");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&commands).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("linked.md"), "linked").unwrap();
        junction(&commands.join("second"), &elsewhere);
        junction(&commands.join("first"), &elsewhere);

        let discovered = markdown_to_depth(&commands, 64);
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].0, ["first", "linked"]);
        assert_eq!(
            matching_markdown(&commands, 64, Some("first:linked")),
            discovered
        );
        assert!(matching_markdown(&commands, 64, Some("second:linked")).is_empty());
        fs::remove_dir(commands.join("first")).unwrap();
        assert_eq!(markdown_to_depth(&commands, 64)[0].0, ["second", "linked"]);
        assert!(matching_markdown(&commands, 64, Some("first:linked")).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn a_shorter_path_can_reach_commands_below_a_deep_alias() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-depth");
        let commands = scratch.0.join("commands");
        let target = commands.join("target");
        fs::create_dir_all(commands.join("a")).unwrap();
        fs::create_dir_all(target.join("sub")).unwrap();
        fs::write(target.join("direct.md"), "A direct command.").unwrap();
        fs::write(target.join("sub/deep.md"), "A deeper command.").unwrap();
        junction(&commands.join("a").join("alias"), &target);

        let found = markdown_to_depth(&commands, 2);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, ["a", "alias", "direct"]);
        assert_eq!(found[1].0, ["target", "sub", "deep"]);
        assert_eq!(
            matching_markdown(&commands, 2, Some("target:sub:deep")),
            [found[1].clone()]
        );
    }

    #[test]
    fn the_agent_entry_limit_is_independent_of_command_discovery() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-agent-limit");
        fs::write(scratch.0.join("a.md"), "One").unwrap();
        fs::write(scratch.0.join("unrelated.txt"), "Two").unwrap();
        fs::write(scratch.0.join("z.md"), "Three").unwrap();
        assert_eq!(agent_markdown(&scratch.0, 3).len(), 2);
        assert!(agent_markdown(&scratch.0, 2).is_empty());
        assert_eq!(markdown_to_depth(&scratch.0, 2).len(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn markdown_folders_follow_links_but_not_back_into_themselves() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-links");
        let agents = scratch.0.join("agents");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(agents.join("sub")).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(agents.join("top.md"), "top").unwrap();
        fs::write(agents.join("notes.txt"), "not markdown").unwrap();
        fs::write(agents.join("sub").join("deep.md"), "deep").unwrap();
        fs::write(elsewhere.join("linked.md"), "linked").unwrap();
        junction(&agents.join("sub").join("loop"), &agents);
        junction(&agents.join("other"), &elsewhere);
        let mut names: Vec<String> = markdown_files(&agents)
            .into_iter()
            .map(|(parts, _)| parts.join(":"))
            .collect();
        names.sort();
        assert_eq!(names, ["other:linked", "sub:deep", "top"]);
    }

    #[test]
    fn a_submodules_files_belong_to_the_checkout_around_it() {
        let scratch = super::super::profile::tests::Scratch::new("checkout-place");
        let main = scratch.0.join("main");
        let tree = main.join(".ryuzi").join("worktrees").join("w");
        let module = main.join("module");
        for (checkout, directory) in [(&tree, "worktrees/w"), (&module, "modules/module")] {
            fs::create_dir_all(checkout).unwrap();
            fs::create_dir_all(main.join(".git").join(directory)).unwrap();
            let pointer = main.join(".git").join(directory);
            fs::write(
                checkout.join(".git"),
                format!(
                    "gitdir: {}
",
                    pointer.display()
                ),
            )
            .unwrap();
        }
        fs::write(
            main.join(".git/worktrees/w/commondir"),
            "../..
",
        )
        .unwrap();
        let root = canonical(&main);
        // A file that does not exist yet is placed by the folders that do.
        let inside = place(&module.join("new").join("a.txt"));
        assert_eq!(inside.path, root.join("module").join("new").join("a.txt"));
        assert_eq!((inside.root, inside.linked), (Some(root.clone()), false));
        let linked = place(&tree.join("a.txt"));
        let at = root.join(".ryuzi").join("worktrees").join("w");
        assert_eq!((linked.root, linked.linked), (Some(at), true));
        assert!(!place(&scratch.0.join("a.txt")).linked);
    }

    #[test]
    fn a_folder_cannot_claim_to_be_of_a_repository_that_does_not_know_it() {
        let scratch = super::super::profile::tests::Scratch::new("checkout-common");
        let common = scratch.0.join("main").join(".git");
        let tree = scratch.0.join("tree");
        let own = common.join("worktrees").join("tree");
        let forged = tree.join("forged");
        let write = |file: PathBuf, text: String| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        let shares = |folder: &Path| common_directory(folder) == fs::canonicalize(&common).ok();
        for registration in [&own, &forged] {
            write(registration.join("commondir"), common.display().to_string());
            let back = tree.join(".git").display().to_string();
            write(registration.join("gitdir"), back);
        }
        write(tree.join(".git"), format!("gitdir: {}\n", own.display()));
        assert!(shares(&scratch.0.join("main")));
        assert!(shares(&tree) && shares(&forged));
        write(
            own.join("gitdir"),
            scratch.0.join("main/.git").display().to_string(),
        );
        assert!(!shares(&tree));
        write(tree.join(".git"), format!("gitdir: {}\n", forged.display()));
        assert!(!shares(&tree));
        assert_eq!(common_directory(&forged), common_directory(&tree));
        assert_eq!(common_directory(&scratch.0), None);
    }

    /// The fence of a worktree (F12 R54) on real paths: a target that lies in the shared checkout
    /// is closed however it is spelled, also through a link that leads nowhere yet, and one in the
    /// worktree is open.
    #[test]
    #[cfg(windows)]
    fn no_spelling_of_a_path_leaves_the_worktree() {
        use crate::domain::isolation::{closed, fence_of, Closed};
        use std::os::windows::fs::{symlink_dir, symlink_file};
        let scratch = super::super::profile::tests::Scratch::new("checkout-fence");
        let main = scratch.0.join("main");
        let tree = main.join(".ryuzi").join("worktrees").join("w");
        let registration = main.join(".git").join("worktrees").join("w");
        fs::create_dir_all(&registration).unwrap();
        fs::create_dir_all(tree.join("sub")).unwrap();
        fs::create_dir(main.join("src")).unwrap();
        fs::write(registration.join("commondir"), "../..").unwrap();
        let pointer = format!("gitdir: {}", registration.display());
        fs::write(tree.join(".git"), pointer).unwrap();
        junction(&tree.join("out"), &main.join("src"));
        junction(&scratch.0.join("alias"), &main);
        junction(&main.join("back"), &tree);
        symlink_file(main.join("new.txt"), tree.join("file")).unwrap();
        symlink_file(r"..\..\..\new.txt", tree.join("relative")).unwrap();
        symlink_file(tree.join("file"), tree.join("twice")).unwrap();
        symlink_dir(main.join("missing"), tree.join("folder")).unwrap();
        symlink_file(tree.join("later.txt"), tree.join("own")).unwrap();

        let at = place(&tree);
        let (held, checkout) = fence_of(&at).unwrap();
        let judged = |target: &Path| {
            let fence = Some((held.as_path(), checkout.as_path()));
            closed(&at, &place(target), fence, false, false)
        };
        let upper = |path: PathBuf| PathBuf::from(path.to_string_lossy().to_uppercase());
        for target in [
            tree.join(r"sub\..\..\..\..\new.txt"),
            tree.join(r"none\..\..\..\..\new.txt"),
            tree.join(r"none\deep\..\..\..\..\..\none\new.txt"),
            tree.join(r"out\new.txt"),
            tree.join(r"out\none\new.txt"),
            scratch.0.join(r"alias\new.txt"),
            upper(main.join("new.txt")),
            upper(tree.join(r"out\new.txt")),
            main.join(r".ryuzi\worktrees\w2\new.txt"),
            tree.join("file"),
            tree.join("relative"),
            tree.join("twice"),
            tree.join(r"folder\new.txt"),
        ] {
            assert_eq!(judged(&target), Some(Closed::Outside), "{target:?}");
        }
        for target in [
            tree.join("new.txt"),
            upper(tree.join("new.txt")),
            tree.join(r"none\..\new.txt"),
            main.join(r"back\new.txt"),
            tree.join("own"),
        ] {
            assert_eq!(judged(&target), None, "{target:?}");
        }
    }

    fn canonical(path: &Path) -> PathBuf {
        super::super::tools::canonical_path(path).unwrap()
    }
}
