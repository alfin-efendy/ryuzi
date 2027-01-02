//! `rm <id>` at seam AS4 (ticket f12-background-and-delegated-work/23): a temporary profile and
//! git repository, the piped launches and `rm`, and what is left of jobs, journals, processes,
//! worktrees and branches, against tests/fixtures/background/rm-piped.json,
//! bg-worktree-permission.json and remove-dirty-sibling-120x40.json. The recorded names are
//! Ryuzi's (ADR 0003, ADR 0004, ADR 0005). The two consent options are read from the reference's
//! source and not measured (chunk-06334fgv.js `cRc` and its help, chunk-yw9syv6a.js `uMe`).

use super::*;
use ryuzi_engine::adapters::output::daemon::{self, Profile, Rm};
use ryuzi_engine::domain::removal::{Consent, Removed};
use std::time::SystemTime;

#[path = "remove/settled.rs"]
mod settled;
#[path = "remove/view.rs"]
mod view;

const REMOVED: &str = include_str!("../../../../tests/fixtures/background/rm-piped.json");
const PERMISSION: &str =
    include_str!("../../../../tests/fixtures/background/bg-worktree-permission.json");
const SIBLING: &str =
    include_str!("../../../../tests/fixtures/background/remove-dirty-sibling-120x40.json");

const USAGE: &str = "Usage: ryuzi rm <id> [--discard-unpushed <commit>@<worktree-id>] \
                     [--force-remove-worktree <worktree-id>]\n";

/// The recorded text with Ryuzi's names and each `{name}` of `values` replaced.
fn said(text: &Value, values: &[(&str, &str)]) -> String {
    let mut text = ryuzi(text).replace("CLAUDE_CODE_", "RYUZI_");
    for (name, value) in values {
        text = text.replace(name, value);
    }
    text
}

/// Requires `run` to have said what `case` records.
fn matches(run: &Run, case: &Value, values: &[(&str, &str)]) {
    let stdout = said(&case["stdoutUtf8"], values);
    let stderr = said(&case["stderrUtf8"], values);
    assert_eq!(run.stdout, stdout, "{}", run.stderr);
    assert_eq!(run.stderr, stderr, "{}", run.stdout);
    let exit = case["exitCode"].as_i64().map(|code| code as i32);
    assert_eq!(run.status.code(), exit);
}

/// Requires `run` to have printed `stdout` alone and exited with `code`.
fn printed_(run: &Run, code: i32, stdout: &str) {
    assert_eq!(run.stdout, stdout, "{}", run.stderr);
    assert_eq!((run.status.code(), run.stderr.as_str()), (Some(code), ""));
}

/// Requires `run` to have refused with `stderr` alone.
fn refused(run: &Run, stderr: &str) {
    assert_eq!(run.stderr, stderr, "{}", run.stdout);
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
}

/// A seeded probe whose Workspace is a git repository with one commit on `main` and no remote,
/// with git on the PATH of every run and no git configuration of the machine's user.
pub(super) struct Repo {
    pub(super) probe: Probe,
    path: String,
}

impl Repo {
    fn new() -> Repo {
        Repo::with_base("BG_BASE\n")
    }

    /// The repository whose commit holds base.txt with `text`.
    pub(super) fn with_base(text: &str) -> Repo {
        let repo = Repo::without_git();
        let ws = repo.probe.workspace.clone();
        repo.git(&ws, &["init", "-q", "-b", "main"]);
        repo.git(&ws, &["config", "user.name", "Probe"]);
        repo.git(&ws, &["config", "user.email", "probe@example.invalid"]);
        repo.git(&ws, &["config", "core.autocrlf", "false"]);
        repo.commit(&ws, "base.txt", text, "base");
        repo
    }

    /// A probe with git on its PATH whose Workspace is no repository.
    pub(super) fn without_git() -> Repo {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let git = super::worktree::git_folder();
        Repo {
            probe: Probe::seeded(),
            path: format!(r"{system}\System32;{system};{}", git.display()),
        }
    }

