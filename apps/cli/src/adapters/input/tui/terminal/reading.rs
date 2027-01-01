//! Console reading: the console while the shell runs, the keys and resizes it reports, and the
//! frames that decide which reads may act on the screen drawn.

use std::collections::VecDeque;
use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::super::keys::{Input, Key, Parser, ESCAPE_HOLD, ONE_GO, REPEAT};
use super::super::view::{COMMAND, PRODUCT};
use super::{
    mode, mouse, progress, reader, title, write, HISTORY_QUIET, PASTE_IDLE, RESET_MOUSE,
    RESET_SHELL_MODES, RESUMED_MODES, RESUME_AFTER, SHELL_MODES, SPARE_ROW,
};
use crate::adapters::output::process;

/// What the console reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Input(Input),
    Resize,
}

/// What the reader thread sends.
pub(super) enum Received {
    Text(u64, String, Read),
    /// A focus record of the Windows console: whether the window got the focus, and when.
    #[cfg_attr(unix, allow(dead_code))] // Unix reports the focus in the text.
    Focus(bool, Instant),
    Boundary,
    /// The console's size changed, and when the reader learnt it.
    #[cfg_attr(unix, allow(dead_code))] // Unix reports resizes through SIGWINCH.
    Resize(Instant),
    #[cfg(unix)]
    Continued,
    Wake,
    Closed,
}

pub(super) struct Read {
    /// When the text was taken from the console, from which a held Escape waits for its rest.
    pub(super) at: Instant,
    /// How long before `at` the console said that it holds input. On a busy machine the console
    /// answers the reader's calls late, and a frame's publication keeps the reader out meanwhile.
    pub(super) waited: Duration,
    /// How much later than that the text can have arrived.
    late: Duration,
    /// As in [`Arrival`].
    stood: bool,
    partial: bool,
    /// Check for a lone new unit before decoding. A retained prefix can
    /// produce a replacement character ahead of an interrupt.
    lone_interrupt: bool,
}

impl Read {
    pub(super) fn new(partial: bool, lone_interrupt: bool) -> Self {
        Self {
            at: Instant::now(),
            waited: Duration::ZERO,
            late: Duration::ZERO,
            stood: false,
            partial,
            lone_interrupt,
        }
    }

    /// The read of input that `came` to the console then.
    pub(super) fn since(mut self, came: Arrival) -> Self {
        self.waited = self.at.saturating_duration_since(came.from);
        self.late = came.by.saturating_duration_since(came.from);
        self.stood = came.stood;
        self
    }

    /// Tells the test's harness of this read of `text`, before the shell gets it.
    pub(super) fn reported(self, text: &str) -> Self {
        process::report_input_read(self.at, text);
        self
    }

    /// When the text arrived at the console, as near as the reader can tell, and never later than
    /// it did where the reader was at work meanwhile.
    fn arrived(&self) -> Instant {
        self.at - self.waited
    }
}

/// When input came to the console: `from` one moment on and `by` another, as the reader cannot
/// tell the moment itself.
#[derive(Clone, Copy)]
pub(super) struct Arrival {
    from: Instant,
    by: Instant,
    /// Whether it stood unread as a later frame was published. It can have come long before the
    /// reader ran, so nobody knows whether that frame was on the screen by then.
    stood: bool,
}

impl Arrival {
    /// Input that woke the reader at `woke`.
    #[cfg(all(test, windows))]
    pub(super) fn at(woke: Instant) -> Self {
        Self {
            from: woke,
            by: woke,
            stood: false,
        }
    }
}

/// Count input still at the OS boundary while excluding reads. A batch already
/// read carries its original frame even if decoding or delivery is delayed.
#[derive(Default)]
pub(super) struct Reader {
    pub(super) frame: u64,
    /// The records that stood unread as a frame was published, oldest first: the frame they came
    /// under, how many, and since when they were counted: they came in before the count, and what
    /// follows them after that moment.
    /// Several frames can follow each other before a busy reader reads.
    unread: VecDeque<(u64, usize, Instant)>,
    pub(super) reset_decoder: bool,
    /// The Console is gone: its reader thread takes no more records.
    closed: bool,
}

