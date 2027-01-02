//! The cleanup of agents' old worktrees beside a print run (f12-background-and-delegated-work/100):
//! the replays of fixtures/background/worktree-cleanup-print.json with the packaged binary, a real
//! git and a Provider that holds its reply until the cleanup has ended. Each repository is seeded as
//! the recording's, in this test's own folder. The comparator's names become Ryuzi's by ADR 0087.
//! Where Ryuzi keeps a worktree that the comparator removes, the test names it.

use super::worktree::{git, git_environment, path_with_git, put};
use super::{forward, state_file, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::text_script;
use crate::common::worktree::age;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/worktree-cleanup-print.json"
    ))
    .unwrap()
}

/// The seeds that the comparator removes and Ryuzi keeps, since somebody's work may hang on them:
/// what the debug log says of each.
const KEPT_HERE: [(&str, &str); 7] = [
    ("detached", "it is on no branch"),
    ("other-branch", "it is on the branch mine"),
    ("no-base", "the commit it was made from is not known"),
    ("merging", "MERGE_HEAD"),
    ("stash", "a stash was made in it"),
    ("nested-ignored", "is another repository"),
    ("base-dropped", "nothing else has its commit"),
];

const ENDED: &str = "The cleanup of agents' old worktrees has ended.";
const NONE: &str = "No cleanup of agents' old worktrees: ";
const RESULT: &str = "Done.";

/// The ID of a process that has ended.
fn ended_process() -> u32 {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg("--list")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    child.wait().unwrap();
    let pid = child.id();
    // Windows gives the ID to another process once every handle of this one is closed.
    std::mem::forget(child);
    pid
}

fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink /J {link:?} {target:?}");
}

/// The recording's workspace: a repository with one commit, which `origin` has too with a
/// `remote`, and the worktrees that were seeded in it.
struct Bench {
    dirs: FreshDirs,
    head: String,
    /// The name of each seed's worktree, in the order they were made.
    places: Vec<(String, String)>,
}

impl Bench {
    fn new(remote: bool) -> Bench {
        let dirs = FreshDirs::new();
        let ws = dirs.workspace.clone();
        git(&dirs, &ws, &["init", "-q", "-b", "main"]);
        git(&dirs, &ws, &["config", "user.name", "Probe"]);
        git(
            &dirs,
            &ws,
            &["config", "user.email", "probe@example.invalid"],
        );
        put(&ws.join("README.md"), "probe\n");
        put(&ws.join(".gitignore"), "ignored/\nlinked\n.ryuzi/\n");
        git(&dirs, &ws, &["add", "-A"]);
        git(&dirs, &ws, &["commit", "-q", "-m", "first"]);
        if remote {
            let origin = forward(&dirs.harness().join("origin.git"));
            git(&dirs, &ws, &["init", "-q", "--bare", "-b", "main", &origin]);
            let url = format!("file:///{origin}");
            git(&dirs, &ws, &["remote", "add", "origin", &url]);
            git(&dirs, &ws, &["push", "-q", "-u", "origin", "main"]);
        }
        let head = git(&dirs, &ws, &["rev-parse", "HEAD"]).trim().to_owned();
        let trust = json!({"projects": {forward(&ws): {"hasTrustDialogAccepted": true}}});
        fs::write(state_file(&dirs), trust.to_string()).unwrap();
        Bench {
            dirs,
            head,
            places: Vec::new(),
        }
    }

