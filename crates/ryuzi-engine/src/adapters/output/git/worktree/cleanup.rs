//! The cleanup of old worktrees that Ryuzi made for agents and that nobody uses any more: a
//! sub-agent that was stopped with its process, or whose worktree was kept and never looked at,
//! leaves one behind (fixtures/background/worktree-cleanup-print.json; the comparator's
//! chunk-nxp9v23a.js `Pca` and `jSe`, by static reading). It takes a worktree only when nothing in
//! it or about it could be anybody's work, and keeps it whenever git or the system does not say so
//! clearly. It asks nobody and tells the debug log alone.
//!
//! A worktree is taken in steps, so that a process that enters it or a run that ends in the middle
//! costs nobody anything. It is moved aside in one step, which Windows refuses while somebody works
//! in it or has a file of it open; it is looked at once more there, where no agent looks for it; its
//! branch goes; its files go, those that git ignores first; and last git forgets it. A run that finds
//! one left aside goes on with it.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime};
use std::{env, thread};

use super::{again, listed, said, unattended, Git, Listed, Unfinished, LIST};
use crate::adapters::output::{daemon, files, process, profile, settings};
use crate::domain::removal::is_commit;
use crate::domain::worktree;

/// How long after a launch the cleanup begins, so that it holds up no start: the recording's.
const DELAY: Duration = Duration::from_secs(5);

/// How long a repository is left alone after a cleanup.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The file of the data directory that names, for each repository, the time of its last cleanup in
/// milliseconds since the Unix epoch, and the most of it that is read.
const RECORD: &str = "worktree-cleanup.json";
const RECORD_MOST: u64 = 1 << 20;

/// What stands before the name of a worktree that is being removed.
const ASIDE: &str = ".removing-";

/// Why one goes back that somebody comes to while it is looked at.
const WANTED: &str = "it is not old any more";

/// The files in the common git directory whose locks a cleanup holds while it runs, and whoever
/// enters or moves aside an agent's worktree while it does. The files stay; the system lets a lock
/// go with the process that held it.
const RUNNING: &str = "ryuzi-worktree-cleanup.lock";
const ENTERING: &str = "ryuzi-worktree-entering.lock";

/// How long the entering of a worktree and its moving aside wait for each other, and how long the
/// entering of one waits that stays at its place: the cleanup looks at another one then. In that
/// time git has moved the folder, if the cleanup was just about to.
const ENTERING_LIMIT: Duration = Duration::from_secs(30);
const PASSING_LIMIT: Duration = Duration::from_secs(3);

/// How long git may take over one question. A worktree it says nothing of in time is kept.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);

/// What git keeps in a checkout's own git directory while an operation on it is not finished or
/// another git works on it, and the folder of its submodules.
const UNFINISHED: [&str; 11] = [
    "MERGE_HEAD",
    "MERGE_AUTOSTASH",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "rebase-merge",
    "rebase-apply",
    "sequencer",
    "index.lock",
    "HEAD.lock",
    "modules",
];

/// The folder of a repository's own, of git and of those whose commits git knows nothing of.
const REPOSITORIES: [&str; 4] = [".git", ".hg", ".jj", ".svn"];

/// The variables that would have git work on another repository than the one of its folder, and the
/// one that names a program by which it asks a person whether to try again.
const ELSEWHERE: [&str; 9] = [
    "GIT_ASK_YESNO",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
];

/// Begins the [`daily`] cleanup of the repository around `workspace` beside a Session that starts
/// there. Nothing waits for it: one that has not finished when the process ends is gone on with by
/// a later one.
pub fn start(workspace: &Path, log: impl Fn(&str) + Send + 'static) {
    let workspace = workspace.to_owned();
    // Without a thread there is no cleanup this time.
    let _ = thread::Builder::new().spawn(move || {
        thread::sleep(delay());
        daily(&workspace, &log);
    });
}

fn delay() -> Duration {
    #[cfg(feature = "testing")]
    if let Some(delay) = env::var("RYUZI_TEST_WORKTREE_CLEANUP_DELAY_MS")
        .ok()
        .and_then(|delay| delay.parse().ok())
    {
        return Duration::from_millis(delay);
    }
    DELAY
}

/// Removes the old worktrees of agents in the repository around `workspace` when its last cleanup
/// is a day ago, and records this one. What is old is what `cleanupPeriodDays` says
/// ([`settings::cleanup_period`]). Only a main checkout that is trusted itself is cleaned up.
fn daily(workspace: &Path, log: &dyn Fn(&str)) {
    match due(workspace, log) {
        Ok(()) => log("The cleanup of agents' old worktrees has ended."),
        Err(why) => log(&format!("No cleanup of agents' old worktrees: {why}.")),
    }
}

