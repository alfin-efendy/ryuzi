//! The ports of Actions: Effects reaches the shell, the files and the web, and Attachments the
//! files a read attaches. Beside them, what an Action carries through a Turn: the control of a
//! running Action, a call's decision and report, and the question that puts a call to the user,
//! with the user's answer.
use std::any::Any;
use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

use super::super::retry;
use super::search::{FileHits, FileQuery, Found, LineQuery, SearchResult};
use super::{bash, monitor, plan, question, web_fetch, web_search, workflow, EditText, PlanEntry};
use crate::domain::action::{Image, ToolResult, ToolUse};
use crate::domain::context::GitStatus;
use crate::domain::isolation::Place;
use crate::domain::journal::PlanFileId;
use crate::domain::notebook::{CellChange, Operation};
use crate::domain::permission::{Ask, Grant, Mode, Rule, Source};
use crate::domain::shell_diff::ShellDiff;
use crate::domain::turn::TurnError;
use crate::domain::worktree;

/// Controls a running Action. Only an interactive foreground Bash call can be moved.
#[derive(Clone, Default)]
pub struct Cancel {
    #[cfg(any(test, feature = "testing"))]
    pub steps: Option<std::sync::mpsc::Sender<(ToolStep, std::sync::mpsc::Sender<()>)>>,
    cancelled: Arc<AtomicBool>,
    dispatch: Arc<Mutex<Dispatch>>,
    pub(super) interrupt: retry::Interrupt,
    /// Ends the Turn's running hook once the Turn is being stopped.
    pub(super) hooks: retry::Interrupt,
    foreground: Arc<Mutex<Option<bash::Foreground>>>,
    /// A replacement cannot split a local mutation from its result, or
    /// a committed result from its notification.
    results_closed: Arc<Mutex<bool>>,
    /// The handle of the Turn that runs now, of a run whose Turns have one each
    /// ([`Cancel::begin_turn`]).
    turn: Arc<Mutex<Option<Cancel>>>,
    #[cfg(any(test, feature = "testing"))]
    pub file_pause: Arc<Mutex<Option<FilePause>>>,
    #[cfg(any(test, feature = "testing"))]
    pub release_on_contention: Option<std::sync::mpsc::Sender<()>>,
}

/// The mutex orders Escape with dispatch. Only a new Turn gets a fresh stop flag.
#[derive(Default)]
pub(super) struct Dispatch {
    stopping: bool,
    worker: Worker,
    pub(super) returned_bash: Option<String>,
}

/// Routes cancellation to the worker or the shell's streaming-reply path.
#[derive(Default, PartialEq)]
pub(super) enum Worker {
    #[default]
    Reply,
    Tools,
    Web,
    Finished,
}

#[cfg(any(test, feature = "testing"))]
pub struct FilePause {
    pub inside: bool,
    pub entered: std::sync::mpsc::Sender<()>,
    pub resume: std::sync::mpsc::Receiver<()>,
}

impl Cancel {
    pub(super) fn dispatch(&self) -> MutexGuard<'_, Dispatch> {
        self.dispatch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stopped(&self) -> bool {
        self.dispatch().stopping
    }

    /// Whether an agent in the background started the run that this stops
    /// ([`retry::Interrupt::is_by_background`]).
    pub(in crate::application) fn is_by_background(&self) -> bool {
        self.interrupt.is_by_background()
    }

    pub(super) fn start(&self, worker: Worker) -> bool {
        let mut dispatch = self.dispatch();
        if dispatch.stopping {
            return false;
        }
        dispatch.worker = worker;
        true
    }

    pub fn finished(&self) {
        self.dispatch().worker = Worker::Finished;
    }

    /// A second Escape cannot replace a Turn that is already stopping.
    /// Return false when the shell needs to withdraw or replace it.
    pub fn escape(&self, keep_reply: bool, replace: bool) -> bool {
        let mut dispatch = self.dispatch();
        if dispatch.stopping || dispatch.worker == Worker::Finished {
            return true;
        }
        if dispatch.worker == Worker::Reply && keep_reply && !replace {
            return true;
        }
        dispatch.stopping = true;
        if dispatch.worker == Worker::Reply {
            return false;
        }
        self.cancel();
        self.hooks.set();
        if dispatch.worker == Worker::Web {
            drop(dispatch);
            self.interrupt.set();
        }
        !replace
    }

    /// What interrupts the Turn's tool hooks: set when Escape stops the Turn's calls and when
    /// its results are closed.
    pub fn hooks(&self) -> &retry::Interrupt {
        &self.hooks
    }

    pub fn can_move(&self, id: &str) -> bool {
        self.foreground()
            .as_ref()
            .is_some_and(|shell| shell.call == id)
            || self.dispatch().returned_bash.as_deref() == Some(id)
    }

    pub fn close_results(&self) {
        // A hook that runs under the result guard ends first, so that the guard is given up.
        self.hooks.set();
        #[cfg(any(test, feature = "testing"))]
        if let Some(release) = &self.release_on_contention {
            if self.results_closed.try_lock().is_err() {
                release.send(()).unwrap();
            }
        }
        *self
            .results_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
    }

    pub(super) fn begin_result(&self) -> Result<MutexGuard<'_, bool>, TurnError> {
        let closed = self
            .results_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *closed {
            return Err(TurnError::Failed("Turn replaced".into()));
        }
        Ok(closed)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn pause_file(&self, inside: bool) {
        let pause = self
            .file_pause
            .lock()
            .unwrap()
            .take_if(|p| p.inside == inside);
        if let Some(pause) = pause {
            pause.entered.send(()).unwrap();
            pause
                .resume
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap();
        }
    }

