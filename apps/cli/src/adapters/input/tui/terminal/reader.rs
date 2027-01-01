//! The thread that reads the console input.

use std::sync::{Arc, Mutex};

use super::super::keys::is_interrupt;
#[cfg(windows)]
use super::reading::Arrival;
use super::reading::{Read, Reader, Received};

#[cfg(unix)]
pub(super) use other::REWAIT;
#[cfg(not(windows))]
pub(super) use other::{available, spawn};
#[cfg(windows)]
pub(super) use windows::{available, spawn};
#[cfg(all(windows, test))]
pub(super) use windows::{send_since, send_text};

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::sync::mpsc::Sender;
    use std::thread;
    use std::time::Instant;

    use super::{Arc, Arrival, Mutex, Reader, Received};

    const KEY_EVENT: u16 = 0x0001;
    const MOUSE_EVENT: u16 = 0x0002;
    const MOUSE_WHEELED: u32 = 0x0004;
    const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;
    const FOCUS_EVENT: u16 = 0x0010;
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

        /// Sends a focus record after the text read before it. Its first field, whether the
        /// window got the focus, lies where a key record has `key_down`.
        fn focus(
            &self,
            units: &mut Vec<u16>,
            sender: &Sender<Received>,
            frame: u64,
            prefix: usize,
            came: Arrival,
        ) -> bool {
            send_since(units, sender, frame, prefix, came)
                && sender
                    .send(Received::Focus(self.key_down != 0, Instant::now()))
                    .is_ok()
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

    /// A focus record reaches the shell in the order of the text around it.
    #[test]
    fn a_focus_record_is_sent_after_the_text_read_before_it() {
        for gained in [false, true] {
            let (sender, received) = std::sync::mpsc::channel();
            let mut units: Vec<u16> = "a".encode_utf16().collect();
            let record = InputRecord {
                kind: FOCUS_EVENT,
                key_down: i32::from(gained),
                ..Default::default()
            };
            assert!(record.focus(&mut units, &sender, 3, 0, Arrival::at(Instant::now())));
            assert!(units.is_empty());
            let text = received.try_recv();
            assert!(
                matches!(&text, Ok(Received::Text(3, text, _)) if text == "a"),
                "the text comes first"
            );
            assert!(
                matches!(received.try_recv(), Ok(Received::Focus(focus, _)) if focus == gained),
                "{gained}"
            );
        }
    }

    /// A console that holds the key `a`. `b` is typed while it answers one call for as long as a
    /// busy machine takes.
    #[cfg(test)]
    struct Busy {
        keys: std::cell::RefCell<Vec<u16>>,
        next: std::cell::Cell<Option<u16>>,
        when: When,
        typed: std::cell::Cell<Instant>,
    }

    /// When `b` is typed.
    #[cfg(test)]
    enum When {
        /// As the console begins to hand over `a`.
        Taken,
        /// Before the console has counted `a`.
        Counted,
        /// While the reader waits. A frame is published before the reader that it wakes runs.
        Waiting(Arc<Mutex<Reader>>),
    }

    #[cfg(test)]
    impl Busy {
        const CALL: std::time::Duration = std::time::Duration::from_millis(60);

        fn new(when: When) -> Self {
            Self {
                keys: vec![u16::from(b'a')].into(),
                next: Some(u16::from(b'b')).into(),
                when,
                typed: Instant::now().into(),
            }
        }

        fn type_next(&self) {
            if let Some(unit) = self.next.take() {
                self.typed.set(Instant::now());
                self.keys.borrow_mut().push(unit);
            }
        }
    }

    #[cfg(test)]
    impl Records for Busy {
        fn wait(&self, milliseconds: u32) -> io::Result<bool> {
            let empty = self.keys.borrow().is_empty();
            if !empty || milliseconds != INFINITE {
                return Ok(!empty);
            }
            let (When::Waiting(reader), true) = (&self.when, self.next.get().is_some()) else {
                return Err(io::ErrorKind::UnexpectedEof.into());
            };
            self.type_next();
            reader.lock().unwrap().publish(1, Instant::now());
            // It was typed by now.
            self.typed.set(Instant::now());
            thread::sleep(Self::CALL);
            Ok(true)
        }

        fn count(&self) -> io::Result<usize> {
            if matches!(self.when, When::Counted) {
                thread::sleep(Self::CALL);
                self.type_next();
            }
            Ok(self.keys.borrow().len())
        }

        fn take(&self, records: &mut [InputRecord]) -> io::Result<usize> {
            for (record, unit) in records.iter_mut().zip(self.keys.borrow_mut().drain(..)) {
                *record = InputRecord {
                    kind: KEY_EVENT,
                    key_down: 1,
                    unit,
                    ..Default::default()
                };
            }
            if matches!(self.when, When::Taken) {
                self.type_next();
                thread::sleep(Self::CALL);
            }
            Ok(records.len())
        }
    }

    /// A key typed while the batch before it is handled is dated no later than it was typed, and
    /// not before that batch.
    #[test]
    fn a_key_typed_while_the_batch_before_it_is_read_is_not_dated_late() {
        use crate::adapters::input::tui::keys::{Input, Key};
        use crate::adapters::input::tui::terminal::{reading, Event};
        let mut console = reading::console();
        let started = Instant::now();
        let busy = Busy::new(When::Taken);
        read(&busy, &console.wake, &console.reader);
        for key in ['a', 'b'] {
            let read = console.next(None).unwrap();
            assert_eq!(read, Some(Event::Input(Input::Key(Key::Char(key)))));
            assert!(console.last_read >= started, "{key}");
        }
        let late = console.last_read.checked_duration_since(busy.typed.get());
        assert_eq!(late.unwrap_or_default(), std::time::Duration::ZERO);
    }

    /// A key that woke the reader is dated no later than a frame published over it, though the
    /// reader ran only after that: it answers nothing that the frame was the first to show.
    #[test]
    fn a_key_typed_before_a_frame_is_not_dated_late_by_a_reader_that_runs_after_it() {
        let mut console = crate::adapters::input::tui::terminal::reading::console();
        let busy = Busy::new(When::Waiting(Arc::clone(&console.reader)));
        read(&busy, &console.wake, &console.reader);
        for _ in ["a", "b"] {
            console.next(None).unwrap();
        }
        assert!(console.last_read <= busy.typed.get());
        assert!(console.read_by() >= busy.typed.get());
        assert_eq!(console.input_frame, 0);
    }

    /// A key that comes between the reader's wake and its count is read with the one that woke it.
    /// A pause after the two is counted from the later one, not from the wake.
    #[test]
    fn a_pause_after_a_batch_starts_no_sooner_than_its_last_key() {
        let mut console = crate::adapters::input::tui::terminal::reading::console();
        let busy = Busy::new(When::Counted);
        read(&busy, &console.wake, &console.reader);
        console.next(None).unwrap();
        assert!(console.queued(), "both keys are in one read");
        let typed = busy.typed.get();
        assert!(console.last_read <= typed);
        let early = typed.saturating_duration_since(console.read_by());
        assert_eq!(early, std::time::Duration::ZERO);
    }

    const INFINITE: u32 = 0xFFFF_FFFF;
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 258;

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

    /// What the reader's loop asks of the console input.
    trait Records {
        /// Whether records stand unread, waiting for them for `milliseconds` at most.
        fn wait(&self, milliseconds: u32) -> io::Result<bool>;
        fn count(&self) -> io::Result<usize>;
        /// Reads into `records`, and how many.
        fn take(&self, records: &mut [InputRecord]) -> io::Result<usize>;
    }

    /// The process's console input handle.
    struct Handle(*mut c_void);

    impl Records for Handle {
        fn wait(&self, milliseconds: u32) -> io::Result<bool> {
            // SAFETY: the handle is the process's console input.
            match unsafe { WaitForSingleObject(self.0, milliseconds) } {
                WAIT_OBJECT_0 => Ok(true),
                WAIT_TIMEOUT => Ok(false),
                _ => Err(io::Error::last_os_error()),
            }
        }

        fn count(&self) -> io::Result<usize> {
            available()
        }

        fn take(&self, records: &mut [InputRecord]) -> io::Result<usize> {
            let mut read = 0;
            let length = records.len() as u32;
            // SAFETY: the buffer holds `length` records and `read` is valid for writes.
            let ok = unsafe { ReadConsoleInputW(self.0, records.as_mut_ptr(), length, &mut read) };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(read as usize)
        }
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
            read(&Handle(console as *mut c_void), &sender, &reader);
            let _ = sender.send(Received::Closed);
        });
    }

    /// Waits until the console input holds records, then reads all it holds. A read that waits
    /// inside `ReadConsoleInputW` is answered as soon as the first key of a write arrives; one
    /// made after the wait finds every key of the write, so text typed in one write is read, and
    /// drawn, at once, as on the comparator (fixtures/terminal/exit-paths.json: no command menu
    /// for '/tui fullscreen' typed in one write).
    fn read(console: &impl Records, sender: &Sender<Received>, reader: &Mutex<Reader>) {
        let mut records = [InputRecord::default(); 128];
        let mut wheel_delta = 0;
        // A high surrogate whose low half has not arrived yet.
        let mut units: Vec<u16> = Vec::new();
        // What stands unread when the reader comes back to its wait came in since then.
        let mut since = Instant::now();
        loop {
            let Ok(stood) = console.wait(0) else { return };
            if !stood && !console.wait(INFINITE).unwrap_or(false) {
                return;
            }
            // A key that wakes the reader comes now, one that stood there already came at some
            // moment since the last batch was counted.
            let from = if stood { since } else { Instant::now() };
            let mut state = reader.lock().unwrap();
            let counted = Instant::now();
            let Ok(count) = console.count() else { return };
            // More can have joined it while the reader waited for the lock and for the count.
            let came = state.arrival(from, Instant::now());
            let Some((frame, mut remaining)) = state.next_batch(count) else {
                return;
            };
            if frame == state.frame && std::mem::take(&mut state.reset_decoder) {
                units.clear();
            }
            since = state.rest_since(remaining, remaining < count, came, counted);
            let mut prefix = units.len();
            while remaining > 0 {
                let length = remaining.min(records.len());
                let read = match console.take(&mut records[..length]) {
                    Ok(read) if read > 0 => read,
                    _ => return,
                };
                remaining -= read;
                state.consumed(read);
                for record in &records[..read] {
                    match record.kind {
                        KEY_EVENT
                            if record.unit != 0 && (record.key_down != 0 || record.alt_up()) =>
                        {
                            let repeat = usize::from(record.repeat.max(1));
                            units.extend(std::iter::repeat_n(record.unit, repeat));
                        }
                        MOUSE_EVENT => record.wheel(&mut wheel_delta, &mut units),
                        FOCUS_EVENT => {
                            let sent = record.focus(&mut units, sender, frame, prefix, came);
                            prefix = units.len();
                            if !sent {
                                return;
                            }
                        }
                        WINDOW_BUFFER_SIZE_EVENT => {
                            let text_sent = send_since(&mut units, sender, frame, prefix, came);
                            let at = Instant::now();
                            crate::adapters::output::process::report_input_read(at, "");
                            let sent = text_sent && sender.send(Received::Resize(at)).is_ok();
                            prefix = units.len();
                            if !sent {
                                return;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if !send_since(&mut units, sender, frame, prefix, came) {
                return;
            }
        }
    }

    /// [`send_since`] for text that no call held back.
    #[cfg(test)]
    pub(in super::super) fn send_text(
        units: &mut Vec<u16>,
        sender: &Sender<Received>,
        frame: u64,
        prefix: usize,
    ) -> bool {
        send_since(units, sender, frame, prefix, Arrival::at(Instant::now()))
    }

    /// Sends the complete characters of `units`, which `came` to the console then, and keeps a
    /// trailing high surrogate. `false` once nobody receives.
    pub(in super::super) fn send_since(
        units: &mut Vec<u16>,
        sender: &Sender<Received>,
        frame: u64,
        prefix: usize,
        came: Arrival,
    ) -> bool {
        let keep = match units.last() {
            Some(unit) if (0xD800..0xDC00).contains(unit) => units.len() - 1,
            _ => units.len(),
        };
        if units.len() == prefix {
            return true;
        }
        let lone_interrupt = super::is_interrupt(&String::from_utf16_lossy(&units[prefix..]));
        let text = String::from_utf16_lossy(&units[..keep]);
        units.drain(..keep);
        let read = super::Read::new(!units.is_empty(), lone_interrupt)
            .since(came)
            .reported(&text);
        sender.send(Received::Text(frame, text, read)).is_ok()
    }
}

#[cfg(any(not(windows), test))]
pub(super) fn decode_utf8(pending: &mut Vec<u8>) -> String {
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
mod other {
    use std::io::{self, Read};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::Sender;
    use std::thread;
    use std::time::Instant;

    use super::{Arc, Mutex, Reader, Received};

    /// The byte that only ends the reader's wait. The handler of SIGCONT writes another one.
    pub const REWAIT: u8 = 0;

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

    pub fn spawn(sender: Sender<Received>, reader: Arc<Mutex<Reader>>, continued: UnixStream) {
        thread::spawn(move || {
            read(&sender, &reader, continued);
            let _ = sender.send(Received::Closed);
        });
    }

    fn read(sender: &Sender<Received>, reader: &Mutex<Reader>, mut continued: UnixStream) {
        let mut buffer = [0u8; 1024];
        let mut pending = Vec::new();
        let input = |fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: both descriptors stay open for the life of this reader.
        let poll = |fds: &mut [libc::pollfd], timeout| unsafe {
            libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout)
        };
        let mut fds = [input(libc::STDIN_FILENO), input(continued.as_raw_fd())];
        // What stands unread when the reader comes back to its wait came in since then.
        let mut since = Instant::now();
        loop {
            let stood = poll(&mut fds, 0) > 0;
            if !stood && poll(&mut fds, -1) < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            if fds[1].revents != 0 {
                let mut bytes = [REWAIT; 64];
                match continued.read(&mut bytes) {
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    // The end of the Console closes both writers.
                    Ok(0) | Err(_) => return,
                    Ok(_) => {
                        let signalled = bytes.iter().any(|&byte| byte != REWAIT);
                        if signalled && sender.send(Received::Continued).is_err() {
                            return;
                        }
                        continue;
                    }
                }
            }
            // As in the Windows reader.
            let from = if stood { since } else { Instant::now() };
            let mut state = reader.lock().unwrap();
            // The editor may have consumed the input that woke poll while
            // this thread was waiting for the reader lock.
            if poll(&mut fds[..1], 0) <= 0 {
                continue;
            }
            let Some((frame, count)) = state.next_batch(buffer.len()) else {
                return;
            };
            let counted = Instant::now();
            // SAFETY: count is bounded by the buffer. Avoid stdin's read-ahead,
            // which would hide unread bytes from FIONREAD.
            let read = unsafe { libc::read(fds[0].fd, buffer.as_mut_ptr().cast(), count) };
            if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            if read <= 0 {
                return;
            }
            let came = state.arrival(from, Instant::now());
            // A read that got all it asked for can have left more.
            since = state.rest_since(count, read as usize == count, came, counted);
            state.consumed(read as usize);
            if frame == state.frame && std::mem::take(&mut state.reset_decoder) {
                pending.clear();
            }
            pending.extend_from_slice(&buffer[..read as usize]);
            let text = super::decode_utf8(&mut pending);
            let read = super::Read::new(
                !pending.is_empty(),
                std::str::from_utf8(&buffer[..read as usize]).is_ok_and(super::is_interrupt),
            )
            .since(came)
            .reported(&text);
            if sender.send(Received::Text(frame, text, read)).is_err() {
                return;
            }
        }
    }
}
