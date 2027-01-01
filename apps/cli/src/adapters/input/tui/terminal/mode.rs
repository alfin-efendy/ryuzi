//! The console input mode, in its Windows and other-platform versions.

#[cfg(not(windows))]
pub(super) use other::{resume_raw, Saved};
#[cfg(windows)]
pub(super) use windows::{resume_raw, Saved};

#[cfg(all(windows, test))]
mod tests;

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;

    /// Window input and virtual-terminal input: no processed input, line input or echo.
    const RAW: u32 = 0x0208;
    /// Processed input, line input and echo.
    const COOKED: u32 = 0x0007;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(console: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(console: *mut c_void, mode: u32) -> i32;
    }

    /// The input mode the shell started with, while the shell has set another.
    pub struct Saved {
        original: u32,
        restored: bool,
    }

    impl Saved {
        #[cfg(test)]
        pub(in super::super) fn restored() -> Self {
            Self {
                original: 0,
                restored: true,
            }
        }

        pub fn raw() -> io::Result<Saved> {
            let mut original = 0;
            // SAFETY: the handle is this process's stdin, and `original` is valid for writes.
            if unsafe { GetConsoleMode(io::stdin().as_raw_handle(), &mut original) } == 0 {
                return Err(io::Error::last_os_error());
            }
            resume_raw()?;
            Ok(Saved {
                original,
                restored: false,
            })
        }

        pub fn cooked(&self) {
            let _ = set(COOKED);
        }

        pub fn restore(&mut self) {
            if !self.restored {
                self.restored = true;
                let _ = set(self.original);
            }
        }
    }

    pub fn resume_raw() -> io::Result<()> {
        set(RAW)
    }

    fn set(mode: u32) -> io::Result<()> {
        // SAFETY: the handle is this process's stdin, a console; the mode is a plain value.
        match unsafe { SetConsoleMode(io::stdin().as_raw_handle(), mode) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }
}

#[cfg(not(windows))]
mod other {
    use std::io;

    pub struct Saved;

    // A background tcsetattr can stop the job with SIGTTOU. On macOS the
    // interrupted call finishes with EINTR once the shell brings us forward.
    pub fn resume_raw() -> io::Result<()> {
        loop {
            match crossterm::terminal::enable_raw_mode() {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
        }
    }

    /// Crossterm remembers its first enable and skips a second one. To disable it first would put
    /// the terminal in line mode for a moment, in which a key can arrive.
    #[cfg(unix)]
    fn set_raw() -> io::Result<()> {
        let mut modes = std::mem::MaybeUninit::uninit();
        // SAFETY: tcgetattr initializes the modes when it succeeds, and cfmakeraw changes them only.
        let modes = unsafe {
            if libc::tcgetattr(libc::STDIN_FILENO, modes.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            libc::cfmakeraw(modes.as_mut_ptr());
            modes.assume_init()
        };
        // SAFETY: tcsetattr reads the modes only.
        while unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &modes) } != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
        Ok(())
    }

    impl Saved {
        pub fn raw() -> io::Result<Saved> {
            resume_raw()?;
            Ok(Saved)
        }

        /// A shell may put the terminal back in line mode while the job is
        /// stopped. Only fg gives it back to us. bg must not change its modes.
        #[cfg(unix)]
        pub fn continued(&self) -> io::Result<bool> {
            // SAFETY: tcgetpgrp only queries stdin's foreground process group.
            let foreground = unsafe { libc::tcgetpgrp(libc::STDIN_FILENO) };
            if foreground == -1 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: getpgrp only queries this process's group.
            if foreground != unsafe { libc::getpgrp() } {
                return Ok(false);
            }
            set_raw()?;
            Ok(true)
        }

        pub fn cooked(&self) {
            let _ = crossterm::terminal::disable_raw_mode();
        }

        pub fn restore(&mut self) {}
    }
}
