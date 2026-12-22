//! A background Session's terminal between its worker and the service (ADR 0089). The worker
//! hosts the Session's process in a pseudo-console and serves the console on its terminal pipe,
//! `pty-<short>`; the service connects twice, once to read the console's output and once to send
//! its input and size. Each connection carries frames: a kind byte, the payload's length as four
//! little-endian bytes, and the payload. The first frame of a connection is the service's key
//! with the connection's role, so no other process of the user drives the console.
//!
//! An attached Client (ticket f12-background-and-delegated-work/18) gets the same frames on its
//! control connection: the console's output from the service, and its keys and size to it. One
//! Client at a time drives the console; the one it replaces is told and leaves.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::console::Console;
use super::grid::Grid;
use super::modes::Modes;
use super::pipe::{Connection, Listener};
use super::{Keys, Profile};

/// The first frame of a connection: its role, then the service's control key.
const HELLO: u8 = b'h';
/// Bytes the console wrote, from the worker to the service and from it to an attached Client.
pub(super) const OUTPUT: u8 = b'o';
/// Bytes typed into the console, from the service to the worker and from a Client to the service.
pub(super) const INPUT: u8 = b'i';
/// A new size, columns then rows as two little-endian bytes each.
pub(super) const RESIZE: u8 = b'r';
/// To an attached Client: another Client took its place; the payload is the notice it shows.
pub(super) const REPLACED: u8 = b'k';
/// To an attached Client: the Session's console has ended.
pub(super) const ENDED: u8 = b'e';
/// To an attached Client: the Session sent it to the agent view.
pub(super) const LEFT: u8 = b'a';
/// What a replaced Client shows (chunk-fhsb242g.js `rOa`).
const REPLACED_NOTICE: &str = "Session opened in another window";
/// How many reads of output may wait for a slow Client before it is let go.
const BACKLOG: usize = 4096;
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
/// How long the service waits for the last output of a worker that has ended.
const LAST_OUTPUT_WAIT: Duration = Duration::from_secs(1);

pub(super) fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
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

/// The frames of a connection, read only once their bytes have arrived, so that another thread can
/// write to the same pipe meanwhile. A line before the frames, such as a request's answer, is
/// read the same way.
#[derive(Default)]
pub(super) struct Frames {
    buffer: Vec<u8>,
}

impl Frames {
    /// Reads what has arrived, waiting until `deadline` for something: `TimedOut` when nothing
    /// came, `UnexpectedEof` once the other end has closed.
    fn fill(&mut self, file: &mut File, deadline: Instant) -> io::Result<()> {
        let mut chunk = vec![0; 64 * 1024];
        let read = super::pipe::read_before(file, &mut chunk, deadline)?;
        self.buffer.extend_from_slice(&chunk[..read]);
        Ok(())
    }

    /// The next line, read before `deadline`. The bytes after it are kept for the frames.
    pub(super) fn line(&mut self, file: &mut File, deadline: Instant) -> io::Result<String> {
        loop {
            if let Some(end) = self.buffer.iter().position(|&byte| byte == b'\n') {
                let line: Vec<u8> = self.buffer.drain(..=end).collect();
                return String::from_utf8(line[..end].to_vec())
                    .map_err(|_| io::ErrorKind::InvalidData.into());
            }
            if self.buffer.len() > LONGEST {
                return Err(io::ErrorKind::InvalidData.into());
            }
            self.fill(file, deadline)?;
        }
    }

    /// The next frame, or `None` when none has come within `wait`.
    pub(super) fn next(
        &mut self,
        file: &mut File,
        wait: Duration,
    ) -> io::Result<Option<(u8, Vec<u8>)>> {
        let deadline = Instant::now() + wait;
        loop {
            if let [kind, l0, l1, l2, l3, ..] = self.buffer[..] {
                let length = u32::from_le_bytes([l0, l1, l2, l3]) as usize;
                if length > LONGEST {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if self.buffer.len() >= 5 + length {
                    let payload = self.buffer[5..5 + length].to_vec();
                    self.buffer.drain(..5 + length);
                    return Ok(Some((kind, payload)));
                }
            }
            match self.fill(file, deadline) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::TimedOut => return Ok(None),
                Err(error) => return Err(error),
            }
        }
    }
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
            break worker_status(code);
        }
    };
    drop(console);
    code
}

