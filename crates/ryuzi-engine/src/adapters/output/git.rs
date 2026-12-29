//! What git says about the repository a working directory is in, for the git context reminder
//! (fixtures/context/environment-git-add-dir-print.json; the commands as the comparator runs them,
//! fixtures/discovery/mention-submit-git-changes-120x40.json's static reading). Git is found on
//! PATH; without it there is no status. [`worktree`] makes the git worktree of `-w`.

use std::path::Path;
use std::process::{Command, Stdio};

use super::files;
use crate::domain::context::GitStatus;

pub(super) mod changes;
mod local;
pub(super) mod unattended;
pub mod worktree;
pub use changes::working::{in_repository, working_diff};
pub use local::local_settings_tracked;

/// The picker also works in a new repository with no commits or git executable. In a linked
/// worktree `.git` is a file that names the directory holding HEAD.
pub fn branch(working: &Path) -> Option<String> {
    if !working.is_absolute() {
        return None;
    }
    let root = files::repository_root(working)?;
    let dot = root.join(".git");
    let dir = match std::fs::read_to_string(&dot) {
        Ok(link) => root.join(link.trim().strip_prefix("gitdir: ")?),
        Err(_) => dot,
    };
    let text = std::fs::read_to_string(dir.join("HEAD")).ok()?;
    let branch = text.trim().strip_prefix("ref: refs/heads/")?;
    (!branch.is_empty()).then(|| branch.to_owned())
}

/// The status of the repository that holds `working`, or `None` outside one, without git, or
/// when git fails.
pub fn status(working: &Path) -> Option<GitStatus> {
    files::repository_root(working)?;
    let git = files::find_on_path("git.exe")?;
    let run = |args: &[&str]| -> Option<String> {
        let output = Command::new(&git)
            .args(args)
            .current_dir(working)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let status = run(&[
        "-c",
        "color.status=false",
        "--no-optional-locks",
        "status",
        "--short",
    ])?;
    let branch = run(&["branch", "--show-current"]).unwrap_or_default();
    let main_branch = run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .map(|head| head.trim().trim_start_matches("origin/").to_owned())
        .filter(|head| !head.is_empty())
        .unwrap_or_else(|| "main".to_owned());
    let user = run(&["config", "user.name"])
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    let commits = run(&[
        "--no-optional-locks",
        "log",
        "--no-color",
        "--oneline",
        "-n",
        "5",
    ])
    .unwrap_or_default();
    Some(GitStatus {
        branch: branch.trim().to_owned(),
        main_branch,
        user,
        status,
        commits,
    })
}

#[cfg(test)]
mod tests {
    use super::branch;
    use crate::adapters::output::profile::tests::Scratch;
    use std::fs;

    #[test]
    fn branch_of_a_repository_and_of_a_linked_worktree() {
        let scratch = Scratch::new("git-branch");
        let main = scratch.0.join("main");
        let held = main.join(".git").join("worktrees").join("side");
        fs::create_dir_all(&held).unwrap();
        fs::write(main.join(".git").join("HEAD"), "ref: refs/heads/trunk\n").unwrap();
        fs::write(held.join("HEAD"), "ref: refs/heads/side\n").unwrap();
        let linked = scratch.0.join("linked");
        fs::create_dir_all(linked.join("deep")).unwrap();
        // As git writes it: no verbatim prefix, forward slashes.
        let named = held.display().to_string();
        let named = named.trim_start_matches(r"\\?\").replace('\\', "/");
        fs::write(linked.join(".git"), format!("gitdir: {named}\n")).unwrap();

        assert_eq!(branch(&main).as_deref(), Some("trunk"));
        assert_eq!(branch(&linked.join("deep")).as_deref(), Some("side"));

        fs::write(
            held.join("HEAD"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .unwrap();
        assert_eq!(branch(&linked), None);
    }
}
