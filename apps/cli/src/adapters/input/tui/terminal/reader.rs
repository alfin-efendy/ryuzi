//! The thread that reads the console input.

use std::sync::{Arc, Mutex};

use super::super::keys::is_interrupt;
use super::reading::{Read, Reader, Received};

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

    use super::{Arc, Mutex, Reader, Received};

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
            woke: Instant,
        ) -> bool {
            send_since(units, sender, frame, prefix, woke)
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
            assert!(record.focus(&mut units, &sender, 3, 0, Instant::now()));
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
            let woke = Instant::now();
            let mut state = reader.lock().unwrap();
            let Ok(count) = available() else { return };
            let Some((frame, mut remaining)) = state.next_batch(count) else {
                return;
            };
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
                        FOCUS_EVENT => {
                            let sent = record.focus(&mut units, sender, frame, prefix, woke);
                            prefix = units.len();
                            if !sent {
                                return;
                            }
                        }
                        WINDOW_BUFFER_SIZE_EVENT => {
                            let text_sent = send_since(&mut units, sender, frame, prefix, woke);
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
            if !send_since(&mut units, sender, frame, prefix, woke) {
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
        send_since(units, sender, frame, prefix, Instant::now())
    }

    /// Sends the complete characters of `units`, which woke the reader at `woke`, and keeps a
    /// trailing high surrogate. `false` once nobody receives.
    pub(in super::super) fn send_since(
        units: &mut Vec<u16>,
        sender: &Sender<Received>,
        frame: u64,
        prefix: usize,
        woke: Instant,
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
            .since(woke)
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
    use std::io;
    use std::sync::mpsc::Sender;
    use std::thread;
    use std::time::Instant;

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
            let woke = Instant::now();
            let mut state = reader.lock().unwrap();
            // The editor may have consumed the input that woke poll while
            // this thread was waiting for the reader lock.
            // SAFETY: stdin is the same single pollfd as above.
            if unsafe { libc::poll(&mut stdin, 1, 0) } <= 0 {
                continue;
            }
            let Some((frame, count)) = state.next_batch(buffer.len()) else {
                return;
            };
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
            let read = super::Read::new(
                !pending.is_empty(),
                std::str::from_utf8(&buffer[..read as usize]).is_ok_and(super::is_interrupt),
            )
            .since(woke)
            .reported(&text);
            if sender.send(Received::Text(frame, text, read)).is_err() {
                return;
            }
        }
    }
}
