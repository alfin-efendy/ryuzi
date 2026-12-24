//! The git worktree a Session works in with `-w, --worktree [name]`, made with git as the
//! comparator makes it (fixtures/background/worktree-print.json and worktree-settings-print.json;
//! the commands by static reading of chunk-nxp9v23a.js): under `.ryuzi/worktrees` of the
//! repository, on branch `worktree-<folder>` reset to its base, with the `worktree` settings
//! applied, its base commit recorded and a git lock for the Session's process (ADR 0087). The
//! same layout for EnterWorktree, with a fresh branch and folder. ExitWorktree uses the worktrees git lists,
//! a lock taken off, what removal would discard and the removal itself
//! (fixtures/background/worktree-tools-print.json).

use std::env;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

#[cfg(windows)]
use crate::adapters::output::tools;
use crate::adapters::output::{files, process};
use crate::domain::worktree::{self, Settings};

pub(in crate::adapters::output) mod removal;

/// Why no worktree was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The working directory is in no git repository.
    NotARepository,
    /// The worktree could not be made; the reason, in the comparator's words where it has them.
    Creating(String),
}

/// A FETCH_HEAD younger than this means origin was fetched recently enough (chunk-nxp9v23a.js,
/// 86400000 ms, by static reading).
const FETCHED_LATELY: Duration = Duration::from_secs(86_400);

/// How long the refresh of a branch of origin that was fetched before may take: the reference
/// ends it after 5000 ms and goes on with the branch as it was (chunk-nxp9v23a.js, `timeout:ri`,
/// by static reading).
const REFRESH_LIMIT: Duration = Duration::from_secs(5);

/// How long the first fetch of the branch may take. The reference sets no limit for it there: its
/// runner's default of ten minutes applies (chunk-61syjq9n.js `rt`, `timeout:10*ce*ae`), and it
/// goes on with the local HEAD when the fetch fails.
const FIRST_FETCH_LIMIT: Duration = Duration::from_secs(600);

