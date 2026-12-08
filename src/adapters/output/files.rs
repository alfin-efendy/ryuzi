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

use crate::domain::mention;

/// The most entries the bare @ reads, and the most files a walk collects.
const TOP_LEVEL_MOST: usize = 100;
const WALK_MOST: usize = 100_000;
/// Folders of version-control systems, never walked.
const VERSION_CONTROL: [&str; 6] = [".git", ".svn", ".hg", ".bzr", ".jj", ".sl"];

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
    let mut found = Vec::new();
    walk_markdown(folder, &mut Vec::new(), &mut Vec::new(), &mut found);
    found
}

/// One folder of [`markdown_files`]; `inside` holds the real paths of the folders the walk is
/// in.
fn walk_markdown(
    folder: &Path,
    parts: &mut Vec<String>,
    inside: &mut Vec<PathBuf>,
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
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            parts.push(name);
            walk_markdown(&path, parts, inside, found);
            parts.pop();
        } else if let Some(stem) = name.strip_suffix(".md") {
            let mut named = parts.clone();
            named.push(stem.to_owned());
            found.push((named, path));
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

fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|folder| folder.join(program))
        .find(|candidate| candidate.is_file())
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
