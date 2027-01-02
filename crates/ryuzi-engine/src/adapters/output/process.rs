//! What the boot record and the Session journal's lock need to know about this machine: whether
//! a process id still names a running process and when that process started, the host name, the
//! platform name and the time; the local time of day a finished Turn shows; the console's
//! control events, which interrupt print mode's Turn; and this process's memory and CPU time,
//! which the frame timing log samples.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Cargo enables the engine's testing feature for both CLI unit tests and the
// binary driven by integration tests. Only the latter enters the CLI's main.
#[cfg(feature = "testing")]
static CLI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Use the process home and clock when running the terminal program.
pub fn enter_cli() {
    #[cfg(windows)]
    windows::keep_standard_handles_private();
    #[cfg(feature = "testing")]
    CLI.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub(super) fn unit_test() -> bool {
    #[cfg(feature = "testing")]
    return !CLI.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "testing"))]
    cfg!(test)
}

/// The test build appends to the file `WHEEL_READ_LOG` names, when it is set, one line for each
/// wheel report that scrolls the transcript: the nanoseconds from the first one to `read`, the
/// time the shell read it. The wheel's acceleration goes by these times, which a test cannot
/// take from its own side of the console. Any other build does nothing.
pub fn report_wheel_read(read: std::time::Instant) {
    #[cfg(feature = "testing")]
    if let Some(log) = std::env::var_os("WHEEL_READ_LOG") {
        use std::io::Write;
        static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let nanos = read
            .saturating_duration_since(*FIRST.get_or_init(|| read))
            .as_nanos();
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log);
        // A test that misses a line fails on the count.
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{nanos}");
        }
    }
    #[cfg(not(feature = "testing"))]
    let _ = read;
}

/// The test build appends to the file `INTERRUPT_READ_LOG` names, when it is set, one line for
/// each read with a Ctrl+C as the shell takes it up: when it `arrived` at the console and when it
/// was taken up, in Unix milliseconds, and for how many the console and the shell's own reader
/// `held` it back. A test whose Ctrl+C had no effect tells by it whether the shell read the
/// press. Any other build does nothing.
pub fn report_interrupt_read(arrived: std::time::Instant, held: std::time::Duration) {
    #[cfg(feature = "testing")]
    if let Some(log) = std::env::var_os("INTERRUPT_READ_LOG") {
        use std::io::Write;
        let taken = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let arrival = taken.saturating_sub(arrived.elapsed());
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log);
        if let Ok(mut file) = file {
            let (arrival, taken) = (arrival.as_millis(), taken.as_millis());
            let _ = writeln!(file, "{arrival} {taken} {}", held.as_millis());
        }
    }
    #[cfg(not(feature = "testing"))]
    let _ = (arrived, held);
}

/// The test build appends to the file `INPUT_PROGRESS_LOG` names, when it is set,
/// `<pid> read <n> <units>` for each text of `units` UTF-16 units read from the console, and
/// `<pid> done <n> <ms> <idle>` once the shell has handled it, drawn what it did and waits for
/// more: `ms` milliseconds after the first read it says so of, in which the machine's processors
/// were idle for `idle` percent. `n` is the nanoseconds from the first read to this one. By it
/// tools/conpty-capture tells a shell that is still busy with a key from one the key said nothing
/// to, and the terminal tests one that is busy by its own work from one that gets no processor.
/// Any other build does nothing.
pub fn report_input_read(read: std::time::Instant, text: &str) {
    #[cfg(feature = "testing")]
    progress::report("read", read, Some(text.encode_utf16().count()));
    #[cfg(not(feature = "testing"))]
    let _ = (read, text);
}

/// The shell waits for input and has handled what it took from the console at `taken` and before
/// ([`report_input_read`]).
pub fn report_input_done(taken: std::time::Instant) {
    #[cfg(feature = "testing")]
    progress::report("done", taken, None);
    #[cfg(not(feature = "testing"))]
    let _ = taken;
}

