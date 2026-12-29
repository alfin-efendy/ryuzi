//! The cleanup of old worktrees that Ryuzi made for agents and that nobody uses any more: a
//! sub-agent that was stopped with its process, or whose worktree was kept and never looked at,
//! leaves one behind (fixtures/background/worktree-cleanup-print.json; the comparator's
//! chunk-nxp9v23a.js `Pca` and `jSe`, by static reading). It takes a worktree only when nothing in
//! it or about it could be anybody's work, and keeps it whenever git or the system does not say so
//! clearly. It asks nobody and tells the debug log alone.
//!
//! A worktree is taken in steps, so that a process that enters it or a run that ends in the middle
//! costs nobody anything. It is moved aside in one step, which Windows refuses while somebody works
//! in it; it is looked at once more there, where no agent looks for it; its branch goes; its files
//! go; and last git forgets it. A run that finds one left aside goes on with it.

use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;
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

/// The files in the common git directory whose locks a cleanup holds while it runs, and whoever
/// enters or moves aside an agent's worktree while it does. The files stay; the system lets a lock
/// go with the process that held it.
const RUNNING: &str = "ryuzi-worktree-cleanup.lock";
const ENTERING: &str = "ryuzi-worktree-entering.lock";

/// How long the entering of a worktree and its moving aside wait for each other. Either takes git a
/// moment, but in a large repository.
const ENTERING_LIMIT: Duration = Duration::from_secs(30);

/// How long git may take over one question. A worktree it says nothing of in time is kept.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);

/// What git keeps in a checkout's own git directory while an operation on it is not finished or
/// another git works on it, and the folder of its submodules.
const UNFINISHED: [&str; 10] = [
    "MERGE_HEAD",
    "MERGE_AUTOSTASH",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "rebase-merge",
    "rebase-apply",
    "sequencer",
    "index.lock",
    "modules",
];

/// The variables that would have git work on another repository than the one of its folder.
const ELSEWHERE: [&str; 8] = [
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
    let known = profile::read_cache(&record, RECORD_MOST)
        .map_err(|error| error.to_string())?
        .ok_or("the record of the last one cannot be read")?;
    let (key, now) = (profile::project_key(&root), process::now_ms());
    let last = known.get(&key).and_then(serde_json::Value::as_u64);
    if last.is_some_and(|last| last <= now && u128::from(now - last) < DAY.as_millis()) {
        return Err("the last one is less than a day ago".to_owned());
    }
    let cutoff = SystemTime::now()
        .checked_sub(period)
        .ok_or("cleanupPeriodDays reaches back too far")?;
    remove_old(&root, cutoff, log)?;
    profile::update_object(&record, |state| {
        state.insert(key, now.into());
    })
    .map_err(|error| error.to_string())?;
    Ok(())
}

/// Removes the worktrees that Ryuzi made for agents in the repository whose main checkout is
/// `root`, whose folders last changed before `cutoff` and that hold nothing of anybody's, each with
/// its branch. `log` is told of each that goes and why another one stays. An error says why none
/// was looked at.
pub fn remove_old(root: &Path, cutoff: SystemTime, log: &dyn Fn(&str)) -> Result<(), String> {
    match Cleanup::of(root, ANSWER_LIMIT, log)? {
        Some(cleanup) => cleanup.run(cutoff),
        None => Ok(()),
    }
}

/// Keeps the cleanup of every process away from the worktree at `path` from now on, when it is an
/// agent's: it waits while one is moved aside, and has the folder count as changed now, as the
/// reference does with a worktree that is entered again. False when the folder is not there.
pub(in crate::adapters::output) fn enter(path: &Path) -> bool {
    if agents(path).is_some() {
        let _entering = entering(path);
        touch(path);
    }
    path.is_dir()
}

