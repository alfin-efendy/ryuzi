//! Run a scripted terminal scenario against a console program through a Windows
//! pseudo console and record what a terminal would show after each step.
//!
//! Usage: conpty-capture <scenario.json> <new-output-dir>

mod conpty;
mod fsobs;
mod keys;
mod screen;

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::GetSystemTimes;

use conpty::{Output, Session};
use screen::{Replies, Screen};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let ran = match args.as_slice() {
        [_, mode, bytes, columns, rows] if mode == "--render" => {
            render(Path::new(bytes), columns, rows)
        }
        [_, scenario, out_dir] => run(Path::new(scenario), Path::new(out_dir)),
        _ => {
            eprintln!("usage: conpty-capture <scenario.json> <new-output-dir>");
            eprintln!("       conpty-capture --render <output-bytes> <columns> <rows>");
            return ExitCode::from(2);
        }
    };
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("conpty-capture: {e}");
            ExitCode::FAILURE
        }
    }
}

type Result<T> = std::result::Result<T, String>;

/// `--render <bytes> <columns> <rows>`: prints the screen a terminal of that size shows after the
/// bytes of the file, as a step records a screen. No program runs.
fn render(bytes: &Path, columns: &str, rows: &str) -> Result<()> {
    let size = |text: &str| {
        (text.parse::<usize>().ok())
            .filter(|cells| *cells > 0)
            .ok_or_else(|| format!("not a size: {text}"))
    };
    let mut screen = Screen::new(size(columns)?, size(rows)?, 0, Replies::None);
    let mut parser: anstyle_parse::Parser = anstyle_parse::Parser::default();
    for byte in fs::read(bytes).map_err(|e| format!("{}: {e}", bytes.display()))? {
        parser.advance(&mut screen, byte);
    }
    println!("{}", screen.snapshot());
    Ok(())
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn u64_field(v: &Value, key: &str, default: u64) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(default)
}

fn masked_env(env: &BTreeMap<String, String>) -> Value {
    let mut out = Map::new();
    for (k, v) in env {
        let upper = k.to_uppercase();
        let secret = ["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL"]
            .iter()
            .any(|s| upper.contains(s));
        out.insert(k.clone(), json!(if secret { "<set>" } else { v.as_str() }));
    }
    Value::Object(out)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// Sends an empty POST to a loopback URL (for example a mock provider's tick
/// route) and returns the response status. Other hosts are refused.
fn post_loopback(url: &str) -> Result<u16> {
    post_loopback_by(url, POST_LIMIT, send_request)
}

/// How long a post may take to be sent, and then its response to come.
const POST_LIMIT: Duration = Duration::from_secs(5);
/// Windows has no socket buffer left (WSAENOBUFS): a loaded computer frees some soon.
const NO_BUFFERS: i32 = 10055;

/// Connects to `addr` and sends `request` in one write.
fn send_request(addr: &SocketAddr, request: &str, limit: Duration) -> io::Result<TcpStream> {
    let mut stream = TcpStream::connect_timeout(addr, limit)?;
    stream.write_all(request.as_bytes())?;
    Ok(stream)
}

/// [`post_loopback`], its request sent by `send` within `limit`. A request that Windows had no
/// socket buffer for did not leave, so it is sent again. Any other failure ends the post, and so
/// does one after the request was sent: a second request would release more events.
fn post_loopback_by(
    url: &str,
    limit: Duration,
    mut send: impl FnMut(&SocketAddr, &str, Duration) -> io::Result<TcpStream>,
) -> Result<u16> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("post: only http:// URLs")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let addr: SocketAddr = authority
        .replace("localhost", "127.0.0.1")
        .parse()
        .map_err(|e| format!("post {url}: {e}"))?;
    if !addr.ip().is_loopback() {
        return Err(format!("post {url}: not a loopback address"));
    }
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let begin = Instant::now();
    let stream = loop {
        let left = limit.saturating_sub(begin.elapsed());
        match send(&addr, &request, left.max(Duration::from_millis(1))) {
            Err(e) if e.raw_os_error() == Some(NO_BUFFERS) && !left.is_zero() => {
                thread::sleep(Duration::from_millis(50).min(left));
            }
            sent => break sent.map_err(|e| format!("post {url}: {e}"))?,
        }
    };
    stream
        .set_read_timeout(Some(limit))
        .map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut line)
        .map_err(|e| format!("post {url}: {e}"))?;
    line.split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("post {url}: bad status line {line:?}"))
}

struct Runner {
    session: Session,
    rx: Receiver<Output>,
    screen: Screen,
    parser: anstyle_parse::Parser,
    out_dir: PathBuf,
    timing: File,
    /// Scenario field `fastAfterExit`: once the program has exited, the gap after a key is
    /// skipped and a settle needs at most [`AFTER_EXIT_QUIET_MS`] without output.
    fast_after_exit: bool,
    raw: File,
    chunks: File,
    inputs: File,
    steps: File,
    raw_len: u64,
    start: Instant,
    last_output: Instant,
    /// When this step last sent input.
    last_input: Option<Instant>,
    /// When each input of the run was written, and the processors' times then.
    written: Vec<(Instant, [u64; 2])>,
    /// A wait gave up because the program took its input in time ([`Runner::in_time`]).
    in_vain: bool,
    /// Scenario field `settle.inputLog`.
    progress: Option<Progress>,
    /// What the program had read before the step's last input.
    read_before: usize,
    /// The units it had read then, and with those of the text the step wrote.
    units_before: usize,
    units_written: Option<usize>,
    /// Whether the step gave the console another size, which it repaints before the program does.
    resized: bool,
    output_closed: bool,
    exit: Option<(u32, u64)>,
    observe: Vec<(String, PathBuf)>,
    fs_state: Vec<BTreeMap<String, fsobs::Entry>>,
    copy_limit: u64,
    input_encoding: String,
    quiet_ms: u64,
    max_ms: u64,
    unanswered_ms: u64,
    step_index: usize,
    last_raw: u64,
    last_event: usize,
    last_scrolled: u64,
}

/// The input the program says it read and handled, line by line in the file `settle.inputLog`
/// names: `<pid> read <n>` and `<pid> done <n>`.
struct Progress {
    path: PathBuf,
    file: Option<File>,
    line: Vec<u8>,
    /// The process that read last. What another one left unhandled no longer matters.
    pid: u32,
    /// The texts read so far.
    count: usize,
    /// Their UTF-16 units, where the program says how many.
    units: usize,
    read: u64,
    done: Option<u64>,
    /// When the last `done` was seen.
    done_at: Option<Instant>,
}

impl Progress {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            file: None,
            line: Vec::new(),
            pid: 0,
            count: 0,
            units: 0,
            read: 0,
            done: None,
            done_at: None,
        }
    }

    /// Takes the lines written since the last call.
    fn follow(&mut self) {
        if self.file.is_none() {
            self.file = File::open(&self.path).ok();
        }
        let Some(file) = &mut self.file else { return };
        let mut new = Vec::new();
        if file.read_to_end(&mut new).is_err() {
            return;
        }
        for byte in new {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = String::from_utf8_lossy(&std::mem::take(&mut self.line)).into_owned();
            self.take(&line);
        }
    }

    fn take(&mut self, line: &str) {
        let fields: Vec<&str> = line.split(' ').collect();
        let &[pid, what, at, ref units @ ..] = &fields[..] else {
            return;
        };
        let units = units.first();
        let (Ok(pid), Ok(at)) = (pid.parse(), at.parse()) else {
            return;
        };
        match what {
            "read" => {
                if pid != self.pid {
                    self.pid = pid;
                    self.done = None;
                }
                self.count += 1;
                self.units += units.and_then(|units| units.parse().ok()).unwrap_or(0);
                self.read = at;
            }
            "done" if pid == self.pid => {
                self.done = Some(at);
                self.done_at = Some(Instant::now());
            }
            _ => {}
        }
    }

    /// Whether another program takes the input of the one that read last, which says so: what it
    /// has read and handled is not known then.
    fn lent(&self) -> bool {
        self.done == Some(u64::MAX)
    }

    /// Whether the program has read input that it has not handled yet.
    fn busy(&self) -> bool {
        self.count > 0 && self.done.is_none_or(|done| done < self.read)
    }
}

