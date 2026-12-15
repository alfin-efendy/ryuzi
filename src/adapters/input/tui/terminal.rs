//! The console the shell runs in: virtual-terminal key input read on a thread of its own, the
//! modes the shell sets while it runs, and their restoration. The mode sequences are written as
//! the comparator writes them (fixtures/terminal/first-run-120x40.json, exit-paths.json); the
//! console input mode follows fixtures/terminal/console-mode-interactive-80x24.json: 0x0208 while
//! the shell runs, then 0x0007, then the mode it started with.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::keys::{Input, Key, Parser, ESCAPE_HOLD};
use super::view::{COMMAND, PRODUCT};

/// Bracketed paste, 2031, focus reporting, kitty keyboard flags 5 and modifyOtherKeys 2.
const SHELL_MODES: &str = "\x1b[?2004h\x1b[?2031h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// The modes written again before a key read long after the previous one.
const RESUMED_MODES: &str = "\x1b[?2004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// Everything `SHELL_MODES` set except focus reporting, which the comparator leaves set too.
const RESET_SHELL_MODES: &str = "\x1b[>4m\x1b[<u\x1b[?2031l\x1b[?2004l";
const MOUSE: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
const RESET_MOUSE: &str = "\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l";
/// A key read longer than this after the previous read is preceded by `RESUMED_MODES`.
const RESUME_AFTER: Duration = Duration::from_secs(5);
const PASTE_IDLE: Duration = Duration::from_secs(1);
/// Leaves one blank row below the cursor, scrolling the screen when the cursor is on its last row.
pub const SPARE_ROW: &str = "\n\x1b[A";

/// What the console reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Input(Input),
    Resize,
}

/// What the reader thread sends.
enum Received {
    Text(u64, String, Read),
    Boundary,
    Resize,
    Wake,
    Closed,
}

struct Read {
    at: Instant,
    partial: bool,
    /// Check for a lone new unit before decoding. A retained prefix can
    /// produce a replacement character ahead of an interrupt.
    lone_interrupt: bool,
}

impl Read {
    fn new(partial: bool, lone_interrupt: bool) -> Self {
        Self {
            at: Instant::now(),
            partial,
            lone_interrupt,
        }
    }
}

/// Count input still at the OS boundary while excluding reads. A batch already
/// read carries its original frame even if decoding or delivery is delayed.
#[derive(Default)]
struct Reader {
    frame: u64,
    pending: usize,
    reset_decoder: bool,
}

impl Reader {
    fn batch(&self, available: usize) -> (u64, usize) {
        if self.pending == 0 {
            (self.frame, available)
        } else {
            (self.frame - 1, available.min(self.pending))
        }
    }

    fn consumed(&mut self, count: usize) {
        self.pending = self.pending.saturating_sub(count);
    }
}

/// The console while the shell runs. Dropping it restores the console.
pub struct Console {
    alternate: bool,
    restored: bool,
    modes: mode::Saved,
    received: Receiver<Received>,
    buffered: VecDeque<Received>,
    following: Option<Received>,
    prompt_deadline: Option<Instant>,
    partial_char: bool,
    wake: Sender<Received>,
    parser: Parser,
    /// When a held ESC becomes the Escape key.
    held: Option<Instant>,
    inputs: VecDeque<Input>,
    reader: Arc<Mutex<Reader>>,
    available: fn() -> io::Result<usize>,
    /// Startup screens discard older reads. A Turn prompt keeps them for the composer.
    discard_before: u64,
    pub(super) input_frame: u64,
    pub(super) frame: u64,
    last_read: Instant,
}

impl Console {
    /// Switches the console input to raw virtual-terminal input, starts reading it, sets the
    /// shell's modes and title, and hides the cursor.
    pub fn open() -> io::Result<Console> {
        #[cfg(windows)]
        crossterm::ansi_support::supports_ansi();
        let modes = mode::Saved::raw()?;
        let (wake, received) = mpsc::channel();
        let reader = Arc::default();
        reader::spawn(wake.clone(), Arc::clone(&reader));
        let console = Console {
            alternate: false,
            restored: false,
            modes,
            received,
            buffered: VecDeque::new(),
            following: None,
            prompt_deadline: None,
            partial_char: false,
            wake,
            parser: Parser::default(),
            held: None,
            inputs: VecDeque::new(),
            reader,
            available: reader::available,
            discard_before: 0,
            input_frame: 0,
            frame: 0,
            last_read: Instant::now(),
        };
        write(&format!("\x1b]0;{COMMAND}\x07{SHELL_MODES}\x1b[?25l"))?;
        Ok(console)
    }