/// As [`enter`], and locks the worktree for a sub-agent of the process `pid` that goes on in it,
/// until the Session it gives is unlocked. None when it is no agent's worktree or somebody holds it.
pub(in crate::adapters::output) fn hold(path: &Path, pid: u32) -> Option<worktree::Session> {
    let name = agents(path)?;
    let _entering = entering(path);
    touch(path);
    let git = Git::here(path)?;
    let entry = git.registered(path).ok()??;
    if entry.lock.is_some() || !entry.managed {
        return None;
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
    path.file_name()?
        .to_str()
        .filter(|name| worktree::is_agents(name))
}

/// Holds the cleanup off while the worktree at `path` is entered. Where that cannot be done, the
/// entering goes on: the cleanup looks for its marks once more after it moved a worktree aside. A
/// worktree that is neither there nor on its way out waits for nothing.
pub(super) fn entering(path: &Path) -> Option<File> {
    let leaving = path.with_file_name(aside(agents(path)?));
    if missing(path) && missing(&leaving) {
        return None;
    }
    let common = files::common_directory(path)?;
    lock(&common.join(ENTERING), ENTERING_LIMIT).ok()?
}

/// Has the folder at `path` count as changed now, where the system lets it.
pub(super) fn touch(path: &Path) {
    let _ = changed(path, SystemTime::now());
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

/// Whether `path`, a real path as the system spells it, leads to itself: neither it nor a folder
/// above it was replaced by a link.
fn direct(path: &Path) -> Result<(), String> {
    match fs::canonicalize(path) {
        Ok(real) if real == path => Ok(()),
        Ok(_) => Err(format!("{} leads elsewhere", path.display())),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// A run in one repository.
struct Cleanup<'a> {
    git: Git,
    /// The common git directory and the folder of the worktrees Ryuzi makes, as real paths.
    common: PathBuf,
    managed: PathBuf,
    limit: Duration,
    log: &'a dyn Fn(&str),
}

impl<'a> Cleanup<'a> {
    /// The cleanup of the repository whose main checkout is `root`; None when it has no folder of
    /// worktrees.
    fn of(root: &Path, limit: Duration, log: &'a dyn Fn(&str)) -> Result<Option<Self>, String> {
        let real = fs::canonicalize(root).map_err(|error| error.to_string())?;
        let (common, managed) = (real.join(".git"), real.join(".ryuzi").join("worktrees"));
        if missing(&managed) {
            return Ok(None);
        }
        direct(&managed)?;
        direct(&common)?;
        if !common.is_dir() {
            return Err("it is not the main checkout of a repository".to_owned());
        }
        Ok(Some(Cleanup {
            git: Git::at(root).ok_or("git was not found on PATH")?,
            common,
            managed,
            limit,
            log,
        }))
    }

    fn run(&self, cutoff: SystemTime) -> Result<(), String> {
        let _running = lock(&self.common.join(RUNNING), Duration::ZERO)
            .map_err(|error| error.to_string())?
            .ok_or("another process does it now")?;
        for entry in self.checkouts()? {
            let Some(folder) = entry.path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            let aside = folder.strip_prefix(ASIDE);
            let name = aside.unwrap_or(folder);
            if !worktree::is_agents(name) || !self.is_at(&entry, folder) {
                continue;
            }
            let done = match aside {
                Some(_) => self.entering().and_then(|held| self.finish(name, held)),
                None => self.take(name, cutoff),
            };
            let path = entry.path.display();
            (self.log)(&match done {
                Ok(()) => format!("Removed the old worktree {path}."),
                Err(why) => format!("Kept the worktree {path}: {}.", why.trim_end_matches('.')),
            });
        }
        Ok(())
    }

    /// Removes the worktree `name` when it is old and nothing keeps it; else why it stays.
    fn take(&self, name: &str, cutoff: SystemTime) -> Result<(), String> {
        let (place, aside) = (self.managed.join(name), self.managed.join(aside(name)));
        if missing(&place) && aside.join(".git").is_file() {
            // A run was ended after it moved the folder and before git knew.
            let entering = self.entering()?;
            self.tell(&["worktree", "repair", &self.shown(&aside)])?;
            return self.finish(name, entering);
        }
        self.old(name, cutoff)?;
        self.unused(name, name)?;
        let entering = self.entering()?;
        self.move_aside(name, cutoff)?;
        self.finish(name, entering)
    }

    /// Holds off whoever enters a worktree ([`entering`]).
    fn entering(&self) -> Result<File, String> {
        lock(&self.common.join(ENTERING), ENTERING_LIMIT)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "a worktree is being entered".to_owned())
    }

    /// Moves the worktree `name` aside in one step, unless somebody came to it meanwhile.
    fn move_aside(&self, name: &str, cutoff: SystemTime) -> Result<(), String> {
        let entry = self.entry(name)?;
        self.old(name, cutoff)?;
        free(name, &entry)?;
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
    /// that something keeps goes back to its place while all of it is there. Nobody enters it
    /// while it is `entering`: afterwards it has no branch, so that one of its name can be made.
    fn finish(&self, name: &str, entering: File) -> Result<(), String> {
        let aside = aside(name);
        let place = self.managed.join(&aside);
        let mut entry = self.entry(&aside)?;
        let shown = entry.path.to_string_lossy().into_owned();
        let forget = ["worktree", "remove", "--force", &shown];
        if entry.branch.is_none() && missing(&place.join(".git")) {
            // Git was ended while it forgot the worktree, whose files had gone.
            return match fs::remove_dir(&place) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
                _ => self.tell(&forget).map(|_| ()),
            };
        }
        match self.unused(name, &aside) {
            Ok(now) => entry = now,
            Err(why) => {
                if entry.branch.is_some() && missing(&self.managed.join(name)) {
                    let back = entry.path.with_file_name(name);
                    let back = back.to_string_lossy();
                    self.tell(&["worktree", "move", "--force", "--force", &shown, &back])?;
                }
                return Err(why);
            }
        }
        let head = entry.head.as_deref().ok_or("its commit is not known")?;
        if entry.branch.is_some() {
            // From here on what is missing in the folder is what a run has deleted.
            let detach = ["update-ref", "--no-deref", "HEAD", head];
            said_by(self.command(&entry.path, &detach))?;
        }
        let branch = worktree::branch(name);
        let reference = format!("refs/heads/{branch}");
        let there = self.ask(&[
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            &reference,
        ])?;
        let used = (self.checkouts()?.iter()).any(|other| other.branch.as_ref() == Some(&branch));
        if !used
            && there
                .lines()
                .any(|line| line == format!("{head} {reference}"))
        {
            self.tell(&["update-ref", "--no-deref", "-d", &reference, head])?;
            // Where a push was told to remember its remote, as `git branch -D` forgets it too.
            let remembered = format!("branch.{branch}");
            let _ = self.tell(&["config", "--local", "--remove-section", &remembered]);
        }
        drop(entering);
        direct(&place)?;
        empty(&place).map_err(|error| format!("its files could not all be deleted: {error}"))?;
        self.tell(&forget)?;
        Ok(())
    }

    /// Whether the folder of the worktree `name` last changed before `cutoff`.
    fn old(&self, name: &str, cutoff: SystemTime) -> Result<(), String> {
        let changed = fs::symlink_metadata(self.managed.join(name)).and_then(|at| at.modified());
        match changed {
            Ok(changed) if changed < cutoff => Ok(()),
            Ok(_) => Err("it is not old".to_owned()),
            Err(error) => Err(error.to_string()),
        }
    }

    /// The worktree `name` in the folder `folder` of the managed ones as git lists it now, when
    /// nothing says that it could be anybody's work or that somebody uses it; else what does.
    fn unused(&self, name: &str, folder: &str) -> Result<Listed, String> {
        let place = self.managed.join(folder);
        direct(&place)?;
        let mut checkouts = self.checkouts()?;
        let at = (checkouts.iter().position(|entry| self.is_at(entry, folder)))
            .ok_or("git does not list it")?;
        let entry = checkouts.swap_remove(at);
        let branch = worktree::branch(name);
        match &entry.branch {
            Some(on) if *on != branch => return Err(format!("it is on the branch {on}")),
            None if folder == name => return Err("it is on no branch".to_owned()),
            _ => {}
        }
        if entry.branch.is_some() && checkouts.iter().any(|other| other.branch == entry.branch) {
            return Err("another checkout is on its branch".to_owned());
        }
        free(name, &entry)?;
        nobody_works_in(&place)?;
        let base = self.untouched(&place, &entry.path)?;
        self.nothing_to_commit(&place, &entry)?;
        self.no_commits(&entry, &branch, &base)?;
        only_files(&place)?;
        Ok(entry)
    }

    /// The commit the worktree at `place` was made from, when git works in that very folder and no
    /// operation of git in it is unfinished.
    fn untouched(&self, place: &Path, shown: &Path) -> Result<String, String> {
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
        let base = base.trim();
        (is_commit(base).then(|| base.to_owned()))
            .ok_or_else(|| "the commit it was made from is not known".to_owned())
    }

    /// Whether git finds every file as it was committed, and no submodule. In a folder that holds
    /// no branch any more, files may be missing: a run deleted them.
    fn nothing_to_commit(&self, place: &Path, entry: &Listed) -> Result<(), String> {
        // Git says nothing of a change to a file it was told not to look at.
        let files = self.ask_in(&entry.path, &["ls-files", "-v", "-s", "-z"])?;
        for file in files.split('\0').filter(|file| !file.is_empty()) {
            let (about, path) = file.split_once('\t').ok_or("git lists files unclearly")?;
            let hidden = about.starts_with(|tag: char| tag.is_ascii_lowercase());
            let absent = !path.contains(char::REPLACEMENT_CHARACTER) && missing(&place.join(path));
            if about
                .get(2..)
                .is_some_and(|mode| mode.starts_with("160000"))
            {
                return Err(format!("{path} is a submodule"));
            }
            if hidden || about.starts_with('S') && !absent {
                return Err(format!("git was told not to look at {path}"));
            }
        }
        let status = [
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ];
        let status = self.ask_in(&entry.path, &status)?;
        let deleted = |line: &str| entry.branch.is_none() && line.starts_with(" D ");
        match status.lines().find(|line| !deleted(line)) {
            Some(line) => Err(format!("git status lists \"{line}\"")),
            None => Ok(()),
        }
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

    /// What git lists for the folder `folder` of the managed ones.
    fn entry(&self, folder: &str) -> Result<Listed, String> {
        let mut checkouts = self.checkouts()?.into_iter();
        (checkouts.find(|entry| self.is_at(entry, folder)))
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

    /// git for `args` in `dir`, which runs nothing the repository names and works on the repository
    /// of that folder whatever the environment says.
    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut all = vec!["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor="];
        all.push("--no-optional-locks");
        all.extend(args);
        let mut command = self.git.command(dir, &all);
        for name in ELSEWHERE {
            command.env_remove(name);
        }
        command
    }

    /// What git answers in the main checkout to a question, which changes nothing.
    fn ask(&self, args: &[&str]) -> Result<String, String> {
        self.ask_in(&self.git.root, args)
    }

    /// What git answers in `dir`. It is ended when it takes too long, and with this process.
    fn ask_in(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        match unattended::run(self.command(dir, args), self.limit, &|| false) {
            Ok(output) => said(output),
            Err(Unfinished::Failed(error)) => Err(error.to_string()),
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

/// Whether no Session and no process works in the folder `place`, as far as this can be told here.
/// Windows does not let go of a folder a process works in, so what is missed is told by the move.
fn nobody_works_in(place: &Path) -> Result<(), String> {
    let own = env::current_dir().and_then(fs::canonicalize);
    if own.is_ok_and(|own| own.starts_with(place)) || daemon::occupied(place) {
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
        let works = fs::read_link(process.path().join("cwd"));
        if works.is_ok_and(|dir| dir.starts_with(place)) {
            return Err("a process works in it".to_owned());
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

/// Whether the folder `place` holds nothing but the files of its worktree and links, which are
/// taken away without what they lead to: no other repository, whose commits git does not count
/// here, and no volume that is mounted in it.
fn only_files(place: &Path) -> Result<(), String> {
    let mut folders = vec![place.to_owned()];
    while let Some(folder) = folders.pop() {
        let unread = |error: io::Error| format!("{}: {error}", folder.display());
        let mut bare = 0;
        for entry in fs::read_dir(&folder).map_err(unread)? {
            let entry = entry.map_err(unread)?;
            let (kind, name, path) = (
                entry.file_type().map_err(unread)?,
                entry.file_name(),
                entry.path(),
            );
            if name.eq_ignore_ascii_case(".git") && folder != place {
                return Err(format!("{} is another repository", folder.display()));
            }
            if kind.is_symlink() {
                let target = fs::read_link(&path).map_err(unread)?;
                if cfg!(windows) && target.to_string_lossy().contains("Volume{") {
                    return Err(format!("a volume is mounted at {}", path.display()));
                }
            } else if kind.is_dir() {
                bare += usize::from(name == "objects" || name == "refs");
                folders.push(path);
            } else {
                bare += usize::from(name == "HEAD");
            }
        }
        if bare == 3 {
            return Err(format!("{} is another repository", folder.display()));
        }
    }
    Ok(())
}

/// Deletes what the folder `place` holds, but the file by which git knows it for a worktree. A link
/// goes and what it leads to stays, also below: the standard library opens no link on its way.
fn empty(place: &Path) -> io::Result<()> {
    for entry in fs::read_dir(place)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            continue;
        }
        let path = entry.path();
        match entry.file_type()?.is_dir() {
            true => fs::remove_dir_all(&path)?,
            // A link to a folder is a folder to Windows.
            false => fs::remove_file(&path).or_else(|_| fs::remove_dir(&path))?,
        }
    }
    Ok(())
}

// Elsewhere every worktree stays.
#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests;
