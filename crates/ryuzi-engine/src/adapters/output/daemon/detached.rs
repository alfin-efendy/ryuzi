//! Start the supervisor outside the Client's console, with handle inheritance disabled.
//! Redirecting Command's standard streams still copies other inheritable handles.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, STILL_ACTIVE};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP,
    DETACHED_PROCESS, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW,
};

pub(super) struct Supervisor(OwnedHandle);

impl Supervisor {
    pub(super) fn start(
        program: &Path,
        cwd: &Path,
        origin: &str,
        spawned_by: &str,
    ) -> io::Result<Self> {
        let program: Vec<_> = program.as_os_str().encode_wide().chain([0]).collect();
        let cwd: Vec<_> = cwd.as_os_str().encode_wide().chain([0]).collect();
        let command = format!(
            "ryuzi daemon run --origin {} --spawned-by {}",
            quote(origin),
            quote(spawned_by)
        );
        let spawn = |flags| {
            let mut line: Vec<_> = command.encode_utf16().chain([0]).collect();
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                ..Default::default()
            };
            let mut info = PROCESS_INFORMATION::default();
            // SAFETY: these buffers are NUL terminated, the command line is writable, and
            // the two structures live through the call. The three standard handles are null.
            let created = unsafe {
                CreateProcessW(
                    program.as_ptr(),
                    line.as_mut_ptr(),
                    ptr::null(),
                    ptr::null(),
                    0,
                    flags,
                    ptr::null(),
                    cwd.as_ptr(),
                    &startup,
                    &mut info,
                )
            };
            if created == 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: success transferred both handles. Keep only the process for the cold wait.
            unsafe {
                CloseHandle(info.hThread);
                Ok(Self(OwnedHandle::from_raw_handle(info.hProcess)))
            }
        };
        let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        match spawn(flags | CREATE_BREAKAWAY_FROM_JOB) {
            Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) => spawn(flags),
            result => result,
        }
    }

    pub(super) fn exit_code(&self) -> io::Result<Option<i32>> {
        let mut code = 0;
        // SAFETY: the process handle is open and code is writable.
        if unsafe { GetExitCodeProcess(self.0.as_raw_handle(), &mut code) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((code != STILL_ACTIVE as u32).then_some(code as i32))
    }
}

/// Quote one Windows argument, doubling backslashes before quotes and the closing delimiter.
fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in value.chars() {
        if c == '"' {
            out.push_str(&"\\".repeat(slashes + 1));
        }
        out.push(c);
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    out.push_str(&"\\".repeat(slashes));
    out.push('"');
    out
}