/// Another process takes this one's console input from here on, as a Session that is attached does,
/// so that what is read says nothing of this one: `<pid> done <u64::MAX> 0 0`, until the shell
/// waits for input itself again ([`report_input_read`]).
pub fn report_input_lent() {
    #[cfg(feature = "testing")]
    progress::lend();
}

/// The test build takes each text the console sent `INPUT_TAKEN_LATE_MS` milliseconds late, when
/// that is set, as a shell on a busy machine does. Any other build does nothing.
pub fn take_input_late() {
    #[cfg(feature = "testing")]
    if let Some(late) = std::env::var("INPUT_TAKEN_LATE_MS")
        .ok()
        .and_then(|late| late.parse().ok())
    {
        std::thread::sleep(std::time::Duration::from_millis(late));
    }
}

/// For how many percent of the time from `before` to `now` the machine's processors were idle, each
/// of them for how long they were idle and for how long they ran in all. A time that went
/// back counts as none, as in tools/conpty-capture: a panic here would end the shell under test.
#[cfg(any(test, feature = "testing"))]
fn idle_percent(before: [u64; 2], now: [u64; 2]) -> u64 {
    let [idle, all] = [0, 1].map(|at| now[at].saturating_sub(before[at]));
    idle * 100 / all.max(1)
}

#[cfg(feature = "testing")]
mod progress {
    use super::idle_percent;
    use std::fs::File;
    use std::io::Write;
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;

    struct Log {
        file: File,
        first: Option<Instant>,
        done: Option<Instant>,
        /// The first read not handled yet, and the processors' times at it.
        waiting: Option<(Instant, [u64; 2])>,
        /// Whether another process takes the input.
        lent: bool,
    }

    static LOG: OnceLock<Option<Mutex<Log>>> = OnceLock::new();

    fn log() -> Option<std::sync::MutexGuard<'static, Log>> {
        let log = LOG.get_or_init(|| {
            let path = std::env::var_os("INPUT_PROGRESS_LOG")?;
            let mut options = std::fs::OpenOptions::new();
            let file = options.create(true).append(true).open(path).ok()?;
            Some(Mutex::new(Log {
                file,
                first: None,
                done: None,
                waiting: None,
                lent: false,
            }))
        });
        Some(log.as_ref()?.lock().unwrap())
    }

    pub(super) fn lend() {
        let Some(mut log) = log() else { return };
        (log.lent, log.done, log.waiting) = (true, None, None);
        let line = format!("{} done {} 0 0\n", std::process::id(), u64::MAX);
        let _ = log.file.write_all(line.as_bytes());
    }

    /// For how long the machine's processors were idle, and for how long they ran in all.
    #[cfg(windows)]
    fn processors() -> [u64; 2] {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut times = [zero; 3];
        let [idle, kernel, user] = &mut times;
        // SAFETY: three writable times; the kernel's holds the idle time too.
        unsafe { GetSystemTimes(idle, kernel, user) };
        let [idle, kernel, user] =
            times.map(|time| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime));
        [idle, kernel + user]
    }

    #[cfg(not(windows))]
    fn processors() -> [u64; 2] {
        [0, 0]
    }

    pub(super) fn report(what: &str, at: Instant, units: Option<usize>) {
        let Some(mut log) = log() else { return };
        if what == "read" {
            if log.lent {
                return;
            }
            log.first.get_or_insert(at);
            log.waiting.get_or_insert_with(|| (at, processors()));
        } else if log.first.is_none_or(|first| at < first) || log.done == Some(at) {
            // Nothing was read since the last time.
            return;
        } else {
            log.done = Some(at);
            log.lent = false;
        }
        let first = log.first.unwrap_or(at);
        let nanos = at.saturating_duration_since(first).as_nanos();
        // One write for the line: the shell's reader and its main thread both report.
        let more = match (units, log.waiting) {
            (Some(units), _) => units.to_string(),
            (None, Some((read, before))) => {
                // A read after `at` waits still: from now on, near enough.
                log.waiting = None;
                let idle = idle_percent(before, processors());
                format!("{} {idle}", read.elapsed().as_millis())
            }
            (None, None) => "0 0".into(),
        };
        let line = format!("{} {what} {nanos} {more}\n", std::process::id());
        let _ = log.file.write_all(line.as_bytes());
    }
}

