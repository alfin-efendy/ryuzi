//! The Workspace's files as the @ list offers them (fixtures/discovery/file-mention.json,
//! mention-list-80x24.json, mention-list-git-commits-120x40.json,
//! git-subfolder-and-worktree-120x40.json): the launch folder's own entries as the file system
//! lists them, and an index of paths for a query. In a git repository with git on PATH the
//! index is git's tracked files and its untracked files that are not ignored; otherwise a walk
//! of the Workspace, hidden files included and version-control folders left out.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR, MAIN_SEPARATOR_STR};
use std::process::{Command, Stdio};

use super::instructions::normalize;
use crate::application::tools::numbered;
use crate::domain::context::{self, Attachment};
use crate::domain::mention;

/// The most entries the bare @ reads, and the most files a walk collects.
const TOP_LEVEL_MOST: usize = 100;
const WALK_MOST: usize = 100_000;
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

/// The Markdown files in `folder` and the folders below it, each with the names of the folders
/// that lead to it from `folder`. Linked folders are followed, as the comparator lists its
/// command and agent folders (a static reading: ripgrep's `--files --hidden --follow --glob
/// *.md`), except a link back to a folder the walk is already in.
pub fn markdown_files(folder: &Path) -> Vec<(Vec<String>, PathBuf)> {
    markdown_to_depth(folder, usize::MAX)
}

/// The Markdown files up to `depth` directories below `folder`.
pub(super) fn markdown_to_depth(folder: &Path, depth: usize) -> Vec<(Vec<String>, PathBuf)> {
    matching_markdown(folder, depth, None)
}

/// Matches only paths whose names contribute the specified colon-delimited command name.
pub(super) fn matching_markdown(
    folder: &Path,
    depth: usize,
    name: Option<&str>,
) -> Vec<(Vec<String>, PathBuf)> {
    let mut found = Vec::new();
    let mut remaining = WALK_MOST;
    walk_markdown(
        folder,
        depth,
        name,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut remaining,
        &mut found,
    );
    found
}

/// One folder of [`markdown_files`]. Track ancestor paths to avoid cycles and share the entry
/// budget across all branches, even when links reach the same folder by multiple paths.
fn walk_markdown(
    folder: &Path,
    depth: usize,
    target: Option<&str>,
    parts: &mut Vec<String>,
    inside: &mut Vec<PathBuf>,
    remaining: &mut usize,
    found: &mut Vec<(Vec<String>, PathBuf)>,
) {
    let Ok(real) = fs::canonicalize(folder) else {
        return;
    };
    if inside.contains(&real) {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    inside.push(real);
    for entry in entries {
        if *remaining == 0 {
            // This extra entry proves the root exceeds the limit. Publishing a prefix
            // would make selection depend on the filesystem's enumeration order.
            found.clear();
            break;
        }
        *remaining -= 1;
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth > 0 {
                parts.push(name);
                walk_markdown(&path, depth - 1, target, parts, inside, remaining, found);
                parts.pop();
            }
        } else if let Some(stem) = name.strip_suffix(".md") {
            // Count the same paths toward the limit in both modes. Only collect matching files
            // for a named lookup so callers can revalidate without reading unrelated prompts.
            if target.is_none_or(|target| {
                parts.iter().try_fold(target, |tail, part| {
                    tail.strip_prefix(part)?.strip_prefix(':')
                }) == Some(stem)
            }) {
                let mut named = parts.clone();
                named.push(stem.to_owned());
                found.push((named, path));
            }
        }
    }
    inside.pop();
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

/// The files the mentions of `prompt` attach, each once, resolved against `working`, as the Read
/// tool returns them; and the notices for files too large to attach. A missing path, a folder and
/// a file that is not text are left out without notice; a file outside `working` is attached like
/// any other (ADR 0026).
pub fn attachments(prompt: &str, working: &Path) -> (Vec<Attachment>, Vec<String>) {
    let mut attached: Vec<Attachment> = Vec::new();
    let mut notices = Vec::new();
    for mention in context::mentions(prompt) {
        let path = normalize(&working.join(&mention));
        if attached.iter().any(|file| file.path == path) || !path.is_file() {
            continue;
        }
        let binary = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| BINARY.contains(&extension.to_lowercase().as_str()));
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if binary {
            continue;
        }
        if metadata.len() > ATTACH_MOST {
            notices.push(context::oversized_notice(&path, metadata.len()));
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        attached.push(Attachment {
            numbered: numbered(&text),
            path,
        });
    }
    (attached, notices)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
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
    fn markdown_lookup_uses_the_same_walk_budget_as_discovery() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-lookup-budget");
        for sub in ["first", "second"] {
            let folder = scratch.0.join(sub);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("deploy.md"), "Probe command.").unwrap();
        }

        let walk = |target, mut budget| {
            let mut found = Vec::new();
            walk_markdown(
                &scratch.0,
                64,
                target,
                &mut Vec::new(),
                &mut Vec::new(),
                &mut budget,
                &mut found,
            );
            found
        };
        assert!(walk(None, 3).is_empty(), "partial command root");
        let discovered = walk(None, 4);
        assert_eq!(discovered.len(), 2);
        for target in ["first:deploy", "second:deploy"] {
            let expected: Vec<_> = discovered
                .iter()
                .filter(|(parts, _)| parts.join(":") == target)
                .cloned()
                .collect();
            assert!(
                walk(Some(target), 3).is_empty(),
                "partial lookup for {target}"
            );
            assert_eq!(walk(Some(target), 4), expected, "{target}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn markdown_walk_shares_an_entry_budget_across_linked_folders() {
        let scratch = super::super::profile::tests::Scratch::new("markdown-budget");
        let commands = scratch.0.join("commands");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&commands).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("linked.md"), "linked").unwrap();
        junction(&commands.join("first"), &elsewhere);
        junction(&commands.join("second"), &elsewhere);

        assert_eq!(markdown_to_depth(&commands, 64).len(), 2);
        let mut remaining = 3;
        let mut found = Vec::new();
        walk_markdown(
            &commands,
            64,
            None,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut remaining,
            &mut found,
        );
        assert_eq!(remaining, 0);
        assert!(
            found.is_empty(),
            "a partial root must never supply a command"
        );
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
}