fn due(workspace: &Path, log: &dyn Fn(&str)) -> Result<(), String> {
    let (root, trusted) = profile::print_trust(workspace);
    if !trusted {
        return Err("the repository is not trusted".to_owned());
    }
    if missing(&root.join(".ryuzi").join("worktrees")) {
        return Err("there are no worktrees".to_owned());
    }
    let period = settings::cleanup_period(workspace)
        .ok_or("cleanupPeriodDays or a settings file with it is not valid")?;
    let record = profile::data_dir()
        .ok_or("there is no profile")?
        .join(RECORD);
    // One that is broken tells of no cleanup, and this one writes it anew.
    let known = profile::read_cache(&record, RECORD_MOST).map_err(|error| error.to_string())?;
    let known = known.unwrap_or_default();
    let (key, now) = (profile::project_key(&root), process::now_ms());
    let last = known.get(&key).and_then(serde_json::Value::as_u64);
    if last.is_some_and(|last| last <= now && u128::from(now - last) < DAY.as_millis()) {
        return Err("the last one is less than a day ago".to_owned());
    }
    let cutoff = SystemTime::now()
        .checked_sub(period)
        .ok_or("cleanupPeriodDays reaches back too far")?;
    remove_old(&root, cutoff, log)?;
    let recorded = profile::update_cache(&record, RECORD_MOST, |state| {
        state.insert(key, now.into());
    });
    if let Err(error) = recorded {
        log(&format!(
            "The next start cleans up agents' old worktrees again, since this time could not be \
             recorded: {error}."
        ));
    }
    Ok(())
}

/// Removes the worktrees that Ryuzi made for agents in the repository whose main checkout is
/// `root`, that nobody used since `cutoff` and that hold nothing of anybody's, each with its
/// branch. `log` is told of each that goes and why another one stays. An error says why none was
/// looked at.
pub fn remove_old(root: &Path, cutoff: SystemTime, log: &dyn Fn(&str)) -> Result<(), String> {
    match Cleanup::of(root, cutoff, log)? {
        Some(cleanup) => cleanup.run(),
        None => Ok(()),
    }
}

/// Keeps the cleanup of every process away from the worktree at `path` from now on, when it is an
/// agent's ([`entering`]). False when the folder is not there.
pub(in crate::adapters::output) fn enter(path: &Path) -> bool {
    let _entering = entering(path);
    path.is_dir()
}

/// As [`enter`], and locks the worktree for a sub-agent of the process `pid` that goes on in it,
/// until the Session it gives is unlocked. None when it is no agent's worktree or somebody holds
/// it; the lock of a run whose process has ended holds nothing any more.
pub(in crate::adapters::output) fn hold(path: &Path, pid: u32) -> Option<worktree::Session> {
    let name = agents(path)?;
    let _entering = entering(path);
    let git = Git::here(path)?;
    let entry = git.registered(path).ok()??;
    if !entry.managed {
        return None;
    }
    if let Some(lock) = &entry.lock {
        if !worktree::agent_lock_owner(name, lock).is_some_and(process::gone) {
            return None;
        }
        git.unlock(&entry.path).ok()?;
    }
    let lock = worktree::agent_lock_reason(name, pid);
    let target = entry.path.to_string_lossy();
    git.run(&git.root, &["worktree", "lock", "--reason", &lock, &target])
        .ok()?;
    Some(worktree::Session {
        original: git.root.clone(),
        path: entry.path,
        branch: entry.branch,
        repository: git.root,
        lock: Some(lock),
        made_from: None,
    })
}

/// The name of the worktree at `path`, when it is one that Ryuzi gives an agent's.
fn agents(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let managed = path.parent()?.ends_with(".ryuzi/worktrees");
    (managed && worktree::is_agents(name)).then_some(name)
}

/// Has the worktree at `path`, when it is an agent's, count as changed now, as the reference does
/// with one that is entered again, and holds the cleanup off until the file it gives is dropped. One
/// that a cleanup has moved aside comes back as long as all of it is there. Where the cleanup does
/// not let go in time the entering goes on: it looks for that mark once more before it takes
/// anything. A worktree that is neither there nor on its way out waits for nothing.
pub(super) fn entering(path: &Path) -> Option<File> {
    let name = agents(path)?;
    let aside = path.with_file_name(aside(name));
    if missing(path) && missing(&aside) {
        return None;
    }
    let common = files::common_directory(path)?;
    let started = Instant::now();
    let held = loop {
        for place in [path, &aside] {
            let _ = changed(place, SystemTime::now());
        }
        if let Some(held) = lock(&common.join(ENTERING), Duration::from_millis(100)).ok()? {
            break held;
        }
        let limit = match missing(path) {
            true => ENTERING_LIMIT,
            false => PASSING_LIMIT,
        };
        if started.elapsed() >= limit {
            return None;
        }
    };
    if missing(path) {
        let root = path.ancestors().nth(3)?;
        if let Ok(Some(cleanup)) = Cleanup::of(root, SystemTime::now(), &|_| {}) {
            let _ = cleanup.restore(name);
        }
    }
    Some(held)
}

