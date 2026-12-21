//! A background Session's terminal between its worker and the service (ADR 0089). The worker
//! hosts the Session's process in a pseudo-console and serves the console on its terminal pipe,
//! `pty-<short>`; the service connects twice, once to read the console's output and once to send
//! its input and size. Each connection carries frames: a kind byte, the payload's length as four
//! little-endian bytes, and the payload. The first frame of a connection is the service's key
//! with the connection's role, so no other process of the user drives the console.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::console::Console;
use super::pipe::{Connection, Listener};
use super::{Keys, Profile};

/// The first frame of a connection: its role, then the service's control key.
const HELLO: u8 = b'h';
/// Bytes the console wrote, from the worker to the service.
const OUTPUT: u8 = b'o';
/// Bytes typed into the console, from the service to the worker.
const INPUT: u8 = b'i';
/// A new size, columns then rows as two little-endian bytes each.
const RESIZE: u8 = b'r';
/// The role of the connection the console's output goes to.
const READS: u8 = b'o';
/// The role of the connection the console's input and size come from.
const DRIVES: u8 = b'i';
/// The longest frame either end accepts.
const LONGEST: usize = 1 << 20;
/// How much of the console's output the service keeps, and the worker keeps before the service
/// has connected.
const KEPT: usize = 1 << 20;
/// How long the service waits for the worker's terminal pipe.
const CONNECT_WAIT: Duration = Duration::from_secs(5);

fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len() + 5);
    frame.push(kind);
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// The next frame of `reader`, waiting for it; `UnexpectedEof` once the other end has closed.
fn read_frame(reader: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0; 5];
    reader.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload)?;
    Ok((head[0], payload))
}

fn hello(role: u8, key: &str) -> Vec<u8> {
    let mut payload = vec![role];
    payload.extend_from_slice(key.as_bytes());
    frame(HELLO, &payload)
}

/// An established stream may be idle indefinitely. Once a frame starts, give the rest of the
/// frame one deadline. Handshakes have a deadline even before the first byte.
fn receive(file: &mut File, deadline: Option<Instant>) -> io::Result<(u8, Vec<u8>)> {
    struct Incoming<'a> {
        file: &'a mut File,
        deadline: Option<Instant>,
    }

    impl Read for Incoming<'_> {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            match self.deadline {
                Some(deadline) => super::pipe::read_before(self.file, bytes, deadline),
                None => {
                    let n = self.file.read(bytes)?;
                    self.deadline = Some(Instant::now() + CONNECT_WAIT);
                    Ok(n)
                }
            }
        }
    }
    read_frame(&mut Incoming { file, deadline })
}

/// Appends `bytes` to `kept`, keeping only the last [`KEPT`] bytes.
fn keep(kept: &mut VecDeque<u8>, bytes: &[u8]) {
    let bytes = &bytes[bytes.len().saturating_sub(KEPT)..];
    let excess = (kept.len() + bytes.len()).saturating_sub(KEPT);
    kept.drain(..excess);
    // A full ring must never grow to accommodate a write, even temporarily.
    if kept.capacity() < kept.len() + bytes.len() {
        kept.reserve_exact(KEPT - kept.len());
    }
    kept.extend(bytes);
}

/// What the worker's loop is told.
enum Event {
    /// The service owns the Session: its process may run.
    Start,
    Input(Vec<u8>),
    Resize(u16, u16),
    /// The service is gone or ended the Session.
    Stop,
}

/// Where the console's output goes: the service's reading connection once it is there, and
/// until then the output kept for it.
#[derive(Default)]
struct Reader {
    state: Mutex<(Option<File>, VecDeque<u8>)>,
}

impl Reader {
    fn forward(&self, bytes: &[u8]) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (connection, kept) = &mut *state;
        if let Some(file) = connection {
            if file.write_all(&frame(OUTPUT, bytes)).is_ok() {
                return;
            }
            *connection = None;
        }
        keep(kept, bytes);
    }

    fn connect(&self, mut file: File) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (connection, kept) = &mut *state;
        let earlier: Vec<u8> = kept.drain(..).collect();
        if earlier.is_empty() || file.write_all(&frame(OUTPUT, &earlier)).is_ok() {
            *connection = Some(file);
        }
    }
}

