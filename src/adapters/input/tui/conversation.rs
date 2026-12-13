//! The conversation in the shell (ADR 0001, plans/001-product-design.md "Routing, access and
//! consent"): `/login <provider>` and `/model <selector>` with their results, the consent panel a
//! transfer of history waits on, and submitted prompts, each sent on its own thread while the
//! spinner runs, with the reply drawn once its text block ends
//! (fixtures/terminal/stream-two-chunks-120x40.json). Wording without a comparator equivalent is
//! Ryuzi's own.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::keys::Key;
use super::view::{self, Entry};
use super::wrap;
use crate::adapters::input::{failure, selection};
use crate::adapters::output::process;
use crate::application::chat::{
    BareLogout, Chat, Credential, Delta, LoggedIn, LoginError, LogoutError, Outgoing,
};
use crate::application::retry::{Interrupt, Retrying};
use crate::application::session::Recorder;
use crate::application::tools::{
    self, run_turn, Actions, Answer, Cancel, Change, Effects, Offer, Question, Report, Step,
    INTERRUPTED, REJECTED,
};
use crate::domain::action::{Content, Outcome, ToolUse};
use crate::domain::journal::{Record, Reopened};
use crate::domain::model::ModelRef;
use crate::domain::patch::{self, Hunk, Kind};
use crate::domain::permission::{self, Places, Rule};
use crate::domain::session::{Choice, Consent, Denied, Login, Message};
use crate::domain::turn::{self, is_blank, Connection, TurnError};

/// The Actions a Session's Turns run, shared with the thread that runs a Turn.
pub type SharedActions = Arc<Mutex<Actions<Box<dyn Effects + Send>>>>;
/// The Session's journal, shared with the thread that runs a Turn.
type SharedRecorder = Arc<Mutex<Recorder>>;
/// Saves a rule a prompt's second choice allows from now on, in the workspace's local settings.
pub type SaveRule = Box<dyn FnMut(&Rule)>;

/// The spinner's frames, played forward then back as the comparator plays its own on terminals
/// other than Ghostty (static reading of its bundle; the frame is normalized in
/// fixtures/terminal/stream-two-chunks-120x40.json), one every [`SPIN`], a period of Ryuzi's own.
const SPINNER: [char; 12] = ['·', '✢', '*', '✶', '✻', '✽', '✽', '✻', '✶', '*', '✢', '·'];
const SPIN: Duration = Duration::from_millis(120);
/// How long a Turn runs before the spinner shows its elapsed seconds with no reply text yet, as
/// the comparator's did (evidence 4732bd02-3b6b-4d20-b5b0-cdd6bd633eed, claude-b-stream-one-line
/// run 2; its bundle's spinner, static reading).
const TIMER: Duration = Duration::from_millis(16_000);
/// How often the shell looks for a running Turn's events.
const POLL: Duration = Duration::from_millis(40);
/// How long the spinner says how long the thinking took once the next block starts, and how
/// often a running group's first cells blink: Ryuzi's own periods, as the fixture does not
/// compare them (fixtures/terminal/thinking-and-tool-blocks-120x40.json; evidence
/// 133a55e3-7f2b-4e4f-b50d-34051c932a2f).
const THOUGHT_NOTE: Duration = Duration::from_millis(2_000);
const BLINK: Duration = Duration::from_millis(500);
/// The composer's placeholder after a key the Provider refused, and after a server error or a
/// connection that failed (fixtures/terminal/error-401-120x40.json, connection-error-120x40.json).
const FIX_KEY: &str = "Once fixed, resend your message";
const RESEND: &str = "Resend your message to try again";

/// The settings file whose `model` setting decides the default for new sessions, when it is the
/// local or the project file, and that setting: /model names it when it pins another Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub file: String,
    pub model: String,
}

/// Saves a selection as the `model` user setting, the default for new sessions, or says why it
/// was not saved.
pub type Save = Box<dyn FnMut(&str) -> Result<(), String>>;

pub struct Conversation {
    chat: Chat,
    running: Option<Running>,
    panel: Option<Panel>,
    /// The notice under the header naming the file the Session's Model came from, while that
    /// Model is the Session's: its ID and the notice.
    origin: Option<(String, String)>,
    /// Why the launch's configured Model named no Model, which a prompt is refused with until a
    /// Model is selected (ADR 0036).
    launch_error: Option<String>,
    pin: Option<Pin>,
    save: Save,
    detailed: bool,
    /// The composer's placeholder after the last Turn failed, until the next prompt.
    placeholder: Option<&'static str>,
    /// The Actions Turns run, with what saves a prompt's lasting rule; none when the shell
    /// offers no tools.
    actions: Option<(SharedActions, SaveRule)>,
    /// The places the Actions judge calls against when the shell opened, which a call's rows
    /// name its file from.
    places: Option<Places>,
    /// The Session's journal, which records each Turn as it runs (ADR 0010, part 4); none when
    /// the Session is not kept.
    journal: Option<SharedRecorder>,
}

/// A Turn whose thread is sending its request and reading the reply.
struct Running {
    events: Receiver<Event>,
    /// Ends the Turn's thread: its wait before a retry, or the connection it reads.
    interrupt: Interrupt,
    /// The submitted prompt, which a withdrawn Turn gives back to the composer.
    prompt: String,
    /// The wait before the request is sent again, while it lasts (ADR 0040).
    wait: Option<Wait>,
    /// Ends a running tool call (Esc).
    cancel: Cancel,
    /// The tool call being shown.
    call: Option<Call>,
    started: Instant,
    /// Characters of reply text received.
    received: usize,
    /// The text of the block being received, and of the reply's visible blocks.
    block: String,
    reply: String,
    /// The permission prompt of a call that asked while a panel the user opened during the Turn
    /// was open; it opens once that panel closes.
    waiting: Option<Box<Prompt>>,
    /// The reply's thinking, until the text block after it stops.
    thinking: Option<Thinking>,
    /// When the block after a thinking block started, and how long the thinking took to then.
    thought: Option<(Instant, Duration)>,
}

/// A wait before the running Turn's request is sent again, as its retry row shows it: the retry's
/// number and the most retries, when the request goes out, the label for what failed, and the
/// local time a rate limit resets, when the label names one.
struct Wait {
    attempt: u32,
    max: u32,
    due: Instant,
    label: String,
    reset: Option<String>,
}

impl Wait {
    /// The wait `retrying` announced at `now`. The label is 'API error' for the first two retries
    /// and the Provider's error from the third, except that a rate limit the Provider names, or a
    /// refused connection, is named from the first (fixtures/terminal/error-401-120x40.json,
    /// rate-limit-unified-429-120x40.json and connection-error-120x40.json).
    fn new(retrying: &Retrying, now: Instant) -> Wait {
        let (label, reset) = match &retrying.error {
            TurnError::Answered(answer) if answer.limit.is_some() => {
                let limit = answer.limit.as_ref().expect("a limit");
                (
                    format!("{} reached", limit_name(&limit.claim)),
                    limit.reset.map(reset_time),
                )
            }
            error @ TurnError::Unreachable(Connection::Refused) => (error_label(error), None),
            _ if retrying.attempt < 3 => ("API error".to_owned(), None),
            error => (error_label(error), None),
        };
        Wait {
            attempt: retrying.attempt,
            max: retrying.max_retries,
            due: now + retrying.delay,
            label,
            reset,
        }
    }

    /// The retry row at `now`: the label, the time left rounded up to whole seconds, as minutes
    /// and seconds from a minute on, with the reset time after it, or 'retrying…' once it is up,
    /// and the attempt (fixtures/terminal/retry-before-stream-120x40.json,
    /// retry-after-http-date-and-sixty-120x40.json).
    fn row(&self, now: Instant) -> String {
        let left = self.due.saturating_duration_since(now);
        let countdown = match left.as_millis().div_ceil(1000) {
            0 => "retrying…".to_owned(),
            seconds => {
                let time = match seconds {
                    0..60 => format!("{seconds}s"),
                    _ => format!("{}m {}s", seconds / 60, seconds % 60),
                };
                let reset = self
                    .reset
                    .as_ref()
                    .map(|reset| format!(" ({reset})"))
                    .unwrap_or_default();
                format!("retrying in {time}{reset}")
            }
        };
        format!(
            "✻ {} · {countdown} · attempt {}/{}",
            self.label, self.attempt, self.max
        )
    }
}

/// The retry row's name for what failed: an error status and the Provider's message, or the
/// comparator's short name for a connection that failed.
fn error_label(error: &TurnError) -> String {
    match error {
        TurnError::Answered(answer) => format!("{} {}", answer.status, answer.message),
        TurnError::Unreachable(Connection::Dropped) | TurnError::Cut => {
            "Connection dropped (ECONNRESET)".to_owned()
        }
        error => {
            let reason = failure::reason(error);
            reason
                .strip_prefix("API Error: ")
                .unwrap_or(&reason)
                .to_owned()
        }
    }
}

/// Whether sending the prompt again may cure an error status the Turn ended with, so that the
/// composer says to: a server error, or a rate limit the Provider did not mark
/// `x-should-retry: false`, which the comparator takes as an account limit to wait out
/// (fixtures/terminal/x-should-retry-120x40.json and rate-limit-unified-429-120x40.json). Not after
/// a 400 (fixtures/terminal/error-400-120x40.json) or any other status.
fn resend_may_cure(answer: &turn::Answer) -> bool {
    match answer.status {
        429 => answer.should_retry.as_deref() != Some("false"),
        status => status >= 500,
    }
}

