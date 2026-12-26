//! The Monitor tool's rules, in the comparator's wording (ADR 0025;
//! fixtures/background/bg-monitor-print.json, fixtures/context/bg-select-print.json): what its
//! input may hold, how long a monitor runs, how the lines a monitored command prints are grouped
//! into events and how many events it may send, and the texts of its result, its events and its
//! end. The tool's and its properties' descriptions are Ryuzi's own (ADR 0044).

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use super::bash::{utf16_len, utf16_prefix, utf16_suffix};
use crate::domain::session::Entrypoint;

/// Monitor, which starts a command in the background and tells the Model what it prints: the
/// comparator's name and input schema (fixtures/context/bg-select-print.json,
/// expected.definitions.Monitor), with Ryuzi's own descriptions.
pub const SPEC: super::ToolSpec = super::ToolSpec {
    name: "Monitor",
    description: "Starts a shell command in the background and reports what it prints while the \
                  conversation goes on. Each line the command writes to standard output is an \
                  event; lines written within 200 ms arrive together in one notification. \
                  Standard error is not an event: it goes to the task's output file. The call \
                  returns at once with a task ID: do not poll or sleep while waiting. The monitor \
                  is stopped at timeout_ms with one notice, and can then be started again. A \
                  monitor that prints too fast has events left out, and is stopped if that goes \
                  on. TaskStop with the task ID ends it. Give a command that prints only the \
                  lines that matter, for example through grep --line-buffered.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"description":{"description":"A short description of what is watched. Notifications show it.","type":"string"},"timeout_ms":{"description":"Milliseconds after which the monitor is stopped. Default 300000, at least 1000. In print mode a value above 600000 counts as 600000. One notice is sent at expiry.","type":"number","default":300000,"minimum":1000,"maximum":3600000},"command":{"description":"The shell command to run. Each line it writes to standard output is an event; the watch ends when it exits.","type":"string"},"ws":{"description":"A WebSocket source. This build does not support it: give command instead.","type":"object","properties":{"url":{"type":"string"},"protocols":{"type":"array","items":{"type":"string","pattern":"^[!#$%&'*+.^_`|~0-9A-Za-z-]+$"}}},"required":["url"],"additionalProperties":false}},"required":["description","timeout_ms"],"additionalProperties":false}"#,
};

/// Monitor as the interactive shell offers it: [`SPEC`] with the shell's cap in the timeout's
/// description, and no `persistent` member (fixtures/background/bg-monitor-tty-120x40.json and
/// bg-monitor-persistent-120x40.json, expected.definitions.Monitor).
pub const SHELL: super::ToolSpec = super::ToolSpec {
    name: SPEC.name,
    description: SPEC.description,
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"description":{"description":"A short description of what is watched. Notifications show it.","type":"string"},"timeout_ms":{"description":"Milliseconds after which the monitor is stopped. Default 300000, at least 1000. A value above 1800000 counts as 1800000. One notice is sent at expiry.","type":"number","default":300000,"minimum":1000,"maximum":3600000},"command":{"description":"The shell command to run. Each line it writes to standard output is an event; the watch ends when it exits.","type":"string"},"ws":{"description":"A WebSocket source. This build does not support it: give command instead.","type":"object","properties":{"url":{"type":"string"},"protocols":{"type":"array","items":{"type":"string","pattern":"^[!#$%&'*+.^_`|~0-9A-Za-z-]+$"}}},"required":["url"],"additionalProperties":false}},"required":["description","timeout_ms"],"additionalProperties":false}"#,
};

/// The timeout of a call that names none, in milliseconds.
const DEFAULT_MS: f64 = 300_000.0;
/// The least and the most the schema takes.
const LEAST_MS: f64 = 1_000.0;
const MOST_MS: f64 = 3_600_000.0;
/// The most a monitor runs in print mode and in the interactive shell: a longer timeout counts as
/// this one, silently (chunk-d822kf2c.js, `Smt`; the shell's in
/// fixtures/background/bg-monitor-persistent-120x40.json, the timeout's description).
const PRINT_CAP_MS: f64 = 600_000.0;
const SHELL_CAP_MS: f64 = 1_800_000.0;
/// How long the first waiting line holds an event open for the lines that follow it
/// (chunk-cdwfhehg.js, `_e=200`).
const WINDOW: Duration = Duration::from_millis(200);
/// The UTF-16 units a line and an event keep (`K=500`, `G=3000`), and those of a line that has
/// not ended yet (`L=1048576`).
const LINE: usize = 500;
const EVENT: usize = 3_000;
const UNENDED: usize = 1_048_576;
/// The events a monitor may send at once, and how long it takes to earn one more
/// (chunk-4m1qrcq2.js, `yct=10`, `_ct=2000`).
const CAPACITY: u32 = 10;
const REFILL: Duration = Duration::from_millis(2_000);
/// How long events may be left out before the monitor is stopped (`sgc=30000`).
const STOP_AFTER: Duration = Duration::from_millis(30_000);

/// The text a Monitor call gets where nobody can be asked and a rule asks before Bash runs.
pub const ASKS_AS_BASH: &str = "Monitor runs code as Bash does, and a rule asks before Bash runs.";
/// The text a Monitor call gets where nobody can be asked about a command no rule allows.
pub const NEEDS_APPROVAL: &str = "This command requires approval";

const NO_DESCRIPTION: &str = "InputValidationError: Monitor failed due to the following issue:\n\
                              The required parameter `description` is missing";
const TOO_SHORT: &str = r#"InputValidationError: [
  {
    "origin": "number",
    "code": "too_small",
    "minimum": 1000,
    "inclusive": true,
    "path": [
      "timeout_ms"
    ],
    "message": "Too small: expected number to be >=1000"
  }
]"#;
const TOO_LONG: &str = "InputValidationError: [
  {
    \"origin\": \"number\",
    \"code\": \"too_big\",
    \"maximum\": 3600000,
    \"inclusive\": true,
    \"path\": [
      \"timeout_ms\"
    ],
    \"message\": \"timeout_ms must be \u{2264} 3600000\"
  }
]";
const ONE_SOURCE: &str = r#"InputValidationError: [
  {
    "code": "custom",
    "path": [],
    "message": "exactly one of command or ws"
  }
]"#;
/// Ryuzi's own refusal of the WebSocket source, which it does not have.
const NO_WEBSOCKET: &str =
    "Monitor cannot watch a WebSocket in this build. Give a command instead.";

/// What a Monitor call asks for: the command to watch, its description, and the timeout in
/// force, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input<'a> {
    pub description: &'a str,
    pub command: &'a str,
    pub timeout_ms: f64,
}