    /// The environment git runs in, for the test and for Ryuzi.
    pub(super) fn environment<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("PATH", &self.path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("GIT_TERMINAL_PROMPT", "0")
    }

    /// Runs git in `dir` and returns its stdout.
    pub(super) fn git(&self, dir: &Path, args: &[&str]) -> String {
        let mut command = Command::new(super::worktree::git_folder().join("git.exe"));
        command.args(args).current_dir(dir);
        let output = self.environment(&mut command).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {stderr}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub(super) fn commit(&self, dir: &Path, file: &str, text: &str, message: &str) {
        fs::write(dir.join(file), text).unwrap();
        self.git(dir, &["add", file]);
        self.git(dir, &["commit", "-q", "-m", message]);
    }

    fn head(&self, dir: &Path) -> String {
        self.git(dir, &["rev-parse", "HEAD"]).trim().to_owned()
    }

    pub(super) fn worktrees(&self) -> Vec<String> {
        let listed = self.git(&self.probe.workspace, &["worktree", "list", "--porcelain"]);
        listed.trim_end().lines().map(str::to_owned).collect()
    }

    pub(super) fn branches(&self) -> Vec<String> {
        let listed = self.git(&self.probe.workspace, &["branch", "--list"]);
        listed
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect()
    }

    /// The folder of the worktree `name` that `-w` makes.
    fn worktree(&self, name: &str) -> PathBuf {
        let folder = self.probe.workspace.join(".ryuzi").join("worktrees");
        folder.join(name)
    }

    pub(super) fn run(&self, cwd: &Path, args: &[&str], mock: &MockProvider) -> Run {
        let mut command = self.probe.command(cwd, args, mock);
        self.environment(&mut command);
        run(command)
    }

    pub(super) fn client(&self, args: &[&str], mock: &MockProvider) -> Run {
        self.run(&self.probe.workspace, args, mock)
    }

    /// Launches `args` in the Workspace and returns the short id once the Session is idle.
    fn idle(&self, args: &[&str], mock: &MockProvider, owned: &mut Owned) -> String {
        let launch = self.client(args, mock);
        owned.record();
        assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
        let short = short_of(&launch.stdout);
        idle_session(&self.probe, &short, owned);
        short
    }

    /// [`Repo::idle`] for a Session in the worktree `name`, then stopped.
    fn stopped(&self, name: &str, mock: &MockProvider, owned: &mut Owned) -> String {
        let short = self.idle(&["--bg", "-w", name, "Say hello."], mock, owned);
        let stop = self.client(&["stop", &short], mock);
        assert_eq!(stop.status.code(), Some(0), "{}", stop.stderr);
        short
    }
}

/// Waits until the Session of `short` is idle and returns its registration.
pub(super) fn idle_session(probe: &Probe, short: &str, owned: &mut Owned) -> Value {
    let record = wait_for(Duration::from_secs(90), "an idle Session", || {
        (probe.session(short)).filter(|record| record["status"] == "idle")
    });
    owned.record();
    record
}

/// The pid and start time of the registered Session process.
fn process_of(registration: &Value) -> (u32, u64) {
    let pid = number(&registration["pid"]) as u32;
    (pid, processes::started(pid).expect("the Session's process"))
}

/// The id of the worktree and the commit a refusal offers to discard.
fn offered(stdout: &str) -> (String, String) {
    let pin = stdout.split("--discard-unpushed ").nth(1).unwrap().trim();
    let (head, worktree) = pin.split_once('@').unwrap();
    (head.to_owned(), worktree.to_owned())
}

/// The kept message for the job `short` whose worktree is at `wt`, with its two lines.
fn kept(short: &str, wt: &Path, lines: [&str; 2]) -> String {
    format!(
        "kept {short} — its worktree is still at “{}”\n  {}\n  {}\n",
        wt.display(),
        lines[0],
        lines[1]
    )
}

/// AC1 at AS4 against rm-piped.json `expected` and `negativePaths`: `rm` removes a stopped, a
/// crashed and a running Session's job, ends the processes, keeps each conversation and leaves
/// the listings and `logs` without them; a missing id, an unknown one, a removed one and the
/// disabled agent view are refused.
#[test]
fn rm_ends_and_removes_stopped_crashed_and_running_jobs() {
    let fixture = recorded(REMOVED);
    let expected = &fixture["expected"];
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.held_mock();

    let negative = &fixture["negativePaths"];
    for case in [&negative[0], &negative[1]] {
        let argv = words(&case["argv"]);
        matches(&probe.client(&argv, &mock), case, &[]);
    }
    let mut disabled = probe.command(&probe.workspace, &words(&negative[2]["argv"]), &mock);
    disabled.env("RYUZI_DISABLE_AGENT_VIEW", "1");
    matches(&run(disabled), &negative[2], &[]);
    assert!(
        !probe.exists("daemon.lock"),
        "a refused rm started a service"
    );

    let turn = |prompt: &str, owned: &mut Owned| {
        let asked = main_requests(&mock).len();
        let launch = probe.bg(&["--bg", prompt], &mock);
        owned.record();
        let short = short_of(&launch.stdout);
        wait_for(Duration::from_secs(60), "the Turn's request", || {
            (main_requests(&mock).len() > asked).then_some(())
        });
        short
    };
    let stopped = turn("First task.", &mut owned);
    mock.tick(100);
    idle_session(&probe, &stopped, &mut owned);
    probe.answers(&["stop", &stopped], &mock, &format!("stopped {stopped}\n"));
    let crashed = turn("Fourth task.", &mut owned);
    mock.tick(100);
    idle_session(&probe, &crashed, &mut owned);
    let running = turn("Third task.", &mut owned);
    let service = service_of(&probe);

    // The crashed Session: its process is ended from outside, and `rm` comes before the restart.
    let tree = Tree::record(&probe, &crashed, &mut owned);
    assert!(processes::end_with(tree.shell.0, tree.shell.1, 222));
    wait_for(Duration::from_secs(30), "the crash", || {
        (probe.job(&crashed)["state"] == "crashed").then_some(())
    });
    tree.gone();
    let live = Tree::record(&probe, &running, &mut owned);
    let cases = [
        (&stopped, &expected["stopped"], None),
        (&crashed, &expected["crashed"], None),
        (&running, &expected["running"], Some(&live)),
    ];
    for (short, case, tree) in cases {
        let session = session_of(&probe, short);
        matches(
            &probe.client(&["rm", short], &mock),
            case,
            &[("{short}", short)],
        );
        if let Some(tree) = tree {
            for (pid, started) in [tree.shell, tree.console, tree.worker] {
                assert!(
                    processes::ends_within(pid, started, Duration::from_secs(1)),
                    "{pid} still runs a second after rm"
                );
            }
        }
        assert!(!probe.exists(&format!("jobs/{short}")), "the job is left");
        assert!(probe.journal(&session).is_some(), "the journal is gone");
        assert!(probe.session(short).is_none(), "the registration is left");
    }
    let log = fs::read_to_string(probe.profile.join("daemon.log")).unwrap();
    for short in [&crashed, &running] {
        assert!(
            log.contains(&format!("bg settled {short} (killed)")),
            "{log}"
        );
    }

    let after = &expected["afterRemoval"];
    let agents = probe.client(&["agents", "--json", "--all"], &mock);
    assert_eq!(agents.stdout, "[]\n");
    for short in [&stopped, &crashed, &running] {
        let values = [("{short}", short.as_str())];
        matches(
            &probe.client(&["rm", short], &mock),
            &after["rmAgain"],
            &values,
        );
        matches(
            &probe.client(&["logs", short], &mock),
            &after["logs"],
            &values,
        );
    }
    service_gone(&probe, service);
    owned.end();
}

/// AC2 and the rmRunning edge at AS4 against bg-worktree-permission.json `expected.stopWaiting`,
/// `rmDirty`, `rmClean` and `rmRunning` and remove-dirty-sibling-120x40.json `expected`: `rm`
/// keeps a stopped job whose worktree has an untracked file, with its files and branch; the
/// confirmed removal, which the agent view asks for in the recording (its keys are F02's),
/// deletes that worktree and branch and leaves the sibling's files, branch, lock and process; the
/// removed conversation goes on in the Workspace; a clean one, and a running one, are removed
/// with their worktrees and branches.
#[test]
fn rm_keeps_a_dirty_worktree_and_touches_no_sibling() {
    let permission = recorded(PERMISSION);
    let sibling = recorded(SIBLING);
    let recorded = &permission["expected"];
    let expected = &sibling["expected"];
    let repo = Repo::new();
    let mut owned = Owned::new(&repo.probe);
    let mock = repo.probe.mock();

    // Without the recorded `--model`, which `--bg` does not take yet: the environment names the
    // same Model.
    let launches = &expected["background"];
    let shorts: Vec<String> = (launches.as_array().unwrap().iter())
        .map(|launch| {
            let argv = words(&launch["argv"]);
            assert_eq!(argv[..2], ["--model", MAIN_MODEL]);
            repo.idle(&argv[2..], &mock, &mut owned)
        })
        .collect();
    let [drop, keep] = &shorts[..] else {
        panic!("two launches")
    };
    let (drop_id, keep_id) = (session_of(&repo.probe, drop), session_of(&repo.probe, keep));
    let (wt_drop, wt_keep) = (repo.worktree("drop-probe"), repo.worktree("keep-probe"));
    let keeper = idle_session(&repo.probe, keep, &mut owned);
    let keeper = process_of(&keeper);
    let service = service_of(&repo.probe);

    // expected.stopDrop: the stopped Session's worktree stays.
    let drop_text = wt_drop.to_string_lossy().into_owned();
    let values = [("{short}", drop.as_str()), ("{wt2}", drop_text.as_str())];
    matches(
        &repo.client(&["stop", drop], &mock),
        &recorded["stopWaiting"],
        &values,
    );
    fs::write(wt_drop.join("dirty.txt"), "DROP_DIRTY\n").unwrap();
    fs::write(wt_keep.join("sibling.txt"), "SIBLING_KEEP\n").unwrap();

    // expected.rmRefused: nothing is deleted.
    let before = (repo.worktrees(), repo.branches(), repo.probe.job(drop));
    matches(
        &repo.client(&["rm", drop], &mock),
        &recorded["rmDirty"],
        &values,
    );
    assert_eq!(
        (repo.worktrees(), repo.branches(), repo.probe.job(drop)),
        before
    );
    assert_eq!(
        fs::read_to_string(wt_drop.join("dirty.txt")).unwrap(),
        "DROP_DIRTY\n"
    );
    let listed: Value =
        serde_json::from_str(&repo.client(&["agents", "--json", "--all"], &mock).stdout).unwrap();
    assert_eq!(listed[0]["id"], drop.as_str(), "{listed}");
    assert_eq!(listed[0]["state"], "stopped");
    assert_eq!(
        listed[0]["cwd"],
        json!(repo.probe.workspace.to_string_lossy())
    );
    assert_eq!(listed[1]["id"], keep.as_str(), "{listed}");

    // The confirmed removal, by the operation the agent view's second Ctrl+X asks for.
    let consent = Consent {
        confirmed: true,
        ..Consent::default()
    };
    let outcome = daemon::remove(&Profile::at(&repo.probe.profile), drop, &consent);
    assert_eq!(
        outcome,
        Rm::Removed(drop.clone(), Removed::Worktree(drop_text.clone()))
    );
    let after = &expected["afterRemove"];
    let slash = repo.probe.workspace.to_string_lossy().replace('\\', "/");
    let head = repo.head(&repo.probe.workspace);
    let pid = keeper.0.to_string();
    let lines: Vec<String> = (after["worktrees"]["lines"].as_array().unwrap().iter())
        .map(|line| {
            let values = [
                ("{wsFwd}", slash.as_str()),
                ("{sha}", &head),
                ("{keepPid}", &pid),
            ];
            said(line, &values)
        })
        .collect();
    assert_eq!(repo.worktrees(), lines);
    let branches: Vec<&str> = words(&after["branches"]["lines"]);
    assert_eq!(repo.branches(), branches);
    assert!(!wt_drop.exists() && !wt_drop.join("dirty.txt").exists());
    assert!(wt_keep.join("sibling.txt").is_file() && wt_keep.join("base.txt").is_file());
    assert!(processes::running(keeper.0, keeper.1), "the sibling ended");
    let listed: Value =
        serde_json::from_str(&repo.client(&["agents", "--json", "--all"], &mock).stdout).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed[0]["id"], keep.as_str());
    assert_eq!(number(&listed[0]["pid"]), u64::from(keeper.0));

