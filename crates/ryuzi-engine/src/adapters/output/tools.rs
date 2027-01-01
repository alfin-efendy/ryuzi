//! The effects of Actions on this machine (ADR 0025): the Bash tool runs Git for Windows' bash,
//! found where the comparator finds it, in a job of its own so that an interrupt, its timeout or
//! its end ends the whole process tree, and a background command in a job of its own too, its
//! output in a file under Ryuzi's temporary folder until exit (ADR 0019); the file tools read and
//! write the local filesystem, and the search tools walk it.

use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufRead, PipeReader, PipeWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::git::changes::{Before, Repositories};
use super::{search, temporary, web_fetch::Pages};
use crate::application::retry::Interrupt;
use crate::application::tools::search::{FileHits, FileQuery, Found, LineQuery, SearchResult};
use crate::application::tools::web_fetch::{Fetch, Fetched};
use crate::application::tools::web_search::{Hit, Search};
use crate::application::tools::{
    agent, bash, board, monitor, Cancel, Effects, FilesBefore, PlanEntry, ShellCommand, ShellRun,
    Task, Work,
};
use crate::domain::journal::PlanFileId;
use crate::domain::shell_diff::ShellDiff;
use crate::domain::worktree;

mod printed;
mod scripts;
mod transient;
use printed::{Out, Printed};
use transient::Transient;

/// How often a running command is looked at for its end or an interrupt.
const POLL: Duration = Duration::from_millis(10);
/// How long a command that failed waits for a console interrupt that may have ended it.
const INTERRUPT_GRACE: Duration = Duration::from_millis(200);
/// The comparator takes the output collected when the command settles. Allow our reader
/// the same 200 ms as INTERRUPT_GRACE to hand over the last buffered chunks.
const OUTPUT_DRAIN_GRACE: Duration = Duration::from_millis(200);
/// The exit code a command that outlived its timeout reports (fixtures/authorization/
/// bash-failures-print.json).
const TIMED_OUT: i32 = 143;

/// The local machine's shell and files, and the background commands it runs.
pub struct Local {
    #[cfg(any(test, feature = "testing"))]
    pub after_output: Option<(usize, AfterOutput)>,
    #[cfg(test)]
    move_writer: Option<MoveWriter>,
    #[cfg(test)]
    retain_pipe: Option<Sender<PipeWriter>>,
    #[cfg(test)]
    on_plan_open: Option<fn(&Path)>,
    #[cfg(test)]
    after_settled: Option<AfterSettled>,
    bash: Option<PathBuf>,
    shell_home: Option<String>,
    pages: Pages,
    search: search::Options,
    /// Whether a command shares Ryuzi's console, so that a console interrupt (Ctrl+C) stops it,
    /// as in print mode. Otherwise, as in the interactive shell, it has a hidden console of its
    /// own, and what a program it starts writes to its console stays off the shell's screen.
    console_interrupts: bool,
    /// Ryuzi's folder in the temporary directory.
    temporary: Option<PathBuf>,
    /// The background commands still running.
    tasks: Vec<Running>,
    /// The threads of stopped commands that may still drain, each with its output.
    finishing: Vec<(JoinHandle<()>, Sink)>,
    /// Where each background command's thread reports its ID and exit code once it ends, and
    /// where they are read.
    ends: Sender<Ended>,
    ended: Receiver<Ended>,
    /// Identifies this Local's files in the process-wide Ctrl+Break registry.
    output: background::Owner,
    /// Only for print runs without Session persistence. Separate from background tasks,
    /// since the Session's folder can already contain another run's files.
    transient: Option<Transient>,
    /// The Session whose background the running [`Effects::bash_moving`] command moves to at
    /// its timeout.
    move_at_timeout: Option<String>,
    /// The lock file taken with [`Effects::hold_lock`], here or by the work beside.
    held: Arc<Mutex<Option<super::journal::Held>>>,
    /// The repositories whose files were compared around a command.
    repositories: Repositories,
    /// The thread that does the work given to [`Effects::beside`], from the first one on.
    beside: Option<(Sender<Work>, JoinHandle<()>)>,
    /// What that thread waits for before the first work, as on a drive that does not answer.
    #[cfg(any(test, feature = "testing"))]
    pub hold_beside: Option<Receiver<()>>,
}

#[cfg(any(test, feature = "testing"))]
pub type AfterOutput = Box<dyn FnOnce(&mut Child) + Send>;

#[cfg(test)]
type MoveWriter = Box<dyn FnOnce(&Task, fs::File) -> Out + Send>;

/// Runs on a background command's thread once its end is settled, with whether the stop settled
/// it, before the thread writes that end.
#[cfg(test)]
type AfterSettled = Box<dyn FnOnce(bool) + Send>;

/// The output a background command's thread writes to. Whatever stops waiting for that thread
/// before its files are removed closes the output first ([`close`]), so the thread writes nothing
/// once they are gone (ADR 0019).
type Sink = Arc<Mutex<Option<Box<dyn Write + Send>>>>;

/// A background command's ID and exit code, once it ended.
type Ended = (String, i32);

/// A background command: its ID, its job, the thread that waits for it and writes its end, and
/// whether its end is settled. The stop and the thread each set `settled` once and read what it
/// held: the first to set it decides whether the command was stopped or ended by itself. A
/// watched command has a third that may settle it, its keeper ([`keep`]), which then raises
/// `kept`: the stop that comes later reports the keeper's.
struct Running {
    id: String,
    worktree_lock: Option<Arc<AgentLock>>,
    job: Arc<job::Job>,
    settled: Arc<AtomicBool>,
    kept: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    sink: Sink,
}

/// A command's job is ended before its Running entry is dropped, on completion, stop and
/// teardown alike. The last occupant releases the agent lock without removing the checkout.
struct AgentLock(worktree::Session);

impl Drop for AgentLock {
    fn drop(&mut self) {
        if let Err(error) = super::git::worktree::unlock(&self.0) {
            // The Agent has already returned its result.
            let _ = writeln!(
                io::stderr(),
                "Could not unlock {}: {error}",
                self.0.path.display()
            );
        }
    }
}

