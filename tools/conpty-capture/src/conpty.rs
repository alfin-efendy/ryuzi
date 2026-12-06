//! A child process attached to a Windows pseudo console, inside a kill-on-close job.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::io;
use std::path::Path;
use std::ptr;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows_sys::Win32::System::Console::{
    ClosePseudoConsole, CreatePseudoConsole, ResizePseudoConsole, COORD, HPCON,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
    InitializeProcThreadAttributeList, ResumeThread, UpdateProcThreadAttribute,
    WaitForSingleObject, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
    STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

pub struct Handle(HANDLE);

// The handle is owned by exactly one thread at a time.
unsafe impl Send for Handle {}

impl Handle {
    fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 as isize != -1 {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub enum Output {
    Data(Instant, Vec<u8>),
    Closed,
}

pub struct Session {
    console: Option<HPCON>,
    input: Option<Handle>,
    process: Handle,
    job: Handle,
    pub pid: u32,
    reader: Option<JoinHandle<()>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn check(ok: i32, what: &str) -> io::Result<()> {
    if ok == 0 {
        let err = io::Error::last_os_error();
        Err(io::Error::new(err.kind(), format!("{what}: {err}")))
    } else {
        Ok(())
    }
}

/// Quote one argument the way the MSVC runtime splits a command line.
fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

fn environment_block(env: &BTreeMap<String, String>) -> Vec<u16> {
    let mut pairs: Vec<(&String, &String)> = env.iter().collect();
    pairs.sort_by_key(|(k, _)| k.to_uppercase());
    let mut block = Vec::new();
    for (k, v) in pairs {
        block.extend(format!("{k}={v}").encode_utf16());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

impl Session {
    pub fn spawn(
        executable: &str,
        args: &[String],
        cwd: &Path,
        env: &BTreeMap<String, String>,
        columns: u16,
        rows: u16,
    ) -> io::Result<(Session, Receiver<Output>)> {
        unsafe {
            let (mut in_read, mut in_write): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
            let (mut out_read, mut out_write): (HANDLE, HANDLE) =
                (ptr::null_mut(), ptr::null_mut());
            check(
                CreatePipe(&mut in_read, &mut in_write, ptr::null(), 0),
                "CreatePipe(in)",
            )?;
            check(
                CreatePipe(&mut out_read, &mut out_write, ptr::null(), 0),
                "CreatePipe(out)",
            )?;
            let (in_read, in_write) = (Handle(in_read), Handle(in_write));
            let (out_read, out_write) = (Handle(out_read), Handle(out_write));

            let mut console: HPCON = 0;
            let size = COORD {
                X: columns as i16,
                Y: rows as i16,
            };
            let hr = CreatePseudoConsole(size, in_read.raw(), out_write.raw(), 0, &mut console);
            if hr < 0 {
                return Err(io::Error::other(format!("CreatePseudoConsole: 0x{hr:08x}")));
            }
            // The pseudo console holds its own duplicates of these ends.
            drop(in_read);
            drop(out_write);

            let mut list_size = 0usize;
            InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut list_size);
            let mut list = vec![0usize; list_size.div_ceil(std::mem::size_of::<usize>())];
            let list_ptr = list.as_mut_ptr() as *mut c_void;
            check(
                InitializeProcThreadAttributeList(list_ptr, 1, 0, &mut list_size),
                "InitializeProcThreadAttributeList",
            )?;
            check(
                UpdateProcThreadAttribute(
                    list_ptr,
                    0,
                    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                    console as *const c_void,
                    std::mem::size_of::<HPCON>(),
                    ptr::null_mut(),
                    ptr::null(),
                ),
                "UpdateProcThreadAttribute",
            )?;

            let mut startup: STARTUPINFOEXW = std::mem::zeroed();
            startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            // Null standard handles make the child take the pseudo console's handles
            // instead of inheriting redirected handles from this process.
            startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            startup.lpAttributeList = list_ptr;

            let mut command_line = quote(executable);
            for arg in args {
                command_line.push(' ');
                command_line.push_str(&quote(arg));
            }
            let mut command_line = wide(&command_line);
            let env_block = environment_block(env);
            let cwd_w = wide(&cwd.to_string_lossy());
            let mut info: PROCESS_INFORMATION = std::mem::zeroed();
            let created = CreateProcessW(
                ptr::null(),
                command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
                env_block.as_ptr() as *const c_void,
                cwd_w.as_ptr(),
                &startup.StartupInfo,
                &mut info,
            );
            DeleteProcThreadAttributeList(list_ptr);
            if created == 0 {
                let err = io::Error::last_os_error();
                ClosePseudoConsole(console);
                return Err(io::Error::new(err.kind(), format!("CreateProcessW: {err}")));
            }
            let process = Handle(info.hProcess);
            let thread_handle = Handle(info.hThread);

            let job = Handle(CreateJobObjectW(ptr::null(), ptr::null()));
            if job.raw().is_null() {
                let err = io::Error::last_os_error();
                windows_sys::Win32::System::Threading::TerminateProcess(process.raw(), 1);
                ClosePseudoConsole(console);
                return Err(io::Error::new(
                    err.kind(),
                    format!("CreateJobObjectW: {err}"),
                ));
            }
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let job_ok = SetInformationJobObject(
                job.raw(),
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) != 0
                && AssignProcessToJobObject(job.raw(), process.raw()) != 0;
            if !job_ok {
                let err = io::Error::last_os_error();
                windows_sys::Win32::System::Threading::TerminateProcess(process.raw(), 1);
                ClosePseudoConsole(console);
                return Err(io::Error::new(err.kind(), format!("job setup: {err}")));
            }
            ResumeThread(thread_handle.raw());
            drop(thread_handle);

            let (tx, rx) = mpsc::channel();
            let reader = thread::spawn(move || {
                let out_read = out_read;
                let mut buf = vec![0u8; 65536];
                loop {
                    let mut n = 0u32;
                    let ok = ReadFile(
                        out_read.raw(),
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut n,
                        ptr::null_mut(),
                    );
                    if ok == 0 || n == 0 {
                        break;
                    }
                    if tx
                        .send(Output::Data(Instant::now(), buf[..n as usize].to_vec()))
                        .is_err()
                    {
                        break;
                    }
                }
                let _ = tx.send(Output::Closed);
            });

            Ok((
                Session {
                    console: Some(console),
                    input: Some(in_write),
                    process,
                    job,
                    pid: info.dwProcessId,
                    reader: Some(reader),
                },
                rx,
            ))
        }
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let Some(input) = &self.input else {
            return Err(io::Error::other("pseudo console input is closed"));
        };
        let mut done = 0;
        while done < bytes.len() {
            let mut n = 0u32;
            let ok = unsafe {
                WriteFile(
                    input.raw(),
                    bytes[done..].as_ptr(),
                    (bytes.len() - done) as u32,
                    &mut n,
                    ptr::null_mut(),
                )
            };
            check(ok, "WriteFile(input)")?;
            done += n as usize;
        }
        Ok(())
    }

    pub fn resize(&self, columns: u16, rows: u16) -> io::Result<()> {
        let Some(console) = self.console else {
            return Err(io::Error::other("pseudo console is closed"));
        };
        let hr = unsafe {
            ResizePseudoConsole(
                console,
                COORD {
                    X: columns as i16,
                    Y: rows as i16,
                },
            )
        };
        if hr < 0 {
            return Err(io::Error::other(format!("ResizePseudoConsole: 0x{hr:08x}")));
        }
        Ok(())
    }

    /// The exit status once the direct child has exited.
    pub fn exit_code(&self) -> Option<u32> {
        unsafe {
            if WaitForSingleObject(self.process.raw(), 0) != WAIT_OBJECT_0 {
                return None;
            }
            let mut code = 0u32;
            GetExitCodeProcess(self.process.raw(), &mut code);
            Some(code)
        }
    }

    /// Terminate every process in the job (the child and its descendants).
    pub fn terminate(&self, code: u32) {
        unsafe { TerminateJobObject(self.job.raw(), code) };
    }

    /// Close the pseudo console, as a terminal does when its tab closes.
    pub fn close_console(&mut self) {
        self.input = None;
        if let Some(console) = self.console.take() {
            unsafe { ClosePseudoConsole(console) };
        }
    }

    pub fn join_reader(&mut self) {
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.terminate(1);
        self.close_console();
        self.join_reader();
    }
}