/// Copies a sign-in address, an exported transcript or a mouse selection.
/// The test build writes to the synthetic clipboard `CLIPBOARD_STAND_IN_LOG` names, when it is
/// set, one JSON line per write in the form of tools/clipboard-stand-in's log.
#[cfg(any(windows, target_os = "macos"))]
pub fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    #[cfg(feature = "testing")]
    if let Some(log) = std::env::var_os("CLIPBOARD_STAND_IN_LOG") {
        use std::io::Write;
        let line = serde_json::json!({"args": [], "exit": 0, "answer": "set", "stdin": text});
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)?;
        return writeln!(file, "{line}");
    }
    #[cfg(windows)]
    return clipboard_win::set_clipboard_string(text)
        .map_err(|error| std::io::Error::other(error.to_string()));
    #[cfg(target_os = "macos")]
    copy_with(std::process::Command::new("/usr/bin/pbcopy"), text)
}

/// Send the exact text through stdin so a sign-in URL never appears in process arguments.
#[cfg(target_os = "macos")]
fn copy_with(mut command: std::process::Command, text: &str) -> std::io::Result<()> {
    use std::io::{Error, Write};
    use std::process::Stdio;
    let mut child = command
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let wrote = child.stdin.take().unwrap().write_all(text.as_bytes());
    let status = child.wait()?;
    wrote?;
    if !status.success() {
        return Err(Error::other("Could not copy to the macOS clipboard."));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn copy_to_clipboard(_: &str) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Whether the process `pid` still runs, the one that started at `then` ([`started`]). A process
/// whose start cannot be read counts as that one.
pub fn runs(pid: u32, then: Option<u64>) -> bool {
    if gone(pid) {
        return false;
    }
    match (started(pid), then) {
        (Some(now), Some(then)) => now == then,
        _ => true,
    }
}

/// When the process `pid` names started ([`started`]), to compare with the time of a file. Linux
/// counts a start from the boot, so a clock put forward, as after a pause of a virtual machine,
/// moves the starts of all processes with it: there it is not told.
pub fn started_at(pid: u32) -> Option<SystemTime> {
    // The time from 1601 to the Unix epoch, in the same unit.
    #[cfg(windows)]
    let since = |at: u64| {
        let at = at.checked_sub(116_444_736_000_000_000)?;
        Some(Duration::from_nanos(at * 100))
    };
    #[cfg(target_os = "macos")]
    let since = |at| Some(Duration::from_micros(at));
    #[cfg(not(any(windows, target_os = "macos")))]
    let since = |_| None::<Duration>;
    Some(UNIX_EPOCH + since(started(pid)?)?)
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// Milliseconds since the Unix epoch, the clock that accounts' limits and print mode's wake-ups
/// are judged by. A test of the program moves it on with the file `RYUZI_TEST_CLOCK` names, which
/// holds the seconds to add.
pub fn clock_ms() -> u64 {
    let now = now_ms();
    #[cfg(feature = "testing")]
    if let Some(ahead) = std::env::var_os("RYUZI_TEST_CLOCK")
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|seconds| seconds.trim().parse::<u64>().ok())
    {
        return now + ahead * 1000;
    }
    now
}

/// [`clock_ms`] in seconds.
pub fn unix_now() -> u64 {
    clock_ms() / 1000
}

/// How far the machine's local time is ahead of UTC at the UTC instant `at`, both in
/// milliseconds; 0 where the local time zone cannot be read.
pub fn local_offset_ms(at: i64) -> i64 {
    let seconds = at.div_euclid(1_000);
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SystemTimeToTzSpecificLocalTime(
                zone: *const std::ffi::c_void,
                utc: *const [u16; 8],
                local: *mut [u16; 8],
            ) -> i32;
        }
        let Ok(date) = time::OffsetDateTime::from_unix_timestamp(seconds) else {
            return 0;
        };
        let Ok(year) = u16::try_from(date.year()) else {
            return 0;
        };
        let utc = [
            year,
            u8::from(date.month()).into(),
            0,
            date.day().into(),
            date.hour().into(),
            date.minute().into(),
            date.second().into(),
            0,
        ];
        let mut local = [0; 8];
        // SAFETY: both arrays have SYSTEMTIME's layout; null selects the system time zone.
        if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } == 0 {
            return 0;
        }
        let Some(local) = time::Month::try_from(local[1] as u8)
            .ok()
            .and_then(|month| {
                time::Date::from_calendar_date(i32::from(local[0]), month, local[3] as u8).ok()
            })
            .and_then(|day| {
                day.with_hms(local[4] as u8, local[5] as u8, local[6] as u8)
                    .ok()
            })
        else {
            return 0;
        };
        (local.assume_utc().unix_timestamp() - seconds) * 1_000
    }
    #[cfg(unix)]
    {
        let Some(raw) = libc::time_t::try_from(seconds).ok() else {
            return 0;
        };
        let mut local = std::mem::MaybeUninit::uninit();
        // SAFETY: localtime_r initializes the supplied tm on success.
        if unsafe { libc::localtime_r(&raw, local.as_mut_ptr()) }.is_null() {
            return 0;
        }
        // SAFETY: localtime_r succeeded above.
        let local = unsafe { local.assume_init() };
        local.tm_gmtoff * 1_000
    }
}

