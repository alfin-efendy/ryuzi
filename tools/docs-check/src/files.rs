//! The tracked files of the repository, for checks 4 to 6.

use std::fs;
use std::path::Path;
use std::process::Command;

pub struct Tree {
    /// Repository paths with forward slashes, sorted.
    pub files: Vec<String>,
    /// The top-level entries of the repository.
    pub top: Vec<String>,
}

const SKIP: [&str; 3] = [".git", "target", "node_modules"];

/// `git ls-files` when `root` is a git checkout, otherwise a walk of the folder
/// (a test tree has no git).
pub fn tree(root: &Path) -> Tree {
    if root.join(".git").exists() {
        if let Some(files) = tracked(root) {
            let mut top: Vec<String> = files
                .iter()
                .filter_map(|f| f.split('/').next().map(String::from))
                .collect();
            top.sort();
            top.dedup();
            return Tree { files, top };
        }
    }
    let mut files = Vec::new();
    walk(root, "", &mut files);
    files.sort();
    let mut top: Vec<String> = fs::read_dir(root)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !SKIP.contains(&n.as_str()))
                .collect()
        })
        .unwrap_or_default();
    top.sort();
    Tree { files, top }
}

fn tracked(root: &Path) -> Option<Vec<String>> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let mut v: Vec<String> = String::from_utf8_lossy(&o.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    v.sort();
    Some(v)
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if SKIP.contains(&name.as_str()) {
            continue;
        }
        let r = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if e.path().is_dir() {
            walk(&e.path(), &r, out);
        } else {
            out.push(r);
        }
    }
}