/// `--bg-pty-host <pipe> <columns> <rows> -- <session command>`: the worker of one Session. It
/// starts the Session's process held in a pseudo-console of `columns` by `rows`, serves the
/// console on `pipe`, and registers with the service by one line on its output that names the
/// Session's command as it received it. The process runs once the service writes `start` to the
/// worker's input; the worker ends when that input closes or the process ends, and the process
/// ends with it.
pub(super) fn host(pipe: &str, columns: u16, rows: u16, session: &[String]) -> u8 {
    let Some((program, arguments)) = session.split_first() else {
        return 1;
    };
    let Some(keys) = Profile::current().and_then(|profile| Keys::load(&profile).ok()) else {
        return 1;
    };
    let Ok(listener) = Listener::bind(pipe) else {
        return 1;
    };
    let Ok((mut console, output)) = Console::start(Path::new(program), arguments, columns, rows)
    else {
        return 1;
    };
    let registration = json!({"ready": true, "pid": std::process::id(), "session": session, "sessionPid": console.pid()});
    let mut stdout = io::stdout().lock();
    if writeln!(stdout, "{registration}")
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return 1;
    }
    drop(stdout);
    let reader = Arc::new(Reader::default());
    let (events, received) = mpsc::channel();
    thread::spawn({
        let reader = Arc::clone(&reader);
        let events = events.clone();
        move || {
            pump(output, &reader);
            // The console host can die before the suspended shell has run a single
            // instruction. Waiting for the shell alone would strand both processes.
            let _ = events.send(Event::Stop);
        }
    });
    thread::spawn({
        let events = events.clone();
        move || lifecycle(&events)
    });
    thread::spawn(move || serve(listener, &keys.control, &reader, &events));
    let code = loop {
        match received.recv_timeout(Duration::from_millis(100)) {
            Ok(Event::Start) => {
                if console.resume().is_err() {
                    break 1;
                }
            }
            Ok(Event::Input(bytes)) => {
                if console.write(&bytes).is_err() {
                    break 1;
                }
            }
            Ok(Event::Resize(columns, rows)) => {
                if console.resize(columns, rows).is_err() {
                    break 1;
                }
            }
            Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break 0,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if let Some(code) = console.exited() {
            break u8::try_from(code).unwrap_or(1);
        }
    };
    drop(console);
    code
}

/// Reads the console's output to its end and hands it on.
fn pump(mut output: File, reader: &Reader) {
    let mut buffer = vec![0; 64 * 1024];
    while let Ok(read) = output.read(&mut buffer) {
        if read == 0 {
            break;
        }
        reader.forward(&buffer[..read]);
    }
}