    // expected.resumeKeep: the sibling runs on in the background, so its conversation is not
    // taken from the folder it works in. Ryuzi refuses in words of its own (the ledger's R46).
    let resume = &expected["resumeKeep"];
    let argv: Vec<String> = (words(&resume["argv"]).iter())
        .map(|word| word.replace("{keepS}", &keep_id))
        .collect();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let journal = repo.probe.journal(&keep_id).unwrap();
    let refused_resume = repo.run(&wt_keep, &argv, &mock);
    assert_eq!(
        refused_resume.status.code(),
        Some(1),
        "{}",
        refused_resume.stdout
    );
    assert!(
        refused_resume.stderr.contains(&keep_id),
        "{}",
        refused_resume.stderr
    );
    assert_eq!(refused_resume.stdout, "");
    assert_eq!(repo.probe.journal(&keep_id).unwrap(), journal);
    assert!(processes::running(keeper.0, keeper.1));

    // expected.resumeDrop: the removed Session's conversation is kept and goes on under its id
    // in the Workspace. The recording resumes it with `-p`, which Ryuzi answers with its
    // history-transfer question for a conversation a shell sent (the ledger's R47 and R46), so
    // the background resume shows it.
    let again = repo.client(&["--bg", "--resume", &drop_id, "RESUME_DROP"], &mock);
    owned.record();
    assert_eq!(again.status.code(), Some(0), "{}", again.stderr);
    assert_eq!(&short_of(&again.stdout), drop);
    assert_eq!(session_of(&repo.probe, drop), drop_id);
    idle_session(&repo.probe, drop, &mut owned);
    wait_for(Duration::from_secs(60), "the resumed Turn", || {
        let journal = repo.probe.journal(&drop_id)?;
        journal.contains("RESUME_DROP").then_some(())
    });
    assert!(!wt_drop.exists(), "the removed worktree is back");
    let removed = format!("removed {drop}\n");
    printed_(&repo.client(&["rm", drop], &mock), 0, &removed);