/// A rate limit as the retry row names it, from the Provider's claim, its first letter capitalized
/// (fixtures/terminal/rate-limit-unified-429-120x40.json: five_hour; the others by static reading
/// of the comparator's names).
fn limit_name(claim: &str) -> String {
    let name = match claim {
        "five_hour" => "5-hour limit",
        "seven_day" => "weekly limit",
        "seven_day_opus" => "Opus limit",
        "seven_day_sonnet" => "Sonnet limit",
        "overage" => "usage credit limit",
        _ => "usage limit",
    };
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The local time `reset` (seconds since the Unix epoch) falls at, as the hour and am or pm, with
/// the minutes only when they are not zero: '7am', '3:45pm'.
fn reset_time(reset: u64) -> String {
    let (hour, minute) = process::local_time();
    let utc = process::now_ms() / 60_000 % 1440;
    let offset = (i64::from(hour) * 60 + i64::from(minute) - utc as i64).rem_euclid(1440);
    let local = ((reset / 60) as i64 + offset).rem_euclid(1440);
    let (hour, minute) = (local / 60, local % 60);
    let half = if hour < 12 { "am" } else { "pm" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    match minute {
        0 => format!("{hour}{half}"),
        _ => format!("{hour}:{minute:02}{half}"),
    }
}

/// A thinking block of the running Turn: its text, when it started, and the Turn's elapsed time
/// when it stopped.
struct Thinking {
    text: String,
    started: Instant,
    stopped: Option<Duration>,
}

impl Running {
    /// The block being received ended: it joins the reply and is drawn, unless it holds only
    /// whitespace.
    fn end_block(&mut self, transcript: &mut Vec<Entry>) {
        self.collapse(transcript);
        let block = std::mem::take(&mut self.block);
        if !is_blank(&block) {
            self.reply.push_str(&block);
            transcript.push(Entry::Reply(block));
        }
    }

    /// Shows `call` in its group at `phase`: its command and description, or its file as
    /// `places` show it, from its block or from the call itself.
    fn show(&mut self, call: &ToolUse, phase: Phase, now: Instant, places: Option<&Places>) {
        let shown = self.call.get_or_insert_with(|| Call {
            tool: call.name.clone(),
            command: None,
            description: None,
            file: None,
            phase,
            started: now,
            loaded: Vec::new(),
            change: None,
            hunks: Vec::new(),
        });
        shown.tool.clone_from(&call.name);
        shown.command = call.text("command").map(str::to_owned);
        shown.description = call.text("description").map(str::to_owned);
        shown.file = call.text("file_path").map(|path| shown_file(path, places));
        shown.phase = phase;
    }

    /// The call ended as `report`, with the result `content`: one that ran stays until the reply
    /// after it ends; one the user refused leaves 'Did not run 1 call', one interrupted while
    /// running 'No result recorded for 1 call', each with its target and the interruption
    /// (fixtures/authorization/bash-prompt-deny-120x40.json,
    /// fixtures/terminal/esc-during-tool-call-120x40.json). A file change leaves its own rows at
    /// once (fixtures/authorization/edit-write-remaining-120x40.json,
    /// write-over-and-edit-failures-120x40.json): its call, and what it changed, what the user
    /// rejected or that it could not change the file. A tool Ryuzi does not have leaves its error
    /// under the rows before it, with no blank row between.
    fn answered(&mut self, report: &Report, content: &str, transcript: &mut Vec<Entry>) {
        let Some(call) = &mut self.call else {
            return;
        };
        let header = call.header();
        match (report, header) {
            (Report::Ran { change, .. }, Some(header)) => {
                let mut rows = vec![format!("● {header}")];
                rows.extend(
                    change
                        .as_ref()
                        .map_or_else(Vec::new, |change| call.done(change)),
                );
                transcript.push(Entry::Rows(rows));
                self.call = None;
                return;
            }
            (Report::Rejected, Some(header)) if call.phase == Phase::Asking => {
                if let Some(rejected) = call.rejected() {
                    let mut rows = vec![format!("● {header}")];
                    rows.extend(rejected);
                    transcript.push(Entry::Rows(rows));
                    self.call = None;
                    return;
                }
            }
            // An input check's error is not shown, but for an Edit of a file that does not exist
            // or that the Session never read (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
            // refusal-rows; the rows by static reading of the comparator's bundle,
            // chunk-2b7sfn90.js for Edit, chunk-bf09em2v.js for Write); a change that no longer
            // applies shows its error (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case
            // stale-write).
            (Report::Refused, Some(header)) => {
                let row = format!("● {header}");
                let failed = match call.tool.as_str() {
                    "Write" => "Couldn't write file",
                    _ if content.contains(tools::MISSING_FILE) => "File not found",
                    _ if content.contains(tools::NOT_READ) => "File must be read first",
                    _ => "Couldn't edit file",
                };
                transcript.push(match content.starts_with("<tool_use_error>") {
                    true => Entry::Rows(vec![row, format!("  ⎿ \u{a0}{failed}")]),
                    false => Entry::Answered {
                        row,
                        result: vec![format!("Error: {content}")],
                    },
                });
                self.call = None;
                return;
            }
            (Report::Refused, None) if !tools::TOOLS.iter().any(|tool| tool.name == call.tool) => {
                let error = content
                    .strip_prefix("<tool_use_error>")
                    .and_then(|text| text.strip_suffix("</tool_use_error>"))
                    .unwrap_or(content);
                let row = format!("  ⎿ \u{a0}{error}");
                match transcript.last_mut() {
                    Some(Entry::Rows(rows)) => rows.push(row),
                    _ => transcript.push(Entry::Rows(vec![row])),
                }
                self.call = None;
                return;
            }
            _ => {}
        }
        match report {
            Report::Ran { .. } => call.phase = Phase::Ran,
            // A refused Read leaves its summary row and the interruption, without its file
            // (fixtures/authorization/read-outside-prompt-120x40.json, cases[0]).
            Report::Rejected if call.tool == "Read" => {
                transcript.push(Entry::Rows(vec![
                    "  Read 1 file".to_owned(),
                    format!("  ⎿ \u{a0}{INTERRUPTION}"),
                ]));
                self.call = None;
            }
            Report::Rejected => {
                let head = match call.phase {
                    Phase::Running => "No result recorded for 1 call",
                    _ => "Did not run 1 call",
                };
                transcript.push(Entry::Rows(call.stopped(head)));
                self.call = None;
            }
            Report::Denied | Report::Refused => {
                transcript.push(Entry::Rows(call.not_run()));
                self.call = None;
            }
        }
    }

    /// A call that ran collapses to one row naming what ran, once the reply after it ends
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json: 'Ran 1 shell command'), with a
    /// row under it for each file a read attached (fixtures/context/
    /// interactive-instruction-layouts-120x40.json: '⎿  Loaded child\CLAUDE.md', ADR 0026).
    fn collapse_call(&mut self, transcript: &mut Vec<Entry>) {
        if let Some(call) = self.call.take_if(|call| call.phase == Phase::Ran) {
            let row = call.ran();
            match call.loaded.is_empty() {
                true => transcript.push(Entry::Row(row)),
                false => {
                    let mut rows = vec![row];
                    rows.extend(
                        call.loaded
                            .iter()
                            .map(|file| format!("  ⎿ \u{a0}Loaded {file}")),
                    );
                    transcript.push(Entry::Rows(rows));
                }
            }
        }
    }

    /// A thinking group that stopped collapses to one row without its text.
    fn collapse(&mut self, transcript: &mut Vec<Entry>) {
        if let Some(Thinking {
            stopped: Some(at), ..
        }) = self.thinking.take_if(|thinking| thinking.stopped.is_some())
        {
            transcript.push(Entry::Row(format!("  Thought for {}", duration(at))));
        }
    }
}

/// The running Turn's tool call: its tool, command and description, or file as shown, once its
/// block stopped, how far it got, and when it started, which its row's blinking counts from.
struct Call {
    tool: String,
    command: Option<String>,
    description: Option<String>,
    file: Option<String>,
    phase: Phase,
    started: Instant,
    /// The files the call's read attached, named relative to the working directory.
    loaded: Vec<String>,
    /// The change a Write or an Edit that asked proposed, and its line diff as its prompt worked
    /// it out ([`preview_hunks`]).
    change: Option<Change>,
    hunks: Vec<Hunk>,
}

/// The interruption a call that did not end in a result leaves.
const INTERRUPTION: &str = "Interrupted · What should Ryuzi do instead?";

/// A file a call names, as its rows show it: relative to the working directory when it lies in
/// it, under '~' when it lies in the home directory, and in full otherwise
/// (fixtures/authorization/read-outside-prompt-120x40.json: '~\outside\notes.txt';
/// settings/webfetch-read-ask-prompt-120x40.json: 'src\a.txt').
fn shown_file(path: &str, places: Option<&Places>) -> String {
    let Some(places) = places else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let under = |dir: &std::path::Path| {
        resolved
            .strip_prefix(dir)
            .ok()
            .filter(|rest| !rest.as_os_str().is_empty())
            .map(|rest| rest.display().to_string())
    };
    if let Some(rest) = places.root().and_then(under) {
        return rest;
    }
    if let Some(rest) = places.home.as_deref().and_then(under) {
        return format!("~{}{rest}", std::path::MAIN_SEPARATOR);
    }
    resolved.display().to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Its block is streaming.
    Streaming,
    /// Its block stopped; the message has not.
    Stopped,
    /// The prompt asks about it.
    Asking,
    Running,
    /// It ran; it collapses once the reply after it ends.
    Ran,
}

impl Call {
    /// The rows of the call's group while the Turn runs, its first two cells blinking at `now`
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json, bash-prompt-deny-120x40.json).
    fn rows(&self, now: Instant) -> Vec<String> {
        let shown = now.saturating_duration_since(self.started);
        let blink = match (shown.as_millis() / BLINK.as_millis()) % 2 {
            0 => "● ",
            _ => "  ",
        };
        // A Read names its file once its block stopped
        // (fixtures/authorization/read-outside-prompt-120x40.json: 'Reading ~\outside\notes.txt').
        let reading = self
            .file
            .as_ref()
            .filter(|_| self.tool == "Read" && self.phase != Phase::Streaming);
        // A file change names its file once its block stopped
        // (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Write(existing.txt)',
        // 'Update(multi.txt)').
        let changing = self.header().filter(|_| self.phase != Phase::Streaming);
        let title = match (self.phase, &self.description, reading, changing) {
            (_, _, Some(file), _) => format!("Reading {file}"),
            (_, _, _, Some(header)) => header,
            (Phase::Asking | Phase::Running | Phase::Ran, Some(description), ..) => {
                gerund(description)
            }
            _ => format!("Running 1 {}…", noun(&self.tool)),
        };
        let mut rows = vec![format!("{blink}{title}")];
        if self.phase != Phase::Streaming {
            rows.extend(self.target().map(|target| format!("  ⎿  {target}")));
        }
        rows
    }

    /// What the call acts on, as its rows show it: a command after `$`, or a Read's file.
    fn target(&self) -> Option<String> {
        match &self.command {
            Some(command) => Some(format!("$ {command}")),
            None => self.file.clone().filter(|_| self.tool == "Read"),
        }
    }

    /// The rows a call that did not end in a result leaves: `head`, its target and the
    /// interruption, the space after each ⎿ a no-break space as committed rows have it.
    fn stopped(&self, head: &str) -> Vec<String> {
        let mut rows = vec![format!("  {head}")];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows.push(format!("  ⎿ \u{a0}{INTERRUPTION}"));
        rows
    }

    /// The rows a denied or refused call leaves: 'Did not run 1 call' and its target.
    fn not_run(&self) -> Vec<String> {
        let mut rows = vec!["  Did not run 1 call".to_owned()];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows
    }

    /// A file change's row: 'Write({file})', or 'Update({file})' for an Edit.
    fn header(&self) -> Option<String> {
        let verb = match self.tool.as_str() {
            "Write" => "Write",
            "Edit" => "Update",
            _ => return None,
        };
        Some(format!(
            "{verb}({})",
            self.file.as_deref().unwrap_or_default()
        ))
    }

    /// The rows under a file change's row once it was made: how many lines it added and removed
    /// and every row of its hunks, or for a new file how many lines it wrote and its first lines
    /// ([`written_rows`]) (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Added
    /// 1 line, removed 1 line'; settings/add-dir-120x40-and-print.json: 'Wrote 1 line to …';
    /// evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-yes: the 86 rows of a 40-line
    /// Edit and the 120 of a 60-line Overwrite). The hunks are the proposal's, unless the change
    /// made differs from it, as for a file that changed while its prompt was open.
    fn done(&self, change: &Change) -> Vec<String> {
        let after = String::from_utf8_lossy(&change.after);
        let file = self.file.as_deref().unwrap_or_default();
        match &change.before {
            Some(before) => {
                let worked_out;
                let hunks = match self.change.as_ref() == Some(change) {
                    true => &self.hunks,
                    false => {
                        worked_out = patch::hunks(&String::from_utf8_lossy(before), &after);
                        &worked_out
                    }
                };
                let (added, removed) = patch::counts(hunks);
                let mut rows = vec![format!("  ⎿ \u{a0}{}", changed_lines(added, removed))];
                rows.extend(diff_rows(hunks, DIFF_INDENT, None));
                rows
            }
            None => {
                let count = after.split_inclusive('\n').count();
                let lines = if count == 1 { "line" } else { "lines" };
                let mut rows = vec![format!("  ⎿ \u{a0}Wrote {count} {lines} to {file}")];
                rows.extend(written_rows(&after));
                rows
            }
        }
    }

    /// The rows under a file change's row once the user rejected its proposal: 'Rejected write to
    /// {file}' and the first lines of the content it would have written ([`written_rows`]), or
    /// 'Rejected update to {file}' and every row of its hunks
    /// (fixtures/authorization/edit-write-remaining-120x40.json; evidence
    /// a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-no: a 60-line Write and a 40-line Edit).
    /// None for a call that proposed no change.
    fn rejected(&self) -> Option<Vec<String>> {
        let change = self.change.as_ref()?;
        let file = self.file.as_deref().unwrap_or_default();
        Some(match self.tool.as_str() {
            "Write" => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected write to {file}")];
                rows.extend(written_rows(&String::from_utf8_lossy(&change.after)));
                rows
            }
            _ => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected update to {file}")];
                rows.extend(diff_rows(&self.hunks, DIFF_INDENT, None));
                rows
            }
        })
    }

    /// The one row a call that ran collapses to.
    fn ran(&self) -> String {
        match self.tool.as_str() {
            "Bash" => "  Ran 1 shell command".to_owned(),
            "Read" => "  Read 1 file".to_owned(),
            _ => format!("  Ran 1 {}", noun(&self.tool)),
        }
    }
}

