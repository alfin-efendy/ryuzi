//! The console the shell runs in: raw key input, the modes the shell sets while it runs, and
//! their restoration. The mode sequences are written as the comparator writes them
//! (fixtures/terminal/first-run-120x40.json); crossterm's own mouse command would use the console
//! API on Windows and set another mouse encoding.

use std::io::{self, Write};
use std::time::Instant;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;

use super::view::{COMMAND, PRODUCT};

/// Bracketed paste, 2031, focus reporting, kitty keyboard flags 5 and modifyOtherKeys 2.
const SHELL_MODES: &str = "\x1b[?2004h\x1b[?2031h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// Everything `SHELL_MODES` set except focus reporting, which the comparator leaves set too.
const RESET_SHELL_MODES: &str = "\x1b[>4m\x1b[<u\x1b[?2031l\x1b[?2004l";
const MOUSE: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
const RESET_MOUSE: &str = "\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l";

/// The keys the shell acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    Esc,
    CtrlC,
}

/// Waits for the next key the shell acts on. `None` once `deadline` has passed.
pub fn next_key(deadline: Option<Instant>) -> io::Result<Option<Key>> {
    loop {
        if let Some(deadline) = deadline {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !event::poll(left)? {
                return Ok(None);
            }
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let pressed = match key.code {
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Esc,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Key::CtrlC,
            _ => continue,
        };
        return Ok(Some(pressed));
    }
}

/// The console while the shell runs. Dropping it restores the console.
pub struct Console {
    alternate: bool,
    restored: bool,
}

impl Console {
    /// Switches to raw input, sets the shell's modes and title, and hides the cursor.
    pub fn open() -> io::Result<Console> {
        #[cfg(windows)]
        crossterm::ansi_support::supports_ansi();
        terminal::enable_raw_mode()?;
        let console = Console {
            alternate: false,
            restored: false,
        };
        write(&format!("\x1b]0;{COMMAND}\x07{SHELL_MODES}\x1b[?25l"))?;
        Ok(console)
    }

    /// Enters the alternate screen, clears it and turns on mouse reporting.
    pub fn enter_alternate(&mut self) -> io::Result<()> {
        self.alternate = true;
        write("\x1b[?1049h\x1b[2J")?;
        write_mouse_modes(MOUSE)?;
        write(&format!("\x1b]0;✳ {PRODUCT}\x07\x1b[?25l"))
    }

    /// Leaves the alternate screen, resets the shell's modes, shows the cursor and clears the
    /// title; then prints `message` from the next row, one line per row. With `spare_row`, one
    /// blank row stays below the cursor, scrolling the screen when the cursor is on its last row.
    pub fn close(mut self, message: &[String], spare_row: bool) -> io::Result<()> {
        self.restore()?;
        let mut text = String::new();
        for line in message {
            text.push_str("\r\n");
            text.push_str(line);
        }
        if !message.is_empty() {
            text.push_str("\r\n");
        }
        if spare_row {
            text.push_str("\n\x1b[A");
        }
        write(&text)
    }

    fn restore(&mut self) -> io::Result<()> {
        if self.restored {
            return Ok(());
        }
        self.restored = true;
        let mut written = Ok(());
        if self.alternate {
            written = write_mouse_modes(RESET_MOUSE).and_then(|()| write("\x1b[?1049l"));
        }
        let reset = format!("\x1b[?25h{RESET_SHELL_MODES}\x1b]0;\x07");
        written = written.and(write(&reset));
        terminal::disable_raw_mode()?;
        written
    }
}

/// Writes mouse mode requests. The Windows console host forwards them to the hosting terminal
/// only while its client reads input as VT sequences, so that mode is on during the write; the
/// shell reads console key records otherwise.
fn write_mouse_modes(text: &str) -> io::Result<()> {
    #[cfg(windows)]
    let _vt_input = vt_input::On::new()?;
    write(text)
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

fn write(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}

#[cfg(windows)]
mod vt_input {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;

    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(console: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(console: *mut c_void, mode: u32) -> i32;
    }

    /// VT input on the console input buffer until dropped.
    pub struct On {
        previous: u32,
    }

    impl On {
        pub fn new() -> io::Result<On> {
            let console = io::stdin().as_raw_handle();
            let mut previous = 0;
            // SAFETY: the handle is this process's stdin, a console, and `previous` is valid.
            if unsafe { GetConsoleMode(console, &mut previous) } == 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: as above; the mode only adds a documented input flag.
            if unsafe { SetConsoleMode(console, previous | ENABLE_VIRTUAL_TERMINAL_INPUT) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(On { previous })
        }
    }

    impl Drop for On {
        fn drop(&mut self) {
            // SAFETY: restores the mode read in `new` on the same handle.
            unsafe { SetConsoleMode(io::stdin().as_raw_handle(), self.previous) };
        }
    }
}