    pub fn with_interrupt(interrupt: retry::Interrupt) -> Self {
        Self {
            interrupt,
            ..Self::default()
        }
    }

    /// The handle of a teammate, whose Turns are stopped one by one and whose requests a message
    /// wakes.
    pub(super) fn for_teammate() -> Self {
        Self::with_interrupt(retry::Interrupt::default().wakeable())
    }

    /// Starts a Turn with a handle of its own ([`Cancel::of_turn`]), which can be stopped alone.
    /// What stops the run stops its Turn.
    pub(super) fn begin_turn(&self) {
        let turn = Self::with_interrupt(self.interrupt.apart());
        *self.turn() = Some(turn.clone());
        if self.is_cancelled() {
            turn.stop();
        }
    }

    /// The handle of the Turn that runs now: this one, unless its Turns have their own.
    pub(in crate::application) fn of_turn(&self) -> Cancel {
        self.turn().clone().unwrap_or_else(|| self.clone())
    }

    fn turn(&self) -> MutexGuard<'_, Option<Cancel>> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether `other` is a clone of this handle, so that both are of one run.
    pub fn same(&self, other: &Cancel) -> bool {
        Arc::ptr_eq(&self.cancelled, &other.cancelled)
    }

    /// Stops everything the run under this handle does: its calls, its Provider request and its
    /// hooks, as dropping a background agent's task does.
    pub fn stop(&self) {
        self.escape(false, true);
        self.cancel();
        self.interrupt.set();
        self.hooks.set();
        let turn = self.turn().clone();
        if let Some(turn) = turn {
            turn.stop();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.interrupt.is_set()
    }

    pub fn foreground(&self) -> MutexGuard<'_, Option<bash::Foreground>> {
        self.foreground
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn background(&self, id: &str, after: bash::AfterMove) {
        self.try_background(id, after);
    }

    /// An exit can win the race with the trailing Escape. If the batch
    /// has already advanced, the caller must route that key normally.
    pub fn try_background(&self, id: &str, after: bash::AfterMove) -> bool {
        let mut foreground = self.foreground();
        if let Some(shell) = foreground.as_mut().filter(|shell| shell.call == id) {
            if shell.requested != Some(bash::AfterMove::Interrupt) {
                shell.requested = Some(after);
                if after == bash::AfterMove::Interrupt {
                    self.dispatch().stopping = true;
                }
            }
            return true;
        }
        if after == bash::AfterMove::Interrupt {
            drop(foreground);
            let mut current = self.dispatch();
            if current.returned_bash.as_deref() == Some(id) {
                current.stopping = true;
                return true;
            }
        }
        false
    }
}

/// A shell command to run: its text, the folder it runs in, and how long it may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellCommand<'a> {
    pub command: &'a str,
    pub cwd: &'a Path,
    pub timeout: Duration,
    /// Call and Session IDs for an interactive command the user can move.
    pub interactive: Option<(&'a str, &'a str)>,
}

/// A command moved to the background, or a finished command's output as one stream
/// in the order written (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0), its exit
/// code, whether it was stopped, by an interrupt or at its timeout, and the file its result names
/// for the whole output, with that file's size in bytes. Of an output too long to hold, `output`
/// is the start and `long` tells the rest; of a command moved at its timeout, `output` is what it
/// had printed until then, or the end of that when it was too long to hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellRun {
    pub moved: Option<Task>,
    pub output: String,
    pub long: Option<Box<Long>>,
    pub code: Option<i32>,
    pub interrupted: bool,
    pub timed_out: bool,
    pub saved: Option<(PathBuf, usize)>,
    /// What the command changed in the files of its repository, when that was asked for.
    pub diff: Option<Box<ShellDiff>>,
}

/// What tells of an output too long to hold: the file that has all of it, unless it could not be
/// written, for whoever ran the command to discard ([`Effects::discard_output`]); how many bytes
/// were printed; and the last of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Long {
    pub file: Option<PathBuf>,
    pub bytes: usize,
    pub end: String,
}

impl ShellRun {
    /// How many bytes were printed.
    pub fn bytes(&self) -> usize {
        self.long.as_ref().map_or(self.output.len(), |l| l.bytes)
    }

    /// What is held of the output: all of it, or its start and, on a new line, its end.
    pub fn held(&self) -> Cow<'_, str> {
        match &self.long {
            None => Cow::Borrowed(&self.output),
            Some(long) => Cow::Owned(format!("{}\n{}", self.output, long.end)),
        }
    }
}

/// Work on the Workspace's files that goes on beside the Session ([`Effects::beside`]).
pub type Work = Box<dyn FnOnce(&mut dyn Effects) + Send>;

/// A command started in the background: its ID and the file its output goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub file: PathBuf,
}

/// The state of a repository's files before a command, for [`Effects::files_changed`].
pub type FilesBefore = Box<dyn Any + Send>;