/// `ms` since the Unix epoch as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn iso_time(ms: u64) -> String {
    let (days, of_day) = (ms / 86_400_000, ms % 86_400_000);
    // Days to a civil date in the proleptic Gregorian calendar, by 400-year eras of 146097 days
    // that start on 1 March.
    let days = days as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3_600_000,
        of_day / 60_000 % 60,
        of_day / 1000 % 60,
        of_day % 1000
    )
}

/// The platform a boot record names.
pub fn platform() -> &'static str {
    std::env::consts::OS
}

/// This process's resident memory and the CPU time it has used so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    /// The working set, in bytes.
    pub rss: u64,
    /// User-mode CPU time, in microseconds.
    pub user_us: u64,
    /// Kernel-mode CPU time, in microseconds.
    pub system_us: u64,
}

#[cfg(windows)]
pub use windows::{
    end_on_ctrl_c, end_through, gone, host_name, interrupt_on_console_events, local_file_stamp,
    local_time, started, usage,
};

/// Whether a question waits at the terminal.
static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Runs `ask`, a question at the terminal: until it is answered, Ctrl+C ends the process with exit
/// status 130 and does not wait for what `end_through` set
/// (fixtures/extensions/plugin-install-question-120x40.json, case `t-ctrl-c`).
pub fn asking<T>(ask: impl FnOnce() -> T) -> T {
    use std::sync::atomic::Ordering;
    ASKING.store(true, Ordering::Relaxed);
    let answer = ask();
    ASKING.store(false, Ordering::Relaxed);
    answer
}

