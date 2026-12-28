//! `attach` on the Client's console (ticket f12-background-and-delegated-work/18): the console
//! made raw, the Session's own screen drawn from the service's frames with the Session's modes,
//! the keys passed on as the terminal sends them, Ctrl+Z leaving the Session running, and the
//! terminal given back (fixtures/background/attach-120x40.json).

use std::fs::File;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle, ReadConsoleInputW,
    SetConsoleCtrlHandler, SetConsoleMode, CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO,
    CTRL_BREAK_EVENT, CTRL_C_EVENT, DISABLE_NEWLINE_AUTO_RETURN, ENABLE_VIRTUAL_TERMINAL_INPUT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, ENABLE_WINDOW_INPUT, INPUT_RECORD, KEY_EVENT,
    STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, WINDOW_BUFFER_SIZE_EVENT,
};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

use super::super::process;
use super::modes::Modes;
use super::pipe::Connection;
use super::terminal::{dimensions, frame, Frames, ENDED, INPUT, LEFT, OUTPUT, REPLACED, RESIZE};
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

// A console control event would terminate the process without unwinding. The CLI runs one
// attach at a time. Raw Ctrl+C keystrokes still go to the Session.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn interrupt(event: u32) -> i32 {
    if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        INTERRUPTED.store(true, Ordering::Relaxed);
        return 1;
    }
    0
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
            INTERRUPTED.store(false, Ordering::Relaxed);
            if SetConsoleCtrlHandler(Some(interrupt), 1) == 0 {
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
            SetConsoleCtrlHandler(Some(interrupt), 0);
        }
    }
}

/// Drop before Raw so the console still understands the reset sequences during unwinding.
struct Screen {
    modes: Modes,
}

fn write_screen(bytes: &[u8]) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(bytes)?;
    stdout.flush()
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = write_screen(self.modes.leave().as_bytes());
    }
}

/// `attach`: draws the Session `short` on this console, in its colours if `colours`, and passes
/// the keys to it until Ctrl+Z, another Client takes it, or it ends. The console is given back as
/// it was.
pub fn attach(profile: &Profile, short: &str, colours: bool) -> Attached {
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
    let Some(raw) = Raw::start() else {
        return Attached::Failed("attach needs an interactive terminal".into());
    };
    let enter = answer["enter"].as_str().unwrap_or_default();
    let mut modes = Modes::default();
    modes.feed(enter.as_bytes());
    let mut screen = Screen { modes };
    if let Err(error) = write_screen(enter.as_bytes()) {
        return Attached::Failed(error.to_string());
    }
    process::report_input_lent();
    let mut typing = Typing {
        size: (columns, rows),
        last: started,
        units: Vec::new(),
        pending: String::new(),
    };
    let (mut console_modes, mut sequence) = (Vec::new(), Vec::new());
    // Poll both handles on the owning thread. No blocked reader can keep the terminal raw
    // after a disconnect, a control event or a panic.
    #[cfg(feature = "testing")]
    if super::fault("attach-panic") {
        panic!("test panic while attached");
    }
    loop {
        if INTERRUPTED.load(Ordering::Relaxed) {
            return Attached::Detached;
        }
        let next = frames.next(&mut file, Duration::ZERO);
        let idle = matches!(next, Ok(None));
        match next {
            Ok(Some((OUTPUT, bytes))) => {
                let mut bytes = without_console_modes(&mut console_modes, &bytes);
                if !colours {
                    bytes = without_colours(&mut sequence, &bytes);
                }
                screen.modes.feed(&bytes);
                if let Err(error) = write_screen(&bytes) {
                    return Attached::Failed(error.to_string());
                }
            }
            Ok(Some((REPLACED, notice))) => {
                return Attached::Replaced(String::from_utf8_lossy(&notice).into_owned())
            }
            Ok(Some((LEFT, _))) => return Attached::Left,
            Ok(Some((ENDED, _))) | Err(_) => return Attached::Ended,
            Ok(_) => {}
        }
        match typing.read(raw.input, &mut file, &screen.modes, idle) {
            Ok(true) => return Attached::Detached,
            Ok(false) => {}
            Err(error) => return Attached::Failed(error.to_string()),
        }
    }
}