/// The effects of Actions, behind a port: the shell and the files.
pub trait Effects {
    /// Whether the shell the Bash tool runs is available.
    fn has_shell(&self) -> bool;
    /// The explicit HOME the shell will start with, if known.
    fn shell_home(&self) -> Option<&str> {
        None
    }
    /// Reads which files of the repository around `cwd` differ from what it keeps, before a
    /// command runs there: none outside a repository, and without a file system.
    fn files_before(&mut self, _cwd: &Path, _cancel: &Cancel) -> Option<FilesBefore> {
        None
    }
    /// What changed in the repository's files since `before`.
    fn files_changed(&mut self, _before: FilesBefore, _cancel: &Cancel) -> ShellDiff {
        ShellDiff::default()
    }
    /// Runs `command` until it ends, times out or is cancelled, ending its process tree.
    /// A manual move instead returns the task that now owns the live process tree.
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String>;
    /// Runs `command` as [`Effects::bash`] does, but moves a command still running at its
    /// timeout to the background for Session `session` instead of ending it: the run then
    /// holds that task, what the command printed until then, and `timed_out`. Effects without
    /// background commands end it as [`Effects::bash`] does.
    fn bash_moving(
        &mut self,
        command: &ShellCommand<'_>,
        cancel: &Cancel,
        _session: &str,
    ) -> Result<ShellRun, String> {
        self.bash(command, cancel)
    }
    /// Starts `command` in the background for Session `session`, in a process tree of its own
    /// that its timeout does not end: its task, whose file gets what it prints and, when it ends,
    /// its exit code.
    fn start_task(&mut self, _command: &ShellCommand<'_>, _session: &str) -> Result<Task, String> {
        Err("Background commands are not available".to_owned())
    }
    /// Starts `command` as [`Effects::start_task`] does, to be watched: its standard output goes
    /// to its task's file and, as it is read, to `watch`, and its standard error goes to the file
    /// alone, each line after `[stderr] `. From then on the command is kept by `watch`: it is
    /// stopped, as [`Effects::stop_task`] stops it, as soon as the watch says so
    /// ([`monitor::Watch::look`]), whatever the Actions are busy with, and a later
    /// [`Effects::stop_task`] for it reports that stop.
    fn start_monitor(
        &mut self,
        _command: &ShellCommand<'_>,
        _session: &str,
        _watch: &monitor::Shared,
    ) -> Result<Task, String> {
        Err("Background commands are not available".to_owned())
    }
    /// Creates the empty file a background sub-agent names as its output, `{id}.output` in the
    /// folder that holds the output of the background commands Session `session` starts in
    /// `cwd`: its path.
    fn agent_output(&mut self, _id: &str, _cwd: &Path, _session: &str) -> Result<PathBuf, String> {
        Err("There is no folder for a background task's output".to_owned())
    }
    /// The runner of workflow scripts, when this build has one: the Workflow tool is offered
    /// only with it.
    fn workflow_runner(
        &self,
    ) -> Option<Arc<dyn crate::application::workflow::Runner + Send + Sync>> {
        None
    }
    /// What reads a schema's `pattern` as a regular expression: without an engine, every text
    /// matches every pattern.
    fn patterns(&self) -> crate::domain::json_schema::Patterns {
        |_, _, _| Ok(true)
    }
    /// What fits a picture a Read or a tool server brings in to the limits (ADR 0095): without a
    /// codec, every picture goes as it is.
    fn pictures(&self) -> crate::domain::image::Fit {
        crate::domain::image::as_it_is
    }
    /// The custom workflows a Workflow call's `name` can run from `cwd`, as print mode (`print`)
    /// or the shell reads them (F12 R66, ticket 45): none without a file system.
    fn workflows(&self, _cwd: &Path, _print: bool) -> crate::application::workflow::lookup::Found {
        Default::default()
    }
    /// The workflows of the plugins the launch loaded, each given by its name and its folder: none
    /// without a file system.
    fn plugin_workflows(
        &self,
        _plugins: &[(String, PathBuf)],
    ) -> Vec<crate::application::workflow::lookup::Definition> {
        Vec::new()
    }
    /// The files a Workflow call's `scriptPath` names and its launches save (F12 R66, ticket
    /// 46): none without a file system.
    fn script_files(&self) -> Option<Arc<dyn crate::application::workflow::scripts::ScriptFiles>> {
        None
    }
    /// The path a foreground sub-agent names even if creating the empty file failed.
    /// Naming the path grants no ownership of a file there.
    fn agent_output_path(&self, _id: &str, _cwd: &Path, _session: &str) -> Option<PathBuf> {
        None
    }
    /// A background command that ended since the last call, with its exit code; with `wait`,
    /// waits that long for one while any runs.
    fn ended_task(&mut self, _wait: Option<Duration>) -> Option<(String, i32)> {
        None
    }
    /// What tells whether background command `id` ended, before [`Effects::ended_task`] does.
    fn task_over(&self, _id: &str) -> Option<super::board::Over> {
        None
    }
    fn stop_task(&mut self, _id: &str) -> bool {
        false
    }
    /// Whether this Session owns the Task output file at this path, even after the Task ends.
    fn owns_task_output(&self, _session: &str, _path: &Path) -> bool {
        false
    }
    /// Release a departing Session's background output once all its Tasks have ended.
    fn remove_task_output(&mut self, _session: &str) {}
    /// Saves a command's whole `output` in `folder` under a new name: the file's path.
    fn save_output(&mut self, _folder: &Path, _output: &str) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Saves the whole output in the file `output` ([`Long::file`]) as [`Effects::save_output`]
    /// saves a text.
    fn save_output_file(&mut self, _folder: &Path, _output: &Path) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Removes the file of a command's output too long to hold ([`Long::file`]).
    fn discard_output(&mut self, _file: &Path) {}
    fn save_mcp_png(&mut self, folder: &Path, server: &str, data: &[u8]) -> io::Result<PathBuf> {
        self.save_mcp_picture(folder, server, "png", data)
    }
    /// As [`Effects::save_mcp_png`], the file's extension the one of the picture's format.
    fn save_mcp_picture(
        &mut self,
        _folder: &Path,
        _server: &str,
        _extension: &str,
        _data: &[u8],
    ) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Saves a result of the `server`'s `tool` in `folder` under a new name: the file's path.
    fn save_mcp_text(
        &mut self,
        _folder: &Path,
        _server: &str,
        _tool: &str,
        _text: &str,
    ) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn save_mcp_json(&mut self, _folder: &Path, _id: &str, _data: &[u8]) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The bytes of the file at `path`.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    /// The size and reader for the same open file, for a bounded Read.
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)>;
    /// Writes `content` to `path`, making its folder if it is missing.
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()>;
    /// Puts a file with `content` in the place of the one at `path`, making its folder if it is
    /// missing: who reads it meanwhile gets the old or the new content whole.
    fn replace(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        self.write(path, content)
    }
    /// Create exclusively or replace the expected file. Return the writer's identity.
    fn write_plan(
        &mut self,
        _path: &Path,
        _content: &[u8],
        _replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Inspect a plan path without following redirects. None means unsafe or unknown.
    fn plan_entry(&self, _path: &Path) -> Option<PlanEntry> {
        None
    }
    fn read_plan(&mut self, path: &Path, owner: PlanFileId) -> Option<Vec<u8>> {
        match self.plan_entry(path)? {
            PlanEntry::File { id, .. } if id == owner => self.read(path).ok(),
            _ => None,
        }
    }
    /// Whether something exists at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// Check the output entry itself, without following even a dangling link.
    fn missing_or_regular_file(&self, _path: &Path) -> bool {
        false
    }
    /// Whether `path` is an existing directory.
    fn is_dir(&self, path: &Path) -> bool;
    /// The place an existing `path` leads to through links and junctions, when it differs.
    fn resolved(&self, path: &Path) -> Option<PathBuf>;
    /// Resolve an operand, including its existing ancestors. A working
    /// directory must exist. None means the path cannot be judged safely.
    fn bash_path(&self, _path: &Path, _directory: bool) -> Option<PathBuf> {
        None
    }
    /// The files a Glob listing finds, or the search program's message when it refuses.
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String>;
    /// What a Grep search finds, or the search program's message when it refuses.
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String>;
    /// A checked query released by the WebSearch permission decision.
    fn web_search(
        &mut self,
        _search: &web_search::Search<'_>,
        _interrupt: &retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        Err("WebSearch is unavailable.".into())
    }
    /// A page requested by an allowed WebFetch Action.
    fn fetch(
        &mut self,
        _fetch: &web_fetch::Fetch<'_>,
        _results: Option<&Path>,
        _cancel: &Cancel,
    ) -> web_fetch::Fetched {
        web_fetch::Fetched::Error("WebFetch is unavailable.".into())
    }
    /// Removes the outputs the Session saved when the process exits, as print mode asks.
    fn discard_outputs_on_exit(&mut self) {}
    /// How far local time is ahead of UTC at the UTC instant `at`, both in milliseconds, for the
    /// schedules of the Cron tools; UTC where the local time zone is not known.
    fn local_offset_ms(&self, _at: i64) -> i64 {
        0
    }
    /// When this process started, as the system counts it, which a durable Cron job records.
    fn process_started(&self) -> Option<u64> {
        None
    }
    /// Whether the process `pid` still runs, the one that started at `started` where that is
    /// known, for a job of the durable file that another process made.
    fn process_runs(&self, _pid: u32, _started: Option<u64>) -> bool {
        false
    }
    /// Takes the lock file at `path` for this process, or keeps it: false while another process
    /// that runs holds it. It is given up when the effects are dropped, or for another path.
    fn hold_lock(&mut self, _path: &Path) -> bool {
        true
    }
    /// Keeps other processes from changing the file at `path` for as long as what it gives is
    /// held, once one that changes it now is done; `None` where that cannot be.
    fn lock_change(&mut self, _path: &Path) -> Option<Box<dyn std::any::Any>> {
        None
    }
    /// Does `work` on a thread of its own, one after another, and returns at once, so that no
    /// frame waits for a slow drive. The effects it is given hold the same lock file. Gives
    /// `work` back where there is no such thread.
    fn beside(&mut self, work: Work) -> Option<Work> {
        Some(work)
    }
    /// Makes the worktree an EnterWorktree call asks for in the repository that holds `working`,
    /// named `name` or a generated name, with the `worktree` settings of `working`'s project, and
    /// locks it for this process (ADR 0087).
    fn make_worktree(
        &mut self,
        _working: &Path,
        _name: Option<&str>,
    ) -> Result<worktree::Made, worktree::Unmade> {
        Err(worktree::Unmade::NotARepository)
    }
    /// Where `path` lies among git checkouts.
    fn place(&self, path: &Path) -> Place {
        Place {
            path: path.to_path_buf(),
            ..Place::default()
        }
    }
    /// Makes the background job `job` of Session `session` name `worktree`, its path and branch,
    /// or none. The error is why the job could not be written.
    fn record_job_worktree(
        &mut self,
        _job: &str,
        _session: &str,
        _worktree: Option<(&Path, &str)>,
    ) -> Result<(), String> {
        Ok(())
    }
    /// The worktree at `path`, resolved from `working`, among those `git worktree list` shows for
    /// the repository that holds `working`.
    fn find_worktree(&self, _working: &Path, _path: &Path) -> Option<worktree::Found> {
        None
    }
    /// Has the worktree at `path` count as used from now on, before a Session works in it, so that
    /// no cleanup of old ones takes it. False when one has taken it.
    fn enter_worktree(&mut self, _path: &Path) -> bool {
        true
    }
    /// The same for a sub-agent that goes on in its own worktree at `path`, which is locked for it
    /// until the value is dropped. None when that cannot be, also when it is not there any more.
    fn hold_agent_worktree(&mut self, _path: &Path) -> Option<Box<dyn Any + Send>> {
        None
    }
    /// Releases the Session's lock if it still holds one.
    fn unlock_worktree(&mut self, _session: &worktree::Session) -> Result<(), String> {
        Ok(())
    }
    /// Leave the checkout in place. Its lock belongs to the last of these running commands.
    fn defer_worktree_unlock(
        &mut self,
        _session: &worktree::Session,
        _commands: &[&str],
    ) -> Result<(), String> {
        Err("Cannot release the lock when the commands end".into())
    }
    /// What removing the worktree at `path` would discard: its uncommitted files and the commits
    /// since `base`. None when that cannot be told.
    fn worktree_changes(&self, _path: &Path, _base: &str) -> Option<worktree::Changes> {
        None
    }
    /// Removes the Session's own worktree and branch after verifying the registration and lock.
    fn remove_worktree(
        &mut self,
        _session: &worktree::Session,
        _discard: bool,
    ) -> Result<(), worktree::RemovalError> {
        Err(worktree::RemovalError::Worktree(
            "Worktrees are not available".to_owned(),
        ))
    }
    /// Makes the worktree `name` an Agent call with isolation "worktree" asks for, in the
    /// repository that holds `working`, with the `worktree` settings of `working`'s project, and
    /// locks it for the sub-agent (F12 R61; ADR 0087). Once `cancel` stops the sub-agent, it waits
    /// for no answer of origin, and none is made unless git makes it already.
    fn make_agent_worktree(
        &mut self,
        _working: &Path,
        _name: &str,
        _cancel: &Cancel,
    ) -> Result<super::agent::Checkout, worktree::Unmade> {
        Err(worktree::Unmade::NotARepository)
    }
    /// What git says about the repository that holds `dir`, for a sub-agent's git reminder.
    fn git_status(&self, _dir: &Path) -> Option<GitStatus> {
        None
    }
}

