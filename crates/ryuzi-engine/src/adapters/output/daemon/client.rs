//! `attach` on the Client's console (ticket f12-background-and-delegated-work/18): the console
//! made raw, the Session's own screen drawn from the service's frames with the Session's modes,
//! the keys passed on as the terminal sends them, Ctrl+Z leaving the Session running, and the
//! terminal given back (fixtures/background/attach-120x40.json).

use std::fs::File;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle, ReadConsoleInputW, SetConsoleMode,
    CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, DISABLE_NEWLINE_AUTO_RETURN,
    ENABLE_VIRTUAL_TERMINAL_INPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, ENABLE_WINDOW_INPUT,
    INPUT_RECORD, KEY_EVENT, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, WINDOW_BUFFER_SIZE_EVENT,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

use super::modes::Modes;
use super::pipe::Connection;
use super::terminal::{frame, Frames, ENDED, INPUT, OUTPUT, REPLACED, RESIZE};
use super::{Attached, Holder, Keys, Profile, Wake};

/// An input that comes this long after the Client's previous one, or after its start, is preceded
/// by the Session's modes (chunk-yw9syv6a.js, the stdin handler, and chunk-h49vmghb.js `JOr`).
const RESEND_AFTER: Duration = Duration::from_millis(5000);
/// How long the Client waits for the service's answer.
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// How long the Client waits for a stopped Session's worker to start.
const WAKE_WAIT: Duration = Duration::from_secs(15);

/// The size of the Client's console window: its columns and rows.
fn size() -> Option<(u16, u16)> {
    // SAFETY: the standard handle needs no closing; the structure is written by the call.
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(output, &mut info) == 0 {
            return None;
        }
        let window = info.srWindow;
        let columns = u16::try_from(window.Right - window.Left + 1).ok()?;
        let rows = u16::try_from(window.Bottom - window.Top + 1).ok()?;
        Some((columns, rows))
    }
}

/// Sends `message` on the profile's control pipe to the service the lock names, and returns the
/// connection with its answer read.
fn ask(
    profile: &Profile,
    mut message: Value,
    wait: Duration,
) -> Result<(File, Frames, Value), Wake> {
    let holder = Holder::read(profile)
        .filter(Holder::alive)
        .ok_or(Wake::Unavailable)?;
    let keys = Keys::load(profile).map_err(|error| Wake::Refused(error.to_string()))?;
    let deadline = Instant::now() + wait;
    let mut connection =
        Connection::connect(&keys.pipe("control"), deadline).map_err(|_| Wake::Unavailable)?;
    connection.verify(&holder).map_err(|_| Wake::Unavailable)?;
    message["proto"] = 1.into();
    message["auth"] = keys.control.clone().into();
    connection.send(&message).map_err(|_| Wake::Unavailable)?;
    let mut file = connection.into_file();
    let mut frames = Frames::default();
    let line = frames
        .line(&mut file, deadline)
        .map_err(|error| Wake::Refused(error.to_string()))?;
    let answer = serde_json::from_str(&line).map_err(|_| Wake::Unavailable)?;
    Ok((file, frames, answer))
}

/// `wake`: asks the service to start the stopped Session `short` again at the Client's size.
pub fn wake(profile: &Profile, short: &str) -> Result<(), Wake> {
    let (columns, rows) = size().unwrap_or((120, 30));
    let message = json!({"op": "wake", "short": short, "cols": columns, "rows": rows});
    let (_, _, answer) = ask(profile, message, WAKE_WAIT)?;
    match (answer["ok"].as_bool(), answer["code"].as_str()) {
        (Some(true), _) if answer["op"] == "wake" => Ok(()),
        (_, Some("EEXITING")) => Err(Wake::Unavailable),
        _ => Err(Wake::Refused(
            answer["error"]
                .as_str()
                .unwrap_or("the background service refused it")
                .to_owned(),
        )),
    }
}

/// The console's input and output modes as they were, given back when dropped.
struct Raw {
    input: HANDLE,
    output: HANDLE,
    input_mode: CONSOLE_MODE,
    output_mode: CONSOLE_MODE,
}