    /// Lets a background operation wake the event loop when its result is ready.
    pub fn waker(&self) -> impl Fn() + Send + 'static {
        let wake = self.wake.clone();
        move || {
            let _ = wake.send(Received::Wake);
        }
    }

    /// Waits for the next key, paste or resize. `None` once `deadline` has passed. A lone ESC is
    /// held for [`ESCAPE_HOLD`] in case it starts a sequence.
    pub fn next(&mut self, deadline: Option<Instant>) -> io::Result<Option<Event>> {
        loop {
            if let Some(input) = self.inputs.pop_front() {
                return Ok(Some(Event::Input(input)));
            }
            let completing = self.prompt_deadline.is_some() && self.buffered.is_empty();
            if completing && self.ready_to_draw() {
                return Ok(None);
            }
            let deadline = if completing {
                deadline.into_iter().chain(self.prompt_deadline).min()
            } else {
                deadline
            };
            let until = self.held.into_iter().chain(deadline).min();
            let received = match (
                self.buffered.pop_front().or_else(|| self.following.take()),
                until,
            ) {
                (Some(batch), _) => Ok(batch),
                (None, Some(until)) => {
                    let left = until.saturating_duration_since(Instant::now());
                    self.received.recv_timeout(left)
                }
                (None, None) => self
                    .received
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            match received {
                Ok(Received::Boundary) => unreachable!("consumed when the question arrived"),
                Ok(Received::Text(frame, mut text, read)) => {
                    let at = read.at;
                    let partial = read.partial;
                    let gap = at.saturating_duration_since(self.last_read);
                    self.last_read = at;
                    // Only a lone interrupt after silence can abandon a paste.
                    // The interrupt itself belongs to this read, even across a frame.
                    if gap >= PASTE_IDLE && self.parser.pasting() && read.lone_interrupt {
                        self.parser = Parser::default();
                        self.partial_char = false;
                        if text.starts_with(char::REPLACEMENT_CHARACTER) {
                            text.remove(0);
                        }
                    }
                    if frame < self.discard_before {
                        self.parser.push(&text);
                        self.parser.discard();
                        continue;
                    }
                    if gap > RESUME_AFTER {
                        self.resume()?;
                    }
                    // A split input belongs to its first read. Keep the rest
                    // of the completing read with its own frame, in order.
                    let crossing =
                        self.input_frame < frame && (self.partial_char || self.parser.incomplete());
                    if !crossing {
                        self.input_frame = frame;
                    }
                    if completing || crossing {
                        let mut used = 0;
                        for c in text.chars() {
                            used += c.len_utf8();
                            let mut bytes = [0; 4];
                            let c = c.encode_utf8(&mut bytes);
                            self.inputs.extend(if crossing {
                                self.parser.push(c)
                            } else {
                                self.parser.push_waiting(c)
                            });
                            if !self.parser.incomplete()
                                || self.prompt_deadline.is_some_and(|d| Instant::now() >= d)
                            {
                                break;
                            }
                        }
                        let split =
                            used < text.len() || (partial && !self.parser.incomplete() && used > 0);
                        self.partial_char = partial && !split;
                        if split {
                            self.following =
                                Some(Received::Text(frame, text.split_off(used), read));
                        }
                    } else {
                        self.partial_char = partial;
                        self.inputs.extend(
                            if self.prompt_deadline.is_some() || self.before_prompt() {
                                self.parser.push_waiting(&text)
                            } else {
                                self.parser.push(&text)
                            },
                        );
                    }
                    self.held =
                        (self.parser.holding() && !self.parser.pasting()).then(|| at + ESCAPE_HOLD);
                    // Let the shell poll for a question even when continuous
                    // paste fragments keep recv_timeout from timing out.
                    if !self.queued() && deadline.is_some_and(|d| Instant::now() >= d) {
                        return Ok(None);
                    }
                }
                Ok(Received::Resize) => return Ok(Some(Event::Resize)),
                Ok(Received::Wake) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {
                    let now = Instant::now();
                    if self.held.is_some_and(|held| now >= held) {
                        self.inputs.extend(self.parser.flush());
                        self.held = self.parser.holding().then(|| now + ESCAPE_HOLD);
                    } else if deadline.is_some_and(|deadline| now >= deadline) {
                        return Ok(None);
                    }
                }
                Ok(Received::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::other("the console input closed"));
                }
            }
        }
    }

    /// All queued inputs share a read, including a split input's first read.
    pub fn before_prompt(&self) -> bool {
        self.input_frame < self.frame
    }

    /// Only input arriving after the first frame may act on this screen.
    pub fn first_frame(&mut self) -> io::Result<()> {
        self.cutoff(self.available)
    }

    fn cutoff(&mut self, available: impl FnOnce() -> io::Result<usize>) -> io::Result<()> {
        self.publish(available, true)?;
        self.discard_before = self.frame;
        self.inputs.clear();
        self.parser.discard();
        self.partial_char = false;
        self.held = None;
        Ok(())
    }

    /// Publish immediately after output, under the same lock as both OS readers.
    /// Unread records stay on the previous side. Only a screen that discards
    /// that input also discards a character split across the boundary.
    fn publish(
        &mut self,
        available: impl FnOnce() -> io::Result<usize>,
        reset_decoder: bool,
    ) -> io::Result<()> {
        let mut reader = self.reader.lock().unwrap();
        reader.pending = available()?;
        reader.reset_decoder |= reset_decoder;
        reader.frame += 1;
        self.frame = reader.frame;
        Ok(())
    }

    /// Whether keys read together with the last one are still waiting, as when text is typed in
    /// one write.
    pub fn queued(&self) -> bool {
        !self.inputs.is_empty()
    }

    pub fn read_complete(&self) -> bool {
        !self.queued() && self.held.is_none()
    }

    pub fn progress_drawn(&mut self) -> io::Result<()> {
        self.publish(self.available, false)
    }

    /// Bound the initial drain at arrival. Only publication after draw transfers focus.
    pub fn draw_prompt(&mut self, draw: impl FnOnce() -> io::Result<()>) -> io::Result<bool> {
        if self.prompt_deadline.is_none() {
            self.prompt_deadline = Some(Instant::now() + ESCAPE_HOLD);
            self.buffered.extend(self.following.take());
            {
                let _reader = self.reader.lock().unwrap();
                self.wake
                    .send(Received::Boundary)
                    .expect("console owns receiver");
            }
            for batch in self.received.try_iter() {
                if matches!(batch, Received::Boundary) {
                    break;
                }
                self.buffered.push_back(batch);
            }
        }
        if !self.buffered.is_empty() || !self.ready_to_draw() {
            return Ok(false);
        }
        self.prompt_deadline = None;
        draw()?;
        self.publish(self.available, false)?;
        Ok(true)
    }

    fn ready_to_draw(&self) -> bool {
        !self.queued()
            && ((!self.partial_char && !self.parser.incomplete())
                || self.prompt_deadline.is_some_and(|d| Instant::now() >= d))
    }

    pub fn cancel_prompt_wait(&mut self) {
        self.prompt_deadline = None;
    }

    /// Whether the next key waiting is a character, typed in the same write as the last key.
    pub fn typing(&self) -> bool {
        matches!(self.inputs.front(), Some(Input::Key(Key::Char(_))))
    }

    /// Writes the shell's modes again, after the terminal may have lost them.
    fn resume(&self) -> io::Result<()> {
        let mouse = if self.alternate { MOUSE } else { "" };
        write(&format!("{RESUMED_MODES}{mouse}"))
    }

    /// Enters the alternate screen, clears it, turns on mouse reporting and sets the title.
    pub fn enter_alternate(&mut self) -> io::Result<()> {
        self.alternate = true;
        write(&format!(
            "\x1b[?1049h\x1b[2J{MOUSE}\x1b]0;✳ {PRODUCT}\x07\x1b[?25l"
        ))
    }

    /// Turns off mouse reporting and returns to the main screen, where the cursor is back where
    /// it was before the alternate screen.
    pub fn leave_alternate(&mut self) -> io::Result<()> {
        self.alternate = false;
        write(&format!("{RESET_MOUSE}\x1b[?1049l"))
    }

    /// Sets the composer's title on the main screen and hides the cursor, which a dropped
    /// ratatui terminal shows.
    pub fn start_inline(&self) -> io::Result<()> {
        write(&format!("\x1b]0;✳ {PRODUCT}\x07\x1b[?25l"))
    }

    /// Restores the terminal's modes, shows the cursor, clears the title and returns the console
    /// input to cooked mode; then prints `message` from the next row, one line per row. With
    /// `spare_row`, one blank row stays below the cursor, scrolling the screen when the cursor
    /// is on its last row. The input mode the shell started with comes back when the console is
    /// dropped.
    pub fn close(&mut self, message: &[String], spare_row: bool) -> io::Result<()> {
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
            text.push_str(SPARE_ROW);
        }
        write(&text)
    }

    fn restore(&mut self) -> io::Result<()> {
        if self.restored {
            return Ok(());
        }
        self.restored = true;
        // The mouse resets are written even when mouse reporting was never set, as the
        // comparator does.
        let mut text = RESET_MOUSE.to_owned();
        if self.alternate {
            text.push_str("\x1b[?1049l");
        }
        text.push_str(&format!("\x1b[?25h{RESET_SHELL_MODES}\x1b]0;\x07"));
        let written = write(&text);
        self.modes.cooked();
        written
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        let _ = self.restore();
        self.modes.restore();
    }
}