/// Sets the time the folder at `path` last changed, or a link's own.
fn changed(path: &Path, at: SystemTime) -> io::Result<()> {
    let mut options = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_WRITE_ATTRIBUTES,
        };
        options
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.read(true).custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)?.set_modified(at)
}

/// The lock of `file`, which is made when it is not there and held until the value is dropped;
/// None when another holds it for longer than `limit`.
fn lock(file: &Path, limit: Duration) -> io::Result<Option<File>> {
    let mut options = File::options();
    let file = (options.read(true).write(true).create(true).truncate(false)).open(file)?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) if started.elapsed() >= limit => return Ok(None),
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// Whether it is certain that nothing is at `path`.
fn missing(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// Whether the folder at `path`, a real path as the system spells it, leads to itself: neither it
/// nor a folder above it was replaced by a link, and no volume is mounted at it, which has that
/// path for its own when it has no drive letter.
fn direct(path: &Path) -> Result<(), String> {
    let real = fs::canonicalize(path).and_then(|real| Ok((real, fs::symlink_metadata(path)?)));
    match real {
        Ok((real, at)) if real == path && at.is_dir() => Ok(()),
        Ok(_) => Err(format!("{} leads elsewhere", path.display())),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Whether what is at `path` last changed before `cutoff`.
fn old(path: &Path, cutoff: SystemTime) -> Result<(), String> {
    match fs::symlink_metadata(path).and_then(|at| at.modified()) {
        Ok(changed) if changed < cutoff => Ok(()),
        Ok(_) => Err(format!("it is not old, by {}", path.display())),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// What git tells of the files in a worktree, by their paths below it.
struct Files {
    tracked: HashSet<PathBuf>,
    /// The files it ignores. A folder stands for all that it holds.
    ignored: BTreeSet<PathBuf>,
}

/// A run in one repository.
struct Cleanup<'a> {
    git: Git,
    /// The common git directory and the folder of the worktrees Ryuzi makes, as real paths.
    common: PathBuf,
    managed: PathBuf,
    cutoff: SystemTime,
    /// How long git may take over one question.
    limit: Duration,
    /// The folder of the worktree that was moved aside and that whoever enters it can have back.
    watched: RefCell<Option<PathBuf>>,
    log: &'a dyn Fn(&str),
}

impl<'a> Cleanup<'a> {
    /// The cleanup of the repository whose main checkout is `root`; None when it has no folder of
    /// worktrees.
    fn of(root: &Path, cutoff: SystemTime, log: &'a dyn Fn(&str)) -> Result<Option<Self>, String> {
        let real = fs::canonicalize(root).map_err(|error| error.to_string())?;
        let (common, project) = (real.join(".git"), real.join(".ryuzi"));
        let managed = project.join("worktrees");
        if missing(&managed) {
            return Ok(None);
        }
        if !common.is_dir() {
            return Err("it is not the main checkout of a repository".to_owned());
        }
        for folder in [&common, &project, &managed] {
            direct(folder)?;
        }
        Ok(Some(Cleanup {
            git: Git::at(root).ok_or("git was not found on PATH")?,
            common,
            managed,
            cutoff,
            limit: ANSWER_LIMIT,
            watched: RefCell::default(),
            log,
        }))
    }

    fn run(&self) -> Result<(), String> {
        let _running = lock(&self.common.join(RUNNING), Duration::ZERO)
            .map_err(|error| error.to_string())?
            .ok_or("another process does it now")?;
        let checkouts = self.checkouts()?;
        for entry in &checkouts {
            let Some(folder) = entry.path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            let begun = folder.strip_prefix(ASIDE);
            let name = begun.unwrap_or(folder);
            if !worktree::is_agents(name) || !self.is_at(entry, folder) {
                continue;
            }
            let done = match begun {
                Some(_) => self.finish(name, None),
                None => self.take(name, &checkouts),
            };
            let path = entry.path.with_file_name(name);
            let (path, aside) = (path.display(), aside(name));
            (self.log)(&match done {
                Ok(()) => format!("Removed the old worktree {path}."),
                Err(why) => {
                    // What git says after its first line is meant for a person at a prompt.
                    let why = why.lines().next().unwrap_or_default().trim_end_matches('.');
                    let there = begun.is_none() && !missing(&self.managed.join(name));
                    match there || missing(&self.managed.join(&aside)) {
                        true => format!("Kept the worktree {path}: {why}."),
                        false => {
                            format!(
                                "The old worktree {path}, now {aside}, is not removed yet: {why}."
                            )
                        }
                    }
                }
            });
        }
        Ok(())
    }

    /// Removes the worktree `name` when it is old and nothing keeps it; else why it stays. The first
    /// look is at what git listed when the run began, in `checkouts`: it lists many slowly.
    fn take(&self, name: &str, checkouts: &[Listed]) -> Result<(), String> {
        let (place, aside) = (self.managed.join(name), self.managed.join(aside(name)));
        if missing(&place) && aside.join(".git").is_file() {
            // A run was ended after it moved the folder and before git knew.
            let entering = self.entering()?;
            self.tell(&["worktree", "repair", &self.shown(&aside)])?;
            return self.finish(name, Some(entering));
        }
        old(&place, self.cutoff)?;
        self.unused(name, name, checkouts)?;
        let entering = self.entering()?;
        self.move_aside(name)?;
        self.finish(name, Some(entering))
    }

    /// Holds off whoever enters or makes a worktree ([`entering`]).
    fn entering(&self) -> Result<File, String> {
        lock(&self.common.join(ENTERING), ENTERING_LIMIT)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "a worktree is being entered".to_owned())
    }

    /// Moves the worktree `name` aside in one step, unless somebody came to it meanwhile.
    fn move_aside(&self, name: &str) -> Result<(), String> {
        let checkouts = self.checkouts()?;
        let entry = self.entry(&checkouts, name)?;
        old(&self.managed.join(name), self.cutoff)?;
        free(name, entry)?;
        let aside = aside(name);
        if !missing(&self.managed.join(&aside)) {
            return Err(format!("{aside} is there"));
        }
        let from = entry.path.to_string_lossy();
        let to = entry.path.with_file_name(aside);
        if entry.locked {
            self.tell(&["worktree", "unlock", &from])?;
        }
        self.tell(&["worktree", "move", &from, &to.to_string_lossy()])?;
        Ok(())
    }

    /// Goes on with the worktree `name` that was moved aside, by this run or an earlier one. One
    /// that something keeps goes back to its place while all of it is there. Nobody enters it or
    /// makes a new one while it is `entering`.
    fn finish(&self, name: &str, entering: Option<File>) -> Result<(), String> {
        let folder = aside(name);
        let place = self.managed.join(&folder);
        let checkouts = self.checkouts()?;
        let entry = self.entry(&checkouts, &folder)?;
        let shown = entry.path.to_string_lossy();
        let forget = ["worktree", "remove", "--force", &shown];
        if entry.branch.is_none() && missing(&place.join(".git")) {
            // A run was ended after all files had gone.
            return match fs::remove_dir(&place) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
                _ => self.tell(&forget).map(drop),
            };
        }
        // One that has no branch any more nobody can have back, and nobody waits for the look.
        let whole = entry.branch.is_some();
        let entering = match entering {
            None if whole => Some(self.entering()?),
            held => held,
        };
        self.watched.replace(whole.then(|| place.clone()));
        let looked = self.unused(name, &folder, &checkouts);
        self.watched.replace(None);
        let head = entry.head.as_deref().unwrap_or_default();
        let looked = looked.and_then(|ignored| {
            if whole {
                // From here on what is missing in the folder is what a run has deleted.
                let detach = ["update-ref", "--no-deref", "HEAD", head, head];
                said_by(self.command(&entry.path, &detach))?;
            }
            Ok(ignored)
        });
        let ignored = match looked {
            Ok(ignored) => ignored,
            Err(why) => {
                if whole && missing(&self.managed.join(name)) {
                    self.put_back(entry, name)
                        .map_err(|error| format!("{why}, and it cannot go back: {error}"))?;
                }
                return Err(why);
            }
        };
        let entering = entering.map_or_else(|| self.entering(), Ok)?;
        self.leave_word(entry, name, head, &ignored);
        self.forget_branch(name, head)?;
        drop(entering);
        empty(&place, &ignored)
            .map_err(|error| format!("its files could not all be deleted: {error}"))?;
        self.tell(&forget).map(drop)
    }

    /// Tells the log, before anything goes, what a person needs to have the branch again and what
    /// goes for good.
    fn leave_word(&self, entry: &Listed, name: &str, head: &str, ignored: &BTreeSet<PathBuf>) {
        const SHOWN: usize = 10;
        let (path, branch) = (entry.path.with_file_name(name), worktree::branch(name));
        let shown: Vec<_> = (ignored.iter().take(SHOWN))
            .map(|path| path.to_string_lossy())
            .collect();
        let shown = match (shown.join(", "), ignored.len().saturating_sub(SHOWN)) {
            (shown, _) if shown.is_empty() => shown,
            (shown, 0) => format!(" Git ignores in it: {shown}."),
            (shown, more) => format!(" Git ignores in it: {shown} and {more} more."),
        };
        (self.log)(&format!(
            "Removing the old worktree {} of the branch {branch}, which was at {head}.{shown}",
            path.display()
        ));
    }

    /// Puts the worktree `name`, which git lists as `entry`, back to its place.
    fn put_back(&self, entry: &Listed, name: &str) -> Result<(), String> {
        let (from, to) = (&entry.path, entry.path.with_file_name(name));
        let [from, to] = [from.to_string_lossy(), to.to_string_lossy()];
        self.tell(&["worktree", "move", "--force", "--force", &from, &to])
            .map(drop)
    }

    /// Clears the way for whoever enters or makes the worktree `name`, which is not at its place,
    /// after a run that was ended in the middle: it goes back while all of it is there, and else its
    /// branch goes.
    fn restore(&self, name: &str) -> Result<(), String> {
        let folder = aside(name);
        let place = self.managed.join(&folder);
        let checkouts = self.checkouts()?;
        if self.entry(&checkouts, name).is_ok() && place.join(".git").is_file() {
            // git was not told of the move yet.
            return fs::rename(&place, self.managed.join(name)).map_err(|error| error.to_string());
        }
        let entry = self.entry(&checkouts, &folder)?;
        match &entry.head {
            _ if entry.branch.is_some() => self.put_back(entry, name),
            Some(head) => self.forget_branch(name, head),
            None => Ok(()),
        }
    }

    /// Deletes the branch of the worktree `name`, which was at the commit `head`, unless it went on
    /// from there. A new worktree of this name has it for its own, also while it is on none.
    fn forget_branch(&self, name: &str, head: &str) -> Result<(), String> {
        let branch = worktree::branch(name);
        let reference = format!("refs/heads/{branch}");
        let there = self.ask(&[
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            &reference,
        ])?;
        let used = (self.checkouts()?.iter())
            .any(|other| other.branch.as_ref() == Some(&branch) || self.is_at(other, name));
        let wanted = format!("{head} {reference}");
        if used || !there.lines().any(|line| line == wanted) {
            return Ok(());
        }
        self.tell(&["update-ref", "--no-deref", "-d", &reference, head])?;
        // Where a push was told to remember its remote, as `git branch -D` forgets it too.
        let remembered = format!("branch.{branch}");
        let _ = self.tell(&["config", "--local", "--remove-section", &remembered]);
        Ok(())
    }

    /// What git ignores in the worktree `name`, in the folder `folder` of the managed ones and one of
    /// the `checkouts` git lists, when nothing says that it could be anybody's work or that somebody
    /// uses it; else what does.
    fn unused(
        &self,
        name: &str,
        folder: &str,
        checkouts: &[Listed],
    ) -> Result<BTreeSet<PathBuf>, String> {
        let place = self.managed.join(folder);
        direct(&place)?;
        let entry = self.entry(checkouts, folder)?;
        let branch = worktree::branch(name);
        match &entry.branch {
            Some(on) if *on != branch => return Err(format!("it is on the branch {on}")),
            None if folder == name => return Err("it is on no branch".to_owned()),
            _ => {}
        }
        let on_it = checkouts
            .iter()
            .filter(|other| other.branch == entry.branch);
        if entry.branch.is_some() && on_it.count() > 1 {
            return Err("another checkout is on its branch".to_owned());
        }
        free(name, entry)?;
        nobody_works_in(&place, &entry.path.with_file_name(name))?;
        let (own, base) = self.untouched(&place, &entry.path)?;
        if entry.branch.is_some() {
            self.not_worked_in(&own)?;
        }
        let files = self.nothing_to_commit(&place, entry)?;
        self.no_commits(entry, &branch, &base)?;
        self.only_files(&place, &files, entry.branch.is_none())
    }

    /// Whether git last did something in the worktree whose git directory is `own` before the
    /// cutoff. A commit does not change the folder of a worktree, and its lock names a process
    /// that another machine may run. The upkeep of the repository changes only the folders here,
    /// and a cleanup that moves a worktree only `gitdir`.
    fn not_worked_in(&self, own: &Path) -> Result<(), String> {
        for entry in fs::read_dir(own).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            if !path.is_dir() && !path.ends_with("gitdir") {
                old(&path, self.cutoff)?;
            }
        }
        Ok(())
    }

    /// The git directory of the worktree at `place` and the commit it was made from, when git works
    /// in that very folder and no operation of git in it is unfinished.
    fn untouched(&self, place: &Path, shown: &Path) -> Result<(PathBuf, String), String> {
        let asked = [
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--absolute-git-dir",
        ];
        let told = self.ask_in(shown, &asked)?;
        let mut told = told.lines().map(|line| fs::canonicalize(line).ok());
        let top = told.next().flatten();
        let own = told.next().flatten().unwrap_or_default();
        if top.as_deref() != Some(place) || own.parent() != Some(&self.common.join("worktrees")) {
            return Err("git works in another folder there".to_owned());
        }
        if let Some(file) = UNFINISHED.iter().find(|file| !missing(&own.join(file))) {
            return Err(format!("its git directory holds {file}"));
        }
        // Refs of its own, as those of a bisection, may name commits nothing else has.
        let mut folders = vec![own.join("refs")];
        while let Some(folder) = folders.pop().filter(|folder| !missing(folder)) {
            for entry in fs::read_dir(folder).map_err(|error| error.to_string())? {
                let entry = entry.map_err(|error| error.to_string())?;
                match entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    true => folders.push(entry.path()),
                    false => return Err("it has refs of its own".to_owned()),
                }
            }
        }
        let base = fs::read_to_string(own.join(worktree::BASE_FILE)).unwrap_or_default();
        match base.trim() {
            base if is_commit(base) => Ok((own, base.to_owned())),
            _ => Err("the commit it was made from is not known".to_owned()),
        }
    }

    /// The files of the worktree, when git finds every one it tracks as it was committed, no other
    /// one but those it ignores, and no submodule. In a folder that holds no branch any more, files
    /// may be missing: a run deleted them.
    fn nothing_to_commit(&self, place: &Path, entry: &Listed) -> Result<Files, String> {
        let mut files = Files {
            tracked: HashSet::new(),
            ignored: BTreeSet::new(),
        };
        // Git says nothing of a change to a file it was told not to look at.
        let tracked = self.ask_in(&entry.path, &["ls-files", "-v", "-s", "-z"])?;
        for file in tracked.split('\0').filter(|file| !file.is_empty()) {
            let (about, path) = file.split_once('\t').ok_or("git lists files unclearly")?;
            let hidden = about.starts_with(|tag: char| tag.is_ascii_lowercase());
            if about
                .get(2..)
                .is_some_and(|mode| mode.starts_with("160000"))
            {
                return Err(format!("{path} is a submodule"));
            }
            if hidden || about.starts_with('S') && !missing(&place.join(path)) {
                return Err(format!("git was told not to look at {path}"));
            }
            files.tracked.insert(path.into());
        }
        let status = [
            "status",
            "--porcelain",
            "-z",
            "--untracked-files=normal",
            "--ignored=matching",
            "--ignore-submodules=none",
        ];
        let status = self.answer(&entry.path, &status)?;
        // What it cannot look at it passes over with no more than a warning.
        let warned = String::from_utf8_lossy(&status.stderr).into_owned();
        let told = said(status)?;
        if let Some(line) = warned.lines().next() {
            return Err(format!("git status says \"{line}\""));
        }
        for line in told.split('\0').filter(|line| !line.is_empty()) {
            match line.split_at_checked(3) {
                Some(("!! ", path)) => {
                    files.ignored.insert(path.trim_end_matches('/').into());
                }
                Some((" D ", _)) if entry.branch.is_none() => {}
                _ => return Err(format!("git status lists \"{line}\"")),
            }
        }
        Ok(files)
    }

    /// What git ignores in the folder `place`, when it holds nothing but `files`, links among them,
    /// which are taken away without what they lead to, and empty folders. Git passes over what it
    /// does not expect, such as a link in place of a folder. No other repository may be there, whose
    /// commits git does not count here, no volume that is mounted in the folder, and nothing that
    /// changed since the cutoff: that is how somebody who works below the top of the folder is seen,
    /// who may have committed all of it. A run that has `begun` to delete changed the times itself.
    fn only_files(
        &self,
        place: &Path,
        files: &Files,
        begun: bool,
    ) -> Result<BTreeSet<PathBuf>, String> {
        let mut found = BTreeSet::new();
        let mut folders = vec![(place.to_owned(), false)];
        while let Some((folder, ignored)) = folders.pop() {
            if self.wanted() {
                return Err(WANTED.to_owned());
            }
            let unread = |error: io::Error| format!("{}: {error}", folder.display());
            if !can_be_emptied(&folder) {
                return Err(format!("{} cannot be emptied", folder.display()));
            }
            if !begun {
                old(&folder, self.cutoff)?;
            }
            let mut bare = 0;
            for entry in fs::read_dir(&folder).map_err(unread)? {
                let entry = entry.map_err(unread)?;
                let (name, path) = (entry.file_name(), entry.path());
                if folder == place && name == ".git" {
                    continue;
                }
                let about = entry.metadata().map_err(unread)?;
                if (REPOSITORIES.iter()).any(|kind| name.eq_ignore_ascii_case(kind)) {
                    return Err(format!("{} is another repository", folder.display()));
                }
                let below = path.strip_prefix(place).unwrap_or(&path);
                let listed = files.ignored.contains(below);
                let ignored = ignored || listed;
                if listed {
                    found.insert(below.to_owned());
                }
                if about.is_dir() {
                    bare += usize::from(name == "objects" || name == "refs");
                    folders.push((path, ignored));
                    continue;
                }
                if !ignored && !files.tracked.contains(below) {
                    return Err(format!("git says nothing of {}", path.display()));
                }
                if about.is_symlink() {
                    let target = fs::read_link(&path).map_err(unread)?;
                    if cfg!(windows) && target.to_string_lossy().contains("Volume{") {
                        return Err(format!("a volume is mounted at {}", path.display()));
                    }
                }
                if !begun && about.modified().map_err(unread)? >= self.cutoff {
                    return Err(format!("it is not old, by {}", path.display()));
                }
                bare += usize::from(name == "HEAD");
            }
            if bare == 3 {
                return Err(format!("{} is another repository", folder.display()));
            }
        }
        Ok(found)
    }

    /// Whether somebody wants the worktree back that this run looks at ([`entering`]).
    fn wanted(&self) -> bool {
        let watched = self.watched.borrow();
        (watched.as_ref()).is_some_and(|place| old(place, self.cutoff).is_err())
    }

    /// Whether the worktree `entry`, made on `branch` from the commit `base`, has no commit that is
    /// on no remote, and none that goes with its branch, and no stash was made on it.
    fn no_commits(&self, entry: &Listed, branch: &str, base: &str) -> Result<(), String> {
        let head = entry.head.as_deref().filter(|head| is_commit(head));
        let head = head.ok_or("its commit is not known")?;
        let without = |others: &[&str]| {
            let mut args = vec!["rev-list", "--max-count=1", head, "--not"];
            args.extend(others);
            Ok::<bool, String>(self.ask(&args)?.trim().is_empty())
        };
        if head != base && !without(&["--remotes"])? {
            return Err("it has a commit that is on no remote".to_owned());
        }
        let own = format!("--exclude={branch}");
        if !without(&[&own, "--branches", "--tags", "--remotes"])? {
            return Err("nothing else has its commit".to_owned());
        }
        let made_on = [format!("WIP on {branch}: "), format!("On {branch}: ")];
        let stashes = self.ask(&["stash", "list", "--format=%gs"])?;
        match (stashes.lines()).any(|stash| made_on.iter().any(|on| stash.starts_with(on))) {
            true => Err("a stash was made in it".to_owned()),
            false => Ok(()),
        }
    }

    /// The checkouts of the repository, the main one first.
    fn checkouts(&self) -> Result<Vec<Listed>, String> {
        Ok(listed(&again(|| self.ask(&LIST))?))
    }

    /// The one of `checkouts` in the folder `folder` of the managed ones.
    fn entry<'l>(&self, checkouts: &'l [Listed], folder: &str) -> Result<&'l Listed, String> {
        (checkouts.iter().find(|entry| self.is_at(entry, folder)))
            .ok_or_else(|| "git does not list it".to_owned())
    }

    /// Whether git lists `entry` as the folder `folder` of the managed ones, there or gone.
    fn is_at(&self, entry: &Listed, folder: &str) -> bool {
        let parent = entry
            .path
            .parent()
            .and_then(|dir| fs::canonicalize(dir).ok());
        entry.path.file_name() == Some(OsStr::new(folder)) && parent.as_ref() == Some(&self.managed)
    }

    /// A folder of the managed ones as git is told of it: below the root as it was given, since git
    /// does not take every real path of Windows.
    fn shown(&self, place: &Path) -> String {
        let folder = place.file_name().unwrap_or_default();
        let managed = self.git.root.join(".ryuzi").join("worktrees");
        managed.join(folder).to_string_lossy().into_owned()
    }

    /// git for `args` in `dir`, which runs no hook, no file monitor and no check of signatures that
    /// a configuration names, only its filters, as every `git status` does. It fetches nothing and
    /// works on the repository of that folder whatever the environment says.
    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut all = vec!["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor="];
        all.extend(["-c", "log.showSignature=false"]);
        // Windows has files with longer paths than git takes by itself.
        all.extend(["-c", "core.longpaths=true", "--no-optional-locks"]);
        all.extend(args);
        let mut command = self.git.command(dir, &all);
        command.env("GIT_NO_LAZY_FETCH", "1");
        for name in ELSEWHERE {
            command.env_remove(name);
        }
        command
    }

    /// What git answers in the main checkout to a question, which changes nothing.
    fn ask(&self, args: &[&str]) -> Result<String, String> {
        self.ask_in(&self.git.root, args)
    }

    /// What git answers in `dir`.
    fn ask_in(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        said(self.answer(dir, args)?)
    }

    /// The answer itself. Git is ended when it takes too long, and with this process.
    fn answer(&self, dir: &Path, args: &[&str]) -> Result<Output, String> {
        match unattended::run_at_once(self.command(dir, args), self.limit, &|| self.wanted()) {
            Ok(output) => Ok(output),
            Err(Unfinished::Failed(error)) => Err(error.to_string()),
            Err(Unfinished::Stopped) => Err(WANTED.to_owned()),
            Err(_) => Err(format!("git {} did not answer in time", args[0])),
        }
    }

    /// Has git change something from the main checkout. It is let finish, also when this process
    /// ends: each change is one step that must not stop in the middle.
    fn tell(&self, args: &[&str]) -> Result<String, String> {
        said_by(self.command(&self.git.root, args))
    }
}