/// Makes the worktree for the Session of process `pid` in the repository that holds `working`,
/// named `name` or a generated name. Only -w reuses a branch (ADR 0087, taken).
pub fn create(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Made, Refusal> {
    add(working, name, settings, pid, false, worktree::lock_reason)
}

/// EnterWorktree can later remove what it made. Require a fresh branch and folder.
pub fn make(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Made, worktree::Unmade> {
    add(working, name, settings, pid, true, worktree::lock_reason).map_err(unmade)
}

/// The worktree `name` of an Agent call with isolation "worktree": as EnterWorktree's, fresh,
/// locked for the sub-agent (fixtures/background/subagent-worktree-print.json, fg-lock). The one
/// an earlier attempt of a resumed workflow's call left kept is entered again ([`enter_kept`]).
pub fn make_for_agent(
    working: &Path,
    name: &str,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Made, worktree::Unmade> {
    if let Some(kept) = enter_kept(working, name, pid) {
        return Ok(kept);
    }
    add(
        working,
        Some(name),
        settings,
        pid,
        true,
        worktree::agent_lock_reason,
    )
    .map_err(unmade)
}

/// The worktree `name` that is already there, locked for the agent, as the reference enters an
/// agent's existing worktree again (chunk-dy1shxyf.js `ie?.isolation`; the worktree's
/// `existed:!0`). A workflow's call names the same worktree when a resumed run makes it again.
/// Only one of this name on its own branch that nobody holds, with the commit it was made from,
/// is entered: anything else in that folder is left alone and refused as before. The lock of a
/// sub-agent whose process ended holds nothing any more, as print mode's wait ceiling leaves it:
/// it is taken over (chunk-nxp9v23a.js `ctn`).
fn enter_kept(working: &Path, name: &str, pid: u32) -> Option<worktree::Made> {
    if worktree::refusal(name).is_some() {
        return None;
    }
    let git = Git::at(&files::repository_root(working)?)?;
    let path = git
        .root
        .join(".ryuzi")
        .join("worktrees")
        .join(worktree::folder(name));
    let branch = worktree::branch(name);
    let entry = git.registered(&path).ok()??;
    if !entry.managed || entry.branch.as_deref() != Some(&branch) {
        return None;
    }
    let left = match &entry.lock {
        None => false,
        Some(reason) => {
            if !worktree::agent_lock_owner(name, reason).is_some_and(process::gone) {
                return None;
            }
            true
        }
    };
    let file = git.run(&path, &["rev-parse", "--git-path", worktree::BASE_FILE]);
    let base = fs::read_to_string(path.join(file.ok()?.trim())).ok()?;
    let base = base.trim().to_owned();
    if base.is_empty() {
        return None;
    }
    if left {
        git.unlock(&path).ok()?;
    }
    let lock = worktree::agent_lock_reason(name, pid);
    let target = path.to_string_lossy();
    git.run(&git.root, &["worktree", "lock", "--reason", &lock, &target])
        .ok()?;
    Some(worktree::Made {
        branch,
        repository: git.root,
        path,
        base,
        lock,
    })
}

fn unmade(refusal: Refusal) -> worktree::Unmade {
    match refusal {
        Refusal::NotARepository => worktree::Unmade::NotARepository,
        Refusal::Creating(detail) => worktree::Unmade::Failed(detail),
    }
}

fn add(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
    fresh: bool,
    reason: fn(&str, u32) -> String,
) -> Result<worktree::Made, Refusal> {
    let root = files::repository_root(working).ok_or(Refusal::NotARepository)?;
    let name = match name {
        Some(name) => {
            if let Some(refusal) = worktree::refusal(name) {
                return Err(Refusal::Creating(refusal));
            }
            name.to_owned()
        }
        None => worktree::generated_name(random()),
    };
    let program = files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" })
        .ok_or_else(|| Refusal::Creating("git was not found on PATH".into()))?;
    let git = Git { program, root };
    let path = git
        .root
        .join(".ryuzi")
        .join("worktrees")
        .join(worktree::folder(&name));
    let base = git.base(settings.base_ref_head)?;
    let failure = |error| Refusal::Creating(format!("Failed to create worktree: {error}"));
    if fresh {
        prepare_folder(&git.root, &path).map_err(failure)?;
    } else {
        fs::create_dir_all(path.parent().unwrap()).map_err(failure)?;
    }
    let sparse = !settings.sparse_paths.is_empty();
    let branch = worktree::branch(&name);
    let target = path.to_string_lossy().into_owned();
    let commit = format!("{base}^{{commit}}");
    let lock = reason(&name, pid);
    let mut add = vec!["worktree", "add", "--lock", "--reason", &lock];
    if sparse {
        add.push("--no-checkout");
    }
    add.extend([
        "--no-track",
        if fresh { "-b" } else { "-B" },
        &branch,
        &target,
        &commit,
    ]);
    git.run(&git.root, &add)
        .map_err(|error| Refusal::Creating(format!("Failed to create worktree: {error}")))?;
    if sparse {
        git.sparse(&path, &settings.sparse_paths)?;
    }
    git.link(&path, &settings.symlink_directories);
    if let Ok(file) = git.run(&path, &["rev-parse", "--git-path", worktree::BASE_FILE]) {
        let _ = fs::write(path.join(file.trim()), &base);
    }
    Ok(worktree::Made {
        branch,
        repository: git.root,
        path,
        base,
        lock,
    })
}

/// Check each parent before creating anything below it. Git accepts an existing empty
/// destination, but that directory would not be the Session's to remove.
fn prepare_folder(root: &Path, path: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let mut parent = root.to_owned();
    let mut expected = fs::canonicalize(root)?;
    for part in [".ryuzi", "worktrees"] {
        parent.push(part);
        expected.push(part);
        match fs::create_dir(&parent) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        if fs::canonicalize(&parent)? != expected {
            return Err(Error::other("the worktree directory leads elsewhere"));
        }
    }
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(Error::new(
            ErrorKind::AlreadyExists,
            "the worktree folder already exists",
        )),
    }
}

/// The worktree at `path`, resolved from `working`, as `git worktree list` of the repository that
/// holds `working` shows it; None when it shows none there.
pub fn find(working: &Path, path: &Path) -> Option<worktree::Found> {
    let git = Git::here(working)?;
    let listed = git.registered(&working.join(path)).ok()??;
    Some(worktree::Found {
        managed: listed.managed,
        path: listed.path,
        branch: listed.branch,
        repository: git.root,
    })
}

/// The live registration, including the lock. Only a real child of the repository's
/// worktree directory can be managed, even if the directory itself was redirected.
struct Registration {
    path: PathBuf,
    branch: Option<String>,
    head: String,
    lock: Option<String>,
    managed: bool,
}

/// How often a worktree list that fails is read, and the pause between two reads.
const READS: usize = 5;
const PAUSE: Duration = Duration::from_millis(20);

/// What `read` of git's worktree list gives, read again when it fails. git looks for the lock file
/// of every worktree before it reads it, and ends with "failed to read" when another agent's end,
/// or another process, takes one away in between.
fn again(mut read: impl FnMut() -> Result<String, String>) -> Result<String, String> {
    let mut listed = read();
    for _ in 1..READS {
        if listed.is_ok() {
            break;
        }
        std::thread::sleep(PAUSE);
        listed = read();
    }
    listed
}

/// A linked worktree as git lists it, before its folder is looked at.
struct Listed {
    path: PathBuf,
    branch: Option<String>,
    head: Option<String>,
    lock: Option<String>,
}

impl Git {
    fn linked(&self) -> Result<Vec<Listed>, String> {
        let listed = again(|| self.run(&self.root, &["worktree", "list", "--porcelain", "-z"]))?;
        // Git lists the main checkout first. It is never a target for these tools.
        let linked = listed.split("\0\0").skip(1).filter_map(|entry| {
            let field = |key: &str| entry.split('\0').find_map(|line| line.strip_prefix(key));
            Some(Listed {
                path: PathBuf::from(field("worktree ")?.replace('/', MAIN_SEPARATOR_STR)),
                branch: field("branch refs/heads/").map(str::to_owned),
                head: field("HEAD ").map(str::to_owned),
                lock: field("locked ").map(str::to_owned),
            })
        });
        Ok(linked.collect())
    }

    fn registered(&self, path: &Path) -> Result<Option<Registration>, String> {
        let wanted = fs::canonicalize(path).map_err(|e| e.to_string())?;
        let root = fs::canonicalize(&self.root).map_err(|e| e.to_string())?;
        let managed = root.join(".ryuzi/worktrees");
        Ok(self.linked()?.into_iter().find_map(|entry| {
            if fs::canonicalize(&entry.path).ok()? != wanted {
                return None;
            }
            Some(Registration {
                managed: wanted == managed.join(entry.path.file_name()?),
                path: entry.path,
                branch: entry.branch,
                head: entry.head?,
                lock: entry.lock,
            })
        }))
    }

    /// A path or a branch name alone is not proof of ownership. Git records the real path, which
    /// the Session may spell otherwise (letter case, a linked folder above the repository): the
    /// folders are compared resolved, and the folder name must be the one the Session made.
    fn held(&self, session: &worktree::Session) -> Result<Option<Registration>, String> {
        let Some(lock) = &session.lock else {
            return Ok(None);
        };
        let listed = self.registered(&session.path)?;
        Ok(listed.filter(|entry| {
            entry.managed
                && entry.path.file_name() == session.path.file_name()
                && entry.lock.as_ref() == Some(lock)
        }))
    }

    fn unlock(&self, path: &Path) -> Result<(), String> {
        self.run(&self.root, &["worktree", "unlock", &path.to_string_lossy()])?;
        Ok(())
    }
}

/// Can we still name the original checkout and branch in an Agent result? A missing branch
/// can still have a symbolic HEAD in the registration, so check the checkout's HEAD too.
pub(in crate::adapters::output) fn still_registered(session: &worktree::Session) -> bool {
    let Some(git) = Git::at(&session.repository) else {
        return false;
    };
    let Ok(Some(entry)) = git.registered(&session.path) else {
        return false;
    };
    entry.managed
        && entry.branch == session.branch
        && git
            .run(&session.path, &["rev-parse", "--verify", "HEAD"])
            .is_ok_and(|head| head.trim() == entry.head)
}

/// Keeping or switching away never releases another owner's lock. The Session's lock names its
/// worktree and process, and is released where git lists it, also when the folder is gone.
pub fn unlock(session: &worktree::Session) -> Result<(), String> {
    let Some(lock) = &session.lock else {
        return Ok(());
    };
    let git = Git::at(&session.repository).ok_or("git was not found on PATH")?;
    let ours = git.linked()?.into_iter().find(|entry| {
        entry.lock.as_ref() == Some(lock) && entry.path.file_name() == session.path.file_name()
    });
    if let Some(entry) = ours {
        git.unlock(&entry.path)?;
    }
    Ok(())
}

/// What removing the worktree at `path` would discard: the files `git status` lists and the
/// commits since `base`. None when git cannot tell.
pub fn changes(path: &Path, base: &str) -> Option<worktree::Changes> {
    if base.is_empty() {
        return None;
    }
    let git = Git::here(path)?;
    // A user's display preference must never hide work from an automatic removal.
    let status = git
        .run(path, &["status", "--porcelain", "--untracked-files=normal"])
        .ok()?;
    let range = format!("{base}..HEAD");
    let commits = git
        .run(path, &["rev-list", "--count", &range])
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(worktree::Changes {
        files: status.lines().filter(|line| !line.is_empty()).count(),
        commits,
    })
}

/// Check the lock, directory and branch together before unlocking. Git rechecks cleanliness
/// unless discarding was approved. Delete the branch only at the commit we checked.
pub fn remove(session: &worktree::Session, discard: bool) -> Result<(), worktree::RemovalError> {
    use worktree::RemovalError::{Branch, Worktree};
    let repository = &session.repository;
    let git = Git::at(repository).ok_or_else(|| Worktree("git was not found on PATH".into()))?;
    let refused = || Worktree(worktree::not_owner(&session.path, &session.original));
    let base = session.made_from.as_deref().ok_or_else(refused)?;
    let branch = session.branch.as_deref().ok_or_else(refused)?;
    let entry = git.held(session).map_err(Worktree)?.ok_or_else(refused)?;
    if entry.branch.as_deref() != Some(branch) {
        return Err(refused());
    }
    if !discard && entry.head != base {
        return Err(Worktree(worktree::unverified(&session.path)));
    }
    let target = session.path.to_string_lossy();
    let mut args = vec!["worktree", "remove"];
    if discard {
        args.push("--force");
    }
    args.push(&target);
    git.unlock(&session.path).map_err(Worktree)?;
    if let Err(error) = git.run(repository, &args) {
        // A refused ExitWorktree leaves the Session here. Restore its lock for a retry
        // only if Git still lists the same checkout and nobody else has locked it.
        if session.path.join(".git").is_file() {
            let current = git.registered(&session.path).map_err(|why| {
                Worktree(format!("{error}. Could not check the worktree lock: {why}"))
            })?;
            if current.is_some_and(|now| {
                now.managed
                    && now.path == entry.path
                    && now.branch == entry.branch
                    && now.head == entry.head
                    && now.lock.is_none()
            }) {
                let reason = entry.lock.as_deref().expect("held lock");
                git.run(
                    repository,
                    &["worktree", "lock", "--reason", reason, &target],
                )
                .map_err(|why| {
                    Worktree(format!(
                        "{error}. Could not restore the worktree lock: {why}"
                    ))
                })?;
            }
        }
        return Err(Worktree(error));
    }
    let reference = format!("refs/heads/{branch}");
    git.run(
        repository,
        &["update-ref", "--no-deref", "-d", &reference, &entry.head],
    )
    .map_err(|error| {
        Branch(format!(
            "Removed the worktree but could not delete branch {branch}: {error}"
        ))
    })?;
    Ok(())
}

/// Three random numbers for a generated name.
fn random() -> [u32; 3] {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 12];
    let _ = SystemRandom::new().fill(&mut bytes);
    let word = |n: usize| u32::from_le_bytes(bytes[n * 4..n * 4 + 4].try_into().unwrap());
    [word(0), word(1), word(2)]
}

struct Git {
    program: PathBuf,
    root: PathBuf,
}

impl Git {
    /// git, for the main checkout `root`.
    fn at(root: &Path) -> Option<Git> {
        let program = files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" })?;
        Some(Git {
            program,
            root: root.to_path_buf(),
        })
    }

    /// git, for the main checkout of the repository that holds `dir`, also from one of its
    /// worktrees: the folder that holds its common git directory.
    fn here(dir: &Path) -> Option<Git> {
        let mut git = Git::at(dir)?;
        let common = git
            .run(
                dir,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )
            .ok()?;
        let common = PathBuf::from(common.trim().replace('/', MAIN_SEPARATOR_STR));
        git.root = common.parent()?.to_path_buf();
        Some(git)
    }

    /// git for `args` in `dir`, started so that it asks nobody, as the reference starts the git of
    /// a fetch (chunk-61syjq9n.js `_Ee`, which chunk-nxp9v23a.js `d6o` hands to each fetch; by
    /// static reading). The shell owns the console and its screen: what git, Git Credential
    /// Manager or ssh asks of a console is asked on a console of its own that nobody sees, and
    /// what they would ask of a person fails. The reference gives `GIT_TERMINAL_PROMPT=0` to each
    /// git it runs and the rest to its fetches; every call here gets all of them, which a call
    /// that never reaches origin does not notice.
    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // An empty askpass program is set, not absent: it also overrides `core.askPass`.
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "")
            .env("GCM_INTERACTIVE", "never");
        // The credential manager's setting too, after the configuration entries already given.
        let count = env::var("GIT_CONFIG_COUNT")
            .ok()
            .and_then(|count| count.trim().parse::<usize>().ok())
            .unwrap_or(0);
        command
            .env("GIT_CONFIG_COUNT", count.saturating_add(1).to_string())
            .env(format!("GIT_CONFIG_KEY_{count}"), "credential.interactive")
            .env(format!("GIT_CONFIG_VALUE_{count}"), "false");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        }
        command
    }

    /// Runs git in `dir`: what it printed, or what it said on failure.
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        let output = self
            .command(dir, args)
            .output()
            .map_err(|error| error.to_string())?;
        said(output)
    }

    /// Fetches `branch` of origin in the main checkout. Git and what it started are ended when it
    /// has not finished after `limit`, and the fetch has failed then as one that said so.
    fn fetch(&self, branch: &str, limit: Duration) -> Result<String, String> {
        let args = ["fetch", "--upload-pack=git-upload-pack", "origin", branch];
        let mut command = self.command(&self.root, &args);
        // A job on Windows, a process group elsewhere: ssh and the transport programs that git
        // starts end with it, and cannot go on asking a console that nobody sees.
        #[cfg(windows)]
        let job = {
            tools::job::suspended_without_window(&mut command);
            tools::job::Job::new()
        };
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|error| error.to_string())?;
        #[cfg(windows)]
        if let Err(error) = job.start(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let stdout = drain(child.stdout.take());
        let stderr = drain(child.stderr.take());
        let deadline = Instant::now() + limit;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
                Ok(None) => {
                    #[cfg(windows)]
                    job.end();
                    #[cfg(unix)]
                    // SAFETY: process_group(0) made the child's PID its own group ID.
                    unsafe {
                        libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "git fetch did not finish in {} seconds",
                        limit.as_secs()
                    ));
                }
                Err(error) => return Err(error.to_string()),
            }
        };
        said(Output {
            status,
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }

    /// The commit a new worktree starts at: the local HEAD with `baseRef: head`; otherwise
    /// origin's default branch, fetched unless FETCH_HEAD is less than a day old, or the local
    /// HEAD when origin cannot be fetched or does not answer in time.
    fn base(&self, head: bool) -> Result<String, Refusal> {
        let resolve = |name: &str| {
            self.run(&self.root, &["rev-parse", "--verify", "--quiet", name])
                .ok()
                .map(|sha| sha.trim().to_owned())
                .filter(|sha| !sha.is_empty())
        };
        let local = || {
            resolve("HEAD").ok_or_else(|| {
                Refusal::Creating(
                    "Failed to resolve base branch \"HEAD\": git rev-parse returned no commit for \
                     HEAD"
                        .into(),
                )
            })
        };
        if head {
            return local();
        }
        let default = self
            .run(
                &self.root,
                &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
            )
            .ok()
            .and_then(|head| {
                let head = head.trim().strip_prefix("refs/remotes/origin/")?.to_owned();
                (!head.is_empty()).then_some(head)
            })
            .unwrap_or_else(|| "main".to_owned());
        let remote = format!("refs/remotes/origin/{default}");
        let fetch = |limit| self.fetch(&default, limit);
        match resolve(&remote) {
            Some(known) => {
                if !self.fetched_lately() && fetch(REFRESH_LIMIT).is_ok() {
                    return Ok(resolve(&remote).unwrap_or(known));
                }
                Ok(known)
            }
            None => match fetch(FIRST_FETCH_LIMIT) {
                Ok(_) => resolve(&remote).map_or_else(local, Ok),
                Err(_) => local(),
            },
        }
    }

    fn fetched_lately(&self) -> bool {
        let Ok(file) = self.run(&self.root, &["rev-parse", "--git-path", "FETCH_HEAD"]) else {
            return false;
        };
        let modified = fs::metadata(self.root.join(file.trim())).and_then(|meta| meta.modified());
        modified.is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|age| age < FETCHED_LATELY)
        })
    }

    /// Checks out only `paths` in the worktree at `path`, in cone mode. When the repository had
    /// no per-worktree configuration, it records that Ryuzi's sparse checkout turned it on.
    fn sparse(&self, path: &Path, paths: &[String]) -> Result<(), Refusal> {
        let unset = self
            .run(
                &self.root,
                &["config", "--local", "--get", "extensions.worktreeConfig"],
            )
            .is_err();
        if unset {
            let _ = self.run(
                &self.root,
                &["config", "--local", worktree::CONFIG_MARK, "true"],
            );
        }
        let mut set = vec!["sparse-checkout", "set", "--cone", "--"];
        set.extend(paths.iter().map(String::as_str));
        self.run(path, &set).map_err(|error| {
            Refusal::Creating(format!("Failed to configure sparse-checkout: {error}"))
        })?;
        self.run(path, &["checkout", "--no-recurse-submodules", "HEAD"])
            .map_err(|error| {
                Refusal::Creating(format!("Failed to checkout sparse worktree: {error}"))
            })?;
        Ok(())
    }

    /// Links each of `folders` of the main checkout into the worktree at `path`. A folder named by
    /// an absolute path or through `..`, or missing in the main checkout, is skipped, as is one
    /// the link cannot be made for.
    fn link(&self, path: &Path, folders: &[String]) {
        for folder in folders {
            let relative = Path::new(folder);
            let outside = relative.is_absolute()
                || relative
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir));
            let source = self.root.join(relative);
            if outside || !source.exists() {
                continue;
            }
            #[cfg(windows)]
            let _ = std::os::windows::fs::symlink_dir(&source, path.join(relative));
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(&source, path.join(relative));
        }
    }
}