    /// The recorded repository of most cases: one old worktree and one of 20 days.
    fn pair() -> Bench {
        let mut bench = Bench::new(true);
        bench.agent("old");
        bench.seed("young", 20, None, |_, _| {});
        bench
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.dirs, &self.dirs.workspace, args)
    }

    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        git(&self.dirs, dir, args)
    }

    fn worktrees(&self) -> PathBuf {
        self.dirs.workspace.join(".ryuzi").join("worktrees")
    }

    fn next_name(&self) -> String {
        format!("agent-a{:016x}", self.places.len() + 1)
    }

    /// A worktree as Ryuzi makes one for an agent, after `change`, `days` old. The recording set
    /// back the time of its folder alone, by which the comparator goes; Ryuzi keeps one in which
    /// anything is younger, so all of it is set back here.
    fn seed(
        &mut self,
        label: &str,
        days: u64,
        name: Option<&str>,
        change: impl FnOnce(&Bench, &Path),
    ) -> PathBuf {
        let name = name.map_or_else(|| self.next_name(), str::to_owned);
        let path = self.worktrees().join(&name);
        let (branch, target) = (format!("worktree-{name}"), forward(&path));
        self.git(&["worktree", "add", "-q", "-b", &branch, &target, "HEAD"]);
        fs::write(self.own(&path).join("RYUZI_BASE"), &self.head).unwrap();
        self.places.push((label.to_owned(), name));
        change(self, &path);
        age(&path, days);
        path
    }

    fn agent(&mut self, label: &str) -> PathBuf {
        self.seed(label, 40, None, |_, _| {})
    }

    fn changed(&mut self, label: &str, change: impl FnOnce(&Bench, &Path)) -> PathBuf {
        self.seed(label, 40, None, change)
    }

    /// The git directory of the worktree at `path`.
    fn own(&self, path: &Path) -> PathBuf {
        PathBuf::from(
            self.git_in(path, &["rev-parse", "--absolute-git-dir"])
                .trim(),
        )
    }

    fn commit(&self, dir: &Path) {
        put(
            &dir.join("work.txt"),
            &format!("work in {}\n", dir.display()),
        );
        self.git_in(dir, &["add", "-A"]);
        self.git_in(dir, &["commit", "-q", "-m", "work"]);
    }

    fn nested(&self, dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        self.git_in(dir, &["init", "-q", "-b", "main"]);
        self.commit(dir);
    }

    fn path(&self, label: &str) -> PathBuf {
        let mut places = self.places.iter();
        let (_, name) = places.find(|(of, _)| of == label).expect("a seed");
        self.worktrees().join(name)
    }

    /// What is left of each seed, in the recording's form.
    fn left(&self) -> BTreeMap<String, Value> {
        let listed = self.git(&["worktree", "list", "--porcelain"]);
        let listed: Vec<&str> = listed.split("\n\n").collect();
        let branches = self.git(&["for-each-ref", "--format=%(refname:short)", "refs/heads"]);
        let pid = regex::Regex::new(r"pid \d+").unwrap();
        let state = |name: &String| {
            let path = self.worktrees().join(name);
            let first = format!("worktree {}", forward(&path));
            let entry = listed.iter().find(|e| e.lines().next() == Some(&first));
            let lock = entry.and_then(|e| e.lines().find_map(|line| line.strip_prefix("locked")));
            let lock = lock.map(|lock| {
                pid.replace(lock.trim(), "pid {pid}")
                    .replace(name, "{name}")
            });
            json!({
                "folder": fs::symlink_metadata(&path).is_ok(),
                "files": fs::read_dir(&path).map_or(0, Iterator::count),
                "listed": entry.is_some(),
                "branch": branches.lines().any(|b| b == format!("worktree-{name}")),
                "lock": lock,
            })
        };
        let places = self.places.iter();
        places
            .map(|(label, name)| (label.clone(), state(name)))
            .collect()
    }

    /// The branches of other names, the entries of the stash and what the folders outside hold.
    fn around(&self) -> Value {
        let branches = self.git(&["for-each-ref", "--format=%(refname:short)", "refs/heads"]);
        let others = branches.lines().filter(|b| !b.starts_with("worktree-"));
        json!({
            "otherBranches": others.collect::<Vec<_>>(),
            "stashEntries": self.git(&["stash", "list"]).lines().count(),
        })
    }

    fn record(&self) -> PathBuf {
        self.dirs.dir("config").join("worktree-cleanup.json")
    }

    /// The time the record names for this repository.
    fn last(&self) -> Option<u64> {
        let record: Value = serde_json::from_slice(&fs::read(self.record()).ok()?).unwrap();
        record[forward(&self.dirs.workspace)].as_u64()
    }

    /// A print run with a Provider that holds its reply; the cleanup starts at once.
    fn launch(&self, more: &[&str], env: &[(&str, &str)]) -> Launch<'_> {
        self.launch_in(&self.dirs.workspace, more, env)
    }

    fn launch_in(&self, folder: &Path, more: &[&str], env: &[(&str, &str)]) -> Launch<'_> {
        static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = self.dirs.harness().join(format!("run-{run}"));
        fs::create_dir(&dir).unwrap();
        let queue = dir.join("reply.sse");
        fs::write(&queue, text_script("msg_done", RESULT)).unwrap();
        let queue = queue.to_string_lossy().into_owned();
        let model = "claude-opus-5-5";
        let args = [
            "--target-model",
            model,
            "--queue-events",
            &queue,
            "--manual-ticks",
        ];
        let mock = MockProvider::start_with(&dir, &args);
        let log = dir.join("debug.log");
        let file = log.to_string_lossy().into_owned();
        let argv = [
            "-p",
            "Say it.",
            "--output-format",
            "json",
            "--debug-file",
            &file,
        ];
        let argv: Vec<&str> = argv.iter().chain(more).copied().collect();
        let child = self
            .dirs
            .command(&argv)
            .current_dir(folder)
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_MODEL", model)
            .env("PATH", path_with_git())
            .env("RYUZI_TEST_WORKTREE_CLEANUP_DELAY_MS", "0")
            .envs(git_environment(&self.dirs))
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the packaged binary");
        Launch {
            bench: self,
            mock,
            log,
            child: Some(child),
            started: Instant::now(),
        }
    }

    /// A run whose reply comes once its cleanup is over: its debug lines of the cleanup.
    fn run(&self, more: &[&str], env: &[(&str, &str)]) -> Vec<String> {
        self.launch(more, env).cleaned()
    }
}