/// Throws away what was typed at the terminal until now and what is typed during `wait`.
pub fn drop_typed_ahead(wait: std::time::Duration) {
    std::thread::sleep(wait);
    #[cfg(windows)]
    // SAFETY: the process's own handle, which is not closed; one that is no console is refused.
    unsafe {
        use windows_sys::Win32::System::Console::{
            FlushConsoleInputBuffer, GetStdHandle, STD_INPUT_HANDLE,
        };
        FlushConsoleInputBuffer(GetStdHandle(STD_INPUT_HANDLE));
    }
    #[cfg(unix)]
    // SAFETY: takes plain values; a descriptor that is no terminal is refused.
    unsafe {
        libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH);
    }
}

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

    /// Redirecting a child's streams still lets Windows copy other inheritable handles.
    /// Clear the caller's flags before the first spawn. Command duplicates handles when
    /// a child actually needs to inherit a standard stream.
    pub(super) fn keep_standard_handles_private() {
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        use windows_sys::Win32::System::Console::{
            GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        };

        for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: use the process's own handles at startup, without taking ownership.
            unsafe {
                let handle = GetStdHandle(stream);
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut u64,
            exit: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut MemoryCounters,
            size: u32,
        ) -> i32;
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
    /// ends the process at once with exit status 0 and no more output, after ending the
    /// background commands it started and removing their folders (ADR 0019).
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
            CTRL_BREAK_EVENT => {
                crate::adapters::output::tools::end_background();
                crate::adapters::output::plugins::end_session();
                std::process::exit(0)
            }
            _ => 0,
        }
    }

    /// Lets Ctrl+C at a question of the CLI end the process with exit status 130, as the
    /// comparator's does (fixtures/extensions/plugin-prune-question-120x40.json, case `t-ctrl-c`).
    pub fn end_on_ctrl_c() {
        unsafe extern "system" fn end(kind: u32) -> i32 {
            match kind {
                CTRL_C_EVENT => std::process::exit(130),
                _ => 0,
            }
        }
        // SAFETY: the handler is a plain function that lives as long as the process. The first call
        // turns Ctrl+C on, which a process can inherit turned off.
        unsafe {
            SetConsoleCtrlHandler(None, 0);
            SetConsoleCtrlHandler(Some(end), 1);
        }
    }

    /// Lets what ends a console program (Ctrl+C, Ctrl+Break, a closed window) set `interrupt`
    /// instead, so that the command can leave nothing half done before it ends itself. A second one
    /// ends the process as it would without this.
    pub fn end_through(interrupt: Interrupt) {
        unsafe extern "system" fn stop(kind: u32) -> i32 {
            let Some(interrupt) = INTERRUPTED.get().filter(|interrupt| !interrupt.is_set()) else {
                return 0;
            };
            if super::ASKING.load(std::sync::atomic::Ordering::Relaxed) {
                // The question ends with the process.
                match kind {
                    CTRL_C_EVENT => std::process::exit(130),
                    _ => return 0,
                }
            }
            interrupt.set();
            if !matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
                // The process ends when this returns.
                std::thread::sleep(std::time::Duration::from_secs(4));
            }
            1
        }
        if INTERRUPTED.set(interrupt).is_ok() {
            // SAFETY: the handler is a plain function that lives as long as the process. The first
            // call turns Ctrl+C on, which a process can inherit turned off.
            unsafe {
                SetConsoleCtrlHandler(None, 0);
                SetConsoleCtrlHandler(Some(stop), 1);
            }
        }
    }

    /// When the process `pid` names started, in 100-nanosecond intervals since 1601, which tells
    /// a process from a later one given the same id; `None` when it cannot be opened.
    pub fn started(pid: u32) -> Option<u64> {
        // SAFETY: OpenProcess takes plain values and returns a handle or null.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return None;
        }
        let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: `process` is a valid handle opened above; each FILETIME is a u64 valid for
        // writes.
        let read =
            unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
        // SAFETY: the handle was opened above and is closed once.
        unsafe { CloseHandle(process) };
        (read != 0).then_some(creation)
    }

    /// PROCESS_MEMORY_COUNTERS.
    #[repr(C)]
    #[derive(Default)]
    struct MemoryCounters {
        size: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }

    /// This process's working set and CPU times; a value Windows does not give is 0.
    pub fn usage() -> super::Usage {
        // SAFETY: the pseudo handle of the current process needs no closing.
        let process = unsafe { GetCurrentProcess() };
        let mut counters = MemoryCounters {
            size: std::mem::size_of::<MemoryCounters>() as u32,
            ..MemoryCounters::default()
        };
        // SAFETY: `counters` is valid for writes of the size it states.
        let read = unsafe { K32GetProcessMemoryInfo(process, &mut counters, counters.size) };
        let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: each FILETIME is a u64 valid for writes.
        let timed =
            unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
        let (kernel, user) = if timed != 0 { (kernel, user) } else { (0, 0) };
        super::Usage {
            rss: if read != 0 {
                counters.working_set as u64
            } else {
                0
            },
            // FILETIME counts 100-nanosecond intervals.
            user_us: user / 10,
            system_us: kernel / 10,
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

    fn local_system_time() -> [u16; 8] {
        let mut time = [0u16; 8];
        // SAFETY: SYSTEMTIME is eight WORDs, and the array is valid for writes.
        unsafe { GetLocalTime(&mut time) };
        time
    }

    /// The local hour and minute.
    pub fn local_time() -> (u16, u16) {
        let [_, _, _, _, hour, minute, ..] = local_system_time();
        (hour, minute)
    }

    /// The local date and time used in an export's default file name.
    pub fn local_file_stamp() -> String {
        let [year, month, _, day, hour, minute, second, _] = local_system_time();
        format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}")
    }
}

