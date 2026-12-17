//! Records the commit the build is made from as `RYUZI_BUILD_COMMIT`, for `--version --verbose`
//! (ADR 0012). The commit comes only from git metadata at the workspace root, so a build
//! of an exported tree records none, even inside another repository; the variable is then empty.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let package = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = package.ancestors().nth(2).expect("workspace root");
    println!("cargo::rerun-if-changed=build.rs");

    // HEAD changes with a checkout and its reflog with every commit; the branch ref, loose or
    // packed, can also move from another worktree.
    let paths = git(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
            "--symbolic-full-name",
            "HEAD",
        ],
    );
    if let Some(paths) = paths {
        if let [git_dir, common_dir, head] = paths.lines().collect::<Vec<_>>()[..] {
            let (git_dir, common_dir) = (Path::new(git_dir), Path::new(common_dir));
            let watched = [
                git_dir.join("HEAD"),
                git_dir.join("logs").join("HEAD"),
                common_dir.join(head),
                common_dir.join("packed-refs"),
            ];
            for path in watched.iter().filter(|path| path.is_file()) {
                println!("cargo::rerun-if-changed={}", path.display());
            }
        }
    }

    let commit = git(root, &["rev-parse", "--verify", "HEAD^{commit}"])
        .map(|commit| commit.trim_end().to_owned())
        .filter(|commit| {
            commit.len() == 40
                && commit
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .unwrap_or_default();
    println!("cargo::rustc-env=RYUZI_BUILD_COMMIT={commit}");
}

/// Runs git in `root` and returns its stdout if it succeeds. Git looks for metadata in
/// `root` only, never in a directory above it.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CEILING_DIRECTORIES", root.parent()?)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}
