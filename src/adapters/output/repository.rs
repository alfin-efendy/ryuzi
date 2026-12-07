//! The git repository a Workspace is in: the nearest folder at or above it that holds a `.git`
//! directory. Git itself is not run, and a `.git` file (a worktree's or a submodule's) is not
//! read.

use std::path::{Path, PathBuf};

/// The root of the repository that holds `workspace`, if any.
pub fn root(workspace: &Path) -> Option<PathBuf> {
    workspace
        .ancestors()
        .find(|folder| folder.join(".git").is_dir())
        .map(Path::to_path_buf)
}