/// The service's lines on the worker's input: `start` lets the Session's process run, and the
/// input's end stops the worker.
fn lifecycle(events: &Sender<Event>) {
    for line in io::stdin().lock().lines() {
        match line {
            Ok(line) if line.trim() == "start" => {
                let _ = events.send(Event::Start);
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = events.send(Event::Stop);
}

/// The service takes each role once, in order. A rejected or incomplete hello closes only
/// that connection. Close the listener before confirming the last role.
fn serve(mut listener: Listener, key: &str, reader: &Arc<Reader>, events: &Sender<Event>) {
    let mut accept = |role| -> io::Result<File> {
        loop {
            let mut file = listener.accept()?.into_file();
            if let Ok((HELLO, payload)) = receive(&mut file, Some(Instant::now() + CONNECT_WAIT)) {
                if payload.first() == Some(&role) && payload.get(1..) == Some(key.as_bytes()) {
                    return Ok(file);
                }
            }
        }
    };
    let Ok(mut output) = accept(READS) else {
        return;
    };
    if output.write_all(&frame(HELLO, &[READS])).is_err() {
        return;
    }
    reader.connect(output);
    let Ok(mut input) = accept(DRIVES) else {
        return;
    };
    drop(listener);
    if input.write_all(&frame(HELLO, &[DRIVES])).is_ok() {
        drive(&mut input, events);
    }
}

fn drive(file: &mut File, events: &Sender<Event>) {
    while let Ok((kind, payload)) = receive(file, None) {
        let event = match (kind, payload.as_slice()) {
            (INPUT, bytes) => Event::Input(bytes.to_vec()),
            (RESIZE, [c0, c1, r0, r1]) => Event::Resize(
                u16::from_le_bytes([*c0, *c1]),
                u16::from_le_bytes([*r0, *r1]),
            ),
            _ => continue,
        };
        if events.send(event).is_err() {
            break;
        }
    }
}

/// The service's side of a Session's terminal: the console's recent output, and its input and
/// size.
pub(super) struct Terminal {
    input: Mutex<File>,
    #[cfg(feature = "testing")]
    output: Arc<Mutex<VecDeque<u8>>>,
}

impl Terminal {
    /// Connects to the terminal pipe `name` that the worker `worker` serves, with `key`.
    pub(super) fn connect(name: &str, worker: u32, key: &str) -> io::Result<Terminal> {
        let deadline = Instant::now() + CONNECT_WAIT;
        let open = |role| -> io::Result<File> {
            let connection = Connection::connect(name, deadline)?;
            if connection.server()? != worker {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "the terminal pipe is not the worker's",
                ));
            }
            let mut file = connection.into_file();
            file.write_all(&hello(role, key))?;
            let (kind, payload) = receive(&mut file, Some(deadline))?;
            if kind != HELLO || payload != [role] {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "the worker did not accept the terminal role",
                ));
            }
            Ok(file)
        };
        let mut reading = open(READS)?;
        let input = open(DRIVES)?;
        let output = Arc::new(Mutex::new(VecDeque::new()));
        thread::spawn({
            let output = Arc::clone(&output);
            move || {
                while let Ok((kind, payload)) = receive(&mut reading, None) {
                    if kind == OUTPUT {
                        keep(
                            &mut output.lock().unwrap_or_else(PoisonError::into_inner),
                            &payload,
                        );
                    }
                }
            }
        });
        Ok(Terminal {
            input: Mutex::new(input),
            #[cfg(feature = "testing")]
            output,
        })
    }

    /// Types `bytes` into the console.
    #[cfg(feature = "testing")]
    pub(super) fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut input = self.input.lock().unwrap_or_else(PoisonError::into_inner);
        for chunk in bytes.chunks(LONGEST) {
            input.write_all(&frame(INPUT, chunk))?;
        }
        Ok(())
    }

    /// Gives the console `columns` by `rows`.
    pub(super) fn resize(&self, columns: u16, rows: u16) -> io::Result<()> {
        let mut size = columns.to_le_bytes().to_vec();
        size.extend_from_slice(&rows.to_le_bytes());
        let mut input = self.input.lock().unwrap_or_else(PoisonError::into_inner);
        input.write_all(&frame(RESIZE, &size))
    }

    /// The console's output the service has kept, oldest first.
    #[cfg(feature = "testing")]
    pub(super) fn output(&self) -> Vec<u8> {
        let output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        output.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_carries_its_kind_and_payload_whole() {
        let mut bytes = frame(RESIZE, &[200, 0, 50, 0]);
        bytes.extend(frame(INPUT, b"hello"));
        let mut reader = bytes.as_slice();
        assert_eq!(
            read_frame(&mut reader).unwrap(),
            (RESIZE, vec![200, 0, 50, 0])
        );
        assert_eq!(read_frame(&mut reader).unwrap(), (INPUT, b"hello".to_vec()));
        assert_eq!(
            read_frame(&mut reader).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn only_the_last_output_is_kept() {
        let mut kept = VecDeque::new();
        keep(&mut kept, &vec![1; KEPT]);
        keep(&mut kept, &[2, 3]);
        assert_eq!(kept.len(), KEPT);
        assert_eq!(
            kept.iter().rev().take(3).copied().collect::<Vec<_>>(),
            [3, 2, 1]
        );
        assert_eq!(kept.capacity(), KEPT);
        keep(&mut kept, &vec![4; KEPT + 1]);
        assert_eq!(kept.len(), KEPT);
        assert!(kept.iter().all(|&byte| byte == 4));
        assert_eq!(kept.capacity(), KEPT);
    }

    #[test]
    fn frame_lengths_are_checked_before_reading_the_payload() {
        let max = vec![7; 1 << 20];
        let bytes = frame(INPUT, &max);
        assert_eq!(read_frame(&mut bytes.as_slice()).unwrap(), (INPUT, max));
        for length in [1_048_577u32, u32::MAX] {
            let mut header = vec![INPUT];
            header.extend(length.to_le_bytes());
            assert_eq!(
                read_frame(&mut header.as_slice()).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        for cut in [1, 4, 5, bytes.len() - 1] {
            assert_eq!(
                read_frame(&mut &bytes[..cut]).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
    }

    #[test]
    fn the_service_requires_both_hellos_from_the_worker() {
        for wrong in [READS, DRIVES] {
            let name = format!(
                r"\\.\pipe\ryuzi-test-{}",
                crate::adapters::output::history::new_session_id()
            );
            let mut listener = Listener::bind(&name).unwrap();
            let (done, wait) = mpsc::channel();
            thread::spawn(move || {
                let mut connections = Vec::new();
                for role in [READS, DRIVES] {
                    let mut file = listener.accept().unwrap().into_file();
                    assert_eq!(
                        read_frame(&mut file).unwrap(),
                        (HELLO, [role, b'k'].to_vec())
                    );
                    let response = if role == wrong { b'?' } else { role };
                    let _ = file.write_all(&frame(HELLO, &[response]));
                    connections.push(file);
                    if role == wrong {
                        break;
                    }
                }
                done.send(()).unwrap();
            });
            let connected = Terminal::connect(&name, std::process::id(), "k");
            assert!(connected.is_err(), "accepted a wrong hello for {wrong}");
            wait.recv_timeout(CONNECT_WAIT).unwrap();
        }
    }

    /// A worker that takes the service's hello and then answers nothing, or only the first byte
    /// of its own, fails the connection at the service's deadline instead of holding it.
    #[test]
    fn the_service_gives_up_on_a_silent_or_cut_answer() {
        for answer in [vec![], vec![HELLO]] {
            let name = format!(
                r"\\.\pipe\ryuzi-test-{}",
                crate::adapters::output::history::new_session_id()
            );
            let mut listener = Listener::bind(&name).unwrap();
            let worker = thread::spawn(move || {
                let mut file = listener.accept().unwrap().into_file();
                assert_eq!(read_frame(&mut file).unwrap(), (HELLO, vec![READS, b'k']));
                file.write_all(&answer).unwrap();
                // Hold the connection until the service closes it.
                let _ = file.read_to_end(&mut Vec::new());
            });
            let (done, wait) = mpsc::channel();
            thread::spawn(move || {
                let connected = Terminal::connect(&name, std::process::id(), "k");
                let _ = done.send(connected.map(|_| ()));
            });
            // The connection ends at its own deadline; the figure is only the upper bound.
            let connected = wait
                .recv_timeout(CONNECT_WAIT * 6)
                .expect("the service hung");
            assert_eq!(connected.unwrap_err().kind(), io::ErrorKind::TimedOut);
            worker.join().unwrap();
        }
    }

    #[test]
    fn the_terminal_checks_the_worker_pid_before_sending_a_hello() {
        let name = format!(
            r"\\.\pipe\ryuzi-test-{}",
            crate::adapters::output::history::new_session_id()
        );
        let listener = Listener::bind(&name).unwrap();
        let result = Terminal::connect(&name, 0, "k");
        assert!(matches!(result,Err(error) if error.kind()==io::ErrorKind::PermissionDenied));
        drop(listener);
    }
}