/// The Monitor call `input` asks for under `entrypoint`, or the error it gets before any
/// permission decision, none for an input the schema refuses in a way no measurement words: the
/// description is required; the timeout, a number or a string that holds one, lies between 1000
/// and 3600000 and counts as at most 600000 in print mode and 1800000 in the interactive shell;
/// exactly one of a command and a WebSocket source is given, an empty command being none; the
/// command holds no control character but tab and line feed, as Bash's; and the WebSocket source
/// is refused in Ryuzi's own words. A member the schema does not name, `persistent` among them,
/// is left alone.
pub fn input(
    input: &Map<String, Value>,
    entrypoint: Entrypoint,
) -> Result<Input<'_>, Option<String>> {
    let issue = |text: &str| Err(Some(text.to_owned()));
    let description = match input.get("description") {
        None => return issue(NO_DESCRIPTION),
        Some(Value::String(text)) => text.as_str(),
        Some(_) => return Err(None),
    };
    let requested = match input.get("timeout_ms") {
        None => Some(DEFAULT_MS),
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) if holds_number(text) => text.parse().ok(),
        Some(_) => None,
    };
    let Some(requested) = requested else {
        return Err(None);
    };
    if requested < LEAST_MS {
        return issue(TOO_SHORT);
    }
    if requested > MOST_MS {
        return issue(TOO_LONG);
    }
    let command = match input.get("command") {
        None => None,
        Some(Value::String(text)) => Some(text.as_str()).filter(|text| !text.is_empty()),
        Some(_) => return Err(None),
    };
    let socket = match input.get("ws") {
        None => false,
        Some(Value::Object(_)) => true,
        Some(_) => return Err(None),
    };
    match (command, socket) {
        (Some(command), false) => {
            if command.contains(|c: char| c.is_control() && !matches!(c, '\t' | '\n')) {
                return issue(super::BASH_CONTROL_ERROR);
            }
            Ok(Input {
                description,
                command,
                timeout_ms: requested.min(match entrypoint {
                    Entrypoint::Print => PRINT_CAP_MS,
                    Entrypoint::Shell => SHELL_CAP_MS,
                }),
            })
        }
        (None, true) => issue(NO_WEBSOCKET),
        _ => issue(ONE_SOURCE),
    }
}