pub fn write(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}

/// Names the console after Ryuzi's command, as the comparator names its own before it checks an
/// accepted command line; a launch refused before the shell opens leaves the name
/// (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8). For stdout on a
/// terminal only.
pub fn name_console() {
    #[cfg(windows)]
    crossterm::ansi_support::supports_ansi();
    let _ = write(&format!("\x1b]0;{COMMAND}\x07"));
}

/// The console input mode.
#[cfg(windows)]
mod mode {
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
        pub fn raw() -> io::Result<Saved> {
            let mut original = 0;
            // SAFETY: the handle is this process's stdin, and `original` is valid for writes.
            if unsafe { GetConsoleMode(io::stdin().as_raw_handle(), &mut original) } == 0 {
                return Err(io::Error::last_os_error());
            }
            set(RAW)?;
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

    fn set(mode: u32) -> io::Result<()> {
        // SAFETY: the handle is this process's stdin, a console; the mode is a plain value.
        match unsafe { SetConsoleMode(io::stdin().as_raw_handle(), mode) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::*;
        use crate::adapters::input::tui::{Effect, Shell};

        fn console() -> Console {
            let (wake, received) = mpsc::channel();
            Console {
                alternate: false,
                restored: true,
                modes: mode::Saved {
                    original: 0,
                    restored: true,
                },
                received,
                buffered: VecDeque::new(),
                following: None,
                prompt_deadline: None,
                partial_char: false,
                wake,
                parser: Parser::default(),
                held: None,
                inputs: VecDeque::new(),
                reader: Arc::default(),
                available: || Ok(0),
                discard_before: 0,
                input_frame: 0,
                frame: 0,
                last_read: Instant::now(),
            }
        }

        fn deliver(console: &Console, text: &str) {
            let units: Vec<_> = text.encode_utf16().collect();
            let mut remaining = units.as_slice();
            let mut reader = console.reader.lock().unwrap();
            while !remaining.is_empty() {
                let (frame, count) = reader.batch(remaining.len());
                let mut batch = remaining[..count].to_vec();
                remaining = &remaining[count..];
                reader.consumed(count);
                assert!(reader::send_text(&mut batch, &console.wake, frame, 0));
            }
        }

        #[test]
        fn ctrl_b_escape_order() {
            use crate::adapters::input::tui::{tests::foreground_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            for (keys, moved) in [("\x02\x1b", true), ("\x1b\x02", false)] {
                let scratch = Scratch::new("bash-order");
                let mut boot = Boot::default();
                let mut console = console();
                let (mut shell, folder) = foreground_shell(&mut boot, &scratch.0);
                assert!(shell.conversation.move_drawn());
                console.progress_drawn().unwrap();
                deliver(&console, keys);
                for _ in 0..2 {
                    let Some(Event::Input(input)) = console.next(None).unwrap() else {
                        panic!("expected a key")
                    };
                    shell.tick(Instant::now());
                    shell.console_input(&console, input, Instant::now(), 120, 40);
                }
                shell.wait(|s| !s.conversation.busy());
                let rows = shell.screen().join("\n");
                assert!(rows.contains("Interrupted"), "{keys:?}: {rows}");
                assert_eq!(rows.contains("Ran 1 shell command"), moved);
                assert_eq!(rows.contains("No result recorded for 1 call"), !moved);
                assert!(!rows.contains("Started."));
                assert_eq!(tools::listed(&folder), moved);
                std::fs::write(scratch.0.join("release"), "").unwrap();
                shell.wait(|s| s.can_resume());
                assert_eq!(scratch.0.join("finished").exists(), moved);
                assert_eq!(
                    shell.screen().join("\n").contains("Background command"),
                    moved
                );
            }
        }

        #[test]
        fn ctrl_b_escape_after_exit() {
            interrupt_during_move("\x02\x1b", true);
        }

        #[test]
        fn ctrl_b_escape_ctrl_b() {
            interrupt_during_move("\x02\x1b\x02", false);
        }

        fn interrupt_during_move(keys: &str, exited: bool) {
            use crate::adapters::input::tui::{tests::held_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            let scratch = Scratch::new(if exited { "bash-exited" } else { "bash-live" });
            let mut boot = Boot::default();
            let mut console = console();
            let (mut shell, folder, resume) = held_shell(&mut boot, &scratch.0, exited);
            assert!(shell.conversation.move_drawn());
            console.progress_drawn().unwrap();
            deliver(&console, keys);
            for _ in keys.chars() {
                let Some(Event::Input(input)) = console.next(None).unwrap() else {
                    panic!("expected a key")
                };
                shell.console_input(&console, input, Instant::now(), 120, 40);
            }
            resume.send(()).unwrap();
            shell.wait(|s| !s.conversation.busy());
            let rows = shell.screen().join("\n");
            assert!(rows.contains("Interrupted"), "{rows}");
            assert!(rows.contains("Ran 1 shell command"), "{rows}");
            assert!(!rows.contains("Started."));
            assert_eq!(tools::listed(&folder), !exited);
            if !exited {
                std::fs::write(scratch.0.join("release"), "").unwrap();
                shell.wait(|s| s.can_resume());
                assert!(scratch.0.join("finished").exists());
            }
        }

        #[test]
        fn ctrl_b_needs_a_drawn_hint() {
            use crate::adapters::input::tui::{tests::foreground_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            let scratch = Scratch::new("bash-before-draw");
            let mut boot = Boot::default();
            let mut console = console();
            let (mut shell, folder) = foreground_shell(&mut boot, &scratch.0);
            // The progress threshold has passed, but no frame was published.
            shell.console_input(&console, Input::Key(Key::CtrlB), Instant::now(), 120, 40);
            // A key already read when the hint appears belongs to the older frame too.
            deliver(&console, "\x02");
            assert!(shell.conversation.move_drawn());
            console.progress_drawn().unwrap();
            let Some(Event::Input(input)) = console.next(None).unwrap() else {
                panic!("expected Ctrl+B")
            };
            shell.console_input(&console, input, Instant::now(), 120, 40);
            std::thread::sleep(Duration::from_millis(150));
            std::fs::write(scratch.0.join("release"), "").unwrap();
            shell.wait(|s| s.can_resume());
            assert!(!tools::listed(&folder));
            assert!(scratch.0.join("finished").exists());
        }

        #[test]
        fn plan_digit_at_publication() {
            use crate::adapters::input::tui::{tests::plan_dialog_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = plan_dialog_shell(&mut boot);
            let mut console = console();
            // One unread OS unit at publication, delivered after the frame.
            console.available = || Ok(1);
            shell
                .publish_prompt(|shell| {
                    console
                        .draw_prompt(|| {
                            let (_, frame) = shell.frame(None, 120, 40);
                            super::super::super::view::classic_frame(120, 40, &frame);
                            Ok(())
                        })
                        .map(|drawn| drawn.then_some(console.frame))
                })
                .unwrap();
            deliver(&console, "1");
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "1");
            assert!(shell.conversation.busy());
        }

        #[test]
        fn question_early_enter() {
            use crate::adapters::input::tui::{tests::question_shell, Boot};
            let mut boot = Boot::default();
            let mut console = console();
            deliver(&console, "/permissions");
            let mut shell = question_shell(&mut boot);
            // A separate write already read when the dialog is about to draw.
            deliver(&console, "\r");
            for _ in "/permissions\r".chars() {
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                console.draw_prompt(|| panic!("drew before Enter")).unwrap();
                let Some(Event::Input(input)) = console.next(None).unwrap() else {
                    panic!()
                };
                shell.input(input, Instant::now(), 120, 40);
            }
            assert!(shell.conversation.modal());
            assert!(shell.conversation.busy());
            assert!(!shell.conversation.undrawn_prompt());
            assert!(shell
                .conversation
                .panel_at(120, 40)
                .unwrap()
                .iter()
                .any(|r| r.contains("Permissions")));
            for _ in 0..3 {
                if !shell.conversation.modal() {
                    break;
                }
                shell.input(Input::Key(Key::Esc), Instant::now(), 120, 40);
            }
            shell.conversation.show_waiting_prompt();
            assert!(shell.conversation.undrawn_prompt());
            console
                .draw_prompt(|| {
                    shell.conversation.drawn();
                    Ok(())
                })
                .unwrap();
            assert!(!shell.conversation.undrawn_prompt());
            shell.input(Input::Key(Key::Enter), Instant::now(), 120, 40);
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_split_paste_start() {
            let mut console = console();
            deliver(&console, "\x1b[20");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            assert_eq!(
                console
                    .next(Some(Instant::now() + ESCAPE_HOLD * 2))
                    .unwrap(),
                None
            );
            deliver(&console, "0~1\x1b[201~2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("1".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_idle_prefix() {
            let mut console = console();
            let mut units: Vec<_> = "\x1b[200~a".encode_utf16().collect();
            units.push(0xd83d);
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= Duration::from_secs(1);
            units.push(0xde00);
            units.extend("\x1b[201~1".encode_utf16());
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a😀".into())))
            );
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_paste_idle() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= Duration::from_secs(1);
            deliver(&console, "2");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x032");
            // As in fixtures/authorization/turn-keys-120x40.json (k-early-paste),
            // the digit belongs to the paste. This read restarts the idle interval.
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x03");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("unfinished2\x032\x03".into())))
            );
        }

        fn stalled_paste_interrupt(console: &mut Console) -> Input {
            console.last_read -= PASTE_IDLE;
            deliver(console, "\x031");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(console.parser.pasting());
            console.last_read -= PASTE_IDLE;
            deliver(console, "\x03");
            let Some(Event::Input(input)) = console.next(Some(Instant::now())).unwrap() else {
                panic!("expected an interrupt");
            };
            assert_eq!(input, Input::Key(Key::CtrlC));
            assert!(!console.parser.pasting());
            assert!(!console.before_prompt());
            input
        }

        #[test]
        fn turn_keys_permission_stalled_paste() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            let mut console = console();
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            shell.conversation.drawn();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            let interrupt = stalled_paste_interrupt(&mut console);
            shell.console_input(&console, interrupt, Instant::now(), 120, 40);
            assert!(shell.conversation.modal());
            deliver(&console, "1");
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_picker_stalled_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.first_frame().unwrap();
            stalled_paste_interrupt(&mut console);
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
        }

        #[test]
        fn turn_keys_late_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            deliver(&console, "1\r\x1b[20");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1~2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("before1\r".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        fn take(console: &mut Console, shell: &mut Shell<'_>) -> Vec<Effect> {
            shell.conversation.show_waiting_prompt();
            let Some(Event::Input(input)) = console.next(None).unwrap() else {
                panic!("expected input");
            };
            shell.console_input(console, input, Instant::now(), 120, 40)
        }

        #[test]
        fn turn_keys_boundary_partial_interrupt() {
            let mut console = console();
            let mut units: Vec<_> = "\x1b[200~a".encode_utf16().collect();
            units.push(0xd83d);
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            units.push(3);
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
        }

        #[test]
        fn turn_keys_boundary_literal_interrupt() {
            let mut console = console();
            deliver(&console, "\x1b[200~a\x03b\x1b[201~");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a\x03b".into())))
            );
        }

        #[test]
        fn turn_keys_boundary_idle_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            console.last_read -= PASTE_IDLE * 2;
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1\r\x03\x1b[20");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "1~2");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("before1\r\x03".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_boundary_picker_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.cutoff(|| Ok(0)).unwrap();
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\r\x1b[201~x");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
        }

        #[test]
        fn turn_keys_boundary_refocus() {
            use crate::adapters::input::tui::{tests::*, Boot};
            for make_shell in [permission_shell, question_shell] {
                let mut boot = Boot::default();
                let mut shell = make_shell(&mut boot);
                let mut console = console();
                let send = console.wake.clone();
                let command = "/permissions\r";
                assert!(console
                    .draw_prompt(|| {
                        send.send(Received::Text(0, command.into(), Read::new(false, false)))
                            .unwrap();
                        Ok(())
                    })
                    .unwrap());
                shell.conversation.drawn();
                for _ in command.chars() {
                    take(&mut console, &mut shell);
                }
                assert!(shell
                    .conversation
                    .panel_at(120, 40)
                    .unwrap()
                    .iter()
                    .any(|r| r.contains("Permissions")));
                // Close the panel and press Enter in the same batch.
                console.input_frame = console.frame;
                console
                    .inputs
                    .extend([Input::Key(Key::Esc), Input::Key(Key::Enter)]);
                take(&mut console, &mut shell);
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                assert!(!console.draw_prompt(|| panic!("queued Enter")).unwrap());
                take(&mut console, &mut shell);
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                assert!(console.draw_prompt(|| Ok(())).unwrap());
                shell.conversation.drawn();
                deliver(&console, "\r");
                take(&mut console, &mut shell);
                assert!(!shell.conversation.modal());
            }
        }

        #[test]
        fn turn_keys_renderer_switch() {
            use crate::adapters::input::tui::{tests::*, Boot, Renderer};
            for make_shell in [permission_shell, question_shell] {
                for (from, command, to) in [
                    (Renderer::Fullscreen, "/tui classic", Renderer::Classic),
                    (Renderer::Classic, "/tui fullscreen", Renderer::Fullscreen),
                ] {
                    let mut boot = Boot::default();
                    let mut shell = make_shell(&mut boot);
                    shell.composer.set_renderer(from);
                    let mut console = console();
                    deliver(&console, &format!("{command}\r"));
                    console.publish(|| Ok(0), false).unwrap();
                    shell.conversation.drawn();
                    for _ in command.chars() {
                        take(&mut console, &mut shell);
                    }
                    assert!(take(&mut console, &mut shell)
                        .contains(&Effect::Switch(to, command.into())));
                    // Enter was read after the old frame, before its replacement.
                    deliver(&console, "\r");
                    take(&mut console, &mut shell);
                    shell.conversation.show_waiting_prompt();
                    assert!(shell.conversation.undrawn_prompt());
                    // A key pending at publication still belongs to the composer.
                    console.available = || Ok(1);
                    assert!(console.draw_prompt(|| Ok(())).unwrap());
                    shell.conversation.drawn();
                    deliver(&console, "1\r");
                    take(&mut console, &mut shell);
                    assert_eq!(shell.composer.draft().text(), "1");
                    take(&mut console, &mut shell);
                    assert!(!shell.conversation.modal());
                }
            }
        }

        #[test]
        fn turn_keys_boundary_pending() {
            use crate::adapters::input::tui::{tests::*, Boot};
            for make_shell in [permission_shell, question_shell] {
                let mut boot = Boot::default();
                let mut shell = make_shell(&mut boot);
                let mut console = console();
                console.available = || Ok(1);
                assert!(console.draw_prompt(|| Ok(())).unwrap());
                shell.conversation.drawn();
                // The OS held the first record at publication. Read both together.
                deliver(&console, "1\r");
                take(&mut console, &mut shell);
                assert_eq!(shell.composer.draft().text(), "1");
                assert!(console.before_prompt());
                take(&mut console, &mut shell);
                assert!(!console.before_prompt());
                assert!(!shell.conversation.modal());
            }
        }

        #[test]
        fn turn_keys_permission_batch() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    send.send(Received::Text(0, "1".into(), Read::new(false, false)))
                        .unwrap();
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            deliver(&console, "\x031\r");
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "1");
            take(&mut console, &mut shell);
            assert!(shell.conversation.modal());
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
            assert_eq!(
                take(&mut console, &mut shell),
                [Effect::History("1".into())]
            );
        }

        #[test]
        fn turn_keys_during_draw() {
            use crate::adapters::input::tui::{tests::question_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = question_shell(&mut boot);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    for text in ["1", "2"] {
                        send.send(Received::Text(0, text.into(), Read::new(false, false)))
                            .unwrap();
                    }
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            deliver(&console, "\r");
            for expected in ["1", "12"] {
                take(&mut console, &mut shell);
                assert_eq!(shell.composer.draft().text(), expected);
            }
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_paste_partial_char() {
            let mut console = console();
            deliver(&console, "\x1b[200~");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            let mut units = vec![97, 0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(console.partial_char);
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            units.push(0xde00);
            units.extend("\x1b[201~1".encode_utf16());
            let frame = console.reader.lock().unwrap().frame;
            assert!(reader::send_text(&mut units, &console.wake, frame, 1));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("a😀".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_interrupt_at_timeout() {
            let mut console = console();
            deliver(&console, "\x1b[200~a");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03");
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
            assert!(console.before_prompt());
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_finite_reads() {
            let mut console = console();
            deliver(&console, "a");
            deliver(&console, "b");
            for key in ['a', 'b'] {
                console.draw_prompt(|| panic!("early")).unwrap();
                deliver(&console, "z");
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char(key))))
                );
            }
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('z'))))
            );
        }

        #[test]
        fn turn_keys_paste_timeout() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            std::thread::sleep(ESCAPE_HOLD * 2);
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03\r");
            // Keep the early paste on the composer side (fixtures/authorization/
            // turn-keys-120x40.json, k-early-paste), including the embedded Enter.
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("unfinished\x03\r".into())))
            );
            assert!(console.before_prompt());
        }

        #[test]
        fn turn_keys_paste_interrupt() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03");
            assert_eq!(
                console.next(Some(Instant::now() + ESCAPE_HOLD)).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
        }

        #[test]
        fn turn_keys_multiple_partial_reads() {
            let mut console = console();
            // A UTF-8 character can need more than one continuation read.
            let send = console.wake.clone();
            send.send(Received::Text(0, String::new(), Read::new(true, false)))
                .unwrap();
            console.draw_prompt(|| panic!("early")).unwrap();
            send.send(Received::Text(0, String::new(), Read::new(true, false)))
                .unwrap();
            send.send(Received::Text(0, "😀1".into(), Read::new(false, false)))
                .unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
        }

        #[test]
        fn turn_keys_late_character() {
            let mut console = console();
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(None).unwrap(), None);
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            units.extend([0xde00, 49]);
            assert!(reader::send_text(
                &mut units,
                &console.wake,
                console.frame,
                1
            ));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_split_character() {
            let mut console = console();
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            console
                .draw_prompt(|| panic!("high surrogate belongs to the composer"))
                .unwrap();
            units.extend([0xde00, 49]);
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_wait_for_already_read_input_before_drawing() {
            let mut console = console();
            deliver(&console, "1");
            deliver(&console, "\x1b[200~2");
            let too_early = || panic!("input still waiting");
            console.draw_prompt(too_early).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            console.draw_prompt(too_early).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.draw_prompt(too_early).unwrap();
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("2".into())))
            );
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            deliver(&console, "\r");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn picker_delayed_reader_batch_cannot_answer() {
            let mut console = console();
            let mut pending: Vec<_> = "\x1b[B\r".encode_utf16().collect();
            let (frame, _) = console.reader.lock().unwrap().batch(pending.len());
            // Two further records are still in the console at draw time.
            console.cutoff(|| Ok(2)).unwrap();
            assert!(reader::send_text(&mut pending, &console.wake, frame, 0));
            deliver(&console, "a\rx\r");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn picker_split_paste_cannot_answer() {
            let paste = "\x1b[200~before\rrest\x1b[201~";
            for split in 1..paste.len() {
                let mut console = console();
                deliver(&console, &format!("\r{}", &paste[..split]));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
                console.cutoff(|| Ok(0)).unwrap();
                deliver(&console, &format!("{}x\r", &paste[split..]));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char('x'))))
                );
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            }
        }
    }
}