/// Print mode cancels its Turn on Ctrl+C so it can stop commands in their own process groups.
#[cfg(unix)]
pub use end_through as interrupt_on_console_events;

/// Elsewhere the signal ends the process.
#[cfg(not(windows))]
pub fn end_on_ctrl_c() {}

/// Lets the signals that end a program set `interrupt` instead, so that the command can leave
/// nothing half done before it ends itself. A second one ends the process.
#[cfg(unix)]
pub fn end_through(interrupt: crate::application::retry::Interrupt) {
    use signal_hook::{consts, flag};
    use std::sync::{atomic::AtomicBool, atomic::Ordering, Arc};
    let asked = Arc::new(AtomicBool::new(false));
    for signal in [consts::SIGINT, consts::SIGTERM, consts::SIGHUP] {
        // In this order: the first signal finds the flag down and puts it up.
        let _ = flag::register_conditional_shutdown(signal, 130, Arc::clone(&asked));
        let _ = flag::register(signal, Arc::clone(&asked));
    }
    std::thread::spawn(move || {
        while !asked.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if ASKING.load(Ordering::Relaxed) {
            std::process::exit(130);
        }
        interrupt.set();
    });
}

/// A terminated child is gone even before its parent waits. If process information is
/// unavailable, signal zero checks existence without sending a signal. Treat an inaccessible
/// process as alive so another writer cannot take its session lock.
#[cfg(target_os = "macos")]
pub fn gone(pid: u32) -> bool {
    let Ok(pid @ 1..) = libc::pid_t::try_from(pid) else {
        return true;
    };
    if let Some(info) = process_info(pid) {
        return info.pbi_status == libc::SZOMB;
    }
    // SAFETY: pid is positive and signal zero takes no action.
    unsafe {
        libc::kill(pid, 0) == -1
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }
}