impl Raw {
    /// Makes the console raw as the shell does: keys come as the terminal's own sequences and
    /// size changes as records, with no line editing, no echo and no Ctrl+C signal, and the
    /// output takes escape sequences. With virtual-terminal input the console host passes the
    /// Session's mouse modes on to the terminal.
    fn start() -> Option<Raw> {
        // SAFETY: the standard handles need no closing; the modes are written by the calls.
        unsafe {
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let output = GetStdHandle(STD_OUTPUT_HANDLE);
            let (mut input_mode, mut output_mode) = (0, 0);
            if GetConsoleMode(input, &mut input_mode) == 0
                || GetConsoleMode(output, &mut output_mode) == 0
            {
                return None;
            }
            let raw = Raw {
                input,
                output,
                input_mode,
                output_mode,
            };
            let made = SetConsoleMode(input, ENABLE_WINDOW_INPUT | ENABLE_VIRTUAL_TERMINAL_INPUT)
                != 0
                && SetConsoleMode(
                    output,
                    output_mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING | DISABLE_NEWLINE_AUTO_RETURN,
                ) != 0;
            made.then_some(raw)
        }
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        // SAFETY: both handles are the process's standard console handles.
        unsafe {
            SetConsoleMode(self.input, self.input_mode);
            SetConsoleMode(self.output, self.output_mode);
        }
    }
}

/// The Client's terminal while attached: the Session's modes as its output set them, and whether
/// the Client has given the terminal back already.
struct Screen {
    modes: Modes,
    left: bool,
}

impl Screen {
    fn write(&self, bytes: &[u8]) {
        let mut stdout = io::stdout().lock();
        let _ = stdout.write_all(bytes).and_then(|()| stdout.flush());
    }

    /// Gives the terminal back, once.
    fn leave(&mut self) {
        if !self.left {
            self.left = true;
            self.write(self.modes.leave().as_bytes());
        }
    }
}

fn lock(screen: &Mutex<Screen>) -> std::sync::MutexGuard<'_, Screen> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `attach`: draws the Session `short` on this console and passes the keys to it until Ctrl+Z,
/// another Client takes it, or it ends. The console is given back as it was.
pub fn attach(profile: &Profile, short: &str) -> Attached {
    let Some((columns, rows)) = size() else {
        return Attached::Failed("attach needs an interactive terminal".into());
    };
    let started = Instant::now();
    let message = json!({"op": "attach", "short": short, "cols": columns, "rows": rows});
    let (mut file, mut frames, answer) = match ask(profile, message, ANSWER_WAIT) {
        Ok(asked) => asked,
        Err(Wake::Unavailable) => {
            return Attached::Failed("the background service is unavailable".into())
        }
        Err(Wake::Refused(reason)) => return Attached::Failed(reason),
    };
    if answer["ok"] != true || answer["op"] != "attach" {
        return match answer["code"].as_str() {
            Some("ENOJOB") => Attached::NoSession,
            _ => Attached::Failed(
                answer["error"]
                    .as_str()
                    .unwrap_or("the background service refused it")
                    .to_owned(),
            ),
        };
    }
    let Ok(sending) = file.try_clone() else {
        return Attached::Failed("the connection could not be shared".into());
    };
    let Some(raw) = Raw::start() else {
        return Attached::Failed("attach needs an interactive terminal".into());
    };
    let enter = answer["enter"].as_str().unwrap_or_default();
    let mut modes = Modes::default();
    modes.feed(enter.as_bytes());
    let screen = Mutex::new(Screen { modes, left: false });
    lock(&screen).write(enter.as_bytes());
    let stop = AtomicBool::new(false);
    let detached = AtomicBool::new(false);
    let typing = Typing {
        input: raw.input,
        sending,
        size: (columns, rows),
        last: started,
        pending: Vec::new(),
    };
    let mut console_modes = Vec::new();
    let ended = thread::scope(|scope| {
        let (shared, stopping, leaving) = (&screen, &stop, &detached);
        scope.spawn(move || typing.read(shared, stopping, leaving));
        let ended = loop {
            let next = frames.next(&mut file, Duration::from_millis(20));
            if detached.load(Ordering::SeqCst) {
                break Attached::Detached;
            }
            match next {
                Ok(Some((OUTPUT, bytes))) => {
                    let bytes = without_console_modes(&mut console_modes, &bytes);
                    let mut screen = lock(&screen);
                    if screen.left {
                        break Attached::Detached;
                    }
                    screen.modes.feed(&bytes);
                    screen.write(&bytes);
                }
                Ok(Some((REPLACED, notice))) => {
                    break Attached::Replaced(String::from_utf8_lossy(&notice).into_owned())
                }
                Ok(Some((ENDED, _))) | Err(_) => break Attached::Ended,
                Ok(_) => {}
            }
        };
        stop.store(true, Ordering::SeqCst);
        lock(&screen).leave();
        ended
    });
    drop(file);
    drop(raw);
    ended
}

