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

/// Appends `bytes` to `kept`, keeping only the last [`KEPT`] bytes.
fn keep(kept: &mut VecDeque<u8>, bytes: &[u8]) {
    kept.extend(bytes);
    let excess = kept.len().saturating_sub(KEPT);
    kept.drain(..excess);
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
    let registration = json!({"ready": true, "pid": std::process::id(), "session": session});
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
        move || pump(output, &reader)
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
                let _ = console.write(&bytes);
            }
            Ok(Event::Resize(columns, rows)) => {
                let _ = console.resize(columns, rows);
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

/// Serves the terminal pipe: each connection that opens with the service's key reads the
/// console's output or drives its input and size.
fn serve(mut listener: Listener, key: &str, reader: &Arc<Reader>, events: &Sender<Event>) {
    while let Ok(connection) = listener.accept() {
        let key = key.to_owned();
        let reader = Arc::clone(reader);
        let events = events.clone();
        thread::spawn(move || {
            let mut file = connection.into_file();
            let role = match read_frame(&mut file) {
                Ok((HELLO, payload)) if payload.get(1..) == Some(key.as_bytes()) => payload[0],
                _ => return,
            };
            match role {
                READS => reader.connect(file),
                DRIVES => drive(&mut file, &events),
                _ => {}
            }
        });
    }
}

fn drive(file: &mut File, events: &Sender<Event>) {
    while let Ok((kind, payload)) = read_frame(file) {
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
    output: Arc<Mutex<VecDeque<u8>>>,
}

impl Terminal {
    /// Connects to the terminal pipe `name` that the worker `worker` serves, with `key`.
    pub(super) fn connect(name: &str, worker: u32, key: &str) -> io::Result<Terminal> {
        let open = |role| -> io::Result<File> {
            let connection = Connection::connect(name, Instant::now() + CONNECT_WAIT)?;
            if connection.server()? != worker {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "the terminal pipe is not the worker's",
                ));
            }
            let mut file = connection.into_file();
            file.write_all(&hello(role, key))?;
            Ok(file)
        };
        let mut reading = open(READS)?;
        let input = open(DRIVES)?;
        let output = Arc::new(Mutex::new(VecDeque::new()));
        thread::spawn({
            let output = Arc::clone(&output);
            move || {
                while let Ok((kind, payload)) = read_frame(&mut reading) {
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
            output,
        })
    }

    /// Types `bytes` into the console.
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
    }
}