/// The files a tool's read attaches after its result, behind a port: a child folder's instruction
/// file and the rules whose paths cover the file read (ADR 0026; fixtures/context/
/// ancestor-local-user-print.json and imports-and-rules-print.json).
pub trait Attachments {
    /// Forget files attached by Reads in the previous Session.
    fn clear_session(&mut self);
    /// What the reads of a sub-agent attach, in a conversation of its own that no read has
    /// attached a file to yet.
    fn for_sub_agent(&self) -> Box<dyn Attachments + Send>;
    /// The files a read of `path` attaches that were not attached before, each with its text.
    fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)>;
}

/// What happened to a call, as records report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The tool ran under this grant; a Bash call with its run, a Write or an Edit with the
    /// change it made.
    Ran {
        grant: Grant,
        shell: Option<ShellRun>,
        change: Option<Change>,
    },
    /// Service requests for the transcript, separate from Provider usage.
    Searched { grant: Grant, requests: u64 },
    /// A tool server's call. `record` is its tool use result as the records hold it: a text or
    /// the result's blocks, and none for a call without a result, whose text then stands for it.
    /// `blocks` says that the Model got the blocks of `record`, and no text in their place
    /// (the `toolUseResult` of fixtures/protocols/mcp-result-limit-print.json and
    /// mcp-result-forms-print.json).
    Mcp {
        grant: Grant,
        record: Option<Value>,
        blocks: bool,
    },
    /// WebFetch received a page and reported its response metadata.
    Fetched {
        grant: Grant,
        receipt: web_fetch::Receipt,
    },
    /// EnterWorktree or ExitWorktree ran under this grant, the Workspace grant standing for the
    /// tool's own check; `record` is what the comparator's records report of it: the moves'
    /// object, or the failure's text (fixtures/background/worktree-tools-print.json). So did a
    /// Cron tool, `record` its result's object (fixtures/background/cron-print.json).
    Worktree { grant: Grant, record: Value },
    /// Workflow ran under this grant; `record` is what the comparator's records report of it: the
    /// launch's object, or that of a script that failed to compile
    /// (fixtures/background/workflow-inline-print.json, toolUseResults).
    Workflow { grant: Grant, record: Value },
    /// The call was denied: it is listed among the run's permission denials.
    Denied,
    /// A redirection denial also names the source of the file rule in the shell.
    RedirectionDenied(Source),
    /// The call was refused before any permission check: an unknown or disabled tool, or input
    /// the tool cannot take.
    Refused,
    /// The user refused the call, or interrupted it.
    Rejected,
    /// The user refused the call and said what to do instead; the Turn goes on.
    Declined,
}

