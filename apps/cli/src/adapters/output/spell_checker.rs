//! The spell checker the draft consults: aspell, hunspell or ispell, found on PATH and run in
//! pipe mode (`-a`) with its input and output piped, as the comparator runs it
//! (chunk-w5hzhzjk.js `Odc`, `Idc`, `Mdc`, `Ddc`; chunk-7efwbsvy.js `MVo`, `dbt`;
//! fixtures/terminal/draft-spelling-120x40.json). [`Checker`] keeps the verdicts and drives one
//! checker process through a [`Process`], on the caller's clock.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

/// The checkers `auto` looks for, in this order.
pub const CHECKERS: [&str; 3] = ["aspell", "hunspell", "ispell"];
/// How long a started checker has to write its banner (`IVo`).
pub const BANNER_TIMEOUT: Duration = Duration::from_millis(3000);
/// How long a checker has to answer a request (`OVo`).
pub const RESPONSE_TIMEOUT: Duration = Duration::from_millis(15000);
/// The wait before the one restart after a checker fails (`DVo`, `LVo`).
const RESTART_DELAY: Duration = Duration::from_millis(1000);
const RESTARTS: u32 = 1;
/// Unanswered requests after which the checker is dropped for the Session (`sbt`).
const SLOW_MOST: u32 = 3;
/// Answered requests after which the counts of failures start again (`UVo`).
const ANSWERS_TO_FORGIVE: u32 = 20;
/// The longest word sent, in UTF-16 code units (`BVo`).
pub const WORD_MOST: usize = 128;
/// The most bytes of one request line, its `^` and line feed included (`WVo`).
const REQUEST_BYTES: usize = 4096;
/// The most verdicts kept; past it the older half is forgotten (`qVo`).
const VERDICTS_MOST: usize = 10_000;
/// How often the output of a running checker is looked at.
const READ_EVERY: Duration = Duration::from_millis(30);

/// The most words of one request (`FVo`).
fn batch_most(backend: &str) -> usize {
    match backend {
        "hunspell" => 16,
        _ => 256,
    }
}

/// Whether `name` is a plain dictionary name: a letter, then at most 63 letters, digits and
/// `_ . , -` (`Qu`).
pub fn plain_language(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || "_.,-".contains(c))
}

/// The arguments `checker` is started with: its dictionary `language` when that is a plain name
/// (`Odc`).
pub fn arguments(checker: &str, language: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = match checker {
        "aspell" => vec!["-a", "--encoding=utf-8", "--sug-mode=ultra"],
        "hunspell" => vec!["-a", "-i", "utf-8"],
        _ => vec!["-a"],
    }
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(language) = language.filter(|name| plain_language(name)) {
        match checker {
            "aspell" => args.push(format!("--lang={language}")),
            _ => args.extend(["-d".to_owned(), language.to_owned()]),
        }
    }
    args
}

/// The checker a banner names: an ispell banner that says it is really Aspell or Hunspell, in
/// any case, or plain ispell (`Idc`).
pub fn backend(banner: &str) -> Option<&'static str> {
    if !banner.starts_with("@(#) International Ispell") {
        return None;
    }
    let banner = banner.to_lowercase();
    Some(if banner.contains("but really aspell") {
        "aspell"
    } else if banner.contains("but really hunspell") {
        "hunspell"
    } else {
        "ispell"
    })
}

/// One line of a checker's answer (`Ddc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// `*`, `+` or `-`: the word is spelled right.
    Correct,
    /// `&`, `?` or `#` and the word.
    Misspelled(String),
    Unrecognized,
    /// An empty line ends the answer to one request.
    End,
}

pub fn answer(line: &str) -> Answer {
    match line.as_bytes().first() {
        None => Answer::End,
        Some(b'*' | b'+' | b'-') => Answer::Correct,
        Some(b'&' | b'?') => misspelled(line, true),
        Some(b'#') => misspelled(line, false),
        Some(_) => Answer::Unrecognized,
    }
}

/// `& word count offset: ...` and `? ...` with `guesses`, `# word offset` without.
fn misspelled(line: &str, guesses: bool) -> Answer {
    let digits = |text: &str| {
        let count = text.bytes().take_while(u8::is_ascii_digit).count();
        (count > 0).then(|| text[count..].to_owned())
    };
    let word = || {
        let rest = line[1..].strip_prefix(' ')?;
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (word, rest) = rest.split_at(end);
        let mut rest = digits(rest.strip_prefix(' ').filter(|_| !word.is_empty())?)?;
        if guesses {
            rest = digits(rest.strip_prefix(' ')?)?;
            rest.strip_prefix(':')?;
        }
        Some(word.to_owned())
    };
    word().map_or(Answer::Unrecognized, Answer::Misspelled)
}