impl Local {
    fn save_result(
        &mut self,
        folder: &Path,
        file: PathBuf,
        mut data: impl Read,
    ) -> io::Result<PathBuf> {
        if let Some(transient) = &mut self.transient {
            transient.save(folder, &file, data)?;
        } else {
            fs::create_dir_all(folder)?;
            io::copy(&mut data, &mut fs::File::create_new(&file)?)?;
        }
        Ok(file)
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn for_task_test(cwd: &Path) -> (Self, PathBuf) {
        let mut local = Self::new(|_| None, false);
        let root = cwd.join("temporary");
        local.temporary = Some(root.clone());
        (local, root.join(folder_key(cwd)))
    }

    /// The machine's effects, with the bash `var` lets it find.
    pub fn new(var: impl Fn(&str) -> Option<String>, console_interrupts: bool) -> Local {
        let (ends, ended) = mpsc::channel();
        Local {
            #[cfg(any(test, feature = "testing"))]
            after_output: None,
            #[cfg(test)]
            move_writer: None,
            #[cfg(test)]
            retain_pipe: None,
            #[cfg(test)]
            on_plan_open: None,
            #[cfg(test)]
            after_settled: None,
            pages: Pages::new(var("SSL_CERT_FILE").map(PathBuf::from)),
            shell_home: var("HOME"),
            search: search::Options::from_env(&var),
            bash: find_bash(var),
            console_interrupts,
            temporary: temporary::directory(),
            tasks: Vec::new(),
            finishing: Vec::new(),
            ends,
            ended,
            output: background::Owner::default(),
            transient: None,
            move_at_timeout: None,
            held: Arc::default(),
            repositories: Repositories::default(),
            beside: None,
            #[cfg(any(test, feature = "testing"))]
            hold_beside: None,
        }
    }

    /// The task a foreground command becomes if it is moved to the background, and its new file.
    fn foreground_file(&mut self, shell: &ShellCommand<'_>, session: &str) -> Option<(Task, Out)> {
        let (task, out) = self.task_output(shell, session).ok()?;
        #[cfg(test)]
        if let Some(writer) = self.move_writer.take() {
            let out = writer(&task, out);
            return Some((task, out));
        }
        Some((task, Box::new(out)))
    }

    /// Adds `chunk` to what a foreground command `printed`, all of which goes to a file once it
    /// no longer fits.
    fn collect(
        &mut self,
        printed: &mut Printed,
        chunk: &[u8],
        shell: &ShellCommand<'_>,
        session: &str,
    ) {
        if let Some(broken) = printed.push(chunk, || self.foreground_file(shell, session)) {
            self.output.discard(&broken);
        }
    }

    /// The task of a foreground command that is moved to the background, its file holding what
    /// the command `printed` so far.
    fn moving(
        &mut self,
        printed: &mut Printed,
        shell: &ShellCommand<'_>,
        session: &str,
    ) -> Option<(Task, Out)> {
        match printed.move_out(|| self.foreground_file(shell, session)) {
            Ok(moving) => Some(moving),
            Err(broken) => {
                if let Some(broken) = broken {
                    self.output.discard(&broken);
                }
                None
            }
        }
    }

    /// The folder in Ryuzi's temporary directory that holds the background output of the
    /// Sessions whose commands run in `cwd`.
    fn workspace_output(&self, cwd: &Path) -> Option<PathBuf> {
        let root = self.temporary.as_ref()?;
        Some(root.join(folder_key(cwd)))
    }

    fn task_output(
        &mut self,
        shell: &ShellCommand<'_>,
        session: &str,
    ) -> Result<(Task, fs::File), String> {
        let workspace = self
            .workspace_output(shell.cwd)
            .ok_or("There is no temporary directory for the command's output")?;
        let id = random_id("b", 8);
        let (file, out) = self
            .output
            .create(&workspace, session, &id)
            .map_err(|error| error.to_string())?;
        Ok((Task { id, file }, out))
    }

    /// Only the readers own pipes. The task owns the file and can finish it even
    /// when a writer outside the job keeps a reader blocked after the child exits.
    fn track<W: Write + Send + 'static>(
        &mut self,
        task: &Task,
        job: Arc<job::Job>,
        mut child: Child,
        out: W,
        chunks: Receiver<Vec<u8>>,
        timeout: Option<Duration>,
    ) {
        background::keep_job(job.handle());
        let ended = self.ends.clone();
        let (id, waiting) = (task.id.clone(), job.clone());
        let settled = Arc::new(AtomicBool::new(false));
        let stopped = settled.clone();
        #[cfg(test)]
        let after_settled = self.after_settled.take();
        let started = Instant::now();
        let sink: Sink = Arc::new(Mutex::new(Some(Box::new(out))));
        let held = sink.clone();
        let thread = thread::spawn(move || {
            let write_out = |bytes: &[u8]| match locked(&held).as_mut() {
                Some(out) => out.write_all(bytes),
                None => Ok(()),
            };
            // Keep draining even after a write error so the child's next write still succeeds.
            let mut failed = false;
            let mut write = |bytes: Vec<u8>| {
                failed = failed || write_out(&bytes).is_err();
            };
            let code = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break exit_code(status).unwrap_or(1),
                    Err(_) => break 1,
                    Ok(None) => {}
                }
                if stopped.load(Ordering::Acquire)
                    || timeout.is_some_and(|limit| started.elapsed() >= limit)
                {
                    waiting.end();
                    let _ = child.kill();
                    let _ = child.wait();
                    break bash::BACKGROUND_TIMEOUT;
                }
                match chunks.recv_timeout(POLL) {
                    Ok(bytes) => write(bytes),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(POLL),
                }
            };
            let killed = stopped.swap(true, Ordering::AcqRel);
            #[cfg(test)]
            if let Some(hook) = after_settled {
                hook(killed);
            }
            waiting.end();
            drain_output(chunks, write);
            let _ = match killed || code == bash::BACKGROUND_TIMEOUT {
                true => write_out(b"\n[killed]\n"),
                false => write_out(format!("\n[exited with code {code}]\n").as_bytes()),
            };
            close(&held);
            if !killed {
                let _ = ended.send((id, code));
            }
        });
        self.tasks.push(Running {
            id: task.id.clone(),
            worktree_lock: None,
            job,
            settled,
            kept: Arc::default(),
            thread,
            sink,
        });
    }

    fn join_task(&mut self, at: usize) {
        let task = self.tasks.remove(at);
        background::forget_job(task.job.handle());
        // Give a normal stop time to flush its marker without blocking the input thread.
        let until = Instant::now() + Duration::from_millis(40);
        if !finished_by(&task.thread, until) {
            self.finishing.retain(|(worker, _)| !worker.is_finished());
            self.finishing.push((task.thread, task.sink));
        }
    }

    pub fn discard_outputs_on_exit(&mut self) {
        self.transient = super::profile::data_dir().map(Transient::new);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Closes the output of a thread that may still write to it.
fn close(sink: &Sink) {
    drop(locked(sink).take());
}

fn finished_by(worker: &JoinHandle<()>, until: Instant) -> bool {
    while !worker.is_finished() {
        if Instant::now() >= until {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
    true
}

/// Allow all writers one shared drain interval, then close what any still holds before removing
/// the files (ADR 0019).
impl Drop for Local {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.settled.store(true, Ordering::Release);
            task.job.end();
        }
        let until = Instant::now() + OUTPUT_DRAIN_GRACE + POLL;
        for task in self.tasks.drain(..) {
            if !finished_by(&task.thread, until) {
                close(&task.sink);
            }
            background::forget_job(task.job.handle());
        }
        for (worker, sink) in self.finishing.drain(..) {
            if !finished_by(&worker, until) {
                close(&sink);
            }
        }
        // The lock file is given up with the work beside, unless a drive that does not answer
        // keeps that.
        if let Some((send, thread)) = self.beside.take() {
            drop(send);
            finished_by(&thread, until);
        }
        self.output.remove(None);
    }
}

/// How long the removal of a background command's file is retried while it is still
/// held: the output file's writer closes it only after the command's tree has ended.
const REMOVAL_GRACE: Duration = Duration::from_secs(2);

fn remove_file(file: &Path, deadline: Instant) -> bool {
    while let Err(error) = fs::remove_file(file) {
        if error.kind() == io::ErrorKind::NotFound {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(POLL);
    }
    true
}

/// Ctrl+Break in print mode ends Ryuzi without running destructors (ADR 0019).
#[cfg(windows)]
pub fn end_background() {
    background::end_all();
}

/// Switch, Drop and Ctrl+Break share one list so they agree on which files remain.
/// A job is forgotten before its handle is closed, so the handles listed are open.
mod background {
    use super::{remove_file, REMOVAL_GRACE};
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    #[derive(Default)]
    pub(super) struct Owner(Arc<()>);

    struct Output {
        owner: Arc<()>,
        session: String,
        path: PathBuf,
    }

    struct Started {
        jobs: Vec<usize>,
        files: Vec<Output>,
        tasks: Vec<Output>,
        sessions: Vec<Output>,
        // The last Session to leave can belong to a different Owner.
        workspaces: Vec<PathBuf>,
    }

    static STARTED: Mutex<Started> = Mutex::new(Started {
        jobs: Vec::new(),
        files: Vec::new(),
        tasks: Vec::new(),
        sessions: Vec::new(),
        workspaces: Vec::new(),
    });

    fn started() -> std::sync::MutexGuard<'static, Started> {
        STARTED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn keep_job(job: usize) {
        started().jobs.push(job);
    }

    pub fn forget_job(job: usize) {
        started().jobs.retain(|kept| *kept != job);
    }

    impl Owner {
        pub(super) fn create(
            &self,
            workspace: &Path,
            session: &str,
            id: &str,
        ) -> io::Result<(PathBuf, fs::File)> {
            let mut kept = started();
            let entry = |path: &Path| Output {
                owner: self.0.clone(),
                session: session.to_owned(),
                path: path.to_owned(),
            };
            let folder = workspace.join(session);
            let tasks = folder.join("tasks");
            if let Some(parent) = workspace.parent() {
                fs::create_dir_all(parent)?;
            }
            // Without a Session ID the workspace itself is the Session folder below.
            if !session.is_empty() && create_dir(workspace)? {
                kept.workspaces.push(workspace.to_owned());
            }
            if create_dir(&folder)? {
                kept.sessions.push(entry(&folder));
            }
            if create_dir(&tasks)? {
                kept.tasks.push(entry(&tasks));
            }
            let file = tasks.join(format!("{id}.output"));
            let writer = fs::File::create_new(&file)?;
            kept.files.push(entry(&file));
            Ok((file, writer))
        }

        /// The path is compared as the comparator compares it, with case, so that a spelling
        /// the Session was never given stays under the normal check.
        pub(super) fn owns(&self, session: &str, path: &Path) -> bool {
            started().files.iter().any(|file| {
                Arc::ptr_eq(&self.0, &file.owner) && file.session == session && file.path == path
            })
        }

        pub(super) fn discard(&self, file: &Path) {
            started().remove(|output| Arc::ptr_eq(&self.0, &output.owner) && output.path == file);
        }

        pub(super) fn remove(&self, session: Option<&str>) {
            started().remove(|output| {
                Arc::ptr_eq(&self.0, &output.owner)
                    && session.is_none_or(|id| output.session.eq_ignore_ascii_case(id))
            });
        }
    }

    fn create_dir(path: &Path) -> io::Result<bool> {
        match fs::create_dir(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(false),
            Err(e) => Err(e),
        }
    }

    impl Started {
        fn remove(&mut self, selected: impl Fn(&Output) -> bool) {
            let deadline = Instant::now() + REMOVAL_GRACE;
            self.files
                .retain(|file| !selected(file) || !remove_file(&file.path, deadline));
            self.tasks
                .retain(|folder| !selected(folder) || !remove_empty(&folder.path));
            self.sessions.retain(|folder| {
                if !selected(folder) || !remove_empty(&folder.path) {
                    return true;
                }
                if !folder.session.is_empty() {
                    let parent = folder.path.parent().expect("Session under workspace");
                    self.workspaces
                        .retain(|workspace| workspace != parent || !remove_empty(workspace));
                }
                false
            });
        }
    }

    fn remove_empty(path: &Path) -> bool {
        match fs::remove_dir(path) {
            Ok(()) => true,
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub fn listed(folder: &Path) -> bool {
        started()
            .files
            .iter()
            .any(|file| file.path.starts_with(folder))
    }

    /// Hold the list so no job handle closes during termination.
    #[cfg(windows)]
    pub fn end_all() {
        let mut started = started();
        for job in &started.jobs {
            super::job::end(*job);
        }
        started.remove(|_| true);
    }
}

#[cfg(any(test, feature = "testing"))]
pub use background::listed;

/// Bash and stdio peers inherit the process environment with the selected HOME.
pub(super) fn child_command(program: &Path, home: Option<&str>) -> Command {
    let mut command = Command::new(program);
    if let Some(home) = home {
        command.env("HOME", home);
    }
    command
}

/// Starts `bash -c` on `command` in `cwd`, suspended until it has joined `job`, so that nothing
/// it starts escapes the job, on Ryuzi's console when `shared_console` and otherwise with a
/// hidden console of its own, with stdin closed and standard output and standard error written
/// to one pipe: the child and the pipe's end that reads them. The shell gets the command as the
/// comparator's does, as the quoted word of an `eval` that another command follows: it stays to
/// report a last command that a signal ends ('Terminated' and exit code 143 after TERM) in place
/// of becoming that command (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch s).
fn spawn(
    bash: &Path,
    home: Option<&str>,
    command: &str,
    cwd: &Path,
    job: &job::Job,
    shared_console: bool,
    #[cfg(test)] retain_pipe: Option<&Sender<PipeWriter>>,
) -> Result<(Child, PipeReader), String> {
    let failed = |error: io::Error| format!("Could not run Git Bash: {error}");
    let (reader, writer) = io::pipe().map_err(failed)?;
    #[cfg(test)]
    if let Some(retain) = retain_pipe {
        retain.send(writer.try_clone().map_err(failed)?).unwrap();
    }
    let errors = writer.try_clone().map_err(failed)?;
    let pipes = (writer, errors);
    let child = spawn_to(bash, home, command, cwd, job, shared_console, pipes)?;
    Ok((child, reader))
}

/// Starts the shell as [`spawn`] says, its standard output written to the first pipe and its
/// standard error to the second.
fn spawn_to(
    bash: &Path,
    home: Option<&str>,
    command: &str,
    cwd: &Path,
    job: &job::Job,
    shared_console: bool,
    (output, errors): (PipeWriter, PipeWriter),
) -> Result<Child, String> {
    let failed = |error: io::Error| format!("Could not run Git Bash: {error}");
    // The command, which holds the pipes' writing ends, is dropped once the child has them.
    let mut process = child_command(bash, home);
    process.arg("-c").arg(evaluated(command));
    // The comparator starts its shell detached from the terminal's console (chunk-apeq4vjx.js,
    // the Bash tool's spawn: `detached` and `windowsHide`). A console of its own keeps what a
    // program writes there, such as an Electron app's log, off the shell's screen.
    if shared_console {
        job::suspended(&mut process);
    } else {
        job::suspended_without_window(&mut process);
    }
    let mut child = process
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(errors)
        .spawn()
        .map_err(failed)?;
    if let Err(error) = job.start(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("Could not run Git Bash: {error}"));
    }
    Ok(child)
}

/// Copies what a watched command writes to standard output to its file as it comes, tells
/// `watch` each piece with the instant it was read at, and tells it when the command closed its
/// standard output. A piece is read only once the watch has taken the one before, so that
/// nothing the command writes waits in memory but what the watch keeps of it.
fn copy_watched(mut pipe: PipeReader, out: mpsc::SyncSender<Vec<u8>>, watch: &monitor::Shared) {
    let mut chunk = [0; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                let at = Instant::now();
                if out.send(chunk[..count].to_vec()).is_err() {
                    return;
                }
                monitor::locked(watch).wrote(at, &chunk[..count]);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    monitor::locked(watch).shut(Instant::now());
}

/// The most of a line of standard error that is held back for its end: a longer line is
/// written to the file in parts of this size, the first after `[stderr] `.
const ERROR_LINE: u64 = 64 * 1024;

/// Copies what a watched command writes to standard error to its file, each line after
/// `[stderr] `, and tells `watch` that it wrote there.
fn copy_errors(pipe: PipeReader, out: mpsc::SyncSender<Vec<u8>>, watch: &monitor::Shared) {
    let mut pipe = io::BufReader::new(pipe);
    let mut line = Vec::new();
    let mut begins = true;
    loop {
        line.clear();
        if begins {
            line.extend_from_slice(b"[stderr] ");
        }
        match (&mut pipe).take(ERROR_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                begins = line.ends_with(b"\n");
                monitor::locked(watch).wrote_errors();
                if out.send(std::mem::take(&mut line)).is_err() {
                    return;
                }
            }
        }
    }
}

/// How often a watched command's keeper looks at its watch.
const KEEP_STEP: Duration = Duration::from_millis(20);

/// Keeps a watched command: looks at `watch` every [`KEEP_STEP`] and stops the command, as
/// [`Effects::stop_task`] does, as soon as the watch says so, at its timeout or when it left
/// events out for too long, whatever the thread that runs the Turn is busy with. It then raises
/// `kept` and tells the watch, which holds the notice of the stop for the Actions to take up.
/// The keeper ends once the command's end is settled, by itself, by a stop or by the keeper.
fn keep(
    watch: &monitor::Shared,
    job: &job::Job,
    settled: &AtomicBool,
    kept: &AtomicBool,
    file: &Path,
) {
    // Without a job nothing can be stopped, as for `stop_task`.
    while job.handle() != 0 && !settled.load(Ordering::Acquire) {
        thread::sleep(KEEP_STEP);
        if !monitor::locked(watch).look(Instant::now()) {
            continue;
        }
        // Settled before by its thread or by a stop: the command ended without the keeper.
        if !settled.swap(true, Ordering::AcqRel) {
            kept.store(true, Ordering::Release);
            job.end();
            monitor::locked(watch).stopped(file);
        }
        return;
    }
}

/// The command line that evaluates `command`: `eval`, the command in single quotes, a single
/// quote of its own written `'\''`, then a command that does nothing.
fn evaluated(command: &str) -> String {
    format!("eval '{}' && :", command.replace('\'', r"'\''"))
}

/// The exit code of a shell that ended with `status` ([`bash::exit_code`]); none without one.
fn exit_code(status: ExitStatus) -> Option<i32> {
    status.code().map(bash::exit_code)
}

/// Reads everything `pipe` gets until every writer has closed it, on a thread of its own.
/// A bounded queue lets the task take over the same reader without waiting for a write.
fn read_output(mut pipe: PipeReader) -> Receiver<Vec<u8>> {
    let (send, chunks) = mpsc::sync_channel(4);
    thread::spawn(move || loop {
        let mut chunk = vec![0; 8192];
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => chunk.truncate(count),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        if send.send(chunk).is_err() {
            break;
        }
    });
    chunks
}

/// An outside writer can keep the pipe open or keep sending. One deadline
/// bounds both cases, including when stdout and stderr share the queue.
fn drain_output(chunks: Receiver<Vec<u8>>, mut write: impl FnMut(Vec<u8>)) {
    let deadline = Instant::now() + OUTPUT_DRAIN_GRACE;
    while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
        let Ok(chunk) = chunks.recv_timeout(remaining) else {
            break;
        };
        write(chunk);
    }
}

/// A new identifier: `length` random lowercase letters and digits after `prefix`.
fn random_id(prefix: &str, length: usize) -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut id = prefix.to_owned();
    while id.len() < prefix.len() + length {
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let bits = RandomState::new().hash_one((Instant::now(), count));
        id.push(DIGITS[(bits % DIGITS.len() as u64) as usize] as char);
    }
    id
}

/// The name of a new file for what the MCP server `server` gave, `what` saying what it is: the
/// time, and a random end that keeps two files of one millisecond apart.
fn mcp_file(server: &str, what: &str, extension: &str) -> String {
    let plain = |name: &str| name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let (server, what) = (plain(server), plain(what));
    format!("mcp-{server}-{what}-{now}-{}.{extension}", random_id("", 6))
}

/// The 16 hex digits that name a working directory's folder under `ryuzi/`: FNV-1a over its
/// path, as the comparator names one per project.
pub(super) fn folder_key(cwd: &Path) -> String {
    let hash = cwd
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// Git for Windows' bash where the comparator looks for it (static reading of its bundle,
/// chunk-2mqctdsf.js): the variable naming it (`RYUZI_GIT_BASH_PATH`, ADR 0004) when it is an
/// absolute path to an existing bash or sh, then the default install locations, then the git on
/// `PATH`, two folders up, in `bin`.
#[cfg(windows)]
pub fn find_bash(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(named) = var("RYUZI_GIT_BASH_PATH").map(PathBuf::from) {
        let name = named
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase());
        let shell = matches!(name.as_deref(), Some("bash.exe" | "sh.exe" | "bash" | "sh"));
        if shell && named.is_absolute() && named.exists() {
            return Some(named);
        }
    }
    let defaults = [
        r"C:\Program Files\Git\bin\bash.exe",
        r"C:\Program Files (x86)\Git\bin\bash.exe",
    ];
    if let Some(found) = defaults
        .iter()
        .map(PathBuf::from)
        .find(|path| path.exists())
    {
        return Some(found);
    }
    let path = var("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("git.exe"))
        .find(|git| git.exists())
        .map(|git| git.join("..").join("..").join("bin").join("bash.exe"))
        .filter(|bash| bash.exists())
}

/// The system bash where Git for Windows is not the shell: the usual install locations
/// first (a scrubbed `PATH`, as in service units and test harnesses, still finds it, as
/// the Windows defaults above do), then bash on `PATH`.
#[cfg(not(windows))]
pub fn find_bash(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(found) = ["/bin/bash", "/usr/bin/bash"]
        .iter()
        .map(PathBuf::from)
        .find(|path| path.exists())
    {
        return Some(found);
    }
    let path = var("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("bash"))
        .find(|bash| bash.exists())
}

fn redirected(entry: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes junctions and non-symlink tags.
        entry.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    entry.is_symlink()
}

fn plan_parent(path: &Path) -> Option<()> {
    if !path.is_absolute() {
        return None;
    }
    // Only the plans directory may still need creating. Check the whole
    // chain even then, before trusting a missing leaf under it.
    let folder = path.parent()?;
    let mut existing = folder;
    for dir in folder.ancestors() {
        match fs::symlink_metadata(dir) {
            Ok(entry) if entry.is_dir() && !redirected(&entry) => {}
            Err(e) if dir == folder && e.kind() == io::ErrorKind::NotFound => {
                existing = dir.parent()?;
            }
            _ => return None,
        }
    }
    fs::canonicalize(existing).ok()?;
    Some(())
}

fn plan_options() -> fs::OpenOptions {
    let mut options = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options
}

fn plan_identity(file: &fs::File, meta: &fs::Metadata) -> Option<PlanFileId> {
    if !meta.is_file() || redirected(meta) {
        return None;
    }
    #[cfg(windows)]
    {
        let info = winapi_util::file::information(file).ok()?;
        let id = transient::identity(file)?;
        (info.number_of_links() == 1 && id.1 != [0; 16]).then_some(id)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = file;
        (meta.nlink() == 1).then(|| (meta.dev(), u128::from(meta.ino()).to_le_bytes()))
    }
    #[cfg(not(any(windows, unix)))]
    None
}

/// Keep the directory handle until settlement. The OS cannot reuse its identity in the
/// meantime. Never follow a replacement junction or link when comparing the two entries.
fn checkout_directory(path: &Path) -> Option<fs::File> {
    let mut options = plan_options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT
        options.custom_flags(0x0200_0000 | 0x0020_0000);
    }
    let file = options.read(true).open(path).ok()?;
    let meta = file.metadata().ok()?;
    (meta.is_dir() && !redirected(&meta)).then_some(file)
}

fn same_directory(original: &fs::File, current: &fs::File) -> bool {
    #[cfg(windows)]
    {
        transient::identity(original)
            .is_some_and(|id| id.1 != [0; 16] && transient::identity(current) == Some(id))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |file: &fs::File| file.metadata().map(|meta| (meta.dev(), meta.ino())).ok();
        id(original).is_some_and(|old| id(current) == Some(old))
    }
    #[cfg(not(any(windows, unix)))]
    false
}

fn direct_path(path: &Path, plain: &Path, is_link: bool) -> bool {
    !is_link && path == plain
}

pub(super) fn canonical_path(path: &Path) -> Option<PathBuf> {
    let resolved = fs::canonicalize(path).ok()?;
    let text = resolved.to_str()?;
    #[cfg(windows)]
    if let Some(suffix) = text.strip_prefix(r"\\?\") {
        return Some(match suffix.strip_prefix(r"UNC\") {
            Some(share) => PathBuf::from(format!(r"\\{share}")),
            None => PathBuf::from(suffix),
        });
    }
    Some(PathBuf::from(text))
}

impl Effects for Local {
    fn shell_home(&self) -> Option<&str> {
        self.shell_home.as_deref()
    }

    /// Workflow scripts run in QuickJS (ADR 0088).
    fn workflow_runner(
        &self,
    ) -> Option<std::sync::Arc<dyn crate::application::workflow::Runner + Send + Sync>> {
        Some(std::sync::Arc::new(super::workflow::QuickJs::default()))
    }

    fn script_files(
        &self,
    ) -> Option<std::sync::Arc<dyn crate::application::workflow::scripts::ScriptFiles>> {
        Some(std::sync::Arc::new(scripts::Files))
    }

    /// A schema's patterns are read by the same engine.
    fn patterns(&self) -> crate::domain::json_schema::Patterns {
        super::patterns::test
    }

    /// Pictures are fitted to the limits by the image codec (ADR 0095).
    fn pictures(&self) -> crate::domain::image::Fit {
        super::picture::fit
    }

    /// The workflow files of the profile and the projects (ticket 45).
    fn workflows(&self, cwd: &Path, print: bool) -> crate::application::workflow::lookup::Found {
        super::workflows::discover(cwd, print).found
    }

    fn plugin_workflows(
        &self,
        plugins: &[(String, PathBuf)],
    ) -> Vec<crate::application::workflow::lookup::Definition> {
        super::workflows::of_plugins(plugins)
    }

    fn make_worktree(
        &mut self,
        working: &Path,
        name: Option<&str>,
    ) -> Result<worktree::Made, worktree::Unmade> {
        let settings = super::settings::worktree_settings(working);
        super::git::worktree::make(working, name, &settings, std::process::id())
    }

    fn place(&self, path: &Path) -> crate::domain::isolation::Place {
        super::files::place(path)
    }

    fn record_job_worktree(
        &mut self,
        job: &str,
        session: &str,
        worktree: Option<(&Path, &str)>,
    ) -> Result<(), String> {
        super::daemon::record_worktree(job, session, worktree).map_err(|error| error.to_string())
    }

    fn find_worktree(&self, working: &Path, path: &Path) -> Option<worktree::Found> {
        super::git::worktree::find(working, path)
    }

    fn enter_worktree(&mut self, path: &Path) -> bool {
        super::git::worktree::cleanup::enter(path)
    }

    fn hold_agent_worktree(&mut self, path: &Path) -> Option<Box<dyn std::any::Any + Send>> {
        let held = super::git::worktree::cleanup::hold(path, std::process::id())?;
        Some(Box::new(AgentLock(held)))
    }

    fn unlock_worktree(&mut self, session: &worktree::Session) -> Result<(), String> {
        super::git::worktree::unlock(session)
    }

    fn defer_worktree_unlock(
        &mut self,
        session: &worktree::Session,
        commands: &[&str],
    ) -> Result<(), String> {
        let lock = Arc::new(AgentLock(session.clone()));
        for task in &mut self.tasks {
            if commands.contains(&task.id.as_str()) {
                task.worktree_lock = Some(lock.clone());
            }
        }
        Ok(())
    }

    fn worktree_changes(&self, path: &Path, base: &str) -> Option<worktree::Changes> {
        super::git::worktree::changes(path, base)
    }

    fn remove_worktree(
        &mut self,
        session: &worktree::Session,
        discard: bool,
    ) -> Result<(), worktree::RemovalError> {
        super::git::worktree::remove(session, discard)
    }

    fn make_agent_worktree(
        &mut self,
        working: &Path,
        name: &str,
        cancel: &Cancel,
    ) -> Result<agent::Checkout, worktree::Unmade> {
        let settings = super::settings::worktree_settings(working);
        let (pid, stopped) = (std::process::id(), || cancel.is_cancelled());
        let made = super::git::worktree::make_for_agent(working, name, &settings, pid, &stopped)?;
        let directory = checkout_directory(&made.path);
        Ok(agent::Checkout {
            session: made.entered(working.to_path_buf()),
            verify: Box::new(move |session| {
                directory
                    .zip(checkout_directory(&session.path))
                    .is_some_and(|(old, current)| same_directory(&old, &current))
                    && super::git::worktree::still_registered(session)
            }),
        })
    }

    fn git_status(&self, dir: &Path) -> Option<crate::domain::context::GitStatus> {
        super::git::status(dir)
    }

    fn discard_outputs_on_exit(&mut self) {
        Local::discard_outputs_on_exit(self);
    }

    fn local_offset_ms(&self, at: i64) -> i64 {
        super::process::local_offset_ms(at)
    }

    fn process_started(&self) -> Option<u64> {
        super::process::started(std::process::id())
    }

    fn process_runs(&self, pid: u32, started: Option<u64>) -> bool {
        super::process::runs(pid, started)
    }

    fn hold_lock(&mut self, path: &Path) -> bool {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.as_ref().is_some_and(|held| held.holds(path)) {
            *held = None;
            *held = super::journal::Held::take(path);
        }
        held.is_some()
    }

    fn lock_change(&mut self, path: &Path) -> Option<Box<dyn std::any::Any>> {
        fs::create_dir_all(path.parent()?).ok()?;
        let lock = super::profile::Lock::take(path, |lock| match fs::symlink_metadata(lock) {
            // A link or a folder in the lock's place never goes, so it is not waited for.
            Ok(there) if !there.is_file() => Err(io::ErrorKind::InvalidInput.into()),
            _ => fs::File::create_new(lock),
        });
        Some(Box::new(lock.ok()?))
    }

    fn beside(&mut self, work: Work) -> Option<Work> {
        if self.beside.is_none() {
            let (send, works) = mpsc::channel::<Work>();
            let held = self.held.clone();
            #[cfg(any(test, feature = "testing"))]
            let hold = self.hold_beside.take();
            let thread = thread::Builder::new().spawn(move || {
                #[cfg(any(test, feature = "testing"))]
                hold.map(|hold| hold.recv());
                let mut effects = Local::new(|_| None, false);
                effects.held = held;
                for work in works {
                    work(&mut effects);
                }
            });
            self.beside = thread.ok().map(|thread| (send, thread));
        }
        match &self.beside {
            Some((send, _)) => send.send(work).err().map(|unsent| unsent.0),
            None => Some(work),
        }
    }

    fn web_search(
        &mut self,
        search: &Search<'_>,
        interrupt: &Interrupt,
    ) -> Result<Vec<Hit>, String> {
        super::exa::search(search, interrupt)
    }

    fn fetch(&mut self, fetch: &Fetch<'_>, results: Option<&Path>, cancel: &Cancel) -> Fetched {
        self.pages.fetch(fetch, results, cancel)
    }

    fn has_shell(&self) -> bool {
        self.bash.is_some()
    }

    fn files_before(&mut self, cwd: &Path, cancel: &Cancel) -> Option<FilesBefore> {
        let temporary = self.temporary.as_deref()?;
        let before = (self.repositories).before(cwd, temporary, &|| cancel.is_cancelled())?;
        Some(Box::new(before))
    }

    fn files_changed(&mut self, before: FilesBefore, cancel: &Cancel) -> ShellDiff {
        match before.downcast::<Option<Before>>().map(|before| *before) {
            Ok(Some(before)) => self.repositories.since(&before, &|| cancel.is_cancelled()),
            _ => ShellDiff::unavailable(),
        }
    }

    /// Runs `command` in its folder through `bash -c`, in a job it joins before it starts (see
    /// [`spawn`]). Cancellation, a console interrupt or timeout ends the whole tree.
    /// When the shell exits on its own, jobs it started with `&` can keep running.
    /// An output that no longer fits in what [`Printed`] holds goes to the file the command would
    /// have as a background task, in the same Session.
    fn bash(&mut self, shell: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        let bash = self.bash.as_ref().ok_or("Git Bash was not found")?;
        let job = Arc::new(job::Job::new());
        let _interrupts = self
            .console_interrupts
            .then(|| interrupt::Guard::install(cancel.clone(), &job));
        let (mut child, pipe) = spawn(
            bash,
            self.shell_home(),
            shell.command,
            shell.cwd,
            &job,
            self.console_interrupts,
            #[cfg(test)]
            self.retain_pipe.as_ref(),
        )?;
        let chunks = read_output(pipe);
        let mut printed = Printed::default();
        let session = match (&self.move_at_timeout, shell.interactive) {
            (Some(session), _) => session.clone(),
            (None, Some((_, session))) => session.to_owned(),
            (None, None) => String::new(),
        };
        let started = Instant::now();
        if let Some((call, _)) = shell.interactive {
            *cancel.foreground() = Some(bash::Foreground {
                call: call.to_owned(),
                started,
                lines: 0,
                requested: None,
            });
        }
        #[cfg(any(test, feature = "testing"))]
        if let Some((_, hold)) = self.after_output.take_if(|(n, _)| *n == 0) {
            hold(&mut child);
        }
        let (code, interrupted, timed_out) = loop {
            if cancel.is_cancelled() {
                job.end();
                let _ = child.kill();
                let _ = child.wait();
                break (None, true, false);
            }
            if started.elapsed() >= shell.timeout {
                // A command moved at its timeout keeps running in the background with what it
                // printed so far at the start of its task file; a failed move ends it as before.
                if self.move_at_timeout.take().is_some() {
                    if let Some((task, out)) = self.moving(&mut printed, shell, &session) {
                        let limit = bash::background_timeout(None);
                        self.track(&task, job, child, out, chunks, Some(limit));
                        return Ok(ShellRun {
                            moved: Some(task),
                            output: printed.until_now(),
                            timed_out: true,
                            ..ShellRun::default()
                        });
                    }
                }
                job.end();
                let _ = child.kill();
                let _ = child.wait();
                break (Some(TIMED_OUT), false, true);
            }
            match child.try_wait() {
                // The console's interrupt reaches the command too, which can end before the
                // handler's own thread has run: a failed end waits a moment for it.
                Ok(Some(status)) if status.code() != Some(0) && self.console_interrupts => {
                    let deadline = Instant::now() + INTERRUPT_GRACE;
                    while !cancel.is_cancelled() && Instant::now() < deadline {
                        thread::sleep(POLL);
                    }
                    break (exit_code(status), cancel.is_cancelled(), false);
                }
                Ok(Some(status)) => break (exit_code(status), cancel.is_cancelled(), false),
                Ok(None) => {}
                Err(error) => return Err(error.to_string()),
            }
            if shell.interactive.is_some() {
                let requested = cancel
                    .foreground()
                    .as_mut()
                    .and_then(|s| s.requested.take());
                if let Some(after) = requested {
                    // The move wins this poll. If it fails, Esc still cancels
                    // the foreground child on the next poll.
                    if after == bash::AfterMove::Interrupt {
                        cancel.cancel();
                    }
                    // The Model can read the task file as soon as it receives the result. If the
                    // file cannot be opened or written the child is still ours to wait for.
                    let Some((task, out)) = self.moving(&mut printed, shell, &session) else {
                        continue;
                    };
                    self.track(&task, job, child, out, chunks, None);
                    return Ok(ShellRun {
                        moved: Some(task),
                        ..ShellRun::default()
                    });
                }
            }
            match chunks.recv_timeout(POLL) {
                Ok(chunk) => {
                    if shell.interactive.is_some() {
                        // chunk-apeq4vjx.js, bde.pollProgress counts the trailing empty line.
                        let lines = chunk.iter().filter(|&&b| b == b'\n').count();
                        if let Some(shell) = cancel.foreground().as_mut() {
                            shell.lines +=
                                lines + usize::from(printed.bytes() == 0 && chunk[0] != b'\n');
                        }
                    }
                    self.collect(&mut printed, &chunk, shell, &session);
                    #[cfg(any(test, feature = "testing"))]
                    if let Some((_, hold)) =
                        self.after_output.take_if(|(n, _)| printed.bytes() >= *n)
                    {
                        hold(&mut child);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(POLL),
            }
        };
        if interrupted || timed_out {
            job.end();
        } else {
            #[cfg(windows)]
            job.set_kill_on_close(false)?;
        }
        drain_output(chunks, |chunk| {
            self.collect(&mut printed, &chunk, shell, &session);
        });
        let (output, mut long) = printed.finish();
        if interrupted {
            if let Some(file) = long.as_mut().and_then(|long| long.file.take()) {
                self.output.discard(&file);
            }
        }
        Ok(ShellRun {
            output,
            long,
            code,
            interrupted,
            timed_out,
            ..ShellRun::default()
        })
    }

    /// Runs `command` as [`Effects::bash`] does, until its timeout moves it to the background of
    /// Session `session` (fixtures/background/bg-switch-auto-print.json).
    fn bash_moving(
        &mut self,
        shell: &ShellCommand<'_>,
        cancel: &Cancel,
        session: &str,
    ) -> Result<ShellRun, String> {
        self.move_at_timeout = Some(session.to_owned());
        let run = self.bash(shell, cancel);
        self.move_at_timeout = None;
        run
    }

    /// Starts `command` through `bash -c` (see [`spawn`]) in a job of its own, its output written
    /// to `ryuzi/{folder key}/{session}/tasks/{id}.output` in the temporary directory and
    /// followed by its exit code (fixtures/authorization/bash-failures-print.json) or
    /// `[killed]` when stopped from the panel. Its end also ends what it started.
    fn start_task(&mut self, shell: &ShellCommand<'_>, session: &str) -> Result<Task, String> {
        let bash = self.bash.clone().ok_or("Git Bash was not found")?;
        let (task, out) = self.task_output(shell, session)?;
        let job = Arc::new(job::Job::new());
        let (child, pipe) = spawn(
            &bash,
            self.shell_home(),
            shell.command,
            shell.cwd,
            &job,
            self.console_interrupts,
            #[cfg(test)]
            self.retain_pipe.as_ref(),
        )?;
        let timeout = shell.interactive.is_none().then_some(shell.timeout);
        self.track(&task, job, child, out, read_output(pipe), timeout);
        Ok(task)
    }

    /// Starts `command` as [`Effects::start_task`] does, its standard output and its standard
    /// error in a pipe each: both go to the task's file, a line of standard error after
    /// `[stderr] `, and what it writes to standard output is also told to `watch` as it is read.
    /// A keeper of its own ([`keep`]) stops it when the watch says so.
    fn start_monitor(
        &mut self,
        shell: &ShellCommand<'_>,
        session: &str,
        watch: &monitor::Shared,
    ) -> Result<Task, String> {
        let failed = |error: io::Error| format!("Could not run Git Bash: {error}");
        let bash = self.bash.clone().ok_or("Git Bash was not found")?;
        let (output, to_output) = io::pipe().map_err(failed)?;
        let (errors, to_errors) = io::pipe().map_err(failed)?;
        #[cfg(test)]
        if let Some(retain) = &self.retain_pipe {
            retain.send(to_errors.try_clone().map_err(failed)?).unwrap();
        }
        let (task, out) = self.task_output(shell, session)?;
        let job = Arc::new(job::Job::new());
        let home = self.shell_home();
        let child = spawn_to(
            &bash,
            home,
            shell.command,
            shell.cwd,
            &job,
            self.console_interrupts,
            (to_output, to_errors),
        )?;
        let (send, chunks) = mpsc::sync_channel(4);
        let errors_out = send.clone();
        let error_watch = watch.clone();
        thread::spawn(move || copy_errors(errors, errors_out, &error_watch));
        let copied = watch.clone();
        thread::spawn(move || copy_watched(output, send, &copied));
        self.track(&task, job.clone(), child, out, chunks, None);
        if let Some(running) = self.tasks.last() {
            let (settled, kept) = (running.settled.clone(), running.kept.clone());
            let (watch, file) = (watch.clone(), task.file.clone());
            thread::spawn(move || keep(&watch, &job, &settled, &kept, &file));
        }
        Ok(task)
    }

    /// Creates the empty `ryuzi/{folder key}/{session}/tasks/{id}.output` in the temporary
    /// directory, which is removed with the Session's other background output (ADR 0019).
    fn agent_output(&mut self, id: &str, cwd: &Path, session: &str) -> Result<PathBuf, String> {
        let workspace = self
            .workspace_output(cwd)
            .ok_or("There is no temporary directory for the sub-agent's output file")?;
        let created = self.output.create(&workspace, session, id);
        created
            .map(|(file, _)| file)
            .map_err(|error| error.to_string())
    }

    fn agent_output_path(&self, id: &str, cwd: &Path, session: &str) -> Option<PathBuf> {
        let folder = self.workspace_output(cwd)?.join(session).join("tasks");
        Some(folder.join(format!("{id}.output")))
    }

    /// The next background command that ended, from the channel its thread reports on.
    fn ended_task(&mut self, wait: Option<Duration>) -> Option<(String, i32)> {
        let (id, code) = match wait.filter(|_| !self.tasks.is_empty()) {
            Some(wait) => self.ended.recv_timeout(wait).ok()?,
            None => self.ended.try_recv().ok()?,
        };
        if let Some(at) = self.tasks.iter().position(|task| task.id == id) {
            self.join_task(at);
        }
        Some((id, code))
    }

    fn task_over(&self, id: &str) -> Option<board::Over> {
        let task = self.tasks.iter().find(|task| task.id == id)?;
        let settled = task.settled.clone();
        Some(board::Over(Arc::new(move || {
            settled.load(Ordering::Acquire)
        })))
    }

    fn stop_task(&mut self, id: &str) -> bool {
        let Some(at) = self.tasks.iter().position(|task| task.id == id) else {
            return false;
        };
        let task = &self.tasks[at];
        // Stopped before by its keeper, at its watch's word: this stop takes that one up.
        if task.kept.load(Ordering::Acquire) {
            self.join_task(at);
            return true;
        }
        // Settled before by its thread: the command ended by itself, and that end is sent.
        if task.job.handle() == 0 || task.settled.swap(true, Ordering::AcqRel) {
            return false;
        }
        task.job.end();
        self.join_task(at);
        true
    }

    fn owns_task_output(&self, session: &str, path: &Path) -> bool {
        self.output.owns(session, path) && fs::symlink_metadata(path).is_ok_and(|f| f.is_file())
    }

    fn remove_task_output(&mut self, session: &str) {
        assert!(
            self.tasks.is_empty(),
            "cannot leave a Session with running commands"
        );
        // A stopped command's thread may still drain: its output closes before its file goes.
        for (_, sink) in &self.finishing {
            close(sink);
        }
        self.output.remove(Some(session));
    }

    /// Writes `output` to a new file `{id}.txt` in `folder`, `id` 9 random lowercase letters and
    /// digits (fixtures/authorization/bash-failures-print.json).
    fn save_output(&mut self, folder: &Path, output: &str) -> io::Result<PathBuf> {
        let file = folder.join(format!("{}.txt", random_id("", 9)));
        self.save_result(folder, file, output.as_bytes())
    }

    /// Copies the file `output` as [`Effects::save_output`] writes a text.
    fn save_output_file(&mut self, folder: &Path, output: &Path) -> io::Result<PathBuf> {
        let output = fs::File::open(output)?;
        let file = folder.join(format!("{}.txt", random_id("", 9)));
        self.save_result(folder, file, output)
    }

    fn discard_output(&mut self, file: &Path) {
        self.output.discard(file);
    }

    fn save_mcp_picture(
        &mut self,
        folder: &Path,
        server: &str,
        extension: &str,
        data: &[u8],
    ) -> io::Result<PathBuf> {
        let file = folder.join(mcp_file(server, "blob", extension));
        self.save_result(folder, file, data)
    }

    fn save_mcp_text(
        &mut self,
        folder: &Path,
        server: &str,
        tool: &str,
        text: &str,
    ) -> io::Result<PathBuf> {
        let file = folder.join(mcp_file(server, tool, "txt"));
        self.save_result(folder, file, text.as_bytes())
    }

    fn save_mcp_json(&mut self, folder: &Path, id: &str, data: &[u8]) -> io::Result<PathBuf> {
        // A tool ID comes from the model, never treat it as a path.
        if !id.starts_with("toolu_")
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.save_result(folder, folder.join(format!("{id}.json")), data)
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn Read>)> {
        let file = fs::File::open(path)?;
        Ok((file.metadata()?.len(), Box::new(file)))
    }

    fn read_plan(&mut self, path: &Path, owner: PlanFileId) -> Option<Vec<u8>> {
        use crate::domain::notebook::READ_LIMIT;
        // The directory check is independent of the leaf. Never follow a
        // replacement link, even if it points back to the original file.
        plan_parent(path)?;
        let file = plan_options().read(true).open(path).ok()?;
        let meta = file.metadata().ok()?;
        if meta.len() > READ_LIMIT as u64 || plan_identity(&file, &meta)? != owner {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(READ_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() <= READ_LIMIT).then_some(bytes)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, content)
    }

    fn replace(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        super::profile::replace(path, |file| file.write_all(content))
    }

    fn write_plan(
        &mut self,
        path: &Path,
        content: &[u8],
        replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = plan_options()
            .write(true)
            .create_new(replace.is_none())
            .open(path)?;
        #[cfg(test)]
        if let Some(hook) = self.on_plan_open.take() {
            hook(path);
        }
        let id = plan_identity(&file, &file.metadata()?).ok_or(io::ErrorKind::PermissionDenied)?;
        if let Some(expected) = replace {
            if id != expected {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            file.set_len(0)?;
        }
        file.write_all(content)?;
        Ok(id)
    }

    fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
        plan_parent(path)?;
        match plan_options().read(true).open(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(PlanEntry::Missing),
            Ok(file) => {
                let meta = file.metadata().ok()?;
                Some(PlanEntry::File {
                    id: plan_identity(&file, &meta)?,
                    empty: meta.len() == 0,
                })
            }
            _ => None,
        }
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn missing_or_regular_file(&self, path: &Path) -> bool {
        match fs::symlink_metadata(path) {
            Ok(entry) => entry.is_file(),
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        }
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    /// The path with every link and junction followed, without the verbatim prefix Windows gives
    /// it, when it is not `path` itself.
    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        let resolved = fs::canonicalize(path).ok()?;
        let text = resolved.to_string_lossy();
        let plain = match text.strip_prefix(r"\\?\UNC\") {
            Some(share) => PathBuf::from(format!(r"\\{share}")),
            None => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text)),
        };
        let same = plain.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
        (!same).then_some(plain)
    }

    fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
        path.to_str()?;
        // Walk up only while entries are absent. A dangling link has its own
        // metadata, so a failed canonicalization never looks like a missing file.
        for ancestor in path.ancestors() {
            let entry = match fs::symlink_metadata(ancestor) {
                Ok(entry) => entry,
                Err(e) if !directory && e.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => return None,
            };
            if (directory || ancestor != path) && !fs::metadata(ancestor).ok()?.is_dir() {
                return None;
            }
            let link = redirected(&entry);
            if link {
                fs::read_link(ancestor).ok()?.to_str()?;
            }
            let target = canonical_path(ancestor)?;
            if direct_path(ancestor, &target, link) {
                return Some(path.to_owned());
            }
            return Some(if path == ancestor {
                target
            } else {
                target.join(path.strip_prefix(ancestor).ok()?)
            });
        }
        None
    }

    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        search::find_files(query, self.search)
    }

    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        search::search(query, self.search)
    }
}