struct Launch<'a> {
    bench: &'a Bench,
    mock: MockProvider,
    log: PathBuf,
    child: Option<Child>,
    started: Instant,
}

impl Launch<'_> {
    /// What the debug log says of worktrees, without the time and the level.
    fn lines(&self) -> Vec<String> {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        let lines = text.lines().filter_map(|line| line.split_once("] "));
        let lines = lines.map(|(_, line)| line.to_owned());
        lines.filter(|line| line.contains("worktree")).collect()
    }

    fn wait_for(&mut self, what: &str, there: impl Fn(&Launch) -> bool) {
        while !there(self) {
            let ended = self.child.as_mut().unwrap().try_wait().unwrap();
            assert!(
                ended.is_none(),
                "the run ended before {what}: {:?}",
                self.lines()
            );
            let waited = self.started.elapsed();
            assert!(
                waited < Duration::from_secs(120),
                "no {what}: {:?}",
                self.lines()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn cleaned(mut self) -> Vec<String> {
        self.wait_for("the end of the cleanup", |launch| {
            let lines = launch.lines();
            (lines.iter()).any(|line| line == ENDED || line.starts_with(NONE))
        });
        let lines = self.lines();
        self.end();
        lines
    }

    /// Lets the reply come: the run ends with it and shows nothing else.
    fn end(mut self) -> Duration {
        self.mock.tick(100);
        let answered = Instant::now();
        let output = self.child.take().unwrap().wait_with_output().unwrap();
        let took = answered.elapsed();
        assert_shown(&output);
        assert_eq!(self.bench.dirs.ssh_log(), "");
        took
    }
}

impl Drop for Launch<'_> {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn assert_shown(output: &Output) {
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let shown: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (&shown["result"], &shown["is_error"]),
        (&json!(RESULT), &json!(false))
    );
    assert_eq!(output.status.code(), Some(0));
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// The seeds that are kept here are as they were, and every other one is as recorded.
fn assert_as_recorded(bench: &Bench, case: &str, before: &BTreeMap<String, Value>, log: &[String]) {
    let recorded = recording()["cases"][case]["expected"].clone();
    let after = bench.left();
    let recorded_places = recorded["places"].as_object().unwrap();
    assert!(after.keys().eq(recorded_places
        .keys()
        .collect::<std::collections::BTreeSet<_>>()));
    for (label, state) in &after {
        let kept = KEPT_HERE.iter().find(|(seed, _)| seed == label);
        // A recorded seed without a starting commit stays there too when there is no remote.
        let mut expected = match kept {
            Some(_) => before[label].clone(),
            None => recorded_places[label].clone(),
        };
        if let Some(lock) = expected["lock"].as_str() {
            expected["lock"] = json!(lock.replace("claude agent", "ryuzi agent"));
        }
        assert_eq!(state, &expected, "{case}, {label}: {log:#?}");
        if let Some((_, why)) = kept {
            let name = bench
                .path(label)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let told = |line: &&String| line.contains(&name) && line.contains(why);
            assert!(log.iter().find(told).is_some(), "{label}: {log:#?}");
        }
    }
    let around = bench.around();
    assert_eq!(around["otherBranches"], recorded["otherBranches"]);
    assert_eq!(around["stashEntries"], recorded["stashEntries"]);
    assert_eq!(bench.last().is_some(), recorded["swept"] == true);
    // No worktree is left on its way out.
    let folders = fs::read_dir(bench.worktrees()).unwrap().flatten();
    for folder in folders {
        assert!(
            !folder.file_name().to_string_lossy().starts_with('.'),
            "{folder:?}"
        );
    }
}

/// AC2: every seed of the recording in one repository.
#[test]
fn an_old_worktree_without_work_goes_and_every_other_stays() {
    let mut b = Bench::new(true);
    let outside = b.dirs.harness().join("outside");
    put(&outside.join("kept.txt"), "outside\n");
    let elsewhere = b.dirs.harness().join("elsewhere");
    b.agent("old");
    b.seed("young", 20, None, |_, _| {});
    b.changed("modified", |_, path| {
        put(&path.join("README.md"), "changed\n")
    });
    b.changed("staged", |b, path| {
        put(&path.join("new.txt"), "new\n");
        b.git_in(path, &["add", "new.txt"]);
    });
    b.changed("untracked", |_, path| put(&path.join("note.txt"), "note\n"));
    b.changed("ignored", |_, path| {
        put(&path.join("ignored/note.txt"), "note\n")
    });
    b.changed("commit", |b, path| b.commit(path));
    b.changed("commit-pushed", |b, path| {
        b.commit(path);
        b.git_in(path, &["push", "-q", "origin", "HEAD"]);
    });
    let lock = |b: &Bench, path: &Path, reason: Option<String>| {
        let path = forward(path);
        match &reason {
            Some(reason) => b.git(&["worktree", "lock", "--reason", reason, &path]),
            None => b.git(&["worktree", "lock", &path]),
        };
    };
    let agents = |path: &Path, pid: u32| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        Some(format!("ryuzi agent {name} (pid {pid})"))
    };
    b.changed("lock-live", |b, path| {
        lock(b, path, agents(path, std::process::id()))
    });
    b.changed("lock-ended", |b, path| {
        lock(b, path, agents(path, ended_process()))
    });
    b.changed("lock-other-words", |b, path| {
        lock(b, path, Some("kept by hand".into()))
    });
    b.changed("lock-no-reason", |b, path| lock(b, path, None));
    b.seed("other-name", 40, Some("mywork"), |_, _| {});
    b.seed("other-agent-name", 40, Some("agent-mywork"), |_, _| {});
    b.seed("workflow", 40, Some("wf_1a2b3c4d-5e6-1"), |_, _| {});
    b.changed("detached", |b, path| {
        b.git_in(path, &["checkout", "-q", "--detach"]);
    });
    b.changed("other-branch", |b, path| {
        b.git_in(path, &["checkout", "-q", "-b", "mine"]);
    });
    b.changed("no-base", |b, path| {
        fs::remove_file(b.own(path).join("RYUZI_BASE")).unwrap()
    });
    b.changed("merging", |b, path| {
        b.git_in(path, &["commit", "-q", "--allow-empty", "-m", "side"]);
        let side = b.git_in(path, &["rev-parse", "HEAD"]);
        b.git_in(path, &["reset", "-q", "--hard", &b.head]);
        b.git_in(
            path,
            &["merge", "-q", "--no-ff", "--no-commit", side.trim()],
        );
    });
    b.changed("stash", |b, path| {
        put(&path.join("README.md"), "stashed\n");
        b.git_in(path, &["stash", "push", "-q", "-m", "later"]);
    });
    b.changed("nested", |b, path| b.nested(&path.join("inner")));
    b.changed("nested-ignored", |b, path| {
        b.nested(&path.join("ignored").join("inner"))
    });
    b.changed("link-inside", |_, path| {
        junction(&path.join("linked"), &outside)
    });
    for (label, file) in [("plain-folder", true), ("empty-folder", false)] {
        let name = b.next_name();
        let path = b.worktrees().join(&name);
        fs::create_dir(&path).unwrap();
        if file {
            put(&path.join("mine.txt"), "mine\n");
        }
        age(&path, 40);
        b.places.push((label.to_owned(), name));
    }
    let origin = format!("file:///{}", forward(&b.dirs.harness().join("origin.git")));
    b.git(&["clone", "-q", &origin, &forward(&elsewhere)]);
    age(&elsewhere, 40);
    let name = b.next_name();
    junction(&b.worktrees().join(&name), &elsewhere);
    b.places.push(("link-to-a-clone".to_owned(), name));

    let before = b.left();
    let log = b.run(&[], &[]);
    assert_as_recorded(&b, "every", &before, &log);
    let expected = &recording()["cases"]["every"]["expected"];
    for (folder, name) in [(&outside, "outside"), (&elsewhere, "elsewhere")] {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            json!(names).to_string().replace(".ryuzi", ".claude"),
            expected[name].to_string()
        );
    }
    assert_eq!(log.last().map(String::as_str), Some(ENDED));
}