    // conditions.cleanup and expected.rmClean for the sibling.
    let keep_text = wt_keep.to_string_lossy().into_owned();
    let values = [("{short}", keep.as_str()), ("{wt2}", keep_text.as_str())];
    matches(
        &repo.client(&["stop", keep], &mock),
        &recorded["stopWaiting"],
        &values,
    );
    fs::remove_file(wt_keep.join("sibling.txt")).unwrap();
    matches(
        &repo.client(&["rm", keep], &mock),
        &recorded["rmClean"],
        &values,
    );
    assert!(!wt_keep.exists());
    assert_eq!(repo.branches(), ["* main"]);

    // expected.rmRunning: the Session's processes end, then its worktree and branch go.
    let running = repo.idle(&["--bg", "-w", "c12wt", "Say hello."], &mock, &mut owned);
    let process = process_of(&idle_session(&repo.probe, &running, &mut owned));
    let wt = repo.worktree("c12wt");
    fs::create_dir(wt.join("marker")).unwrap();
    let text = wt.to_string_lossy().into_owned();
    let values = [("{short}", running.as_str()), ("{wt}", text.as_str())];
    matches(
        &repo.client(&["rm", &running], &mock),
        &recorded["rmRunning"],
        &values,
    );
    assert!(processes::ends_within(
        process.0,
        process.1,
        Duration::from_secs(5)
    ));
    assert!(!wt.exists());
    assert_eq!(repo.branches(), ["* main"]);
    assert_eq!(repo.worktrees().len(), 3, "{:?}", repo.worktrees());
    let listed = repo.client(&["agents", "--json", "--all"], &mock);
    assert_eq!(listed.stdout, "[]\n");
    service_gone(&repo.probe, service);
    owned.end();
}