/// A finished Turn's completion row: how long it ran and the local time it finished.
fn worked_row(elapsed: Duration, clock: &str) -> String {
    format!("✻ Worked for {} · done {clock}", duration(elapsed))
}

/// The transcript of a reopened Session, drawn from the `records` its journal kept as it was
/// shown live: each prompt; each reply's visible text; a call that ran, collapsed to its row; a
/// denied or refused call; a call the user interrupted, or whose result the journal never got,
/// with 'No result recorded for 1 call', its command and the interruption; and each finished
/// Turn's completion row (fixtures/sessions/killed-action-continue-120x40.json,
/// esc-interrupt-resume-120x40.json, resume-picker-and-continue-120x40.json). What the Session
/// owed and wrote later, such as 'No response requested.', is not shown. A call's file is shown as
/// `places` show it.
fn transcript(records: &[Record], places: Option<&Places>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut calls: Vec<(String, Call)> = Vec::new();
    let unrecorded = |calls: &mut Vec<(String, Call)>, entries: &mut Vec<Entry>| {
        for (_, call) in calls.drain(..) {
            entries.push(Entry::Rows(call.stopped("No result recorded for 1 call")));
        }
    };
    for record in records {
        match record {
            Record::Message(Message::User(prompt)) => {
                unrecorded(&mut calls, &mut entries);
                entries.push(Entry::Submitted {
                    line: prompt.clone(),
                    result: Vec::new(),
                });
            }
            Record::Message(Message::Assistant(text)) if !is_blank(text) => {
                entries.push(Entry::Reply(text.clone()));
            }
            Record::Message(Message::AssistantBlocks(blocks)) => {
                for block in blocks {
                    match block {
                        Content::Text(text) if !is_blank(text) => {
                            entries.push(Entry::Reply(text.clone()));
                        }
                        Content::ToolUse(call) => calls.push((
                            call.id.clone(),
                            Call {
                                tool: call.name.clone(),
                                command: call.text("command").map(str::to_owned),
                                description: call.text("description").map(str::to_owned),
                                file: call.text("file_path").map(|path| shown_file(path, places)),
                                phase: Phase::Running,
                                started: Instant::now(),
                                loaded: Vec::new(),
                                change: None,
                                hunks: Vec::new(),
                            },
                        )),
                        _ => {}
                    }
                }
            }
            Record::Message(Message::UserBlocks(blocks)) => {
                for block in blocks {
                    let Content::ToolResult(result) = block else {
                        continue;
                    };
                    let Some(at) = calls.iter().position(|(id, _)| *id == result.tool_use_id)
                    else {
                        continue;
                    };
                    let (_, call) = calls.remove(at);
                    entries.push(match result.outcome {
                        Outcome::Ran(_) => Entry::Row(call.ran()),
                        Outcome::Unknown => {
                            Entry::Rows(call.stopped("No result recorded for 1 call"))
                        }
                        Outcome::NotRun if result.content == REJECTED => {
                            Entry::Rows(call.stopped("No result recorded for 1 call"))
                        }
                        Outcome::NotRun => Entry::Rows(call.not_run()),
                    });
                }
            }
            Record::TurnEnded { elapsed_ms, clock } => {
                unrecorded(&mut calls, &mut entries);
                let elapsed = Duration::from_millis(*elapsed_ms);
                entries.push(Entry::Row(worked_row(elapsed, clock)));
            }
            Record::Message(Message::Assistant(_) | Message::System(_) | Message::Attached(_))
            | Record::NoResponse => {}
        }
    }
    unrecorded(&mut calls, &mut entries);
    entries
}

/// What a tool's group row counts: shell commands for Bash, calls otherwise.
fn noun(tool: &str) -> &'static str {
    match tool {
        "Bash" => "shell command",
        _ => "call",
    }
}

/// A description's first word in its -ing form, as the comparator's group row shows a running
/// call ('Create a marker directory' as 'Creating a marker directory', 'Print a marker' as
/// 'Printing a marker', 'Ping the loopback address …' as 'Pinging …'): a final silent e is
/// dropped and a final consonant after a single vowel of a short word is doubled. Verbs beyond
/// these measured ones follow the same English rules.
pub(super) fn gerund(description: &str) -> String {
    let (word, rest) = description
        .split_once(' ')
        .map_or((description, ""), |(word, rest)| (word, rest));
    let original: Vec<char> = word.chars().collect();
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    let vowel = |c: char| "aeiou".contains(c);
    let vowels = lower.iter().filter(|c| vowel(**c)).count();
    let keep = |count: usize| original[..count].iter().collect::<String>();
    let stem = match lower.as_slice() {
        [.., 'i', 'e'] if original.len() == lower.len() => format!("{}y", keep(lower.len() - 2)),
        [.., a, 'e'] if !matches!(a, 'e' | 'o' | 'y') && lower.len() > 2 => {
            keep(original.len() - 1)
        }
        [.., a, b, c]
            if vowels == 1 && !vowel(*a) && vowel(*b) && !vowel(*c) && !"wxy".contains(*c) =>
        {
            format!("{word}{}", original[original.len() - 1])
        }
        _ => word.to_owned(),
    };
    match rest {
        "" => format!("{stem}ing"),
        rest => format!("{stem}ing {rest}"),
    }
}

enum Event {
    Delta(Delta),
    /// A call needs approval; the answer goes back on the sender.
    Ask(ToolUse, Question, Sender<Answer>),
    /// The call is about to run.
    Running,
    /// The call ran or was refused: how, and the text of a refusal's result (empty otherwise).
    Answered(Report, String),
    /// The read that ran attached these files, named relative to the working directory.
    Loaded(Vec<String>),
    /// The Turn ended: with the shell's Actions, the Turn and the messages it added.
    End(Result<Option<tools::Turn>, TurnError>),
}

/// A file change prompt's choice that switches the Session to acceptEdits.
const ACCEPT_EDITS: &str = "Yes, and switch to accept edits (auto-approve file edits and common \
                            file commands) for this session";

/// The permission prompt: the call, what it is asked with, its file as the header names it, the
/// line diff its preview draws, worked out once as it opens rather than at each frame, the
/// focused choice, how many Downs past the last choice have not been undone by an Up yet, whether
/// a frame has shown it, and where the answer goes.
struct Prompt {
    call: ToolUse,
    question: Question,
    file: String,
    hunks: Vec<Hunk>,
    focus: usize,
    past: usize,
    drawn: bool,
    reply: Sender<Answer>,
}

