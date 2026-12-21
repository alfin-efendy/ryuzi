//! A background Session's process in a pseudo-console of its own (ADR 0089): created without a
//! window, started suspended until the service owns the Session, and ended with the worker that
//! holds it.

use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{STILL_ACTIVE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    ClosePseudoConsole, CreatePseudoConsole, ResizePseudoConsole, COORD, HPCON,
};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
    InitializeProcThreadAttributeList, ResumeThread, UpdateProcThreadAttribute,
    WaitForSingleObject, CREATE_SUSPENDED, EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTF_USESTDHANDLES,
    STARTUPINFOEXW,
};

/// A pseudo-console, closed when dropped.
struct Pseudo(HPCON);

impl Drop for Pseudo {
    fn drop(&mut self) {
        // SAFETY: the pseudo-console was created once and is closed once.
        unsafe { ClosePseudoConsole(self.0) };
    }
}

/// A process thread attribute list holding the pseudo-console and job, deleted when dropped.
struct Attributes(Vec<usize>);

impl Attributes {
    fn new(console: &Pseudo, job: &std::os::windows::io::RawHandle) -> io::Result<Attributes> {
        let mut size = 0;
        // SAFETY: a null list asks only for the size of the two attributes.
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 2, 0, &mut size) };
        let mut list = Attributes(vec![0; size.div_ceil(size_of::<usize>())]);
        // SAFETY: the buffer holds `size` bytes, aligned for a pointer.
        if unsafe { InitializeProcThreadAttributeList(list.raw(), 2, 0, &mut size) } == 0 {
            let error = io::Error::last_os_error();
            list.0.clear();
            return Err(error);
        }
        // SAFETY: the list is initialized; the attribute's value is the pseudo-console handle
        // itself, which outlives the list.
        let updated = unsafe {
            UpdateProcThreadAttribute(
                list.raw(),
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                console.0 as *const c_void,
                size_of::<HPCON>(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if updated == 0 {
            return Err(io::Error::last_os_error());
        }
        // Assign the child at creation. Even a worker killed immediately after CreateProcessW
        // must leave no suspended process outside its kill-on-close job.
        // SAFETY: job points to one handle that lives through deletion of the attribute list.
        if unsafe {
            UpdateProcThreadAttribute(
                list.raw(),
                0,
                PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
                std::ptr::from_ref(job).cast(),
                size_of_val(job),
                ptr::null_mut(),
                ptr::null(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(list)
    }

    fn raw(&mut self) -> *mut c_void {
        self.0.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            // SAFETY: the list was initialized and is deleted once.
            unsafe { DeleteProcThreadAttributeList(self.raw()) };
        }
    }
}

fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: both pointers are writable; the ends are owned at once on success.
    if unsafe { CreatePipe(&mut read, &mut write, ptr::null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreatePipe gave two new handles that nothing else owns.
    unsafe {
        Ok((
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        ))
    }
}

fn size(columns: u16, rows: u16) -> COORD {
    COORD {
        X: columns.min(i16::MAX as u16) as i16,
        Y: rows.min(i16::MAX as u16) as i16,
    }
}

/// One argument as the Windows C runtime splits a command line, quoted only where it must be.
fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return argument.to_owned();
    }
    let mut quoted = String::from("\"");
    let mut slashes = 0;
    for c in argument.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                quoted.push_str(&"\\".repeat(slashes * 2 + 1));
                quoted.push('"');
                slashes = 0;
            }
            c => {
                quoted.push_str(&"\\".repeat(slashes));
                quoted.push(c);
                slashes = 0;
            }
        }
    }
    quoted.push_str(&"\\".repeat(slashes * 2));
    quoted.push('"');
    quoted
}

/// A process attached to a pseudo-console of its own, in a job that ends it and every process
/// it starts when this worker ends.
pub(super) struct Console {
    input: Option<File>,
    pseudo: Option<Pseudo>,
    /// The process's first thread while it waits to be resumed.
    thread: Option<OwnedHandle>,
    process: OwnedHandle,
    job: OwnedHandle,
}