fn said_by(mut command: Command) -> Result<String, String> {
    said(command.output().map_err(|error| error.to_string())?)
}

/// The folder a worktree has while it is being removed.
fn aside(name: &str) -> String {
    format!("{ASIDE}{name}")
}

/// Whether the worktree `name` that git lists as `entry` has no lock, or that of an agent whose
/// process has ended.
fn free(name: &str, entry: &Listed) -> Result<(), String> {
    let owner = (entry.lock.as_deref()).and_then(|lock| worktree::agent_lock_owner(name, lock));
    match entry.locked && !owner.is_some_and(process::gone) {
        true => Err("it is locked".to_owned()),
        false => Ok(()),
    }
}

/// Whether no Session and no process works in the folder `place` of a worktree, whose own place is
/// `shown`, as far as this can be told here. Windows does not let go of a folder a process works
/// in, so what is missed is told by the move.
fn nobody_works_in(place: &Path, shown: &Path) -> Result<(), String> {
    let own = env::current_dir().and_then(fs::canonicalize);
    let own = own.is_ok_and(|own| own.starts_with(place));
    if own || daemon::occupied(place) || daemon::occupied(shown) {
        return Err("a Session works in it".to_owned());
    }
    #[cfg(unix)]
    untouched_by_the_system(place)?;
    Ok(())
}