/// The decision for a call before any effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// Only a disabled skill has a known command to include in the transcript.
    RefuseSkill {
        result: ToolResult,
        disabled: bool,
    },
    /// It may run under this grant.
    Run(Grant),
    /// It is refused without asking: its result and how it is reported.
    Refuse(ToolResult, Report),
    /// Plan or dontAsk refused the call independently of deny rules.
    ModeDenied(ToolResult),
    /// It needs approval.
    Ask(Question),
    Collect(Vec<question::Item>),
    ApprovePlan(plan::Approval),
}

pub enum Inquiry<'a> {
    Permission(&'a Question),
    Collect(&'a [question::Item]),
    Plan(&'a plan::Approval),
}

/// What a call that needs approval is put to the user with: why it needs approval, what the
/// prompt's second choice offers, the change a Write or an Edit would make, which its prompt
/// previews, and the script a Workflow call would run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub mode_revision: u64,
    pub ask: Ask,
    pub offer: Offer,
    pub change: Option<Change>,
    pub workflow: Option<Box<workflow::Review>>,
}

/// A file change a Write, Edit or NotebookEdit proposes: its file, the bytes before it (none when
/// the file does not exist) and after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// The cell to preview instead of the notebook's entire JSON document.
    pub cell: Option<Box<CellChange>>,
}