#[cfg(windows)]
mod descendants;

/// A Windows job that holds a command's process tree, so that it can be ended at once: the
/// command joins it before its first instruction runs. By default closing the last handle
/// ends the tree, including when Ryuzi crashes while the command runs.
#[cfg(windows)]
pub(super) mod job {
    use std::ffi::c_void;
    use std::mem;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::ptr;

    const CREATE_SUSPENDED: u32 = 0x4;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const TH32CS_SNAPTHREAD: u32 = 0x4;
    const THREAD_SUSPEND_RESUME: u32 = 0x2;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time: i64,
        per_job_user_time: i64,
        flags: u32,
        minimum_working_set: usize,
        maximum_working_set: usize,
        active_processes: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ThreadEntry {
        size: u32,
        usage: u32,
        thread: u32,
        owner: u32,
        base_priority: i32,
        delta_priority: i32,
        flags: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            information: *const c_void,
            length: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn TerminateJobObject(job: *mut c_void, code: u32) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Thread32First(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn Thread32Next(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
        fn OpenThread(access: u32, inherit: i32, thread: u32) -> *mut c_void;
        fn ResumeThread(thread: *mut c_void) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    /// `command`, to be started suspended until [`Job::start`] lets it run, on this process's
    /// console.
    pub fn suspended(command: &mut Command) -> &mut Command {
        command.creation_flags(CREATE_SUSPENDED)
    }

    /// `command` as [`suspended`] starts it, with a hidden console of its own.
    pub fn suspended_without_window(command: &mut Command) {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
    }

    pub struct Job(*mut c_void);

    // SAFETY: a job handle may be used and closed from any thread.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        /// A new job that ends its processes when it is closed; empty when it cannot be made.
        pub fn new() -> Job {
            Self::open().0
        }

        /// A job as [`Job::new`] makes it, or none when it could not be made or could not be told
        /// to end its processes when it is closed: for a child that must not outlive Ryuzi.
        pub fn strict() -> Option<Job> {
            let (job, closes) = Self::open();
            // A job that is not returned is closed as it is dropped.
            closes.then_some(job)
        }

        /// The job, and whether it ends its processes when it is closed.
        fn open() -> (Job, bool) {
            // SAFETY: null attributes and name ask for an unnamed job with default security.
            let job = Job(unsafe { CreateJobObjectW(ptr::null_mut(), ptr::null()) });
            let closes = !job.0.is_null() && job.set_kill_on_close(true).is_ok();
            (job, closes)
        }

        pub(super) fn set_kill_on_close(&self, kill: bool) -> Result<(), String> {
            if self.0.is_null() {
                return Ok(());
            }
            let mut limits = ExtendedLimits::default();
            if kill {
                limits.basic.flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            }
            // SAFETY: the job is open and `limits` is the documented structure for its class.
            let set = unsafe {
                SetInformationJobObject(
                    self.0,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                    (&raw const limits).cast(),
                    mem::size_of::<ExtendedLimits>() as u32,
                )
            };
            if set == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(())
        }

        /// The job's handle, for ending it from a console handler.
        pub fn handle(&self) -> usize {
            self.0 as usize
        }

        /// Puts the suspended `child` in the job, then lets its threads run.
        pub fn start(&self, child: &Child) -> Result<(), String> {
            self.join(child)?;
            resume(child.id())
        }

        /// Puts `child` in the job, and with it what it starts from then on.
        pub fn join(&self, child: &Child) -> Result<(), String> {
            if !self.0.is_null() {
                // SAFETY: both handles are open: the job's and the child's.
                let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
                if assigned == 0 {
                    return Err(std::io::Error::last_os_error().to_string());
                }
            }
            Ok(())
        }

        /// Ends every process in the job.
        pub fn end(&self) {
            end(self.handle());
        }
    }

    /// Ends every process in the job whose handle is `job`.
    pub fn end(job: usize) {
        if job != 0 {
            super::descendants::end_outside_job(job as *mut c_void);
            // SAFETY: the caller holds the job open; ending an empty job does nothing.
            unsafe { TerminateJobObject(job as *mut c_void, 1) };
        }
    }

    /// Resumes every thread of the suspended process `process`.
    fn resume(process: u32) -> Result<(), String> {
        let failed = || Err(std::io::Error::last_os_error().to_string());
        // SAFETY: a snapshot of the system's threads, closed below.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return failed();
        }
        let mut entry = ThreadEntry {
            size: mem::size_of::<ThreadEntry>() as u32,
            ..ThreadEntry::default()
        };
        let mut resumed = false;
        // SAFETY: the snapshot is open and `entry` carries its size.
        let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while more {
            if entry.owner == process {
                // SAFETY: a thread handle of the child, closed at once.
                let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.thread) };
                if !thread.is_null() {
                    // SAFETY: the thread handle is open.
                    resumed |= unsafe { ResumeThread(thread) } != u32::MAX;
                    unsafe { CloseHandle(thread) };
                }
            }
            // SAFETY: as above.
            more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        // SAFETY: the snapshot was opened above and is closed once.
        unsafe { CloseHandle(snapshot) };
        match resumed {
            true => Ok(()),
            false => Err("its first thread could not be started".to_owned()),
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the handle was opened by CreateJobObjectW and is closed once.
                unsafe { CloseHandle(self.0) };
            }
        }
    }
}