/// Whether `word` is sent to the checker: 1 to [`WORD_MOST`] UTF-16 code units, with no
/// whitespace or control character (`BVo`, `HVo`).
pub fn checkable(word: &str) -> bool {
    let units = word.encode_utf16().count();
    (1..=WORD_MOST).contains(&units)
        && !word
            .chars()
            .any(|c| c.is_whitespace() || c == '\u{feff}' || c.is_control())
}

/// The program `checker` names on `path`: `checker` alone when it is one of [`CHECKERS`], else
/// each of them in order, the first found (`MVo`). On Windows a program is the name with an
/// extension of `pathext` among `.com`, `.exe`, `.bat` and `.cmd`, in its order (`Mbl`). Only
/// absolute folders are looked in.
pub fn find(
    checker: &str,
    path: Option<&OsStr>,
    pathext: Option<&str>,
) -> Option<(PathBuf, &'static str)> {
    let names: Vec<&'static str> = match CHECKERS.iter().find(|known| **known == checker) {
        Some(known) => vec![known],
        None => CHECKERS.to_vec(),
    };
    let folders: Vec<PathBuf> = path
        .map(|path| std::env::split_paths(path).collect())
        .unwrap_or_default();
    let extensions = extensions(pathext);
    names.into_iter().find_map(|name| {
        folders
            .iter()
            .filter(|folder| folder.is_absolute())
            .flat_map(|folder| {
                extensions
                    .iter()
                    .map(move |extension| folder.join(format!("{name}{extension}")))
            })
            .find(|program| program.is_file())
            .map(|program| (program, name))
    })
}

#[cfg(windows)]
fn extensions(pathext: Option<&str>) -> Vec<String> {
    const KNOWN: [&str; 4] = [".com", ".exe", ".bat", ".cmd"];
    let Some(pathext) = pathext else {
        return KNOWN.map(str::to_owned).to_vec();
    };
    let mut found: Vec<String> = Vec::new();
    for extension in pathext.split(';') {
        let extension = extension.trim().to_lowercase();
        if KNOWN.contains(&extension.as_str()) && !found.contains(&extension) {
            found.push(extension);
        }
    }
    found
}

#[cfg(not(windows))]
fn extensions(_: Option<&str>) -> Vec<String> {
    vec![String::new()]
}

/// What a checker process wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// A line, without its line ending.
    Line(String),
    /// Its output ended: it exited or closed it.
    Ended,
}

/// A running checker. Dropping it stops the process.
pub trait Process {
    /// Writes `text` to the checker's input; false when it cannot.
    fn send(&mut self, text: &str) -> bool;
    /// What the checker wrote since the last call.
    fn take(&mut self) -> Vec<Output>;
}

/// What starting a checker came to.
pub enum Launch {
    /// No checker is on PATH.
    NotFound,
    /// The program could not be started.
    Failed,
    Started(Box<dyn Process>),
}

/// Starts `checker` (`auto` or a name) with `language`, looked up on PATH each time, in the home
/// folder, with no window.
pub fn launcher(checker: String, language: Option<String>) -> impl FnMut() -> Launch {
    move || {
        let path = std::env::var_os("PATH");
        let pathext = std::env::var("PATHEXT").ok();
        let Some((program, name)) = find(&checker, path.as_deref(), pathext.as_deref()) else {
            return Launch::NotFound;
        };
        match Piped::start(&program, &arguments(name, language.as_deref())) {
            Ok(process) => Launch::Started(Box::new(process)),
            Err(_) => Launch::Failed,
        }
    }
}

/// A checker process with its input and output piped; a thread reads its output lines.
struct Piped {
    child: Child,
    input: Option<ChildStdin>,
    output: Receiver<Output>,
}

