//! Hold the child's first request at the mock while changing its real checkout. In particular
//! a path can still be registered and locked after the directory at that path was replaced.
use super::*;
use crate::worktree::{commit, put};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant};

struct Held {
    dirs: FreshDirs,
    cli: Child,
    mock: MockProvider,
    path: PathBuf,
    branch: String,
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.cli.kill();
        let _ = self.cli.wait();
    }
}

impl Held {
    fn new(files: &[(&str, &str)], args: &[&str]) -> Self {
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        repository(&dirs, files);
        let queue = dirs.harness().join("agent.sse");
        let agent = json!({"description":"Check","prompt":"Do the task.",
            "isolation":"worktree","run_in_background":false});
        fs::write(
            &queue,
            tool_use_script("msg_a", "call", "Agent", &agent.to_string()),
        )
        .unwrap();
        let held = dirs.harness().join("held");
        fs::create_dir(&held).unwrap();
        let mock = MockProvider::start_with(
            &held,
            &[
                "--manual-ticks",
                "--queue-events",
                queue.to_str().unwrap(),
                "--reply",
                "OK.",
            ],
        );
        let cli = dirs
            .command(&["-p", "Check", "--output-format", "stream-json", "--verbose"])
            .args(args)
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("PATH", path_with_git())
            .envs(git_environment(&dirs))
            .stdin(Stdio::null())
            .stdout(fs::File::create(dirs.harness().join("out")).unwrap())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut run = Self {
            cli,
            mock,
            dirs,
            path: PathBuf::new(),
            branch: String::new(),
        };
        run.mock.tick(6);
        let start = Instant::now();
        let agent_name = regex::Regex::new(r"agent-a[0-9a-f]{16}").unwrap();
        loop {
            let log = run.mock.log();
            if let Some(request) = log.iter().filter(|r| r["type"].str() == "request").nth(1) {
                let body = request["bodyUtf8"].str();
                let name = agent_name.find(body).unwrap().as_str();
                run.path = run.dirs.workspace.join(".ryuzi/worktrees").join(name);
                if args.contains(&"-w") {
                    run.path = run
                        .dirs
                        .workspace
                        .join(".ryuzi/worktrees/pw/.ryuzi/worktrees")
                        .join(name);
                }
                run.branch = format!("worktree-{name}");
                assert!(run.path.join(".git").is_file(), "{:?}", run.path);
                assert!(run
                    .list()
                    .contains(&format!("locked ryuzi agent {name} (pid {})", run.cli.id())));
                return run;
            }
            assert!(
                run.cli.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(180),
                "child request missing"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn list(&self) -> String {
        git(
            &self.dirs,
            &self.dirs.workspace,
            &["worktree", "list", "--porcelain"],
        )
    }

    fn branches(&self) -> String {
        git(&self.dirs, &self.dirs.workspace, &["branch", "--list"])
    }

    fn admin(&self) -> PathBuf {
        self.dirs
            .workspace
            .join(".git/worktrees")
            .join(self.path.file_name().unwrap())
    }

    fn finish(&mut self) -> String {
        self.mock.tick(100);
        let start = Instant::now();
        while self.cli.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(180),
                "CLI did not exit"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(self.cli.wait().unwrap().success());
        assert_eq!(self.dirs.ssh_log(), "");
        let out = fs::read_to_string(self.dirs.harness().join("out")).unwrap();
        out.lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .find(|r| r["message"]["content"][0]["tool_use_id"] == "call")
            .unwrap()["tool_use_result"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn removed(&mut self) {
        let result = self.finish();
        assert!(!result.contains("worktreePath:"), "{result}");
        assert!(!self.path.exists() && !self.admin().exists());
        assert!(!self.branches().contains(&self.branch));
    }

    fn kept(&mut self) {
        let result = self.finish();
        assert!(
            result
                .replace('\\', "/")
                .contains(&format!("worktreePath: {}", forward(&self.path))),
            "{result}"
        );
        assert!(
            result.contains(&format!("worktreeBranch: {}", self.branch)),
            "{result}"
        );
        assert!(self.path.is_dir() && self.branches().contains(&self.branch));
        assert!(!self.admin().join("locked").exists());
    }
}

#[test]
fn staged_change_stays() {
    let mut run = Held::new(&[], &[]);
    put(&run.path.join("README.md"), "edited\n");
    git(&run.dirs, &run.path, &["add", "README.md"]);
    run.kept();
    assert_eq!(
        git(&run.dirs, &run.path, &["status", "--porcelain"]),
        "M  README.md\n"
    );
}

#[test]
fn untracked_work_stays_even_if_status_hides_it() {
    let mut run = Held::new(&[], &[]);
    git(
        &run.dirs,
        &run.path,
        &["config", "status.showUntrackedFiles", "no"],
    );
    put(&run.path.join("note.txt"), "work");
    run.kept();
    assert_eq!(
        fs::read_to_string(run.path.join("note.txt")).unwrap(),
        "work"
    );
}

#[test]
fn ignored_build_output_is_clean() {
    let mut run = Held::new(&[(".gitignore", "build/\n")], &[]);
    put(&run.path.join("build/out"), "generated");
    run.removed();
}

#[test]
fn removal_unlinks_the_ignored_directory_and_preserves_its_contents() {
    let settings = r#"{"worktree":{"symlinkDirectories":["deps"]}}"#;
    let mut run = Held::new(
        &[
            (".gitignore", "deps\n"),
            (".ryuzi/settings.json", settings),
            ("deps/a", "one"),
            ("deps/b/c", "two"),
        ],
        &[],
    );
    let link = run.path.join("deps");
    assert!(link.is_symlink());
    assert_eq!(
        fs::canonicalize(&link).unwrap(),
        fs::canonicalize(run.dirs.workspace.join("deps")).unwrap()
    );
    run.removed();
    assert!(!link.exists());
    for (file, want) in [("deps/a", "one"), ("deps/b/c", "two")] {
        assert_eq!(
            fs::read_to_string(run.dirs.workspace.join(file)).unwrap(),
            want
        );
    }
}

#[test]
fn a_change_outside_the_sparse_cone_stays() {
    let settings = r#"{"worktree":{"sparsePaths":["src"]}}"#;
    let mut run = Held::new(
        &[
            (".ryuzi/settings.json", settings),
            ("src/a", "a"),
            ("docs/b", "old"),
        ],
        &[],
    );
    let file = run.path.join("docs/b");
    assert!(!file.exists());
    put(&file, "new");
    run.kept();
    assert_eq!(fs::read_to_string(file).unwrap(), "new");
}

#[test]
fn a_commit_keeps_the_checkout() {
    let mut run = Held::new(&[], &[]);
    let head = commit(&run.dirs, &run.path, "change", "child");
    run.kept();
    assert_eq!(
        git(&run.dirs, &run.path, &["rev-parse", "HEAD"]).trim(),
        head
    );
}

#[test]
fn unreadable_index_is_unknown() {
    let mut run = Held::new(&[], &[]);
    fs::write(run.admin().join("index"), "invalid").unwrap();
    run.kept();
}

#[test]
fn missing_lock_prevents_removal() {
    let mut run = Held::new(&[], &[]);
    git(&run.dirs, &run.path, &["worktree", "unlock", "."]);
    run.kept();
}

#[test]
fn a_different_lock_survives() {
    let mut run = Held::new(&[], &[]);
    git(&run.dirs, &run.path, &["worktree", "unlock", "."]);
    git(
        &run.dirs,
        &run.path,
        &["worktree", "lock", "--reason", "other", "."],
    );
    run.finish();
    assert!(run.list().contains("locked other"));
    assert!(run.path.is_dir() && run.branches().contains(&run.branch));
}

#[test]
fn a_renamed_branch_survives() {
    let mut run = Held::new(&[], &[]);
    git(&run.dirs, &run.path, &["branch", "-m", "moved"]);
    let result = run.finish();
    assert!(run.list().contains("branch refs/heads/moved"));
    assert!(run.path.is_dir() && !run.admin().join("locked").exists());
    assert!(
        !result.contains(&format!("worktreeBranch: {}", run.branch)),
        "{result}"
    );
}

#[test]
fn a_missing_branch_prevents_removal() {
    let mut run = Held::new(&[], &[]);
    git(
        &run.dirs,
        &run.path,
        &["update-ref", "-d", &format!("refs/heads/{}", run.branch)],
    );
    let result = run.finish();
    assert!(run.path.is_dir() && !run.admin().join("locked").exists());
    assert!(!run.branches().contains(&run.branch));
    assert!(
        !result.contains(&format!("worktreeBranch: {}", run.branch)),
        "{result}"
    );
}

#[test]
fn a_renamed_folder_survives() {
    let mut run = Held::new(&[], &[]);
    let moved = run.dirs.workspace.join("moved");
    fs::rename(&run.path, &moved).unwrap();
    let result = run.finish();
    assert!(moved.join("README.md").is_file() && run.branches().contains(&run.branch));
    assert!(!run.admin().join("locked").exists());
    assert!(!result.contains("worktreePath:"), "{result}");
}

#[test]
fn a_replacement_at_the_same_registered_path_is_never_removed() {
    let mut run = Held::new(&[(".gitignore", "ignored\n")], &[]);
    let moved = run.dirs.workspace.join("moved");
    fs::rename(&run.path, &moved).unwrap();
    fs::create_dir(&run.path).unwrap();
    for file in [".git", "README.md", ".gitignore"] {
        fs::copy(moved.join(file), run.path.join(file)).unwrap();
    }
    let other = run.path.join("ignored");
    put(&other, "other owner");
    assert_eq!(git(&run.dirs, &run.path, &["status", "--porcelain"]), "");
    run.finish();
    assert_eq!(fs::read_to_string(other).unwrap(), "other owner");
    assert!(run.branches().contains(&run.branch));
}

#[test]
fn a_different_git_directory_is_not_a_clean_owned_checkout() {
    let mut run = Held::new(&[], &[]);
    let other = run.dirs.workspace.join("other");
    git(
        &run.dirs,
        &run.dirs.workspace,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "other",
            &forward(&other),
            "HEAD",
        ],
    );
    fs::copy(other.join(".git"), run.path.join(".git")).unwrap();
    run.finish();
    assert!(run.path.is_dir() && run.branches().contains(&run.branch));
    assert!(other.join("README.md").exists());
}

/// The folder is gone and git will not delete the branch. The reference's removal counts the
/// worktree as removed whatever its branch delete gives and only logs it (chunk-nxp9v23a.js, `jSe`,
/// `ht`, by static reading), so the result names no worktree and carries no cleanup line; the
/// branch stays.
#[test]
fn failed_branch_deletion_is_not_reported() {
    let mut run = Held::new(&[], &[]);
    put(
        &run.dirs
            .workspace
            .join(format!(".git/refs/heads/{}.lock", run.branch)),
        "busy",
    );
    let result = run.finish();
    assert!(!run.path.exists() && run.branches().contains(&run.branch));
    assert!(!result.contains("worktreePath:"), "{result}");
    assert!(!result.contains("Worktree cleanup"), "{result}");
}

#[test]
fn a_redirected_child_cannot_release_the_sessions_lock() {
    let mut run = Held::new(&[], &["-w", "pw"]);
    let parent = run.dirs.workspace.join(".ryuzi/worktrees/pw");
    let lock = run.dirs.workspace.join(".git/worktrees/pw/locked");
    let before = fs::read(&lock).unwrap();
    let moved = run.dirs.workspace.join("moved");
    fs::rename(&run.path, &moved).unwrap();
    std::os::windows::fs::symlink_dir(&parent, &run.path).unwrap();
    run.finish();
    assert_eq!(fs::read(lock).unwrap(), before);
    assert!(parent.join("README.md").exists());
    assert!(moved.join("README.md").exists() && run.branches().contains(&run.branch));
}

#[test]
fn partial_removal_reports_the_failure_and_keeps_the_branch() {
    let mut run = Held::new(&[], &[]);
    let _busy = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(run.path.join("README.md"))
        .unwrap();
    let result = run.finish();
    assert!(run.path.join("README.md").exists() && run.branches().contains(&run.branch));
    assert!(!run.path.join(".git").exists());
    assert!(result.contains("could not remove"), "{result}");
    assert!(result.contains("may be incomplete"), "{result}");
}

/// Git deletes the checkout first and its administrative folder after it. When only the latter
/// fails, the folder is gone: the result names no worktreePath, and it names the branch that
/// stayed.
#[test]
fn a_removal_that_fails_after_the_folder_is_gone_names_no_path() {
    let mut run = Held::new(&[], &[]);
    let _busy = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(run.admin().join("HEAD"))
        .unwrap();
    let result = run.finish();
    assert!(!run.path.exists() && run.branches().contains(&run.branch));
    assert!(!result.contains("worktreePath:"), "{result}");
    assert!(!result.contains("worktreeBranch:"), "{result}");
    assert!(result.contains("Worktree cleanup: removed "), "{result}");
    assert!(result.contains("git could not finish: error:"), "{result}");
    assert!(
        result.contains(&format!("Branch {} was kept", run.branch)),
        "{result}"
    );
}

#[test]
fn a_session_worktrees_lock_and_branch_survive_its_child() {
    let mut run = Held::new(&[], &["-w", "pw"]);
    let before = fs::read_to_string(run.dirs.workspace.join(".git/worktrees/pw/locked")).unwrap();
    run.removed();
    assert_eq!(
        fs::read_to_string(run.dirs.workspace.join(".git/worktrees/pw/locked")).unwrap(),
        before
    );
    assert!(run.list().contains("branch refs/heads/worktree-pw"));
}

#[test]
fn process_exit_during_the_child_leaves_the_lock_and_checkout() {
    let mut run = Held::new(&[], &[]);
    let list = run.list();
    run.cli.kill().unwrap();
    run.cli.wait().unwrap();
    assert!(run.path.is_dir() && run.branches().contains(&run.branch));
    assert_eq!(run.list(), list);

    // A subsequent Session can visit it by path, but the old PID gives no removal rights.
    let recorded = recording();
    let mut case = recorded["cases"]["child-switch"].clone();
    let search = case["queueEvents"][1].clone();
    case["queueEvents"] = json!([
        search,
        {"queuedToolUse":{"id":"enter","name":"EnterWorktree","input":{"path":run.path}}},
        {"queuedToolUse":{"id":"exit","name":"ExitWorktree","input":{"action":"remove"}}},
        {"text":"Done."}
    ]);
    let later = launch(&run.dirs, &case, &recorded);
    assert_eq!(later.status, Some(0), "{}", later.stderr);
    assert!(!tool_result(&later.bodies, "enter").1);
    let (refusal, error) = tool_result(&later.bodies, "exit");
    assert!(error && refusal.contains("not the owner"), "{refusal}");
    assert_eq!(run.list(), list);
}

#[test]
fn a_failed_unlock_is_reported() {
    let mut run = Held::new(&[], &[]);
    put(&run.path.join("work"), "pending");
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(run.admin().join("locked"))
        .unwrap();
    let result = run.finish();
    assert!(run.admin().join("locked").is_file() && run.path.join("work").exists());
    assert!(result.contains("could not unlock"), "{result}");
}

// Use Git plumbing to reproduce the end states without touching a developer's
// history or invoking stash or reset. The tree and index still equal the base.
fn saved_commit(run: &Held) -> String {
    git(
        &run.dirs,
        &run.path,
        &[
            "commit-tree",
            "HEAD^{tree}",
            "-p",
            "HEAD",
            "-m",
            "temporary",
        ],
    )
    .trim()
    .to_owned()
}

#[test]
fn a_commit_returned_to_the_start_is_no_longer_ahead() {
    let mut run = Held::new(&[], &[]);
    let saved = saved_commit(&run);
    git(&run.dirs, &run.path, &["update-ref", "ORIG_HEAD", &saved]);
    assert_eq!(
        git(
            &run.dirs,
            &run.path,
            &["rev-list", "--count", "HEAD..ORIG_HEAD"]
        )
        .trim(),
        "1"
    );
    run.removed();
}

#[test]
fn shared_stash_survives_removing_a_clean_worktree() {
    let mut run = Held::new(&[], &[]);
    let index = saved_commit(&run);
    let stash = git(
        &run.dirs,
        &run.path,
        &[
            "commit-tree",
            "HEAD^{tree}",
            "-p",
            "HEAD",
            "-p",
            &index,
            "-m",
            "saved",
        ],
    );
    git(
        &run.dirs,
        &run.path,
        &["update-ref", "--create-reflog", "refs/stash", stash.trim()],
    );
    run.removed();
    assert_eq!(
        git(&run.dirs, &run.dirs.workspace, &["rev-parse", "refs/stash"]),
        stash
    );
}