impl Reader {
    /// The batch to read of `available` records, or `None` once the Console is gone.
    pub(super) fn next_batch(&self, available: usize) -> Option<(u64, usize)> {
        (!self.closed).then(|| self.batch(available))
    }

    pub(super) fn batch(&self, available: usize) -> (u64, usize) {
        match self.unread.front() {
            Some(&(frame, count, _)) => (frame, available.min(count)),
            None => (self.frame, available),
        }
    }

    /// When the next batch came, which the reader would date `from` one moment on and `by` another.
    /// A reader that a key wakes can run only after a frame was published over that key: what was
    /// counted for the frame came before it.
    pub(super) fn arrival(&self, from: Instant, by: Instant) -> Arrival {
        let counted = self.unread.front().map(|&(.., counted)| counted);
        Arrival {
            from: counted.map_or(from, |counted| from.min(counted)),
            by,
            stood: counted.is_some(),
        }
    }

    /// Since when the input can have arrived that stands unread after a batch of `taken` records.
    /// The batch `came` then and was counted at `counted`, and `more` than it can have stood.
    pub(super) fn rest_since(
        &self,
        taken: usize,
        more: bool,
        came: Arrival,
        counted: Instant,
    ) -> Instant {
        match self.unread.front() {
            _ if !more => counted,
            Some(&(_, count, published)) if taken >= count => published,
            _ => came.from,
        }
    }

    pub(super) fn consumed(&mut self, mut count: usize) {
        while let Some((_, left, _)) = self.unread.front_mut() {
            let taken = count.min(*left);
            *left -= taken;
            count -= taken;
            if *left > 0 {
                break;
            }
            self.unread.pop_front();
        }
    }

    /// The next frame stands from now on, with `available` records still unread, counted since
    /// `counted`.
    pub(super) fn publish(&mut self, available: usize, counted: Instant) {
        let known: usize = self.unread.iter().map(|(_, count, _)| count).sum();
        // The editor reads the same input.
        self.consumed(known.saturating_sub(available));
        if available > known {
            let more = available - known;
            self.unread.push_back((self.frame, more, counted));
        }
        self.frame += 1;
    }
}

#[cfg(unix)]
struct Handler(signal_hook::SigId);

#[cfg(unix)]
impl Drop for Handler {
    fn drop(&mut self) {
        signal_hook::low_level::unregister(self.0);
    }
}

/// The console while the shell runs. Dropping it restores the console.
pub struct Console {
    pub(in super::super) alternate: bool,
    restored: bool,
    modes: mode::Saved,
    pub(super) received: Receiver<Received>,
    pub(super) buffered: VecDeque<Received>,
    following: Option<Received>,
    pub(super) prompt_deadline: Option<Instant>,
    pub(super) history_ready: Option<Instant>,
    /// The dialog of the history frame has options to click: its consent read takes mouse
    /// reports too.
    pub(in super::super) history_clicks: bool,
    #[cfg(test)]
    pub(super) history_frame_time: Option<Instant>,
    #[cfg(unix)]
    resize_flag: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(unix)]
    _resize_handler: Handler,
    #[cfg(unix)]
    _continue_handler: Option<Handler>,
    /// Has the reader thread begin its wait for input anew.
    #[cfg(unix)]
    rewait: Option<std::os::unix::net::UnixStream>,
    pub(super) partial_char: bool,
    pub(super) wake: Sender<Received>,
    pub(super) parser: Parser,
    /// When a held ESC becomes the Escape key.
    held: Option<Instant>,
    pub(super) inputs: VecDeque<Input>,
    pub(super) reader: Arc<Mutex<Reader>>,
    pub(super) available: fn() -> io::Result<usize>,
    /// Startup screens discard older reads. A Turn prompt keeps them for the composer.
    discard_before: u64,
    /// The frame that stood while the last prompt was first drawn. A key read under it may have
    /// been pressed with the prompt already on the screen.
    first_draw: Option<u64>,
    /// Since when the first frame stands that `discard_before` counts from, for a screen that
    /// takes a key typed between then and the frame's publication.
    shown: Option<Instant>,
    /// When the last key was read that reached no screen, because it was split or a dialog was
    /// not taking keys yet.
    pub(in super::super) lost: Option<Instant>,
    pub(in super::super) input_frame: u64,
    pub(in super::super) frame: u64,
    /// When the last text arrived at the console: the time of its keys, by which two presses are
    /// paired. Where the reader cannot tell, this is the earliest it can have been.
    pub(in super::super) last_read: Instant,
    /// How much later it can have been. A pause after a key is counted from there.
    pub(in super::super) read_late: Duration,
    /// When the last text was taken from the console. Input that came in while the read was held
    /// back is in it, so silence starts here.
    pub(super) taken: Instant,
    /// When the reader learnt of the last change of size that was taken up.
    resized: Option<Instant>,
    /// The first Ctrl+C of a start-up dialog, and whether its hint is still shown. The hint goes
    /// with the exit window, but a second press that arrived inside it can still be held back.
    pub(in super::super) dialog_interrupt: Option<(Instant, bool)>,
}