/// AC3 at AS4, read from source and not measured: unpushed commits keep the job with the discard
/// pinned to that commit and worktree; a stale commit, another worktree's id and the forced
/// removal discard nothing; uncommitted tracked changes, a submodule's too, withhold the forced
/// removal; the matching discard removes the worktree, its uncommitted files (its help says so)
/// and the branch.
#[test]
fn rm_keeps_unpushed_work_until_the_discard_it_offered() {
    let repo = Repo::new();
    let module = repo.probe.workspace.with_file_name("module");
    fs::create_dir(&module).unwrap();
    repo.git(&module, &["init", "-q", "-b", "main"]);
    repo.git(&module, &["config", "user.name", "Probe"]);
    repo.git(&module, &["config", "user.email", "probe@example.invalid"]);
    repo.commit(&module, "inner.txt", "inner\n", "inner");
    let source = module.to_string_lossy().replace('\\', "/");
    let allow = ["-c", "protocol.file.allow=always"];
    let add = [allow[0], allow[1], "submodule", "-q", "add", &source, "sub"];
    repo.git(&repo.probe.workspace, &add);
    repo.git(&repo.probe.workspace, &["commit", "-q", "-m", "module"]);
    let mut owned = Owned::new(&repo.probe);
    let mock = repo.probe.mock();
    let short = repo.stopped("work", &mock, &mut owned);
    let service = service_of(&repo.probe);
    let wt = repo.worktree("work");
    let update = [allow[0], allow[1], "submodule", "-q", "update", "--init"];
    repo.git(&wt, &update);
    repo.commit(&wt, "work.txt", "one\n", "add work");

    let rm = |args: &[&str]| {
        let args: Vec<&str> = ["rm", short.as_str()].iter().chain(args).copied().collect();
        repo.client(&args, &mock)
    };
    let unpushed = |head: &str, id: &str, count: usize, subject: &str| {
        let more = count - 1;
        kept(
            &short,
            &wt,
            [
                &format!(
                    "{count} unpushed commits on “worktree-work”: {} “{subject}” and {more} more. \
                     They exist on no remote, so deleting the worktree would lose them.",
                    &head[..7]
                ),
                &format!(
                    "push them and run 'ryuzi rm {short}' again, or discard the worktree and its \
                     commits: ryuzi rm {short} --discard-unpushed {head}@{id}"
                ),
            ],
        )
    };
    let first = repo.head(&wt);
    let refusal = rm(&[]);
    let (head, id) = offered(&refusal.stdout);
    assert_eq!(head, first);
    assert!(
        id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()),
        "{id}"
    );
    // No remote: the base commits count too.
    printed_(&refusal, 1, &unpushed(&first, &id, 3, "add work"));
    let job = repo.probe.job(&short);

    let option = |name: &str, value: &str| {
        format!("option '{name}' takes the {value} value shown by a previous 'ryuzi rm <id>' refusal\n{USAGE}")
    };
    let discard = option("--discard-unpushed", "<commit>@<worktree-id>");
    let force = option("--force-remove-worktree", "<worktree-id>");
    for wrong in [
        &["--discard-unpushed", "nonsense"][..],
        &["--discard-unpushed"],
    ] {
        refused(&rm(wrong), &discard);
    }
    let short_commit = format!("--discard-unpushed={}@{id}", &first[..7]);
    refused(&rm(&[&short_commit]), &discard);
    refused(&rm(&["--force-remove-worktree", "nonsense"]), &force);
    refused(
        &rm(&["--keep"]),
        &format!("unknown option '--keep'\n{USAGE}"),
    );

    // A changed HEAD: the old pin discards nothing and the new commit is offered.
    repo.commit(&wt, "work.txt", "two\n", "more work");
    let second = repo.head(&wt);
    let stale = format!("{first}@{id}");
    printed_(
        &rm(&["--discard-unpushed", &stale]),
        1,
        &unpushed(&second, &id, 4, "more work"),
    );
    // Another worktree: its id does not match, whatever the commit.
    let other = format!("{second}@{}", "0".repeat(32));
    printed_(
        &rm(&["--discard-unpushed", &other]),
        1,
        &unpushed(&second, &id, 4, "more work"),
    );
    // The forced removal discards no commit.
    printed_(
        &rm(&["--force-remove-worktree", &id]),
        1,
        &unpushed(&second, &id, 4, "more work"),
    );
    // Uncommitted changes in a submodule, then in a tracked file, keep it, also from the forced
    // removal.
    let dirty = kept(
        &short,
        &wt,
        [
            "The worktree has uncommitted changes. Deleting it would lose them.",
            &format!(
                "commit or stash them and run 'ryuzi rm {short}' again, or remove the session from \
                 'ryuzi agents' (ctrl+x twice) to discard them"
            ),
        ],
    );
    fs::write(wt.join("sub").join("inner.txt"), "changed\n").unwrap();
    printed_(&rm(&["--force-remove-worktree", &id]), 1, &dirty);
    repo.git(&wt.join("sub"), &["checkout", "-q", "--", "inner.txt"]);
    fs::write(wt.join("base.txt"), "changed\n").unwrap();
    printed_(&rm(&["--force-remove-worktree", &id]), 1, &dirty);
    assert_eq!(repo.probe.job(&short), job);
    assert_eq!(repo.head(&wt), second);
    assert!(repo.branches().contains(&"+ worktree-work".to_owned()));

    // The matching discard, in the `=` form and in any case.
    fs::write(wt.join("notes.txt"), "notes\n").unwrap();
    let pin = format!("--discard-unpushed={}@{id}", second.to_uppercase());
    let removed = format!("removed {short}\n  worktree: “{}”\n", wt.display());
    printed_(&rm(&[&pin]), 0, &removed);
    assert!(!wt.exists());
    assert_eq!(repo.branches(), ["* main"]);
    assert_eq!(repo.worktrees().len(), 3, "{:?}", repo.worktrees());
    assert!(!repo.probe.exists(&format!("jobs/{short}")));
    service_gone(&repo.probe, service);
    owned.end();
}