/// How long a settle waits for a program that is busy with input: longer than a loaded machine
/// takes, the limit only ends a hang.
const BUSY_MAX_MS: u64 = 60_000;

/// How long a program that was terminated or lost its console has to end: longer than a loaded
/// machine takes, the limit only ends a hang.
const END_MAX_MS: u64 = 60_000;

/// The quiet window while the program, which reports what it reads, has not read the step's
/// input, or only a part of its text.
const UNREAD_MS: u64 = 10_000;

/// The longest quiet window a settle needs after the program exited, with `fastAfterExit`.
const AFTER_EXIT_QUIET_MS: u64 = 50;

/// The step actions, as `timing.jsonl` names a step's kind.
const ACTIONS: [&str; 19] = [
    "keys",
    "text",
    "paste",
    "raw",
    "resize",
    "post",
    "sleepMs",
    "waitFor",
    "waitForInverse",
    "waitForNotInverse",
    "waitForBackground",
    "waitForTitleChange",
    "waitForTitle",
    "waitForGone",
    "waitForUnderlined",
    "waitExit",
    "terminate",
    "closeConsole",
    "snapshot",
];

/// For how long the machine's processors were idle, and for how long they ran in all.
fn processors() -> [u64; 2] {
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut times = [zero; 3];
    let [idle, kernel, user] = &mut times;
    // SAFETY: three writable times; the kernel's holds the idle time too.
    unsafe { GetSystemTimes(idle, kernel, user) };
    let [idle, kernel, user] =
        times.map(|time| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime));
    [idle, kernel + user]
}

impl Runner {
    fn ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Whether the program has exited and the scenario asked to hurry after that.
    fn hurry(&self) -> bool {
        self.fast_after_exit && self.exit.is_some()
    }

    fn ingest(&mut self, at: Instant, bytes: &[u8]) -> Result<()> {
        self.raw.write_all(bytes).map_err(|e| e.to_string())?;
        let at_ms = at.duration_since(self.start).as_millis() as u64;
        writeln!(
            self.chunks,
            "{}",
            json!({ "atMs": at_ms, "offset": self.raw_len, "len": bytes.len() })
        )
        .map_err(|e| e.to_string())?;
        for (i, b) in bytes.iter().enumerate() {
            self.screen.offset = self.raw_len + i as u64;
            self.parser.advance(&mut self.screen, *b);
        }
        self.raw_len += bytes.len() as u64;
        self.last_output = at;
        if !self.screen.replies.is_empty() {
            let reply = std::mem::take(&mut self.screen.replies);
            self.send(&String::from_utf8_lossy(&reply), "reply")?;
        }
        Ok(())
    }

    fn check_exit(&mut self) {
        if self.exit.is_none() {
            if let Some(code) = self.session.exit_code() {
                self.exit = Some((code, self.ms()));
            }
        }
    }