impl Prompt {
    /// The choices: Yes, the second choice its offer gives, and No. Ryuzi has no auto-mode choice
    /// (ADR 0025). The second choice names the rule it saves, the directory it adds (the
    /// command's path, or the folder that holds a path not made yet), or the switch to
    /// acceptEdits (fixtures/authorization/bash-repeat-approval-120x40.json,
    /// prompt-digits-and-mode-cycle-120x40.json).
    fn choices(&self) -> Vec<(String, Answer)> {
        let second = match &self.question.offer {
            Offer::Directory(dir) => Some(format!(
                "Yes, and always allow access to {} from this project",
                dir.display()
            )),
            Offer::Rule(rule) => Some(format!(
                "Yes, and don\u{2019}t ask again for: {}",
                rule.content.as_deref().unwrap_or_default()
            )),
            Offer::AcceptEdits => Some(ACCEPT_EDITS.to_owned()),
            // fixtures/authorization/edit-write-remaining-120x40.json, the outside Write.
            Offer::AcceptEditsIn(dir) => Some(format!(
                "{ACCEPT_EDITS}; Yes, and always allow access to {} for this session",
                dir.display()
            )),
            // fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir.
            Offer::SessionFolder(dir) => Some(format!(
                "Yes, and always allow access to {} for this session",
                dir.display()
            )),
            Offer::ReadFolder(dir) => Some(format!(
                "Yes, allow reading from {} during this session",
                permission::posix_path(dir)
            )),
            Offer::Nothing => None,
        };
        let mut choices = vec![("Yes".to_owned(), Answer::Yes)];
        choices.extend(second.map(|label| (label, Answer::Always)));
        choices.push(("No".to_owned(), Answer::No));
        choices
    }

    /// Whether the focused choice is the rule's: the comparator's is an input holding the rule's
    /// words, whose cursor cell it draws after them while it has focus (P20 differential, evidence
    /// 61488211-c61f-4abc-af5f-506be06e21b6, bash-repeat-approval-120x40). Editing those words is
    /// not offered yet.
    fn rule_focused(&self) -> bool {
        self.is_rule(self.focus)
    }

    /// Whether choice `index`, from 0, is the rule's input.
    fn is_rule(&self, index: usize) -> bool {
        index == 1 && matches!(self.question.offer, Offer::Rule(_))
    }
}

/// What stands in the composer's place.
enum Panel {
    /// The permission prompt of a call that needs approval.
    Permission(Box<Prompt>),
    Switch(Switch),
    /// Bare `/login`: the build's Providers, with the focused one.
    Providers {
        focus: usize,
    },
    /// The key being entered for a Provider without a credential, after the command `line`.
    Key {
        line: String,
        provider: String,
        name: String,
        secret: String,
    },
}

/// The consent panel: the selection waiting for an answer, the command line that made it, the
/// target Provider's name, and the focused choice.
struct Switch {
    consent: Consent,
    line: String,
    selector: String,
    name: String,
    focus: usize,
}

impl Conversation {
    pub fn new(chat: Chat, pin: Option<Pin>, save: Save) -> Conversation {
        Conversation {
            chat,
            running: None,
            panel: None,
            origin: None,
            launch_error: None,
            pin,
            save,
            detailed: false,
            placeholder: None,
            actions: None,
            places: None,
            journal: None,
        }
    }

    /// Records Turns in `recorder`, the Session's journal. A reopened Session's history, which
    /// `reopened` read back, is restored for the next prompt, after the launch selected its Model,
    /// and its transcript is returned, drawn as it was shown live with the places
    /// [`Conversation::with_actions`] gave.
    pub fn open_journal(&mut self, recorder: Recorder, reopened: &Reopened) -> Vec<Entry> {
        if !reopened.history.is_empty() {
            self.chat.restore(reopened.history.clone());
        }
        self.journal = Some(Arc::new(Mutex::new(recorder)));
        transcript(&reopened.records, self.places.as_ref())
    }

    /// Writes to the journal what `record` writes once the Turn's thread has ended; a failure
    /// leaves the journal as the thread left it, which a reopened Session reads as such.
    fn record(&self, record: impl FnOnce(&mut Recorder) -> Result<(), String>) {
        if let Some(journal) = &self.journal {
            let mut journal = journal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let _ = record(&mut journal);
        }
    }

    /// Runs Turns with `actions`, whose tools each prompt's request offers, and saves a
    /// prompt's lasting rule with `save_rule`.
    pub fn with_actions(mut self, actions: SharedActions, save_rule: SaveRule) -> Conversation {
        if let Ok(shared) = actions.lock() {
            self.chat.offer(shared.offered());
            self.places = Some(shared.places().clone());
        }
        self.actions = Some((actions, save_rule));
        self
    }

    /// Adds the notice under the header that the Session's Model came from `file`.
    pub fn with_origin(mut self, file: &str) -> Conversation {
        self.origin = self.chat.model_id().map(|id| {
            let text = format!("Using {id} (from {file}) · /model");
            (id.to_owned(), text)
        });
        self
    }

    /// Keeps `error`, why the launch's configured Model named no Model, for the prompts submitted
    /// before a Model is selected.
    pub fn with_launch_error(mut self, error: Option<String>) -> Conversation {
        self.launch_error = error;
        self
    }

    /// After a selection or an access change: the origin notice stays only while its Model is the
    /// Session's, and the launch error only while there is no Model.
    fn settle(&mut self) {
        let model = self.chat.model_id();
        if self
            .origin
            .as_ref()
            .is_some_and(|(id, _)| Some(id.as_str()) != model)
        {
            self.origin = None;
        }
        if model.is_some() {
            self.launch_error = None;
        }
    }

    /// Whether a Turn is running.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the consent panel or the detailed transcript stands in the composer's place, so
    /// that nothing reaches the hidden draft.
    pub fn modal(&self) -> bool {
        self.panel.is_some() || self.detailed
    }

    /// A frame showing the open panel is on the screen: a permission prompt takes keys from now
    /// on.
    pub fn drawn(&mut self) {
        if let Some(Panel::Permission(prompt)) = &mut self.panel {
            prompt.drawn = true;
        }
    }

    /// Whether the conversation takes a key before the composer: every key while a panel is open
    /// or the detailed transcript is shown, and Ctrl+O, which toggles that transcript.
    pub fn key(&mut self, key: Key, transcript: &mut Vec<Entry>) -> bool {
        match &mut self.panel {
            // A permission prompt opens when the Turn asks, not when a key opens it, so a key read
            // before a frame showed it was meant for what the screen showed then: it is dropped,
            // and never answers a prompt the user has not seen.
            Some(Panel::Permission(prompt)) if !prompt.drawn => {}
            // Up from the first choice wraps to the last; Down on the last stays there, and each
            // Down past it must be undone by an Up before Up moves again. Enter or a choice's
            // digit picks it at once; Esc is No
            // (fixtures/authorization/bash-prompt-deny-120x40.json,
            // prompt-digits-and-mode-cycle-120x40.json).
            Some(Panel::Permission(prompt)) => {
                let count = prompt.choices().len();
                match key {
                    Key::Up if prompt.past > 0 => prompt.past -= 1,
                    Key::Up => prompt.focus = (prompt.focus + count - 1) % count,
                    Key::Down if prompt.focus + 1 == count => prompt.past += 1,
                    Key::Down => prompt.focus += 1,
                    Key::Enter => {
                        let focus = prompt.focus;
                        self.answer(focus);
                    }
                    Key::Char(digit @ '1'..='9') => {
                        let chosen = digit as usize - '1' as usize;
                        if chosen < count {
                            self.answer(chosen);
                        }
                    }
                    Key::Esc => self.answer(count - 1),
                    _ => {}
                }
            }
            Some(Panel::Switch(switch)) => match key {
                Key::Up | Key::Down => switch.focus = 1 - switch.focus,
                Key::Enter if switch.focus == 0 => self.accept(transcript),
                Key::Enter | Key::Esc => self.refuse(transcript),
                _ => {}
            },
            // Focus wraps from either end to the other; Enter or an option's digit chooses it.
            Some(Panel::Providers { focus }) => {
                let count = self.chat.providers().len();
                match key {
                    Key::Up if count > 0 => *focus = (*focus + count - 1) % count,
                    Key::Down if count > 0 => *focus = (*focus + 1) % count,
                    Key::Enter => {
                        let chosen = *focus;
                        self.pick(chosen, transcript);
                    }
                    Key::Char(digit @ '1'..='9') => {
                        let chosen = digit as usize - '1' as usize;
                        if chosen < count {
                            self.pick(chosen, transcript);
                        }
                    }
                    Key::Esc => {
                        self.panel = None;
                        interrupted("/login".into(), transcript);
                    }
                    _ => {}
                }
            }
            Some(Panel::Key { secret, .. }) => match key {
                Key::Char(c) => secret.push(c),
                Key::Backspace => {
                    secret.pop();
                }
                Key::Enter => self.save_key(transcript),
                Key::Esc => {
                    if let Some(Panel::Key { line, .. }) = self.panel.take() {
                        interrupted(line, transcript);
                    }
                }
                _ => {}
            },
            None => {
                // Esc while a call runs ends its process tree at once
                // (fixtures/terminal/esc-during-tool-call-120x40.json).
                let running = self.running.as_ref();
                let call = running.and_then(|running| running.call.as_ref());
                if key == Key::Esc && call.is_some_and(|call| call.phase == Phase::Running) {
                    if let Some(running) = running {
                        running.cancel.cancel();
                    }
                    return true;
                }
                return match key {
                    Key::CtrlO => {
                        self.detailed = !self.detailed;
                        true
                    }
                    _ => self.detailed,
                };
            }
        }
        true
    }

    /// Answers the open permission prompt with its choice at `index`; a choice that saves a rule
    /// saves it first.
    fn answer(&mut self, index: usize) {
        let Some(Panel::Permission(prompt)) = self.panel.take() else {
            return;
        };
        let choices = prompt.choices();
        let Some((_, answer)) = choices.get(index) else {
            self.panel = Some(Panel::Permission(prompt));
            return;
        };
        if *answer == Answer::Always {
            if let (Offer::Rule(rule), Some((_, save))) =
                (&prompt.question.offer, &mut self.actions)
            {
                save(rule);
            }
        }
        if let Some(call) = self
            .running
            .as_mut()
            .and_then(|running| running.call.as_mut())
        {
            if *answer != Answer::No {
                call.phase = Phase::Running;
            }
        }
        let _ = prompt.reply.send(*answer);
    }

