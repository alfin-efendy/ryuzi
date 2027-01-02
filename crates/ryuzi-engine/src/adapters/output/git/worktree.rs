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
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, SystemTime};

use super::unattended::{self, unattended_ssh, Unfinished};
use crate::adapters::output::{daemon, files, process};
use crate::domain::worktree::{self, Settings};

pub mod cleanup;
pub mod leaving;
pub(in crate::adapters::output) mod removal;
pub mod resuming;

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

/// Why no worktree is made for a sub-agent that was stopped before.
const STOPPED: &str = "the sub-agent was stopped before its worktree was made";

/// The worktree for the Session of process `pid`, launched in `working` with -w: the one named
/// `name` if it is there, or else a new one of that or a generated name in the repository that
/// holds `working`. Only -w reuses a branch (ADR 0087, taken).
pub fn create(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Session, Refusal> {
    let _entering = name.and_then(|name| cleanup_held_off(working, name));
    if let Some(name) = name {
        if let Some(there) = resuming::existing(working, name, pid)? {
            return Ok(there);
        }
    }
    let made = add(
        working,
        name,
        settings,
        pid,
        false,
        worktree::lock_reason,
        &|| false,
    )?;
    Ok(made.entered(working.to_path_buf()))
}

/// EnterWorktree can later remove what it made. Require a fresh branch and folder.
pub fn make(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Made, worktree::Unmade> {
    add(
        working,
        name,
        settings,
        pid,
        true,
        worktree::lock_reason,
        &|| false,
    )
    .map_err(unmade)
}

/// The worktree `name` of an Agent call with isolation "worktree": as EnterWorktree's, fresh,
/// locked for the sub-agent (fixtures/background/subagent-worktree-print.json, fg-lock). The one
/// an earlier attempt of a resumed workflow's call left kept is entered again ([`enter_kept`]).
/// Once the sub-agent is `stopped`, the fetch of its base is ended, and none is made.
pub fn make_for_agent(
    working: &Path,
    name: &str,
    settings: &Settings,
    pid: u32,
    stopped: &dyn Fn() -> bool,
) -> Result<worktree::Made, worktree::Unmade> {
    let _entering = cleanup_held_off(working, name);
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
        stopped,
    )
    .map_err(unmade)
}

/// Holds the cleanup of old worktrees off the one of the name `name` until it is entered, or a new
/// one is made while the old one goes, whose branch has the same name ([`cleanup::entering`]).
fn cleanup_held_off(working: &Path, name: &str) -> Option<fs::File> {
    let managed = files::repository_root(working)?.join(".ryuzi/worktrees");
    cleanup::entering(&managed.join(worktree::folder(name)))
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
    stopped: &dyn Fn() -> bool,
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
    let base = git.base(settings.base_ref_head, stopped)?;
    // Nothing was made yet, and what git makes from here on it finishes.
    if stopped() {
        return Err(Refusal::Creating(STOPPED.to_owned()));
    }
    let failure = |error| Refusal::Creating(format!("Failed to create worktree: {error}"));
    let there = !fresh && path.exists();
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
    git.run(&git.root, &add).map_err(|error| {
        Refusal::Creating(match there {
            true => worktree::resuming::not_reusable(&name, &path, &error),
            false => format!("Failed to create worktree: {error}"),
        })
    })?;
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
    let runs = |lock: &String| {
        let pid = crate::domain::removal::lock_pid(lock);
        pid.is_some_and(|pid| pid != std::process::id() && !owner_ended(&listed.path, pid))
    };
    Some(worktree::Found {
        managed: listed.managed,
        current: fs::canonicalize(working).ok() == fs::canonicalize(&listed.path).ok(),
        held: listed.lock.filter(runs),
        path: listed.path,
        branch: listed.branch,
        repository: git.root,
    })
}

/// Whether the process `pid` that the lock on the worktree at `path` names has ended. The system
/// gives its id to another process later, so one that started after the lock was written is not
/// the one it names. Where either time is not known, a running process counts as that one.
pub(in crate::adapters::output) fn owner_ended(path: &Path, pid: u32) -> bool {
    let later = || Some(process::started_at(pid)? > locked_at(path)?);
    process::gone(pid) || later().unwrap_or(false)
}

/// When git wrote the lock on the worktree at `path`, at the latest: a time without a part of a
/// second is from a file system that dates files only to one or two seconds.
fn locked_at(path: &Path) -> Option<SystemTime> {
    let file = fs::read_to_string(path.join(".git")).ok()?;
    let directory = path.join(file.strip_prefix("gitdir:")?.trim());
    let at = fs::metadata(directory.join("locked"))
        .ok()?
        .modified()
        .ok()?;
    let whole = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .subsec_nanos()
        == 0;
    Some(if whole {
        at + Duration::from_secs(2)
    } else {
        at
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

/// A checkout as git lists it, before its folder is looked at.
struct Listed {
    path: PathBuf,
    branch: Option<String>,
    head: Option<String>,
    /// The reason of its lock, when it has one with a reason.
    lock: Option<String>,
    /// It has a lock, with a reason or without one.
    locked: bool,
}

/// The arguments that have git list its checkouts as [`listed`] reads them.
const LIST: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];

/// The checkouts git named in `text`, the main one first.
fn listed(text: &str) -> Vec<Listed> {
    let entries = text.split("\0\0").filter_map(|entry| {
        let field = |key: &str| entry.split('\0').find_map(|line| line.strip_prefix(key));
        Some(Listed {
            path: PathBuf::from(field("worktree ")?.replace('/', MAIN_SEPARATOR_STR)),
            branch: field("branch refs/heads/").map(str::to_owned),
            head: field("HEAD ").map(str::to_owned),
            lock: field("locked ").map(str::to_owned),
            locked: field("locked").is_some(),
        })
    });
    entries.collect()
}

impl Git {
    fn linked(&self) -> Result<Vec<Listed>, String> {
        let text = again(|| self.run(&self.root, &LIST))?;
        // Git lists the main checkout first. It is never a target for these tools.
        Ok(listed(&text).into_iter().skip(1).collect())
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
    /// folders are compared resolved, and the folder name must be the one the Session made. A
    /// Session that entered the worktree with `path` has no lock on it, and it stays as long as
    /// that one works there.
    fn held(&self, session: &worktree::Session) -> Result<Option<Registration>, String> {
        if !session.owned() {
            return Ok(None);
        }
        let listed = self.registered(&session.path)?;
        Ok(listed.filter(|entry| {
            entry.managed
                && entry.path.file_name() == session.path.file_name()
                && entry.lock == session.lock
                && !daemon::shared(&entry.path)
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

/// How long a branch git refused to delete waits for its second try.
const BRANCH_PAUSE: Duration = Duration::from_millis(100);

/// Check the lock, directory and branch together before unlocking. Git rechecks cleanliness
/// unless discarding was approved. Take the links in the worktree away first, so that git deletes
/// nothing behind them. Delete the branch only at the commit we checked, and try once more if git
/// refuses.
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
    git.take_away(session, &entry, discard).map_err(Worktree)?;
    // The reference counts the worktree as removed whatever comes of its branch
    // (chunk-nxp9v23a.js, `ht`, by static reading). `Branch` only tells the caller which it was.
    git.delete_branch(branch, &entry.head).map_err(|error| {
        Branch(format!(
            "Removed the worktree but could not delete branch {branch}: {error}"
        ))
    })?;
    Ok(())
}

impl Git {
    /// Takes the lock off the worktree `entry` of `session` and has git remove its folder.
    fn take_away(
        &self,
        session: &worktree::Session,
        entry: &Registration,
        discard: bool,
    ) -> Result<(), String> {
        let repository = &session.repository;
        let target = session.path.to_string_lossy();
        // A launch in the worktree works in the folder itself, which Windows would not delete then.
        if env::current_dir().is_ok_and(|dir| dir.starts_with(&session.path)) {
            let _ = env::set_current_dir(&session.original);
        }
        let mut args = vec!["worktree", "remove"];
        if discard {
            args.push("--force");
        }
        args.push(&target);
        if entry.lock.is_some() {
            self.unlock(&session.path)?;
        }
        // Git takes a junction for a folder of the worktree and deletes the files behind it, so
        // the links go first; a link that cannot go keeps the worktree, as git's refusal does.
        let removed = if removal::unlink_links(&session.path) {
            self.run(repository, &args)
        } else {
            Err(removal::UNREMOVABLE_LINK.to_owned())
        };
        let Err(error) = removed else {
            return Ok(());
        };
        // A refused ExitWorktree leaves the Session here. Restore its lock for a retry
        // only if Git still lists the same checkout and nobody else has locked it.
        let locked = entry.lock.as_deref();
        if let Some(reason) = locked.filter(|_| session.path.join(".git").is_file()) {
            let current = self
                .registered(&session.path)
                .map_err(|why| format!("{error}. Could not check the worktree lock: {why}"))?;
            if current.is_some_and(|now| {
                now.managed
                    && now.path == entry.path
                    && now.branch == entry.branch
                    && now.head == entry.head
                    && now.lock.is_none()
            }) {
                self.run(
                    repository,
                    &["worktree", "lock", "--reason", reason, &target],
                )
                .map_err(|why| format!("{error}. Could not restore the worktree lock: {why}"))?;
            }
        }
        Err(error)
    }

    /// Deletes `branch` if it is still at `commit`. The reference tries a branch git refused to
    /// delete once more after 100 ms (chunk-nxp9v23a.js, `Ai`, by static reading).
    fn delete_branch(&self, branch: &str, commit: &str) -> Result<(), String> {
        let reference = format!("refs/heads/{branch}");
        let delete = || {
            let args = ["update-ref", "--no-deref", "-d", &reference, commit];
            self.run(&self.root, &args)
        };
        delete()
            .or_else(|_| {
                thread::sleep(BRANCH_PAUSE);
                delete()
            })
            .map(|_| ())
    }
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

    /// git for `args` in `dir`, started so that it asks nobody ([`unattended::command`]).
    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        unattended::command(&self.program, dir, args)
    }

    /// Runs git in `dir`: what it printed, or what it said on failure.
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        let output = self
            .command(dir, args)
            .output()
            .map_err(|error| error.to_string())?;
        said(output)
    }

    /// The command that fetches `branch` of origin in the main checkout. ssh is kept from asking
    /// too, as the reference's `d6o` does for its fetches (chunk-apeq4vjx.js; by static reading):
    /// on Windows, where ssh would ask on the hidden console that nobody sees, it runs in batch
    /// mode; elsewhere it may not use an askpass program.
    fn fetch_command(&self, branch: &str) -> Command {
        let args = ["fetch", "--upload-pack=git-upload-pack", "origin", branch];
        let mut command = self.command(&self.root, &args);
        let var = |name: &str| env::var(name).ok();
        if cfg!(windows) {
            let ssh = unattended_ssh(
                var("GIT_SSH_COMMAND").as_deref(),
                var("GIT_SSH").as_deref(),
                var("GIT_SSH_VARIANT").as_deref(),
                || self.configured_ssh(),
            );
            if let Some(ssh) = ssh {
                command.env("GIT_SSH_COMMAND", ssh).env_remove("GIT_SSH");
            }
        } else if ssh_askpass_off(var("SSH_ASKPASS_REQUIRE").as_deref(), has_terminal()) {
            command
                .env("SSH_ASKPASS_REQUIRE", "never")
                .env("SSH_ASKPASS", "false");
        }
        command
    }

    /// What `core.sshCommand` says in this repository, as the reference reads it: with `--null`,
    /// the value ends at the first NUL, and a key that is not set or cannot be read has none.
    fn configured_ssh(&self) -> Option<String> {
        let said = self
            .run(
                &self.root,
                &["config", "--null", "--get", "core.sshCommand"],
            )
            .ok()?;
        said.contains('\0')
            .then(|| said.split('\0').next().unwrap_or_default().to_owned())
    }

    /// Fetches `branch` of origin in the main checkout. Git and what it started are ended when it
    /// has not finished after `limit` or once `stopped`, and the fetch has failed then as one that
    /// said so.
    fn fetch(
        &self,
        branch: &str,
        limit: Duration,
        stopped: &dyn Fn() -> bool,
    ) -> Result<String, String> {
        if stopped() {
            return Err(STOPPED.to_owned());
        }
        match unattended::run(self.fetch_command(branch), limit, stopped) {
            Ok(output) => said(output),
            Err(Unfinished::Failed(error)) => Err(error.to_string()),
            Err(Unfinished::Stopped) => Err(STOPPED.to_owned()),
            Err(_) => Err(format!(
                "git fetch did not finish in {} seconds",
                limit.as_secs()
            )),
        }
    }

    /// The commit a new worktree starts at: the local HEAD with `baseRef: head`; otherwise
    /// origin's default branch, fetched unless FETCH_HEAD is less than a day old, or the local
    /// HEAD when origin cannot be fetched, does not answer in time or the fetch is `stopped`.
    fn base(&self, head: bool, stopped: &dyn Fn() -> bool) -> Result<String, Refusal> {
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
        let fetch = |limit| self.fetch(&default, limit, stopped);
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

/// Whether a fetch takes ssh's askpass program away: unless the user chose how ssh may use one
/// (`require` is `SSH_ASKPASS_REQUIRE` with something in it), and only where `terminal` says there
/// is a terminal that ssh could ask on instead (chunk-apeq4vjx.js `d6o`).
fn ssh_askpass_off(require: Option<&str>, terminal: bool) -> bool {
    require.is_none_or(|require| require.trim().is_empty()) && terminal
}

/// Whether this process has a controlling terminal that ssh could ask on.
#[cfg(unix)]
fn has_terminal() -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open("/dev/tty")
        .is_ok()
}

#[cfg(not(unix))]
fn has_terminal() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::Stdio;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::Instant;

    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::tools::Cancel;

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

    /// The ID of a process that has ended.
    pub(super) fn ended_process() -> u32 {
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

    /// A worktree is found with the lock of another Ryuzi process that runs. This process's own
    /// lock, that of a process that ended and one that is not Ryuzi's hold nothing.
    #[test]
    fn a_worktree_is_found_with_the_lock_that_holds_it() {
        let scratch = Scratch::new("found-held");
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
        let made = make(&root, Some("c12wt"), &Settings::default(), 7).unwrap();
        let target = made.path.to_string_lossy();
        // The system's first process runs as long as the system does.
        let first = if cfg!(windows) { 4 } else { 1 };
        for (reason, holds) in [
            (worktree::lock_reason("c12wt", first), true),
            (worktree::agent_lock_reason("agent-a1", first), true),
            (worktree::lock_reason("c12wt", std::process::id()), false),
            (worktree::lock_reason("c12wt", ended_process()), false),
            (format!("kept by hand (pid {first})"), false),
        ] {
            git.unlock(&made.path).unwrap();
            git.run(&root, &["worktree", "lock", "--reason", &reason, &target])
                .unwrap();
            let found = find(&root, &made.path).unwrap();
            assert_eq!(found.held, holds.then_some(reason));
            assert!(!found.current);
        }
        // A process that started after the lock was written only has the id of the one it names.
        // Linux does not tell the start, and a lock dated to the second can be a little older.
        let mut other = Command::new(if cfg!(windows) { "cmd" } else { "cat" })
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let reason = worktree::lock_reason("c12wt", other.id());
        git.unlock(&made.path).unwrap();
        git.run(&root, &["worktree", "lock", "--reason", &reason, &target])
            .unwrap();
        let held = || find(&root, &made.path).unwrap().held;
        let mut seen = vec![held()];
        let file = root.join(".git").join("worktrees").join("c12wt");
        let file = fs::File::options().write(true).open(file.join("locked"));
        let file = file.unwrap();
        let start = process::started_at(other.id()).unwrap_or_else(SystemTime::now);
        let part = start.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let second = start - Duration::from_nanos(part.subsec_nanos().into());
        for before in [second, second - Duration::from_millis(1)] {
            file.set_modified(before).unwrap();
            seen.push(held());
        }
        other.kill().unwrap();
        other.wait().unwrap();
        let told = cfg!(any(windows, target_os = "macos"));
        let last = (!told).then(|| reason.clone());
        assert_eq!(seen, [Some(reason.clone()), Some(reason), last]);
        // From the worktree itself, by a relative path too.
        assert!(find(&made.path, &made.path).unwrap().current);
        assert!(find(&made.path, Path::new(".")).unwrap().current);
    }

    /// A resumed run's call makes the worktree its earlier attempt made: it is entered again only
    /// while nobody holds it and it is still on its own branch, with the commit it was made from.
    #[test]
    fn a_kept_agent_worktree_is_entered_only_unlocked_and_on_its_own_branch() {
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
        let (settings, pid) = (Settings::default(), std::process::id());
        let make = || make_for_agent(&root, "wf_1-1", &settings, pid, &|| false);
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

    /// Links `link` to the folder `target` as a junction, which needs no privilege.
    #[cfg(windows)]
    pub(super) fn junction(link: &Path, target: &Path) {
        use std::os::windows::process::CommandExt;
        let made = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink /J {link:?} {target:?}");
    }

    /// An agent's worktree as `make_for_agent` makes it, with an ignored junction `linked` in it
    /// that leads to the folder `outside` of the same scratch folder, which holds `kept`. Nothing
    /// outside the scratch folder is linked to.
    #[cfg(windows)]
    struct Linked {
        _scratch: Scratch,
        git: Git,
        session: worktree::Session,
        link: PathBuf,
        kept: PathBuf,
    }

    #[cfg(windows)]
    fn linked(name: &str) -> Linked {
        let scratch = Scratch::new(name);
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
        // Ignored, so that git removes the worktree also without `--force`.
        fs::write(root.join(".git").join("info").join("exclude"), "linked\n").unwrap();
        let (settings, pid) = (Settings::default(), std::process::id());
        let made =
            make_for_agent(&root, "linked", &settings, pid, &|| false).expect("a fresh worktree");
        let outside = scratch.0.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let kept = outside.join("kept.txt");
        fs::write(&kept, "kept").unwrap();
        let link = made.path.join("linked");
        junction(&link, &outside);
        assert!(link.join("kept.txt").is_file(), "the junction leads out");
        Linked {
            _scratch: scratch,
            git,
            session: made.entered(root),
            link,
            kept,
        }
    }

    /// Git takes a junction in a worktree for a folder of it and deletes the files behind it, as
    /// a pnpm `node_modules` of junctions into a store outside the worktree shows. Removing an
    /// agent's worktree, for ExitWorktree or the end of the sub-agent, takes the junction away
    /// and leaves what it leads to, with and without `discard`.
    #[cfg(windows)]
    fn removal_keeps_the_files_behind_a_junction(discard: bool) {
        let run = linked(if discard {
            "junction-discard"
        } else {
            "junction-plain"
        });
        remove(&run.session, discard).unwrap();
        assert!(!run.session.path.exists(), "the worktree is gone");
        assert_eq!(
            fs::read_to_string(&run.kept).ok().as_deref(),
            Some("kept"),
            "the file behind the junction"
        );
    }

    #[cfg(windows)]
    #[test]
    fn removing_a_worktree_keeps_the_files_behind_a_junction_in_it() {
        removal_keeps_the_files_behind_a_junction(false);
    }

    #[cfg(windows)]
    #[test]
    fn discarding_a_worktree_keeps_the_files_behind_a_junction_in_it() {
        removal_keeps_the_files_behind_a_junction(true);
    }

    /// A junction that cannot be taken away keeps the worktree, as the reference does
    /// (chunk-52vajhy0.js `l3t`, by static reading): the removal is refused, the lock it took off
    /// is put back and nothing behind the junction is deleted. Once the junction can go, the same
    /// removal works.
    #[cfg(windows)]
    #[test]
    fn a_junction_that_cannot_be_taken_away_keeps_the_worktree_and_its_lock() {
        use std::os::windows::fs::OpenOptionsExt;
        let run = linked("junction-held");
        // A handle on the junction itself that shares no delete: while it lives, the junction
        // cannot go. 0x0220_0000 is FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT and
        // 1 is FILE_SHARE_READ.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .custom_flags(0x0220_0000)
            .open(&run.link)
            .unwrap();
        assert!(
            fs::remove_dir(&run.link).is_err(),
            "the held junction stays"
        );
        let lock = run.session.lock.clone();
        let refused = remove(&run.session, true);
        assert!(
            matches!(refused, Err(worktree::RemovalError::Worktree(_))),
            "{refused:?}"
        );
        assert!(run.session.path.is_dir(), "the worktree is kept");
        assert_eq!(
            fs::read_to_string(&run.kept).ok().as_deref(),
            Some("kept"),
            "the file behind the junction"
        );
        let entry = run.git.registered(&run.session.path).unwrap().unwrap();
        assert_eq!(entry.lock, lock, "the lock is put back");
        drop(held);
        remove(&run.session, true).unwrap();
        assert!(!run.session.path.exists());
        assert_eq!(fs::read_to_string(&run.kept).ok().as_deref(), Some("kept"));
    }

    /// A `reference-transaction` hook in the repository of `run` that stops the first `refusals`
    /// ref updates and lets the later ones through. The file that counts the updates it saw.
    #[cfg(windows)]
    fn refuse_ref_updates(run: &Linked, refusals: usize) -> PathBuf {
        let git_dir = run.session.repository.join(".git");
        let counter = git_dir.join("ref-updates");
        let counter_path = counter.to_string_lossy().replace('\\', "/");
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = prepared ] || exit 0\nwhile read _; do :; done\ncount=0\n\
             [ -f \"{counter_path}\" ] && read count < \"{counter_path}\"\n\
             count=$((count + 1))\necho $count > \"{counter_path}\"\n[ $count -gt {refusals} ]\n"
        );
        fs::create_dir_all(git_dir.join("hooks")).unwrap();
        fs::write(git_dir.join("hooks").join("reference-transaction"), script).unwrap();
        counter
    }

    /// The reference tries a branch git refused to delete once more after 100 ms (chunk-nxp9v23a.js,
    /// `Ai`, by static reading): a refusal that goes away is no failure.
    #[cfg(windows)]
    #[test]
    fn a_branch_git_refuses_once_is_deleted_by_the_second_try() {
        let run = linked("branch-retry");
        let counter = refuse_ref_updates(&run, 1);
        remove(&run.session, false).unwrap();
        let branch = run.session.branch.clone().unwrap();
        let left = run
            .git
            .run(&run.session.repository, &["branch", "--list", &branch])
            .unwrap();
        assert_eq!(left.trim(), "", "the branch is deleted");
        assert!(!run.session.path.exists(), "the worktree is gone");
        assert_eq!(fs::read_to_string(counter).unwrap().trim(), "2");
    }

    /// A branch git keeps refusing to delete is tried twice, not more, and stays. The worktree is
    /// gone by then, which is what [`worktree::RemovalError::Branch`] says.
    #[cfg(windows)]
    #[test]
    fn a_branch_git_keeps_refusing_is_tried_twice_and_reported() {
        let run = linked("branch-refused");
        let counter = refuse_ref_updates(&run, 99);
        let refused = remove(&run.session, false);
        assert!(
            matches!(refused, Err(worktree::RemovalError::Branch(_))),
            "{refused:?}"
        );
        let branch = run.session.branch.clone().unwrap();
        let left = run
            .git
            .run(&run.session.repository, &["branch", "--list", &branch])
            .unwrap();
        assert!(left.contains(&branch), "the branch stays: {left}");
        assert!(!run.session.path.exists(), "the worktree is gone");
        assert_eq!(fs::read_to_string(counter).unwrap().trim(), "2");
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).unwrap();
        }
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
            // Publish the count last so concurrently spawned Git processes always see a
            // complete list. Ambient also restores it first on drop.
            ("GIT_CONFIG_KEY_0", Some("user.name")),
            ("GIT_CONFIG_VALUE_0", Some("Probe")),
            ("GIT_CONFIG_COUNT", Some("1")),
        ]);
        let made = create(
            &fixture.root,
            Some("login"),
            &Settings::default(),
            std::process::id(),
        )
        .expect("a worktree");
        assert_eq!(made.made_from, Some(fixture.second), "the local HEAD");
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
        let known = Some(fixture.first);
        assert_eq!(made.made_from, known, "the known branch of origin");
    }

    /// The first fetch of origin's branch, which may take ten minutes, ends when the sub-agent the
    /// worktree is for is stopped, and nothing is made then: no folder, no registration, no branch.
    /// One stopped before the fetch asks origin nothing.
    #[test]
    fn a_stopped_agents_first_fetch_is_ended_and_no_worktree_is_made() {
        let accepted = Arc::new(AtomicUsize::new(0));
        let cancel = Cancel::default();
        let port = loopback({
            let (accepted, cancel) = (Arc::clone(&accepted), cancel.clone());
            move |mut stream| {
                accepted.fetch_add(1, Ordering::SeqCst);
                cancel.stop();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(40)));
                let mut sink = [0u8; 1024];
                while stream.read(&mut sink).is_ok_and(|read| read > 0) {}
            }
        });
        let fixture = fixture("fetch-stopped", port);
        let _ambient = Ambient::set(&[("GIT_ALLOW_PROTOCOL", Some("file:http"))]);
        let started = Instant::now();
        for _ in 0..2 {
            let settings = Settings::default();
            let stopped = || cancel.is_cancelled();
            let made = make_for_agent(&fixture.root, "agent-a1", &settings, 7, &stopped);
            assert_eq!(made, Err(worktree::Unmade::Failed(STOPPED.to_owned())));
        }
        let waited = started.elapsed();
        assert_eq!(accepted.load(Ordering::SeqCst), 1, "fetches that asked");
        assert!(
            waited < Duration::from_secs(30),
            "the fetch was not ended, it took {waited:?}"
        );
        assert!(!fixture.root.join(".ryuzi").exists());
        let git = |args: &[&str]| fixture.git.run(&fixture.root, args).unwrap();
        assert_eq!(git(&["worktree", "list"]).lines().count(), 1);
        assert_eq!(git(&["branch", "--list", "worktree-*"]), "");
    }

    /// The variables a built command sets (`None`: removes) in a test's own words.
    fn variables(command: &Command) -> Vec<(String, Option<String>)> {
        let mut seen: Vec<_> = command
            .get_envs()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect();
        seen.sort();
        seen
    }

    /// What `unattended_ssh` makes of the variables and of what `core.sshCommand` says.
    fn unattended(
        command: Option<&str>,
        program: Option<&str>,
        variant: Option<&str>,
        configured: Option<&str>,
    ) -> Option<String> {
        unattended_ssh(command, program, variant, || configured.map(str::to_owned))
    }

    /// The reference's ssh part of a fetch's environment on Windows (chunk-61syjq9n.js `yic` and
    /// `f6n`, which chunk-apeq4vjx.js `d6o` applies; by static reading): the command ssh is
    /// started with is the user's own, with `-o BatchMode=yes` after it, and which one is the
    /// user's own is read in the reference's order: `GIT_SSH_COMMAND`, `core.sshCommand`,
    /// `GIT_SSH`, `ssh`.
    #[test]
    fn a_fetch_on_windows_runs_the_users_ssh_in_batch_mode() {
        /// `GIT_SSH_COMMAND`, `GIT_SSH`, `GIT_SSH_VARIANT`, what `core.sshCommand` says, and the
        /// command ssh is started with.
        type Case = (
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
            Option<&'static str>,
        );
        let cases: &[Case] = &[
            // The variable's command is extended, and beats the configuration and GIT_SSH.
            (
                Some("ssh -i key"),
                Some("/usr/bin/other"),
                None,
                Some("ssh -F config"),
                Some("ssh -i key -o BatchMode=yes"),
            ),
            // Without the variable, the configuration's command is.
            (
                None,
                Some("/usr/bin/other"),
                None,
                Some("ssh -F config"),
                Some("ssh -F config -o BatchMode=yes"),
            ),
            // A command that is only blanks, in either place, is the user's way to say "as it is".
            (Some("  "), None, None, Some("ssh -F config"), None),
            (None, Some("/usr/bin/ssh"), None, Some(" "), None),
            // GIT_SSH is quoted as a shell word when it has to be, and its program is named by it.
            (
                None,
                Some("/usr/bin/ssh"),
                None,
                None,
                Some("/usr/bin/ssh -o BatchMode=yes"),
            ),
            (
                None,
                Some(r"C:\Program Files\PuTTY\plink.exe"),
                None,
                None,
                Some(r"'C:\Program Files\PuTTY\plink.exe' -batch"),
            ),
            // Nothing set: ssh itself.
            (None, None, None, None, Some("ssh -o BatchMode=yes")),
            // plink already in batch mode, and a program that is neither, are left as they are.
            (Some("plink -batch -i key"), None, None, None, None),
            (
                Some("plink -i key"),
                None,
                None,
                None,
                Some("plink -i key -batch"),
            ),
            (Some("C:/tools/tunnel.exe --fast"), None, None, None, None),
            // The program is named by the first word, quoted or not, whatever its folder or case.
            (
                Some(r#""C:\Program Files\Git\usr\bin\SSH.EXE" -i key"#),
                None,
                None,
                None,
                Some(r#""C:\Program Files\Git\usr\bin\SSH.EXE" -i key -o BatchMode=yes"#),
            ),
            (
                Some("'D:/putty/Plink.exe' -P 22"),
                None,
                None,
                None,
                Some("'D:/putty/Plink.exe' -P 22 -batch"),
            ),
            // GIT_SSH_VARIANT says what the program is, unless it says `auto`.
            (
                Some("tunnel --fast"),
                None,
                Some("ssh"),
                None,
                Some("tunnel --fast -o BatchMode=yes"),
            ),
            (
                Some("tunnel --fast"),
                None,
                Some("plink"),
                None,
                Some("tunnel --fast -batch"),
            ),
            (Some("ssh -i key"), None, Some("simple"), None, None),
            (Some("ssh -i key"), None, Some("tortoiseplink"), None, None),
            (Some("ssh -i key"), None, Some("putty"), None, None),
            (
                Some("ssh -i key"),
                None,
                Some("auto"),
                None,
                Some("ssh -i key -o BatchMode=yes"),
            ),
        ];
        for (command, program, variant, configured, expected) in cases {
            assert_eq!(
                unattended(*command, *program, *variant, *configured).as_deref(),
                *expected,
                "GIT_SSH_COMMAND {command:?}, GIT_SSH {program:?}, GIT_SSH_VARIANT {variant:?}, \
                 core.sshCommand {configured:?}"
            );
        }
        // The configuration is read only when the variable does not decide.
        let read = std::cell::Cell::new(false);
        let decided = unattended_ssh(Some("ssh"), None, None, || {
            read.set(true);
            None
        });
        assert_eq!(decided.as_deref(), Some("ssh -o BatchMode=yes"));
        assert!(!read.get(), "core.sshCommand was read");
    }

    /// Elsewhere ssh may not use an askpass program, unless the user chose how it may
    /// (`SSH_ASKPASS_REQUIRE` with something in it), and only where there is a terminal that it
    /// could have asked on (chunk-apeq4vjx.js `d6o`, `b5r`).
    #[test]
    fn a_fetch_elsewhere_takes_ssh_its_askpass_program_away_unless_the_user_chose() {
        assert!(ssh_askpass_off(None, true));
        assert!(ssh_askpass_off(Some(""), true));
        assert!(ssh_askpass_off(Some("  "), true));
        assert!(!ssh_askpass_off(Some("prefer"), true));
        assert!(!ssh_askpass_off(None, false));
    }

    /// The fetch's command carries the ssh variables, and no other git does: a call that never
    /// reaches origin leaves ssh alone, as the reference's other calls do.
    #[cfg(windows)]
    #[test]
    fn the_fetch_command_runs_ssh_in_batch_mode_through_git_ssh_command() {
        let fixture = fixture("fetch-ssh", 9);
        // No other configuration than the repository's says what `core.sshCommand` is.
        let empty = fixture.probe.with_file_name("empty.gitconfig");
        fs::write(&empty, "").unwrap();
        let empty = forward(&empty);
        let ssh = |command: Option<&str>, program: Option<&str>| {
            let _ambient = Ambient::set(&[
                ("GIT_CONFIG_GLOBAL", Some(empty.as_str())),
                ("GIT_CONFIG_NOSYSTEM", Some("1")),
                ("GIT_SSH_COMMAND", command),
                ("GIT_SSH", program),
                ("GIT_SSH_VARIANT", None),
                ("SSH_ASKPASS_REQUIRE", None),
            ]);
            let fetch = variables(&fixture.git.fetch_command("main"));
            let other = variables(&fixture.git.command(&fixture.root, &["status"]));
            let pick = |seen: &[(String, Option<String>)], name: &str| {
                seen.iter()
                    .find(|(seen, _)| seen == name)
                    .map(|(_, value)| value.clone())
            };
            assert_eq!(
                pick(&other, "GIT_SSH_COMMAND"),
                None,
                "a call that is no fetch"
            );
            assert_eq!(
                pick(&fetch, "SSH_ASKPASS_REQUIRE"),
                None,
                "windows has no askpass setting"
            );
            (pick(&fetch, "GIT_SSH_COMMAND"), pick(&fetch, "GIT_SSH"))
        };
        // The variable's command is extended, and GIT_SSH, which it overrides, is removed.
        assert_eq!(
            ssh(Some("ssh -i key"), Some("/usr/bin/other")),
            (
                Some(Some("ssh -i key -o BatchMode=yes".to_owned())),
                Some(None)
            )
        );
        // Nothing set and nothing configured: ssh itself.
        assert_eq!(
            ssh(None, None),
            (Some(Some("ssh -o BatchMode=yes".to_owned())), Some(None))
        );
        // A command that is only blanks is left as it is.
        assert_eq!(ssh(Some(" "), None), (None, None));
        // The repository's configuration is read when the variable is not set.
        fixture
            .git
            .run(
                &fixture.root,
                &["config", "core.sshCommand", "ssh -F config"],
            )
            .unwrap();
        assert_eq!(
            ssh(None, Some("/usr/bin/other")),
            (
                Some(Some("ssh -F config -o BatchMode=yes".to_owned())),
                Some(None)
            )
        );
        fixture
            .git
            .run(&fixture.root, &["config", "core.sshCommand", " "])
            .unwrap();
        assert_eq!(ssh(None, Some("/usr/bin/other")), (None, None));
    }

    /// The same on the other systems, where git reads `SSH_ASKPASS_REQUIRE`.
    #[cfg(not(windows))]
    #[test]
    fn the_fetch_command_takes_ssh_its_askpass_program_away() {
        let fixture = fixture("fetch-ssh", 9);
        let seen = |require: Option<&str>| {
            let _ambient =
                Ambient::set(&[("GIT_SSH_COMMAND", None), ("SSH_ASKPASS_REQUIRE", require)]);
            let fetch = variables(&fixture.git.fetch_command("main"));
            let other = variables(&fixture.git.command(&fixture.root, &["status"]));
            assert!(
                other.iter().all(|(name, _)| !name.starts_with("SSH_")),
                "a call that is no fetch"
            );
            assert!(
                fetch.iter().all(|(name, _)| name != "GIT_SSH_COMMAND"),
                "only windows composes the command"
            );
            fetch
                .into_iter()
                .filter(|(name, _)| name.starts_with("SSH_"))
                .collect::<Vec<_>>()
        };
        let off = vec![
            ("SSH_ASKPASS".to_owned(), Some("false".to_owned())),
            ("SSH_ASKPASS_REQUIRE".to_owned(), Some("never".to_owned())),
        ];
        // Only where a terminal could have been asked.
        assert_eq!(
            seen(None),
            if has_terminal() { off.clone() } else { vec![] }
        );
        assert_eq!(seen(Some(" ")), if has_terminal() { off } else { vec![] });
        // The user's own choice stays.
        assert_eq!(seen(Some("prefer")), vec![]);
    }
}