impl Console {
    pub(super) fn pid(&self) -> u32 {
        // SAFETY: the process handle remains open for the lifetime of this console.
        unsafe { windows_sys::Win32::System::Threading::GetProcessId(self.process.as_raw_handle()) }
    }

    /// Starts `program` with `arguments` in a new pseudo-console of `columns` by `rows`, held
    /// before its first instruction until [`Console::resume`]. Returns the console and the read
    /// end of its output, which must be read for as long as the process runs. Every handle and
    /// the pseudo-console are closed again when it cannot start.
    pub(super) fn start(
        program: &Path,
        arguments: &[String],
        columns: u16,
        rows: u16,
    ) -> io::Result<(Console, File)> {
        let (input_read, input_write) = pipe()?;
        #[cfg(test)]
        tests::fail_at("output pipe")?;
        let (output_read, output_write) = pipe()?;
        #[cfg(test)]
        tests::fail_at("pseudo-console")?;
        let mut console = 0;
        // SAFETY: both ends are open; the pseudo-console keeps its own duplicates of them.
        let created = unsafe {
            CreatePseudoConsole(
                size(columns, rows),
                input_read.as_raw_handle(),
                output_write.as_raw_handle(),
                0,
                &mut console,
            )
        };
        if created < 0 {
            return Err(io::Error::other(format!(
                "the pseudo-console was not created (0x{created:08x})"
            )));
        }
        let pseudo = Pseudo(console);
        drop((input_read, output_write));
        let output = File::from(output_read);
        let job = new_job()?;
        let job_handle = job.as_raw_handle();
        let mut attributes = Attributes::new(&pseudo, &job_handle)?;
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Null standard handles: the process takes the pseudo-console's, never the worker's.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = attributes.raw();
        let application: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
        let mut line = quote(&program.to_string_lossy());
        for argument in arguments {
            line.push(' ');
            line.push_str(&quote(argument));
        }
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let mut info = PROCESS_INFORMATION::default();
        // SAFETY: the strings end with NUL, the command line is writable, and the startup
        // structure and its attribute list live through the call. No handle is inherited.
        let started = unsafe {
            CreateProcessW(
                application.as_ptr(),
                line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_SUSPENDED,
                ptr::null(),
                ptr::null(),
                &startup.StartupInfo,
                &mut info,
            )
        };
        let failed = (started == 0).then(io::Error::last_os_error);
        drop(attributes);
        if let Some(error) = failed {
            drop(output);
            return Err(error);
        }
        // SAFETY: success gave both handles to this process.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(info.hProcess),
                OwnedHandle::from_raw_handle(info.hThread),
            )
        };
        #[cfg(feature = "testing")]
        if super::fault("just-created") {
            // Hold at the first opportunity to interrupt the worker after CreateProcessW.
            std::fs::write("created", info.dwProcessId.to_string())?;
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
        let console = Console {
            input: Some(File::from(input_write)),
            pseudo: Some(pseudo),
            thread: Some(thread),
            process,
            job,
        };
        Ok((console, output))
    }

    /// Lets the process run.
    pub(super) fn resume(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        // SAFETY: the thread handle is open and the thread was created suspended.
        if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Writes `bytes` to the console's input, as keys typed into it.
    pub(super) fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        match &mut self.input {
            Some(input) => input.write_all(bytes),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    /// Gives the console `columns` by `rows`.
    pub(super) fn resize(&self, columns: u16, rows: u16) -> io::Result<()> {
        let Some(pseudo) = &self.pseudo else {
            return Err(io::ErrorKind::BrokenPipe.into());
        };
        // SAFETY: the pseudo-console is open.
        let resized = unsafe { ResizePseudoConsole(pseudo.0, size(columns, rows)) };
        if resized < 0 {
            return Err(io::Error::other(format!(
                "the pseudo-console was not resized (0x{resized:08x})"
            )));
        }
        Ok(())
    }

    /// The process's exit status once it has ended.
    pub(super) fn exited(&self) -> Option<u32> {
        let handle = self.process.as_raw_handle();
        // SAFETY: the process handle is open; a zero wait only polls.
        if unsafe { WaitForSingleObject(handle, 0) } != WAIT_OBJECT_0 {
            return None;
        }
        let mut code = STILL_ACTIVE as u32;
        // SAFETY: the handle is open and the code is writable.
        unsafe { GetExitCodeProcess(handle, &mut code) };
        Some(code)
    }
}

impl Drop for Console {
    /// Ends the process and every process it started, then closes the pseudo-console, which then
    /// has no process left to wait for.
    fn drop(&mut self) {
        // SAFETY: the job is open; ending it ends the process and the processes it started.
        unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
        self.input = None;
        self.pseudo = None;
    }
}

/// A job that ends the process and its descendants once its last handle closes, so a Session never
/// outlives its worker.
fn new_job() -> io::Result<OwnedHandle> {
    // SAFETY: no name and default security; the handle is owned at once.
    let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is new and nothing else owns it.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    #[cfg(test)]
    tests::fail_at("job limits")?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the limits structure lives through the call and its size is given.
    let limited = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    } != 0;
    if !limited {
        return Err(io::Error::last_os_error());
    }
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

    thread_local! {
        static FAILURE: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    }

    pub(super) fn fail_at(step: &'static str) -> io::Result<()> {
        if FAILURE.get() == step {
            Err(io::Error::other(step))
        } else {
            Ok(())
        }
    }

    fn handles() -> u32 {
        let mut count = 0;
        // SAFETY: the pseudo handle of this process needs no closing; count is writable.
        unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
        count
    }

    /// Count in a separate test process so unrelated parallel tests cannot hide a single leak.
    #[test]
    fn a_start_that_fails_closes_every_handle_and_the_pseudo_console() {
        use std::os::windows::process::CommandExt;
        const ISOLATED: &str = "RYUZI_TEST_CONSOLE_HANDLES";
        if std::env::var_os(ISOLATED).is_none() {
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .env(ISOLATED, "1")
                .arg("a_start_that_fails_closes_every_handle_and_the_pseudo_console")
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{} {}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
            assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
            return;
        }
        let missing = std::env::temp_dir().join("ryuzi-no-such-program.exe");
        let exe = std::env::current_exe().unwrap();
        for step in [
            "output pipe",
            "pseudo-console",
            "job limits",
            "process creation",
        ] {
            FAILURE.set(step);
            let fail = || {
                let program = if step == "process creation" {
                    &missing
                } else {
                    &exe
                };
                let Err(error) = Console::start(program, &[], 200, 50) else {
                    panic!("start succeeded at {step}");
                };
                if step == "process creation" {
                    assert_eq!(error.kind(), io::ErrorKind::NotFound);
                } else {
                    assert_eq!(error.to_string(), step);
                }
            };
            fail();
            let before = handles();
            for _ in 0..50 {
                fail();
            }
            assert_eq!(handles(), before, "handles after fifty failures at {step}");
        }
    }

    #[test]
    fn an_argument_is_quoted_only_where_it_must_be() {
        assert_eq!(quote("/c"), "/c");
        assert_eq!(quote(""), r#""""#);
        assert_eq!(quote("two words"), r#""two words""#);
        assert_eq!(quote(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote(r"C:\a b\"), r#""C:\a b\\""#);
    }

    /// The process runs only once resumed, at the console's size, and its output is read.
    #[test]
    fn a_resumed_process_writes_to_the_console_output() {
        let cmd = Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
            .join(r"System32\cmd.exe");
        let arguments = [
            "/d".to_owned(),
            "/c".to_owned(),
            "echo ryuzi-console-check".to_owned(),
        ];
        let (mut console, mut output) = Console::start(&cmd, &arguments, 200, 50).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(console.exited(), None, "it ran before it was resumed");
        console.resume().unwrap();
        // The output is read to its end, as the worker reads it, so the console never waits.
        let reader = std::thread::spawn(move || {
            let mut seen = Vec::new();
            let _ = output.read_to_end(&mut seen);
            seen
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        while console.exited().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(console.exited(), Some(0));
        drop(console);
        let seen = reader.join().unwrap();
        assert!(String::from_utf8_lossy(&seen).contains("ryuzi-console-check"));
    }
}