/// Without a remote, the commit a worktree was made from tells that nothing was committed in it;
/// one whose commit nothing else has any more stays here.
#[test]
fn without_a_remote_the_commit_it_was_made_from_decides() {
    let mut b = Bench::new(false);
    b.agent("old");
    b.changed("no-base", |b, path| {
        fs::remove_file(b.own(path).join("RYUZI_BASE")).unwrap()
    });
    // The seeds of these names are as `old` in this case of the recording.
    b.agent("moved-main");
    let before = b.left();
    let log = b.run(&[], &[]);
    let after = b.left();
    let expected = &recording()["cases"]["local-only"]["expected"]["places"];
    for label in ["old", "no-base", "moved-main"] {
        assert_eq!(after[label], expected[label], "{label}: {log:#?}");
    }
    assert_eq!(after["no-base"], before["no-base"]);

    let mut b = Bench::new(false);
    b.git(&["commit", "-q", "--allow-empty", "-m", "dropped later"]);
    b.head = b.git(&["rev-parse", "HEAD"]).trim().to_owned();
    b.agent("base-dropped");
    b.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let before = b.left();
    let log = b.run(&[], &[]);
    assert_as_recorded(&b, "dropped", &before, &log);
}

/// AC4: the cleanup starts only some seconds after the launch, and a run that ends before does not
/// wait for it (short). The next one has it still to do.
#[test]
fn a_run_that_ends_first_leaves_the_cleanup_to_the_next() {
    let b = Bench::pair();
    let before = b.left();
    let launch = b.launch(&[], &[("RYUZI_TEST_WORKTREE_CLEANUP_DELAY_MS", "600000")]);
    launch.end();
    assert_eq!(b.left(), before);
    assert_eq!(b.last(), None);
    assert_as_recorded(&b, "short", &before, &[]);

    // The delay without the variable of the tests.
    let mut launch = b.launch(&[], &[("RYUZI_TEST_WORKTREE_CLEANUP_DELAY_MS", "")]);
    launch.wait_for("the cleanup", |launch| !launch.lines().is_empty());
    assert!(launch.started.elapsed() >= Duration::from_secs(5));
    launch.wait_for("its end", |launch| {
        launch.lines().iter().any(|line| line == ENDED)
    });
    launch.end();
    assert!(!b.path("old").exists());
}