/// The Client's keys while attached.
struct Typing {
    size: (u16, u16),
    last: Instant,
    units: Vec<u16>,
    pending: String,
}

impl Typing {
    /// Read up to one batch, stopping at the detach key. Leave any following key in the
    /// console for the caller. A lone Escape gets one short interval to complete a sequence.
    fn read(
        &mut self,
        input: HANDLE,
        file: &mut File,
        modes: &Modes,
        idle: bool,
    ) -> io::Result<bool> {
        let mut typed = String::new();
        let mut detach = false;
        for index in 0..128 {
            let wait = if idle && index == 0 { 10 } else { 0 };
            // SAFETY: this thread is the sole reader of the standard input handle.
            if unsafe { WaitForSingleObject(input, wait) } != WAIT_OBJECT_0 {
                break;
            }
            // SAFETY: one writable record and count, read only after a successful call.
            let mut record: INPUT_RECORD = unsafe { std::mem::zeroed() };
            let mut read = 0;
            if unsafe { ReadConsoleInputW(input, &mut record, 1, &mut read) } == 0 {
                return Err(io::Error::last_os_error());
            }
            match u32::from(record.EventType) {
                KEY_EVENT => {
                    // SAFETY: a key event contains a UTF-16 code unit.
                    let key = unsafe { record.Event.KeyEvent };
                    let unit = unsafe { key.uChar.UnicodeChar };
                    if key.bKeyDown == 0 || unit == 0 {
                        continue;
                    }
                    if self.last.elapsed() > RESEND_AFTER {
                        if let Some(block) = modes.resend() {
                            write_screen(block.as_bytes())?;
                        }
                    }
                    self.last = Instant::now();
                    self.units.extend(std::iter::repeat_n(
                        unit,
                        usize::from(key.wRepeatCount.max(1)),
                    ));
                    let (text, leave) =
                        take_input(&mut self.pending, &complete(&mut self.units), false);
                    typed.push_str(&text);
                    if leave {
                        detach = true;
                        break;
                    }
                }
                WINDOW_BUFFER_SIZE_EVENT => {
                    if let Some((cols, rows)) = size().filter(|now| *now != self.size) {
                        file.write_all(&frame(RESIZE, &dimensions(cols, rows)))?;
                        self.size = (cols, rows);
                    }
                }
                _ => {}
            }
        }
        if self.last.elapsed() >= Duration::from_millis(50) && !self.pending.is_empty() {
            typed.push_str(&take_input(&mut self.pending, "", true).0);
        }
        if !typed.is_empty() {
            file.write_all(&frame(INPUT, typed.as_bytes()))?;
        }
        Ok(detach)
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

/// `bytes` of the Session's output after `carried`, without the colours they set, for a terminal
/// that takes none; a control sequence cut at the end is carried to the next output. A background
/// Session always draws in true colours. The reference's Client sends its colour level instead,
/// and the Session draws at it (chunk-yw9syv6a.js `colorLevel`, chunk-gsedmfsp.js
/// `clampForAttacher`).
fn without_colours(carried: &mut Vec<u8>, bytes: &[u8]) -> Vec<u8> {
    let mut input = std::mem::take(carried);
    input.extend_from_slice(bytes);
    let mut output = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        let rest = &input[at..];
        let body = match rest {
            [0x1b] => None,
            [0x1b, b'[', body @ ..] => (body.iter())
                .position(|byte| (0x40..=0x7e).contains(byte))
                .map(|end| &body[..=end]),
            _ => {
                output.push(rest[0]);
                at += 1;
                continue;
            }
        };
        let Some(body) = body else {
            *carried = rest.to_vec();
            break;
        };
        let length = body.len() + 2;
        match body.split_last() {
            // A private marker or an intermediate byte makes it another sequence.
            Some((b'm', codes)) if codes.iter().all(|byte| (b'0'..=b';').contains(byte)) => {
                output.extend(attributes(codes));
            }
            _ => output.extend_from_slice(&rest[..length]),
        }
        at += length;
    }
    output
}

/// The sequence that sets what the SGR `codes` set but the colours; nothing when they set colours
/// alone.
fn attributes(codes: &[u8]) -> Vec<u8> {
    let mut codes = codes.split(|byte| *byte == b';');
    let mut kept = Vec::new();
    while let Some(code) = codes.next() {
        let number = code.split(|byte| *byte == b':').next().unwrap_or_default();
        match std::str::from_utf8(number).map_or(Ok(0), str::parse) {
            // `5;n` or `2;r;g;b` follows, unless the parts came after colons.
            Ok(38 | 48 | 58) if number.len() == code.len() => {
                let parts = if codes.next() == Some(b"2") { 3 } else { 1 };
                codes.by_ref().take(parts).for_each(drop);
            }
            Ok(30..=49 | 58 | 59 | 90..=107) => {}
            _ => kept.push(code),
        }
    }
    match kept.is_empty() {
        true => Vec::new(),
        false => [b"\x1b[", kept.join(&b';').as_slice(), b"m"].concat(),
    }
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
const DETACH: [&str; 3] = ["\u{1a}", "\x1b[27;5;122~", "\x1b[122;5u"];

fn detach_at(text: &str) -> Option<usize> {
    DETACH.iter().filter_map(|key| text.find(key)).min()
}

/// Hold just the prefix of a possible detach key, across console records and read batches.
fn take_input(pending: &mut String, text: &str, flush: bool) -> (String, bool) {
    let mut whole = std::mem::take(pending);
    whole.push_str(text);
    if let Some(at) = detach_at(&whole) {
        whole.truncate(at);
        return (whole, true);
    }
    if !flush {
        if let Some(at) = whole.rfind('\x1b') {
            if DETACH.iter().any(|key| key.starts_with(&whole[at..])) {
                *pending = whole.split_off(at);
            }
        }
    }
    (whole, false)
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

    #[test]
    fn a_split_detach_key_passes_only_the_preceding_text_once() {
        for key in ["\x1b[27;5;122~", "\x1b[122;5u"] {
            for split in 1..key.len() {
                let mut pending = String::new();
                assert_eq!(
                    take_input(&mut pending, &format!("a😀{}", &key[..split]), false),
                    ("a😀".into(), false)
                );
                assert_eq!(
                    take_input(&mut pending, &key[split..], false),
                    (String::new(), true)
                );
            }
        }
        let mut pending = String::new();
        assert_eq!(
            take_input(&mut pending, "\x1b[122;", false),
            (String::new(), false)
        );
        assert_eq!(
            take_input(&mut pending, "2u", false),
            ("\x1b[122;2u".into(), false)
        );
        assert_eq!(
            take_input(&mut pending, "\x1b", false),
            (String::new(), false)
        );
        assert_eq!(take_input(&mut pending, "", true), ("\x1b".into(), false));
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

    /// A terminal without colours gets everything but them, wherever the output is cut.
    #[test]
    fn colours_are_left_out_for_a_terminal_that_takes_none() {
        let output = concat!(
            "@[38;2;215;119;87mab@[0;1;48;5;9;4mc@[mé",
            "@[38:2::1:2:3;7md@[39;49m@[90;107;58;2;1;2;3;22me",
            "@[>4;2m@[?25l@[2;3H@]0;38;5;1m\x07f"
        )
        .replace('@', "\x1b");
        let shown = concat!(
            "ab@[0;1;4mc@[mé",
            "@[7md@[22me",
            "@[>4;2m@[?25l@[2;3H@]0;38;5;1m\x07f"
        )
        .replace('@', "\x1b");
        for cut in 0..=output.len() {
            let mut carried = Vec::new();
            let mut kept = without_colours(&mut carried, &output.as_bytes()[..cut]);
            kept.extend(without_colours(&mut carried, &output.as_bytes()[cut..]));
            assert_eq!(String::from_utf8_lossy(&kept), shown, "cut at {cut}");
            assert!(carried.is_empty());
        }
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