    fn pump_once(&mut self, wait: Duration) -> Result<()> {
        if self.output_closed {
            thread::sleep(wait);
        } else {
            match self.rx.recv_timeout(wait) {
                Ok(Output::Data(at, bytes)) => self.ingest(at, &bytes)?,
                Ok(Output::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    self.output_closed = true
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.check_exit();
        Ok(())
    }

    fn pump_for(&mut self, ms: u64) -> Result<()> {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            self.pump_once(Duration::from_millis(10).min(until - Instant::now()))?;
        }
        Ok(())
    }

    /// Whether the running program is busy with input it read ([`Progress`]), and when it had
    /// handled the last of it, `begin` at the earliest.
    fn handled(&mut self, begin: Instant) -> (bool, Instant) {
        let Some(progress) = &mut self.progress else {
            return (false, begin);
        };
        progress.follow();
        let from = begin.max(progress.done_at.unwrap_or(begin));
        (self.exit.is_none() && progress.busy(), from)
    }

    /// Whether a program that reports its input has read none since the last one was written.
    fn unread(&self) -> bool {
        (self.progress.as_ref())
            .is_some_and(|read| read.count > 0 && read.count == self.read_before && !read.lent())
    }

    fn settle(&mut self, quiet: u64, max: u64) -> Result<&'static str> {
        let begin = Instant::now();
        loop {
            // The program answers from the end of its work on, not from the input on.
            let (busy, from) = self.handled(begin);
            let unread = self.unread();
            // It can read a text in parts, and answer each.
            let parts = self.progress.as_ref().zip(self.units_written);
            let partly = parts.is_some_and(|(read, written)| {
                read.units > self.units_before && read.units < written
            });
            if busy {
                if begin.elapsed() >= Duration::from_millis(BUSY_MAX_MS) {
                    return Ok("busy");
                }
                self.pump_once(Duration::from_millis(10))?;
                continue;
            }
            let unanswered = (self.last_input).is_some_and(|input| self.last_output < input);
            let unread = partly || unread && (unanswered || self.resized);
            let quiet = match (self.hurry(), unanswered) {
                (true, _) => quiet.min(AFTER_EXIT_QUIET_MS),
                _ if unread => quiet.max(UNREAD_MS),
                (false, true) => quiet.max(self.unanswered_ms),
                (false, false) => quiet,
            };
            let since = self.last_output.max(from);
            if since.elapsed() >= Duration::from_millis(quiet) {
                return Ok("quiet");
            }
            let max = if unread { max.max(UNREAD_MS) } else { max };
            if from.elapsed() >= Duration::from_millis(max) {
                return Ok("max");
            }
            if self.output_closed && self.exit.is_some() {
                return Ok("closed");
            }
            self.pump_once(Duration::from_millis(10))?;
        }
    }

    fn screen_text(&self) -> String {
        self.screen
            .visible()
            .iter()
            .map(|l| l.text())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The underlined words of the last row that starts with `start`; none without such a row.
    fn underlined(&self, start: &str) -> Option<Vec<String>> {
        let line = (self.screen.visible().iter()).rfind(|line| line.text().starts_with(start))?;
        let runs = line.cells.split(|cell| !cell.attrs.underline);
        let words = runs.map(|run| run.iter().map(|cell| cell.text.as_str()).collect());
        Some(words.filter(|word: &String| !word.is_empty()).collect())
    }

    /// Waits up to `timeout` milliseconds until `done`. They count from when a program that
    /// reports its input has handled all of it: until then it may still be about to answer.
    fn wait_until(&mut self, timeout: u64, mut done: impl FnMut(&Runner) -> bool) -> Result<bool> {
        let begin = Instant::now();
        loop {
            if done(self) {
                return Ok(true);
            }
            let (busy, from) = self.handled(begin);
            let limit = match busy {
                true => timeout.max(BUSY_MAX_MS),
                false => timeout,
            };
            if from.elapsed() >= Duration::from_millis(limit) {
                return Ok(false);
            }
            if self.output_closed && self.exit.is_some() {
                return Ok(done(self));
            }
            self.pump_once(Duration::from_millis(10))?;
        }
    }

    /// Waits for output that arrives from now on until it contains `pattern`,
    /// even across chunk boundaries, and returns the chunk that completed the
    /// match. Returns `None` on timeout or when the output closes first.
    fn wait_for_raw(&mut self, pattern: &[u8], timeout: u64) -> Result<Option<Value>> {
        let begin = Instant::now();
        let mut seen = Vec::new();
        while !self.output_closed && begin.elapsed() < Duration::from_millis(timeout) {
            match self.rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Output::Data(at, bytes)) => {
                    let offset = self.raw_len;
                    self.ingest(at, &bytes)?;
                    seen.extend_from_slice(&bytes);
                    if contains(&seen, pattern) {
                        let at_ms = at.duration_since(self.start).as_millis() as u64;
                        return Ok(Some(
                            json!({ "atMs": at_ms, "offset": offset, "len": bytes.len() }),
                        ));
                    }
                }
                Ok(Output::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    self.output_closed = true
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.check_exit();
        }
        Ok(None)
    }

    fn send(&mut self, data: &str, origin: &str) -> Result<()> {
        let at = self.ms();
        if origin != "reply" {
            self.note_input();
        }
        let written = self.session.write(data.as_bytes());
        writeln!(
            self.inputs,
            "{}",
            json!({ "atMs": at, "step": self.step_index, "origin": origin, "data": data, "error": written.as_ref().err().map(|e| e.to_string()) })
        )
        .map_err(|e| e.to_string())?;
        written.map_err(|e| e.to_string())
    }

    fn win32(&self) -> bool {
        match self.input_encoding.as_str() {
            "vt" => false,
            "win32" => true,
            _ => self.screen.dec(9001),
        }
    }

    fn fs_changes(&mut self) -> Result<Value> {
        let mut out = Map::new();
        for i in 0..self.observe.len() {
            let (label, root) = self.observe[i].clone();
            let now = fsobs::scan(&root);
            let changes = fsobs::diff(&self.fs_state[i], &now);
            for change in &changes {
                let rel = change["path"].as_str().unwrap_or_default();
                let copy = change["change"] != "removed"
                    && change["kind"] == "file"
                    && change["size"].as_u64().unwrap_or(u64::MAX) <= self.copy_limit;
                if copy {
                    let dest = self
                        .out_dir
                        .join("files")
                        .join(format!("{:02}", self.step_index))
                        .join(&label)
                        .join(rel);
                    if let Some(parent) = dest.parent() {
                        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let _ = fs::copy(root.join(rel), &dest);
                }
            }
            if !changes.is_empty() {
                out.insert(label, Value::Array(changes));
            }
            self.fs_state[i] = now;
        }
        Ok(Value::Object(out))
    }

    fn snapshot(&mut self, label: &str, action: &Value, outcome: Value) -> Result<Value> {
        let new_lines = (self.screen.scrolled_total - self.last_scrolled) as usize;
        let available = self.screen.scrollback.len();
        let new_scrollback: Vec<String> = self.screen.scrollback
            [available.saturating_sub(new_lines)..]
            .iter()
            .map(|l| l.text())
            .collect();
        let events: Vec<Value> = self.screen.events[self.last_event..].to_vec();
        let record = json!({
            "index": self.step_index,
            "label": label,
            "action": action,
            "atMs": self.ms(),
            "outcome": outcome,
            "screen": self.screen.snapshot(),
            "newScrollback": new_scrollback,
            "rawRange": [self.last_raw, self.raw_len],
            "events": events,
            "process": match self.exit {
                Some((code, at)) => json!({ "running": false, "exitCode": code, "exitedAtMs": at }),
                None => json!({ "running": true }),
            },
            "filesystem": self.fs_changes()?,
        });
        writeln!(self.steps, "{record}").map_err(|e| e.to_string())?;
        self.last_raw = self.raw_len;
        self.last_event = self.screen.events.len();
        self.last_scrolled = self.screen.scrolled_total;
        Ok(record)
    }

    /// Presses `keys`, each followed by `gap` milliseconds.
    fn press(&mut self, keys: &[Value], gap: u64) -> Result<()> {
        for key in keys {
            let spec = key.as_str().ok_or("keys must be strings")?;
            let encoded = keys::encode_key(spec, self.win32(), self.screen.dec(1))?;
            self.send(&encoded, &format!("key:{spec}"))?;
            if !self.hurry() {
                self.pump_for(gap)?;
            }
        }
        Ok(())
    }

    /// [`Runner::wait_until`] for a wait step. While it is not met, the input of the step's
    /// `again` is written every `everyMs`, counted as that wait counts: for a key whose answer
    /// shows, or that means something, only for a moment, which a busy program can let pass.
    fn wait(
        &mut self,
        step: &Value,
        timeout: u64,
        mut done: impl FnMut(&Runner) -> bool,
    ) -> Result<bool> {
        let Some(again) = step.get("again") else {
            return self.wait_until(timeout, done);
        };
        let every = u64_field(again, "everyMs", 1000);
        let begin = Instant::now();
        loop {
            let left = timeout.saturating_sub(begin.elapsed().as_millis() as u64);
            if self.wait_until(every.min(left), &mut done)? {
                return Ok(true);
            }
            if left <= every || self.exit.is_some() {
                return Ok(false);
            }
            // The last press can still be answered: another would come on top of its answer.
            let pressed = self.last_input.unwrap_or(begin);
            if self.unread() && pressed.elapsed() < Duration::from_millis(UNREAD_MS) {
                continue;
            }
            if self.in_time(again) {
                self.in_vain = true;
                return Ok(false);
            }
            if let Some(keys) = again.get("keys").and_then(Value::as_array) {
                self.press(keys, u64_field(again, "gapMs", 60))?;
            } else {
                self.send(
                    str_field(again, "raw").ok_or("again needs keys or raw")?,
                    "raw",
                )?;
            }
        }
    }

    /// Whether a program that reports its input had handled the last `presses` ones within
    /// `withinMs` of the first of them, while the machine's processors were idle for at least
    /// `idlePercent` percent. What they ask must have shown then: pressed again, a key that the
    /// program missed would go unseen.
    fn in_time(&self, again: &Value) -> bool {
        let presses = u64_field(again, "presses", 1).max(1) as usize;
        let within = Duration::from_millis(u64_field(again, "withinMs", 400));
        let first = self.written.iter().rev().nth(presses - 1);
        let (Some(progress), Some((first, before))) = (&self.progress, first) else {
            return false;
        };
        let handled = progress
            .done_at
            .filter(|_| progress.count > self.read_before && !progress.busy() && !progress.lent());
        let [idle, all] = processors();
        let idle = idle.saturating_sub(before[0]) * 100 / all.saturating_sub(before[1]).max(1);
        handled.is_some_and(|at| at.duration_since(*first) < within)
            && idle >= u64_field(again, "idlePercent", 30)
    }

    /// What the program reads from now on answers this input.
    fn note_input(&mut self) {
        self.last_input = Some(Instant::now());
        self.written.push((Instant::now(), processors()));
        if let Some(progress) = &mut self.progress {
            progress.follow();
            self.read_before = progress.count;
            self.units_before = progress.units;
        }
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "One arm for each action a capture step can name, then the settling, snapshot and timing that they all share."
    )]
    fn step(&mut self, step: &Value) -> Result<Value> {
        let label = str_field(step, "label").unwrap_or("").to_string();
        let mut outcome = Map::new();
        let gap = u64_field(step, "gapMs", 60);
        let timeout = u64_field(step, "timeoutMs", 15000);
        let mut settle = true;
        let begin = self.ms();
        self.last_input = None;
        self.units_written = None;
        self.resized = false;
        self.in_vain = false;
        if let Some(keys) = step.get("keys").and_then(Value::as_array) {
            self.press(keys, gap)?;
        } else if let Some(text) = str_field(step, "text") {
            let char_gap = u64_field(step, "charGapMs", 0);
            if char_gap == 0 {
                let encoded = keys::encode_text(text, self.win32());
                self.send(&encoded, "text")?;
                self.units_written = Some(self.units_before + text.encode_utf16().count());
            } else {
                for c in text.chars() {
                    let encoded = keys::encode_text(&c.to_string(), self.win32());
                    self.send(&encoded, "text")?;
                    self.pump_for(char_gap)?;
                }
            }
        } else if let Some(text) = str_field(step, "paste") {
            let normalized = match str_field(step, "lineEndings").unwrap_or("cr") {
                "lf" => text.replace("\r\n", "\n"),
                "crlf" => text.replace("\r\n", "\n").replace('\n', "\r\n"),
                _ => text.replace("\r\n", "\r").replace('\n', "\r"),
            };
            let bracketed = match str_field(step, "bracketed").unwrap_or("auto") {
                "always" => true,
                "never" => false,
                _ => self.screen.dec(2004),
            };
            outcome.insert("bracketed".into(), json!(bracketed));
            let data = if bracketed {
                format!("\x1b[200~{normalized}\x1b[201~")
            } else {
                normalized
            };
            self.send(&data, "paste")?;
        } else if let Some(raw) = str_field(step, "raw") {
            self.send(raw, "raw")?;
        } else if let Some(size) = step.get("resize") {
            let columns = u64_field(size, "columns", 0) as usize;
            let rows = u64_field(size, "rows", 0) as usize;
            if columns < 2 || rows < 1 {
                return Err("resize needs columns and rows".into());
            }
            self.note_input();
            self.resized = true;
            self.screen.resize(columns, rows);
            self.session
                .resize(columns as u16, rows as u16)
                .map_err(|e| e.to_string())?;
        } else if let Some(url) = str_field(step, "post") {
            let status = post_loopback(url)?;
            outcome.insert("status".into(), json!(status));
        } else if let Some(ms) = step.get("sleepMs").and_then(Value::as_u64) {
            self.pump_for(ms)?;
            settle = false;
        } else if let Some(want) = step.get("waitFor") {
            let texts: Vec<String> = match want {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
                _ => return Err("waitFor must be a string or array".into()),
            };
            let found = self.wait(step, timeout, |r| {
                let screen = r.screen_text();
                texts.iter().any(|t| screen.contains(t.as_str()))
            })?;
            outcome.insert("matched".into(), json!(found));
        } else if let Some(cell) = step.get("waitForInverse") {
            let [row, column]: [usize; 2] = serde_json::from_value(cell.clone())
                .map_err(|_| "waitForInverse needs [row, column]")?;
            let found = self.wait(step, timeout, |r| {
                r.screen
                    .visible()
                    .get(row)
                    .and_then(|line| line.cells.get(column))
                    .is_some_and(|cell| cell.attrs.inverse)
            })?;
            outcome.insert("matched".into(), json!(found));
        } else if let Some(cell) = step.get("waitForNotInverse") {
            let [row, column]: [usize; 2] = serde_json::from_value(cell.clone())
                .map_err(|_| "waitForNotInverse needs [row, column]")?;
            let found = self.wait(step, timeout, |r| {
                !r.screen
                    .visible()
                    .get(row)
                    .and_then(|line| line.cells.get(column))
                    .is_some_and(|cell| cell.attrs.inverse)
            })?;
            outcome.insert("matched".into(), json!(found));
        } else if let Some(want) = step.get("waitForUnderlined") {
            let start = str_field(want, "row").ok_or("waitForUnderlined needs row")?;
            let words: Vec<String> = serde_json::from_value(want["words"].clone())
                .map_err(|_| "waitForUnderlined needs words")?;
            let found = self.wait(step, timeout, |r| {
                r.underlined(start).is_some_and(|shown| shown == words)
            })?;
            outcome.insert("matched".into(), json!(found));
        } else if let Some(cell) = step.get("waitForBackground") {
            let (row, column, colour): (usize, usize, String) =
                serde_json::from_value(cell.clone())
                    .map_err(|_| "waitForBackground needs [row, column, colour]")?;
            let found = self.wait(step, timeout, |r| {
                r.screen
                    .visible()
                    .get(row)
                    .and_then(|line| line.cells.get(column))
                    .is_some_and(|cell| cell.attrs.bg.describe() == colour)
            })?;
            outcome.insert("matched".into(), json!(found));
        } else if step.get("waitForTitleChange").is_some() {
            let title = self.screen.title.clone();
            let changed = self.wait(step, timeout, |r| r.screen.title != title)?;
            outcome.insert("matched".into(), json!(changed));
        } else if let Some(title) = str_field(step, "waitForTitle") {
            let title = title.to_string();
            let found = self.wait(step, timeout, |r| r.screen.title.contains(title.as_str()))?;
            outcome.insert("matched".into(), json!(found));
        } else if let Some(gone) = str_field(step, "waitForGone") {
            let gone = gone.to_string();
            let cleared = self.wait(step, timeout, |r| !r.screen_text().contains(gone.as_str()))?;
            outcome.insert("matched".into(), json!(cleared));
        } else if step.get("waitExit").is_some() {
            let exited = self.wait(step, timeout, |r| r.exit.is_some())?;
            outcome.insert("matched".into(), json!(exited));
        } else if let Some(code) = step.get("terminate").and_then(Value::as_u64) {
            if let Some(pattern) = str_field(step, "whenRaw") {
                let chunk = self.wait_for_raw(pattern.as_bytes(), timeout)?;
                outcome.insert("matched".into(), json!(chunk.is_some()));
                outcome.insert("triggerChunk".into(), chunk.unwrap_or(Value::Null));
            }
            outcome.insert("terminatedAtMs".into(), json!(self.ms()));
            outcome.insert("rawOffsetAtTerminate".into(), json!(self.raw_len));
            outcome.insert(
                "synchronizedOutputAtTerminate".into(),
                json!(self.screen.dec(2026)),
            );
            self.session.terminate(code as u32);
            self.wait_until(END_MAX_MS, |r| r.exit.is_some())?;
        } else if step.get("closeConsole").is_some() {
            self.session.close_console();
            self.wait_until(END_MAX_MS, |r| r.exit.is_some())?;
        } else if step.get("snapshot").is_none() {
            return Err(format!("step has no action: {step}"));
        }
        let acted = self.ms();
        if settle && step.get("settle") != Some(&Value::Bool(false)) {
            let quiet = u64_field(step, "quietMs", self.quiet_ms);
            let max = u64_field(step, "maxMs", self.max_ms);
            let by = self.settle(quiet, max)?;
            outcome.insert("settledBy".into(), json!(by));
        }
        let settled = self.ms();
        let timing = json!({
            "label": label,
            "kind": ACTIONS.iter().find(|kind| step.get(**kind).is_some()).copied().unwrap_or("?"),
            "beginMs": begin,
            "actionMs": acted - begin,
            "settleMs": settled - acted,
            "settledBy": outcome.get("settledBy"),
            "matched": outcome.get("matched"),
            "nKeys": step.get("keys").and_then(Value::as_array).map(Vec::len),
            "outputSinceMs": self.last_output.duration_since(self.start).as_millis() as u64,
        });
        let mut action = step.clone();
        if let Some(obj) = action.as_object_mut() {
            obj.remove("label");
        }
        let record = self.snapshot(&label, &action, Value::Object(outcome))?;
        let snapshot_ms = self.ms() - settled;
        writeln!(
            self.timing,
            "{}",
            json!({ "step": timing, "snapshotMs": snapshot_ms })
        )
        .map_err(|e| e.to_string())?;
        Ok(record)
    }
}

fn run(scenario_path: &Path, out_dir: &Path) -> Result<()> {
    let text = fs::read_to_string(scenario_path)
        .map_err(|e| format!("{}: {e}", scenario_path.display()))?;
    let scenario: Value = serde_json::from_str(&text).map_err(|e| format!("scenario: {e}"))?;
    if out_dir.exists()
        && fs::read_dir(out_dir)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err(format!("{} is not empty", out_dir.display()));
    }
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let executable = str_field(&scenario, "executable").ok_or("scenario.executable is required")?;
    let args: Vec<String> = scenario
        .get("args")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let cwd = PathBuf::from(str_field(&scenario, "cwd").ok_or("scenario.cwd is required")?);
    let mut environment = BTreeMap::new();
    for name in scenario
        .get("inheritEnv")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = name.as_str().ok_or("inheritEnv entries must be strings")?;
        if let Ok(value) = env::var(name) {
            environment.insert(name.to_string(), value);
        }
    }
    if let Some(vars) = scenario.get("env").and_then(Value::as_object) {
        for (k, v) in vars {
            environment.insert(
                k.clone(),
                v.as_str().ok_or("env values must be strings")?.to_string(),
            );
        }
    }
    let size = scenario.get("size").ok_or("scenario.size is required")?;
    let columns = u64_field(size, "columns", 120) as usize;
    let rows = u64_field(size, "rows", 40) as usize;
    let reply_mode = match str_field(&scenario, "replies").unwrap_or("none") {
        "cursor" => Replies::Cursor,
        _ => Replies::None,
    };
    let observe: Vec<(String, PathBuf)> = scenario
        .get("observe")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|p| (k.clone(), PathBuf::from(p))))
                .collect()
        })
        .unwrap_or_default();
    let fs_state: Vec<_> = observe.iter().map(|(_, p)| fsobs::scan(p)).collect();
    let initial_fs = fs_state.clone();

    fs::write(out_dir.join("scenario.json"), &text).map_err(|e| e.to_string())?;
    let create = |name: &str| File::create(out_dir.join(name)).map_err(|e| e.to_string());
    let (raw, chunks, inputs, steps) = (
        create("raw.vt")?,
        create("chunks.jsonl")?,
        create("input.jsonl")?,
        create("steps.jsonl")?,
    );
    let timing = create("timing.jsonl")?;

    let start = Instant::now();
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let (session, rx) = Session::spawn(
        executable,
        &args,
        &cwd,
        &environment,
        columns as u16,
        rows as u16,
    )
    .map_err(|e| format!("spawn {executable}: {e}"))?;
    let pid = session.pid;
    let settle = scenario.get("settle").cloned().unwrap_or(Value::Null);
    let mut runner = Runner {
        session,
        rx,
        screen: Screen::new(
            columns,
            rows,
            u64_field(&scenario, "scrollback", 10000) as usize,
            reply_mode,
        ),
        parser: anstyle_parse::Parser::default(),
        out_dir: out_dir.to_path_buf(),
        timing,
        fast_after_exit: scenario.get("fastAfterExit") == Some(&Value::Bool(true)),
        raw,
        chunks,
        inputs,
        steps,
        raw_len: 0,
        start,
        last_output: start,
        last_input: None,
        progress: str_field(&settle, "inputLog").map(|path| Progress::new(path.into())),
        written: Vec::new(),
        in_vain: false,
        read_before: 0,
        units_before: 0,
        units_written: None,
        resized: false,
        output_closed: false,
        exit: None,
        observe,
        fs_state,
        copy_limit: u64_field(&scenario, "copyChangedFilesUpTo", 262144),
        input_encoding: str_field(&scenario, "inputEncoding")
            .unwrap_or("auto")
            .to_string(),
        quiet_ms: u64_field(&settle, "quietMs", 400),
        max_ms: u64_field(&settle, "maxMs", 4000),
        unanswered_ms: u64_field(&settle, "unansweredMs", 0),
        step_index: 0,
        last_raw: 0,
        last_event: 0,
        last_scrolled: 0,
    };

    let mut step_failures = Vec::new();
    let steps: Vec<Value> = scenario
        .get("steps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut skip_to = None;
    for (i, step) in steps.iter().enumerate() {
        if let Some(label) = skip_to {
            if str_field(step, "label") != Some(label) {
                continue;
            }
            skip_to = None;
        }
        runner.step_index = i;
        match runner.step(step) {
            Ok(record) => {
                let matched = record["outcome"].get("matched").and_then(Value::as_bool);
                if matched == Some(false) && step.get("required") == Some(&Value::Bool(true)) {
                    let reason = match runner.in_vain {
                        true => "the program took the input in time without what the wait is for",
                        false => "required wait did not match",
                    };
                    step_failures.push(json!({ "step": i, "reason": reason }));
                    break;
                }
                // A driver can inspect the completed snapshot and the application's
                // files before deciding whether another input should be delivered.
                if let Some(label) = str_field(step, "onStop") {
                    runner.steps.flush().map_err(|e| e.to_string())?;
                    let mut decision = String::new();
                    std::io::stdin()
                        .read_line(&mut decision)
                        .map_err(|e| e.to_string())?;
                    match decision.trim() {
                        "continue" => (),
                        "stop" => skip_to = Some(label),
                        _ => return Err("missing checkpoint decision".into()),
                    }
                }
            }
            Err(e) => {
                step_failures.push(json!({ "step": i, "reason": e }));
                break;
            }
        }
    }

    // Cleanup is part of the record: say whether the program was still running.
    runner.step_index = steps.len();
    let cleanup_begin = runner.ms();
    let still_running = runner.exit.is_none();
    if still_running {
        runner.session.terminate(0xC0DE);
        runner.wait_until(5000, |r| r.exit.is_some())?;
    }
    runner.settle(500, 3000)?;
    let cleanup_action =
        json!({ "cleanup": if still_running { "terminated by harness" } else { "none" } });
    runner.snapshot("after-exit", &cleanup_action, json!({}))?;
    runner.step_index += 1;
    runner.session.close_console();
    runner.wait_until(5000, |r| r.output_closed)?;
    runner.snapshot(
        "after-console-close",
        &json!({ "closeConsole": true }),
        json!({}),
    )?;
    runner.session.join_reader();
    let cleanup = json!({
        "beginMs": cleanup_begin,
        "ms": runner.ms() - cleanup_begin,
        "stillRunning": still_running,
    });
    writeln!(runner.timing, "{}", json!({ "cleanup": cleanup })).map_err(|e| e.to_string())?;

    let final_fs: Vec<Value> = runner
        .observe
        .iter()
        .zip(initial_fs.iter())
        .map(|((label, root), before)| {
            let after = fsobs::scan(root);
            let listing: Vec<Value> = after
                .iter()
                .map(|(p, e)| json!({ "path": p, "kind": if e.dir { "dir" } else { "file" }, "size": e.size }))
                .collect();
            json!({ "label": label, "changes": fsobs::diff(before, &after), "after": listing })
        })
        .collect();
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for e in &runner.screen.events {
        *by_kind
            .entry(e["kind"].as_str().unwrap_or("").to_string())
            .or_default() += 1;
    }
    let unhandled: Vec<&Value> = runner
        .screen
        .events
        .iter()
        .filter(|e| {
            e["kind"].as_str().is_some_and(|k| {
                k.starts_with("unhandled") || k == "query" || k == "dcs" || k == "osc"
            })
        })
        .collect();
    let result = json!({
        "harness": { "name": env!("CARGO_PKG_NAME"), "version": env!("CARGO_PKG_VERSION") },
        "executable": executable,
        "args": args,
        "cwd": cwd.to_string_lossy(),
        "environment": masked_env(&environment),
        "initialSize": { "columns": columns, "rows": rows },
        "pid": pid,
        "startedAtUnixMs": started.as_millis() as u64,
        "exit": match runner.exit {
            Some((code, at)) => json!({ "code": code, "atMs": at, "terminatedByHarness": still_running }),
            None => json!(null),
        },
        "durationMs": runner.ms(),
        "rawBytes": runner.raw_len,
        "stepFailures": step_failures,
        "finalScreen": runner.screen.snapshot(),
        "mainTranscript": runner.screen.main_transcript(),
        "eventCounts": by_kind,
        "queriesAndUninterpreted": unhandled,
        "filesystem": final_fs,
    });
    fs::write(
        out_dir.join("result.json"),
        serde_json::to_string_pretty(&result).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    let mut events = create("events.jsonl")?;
    for e in &runner.screen.events {
        writeln!(events, "{e}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{post_loopback, post_loopback_by, send_request, NO_BUFFERS};
    use std::io::{self, Read, Write};
    use std::time::Duration;

    #[test]
    fn post_reaches_only_loopback() {
        assert!(post_loopback("http://192.0.2.1:80/x")
            .unwrap_err()
            .contains("not a loopback"));
        assert!(post_loopback("https://127.0.0.1:1/x").is_err());

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 256];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0, "request head ended early");
                head.extend_from_slice(&buf[..n]);
            }
            stream
                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
            String::from_utf8_lossy(&head).into_owned()
        });
        assert_eq!(
            post_loopback(&format!("http://127.0.0.1:{port}/__mock/tick?n=2")).unwrap(),
            204
        );
        assert!(server
            .join()
            .unwrap()
            .starts_with("POST /__mock/tick?n=2 HTTP/1.1\r\n"));
    }

    #[test]
    fn a_post_without_a_socket_buffer_is_sent_again() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/tick", listener.local_addr().unwrap());
        let mut tries = 0;
        let status = post_loopback_by(&url, Duration::from_secs(5), |addr, request, limit| {
            tries += 1;
            if tries < 3 {
                return Err(io::Error::from_raw_os_error(NO_BUFFERS));
            }
            let sent = send_request(addr, request, limit)?;
            let (mut stream, _) = listener.accept()?;
            assert!(stream.read(&mut [0; 512])? > 0);
            stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n")?;
            Ok(sent)
        });
        assert_eq!(status, Ok(204));
        assert_eq!(tries, 3);
    }

    #[test]
    fn a_post_without_a_socket_buffer_fails_at_its_limit() {
        let limit = Duration::from_millis(200);
        let begin = std::time::Instant::now();
        let mut tries = 0;
        let failed = post_loopback_by("http://127.0.0.1:1/tick", limit, |_, _, _| {
            tries += 1;
            Err(io::Error::from_raw_os_error(NO_BUFFERS))
        });
        assert!(failed.unwrap_err().contains("os error 10055"));
        assert!(tries > 1, "sent once");
        assert!(begin.elapsed() >= limit);
    }

    #[test]
    fn a_post_that_fails_for_another_reason_is_not_sent_again() {
        // WSAECONNREFUSED and WSAECONNRESET.
        for code in [10061, 10054] {
            let mut tries = 0;
            let limit = Duration::from_secs(5);
            let failed = post_loopback_by("http://127.0.0.1:1/tick", limit, |_, _, _| {
                tries += 1;
                Err(io::Error::from_raw_os_error(code))
            });
            assert!(failed.unwrap_err().contains(&format!("os error {code}")));
            assert_eq!(tries, 1);
        }
    }

    #[test]
    fn terminate_when_raw_waits_for_the_output_then_kills() {
        let dir = std::env::temp_dir().join(format!("conpty-capture-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let comspec =
            std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        // `pause` keeps cmd running, so only the timed termination can end it.
        let scenario = serde_json::json!({
            "executable": comspec,
            "args": ["/d", "/s", "/c", "echo ready-marker&pause>nul"],
            "cwd": dir.to_string_lossy(),
            "inheritEnv": ["SystemRoot"],
            "size": { "columns": 80, "rows": 24 },
            "steps": [{ "label": "kill", "terminate": 7, "whenRaw": "ready-marker", "timeoutMs": 10000, "required": true }]
        });
        let scenario_path = dir.join("scenario.json");
        std::fs::write(&scenario_path, scenario.to_string()).unwrap();
        let out = dir.join("out");
        super::run(&scenario_path, &out).unwrap();

        let result: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("result.json")).unwrap())
                .unwrap();
        assert_eq!(result["exit"]["code"], 7);
        assert_eq!(result["exit"]["terminatedByHarness"], false);
        let steps = std::fs::read_to_string(out.join("steps.jsonl")).unwrap();
        let step: serde_json::Value = serde_json::from_str(steps.lines().next().unwrap()).unwrap();
        let outcome = &step["outcome"];
        assert_eq!(outcome["matched"], true);
        let chunk_end = outcome["triggerChunk"]["offset"].as_u64().unwrap()
            + outcome["triggerChunk"]["len"].as_u64().unwrap();
        assert!(outcome["rawOffsetAtTerminate"].as_u64().unwrap() >= chunk_end);
        let raw = std::fs::read(out.join("raw.vt")).unwrap();
        assert!(super::contains(&raw[..chunk_end as usize], b"ready-marker"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs PowerShell, which draws an `X` in inverse video at the top left and redraws it plain
    /// 1.5 s later ([`redrawn_cell`]).
    fn inverse_cell_then_plain(name: &str, steps: serde_json::Value) -> Vec<serde_json::Value> {
        redrawn_cell(name, ["7", "0"], steps)
    }

    /// Runs PowerShell, which draws an `X` at the top left with the first of the two `styles`,
    /// redraws it with the second 1.5 s later and then waits, with `steps` after its first output,
    /// and returns the steps' records.
    ///
    /// The scripts of these tests pause with `[Threading.Thread]::Sleep`: in an environment this
    /// small, a first cmdlet such as `Start-Sleep` can take half a minute to load.
    fn redrawn_cell(
        name: &str,
        [first, second]: [&str; 2],
        steps: serde_json::Value,
    ) -> Vec<serde_json::Value> {
        let dir =
            std::env::temp_dir().join(format!("conpty-capture-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let powershell = format!(r"{system_root}\System32\WindowsPowerShell\v1.0\powershell.exe");
        let script = format!(
            "$e=[char]27;[Console]::Write($e+'[{first}mX');[Threading.Thread]::Sleep(1500);\
             [Console]::Write($e+'[1;1H'+$e+'[{second}mX');[Threading.Thread]::Sleep(10000)"
        );
        let scenario = serde_json::json!({
            "executable": powershell,
            "args": ["-NoProfile", "-NoLogo", "-Command", script],
            "cwd": dir.to_string_lossy(),
            "inheritEnv": ["SystemRoot"],
            "size": { "columns": 80, "rows": 24 },
            "steps": steps
        });
        let scenario_path = dir.join("scenario.json");
        std::fs::write(&scenario_path, scenario.to_string()).unwrap();
        let out = dir.join("out");
        super::run(&scenario_path, &out).unwrap();
        let records = lines(&out.join("steps.jsonl"));
        let _ = std::fs::remove_dir_all(&dir);
        records
    }

    #[test]
    fn wait_for_not_inverse_waits_until_the_cell_is_drawn_plain() {
        let records = inverse_cell_then_plain(
            "not-inverse",
            serde_json::json!([
                { "label": "drawn", "waitForInverse": [0, 0], "timeoutMs": 20000, "required": true, "settle": false },
                { "label": "plain", "waitForNotInverse": [0, 0], "timeoutMs": 20000, "required": true }
            ]),
        );
        assert_eq!(records[0]["outcome"]["matched"], true);
        assert_eq!(records[1]["outcome"]["matched"], true, "{}", records[1]);
        // The redraw comes 1.5 s after the first draw, so the wait did not match at once.
        let drawn = records[0]["atMs"].as_u64().unwrap();
        let plain = records[1]["atMs"].as_u64().unwrap();
        assert!(plain - drawn >= 1000, "{drawn} {plain}");
        assert_eq!(
            records[1]["screen"]["rows"][0].as_str().unwrap().trim(),
            "X"
        );
    }

    #[test]
    fn wait_for_background_waits_until_the_cell_has_the_colour() {
        let records = redrawn_cell(
            "background",
            ["0", "48;2;55;55;55"],
            serde_json::json!([
                { "label": "drawn", "waitFor": "X", "timeoutMs": 20000, "required": true, "settle": false },
                { "label": "default", "waitForBackground": [0, 0, ""], "timeoutMs": 300, "settle": false },
                { "label": "marked", "waitForBackground": [0, 0, "#373737"], "timeoutMs": 20000, "required": true },
                { "label": "beside", "waitForBackground": [0, 1, "#373737"], "timeoutMs": 300 }
            ]),
        );
        let matched: Vec<&serde_json::Value> = records
            .iter()
            .map(|record| &record["outcome"]["matched"])
            .collect();
        assert_eq!(matched[..4], [true, true, true, false]);
        // The redraw comes 1.5 s after the first draw, so the wait did not match at once.
        let (drawn, marked) = (&records[0]["atMs"], &records[2]["atMs"]);
        assert!(marked.as_u64().unwrap() - drawn.as_u64().unwrap() >= 1000);
    }

    #[test]
    fn wait_for_title_change_waits_for_a_title_written_after_it_starts() {
        // The second write sets the title, and then draws a cell that nothing waits for.
        let records = redrawn_cell(
            "title",
            ["0", "1;1H'+$e+']0;later'+[char]7+$e+'[0"],
            serde_json::json!([
                { "label": "drawn", "waitFor": "X", "timeoutMs": 20000, "required": true, "settle": false },
                { "label": "changed", "waitForTitleChange": true, "timeoutMs": 20000, "required": true },
                { "label": "same", "waitForTitleChange": true, "timeoutMs": 300 },
                { "label": "titled", "waitForTitle": "ate", "timeoutMs": 300 },
                { "label": "other", "waitForTitle": "early", "timeoutMs": 300 }
            ]),
        );
        let matched: Vec<&serde_json::Value> = (records.iter().take(5))
            .map(|record| &record["outcome"]["matched"])
            .collect();
        assert_eq!(matched, [true, true, false, true, false], "{records:?}");
        assert_eq!(records[1]["screen"]["title"], "later");
    }

    #[test]
    fn wait_for_not_inverse_times_out_while_the_cell_stays_inverse() {
        let records = inverse_cell_then_plain(
            "still-inverse",
            serde_json::json!([
                { "label": "drawn", "waitForInverse": [0, 0], "timeoutMs": 20000, "required": true, "settle": false },
                { "label": "still", "waitForNotInverse": [0, 0], "timeoutMs": 300 }
            ]),
        );
        assert_eq!(records[0]["outcome"]["matched"], true);
        assert_eq!(records[1]["outcome"]["matched"], false, "{}", records[1]);
    }

    /// Types a key to PowerShell, which answers it a second later, and returns the screen the key's
    /// step took with `settle`.
    fn screen_of_a_late_answer(name: &str, settle: serde_json::Value) -> String {
        let answer = "[Threading.Thread]::Sleep(1000);[Console]::Write(' late')";
        screen_of_an_answer(name, answer, settle)
    }

    /// Types a key to PowerShell, which then runs `answer`, and returns the screen the key's step
    /// took with `settle`.
    fn screen_of_an_answer(name: &str, answer: &str, settle: serde_json::Value) -> String {
        screen_after(name, answer, settle, &[])
    }

    /// As [`screen_of_an_answer`], with `more` steps after the key's, whose last screen it returns.
    fn screen_after(
        name: &str,
        answer: &str,
        settle: serde_json::Value,
        more: &[serde_json::Value],
    ) -> String {
        let dir =
            std::env::temp_dir().join(format!("conpty-capture-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let powershell = format!(r"{system_root}\System32\WindowsPowerShell\v1.0\powershell.exe");
        let script = format!(
            "[Console]::Write('ready');$null=[Console]::ReadKey($true);{answer};[Threading.Thread]::Sleep(10000)"
        );
        let mut steps = vec![
            serde_json::json!({
                "label": "ready", "waitFor": "ready", "timeoutMs": 20000, "required": true
            }),
            serde_json::json!({ "label": "typed", "text": "a" }),
        ];
        steps.extend_from_slice(more);
        let scenario = serde_json::json!({
            "executable": powershell,
            "args": ["-NoProfile", "-NoLogo", "-Command", script],
            "cwd": dir.to_string_lossy(),
            "inheritEnv": ["SystemRoot"],
            "size": { "columns": 80, "rows": 24 },
            "settle": settle,
            "steps": steps
        });
        let scenario_path = dir.join("scenario.json");
        std::fs::write(&scenario_path, scenario.to_string()).unwrap();
        let out = dir.join("out");
        super::run(&scenario_path, &out).unwrap();
        let records = lines(&out.join("steps.jsonl"));
        let _ = std::fs::remove_dir_all(&dir);
        let row = &records[1 + more.len()]["screen"]["rows"][0];
        row.as_str().unwrap().trim_end().to_owned()
    }

    #[test]
    fn unanswered_ms_waits_for_the_answer_to_a_steps_input() {
        let quiet = serde_json::json!({ "quietMs": 100 });
        assert_eq!(screen_of_a_late_answer("early", quiet), "ready");
        let answered = serde_json::json!({ "quietMs": 100, "unansweredMs": 3500 });
        assert_eq!(screen_of_a_late_answer("late", answered), "ready late");
    }

    /// A program that reports what it reads is waited for until it has handled the key, however
    /// long that takes: longer than every quiet window and than `maxMs`.
    #[test]
    fn a_settle_waits_for_a_program_that_reports_it_is_busy() {
        let log = std::env::temp_dir().join(format!("conpty-input-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&log);
        let report = |what: &str| {
            let path = log.to_string_lossy().replace('\'', "''");
            format!("[IO.File]::AppendAllText('{path}', \"1 {what} 5`n\")")
        };
        let answer = format!(
            "{};[Threading.Thread]::Sleep(2500);[Console]::Write(' late');{}",
            report("read"),
            report("done")
        );
        let settle = serde_json::json!({ "quietMs": 100, "unansweredMs": 1500, "maxMs": 1500 });
        assert_eq!(
            screen_of_an_answer("busy-unseen", &answer, settle.clone()),
            "ready"
        );
        let _ = std::fs::remove_file(&log);
        let mut followed = settle;
        followed["inputLog"] = log.to_string_lossy().into();
        assert_eq!(screen_of_an_answer("busy", &answer, followed), "ready late");
        let _ = std::fs::remove_file(&log);
    }

    /// A program that has read only the first character of a text, and answered it, is waited for
    /// until it has read the others.
    #[test]
    fn a_settle_waits_for_the_rest_of_a_text() {
        let log = std::env::temp_dir().join(format!("conpty-parts-{}.log", std::process::id()));
        let path = log.to_string_lossy().replace('\'', "''");
        let read = |at: u32, units: u32| {
            let key = "$null=[Console]::ReadKey($true);".repeat(units as usize);
            let line = format!("1 read {at} {units}`n1 done {at}`n");
            format!("{key}[IO.File]::AppendAllText('{path}', \"{line}\");")
        };
        // The key of the step before was read by the script's own first line.
        let answer = format!(
            "[IO.File]::AppendAllText('{path}', \"1 read 1 1`n1 done 1`n\");{}\
             [Console]::Write(' b');[Threading.Thread]::Sleep(1500);{}[Console]::Write(' cd')",
            read(2, 1),
            read(3, 2)
        );
        let text = serde_json::json!({ "label": "text", "text": "bcd" });
        let mut settle = serde_json::json!({ "quietMs": 200, "unansweredMs": 1000 });
        let steps = std::slice::from_ref(&text);
        assert_eq!(
            screen_after("parts-unseen", &answer, settle.clone(), steps),
            "ready b"
        );
        let _ = std::fs::remove_file(&log);
        settle["inputLog"] = log.to_string_lossy().into();
        assert_eq!(screen_after("parts", &answer, settle, steps), "ready b cd");
        let _ = std::fs::remove_file(&log);
    }

    /// The console's own repaint after a resize is not taken for the program's answer to it.
    #[test]
    fn a_settle_waits_for_a_program_that_has_yet_to_read_a_resize() {
        let log = std::env::temp_dir().join(format!("conpty-resize-{}.log", std::process::id()));
        let path = log.to_string_lossy().replace('\'', "''");
        let line = |line: &str| format!("[IO.File]::AppendAllText('{path}', \"{line}`n\");");
        let answer = format!(
            "{}[Threading.Thread]::Sleep(2500);{}[Console]::Write(' resized')",
            line("1 read 1 1`n1 done 1"),
            line("1 read 2 0`n1 done 2")
        );
        let resize = serde_json::json!({
            "label": "resize", "resize": { "columns": 60, "rows": 20 }
        });
        let settle = serde_json::json!({
            "quietMs": 200, "unansweredMs": 200, "inputLog": log.to_string_lossy()
        });
        let _ = std::fs::remove_file(&log);
        assert_eq!(
            screen_after("resize", &answer, settle, &[resize]),
            "ready resized"
        );
        let _ = std::fs::remove_file(&log);
    }

    /// A wait writes the keys of its `again` until it is met.
    #[test]
    fn a_wait_presses_its_keys_again() {
        let answer = "$null=[Console]::ReadKey($true);$null=[Console]::ReadKey($true);\
                      [Console]::Write(' third')";
        let again = serde_json::json!({ "keys": ["b"], "everyMs": 300 });
        let waits = |again: Option<&serde_json::Value>| {
            let mut wait = serde_json::json!({
                "label": "wait", "waitFor": "third", "timeoutMs": 3000
            });
            if let Some(again) = again {
                wait["again"] = again.clone();
            }
            let settle = serde_json::json!({ "quietMs": 100 });
            screen_after("again", answer, settle, &[wait])
        };
        assert_eq!(waits(None), "ready");
        assert_eq!(waits(Some(&again)), "ready third");
    }

    /// It does not while the program has yet to read the last ones.
    #[test]
    fn a_wait_does_not_press_again_before_the_last_press_is_read() {
        let log = std::env::temp_dir().join(format!("conpty-late-{}.log", std::process::id()));
        let path = log.to_string_lossy().replace('\'', "''");
        let line = |line: &str| format!("[IO.File]::AppendAllText('{path}', \"{line}`n\");");
        // The first key is read 1.5 s late, then the ones that came until then are counted.
        let answer = format!(
            "{}{}[Console]::Write(' go');[Threading.Thread]::Sleep(1500);$n=0;\
             while([Console]::KeyAvailable){{$null=[Console]::ReadKey($true);$n++}};\
             {}{}[Console]::Write(\" taken $n\")",
            line("1 read 1 1"),
            line("1 done 1"),
            line("1 read 2 1"),
            line("1 done 2")
        );
        let steps = [
            serde_json::json!({ "label": "go", "waitFor": "go", "timeoutMs": 5000 }),
            serde_json::json!({ "label": "key", "keys": ["a"], "settle": false }),
            serde_json::json!({
                "label": "wait", "waitFor": "taken", "timeoutMs": 5000,
                "again": { "keys": ["b"], "everyMs": 300 }
            }),
        ];
        let settle = serde_json::json!({
            "quietMs": 100, "unansweredMs": 100, "inputLog": log.to_string_lossy()
        });
        let _ = std::fs::remove_file(&log);
        assert_eq!(
            screen_after("unread", &answer, settle, &steps),
            "ready go taken 1"
        );
        let _ = std::fs::remove_file(&log);
    }

    /// Nor once the program took the last ones in time and did nothing: the wait then fails.
    #[test]
    fn a_wait_does_not_press_again_what_the_program_took_in_time() {
        let log = std::env::temp_dir().join(format!("conpty-missed-{}.log", std::process::id()));
        let path = log.to_string_lossy().replace('\'', "''");
        let line = |line: &str| format!("[IO.File]::AppendAllText('{path}', \"{line}`n\");");
        // The program answers its third key only, and says that it handled each one.
        let key = |n: u32| {
            let read = format!("1 read {n} 1`n1 done {n}");
            format!("$null=[Console]::ReadKey($true);{}", line(&read))
        };
        let answer = format!(
            "{}[Console]::Write(' go');{}{}{}[Console]::Write(' third')",
            line("1 read 1 1`n1 done 1"),
            key(2),
            key(3),
            key(4)
        );
        let screen = |within: u64| {
            let steps = [
                serde_json::json!({ "label": "go", "waitFor": "go", "timeoutMs": 20000 }),
                serde_json::json!({ "label": "key", "keys": ["a"] }),
                serde_json::json!({
                    "label": "wait", "waitFor": "third", "timeoutMs": 20000,
                    "again": {
                        "keys": ["b"], "everyMs": 300, "withinMs": within, "idlePercent": 0
                    }
                }),
            ];
            let settle = serde_json::json!({ "quietMs": 100, "inputLog": log.to_string_lossy() });
            let _ = std::fs::remove_file(&log);
            screen_after("missed", &answer, settle, &steps)
        };
        assert_eq!(screen(60_000), "ready go");
        assert_eq!(screen(0), "ready go third");
        let _ = std::fs::remove_file(&log);
    }

    #[test]
    fn progress_counts_the_process_that_read_last() {
        let mut progress = super::Progress::new("unused".into());
        assert!(!progress.busy());
        for (line, busy) in [
            ("1 read 0", true),
            ("1 done 0", false),
            ("1 read 7 12", true),
            ("2 done 9", true),
            ("2 read 0", true),
            ("1 done 7", true),
            ("2 done 0", false),
        ] {
            progress.take(line);
            assert_eq!(progress.busy(), busy, "{line}");
        }
        assert_eq!(progress.count, 3);
        progress.take("2 read 5");
        progress.take(&format!("2 done {} 0 0", u64::MAX));
        assert!(progress.lent() && !progress.busy());
        progress.take("2 done 5 12 80");
        progress.take("2 read 9");
        assert!(!progress.lent() && progress.busy());
    }

    /// Runs a program that exits at once, then two keys 300 ms apart after its exit, with
    /// `extra` added to the scenario, and returns the output directory.
    fn keys_after_exit(name: &str, extra: serde_json::Value) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("conpty-capture-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let comspec =
            std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let mut scenario = serde_json::json!({
            "executable": comspec,
            "args": ["/d", "/s", "/c", "exit 0"],
            "cwd": dir.to_string_lossy(),
            "inheritEnv": ["SystemRoot"],
            "size": { "columns": 80, "rows": 24 },
            "steps": [
                { "label": "exited", "waitExit": true, "timeoutMs": 10000, "required": true },
                { "label": "keys", "keys": ["a", "b"], "gapMs": 300 }
            ]
        });
        for (key, value) in extra.as_object().unwrap() {
            scenario[key] = value.clone();
        }
        let scenario_path = dir.join("scenario.json");
        std::fs::write(&scenario_path, scenario.to_string()).unwrap();
        let out = dir.join("out");
        super::run(&scenario_path, &out).unwrap();
        out
    }

    fn lines(path: &std::path::Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The harness times of the keys step's writes and of its snapshot.
    fn key_times(out: &std::path::Path) -> (Vec<u64>, u64) {
        let writes = lines(&out.join("input.jsonl"))
            .iter()
            .filter(|input| input["step"] == 1)
            .map(|input| input["atMs"].as_u64().unwrap())
            .collect();
        let snapshot = lines(&out.join("steps.jsonl"))[1]["atMs"].as_u64().unwrap();
        (writes, snapshot)
    }

    #[test]
    fn without_fast_after_exit_keys_after_exit_keep_their_gap_and_quiet_window() {
        let out = keys_after_exit("slow-exit", serde_json::json!({}));
        let (writes, snapshot) = key_times(&out);
        assert_eq!(writes.len(), 2);
        assert!(writes[1] - writes[0] >= 300, "{writes:?}");
        // The gap after the last key, then 400 ms without output.
        assert!(snapshot - writes[1] >= 700, "{writes:?} {snapshot}");
        let _ = std::fs::remove_dir_all(out.parent().unwrap());
    }

    #[test]
    fn fast_after_exit_skips_key_gaps_and_settles_on_50_ms_once_the_program_exited() {
        let out = keys_after_exit("fast-exit", serde_json::json!({ "fastAfterExit": true }));
        let (writes, snapshot) = key_times(&out);
        assert_eq!(writes.len(), 2);
        assert!(writes[1] - writes[0] < 300, "{writes:?}");
        assert!(snapshot - writes[1] >= 50, "{writes:?} {snapshot}");
        assert!(snapshot - writes[1] < 300, "{writes:?} {snapshot}");
        let cleanup = lines(&out.join("timing.jsonl")).pop().unwrap();
        assert!(
            cleanup["cleanup"]["ms"].as_u64().unwrap() < 500,
            "{cleanup}"
        );
        let _ = std::fs::remove_dir_all(out.parent().unwrap());
    }

    #[test]
    fn timing_has_a_line_per_step_and_one_for_the_cleanup() {
        let out = keys_after_exit("timing", serde_json::json!({}));
        let timing = lines(&out.join("timing.jsonl"));
        assert_eq!(timing.len(), 3, "{timing:?}");
        let keys = &timing[1]["step"];
        assert_eq!(keys["label"], "keys");
        assert_eq!(keys["kind"], "keys");
        assert_eq!(keys["nKeys"], 2);
        assert_eq!(keys["settledBy"], "quiet");
        assert!(keys["actionMs"].as_u64().unwrap() >= 600, "{keys}");
        assert!(keys["settleMs"].as_u64().unwrap() >= 400, "{keys}");
        for field in ["beginMs", "outputSinceMs"] {
            assert!(keys[field].is_u64(), "{field}: {keys}");
        }
        assert!(timing[1]["snapshotMs"].is_u64());
        let exited = &timing[0]["step"];
        assert_eq!(exited["kind"], "waitExit");
        assert_eq!(exited["matched"], true);
        let cleanup = &timing[2]["cleanup"];
        assert_eq!(cleanup["stillRunning"], false);
        assert!(
            cleanup["beginMs"].is_u64() && cleanup["ms"].is_u64(),
            "{cleanup}"
        );
        let _ = std::fs::remove_dir_all(out.parent().unwrap());
    }
}