impl Change {
    /// Redraw a successful call from its saved input and checkpoint, including
    /// the last turn with no following snapshot (rewind-edges-120x40.json, clear).
    pub fn recorded(call: &ToolUse, path: PathBuf, before: Option<Vec<u8>>) -> Option<Self> {
        let after = match call.name.as_str() {
            "Write" => call.text("content")?.as_bytes().to_vec(),
            "Edit" => {
                let old = call.text("old_string")?;
                let new = call.text("new_string")?;
                let bytes = before.as_deref().unwrap_or_default();
                let text = EditText::of(bytes);
                if old.is_empty() {
                    if !String::from_utf8_lossy(bytes).trim().is_empty() {
                        return None;
                    }
                    text.saved(new.as_bytes().to_vec())
                } else {
                    let all = call.input.get("replace_all").and_then(Value::as_bool) == Some(true);
                    let count = text.occurrences(old);
                    if count == 0 || (count > 1 && !all) {
                        return None;
                    }
                    text.replaced(old, new)
                }
            }
            _ => return None,
        };
        Some(Self {
            path,
            before,
            after,
            cell: None,
        })
    }

    /// The cell the NotebookEdit `call` writes or removes, alone, from its input and the text
    /// `result` it ran with, which names the ID of an inserted cell.
    pub fn recorded_cell(call: &ToolUse, result: Option<&str>) -> Option<Self> {
        let edit = super::permission_check::notebook_edit(call)?;
        let id = match (edit.operation, result) {
            (Operation::Insert, Some(text)) => CellChange::inserted(text).unwrap_or_default(),
            _ => edit.cell_id,
        };
        Some(Self {
            path: call.file_path()?.into(),
            before: None,
            after: Vec::new(),
            cell: Some(Box::new(CellChange {
                operation: edit.operation,
                id: id.to_owned(),
                old_source: String::new(),
                new_source: edit.new_source.to_owned(),
                old_cell_type: None,
            })),
        })
    }

    /// A successful Write or Edit as its input alone tells it, where nothing was kept of the file:
    /// the whole text a Write wrote, or the text an Edit took out as `before` and the one it put
    /// in, which do not tell where in the file they stand.
    pub fn told(call: &ToolUse, path: PathBuf) -> Option<Self> {
        let old = call.text("old_string").unwrap_or_default();
        if call.name != "Edit" || old.is_empty() {
            return Self::recorded(call, path, None);
        }
        let new = call.text("new_string")?;
        // Two texts that both stop within a line are compared as if that line ended there.
        let end = match old.ends_with('\n') || new.ends_with('\n') {
            true => "",
            false => "\n",
        };
        Some(Self {
            path,
            before: Some(format!("{old}{end}").into_bytes()),
            after: format!("{new}{end}").into_bytes(),
            cell: None,
        })
    }
}

/// What a prompt's second choice does besides running the call
/// (fixtures/authorization/bash-repeat-approval-120x40.json,
/// prompt-digits-and-mode-cycle-120x40.json).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Allows this rule from now on, saved in the workspace's local settings: for a command
    /// without a path target, its first word with a wildcard (`Bash(ping *)`), or its first two
    /// plain words (`Bash({w1} {w2} *)`, fixtures/authorization/prompt-choice-wrap-120x40-80x24.json).
    Rule(Rule),
    /// Adds this directory to the Session's working directories, which the next request
    /// announces: for a command that changes a path in a working directory, the path when it is
    /// an existing directory, and otherwise the folder that holds it.
    Directory(PathBuf),
    /// Switches the Session to acceptEdits: for a file change, and for a read an ask rule matches
    /// (fixtures/settings/webfetch-read-ask-prompt-120x40.json, read-user-ask-accept-edits).
    AcceptEdits,
    /// The same switch offered at a workspace file prompt after launching in plan mode.
    AcceptEditsFromPlan,
    /// Switches the Session to acceptEdits and adds this folder to its working directories: for
    /// a file change outside them, the folder that holds the file
    /// (fixtures/authorization/edit-write-remaining-120x40.json, its outside Write).
    AcceptEditsIn(PathBuf),
    /// Adds this folder to the Session's working directories: for a file change outside them
    /// in acceptEdits, the folder that holds the file
    /// (fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir).
    SessionFolder(PathBuf),
    /// Lets the Session read anything in this folder, saving nothing: for a read outside the
    /// working directories (fixtures/authorization/read-outside-prompt-120x40.json,
    /// webfetch-read-ask-prompt-120x40.json, read-outside-session).
    ReadFolder(PathBuf),
    /// Nothing: the prompt has no second choice.
    Nothing,
}