#[cfg(unix)]
pub(super) mod job {
    use std::io::{self, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::Mutex;
    #[cfg(target_os = "macos")]
    use std::thread;
    #[cfg(target_os = "macos")]
    use std::time::{Duration, Instant};

    pub fn suspended(command: &mut Command) -> &mut Command {
        // A separate process group still shares Ryuzi's controlling terminal.
        // An interactive shell such as zsh -ic can take the foreground and
        // leave Ryuzi to receive SIGTTIN on its next read.
        // SAFETY: the child only calls async-signal-safe setsid and reads errno.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            })
        }
    }

    pub fn suspended_without_window(command: &mut Command) {
        suspended(command);
    }

    /// Ends every process of `group`, which a child of Ryuzi leads or led.
    ///
    /// On macOS, a signal to a group misses a process that one of its members starts at that
    /// moment. So the signal is sent again until the group has no process left that takes it, or
    /// for one second. A process that is stuck in the system can end later.
    pub fn end_group(group: libc::pid_t) -> io::Result<()> {
        // SAFETY: a signal to a group touches no memory.
        let signal = || match unsafe { libc::killpg(group, libc::SIGKILL) } {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        };
        signal()?;
        #[cfg(target_os = "macos")]
        {
            let until = Instant::now() + Duration::from_secs(1);
            while signal().is_ok() && Instant::now() < until {
                thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(())
    }

    /// A separate process group lets a stop reach the shell and its pipeline.
    #[derive(Default)]
    pub struct Job {
        group: Mutex<Option<libc::pid_t>>,
    }

    impl Job {
        pub fn new() -> Job {
            Self::default()
        }

        pub fn handle(&self) -> usize {
            super::locked(&self.group).unwrap_or_default() as usize
        }

        pub fn start(&self, child: &Child) -> Result<(), String> {
            let group = libc::pid_t::try_from(child.id()).map_err(|e| e.to_string())?;
            *super::locked(&self.group) = Some(group);
            Ok(())
        }

        pub fn end(&self) {
            let mut active = super::locked(&self.group);
            let Some(group) = *active else {
                return;
            };
            if let Err(error) = end_group(group) {
                if error.raw_os_error() != Some(libc::ESRCH) {
                    // The waiter still owns the child and can retry the stop.
                    let _ = writeln!(io::stderr(), "Could not stop shell group {group}: {error}");
                    return;
                }
            }
            *active = None;
        }
    }

    #[cfg(test)]
    pub mod tests {
        use super::*;
        use crate::adapters::output::profile::tests::Scratch;
        use std::fs;
        use std::path::Path;
        use std::thread;
        use std::time::{Duration, Instant};

        /// A shell command that names its process group in the file `group` and then starts
        /// more than a hundred programs as fast as it can. None of them holds its output open.
        pub const STARTING: &str = "echo $$ > named; mv named group; exec > /dev/null 2>&1; i=0; \
            while [ $i -lt 12 ]; do (j=0; while [ $j -lt 12 ]; do sleep 30 & j=$((j+1)); done; \
            wait) & i=$((i+1)); done; wait";

        /// Waits until [`STARTING`] starts its programs in `folder`, and returns its group.
        pub fn starting(folder: &Path) -> libc::pid_t {
            let until = Instant::now() + Duration::from_secs(30);
            loop {
                if let Ok(group) = fs::read_to_string(folder.join("group")) {
                    thread::sleep(Duration::from_millis(5));
                    return group.trim().parse().unwrap();
                }
                assert!(Instant::now() < until, "the command did not start");
                thread::sleep(Duration::from_millis(1));
            }
        }

        /// Fails when a process of `group` lives on. One that is ended can take a moment to go.
        pub fn assert_ended(group: libc::pid_t) {
            // SAFETY: a signal to a group touches no memory.
            let lives = || unsafe { libc::killpg(group, 0) } == 0;
            let until = Instant::now() + Duration::from_secs(5);
            while lives() {
                if Instant::now() > until {
                    let _ = end_group(group);
                    panic!("a process of the group lives on");
                }
                thread::sleep(Duration::from_millis(1));
            }
        }

        #[test]
        fn a_stop_ends_what_the_shell_starts_at_that_moment() {
            let scratch = Scratch::new("job-starting");
            let mut command = Command::new("/bin/sh");
            command.args(["-c", STARTING]).current_dir(&scratch.0);
            let mut child = suspended(&mut command).spawn().unwrap();
            let job = Job::new();
            job.start(&child).unwrap();
            let group = starting(&scratch.0);
            job.end();
            child.wait().unwrap();
            assert_ended(group);
        }
    }
}

/// Console interrupts while a command runs in print mode. Ctrl+C cancels the command, which the
/// Turn reports as interrupted, and is not left to end Ryuzi itself
/// (fixtures/print/interrupt-during-tool-call.json). Ctrl+Break ends the command's tree and Ryuzi
/// with status 0 and no further record, as the comparator's Ctrl+Break ends a print run
/// (fixtures/print/interrupt-held-stream.json; during a tool call this is not measured).
#[cfg(windows)]
mod interrupt {
    use std::io::Write;
    use std::sync::Mutex;

    use super::job;
    use crate::application::tools::Cancel;

    /// The command a console interrupt cancels now, and its job.
    static CURRENT: Mutex<Option<(Cancel, usize)>> = Mutex::new(None);

    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    extern "system" fn handler(event: u32) -> i32 {
        let Some((cancel, job)) = CURRENT.lock().ok().and_then(|current| current.clone()) else {
            return 0;
        };
        match event {
            CTRL_C_EVENT => {
                cancel.cancel();
                1
            }
            CTRL_BREAK_EVENT => {
                job::end(job);
                super::end_background();
                let _ = std::io::stdout().flush();
                std::process::exit(0);
            }
            _ => 0,
        }
    }

    /// The handler, installed while the guard lives.
    pub struct Guard;

    impl Guard {
        pub fn install(cancel: Cancel, job: &job::Job) -> Guard {
            if let Ok(mut current) = CURRENT.lock() {
                *current = Some((cancel, job.handle()));
            }
            // SAFETY: `handler` is a valid handler for the life of the process.
            unsafe { SetConsoleCtrlHandler(Some(handler), 1) };
            Guard
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            // SAFETY: removes the handler installed above.
            unsafe { SetConsoleCtrlHandler(Some(handler), 0) };
            if let Ok(mut current) = CURRENT.lock() {
                *current = None;
            }
        }
    }
}

#[cfg(not(windows))]
mod interrupt {
    use super::job;
    use crate::application::tools::Cancel;

    pub struct Guard;

    impl Guard {
        pub fn install(_cancel: Cancel, _job: &job::Job) -> Guard {
            Guard
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    /// Work beside the Session holds nothing up and is done in its order. A lock file it takes is
    /// this process's for both, and goes with the effects.
    #[test]
    fn work_beside_the_session_is_not_waited_for_and_shares_its_lock() {
        let scratch = Scratch::new("work-beside");
        let lock = scratch.0.join("any.lock");
        let (answer, held) = mpsc::channel();
        let mut local = Local::new(|_| None, false);
        local.hold_beside = Some(held);
        let (send, done) = mpsc::channel();
        for n in 0..2 {
            let (send, lock) = (send.clone(), lock.clone());
            let work: Work = Box::new(move |effects| {
                send.send((n, effects.hold_lock(&lock))).unwrap();
            });
            assert!(local.beside(work).is_none());
        }
        assert!(!lock.exists());
        answer.send(()).unwrap();
        let wait = Duration::from_secs(10);
        assert_eq!(done.recv_timeout(wait), Ok((0, true)));
        assert_eq!(done.recv_timeout(wait), Ok((1, true)));
        assert!(local.hold_lock(&lock) && lock.exists());
        drop(local);
        assert!(!lock.exists());
    }

    /// Hold a copy of the child's output writer outside its job until the foreground
    /// call answers. The watchdog releases it even if the call never answers in time.
    fn bash_with_open_pipe(
        name: &'static str,
        command: &'static str,
        timeout: Duration,
        interrupt: bool,
    ) -> ShellRun {
        let (retain, writer) = mpsc::channel();
        let (answer, result) = mpsc::channel();
        let worker = thread::spawn(move || {
            let scratch = Scratch::new(name);
            let (mut local, _) = Local::for_task_test(&scratch.0);
            local.retain_pipe = Some(retain);
            let cancel = Cancel::default();
            if interrupt {
                let request = cancel.clone();
                local.after_output = Some((5, Box::new(move |_| request.cancel())));
            }
            let shell = ShellCommand {
                command,
                cwd: &scratch.0,
                timeout,
                interactive: None,
            };
            let _ = answer.send(local.bash(&shell, &cancel));
        });
        let held = writer.recv_timeout(Duration::from_secs(10)).unwrap();
        // The writer is cloned before Bash even starts. Allow for spawn, the
        // command timeout and cleanup while still holding the pipe open.
        let run = result.recv_timeout(Duration::from_secs(20));
        drop(held);
        let run = run.expect("foreground Bash waited for the outside pipe writer");
        worker.join().unwrap();
        run.unwrap()
    }

    #[cfg(windows)]
    fn background_with_open_pipe(name: &'static str, monitor: bool) {
        let scratch = Scratch::new(name);
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (retain, writer) = mpsc::channel();
        local.retain_pipe = Some(retain);
        let shell = ShellCommand {
            command: "printf ready",
            cwd: &scratch.0,
            timeout: Duration::from_secs(10),
            interactive: None,
        };
        let task = if monitor {
            local.start_monitor(&shell, "session", &watch(shell.timeout))
        } else {
            local.start_task(&shell, "session")
        }
        .unwrap();
        let held = writer.recv_timeout(shell.timeout).unwrap();
        let over = local.task_over(&task.id).unwrap();
        let ended = local.ended_task(Some(Duration::from_secs(4)));
        assert!((over.0)());
        drop(held);
        assert_eq!(ended, Some((task.id, 0)));
        assert_eq!(
            fs::read(task.file).unwrap(),
            b"ready\n[exited with code 0]\n"
        );
    }

    #[cfg(windows)]
    #[test]
    fn background_exit_with_open_pipe() {
        background_with_open_pipe("task-open-pipe", false);
    }

    #[cfg(windows)]
    #[test]
    fn monitor_exit_with_open_pipe() {
        background_with_open_pipe("monitor-open-pipe", true);
    }

    /// A moved command's output that says when it is closed.
    #[cfg(windows)]
    struct Flagged(fs::File, Arc<AtomicBool>);

    #[cfg(windows)]
    impl Write for Flagged {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    #[cfg(windows)]
    impl Drop for Flagged {
        fn drop(&mut self) {
            self.1.store(true, Ordering::Release);
        }
    }

    /// Moves `printf ready; sleep 10` to the background in Session `session`, a writer outside
    /// its job holding its pipe and its thread held 50 ms once its end is settled, as on a
    /// loaded machine. Gives the task, whether its output is closed, and the outside writer.
    #[cfg(windows)]
    fn moved_with_held_pipe(local: &mut Local, cwd: &Path) -> (Task, Arc<AtomicBool>, PipeWriter) {
        let (retain, writer) = mpsc::channel();
        local.retain_pipe = Some(retain);
        let closed = Arc::new(AtomicBool::new(false));
        let flag = closed.clone();
        local.move_writer = Some(Box::new(move |_, file| Box::new(Flagged(file, flag))));
        local.after_settled = Some(Box::new(|_| thread::sleep(Duration::from_millis(50))));
        let cancel = Cancel::default();
        let request = cancel.clone();
        local.after_output = Some((
            "ready".len(),
            Box::new(move |_| request.background("call", bash::AfterMove::Continue)),
        ));
        let shell = ShellCommand {
            command: "printf ready; sleep 10",
            cwd,
            timeout: Duration::from_secs(10),
            interactive: Some(("call", "session")),
        };
        let run = local.bash(&shell, &cancel).unwrap();
        let held = writer.recv_timeout(shell.timeout).unwrap();
        (run.moved.expect("moved to the background"), closed, held)
    }

    /// Drop gives the background threads one shared interval, then closes the output any of
    /// them still holds before it removes the files: a thread still draining a pipe that a
    /// writer outside the job keeps open writes nothing once the files are gone (ADR 0019).
    #[cfg(windows)]
    #[test]
    fn drop_closes_the_output_a_draining_thread_still_holds() {
        let scratch = Scratch::new("drop-draining");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (task, closed, held) = moved_with_held_pipe(&mut local, &scratch.0);
        drop(local);
        assert!(closed.load(Ordering::Acquire), "the thread kept its output");
        assert!(!task.file.exists());
        drop(held);
    }

    /// Leaving a Session closes the output a stopped command's thread still holds before the
    /// Session's files are removed, as Drop does.
    #[cfg(windows)]
    #[test]
    fn leaving_closes_the_output_a_draining_thread_still_holds() {
        let scratch = Scratch::new("leave-draining");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (task, closed, held) = moved_with_held_pipe(&mut local, &scratch.0);
        assert!(local.stop_task(&task.id));
        local.remove_task_output("session");
        assert!(closed.load(Ordering::Acquire), "the thread kept its output");
        assert!(!task.file.exists());
        drop(held);
    }

    /// The timeout transfers the live Bash process and its pipe. Release it only after the
    /// move, then check the file from the first byte through the single exit marker.
    #[cfg(windows)]
    #[test]
    fn a_timeout_moves_one_command_with_all_its_output() {
        let scratch = Scratch::new("task-move");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let shell = ShellCommand {
            command: "echo $$ >> runs; echo before-$$; \
                      until test -f continue; do (( SECONDS < 30 )) || exit 1; sleep 0.1; done; \
                      echo after-$$",
            cwd: &scratch.0,
            timeout: Duration::from_secs(2),
            interactive: None,
        };
        let run = local
            .bash_moving(&shell, &Cancel::default(), "session")
            .unwrap();
        let task = run.moved.unwrap();
        assert!(run.timed_out);
        assert_eq!(
            bash::background_timeout(None),
            Duration::from_millis(600_000)
        );
        let starts = scratch.0.join("runs");
        let pid = fs::read_to_string(&starts).unwrap();
        assert_eq!(pid.lines().count(), 1);
        assert_eq!(run.output, format!("before-{pid}"));
        assert_eq!(fs::read_to_string(&task.file).unwrap(), run.output);
        fs::write(scratch.0.join("continue"), "").unwrap();
        assert_eq!(
            local.ended_task(Some(Duration::from_secs(10))),
            Some((task.id, 0))
        );
        assert_eq!(fs::read_to_string(starts).unwrap(), pid);
        assert_eq!(
            fs::read_to_string(task.file).unwrap(),
            format!("before-{pid}after-{pid}\n[exited with code 0]\n")
        );
        assert_eq!(local.ended_task(None), None);
    }

    /// Print mode's background limit stops the command and sends its end, and the file ends
    /// with the stop's mark (the comparator's timeout-stream-json recording: the output file
    /// is `\n[killed]\n`).
    #[cfg(windows)]
    #[test]
    fn a_background_limit_stops_the_command_and_sends_its_end() {
        let scratch = Scratch::new("task-limit");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let shell = ShellCommand {
            command: "sleep 10",
            cwd: &scratch.0,
            timeout: Duration::from_millis(500),
            interactive: None,
        };
        let task = local.start_task(&shell, "session").unwrap();
        let ended = local.ended_task(Some(Duration::from_secs(5)));
        assert_eq!(ended, Some((task.id, bash::BACKGROUND_TIMEOUT)));
        assert_eq!(fs::read(task.file).unwrap(), b"\n[killed]\n");
    }

    #[cfg(windows)]
    #[test]
    fn background_drop_with_open_pipe() {
        for stop in [false, true] {
            let scratch = Scratch::new("task-drop-held");
            let (mut local, _) = Local::for_task_test(&scratch.0);
            let (release, held) = mpsc::channel::<()>();
            let hook = Box::new(move |_| {
                let _ = held.recv_timeout(Duration::from_secs(6));
            });
            let task = settled_task(&mut local, &scratch.0, "sleep 10", hook);
            if stop {
                assert!(local.stop_task(&task.id));
            }
            let (done, result) = mpsc::channel();
            let worker = thread::spawn(move || {
                drop(local);
                let _ = done.send(());
            });
            let dropped = result.recv_timeout(Duration::from_secs(3));
            drop(release);
            worker.join().unwrap();
            dropped.expect("shutdown waited for a stalled worker");
        }
    }

    #[test]
    fn bash_timeout_with_open_pipe() {
        let run = bash_with_open_pipe(
            "bash-timeout-open-pipe",
            "printf ready; sleep 30",
            Duration::from_secs(2),
            false,
        );
        assert_eq!(run.output, "ready");
        assert_eq!(run.code, Some(TIMED_OUT));
        assert!(run.timed_out);
        assert!(!run.interrupted);
    }

    #[test]
    fn bash_cancel_with_open_pipe() {
        let run = bash_with_open_pipe(
            "bash-cancel-open-pipe",
            "printf ready; sleep 30",
            Duration::from_secs(30),
            true,
        );
        assert_eq!(run.output, "ready");
        assert_eq!(run.code, None);
        assert!(run.interrupted);
        assert!(!run.timed_out);
    }

    #[test]
    fn bash_exit_with_open_pipe() {
        let run = bash_with_open_pipe(
            "bash-exit-open-pipe",
            "printf ready",
            Duration::from_secs(30),
            false,
        );
        assert_eq!(run.output, "ready");
        assert_eq!(run.code, Some(0));
        assert!(!run.interrupted);
        assert!(!run.timed_out);
    }

    #[cfg(windows)]
    fn bash_job_after_exit(name: &'static str, command: &str) {
        let scratch = Scratch::new(name);
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let shell = ShellCommand {
            command,
            cwd: &scratch.0,
            timeout: Duration::from_secs(10),
            interactive: None,
        };
        let started = Instant::now();
        let run = local.bash(&shell, &Cancel::default()).unwrap();
        let elapsed = started.elapsed();
        let marker = scratch.0.join("late.txt");
        assert_eq!(run.code, Some(0));
        assert_eq!(run.output, "");
        assert!(!marker.exists(), "Bash waited for the job ({elapsed:?})");
        drop(local);
        while fs::read_to_string(&marker).unwrap_or_default().trim() != "late" {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no marker after Bash returned in {elapsed:?} with {:?}",
                run.output
            );
            thread::sleep(POLL);
        }
    }

    #[cfg(windows)]
    #[test]
    fn bash_job_survives_exit_with_redirected_output() {
        bash_job_after_exit(
            "bash-job-redirected",
            "(sleep 3; echo late > late.txt) > job.log 2>&1 &",
        );
    }

    #[cfg(windows)]
    #[test]
    fn bash_job_survives_exit_with_open_pipe() {
        bash_job_after_exit("bash-job-pipe", "(sleep 3; echo late > late.txt) &");
    }

    /// The call sees the normal exit before it reads the command's last output: the
    /// bounded drain after the exit still returns every byte still in the pipe.
    #[test]
    fn bash_exit_keeps_output_still_in_the_pipe() {
        let scratch = Scratch::new("bash-exit-pipe-tail");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        local.after_output = Some((
            1,
            Box::new(|child| {
                let _ = child.wait();
            }),
        ));
        let shell = ShellCommand {
            command: "printf p; sleep 1; head -c 4000 /dev/zero | tr '\\0' e",
            cwd: &scratch.0,
            timeout: Duration::from_secs(30),
            interactive: None,
        };
        let run = local.bash(&shell, &Cancel::default()).unwrap();
        assert_eq!(run.code, Some(0));
        assert_eq!(run.output, format!("p{}", "e".repeat(4000)));
    }

    /// Every file under `folder`.
    fn files(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in fs::read_dir(folder).into_iter().flatten() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => found.extend(files(&path)),
                false => found.push(path),
            }
        }
        found
    }

    /// Prints 20 MB: `e` up to the last bytes, `tail`.
    const LONG: &str = "head -c 19999996 /dev/zero | tr '\\0' e; printf tail";

    fn is_long(text: &[u8]) -> bool {
        let (start, tail) = text.split_at(text.len() - 4);
        text.len() == 20_000_000 && tail == b"tail" && start.iter().all(|b| *b == b'e')
    }

    /// A command that prints 20 MB: no more than the bound of it is held, the rest is in a file,
    /// and that is saved whole and gone once it is discarded.
    #[test]
    fn a_long_output_is_held_up_to_a_bound() {
        let scratch = Scratch::new("bash-long");
        let (mut local, folder) = Local::for_task_test(&scratch.0);
        let shell = ShellCommand {
            command: LONG,
            cwd: &scratch.0,
            timeout: Duration::from_secs(30),
            interactive: None,
        };
        let run = local.bash(&shell, &Cancel::default()).unwrap();
        assert_eq!(run.code, Some(0));
        assert!(
            run.output.len() <= 128 * 1024,
            "{} bytes held",
            run.output.len()
        );
        assert_eq!(run.bytes(), 20_000_000);
        assert_eq!(run.output, "e".repeat(printed::START));
        let long = run.long.unwrap();
        assert_eq!(long.end, "e".repeat(printed::END - 4) + "tail");
        let file = long.file.unwrap();
        assert!(is_long(&fs::read(&file).unwrap()));
        let results = scratch.0.join("results");
        let saved = local.save_output_file(&results, &file).unwrap();
        assert!(is_long(&fs::read(&saved).unwrap()));
        assert_eq!(files(&results), [saved]);
        local.discard_output(&file);
        assert_eq!(files(&folder), [] as [PathBuf; 0]);
        drop(local);
        assert!(!folder.exists());
    }

    /// An interrupted command's output is told nowhere, so its file goes at once.
    #[test]
    fn an_interrupted_commands_long_output_leaves_no_file() {
        let scratch = Scratch::new("bash-long-stop");
        let (mut local, folder) = Local::for_task_test(&scratch.0);
        let cancel = Cancel::default();
        let request = cancel.clone();
        let (seen, spilled) = mpsc::channel();
        let looked = folder.clone();
        local.after_output = Some((
            20_000_000,
            Box::new(move |_| {
                seen.send(files(&looked).len()).unwrap();
                request.cancel();
            }),
        ));
        let command = format!("{LONG}; sleep 20");
        let shell = ShellCommand {
            command: &command,
            cwd: &scratch.0,
            timeout: Duration::from_secs(30),
            interactive: Some(("call", "session")),
        };
        let run = local.bash(&shell, &cancel).unwrap();
        assert!(run.interrupted);
        assert_eq!(spilled.try_recv(), Ok(1));
        assert_eq!(run.long.unwrap().file, None);
        assert_eq!(files(&folder), [] as [PathBuf; 0]);
    }

    /// A command moved after it printed 20 MB, by Ctrl+B or at its timeout: its task's file, the
    /// one its output went to, has every byte, and only the end of it is told.
    #[cfg(windows)]
    #[test]
    fn a_long_output_moves_whole_to_the_background() {
        for at_timeout in [false, true] {
            let scratch = Scratch::new("bash-long-move");
            let (mut local, folder) = Local::for_task_test(&scratch.0);
            let cancel = Cancel::default();
            let go = scratch.0.join("go");
            let command =
                format!("{LONG}; until test -f go; do sleep .05; done; printf ' and after'");
            let run = if at_timeout {
                let shell = ShellCommand {
                    command: &command,
                    cwd: &scratch.0,
                    timeout: Duration::from_secs(15),
                    interactive: None,
                };
                local.bash_moving(&shell, &cancel, "session").unwrap()
            } else {
                let request = cancel.clone();
                local.after_output = Some((
                    20_000_000,
                    Box::new(move |_| request.background("call", bash::AfterMove::Continue)),
                ));
                let shell = ShellCommand {
                    command: &command,
                    cwd: &scratch.0,
                    timeout: Duration::from_secs(120),
                    interactive: Some(("call", "session")),
                };
                local.bash(&shell, &cancel).unwrap()
            };
            let task = run.moved.expect("moved to the background");
            assert_eq!(run.timed_out, at_timeout);
            let told = match at_timeout {
                true => "e".repeat(printed::END - 4) + "tail",
                false => String::new(),
            };
            assert!(run.output == told, "{} bytes told", run.output.len());
            assert_eq!(files(&folder), std::slice::from_ref(&task.file));
            assert!(is_long(&fs::read(&task.file).unwrap()));
            fs::write(go, "").unwrap();
            let ended = local.ended_task(Some(Duration::from_secs(60)));
            assert_eq!(ended, Some((task.id, 0)));
            let all = fs::read(task.file).unwrap();
            let (before, after) = all.split_at(20_000_000);
            assert!(is_long(before));
            assert_eq!(after, b" and after\n[exited with code 0]\n");
        }
    }

    /// A stop may leave the writer to finish on another thread. Wait for its marker and
    /// any end it might send before checking either.
    #[cfg(windows)]
    fn wait_for_writers(local: &Local) {
        for (writer, _) in &local.finishing {
            until(|| writer.is_finished().then_some(()));
        }
    }

    #[cfg(windows)]
    #[test]
    fn task_stop_marker() {
        let scratch = Scratch::new("task-stop");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let mut shell = ShellCommand {
            command: "exit 1",
            cwd: &scratch.0,
            timeout: Duration::from_secs(10),
            interactive: None,
        };
        let finished = local.start_task(&shell, "session").unwrap();
        assert_eq!(
            local.ended_task(Some(shell.timeout)),
            Some((finished.id, 1))
        );
        assert_eq!(
            fs::read(finished.file).unwrap(),
            b"\n[exited with code 1]\n"
        );

        shell.command = "sleep 10";
        let stopped = local.start_task(&shell, "session").unwrap();
        assert!(local.stop_task(&stopped.id));
        wait_for_writers(&local);
        // fixtures/background/shell-no-output-and-stop-120x40.json, pn-tasks expected.files
        assert_eq!(fs::read(stopped.file).unwrap(), b"\n[killed]\n");
    }

    /// Starts `command` in the background, `hook` running on its thread once its end is settled.
    #[cfg(windows)]
    fn settled_task(local: &mut Local, cwd: &Path, command: &str, hook: AfterSettled) -> Task {
        local.after_settled = Some(hook);
        let shell = ShellCommand {
            command,
            cwd,
            timeout: Duration::from_secs(10),
            interactive: None,
        };
        local.start_task(&shell, "session").unwrap()
    }

    /// A stop, the TaskStop's or the panel's, that settles a running command before its own end
    /// does is what ends it: the stop reports it stopped, the file ends with the stop's mark, and
    /// no end is sent, so no completion notification follows.
    #[cfg(windows)]
    #[test]
    fn a_stop_settled_first_stops_the_command_and_sends_no_end() {
        let scratch = Scratch::new("task-stop-first");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (settled, by) = mpsc::channel();
        let hook = Box::new(move |killed: bool| settled.send(killed).unwrap());
        let task = settled_task(&mut local, &scratch.0, "sleep 10", hook);
        let over = local.task_over(&task.id).unwrap();
        assert!(!(over.0)());
        assert!(local.stop_task(&task.id));
        assert!((over.0)());
        wait_for_writers(&local);
        assert_eq!(by.try_recv(), Ok(true));
        assert_eq!(fs::read(&task.file).unwrap(), b"\n[killed]\n");
        assert!(local.tasks.is_empty());
        assert_eq!(local.ended_task(None), None);
        assert!(!local.stop_task(&task.id));
    }

    #[cfg(windows)]
    #[test]
    fn stopping_a_task_does_not_wait_for_a_stalled_writer() {
        let scratch = Scratch::new("task-stop-held");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (release, held) = mpsc::channel();
        let hook = Box::new(move |killed: bool| {
            assert!(killed);
            held.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        let task = settled_task(&mut local, &scratch.0, "sleep 10", hook);
        assert!(local.stop_task(&task.id));
        release.send(()).unwrap();
        local.finishing.pop().unwrap().0.join().unwrap();
        assert_eq!(fs::read(task.file).unwrap(), b"\n[killed]\n");
    }

    /// A command whose own end is settled first, its thread held before it writes that end, is
    /// not stopped: the stop, the TaskStop's or the panel's, reports false and leaves it, and the
    /// end is written and sent as any end is, which its completion notification comes from.
    #[cfg(windows)]
    #[test]
    fn an_end_settled_first_is_not_stopped_and_its_end_is_sent() {
        let scratch = Scratch::new("task-end-first");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let (settled, by) = mpsc::channel();
        let (release, held) = mpsc::channel::<()>();
        let hook = Box::new(move |killed: bool| {
            settled.send(killed).unwrap();
            let _ = held.recv_timeout(Duration::from_secs(10));
        });
        let task = settled_task(&mut local, &scratch.0, "printf last; exit 3", hook);
        assert_eq!(by.recv_timeout(Duration::from_secs(10)), Ok(false));
        assert!(!local.stop_task(&task.id));
        assert_eq!(local.tasks.len(), 1);
        release.send(()).unwrap();
        assert!(!local.stop_task(&task.id));
        assert_eq!(
            local.ended_task(Some(Duration::from_secs(10))),
            Some((task.id.clone(), 3))
        );
        assert_eq!(
            fs::read(&task.file).unwrap(),
            b"last\n[exited with code 3]\n"
        );
        assert!(local.tasks.is_empty());
        assert_eq!(local.ended_task(None), None);
    }

    /// A watch for a monitor started now that runs for `timeout` at most.
    #[cfg(windows)]
    fn watch(timeout: Duration) -> monitor::Shared {
        let watch = monitor::Watch::new(Instant::now(), timeout.as_secs_f64() * 1_000.0);
        Arc::new(Mutex::new(watch))
    }

    /// Waits until `seen` gives something, for 20 s at most.
    #[cfg(windows)]
    fn until<T>(mut seen: impl FnMut() -> Option<T>) -> T {
        let waited = Instant::now();
        loop {
            if let Some(seen) = seen() {
                return seen;
            }
            assert!(waited.elapsed() < Duration::from_secs(60), "waited in vain");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// A watched command's file holds what it wrote to standard output and, each line after
    /// `[stderr] `, to standard error, in the order written, then its end. What it wrote to
    /// standard output alone is told to its watch as it is read: a line is an event, and the
    /// line that waited when the command ended is its end's. The recorded monitor's command
    /// leaves the recorded file (fixtures/background/bg-monitor-print.json, expected.files). A
    /// stop ends a watched command as it ends any background command.
    #[cfg(windows)]
    #[test]
    fn a_watched_commands_output_goes_to_its_file_and_to_its_watch() {
        let scratch = Scratch::new("task-watched");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let mut shell = ShellCommand {
            command: "echo E1 >&2; sleep 0.4; echo O1; sleep 0.4; echo E2 >&2; sleep 0.4; \
                      printf O2; exit 3",
            cwd: &scratch.0,
            timeout: Duration::from_secs(60),
            interactive: None,
        };
        let watched = watch(shell.timeout);
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        assert_eq!(
            local.ended_task(Some(Duration::from_secs(20))),
            Some((task.id.clone(), 3))
        );
        let end = monitor::locked(&watched).end(Instant::now());
        assert_eq!(end.events, ["O1"]);
        assert_eq!((end.body.as_deref(), end.wrote), (Some("O2"), true));
        assert_eq!(
            fs::read_to_string(&task.file).unwrap(),
            "[stderr] E1\nO1\n[stderr] E2\nO2\n[exited with code 3]\n"
        );
        assert!(local.tasks.is_empty());

        shell.command = "for i in 1 2 3; do echo MON_$i; sleep 0.4; done";
        let watched = watch(shell.timeout);
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        assert_eq!(
            local.ended_task(Some(Duration::from_secs(20))),
            Some((task.id.clone(), 0))
        );
        let end = monitor::locked(&watched).end(Instant::now());
        assert_eq!(end.events, ["MON_1", "MON_2", "MON_3"]);
        assert_eq!(end.body, None);
        assert_eq!(
            fs::read_to_string(&task.file).unwrap(),
            "MON_1\nMON_2\nMON_3\n\n[exited with code 0]\n"
        );

        shell.command = "echo S1; sleep 10";
        let watched = watch(shell.timeout);
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        let events = until(|| {
            let mut watch = monitor::locked(&watched);
            assert!(!watch.look(Instant::now()));
            Some(watch.told().0).filter(|events| !events.is_empty())
        });
        assert_eq!(events, ["S1"]);
        assert!(local.stop_task(&task.id));
        wait_for_writers(&local);
        assert_eq!(fs::read(&task.file).unwrap(), b"S1\n\n[killed]\n");
        assert!(local.tasks.is_empty());
        assert_eq!(local.ended_task(None), None);
    }

    /// A watched command is stopped at its watch's timeout by its keeper, while nothing looks
    /// at it, as a request that is out or a call that runs leaves it: two seconds after its
    /// start it is killed, what it would have written and done later never happens, and no end
    /// is sent. The stop that comes afterwards reports the keeper's stop, and the watch then
    /// holds the event and the notice of the expiry.
    #[cfg(windows)]
    #[test]
    fn a_watched_command_is_stopped_at_its_timeout_while_nothing_looks() {
        let scratch = Scratch::new("task-watched-timeout");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let shell = ShellCommand {
            command: "echo EX_1; sleep 12; echo LATE; touch late.txt; sleep 60",
            cwd: &scratch.0,
            timeout: Duration::from_secs(6),
            interactive: None,
        };
        let started = Instant::now();
        let watched = watch(shell.timeout);
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        let killed = until(|| {
            let file = fs::read(&task.file).unwrap_or_default();
            file.ends_with(b"\n[killed]\n").then(|| started.elapsed())
        });
        assert!(killed >= shell.timeout, "{killed:?}");
        assert_eq!(fs::read(&task.file).unwrap(), b"EX_1\n\n[killed]\n");
        assert_eq!(local.ended_task(None), None);
        assert_eq!(local.tasks.len(), 1, "held until the stop is taken up");
        assert!(local.stop_task(&task.id));
        // As the Actions say it: the keeper may not have come to it yet.
        monitor::locked(&watched).stopped(&task.file);
        assert!(local.tasks.is_empty());
        assert!(!local.stop_task(&task.id));
        let (events, last) = monitor::locked(&watched).told();
        assert_eq!(events, ["EX_1"]);
        assert_eq!(
            last.as_deref(),
            Some(
                "[Monitor expired after 6s with 1 event delivered. Re-arm it if you still need \
                 the watch.]"
            )
        );
        // Past the moment the command would have written and made its file.
        thread::sleep(Duration::from_secs(15).saturating_sub(started.elapsed()));
        assert!(!scratch.0.join("late.txt").exists());
        assert_eq!(fs::read(&task.file).unwrap(), b"EX_1\n\n[killed]\n");
    }

    /// What a watched command writes is not held in memory until somebody looks. A flood of
    /// lines on standard output leaves its watch with the few events its budget lets through,
    /// each cut to an event's length, while the file takes all of it; and a long line of
    /// standard error without an end reaches the file in parts while the command still runs,
    /// after a single `[stderr] `, no more than one part of it waiting for the line's end.
    #[cfg(windows)]
    #[test]
    fn a_watched_commands_output_does_not_wait_in_memory() {
        let scratch = Scratch::new("task-watched-flood");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        let mut shell = ShellCommand {
            command: "yes",
            cwd: &scratch.0,
            timeout: Duration::from_secs(60),
            interactive: None,
        };
        let started = Instant::now();
        let watched = watch(shell.timeout);
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        let mut events = Vec::new();
        until(|| {
            let (more, last) = monitor::locked(&watched).told();
            assert_eq!(last, None);
            events.extend(more);
            (events.len() >= 3).then_some(())
        });
        assert!(local.stop_task(&task.id));
        wait_for_writers(&local);
        // Ten events at once, then one every two seconds.
        let most = 11 + started.elapsed().as_secs() as usize / 2;
        assert!(events.len() <= most, "{} of {most}", events.len());
        for event in &events {
            assert!(event.starts_with("y\ny\n") && event.ends_with("\n...(truncated)"));
            assert!(event.len() <= 3_015, "{}", event.len());
        }
        assert!(fs::metadata(&task.file).unwrap().len() > 3_015 * 10);

        shell.command = "head -c 300000 /dev/zero | tr '\\0' e >&2; touch written; sleep 30";
        let watched = watch(shell.timeout);
        // The stop drains what its threads read from the command for a while only: let them
        // read all of it first. Each of them, and the keeper, holds the watch until it ends.
        let held = watched.clone();
        local.after_settled = Some(Box::new(move |_| {
            until(|| (Arc::strong_count(&held) == 2).then_some(()));
        }));
        let task = local.start_monitor(&shell, "session", &watched).unwrap();
        // Four whole parts are in the file while the command runs; the rest of the line, less
        // than a part, waits for the line's end, which here is the stop.
        let parts = 9 + 4 * ERROR_LINE as usize;
        let written = until(|| {
            let file = fs::read(&task.file).unwrap_or_default();
            (file.len() >= parts).then_some(file)
        });
        assert!(written.starts_with(b"[stderr] eee"));
        assert_eq!(written.len(), parts);
        assert!(written[9..].iter().all(|byte| *byte == b'e'));
        until(|| scratch.0.join("written").exists().then_some(()));
        assert!(local.stop_task(&task.id));
        wait_for_writers(&local);
        let whole = fs::read(&task.file).unwrap();
        assert_eq!(whole.len(), 9 + 300_000 + "\n[killed]\n".len());
        assert!(whole[9..300_009].iter().all(|byte| *byte == b'e'));
        assert!(whole.ends_with(b"e\n[killed]\n"));
        assert_eq!(local.ended_task(None), None);
    }

    #[test]
    fn task_workspace_keeps_a_preexisting_empty_folder() {
        let root = Scratch::new("task-preexisting");
        let workspace = root.0.join("workspace");
        fs::create_dir(&workspace).unwrap();
        let owner = background::Owner::default();
        owner.create(&workspace, "session", "task").unwrap();
        owner.remove(Some("session"));
        assert!(!workspace.join("session").exists());
        assert!(workspace.is_dir());
        assert!(fs::read_dir(workspace).unwrap().next().is_none());
    }

    #[test]
    fn task_workspace_removes_a_new_empty_folder() {
        let root = Scratch::new("task-new");
        let workspace = root.0.join("workspace");
        let owner = background::Owner::default();
        owner.create(&workspace, "session", "task").unwrap();
        owner.remove(Some("session"));
        assert!(!workspace.exists());
        assert!(root.0.is_dir());
    }

    #[test]
    fn task_workspace_keeps_an_unregistered_session() {
        let root = Scratch::new("task-other-session");
        let workspace = root.0.join("workspace");
        let owner = background::Owner::default();
        owner.create(&workspace, "session", "task").unwrap();
        fs::create_dir(workspace.join("other")).unwrap();
        owner.remove(Some("session"));
        assert!(!workspace.join("session").exists());
        assert!(workspace.join("other").is_dir());
    }

    #[test]
    fn task_workspace_keeps_an_unregistered_file() {
        let root = Scratch::new("task-other-file");
        let workspace = root.0.join("workspace");
        let owner = background::Owner::default();
        owner.create(&workspace, "session", "task").unwrap();
        let other = workspace.join("other.txt");
        fs::write(&other, "keep").unwrap();
        owner.remove(Some("session"));
        assert!(!workspace.join("session").exists());
        assert_eq!(fs::read_to_string(other).unwrap(), "keep");
    }

    #[test]
    fn task_workspace_waits_for_the_last_session() {
        let root = Scratch::new("task-shared");
        let workspace = root.0.join("workspace");
        let first = background::Owner::default();
        let second = background::Owner::default();
        first.create(&workspace, "first", "task").unwrap();
        let (file, _) = second.create(&workspace, "second", "task").unwrap();
        first.remove(Some("first"));
        assert!(!workspace.join("first").exists());
        assert!(file.is_file());
        second.remove(Some("second"));
        assert!(!workspace.exists());
    }

    struct ShortFile {
        file: fs::File,
        left: usize,
    }

    impl Write for ShortFile {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.left == 0 {
                return Err(io::Error::other("disk full"));
            }
            let count = self.file.write(&bytes[..bytes.len().min(self.left)])?;
            self.left -= count;
            Ok(count)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }

    // Hold the child after its prefix until the live move opens the output file.
    // The writer accepts two bytes, then fails either in the prefix or in the copy.
    fn short_move(local: &mut Local, cwd: &Path, prefix: &str, tail: &str) -> (ShellRun, PathBuf) {
        let cancel = Cancel::default();
        let request = cancel.clone();
        local.after_output = Some((
            prefix.len(),
            Box::new(move |_| request.background("call", bash::AfterMove::Continue)),
        ));
        let (opened, path) = mpsc::channel();
        let release = cwd.join("release");
        local.move_writer = Some(Box::new(move |task, file| {
            opened.send(task.file.clone()).unwrap();
            fs::write(release, "").unwrap();
            Box::new(ShortFile { file, left: 2 })
        }));
        let command = format!("printf {prefix}; until test -f release; do sleep .05; done; {tail}");
        let shell = ShellCommand {
            command: &command,
            cwd,
            timeout: Duration::from_secs(10),
            interactive: Some(("call", "session")),
        };
        let run = local.bash(&shell, &cancel).unwrap();
        (run, path.try_recv().unwrap())
    }

    #[test]
    fn ctrl_b_failed_prefix_removes_only_the_partial_file() {
        let scratch = Scratch::new("move-prefix");
        let (mut local, folder) = Local::for_task_test(&scratch.0);
        let (peer, _) = local.output.create(&folder, "session", "peer").unwrap();
        let (run, file) = short_move(&mut local, &scratch.0, "partial", "printf tail");
        assert!(run.moved.is_none());
        assert_eq!(run.code, Some(0));
        assert_eq!(run.output, "partialtail");
        assert!(!file.exists());
        assert!(peer.exists());
        fs::write(&file, "replacement").unwrap();
        drop(local);
        assert!(!peer.exists());
        assert!(file.exists());
    }

    /// A background sub-agent's output file is created empty where the Session's background
    /// commands write theirs, and leaves with the Session.
    #[test]
    fn agent_output_is_an_empty_file_that_leaves_with_the_session() {
        let scratch = Scratch::new("agent-output");
        let (mut local, folder) = Local::for_task_test(&scratch.0);
        let file = local.agent_output("a1", &scratch.0, "session").unwrap();
        assert_eq!(file, folder.join("session").join("tasks").join("a1.output"));
        assert_eq!(fs::read(&file).unwrap(), b"");
        assert!(local.agent_output("a1", &scratch.0, "session").is_err());
        local.remove_task_output("session");
        assert!(!file.exists());
        assert!(!folder.join("session").exists());
        local.temporary = None;
        assert_eq!(
            local.agent_output("a2", &scratch.0, "session").unwrap_err(),
            "There is no temporary directory for the sub-agent's output file"
        );
    }

    /// The Session owns its registered output file by that exact path, as the comparator compares
    /// it: no other Session, no unregistered sibling and no path that differs only in case.
    #[test]
    fn task_output_is_owned_by_its_session_at_its_exact_path() {
        let scratch = Scratch::new("owns-output");
        let (local, folder) = Local::for_task_test(&scratch.0);
        let (file, _writer) = local.output.create(&folder, "session", "b1").unwrap();
        let sibling = file.with_file_name("b2.output");
        fs::write(&sibling, "").unwrap();
        // On Windows this names the registered file; elsewhere it is a second file.
        let case = file.with_file_name("B1.OUTPUT");
        if !case.exists() {
            fs::write(&case, "").unwrap();
        }
        assert!(local.owns_task_output("session", &file));
        assert!(!local.owns_task_output("other", &file));
        assert!(!local.owns_task_output("session", &sibling));
        assert!(!local.owns_task_output("session", &case));
    }

    #[test]
    fn ctrl_b_write_error_still_drains_the_pipe() {
        let scratch = Scratch::new("move-drain");
        let (mut local, _) = Local::for_task_test(&scratch.0);
        // More than the pipe and bounded queue can hold. A disconnected reader
        // breaks the child's write and changes its exit status.
        let (run, file) = short_move(&mut local, &scratch.0, "p", "head -c 1048576 /dev/zero");
        let task = run.moved.unwrap();
        assert_eq!(task.file, file);
        assert_eq!(
            local.ended_task(Some(Duration::from_secs(10))),
            Some((task.id, 0))
        );
        assert_eq!(fs::read(file).unwrap(), [b'p', 0]);
    }

    #[cfg(windows)]
    #[test]
    fn plan_file_identity_uses_full_id() {
        let root = Scratch::new("plan-id");
        let path = root.0.join("draft.md");
        let mut local = Local::new(|_| None, false);
        let owner = local.write_plan(&path, b"draft", None).unwrap();
        let id = transient::identity(&fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(owner, id);
        assert_eq!(local.read_plan(&path, owner).unwrap(), b"draft");
        let mut different = owner;
        different.1[15] ^= 1;
        assert!(local.read_plan(&path, different).is_none());
        assert!(local.write_plan(&path, b"other", Some(different)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"draft");
    }

    #[test]
    fn plan_writer_handle() {
        let root = Scratch::new("plan-writer");
        let path = root.0.join("draft.md");
        let mut local = Local::new(|_| None, false);
        local.on_plan_open = Some(|path| {
            fs::rename(path, path.with_extension("old")).unwrap();
            fs::write(path, b"replacement").unwrap();
        });
        let owner = local.write_plan(&path, b"draft", None).unwrap();
        assert_eq!(
            local.read_plan(&path.with_extension("old"), owner).unwrap(),
            b"draft"
        );
        assert!(local.read_plan(&path, owner).is_none());
    }

    #[test]
    fn bash_outside_case_only_link() {
        let name = Path::new("note.txt");
        let target = Path::new("Note.txt");
        assert!(!direct_path(name, target, true));
        assert!(!direct_path(name, name, true));
        assert!(direct_path(name, name, false));
    }

    #[test]
    fn bash_outside_missing_suffix_and_invalid_root() {
        let local = Local::new(|_| None, false);
        let root = Scratch::new("outside-suffix");
        let dir = canonical_path(&root.0).unwrap();
        let path = dir.join("missing").join("file");
        assert_eq!(local.bash_path(&path, false), Some(path.clone()));
        assert_eq!(local.bash_path(&path, true), None);
        fs::write(dir.join("file"), b"").unwrap();
        assert_eq!(local.bash_path(&dir.join("file"), true), None);
        assert_eq!(
            local.bash_path(&dir.join("file").join("child"), false),
            None
        );
    }

    #[test]
    fn bash_outside_invalid_unicode() {
        #[cfg(windows)]
        let name = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[0xd800])
        };
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![0xff])
        };
        let local = Local::new(|_| None, false);
        let root = Scratch::new("outside-invalid");
        let path = root.0.join(name);
        assert_eq!(local.bash_path(&path, false), None);
        assert_eq!(local.bash_path(&path, true), None);
    }

    #[test]
    #[cfg(unix)]
    fn bash_outside_broken_link_is_not_a_missing_file() {
        let local = Local::new(|_| None, false);
        let root = Scratch::new("outside-broken");
        let path = root.0.join("link");
        std::os::unix::fs::symlink(root.0.join("gone"), &path).unwrap();
        assert_eq!(local.bash_path(&path, false), None);
        assert_eq!(local.bash_path(&path.join("child"), false), None);
    }

    #[test]
    fn transient_outputs_remove_only_new_empty_directories() {
        let root = Scratch::new("transient-folders");
        let profile = root.0.join("profile");
        let folder = profile.join("projects/key/session/tool-results");
        let mut local = Local::new(|_| None, false);
        local.transient = Some(Transient::new(profile.clone()));
        let saved = local.save_output(&folder, "one").unwrap();
        let mut other = Local::new(|_| None, false);
        other.transient = Some(Transient::new(profile.clone()));
        let second = other.save_output(&folder, "two").unwrap();
        drop(other);
        assert!(saved.exists());
        assert!(!second.exists());
        drop(local);
        assert!(!profile.exists());
    }

    /// The names of a server and its tool are the server's to choose: nothing in them leads out
    /// of the folder of the Session's results.
    #[test]
    fn a_saved_results_name_stays_in_its_folder() {
        let root = Scratch::new("mcp-text");
        let folder = root.0.join("tool-results");
        let mut local = Local::new(|_| None, false);
        let path = local
            .save_mcp_text(&folder, "my.server", "../a\\b", "caf\u{e9}")
            .unwrap();
        assert_eq!(path.parent(), Some(folder.as_path()));
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("mcp-my_server-___a_b-"), "{name}");
        assert!(name.ends_with(".txt"), "{name}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "caf\u{e9}");
    }

    /// Pictures of one result are saved one after the other, many in one millisecond: each gets
    /// a file of its own with its own bytes and the extension of its format.
    #[test]
    fn pictures_saved_in_the_same_millisecond_get_files_of_their_own() {
        let root = Scratch::new("mcp-pictures");
        let folder = root.0.join("tool-results");
        let mut local = Local::new(|_| None, false);
        let saved: Vec<_> = (0..200u8)
            .map(|n| {
                let extension = ["png", "jpg", "gif", "webp"][usize::from(n) % 4];
                let path = local
                    .save_mcp_picture(&folder, "probe", extension, &[n])
                    .unwrap();
                (n, extension, path)
            })
            .collect();
        let names: std::collections::HashSet<_> = saved.iter().map(|(_, _, p)| p).collect();
        assert_eq!(names.len(), saved.len());
        // Saves are not told apart by their millisecond, which two can share, but by the six
        // random characters after it (chunk-bh762e2f.js `If`): they differ between saves.
        let mut suffixes = std::collections::HashSet::new();
        for (n, extension, path) in &saved {
            assert_eq!(fs::read(path).unwrap(), [*n]);
            assert_eq!(path.extension().unwrap(), *extension);
            let name = path.file_stem().unwrap().to_str().unwrap();
            let rest = name.strip_prefix("mcp-probe-blob-").expect(name);
            let (stamp, suffix) = rest.split_once('-').expect(name);
            assert!(
                stamp.len() == 13 && stamp.bytes().all(|b| b.is_ascii_digit()),
                "{name}"
            );
            assert!(
                suffix.len() == 6
                    && suffix
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "{name}"
            );
            suffixes.insert(suffix.to_owned());
        }
        assert!(
            suffixes.len() > 150,
            "{} different suffixes in 200 saves",
            suffixes.len()
        );
    }

    #[test]
    fn transient_output_moved_to_another_folder_survives_exit() {
        let root = Scratch::new("transient-moved");
        let profile = root.0.join("profile");
        let folder = profile.join("projects/key/session/tool-results");
        let mut local = Local::new(|_| None, false);
        local.transient = Some(Transient::new(profile.clone()));
        let saved = local.save_output(&folder, "one").unwrap();
        let kept = root.0.join("kept.txt");
        fs::rename(&saved, &kept).unwrap();
        drop(local);
        assert_eq!(fs::read_to_string(kept).unwrap(), "one");
        assert!(!saved.exists());
        assert!(!profile.exists());
    }

    #[test]
    fn transient_outputs_live_until_drop_and_keep_unowned_entries() {
        let root = Scratch::new("transient-output");
        let profile = root.0.join("profile");
        let folder = profile.join("projects/key/session/tool-results");
        let mut local = Local::new(|_| None, false);
        local.transient = Some(Transient::new(profile.clone()));
        let first = local.save_output(&folder, "one").unwrap();
        let second = local.save_output(&folder, "two").unwrap();
        assert_eq!(fs::read_to_string(&first).unwrap(), "one");
        assert_eq!(fs::read_to_string(&second).unwrap(), "two");
        fs::rename(&first, root.0.join("moved")).unwrap();
        fs::write(&first, "replacement").unwrap();
        drop(local);
        assert_eq!(fs::read_to_string(&first).unwrap(), "replacement");
        assert!(!second.exists());
        fs::remove_file(first).unwrap();
        let mut local = Local::new(|_| None, false);
        local.transient = Some(Transient::new(profile));
        let saved = local.save_output(&folder, "three").unwrap();
        drop(local);
        assert!(!saved.exists());
        assert!(folder.is_dir());
    }

    #[cfg(windows)]
    #[test]
    fn a_named_bash_must_be_an_absolute_existing_shell() {
        let named = |value: &'static str| {
            move |name: &str| (name == "RYUZI_GIT_BASH_PATH").then(|| value.to_owned())
        };
        let missing = find_bash(named(r"Z:\no\such\bash.exe"));
        let unnamed = find_bash(|_| None);
        assert_eq!(missing, unnamed);
        let relative = find_bash(named(r"bash.exe"));
        assert_eq!(relative, unnamed);
    }
}
