//! What git says about the repository a working directory is in, for the git context reminder
//! (fixtures/context/environment-git-add-dir-print.json; the commands as the comparator runs them,
//! fixtures/discovery/mention-submit-git-changes-120x40.json's static reading). Git is found on
//! PATH; without it there is no status.

use std::path::Path;
use std::process::{Command, Stdio};

use super::files;
use crate::domain::context::GitStatus;

mod local;
pub use local::local_settings_tracked;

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