/// A reply to one pending call. A selection cannot grant permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Selected(Vec<(String, Vec<String>)>),
    /// A selection with what the dialog adds to answers, indexed by question.
    Annotated(Vec<(String, Vec<String>)>, Vec<(String, question::Note)>),
    Chat(Vec<(String, Vec<String>)>),
    /// An answer to the questions and the images pasted into the dialog, sent after the call's
    /// result in the order pasted (fixtures/terminal/question-attachments-120x40.json).
    Pasted(Box<Answer>, Vec<Image>),
    /// The shell completed this EnterPlanMode call when the person chose Yes.
    PlanEntered,
    /// The plan dialog approved the plan and switched the Session's mode on the shell side.
    PlanApproved {
        mode: Mode,
        feedback: Option<String>,
    },
    /// Nobody can be asked, as in print mode: the call is denied with the reason's text.
    Unanswerable,
    /// Run it.
    Yes,
    /// Run it, and send these words of the user's after its result (Tab to amend on Yes).
    YesWith(String),
    /// The shell already applied the offer in input order.
    Granted(Grant, Option<PathBuf>),
    /// The mode changed before this question was shown.
    Recheck,
    /// The person's No: do not run it. The main conversation's Turn stops, as after an interrupt;
    /// a sub-agent is told of the refusal and goes on.
    No,
    /// The question closed without the person's word: its Client is gone, or what asked was
    /// stopped. The call does not run, and the Turn stops, a sub-agent's too, which nobody would
    /// see go on.
    Closed,
    /// Do not run it, and give the Model these words of the user's as the reason; the Turn goes
    /// on (Tab to amend on No).
    NoWith(String),
    /// The answer to a Workflow call's review, with the script the user edited in it, which is
    /// what runs.
    Edited(Box<Answer>, String),
}

impl Effects for Box<dyn Effects + Send> {
    fn has_shell(&self) -> bool {
        (**self).has_shell()
    }

    fn workflow_runner(
        &self,
    ) -> Option<Arc<dyn crate::application::workflow::Runner + Send + Sync>> {
        (**self).workflow_runner()
    }
    fn patterns(&self) -> crate::domain::json_schema::Patterns {
        (**self).patterns()
    }
    fn pictures(&self) -> crate::domain::image::Fit {
        (**self).pictures()
    }

    fn workflows(&self, cwd: &Path, print: bool) -> crate::application::workflow::lookup::Found {
        (**self).workflows(cwd, print)
    }

    fn plugin_workflows(
        &self,
        plugins: &[(String, PathBuf)],
    ) -> Vec<crate::application::workflow::lookup::Definition> {
        (**self).plugin_workflows(plugins)
    }

    fn script_files(&self) -> Option<Arc<dyn crate::application::workflow::scripts::ScriptFiles>> {
        (**self).script_files()
    }

    fn shell_home(&self) -> Option<&str> {
        (**self).shell_home()
    }

