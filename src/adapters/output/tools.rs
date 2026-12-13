//! The effects of Actions on this machine (ADR 0025): the Bash tool runs Git for Windows' bash,
//! found where the comparator finds it, in a job of its own so that an interrupt ends the whole
//! process tree, the file tools read and write the local filesystem, and the search tools walk it.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use super::{search, web_fetch::Pages};
use crate::application::tools::search::{FileHits, FileQuery, Found, LineQuery};
use crate::application::tools::web_fetch::{Fetch, Fetched};
use crate::application::tools::{Cancel, Effects, ShellRun};

/// How often a running command is looked at for its end or an interrupt.
const POLL: Duration = Duration::from_millis(10);
/// How long a command that failed waits for a console interrupt that may have ended it.
const INTERRUPT_GRACE: Duration = Duration::from_millis(200);

/// The local machine's shell and files.
pub struct Local {
    bash: Option<PathBuf>,
    pages: Pages,
    /// Whether a console interrupt (Ctrl+C) stops a running command, as in print mode.
    console_interrupts: bool,
}

impl Local {
    /// The machine's effects, with the bash `var` lets it find.
    pub fn new(var: impl Fn(&str) -> Option<String>, console_interrupts: bool) -> Local {
        Local {
            pages: Pages::new(var("SSL_CERT_FILE").map(PathBuf::from)),
            bash: find_bash(var),
            console_interrupts,
        }
    }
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

/// bash on `PATH`, where Git for Windows is not the shell.
#[cfg(not(windows))]
pub fn find_bash(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let path = var("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("bash"))
        .find(|bash| bash.exists())
}

impl Effects for Local {
    fn fetch(&mut self, fetch: &Fetch<'_>, results: Option<&Path>, cancel: &Cancel) -> Fetched {
        self.pages.fetch(fetch, results, cancel)
    }

    fn has_shell(&self) -> bool {
        self.bash.is_some()
    }

    /// Runs `bash -c command` in `cwd` with stdin closed, in a job it joins before it starts, so
    /// that nothing it starts escapes the job. A console interrupt, when this run takes them, or
    /// `cancel` ends the command's whole process tree at once; so does the command's own end, so
    /// that nothing it started outlives it, and so does Ryuzi's own end, as the job is closed.
    fn bash(&mut self, command: &str, cwd: &Path, cancel: &Cancel) -> Result<ShellRun, String> {
        let bash = self.bash.as_ref().ok_or("Git Bash was not found")?;
        let job = job::Job::new();
        let _interrupts = self
            .console_interrupts
            .then(|| interrupt::Guard::install(cancel.clone(), &job));
        let mut child = job::suspended(Command::new(bash).arg("-c").arg(command))
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Could not run Git Bash: {error}"))?;
        if let Err(error) = job.start(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Could not run Git Bash: {error}"));
        }
        let read = |pipe: Option<Box<dyn Read + Send>>| {
            thread::spawn(move || {
                let mut bytes = Vec::new();
                if let Some(mut pipe) = pipe {
                    let _ = pipe.read_to_end(&mut bytes);
                }
                String::from_utf8_lossy(&bytes).into_owned()
            })
        };
        let stdout = read(
            child
                .stdout
                .take()
                .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
        );
        let stderr = read(
            child
                .stderr
                .take()
                .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
        );
        let (code, interrupted) = loop {
            if cancel.is_cancelled() {
                job.end();
                let _ = child.kill();
                let _ = child.wait();
                break (None, true);
            }
            match child.try_wait() {
                // The console's interrupt reaches the command too, which can end before the
                // handler's own thread has run: a failed end waits a moment for it.
                Ok(Some(status)) if status.code() != Some(0) && self.console_interrupts => {
                    let deadline = std::time::Instant::now() + INTERRUPT_GRACE;
                    while !cancel.is_cancelled() && std::time::Instant::now() < deadline {
                        thread::sleep(POLL);
                    }
                    break (status.code(), cancel.is_cancelled());
                }
                Ok(Some(status)) => break (status.code(), cancel.is_cancelled()),
                Ok(None) => thread::sleep(POLL),
                Err(error) => return Err(error.to_string()),
            }
        };
        job.end();
        Ok(ShellRun {
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
            code,
            interrupted,
        })
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, content)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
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

    fn find_files(&mut self, query: &FileQuery) -> Result<Vec<Found>, String> {
        search::find_files(query)
    }

    fn search(&mut self, query: &LineQuery) -> Result<Vec<FileHits>, String> {
        search::search(query)
    }
}

/// A Windows job that holds a command's process tree, so that it can be ended at once: the
/// command joins it before its first instruction runs, and the job ends every process in it when
/// its last handle closes, so a crash of Ryuzi ends the tree too.
#[cfg(windows)]
mod job {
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

    /// `command`, to be started suspended until [`Job::start`] lets it run.
    pub fn suspended(command: &mut Command) -> &mut Command {
        command.creation_flags(CREATE_SUSPENDED)
    }

    pub struct Job(*mut c_void);

    // SAFETY: a job handle may be used and closed from any thread.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        /// A new job that ends its processes when it is closed; empty when it cannot be made.
        pub fn new() -> Job {
            // SAFETY: null attributes and name ask for an unnamed job with default security.
            let job = unsafe { CreateJobObjectW(ptr::null_mut(), ptr::null()) };
            if !job.is_null() {
                let limits = ExtendedLimits {
                    basic: BasicLimits {
                        flags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                        ..BasicLimits::default()
                    },
                    ..ExtendedLimits::default()
                };
                // SAFETY: the job is open and `limits` is the documented structure for its class.
                unsafe {
                    SetInformationJobObject(
                        job,
                        JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                        (&raw const limits).cast(),
                        mem::size_of::<ExtendedLimits>() as u32,
                    )
                };
            }
            Job(job)
        }

        /// The job's handle, for ending it from a console handler.
        pub fn handle(&self) -> usize {
            self.0 as usize
        }

        /// Puts the suspended `child` in the job, then lets its threads run.
        pub fn start(&self, child: &Child) -> Result<(), String> {
            if !self.0.is_null() {
                // SAFETY: both handles are open: the job and the suspended child's.
                let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
                if assigned == 0 {
                    return Err(std::io::Error::last_os_error().to_string());
                }
            }
            resume(child.id())
        }

        /// Ends every process in the job.
        pub fn end(&self) {
            end(self.handle());
        }
    }

    /// Ends every process in the job whose handle is `job`.
    pub fn end(job: usize) {
        if job != 0 {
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

#[cfg(not(windows))]
mod job {
    use std::process::{Child, Command};

    pub fn suspended(command: &mut Command) -> &mut Command {
        command
    }

    pub struct Job;

    impl Job {
        pub fn new() -> Job {
            Job
        }

        pub fn handle(&self) -> usize {
            0
        }

        pub fn start(&self, _child: &Child) -> Result<(), String> {
            Ok(())
        }

        pub fn end(&self) {}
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