/// The lock of an ended Session stays on its worktree and names its process by an id that Windows
/// gives to another one later. A process that can be the one it names keeps the worktree, and one
/// that started after the lock was written does not (ADR 0087).
#[test]
fn rm_looks_past_a_lock_that_is_older_than_the_process_with_its_id() {
    let repo = Repo::new();
    let mut owned = Owned::new(&repo.probe);
    let mock = repo.probe.mock();
    let short = repo.stopped("work", &mock, &mut owned);
    let service = service_of(&repo.probe);
    let (ws, wt) = (&repo.probe.workspace, repo.worktree("work"));
    let path = wt.to_string_lossy();
    // The process of this test stands for the one that has the id now.
    let pid = std::process::id();
    let reason = format!("ryuzi session work (pid {pid})");
    repo.git(ws, &["worktree", "unlock", &path]);
    repo.git(ws, &["worktree", "lock", "--reason", &reason, &path]);
    let live = repo.client(&["rm", &short], &mock);
    assert_eq!(live.status.code(), Some(1), "{}", live.stderr);
    let running = format!("still running (pid {pid})");
    assert!(live.stdout.contains(&running), "{}", live.stdout);
    assert!(wt.exists());

    let lock = ws.join(".git").join("worktrees").join("work");
    let lock = fs::File::options().write(true).open(lock.join("locked"));
    let before = SystemTime::now() - Duration::from_secs(3600);
    lock.unwrap().set_modified(before).unwrap();
    let removed = format!("removed {short}\n  worktree: “{}”\n", wt.display());
    printed_(&repo.client(&["rm", &short], &mock), 0, &removed);
    assert!(!wt.exists());
    assert_eq!(repo.branches(), ["* main"]);
    service_gone(&repo.probe, service);
    owned.end();
}