    fn files_before(&mut self, cwd: &Path, cancel: &Cancel) -> Option<FilesBefore> {
        (**self).files_before(cwd, cancel)
    }
    fn files_changed(&mut self, before: FilesBefore, cancel: &Cancel) -> ShellDiff {
        (**self).files_changed(before, cancel)
    }

    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        (**self).bash(command, cancel)
    }

    fn bash_moving(
        &mut self,
        command: &ShellCommand<'_>,
        cancel: &Cancel,
        session: &str,
    ) -> Result<ShellRun, String> {
        (**self).bash_moving(command, cancel, session)
    }

    fn start_task(&mut self, command: &ShellCommand<'_>, session: &str) -> Result<Task, String> {
        (**self).start_task(command, session)
    }

    fn start_monitor(
        &mut self,
        command: &ShellCommand<'_>,
        session: &str,
        watch: &monitor::Shared,
    ) -> Result<Task, String> {
        (**self).start_monitor(command, session, watch)
    }

    fn agent_output(&mut self, id: &str, cwd: &Path, session: &str) -> Result<PathBuf, String> {
        (**self).agent_output(id, cwd, session)
    }

    fn agent_output_path(&self, id: &str, cwd: &Path, session: &str) -> Option<PathBuf> {
        (**self).agent_output_path(id, cwd, session)
    }

    fn ended_task(&mut self, wait: Option<Duration>) -> Option<(String, i32)> {
        (**self).ended_task(wait)
    }

    fn task_over(&self, id: &str) -> Option<super::board::Over> {
        (**self).task_over(id)
    }

    fn stop_task(&mut self, id: &str) -> bool {
        (**self).stop_task(id)
    }

    fn owns_task_output(&self, session: &str, path: &Path) -> bool {
        (**self).owns_task_output(session, path)
    }

    fn remove_task_output(&mut self, session: &str) {
        (**self).remove_task_output(session);
    }

    fn save_output(&mut self, folder: &Path, output: &str) -> io::Result<PathBuf> {
        (**self).save_output(folder, output)
    }
    fn save_output_file(&mut self, folder: &Path, output: &Path) -> io::Result<PathBuf> {
        (**self).save_output_file(folder, output)
    }
    fn discard_output(&mut self, file: &Path) {
        (**self).discard_output(file);
    }
    fn save_mcp_picture(
        &mut self,
        folder: &Path,
        server: &str,
        extension: &str,
        data: &[u8],
    ) -> io::Result<PathBuf> {
        (**self).save_mcp_picture(folder, server, extension, data)
    }
    fn make_worktree(
        &mut self,
        working: &Path,
        name: Option<&str>,
    ) -> Result<worktree::Made, worktree::Unmade> {
        (**self).make_worktree(working, name)
    }
    fn place(&self, path: &Path) -> Place {
        (**self).place(path)
    }
    fn record_job_worktree(
        &mut self,
        job: &str,
        session: &str,
        worktree: Option<(&Path, &str)>,
    ) -> Result<(), String> {
        (**self).record_job_worktree(job, session, worktree)
    }
    fn find_worktree(&self, working: &Path, path: &Path) -> Option<worktree::Found> {
        (**self).find_worktree(working, path)
    }
    fn enter_worktree(&mut self, path: &Path) -> bool {
        (**self).enter_worktree(path)
    }
    fn hold_agent_worktree(&mut self, path: &Path) -> Option<Box<dyn Any + Send>> {
        (**self).hold_agent_worktree(path)
    }
    fn unlock_worktree(&mut self, session: &worktree::Session) -> Result<(), String> {
        (**self).unlock_worktree(session)
    }
    fn defer_worktree_unlock(
        &mut self,
        session: &worktree::Session,
        commands: &[&str],
    ) -> Result<(), String> {
        (**self).defer_worktree_unlock(session, commands)
    }
    fn worktree_changes(&self, path: &Path, base: &str) -> Option<worktree::Changes> {
        (**self).worktree_changes(path, base)
    }
    fn remove_worktree(
        &mut self,
        session: &worktree::Session,
        discard: bool,
    ) -> Result<(), worktree::RemovalError> {
        (**self).remove_worktree(session, discard)
    }
    fn make_agent_worktree(
        &mut self,
        working: &Path,
        name: &str,
        cancel: &Cancel,
    ) -> Result<super::agent::Checkout, worktree::Unmade> {
        (**self).make_agent_worktree(working, name, cancel)
    }
    fn git_status(&self, dir: &Path) -> Option<GitStatus> {
        (**self).git_status(dir)
    }
    fn save_mcp_text(
        &mut self,
        folder: &Path,
        server: &str,
        tool: &str,
        text: &str,
    ) -> io::Result<PathBuf> {
        (**self).save_mcp_text(folder, server, tool, text)
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, data: &[u8]) -> io::Result<PathBuf> {
        (**self).save_mcp_json(folder, id, data)
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        (**self).read(path)
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        (**self).open_read(path)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        (**self).write(path, content)
    }

    fn replace(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        (**self).replace(path, content)
    }

    fn write_plan(
        &mut self,
        path: &Path,
        content: &[u8],
        replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        (**self).write_plan(path, content, replace)
    }

    fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
        (**self).plan_entry(path)
    }

    fn read_plan(&mut self, path: &Path, owner: PlanFileId) -> Option<Vec<u8>> {
        (**self).read_plan(path, owner)
    }

    fn exists(&self, path: &Path) -> bool {
        (**self).exists(path)
    }

    fn missing_or_regular_file(&self, path: &Path) -> bool {
        (**self).missing_or_regular_file(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        (**self).is_dir(path)
    }

    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        (**self).resolved(path)
    }

    fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
        (**self).bash_path(path, directory)
    }

    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        (**self).find_files(query)
    }

    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        (**self).search(query)
    }

    fn web_search(
        &mut self,
        search: &web_search::Search<'_>,
        interrupt: &retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        (**self).web_search(search, interrupt)
    }

    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
    ) -> web_fetch::Fetched {
        (**self).fetch(fetch, results, cancel)
    }

    fn local_offset_ms(&self, at: i64) -> i64 {
        (**self).local_offset_ms(at)
    }

    fn process_started(&self) -> Option<u64> {
        (**self).process_started()
    }

    fn process_runs(&self, pid: u32, started: Option<u64>) -> bool {
        (**self).process_runs(pid, started)
    }

    fn hold_lock(&mut self, path: &Path) -> bool {
        (**self).hold_lock(path)
    }

    fn lock_change(&mut self, path: &Path) -> Option<Box<dyn std::any::Any>> {
        (**self).lock_change(path)
    }

    fn beside(&mut self, work: Work) -> Option<Work> {
        (**self).beside(work)
    }
}

#[cfg(any(test, feature = "testing"))]
#[derive(Debug, PartialEq)]
pub enum ToolStep {
    Ready,
    Bash,
    Returned,
    Question,
    Handoff,
    End,
    Running,
    Recorded,
    Answered,
}

#[cfg(any(test, feature = "testing"))]
impl Cancel {
    pub fn pause_step(&self, step: ToolStep) {
        if let Some(steps) = &self.steps {
            let (resume, held) = std::sync::mpsc::channel();
            if steps.send((step, resume)).is_ok() {
                // A test that dropped its end holds no step any more, this one included.
                let released = held.recv_timeout(Duration::from_secs(10));
                let timed_out = Err(std::sync::mpsc::RecvTimeoutError::Timeout);
                assert_ne!(released, timed_out, "a step was held for too long");
            }
        }
    }
}