impl Console {
    /// Switches the console input to raw virtual-terminal input, starts reading it, sets the
    /// shell's modes and title, and hides the cursor.
    pub fn open() -> io::Result<Console> {
        #[cfg(windows)]
        crossterm::ansi_support::supports_ansi();
        #[cfg(unix)]
        let resize_flag = Arc::default();
        #[cfg(unix)]
        let resize_handler = Handler(signal_hook::flag::register(
            libc::SIGWINCH,
            Arc::clone(&resize_flag),
        )?);
        // A flag alone cannot wake the reader when the shell has turned
        // canonical input back on. Poll the signal pipe alongside stdin.
        #[cfg(unix)]
        let (continued, notify) = std::os::unix::net::UnixStream::pair()?;
        #[cfg(unix)]
        let rewait = Some(notify.try_clone()?);
        #[cfg(unix)]
        let continue_handler = Handler(signal_hook::low_level::pipe::register(
            libc::SIGCONT,
            notify,
        )?);
        let modes = mode::Saved::raw()?;
        let (wake, received) = mpsc::channel();
        let reader = Arc::default();
        reader::spawn(
            wake.clone(),
            Arc::clone(&reader),
            #[cfg(unix)]
            continued,
        );
        let console = Console {
            alternate: false,
            restored: false,
            modes,
            received,
            buffered: VecDeque::new(),
            following: None,
            prompt_deadline: None,
            history_ready: None,
            history_clicks: false,
            #[cfg(test)]
            history_frame_time: None,
            #[cfg(unix)]
            resize_flag,
            #[cfg(unix)]
            _resize_handler: resize_handler,
            #[cfg(unix)]
            _continue_handler: Some(continue_handler),
            #[cfg(unix)]
            rewait,
            partial_char: false,
            wake,
            parser: Parser::default(),
            held: None,
            inputs: VecDeque::new(),
            reader,
            available: reader::available,
            discard_before: 0,
            first_draw: None,
            shown: None,
            lost: None,
            input_frame: 0,
            frame: 0,
            last_read: Instant::now(),
            read_late: Duration::ZERO,
            taken: Instant::now(),
            resized: None,
            dialog_interrupt: None,
        };
        write(&format!("{}{SHELL_MODES}\x1b[?25l", title(COMMAND)))?;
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
    #[expect(
        clippy::cognitive_complexity,
        reason = "The one wait for input, where deadlines, a held ESC and each kind of message from the reader meet."
    )]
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
            if self.held.is_none() && self.buffered.is_empty() && self.following.is_none() {
                process::report_input_done(
                    self.resized.map_or(self.taken, |at| at.max(self.taken)),
                );
            }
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
                Ok(Received::Text(mut frame, mut text, read)) => {
                    process::take_input_late();
                    let at = read.at;
                    let partial = read.partial;
                    let arrived = read.arrived();
                    let seen = !read.stood && self.shown.is_some_and(|shown| arrived >= shown);
                    if seen && frame + 1 == self.discard_before {
                        frame = self.discard_before;
                    }
                    let gap = arrived.saturating_duration_since(self.taken);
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
                            self.parser.reset();
                        }
                        self.parser.key_read(self.taken);
                        self.buffered.push_front(Received::Text(frame, text, read));
                        return Ok(Some(Event::Input(Input::Key(Key::Esc))));
                    }
                    // Queued fragments can cross the deadline without a receive timeout.
                    if self.history_ready.is_some() && self.held.is_some_and(|until| at >= until) {
                        self.expire_history();
                    }
                    self.last_read = arrived;
                    self.read_late = read.late;
                    self.taken = at;
                    if Parser::interrupts(&text) {
                        process::report_interrupt_read(arrived, read.waited);
                    }
                    if let Some(ready) = self.history_ready {
                        // A focus report is no key: it answers nothing and starts no quiet
                        // period.
                        if self.parser.focus_only(&text, at) {
                            if gap > RESUME_AFTER {
                                self.resume()?;
                            }
                            self.held = None;
                            continue;
                        }
                        // Only consent needs a quiet, fresh read. A cancellation may
                        // already be queued when the dialog or a resize is published.
                        if gap >= PASTE_IDLE && read.lone_interrupt {
                            self.parser.reset();
                        }
                        if !self.parser.pasting()
                            && (Parser::starts_escape(&text) || Parser::interrupts(&text))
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
                            || arrived < ready
                            || (self.held.is_none() && self.parser.continues_history(&text))
                        {
                            self.parser.note_history(&text, at);
                            self.parser.discard_history(&text);
                            self.held = None;
                        } else {
                            if gap > RESUME_AFTER {
                                self.resume()?;
                            }
                            self.input_frame = frame;
                            let reports = (self.history_clicks)
                                .then(|| self.parser.history_mouse(&text, at))
                                .flatten();
                            if let Some(reports) = reports {
                                // No new quiet period: a click's release can follow at once.
                                self.inputs.extend(reports);
                                self.held = (self.parser.holding()).then(|| at + ESCAPE_HOLD);
                                continue;
                            }
                            let key = self.parser.history_key(&text, partial, at);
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
                            // A moving mouse types nothing.
                            if !text.starts_with("\x1b[<") {
                                self.lost = Some(self.read_by());
                            }
                        }
                        continue;
                    }
                    // Only a lone interrupt after silence can abandon a paste.
                    // The interrupt itself belongs to this read, even across a frame.
                    if gap >= PASTE_IDLE && self.parser.pasting() && read.lone_interrupt {
                        self.parser.reset();
                        self.partial_char = false;
                        if text.starts_with(char::REPLACEMENT_CHARACTER) {
                            text.remove(0);
                        }
                    }
                    // Compare read times even when both batches were queued during
                    // a draw. A cutoff never buys a prefix another hold interval. A key begun
                    // before a new screen is dropped; a later frame of the same screen leaves
                    // it whole.
                    let screen = (self.first_draw)
                        .map_or(self.discard_before, |f| f.max(self.discard_before));
                    if self.parser.prefix()
                        && (frame < self.discard_before
                            || self.input_frame < screen && screen <= frame)
                    {
                        self.lost = Some(self.read_by());
                        if self.held.is_some_and(|until| at >= until) {
                            self.parser.reset();
                        } else {
                            let used = self.parser.finish_prefix(&text, at);
                            text.drain(..used);
                            if self.parser.prefix() && partial {
                                // The decoder has already seen a non-ASCII unit.
                                // Its character starts in this read, not the prefix's.
                                self.parser.reset();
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
                        // The first frame was being written: its reader may have seen it, so
                        // no move of the focus is lost, and nothing is answered.
                        let shown =
                            self.first_draw == Some(frame) && frame + 1 == self.discard_before;
                        for input in self.parser.push_waiting(&text, at) {
                            if input.cancels() || shown && input.moves() {
                                self.inputs.push_back(input);
                            } else if input.types() {
                                self.lost = Some(self.read_by());
                            }
                        }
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
                Ok(Received::Focus(gained, at)) => self.parser.focus(gained, at),
                Ok(Received::Resize(at)) => {
                    self.resized = Some(at);
                    return Ok(Some(Event::Resize));
                }
                #[cfg(unix)]
                Ok(Received::Continued) => {
                    if self.modes.continued()? {
                        // On macOS, a key typed in line mode does not wake a wait that began
                        // before raw mode, and would stay unread until the next key.
                        if let Some(mut reader) = self.rewait.as_ref() {
                            io::Write::write_all(&mut reader, &[reader::REWAIT])?;
                        }
                        self.resume()?;
                        return Ok(Some(Event::Resize));
                    }
                }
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
                            self.parser.reset();
                            self.held = None;
                            self.lost = Some(self.read_by());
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
        self.history_ready = Some(self.taken + HISTORY_QUIET);
    }

    /// All queued inputs share a read, including a split input's first read.
    pub fn before_prompt(&self) -> bool {
        self.input_frame < self.frame
    }

    /// A cutoff keeps queued Escape and Ctrl+C only so they can cancel.
    pub fn before_cutoff(&self) -> bool {
        self.input_frame < self.discard_before
    }

    /// Only input arriving after the first frame may act on this screen.
    pub fn first_frame(&mut self) -> io::Result<()> {
        self.cutoff(self.available)
    }

    /// As [`Self::first_frame`], right after the frame was written that [`Self::begin_prompt`]
    /// announced: a key that arrives from now on acts on it, also before it is published. One that
    /// nobody has read by then does not: it can have been typed before the frame stood.
    pub fn first_frame_shown(&mut self) -> io::Result<()> {
        let shown = Instant::now();
        self.first_frame()?;
        self.shown = Some(shown);
        Ok(())
    }

    /// Windows reports resize records in the input stream. On Unix a
    /// SIGWINCH can be the only trace of a shrink followed by a restore.
    pub fn take_resize(&self) -> bool {
        #[cfg(unix)]
        {
            self.resize_flag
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
        self.history_clicks = false;
    }

    pub(super) fn cutoff(
        &mut self,
        available: impl FnOnce() -> io::Result<usize>,
    ) -> io::Result<()> {
        self.publish(available, true)?;
        self.discard_before = self.frame;
        self.shown = None;
        let dropped = |input: &Input| input.types() && !input.cancels();
        if self.inputs.iter().any(dropped) {
            self.lost = Some(self.read_by());
        }
        self.inputs.retain(Input::cancels);
        self.parser.discard();
        self.partial_char = false;
        Ok(())
    }

    /// Publish immediately after output, under the same lock as both OS readers.
    /// Unread records stay on the previous side. Only a screen that discards
    /// that input also discards a character split across the boundary.
    pub(super) fn publish(
        &mut self,
        available: impl FnOnce() -> io::Result<usize>,
        reset_decoder: bool,
    ) -> io::Result<()> {
        let mut reader = self.reader.lock().unwrap();
        let counted = Instant::now();
        reader.publish(available()?, counted);
        reader.reset_decoder |= reset_decoder;
        self.frame = reader.frame;
        Ok(())
    }

    /// The first frame of a prompt is about to be written. What was read or stands unread by now
    /// was typed before anybody saw the prompt; what comes until the frame is published may
    /// answer to it.
    pub fn begin_prompt(&mut self) -> io::Result<()> {
        self.publish(self.available, false)?;
        self.first_draw = Some(self.frame);
        Ok(())
    }

    /// The latest that the last key can have been typed.
    pub fn read_by(&self) -> Instant {
        self.last_read + self.read_late
    }

    /// Whether a key typed in one go with the last one reached no screen.
    pub fn lost_in_one_go(&self) -> bool {
        self.lost.is_some_and(|at| self.last_read < at + ONE_GO)
    }

    /// The last key was an answer that was not taken so: held down, it makes no pause.
    pub fn held_back(&mut self) {
        let lost = (self.read_by() + REPEAT).checked_sub(ONE_GO);
        self.lost = self.lost.max(lost);
    }

    /// The cell of the wheel's last report, by row and column.
    pub fn wheel(&self) -> Option<(usize, usize)> {
        self.parser.wheel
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

    /// Draws the first frame of a prompt.
    #[cfg(all(test, windows))]
    pub fn draw_prompt(&mut self, draw: impl FnOnce() -> io::Result<()>) -> io::Result<bool> {
        self.redraw_prompt(true, draw)
    }

    /// Bound the initial drain at arrival. Only publication after draw transfers focus, unless
    /// the prompt had it before: its `first` frame is written by itself.
    pub fn redraw_prompt(
        &mut self,
        first: bool,
        draw: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<bool> {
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
        if first {
            self.begin_prompt()?;
        }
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
        let mouse = if self.alternate { mouse() } else { "" };
        write(&format!("{RESUMED_MODES}{mouse}"))
    }

    /// Both readers wait outside this lock and take it before the OS read.
    /// Keep the event loop here until the child exits, including on a failed launch.
    pub fn with_editor(&mut self, run: impl FnOnce() -> io::Result<i32>) -> io::Result<i32> {
        let reader = self.reader.lock().unwrap();
        write(concat!(
            "\x1b[?1004l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l",
            "\x1b[?2004l\x1b[?2031l\x1b[<u\x1b[?25h\x1b[2J\x1b[H"
        ))?;
        self.modes.cooked();
        let result = run();
        let raw = mode::resume_raw();
        let mouse = if self.alternate { mouse() } else { "" };
        write(&format!(
            "\x1b[2J\x1b[H\x1b[?25l\x1b[>5u\x1b[?2031h\x1b[?2004h{mouse}\x1b[?1004h"
        ))?;
        raw?;
        drop(reader);
        // Discard queued keys and unread input left by the editor. Neither
        // should act on the draft or approve a plan after the handoff.
        self.first_frame()?;
        result
    }

    /// Enters the alternate screen, clears it, turns on mouse reporting and names the title after
    /// the product, which the shell then marks with its glyph.
    pub fn enter_alternate(&mut self) -> io::Result<()> {
        self.alternate = true;
        write(&format!(
            "\x1b[?1049h\x1b[2J{}{}\x1b[?25l",
            mouse(),
            title(PRODUCT)
        ))
    }

    /// Turns off mouse reporting and returns to the main screen, where the cursor is back where
    /// it was before the alternate screen.
    pub fn leave_alternate(&mut self) -> io::Result<()> {
        self.alternate = false;
        write(&format!("{RESET_MOUSE}\x1b[?1049l"))
    }

    /// Resets the input modes as an exit does, while the main screen is handed over to the
    /// fullscreen renderer (fixtures/terminal/kept-classic-frame-after-tui.json).
    pub fn reset_modes(&self) -> io::Result<()> {
        write(&format!("{RESET_MOUSE}{RESET_SHELL_MODES}"))
    }

    /// Sets the shell's input modes again, as a launch does.
    pub fn set_modes(&self) -> io::Result<()> {
        write(SHELL_MODES)
    }

    /// Names the title after the product on the main screen and hides the cursor, which a
    /// dropped ratatui terminal shows.
    pub fn start_inline(&self) -> io::Result<()> {
        write(&format!("{}\x1b[?25l", title(PRODUCT)))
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

    /// Gives the terminal back, then writes `block` where the shell's screen began: from the
    /// main screen's cursor after the alternate screen, and from the next row below what the
    /// shell drew inline (fixtures/background/slash-background-120x40.json, `bg-exit`).
    pub fn close_with_block(&mut self, block: &str) -> io::Result<()> {
        let inline = !self.alternate;
        self.restore()?;
        let mut text = String::new();
        if inline {
            text.push_str("\r\n");
        }
        text.push_str(&block.replace('\n', "\r\n"));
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
        text.push_str(&format!(
            "\x1b[?25h{RESET_SHELL_MODES}{}{}",
            progress::at_exit(),
            title("")
        ));
        // The fullscreen exit resets the mouse modes a second time on the main screen,
        // even with reporting disabled (mouse-selection-120x40.json, vars-off).
        if self.alternate {
            text.push_str(RESET_MOUSE);
            text.push_str("\x1b[?1016l");
        }
        let written = write(&text);
        self.modes.cooked();
        written
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // The reader thread waits for input it can no longer deliver. It must leave that input
        // to whoever reads the console next, such as an attached Client after the agent view.
        self.reader
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .closed = true;
        let _ = self.restore();
        self.modes.restore();
    }
}

#[cfg(test)]
pub(super) fn console() -> Console {
    let (wake, received) = mpsc::channel();
    #[cfg(unix)]
    let resize_flag = Arc::default();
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
        history_clicks: false,
        history_frame_time: None,
        #[cfg(unix)]
        _resize_handler: Handler(
            signal_hook::flag::register(libc::SIGWINCH, Arc::clone(&resize_flag)).unwrap(),
        ),
        #[cfg(unix)]
        _continue_handler: None,
        #[cfg(unix)]
        rewait: None,
        #[cfg(unix)]
        resize_flag,
        partial_char: false,
        wake,
        parser: Parser::default(),
        held: None,
        inputs: VecDeque::new(),
        reader: Arc::default(),
        available: || Ok(0),
        discard_before: 0,
        first_draw: None,
        shown: None,
        lost: None,
        input_frame: 0,
        frame: 0,
        last_read: Instant::now(),
        read_late: Duration::ZERO,
        taken: Instant::now(),
        resized: None,
        dialog_interrupt: None,
    }
}

/// The reader thread of a Console outlives it, waiting for input. Once the Console is gone it
/// takes none: an attached Client reads the same input again after the agent view closes.
#[cfg(test)]
#[test]
fn a_dropped_consoles_reader_takes_no_input() {
    let console = console();
    let reader = Arc::clone(&console.reader);
    assert_eq!(reader.lock().unwrap().next_batch(5), Some((0, 5)));
    drop(console);
    assert_eq!(reader.lock().unwrap().next_batch(5), None);
}

/// What a batch leaves unread came in after the frame that parts the two was counted, and what
/// comes after a batch that took all came in after that was counted.
#[cfg(test)]
#[test]
fn the_rest_of_a_batch_arrived_after_what_parts_them() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut reader = Reader::default();
    reader.publish(2, at(100));
    let came = reader.arrival(at(50), at(300));
    assert_eq!(reader.next_batch(3), Some((0, 2)));
    assert_eq!(reader.rest_since(2, true, came, at(300)), at(100));
    reader.consumed(2);
    let came = reader.arrival(at(100), at(400));
    assert_eq!(reader.next_batch(1), Some((1, 1)));
    assert_eq!(reader.rest_since(1, false, came, at(500)), at(500));
    // A reader that the first key woke, and that ran only after the next frame was counted.
    reader.publish(1, at(600));
    let came = reader.arrival(at(700), at(800));
    assert_eq!((came.from, came.by), (at(600), at(800)));
    assert_eq!(reader.next_batch(2), Some((1, 1)));
    assert_eq!(reader.rest_since(1, true, came, at(800)), at(600));
}

#[cfg(test)]
pub(in super::super) fn scripted(answer: &str) -> Console {
    let mut console = console();
    // The first frame discards reads made before the question appeared.
    if !answer.is_empty() {
        // An ignored NUL ends the parser's hold on a lone Escape before EOF.
        console.buffered.push_back(Received::Text(
            2,
            format!("{answer}\0"),
            Read::new(false, false),
        ));
    }
    console.buffered.push_back(Received::Closed);
    console
}