/// The worker's exit status for its Session process's: the low byte, as the reference reports it
/// (222 for 0xC0DE, logs-piped.json `afterSessionProcessDied`), and 1 for a failure whose low
/// byte is zero.
fn worker_status(code: u32) -> u8 {
    match code.to_le_bytes()[0] {
        0 if code != 0 => 1,
        low => low,
    }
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

/// What the service keeps of a Session's screen: what its output has drawn, the modes it has
/// set, the Client attached to it, and, in builds made for tests, its recent output.
#[derive(Default)]
struct Screen {
    #[cfg(feature = "testing")]
    kept: VecDeque<u8>,
    grid: Grid,
    modes: Modes,
    /// The attached Client: its number, and where its output goes.
    observer: Option<(u64, SyncSender<Vec<u8>>)>,
    /// Whether the console's output has ended.
    ended: bool,
    /// The last Client the Session sent to the agent view.
    left: Option<u64>,
}

/// The service's side of a Session's terminal: the console's output, its input and size, and the
/// Client attached to it.
pub(super) struct Terminal {
    input: Mutex<File>,
    screen: Arc<Mutex<Screen>>,
}

impl Terminal {
    /// Connects to the terminal pipe `name` that the worker `worker` serves, with `key`, for a
    /// console of `columns` by `rows`.
    pub(super) fn connect(
        name: &str,
        worker: u32,
        key: &str,
        (columns, rows): (u16, u16),
    ) -> io::Result<Terminal> {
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
        let screen = Arc::new(Mutex::new(Screen {
            grid: Grid::new(columns, rows),
            ..Screen::default()
        }));
        thread::spawn({
            let screen = Arc::clone(&screen);
            move || {
                while let Ok((kind, payload)) = receive(&mut reading, None) {
                    if kind == OUTPUT {
                        let mut screen = lock(&screen);
                        #[cfg(feature = "testing")]
                        keep(&mut screen.kept, &payload);
                        screen.grid.feed(&payload);
                        screen.modes.feed(&payload);
                        // A Client that cannot keep up is let go rather than holding the console.
                        let behind = (screen.observer.as_ref())
                            .is_some_and(|(_, client)| client.try_send(payload).is_err());
                        if behind {
                            screen.observer = None;
                        }
                    }
                }
                let mut screen = lock(&screen);
                screen.ended = true;
                screen.observer = None;
            }
        });
        Ok(Terminal {
            input: Mutex::new(input),
            screen,
        })
    }

    /// Types `bytes` into the console.
    #[cfg(feature = "testing")]
    pub(super) fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut input = lock(&self.input);
        for chunk in bytes.chunks(LONGEST) {
            input.write_all(&frame(INPUT, chunk))?;
        }
        Ok(())
    }

    /// Gives the console `columns` by `rows`. The screen kept takes the size first, so that it
    /// reads what the console draws again at that size.
    pub(super) fn resize(&self, columns: u16, rows: u16) -> io::Result<()> {
        let mut input = lock(&self.input);
        lock(&self.screen).grid.resize(columns, rows);
        input.write_all(&frame(RESIZE, &dimensions(columns, rows)))
    }

    pub(super) fn resize_for(&self, client: u64, columns: u16, rows: u16) -> io::Result<()> {
        let size = dimensions(columns, rows);
        self.drive_after(client, RESIZE, &size, |screen| {
            screen.grid.resize(columns, rows)
        })
    }

    pub(super) fn drive(&self, client: u64, kind: u8, payload: &[u8]) -> io::Result<()> {
        self.drive_after(client, kind, payload, |_| {})
    }

    /// Serialize a Client's ownership check and write with replacement, including its first
    /// resize. Leave the screen unlocked during pipe I/O so the output can drain. `note` records
    /// on the screen what the Client's write is about to change.
    fn drive_after(
        &self,
        client: u64,
        kind: u8,
        payload: &[u8],
        note: impl FnOnce(&mut Screen),
    ) -> io::Result<()> {
        let mut input = lock(&self.input);
        {
            let mut screen = lock(&self.screen);
            let attached = (screen.observer.as_ref()).is_some_and(|(id, _)| *id == client);
            if !attached {
                return Ok(());
            }
            note(&mut screen);
        }
        input.write_all(&frame(kind, payload))
    }

    /// What draws the Session's screen as its console has it now.
    pub(super) fn replay(&self) -> String {
        lock(&self.screen).grid.replay()
    }

    /// The replay of the screen of a Session whose process failed with `status`, with a notice of
    /// it, once the ended worker's last output has been read.
    pub(super) fn crashed(&self, status: i32) -> String {
        let deadline = Instant::now() + LAST_OUTPUT_WAIT;
        while !lock(&self.screen).ended && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let mut screen = lock(&self.screen);
        screen
            .grid
            .notice(&format!("session crashed (exit {status})"));
        screen.grid.replay()
    }

    /// Makes the Client `client` the attached one, in place of any other, and returns what it
    /// writes first to take on the Session's modes, and the console's output from then on.
    pub(super) fn attach(&self, client: u64, replay_title: bool) -> (String, Receiver<Vec<u8>>) {
        let (sender, output) = mpsc::sync_channel(BACKLOG);
        let _input = lock(&self.input);
        let mut screen = lock(&self.screen);
        if !screen.ended {
            screen.observer = Some((client, sender));
        }
        (screen.modes.enter(replay_title), output)
    }

    /// Lets the Client `client` go, if it is the attached one.
    pub(super) fn detach(&self, client: u64) {
        let mut screen = lock(&self.screen);
        if (screen.observer.as_ref()).is_some_and(|(attached, _)| *attached == client) {
            screen.observer = None;
        }
    }

    /// Sends the attached Client, if any, to the agent view.
    pub(super) fn send_to_view(&self) {
        let mut screen = lock(&self.screen);
        screen.left = screen.observer.take().map(|(client, _)| client);
    }

    /// Sends the Client `client` the console's `output` on `file` until it is let go, then why:
    /// another Client took its place, the Session sent it to the agent view, or the console
    /// ended.
    pub(super) fn forward(&self, mut file: File, output: Receiver<Vec<u8>>, client: u64) {
        for bytes in output {
            if file.write_all(&frame(OUTPUT, &bytes)).is_err() {
                self.detach(client);
                return;
            }
        }
        let last = {
            let screen = lock(&self.screen);
            match (screen.ended, screen.left == Some(client)) {
                (true, _) => frame(ENDED, &[]),
                (false, true) => frame(LEFT, &[]),
                (false, false) => frame(REPLACED, REPLACED_NOTICE.as_bytes()),
            }
        };
        let _ = file.write_all(&last);
    }

    /// The console's output the service has kept, oldest first.
    #[cfg(feature = "testing")]
    pub(super) fn output(&self) -> Vec<u8> {
        lock(&self.screen).kept.iter().copied().collect()
    }
}

pub(super) fn dimensions(columns: u16, rows: u16) -> [u8; 4] {
    let [c0, c1] = columns.to_le_bytes();
    let [r0, r1] = rows.to_le_bytes();
    [c0, c1, r0, r1]
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attaching_after_the_last_output_does_not_wait_for_another_frame() {
        let terminal = Terminal {
            input: Mutex::new(File::open("NUL").unwrap()),
            screen: Arc::new(Mutex::new(Screen {
                ended: true,
                ..Screen::default()
            })),
        };
        let (_, output) = terminal.attach(1, true);
        assert_eq!(output.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }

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
            let connected = Terminal::connect(&name, std::process::id(), "k", (200, 50));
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
                let connected = Terminal::connect(&name, std::process::id(), "k", (200, 50));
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
        let result = Terminal::connect(&name, 0, "k", (200, 50));
        assert!(matches!(result,Err(error) if error.kind()==io::ErrorKind::PermissionDenied));
        drop(listener);
    }
}