    /// A paste while a panel is open: the key panel takes it, without its line breaks; the
    /// others ignore it.
    pub fn paste(&mut self, text: &str) {
        if let Some(Panel::Key { secret, .. }) = &mut self.panel {
            secret.extend(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
        }
    }

    /// The Provider at `index` of the login menu, chosen: logged in to with its credential, or
    /// asked for a key.
    fn pick(&mut self, index: usize, transcript: &mut Vec<Entry>) {
        let Some((provider, _)) = self.chat.providers().into_iter().nth(index) else {
            return;
        };
        self.panel = None;
        self.login(&provider, "/login".into(), transcript);
    }

    /// Enter in the key panel: a key, trimmed, is saved and then logged in with. A key that
    /// cannot be saved changes nothing, and its row says so with no word of saving it (ADR 0002).
    fn save_key(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Key {
            line,
            provider,
            name,
            secret,
        }) = self.panel.take()
        else {
            return;
        };
        let key = secret.trim();
        if key.is_empty() {
            self.panel = Some(Panel::Key {
                line,
                provider,
                name,
                secret,
            });
            return;
        }
        let result = match self.chat.save_login(&provider, &Credential::api_key(key)) {
            Ok(logged) => vec![
                logged_in(&logged),
                format!("Your {name} key is saved for this Windows account"),
            ],
            Err(error) => vec![login_failed(error)],
        };
        self.settle();
        transcript.push(Entry::Submitted { line, result });
    }

    /// Consent given: the target becomes the Active Model and is saved as the default. A consent
    /// the Session no longer accepts, because its content changed, leaves the selection as it
    /// was.
    fn accept(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        let result = match self.chat.confirm() {
            Some(model) => self.set(&model, &panel.selector),
            None => vec![self.kept()],
        };
        transcript.push(Entry::Submitted {
            line: panel.line,
            result,
        });
    }

    /// Consent refused: the selection stays.
    fn refuse(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        self.chat.cancel();
        transcript.push(Entry::Submitted {
            line: panel.line,
            result: vec![self.kept()],
        });
    }

    /// The result row of a selection that left the Active Model as it was, as the comparator's
    /// Esc result names it (fixtures/selection/env-model-120x40.json).
    fn kept(&self) -> String {
        match self.chat.active() {
            Some(model) => format!("Kept model as {}", model.id),
            None => "Kept no model selected".to_owned(),
        }
    }

    /// `/login <provider>`, typed as `line`: logs in with the Provider's credential, or asks for
    /// a key when it has none. Bare `/login` lists the Providers.
    pub fn login(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        if provider.is_empty() {
            self.panel = Some(Panel::Providers { focus: 0 });
            return;
        }
        if let Some(name) = self.chat.name(provider) {
            if !self.chat.has_credential(provider) {
                self.panel = Some(Panel::Key {
                    line,
                    provider: provider.to_owned(),
                    name: name.to_owned(),
                    secret: String::new(),
                });
                return;
            }
        }
        let result = match self.chat.login(provider) {
            Ok(logged) => logged_in(&logged),
            Err(error) => login_failed(error),
        };
        self.settle();
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    /// `/logout <provider>`, typed as `line`: the Provider's saved credential and access go, and
    /// so does an Active Model there; the history and the other Providers stay. Bare `/logout`,
    /// with `provider` empty, does so for the active Provider (ADR 0035), or names the connected
    /// Providers when none is active.
    pub fn logout(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        let outcome = match provider {
            "" => self.chat.logout_active(),
            _ => self.chat.logout(provider).map(|()| {
                BareLogout::LoggedOut(self.chat.name(provider).unwrap_or_default().to_owned())
            }),
        };
        let result = match outcome {
            Ok(BareLogout::LoggedOut(name)) => {
                self.settle();
                vec![selection::logged_out(&name)]
            }
            Ok(BareLogout::Unnamed(providers)) => selection::no_active_provider(&providers),
            Err(LogoutError::UnknownProvider(id)) => vec![format!("Unknown provider: {id}")],
            Err(LogoutError::NotRemoved { name, reason }) => {
                vec![format!("Couldn't log out of {name}: {reason}")]
            }
        };
        transcript.push(Entry::Submitted { line, result });
    }

    /// `/model <selector>`, typed as `line`: sets the Model, or opens the consent panel when the
    /// history would go to a new destination.
    pub fn model(&mut self, selector: &str, line: String, transcript: &mut Vec<Entry>) {
        let result = match self.chat.choose(selector) {
            Ok(Choice::Selected(model)) => self.set(&model, selector),
            Ok(Choice::Confirm(consent)) => {
                let name = self.chat.name(&consent.target.provider).unwrap_or_default();
                self.panel = Some(Panel::Switch(Switch {
                    name: name.to_owned(),
                    consent,
                    line,
                    selector: selector.to_owned(),
                    focus: 0,
                }));
                return;
            }
            Ok(Choice::Wait(_)) => vec![format!(
                "{} · Run /model again once the reply ends",
                self.kept()
            )],
            Err(unresolved) => vec![selection::unresolved(&unresolved)],
        };
        transcript.push(Entry::Submitted { line, result });
    }

    /// Saves `selector` as the default for new sessions, and returns the result rows of /model
    /// setting `model`, worded as the comparator's (evidence
    /// 9073b279-a8ab-44a8-8a15-b92411b8c6d4; a failed save as its bundle words it, static
    /// reading): the setting the local or project file pins is named when it differs, whether or
    /// not the save succeeded. The notice under the header goes with the Model it named.
    fn set(&mut self, model: &ModelRef, selector: &str) -> Vec<String> {
        let saved = (self.save)(selector);
        self.settle();
        let mut rows = vec![match saved {
            Ok(()) => format!(
                "Set model to {} and saved as your default for new sessions",
                model.id
            ),
            Err(why) => format!(
                "Set model to {} for this session only · couldn't save it as your default: {why}",
                model.id
            ),
        }];
        if let Some(pin) = self.pin.as_ref().filter(|pin| pin.model != selector) {
            rows.push(format!(
                "     {} pins {} — that applies on restart",
                pin.file, pin.model
            ));
        }
        rows
    }

    /// A submitted prompt: echoed, and sent on its own thread when the Session may send it, once
    /// the journal has recorded it (and, in a reopened Session, what the Session owed it first),
    /// or refused: with no Model after a launch whose configured Model named none, in that
    /// error's words (ADR 0036). A prompt the journal cannot record is not sent.
    pub fn submit(&mut self, prompt: String, now: Instant, transcript: &mut Vec<Entry>) {
        self.placeholder = None;
        let result = match (self.chat.submit(&prompt), &self.launch_error) {
            (Ok(outgoing), _) => {
                let recorded = self.journal.as_ref().map_or(Ok(()), |journal| {
                    let mut journal = journal
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    journal.prompt(&prompt)
                });
                match recorded {
                    Ok(()) => {
                        let actions = self.actions.as_ref().map(|(actions, _)| actions.clone());
                        let journal = self.journal.clone();
                        self.running = Some(start(outgoing, prompt.clone(), actions, journal, now));
                        Vec::new()
                    }
                    Err(why) => {
                        self.chat.fail();
                        vec![format!("The Session could not be recorded: {why}")]
                    }
                }
            }
            (Err(Denied::NoModel), Some(error)) => vec![error.clone()],
            (Err(denied), _) => vec![selection::denied(&denied)],
        };
        transcript.push(Entry::Submitted {
            line: prompt,
            result,
        });
    }

    /// Esc while a Turn runs and nothing of its reply has arrived, before its first event or
    /// during a wait before a retry: the Turn is withdrawn. Its thread stops, sending nothing
    /// more; its prompt leaves the transcript and the Session, and is returned to go back to the
    /// composer; no interruption row is drawn (fixtures/terminal/esc-before-first-event-120x40.json,
    /// esc-during-retry-wait-120x40.json, esc-during-401-retry-120x40.json and
    /// esc-during-first-and-second-401-wait-120x40.json; ADR 0009). `None` once reply content has
    /// arrived, or with no Turn running.
    pub fn withdraw(&mut self, transcript: &mut Vec<Entry>) -> Option<String> {
        let running = self.running.as_ref()?;
        if running.received > 0 || !running.block.is_empty() || !running.reply.is_empty() {
            return None;
        }
        let running = self.running.take()?;
        running.interrupt.set();
        self.chat.fail();
        if let Some(at) = transcript
            .iter()
            .rposition(|entry| matches!(entry, Entry::Submitted { .. }))
        {
            transcript.remove(at);
        }
        Some(running.prompt)
    }

    /// The composer's placeholder after a Turn that failed: what to do before sending again.
    pub fn placeholder(&self) -> Option<&'static str> {
        self.placeholder
    }

