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
const HISTORY_QUIET: Duration = Duration::from_millis(300);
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
    #[cfg_attr(unix, allow(dead_code))] // Unix reports resizes through SIGWINCH.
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
    pub(super) alternate: bool,
    restored: bool,
    modes: mode::Saved,
    received: Receiver<Received>,
    buffered: VecDeque<Received>,
    following: Option<Received>,
    prompt_deadline: Option<Instant>,
    history_ready: Option<Instant>,
    #[cfg(test)]
    history_frame_time: Option<Instant>,
    #[cfg(unix)]
    resized: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(unix)]
    resize_handler: signal_hook::SigId,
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
    pub(super) last_read: Instant,
    pub(super) dialog_interrupt: Option<Instant>,
}

impl Console {
    /// Switches the console input to raw virtual-terminal input, starts reading it, sets the
    /// shell's modes and title, and hides the cursor.
    pub fn open() -> io::Result<Console> {
        #[cfg(windows)]
        crossterm::ansi_support::supports_ansi();
        #[cfg(unix)]
        let resized = Arc::default();
        #[cfg(unix)]
        let resize_handler = signal_hook::flag::register(libc::SIGWINCH, Arc::clone(&resized))?;
        let modes = mode::Saved::raw().inspect_err(|_| {
            #[cfg(unix)]
            signal_hook::low_level::unregister(resize_handler);
        })?;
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
            history_ready: None,
            #[cfg(test)]
            history_frame_time: None,
            #[cfg(unix)]
            resized,
            #[cfg(unix)]
            resize_handler,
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
            dialog_interrupt: None,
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
            let hold = self.held.filter(|_| {
                self.history_ready.is_some()
                    || self.before_prompt()
                    || self.prompt_deadline.is_some()
                    || !self.parser.pasting()
            });
            let until = hold.into_iter().chain(deadline).min();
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
                    // Compare reads before joining a queued suffix to a lone Escape.
                    if self.held.is_some_and(|until| at >= until)
                        && self.parser.holding()
                        && !self.parser.in_sequence()
                    {
                        self.held = None;
                        if self.history_ready.is_some() && self.parser.continues_history(&text) {
                            // Still quarantine a delayed paste opener for consent.
                            self.parser.discard();
                        } else {
                            self.parser = Parser::default();
                        }
                        self.buffered.push_front(Received::Text(frame, text, read));
                        return Ok(Some(Event::Input(Input::Key(Key::Esc))));
                    }
                    // Queued fragments can cross the deadline without a receive timeout.
                    if self.history_ready.is_some() && self.held.is_some_and(|until| at >= until) {
                        self.expire_history();
                    }
                    self.last_read = at;
                    if let Some(ready) = self.history_ready {
                        // Only consent needs a quiet, fresh read. A cancellation may
                        // already be queued when the dialog or a resize is published.
                        if gap >= PASTE_IDLE && read.lone_interrupt {
                            self.parser = Parser::default();
                        }
                        if !self.parser.pasting()
                            && (Parser::starts_escape(&text) || text.contains('\x03'))
                        {
                            self.input_frame = frame;
                            let inputs = self.parser.push_waiting(&text, at);
                            self.inputs
                                .extend(inputs.into_iter().filter(Input::cancels));
                            self.held = self.parser.holding().then_some(at + ESCAPE_HOLD);
                            if self.held.is_none() {
                                self.history_ready = Some(ready.max(at + HISTORY_QUIET));
                            }
                            continue;
                        }
                        // A discarded paste can outlast any quiet interval. Its
                        // terminator (or abandonment) starts a new one.
                        if frame < self.discard_before
                            || at < ready
                            || (self.held.is_none() && self.parser.continues_history(&text))
                        {
                            self.parser.discard_history(&text);
                            self.held = None;
                        } else {
                            if gap > RESUME_AFTER {
                                self.resume()?;
                            }
                            self.input_frame = frame;
                            let key = self.parser.history_key(&text, partial);
                            // A continuation never buys the key another hold.
                            self.held = self
                                .parser
                                .holding()
                                .then(|| self.held.unwrap_or(at + ESCAPE_HOLD));
                            if let Some(key) = key {
                                return Ok(Some(Event::Input(Input::Key(key))));
                            }
                        }
                        if self.held.is_none() {
                            self.history_ready = Some(ready.max(at + HISTORY_QUIET));
                        }
                        continue;
                    }
                    // Only a lone interrupt after silence can abandon a paste.
                    // The interrupt itself belongs to this read, even across a frame.
                    if gap >= PASTE_IDLE && self.parser.pasting() && read.lone_interrupt {
                        self.parser = Parser::default();
                        self.partial_char = false;
                        if text.starts_with(char::REPLACEMENT_CHARACTER) {
                            text.remove(0);
                        }
                    }
                    // Compare read times even when both batches were queued during
                    // a draw. A cutoff never buys a prefix another hold interval.
                    if self.parser.prefix()
                        && (frame < self.discard_before || self.input_frame < frame)
                    {
                        if self.held.is_some_and(|until| at >= until) {
                            self.parser = Parser::default();
                        } else {
                            let used = self.parser.finish_prefix(&text);
                            text.drain(..used);
                            if self.parser.prefix() && partial {
                                // The decoder has already seen a non-ASCII unit.
                                // Its character starts in this read, not the prefix's.
                                self.parser = Parser::default();
                            } else if self.parser.prefix() {
                                if used > 0 {
                                    self.held = Some(at + ESCAPE_HOLD);
                                }
                                continue;
                            }
                        }
                    }
                    if frame < self.discard_before {
                        self.input_frame = frame;
                        let inputs = self.parser.push_waiting(&text, at);
                        self.inputs
                            .extend(inputs.into_iter().filter(Input::cancels));
                        self.parser.discard();
                        self.held = self.parser.prefix().then(|| at + ESCAPE_HOLD);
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
                                self.parser.push_at(c, at)
                            } else {
                                self.parser.push_waiting(c, at)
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
                                self.parser.push_waiting(&text, at)
                            } else {
                                self.parser.push_at(&text, at)
                            },
                        );
                    }
                    self.held = self.parser.prefix().then(|| at + ESCAPE_HOLD);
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
                    if hold.is_some_and(|held| now >= held) {
                        if self.history_ready.is_some() && self.parser.in_sequence() {
                            // Never replay the pieces of an unfinished key as Escape and text.
                            self.expire_history();
                            continue;
                        }
                        if (self.before_prompt() || self.prompt_deadline.is_some())
                            && self.parser.in_sequence()
                        {
                            self.parser = Parser::default();
                            self.held = None;
                            continue;
                        }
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

    fn expire_history(&mut self) {
        self.parser.expire_history();
        self.held = None;
        self.history_ready = Some(self.last_read + HISTORY_QUIET);
    }

    /// All queued inputs share a read, including a split input's first read.
    pub fn before_prompt(&self) -> bool {
        self.input_frame < self.frame
    }

    /// Only input arriving after the first frame may act on this screen.
    pub fn first_frame(&mut self) -> io::Result<()> {
        self.cutoff(self.available)
    }

    /// Windows reports resize records in the input stream. On Unix a
    /// SIGWINCH can be the only trace of a shrink followed by a restore.
    pub fn take_resize(&self) -> bool {
        #[cfg(unix)]
        {
            self.resized
                .swap(false, std::sync::atomic::Ordering::Relaxed)
        }
        #[cfg(not(unix))]
        {
            false
        }
    }

    /// Preserve an open paste and partial delimiters through every redraw.
    pub fn history_frame(&mut self) -> io::Result<()> {
        self.first_frame()?;
        if !self.parser.holding() {
            self.held = None;
        }
        let now = Instant::now();
        #[cfg(test)]
        let now = self.history_frame_time.unwrap_or(now);
        self.history_ready = Some(now + HISTORY_QUIET);
        Ok(())
    }

    pub fn end_history(&mut self) {
        self.history_ready = None;
    }

    fn cutoff(&mut self, available: impl FnOnce() -> io::Result<usize>) -> io::Result<()> {
        self.publish(available, true)?;
        self.discard_before = self.frame;
        self.inputs.retain(Input::cancels);
        self.parser.discard();
        self.partial_char = false;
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

    pub fn holding_escape(&self) -> bool {
        !self.before_prompt() && self.parser.holding() && !self.parser.in_sequence()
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

    /// Both readers wait outside this lock and take it before the OS read.
    /// Keep the event loop here until the child exits, including on a failed launch.
    pub fn with_editor(&mut self, run: impl FnOnce() -> io::Result<i32>) -> io::Result<i32> {
        let reader = self.reader.lock().unwrap();
        write(concat!(
            "\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l",
            "\x1b[?2004l\x1b[?2031l\x1b[<u\x1b[?25h\x1b[2J\x1b[H"
        ))?;
        self.modes.cooked();
        let result = run();
        let raw = mode::resume_raw();
        let mouse = if self.alternate { MOUSE } else { "" };
        write(&format!(
            "\x1b[2J\x1b[H\x1b[?25l\x1b[>5u\x1b[?2031h\x1b[?2004h{mouse}"
        ))?;
        raw?;
        drop(reader);
        // Discard queued keys and unread input left by the editor. Neither
        // should act on the draft or approve a plan after the handoff.
        self.first_frame()?;
        result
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
        #[cfg(unix)]
        signal_hook::low_level::unregister(self.resize_handler);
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

#[cfg(test)]
fn console() -> Console {
    let (wake, received) = mpsc::channel();
    #[cfg(unix)]
    let resized = Arc::default();
    Console {
        alternate: false,
        restored: true,
        #[cfg(windows)]
        modes: mode::Saved::restored(),
        #[cfg(not(windows))]
        modes: mode::Saved,
        received,
        buffered: VecDeque::new(),
        following: None,
        prompt_deadline: None,
        history_ready: None,
        history_frame_time: None,
        #[cfg(unix)]
        resize_handler: signal_hook::flag::register(libc::SIGWINCH, Arc::clone(&resized)).unwrap(),
        #[cfg(unix)]
        resized,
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
        dialog_interrupt: None,
    }
}

#[cfg(test)]
pub(super) fn scripted(answer: &str) -> Console {
    let mut console = console();
    // The first frame discards reads made before the question appeared.
    if !answer.is_empty() {
        // An ignored NUL ends the parser's hold on a lone Escape before EOF.
        console.buffered.push_back(Received::Text(
            1,
            format!("{answer}\0"),
            Read::new(false, false),
        ));
    }
    console.buffered.push_back(Received::Closed);
    console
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
        #[cfg(test)]
        pub(super) fn restored() -> Self {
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

    #[cfg(test)]
    mod tests {
        use super::super::*;
        use crate::adapters::input::tui::dialogs::{ask_on, ask_with, Answer, Dialog};
        use crate::adapters::input::tui::shell::{Drawing, Screen, Shell};
        use crate::adapters::input::tui::{
            conversation::PromptFrame,
            tests::{history_shell, user},
            Boot, Effect,
        };
        use ratatui::{
            backend::{Backend, TestBackend, WindowSize},
            buffer::Cell,
            layout::{Position, Size},
            Terminal, TerminalOptions, Viewport,
        };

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
        fn waiting_buffered_chord_uses_read_times() {
            for seconds in [4, 3, 2] {
                let mut console = console();
                for (key, ago) in [("\x18", seconds), ("\x13.", 0)] {
                    let mut read = Read::new(false, false);
                    read.at -= Duration::from_secs(ago);
                    console
                        .buffered
                        .push_back(Received::Text(0, key.into(), read));
                }
                let key = if seconds < 3 {
                    Key::SendNow
                } else {
                    Key::Char('.')
                };
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(key)))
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
            // Finish the opener after publication but within its original hold.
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
            assert!(!shell.conversation.modal());
            assert_eq!(
                shell.composer.footer(),
                Some("  Press Ctrl-C again to exit")
            );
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

        fn drawing(height: u16) -> Drawing<TestBackend> {
            Drawing {
                screen: Screen::Fullscreen(Box::new(
                    Terminal::new(TestBackend::new(120, height)).unwrap(),
                )),
                message: None,
                shown: None,
                printed: 0,
            }
        }

        fn send_at(console: &Console, frame: u64, text: &str, at: Instant) {
            let mut read = Read::new(false, text == "\x03");
            read.at = at;
            console
                .wake
                .send(Received::Text(frame, text.into(), read))
                .unwrap();
        }

        fn step(shell: &mut Shell<'_>, console: &mut Console, screen: &mut Drawing<impl Backend>) {
            shell.read_effects(console, screen, &mut false).unwrap();
        }

        #[test]
        fn rewind_summary_held_escape() {
            use crate::adapters::input::tui::tests::summary_shell;
            use crate::adapters::output::profile::tests::Scratch;

            for arrow in [false, true] {
                let scratch = Scratch::new("summary-held-escape");
                let path = scratch.0.join("session.jsonl");
                let mut boot = Boot::default();
                let (mut shell, provider, release) = summary_shell(&mut boot, &path);
                let before = std::fs::read(&path).unwrap();
                let rows = shell.screen();
                let mut console = console();
                let mut screen = drawing(40);
                deliver(&console, "/rewind\r");
                for _ in "/rewind\r".chars() {
                    step(&mut shell, &mut console, &mut screen);
                }
                for key in ["\x1b[A", "\r", "\x1b[B", "\r"] {
                    if shell.conversation.undrawn_prompt() {
                        shell.draw_prompt(&mut console, &mut screen).unwrap();
                    }
                    deliver(&console, key);
                    step(&mut shell, &mut console, &mut screen);
                }
                shell.draw_prompt(&mut console, &mut screen).unwrap();
                assert!(shell
                    .screen()
                    .join("\n")
                    .contains("Compacting conversation"));

                // The read has reached the decoder, but no key has been dispatched.
                deliver(&console, "\x1b");
                assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
                assert!(console.parser.holding());
                drop(release);
                shell.conversation.queue_completed_operation();
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.busy());
                assert_eq!(std::fs::read(&path).unwrap(), before);

                if arrow {
                    deliver(&console, "[D");
                }
                // A poll can come before the 50 ms hold expires.
                for _ in 0..3 {
                    step(&mut shell, &mut console, &mut screen);
                    if !shell.conversation.busy() {
                        break;
                    }
                }
                assert!(!shell.conversation.busy());
                assert!(!shell.conversation.rewind_open());
                if arrow {
                    assert_ne!(std::fs::read(&path).unwrap(), before);
                    assert_eq!(shell.composer.draft().text(), "Alpha");
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), before);
                    assert_eq!(shell.screen(), rows);
                    deliver(&console, "B\r");
                    step(&mut shell, &mut console, &mut screen);
                    step(&mut shell, &mut console, &mut screen);
                    shell.wait(|s| !s.conversation.busy());
                    let requests = provider.requests();
                    assert_eq!(requests[2].messages[..2], requests[1].messages[..2]);
                    assert_eq!(requests[2].messages[2..], [user("B")]);
                }
            }
        }

        fn history_approval(shell: &mut Shell<'_>, line: &str, prefix: &str, focus: &str) {
            let mut console = console();
            let mut screen = drawing(40);
            let tail = if prefix.is_empty() {
                "\x1b[A\r"
            } else {
                prefix
            };
            if line.is_empty() {
                // The Account dialog opens with a previous read already parsed.
                deliver(&console, &format!("\r{tail}"));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            } else {
                deliver(&console, &format!("{line}{tail}"));
            }
            for _ in line.chars() {
                step(shell, &mut console, &mut screen);
            }
            assert!(shell.conversation.undrawn_prompt());
            console.wake.send(Received::Wake).unwrap();
            step(shell, &mut console, &mut screen);
            assert_eq!(
                shell.conversation.history_frame(),
                Some(PromptFrame::Visible)
            );
            let Screen::Fullscreen(terminal) = &screen.screen else {
                unreachable!()
            };
            assert!(format!("{:?}", terminal.backend().buffer()).contains(focus));
            // A split paste opener must continue inside the original Escape hold.
            let now = console.last_read;
            let early = if prefix == "\x1b" {
                "[200~\x1b[A\r"
            } else {
                "\x1b[B\r"
            };
            for (ms, text) in [
                (0, early),
                (200, "draft"),
                (if prefix == "\x1b" { 550 } else { 400 }, "\r"),
                (600, "\x1b[201~"),
                (699, "\x1b[200~"),
                (699, "\x1b[201~"),
            ] {
                send_at(
                    &console,
                    console.frame,
                    text,
                    now + Duration::from_millis(ms),
                );
                console.wake.send(Received::Wake).unwrap();
                assert!(shell
                    .read_effects(&mut console, &mut screen, &mut false)
                    .unwrap()
                    .is_none());
            }
            assert_eq!(shell.composer.draft().text(), "");
            send_at(
                &console,
                console.frame,
                "\x1b[B",
                now + Duration::from_millis(999),
            );
            send_at(
                &console,
                console.frame,
                "\r",
                now + Duration::from_millis(1300),
            );
            console.wake.send(Received::Wake).unwrap();
            step(shell, &mut console, &mut screen);
            assert!(shell.conversation.modal());
            step(shell, &mut console, &mut screen);
            let Screen::Fullscreen(terminal) = &screen.screen else {
                unreachable!()
            };
            let moved = if focus == "❯ No" {
                "❯ Yes"
            } else {
                "❯ 2. No"
            };
            assert!(format!("{:?}", terminal.backend().buffer()).contains(moved));
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_frame_combo() {
            for prefix in ["\x1b", "", "\x1bO", "\x1b[1;", "\x1b[200~"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, true);
                history_approval(&mut shell, "send\r", prefix, "❯ No");
                shell.take_until(|s| !s.conversation.busy());
                assert_eq!(
                    recipient.requests()[0].messages,
                    [user("previous"), user("send")]
                );
            }
        }

        #[test]
        fn turn_keys_frame_account() {
            for prefix in ["", "\x1b", "\x1bO", "\x1b[1;"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, false);
                shell.conversation.ask_about_saved_account();
                history_approval(&mut shell, "", prefix, "❯ No");
                assert!(recipient.requests().is_empty());
                assert_eq!(recipient.logins().last().unwrap(), "synthetic");
                assert_eq!(shell.conversation.selected_account("openai"), Some("work"));
            }
        }

        #[test]
        fn turn_keys_frame_switch() {
            for prefix in ["", "\x1b", "\x1bO", "\x1b[1;"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, false);
                history_approval(
                    &mut shell,
                    "/model openai::openai-default\r",
                    prefix,
                    "❯ 1. Yes",
                );
                assert!(shell
                    .conversation
                    .model_label()
                    .unwrap()
                    .contains("anthropic-default"));
                assert!(recipient.requests().is_empty());
            }
        }

        #[test]
        fn turn_keys_frame_switch_approval() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, false);
            let mut console = console();
            let mut screen = drawing(40);
            let line = "/model openai::openai-default\r";
            deliver(&console, line);
            for _ in line.chars() {
                step(&mut shell, &mut console, &mut screen);
            }
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            std::thread::sleep(HISTORY_QUIET);
            deliver(&console, "\r");
            console.wake.send(Received::Closed).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(!shell.conversation.modal());
            assert!(shell
                .conversation
                .model_label()
                .unwrap()
                .contains("openai-default"));
            assert!(recipient.requests().is_empty());
        }

        #[test]
        fn turn_keys_frame_inner_close() {
            single_key_reads(
                "\x1b[200~before",
                &["\x1b[200~inner\x1b[201~", "\x1b[A\r\x1b[201~"],
            );
        }

        #[test]
        fn turn_keys_frame_pasted_interrupt() {
            single_key_reads("\x1b[200~before", &["\x03\x1b[201~", "\x1b[A\r"]);
        }

        #[test]
        fn turn_keys_frame_one_key() {
            single_key_reads("", &["\x1b[A\r"]);
        }

        #[test]
        fn turn_keys_frame_extra_bytes() {
            single_key_reads(
                "",
                &[
                    "\r\x1b[201~",
                    "\x1b[A\x1b[20",
                    "x\r",
                    "\x1b[I\r",
                    "\x1b[\rA",
                ],
            );
        }

        const READ_GAP: Duration = Duration::from_millis(400);

        #[test]
        fn turn_keys_frame_native_bytes() {
            let mut console = console();
            console.history_frame().unwrap();
            let mut at = Instant::now() + READ_GAP;
            for report in ["\x1b[I", "\x1b[<0;1;2M", "\x1b[8;24;80t", "\x00"] {
                for text in [format!("\r{report}"), format!("{report}\r")] {
                    let bytes = decode_utf8(&mut text.into_bytes());
                    send_at(&console, console.frame, &bytes, at);
                    console.wake.send(Received::Wake).unwrap();
                    assert_eq!(console.next(None).unwrap(), None, "{bytes:?}");
                    at += READ_GAP;
                }
            }
        }

        #[test]
        fn turn_keys_frame_native_hold() {
            for (middle, end) in [(400, 800), (30, 60), (10, 50), (10, 49)] {
                let mut console = console();
                console.history_frame().unwrap();
                let at = Instant::now() + READ_GAP;
                send_at(&console, 1, "\x1b[", at);
                send_at(&console, 1, "13", at + Duration::from_millis(middle));
                let last = at + Duration::from_millis(end);
                send_at(&console, 1, "u", last);
                if end >= 50 {
                    send_at(&console, 1, "\r", last + Duration::from_millis(299));
                    console.wake.send(Received::Wake).unwrap();
                    assert_eq!(console.next(None).unwrap(), None, "{middle}, {end}");
                    send_at(&console, 1, "\r", last + Duration::from_millis(599));
                }
                console.wake.send(Received::Closed).unwrap();
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            }
        }

        #[test]
        fn turn_keys_frame_native_stray_prefix() {
            let mut console = console();
            console.history_frame().unwrap();
            let at = Instant::now() + READ_GAP;
            send_at(&console, 1, "\x1b[", at);
            send_at(&console, 1, "\r", at + READ_GAP);
            console.wake.send(Received::Wake).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn turn_keys_frame_native_timeout() {
            let mut console = console();
            console.history_frame().unwrap();
            let at = Instant::now() - READ_GAP;
            console.history_ready = Some(at);
            send_at(&console, 1, "\x1b[", at);
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(!console.parser.holding());
            send_at(&console, 1, "200~", at + READ_GAP);
            send_at(&console, 1, "\r", at + READ_GAP * 2);
            send_at(&console, 1, "\x1b[201~", at + READ_GAP * 3);
            console.wake.send(Received::Wake).unwrap();
            assert_eq!(console.next(None).unwrap(), None);
        }

        #[test]
        fn turn_keys_frame_native_launch_focus() {
            let mut console = console();
            let frame = Instant::now();
            console.history_frame_time = Some(frame);
            let at = frame + READ_GAP;
            send_at(&console, 1, "\x1b[A", at);
            send_at(&console, 1, "\x1b[B\r", at + READ_GAP);
            console.wake.send(Received::Closed).unwrap();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            let answer = ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal);
            assert!(answer.is_err());
            assert!(format!("{:?}", terminal.backend().buffer()).contains("❯ Yes"));
        }

        fn launch_key_reads(opener: &str, dropped: &[&str], arrow: &[&str]) {
            // Stop after each dropped read to inspect the last rendered focus.
            for end in 1..=dropped.len() + 1 {
                let mut launch = console();
                deliver(&launch, opener);
                let mut at = Instant::now() + READ_GAP;
                for text in dropped.iter().take(end) {
                    send_at(&launch, 1, text, at);
                    at += READ_GAP;
                }
                // A rejected read starts the full quiet period again.
                send_at(&launch, 1, "\r", at - Duration::from_millis(101));
                if end > dropped.len() {
                    at += READ_GAP;
                    for text in arrow {
                        send_at(&launch, 1, text, at);
                    }
                    send_at(&launch, 1, "\r", at + READ_GAP);
                }
                launch.wake.send(Received::Closed).unwrap();
                let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
                let answer = ask_on(&mut launch, &Dialog::Transfer("openai"), &mut terminal);
                if end > dropped.len() {
                    assert!(matches!(answer, Ok(Answer::Proceed)));
                } else {
                    assert!(answer.is_err());
                    assert!(format!("{:?}", terminal.backend().buffer()).contains("❯ No"));
                }
            }
        }

        fn single_key_reads(opener: &str, dropped: &[&str]) {
            for arrow in [&["\x1b[A"][..], &["\x1b[", "A"]] {
                launch_key_reads(opener, dropped, arrow);
                for panel in ["transfer", "account", "switch"] {
                    let mut console = console();
                    let mut boot = Boot::default();
                    let (mut shell, recipient) = history_shell(&mut boot, panel == "transfer");
                    let line = match panel {
                        "transfer" => "send\r",
                        "switch" => "/model openai::openai-default\r",
                        "account" => {
                            shell.conversation.ask_about_saved_account();
                            ""
                        }
                        _ => unreachable!(),
                    };
                    let mut screen = drawing(40);
                    deliver(&console, &format!("{line}{opener}"));
                    for _ in line.chars() {
                        step(&mut shell, &mut console, &mut screen);
                    }
                    console.wake.send(Received::Wake).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    let (initial, moved) = if panel == "switch" {
                        ("❯ 1. Yes", "❯ 2. No")
                    } else {
                        ("❯ No", "❯ Yes")
                    };
                    let focused = |shell: &Shell<'_>, focus| {
                        shell
                            .conversation
                            .panel_at(120, 40)
                            .unwrap()
                            .iter()
                            .any(|row| row.contains(focus))
                    };
                    let mut at = Instant::now() + READ_GAP;
                    for text in dropped {
                        send_at(&console, console.frame, text, at);
                        console.wake.send(Received::Wake).unwrap();
                        let event = shell
                            .read_effects(&mut console, &mut screen, &mut false)
                            .unwrap();
                        assert!(focused(&shell, initial), "{panel}: {text:?}");
                        assert!(event.is_none(), "{panel}: {text:?}");
                        at += READ_GAP;
                    }
                    send_at(
                        &console,
                        console.frame,
                        "\r",
                        at - Duration::from_millis(101),
                    );
                    console.wake.send(Received::Wake).unwrap();
                    assert!(shell
                        .read_effects(&mut console, &mut screen, &mut false)
                        .unwrap()
                        .is_none());
                    assert!(focused(&shell, initial));
                    at += READ_GAP;
                    for text in arrow {
                        send_at(&console, console.frame, text, at);
                    }
                    console.wake.send(Received::Wake).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    assert!(focused(&shell, moved));
                    step(&mut shell, &mut console, &mut screen);
                    // Keep checking whole reads after a valid key has moved the focus.
                    send_at(&console, console.frame, "\x1b[A\r", at + READ_GAP);
                    console.wake.send(Received::Wake).unwrap();
                    assert!(shell
                        .read_effects(&mut console, &mut screen, &mut false)
                        .unwrap()
                        .is_none());
                    assert!(focused(&shell, moved));
                    send_at(&console, console.frame, "\r", at + READ_GAP * 2);
                    console.wake.send(Received::Closed).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    assert!(!shell.conversation.modal());
                    match panel {
                        "transfer" => {
                            shell.take_until(|s| !s.conversation.busy());
                            assert_eq!(
                                recipient.requests()[0].messages,
                                [user("previous"), user("send")]
                            );
                        }
                        "account" => {
                            assert_eq!(shell.conversation.selected_account("openai"), Some("work"))
                        }
                        _ => assert!(shell
                            .conversation
                            .model_label()
                            .unwrap()
                            .contains("anthropic-default")),
                    }
                }
            }
        }

        #[test]
        fn turn_keys_frame_paste() {
            let mut answered = Vec::new();
            for delay in [400, 2000] {
                for panel in ["transfer", "account", "switch", "launch"] {
                    let mut console = console();
                    let mut boot = Boot::default();
                    let (mut shell, _) = history_shell(&mut boot, panel == "transfer");
                    let line = match panel {
                        "transfer" => "send\r",
                        "switch" => "/model openai::openai-default\r",
                        "account" => {
                            shell.conversation.ask_about_saved_account();
                            ""
                        }
                        _ => "",
                    };
                    deliver(&console, &format!("{line}\x1b[200~before"));
                    let mut screen = drawing(40);
                    for _ in line.chars() {
                        step(&mut shell, &mut console, &mut screen);
                    }
                    let tail = if panel == "switch" { "\r" } else { "\x1b[A\r" };
                    let at = Instant::now() + Duration::from_millis(delay);
                    send_at(&console, 1, &format!("{tail}\x1b[20"), at);
                    send_at(&console, 1, "1~", at + Duration::from_millis(400));
                    send_at(&console, 1, tail, at + Duration::from_millis(600));
                    if panel == "launch" {
                        send_at(&console, 1, "\r", at + Duration::from_secs(1));
                        console.wake.send(Received::Closed).unwrap();
                        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
                        if !matches!(
                            ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                            Ok(Answer::Erase(_))
                        ) {
                            answered.push((panel, delay));
                        }
                    } else {
                        console.wake.send(Received::Wake).unwrap();
                        while shell
                            .read_effects(&mut console, &mut screen, &mut false)
                            .unwrap()
                            .is_some()
                        {
                            if !shell.conversation.modal() {
                                answered.push((panel, delay));
                                break;
                            }
                        }
                        assert_eq!(shell.composer.draft().text(), "");
                    }
                }
            }
            assert!(answered.is_empty(), "{answered:?}");
        }

        #[test]
        fn turn_keys_frame_split_opener() {
            let opener = "\x1b[200~";
            for split in 1..opener.len() {
                let mut console = console();
                deliver(&console, &opener[..split]);
                console.history_frame().unwrap();
                let at = Instant::now() + Duration::from_secs(2);
                send_at(&console, console.frame, &opener[split..], at);
                let at = at + HISTORY_QUIET;
                send_at(&console, console.frame, "\r", at);
                send_at(&console, console.frame, "\x1b[A\r\x1b[201~", at);
                console.wake.send(Received::Wake).unwrap();
                if split == 1 {
                    // A lone Escape expired before the rest of the opener arrived.
                    assert_eq!(
                        console.next(None).unwrap(),
                        Some(Event::Input(Input::Key(Key::Esc)))
                    );
                }
                assert_eq!(console.next(None).unwrap(), None, "split at {split}");
                send_at(&console, console.frame, "\r", at + HISTORY_QUIET);
                console.wake.send(Received::Closed).unwrap();
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter))),
                    "split at {split}"
                );
                assert!(!console.queued());
            }
        }

        #[test]
        fn turn_keys_frame_abandoned_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.history_frame().unwrap();
            let at = Instant::now() + PASTE_IDLE * 2;
            send_at(&console, 1, "\x03", at);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
            send_at(&console, 1, "\r", at + Duration::from_millis(299));
            send_at(&console, 1, "\x1b[B", at + Duration::from_millis(599));
            send_at(&console, 1, "\r", at + Duration::from_millis(900));
            console.wake.send(Received::Closed).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Down)))
            );
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn turn_keys_frame_narrow() {
            let mut boot = Boot::default();
            let (mut shell, _) = history_shell(&mut boot, false);
            shell.conversation.ask_about_saved_account();
            let mut screen = drawing(40);
            let Screen::Fullscreen(terminal) = &mut screen.screen else {
                unreachable!()
            };
            terminal.backend_mut().resize(8, 40);
            let mut console = console();
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(shell.conversation.undrawn_prompt());
        }

        #[test]
        fn turn_keys_frame_refuse_clipped() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, false);
            shell.conversation.ask_about_saved_account();
            let mut console = console();
            let mut screen = drawing(2);
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            deliver(&console, "\r1");
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(shell.conversation.modal());
            let at = Instant::now() + HISTORY_QUIET;
            for key in ["\x1b[A", "\r", "\x1b"] {
                send_at(&console, console.frame, key, at);
            }
            close_later(&console);
            for _ in 0..2 {
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal());
            }
            step(&mut shell, &mut console, &mut screen);
            assert!(!shell.conversation.modal());
            assert_ne!(recipient.logins().last().unwrap(), "synthetic");
        }

        /// The size changes between drawing and acting, without a Resize event.
        struct Resizing(Size, Size);

        impl Backend for Resizing {
            fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
            where
                I: Iterator<Item = (u16, u16, &'a Cell)>,
            {
                if content.count() != 0 {
                    self.0 = self.1;
                }
                Ok(())
            }
            fn hide_cursor(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn show_cursor(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn get_cursor_position(&mut self) -> io::Result<Position> {
                Ok(Position::default())
            }
            fn set_cursor_position<P: Into<Position>>(&mut self, _: P) -> io::Result<()> {
                Ok(())
            }
            fn clear(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn clear_region(&mut self, _: ratatui::backend::ClearType) -> io::Result<()> {
                Ok(())
            }
            fn size(&self) -> io::Result<Size> {
                Ok(self.0)
            }
            fn window_size(&mut self) -> io::Result<WindowSize> {
                Ok(WindowSize {
                    columns_rows: self.0,
                    pixels: Size::default(),
                })
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        #[test]
        fn turn_keys_frame_size_at_key() {
            for after in [Size::new(120, 2), Size::new(119, 40), Size::new(120, 40)] {
                let mut boot = Boot::default();
                let (mut shell, _) = history_shell(&mut boot, false);
                shell.conversation.ask_about_saved_account();
                let mut console = console();
                let terminal = Terminal::new(Resizing(Size::new(120, 40), after)).unwrap();
                let mut screen = Drawing {
                    screen: Screen::Fullscreen(Box::new(terminal)),
                    shown: None,
                    message: None,
                    printed: 0,
                };
                if after == Size::new(120, 40) {
                    // A transient resize, already restored when the shell looks.
                    console.wake.send(Received::Resize).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                }
                send_at(&console, 1, "\r", Instant::now() + Duration::from_secs(1));
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal(), "{after:?}");
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert_eq!(console.frame, 2);
            }
        }

        // Allow a lone Escape to expire, but bound the wait if it goes missing.
        fn close_later(console: &Console) {
            let wake = console.wake.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                let _ = wake.send(Received::Closed);
            });
        }

        #[test]
        fn turn_keys_frame_launch_grow() {
            let mut console = console();
            let reader = console.reader.clone();
            let wake = console.wake.clone();
            // Only the idle poll can publish the second frame. Send no input until then.
            let keys = std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(2);
                while reader.lock().unwrap().frame < 2 {
                    if Instant::now() >= deadline {
                        wake.send(Received::Closed).unwrap();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(HISTORY_QUIET);
                for key in ["\x1b[A", "\r"] {
                    let mut units = key.encode_utf16().collect();
                    assert!(reader::send_text(&mut units, &wake, 2, 0));
                }
                let _ = wake.send(Received::Closed);
            });
            let mut terminal = Terminal::with_options(
                Resizing(Size::new(8, 2), Size::new(120, 40)),
                TerminalOptions {
                    viewport: Viewport::Inline(6),
                },
            )
            .unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal).unwrap(),
                Answer::Proceed
            ));
            keys.join().unwrap();
            assert_eq!(console.frame, 2);
        }

        #[test]
        fn turn_keys_frame_launch_resize() {
            let mut console = console();
            let now = Instant::now();
            console.wake.send(Received::Resize).unwrap();
            send_at(&console, 1, "\x1b[A", now + Duration::from_millis(500));
            send_at(&console, 1, "\r", now + Duration::from_millis(500));
            console.wake.send(Received::Resize).unwrap();
            send_at(&console, 3, "\r", now + Duration::from_secs(1));
            console.wake.send(Received::Closed).unwrap();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                Ok(Answer::Erase(_))
            ));
        }

        #[test]
        fn turn_keys_frame_launch_early_interrupt_expires_before_escape() {
            let mut console = console();
            let now = Instant::now();
            send_at(&console, 0, "\x03", now - Duration::from_secs(1));
            console.wake.send(Received::Wake).unwrap();
            send_at(&console, 0, "\x1b\0", now);
            console.wake.send(Received::Closed).unwrap();
            let mut hints = Vec::new();
            let dialog = Dialog::ProjectMcp("example");
            let answer = ask_with(&mut console, &Boot::default(), &dialog, |rows| {
                hints.push(rows.last().unwrap().trim().to_owned());
                Ok(())
            })
            .unwrap();
            assert!(matches!(answer, Answer::Mcp(_)));
            let normal = "Enter to confirm · Esc to reject";
            assert_eq!(hints, [normal, "Press Ctrl-C again to exit", normal]);
        }

        #[test]
        fn turn_keys_frame_launch_clipped() {
            for (width, height) in [(8, 40), (120, 2)] {
                let mut console = console();
                let at = Instant::now() + Duration::from_millis(500);
                for key in ["\x1b[A", "\r", "\x03", "\x03"] {
                    send_at(&console, 1, key, at);
                }
                close_later(&console);
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                assert!(matches!(
                    ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                    Ok(Answer::Erase(ending)) if ending.code == 1
                ));
            }
        }

        #[test]
        fn turn_keys_frame_clipped() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, true);
            let mut console = console();
            let mut screen = drawing(2);
            deliver(&console, "send\r");
            for _ in "send\r".chars() {
                step(&mut shell, &mut console, &mut screen);
            }
            assert_eq!(console.frame, 0);
            for round in 1..=2 {
                let Screen::Fullscreen(terminal) = &mut screen.screen else {
                    unreachable!()
                };
                terminal.backend_mut().resize(120, 2);
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.undrawn_prompt());
                assert!(recipient.requests().is_empty());
                let clipped = console.frame;
                send_at(&console, clipped, "\x1b[A", Instant::now() + HISTORY_QUIET);
                send_at(&console, clipped, "\r", Instant::now() + HISTORY_QUIET);
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.undrawn_prompt());
                let Screen::Fullscreen(terminal) = &mut screen.screen else {
                    unreachable!()
                };
                terminal.backend_mut().resize(120, 40);
                deliver(&console, "\x1b[A\r");
                step(&mut shell, &mut console, &mut screen);
                assert_eq!(console.frame, clipped + 1);
                assert_eq!(console.frame, round * 2);
                assert_eq!(
                    shell.conversation.history_frame(),
                    Some(PromptFrame::Visible)
                );
                deliver(&console, "\x1b[A\r");
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal());
                assert!(recipient.requests().is_empty());
            }
        }

        #[test]
        fn turn_keys_frame_launch() {
            let mut console = console();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            deliver(&console, "\x1bO");
            let now = Instant::now();
            send_at(&console, 1, "\x1b[200~\x1b[A\r\x1b[201~", now);
            send_at(&console, 1, "\x1b[B\r", now + Duration::from_millis(150));
            send_at(&console, 1, "\r", now + Duration::from_millis(500));
            console.wake.send(Received::Closed).unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal).unwrap(),
                Answer::Erase(_)
            ));
        }

        #[test]
        fn turn_keys_frame_picker_down() {
            for (prefix, tail) in [("\x1b[", "B"), ("\x1b[1;", "2B"), ("\x1b[1;", "2C")] {
                let mut console = console();
                deliver(&console, &format!("\r{prefix}"));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
                console.first_frame().unwrap();
                deliver(&console, &format!("{tail}x"));
                assert_eq!(
                    console.next(Some(Instant::now())).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char('x'))))
                );
            }
        }

        #[test]
        fn turn_keys_frame_startup_digit() {
            let mut console = console();
            deliver(&console, "\x1b[");
            console.first_frame().unwrap();
            deliver(&console, "13u2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
        }

        #[test]
        fn turn_keys_frame_picker_paste() {
            let mut console = console();
            deliver(&console, "\x1bO");
            console.first_frame().unwrap();
            deliver(&console, "\x1b[200~a\rb\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a\rb".into())))
            );
        }

        #[test]
        fn turn_keys_frame_picker_invalid() {
            for prefix in ["\x1b[1;", "\x1bO", "\x1b"] {
                for (text, key) in [
                    ("é", Key::Char('é')),
                    ("\x1b[B\r", Key::Down),
                    ("\x03", Key::CtrlC),
                ] {
                    let mut console = console();
                    deliver(&console, prefix);
                    console.first_frame().unwrap();
                    deliver(&console, text);
                    assert_eq!(
                        console.next(Some(Instant::now())).unwrap(),
                        Some(Event::Input(Input::Key(key))),
                        "{prefix:?} followed by {text:?}"
                    );
                    if key == Key::Down {
                        assert_eq!(
                            console.next(Some(Instant::now())).unwrap(),
                            Some(Event::Input(Input::Key(Key::Enter)))
                        );
                        assert!(!console.before_prompt());
                    }
                }
            }
        }

        #[test]
        fn turn_keys_frame_picker_expiry() {
            for prefix in ["\x1b", "\x1b[1;", "\x1bO", "\x1b[20"] {
                for queued in [false, true] {
                    let mut console = console();
                    send_at(&console, 0, prefix, Instant::now() - ESCAPE_HOLD * 2);
                    if !queued {
                        assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
                    }
                    console.first_frame().unwrap();
                    console.first_frame().unwrap();
                    deliver(&console, "x");
                    if prefix == "\x1b" {
                        assert_eq!(
                            console.next(None).unwrap(),
                            Some(Event::Input(Input::Key(Key::Esc)))
                        );
                    }
                    assert_eq!(
                        console.next(Some(Instant::now())).unwrap(),
                        Some(Event::Input(Input::Key(Key::Char('x')))),
                        "{prefix:?} queued={queued}"
                    );
                }
            }
        }

        fn across_question(prefix: &str) -> Console {
            let mut console = console();
            deliver(&console, prefix);
            assert!(!console.draw_prompt(|| panic!("early")).unwrap());
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            console
        }

        #[test]
        fn turn_keys_frame_question_fresh() {
            for (prefix, text, input) in [
                ("\x1b[1;", "\x1b[B\r", Input::Key(Key::Down)),
                ("\x1b[1;", "\x03", Input::Key(Key::CtrlC)),
                ("\x1bO", "\x1b", Input::Key(Key::Esc)),
                (
                    "\x1bO",
                    "\x1b[200~a\rb\x1b[201~",
                    Input::Paste("a\rb".into()),
                ),
                ("\x1b[1;", "é", Input::Key(Key::Char('é'))),
            ] {
                let mut console = across_question(prefix);
                deliver(&console, text);
                let until = Instant::now() + ESCAPE_HOLD * 2;
                assert_eq!(
                    console.next(Some(until)).unwrap(),
                    Some(Event::Input(input))
                );
                assert!(!console.before_prompt());
                if text.ends_with('\r') {
                    assert_eq!(
                        console.next(Some(until)).unwrap(),
                        Some(Event::Input(Input::Key(Key::Enter)))
                    );
                    assert!(!console.before_prompt());
                }
            }
        }

        #[test]
        fn turn_keys_frame_question_unicode() {
            let mut console = across_question("\x1b[1;");
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 1, 0));
            units.push(0xde00);
            assert!(reader::send_text(&mut units, &console.wake, 1, 1));
            assert_eq!(
                console.next(Some(Instant::now() + ESCAPE_HOLD)).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_frame_question_expiry() {
            let mut console = across_question("\x1b[1;");
            assert_eq!(
                console
                    .next(Some(Instant::now() + ESCAPE_HOLD * 2))
                    .unwrap(),
                None
            );
            deliver(&console, "x");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_frame_permission_digit() {
            use crate::adapters::input::tui::tests::recorded_permission;
            let mut boot = Boot::default();
            let (mut shell, record) = recorded_permission(&mut boot);
            let mut console = console();
            let mut screen = drawing(40);
            deliver(&console, "\x1b[1;");
            shell.draw_prompt(&mut console, &mut screen).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            shell.draw_prompt(&mut console, &mut screen).unwrap();
            // Complete the old sequence within its hold, then choose Yes once.
            deliver(&console, "1Bx\r");
            take(&mut console, &mut shell);
            assert!(!console.before_prompt());
            assert!(shell.conversation.modal());
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
            shell.take_until(|s| !s.conversation.busy());
            assert_eq!(record.ran(), ["ping -n 1 127.0.0.1"]);
            assert!(record.rules().is_empty());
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
            use crate::adapters::input::tui::{tests::*, Boot};
            use crate::domain::renderer::Renderer;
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
        fn waiting_usage_during_draw() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            shell.conversation.defer_prompt();
            let snapshot = shell.conversation.status_snapshot(
                &shell.workspace,
                &shell.session,
                None,
                Instant::now(),
            );
            shell.conversation.show_usage(snapshot, false);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    send.send(Received::Text(0, "\r1".into(), Read::new(false, false)))
                        .unwrap();
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            take(&mut console, &mut shell);
            take(&mut console, &mut shell);
            assert!(shell.conversation.usage_open());
            assert!(shell.composer.draft().is_empty());
            let first = console.frame;
            let top = shell.conversation.panel_at(80, 10).unwrap();
            send_at(&console, first, "\x1b[<65;2;1M", Instant::now());
            console.progress_drawn().unwrap();
            console.progress_drawn().unwrap();
            let Some(Event::Input(wheel)) = console.next(None).unwrap() else {
                panic!("missing wheel");
            };
            shell.console_input(&console, wheel, Instant::now(), 80, 10);
            let scrolled = shell.conversation.panel_at(80, 10).unwrap();
            assert_eq!(scrolled[1], top[1]);
            assert_ne!(scrolled[3], top[3]);
            send_at(&console, first, "\x1b", Instant::now());
            console.progress_drawn().unwrap();
            close_later(&console);
            take(&mut console, &mut shell);
            assert!(!shell.conversation.usage_open());
        }

        #[test]
        fn interrupt_read_before_deadline_exits_even_after_late_dispatch() {
            let mut boot = Boot::default();
            let (mut shell, _) = history_shell(&mut boot, false);
            let mut console = console();
            let at = Instant::now() - Duration::from_secs(2);
            send_at(&console, 0, "\x03", at);
            assert!(take(&mut console, &mut shell).is_empty());
            shell.composer.expire(Instant::now());
            shell.conversation.show_rewind();
            send_at(&console, 0, "\x03", at + READ_GAP);
            assert_eq!(take(&mut console, &mut shell), [Effect::Exit]);

            // Dispatch back to back, but the actual reads missed the window.
            send_at(&console, 0, "\x03", at);
            send_at(&console, 0, "\x03", at + Duration::from_millis(801));
            assert!(take(&mut console, &mut shell).is_empty());
            assert!(take(&mut console, &mut shell).is_empty());
        }

        #[test]
        fn rewind_and_history_accept_only_early_cancellation() {
            for rewind in [true, false] {
                for key in ["\x1b", "\x03"] {
                    let mut boot = Boot::default();
                    let (mut shell, recipient) = history_shell(&mut boot, false);
                    let mut console = console();
                    if rewind {
                        shell.conversation.show_rewind();
                    } else {
                        shell.conversation.ask_about_saved_account();
                    }
                    for input in [Key::Enter, Key::Char('1')] {
                        shell.console_input(&console, Input::Key(input), Instant::now(), 120, 40);
                        assert!(shell.conversation.modal());
                    }
                    send_at(&console, 0, key, Instant::now());
                    if !rewind {
                        console.history_frame().unwrap();
                    }
                    close_later(&console);
                    take(&mut console, &mut shell);
                    assert!(!shell.conversation.modal());
                    assert!(recipient.requests().is_empty());
                }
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
            assert!(!shell.conversation.modal());
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "11");
            assert_eq!(
                take(&mut console, &mut shell),
                [Effect::History("11".into())]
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

    pub use crossterm::terminal::enable_raw_mode as resume_raw;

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
    const MOUSE_EVENT: u16 = 0x0002;
    const MOUSE_WHEELED: u32 = 0x0004;
    const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;
    const VK_MENU: u16 = 0x12;

    /// INPUT_RECORD with the KEY_EVENT_RECORD layout of the event union.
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
        control_or_event_flags: u32,
    }

    impl InputRecord {
        /// The console host types a character outside the keyboard's reach, such as one outside
        /// the Basic Multilingual Plane in pasted text, as an Alt+numpad sequence whose Alt
        /// key-up record carries it, one UTF-16 unit each.
        fn alt_up(&self) -> bool {
            self.key_down == 0 && self.virtual_key == VK_MENU
        }

        fn wheel(&self, delta: &mut i32, units: &mut Vec<u16>) {
            if self.control_or_event_flags != MOUSE_WHEELED {
                return;
            }
            // The high word of MOUSE_EVENT_RECORD.dwButtonState overlaps
            // wVirtualKeyCode. Preserve fractional notches from precision wheels.
            *delta += i32::from(self.virtual_key as i16);
            while delta.abs() >= 120 {
                let report = if *delta > 0 {
                    "\x1b[<64;1;1M"
                } else {
                    "\x1b[<65;1;1M"
                };
                units.extend(report.encode_utf16());
                *delta -= delta.signum() * 120;
            }
        }
    }

    #[test]
    fn native_wheel_counts_notches_and_ignores_movement() {
        let mut record = InputRecord {
            kind: MOUSE_EVENT,
            control_or_event_flags: MOUSE_WHEELED,
            virtual_key: 60,
            ..Default::default()
        };
        let mut units = Vec::new();
        let mut delta = 0;
        record.wheel(&mut delta, &mut units);
        assert!(units.is_empty());
        record.wheel(&mut delta, &mut units);
        record.virtual_key = -120_i16 as u16;
        record.wheel(&mut delta, &mut units);
        record.control_or_event_flags = 1;
        record.wheel(&mut delta, &mut units);
        assert_eq!(
            String::from_utf16(&units).unwrap(),
            "\x1b[<64;1;1M\x1b[<65;1;1M"
        );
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
        let mut wheel_delta = 0;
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
                        MOUSE_EVENT => record.wheel(&mut wheel_delta, &mut units),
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
        loop {
            // SAFETY: FIONREAD writes a single integer to count.
            if unsafe { libc::ioctl(libc::STDIN_FILENO, libc::FIONREAD, &mut count) } >= 0 {
                return Ok(count as usize);
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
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
            // The editor may have consumed the input that woke poll while
            // this thread was waiting for the reader lock.
            // SAFETY: stdin is the same single pollfd as above.
            if unsafe { libc::poll(&mut stdin, 1, 0) } <= 0 {
                continue;
            }
            let (frame, count) = state.batch(buffer.len());
            // SAFETY: count is bounded by the buffer. Avoid stdin's read-ahead,
            // which would hide unread bytes from FIONREAD.
            let read = unsafe { libc::read(stdin.fd, buffer.as_mut_ptr().cast(), count) };
            if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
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
