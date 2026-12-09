//! The effects of Actions on this machine (ADR 0025): the Bash tool runs Git for Windows' bash,
//! found where the comparator finds it, in a job of its own so that an interrupt ends the whole
//! process tree, and the file tools read and write the local filesystem.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::application::tools::{Cancel, Effects, ShellRun};

/// How often a running command is looked at for its end or an interrupt.
const POLL: Duration = Duration::from_millis(10);
/// How long a command that failed waits for a console interrupt that may have ended it.
const INTERRUPT_GRACE: Duration = Duration::from_millis(200);

/// The local machine's shell and files.
pub struct Local {
    bash: Option<PathBuf>,
    /// Whether a console interrupt (Ctrl+C) stops a running command, as in print mode.
    console_interrupts: bool,
}

impl Local {
    /// The machine's effects, with the bash `var` lets it find.
    pub fn new(var: impl Fn(&str) -> Option<String>, console_interrupts: bool) -> Local {
        Local {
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
    fn has_shell(&self) -> bool {
        self.bash.is_some()
    }

    /// Runs `bash -c command` in `cwd` with stdin closed. A console interrupt, when this run
    /// takes them, or `cancel` ends the command's whole process tree at once; so does the
    /// command's own end, so that nothing it started outlives it.
    fn bash(&mut self, command: &str, cwd: &Path, cancel: &Cancel) -> Result<ShellRun, String> {
        let bash = self.bash.as_ref().ok_or("Git Bash was not found")?;
        let _interrupts = self
            .console_interrupts
            .then(|| interrupt::Guard::install(cancel.clone()));
        let mut child = Command::new(bash)
            .arg("-c")
            .arg(command)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Could not run Git Bash: {error}"))?;
        let job = job::Job::holding(&child);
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

    fn read(&mut self, path: &Path) -> io::Result<String> {
        fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn write(&mut self, path: &Path, content: &str) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, content)
    }
}

/// A Windows job that holds a command's process tree, so that it can be ended at once.
#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::ptr;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> *mut c_void;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn TerminateJobObject(job: *mut c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub struct Job(*mut c_void);

    impl Job {
        /// A new job holding `child`; empty when the job cannot be made.
        pub fn holding(child: &Child) -> Job {
            // SAFETY: null attributes and name ask for an unnamed job with default security.
            let job = unsafe { CreateJobObjectW(ptr::null_mut(), ptr::null()) };
            if !job.is_null() {
                // SAFETY: both handles are open: the job just made and the running child's.
                unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) };
            }
            Job(job)
        }

        /// Ends every process in the job.
        pub fn end(&self) {
            if !self.0.is_null() {
                // SAFETY: the job handle is open until drop.
                unsafe { TerminateJobObject(self.0, 1) };
            }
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
    use std::process::Child;

    pub struct Job;

    impl Job {
        pub fn holding(_child: &Child) -> Job {
            Job
        }

        pub fn end(&self) {}
    }
}

/// Console interrupts while a command runs in print mode: Ctrl+C or Ctrl+Break cancels it
/// (fixtures/print/interrupt-during-tool-call.json), and is not left to end Ryuzi itself.
#[cfg(windows)]
mod interrupt {
    use std::sync::Mutex;

    use crate::application::tools::Cancel;

    /// The command a console interrupt cancels now.
    static CURRENT: Mutex<Option<Cancel>> = Mutex::new(None);

    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }

    extern "system" fn handler(event: u32) -> i32 {
        if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            return 0;
        }
        match CURRENT.lock().ok().and_then(|current| current.clone()) {
            Some(cancel) => {
                cancel.cancel();
                1
            }
            None => 0,
        }
    }

    /// The handler, installed while the guard lives.
    pub struct Guard;

    impl Guard {
        pub fn install(cancel: Cancel) -> Guard {
            if let Ok(mut current) = CURRENT.lock() {
                *current = Some(cancel);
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
    use crate::application::tools::Cancel;

    pub struct Guard;

    impl Guard {
        pub fn install(_cancel: Cancel) -> Guard {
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