/// AC3: only a trusted repository is cleaned up; the comparator's print mode does not ask
/// (untrusted).
#[test]
fn an_untrusted_repository_is_not_cleaned_up() {
    let b = Bench::pair();
    let trust = fs::read(state_file(&b.dirs)).unwrap();
    fs::write(state_file(&b.dirs), "{}").unwrap();
    let before = b.left();
    let log = b.run(&[], &[]);
    assert_eq!(b.left(), before);
    assert_eq!(
        (b.last(), log),
        (None, vec![format!("{NONE}the repository is not trusted.")])
    );
    // It is that alone: once the person trusts it, the old one goes.
    fs::write(state_file(&b.dirs), trust).unwrap();
    b.run(&[], &[]);
    assert!(!b.path("old").exists() && b.path("young").exists());
}

/// A worktree another process works in stays whole; the comparator deletes its files (occupied).
/// So does one that a Session entered from elsewhere, which its registration tells of.
#[test]
fn a_worktree_somebody_works_in_stays_whole() {
    let mut b = Bench::new(true);
    let path = b.agent("occupied");
    let entered = b.agent("entered");
    let before = b.left();
    b.agent("old");
    let mut worker = Command::new("cmd")
        .args(["/D", "/Q", "/K", "rem"])
        .current_dir(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // This test's process stands in for the other shell.
    let pid = std::process::id();
    let session = json!({
        "pid": pid, "sessionId": "0c12c12c-0000-4000-8000-000000000100", "cwd": entered,
        "startedAt": 1, "kind": "interactive",
    });
    let sessions = b.dirs.dir("config").join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let session = session.to_string();
    fs::write(sessions.join(format!("{pid}.json")), session).unwrap();
    let log = b.run(&[], &[]);
    let after = b.left();
    drop(worker.stdin.take());
    worker.wait().unwrap();
    for label in ["occupied", "entered"] {
        assert_eq!(after[label], before[label], "{log:#?}");
    }
    assert_eq!(after["old"]["folder"], json!(false), "{log:#?}");
    assert!(log
        .iter()
        .any(|line| line.ends_with("a Session works in it.")));
    assert_eq!(b.git_in(&path, &["status", "--porcelain"]), "");
    assert!(b.last().is_some());
}

/// A person may go into a worktree that was kept for them and start there: print mode registers no
/// Session, and its own cleanup leaves the folder it works in.
#[test]
fn a_run_in_an_agents_worktree_keeps_it() {
    let mut b = Bench::new(true);
    let path = b.agent("entered");
    let before = b.left();
    b.agent("old");
    let log = b.launch_in(&path, &[], &[]).cleaned();
    let after = b.left();
    assert_eq!(after["entered"], before["entered"], "{log:#?}");
    assert_eq!(after["old"]["folder"], json!(false), "{log:#?}");
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let told = |line: &String| line.contains(&name) && line.ends_with("a Session works in it.");
    assert!(log.iter().any(told), "{log:#?}");
}

/// At most once a day for each repository (swept-lately, swept-long-ago).
#[test]
fn a_repository_is_cleaned_up_once_a_day() {
    for (case, hours) in [("swept-lately", 1), ("swept-long-ago", 25)] {
        let b = Bench::pair();
        let before = b.left();
        let last = now_ms() - hours * 60 * 60 * 1000;
        let key = forward(&b.dirs.workspace);
        fs::write(b.record(), json!({&key: last, "elsewhere": 1}).to_string()).unwrap();
        let started = now_ms();
        let log = b.run(&[], &[]);
        let expected = &recording()["cases"][case]["expected"];
        assert_eq!(json!(b.left()), expected["places"], "{log:#?}");
        let record: Value = serde_json::from_slice(&fs::read(b.record()).unwrap()).unwrap();
        assert_eq!(record["elsewhere"], 1);
        if case == "swept-lately" {
            assert_eq!((b.left(), b.last()), (before, Some(last)));
            continue;
        }
        assert!((started..=now_ms()).contains(&b.last().unwrap()));
        // The next launch leaves what is old by then.
        age(&b.path("young"), 40);
        let before = b.left();
        let log = b.run(&[], &[]);
        assert_eq!(b.left(), before);
        assert_eq!(log, [format!("{NONE}the last one is less than a day ago.")]);
    }
}

/// A record that cannot be read as one, or that names a time to come since the clock was wrong,
/// tells of no cleanup and is written anew. One that cannot be written is told of, since every
/// start has the cleanup to do again then.
#[test]
fn a_record_that_is_wrong_stops_no_cleanup() {
    let mut b = Bench::pair();
    let key = forward(&b.dirs.workspace);
    let (day, now) = (24 * 60 * 60 * 1000, now_ms());
    for (label, wrong) in [
        ("old", "{\"".to_owned()),
        ("later", json!({ &key: now + 10 * day }).to_string()),
    ] {
        fs::write(b.record(), wrong).unwrap();
        let path = match label {
            "old" => b.path(label),
            _ => b.agent(label),
        };
        let log = b.run(&[], &[]);
        assert!(!path.exists(), "{label}: {log:#?}");
        assert!((now..=now_ms()).contains(&b.last().unwrap()), "{label}");
    }

    let last = now - 2 * day;
    fs::write(b.record(), json!({ key: last }).to_string()).unwrap();
    let record = b.record();
    let fixed = |fixed| {
        let mut permissions = fs::metadata(&record).unwrap().permissions();
        permissions.set_readonly(fixed);
        fs::set_permissions(&record, permissions).unwrap();
    };
    fixed(true);
    let path = b.agent("older");
    let log = b.run(&[], &[]);
    fixed(false);
    assert!(!path.exists(), "{log:#?}");
    assert_eq!(b.last(), Some(last));
    let told = |line: &&String| line.contains("could not be recorded");
    assert_eq!(log.iter().filter(told).count(), 1, "{log:#?}");
    assert_eq!(log.last().map(String::as_str), Some(ENDED));
}

/// `cleanupPeriodDays` says what is old (period-10); while it is no valid number, nothing is
/// (period-0). A run that keeps no Session cleans up too (no-persistence).
#[test]
fn the_period_is_the_setting_of_the_user() {
    for (case, settings, more) in [
        ("period-10", "{\"cleanupPeriodDays\": 10}", &[][..]),
        ("period-0", "{\"cleanupPeriodDays\": 0}", &[]),
        ("no-persistence", "{}", &["--no-session-persistence"]),
    ] {
        let b = Bench::pair();
        fs::write(b.dirs.dir("config").join("settings.json"), settings).unwrap();
        let log = b.run(more, &[]);
        let expected = &recording()["cases"][case]["expected"];
        assert_eq!(json!(b.left()), expected["places"], "{case}: {log:#?}");
        assert_eq!(json!(b.last().is_some()), expected["swept"], "{case}");
    }
}

/// AC4: a git that does not answer holds up neither the reply nor the exit, shows nothing, and ends
/// with the run.
#[test]
fn a_git_that_does_not_answer_holds_nothing_up() {
    let mut b = Bench::new(true);
    let begun = b.dirs.harness().join("begun.txt");
    let filter = format!("echo begun >> '{}'; sleep 600", forward(&begun));
    b.changed("old", |b, path| {
        // The filter is this worktree's alone: the run asks git about the main checkout too.
        b.git(&["config", "extensions.worktreeConfig", "true"]);
        b.git_in(
            path,
            &["config", "--worktree", "filter.slow.clean", &filter],
        );
        put(
            &b.dirs.workspace.join(".git/info/attributes"),
            "README.md filter=slow\n",
        );
        // git reads the file again, through the filter.
        put(&path.join("README.md"), "probe\r\n");
    });
    let before = b.left();
    let mut launch = b.launch(&[], &[]);
    launch.wait_for("git's question", |_| begun.is_file());
    let took = launch.end();
    assert!(took < Duration::from_secs(20), "{took:?}");
    assert_eq!((b.left(), b.last()), (before, None));
    // Nothing goes on in the worktree: it can be moved.
    let path = b.path("old");
    let moved = path.with_file_name("moved");
    let started = Instant::now();
    while fs::rename(&path, &moved).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "somebody still works there"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

/// A process that is ended in the middle of a removal leaves a worktree that git lists where it is,
/// and the next run goes on with it.
#[test]
fn a_run_that_is_ended_in_the_middle_is_gone_on_with() {
    let mut b = Bench::new(true);
    let path = b.changed("old", |_, path| {
        for folder in 0..40 {
            let folder = path.join("ignored").join(folder.to_string());
            fs::create_dir_all(&folder).unwrap();
            for file in 0..50 {
                fs::write(folder.join(file.to_string()), "x").unwrap();
            }
        }
    });
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let aside = path.with_file_name(format!(".removing-{name}"));
    let mut launch = b.launch(&[], &[]);
    launch.wait_for("the removal", |_| aside.exists());
    drop(launch);
    let listed = |b: &Bench| b.git(&["worktree", "list", "--porcelain"]);
    // What git was told goes through, whoever asked for it.
    let started = Instant::now();
    while aside.exists() && !listed(&b).contains(&forward(&aside)) {
        assert!(started.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(b.last(), None);
    let log = b.run(&[], &[]);
    assert!(!aside.exists() && !path.exists(), "{log:#?}");
    assert_eq!(listed(&b).matches("worktree ").count(), 1);
    assert_eq!(
        b.git(&["branch", "--format=%(refname:short)"]).trim(),
        "main"
    );
    assert!(b.last().is_some());
}

/// Two runs that start together: the old worktree goes once, and what must stay does.
#[test]
fn two_runs_at_once_clean_up_once() {
    let b = Bench::pair();
    let before = b.left();
    let mut runs = [b.launch(&[], &[]), b.launch(&[], &[])];
    for run in &mut runs {
        run.wait_for("the end of the cleanup", |launch| {
            let lines = launch.lines();
            (lines.iter()).any(|line| line == ENDED || line.starts_with(NONE))
        });
    }
    let logs = runs.each_ref().map(Launch::lines);
    for run in runs {
        run.end();
    }
    let after = b.left();
    assert_eq!(after["old"]["folder"], json!(false), "{logs:#?}");
    assert_eq!(after["old"]["branch"], json!(false));
    assert_eq!(after["young"], before["young"]);
    let removed = logs
        .iter()
        .flatten()
        .filter(|line| line.starts_with("Removed"));
    assert_eq!(removed.count(), 1, "{logs:#?}");
}