/// Start time in microseconds since the Unix epoch. The lock owner uses it to detect PID reuse.
#[cfg(target_os = "macos")]
pub fn started(pid: u32) -> Option<u64> {
    let info = process_info(pid.try_into().ok()?)?;
    Some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

#[cfg(target_os = "macos")]
fn process_info(pid: libc::pid_t) -> Option<libc::proc_bsdinfo> {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // Include zombies so a terminated child is identifiable before its owner waits.
    const INCLUDE_ZOMBIES: u64 = 1;
    // SAFETY: the flavor matches the buffer type and the supplied size is its full capacity.
    let bytes = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            INCLUDE_ZOMBIES,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if bytes != size {
        return None;
    }
    // SAFETY: proc_pidinfo wrote the entire structure.
    Some(unsafe { info.assume_init() })
}

/// Linux keeps the PID of an exited child until its parent collects the status.
/// A process we cannot inspect must still count as alive for session locks.
#[cfg(target_os = "linux")]
pub fn gone(pid: u32) -> bool {
    match std::fs::read(format!("/proc/{pid}/stat")) {
        // The state follows the command name, which can contain ')' and non-UTF-8 bytes.
        Ok(stat) => stat
            .rsplit(|&byte| byte == b')')
            .next()
            .is_some_and(|fields| fields.starts_with(b" Z ")),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn gone(pid: u32) -> bool {
    !std::path::Path::new(&format!("/proc/{pid}")).exists()
}

/// When the process `pid` names started, in clock ticks since boot; `None` when it is not known.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn started(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The fields after the command name, which ends with the last ')'; the start time is the
    // 22nd field, the 20th after it.
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

/// Not measured off Windows yet.
#[cfg(not(windows))]
pub fn usage() -> Usage {
    Usage::default()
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

/// The UTC date and time where the local time zone is not read.
#[cfg(not(windows))]
pub fn local_file_stamp() -> String {
    let iso = iso_time(now_ms());
    format!("{}-{}", &iso[..10], iso[11..19].replace(':', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn clipboard_writer_preserves_the_address_and_checks_the_exit_status() {
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("clipboard-stdin");
        let file = scratch.0.join("expected");
        let address = "https://example.invalid/authorize?state=a%20b&scope=read+write";
        std::fs::write(&file, address).unwrap();
        let compare = || {
            let mut command = std::process::Command::new("/usr/bin/cmp");
            command.arg("-s").arg(&file).arg("-");
            command
        };
        copy_with(compare(), address).unwrap();
        let error = copy_with(compare(), "a different address").unwrap_err();
        assert!(!error.to_string().contains("different address"));
    }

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

    #[cfg(target_os = "linux")]
    #[test]
    fn an_exited_child_is_gone_before_its_parent_collects_the_status() {
        let mut child = std::process::Command::new("/bin/true").spawn().unwrap();
        let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::uninit();
        // SAFETY: info is writable and the PID belongs to this child. WNOWAIT leaves
        // its exit status for Child::wait, just as a closed MCP peer does until drop.
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                child.id(),
                info.as_mut_ptr(),
                libc::WEXITED | libc::WNOWAIT,
            )
        };
        let exited = gone(child.id());
        child.wait().unwrap();
        assert_eq!(result, 0);
        assert!(exited);
    }

    /// Processor times that went back between two reads end no program that a test runs.
    #[test]
    fn processor_times_that_went_back_are_no_idle_time() {
        assert_eq!(idle_percent([100, 200], [125, 300]), 25);
        assert_eq!(idle_percent([100, 200], [99, 300]), 0);
        assert_eq!(idle_percent([100, 200], [99, 199]), 0);
    }

    /// A running process has a start time, the same each time it is read.
    #[test]
    fn a_running_process_keeps_its_start_time() {
        let own = started(std::process::id());
        assert!(own.is_some());
        assert_eq!(started(std::process::id()), own);
    }

    /// The start of a process is told by the clock that files are dated by.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn the_start_of_a_new_process_is_now() {
        let before = SystemTime::now();
        let mut child = std::process::Command::new(if cfg!(windows) { "cmd" } else { "cat" })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let after = SystemTime::now();
        let at = started_at(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        let (at, second) = (at.expect("its start"), Duration::from_secs(1));
        assert!(before - second <= at && at <= after + second, "{at:?}");
    }

    #[test]
    fn iso_times_are_utc_with_milliseconds() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(1_733_616_000_123), "2024-12-08T00:00:00.123Z");
        assert_eq!(
            iso_time(951_782_400_000 + 3_723_004),
            "2000-02-29T01:02:03.004Z"
        );
        assert_eq!(iso_time(4_102_444_799_999), "2099-12-31T23:59:59.999Z");
    }

    #[cfg(windows)]
    #[test]
    fn the_host_has_a_name() {
        assert!(!host_name().is_empty());
    }

    /// The test process has a working set, and its CPU time only grows.
    #[cfg(windows)]
    #[test]
    fn this_process_has_memory_and_cpu_time() {
        let first = usage();
        assert!(first.rss > 0, "{first:?}");
        let spin = std::time::Instant::now();
        while spin.elapsed() < std::time::Duration::from_millis(50) {
            std::hint::black_box(0u64);
        }
        let later = usage();
        assert!(later.user_us + later.system_us > 0, "{later:?}");
        assert!(later.user_us >= first.user_us && later.system_us >= first.system_us);
    }
}