/// The Client's keys while attached.
struct Typing {
    input: HANDLE,
    sending: File,
    /// The console's size as the Session last got it.
    size: (u16, u16),
    /// When the Client last had input, or started.
    last: Instant,
    /// A high surrogate whose low half has not arrived yet.
    pending: Vec<u16>,
}

// SAFETY: the console input handle is the process's own and may be read from any thread.
unsafe impl Send for Typing {}

impl Typing {
    /// Passes the keys on until a detach key, which gives the terminal back and sets `detached`,
    /// or until `stop`. An input after a gap of more than five seconds is preceded by the
    /// Session's modes.
    fn read(mut self, screen: &Mutex<Screen>, stop: &AtomicBool, detached: &AtomicBool) {
        // SAFETY: a zeroed record is a valid value of this plain structure.
        let mut records = vec![unsafe { std::mem::zeroed::<INPUT_RECORD>() }; 128];
        while !stop.load(Ordering::SeqCst) {
            // SAFETY: the handle is the console's input; the wait only polls it.
            if unsafe { WaitForSingleObject(self.input, 100) } != WAIT_OBJECT_0 {
                continue;
            }
            let mut read = 0;
            // SAFETY: the buffer holds `records.len()` records and the count is written.
            let ok = unsafe {
                ReadConsoleInputW(
                    self.input,
                    records.as_mut_ptr(),
                    records.len() as u32,
                    &mut read,
                )
            };
            if ok == 0 {
                break;
            }
            let mut input = false;
            for record in &records[..read as usize] {
                match u32::from(record.EventType) {
                    KEY_EVENT => {
                        input = true;
                        // SAFETY: a key event's record holds a key event.
                        let key = unsafe { record.Event.KeyEvent };
                        // SAFETY: the character of a key event is a UTF-16 unit.
                        let unit = unsafe { key.uChar.UnicodeChar };
                        if key.bKeyDown != 0 && unit != 0 {
                            let repeat = usize::from(key.wRepeatCount.max(1));
                            self.pending.extend(std::iter::repeat_n(unit, repeat));
                        }
                    }
                    WINDOW_BUFFER_SIZE_EVENT => self.resized(),
                    _ => {}
                }
            }
            if input {
                let now = Instant::now();
                if now.duration_since(self.last) > RESEND_AFTER {
                    let screen = lock(screen);
                    if let (false, Some(modes)) = (screen.left, screen.modes.resend()) {
                        screen.write(modes.as_bytes());
                    }
                }
                self.last = now;
            }
            let text = complete(&mut self.pending);
            let (typed, detach) = match detach_at(&text) {
                Some(at) => (&text[..at], true),
                None => (text.as_str(), false),
            };
            let sent = typed.is_empty()
                || self
                    .sending
                    .write_all(&frame(INPUT, typed.as_bytes()))
                    .is_ok();
            if detach {
                lock(screen).leave();
                detached.store(true, Ordering::SeqCst);
                break;
            }
            if !sent {
                break;
            }
        }
    }