    /// Takes the events the running Turn's thread sent: a text block's end adds the reply, unless
    /// it holds only whitespace, and the Turn's end adds the completion row. A reply with no
    /// visible output draws nothing while its follow-up runs (ADR 0039,
    /// fixtures/terminal/no-content-block-120x40.json). A permission prompt that waited for a
    /// panel opens once no panel is open.
    pub fn poll(&mut self, now: Instant, transcript: &mut Vec<Entry>) {
        let Some(running) = &mut self.running else {
            return;
        };
        if self.panel.is_none() {
            self.panel = running.waiting.take().map(Panel::Permission);
        }
        let ended = loop {
            match running.events.try_recv() {
                Ok(Event::Delta(Delta::BlockStart { thinking: true })) => {
                    running.thinking = Some(Thinking {
                        text: String::new(),
                        started: now,
                        stopped: None,
                    });
                }
                Ok(Event::Delta(Delta::BlockStart { thinking: false })) => {
                    if let Some(thinking) = &running.thinking {
                        let took = now.saturating_duration_since(thinking.started);
                        running.thought.get_or_insert((now, took));
                    }
                }
                Ok(Event::Delta(Delta::Thinking(text))) => {
                    running.received += text.chars().count();
                    if let Some(thinking) = &mut running.thinking {
                        thinking.text.push_str(&text);
                    }
                }
                Ok(Event::Delta(Delta::Text(text))) => {
                    running.received += text.chars().count();
                    running.block.push_str(&text);
                }
                Ok(Event::Delta(Delta::BlockEnd)) => match &mut running.thinking {
                    Some(thinking) if thinking.stopped.is_none() => {
                        thinking.stopped = Some(now.saturating_duration_since(running.started));
                    }
                    _ => {
                        running.collapse_call(transcript);
                        running.end_block(transcript);
                    }
                },
                Ok(Event::Delta(Delta::Retry(retrying))) => {
                    running.wait = Some(Wait::new(&retrying, now));
                }
                Ok(Event::Delta(Delta::Resent)) => running.wait = None,
                // A call that ran collapses before the next call's row: 'Read 1 file' stays above
                // it (fixtures/authorization/edit-write-remaining-120x40.json, step 0).
                Ok(Event::Delta(Delta::ToolStart(tool))) => {
                    running.collapse_call(transcript);
                    running.call = Some(Call {
                        tool,
                        command: None,
                        description: None,
                        file: None,
                        phase: Phase::Streaming,
                        started: now,
                        loaded: Vec::new(),
                        change: None,
                        hunks: Vec::new(),
                    });
                }
                Ok(Event::Delta(Delta::ToolInput(text))) => {
                    running.received += text.chars().count();
                }
                Ok(Event::Delta(Delta::ToolUse(call))) => {
                    running.show(&call, Phase::Stopped, now, self.places.as_ref())
                }
                Ok(Event::Ask(call, question, reply)) => {
                    running.show(&call, Phase::Asking, now, self.places.as_ref());
                    let file = from_root(
                        call.text("file_path").unwrap_or_default(),
                        self.places.as_ref(),
                    );
                    let hunks = preview_hunks(&call, question.change.as_ref());
                    // The call's rows after the answer reuse the diff rather than work it out
                    // again.
                    if let Some(shown) = &mut running.call {
                        shown.change.clone_from(&question.change);
                        shown.hunks.clone_from(&hunks);
                    }
                    let prompt = Box::new(Prompt {
                        call,
                        question,
                        file,
                        hunks,
                        focus: 0,
                        past: 0,
                        drawn: false,
                        reply,
                    });
                    // A panel the user opened during the Turn, such as /login's, keeps what was
                    // typed into it and the keys meant for it; the prompt waits for it to close.
                    match self.panel.is_some() {
                        true => running.waiting = Some(prompt),
                        false => self.panel = Some(Panel::Permission(prompt)),
                    }
                }
                Ok(Event::Running) => {
                    if let Some(call) = &mut running.call {
                        call.phase = Phase::Running;
                    }
                }
                Ok(Event::Answered(report, content)) => {
                    running.answered(&report, &content, transcript)
                }
                Ok(Event::Loaded(files)) => {
                    if let Some(call) = &mut running.call {
                        call.loaded.extend(files);
                    }
                }
                Ok(Event::End(result)) => break result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err(TurnError::Failed("the request ended unexpectedly".into()))
                }
            }
        };
        // A Turn stopped at a call the user refused or interrupted shows the call's rows only.
        let stopped = matches!(&ended, Ok(Some(turn)) if turn.stopped);
        if ended.is_ok() && !stopped {
            running.collapse_call(transcript);
            running.end_block(transcript);
        }
        let reply = std::mem::take(&mut running.reply);
        let elapsed = now.saturating_duration_since(running.started);
        self.running = None;
        // A finished Turn's completion row, which the journal keeps for a reopened transcript.
        let worked = |conversation: &Conversation| {
            let clock = process::clock();
            let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
            conversation.record(|journal| journal.ended(elapsed_ms, &clock));
            Entry::Row(worked_row(elapsed, &clock))
        };
        match ended {
            // The interruption follows the rejection in the history, and the next prompt joins
            // them (fixtures/terminal/esc-during-tool-call-120x40.json). No completion is
            // recorded for an interrupted Turn (fixtures/sessions/esc-interrupt-resume-120x40.json).
            Ok(Some(turn)) if turn.stopped => {
                let mut messages = turn.messages;
                let results = messages.iter_mut().rev().find_map(|message| match message {
                    Message::UserBlocks(blocks) => Some(blocks),
                    _ => None,
                });
                if let Some(blocks) = results {
                    blocks.push(Content::Text(format!("{INTERRUPTED}\n")));
                    // The journal keeps the marker without its LF, which a reopened Session sends
                    // as it is (P13 differential, evidence 3cc1f419-b4cc-491a-b920-69a12d728110;
                    // fixtures/sessions/esc-interrupt-resume-120x40.json).
                    let marker = Message::UserBlocks(vec![Content::Text(INTERRUPTED.to_owned())]);
                    self.record(|journal| journal.message(&marker));
                }
                self.chat.finish_with(messages);
            }
            Ok(Some(turn))
                if turn
                    .messages
                    .iter()
                    .any(|m| matches!(m, Message::UserBlocks(_))) =>
            {
                self.chat.finish_with(turn.messages);
                transcript.push(worked(self));
            }
            Ok(_) => {
                self.chat.finish(&reply);
                transcript.push(worked(self));
            }
            // After its retries, a key the Provider refused is a result row under the prompt,
            // and the composer says to fix it (fixtures/terminal/error-401-120x40.json).
            Err(TurnError::Answered(answer)) if answer.status == 401 => {
                self.chat.fail();
                let prompt = transcript
                    .iter_mut()
                    .rev()
                    .find(|entry| matches!(entry, Entry::Submitted { .. }));
                if let Some(Entry::Submitted { result, .. }) = prompt {
                    result.push(failure::INVALID_KEY.to_owned());
                }
                self.placeholder = Some(FIX_KEY);
            }
            // Any other failure before response content is shown as the comparator's API error
            // notice; after a server error, a rate limit or a connection that failed, the
            // composer says to send the prompt again (fixtures/terminal/error-400-120x40.json,
            // rate-limit-unified-429-120x40.json, x-should-retry-120x40.json and
            // connection-error-120x40.json).
            Err(
                error @ (TurnError::Answered(_)
                | TurnError::Overloaded(_)
                | TurnError::Unreachable(_)
                | TurnError::Cut),
            ) => {
                self.chat.fail();
                transcript.push(Entry::Notice(failure::reason(&error).into_owned()));
                self.placeholder = match &error {
                    TurnError::Answered(answer) if !resend_may_cure(answer) => None,
                    _ => Some(RESEND),
                };
            }
            Err(error) => {
                self.chat.fail();
                // The comparator's display of a dropped connection is a later entry's
                // (P08-dropped-stream.json).
                let reason = failure::reason(&error);
                transcript.push(Entry::Row(format!("  ⎿ \u{a0}{reason}")));
            }
        }
    }

    /// When the shell next looks for a running Turn's events.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.running.as_ref().map(|_| now + POLL)
    }

    /// Whether each Provider has a credential, saved or from the environment.
    #[cfg(test)]
    pub fn access_sources(&self) -> Vec<bool> {
        self.chat
            .access()
            .iter()
            .map(|access| matches!(access.source, Ok(Some(_))))
            .collect()
    }

    /// Header row 2's label for the Session's Model.
    pub fn model_label(&self) -> Option<String> {
        let id = self.chat.model_id()?;
        let billing = self.chat.billing().map(view::billing).unwrap_or_default();
        Some(view::model_label(id, billing))
    }

    /// The notice under the header.
    pub fn startup(&self) -> Option<String> {
        self.origin.as_ref().map(|(_, text)| text.clone())
    }

    pub fn detailed(&self) -> bool {
        self.detailed
    }

    /// The spinner row of a running Turn at `now`: the frame and verb, and from the first reply
    /// text on the elapsed time and the received text's length divided by four and rounded.
    /// Before any reply text, the elapsed time alone once [`TIMER`] has passed.
    pub fn spinner(&self, now: Instant) -> Option<String> {
        let running = self.running.as_ref()?;
        // During a wait before a retry, the retry row takes the spinner's place.
        if let Some(wait) = &running.wait {
            return Some(wait.row(now));
        }
        let elapsed = now.saturating_duration_since(running.started);
        let frame = (elapsed.as_millis() / SPIN.as_millis()) as usize % SPINNER.len();
        let mut row = format!("{} Working…", SPINNER[frame]);
        // From a thinking block's start until the next block starts, the spinner says it is
        // thinking; then, for a moment, how long the thinking took, in whole seconds rounded.
        let note = match (&running.thinking, running.thought) {
            (Some(_), None) => " · thinking".to_owned(),
            (_, Some((next, took))) if now < next + THOUGHT_NOTE => {
                let rounded = Duration::from_secs((took.as_millis() as u64 + 500) / 1000);
                format!(" · thought for {}", duration(rounded))
            }
            _ => String::new(),
        };
        if running.received > 0 {
            let tokens = (running.received + 2) / 4;
            row.push_str(&format!(
                " ({} · ↓ {tokens} tokens{note})",
                duration(elapsed)
            ));
        } else if !note.is_empty() || elapsed > TIMER {
            row.push_str(&format!(" ({}{note})", duration(elapsed)));
        }
        Some(row)
    }

    /// The running Turn's thinking group on a screen `width` columns wide at `now`, once its
    /// block has stopped and until the text block after it stops: its first two cells blinking,
    /// the Turn's elapsed time when the block stopped, and the thinking text under it
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json; evidence
    /// 84d6d299-1239-40a5-8921-59d29076ec92, think120).
    pub fn group(&self, now: Instant, width: usize) -> Option<Vec<String>> {
        let running = self.running.as_ref()?;
        let Some(thinking) = running.thinking.as_ref() else {
            return running.call.as_ref().map(|call| call.rows(now));
        };
        let stopped = thinking.stopped?;
        let shown = now.saturating_duration_since(running.started + stopped);
        let blink = match (shown.as_millis() / BLINK.as_millis()) % 2 {
            0 => "● ",
            _ => "  ",
        };
        let mut rows = vec![format!("{blink}Thinking for {}…", duration(stopped))];
        let text = wrap::words(&thinking.text, width.saturating_sub(5).max(1));
        rows.extend(
            text.into_iter()
                .enumerate()
                .map(|(index, row)| match index {
                    0 => format!("  ⎿  {row}"),
                    _ => format!("     {row}"),
                }),
        );
        Some(rows)
    }

    /// The open panel's rows on a screen `width` columns wide, from the overline down.
    pub fn panel(&self, width: usize) -> Option<Vec<String>> {
        match self.panel.as_ref()? {
            Panel::Permission(prompt) => Some(permission_rows(prompt, width)),
            Panel::Switch(switch) => Some(switch_rows(switch, width)),
            Panel::Providers { focus } => Some(self.provider_rows(*focus, width)),
            Panel::Key { name, secret, .. } => Some(key_rows(name, secret, width)),
        }
    }

    /// The cursor cell the open panel draws on a screen `width` columns wide, as its row from the
    /// panel's first and its column: after the rule's words while the permission prompt's rule
    /// choice has focus.
    pub fn panel_cursor(&self, width: usize) -> Option<(usize, usize)> {
        let Some(Panel::Permission(prompt)) = self.panel.as_ref() else {
            return None;
        };
        if !prompt.rule_focused() {
            return None;
        }
        let rows = permission_rows(prompt, width);
        let row = rows.iter().position(|row| row.starts_with(" ❯ 2. "))?;
        Some((row, wrap::cells(&rows[row])))
    }

    /// The login menu in the pattern of the comparator's login-method menu
    /// (fixtures/access/login-menu-cancel-120x40.json), with the build's Providers as its
    /// options and Ryuzi's own wording (ADR 0001, ADR 0014).
    fn provider_rows(&self, focus: usize, width: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Login".to_owned(), String::new()];
        let about = "Ryuzi adds access to one provider at a time. A key you enter is saved for \
                     this Windows account only.";
        rows.extend(
            wrap::words(about, width.saturating_sub(4).max(1))
                .into_iter()
                .map(|row| format!("  {row}")),
        );
        rows.extend([String::new(), "  Select a provider:".into(), String::new()]);
        for (index, (_, name)) in self.chat.providers().iter().enumerate() {
            let marker = if index == focus { '❯' } else { ' ' };
            rows.push(format!("  {marker} {}. {name} · API key", index + 1));
        }
        rows.extend([String::new(), "  Esc to cancel".into()]);
        rows
    }
}

