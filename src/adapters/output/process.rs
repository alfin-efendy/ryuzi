//! What the boot record needs to know about this machine: whether a process id still names a
//! running process, the host name, the platform name and the time; the local time of day a
//! finished Turn shows; and the console's control events, which interrupt print mode's Turn.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// The platform a boot record names.
pub fn platform() -> &'static str {
    std::env::consts::OS
}

#[cfg(windows)]
pub use windows::{gone, host_name, interrupt_on_console_events, local_time};

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    use crate::application::retry::Interrupt;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const ERROR_INVALID_PARAMETER: u32 = 87;
    const STILL_ACTIVE: u32 = 259;
    const COMPUTER_NAME_DNS_HOSTNAME: i32 = 1;
    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetLastError() -> u32;
        fn GetComputerNameExW(format: i32, buffer: *mut u16, size: *mut u32) -> i32;
        fn GetLocalTime(time: *mut [u16; 8]);
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    /// The Turn a console Ctrl+C interrupts.
    static INTERRUPTED: OnceLock<Interrupt> = OnceLock::new();

    /// Lets the console's control events end print mode's Turn as the comparator's do
    /// (fixtures/print/interrupt-held-stream.json): Ctrl+C interrupts `interrupt`, and Ctrl+Break
    /// ends the process at once with exit status 0 and no more output.
    pub fn interrupt_on_console_events(interrupt: Interrupt) {
        if INTERRUPTED.set(interrupt).is_ok() {
            // SAFETY: the handler is a plain function that lives as long as the process.
            unsafe { SetConsoleCtrlHandler(Some(on_event), 1) };
        }
    }

    unsafe extern "system" fn on_event(kind: u32) -> i32 {
        match kind {
            CTRL_C_EVENT => {
                if let Some(interrupt) = INTERRUPTED.get() {
                    interrupt.set();
                }
                1
            }
            CTRL_BREAK_EVENT => std::process::exit(0),
            _ => 0,
        }
    }

    /// Whether `pid` no longer names a running process. A process this one may not open, such
    /// as another user's, counts as running.
    pub fn gone(pid: u32) -> bool {
        // SAFETY: OpenProcess takes plain values and returns a handle or null.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            // SAFETY: reads this thread's last error, set by the failed call above.
            return unsafe { GetLastError() } == ERROR_INVALID_PARAMETER;
        }
        let mut code = 0;
        // SAFETY: `process` is a valid handle opened above, and `code` is valid for writes.
        let read = unsafe { GetExitCodeProcess(process, &mut code) };
        // SAFETY: the handle was opened above and is closed once.
        unsafe { CloseHandle(process) };
        read != 0 && code != STILL_ACTIVE
    }

    /// The machine's DNS host name.
    pub fn host_name() -> String {
        let mut buffer = [0u16; 256];
        let mut size = buffer.len() as u32;
        // SAFETY: the buffer and its size in characters are valid for the call.
        let ok = unsafe {
            GetComputerNameExW(COMPUTER_NAME_DNS_HOSTNAME, buffer.as_mut_ptr(), &mut size)
        };
        match ok {
            0 => String::new(),
            _ => String::from_utf16_lossy(&buffer[..size as usize]),
        }
    }

    /// The local hour and minute.
    pub fn local_time() -> (u16, u16) {
        let mut time = [0u16; 8];
        // SAFETY: SYSTEMTIME is eight WORDs, and the array is valid for writes.
        unsafe { GetLocalTime(&mut time) };
        (time[4], time[5])
    }
}

/// Console control events are Windows's; elsewhere print mode is not interrupted yet.
#[cfg(not(windows))]
pub fn interrupt_on_console_events(_interrupt: crate::application::retry::Interrupt) {}

#[cfg(not(windows))]
pub fn gone(pid: u32) -> bool {
    !std::path::Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(not(windows))]
pub fn host_name() -> String {
    std::env::var("HOSTNAME").unwrap_or_default()
}

/// The hour and minute in UTC, where the local time zone is not read.
#[cfg(not(windows))]
pub fn local_time() -> (u16, u16) {
    let minutes = now_ms() / 60_000;
    (((minutes / 60) % 24) as u16, (minutes % 60) as u16)
}

/// The local time as h:mm AM/PM.
pub fn clock() -> String {
    let (hour, minute) = local_time();
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{hour}:{minute:02} {half}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_running_and_an_exited_one_is_gone() {
        assert!(!gone(std::process::id()));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(gone(pid));
    }

    #[cfg(windows)]
    #[test]
    fn the_host_has_a_name() {
        assert!(!host_name().is_empty());
    }
}