/// Elsewhere a folder can go while a process works in it, and hold the files of another place that
/// is mounted there. Where the system does not tell of either, every worktree stays.
#[cfg(unix)]
fn untouched_by_the_system(place: &Path) -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;
    let text = |error: io::Error| error.to_string();
    fs::read_link("/proc/self/cwd").map_err(text)?;
    for process in fs::read_dir("/proc").map_err(text)?.flatten() {
        // Of another user's processes the system does not tell this.
        let process = process.path();
        let own = ["cwd", "root", "exe"].map(|link| process.join(link));
        let files = fs::read_dir(process.join("fd")).into_iter().flatten();
        let files = files.flatten().map(|file| file.path());
        let mut uses = own.into_iter().chain(files);
        if uses.any(|link| fs::read_link(link).is_ok_and(|at| at.starts_with(place))) {
            return Err("a process works in it or has a file of it open".to_owned());
        }
    }
    let project = place.ancestors().nth(2).unwrap_or(place);
    for mount in fs::read("/proc/self/mountinfo")
        .map_err(text)?
        .split(|byte| *byte == b'\n')
    {
        let mut point = Vec::new();
        let mut rest = mount.split(|byte| *byte == b' ').nth(4).unwrap_or_default();
        while let Some((byte, more)) = rest.split_first() {
            // Blanks and backslashes are written as three octal digits.
            let digits = (*byte == b'\\').then(|| more.get(..3)).flatten();
            let code = digits.and_then(|code| std::str::from_utf8(code).ok());
            let code = code.and_then(|code| u8::from_str_radix(code, 8).ok());
            point.push(code.unwrap_or(*byte));
            rest = if code.is_some() { &more[3..] } else { more };
        }
        let point = PathBuf::from(std::ffi::OsString::from_vec(point));
        let above = point.starts_with(project) && place.starts_with(&point);
        if above || point.starts_with(place) {
            return Err(format!("{} is mounted there", point.display()));
        }
    }
    Ok(())
}