    /// Gives the Session the console's new size, when it changed.
    fn resized(&mut self) {
        let Some((columns, rows)) = size().filter(|now| *now != self.size) else {
            return;
        };
        self.size = (columns, rows);
        let mut payload = columns.to_le_bytes().to_vec();
        payload.extend_from_slice(&rows.to_le_bytes());
        let _ = self.sending.write_all(&frame(RESIZE, &payload));
    }
}

/// The win32-input mode the Session's own pseudo-console asks its terminal for when it starts.
/// Passed on, it would make this console send the Client its keys in that mode, so it is left out
/// (chunk-yw9syv6a.js, the Client's output filter on Windows).
const CONSOLE_MODES: [&[u8]; 2] = [b"\x1b[?9001h", b"\x1b[?9001l"];

/// `bytes` of the Session's output after `carried`, without the console's own modes; a start of
/// one at the end is carried to the next output.
fn without_console_modes(carried: &mut Vec<u8>, bytes: &[u8]) -> Vec<u8> {
    let mut input = std::mem::take(carried);
    input.extend_from_slice(bytes);
    let mut output = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        let rest = &input[at..];
        if let Some(mode) = CONSOLE_MODES.iter().find(|mode| rest.starts_with(mode)) {
            at += mode.len();
        } else if CONSOLE_MODES.iter().any(|mode| mode.starts_with(rest)) {
            *carried = rest.to_vec();
            break;
        } else {
            output.push(input[at]);
            at += 1;
        }
    }
    output
}

/// The text of the complete characters of `units`, keeping a trailing high surrogate there.
fn complete(units: &mut Vec<u16>) -> String {
    let keep = match units.last() {
        Some(unit) if (0xd800..0xdc00).contains(unit) => 1,
        _ => 0,
    };
    let whole: Vec<u16> = units.drain(..units.len() - keep).collect();
    String::from_utf16_lossy(&whole)
}

/// Where the first detach key starts in `text`: Ctrl+Z as its control character, or as the
/// modifyOtherKeys and kitty keyboard forms a terminal sends for it once the Session asked for
/// them (chunk-yw9syv6a.js).
fn detach_at(text: &str) -> Option<usize> {
    ["\u{1a}", "\x1b[27;5;122~", "\x1b[122;5u"]
        .iter()
        .filter_map(|key| text.find(key))
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ctrl+Z in each form a terminal sends it ends the keys passed on; what came before it is
    /// still passed on, and other keys are not detach keys.
    #[test]
    fn ctrl_z_in_each_form_detaches() {
        assert_eq!(detach_at("abc\u{1a}def"), Some(3));
        assert_eq!(detach_at("x\x1b[27;5;122~"), Some(1));
        assert_eq!(detach_at("\x1b[122;5u\u{1a}"), Some(0));
        assert_eq!(detach_at("z\x1b[122;2u\x1b[27;5;99~\x03"), None);
        assert_eq!(detach_at(""), None);
    }

    /// The console's own win32-input mode is left out of the output, also when it is cut
    /// between two reads; everything else, a start of it that does not finish included, is kept.
    #[test]
    fn the_consoles_own_input_mode_is_left_out() {
        let mut carried = Vec::new();
        let mut shown = without_console_modes(&mut carried, b"\x1b[?9001h\x1b[?1004hab\x1b[?90");
        assert_eq!(shown, b"\x1b[?1004hab");
        shown.extend(without_console_modes(&mut carried, b"01l\x1b[?900"));
        shown.extend(without_console_modes(&mut carried, b"2hz"));
        assert_eq!(shown, b"\x1b[?1004hab\x1b[?9002hz");
        assert!(carried.is_empty());
    }

    /// A character cut between two reads waits for its other half.
    #[test]
    fn a_surrogate_pair_is_passed_on_whole() {
        let mut units: Vec<u16> = "a😀".encode_utf16().collect();
        let low = units.pop().unwrap();
        assert_eq!(complete(&mut units), "a");
        assert_eq!(units.len(), 1);
        units.push(low);
        assert_eq!(complete(&mut units), "😀");
        assert!(units.is_empty());
    }
}
