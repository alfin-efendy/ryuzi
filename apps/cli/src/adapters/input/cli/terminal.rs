//! The terminal that stdout is written to, as far as root help needs to know it.

/// The column count of the console that stdout is attached to: the width of its screen buffer,
/// where console output wraps. `None` when stdout is a pipe, a file or another device.
#[cfg(windows)]
pub fn stdout_columns() -> Option<usize> {
    use std::ffi::c_void;
    use std::io;
    use std::mem::MaybeUninit;
    use std::os::windows::io::AsRawHandle;

    /// `CONSOLE_SCREEN_BUFFER_INFO`: the buffer size, then fields this module does not read.
    #[repr(C)]
    struct ScreenBufferInfo {
        columns: i16,
        _rows: i16,
        _cursor: [i16; 2],
        _attributes: u16,
        _window: [i16; 4],
        _maximum_window: [i16; 2],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleScreenBufferInfo(console: *mut c_void, info: *mut ScreenBufferInfo) -> i32;
    }

    let mut info = MaybeUninit::<ScreenBufferInfo>::uninit();
    // SAFETY: the handle is this process's stdout, and `info` is valid for one structure.
    let ok = unsafe { GetConsoleScreenBufferInfo(io::stdout().as_raw_handle(), info.as_mut_ptr()) };
    if ok == 0 {
        return None;
    }
    // SAFETY: the call succeeded, so it filled the structure.
    let info = unsafe { info.assume_init() };
    usize::try_from(info.columns)
        .ok()
        .filter(|&columns| columns > 0)
}

/// Other platforms are not characterized; help keeps its piped width there.
#[cfg(not(windows))]
pub fn stdout_columns() -> Option<usize> {
    None
}