/// The cells before a permission prompt's choice label, ' ❯ 2. ', which its further rows are
/// indented by.
const CHOICE_INDENT: usize = 6;

/// The cells a file change's lines are drawn in under its row in the transcript
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json: '      1 -old line').
const DIFF_INDENT: usize = 5;

/// How many lines a change added and removed, as its row under the call says it: 'Added 1 line,
/// removed 1 line' (fixtures/authorization/write-over-and-edit-failures-120x40.json), or one of
/// them alone when the other is none.
fn changed_lines(added: usize, removed: usize) -> String {
    let lines = |count: usize| if count == 1 { "line" } else { "lines" };
    match (added, removed) {
        (0, removed) if removed > 0 => format!("Removed {removed} {}", lines(removed)),
        (added, 0) => format!("Added {added} {}", lines(added)),
        (added, removed) => format!(
            "Added {added} {}, removed {removed} {}",
            lines(added),
            lines(removed)
        ),
    }
}

/// A diff's gutter for `number` in a hunk whose widest number has `digits` digits: the number
/// right-aligned in one more cell than that, and a space.
fn gutter(number: Option<usize>, digits: usize) -> String {
    match number {
        Some(number) => format!("{number:>width$} ", width = digits + 1),
        None => " ".repeat(digits + 2),
    }
}

/// The rows of `hunks`, `indent` cells in, as the comparator's diff draws them
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json): each line's gutter, '-' for
/// a removed line, '+' for an added one or a space, then the line. Within a run of changes the
/// removed lines are numbered from the run's first old line and the added lines from the same
/// line on. A line longer than `width` less the gutter and two cells wraps, its further rows with
/// an empty gutter and the sign again; hunks are parted by a '...' row (static reading of the
/// comparator's bundle).
fn diff_rows(hunks: &[Hunk], indent: usize, width: Option<usize>) -> Vec<String> {
    let mut rows = Vec::new();
    for (index, hunk) in hunks.iter().enumerate() {
        if index > 0 {
            rows.push(format!("{}...", " ".repeat(indent)));
        }
        let mut numbered = Vec::new();
        let mut number = hunk.old_start;
        let mut at = 0;
        while at < hunk.lines.len() {
            let first = number;
            while at < hunk.lines.len() && hunk.lines[at].kind == Kind::Removed {
                numbered.push((number, &hunk.lines[at]));
                number += 1;
                at += 1;
            }
            if number != first {
                number = first;
                continue;
            }
            numbered.push((number, &hunk.lines[at]));
            number += 1;
            at += 1;
        }
        let digits = numbered
            .iter()
            .map(|(number, _)| number.to_string().len())
            .max()
            .unwrap_or(1);
        for (number, line) in numbered {
            let sign = match line.kind {
                Kind::Removed => '-',
                Kind::Added => '+',
                Kind::Context => ' ',
            };
            let pieces = match width {
                Some(width) => wrap::hard(&line.text, width.saturating_sub(digits + 4).max(1)),
                None => vec![line.text.clone()],
            };
            for (at, piece) in pieces.iter().enumerate() {
                let number = (at == 0).then_some(number);
                rows.push(format!(
                    "{}{}{sign}{piece}",
                    " ".repeat(indent),
                    gutter(number, digits)
                ));
            }
        }
    }
    rows
}

/// How many lines of a Write's content its rows in the transcript show.
const WRITTEN_LINES: usize = 10;

/// The rows of the content a Write made or would have made, under its call's row: its first
/// [`WRITTEN_LINES`] lines numbered as [`content_rows`] numbers them, then '… +{n} lines' five
/// cells in for the rest (evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, cases long-yes and
/// long-no: 'Wrote 60 lines to long.txt' and 'Rejected write to long.txt', each followed by lines
/// 1-10 and '     … +50 lines').
fn written_rows(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let shown: String = lines.iter().take(WRITTEN_LINES).copied().collect();
    let mut rows = content_rows(&shown, DIFF_INDENT);
    let rest = lines.len().saturating_sub(WRITTEN_LINES);
    if rest > 0 {
        let noun = if rest == 1 { "line" } else { "lines" };
        rows.push(format!("{}… +{rest} {noun}", " ".repeat(DIFF_INDENT)));
    }
    rows
}

/// The rows of a file's `text`, `indent` cells in, each line numbered with the diff's gutter and
/// no sign (fixtures/authorization/edit-write-remaining-120x40.json: '  1 outside note'). A
/// Create prompt's preview shows every line.
fn content_rows(text: &str, indent: usize) -> Vec<String> {
    let lines: Vec<&str> = text
        .split_inclusive('\n')
        .map(|line| line.trim_end_matches('\n').trim_end_matches('\r'))
        .collect();
    let digits = lines.len().max(1).to_string().len();
    lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            format!(
                "{}{}{line}",
                " ".repeat(indent),
                gutter(Some(at + 1), digits)
            )
        })
        .collect()
}