impl Piped {
    fn start(program: &Path, args: &[String]) -> io::Result<Piped> {
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(home) = super::profile::home_dir() {
            command.current_dir(home);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn()?;
        let input = child.stdin.take();
        let stdout = child.stdout.take();
        let (sender, output) = mpsc::channel();
        thread::spawn(move || {
            let Some(stdout) = stdout else {
                let _ = sender.send(Output::Ended);
                return;
            };
            let mut reader = BufReader::new(stdout);
            let mut line = Vec::new();
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => {
                        let _ = sender.send(Output::Ended);
                        return;
                    }
                    Ok(_) => {
                        while matches!(line.last(), Some(b'\n' | b'\r')) {
                            line.pop();
                        }
                        let text = String::from_utf8_lossy(&line).into_owned();
                        if sender.send(Output::Line(text)).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Ok(Piped {
            child,
            input,
            output,
        })
    }
}

impl Process for Piped {
    fn send(&mut self, text: &str) -> bool {
        self.input
            .as_mut()
            .is_some_and(|input| input.write_all(text.as_bytes()).is_ok() && input.flush().is_ok())
    }

    fn take(&mut self) -> Vec<Output> {
        self.output.try_iter().collect()
    }
}

impl Drop for Piped {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

enum State {
    Idle,
    /// No checker, or it failed too often: nothing more is checked this Session.
    Unavailable,
    Starting {
        process: Box<dyn Process>,
        until: Instant,
    },
    Ready {
        process: Box<dyn Process>,
        backend: &'static str,
    },
}

/// The verdicts of one checker and the process that gives them (`dbt`). Words are asked for in
/// batches, one at a time; a checker that fails is started once more after a second, and one
/// that leaves [`SLOW_MOST`] requests unanswered within [`RESPONSE_TIMEOUT`] is dropped.
pub struct Checker {
    launch: Box<dyn FnMut() -> Launch>,
    state: State,
    /// Words waiting to be asked, in order.
    queue: Vec<String>,
    /// The words of the request being answered, and those of them answered as misspelled.
    asked: Option<Vec<String>>,
    found: HashSet<String>,
    answer_until: Option<Instant>,
    /// The restart waits until then.
    cooling_until: Option<Instant>,
    verdicts: HashMap<String, bool>,
    order: VecDeque<String>,
    restarts: u32,
    slow: u32,
    answered: u32,
}

impl Checker {
    pub fn new(launch: impl FnMut() -> Launch + 'static) -> Checker {
        Checker {
            launch: Box::new(launch),
            state: State::Idle,
            queue: Vec::new(),
            asked: None,
            found: HashSet::new(),
            answer_until: None,
            cooling_until: None,
            verdicts: HashMap::new(),
            order: VecDeque::new(),
            restarts: 0,
            slow: 0,
            answered: 0,
        }
    }

    /// Whether `word` is misspelled, once the checker answered for it.
    pub fn verdict(&self, word: &str) -> Option<bool> {
        self.verdicts.get(word).copied()
    }

    /// Whether spell checking is still on: a checker was found and has not failed too often.
    pub fn available(&self) -> bool {
        !matches!(self.state, State::Unavailable)
    }

    /// Asks for the verdicts of `words` that have none and are not being asked for, of those
    /// [`checkable`].
    pub fn request<'w>(&mut self, words: impl IntoIterator<Item = &'w str>, now: Instant) {
        if !self.available() {
            return;
        }
        for word in words {
            let asked = self
                .asked
                .as_ref()
                .is_some_and(|asked| asked.iter().any(|known| known == word));
            if !asked
                && !self.verdicts.contains_key(word)
                && checkable(word)
                && !self.queue.iter().any(|known| known == word)
            {
                self.queue.push(word.to_owned());
            }
        }
        self.next(now);
    }

    /// Takes what the checker wrote and acts on the timers due at `now`; true when verdicts
    /// changed.
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.cooling_until.is_some_and(|at| now >= at) {
            self.cooling_until = None;
            self.next(now);
        }
        let mut changed = false;
        let outputs = match &mut self.state {
            State::Starting { process, .. } | State::Ready { process, .. } => process.take(),
            _ => Vec::new(),
        };
        for output in outputs {
            match output {
                Output::Line(line) => changed |= self.line(&line, now),
                Output::Ended => self.fail(now),
            }
            if !matches!(self.state, State::Starting { .. } | State::Ready { .. }) {
                break;
            }
        }
        match self.state {
            State::Starting { until, .. } if now >= until => self.fail(now),
            State::Ready { .. } if self.answer_until.is_some_and(|until| now >= until) => {
                changed |= self.timed_out(now);
            }
            _ => {}
        }
        changed
    }

    /// When [`Checker::poll`] has something to do after `now`.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        let read = now + READ_EVERY;
        match &self.state {
            State::Starting { until, .. } => Some(read.min(*until)),
            State::Ready { .. } => self.answer_until.map(|until| read.min(until)),
            _ => self.cooling_until,
        }
    }

    /// Sends the next batch of the queue, or starts the checker for it (`#v`).
    fn next(&mut self, now: Instant) {
        if self.cooling_until.is_some() || self.queue.is_empty() || self.asked.is_some() {
            return;
        }
        let backend = match &self.state {
            State::Idle => return self.start(now),
            State::Ready { backend, .. } => *backend,
            _ => return,
        };
        let most = batch_most(backend);
        let mut bytes = 2;
        let mut batch = Vec::new();
        for word in &self.queue {
            let size = word.len() + 1;
            if batch.len() >= most || bytes + size > REQUEST_BYTES {
                break;
            }
            bytes += size;
            batch.push(word.clone());
        }
        self.queue.drain(..batch.len());
        let line = format!("^{}\n", batch.join(" "));
        self.asked = Some(batch);
        self.found.clear();
        self.answer_until = Some(now + RESPONSE_TIMEOUT);
        let sent = match &mut self.state {
            State::Ready { process, .. } => process.send(&line),
            _ => false,
        };
        if !sent {
            self.fail(now);
        }
    }

    /// Looks for the checker and starts it (`#R`).
    fn start(&mut self, now: Instant) {
        match (self.launch)() {
            Launch::NotFound => {
                self.state = State::Unavailable;
                self.queue.clear();
            }
            Launch::Failed => self.fail(now),
            Launch::Started(process) => {
                self.state = State::Starting {
                    process,
                    until: now + BANNER_TIMEOUT,
                }
            }
        }
    }

    /// Takes one line of output (`#x`); true when it ended an answer.
    fn line(&mut self, line: &str, now: Instant) -> bool {
        if let State::Starting { .. } = self.state {
            let Some(backend) = backend(line) else {
                self.fail(now);
                return false;
            };
            let State::Starting { process, .. } = std::mem::replace(&mut self.state, State::Idle)
            else {
                unreachable!()
            };
            self.state = State::Ready { process, backend };
            // Terse mode.
            let sent = match &mut self.state {
                State::Ready { process, .. } => process.send("!\n"),
                _ => false,
            };
            if !sent {
                self.fail(now);
                return false;
            }
            self.next(now);
            return false;
        }
        if self.asked.is_none() {
            self.fail(now);
            return false;
        }
        match answer(line) {
            Answer::Correct => false,
            Answer::Misspelled(word) => {
                self.found.insert(word);
                false
            }
            Answer::Unrecognized => {
                self.fail(now);
                false
            }
            Answer::End => {
                self.answer_until = None;
                self.record();
                self.answered += 1;
                if self.answered >= ANSWERS_TO_FORGIVE {
                    self.answered = 0;
                    self.restarts = 0;
                    self.slow = 0;
                }
                self.next(now);
                true
            }
        }
    }

    /// A request went unanswered (`#E`): its words count as spelled right unless answered
    /// otherwise, and the checker is started again, or dropped after [`SLOW_MOST`] of them.
    fn timed_out(&mut self, now: Instant) -> bool {
        self.slow += 1;
        self.answered = 0;
        self.answer_until = None;
        self.record();
        if self.slow >= SLOW_MOST {
            self.drop_checker();
        } else {
            self.stop();
            self.next(now);
        }
        true
    }

    /// The words asked for take their verdicts (`#C`).
    fn record(&mut self) {
        let asked = self.asked.take().unwrap_or_default();
        if self.verdicts.len() + asked.len() > VERDICTS_MOST {
            for _ in 0..self.verdicts.len().div_ceil(2) {
                if let Some(word) = self.order.pop_front() {
                    self.verdicts.remove(&word);
                }
            }
        }
        for word in asked {
            let misspelled = self.found.contains(&word);
            if self.verdicts.insert(word.clone(), misspelled).is_none() {
                self.order.push_back(word);
            }
        }
        self.found.clear();
    }

    /// Stops the process; the words being asked for wait again (`#M`).
    fn stop(&mut self) {
        self.cooling_until = None;
        self.answer_until = None;
        self.state = State::Idle;
        if let Some(asked) = self.asked.take() {
            for word in asked {
                if !self.queue.contains(&word) {
                    self.queue.push(word);
                }
            }
        }
        self.found.clear();
    }

    /// The checker failed (`#_`): it starts once more after [`RESTART_DELAY`], else it is dropped.
    fn fail(&mut self, now: Instant) {
        if !self.available() {
            return;
        }
        self.stop();
        self.answered = 0;
        if self.restarts < RESTARTS {
            self.restarts += 1;
            self.cooling_until = Some(now + RESTART_DELAY);
            return;
        }
        self.drop_checker();
    }

    /// Nothing more is checked this Session (`#A`).
    fn drop_checker(&mut self) {
        self.stop();
        self.state = State::Unavailable;
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests;