#[cfg(not(windows))]
mod mode {
    use std::io;

    pub struct Saved;

    impl Saved {
        pub fn raw() -> io::Result<Saved> {
            crossterm::terminal::enable_raw_mode()?;
            Ok(Saved)
        }

        pub fn cooked(&self) {
            let _ = crossterm::terminal::disable_raw_mode();
        }

        pub fn restore(&mut self) {}
    }
}

/// The thread that reads the console input.
#[cfg(windows)]
mod reader {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::sync::mpsc::Sender;
    use std::thread;

    use super::{Arc, Mutex, Reader, Received};

    const KEY_EVENT: u16 = 0x0001;
    const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;
    const VK_MENU: u16 = 0x12;

    /// An INPUT_RECORD, read as a key event; the other events are told apart by `kind` only.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct InputRecord {
        kind: u16,
        _padding: u16,
        key_down: i32,
        repeat: u16,
        virtual_key: u16,
        _scan_code: u16,
        unit: u16,
        _control: u32,
    }

    impl InputRecord {
        /// The console host types a character outside the keyboard's reach, such as one outside
        /// the Basic Multilingual Plane in pasted text, as an Alt+numpad sequence whose Alt
        /// key-up record carries it, one UTF-16 unit each.
        fn alt_up(&self) -> bool {
            self.key_down == 0 && self.virtual_key == VK_MENU
        }
    }

    const INFINITE: u32 = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: u32 = 0;

    #[link(name = "kernel32")]
    extern "system" {
        fn ReadConsoleInputW(
            console: *mut c_void,
            records: *mut InputRecord,
            length: u32,
            read: *mut u32,
        ) -> i32;
        fn GetNumberOfConsoleInputEvents(console: *mut c_void, count: *mut u32) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    }

    pub fn available() -> io::Result<usize> {
        let mut count = 0;
        // SAFETY: stdin is the console input handle and count is writable.
        if unsafe { GetNumberOfConsoleInputEvents(io::stdin().as_raw_handle(), &mut count) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(count as usize)
    }

    /// Reads key and resize records until the console input closes. With virtual-terminal
    /// input, every key arrives as the characters of its sequence on key-down records; the
    /// records are read as the comparator's runtime reads them.
    pub fn spawn(sender: Sender<Received>, reader: Arc<Mutex<Reader>>) {
        let console = io::stdin().as_raw_handle() as usize;
        thread::spawn(move || {
            read(console as *mut c_void, &sender, &reader);
            let _ = sender.send(Received::Closed);
        });
    }

    /// Waits until the console input holds records, then reads all it holds. A read that waits
    /// inside `ReadConsoleInputW` is answered as soon as the first key of a write arrives; one
    /// made after the wait finds every key of the write, so text typed in one write is read, and
    /// drawn, at once, as on the comparator (fixtures/terminal/exit-paths.json: no command menu
    /// for '/tui fullscreen' typed in one write).
    fn read(console: *mut c_void, sender: &Sender<Received>, reader: &Mutex<Reader>) {
        let mut records = [InputRecord::default(); 128];
        // A high surrogate whose low half has not arrived yet.
        let mut units: Vec<u16> = Vec::new();
        loop {
            // SAFETY: `console` is the process's console input handle.
            if unsafe { WaitForSingleObject(console, INFINITE) } != WAIT_OBJECT_0 {
                return;
            }
            let mut state = reader.lock().unwrap();
            let Ok(count) = available() else { return };
            let (frame, mut remaining) = state.batch(count);
            if frame == state.frame && std::mem::take(&mut state.reset_decoder) {
                units.clear();
            }
            let mut prefix = units.len();
            while remaining > 0 {
                let mut read = 0;
                let length = remaining.min(records.len()) as u32;
                // SAFETY: the buffer holds at least `length` records and `read` is valid for
                // writes.
                let ok =
                    unsafe { ReadConsoleInputW(console, records.as_mut_ptr(), length, &mut read) };
                if ok == 0 || read == 0 {
                    return;
                }
                remaining -= read as usize;
                state.consumed(read as usize);
                for record in &records[..read as usize] {
                    match record.kind {
                        KEY_EVENT
                            if record.unit != 0 && (record.key_down != 0 || record.alt_up()) =>
                        {
                            let repeat = usize::from(record.repeat.max(1));
                            units.extend(std::iter::repeat_n(record.unit, repeat));
                        }
                        WINDOW_BUFFER_SIZE_EVENT => {
                            let sent = send_text(&mut units, sender, frame, prefix)
                                && sender.send(Received::Resize).is_ok();
                            prefix = units.len();
                            if !sent {
                                return;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if !send_text(&mut units, sender, frame, prefix) {
                return;
            }
        }
    }

    /// Sends the complete characters of `units` and keeps a trailing high surrogate. `false`
    /// once nobody receives.
    pub(super) fn send_text(
        units: &mut Vec<u16>,
        sender: &Sender<Received>,
        frame: u64,
        prefix: usize,
    ) -> bool {
        let keep = match units.last() {
            Some(unit) if (0xD800..0xDC00).contains(unit) => units.len() - 1,
            _ => units.len(),
        };
        if units.len() == prefix {
            return true;
        }
        let lone_interrupt = units[prefix..] == [3];
        let text = String::from_utf16_lossy(&units[..keep]);
        units.drain(..keep);
        sender
            .send(Received::Text(
                frame,
                text,
                super::Read::new(!units.is_empty(), lone_interrupt),
            ))
            .is_ok()
    }
}

#[cfg(any(not(windows), test))]
fn decode_utf8(pending: &mut Vec<u8>) -> String {
    // Only an incomplete suffix can become valid on the next read.
    let mut end = 0;
    loop {
        let Err(error) = std::str::from_utf8(&pending[end..]) else {
            end = pending.len();
            break;
        };
        end += error.valid_up_to();
        let Some(invalid) = error.error_len() else {
            break;
        };
        end += invalid;
    }
    let text = String::from_utf8_lossy(&pending[..end]).into_owned();
    pending.drain(..end);
    text
}

#[test]
fn turn_keys_invalid_utf8() {
    let mut pending = vec![0xf0, 0x9f];
    assert_eq!(decode_utf8(&mut pending), "");
    pending.extend([3, b'1', 0xe2]);
    assert!(decode_utf8(&mut pending).ends_with("\x031"));
    assert_eq!(pending, [0xe2]);
    pending.extend([0x82, 0xac]);
    assert_eq!(decode_utf8(&mut pending), "€");
}

#[cfg(not(windows))]
mod reader {
    use std::io;
    use std::sync::mpsc::Sender;
    use std::thread;

    use super::{Arc, Mutex, Reader, Received};

    pub fn available() -> io::Result<usize> {
        let mut count: libc::c_int = 0;
        // SAFETY: FIONREAD writes a single integer to count.
        if unsafe { libc::ioctl(libc::STDIN_FILENO, libc::FIONREAD, &mut count) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(count as usize)
    }

    pub fn spawn(sender: Sender<Received>, reader: Arc<Mutex<Reader>>) {
        thread::spawn(move || {
            read(&sender, &reader);
            let _ = sender.send(Received::Closed);
        });
    }

    fn read(sender: &Sender<Received>, reader: &Mutex<Reader>) {
        let mut buffer = [0u8; 1024];
        let mut pending = Vec::new();
        let mut stdin = libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            // SAFETY: stdin is one valid pollfd. Wait outside the reader lock.
            if unsafe { libc::poll(&mut stdin, 1, -1) } < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            let mut state = reader.lock().unwrap();
            let (frame, count) = state.batch(buffer.len());
            // SAFETY: count is bounded by the buffer. Avoid stdin's read-ahead,
            // which would hide unread bytes from FIONREAD.
            let read = unsafe { libc::read(stdin.fd, buffer.as_mut_ptr().cast(), count) };
            if read <= 0 {
                return;
            }
            state.consumed(read as usize);
            if frame == state.frame && std::mem::take(&mut state.reset_decoder) {
                pending.clear();
            }
            pending.extend_from_slice(&buffer[..read as usize]);
            let text = super::decode_utf8(&mut pending);
            if sender
                .send(Received::Text(
                    frame,
                    text,
                    super::Read::new(!pending.is_empty(), read == 1 && buffer[0] == 3),
                ))
                .is_err()
            {
                return;
            }
        }
    }
}