/// A file as a file prompt's header names it: from the project root, with '..' for each folder
/// it climbs out of (fixtures/authorization/edit-write-remaining-120x40.json:
/// '..\outside\new.txt'), and in full on another drive.
fn from_root(path: &str, places: Option<&Places>) -> String {
    let Some((places, root)) = places.and_then(|places| Some((places, places.root()?))) else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let key = |part: std::path::Component| part.as_os_str().to_string_lossy().to_lowercase();
    let base: Vec<String> = root.components().map(key).collect();
    let parts: Vec<std::path::Component> = resolved.components().collect();
    let shared = base
        .iter()
        .zip(&parts)
        .take_while(|(base, part)| **base == key(**part))
        .count();
    if shared == 0 {
        return resolved.display().to_string();
    }
    let mut named: Vec<String> = vec!["..".to_owned(); base.len() - shared];
    named.extend(
        parts[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    named.join(std::path::MAIN_SEPARATOR_STR)
}

/// The line diff the prompt of the Write or Edit `call` previews for its `change`: the file's text
/// before against after, or none for a new file a Write makes, whose lines are drawn instead.
fn preview_hunks(call: &ToolUse, change: Option<&Change>) -> Vec<Hunk> {
    match (call.name.as_str(), change) {
        ("Write", Some(Change { before: None, .. })) | (_, None) => Vec::new(),
        (_, Some(change)) => {
            let before = change.before.as_deref().unwrap_or_default();
            patch::hunks(
                &String::from_utf8_lossy(before),
                &String::from_utf8_lossy(&change.after),
            )
        }
    }
}

/// A file prompt's title, preview and question for the change `change` of the Write or Edit
/// `call`, whose line diff is `hunks` ([`preview_hunks`])
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json,
/// edit-write-remaining-120x40.json): ' Overwrite file' and the line diff against the file on disk
/// for a Write over an existing file, ' Create file' and its numbered lines for a new one, each
/// one cell in; ' Edit file' and the Edit's diff at the left edge.
fn change_rows(
    call: &ToolUse,
    change: &Change,
    hunks: &[Hunk],
    width: usize,
) -> (String, Vec<String>, String) {
    let name = std::path::Path::new(call.text("file_path").unwrap_or_default())
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match (call.name.as_str(), &change.before) {
        ("Write", Some(_)) => (
            " Overwrite file".to_owned(),
            diff_rows(hunks, 1, Some(width.saturating_sub(2))),
            format!("Do you want to overwrite {name}?"),
        ),
        ("Write", None) => (
            " Create file".to_owned(),
            content_rows(&String::from_utf8_lossy(&change.after), 1),
            format!("Do you want to create {name}?"),
        ),
        _ => (
            " Edit file".to_owned(),
            diff_rows(hunks, 0, Some(width)),
            format!("Do you want to make this edit to {name}?"),
        ),
    }
}

/// The permission prompt's rows, in the comparator's layout
/// (fixtures/authorization/bash-prompt-deny-120x40.json, bash-repeat-approval-120x40.json): a
/// rule, the tool's title and the call's description, the command between dashed rules, the
/// question, the numbered choices with the focused one marked, and the key hint. Ryuzi has no
/// auto-mode choice, so No is choice 3 (ADR 0025), and no amend input yet, so the hint names Esc
/// only. A file change shows its file from the project root, then its preview between dashed
/// rules ([`change_rows`]). A Read shows the call between dashed rules with no description row
/// (fixtures/authorization/read-outside-prompt-120x40.json). Two blank rows come first: the
/// comparator's transcript keeps one blank row above its prompt's rule and scrolls up when it
/// would reach it (P20 differential, evidence 61488211-c61f-4abc-af5f-506be06e21b6,
/// bash-repeat-approval-120x40's third prompt), and the row of the auto-mode choice Ryuzi leaves
/// out stays blank above the prompt, so the transcript keeps the comparator's rows (ADR 0025).
/// The Read prompt and a file change's have no auto-mode choice to leave out, so one blank row
/// comes first (fixtures/authorization/write-over-and-edit-failures-120x40.json: the Edit
/// prompt's rule two rows under its call's row). A choice
/// wider than its column breaks at words: its label starts six cells in, after ' ❯ 2. ', keeps
/// its rows within the width less one column, and each further row is six spaces in
/// (fixtures/background/bg-worktree-permission.json, choice2Wrap;
/// settings/webfetch-read-ask-prompt-120x40.json, readOutsidePrompt.rootLength). The rule's choice
/// is an input in the comparator, whose wrapping is not measured, so it keeps one row.
fn permission_rows(prompt: &Prompt, width: usize) -> Vec<String> {
    let call = &prompt.call;
    let text = |key: &str| call.text(key).unwrap_or_default().to_owned();
    let name = |path: &str| {
        std::path::Path::new(path)
            .file_name()
            .map_or(path.to_owned(), |name| name.to_string_lossy().into_owned())
    };
    let mut rows = match call.name.as_str() {
        "Read" | "Write" | "Edit" => vec![String::new(), "─".repeat(width)],
        _ => vec![String::new(), String::new(), "─".repeat(width)],
    };
    let mut margin = true;
    let question = match call.name.as_str() {
        "Read" => {
            // The blank rows around the call are left out once the input's summary,
            // 'file_path: "{path}"', is as long as the width less 20, counted as the comparator
            // counts a string's length (settings/webfetch-read-ask-prompt-120x40.json,
            // readOutsidePrompt.rootLength rule (2), and its static reading).
            let summary = format!("file_path: \"{}\"", text("file_path"));
            margin = summary.encode_utf16().count() < width.saturating_sub(20);
            rows.push(" Read file".to_owned());
            rows.extend(margin.then(String::new));
            rows.extend([
                "╌".repeat(width),
                format!(" Read({})", text("file_path")),
                "╌".repeat(width),
            ]);
            "Do you want to proceed?".to_owned()
        }
        "Bash" => {
            rows.push(" Bash command".to_owned());
            rows.extend(
                call.text("description")
                    .map(|description| format!(" {description}")),
            );
            rows.extend([
                String::new(),
                "╌".repeat(width),
                format!(" {}", text("command")),
                "╌".repeat(width),
            ]);
            "Do you want to proceed?".to_owned()
        }
        "Write" | "Edit" => match &prompt.question.change {
            Some(change) => {
                let (title, preview, question) = change_rows(call, change, &prompt.hunks, width);
                rows.extend([title, format!(" {}", prompt.file), String::new()]);
                rows.push("╌".repeat(width));
                rows.extend(preview);
                rows.push("╌".repeat(width));
                question
            }
            None => {
                let file = name(&text("file_path"));
                rows.extend([" Edit file".to_owned(), format!(" {file}")]);
                format!("Do you want to make this edit to {file}?")
            }
        },
        tool => {
            rows.push(format!(" {tool}"));
            rows.extend(call.text("file_path").map(|path| format!(" {path}")));
            "Do you want to proceed?".to_owned()
        }
    };
    rows.extend(margin.then(String::new));
    rows.push(format!(" {question}"));
    for (index, (label, _)) in prompt.choices().iter().enumerate() {
        let marker = if index == prompt.focus { '❯' } else { ' ' };
        let label_rows = match prompt.is_rule(index) {
            true => vec![label.clone()],
            false => wrap::hard(label, width.saturating_sub(CHOICE_INDENT + 1)),
        };
        for (at, row) in label_rows.iter().enumerate() {
            let row = row.trim_end_matches(' ');
            rows.push(match at {
                0 => format!(" {marker} {}. {row}", index + 1),
                _ => format!("{}{row}", " ".repeat(CHOICE_INDENT)),
            });
        }
    }
    rows.extend([String::new(), " Esc to cancel".to_owned()]);
    rows
}

/// The key panel: Ryuzi's own, in the pattern of the login menu, with one bullet for each
/// character entered and never the key itself.
fn key_rows(name: &str, secret: &str, width: usize) -> Vec<String> {
    let mut rows = vec![
        "▔".repeat(width),
        format!("  Log in to {name}"),
        String::new(),
    ];
    let about = format!(
        "Paste your {name} API key and press Enter. It is saved for this Windows account only."
    );
    rows.extend(
        wrap::words(&about, width.saturating_sub(4).max(1))
            .into_iter()
            .map(|row| format!("  {row}")),
    );
    let shown = secret.chars().count().min(width.saturating_sub(4));
    rows.extend([
        String::new(),
        format!("  ❯ {}", "•".repeat(shown)),
        String::new(),
        "  Enter to save · Esc to cancel".into(),
    ]);
    rows
}

/// The consent panel's rows, in the pattern of the comparator's model switch confirmation
/// (fixtures/selection/model-picker-populated-120x40.json).
fn switch_rows(panel: &Switch, width: usize) -> Vec<String> {
    let target = &panel.consent.target;
    let explanation = format!(
        "Switching to {} on {} sends it the {} messages of this conversation with your next \
             prompt. Nothing is sent until then.",
        target.id, panel.name, panel.consent.messages
    );
    let marker = |index| if panel.focus == index { '❯' } else { ' ' };
    let mut rows = vec![
        "▔".repeat(width),
        "  Switch model?".to_owned(),
        format!(
            "  {} receives this conversation with your next prompt",
            panel.name
        ),
        String::new(),
    ];
    rows.extend(
        wrap::words(&explanation, width.saturating_sub(4).max(1))
            .into_iter()
            .map(|row| format!("  {row}")),
    );
    rows.push(String::new());
    rows.push(format!("  {} 1. Yes, switch to {}", marker(0), target.id));
    rows.push(format!("  {} 2. No, go back", marker(1)));
    rows.push(String::new());
    rows.push("  Enter to confirm · Esc to cancel".to_owned());
    rows
}

/// A Turn's elapsed time as the spinner and completion rows write it, in the comparator's format:
/// whole seconds under a minute; from a minute on, minutes and seconds rounded to the nearest
/// second, with hours before them from an hour on, and days, hours and minutes from a day on
/// (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, claude-b-stream-one-line run 1: '1m 1s' at
/// 61,143 ms; hours and days by static reading of its bundle's duration format).
pub fn duration(elapsed: Duration) -> String {
    let ms = elapsed.as_millis();
    if ms < 60_000 {
        return format!("{}s", ms / 1000);
    }
    let mut days = ms / 86_400_000;
    let mut hours = ms % 86_400_000 / 3_600_000;
    let mut minutes = ms % 3_600_000 / 60_000;
    let mut seconds = (ms % 60_000 + 500) / 1000;
    if seconds == 60 {
        seconds = 0;
        minutes += 1;
    }
    if minutes == 60 {
        minutes = 0;
        hours += 1;
    }
    if hours == 24 {
        hours = 0;
        days += 1;
    }
    match (days, hours) {
        (0, 0) => format!("{minutes}m {seconds}s"),
        (0, _) => format!("{hours}h {minutes}m {seconds}s"),
        _ => format!("{days}d {hours}h {minutes}m"),
    }
}

/// Sends a submitted `prompt`'s request on its own thread, whose events the shell polls. With the
/// shell's `actions`, the thread runs the Turn's tool loop: it asks the shell about each call that
/// needs approval and waits for the answer, and reports each call as it runs and ends. The Turn's
/// messages go to `journal` as they come (ADR 0010, part 4).
fn start(
    outgoing: Outgoing,
    prompt: String,
    actions: Option<SharedActions>,
    journal: Option<SharedRecorder>,
    now: Instant,
) -> Running {
    let (send, events) = mpsc::channel();
    let interrupt = Interrupt::default();
    let ended = interrupt.clone();
    let cancel = Cancel::default();
    let stop = cancel.clone();
    thread::spawn(move || {
        let parts = send.clone();
        let mut delta = |delta| {
            let _ = parts.send(Event::Delta(delta));
        };
        let mut record = |message: &Message| match &journal {
            Some(journal) => journal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .message(message),
            None => Ok(()),
        };
        let outcome = match actions {
            None => outgoing.run(&mut delta, &ended).and_then(|reply| {
                if !reply.content.is_empty() {
                    record(&Message::AssistantBlocks(reply.content.clone())).map_err(|why| {
                        TurnError::Failed(format!("the Session could not be recorded: {why}"))
                    })?;
                }
                Ok(None)
            }),
            Some(actions) => {
                let mut actions = actions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let messages = outgoing.messages().to_vec();
                let (asks, steps) = (send.clone(), send.clone());
                run_turn(
                    &mut actions,
                    &messages,
                    &mut |wire| outgoing.continue_with(wire, &mut delta, &mut |_| {}, &ended),
                    &mut |call, question| {
                        let (reply, answer) = mpsc::channel();
                        match asks.send(Event::Ask(call.clone(), question.clone(), reply)) {
                            Ok(()) => answer.recv().unwrap_or(Answer::No),
                            Err(_) => Answer::No,
                        }
                    },
                    &mut |step| {
                        let _ = steps.send(match step {
                            Step::Running => Event::Running,
                            // Only a refusal's rows use its result's text.
                            Step::Answered(_, result, report) => {
                                let content = match report {
                                    Report::Refused => result.content.clone(),
                                    _ => String::new(),
                                };
                                Event::Answered(report.clone(), content)
                            }
                            Step::Loaded(files) => Event::Loaded(files.to_vec()),
                        });
                    },
                    &stop,
                    &mut record,
                )
                .map(Some)
            }
        };
        let _ = send.send(Event::End(outcome));
    });
    Running {
        events,
        interrupt,
        prompt,
        wait: None,
        cancel,
        call: None,
        started: now,
        received: 0,
        block: String::new(),
        reply: String::new(),
        waiting: None,
        thinking: None,
        thought: None,
    }
}

/// The result row of a login.
fn logged_in(logged: &LoggedIn) -> String {
    match &logged.login {
        Login::Adopted(model) => format!("Logged in to {} · Using {}", logged.name, model.id),
        // The one notice naming both Models when the launch's configured Model gave way (ADR
        // 0036).
        Login::Replaced { configured, model } => format!(
            "Logged in to {} · Using {} in place of {configured}",
            logged.name, model.id
        ),
        Login::Kept => format!("Logged in to {}", logged.name),
        Login::AccessOnly => format!(
            "Logged in to {} · Run /model to choose a model",
            logged.name
        ),
    }
}

/// The result row of a login that failed.
pub fn login_failed(error: LoginError) -> String {
    match error {
        LoginError::UnknownProvider(id) => format!("Unknown provider: {id}"),
        LoginError::NoCredential(name) => format!("No credential for {name}"),
        LoginError::Failed { name, reason } => format!("Login to {name} failed: {reason}"),
        LoginError::Unreadable { name, reason } => {
            format!("Couldn't read your saved {name} key: {reason}")
        }
        LoginError::NotSaved { name, reason } => {
            format!("Couldn't save your {name} key: {reason} · Not logged in")
        }
    }
}

/// A login closed before it was done: the command and 'Login interrupted', as the comparator's
/// Esc on its login menu (fixtures/access/login-menu-cancel-120x40.json).
fn interrupted(line: String, transcript: &mut Vec<Entry>) {
    transcript.push(Entry::Submitted {
        line,
        result: vec!["Login interrupted".into()],
    });
}