/// What git printed, or what it said when it failed.
fn said(output: Output) -> Result<String, String> {
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(stderr.trim().to_owned())
}

/// Reads `pipe` to its end on a thread of its own, so that git never waits on a full pipe.
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};

    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    /// Two agents of a workflow end together: one's unlock takes a lock file away while git lists
    /// the worktrees for the other. The list is read again, so the other's unchanged worktree is
    /// still removed; a list that never comes is told as git said it.
    #[test]
    fn a_worktree_list_that_met_another_unlock_is_read_again() {
        let met = "fatal: failed to read '.git/worktrees/other/locked': No such file or directory";
        let mut reads = 0;
        let listed = again(|| {
            reads += 1;
            match reads {
                1 | 2 => Err(met.to_owned()),
                _ => Ok("worktree D:/p".to_owned()),
            }
        });
        assert_eq!((listed.as_deref(), reads), (Ok("worktree D:/p"), 3));
        assert_eq!(again(|| Err(met.to_owned())), Err(met.to_owned()));
    }

    /// A resumed run's call makes the worktree its earlier attempt made: it is entered again only
    /// while nobody holds it and it is still on its own branch, with the commit it was made from.
    #[test]
    fn a_kept_agent_worktree_is_entered_only_unlocked_and_on_its_own_branch() {
        /// The ID of a process that has ended.
        fn ended_process() -> u32 {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .arg("--list")
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            child.wait().unwrap();
            child.id()
        }

        let scratch = crate::adapters::output::profile::tests::Scratch::new("kept-worktree");
        let root = scratch.0.join("repo");
        fs::create_dir_all(&root).unwrap();
        let git = Git::at(&root).expect("git on PATH");
        for args in [
            &["init", "-q"][..],
            &["config", "user.name", "Probe"],
            &["config", "user.email", "probe@example.invalid"],
            &["commit", "-q", "--allow-empty", "-m", "first"],
        ] {
            git.run(&root, args).unwrap();
        }
        let make = || make_for_agent(&root, "wf_1-1", &Settings::default(), std::process::id());
        let made = make().expect("a fresh worktree");
        fs::write(made.path.join("kept.txt"), "kept").unwrap();
        // Still held by its first owner.
        assert!(make().is_err());
        git.unlock(&made.path).unwrap();
        let again = make().expect("the kept worktree");
        assert_eq!(
            (&again.path, &again.branch, &again.base),
            (&made.path, &made.branch, &made.base)
        );
        assert!(again.path.join("kept.txt").is_file());
        git.unlock(&made.path).unwrap();
        // The lock of a process that ended, as print mode's wait ceiling leaves it, holds it no
        // more; another lock does, whoever took it.
        let lock = |reason: &str| {
            let target = made.path.to_string_lossy();
            git.run(&root, &["worktree", "lock", "--reason", reason, &target])
                .unwrap();
        };
        let ended = ended_process();
        lock(&worktree::agent_lock_reason("wf_1-1", ended));
        let again = make().expect("the worktree of an ended process");
        assert_eq!((&again.path, &again.base), (&made.path, &made.base));
        let entry = git.registered(&made.path).unwrap().unwrap();
        assert_eq!(entry.lock.as_ref(), Some(&again.lock));
        for held in [
            worktree::agent_lock_reason("wf_1-1", std::process::id()),
            worktree::lock_reason("wf_1-1", ended),
            "mine".to_owned(),
        ] {
            git.unlock(&made.path).unwrap();
            lock(&held);
            assert!(make().is_err(), "{held}");
        }
        git.unlock(&made.path).unwrap();
        git.run(&made.path, &["switch", "-q", "-c", "other"])
            .unwrap();
        assert!(make().is_err());
    }

    /// The loopback server of a fetch: `serve` answers each connection on a thread of its own, for
    /// as long as the test process lives. Its port.
    fn loopback(serve: impl Fn(TcpStream) + Send + Sync + 'static) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let serve = Arc::new(serve);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let serve = Arc::clone(&serve);
                thread::spawn(move || serve(stream));
            }
        });
        port
    }

    /// Process variables for one test, given back when it ends. git reads them from the process
    /// that starts it, so the tests that set them run one at a time.
    struct Ambient {
        saved: Vec<(&'static str, Option<OsString>)>,
        _one_at_a_time: MutexGuard<'static, ()>,
    }

    impl Ambient {
        fn set(variables: &[(&'static str, Option<&str>)]) -> Ambient {
            static LOCK: Mutex<()> = Mutex::new(());
            let held = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut saved = Vec::new();
            for (name, value) in variables {
                saved.push((*name, env::var_os(name)));
                match value {
                    Some(value) => env::set_var(name, value),
                    None => env::remove_var(name),
                }
            }
            Ambient {
                saved,
                _one_at_a_time: held,
            }
        }
    }

    impl Drop for Ambient {
        fn drop(&mut self) {
            for (name, value) in self.saved.drain(..).rev() {
                match value {
                    Some(value) => env::set_var(name, value),
                    None => env::remove_var(name),
                }
            }
        }
    }

    /// `path` as a git configuration and a shell script take it.
    fn forward(path: &Path) -> String {
        path.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\\', "/")
    }

    /// A repository of two commits whose origin is `port` of the loopback. Its only credential
    /// helper is `probe`, which the tests also give git as its askpass program: it writes what it
    /// was asked and the variables git gave it to `log`, and answers nobody's question.
    struct Fixture {
        _scratch: Scratch,
        root: PathBuf,
        git: Git,
        probe: PathBuf,
        log: PathBuf,
        first: String,
        second: String,
    }

    fn fixture(name: &str, port: u16) -> Fixture {
        let scratch = Scratch::new(name);
        let root = scratch.0.join("repo");
        fs::create_dir_all(&root).unwrap();
        let probe = scratch.0.join("probe.sh");
        let log = scratch.0.join("probe.log");
        let seen = "GIT_TERMINAL_PROMPT|GIT_ASKPASS|GCM_INTERACTIVE|GIT_CONFIG_[A-Z]+(_[0-9]+)?";
        let script = format!(
            "#!/bin/sh\n{{\n  echo \"ran $1\"\n  env | grep -E '^({seen})=' | sort\n}} >> \"{}\"\ncase \"$1\" in\n  get|store|erase) cat >/dev/null ;;\n  *) echo x ;;\nesac\n",
            forward(&log)
        );
        fs::write(&probe, script).unwrap();
        let git = Git::at(&root).expect("git on PATH");
        let helper = forward(&probe);
        let origin = format!("http://127.0.0.1:{port}/repo.git");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "Probe"],
            &["config", "user.email", "probe@example.invalid"],
            // No proxy in the way of the loopback, and no helper of the system: only the probe.
            &["config", "http.proxy", ""],
            &["config", "--add", "credential.helper", ""],
            &["config", "--add", "credential.helper", &helper],
            &["remote", "add", "origin", &origin],
            &["commit", "-q", "--allow-empty", "-m", "first"],
        ] {
            git.run(&root, args).unwrap();
        }
        let head = || {
            git.run(&root, &["rev-parse", "HEAD"])
                .unwrap()
                .trim()
                .to_owned()
        };
        let first = head();
        git.run(&root, &["commit", "-q", "--allow-empty", "-m", "second"])
            .unwrap();
        let second = head();
        Fixture {
            _scratch: scratch,
            root,
            git,
            probe,
            log,
            first,
            second,
        }
    }

    /// A fetch that needs a login asks nobody, through an askpass program, Git Credential Manager
    /// or the terminal, and sends no credential: the worktree starts at the local HEAD. The test
    /// leaves git every way to ask (`GIT_TERMINAL_PROMPT=1`, an askpass program that answers), so
    /// that only Ryuzi's own variables switch them off (chunk-61syjq9n.js `_Ee`, which
    /// chunk-nxp9v23a.js `d6o` hands to each fetch), and it has a configuration count of its own
    /// that is extended, not replaced.
    #[test]
    fn a_fetch_that_needs_a_login_asks_nobody_and_the_worktree_starts_at_the_local_head() {
        let requests = Arc::new(Mutex::new(Vec::<String>::new()));
        let port = loopback({
            let requests = Arc::clone(&requests);
            move |mut stream| {
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => request.extend_from_slice(&chunk[..read]),
                    }
                }
                requests
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&request).into_owned());
                let _ = stream.write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"test\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        let fixture = fixture("fetch-login", port);
        let askpass = forward(&fixture.probe);
        let _ambient = Ambient::set(&[
            ("GIT_ALLOW_PROTOCOL", Some("file:http")),
            ("GIT_TERMINAL_PROMPT", Some("1")),
            ("GIT_ASKPASS", Some(askpass.as_str())),
            ("GCM_INTERACTIVE", None),
            ("GIT_CONFIG_COUNT", Some("1")),
            ("GIT_CONFIG_KEY_0", Some("user.name")),
            ("GIT_CONFIG_VALUE_0", Some("Probe")),
        ]);
        let made = create(
            &fixture.root,
            Some("login"),
            &Settings::default(),
            std::process::id(),
        )
        .expect("a worktree");
        assert_eq!(made.base, fixture.second, "the local HEAD");
        let seen = requests.lock().unwrap();
        assert!(!seen.is_empty(), "git never reached the server");
        assert!(
            seen.iter()
                .all(|request| !request.to_ascii_lowercase().contains("authorization:")),
            "a credential was sent: {seen:?}"
        );
        let log = fs::read_to_string(&fixture.log).expect("git ran the credential helper");
        let asked: Vec<_> = log
            .lines()
            .filter(|line| line.starts_with("ran "))
            .collect();
        assert!(
            !asked.is_empty() && asked.iter().all(|line| *line == "ran get"),
            "{log}"
        );
        for line in [
            "GIT_TERMINAL_PROMPT=0",
            "GIT_ASKPASS=",
            "GCM_INTERACTIVE=never",
            "GIT_CONFIG_COUNT=2",
            "GIT_CONFIG_KEY_0=user.name",
            "GIT_CONFIG_VALUE_0=Probe",
            "GIT_CONFIG_KEY_1=credential.interactive",
            "GIT_CONFIG_VALUE_1=false",
        ] {
            assert!(
                log.lines().any(|seen| seen == line),
                "{line} is not in {log}"
            );
        }
    }

    /// The refresh of a branch of origin that was fetched before is ended after five seconds when
    /// origin does not answer (chunk-nxp9v23a.js: `timeout:ri`, 5000 ms), and the worktree starts
    /// at the branch as it was. Without a limit the fetch has no end; this server lets go after
    /// forty seconds, so that a missing limit fails the test and does not hang it.
    #[test]
    fn a_refresh_of_origin_that_never_answers_is_ended_and_the_worktree_starts_at_the_known_branch()
    {
        let accepted = Arc::new(AtomicUsize::new(0));
        let port = loopback({
            let accepted = Arc::clone(&accepted);
            move |mut stream| {
                accepted.fetch_add(1, Ordering::SeqCst);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(40)));
                let mut sink = [0u8; 1024];
                while stream.read(&mut sink).is_ok_and(|read| read > 0) {}
            }
        });
        let fixture = fixture("fetch-silent", port);
        // origin's default branch was fetched at the first commit; HEAD has moved on since.
        fixture
            .git
            .run(
                &fixture.root,
                &["update-ref", "refs/remotes/origin/main", &fixture.first],
            )
            .unwrap();
        let _ambient = Ambient::set(&[("GIT_ALLOW_PROTOCOL", Some("file:http"))]);
        let started = Instant::now();
        let made = create(
            &fixture.root,
            Some("silent"),
            &Settings::default(),
            std::process::id(),
        )
        .expect("a worktree");
        let waited = started.elapsed();
        assert!(
            accepted.load(Ordering::SeqCst) > 0,
            "git never reached the server"
        );
        assert!(
            waited < Duration::from_secs(30),
            "the fetch was not ended, it took {waited:?}"
        );
        assert_eq!(made.base, fixture.first, "the known branch of origin");
    }
}