/// Whether this process may take files out of `folder`: that is a right to the folder there, and one
/// that a container made can be another user's. Of Windows it is not asked.
#[cfg(unix)]
fn can_be_emptied(folder: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(folder.as_os_str().as_bytes());
    let rights = libc::W_OK | libc::X_OK;
    path.is_ok_and(|path| unsafe { libc::access(path.as_ptr(), rights) } == 0)
}

#[cfg(not(unix))]
fn can_be_emptied(_: &Path) -> bool {
    true
}

/// Deletes the folder `place` of a worktree and all that it holds: first what git ignores, then
/// what it tracks, and last the file by which it knows the folder. What a run leaves in the middle
/// git still tells from somebody's work, since the rules by which it ignores a file go after it.
fn empty(place: &Path, ignored: &BTreeSet<PathBuf>) -> io::Result<()> {
    let (mut rules, others): (Vec<_>, Vec<_>) = ignored
        .iter()
        .partition(|path| path.file_name() == Some(OsStr::new(".gitignore")));
    rules.sort_by_key(|path| Reverse(path.components().count()));
    for path in others.into_iter().chain(rules) {
        delete(place, path)?;
    }
    let mut last = None;
    for entry in fs::read_dir(place)? {
        let name = PathBuf::from(entry?.file_name());
        match name == Path::new(".git") {
            true => last = Some(name),
            false => delete(place, &name)?,
        }
    }
    if let Some(last) = last {
        delete(place, &last)?;
    }
    fs::remove_dir(place)
}

/// Deletes what is at `path` below the folder `place`, unless a link stands on the way to it. A link
/// goes and what it leads to stays, also below: the standard library opens no link on its way.
fn delete(place: &Path, path: &Path) -> io::Result<()> {
    let path = place.join(path);
    direct(path.parent().unwrap_or(place)).map_err(io::Error::other)?;
    let deleted = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(about) if about.is_dir() => fs::remove_dir_all(&path),
        // A link to a folder is a folder to Windows.
        Ok(_) => fs::remove_file(&path).or_else(|_| fs::remove_dir(&path)),
    };
    deleted.map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))
}

// Elsewhere every worktree stays.
#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests;