/// Whether `text` is a number as the comparator's schema takes one written as a string: digits,
/// with an optional sign before and an optional fraction after.
pub(super) fn holds_number(text: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let text = text.strip_prefix('-').unwrap_or(text);
    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

/// A timeout as the monitor's texts show it: whole seconds under a minute, else minutes, with
/// the seconds rounded and left out when none (chunk-k1v8mcjf.js, `Mn` with
/// `hideTrailingZeros`; '2s', '10s', '1m', '5m' and '10m' measured).
pub fn shown(timeout_ms: f64) -> String {
    if timeout_ms < 60_000.0 {
        return format!("{}s", (timeout_ms / 1_000.0).floor());
    }
    let mut minutes = (timeout_ms / 60_000.0).floor();
    let mut seconds = (timeout_ms % 60_000.0 / 1_000.0).round();
    if seconds == 60.0 {
        (minutes, seconds) = (minutes + 1.0, 0.0);
    }
    match seconds == 0.0 {
        true => format!("{minutes}m"),
        false => format!("{minutes}m {seconds}s"),
    }
}

/// The result of a Monitor call that started monitor `id` with the timeout in force
/// (fixtures/background/bg-monitor-print.json, expected.toolResults[1]).
pub fn started(id: &str, timeout_ms: f64) -> String {
    format!(
        "Monitor started (task {id}, expires in {} unless the source ends first; you get one \
         notice at expiry \u{2014} re-arm if you still need the watch). You will be notified on \
         each event. Keep working \u{2014} do not poll or sleep. Events may arrive while you are \
         waiting for the user \u{2014} an event is not their reply.",
        shown(timeout_ms)
    )
}

/// The shell keeps the task prefix and describes the watch in its own words (ADR 0079).
pub(super) fn shell_started(id: &str, timeout_ms: f64) -> String {
    format!(
        "Monitor started (task {id}, deadline {}). Each event triggers a notification. The watch \
         ends earlier if the command exits or you call TaskStop with this ID. At expiry you get \
         one notice. Start Monitor again to keep watching. Continue working without polling or \
         sleeping. An event that arrives while you wait for the user is not their reply.",
        shown(timeout_ms)
    )
}

/// What a Monitor call that started monitor `id` gives besides its result text: the task, the
/// timeout in force and that the monitor ends with the Session
/// (fixtures/background/bg-monitor-print.json, expected.journal.toolUseResults[1]).
pub fn record(id: &str, timeout_ms: f64) -> Value {
    let timeout = match timeout_ms.fract() == 0.0 {
        true => Value::from(timeout_ms as u64),
        false => Value::from(timeout_ms),
    };
    serde_json::json!({"taskId": id, "timeoutMs": timeout, "persistent": false})
}

/// `text` as a notification holds it, with `&`, `<` and `>` written as entities
/// (chunk-zehxf34x.js, `hn`).
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The text a notification holds as `text` ([`escape`]).
pub fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// An event's `text` as its notification holds it ([`escape`]), the path `exact` left as it is
/// written.
pub fn body(text: &str, exact: Option<&Path>) -> String {
    let escaped = escape(text);
    match exact.map(|path| path.display().to_string()) {
        Some(path) => escaped.replace(&escape(&path), &path),
        None => escaped,
    }
}

/// The summary of the notification of an event of the monitor described as `description`.
pub fn event_summary(description: &str) -> String {
    format!("Monitor event: \"{}\"", escape(description))
}

/// How the monitor described as `description` ended by itself with exit code `code`, as its last
/// notification's summary says it; `wrote` tells whether its command wrote anything to standard
/// output (fixtures/background/bg-monitor-print.json, expected.notifications[3]).
pub fn end_summary(description: &str, code: i32, wrote: bool) -> String {
    match (code, wrote) {
        (0, true) => format!("Monitor \"{description}\" stream ended"),
        (0, false) => {
            format!("Monitor \"{description}\" ended without producing output (exit 0)")
        }
        (code, _) => format!("Monitor \"{description}\" script failed (exit {code})"),
    }
}

/// How the shell's notices of a stop to the Model begin ([`Watch::shell_stop`]), which
/// [`shown_event`] reads.
const STOPPED: &str = "[Monitor stopped after suppressing ";
const EXPIRED: &str = "[Monitor expired after ";
const DELIVERED: &str = "Events delivered: ";
const NONE_ARRIVED: &str = "No events arrived.";

/// The notice a monitor sends when it is stopped at its timeout after `events` events; a monitor
/// that sent none and whose command wrote to standard error names `errors`, the file that holds
/// what it wrote (chunk-d822kf2c.js, `Xci`).
pub fn expired(timeout_ms: f64, events: usize, errors: Option<&Path>) -> String {
    let errors = errors.map(|file| file.display().to_string());
    expired_after(&shown(timeout_ms), events, errors.as_deref())
}

fn expired_after(after: &str, events: usize, errors: Option<&str>) -> String {
    const AGAIN: &str = "Re-arm it if you still need the watch";
    if events > 0 {
        let noun = if events == 1 { "event" } else { "events" };
        return format!("[Monitor expired after {after} with {events} {noun} delivered. {AGAIN}.]");
    }
    let errors = errors.map_or_else(String::new, |file| {
        format!(
            "Its command wrote to stderr, which isn't delivered as events and may mean it \
             failed: see `{file}`. "
        )
    });
    format!(
        "[Monitor expired after {after} with no events delivered. {errors}{AGAIN} \u{2014} and \
         widen the filter if silence was unexpected.]"
    )
}

/// The notice that goes before the next event after `count` events were left out.
pub fn suppressed(count: usize) -> String {
    format!(
        "[{count} events suppressed \u{2014} output rate too high. Consider using TaskStop to \
         restart this monitor with a more selective filter.]"
    )
}

/// The notice of a monitor stopped after `count` events were left out over `seconds` seconds.
pub fn too_much(count: usize, seconds: u64) -> String {
    format!(
        "[Monitor stopped \u{2014} too much output ({count} events suppressed over {seconds}s). \
         Restart with a more selective source.]"
    )
}

/// What the shell's row shows of a monitor's `event`: that of its stop, which the Model is told in
/// Ryuzi's words ([`Watch::shell_stop`]), in the recorded ones
/// (fixtures/background/bg-monitor-persistent-120x40.json, PER_END), and any other as it is.
pub fn shown_event(event: &str) -> String {
    let stop = || {
        if let Some(rest) = event.strip_prefix(STOPPED) {
            let (count, rest) = rest.split_once(" events in ")?;
            let (seconds, _) = rest.split_once("s. Narrow ")?;
            return Some(too_much(count.parse().ok()?, seconds.parse().ok()?));
        }
        let (after, rest) = event.strip_prefix(EXPIRED)?.split_once(". ")?;
        if let Some(rest) = rest.strip_prefix(DELIVERED) {
            let (events, _) = rest.split_once(". Run Monitor ")?;
            return Some(expired_after(after, events.parse().ok()?, None));
        }
        let rest = rest.strip_prefix(NONE_ARRIVED)?;
        let errors = rest.strip_prefix(" Check `");
        let errors = errors.and_then(|rest| Some(rest.split_once("` for errors. ")?.0));
        Some(expired_after(after, 0, errors))
    };
    stop().unwrap_or_else(|| event.to_owned())
}

/// `text` cut to its first `units` UTF-16 units and `mark`, when it is longer.
fn cut(text: &str, units: usize, mark: &str) -> String {
    match utf16_len(text) <= units {
        true => text.to_owned(),
        false => format!("{}{mark}", utf16_prefix(text, units)),
    }
}

/// The lines a monitored command printed that no event holds yet, read with the instant each
/// piece was read at (chunk-cdwfhehg.js, `Gqs`). A line is kept without the white space at its
/// ends, cut to 500 units, and left out when empty; the first line that waits opens a window of
/// 200 ms, and the lines of one window are one event, cut to 3000 units. A line that has not
/// ended waits for its line feed.
#[derive(Debug, Clone, Default)]
pub struct Lines {
    undecoded: Vec<u8>,
    unended: String,
    /// The UTF-16 units of `unended`, counted as it grows: a line that never ends is not
    /// measured again for every piece.
    held: usize,
    waiting: Vec<String>,
    units: usize,
    closes: Option<Instant>,
}

impl Lines {
    /// Takes `piece`, read at `at`.
    pub fn take(&mut self, at: Instant, piece: &[u8]) {
        let text = self.decoded(piece);
        self.read(&text, false);
        if !self.waiting.is_empty() && self.closes.is_none() {
            self.closes = Some(at + WINDOW);
        }
    }

    /// When the window of the lines that wait closes; none while no line waits.
    pub fn closes(&self) -> Option<Instant> {
        self.closes
    }

    /// The event of the lines that wait, which then wait no more; none without a line.
    pub fn group(&mut self) -> Option<String> {
        self.closes = None;
        self.units = 0;
        let lines = std::mem::take(&mut self.waiting);
        (!lines.is_empty()).then(|| cut(&lines.join("\n"), EVENT, "\n...(truncated)"))
    }

    /// The event of everything that waits once the command has ended, a last line without a
    /// line feed included.
    pub fn rest(&mut self) -> Option<String> {
        let tail = std::mem::take(&mut self.undecoded);
        self.read(&String::from_utf8_lossy(&tail), true);
        let last = std::mem::take(&mut self.unended);
        self.held = 0;
        if !last.trim().is_empty() {
            self.waiting.push(cut(last.trim(), LINE, "...(truncated)"));
        }
        self.group()
    }

    /// `piece` as text, after the bytes the last piece ended a character with; the bytes of a
    /// character this piece does not end are kept for the next.
    fn decoded(&mut self, piece: &[u8]) -> String {
        let mut bytes = std::mem::take(&mut self.undecoded);
        bytes.extend_from_slice(piece);
        match std::str::from_utf8(&bytes) {
            Ok(text) => text.to_owned(),
            Err(error) if error.error_len().is_none() => {
                self.undecoded = bytes.split_off(error.valid_up_to());
                String::from_utf8_lossy(&bytes).into_owned()
            }
            Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// Reads `text` into lines. Of a line that has not ended, more than twice the bound, or more
    /// than the bound once it ends or the command has (`last`), keeps only the bound's last
    /// units. A line read while the waiting ones already fill an event is left out, as the cut
    /// would leave it out.
    fn read(&mut self, text: &str, last: bool) {
        let mut text = std::borrow::Cow::Borrowed(text);
        let units = self.held + utf16_len(&text);
        if units > 2 * UNENDED || (units > UNENDED && (last || text.contains('\n'))) {
            let whole = std::mem::take(&mut self.unended) + &text;
            text = utf16_suffix(&whole, UNENDED).to_owned().into();
            self.held = 0;
        }
        let mut rest = text.as_ref();
        while let Some((line, after)) = rest.split_once('\n') {
            rest = after;
            self.held = 0;
            if self.units > EVENT + 1 {
                self.unended.clear();
                continue;
            }
            let line = std::mem::take(&mut self.unended) + line;
            if line.trim().is_empty() {
                continue;
            }
            let line = cut(line.trim(), LINE, "...(truncated)");
            self.units += utf16_len(&line) + 1;
            self.waiting.push(line);
        }
        self.unended.push_str(rest);
        self.held += utf16_len(rest);
    }
}

/// How many events a monitor may send: 10 at once, and one more for every whole 2000 ms, never
/// more than 10 held (chunk-4m1qrcq2.js, `Sct`); and what it left out since, as the notices of
/// chunk-cdwfhehg.js, `G1r`, tell it.
#[derive(Debug, Clone)]
pub struct Budget {
    tokens: u32,
    earned: Instant,
    last: Instant,
    left_out: usize,
    since: Option<Instant>,
}

/// What became of an event offered to a [`Budget`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passage {
    /// It is sent, after the notice of this many events left out before it, if any were.
    Sent(Option<usize>),
    /// It is left out and counted.
    LeftOut,
    /// It is left out, and events have been left out for so long that the monitor is to be
    /// stopped: how many since the last notice, and for how many seconds.
    Stop(usize, u64),
}

impl Budget {
    /// The budget of a monitor started at `at`.
    pub fn new(at: Instant) -> Budget {
        Budget {
            tokens: CAPACITY,
            earned: at,
            last: at,
            left_out: 0,
            since: None,
        }
    }

    /// Offers an event at `at`. Leaving out begins anew when the event before came more than
    /// 6000 ms earlier or the budget is full.
    pub fn offer(&mut self, at: Instant) -> Passage {
        let intervals = at.saturating_duration_since(self.earned).as_millis() / REFILL.as_millis();
        let intervals = u32::try_from(intervals).unwrap_or(u32::MAX);
        if intervals > 0 {
            self.tokens = self.tokens.saturating_add(intervals).min(CAPACITY);
            self.earned += REFILL * intervals;
        }
        if at.saturating_duration_since(self.last) > REFILL * 3 || self.tokens == CAPACITY {
            self.since = None;
        }
        self.last = at;
        if self.tokens == 0 {
            self.left_out += 1;
            let lasted = at.saturating_duration_since(*self.since.get_or_insert(at));
            return match lasted > STOP_AFTER {
                true => Passage::Stop(self.left_out, (lasted.as_secs_f64()).round() as u64),
                false => Passage::LeftOut,
            };
        }
        self.tokens -= 1;
        let left_out = std::mem::take(&mut self.left_out);
        Passage::Sent((left_out > 0).then_some(left_out))
    }
}

/// A running monitor: its timeout and when it is reached, what its command wrote that no event
/// holds yet, its budget, what it has sent, and the events nobody has taken yet. It is told what
/// the command wrote as it is read, each piece with the instant it was read at, so that it holds
/// no more than the lines of one event and the events its budget let through; and it gives the
/// events as the comparator's timers would have sent them, however late it is asked.
#[derive(Debug, Clone)]
pub struct Watch {
    timeout_ms: f64,
    deadline: Instant,
    lines: Lines,
    budget: Budget,
    closed: Option<Instant>,
    wrote: bool,
    errors: bool,
    sent: usize,
    silent: bool,
    /// The events that are due and that nobody has taken yet ([`Watch::told`]).
    due: Vec<String>,
    /// Events left out and seconds of suppression when output forced a stop.
    halt: Option<(usize, u64)>,
    /// The last notice of a monitor that was stopped, until it is taken.
    last: Option<String>,
}

/// A monitor's watch, shared by the Actions that started it and whoever keeps its command: the
/// shell tells it what the command writes as it comes and stops the command at the watch's word,
/// also while the Actions are busy with a request or a call.
pub type Shared = Arc<Mutex<Watch>>;

/// The watch behind `shared`, locked. Each change to it is a single call, so a thread that
/// panicked while it held the lock left it whole.
pub fn locked(shared: &Shared) -> MutexGuard<'_, Watch> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A monitor's end: the events that were still to send, the lines that waited when its command
/// ended, which its last notification carries, and whether the command wrote anything to
/// standard output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct End {
    pub events: Vec<String>,
    pub body: Option<String>,
    pub wrote: bool,
}

impl Watch {
    /// A monitor started at `started` that runs for `timeout_ms` at most.
    pub fn new(started: Instant, timeout_ms: f64) -> Watch {
        Watch {
            timeout_ms,
            deadline: started + Duration::from_secs_f64(timeout_ms / 1_000.0),
            lines: Lines::default(),
            budget: Budget::new(started),
            closed: None,
            wrote: false,
            errors: false,
            sent: 0,
            silent: false,
            due: Vec::new(),
            halt: None,
            last: None,
        }
    }

    /// Takes `piece`, which the command wrote to standard output and which was read at `at`.
    /// What is read after the timeout, or once the monitor sends nothing more, is no event and
    /// is not kept.
    pub fn wrote(&mut self, at: Instant, piece: &[u8]) {
        self.wrote |= !piece.is_empty();
        if at > self.deadline {
            return;
        }
        self.settle(at);
        if !self.silent {
            self.lines.take(at, piece);
        }
    }

    /// Notes that the command wrote to standard error.
    pub fn wrote_errors(&mut self) {
        self.errors = true;
    }

    /// Notes that the command closed its standard output at `at`: no window closes after it,
    /// and the lines that waited then belong to the end.
    pub fn shut(&mut self, at: Instant) {
        self.closed = self.closed.or(Some(at));
    }

    /// Looks at the monitor at `now`: the events of the windows closed by then are due. Whether
    /// its command is to be stopped, or was: its timeout is reached, or it left events out for
    /// too long. Whoever stops the command then says so ([`Watch::stopped`]); a command that
    /// ended by itself before the stop reached it is left to that end ([`Watch::end`]).
    pub fn look(&mut self, now: Instant) -> bool {
        self.settle(now);
        self.last.is_some() || self.halt.is_some() || now >= self.deadline
    }

    /// The monitor's command was stopped at the watch's word ([`Watch::look`]). A monitor
    /// stopped at its timeout sends the lines that wait, then the expiry notice, which names
    /// `file` when no event was sent and the command wrote to standard error; a line that has
    /// not ended is not sent (chunk-pttehbb1.js, the timer's `flush`). One stopped for too much
    /// output sends the notice of that alone. The notice is the monitor's last, and is kept
    /// apart from its events ([`Watch::told`]). Said again, it changes nothing.
    pub fn stopped(&mut self, file: &Path) {
        if self.last.is_some() {
            return;
        }
        if self.halt.is_none() {
            self.settle(self.deadline);
        }
        if self.halt.is_none() {
            if let Some(group) = self.lines.group() {
                self.offer(group, self.deadline);
            }
        }
        self.last = Some(match self.halt {
            Some((count, seconds)) => too_much(count, seconds),
            None => expired(self.timeout_ms, self.sent, self.errors.then_some(file)),
        });
        self.silent = true;
    }

    /// The shell displays the recorded stop row, but sends the Model its own guidance.
    pub(super) fn shell_stop(&self, file: &Path) -> String {
        if let Some((count, seconds)) = self.halt {
            return format!(
                "{STOPPED}{count} events in {seconds}s. \
                 Narrow the source before starting another watch.]"
            );
        }
        let after = shown(self.timeout_ms);
        if self.sent > 0 {
            return format!(
                "{EXPIRED}{after}. {DELIVERED}{}. Run Monitor again to continue.]",
                self.sent
            );
        }
        let errors = if self.errors {
            format!(
                " Check `{}` for errors. Stderr does not produce events.",
                file.display()
            )
        } else {
            String::new()
        };
        format!(
            "{EXPIRED}{after}. {NONE_ARRIVED}{errors} \
             To resume the watch, run Monitor again. Try a wider filter if you expected output.]"
        )
    }

    /// The events that became due since the last call, in order, and the last notice of a
    /// monitor that was stopped, after which it sends nothing more.
    pub fn told(&mut self) -> (Vec<String>, Option<String>) {
        (std::mem::take(&mut self.due), self.last.take())
    }

    /// The monitor's end, its command having ended by `now`: the lines that waited when it
    /// closed its standard output go into the last notification when the budget lets them, and
    /// are dropped without a notice when not (chunk-cdwfhehg.js, `reportExit`). Nothing the
    /// command wrote after the timeout is among them.
    pub fn end(&mut self, now: Instant) -> End {
        let at = self.closed.unwrap_or(now).min(self.deadline);
        self.settle(at);
        let mut events = std::mem::take(&mut self.due);
        let rest = self.lines.rest().filter(|_| !self.silent);
        let body = rest.filter(|_| match self.budget.offer(at) {
            Passage::Sent(left_out) => {
                events.extend(left_out.map(suppressed));
                self.sent += 1;
                true
            }
            Passage::LeftOut | Passage::Stop(..) => false,
        });
        self.silent = true;
        End {
            events,
            body,
            wrote: self.wrote,
        }
    }

    /// Makes the event of the window that closed by `until` due, a window closing neither after
    /// the timeout nor after the command closed its standard output: the lines that waited then
    /// belong to the expiry or the end.
    fn settle(&mut self, until: Instant) {
        let until = until.min(self.deadline);
        let until = self.closed.map_or(until, |closed| closed.min(until));
        let Some(closes) = self.lines.closes().filter(|at| *at <= until) else {
            return;
        };
        if self.silent {
            return;
        }
        if let Some(group) = self.lines.group() {
            self.offer(group, closes);
        }
    }

    /// Offers the event `group` to the budget at `at`: sent, it is due after the notice of the
    /// events left out before it; left out for too long, the monitor sends nothing more and is
    /// to be stopped with the notice of that.
    fn offer(&mut self, group: String, at: Instant) {
        match self.budget.offer(at) {
            Passage::Sent(left_out) => {
                self.due.extend(left_out.map(suppressed));
                self.due.push(group);
                self.sent += 1;
            }
            Passage::LeftOut => {}
            Passage::Stop(count, seconds) => {
                self.halt = Some((count, seconds));
                self.silent = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn parsed(text: &str) -> Map<String, Value> {
        serde_json::from_str(text).unwrap()
    }

    fn ms(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    #[test]
    fn the_schema_is_the_recorded_one() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/context/bg-select-print.json"
        ))
        .unwrap();
        let mut recorded = recorded["expected"]["definitions"]["Monitor"]["input_schema"].clone();
        let mut schema: Value = serde_json::from_str(SPEC.schema).unwrap();
        // The recording keeps each description's length in place of its text.
        for (name, property) in schema["properties"].as_object_mut().unwrap() {
            assert!(property["description"].is_string(), "{name}");
            let property = property.as_object_mut().unwrap();
            property.shift_remove("description");
        }
        for (_, property) in recorded["properties"].as_object_mut().unwrap() {
            let property = property.as_object_mut().unwrap();
            property.shift_remove("descriptionChars");
        }
        assert_eq!(schema.to_string(), recorded.to_string());
        assert_eq!(SPEC.name, "Monitor");
    }

    #[test]
    fn a_timeout_defaults_to_five_minutes_and_counts_as_ten_at_most() {
        let timeout = |text: &str| {
            let given = parsed(text);
            let timeout = input(&given, Entrypoint::Print).unwrap().timeout_ms;
            (timeout, shown(timeout))
        };
        assert_eq!(
            timeout(r#"{"command":"echo X","description":"m"}"#),
            (300_000.0, "5m".into())
        );
        assert_eq!(
            timeout(r#"{"command":"echo X","description":"m","timeout_ms":900000}"#),
            (600_000.0, "10m".into())
        );
        assert_eq!(
            timeout(r#"{"command":"echo X","description":"m","timeout_ms":"5000"}"#),
            (5_000.0, "5s".into())
        );
        for (given, text) in [
            (2_000.0, "2s"),
            (2_900.5, "2s"),
            (20_000.0, "20s"),
            (60_000.0, "1m"),
            (90_000.0, "1m 30s"),
            (119_600.0, "2m"),
        ] {
            assert_eq!(shown(given), text);
        }
        let given = parsed(r#"{"command":"echo X","description":"m","extra":1}"#);
        let extra = input(&given, Entrypoint::Print).unwrap();
        assert_eq!((extra.command, extra.description), ("echo X", "m"));
    }

    #[test]
    fn an_input_the_schema_refuses_gets_the_comparators_text() {
        let refused = |text: &str| input(&parsed(text), Entrypoint::Print).unwrap_err();
        assert_eq!(
            refused(r#"{"command":"echo X"}"#).unwrap(),
            "InputValidationError: Monitor failed due to the following issue:\nThe required \
             parameter `description` is missing"
        );
        let short = refused(r#"{"command":"echo X","description":"m","timeout_ms":500}"#).unwrap();
        assert_eq!(
            short,
            "InputValidationError: [\n  {\n    \"origin\": \"number\",\n    \"code\": \
             \"too_small\",\n    \"minimum\": 1000,\n    \"inclusive\": true,\n    \"path\": [\n      \
             \"timeout_ms\"\n    ],\n    \"message\": \"Too small: expected number to be \
             >=1000\"\n  }\n]"
        );
        let long =
            refused(r#"{"command":"echo X","description":"m","timeout_ms":4000000}"#).unwrap();
        assert_eq!(
            long,
            "InputValidationError: [\n  {\n    \"origin\": \"number\",\n    \"code\": \
             \"too_big\",\n    \"maximum\": 3600000,\n    \"inclusive\": true,\n    \"path\": [\n      \
             \"timeout_ms\"\n    ],\n    \"message\": \"timeout_ms must be \u{2264} 3600000\"\n  \
             }\n]"
        );
        let one =
            "InputValidationError: [\n  {\n    \"code\": \"custom\",\n    \"path\": [],\n    \
                   \"message\": \"exactly one of command or ws\"\n  }\n]";
        for text in [
            r#"{"description":"m"}"#,
            r#"{"description":"m","command":"echo X","ws":{"url":"ws://127.0.0.1:1"}}"#,
            r#"{"description":"m","command":""}"#,
        ] {
            assert_eq!(refused(text).as_deref(), Some(one), "{text}");
        }
        assert_eq!(
            refused(r#"{"description":"m","command":"echo X\u0007Y"}"#).as_deref(),
            Some(super::super::BASH_CONTROL_ERROR)
        );
        assert_eq!(
            refused(r#"{"description":"m","ws":{"url":"ws://127.0.0.1:1"}}"#).as_deref(),
            Some("Monitor cannot watch a WebSocket in this build. Give a command instead.")
        );
        for text in [
            r#"{"description":7,"command":"echo X"}"#,
            r#"{"description":"m","command":"echo X","timeout_ms":"soon"}"#,
            r#"{"description":"m","command":["echo X"]}"#,
        ] {
            assert_eq!(refused(text), None, "{text}");
        }
    }

    /// The shell's schema has the members of print mode's, in the recorded order, and no
    /// `persistent` (fixtures/background/bg-monitor-persistent-120x40.json,
    /// expected.definitions.Monitor). Only the timeout's description differs: compared by its
    /// facts, the default, the least, the shell's cap and the one notice at expiry (ADR 0025).
    #[test]
    fn the_shells_schema_is_the_recorded_one_with_the_shells_cap() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/bg-monitor-persistent-120x40.json"
        ))
        .unwrap();
        let recorded = &recorded["expected"]["definitions"]["Monitor"];
        let schema: Value = serde_json::from_str(SHELL.schema).unwrap();
        let names: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
        let recorded_names: Vec<&str> = (recorded["properties"].as_array().unwrap().iter())
            .map(|name| name.as_str().unwrap())
            .collect();
        assert_eq!(names, recorded_names);
        assert!(schema["properties"].get("persistent").is_none());
        assert_eq!(schema["required"], recorded["required"]);
        let mut print: Value = serde_json::from_str(SPEC.schema).unwrap();
        let mut shell = schema.clone();
        for schema in [&mut print, &mut shell] {
            let timeout = &mut schema["properties"]["timeout_ms"];
            timeout.as_object_mut().unwrap().shift_remove("description");
        }
        assert_eq!(shell, print, "only the timeout's description differs");
        let timeout = schema["properties"]["timeout_ms"]["description"]
            .as_str()
            .unwrap();
        for fact in ["300000", "1000", "1800000", "notice"] {
            assert!(timeout.contains(fact), "{fact} in {timeout}");
        }
        assert!(!timeout.contains("600000"), "{timeout}");
        assert_eq!(
            (SHELL.name, SHELL.description),
            (SPEC.name, SPEC.description)
        );
    }

    /// The shell counts a timeout as 30 minutes at most where print mode counts it as 10
    /// (chunk-d822kf2c.js, `Smt`), and a `persistent` member, which neither schema has, is left
    /// alone: the timeout given stays in force (bg-monitor-persistent-120x40.json,
    /// expected.journal.toolUseResults[1]).
    #[test]
    fn the_shell_counts_a_timeout_as_thirty_minutes_at_most_and_drops_persistent() {
        let timeout = |text: &str, entrypoint| input(&parsed(text), entrypoint).unwrap().timeout_ms;
        let given =
            |ms: u64| format!(r#"{{"command":"echo X","description":"m","timeout_ms":{ms}}}"#);
        assert_eq!(timeout(&given(900_000), Entrypoint::Shell), 900_000.0);
        assert_eq!(timeout(&given(1_800_000), Entrypoint::Shell), 1_800_000.0);
        assert_eq!(timeout(&given(3_600_000), Entrypoint::Shell), 1_800_000.0);
        assert_eq!(timeout(&given(900_000), Entrypoint::Print), 600_000.0);
        let persistent =
            r#"{"command":"echo X","description":"p","timeout_ms":1000,"persistent":true}"#;
        for entrypoint in [Entrypoint::Shell, Entrypoint::Print] {
            assert_eq!(timeout(persistent, entrypoint), 1_000.0);
        }
        assert_eq!(
            record("bxc9o8i16", timeout(persistent, Entrypoint::Shell)).to_string(),
            r#"{"taskId":"bxc9o8i16","timeoutMs":1000,"persistent":false}"#
        );
    }

    /// The WebSocket source is refused in Ryuzi's own words in the shell as in print mode,
    /// before any connection is tried.
    #[test]
    fn the_shell_refuses_a_websocket_source_as_print_mode_does() {
        let socket = r#"{"description":"m","ws":{"url":"ws://127.0.0.1:1"}}"#;
        for entrypoint in [Entrypoint::Shell, Entrypoint::Print] {
            assert_eq!(
                input(&parsed(socket), entrypoint).unwrap_err().as_deref(),
                Some(NO_WEBSOCKET)
            );
        }
    }

    #[test]
    fn a_start_has_the_recorded_result_and_record() {
        let text = started("byiekyrfs", 10_000.0);
        assert_eq!(text.chars().count(), 302);
        assert!(text.starts_with("Monitor started (task byiekyrfs, expires in 10s unless"));
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/bg-monitor-print.json"
        ))
        .unwrap();
        for marker in recorded["expected"]["toolResults"][1]["guidanceMarkers"]
            .as_array()
            .unwrap()
        {
            assert!(text.contains(marker.as_str().unwrap()), "{marker}");
        }
        assert_eq!(
            record("byiekyrfs", 10_000.0).to_string(),
            r#"{"taskId":"byiekyrfs","timeoutMs":10000,"persistent":false}"#
        );
    }

    /// The lines of `lines` as events with the instant each is due at, the pieces given with
    /// the milliseconds they were read at.
    fn grouped(pieces: &[(u64, &str)]) -> Vec<(u64, String)> {
        let base = Instant::now();
        let mut lines = Lines::default();
        let mut events = Vec::new();
        let mut close = |lines: &mut Lines, until: Option<Instant>| {
            let closes = lines
                .closes()
                .filter(|at| until.is_none_or(|until| *at <= until));
            if let Some(at) = closes {
                let event = lines.group().unwrap();
                events.push((at.duration_since(base).as_millis() as u64, event));
            }
        };
        for (at, piece) in pieces {
            close(&mut lines, Some(ms(base, *at)));
            lines.take(ms(base, *at), piece.as_bytes());
        }
        close(&mut lines, None);
        events
    }

    #[test]
    fn lines_within_200_ms_are_one_event() {
        assert_eq!(
            grouped(&[(0, "A\nB\nC\n"), (1_000, "D\n")]),
            [(200, "A\nB\nC".to_owned()), (1_200, "D".to_owned())]
        );
        assert_eq!(
            grouped(&[(0, "  padded  \n\n   \nlast\n")]),
            [(200, "padded\nlast".to_owned())]
        );
        assert_eq!(
            grouped(&[(0, &format!("{}\n", "x".repeat(600)))]),
            [(200, format!("{}...(truncated)", "x".repeat(500)))]
        );
        let seven = format!("{}\n", "y".repeat(500)).repeat(7);
        let cut = grouped(&[(0, &seven)]);
        let whole = format!("{}\n", "y".repeat(500)).repeat(6);
        assert_eq!(cut, [(200, format!("{}\n...(truncated)", &whole[..3_000]))]);
        assert_eq!(
            grouped(&[(0, "par"), (300, "tial\n")]),
            [(500, "partial".to_owned())]
        );
        assert_eq!(grouped(&[(0, "\n  \n")]), []);
    }

    #[test]
    fn the_end_takes_a_last_line_without_a_line_feed() {
        let base = Instant::now();
        let mut lines = Lines::default();
        lines.take(base, b"first\nla");
        lines.take(base, b"st");
        assert_eq!(lines.rest().as_deref(), Some("first\nlast"));
        assert_eq!(lines.rest(), None);
        // A character split between two pieces is read whole.
        let mut lines = Lines::default();
        let (head, tail) = "caf\u{e9}\n".as_bytes().split_at(4);
        lines.take(base, head);
        lines.take(base, tail);
        assert_eq!(lines.group().as_deref(), Some("caf\u{e9}"));
        // A line that never ends keeps its last 1048576 units.
        let mut lines = Lines::default();
        lines.take(base, "a".repeat(UNENDED).as_bytes());
        lines.take(base, "b".repeat(UNENDED + 1).as_bytes());
        assert_eq!(lines.unended.len(), UNENDED);
        assert!(lines.unended.starts_with('b'));
    }

    /// A line that does not end is measured as it grows, not anew for every piece: the count
    /// kept beside it is its length in UTF-16 units after every piece, across a character split
    /// between two pieces, a cut to the bound and a line's end, and the bound holds for a line
    /// that comes in small pieces.
    #[test]
    fn a_line_that_does_not_end_is_counted_as_it_grows() {
        let base = Instant::now();
        let mut lines = Lines::default();
        let piece = "\u{e9}\u{1f600}x".repeat(1_000);
        let (head, tail) = piece.as_bytes().split_at(piece.len() - 2);
        for _ in 0..3 {
            lines.take(base, head);
            assert_eq!(lines.held, utf16_len(&lines.unended));
            lines.take(base, tail);
            assert_eq!(lines.held, utf16_len(&lines.unended));
        }
        assert_eq!(lines.held, 12_000);
        lines.take(base, b"end\nnext");
        assert_eq!((lines.held, lines.unended.as_str()), (4, "next"));

        let mut lines = Lines::default();
        let piece = "z".repeat(8_192);
        for _ in 0..400 {
            lines.take(base, piece.as_bytes());
            assert!(lines.held <= 2 * UNENDED, "{}", lines.held);
            assert_eq!(lines.held, lines.unended.len());
        }
        lines.take(base, b"\n");
        assert_eq!(lines.held, 0);
        assert_eq!(
            lines.group(),
            Some(format!("{}...(truncated)", "z".repeat(500)))
        );
        assert_eq!(lines.rest(), None);
        assert_eq!(lines.held, 0);
    }

    #[test]
    fn a_budget_sends_ten_events_and_one_more_every_two_seconds() {
        let base = Instant::now();
        let mut budget = Budget::new(base);
        for _ in 0..10 {
            assert_eq!(budget.offer(ms(base, 100)), Passage::Sent(None));
        }
        assert_eq!(budget.offer(ms(base, 1_100)), Passage::LeftOut);
        assert_eq!(budget.offer(ms(base, 2_100)), Passage::Sent(Some(1)));
        assert_eq!(budget.offer(ms(base, 3_100)), Passage::LeftOut);
        for at in (4_100..31_100).step_by(2_000) {
            assert_eq!(budget.offer(ms(base, at)), Passage::Sent(Some(1)), "{at}");
            let next = budget.offer(ms(base, at + 1_000));
            assert_eq!(next, Passage::LeftOut, "{at}");
        }
        assert_eq!(budget.offer(ms(base, 32_100)), Passage::Sent(Some(1)));
        assert_eq!(budget.offer(ms(base, 33_100)), Passage::Stop(1, 32));
        assert_eq!(
            too_much(1, 32),
            "[Monitor stopped \u{2014} too much output (1 events suppressed over 32s). Restart \
             with a more selective source.]"
        );
        assert_eq!(
            suppressed(1),
            "[1 events suppressed \u{2014} output rate too high. Consider using TaskStop to \
             restart this monitor with a more selective filter.]"
        );

        let mut idle = Budget::new(base);
        for _ in 0..10 {
            assert_eq!(idle.offer(ms(base, 60_000)), Passage::Sent(None));
        }
        assert_eq!(idle.offer(ms(base, 60_000)), Passage::LeftOut);
        // Left alone for more than 6000 ms, the leaving out begins anew.
        assert_eq!(idle.offer(ms(base, 61_000)), Passage::LeftOut);
        assert_eq!(idle.offer(ms(base, 95_000)), Passage::Sent(Some(2)));
    }

    #[test]
    fn events_and_ends_read_as_the_comparator_writes_them() {
        assert_eq!(
            event_summary("d <x> & \"q\""),
            "Monitor event: \"d &lt;x&gt; &amp; \"q\"\""
        );
        assert_eq!(escape("<a> & b"), "&lt;a&gt; &amp; b");
        for text in ["<a> & b", "&lt; &amp;gt; &", ""] {
            assert_eq!(unescape(&escape(text)), text);
        }
        assert_eq!(end_summary("m", 0, true), "Monitor \"m\" stream ended");
        assert_eq!(
            end_summary("m", 0, false),
            "Monitor \"m\" ended without producing output (exit 0)"
        );
        assert_eq!(
            end_summary("m", 3, true),
            "Monitor \"m\" script failed (exit 3)"
        );
        assert_eq!(
            expired(2_000.0, 0, None),
            "[Monitor expired after 2s with no events delivered. Re-arm it if you still need the \
             watch \u{2014} and widen the filter if silence was unexpected.]"
        );
        assert_eq!(
            expired(2_000.0, 1, None),
            "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still need the \
             watch.]"
        );
        assert_eq!(
            expired(300_000.0, 2, Some(Path::new("ignored"))),
            "[Monitor expired after 5m with 2 events delivered. Re-arm it if you still need the \
             watch.]"
        );
        let file = PathBuf::from(r"D:\t\a&b\b1.output");
        let errors = expired(10_000.0, 0, Some(&file));
        assert_eq!(
            errors,
            "[Monitor expired after 10s with no events delivered. Its command wrote to stderr, \
             which isn't delivered as events and may mean it failed: see `D:\\t\\a&b\\b1.output`. \
             Re-arm it if you still need the watch \u{2014} and widen the filter if silence was \
             unexpected.]"
        );
        assert_eq!(body(&errors, Some(&file)), errors);
        assert_eq!(body("a&b <c>", None), "a&amp;b &lt;c&gt;");
    }

    /// The row of a stop has the recorded words, though the Model is told it in others.
    #[test]
    fn a_stops_row_has_the_recorded_words() {
        let file = Path::new(r"D:\t\a. b\b1.output");
        for (sent, errors, halt) in [
            (0, false, None),
            (0, true, None),
            (1, true, None),
            (12, false, None),
            (3, false, Some((40, 7))),
        ] {
            for timeout_ms in [1_000.0, 90_000.0] {
                let mut watch = Watch::new(Instant::now(), timeout_ms);
                (watch.sent, watch.errors, watch.halt) = (sent, errors, halt);
                watch.stopped(file);
                let told = watch.shell_stop(file);
                assert_eq!(Some(shown_event(&told)), watch.last, "{told}");
            }
        }
        for event in ["MON_1", "[Monitor expired after lunch]", "[Monitor stopped"] {
            assert_eq!(shown_event(event), event);
        }
    }

    /// Tells `watch` the pieces its command wrote, each with the milliseconds after `base` it
    /// was read at, and when the command closed its standard output.
    fn fed(watch: &mut Watch, base: Instant, pieces: &[(u64, &str)], closed: Option<u64>) {
        for (at, piece) in pieces {
            watch.wrote(ms(base, *at), piece.as_bytes());
        }
        if let Some(at) = closed {
            watch.shut(ms(base, at));
        }
    }

    fn texts(events: &[&str]) -> Vec<String> {
        events.iter().map(|event| event.to_string()).collect()
    }

    #[test]
    fn a_watch_gives_its_events_as_they_were_due_however_late_it_is_asked() {
        let base = Instant::now();
        let mut watch = Watch::new(base, 10_000.0);
        let pieces = [(0, "MON_1\n"), (1_000, "MON_2\n"), (2_000, "MON_3\n")];
        fed(&mut watch, base, &pieces, Some(3_000));
        assert!(!watch.look(ms(base, 7_000)));
        assert_eq!(watch.told(), (texts(&["MON_1", "MON_2", "MON_3"]), None));
        let end = watch.end(ms(base, 7_000));
        assert_eq!((end.events.len(), end.body, end.wrote), (0, None, true));

        // The lines that waited when the command ended belong to its end.
        let mut watch = Watch::new(base, 10_000.0);
        fed(
            &mut watch,
            base,
            &[(0, "A\n"), (1_000, "D\nlast")],
            Some(1_100),
        );
        assert!(!watch.look(ms(base, 5_000)));
        assert_eq!(watch.told(), (texts(&["A"]), None));
        let end = watch.end(ms(base, 5_000));
        assert_eq!(end.events, [] as [&str; 0]);
        assert_eq!(end.body.as_deref(), Some("D\nlast"));

        // Without budget they are dropped, and no notice says so.
        let mut watch = Watch::new(base, 10_000.0);
        let burst: Vec<(u64, String)> = (0..12).map(|n| (n * 250, format!("L{n}\n"))).collect();
        let burst: Vec<(u64, &str)> = burst.iter().map(|(at, line)| (*at, &**line)).collect();
        fed(&mut watch, base, &burst, Some(2_800));
        let end = watch.end(ms(base, 3_000));
        assert_eq!(end.events.len(), 11);
        assert_eq!(end.events[9], "L9");
        assert_eq!(end.events[10], "L10");
        assert_eq!(end.body, None);
    }

    #[test]
    fn a_watch_expires_with_the_lines_that_wait_and_one_notice() {
        let base = Instant::now();
        let file = PathBuf::from(r"D:\t\b1.output");
        let mut watch = Watch::new(base, 2_000.0);
        fed(
            &mut watch,
            base,
            &[(0, "EX_1\n"), (1_900, "EX_2\npart")],
            None,
        );
        assert!(!watch.look(ms(base, 1_999)));
        assert!(watch.look(ms(base, 2_000)));
        assert!(watch.look(ms(base, 2_500)));
        watch.stopped(&file);
        let expiry = "[Monitor expired after 2s with 2 events delivered. Re-arm it if you still \
                      need the watch.]";
        assert!(watch.look(ms(base, 2_600)), "stopped, until that is taken");
        // Said again, as by the Actions after the command's keeper, the stop changes nothing.
        watch.stopped(&file);
        assert_eq!(
            watch.told(),
            (texts(&["EX_1", "EX_2"]), Some(expiry.to_owned()))
        );
        // Nothing follows, whatever the command still wrote.
        watch.wrote(ms(base, 1_950), b"MORE\n");
        watch.look(ms(base, 9_000));
        assert_eq!(watch.told(), (Vec::new(), None));

        let mut silent = Watch::new(base, 2_000.0);
        silent.wrote_errors();
        assert!(silent.look(ms(base, 2_000)));
        silent.stopped(&file);
        assert_eq!(
            silent.told(),
            (Vec::new(), Some(expired(2_000.0, 0, Some(&file))))
        );
    }

    /// What a command wrote after its monitor's timeout is no event, however late the watch is
    /// asked and whoever ended the command: not at the expiry, and not in the end of a command
    /// that ended by itself before the stop reached it.
    #[test]
    fn nothing_written_after_the_timeout_is_told() {
        let base = Instant::now();
        let file = PathBuf::from(r"D:\t\b1.output");
        let pieces = [(0, "EX_1\n"), (4_000, "LATE\n")];
        let mut watch = Watch::new(base, 2_000.0);
        fed(&mut watch, base, &pieces, None);
        assert!(watch.look(ms(base, 5_000)));
        watch.stopped(&file);
        let expiry = "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still \
                      need the watch.]";
        assert_eq!(watch.told(), (texts(&["EX_1"]), Some(expiry.to_owned())));

        let mut watch = Watch::new(base, 2_000.0);
        fed(&mut watch, base, &pieces, Some(4_000));
        assert!(watch.look(ms(base, 5_000)), "the stop is asked for");
        assert_eq!(watch.told(), (texts(&["EX_1"]), None));
        let end = watch.end(ms(base, 5_000));
        assert_eq!((end.events.len(), end.body, end.wrote), (0, None, true));

        // The lines that waited at the timeout are the end's, when the command ended by itself.
        let mut watch = Watch::new(base, 2_000.0);
        fed(
            &mut watch,
            base,
            &[(1_900, "WAITS\n"), (2_100, "LATE\n")],
            Some(2_100),
        );
        let end = watch.end(ms(base, 5_000));
        assert_eq!(end.body.as_deref(), Some("WAITS"));
    }

    /// The lines `L0`, `L1`, ... of a command that writes one every 300 ms, up to `count`.
    fn steady(count: u64) -> Vec<(u64, String)> {
        (0..count).map(|n| (n * 300, format!("L{n}\n"))).collect()
    }

    /// A monitor whose command writes faster than its budget earns: the events without budget
    /// are left out, the next one sent comes after the notice of how many were, and once events
    /// have been left out for more than 30 s the monitor sends nothing more and is to be
    /// stopped with the notice of that (chunk-cdwfhehg.js, `ye(f)`, `too_much_output`). With one
    /// line every 300 ms the eleven events of the first 3.2 s use the budget up, the next two
    /// are left out from 3.5 s on, and from then every 2 s one is sent and five or six are not.
    #[test]
    fn a_watch_tells_what_it_left_out_and_asks_for_the_stop_after_thirty_seconds() {
        let base = Instant::now();
        let file = PathBuf::from(r"D:\t\b1.output");
        let lines = steady(120);
        let lines: Vec<(u64, &str)> = lines.iter().map(|(at, line)| (*at, &**line)).collect();

        let mut watch = Watch::new(base, 600_000.0);
        fed(&mut watch, base, &lines[..14], None);
        assert!(!watch.look(ms(base, 4_150)));
        let (events, last) = watch.told();
        assert_eq!(last, None);
        assert_eq!(events.len(), 13);
        assert_eq!(events[10], "L10");
        assert_eq!(
            events[11],
            "[2 events suppressed \u{2014} output rate too high. Consider using TaskStop to \
             restart this monitor with a more selective filter.]"
        );
        assert_eq!(events[12], "L13");

        // Left out since 3.5 s: the event refused at 33.8 s is the first one after 33.5 s.
        let mut watch = Watch::new(base, 600_000.0);
        fed(&mut watch, base, &lines[..112], None);
        assert!(!watch.look(ms(base, 33_600)), "L111 is only left out");
        fed(&mut watch, base, &lines[112..], None);
        assert!(watch.look(ms(base, 33_800)));
        watch.stopped(&file);
        let (events, last) = watch.told();
        assert_eq!(
            last.as_deref(),
            Some(
                "[Monitor stopped \u{2014} too much output (6 events suppressed over 30s). \
                 Restart with a more selective source.]"
            )
        );
        let [.., notice, event] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(
            notice,
            "[5 events suppressed \u{2014} output rate too high. Consider using TaskStop to \
             restart this monitor with a more selective filter.]"
        );
        assert_eq!(event, "L106");
        // What the command wrote after that is not kept and not told.
        assert_eq!(watch.told(), (Vec::new(), None));
        assert_eq!(watch.lines.waiting.len(), 0);

        // A command that ended by itself before the stop reached it ends without those lines.
        let mut watch = Watch::new(base, 600_000.0);
        fed(&mut watch, base, &lines, Some(36_000));
        assert!(watch.look(ms(base, 40_000)));
        let (events, last) = watch.told();
        assert_eq!((events.last().unwrap().as_str(), last), ("L106", None));
        let end = watch.end(ms(base, 40_000));
        assert_eq!((end.events.len(), end.body), (0, None));
    }

    /// A watch holds what its command wrote only as the lines of one event and the events its
    /// budget let through, however much the command writes and however long nobody asks: of
    /// 10 MiB of lines written within two seconds it keeps ten events, and of a line of 10 MiB
    /// that does not end no more than twice the bound of such a line.
    #[test]
    fn a_watch_keeps_a_bounded_part_of_what_its_command_writes() {
        let base = Instant::now();
        let piece = "y\n".repeat(4_096);
        let mut watch = Watch::new(base, 600_000.0);
        for n in 0..1_280u64 {
            watch.wrote(base + Duration::from_micros(n * 1_560), piece.as_bytes());
            let waiting: usize = watch.lines.waiting.iter().map(String::len).sum();
            assert!(waiting <= EVENT + LINE + 2, "{waiting}");
        }
        assert_eq!(watch.due.len(), 9, "the tenth window is still open");
        assert!(watch.due.iter().all(|event| event.len() <= EVENT + 16));
        assert!(!watch.look(ms(base, 2_300)));
        assert_eq!(watch.told().0.len(), 10);

        let piece = "z".repeat(8_192);
        let mut watch = Watch::new(base, 600_000.0);
        for n in 0..1_280u64 {
            watch.wrote(base + Duration::from_micros(n * 1_560), piece.as_bytes());
            assert!(watch.lines.unended.len() <= 2 * UNENDED);
        }
        assert_eq!(watch.told(), (Vec::new(), None));
    }
}