/// AC3 at AS4, read from source and not measured: a removal that fails, because a file in the
/// worktree is held open, keeps the job and offers the forced removal, which needs the matching
/// worktree, fails while the file is held and then deletes the directory and keeps the branch.
#[test]
fn a_failed_removal_is_forced_only_with_its_worktree_id_and_keeps_the_branch() {
    let repo = Repo::new();
    let exclude = repo.probe.workspace.join(".git/info/exclude");
    fs::write(exclude, "$held.txt\n").unwrap();
    let mut owned = Owned::new(&repo.probe);
    let mock = repo.probe.mock();
    let short = repo.stopped("held", &mock, &mut owned);
    let service = service_of(&repo.probe);
    let wt = repo.worktree("held");
    // Listed before `.git`, so a removal that stops at it leaves the link to the repository.
    let held = wt.join("$held.txt");
    fs::write(&held, "held\n").unwrap();
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&held)
        .unwrap();
    let job = repo.probe.job(&short);
    let rm = |args: &[&str]| {
        let args: Vec<&str> = ["rm", short.as_str()].iter().chain(args).copied().collect();
        repo.client(&args, &mock)
    };

    let first = rm(&[]);
    assert_eq!(
        first.status.code(),
        Some(1),
        "{}{}",
        first.stdout,
        first.stderr
    );
    let id = first.stdout.split("--force-remove-worktree ").nth(1);
    let id = id.expect(&first.stdout).trim().to_owned();
    assert!(
        id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()),
        "{id}"
    );
    let force = format!("ryuzi rm {short} --force-remove-worktree {id}");
    // Ryuzi's own deletion failed, or git no longer lists the worktree.
    let retry = "close anything using the directory or fix its permissions, then retry: ";
    let anyway = "close anything still using the directory, then delete it anyway: ";
    let head = format!(
        "kept {short} — its worktree is still at “{}”\n",
        wt.display()
    );
    let failed = |run: &Run, why: &str, first: &str| {
        assert_eq!(run.status.code(), Some(1), "{}{}", run.stdout, run.stderr);
        let lines: Vec<&str> = run.stdout.lines().collect();
        assert_eq!(format!("{}\n", lines[0]), head);
        assert!(
            lines[1].starts_with("  Worktree not removed. "),
            "{}",
            run.stdout
        );
        assert!(lines[1].contains(why), "{}", run.stdout);
        assert!(
            lines[1].ends_with("The session stays until the directory is gone."),
            "{}",
            run.stdout
        );
        assert_eq!(lines[2], format!("  {first}{force}"));
        assert_eq!(lines.len(), 3);
    };
    failed(
        &first,
        "Git gave up its registration but couldn't delete the directory (",
        retry,
    );
    assert!(held.is_file() && wt.join(".git").is_file());

    // Another worktree's id does not force it.
    let other = "0".repeat(32);
    failed(
        &rm(&["--force-remove-worktree", &other]),
        "Git no longer has it registered as a worktree (its own .git still points at that \
         repository, the way a removal that failed partway leaves it)",
        anyway,
    );
    failed(
        &rm(&["--force-remove-worktree", &id]),
        "The directory could not be deleted (",
        retry,
    );
    assert_eq!(repo.probe.job(&short), job);
    drop(file);
    let removed = format!(
        "removed {short}\n  worktree directory deleted by force: “{}”\n  branch “worktree-held” \
         was left in the repository\n",
        wt.display()
    );
    printed_(&rm(&["--force-remove-worktree", &id]), 0, &removed);
    assert!(!wt.exists());
    assert_eq!(repo.branches(), ["* main", "  worktree-held"]);
    assert!(!repo.probe.exists(&format!("jobs/{short}")));
    service_gone(&repo.probe, service);
    owned.end();
}
